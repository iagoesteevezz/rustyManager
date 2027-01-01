//! Processes, gathered by program. The list is read only while this page can be seen.
use super::*;
use crate::procs::{self, Closed, Id as Pid, Lister, Program, Section, Way};

/// What the user is being asked about.
struct Ask {
    name: String,
    ids: Vec<Pid>,
    windows: bool,
}

#[derive(Default)]
pub struct State {
    lister: Lister,
    pub programs: Vec<Program>,
    /// Names and icons by key; those being read are in `reading`.
    looks: HashMap<String, Look>,
    reading: Option<Job<Vec<(String, procs::Details)>>>,
    section: usize,
    filter: String,
    /// The order the rows were in, kept while the pointer is over them.
    rows: Vec<String>,
    asking: Option<Ask>,
    closing: Option<(Job<Closed>, String, Way)>,
    message: Option<(Tone, String)>,
    next: f64,
}

const SECTIONS: [Section; 3] = [Section::App, Section::Background, Section::Windows];

impl State {
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.closing.is_none()
    }
    /// Another page is shown: what was read is not kept, except the names and icons.
    pub fn leave(&mut self) {
        *self = Self { looks: std::mem::take(&mut self.looks), ..Default::default() };
    }
    fn name<'a>(&'a self, p: &'a Program) -> &'a str {
        self.looks.get(&p.key).and_then(|l| l.name.as_deref()).unwrap_or(&p.name)
    }
    fn poll(&mut self) {
        if let Some(found) = self.reading.as_ref().and_then(Job::take) {
            self.looks.extend(found.into_iter().map(|(k, d)| (k, d.into())));
            self.reading = None;
        }
        if let Some(done) = self.closing.as_ref().and_then(|c| c.0.take())
            && let Some((_, name, way)) = self.closing.take()
        {
            self.message = Some(told(&name, way, done));
            self.next = 0.;
        }
    }
    /// Reads the files of the programs not seen before.
    fn look(&mut self, ui: &Ui) {
        if self.reading.is_some() {
            return;
        }
        let new: Vec<(String, PathBuf)> = self.programs.iter().filter(|p| !self.looks.contains_key(&p.key)).filter_map(|p| Some((p.key.clone(), p.path.clone()?))).collect();
        if !new.is_empty() {
            let side = (24. * ui.scale) as u32;
            self.reading = Some(Job::start(ui, move || crate::walk::each(&new, |(k, p)| (k.clone(), procs::details(p, side)))));
        }
    }
    /// The keys to show, in order.
    fn sort(&mut self, hold: bool) {
        let filter = self.filter.to_lowercase();
        let mut shown: Vec<&Program> = self.programs.iter().filter(|p| p.section == SECTIONS[self.section] && (filter.is_empty() || self.name(p).to_lowercase().contains(&filter) || p.name.to_lowercase().contains(&filter))).collect();
        shown.sort_by_key(|p| std::cmp::Reverse(p.memory));
        if hold {
            // Rows do not move under the pointer; new ones go last.
            shown.sort_by_key(|p| self.rows.iter().position(|k| *k == p.key).unwrap_or(usize::MAX));
        }
        self.rows = shown.into_iter().map(|p| p.key.clone()).collect();
    }
}

fn told(name: &str, way: Way, c: Closed) -> (Tone, String) {
    if c.refused > 0 && c.done == 0 {
        return (Tone::Warn, fill(tr("Windows did not let us close {0}.", "Windows no ha dejado cerrar {0}."), &[&name]));
    }
    match way {
        Way::Ask if c.done > 0 => (Tone::Info, fill(tr("{0} was asked to close. If something is not saved, it will ask you in its window.", "Le hemos pedido a {0} que se cierre. Si tiene algo sin guardar, te preguntará en su ventana."), &[&name])),
        _ => (Tone::Good, fill(tr("{0} is closed.", "{0} ya está cerrado."), &[&name])),
    }
}

impl App {
    pub(super) fn processes(&mut self, ui: &mut Ui, c: &mut Col) {
        let s = &mut self.processes;
        s.poll();
        if self.live {
            if !ui.visible {
                ui.wake_at(ui.now + 1000.);
            } else if ui.now >= s.next {
                s.programs = s.lister.list();
                s.look(ui);
                // The first list has no processor times yet, so the second one comes soon.
                s.next = ui.now + if s.next == 0. { 500. } else { 2000. };
            }
            if ui.visible {
                ui.wake_at(s.next);
            }
        }
        if let Some((tone, text)) = &s.message {
            cards::info(ui, c, *tone, text);
        }
        // Sections and search.
        let names = [tr("Apps", "Apps"), tr("Background", "Segundo plano"), "Windows"];
        let h = ROW.max(BODY.line() + 12.);
        let w = ui.segmented_width(&names);
        ui.label = (tr("Show", "Mostrar").into(), String::new());
        if let Some(i) = ui.segmented(id_of(1, "section"), c.x + w, c.y + h / 2., &names, Some(s.section), true) {
            (s.section, s.message) = (i, None);
        }
        ui.label = Default::default();
        let wide = c.w - w - 16. >= 160.;
        let bw = if wide { (c.w - w - 16.).min(280.) } else { c.w };
        if !wide {
            c.y += h + 8.;
        }
        let place = rect(c.x + c.w - bw, c.y, bw, h);
        if let Typed::Changed(t) | Typed::Done(t) = ui.text_box(id_of(1, "filter"), place, &s.filter, BoxOpts { placeholder: tr("Search", "Buscar"), icon: Some('\u{E721}'), ..Default::default() }) {
            s.filter = t;
        }
        c.y += h + 12.;

        // Closing asks a window; what has none is ended.
        let labels = [tr("Close", "Cerrar"), tr("End", "Finalizar")];
        let label = labels[(SECTIONS[s.section] != Section::App) as usize];
        let act = ui.button_width(label, None);
        let can = SECTIONS[s.section] != Section::Windows;
        let (right, texts) = (c.x + c.w - 12., c.x + 48.);

        let row = (BODY.line() + CAPTION.line() + 16.).max(58.);
        let area = rect(c.x, c.y, c.w, s.rows.len() as f32 * row);
        let hold = area.has(ui.pointer()) && ui.clip_rect().has(ui.pointer()) || ui.any_popup();
        s.sort(hold);
        if s.rows.is_empty() {
            let text = if s.programs.is_empty() { tr("Reading…", "Leyendo…") } else { tr("Nothing here.", "No hay nada aquí.") };
            cards::note(ui, c, text);
            return;
        }
        let r = rect(c.x, c.y, c.w, s.rows.len() as f32 * row);
        ui.card(r);
        let clip = ui.clip_rect();
        let mut asked = None;
        for (i, key) in s.rows.iter().enumerate() {
            let y = c.y + i as f32 * row;
            // Rows out of sight are only told to assistive programs and to the Tab key.
            let shown = y < clip.bottom() && y + row > clip.y;
            let Some(p) = s.programs.iter().find(|p| p.key == *key) else { continue };
            let name = s.name(p);
            let used = size(p.memory);
            let share = format!("{:.0} %", p.cpu * 100.);
            let cy = y + row / 2.;
            let mut under = format!("{used}  ·  {share}");
            if p.elevated && can {
                under = format!("{under}  ·  {}", tr("administrator", "administrador"));
            }
            ui.label = Default::default();
            ui.node(id_of(1, ("row", key)), rect(c.x, y, c.w - act - 24., row), Role::Text, &format!("{name}. {}: {used}. {}: {share}. {}", tr("Memory", "Memoria"), tr("Processor", "Procesador"), count(p.ids.len(), ("process", "proceso"), ("processes", "procesos"))), true, 0);
            if shown {
                if i > 0 {
                    ui.fill(rect(c.x + 1., y, c.w - 2., 1.), 0., ui.th.line);
                }
                program_icon(ui, s.looks.get(key).and_then(|l| l.icon.as_ref()), 24., c.x + 26., cy);
                let room = right - texts - if can { act + 12. } else { 0. };
                for (text, st, at, ink) in [(name, BODY, cy - CAPTION.line() / 2., ui.th.ink), (&under, CAPTION, cy + BODY.line() / 2., ui.th.ink2)] {
                    let l = ui.text.layout(text, st, room);
                    ui.put(&l, texts, at - l.h / 2., ink);
                }
            }
            if can {
                let windows = p.section == Section::App;
                ui.label = (name.to_string(), String::new());
                if ui.button(id_of(1, ("close", key)), rect(right - act, cy - 16., act, 32.), label, None, Kind::Standard, !p.elevated && s.closing.is_none()) {
                    asked = Some(Ask { name: name.to_string(), ids: p.ids.clone(), windows });
                }
                ui.label = Default::default();
            }
        }
        c.y += r.h + 10.;
        if !can {
            cards::note(ui, c, tr("Windows and its services, and what other users have open. They can't be closed from here.", "Windows, sus servicios y lo que tienen abierto otros usuarios. Desde aquí no se pueden cerrar."));
        }

        let ask = id_of(1, "close?");
        if let Some(a) = asked {
            let cancel = if a.windows { 2usize } else { 1 };
            (s.asking, s.message) = (Some(a), None);
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", cancel)), ui.focus_ring);
        }
        let Some(a) = s.asking.as_ref().filter(|_| ui.is_open(ask)) else { return };
        let title = fill(tr("Close {0}?", "¿Cerrar {0}?"), &[&a.name]);
        let text = if a.windows {
            tr("Close asks it as its own X button does, so it can offer to save. Force ends it at once, and anything not saved is lost.", "Cerrar se lo pide como el botón X de su ventana, y así puede ofrecerte guardar. Forzar lo termina al momento y se pierde lo que no esté guardado.")
        } else {
            tr("It has no window to ask you anything: it ends at once. It may be syncing or updating something, and it may start again by itself.", "No tiene ventana para preguntarte nada: termina al momento. Puede estar sincronizando o actualizando algo, y puede volver a abrirse solo.")
        };
        let w = 460f32.min(ui.size.0 - 32.);
        let th = ui.paragraph_height(text, BODY, w - 48.);
        let cancel = (tr("Cancel", "Cancelar"), Kind::Standard, true);
        let force = (tr("Force", "Forzar"), Kind::Standard, true);
        let all = [(labels[0], Kind::Accent, true), force, cancel];
        let end = [(labels[1], Kind::Accent, true), cancel];
        let hit = ui.dialog(ask, &title, w, th, if a.windows { &all } else { &end }, |ui, r| {
            ui.paragraph(text, BODY, r.x, r.y, r.w, ui.th.ink);
            ui.node(id_of(ask, "text"), r, Role::Text, text, true, 0);
        });
        let Some(i) = hit else { return };
        ui.close_popup();
        let way = match (a.windows, i) {
            (true, 0) => Way::Ask,
            (true, 1) | (false, 0) => Way::Force,
            _ => return,
        };
        let (ids, only) = (a.ids.clone(), self.world.sandbox.clone());
        s.closing = Some((Job::start(ui, move || procs::close(&ids, way, only.as_deref())), a.name.clone(), way));
    }
}
