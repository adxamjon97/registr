//! Colours, fonts and the small parts every place of the window is made of. The mockup is `docs/minimal.html`.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool, pub bg: Color32, pub side: Color32, pub line: Color32, pub text: Color32, pub muted: Color32, pub sel: Color32, pub hover: Color32,
    pub acc: Color32, pub main: Color32, pub ctl: Color32, pub err: Color32, pub warn: Color32, pub stop: Color32, pub point: Color32, /** The ground of lines that go away and that come. */ pub gone: Color32, pub come: Color32,
    /// Colours of code, by the numbers of `bsl`.
    pub code: [Color32; 7],
    /// Colours of depth, in a circle: lines of levels and brackets.
    pub deep: [Color32; 4], /** How strong the ground of a level is: `LEVELS` go there as they are. */ pub tint: f32,
}
const fn c(x: u32) -> Color32 { Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8) }
/// Colours of levels of indent.
pub const LEVELS: [Color32; 4] = [c(0xffd700), c(0x4cc38a), c(0xda70d6), c(0x179fff)];
pub const DARK: Look = Look {
    dark: true, bg: c(0x1e1f20), side: c(0x191a1b), line: c(0x2c2e30), text: c(0xdcdcdc), muted: c(0x9da1a5), sel: c(0x2c3533), hover: c(0x262829),
    acc: c(0x5bb8a6), main: c(0x1f7567), ctl: c(0x777c80), err: c(0xf0907c), warn: c(0xdcb14a), stop: c(0x3b3a20), point: c(0xe0503c), gone: c(0x3b2f2d), come: c(0x2d342d),
    code: [c(0x7ab0e0), c(0xd3a07f), c(0xb5cea8), c(0x7da56f), c(0xdcd9a8), c(0xc99bd0), c(0x5bb8a6)],
    deep: LEVELS, tint: 0.07,
};
pub const LIGHT: Look = Look {
    dark: false, bg: c(0xffffff), side: c(0xfafafa), line: c(0xe6e7e8), text: c(0x24272a), muted: c(0x63686d), sel: c(0xe2efec), hover: c(0xf1f2f3),
    acc: c(0x0b6b5d), main: c(0x0b6b5d), ctl: c(0x83888c), err: c(0xb3261e), warn: c(0x7a5c00), stop: c(0xfff4c4), point: c(0xd93a26), gone: c(0xf5dfdd), come: c(0xdce8dc),
    code: [c(0x1550b8), c(0x9a3324), c(0x08734a), c(0x2c6e2c), c(0x6d5320), c(0x8a2aa0), c(0x0b6b5d)],
    // the same four, dark enough to be read on white
    deep: [c(0x8a6a00), c(0x0f7a4c), c(0xa3309f), c(0x0b63c4)], tint: 0.14,
};

pub fn sans(size: f32) -> FontId { FontId::proportional(size) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }
pub fn mono(size: f32) -> FontId { FontId::monospace(size) }
pub fn icons(size: f32) -> FontId { FontId::new(size, FontFamily::Name("icons".into())) }
/// The common sizes of text.
pub const TEXT: f32 = 14.0;
pub const SMALL: f32 = 12.0;
pub const ROW: f32 = 28.0;

/// The fonts of the window.
pub fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::empty();
    for (n, b) in [("inter", registr::face::REGULAR), ("bold", registr::face::BOLD), ("mono", include_bytes!("../fonts/JetBrainsMono-Regular.ttf").as_slice()), ("icons", include_bytes!("../fonts/lucide.ttf"))] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
    }
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, list(&["inter", "mono"]));
    f.families.insert(FontFamily::Monospace, list(&["mono", "inter"]));
    f.families.insert(FontFamily::Name("bold".into()), list(&["bold", "mono"]));
    f.families.insert(FontFamily::Name("icons".into()), list(&["icons"]));
    f
}
/// Fonts and colours of the window; false: they come with the next frame, there is nothing to draw with yet.
pub fn ready(ctx: &egui::Context, dark: bool) -> bool {
    let id = egui::Id::unique("look");
    let now = (dark, DRESSED.load(std::sync::atomic::Ordering::Relaxed));
    let was: Option<(bool, usize)> = ctx.data(|d| d.get_temp(id));
    if was == Some(now) { return true }
    if was.is_none() { ctx.set_fonts(fonts()) }
    apply(ctx, of(dark));
    ctx.data_mut(|d| d.insert_temp(id, now));
    ctx.request_repaint();
    was.is_some()
}
/// Colours of a theme that is on, for the light window and for the dark one.
static WORN: std::sync::RwLock<[Option<&'static Look>; 2]> = std::sync::RwLock::new([None; 2]);
/// Grows with each change of a theme.
static DRESSED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn of(dark: bool) -> &'static Look { WORN.read().ok().and_then(|worn| worn[usize::from(dark)]).unwrap_or(if dark { &DARK } else { &LIGHT }) }
/// Puts the colours of a theme on, `None` takes them off.
pub fn dress(dark: bool, look: Option<Look>) {
    let Ok(mut worn) = WORN.write() else { return };
    let place = &mut worn[usize::from(dark)];
    if place.is_none() && look.is_none() { return }
    // a theme is changed by hand, so a few of them stay in memory
    *place = look.map(|look| &*Box::leak(Box::new(look)));
    DRESSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
fn apply(ctx: &egui::Context, l: &Look) {
    ctx.set_theme(if l.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.4;
        s.spacing.item_spacing = vec2(8.0, 0.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.menu_margin = 4.into();
        for (t, size) in [(egui::TextStyle::Body, TEXT), (egui::TextStyle::Button, TEXT), (egui::TextStyle::Small, SMALL)] { s.text_styles.insert(t, sans(size)); }
        s.text_styles.insert(egui::TextStyle::Monospace, mono(TEXT));
        let v = &mut s.visuals;
        (v.dark_mode, v.panel_fill, v.window_fill, v.extreme_bg_color, v.text_edit_bg_color) = (l.dark, l.side, l.side, l.bg, Some(l.bg));
        v.override_text_color = Some(l.text);
        v.weak_text_color = Some(l.muted);
        v.window_stroke = Stroke::new(1.0, l.ctl);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.selection.bg_fill = l.acc.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, l.acc);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, l.line);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(6);
            w.expansion = 0.0;
            w.bg_stroke = Stroke::new(1.0, l.line);
            (w.bg_fill, w.weak_bg_fill) = (l.hover, l.hover);
            w.fg_stroke = Stroke::new(1.0, l.text);
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, l.ctl);
    });
}

/// The font keeps a place for tails of letters: the icon is moved down by it to stand on the line of the text.
pub fn icon(ui: &Ui, at: egui::Pos2, i: &str, size: f32, color: Color32) { ui.painter().text(at + vec2(0.0, size * 0.07), Align2::CENTER_CENTER, i, icons(size), color); }
/// The square of a flag. The mark is drawn by lines: a letter of a font never stands exactly in the middle.
pub fn flag(ui: &Ui, l: &Look, at: egui::Pos2, on: bool, hot: bool, live: bool) {
    let p = ui.painter();
    // whole points keep the edges sharp
    let b = egui::emath::GuiRounding::round_ui(egui::Rect::from_center_size(at, Vec2::splat(18.0)));
    let (fill, line) = match (on, live) { (true, true) => (l.main, l.main), (true, false) => (l.muted, l.muted), (false, _) => (if hot && live { l.hover } else { l.bg }, if hot && live { l.text } else { l.ctl }) };
    p.rect(b, 4.0, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    if !on { return }
    let c = b.center();
    let v = [c + vec2(-4.5, 0.25), c + vec2(-1.5, 3.25), c + vec2(4.5, -3.25)];
    let ink = if live { Color32::WHITE } else { l.bg };
    p.line(v.to_vec(), Stroke::new(2.0, ink));
    for e in v { p.circle_filled(e, 1.0, ink); }
}
/// A flag with its words, or alone in the middle of the width when there are none.
pub fn check(ui: &mut Ui, l: &Look, on: &mut bool, label: &str, ink: Color32) -> Response {
    let wide = ui.available_width();
    let g = (!label.is_empty()).then(|| ui.painter().layout(label.into(), sans(TEXT), ink, (wide - 26.0).max(40.0)));
    let size = g.as_ref().map_or(vec2(wide, 32.0), |g| vec2(26.0 + g.size().x, g.size().y.max(32.0)));
    let (r, mut e) = ui.allocate_exact_size(size, Sense::click());
    if e.clicked() { *on = !*on; e.mark_changed() }
    let at = egui::pos2(if g.is_some() { r.left() + 9.0 } else { r.center().x }, r.center().y);
    flag(ui, l, at, *on, e.hovered(), ui.is_enabled());
    if e.has_focus() { ui.painter().rect_stroke(egui::Rect::from_center_size(at, Vec2::splat(24.0)), 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
    if let Some(g) = g { ui.painter().galley(egui::pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, ink); }
    let (n, y, live) = (label.to_string(), *on, ui.is_enabled());
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, live, y, &n));
    e
}
pub fn focus(ui: &Ui, r: &Response, l: &Look) { if r.has_focus() { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); } }
pub fn named(r: Response, kind: egui::Role, name: &str) -> Response { let n = name.to_string(); r.widget_info(move || egui::WidgetInfo::labeled(kind, true, &n)); r }
/// A flag of a card: what it is about, its words and a switch.
pub fn switch(ui: &mut Ui, l: &Look, on: &mut bool, pic: &str, label: &str) -> Response {
    let left = if pic.is_empty() { 0.0 } else { 27.0 };
    let room = (ui.available_width() - left - 46.0).max(20.0);
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text);
    let wide = g.size().x.min(room);
    let (r, mut e) = ui.allocate_exact_size(vec2(left + wide + 46.0, 36.0), Sense::click());
    if e.clicked() { *on = !*on; e.mark_changed() }
    let live = ui.is_enabled();
    if !pic.is_empty() { icon(ui, pos2(r.left() + 9.0, r.center().y), pic, 17.0, l.muted) }
    text(ui, pos2(r.left() + left, r.center().y), label, sans(TEXT), l.text, room);
    let b = Rect::from_min_size(pos2(r.left() + left + wide + 10.0, r.center().y - 10.0), vec2(36.0, 20.0));
    let k = ui.ctx().animate_bool_with_time(e.id, *on, 0.12);
    ui.painter().rect_filled(b, 10.0, if !live { l.line } else { l.ctl.lerp_to_gamma(l.main, k) });
    ui.painter().circle_filled(pos2(b.left() + 10.0 + 16.0 * k, b.center().y), 8.0, Color32::WHITE);
    if e.has_focus() { ui.painter().rect_stroke(b.expand(3.0), 13.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
    let (n, y) = (label.to_string(), *on);
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, live, y, &n));
    e
}
/// The state of a thing beside its title. In a narrow window only the icon is seen.
pub fn badge(ui: &mut Ui, l: &Look, pic: &str, t: &str, ink: Color32, words: bool) -> Response {
    let g = ui.painter().layout_no_wrap(t.into(), bold(13.0), ink);
    let (r, e) = ui.allocate_exact_size(vec2(if words { g.size().x + 42.0 } else { 26.0 }, 32.0), Sense::hover());
    let r = Rect::from_center_size(r.center(), vec2(r.width(), 26.0));
    ui.painter().rect_filled(r, 13.0, l.sel);
    icon(ui, pos2(if words { r.left() + 16.0 } else { r.center().x }, r.center().y), pic, 16.0, ink);
    if words { ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, ink); }
    let e = named(e, egui::Role::Label, t);
    if words { e } else { e.on_hover_text(t) }
}
/// Whether a document is posted.
pub fn posted(ui: &mut Ui, l: &Look, yes: bool, words: bool) { badge(ui, l, if yes { crate::icons::CIRCLE_CHECK } else { crate::icons::CIRCLE_DASHED }, if yes { t!("Проведён") } else { t!("Не проведён") }, if yes { l.acc } else { l.warn }, words); }
/// How wide a button with these words is.
pub fn button_width(ui: &Ui, t: &str) -> f32 { ui.painter().layout_no_wrap(t.into(), bold(TEXT), Color32::WHITE).size().x + 28.0 }

/// A button of one icon; its name is seen on hover.
pub fn icon_button(ui: &mut Ui, l: &Look, i: &str, name: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    if on || resp.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    icon(ui, r.center(), i, 18.0, if on { l.acc } else if resp.hovered() { l.text } else { l.muted });
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, name).on_hover_text(name)
}
/// The one filled button of a window.
pub fn main_button(ui: &mut Ui, l: &Look, i: &str, label: &str, hint: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), bold(TEXT), Color32::WHITE);
    // without an icon the words stand in the middle
    let left = if i.is_empty() { 14.0 } else { 36.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + left + if i.is_empty() { 14.0 } else { 12.0 }, 32.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, if resp.hovered() { l.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { l.main });
    icon(ui, pos2(r.left() + 20.0, r.center().y), i, 17.0, Color32::WHITE);
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, Color32::WHITE);
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.text), egui::StrokeKind::Inside); }
    let resp = named(resp, egui::Role::Button, label);
    if hint.is_empty() { resp } else { resp.on_hover_text(hint) }
}
/// A button with a frame: the second choice beside the filled one.
pub fn plain_button(ui: &mut Ui, l: &Look, i: &str, label: &str, hint: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), bold(TEXT), l.text);
    let left = if i.is_empty() { 14.0 } else { 36.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + left + 14.0, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if resp.hovered() { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, l.ctl), egui::StrokeKind::Inside);
    if !i.is_empty() { icon(ui, pos2(r.left() + 20.0, r.center().y), i, 17.0, l.text) }
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, l.text);
    focus(ui, &resp, l);
    let resp = named(resp, egui::Role::Button, label);
    if hint.is_empty() { resp } else { resp.on_hover_text(hint) }
}
/// A small thing to press with an icon: a filter, a command that is often needed. `on`: it is chosen.
pub fn chip(ui: &mut Ui, l: &Look, i: &str, label: &str, on: bool) -> Response { tile(ui, l, i, label, on, 32.0) }
pub fn tile(ui: &mut Ui, l: &Look, i: &str, label: &str, on: bool, high: f32) -> Response {
    let mut j = egui::text::LayoutJob::single_section(label.into(), egui::TextFormat { font_id: sans(TEXT), color: l.text, ..Default::default() });
    j.wrap = egui::text::TextWrapping::truncate_at_width(260.0);
    let g = ui.painter().layout_job(j);
    let (left, size) = (high + 2.0, high / 2.0);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + left + high * 0.35, high), Sense::click());
    let edge = if on { l.sel } else if resp.hovered() { l.ctl } else { l.line };
    ui.painter().rect(r, 6.0, if on { l.sel } else { Color32::TRANSPARENT }, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    icon(ui, pos2(r.left() + high * 0.56, r.center().y), i, size, if on || high > 32.0 { l.acc } else { l.muted });
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, l.text);
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, label)
}
/// An action in the text: an icon and a word.
pub fn link(ui: &mut Ui, l: &Look, i: &str, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.acc);
    let left = if i.is_empty() { 0.0 } else { 22.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + left + 8.0, 32.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, pos2(r.left() + 10.0, r.center().y), i, 15.0, l.acc);
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, l.acc);
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, label)
}
/// A day as the language of the window writes it.
pub fn day(t: i64) -> String { registr::tr::lang().day(t) }
pub fn caption(ui: &mut Ui, l: &Look, t: &str) { ui.label(egui::RichText::new(t).size(SMALL).color(l.muted)); }
/// Text in one line, cut with «…» when it is longer than `width`. Returns its width.
pub fn text(ui: &Ui, at: egui::Pos2, t: &str, font: FontId, color: Color32, width: f32) -> f32 {
    let mut j = egui::text::LayoutJob::single_section(t.into(), egui::TextFormat { font_id: font, color, ..Default::default() });
    j.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let g = ui.painter().layout_job(j);
    let s = g.size();
    ui.painter().galley(pos2(at.x, at.y - s.y / 2.0), g, color);
    s.x
}
#[derive(Default, Clone, Copy)]
pub struct Line<'a> { pub depth: usize, /** Has something under it; true: open. */ pub fold: Option<bool>, /** Nothing is under it, but its name stands with those that have the mark. */ pub leaf: bool, pub icon: &'a str, pub tint: Option<Color32>, pub label: &'a str, pub note: &'a str, pub on: bool }
/// A line of a list or a tree.
pub fn line(ui: &mut Ui, l: &Look, x: Line) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(r) { return resp }
    if x.on || resp.hovered() { ui.painter().rect_filled(r, 6.0, if x.on { l.sel } else { l.hover }); }
    let y = r.center().y;
    let mut at = r.left() + 8.0 + x.depth as f32 * 16.0;
    if let Some(open) = x.fold { icon(ui, pos2(at + 6.0, y), if open { crate::icons::CHEVRON_DOWN } else { crate::icons::CHEVRON_RIGHT }, 13.0, l.muted); at += 20.0 }
    if x.leaf { at += 20.0 }
    if !x.icon.is_empty() { icon(ui, pos2(at + 8.0, y), x.icon, 16.0, x.tint.unwrap_or(if x.on { l.acc } else { l.muted })); at += 24.0 }
    let mut right = r.right() - 8.0;
    if !x.note.is_empty() {
        let g = ui.painter().layout_no_wrap(x.note.into(), sans(SMALL), l.muted);
        // a long note gives way to the name
        let w = g.size().x.min((right - at) * 0.5);
        text(ui, pos2(right - w, y), x.note, sans(SMALL), l.muted, w + 1.0);
        right -= w + 8.0;
    }
    text(ui, pos2(at, y), x.label, sans(TEXT), l.text, right - at);
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, x.label)
}
pub fn heading(ui: &mut Ui, l: &Look, t: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    text(ui, pos2(r.left() + 8.0, r.center().y), t, bold(SMALL), l.muted, r.width() - 16.0);
}
/// A field for one line of text with a hint inside.
pub fn field(ui: &mut Ui, l: &Look, id: &str, hint: &str, t: &mut String) -> Response {
    ui.add(egui::TextEdit::singleline(t).id(egui::Id::unique(id)).hint_text(egui::RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7)))
}
/// The way to a page: names of what lies under it. `to`: the one that was pressed.
#[derive(Default)]
pub struct Trail { pub names: Vec<String>, pub to: Option<usize> }
/// The names stand before the title in a heading; of a long way the last two are seen, others are in a menu.
pub fn trail(ui: &mut Ui, l: &Look, x: &mut Trail) {
    const SEEN: usize = 2;
    // a narrow window has place only for the menu
    let from = if ui.available_width() < 560.0 { x.names.len() } else if x.names.len() > SEEN + 1 { x.names.len() - SEEN } else { 0 };
    let next = |ui: &mut Ui| { let (r, _) = ui.allocate_exact_size(vec2(8.0, 32.0), Sense::hover()); icon(ui, r.center(), crate::icons::CHEVRON_RIGHT, 14.0, l.muted); };
    if from > 0 {
        let m = icon_button(ui, l, crate::icons::ELLIPSIS, t!("Весь путь"), false);
        egui::Popup::menu(&m).width(260.0).show(|ui| for (n, t) in x.names[..from].iter().enumerate() { if line(ui, l, Line { label: t, ..Default::default() }).clicked() { x.to = Some(n); ui.close() } });
        next(ui);
    }
    let most = (ui.available_width() * 0.2).clamp(60.0, 240.0);
    for n in from..x.names.len() { if step(ui, l, &x.names[n], most).clicked() { x.to = Some(n) } next(ui) }
}
/// One name of a way: pressed, it goes there.
pub fn step(ui: &mut Ui, l: &Look, t: &str, most: f32) -> Response {
    let mut j = egui::text::LayoutJob::single_section(t.into(), egui::TextFormat { font_id: sans(TEXT + 1.0), color: l.muted, ..Default::default() });
    j.wrap = egui::text::TextWrapping::truncate_at_width(most);
    let g = ui.painter().layout_job(j);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 28.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    ui.painter().galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, l.muted);
    focus(ui, &resp, l);
    named(resp, egui::Role::Link, t).on_hover_text(t)
}
/// The title of a page after its way; `right`: the place of the buttons. A long one goes without the name of its kind, the number is what tells one document from another.
pub fn title_of(ui: &mut Ui, t: &str, kind: &str, right: f32) {
    let wide = ui.painter().layout_no_wrap(t.into(), bold(20.0), Color32::PLACEHOLDER).size().x;
    let own = t.strip_prefix(kind).map(str::trim_start).filter(|own| !own.is_empty() && !kind.is_empty() && wide > (ui.available_width() - right).max(80.0));
    title(ui, own.unwrap_or(t), right)
}
/// The words, or the short ones when there is no room for them.
pub fn fitting(ui: &Ui, words: String, size: f32, room: f32, short: impl FnOnce() -> String) -> String {
    let wide = ui.painter().layout_no_wrap(words.clone(), bold(size), Color32::PLACEHOLDER).size().x;
    if wide > room { short() } else { words }
}
/// The title as it is.
pub fn title(ui: &mut Ui, t: &str, right: f32) { let w = (ui.available_width() - right).max(80.0); ui.allocate_ui(vec2(w, 32.0), |ui| ui.add(egui::Label::new(egui::RichText::new(t).font(bold(20.0))).truncate())); }
/// The search in a heading: as wide as the place allows. Nothing is drawn where there is no place.
pub fn search(ui: &mut Ui, l: &Look, t: &mut String) {
    let w = (ui.available_width() - 220.0).min(260.0);
    if w < 100.0 { return }
    ui.allocate_ui(vec2(w, 32.0), |ui| field(ui, l, "find", t!("Найти, Ctrl+F"), t));
}
pub fn rule(ui: &Ui, r: Rect, l: &Look) { ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.line)); }
