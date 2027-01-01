//! The window of files: what fills the disk, and downloaded, large and duplicate files.
use super::{storage::{bar, kinds}, *};
use crate::files::{self, Bin, Breakdown, Download, Item, Outcome, Progress, Type};
use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, atomic::Ordering::Relaxed},
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Work that can be cancelled, and what it found.
struct Scan<T> {
    job: Option<(Job<T>, Arc<Progress>)>,
    done: Option<T>,
    cancelled: bool,
}

impl<T> Default for Scan<T> {
    fn default() -> Self {
        Self { job: None, done: None, cancelled: false }
    }
}

impl<T: Send + 'static> Scan<T> {
    fn start(&mut self, ui: &Ui, f: impl FnOnce(&Progress) -> T + Send + 'static) {
        let progress = Arc::new(Progress::default());
        let shared = progress.clone();
        (self.done, self.cancelled, self.job) = (None, false, Some((Job::start(ui, move || f(&shared)), progress)));
    }
    /// Whether it has just ended.
    fn poll(&mut self) -> bool {
        let Some(done) = self.job.as_ref().and_then(|(job, _)| job.take()) else { return false };
        (self.done, self.job) = (Some(done), None);
        true
    }
    fn cancel(&mut self) {
        if let Some((_, p)) = self.job.take() {
            p.stop.store(true, Relaxed);
            self.cancelled = true;
        }
    }
    fn wanted(&self) -> bool {
        self.job.is_none() && self.done.is_none() && !self.cancelled
    }
}

/// What the user did to one of the three lists.
#[derive(Default)]
struct List {
    ticked: HashSet<PathBuf>,
    /// The column it is sorted by, and whether downwards.
    sort: (usize, bool),
    kind: Option<Type>,
    /// The web site to show only; `Some(None)` is the files without one.
    from: Option<Option<String>>,
    /// The lines of the table: (file, None), or in duplicates (group, copy) and (group, None) for its title.
    lines: Option<Vec<(usize, Option<usize>)>>,
    /// The line the keyboard is on.
    cursor: usize,
    /// First line in sight and how many fit, to follow the keyboard.
    sight: (usize, usize),
}

const SIZES: [u64; 4] = [50 << 20, 100 << 20, 500 << 20, 1 << 30];
const TABS: [(Page, char); 4] = [(Page::Disk, '\u{EB05}'), (Page::Downloads, '\u{E896}'), (Page::Large, '\u{E7C3}'), (Page::Duplicates, '\u{E8C8}')];

/// Height of a line of the table, and of a control: they grow with the text.
fn line_height() -> f32 {
    (CAPTION.line() + 16.).max(34.)
}
fn tall() -> f32 {
    (BODY.line() + 8.).max(ROW)
}

pub struct FilesWindow {
    world: World,
    settings: Settings,
    logo: Option<Image>,
    tab: Page,
    /// Reads the PC when a tab opens. Not in the tests that bring their own data.
    live: bool,
    /// The rail shows the names too.
    wide: bool,
    disk: Scan<Option<Breakdown>>,
    downloads: Scan<Vec<Download>>,
    large: Scan<Vec<Item>>,
    copies: Scan<Vec<Vec<Item>>>,
    lists: [List; 3],
    /// Which of `SIZES` a large file has to reach.
    at_least: usize,
    removing: Scan<Outcome>,
    removing_of: usize,
    outcome: Option<Outcome>,
    /// The user tried to tick the last copy.
    refused: bool,
}

/// Day of a time as Windows counts it, where the user is.
fn date(written: u64) -> String {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*};
    let time = FILETIME { dwLowDateTime: written as u32, dwHighDateTime: (written >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let ok = unsafe { FileTimeToSystemTime(&time, &mut utc).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local)) };
    match ok {
        Ok(()) => lang::date(local.wYear.into(), local.wMonth.into(), local.wDay.into()),
        Err(_) => String::new(),
    }
}

/// Shows the file in File Explorer.
fn reveal(path: &Path) {
    #[cfg(not(test))]
    {
        use windows::{Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}, core::{PCWSTR, w}};
        let what = sys::wide(&format!("/select,\"{}\"", path.display()));
        unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), PCWSTR(what.as_ptr()), None, SW_SHOWNORMAL) };
    }
    #[cfg(test)]
    let _ = path;
}

fn kind_name(kind: Type) -> &'static str {
    match kind {
        Type::Document => tr("Documents", "Documentos"),
        Type::Picture => tr("Pictures", "Imágenes"),
        Type::Compressed => tr("Compressed", "Comprimidos"),
        Type::Video => tr("Videos", "Vídeos"),
        Type::Audio => tr("Audio", "Audio"),
        Type::App => tr("Apps", "Instaladores"),
        Type::Other => tr("Other", "Otros"),
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn files_count(n: usize) -> String {
    count(n, ("file", "archivo"), ("files", "archivos"))
}

/// Text that may be longer than its place, such as a name: cut with an ellipsis.
fn data(ui: &mut Ui, s: &str, x: f32, cy: f32, w: f32, c: Argb) {
    if w < 12. {
        return;
    }
    let l = ui.text.layout(s, CAPTION, w);
    ui.put(&l, x, cy - l.h / 2., c);
}

/// Filters in a row that wraps. Returns the one picked and the height taken.
fn chips(ui: &mut Ui, x: f32, y: f32, w: f32, labels: &[&str], chosen: usize) -> (Option<usize>, f32) {
    let group = id_of(1, "chips");
    let h = (BODY.line() + 6.).max(28.);
    let (mut at, mut row, mut picked) = (0., 0., None);
    for (i, label) in labels.iter().enumerate() {
        let cw = ui.measure(label, BODY) + 24.;
        if at > 0. && at + cw > w {
            (at, row) = (0., row + h + 6.);
        }
        let r = rect(x + at, y + row, cw, h);
        at += cw + 6.;
        let (id, on) = (id_of(group, i), i == chosen);
        let st = ui.node(id, r, Role::Choice(on), label, true, group);
        ui.fill(r, 14., if on { ui.th.accent } else if st.hover { ui.th.control_hover } else { ui.th.control });
        ui.stroke(r, 14., ui.th.control_line, 1.);
        ui.centered(label, BODY, r.inset(6., 0.), if on { ui.th.on_accent } else { ui.th.ink });
        ui.ring(st, r, 14.);
        if ui.clicked(id) && !on {
            picked = Some(i);
        }
    }
    (picked, row + h)
}

impl FilesWindow {
    pub fn new(world: World, page: Page, logo: Option<Image>) -> Self {
        let settings = Settings::load(&world.dir);
        lang::set(settings.lang);
        let mut lists: [List; 3] = Default::default();
        (lists[0].sort, lists[1].sort) = ((1, true), (2, true));
        let tab = if TABS.iter().any(|t| t.0 == page) { page } else { Page::Disk };
        Self {
            world,
            settings,
            logo,
            tab,
            live: true,
            wide: false,
            disk: Default::default(),
            downloads: Default::default(),
            large: Default::default(),
            copies: Default::default(),
            lists,
            at_least: 1,
            removing: Default::default(),
            removing_of: 0,
            outcome: None,
            refused: false,
        }
    }

    fn show(&mut self, tab: Page) {
        if tab != self.tab && TABS.iter().any(|t| t.0 == tab) {
            self.tab = tab;
            (self.outcome, self.refused) = (None, false);
        }
    }

    /// The list of the tab, if it has one.
    fn index(&self) -> Option<usize> {
        match self.tab {
            Page::Downloads => Some(0),
            Page::Large => Some(1),
            Page::Duplicates => Some(2),
            _ => None,
        }
    }

    fn scan(&mut self, ui: &Ui) {
        let Some(places) = self.world.files.clone() else { return };
        match self.tab {
            Page::Downloads => self.downloads.start(ui, move |p| files::downloads(&places, p)),
            Page::Large => self.large.start(ui, move |p| files::large(&places, files::SMALLEST_LARGE, p)),
            Page::Duplicates => self.copies.start(ui, move |p| files::duplicates(&places, p)),
            _ => self.disk.start(ui, move |p| files::breakdown(&places, p)),
        }
    }

    fn poll(&mut self) {
        self.disk.poll();
        for (i, ended) in [self.downloads.poll(), self.large.poll(), self.copies.poll()].into_iter().enumerate() {
            if ended {
                let list = &mut self.lists[i];
                (list.lines, list.cursor) = (None, 0);
                list.ticked.clear();
            }
        }
        if self.removing.poll()
            && let Some(o) = self.removing.done.take()
        {
            self.forget(&o.moved);
            self.outcome = Some(o);
        }
    }

    /// Drops from every list what is not there any more.
    fn forget(&mut self, moved: &[PathBuf]) {
        let gone: HashSet<&PathBuf> = moved.iter().collect();
        if gone.is_empty() {
            return;
        }
        if let Some(v) = &mut self.downloads.done {
            v.retain(|d| !gone.contains(&d.item.path));
        }
        if let Some(v) = &mut self.large.done {
            v.retain(|i| !gone.contains(&i.path));
        }
        if let Some(v) = &mut self.copies.done {
            v.iter_mut().for_each(|g| g.retain(|i| !gone.contains(&i.path)));
            v.retain(|g| g.len() > 1);
        }
        for list in &mut self.lists {
            list.ticked.retain(|p| !gone.contains(p));
            list.lines = None;
        }
        // It is measured again the next time it is looked at.
        self.disk = Default::default();
    }

    fn item(&self, list: usize, line: (usize, Option<usize>)) -> Option<&Item> {
        match list {
            0 => self.downloads.done.as_ref()?.get(line.0).map(|d| &d.item),
            1 => self.large.done.as_ref()?.get(line.0),
            _ => self.copies.done.as_ref()?.get(line.0)?.get(line.1?),
        }
    }

    /// The folder of a file, from the user's.
    fn folder(&self, path: &Path) -> String {
        let parent = path.parent().unwrap_or(path);
        let short = self.world.files.as_ref().and_then(|f| parent.strip_prefix(&f.home).ok()).unwrap_or(parent);
        if short.as_os_str().is_empty() { tr("Your folder", "Tu carpeta").into() } else { short.display().to_string() }
    }

    /// The last column: where it is, or for a download where it came from.
    fn place(&self, list: usize, line: (usize, Option<usize>)) -> String {
        if list == 0 {
            let from = self.downloads.done.as_ref().and_then(|v| v.get(line.0)).and_then(|d| d.from.clone());
            return from.unwrap_or_else(|| tr("Unknown", "Desconocido").into());
        }
        self.item(list, line).map(|i| self.folder(&i.path)).unwrap_or_default()
    }

    /// The lines that pass the filters, in order.
    fn lines(&self, list: usize) -> Vec<(usize, Option<usize>)> {
        let state = &self.lists[list];
        if list == 2 {
            let groups = self.copies.done.iter().flatten().enumerate();
            return groups.flat_map(|(g, v)| std::iter::once((g, None)).chain((0..v.len()).map(move |i| (g, Some(i))))).collect();
        }
        let mut lines: Vec<(usize, Option<usize>)> = if list == 0 {
            let all = self.downloads.done.iter().flatten().enumerate();
            let fits = |d: &Download| state.kind.is_none_or(|k| d.kind == k) && state.from.as_ref().is_none_or(|f| d.from == *f);
            all.filter(|(_, d)| fits(d)).map(|(i, _)| (i, None)).collect()
        } else {
            let all = self.large.done.iter().flatten().enumerate();
            let fits = |f: &Item| f.size >= SIZES[self.at_least] && state.kind.is_none_or(|k| Type::of(&f.path) == k);
            all.filter(|(_, f)| fits(f)).map(|(i, _)| (i, None)).collect()
        };
        let (column, down) = state.sort;
        let item = |l: &(usize, Option<usize>)| self.item(list, *l);
        match column {
            1 => lines.sort_by_key(|l| item(l).map(|i| i.written)),
            2 => lines.sort_by_key(|l| item(l).map(|i| i.size)),
            0 => lines.sort_by_cached_key(|l| item(l).map(|i| name_of(&i.path).to_lowercase())),
            _ => lines.sort_by_cached_key(|l| self.place(list, *l).to_lowercase()),
        }
        if down {
            lines.reverse();
        }
        lines
    }

    /// What is ticked among what is shown: a filter never leaves something chosen out of sight.
    fn chosen(&self, list: usize) -> Vec<Item> {
        let state = &self.lists[list];
        state.lines.iter().flatten().filter_map(|l| self.item(list, *l)).filter(|i| state.ticked.contains(&i.path)).cloned().collect()
    }

    fn flip(&mut self, list: usize, line: (usize, Option<usize>)) {
        let Some(path) = self.item(list, line).map(|i| i.path.clone()) else { return };
        self.refused = false;
        if self.lists[list].ticked.remove(&path) {
            return;
        }
        if list == 2
            && let Some(group) = self.copies.done.as_ref().and_then(|v| v.get(line.0))
            && group.iter().all(|i| i.path == path || self.lists[2].ticked.contains(&i.path))
        {
            (self.refused, self.outcome) = (true, None);
            return;
        }
        self.lists[list].ticked.insert(path);
    }

    /// In each group, every copy but the newest or the oldest.
    fn tick_copies(&mut self, keep_newest: bool) {
        self.refused = false;
        let ticked = &mut self.lists[2].ticked;
        ticked.clear();
        for group in self.copies.done.iter().flatten() {
            // They come with the newest first.
            let keep = if keep_newest { 0 } else { group.len() - 1 };
            ticked.extend(group.iter().enumerate().filter(|(i, _)| *i != keep).map(|(_, f)| f.path.clone()));
        }
    }

    fn remove(&mut self, ui: &Ui, list: usize) {
        let Some(places) = &self.world.files else { return };
        let roots = [if list == 0 { places.downloads.clone() } else { places.home.clone() }];
        #[cfg(not(test))]
        let real = Bin::Windows;
        #[cfg(test)]
        let real = Bin::Folder(self.world.dir.join("bin"));
        let bin = self.world.sandbox.as_ref().map_or(real, |d| Bin::Folder(d.join("bin")));
        let items = self.chosen(list);
        self.removing_of = items.len();
        self.outcome = None;
        if list == 2 {
            let groups = self.copies.done.clone().unwrap_or_default();
            let chosen: HashSet<PathBuf> = items.into_iter().map(|i| i.path).collect();
            self.removing.start(ui, move |p| files::recycle_copies(&roots, &groups, &chosen, &bin, p));
        } else {
            self.removing.start(ui, move |p| files::recycle(&roots, &items, &bin, p));
        }
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        let cy = window::CAPTION / 2.;
        if let Some(logo) = &self.logo {
            ui.image(rect(18., cy - 10., 20., 20.), logo);
        }
        let w = ui.say("RustyManager", CAPTION, 50., cy, 160., ui.th.ink);
        if self.world.sandbox.is_some() {
            ui.pill(62. + w, cy, tr("Test folder", "Carpeta de pruebas"), Some(ui.th.warn), false);
        }
        ui.label = Default::default();
        ui.caption_buttons();
    }

    fn rail(&mut self, ui: &mut Ui, w: f32) {
        ui.label = Default::default();
        let more = id_of(1, "more");
        let name = if self.wide { tr("Hide the names", "Ocultar los nombres") } else { tr("Show the names", "Mostrar los nombres") };
        let y = window::CAPTION + 4.;
        ui.label = (name.into(), String::new());
        let item = (BODY.line() + 10.).max(38.);
        if ui.button(more, rect(6., y, 40., 36.), "", Some('\u{E700}'), Kind::Subtle, true) {
            self.wide = !self.wide;
        }
        ui.label = Default::default();
        ui.tip(more, name);
        for (i, (page, glyph)) in TABS.into_iter().enumerate() {
            let label = match page {
                Page::Disk => tr("Disk", "Disco"),
                Page::Downloads => tr("Downloads", "Descargas"),
                Page::Large => tr("Large files", "Grandes"),
                _ => tr("Duplicates", "Duplicados"),
            };
            if ui.nav(id_of(1, ("tab", i)), rect(6., y + 44. + i as f32 * (item + 4.), w - 12., item), glyph, label, self.tab == page, id_of(1, "tabs")) {
                self.show(page);
            }
        }
    }

    /// Title, what is going on and the button to stop or to look again. Returns where it ends.
    fn header(&mut self, ui: &mut Ui, x: f32, w: f32) -> f32 {
        let working = match self.tab {
            _ if self.removing.job.is_some() => self.removing.job.as_ref().map(|j| j.1.clone()),
            Page::Downloads => self.downloads.job.as_ref().map(|j| j.1.clone()),
            Page::Large => self.large.job.as_ref().map(|j| j.1.clone()),
            Page::Duplicates => self.copies.job.as_ref().map(|j| j.1.clone()),
            _ => self.disk.job.as_ref().map(|j| j.1.clone()),
        };
        ui.label = Default::default();
        let label = if working.is_some() { tr("Cancel", "Cancelar") } else { tr("Scan again", "Analizar otra vez") };
        let bw = ui.button_width(label, None) + 8.;
        let y = window::CAPTION;
        let title = Style { size: 20., ..TITLE };
        // A title that needs the whole line sends the button down beside the subtitle.
        let low = ui.measure(self.tab.title(), title) > w - bw - 12.;
        let button_y = if low { y + 6. + title.line() } else { y + 8. };
        if ui.button(id_of(1, "scan"), rect(x + w - bw, button_y, bw, tall()), label, None, Kind::Standard, self.world.files.is_some()) {
            if working.is_none() {
                self.outcome = None;
                self.scan(ui);
            } else if self.removing.job.is_some() {
                // What is moved already stays in the bin, so its result is still wanted.
                self.removing.job.iter().for_each(|j| j.1.stop.store(true, Relaxed));
            } else {
                match self.tab {
                    Page::Downloads => self.downloads.cancel(),
                    Page::Large => self.large.cancel(),
                    Page::Duplicates => self.copies.cancel(),
                    _ => self.disk.cancel(),
                }
            }
        }
        ui.heading(self.tab.title(), title, x, y + 4. + title.line() / 2., if low { w } else { w - bw - 12. });
        let sub = y + 6. + title.line();
        let (text, fraction) = match &working {
            _ if self.world.files.is_none() => (tr("Your folders could not be found.", "No se han encontrado tus carpetas.").to_string(), None),
            Some(p) if self.removing.job.is_some() => {
                (tr("Moving to the Recycle Bin…", "Moviendo a la Papelera…").to_string(), Some(p.files.load(Relaxed) as f32 / self.removing_of.max(1) as f32))
            }
            Some(p) => {
                let at = p.at.lock().map(|a| a.display().to_string()).unwrap_or_default();
                let used = self.world.files.as_ref().filter(|_| self.tab == Page::Disk).and_then(|f| files::space(&f.disk)).map(|(t, f)| t - f);
                (format!("{} · {at}", files_count(p.files.load(Relaxed))), used.map(|u| (p.bytes.load(Relaxed) as f32 / u.max(1) as f32).min(1.)))
            }
            None => (
                match self.tab {
                    Page::Downloads => tr("The files in your Downloads folder", "Los archivos de tu carpeta Descargas"),
                    Page::Large => tr("The big files in your folder", "Los archivos grandes de tu carpeta"),
                    Page::Duplicates => tr("Copies of 1 MB or more in your folder", "Copias de 1 MB o más en tu carpeta"),
                    _ => tr("How the system disk is used", "En qué se usa el disco del sistema"),
                }
                .to_string(),
                None,
            ),
        };
        let line = CAPTION.line();
        data(ui, &text, x, sub + line / 2., w - bw - 12., ui.th.ink2);
        ui.node(id_of(1, "status"), rect(x, sub, w - bw - 12., line), Role::Text, &text, true, 0);
        let end = sub + if low { line.max(tall()) } else { line } + 8.;
        if working.is_some() {
            let track = rect(x, end - 4., w, 2.);
            ui.fill(track, 1., ui.th.line);
            let part = match fraction {
                Some(f) => rect(track.x, track.y, w * f, 2.),
                None => {
                    let at = if ui.motion { (ui.now % 1600. / 1600.) as f32 } else { 0.4 };
                    rect(track.x + (w - w / 4.) * at, track.y, w / 4., 2.)
                }
            };
            ui.fill(part, 1., ui.th.accent);
            ui.wake_at(ui.now + if ui.motion { 16. } else { 250. });
        }
        end + 6.
    }

    fn disk_tab(&mut self, ui: &mut Ui, area: Rect) {
        let Some(places) = &self.world.files else { return };
        let known = self.disk.done.flatten();
        let measuring = self.disk.job.as_ref().map(|j| j.1.clone());
        let space = known.map(|b| (b.total, b.free)).or_else(|| self.live.then(|| files::space(&places.disk)).flatten());
        let mut go = None;
        ui.scroll_area(id_of(1, "disk"), rect(area.x - 4., area.y, area.w + 24., area.h), |ui, top| {
            let (x, w) = (area.x, area.w);
            let mut y = top + 4.;
            // What has been counted so far, while there is more to come.
            let known = known.or_else(|| Some(measuring.as_ref()?.so_far(space?)));
            if let Some((total, free)) = space {
                let line = format!("{} {} {}, {} {}", size(total.saturating_sub(free)), tr("used of", "usados de"), size(total), size(free), tr("free", "libres"));
                ui.say_whole(&line, x, y + BODY.line() / 2., w, ui.th.ink);
                ui.node(id_of(1, "space"), rect(x, y, w, BODY.line()), Role::Text, &line, true, 0);
                y += BODY.line() + 8.;
                bar(ui, id_of(1, "strip"), rect(x, y, w, 20.), (total, free), known.as_ref());
                y += 32.;
            }
            match known {
                Some(b) => {
                    let columns = if w >= 520. * text_scale() { 5 } else if w >= 300. * text_scale() { 3 } else { 2 };
                    let bw = (w - 8. * (columns - 1) as f32) / columns as f32;
                    let bh = 44. + BODY.line() + 2. * CAPTION.line();
                    for (i, ((glyph, name, color), bytes)) in kinds(&ui.th).into_iter().zip(b.parts).enumerate() {
                        let r = rect(x + (i % columns) as f32 * (bw + 8.), y + (i / columns) as f32 * (bh + 8.), bw, bh);
                        ui.card(r);
                        ui.fill(rect(r.x + 12., r.y + 1., r.w - 24., 3.), 1.5, color);
                        ui.icon(glyph, 18., r.x + 22., r.y + 22., ui.th.ink);
                        let percent = bytes as f64 * 100. / b.total.max(1) as f64;
                        let share = if percent > 0. && percent < 1. { "< 1 %".to_string() } else { format!("{percent:.0} %") };
                        let bytes = size(bytes);
                        let mut at = r.y + 36.;
                        ui.say_whole(name, r.x + 12., at + CAPTION.line() / 2., r.w - 20., ui.th.ink2);
                        at += CAPTION.line() + 2.;
                        ui.say(&bytes, STRONG, r.x + 12., at + BODY.line() / 2., r.w - 20., ui.th.ink);
                        at += BODY.line();
                        ui.say(&share, CAPTION, r.x + 12., at + CAPTION.line() / 2., r.w - 20., ui.th.ink2);
                        ui.node(id_of(1, ("part", i)), r, Role::Text, &format!("{name}, {bytes}, {share}"), true, 0);
                    }
                    y += (5usize.div_ceil(columns)) as f32 * (bh + 8.);
                }
                None => {
                    y += ui.paragraph(tr("Not measured yet.", "Todavía sin medir."), BODY, x, y, w, ui.th.ink2) + 8.;
                }
            }
            let mut c = Col { x, y, w, fade: ui.fade };
            cards::group(ui, &mut c, tr("Make room", "Hacer sitio"));
            for (page, glyph, desc) in [
                (Page::Downloads, '\u{E896}', tr("Installers and files you no longer need", "Instaladores y archivos que ya no necesitas")),
                (Page::Large, '\u{E7C3}', tr("The files that take up the most", "Los archivos que más ocupan")),
                (Page::Duplicates, '\u{E8C8}', tr("The same content more than once", "El mismo contenido más de una vez")),
                (Page::Cleanup, '\u{EA99}', tr("Temporary files and caches, in the other window", "Archivos temporales y cachés, en la otra ventana")),
            ] {
                if cards::link_card(ui, &mut c, Card { glyph: Some(glyph), title: page.title(), desc, control: 0. }, if page == Page::Cleanup { '\u{E8A7}' } else { '\u{E76C}' }) {
                    go = Some(page);
                }
            }
            c.y + 8.
        });
        match go {
            Some(Page::Cleanup) => drop(self.world.launch(&["--panel", Page::Cleanup.word()])),
            Some(page) => self.show(page),
            None => {}
        }
    }

    /// The filters above the table. Returns where they end.
    fn filters(&mut self, ui: &mut Ui, list: usize, x: f32, mut y: f32, w: f32) -> f32 {
        ui.label = Default::default();
        if list == 2 {
            let mut at = x;
            for (i, label) in [tr("Keep only the newest", "Dejar solo la más nueva"), tr("Keep only the oldest", "Dejar solo la más antigua"), tr("Untick all", "Desmarcar todo")].into_iter().enumerate() {
                let lw = ui.measure(label, BODY);
                if at > x && at + lw > x + w {
                    (at, y) = (x, y + BODY.line() + 12.);
                }
                if ui.link(id_of(1, ("copies", i)), at, y + BODY.line() / 2. + 3., label) {
                    match i {
                        2 => self.lists[2].ticked.clear(),
                        _ => self.tick_copies(i == 0),
                    }
                }
                at += lw + 20.;
            }
            return y + BODY.line() + 14.;
        }
        // Only the types and sites there are.
        let present: HashSet<Type> = match list {
            0 => self.downloads.done.iter().flatten().map(|d| d.kind).collect(),
            _ => self.large.done.iter().flatten().map(|f| Type::of(&f.path)).collect(),
        };
        let kinds: Vec<Type> = Type::ALL.into_iter().filter(|k| present.contains(k)).collect();
        let labels: Vec<&str> = std::iter::once(tr("All", "Todo")).chain(kinds.iter().map(|k| kind_name(*k))).collect();
        let chosen = self.lists[list].kind.and_then(|k| kinds.iter().position(|o| *o == k)).map_or(0, |i| i + 1);
        let (picked, h) = chips(ui, x, y, w, &labels, chosen);
        if let Some(i) = picked {
            self.lists[list].kind = i.checked_sub(1).map(|i| kinds[i]);
            self.lists[list].lines = None;
        }
        y += h + 8.;
        ui.label = (if list == 0 { tr("From", "Origen") } else { tr("Size", "Tamaño") }.into(), String::new());
        if list == 0 {
            let mut sites: Vec<Option<String>> = self.downloads.done.iter().flatten().map(|d| d.from.clone()).collect::<HashSet<_>>().into_iter().collect();
            sites.sort();
            let names: Vec<String> = std::iter::once(tr("Any source", "Cualquier origen").to_string())
                .chain(sites.iter().map(|s| s.clone().unwrap_or_else(|| tr("Unknown", "Desconocido").into())))
                .collect();
            let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            let chosen = self.lists[0].from.as_ref().and_then(|f| sites.iter().position(|s| s == f)).map_or(0, |i| i + 1);
            if let Some(i) = ui.dropdown(id_of(1, "from"), rect(x, y, (240. * text_scale()).min(w), tall()), &names, Some(chosen), true) {
                self.lists[0].from = i.checked_sub(1).map(|i| sites[i].clone());
                self.lists[0].lines = None;
            }
        } else {
            let names: Vec<String> = SIZES.iter().map(|s| fill(tr("Over {0}", "Más de {0}"), &[&size(*s).replace(".0", "").replace(",0", "")])).collect();
            let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            let dw = ui.dropdown_width(&names);
            if let Some(i) = ui.dropdown(id_of(1, "at-least"), rect(x, y, dw, tall()), &names, Some(self.at_least), true) {
                self.at_least = i;
                self.lists[1].lines = None;
            }
        }
        ui.label = Default::default();
        y + tall() + 8.
    }

    fn list_tab(&mut self, ui: &mut Ui, list: usize, area: Rect) {
        let (x, w) = (area.x, area.w);
        let (ready, scanning) = match list {
            0 => (self.downloads.done.is_some(), self.downloads.job.is_some()),
            1 => (self.large.done.is_some(), self.large.job.is_some()),
            _ => (self.copies.done.is_some(), self.copies.job.is_some()),
        };
        if ready && self.lists[list].lines.is_none() {
            let lines = self.lines(list);
            self.lists[list].lines = Some(lines);
        }
        let chosen = self.chosen(list);
        let bytes: u64 = chosen.iter().map(|i| i.size).sum();
        let text = format!("{}, {}", count(chosen.len(), ("chosen", "elegido"), ("chosen", "elegidos")), size(bytes));
        let label = tr("Move to the Recycle Bin…", "Mover a la Papelera…");
        let bw = (ui.button_width(label, Some('\u{E74D}')) + 16.).min(w);
        let beside = ui.measure(&text, BODY) <= w - bw - 12.;
        let above = if beside { 0. } else { BODY.line() + 4. };
        let foot = if ready { area.bottom() - tall() - above - 12. } else { area.bottom() };
        // What is above the table may leave it too little room in a short window: then all of it scrolls.
        let view = rect(x - 4., area.y, w + 20., (foot - area.y - 2.).max(0.));
        ui.scroll_area(id_of(1, ("list", list)), view, |ui, top| {
            let mut c = Col { x, y: top, w, fade: ui.fade };
            if let Some(o) = &self.outcome {
                outcome(ui, &mut c, o);
            }
            if self.refused {
                cards::info(ui, &mut c, Tone::Warn, tr("One copy of each group has to stay.", "De cada grupo tiene que quedar una copia."));
            }
            if !ready {
                let text = match scanning {
                    true => tr("Looking. Nothing is changed.", "Mirando. No se cambia nada."),
                    false => tr("Scan to see the files.", "Analiza para ver los archivos."),
                };
                cards::note(ui, &mut c, text);
                return c.y;
            }
            let y = self.filters(ui, list, x, c.y, w);
            if self.lists[list].lines.is_none() {
                let lines = self.lines(list);
                self.lists[list].lines = Some(lines);
            }
            let height = (view.h - (y - top) - 2.).max(tall() + 6. + line_height() * 3.);
            self.table(ui, list, rect(x, y, w, height));
            y + height + 2.
        });
        if !ready {
            return;
        }

        ui.label = Default::default();
        let by = foot + 4. + above;
        let (ty, tw) = if beside { (by, w - bw - 12.) } else { (foot + 2., w) };
        let th = if beside { tall() } else { BODY.line() };
        ui.say(&text, BODY, x, ty + th / 2., tw, ui.th.ink);
        ui.node(id_of(1, "chosen"), rect(x, ty, tw, th), Role::Text, &text, true, 0);
        let ask = id_of(1, "remove?");
        let idle = !chosen.is_empty() && self.removing.job.is_none();
        if ui.button(id_of(1, "remove"), rect(x + w - bw, by, bw, tall()), label, Some('\u{E74D}'), Kind::Accent, idle) {
            ui.open(ask, false);
            // Enter must not delete by accident.
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        if ui.is_open(ask) {
            let title = fill(tr("Move {0} to the Recycle Bin?", "¿Mover {0} a la Papelera?"), &[&files_count(chosen.len())]);
            let text = format!(
                "{} {}",
                size(bytes),
                tr("in total. You can get them back from the bin, and the space is freed when you empty it. A file that cannot go to the bin stays where it is.",
                    "en total. Puedes recuperarlos de la Papelera, y el espacio se libera al vaciarla. El archivo que no pueda ir a la Papelera se queda donde está."),
            );
            let dw = 460f32.min(ui.size.0 - 32.);
            let h = ui.paragraph_height(&text, BODY, dw - 48.);
            let buttons = [(tr("Move", "Mover"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
            let hit = ui.dialog(ask, &title, dw, h + 12., &buttons, |ui, r| {
                ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
                ui.node(id_of(ask, "text"), rect(r.x, r.y, r.w, h), Role::Text, &text, true, 0);
            });
            if hit.is_some() {
                ui.close_popup();
            }
            if hit == Some(0) {
                self.remove(ui, list);
            }
        }
    }

    /// Only the lines in sight are laid out, and the one the keyboard is on.
    fn table(&mut self, ui: &mut Ui, list: usize, r: Rect) {
        ui.card(r);
        let total = self.lists[list].lines.as_ref().map_or(0, Vec::len);
        let from = if list == 0 { tr("From", "Origen") } else { tr("Folder", "Carpeta") };
        let open_w = 36.;
        let name_x = r.x + 40.;
        let open_x = r.right() - open_w - 14.;
        let size_w = ui.button_width(tr("Size", "Tamaño"), Some('\u{E74B}')).max(ui.measure("1023 MB", CAPTION) + 8.) + 4.;
        let size_w = if open_x - name_x - size_w >= 100. { size_w } else { 0. };
        let date_w = ui.button_width(tr("Date", "Fecha"), Some('\u{E74B}')).max(ui.measure("00/00/0000", CAPTION) + 12.) + 4.;
        // The narrower the window or the larger the text, the fewer columns. The name keeps the most.
        let mut room = open_x - name_x - size_w - 4.;
        let least = ui.button_width(tr("Name", "Nombre"), Some('\u{E74B}')).max(150.);
        let date_w = if room - date_w >= least { date_w } else { 0. };
        room -= date_w;
        let place_w = (r.w * 0.24).floor().max(ui.button_width(from, Some('\u{E74B}')) + 4.);
        let place_w = if room - place_w >= least + 30. { place_w } else { 0. };
        let place_x = open_x - place_w - 4.;
        let size_x = place_x - size_w;
        let date_x = size_x - date_w;
        let name_w = date_x - name_x - 8.;

        ui.label = Default::default();
        let head = tall() + 6.;
        if list != 2 {
            let columns = [
                (tr("Name", "Nombre"), name_x, name_w),
                (tr("Date", "Fecha"), date_x, date_w),
                (tr("Size", "Tamaño"), size_x, size_w),
                (from, place_x, place_w),
            ];
            let (by, down) = self.lists[list].sort;
            for (i, (label, x, w)) in columns.into_iter().enumerate().filter(|(_, c)| c.2 > 0.) {
                let id = id_of(1, ("sort", i));
                let arrow = (by == i).then_some(if down { '\u{E74B}' } else { '\u{E74A}' });
                let bw = ui.button_width(label, arrow).min(w);
                if ui.button(id, rect(x - 8., r.y + 3., bw, tall()), label, arrow, Kind::Subtle, true) {
                    let state = &mut self.lists[list];
                    // Names and places read upwards first; dates and sizes, the largest first.
                    (state.sort, state.lines, state.cursor) = ((i, if by == i { !down } else { i == 1 || i == 2 }), None, 0);
                }
                if by == i && let Some(n) = ui.nodes.iter_mut().rfind(|n| n.id == id) {
                    n.help = if down { tr("Sorted downwards", "Ordenado de mayor a menor") } else { tr("Sorted upwards", "Ordenado de menor a mayor") }.into();
                }
            }
        }
        if self.lists[list].lines.is_none() {
            let lines = self.lines(list);
            self.lists[list].lines = Some(lines);
        }
        let head = if list == 2 { 4. } else { head };
        let view = rect(r.x + 1., r.y + head, r.w - 2., r.h - head - 2.);
        if total == 0 {
            let text = if list == 2 { tr("No duplicate files.", "No hay archivos duplicados.") } else { tr("No files to show.", "No hay archivos que mostrar.") };
            ui.centered(text, BODY, rect(view.x, view.y, view.w, view.h.min(60.)), ui.th.ink2);
            ui.node(id_of(1, "empty"), view, Role::Text, text, true, 0);
            return;
        }
        let id = id_of(1, ("table", list));
        let line_h = line_height();
        let row_of = |i: usize| id_of(id, ("row", i));
        let lines = self.lists[list].lines.take().unwrap_or_default();
        let mut cursor = self.lists[list].cursor.min(total - 1);
        let (first, fit) = self.lists[list].sight;
        let title = |i: usize| list == 2 && lines[i].1.is_none();
        if title(cursor) {
            cursor += 1;
        }
        if let Some((key, _)) = ui.key_for(row_of(cursor)) {
            let to = match key {
                VK_UP => Some((cursor.saturating_sub(1), false)),
                VK_DOWN => Some(((cursor + 1).min(total - 1), true)),
                VK_PRIOR => Some((cursor.saturating_sub(fit), false)),
                VK_NEXT => Some(((cursor + fit).min(total - 1), true)),
                VK_HOME => Some((0, true)),
                VK_END => Some((total - 1, false)),
                _ => None,
            };
            if let Some((mut to, downwards)) = to {
                ui.take_key();
                if title(to) {
                    to = if downwards || to == 0 { to + 1 } else { to - 1 };
                }
                cursor = to.min(total - 1);
                // The title of the first group comes into sight with its first copy.
                let top = if cursor == 1 && list == 2 { 0 } else { cursor };
                if top < first + 1 {
                    ui.scroll_to(id, top as f32 * line_h);
                } else if cursor + 1 >= first + fit {
                    ui.scroll_to(id, (cursor + 1) as f32 * line_h - view.h);
                }
                ui.set_focus(row_of(cursor), true);
            }
        }
        let (mut flip, mut open) = (None, None);
        ui.scroll_area(id, view, |ui, top| {
            let seen = ui.clip_rect();
            let from = ((seen.y - top) / line_h).max(0.) as usize;
            let until = (((seen.bottom() - top) / line_h).ceil().max(0.) as usize).min(total);
            self.lists[list].sight = (from, (view.h / line_h) as usize);
            let extra = (cursor < from || cursor >= until).then_some(cursor);
            for i in extra.into_iter().chain(from..until) {
                let line = lines[i];
                let y = top + i as f32 * line_h;
                let cy = y + line_h / 2.;
                if title(i) {
                    let Some(group) = self.copies.done.as_ref().and_then(|v| v.get(line.0)) else { continue };
                    let text = format!("{}, {} {}", count(group.len(), ("copy", "copia"), ("copies", "copias")), size(group[0].size), tr("each", "cada una"));
                    ui.fill(rect(view.x, y, view.w, line_h), 0., ui.th.hover);
                    let l = ui.text.layout(&text, STRONG, view.w - 24.);
                    ui.put(&l, view.x + 12., cy - l.h / 2., ui.th.ink);
                    ui.node(id_of(id, ("title", i)), rect(view.x, y, view.w, line_h), Role::Heading, &text, true, 0);
                    continue;
                }
                let Some(item) = self.item(list, line) else { continue };
                let (name, when, bytes, place) = (name_of(&item.path), date(item.written), size(item.size), self.place(list, line));
                let on = self.lists[list].ticked.contains(&item.path);
                let row = rect(view.x + 2., y, open_x - view.x - 6., line_h);
                let mut spoken = format!("{name}, {when}, {bytes}, {place}");
                // Two files of a group often share a name: the folder tells them apart.
                if list == 2 {
                    spoken = format!("{name}, {place}, {when}, {bytes}");
                }
                ui.label = Default::default();
                let st = ui.node(row_of(i), row, Role::Toggle(on), &spoken, true, id);
                if st.focus {
                    cursor = i;
                }
                if st.hover || on {
                    ui.fill(rect(view.x + 2., y + 1., view.w - 16., line_h - 2.), 4., ui.th.hover);
                }
                let tick = rect(r.x + 12., cy - 9., 18., 18.);
                if on {
                    ui.fill(tick, 4., ui.th.accent);
                    ui.icon('\u{E73E}', 11., tick.cx(), tick.cy(), ui.th.on_accent);
                } else {
                    ui.stroke(tick, 4., ui.th.strong_line, 1.);
                }
                data(ui, &name, name_x, cy, name_w, ui.th.ink);
                if date_w > 0. {
                    data(ui, &when, date_x, cy, date_w - 8., ui.th.ink2);
                }
                data(ui, &bytes, size_x, cy, size_w - 8., ui.th.ink2);
                if place_w > 0. {
                    data(ui, &place, place_x, cy, place_w - 4., ui.th.ink2);
                }
                ui.ring(st, row.inset(2., 3.), 4.);
                if ui.clicked(row_of(i)) {
                    flip = Some(line);
                }
                let go = id_of(id, ("open", i));
                let tip = tr("Open its folder", "Abrir su carpeta");
                ui.label = (format!("{name}: {tip}"), String::new());
                if ui.button(go, rect(open_x, y + 2., open_w, line_h - 4.), "", Some('\u{E838}'), Kind::Subtle, true) {
                    open = Some(item.path.clone());
                }
                ui.label = Default::default();
                ui.tip(go, tip);
                // One Tab stop for the button too: the one of the line the keyboard is on.
                if i != cursor && let Some(n) = ui.nodes.iter_mut().rfind(|n| n.id == go) {
                    n.focusable = false;
                }
            }
            top + total as f32 * line_h
        });
        self.lists[list].cursor = cursor;
        self.lists[list].lines = Some(lines);
        if let Some(line) = flip {
            self.flip(list, line);
            // What was drawn is from before the click.
            ui.wake_at(ui.now);
        }
        if let Some(path) = open {
            reveal(&path);
        }
    }
}

fn outcome(ui: &mut Ui, c: &mut Col, o: &Outcome) {
    let n = o.moved.len();
    let mut text = if n == 0 {
        tr("Nothing was moved.", "No se ha movido nada.").to_string()
    } else {
        format!("{} {}, {}.", tr("In the Recycle Bin:", "En la Papelera:"), files_count(n), size(o.bytes))
    };
    for (n, why) in [
        (o.in_use, tr("in use, so they stay.", "en uso, así que se quedan.")),
        (o.changed, tr("changed since the scan, so they stay.", "cambiados desde el análisis, así que se quedan.")),
        (o.refused, tr("that cannot go to the bin, so they stay.", "que no pueden ir a la Papelera, así que se quedan.")),
        (o.kept, tr("kept: no other copy was left.", "conservados: no quedaba otra copia.")),
    ] {
        if n > 0 {
            text += &format!(" {} {why}", files_count(n));
        }
    }
    cards::info(ui, c, if n > 0 { Tone::Good } else { Tone::Info }, &text);
}

impl View for FilesWindow {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(self.settings.theme);
        ui.material = self.settings.material;
        self.poll();
        let wanted = match self.tab {
            Page::Downloads => self.downloads.wanted(),
            Page::Large => self.large.wanted(),
            Page::Duplicates => self.copies.wanted(),
            _ => self.disk.wanted(),
        };
        // Not while files are on their way to the bin: the list would be from before.
        if self.live && wanted && self.removing.job.is_none() {
            self.scan(ui);
        }
        let (w, h) = ui.size;
        let rail = if self.wide { 176. * text_scale().min(1.4) } else { 52. };
        ui.label = Default::default();
        backdrop(ui);
        ui.fill(rect(rail, window::CAPTION, w - rail + 10., h - window::CAPTION + 10.), 8., ui.th.card.alpha(0.6));
        self.rail(ui, rail);
        let (x, cw) = (rail + 20., w - rail - 40.);
        let top = self.header(ui, x, cw);
        let t = ui.anim(id_of(1, "enter"), 1., 240.);
        let area = rect(x, top + 12. * (1. - t), cw, h - top);
        ui.fade = t;
        match self.index() {
            Some(list) => self.list_tab(ui, list, area),
            None => self.disk_tab(ui, area),
        }
        ui.fade = 1.;
        ui.label = Default::default();
        self.title_bar(ui);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::SystemColors => ui.th = Theme::load(ui.mode),
            Notice::Closing => {
                self.disk.cancel();
                self.downloads.cancel();
                self.large.cancel();
                self.copies.cancel();
                self.removing.cancel();
            }
            Notice::Show(n) => {
                // The language or the theme may have changed meanwhile.
                self.settings = Settings::load(&self.world.dir);
                lang::set(self.settings.lang);
                if let Some(page) = Page::of_number(n) {
                    self.show(page);
                }
            }
            Notice::Active(_) | Notice::Signal => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::{capture::shot, click, overlap, start, wait, world}, *};
    use crate::lang::Lang;
    use std::fs;

    /// A window with made-up data, which reads nothing of this PC.
    fn sample(dir: &Path, lang: Lang, tab: Page) -> FilesWindow {
        let mut world = world(dir);
        world.files = Some(files::Places::inside(&dir.join("sample")));
        let mut view = FilesWindow::new(world, tab, None);
        view.live = false;
        view.settings.lang = lang;
        lang::set(lang);
        let home = view.world.files.as_ref().unwrap().home.clone();
        let item = |rel: &str, mb: u64, day: u64| Item { path: home.join(rel), size: mb << 20, written: 134_000_000_000_000_000 + day * 864_000_000_000 };
        let download = |name: &str, mb, day, from: Option<&str>| Download { kind: Type::of(Path::new(name)), item: item(&format!("Downloads/{name}"), mb, day), from: from.map(Into::into) };
        let mut downloads = vec![
            download("sample-installer.exe", 84, 40, Some("downloads.example")),
            download("Annual report with a really long name that never seems to end, final version.pdf", 3, 39, Some("a-very-long-host-name.files.example")),
            download("photos.zip", 1400, 30, Some("cloud.example")),
            download("holiday.mp4", 900, 20, None),
            download("song.mp3", 8, 12, None),
            download("picture.png", 2, 11, Some("images.example")),
            download("data.bin", 12, 5, None),
        ];
        downloads.extend((0..300).map(|i| download(&format!("note {i}.txt"), 1, i % 5, None)));
        view.downloads.done = Some(downloads);
        view.large.done = Some(vec![item("Videos/recording.mkv", 4200, 3), item("Projects/a rather deep folder/another one/disk image.iso", 2100, 9), item("backup.zip", 640, 1)]);
        view.copies.done = Some(vec![
            vec![item("Pictures/trip.jpg", 6, 9), item("Downloads/trip.jpg", 6, 4), item("Documents/old/a long folder name for copies/trip (1).jpg", 6, 1)],
            vec![item("Music/track.mp3", 4, 2), item("Music/copy/track.mp3", 4, 1)],
        ]);
        view.disk.done = Some(Some(Breakdown { total: 930 << 30, free: 412 << 30, parts: [236 << 30, 171 << 30, 58 << 30, 3 << 30, 50 << 30] }));
        view
    }

    /// Also with `RUSTYMANAGER_TEXT_SCALE` at 1.5 and 2.25.
    #[test]
    fn the_files_window_fits_in_every_language() {
        let dir = sys::test_dir("files-layout");
        let mut bad = vec![];
        for lang in crate::lang::LANGS.map(|l| l.0) {
            for (tab, _) in TABS {
                for (size, wide) in [((940., 600.), false), ((640., 420.), false), ((640., 420.), true), ((940., 600.), true)] {
                    let mut view = sample(&dir, lang, tab);
                    view.wide = wide;
                    let mut ui = start(&mut view, size);
                    let mut check = |ui: &Ui, what: &str| {
                        let cut = (!ui.cut.is_empty()).then(|| format!("cut {:?}", ui.cut));
                        bad.extend(cut.into_iter().chain(overlap(ui)).map(|e| format!("{lang:?} {tab:?} {size:?} {wide} {what}: {e}")));
                    };
                    check(&ui, "");
                    if tab != Page::Disk {
                        // The longest strips and the question.
                        view.outcome = Some(Outcome { moved: vec!["x".into()], bytes: 1 << 30, in_use: 1, changed: 2, refused: 3, kept: 4 });
                        view.refused = true;
                        let list = view.index().unwrap();
                        let first = view.lists[list].lines.as_ref().unwrap()[usize::from(list == 2)];
                        view.flip(list, first);
                        ui.pass(&mut view);
                        check(&ui, "after");
                        (view.outcome, view.refused) = (None, false);
                        ui.pass(&mut view);
                        click(&mut ui, &mut view, tr("Move to the Recycle Bin…", "Mover a la Papelera…"));
                        assert!(ui.any_popup());
                        check(&ui, "asking");
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} problems\n{}", bad.len(), bad.join("\n"));
        fs::remove_dir_all(dir).unwrap();
    }

    fn live(dir: &Path, tab: Page) -> (FilesWindow, Ui) {
        lang::set(Lang::English);
        let mut world = world(dir);
        world.files = Some(files::Places::inside(dir));
        let mut view = FilesWindow::new(world, tab, None);
        view.settings.lang = Lang::English;
        let ui = start(&mut view, (940., 600.));
        (view, ui)
    }

    fn make(path: &Path, data: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    #[test]
    fn a_download_goes_to_the_bin_after_asking() {
        let dir = sys::test_dir("files-window");
        let (a, b) = (dir.join("home/Downloads/a.txt"), dir.join("home/Downloads/b.txt"));
        make(&a, b"sample");
        make(&b, b"other");
        let (mut view, mut ui) = live(&dir, Page::Downloads);
        wait(&mut ui, &mut view, |v| v.downloads.done.is_some());
        let row = ui.nodes.iter().find(|n| n.name.starts_with("a.txt, ")).unwrap().id;
        ui.click(&mut view, row);
        ui.pass(&mut view);
        click(&mut ui, &mut view, "Move to the Recycle Bin…");
        // Enter answers "Cancel", which has the focus.
        ui.key(&mut view, VK_RETURN.0, Mods::default());
        ui.pass(&mut view);
        assert!(!ui.any_popup() && a.exists());
        click(&mut ui, &mut view, "Move to the Recycle Bin…");
        click(&mut ui, &mut view, "Move");
        wait(&mut ui, &mut view, |v| v.outcome.is_some());
        assert!(!a.exists() && b.exists() && dir.join("bin/0-a.txt").exists());
        assert_eq!(view.downloads.done.as_ref().unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_last_copy_cannot_be_ticked_and_keys_move_down_the_list() {
        let dir = sys::test_dir("files-window-copies");
        let data = vec![3u8; 1 << 20];
        make(&dir.join("home/one"), &data);
        make(&dir.join("home/two"), &data);
        let (mut view, mut ui) = live(&dir, Page::Duplicates);
        wait(&mut ui, &mut view, |v| v.copies.done.is_some());
        view.flip(2, (0, Some(0)));
        view.flip(2, (0, Some(1)));
        assert!(view.refused && view.lists[2].ticked.len() == 1);
        click(&mut ui, &mut view, "Keep only the oldest");
        assert_eq!(view.chosen(2).len(), 1);
        fs::remove_dir_all(&dir).unwrap();

        // Far more lines than fit: the keyboard still reaches the last one.
        let mut view = sample(&dir, Lang::English, Page::Downloads);
        let mut ui = start(&mut view, (940., 600.));
        let first = ui.nodes.iter().find(|n| matches!(n.role, Role::Toggle(_))).unwrap().id;
        ui.focus_to(&mut view, first, true);
        ui.key(&mut view, VK_END.0, Mods::default());
        ui.pass(&mut view);
        ui.pass(&mut view);
        let last = view.lists[0].lines.as_ref().unwrap().len() - 1;
        assert_eq!(view.lists[0].cursor, last);
        ui.key(&mut view, VK_SPACE.0, Mods::default());
        ui.pass(&mut view);
        assert_eq!(view.lists[0].ticked.len(), 1);
        assert!(ui.nodes.len() < 120, "only what is in sight: {}", ui.nodes.len());
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_files() {
        let dir = sys::test_dir("capture-files");
        for (i, (tab, _)) in TABS.into_iter().enumerate() {
            for (lang, code) in [(Lang::English, "en"), (Lang::Spanish, "es")] {
                for (size, suffix) in [((940., 600.), ""), ((640., 420.), "-small")] {
                    let dir = dir.clone();
                    let light = (i % 2 == 0) == (lang == Lang::English);
                    shot(format!("files-{}{suffix}-{code}", tab.word()), size, light, move |mode| {
                        let mut view = sample(&dir, lang, tab);
                        view.settings.theme = mode;
                        view.wide = lang == Lang::Spanish && suffix.is_empty();
                        Box::new(view)
                    });
                }
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
