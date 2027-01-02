//! What the windows show. Each page keeps its own state; what is slow runs in a `Job`.
mod apps;
mod cards;
mod cleanup;
mod files;
mod health;
mod home;
mod options;
mod popups;
mod processes;
mod protection;
mod restore;
mod startups;
mod storage;
mod tools;
mod uninstall;
#[cfg(test)]
mod tests;

pub use files::FilesWindow;

use crate::{
    clean::Places,
    lang::{self, count, fill, size, tr},
    settings::{Flag, Settings},
    startup::Roots,
    sys,
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, *},
};
use cards::{Card, Col};
use std::{collections::HashMap, path::PathBuf, sync::mpsc::{Receiver, channel}};

/// The PC the windows work on: the real one, or a folder that stands for it.
pub struct World {
    /// Where the settings are.
    pub dir: PathBuf,
    pub places: Places,
    pub roots: Option<Roots>,
    pub files: Option<crate::files::Places>,
    pub apps: Option<crate::uninstall::Places>,
    /// The folder, if it is not the real one. Then only programs inside it can be closed.
    pub sandbox: Option<PathBuf>,
    /// The arguments that make another process of ours work on the same one.
    pub flags: Vec<String>,
}

impl World {
    /// Starts this program again for another of its windows: "--panel PAGE", "--files PAGE", "--capture [text]", "--tray"
    /// or "--toolbar".
    pub fn launch(&self, args: &[&str]) -> Option<std::process::Child> {
        if cfg!(test) {
            return None;
        }
        let started = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(args).args(&self.flags).spawn());
        started.map_err(|e| sys::log_err::<(), _>("start another window", Err(e))).ok()
    }

    /// The process in the notification area reads the settings again.
    pub fn settings_changed(&self) {
        #[cfg(not(test))]
        if let Some(tray) = crate::tray::find(self.sandbox.is_some()) {
            use windows::Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::PostMessageW};
            let _ = unsafe { PostMessageW(Some(tray), crate::tray::WM_RELOAD, WPARAM(0), LPARAM(0)) };
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Protection,
    Storage,
    Apps,
    Tools,
    Restore,
    Settings,
    // Inside the ones above.
    Health,
    Cleanup,
    Processes,
    Startup,
    Uninstall,
    Popups,
    Network,
    Drivers,
    // Of the window of files.
    Disk,
    Downloads,
    Large,
    Duplicates,
}

impl Page {
    /// With the word for the command line.
    pub const ALL: [(&str, Self); 19] = [
        ("home", Self::Home), ("protection", Self::Protection), ("storage", Self::Storage), ("apps", Self::Apps), ("tools", Self::Tools), ("restore", Self::Restore), ("settings", Self::Settings),
        ("health", Self::Health), ("cleanup", Self::Cleanup), ("processes", Self::Processes), ("startup", Self::Startup), ("uninstall", Self::Uninstall), ("popups", Self::Popups), ("network", Self::Network), ("drivers", Self::Drivers),
        ("disk", Self::Disk), ("downloads", Self::Downloads), ("large", Self::Large), ("duplicates", Self::Duplicates),
    ];
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|p| p.0 == word).map(|p| p.1)
    }
    pub fn word(self) -> &'static str {
        Self::ALL[self as usize].0
    }
    /// For messages between windows; never 0.
    pub fn number(self) -> usize {
        self as usize + 1
    }
    fn of_number(n: usize) -> Option<Self> {
        Self::ALL.get(n.checked_sub(1)?).map(|p| p.1)
    }
    /// The tab it hangs from.
    fn tab(self) -> Self {
        match self {
            Self::Health => Self::Home,
            Self::Cleanup => Self::Storage,
            Self::Processes | Self::Startup | Self::Uninstall => Self::Apps,
            Self::Popups | Self::Network | Self::Drivers => Self::Protection,
            Self::Disk | Self::Downloads | Self::Large | Self::Duplicates => Self::Storage,
            tab => tab,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Home => tr("Home", "Inicio"),
            Self::Protection => tr("Protection", "Protección"),
            Self::Storage => tr("Storage", "Almacenamiento"),
            Self::Apps => tr("Apps", "Aplicaciones"),
            Self::Tools => tr("Tools", "Herramientas"),
            Self::Restore => tr("Restore", "Restaurar"),
            Self::Settings => tr("Settings", "Configuración"),
            Self::Health => tr("Health check", "Revisión del PC"),
            Self::Cleanup => tr("Deep cleanup", "Limpieza a fondo"),
            Self::Processes => tr("Processes", "Procesos"),
            Self::Startup => tr("Startup apps", "Programas de inicio"),
            Self::Uninstall => tr("Uninstall apps", "Desinstalar apps"),
            Self::Popups => tr("Pop-ups", "Ventanas emergentes"),
            Self::Network => tr("Network", "Red"),
            Self::Drivers => tr("Drivers", "Controladores"),
            Self::Disk => tr("What fills the disk", "Qué ocupa el disco"),
            Self::Downloads => tr("Downloaded files", "Archivos descargados"),
            Self::Large => tr("Large files", "Archivos grandes"),
            Self::Duplicates => tr("Duplicate files", "Archivos duplicados"),
        }
    }
}

/// Work on another thread. The window is woken when it ends.
struct Job<T>(Receiver<T>);

impl<T: Send + 'static> Job<T> {
    fn start(ui: &Ui, f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let waker = ui.waker;
        std::thread::spawn(move || {
            let _ = tx.send(f());
            waker.wake();
        });
        Self(rx)
    }
    fn take(&self) -> Option<T> {
        self.0.try_recv().ok()
    }
}

/// The window by the notification area.
pub struct App {
    world: World,
    settings: Settings,
    page: Page,
    /// Reads the PC as time passes. Not in tests, which bring their own data.
    live: bool,
    logo: Option<Image>,
    /// Why the settings could not be saved.
    error: Option<String>,
    home: home::State,
    health: health::State,
    cleanup: cleanup::State,
    processes: processes::State,
    startup: startups::State,
    storage: storage::State,
    apps: apps::State,
    uninstall: uninstall::State,
    protection: protection::State,
    popups: popups::State,
    restore: restore::State,
    tools: tools::State,
    options: options::State,
}

/// Width of the tabs.
const RAIL: f32 = 56.;
pub(crate) const REPOSITORY: &str = "https://github.com/iagoesteevezz/rustyManager";

impl App {
    pub fn new(world: World, logo: Option<Image>) -> Self {
        let settings = Settings::load(&world.dir);
        lang::set(settings.lang);
        Self {
            world,
            settings,
            page: Page::Home,
            live: true,
            logo,
            error: None,
            home: Default::default(),
            health: Default::default(),
            cleanup: Default::default(),
            processes: Default::default(),
            startup: Default::default(),
            storage: Default::default(),
            apps: Default::default(),
            uninstall: Default::default(),
            protection: Default::default(),
            popups: Default::default(),
            restore: Default::default(),
            tools: Default::default(),
            options: Default::default(),
        }
    }

    pub fn start_at(&mut self, page: Page) {
        self.page = page;
    }

    fn go(&mut self, ui: &mut Ui, page: Page) {
        if page == self.page {
            return;
        }
        self.page = page;
        self.processes.leave();
        self.storage.leave();
        self.startup = Default::default();
        self.popups = Default::default();
        ui.scroll_to(id_of(1, "page"), 0.);
        ui.replay(id_of(1, "enter"), 240.);
    }

    /// The window of files, in a process of its own.
    fn files_window(&self, page: Page) {
        self.world.launch(&["--files", page.word()]);
    }

    fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        // The menu of the icon may have changed something meanwhile.
        self.settings = Settings::load(&self.world.dir);
        f(&mut self.settings);
        lang::set(self.settings.lang);
        self.error = self.settings.save(&self.world.dir).err().map(|e| e.to_string());
        self.world.settings_changed();
    }

    /// The sections, Settings the last.
    fn tabs() -> [(char, &'static str, Page); 7] {
        [
            ('\u{E80F}', tr("Home", "Inicio"), Page::Home),
            ('\u{EA18}', tr("Protect", "Proteger"), Page::Protection),
            ('\u{EB05}', tr("Storage", "Disco"), Page::Storage),
            ('\u{E74C}', tr("Apps", "Apps"), Page::Apps),
            ('\u{EC7A}', tr("Tools", "Útiles"), Page::Tools),
            ('\u{E777}', tr("Restore", "Restaurar"), Page::Restore),
            ('\u{E713}', tr("Settings", "Ajustes"), Page::Settings),
        ]
    }

    /// Width of the tabs: more than usual only if a name needs it. With larger text, the names give way to tips.
    fn rail(ui: &mut Ui) -> f32 {
        let widest = Self::tabs().iter().map(|t| ui.measure(t.1, Style { size: 11., ..STRONG })).fold(0., f32::max);
        if widest <= RAIL - 7. || text_scale() > 1. { RAIL } else { widest + 11. }
    }

    fn navigation(&mut self, ui: &mut Ui, area: Rect) {
        // Seven tabs and the way to write to us have to fit.
        let step = 56f32.min((area.h - 8.) / 8.);
        let mut go = None;
        // Settings is apart, at the bottom.
        let settings = area.bottom() - 2. * step - 4.;
        let tabs = Self::tabs();
        let place = |i: usize| if i + 1 < tabs.len() { area.y + i as f32 * step } else { settings };
        // The mark of the current tab slides from one to another.
        let at = place(tabs.iter().position(|t| t.2 == self.page.tab()).unwrap_or(tabs.len() - 1));
        let at = ui.anim(id_of(1, "mark"), at, 260.);
        ui.fill(rect(area.x, at + step / 2. - 19., 3., 38.), 1.5, ui.th.accent);
        for (i, (glyph, label, page)) in tabs.into_iter().enumerate() {
            if ui.tab(id_of(1, ("tab", page as usize)), rect(area.x, place(i), area.w, step), glyph, label, self.page.tab() == page, id_of(1, "tabs")) {
                go = Some(page);
            }
        }
        if ui.tab(id_of(1, "write"), rect(area.x, settings + step, area.w, step), '\u{ED15}', tr("Feedback", "Opinar"), false, id_of(1, "tabs")) {
            open(&format!("{REPOSITORY}/issues"));
        }
        if let Some(page) = go {
            self.go(ui, page);
        }
    }

    /// Our icon and name, after the way back if the page is inside another.
    fn title_bar(&mut self, ui: &mut Ui) {
        let cy = window::CAPTION / 2.;
        let mut x = 18.;
        if self.page != self.page.tab() {
            ui.label = Default::default();
            let id = id_of(1, "back");
            if ui.button(id, rect(10., cy - 16., 36., 32.), "", Some('\u{E72B}'), Kind::Subtle, true) {
                self.go(ui, self.page.tab());
            }
            if let Some(node) = ui.nodes.iter_mut().rfind(|n| n.id == id) {
                node.name = tr("Back", "Volver").into();
            }
            x = 56.;
        }
        if let Some(logo) = &self.logo {
            ui.image(rect(x, cy - 10., 20., 20.), logo);
        }
        let w = ui.say("RustyManager", CAPTION, x + 32., cy, 160., ui.th.ink);
        let test = tr("Test folder", "Carpeta de pruebas");
        // Two buttons of 46 at the right.
        if self.world.sandbox.is_some() && x + w + 80. + ui.measure(test, CAPTION) < ui.size.0 - 92. {
            ui.pill(x + 44. + w, cy, test, Some(ui.th.warn), false);
        }
        ui.caption_buttons();
    }
}

impl View for App {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(self.settings.theme);
        ui.material = self.settings.material;
        let (w, h) = ui.size;
        ui.label = Default::default();
        backdrop(ui);
        let rail = Self::rail(ui);
        // The contents are on a sheet of their own, over the tabs.
        ui.fill(rect(rail, window::CAPTION, w - rail + 10., h - window::CAPTION + 10.), 8., ui.th.card.alpha(0.6));
        self.navigation(ui, rect(0., window::CAPTION + 4., rail, h - window::CAPTION - 4.));
        let (x, cw) = (rail + 16., w - rail - 32.);
        // A page comes in from a little below.
        let t = ui.anim(id_of(1, "enter"), 1., 240.);
        ui.fade = t;
        let mut top = window::CAPTION;
        if self.page != Page::Home {
            let style = Style { size: 20., ..TITLE };
            let line = style.line().max(28.);
            ui.heading(self.page.title(), style, x + 2., top + 12. + line / 2., cw - 4.);
            top += line + 20.;
        }
        let foot = if self.page == Page::Health { self.health_foot(ui, rect(x, top, cw, h - top)) } else { 0. };
        ui.scroll_area(id_of(1, "page"), rect(rail, top, w - rail, h - top - foot), |ui, top| {
            let mut c = Col { x, y: top + 14. * (1. - t) + if self.page == Page::Home { 16. } else { 2. }, w: cw, fade: t };
            let c = &mut c;
            if let Some(e) = &self.error {
                cards::info(ui, c, Tone::Bad, &format!("{} {e}", tr("The change could not be saved:", "No se pudo guardar el cambio:")));
            }
            match self.page {
                Page::Home => self.home(ui, c),
                Page::Health => self.health(ui, c),
                Page::Protection => self.protection(ui, c),
                Page::Popups => self.popups(ui, c),
                Page::Network => self.network(ui, c),
                Page::Drivers => self.drivers(ui, c),
                Page::Storage | Page::Disk | Page::Downloads | Page::Large | Page::Duplicates => self.storage(ui, c),
                Page::Cleanup => self.cleanup(ui, c),
                Page::Apps => self.apps(ui, c),
                Page::Processes => self.processes(ui, c),
                Page::Startup => self.startups(ui, c),
                Page::Uninstall => self.uninstall(ui, c),
                Page::Tools => self.tools(ui, c),
                Page::Restore => self.restore(ui, c),
                Page::Settings => self.settings(ui, c),
            }
            c.y + 16.
        });
        ui.fade = 1.;
        ui.label = Default::default();
        self.title_bar(ui);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::SystemColors => ui.th = Theme::load(ui.mode),
            Notice::Closing => {
                self.cleanup.stop();
                self.health.stop();
                self.storage.leave();
            }
            Notice::Show(n) => {
                if let Some(page) = Page::of_number(n) {
                    self.go(ui, page);
                }
            }
            Notice::Active(_) | Notice::Signal => {}
        }
    }
}

/// A blue light from the top of a window, over its background.
fn backdrop(ui: &mut Ui) {
    if !ui.th.contrast {
        let (w, h) = ui.size;
        let blue = Argb::rgb(0x3D7BFF);
        ui.gradient(rect(0., 0., w, h * 0.6), 0., blue.alpha(0.09), blue.alpha(0.), true);
    }
}

/// Opens a folder, a page of Windows' settings or a web page.
pub(crate) fn open(what: &str) {
    use windows::{Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}, core::{PCWSTR, w}};
    let what = sys::wide(what);
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(what.as_ptr()), None, None, SW_SHOWNORMAL) };
}

/// The icon of a program, or a plain one while there is none.
fn program_icon(ui: &mut Ui, icon: Option<&Image>, side: f32, cx: f32, cy: f32) {
    match icon {
        Some(i) => ui.image(rect(cx - side / 2., cy - side / 2., side, side), i),
        None => ui.icon('\u{ECAA}', side * 0.8, cx, cy, ui.th.ink2),
    }
}

/// What was read from a program's file, ready to draw.
struct Look {
    name: Option<String>,
    icon: Option<Image>,
}

impl From<crate::procs::Details> for Look {
    fn from(d: crate::procs::Details) -> Self {
        Self { name: d.name, icon: d.icon.map(|(size, pixels)| Image { size, pixels: std::rc::Rc::new(pixels) }) }
    }
}
