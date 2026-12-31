//! Protection: Windows Security, updates, drivers, the network and the rest of what keeps the PC safe.
use super::{cards::{action, link_card}, *};
use crate::protect::{self, Adapter, Antivirus, Date, Driver, Drivers, Health, Link, Outcome, Progress, ScanEnd, Speed, Step, Updates};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}},
};

struct Overview {
    antivirus: Antivirus,
    /// Defender's tool, if it is there.
    defender: Option<PathBuf>,
    browser: Option<String>,
    online: Option<bool>,
    /// Pop-ups closed in the last 30 days.
    closed: usize,
}

type Checked = (Option<Adapter>, Vec<(Step, Outcome)>);
/// The speed test that is running, and how far it is.
type Testing = (Job<Result<Speed, String>>, Arc<Progress>);

#[derive(Default)]
pub struct State {
    overview: Option<Overview>,
    reading_overview: Option<Job<Overview>>,
    updates: Option<Updates>,
    reading_updates: Option<Job<Updates>>,
    scanning: Option<(Job<Option<ScanEnd>>, Arc<AtomicBool>)>,
    pub(super) scanned: Option<ScanEnd>,
    adapter: Option<Option<Adapter>>,
    reading_adapter: Option<Job<Option<Adapter>>>,
    checking: Option<Job<Checked>>,
    checked: Vec<(Step, Outcome)>,
    testing: Option<Testing>,
    tested: Option<Result<Speed, ()>>,
    flushing: Option<Job<bool>>,
    flushed: Option<bool>,
    drivers: Option<Drivers>,
    reading_drivers: Option<Job<Drivers>>,
}

/// What this page asks of the PC.
#[cfg_attr(test, allow(dead_code))]
enum Do {
    Overview,
    Adapter,
    Drivers,
    Scan(PathBuf),
    Check,
    Speed,
    Flush,
}

/// What a finished job brought.
fn taken<T: Send + 'static>(job: &mut Option<Job<T>>) -> Option<T> {
    let done = job.as_ref().and_then(Job::take)?;
    *job = None;
    Some(done)
}

impl State {
    fn poll(&mut self) {
        if let Some(o) = taken(&mut self.reading_overview) {
            self.overview = Some(o);
        }
        if let Some(u) = taken(&mut self.reading_updates) {
            self.updates = Some(u);
        }
        if let Some(a) = taken(&mut self.reading_adapter) {
            self.adapter = Some(a);
        }
        if let Some(d) = taken(&mut self.reading_drivers) {
            self.drivers = Some(d);
        }
        if let Some((adapter, steps)) = taken(&mut self.checking) {
            (self.adapter, self.checked) = (Some(adapter), steps);
        }
        if let Some(ok) = taken(&mut self.flushing) {
            self.flushed = Some(ok);
        }
        if let Some(end) = self.scanning.as_ref().and_then(|s| s.0.take()) {
            (self.scanned, self.scanning) = (end, None);
        }
        if let Some(done) = self.testing.as_ref().and_then(|t| t.0.take()) {
            let cancelled = self.testing.take().is_some_and(|t| t.1.cancel.load(Relaxed));
            self.tested = (!cancelled).then(|| done.map_err(|e| sys::log_err::<(), _>("speed test", Err(e))));
        }
    }

}

#[cfg(test)]
impl State {
    /// Made-up data for the pictures and for checking that everything fits.
    pub fn sample() -> Self {
        let adapter = Adapter {
            name: "Wi-Fi of the sample laptop with a long name".into(),
            kind: Link::Wifi,
            up: true,
            ips: vec!["192.168.100.200".parse().unwrap(), "2001:db8:85a3:8d3:1319:8a2e:370:7348".parse().unwrap()],
            gateways: vec!["192.168.100.1".parse().unwrap()],
            dns: vec!["192.0.2.53".parse().unwrap(), "2001:db8::5353".parse().unwrap()],
            speed: 866_000_000,
            metric: 1,
        };
        let driver = |name: &str, class: &str, problem| Driver { name: name.into(), provider: "Sample Semiconductor Corporation".into(), version: "31.0.15.5222".into(), date: Some((2024, 11, 30)), class: class.into(), problem };
        let drivers = protect::arrange(vec![driver("Sample Graphics 9000", "Display adapters", 0), driver("Sample Wireless Network Adapter with Bluetooth 5.3 Combo", "Network adapters", 43), driver("Sample Hub", "USB", 0), driver("Sample Hub", "USB", 0), driver("Unknown device", "", 28)]);
        Self {
            overview: Some(Overview { antivirus: Antivirus { health: Some(Health::Good), products: vec![] }, defender: Some("sample".into()), browser: Some("Sample Browser".into()), online: Some(true), closed: 12 }),
            updates: Some(Updates { last: Some((2026, 12, 12)), pending: Some(3) }),
            scanned: Some(ScanEnd::Attention),
            adapter: Some(Some(adapter)),
            checked: [Step::Adapter, Step::Address, Step::Gateway, Step::Names, Step::Internet].into_iter().zip([Outcome::Passed, Outcome::Passed, Outcome::Failed, Outcome::Failed, Outcome::Skipped]).collect(),
            tested: Some(Ok(Speed { latency_ms: 14., down: 312.4, up: 48.9 })),
            flushed: Some(true),
            drivers: Some(drivers),
            ..Default::default()
        }
    }
}

fn date((y, m, d): Date) -> String {
    lang::date(y as u32, m, d)
}

/// Whether Windows says that the PC is protected. None if it says nothing.
pub(super) fn guarded() -> Option<bool> {
    #[cfg(not(test))]
    return protect::antivirus().health.map(|h| h == Health::Good);
    #[cfg(test)]
    None
}

/// A card that only says something.
fn fact(ui: &mut Ui, c: &mut Col, glyph: Option<char>, title: &str, desc: &str) {
    let top = c.y;
    cards::card(ui, c, &Card { glyph, title, desc, control: 0. });
    ui.label = Default::default();
    ui.node(ui.id(("fact", title, desc)), rect(c.x, top, c.w, c.y - top - 3.), Role::Text, &format!("{title}: {desc}"), true, 0);
}

fn antivirus_words(a: &Antivirus) -> &'static str {
    match a.health {
        Some(Health::Good) => tr("Windows says protection is on.", "Windows indica que la protección está activa."),
        Some(Health::Poor) => tr("Windows says protection needs attention.", "Windows indica que la protección necesita atención."),
        Some(Health::Paused) => tr("Windows says protection is paused.", "Windows indica que la protección está en pausa."),
        Some(Health::NotWatched) => tr("Windows is not watching the antivirus.", "Windows no está vigilando el antivirus."),
        None => tr("Its state could not be read.", "No se ha podido leer su estado."),
    }
}

fn update_words(u: &Updates) -> String {
    let last = match u.last {
        Some(d) => fill(tr("Last installed: {0}.", "Última instalación: {0}."), &[&date(d)]),
        None => tr("No date of the last installation.", "Sin fecha de la última instalación.").into(),
    };
    let pending = match u.pending {
        Some(0) => tr("None pending at the last check.", "Ninguna pendiente en la última búsqueda.").to_string(),
        Some(n) => count(n, ("update pending", "actualización pendiente"), ("updates pending", "actualizaciones pendientes")) + ".",
        None => tr("Pending ones could not be read.", "No se han podido leer las pendientes.").into(),
    };
    format!("{last} {pending}")
}

fn link_speed(bits: u64) -> String {
    let (v, unit) = if bits >= 1_000_000_000 { (bits as f64 / 1e9, "Gbps") } else { (bits as f64 / 1e6, "Mbps") };
    let text = if v.fract() < 0.05 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {unit}", lang::decimal(text))
}

fn step_words(step: Step, outcome: Outcome) -> (&'static str, &'static str) {
    let (title, advice) = match step {
        Step::Adapter => (tr("Network adapter", "Adaptador de red"), tr("Plug in the cable or join a Wi-Fi network, and check that airplane mode is off.", "Conecta el cable o únete a una red Wi-Fi, y comprueba que el modo avión está desactivado.")),
        Step::Address => (tr("Has an address", "Tiene dirección"), tr("The router gave none. Restart it, or disconnect and connect again.", "El router no ha dado ninguna. Reinícialo, o desconecta y vuelve a conectar.")),
        Step::Gateway => (tr("Router answers", "El router responde"), tr("Some routers never answer. If the Internet works, this is fine; if not, restart the router.", "Algunos routers no responden nunca. Si hay Internet, no pasa nada; si no, reinicia el router.")),
        Step::Names => (tr("Names are found (DNS)", "Se encuentran los nombres (DNS)"), tr("Clear the DNS cache below. If it goes on, restart the router or check your DNS servers.", "Vacía la caché DNS más abajo. Si sigue igual, reinicia el router o revisa tus servidores DNS.")),
        Step::Internet => (tr("Internet answers", "Internet responde"), tr("Restart the router. If other devices have no Internet either, ask your provider. Some networks ask you to sign in first.", "Reinicia el router. Si otros aparatos tampoco tienen Internet, pregunta a tu operador. Algunas redes piden iniciar sesión antes.")),
    };
    let desc = match outcome {
        Outcome::Passed => tr("Fine.", "Correcto."),
        Outcome::Failed => advice,
        Outcome::Skipped => tr("Not tried.", "No se ha probado."),
    };
    (title, desc)
}

fn problem_words(code: u32) -> String {
    let words = match code {
        1 => tr("It is not set up.", "No está configurado."),
        10 => tr("It cannot start.", "No puede arrancar."),
        12 => tr("Not enough resources for it.", "No hay recursos suficientes para él."),
        14 => tr("It needs the PC to restart.", "Necesita reiniciar el equipo."),
        18 => tr("Its driver has to be installed again.", "Hay que reinstalar su controlador."),
        22 => tr("It is turned off.", "Está desactivado."),
        28 => tr("It has no driver installed.", "No tiene controlador instalado."),
        31 => tr("Windows cannot load its driver.", "Windows no puede cargar su controlador."),
        43 => tr("It reported a problem and was stopped.", "Avisó de un problema y se ha detenido."),
        52 => tr("Its driver's signature cannot be checked.", "No se puede comprobar la firma de su controlador."),
        _ => tr("It is not working properly.", "No funciona correctamente."),
    };
    format!("{words} ({} {code})", tr("code", "código"))
}

impl App {
    #[cfg(test)]
    fn ask_pc(&mut self, _: &Ui, _: Do) {}

    #[cfg(not(test))]
    fn ask_pc(&mut self, ui: &Ui, what: Do) {
        let s = &mut self.protection;
        match what {
            Do::Overview => {
                let dir = self.world.dir.clone();
                s.reading_overview = Some(Job::start(ui, move || Overview { closed: crate::background::closed_last_month(&dir), antivirus: protect::antivirus(), defender: protect::defender(), browser: protect::default_browser(), online: protect::online() }));
                // Searching can take a while, so it does not hold up the rest.
                s.reading_updates = Some(Job::start(ui, protect::updates));
            }
            Do::Adapter => s.reading_adapter = Some(Job::start(ui, protect::adapter)),
            Do::Drivers => s.reading_drivers = Some(Job::start(ui, protect::drivers)),
            Do::Check => s.checking = Some(Job::start(ui, protect::diagnose)),
            Do::Flush => s.flushing = Some(Job::start(ui, protect::flush_dns)),
            Do::Scan(exe) => {
                let cancel = Arc::new(AtomicBool::new(false));
                let theirs = cancel.clone();
                s.scanning = Some((Job::start(ui, move || protect::scan(&exe, &theirs)), cancel));
            }
            Do::Speed => {
                let progress = Arc::new(Progress::default());
                let theirs = progress.clone();
                s.testing = Some((Job::start(ui, move || protect::speed(&theirs)), progress));
            }
        }
    }

    pub(super) fn protection(&mut self, ui: &mut Ui, c: &mut Col) {
        self.protection.poll();
        // shortcut: read once while the panel lives, read again on coming back if a stale browser or update date bothers.
        if self.live && self.protection.overview.is_none() && self.protection.reading_overview.is_none() {
            self.ask_pc(ui, Do::Overview);
        }
        let changed = self.taskbar_settings().iter().filter(|s| s.changed()).count();
        let s = &self.protection;
        let reading = tr("Reading…", "Leyendo…");

        // Virus and threat protection.
        let o = s.overview.as_ref();
        let other = o.and_then(|o| o.antivirus.other());
        let title = tr("Virus & threat protection", "Protección antivirus");
        let mut desc = match (o, other) {
            (None, _) => reading.to_string(),
            (_, Some(name)) => fill(tr("{0} is in charge. Scan from its own window.", "Se encarga {0}. Analiza desde su ventana."), &[&name]),
            (Some(o), _) => antivirus_words(&o.antivirus).to_string(),
        };
        let result = if s.scanning.is_some() {
            Some(tr("Quick scan running. It can take several minutes.", "Análisis rápido en curso. Puede tardar varios minutos."))
        } else {
            s.scanned.map(|e| match e {
                ScanEnd::Clean => tr("Quick scan finished: nothing left to do.", "Análisis rápido terminado: nada pendiente."),
                ScanEnd::Attention => tr("The scan found something to look at, or could not finish. Windows Security has the details.", "El análisis ha encontrado algo que revisar, o no ha podido terminar. Seguridad de Windows tiene los detalles."),
                ScanEnd::Failed => tr("The scan could not run. Try it from Windows Security.", "No se ha podido analizar. Prueba desde Seguridad de Windows."),
            })
        };
        if let Some(result) = result {
            desc = format!("{desc}\n{result}");
        }
        let exe = o.filter(|_| other.is_none()).and_then(|o| o.defender.clone());
        let scanning = s.scanning.is_some();
        let card = Card { glyph: Some('\u{EA18}'), title, desc: &desc, control: 0. };
        let mut scan = false;
        if scanning || exe.is_some() {
            let label = if scanning { tr("Cancel", "Cancelar") } else { tr("Scan", "Analizar") };
            scan = action(ui, c, card, label, Kind::Standard, true);
        } else {
            fact(ui, c, card.glyph, title, &desc);
        }
        if o.is_some() && (other.is_some() || exe.is_none() || matches!(s.scanned, Some(ScanEnd::Attention | ScanEnd::Failed))) {
            let what = Card { glyph: Some('\u{E713}'), title: tr("Open Windows Security", "Abrir Seguridad de Windows"), desc: "", control: 0. };
            if link_card(ui, c, what, '\u{E8A7}') {
                super::open("windowsdefender://threat");
            }
        }

        // What opens in Windows' own settings, and what is another page.
        let updates = s.updates.as_ref().map_or_else(|| reading.to_string(), update_words);
        let browser = o.map_or(reading, |o| o.browser.as_deref().unwrap_or(tr("None chosen", "Ninguno elegido")));
        let online = o.and_then(|o| o.online).map_or(tr("Connection, speed and repairs.", "Conexión, velocidad y reparaciones."), |on| if on { tr("Connected to the Internet.", "Conectado a Internet.") } else { tr("No Internet connection.", "Sin conexión a Internet.") });
        let taskbar = match changed {
            0 => tr("Alignment, search and buttons.", "Alineación, búsqueda y botones.").to_string(),
            n => count(n, ("setting changed", "ajuste cambiado"), ("settings changed", "ajustes cambiados")),
        };
        let popups = match (self.settings.on(Flag::BlockPopups), o.map_or(0, |o| o.closed)) {
            (false, 0) => tr("Windows that show up unasked.", "Ventanas que salen sin pedirlas.").to_string(),
            (_, n) => count(n, ("closed in the last 30 days", "cerrada en los últimos 30 días"), ("closed in the last 30 days", "cerradas en los últimos 30 días")),
        };
        enum To {
            Open(&'static str),
            Page(Page),
        }
        let mut go = None;
        for (glyph, title, desc, to) in [
            ('\u{E895}', "Windows Update", updates.as_str(), To::Open("ms-settings:windowsupdate")),
            ('\u{E774}', tr("Default browser", "Navegador predeterminado"), browser, To::Open("ms-settings:defaultapps")),
            ('\u{E90E}', tr("Taskbar", "Barra de tareas"), taskbar.as_str(), To::Page(Page::Restore)),
            ('\u{E71D}', tr("Default apps", "Apps predeterminadas"), tr("What opens each kind of file.", "Qué abre cada tipo de archivo."), To::Open("ms-settings:defaultapps")),
            ('\u{E737}', tr("Pop-ups", "Ventanas emergentes"), popups.as_str(), To::Page(Page::Popups)),
            ('\u{E968}', tr("Network", "Red"), online, To::Page(Page::Network)),
            ('\u{E772}', tr("Drivers", "Controladores"), tr("What your devices use.", "Lo que usan tus dispositivos."), To::Page(Page::Drivers)),
        ] {
            let sign = if matches!(to, To::Open(_)) { '\u{E8A7}' } else { '\u{E76C}' };
            if link_card(ui, c, Card { glyph: Some(glyph), title, desc, control: 0. }, sign) {
                go = Some(to);
            }
        }
        match go {
            Some(To::Open(what)) => super::open(what),
            Some(To::Page(page)) => self.go(ui, page),
            None => {}
        }
        if scan {
            if let Some((_, cancel)) = &self.protection.scanning {
                cancel.store(true, Relaxed);
            } else if let Some(exe) = exe {
                self.protection.scanned = None;
                self.ask_pc(ui, Do::Scan(exe));
            }
        }
    }

    pub(super) fn network(&mut self, ui: &mut Ui, c: &mut Col) {
        self.protection.poll();
        if self.live && self.protection.adapter.is_none() && self.protection.reading_adapter.is_none() {
            self.ask_pc(ui, Do::Adapter);
        }
        let s = &self.protection;
        match &s.adapter {
            None => cards::reading(ui, c),
            Some(None) => fact(ui, c, Some('\u{E968}'), tr("No network adapter in use", "Ningún adaptador de red en uso"), ""),
            Some(Some(a)) => {
                let kind = match a.kind {
                    Link::Wifi => "Wi-Fi",
                    Link::Ethernet => "Ethernet",
                    Link::Other => tr("Network", "Red"),
                };
                let state = if a.up { tr("Connected", "Conectado") } else { tr("Disconnected", "Desconectado") };
                let mut desc = format!("{kind}  ·  {state}");
                if a.up && a.speed > 0 {
                    desc = format!("{desc}  ·  {}", link_speed(a.speed));
                }
                fact(ui, c, Some(if a.kind == Link::Wifi { '\u{E701}' } else { '\u{E839}' }), &a.name, &desc);
                for (title, list) in [(tr("IP address on this network", "Dirección IP en esta red"), &a.ips), (tr("Gateway (router)", "Puerta de enlace (router)"), &a.gateways), (tr("DNS servers", "Servidores DNS"), &a.dns)] {
                    // Addresses that only reach the cable say nothing to anyone.
                    let lines: Vec<String> = list.iter().filter(|ip| !std::ptr::eq(list, &a.ips) || protect::usable(ip)).map(|ip| ip.to_string()).collect();
                    let desc = if lines.is_empty() { tr("None", "Ninguna").to_string() } else { lines.join("\n") };
                    fact(ui, c, None, title, &desc);
                }
            }
        }

        cards::group(ui, c, tr("Check the connection", "Comprobar la conexión"));
        let mut ask = None;
        let checking = s.checking.is_some();
        let desc = if checking { tr("Checking…", "Comprobando…") } else { tr("Step by step, from your PC to the Internet.", "Paso a paso, desde tu equipo hasta Internet.") };
        if action(ui, c, Card { glyph: Some('\u{E9D9}'), title: tr("Connection", "Conexión"), desc, control: 0. }, tr("Check", "Comprobar"), Kind::Accent, !checking) {
            ask = Some(Do::Check);
        }
        if !checking {
            for &(step, outcome) in &s.checked {
                let glyph = match outcome {
                    Outcome::Passed => '\u{E73E}',
                    Outcome::Failed => '\u{E711}',
                    Outcome::Skipped => '\u{E738}',
                };
                let (title, desc) = step_words(step, outcome);
                fact(ui, c, Some(glyph), title, desc);
            }
        }

        cards::group(ui, c, tr("Speed test", "Prueba de velocidad"));
        cards::note(ui, c, tr("It downloads and uploads test data with Cloudflare's servers: up to about 60 MB of your data. Nothing about you is sent.", "Descarga y sube datos de prueba con los servidores de Cloudflare: hasta unos 60 MB de tus datos. No se envía nada sobre ti."));
        let desc = match (&s.testing, &s.tested) {
            (Some((_, p)), _) => {
                ui.wake_at(ui.now + 250.);
                let (down, up) = (size(p.down.load(Relaxed)), size(p.up.load(Relaxed)));
                fill(tr("Downloaded: {0}  ·  Uploaded: {1}", "Descargado: {0}  ·  Subido: {1}"), &[&down, &up])
            }
            (None, Some(Err(()))) => tr("It could not finish. Check the connection and try again.", "No ha podido terminar. Comprueba la conexión y vuelve a probar.").into(),
            (None, _) => tr("Takes under half a minute.", "Tarda menos de medio minuto.").into(),
        };
        let testing = s.testing.is_some();
        let label = if testing { tr("Cancel", "Cancelar") } else { tr("Start", "Empezar") };
        ui.label = Default::default();
        if action(ui, c, Card { glyph: Some('\u{EC4A}'), title: tr("Speed", "Velocidad"), desc: &desc, control: 0. }, label, Kind::Standard, true) {
            match &s.testing {
                Some((_, p)) => p.cancel.store(true, Relaxed),
                None => ask = Some(Do::Speed),
            }
        }
        if let (false, Some(Ok(r))) = (testing, &s.tested) {
            let number = |v: f64| {
                let text = if v < 10. { format!("{v:.1}") } else { format!("{v:.0}") };
                lang::decimal(text)
            };
            for (title, value) in [(tr("Download", "Descarga"), format!("{} Mbps", number(r.down))), (tr("Upload", "Subida"), format!("{} Mbps", number(r.up))), (tr("Latency", "Latencia"), format!("{:.0} ms", r.latency_ms))] {
                fact(ui, c, None, title, &value);
            }
        }

        cards::group(ui, c, tr("Repairs", "Reparaciones"));
        let desc = match (s.flushing.is_some(), s.flushed) {
            (true, _) => tr("Clearing…", "Vaciando…"),
            (_, Some(true)) => tr("Cleared.", "Vaciada."),
            (_, Some(false)) => tr("It could not be cleared.", "No se ha podido vaciar."),
            _ => tr("Forgets remembered addresses of web sites. Harmless: they are looked up again.", "Olvida las direcciones de webs ya consultadas. No pasa nada: se vuelven a buscar."),
        };
        if action(ui, c, Card { glyph: Some('\u{E72C}'), title: tr("Clear the DNS cache", "Vaciar la caché DNS"), desc, control: 0. }, tr("Clear", "Vaciar"), Kind::Standard, s.flushing.is_none()) {
            ask = Some(Do::Flush);
        }
        let what = Card { glyph: Some('\u{E713}'), title: tr("Windows network settings", "Configuración de red de Windows"), desc: "", control: 0. };
        if link_card(ui, c, what, '\u{E8A7}') {
            super::open("ms-settings:network-status");
        }
        if let Some(what) = ask {
            match what {
                Do::Check => self.protection.checked.clear(),
                Do::Speed => self.protection.tested = None,
                _ => self.protection.flushed = None,
            }
            self.ask_pc(ui, what);
        }
    }

    pub(super) fn drivers(&mut self, ui: &mut Ui, c: &mut Col) {
        self.protection.poll();
        if self.live && self.protection.drivers.is_none() && self.protection.reading_drivers.is_none() {
            self.ask_pc(ui, Do::Drivers);
        }
        for (glyph, title, desc, to) in [
            ('\u{E895}', tr("Optional updates", "Actualizaciones opcionales"), tr("Drivers that Windows Update offers.", "Controladores que ofrece Windows Update."), "ms-settings:windowsupdate-optionalupdates"),
            ('\u{E772}', tr("Device Manager", "Administrador de dispositivos"), tr("Windows' own tool for devices.", "La herramienta de Windows para los dispositivos."), "devmgmt.msc"),
        ] {
            if link_card(ui, c, Card { glyph: Some(glyph), title, desc, control: 0. }, '\u{E8A7}') {
                super::open(to);
            }
        }
        let Some(d) = &self.protection.drivers else {
            return cards::reading(ui, c);
        };
        cards::group(ui, c, tr("Devices with a problem", "Dispositivos con problemas"));
        if d.problems.is_empty() {
            cards::note(ui, c, tr("No connected device reports a problem.", "Ningún dispositivo conectado indica problemas."));
        }
        let named = |d: &Driver| if d.name.is_empty() { tr("Unknown device", "Dispositivo desconocido").to_string() } else { d.name.clone() };
        for p in &d.problems {
            fact(ui, c, Some('\u{E7BA}'), &named(p), &problem_words(p.problem));
        }
        cards::group(ui, c, tr("Drivers not made by Microsoft", "Controladores que no son de Microsoft"));
        if d.classes.is_empty() {
            cards::note(ui, c, tr("None found.", "No hay ninguno."));
        }
        for (class, rows) in &d.classes {
            cards::group(ui, c, if class.is_empty() { tr("Other", "Otros") } else { class });
            for (driver, n) in rows {
                let mut title = named(driver);
                if *n > 1 {
                    title = format!("{title}  ×{n}");
                }
                let parts = [Some(driver.provider.clone()), Some(driver.version.clone()).filter(|v| !v.is_empty()), driver.date.map(date)];
                fact(ui, c, None, &title, &parts.into_iter().flatten().collect::<Vec<_>>().join("  ·  "));
            }
        }
    }
}
