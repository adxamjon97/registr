//! `БлокировкаДанных` and the locks the platform takes itself. In SQLite a transaction is the only writer, so it has everything it could lock; whoever
//! comes later waits at the start of a transaction. In PostgreSQL objects are locked by their rows, and accumulation and information registers by values
//! of fields: a lock is a condition (`Cond`), a field it does not name may have any value, and two conditions meet unless some field they both name differs
//! (`value_lock` in `pg.rs`). The levels, from above: the advisory lock of the table, shared for conditions and exclusive for all of a register; for a shared lock of all
//! of it `LOCK TABLE … SHARE`, which writers (`ROW EXCLUSIVE`) meet; the conditions. The other registers and sequences are locked whole: their writing touches rows
//! of other documents.
//!
//! A posting. An old document that has records takes its registers whole: it would lock the old values first and the new ones later, and two of
//! those could wait for each other. A new one locks what it writes, when it writes. Its module may also read a balance without a lock of its own and before it
//! has written: the first such query locks all the registers of the document that are not locked yet.
use crate::db::{self, Sql};
use crate::interp::{Exc, Interp, Res};
use crate::meta::{Kind, MetaObj, Role, Ty};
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
    if m.kind.stored() { return low == "ссылка" || m.field(low).is_some(); }
    if m.kind == Kind::Constant { return false; }
    if m.kind == Kind::Recalc { return low == "объектперерасчета"; }
    let sub = |p: &str| low.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    m.fields.iter().any(|f| f.low == low && (f.role == Role::Dim || matches!(low, "период" | "регистратор" | "периодрегистрации" | "периоддействия" | "видрасчета")))
        || m.kind == Kind::Ledger && (low == "счет" || sub("субконто") || sub("видсубконто") || m.fields.iter().any(|f| f.role == Role::Dim && f.low.strip_suffix(&f.side.to_lowercase()) == Some(low)))
}
/// What one `Заблокировать` takes from a table: all of it, some references, some conditions, some recorders. `true`: against readers with locks, too.
#[derive(Default)]
struct Take { all: Option<bool>, refs: BTreeMap<Vec<u8>, bool>, conds: Vec<(Cond, bool)>, recorders: BTreeMap<String, bool> }

/// Values of fields by the codes of the fields, in the order of codes. Codes from `PAIRS` on go by two: the least value and the greatest.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cond(Vec<(u8, u32)>);
const PAIRS: u8 = 20;
/// Conditions of a transaction on one register, and the numbers in them; more of them are one lock of all the register.
const MANY: usize = 1000;
impl Cond {
    /// Whether everything under `o` is under this one, too.
    fn holds(&self, o: &Cond) -> bool {
        self.0.iter().all(|(c, v)| o.0.iter().any(|(d, w)| c == d && if *c < PAIRS { v == w } else if (c - PAIRS) % 2 == 0 { v <= w } else { v >= w }))
    }
}
/// A lock of this transaction. `given`: the module asked for it.
pub struct Kept { pub table: String, pub what: What, pub hard: bool, pub given: bool }
#[derive(PartialEq)]
pub enum What { All, Some(Cond), Recorder(String), /** A document that is posted now has this register and has locked nothing in it yet. */ Claim, /** The document of the last `Claim` has written what was locked before. */ Again, /** Numbers of objects up to this one. */ #[cfg(feature = "postgres")] Number(u64) }

/// Registers that are locked by values.
pub(crate) fn narrow(m: &MetaObj) -> bool { matches!(m.kind, Kind::Accum | Kind::Info) }
/// The fields of conditions with their codes. Every program has the same ones; a field without a code is as if nobody named it.
fn codes(m: &MetaObj) -> Vec<(usize, u8)> {
    let (mut one, mut two) = (0, PAIRS);
    let mut out = vec![];
    for (i, f) in m.fields.iter().enumerate().filter(|(_, f)| f.role == Role::Dim || f.low == "период") {
        if ordered(&f.ty) && two < 32 { out.push((i, two)); two += 2 } else if one < PAIRS { out.push((i, one)); one += 1 }
    }
    out
}
/// Whether a field may be locked by a range.
fn ordered(t: &Ty) -> bool { !t.mixed() && t.sys.is_none() && t.refs.is_empty() && (t.date || t.num.is_some()) }
/// A number that never goes down when the value goes up: 128 seconds of a date, the upper half of a float.
fn rank(v: &Value) -> u32 {
    match v {
        Value::Date(d) => (d.max(&0) >> 7).try_into().unwrap_or(u32::MAX),
        Value::Num(n) => {
            let b = if n.is_zero() { 0f64 } else { rust_decimal::prelude::ToPrimitive::to_f64(&n.normalize()).unwrap_or(0.0) }.to_bits();
            ((if b >> 63 == 1 { !b } else { b | 1 << 63 }) >> 32) as u32
        }
        _ => 0,
    }
}
/// A value as the database keeps it. FNV-1a: must not change between versions of the program.
fn hash(v: &Sql) -> u32 {
    let (t, b) = match v { Sql::Null => (0, vec![]), Sql::Bool(b) => (1, vec![*b as u8]), Sql::Int(i) => (2, i.to_le_bytes().to_vec()), Sql::Num(n) => (3, db::num_sql(*n).into_bytes()), Sql::Text(s) => (4, s.clone().into_bytes()), Sql::Blob(b) => (5, b.clone()) };
    let h = std::iter::once(t).chain(b).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    (h ^ h >> 32) as u32
}
/// Fewer conditions that hold all of these: by the one field that tells most of them apart. `None`: only all of the register is left.
fn fewer(v: Vec<(Cond, bool)>, room: usize) -> Option<Vec<(Cond, bool)>> {
    let size = |v: &[(Cond, bool)]| v.iter().map(|c| c.0.0.len()).sum::<usize>();
    if v.iter().any(|c| c.0.0.is_empty()) { return None }
    if size(&v) <= room { return Some(v) }
    let part = |c: &Cond, k: u8| Cond(c.0.iter().filter(|x| x.0 == k || k >= PAIRS && x.0 == k + 1).copied().collect());
    let by = |k: u8| -> Vec<(Cond, bool)> { let mut p: Vec<_> = v.iter().map(|(c, h)| (part(c, k), *h)).collect(); p.sort(); p.dedup(); p };
    let best = (0..32).filter(|k| *k < PAIRS || (k - PAIRS) % 2 == 0).map(by).filter(|p| p.iter().all(|c| !c.0.0.is_empty())).max_by_key(Vec::len)?;
    (size(&best) <= room).then_some(best)
}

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
                    let r = Rc::new(Obj::Lock(Box::new(LockItem { meta, space, shared: Cell::new(false), source: RefCell::new(Value::Undefined), set: Default::default() })));
                    items.borrow_mut().push(r.clone());
                    return Ok(Some(Value::Obj(r)));
                }
                let k = Kind::ALL.into_iter().find(|x| x.ru().to_lowercase() == k || x.tag().to_lowercase() == k).ok_or_else(miss)?;
                if p.next().is_some() || !(k.stored() || k.register() || k == Kind::Constant || k == Kind::Sequence) || !match part { None => true, Some("наборзаписей" | "recordset") => k.register(), _ => false } { return Err(miss()); }
                let r = Rc::new(Obj::Lock(Box::new(LockItem { meta: self.cfg.find(k, n).ok_or_else(miss)?, space, shared: Cell::new(false), source: RefCell::new(Value::Undefined), set: Default::default() })));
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
            let mut set = l.set.borrow().clone();
            // objects are locked by references; by other fields all of them are
            let other = m.kind.stored() && !set.is_empty() && !set.iter().any(|s| s.0 == "ссылка");
            if m.kind.stored() && !other { set.retain(|s| s.0 == "ссылка") }
            let columns: Vec<String> = set.iter().filter(|s| s.1).map(|s| Ok(self.text(&s.2)?.trim().to_lowercase())).collect::<Res<_>>()?;
            let rows = if columns.is_empty() { None } else { Some(self.source_rows(l, &columns)?) };
            // a source without rows locks nothing
            if rows.as_ref().is_some_and(Vec::is_empty) { continue; }
            let t = &mut take.entry(m.table()).or_insert_with(|| (l.meta, Take::default())).1;
            if narrow(m) && !set.is_empty() {
                for row in rows.unwrap_or(vec![vec![]]) {
                    // the values of the columns stand in the order of `set`
                    let mut row = row.into_iter();
                    let all: Vec<(&str, Value)> = set.iter().map(|s| (&*s.0, if s.1 { row.next().unwrap_or(Value::Undefined) } else { s.2.clone() })).collect();
                    match &all[..] {
                        [("регистратор", v)] => { let x = t.recorders.entry(self.recorder(m, v)?).or_default(); *x |= hard; }
                        _ => t.conds.push((self.cond_given(l, m, &all)?, hard)),
                    }
                }
                continue;
            }
            let refs: Vec<Value> = match (rows, set.first()) { _ if other => { t.all = Some(hard || t.all == Some(true)); continue } (Some(r), _) if m.kind.stored() => r.into_iter().flatten().collect(), (None, Some(s)) if m.kind.stored() => vec![s.2.clone()], _ => { t.all = Some(hard || t.all == Some(true)); continue } };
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
    /// Whole tables, in one order for everyone.
    pub(crate) fn lock_whole(&self, metas: &std::collections::BTreeSet<usize>) -> Result<(), String> {
        if !self.db.is_pg() { return Ok(()) }
        let by: BTreeMap<String, &MetaObj> = metas.iter().map(|m| self.meta(*m)).filter(|m| m.kind != Kind::Constant && m.kind != Kind::Enum).map(|m| (m.table(), m)).collect();
        for (t, m) in by { self.lock_table(m, &t, &Take { all: Some(true), ..Default::default() }).map_err(|x| format!("Не удалось заблокировать «{}.{}». {x}", m.kind.ru(), m.name))?; }
        Ok(())
    }
    fn lock_table(&self, m: &MetaObj, table: &str, t: &Take) -> Result<(), String> {
        let c = &self.db;
        if narrow(m) {
            if let Some(hard) = t.all { self.keep_all(table, hard, true)?; }
            for (r, hard) in &t.recorders { self.keep_recorder(table, r, *hard)?; if !self.has_all(table, *hard) { c.lock_shared(table)?; } }
            return self.keep_some(table, t.conds.clone(), true).map(|_| ());
        }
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

    // ---- registers by values
    fn recorder(&self, m: &MetaObj, v: &Value) -> Res<String> {
        let f = &m.fields[m.field("регистратор").ok_or("нет поля Регистратор")?];
        Ok(match db::store(&self.cfg, &f.ty, &db::fit(&f.ty, v))? { Sql::Blob(b) => crate::value::hex(&b), _ => String::new() })
    }
    /// The condition of an element of a lock: values and ranges by the names of fields.
    fn cond_given(&self, l: &LockItem, m: &MetaObj, by: &[(&str, Value)]) -> Res<Cond> {
        let mut c = vec![];
        for (i, k) in codes(m) {
            let f = &m.fields[i];
            let Some((_, v)) = by.iter().find(|x| x.0 == f.low) else { continue };
            // a moment of time locks its second
            let date = |v: &Value| -> Res<Value> { Ok(match v { Value::Obj(o) if f.ty.date && matches!(**o, Obj::Moment(..) | Obj::Bound(..)) => crate::write::moment(v)?.swap_remove(0), v => v.clone() }) };
            if let Value::Obj(o) = v { if let Obj::Range(a, b) = &**o {
                let end = |v: &Value| -> Res<Option<u32>> {
                    if matches!(v, Value::Undefined) { return Ok(None) }
                    let v = date(v)?;
                    if !matches!((&v, f.ty.date), (Value::Date(_), true) | (Value::Num(_), false)) { return Err(format!("«{}»: граница диапазона поля «{}» другого типа", l.space, f.name).into()) }
                    Ok(Some(rank(&v)))
                };
                // texts and references have no order that all databases agree on: any value
                if k < PAIRS { continue }
                // a float may be a little beside its number
                let (a, b, more) = (end(a)?, end(b)?, !f.ty.date as u32);
                if a.is_some() || b.is_some() { c.extend([(k, a.map_or(0, |a| a.saturating_sub(more))), (k + 1, b.map_or(u32::MAX, |b| b.saturating_add(more)))]); }
                continue;
            } }
            let mut v = db::fit(&f.ty, &date(v)?);
            if let (true, true, Value::Date(d)) = (m.periodic, f.low == "период", &v) { v = Value::Date(crate::value::trunc(*d, m.period).unwrap_or(*d)) }
            self.put_value(&mut c, k, &f.ty, &v)?;
        }
        c.sort_unstable();
        Ok(Cond(c))
    }
    fn put_value(&self, c: &mut Vec<(u8, u32)>, k: u8, ty: &Ty, v: &Value) -> Res<()> {
        if k >= PAIRS { let r = rank(v); c.extend([(k, r), (k + 1, r)]) } else { c.push((k, hash(&db::store(&self.cfg, ty, v)?))) }
        Ok(())
    }
    /// What a record changes for others: its dimensions, and in an information register its period, too. A balance is a sum of all periods.
    fn cond_of(&self, m: &MetaObj, value: impl Fn(usize) -> Option<Value>) -> Res<Cond> {
        let mut c = vec![];
        for (i, k) in codes(m) {
            let f = &m.fields[i];
            let dated = f.low == "период";
            if dated && m.kind == Kind::Accum { continue }
            let Some(mut v) = value(i) else { continue };
            if let (true, true, Value::Date(d)) = (dated, m.periodic, &v) { v = Value::Date(crate::value::trunc(*d, m.period).unwrap_or(*d)) }
            self.put_value(&mut c, k, &f.ty, &v)?;
        }
        c.sort_unstable();
        Ok(Cond(c))
    }
    fn conds_of(&self, m: &MetaObj, rows: &[Rc<Obj>]) -> Res<Vec<(Cond, bool)>> {
        rows.iter().filter_map(|r| if let Obj::Record(r) = &**r { Some(r) } else { None }).map(|r| { let f = r.fields.borrow(); Ok((self.cond_of(m, |i| Some(f[i].clone()))?, true)) }).collect()
    }
    /// Conditions of the records that are in the base already.
    fn conds_there(&self, m: &MetaObj, w: &str, p: &[Sql]) -> Res<Vec<(Cond, bool)>> {
        let at: Vec<usize> = codes(m).into_iter().map(|c| c.0).collect();
        // the recorder: a register may have no dimensions
        let f: Vec<_> = at.iter().map(|i| &m.fields[*i]).chain(&m.fields[..1]).cloned().collect();
        self.select(&format!("\"{}\" WHERE {w}", m.table()), &f, p)?.iter().map(|r| Ok((self.cond_of(m, |i| r.get(at.iter().position(|x| *x == i)?).cloned())?, true))).collect()
    }
    fn has_all(&self, table: &str, hard: bool) -> bool { self.db.kept.borrow().iter().any(|k| k.table == table && k.what == What::All && (k.hard || !hard)) }
    fn note(&self, table: &str, what: What, hard: bool, given: bool) { self.db.kept.borrow_mut().push(Kept { table: table.into(), what, hard, given }) }
    fn keep_all(&self, table: &str, hard: bool, given: bool) -> Result<(), String> {
        if self.has_all(table, hard) { return Ok(()) }
        if hard { self.db.lock(table)? } else {
            self.db.lock_shared(table)?;
            self.db.batch(&format!("LOCK TABLE \"{table}\" IN SHARE MODE"))?;
        }
        self.note(table, What::All, hard, given);
        Ok(())
    }
    /// Nobody else writes records of this recorder. Taken before the lock of the table.
    fn keep_recorder(&self, table: &str, r: &str, hard: bool) -> Result<(), String> {
        if self.has_all(table, true) || self.db.kept.borrow().iter().any(|k| k.table == table && matches!(&k.what, What::Recorder(x) if x == r) && (k.hard || !hard)) { return Ok(()) }
        if self.db.kept.borrow().iter().filter(|k| k.table == table && matches!(k.what, What::Recorder(_))).count() >= MANY { return self.keep_all(table, true, false) }
        let n = format!("{table}:{r}");
        if hard { self.db.lock(&n)? } else { self.db.lock_shared(&n)? }
        self.note(table, What::Recorder(r.into()), hard, false);
        Ok(())
    }
    /// `false`: this transaction had it all before.
    fn keep_some(&self, table: &str, mut conds: Vec<(Cond, bool)>, given: bool) -> Result<bool, String> {
        conds.sort();
        conds.dedup();
        let some = !conds.is_empty();
        let (mut count, mut size) = (0, 0);
        {
            let kept = self.db.kept.borrow();
            let mine: Vec<(&Kept, Option<&Cond>)> = kept.iter().filter(|k| k.table == table).filter_map(|k| match &k.what { What::All => Some((k, None)), What::Some(c) => Some((k, Some(c))), _ => None }).collect();
            conds.retain(|(c, hard)| !mine.iter().any(|(k, x)| (k.hard || !hard) && x.is_none_or(|x| x.holds(c))));
            for c in mine.iter().filter_map(|m| m.1) { count += 1; size += c.0.len() }
        }
        if conds.is_empty() {
            let claimed = self.db.kept.borrow().iter().rev().find(|k| k.table == table && !matches!(k.what, What::Recorder(_))).is_some_and(|k| k.what == What::Claim);
            if claimed && some { self.note(table, What::Again, true, given) }
            return Ok(false)
        }
        let hard = conds.iter().any(|c| c.1);
        let Some(conds) = fewer(conds, MANY.saturating_sub(size)) else { return self.keep_all(table, hard, given).map(|_| true) };
        let (mut keys, mut vals) = (vec![], vec![]);
        for (n, (c, hard)) in conds.iter().enumerate() {
            for (k, v) in &c.0 { keys.push((((count + n) << 6 | (*k as usize) << 1 | *hard as usize) as u32).to_string()); vals.push(v.to_string()); }
        }
        self.db.rows("SELECT value_lock(?1, ?2, ?3, ?4::bigint[], ?5::bigint[]) IS NULL", &[Sql::Text(table.into()), Sql::Text(self.db.name(table)), Sql::Bool(hard), Sql::Text(format!("{{{}}}", keys.join(","))), Sql::Text(format!("{{{}}}", vals.join(",")))])?;
        for (c, hard) in conds { self.note(table, What::Some(c), hard, given); }
        Ok(true)
    }
    /// Before a set of records of a register that is locked by values is written.
    pub(crate) fn lock_written(&self, s: &RecordSet, replace: bool, w: &str, p: &[Sql]) -> Res<()> {
        if !self.db.is_pg() { return Ok(()) }
        let m = self.meta(s.meta);
        let table = m.table();
        let conds = if let Some(i) = m.field("регистратор") {
            if let Some(r) = s.filter.borrow().iter().find(|f| f.0 == i) { self.keep_recorder(&table, &self.recorder(m, &r.1)?, true)?; }
            let new = self.conds_of(m, &s.rows.borrow())?;
            // while this one waited, others that have all of the register could change the old records
            while self.keep_some(&table, self.conds_there(m, w, p)?.into_iter().chain(new.iter().cloned()).collect(), false)? {}
            return Ok(());
        } else if replace {
            let f = s.filter.borrow();
            vec![(self.cond_of(m, |i| f.iter().find(|x| x.0 == i).map(|x| x.1.clone()))?, true)]
        } else { self.conds_of(m, &s.rows.borrow())? };
        self.keep_some(&table, conds, false)?;
        Ok(())
    }
    /// Before the sets of a document are written one by one: all their values at once, in one order of registers.
    pub(crate) fn lock_sets(&self, sets: &[Rc<Obj>]) -> Res<()> {
        if !self.db.is_pg() { return Ok(()) }
        let mut all: BTreeMap<String, Vec<(Cond, bool)>> = BTreeMap::new();
        for o in sets {
            let Obj::RecordSet(s) = &**o else { continue };
            let m = self.meta(s.meta);
            if s.write.get() && narrow(m) { all.entry(m.table()).or_default().extend(self.conds_of(m, &s.rows.borrow())?) }
        }
        for (t, c) in all { self.keep_some(&t, c, false)?; }
        Ok(())
    }
    /// Locks for the records of a document that is posted (`post`) or stops being so, and the registers where old ones have to go.
    pub(crate) fn lock_records(&self, m: &MetaObj, me: &[Sql], post: bool) -> Res<Vec<usize>> {
        let mut out = vec![];
        let mut all = self.registers(m);
        if self.db.is_pg() { all.sort_by_key(|r| self.meta(*r).table()); }
        for r in all {
            let x = self.meta(r);
            let t = x.table();
            if !narrow(x) { self.db.lock(&t)?; out.push(r); continue }
            let pg = self.db.is_pg();
            if pg { if let [Sql::Blob(b)] = me { self.keep_recorder(&t, &crate::value::hex(b), true)?; } }
            let old = !self.db.rows(&format!("SELECT 1 FROM \"{t}\" WHERE \"Регистратор\" = ?1 LIMIT 1"), me)?.is_empty();
            if old { out.push(r) }
            if !pg { continue }
            if old && !post { let c = self.conds_there(x, "\"Регистратор\" = ?1", me)?; self.keep_some(&t, c, false)?; } else if post && (old || m.auto_lock) { self.keep_all(&t, true, false)? } else if post && !self.has_all(&t, true) { self.note(&t, What::Claim, false, false) }
        }
        Ok(out)
    }
    /// A module is about to read: what it learns of a register its document is posted to must stay true until the end.
    pub(crate) fn before_read(&self, sql: &str) -> Result<(), String> {
        if self.db.kept.borrow().is_empty() { return Ok(()) }
        let open: std::collections::BTreeSet<String> = {
            let kept = self.db.kept.borrow();
            let mut open = std::collections::BTreeSet::new();
            for k in kept.iter() { match k.what { What::Claim => { open.insert(k.table.clone()); } What::Some(_) | What::Again => { open.remove(&k.table); } _ => {} } }
            for k in kept.iter().filter(|k| k.what == What::All || k.given) { open.remove(&k.table); }
            open
        };
        if !open.iter().any(|t| sql.contains(&format!("\"{t}\"")) || sql.contains(&format!("\"{t}_"))) { return Ok(()) }
        // all at once: the next query may be about another one
        for t in open { self.keep_all(&t, true, false)?; }
        Ok(())
    }
}

#[test]
fn conditions() {
    let c = |v: &[(u8, u32)]| Cond(v.to_vec());
    assert!(c(&[(0, 1)]).holds(&c(&[(0, 1), (1, 2)])) && !c(&[(0, 1), (1, 2)]).holds(&c(&[(0, 1)])) && !c(&[(0, 1)]).holds(&c(&[(0, 2)])));
    assert!(c(&[(20, 1), (21, 9)]).holds(&c(&[(20, 2), (21, 9)])) && !c(&[(20, 1), (21, 9)]).holds(&c(&[(20, 2), (21, 10)])));
    // many goods of one store: by goods only
    let v: Vec<_> = (0..60).map(|i| (c(&[(0, i), (1, 7)]), true)).collect();
    assert_eq!(fewer(v.clone(), 120).unwrap().len(), 60);
    assert_eq!(fewer(v.clone(), 60).unwrap()[3].0, c(&[(0, 3)]));
    assert!(fewer(v, 59).is_none() && fewer(vec![(c(&[]), true)], 9).is_none());
    let n = |s: &str| rank(&Value::Num(s.parse().unwrap()));
    let v = ["-1000000", "-2.5", "-1", "0", "0.001", "1", "2", "10", "1000000"].map(n);
    assert!(v.windows(2).all(|w| w[0] < w[1]), "{v:?}");
    assert_eq!((n("1.0"), n("0.00")), (n("1"), n("0")));
}
