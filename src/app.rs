//! How the program starts: the window, or the small helper that Windows runs as administrator.
use crate::{startup::Source, sys};
use std::io;
use windows::{
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Asks for one change in the startup apps of the whole computer, and ends.
const SET: &str = "--set-startup";

pub fn set_as_administrator(source: Source, id: &str, on: bool) -> io::Result<()> {
    as_administrator(&[SET, source.word(), if on { "on" } else { "off" }, id])
}

/// Runs this program as administrator with these arguments, and waits for it. Windows asks the user first.
pub fn as_administrator(args: &[&str]) -> io::Result<()> {
    match elevated_code(args)? {
        0 => Ok(()),
        2 => Err(io::ErrorKind::NotFound.into()),
        3 => Err(io::ErrorKind::PermissionDenied.into()),
        n => Err(io::Error::other(format!("code {n}"))),
    }
}

/// The same, returning the exit code of the helper.
pub fn elevated_code(args: &[&str]) -> io::Result<u32> {
    let args: Vec<String> = args.iter().map(|a| sys::quoted(a)).collect::<Option<_>>().ok_or(io::ErrorKind::InvalidInput)?;
    let exe = sys::wide(&std::env::current_exe()?.to_string_lossy());
    let args = sys::wide(&args.join(" "));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let mut code = 1;
    unsafe {
        // Refusing is not an error to explain: it is the user's answer.
        ShellExecuteExW(&mut info).map_err(|_| io::ErrorKind::PermissionDenied)?;
        WaitForSingleObject(info.hProcess, INFINITE);
        let got = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        got?;
    }
    Ok(code)
}

/// What the helper was asked, if it is something it does.
fn request(args: &[String]) -> Option<(Source, bool, &str)> {
    let [flag, source, on, id] = args else { return None };
    let source = Source::from_word(source).filter(|s| s.needs_admin() && flag == SET)?;
    let on = match on.as_str() {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    Some((source, on, id))
}

pub fn icon(size: i32) -> Option<HICON> {
    unsafe { LoadImageW(Some(sys::instance()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) }.ok().map(|h| HICON(h.0))
}

/// Size of the window by the notification area, in device-independent pixels.
pub const PANEL: (f32, f32) = (456., 664.);

// Tests cannot reach the real places, so they do not have this part.
#[cfg(not(test))]
mod real {
    use super::*;
    use crate::{
        clean::{self, Places},
        files,
        pages::{App, FilesWindow, Page, World},
        startup::{self, Hive, Roots},
        tray,
        ui::{View, gfx::Image, theme::{Mode, Theme}, window},
        uninstall,
    };
    use std::path::{Path, PathBuf};
    use windows::Win32::{System::{Com::*, Registry::*}, UI::HiDpi::*};

    /// A folder that stands for the PC: its files, its startup folders and its registry are all inside.
    fn sandbox(dir: &Path) -> io::Result<World> {
        let make = |name: &str| std::fs::create_dir_all(dir.join(name)).map(|_| dir.join(name));
        std::fs::create_dir_all(dir)?;
        let dir = &std::path::absolute(dir)?;
        let file = sys::wide(&dir.join("registry.dat").to_string_lossy());
        let mut key = HKEY::default();
        unsafe { RegLoadAppKeyW(PCWSTR(file.as_ptr()), &mut key, KEY_ALL_ACCESS.0, 0, None) }.ok()?;
        let hive = |under: &str| Hive { key, under: under.into() };
        Ok(World {
            dir: make("settings")?,
            // Never the folders of Windows, nor the helper that cleans them.
            places: Places {
                local: make("local")?,
                roaming: Some(make("roaming")?),
                windows: None,
                program_data: None,
                bin: None,
                running: crate::procs::running,
                update_idle: || false,
                elevate: |_| Err(io::ErrorKind::PermissionDenied.into()),
            },
            roots: Some(Roots { user: hive("User"), machine: hive("Machine"), user_folder: make("startup")?, machine_folder: make("startup-everyone")? }),
            files: Some(files::Places::inside(dir)),
            apps: Some(uninstall::Places::inside(dir, &hive("User"))),
            flags: vec!["--sandbox".into(), dir.to_string_lossy().into_owned()],
            sandbox: Some(dir.clone()),
        })
    }

    fn world(args: &[String]) -> io::Result<World> {
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(PathBuf::from);
        if let Some(dir) = after("--sandbox") {
            return sandbox(&dir);
        }
        let places = Places::real().ok_or(io::Error::other("no Local AppData"))?;
        let own = after("--settings-dir").map(std::path::absolute).transpose()?;
        let flags = own.iter().flat_map(|d| ["--settings-dir".into(), d.to_string_lossy().into_owned()]).collect();
        Ok(World { dir: own.unwrap_or_else(|| places.local.join("RustyManager")), places, roots: Roots::real(), files: files::Places::real(), apps: uninstall::Places::real(), flags, sandbox: None })
    }

    fn message(text: &str) {
        let text = sys::wide(text);
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("RustyManager"), MB_ICONINFORMATION) };
    }

    /// The window of another copy, if there is one, comes to the front, and is told to show `what`.
    fn already(class: PCWSTR, what: usize) -> bool {
        let Ok(other) = (unsafe { FindWindowW(class, None) }) else { return false };
        unsafe {
            if IsIconic(other).as_bool() {
                let _ = ShowWindow(other, SW_RESTORE);
            }
            let _ = SetForegroundWindow(other);
            if what > 0 {
                let _ = PostMessageW(Some(other), window::WM_SHOW, WPARAM(what), LPARAM(0));
            }
        }
        true
    }

    fn show(view: Box<dyn View>, class: PCWSTR, title: &str, corner: bool) -> Result<()> {
        let dpi = unsafe { GetDpiForSystem() } as i32;
        let (size, min) = if corner { (PANEL, PANEL) } else { ((940., 600.), (640., 420.)) };
        let options = window::Options { class, title: title.into(), size, min, icon: icon(32 * dpi / 96).unwrap_or_default(), corner, hidden: false };
        window::run(options, Theme::load(Mode::System), view)
    }

    fn logo() -> Option<Image> {
        let i = icon(20 * unsafe { GetDpiForSystem() } as i32 / 96)?;
        let pixels = sys::icon_pixels(i);
        let _ = unsafe { DestroyIcon(i) };
        pixels.map(|(size, pixels)| Image { size, pixels: std::rc::Rc::new(pixels) })
    }

    /// To the terminal it was started from, which a program with windows does not get by itself.
    fn print(text: &str) {
        use std::io::Write;
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
        unsafe {
            // Not if the output goes to a file or to another program.
            if GetStdHandle(STD_OUTPUT_HANDLE).map_or(true, |h| h.is_invalid()) {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
        let _ = writeln!(std::io::stdout(), "{text}");
    }

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        if let Some(text) = args.first().and_then(|a| about(a)) {
            print(&text);
            return 0;
        }
        if args.first().is_some_and(|a| a == SET) {
            let (Some((source, on, id)), Some(roots)) = (request(&args), Roots::real()) else { return 1 };
            return code(startup::set(&roots, source, id, on));
        }
        if args.first().is_some_and(|a| a == crate::update::ASK) {
            return crate::update::answer();
        }
        // Elevated: before anything of the user's is read or written.
        if args.first().is_some_and(|a| a == clean::HELPER) {
            let Some((kinds, days)) = clean::request(&args) else { return 1 };
            return clean::helper(&Places::computer(), &kinds, days) as i32;
        }
        let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).map_or("", |a| a.as_str()));
        let test = after("--sandbox").is_some();
        let name = |s: &str| sys::wide(&format!("RustyManager.{s}{}", if test { ".Sandbox" } else { "" }));
        let done = world(&args).map_err(|e| e.to_string()).and_then(|world| {
            sys::log_to(world.dir.join("errors.log"));
            unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|e| e.to_string())?;
            }
            let done = if after("--tray").is_some() {
                tray::run(world)
            } else if after("--toolbar").is_some() {
                crate::toolbar::run(world)
            } else if let Some(what) = after("--capture") {
                crate::capture::run(world, what == "text")
            } else if let Some(tab) = after("--files") {
                let (class, tab) = (name("Files"), Page::parse(tab).unwrap_or(Page::Disk));
                if already(PCWSTR(class.as_ptr()), tab.number()) {
                    return Ok(());
                }
                show(Box::new(FilesWindow::new(world, tab, logo())), PCWSTR(class.as_ptr()), "RustyManager", false)
            } else {
                // The version before this one makes way first.
                if let Some(pid) = after("--after").and_then(|p| p.parse().ok()) {
                    sys::wait_for(pid, 10_000);
                }
                // Opened by hand: from now on it lives in the notification area.
                if tray::find(test).is_none() {
                    world.launch(&["--tray"]);
                }
                let (class, page) = (name("Panel"), after("--panel").and_then(Page::parse));
                if already(PCWSTR(class.as_ptr()), page.map_or(0, Page::number)) {
                    return Ok(());
                }
                let mut app = App::new(world, logo());
                app.start_at(page.unwrap_or(Page::Home));
                show(Box::new(app), PCWSTR(class.as_ptr()), "RustyManager", true)
            };
            done.map_err(|e| e.to_string())
        });
        match done {
            Ok(()) => 0,
            Err(e) => {
                message(&format!("RustyManager: {e}"));
                1
            }
        }
    }

    /// What the helper answers with.
    fn code(done: io::Result<()>) -> i32 {
        match done.map_err(|e| e.kind()) {
            Ok(()) => 0,
            Err(io::ErrorKind::NotFound) => 2,
            Err(io::ErrorKind::PermissionDenied) => 3,
            Err(_) => 1,
        }
    }
}
#[cfg(not(test))]
pub use real::run;

/// What `--version` and `--help` say. Opens nothing.
fn about(arg: &str) -> Option<String> {
    use crate::pages::Page::{self, *};
    let version = concat!("RustyManager ", env!("CARGO_PKG_VERSION"));
    match arg {
        "--version" | "-V" => Some(version.into()),
        "--help" | "-h" | "/?" => {
            let pages = |files: bool| Page::ALL.iter().filter(|p| files == matches!(p.1, Disk | Downloads | Large | Duplicates)).map(|p| p.0).collect::<Vec<_>>().join(", ");
            Some(format!(
                "{version}\n{}\n\nWith no options it opens its window.\n\n  --panel PAGE      Opens a page: {}\n  --files PAGE      Opens the window of files: {}\n  --capture [text]  Captures a part of the screen, or its text\n  --tray            Only its icon, next to the clock\n  --version         Shows the version\n  --help            Shows this",
                env!("CARGO_PKG_DESCRIPTION"), pages(false), pages(true)
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_help_are_told() {
        assert_eq!(about("--version").unwrap(), concat!("RustyManager ", env!("CARGO_PKG_VERSION")));
        let help = about("--help").unwrap();
        assert!(help.contains("--files PAGE      Opens the window of files: disk, downloads, large, duplicates\n") && help.contains("home, protection"), "{help}");
        assert_eq!(about("--tray"), None);
    }

    #[test]
    fn the_helper_only_does_what_needs_it() {
        let ask = |line: &str| request(&line.split('|').map(String::from).collect::<Vec<_>>()).map(|(s, on, id)| (s, on, id.to_string()));
        assert_eq!(ask("--set-startup|machine-run|off|Some App"), Some((Source::MachineRun, false, "Some App".into())));
        assert_eq!(ask("--set-startup|machine-folder|on|a.lnk"), Some((Source::MachineFolder, true, "a.lnk".into())));
        for line in ["--set-startup|user-run|off|x", "--set-startup|machine-run|maybe|x", "--set-startup|machine-run|off", "--other|machine-run|off|x", "--set-startup|package|off|x"] {
            assert_eq!(ask(line), None, "{line}");
        }
    }
}
