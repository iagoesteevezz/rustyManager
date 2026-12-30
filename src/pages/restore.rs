//! Restore: settings of Windows that other programs changed.
use super::{cards::link_card, *};
use crate::restore::{self, Item, Setting, Taskbar};

#[derive(Default)]
pub struct State {
    /// Shown when there is no PC to read, which only happens in tests.
    sample: Vec<Setting>,
    /// What the user is being asked about: these to Windows' own, or nothing to undo.
    asking: Option<Option<Vec<Item>>>,
    message: Option<(Tone, String)>,
}

#[cfg(test)]
impl State {
    /// Made-up data for the pictures and for checking that everything fits.
    pub fn sample() -> Self {
        let sample = Item::ALL.into_iter().zip([0, 3, 1, 0, 1]).map(|(item, now)| Setting { item, now }).collect();
        let message = Some((Tone::Info, refused(&[Item::Widgets])));
        Self { sample, message, asking: None }
    }
}

fn name(item: Item) -> &'static str {
    match item {
        Item::Alignment => tr("Alignment of the icons", "Alineación de los iconos"),
        Item::Search => tr("Search on the taskbar", "Búsqueda en la barra"),
        Item::TaskView => tr("Task view button", "Botón Vista de tareas"),
        Item::Widgets => tr("Widgets button", "Botón de widgets"),
        Item::AutoHide => tr("Hide automatically", "Ocultar automáticamente"),
    }
}

fn value(item: Item, v: u32) -> &'static str {
    match (item, v) {
        (Item::Alignment, 0) => tr("Left", "Izquierda"),
        (Item::Alignment, 1) => tr("Center", "Centro"),
        (Item::Search, 0) => tr("Hidden", "Oculta"),
        (Item::Search, 1) => tr("Icon only", "Solo el icono"),
        (Item::Search, 2) => tr("Search box", "Cuadro de búsqueda"),
        (Item::Search, 3) => tr("Icon and label", "Icono y texto"),
        (Item::TaskView | Item::Widgets, 0) => tr("Hidden", "Oculto"),
        (Item::TaskView | Item::Widgets, 1) => tr("Shown", "Visible"),
        (Item::AutoHide, 0) => tr("No", "No"),
        (Item::AutoHide, _) => tr("Yes", "Sí"),
        _ => tr("Another value", "Otro valor"),
    }
}

fn refused(items: &[Item]) -> String {
    let names = items.iter().map(|i| name(*i)).collect::<Vec<_>>().join(", ");
    fill(tr("Windows does not let this be changed from here: {0}. Change it in the taskbar settings.", "Windows no deja cambiar esto desde aquí: {0}. Cámbialo en la configuración de la barra de tareas."), &[&names])
}

impl App {
    /// The taskbar settings of the PC we work on.
    pub(super) fn taskbar(&self) -> Option<Taskbar> {
        let user = self.world.roots.as_ref()?.user.clone();
        // Hiding by itself is not in the registry we can redirect, so only the real PC offers it.
        #[cfg(not(test))]
        let bar = self.world.sandbox.is_none().then_some(restore::BAR);
        #[cfg(test)]
        let bar = None;
        Some(Taskbar { user, bar })
    }

    pub(super) fn taskbar_settings(&self) -> Vec<Setting> {
        self.taskbar().map_or_else(|| self.restore.sample.clone(), |t| restore::read(&t))
    }

    pub(super) fn restore(&mut self, ui: &mut Ui, c: &mut Col) {
        let settings = self.taskbar_settings();
        let changed: Vec<Item> = settings.iter().filter(|s| s.changed()).map(|s| s.item).collect();
        if let Some((tone, text)) = &self.restore.message {
            cards::info(ui, c, *tone, text);
        }
        let mut asked = None;

        cards::group(ui, c, tr("Taskbar", "Barra de tareas"));
        let title = if changed.is_empty() { tr("As Windows has it", "Como viene en Windows").to_string() } else { count(changed.len(), ("setting changed", "ajuste cambiado"), ("settings changed", "ajustes cambiados")) };
        let desc = tr("You or a program may have changed these. Nothing is wrong with that.", "Pueden haberlos cambiado tú o un programa. No tiene nada de malo.");
        let summary = Card { glyph: Some('\u{E90E}'), title: &title, desc, control: 0. };
        if changed.is_empty() {
            cards::card(ui, c, &summary);
            ui.label = Default::default();
        } else if cards::action(ui, c, summary, tr("Put all back", "Restaurar todo"), Kind::Accent, true) {
            asked = Some(Some(changed.clone()));
        }
        for s in &settings {
            let (now, windows) = (value(s.item, s.now), value(s.item, s.item.windows()));
            let desc = if s.changed() { fill(tr("Now: {0}  →  Windows: {1}", "Ahora: {0}  →  Windows: {1}"), &[&now, &windows]) } else { now.to_string() };
            let what = Card { title: name(s.item), desc: &desc, ..Default::default() };
            if !s.changed() {
                let top = c.y;
                cards::card(ui, c, &what);
                ui.label = Default::default();
                ui.node(ui.id(("setting", what.title)), rect(c.x, top, c.w, c.y - top - 3.), Role::Text, &format!("{}: {desc}", what.title), true, 0);
            } else if cards::action(ui, c, what, tr("Put back", "Restaurar"), Kind::Standard, true) {
                asked = Some(Some(vec![s.item]));
            }
        }
        if restore::can_undo(&self.world.dir) {
            let what = Card { glyph: Some('\u{E7A7}'), title: tr("Undo", "Deshacer"), desc: tr("Back to how it was before putting it back.", "Volver a como estaba antes de restaurar."), control: 0. };
            if cards::action(ui, c, what, tr("Undo", "Deshacer"), Kind::Standard, true) {
                asked = Some(None);
            }
        }

        cards::group(ui, c, tr("Change these in Windows", "Se cambian en Windows"));
        cards::note(ui, c, tr("Windows does not let programs change them for you.", "Windows no deja que un programa los cambie por ti."));
        for (glyph, title, desc, to) in [
            ('\u{E71D}', tr("Default browser and apps", "Navegador y apps predeterminadas"), tr("What opens links and each kind of file.", "Qué abre los enlaces y cada tipo de archivo."), "ms-settings:defaultapps"),
            // Folder Options.
            ('\u{E8B7}', tr("File Explorer", "Explorador de archivos"), tr("How folders open and what they show.", "Cómo se abren las carpetas y qué muestran."), "shell:::{6DFD7C5C-2451-11d3-A299-00C04F8EF6AF}"),
            ('\u{E713}', tr("Taskbar settings", "Configuración de la barra"), tr("The rest of the taskbar.", "Lo demás de la barra de tareas."), "ms-settings:taskbar"),
        ] {
            if link_card(ui, c, Card { glyph: Some(glyph), title, desc, control: 0. }, '\u{E8A7}') {
                super::open(to);
            }
        }
        self.confirm_restore(ui, asked, &settings);
    }

    fn confirm_restore(&mut self, ui: &mut Ui, asked: Option<Option<Vec<Item>>>, settings: &[Setting]) {
        let ask = id_of(1, "restore?");
        if let Some(a) = asked {
            (self.restore.asking, self.restore.message) = (Some(a), None);
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        let Some(a) = self.restore.asking.as_ref().filter(|_| ui.is_open(ask)) else { return };
        let (title, yes, text) = match a {
            Some(items) => {
                let lines: Vec<String> = settings.iter().filter(|s| items.contains(&s.item)).map(|s| format!("{}: {} → {}", name(s.item), value(s.item, s.now), value(s.item, s.item.windows()))).collect();
                let after = tr("You can undo it afterwards.", "Después podrás deshacerlo.");
                (tr("Put Windows' own back?", "¿Volver a lo de Windows?"), tr("Put back", "Restaurar"), format!("{}\n\n{after}", lines.join("\n")))
            }
            None => (tr("Undo?", "¿Deshacer?"), tr("Undo", "Deshacer"), tr("The taskbar goes back to how it was before putting it back.", "La barra de tareas vuelve a como estaba antes de restaurarla.").to_string()),
        };
        let w = 460f32.min(ui.size.0 - 32.);
        let th = ui.paragraph_height(&text, BODY, w - 48.);
        let buttons = [(yes, Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = ui.dialog(ask, title, w, th, &buttons, |ui, r| {
            ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
            ui.node(id_of(ask, "text"), r, Role::Text, &text, true, 0);
        });
        let Some(i) = hit else { return };
        ui.close_popup();
        let (Some(a), Some(t)) = (self.restore.asking.take(), self.taskbar()) else { return };
        if i != 0 {
            return;
        }
        let done = match a {
            Some(items) => restore::put_back(&t, &self.world.dir, &items),
            None => restore::undo(&t, &self.world.dir),
        };
        self.restore.message = match done {
            Ok(no) if no.is_empty() => Some((Tone::Good, tr("Done.", "Hecho.").to_string())),
            Ok(no) => Some((Tone::Info, refused(&no))),
            Err(e) => Some((Tone::Bad, format!("{} {e}", tr("It could not be changed:", "No se pudo cambiar:")))),
        };
        #[cfg(not(test))]
        if self.world.sandbox.is_none() {
            restore::announce();
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::{super::tests::*, *};
    use crate::{lang::Lang, startup::Roots};
    use windows::Win32::System::Registry::{REG_DWORD, RegCloseKey};

    #[test]
    fn the_taskbar_is_put_back_after_asking_and_undone() {
        for lang in [Lang::English, Lang::Spanish] {
            let dir = sys::test_dir("window-restore");
            let user = crate::restore::tests::private(&dir);
            let key = user.create(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced").unwrap();
            key.put("TaskbarAl", REG_DWORD, &0u32.to_le_bytes()).unwrap();
            let mut view = App::new(world(&dir), None);
            let machine = crate::startup::Hive { key: user.key, under: "Machine".into() };
            view.world.roots = Some(Roots { user: user.clone(), machine, user_folder: dir.join("a"), machine_folder: dir.join("b") });
            (view.live, view.page) = (false, Page::Restore);
            lang::set(lang);
            view.settings.lang = lang;
            let mut ui = start(&mut view, (crate::app::PANEL.0, 4000.));
            let left = |v: &App| v.taskbar_settings()[0].now == 0;
            let all = format!("{}: {}", count(1, ("setting changed", "ajuste cambiado"), ("settings changed", "ajustes cambiados")), tr("Put all back", "Restaurar todo"));
            click(&mut ui, &mut view, &all);
            assert_eq!(ui.focus, find(&ui, tr("Cancel", "Cancelar")).id);
            assert_eq!(overlap(&ui), None);
            click(&mut ui, &mut view, tr("Cancel", "Cancelar"));
            assert!(left(&view) && !restore::can_undo(&view.world.dir));
            click(&mut ui, &mut view, &all);
            // The one of the dialog is on top of the one of the card.
            click(&mut ui, &mut view, tr("Put back", "Restaurar"));
            ui.pass(&mut view);
            assert!(!left(&view) && restore::can_undo(&view.world.dir));
            click(&mut ui, &mut view, tr("Undo", "Deshacer"));
            click(&mut ui, &mut view, tr("Undo", "Deshacer"));
            ui.pass(&mut view);
            assert!(left(&view) && !restore::can_undo(&view.world.dir));
            assert!(ui.cut.is_empty() && overlap(&ui).is_none());
            drop(key);
            unsafe { RegCloseKey(user.key) }.ok().unwrap();
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
