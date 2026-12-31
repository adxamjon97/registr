use super::Cells;
use crate::sheet::Cell;
use std::collections::BTreeMap;

fn cell(number: usize) -> Cell { Cell { text: number.to_string(), ..Cell::default() } }

/// The row does what an ordered map does, whatever comes in whatever order.
#[test]
fn row_is_an_ordered_map() {
    let (mut row, mut map) = (Cells::default(), BTreeMap::new());
    let text = |cells: Vec<(&usize, &Cell)>| cells.iter().map(|(column, cell)| format!("{column}={}", cell.text)).collect::<Vec<_>>();
    let mut seed = 7_usize;
    for step in 0..2000 {
        seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
        let (column, action) = (seed / 64 % 20, seed / 4096 % 6);
        match action {
            0 | 1 => assert_eq!(row.insert(column, cell(step)).map(|old| old.text), map.insert(column, cell(step)).map(|old| old.text), "insert {column}"),
            2 => assert_eq!(row.remove(&column).map(|old| old.text), map.remove(&column).map(|old| old.text), "remove {column}"),
            3 => { row.at(column).text.push('+'); map.entry(column).or_default().text.push('+') }
            4 => assert_eq!(row.get(&column).map(|own| &own.text), map.get(&column).map(|own| &own.text), "get {column}"),
            _ => { row.retain(|own, _| own % 7 != column % 7); map.retain(|own, _| own % 7 != column % 7) }
        }
        let end = column + seed / 65_536 % 5;
        assert_eq!(text(row.iter().collect()), text(map.iter().collect()), "all cells after step {step}");
        assert_eq!(text(row.range(column..=end).collect()), text(map.range(column..=end).collect()), "range {column}..={end}");
        assert_eq!(text(row.range(..column).rev().collect()), text(map.range(..column).rev().collect()), "before {column}, backwards");
        assert_eq!(text(row.range(end..).collect()), text(map.range(end..).collect()), "from {end}");
        assert_eq!(row.last_key_value().map(|last| last.0), map.last_key_value().map(|last| last.0), "the last column");
    }
    assert!(row.range(std::ops::Range { start: 5, end: 3 }).next().is_none(), "an empty range");
}
