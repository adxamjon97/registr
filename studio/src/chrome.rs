//! The frame of the window is ours: one narrow bar holds the name, the tabs and the three buttons of the window.
use crate::icons;
use crate::look::{icon, Look};
use eframe::egui::{self, vec2, Color32, Context, CursorIcon, Id, PointerButton, Rect, ResizeDirection as To, Sense, Stroke, Ui, ViewportCommand};
use std::sync::OnceLock;

pub const HEIGHT: f32 = 40.0;
const BUTTON: f32 = 46.0;
/// So near to the side of the window it is taken to change the size.
const EDGE: f32 = 5.0;

/// macOS keeps its own buttons; with `REGISTR_FRAME=system` every system does.
pub fn own() -> bool {
    static OWN: OnceLock<bool> = OnceLock::new();
    *OWN.get_or_init(|| !cfg!(target_os = "macos") && std::env::var("REGISTR_FRAME").map_or(true, |v| v != "system"))
}
/// The place the buttons take on the right of the bar.
pub fn width() -> f32 { if own() { 3.0 * BUTTON } else { 0.0 } }
fn big(ctx: &Context) -> bool { ctx.input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true)) }

/// The bar moves the window; called before what stands on it is drawn.
pub fn bar(ui: &Ui, r: Rect) {
    if !own() { return }
    let e = ui.interact(r, Id::unique("window bar"), Sense::click_and_drag());
    if e.double_clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!big(ui.ctx()))) }
    else if e.drag_started_by(PointerButton::Primary) { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag) }
}
/// Which side of the window a point is at.
fn side(w: Rect, p: egui::Pos2) -> Option<To> {
    if !w.contains(p) { return None }
    let (left, right, up, down) = (p.x < w.left() + EDGE, p.x > w.right() - EDGE, p.y < w.top() + EDGE, p.y > w.bottom() - EDGE);
    Some(match (left, right, up, down) {
        (true, _, true, _) => To::NorthWest, (_, true, true, _) => To::NorthEast, (true, _, _, true) => To::SouthWest, (_, true, _, true) => To::SouthEast,
        (true, ..) => To::West, (_, true, ..) => To::East, (_, _, true, _) => To::North, (_, _, _, true) => To::South,
        _ => return None,
    })
}
/// The buttons and the sides of the window, over everything; the last thing of a frame.
pub fn draw(ctx: &Context, l: &Look) {
    if !own() { return }
    let w = ctx.content_rect();
    let big = big(ctx);
    let r = Rect::from_min_max(egui::pos2(w.right() - width(), w.top()), egui::pos2(w.right(), w.top() + HEIGHT));
    egui::Area::new(Id::unique("window buttons")).order(egui::Order::Foreground).fixed_pos(r.min).movable(false).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.horizontal(|ui| for (n, i, t) in [(0, icons::MINUS, t!("Свернуть")), (1, if big { icons::COPY } else { icons::SQUARE }, if big { t!("Восстановить") } else { t!("Развернуть") }), (2, icons::X, t!("Закрыть"))] {
            // they are for the pointer: the system has keys of its own
            let (r, e) = ui.allocate_exact_size(vec2(BUTTON, HEIGHT), Sense::CLICK);
            let red = n == 2 && e.hovered();
            if e.hovered() { ui.painter().rect_filled(r, 0.0, if red { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { l.hover }); }
            icon(ui, r.center(), i, 15.0, if red { Color32::WHITE } else if e.hovered() { l.text } else { l.muted });
            e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t));
            if e.on_hover_text(t).clicked() { ctx.send_viewport_cmd(match n { 0 => ViewportCommand::Minimized(true), 1 => ViewportCommand::Maximized(!big), _ => ViewportCommand::Close }) }
        });
    });
    if big { return }
    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("window side"))).rect_stroke(w, 0.0, Stroke::new(1.0, l.ctl), egui::StrokeKind::Inside);
    let Some(to) = ctx.input(|i| if i.pointer.any_down() && !i.pointer.primary_pressed() { None } else { i.pointer.latest_pos() }).and_then(|p| side(w, p)) else { return };
    ctx.set_cursor_icon(match to { To::East | To::West => CursorIcon::ResizeHorizontal, To::North | To::South => CursorIcon::ResizeVertical, To::NorthWest | To::SouthEast => CursorIcon::ResizeNwSe, _ => CursorIcon::ResizeNeSw });
    if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(to)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sides_of_the_window_are_found() {
        let w = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(100.0, 80.0));
        for (x, y, to) in [(2.0, 2.0, Some(To::NorthWest)), (98.0, 40.0, Some(To::East)), (50.0, 78.0, Some(To::South)), (50.0, 40.0, None), (120.0, 40.0, None), (98.0, 79.0, Some(To::SouthEast))] { assert_eq!(side(w, egui::pos2(x, y)), to) }
    }
}
