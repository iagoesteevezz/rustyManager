//! Settings: groups that open and close.
use super::*;
use crate::{lang::Lang, settings::AGES, startup, update::{self, Release}};

#[derive(Default)]
pub struct State {
    /// The groups the user closed.
    closed: [bool; 5],
    /// Whether Windows starts us, asked once.
    starts: Option<bool>,
    update: Update,
}

#[cfg(test)]
impl State {
    pub(super) fn sample() -> Self {
        Self { update: Update::New(Release::sample()), ..Default::default() }
    }
}

#[derive(Default)]
enum Update {
    #[default]
    Unasked,
    Asking(Job<Result<Option<Release>, String>>),
    None,
    New(Release),
    Getting(Job<Result<(), String>>),
    Failed(String),
}

impl App {
    fn flag(&mut self, ui: &mut Ui, c: &mut Col, f: Flag, title: &str, desc: &str) {
        let on = self.settings.on(f);
        if cards::switch(ui, c, Card { glyph: None, title, desc, control: 0. }, on, true) {
            self.change(|s| s.turn(f, !on));
        }
    }

    fn group(&mut self, ui: &mut Ui, c: &mut Col, i: usize, glyph: char, title: &str) -> bool {
        if i > 0 {
            c.y += 8.;
        }
        let open = cards::expander(ui, c, Card { glyph: Some(glyph), title, ..Default::default() }, !self.options.closed[i]);
        self.options.closed[i] = !open;
        open
    }

    /// This version, and the way to the next one.
    fn update(&mut self, ui: &mut Ui, c: &mut Col) {
        let state = &mut self.options.update;
        if let Update::Asking(job) = state
            && let Some(answer) = job.take()
        {
            *state = answer.map_or_else(Update::Failed, |new| new.map_or(Update::None, Update::New));
        }
        if let Update::Getting(job) = state
            && let Some(done) = job.take()
        {
            match done {
                // The new one waits for this window to close.
                Ok(()) => {
                    self.world.launch(&["--panel", "settings", "--after", &std::process::id().to_string()]);
                    ui.close = true;
                    return;
                }
                Err(e) => *state = Update::Failed(e),
            }
        }
        let (desc, label, kind) = match &*state {
            Update::Unasked => (tr("Ask GitHub if there is a new version.", "Pregunta a GitHub si hay una versión nueva.").to_string(), tr("Check", "Buscar"), Kind::Standard),
            Update::Asking(_) => (tr("Asking GitHub…", "Preguntando a GitHub…").into(), tr("Check", "Buscar"), Kind::Standard),
            Update::None => (tr("This is the latest version.", "Es la última versión.").into(), tr("Check", "Buscar"), Kind::Standard),
            Update::New(new) => (fill(tr("{0} is out. RustyManager downloads it and opens again.", "Ya está la {0}. RustyManager se descarga y se vuelve a abrir."), &[&new.version]), tr("Update", "Actualizar"), Kind::Accent),
            Update::Getting(_) => (tr("Downloading the new version…", "Descargando la versión nueva…").into(), tr("Update", "Actualizar"), Kind::Accent),
            Update::Failed(e) => (format!("{} {e}", tr("It could not be done; nothing has changed.", "No se ha podido; no ha cambiado nada.")), tr("Try again", "Reintentar"), Kind::Standard),
        };
        let free = !matches!(state, Update::Asking(_) | Update::Getting(_));
        let what = Card { glyph: Some('\u{E895}'), title: concat!("RustyManager ", env!("CARGO_PKG_VERSION")), desc: &desc, ..Default::default() };
        let pressed = cards::action(ui, c, what, label, kind, free);
        // Whoever asked for new versions finds the answer already here.
        let first = self.live && self.settings.on(Flag::CheckUpdates) && matches!(state, Update::Unasked);
        if !pressed && !first {
            return;
        }
        *state = match std::mem::take(state) {
            Update::New(new) => {
                let sandbox = self.world.sandbox.is_some();
                Update::Getting(Job::start(ui, move || get(&new, sandbox)))
            }
            _ => Update::Asking(Job::start(ui, update::check)),
        };
    }

    pub(super) fn settings(&mut self, ui: &mut Ui, c: &mut Col) {
        self.update(ui, c);
        c.y += 8.;
        if self.group(ui, c, 0, '\u{E9D9}', tr("Performance", "Rendimiento")) {
            self.flag(ui, c, Flag::SmartBoost, tr("Smart boost", "Impulso automático"), tr("With 80 % of the memory in use, or 1 GB of temporary files, it deletes old temporary files and takes back memory without asking.", "Con el 80 % de la memoria en uso, o 1 GB de archivos temporales, borra los temporales antiguos y recupera memoria sin preguntar."));
            self.flag(ui, c, Flag::Usage, tr("Time in each app", "Tiempo en cada app"), tr("Counts it on this PC only, to show it in Health check.", "Lo cuenta solo en este PC, para enseñarlo en la Revisión."));
            let names = AGES.map(|n| count(n as usize, ("day", "día"), ("days", "días")));
            let what = Card { title: tr("Temporary files count as old after", "Un temporal es antiguo a partir de"), ..Default::default() };
            if let Some(i) = cards::choice(ui, c, what, &names.each_ref().map(|s| s.as_str()), AGES.iter().position(|a| *a == self.settings.temp_days).unwrap_or(0)) {
                self.change(|s| s.temp_days = AGES[i]);
                // What was found was for the other choice.
                self.cleanup.stop();
                self.cleanup = Default::default();
            }
        }
        if self.group(ui, c, 1, '\u{E713}', tr("General", "General")) {
            self.start_with_windows(ui, c);
            self.flag(ui, c, Flag::CheckUpdates, tr("Look for new versions", "Buscar versiones nuevas"), tr("Asks GitHub once a day and tells you. It installs nothing by itself.", "Pregunta a GitHub una vez al día y te avisa. No instala nada por su cuenta."));
            const THEMES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];
            let names = [tr("Windows' own", "El de Windows"), tr("Light", "Claro"), tr("Dark", "Oscuro")];
            if let Some(i) = cards::choice(ui, c, Card { title: tr("Theme", "Tema"), ..Default::default() }, &names, THEMES.iter().position(|t| *t == self.settings.theme).unwrap_or(0)) {
                self.change(|s| s.theme = THEMES[i]);
            }
            const MATERIALS: [Material; 4] = [Material::Mica, Material::MicaAlt, Material::Acrylic, Material::Solid];
            let names = ["Mica", "Mica Alt", tr("Acrylic", "Acrílico"), tr("Solid", "Liso")];
            if let Some(i) = cards::choice(ui, c, Card { title: tr("Window background", "Fondo de las ventanas"), ..Default::default() }, &names, MATERIALS.iter().position(|m| *m == self.settings.material).unwrap_or(0)) {
                self.change(|s| s.material = MATERIALS[i]);
            }
            let langs: Vec<Lang> = lang::LANGS.iter().map(|l| l.0).chain([Lang::System]).collect();
            let names: Vec<&str> = lang::LANGS.iter().map(|l| l.2).chain([tr("Windows' own", "El de Windows")]).collect();
            if let Some(i) = cards::choice(ui, c, Card { title: tr("Language", "Idioma"), ..Default::default() }, &names, langs.iter().position(|l| *l == self.settings.lang).unwrap_or(0)) {
                self.change(|s| s.lang = langs[i]);
            }
        }
        if self.group(ui, c, 2, '\u{EA8F}', tr("Notices", "Avisos")) {
            self.flag(ui, c, Flag::RemindDocuments, tr("Downloaded documents", "Documentos descargados"), tr("Offers to open a document when it finishes downloading.", "Ofrece abrir un documento cuando termina de descargarse."));
            self.flag(ui, c, Flag::RemindLeftovers, tr("Leftovers of uninstalled apps", "Restos de apps desinstaladas"), tr("Tells you if an app leaves things behind.", "Te avisa si una app deja cosas atrás."));
        }
        if self.group(ui, c, 3, '\u{E72E}', tr("Privacy", "Privacidad")) {
            cards::plain(ui, c, tr("RustyManager does not collect anything. Once a day it asks GitHub for a new version, unless you switch that off in General. For the rest it uses the Internet only when you ask: to check the network, measure the speed, open a page, and search or translate text, which goes to DuckDuckGo or Google. What you choose is kept in a folder of yours.", "RustyManager no recopila nada. Una vez al día pregunta a GitHub si hay una versión nueva, salvo que lo apagues en General. Para lo demás, solo usa Internet cuando se lo pides: para comprobar la red, medir la velocidad, abrir una página y buscar o traducir un texto, que va a DuckDuckGo o a Google. Lo que eliges se guarda en una carpeta tuya."));
            if cards::link_card(ui, c, Card { title: tr("Open its folder", "Abrir su carpeta"), ..Default::default() }, '\u{E8A7}') {
                // It is made the first time something is saved.
                let _ = std::fs::create_dir_all(&self.world.dir);
                super::open(&self.world.dir.to_string_lossy());
            }
        }
        if self.group(ui, c, 4, '\u{E946}', tr("About", "Acerca de")) {
            cards::plain(ui, c, tr("Not affiliated with Microsoft. Windows is a trademark of Microsoft.", "Sin relación con Microsoft. Windows es una marca de Microsoft."));
            // The same page for both: only the user can give the star.
            let star = cards::link_card(ui, c, Card { title: tr("Star on GitHub", "Estrella en GitHub"), desc: tr("It helps others find RustyManager.", "Ayuda a que otros encuentren RustyManager."), ..Default::default() }, '\u{E734}');
            if cards::link_card(ui, c, Card { title: tr("Source code", "Código fuente"), ..Default::default() }, '\u{E8A7}') || star {
                super::open(REPOSITORY);
            }
        }
    }

    fn start_with_windows(&mut self, ui: &mut Ui, c: &mut Col) {
        let (Some(roots), Ok(exe)) = (&self.world.roots, std::env::current_exe()) else { return };
        let on = *self.options.starts.get_or_insert_with(|| startup::starts_us(roots, &exe));
        let what = Card { title: tr("Start with Windows", "Arrancar con Windows"), desc: tr("Only its icon, next to the clock.", "Solo su icono, junto al reloj."), ..Default::default() };
        if cards::switch(ui, c, what, on, true) {
            self.error = startup::start_us(roots, &exe, !on).err().map(|e| e.to_string());
            self.options.starts = None;
        }
    }
}

/// The new version in the place of this one, with the icon by the clock closed so that it opens with it.
fn get(new: &Release, _sandbox: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Tests bring their own answers, and must not touch what runs.
    if cfg!(test) {
        return Err("test".into());
    }
    update::install(new, &exe)?;
    #[cfg(not(test))]
    crate::tray::stop(_sandbox);
    Ok(())
}
