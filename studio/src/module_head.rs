//! What stands over the text of a module: its name, whose events there are, the events, regions and the layout. The mockup is `docs/yangi-oynalar.html`.
use crate::app::{App, Cmd, handlers::Row, keys, row, sides};
use crate::icons;
use crate::look::{self, Look, SMALL, bold, icon_button, sans, text};
use crate::object::drop;
use eframe::egui::{self, Align, Layout, Margin, Popup, ScrollArea, Sense, Ui, pos2, vec2};
use registr::ext_code::Hook;
use registr::t;

const OWNERS: f32 = 200.0;
const EVENTS: f32 = 170.0;
/// The list of events: names of the platform are long.
const LIST: f32 = 560.0;

/// Draws the head and does what was pressed in it.
pub fn show(app: &mut App, look: &Look, ui: &mut Ui) {
    let Some((file, _)) = app.doc() else { return };
    let title = app.title(app.cur).1;
    let (has_events, is_form) = (app.has_events(file), app.is_form_module(file));
    let (mut opened, mut owner, mut event, mut command, mut taken, mut differs) = (false, None, None, None, None, app.sides.differs);
    let sides: Vec<String> = app.project.iter().flat_map(|project| &project.sides).map(|side| side.about.title.clone()).collect();
    let may_take = app.may_take();
    let stand = app.sides.stand.clone().filter(|_| app.project.as_ref().is_some_and(|project| project.files[file].side.is_some()));

    egui::Frame::NONE.inner_margin(Margin { left: 16, right: 12, top: 2, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.set_height(32.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut button = |ui: &mut Ui, icon, name: &str, which: Cmd| if icon_button(ui, look, icon, &format!("{name} {}", keys(row(which))), false).clicked() { command = Some(which) };
            button(ui, icons::WAND_SPARKLES, t!("Оформить по стилю"), Cmd::Tidy);
            button(ui, icons::HASH, t!("Разложить методы по областям"), Cmd::Regions);
            if let Some((_, method, is_function)) = &may_take {
                let button = icon_button(ui, look, icons::PUZZLE, &t!("Взять «{name}» в расширение", name = method), false);
                Popup::menu(&button).width(320.0).gap(4.0).show(|ui| for (index, side) in sides.iter().enumerate() {
                    look::caption(ui, look, side);
                    for hook in [Hook::Around, Hook::Before, Hook::After, Hook::Change] {
                        if *is_function && matches!(hook, Hook::Before | Hook::After) { continue }
                        if look::line(ui, look, look::Line { icon: icons::PUZZLE, label: hook.ru().trim_start_matches('&'), note: sides::told(hook), ..Default::default() }).clicked() { taken = Some((index, hook)) }
                    }
                });
            }
            if stand.is_some() && icon_button(ui, look, icons::GIT_COMPARE, t!("Различия"), differs).clicked() { differs = !differs }
            if has_events {
                let list = field(ui, look, EVENTS, "module-events", icons::ZAP, t!("События"), t!("События модуля"));
                opened |= list.clicked();
                Popup::menu(&list).width(LIST).gap(4.0).show(|ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| for (index, one) in app.handlers.rows.iter().enumerate() {
                    if event_line(ui, look, one).clicked() { event = Some(index) }
                }));
                if is_form {
                    let name = app.handlers.owner_of(file).map_or(t!("Форма").to_string(), |(_, _, name)| name.clone());
                    let list = field(ui, look, OWNERS, "module-owner", icons::APP_WINDOW, &name, t!("Чьи события"));
                    opened |= list.clicked();
                    Popup::menu(&list).width(260.0).gap(4.0).show(|ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| for (index, (_, icon, name)) in app.handlers.owners.iter().enumerate() {
                        if look::line(ui, look, look::Line { icon, label: name, on: index == app.handlers.at, ..Default::default() }).clicked() { owner = Some(index) }
                    }));
                }
            }
            let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            let title = stand.as_ref().map_or_else(|| title.clone(), |stand| format!("{}: {}", title.split(": ").next().unwrap_or(&title), stand.target));
            let wide = text(ui, pos2(place.left(), place.center().y), &title, bold(look::TEXT), look.text, place.width());
            if let Some(stand) = &stand { text(ui, pos2(place.left() + wide + 12.0, place.center().y), sides::told(stand.hook), sans(SMALL), look.acc, (place.width() - wide - 12.0).max(1.0)); }
        });
    }));

    app.sides.differs = differs;
    if let Some((side, hook)) = taken { app.take_into(side, hook) }
    if opened { app.look_at_events() }
    if let Some(index) = owner { app.choose_owner(index) }
    if let Some(index) = event { app.take_event(index) }
    if let Some(which) = command { app.command(which) }
}

fn field(ui: &mut Ui, look: &Look, wide: f32, id: &str, icon: &str, words: &str, name: &str) -> egui::Response {
    let (place, _) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::hover());
    let id = ui.scope_id().with(id);
    drop(ui, look, place, id, icon, words, name, true)
}

/// A plus and what happens for a new one, an arrow for one that has its procedure.
fn event_line(ui: &mut Ui, look: &Look, one: &Row) -> egui::Response {
    let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::click());
    if response.hovered() { ui.painter().rect_filled(place, 6.0, look.hover); }
    let is_made = one.method.is_some();
    look::icon(ui, pos2(place.left() + 16.0, place.center().y), if is_made { icons::CORNER_DOWN_LEFT } else { icons::PLUS }, 15.0, if is_made { look.acc } else { look.muted });

    let words = if is_made { t!("перейти") } else { registr::tr::tr(one.told) };
    let shown = ui.painter().layout_no_wrap(words.into(), sans(SMALL), look.muted);
    let left = place.right() - 10.0 - shown.size().x;
    ui.painter().galley(pos2(left, place.center().y - shown.size().y / 2.0), shown, look.muted);
    text(ui, pos2(place.left() + 32.0, place.center().y), &one.label, sans(look::TEXT), look.text, (left - place.left() - 44.0).max(40.0));

    look::focus(ui, &response, look);
    look::named(response, egui::Role::Button, &one.label)
}
