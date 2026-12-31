//! The second screen of a cash desk in a window of its own, over the whole screen at the side of the main one.
use crate::look::{self, Look, bold, sans};
use eframe::egui::{self, Align, Color32, Context, CornerRadius, Frame, Label, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, ViewportBuilder, ViewportId, pos2, vec2};
use registr::barcode::{Code, Drawing, Kind};
use registr::customer::Bill;

/// As many of the last goods as a customer can follow.
const MOST: usize = 9;

/// The number of a screen that the window of the program does not stand on; the only screen is never taken from the cashier.
pub fn other_screen(frame: &eframe::Frame) -> Option<usize> {
    let window = frame.winit_window()?;
    let own = window.current_monitor()?;
    // a screen that repeats the main one stands at the same place
    window.available_monitors().position(|one| one != own && one.position() != own.position())
}

/// Called in every frame while the computer has such a screen.
pub fn show(ctx: &Context, look: &Look, screen: usize, bill: Option<&Bill>) {
    let builder = ViewportBuilder::default().with_title(t!("Экран покупателя")).with_monitor(screen).with_active(false).with_taskbar(false);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("customer"), builder, |ui, _| {
        egui::CentralPanel::default().frame(Frame::NONE.fill(look.bg).inner_margin(Margin::same(48))).show(ui, |ui| draw(ui, look, bill));
    });
}

pub fn draw(ui: &mut Ui, look: &Look, bill: Option<&Bill>) {
    let Some(bill) = bill else {
        ui.centered_and_justified(|ui| ui.label(RichText::new(t!("Добро пожаловать")).font(bold(44.0))));
        return
    };
    let size = ui.available_size();
    let side = if bill.code.is_empty() { 0.0 } else { (size.x * 0.36).min(size.y * 0.7) };
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(size.x - side - if side > 0.0 { 48.0 } else { 0.0 }, size.y), Layout::bottom_up(Align::Min), |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.label(RichText::new(t!("К оплате")).font(sans(28.0)).color(look.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(&bill.total).font(bold(56.0))));
            });
            let rest = ui.available_rect_before_wrap();
            ui.painter().hline(rest.x_range(), rest.bottom(), Stroke::new(1.0, look.line));
            ui.with_layout(Layout::top_down(Align::Min), |ui| lines(ui, look, bill));
        });
        if side <= 0.0 { return }
        ui.add_space(48.0);
        ui.vertical(|ui| {
            ui.add_space(((size.y - side - 48.0) / 2.0).max(0.0));
            let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            // a phone reads black on white, whatever the theme is
            ui.painter().rect_filled(rect, CornerRadius::same(12), Color32::WHITE);
            if let Ok(drawing) = Code::new(Kind::Qr, &bill.code).draw() { squares(ui, rect.shrink(12.0), &drawing) }
            ui.add_space(12.0);
            ui.add_sized(vec2(side, 28.0), Label::new(RichText::new(t!("Оплатите телефоном")).font(sans(22.0)).color(look.muted)));
        });
    });
}

fn lines(ui: &mut Ui, look: &Look, bill: &Bill) {
    let room = ((ui.available_height() / 52.0) as usize).clamp(1, MOST);
    let hidden = bill.lines.len().saturating_sub(room);
    for (name, sum) in &bill.lines[hidden..] {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let wide = ui.painter().layout_no_wrap(sum.clone(), sans(26.0), look.text).size().x;
        look::text(ui, pos2(rect.left(), rect.center().y), name, sans(26.0), look.text, rect.width() - wide - 24.0);
        look::text(ui, pos2(rect.right() - wide, rect.center().y), sum, sans(26.0), look.text, wide + 4.0);
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look.line));
    }
}

fn squares(ui: &Ui, rect: Rect, drawing: &Drawing) {
    let scale = (rect.width() / drawing.wide).min(rect.height() / drawing.high);
    for square in &drawing.boxes {
        let place = Rect::from_min_size(rect.min + vec2(square[0], square[1]) * scale, vec2(square[2], square[3]) * scale);
        ui.painter().rect_filled(place, 0.0, Color32::BLACK);
    }
}
