//! What starts with Windows, each with its switch.
use super::*;
use crate::{procs, startup::{self, Entry, Source}};
use std::io;

pub(super) type Listed = Vec<(Entry, procs::Details)>;

#[derive(Default)]
pub struct State {
    pub entries: Option<Vec<(Entry, Look)>>,
    reading: Option<Job<Listed>>,
    /// A change that waits for the administrator.
    changing: Option<Job<io::Result<()>>>,
    message: Option<(Tone, String)>,
}

fn origin(s: Source) -> &'static str {
    match s {
        Source::UserRun | Source::UserFolder => tr("Only for you", "Solo para ti"),
        _ => tr("For everyone  ·  needs an administrator", "Para todos  ·  necesita administrador"),
    }
}

/// Its program only starts another one, so its name says nothing: "Update" for Discord, for example.
pub(super) fn starter(e: &Entry) -> bool {
    let name = e.program.as_ref().and_then(|p| p.file_stem()).unwrap_or_default().to_string_lossy().to_lowercase();
    ["update", "cmd", "powershell", "pwsh", "rundll32", "wscript", "cscript", "mshta", "explorer"].contains(&name.as_str())
}

/// With names and icons of `side` pixels, by name.
pub(super) fn read(roots: &Roots, side: u32) -> Listed {
    let look = |e: &Entry| e.program.as_ref().map(|p| procs::details(p, side)).unwrap_or_default();
    let mut all: Listed = {
        let found = startup::list(roots);
        let looks = crate::walk::each(&found, look);
        found.into_iter().zip(looks).collect()
    };
    for (e, look) in &mut all {
        look.name = look.name.take().filter(|_| !starter(e));
    }
    all.sort_by_cached_key(|(e, look)| look.name.as_ref().unwrap_or(&e.name).to_lowercase());
    all
}

impl App {
    pub(super) fn read_startup(&mut self, ui: &Ui) {
        let (Some(roots), side) = (self.world.roots.clone(), (24. * ui.scale) as u32) else { return };
        self.startup.reading = Some(Job::start(ui, move || read(&roots, side)));
    }

    pub(super) fn startups(&mut self, ui: &mut Ui, c: &mut Col) {
        let s = &mut self.startup;
        if let Some(found) = s.reading.as_ref().and_then(Job::take) {
            s.entries = Some(found.into_iter().map(|(e, d)| (e, d.into())).collect());
            s.reading = None;
        }
        if let Some(done) = s.changing.as_ref().and_then(Job::take) {
            s.changing = None;
            self.changed(ui, done);
        }
        if self.live && self.startup.entries.is_none() && self.startup.reading.is_none() {
            self.read_startup(ui);
        }
        cards::note(ui, c, tr("Switching an app off only stops it from starting with Windows. It is not uninstalled, and you can switch it back on here or in Task Manager.", "Al desactivar una app solo deja de arrancar con Windows. No se desinstala, y puedes volver a activarla aquí o en el Administrador de tareas."));
        let s = &self.startup;
        if let Some((tone, text)) = &s.message {
            cards::info(ui, c, *tone, text);
        }
        let Some(entries) = &s.entries else {
            return cards::reading(ui, c);
        };
        let mut flip = None;
        let words = [tr("On", "Sí"), tr("Off", "No")];
        for packages in [false, true] {
            let of_kind: Vec<_> = entries.iter().filter(|(e, _)| (e.source == Source::Package) == packages).collect();
            if packages && of_kind.is_empty() {
                break;
            }
            if packages {
                cards::group(ui, c, tr("Apps from the Store", "Apps de la Tienda"));
            } else {
                let on = of_kind.iter().filter(|(e, _)| e.on).count();
                let text = fill(tr("{0} of {1} on", "{0} de {1} activados"), &[&on, &of_kind.len()]);
                ui.heading(&text, HEADING, c.x + 1., c.y + 10., c.w);
                c.y += HEADING.line() + 8.;
            }
            for (e, look) in of_kind {
                let title = look.name.as_deref().unwrap_or(&e.name);
                let under = match (packages, e.program.is_some() || e.source == Source::UserFolder || e.source == Source::MachineFolder) {
                    (true, _) => String::new(),
                    (_, true) => origin(e.source).to_string(),
                    (_, false) => format!("{}  ·  {}", origin(e.source), tr("its program was not found", "no se encuentra su programa")),
                };
                let word = words[!e.on as usize];
                let w = ui.measure(word, BODY);
                let tw = c.w - 58. - if packages { w + 28. } else { 72. };
                let (h1, h2) = (ui.paragraph_height(title, BODY, tw), ui.paragraph_height(&under, CAPTION, tw));
                let r = cards::panel(ui, c, (h1 + h2 + 22.).max(if packages { 48. } else { 60. }));
                program_icon(ui, look.icon.as_ref(), 24., r.x + 29., r.cy());
                let y = r.cy() - (h1 + h2) / 2.;
                ui.paragraph(title, BODY, r.x + 58., y, tw, ui.th.ink);
                ui.paragraph(&under, CAPTION, r.x + 58., y + h1, tw, ui.th.ink2);
                let id = id_of(1, ("start", e.source, &e.id));
                if packages {
                    ui.say(word, BODY, r.right() - 16. - w, r.cy(), w + 1., ui.th.ink2);
                    ui.node(id, r, Role::Text, &format!("{title}: {word}"), true, 0);
                    continue;
                }
                // Whoever wants to know exactly what runs finds it by pointing at the name.
                let texts = id_of(id, "texts");
                ui.node(texts, rect(r.x, r.y, r.w - 68., r.h), Role::Handle, "", true, 0);
                ui.tip(texts, &e.command);
                ui.label = (title.to_string(), format!("{under}. {}", e.command));
                if ui.toggle(id, r.right() - 16., r.cy(), e.on, s.changing.is_none()) {
                    flip = Some((e.source, e.id.clone(), !e.on));
                }
                ui.label = Default::default();
            }
            if packages {
                let what = Card { glyph: Some('\u{E713}'), title: tr("Change them in Windows' settings", "Cambiarlas en la Configuración de Windows"), desc: tr("Windows keeps these to itself.", "Windows se reserva este cambio."), control: 0. };
                if cards::link_card(ui, c, what, '\u{E8A7}') {
                    super::open("ms-settings:startupapps");
                }
            }
        }
        let Some((source, id, on)) = flip else { return };
        let Some(roots) = &self.world.roots else { return };
        self.startup.message = None;
        if source.needs_admin() && self.world.sandbox.is_none() {
            self.startup.changing = Some(Job::start(ui, move || crate::app::set_as_administrator(source, &id, on)));
        } else {
            let done = startup::set(roots, source, &id, on);
            self.changed(ui, done);
        }
    }

    fn changed(&mut self, ui: &Ui, done: io::Result<()>) {
        self.startup.message = done.err().map(|e| match e.kind() {
            io::ErrorKind::PermissionDenied => (Tone::Info, tr("Nothing was changed: Windows needs an administrator's permission for that one.", "No se ha cambiado nada: Windows necesita permiso de administrador para ese programa.").into()),
            io::ErrorKind::NotFound => (Tone::Info, tr("It is no longer there. The list is up to date now.", "Ya no está. La lista se ha actualizado.").into()),
            _ => (Tone::Bad, format!("{} {e}", tr("It could not be changed:", "No se pudo cambiar:"))),
        });
        self.read_startup(ui);
    }
}
