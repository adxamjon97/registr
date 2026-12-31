//! The cells of a row of a spreadsheet, by their columns. A report has millions of rows with a few cells in each, and a node of a
//! tree keeps room for eleven: here a row takes as much as it has.
use crate::sheet::Cell;
use std::ops::{Bound, RangeBounds};

/// Cells in the order of their columns, one for a column.
#[derive(Clone, Default)]
pub struct Cells(Vec<(usize, Cell)>);

type Pair<'a> = (&'a usize, &'a Cell);
fn pair(cell: &(usize, Cell)) -> Pair<'_> { (&cell.0, &cell.1) }

impl Cells {
    fn place(&self, column: usize) -> Result<usize, usize> {
        // most rows are filled from left to right
        if self.0.last().is_none_or(|last| last.0 < column) { return Err(self.0.len()) }
        self.0.binary_search_by_key(&column, |cell| cell.0)
    }
    #[must_use]
    pub fn get(&self, column: &usize) -> Option<&Cell> { self.place(*column).ok().map(|place| &self.0[place].1) }
    pub fn get_mut(&mut self, column: &usize) -> Option<&mut Cell> { self.place(*column).ok().map(|place| &mut self.0[place].1) }
    #[must_use]
    pub fn contains_key(&self, column: &usize) -> bool { self.place(*column).is_ok() }
    pub fn insert(&mut self, column: usize, cell: Cell) -> Option<Cell> {
        match self.place(column) {
            Ok(place) => Some(std::mem::replace(&mut self.0[place].1, cell)),
            Err(place) => { self.0.insert(place, (column, cell)); None }
        }
    }
    /// The cell of a column: an empty one is put there when there is none.
    pub fn at(&mut self, column: usize) -> &mut Cell {
        let place = self.place(column).unwrap_or_else(|place| { self.0.insert(place, (column, Cell::default())); place });
        &mut self.0[place].1
    }
    pub fn remove(&mut self, column: &usize) -> Option<Cell> { self.place(*column).ok().map(|place| self.0.remove(place).1) }
    pub fn retain(&mut self, mut keep: impl FnMut(&usize, &mut Cell) -> bool) { self.0.retain_mut(|cell| keep(&cell.0, &mut cell.1)) }
    pub fn clear(&mut self) { self.0.clear() }
    #[must_use]
    pub fn len(&self) -> usize { self.0.len() }
    #[must_use]
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = Pair<'_>> + ExactSizeIterator { self.0.iter().map(pair) }
    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = (&usize, &mut Cell)> { self.0.iter_mut().map(|cell| (&cell.0, &mut cell.1)) }
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &usize> { self.0.iter().map(|cell| &cell.0) }
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &Cell> { self.0.iter().map(|cell| &cell.1) }
    pub fn values_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Cell> { self.0.iter_mut().map(|cell| &mut cell.1) }
    /// The cells of some columns; an empty range gives none.
    pub fn range(&self, columns: impl RangeBounds<usize>) -> impl DoubleEndedIterator<Item = Pair<'_>> {
        let before = |column: usize, with: bool| self.0.partition_point(|cell| cell.0 < column || with && cell.0 == column);
        let from = match columns.start_bound() { Bound::Included(column) => before(*column, false), Bound::Excluded(column) => before(*column, true), Bound::Unbounded => 0 };
        let to = match columns.end_bound() { Bound::Included(column) => before(*column, true), Bound::Excluded(column) => before(*column, false), Bound::Unbounded => self.0.len() };
        self.0[from.min(to)..to].iter().map(pair)
    }
    #[must_use]
    pub fn last_key_value(&self) -> Option<Pair<'_>> { self.0.last().map(pair) }
}
impl std::ops::Index<&usize> for Cells {
    type Output = Cell;
    fn index(&self, column: &usize) -> &Cell { self.get(column).expect("no cell in this column") }
}
impl IntoIterator for Cells {
    type Item = (usize, Cell);
    type IntoIter = std::vec::IntoIter<(usize, Cell)>;
    fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}
impl<'a> IntoIterator for &'a Cells {
    type Item = Pair<'a>;
    type IntoIter = std::iter::Map<std::slice::Iter<'a, (usize, Cell)>, fn(&'a (usize, Cell)) -> Pair<'a>>;
    fn into_iter(self) -> Self::IntoIter { self.0.iter().map(pair) }
}
impl Extend<(usize, Cell)> for Cells {
    fn extend<I: IntoIterator<Item = (usize, Cell)>>(&mut self, cells: I) { cells.into_iter().for_each(|(column, cell)| { self.insert(column, cell); }) }
}
impl FromIterator<(usize, Cell)> for Cells {
    fn from_iter<I: IntoIterator<Item = (usize, Cell)>>(cells: I) -> Self {
        let cells = cells.into_iter();
        let mut row = Cells(Vec::with_capacity(cells.size_hint().0));
        row.extend(cells);
        row.0.shrink_to_fit();
        row
    }
}
impl<const N: usize> From<[(usize, Cell); N]> for Cells { fn from(cells: [(usize, Cell); N]) -> Self { cells.into_iter().collect() } }

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
