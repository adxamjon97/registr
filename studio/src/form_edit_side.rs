//! The right side of the editor of forms: what is chosen, its events, the conditional appearance, and all its properties.
use crate::form_edit::{FormEdit, Out, Pick, free, head};
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, icon_button, link, sans, text};
use crate::object::{area, cell, drop, error, forget, part_icon, sought, type_name, types};
use crate::project::Project;
use eframe::egui::{self, Align, Layout, Popup, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use registr::change::title_of;
use registr::form_draft::{FORM, Section, field};
use registr::form_words::{self as said, Shape};

/// Names of kinds of elements in the language of the window.
fn kind(tag: &str) -> &'static str {
    match tag {
        "Form" => t!("форма"), "InputField" => t!("поле ввода"), "LabelField" => t!("поле надписи"), "CheckBoxField" => t!("флажок"), "RadioButtonField" => t!("переключатель"), "PictureField" => t!("поле картинки"), "SpreadSheetDocumentField" => t!("поле табличного документа"),
        "TextDocumentField" => t!("поле текста"), "HTMLDocumentField" => t!("поле страницы HTML"), "PDFDocumentField" => t!("поле документа PDF"), "FormattedDocumentField" => t!("поле документа с оформлением"), "CalendarField" => t!("календарь"), "ChartField" => t!("диаграмма"), "ProgressBarField" => t!("ход работы"), "TrackBarField" => t!("ползунок"),
        "UsualGroup" => t!("группа"), "Pages" => t!("страницы"), "Page" => t!("страница"), "ColumnGroup" => t!("группа колонок"), "ButtonGroup" => t!("группа кнопок"), "Popup" => t!("подменю"), "Table" => t!("таблица"), "Button" => t!("кнопка"),
        "LabelDecoration" => t!("надпись"), "PictureDecoration" => t!("картинка"), "AutoCommandBar" | "CommandBar" => t!("командная панель"), "ContextMenu" => t!("контекстное меню"), _ => t!("элемент"),
    }
}
/// A property as a person calls it: names of the platform in Russian, its English ones in other languages.
pub fn prop_name(p: &str) -> String { if registr::tr::code() == "ru" { title_of(said::ru(p)) } else { title_of(p) } }
fn event_name(e: &str, ru: Option<&str>) -> String { if let (Some(r), "ru") = (ru, registr::tr::code()) { title_of(r) } else { title_of(e) } }

fn caption(ui: &mut Ui, l: &Look, t: &str) { ui.add_space(8.0); let r = area(ui, 20.0); text(ui, pos2(r.left(), r.top() + 8.0), t, sans(SMALL), l.muted, r.width()); }
fn why(ui: &mut Ui, l: &Look, s: &FormEdit, at: &str) { if let Some(b) = s.bad.as_ref().filter(|b| b.0 == at) { error(ui, l, &b.1) } }
/// A field with its name above; what was typed.
fn typed(ui: &mut Ui, l: &Look, s: &FormEdit, at: &str, name: &str, now: &str, hint: &str) -> Option<String> {
    caption(ui, l, name);
    let bad = s.bad.as_ref().filter(|b| b.0 == at).map(|b| b.2.clone());
    let r = area(ui, 32.0);
    let v = cell(ui, l, r, s.id(at), now, hint, bad.as_deref(), true).0;
    why(ui, l, s, at);
    v
}
/// A switch at the right edge with its words at the left.
fn turned(ui: &mut Ui, l: &Look, name: &str, on: bool) -> bool {
    let r = area(ui, 36.0);
    text(ui, pos2(r.left(), r.center().y), name, sans(TEXT), l.text, r.width() - 48.0);
    let mut now = on;
    // the words are said by the switch, too
    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - 47.0, r.top()), r.max)).id_salt(name), |ui| look::switch(ui, l, &mut now, "", "").on_hover_text(name));
    now != on
}
fn heading(ui: &mut Ui, l: &Look, s: &mut FormEdit, name: &str, kind: &str, out: &mut Vec<Out>) {
    if s.naming {
        let id = s.id("name");
        let r = area(ui, 32.0);
        let bad = s.bad.as_ref().filter(|b| b.0 == "name").map(|b| b.2.clone());
        if ui.memory(|m| m.focused() != Some(id)) && ui.data(|d| d.get_temp::<bool>(id.with("asked"))).is_none() { ui.memory_mut(|m| m.request_focus(id)); ui.data_mut(|d| d.insert_temp(id.with("asked"), true)); }
        let left = ui.ctx().memory(|m| m.had_focus_last_frame(id) && !m.has_focus(id));
        let (t, _) = cell(ui, l, r, id, name, t!("Имя"), bad.as_deref(), true);
        why(ui, l, s, "name");
        if let Some(t) = t { rename(s, &t) } else if left || ui.input(|i| i.key_pressed(egui::Key::Escape)) { s.naming = false; s.bad = None }
        if !s.naming { ui.data_mut(|d| d.remove_temp::<bool>(id.with("asked"))); }
        return
    }
    let r = area(ui, 32.0);
    let can = s.renames();
    let side = if can { 64.0 } else { 0.0 };
    let g = ui.painter().layout_no_wrap(name.into(), bold(TEXT), l.text).size().x.min(r.width() - side);
    text(ui, pos2(r.left(), r.center().y), name, bold(TEXT), l.text, r.width() - side);
    text(ui, pos2(r.left() + g + 6.0, r.center().y), kind, sans(TEXT), l.muted, r.width() - side - g - 6.0);
    if can {
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - side, r.top()), r.max)).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if icon_button(ui, l, icons::TRASH_2, t!("Удалить Del"), false).clicked() { out.extend(s.delete().map(Out::Say)) }
            if icon_button(ui, l, icons::PENCIL, t!("Переименовать F2"), false).clicked() { s.naming = true }
        });
    }
}
fn rename(s: &mut FormEdit, t: &str) {
    let on = s.on.clone();
    let done = match &on { Pick::Element(id) => s.edit("name", t, |d| d.rename(*id, t)), Pick::Part(x, n, c) => s.edit("name", t, |d| d.rename_part(*x, n, c.as_deref(), t)) };
    if done.is_none() { return }
    s.naming = false;
    if let Pick::Part(x, n, c) = on { s.choose(match c { Some(_) => Pick::Part(x, n, Some(t.into())), None => Pick::Part(x, t.into(), None) }) }
}

pub fn show(ui: &mut Ui, l: &Look, s: &mut FormEdit, p: &Project, out: &mut Vec<Out>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    match s.on.clone() { Pick::Element(id) => element(ui, l, s, id, out), Pick::Part(x, n, c) => part(ui, l, s, p, x, &n, c.as_deref(), out) }
    ui.add_space(20.0);
}
fn element(ui: &mut Ui, l: &Look, s: &mut FormEdit, id: i64, out: &mut Vec<Out>) {
    let Some(e) = s.element().cloned() else { return };
    let name = if id == FORM { t!("Форма").to_string() } else { e.name.clone() };
    if s.all { return all(ui, l, s, id, &name) }
    heading(ui, l, s, &name, if id == FORM { "" } else { kind(&e.tag) }, out);
    let get = |s: &FormEdit, p: &str| s.props.iter().find(|x| x.0 == p).map(|x| (x.1.clone(), x.2));
    if let Some((v, _)) = get(s, "Title") {
        // an empty heading comes from the data
        let own = s.data.iter().find(|d| d.path == e.path && !e.path.is_empty()).map(|d| d.label.clone()).or_else(|| s.commands.iter().find(|c| e.command.strip_prefix("Form.Command.") == Some(&*c.name)).map(|c| c.title.clone())).unwrap_or_default();
        if let Some(t) = typed(ui, l, s, "Title", t!("Заголовок"), &v, &own) { s.edit("Title", &t, |d| d.set(id, "Title", &t)); }
    }
    if field(&e.tag) || e.tag == "Table" { source(ui, l, s, id, &e.tag, &e.path) }
    if e.tag == "Button" { pressed(ui, l, s, id, &e.command) }
    if let Some((v, _)) = get(s, "ToolTip") { if let Some(t) = typed(ui, l, s, "ToolTip", t!("Подсказка"), &v, t!("нет")) { s.edit("ToolTip", &t, |d| d.set(id, "ToolTip", &t)); } }
    ui.add_space(8.0);
    for (p, t) in [("Visible", t!("Видно")), ("ReadOnly", t!("Только просмотр")), ("AutoMarkIncomplete", t!("Обязательно"))] {
        let Some((v, shape)) = get(s, p) else { continue };
        // the data may want to be filled by itself
        let usual = if p == "AutoMarkIncomplete" { s.data.iter().any(|d| d.must && d.path == e.path) } else { shape == Shape::Flag(true) };
        let on = if v.is_empty() { usual } else { v == "true" };
        if turned(ui, l, t, on) { s.edit(p, "", |d| d.set(id, p, if on != usual { "" } else if on { "false" } else { "true" })); }
        why(ui, l, s, p);
    }
    events(ui, l, s, id, &e.tag, &e.events, out);
    let looks: Vec<String> = s.looks.iter().filter(|x| if id == FORM { x.names.is_empty() } else { x.names.contains(&e.name) }).map(|x| if x.when.is_empty() { x.how.clone() } else { t!("{how}, если {when}", how = x.how, when = x.when) }).collect();
    if !looks.is_empty() {
        head(ui, l, t!("Условный вид"));
        for t in looks { ui.add(egui::Label::new(RichText::new(t).size(TEXT)).wrap()); ui.add_space(4.0) }
    }
    ui.add_space(8.0);
    if link(ui, l, icons::SLIDERS_HORIZONTAL, &t!("Все свойства, {n}", n = s.props.len())).clicked() { free(ui); s.all = true }
}
/// The data of a field, chosen from those that suit.
fn source(ui: &mut Ui, l: &Look, s: &mut FormEdit, id: i64, tag: &str, now: &str) {
    caption(ui, l, t!("Данные"));
    let r = area(ui, 32.0);
    let at = s.id("DataPath");
    let label = s.data.iter().find(|d| d.path == now).map_or(now.to_string(), |d| now.rsplit_once('.').map_or(d.name.clone(), |(a, _)| format!("{a}.{}", d.name)));
    let b = drop(ui, l, r, at, icons::LINK, if now.is_empty() { t!("нет") } else { &label }, t!("Данные"), true);
    let mut new = None;
    let open = Popup::menu(&b).width(300.0).gap(4.0).show(|ui| {
        let q = sought(ui, l, at, t!("Найти данные"));
        ScrollArea::vertical().max_height(320.0).show(ui, |ui| for d in s.data.iter().filter(|d| if tag == "Table" { d.table } else { !d.tag.is_empty() && !d.table }).filter(|d| q.is_empty() || d.path.to_lowercase().contains(&q) || d.name.to_lowercase().contains(&q) || d.label.to_lowercase().contains(&q)).take(300) {
            let up = d.path.rsplit_once('.').map_or("", |x| x.0);
            if look::line(ui, l, look::Line { label: &d.name, note: up, on: d.path == now, ..Default::default() }).clicked() { new = Some(d.path.clone()) }
        });
    });
    if open.is_none() { forget(ui, at) }
    if let Some(x) = new { s.edit("DataPath", "", |d| d.set(id, "DataPath", &x)); }
    why(ui, l, s, "DataPath");
}
/// What a button does.
fn pressed(ui: &mut Ui, l: &Look, s: &mut FormEdit, id: i64, now: &str) {
    caption(ui, l, t!("Команда"));
    let r = area(ui, 32.0);
    let at = s.id("CommandName");
    let b = drop(ui, l, r, at, icons::ZAP, if now.is_empty() { t!("нет") } else { now.strip_prefix("Form.Command.").unwrap_or(now) }, t!("Команда"), true);
    let mut new = None;
    Popup::menu(&b).width(300.0).gap(4.0).show(|ui| ScrollArea::vertical().max_height(320.0).show(ui, |ui| for (c, name) in s.commands.iter().map(|c| (format!("Form.Command.{}", c.name), c.name.as_str())).chain(["Close", "Write", "WriteAndClose", "Post", "PostAndClose", "Reread", "Help"].map(|c| (format!("Form.StandardCommand.{c}"), c))) {
        if look::line(ui, l, look::Line { icon: icons::ZAP, label: name, note: if c.contains("Standard") { t!("стандартная") } else { "" }, on: c == now, ..Default::default() }).clicked() { new = Some(c) }
    }));
    if let Some(x) = new { s.edit("CommandName", "", |d| d.set(id, "CommandName", &x)); }
}
fn events(ui: &mut Ui, l: &Look, s: &mut FormEdit, id: i64, tag: &str, now: &[(String, String)], out: &mut Vec<Out>) {
    let all = said::events(tag);
    if all.is_empty() && now.is_empty() { return }
    head(ui, l, t!("События"));
    let mut gone = None;
    for (e, method) in now {
        let r = area(ui, 48.0);
        let known = all.iter().find(|x| x.name == e);
        text(ui, pos2(r.left(), r.top() + 14.0), &event_name(e, known.map(|k| k.ru)), sans(TEXT), l.muted, r.width() - 34.0);
        let m = Rect::from_min_max(pos2(r.left(), r.top() + 26.0), pos2(r.right() - 34.0, r.bottom()));
        let x = ui.interact(m, s.id(&format!("event {e}")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t!("Перейти к процедуре"));
        let w = text(ui, pos2(m.left(), m.center().y), method, sans(TEXT), l.acc, m.width());
        if x.hovered() { ui.painter().hline(m.left()..=m.left() + w, m.center().y + 9.0, egui::Stroke::new(1.0, l.acc)); }
        look::focus(ui, &x, l);
        let n = method.clone();
        x.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Link, true, &n));
        if x.clicked() { out.push(Out::Code(Some(method.clone()))) }
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(r.right() - 32.0, r.top() + 8.0), vec2(32.0, 32.0))).id_salt(e), |ui| if icon_button(ui, l, icons::X, t!("Убрать событие, процедура остаётся"), false).clicked() { gone = Some(e.clone()) });
        ui.add_space(6.0);
    }
    if let Some(e) = gone { s.edit("", "", |d| d.set_event(id, &e, None)); }
    let free: Vec<_> = all.iter().filter(|e| !now.iter().any(|x| x.0 == e.name)).collect();
    if free.is_empty() { return }
    let b = link(ui, l, icons::PLUS, t!("Добавить событие"));
    Popup::menu(&b).width(300.0).show(|ui| ScrollArea::vertical().max_height(320.0).show(ui, |ui| for e in free { if look::line(ui, l, look::Line { icon: icons::ZAP, label: &event_name(e.name, Some(e.ru)), ..Default::default() }).clicked() { out.push(Out::Handler(id, e)) } }));
}
/// Every property the element may have.
fn all(ui: &mut Ui, l: &Look, s: &mut FormEdit, id: i64, name: &str) {
    ui.horizontal(|ui| {
        if icon_button(ui, l, icons::ARROW_LEFT, t!("К главным свойствам"), false).clicked() { free(ui); s.all = false }
        ui.add(egui::Label::new(RichText::new(name).font(bold(TEXT))).truncate());
    });
    ui.add_space(6.0);
    let mut q = std::mem::take(&mut s.sought);
    look::field(ui, l, "form-props", t!("Найти свойство"), &mut q);
    let low = q.to_lowercase();
    s.sought = q;
    let mut v: Vec<(String, String, String, Shape)> = s.props.iter().map(|(p, v, x)| (prop_name(p), p.clone(), v.clone(), *x)).filter(|x| low.is_empty() || x.0.to_lowercase().contains(&low) || x.1.to_lowercase().contains(&low)).collect();
    v.sort_by_cached_key(|x| x.0.to_lowercase());
    if v.is_empty() { ui.add_space(8.0); look::caption(ui, l, t!("Ничего не найдено")) }
    let set = |s: &mut FormEdit, p: &str, x: &str| { s.edit(p, x, |d| d.set(id, p, x)); };
    for (title, p, now, shape) in v {
        match shape {
            Shape::Flag(usual) => { let on = if now.is_empty() { usual } else { now == "true" }; if turned(ui, l, &title, on) { set(s, &p, if on { "false" } else { "true" }) } }
            Shape::Seen => { let on = now != "false"; if turned(ui, l, &title, on) { set(s, &p, if on { "false" } else { "true" }) } }
            Shape::Either | Shape::Pick(_) => {
                caption(ui, l, &title);
                let r = area(ui, 32.0);
                let say = |x: &str| match x { "" => t!("Авто").to_string(), "true" => t!("Да").into(), "false" => t!("Нет").into(), x => prop_name(x) };
                let b = drop(ui, l, r, s.id(&p), "", &say(&now), &title, true);
                let rows: Vec<&str> = if let Shape::Pick(x) = shape { std::iter::once("").chain(x.split(' ')).collect() } else { vec!["", "true", "false"] };
                let mut new = None;
                Popup::menu(&b).width(r.width()).gap(4.0).show(|ui| ScrollArea::vertical().max_height(300.0).show(ui, |ui| for x in rows { if look::line(ui, l, look::Line { label: &say(x), on: x == now, ..Default::default() }).clicked() { new = Some(x) } }));
                if let Some(x) = new { set(s, &p, x) }
            }
            Shape::Whole => { caption(ui, l, &title); let r = area(ui, 32.0); text(ui, pos2(r.left(), r.center().y), if now.is_empty() { t!("нет") } else { t!("задано в файле формы") }, sans(TEXT), l.muted, r.width()); }
            _ => if let Some(t) = typed(ui, l, s, &p, &title, &now, t!("нет")) { set(s, &p, &t) },
        }
        if matches!(shape, Shape::Flag(_) | Shape::Seen | Shape::Either | Shape::Pick(_)) { why(ui, l, s, &p) }
    }
}
/// An attribute, its column, a parameter or a command.
#[allow(clippy::too_many_arguments)]
fn part(ui: &mut Ui, l: &Look, s: &mut FormEdit, p: &Project, x: Section, name: &str, col: Option<&str>, out: &mut Vec<Out>) {
    heading(ui, l, s, col.unwrap_or(name), match (x, col) { (Section::Commands, _) => t!("команда"), (Section::Parameters, _) => t!("параметр"), (_, Some(_)) => t!("колонка"), _ => t!("реквизит") }, out);
    if x == Section::Commands {
        let Some(c) = s.commands.iter().find(|c| c.name == name).cloned() else { return };
        if let Some(t) = typed(ui, l, s, "Title", t!("Заголовок"), &c.title, "") { s.edit("Title", &t, |d| d.set_part(x, name, col, "Title", &t)); }
        if let Some(t) = typed(ui, l, s, "ToolTip", t!("Подсказка"), &c.tip, t!("нет")) { s.edit("ToolTip", &t, |d| d.set_part(x, name, col, "ToolTip", &t)); }
        if let Some(t) = typed(ui, l, s, "Shortcut", t!("Сочетание клавиш"), &c.keys, "Ctrl+Shift+F7") { s.edit("Shortcut", &t, |d| d.set_part(x, name, col, "Shortcut", &t)); }
        head(ui, l, t!("Процедура"));
        if c.action.is_empty() { if link(ui, l, icons::PLUS, t!("Создать процедуру")).clicked() { out.push(Out::Action(name.into())) } }
        else if link(ui, l, icons::CODE, &c.action).on_hover_text(t!("Перейти к процедуре")).clicked() { out.push(Out::Code(Some(c.action.clone()))) }
        return
    }
    let Some(a) = s.part(x, name, col).cloned() else { return };
    if x == Section::Attributes { if let Some(t) = typed(ui, l, s, "Title", t!("Заголовок"), &a.title, "") { s.edit("Title", &t, |d| d.set_part(x, name, col, "Title", &t)); } }
    caption(ui, l, t!("Тип"));
    let r = area(ui, 32.0);
    let b = drop(ui, l, r, s.id("Type"), part_icon(&a.types), &if a.types.is_empty() { t!("Произвольный").to_string() } else { type_name(&a.types) }, t!("Тип"), true);
    if let Some(v) = types(ui, l, p, &b, &a.types) { s.edit("Type", "", |d| d.set_types(x, name, col, &v)); }
    why(ui, l, s, "Type");
    if !a.table.is_empty() { caption(ui, l, t!("Основная таблица")); let r = area(ui, 24.0); text(ui, pos2(r.left(), r.center().y), &a.table, sans(TEXT), l.text, r.width()); }
    if a.main { ui.add_space(8.0); look::caption(ui, l, t!("Основной реквизит: его данные форма записывает")) }
    // columns of a table of values
    if col.is_none() && matches!(&a.types[..], [registr::change::Part::Other(t, _)] if t.ends_with("ValueTable") || t.ends_with("ValueTree")) {
        ui.add_space(8.0);
        if link(ui, l, icons::PLUS, t!("Добавить колонку")).clicked() {
            let n = (1..).map(|k| format!("Колонка{k}")).find(|n| !a.cols.iter().any(|c| c.name.eq_ignore_ascii_case(n) || c.name == *n)).unwrap_or_default();
            if s.edit("", "", |d| d.add_column(name, &n, &[registr::change::Part::Text { len: 50, fixed: false }])).is_some() { s.choose(Pick::Part(x, name.into(), Some(n))); s.naming = true }
        }
    }
}
