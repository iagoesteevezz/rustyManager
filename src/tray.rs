//! What stays when no window is open: the icon in the notification area and what the user asked to work by itself.
//! It draws nothing and reads nothing; the windows are other processes, so their memory goes with them.
use crate::{
    app,
    background::{News, Watch},
    boost,
    lang::{self, fill, size, tr},
    pages::World,
    settings::{Flag, Settings},
    sys, update,
};
use std::{cell::RefCell, sync::mpsc::{Receiver, Sender, channel}};
use windows::{
    Win32::{
        Foundation::*,
        System::{SystemInformation::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

const WM_TRAY: u32 = WM_APP + 1;
/// Another thread left something in the channel.
const WM_NEWS: u32 = WM_APP + 2;
/// A window saved new settings.
pub const WM_RELOAD: u32 = WM_APP + 3;
const T_BOOST: usize = 1;
const T_UPDATE: usize = 2;
const DAY: u32 = 86_400_000;
/// Until it asks again if GitHub did not answer: when Windows starts there may be no connection yet.
const HOUR: u32 = 3_600_000;
/// Memory in use from which Smart boost works, and time between looks.
const BUSY: u32 = 80;
const LOOK_EVERY: u32 = 60_000;
/// Looks between one time and the next while the memory stays full: it would not help more often, only bother.
const REST: u32 = 60;
/// The size of the temporary files is asked for every so many looks, as that reads the disk.
const FILES_EVERY: u32 = 30;
const MUCH: u64 = 1 << 30;

enum Told {
    News(News),
    Boosted(boost::Done),
    /// GitHub did not answer about new versions.
    NoAnswer,
}

struct Tray {
    world: World,
    settings: Settings,
    icon: HICON,
    watch: Option<Watch>,
    toolbar: Option<std::process::Child>,
    looks: u32,
    /// The look from which full memory counts again.
    rested: u32,
    boosting: bool,
    /// Whether it asks for new versions, and the last one told about.
    updates: bool,
    offered: Option<String>,
    tell: Sender<Told>,
    told: Receiver<Told>,
    /// What to open if the last notification is clicked.
    last: Option<News>,
}

thread_local!(static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) });

fn with<R>(f: impl FnOnce(&mut Tray) -> R) -> Option<R> {
    TRAY.with(|t| t.try_borrow_mut().ok()?.as_mut().map(f))
}

fn copy_to(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    for (d, s) in field.iter_mut().take(room).zip(text.encode_utf16()) {
        *d = s;
    }
}

impl Tray {
    fn icon(&self, hwnd: HWND, action: NOTIFY_ICON_MESSAGE, message: Option<(&str, &str)>) {
        let mut data = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_TRAY, hIcon: self.icon, ..Default::default() };
        copy_to(&mut data.szTip, "RustyManager");
        if let Some((title, text)) = message {
            data.uFlags |= NIF_INFO;
            data.dwInfoFlags = NIIF_USER;
            copy_to(&mut data.szInfoTitle, title);
            copy_to(&mut data.szInfo, text);
        }
        let _ = unsafe { Shell_NotifyIconW(action, &data) };
    }

    /// Starts and stops what the settings say.
    fn reload(&mut self, hwnd: HWND) {
        self.settings = Settings::load(&self.world.dir);
        lang::set(self.settings.lang);
        let (tell, window) = (self.tell.clone(), hwnd.0 as isize);
        let wanted = [Flag::BlockPopups, Flag::Usage, Flag::RemindDocuments, Flag::RemindLeftovers].iter().any(|f| self.settings.on(*f));
        // Dropped first: the hooks of the old one must not live next to the new ones.
        self.watch = None;
        self.watch = wanted.then(|| Watch::start(&self.world, &self.settings, move |news| {
            let _ = tell.send(Told::News(news));
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        }));
        if self.settings.on(Flag::SmartBoost) {
            unsafe { SetTimer(Some(hwnd), T_BOOST, LOOK_EVERY, None) };
        } else {
            let _ = unsafe { KillTimer(Some(hwnd), T_BOOST) };
        }
        let updates = self.settings.on(Flag::CheckUpdates);
        if updates != self.updates {
            self.updates = updates;
            if updates {
                self.ask_version(hwnd);
            } else {
                let _ = unsafe { KillTimer(Some(hwnd), T_UPDATE) };
            }
        }
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), 1);
            if self.settings.on(Flag::CaptureKey) {
                sys::log_err("take Ctrl + Alt + C", RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'C' as u32));
            }
        }
        let running = self.toolbar.as_mut().is_some_and(|t| matches!(t.try_wait(), Ok(None)));
        match (self.settings.on(Flag::Toolbar) || self.settings.on(Flag::SelectToolbar), running) {
            (true, false) => self.toolbar = self.world.launch(&["--toolbar"]),
            // The bar looks at the settings by itself and closes.
            (false, _) => self.toolbar = None,
            _ => {}
        }
    }

    fn ask_version(&self, hwnd: HWND) {
        unsafe { SetTimer(Some(hwnd), T_UPDATE, DAY, None) };
        let (tell, window) = (self.tell.clone(), hwnd.0 as isize);
        std::thread::spawn(move || {
            let told = match update::ask() {
                Ok(None) => return,
                Ok(Some(new)) => Told::News(News::Update(new)),
                Err(_) => Told::NoAnswer,
            };
            let _ = tell.send(told);
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        });
    }

    fn look(&mut self, hwnd: HWND) {
        self.looks += 1;
        // A game, a film or a presentation in full screen is not slowed down nor covered with a notification.
        let full_screen = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE, QUNS_APP].contains(&s));
        if self.boosting || full_screen {
            return;
        }
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let busy = self.looks >= self.rested && unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() && memory.dwMemoryLoad >= BUSY;
        if !busy && self.looks % FILES_EVERY != 1 {
            return;
        }
        if busy {
            self.rested = self.looks + REST;
        }
        self.boosting = true;
        let (places, days, only, tell, window) = (self.world.places.clone(), self.settings.temp_days, self.world.sandbox.clone(), self.tell.clone(), hwnd.0 as isize);
        std::thread::spawn(move || {
            let done = if busy || boost::temporary(&places, days) >= MUCH { boost::run(&places, days, only.as_deref()) } else { Default::default() };
            let _ = tell.send(Told::Boosted(done));
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        });
    }

    fn news(&mut self, hwnd: HWND) {
        while let Ok(told) = self.told.try_recv() {
            match told {
                Told::Boosted(done) => {
                    self.boosting = false;
                    if done.files > 0 || done.memory > 0 {
                        let text = fill(tr("Temporary files: {0}. Memory: {1}.", "Archivos temporales: {0}. Memoria: {1}."), &[&size(done.files), &size(done.memory)]);
                        self.last = None;
                        self.icon(hwnd, NIM_MODIFY, Some((tr("Smart boost has finished", "El impulso automático ha terminado"), &text)));
                    }
                }
                // It may have been switched off meanwhile.
                Told::NoAnswer if self.updates => drop(unsafe { SetTimer(Some(hwnd), T_UPDATE, HOUR, None) }),
                Told::NoAnswer => {}
                Told::News(News::Update(v)) if self.offered.as_ref() == Some(&v) => {}
                Told::News(news) => {
                    if let News::Update(v) = &news {
                        self.offered = Some(v.clone());
                        // For the windows: see `offered`.
                        let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(sys::wide(v).as_ptr())) };
                    }
                    let (title, text) = news.words();
                    self.icon(hwnd, NIM_MODIFY, Some((&title, &text)));
                    self.last = Some(news);
                }
            }
        }
    }

    fn open(&self, args: &[&str]) {
        // The window this opens must be able to come to the front.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        self.world.launch(args);
    }
}

/// Right click on the icon.
fn menu(hwnd: HWND) {
    let Some((bar, smart)) = with(|t| (t.settings.on(Flag::Toolbar), t.settings.on(Flag::SmartBoost))) else { return };
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let item = |id: usize, text: &str, on: bool| {
            let text = sys::wide(text);
            let _ = AppendMenuW(menu, MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED }, id, PCWSTR(text.as_ptr()));
        };
        item(1, tr("Open RustyManager", "Abrir RustyManager"), false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        item(2, tr("Smart boost", "Impulso automático"), smart);
        item(3, tr("Toolbar on the desktop", "Barra en el escritorio"), bar);
        item(4, tr("Settings", "Configuración"), false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        item(5, tr("Exit", "Salir"), false);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without this the menu does not close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
        id.0
    };
    with(|t| match chosen {
        1 => t.open(&["--panel"]),
        // It has to be explained, and it is in the settings.
        2 | 4 => t.open(&["--panel", "settings"]),
        3 => {
            t.settings.turn(Flag::Toolbar, !bar);
            sys::log_err("save settings", t.settings.save(&t.world.dir));
            t.reload(hwnd);
        }
        _ => {}
    });
    if chosen == 5 {
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let created = *CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    match msg {
        WM_TRAY => match lp.0 as u32 & 0xFFFF {
            WM_LBUTTONUP => drop(with(|t| t.open(&["--panel"]))),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
            NIN_BALLOONUSERCLICK => drop(with(|t| if let Some(news) = t.last.take() { news.open(&t.world) })),
            _ => {}
        },
        WM_HOTKEY => drop(with(|t| t.open(&["--capture"]))),
        WM_NEWS => drop(with(|t| t.news(hwnd))),
        WM_RELOAD => drop(with(|t| t.reload(hwnd))),
        WM_TIMER if wp.0 == T_BOOST => drop(with(|t| t.look(hwnd))),
        WM_TIMER if wp.0 == T_UPDATE => drop(with(|t| t.ask_version(hwnd))),
        WM_CLOSE => drop(unsafe { DestroyWindow(hwnd) }),
        WM_DESTROY => {
            with(|t| t.icon(hwnd, NIM_DELETE, None));
            unsafe { PostQuitMessage(0) };
        }
        // Explorer started again, without any icon.
        m if m == created => drop(with(|t| t.icon(hwnd, NIM_ADD, None))),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

/// The window of the one that is running, for this PC or for the same test folder.
pub fn find(sandbox: bool) -> Option<HWND> {
    let class = class(sandbox);
    unsafe { FindWindowW(PCWSTR(class.as_ptr()), None) }.ok()
}

/// The newer version it has found, which is the title of its window. Do not disturb throws the notification away.
pub fn offered(sandbox: bool) -> Option<String> {
    let mut title = [0; 32];
    let n = unsafe { GetWindowTextW(find(sandbox)?, &mut title) };
    Some(String::from_utf16_lossy(&title[..n as usize])).filter(|v| update::numbers(v).is_some())
}

/// Closes the one that is running and waits for its process to end.
pub fn stop(sandbox: bool) {
    let Some(window) = find(sandbox) else { return };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    sys::wait_for(pid, 5000);
}

fn class(sandbox: bool) -> Vec<u16> {
    sys::wide(if sandbox { "RustyManager.Tray.Sandbox" } else { "RustyManager.Tray" })
}

/// Runs until the user chooses Exit.
pub fn run(world: World) -> Result<()> {
    let sandbox = world.sandbox.is_some();
    // Two started at once would both find no window.
    let name = sys::wide(if sandbox { "Local\\RustyManager.Tray.Sandbox" } else { "Local\\RustyManager.Tray" });
    let _one = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())) }?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Ok(());
    }
    if let Ok(exe) = std::env::current_exe() {
        update::clean(&exe);
    }
    let class = class(sandbox);
    let icon = app::icon(unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16)).unwrap_or_default();
    let (tell, told) = channel();
    let settings = Settings::load(&world.dir);
    TRAY.set(Some(Tray { world, settings, icon, watch: None, toolbar: None, looks: 0, rested: 0, boosting: false, updates: false, offered: None, tell, told, last: None }));
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: sys::instance(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        // Not a message-only window: those do not hear that Explorer started again.
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, PCWSTR(class.as_ptr()), w!("RustyManager"), WS_POPUP, 0, 0, 0, 0, None, None, Some(sys::instance()), None)?;
        with(|t| {
            t.icon(hwnd, NIM_ADD, None);
            t.reload(hwnd);
        });
        // What starting needed is given back.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    TRAY.set(None);
    Ok(())
}
