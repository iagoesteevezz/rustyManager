//! Taking a part of the screen, to keep it or to read its text. In a process of its own.
//! Nothing is saved nor sent until the user presses the button that says so.
use crate::{
    lang::{self, tr},
    sys,
    toolbar::{Panel, tile, tile_height, tile_width},
    ui::{gfx::*, widgets::*, *},
};
use std::{fs, io, io::Write, path::{Path, PathBuf}, rc::Rc, sync::mpsc::Receiver};
use windows::{
    Foundation::Rect as WinRect,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::{
        Graphics::Imaging::*,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, Shell::SHCreateMemStream},
    },
};

/// Characters sent to the web in an address.
const SENT: usize = 1500;

// ---- the rectangle ----------------------------------------------------------

/// Pixels.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    /// From one corner to the other, whichever way it was dragged, inside `b`.
    pub fn between(p: (i32, i32), q: (i32, i32), b: Area) -> Area {
        let x = |v: i32| v.clamp(b.x, b.right());
        let y = |v: i32| v.clamp(b.y, b.bottom());
        let (x0, x1, y0, y1) = (x(p.0.min(q.0)), x(p.0.max(q.0)), y(p.1.min(q.1)), y(p.1.max(q.1)));
        Area { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }
    /// Half of a screen, in its middle: where the keyboard starts.
    pub fn middle(b: Area) -> Area {
        Area { x: b.x + b.w / 4, y: b.y + b.h / 4, w: b.w / 2, h: b.h / 2 }
    }
    /// An arrow moves it; with Shift it moves the right or bottom edge.
    pub fn nudge(self, vk: VIRTUAL_KEY, shift: bool, step: i32, b: Area) -> Area {
        let (dx, dy) = match vk {
            VK_LEFT => (-step, 0),
            VK_RIGHT => (step, 0),
            VK_UP => (0, -step),
            VK_DOWN => (0, step),
            _ => return self,
        };
        if shift {
            let w = (self.w + dx).clamp(1, (b.right() - self.x).max(1));
            let h = (self.h + dy).clamp(1, (b.bottom() - self.y).max(1));
            Area { w, h, ..self }
        } else {
            let x = (self.x + dx).clamp(b.x, (b.right() - self.w).max(b.x));
            let y = (self.y + dy).clamp(b.y, (b.bottom() - self.h).max(b.y));
            Area { x, y, ..self }
        }
    }
    /// Where a bar of this size goes: under the right end, else above, else inside; always on `screen`.
    pub fn beside(self, (w, h): (i32, i32), gap: i32, screen: Area) -> (i32, i32) {
        let x = (self.right() - w).clamp(screen.x, (screen.right() - w).max(screen.x));
        let y = if self.bottom() + gap + h <= screen.bottom() {
            self.bottom() + gap
        } else if self.y - gap - h >= screen.y {
            self.y - gap - h
        } else {
            self.bottom() - gap - h
        };
        (x, y.clamp(screen.y, (screen.bottom() - h).max(screen.y)))
    }
}

// ---- the picture ------------------------------------------------------------

/// BGRA rows from the top, without gaps.
#[derive(Clone, PartialEq, Debug)]
pub struct Pic {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Pic {
    pub fn crop(&self, a: Area) -> Pic {
        let a = Area::between((a.x, a.y), (a.right(), a.bottom()), Area { x: 0, y: 0, w: self.w as i32, h: self.h as i32 });
        let row = self.w as usize * 4;
        let px = self.px.chunks(row).skip(a.y as usize).take(a.h as usize).flat_map(|r| &r[a.x as usize * 4..a.right() as usize * 4]).copied().collect();
        Pic { w: a.w as u32, h: a.h as u32, px }
    }

    pub fn resize(&self, w: u32, h: u32) -> Pic {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        let at = |i: u32, from: u32, to: u32| {
            let v = ((i as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.);
            let a = v as u32;
            (a as usize, (a + 1).min(from - 1) as usize, v - a as f32)
        };
        for y in 0..h {
            let (y0, y1, fy) = at(y, self.h, h);
            for x in 0..w {
                let (x0, x1, fx) = at(x, self.w, w);
                for c in 0..4 {
                    let p = |x: usize, y: usize| self.px[(y * self.w as usize + x) * 4 + c] as f32;
                    let top = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * fx;
                    let low = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * fx;
                    px.push((top + (low - top) * fy).round() as u8);
                }
            }
        }
        Pic { w, h, px }
    }

    /// What the clipboard calls CF_DIB: a header and the rows from the bottom.
    pub fn dib(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(40 + self.px.len());
        for v in [40, self.w, self.h] {
            out.extend(v.to_le_bytes());
        }
        out.extend([1, 0, 32, 0]);
        out.extend([0; 24]);
        out.extend(self.px.chunks(self.w as usize * 4).rev().flatten());
        out
    }

    /// Needs COM on this thread.
    pub fn png(&self) -> windows::core::Result<Vec<u8>> {
        unsafe {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = SHCreateMemStream(None).ok_or(windows::Win32::Foundation::E_OUTOFMEMORY)?;
            let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let (mut frame, mut options) = (None, None);
            encoder.CreateNewFrame(&mut frame, &mut options)?;
            let frame = frame.ok_or(windows::Win32::Foundation::E_FAIL)?;
            frame.Initialize(None)?;
            frame.SetSize(self.w, self.h)?;
            let mut format = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut format)?;
            frame.WritePixels(self.h, self.w * 4, &self.px)?;
            frame.Commit()?;
            encoder.Commit()?;
            let mut stat = STATSTG::default();
            stream.Stat(&mut stat, STATFLAG_NONAME)?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            let mut out = vec![0; stat.cbSize as usize];
            let mut read = 0;
            stream.Read(out.as_mut_ptr() as *mut _, out.len() as u32, Some(&mut read)).ok()?;
            out.truncate(read as usize);
            Ok(out)
        }
    }
}

/// Writes a new file, never over another one.
pub fn save_new(dir: &Path, stem: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{stem}.png") } else { format!("{stem} ({n}).png") });
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes) {
                    drop(f);
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

// ---- the text ---------------------------------------------------------------

pub struct Word {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
}

/// The words with tabs between columns, if they clearly form them.
pub fn table(mut words: Vec<Word>) -> Option<String> {
    words.sort_by(|a, b| (a.y + a.h / 2.).total_cmp(&(b.y + b.h / 2.)));
    let mut rows: Vec<Vec<Word>> = vec![];
    for w in words {
        match rows.last_mut() {
            Some(r) if (w.y + w.h / 2. - (r[0].y + r[0].h / 2.)).abs() < r[0].h.max(w.h) * 0.6 => r.push(w),
            _ => rows.push(vec![w]),
        }
    }
    let mut heights: Vec<f32> = rows.iter().flatten().map(|w| w.h).collect();
    heights.sort_by(f32::total_cmp);
    let h = *heights.get(heights.len() / 2)?;
    // Each cell: left, right and text.
    let rows: Vec<Vec<(f32, f32, String)>> = rows
        .into_iter()
        .map(|mut r| {
            r.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut cells: Vec<(f32, f32, String)> = vec![];
            for w in r {
                match cells.last_mut() {
                    // A space is about a third of the height; a column is further.
                    Some(c) if w.x - c.1 < h * 1.2 => {
                        c.1 = w.x + w.w;
                        c.2 = format!("{} {}", c.2, w.text);
                    }
                    _ => cells.push((w.x, w.x + w.w, w.text)),
                }
            }
            cells
        })
        .collect();
    let columns = rows.iter().map(Vec::len).filter(|n| *n > 1).max_by_key(|n| rows.iter().filter(|r| r.len() == *n).count())?;
    let whole: Vec<_> = rows.iter().filter(|r| r.len() == columns).collect();
    if whole.len() < 2 || whole.len() * 3 < rows.len() * 2 {
        return None;
    }
    let spread = |i: usize, f: fn(&(f32, f32, String)) -> f32| {
        let all = whole.iter().map(|r| f(&r[i]));
        all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
    };
    // Aligned at the left, at the right (numbers) or in the middle.
    let aligned = |i| spread(i, |c| c.0).min(spread(i, |c| c.1)).min(spread(i, |c| (c.0 + c.1) / 2.)) < h * 1.5;
    (0..columns).all(aligned).then(|| rows.iter().map(|r| r.iter().map(|c| c.2.as_str()).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n"))
}

/// Text in a picture, read by Windows on this PC. None if no language for it is installed.
/// Waits, so it goes on a thread of its own, with COM for many threads.
pub fn read_text(pic: &Pic) -> windows::core::Result<Option<String>> {
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else { return Ok(None) };
    if pic.w == 0 || pic.h == 0 {
        return Ok(Some(String::new()));
    }
    let max = OcrEngine::MaxImageDimension()?;
    let long = pic.w.max(pic.h);
    // Small letters are read better twice as big.
    let k = if long > max { max as f32 / long as f32 } else if long * 2 <= max.min(2400) { 2. } else { 1. };
    let scaled;
    let pic = if k == 1. {
        pic
    } else {
        scaled = pic.resize(((pic.w as f32 * k) as u32).max(1), ((pic.h as f32 * k) as u32).max(1));
        &scaled
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(&pic.px)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, pic.w as i32, pic.h as i32)?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let (mut lines, mut words) = (vec![], vec![]);
    for line in result.Lines()? {
        lines.push(line.Text()?.to_string_lossy());
        for word in line.Words()? {
            let WinRect { X, Y, Width, Height } = word.BoundingRect()?;
            words.push(Word { x: X, y: Y, w: Width, h: Height, text: word.Text()?.to_string_lossy() });
        }
    }
    Ok(Some(table(words).unwrap_or_else(|| lines.join("\n"))))
}

/// `base` followed by the first characters of `text`, safe to put in an address.
pub fn address(base: &str, text: &str) -> String {
    let mut out = base.to_string();
    for b in text.trim().chars().take(SENT).collect::<String>().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn search_address(text: &str) -> String {
    address("https://duckduckgo.com/?q=", text)
}

pub fn translate_address(text: &str) -> String {
    let to = lang::LANGS.iter().find(|l| l.0 == lang::current()).map_or("en", |l| if l.1 == "zh" { "zh-CN" } else { l.1 });
    address(&format!("https://translate.google.com/?sl=auto&tl={to}&op=translate&text="), text)
}

// ---- the bar next to the part chosen ----------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Copy,
    Save,
    Read,
    Search,
    Close,
    /// An arrow pressed on the bar moves the rectangle too.
    Arrow(VIRTUAL_KEY, bool),
}

pub struct Bar {
    pub send: Box<dyn Fn(Act)>,
    /// Said instead of the buttons after saving, or if something failed.
    pub said: Rc<std::cell::RefCell<Option<(String, bool)>>>,
    pub closing: Option<f64>,
    pub focused: bool,
}

impl Bar {
    fn buttons() -> [(Act, char, &'static str, &'static str, &'static str); 5] {
        [
            (Act::Copy, '\u{E8C8}', tr("Copy", "Copiar"), tr("Copy the picture", "Copiar la imagen"), ""),
            (Act::Save, '\u{E74E}', tr("Save", "Guardar"), tr("Save the picture", "Guardar la imagen"), ""),
            (Act::Read, '\u{E8D2}', tr("Read text", "Leer texto"), tr("Read the text, on this PC", "Leer el texto, en este PC"), ""),
            (Act::Search, '\u{E774}', tr("Search web", "En la web"), tr("Search its text on the web", "Buscar su texto en la web"), tr("Sends the text to your browser.", "Envía el texto a tu navegador.")),
            (Act::Close, '\u{E711}', tr("Close", "Cerrar"), tr("Close", "Cerrar"), ""),
        ]
    }
}

impl Panel for Bar {
    fn size(&mut self, ui: &mut Ui) -> (f32, f32) {
        let width: f32 = Self::buttons().iter().map(|b| tile_width(ui, b.2)).sum();
        (width + 12., tile_height(1) + 12.)
    }
    fn key(&mut self, vk: u16, shift: bool) {
        match VIRTUAL_KEY(vk) {
            VK_ESCAPE => (self.send)(Act::Close),
            k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => (self.send)(Act::Arrow(k, shift)),
            _ => {}
        }
    }
}

impl View for Bar {
    fn view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        let said = self.said.borrow().clone();
        if let Some((text, done)) = said {
            ui.say(&text, BODY, 12., h / 2., w - 24., ui.th.ink);
            ui.node(id_of(3, "said"), rect(0., 0., w, h), Role::Alert, &text, true, 0);
            if done {
                let at = *self.closing.get_or_insert(ui.now + 1800.);
                if ui.now >= at {
                    (self.send)(Act::Close);
                } else {
                    ui.wake_at(at);
                }
            }
            return;
        }
        let mut x = 6.;
        for (act, glyph, label, name, tip) in Self::buttons() {
            let width = tile_width(ui, label);
            let id = id_of(3, name);
            ui.label = (name.to_string(), tip.to_string());
            if tile(ui, id, rect(x, 6., width, h - 12.), glyph, label) {
                (self.send)(act);
            }
            ui.label = Default::default();
            if !self.focused && act == Act::Copy {
                ui.set_focus(id, true);
                self.focused = true;
            }
            x += width;
        }
    }
}

// ---- the text read ----------------------------------------------------------

pub enum Reading {
    /// Not started: it needs the window, to tell it when it is done.
    Waiting(Pic),
    Running(Receiver<Result<Option<String>, String>>),
    Done(Result<Option<String>, String>),
}

/// The window with the text, to correct it, copy it or look it up.
pub struct Panelled {
    pub reading: Reading,
    pub text: String,
    /// Asked to search as soon as it is read.
    pub search: bool,
    pub theme: crate::ui::theme::Mode,
    pub material: Material,
    pub open: fn(&str),
}

impl View for Panelled {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(self.theme);
        ui.material = self.material;
        let (w, h) = ui.size;
        if matches!(self.reading, Reading::Waiting(_)) {
            let (tx, rx) = std::sync::mpsc::channel();
            let waker = ui.waker;
            if let Reading::Waiting(pic) = std::mem::replace(&mut self.reading, Reading::Running(rx)) {
                // A thread of its own: waiting for Windows' reader on the window's would stop it.
                std::thread::spawn(move || {
                    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    let _ = tx.send(read_text(&pic).map_err(|e| e.message()));
                    if com.is_ok() {
                        unsafe { CoUninitialize() };
                    }
                    waker.wake();
                });
            }
        }
        if let Reading::Running(rx) = &self.reading
            && let Ok(done) = rx.try_recv()
        {
            if let Ok(Some(text)) = &done {
                self.text = text.clone();
                if std::mem::take(&mut self.search) && !text.trim().is_empty() {
                    (self.open)(&search_address(text));
                }
            }
            self.reading = Reading::Done(done);
        }
        if ui.shortcut(VK_ESCAPE, false) {
            ui.close = true;
        }
        ui.label = Default::default();
        let title = tr("Text in the picture", "Texto de la imagen");
        ui.heading(title, Style { size: 17., ..TITLE }, 20., 26., w - 180.);
        let top = window_top();
        let note = match &self.reading {
            Reading::Waiting(_) | Reading::Running(_) => Some(tr("Reading…", "Leyendo…").to_string()),
            Reading::Done(Ok(None)) => Some(tr(
                "Windows has no language for reading text. Add one in Settings > Time & language > Language & region.",
                "Windows no tiene ningún idioma para leer texto. Añade uno en Configuración > Hora e idioma > Idioma y región.",
            ).to_string()),
            Reading::Done(Err(e)) => Some(format!("{} {e}", tr("The text could not be read:", "No se pudo leer el texto:"))),
            Reading::Done(Ok(Some(_))) if self.text.is_empty() => Some(tr("No text was found in that part.", "No se ha encontrado texto en esa parte.").to_string()),
            _ => None,
        };
        if let Some(note) = note {
            ui.paragraph(&note, BODY, 20., top, w - 40., ui.th.ink);
            ui.node(id_of(4, "note"), rect(20., top, w - 40., h - top), Role::Alert, &note, true, 0);
            ui.caption_buttons();
            return;
        }
        let small = tr(
            "Search and Translate open your browser with the text in the address (the first 1,500 characters).",
            "Buscar y Traducir abren tu navegador con el texto en la dirección (los primeros 1.500 caracteres).",
        );
        let small_h = ui.paragraph_height(small, CAPTION, w - 40.);
        let buttons = [(tr("Copy all", "Copiar todo"), '\u{E8C8}'), (tr("Search web", "Buscar en la web"), '\u{E774}'), (tr("Translate", "Traducir"), '\u{F2B7}')];
        // In as many rows as they need.
        let mut places = vec![];
        let (mut x, mut y) = (20., 0.);
        for (label, glyph) in buttons {
            let bw = ui.button_width(label, Some(glyph)).min(w - 40.);
            if x + bw > w - 20. && x > 20. {
                (x, y) = (20., y + ROW + 8.);
            }
            places.push(rect(x, y, bw, ROW));
            x += bw + 8.;
        }
        let foot = h - 16. - small_h;
        let row_top = foot - 10. - (y + ROW);
        let id = id_of(4, "text");
        ui.label = (title.to_string(), String::new());
        let area = rect(20., top, w - 40., (row_top - 12. - top).max(40.));
        if let Typed::Changed(t) | Typed::Done(t) = ui.text_box(id, area, &self.text, BoxOpts { lines: true, ..Default::default() }) {
            self.text = t;
        }
        ui.label = Default::default();
        for (i, ((label, glyph), r)) in buttons.iter().zip(places).enumerate() {
            let r = rect(r.x, row_top + r.y, r.w, r.h);
            let kind = if i == 0 { Kind::Accent } else { Kind::Standard };
            if ui.button(id_of(4, i), r, label, Some(*glyph), kind, !self.text.trim().is_empty()) {
                match i {
                    0 => ui.copy(&self.text),
                    1 => (self.open)(&search_address(&self.text)),
                    _ => (self.open)(&translate_address(&self.text)),
                }
            }
        }
        ui.paragraph(small, CAPTION, 20., foot, w - 40., ui.th.ink2);
        ui.node(id_of(4, "small"), rect(20., foot, w - 40., small_h), Role::Text, small, true, 0);
        ui.caption_buttons();
    }
}

/// Where the contents start, under the title.
fn window_top() -> f32 {
    26. + Style { size: 17., ..TITLE }.line() / 2. + 14.
}

#[cfg(not(test))]
mod screen;
#[cfg(not(test))]
pub(crate) use screen::screenshots;
#[cfg(not(test))]
pub use screen::run;

#[cfg(test)]
mod tests;
