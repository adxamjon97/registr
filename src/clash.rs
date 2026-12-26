//! Two people have changed one object. What only one of them changed is taken as it is; what both changed the person chooses.
use crate::db::{self, Sql};
use crate::interp::{Interp, Res};
use crate::meta::{Field, Role};
use crate::objects::{Data, Obj};
use crate::ui;
use crate::value::Value;
use std::rc::Rc;

/// An object as it was read: what a form began with.
pub struct State { fields: Vec<Value>, tabs: Vec<Vec<Vec<Value>>> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum At { Field(usize), Tab(usize) }
/// One thing that both have changed: a value of each side, and a few words about it.
#[derive(Clone, Debug)]
pub struct Point { pub label: String, pub mine: (String, String), pub theirs: (String, String), at: At }
/// `who`, `computer`, `when`: of the last change, empty in a base that did not keep them. `mine`, `theirs`: what only one has changed.
#[derive(Clone)]
pub struct Clash { pub who: String, pub computer: String, pub when: Option<i64>, pub points: Vec<Point>, pub mine: Vec<String>, pub theirs: Vec<String>, take: Vec<At>, other: Rc<Obj> }

fn data(v: &Value) -> Option<&Data> { if let Value::Obj(o) = v { if let Obj::Data(d) = &**o { return Some(d) } } None }
fn rows(d: &Data) -> Vec<Vec<Vec<Value>>> {
    d.tabs.iter().map(|t| if let Obj::RecordSet(s) = &**t { s.rows.borrow().iter().filter_map(|r| if let Obj::Record(r) = &**r { Some(r.fields.borrow().clone()) } else { None }).collect() } else { vec![] }).collect()
}
fn counted(n: usize) -> String { format!("{n} {}", match (n % 10, n % 100) { (_, 11..=14) => "строк", (1, _) => "строка", (2..=4, _) => "строки", _ => "строк" }) }

impl Interp {
    /// A form keeps what it has read, to compare with later.
    pub fn remember(&self, v: &Value) { if let Some(d) = data(v) { if self.meta(d.meta).kind.stored() { *d.base.borrow_mut() = Some(State { fields: d.fields.borrow().clone(), tabs: rows(d) }) } } }
    /// What a refused write is about; `None`: nobody has changed the object meanwhile, or it is gone.
    pub fn clash(&self, v: &Value) -> Res<Option<Clash>> {
        let Some(d) = data(v).filter(|d| !d.is_new.get() && self.meta(d.meta).kind.stored()) else { return Ok(None) };
        let (base, m) = (d.base.borrow(), self.meta(d.meta));
        let (Some(base), Some(now)) = (&*base, self.version(d.meta, &d.id.get())?) else { return Ok(None) };
        if d.version.get().is_none_or(|v| v.contains(&now)) { return Ok(None) }
        let other = self.bare_data(d.meta, Some(d.id.get()))?;
        let Obj::Data(t) = &*other else { return Ok(None) };
        let mut c = Clash { who: String::new(), computer: String::new(), when: None, points: vec![], mine: vec![], theirs: vec![], take: vec![], other: other.clone() };
        if let Some(Sql::Text(a)) = self.db.rows(&format!("SELECT \"{}\" FROM \"{}\" WHERE \"Ссылка\" = ?1", db::AUTHOR, m.table()), &[Sql::Blob(db::ref_blob(&self.cfg, d.meta, &d.id.get()))])?.pop().and_then(|mut r| r.pop()) {
            let mut p = a.splitn(3, '\t');
            c.when = p.next().and_then(|x| x.parse::<i64>().ok()).map(|x| x + crate::value::now() - crate::sessions::here());
            (c.computer, c.who) = (p.next().unwrap_or("").into(), p.next().unwrap_or("").into());
        }
        let same = |f: &Field, a: &Value, b: &Value| -> Res<bool> { Ok(db::store(&self.cfg, &f.ty, a)? == db::store(&self.cfg, &f.ty, b)?) };
        let empty = |t: String| if t.trim().is_empty() { "пусто".into() } else { t };
        for (k, f) in m.fields.iter().enumerate().skip(1) {
            let (mine, was, theirs) = (&d.fields.borrow()[k], &base.fields[k], &t.fields.borrow()[k]);
            if same(f, mine, theirs)? { continue }
            // what the person does not see on the form is not asked about
            let seen = ui::visible(f) && self.may(false, d.meta, None, Some(f));
            if same(f, mine, was)? || !seen && !same(f, theirs, was)? { c.take.push(At::Field(k)); if seen { c.theirs.push(f.label()) } }
            else if same(f, theirs, was)? { if seen { c.mine.push(f.label()) } }
            else { let show = |v: &Value| (empty(ui::show_field(self, v, &f.ty)), String::new()); c.points.push(Point { label: f.label(), mine: show(mine), theirs: show(theirs), at: At::Field(k) }) }
        }
        let (mine, theirs) = (rows(d), rows(t));
        for (k, tab) in m.tabs.iter().enumerate() {
            let f = &tab.fields;
            // numbers of rows are not looked at: a row that has moved is the same row
            let key = |v: &Vec<Vec<Value>>| v.iter().map(|r| r.iter().zip(f).filter(|x| x.1.low != "номерстроки").map(|(v, f)| Ok(format!("{:?}", db::store(&self.cfg, &f.ty, v)?))).collect::<Res<Vec<_>>>()).collect::<Res<Vec<_>>>();
            let (a, b, z) = (key(&mine[k])?, key(&theirs[k])?, key(&base.tabs[k])?);
            if a == b { continue }
            let seen = self.may(false, d.meta, Some(&tab.name), None);
            if a == z || !seen { c.take.push(At::Tab(k)); if seen { c.theirs.push(tab.label()) } }
            else if b == z { c.mine.push(tab.label()) }
            else {
                let side = |v: &[Vec<Value>], keys: &[Vec<String>]| (counted(v.len()), self.changes(f, v, keys, &base.tabs[k], &z));
                c.points.push(Point { label: tab.label(), mine: side(&mine[k], &a), theirs: side(&theirs[k], &b), at: At::Tab(k) })
            }
        }
        Ok(Some(c))
    }
    /// What a side has done with rows, in a few words.
    fn changes(&self, f: &[Field], now: &[Vec<Value>], now_keys: &[Vec<String>], was: &[Vec<Value>], was_keys: &[Vec<String>]) -> String {
        // each row meets its equal once
        let left = |v: &[Vec<String>], of: &[Vec<String>]| { let mut of: Vec<&Vec<String>> = of.iter().collect(); (0..v.len()).filter(|k| match of.iter().position(|x| **x == v[*k]) { Some(n) => { of.swap_remove(n); false } None => true }).collect::<Vec<_>>() };
        let name = |r: &[Value]| r.iter().zip(f).filter(|x| x.1.role != Role::Std && !x.1.ty.store).map(|(v, f)| ui::show_field(self, v, &f.ty)).filter(|t| !t.trim().is_empty()).take(2).collect::<Vec<_>>().join(", ");
        let (new, gone) = (left(now_keys, was_keys), left(was_keys, now_keys));
        match (&new[..], &gone[..]) {
            ([], []) => t!("другой порядок").into(),
            ([n], [_]) => t!("изменена: {name}", name = name(&now[*n])),
            ([n], []) => t!("добавлена: {name}", name = name(&now[*n])),
            ([], [n]) => t!("убрана: {name}", name = name(&was[*n])),
            (n, []) => t!("добавлено: {n}", n = counted(n.len())),
            ([], n) => t!("убрано: {n}", n = counted(n.len())),
            (a, b) if a.len() == b.len() => t!("изменено: {n}", n = counted(a.len())),
            (a, b) => t!("добавлено: {a}, убрано: {b}", a = a.len(), b = b.len()),
        }
    }
    /// Puts both changes into the object: `theirs[k]` says whose value a point gets. It is not written yet.
    pub fn settle(&self, v: &Value, c: &Clash, theirs: &[bool]) {
        let (Some(d), Obj::Data(t)) = (data(v), &*c.other) else { return };
        for at in c.take.iter().chain(c.points.iter().zip(theirs).filter(|x| *x.1).map(|x| &x.0.at)) {
            match at {
                At::Field(k) => { let v = t.fields.borrow()[*k].clone(); d.fields.borrow_mut()[*k] = v }
                At::Tab(k) => if let (Obj::RecordSet(a), Obj::RecordSet(b)) = (&*d.tabs[*k], &*t.tabs[*k]) { *a.rows.borrow_mut() = b.rows.borrow().clone() },
            }
        }
        // from here on the other change is what the object began with
        d.version.set(t.version.get());
        *d.base.borrow_mut() = Some(State { fields: t.fields.borrow().clone(), tabs: rows(t) });
    }
}
