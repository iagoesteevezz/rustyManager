use super::{cleanup::{Found, Phase}, *};
use crate::{
    clean::{Browser, Found as File, Group, Kind as What, Outcome, Software},
    lang::Lang,
    overview::{Disk, Reading},
    procs::{Id as Pid, Program, Section},
    startup::{Entry, Hive, Source},
};
use std::{fs, path::Path, time::{Duration, Instant, SystemTime}};
use windows::Win32::System::Registry::*;

use crate::app::PANEL;

const GB: u64 = 1 << 30;

pub(super) fn world(dir: &Path) -> World {
    let places = Places {
        local: dir.join("local"),
        roaming: None,
        windows: None,
        program_data: None,
        bin: None,
        running: Vec::new,
        update_idle: || true,
        elevate: |_| Err(std::io::ErrorKind::PermissionDenied.into()),
    };
    fs::create_dir_all(&places.local).unwrap();
    World { dir: dir.join("settings"), places, roots: None, files: None, apps: None, sandbox: Some(dir.into()), flags: vec![] }
}

fn group(kind: What, sizes: &[u64]) -> Group {
    let files = sizes.iter().enumerate().map(|(i, s)| File { root: 0, path: format!("sample\\file{i}.tmp").into(), size: *s, written: 0 }).collect();
    Group { kind, roots: vec![r"C:\Sample\Local\Temp".into()], files, count: sizes.len(), bytes: sizes.iter().sum(), busy: false }
}

/// A window with made-up data, which reads nothing of this PC.
pub(super) fn sample(dir: &Path, lang: Lang) -> App {
    let mut app = App::new(world(dir), None);
    app.live = false;
    app.settings.lang = lang;
    lang::set(lang);

    let disk = |letter: &str, label: &str, total, free, system| Disk { letter: letter.into(), label: label.into(), total: total * GB, free: free * GB, system };
    app.home.now = Reading {
        cpu: None,
        memory_used: 14 * GB,
        memory_total: 32 * GB,
        disks: vec![disk("C:", "Windows", 930, 412, true), disk("D:", "Games", 1862, 640, false)],
        uptime: 183_600,
    };
    (app.home.temporary, app.home.starts, app.home.newer) = (Some(1_350 << 20), Some(11), Some("10.20.30".into()));

    let mut busy = group(What::BrowserCache(Browser::Chrome), &[700 << 20]);
    busy.busy = true;
    let temp: Vec<u64> = (1..400).rev().map(|i| i * 41_000).collect();
    let mut bin = group(What::RecycleBin, &[]);
    (bin.count, bin.bytes) = (12, 340 << 20);
    let mut updates = group(What::UpdateDownloads, &[1_900 << 20]);
    updates.busy = true;
    app.cleanup.phase = Phase::Ready(Found::new(vec![
        group(What::Temp, &temp), group(What::CrashReports, &[9 << 20, 3 << 20]), group(What::ShaderCache, &[512 << 20]), busy, bin,
        group(What::AppCache(Software::VsCode), &[230 << 20]), group(What::WindowsTemp, &[]), updates, group(What::MemoryDumps, &[1_023 << 20]),
    ]));

    let program = |i: usize, name: &str, section, memory: u64, cpu, n: u32, elevated| Program {
        key: format!(r"c:\sample\{i}.exe"),
        name: name.into(),
        path: Some(format!(r"C:\Sample\{}.exe", name.to_lowercase().replace(' ', "-")).into()),
        section,
        ids: (0..n).map(|k| Pid { pid: 4_000_000 + i as u32 * 100 + k, started: 1 }).collect(),
        memory: memory << 20,
        cpu,
        elevated,
    };
    app.processes.programs = vec![
        program(1, "Sample Browser", Section::App, 2140, 0.06, 23, false),
        program(2, "Code Editor", Section::App, 1310, 0.03, 14, false),
        program(3, "Music Player", Section::App, 420, 0.01, 5, false),
        program(4, "Photo Editor with a Really Long Name That Never Seems to End", Section::App, 388, 0., 1, false),
        program(5, "Admin Console", Section::App, 61, 0., 1, true),
        program(6, "Notes", Section::App, 38, 0., 1, false),
        program(7, "Cloud Sync", Section::Background, 96, 0., 2, false),
        program(8, "System Service", Section::Windows, 72, 0.01, 40, false),
    ];

    let entry = |source, name: &str, on| (Entry { source, id: name.into(), name: name.into(), command: format!("\"C:\\Sample\\{name}.exe\" --background"), program: Some("C:\\Sample\\x.exe".into()), on }, Look { name: None, icon: None });
    let mut list = vec![entry(Source::UserRun, "Cloud Sync", true), entry(Source::UserRun, "Music Player", false), entry(Source::MachineRun, "Audio Control Panel", true), entry(Source::UserFolder, "My Script", true), entry(Source::Package, "Phone Companion", true)];
    list[1].0.program = None;
    app.startup.entries = Some(list);
    app.health = health::State::sample();
    app.storage = storage::State::sample();
    app.uninstall = uninstall::State::sample();
    app.protection = protection::State::sample();
    app.popups = popups::State::sample();
    app.restore = restore::State::sample();
    app.tools = tools::State::sample();
    app.options = options::State::sample();
    app.settings.links = vec![("Sample".into(), "https://example.com".into()), ("A rather long name for a made-up site".into(), "https://example.org/docs".into())];
    app
}

/// The ones of the window by the notification area.
fn pages() -> impl Iterator<Item = Page> {
    Page::ALL.into_iter().map(|p| p.1).filter(|p| !matches!(p, Page::Disk | Page::Downloads | Page::Large | Page::Duplicates))
}

pub(super) fn start(view: &mut dyn View, size: (f32, f32)) -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion, ui.now, ui.clipboard, ui.fixed) = (size, false, 1000., Clipboard::Local(String::new()), true);
    ui.pass(view);
    ui
}

pub(super) fn find<'a>(ui: &'a Ui, name: &str) -> &'a Node {
    // The last one is on top.
    ui.nodes.iter().rfind(|n| n.name == name && n.focusable).unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>()))
}

pub(super) fn click(ui: &mut Ui, view: &mut dyn View, name: &str) {
    let id = find(ui, name).id;
    ui.click(view, id);
    ui.pass(view);
}

/// Texts or controls on top of one another, in the same layer.
pub(super) fn overlap(ui: &Ui) -> Option<String> {
    let hit = |a: Rect, b: Rect| a.x + 1. < b.right() && b.x + 1. < a.right() && a.y + 2. < b.bottom() && b.y + 2. < a.bottom();
    for layer in ui.layers() {
        // Only what can be seen: what is scrolled out of its area is not on top of anything.
        let (mut texts, mut clips) = (vec![], vec![rect(0., 0., ui.size.0, ui.size.1)]);
        for c in layer {
            let clip = clips[clips.len() - 1];
            let seen = |r: Rect| {
                let (x, y) = (r.x.max(clip.x), r.y.max(clip.y));
                rect(x, y, (r.right().min(clip.right()) - x).max(0.), (r.bottom().min(clip.bottom()) - y).max(0.))
            };
            match c {
                Cmd::Clip(r) => clips.push(seen(*r)),
                Cmd::Unclip => drop(clips.pop()),
                Cmd::Text { x, y, l, .. } => texts.push(seen(rect(*x, *y, l.w, l.h))),
                _ => {}
            }
        }
        texts.retain(|r| r.w > 0. && r.h > 0.);
        for (i, a) in texts.iter().enumerate() {
            if let Some(b) = texts[i + 1..].iter().find(|b| hit(*a, **b)) {
                return Some(format!("texts {a:?} {b:?}"));
            }
        }
    }
    let controls: Vec<_> = ui.nodes.iter().filter(|n| n.focusable && n.rect.w > 0. && n.rect.h > 0. && !matches!(n.role, Role::Text | Role::Heading)).collect();
    controls.iter().enumerate().find_map(|(i, a)| controls[i + 1..].iter().find(|b| a.layer == b.layer && hit(a.rect, b.rect)).map(|b| format!("{} / {}", a.name, b.name)))
}

/// Also with `RUSTYMANAGER_TEXT_SCALE` at 1.5 and 2.25.
#[test]
fn every_page_fits_in_every_language() {
    let dir = sys::test_dir("layout");
    let mut bad = vec![];
    for lang in crate::lang::LANGS.map(|l| l.0) {
        {
            for page in pages() {
                let mut view = sample(&dir, lang);
                view.page = page;
                let mut ui = start(&mut view, (PANEL.0, 4000.));
                let mut check = |ui: &Ui, what: &str| {
                    let cut = (!ui.cut.is_empty()).then(|| format!("cut {:?}", ui.cut));
                    bad.extend(cut.into_iter().chain(overlap(ui)).map(|e| format!("{lang:?} {page:?} {what}: {e}")));
                };
                check(&ui, "");
                // The dialogs too, in a short window.
                let ask = match page {
                    Page::Cleanup => {
                        click(&mut ui, &mut view, tr("Tick all but the bin", "Marcar todo menos la Papelera"));
                        let Phase::Ready(found) = &mut view.cleanup.phase else { panic!() };
                        assert_eq!(found.ticked, [true, true, true, false, false, true, true, false, true], "neither the busy ones nor the bin");
                        // With it, the question is at its longest.
                        found.ticked[4] = true;
                        ui.pass(&mut view);
                        ui.nodes.iter().find(|n| n.name.starts_with(tr("Delete", "Borrar")) && n.name.contains(char::is_numeric)).unwrap().id
                    }
                    Page::Processes => ui.nodes.iter().find(|n| n.name.ends_with(tr("Close", "Cerrar")) && n.focusable).unwrap().id,
                    _ => continue,
                };
                ui.click(&mut view, ask);
                ui.size.1 = PANEL.1;
                ui.pass(&mut view);
                assert!(ui.any_popup());
                check(&ui, "asking");
            }
        }
    }
    assert!(bad.is_empty(), "{} problems\n{}", bad.len(), bad.join("\n"));
    assert!(!dir.join("settings").exists(), "looking writes nothing");
    fs::remove_dir_all(dir).unwrap();
}

/// Passes until the thread of the page has ended.
pub(super) fn wait<V: View>(ui: &mut Ui, view: &mut V, done: impl Fn(&V) -> bool) {
    let limit = Instant::now() + Duration::from_secs(10);
    while !done(view) {
        assert!(Instant::now() < limit, "still working");
        std::thread::sleep(Duration::from_millis(5));
        ui.pass(view);
    }
    ui.pass(view);
}

#[test]
fn nothing_is_deleted_until_it_is_ticked_and_confirmed() {
    let dir = sys::test_dir("window-clean");
    let old = SystemTime::now() - Duration::from_secs(5 * 86_400);
    let make = |rel: &str| {
        let path = dir.join("local").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "sample").unwrap();
        use std::os::windows::fs::FileTimesExt;
        fs::File::options().write(true).open(&path).unwrap().set_times(fs::FileTimes::new().set_created(old).set_modified(old)).unwrap();
        path
    };
    let mut view = App::new(world(&dir), None);
    view.live = false;
    view.page = Page::Cleanup;
    let (temp, dump) = (make("Temp/a"), make("CrashDumps/b"));
    let mut ui = start(&mut view, (1000., 2000.));
    click(&mut ui, &mut view, "Analyze");
    wait(&mut ui, &mut view, |v| matches!(v.cleanup.phase, Phase::Ready(_)));
    let Phase::Ready(found) = &view.cleanup.phase else { panic!() };
    assert_eq!((found.groups.len(), &found.ticked[..]), (2, &[false, false][..]));
    assert!(!find_any(&ui, "Delete…").enabled);

    click(&mut ui, &mut view, "Temporary files");
    let ask = "Delete 6 bytes…";
    click(&mut ui, &mut view, ask);
    // Enter answers "Cancel", which has the focus; Esc says no too.
    assert_eq!(ui.focus, find(&ui, "Cancel").id);
    for key in [0x0Du16, 0x1B] {
        assert!(ui.any_popup());
        ui.key(&mut view, key, Mods::default());
        ui.pass(&mut view);
        assert!(!ui.any_popup() && matches!(view.cleanup.phase, Phase::Ready(_)) && temp.exists());
        click(&mut ui, &mut view, ask);
    }
    click(&mut ui, &mut view, "Delete");
    wait(&mut ui, &mut view, |v| v.cleanup.outcome.is_some());
    assert_eq!(view.cleanup.outcome, Some(Outcome { removed: 1, freed: 6, ..Default::default() }));
    assert!(!temp.exists() && dump.exists(), "only what was ticked");
    assert!(ui.nodes.iter().any(|n| n.name.contains("Removed: 6 bytes, 1 item.")));
    fs::remove_dir_all(dir).unwrap();
}

pub(super) fn find_any<'a>(ui: &'a Ui, name: &str) -> &'a Node {
    ui.nodes.iter().find(|n| n.name == name).unwrap()
}

#[test]
fn a_startup_app_is_switched_off_and_on_again() {
    let dir = sys::test_dir("window-startup");
    let file = sys::wide(dir.join("registry.dat").to_str().unwrap());
    let mut key = HKEY::default();
    unsafe { RegLoadAppKeyW(windows::core::PCWSTR(file.as_ptr()), &mut key, KEY_ALL_ACCESS.0, 0, None) }.ok().unwrap();
    let hive = |under: &str| Hive { key, under: under.into() };
    let (user_folder, machine_folder) = (dir.join("startup"), dir.join("everyone"));
    fs::create_dir_all(&user_folder).unwrap();
    fs::write(user_folder.join("Sample.cmd"), "x").unwrap();
    let mut view = App::new(world(&dir), None);
    view.world.roots = Some(Roots { user: hive("User"), machine: hive("Machine"), user_folder: user_folder.clone(), machine_folder });
    view.live = false;
    view.page = Page::Startup;
    let mut ui = start(&mut view, (1000., 2000.));
    view.read_startup(&ui);
    let is = |v: &App, on: bool| v.startup.entries.as_ref().is_some_and(|e| e.len() == 1 && e[0].0.on == on);
    wait(&mut ui, &mut view, |v| is(v, true));
    for on in [false, true] {
        click(&mut ui, &mut view, "Sample");
        wait(&mut ui, &mut view, |v| is(v, on));
    }
    assert_eq!(fs::read(user_folder.join("Sample.cmd")).unwrap(), b"x");
    unsafe { RegCloseKey(key) }.ok().unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_only_starts_another_program_does_not_name_it() {
    let entry = |program: &str| Entry { source: Source::UserRun, id: "Chat".into(), name: "Chat".into(), command: String::new(), program: Some(program.into()), on: true };
    assert!(startups::starter(&entry(r"C:\Sample\Chat\Update.exe")) && !startups::starter(&entry(r"C:\Sample\Chat\Chat.exe")));
}

#[test]
fn settings_are_kept_and_change_the_language_at_once() {
    let dir = sys::test_dir("window-settings");
    let mut view = sample(&dir, Lang::English);
    let mut ui = start(&mut view, (1000., 900.));
    click(&mut ui, &mut view, "Settings");
    click(&mut ui, &mut view, "Language");
    click(&mut ui, &mut view, "Español");
    assert!(ui.nodes.iter().any(|n| n.name == "Inicio"));
    assert_eq!(Settings::load(&dir.join("settings")).lang, Lang::Spanish);
    // Where it is told, instead of failing in silence.
    fs::remove_dir_all(dir.join("settings")).unwrap();
    fs::write(dir.join("settings"), "a file in its place").unwrap();
    view.change(|s| s.temp_days = 7);
    assert!(view.error.is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_a_program_asks_first_and_windows_is_not_offered() {
    let dir = sys::test_dir("window-close");
    let mut view = sample(&dir, Lang::English);
    view.page = Page::Processes;
    let mut ui = start(&mut view, (1000., 1200.));
    assert!(!find_any(&ui, "Admin Console: Close").enabled);
    click(&mut ui, &mut view, "Notes: Close");
    assert_eq!(ui.focus, find(&ui, "Cancel").id);
    click(&mut ui, &mut view, "Cancel");
    assert!(view.processes.idle() && !ui.any_popup());
    // Made-up numbers, limited to a folder where nothing runs.
    click(&mut ui, &mut view, "Notes: Close");
    click(&mut ui, &mut view, "Close");
    wait(&mut ui, &mut view, |v| v.processes.idle());
    assert!(ui.nodes.iter().any(|n| n.name.contains("Notes is closed.")));
    click(&mut ui, &mut view, "Show: Windows");
    assert!(ui.nodes.iter().any(|n| n.name.starts_with("System Service")) && !ui.nodes.iter().any(|n| n.name.starts_with("System Service: ")));
    fs::remove_dir_all(dir).unwrap();
}

/// `cargo test capture -- --ignored` leaves pictures in `target/captures`.
pub(super) mod capture {
    use super::*;
    use crate::ui::window;
    use windows::{
        Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::*, System::Com::*, UI::{HiDpi::*, WindowsAndMessaging::*}},
        core::PCWSTR,
    };

    unsafe fn picture(w: HWND, light: bool) -> Vec<u8> {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(w, &mut r).unwrap();
            let (width, height) = (r.right, r.bottom);
            let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bmp.into());
            assert!(PrintWindow(w, dc, PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | 2)).as_bool());
            let _ = GdiFlush();
            let mut px = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
            // What is transparent shows Windows' backdrop: a plain gray here.
            let back = if light { 0xF3 } else { 0x20 };
            for p in px.chunks_mut(4) {
                let under = 255 - p[3] as u32;
                p[..3].iter_mut().for_each(|c| *c = (*c as u32 + under * back / 255).min(255) as u8);
                p[3] = 255;
            }
            let mut file = b"BM".to_vec();
            for v in [54 + px.len() as u32, 0, 54] {
                file.extend(v.to_le_bytes());
            }
            file.extend(std::slice::from_raw_parts(&header as *const _ as *const u8, 40));
            file.extend(px);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            file
        }
    }

    /// `make` runs on the thread of the window.
    pub fn shot(name: String, size: (f32, f32), light: bool, make: impl FnOnce(Mode) -> Box<dyn View> + Send + 'static) {
        let class: &'static [u16] = sys::wide(&format!("RustyManager.Capture.{name}")).leak();
        let thread = std::thread::spawn(move || {
            unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            }
            let options = window::Options { class: PCWSTR(class.as_ptr()), title: "capture".into(), size, min: (100., 100.), icon: HICON::default(), corner: size.0 == PANEL.0, hidden: true };
            let theme = if light { Theme::plain(false, Argb::rgb(0x005FB8)) } else { Theme::plain(true, Argb::rgb(0x4CC2FF)) };
            window::run(options, theme, make(if light { Mode::Light } else { Mode::Dark })).unwrap();
        });
        let w = loop {
            std::thread::sleep(Duration::from_millis(50));
            if let Ok(w) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), None) } {
                break w;
            }
            assert!(!thread.is_finished(), "no window");
        };
        std::thread::sleep(Duration::from_millis(900));
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/captures");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{name}.bmp")), unsafe { picture(w, light) }).unwrap();
        unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
        thread.join().unwrap();
    }

    /// The pictures of the web page, with made-up data: `target/captures/site-*`.
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_for_the_site() {
        let dir = sys::test_dir("capture-site");
        let icon = crate::app::icon(25).and_then(sys::icon_pixels).unwrap();
        for lang in [Lang::English, Lang::Spanish] {
            std::thread::scope(|scope| {
                for page in [Page::Home, Page::Health, Page::Storage, Page::Cleanup, Page::Processes, Page::Protection, Page::Tools] {
                    let (dir, icon) = (dir.clone(), icon.clone());
                    scope.spawn(move || {
                        shot(format!("site-{}-{}", page.word(), if lang == Lang::Spanish { "es" } else { "en" }), PANEL, false, move |mode| {
                            let mut app = sample(&dir, lang);
                            app.settings.theme = mode;
                            app.page = page;
                            app.logo = Some(Image { size: icon.0, pixels: std::rc::Rc::new(icon.1) });
                            // Only takes away the mark of the test folder: nothing is pressed here.
                            app.world.sandbox = None;
                            app.protection.scanned = None;
                            app.home.newer = None;
                            app.processes.programs.retain(|p| p.name.len() < 20);
                            Box::new(app)
                        })
                    });
                }
            });
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture() {
        let dir = sys::test_dir("capture");
        // One tall enough for the whole page, and what is seen on opening.
        let all: Vec<_> = pages().flat_map(|p| [(p.word().to_string(), p, PANEL), (format!("{}-tall", p.word()), p, (PANEL.0, 1100.))]).collect();
        let shots: Vec<_> = all.into_iter().enumerate().flat_map(|(i, s)| [(s.clone(), i % 4 < 2, Lang::English), (s, i % 4 >= 2, Lang::Spanish)]).collect();
        for some in shots.chunks(5) {
            std::thread::scope(|scope| {
                for ((name, page, size), light, lang) in some.iter().cloned() {
                    let dir = dir.clone();
                    scope.spawn(move || {
                        shot(format!("{name}-{}", if lang == Lang::Spanish { "es" } else { "en" }), size, light, move |mode| {
                            let mut app = sample(&dir, lang);
                            app.settings.theme = mode;
                            app.page = page;
                            if let Phase::Ready(found) = &mut app.cleanup.phase {
                                found.ticked[0] = true;
                            }
                            Box::new(app)
                        })
                    });
                }
            });
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
