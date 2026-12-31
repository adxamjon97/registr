//! The left side of the editor of forms: elements, data and commands; each row can be taken by the pointer.
use crate::form_edit::{FormEdit, Held, Pick, free};
use crate::icons;
use crate::list::bar::segment;
use crate::look::{self, Look, TEXT, link, sans, text};
use eframe::egui::{self, Id, Popup, ScrollArea, Sense, Ui, pos2, vec2};
use registr::change::Part;
use registr::form_draft::{Element, FORM, New, Section};

const ROW: f32 = 32.0;
struct Row<'a> { depth: usize, fold: Option<bool>, icon: &'a str, label: &'a str, note: &'a str, on: bool, faint: bool }
fn row(ui: &mut Ui, l: &Look, x: Row) -> (egui::Response, bool) {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
    if !ui.is_rect_visible(r) { return (e, false) }
    if x.on || e.hovered() { ui.painter().rect_filled(r, 6.0, if x.on { l.sel } else { l.hover }); }
    let mut at = r.left() + 8.0 + x.depth as f32 * 18.0;
    let mut arrow = false;
    if let Some(open) = x.fold {
        look::icon(ui, pos2(at + 8.0, r.center().y), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0, l.muted);
        arrow = e.clicked() && e.interact_pointer_pos().is_some_and(|p| p.x < at + 20.0);
        at += 24.0
    }
    if !x.icon.is_empty() { look::icon(ui, pos2(at + 8.0, r.center().y), x.icon, 16.0, if x.on { l.acc } else { l.muted }); at += 24.0 }
    let mut right = r.right() - 8.0;
    if !x.note.is_empty() { let w = ui.painter().layout_no_wrap(x.note.into(), sans(look::SMALL), l.muted).size().x.min((right - at) * 0.5); text(ui, pos2(right - w, r.center().y), x.note, sans(look::SMALL), l.muted, w + 1.0); right -= w + 8.0 }
    text(ui, pos2(at, r.center().y), x.label, sans(TEXT), if x.faint { l.muted } else { l.text }, right - at);
    let n = x.label.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    (e, arrow)
}
/// The elements whose groups are open.
pub fn rows(s: &FormEdit) -> Vec<Element> {
    let mut out = vec![];
    let mut under = None;
    for e in &s.tree {
        if let Some(d) = under { if e.depth > d { continue } under = None }
        out.push(e.clone());
        if e.id != FORM && e.kids && s.closed.contains(&e.id.to_string()) { under = Some(e.depth) }
    }
    out
}
/// The icon of an element: by its data where there is some.
fn icon(s: &FormEdit, e: &Element) -> &'static str {
    let data = || s.data.iter().find(|d| d.path == e.path);
    match e.tag.as_str() {
        "Form" => icons::APP_WINDOW, "Table" => icons::TABLE_2, "CheckBoxField" => icons::SQUARE_CHECK, "Button" => icons::MOUSE_POINTER_CLICK, "LabelDecoration" => icons::TYPE, "PictureDecoration" | "PictureField" => icons::IMAGE,
        "SpreadSheetDocumentField" => icons::TABLE, "TextDocumentField" | "FormattedDocumentField" | "HTMLDocumentField" | "PDFDocumentField" => icons::FILE_TEXT, "ChartField" => icons::CHART_COLUMN, "RadioButtonField" => icons::CIRCLE_DASHED,
        "InputField" | "LabelField" => match data().map(|d| d.sort) { Some(k) if k != ' ' => kind(k), _ => icons::TEXT_CURSOR_INPUT },
        "Popup" | "ButtonGroup" | "AutoCommandBar" | "CommandBar" | "ContextMenu" => icons::RECTANGLE_HORIZONTAL, "UsualGroup" => icons::SQUARE, "ColumnGroup" => icons::COLUMNS_2, "Page" | "Pages" => icons::FOLDER, _ => icons::SHAPES,
    }
}
fn kind(k: char) -> &'static str { match k { 'n' => icons::HASH, 'd' => icons::CALENDAR, 'b' => icons::SQUARE_CHECK, 't' => icons::TABLE_2, _ => icons::TEXT_CURSOR_INPUT } }

pub fn show(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    if let Some(n) = segment(ui, l, Id::unique("form-parts"), "", &[("", t!("Элементы")), ("", t!("Данные")), ("", t!("Команды"))], s.side, false) { s.side = n; free(ui) }
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    match s.side { 0 => elements(ui, l, s), 1 => data(ui, l, s), _ => commands(ui, l, s) }
}
fn elements(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    let all = rows(s);
    let on = s.element().map(|e| e.id);
    let mut area = ScrollArea::vertical().id_salt(("form-tree", s.draft.path())).auto_shrink(false);
    if s.reveal { if let Some(k) = all.iter().position(|e| Some(e.id) == on) { let y = k as f32 * ROW; let id = Id::unique("form-tree-at"); let seen = ui.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((0.0, 0.0)); if y < seen.0 || y + ROW > seen.0 + seen.1 { area = area.vertical_scroll_offset((y - ui.available_height() / 2.0).max(0.0)) } } }
    let r = area.show_rows(ui, ROW, all.len() + 1, |ui, seen| for n in seen {
        let Some(e) = all.get(n) else { add(ui, l, s); continue };
        let label = if e.id == FORM { t!("Форма") } else if e.id == -1 { t!("Командная панель") } else { &e.name };
        // an open group is known by its mark
        let fold = (e.kids && e.id != FORM).then(|| !s.closed.contains(&e.id.to_string()));
        let hidden = !e.seen;
        let (r, arrow) = row(ui, l, Row { depth: e.depth, fold, icon: if fold.is_some() && e.tag != "Table" { "" } else { icon(s, e) }, label, note: if hidden { t!("скрыт") } else { "" }, on: Some(e.id) == on, faint: hidden });
        s.rows.push((e.id, r.rect));
        if arrow { let k = e.id.to_string(); if !s.closed.remove(&k) { s.closed.insert(k); } } else if r.clicked() { free(ui); s.want = Some(Pick::Element(e.id)) }
        if r.double_clicked() && !e.inner && e.id != FORM { s.naming = true }
        if r.drag_started() && !e.inner && e.id != FORM { s.held = Some(Held::Element(e.id, e.name.clone())) }
    });
    ui.data_mut(|d| d.insert_temp(Id::unique("form-tree-at"), (r.state.clamped_offset().y, r.inner_rect.height())));
}
/// What can be added besides data and commands.
fn add(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    let b = link(ui, l, icons::PLUS, t!("Добавить элемент"));
    let mut new = None;
    Popup::menu(&b).width(260.0).show(|ui| {
        for (tag, pic, name) in [("", icons::TEXT_CURSOR_INPUT, t!("Поле или таблица из данных")), ("Button", icons::MOUSE_POINTER_CLICK, t!("Кнопка команды")), ("UsualGroup", icons::SQUARE, t!("Группа")), ("Pages", icons::FOLDER, t!("Страницы")), ("Page", icons::FOLDER, t!("Страница")), ("ColumnGroup", icons::COLUMNS_2, t!("Группа колонок")), ("CommandBar", icons::RECTANGLE_HORIZONTAL, t!("Командная панель")), ("ButtonGroup", icons::RECTANGLE_HORIZONTAL, t!("Группа кнопок")), ("Popup", icons::RECTANGLE_HORIZONTAL, t!("Подменю")), ("LabelDecoration", icons::TYPE, t!("Надпись")), ("PictureDecoration", icons::IMAGE, t!("Картинка"))] {
            // only what has a place in this form
            let it = New::Plain { tag: tag.into() };
            if !matches!(tag, "" | "Button") && registr::form_draft::Draft::takes(&s.tree, &it, s.best(&it)).is_err() { continue }
            if look::line(ui, l, look::Line { icon: pic, label: name, ..Default::default() }).clicked() { new = Some(tag) }
        }
    });
    match new { Some("") => s.side = 1, Some("Button") => s.side = 2, Some(t) => { let n = New::Plain { tag: t.into() }; let at = s.best(&n); s.add(&n, at) } None => {} }
}
fn data(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    ScrollArea::vertical().id_salt(("form-data", s.draft.path())).auto_shrink(false).show(ui, |ui| {
        let all = s.data.clone();
        let used: std::collections::HashSet<&str> = s.tree.iter().map(|e| e.path.as_str()).collect();
        let used: Vec<bool> = all.iter().map(|d| used.contains(d.path.as_str())).collect();
        let mut under = None;
        for (d, used) in all.iter().zip(used) {
            if let Some(x) = under { if d.depth > x { continue } under = None }
            let key = format!("data {}", d.path);
            let fold = d.kids.then(|| s.closed.contains(&key) != (d.depth == 0));
            if fold == Some(false) { under = Some(d.depth) }
            let own = pick_of(s, &d.path);
            let on = own.as_ref() == Some(&s.on);
            let (r, arrow) = row(ui, l, Row { depth: d.depth, fold, icon: if fold.is_some() && !d.table { "" } else { kind(d.sort) }, label: &d.name, note: "", on, faint: used });
            let r = r.on_hover_text(if used { t!("{label}: уже на форме. Двойной щелчок ставит ещё раз", label = d.label) } else { t!("{label}. Двойной щелчок ставит на форму, можно и перетащить", label = d.label) });
            if arrow || r.clicked() && own.is_none() && fold.is_some() { if !s.closed.remove(&key) { s.closed.insert(key); } } else if r.clicked() { free(ui); if let Some(x) = own { s.want = Some(x) } }
            let new = d.element(&all);
            if let (true, Some(n)) = (r.double_clicked(), &new) { let at = s.best(n); s.add(n, at) }
            if let (true, Some(n)) = (r.drag_started(), new) { s.held = Some(Held::New(n, d.name.clone())) }
        }
        if link(ui, l, icons::PLUS, t!("Добавить реквизит")).clicked() { part(s, Section::Attributes, "Реквизит", &[Part::Text { len: 50, fixed: false }]) }
        ui.add_space(8.0);
        crate::form_edit::head(ui, l, t!("Параметры"));
        for a in s.params.clone() { let x = Pick::Part(Section::Parameters, a.name.clone(), None); if row(ui, l, Row { depth: 0, fold: None, icon: crate::object::part_icon(&a.types), label: &a.name, note: "", on: s.on == x, faint: false }).0.clicked() { free(ui); s.want = Some(x) } }
        if link(ui, l, icons::PLUS, t!("Добавить параметр")).clicked() { part(s, Section::Parameters, "Параметр", &[Part::Text { len: 50, fixed: false }]) }
    });
}
/// An attribute or its column can be chosen, fields of an object belong to the object.
fn pick_of(s: &FormEdit, path: &str) -> Option<Pick> {
    let (a, c) = path.split_once('.').map_or((path, None), |(a, c)| (a, Some(c)));
    s.part(Section::Attributes, a, c).map(|_| Pick::Part(Section::Attributes, a.into(), c.map(String::from)))
}
/// Adds a part with a name nobody has; the name is typed at once.
fn part(s: &mut FormEdit, x: Section, base: &str, types: &[Part]) {
    let Ok(name) = s.draft.free(x, base) else { return };
    if s.edit("", "", |d| d.add_part(x, &name, types, "")).is_some() { s.choose(Pick::Part(x, name, None)); s.naming = true }
}
fn commands(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    ScrollArea::vertical().id_salt(("form-commands", s.draft.path())).auto_shrink(false).show(ui, |ui| {
        for c in s.commands.clone() {
            let x = Pick::Part(Section::Commands, c.name.clone(), None);
            let full = format!("Form.Command.{}", c.name);
            let used = s.tree.iter().any(|e| e.command == full);
            let r = row(ui, l, Row { depth: 0, fold: None, icon: icons::ZAP, label: &c.name, note: "", on: s.on == x, faint: used }).0;
            let r = r.on_hover_text(t!("Двойной щелчок ставит кнопку на форму, можно и перетащить"));
            if r.clicked() { free(ui); s.want = Some(x) }
            let new = New::Button { command: full };
            if r.double_clicked() { let at = s.best(&new); s.add(&new, at) }
            if r.drag_started() { s.held = Some(Held::New(new, c.name.clone())) }
        }
        if link(ui, l, icons::PLUS, t!("Добавить команду")).clicked() { part(s, Section::Commands, "Команда", &[]) }
    });
}
