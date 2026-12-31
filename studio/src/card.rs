//! A dialog with a heading, a cross and buttons under a line, as in `docs/oynachalar.html`, and the small parts such dialogs are made of.
use crate::icons;
use crate::look::{self, Look, bold, icon_button, sans};
use eframe::egui::{self, Align, Context, CornerRadius, Frame, Id, Layout, Margin, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

/// How wide the names of rows are.
const NAMES: f32 = 128.0;
/// Shows the dialog; true: it is closed by the cross, by Esc or by a click beside it. The buttons of `foot` go from the right.
pub fn card(ctx: &Context, l: &Look, id: &str, title: &str, width: f32, body: impl FnOnce(&mut Ui), foot: impl FnOnce(&mut Ui)) -> bool {
    let mut no = false;
    let frame = Frame::popup(&ctx.global_style()).fill(l.bg).stroke(Stroke::new(1.0, l.line)).corner_radius(10).inner_margin(0);
    let m = egui::Modal::new(Id::unique(id)).frame(frame).show(ctx, |ui| {
        ui.set_width(width.min(ctx.content_rect().width() - 24.0));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        look::text(ui, pos2(r.left() + 20.0, r.center().y), title, bold(16.0), l.text, r.width() - 70.0);
        // it is the last one that Tab comes to
        let cross = Rect::from_center_size(pos2(r.right() - 24.0, r.center().y), vec2(32.0, 32.0));
        Frame::NONE.inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 16 }).show(ui, body);

        look::rule(ui, ui.available_rect_before_wrap(), l);
        Frame::NONE.inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), foot));
        ui.scope_builder(UiBuilder::new().max_rect(cross), |ui| no = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false).clicked());
    });
    no || m.should_close()
}
/// The name of a row and what stands after it, in one line.
pub fn row<R>(ui: &mut Ui, l: &Look, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    look::text(ui, pos2(r.left(), r.center().y), name, sans(look::TEXT), l.muted, NAMES - 8.0);
    let rest = Rect::from_min_max(pos2(r.left() + NAMES, r.top()), r.max);
    ui.scope_builder(UiBuilder::new().max_rect(rest).layout(Layout::left_to_right(Align::Center)), add).inner
}
/// A quiet word between fields.
pub fn word(ui: &mut Ui, l: &Look, t: &str) { ui.label(RichText::new(t).color(l.muted)); }
/// A short field; one that is not understood has a red frame. True: Enter was pressed in it.
pub fn short(ui: &mut Ui, l: &Look, id: &str, name: &str, hint: &str, width: f32, good: bool, t: &mut String) -> bool {
    let r = ui.add(egui::TextEdit::singleline(t).id(Id::unique(id)).desired_width(width).margin(Margin::symmetric(10, 7)).hint_text(RichText::new(hint).color(l.muted)));
    if !good { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(1.0, l.err), StrokeKind::Inside); }
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    r.on_hover_text(name);
    enter
}
/// One of a few on a common ground: what was pressed.
pub fn choice(ui: &mut Ui, l: &Look, names: &[&str], on: usize) -> Option<usize> {
    let words: Vec<_> = names.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), sans(look::TEXT), l.text)).collect();
    let all: f32 = words.iter().map(|g| g.size().x).sum();
    let pad = ((ui.available_width() - 4.0 - all) / names.len() as f32 / 2.0).clamp(5.0, 14.0);
    let (r, ground) = ui.allocate_exact_size(vec2(all + pad * 2.0 * names.len() as f32 + 4.0, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, l.hover);
    let (mut x, mut hit) = (r.left() + 2.0, None);
    for (n, g) in words.into_iter().enumerate() {
        let b = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(g.size().x + pad * 2.0, 28.0));
        x = b.right();
        let e = ui.interact(b, ground.id.with(n), Sense::click());
        if n == on { ui.painter().rect(b, 6.0, l.bg, Stroke::new(1.0, l.line), StrokeKind::Inside); }
        ui.painter().galley_with_override_text_color(b.center() - g.size() / 2.0, g, if n == on || e.hovered() { l.text } else { l.muted });
        let e = picked(ui, l, e, Role::RadioButton, names[n], n == on);
        if e.clicked() { hit = Some(n) }
    }
    hit
}
/// The frame of what has the focus, and what a reader of the screen is told.
fn picked(ui: &Ui, l: &Look, r: Response, role: Role, name: &str, on: bool) -> Response {
    look::focus(ui, &r, l);
    let n = name.to_string();
    r.widget_info(move || egui::WidgetInfo::selected(role, true, on, &n));
    r
}
/// A day or a style that is on or off.
pub fn mark(ui: &mut Ui, l: &Look, t: RichText, name: &str, on: &mut bool) -> Response {
    let ink = match *on { true => l.acc, false => l.text };
    let g = egui::WidgetText::from(t.color(ink)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, sans(look::TEXT));
    let (r, mut e) = ui.allocate_exact_size(vec2((g.size().x + 20.0).max(32.0), 32.0), Sense::click());
    let (ground, edge) = match (*on, e.hovered()) { (true, _) => (l.sel, l.acc), (_, true) => (l.hover, l.line), _ => (l.bg, l.line) };
    ui.painter().rect(r, 6.0, ground, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
    if e.clicked() { *on = !*on; e.mark_changed() }
    picked(ui, l, e, Role::CheckBox, name, *on)
}
pub fn toggle(ui: &mut Ui, l: &Look, name: &str, on: &mut bool) -> Response {
    let (r, mut e) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if e.clicked() { *on = !*on; e.mark_changed() }
    let k = ui.ctx().animate_bool_with_time(e.id, *on, 0.12);
    ui.painter().rect_filled(r, CornerRadius::same(10), l.ctl.lerp_to_gamma(l.main, k));
    ui.painter().circle_filled(pos2(r.left() + 10.0 + 16.0 * k, r.center().y), 8.0, egui::Color32::WHITE);
    if e.has_focus() { ui.painter().rect_stroke(r.expand(3.0), 13.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let e = e.on_hover_text(name);
    let (n, y) = (name.to_string(), *on);
    e.widget_info(move || egui::WidgetInfo::selected(Role::CheckBox, true, y, &n));
    e
}
