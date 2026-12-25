//! `БлокировкаДанных`. In SQLite a transaction is the only writer, so it has everything it could lock; whoever comes later
//! waits at the start of a transaction. In PostgreSQL a register is locked whole, with the lock its writing takes: a finer one
//! would make two documents wait for each other when they come to write. Objects are locked by their rows.
use crate::db::{self, Sql};
use crate::interp::{Exc, Interp, Res};
use crate::meta::{Kind, MetaObj, Role};
use crate::objects::*;
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
fn need(a: &[Value], i: usize) -> Res<&Value> { given(a, i).ok_or_else(|| "Недостаточно фактических параметров".into()) }

/// `ЭлементБлокировкиДанных`. `set` holds the only value (`true`: a name of a column of `source`).
pub struct LockItem { pub space: String, pub meta: usize, pub shared: Cell<bool>, pub source: RefCell<Value>, pub set: RefCell<Vec<(String, bool, Value)>> }

/// Whether locks of this space may have a condition on the field.
fn lockable(m: &MetaObj, low: &str) -> bool {
    if m.kind.stored() { return low == "ссылка"; }
    if m.kind == Kind::Constant { return false; }
    if m.kind == Kind::Recalc { return low == "объектперерасчета"; }
    let sub = |p: &str| low.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    m.fields.iter().any(|f| f.low == low && (f.role == Role::Dim || matches!(low, "период" | "регистратор" | "периодрегистрации" | "периоддействия" | "видрасчета")))
        || m.kind == Kind::Ledger && (low == "счет" || sub("субконто") || sub("видсубконто") || m.fields.iter().any(|f| f.role == Role::Dim && f.low.strip_suffix(&f.side.to_lowercase()) == Some(low)))
}
/// What one `Заблокировать` takes from a table: all of it or some references. `true`: against readers with locks, too.
#[derive(Default)]
struct Take { all: Option<bool>, refs: BTreeMap<Vec<u8>, bool> }

impl Interp {
    pub(crate) fn locks_call(&self, items: &RefCell<Vec<Rc<Obj>>>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "добавить" | "add" => {
                let space = match given(a, 0) { Some(v) => self.text(v)?, None => return Err("Недостаточно фактических параметров".into()) };
                let miss = || Exc::from(format!("Пространство блокировок «{space}» не найдено"));
                let l = space.trim().to_lowercase();
                let mut p = l.split('.');
                let (k, n, part) = (p.next().unwrap_or(""), p.next().ok_or_else(miss)?, p.next());
                // `Перерасчет.X.НаборЗаписей` does not say the register: two with one name are not told apart
                if matches!(k, "перерасчет" | "recalculation") {
                    let mut found = (0..self.cfg.objects.len()).filter(|i| { let o = self.meta(*i); o.kind == Kind::Recalc && o.low.split_once('.').is_some_and(|x| x.1 == n) });
                    let meta = found.next().ok_or_else(miss)?;
                    if found.next().is_some() { return Err(format!("«{space}»: перерасчёт с таким именем есть у нескольких регистров").into()); }
                    if p.next().is_some() || !matches!(part, None | Some("наборзаписей" | "recordset")) { return Err(miss()); }
                    let r = Rc::new(Obj::Lock(LockItem { meta, space, shared: Cell::new(false), source: RefCell::new(Value::Undefined), set: Default::default() }));
                    items.borrow_mut().push(r.clone());
                    return Ok(Some(Value::Obj(r)));
                }
                let k = Kind::ALL.into_iter().find(|x| x.ru().to_lowercase() == k || x.tag().to_lowercase() == k).ok_or_else(miss)?;
                if p.next().is_some() || !(k.stored() || k.register() || k == Kind::Constant || k == Kind::Sequence) || !match part { None => true, Some("наборзаписей" | "recordset") => k.register(), _ => false } { return Err(miss()); }
                let r = Rc::new(Obj::Lock(LockItem { meta: self.cfg.find(k, n).ok_or_else(miss)?, space, shared: Cell::new(false), source: RefCell::new(Value::Undefined), set: Default::default() }));
                items.borrow_mut().push(r.clone());
                Value::Obj(r)
            }
            "заблокировать" | "lock" => { self.lock_data(&items.borrow())?; Value::Undefined }
            "количество" | "count" => Value::int(items.borrow().len() as i64),
            "очистить" | "clear" => { items.borrow_mut().clear(); Value::Undefined }
            "получить" | "get" => { let i = crate::interp::idx(need(a, 0)?)?; let r = items.borrow().get(i).cloned(); Value::Obj(r.ok_or("Индекс за границами")?) }
            "удалить" | "delete" => {
                let i = match need(a, 0)? { Value::Obj(x) => items.borrow().iter().position(|r| Rc::ptr_eq(r, x)), v => Some(crate::interp::idx(v)?) };
                let i = i.filter(|i| *i < items.borrow().len()).ok_or("Элемент не из этой блокировки")?;
                items.borrow_mut().remove(i);
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn lock_call(&self, l: &LockItem, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let column = match low { "установитьзначение" | "setvalue" => false, "использоватьизисточникаданных" | "usefromdatasource" => true, _ => return Ok(None) };
        let n = self.text(need(a, 0)?)?;
        let k = n.trim().to_lowercase();
        let k = match crate::meta::std_ru(&k) { Some(r) if !lockable(self.meta(l.meta), &k) => r.to_string(), _ => k };
        if !lockable(self.meta(l.meta), &k) { return Err(format!("«{}»: по полю «{n}» блокировать нельзя", l.space).into()); }
        let v = need(a, 1)?.clone();
        let mut s = l.set.borrow_mut();
        s.retain(|x| x.0 != k);
        s.push((k, column, v));
        Ok(Some(Value::Undefined))
    }
    pub(crate) fn lock_get(&self, l: &LockItem, low: &str) -> Option<Value> {
        Some(match low {
            "режим" | "mode" => Value::Sys("РежимБлокировкиДанных".into(), if l.shared.get() { "Разделяемый" } else { "Исключительный" }.into()),
            "источникданных" | "datasource" => l.source.borrow().clone(),
            "область" | "region" => Value::str(&l.space),
            _ => return None,
        })
    }
    pub(crate) fn lock_set(&self, l: &LockItem, low: &str, v: Value) -> Res<()> {
        match (low, &v) {
            ("режим" | "mode", Value::Sys(t, x)) if &**t == "РежимБлокировкиДанных" => l.shared.set(&**x == "Разделяемый"),
            ("режим" | "mode", _) => return Err("Нужен РежимБлокировкиДанных".into()),
            ("источникданных" | "datasource", _) => *l.source.borrow_mut() = v,
            _ => return Err("Поле объекта недоступно для записи".into()),
        }
        Ok(())
    }
    /// Columns of a source as the rows of values; an empty name of a column is an error.
    fn source_rows(&self, l: &LockItem, names: &[String]) -> Res<Vec<Vec<Value>>> {
        let bad = || Exc::from(format!("«{}»: источником данных блокировки может быть таблица значений, результат запроса или табличная часть", l.space));
        let Value::Obj(o) = &*l.source.borrow() else { return Err(format!("«{}»: не задан ИсточникДанных", l.space).into()) };
        let miss = |n: &str| Exc::from(format!("«{}»: в источнике данных нет колонки «{n}»", l.space));
        Ok(match &**o {
            Obj::Table(t) => {
                let c = names.iter().map(|n| t.col(n).ok_or_else(|| miss(n))).collect::<Res<Vec<_>>>()?;
                t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, v) = &**r { let v = v.borrow(); Some(c.iter().map(|i| v[*i].clone()).collect()) } else { None }).collect()
            }
            Obj::Result(r) => {
                let c = names.iter().map(|n| r.cols.iter().position(|c| c.0.to_lowercase() == *n).ok_or_else(|| miss(n))).collect::<Res<Vec<_>>>()?;
                r.rows.iter().map(|v| c.iter().map(|i| v[*i].clone()).collect()).collect()
            }
            Obj::RecordSet(s) => {
                let m = self.meta(s.meta);
                let f = match s.tab { Some(t) => &m.tabs[t].fields, None => &m.fields };
                let c = names.iter().map(|n| crate::meta::place(f, n).ok_or_else(|| miss(n))).collect::<Res<Vec<_>>>()?;
                s.rows.borrow().iter().filter_map(|r| if let Obj::Record(r) = &**r { let v = r.fields.borrow(); Some(c.iter().map(|i| v[*i].clone()).collect()) } else { None }).collect()
            }
            _ => return Err(bad()),
        })
    }
    /// `Заблокировать`. Tables go in one order for everyone, so that two locks do not wait for each other.
    fn lock_data(&self, items: &[Rc<Obj>]) -> Res<()> {
        if !self.db.in_tx() { return Err("Блокировка данных возможна только в транзакции".into()); }
        let mut take: BTreeMap<String, (usize, Take)> = BTreeMap::new();
        for i in items {
            let Obj::Lock(l) = &**i else { continue };
            let (m, hard) = (self.meta(l.meta), !l.shared.get());
            let set = l.set.borrow();
            let columns: Vec<String> = set.iter().filter(|s| s.1).map(|s| Ok(self.text(&s.2)?.trim().to_lowercase())).collect::<Res<_>>()?;
            let rows = if columns.is_empty() { None } else { Some(self.source_rows(l, &columns)?) };
            // a source without rows locks nothing
            if rows.as_ref().is_some_and(Vec::is_empty) { continue; }
            let t = &mut take.entry(m.table()).or_insert_with(|| (l.meta, Take::default())).1;
            let refs: Vec<Value> = match (rows, set.first()) { (Some(r), _) if m.kind.stored() => r.into_iter().flatten().collect(), (None, Some(s)) if m.kind.stored() => vec![s.2.clone()], _ => { t.all = Some(hard || t.all == Some(true)); continue } };
            for r in refs {
                match &r {
                    Value::Ref(k, id) if *k == l.meta => { let x = t.refs.entry(db::ref_blob(&self.cfg, *k, id)).or_default(); *x |= hard; }
                    // the value of another type is not in this table
                    Value::Ref(..) | Value::Undefined | Value::Null => {}
                    _ => return Err(format!("«{}»: для поля «Ссылка» нужна ссылка", l.space).into()),
                }
            }
        }
        if !self.db.is_pg() { return Ok(()); }
        for (table, (meta, t)) in &take {
            let m = self.meta(*meta);
            self.lock_table(m, table, t).map_err(|x| format!("Не удалось заблокировать «{}.{}». {x}", m.kind.ru(), m.name))?;
        }
        Ok(())
    }
    fn lock_table(&self, m: &MetaObj, table: &str, t: &Take) -> Result<(), String> {
        let c = &self.db;
        if !m.kind.stored() && m.kind != Kind::Constant { return match t.all { Some(true) => c.lock(table), Some(false) => c.lock_shared(table), None => Ok(()) }; }
        if let Some(hard) = t.all {
            // the giving of numbers waits, too
            if hard { c.lock(table)?; }
            c.batch(&format!("LOCK TABLE \"{table}\" IN {} MODE", if hard { "EXCLUSIVE" } else { "SHARE" }))?;
        }
        if t.refs.is_empty() || t.all == Some(true) { return Ok(()); }
        c.batch(&format!("LOCK TABLE \"{table}\" IN {} MODE", if t.refs.values().any(|h| *h) { "ROW EXCLUSIVE" } else { "ROW SHARE" }))?;
        for (r, hard) in &t.refs {
            // an object that is not written yet has no row: its number stands for it
            if c.rows(&format!("SELECT 1 FROM \"{table}\" WHERE \"Ссылка\" = ?1 FOR {}", if *hard { "UPDATE" } else { "SHARE" }), &[Sql::Blob(r.clone())])?.is_empty() {
                let n = format!("{table}:{}", crate::value::hex(r));
                if *hard { c.lock(&n)? } else { c.lock_shared(&n)? }
            }
        }
        Ok(())
    }
}
