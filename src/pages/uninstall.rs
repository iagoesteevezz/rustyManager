//! Uninstall: the installed apps, and what they leave behind. The app's own uninstaller does the work; nothing left
//! over is ticked beforehand, and nothing goes without a yes.
use super::*;
use crate::{
    procs,
    uninstall::{self, Bin, Installed, Left, Leftover, Removed, Source},
};
use std::io;

type Id2 = (Source, String);

/// The uninstall in progress, or waiting to be told apart from one that was cancelled.
struct Running {
    app: Installed,
    /// None once the uninstaller's process has ended and the app is still listed.
    job: Option<Job<io::Result<()>>>,
    next: f64,
    until: f64,
}

struct Found {
    app: Installed,
    items: Vec<Leftover>,
    ticked: Vec<bool>,
}

#[derive(Default)]
pub struct State {
    pub apps: Option<Vec<Installed>>,
    reading: Option<Job<Vec<Installed>>>,
    looks: HashMap<Id2, Image>,
    looking: Option<Job<Vec<(Id2, procs::Details)>>>,
    filter: String,
    sort: usize,
    asking: Option<Installed>,
    running: Option<Running>,
    searching: Option<(Installed, Job<Vec<Leftover>>)>,
    left: Option<Found>,
    removing: Option<Job<Removed>>,
    message: Option<(Tone, String)>,
}

#[cfg(test)]
impl State {
    /// Made-up data for the pictures and for checking that everything fits.
    pub fn sample() -> Self {
        let app = |key: &str, name: &str, publisher: &str, mb: u64, date: &str| Installed {
            source: Source::Machine,
            key: key.into(),
            name: name.into(),
            publisher: publisher.into(),
            version: "1.0".into(),
            size: mb << 20,
            date: date.into(),
            opened: date.into(),
            icon: None,
            command: r"C:\Sample\uninstall.exe".into(),
            folder: None,
            hidden: false,
        };
        let items = vec![
            Leftover { what: Left::Folder(r"C:\Sample\AppData\Roaming\Sample Publisher With A Long Name\Old Editor".into()), size: 48 << 20 },
            Leftover { what: Left::Shortcut(r"C:\Sample\Menu\Old Editor.lnk".into()), size: 1200 },
            Leftover { what: Left::Key(r"Software\SamplePublisherWithoutAnySpaceInItsName\Old Editor".into()), size: 0 },
            Leftover { what: Left::MachineKey(r"Software\WOW6432Node\Sample\Old Editor".into()), size: 0 },
        ];
        Self {
            apps: Some(vec![
                app("a", "Photo Editor with a Really Long Name That Never Seems to End", "A Publisher With a Very Long Name Too, Incorporated", 2140, "20261103"),
                app("b", "Music Player", "Sample", 96, "20260214"),
                app("c", "Notes", "", 0, ""),
            ]),
            left: Some(Found { app: app("old", "Old Editor", "Sample", 0, ""), ticked: vec![true, false, false, false], items }),
            running: Some(Running { app: app("b", "Music Player", "Sample", 96, "20260214"), job: None, next: f64::MAX, until: 0. }),
            message: Some((Tone::Info, "Sample message".into())),
            sort: LAST_OPENED,
            ..Default::default()
        }
    }
}

/// "20261103" as a day is written in each language.
fn day(date: &str) -> String {
    let part = |r| date.get(r).and_then(|s: &str| s.parse::<u32>().ok());
    match (part(0..4), part(4..6), part(6..8)) {
        (Some(y), Some(m), Some(d)) => lang::date(y, m, d),
        _ => String::new(),
    }
}

/// Place in the choices of order.
const LAST_OPENED: usize = 3;

fn under(a: &Installed, sort: usize) -> String {
    let bytes = if a.size > 0 { size(a.size) } else { String::new() };
    let parts = match sort {
        LAST_OPENED if a.opened.is_empty() => [tr("No record of opening it", "No consta cuándo se abrió").into(), bytes, String::new()],
        LAST_OPENED => [fill(tr("Last opened {0}", "Abierta por última vez: {0}"), &[&day(&a.opened)]), bytes, String::new()],
        _ => [bytes, day(&a.date), a.publisher.clone()],
    };
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  ·  ")
}

fn same(a: &Installed, b: &Installed) -> bool {
    a.source == b.source && a.key == b.key
}

impl App {
    fn read_apps(&mut self, ui: &Ui) {
        let Some(places) = self.world.apps.clone() else { return };
        self.uninstall.reading = Some(Job::start(ui, move || uninstall::installed(&places)));
    }

    /// Takes what the threads have finished.
    fn follow_uninstall(&mut self, ui: &mut Ui) {
        let s = &mut self.uninstall;
        if let Some(found) = s.reading.as_ref().and_then(Job::take) {
            s.apps = Some(found);
            s.reading = None;
        }
        if let Some(found) = s.looking.as_ref().and_then(Job::take) {
            for (id, d) in found {
                if let Some(icon) = Look::from(d).icon {
                    s.looks.insert(id, icon);
                }
            }
            s.looking = None;
        }
        if s.looking.is_none()
            && let Some(apps) = &s.apps
        {
            // Those without a picture are asked once: they stay in the list of the asked with an empty one.
            let new: Vec<(Id2, PathBuf)> = apps.iter().filter_map(|a| Some(((a.source, a.key.clone()), a.icon.clone()?))).filter(|(id, _)| !s.looks.contains_key(id)).collect();
            if !new.is_empty() {
                let none = Image { size: (0, 0), pixels: Default::default() };
                s.looks.extend(new.iter().map(|(id, _)| (id.clone(), none.clone())));
                let side = (24. * ui.scale) as u32;
                s.looking = Some(Job::start(ui, move || crate::walk::each(&new, |(id, p)| (id.clone(), procs::details(p, side)))));
            }
        }
        if let Some(done) = s.removing.as_ref().and_then(Job::take) {
            s.removing = None;
            s.message = Some(removed(done));
        }
        if let Some((app, job)) = &s.searching
            && let Some(items) = job.take()
        {
            let app = app.clone();
            s.searching = None;
            if items.is_empty() {
                s.message = Some((Tone::Good, fill(tr("{0} is uninstalled. Nothing of its own was found left behind.", "{0} está desinstalada. No se ha encontrado nada suyo que haya quedado."), &[&app.name])));
            } else {
                s.message = None;
                s.left = Some(Found { ticked: vec![false; items.len()], app, items });
                ui.scroll_to(id_of(1, "page"), 0.);
            }
        }
        self.follow_running(ui);
    }

    fn follow_running(&mut self, ui: &mut Ui) {
        let Some(places) = self.world.apps.clone() else { return };
        let Some(r) = &mut self.uninstall.running else { return };
        let mut over = false;
        if let Some(job) = &r.job {
            let Some(done) = job.take() else { return };
            r.job = None;
            (r.next, r.until) = (0., ui.now + 600_000.);
            if let Err(e) = done {
                let name = &r.app.name;
                let text = match e.kind() {
                    io::ErrorKind::PermissionDenied => tr("Nothing was uninstalled: Windows did not get permission.", "No se ha desinstalado nada: Windows no ha recibido permiso.").to_string(),
                    io::ErrorKind::NotFound => tr("Its uninstaller is no longer there. Windows' own list may be able to remove it.", "Su desinstalador ya no está. Puede que la lista de Windows consiga quitarla.").to_string(),
                    _ => fill(tr("{0} could not be uninstalled: {1}", "No se pudo desinstalar {0}: {1}"), &[name, &e]),
                };
                self.uninstall.message = Some((Tone::Warn, text));
                self.uninstall.running = None;
                return;
            }
            over = r.app.source == Source::Package;
        }
        // Some uninstallers hand over to a copy of themselves and end at once, so the entry is what tells.
        if !over && ui.now >= r.next {
            over = !uninstall::still_there(&places, &r.app);
            r.next = ui.now + 2000.;
        }
        if !over {
            if ui.visible && ui.now < r.until {
                ui.wake_at(r.next);
            }
            return;
        }
        let Some(Running { app, .. }) = self.uninstall.running.take() else { return };
        if let Some(apps) = &mut self.uninstall.apps {
            apps.retain(|a| !same(a, &app));
        }
        let looked = app.clone();
        self.uninstall.searching = Some((app, Job::start(ui, move || uninstall::leftovers_of(&looked, &places, &uninstall::entries(&places)))));
        self.read_apps(ui);
    }

    pub(super) fn uninstall(&mut self, ui: &mut Ui, c: &mut Col) {
        self.follow_uninstall(ui);
        if self.live && self.uninstall.apps.is_none() && self.uninstall.reading.is_none() {
            self.read_apps(ui);
        }
        let s = &mut self.uninstall;
        if let Some((tone, text)) = &s.message {
            cards::info(ui, c, *tone, text);
        }
        if let Some(r) = s.running.as_ref().filter(|r| r.job.is_none()) {
            let title = fill(tr("{0} is still installed", "{0} sigue instalada"), &[&r.app.name]);
            let desc = tr("If its uninstaller is open, finish there and press “Look again”. If you cancelled it, dismiss this.", "Si su desinstalador está abierto, termina allí y pulsa «Comprobar». Si lo has cancelado, descarta este aviso.");
            if cards::action(ui, c, Card { title: &title, desc, ..Default::default() }, tr("Dismiss", "Descartar"), Kind::Standard, true) {
                s.running = None;
            }
        }
        if s.searching.is_some() {
            cards::note(ui, c, tr("Looking for what it left behind…", "Buscando lo que haya dejado…"));
        }
        if s.removing.is_some() {
            cards::note(ui, c, tr("Removing…", "Quitando…"));
        }
        self.left_behind(ui, c);
        self.app_list(ui, c);
        let what = Card { glyph: Some('\u{E713}'), title: tr("Windows' own list", "La lista de Windows"), desc: tr("To change or repair an app.", "Para cambiar o reparar una app."), control: 0. };
        if cards::link_card(ui, c, what, '\u{E8A7}') {
            super::open("ms-settings:appsfeatures");
        }
    }

    fn left_behind(&mut self, ui: &mut Ui, c: &mut Col) {
        let ask = id_of(1, "remove?");
        let s = &mut self.uninstall;
        let Some(found) = &mut s.left else { return };
        ui.label = Default::default();
        ui.heading(tr("Left behind", "Ha dejado esto"), HEADING, c.x + 1., c.y + HEADING.line() / 2. + 4., c.w);
        c.y += HEADING.line() + 12.;
        let name = &found.app.name;
        cards::note(ui, c, &fill(tr("Things of {0} still on the PC. Tick the ones to remove.", "Cosas de {0} que siguen en el PC. Marca las que quieras quitar."), &[&name]));
        for (i, item) in found.items.iter().enumerate() {
            let (kind, path) = match &item.what {
                Left::Folder(p) => (format!("{}  ·  {}", tr("Folder", "Carpeta"), size(item.size)), p.display().to_string()),
                Left::Shortcut(p) => (tr("Start menu shortcut that leads nowhere", "Acceso del menú Inicio que no lleva a nada").into(), p.display().to_string()),
                Left::Key(k) => (tr("Registry key; a copy is saved first", "Clave del registro; antes se guarda una copia").into(), format!("HKCU\\{k}")),
                Left::MachineKey(k) => (tr("Key for the whole computer; only shown", "Clave de todo el equipo; solo se muestra").into(), format!("HKLM\\{k}")),
            };
            let style = CAPTION.wrap(Wrap::Anywhere);
            let tw = c.w - 48. - 12.;
            let (h1, h2) = (ui.paragraph_height(&kind, BODY, tw), ui.paragraph_height(&path, style, tw));
            let r = cards::panel(ui, c, h1 + h2 + 22.);
            ui.paragraph(&kind, BODY, r.x + 48., r.y + 11., tw, ui.th.ink);
            ui.paragraph(&path, style, r.x + 48., r.y + 11. + h1, tw, ui.th.ink2);
            ui.node(id_of(1, ("left text", i)), rect(r.x + 44., r.y, r.w - 44., r.h), Role::Text, &format!("{kind}: {path}"), true, 0);
            if item.offered() {
                ui.label = (path.clone(), kind.clone());
                if ui.checkbox(id_of(1, ("left", i)), r.x + 16., r.cy(), found.ticked[i], true) {
                    found.ticked[i] = !found.ticked[i];
                }
                ui.label = Default::default();
            }
        }
        c.y += 8.;
        let chosen: Vec<Left> = found.items.iter().zip(&found.ticked).filter(|(i, t)| **t && i.offered()).map(|(i, _)| i.what.clone()).collect();
        let labels = [tr("Move to the Recycle Bin", "Mover a la Papelera"), tr("Keep it all", "Dejarlo todo")];
        let widths = labels.map(|l| ui.button_width(l, None));
        let h = ROW.max(BODY.line() + 12.);
        if ui.button(id_of(1, "remove"), rect(c.x, c.y, widths[0], h), labels[0], None, Kind::Accent, !chosen.is_empty()) {
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        let beside = widths[0] + 8. + widths[1] <= c.w;
        if !beside {
            c.y += h + 8.;
        }
        let x = c.x + if beside { widths[0] + 8. } else { 0. };
        let keep = ui.button(id_of(1, "keep"), rect(x, c.y, widths[1], h), labels[1], None, Kind::Standard, true);
        c.y += h + 20.;
        if keep {
            s.left = None;
            return;
        }
        if !ui.is_open(ask) {
            return;
        }
        let n = count(chosen.len(), ("item", "elemento"), ("items", "elementos"));
        let title = fill(tr("Remove {0}?", "¿Quitar {0}?"), &[&n]);
        let keys = chosen.iter().any(|w| matches!(w, Left::Key(_)));
        let mut text = tr("Folders and shortcuts go to the Recycle Bin, so you can get them back.", "Las carpetas y los accesos van a la Papelera, así que puedes recuperarlos.").to_string();
        if keys {
            text = format!("{text} {}", tr("Registry keys are saved to a file in RustyManager's “backups” folder and then deleted.", "Las claves del registro se guardan en un archivo, en la carpeta «backups» de RustyManager, y después se borran."));
        }
        let w = 460f32.min(ui.size.0 - 32.);
        let th = ui.paragraph_height(&text, BODY, w - 48.);
        let buttons = [(tr("Remove", "Quitar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = ui.dialog(ask, &title, w, th, &buttons, |ui, r| {
            ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
            ui.node(id_of(ask, "text"), r, Role::Text, &text, true, 0);
        });
        let Some(i) = hit else { return };
        ui.close_popup();
        if i != 0 {
            return;
        }
        let (Some(places), Some(found)) = (self.world.apps.clone(), s.left.take()) else { return };
        let bin = self.world.sandbox.as_ref().map_or(Bin::Real, |d| Bin::Folder(d.join("bin")));
        let backups = self.world.dir.join("backups");
        s.message = None;
        s.removing = Some(Job::start(ui, move || uninstall::remove(&found.app, &places, &chosen, &bin, &backups)));
    }

    fn app_list(&mut self, ui: &mut Ui, c: &mut Col) {
        let ask = id_of(1, "uninstall?");
        let h = ROW.max(BODY.line() + 12.);
        let s = &mut self.uninstall;
        ui.label = Default::default();
        if let Typed::Changed(t) | Typed::Done(t) = ui.text_box(id_of(1, "app filter"), rect(c.x, c.y, c.w, h), &s.filter, BoxOpts { placeholder: tr("Search", "Buscar"), icon: Some('\u{E721}'), ..Default::default() }) {
            s.filter = t;
        }
        c.y += h + 8.;
        let sorts = [tr("Name", "Nombre"), tr("Size", "Tamaño"), tr("Date", "Fecha"), tr("Use", "Uso")];
        let w = ui.segmented_width(&sorts);
        ui.label = (tr("Sort by", "Ordenar por").into(), String::new());
        if let Some(i) = ui.segmented(id_of(1, "sort"), c.x + w, c.y + h / 2., &sorts, Some(s.sort), true) {
            s.sort = i;
        }
        ui.label = Default::default();
        // With large text the button does not fit beside the choices.
        if w + 44. > c.w {
            c.y += h + 8.;
        }
        let again = id_of(1, "refresh");
        let refresh = ui.button(again, rect(c.x + c.w - 36., c.y, 36., h), "", Some('\u{E72C}'), Kind::Standard, s.reading.is_none());
        if let Some(node) = ui.nodes.iter_mut().rfind(|n| n.id == again) {
            node.name = tr("Refresh the list", "Actualizar la lista").into();
        }
        ui.tip(again, tr("Refresh the list", "Actualizar la lista"));
        c.y += h + 12.;
        if refresh {
            s.message = None;
            self.read_apps(ui);
        }

        let s = &mut self.uninstall;
        let Some(apps) = &s.apps else {
            return cards::reading(ui, c);
        };
        let filter = s.filter.to_lowercase();
        let mut shown: Vec<&Installed> = apps.iter().filter(|a| a.name.to_lowercase().contains(&filter) || a.publisher.to_lowercase().contains(&filter)).collect();
        match s.sort {
            1 => shown.sort_by_key(|a| std::cmp::Reverse(a.size)),
            2 => shown.sort_by(|a, b| b.date.cmp(&a.date)),
            LAST_OPENED => shown.sort_by_key(|a| (a.opened.is_empty(), &a.opened)),
            _ => shown.sort_by_cached_key(|a| a.name.to_lowercase()),
        }
        if shown.is_empty() {
            return cards::note(ui, c, tr("Nothing here.", "No hay nada aquí."));
        }
        if s.sort == LAST_OPENED {
            cards::note(ui, c, tr("First, those you have not opened for longest. Windows notes what you open from Start, the taskbar or a folder, not what starts by itself.", "Primero, las que llevas más tiempo sin abrir. Windows anota lo que abres desde Inicio, la barra de tareas o una carpeta, no lo que arranca solo."));
        }
        let labels = [tr("Uninstall", "Desinstalar"), tr("Look again", "Comprobar")];
        let act = ui.button_width(labels[0], None).max(ui.button_width(labels[1], None));
        let row = (BODY.line() + CAPTION.line() + 16.).max(58.);
        let area = rect(c.x, c.y, c.w, shown.len() as f32 * row);
        ui.card(area);
        let clip = ui.clip_rect();
        let busy = s.running.as_ref().is_some_and(|r| r.job.is_some());
        let (right, texts) = (c.x + c.w - 12., c.x + 48.);
        let (mut asked, mut look_again) = (None, false);
        for (i, a) in shown.into_iter().enumerate() {
            let y = c.y + i as f32 * row;
            let cy = y + row / 2.;
            let running = s.running.as_ref().filter(|r| same(&r.app, a));
            let line = match running {
                Some(r) if r.job.is_some() => tr("Uninstalling…", "Desinstalando…").to_string(),
                _ => under(a, s.sort),
            };
            ui.label = Default::default();
            ui.node(id_of(1, ("app row", a.source, &a.key)), rect(c.x, y, c.w - act - 24., row), Role::Text, &format!("{}. {line}", a.name), true, 0);
            // Rows out of sight are only told to assistive programs and to the Tab key.
            if y < clip.bottom() && y + row > clip.y {
                if i > 0 {
                    ui.fill(rect(c.x + 1., y, c.w - 2., 1.), 0., ui.th.line);
                }
                let icon = s.looks.get(&(a.source, a.key.clone())).filter(|i| i.size.0 > 0);
                program_icon(ui, icon, 24., c.x + 26., cy);
                let room = right - texts - act - 12.;
                for (text, st, at, ink) in [(&a.name, BODY, if line.is_empty() { cy } else { cy - CAPTION.line() / 2. }, ui.th.ink), (&line, CAPTION, cy + BODY.line() / 2., ui.th.ink2)] {
                    let l = ui.text.layout(text, st, room);
                    ui.put(&l, texts, at - l.h / 2., ink);
                }
            }
            let waiting = running.is_some_and(|r| r.job.is_none());
            ui.label = (a.name.clone(), String::new());
            if ui.button(id_of(1, ("uninstall", a.source, &a.key)), rect(right - act, cy - 16., act, 32.), labels[waiting as usize], None, Kind::Standard, !busy && s.searching.is_none() && s.removing.is_none()) {
                if waiting {
                    look_again = true;
                } else {
                    asked = Some(a.clone());
                }
            }
            ui.label = Default::default();
        }
        c.y += area.h + 10.;
        if look_again && let Some(r) = &mut s.running {
            r.next = 0.;
            ui.wake_at(ui.now);
        }

        if let Some(a) = asked {
            (s.asking, s.message) = (Some(a), None);
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        let Some(a) = s.asking.as_ref().filter(|_| ui.is_open(ask)) else { return };
        let title = fill(tr("Uninstall {0}?", "¿Desinstalar {0}?"), &[&a.name]);
        let text = if a.source == Source::Package {
            tr("Windows removes it now, with what it saved inside itself. It does not ask again.", "Windows la quita ahora, con lo que guardaba dentro. No vuelve a preguntar.")
        } else {
            tr("Its own uninstaller opens, and may ask for an administrator's permission. Follow its steps; when it ends, you are shown what it left behind.", "Se abre su propio desinstalador, que puede pedir permiso de administrador. Sigue sus pasos; cuando termine, verás lo que haya dejado.")
        };
        let w = 460f32.min(ui.size.0 - 32.);
        let th = ui.paragraph_height(text, BODY, w - 48.);
        let buttons = [(labels[0], Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = ui.dialog(ask, &title, w, th, &buttons, |ui, r| {
            ui.paragraph(text, BODY, r.x, r.y, r.w, ui.th.ink);
            ui.node(id_of(ask, "text"), r, Role::Text, text, true, 0);
        });
        let Some(i) = hit else { return };
        ui.close_popup();
        if i == 0
            && let Some(app) = s.asking.take()
        {
            let run = app.clone();
            s.left = None;
            s.running = Some(Running { app, job: Some(Job::start(ui, move || uninstall::uninstall(&run))), next: 0., until: 0. });
        }
    }
}

fn removed(r: Removed) -> (Tone, String) {
    let done = count(r.done, ("item removed", "elemento quitado"), ("items removed", "elementos quitados"));
    if r.failed == 0 {
        return (Tone::Good, format!("{done}."));
    }
    let failed = count(r.failed, ("item", "elemento"), ("items", "elementos"));
    let text = fill(tr("{0}. {1} left in place: in use, not allowed or no longer there.", "{0}. Se ha dejado {1}: en uso, sin permiso o ya no estaba."), &[&done, &failed]);
    (Tone::Warn, text)
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};
    use crate::uninstall::tests::Fake;

    /// The whole way through, with a program that does nothing as its uninstaller.
    #[test]
    fn an_app_goes_and_only_what_is_ticked_follows() {
        let fake = Fake::new("window-uninstall");
        let places = fake.places.clone();
        let folder = fake.dir.join("Program Files").join("Sample Editor");
        let data = places.data[1].join("Sample Editor");
        for d in [&folder, &data] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("a.txt"), "x").unwrap();
        }
        fake.app("Editor", &[("DisplayName", "Sample Editor"), ("UninstallString", "cmd /c exit"), ("InstallLocation", folder.to_str().unwrap())]);
        let mut view = App::new(world(&fake.dir), None);
        view.world.apps = Some(places.clone());
        (view.live, view.page) = (false, Page::Uninstall);
        let mut ui = start(&mut view, (456., 3000.));
        view.read_apps(&ui);
        wait(&mut ui, &mut view, |v| v.uninstall.apps.is_some());

        click(&mut ui, &mut view, "Sample Editor: Uninstall");
        assert_eq!((ui.focus, overlap(&ui)), (find(&ui, "Cancel").id, None));
        click(&mut ui, &mut view, "Cancel");
        assert!(view.uninstall.running.is_none());

        click(&mut ui, &mut view, "Sample Editor: Uninstall");
        click(&mut ui, &mut view, "Uninstall");
        // It ended and the entry is still there: cancelled, or still working.
        wait(&mut ui, &mut view, |v| v.uninstall.running.as_ref().is_some_and(|r| r.job.is_none()));
        assert!(view.uninstall.left.is_none() && ui.cut.is_empty() && overlap(&ui).is_none());
        fake.forget("Editor");
        click(&mut ui, &mut view, "Sample Editor: Look again");
        wait(&mut ui, &mut view, |v| v.uninstall.left.is_some());
        let found = view.uninstall.left.as_ref().unwrap();
        assert_eq!(found.ticked, [false, false], "nothing is ticked beforehand");
        assert!(!find_any(&ui, "Move to the Recycle Bin").enabled);

        click(&mut ui, &mut view, &data.display().to_string());
        click(&mut ui, &mut view, "Move to the Recycle Bin");
        assert_eq!((ui.focus, overlap(&ui)), (find(&ui, "Cancel").id, None));
        click(&mut ui, &mut view, "Cancel");
        assert!(data.exists() && folder.exists());
        click(&mut ui, &mut view, "Move to the Recycle Bin");
        click(&mut ui, &mut view, "Remove");
        wait(&mut ui, &mut view, |v| v.uninstall.message.is_some());
        assert!(!data.exists() && folder.exists(), "only what was ticked");
        assert_eq!(std::fs::read_dir(fake.dir.join("bin")).unwrap().count(), 1);
    }
}
