//! How the builder of a query looks: queries of the batch above, tables at the left, joins and fields in the middle, the text at the right, rows below.
use super::{Builder, What, canvas, package};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon_button, line, main_button, mono, sans, text};
use crate::object::{area, cell};
use eframe::egui::{self, Align, Color32, CornerRadius, FontSelection, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Popup, PopupCloseBehavior, Pos2, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::query_draft::{self as draft, Row, Sum, Way};

/// How a text is typed.
#[derive(Clone, Copy, PartialEq)]
pub enum Leaned { Sans, Mono, /** On several lines. */ Many }

/// A mark of a card: smaller than those of a form.
pub fn small_flag(ui: &Ui, l: &Look, at: Pos2, on: bool) {
    let b = egui::emath::GuiRounding::round_ui(Rect::from_center_size(at, vec2(14.0, 14.0)));
    let p = ui.painter();
    p.rect(b, 3.0, if on { l.main } else { l.bg }, Stroke::new(1.0, if on { l.main } else { l.ctl }), StrokeKind::Inside);
    if on { let c = b.center(); p.line(vec![c + vec2(-3.5, 0.0), c + vec2(-1.0, 2.5), c + vec2(3.5, -2.5)], Stroke::new(1.8, Color32::WHITE)); }
}
/// A button of a sign and a word without a frame.
fn flat(ui: &mut Ui, l: &Look, i: &str, label: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text);
    let left = if i.is_empty() { 12.0 } else { 36.0 };
    let (r, e) = ui.allocate_exact_size(vec2(left + g.size().x + 12.0, 32.0), Sense::click());
    if on || e.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    if !i.is_empty() { look::icon(ui, pos2(r.left() + 20.0, r.center().y), i, 17.0, l.acc) }
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, l.text);
    look::focus(ui, &e, l);
    look::named(e, egui::Role::Button, label)
}
/// A cell in the letters of code. Gives the text when it is another one.
fn code(ui: &mut Ui, l: &Look, r: Rect, id: Id, value: &str, hint: &str) -> (Option<String>, bool) {
    let was = ui.style().override_font_id.clone();
    ui.style_mut().override_font_id = Some(mono(13.0));
    let out = cell(ui, l, r, id, value, hint, None, false);
    ui.style_mut().override_font_id = was;
    out
}
/// A text with its name above; gives it when it was changed and left.
pub fn typed(ui: &mut Ui, l: &Look, id: Id, label: &str, value: &str, how: Leaned) -> Option<String> {
    look::heading(ui, l, label);
    if how == Leaned::Many { return many(ui, id, value) }
    let r = area(ui, 32.0);
    let was = ui.style().override_font_id.clone();
    if how == Leaned::Mono { ui.style_mut().override_font_id = Some(mono(13.0)) }
    let out = cell(ui, l, r, id, value, "", None, true).0;
    ui.style_mut().override_font_id = was;
    out
}
fn many(ui: &mut Ui, id: Id, value: &str) -> Option<String> {
    let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.to_string());
    let rows = t.lines().count().clamp(2, 12);
    let e = ScrollArea::vertical().id_salt(id.with("scroll")).max_height(260.0).show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).id(id).font(FontSelection::FontId(mono(13.0))).desired_rows(rows).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)).lock_focus(true))).inner;
    let done = e.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    if done { e.surrender_focus() }
    if e.has_focus() && !done { ui.data_mut(|d| d.insert_temp(id, t)); return None }
    if !e.lost_focus() && !done { return None }
    ui.data_mut(|d| d.remove_temp::<String>(id));
    let t = t.trim().to_string();
    (t != value && !ui.input(|i| i.key_pressed(Key::Escape))).then_some(t)
}
pub fn sum_word(s: Sum) -> &'static str { match s { Sum::Sum => t!("Всего"), Sum::Count => t!("Значений"), Sum::Distinct => t!("Разных"), Sum::Min => t!("Минимум"), Sum::Max => t!("Максимум"), Sum::Avg => t!("Среднее") } }
fn way_word(w: Way) -> &'static str { match w { Way::Up => t!("По возрастанию"), Way::Down => t!("По убыванию"), Way::Tree => t!("По иерархии"), Way::TreeDown => t!("По убыванию иерархии") } }

/// Draws the page and gives what is to be said. `base`: where a query is tried.
pub fn show(ui: &mut Ui, l: &Look, b: &mut Builder, base: &str) -> Option<String> {
    b.receive();
    let edge = ui.available_rect_before_wrap();
    Panel::top("query-bar").exact_size(44.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 6))).show(ui, |ui| bar(ui, l, b, base));
    ui.painter().hline(edge.x_range(), edge.top() + 44.0, Stroke::new(1.0, l.line));

    if b.map { package::show(ui, l, b) } else {
        if b.trial.open { Panel::bottom("query-rows").resizable(true).default_size(192.0).size_range(110.0..=520.0).frame(Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 8, bottom: 0 })).show(ui, |ui| rows(ui, l, b, base)); }
        let wide = ui.available_width();
        if wide > 900.0 { Panel::left("query-tables").resizable(true).default_size(236.0).size_range(180.0..=420.0).frame(Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 12, bottom: 0 })).show(ui, |ui| tables(ui, l, b)); }
        if wide > 620.0 { Panel::right("query-text").resizable(true).default_size(392.0f32.min(wide * 0.42)).size_range(240.0..=700.0).frame(Frame::NONE).show(ui, |ui| result(ui, l, b)); }
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| middle(ui, l, b));
    }

    // a field gives its text when it loses the keyboard, only then the query is whole
    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) { b.soon = 3; ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) }
    if b.soon > 0 || b.shut { ui.ctx().request_repaint() }
    b.said()
}

// ---- the batch

fn bar(ui: &mut Ui, l: &Look, b: &mut Builder, base: &str) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if b.trial.runs() { if look::plain_button(ui, l, icons::SQUARE, t!("Остановить"), "").clicked() { b.trial.stop(); b.trial.done = Some(Err(t!("Прервано").into())) } }
            else if main_button(ui, l, icons::PLAY, t!("Проверить на базе"), t!("Выполнить до этого запроса и показать строки")).clicked() { b.map = false; b.run(ui.ctx(), base) }
            if flat(ui, l, icons::WORKFLOW, t!("Схема пакета"), b.map).clicked() { b.map = !b.map }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ScrollArea::horizontal().id_salt("query-steps").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal_centered(|ui| { ui.spacing_mut().item_spacing.x = 6.0; steps(ui, l, b) })));
        });
    });
}
fn steps(ui: &mut Ui, l: &Look, b: &mut Builder) {
    fn arrow(ui: &mut Ui, l: &Look) { ui.label(egui::RichText::new("→").color(l.muted)); }
    let chip = |ui: &mut Ui, t: &str, on: bool, bad: bool| {
        let g = ui.painter().layout_no_wrap(t.into(), sans(TEXT), if bad { l.err } else { l.text });
        let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 30.0), Sense::click());
        ui.painter().rect(r, 6.0, if on { l.sel } else if e.hovered() { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, if on { l.acc } else { l.line }), StrokeKind::Inside);
        ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
        look::focus(ui, &e, l);
        look::named(e, egui::Role::Tab, t)
    };
    let mut go = None;
    for k in 0..b.now.items.len() {
        if k > 0 { arrow(ui, l) }
        let on = k == b.cur;
        let e = chip(ui, &format!("{}  {}", k + 1, b.title(k)), on && b.way.is_empty(), b.faults.iter().any(|f| !f.warn && b.owner(f.line) == Some(k)));
        if e.clicked() { go = Some(k) }
        if on && ui.input(|i| i.pointer.any_released()) { e.scroll_to_me(None) }
    }
    if let Some(k) = go { b.go(k) }
    for n in 0..b.way.len() {
        arrow(ui, l);
        if chip(ui, t!("Вложенный запрос"), n + 1 == b.way.len(), false).clicked() { while b.way.len() > n + 1 { b.leave() } }
    }
    if !b.way.is_empty() && icon_button(ui, l, icons::ARROW_LEFT, t!("Назад"), false).clicked() { b.leave() }
    if icon_button(ui, l, icons::PLUS, t!("Добавить запрос"), false).clicked() { b.add_query(None) }
    let m = canvas::more(ui, l, t!("Свойства запроса"));
    Popup::menu(&m).width(320.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| settings(ui, l, b));

    // parts of a union, when there are some
    let n = b.here().parts.len();
    if n > 1 {
        ui.add_space(8.0);
        look::caption(ui, l, t!("Объединение"));
        for p in 0..n { if chip(ui, &(p + 1).to_string(), p == b.part, false).clicked() { (b.part, b.on) = (p, None) } }
    }
}
/// What a query has besides tables and fields.
fn settings(ui: &mut Ui, l: &Look, b: &mut Builder) {
    let q = b.here().clone();
    let id = Id::unique(("query-settings", b.cur, &b.way, b.part));
    ui.spacing_mut().item_spacing.y = 4.0;
    if let Some(n) = &q.drop {
        if let Some(t) = typed(ui, l, id.with("drop"), t!("Удаляемая таблица"), n, Leaned::Sans) { b.edit(|q, _| { q.drop = Some(draft::name(&t)?); Ok(()) }); }
    } else {
        if b.way.is_empty() { if let Some(t) = typed(ui, l, id.with("into"), t!("Поместить во временную таблицу"), &q.into, Leaned::Sans) { b.edit(|q, _| { q.into = if t.is_empty() { String::new() } else { draft::name(&t)? }; Ok(()) }); } }
        if !q.into.is_empty() { if let Some(t) = typed(ui, l, id.with("index"), t!("Индексировать по"), &q.index_shown(), Leaned::Mono) { b.edit(|q, _| q.set_index(&t)); } }
        if let Some(p) = q.parts.get(b.part) {
            if let Some(t) = typed(ui, l, id.with("top"), t!("Первые, строк"), &p.top.map(|n| n.to_string()).unwrap_or_default(), Leaned::Sans) { b.edit(|q, p| { q.parts[p].top = if t.is_empty() { None } else { Some(t.parse().map_err(|_| t!("Не понято: «{x}»", x = t))?) }; Ok(()) }); }
            let mut on = p.distinct;
            if look::check(ui, l, &mut on, t!("Без повторов"), l.text).clicked() { b.edit(|q, p| { q.parts[p].distinct = on; Ok(()) }); }
            if b.part > 0 { let mut on = p.all; if look::check(ui, l, &mut on, t!("Добавлять с повторами"), l.text).clicked() { b.edit(|q, p| { q.parts[p].all = on; Ok(()) }); } }
        }
        let mut on = q.allowed;
        if look::check(ui, l, &mut on, t!("Только разрешённые"), l.text).clicked() { b.edit(|q, _| { q.allowed = on; Ok(()) }); }
        if q.into.is_empty() {
            let (sums, by) = (q.sums.join(", "), q.by_shown());
            let a = typed(ui, l, id.with("sums"), t!("Итоги: что считать"), &sums, Leaned::Mono);
            let z = typed(ui, l, id.with("by"), t!("Итоги: по каким полям"), &by, Leaned::Mono);
            if a.is_some() || z.is_some() { b.edit(|q, _| q.set_totals(&a.unwrap_or(sums), &z.unwrap_or(by))); }
        }
        ui.separator();
        if line(ui, l, Line { icon: icons::PLUS, label: t!("Объединить с ещё одним"), ..Default::default() }).clicked() { let mut at = 0; b.edit(|q, _| { at = q.add_part(); Ok(()) }); (b.part, b.on) = (at, None); ui.close() }
        if q.parts.len() > 1 && line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Убрать эту часть объединения"), ..Default::default() }).clicked() { b.edit(|q, p| { q.remove_part(p); Ok(()) }); ui.close() }
    }
    if !b.way.is_empty() { return }
    if !q.into.is_empty() && line(ui, l, Line { icon: icons::PLUS, label: t!("Добавить удаление этой таблицы"), ..Default::default() }).clicked() { b.add_query(Some(q.into.clone())); ui.close() }
    if b.now.items.len() > 1 && line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Убрать запрос из пакета"), ..Default::default() }).clicked() { b.remove_query(); ui.close() }
}

// ---- tables of the configuration

fn tables(ui: &mut Ui, l: &Look, b: &mut Builder) {
    let mut t = b.find.clone();
    let e = ui.scope(|ui| { ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, l.ctl); ui.add(egui::TextEdit::singleline(&mut t).id(Id::unique("query-find")).hint_text(egui::RichText::new(t!("Таблица или поле")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin { left: 36, right: 10, top: 7, bottom: 7 })) }).inner;
    look::icon(ui, pos2(e.rect.left() + 19.0, e.rect.center().y), icons::SEARCH, 16.0, l.muted);
    if e.changed() { b.find = t; b.grow() }
    ui.add_space(8.0);
    let (mut fold, mut add) = (None, None);
    ScrollArea::vertical().id_salt("query-tree").auto_shrink(false).show_rows(ui, look::ROW, b.tree.len(), |ui, rows| for i in rows {
        let x = b.tree[i].clone();
        let high = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), look::ROW));
        let near = x.what != What::Folder && ui.rect_contains_pointer(high);
        let e = line(ui, l, Line { leaf: false, depth: x.depth, fold: x.fold, icon: x.icon, label: &x.label, on: b.leaf.as_ref() == Some(&x.id), note: if near { "    " } else { "" }, tint: None });
        if x.what != What::Folder {
            // the same place is pressed and pulled
            let hand = ui.interact(e.rect, e.id.with("hand"), Sense::drag());
            hand.dnd_set_drag_payload(x.what.clone());
            if hand.dragged() { if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { ghost(ui, l, p, x.icon, &x.label) } }
        }
        if near {
            let r = Rect::from_center_size(pos2(high.right() - 16.0, high.center().y), vec2(26.0, 26.0));
            let p = ui.interact(r, e.id.with("add"), Sense::click());
            if p.hovered() { ui.painter().rect_filled(r, 5.0, l.sel); }
            look::icon(ui, r.center(), icons::PLUS, 15.0, if p.hovered() { l.text } else { l.muted });
            if look::named(p, egui::Role::Button, t!("Добавить в запрос")).on_hover_text(t!("Добавить в запрос")).clicked() { add = Some(x.what.clone()) }
        }
        let enter = e.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (e.double_clicked() || enter) && x.what != What::Folder { add = Some(x.what.clone()) }
        // the second press of two does not fold what the first has opened
        else if e.clicked() && !e.double_clicked() { b.leaf = Some(x.id.clone()); if x.fold.is_some() { fold = Some(x.id) } }
    });
    if b.tree.is_empty() { ui.label(egui::RichText::new(t!("Ничего не найдено")).color(l.muted)); }
    if let Some(id) = fold { b.unfold(&id) }
    if let Some(x) = add { canvas::drop_leaf(b, &x) }
}
/// What is carried by the pointer.
fn ghost(ui: &Ui, l: &Look, at: Pos2, icon: &str, label: &str) {
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("query-ghost")));
    let g = p.layout_no_wrap(label.into(), sans(13.0), l.text);
    let r = Rect::from_min_size(at + vec2(12.0, 6.0), vec2(g.size().x + 38.0, 28.0));
    p.rect(r, 6.0, l.bg, Stroke::new(1.0, l.acc), StrokeKind::Inside);
    p.text(pos2(r.left() + 16.0, r.center().y + 1.0), egui::Align2::CENTER_CENTER, icon, look::icons(15.0), l.acc);
    p.galley(pos2(r.left() + 28.0, r.center().y - g.size().y / 2.0), g, l.text);
}

// ---- joins and fields

fn middle(ui: &mut Ui, l: &Look, b: &mut Builder) {
    if let Some(n) = b.here().drop.clone() {
        ui.vertical_centered(|ui| { ui.add_space(ui.available_height() * 0.35); ui.label(egui::RichText::new(t!("Этот запрос удаляет временную таблицу {n}", n)).color(l.muted)); });
        return
    }
    Panel::top("query-joins").resizable(true).default_size(206.0).size_range(120.0..=560.0).frame(Frame::NONE).show(ui, |ui| canvas::show(ui, l, b));
    egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 16, right: 0, top: 4, bottom: 0 })).show(ui, |ui| {
        let all = ui.available_rect_before_wrap();
        let back = ui.interact(all, Id::unique("query-fields"), Sense::hover());
        if let Some(x) = back.dnd_release_payload::<What>() { canvas::drop_leaf(b, &x) }
        if let Some(h) = back.dnd_release_payload::<canvas::Held>() { canvas::take(b, &h) }
        ScrollArea::vertical().id_salt(("query-fields", b.cur, &b.way, b.part)).auto_shrink(false).show(ui, |ui| { ui.set_max_width(ui.available_width() - 16.0); fields(ui, l, b) });
    });
}
const HIGH: f32 = 36.0;
/// Shares of the width: expression, name, sum, condition, order.
const SHARES: [f32; 5] = [0.38, 0.19, 0.17, 0.15, 0.11];
fn cells(r: Rect) -> [Rect; 5] { let mut x = r.left(); SHARES.map(|s| { let w = s * r.width(); let c = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())); x += w; c }) }

fn fields(ui: &mut Ui, l: &Look, b: &mut Builder) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let head = area(ui, 32.0);
    for (c, t) in cells(head).iter().zip([t!("Поле или выражение"), t!("Имя"), t!("Свод"), t!("Условие"), t!("Порядок")]) { text(ui, pos2(c.left() + 2.0, c.center().y), t, bold(SMALL), l.muted, c.width() - 10.0); }
    ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, l.line));

    let rows = b.here().rows(b.part);
    let place = Id::unique(("query-row", b.cur, &b.way, b.part));
    // fields inside of a line do not move the next one
    let all = area(ui, HIGH * (rows.len() + 1) as f32);
    let line = |n: usize| Rect::from_min_size(all.min + vec2(0.0, HIGH * n as f32), vec2(all.width(), HIGH));
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(all));
    for (n, x) in rows.iter().enumerate() { row(ui, l, b, x, n, line(n), place.with(n)) }

    // the last line takes what is written
    let r = line(rows.len());
    let id = place.with("new");
    let empty = !ui.memory(|m| m.has_focus(id)) && ui.data(|d| d.get_temp::<String>(id)).is_none_or(|t| t.is_empty());
    let (t, enter) = code(ui, l, r.shrink2(vec2(0.0, 2.0)).translate(vec2(-6.0, 0.0)), id, "", "");
    if empty { text(ui, pos2(r.left() + 2.0, r.center().y), t!("Перетащите поле сюда или напишите"), sans(TEXT), l.muted, r.width() - 8.0); }
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, l.line));
    if let Some(t) = t.filter(|t| !t.is_empty()) {
        // a comparison is a condition, not a field
        let test = draft::parted(&t).is_some();
        let done = b.edit(|q, p| if test { q.add_test(p, &t) } else { q.add_field(p, &t).map(|_| ()) });
        if !done { ui.data_mut(|d| d.insert_temp(id, t)); }
        if enter { ui.memory_mut(|m| m.request_focus(id)) }
    }
}
fn row(ui: &mut Ui, l: &Look, b: &mut Builder, x: &Row, n: usize, r: Rect, id: Id) {
    let near = ui.rect_contains_pointer(r);
    if near { ui.painter().rect_filled(r, 0.0, l.hover); }
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, l.line));
    let c = cells(r).map(|c| c.shrink2(vec2(0.0, 2.0)).translate(vec2(-6.0, 0.0)));
    let bare = x.field.is_none() && x.filter.is_some() && x.test.is_empty();

    // ---- the expression; a long one has a window of its own
    let place = if bare { Rect::from_min_max(c[0].min, c[3].max) } else { c[0].with_max_x(c[0].right() - 4.0) };
    let long = x.expr.contains('\n') || x.expr.chars().count() > 200;
    if long {
        let e = ui.interact(place, id.with("long"), Sense::click());
        if e.hovered() || e.has_focus() { ui.painter().rect_stroke(place, 6.0, Stroke::new(1.0, l.line), StrokeKind::Inside); }
        text(ui, pos2(place.left() + 8.0, place.center().y), &x.expr.split_whitespace().collect::<Vec<_>>().join(" "), mono(13.0), l.text, place.width() - 12.0);
        let e = look::named(e, egui::Role::Button, t!("Выражение")).on_hover_text(x.expr.clone());
        Popup::menu(&e).width(520.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| if let Some(t) = typed(ui, l, id.with("many"), t!("Выражение"), &x.expr, Leaned::Many) { b.edit(|q, p| q.set_row(p, x, &t, x.sum)); });
    } else if let (Some(t), _) = code(ui, l, place, id.with("expr"), &x.expr, "") { if t.is_empty() { b.edit(|q, p| { q.remove_row(p, x); Ok(()) }); } else { b.edit(|q, p| q.set_row(p, x, &t, x.sum)); } return }
    if bare { return menu(ui, l, b, x, n, c[4], id, near) }

    // ---- the name; a line without one only filters, groups or orders
    let name = c[1].with_max_x(c[1].right() - 4.0);
    match x.field {
        Some(k) if b.part == 0 && !x.name.is_empty() && x.name != "*" => if let (Some(t), _) = cell(ui, l, name, id.with("name"), &x.name, "", None, false) { b.edit(|q, _| q.rename_field(k, &t)); return },
        Some(_) => { text(ui, pos2(name.left() + 8.0, name.center().y), &x.name, sans(TEXT), l.muted, name.width() - 8.0); }
        None => {
            look::icon(ui, pos2(name.left() + 15.0, name.center().y), icons::EYE_OFF, 14.0, l.muted);
            ui.interact(name, id.with("unseen"), Sense::hover()).on_hover_text(t!("В результат не выводится"));
        }
    }

    // ---- the sum
    let e = pick(ui, l, c[2].with_max_x(c[2].right() - 4.0), id.with("sum"), &x.sum.map(sum_word).map(String::from).unwrap_or_else(|| if x.field.is_none() && x.group.is_some() { t!("Группировка").into() } else { String::new() }), "", t!("Свод"));
    Popup::menu(&e).width(200.0).show(|ui| for s in std::iter::once(None).chain(Sum::ALL.map(Some)) {
        let label = s.map_or(t!("Без свода"), sum_word);
        if line(ui, l, Line { icon: if s == x.sum { icons::CHECK } else { " " }, label, on: s == x.sum, ..Default::default() }).clicked() { b.edit(|q, p| q.set_row(p, x, &x.expr, s)); }
    });

    // ---- the condition and the order
    if let (Some(t), _) = code(ui, l, c[3].with_max_x(c[3].right() - 4.0), id.with("test"), &x.test, "") { if !b.edit(|q, p| q.set_test(p, x, &t)) { ui.data_mut(|d| d.insert_temp(id.with("test"), t)); } return }
    let way = x.order.and_then(|k| b.here().order.get(k).map(|s| (k, s.way)));
    if b.part == 0 && x.name != "*" {
        let sign = way.map_or("", |w| if matches!(w.1, Way::Up | Way::Tree) { icons::ARROW_UP } else { icons::ARROW_DOWN });
        let r = c[4].with_max_x(c[4].right() - if near { 26.0 } else { 0.0 });
        let e = pick(ui, l, r, id.with("order"), &way.map(|w| (w.0 + 1).to_string()).unwrap_or_default(), sign, t!("Порядок"));
        let last = b.here().order.len();
        Popup::menu(&e).width(240.0).show(|ui| {
            for w in std::iter::once(None).chain(Way::ALL.map(Some)) {
                let on = w == way.map(|w| w.1);
                if line(ui, l, Line { icon: if on { icons::CHECK } else { " " }, label: w.map_or(t!("Без порядка"), way_word), on, ..Default::default() }).clicked() { b.edit(|q, _| { q.set_way(x, w); Ok(()) }); }
            }
            let Some((k, _)) = way else { return };
            if k > 0 && line(ui, l, Line { icon: icons::CHEVRON_UP, label: t!("Раньше других"), ..Default::default() }).clicked() { b.edit(|q, _| { q.order.swap(k, k - 1); Ok(()) }); }
            if k + 1 < last && line(ui, l, Line { icon: icons::CHEVRON_DOWN, label: t!("Позже других"), ..Default::default() }).clicked() { b.edit(|q, _| { q.order.swap(k, k + 1); Ok(()) }); }
        });
    }
    menu(ui, l, b, x, n, c[4], id, near)
}
/// What is done with a whole line.
#[allow(clippy::too_many_arguments)]
fn menu(ui: &mut Ui, l: &Look, b: &mut Builder, x: &Row, n: usize, c: Rect, id: Id, near: bool) {
    let r = Rect::from_center_size(pos2(c.right() - 8.0, c.center().y), vec2(24.0, 26.0));
    let e = ui.interact(r, id.with("menu"), Sense::click());
    if !near && !e.has_focus() && !Popup::is_id_open(ui.ctx(), Popup::default_response_id(&e)) { return }
    if e.hovered() { ui.painter().rect_filled(r, 5.0, l.sel); }
    look::icon(ui, r.center(), icons::ELLIPSIS, 15.0, if e.hovered() { l.text } else { l.muted });
    look::focus(ui, &e, l);
    let e = look::named(e, egui::Role::Button, t!("Действия")).on_hover_text(t!("Действия"));
    let last = b.here().names.len();
    Popup::menu(&e).width(200.0).show(|ui| {
        if x.field.is_some() {
            if n > 0 && line(ui, l, Line { icon: icons::CHEVRON_UP, label: t!("Выше"), ..Default::default() }).clicked() { b.edit(|q, _| { q.move_field(n, n - 1); Ok(()) }); }
            if n + 1 < last && line(ui, l, Line { icon: icons::CHEVRON_DOWN, label: t!("Ниже"), ..Default::default() }).clicked() { b.edit(|q, _| { q.move_field(n, n + 1); Ok(()) }); }
        }
        if line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Убрать"), ..Default::default() }).clicked() { b.edit(|q, p| { q.remove_row(p, x); Ok(()) }); }
    });
}
/// A cell that opens a list: quiet until the pointer comes.
fn pick(ui: &mut Ui, l: &Look, r: Rect, id: Id, t: &str, sign: &str, name: &str) -> Response {
    let e = ui.interact(r, id, Sense::click());
    let on = e.has_focus() || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&e));
    if on || e.hovered() { ui.painter().rect_stroke(r, 6.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { l.acc } else { l.line }), StrokeKind::Inside); }
    let mut x = r.left() + 8.0;
    if !sign.is_empty() { look::icon(ui, pos2(x + 6.0, r.center().y), sign, 13.0, l.text); x += 16.0 }
    text(ui, pos2(x, r.center().y + 1.0), t, sans(TEXT), l.text, r.right() - x - if e.hovered() { 20.0 } else { 2.0 });
    if e.hovered() && r.width() > 44.0 { look::icon(ui, pos2(r.right() - 11.0, r.center().y), icons::CHEVRON_DOWN, 13.0, l.muted) }
    let n = format!("{name}: {t}");
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n));
    e
}

// ---- the text

fn result(ui: &mut Ui, l: &Look, b: &mut Builder) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let r = area(ui, 44.0);
    text(ui, pos2(r.left() + 16.0, r.center().y), t!("Текст"), bold(15.0), l.text, 120.0);
    let copy = Rect::from_center_size(pos2(r.right() - 24.0, r.center().y), vec2(32.0, 32.0));
    ui.scope_builder(UiBuilder::new().max_rect(copy), |ui| if icon_button(ui, l, icons::COPY, t!("Скопировать текст"), false).clicked() { ui.ctx().copy_text(b.text.clone()); b.tell(t!("Текст запроса скопирован")) });
    let (sign, words, ink) = b.verdict(l);
    let g = ui.painter().layout_no_wrap(words.clone(), sans(SMALL), ink);
    let x = copy.left() - 4.0 - g.size().x;
    look::icon(ui, pos2(x - 11.0, r.center().y), sign, 14.0, ink);
    ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
    look::named(ui.interact(Rect::from_min_max(pos2(x - 20.0, r.top()), pos2(copy.left(), r.bottom())), Id::unique("query-verdict"), Sense::hover()), egui::Role::Label, &words);

    Panel::bottom("query-put").exact_size(49.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 8))).show(ui, |ui| {
        look::rule(ui, ui.max_rect().expand2(vec2(16.0, 8.0)), l);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_enabled_ui(b.bad.is_empty(), |ui| if main_button(ui, l, icons::CORNER_DOWN_LEFT, t!("Вставить в код"), "Ctrl+Enter").clicked() { b.soon = 2 });
            if flat(ui, l, "", t!("Отмена"), false).clicked() { b.shut = true }
        });
    });
    // what is wrong, and what goes with the old text
    let loses = b.now.items.iter().any(|x| x.loses()) || b.place.remarks && b.dirty();
    if loses || !b.faults.is_empty() {
        Panel::bottom("query-faults").show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 8, bottom: 8 })).show(ui, |ui| ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
            let mut say = |t: &str, ink: Color32| { ui.add(egui::Label::new(egui::RichText::new(t).color(ink).size(13.0)).wrap()); ui.add_space(4.0) };
            if loses { say(t!("Комментарии в изменённом запросе не сохранятся"), l.warn) }
            // those of the query on the screen go first, others have its name
            for own in [true, false] {
                for f in &b.faults {
                    let k = b.owner(f.line);
                    if (k == Some(b.cur)) != own { continue }
                    let said = t!("Строка {n}: {text}", n = f.line - k.map_or(0, |k| b.at[k].0), text = f.text);
                    say(&match k { Some(k) if !own => format!("{}  {}. {said}", k + 1, b.title(k)), _ => said }, if f.warn { l.warn } else { l.err })
                }
            }
        }));
    }
    const ROW: f32 = 20.0;
    let (from, to) = b.at.get(b.cur).copied().unwrap_or_default();
    let lines: Vec<&str> = b.text.lines().skip(from).take(to - from).collect();
    let font = mono(13.0);
    ScrollArea::both().id_salt("query-code").auto_shrink(false).show_rows(ui, ROW, lines.len(), |ui, rows| for k in rows {
        let mut spans = vec![];
        crate::bsl::query(lines[k], &mut spans);
        let g = ui.painter().layout_job(crate::edit::job(lines[k], &spans, l, &font));
        let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 32.0, ROW), Sense::hover());
        let cell = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж'));
        ui.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, l.text);
        for f in b.faults.iter().filter(|f| f.line == from + k + 1) {
            let at = |n: usize| r.left() + 16.0 + crate::text::column(lines[k], lines[k].char_indices().nth(n - 1).map_or(lines[k].len(), |x| x.0)) as f32 * cell;
            crate::edit::wave(ui.painter(), at(f.from.max(1)), at(f.to.max(2)), r.bottom() - 2.0, if f.warn { l.warn } else { l.err });
        }
    });
}

// ---- rows from the base

fn rows(ui: &mut Ui, l: &Look, b: &mut Builder, base: &str) {
    ui.set_min_height(ui.available_height());
    ui.spacing_mut().item_spacing.y = 0.0;
    let stale = b.stale();
    let mut again = false;
    ui.horizontal(|ui| {
        ui.set_height(32.0);
        ui.label(egui::RichText::new(t!("Результат")).font(bold(TEXT)));
        let said = if b.trial.runs() { t!("Выполняется…").to_string() } else {
            match &b.trial.done {
                Some(Ok(t)) => {
                    let mut v = vec![if t.more { t!("первые {n} {n|строка|строки|строк}", n = t.rows.len()) } else { t!("{n} {n|строка|строки|строк}", n = t.rows.len()) }, t!("{ms} мс", ms = t.ms)];
                    if let Some(i) = t.index { v.push(if i { t!("индекс работал") } else { t!("индекс не помог: таблица читается целиком") }.into()) }
                    if stale { v.push(t!("запрос с тех пор изменён").into()) }
                    v.join(", ")
                }
                _ => String::new(),
            }
        };
        ui.label(egui::RichText::new(said).color(l.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, l, icons::X, t!("Закрыть"), false).clicked() { b.trial.stop(); b.trial.open = false }
            ScrollArea::horizontal().id_salt("query-params").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| for n in b.params().into_iter().rev() {
                let low = n.to_lowercase();
                let t = b.trial.values.entry(low.clone()).or_default();
                let e = ui.allocate_ui(vec2(180.0, 32.0), |ui| look::field(ui, l, &format!("query-param-{low}"), t!("пусто"), t)).inner.on_hover_text(t!("Название, код или номер, число, дата 31.01.2026, да или нет. Для списка: через точку с запятой"));
                if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { again = true }
                ui.label(egui::RichText::new(format!("&{n} =")).font(mono(13.0)).color(l.muted));
            });
        });
    });
    if again { b.run(ui.ctx(), base) }
    let t = match &b.trial.done { None => return, Some(Err(x)) => { ui.add_space(8.0); ScrollArea::vertical().show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(x).color(l.err)).wrap())); return } Some(Ok(t)) => t };
    if t.cols.is_empty() { return }

    // columns are as wide as their words, the first ones take what is left
    let w = |t: &str, f| ui.painter().layout_no_wrap(t.chars().take(60).collect(), f, l.text).size().x;
    let mut wide: Vec<f32> = t.cols.iter().enumerate().map(|(k, c)| t.rows.iter().take(40).map(|r| w(&r[k], sans(TEXT))).fold(w(&c.name, bold(SMALL)), f32::max).clamp(48.0, 320.0) + 24.0).collect();
    let (sum, room) = (wide.iter().sum::<f32>(), ui.available_width() - 12.0);
    if sum < room { let k = room / sum; wide.iter_mut().for_each(|x| *x *= k) }
    let whole: f32 = wide.iter().sum();
    ScrollArea::horizontal().id_salt("query-rows-wide").auto_shrink(false).show(ui, |ui| {
        ui.set_width(whole);
        let put = |ui: &Ui, r: Rect, k: usize, t: &str, font: egui::FontId, ink: Color32| {
            let x = r.left() + wide[..k].iter().sum::<f32>();
            let c = Rect::from_min_size(pos2(x, r.top()), vec2(wide[k], r.height()));
            if !b.trial.done.as_ref().is_some_and(|d| d.as_ref().is_ok_and(|t| t.cols[k].number)) { text(ui, pos2(c.left(), c.center().y), t, font, ink, c.width() - 12.0); return }
            let g = ui.painter().layout_no_wrap(t.into(), font, ink);
            ui.painter().with_clip_rect(c.intersect(ui.clip_rect())).galley(pos2(c.right() - 12.0 - g.size().x, c.center().y - g.size().y / 2.0), g, ink);
        };
        let head = ui.allocate_exact_size(vec2(whole, 32.0), Sense::hover()).0;
        for (k, c) in t.cols.iter().enumerate() { put(ui, head, k, &c.name, bold(SMALL), l.muted) }
        ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, l.line));
        ScrollArea::vertical().id_salt("query-rows-high").auto_shrink(false).show_rows(ui, HIGH, t.rows.len(), |ui, seen| for n in seen {
            let r = ui.allocate_exact_size(vec2(whole, HIGH), Sense::hover()).0;
            if ui.rect_contains_pointer(r) { ui.painter().rect_filled(r, CornerRadius::ZERO, l.hover); }
            for (k, x) in t.rows[n].iter().enumerate() { put(ui, r, k, x.lines().next().unwrap_or(""), sans(TEXT), l.text) }
            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, l.line));
        });
    });
}
