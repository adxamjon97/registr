//! Tables of a query as cards on a dotted paper, with lines of joins between them.
use super::{Builder, view::{Leaned, small_flag, typed}};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon_button, line, sans, text};
use eframe::egui::{self, Align2, CursorIcon, Id, Key, Modifiers, Popup, PopupCloseBehavior, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, epaint::CubicBezierShape, pos2, vec2};
use registr::query_draft::{Join, Source, Table};

const WIDE: f32 = 196.0;
const HEAD: f32 = 34.0;
const ROW: f32 = 26.0;
/// So many fields are seen in a card at once.
const MOST: usize = 5;
/// A field of a card under the hand: the table and the name.
#[derive(Clone)]
pub struct Held { from: usize, field: String }

pub fn word(j: Join) -> &'static str { match j { Join::Left => t!("все + совпавшие"), Join::Right => t!("совпавшие + все"), Join::Full => t!("все + все"), Join::Inner => t!("только совпавшие") } }
fn long(j: Join) -> &'static str { match j { Join::Left => t!("Левое: все строки слева"), Join::Right => t!("Правое: все строки справа"), Join::Full => t!("Полное: все строки обеих"), Join::Inner => t!("Внутреннее: только совпавшие") } }

/// Points of the paper.
pub fn dots(ui: &Ui, l: &Look, r: Rect) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let seen = p.clip_rect();
    let first = |from: f32, seen: f32| from + 10.0 + ((seen - from - 10.0) / 20.0).floor().max(0.0) * 20.0;
    let mut y = first(r.top(), seen.top());
    while y < seen.bottom() { let mut x = first(r.left(), seen.left()); while x < seen.right() { p.circle_filled(pos2(x, y), 1.0, l.line); x += 20.0 } y += 20.0 }
}

impl Builder {
    fn spot(&self, s: &Source) -> String { format!("{} {:?} {} {}", self.cur, self.way, self.part, s.alias.to_lowercase()) }
    /// Where cards stand: the ones that are joined go to the right of theirs, unless a hand has put them elsewhere.
    fn places(&self, tall: &[f32]) -> Vec<Vec2> {
        let Some(p) = self.shown() else { return vec![] };
        let mut deep = vec![0usize; p.sources.len()];
        for _ in 0..p.links.len() { for x in &p.links { deep[x.to] = deep[x.from] + 1 } }
        let mut next: Vec<f32> = vec![];
        (0..deep.len()).map(|k| {
            let d = deep[k];
            while next.len() <= d { next.push(20.0 + 26.0 * next.len().min(1) as f32) }
            let at = vec2(20.0 + (WIDE + 124.0) * d as f32, next[d]);
            next[d] += tall[k] + 20.0;
            self.spots.get(&self.spot(&p.sources[k])).copied().unwrap_or(at)
        }).collect()
    }
}

/// Draws the paper with its cards; what was asked of it is done at once.
pub fn show(ui: &mut Ui, l: &Look, b: &mut Builder) {
    let paper = ui.available_rect_before_wrap();
    // a panel takes the size of what is in it
    ui.expand_to_include_rect(paper);
    ui.painter().rect_filled(paper, 0.0, l.bg);
    dots(ui, l, paper);
    let Some(part) = b.shown().cloned() else { return };
    let fields: Vec<_> = (0..part.sources.len()).map(|k| b.fields(k)).collect();
    let tall: Vec<f32> = fields.iter().map(|f| HEAD + ROW * f.0.len().clamp(1, MOST) as f32 + 2.0).collect();
    let places = b.places(&tall);
    let back = ui.interact(paper, Id::unique("query-paper"), Sense::click());
    if back.clicked() { b.on = None; ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) }
    if let Some(x) = back.dnd_release_payload::<super::What>() {
        drop_leaf(b, &x);
        // a table that nothing is joined to stays where the hand has left it
        if let (true, Some(k), Some(p)) = (b.reveal, b.on, ui.input(|i| i.pointer.latest_pos())) {
            let free = b.shown().filter(|p| k > 0 && !p.links.iter().any(|x| x.from == k || x.to == k)).map(|p| b.spot(&p.sources[k]));
            let at = p - paper.min + ui.data(|d| d.get_temp::<Vec2>(Id::unique("query-shift"))).unwrap_or_default() - vec2(30.0, 16.0);
            if let Some(n) = free { b.spots.insert(n, at.max(vec2(8.0, 8.0))); }
        }
        ui.ctx().request_repaint();
        return
    }
    if part.sources.is_empty() { ui.painter().text(paper.center(), Align2::CENTER_CENTER, t!("Перетащите таблицу слева или нажмите на ней дважды"), sans(TEXT), l.muted); return }

    ScrollArea::both().id_salt(("query-paper", b.cur, &b.way, b.part)).auto_shrink(false).show(ui, |ui| {
        let size = places.iter().zip(&tall).fold(Vec2::ZERO, |s, (p, h)| s.max(*p + vec2(WIDE + 20.0, h + 20.0)));
        ui.set_min_size(size);
        let zero = ui.min_rect().min;
        ui.data_mut(|d| d.insert_temp(Id::unique("query-shift"), paper.min - zero));
        let rect = |k: usize| Rect::from_min_size(zero + places[k], vec2(WIDE, tall[k]));
        if let Some(k) = b.on.filter(|k| std::mem::take(&mut b.reveal) && *k < places.len()) { ui.scroll_to_rect(rect(k).expand(12.0), None) }
        let mut pills = vec![];
        for (n, x) in part.links.iter().enumerate() {
            let (a, z) = (rect(x.from), rect(x.to));
            // the line leaves the side that looks at the other card
            let right = z.left() >= a.right() - 20.0;
            let (from, to) = if right { (pos2(a.right(), a.top() + 42.0), pos2(z.left(), z.top() + 42.0)) } else if z.right() <= a.left() + 20.0 { (pos2(a.left(), a.top() + 42.0), pos2(z.right(), z.top() + 42.0)) } else { (pos2(a.right(), a.top() + 42.0), pos2(z.right(), z.top() + 42.0)) };
            let bend = ((to.x - from.x).abs() * 0.6).max(50.0);
            let (out, into) = (if from.x == a.right() { bend } else { -bend }, if to.x == z.left() { -bend } else { bend });
            let way = CubicBezierShape::from_points_stroke([from, from + vec2(out, 0.0), to + vec2(into, 0.0), to], false, egui::Color32::TRANSPARENT, Stroke::new(2.0, l.acc));
            let mid = way.sample(0.5);
            ui.painter().add(Shape::CubicBezier(way));
            pills.push((n, mid));
        }
        for k in 0..part.sources.len() { card(ui, l, b, &part, k, rect(k), &fields[k]) }
        for (n, mid) in pills { pill(ui, l, b, &part, n, mid) }
        // a line that a hand pulls from a field
        if let (Some(h), Some(p)) = (egui::DragAndDrop::payload::<Held>(ui.ctx()), ui.input(|i| i.pointer.latest_pos())) {
            if h.from < part.sources.len() { let r = rect(h.from); ui.painter().line_segment([pos2(if p.x > r.center().x { r.right() } else { r.left() }, p.y.clamp(r.top(), r.bottom())), p], Stroke::new(2.0, l.acc)); ui.ctx().request_repaint() }
        }
    });
    let free = !ui.ctx().text_edit_focused() && !Popup::is_any_open(ui.ctx());
    if let Some(k) = b.on.filter(|_| free) { if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) { b.edit(|q, p| { q.remove_source(p, k); Ok(()) }); } }
}
/// A leaf of the tree let go over the paper.
pub fn drop_leaf(b: &mut Builder, x: &super::What) { match x { super::What::Table(t) => { b.add_table(t); } super::What::Field(t, f) => b.add_field(t, f), _ => {} } }

fn card(ui: &mut Ui, l: &Look, b: &mut Builder, part: &registr::query_draft::Part, k: usize, r: Rect, fields: &(super::Fields, bool)) {
    let s = &part.sources[k];
    let id = Id::unique(("query-card", b.spot(s)));
    let on = b.on == Some(k);
    ui.painter().rect(r, 8.0, l.bg, Stroke::new(if on { 2.0 } else { 1.0 }, if on { l.acc } else { l.ctl }), StrokeKind::Inside);
    let head = Rect::from_min_size(r.min, vec2(WIDE, HEAD));
    let inner = matches!(s.table, Table::Inner { .. });
    let (name, full) = match &s.table { Table::Named { name, .. } => (name.split_once('.').map_or(name.as_str(), |x| x.1), name.clone()), Table::Temp { name } => (name.as_str(), name.clone()), Table::Inner { .. } => (t!("Запрос"), t!("Вложенный запрос").into()) };
    let label = if s.alias.is_empty() || s.alias.to_lowercase() == name.to_lowercase() { name.to_string() } else { format!("{name} КАК {}", s.alias) };

    // ---- the head: pulled by it, the card moves
    let e = ui.interact(head, id, Sense::click_and_drag());
    e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if e.clicked() || e.drag_started() { b.on = Some(k); e.request_focus() }
    if e.dragged() { let at = b.spots.entry(b.spot_of(s)).or_insert(r.min - ui.min_rect().min); *at = (*at + e.drag_delta()).max(vec2(4.0, 4.0)) }
    if e.double_clicked() && inner { return b.enter(k) }
    let params = matches!(&s.table, Table::Named { params, .. } if params.iter().any(|x| !x.trim().is_empty()));
    let menu = Rect::from_center_size(pos2(head.right() - 18.0, head.center().y), Vec2::splat(26.0));
    let m = ui.interact(menu, id.with("menu"), Sense::click());
    let near = on || ui.rect_contains_pointer(r) || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&m));
    look::icon(ui, pos2(head.left() + 19.0, head.center().y), Builder::icon_of(&s.table), 15.0, if b.lost(k) { l.err } else { l.acc });
    text(ui, pos2(head.left() + 33.0, head.center().y), &label, bold(13.0), l.text, WIDE - 40.0 - if near { 24.0 } else { 0.0 } - if params { 20.0 } else { 0.0 });
    if params { look::icon(ui, pos2(head.right() - if near { 40.0 } else { 18.0 }, head.center().y), icons::SLIDERS_HORIZONTAL, 13.0, l.muted) }
    ui.painter().hline(head.x_range().shrink(1.0), head.bottom(), Stroke::new(1.0, l.line));
    look::focus(ui, &e, l);
    if near {
        if m.hovered() { ui.painter().rect_filled(menu, 5.0, l.hover); }
        look::icon(ui, menu.center(), icons::ELLIPSIS, 15.0, if m.hovered() { l.text } else { l.muted });
    }
    let hint = if b.lost(k) { t!("{table}: такой таблицы в пакете нет. Она может прийти из менеджера временных таблиц", table = full) } else { full };
    e.on_hover_text(hint);
    let m = look::named(m, egui::Role::Button, t!("Таблица")).on_hover_text(t!("Псевдоним, параметры, соединение"));
    Popup::menu(&m).width(320.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| card_menu(ui, l, b, part, k, id));

    // ---- fields
    let body = Rect::from_min_max(pos2(r.left() + 1.0, head.bottom() + 1.0), r.max - vec2(1.0, 1.0));
    ui.scope_builder(UiBuilder::new().max_rect(body).id_salt(id.with("fields")), |ui| {
        ui.set_clip_rect(body.intersect(ui.clip_rect()));
        if fields.0.is_empty() { text(ui, pos2(body.left() + 13.0, body.center().y), if inner { t!("Полей пока нет") } else { t!("Поля неизвестны") }, sans(13.0), l.muted, WIDE - 24.0); return }
        ui.spacing_mut().scroll.floating = true;
        ScrollArea::vertical().id_salt(id.with("scroll")).auto_shrink(false).show_rows(ui, ROW, fields.0.len(), |ui, rows| for n in rows {
            let f = &fields.0[n].0;
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
            let taken = b.here().taken(b.part, k, f).is_some();
            let e = ui.interact(r, id.with(("field", f)), Sense::click_and_drag());
            if e.contains_pointer() { ui.painter().rect_filled(r.shrink2(vec2(3.0, 0.0)), 5.0, l.hover); }
            small_flag(ui, l, pos2(r.left() + 20.0, r.center().y), taken);
            text(ui, pos2(r.left() + 37.0, r.center().y), f, sans(13.0), l.text, r.width() - 44.0);
            look::focus(ui, &e, l);
            let name = f.clone();
            e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, taken, &name));
            if e.clicked() { b.on = Some(k); b.edit(|q, p| { q.toggle(p, k, f); Ok(()) }); }
            e.dnd_set_drag_payload(Held { from: k, field: f.clone() });
            if e.dnd_hover_payload::<Held>().is_some_and(|h| h.from != k) { ui.painter().rect_stroke(r.shrink2(vec2(3.0, 1.0)), 5.0, Stroke::new(1.5, l.acc), StrokeKind::Inside); ui.ctx().set_cursor_icon(CursorIcon::Crosshair) }
            if let Some(h) = e.dnd_release_payload::<Held>().filter(|h| h.from != k && h.from < part.sources.len()) {
                let on = format!("{}.{} = {}.{f}", part.sources[h.from].alias, h.field, s.alias);
                b.edit(|q, p| q.parts[p].link(h.from, k, &on).map(|_| ()));
            }
            if fields.1 { e.on_hover_text(t!("Потяните на поле другой таблицы, чтобы соединить их")); }
        });
    });
}
impl Builder {
    fn spot_of(&self, s: &Source) -> String { self.spot(s) }
    /// A temporary table that no query of the batch makes before this one.
    pub fn lost(&self, k: usize) -> bool { self.shown().is_some_and(|p| matches!(&p.sources[k].table, Table::Temp { name } if !name.starts_with('&') && self.now.maker(self.cur, name).is_none())) }
}
fn card_menu(ui: &mut Ui, l: &Look, b: &mut Builder, part: &registr::query_draft::Part, k: usize, id: Id) {
    let s = &part.sources[k];
    ui.spacing_mut().item_spacing.y = 4.0;
    if let Some(t) = typed(ui, l, id.with("alias"), t!("Псевдоним"), &s.alias, Leaned::Mono) { let was = b.spots.remove(&b.spot(s)); if b.edit(|q, p| q.rename_source(p, k, &t)) { if let (Some(at), Some(s)) = (was, b.shown().and_then(|p| p.sources.get(k)).cloned()) { let id = b.spot(&s); b.spots.insert(id, at); } } }
    if let Table::Named { name, params } = &s.table {
        for (n, slot) in Builder::slots(name).into_iter().enumerate() {
            let was = params.get(n).map_or("", |x| x);
            let Some(t) = typed(ui, l, id.with(("param", n)), slot, was, Leaned::Mono) else { continue };
            b.edit(|q, p| {
                let t = if t.trim().is_empty() { String::new() } else { registr::query_draft::whole(&t)? };
                let Table::Named { params, .. } = &mut q.parts[p].sources[k].table else { return Ok(()) };
                if params.len() <= n { params.resize(n + 1, String::new()) }
                params[n] = t;
                while params.last().is_some_and(|x| x.trim().is_empty()) { params.pop(); }
                Ok(())
            });
        }
    }
    let free: Vec<usize> = (0..part.sources.len()).filter(|o| *o != k && !part.links.iter().any(|x| (x.from, x.to) == (*o, k) || (x.to, x.from) == (*o, k))).collect();
    if !free.is_empty() {
        look::heading(ui, l, t!("Соединить с"));
        for o in free {
            if line(ui, l, Line { icon: Builder::icon_of(&part.sources[o].table), label: &part.sources[o].alias, ..Default::default() }).clicked() {
                // a condition to begin with: a person writes his own on the line
                let on = b.first_condition(o, k).unwrap_or_else(|| "ИСТИНА".into());
                b.edit(|q, p| q.parts[p].link(o, k, &on).map(|_| ()));
                ui.close();
            }
        }
    }
    ui.separator();
    if matches!(s.table, Table::Inner { .. }) && line(ui, l, Line { icon: icons::PENCIL, label: t!("Открыть вложенный запрос"), ..Default::default() }).clicked() { b.enter(k); ui.close(); return }
    if line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Убрать таблицу и её поля"), note: "Del", ..Default::default() }).clicked() { b.edit(|q, p| { q.remove_source(p, k); Ok(()) }); ui.close() }
}
/// The kind of a join in the middle of its line; pressed, it opens the condition.
fn pill(ui: &mut Ui, l: &Look, b: &mut Builder, part: &registr::query_draft::Part, n: usize, mid: Pos2) {
    let x = &part.links[n];
    let id = Id::unique(("query-link", b.cur, &b.way, b.part, n));
    let g = ui.painter().layout_no_wrap(word(x.kind).into(), sans(SMALL), l.text);
    let r = Rect::from_center_size(mid, g.size() + vec2(12.0, 7.0));
    let e = ui.interact(r.expand(2.0), id, Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&e));
    ui.painter().rect(r, 4.0, if e.hovered() || open { l.sel } else { l.bg }, Stroke::new(1.0, if e.has_focus() || open { l.acc } else { l.line }), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
    let e = look::named(e, egui::Role::Button, word(x.kind)).on_hover_text(x.on.clone());
    Popup::menu(&e).width(380.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let (a, z) = (&part.sources[x.from].alias, &part.sources[x.to].alias);
        look::heading(ui, l, &format!("{a} ↔ {z}"));
        for j in Join::ALL { if line(ui, l, Line { icon: if j == x.kind { icons::CHECK } else { " " }, label: long(j), on: j == x.kind, ..Default::default() }).clicked() { b.edit(|q, p| { q.parts[p].links[n].kind = j; Ok(()) }); } }
        if let Some(t) = typed(ui, l, id.with("on"), t!("Условие"), &x.on, Leaned::Many) { b.edit(|q, p| { q.parts[p].links[n].on = registr::query_draft::whole(&t)?; Ok(()) }); }
        ui.separator();
        if line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Разъединить"), ..Default::default() }).clicked() { b.edit(|q, p| { q.parts[p].links.remove(n); Ok(()) }); ui.close() }
    });
}
/// The menu button of a line of a list.
pub fn more(ui: &mut Ui, l: &Look, name: &str) -> egui::Response { icon_button(ui, l, icons::ELLIPSIS, name, false) }
/// A field of a card let go over the table of fields.
pub fn take(b: &mut Builder, h: &Held) { let (k, f) = (h.from, h.field.clone()); b.edit(|q, p| { if k < q.parts[p].sources.len() && q.taken(p, k, &f).is_none() { q.toggle(p, k, &f) } Ok(()) }); }
