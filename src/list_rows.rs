//! `ПриПолученииДанныхНаСервере(ИмяЭлемента, Настройки, Строки)` of a dynamic list: the module looks at the rows that were read, changes them and says how they look.
//! It runs once for every page of rows that comes from the database, before the person sees it.

use crate::dcs::{part_of, Part};
use crate::form::{form, list_col, List};
use crate::interp::{map_put, struct_put, Interp, Res};
use crate::objects::{MapObj, Obj, Rows};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub(crate) const EVENT: &str = "ongetdataatserver";
/// Colours, fonts and texts of the cells of one page: by the number in the page and the column.
type Looks = HashMap<(usize, String), Vec<(String, Value)>>;
/// The pages the module has seen, by where they lie.
#[derive(Default)]
pub struct Given(RefCell<Vec<(Rc<Rows>, Rc<Looks>)>>);

fn structure(all: Vec<(&str, Value)>) -> Res { let s = RefCell::new(vec![]); for (n, v) in all { struct_put(&s, n, v)? } Ok(Value::obj(Obj::Struct(s))) }
fn map(all: Vec<(Value, Value)>) -> Value { let mut m = MapObj::default(); for (k, v) in all { map_put(&mut m, k, v) } Value::obj(Obj::Map(RefCell::new(m))) }

impl Interp {
    /// Whether the module of a form wants to see the rows of a table.
    pub(crate) fn gives(&self, o: &Rc<Obj>, t: usize) -> bool { let f = form(o); f.items.borrow()[t].event(EVENT).is_some_and(|h| f.def.module.as_ref().is_some_and(|m| m.method(h).is_some())) }
    /// Shows the page with this row to the module, if it has not seen it.
    pub(crate) fn give(&self, o: &Rc<Obj>, t: usize, l: &List, row: usize) -> Res<()> {
        if row >= l.count.get() || !self.gives(o, t) { return Ok(()) }
        self.list_row(l, row)?;
        let Some((old, _)) = l.page(row) else { return Ok(()) };
        if l.given.0.borrow().iter().any(|g| Rc::ptr_eq(&g.0, &old)) { return Ok(()) }
        // what the module itself reads of the list is the rows as they came
        l.given.keep(l, old.clone(), Rc::default());
        let of = l.table.get().filter(|m| self.meta(*m).kind.register());
        let link = list_col(&old, "ссылка");
        // cells are named as the elements are and, for those that are not in the table, as the fields
        let mut cells: Vec<String> = { let i = form(o).items.borrow(); (0..i.len()).filter(|k| i[*k].field() && !i[*k].gone && self.table_of(o, *k) == Some(t)).map(|k| i[k].name.clone()).collect() };
        for c in &old.cols { if !cells.iter().any(|x| x.to_lowercase() == c.0.to_lowercase()) { cells.push(c.0.clone()) } }
        let mut all = vec![];
        for (k, r) in old.rows.iter().enumerate() {
            let data = structure(old.cols.iter().zip(r).map(|(c, v)| (&*c.0, v.clone())).collect())?;
            let look = map(cells.iter().map(|c| (Value::str(c), Part::new("ОформлениеКомпоновкиДанных"))).collect());
            let key = match (link, of) { (Some(c), _) => r[c].clone(), (_, Some(m)) => self.record_key(m, &data)?, _ => Value::int(k as i64) };
            all.push((key, structure(vec![("Данные", data), ("Оформление", look)])?));
        }
        let name = form(o).items.borrow()[t].name.clone();
        self.fire(o, t, EVENT, vec![Value::str(&name), self.get(&l.composer, "настройки")?, map(all.clone())])?;
        let (mut rows, mut looks) = (old.rows.clone(), Looks::new());
        for (k, (_, row)) in all.iter().enumerate() {
            let data = self.get(row, "данные")?;
            for (c, v) in old.cols.iter().zip(&mut rows[k]) { *v = self.get(&data, &c.0.to_lowercase())? }
            let Value::Obj(look) = self.get(row, "оформление")? else { continue };
            let Obj::Map(look) = &*look else { continue };
            for (c, v) in look.borrow().items.iter().flatten() {
                let told: Vec<(String, Value)> = part_of(v).map(Part::list).unwrap_or_default().iter().filter_map(|x| { let x = part_of(x).filter(|x| x.used())?; Some((x.str("параметр").to_lowercase(), x.at("значение"))) }).filter(|x| !matches!(x.1, Value::Undefined)).collect();
                if !told.is_empty() { looks.insert((k, self.text(c)?.to_lowercase()), told); }
            }
        }
        // the list may have been read again meanwhile
        let Some((now, n)) = l.page(row) else { return Ok(()) };
        if !Rc::ptr_eq(&now, &old) { return Ok(()) }
        let new = Rc::new(Rows { cols: old.cols.clone(), rows, tree: old.tree.clone(), plan: old.plan.clone(), of: old.of });
        match n { None => *l.rows.borrow_mut() = new.clone(), Some(n) => { l.more.borrow_mut().insert(n, new.clone()); } }
        l.given.keep(l, new, Rc::new(looks));
        Ok(())
    }
}
impl Given {
    /// Remembers a page and forgets those the list has dropped.
    fn keep(&self, l: &List, p: Rc<Rows>, looks: Rc<Looks>) {
        let mut g = self.0.borrow_mut();
        g.retain(|x| Rc::ptr_eq(&x.0, &l.rows.borrow()) || l.more.borrow().values().any(|m| Rc::ptr_eq(m, &x.0)));
        g.push((p, looks));
    }
}
impl List {
    /// The page with a row; its number when it is not the first.
    fn page(&self, row: usize) -> Option<(Rc<Rows>, Option<usize>)> {
        let first = self.rows.borrow();
        if row < first.rows.len() { return Some((first.clone(), None)) }
        let n = row / crate::form::PAGE;
        Some((self.more.borrow().get(&n)?.clone(), Some(n)))
    }
    /// What the module has said of the look of a cell.
    pub(crate) fn said(&self, row: usize, col: &str) -> Vec<(String, Value)> {
        let Some((p, n)) = self.page(row) else { return vec![] };
        let at = if n.is_some() { row % crate::form::PAGE } else { row };
        self.given.0.borrow().iter().find(|g| Rc::ptr_eq(&g.0, &p)).and_then(|g| g.1.get(&(at, col.to_string())).cloned()).unwrap_or_default()
    }
}
