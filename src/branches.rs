//! Data of a form that is more than a flat table: a tree of rows with its branches open or shut, and columns that only the form has beside those of a tabular section (`AdditionalColumns`, `ИзменитьРеквизиты`).
use crate::text::Text;
use crate::db;
use crate::form::{form, Attr, Item};
use crate::interp::{row_id, truth, Interp, Res};
use crate::meta::Field;
use crate::objects::*;
use crate::value::Value;
use std::rc::Rc;

/// A row of a tree as a person sees it. `level`: how deep. `kids`: there is something under it.
#[derive(Clone)]
pub struct Twig { pub row: Rc<Obj>, pub level: usize, pub kids: bool, pub open: bool }

/// Which branches are open before anyone has touched them.
fn opened_at_first(i: &Item, level: usize) -> bool {
    match i.look.iter().find(|x| x.0 == "начальноеотображениедерева").map(|x| &x.1) { Some(Value::Sys(_, v)) if &**v == "РаскрыватьВсеУровни" => true, Some(Value::Sys(_, v)) if &**v == "РаскрыватьВерхнийУровень" => level == 0, _ => false }
}
fn under(r: &Rc<Obj>) -> Option<Rc<Obj>> { if let Obj::Leaf(l) = &**r { Some(l.rows.clone()) } else { None } }
/// Goes over the rows that are seen; `f` says when to stop.
fn walk(b: &Obj, i: &Item, level: usize, f: &mut dyn FnMut(Twig) -> bool) -> bool {
    let Obj::Branch(b) = b else { return true };
    let rows = b.rows.rows.borrow().clone();
    for r in rows {
        let Some(k) = under(&r) else { continue };
        let kids = matches!(&*k, Obj::Branch(k) if !k.rows.rows.borrow().is_empty());
        let open = kids && opened_at_first(i, level) != i.turned.contains(&row_id(&r));
        if !f(Twig { row: r, level, kids, open }) || open && !walk(&k, i, level + 1, f) { return false }
    }
    true
}
impl Interp {
    pub(crate) fn tree_of(&self, o: &Rc<Obj>, table: usize) -> Option<Rc<Obj>> { let p = form(o).items.borrow()[table].path.clone(); if p.is_empty() { return None } match self.path_value(o, &p) { Ok(Value::Obj(v)) if matches!(&*v, Obj::Tree(_)) => Some(v), _ => None } }
    /// The rows of a tree that are seen: those of shut branches are not. `None`: this table is no tree.
    pub fn twigs(&self, o: &Rc<Obj>, table: usize) -> Option<Vec<Twig>> {
        let t = self.tree_of(o, table)?;
        let Obj::Tree(t) = &*t else { return None };
        let mut v = vec![];
        let i = form(o).items.borrow()[table].clone();
        walk(&t.rows, &i, 0, &mut |x| { v.push(x); true });
        Some(v)
    }
    /// The row of a table by its number on the screen.
    /// `ТекущийРодитель`: the row of a tree over the current one, the folder of a row of a list.
    pub(crate) fn parent_data(&self, o: &Rc<Obj>, table: usize) -> Res {
        let Some(n) = form(o).items.borrow()[table].row else { return Ok(Value::Undefined) };
        if let Some(t) = self.twigs(o, table) {
            let Some(up) = t.get(n).and_then(|x| t[..n].iter().rposition(|y| y.level < x.level)) else { return Ok(Value::Undefined) };
            let p = form(o).items.borrow()[table].path.clone();
            return Ok(self.seen_row(o, table, &self.path_value(o, &p)?, up)?.unwrap_or(Value::Undefined));
        }
        Ok(match self.current_ref(o, table)? { v @ Value::Ref(m, _) if self.meta(m).field("родитель").is_some() => self.get(&v, "родитель")?, _ => Value::Undefined })
    }
    pub(crate) fn seen_row(&self, o: &Rc<Obj>, table: usize, v: &Value, n: usize) -> Res<Option<Value>> {
        let Value::Obj(x) = v else { return Ok(None) };
        let Obj::Tree(t) = &**x else { return self.nth(v, n) };
        let (mut k, mut hit) = (0, None);
        let i = form(o).items.borrow()[table].clone();
        walk(&t.rows, &i, 0, &mut |x| { if k == n { hit = Some(x.row); return false } k += 1; true });
        Ok(hit.map(Value::Obj))
    }
    /// The number on the screen of a row that a module knows by its mark, or by its number. Branches above it open.
    pub(crate) fn row_by_mark(&self, o: &Rc<Obj>, table: usize, id: usize) -> Res<Option<usize>> {
        if let Some(t) = self.tree_of(o, table) {
            let Obj::Tree(t) = &*t else { return Ok(None) };
            fn above(b: &Obj, id: usize, way: &mut Vec<Rc<Obj>>) -> bool {
                let Obj::Branch(b) = b else { return false };
                for r in b.rows.rows.borrow().iter() { if row_id(r) == id { return true } way.push(r.clone()); if under(r).is_some_and(|k| above(&k, id, way)) { return true } way.pop(); }
                false
            }
            let mut way = vec![];
            if above(&t.rows, id, &mut way) { for r in way { self.turn_branch(o, table, &r, true, false) } }
            let v = self.twigs(o, table).unwrap_or_default();
            return Ok(v.iter().position(|x| row_id(&x.row) == id).or(Some(id).filter(|k| *k < v.len())))
        }
        let p = form(o).items.borrow()[table].path.clone();
        let v = self.path_value(o, &p)?;
        let at = |r: &[Rc<Obj>]| r.iter().position(|r| row_id(r) == id);
        Ok(match &v { Value::Obj(x) => match &**x { Obj::Table(t) | Obj::Choice(t) => at(&t.rows.borrow()), Obj::RecordSet(s) => at(&s.rows.borrow()), _ => None }, _ => None }.or(Some(id)))
    }
    /// Opens or shuts a branch; `deep`: with everything under it. The current row stays the same thing.
    pub fn turn_branch(&self, o: &Rc<Obj>, table: usize, row: &Rc<Obj>, open: bool, deep: bool) {
        let Some(t) = self.tree_of(o, table) else { return };
        let Obj::Tree(t) = &*t else { return };
        let here = self.standing(o, table);
        // the level tells what the state was at first
        fn go(b: &Obj, level: usize, row: Option<&Rc<Obj>>, deep: bool, f: &mut dyn FnMut(&Rc<Obj>, usize)) {
            let Obj::Branch(b) = b else { return };
            for r in b.rows.rows.borrow().iter() {
                let me = row.is_none_or(|x| Rc::ptr_eq(x, r));
                if me { f(r, level) }
                if let Some(k) = under(r) { if !me || deep { go(&k, level + 1, if me { None } else { row }, deep, f) } }
            }
        }
        { let mut i = form(o).items.borrow_mut(); let i = &mut i[table]; let first = i.clone(); go(&t.rows, 0, Some(row), deep, &mut |r, level| { let id = row_id(r); if opened_at_first(&first, level) == open { i.turned.remove(&id); } else { i.turned.insert(id); } }); }
        self.stand_again(o, table, here);
    }
    fn standing(&self, o: &Rc<Obj>, table: usize) -> Option<(usize, Rc<Obj>)> { let n = form(o).items.borrow()[table].row?; self.twigs(o, table)?.into_iter().nth(n).map(|x| (n, x.row)) }
    /// A row that has gone with its branch gives way to what shut over it.
    fn stand_again(&self, o: &Rc<Obj>, table: usize, was: Option<(usize, Rc<Obj>)>) {
        let Some((n, was)) = was else { return };
        let v = self.twigs(o, table).unwrap_or_default();
        let mut r = Some(was);
        let at = loop { let Some(x) = r else { break n.min(v.len().saturating_sub(1)) }; if let Some(k) = v.iter().position(|t| Rc::ptr_eq(&t.row, &x)) { break k } r = if let Obj::Leaf(l) = &*x { l.up.borrow().as_ref().and_then(|u| u.upgrade()) } else { None } };
        form(o).items.borrow_mut()[table].row = (!v.is_empty()).then_some(at);
    }
    /// The arrow before a row: `ПередРазворачиванием`, `ПередСворачиванием`, then the branch turns.
    pub fn click_branch(&self, o: &Rc<Obj>, table: usize, n: usize) -> Res<()> {
        let Some(t) = self.twigs(o, table).and_then(|v| v.into_iter().nth(n)) else { return Ok(()) };
        if !t.kids { return Ok(()) }
        let a = self.fire(o, table, if t.open { "beforecollapse" } else { "beforeexpand" }, vec![Interp::item_value(o, table), Value::int(row_id(&t.row) as i64), Value::Bool(false)])?;
        if !truth(&a[2]).unwrap_or(false) { self.turn_branch(o, table, &t.row, !t.open, false) }
        Ok(())
    }
    /// `Развернуть`, `Свернуть`, `Развернут` of a table with a tree.
    pub(crate) fn branch_state(&self, o: &Rc<Obj>, table: usize, low: &str, a: &[Value]) -> Res {
        let Some(Value::Num(_)) = a.first() else { return Ok(if matches!(low, "развернут" | "expanded") { Value::Bool(false) } else { Value::Undefined }) };
        // -1 is what a form keeps for "no row yet"
        let id = usize::try_from(crate::interp::secs(&a[0])?).ok();
        let (Some(v), Some(id)) = (self.tree_of(o, table), id) else { return Ok(if matches!(low, "развернут" | "expanded") { Value::Bool(false) } else { Value::Undefined }) };
        let Obj::Tree(t) = &*v else { return Ok(Value::Undefined) };
        let all = t.flat();
        let found = all.rows.borrow().iter().find(|r| row_id(r) == id).cloned().or_else(|| self.twigs(o, table).and_then(|v| v.into_iter().nth(id)).map(|x| x.row));
        let Some(r) = found else { return Err("Строка дерева не найдена".into()) };
        if matches!(low, "развернут" | "expanded") { return Ok(Value::Bool(self.twigs(o, table).unwrap_or_default().iter().any(|x| Rc::ptr_eq(&x.row, &r) && x.open))) }
        let deep = a.get(1).map_or(Ok(false), truth)?;
        self.turn_branch(o, table, &r, matches!(low, "развернуть" | "expand"), deep);
        Ok(Value::Undefined)
    }
    /// A new row stands beside the current one; without one it is at the top.
    pub(crate) fn add_twig(&self, o: &Rc<Obj>, table: usize, t: &Tree) -> Res<(Value, usize)> {
        let up = self.standing(o, table).and_then(|x| if let Obj::Leaf(l) = &*x.1 { l.up.borrow().as_ref().and_then(|u| u.upgrade()) } else { None });
        let to = up.as_ref().and_then(under).unwrap_or_else(|| t.rows.clone());
        let r = self.call_method(&Value::Obj(to), "Добавить", vec![])?;
        let at = if let Value::Obj(x) = &r { self.row_by_mark(o, table, row_id(x))? } else { None };
        Ok((r, at.unwrap_or(0)))
    }
    pub(crate) fn cut_twigs(&self, o: &Rc<Obj>, table: usize, rows: &[usize]) -> Res<()> {
        let v = self.twigs(o, table).unwrap_or_default();
        let Some(tree) = self.tree_of(o, table) else { return Ok(()) };
        for r in rows.iter().filter_map(|n| v.get(*n)) {
            let Obj::Leaf(l) = &*r.row else { continue };
            // its branch may have gone already
            let up = match &*l.up.borrow() { Some(u) => match u.upgrade() { Some(u) => under(&u), None => continue }, None => if let Obj::Tree(t) = &*tree { Some(t.rows.clone()) } else { None } };
            if let Some(b) = up { if let Obj::Branch(x) = &*b { if x.rows.rows.borrow().iter().any(|y| Rc::ptr_eq(y, &r.row)) { self.call_method(&Value::Obj(b.clone()), "Удалить", vec![Value::Obj(r.row.clone())])?; } } }
        }
        Ok(())
    }
}

// ---- columns that only the form has
impl RecordSet {
    /// Every row gets a cell for each column of the form.
    pub(crate) fn dress(&self) { if !self.more.borrow().is_empty() { for r in self.rows.borrow().iter() { self.dress_row(r) } } }
    pub(crate) fn dress_row(&self, r: &Rc<Obj>) {
        let more = self.more.borrow();
        if more.is_empty() { return }
        if let Obj::Record(r) = &**r { let mut v = r.more.borrow_mut(); if v.len() != more.len() { for c in more.iter() { if !v.iter().any(|x| x.0.low == c.low) { v.push((c.clone(), db::default(&c.ty))) } } v.retain(|x| more.iter().any(|c| c.low == x.0.low)) } }
    }
}
impl Record {
    pub(crate) fn more_get(&self, low: &str) -> Option<Value> { self.more.borrow().iter().find(|x| *x.0.low == *low).map(|x| x.1.clone()) }
    pub(crate) fn more_set(&self, low: &str, v: &Value) -> bool { match self.more.borrow_mut().iter_mut().find(|x| *x.0.low == *low) { Some(x) => { x.1 = db::fit(&x.0.ty, v); true } None => false } }
}
pub(crate) fn col(f: &Field) -> Col { Col { name: Text::from(&*f.name), low: Text::from(&*f.low), ty: f.ty.clone() } }
impl Interp {
    /// A new column in whatever a path leads to. `false`: columns cannot be added to such data.
    pub(crate) fn grow(&self, v: &Value, f: &Field) -> Res<bool> {
        let Value::Obj(x) = v else { return Ok(false) };
        match &**x {
            Obj::RecordSet(s) => { { let mut m = s.more.borrow_mut(); m.retain(|c| *c.low != *f.low); m.push(col(f)); } s.dress(); }
            Obj::Table(_) | Obj::Tree(_) => { let c = self.get(v, "колонки")?; self.call_method(&c, "Добавить", vec![Value::str(&f.name), Value::obj(Obj::Types(f.ty.clone())), Value::str(&f.title)])?; }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(crate) fn shrink(&self, v: &Value, low: &str) -> Res<()> {
        let Value::Obj(x) = v else { return Ok(()) };
        match &**x {
            Obj::RecordSet(s) => { s.more.borrow_mut().retain(|c| *c.low != *low); for r in s.rows.borrow().iter() { if let Obj::Record(r) = &**r { r.more.borrow_mut().retain(|c| *c.0.low != *low) } } }
            Obj::Table(_) | Obj::Tree(_) => { let c = self.get(v, "колонки")?; self.call_method(&c, "Удалить", vec![Value::str(low)])?; }
            _ => {}
        }
        Ok(())
    }
    /// The object of a form attribute is there, or is another one now: its sections get the columns of the form.
    pub(crate) fn dressed(&self, a: &Attr, v: &Value) -> Res<()> {
        for (p, f) in &a.sub {
            let mut at = v.clone();
            for n in p.split('.').skip(1) { at = if matches!(at, Value::Obj(_)) { self.get(&at, n).unwrap_or(Value::Undefined) } else { Value::Undefined } }
            if let Value::Obj(x) = &at { match &**x { Obj::RecordSet(s) if s.more.borrow().iter().any(|c| *c.low == *f.low) => s.dress(), Obj::RecordSet(_) => { self.grow(&at, f)?; }
                Obj::Table(_) | Obj::Tree(_) => { let all = self.get(&at, "колонки")?; if matches!(self.call_method(&all, "Найти", vec![Value::str(&f.name)])?, Value::Undefined) { self.grow(&at, f)?; } }
                _ => {} } }
        }
        Ok(())
    }
}
/// `AdditionalColumns` of an attribute: the path of the table in lower case and a column.
pub(crate) fn read_more(a: crate::meta::N, read: &dyn Fn(crate::meta::N) -> Field) -> Vec<(String, Field)> {
    crate::meta::child(a, "Columns").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "AdditionalColumns").flat_map(|t| { let p = t.attribute("table").unwrap_or("").to_lowercase(); t.children().filter(|c| c.tag_name().name() == "Column").map(move |c| (p.clone(), c)).collect::<Vec<_>>() }).map(|(p, c)| (p, read(c))).collect()
}
