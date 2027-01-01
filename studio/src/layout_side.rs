//! The right side of the editor of templates: what the chosen cell says and how it looks.
use crate::icons;
use crate::layout_edit::{LayoutPage, Out, head};
use crate::list::bar::segment;
use crate::look::{self, Look, SMALL, TEXT, bold, icon_button, link, sans, text};
use crate::object::{area, cell, drop, error};
use crate::project::Project;
use eframe::egui::{self, Color32, Id, Popup, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::sheet::{Align, Fill, Font, Style};
use registr::sheet_draft::{Axis, Change};

const FONTS: [&str; 6] = ["Arial", "Times New Roman", "Courier New", "Calibri", "Tahoma", "Verdana"];
const SIZES: [u32; 11] = [6, 7, 8, 9, 10, 11, 12, 14, 16, 18, 24];
/// Colours that suit a printed document; the first one is none.
const COLORS: [Option<[u8; 3]>; 12] = [
    None, Some([255, 255, 255]), Some([240, 240, 240]), Some([200, 200, 200]), Some([110, 110, 110]), Some([0, 0, 0]),
    Some([255, 242, 204]), Some([226, 240, 217]), Some([221, 235, 247]), Some([248, 215, 218]), Some([192, 0, 0]), Some([31, 78, 160]),
];
/// Formats of numbers and dates that are asked most, with an example of each.
const FORMATS: [(&str, &str); 6] = [("", "32000"), ("ЧДЦ=2", "32 000,00"), ("ЧДЦ=0", "32 000"), ("ЧДЦ=2; ЧРГ=' '; ЧН=-", "32 000,00 / -"), ("ДФ=dd.MM.yyyy", "31.12.2026"), ("ДЛФ=DD", "31 декабря 2026 г.")];

fn why(ui: &mut Ui, look: &Look, page: &LayoutPage, at: &str) { if let Some(bad) = page.bad.as_ref().filter(|bad| bad.0 == at) { error(ui, look, &bad.1) } }
/// A field with its name above; what was typed.
fn field(ui: &mut Ui, look: &Look, page: &LayoutPage, at: &str, name: &str, now: &str, hint: &str) -> Option<String> {
    head(ui, look, name);
    let bad = page.bad.as_ref().filter(|bad| bad.0 == at).map(|bad| bad.2.clone());
    let place = area(ui, 32.0);
    let typed = cell(ui, look, place, page.id(at), now, hint, bad.as_deref(), true).0;
    why(ui, look, page, at);
    typed
}

pub fn show(ui: &mut Ui, look: &Look, page: &mut LayoutPage, project: &Project, out: &mut Vec<Out>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    title(ui, look, page);
    if page.is_one() { says(ui, look, page) }
    looks(ui, look, page);
    if page.whole.is_some() { size(ui, look, page) }
    section(ui, look, page, project, out);
    pictures(ui, look, page);
    sheet(ui, look, page);
    ui.add_space(20.0);
}
fn title(ui: &mut Ui, look: &Look, page: &LayoutPage) {
    let [top, left, bottom, right] = page.on;
    let words = match page.whole {
        Some(Axis::Rows) => if top == bottom { t!("Строка {n}", n = top + 1) } else { t!("Строки {from}–{till}", from = top + 1, till = bottom + 1) },
        Some(Axis::Columns) => if left == right { t!("Колонка {n}", n = left + 1) } else { t!("Колонки {from}–{till}", from = left + 1, till = right + 1) },
        None if page.is_one() => t!("Ячейка {row}:{column}", row = top + 1, column = left + 1),
        None => t!("Ячейки {top}:{left} – {bottom}:{right}", top = top + 1, left = left + 1, bottom = bottom + 1, right = right + 1),
    };
    let place = area(ui, 32.0);
    text(ui, pos2(place.left(), place.center().y), &words, bold(TEXT), look.text, place.width());
}
/// A text or a parameter.
fn says(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    let (fill, param, words, detail) = page.cell().map(|cell| (cell.fill, cell.param.clone(), cell.text.clone(), cell.detail.clone())).unwrap_or_default();
    let wish = page.id("wish");
    let is_param = ui.data(|data| data.get_temp::<bool>(wish)).unwrap_or(fill == Fill::Param);
    head(ui, look, t!("Данные"));
    if let Some(pressed) = segment(ui, look, page.id("fill"), "", &[("", t!("Текст")), ("", t!("Параметр"))], is_param as usize, false) { ui.data_mut(|data| data.insert_temp(wish, pressed == 1)); }
    let [row, column, ..] = page.on;
    if is_param {
        if let Some(name) = field(ui, look, page, "param", t!("Имя параметра"), &param, t!("Например, Товар")) { page.edit("param", &name, |draft| if name.is_empty() { draft.say(row, column, "") } else { draft.ask(row, column, &name) }); }
        if let Some(name) = field(ui, look, page, "detail", t!("Что откроет двойной щелчок"), &detail, t!("Параметр расшифровки")) { page.edit("detail", &name, |draft| draft.set_detail(row, column, &name)); }
    } else {
        if let Some(words) = field(ui, look, page, "text", t!("Текст"), &words, "") { page.edit("text", &words, |draft| draft.say(row, column, &words)); }
        ui.add_space(4.0);
        look::caption(ui, look, t!("Параметр внутри текста пишется так: [Номер]"));
    }
}
fn looks(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    let style = page.style(page.on[0], page.on[1]);
    let font = style.font.clone().unwrap_or_default();
    head(ui, look, t!("Шрифт"));
    let place = area(ui, 32.0);
    let half = place.left() + place.width() * 0.66;
    let named = drop(ui, look, Rect::from_min_max(place.min, pos2(half - 4.0, place.bottom())), page.id("font"), "", &font.name, t!("Шрифт"), true);
    Popup::menu(&named).width(200.0).gap(4.0).show(|ui| for name in FONTS { if look::line(ui, look, look::Line { label: name, on: name == font.name, ..Default::default() }).clicked() { page.paint(|style| Change::Font(Font { name: name.into(), ..of(style) })) } });
    let sized = drop(ui, look, Rect::from_min_max(pos2(half + 4.0, place.top()), place.max), page.id("size"), "", &font.size.to_string(), t!("Размер"), true);
    Popup::menu(&sized).width(90.0).gap(4.0).show(|ui| for size in SIZES { if look::line(ui, look, look::Line { label: &size.to_string(), on: size as f32 == font.size, ..Default::default() }).clicked() { page.paint(|style| Change::Font(Font { size: size as f32, ..of(style) })) } });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, look, icons::BOLD, t!("Жирный"), font.bold).clicked() { page.paint(|style| Change::Font(Font { bold: !font.bold, ..of(style) })) }
        if icon_button(ui, look, icons::ITALIC, t!("Курсив"), font.italic).clicked() { page.paint(|style| Change::Font(Font { italic: !font.italic, ..of(style) })) }
        if icon_button(ui, look, icons::UNDERLINE, t!("Подчёркнутый"), font.under).clicked() { page.paint(|style| Change::Font(Font { under: !font.under, ..of(style) })) }
        colors(ui, look, page, "ink", t!("Цвет текста"), style.fore, Change::Fore);
        colors(ui, look, page, "fill", t!("Цвет фона"), style.back, Change::Back);
    });
    head(ui, look, t!("Выравнивание"));
    let across = [Align::Left, Align::Center, Align::Right];
    let on = across.iter().position(|place| Some(*place) == style.across).unwrap_or(usize::MAX);
    if let Some(pressed) = segment(ui, look, page.id("across"), "", &[(icons::TEXT_ALIGN_START, t!("Влево")), (icons::TEXT_ALIGN_CENTER, t!("Центр")), (icons::TEXT_ALIGN_END, t!("Вправо"))], on, true) { page.paint(|_| Change::Across(across[pressed])) }
    ui.add_space(6.0);
    let down = [Align::Top, Align::Middle, Align::Bottom];
    let on = down.iter().position(|place| Some(*place) == style.down).unwrap_or(usize::MAX);
    if let Some(pressed) = segment(ui, look, page.id("down"), "", &[("", t!("Верх")), ("", t!("Середина")), ("", t!("Низ"))], on, true) { page.paint(|_| Change::Down(down[pressed])) }
    let place = area(ui, 36.0);
    text(ui, pos2(place.left(), place.center().y), t!("Переносить строки"), sans(TEXT), look.text, place.width() - 48.0);
    let mut is_wrapped = style.wrap;
    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(place.right() - 47.0, place.top()), place.max)).id_salt("wrap"), |ui| look::switch(ui, look, &mut is_wrapped, "", "").on_hover_text(t!("Переносить строки")));
    if is_wrapped != style.wrap { page.paint(|_| Change::Wrap(is_wrapped)) }
    if page.cell().is_none_or(|cell| cell.fill == Fill::Text && !cell.text.is_empty()) { return }
    head(ui, look, t!("Вид числа и даты"));
    let place = area(ui, 32.0);
    let shown = FORMATS.iter().find(|known| known.0 == style.format).map_or(style.format.as_str(), |known| known.1);
    let format = drop(ui, look, place, page.id("format"), "", shown, t!("Вид числа и даты"), true);
    Popup::menu(&format).width(260.0).gap(4.0).show(|ui| for (words, example) in FORMATS { if look::line(ui, look, look::Line { label: example, note: words, on: words == style.format, ..Default::default() }).clicked() { page.paint(|_| Change::Format(words.into())) } });
}
fn of(style: &Style) -> Font { style.font.clone().unwrap_or_default() }
fn colors(ui: &mut Ui, look: &Look, page: &mut LayoutPage, at: &str, name: &str, now: Option<[u8; 3]>, make: fn(Option<[u8; 3]>) -> Change) {
    let (place, button) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let button = look::named(button, egui::Role::Button, name);
    if button.hovered() { ui.painter().rect_filled(place, 6.0, look.hover); }
    look::icon(ui, place.center() - vec2(0.0, 2.0), if at == "ink" { icons::BASELINE } else { icons::PALETTE }, 16.0, look.text);
    let mark = Rect::from_center_size(pos2(place.center().x, place.bottom() - 5.0), vec2(16.0, 3.0));
    ui.painter().rect_filled(mark, 1.0, now.map_or(look.ctl, crate::sheets::paint));
    look::focus(ui, &button, look);
    let button = button.on_hover_text(name);
    Popup::menu(&button).id(page.id(at)).width(156.0).gap(4.0).show(|ui| {
        egui::Grid::new(at).spacing(vec2(4.0, 4.0)).show(ui, |ui| for (number, color) in COLORS.into_iter().enumerate() {
            let (place, one) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
            let label = color.map_or(t!("Без цвета").to_string(), |[red, green, blue]| format!("#{red:02X}{green:02X}{blue:02X}"));
            ui.painter().rect(place.shrink(1.0), 4.0, color.map_or(Color32::TRANSPARENT, crate::sheets::paint), Stroke::new(if color == now { 2.0 } else { 1.0 }, if color == now || one.hovered() { look.acc } else { look.ctl }), StrokeKind::Inside);
            if color.is_none() { look::icon(ui, place.center(), icons::X, 13.0, look.muted) }
            if look::named(one, egui::Role::Button, &label).on_hover_text(label).clicked() { page.paint(|_| make(color)); egui::Popup::close_all(ui.ctx()) }
            if number % 6 == 5 { ui.end_row() }
        });
    });
}
/// The width of whole columns, the height of whole rows.
fn size(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    let [top, left, bottom, right] = page.on;
    let is_rows = page.whole == Some(Axis::Rows);
    let now = if is_rows { page.data.rows.get(top).and_then(|row| row.height) } else { page.data.rows.first().and_then(|row| row.cols.get(left)).copied() };
    let words = now.map(|size| size.to_string()).unwrap_or_default();
    let Some(typed) = field(ui, look, page, "line", if is_rows { t!("Высота") } else { t!("Ширина") }, &words, t!("Авто")) else { return };
    let size = if typed.is_empty() { Some(None) } else { typed.replace(',', ".").parse::<f32>().ok().filter(|size| (1.0..5000.0).contains(size)).map(|size| Some(size.round() as u32)) };
    match size {
        Some(size) => { page.edit("line", &typed, |draft| if is_rows { draft.set_height(top, bottom, size) } else { draft.set_width(left, right, size) }); }
        None => page.bad = Some(("line".into(), t!("Нужно число от 1 до 5000").into(), typed)),
    }
}
/// Names of areas around what is chosen, and a new one.
fn section(ui: &mut Ui, look: &Look, page: &mut LayoutPage, project: &Project, out: &mut Vec<Out>) {
    ui.add_space(12.0);
    let place = area(ui, 24.0);
    text(ui, pos2(place.left(), place.center().y), t!("Области"), bold(TEXT), look.text, place.width());
    let naming = Id::unique((page.draft.path(), "naming"));
    let renamed: Option<String> = ui.data(|data| data.get_temp(naming));
    for (name, own) in page.areas() {
        let place = area(ui, 32.0);
        if renamed.as_ref() == Some(&name) {
            let id = page.id("rename");
            if ui.data(|data| data.get_temp::<bool>(id.with("asked"))).is_none() { ui.memory_mut(|memory| memory.request_focus(id)); ui.data_mut(|data| data.insert_temp(id.with("asked"), true)); }
            let is_left = ui.ctx().memory(|memory| memory.had_focus_last_frame(id) && !memory.has_focus(id));
            let typed = cell(ui, look, place, id, &name, t!("Имя"), None, true).0;
            let is_done = typed.as_ref().is_none_or(|new| page.edit("area", new, |draft| draft.rename_area(&name, new)));
            if typed.is_some() && is_done || typed.is_none() && is_left { ui.data_mut(|data| { data.remove_temp::<String>(naming); data.remove_temp::<bool>(id.with("asked")); }) }
            continue
        }
        let rows = own.rows.map(|rows| if rows.0 == rows.1 { (rows.0 + 1).to_string() } else { format!("{}–{}", rows.0 + 1, rows.1 + 1) }).unwrap_or_default();
        let width = place.width() - 96.0;
        let words = text(ui, pos2(place.left(), place.center().y), &name, sans(TEXT), look.text, width);
        text(ui, pos2(place.left() + words + 8.0, place.center().y), &rows, sans(SMALL), look.muted, width - words);
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(place.right() - 96.0, place.top()), place.max)).layout(egui::Layout::right_to_left(egui::Align::Center)).id_salt(&name), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if icon_button(ui, look, icons::TRASH_2, t!("Убрать имя"), false).clicked() { page.edit("area", "", |draft| draft.forget_area(&name)); }
            if icon_button(ui, look, icons::PENCIL, t!("Переименовать"), false).clicked() { ui.data_mut(|data| data.insert_temp(naming, name.clone())); }
            if icon_button(ui, look, icons::CODE, t!("Показать код, где она выводится"), false).clicked() { out.push(Out::Code(Some(name.clone()))) }
        });
    }
    let hint = if page.whole == Some(Axis::Columns) { t!("Имя для этих колонок") } else { t!("Имя для этих строк") };
    if let Some(name) = field(ui, look, page, "area", t!("Новая область"), "", hint).filter(|name| !name.is_empty()) { page.name_area(&name); }
    ui.add_space(10.0);
    let _ = project;
    if link(ui, look, icons::CODE, t!("Показать код, где он используется")).clicked() { out.push(Out::Code(None)) }
}
fn pictures(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    let names: Vec<String> = page.data.pictures.iter().map(|picture| picture.name.clone()).collect();
    if names.is_empty() { return }
    ui.add_space(12.0);
    let place = area(ui, 24.0);
    text(ui, pos2(place.left(), place.center().y), t!("Картинки"), bold(TEXT), look.text, place.width());
    for name in names {
        let place = area(ui, 32.0);
        text(ui, pos2(place.left(), place.center().y), &name, sans(TEXT), look.text, place.width() - 40.0);
        let is_gone = ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(place.right() - 32.0, place.top()), place.max)).id_salt(&name), |ui| icon_button(ui, look, icons::TRASH_2, t!("Удалить картинку"), false).clicked()).inner;
        if is_gone { page.edit("", "", |draft| draft.remove_picture(&name)); }
    }
}
/// The paper: how it lies, and whether the template goes out of it.
fn sheet(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    ui.add_space(12.0);
    let place = area(ui, 24.0);
    text(ui, pos2(place.left(), place.center().y), t!("Страница"), bold(TEXT), look.text, place.width());
    let is_wide = page.data.is_landscape();
    if let Some(pressed) = segment(ui, look, page.id("turn"), "", &[("", t!("Книжная")), ("", t!("Альбомная"))], is_wide as usize, false) { page.edit("", "", |draft| draft.turn(pressed == 1)); }
    ui.add_space(6.0);
    look::caption(ui, look, if page.is_wider() { t!("Колонки справа от пунктира не войдут на страницу") } else { t!("Пунктир показывает край бумаги") });
}
