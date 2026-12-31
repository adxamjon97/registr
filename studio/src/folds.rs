//! Folded blocks of a module: which lines are hidden and which row of the screen a line stands on. Folding does not touch the text, so what is copied has it all.
use crate::shape::{Block, Shape};
use crate::text::{Do, Pos, Text};
use std::collections::BTreeSet;
use std::rc::Rc;

/// A folded block that is not inside another one; `before`: how many lines are hidden above it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part { head: usize, end: usize, before: usize }

/// Lines and rows of the screen, without lines that are only shown as an offer.
#[derive(Debug, Default)]
pub struct Rows { parts: Vec<Part>, count: usize }
impl Rows {
    fn new(shape: &Shape, folded: &BTreeSet<usize>, lines: usize) -> Self {
        let mut parts: Vec<Part> = vec![];
        for Block { head, end } in folded.iter().filter_map(|h| shape.block(*h)) {
            let last = parts.last().copied();
            if last.is_some_and(|p| head <= p.end) {
                // two blocks may cross in a text with errors
                if let Some(p) = parts.last_mut() { p.end = p.end.max(end) }
                continue;
            }
            parts.push(Part { head, end, before: last.map_or(0, |p| p.before + p.end - p.head) });
        }
        let count = lines - parts.last().map_or(0, |p| p.before + p.end - p.head);

        Self { parts, count }
    }

    pub fn count(&self) -> usize { self.count }
    /// The part a line is hidden in or is the head of, or the last one above it.
    fn part(&self, line: usize) -> Option<&Part> { self.parts[..self.parts.partition_point(|p| p.head <= line)].last() }
    /// A hidden line stands on the row of its head.
    pub fn row(&self, line: usize) -> usize {
        match self.part(line) {
            Some(p) if line <= p.end => p.head - p.before,
            Some(p) => line - p.before - (p.end - p.head),
            None => line,
        }
    }
    pub fn line(&self, row: usize) -> usize {
        let upto = self.parts.partition_point(|p| p.head - p.before < row);
        self.parts[..upto].last().map_or(row, |p| row + p.before + p.end - p.head)
    }
    /// The last line hidden together with this one.
    pub fn hidden(&self, line: usize) -> Option<(usize, usize)> { self.part(line).filter(|p| p.head < line && line <= p.end).map(|p| (p.head, p.end)) }
    /// The last hidden line of a folded head.
    pub fn folded(&self, head: usize) -> Option<usize> { self.part(head).filter(|p| p.head == head).map(|p| p.end) }
    /// Lines of the screen from `first` on, up to `end`.
    pub fn seen(&self, first: usize, end: usize) -> impl Iterator<Item = usize> + '_ {
        let from = self.row(first);
        (from..self.count).map(|r| self.line(r)).take_while(move |l| *l < end)
    }
}

/// What a text knows of its blocks; it is read again after an edit when it is asked for.
#[derive(Default)]
pub struct Folding { heads: BTreeSet<usize>, shape: Rc<Shape>, rows: Rc<Rows>, /** The edit the shape is of. */ read: Option<u64>, /** Rows are of these heads. */ ready: bool }
impl Folding {
    /// The text between `a` and `b` gives place to one that ends at `end`: heads go with their words. `lines`: as they were.
    pub fn moved(&mut self, a: Pos, b: Pos, end: Pos, lines: &[String]) {
        if self.heads.is_empty() || a.0 == b.0 && a.0 == end.0 { return }
        let begins = |line: usize| { let l = &lines[line]; l.len() - l.trim_start().len() };

        self.heads = std::mem::take(&mut self.heads).into_iter().filter_map(|head| {
            if head < a.0 || head == a.0 && begins(head) < a.1 { return Some(head) }
            if head > b.0 || head == b.0 && begins(head) >= b.1 { return Some(head + end.0 - b.0) }
            None
        }).collect();
        self.ready = false;
    }
}

impl Text {
    fn read_shape(&mut self) {
        if self.folds.read != Some(self.edits) {
            let shape = Shape::of(self.lines());
            (self.folds.shape, self.folds.read, self.folds.ready) = (Rc::new(shape), Some(self.edits), false);
        }
        if !self.folds.ready {
            let rows = Rows::new(&self.folds.shape, &self.folds.heads, self.lines().len());
            (self.folds.rows, self.folds.ready) = (Rc::new(rows), true);
        }
    }
    pub fn shape(&mut self) -> Rc<Shape> { self.read_shape(); self.folds.shape.clone() }
    pub fn rows(&mut self) -> Rc<Rows> { self.read_shape(); self.folds.rows.clone() }

    fn set_fold(&mut self, head: usize, on: bool) {
        if on { self.folds.heads.insert(head); } else { self.folds.heads.remove(&head); }
        self.folds.ready = false;
        if on { self.leave_hidden() }
    }
    /// A caret that has just been hidden goes to the end of the head.
    fn leave_hidden(&mut self) {
        let Some((head, _)) = self.rows().hidden(self.caret.0) else { return };
        self.caret = (head, self.lines()[head].len());
        self.anchor = None;
    }

    /// A click on the sign beside a line.
    pub fn toggle_fold(&mut self, head: usize) { let on = self.rows().folded(head).is_none(); self.set_fold(head, on) }
    /// Folds the block at the caret; when it is folded, the one around it.
    pub fn fold(&mut self) {
        let (shape, rows) = (self.shape(), self.rows());
        let block = shape.around(self.caret.0).find(|b| rows.folded(b.head).is_none());
        if let Some(b) = block { self.set_fold(b.head, true) }
    }
    pub fn unfold(&mut self) { let line = self.caret.0; self.set_fold(line, false) }
    pub fn fold_all(&mut self) {
        self.folds.heads = self.shape().blocks().iter().map(|b| b.head).collect();
        self.folds.ready = false;
        self.leave_hidden();
    }
    pub fn unfold_all(&mut self) { self.folds.heads.clear(); self.folds.ready = false }
    /// Opens what hides these lines, and nothing else.
    pub fn show_lines(&mut self, from: usize, to: usize) {
        let shape = self.shape();
        let hides = |head: &usize| shape.block(*head).is_some_and(|b| b.head < to && from <= b.end);
        let old = self.folds.heads.len();
        self.folds.heads.retain(|h| !hides(h));
        if old != self.folds.heads.len() { self.folds.ready = false }
    }
    /// Whoever has put the caret on a hidden line wants to see it.
    pub fn show_caret(&mut self) { let line = self.caret.0; if self.rows().hidden(line).is_some() { self.show_lines(line, line) } }

    /// `act` for a text on the screen: the caret goes over what is folded.
    pub fn act_seen(&mut self, d: Do, select: bool) -> bool {
        let (rows, line) = (self.rows(), self.caret.0);
        let row = rows.row(line);
        let d = match d {
            Do::Up(n) => Do::Up(line - rows.line(row.saturating_sub(n))),
            Do::Down(n) => Do::Down(rows.line((row + n).min(rows.count() - 1)) - line),
            d => d,
        };

        let changed = self.act(d, select);
        if changed { return true }
        let Some((head, end)) = rows.hidden(self.caret.0) else { return false };
        let back = matches!(d, Do::Left | Do::WordLeft);
        if back || matches!(d, Do::Right | Do::WordRight) { self.caret = if back || end + 1 == self.lines().len() { (head, self.lines()[head].len()) } else { (end + 1, 0) } }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = "А;\nЕсли Б Тогда\n\tПока В Цикл\n\t\tГ;\n\tКонецЦикла;\nКонецЕсли;\nД;\nЕсли Е Тогда\n\tЖ;\nКонецЕсли;\nЗ;";
    fn text() -> Text { Text::new(CODE) }
    fn seen(t: &mut Text) -> Vec<usize> { let n = t.lines().len(); t.rows().seen(0, n).collect() }

    #[test]
    fn rows_and_lines_go_both_ways() {
        let mut t = text();
        t.toggle_fold(1);
        t.toggle_fold(7);
        assert_eq!(seen(&mut t), [0, 1, 6, 7, 10]);
        let rows = t.rows();
        assert_eq!(rows.count(), 5);
        assert_eq!((0..11).map(|l| rows.row(l)).collect::<Vec<_>>(), [0, 1, 1, 1, 1, 1, 2, 3, 3, 3, 4]);
        assert_eq!((rows.folded(1), rows.folded(2), rows.hidden(5), rows.hidden(1)), (Some(5), None, Some((1, 5)), None));
        assert_eq!(rows.seen(3, 7).collect::<Vec<_>>(), [1, 6]);
    }
    #[test]
    fn folding_goes_outwards() {
        let mut t = text();
        t.go(4, 2);
        t.fold();
        assert_eq!((seen(&mut t), t.caret.0), (vec![0, 1, 2, 5, 6, 7, 8, 9, 10], 2));
        t.fold();
        assert_eq!((seen(&mut t), t.caret.0), (vec![0, 1, 6, 7, 8, 9, 10], 1));
        // the inner one stays folded
        t.unfold();
        assert_eq!(seen(&mut t).len(), 9);
        t.unfold_all();
        assert_eq!(seen(&mut t).len(), 11);
        t.fold_all();
        assert_eq!(seen(&mut t), [0, 1, 6, 7, 10]);
    }
    #[test]
    fn keys_go_over_a_fold() {
        let mut t = text();
        t.toggle_fold(1);
        t.go(2, 1);
        for (d, line) in [(Do::Down(1), 6), (Do::Up(1), 1), (Do::End, 1), (Do::Right, 6), (Do::Left, 1), (Do::Down(3), 8), (Do::Up(20), 0)] { t.act_seen(d, false); assert_eq!(t.caret.0, line, "{d:?}") }
        t.act_seen(Do::DocEnd, false);
        t.act_seen(Do::Down(1), false);
        assert_eq!(t.caret.0, 10);
    }
    #[test]
    fn what_is_folded_is_copied() {
        let mut t = text();
        t.toggle_fold(1);
        t.go(2, 1);
        t.act_seen(Do::Down(1), true);
        assert_eq!(t.copy(false).lines().count(), 5);
        t.copy(true);
        assert_eq!((t.lines()[1].clone(), seen(&mut t).len()), ("Д;".into(), 6));
        t.act_seen(Do::Undo, false);
        assert!(t.is(CODE));
    }
    #[test]
    fn a_caret_inside_opens_only_its_blocks() {
        let mut t = text();
        t.fold_all();
        t.go(3, 1);
        t.show_caret();
        // the loop is seen, but it is still folded itself
        assert_eq!(seen(&mut t), [0, 1, 2, 5, 6, 7, 10]);
        t.go(4, 1);
        t.show_caret();
        assert_eq!(seen(&mut t), [0, 1, 2, 3, 4, 5, 6, 7, 10]);
    }
    #[test]
    fn folds_go_with_their_lines() {
        let mut t = text();
        t.toggle_fold(7);
        t.go(1, 1);
        t.insert("// раз\n// два\n");
        assert_eq!(t.rows().folded(9), Some(11));
        t.act(Do::Undo, false);
        assert_eq!(t.rows().folded(7), Some(9));
        // a new line right before the head, and typing in the head
        t.go(8, 1);
        t.insert("\n");
        t.insert("НЕ");
        t.act(Do::BackWord, false);
        assert_eq!(t.rows().folded(8), Some(10));
        t.act(Do::Undo, false);
        while t.act(Do::Undo, false) {}
        assert_eq!((t.is(CODE), t.rows().folded(7)), (true, Some(9)));
        // the head is gone, then its lines come back open
        t.put_lines(6, 8, "Ы;");
        assert_eq!(t.rows().count(), 10);
        t.act(Do::Undo, false);
        assert_eq!(t.rows().count(), 11);
    }
    #[test]
    fn a_head_that_is_none_any_more_hides_nothing() {
        let mut t = text();
        t.toggle_fold(1);
        t.go(2, 1);
        t.insert("//");
        assert_eq!(t.rows().folded(1), None);
        assert_eq!(seen(&mut t).len(), 11);
    }
}
