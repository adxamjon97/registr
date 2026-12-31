//! The map of a batch: which query reads the table of which. A block that reads what is not there is red.
use super::{Builder, canvas::dots};
use crate::look::{self, Look, SMALL, bold, sans, text};
use eframe::egui::{self, Id, Panel, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, epaint::CubicBezierShape, pos2, vec2};
use registr::query_draft::{Batch, Query, Table};

const SIZE: Vec2 = vec2(230.0, 64.0);
const GAP: f32 = 50.0;
const STEP: f32 = 120.0;

/// A block: the row it stands in, whose tables it reads, names of tables that are not there.
#[derive(Debug, Default, PartialEq)]
pub struct Block { pub level: usize, pub reads: Vec<usize>, pub lacks: Vec<String> }

/// Blocks go down: each one stands under those it reads, a table is destroyed after all who read it.
pub fn blocks(b: &Batch) -> Vec<Block> {
    let mut v: Vec<Block> = vec![];
    for (k, x) in b.items.iter().enumerate() {
        let mut one = Block::default();
        for n in x.query.drop.iter().cloned().chain(x.query.temps()) { match b.maker(k, &n) { Some(m) => if !one.reads.contains(&m) { one.reads.push(m) }, None => one.lacks.push(n) } }
        one.level = one.reads.iter().map(|m| v[*m].level + 1).max().unwrap_or(0);
        if x.query.drop.is_some() { for (n, y) in v.iter().enumerate() { if b.items[n].query.drop.is_none() && y.reads.iter().any(|m| one.reads.contains(m)) { one.level = one.level.max(y.level + 1) } } }
        v.push(one);
    }
    v
}
/// Left upper corners: a block stands in the middle under what it reads, as far as its neighbours let it.
fn places(v: &[Block]) -> Vec<Vec2> {
    let mut at = vec![Vec2::ZERO; v.len()];
    for level in 0..=v.iter().map(|b| b.level).max().unwrap_or(0) {
        let mut next = 0.0f32;
        for k in (0..v.len()).filter(|k| v[*k].level == level) {
            let r = &v[k].reads;
            let want = if r.is_empty() { next } else { r.iter().map(|m| at[*m].x).sum::<f32>() / r.len() as f32 };
            at[k] = vec2(want.max(next), level as f32 * STEP);
            next = at[k].x + SIZE.x + GAP;
        }
    }
    at
}
/// The second line of a block: its tables and how many fields it gives.
fn under(b: &Batch, k: usize, x: &Block) -> String {
    let q: &Query = &b.items[k].query;
    if let Some(n) = &q.drop { return format!("УНИЧТОЖИТЬ {n}") }
    let own = |t: &Table| match t { Table::Named { name, .. } => name.split_once('.').map_or(name.as_str(), |x| x.1).to_string(), Table::Temp { name } => name.clone(), Table::Inner { .. } => t!("вложенный запрос").into() };
    let tables: Vec<String> = q.parts.iter().flat_map(|p| p.sources.iter().map(|s| own(&s.table))).collect();
    let and = |v: Vec<String>| match v.split_last() { Some((z, a)) if !a.is_empty() => t!("{a} и {z}", a = a.join(", "), z), _ => v.concat() };
    let made = !x.reads.is_empty() && x.reads.len() > 1 && q.parts.iter().flat_map(|p| &p.sources).all(|s| matches!(s.table, Table::Temp { .. }));
    let whom = if made { t!("из {list}", list = and(x.reads.iter().map(|m| (m + 1).to_string()).collect())) } else { and(tables) };
    let n = t!("{n} {n|поле|поля|полей}", n = q.names.len());
    if whom.is_empty() { n } else { format!("{whom}, {n}") }
}

pub fn show(ui: &mut Ui, l: &Look, b: &mut Builder) {
    Panel::bottom("query-legend").exact_size(36.0).frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| ui.horizontal_centered(|ui| ui.add(egui::Label::new(egui::RichText::new(t!("Линия: какой запрос читает чью таблицу. Нажмите на блок, чтобы открыть запрос. Если читается удалённая или несуществующая таблица, блок красный.")).color(l.muted).size(13.0)).truncate())));
    let win = ui.available_rect_before_wrap();
    dots(ui, l, win);
    let v = blocks(&b.now);
    let at = places(&v);
    let size = at.iter().fold(Vec2::ZERO, |s, p| s.max(*p + SIZE));
    let mut go = None;
    ScrollArea::both().id_salt("query-map").auto_shrink(false).show(ui, |ui| {
        ui.set_min_size(size + vec2(80.0, 80.0));
        let zero = ui.min_rect().min + vec2(((win.width() - size.x) / 2.0).max(40.0), 50.0f32.min((win.height() - size.y) / 2.0).max(24.0));
        let rect = |k: usize| Rect::from_min_size(zero + at[k], SIZE);
        let p = ui.painter().clone();
        for (k, x) in v.iter().enumerate() {
            for m in &x.reads {
                let (a, z) = (rect(*m).center_bottom(), rect(k).center_top());
                let bend = ((z.y - a.y) * 0.6).max(30.0);
                let way = CubicBezierShape::from_points_stroke([a, a + vec2(0.0, bend), z - vec2(0.0, bend), z], false, egui::Color32::TRANSPARENT, Stroke::new(1.5, l.ctl));
                if b.now.items[k].query.drop.is_some() { p.extend(Shape::dashed_line(&way.flatten(Some(0.5)), Stroke::new(1.5, l.ctl), 5.0, 5.0)) } else { p.add(Shape::CubicBezier(way)); }
            }
        }
        for (k, x) in v.iter().enumerate() {
            let r = rect(k);
            let e = ui.interact(r, Id::unique(("query-block", k)), Sense::click());
            let on = k == b.cur;
            let edge = if !x.lacks.is_empty() { Stroke::new(1.5, l.err) } else if on { Stroke::new(2.5, l.acc) } else { Stroke::new(1.25, if e.hovered() { l.acc } else { l.ctl }) };
            p.rect(r, 8.0, if e.hovered() { l.hover } else { l.bg }, edge, StrokeKind::Middle);
            let name = format!("{}  {}", k + 1, b.title(k));
            text(ui, pos2(r.left() + 16.0, r.top() + 22.0), &name, bold(14.0), l.text, SIZE.x - 32.0);
            let said = under(&b.now, k, x);
            text(ui, pos2(r.left() + 16.0, r.top() + 43.0), &said, sans(SMALL), l.muted, SIZE.x - 20.0);
            look::focus(ui, &e, l);
            let hint = if x.lacks.is_empty() { said } else { t!("{table}: такой таблицы в пакете нет. Она может прийти из менеджера временных таблиц", table = x.lacks.join(", ")) };
            if look::named(e, egui::Role::Button, &name).on_hover_text(hint).clicked() { go = Some(k) }
        }
    });
    if let Some(k) = go { b.go(k) }
}
