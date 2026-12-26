//! `СледующийПоЗначениюПоля` of a query selection: loops by the values of fields inside of each other, and `Следующий` inside of the innermost group.
use crate::value::Value;
use std::cell::{Cell, RefCell};

/// Where a selection stands: how many `Следующий` gave, the fields of the loops around, and whether an inner loop has still to see the record.
#[derive(Default)]
pub struct Steps { at: Cell<usize>, by: RefCell<Vec<usize>>, fresh: Cell<bool> }
impl Steps {
    pub fn get(&self) -> usize { self.at.get() }
    pub fn set(&self, n: usize) { self.at.set(n); if n == 0 { self.by.borrow_mut().clear(); self.fresh.set(false) } }
    /// One step over the rows `list` of `rows`: to the next record, or to the next value of the column `field`. A group that has ended leaves the selection on its last record.
    pub fn go(&self, rows: &[Vec<Value>], list: &[usize], field: Option<usize>) -> bool {
        let mut by = self.by.borrow_mut();
        let depth = field.and_then(|f| by.iter().position(|b| *b == f)).unwrap_or(by.len());
        let known = depth < by.len();
        by.truncate(depth);
        let same = |a: usize, b: usize, by: &[usize]| by.iter().all(|c| rows[a][*c].eq(&rows[b][*c]));
        if !known && self.fresh.replace(false) { if let Some(f) = field { by.push(f); self.fresh.set(true) } return true }
        let now = self.at.get().checked_sub(1).and_then(|k| list.get(k)).copied();
        let mut k = self.at.get();
        if let (Some(f), Some(now)) = (field, now) { while list.get(k).is_some_and(|r| same(*r, now, &by) && same(*r, now, &[f])) { k += 1 } }
        self.fresh.set(false);
        let more = list.get(k).is_some_and(|r| now.map_or(true, |now| same(*r, now, &by)));
        if more { self.at.set(k + 1); if let Some(f) = field { by.push(f); self.fresh.set(true) } }
        else { self.at.set(if by.is_empty() { list.len() + 1 } else { k }) }
        more
    }
}
