//! A copy of register records by columns, for reports: a sum over a year reads two or three columns of numbers that lie one after
//! another, not whole records found one by one. It lives in memory, a part for a month; only the columns some query asked for are
//! there. A part has the version of its month, which every writing of records changes in its own transaction (table `_Колонки`),
//! so another program sees what the first has written and a rolled back document leaves no trace. SQLite reads it as a table
//! `registr_columns(…)`: groups of records with sums, to which the rest of the query is applied as to the records themselves.
//! A server has its own means for this, so PostgreSQL does not use it.
use crate::db::{Db, R, Sql, KEPT, POWERS, short};
use crate::meta::{Kind, MetaObj};
use rusqlite::types::{Value, ValueRef};
use rusqlite::vtab::{Context, Filters, IndexConstraintOp, IndexInfo, Module, VTab, VTabConfig, VTabConnection, VTabCursor};
use rusqlite::{Connection, ffi, params};
use rust_decimal::Decimal;
use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::{CStr, c_int};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

pub const VERSIONS: &str = "_Колонки";
/// The columns of the table in SQL: the period, the kind of movement, then dimensions and sums in the order they were asked for.
const WIDE: usize = 64;

pub fn has(c: &Db, m: &MetaObj) -> bool { !c.is_pg() && m.kind == Kind::Accum && crate::totals::has(m) }
/// Records under a condition are about to go or have come: their months have new versions.
pub fn touch(c: &Db, m: &MetaObj, w: &str, p: &[Sql]) -> R<()> {
    if !has(c, m) { return Ok(()) }
    let t = m.table();
    c.run(&format!("INSERT INTO \"{VERSIONS}\"(\"Таблица\", \"Месяц\", \"Версия\") SELECT '{t}', date_trunc(\"Период\", '{}') AS m, random() FROM \"{t}\" WHERE ({w}) GROUP BY m ON CONFLICT(\"Таблица\", \"Месяц\") DO UPDATE SET \"Версия\" = excluded.\"Версия\"", crate::totals::MONTH), p)?;
    Ok(())
}
/// Versions for a register that has none yet; `again`: new ones for all its months.
pub fn build(c: &Db, m: &MetaObj, again: bool) -> R<()> {
    if !has(c, m) { return Ok(()) }
    let t = Sql::Text(m.table());
    if !again && !c.rows(&format!("SELECT 1 FROM \"{VERSIONS}\" WHERE \"Таблица\" = ?1 LIMIT 1"), std::slice::from_ref(&t))?.is_empty() { return Ok(()) }
    c.run(&format!("DELETE FROM \"{VERSIONS}\" WHERE \"Таблица\" = ?1"), &[t])?;
    touch(c, m, "1=1", &[])
}
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS \"_Колонки\"(\"Таблица\" TEXT, \"Месяц\" INTEGER, \"Версия\" INTEGER, PRIMARY KEY(\"Таблица\", \"Месяц\")) WITHOUT ROWID;";

/// What a query wants from the copy.
pub struct Ask<'a> {
    pub m: &'a MetaObj,
    /// `from ≤ period < to`
    pub from: Option<i64>, pub to: Option<i64>,
    /// Records before this moment make groups of their own.
    pub cut: Option<i64>,
    /// Records of one group are not further apart than this many seconds; `None`: any. A month is `MONTHLY`.
    pub grain: Option<i64>,
    pub dims: Vec<&'a str>, pub sums: Vec<&'a str>,
    /// Resources nobody reads: NULL.
    pub rest: Vec<&'a str>,
    /// A dimension (its place in `dims`) and the values it may have.
    pub only: Vec<(usize, Vec<Sql>)>,
}
pub const MONTHLY: i64 = 0;
/// Between fields, between the elements of a list, inside an element.
const SEP: [char; 3] = ['\u{1f}', '\u{1e}', '\u{1d}'];
impl Ask<'_> {
    /// The table for `FROM`, or `None` when it does not fit.
    pub fn sql(&self) -> Option<String> {
        if 2 + self.dims.len() + self.sums.len() > WIDE { return None }
        let n = |x: Option<i64>| x.map_or(String::new(), |x| x.to_string());
        let mut only = vec![];
        for (d, v) in &self.only {
            let mut o = d.to_string();
            for v in v {
                o.push(SEP[2]);
                match v { Sql::Int(i) => o += &format!("i{i}"), Sql::Text(t) if !t.contains(SEP) && !t.contains('\0') => { o.push('t'); o += t } Sql::Blob(b) => { o.push('b'); o += &crate::value::hex(b) } Sql::Num(d) => { o.push('t'); o += &crate::db::num_sql(*d) } _ => return None }
            }
            only.push(o);
        }
        let join = |v: &[&str]| v.join(&SEP[1].to_string());
        let spec = [self.m.table(), if self.m.balance { "1".into() } else { String::new() }, n(self.from), n(self.to), n(self.cut), n(self.grain), join(&self.dims), join(&self.sums), only.join(&SEP[1].to_string())].join(&SEP[0].to_string());
        let mut cols = vec!["c0 AS \"Период\"".to_string(), "TRUE AS \"Активность\"".into()];
        if self.m.balance { cols.push("c1 AS \"ВидДвижения\"".into()) }
        cols.extend(self.dims.iter().chain(&self.sums).enumerate().map(|(i, n)| format!("c{} AS \"{n}\"", i + 2)));
        cols.extend(self.rest.iter().map(|n| format!("NULL AS \"{n}\"")));
        // the totals are named for the rights: who sees a part of the records only may not read the copy
        Some(format!("SELECT {} FROM registr_columns('{}') WHERE TRUE OR EXISTS (SELECT 1 FROM \"{}\")", cols.join(", "), spec.replace('\'', "''"), crate::totals::table(self.m)))
    }
}
/// Whether the copy is worth taking instead of the totals: they are not much smaller than the records.
pub fn worth(c: &Db, m: &MetaObj, needed: bool) -> bool {
    if !has(c, m) { return false }
    if let Some(x) = c.columns.get() { return x }
    let last = |t: String| c.rows(&format!("SELECT MAX(rowid) FROM \"{t}\""), &[]).ok().and_then(|r| if let Some([Sql::Int(n)]) = r.first().map(|r| &r[..]) { Some(*n) } else { None }).unwrap_or(0);
    let records = last(m.table());
    records > 20_000 && (needed || last(crate::totals::table(m)) > records / 6)
}

#[derive(Default, Clone)]
struct Quick(u64);
impl Hasher for Quick {
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 29 }
    fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut x = [0; 8]; x[..c.len()].copy_from_slice(c); self.write_u64(u64::from_le_bytes(x)) } }
    fn write_u8(&mut self, n: u8) { self.write_u64(n as u64) }
    fn write_u64(&mut self, n: u64) { self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15) }
    fn write_u128(&mut self, n: u128) { self.write_u64(n as u64); self.write_u64((n >> 64) as u64) }
    fn write_usize(&mut self, n: usize) { self.write_u64(n as u64) }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;
/// A value of a dimension, as the database keeps it.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Key { Null, Int(i64), Text(Box<str>), Blob(Box<[u8]>) }
impl Key {
    fn of(v: ValueRef) -> rusqlite::Result<Key> {
        Ok(match v { ValueRef::Null => Key::Null, ValueRef::Integer(n) => Key::Int(n), ValueRef::Text(t) => Key::Text(std::str::from_utf8(t).map_err(|x| rusqlite::Error::UserFunctionError(x.into()))?.into()), ValueRef::Blob(b) => Key::Blob(b.into()), ValueRef::Real(_) => return Err(bad("неточное число в базе данных")) })
    }
    fn value(&self) -> Value { match self { Key::Null => Value::Null, Key::Int(n) => Value::Integer(*n), Key::Text(t) => Value::Text(t.to_string()), Key::Blob(b) => Value::Blob(b.to_vec()) } }
}
fn bad(x: &str) -> rusqlite::Error { rusqlite::Error::UserFunctionError(x.to_string().into()) }

/// Mantissas with one number of digits after the point; wide when some number has more digits than 64 bits hold.
enum Sums { Short(Vec<i64>, usize), Wide(Vec<i128>) }
#[derive(Default, Clone)]
struct Part { version: i64, rows: usize, start: i64, period: Arc<Vec<u32>>, kind: Arc<Vec<u8>>, dims: HashMap<String, Arc<Vec<u32>>>, sums: HashMap<String, Arc<Sums>> }
impl Part {
    fn bytes(&self) -> usize { self.rows * (5 + 4 * self.dims.len()) + self.sums.values().map(|s| match &**s { Sums::Short(v, _) => v.len() * 8, Sums::Wide(v) => v.len() * 16 }).sum::<usize>() }
}
#[derive(Default)]
struct Dict { of: Map<Key, u32>, all: Vec<Key> }
impl Dict { fn code(&mut self, k: Key) -> u32 { if let Some(n) = self.of.get(&k) { return *n } let n = self.all.len() as u32; self.all.push(k.clone()); self.of.insert(k, n); n } }
/// The copy of one register of one base.
#[derive(Default)]
struct Store { dicts: HashMap<String, Dict>, parts: HashMap<i64, Part>, used: u64 }
#[derive(Default)]
struct All { stores: HashMap<String, Arc<Mutex<Store>>>, clock: u64 }
static ALL: LazyLock<Mutex<All>> = LazyLock::new(Default::default);
/// How much memory all the copies may take, in bytes.
fn limit() -> usize { static N: LazyLock<usize> = LazyLock::new(|| std::env::var("REGISTR_COLUMNS_MB").ok().and_then(|x| x.parse().ok()).unwrap_or(512usize) << 20); *N }
fn guard<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
fn store(name: &str) -> Arc<Mutex<Store>> {
    let mut all = guard(&ALL);
    all.clock += 1;
    let now = all.clock;
    let s = all.stores.entry(name.into()).or_default().clone();
    guard(&s).used = now;
    s
}
/// Copies nobody asked for lately go first. One that is being read now is left alone.
fn trim(name: &str) {
    let mut all = guard(&ALL);
    let mut have: Vec<(u64, String, usize)> = all.stores.iter().filter_map(|(n, s)| s.try_lock().ok().map(|s| (s.used, n.clone(), s.parts.values().map(Part::bytes).sum()))).collect();
    let mut sum: usize = have.iter().map(|h| h.2).sum();
    have.sort();
    // the last to go is the one just read
    have.sort_by_key(|h| h.1 == name);
    for (_, n, b) in have { if sum <= limit() { break } all.stores.remove(&n); sum -= b }
}

struct Spec { table: String, balance: bool, from: i64, to: i64, cut: i64, grain: Option<i64>, dims: Vec<String>, sums: Vec<String>, only: Vec<(usize, Vec<Key>)> }
impl Spec {
    fn read(s: &str) -> Option<Spec> {
        let f: Vec<&str> = s.split(SEP[0]).collect();
        let [table, balance, from, to, cut, grain, dims, sums, only] = f[..] else { return None };
        let list = |s: &str| if s.is_empty() { vec![] } else { s.split(SEP[1]).map(String::from).collect::<Vec<_>>() };
        let key = |s: &str| Some(match s.split_at_checked(1)? { ("i", n) => Key::Int(n.parse().ok()?), ("t", t) => Key::Text(t.into()), ("b", h) => Key::Blob((0..h.len() / 2).map(|i| u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok()).collect::<Option<_>>()?), _ => return None });
        let only = list(only).iter().map(|o| { let mut o = o.split(SEP[2]); Some((o.next()?.parse().ok()?, o.map(key).collect::<Option<Vec<_>>>()?)) }).collect::<Option<Vec<_>>>()?;
        Some(Spec { table: table.into(), balance: !balance.is_empty(), from: from.parse().unwrap_or(i64::MIN), to: to.parse().unwrap_or(i64::MAX), cut: cut.parse().unwrap_or(i64::MIN), grain: grain.parse().ok(), dims: list(dims), sums: list(sums), only })
    }
}
static READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// How many times the copies were read by this program.
pub fn reads() -> u64 { READS.load(std::sync::atomic::Ordering::Relaxed) }
fn next_month(d: i64) -> i64 { crate::value::next_period(d, crate::totals::MONTH).unwrap_or(i64::MAX) }

/// Reads the columns of a month that a part does not have.
fn load(c: &Connection, s: &Spec, dicts: &mut HashMap<String, Dict>, p: &mut Part) -> rusqlite::Result<()> {
    let first = p.dims.is_empty() && p.sums.is_empty() && p.rows == 0;
    let dims: Vec<&String> = s.dims.iter().filter(|d| !p.dims.contains_key(*d)).collect();
    let sums: Vec<&String> = s.sums.iter().filter(|d| !p.sums.contains_key(*d)).collect();
    if !first && dims.is_empty() && sums.is_empty() { return Ok(()) }
    let mut cols = vec!["\"Период\"".to_string()];
    cols.push(if s.balance { "\"ВидДвижения\"".into() } else { "NULL".into() });
    cols.extend(dims.iter().chain(&sums).map(|n| format!("\"{n}\"")));
    // the order is always the same, so columns read at different times fit together
    let mut st = c.prepare(&format!("SELECT {} FROM \"{}\" WHERE \"Активность\" = TRUE AND \"Период\" >= ?1 AND \"Период\" < ?2 ORDER BY \"Период\", rowid", cols.join(", "), s.table))?;
    let mut rows = st.query(params![p.start, next_month(p.start)])?;
    let (mut period, mut kind) = (vec![], vec![]);
    let mut codes: Vec<(Dict, Vec<u32>, (Key, u32))> = dims.iter().map(|d| (dicts.remove(*d).unwrap_or_default(), vec![], (Key::Null, u32::MAX))).collect();
    let mut nums: Vec<Vec<(i64, u8)>> = vec![vec![]; sums.len()];
    let mut wide: HashMap<(usize, usize), i128> = HashMap::new();
    let mut n = 0;
    let done = (|| {
        while let Some(r) = rows.next()? {
            if first { period.push((r.get::<_, i64>(0)? - p.start) as u32); kind.push(!matches!(r.get_ref(1)?, ValueRef::Text(b"0") | ValueRef::Integer(0) | ValueRef::Null) as u8) }
            for (i, (dict, v, last)) in codes.iter_mut().enumerate() {
                let x = r.get_ref(2 + i)?;
                // records of one document often repeat a value
                let same = match (x, &last.0) { (ValueRef::Blob(a), Key::Blob(b)) => a == &**b, (ValueRef::Text(a), Key::Text(b)) => a == b.as_bytes(), (ValueRef::Integer(a), Key::Int(b)) => a == *b, _ => false };
                if !same { let k = Key::of(x)?; *last = (k.clone(), dict.code(k)) }
                v.push(last.1);
            }
            for (i, v) in nums.iter_mut().enumerate() {
                let x = match r.get_ref(2 + codes.len() + i)? { ValueRef::Null => Some((0, 0)), ValueRef::Integer(n) => Some((n, 0)), ValueRef::Text(t) => short(t).filter(|x| x.1 <= KEPT).map(|x| (x.0, x.1 as u8)), _ => return Err(bad("не число")) };
                v.push(match x { Some(x) => x, None => {
                    let d: Decimal = r.get_ref(2 + codes.len() + i)?.as_str().ok().and_then(|s| s.parse().ok()).ok_or_else(|| bad("не число"))?;
                    let d = d.normalize();
                    let m = POWERS.get(KEPT.wrapping_sub(d.scale() as usize)).and_then(|p| d.mantissa().checked_mul(*p)).ok_or_else(|| bad("слишком длинное число"))?;
                    wide.insert((i, n), m);
                    (0, 0)
                } });
            }
            n += 1;
        }
        Ok(())
    })();
    for (d, (dict, ..)) in dims.iter().zip(codes.iter_mut()) { dicts.insert(d.to_string(), std::mem::take(dict)); }
    done?;
    if first { (p.rows, p.period, p.kind) = (n, period.into(), kind.into()) }
    if n != p.rows { return Err(bad("части колонок не сошлись")) }
    for (d, (_, v, _)) in dims.iter().zip(codes) { p.dims.insert(d.to_string(), v.into()); }
    for (i, (name, v)) in sums.iter().zip(nums).enumerate() {
        let top = v.iter().map(|x| x.1 as usize).max().unwrap_or(0);
        let plain = if wide.keys().any(|k| k.0 == i) { None } else { v.iter().map(|x| x.0.checked_mul(POWERS[top - x.1 as usize] as i64)).collect::<Option<Vec<i64>>>() };
        p.sums.insert(name.to_string(), Arc::new(match plain { Some(v) => Sums::Short(v, top), None => Sums::Wide(v.iter().enumerate().map(|(k, x)| wide.get(&(i, k)).copied().unwrap_or(x.0 as i128 * POWERS[KEPT - x.1 as usize])).collect()) }));
    }
    Ok(())
}

/// Reads many months at once, each thread by its own connection. A month that did not work out, or was changed meanwhile, stays as it was.
fn side_by_side(base: &str, s: &Spec, dicts: &mut HashMap<String, Dict>, parts: Vec<Part>) -> Vec<Part> {
    let new = |p: &Part| s.dims.iter().filter(|d| !p.dims.contains_key(*d)).cloned().collect::<Vec<_>>();
    let lacks = |p: &Part| p.version != 0 && (!new(p).is_empty() || s.sums.iter().any(|x| !p.sums.contains_key(x)) || s.dims.is_empty() && s.sums.is_empty() && p.rows == 0);
    let todo: Vec<usize> = (0..parts.len()).filter(|k| lacks(&parts[*k])).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4).min(todo.len() / 2);
    if threads < 2 || base.starts_with(':') { return parts }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || -> rusqlite::Result<(Vec<(usize, Part)>, HashMap<String, Dict>)> {
        use rusqlite::OpenFlags as F;
        let c = Connection::open_with_flags(base, F::SQLITE_OPEN_READ_ONLY | F::SQLITE_OPEN_NO_MUTEX)?;
        let (mut out, mut own) = (vec![], HashMap::new());
        while let Some(k) = todo.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let mut p = parts[*k].clone();
            // the version and the records are of one moment
            let t = c.unchecked_transaction()?;
            let v: i64 = t.query_row(&format!("SELECT \"Версия\" FROM \"{VERSIONS}\" WHERE \"Таблица\" = ?1 AND \"Месяц\" = ?2"), params![s.table, p.start], |r| r.get(0))?;
            if v != p.version { continue }
            load(&t, s, &mut own, &mut p)?;
            out.push((*k, p));
        }
        Ok((out, own))
    };
    let done: Vec<_> = std::thread::scope(|x| (0..threads).map(|_| x.spawn(work)).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()?.ok()).collect());
    let mut all = parts.clone();
    for (got, own) in done {
        // each thread has numbered the values in its own way
        let codes: HashMap<String, Vec<u32>> = own.into_iter().map(|(name, d)| { let to = dicts.entry(name.clone()).or_default(); (name, d.all.into_iter().map(|k| to.code(k)).collect()) }).collect();
        for (k, mut p) in got {
            for name in new(&parts[k]) {
                if let (Some(v), Some(to)) = (p.dims.get_mut(&name).map(Arc::make_mut), codes.get(&name)) { for x in v { *x = to[*x as usize] } }
            }
            all[k] = p;
        }
    }
    all
}

/// Groups of records: the least period, the kind, the codes of the dimensions, the sums.
#[derive(Default)]
struct Groups { period: Vec<i64>, kind: Vec<u8>, dims: Vec<Vec<Value>>, codes: Vec<u32>, sums: Vec<i128> }

fn groups(c: &Connection, base: &str, s: &Spec) -> rusqlite::Result<Groups> {
    READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let first = if s.from == i64::MIN { i64::MIN } else { crate::value::trunc(s.from, crate::totals::MONTH).unwrap_or(s.from) };
    let months: Vec<(i64, i64)> = c.prepare_cached(&format!("SELECT \"Месяц\", \"Версия\" FROM \"{VERSIONS}\" WHERE \"Таблица\" = ?1 AND \"Месяц\" >= ?2 AND \"Месяц\" < ?3 ORDER BY 1"))?.query_map(params![s.table, first, s.to], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let name = format!("{base}\0{}", s.table);
    let shared = store(&name);
    let (mut parts, mut sizes, mut fits) = (vec![], vec![], vec![]);
    {
        let mut st = guard(&shared);
        let Store { dicts, parts: have, .. } = &mut *st;
        let ready: Vec<Part> = months.iter().map(|(m, v)| have.get(m).filter(|p| p.version == *v).cloned().unwrap_or(Part { version: *v, start: *m, ..Part::default() })).collect();
        // changes of an unfinished transaction are seen by its own connection only
        let ready = if c.is_autocommit() { side_by_side(base, s, dicts, ready) } else { ready };
        for ((m, _), mut p) in months.iter().zip(ready) {
            load(c, s, dicts, &mut p)?;
            have.insert(*m, p.clone());
            parts.push(p);
        }
        for d in &s.dims { sizes.push(dicts.get(d).map_or(1, |d| d.all.len().max(1))) }
        for (d, v) in &s.only {
            let mut ok = vec![false; sizes[*d]];
            if let Some(x) = dicts.get(&s.dims[*d]) { for k in v { if let Some(n) = x.of.get(k) { ok[*n as usize] = true } } }
            fits.push((*d, ok));
        }
    }
    let out = sum(s, &parts, &sizes, &fits)?;
    let mut g = out;
    {
        let st = guard(&shared);
        g.dims = s.dims.iter().map(|d| st.dicts.get(d).map_or(vec![], |d| d.all.iter().map(Key::value).collect())).collect();
    }
    drop(parts);
    trim(&name);
    Ok(g)
}
/// The heart of it: one pass over the columns.
fn sum(s: &Spec, parts: &[Part], sizes: &[usize], fits: &[(usize, Vec<bool>)]) -> rusqlite::Result<Groups> {
    let low = if s.from == i64::MIN { parts.first().map_or(0, |p| p.start) } else { s.from };
    // the number of a stretch of time
    let base = crate::value::trunc(low, crate::totals::MONTH).unwrap_or(low);
    let stretches = match s.grain { None => 1, Some(MONTHLY) => parts.len().max(1), Some(g) => parts.last().map_or(1, |p| ((next_month(p.start) - base) / g + 1).max(1) as usize) };
    let all = sizes.iter().try_fold(4 * stretches as u128, |a, n| a.checked_mul(*n as u128)).ok_or_else(|| bad("слишком много измерений"))?;
    let rows: usize = parts.iter().map(|p| p.rows).sum();
    // a table of all groups there can be, when it is not much larger than what is read
    let mut dense = if all <= (rows as u128 * 2).clamp(1 << 16, 1 << 24) { vec![u32::MAX; all as usize] } else { vec![] };
    let mut sparse: Map<u128, u32> = Map::default();
    let (nd, ns) = (s.dims.len(), s.sums.len());
    let mut g = Groups::default();
    for (at, p) in parts.iter().enumerate() {
        let dims: Vec<&Arc<Vec<u32>>> = s.dims.iter().map(|d| &p.dims[d]).collect();
        let sums: Vec<&Arc<Sums>> = s.sums.iter().map(|d| &p.sums[d]).collect();
        // records go by their period
        let edge = |x: i64| p.period.partition_point(|d| p.start + (*d as i64) < x);
        let mut slots = vec![];
        let (a, b) = (edge(s.from), edge(s.to));
        slots.reserve(b.saturating_sub(a));
        for k in a..b {
            if fits.iter().any(|(d, ok)| !ok[dims[*d][k] as usize]) { slots.push(u32::MAX); continue }
            let t = p.start + p.period[k] as i64;
            let early = t < s.cut;
            let stretch = if early { 0 } else { match s.grain { None => 0, Some(MONTHLY) => at, Some(g) => ((t - base) / g) as usize } };
            let head = 4 * stretch + 2 * early as usize + p.kind[k] as usize;
            let slot = if dense.is_empty() {
                let mut key = head as u128;
                for (d, n) in dims.iter().zip(sizes) { key = key * *n as u128 + d[k] as u128 }
                sparse.entry(key).or_insert(u32::MAX)
            } else {
                let mut key = head;
                for (d, n) in dims.iter().zip(sizes) { key = key * n + d[k] as usize }
                &mut dense[key]
            };
            if *slot == u32::MAX {
                *slot = g.period.len() as u32;
                g.period.push(t);
                g.kind.push(p.kind[k]);
                g.codes.extend(dims.iter().map(|d| d[k]));
                g.sums.extend(std::iter::repeat_n(0, ns));
            }
            slots.push(*slot);
        }
        for (i, v) in sums.iter().enumerate() {
            let over = || bad("переполнение суммы");
            match &***v {
                Sums::Short(v, digits) => { let up = POWERS[KEPT - digits]; for (n, slot) in v[a..b].iter().zip(&slots) { if *slot != u32::MAX { let x = &mut g.sums[*slot as usize * ns + i]; *x = x.checked_add(*n as i128 * up).ok_or_else(over)? } } }
                Sums::Wide(v) => for (n, slot) in v[a..b].iter().zip(&slots) { if *slot != u32::MAX { let x = &mut g.sums[*slot as usize * ns + i]; *x = x.checked_add(*n).ok_or_else(over)? } },
            }
        }
    }
    debug_assert_eq!(g.codes.len(), g.period.len() * nd);
    Ok(g)
}

const MODULE: &CStr = c"registr_columns";
/// Makes `registr_columns` known to a connection. `base`: the file, so that connections to it share the copy.
pub fn register(c: &Connection, base: &str) -> rusqlite::Result<()> {
    const M: Module<Table> = Module::eponymous_only_module();
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    // a base in memory belongs to its connection
    let own = std::fs::canonicalize(base).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| format!(":{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    c.create_module(MODULE, &M, Some(own))
}
#[repr(C)]
struct Table { base: ffi::sqlite3_vtab, db: *mut ffi::sqlite3, name: String }
unsafe impl<'v> VTab<'v> for Table {
    type Aux = String;
    type Cursor = Cursor<'v>;
    fn connect(db: &mut VTabConnection, aux: Option<&String>, _: &[u8], _: &[u8], _: &[u8], _: &[&[u8]]) -> rusqlite::Result<(Cow<'static, CStr>, Self)> {
        db.config(VTabConfig::DirectOnly)?;
        static SQL: LazyLock<std::ffi::CString> = LazyLock::new(|| std::ffi::CString::new(format!("CREATE TABLE x({}, spec hidden)", (0..WIDE).map(|i| format!("c{i}")).collect::<Vec<_>>().join(", "))).unwrap_or_default());
        // SAFETY: the connection owns this table and outlives it
        Ok((Cow::Borrowed(SQL.as_c_str()), Table { base: ffi::sqlite3_vtab::default(), db: unsafe { db.handle() }, name: aux.cloned().unwrap_or_default() }))
    }
    fn best_index(&self, info: &mut IndexInfo) -> rusqlite::Result<bool> {
        let at = info.constraints().position(|c| c.column() == WIDE as c_int && c.is_usable() && c.operator() == IndexConstraintOp::SQLITE_INDEX_CONSTRAINT_EQ);
        let Some(at) = at else { return Ok(false) };
        let mut u = info.constraint_usage(at);
        u.set_argv_index(1);
        u.set_omit(true);
        info.set_estimated_cost(10_000.0);
        info.set_estimated_rows(5_000);
        Ok(true)
    }
    fn open(&'v mut self) -> rusqlite::Result<Cursor<'v>> { Ok(Cursor { base: ffi::sqlite3_vtab_cursor::default(), table: self, g: Groups::default(), at: 0, balance: false, nd: 0, ns: 0 }) }
}
#[repr(C)]
struct Cursor<'v> { base: ffi::sqlite3_vtab_cursor, table: &'v Table, g: Groups, at: usize, balance: bool, nd: usize, ns: usize }
unsafe impl VTabCursor for Cursor<'_> {
    fn filter(&mut self, _: c_int, _: Option<&str>, args: &Filters<'_>) -> rusqlite::Result<()> {
        let s = Spec::read(&args.get::<String>(0)?).ok_or_else(|| bad("неверное описание колонок"))?;
        // SAFETY: the connection is open while its statement runs; this wrapper does not close it
        let c = unsafe { Connection::from_handle(self.table.db)? };
        self.g = groups(&c, &self.table.name, &s)?;
        (self.at, self.balance, self.nd, self.ns) = (0, s.balance, s.dims.len(), s.sums.len());
        Ok(())
    }
    fn next(&mut self) -> rusqlite::Result<()> { self.at += 1; Ok(()) }
    fn eof(&self) -> bool { self.at >= self.g.period.len() }
    fn column(&self, ctx: &mut Context, i: c_int) -> rusqlite::Result<()> {
        let i = i as usize;
        match i {
            0 => ctx.set_result(self.g.period[self.at]),
            1 if self.balance => ctx.set_result(if self.g.kind[self.at] == 0 { "0" } else { "1" }),
            _ if i >= 2 && i < 2 + self.nd => ctx.set_result(&self.g.dims[i - 2][self.g.codes[self.at * self.nd + i - 2] as usize]),
            _ if i >= 2 + self.nd && i < 2 + self.nd + self.ns => ctx.set_result(crate::db::num_sql(crate::db::scaled(self.g.sums[self.at * self.ns + i - 2 - self.nd])?)),
            _ => ctx.set_result(rusqlite::types::Null),
        }
    }
    fn rowid(&self) -> rusqlite::Result<i64> { Ok(self.at as i64) }
}
