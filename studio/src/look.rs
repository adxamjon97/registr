//! Colours, fonts and the small parts every place of the window is made of. The mockup is `docs/minimal.html`.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool, pub bg: Color32, pub side: Color32, pub line: Color32, pub text: Color32, pub muted: Color32, pub sel: Color32, pub hover: Color32,
    pub acc: Color32, pub main: Color32, pub ctl: Color32, pub err: Color32, pub warn: Color32, pub stop: Color32, pub point: Color32,
    /// Colours of code, by the numbers of `bsl`.
    pub code: [Color32; 7],
}
const fn c(x: u32) -> Color32 { Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8) }
pub const DARK: Look = Look {
    dark: true, bg: c(0x1e1f20), side: c(0x191a1b), line: c(0x2c2e30), text: c(0xdcdcdc), muted: c(0x9da1a5), sel: c(0x2c3533), hover: c(0x262829),
    acc: c(0x5bb8a6), main: c(0x1f7567), ctl: c(0x777c80), err: c(0xf0907c), warn: c(0xdcb14a), stop: c(0x3b3a20), point: c(0xe0503c),
    code: [c(0x7ab0e0), c(0xd3a07f), c(0xb5cea8), c(0x7da56f), c(0xdcd9a8), c(0xc99bd0), c(0x5bb8a6)],
};
pub const LIGHT: Look = Look {
    dark: false, bg: c(0xffffff), side: c(0xfafafa), line: c(0xe6e7e8), text: c(0x24272a), muted: c(0x63686d), sel: c(0xe2efec), hover: c(0xf1f2f3),
    acc: c(0x0b6b5d), main: c(0x0b6b5d), ctl: c(0x83888c), err: c(0xb3261e), warn: c(0x7a5c00), stop: c(0xfff4c4), point: c(0xd93a26),
    code: [c(0x1550b8), c(0x9a3324), c(0x08734a), c(0x2c6e2c), c(0x6d5320), c(0x8a2aa0), c(0x0b6b5d)],
};

pub fn sans(size: f32) -> FontId { FontId::proportional(size) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }
pub fn mono(size: f32) -> FontId { FontId::monospace(size) }
fn icons(size: f32) -> FontId { FontId::new(size, FontFamily::Name("icons".into())) }
/// The common sizes of text.
pub const TEXT: f32 = 14.0;
pub const SMALL: f32 = 12.0;
pub const ROW: f32 = 28.0;

fn install(ctx: &egui::Context) {
    let mut f = FontDefinitions::empty();
    for (n, b) in [("inter", registr::face::REGULAR), ("bold", registr::face::BOLD), ("mono", include_bytes!("../fonts/JetBrainsMono-Regular.ttf").as_slice()), ("icons", include_bytes!("../fonts/lucide.ttf"))] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
    }
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, list(&["inter", "mono"]));
    f.families.insert(FontFamily::Monospace, list(&["mono", "inter"]));
    f.families.insert(FontFamily::Name("bold".into()), list(&["bold", "mono"]));
    f.families.insert(FontFamily::Name("icons".into()), list(&["icons"]));
    ctx.set_fonts(f);
}
/// Fonts and colours of the window; false: they come with the next frame, there is nothing to draw with yet.
pub fn ready(ctx: &egui::Context, dark: bool) -> bool {
    let id = egui::Id::unique("look");
    let was: Option<bool> = ctx.data(|d| d.get_temp(id));
    if was == Some(dark) { return true }
    if was.is_none() { install(ctx) }
    apply(ctx, of(dark));
    ctx.data_mut(|d| d.insert_temp(id, dark));
    ctx.request_repaint();
    was.is_some()
}
pub fn of(dark: bool) -> &'static Look { if dark { &DARK } else { &LIGHT } }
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
fn focus(ui: &Ui, r: &Response, l: &Look) { if r.has_focus() { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); } }
fn named(r: Response, kind: egui::Role, name: &str) -> Response { let n = name.to_string(); r.widget_info(move || egui::WidgetInfo::labeled(kind, true, &n)); r }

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
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 48.0, 32.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, if resp.hovered() { l.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { l.main });
    icon(ui, pos2(r.left() + 20.0, r.center().y), i, 17.0, Color32::WHITE);
    ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, Color32::WHITE);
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
/// An action in the text: an icon and a word.
pub fn link(ui: &mut Ui, l: &Look, i: &str, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.acc);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 32.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, pos2(r.left() + 10.0, r.center().y), i, 15.0, l.acc);
    ui.painter().galley(pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g, l.acc);
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, label)
}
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
pub struct Line<'a> { pub depth: usize, /** Has something under it; true: open. */ pub fold: Option<bool>, pub icon: &'a str, pub tint: Option<Color32>, pub label: &'a str, pub note: &'a str, pub on: bool }
/// A line of a list or a tree.
pub fn line(ui: &mut Ui, l: &Look, x: Line) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(r) { return resp }
    if x.on || resp.hovered() { ui.painter().rect_filled(r, 6.0, if x.on { l.sel } else { l.hover }); }
    let y = r.center().y;
    let mut at = r.left() + 8.0 + x.depth as f32 * 16.0;
    if let Some(open) = x.fold { icon(ui, pos2(at + 6.0, y), if open { crate::icons::CHEVRON_DOWN } else { crate::icons::CHEVRON_RIGHT }, 13.0, l.muted); at += 20.0 }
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
pub fn rule(ui: &Ui, r: Rect, l: &Look) { ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.line)); }
