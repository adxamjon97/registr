//! Rows of a list without a last page, and the menu of a period.
//!
//! The scroll area of the toolkit keeps its place in 32 bits: from half a million rows on they would tremble. Here the place
//! is kept in 64, and only the rows that are seen are drawn.
use crate::icons;
use crate::look::{self, Look, plain_button};
use eframe::egui::{self, Id, Key, Margin, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use registr::report::{Span, Unit};
use registr::value::{self, date_text};

const BAR: f32 = 12.0;
/// Draws rows `high` points each in the space `size`. `reveal`: this row must be seen.
pub fn rows(ui: &mut Ui, l: &Look, id: Id, size: egui::Vec2, high: f32, n: usize, reveal: Option<usize>, mut row: impl FnMut(&mut Ui, usize)) {
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let (page, all) = (area.height() as f64, n as f64 * high as f64);
    let last = (all - page).max(0.0);
    // the bar is seen where wide rows are moved aside, too
    let right = area.right().min(ui.clip_rect().right());
    let mut top: f64 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    if let Some(k) = reveal { let y = k as f64 * high as f64; if y < top { top = y } else if y + high as f64 > top + page { top = y + high as f64 - page } }
    if ui.rect_contains_pointer(area) { top -= ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y)) as f64 }
    if last > 0.0 {
        let side = Rect::from_min_max(pos2(right - BAR, area.top()), pos2(right, area.bottom()));
        let long = ((page / all) as f32 * side.height()).max(32.0);
        let way = (side.height() - long) as f64;
        let r = ui.interact(side, id.with("bar"), Sense::click_and_drag());
        let held = id.with("held");
        let y = side.top() as f64 + top.clamp(0.0, last) / last * way;
        if let Some(p) = r.interact_pointer_pos() {
            // the handle is taken where it is; a press beside it brings it there
            let from = if r.drag_started() || r.clicked() || ui.input(|i| i.pointer.primary_pressed()) { let d = p.y as f64 - y; let d = if (0.0..=long as f64).contains(&d) { d } else { long as f64 / 2.0 }; ui.data_mut(|m| m.insert_temp(held, d)); d } else { ui.data(|m| m.get_temp(held)).unwrap_or(long as f64 / 2.0) };
            top = (p.y as f64 - from - side.top() as f64) / way.max(1.0) * last;
        }
        top = top.clamp(0.0, last);
        let y = side.top() + (top / last * way) as f32;
        let wide = if r.hovered() || r.dragged() { 8.0 } else { 4.0 };
        ui.painter().rect_filled(Rect::from_min_size(pos2(side.right() - 2.0 - wide, y), vec2(wide, long)), 4.0, if r.hovered() || r.dragged() { l.ctl } else { l.ctl.gamma_multiply(0.5) });
    } else { top = 0.0 }
    top = top.clamp(0.0, last).round();
    ui.data_mut(|d| d.insert_temp(id, top));
    let seen = Rect::from_min_max(area.min, pos2(area.right() - if last > 0.0 { BAR } else { 0.0 }, area.bottom()));
    let first = (top / high as f64) as usize;
    let mut inner = ui.new_child(UiBuilder::new().max_rect(seen).id_salt(id));
    inner.set_clip_rect(seen.intersect(ui.clip_rect()));
    for k in first..n.min(first + (area.height() / high) as usize + 2) {
        let y = area.top() + (k as f64 * high as f64 - top) as f32;
        let r = Rect::from_min_size(pos2(seen.left(), y), vec2(seen.width(), high));
        inner.scope_builder(UiBuilder::new().max_rect(r).id_salt((id, k)), |ui| row(ui, k));
    }
}

pub fn date(t: &str) -> Option<i64> {
    let p: Vec<&str> = t.trim().split('.').collect();
    let [d, m, y] = p[..] else { return None };
    if y.len() != 4 { return None }
    value::parse_date(&format!("{y}{m:0>2}{d:0>2}"))
}
/// Units, the current one, other dates. `Some(None)`: no period, where `any` allows it.
pub fn periods(ui: &mut Ui, l: &Look, s: Option<Span>, dates: &mut [String; 2], any: bool) -> Option<Option<Span>> {
    let (now, mut new) = (value::now(), None);
    ui.set_min_width(248.0);
    let of = |u: Unit| s.map_or_else(|| Span::of(u, now), |s| s.turn(u, now));
    if any && ui.selectable_label(s.is_none(), t!("Всё время")).clicked() { new = Some(None) }
    for u in &Unit::ALL[..5] { if ui.selectable_label(s.is_some_and(|s| s.unit == *u), u.name()).clicked() { new = Some(Some(of(*u))) } }
    if let Some(s) = s { let today = Span::of(if s.unit == Unit::Free { Unit::Day } else { s.unit }, now); if today != s && ui.selectable_label(false, t!("Текущий: {period}", period = today.text())).clicked() { new = Some(Some(today)) } }
    ui.separator();
    look::caption(ui, l, t!("Другие даты"));
    ui.add_space(4.0);
    let mut enter = false;
    ui.horizontal(|ui| for (k, t) in dates.iter_mut().enumerate() {
        if k > 0 { ui.label("–"); }
        let bad = !t.is_empty() && date(t).is_none();
        let r = ui.add(egui::TextEdit::singleline(t).id(Id::unique(("period", k))).desired_width(92.0).margin(Margin::symmetric(8, 7)).hint_text(RichText::new(t!("дд.мм.гггг")).color(l.muted)));
        if bad { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(1.0, l.err), egui::StrokeKind::Inside); }
        enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    });
    ui.add_space(8.0);
    if plain_button(ui, l, icons::CHECK, t!("Применить"), "Enter").clicked() || enter { if let (Some(x), Some(y)) = (date(&dates[0]), date(&dates[1])) { new = Some(Some(Span::dates(x.min(y), x.max(y) + value::DAY - 1))) } }
    ui.add_space(4.0);
    new
}
pub fn dates_of(s: Option<Span>) -> [String; 2] { s.map_or_else(Default::default, |s| [date_text(s.from, "dd.MM.yyyy"), date_text(s.to, "dd.MM.yyyy")]) }
