//! What a screen of a phone changes: cards in place of rows, the main button under the thumb. The mock-up is `docs/telefon.html`.
use crate::icons;
use crate::look::{Look, TEXT, bold, icon, icon_button, named, sans, text};
use eframe::egui::{self, Color32, Context, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use registr::value::Value;

/// A window that is narrower than this, in points of the screen, is a phone.
const NARROW: f32 = 600.0;
/// Things are a little greater under a finger, but the letters still have their place.
pub const SCALE: f32 = 1.15;
/// The least that a finger hits without looking.
pub const FINGER: f32 = 44.0;
const EDGE: f32 = 8.0;
const FIELD: f32 = 32.0;
const CAPTION: f32 = 18.0;
const GAP: f32 = 6.0;

/// The measure does not depend on how great things are drawn: else a window would go to and fro.
#[must_use]
pub fn is_phone(ctx: &Context) -> bool { ctx.content_rect().width() * ctx.zoom_factor() < NARROW }

/// The button of the whole width at the bottom.
pub fn wide_button(ui: &mut Ui, look: &Look, sign: &str, label: &str) -> Response {
    let (rect, answer) = ui.allocate_exact_size(vec2(ui.available_width(), FINGER), Sense::click());
    ui.painter().rect_filled(rect, 8.0, if answer.hovered() { look.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { look.main });
    let words = ui.painter().layout_no_wrap(label.into(), bold(TEXT), Color32::WHITE);
    let left = rect.center().x - (words.size().x + 26.0) / 2.0;
    icon(ui, pos2(left + 9.0, rect.center().y), sign, 18.0, Color32::WHITE);
    ui.painter().galley(pos2(left + 26.0, rect.center().y - words.size().y / 2.0), words, Color32::WHITE);
    named(answer, egui::Role::Button, label)
}
/// The place for the main button of a form, under everything that is scrolled.
pub fn foot<Out>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> Out) -> Out {
    egui::Panel::bottom(egui::Id::unique(("phone-foot", name))).show_separator_line(false).frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 0, right: 0, top: 8, bottom: 4 })).show(ui, add).inner
}

/// A row of a table as a card: the first thing takes the whole line, others stand under it in pairs with their names.
#[derive(Clone, Copy)]
pub struct Card { rect: Rect, others: usize }
impl Card {
    /// So high is a card with these columns.
    #[must_use]
    pub fn high(columns: usize) -> f32 { 
        let others = columns.saturating_sub(1);
        EDGE * 2.0 + FIELD + (others / 2) as f32 * (CAPTION + FIELD + GAP) + (others % 2) as f32 * (FIELD + GAP) + GAP
    }
    #[must_use]
    pub fn new(row: Rect, columns: usize) -> Card { Card { rect: Rect::from_min_max(row.min, pos2(row.right(), row.bottom() - GAP)), others: columns.saturating_sub(1) } }
    pub fn draw(&self, ui: &Ui, look: &Look, is_on: bool) { ui.painter().rect(self.rect, 8.0, if is_on { look.sel } else { look.bg }, Stroke::new(1.0, look.line), egui::StrokeKind::Inside); }
    /// The last of an odd number has a line of its own, its caption stands beside it.
    fn is_alone(&self, at: usize) -> bool { at == self.others && at % 2 == 1 }
    /// The place of a field.
    #[must_use]
    pub fn field(&self, at: usize) -> Rect {
        let inner = self.rect.shrink(EDGE);
        if at == 0 { return Rect::from_min_size(inner.min, vec2(inner.width() - FIELD - GAP, FIELD)) }
        let (line, side) = ((at - 1) / 2, (at - 1) % 2);
        let half = (inner.width() - EDGE) / 2.0;
        let top = inner.top() + FIELD + GAP + line as f32 * (CAPTION + FIELD + GAP);
        if self.is_alone(at) { return Rect::from_min_size(pos2(inner.left() + half * 0.7, top), vec2(inner.width() - half * 0.7, FIELD)) }
        Rect::from_min_size(pos2(inner.left() + side as f32 * (half + EDGE), top + CAPTION), vec2(half, FIELD))
    }
    pub fn caption(&self, ui: &Ui, look: &Look, at: usize, words: &str) {
        let field = self.field(at);
        let (place, room) = if self.is_alone(at) { (pos2(self.rect.left() + EDGE + 2.0, field.center().y), field.left() - self.rect.left() - EDGE * 2.0) } else { (pos2(field.left() + 2.0, field.top() - CAPTION / 2.0), field.width()) };
        text(ui, place, words, sans(crate::look::SMALL), look.muted, room);
    }
    /// The cross in the corner.
    #[must_use]
    pub fn corner(&self) -> Rect { Rect::from_min_size(pos2(self.rect.right() - EDGE - FIELD, self.rect.top() + EDGE), vec2(FIELD, FIELD)) }
}
/// Which columns go to a card and in what order: the first that is not a number leads, the number of the line is not needed.
/// `columns`: the name of each in small letters, and whether it is a number.
#[must_use]
pub fn order(columns: &[(&str, bool)]) -> Vec<usize> {
    let known: Vec<usize> = (0..columns.len()).filter(|at| columns[*at].0 != "номерстроки").collect();
    let Some(first) = known.iter().copied().find(|at| !columns[*at].1).or(known.first().copied()) else { return known };
    std::iter::once(first).chain(known.into_iter().filter(|at| *at != first)).collect()
}
/// An amount is changed by one without a keyboard.
#[must_use]
pub fn is_amount(name: &str) -> bool { name.starts_with("количеств") || name.starts_with("quantity") }
/// `−` and `+` on the sides of a field: how much was asked for, and what is left for the field.
pub fn steps(ui: &mut Ui, look: &Look, place: Rect, key: impl std::hash::Hash + std::fmt::Debug) -> (Option<i32>, Rect) {
    let mut asked = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(place).id_salt(key), |ui| {
        for (sign, by, left, words) in [(icons::MINUS, -1, place.left(), t!("Меньше на один")), (icons::PLUS, 1, place.right() - FIELD, t!("Больше на один"))] {
            let own = Rect::from_min_size(pos2(left, place.top()), vec2(FIELD, FIELD));
            ui.scope_builder(egui::UiBuilder::new().max_rect(own).id_salt(by), |ui| if icon_button(ui, look, sign, words, false).clicked() { asked = Some(by) });
        }
    });
    (asked, place.shrink2(vec2(FIELD + 2.0, 0.0)))
}
/// An amount after a press; it does not go below nothing.
#[must_use]
pub fn stepped(now: &Value, by: i32) -> Option<Value> {
    let (Value::Num(number), Value::Num(by)) = (now, Value::int(by.into())) else { return None };
    let next = *number + by;
    Some(if next.is_sign_negative() { Value::int(0) } else { Value::Num(next) })
}

/// What of a row of a list is seen on a phone: its name, the number on the right, everything else in the second line.
#[must_use]
pub fn row(cells: &[(&str, bool, bool, &str)]) -> (usize, Option<usize>, String) {
    // name in small letters, is a number, is a reference, text
    let filled = |at: &usize| !cells[*at].3.trim().is_empty();
    let find = |test: &dyn Fn(&(&str, bool, bool, &str)) -> bool| (0..cells.len()).filter(filled).find(|at| test(&cells[*at]));
    let name = find(&|cell| cell.0 == "наименование").or_else(|| find(&|cell| cell.2)).or_else(|| find(&|cell| !cell.1)).unwrap_or(0);
    let amount = find(&|cell| cell.1 && cell.0.contains("сумма")).or_else(|| (0..cells.len()).rev().filter(filled).find(|at| cells[*at].1 && *at != name));
    let rest: Vec<&str> = (0..cells.len()).filter(filled).filter(|at| *at != name && Some(*at) != amount && cells[*at].0 != "ссылка").map(|at| cells[at].3.trim()).collect();
    (name, amount, rest.join(" · "))
}

/// So high is a row in two lines.
pub const ROW: f32 = 60.0;
/// `sign`: what stands before the row, with its colour.
pub fn draw_row(ui: &Ui, look: &Look, rect: Rect, cells: &[(&str, bool, bool, &str)], is_on: bool, sign: Option<(&str, Color32)>) {
    if is_on { ui.painter().rect_filled(rect, 0.0, look.sel); }
    crate::look::rule(ui, rect, look);
    let (name, amount, rest) = row(cells);
    let left = rect.left() + if sign.is_some() { 36.0 } else { 8.0 };
    if let Some((sign, colour)) = sign { icon(ui, pos2(rect.left() + 18.0, rect.center().y), sign, 18.0, colour) }
    let mut room = rect.right() - 8.0 - left;
    let (upper, lower) = (rect.top() + 20.0, rect.top() + 41.0);
    if let Some(amount) = amount {
        let words = ui.painter().layout_no_wrap(cells[amount].3.trim().into(), bold(TEXT), look.text);
        let wide = words.size().x.min(room * 0.6);
        ui.painter().galley(pos2(rect.right() - 8.0 - wide, upper - words.size().y / 2.0), words, look.text);
        room -= wide + 12.0;
    }
    text(ui, pos2(left, if rest.is_empty() { rect.center().y } else { upper }), cells.get(name).map_or("", |cell| cell.3), sans(TEXT), look.text, room);
    text(ui, pos2(left, lower), &rest, sans(crate::look::SMALL), look.muted, rect.right() - 8.0 - left);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_gives_each_field_its_place() {
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(340.0, Card::high(4)));
        let card = Card::new(row, 4);
        let fields: Vec<Rect> = (0..4).map(|at| card.field(at)).collect();
        for (at, field) in fields.iter().enumerate() {
            assert!(row.contains_rect(*field), "field {at} is inside: {field:?}");
            assert!(fields.iter().skip(at + 1).all(|other| !field.intersects(*other)), "field {at} touches nobody");
        }
        assert!(fields[3].left() > row.left() + 60.0 && fields[3].right() > fields[2].right() - 1.0, "the caption of the last stands beside it");
        assert!(!card.corner().intersects(fields[0]), "the cross has its corner");
    }
    #[test]
    fn a_thing_leads_a_card() {
        assert_eq!(order(&[("номерстроки", true), ("количество", true), ("товар", false), ("цена", true)]), [2, 1, 3], "the thing, then numbers");
        assert_eq!(order(&[("сумма", true)]), [0], "only a number");
    }
    #[test]
    fn a_row_says_the_most_needed_first() {
        let cells = [("номер", false, false, "000012"), ("дата", false, false, "31.12.2026"), ("контрагент", false, true, "Анвар"), ("сумма", true, false, "853 000"), ("комментарий", false, false, "")];
        assert_eq!(row(&cells), (2, Some(3), "000012 · 31.12.2026".into()), "a document");
        let cells = [("код", false, false, "7"), ("наименование", false, false, "Сахар"), ("цена", true, false, "14 500")];
        assert_eq!(row(&cells), (1, Some(2), "7".into()), "a thing");
    }
    #[test]
    fn an_amount_stays_above_nothing() {
        let text = |now, by| stepped(&Value::int(now), by).map(|next| next.text());
        assert_eq!(text(2, 1).as_deref(), Some("3"), "one more");
        assert_eq!(text(0, -1).as_deref(), Some("0"), "nothing is less than nothing");
    }
}
