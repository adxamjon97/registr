//! `СледующийПоЗначениюПоля` of a query selection: loops by the values of fields inside of each other, and `Следующий` inside of the innermost group.
use crate::value::Value;
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::objects::Rows;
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
impl Interp {
    /// `НайтиСледующий(Значение, Поле)`, `НайтиСледующий(Структура)`: the next record with these values. When there is none the selection stays where it was.
    pub(crate) fn find_next(&self, rows: &Rows, list: &[usize], at: &Steps, what: Value, field: Option<Value>) -> Res<bool> {
        let column = |n: &str| {
            let low = n.trim().to_lowercase();
            rows.cols.iter().position(|c| crate::fast::is(&c.0, &low) || crate::query::shortly(&c.0.to_lowercase(), &c.1, &low)).ok_or_else(|| format!("Поле выборки не найдено ({n})"))
        };
        let want = match (&field, &what) {
            (Some(f), _) => vec![(column(&self.text(f)?)?, what)],
            (None, Value::Obj(o)) => match &**o { Obj::Struct(s) => s.borrow().iter().map(|n| Ok((column(&n.name)?, n.value.clone()))).collect::<Result<Vec<_>, String>>()?, _ => return Err("НайтиСледующий: нужны значение и поле или структура".into()) },
            _ => return Err("НайтиСледующий: нужны значение и поле или структура".into()),
        };
        let found = (at.get()..list.len()).find(|k| want.iter().all(|(c, v)| rows.rows[list[*k]][*c].eq(v)));
        if let Some(k) = found { at.set(0); at.set(k + 1) }
        Ok(found.is_some())
    }
}
