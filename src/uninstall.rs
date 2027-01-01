//! Installed apps, their uninstallers and what they leave behind. Only exact, cautious matches are ever offered for
//! removal, and only after the app's entry is gone: folders go to the Recycle Bin and keys are saved to a file first.
use crate::{
    startup::{self, Hive},
    sys::wide,
};
use std::{
    collections::HashSet,
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf, Prefix},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*, SystemInformation::GetSystemDirectoryW, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

/// Where to look. `Places::real` does not exist in tests.
#[derive(Clone)]
pub struct Places {
    pub user: Hive,
    pub machine: Hive,
    /// Where apps keep their data: the AppData folders and ProgramData.
    pub data: Vec<PathBuf>,
    /// The start menu of the user and of everyone.
    pub menus: Vec<PathBuf>,
    /// The user's own folder. Inside it only what is under `data` can go.
    pub profile: PathBuf,
    /// Never these, nor anything that holds them.
    pub shared: Vec<PathBuf>,
    /// Nor anything inside these.
    pub closed: Vec<PathBuf>,
    /// Nothing outside this folder, for the one that stands for the PC.
    pub only: Option<PathBuf>,
    /// Whether to ask Windows for the Store apps.
    pub packages: bool,
}

#[cfg(not(test))]
impl Places {
    /// The places of this PC.
    pub fn real() -> Option<Self> {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};
        let folder = |id: &windows::core::GUID| unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let path = PathBuf::from(OsString::from_wide(p.as_wide()));
            CoTaskMemFree(Some(p.0 as *const _));
            Some(path)
        };
        let (local, roaming, everyone) = (folder(&FOLDERID_LocalAppData)?, folder(&FOLDERID_RoamingAppData)?, folder(&FOLDERID_ProgramData)?);
        let profile = folder(&FOLDERID_Profile)?;
        let data = vec![local.clone(), roaming.clone(), folder(&FOLDERID_LocalAppDataLow)?, everyone.clone(), local.join("Programs")];
        let windows = folder(&FOLDERID_Windows)?;
        let mut closed = vec![windows, local.join("Temp"), local.join("Packages")];
        closed.extend([&local, &roaming, &everyone].map(|d| d.join("Microsoft")));
        closed.extend([&FOLDERID_ProgramFilesCommonX64, &FOLDERID_ProgramFilesCommonX86].into_iter().filter_map(folder));
        let mut shared = data.clone();
        shared.push(profile.clone());
        let others = [&FOLDERID_ProgramFilesX64, &FOLDERID_ProgramFilesX86, &FOLDERID_Desktop, &FOLDERID_PublicDesktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos, &FOLDERID_Public];
        shared.extend(others.into_iter().filter_map(folder));
        closed.extend(folder(&FOLDERID_ProgramFilesX64).map(|p| p.join("WindowsApps")));
        // Other people's folders.
        let users = profile.parent().and_then(|p| fs::read_dir(p).ok());
        closed.extend(users.into_iter().flatten().flatten().map(|e| e.path()).filter(|p| *p != profile && !everyone.starts_with(p)));
        Some(Self {
            user: Hive { key: HKEY_CURRENT_USER, under: String::new() },
            machine: Hive { key: HKEY_LOCAL_MACHINE, under: String::new() },
            menus: vec![folder(&FOLDERID_Programs)?, folder(&FOLDERID_CommonPrograms)?],
            data,
            profile,
            shared,
            closed,
            only: None,
            packages: true,
        })
    }
}

impl Places {
    /// A folder that stands for the PC, and a private registry inside.
    pub fn inside(dir: &Path, registry: &Hive) -> Self {
        let profile = dir.join("profile");
        let appdata = profile.join("AppData");
        let data: Vec<PathBuf> = vec![appdata.join("Local"), appdata.join("Roaming"), appdata.join("LocalLow"), dir.join("ProgramData"), appdata.join("Local").join("Programs")];
        let mut shared = data.clone();
        shared.extend([profile.clone(), dir.to_path_buf(), dir.join("Program Files")]);
        Self {
            user: registry.clone(),
            machine: Hive { key: registry.key, under: "Machine".into() },
            menus: vec![dir.join("menu"), dir.join("menu-everyone")],
            data,
            profile,
            shared,
            closed: vec![dir.join("Windows"), dir.join("Program Files").join("Common Files")],
            only: Some(dir.into()),
            packages: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    User,
    Machine,
    Machine32,
    /// A Store app.
    Package,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Installed {
    pub source: Source,
    /// Name of the registry key, or full name of the package.
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// Bytes, as the app declares them; 0 if it does not.
    pub size: u64,
    /// "YYYYMMDD", or empty.
    pub date: String,
    /// The day it was last opened from Windows, written the same way; empty if there is no record.
    pub opened: String,
    pub icon: Option<PathBuf>,
    /// The uninstall command; empty for a Store app.
    pub command: String,
    pub folder: Option<PathBuf>,
    /// Windows' own list does not show it.
    pub hidden: bool,
}

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

fn at(places: &Places, source: Source) -> Option<(&Hive, &'static str)> {
    match source {
        Source::User => Some((&places.user, UNINSTALL)),
        Source::Machine => Some((&places.machine, UNINSTALL)),
        Source::Machine32 => Some((&places.machine, UNINSTALL32)),
        Source::Package => None,
    }
}

/// Every registry entry, the hidden ones too: their folders are in use as well.
pub fn entries(places: &Places) -> Vec<Installed> {
    let mut all = Vec::new();
    for source in [Source::Machine, Source::Machine32, Source::User] {
        let Some((hive, path)) = at(places, source) else { continue };
        for key in hive.open(path).map(|k| k.subkeys()).unwrap_or_default() {
            let Some(open) = hive.open(&format!("{path}\\{key}")) else { continue };
            let string = |name: &str| open.value(name).filter(|(kind, _)| *kind == REG_SZ || *kind == REG_EXPAND_SZ).map(|(_, v)| startup::text(&v).trim().to_string()).unwrap_or_default();
            let number = |name: &str| open.value(name).filter(|(kind, _)| *kind == REG_DWORD).and_then(|(_, v)| Some(u32::from_le_bytes(v.try_into().ok()?))).unwrap_or(0);
            let (name, command) = (string("DisplayName"), string("UninstallString"));
            let release = string("ReleaseType").to_lowercase();
            let update = ["update", "hotfix", "security update"].iter().any(|w| release.contains(w));
            let folder = startup::expand(string("InstallLocation").trim_matches('"'));
            all.push(Installed {
                source,
                hidden: name.is_empty() || command.is_empty() || number("SystemComponent") == 1 || !string("ParentKeyName").is_empty() || update,
                publisher: string("Publisher"),
                version: string("DisplayVersion"),
                size: u64::from(number("EstimatedSize")) * 1024,
                date: Some(string("InstallDate")).filter(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit())).unwrap_or_default(),
                opened: String::new(),
                icon: icon_file(&string("DisplayIcon")),
                folder: (!folder.is_empty()).then(|| folder.into()),
                key,
                name,
                command,
            });
        }
    }
    all
}

/// What Windows' own list would show, sorted by name.
pub fn installed(places: &Places) -> Vec<Installed> {
    let mut seen = HashSet::new();
    let mut all: Vec<Installed> = entries(places).into_iter().filter(|a| !a.hidden && seen.insert((a.name.to_lowercase(), a.version.clone()))).collect();
    if places.packages {
        crate::sys::log_err("list Store apps", packages(&mut all));
    }
    let record = record(&places.user);
    for app in &mut all {
        app.opened = last_opened(app, places, &record).and_then(local_day).unwrap_or_default();
    }
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}

/// Where Explorer writes what the user opens from it, Start or the taskbar: programs, and shortcuts.
const OPENED: [&str; 2] = ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"];

/// What was opened, in lower case, and when. Windows hides the names by moving each letter 13 places.
fn record(user: &Hive) -> Vec<(String, i64)> {
    let mut folders = std::collections::HashMap::new();
    let mut out = vec![];
    for id in OPENED {
        let values = user.open(&format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{id}\Count")).map(|k| k.values()).unwrap_or_default();
        for (name, _, data) in values {
            let Some(time) = data.get(60..68).and_then(|t| Some(i64::from_le_bytes(t.try_into().ok()?))).filter(|t| *t > 0) else { continue };
            let turn = |c: char, a: u8| ((c as u8 - a + 13) % 26 + a) as char;
            let name: String = name.chars().map(|c| match c { 'a'..='z' => turn(c, b'a'), 'A'..='Z' => turn(c, b'A'), _ => c }).collect();
            // `{ID of a folder}\rest`.
            let name = match name.split_once('\\') {
                Some((id, rest)) if id.starts_with('{') => match folders.entry(id.to_string()).or_insert_with(|| known_folder(id)) {
                    Some(folder) => format!("{folder}\\{rest}"),
                    None => name,
                },
                _ => name,
            };
            out.push((name.to_lowercase(), time));
        }
    }
    out
}

fn known_folder(id: &str) -> Option<String> {
    unsafe {
        let id = CLSIDFromString(PCWSTR(wide(id).as_ptr())).ok()?;
        let path = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const _));
        text
    }
}

/// The last time something of the app was opened: a program in its folder, a shortcut with its name, or the Store app.
fn last_opened(app: &Installed, places: &Places, record: &[(String, i64)]) -> Option<i64> {
    let newest = |is: &dyn Fn(&str) -> bool| record.iter().filter(|(name, _)| is(name)).map(|r| r.1).max();
    if app.source == Source::Package {
        // "Name_1.0_x64__publisher" is opened as "Name_publisher!App".
        let (name, publisher) = (app.key.split('_').next()?, app.key.rsplit('_').next()?);
        let family = format!("{name}_{publisher}!").to_lowercase();
        return newest(&|n| n.starts_with(&family));
    }
    let uninstaller = command_line(&app.command).map(|(p, _)| p);
    let own = |dir: &Path| {
        let dir = steps(dir)?;
        let taken = |list: &[PathBuf]| list.iter().filter_map(|p| steps(p)).any(|p| p.starts_with(&dir));
        let foreign = places.closed.iter().filter_map(|p| steps(p)).any(|p| dir.starts_with(&p));
        (dir.len() > 1 && !foreign && !taken(&places.shared) && !taken(&places.closed)).then(|| format!("{}\\", dir.join("\\").replacen('\\', ":\\", 1)))
    };
    let parent = |p: &Option<PathBuf>| own(p.as_deref()?.parent()?);
    let folders: Vec<String> = [app.folder.as_deref().and_then(own), parent(&app.icon), parent(&uninstaller)].into_iter().flatten().collect();
    let (link, uninstaller) = (format!("\\{}.lnk", app.name.to_lowercase()), uninstaller.map(|p| p.to_string_lossy().to_lowercase()));
    newest(&|n| n.ends_with(&link) || Some(n) != uninstaller.as_deref() && folders.iter().any(|f| n.starts_with(f)))
}

/// The file of a `DisplayIcon` such as `"C:\App\app.exe",0`. A network one is not read.
fn icon_file(value: &str) -> Option<PathBuf> {
    let value = startup::expand(value);
    let value = match value.rsplit_once(',') {
        Some((file, index)) if index.trim().parse::<i32>().is_ok() => file,
        _ => &value,
    };
    let value = value.trim().trim_matches('"');
    (!value.is_empty() && !value.starts_with(r"\\")).then(|| value.into())
}

/// The Store apps of the current user.
fn packages(all: &mut Vec<Installed>) -> windows::core::Result<()> {
    use windows::{ApplicationModel::PackageSignatureKind, Management::Deployment::PackageManager};
    unsafe {
        // Already initialized another way is fine too.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    for package in PackageManager::new()?.FindPackagesByUserSecurityId(&Default::default())? {
        // One broken package must not hide the rest.
        let one = || -> windows::core::Result<Option<Installed>> {
            if package.IsFramework()? || package.IsResourcePackage()? || package.IsBundle()? || package.IsOptional()? || package.SignatureKind()? == PackageSignatureKind::System {
                return Ok(None);
            }
            let id = package.Id()?;
            let shown = package.DisplayName().map(|n| n.to_string_lossy()).unwrap_or_default();
            let name = if shown.is_empty() || shown.starts_with("ms-resource:") { id.Name()?.to_string_lossy() } else { shown };
            let version = id.Version()?;
            Ok(Some(Installed {
                source: Source::Package,
                key: id.FullName()?.to_string_lossy(),
                name,
                publisher: package.PublisherDisplayName().map(|n| n.to_string_lossy()).unwrap_or_default(),
                version: format!("{}.{}.{}.{}", version.Major, version.Minor, version.Build, version.Revision),
                size: 0,
                date: package.InstalledDate().ok().and_then(|d| date_of(d.universal_time)).unwrap_or_default(),
                opened: String::new(),
                icon: None,
                command: String::new(),
                folder: None,
                hidden: false,
            }))
        };
        match one() {
            Ok(app) => all.extend(app),
            Err(e) => crate::sys::log_err::<(), _>("read a Store app", Err(e)),
        }
    }
    Ok(())
}

/// The same as `date_of`, for the clock of this PC.
fn local_day(time: i64) -> Option<String> {
    let file = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let mut local = FILETIME::default();
    unsafe { windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime(&file, &mut local) }.ok()?;
    date_of((i64::from(local.dwHighDateTime) << 32) | i64::from(local.dwLowDateTime))
}

/// "YYYYMMDD" of a time as Windows counts it.
fn date_of(time: i64) -> Option<String> {
    let file = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let mut day = SYSTEMTIME::default();
    unsafe { windows::Win32::System::Time::FileTimeToSystemTime(&file, &mut day) }.ok()?;
    Some(format!("{:04}{:02}{:02}", day.wYear, day.wMonth, day.wDay))
}

/// Whether its entry is still in the registry.
pub fn still_there(places: &Places, app: &Installed) -> bool {
    at(places, app.source).is_some_and(|(hive, path)| hive.open(&format!("{path}\\{}", app.key)).is_some_and(|k| k.value("UninstallString").is_some()))
}

/// The program and the arguments of an uninstall command. None if the program is not there.
pub fn command_line(command: &str) -> Option<(PathBuf, String)> {
    let command = startup::expand(command);
    let command = command.trim();
    let (program, rest) = if let Some(quoted) = command.strip_prefix('"') {
        let (program, rest) = quoted.split_once('"')?;
        (find(program)?, rest)
    } else {
        // Unquoted with spaces: the longest start that is a file.
        let ends: Vec<usize> = command.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).chain([command.len()]).collect();
        ends.into_iter().rev().find_map(|end| Some((find(command[..end].trim_end())?, &command[end..])))?
    };
    let mut args = rest.trim().to_string();
    // "/I{code}" opens the maintenance window of an MSI; "/X{code}" is the uninstall that was asked for.
    let msi = program.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("msiexec"));
    if msi && args.get(..2).is_some_and(|a| a.eq_ignore_ascii_case("/i")) && args[2..].trim_start().starts_with('{') {
        args = format!("/X{}", args[2..].trim_start());
    }
    Some((program, args))
}

/// A bare name is looked for among Windows' own programs first.
fn find(program: &str) -> Option<PathBuf> {
    if !program.is_empty() && !program.contains(['\\', '/', ':']) {
        let mut system = [0u16; 260];
        let len = unsafe { GetSystemDirectoryW(Some(&mut system)) } as usize;
        let system = PathBuf::from(String::from_utf16_lossy(&system[..len.min(260)]));
        if let Some(found) = [system.join(program), system.join(format!("{program}.exe"))].into_iter().find(|p| p.is_file()) {
            return Some(found);
        }
    }
    startup::existing(program)
}

/// Runs the app's own uninstaller, or has Windows remove a Store app, and waits. For a thread of its own.
pub fn uninstall(app: &Installed) -> io::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, if app.source == Source::Package { COINIT_MULTITHREADED } else { COINIT_APARTMENTTHREADED });
    }
    if app.source == Source::Package {
        return remove_package(&app.key);
    }
    let (program, args) = command_line(&app.command).ok_or(io::ErrorKind::NotFound)?;
    let file = wide(&program.to_string_lossy());
    let args = wide(&args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: if cfg!(test) { SW_HIDE.0 } else { SW_SHOWNORMAL.0 },
        ..Default::default()
    };
    unsafe {
        // Saying no to the administrator question is the user's answer, told apart from a real failure.
        ShellExecuteExW(&mut info).map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { io::ErrorKind::PermissionDenied.into() } else { io::Error::other(e) })?;
        if !info.hProcess.is_invalid() {
            WaitForSingleObject(info.hProcess, INFINITE);
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

fn remove_package(full: &str) -> io::Result<()> {
    use windows::Management::Deployment::PackageManager;
    let done = PackageManager::new().and_then(|m| m.RemovePackageAsync(&full.into())).and_then(|op| op.join());
    let done = done.and_then(|r| r.ExtendedErrorCode()?.ok());
    done.map_err(io::Error::other)
}

// ---- what is left behind ---------------------------------------------------

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Left {
    Folder(PathBuf),
    /// A start menu shortcut to something that is gone.
    Shortcut(PathBuf),
    /// A key of the user, such as `Software\Publisher\App`.
    Key(String),
    /// A key of the whole computer: only shown.
    MachineKey(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Leftover {
    pub what: Left,
    /// Bytes, for a folder or a shortcut.
    pub size: u64,
}

impl Leftover {
    pub fn offered(&self) -> bool {
        !matches!(self.what, Left::MachineKey(_))
    }
}

/// Names that are nobody's own.
const COMMON: [&str; 14] = ["microsoft", "windows", "classes", "policies", "wow6432node", "clients", "registeredapplications", "temp", "programs", "packages", "common files", "package cache", "google", "intel"];

/// A name that can be a folder or a key of one app only.
fn own_name(name: &str) -> bool {
    name.chars().count() >= 3 && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '~', '\0']) && !name.ends_with(['.', ' ']) && !COMMON.contains(&name.to_lowercase().as_str())
}

/// The steps of a full local path in lower case; None for anything that could mean another place than it says.
fn steps(path: &Path) -> Option<Vec<String>> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return None };
    let Prefix::Disk(disk) = prefix.kind() else { return None };
    if parts.next() != Some(Component::RootDir) {
        return None;
    }
    let mut out = vec![(disk as char).to_ascii_lowercase().to_string()];
    for part in parts {
        let Component::Normal(name) = part else { return None };
        let name = name.to_str()?;
        // "~" may be a short name of another folder, and Windows drops a final dot or space.
        if name.contains(['~', ':']) || name.ends_with(['.', ' ']) {
            return None;
        }
        out.push(name.to_lowercase());
    }
    Some(out)
}

/// Whether a path is the app's own: not shared, not above anything shared, and not used by another one.
fn owned(path: &Path, app: &Installed, places: &Places, others: &[&Installed]) -> bool {
    let Some(it) = steps(path) else { return false };
    let all = |list: &[PathBuf]| list.iter().filter_map(|p| steps(p)).collect::<Vec<_>>();
    let (shared, closed, data) = (all(&places.shared), all(&places.closed), all(&places.data));
    let holds_shared = |p: &[String]| shared.iter().chain(&closed).any(|s| s.starts_with(p));
    let profile = steps(&places.profile);
    // A drive is one step; right below it only a folder with the app's own name.
    if it.len() < 2 || it.len() == 2 && it[1] != app.name.to_lowercase() {
        return false;
    }
    if holds_shared(&it) || closed.iter().any(|c| it.starts_with(c)) {
        return false;
    }
    if profile.is_some_and(|p| it.starts_with(&p)) && !data.iter().any(|d| it.len() > d.len() && it.starts_with(d)) {
        return false;
    }
    if places.only.as_deref().is_some_and(|o| steps(o).is_none_or(|o| !it.starts_with(&o))) {
        return false;
    }
    others.iter().all(|o| {
        let program = command_line(&o.command).map(|(p, _)| p);
        // Its files may not be inside, and it may not live around this one, unless it claims a shared folder.
        let around = o.folder.as_deref().and_then(steps).is_some_and(|f| it.starts_with(&f) && !holds_shared(&f));
        !around && [o.folder.as_ref(), o.icon.as_ref(), program.as_ref()].into_iter().flatten().filter_map(|p| steps(p)).all(|p| !p.starts_with(&it))
    })
}

const REPARSE: u32 = 0x400;

/// A folder that is there, reached without any link or junction.
fn real_folder(path: &Path) -> bool {
    path.is_dir() && path.ancestors().filter(|p| p.parent().is_some()).all(|p| p.symlink_metadata().is_ok_and(|m| m.file_attributes() & REPARSE == 0))
}

fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?, e)))
        .filter(|(m, _)| m.file_attributes() & REPARSE == 0)
        .map(|(m, e)| if m.is_dir() { folder_size(&e.path()) } else { m.len() })
        .sum()
}

/// Whether something inside is named after another app, as in a publisher's folder.
fn holds_another(names: impl IntoIterator<Item = String>, others: &[&Installed]) -> bool {
    names.into_iter().any(|n| others.iter().any(|o| o.name.eq_ignore_ascii_case(&n)))
}

fn shortcuts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.file_attributes() & REPARSE != 0 {
            continue;
        }
        let path = entry.path();
        if meta.is_dir() {
            shortcuts(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            out.push(path);
        }
    }
}

/// What an uninstalled app left, looked at and not touched. `others` is every entry that remains (`entries`).
pub fn leftovers_of(app: &Installed, places: &Places, others: &[Installed]) -> Vec<Leftover> {
    let others: Vec<&Installed> = others.iter().filter(|o| (o.source, &o.key) != (app.source, &app.key)).collect();
    // Still there under another key, as after an update: nothing of it is a leftover.
    if app.source == Source::Package || others.iter().any(|o| o.name.eq_ignore_ascii_case(&app.name)) || app.name.eq_ignore_ascii_case("RustyManager") {
        return Vec::new();
    }
    let (name, publisher) = (app.name.as_str(), app.publisher.as_str());
    let publishers = |n: &str| others.iter().any(|o| o.publisher.eq_ignore_ascii_case(n));
    let inner = |dir: &Path| fs::read_dir(dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()).unwrap_or_default();

    let mut folders = Vec::new();
    // Named after the publisher and not the app, it is only the app's if nothing else is in it.
    let publisher_folder = |f: &Path| {
        let leaf = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        !leaf.eq_ignore_ascii_case(name) && (publishers(&leaf) || leaf.eq_ignore_ascii_case(publisher) && fs::read_dir(f).is_ok_and(|r| r.flatten().any(|e| e.path().is_dir())))
    };
    folders.extend(app.folder.clone().filter(|f| !publisher_folder(f)));
    if own_name(name) {
        for base in &places.data {
            if !publishers(name) {
                folders.push(base.join(name));
            }
            if own_name(publisher) {
                folders.push(base.join(publisher).join(name));
            }
        }
    }
    let mut seen = HashSet::new();
    folders.retain(|f| owned(f, app, places, &others) && real_folder(f) && !holds_another(inner(f), &others) && steps(f).is_some_and(|s| seen.insert(s)));
    // One inside another goes with it.
    let inside: Vec<Vec<String>> = folders.iter().filter_map(|f| steps(f)).collect();
    folders.retain(|f| steps(f).is_some_and(|s| !inside.iter().any(|o| s != *o && s.starts_with(o))));
    let mut out: Vec<Leftover> = folders.into_iter().map(|f| Leftover { size: folder_size(&f), what: Left::Folder(f) }).collect();

    if let Some(home) = app.folder.as_deref().filter(|f| owned(f, app, places, &others)).and_then(steps) {
        let mut links = Vec::new();
        places.menus.iter().for_each(|m| shortcuts(m, &mut links));
        for link in links {
            if startup::target(&link).is_some_and(|t| !t.exists() && steps(&t).is_some_and(|t| t.starts_with(&home))) {
                out.push(Leftover { size: link.metadata().map_or(0, |m| m.len()), what: Left::Shortcut(link) });
            }
        }
    }

    if own_name(name) {
        let mut keys = Vec::new();
        if !publishers(name) {
            keys.push(format!("Software\\{name}"));
        }
        if own_name(publisher) {
            keys.push(format!("Software\\{publisher}\\{name}"));
        }
        for (hive, prefix, user) in [(&places.user, "Software", true), (&places.machine, "Software", false), (&places.machine, r"Software\WOW6432Node", false)] {
            for key in &keys {
                let key = key.replacen("Software", prefix, 1);
                if let Some(open) = hive.open(&key)
                    && !holds_another(open.subkeys(), &others)
                {
                    out.push(Leftover { size: 0, what: if user { Left::Key(key) } else { Left::MachineKey(key) } });
                }
            }
        }
    }
    out
}

/// Where removed folders and shortcuts go.
#[derive(Clone)]
pub enum Bin {
    /// Windows' Recycle Bin. Never used in tests.
    Real,
    /// A folder that stands for it.
    Folder(PathBuf),
}

impl Bin {
    fn take(&self, path: &Path) -> io::Result<()> {
        match self {
            #[cfg(not(test))]
            Self::Real => {
                let size = if path.is_dir() { folder_size(path) } else { path.metadata()?.len() };
                if crate::files::recycle_in_windows(path, size) { Ok(()) } else { Err(io::Error::other("the Recycle Bin did not take it")) }
            }
            #[cfg(test)]
            Self::Real => Err(io::ErrorKind::Unsupported.into()),
            Self::Folder(dir) => {
                fs::create_dir_all(dir)?;
                let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy();
                let free = (0..).map(|n| dir.join(format!("{n}-{name}"))).find(|p| !p.exists()).ok_or(io::ErrorKind::AlreadyExists)?;
                fs::rename(path, free)
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Removed {
    pub done: usize,
    pub failed: usize,
}

/// Removes those of `chosen` that are still leftovers when looked at again.
pub fn remove(app: &Installed, places: &Places, chosen: &[Left], bin: &Bin, backups: &Path) -> Removed {
    let mut out = Removed::default();
    let still = leftovers_of(app, places, &entries(places));
    for what in chosen {
        let allowed = !still_there(places, app) && still.iter().any(|l| l.what == *what && l.offered());
        let done = match what {
            _ if !allowed => Err(io::Error::other("no longer a leftover")),
            Left::Folder(path) | Left::Shortcut(path) => bin.take(path),
            Left::Key(key) => save_and_delete(&places.user, key, backups),
            Left::MachineKey(_) => Err(io::ErrorKind::Unsupported.into()),
        };
        match done {
            Ok(()) => out.done += 1,
            Err(e) => {
                out.failed += 1;
                crate::sys::log_err::<(), _>(&format!("remove {what:?}"), Err(e));
            }
        }
    }
    out
}

/// Writes the key and all under it to a .reg file, and only then deletes it.
fn save_and_delete(hive: &Hive, key: &str, backups: &Path) -> io::Result<()> {
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n");
    export(hive, key, &mut text)?;
    fs::create_dir_all(backups)?;
    let leaf = key.rsplit('\\').next().unwrap_or(key);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let bytes: Vec<u8> = [0xFEFF].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let mut file = (0..100).find_map(|n| fs::File::create_new(backups.join(format!("{stamp}-{n}-{leaf}.reg"))).ok()).ok_or(io::ErrorKind::AlreadyExists)?;
    io::Write::write_all(&mut file, &bytes)?;
    file.sync_all()?;
    startup::check(unsafe { RegDeleteTreeW(hive.key, PCWSTR(hive.path(key).as_ptr())) })
}

/// Fails on anything it could not write down whole, so that it is not deleted.
fn export(hive: &Hive, key: &str, out: &mut String) -> io::Result<()> {
    let mut handle = HKEY::default();
    // A registry link is opened itself, not what it points to.
    startup::check(unsafe { RegOpenKeyExW(hive.key, PCWSTR(hive.path(key).as_ptr()), Some(REG_OPTION_OPEN_LINK.0), KEY_READ, &mut handle) })?;
    let open = startup::Key(handle);
    let (mut subkeys, mut values) = (0, 0);
    startup::check(unsafe { RegQueryInfoKeyW(open.0, None, None, None, Some(&mut subkeys), None, None, Some(&mut values), None, None, None, None) })?;
    let (names, data) = (open.subkeys(), open.values());
    if names.len() != subkeys as usize || data.len() != values as usize || key.contains(['\r', '\n']) {
        return Err(io::Error::other("the key could not be read whole"));
    }
    out.push_str(&format!("\r\n[HKEY_CURRENT_USER\\{key}]\r\n"));
    for (name, kind, value) in data {
        if kind == REG_LINK || name.contains(['\r', '\n']) {
            return Err(io::Error::other("a value cannot be saved"));
        }
        let name = if name.is_empty() { "@".to_string() } else { format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")) };
        let bytes: Vec<String> = value.iter().map(|b| format!("{b:02x}")).collect();
        out.push_str(&format!("{name}=hex({:x}):{}\r\n", kind.0, bytes.join(",")));
    }
    names.iter().try_for_each(|n| export(hive, &format!("{key}\\{n}"), out))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sys::test_dir;
    use windows::core::Interface;

    /// A folder for the PC, with a registry file of its own that is never mounted in the visible one.
    pub(crate) struct Fake {
        pub places: Places,
        pub dir: PathBuf,
    }

    impl Fake {
        pub fn new(name: &str) -> Self {
            let dir = test_dir(name);
            let file = wide(dir.join("hive.dat").to_str().unwrap());
            let mut key = HKEY::default();
            startup::check(unsafe { RegLoadAppKeyW(PCWSTR(file.as_ptr()), &mut key, KEY_ALL_ACCESS.0, 0, None) }).unwrap();
            let places = Places::inside(&dir, &Hive { key, under: "User".into() });
            Self { places, dir }
        }
        /// An entry of the user's in the list of installed apps.
        pub fn app(&self, key: &str, values: &[(&str, &str)]) {
            for (name, value) in values {
                put(&self.places.user, &format!("{UNINSTALL}\\{key}"), name, value);
            }
        }
        pub fn forget(&self, key: &str) {
            startup::check(unsafe { RegDeleteTreeW(self.places.user.key, PCWSTR(self.places.user.path(&format!("{UNINSTALL}\\{key}")).as_ptr())) }).unwrap();
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            drop(startup::Key(self.places.user.key));
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn put(hive: &Hive, sub: &str, name: &str, value: &str) {
        let data: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
        hive.create(sub).unwrap().put(name, REG_SZ, &data).unwrap();
    }

    fn folder(path: &Path) -> PathBuf {
        fs::create_dir_all(path).unwrap();
        fs::write(path.join("a.txt"), "12345").unwrap();
        path.to_path_buf()
    }

    fn shortcut(link: &Path, aim: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            {
                let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                shell.SetPath(PCWSTR(wide(aim.to_str().unwrap()).as_ptr())).unwrap();
                shell.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(link.to_str().unwrap()).as_ptr()), true).unwrap();
            }
            if com.is_ok() {
                CoUninitialize();
            }
        }
    }

    #[test]
    fn uninstall_commands() {
        let dir = test_dir("uninstall-commands");
        fs::create_dir(dir.join("Some App")).unwrap();
        let exe = dir.join("Some App").join("unins 000.exe");
        fs::write(&exe, "x").unwrap();
        let path = exe.to_str().unwrap();
        for (command, args) in [(format!("\"{path}\" /x \"a b\""), "/x \"a b\""), (format!("{path} /log C:\\some file.log"), "/log C:\\some file.log"), (path.to_string(), "")] {
            assert_eq!(command_line(&command), Some((exe.clone(), args.to_string())), "{command}");
        }
        for (command, args) in [("MsiExec.exe /I{0000-AB}", "/X{0000-AB}"), ("msiexec /i {0000-AB}", "/X{0000-AB}"), ("MsiExec.exe /X{0000-AB}", "/X{0000-AB}"), ("cmd /c exit", "/c exit")] {
            let (program, got) = command_line(command).unwrap();
            assert!(program.is_absolute() && got == args, "{command}: {program:?} {got}");
        }
        for command in ["", "\"", "no-such-program-here /x", &format!("\"{path}.no\""), "..\\x.exe"] {
            assert_eq!(command_line(command), None, "{command}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn when_each_app_was_last_opened() {
        let fake = Fake::new("last-opened");
        let day = |n: i64| 134_000_000_000_000_000 + n * 864_000_000_000;
        let rot = |s: &str| s.chars().map(|c| match c { 'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char, 'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char, _ => c }).collect::<String>();
        let opened = |list: usize, name: &str, time: i64| {
            let mut data = vec![0; 72];
            data[60..68].copy_from_slice(&time.to_le_bytes());
            let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{}\Count", OPENED[list]);
            fake.places.user.create(&key).unwrap().put(&rot(name), REG_BINARY, &data).unwrap();
        };
        let at = |rel: &str| fake.dir.join(rel);
        let text = |rel: &str| at(rel).to_str().unwrap().to_string();
        let own = folder(&at(r"Program Files\Editor"));
        fs::write(own.join("unins.exe"), "x").unwrap();
        opened(0, &text(r"Program Files\EDITOR\bin\edit.exe"), day(1));
        opened(0, &text(r"Program Files\Editor\unins.exe"), day(9));
        opened(0, &text(r"Program Files\Editor 2\edit.exe"), day(8));
        opened(1, r"{no such folder}\Player.lnk", day(3));
        opened(0, "Sample.Notes_abc!App", day(4));
        opened(0, "UEME_CTLSESSION", 0);
        let record = record(&fake.places.user);
        let of = |app: &Installed| last_opened(app, &fake.places, &record);
        let editor = Installed { command: format!("\"{}\"", text(r"Program Files\Editor\unins.exe")), ..app("Editor", "", None) };
        assert_eq!(of(&editor), Some(day(1)), "by the folder of its uninstaller, which does not count itself");
        assert_eq!(of(&app("Editor", "", Some(own))), Some(day(9)), "by its own folder");
        assert_eq!(of(&app("Player", "", None)), Some(day(3)), "by its shortcut");
        assert_eq!(of(&Installed { source: Source::Package, key: "Sample.Notes_1.0_x64__abc".into(), ..app("Notes", "", None) }), Some(day(4)));
        assert_eq!(of(&app("Other", "", Some(at("Program Files")))), None, "a shared folder says nothing");
        fake.app("e", &[("DisplayName", "Player"), ("UninstallString", "u.exe")]);
        assert_eq!(installed(&fake.places)[0].opened, local_day(day(3)).unwrap());
    }

    #[test]
    fn the_list_is_the_one_of_windows() {
        let fake = Fake::new("uninstall-list");
        fake.app("good", &[("DisplayName", "beta"), ("UninstallString", "u.exe"), ("Publisher", "Sample"), ("DisplayVersion", "2.0"), ("InstallDate", "20260131"), ("DisplayIcon", "\"C:\\Sample\\a.exe\",-3"), ("InstallLocation", "\"C:\\Sample\"")]);
        put(&fake.places.machine, &format!("{UNINSTALL}\\one"), "DisplayName", "Alpha");
        put(&fake.places.machine, &format!("{UNINSTALL}\\one"), "UninstallString", "u.exe");
        put(&fake.places.machine, &format!("{UNINSTALL32}\\one"), "DisplayName", "Alpha");
        put(&fake.places.machine, &format!("{UNINSTALL32}\\one"), "UninstallString", "u.exe");
        fake.app("no name", &[("UninstallString", "u.exe")]);
        fake.app("no command", &[("DisplayName", "c")]);
        fake.app("part", &[("DisplayName", "d"), ("UninstallString", "u.exe"), ("ParentKeyName", "beta")]);
        fake.app("patch", &[("DisplayName", "e"), ("UninstallString", "u.exe"), ("ReleaseType", "Security Update")]);
        fake.app("system", &[("DisplayName", "f"), ("UninstallString", "u.exe")]);
        fake.places.user.create(&format!("{UNINSTALL}\\system")).unwrap().put("SystemComponent", REG_DWORD, &1u32.to_le_bytes()).unwrap();
        fake.places.user.create(&format!("{UNINSTALL}\\good")).unwrap().put("EstimatedSize", REG_DWORD, &2048u32.to_le_bytes()).unwrap();
        let all = installed(&fake.places);
        assert_eq!(all.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Alpha", "beta"]);
        let b = &all[1];
        assert_eq!((b.size, b.date.as_str(), b.publisher.as_str(), b.version.as_str()), (2 << 20, "20260131", "Sample", "2.0"));
        assert_eq!((b.icon.as_deref(), b.folder.as_deref()), (Some(Path::new(r"C:\Sample\a.exe")), Some(Path::new(r"C:\Sample"))));
        assert!(still_there(&fake.places, b));
        fake.forget("good");
        assert!(!still_there(&fake.places, b));
        assert_eq!(date_of(134_116_128_000_000_000).map(|d| d.len()), Some(8));
    }

    fn app(name: &str, publisher: &str, folder: Option<PathBuf>) -> Installed {
        Installed { source: Source::User, key: "gone".into(), name: name.into(), publisher: publisher.into(), version: String::new(), size: 0, date: String::new(), opened: String::new(), icon: None, command: "u.exe".into(), folder, hidden: false }
    }

    fn other(name: &str, publisher: &str, folder: Option<PathBuf>) -> Installed {
        Installed { key: name.into(), ..app(name, publisher, folder) }
    }

    fn whats(app: &Installed, places: &Places, others: &[Installed]) -> Vec<Left> {
        leftovers_of(app, places, others).into_iter().map(|l| l.what).collect()
    }

    #[test]
    fn what_is_the_apps_own_is_found_and_removed() {
        let fake = Fake::new("uninstall-left");
        let (p, dir) = (&fake.places, &fake.dir);
        let install = folder(&dir.join("Program Files").join("Sample Editor"));
        let roaming = folder(&p.data[1].join("Sample Editor"));
        let nested = folder(&p.data[0].join("Acme").join("Sample Editor"));
        let kept = folder(&p.data[0].join("Acme").join("Sample Player"));
        for key in [r"Software\Acme\Sample Editor\Window", r"Software\Acme\Sample Player"] {
            put(&p.user, key, "a \"quoted\" \\name", "value");
        }
        put(&p.machine, r"Software\Sample Editor", "v", "1");
        let link = p.menus[0].join("Acme").join("Sample Editor.lnk");
        shortcut(&link, &install.join("gone.exe"));
        shortcut(&p.menus[0].join("alive.lnk"), &install.join("a.txt"));
        shortcut(&p.menus[0].join("elsewhere.lnk"), &dir.join("gone.exe"));

        let gone = app("Sample Editor", "Acme", Some(install.clone()));
        let others = [other("Sample Player", "Acme", Some(kept.clone()))];
        let key = Left::Key(r"Software\Acme\Sample Editor".into());
        let found = leftovers_of(&gone, p, &others);
        let want = [Left::Folder(install.clone()), Left::Folder(nested.clone()), Left::Folder(roaming.clone()), Left::Shortcut(link.clone()), key.clone(), Left::MachineKey(r"Software\Sample Editor".into())];
        assert_eq!(found.iter().map(|l| l.what.clone()).collect::<Vec<_>>(), want);
        assert_eq!((found[0].size, found[5].offered()), (5, false));

        // What was not a leftover is refused, whoever asks.
        let chosen = [Left::Folder(roaming.clone()), Left::Folder(kept.clone()), Left::Shortcut(link.clone()), key, Left::Key(r"Software\Acme".into()), want[5].clone()];
        let (bin, backups) = (Bin::Folder(dir.join("bin")), dir.join("backups"));
        fake.app("gone", &[("DisplayName", "Sample Editor"), ("UninstallString", "u.exe")]);
        assert_eq!(remove(&gone, p, &chosen, &bin, &backups), Removed { done: 0, failed: 6 }, "still installed");
        fake.forget("gone");
        assert_eq!(remove(&gone, p, &chosen, &bin, &backups), Removed { done: 3, failed: 3 });
        assert!(!roaming.exists() && !link.exists() && install.exists() && nested.exists() && kept.exists());
        assert_eq!(fs::read_dir(dir.join("bin")).unwrap().count(), 2);
        assert!(p.user.open(r"Software\Acme\Sample Editor").is_none() && p.user.open(r"Software\Acme\Sample Player").is_some());
        assert!(p.machine.open(r"Software\Sample Editor").is_some());

        let saved = fs::read_dir(&backups).unwrap().next().unwrap().unwrap().path();
        let bytes = fs::read(saved).unwrap();
        assert_eq!(bytes[..2], [0xFF, 0xFE]);
        let text = String::from_utf16(&bytes[2..].as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()).unwrap();
        assert!(text.starts_with("Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\Acme\\Sample Editor]\r\n"), "{text}");
        assert!(text.contains("[HKEY_CURRENT_USER\\Software\\Acme\\Sample Editor\\Window]\r\n\"a \\\"quoted\\\" \\\\name\"=hex(1):76,00,61,00"), "{text}");
    }

    #[test]
    fn what_is_shared_or_doubtful_is_left_alone() {
        let fake = Fake::new("uninstall-shared");
        let (p, dir) = (&fake.places, &fake.dir);
        let program_files = folder(&dir.join("Program Files"));
        let none = |a: &Installed, others: &[Installed], why: &str| assert_eq!(whats(a, p, others), [], "{why}");

        // Folders nobody owns, whatever the entry says.
        let documents = folder(&p.profile.join("Documents").join("Sample"));
        let common = folder(&program_files.join("Common Files").join("Sample"));
        let windows = folder(&dir.join("Windows").join("Sample"));
        let good = folder(&program_files.join("Sample App"));
        let drive: PathBuf = dir.components().take(2).collect();
        let shared = [drive, program_files.clone(), dir.clone(), p.profile.clone(), p.data[0].clone(), p.data[4].clone(), documents, common, windows];
        let odd = [PathBuf::from("Sample App"), PathBuf::from(""), good.join("..").join("Sample App"), program_files.join("Sample App."), PathBuf::from(r"\\server\share\Sample App")];
        for f in shared.into_iter().chain(odd) {
            none(&app("Zzz Unrelated", "", Some(f.clone())), &[], &f.display().to_string());
        }
        assert_eq!(whats(&app("Zzz Unrelated", "", Some(good.clone())), p, &[]), [Left::Folder(good.clone())]);
        none(&app("Zzz", "", Some(folder(&dir.parent().unwrap().join(format!("{}-outside", dir.file_name().unwrap().to_string_lossy()))))), &[], "outside the sandbox");
        let _ = fs::remove_dir_all(dir.parent().unwrap().join(format!("{}-outside", dir.file_name().unwrap().to_string_lossy())));

        // Another app inside, around it, or with its program or icon there.
        let inner = folder(&good.join("Plugin"));
        none(&app("Zzz", "", Some(good.clone())), &[other("Plugin Two", "", Some(inner.clone()))], "another app inside");
        none(&app("Zzz", "", Some(inner.clone())), &[other("Host", "", Some(good.clone()))], "inside another app");
        let mut with_icon = other("Host", "", None);
        with_icon.icon = Some(inner.join("a.txt"));
        none(&app("Zzz", "", Some(good.clone())), &[with_icon], "another app's icon");
        // A shared claim of another entry does not protect everything under it.
        assert_eq!(whats(&app("Zzz", "", Some(good.clone())), p, &[other("Odd", "", Some(program_files.clone()))]).len(), 1);

        // The publisher's folder and key, with other things in them.
        let acme = folder(&p.data[1].join("Acme"));
        folder(&acme.join("Sample Player"));
        put(&p.user, r"Software\Acme\Sample Player", "v", "1");
        none(&app("Acme", "Acme", Some(acme.clone())), &[other("Sample Player", "Acme", None)], "shared publisher folder");
        none(&app("Sample Editor", "Acme", Some(acme.clone())), &[], "publisher folder as install folder");

        // Still installed under another key, a name too short or too common.
        folder(&p.data[1].join("Sample Editor"));
        none(&app("Sample Editor", "Acme", None), &[other("sample editor", "", None)], "updated, not gone");
        for name in ["Go", "Microsoft", "..", "a\\b"] {
            folder(&p.data[0].join("Go"));
            folder(&p.data[0].join("Microsoft"));
            none(&app(name, "", None), &[], name);
        }

        // Junctions: as the folder, or on the way to it.
        let link = program_files.join("Linked");
        let done = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&good).output().unwrap();
        assert!(done.status.success(), "{done:?}");
        none(&app("Zzz", "", Some(link.clone())), &[], "junction");
        none(&app("Zzz", "", Some(link.join("Plugin"))), &[], "through a junction");
        fs::remove_dir(link).unwrap();
    }
}
