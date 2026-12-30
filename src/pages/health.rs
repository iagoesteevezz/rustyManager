//! Health check: goes through the PC step by step, and then files that can go and apps that start with Windows are in
//! one list to choose from.
use super::*;
use crate::{background::{Used, usage}, clean::{self, Group, Kind as What, Outcome, Progress}, startup::{self, Entry}};
use std::{io, sync::{Arc, atomic::Ordering::Relaxed}};

/// What Windows and the apps make again by themselves.
const KINDS: [What; 3] = [What::Temp, What::CrashReports, What::ShaderCache];

pub struct Found {
    files: Vec<(Group, bool)>,
    /// With whether the user wants it to stop starting.
    starts: Vec<(Entry, Look, bool)>,
    /// Whether Windows says the PC is protected.
    guarded: Option<bool>,
}

/// What a check reads: files, apps that start with Windows, the apps used the most and the protection.
type Read = (Vec<Group>, startups::Listed, Vec<Used>, Option<bool>);

/// What was done with the files, how many apps were switched off and the last one that could not be.
type Done = (Outcome, usize, Option<String>);

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Looking(Job<Read>),
    Ready(Found),
    Working(Job<Done>),
    Done(Done),
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    progress: Arc<Progress>,
    /// The apps used the most this week, if the user wants it counted.
    used: Vec<Used>,
    /// When what was found began to be told, step by step.
    told: f64,
}

/// Milliseconds between one step ticked off and the next.
const STEP: f64 = 230.;
const STEPS: usize = KINDS.len() + 2;

impl State {
    pub fn stop(&self) {
        self.progress.stop.store(true, Relaxed);
    }

    fn poll(&mut self, ui: &Ui) {
        let next = match &self.phase {
            Phase::Looking(job) => job.take().map(|(groups, starts, used, guarded)| {
                (self.used, self.told) = (used, if ui.motion { ui.now } else { f64::MIN });
                // Deleting still has to be confirmed. Which apps start with Windows is up to the user.
                let files = groups.into_iter().map(|g| (g, true)).collect();
                Phase::Ready(Found { files, starts: starts.into_iter().map(|(e, d)| (e, d.into(), false)).collect(), guarded })
            }),
            Phase::Working(job) => job.take().map(Phase::Done),
            _ => None,
        };
        if let Some(next) = next {
            self.phase = next;
        }
    }

    /// The steps ticked off by now, until all of them have been seen.
    fn telling(&self, ui: &Ui) -> Option<usize> {
        match self.phase {
            Phase::Looking(_) => Some(0),
            Phase::Ready(_) if ui.now < self.told + STEP * (STEPS as f64 + 1.) => Some(((ui.now - self.told) / STEP) as usize + 1),
            _ => None,
        }
    }
}

#[cfg(test)]
impl State {
    /// Made-up data for the pictures and for checking that everything fits.
    pub fn sample() -> Self {
        let group = |kind, mb: u64, count| Group { kind, roots: vec![], files: vec![], count, bytes: mb << 20, busy: false };
        let entry = |name: &str, on| (Entry { source: startup::Source::UserRun, id: name.into(), name: name.into(), command: String::new(), program: None, on: true }, Look { name: None, icon: None }, on);
        let files = vec![(group(What::Temp, 1_350, 4_210), true), (group(What::CrashReports, 12, 2), true), (group(What::ShaderCache, 512, 310), false)];
        let used = [("Code Editor", 41_400), ("A Browser with a Really Long Name That Never Ends", 9_000), ("Notes", 40)].map(|(name, seconds)| Used { path: name.into(), name: name.into(), seconds }).into();
        Self { phase: Phase::Ready(Found { files, starts: vec![entry("Cloud Sync", false), entry("A Music Player with a Really Long Name That Never Ends", true)], guarded: Some(true) }), used, ..Default::default() }
    }
}

fn title(kind: What) -> &'static str {
    match kind {
        What::Temp => tr("Old temporary files", "Archivos temporales antiguos"),
        What::CrashReports => tr("Crash reports", "Informes de errores"),
        _ => tr("Graphics cache", "Caché de gráficos"),
    }
}

fn duration(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => tr("Under a minute", "Menos de un minuto").into(),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// A card with a box to tick, which can be clicked anywhere. Returns whether it was.
fn tick(ui: &mut Ui, c: &mut Col, on: bool, title: &str, value: &str, icon: impl FnOnce(&mut Ui, f32, f32)) -> bool {
    let vw = ui.measure(value, BODY);
    let w = c.w - 92. - vw - if value.is_empty() { 16. } else { 32. };
    let h = ui.paragraph_height(title, BODY, w);
    let r = cards::panel(ui, c, (h + 24.).max(52.));
    let words = ui.id(("words", title));
    let st = ui.node(words, r, Role::Handle, "", true, 0);
    ui.touch(words, r, 4., st);
    ui.label = (title.into(), value.into());
    let flipped = ui.checkbox(ui.id(("tick", title)), r.x + 16., r.cy(), on, true) | ui.clicked(words);
    ui.label = Default::default();
    icon(ui, r.x + 64., r.cy());
    ui.paragraph(title, BODY, r.x + 92., r.cy() - h / 2., w, ui.th.ink);
    ui.say(value, BODY, r.right() - 16. - vw, r.cy(), vw + 1., ui.th.ink2);
    flipped
}

/// A card with an app and its switch. Returns whether it was flipped.
fn starter(ui: &mut Ui, c: &mut Col, name: &str, icon: Option<&Image>, on: bool) -> bool {
    let w = c.w - 56. - 72.;
    let h = ui.paragraph_height(name, BODY, w);
    let r = cards::panel(ui, c, (h + 24.).max(52.));
    program_icon(ui, icon, 24., r.x + 30., r.cy());
    ui.paragraph(name, BODY, r.x + 56., r.cy() - h / 2., w, ui.th.ink);
    ui.label = (name.into(), tr("Starts with Windows", "Arranca con Windows").into());
    let flipped = ui.toggle(ui.id("starts"), r.right() - 16., r.cy(), on, true);
    ui.label = Default::default();
    flipped
}

fn glyph(kind: What) -> char {
    match kind {
        What::Temp => '\u{E823}',
        What::CrashReports => '\u{E9D9}',
        _ => '\u{E7FC}',
    }
}

/// What is looked at, one after another, with what was found in those that are `told`.
fn steps(ui: &mut Ui, c: &mut Col, found: Option<&Found>, told: usize) {
    let good = tr("Fine", "Bien");
    let mut all: Vec<(char, &str, String)> = KINDS
        .iter()
        .map(|k| {
            let bytes: u64 = found.map_or(0, |f| f.files.iter().filter(|g| g.0.kind == *k).map(|g| g.0.bytes).sum());
            (glyph(*k), title(*k), if bytes > 0 { size(bytes) } else { good.into() })
        })
        .collect();
    let starts = found.map_or(0, |f| f.starts.len());
    all.push(('\u{E7E8}', tr("Startup apps", "Programas de inicio"), if starts > 0 { count(starts, ("app", "app"), ("apps", "apps")) } else { good.into() }));
    all.push(('\u{EA18}', tr("Protection", "Protección"), if found.is_some_and(|f| f.guarded == Some(false)) { tr("Look at it", "Revísala").into() } else { good.into() }));
    let row = (BODY.line() + 18.).max(40.);
    let r = cards::panel(ui, c, row * all.len() as f32 + 8.);
    for (i, (glyph, name, value)) in all.iter().enumerate() {
        let (cy, on) = (r.y + 4. + (i as f32 + 0.5) * row, i < told);
        let t = ui.anim(id_of(1, ("step", i)), on as u8 as f32, 300.);
        let ink = ui.th.ink2.mix(ui.th.ink, t);
        ui.icon(*glyph, 18., r.x + 26., cy, ink);
        let mut right = r.right() - 20.;
        if on {
            ui.glyph('\u{EC61}', 16., right - 8., cy, ui.th.good.alpha(t), 0., t + 0.3 * (t * std::f32::consts::PI).sin());
            let vw = ui.measure(value, BODY);
            right -= 26. + vw;
            let shown = ui.fade;
            ui.fade *= t;
            ui.say(value, BODY, right, cy, vw + 1., ui.th.ink2);
            ui.fade = shown;
        } else if i == told {
            ui.busy_ring(right - 8., cy, 7., 2., None);
            right -= 26.;
        }
        ui.say(name, BODY, r.x + 50., cy, right - r.x - 58., ink);
        ui.node(id_of(1, ("step", i)), rect(r.x, cy - row / 2., r.w, row), Role::Text, &if on { format!("{name}: {value}") } else { name.to_string() }, true, 0);
    }
}

/// What the check found, in large.
fn summary(ui: &mut Ui, c: &mut Col, bytes: u64, starts: usize, again: &mut bool) {
    const RING: f32 = 26.;
    let clear = bytes == 0 && starts == 0;
    let title = if clear {
        tr("Your PC is fine", "Tu PC está bien").to_string()
    } else if bytes == 0 {
        tr("Nothing to clean", "Nada que limpiar").to_string()
    } else {
        fill(tr("You can free {0}", "Puedes liberar {0}"), &[&size(bytes)])
    };
    let desc = if clear { tr("Nothing to clean or switch off.", "No hay nada que limpiar ni desactivar.") } else { tr("Choose what you want. Nothing changes until you confirm.", "Elige lo que quieras. Nada cambia hasta que lo confirmes.") };
    let style = Style { size: 18., ..TITLE };
    let (text_x, w) = (c.x + 90., c.w - 90. - 16.);
    let (h1, h2) = (ui.paragraph_height(&title, style, w), ui.paragraph_height(desc, CAPTION, w));
    let r = cards::panel(ui, c, (h1 + h2 + 30. + 32.).max(108.));
    let color = if clear { ui.th.good } else { ui.th.accent };
    if !ui.th.contrast {
        ui.gradient(r, 4., color.alpha(0.2), color.alpha(0.), false);
    }
    ui.done_ring(id_of(1, "found"), r.x + 46., r.cy(), RING, 3., if clear { '\u{E73E}' } else { '\u{EA99}' }, color);
    let y = r.y + (r.h - h1 - h2 - 28.) / 2.;
    ui.paragraph(&title, style, text_x, y, w, ui.th.ink);
    ui.node(id_of(1, "found?"), rect(text_x, y, w, h1), Role::Text, &title, true, 0);
    ui.paragraph(desc, CAPTION, text_x, y + h1, w, ui.th.ink2);
    ui.node(id_of(1, "advice"), rect(text_x, y + h1, w, h2), Role::Text, desc, true, 0);
    *again = ui.link(id_of(1, "check"), text_x, y + h1 + h2 + 17., tr("Check again", "Revisar otra vez"));
    c.y += 2.;
}

fn apply(places: &Places, roots: Option<&Roots>, files: &[Group], starts: &[Entry], progress: &Progress) -> Done {
    let (mut off, mut error) = (0, None);
    for e in starts {
        match roots.ok_or(io::Error::from(io::ErrorKind::NotFound)).and_then(|r| startup::set(r, e.source, &e.id, false)) {
            Ok(()) => off += 1,
            Err(why) => error = Some(format!("{}: {why}", e.name)),
        }
    }
    (clean::clean(places, files, progress), off, error)
}

impl App {
    fn check(&mut self, ui: &Ui) {
        let progress = Arc::new(Progress::default());
        self.health.progress = progress.clone();
        let (places, roots, days, side) = (self.world.places.clone(), self.world.roots.clone(), self.settings.temp_days, (24. * ui.scale) as u32);
        let counted = self.settings.on(Flag::Usage).then(|| self.world.dir.clone());
        self.health.phase = Phase::Looking(Job::start(ui, move || {
            let mut starts = roots.map(|r| startups::read(&r, side)).unwrap_or_default();
            starts.retain(|(e, _)| e.on && !e.source.needs_admin() && e.source != startup::Source::Package);
            let mut used = counted.map(|dir| usage(&dir, 7)).unwrap_or_default();
            used.truncate(5);
            (clean::analyze_only(&places, days, &KINDS, &progress), starts, used, protection::guarded())
        }));
        self.note_check();
    }

    pub(super) fn health(&mut self, ui: &mut Ui, c: &mut Col) {
        self.health.poll(ui);
        if self.live && matches!(self.health.phase, Phase::Idle) {
            self.check(ui);
        }
        let telling = self.health.telling(ui);
        let button = ROW.max(BODY.line() + 14.);
        let (mut again, mut leave, mut guard) = (false, false, false);
        match &mut self.health.phase {
            Phase::Idle => again = ui.button(id_of(1, "check"), rect(c.x, c.y, c.w, button), tr("Check", "Revisar"), None, Kind::Accent, true),
            phase @ (Phase::Looking(_) | Phase::Ready(_)) if let Some(told) = telling => {
                let found = if let Phase::Ready(f) = phase { Some(&*f) } else { None };
                cards::busy(ui, c, '\u{E95E}', tr("Checking your PC…", "Revisando tu PC…"), tr("It only looks. Nothing changes.", "Solo mira. No cambia nada."));
                steps(ui, c, found, if found.is_some() { told } else { 0 });
                c.y += 12.;
                let label = tr("Cancel", "Cancelar");
                let bw = (ui.button_width(label, None) + 40.).min(c.w);
                leave = ui.button(id_of(1, "leave"), rect(c.x + (c.w - bw) / 2., c.y, bw, button), label, None, Kind::Standard, true);
                c.y += button;
                // It pops in once this is over.
                ui.replay(id_of(1, "found"), 420.);
                ui.play();
            }
            Phase::Looking(_) => {}
            Phase::Working(_) => {
                cards::busy(ui, c, '\u{EA99}', tr("Working…", "Trabajando…"), tr("Files in use are left alone.", "Los archivos en uso no se tocan."));
                ui.replay(id_of(1, "ended"), 420.);
            }
            Phase::Done((files, off, error)) => {
                const R: f32 = 42.;
                let mut text = String::new();
                if *off > 0 {
                    text += &format!("{} {}.", tr("Will no longer start with Windows:", "Ya no arrancan con Windows:"), count(*off, ("app", "app"), ("apps", "apps")));
                }
                let stay = files.in_use + files.changed + files.failed;
                if stay > 0 {
                    text += &format!(" {} {}", count(stay, ("file", "archivo"), ("files", "archivos")), tr("stay, as they are in use or changed.", "se quedan, por estar en uso o haber cambiado."));
                }
                c.y += 18.;
                ui.done_ring(id_of(1, "ended"), c.x + c.w / 2., c.y + R, R, 4., '\u{E73E}', ui.th.good);
                c.y += 2. * R + 18.;
                cards::middle(ui, c, &format!("{} {}", tr("Freed:", "Liberado:"), size(files.freed)), Style { size: 20., ..TITLE }, ui.th.ink);
                if !text.is_empty() {
                    c.y += 6.;
                    cards::middle(ui, c, text.trim(), BODY, ui.th.ink2);
                }
                c.y += 18.;
                if let Some(e) = error {
                    cards::info(ui, c, Tone::Bad, &format!("{} {e}", tr("Could not be switched off:", "No se pudo desactivar:")));
                }
                leave = ui.button(id_of(1, "home"), rect(c.x, c.y, c.w, button), tr("Done", "Listo"), None, Kind::Accent, true);
                c.y += button + 8.;
                again = ui.button(id_of(1, "check"), rect(c.x, c.y, c.w, button), tr("Check again", "Revisar otra vez"), None, Kind::Standard, true);
                c.y += button + 8.;
            }
            Phase::Ready(found) => {
                let bytes: u64 = found.files.iter().map(|(g, _)| g.bytes).sum();
                summary(ui, c, bytes, found.starts.len(), &mut again);
                if !found.files.is_empty() {
                    cards::group(ui, c, &format!("{}: {}", tr("Files that can go", "Archivos que sobran"), size(bytes)));
                }
                for (g, on) in &mut found.files {
                    let glyph = glyph(g.kind);
                    *on ^= tick(ui, c, *on, title(g.kind), &size(g.bytes), |ui, x, y| ui.icon(glyph, 20., x, y, ui.th.ink));
                }
                if found.guarded.is_some() {
                    cards::group(ui, c, tr("Protection", "Protección"));
                    let desc = if found.guarded == Some(true) { tr("Windows says protection is on.", "Windows indica que la protección está activa.") } else { tr("Windows says something needs your attention.", "Windows indica que algo necesita tu atención.") };
                    guard = cards::link_card(ui, c, Card { glyph: Some('\u{EA18}'), title: tr("Virus & threat protection", "Protección antivirus"), desc, control: 0. }, '\u{E76C}');
                }
                if !found.starts.is_empty() {
                    cards::group(ui, c, tr("Apps that start with Windows", "Apps que arrancan con Windows"));
                    cards::note(ui, c, tr("Switch off the ones you do not need from the start.", "Apaga las que no necesites desde el principio."));
                    c.y -= 4.;
                }
                for (e, look, stop) in &mut found.starts {
                    let name = look.name.as_deref().unwrap_or(&e.name);
                    *stop ^= ui.scope(("start", e.source, &e.id), |ui| starter(ui, c, name, look.icon.as_ref(), !*stop));
                }
            }
        }
        if leave {
            self.health.stop();
            self.health.phase = Phase::Idle;
            self.go(ui, Page::Home);
        }
        if guard {
            self.go(ui, Page::Protection);
        }
        if telling.is_none() && !self.health.used.is_empty() && matches!(self.health.phase, Phase::Ready(_) | Phase::Done(_)) {
            cards::group(ui, c, tr("Most used this week", "Lo más usado esta semana"));
            for (i, app) in self.health.used.iter().enumerate() {
                let time = duration(app.seconds);
                let r = cards::panel(ui, c, (BODY.line() + 16.).max(40.));
                let w = ui.measure(&time, BODY);
                let l = ui.text.layout(&app.name, BODY, r.w - w - 48.);
                ui.put(&l, r.x + 16., r.cy() - l.h / 2., ui.th.ink);
                ui.say(&time, BODY, r.right() - 16. - w, r.cy(), w + 1., ui.th.ink2);
                ui.node(id_of(1, ("used", i)), r, Role::Text, &format!("{}: {time}", app.name), true, 0);
            }
        }
        if again {
            self.check(ui);
        }
    }

    /// The button that goes ahead stays in sight under the list, and asks first. Returns the height it takes.
    pub(super) fn health_foot(&mut self, ui: &mut Ui, area: Rect) -> f32 {
        if self.health.telling(ui).is_some() {
            return 0.;
        }
        let Phase::Ready(found) = &self.health.phase else { return 0. };
        if found.files.is_empty() && found.starts.is_empty() {
            return 0.;
        }
        let ask = id_of(1, "health?");
        let h = ROW.max(BODY.line() + 14.);
        let chosen = found.files.iter().any(|f| f.1) || found.starts.iter().any(|s| s.2);
        if ui.button(id_of(1, "apply"), rect(area.x, area.bottom() - h - 14., area.w, h), tr("Carry on…", "Continuar…"), None, Kind::Accent, chosen) {
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        let mut apply_now = false;
        if ui.is_open(ask) {
            let bytes: u64 = found.files.iter().filter(|f| f.1).map(|(g, _)| g.bytes).sum();
            let starts = found.starts.iter().filter(|s| s.2).count();
            let mut text = String::new();
            if bytes > 0 {
                text += &fill(tr("{0} will be deleted for good; they do not go to the Recycle Bin. ", "Se borran para siempre {0}; no van a la Papelera. "), &[&size(bytes)]);
            }
            if starts > 0 {
                text += &format!("{} {}. {}", tr("Will no longer start with Windows:", "Ya no arrancarán con Windows:"), count(starts, ("app", "app"), ("apps", "apps")), tr("You can switch them back on in Startup apps.", "Puedes volver a activarlas en Programas de inicio."));
            }
            let w = ui.size.0 - 32.;
            let th = ui.paragraph_height(&text, BODY, w - 48.);
            let hit = ui.dialog(ask, tr("Carry on?", "¿Continuar?"), w, th, &[(tr("Carry on", "Continuar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)], |ui, r| {
                ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
                ui.node(id_of(ask, "words"), r, Role::Text, &text, true, 0);
            });
            if hit.is_some() {
                ui.close_popup();
            }
            apply_now = hit == Some(0);
        }
        if apply_now && let Phase::Ready(found) = std::mem::take(&mut self.health.phase) {
            let files: Vec<_> = found.files.into_iter().filter(|f| f.1).map(|f| f.0).collect();
            let starts: Vec<_> = found.starts.into_iter().filter(|s| s.2).map(|s| s.0).collect();
            let (places, roots, progress) = (self.world.places.clone(), self.world.roots.clone(), Arc::new(Progress::default()));
            self.health.progress = progress.clone();
            self.health.phase = Phase::Working(Job::start(ui, move || apply(&places, roots.as_ref(), &files, &starts, &progress)));
            ui.scroll_to(id_of(1, "page"), 0.);
            // Home counts them again.
            (self.home.temporary, self.home.starts) = (None, None);
        }
        h + 24.
    }

    /// Today, for the button in Home. The tray does not need to know.
    fn note_check(&mut self) {
        let mut now = Settings::load(&self.world.dir);
        now.checked = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.settings.checked = now.checked;
        sys::log_err("save the date of the check", now.save(&self.world.dir));
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};
    use std::{fs, os::windows::fs::FileTimesExt, time::{Duration, SystemTime}};

    #[test]
    fn a_check_deletes_only_after_confirming() {
        let dir = sys::test_dir("window-health");
        let file = dir.join("local/Temp/old.tmp");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "sample").unwrap();
        let old = SystemTime::now() - Duration::from_secs(5 * 86_400);
        fs::File::options().write(true).open(&file).unwrap().set_times(fs::FileTimes::new().set_created(old).set_modified(old)).unwrap();
        let mut view = App::new(world(&dir), None);
        (view.live, view.page) = (false, Page::Health);
        let mut ui = start(&mut view, (456., 1200.));
        click(&mut ui, &mut view, "Check");
        wait(&mut ui, &mut view, |v| matches!(v.health.phase, Phase::Ready(_)));
        click(&mut ui, &mut view, "Carry on…");
        assert_eq!(ui.focus, find(&ui, "Cancel").id);
        click(&mut ui, &mut view, "Cancel");
        assert!(file.exists() && matches!(view.health.phase, Phase::Ready(_)));
        click(&mut ui, &mut view, "Carry on…");
        click(&mut ui, &mut view, "Carry on");
        wait(&mut ui, &mut view, |v| matches!(v.health.phase, Phase::Done(_)));
        assert!(!file.exists() && Settings::load(&dir.join("settings")).checked > 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
