//! Pop-ups: which windows of other apps are closed as they appear.
use super::*;
use crate::background::{popups::{self, Rule}, today};

#[derive(Default)]
pub struct State {
    /// Read when the page is opened.
    rules: Option<Vec<Rule>>,
    /// The program whose windows are shown.
    open: Option<String>,
    error: Option<String>,
}

#[cfg(test)]
impl State {
    /// Made-up data for the pictures and for checking that everything fits.
    pub fn sample() -> Self {
        let rule = |program: &str, name: &str, title: &str, on, ago, closed| Rule { program: program.into(), class: "Sample".into(), title: title.into(), name: name.into(), on, seen: today() - ago, blocked: vec![today(); closed] };
        Self {
            rules: Some(vec![
                rule("deals.exe", "Sample Shop Helper", "Today only: a very long offer that goes on and on without ever seeming to stop", true, 0, 12),
                rule("deals.exe", "Sample Shop Helper", "", false, 1, 0),
                rule("updater.exe", "Updater of a Product with a Really Long Name That Never Ends", "Update available", false, 9, 0),
            ]),
            open: Some("deals.exe".into()),
            error: None,
        }
    }
}

fn days_ago(seen: u32) -> String {
    match today().saturating_sub(seen) {
        0 => tr("Last seen today", "Vista por última vez hoy").into(),
        1 => tr("Last seen yesterday", "Vista por última vez ayer").into(),
        n => fill(tr("Last seen {0} days ago", "Vista por última vez hace {0} días"), &[&n]),
    }
}

/// A title as long as a whole advert would fill the page.
fn short(title: &str) -> String {
    match title.char_indices().nth(90) {
        Some((end, _)) => format!("{}…", &title[..end]),
        None => title.into(),
    }
}

impl App {
    pub(super) fn popups(&mut self, ui: &mut Ui, c: &mut Col) {
        let on = self.settings.on(Flag::BlockPopups);
        let what = Card { glyph: Some('\u{E737}'), title: tr("Close pop-ups", "Cerrar ventanas emergentes"), desc: tr("Only the ones you choose below.", "Solo las que elijas abajo."), control: 0. };
        if cards::switch(ui, c, what, on, true) {
            self.change(|s| s.turn(Flag::BlockPopups, !on));
        }
        c.y += 8.;
        cards::note(ui, c, tr(
            "While this is on, small windows that other apps open on top, next to the clock, are listed here. Nothing is closed until you switch that window on, and closing it is like pressing its X. Ads inside web pages are not blocked.",
            "Mientras está activado, aquí se anotan las ventanas pequeñas que otras apps abren encima de todo, junto al reloj. No se cierra nada hasta que actives esa ventana, y cerrarla es como pulsar su X. No bloquea los anuncios de las páginas web.",
        ));
        if self.live && self.popups.rules.is_none() {
            self.popups.rules = Some(popups::load(&self.world.dir));
        }
        let s = &mut self.popups;
        if let Some(e) = &s.error {
            cards::info(ui, c, Tone::Bad, &format!("{} {e}", tr("The change could not be saved:", "No se pudo guardar el cambio:")));
        }
        let rules = s.rules.as_deref().unwrap_or_default();
        if rules.is_empty() {
            return cards::plain(ui, c, tr("Nothing has been seen yet.", "Todavía no se ha visto ninguna."));
        }
        let closed: usize = rules.iter().map(|r| r.blocked.len()).sum();
        let text = count(closed, ("closed in the last 30 days", "cerrada en los últimos 30 días"), ("closed in the last 30 days", "cerradas en los últimos 30 días"));
        ui.heading(&text, HEADING, c.x + 1., c.y + 10., c.w);
        c.y += HEADING.line() + 8.;

        let mut apps: Vec<(&str, &str)> = rules.iter().map(|r| (r.name.as_str(), r.program.as_str())).collect();
        apps.sort_by_cached_key(|(name, program)| (name.to_lowercase(), program.to_string()));
        apps.dedup_by_key(|a| a.1);
        let mut flip = None;
        for &(name, program) in &apps {
            let own: Vec<&Rule> = rules.iter().filter(|r| r.program == program).collect();
            // Two apps may call themselves the same.
            let title = if apps.iter().filter(|a| a.0 == name).count() > 1 { format!("{name} ({program})") } else { name.to_string() };
            let desc = format!(
                "{}  ·  {}",
                count(own.len(), ("window", "ventana"), ("windows", "ventanas")),
                count(own.iter().filter(|r| r.on).count(), ("switched on", "activada"), ("switched on", "activadas")),
            );
            let open = s.open.as_deref() == Some(program);
            let now = cards::expander(ui, c, Card { glyph: Some('\u{E71D}'), title: &title, desc: &desc, control: 0. }, open);
            if now != open {
                s.open = now.then(|| program.to_string());
            }
            if !now {
                continue;
            }
            for r in own {
                let window = if r.title.is_empty() { tr("Window without a fixed title", "Ventana sin título fijo").to_string() } else { short(&r.title) };
                let mut desc = days_ago(r.seen);
                if !r.blocked.is_empty() {
                    desc = format!("{desc}  ·  {}", count(r.blocked.len(), ("time closed", "vez cerrada"), ("times closed", "veces cerrada")));
                }
                let at = cards::card(ui, c, &Card { glyph: None, title: &window, desc: &desc, control: 40. });
                ui.label = (format!("{title}: {window}"), desc.clone());
                if ui.toggle(id_of(1, ("popup", r.key())), at.right(), at.cy(), r.on, true) {
                    flip = Some((r.program.clone(), r.class.clone(), r.title.clone(), !r.on));
                }
                ui.label = Default::default();
            }
        }

        c.y += 8.;
        let what = Card { glyph: Some('\u{E74D}'), title: tr("Forget this list", "Olvidar esta lista"), desc: tr("What was seen and what you chose.", "Lo visto y lo que elegiste."), control: 0. };
        let ask = id_of(1, "forget pop-ups?");
        if cards::action(ui, c, what, tr("Forget", "Olvidar"), Kind::Standard, true) {
            ui.open(ask, false);
            ui.set_focus(id_of(ask, ("button", 1usize)), ui.focus_ring);
        }
        let mut forget = false;
        if ui.is_open(ask) {
            let text = tr("No window will be closed until you choose it again.", "No se cerrará ninguna ventana hasta que vuelvas a elegirla.");
            let w = 460f32.min(ui.size.0 - 32.);
            let th = ui.paragraph_height(text, BODY, w - 48.);
            let buttons = [(tr("Forget", "Olvidar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
            let hit = ui.dialog(ask, tr("Forget the list?", "¿Olvidar la lista?"), w, th, &buttons, |ui, r| {
                ui.paragraph(text, BODY, r.x, r.y, r.w, ui.th.ink);
                ui.node(id_of(ask, "text"), r, Role::Text, text, true, 0);
            });
            if let Some(i) = hit {
                ui.close_popup();
                forget = i == 0;
            }
        }

        if flip.is_none() && !forget {
            return;
        }
        // The list is read again first: the one in the notification area adds to it.
        let saved = popups::edit(&self.world.dir, |rules| {
            if forget {
                rules.clear();
            }
            if let Some((program, class, title, on)) = &flip
                && let Some(rule) = rules.iter_mut().find(|r| r.key() == (program, class, title))
            {
                rule.on = *on;
            }
        });
        match saved {
            Ok(rules) => (self.popups.rules, self.popups.error) = (Some(rules), None),
            Err(e) => self.popups.error = Some(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::{click, start, world}, *};

    #[test]
    fn a_window_is_chosen_and_the_list_forgotten() {
        let dir = sys::test_dir("window-popups");
        let settings = dir.join("settings");
        popups::edit(&settings, |r| r.push(Rule { program: "ad.exe".into(), class: "Sample".into(), title: "Deal".into(), name: "Sample Shop".into(), seen: today(), ..Default::default() })).unwrap();
        let mut view = App::new(world(&dir), None);
        view.page = Page::Popups;
        let mut ui = start(&mut view, (PANEL.0, 2000.));
        click(&mut ui, &mut view, "Close pop-ups");
        assert!(Settings::load(&settings).on(Flag::BlockPopups));
        click(&mut ui, &mut view, "Sample Shop");
        click(&mut ui, &mut view, "Sample Shop: Deal");
        assert!(popups::load(&settings)[0].on);
        click(&mut ui, &mut view, "Forget this list: Forget");
        assert_eq!(ui.focus, super::super::tests::find(&ui, "Cancel").id);
        click(&mut ui, &mut view, "Forget");
        assert!(popups::load(&settings).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    use crate::app::PANEL;
}
