//! What is running, gathered by program, and how to close it. Windows' own processes, services and other
//! people's are never offered.
use crate::sys::{from_wide, icon_pixels, wide};
use std::{
    collections::HashMap,
    ffi::c_void,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Instant,
};
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{
        Foundation::*,
        Graphics::Dwm::{DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DwmGetWindowAttribute},
        Security::*,
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::{Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize}, ProcessStatus::{EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS}, RemoteDesktop::ProcessIdToSessionId, SystemInformation::GetSystemWindowsDirectoryW, Threading::*},
        UI::{Shell::{IVirtualDesktopManager, SHDefExtractIconW, VirtualDesktopManager}, WindowsAndMessaging::*},
    },
    core::{BOOL, GUID, Owned, PCWSTR, PWSTR},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    /// Has a window.
    App,
    Background,
    /// Windows, its services and what belongs to other users. Never closed.
    Windows,
}

/// A process told from any later one with the same number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id {
    pub pid: u32,
    /// When it started, as Windows counts it.
    pub started: u64,
}

/// The processes of one program.
#[derive(Clone, PartialEq, Debug)]
pub struct Program {
    /// Its path in lower case, or its file name when the path cannot be known.
    pub key: String,
    /// The file name without its extension, until `details` tells a better one.
    pub name: String,
    pub path: Option<PathBuf>,
    pub section: Section,
    pub ids: Vec<Id>,
    /// Bytes only it uses (private working set).
    pub memory: u64,
    /// 0 to 1 of the whole processor since the previous list; 0 the first time.
    pub cpu: f32,
    /// Runs as administrator, so closing it from here is not possible.
    pub elevated: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Details {
    /// The description its file has, such as "Google Chrome".
    pub name: Option<String>,
    /// Size and premultiplied ARGB pixels of its icon.
    pub icon: Option<((u32, u32), Vec<u32>)>,
}

/// Remembers the previous processor times, and the paths already known.
#[derive(Default)]
pub struct Lister {
    buffer: Vec<u64>,
    seen: HashMap<Id, Seen>,
    at: Option<Instant>,
}

struct Seen {
    info: Info,
    /// Processor time so far, in 100 ns.
    time: u64,
}

impl Lister {
    pub fn list(&mut self) -> Vec<Program> {
        let us = us();
        let apps = apps(windows());
        let now = Instant::now();
        let cores = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1);
        let available = self.at.map_or(0.0, |at| now.duration_since(at).as_nanos() as f64 / 100.0 * cores as f64);
        self.at = Some(now);
        let mut old = std::mem::take(&mut self.seen);
        let mut programs: HashMap<(String, bool), Program> = HashMap::new();
        let seen = &mut self.seen;
        processes(&mut self.buffer, |p, image| {
            let id = Id { pid: p.pid as u32, started: p.created as u64 };
            let time = (p.user + p.kernel) as u64;
            let before = old.remove(&id);
            let cpu = match &before {
                Some(b) if available > 0.0 => (time.saturating_sub(b.time) as f64 / available) as f32,
                _ => 0.0,
            };
            let info = before.map_or_else(|| Info::of(id), |b| b.info);
            let protected = protected(&info.facts(id.pid, Some(p.session)), us);
            let key = match &info.path {
                Some(path) => path.to_string_lossy().to_lowercase(),
                None => String::from_utf16_lossy(image).to_lowercase(),
            };
            let program = programs.entry((key.clone(), protected)).or_insert_with(|| {
                let file = info.path.clone().unwrap_or_else(|| String::from_utf16_lossy(image).into());
                Program {
                    key,
                    name: file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                    path: info.path.clone(),
                    section: if protected { Section::Windows } else { Section::Background },
                    ids: vec![],
                    memory: 0,
                    cpu: 0.0,
                    elevated: false,
                }
            });
            if !protected && apps.contains(&id.pid) {
                program.section = Section::App;
            }
            program.ids.push(id);
            program.memory += p.private_working_set.max(0) as u64;
            program.cpu = (program.cpu + cpu).clamp(0.0, 1.0);
            program.elevated |= info.elevated && !us.elevated;
            seen.insert(id, Seen { info, time });
        });
        // A program with processes on both sides keeps its key for the closable ones.
        let split: Vec<String> = programs.keys().filter(|(key, protected)| !protected && programs.contains_key(&(key.clone(), true))).map(|(key, _)| key.clone()).collect();
        for key in split {
            if let Some(program) = programs.get_mut(&(key, true)) {
                program.key.push_str("|windows");
            }
        }
        let mut list: Vec<Program> = programs.into_values().collect();
        list.sort_by(|a, b| b.memory.cmp(&a.memory).then_with(|| a.key.cmp(&b.key)));
        list
    }
}

/// The start of SYSTEM_PROCESS_INFORMATION, whose fields the `windows` crate hides.
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    threads_high: u32,
    cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    image: UNICODE_STRING,
    priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
}

/// Every process but Idle, with its file name.
fn processes(buffer: &mut Vec<u64>, mut each: impl FnMut(&Entry, &[u16])) {
    if buffer.is_empty() {
        buffer.resize(64 << 10, 0);
    }
    loop {
        let mut needed = 0;
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut needed) };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            // Room to spare, as processes keep starting.
            buffer.resize((needed as usize / 8).max(buffer.len()) + (8 << 10), 0);
        } else if status.is_ok() {
            break;
        } else {
            return;
        }
    }
    let mut offset = 0;
    loop {
        let entry = unsafe { &*buffer.as_ptr().byte_add(offset).cast::<Entry>() };
        let image = if entry.image.Buffer.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(entry.image.Buffer.0, entry.image.Length as usize / 2) } };
        if entry.pid != 0 {
            each(entry, image);
        }
        if entry.next == 0 {
            break;
        }
        offset += entry.next as usize;
    }
}

/// What a process has to be asked about only once.
struct Info {
    path: Option<PathBuf>,
    our_user: bool,
    elevated: bool,
    critical: bool,
}

impl Info {
    /// What cannot be asked counts against closing it.
    fn unknown() -> Info {
        Info { path: None, our_user: false, elevated: false, critical: true }
    }

    fn of(id: Id) -> Info {
        match open(id.pid, PROCESS_QUERY_LIMITED_INFORMATION) {
            // The number may belong to another process by now.
            Ok(process) if started(*process) == Some(id.started) => Info::read(*process),
            _ => Info::unknown(),
        }
    }

    fn read(process: HANDLE) -> Info {
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let path = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len) }
            .ok()
            .map(|()| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len as usize])));
        let token = Token::of(process);
        let mut critical = BOOL(1);
        let asked = unsafe { IsProcessCritical(process, &mut critical) };
        Info {
            path,
            our_user: token.as_ref().zip(us().token.as_ref()).is_some_and(|(theirs, ours)| theirs.same_user(ours)),
            elevated: token.is_some_and(|t| t.elevated),
            critical: asked.is_err() || critical.as_bool(),
        }
    }

    fn facts(&self, pid: u32, session: Option<u32>) -> Facts<'_> {
        Facts { pid, session, our_user: self.our_user, critical: self.critical, path: self.path.as_deref() }
    }
}

struct Facts<'a> {
    pid: u32,
    session: Option<u32>,
    our_user: bool,
    critical: bool,
    path: Option<&'a Path>,
}

struct Us {
    pid: u32,
    session: u32,
    elevated: bool,
    token: Option<Token>,
    windows: PathBuf,
}

/// The one rule of what is never closed, for both `list` and `close`.
fn protected(f: &Facts, us: &Us) -> bool {
    f.pid == us.pid || f.session != Some(us.session) || !f.our_user || f.critical || f.path.is_none_or(|p| inside(p, &us.windows))
}

/// The program of a process, if it can be asked.
#[cfg(not(test))]
pub(crate) fn image(pid: u32) -> Option<PathBuf> {
    Info::read(*open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?).path
}

/// The program of a process whose windows may be closed: the user's own, not elevated and not Windows'.
#[cfg(not(test))]
pub(crate) fn closable(pid: u32) -> Option<PathBuf> {
    let info = Info::read(*open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?);
    let ours = !info.elevated && !protected(&info.facts(pid, session(pid)), us());
    info.path.filter(|_| ours)
}

/// The name a program's file gives itself. It reads the file.
pub(crate) fn name(path: &Path) -> Option<String> {
    description(PCWSTR(wide(&path.to_string_lossy()).as_ptr()))
}

/// By whole components, ignoring case.
pub(crate) fn inside(path: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    !folder.as_os_str().is_empty() && lower(path).starts_with(lower(folder))
}

fn us() -> &'static Us {
    static US: OnceLock<Us> = OnceLock::new();
    US.get_or_init(|| {
        let pid = std::process::id();
        // If our own token cannot be read, nobody is us and everything is protected.
        let token = Token::of(unsafe { GetCurrentProcess() });
        let mut windows = [0u16; 260];
        unsafe { GetSystemWindowsDirectoryW(Some(&mut windows)) };
        Us { pid, session: session(pid).unwrap_or(u32::MAX), elevated: token.as_ref().is_some_and(|t| t.elevated), token, windows: from_wide(&windows).into() }
    })
}

struct Token {
    /// A TOKEN_USER followed by the SID it points to, boxed so that pointer stays good.
    user: Box<[u64; 16]>,
    elevated: bool,
}

impl Token {
    fn of(process: HANDLE) -> Option<Token> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            let token = Owned::new(token);
            let (mut user, mut elevation, mut len) = (Box::new([0u64; 16]), TOKEN_ELEVATION::default(), 0);
            GetTokenInformation(*token, TokenUser, Some(user.as_mut_ptr().cast()), size_of_val(&*user) as u32, &mut len).ok()?;
            GetTokenInformation(*token, TokenElevation, Some((&raw mut elevation).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut len).ok()?;
            Some(Token { user, elevated: elevation.TokenIsElevated != 0 })
        }
    }

    fn same_user(&self, other: &Token) -> bool {
        let sid = |t: &Token| unsafe { (*t.user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        unsafe { EqualSid(sid(self), sid(other)) }.is_ok()
    }
}

fn session(pid: u32) -> Option<u32> {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(pid, &mut session) }.ok().map(|()| session)
}

fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Owned<HANDLE>> {
    unsafe { OpenProcess(access, false, pid).map(|h| Owned::new(h)) }
}

fn started(process: HANDLE) -> Option<u64> {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) }.ok()?;
    Some((created.dwHighDateTime as u64) << 32 | created.dwLowDateTime as u64)
}

struct Window {
    pid: u32,
    handle: HWND,
    /// Makes its process an app, if it can be seen.
    main: bool,
    /// Why Windows hides it, or 0.
    cloaked: u32,
}

/// The processes with a window to see, on this virtual desktop or another.
fn apps(windows: Vec<Window>) -> Vec<u32> {
    let (shown, hidden): (Vec<_>, Vec<_>) = windows.into_iter().filter(|w| w.main).partition(|w| w.cloaked == 0);
    let mut apps: Vec<u32> = shown.iter().map(|w| w.pid).collect();
    // The shell also hides the frames of Store apps that are asleep, and those are on no desktop.
    let hidden: Vec<_> = hidden.into_iter().filter(|w| w.cloaked == DWM_CLOAKED_SHELL && !apps.contains(&w.pid)).collect();
    if !hidden.is_empty() {
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(desktops) = CoCreateInstance::<_, IVirtualDesktopManager>(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) {
                let elsewhere = |w: &&Window| desktops.IsWindowOnCurrentVirtualDesktop(w.handle).is_ok_and(|on| !on.as_bool()) && desktops.GetWindowDesktopId(w.handle).is_ok_and(|id| id != GUID::zeroed());
                apps.extend(hidden.iter().filter(elsewhere).map(|w| w.pid));
            }
            if com.is_ok() {
                CoUninitialize();
            }
        }
    }
    apps
}

/// The visible top-level windows with no owner. A Store app's frame also counts for the app inside.
fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(window: HWND, out: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(window).as_bool() || GetWindow(window, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return true.into();
            }
            let out = &mut *(out.0 as *mut Vec<Window>);
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            let main = GetWindowTextLengthW(window) > 0 && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0;
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            out.push(Window { pid, handle: window, main, cloaked });
            let mut class = [0u16; 32];
            GetClassNameW(window, &mut class);
            if from_wide(&class) == "ApplicationFrameWindow" {
                let mut found = (pid, pid);
                let _ = EnumChildWindows(Some(window), Some(guest), LPARAM(&raw mut found as isize));
                if found.1 != pid {
                    out.push(Window { pid: found.1, handle: window, main, cloaked });
                }
            }
            true.into()
        }
    }
    /// Stops at the first child of another process than the frame's.
    unsafe extern "system" fn guest(child: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let found = &mut *(found.0 as *mut (u32, u32));
            let mut pid = 0;
            GetWindowThreadProcessId(child, Some(&mut pid));
            if pid != found.0 {
                found.1 = pid;
            }
            (pid == found.0).into()
        }
    }
    let mut out: Vec<Window> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut out as isize)) };
    out
}

/// Reads the program's file, so it is for another thread. `size` is the side of the icon in pixels.
pub fn details(path: &Path, size: u32) -> Details {
    let path = wide(&path.to_string_lossy());
    let path = PCWSTR(path.as_ptr());
    let mut icon = HICON::default();
    let found = unsafe { SHDefExtractIconW(path, 0, 0, Some(&mut icon), None, size) };
    let pixels = (found.is_ok() && !icon.is_invalid()).then(|| {
        let pixels = icon_pixels(icon);
        let _ = unsafe { DestroyIcon(icon) };
        pixels
    });
    Details { name: description(path), icon: pixels.flatten() }
}

/// The FileDescription of the version resource, in its first language.
fn description(path: PCWSTR) -> Option<String> {
    unsafe {
        let size = GetFileVersionInfoSizeW(path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u64; size.div_ceil(8) as usize];
        GetFileVersionInfoW(path, None, size, data.as_mut_ptr().cast()).ok()?;
        let query = |name: &str| {
            let (mut value, mut len) = (std::ptr::null_mut::<c_void>(), 0);
            let name = wide(name);
            (VerQueryValueW(data.as_ptr().cast(), PCWSTR(name.as_ptr()), &mut value, &mut len).as_bool() && len > 0).then_some((value as *const u16, len as usize))
        };
        let (translation, len) = query("\\VarFileInfo\\Translation")?;
        if len < 4 {
            return None;
        }
        let (language, page) = (*translation, *translation.add(1));
        let (text, len) = query(&format!("\\StringFileInfo\\{language:04x}{page:04x}\\FileDescription"))?;
        let text = from_wide(std::slice::from_raw_parts(text, len)).trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

/// Whether a process is of a program in front: a browser, for one, has a process for each page.
fn in_front(pid: u32, path: Option<&Path>, front: &[(u32, Option<PathBuf>)]) -> bool {
    front.iter().any(|(p, program)| *p == pid || program.is_some() && program.as_deref() == path)
}

/// Asks Windows to take from the user's programs the memory they are not using now, except from the one in front.
/// Returns the bytes given back. `only_under` limits it to programs inside a folder, for trying things out.
pub fn trim(only_under: Option<&Path>) -> u64 {
    let (window, mut pid) = (unsafe { GetForegroundWindow() }, 0);
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    // The window of a Store app is of another process, and `windows` tells both.
    let pids = windows().into_iter().filter(|w| w.handle == window).map(|w| w.pid).chain([pid]);
    let front: Vec<_> = pids.map(|p| (p, open(p, PROCESS_QUERY_LIMITED_INFORMATION).ok().and_then(|h| Info::read(*h).path))).collect();
    let mut freed = 0;
    let mut ids = vec![];
    processes(&mut vec![], |p, _| ids.push((p.pid as u32, p.session)));
    for (pid, session) in ids {
        let Ok(process) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA) else { continue };
        let info = Info::read(*process);
        if in_front(pid, info.path.as_deref(), &front) || protected(&info.facts(pid, Some(session)), us()) || only_under.is_some_and(|folder| !info.path.as_deref().is_some_and(|p| inside(p, folder))) {
            continue;
        }
        let before = working_set(*process);
        if unsafe { EmptyWorkingSet(*process) }.is_ok() {
            freed += before.saturating_sub(working_set(*process));
        }
    }
    freed
}

fn working_set(process: HANDLE) -> u64 {
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let _ = unsafe { GetProcessMemoryInfo(process, &mut counters, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) };
    counters.WorkingSetSize as u64
}

/// Names of the programs that are running, in lower case ("chrome.exe").
pub fn running() -> Vec<String> {
    let mut names = vec![];
    processes(&mut vec![], |_, image| names.push(String::from_utf16_lossy(image).to_lowercase()));
    names.sort_unstable();
    names.dedup();
    names
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Like pressing the X of its windows: it can ask to save.
    Ask,
    /// At once, and what was not saved is lost.
    Force,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Closed {
    /// Asked, or ended.
    pub done: usize,
    /// It was over already.
    pub gone: usize,
    /// Protected, or Windows did not allow it.
    pub refused: usize,
}

/// Closes these processes. `only_under` limits it to programs inside a folder, for trying things out.
pub fn close(ids: &[Id], way: Way, only_under: Option<&Path>) -> Closed {
    let mut closed = Closed::default();
    for &id in ids {
        match close_one(id, way, only_under) {
            Outcome::Done => closed.done += 1,
            Outcome::Gone => closed.gone += 1,
            Outcome::Refused => closed.refused += 1,
        }
    }
    closed
}

enum Outcome {
    Done,
    Gone,
    Refused,
}

fn close_one(id: Id, way: Way, only_under: Option<&Path>) -> Outcome {
    let access = match way {
        Way::Ask => PROCESS_QUERY_LIMITED_INFORMATION,
        Way::Force => PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
    };
    let process = match open(id.pid, access) {
        Ok(process) => process,
        // No process has that number.
        Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Outcome::Gone,
        Err(_) => return Outcome::Refused,
    };
    // While the handle is open the number cannot pass to another process.
    let mut exit = 0;
    let over = unsafe { GetExitCodeProcess(*process, &mut exit) }.is_ok() && exit != STILL_ACTIVE.0 as u32;
    match started(*process) {
        Some(at) if at == id.started && !over => {}
        Some(_) => return Outcome::Gone,
        None => return Outcome::Refused,
    }
    let info = Info::read(*process);
    if protected(&info.facts(id.pid, session(id.pid)), us()) || only_under.is_some_and(|folder| !info.path.as_deref().is_some_and(|p| inside(p, folder))) {
        return Outcome::Refused;
    }
    let done = match way {
        Way::Force => unsafe { TerminateProcess(*process, 1) }.is_ok(),
        Way::Ask => {
            let mut asked = false;
            for window in windows().iter().filter(|w| w.pid == id.pid) {
                asked |= unsafe { PostMessageW(Some(window.handle), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok();
            }
            asked
        }
    };
    if done { Outcome::Done } else { Outcome::Refused }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_process_of_the_program_in_front_is_spared() {
        let front = [(7, Some(PathBuf::from(r"C:\Sample\browser.exe"))), (8, None)];
        assert!(in_front(7, None, &front) && in_front(9, Some(Path::new(r"C:\Sample\browser.exe")), &front));
        assert!(!in_front(9, Some(Path::new(r"C:\Sample\other.exe")), &front) && !in_front(9, None, &front));
    }
    use std::{
        process::{Child, Command, Stdio},
        time::Duration,
    };

    #[test]
    fn protection_rules() {
        let us = Us { pid: 10, session: 1, elevated: false, token: None, windows: r"C:\Windows".into() };
        let ok = || Facts { pid: 20, session: Some(1), our_user: true, critical: false, path: Some(Path::new(r"C:\Apps\x.exe")) };
        assert!(!protected(&ok(), &us));
        for refused in [
            Facts { pid: 10, ..ok() },
            Facts { session: Some(0), ..ok() },
            Facts { session: None, ..ok() },
            Facts { our_user: false, ..ok() },
            Facts { critical: true, ..ok() },
            Facts { path: None, ..ok() },
            Facts { path: Some(Path::new(r"c:\WINDOWS\System32\x.exe")), ..ok() },
        ] {
            assert!(protected(&refused, &us));
        }
        assert!(!protected(&Facts { path: Some(Path::new(r"C:\WindowsFake\x.exe")), ..ok() }, &us));
        assert!(!inside(Path::new(r"C:\x.exe"), Path::new("")));
    }

    #[test]
    fn lists_ourselves_and_windows() {
        let list = Lister::default().list();
        let own = list.iter().find(|p| p.ids.iter().any(|i| i.pid == std::process::id())).unwrap();
        assert_eq!(own.section, Section::Windows);
        // PROCESS_MEMORY_COUNTERS_EX2, which the crate does not have.
        #[repr(C)]
        struct Counters {
            base: PROCESS_MEMORY_COUNTERS,
            private_usage: usize,
            private_working_set: usize,
            shared_commit: u64,
        }
        let mut counters: Counters = unsafe { std::mem::zeroed() };
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size_of::<Counters>() as u32) }.unwrap();
        // Other tests allocate at the same time.
        assert!(own.memory.abs_diff(counters.private_working_set as u64) < 16 << 20, "{} {}", own.memory, counters.private_working_set);
        for name in ["csrss", "services"] {
            let found: Vec<_> = list.iter().filter(|p| p.name.eq_ignore_ascii_case(name)).collect();
            assert!(!found.is_empty() && found.iter().all(|p| p.section == Section::Windows), "{name}");
        }
        assert!(running().contains(&"csrss.exe".to_string()));
    }

    #[test]
    fn reads_details_of_a_windows_program() {
        let details = details(&us().windows.join("explorer.exe"), 32);
        assert!(details.name.is_some());
        let ((w, h), pixels) = details.icon.unwrap();
        assert_eq!(pixels.len(), (w * h) as usize);
    }

    #[test]
    #[ignore = "the child of `closes_only_what_it_may`"]
    fn helper_sleeps() {
        std::thread::sleep(Duration::from_secs(20));
    }

    /// Ends the child however the test goes.
    struct Helper(Child);

    impl Drop for Helper {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn closes_only_what_it_may() {
        let exe = std::env::current_exe().unwrap();
        let folder = exe.parent().unwrap();
        let own = Id { pid: std::process::id(), started: started(unsafe { GetCurrentProcess() }).unwrap() };
        let refused = Closed { refused: 1, ..Default::default() };
        assert_eq!(close(&[own], Way::Ask, Some(folder)), refused);
        assert_eq!(close(&[own], Way::Force, Some(folder)), refused);

        let args = ["--ignored", "--exact", "procs::tests::helper_sleeps"];
        let mut child = Helper(Command::new(&exe).args(args).stdout(Stdio::null()).spawn().unwrap());
        let id = Id { pid: child.0.id(), started: started(*open(child.0.id(), PROCESS_QUERY_LIMITED_INFORMATION).unwrap()).unwrap() };
        let list = Lister::default().list();
        let program = list.iter().find(|p| p.ids.contains(&id)).unwrap();
        assert_eq!(program.section, Section::Background);
        // Us and the child run the same file, on different sides.
        assert!(program.key.ends_with(".exe") && list.iter().any(|p| p.key == format!("{}|windows", program.key)));

        assert_eq!(close(&[Id { started: id.started + 1, ..id }], Way::Force, Some(folder)), Closed { gone: 1, ..Default::default() });
        assert_eq!(close(&[id], Way::Force, Some(&folder.join("elsewhere"))), refused);
        // It has no window to ask.
        assert_eq!(close(&[id], Way::Ask, Some(folder)), refused);
        assert!(child.0.try_wait().unwrap().is_none());

        assert_eq!(close(&[id], Way::Force, Some(folder)), Closed { done: 1, ..Default::default() });
        assert_eq!(child.0.wait().unwrap().code(), Some(1));
        assert_eq!(close(&[id], Way::Force, Some(folder)), Closed { gone: 1, ..Default::default() });
    }

    #[test]
    #[ignore = "prints how long listing takes here"]
    fn time_of_list() {
        let mut lister = Lister::default();
        for call in 0..6 {
            let at = Instant::now();
            let list = lister.list();
            let ids: usize = list.iter().map(|p| p.ids.len()).sum();
            eprintln!("call {call}: {:?}, {ids} processes, {} programs, {} elevated", at.elapsed(), list.len(), list.iter().filter(|p| p.elevated).count());
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
