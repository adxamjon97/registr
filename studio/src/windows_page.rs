//! The page «Окна»: monitors with what stands on them, arrangements that are kept.
use crate::app::{App, Cmd, keys, row};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon_button, line, main_button, plain_button, sans, text};
use eframe::egui::{self, Align, Align2, Layout, Margin, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::t;

const MAP_HEIGHT: f32 = 260.0;

pub fn show(app: &mut App, look: &Look, ui: &mut Ui) {
    let (mut is_new, mut is_kept, mut opened, mut forgotten) = (false, false, None, None);
    egui::Frame::NONE.inner_margin(Margin::symmetric(20, 8)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.set_height(32.0);
            ui.label(egui::RichText::new(t!("Окна")).font(bold(16.0)));
            let count = app.windows.monitors.len();
            if count > 0 { look::caption(ui, look, &t!("Мониторов: {count}", count)) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                is_new = plain_button(ui, look, icons::APP_WINDOW, t!("В новое окно"), &keys(row(Cmd::NewWindow))).clicked();
            });
        });
        ui.add_space(12.0);
        monitors(app, look, ui);
        ui.add_space(20.0);

        ui.set_max_width(720.0);
        ui.label(egui::RichText::new(t!("Расположения")).font(bold(TEXT)));
        ui.add_space(6.0);
        if app.windows.layouts.is_empty() { ui.label(egui::RichText::new(t!("Разложите окна по мониторам и сохраните под именем")).color(look.muted)); }
        for (index, layout) in app.windows.layouts.iter().enumerate() {
            let note = t!("окон: {count}", count = layout.windows.len() + 1);
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(ui.available_width() - 40.0, look::ROW), |ui| if line(ui, look, Line { icon: icons::MONITOR, label: &layout.name, note: &note, ..Default::default() }).clicked() { opened = Some(index) });
                if icon_button(ui, look, icons::TRASH_2, t!("Удалить"), false).clicked() { forgotten = Some(index) }
            });
        }
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
            is_kept = main_button(ui, look, icons::SAVE, t!("Сохранить расположение"), "").clicked();
            look::field(ui, look, "layout-name", t!("Имя: Три монитора, Дома"), &mut app.windows.name);
        });
        ui.add_space(20.0);
        if look::switch(ui, look, &mut app.fresh, icons::REFRESH_CW, t!("Окно программы обновляется, когда код сохранён")).changed() { app.keep_fresh() }
    });
    if is_new { app.put_out() }
    if is_kept { app.keep_layout() }
    if let Some(index) = opened { app.take_layout(index) }
    if let Some(index) = forgotten { app.forget_layout(index) }
}

/// The desktop as the system tells of it, with our windows.
fn monitors(app: &App, look: &Look, ui: &mut Ui) {
    let windows = &app.windows;
    let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), MAP_HEIGHT), Sense::hover());
    let Some(whole) = windows.monitors.iter().map(|monitor| monitor.place).reduce(Rect::union) else {
        ui.painter().text(place.center(), Align2::CENTER_CENTER, t!("Система не говорит, какие есть мониторы"), sans(TEXT), look.muted);
        return
    };
    let scale = ((place.width() - 16.0) / whole.width()).min((place.height() - 32.0) / whole.height());
    let shown = |spot: Rect| Rect::from_min_size(place.min + (spot.min - whole.min) * scale + vec2(0.0, 24.0), spot.size() * scale);
    for (index, monitor) in windows.monitors.iter().enumerate() {
        let own = shown(monitor.place).shrink(3.0);
        ui.painter().rect(own, 6.0, look.side, Stroke::new(1.0, look.ctl), StrokeKind::Inside);
        text(ui, pos2(own.left(), own.top() - 12.0), &t!("Монитор {number}: {name}", number = index + 1, name = monitor.name), sans(SMALL), look.muted, own.width());
    }
    let main = windows.main.map(|spot| (spot, app.title(app.cur), true));
    let extra = windows.all.iter().filter_map(|extra| Some((extra.place?, app.title(extra.page), false)));
    for (spot, (icon, title, _), is_main) in main.into_iter().chain(extra) {
        let own = shown(spot).shrink(5.0);
        ui.painter().rect(own, 4.0, look.bg, Stroke::new(1.0, if is_main { look.acc } else { look.line }), StrokeKind::Inside);
        if own.width() < 60.0 { continue }
        look::icon(ui, pos2(own.left() + 14.0, own.top() + 14.0), icon, 13.0, look.muted);
        text(ui, pos2(own.left() + 26.0, own.top() + 14.0), &title, sans(SMALL), look.text, own.width() - 32.0);
    }
}
