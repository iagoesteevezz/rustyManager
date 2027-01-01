//! Cleanup, in two steps: look, then remove only what was ticked and confirmed.
use super::*;
use crate::clean::{self, Browser, Group, Kind as What, Outcome, Progress, Software};
use std::sync::{Arc, atomic::Ordering::Relaxed};

pub struct Found {
    pub groups: Vec<Group>,
    pub ticked: Vec<bool>,
    /// The group whose files are listed.
    open: Option<usize>,
}

impl Found {
    pub fn new(groups: Vec<Group>) -> Self {
        // Nothing is ticked beforehand: choosing is up to the user.
        Self { ticked: vec![false; groups.len()], groups, open: None }
    }
    fn chosen(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter().zip(&self.ticked).filter(|(g, t)| **t && !g.busy).map(|(g, _)| g)
    }
}

#[derive(Default)]
pub enum Phase {
    #[default]
    Idle,
    Looking(Job<Vec<Group>>, Arc<Progress>),
    Ready(Found),
    /// With how many files the user's own part has, and whether an administrator part follows.
    Cleaning(Job<(Outcome, Option<Admin>)>, Arc<Progress>, usize, bool),
}

/// How the part that needs an administrator ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Admin {
    Done { freed: u64, stayed: bool },
    /// The user said no to Windows' question.
    Refused,
    Failed,
}

#[derive(Default)]
pub struct State {
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    pub admin: Option<Admin>,
    /// The page has analyzed by itself already: stopping it must not start it over.
    looked: bool,
}

impl State {
    pub fn stop(&mut self) {
        if let Phase::Looking(_, p) | Phase::Cleaning(_, p, ..) = &self.phase {
            p.stop.store(true, Relaxed);
        }
    }
    fn poll(&mut self) {
        match &self.phase {
            Phase::Looking(job, p) => {
                if let Some(groups) = job.take() {
                    self.phase = if p.stop.load(Relaxed) { Phase::Idle } else { Phase::Ready(Found::new(groups)) };
                }
            }
            Phase::Cleaning(job, ..) => {
                if let Some((outcome, admin)) = job.take() {
                    (self.phase, self.outcome, self.admin) = (Phase::Idle, Some(outcome), admin);
                }
            }
            _ => {}
        }
    }
}

fn browser(b: Browser) -> &'static str {
    match b {
        Browser::Edge => "Microsoft Edge",
        Browser::Chrome => "Google Chrome",
        Browser::Brave => "Brave",
        Browser::Vivaldi => "Vivaldi",
        Browser::Opera => "Opera",
        Browser::Firefox => "Firefox",
    }
}

fn software(s: Software) -> &'static str {
    match s {
        Software::Discord => "Discord",
        Software::Slack => "Slack",
        Software::Teams => "Microsoft Teams",
        Software::Spotify => "Spotify",
        Software::VsCode => "Visual Studio Code",
        Software::Steam => "Steam",
    }
}

fn files(n: usize) -> String {
    count(n, ("file", "archivo"), ("files", "archivos"))
}

/// The heading a kind goes under.
fn section(kind: What) -> usize {
    match kind {
        What::AppCache(_) => 1,
        What::BrowserCache(_) => 2,
        What::RecycleBin => 3,
        _ => 0,
    }
}

/// Name under its heading, and what losing it means, in one line.
fn describe(kind: What, days: u32) -> (String, String) {
    let (name, desc) = match kind {
        What::Temp => {
            let desc = fill(tr("Left by apps, untouched for {0}.", "De apps, sin tocar desde hace {0}."), &[&count(days as usize, ("day", "día"), ("days", "días"))]);
            return (tr("Temporary files", "Archivos temporales").into(), desc);
        }
        What::CrashReports => (tr("Crash reports", "Informes de errores"), tr("Only useful to investigate an app failure.", "Solo sirven para investigar un fallo.")),
        What::ShaderCache => (tr("Graphics cache", "Caché de gráficos"), tr("Made again; the first start may be slower.", "Se vuelve a crear; la primera vez tarda más.")),
        What::WindowsTemp => (tr("Windows temporary files", "Temporales de Windows"), tr("Only the ones left alone for a while.", "Solo los que llevan un tiempo sin tocarse.")),
        What::UpdateDownloads => (tr("Update downloads", "Descargas de actualizaciones"), tr("Windows downloads again any it still needs.", "Windows vuelve a bajar las que necesite.")),
        What::SystemReports => (tr("System crash reports", "Informes del sistema"), tr("About failures of Windows and its services.", "Sobre fallos de Windows y sus servicios.")),
        What::MemoryDumps => (tr("Memory dumps", "Volcados de memoria"), tr("Saved after a blue screen, to diagnose it.", "Se guardan tras un pantallazo azul.")),
        What::AppCache(s) => (software(s), tr("Sign-in, settings and downloads stay.", "La sesión, los ajustes y las descargas siguen.")),
        What::BrowserCache(b) => (browser(b), tr("Copies of pages. Passwords and history stay.", "Copias de páginas. Claves e historial siguen.")),
        What::RecycleBin => (tr("Recycle Bin", "Papelera de reciclaje"), tr("What you deleted and can still get back.", "Lo que borraste y aún puedes recuperar.")),
    };
    (name.into(), desc.into())
}

/// The name where there is no heading above it.
fn full_name(kind: What) -> String {
    let name = describe(kind, 1).0;
    match kind {
        What::AppCache(_) | What::BrowserCache(_) => fill(tr("Cache of {0}", "Caché de {0}"), &[&name]),
        _ => name,
    }
}

fn outcome(ui: &mut Ui, c: &mut Col, o: &Outcome) {
    let mut text = if o.removed == 0 { tr("Nothing was removed.", "No se ha borrado nada.").to_string() } else { format!("{} {}, {}.", tr("Removed:", "Borrado:"), size(o.freed), count(o.removed, ("item", "elemento"), ("items", "elementos"))) };
    for (n, why) in [
        (o.in_use, tr("in use, so they stay.", "en uso, así que se quedan.")),
        (o.changed, tr("changed since the analysis, so they stay.", "cambiados desde el análisis, así que se quedan.")),
        (o.failed, tr("that Windows did not let us remove.", "que Windows no ha dejado borrar.")),
    ] {
        if n > 0 {
            text += &format!(" {} {why}", files(n));
        }
    }
    cards::info(ui, c, if o.removed > 0 { Tone::Good } else { Tone::Info }, &text);
}

fn admin_outcome(ui: &mut Ui, c: &mut Col, a: Admin) {
    let (tone, text) = match a {
        Admin::Done { freed, stayed } => {
            let mut text = format!("{} {}.", tr("Removed as administrator:", "Borrado como administrador:"), size(freed));
            if stayed {
                text += tr(" Some files were in use or protected, so they stay.", " Algunos archivos estaban en uso o protegidos y se quedan.");
            }
            (if freed > 0 { Tone::Good } else { Tone::Info }, text)
        }
        Admin::Refused => (Tone::Info, tr("What needs an administrator was left as it was.", "Lo que necesita administrador se ha quedado como estaba.").into()),
        Admin::Failed => (Tone::Bad, tr("The part that needs an administrator did not finish.", "La parte que necesita administrador no ha terminado.").into()),
    };
    cards::info(ui, c, tone, &text);
}

/// Runs where the files are deleted: the user's part first, then the one question of Windows.
fn delete(places: &Places, groups: Vec<Group>, days: u32, progress: &Progress) -> (Outcome, Option<Admin>) {
    let (admin, own): (Vec<Group>, Vec<Group>) = groups.into_iter().partition(|g| g.kind.needs_admin());
    let out = clean::clean(places, &own, progress);
    let words: Vec<_> = admin.iter().filter_map(|g| g.kind.word()).collect();
    let admin = (!words.is_empty() && !progress.stop.load(Relaxed)).then(|| {
        match (places.elevate)(&[clean::HELPER, &words.join(","), &days.to_string()]) {
            Ok(code) => clean::answer(code).map_or(Admin::Failed, |(freed, stayed)| Admin::Done { freed, stayed }),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Admin::Refused,
            Err(e) => {
                sys::log_err::<(), _>("clean as administrator", Err(e));
                Admin::Failed
            }
        }
    });
    (out, admin)
}

/// The files of a group, in a box of its own that scrolls. Only the ones in sight are laid out.
fn listing(ui: &mut Ui, c: &mut Col, g: &Group) {
    let row = CAPTION.line() + 7.;
    let r = cards::panel(ui, c, (g.files.len() as f32 * row + 12.).min(row * 9.5));
    let id = ui.id(("files", g.kind));
    ui.scroll_area(id, r.inset(1., 1.), |ui, top| {
        let top = top + 5.;
        let seen = ui.clip_rect();
        let first = ((seen.y - top) / row).max(0.) as usize;
        for (i, f) in g.files.iter().enumerate().skip(first).take_while(|(i, _)| top + *i as f32 * row < seen.bottom()) {
            let cy = top + (i as f32 + 0.5) * row;
            let bytes = size(f.size);
            let bw = ui.measure(&bytes, CAPTION);
            ui.say(&bytes, CAPTION, r.right() - 20. - bw, cy, bw + 1., ui.th.ink2);
            // The end of the folder it hangs from is enough to place it.
            let mut from: Vec<_> = g.roots[f.root].components().rev().take(2).map(|p| p.as_os_str().to_string_lossy().into_owned()).collect();
            from.reverse();
            let name = format!("{}\\{}", from.join("\\"), f.path.display());
            let l = ui.text.layout(&name, CAPTION, r.w - 70. - bw);
            ui.put(&l, r.x + 18., cy - l.h / 2., ui.th.ink);
            ui.node(id_of(id, i), rect(r.x + 18., cy - row / 2., r.w - 36., row), Role::Text, &format!("{name}, {bytes}"), true, 0);
        }
        top + g.files.len() as f32 * row + 5.
    });
}

impl App {
    pub(super) fn cleanup(&mut self, ui: &mut Ui, c: &mut Col) {
        self.cleanup.poll();
        let days = self.settings.temp_days;
        cards::note(ui, c, tr("Nothing is deleted until you tick it and confirm.", "No se borra nada hasta que lo marques y lo confirmes."));
        if let Some(o) = &self.cleanup.outcome
            && (self.cleanup.admin.is_none() || *o != Outcome::default())
        {
            outcome(ui, c, o);
        }
        if let Some(a) = self.cleanup.admin {
            admin_outcome(ui, c, a);
        }
        // Looking only reads, so opening the page is enough to ask for it.
        let (mut look, mut stop) = (self.live && !self.cleanup.looked && matches!(self.cleanup.phase, Phase::Idle), false);
        let ask = id_of(1, "clean?");
        match &mut self.cleanup.phase {
            Phase::Idle => {
                let label = if self.cleanup.outcome.is_some() { tr("Analyze again", "Analizar otra vez") } else { tr("Analyze", "Analizar") };
                let w = ui.button_width(label, Some('\u{E721}')) + 16.;
                look |= ui.button(id_of(1, "look"), rect(c.x, c.y, w, ROW.max(BODY.line() + 12.)), label, Some('\u{E721}'), Kind::Accent, true);
                c.y += ROW.max(BODY.line() + 12.) + 8.;
            }
            Phase::Looking(_, p) | Phase::Cleaning(_, p, ..) => {
                let n = files(p.files.load(Relaxed));
                let (text, desc) = match &self.cleanup.phase {
                    Phase::Cleaning(_, _, total, admin) => {
                        let mut desc = format!("{n} {} {}", tr("of", "de"), lang::grouped(*total));
                        if *admin {
                            desc += tr(". Then Windows asks for an administrator.", ". Después Windows pide un administrador.");
                        }
                        (tr("Deleting…", "Borrando…"), desc)
                    }
                    _ => (tr("Looking…", "Mirando…"), n),
                };
                let label = tr("Stop", "Parar");
                cards::busy(ui, c, '\u{EA99}', text, &desc);
                let bw = (ui.button_width(label, None) + 40.).min(c.w);
                stop = ui.button(id_of(1, "stop"), rect(c.x + (c.w - bw) / 2., c.y, bw, ROW.max(BODY.line() + 12.)), label, None, Kind::Standard, true);
                c.y += ROW.max(BODY.line() + 12.);
                ui.wake_at(ui.now + 200.);
            }
            Phase::Ready(found) => {
                look |= found.show(ui, c, ask, days);
                if found.confirm(ui, ask) {
                    let groups: Vec<Group> = found.chosen().cloned().collect();
                    let total = groups.iter().filter(|g| !g.kind.needs_admin()).map(|g| g.count).sum();
                    let admin = groups.iter().any(|g| g.kind.needs_admin());
                    let (places, progress) = (self.world.places.clone(), Arc::new(Progress::default()));
                    let shared = progress.clone();
                    (self.cleanup.outcome, self.cleanup.admin) = (None, None);
                    self.cleanup.phase = Phase::Cleaning(Job::start(ui, move || delete(&places, groups, days, &shared)), progress, total, admin);
                }
            }
        }
        if stop {
            self.cleanup.stop();
        }
        if look {
            let (places, progress) = (self.world.places.clone(), Arc::new(Progress::default()));
            let shared = progress.clone();
            (self.cleanup.outcome, self.cleanup.admin, self.cleanup.looked) = (None, None, true);
            self.cleanup.phase = Phase::Looking(Job::start(ui, move || clean::analyze(&places, days, &shared)), progress);
        }
    }
}

impl Found {
    /// Returns whether to look again.
    fn show(&mut self, ui: &mut Ui, c: &mut Col, ask: Id, days: u32) -> bool {
        if self.groups.is_empty() {
            cards::info(ui, c, Tone::Good, tr("There is nothing to clean.", "No hay nada que limpiar."));
        }
        let bytes: u64 = self.chosen().map(|g| g.bytes).sum();
        // What only an administrator can list is chosen without any number.
        let any = self.chosen().next().is_some();
        // Actions.
        let h = ROW.max(BODY.line() + 12.);
        let mut x = c.x;
        if !self.groups.is_empty() {
            let label = if bytes == 0 { tr("Delete…", "Borrar…").to_string() } else { format!("{} {}…", tr("Delete", "Borrar"), size(bytes)) };
            let w = ui.button_width(&label, Some('\u{E74D}')) + 16.;
            if ui.button(id_of(1, "clean"), rect(x, c.y, w, h), &label, Some('\u{E74D}'), Kind::Accent, any) {
                ui.open(ask, false);
                // Enter must not delete by accident.
                ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
            }
            x += w + 8.;
        }
        let label = tr("Analyze again", "Analizar otra vez");
        let w = ui.button_width(label, None);
        let again = ui.button(id_of(1, "look"), rect(x, c.y, w, h), label, None, Kind::Standard, true);
        c.y += h + 14.;
        if self.groups.is_empty() {
            return again;
        }
        // What is in the Recycle Bin is the user's own, so it is only ticked by hand.
        let easy = |g: &Group| !g.busy && g.kind != What::RecycleBin;
        let bin = self.groups.iter().any(|g| g.kind == What::RecycleBin);
        let all = any && self.groups.iter().zip(&self.ticked).all(|(g, t)| *t || !easy(g));
        let total: u64 = self.groups.iter().filter(|g| !g.busy).map(|g| g.bytes).sum();
        let found = format!("{} {}", tr("Can be removed:", "Se puede borrar:"), size(total));
        let label = match (all, bin) {
            (true, _) => tr("Untick all", "Desmarcar todo"),
            (_, true) => tr("Tick all but the bin", "Marcar todo menos la Papelera"),
            _ => tr("Tick all", "Marcar todo"),
        };
        let w = ui.measure(label, BODY);
        let beside = ui.measure(&found, HEADING) + w + 24. < c.w;
        ui.heading(&found, HEADING, c.x + 1., c.y + 10., if beside { c.w - w - 24. } else { c.w });
        if !beside {
            c.y += HEADING.line() + 4.;
        }
        if ui.link(id_of(1, "all"), c.x + c.w - w - 2., c.y + 10., label) {
            self.ticked.iter_mut().zip(&self.groups).for_each(|(t, g)| *t = !all && easy(g));
        }
        c.y += HEADING.line().max(22.) + 8.;

        let titles = ["Windows", tr("Apps", "Apps"), tr("Browsers", "Navegadores"), tr("Recycle Bin", "Papelera")];
        for (s, title) in titles.into_iter().enumerate() {
            let here: Vec<usize> = (0..self.groups.len()).filter(|i| section(self.groups[*i].kind) == s).collect();
            if here.is_empty() {
                continue;
            }
            let bytes = size(here.iter().map(|i| self.groups[*i].bytes).sum());
            let w = ui.measure(&bytes, BODY);
            c.y -= 8.;
            let cy = c.y + 20. + HEADING.line() / 2.;
            cards::group(ui, c, title);
            ui.say(&bytes, BODY, c.x + c.w - w - 2., cy, w + 1., ui.th.ink2);
            if here.iter().any(|i| self.groups[*i].kind.needs_admin()) {
                let legend = tr("The shield means it needs an administrator", "El escudo indica que pide administrador");
                c.y -= 4.;
                ui.icon('\u{EA18}', 12., c.x + 8., c.y + CAPTION.line() / 2., ui.th.ink2);
                let h = ui.paragraph(legend, CAPTION, c.x + 20., c.y, c.w - 20., ui.th.ink2);
                c.y += h + 6.;
            }
            for i in here {
                self.entry(ui, c, i, days);
            }
        }
        again
    }

    /// One kind: its box, its name and size, a line about it and, if asked, its files.
    fn entry(&mut self, ui: &mut Ui, c: &mut Col, i: usize, days: u32) {
        let g = &self.groups[i];
        let (title, mut desc) = describe(g.kind, days);
        if g.busy {
            desc = match g.kind {
                What::UpdateDownloads => tr("Windows Update is using it now.", "Windows Update la está usando."),
                _ => tr("Open now. Close it and analyze again.", "Abierto. Ciérralo y analiza otra vez."),
            }
            .into();
        }
        let bin = g.kind == What::RecycleBin;
        let number = if bin { count(g.count, ("item", "elemento"), ("items", "elementos")) } else { files(g.count) };
        if bin {
            desc = format!("{number}. {desc}");
        }
        // Nothing counted: Windows does not let us look inside without an administrator.
        let counted = g.count > 0;
        let bytes = if counted { size(g.bytes) } else { tr("Not measured", "Sin medir").into() };
        let shield = if g.kind.needs_admin() { 16. } else { 0. };
        let sw = ui.measure(&bytes, BODY).ceil();
        let (tw, dw) = (c.w - 44. - 44. - sw - 10., c.w - 44. - 44. - shield);
        let (h1, h2) = (ui.paragraph_height(&title, BODY, tw), ui.paragraph_height(&desc, CAPTION, dw));
        let r = cards::panel(ui, c, (h1 + h2 + 18.).max(52.));
        let mut spoken = if counted { format!("{bytes}, {number}. {desc}") } else { format!("{bytes}. {desc}") };
        if shield > 0. {
            spoken = format!("{spoken} {}", tr("Needs an administrator.", "Necesita administrador."));
        }
        ui.label = (title.clone(), spoken);
        // The texts tick it too.
        let words = id_of(1, ("words", i));
        ui.node(words, rect(r.x, r.y, r.w - 44., r.h), Role::Handle, "", !g.busy, 0);
        if ui.checkbox(id_of(1, ("tick", i)), r.x + 12., r.cy(), self.ticked[i] && !g.busy, !g.busy) | ui.clicked(words) {
            self.ticked[i] = !self.ticked[i];
        }
        let dim = if g.busy && !ui.th.contrast { 0.6 } else { 1. };
        let y = r.cy() - (h1 + h2) / 2.;
        ui.paragraph(&title, BODY, r.x + 44., y, tw, ui.th.ink.alpha(dim));
        ui.say(&bytes, BODY, r.right() - 44. - sw, y + h1.min(BODY.line() + 2.) / 2., sw + 1., ui.th.ink.alpha(dim));
        if shield > 0. {
            ui.icon('\u{EA18}', 11., r.x + 50., y + h1 + CAPTION.line() / 2., ui.th.ink2);
        }
        ui.paragraph(&desc, CAPTION, r.x + 44. + shield, y + h1, dw, ui.th.ink2);
        if !counted {
            ui.label = Default::default();
            return;
        }
        let open = self.open == Some(i);
        let name = if bin { tr("Open the Recycle Bin", "Abrir la Papelera") } else if open { tr("Hide the files", "Ocultar los archivos") } else { tr("See the files", "Ver los archivos") };
        ui.label = (title, String::new());
        let more = id_of(1, ("more", i));
        if ui.button(more, rect(r.right() - 38., r.cy() - 16., 32., 32.), "", Some(if bin { '\u{E8A7}' } else if open { '\u{E70E}' } else { '\u{E70D}' }), Kind::Subtle, true) {
            if bin { super::open("shell:RecycleBinFolder") } else { self.open = (!open).then_some(i) }
        }
        if let Some(node) = ui.nodes.iter_mut().rfind(|n| n.id == more) {
            node.name = format!("{}: {name}", node.name);
        }
        ui.label = Default::default();
        ui.tip(more, name);
        if open {
            listing(ui, c, &self.groups[i]);
        }
    }

    /// The question before deleting. Returns whether the answer was yes.
    fn confirm(&self, ui: &mut Ui, ask: Id) -> bool {
        if !ui.is_open(ask) {
            return false;
        }
        let rows: Vec<(String, String)> = self.chosen().map(|g| (full_name(g.kind), if g.count > 0 { size(g.bytes) } else { tr("Not measured", "Sin medir").into() })).collect();
        let bytes: u64 = self.chosen().map(|g| g.bytes).sum();
        let title = match bytes {
            0 => tr("Delete?", "¿Borrar?").to_string(),
            _ => fill(tr("Delete {0}?", "¿Borrar {0}?"), &[&size(bytes)]),
        };
        let mut text = tr("This cannot be undone: the files do not go to the Recycle Bin. Any that is in use or has changed is left alone.", "No se puede deshacer: los archivos no van a la Papelera. Los que estén en uso o hayan cambiado se quedan.").to_string();
        if self.chosen().any(|g| g.kind == What::RecycleBin) {
            text += tr(" You also chose to empty the Recycle Bin: you will not be able to get back anything in it.", " También has elegido vaciar la Papelera: no podrás recuperar nada de lo que hay en ella.");
        }
        if self.chosen().any(|g| g.kind.needs_admin()) {
            text += tr(" Windows will then ask for an administrator; that part can also remove files that could not be listed here.", " Después Windows pedirá un administrador; esa parte puede borrar también archivos que aquí no se han podido listar.");
        }
        let text = text.as_str();
        let w = 460f32.min(ui.size.0 - 32.);
        let (line, th) = (BODY.line() + 4., ui.paragraph_height(text, BODY, w - 48.));
        let buttons = [(tr("Delete", "Borrar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = ui.dialog(ask, &title, w, th + 12. + rows.len() as f32 * line, &buttons, |ui, r| {
            ui.scroll_area(id_of(ask, "rows"), r, |ui, mut y| {
                ui.paragraph(text, BODY, r.x, y, r.w, ui.th.ink);
                ui.node(id_of(ask, "text"), rect(r.x, y, r.w, th), Role::Text, text, true, 0);
                y += th + 12.;
                for (name, bytes) in &rows {
                    let bw = ui.measure(bytes, BODY);
                    ui.say(name, BODY, r.x, y + line / 2., r.w - bw - 16., ui.th.ink2);
                    ui.say(bytes, BODY, r.right() - bw - 4., y + line / 2., bw + 1., ui.th.ink);
                    ui.node(id_of(ask, name), rect(r.x, y, r.w, line), Role::Text, &format!("{name}, {bytes}"), true, 0);
                    y += line;
                }
                y
            });
        });
        if hit.is_some() {
            ui.close_popup();
        }
        hit == Some(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};
    use std::{fs, io, os::windows::fs::FileTimesExt, sync::Mutex, time::{Duration, SystemTime}};

    static ASKED: Mutex<Vec<String>> = Mutex::new(vec![]);

    fn asked(args: &[&str]) -> io::Result<u32> {
        ASKED.lock().unwrap().push(args.join(" "));
        Err(io::ErrorKind::PermissionDenied.into())
    }

    #[test]
    fn the_administrator_is_asked_once_after_the_users_part_and_may_say_no() {
        let dir = sys::test_dir("window-admin");
        let old = SystemTime::now() - Duration::from_secs(5 * 86_400);
        let files = ["local/Temp/a", "windows/Temp/b", "windows/MEMORY.DMP"].map(|rel| {
            let path = dir.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "sample").unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_times(fs::FileTimes::new().set_created(old).set_modified(old)).unwrap();
            path
        });
        let mut view = App::new(world(&dir), None);
        (view.live, view.page) = (false, Page::Cleanup);
        view.world.places.windows = Some(dir.join("windows"));
        view.world.places.elevate = asked;
        let mut ui = start(&mut view, (456., 2000.));
        assert!(matches!(view.cleanup.phase, Phase::Idle), "tests never look by themselves");
        click(&mut ui, &mut view, "Analyze");
        wait(&mut ui, &mut view, |v| matches!(v.cleanup.phase, Phase::Ready(_)));
        click(&mut ui, &mut view, "Tick all");
        click(&mut ui, &mut view, "Delete 18 bytes…");
        assert!(ASKED.lock().unwrap().is_empty());
        click(&mut ui, &mut view, "Delete");
        wait(&mut ui, &mut view, |v| v.cleanup.outcome.is_some());
        assert_eq!(*ASKED.lock().unwrap(), ["--clean-windows windows-temp,memory-dumps 1"]);
        assert_eq!((view.cleanup.outcome.as_ref().map(|o| o.removed), view.cleanup.admin), (Some(1), Some(Admin::Refused)));
        assert!(!files[0].exists() && files[1].exists() && files[2].exists());
        assert!(ui.nodes.iter().any(|n| n.name.contains("was left as it was")));
        fs::remove_dir_all(dir).unwrap();
    }
}
