//! Home: how the PC is, Boost, and the ways to the rest. Read only while it can be seen.
use super::*;
use crate::{boost, overview::{Reading, Sampler}, startup};

#[derive(Default)]
pub struct State {
    sampler: Sampler,
    pub now: Reading,
    /// Bytes of old temporary files.
    pub temporary: Option<u64>,
    looking: Option<Job<u64>>,
    boosting: Option<Job<boost::Done>>,
    pub done: Option<boost::Done>,
    pub starts: Option<usize>,
    /// A newer version of this program.
    pub newer: Option<String>,
    next: f64,
    /// When the rocket set off, and when it began to leave.
    flight: Option<(f64, Option<f64>)>,
}

const NUMBER: Style = Style { size: 18., ..TITLE };

impl State {
    fn poll(&mut self) {
        if let Some(bytes) = self.looking.as_ref().and_then(Job::take) {
            (self.temporary, self.looking) = (Some(bytes), None);
        }
        if let Some(done) = self.boosting.as_ref().and_then(Job::take) {
            // The rest are in use or too recent; counted again.
            (self.done, self.boosting, self.temporary, self.next) = (Some(done), None, None, 0.);
        }
    }
    /// Seconds in the air, and how far out it is. It is seen for a moment even if the work takes less.
    fn flying(&mut self, ui: &mut Ui) -> Option<(f32, f32)> {
        const LEAST: f64 = 1300.;
        const OUT: f64 = 420.;
        let (start, leaving) = self.flight.as_mut()?;
        if leaving.is_none() && self.boosting.is_none() && ui.now - *start >= LEAST {
            *leaving = Some(ui.now);
        }
        let out = leaving.map_or(0., |l| ((ui.now - l) / OUT) as f32);
        let seconds = ((ui.now - *start) / 1000.) as f32;
        if out >= 1. || !ui.motion {
            self.flight = None;
            ui.replay(id_of(1, "freed"), 420.);
            return None;
        }
        ui.play();
        Some((seconds, out))
    }
    pub fn working(&self) -> bool {
        self.boosting.is_some()
    }
}

/// An upright bar with what it measures at its right. `value` says what a share of it is worth.
fn gauge(ui: &mut Ui, r: Rect, share: f32, color: Argb, value: impl Fn(f32) -> String, what: &str) {
    let bar = rect(r.x, r.y, 6., r.h);
    let now = ui.anim(ui.id(("gauge", what)), share, 700.);
    ui.fill(bar, 3., ui.th.strong_line.alpha(0.3));
    let h = (r.h * now.clamp(0., 1.)).max(6.);
    ui.fill(rect(bar.x, bar.bottom() - h, 6., h), 3., color);
    let top = r.cy() - (NUMBER.line() + CAPTION.line()) / 2.;
    ui.say(&value(now), NUMBER, r.x + 16., top + NUMBER.line() / 2., r.w - 16., ui.th.ink);
    ui.say(what, CAPTION, r.x + 16., top + NUMBER.line() + CAPTION.line() / 2., r.w - 16., ui.th.ink2);
    ui.node(ui.id(("gauge", what)), r, Role::Text, &format!("{what}: {}", value(share)), true, 0);
}

/// The rocket on its way, with the air that goes past. `out` is how far it is on its way out.
fn flight(ui: &mut Ui, r: Rect, seconds: f32, out: f32) {
    ui.clipped(r, |ui| {
        let faster = 1. + 1.5 * out;
        for i in 0..16u32 {
            let speed = (260 + i * 97 % 260) as f32 * faster;
            let long = (14 + i * 11 % 30) as f32;
            let x = r.right() - (speed * seconds + (i * 131 % 500) as f32) % (r.w + long);
            let y = r.y + (i * 37 % 100) as f32 / 100. * r.h;
            let c = if i % 4 == 0 { ui.th.brand } else { ui.th.ink };
            ui.fill(rect(x, y, long, 1.5), 0.75, c.alpha(0.12 + (i % 5) as f32 * 0.07));
        }
        let into = 1. - (1. - (seconds / 0.45).min(1.)).powi(3);
        let x = r.x - 60. + (r.w / 2. + 60.) * into + (r.w / 2. + 90.) * out * out;
        let y = r.cy() + 2.5 * (seconds * 7.).sin() * (1. - out);
        let flame = 0.75 + 0.25 * (seconds * 41.).sin() * (seconds * 23.).cos() + 0.6 * out;
        ui.rocket(x, y, r.h * 0.95, 0.03 * (seconds * 5.).sin(), flame);
    });
}

fn last_check(at: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match (at, now.saturating_sub(at) / 86_400) {
        (0, _) => tr("Never", "Nunca").into(),
        (_, 0) => tr("Less than a day ago", "Hace menos de un día").into(),
        (_, days) => {
            let days = count(days as usize, ("day", "día"), ("days", "días"));
            fill(tr("{0} ago", "Hace {0}"), &[&days])
        }
    }
}

/// A square of the grid, which is a button.
fn tile(ui: &mut Ui, r: Rect, glyph: char, title: &str, line: &str, value: &str) -> bool {
    let id = ui.id(("tile", title));
    ui.label = (title.into(), format!("{line} {value}"));
    let st = ui.node(id, r, Role::Button, "", true, 0);
    ui.label = Default::default();
    ui.card(r);
    ui.touch(id, r, 4., st);
    let (x, w) = (r.x + 16., r.w - 32.);
    ui.say(title, STRONG, x, r.y + 14. + STRONG.line() / 2., w - 26., ui.th.ink);
    let t = ui.anim(id_of(id, "lit"), st.hover as u8 as f32, 140.);
    ui.icon(glyph, 20., r.right() - 26., r.y + 15. + STRONG.line() / 2., ui.lit(t));
    let y = r.bottom() - 12. - 2. * CAPTION.line();
    ui.say(line, CAPTION, x, y + CAPTION.line() / 2., w, ui.th.ink2);
    ui.say(value, CAPTION, x, y + CAPTION.line() * 1.5, w, if ui.th.contrast { ui.th.ink } else { ui.th.accent });
    ui.ring(st, r, 4.);
    ui.clicked(id)
}

/// The way to the health check.
fn hero(ui: &mut Ui, c: &mut Col) -> bool {
    const RING: f32 = 23.;
    let id = id_of(1, "hero");
    let (title, desc) = (tr("How is your PC?", "¿Cómo está tu PC?"), tr("Health check looks for what can be cleaned or switched off.", "La revisión busca qué se puede limpiar o desactivar."));
    let style = Style { size: 15., ..STRONG };
    let (text_x, w) = (c.x + 82., c.w - 82. - 42.);
    let (h1, h2) = (ui.paragraph_height(title, style, w), ui.paragraph_height(desc, CAPTION, w));
    let r = cards::panel(ui, c, (h1 + h2 + 34.).max(88.));
    if !ui.th.contrast {
        ui.gradient(r, 4., ui.th.brand.alpha(0.), ui.th.brand.alpha(0.26), false);
    }
    ui.label = (title.into(), desc.into());
    let st = ui.node(id, r, Role::Button, title, true, 0);
    ui.label = Default::default();
    ui.touch(id, r, 4., st);
    let (cx, cy) = (r.x + 42., r.cy());
    ui.fill(rect(cx - RING, cy - RING, 2. * RING, 2. * RING), RING, ui.th.accent.alpha(0.14));
    ui.arc(cx, cy, RING, 0., 1., 2.5, ui.th.accent);
    // One beat when the page opens and another when the pointer comes.
    let t = ui.anim(id_of(1, "beat"), 1., 1100.);
    let again = ui.anim(id_of(id, "beat"), st.hover as u8 as f32, 900.);
    let t = if st.hover && again < 1. { again } else { t };
    ui.heartbeat(rect(cx - 15., cy - 12., 30., 24.), t, ui.th.ink);
    let y = r.cy() - (h1 + h2) / 2.;
    ui.paragraph(title, style, text_x, y, w, ui.th.ink);
    ui.paragraph(desc, CAPTION, text_x, y + h1, w, ui.th.ink2);
    let t = ui.anim(id_of(id, "lean"), st.hover as u8 as f32, 200.);
    ui.icon('\u{E76C}', 12., r.right() - 24. + 3. * t, r.cy(), ui.lit(t));
    ui.ring(st, r, 4.);
    ui.clicked(id)
}

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, c: &mut Col) {
        let days = self.settings.temp_days;
        self.home.poll();
        if self.live {
            let s = &mut self.home;
            if !ui.visible {
                // Only to know whether it can be seen again.
                ui.wake_at(ui.now + 1000.);
            } else {
                if ui.now >= s.next {
                    s.now = s.sampler.read();
                    #[cfg(not(test))]
                    {
                        s.newer = crate::tray::offered(self.world.sandbox.is_some());
                    }
                    s.next = ui.now + 2000.;
                }
                ui.wake_at(s.next);
                if s.temporary.is_none() && s.looking.is_none() && s.boosting.is_none() {
                    let places = self.world.places.clone();
                    s.looking = Some(Job::start(ui, move || boost::temporary(&places, days)));
                }
                if s.starts.is_none() {
                    // Without the names and icons of the page of startup apps, this is a moment.
                    s.starts = self.world.roots.as_ref().map(|r| startup::list(r).iter().filter(|e| e.on).count());
                }
            }
        }
        let mut go = None;

        if let Some(version) = &self.home.newer {
            let what = Card { glyph: Some('\u{E895}'), title: &format!("RustyManager {version}"), desc: tr("There is a new version. Click to see it.", "Hay una versión nueva. Haz clic para verla."), control: 0. };
            if cards::link_card(ui, c, what, '\u{E76C}') {
                go = Some(Page::Settings);
            }
            c.y += 5.;
        }
        if hero(ui, c) {
            go = Some(Page::Health);
        }
        c.y += 5.;

        self.boost_card(ui, c, &mut go);

        // The grid.
        let open_now = self.apps.count(ui, self.live);
        let s = &self.home;
        let disk = s.now.disks.first();
        let of = tr("of", "de");
        let tiles = [
            (Page::Health, '\u{E95E}', tr("Health check", "Revisión"), tr("Last time", "Última vez").to_string(), last_check(self.settings.checked)),
            (Page::Processes, '\u{E9F5}', tr("Processes", "Procesos"), tr("Running now", "En marcha").to_string(), open_now.map_or("–".into(), apps::how_many)),
            (Page::Cleanup, '\u{EA99}', tr("Deep cleanup", "Limpieza"), disk.map_or(tr("Disk", "Disco").into(), |d| format!("{} {}", tr("Disk", "Disco"), d.letter)), disk.map_or("–".into(), |d| format!("{} {of} {}", size(d.total - d.free.min(d.total)), size(d.total)))),
            (Page::Startup, '\u{E7E8}', tr("Startup", "Arranque"), tr("With Windows", "Con Windows").to_string(), s.starts.map_or("–".into(), |n| count(n, ("app", "app"), ("apps", "apps")))),
        ];
        let (w, h) = ((c.w - 8.) / 2., (STRONG.line() + 2. * CAPTION.line() + 40.).max(94.));
        for (i, (page, glyph, title, line, value)) in tiles.iter().enumerate() {
            let r = rect(c.x + (i % 2) as f32 * (w + 8.), c.y + (i / 2) as f32 * (h + 8.), w, h);
            if tile(ui, r, *glyph, title, line, value) {
                go = Some(*page);
            }
        }
        c.y += 2. * (h + 8.);
        let what = Card { glyph: Some('\u{E7C5}'), title: tr("Capture", "Capturar"), desc: tr("A part of the screen, or its text", "Una parte de la pantalla, o su texto"), control: 0. };
        if cards::link_card(ui, c, what, '\u{E76C}') {
            go = Some(Page::Tools);
        }
        if let Some(page) = go {
            self.go(ui, page);
        }
    }

    fn boost_card(&mut self, ui: &mut Ui, c: &mut Col, go: &mut Option<Page>) {
        let flying = self.home.flying(ui);
        let s = &self.home;
        let busy = s.working() || flying.is_some();
        let freed = !busy && s.done.is_some_and(|d| d.files + d.memory > 0);
        let memory = s.now.memory_used as f32 / s.now.memory_total.max(1) as f32;
        let text = match (busy, s.done) {
            (true, _) => tr("Working…", "Trabajando…").to_string(),
            (_, Some(d)) if d.files == 0 && d.memory == 0 => tr("There was nothing to free.", "No había nada que liberar.").into(),
            (_, Some(d)) => format!("{} {}. {} {}.", tr("Temporary files:", "Temporales:"), size(d.files), tr("Memory given back:", "Memoria recuperada:"), size(d.memory)),
            _ => tr("Deletes old temporary files and takes back memory", "Borra temporales antiguos y recupera memoria").into(),
        };
        let button = ROW.max(BODY.line() + 14.);
        let mark = if freed { 24. } else { 0. };
        let (gauges, th) = ((NUMBER.line() + CAPTION.line()).max(40.), ui.paragraph_height(&text, CAPTION, c.w - 32. - mark));
        let r = cards::panel(ui, c, STRONG.line() + th + gauges + button + 58.);
        let (x, w) = (r.x + 16., r.w - 32.);
        let mut y = r.y + 14.;
        let cy = y + STRONG.line() / 2.;
        // It is the one that flies.
        if flying.is_none() {
            ui.rocket(x + 10., cy - 1., 20., -0.8, 0.);
        }
        let title = tr("Boost", "Impulso");
        ui.heading(title, STRONG, x + 28., cy, w / 2.);
        let label = tr("Smart boost", "Automático");
        let lw = ui.measure(label, BODY);
        if ui.measure(title, STRONG) + lw + 50. < w && ui.link(id_of(1, "smart"), x + w - lw, cy, label) {
            *go = Some(Page::Settings);
        }
        y += STRONG.line() + 4.;
        if freed {
            let t = ui.anim(id_of(1, "freed"), 1., 420.);
            ui.glyph('\u{EC61}', 16., x + 8., y + CAPTION.line() / 2., ui.th.good.alpha(t), 0., t + 0.4 * (t * std::f32::consts::PI).sin());
        }
        ui.paragraph(&text, CAPTION, x + mark, y, w - mark, if freed { ui.th.ink } else { ui.th.ink2 });
        ui.node(id_of(1, "boosted"), rect(x, y, w, th), Role::Text, &text, true, 0);
        y += th + 12.;
        let half = w / 2.;
        // The bar is full at 4 GB, where cleaning is more than worth it.
        const FULL: f32 = (4u64 << 30) as f32;
        let (known, temporary) = (s.now.memory_total > 0, s.temporary);
        match flying {
            Some((seconds, out)) => {
                flight(ui, rect(r.x + 1., y - 4., r.w - 2., gauges + 8.), seconds, out);
                // They fill up again when it is over.
                ui.replay_to(ui.id(("gauge", tr("Memory in use", "Memoria en uso"))), 0.);
                ui.replay_to(ui.id(("gauge", tr("Temporary files", "Temporales"))), 0.);
            }
            None => {
                gauge(ui, rect(x, y, half - 8., gauges), memory, ui.th.accent, |v| if known { format!("{:.0} %", v * 100.) } else { "–".into() }, tr("Memory in use", "Memoria en uso"));
                let share = temporary.unwrap_or(0) as f32 / FULL;
                gauge(ui, rect(x + half, y, half, gauges), share, ui.th.brand, |v| temporary.map_or("–".into(), |all| size(if v == share { all } else { (v * FULL) as u64 })), tr("Temporary files", "Temporales"));
            }
        }
        y += gauges + 14.;
        let ask = id_of(1, "boost?");
        let mut start = false;
        let at = rect(x, y, w, button);
        if ui.button(id_of(1, "boost"), at, if busy { tr("Working…", "Trabajando…") } else { title }, None, Kind::Accent, !busy) {
            if self.settings.on(Flag::BoostExplained) {
                start = true;
            } else {
                ui.open(ask, false);
                ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
            }
        }
        if let Some((seconds, _)) = flying {
            // A light that goes over the button.
            ui.clipped(at, |ui| {
                let long = at.w * 0.4;
                let x = at.x - long + (seconds * 0.9).fract() * (at.w + 2. * long);
                let (edge, light) = (ui.th.accent.alpha(0.), ui.th.accent.alpha(0.75));
                ui.gradient(rect(x, at.y, long / 2., at.h), 0., edge, light, false);
                ui.gradient(rect(x + long / 2., at.y, long / 2., at.h), 0., light, edge, false);
            });
        }
        c.y += 5.;
        if ui.is_open(ask) {
            let days = count(self.settings.temp_days as usize, ("day", "día"), ("days", "días"));
            let text = fill(tr("It deletes for good the temporary files untouched for {0}, except those in use. It also asks Windows for the memory your programs are not using now: they will take it again when they need it, so it does not last long. Nothing is closed. This is only asked once.", "Borra para siempre los archivos temporales sin tocar en {0}, salvo los que estén en uso. También pide a Windows la memoria que tus programas no usan ahora: la volverán a tomar cuando la necesiten, así que el efecto dura poco. No cierra nada. Solo se pregunta esta vez."), &[&days]);
            let w = ui.size.0 - 32.;
            let th = ui.paragraph_height(&text, BODY, w - 48.);
            let hit = ui.dialog(ask, tr("What Boost does", "Qué hace el impulso"), w, th, &[(title, Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)], |ui, r| {
                ui.scroll_area(id_of(ask, "text"), r, |ui, y| {
                    ui.paragraph(&text, BODY, r.x, y, r.w, ui.th.ink);
                    ui.node(id_of(ask, "words"), rect(r.x, y, r.w, th), Role::Text, &text, true, 0);
                    y + th
                });
            });
            if hit.is_some() {
                ui.close_popup();
            }
            if hit == Some(0) {
                self.change(|s| s.turn(Flag::BoostExplained, true));
                start = true;
            }
        }
        if start {
            let (places, days, only) = (self.world.places.clone(), self.settings.temp_days, self.world.sandbox.clone());
            self.home.done = None;
            self.home.flight = ui.motion.then_some((ui.now, None));
            self.home.boosting = Some(Job::start(ui, move || boost::run(&places, days, only.as_deref())));
        }
    }
}
