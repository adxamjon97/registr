//! How the page of a role looks: only the lines that are seen are drawn, so thousands of objects cost nothing.
use super::{RolePage, Row, Shown};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon, icon_button, line, link, mono, sans, text};
use crate::object::{area, cell, error};
use eframe::egui::{self, Align, Align2, CornerRadius, Frame, Id, Key, Layout, Margin, Modifiers, Popup, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::role_draft::{Column, Flag, KINDS, Mark, More, Rule, Template, right_name, rights_of, tag_of};
use registr::tr::tr;

/// What the window around has to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out { Save, Undo, Redo }
const HIGH: f32 = 34.0;

/// The sign of a kind of objects by its tag.
fn sign(tag: &str) -> &'static str {
    if let Some(k) = registr::meta::Kind::by_tag(tag) { return crate::project::icon(k) }
    match tag { "Configuration" => icons::SETTINGS, "Subsystem" => icons::FOLDER_TREE, "CommonForm" => icons::APP_WINDOW, "CommonCommand" => icons::MOUSE_POINTER_CLICK, "CommonAttribute" => icons::TAG, "FilterCriterion" => icons::FUNNEL, "SessionParameter" => icons::VARIABLE, "HTTPService" | "WebService" | "IntegrationService" => icons::GLOBE, "ExternalDataSource" => icons::DATABASE, _ => icons::SHAPES }
}
/// One object of a kind: `документ`.
fn one(tag: &str) -> &'static str {
    match tag {
        "Configuration" => t!("вся программа"), "Document" => t!("документ"), "Catalog" => t!("справочник"), "InformationRegister" => t!("регистр сведений"), "AccumulationRegister" => t!("регистр накопления"), "Report" => t!("отчёт"), "DataProcessor" => t!("обработка"), "Constant" => t!("константа"),
        "Subsystem" => t!("подсистема"), "CommonForm" => t!("общая форма"), "CommonCommand" => t!("общая команда"), "DocumentJournal" => t!("журнал документов"),
        t => KINDS.iter().find(|k| k.0 == t).map_or("", |k| tr(k.1)),
    }
}
/// A box with three states.
fn tick(ui: &Ui, l: &Look, at: Pos2, m: Mark, hot: bool) {
    if m != Mark::Half { return look::flag(ui, l, at, m == Mark::On, hot, true) }
    let b = egui::emath::GuiRounding::round_ui(Rect::from_center_size(at, vec2(18.0, 18.0)));
    ui.painter().rect(b, 4.0, if hot { l.hover } else { l.bg }, Stroke::new(1.0, l.acc), StrokeKind::Inside);
    ui.painter().hline(b.center().x - 4.0..=b.center().x + 4.0, b.center().y, Stroke::new(2.0, l.acc));
}
/// Words at the left and a switch at the right end; a half state is told beside.
fn toggle(ui: &mut Ui, l: &Look, label: &str, m: Mark) -> bool {
    let r = area(ui, 36.0);
    let place = UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - 47.0, r.top()), r.max)).layout(Layout::left_to_right(Align::Min));
    let mut on = m == Mark::On;
    let e = look::switch(&mut ui.new_child(place), l, &mut on, "", "");
    let (n, y) = (label.to_string(), m == Mark::On);
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, y, &n));
    let half = m == Mark::Half;
    if half { ui.painter().text(pos2(r.right() - 54.0, r.center().y), Align2::RIGHT_CENTER, t!("частично"), sans(SMALL), l.muted); }
    text(ui, pos2(r.left(), r.center().y), label, sans(TEXT), l.text, r.width() - if half { 124.0 } else { 56.0 });
    e.clicked()
}
/// A choice of two in one frame; the number that was pressed.
fn seg(ui: &mut Ui, l: &Look, names: [&str; 2], at: usize) -> Option<usize> {
    let wide = names.map(|n| ui.painter().layout_no_wrap(n.into(), sans(TEXT), l.text).size().x + 24.0);
    let (r, _) = ui.allocate_exact_size(vec2(wide[0] + wide[1] + 4.0, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, l.hover);
    let (mut x, mut out) = (r.left() + 2.0, None);
    for (n, name) in names.iter().enumerate() {
        let b = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(wide[n], 28.0));
        let e = ui.interact(b, ui.scope_id().with(("seg", n)), Sense::click());
        if n == at { ui.painter().rect(b, 6.0, l.bg, Stroke::new(1.0, l.line), StrokeKind::Inside); }
        ui.painter().text(b.center(), Align2::CENTER_CENTER, name, sans(TEXT), if n == at || e.hovered() { l.text } else { l.muted });
        look::focus(ui, &e, l);
        let (word, on) = (name.to_string(), n == at);
        e.widget_info(move || egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &word));
        if e.clicked() && n != at { out = Some(n) }
        x += wide[n];
    }
    out
}
fn pill(ui: &mut Ui, l: &Look, label: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(13.0), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
    ui.painter().rect(r, 14.0, if on { l.sel } else if e.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, if on { l.acc } else { l.line }), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
    if e.has_focus() { ui.painter().rect_stroke(r.expand(2.0), 16.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let n = label.to_string();
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, true, on, &n));
    e
}
fn title(ui: &mut Ui, t: &str) { ui.add_space(12.0); ui.label(RichText::new(t).font(bold(TEXT))); ui.add_space(6.0) }

pub fn show(ui: &mut Ui, l: &Look, p: &mut RolePage, base: &str) -> Vec<Out> {
    p.look(&ui.ctx().clone(), base);
    let mut out = vec![];
    ui.spacing_mut().item_spacing.y = 0.0;
    head(ui, l, p, &mut out);
    filter(ui, l, p);
    ui.add_space(8.0);
    let whole = ui.available_rect_before_wrap();
    look::rule(ui, whole, l);
    let side = if whole.width() < 860.0 { 300.0 } else { 380.0 };
    let (left, right) = whole.split_left_right_at_x(whole.right() - side);
    ui.painter().vline(right.left(), whole.y_range(), Stroke::new(1.0, l.line));
    table(&mut ui.new_child(UiBuilder::new().id_salt("table").max_rect(left.shrink2(vec2(8.0, 1.0)))), l, p);
    let mut c = ui.new_child(UiBuilder::new().id_salt("side").max_rect(right.with_min_y(right.top() + 1.0).shrink2(vec2(1.0, 0.0))));
    ScrollArea::vertical().id_salt(("role", &p.name, p.at)).auto_shrink(false).show(&mut c, |ui| Frame::NONE.inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 24 }).show(ui, |ui| panel(ui, l, p)));
    ui.advance_cursor_after_rect(whole);
    if p.template.is_some() { template(ui, l, p) }
    out
}
fn head(ui: &mut Ui, l: &Look, p: &mut RolePage, out: &mut Vec<Out>) {
    let r = area(ui, 52.0);
    let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 10.0))).layout(Layout::right_to_left(Align::Center)));
    let ui = &mut c;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (on, i, t, o) in [(p.dirty(), icons::SAVE, t!("Сохранить Ctrl+S"), Out::Save), (p.draft.can_back(true), icons::REDO_2, t!("Повторить Ctrl+Y"), Out::Redo), (p.draft.can_back(false), icons::UNDO_2, t!("Отменить Ctrl+Z"), Out::Undo)] {
        if ui.add_enabled_ui(on, |ui| icon_button(ui, l, i, t, false)).inner.clicked() { out.push(o) }
    }
    ui.add_space(8.0);
    let mut on = p.draft.flag(Flag::New);
    let at = ui.available_rect_before_wrap();
    let place = Rect::from_min_max(pos2(at.right() - 47.0, at.center().y - 18.0), pos2(at.right(), at.center().y + 18.0));
    let e = look::switch(&mut ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Min))), l, &mut on, "", "");
    let label = t!("Новым объектам давать права");
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    let hint = t!("Объекты, которых ещё нет в конфигурации, получат все права. У тех, что есть, ничего не изменится");
    if e.on_hover_text(hint).clicked() { p.leave_text(); let r = p.draft.set_flag(Flag::New, on, &p.objects).map(|_| Default::default()); p.done(r) }
    // a narrow window has no place for the words
    let mut end = place.left() - 8.0;
    if at.width() > 520.0 { let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.muted); end -= g.size().x + 8.0; ui.painter().galley(pos2(end + 16.0, at.center().y - g.size().y / 2.0), g, l.muted); }
    icon(ui, pos2(at.left() + 8.0, at.center().y), icons::KEY, 17.0, l.text);
    text(ui, pos2(at.left() + 24.0, at.center().y), &t!("Роль: {name}", name = p.name), bold(18.0), l.text, end - at.left() - 24.0);
}
fn filter(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    let r = area(ui, 32.0);
    let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
    let ui = &mut c;
    let id = Id::unique("role-find");
    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { ui.memory_mut(|m| m.request_focus(id)) }
    let wide = 280.0f32.min(r.width() * 0.3);
    let (at, _) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::hover());
    let e = ui.put(at, egui::TextEdit::singleline(&mut p.query).id(id).hint_text(RichText::new(t!("Найти объект")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin { left: 34, right: 10, top: 7, bottom: 7 }));
    icon(ui, pos2(at.left() + 18.0, at.center().y), icons::SEARCH, 16.0, l.muted);
    if e.changed() { p.list() }
    // from the search the arrows go to what was found
    if e.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::NONE, Key::Enter)) { e.surrender_focus(); p.keys = true; if let Some(Row::Object(n)) = p.rows.iter().find(|r| matches!(r, Row::Object(_))).copied() { p.to(n); p.reveal = true } }
    let [given, limited, all] = p.counts;
    for (s, t) in [(Shown::Given, t!("Есть права, {n}", n = given)), (Shown::Limited, t!("С ограничением, {n}", n = limited)), (Shown::All, t!("Все объекты, {n}", n = all))] { if pill(ui, l, &t, p.shown == s).clicked() { p.show(s) } }
}

// ---- the table

fn table(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    let full = ui.available_rect_before_wrap();
    let wide = ((full.width() - 170.0) / 5.0).clamp(52.0, 116.0);
    let from = full.right() - wide * 5.0;
    let middle = move |c: usize| from + wide * (c as f32 + 0.5);
    let head = area(ui, 30.0);
    text(ui, pos2(head.left() + 8.0, head.center().y), t!("Объект"), sans(SMALL), l.muted, from - head.left() - 8.0);
    for (n, c) in Column::ALL.iter().enumerate() { let g = ui.painter().layout_no_wrap(c.title().into(), sans(SMALL), l.muted); let w = g.size().x.min(wide); text(ui, pos2(middle(n) - w / 2.0, head.center().y), c.title(), sans(SMALL), l.muted, wide); }

    let low = if p.note.is_some() { 32.0 } else { 0.0 };
    let high = full.height() - 30.0 - low;
    let seen = keys(ui, p, (high / HIGH) as usize);
    if p.rows.is_empty() {
        ui.add_space(24.0);
        ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(if p.query.trim().is_empty() { t!("Роль пока ничего не разрешает") } else { t!("Ничего не найдено") }).color(l.muted)) });
        if p.shown != Shown::All { ui.horizontal(|ui| { ui.add_space(8.0); if link(ui, l, icons::LIST, t!("Показать все объекты")).clicked() { p.show(Shown::All) } }); }
    }
    let mut act = None;
    let mut area_of = ScrollArea::vertical().id_salt(("role-rows", &p.name)).auto_shrink(false).max_height(high);
    if let Some(n) = seen {
        // the line of the keyboard is brought into sight and not further
        let id = Id::unique(("role-at", &p.name));
        let now = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        let (a, b) = (n as f32 * HIGH, (n + 1) as f32 * HIGH);
        let to = if a < now { a } else if b > now + high { b - high } else { now };
        if to != now { area_of = area_of.vertical_scroll_offset(to) }
    }
    let shown = area_of.show_rows(ui, HIGH, p.rows.len(), |ui, rows| for n in rows {
        let row = p.rows[n];
        let r = area(ui, HIGH);
        match row {
            Row::Group(k, many) => {
                let e = ui.interact(r, ui.scope_id().with(("group", k)), Sense::CLICK);
                if e.hovered() { ui.painter().rect_filled(r, 0.0, l.hover); }
                look::rule(ui, r, l);
                let shut = p.folded.contains(KINDS[k].0) && p.query.trim().is_empty();
                icon(ui, pos2(r.left() + 16.0, r.center().y), if shut { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, 16.0, l.muted);
                let name = tr(KINDS[k].1);
                text(ui, pos2(r.left() + 29.0, r.center().y), name, sans(TEXT), l.muted, r.width() - 60.0);
                if shut { ui.painter().text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, many, sans(SMALL), l.muted); }
                if look::named(e, egui::Role::Button, name).clicked() { act = Some((row, None)) }
            }
            Row::Object(k) => {
                let (o, on) = (&p.objects[k], p.at == Some(k));
                let e = ui.interact(r, ui.scope_id().with(("object", k)), Sense::CLICK);
                if on || e.hovered() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); }
                look::rule(ui, r, l);
                icon(ui, pos2(r.left() + 36.0, r.center().y), sign(o.tag), 16.0, l.text);
                text(ui, pos2(r.left() + 52.0, r.center().y), &o.name, sans(TEXT), l.text, from - r.left() - 56.0);
                if look::named(e, egui::Role::Button, &o.name).clicked() { act = Some((row, None)) }
                for (c, col) in Column::ALL.iter().enumerate() {
                    let m = p.draft.column(&o.path, *col);
                    let ring = on && p.keys && p.col == c;
                    let at = pos2(middle(c), r.center().y);
                    if ring { ui.painter().rect_stroke(Rect::from_center_size(at, vec2(52.0f32.min(wide), 28.0)), 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
                    if m == Mark::None { continue }
                    let limited = p.draft.rules(&o.path, col.main()).iter().any(|r| !r.text.trim().is_empty());
                    let b = ui.interact(Rect::from_center_size(at, vec2(wide.min(60.0), HIGH)), ui.scope_id().with(("box", k, c)), Sense::CLICK);
                    tick(ui, l, at - vec2(if limited { 11.0 } else { 0.0 }, 0.0), m, b.hovered());
                    if limited { icon(ui, at + vec2(12.0, 0.0), icons::FUNNEL, 16.0, l.warn) }
                    let name = format!("{}: {}", o.name, col.title());
                    b.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, m == Mark::On, &name));
                    if b.clicked() { act = Some((row, Some(c))) }
                    if b.hovered() && (limited || m == Mark::Half) { b.on_hover_ui(|ui| { ui.label(hint(p, &p.objects[k].path, *col, m, limited)); }); }
                }
            }
        }
    });
    let id = Id::unique(("role-at", &p.name));
    ui.data_mut(|d| d.insert_temp(id, shown.state.clamped_offset().y));
    if let Some((row, c)) = act {
        p.keys = false;
        match row { Row::Group(k, _) => p.fold(k), Row::Object(k) => { p.to(k); if let Some(c) = c { p.col = c; p.press(k, Column::ALL[c]) } } }
    }
    if let Some(n) = &p.note {
        let r = Rect::from_min_max(pos2(full.left(), full.bottom() - 32.0), full.max);
        look::rule(ui, r, l);
        let (i, t, ink) = match n { Ok(t) => (icons::CIRCLE_ALERT, t, l.acc), Err(t) => (icons::TRIANGLE_ALERT, t, l.err) };
        icon(ui, pos2(r.left() + 16.0, r.center().y), i, 15.0, ink);
        text(ui, pos2(r.left() + 32.0, r.center().y), t, sans(13.0), l.text, r.width() - 40.0);
        look::named(ui.interact(r, ui.scope_id().with("note"), Sense::hover()), egui::Role::Label, t).on_hover_text(t);
    }
}
/// What stands behind a box that is not simply on or off.
fn hint(p: &RolePage, path: &str, c: Column, m: Mark, limited: bool) -> String {
    let rights = c.rights(tag_of(path));
    let names = |on: bool| rights.iter().filter(|r| p.draft.given(path, r) == on).map(|r| right_name(r)).collect::<Vec<_>>().join(", ");
    let mut v = vec![];
    if m == Mark::Half { v.push(t!("Есть: {yes}. Нет: {no}", yes = names(true), no = names(false))) }
    if limited { v.push(t!("С ограничением").into()) }
    v.join("\n")
}
/// Keys of the table while nothing else has the keyboard. Gives the line to bring into sight.
fn keys(ui: &Ui, p: &mut RolePage, page: usize) -> Option<usize> {
    let place = |p: &RolePage| p.at.and_then(|a| p.rows.iter().position(|r| *r == Row::Object(a)));
    if std::mem::take(&mut p.reveal) { return place(p) }
    if ui.memory(|m| m.focused().is_some()) || p.template.is_some() || Popup::is_any_open(ui.ctx()) { return None }
    let hit = |k: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    let step = if hit(Key::ArrowDown) { 1 } else if hit(Key::ArrowUp) { -1 } else if hit(Key::PageDown) { page as isize } else if hit(Key::PageUp) { -(page as isize) } else if hit(Key::Home) { isize::MIN / 2 } else if hit(Key::End) { isize::MAX / 2 } else { 0 };
    if step != 0 {
        p.keys = true;
        let rows: Vec<usize> = (0..p.rows.len()).filter(|n| matches!(p.rows[*n], Row::Object(_))).collect();
        let now = place(p).and_then(|n| rows.iter().position(|r| *r == n));
        let to = match now { Some(n) => (n as isize + step).clamp(0, rows.len() as isize - 1) as usize, None => 0 };
        let line = *rows.get(to)?;
        if let Row::Object(k) = p.rows[line] { p.to(k) }
        // the heading of the first one is seen with it
        return Some(if to == 0 { 0 } else { line })
    }
    let side = if hit(Key::ArrowRight) { 1 } else if hit(Key::ArrowLeft) { -1 } else { 0isize };
    if side != 0 { p.col = (p.col as isize + side).clamp(0, 4) as usize; p.keys = true; return place(p) }
    if hit(Key::Space) { if let Some(k) = p.at { p.keys = true; p.press(k, Column::ALL[p.col]); return place(p) } }
    None
}

// ---- the chosen object

fn panel(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    ui.set_width(ui.available_width());
    let Some(o) = p.chosen().cloned() else { return whole_role(ui, l, p) };
    let r = area(ui, 22.0);
    let g = ui.painter().layout_no_wrap(one(o.tag).into(), sans(TEXT), l.muted);
    let w = text(ui, r.left_center(), &o.name, bold(TEXT), l.text, r.width() - g.size().x - 6.0);
    ui.painter().galley(pos2(r.left() + w + 5.0, r.center().y - g.size().y / 2.0), g, l.muted);

    let limits = p.limits();
    let same = p.same();
    let limited = !p.draft.rules(&o.path, "Read").is_empty();
    if limits.contains(&"Read") {
        rows(ui, l, p, "Read", t!("Какие строки видит"));
        let others: Vec<&str> = limits.iter().skip(1).filter_map(|r| Column::ALL.iter().find(|c| c.main() == *r)).map(|c| c.title()).collect();
        if !others.is_empty() && (limited || !same) {
            let names = others.iter().map(|n| format!("«{n}»")).reduce(|a, b| t!("{a} и {b}", a, b)).unwrap_or_default();
            ui.add_space(4.0);
            if toggle(ui, l, &t!("То же для {names}", names), if same { Mark::On } else { Mark::Off }) { p.set_same(!same) }
        }
    }
    if !same || !limits.contains(&"Read") {
        for r in limits.iter().filter(|r| **r != "Read") { rows(ui, l, p, r, match *r { "Insert" => t!("Какие строки добавляет"), "Update" => t!("Какие строки меняет"), _ => t!("Какие строки удаляет") }) }
    }

    let own = rights_of(o.tag);
    let more: Vec<More> = More::ALL.into_iter().filter(|m| p.draft.more(&o.path, *m) != Mark::None).collect();
    if !more.is_empty() {
        title(ui, t!("Ещё права"));
        for m in more { let now = p.draft.more(&o.path, m); if toggle(ui, l, m.title(), now) { p.leave_text(); let r = p.draft.set_more(&o.path, m, now != Mark::On); p.done(r) } }
    }
    let parts = p.parts();
    if own.is_empty() && parts.is_empty() { ui.add_space(12.0); ui.label(RichText::new(t!("Прав у этого объекта нет")).color(l.muted)); return }
    // what has nothing but these shows them at once
    let only = o.tag == "Configuration" || own.is_empty();
    if o.tag == "Configuration" { whole_role(ui, l, p) }
    let all = p.draft.rights(&o.path);
    if only { if !own.is_empty() { title(ui, t!("Права")) } } else { ui.add_space(4.0); if link(ui, l, icons::SLIDERS_HORIZONTAL, &t!("Все права 1С, {n}", n = all.len())).clicked() { p.all = !p.all } }
    if !p.all && !only { return }
    for r in all {
        let mut on = p.draft.given(&o.path, &r);
        ui.push_id(&r, |ui| if flag(ui, l, &mut on, right_name(&r)) { p.put(&o.path, &r, on) });
    }
    if parts.is_empty() { return }
    title(ui, t!("Реквизиты, таблицы, команды"));
    for path in parts {
        let tag = tag_of(&path).to_string();
        let r = area(ui, 32.0);
        if !ui.is_rect_visible(r) { continue }
        let inner = path[o.path.len()..].split('.').filter(|x| !x.is_empty()).collect::<Vec<_>>();
        let name = inner.iter().skip(1).step_by(2).copied().collect::<Vec<_>>().join(".");
        let rights = rights_of(&tag);
        for (k, right) in rights.iter().enumerate() {
            let at = pos2(r.right() - 9.0 - 34.0 * (rights.len() - 1 - k) as f32, r.center().y);
            let e = ui.interact(Rect::from_center_size(at, vec2(32.0, 32.0)), ui.scope_id().with((&path, right)), Sense::click());
            let on = p.draft.given(&path, right);
            look::flag(ui, l, at, on, e.hovered(), true);
            look::focus(ui, &e, l);
            let n = format!("{name}: {}", right_name(right));
            let told = n.clone();
            e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &told));
            if e.on_hover_text(n).clicked() { p.put(&path, right, !on) }
        }
        text(ui, pos2(r.left(), r.center().y), &name, sans(TEXT), l.text, r.width() - 34.0 * rights.len() as f32 - 8.0);
    }
}
/// A line of the list of all rights.
fn flag(ui: &mut Ui, l: &Look, on: &mut bool, name: &str) -> bool { let r = area(ui, 30.0); if !ui.is_rect_visible(r) { return false } look::check(&mut ui.new_child(UiBuilder::new().max_rect(r)), l, on, name, l.text).clicked() }
fn whole_role(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    title(ui, t!("Вся роль"));
    for (f, t) in [(Flag::Parts, t!("Реквизитам давать права сразу")), (Flag::Apart, t!("Права реквизитов не зависят от объекта"))] {
        let on = p.draft.flag(f);
        if toggle(ui, l, t, if on { Mark::On } else { Mark::Off }) { let r = p.draft.set_flag(f, !on, &p.objects).map(|_| Default::default()); p.done(r) }
    }
}
/// Which rows a right is for: all, or those of a condition.
fn rows(ui: &mut Ui, l: &Look, p: &mut RolePage, right: &str, name: &str) {
    title(ui, name);
    let Some(path) = p.chosen().map(|o| o.path.clone()) else { return };
    let rules = p.draft.rules(&path, right);
    match ui.push_id(right, |ui| seg(ui, l, [t!("Все"), t!("По условию")], !rules.is_empty() as usize)).inner {
        Some(0) => { p.typed = None; p.set_rules(right, vec![]) }
        Some(_) => { p.leave_text(); p.set_rules(right, vec![Rule { fields: vec![], text: "ГДЕ ИСТИНА".into() }]); let id = editor(&p.name, &path, right, 0); ui.memory_mut(|m| m.request_focus(id)) }
        None => {}
    }
    for (k, r) in rules.iter().enumerate() {
        ui.add_space(10.0);
        if !r.fields.is_empty() { ui.add(egui::Label::new(RichText::new(t!("Для полей: {names}", names = r.fields.join(", "))).size(SMALL).color(l.muted)).wrap()); ui.add_space(4.0) }
        ui.push_id((right, k), |ui| condition(ui, l, p, &path, right, k, &r.text));
    }
}
fn editor(role: &str, path: &str, right: &str, k: usize) -> Id { Id::unique(("restriction", role, path, right, k)) }
/// The text of a restriction with the colours of a query.
fn condition(ui: &mut Ui, l: &Look, p: &mut RolePage, path: &str, right: &str, k: usize, value: &str) {
    let id = editor(&p.name, path, right, k);
    let mine = |p: &RolePage| p.typed.as_ref().is_some_and(|t| t.0 == right && t.1 == k);
    let mut t = if mine(p) { p.typed.as_ref().map(|t| t.2.clone()).unwrap_or_default() } else { value.to_string() };
    let mut coloured = |u: &Ui, t: &dyn egui::TextBuffer, wide: f32| u.ctx().fonts_mut(|f| f.layout_job(ui_job(t.as_str(), wide, l)));
    let e = Frame::NONE.stroke(Stroke::new(1.0, if ui.memory(|m| m.has_focus(id)) { l.acc } else { l.line })).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(9, 8)).show(ui, |ui| {
        ScrollArea::vertical().id_salt("text").max_height(260.0).show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).id(id).frame(Frame::NONE).desired_rows(1).desired_width(f32::INFINITY).margin(Margin::ZERO).layouter(&mut coloured))).inner
    }).inner;
    look::named(e.clone(), egui::Role::MultilineTextInput, t!("Условие"));
    if e.changed() { if !mine(p) { p.leave_text() } p.typed = Some((right.into(), k, t)) }
    if e.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) { e.surrender_focus(); p.leave_text() }
    if e.lost_focus() && mine(p) { p.leave_text() }
    if k > 0 || right != "Read" { return }
    verdict(ui, l, p);
    // a template goes to the place of the text
    let b = link(ui, l, icons::BOOK_OPEN, t!("Взять готовый шаблон"));
    let mut act = None;
    Popup::menu(&b).width(340.0).show(|ui| {
        let all = p.draft.templates();
        if all.is_empty() { ui.label(RichText::new(t!("В этой роли шаблонов пока нет")).color(l.muted)); ui.add_space(4.0) }
        ScrollArea::vertical().max_height(300.0).show(ui, |ui| for x in &all {
            let e = line(ui, l, Line { icon: icons::BRACES, label: &x.name, note: "    ", ..Default::default() });
            let r = Rect::from_center_size(pos2(e.rect.right() - 16.0, e.rect.center().y), vec2(26.0, 26.0));
            let c = ui.interact(r, e.id.with("edit"), Sense::click());
            icon(ui, r.center(), icons::PENCIL, 14.0, if c.hovered() { l.text } else { l.muted });
            if look::named(c, egui::Role::Button, t!("Изменить шаблон")).on_hover_text(t!("Изменить шаблон")).clicked() { act = Some((true, x.clone())); ui.close() } else if e.clicked() { act = Some((false, x.clone())); ui.close() }
        });
        if line(ui, l, Line { icon: icons::PLUS, label: t!("Новый шаблон"), ..Default::default() }).clicked() { p.template = Some((None, Template::default())); p.bad = None; ui.close() }
    });
    match act {
        Some((true, x)) => { p.leave_text(); (p.template, p.bad) = (Some((Some(x.word().into()), x)), None) }
        Some((false, x)) => { p.typed = None; let mut v = p.draft.rules(path, right); if let Some(r) = v.get_mut(k) { r.text = x.call() } p.set_rules(right, v) }
        None => {}
    }
}
fn ui_job(t: &str, wide: f32, l: &Look) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    j.wrap.max_width = wide;
    let put = |j: &mut egui::text::LayoutJob, t: &str, c| j.append(t, 0.0, egui::TextFormat { font_id: mono(13.0), color: c, line_height: Some(20.0), ..Default::default() });
    for (n, s) in t.split('\n').enumerate() {
        if n > 0 { put(&mut j, "\n", l.text) }
        let (mut spans, mut at) = (vec![], 0);
        crate::bsl::query(s, &mut spans);
        for (a, b, k) in spans { if a > at { put(&mut j, &s[at..a], l.text) } put(&mut j, &s[a..b], l.code[k as usize]); at = b }
        put(&mut j, &s[at..], l.text);
    }
    if t.is_empty() { put(&mut j, "", l.text) }
    j
}
/// What was found out about the restriction: an error, how many rows it leaves, or why nobody knows.
fn verdict(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    let say = |ui: &mut Ui, i: &str, ink, t: &str| { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(16.0, 36.0), Sense::hover()); icon(ui, r.center(), i, 16.0, ink); ui.add(egui::Label::new(RichText::new(t).color(l.text)).wrap()); }); };
    let params = match &p.trial.done {
        _ if p.trial.wait.is_some() || p.trial.since.is_some() => { say(ui, icons::CLOCK, l.muted, t!("Проверяю…")); match &p.trial.done { Some(Ok(Ok(t))) => t.params.clone(), _ => vec![] } }
        None => return,
        Some(Err(x)) => { error(ui, l, x); vec![] }
        Some(Ok(Err(x))) => { say(ui, icons::TRIANGLE_ALERT, l.warn, t!("Строки не посчитаны")); ui.add(egui::Label::new(RichText::new(x).size(SMALL).color(l.muted)).wrap()); ui.add_space(6.0); vec![] }
        Some(Ok(Ok(t))) => {
            match t.rows {
                Some((n, all)) => say(ui, icons::CIRCLE_CHECK, l.warn, &t!("Проверено: видно {n} из {all} {all|строки|строк|строк}", n, all)),
                None => { let names = t.params.iter().filter(|x| x.value.is_none()).map(|x| format!("«{}»", x.name)).collect::<Vec<_>>().join(", "); say(ui, icons::TRIANGLE_ALERT, l.warn, &t!("Строки не посчитаны: не задано значение параметра сеанса {names}", names)) }
            }
            t.params.clone()
        }
    };
    if params.is_empty() { return }
    ui.label(RichText::new(t!("Проверить со значением")).size(SMALL).color(l.muted));
    ui.add_space(3.0);
    for x in params {
        let r = area(ui, 36.0);
        let half = r.width() * 0.45;
        text(ui, r.left_center(), &format!("&{}", x.name), mono(13.0), l.code[5], half - 8.0);
        let key = x.name.to_lowercase();
        let now = p.values.get(&key).cloned().or(x.value).unwrap_or_default();
        let at = Rect::from_min_max(pos2(r.left() + half, r.top() + 2.0), pos2(r.right(), r.bottom() - 2.0));
        if let (Some(t), _) = cell(ui, l, at, Id::unique(("role-value", &p.name, &key)), &now, t!("не задано"), None, true) { p.values.insert(key, t); }
    }
}
/// The window of a template: its name with parameters, its text.
fn template(ui: &mut Ui, l: &Look, p: &mut RolePage) {
    let ctx = ui.ctx().clone();
    let Some((old, mut t)) = p.template.clone() else { return };
    let (mut yes, mut no, mut gone) = (false, false, false);
    let m = egui::Modal::new(Id::unique("role-template")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(&ctx, |ui| {
        ui.set_width(620.0f32.min(ctx.content_rect().width() - 72.0));
        ui.label(RichText::new(if old.is_some() { t!("Шаблон ограничения") } else { t!("Новый шаблон") }).font(bold(18.0)));
        ui.add_space(12.0);
        look::field(ui, l, "role-template-name", t!("Имя, параметры в скобках"), &mut t.name);
        ui.add_space(8.0);
        let mut coloured = |u: &Ui, t: &dyn egui::TextBuffer, wide: f32| u.ctx().fonts_mut(|f| f.layout_job(ui_job(t.as_str(), wide, l)));
        ScrollArea::vertical().id_salt("text").max_height((ctx.content_rect().height() - 320.0).max(120.0)).show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t.text).id(Id::unique("role-template-text")).desired_rows(8).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 7)).hint_text(RichText::new("ГДЕ #Поле = &Склад").color(l.muted)).layouter(&mut coloured)));
        if let Some(x) = &p.bad { ui.add_space(6.0); error(ui, l, x) }
        ui.add_space(16.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            yes = look::main_button(ui, l, icons::CHECK, t!("Готово"), "").clicked();
            no = look::plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
            if old.is_some() { ui.with_layout(Layout::left_to_right(Align::Center), |ui| gone = link(ui, l, icons::TRASH_2, t!("Удалить")).clicked()); }
        });
    });
    if yes || gone {
        match p.draft.set_template(old.as_deref(), (!gone).then_some(&t)) {
            // what the restriction gives may be another thing now
            Ok(()) => { (p.template, p.bad, p.trial.of) = (None, None, None); return }
            Err(x) => p.bad = Some(x),
        }
    }
    p.template = if no || m.should_close() { p.bad = None; None } else { Some((old, t)) };
}
