//! The pieces pages are made of, with the look of Windows 11's Settings.
use super::*;

const HEIGHT: f32 = 68.;
const PAD: f32 = 16.;
/// Where the text starts in a card with an icon.
const INDENT: f32 = 58.;

/// The column of cards being laid out; `y` is where the next one goes.
pub struct Col {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    /// How solid the page is while it comes in.
    pub fade: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Card<'a> {
    pub glyph: Option<char>,
    pub title: &'a str,
    pub desc: &'a str,
    /// Room for the control at the right.
    pub control: f32,
}

/// Draws a card and returns the place for its control, which is named after the card.
pub fn card(ui: &mut Ui, c: &mut Col, card: &Card) -> Rect {
    let text_x = c.x + if card.glyph.is_some() { INDENT } else { PAD };
    let right = c.x + c.w - PAD;
    let beside = right - text_x - if card.control > 0. { card.control + 24. } else { 0. };
    // Without enough room the control goes below the text.
    let below = card.control > 56. && beside < 180.;
    let text_w = if below { right - text_x } else { beside };
    let title = if card.glyph.is_some() { STRONG } else { BODY };
    let (h1, h2) = (ui.paragraph_height(card.title, title, text_w), ui.paragraph_height(card.desc, CAPTION, text_w));
    let r = panel(ui, c, (h1 + h2 + 28. + if below { ROW + 8. } else { 0. }).max(HEIGHT));
    let area = r.h - if below { ROW + 8. } else { 0. };
    if let Some(g) = card.glyph {
        ui.icon(g, 22., r.x + 29., r.y + area / 2., ui.th.ink);
    }
    let y = r.y + (area - h1 - h2) / 2.;
    ui.paragraph(card.title, title, text_x, y, text_w, ui.th.ink);
    if !card.desc.is_empty() {
        ui.paragraph(card.desc, CAPTION, text_x, y + h1, text_w, ui.th.ink2);
    }
    ui.label = (card.title.to_string(), card.desc.to_string());
    if below { rect(text_x, r.bottom() - ROW - 12., card.control.min(text_w), ROW) } else { rect(right - card.control, r.cy() - ROW / 2., card.control, ROW) }
}

/// A card with a list of choices. Returns the one picked.
pub fn choice(ui: &mut Ui, c: &mut Col, what: Card, options: &[&str], chosen: usize) -> Option<usize> {
    let id = ui.id(what.title);
    let control = ui.dropdown_width(options);
    let at = card(ui, c, &Card { control, ..what });
    let picked = ui.dropdown(id, at, options, Some(chosen), true);
    ui.label = Default::default();
    picked
}

/// A card that is a button, with the sign of what it does at the right.
pub fn link_card(ui: &mut Ui, c: &mut Col, what: Card, sign: char) -> bool {
    let (id, top) = (ui.id(what.title), c.y);
    card(ui, c, &Card { control: 20., ..what });
    let r = rect(c.x, top, c.w, c.y - top - GAP);
    ui.label = (what.title.to_string(), what.desc.to_string());
    let st = ui.node(id, r, Role::Button, what.title, true, 0);
    ui.label = Default::default();
    ui.touch(id, r, 4., st);
    let t = ui.anim(id_of(id, "lean"), st.hover as u8 as f32, 200.);
    ui.icon(sign, 12., r.right() - 24. + 3. * t, r.cy(), ui.lit(t));
    ui.ring(st, r, 4.);
    ui.clicked(id)
}

/// Between a card and the next.
const GAP: f32 = 3.;

/// A card that shows or hides what follows. Returns whether it is open now.
pub fn expander(ui: &mut Ui, c: &mut Col, what: Card, open: bool) -> bool {
    ui.fade = c.fade;
    let (id, top) = (ui.id(("expander", what.title)), c.y);
    card(ui, c, &Card { control: 20., ..what });
    let r = rect(c.x, top, c.w, c.y - top - GAP);
    ui.label = Default::default();
    let st = ui.node(id, r, Role::Expander(open), what.title, true, 0);
    ui.touch(id, r, 4., st);
    let t = ui.anim(id_of(id, "open"), open as u8 as f32, 220.);
    ui.glyph('\u{E70D}', 12., r.right() - 24., r.cy(), ui.th.ink, std::f32::consts::PI * t, 1.);
    ui.ring(st, r, 4.);
    if open {
        // What it holds comes out from under it, until the next group.
        ui.fade = c.fade * t;
        c.y -= 14. * (1. - t);
    }
    open != ui.clicked(id)
}

/// A card with a switch. Returns whether it was flipped.
pub fn switch(ui: &mut Ui, c: &mut Col, what: Card, on: bool, enabled: bool) -> bool {
    let id = ui.id(("switch", what.title));
    let at = card(ui, c, &Card { control: 40., ..what });
    let flipped = ui.toggle(id, at.right(), at.cy(), on, enabled);
    ui.label = Default::default();
    flipped
}

/// A card with a button at the right. Returns whether it was pressed.
pub fn action(ui: &mut Ui, c: &mut Col, what: Card, label: &str, kind: Kind, enabled: bool) -> bool {
    let id = ui.id(("action", what.title));
    let control = ui.button_width(label, None);
    let at = card(ui, c, &Card { control, ..what });
    let pressed = ui.button(id, at, label, None, kind, enabled);
    ui.label = Default::default();
    pressed
}

/// The background of a row with contents of its own.
pub fn panel(ui: &mut Ui, c: &mut Col, height: f32) -> Rect {
    let r = rect(c.x, c.y, c.w, height);
    ui.card(r);
    c.y += height + GAP;
    r
}

/// Title of a group of cards.
pub fn group(ui: &mut Ui, c: &mut Col, title: &str) {
    ui.label = Default::default();
    ui.fade = c.fade;
    c.y += 20.;
    ui.heading(title, HEADING, c.x + 1., c.y + HEADING.line() / 2., c.w);
    c.y += HEADING.line() + 8.;
}

/// Small print from the current place down.
pub fn note(ui: &mut Ui, c: &mut Col, text: &str) {
    let h = ui.paragraph(text, BODY, c.x + 1., c.y, c.w - 2., ui.th.ink2);
    ui.node(ui.id(("note", text)), rect(c.x, c.y, c.w, h), Role::Text, text, true, 0);
    c.y += h + 14.;
}

/// Text on a card.
pub fn plain(ui: &mut Ui, c: &mut Col, text: &str) {
    let h = ui.paragraph_height(text, BODY, c.w - 2. * PAD);
    let r = panel(ui, c, h + 28.);
    ui.paragraph(text, BODY, r.x + PAD, r.y + 14., r.w - 2. * PAD, ui.th.ink2);
    ui.node(ui.id(("plain", text)), r, Role::Text, text, true, 0);
}

/// A colored strip with something the user should know.
pub fn info(ui: &mut Ui, c: &mut Col, tone: Tone, text: &str) {
    ui.label = Default::default();
    c.y += ui.info(c.x, c.y, c.w, tone, text) + 8.;
}

/// Text in the middle, in as many lines as it needs.
pub fn middle(ui: &mut Ui, c: &mut Col, text: &str, style: Style, ink: Argb) {
    let l = ui.text.layout(text, Style { wrap: Wrap::Words, ..style }, c.w);
    ui.put(&l, c.x + (c.w - l.w) / 2., c.y, ink);
    ui.node(ui.id(("middle", text)), rect(c.x, c.y, c.w, l.h), Role::Text, text, true, 0);
    c.y += l.h;
}

/// A large ring that turns, with what is being done under it.
pub fn busy(ui: &mut Ui, c: &mut Col, glyph: char, title: &str, desc: &str) {
    const R: f32 = 42.;
    ui.label = Default::default();
    c.y += 18.;
    ui.busy_ring(c.x + c.w / 2., c.y + R, R, 4., Some(glyph));
    c.y += 2. * R + 18.;
    middle(ui, c, title, Style { size: 17., ..TITLE }, ui.th.ink);
    c.y += 4.;
    middle(ui, c, desc, CAPTION, ui.th.ink2);
    c.y += 16.;
}

/// A list on its way.
pub fn reading(ui: &mut Ui, c: &mut Col) {
    let text = tr("Reading…", "Leyendo…");
    c.y += 24.;
    ui.busy_ring(c.x + c.w / 2., c.y + 14., 14., 3., None);
    c.y += 40.;
    middle(ui, c, text, BODY, ui.th.ink2);
    c.y += 14.;
}
