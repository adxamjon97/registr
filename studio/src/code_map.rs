//! The map of the code at the right: a bar for a line, the part on the screen in a frame. A press or a drag goes there.
use crate::look::{self, Look};
use eframe::egui::{self, Rect, Sense, Ui, pos2, vec2};
use registr::t;

pub const WIDE: f32 = 86.0;
/// A line of the map; a long module goes past its edge as the text does.
const LINE: f32 = 3.0;
const EDGE: f32 = 6.0;
/// How wide a letter is.
const LETTER: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark { Plain, Method, Region, Remark }
impl Mark {
    fn of(line: &str) -> Self {
        let line = line.trim_start();
        if line.starts_with("//") { return Self::Remark }
        if line.starts_with('#') { return Self::Region }
        if registr::regions::is_heading(line) { Self::Method } else { Self::Plain }
    }
}

/// Rows of the text: how many, the first and the last on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen { pub count: usize, pub first: f32, pub last: f32 }
impl Seen {
    /// How far the map itself has gone, in points, when it is longer than its place.
    fn passed(self, high: f32) -> f32 {
        let whole = self.count as f32 * LINE;
        let most = (self.count as f32 - (self.last - self.first)).max(1.0);
        (whole - high).max(0.0) * (self.first / most).clamp(0.0, 1.0)
    }
    /// The row that would stand first, when a person presses at this height.
    fn row_at(self, height: f32, high: f32) -> f32 { ((height + self.passed(high)) / LINE - (self.last - self.first) / 2.0).clamp(0.0, self.count.saturating_sub(1) as f32) }
}

/// Draws the map in `place`; the answer is the row to show first. `line_of`: the line of a row.
pub fn show(ui: &mut Ui, look: &Look, place: Rect, lines: &[String], line_of: impl Fn(usize) -> usize, seen: Seen) -> Option<f32> {
    let response = look::named(ui.interact(place, ui.scope_id().with("code-map"), Sense::click_and_drag()), egui::Role::ScrollBar, t!("Карта кода"));
    let painter = ui.painter().with_clip_rect(place);
    painter.vline(place.left(), place.y_range(), egui::Stroke::new(1.0, look.line));
    let (high, passed) = (place.height() - EDGE, seen.passed(place.height() - EDGE));
    let y_of = |row: f32| place.top() + EDGE + row * LINE - passed;

    let frame = Rect::from_min_max(pos2(place.left() + 1.0, y_of(seen.first)), pos2(place.right(), y_of(seen.last).max(y_of(seen.first) + 12.0)));
    painter.rect_filled(frame, 2.0, look.text.gamma_multiply(if response.hovered() || response.dragged() { 0.14 } else { 0.08 }));
    let first = (passed / LINE) as usize;
    for row in first..seen.count.min(first + (high / LINE) as usize + 2) {
        let Some(line) = lines.get(line_of(row)).filter(|line| !line.trim().is_empty()) else { continue };
        let from = crate::text::column(line, line.len() - line.trim_start().len()) as f32 * LETTER;
        let wide = (line.trim().chars().count() as f32 * LETTER).max(3.0);
        let ink = match Mark::of(line) { Mark::Plain => look.muted.gamma_multiply(0.55), Mark::Remark => look.muted.gamma_multiply(0.35), Mark::Method => look.acc, Mark::Region => look.warn };
        let left = place.left() + 8.0 + from.min(WIDE - 24.0);
        painter.rect_filled(Rect::from_min_size(pos2(left, y_of(row as f32)), vec2(wide.min(place.right() - 6.0 - left), 1.6)), 0.0, ink);
    }

    let pointer = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked())?;
    Some(seen.row_at(pointer.y - place.top() - EDGE, high))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_press_puts_its_line_in_the_middle() {
        let seen = Seen { count: 100, first: 0.0, last: 20.0 };
        assert_eq!(seen.row_at(150.0, 600.0), 40.0, "row 50 stands in the middle of 20 rows");
        assert_eq!(seen.row_at(0.0, 600.0), 0.0, "the beginning has no rows above");
    }
    #[test]
    fn a_long_map_goes_with_the_text() {
        let seen = |first: f32| Seen { count: 1000, first, last: first + 40.0 };
        assert_eq!(seen(0.0).passed(600.0), 0.0, "the beginning is at the top");
        assert_eq!(seen(960.0).passed(600.0), 2400.0, "the end is at the bottom");
    }
    #[test]
    fn lines_have_marks() {
        assert_eq!(["Функция Цена()", "  #Область А", "// что", "А = 1;"].map(Mark::of), [Mark::Method, Mark::Region, Mark::Remark, Mark::Plain], "colours of the map");
    }
}
