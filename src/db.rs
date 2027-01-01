//! Storage: SQLite, or PostgreSQL with the feature `postgres`. The runtime writes one dialect of SQL, that of SQLite;
//! `pg.rs` rewrites it. In SQLite numbers are exact decimals kept as text (collation and functions `dec_*`). A reference
//! is 32 bytes: uuid of the metadata object + id, so composite reference types need one column. A field of several storage
//! types is a blob: a reference as it is, nothing for Неопределено, else a letter of the type and the value as text.
use crate::journal::End;
use crate::meta::{Config, Field, Kind, Ty};
use crate::value::{self, Value};
use rusqlite::functions::{Aggregate, Context, FunctionFlags};
use rusqlite::types::{ToSqlOutput, Value as Lite, ValueRef};
use rusqlite::{params_from_iter, Connection, OpenFlags};
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub type R<T> = Result<T, String>;
/// `database is locked`: what SQLite says when another program holds its transaction for too long.
pub fn e<E: std::fmt::Display>(x: E) -> String { let t = x.to_string(); if t.contains("database is locked") { BUSY.into() } else { format!("СУБД: {t}") } }
/// Others hold what is needed, longer than one waits.
pub const BUSY: &str = "Конфликт блокировок при выполнении транзакции: данные заняты другим пользователем, время ожидания истекло. Повторите попытку";
pub const CROSS: &str = "Конфликт блокировок при выполнении транзакции: взаимная блокировка с другим пользователем. Повторите попытку";

pub fn num_sql(n: Decimal) -> String { if n.is_zero() { "0".into() } else { n.normalize().to_string() } }
pub fn ref_blob(cfg: &Config, m: usize, id: &[u8; 16]) -> Vec<u8> { [cfg.objects[m].uuid, *id].concat() }
/// A value on its way to the database or back.
#[derive(Clone, Debug, PartialEq)]
pub enum Sql { Null, Bool(bool), Int(i64), Num(Decimal), Text(String), Blob(Vec<u8>) }
impl rusqlite::ToSql for Sql {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            Sql::Null => ToSqlOutput::Owned(Lite::Null),
            Sql::Bool(b) => (*b as i64).into(),
            Sql::Int(i) => (*i).into(),
            Sql::Num(n) => num_sql(*n).into(),
            Sql::Text(s) => ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes())),
            Sql::Blob(b) => ToSqlOutput::Borrowed(ValueRef::Blob(b)),
        })
    }
}
enum Conn {
    Lite(Connection),
    #[cfg(feature = "postgres")]
    Pg(Box<crate::pg::Pg>),
}
/// Whose work it is: the number of the last order and that of this one.
type Order = (Arc<AtomicU64>, u64);
/// `Lost`: the database has cancelled the whole transaction itself, and something may have been written past it.
#[derive(Clone, Copy, Default, PartialEq)]
enum Cover { #[default] No, Whole, Lost }
pub struct Db { conn: Conn, in_tx: Cell<bool>, /** Queries give no rows, only the types of their columns. */ pub(crate) dry: Cell<bool>, /** Nothing is written: only temporary tables of queries are. */ pub(crate) still: Cell<bool>, /** Queries are not run but kept here, for another connection to run. */ pub(crate) caught: std::cell::RefCell<Option<Vec<(String, Vec<Sql>)>>>, /** Registers are read without their totals. */ pub plain: Cell<bool>, /** Whether reports read the copy by columns: `None`, when it is worth it. */ pub columns: Cell<Option<bool>>, /** Whether searches use an index: `None`, in large tables. */ pub find: Cell<Option<bool>>, pub(crate) path: String, /** Nothing may be written. */ pub(crate) look_only: bool, /** Work of other threads for this base ends with it. */ pub(crate) alive: Arc<()>, order: RefCell<Option<Order>>, cut: Cell<bool>, /** What this transaction has locked. */ pub(crate) kept: RefCell<Vec<crate::locks::Kept>>, /** The journal waits for the end of this transaction; how many of its events there are. */ pub(crate) watch: RefCell<Option<crate::journal::Watch>>, pub(crate) told: Cell<u32>, /** A transaction around all others: `cover`. */ cover: Cell<Cover> }
/// Stops the statement that runs now; may be kept by another thread.
pub enum Stopper {
    Lite(rusqlite::InterruptHandle),
    #[cfg(feature = "postgres")]
    Pg(postgres::CancelToken, crate::pg_tls::Tls),
}
impl Stopper {
    pub fn stop(&self) {
        match self {
            Stopper::Lite(h) => h.interrupt(),
            #[cfg(feature = "postgres")]
            Stopper::Pg(t, tls) => { let _ = t.cancel_query(tls.clone()); }
        }
    }
}
const CUT: &str = "Прервано";
/// Whether an error says that the work was stopped.
pub(crate) fn stopped(x: &str) -> bool { x == CUT || x.contains("interrupted") || x.contains("canceling statement") }
impl Db {
    /// Bytes that the data take.
    pub(crate) fn size(&self) -> R<i64> {
        let q = if self.is_pg() { "SELECT pg_database_size(current_database())" } else { "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()" };
        Ok(self.rows(q, &[])?.first().map_or(0, |r| if let Sql::Int(n) = r[0] { n } else { 0 }))
    }
    /// A file of SQLite, `:memory:`, or an address `postgres://…`.
    pub fn open(path: &str) -> R<Db> {
        let conn = if path.starts_with("postgres://") || path.starts_with("postgresql://") {
            #[cfg(feature = "postgres")]
            { Conn::Pg(Box::new(crate::pg::Pg::open(path)?)) }
            #[cfg(not(feature = "postgres"))]
            { return Err("эта сборка не поддерживает PostgreSQL: нужна сборка с --features postgres".into()) }
        } else { let c = open(path, false)?; crate::columns::register(&c, path).map_err(e)?; Conn::Lite(c) };
        Ok(Self::over(conn, path, false))
    }
    /// A file of SQLite that nothing is written into, not even that it was opened.
    pub fn look(path: &str) -> R<Db> { Ok(Self::over(Conn::Lite(open(path, true)?), path, true)) }
    fn over(conn: Conn, path: &str, look_only: bool) -> Db {
        Db { conn, in_tx: Cell::new(false), dry: Cell::new(false), still: Cell::new(false), caught: Default::default(), plain: Cell::new(std::env::var_os("REGISTR_NO_TOTALS").is_some()), columns: Cell::new(std::env::var("REGISTR_COLUMNS").ok().map(|x| x != "0")), find: Cell::new(std::env::var("REGISTR_FIND").ok().map(|x| x != "0")), path: path.into(), look_only, alive: Default::default(), order: RefCell::new(None), cut: Cell::new(false), kept: Default::default(), watch: Default::default(), told: Cell::new(0), cover: Default::default() }
    }
    pub fn stopper(&self) -> Stopper {
        match &self.conn {
            Conn::Lite(c) => Stopper::Lite(c.get_interrupt_handle()),
            #[cfg(feature = "postgres")]
            Conn::Pg(c) => { let (t, tls) = c.token(); Stopper::Pg(t, tls) }
        }
    }
    /// Work goes on while the counter has this number.
    pub fn until(&self, o: Option<Order>) { *self.order.borrow_mut() = o; self.cut.set(false) }
    pub fn go_on(&self) -> R<()> { match &*self.order.borrow() { Some((c, n)) if c.load(Ordering::Relaxed) != *n => { self.cut.set(true); Err(CUT.into()) } _ => Ok(()) } }
    /// Whether the last error came from a stop.
    pub fn interrupted(&self) -> bool { self.cut.replace(false) }
    pub fn is_pg(&self) -> bool { !matches!(self.conn, Conn::Lite(_)) }
    /// The schema of temporary tables of queries. SQLite reads every prepared statement anew after a change in its own `temp`; a nameless base beside the main one lives as long and does not have that.
    pub(crate) fn temp(&self) -> &'static str { if self.is_pg() { "temp" } else { "work" } }
    /// An error when only reading is allowed and the statement writes.
    fn quiet(&self, sql: &str) -> R<()> {
        if !self.still.get() { return Ok(()) }
        let mut w = sql.split_whitespace();
        let ok = match w.next().unwrap_or("").to_ascii_uppercase().trim_end_matches(';') {
            "SELECT" | "BEGIN" | "COMMIT" | "ROLLBACK" | "SAVEPOINT" | "RELEASE" | "LOCK" | "SET" => true,
            // the first word that is none of the language is what it is about
            "CREATE" | "DROP" | "INSERT" => { let own = |x: &str| x.strip_prefix(self.temp()).is_some_and(|x| x.starts_with(".vt")); let mut temp = false; let n = w.find(|x| { temp |= *x == "TEMP"; !["TABLE", "TEMP", "IF", "NOT", "EXISTS", "UNIQUE", "INDEX", "INTO", "ON"].contains(x) }); n.is_some_and(|x| own(x) || temp && x.starts_with("vt")) }
            _ => false,
        };
        if ok { Ok(()) } else { Err("Запись запрещена: этот сеанс только читает".into()) }
    }
    pub fn batch(&self, sql: &str) -> R<()> {
        self.quiet(sql)?;
        let _watch = crate::profile::sql(sql);
        match &self.conn {
            Conn::Lite(c) => c.execute_batch(sql).map_err(e),
            #[cfg(feature = "postgres")]
            Conn::Pg(c) => c.batch(sql),
        }
    }
    /// Runs a statement with parameters `?1`, `?2`… and gives the number of its rows.
    pub fn run(&self, sql: &str, p: &[Sql]) -> R<u64> {
        self.quiet(sql)?;
        let _watch = crate::profile::sql(sql);
        match &self.conn {
            Conn::Lite(c) => c.prepare_cached(sql).map_err(e)?.execute(params_from_iter(p)).map(|n| n as u64).map_err(e),
            #[cfg(feature = "postgres")]
            Conn::Pg(c) => c.run(sql, p),
        }
    }
    pub fn rows(&self, sql: &str, p: &[Sql]) -> R<Vec<Vec<Sql>>> { let mut out = vec![]; self.each(sql, p, &mut |r| { out.push(r.iter_mut().map(|x| std::mem::replace(x, Sql::Null)).collect()); Ok(()) })?; Ok(out) }
    /// Whether a query is only wanted as it is, see `caught`.
    pub(crate) fn catch(&self, sql: &str, p: &[Sql]) -> bool { self.caught.borrow_mut().as_mut().map(|all| all.push((sql.into(), p.to_vec()))).is_some() }
    /// Gives every row to `f`, which may take what is in it; the place of a row serves the next one.
    pub fn each(&self, sql: &str, p: &[Sql], f: &mut dyn FnMut(&mut [Sql]) -> R<()>) -> R<()> {
        self.go_on()?;
        let r = self.read(sql, p, f);
        if let Err(x) = &r { if x.contains("interrupted") || x.contains("canceling statement") { self.cut.set(true) } }
        r
    }
    /// The same for very many rows: they never lie in memory all together. SQLite gives them so by itself.
    pub(crate) fn each_by_parts(&self, sql: &str, p: &[Sql], f: &mut dyn FnMut(&mut [Sql]) -> R<()>) -> R<()> {
        #[cfg(feature = "postgres")]
        if let Conn::Pg(c) = &self.conn {
            self.go_on()?;
            // a cursor lives in a transaction; its name is new each time, for a statement is remembered with its columns
            static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let name = format!("registr_rows_{}", N.fetch_add(1, Ordering::Relaxed));
            let mut work = || -> R<()> {
                c.run(&format!("DECLARE {name} NO SCROLL CURSOR FOR {sql}"), p)?;
                loop {
                    let part = c.rows(&format!("FETCH 5000 FROM {name}"), &[])?;
                    if part.is_empty() { return c.batch(&format!("CLOSE {name}")) }
                    for mut r in part { f(&mut r)? }
                    self.go_on()?;
                }
            };
            if self.in_tx() { return work() }
            self.begin()?;
            return match work() { Ok(()) => self.commit(), Err(x) => { let _ = self.rollback(); Err(x) } }
        }
        self.each(sql, p, f)
    }
    fn read(&self, sql: &str, p: &[Sql], f: &mut dyn FnMut(&mut [Sql]) -> R<()>) -> R<()> {
        let _watch = crate::profile::sql(sql);
        match &self.conn {
            Conn::Lite(c) => {
                let mut st = c.prepare_cached(sql).map_err(e)?;
                let mut row = vec![Sql::Null; st.column_count()];
                let mut rs = st.query(params_from_iter(p)).map_err(e)?;
                while let Some(r) = rs.next().map_err(e)? {
                    for (i, x) in row.iter_mut().enumerate() {
                        match (r.get_ref(i).map_err(e)?, x) {
                            (ValueRef::Null, x) => *x = Sql::Null,
                            (ValueRef::Integer(i), x) => *x = Sql::Int(i),
                            (ValueRef::Real(_), _) => return Err("неточное число в базе данных".into()),
                            (ValueRef::Text(t), Sql::Text(s)) => { s.clear(); s.push_str(std::str::from_utf8(t).map_err(e)?) }
                            (ValueRef::Text(t), x) => *x = Sql::Text(std::str::from_utf8(t).map_err(e)?.to_string()),
                            (ValueRef::Blob(b), Sql::Blob(v)) => { v.clear(); v.extend_from_slice(b) }
                            (ValueRef::Blob(b), x) => *x = Sql::Blob(b.to_vec()),
                        }
                    }
                    f(&mut row)?;
                }
                Ok(())
            }
            #[cfg(feature = "postgres")]
            Conn::Pg(c) => { for mut r in c.rows(sql, p)? { f(&mut r)? } Ok(()) }
        }
    }
    /// From now to `uncover` nothing stays in the base: transactions of modules live as savepoints inside of one that is always cancelled. They look to modules as they always do.
    pub(crate) fn cover(&self) -> R<()> { self.begin()?; self.in_tx.set(false); self.cover.set(Cover::Whole); Ok(()) }
    /// `false`: the cover was lost on the way, the base may have changed.
    pub(crate) fn uncover(&self) -> R<bool> {
        if self.in_tx() { let _ = self.rollback(); }
        self.look_at_cover();
        let whole = self.cover.replace(Cover::No) == Cover::Whole;
        if whole { self.rollback()? }
        Ok(whole)
    }
    fn look_at_cover(&self) {
        let gone = match &self.conn { Conn::Lite(c) => c.is_autocommit(), #[cfg(feature = "postgres")] Conn::Pg(_) => false };
        if gone && self.cover.get() == Cover::Whole { self.cover.set(Cover::Lost) }
    }
    pub(crate) fn covered(&self) -> bool { self.cover.get() != Cover::No }
    /// Another connection cannot write now: a transaction of modules is open, or the one around them.
    pub(crate) fn alone(&self) -> bool { self.in_tx() || self.covered() }
    pub fn begin(&self) -> R<()> { if self.covered() { self.look_at_cover() } self.batch(if self.covered() { "SAVEPOINT cover" } else if self.is_pg() { "BEGIN" } else { "BEGIN IMMEDIATE" })?; self.kept.borrow_mut().clear(); self.told.set(0); self.in_tx.set(true); Ok(()) }
    pub fn commit(&self) -> R<()> {
        // PostgreSQL answers COMMIT of a failed transaction with a quiet rollback: ask first
        if self.is_pg() { if let Err(x) = self.batch("SELECT 1") { self.rollback()?; return Err(x); } }
        let r = self.batch(if self.covered() { "RELEASE cover" } else { "COMMIT" });
        if r.is_err() { self.rollback()?; }
        self.in_tx.set(false);
        self.kept.borrow_mut().clear();
        if r.is_ok() { self.ended(End::Kept) }
        r
    }
    fn ended(&self, how: End) { let w = self.watch.borrow_mut().take(); if let Some(mut w) = w { w.tell(how, self.told.get()) } }
    pub fn rollback(&self) -> R<()> { self.in_tx.set(false); self.kept.borrow_mut().clear(); let r = self.batch(if self.covered() { "ROLLBACK TO cover; RELEASE cover" } else { "ROLLBACK" }); self.ended(End::Gone); r }
    /// All or nothing: an error takes back what the closure wrote.
    pub fn atomic<T, X: From<String>>(&self, f: impl FnOnce() -> Result<T, X>) -> Result<T, X> {
        let own = !self.in_tx.get();
        if own { self.begin()?; } else { self.batch("SAVEPOINT w")?; }
        let (kept, told) = (self.kept.borrow().len(), self.told.get());
        match f() {
            Ok(v) => { if own { self.commit()? } else { self.batch("RELEASE w")? } Ok(v) }
            Err(x) => { if own { if self.in_tx.get() { self.rollback()? } } else { self.kept.borrow_mut().truncate(kept); if self.told.get() > told { if let Some(w) = &mut *self.watch.borrow_mut() { w.tell(End::Back(told), 0) } } self.batch("ROLLBACK TO w; RELEASE w")? } Err(x) }
        }
    }
    pub(crate) fn in_tx(&self) -> bool { self.in_tx.get() }
    /// How long to wait for the locks of others.
    pub fn wait(&self, ms: u32) -> R<()> {
        match &self.conn {
            Conn::Lite(c) => c.busy_timeout(std::time::Duration::from_millis(ms.into())).map_err(e),
            #[cfg(feature = "postgres")]
            Conn::Pg(c) => c.batch(&format!("SET lock_timeout = {ms}")),
        }
    }
    /// The name of a table or a column as the database keeps it.
    pub(crate) fn name(&self, n: &str) -> String {
        #[cfg(feature = "postgres")]
        if self.is_pg() { return crate::pg::short(n); }
        n.to_string()
    }
    /// The next number after what `last` finds and what other transactions have taken but not written yet; they do not wait for this one. `None`: lock the tables
    /// and count. The first few numbers are taken one by one, then many at once: a transaction may not have thousands of locks.
    pub(crate) fn next_number(&self, tables: &[String], more: &str, last: impl FnOnce() -> String) -> R<Option<u128>> {
        #[cfg(feature = "postgres")]
        if self.is_pg() {
            use crate::locks::{Kept, What};
            // who wants a table whole waits for those who add to it
            for t in tables { self.lock_shared(t)?; }
            let series = format!("{} {more}", tables.join(" "));
            let mine: Vec<u64> = self.kept.borrow().iter().filter(|k| k.table == series).filter_map(|k| if let What::Number(n) = k.what { Some(n) } else { None }).collect();
            let own = mine.iter().copied().max().unwrap_or(0);
            let block = if mine.len() < 10 { 1 } else { 100 };
            let r = self.rows("SELECT number_take(?1, ?2, ?3, ?4)", &[Sql::Text(series.clone()), Sql::Text(crate::pg::plain(&last())), Sql::Int(own as i64), Sql::Int(block)])?;
            let Some(Sql::Num(n)) = r.first().and_then(|r| r.first()) else { return Ok(None) };
            let n: u64 = n.trunc().try_into().map_err(e)?;
            if n > own { self.kept.borrow_mut().push(Kept { table: series, what: What::Number(n + block as u64 - 1), hard: true, given: false }); }
            return Ok(Some(n.into()));
        }
        let _ = (tables, more, last);
        Ok(None)
    }
    /// Others wait here until this transaction ends. In SQLite there is one writer already.
    pub fn lock(&self, name: &str) -> R<()> {
        if self.is_pg() { self.rows("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ' ' || ?1, 0)) IS NULL", &[Sql::Text(name.into())])?; }
        Ok(())
    }
    /// The same against `lock` only: such locks do not hinder each other.
    pub fn lock_shared(&self, name: &str) -> R<()> {
        if self.is_pg() { self.rows("SELECT pg_advisory_xact_lock_shared(hashtextextended(current_schema() || ' ' || ?1, 0)) IS NULL", &[Sql::Text(name.into())])?; }
        Ok(())
    }
}
pub fn to_sql(cfg: &Config, v: &Value) -> R<Sql> {
    Ok(match v {
        Value::Undefined => Sql::Blob(vec![]),
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Bool(*b),
        Value::Num(n) => Sql::Num(*n),
        Value::Str(s) => Sql::Text(s.to_string()),
        Value::Date(d) => Sql::Int(*d),
        Value::Ref(m, id) => Sql::Blob(ref_blob(cfg, *m, id)),
        Value::Sys(t, n) if crate::builtins::enum_index(t, n).is_some() => Sql::Num(crate::builtins::enum_index(t, n).unwrap_or(0).into()),
        Value::Sys(t, n) if &**t == "УникальныйИдентификатор" => Sql::Blob(mark('I', &n.to_lowercase())),
        Value::Type(t) => Sql::Blob(mark('Y', &type_code(cfg, t).ok_or_else(|| format!("Тип «{t}» нельзя передать в базу данных"))?)),
        v => return Err(format!("Значение «{}» типа «{}» нельзя передать в базу данных", v.text(), if let Value::Obj(o) = v { o.type_name() } else if let Value::Sys(k, _) = v { k } else { "Неопределено" })),
    })
}
/// The value as a field of type `ty` keeps it.
pub fn store(cfg: &Config, ty: &Ty, v: &Value) -> R<Sql> {
    if !ty.mixed() { return to_sql(cfg, v); }
    if let Value::Obj(o) = v { if let crate::objects::Obj::Store(b) = &**o { return Ok(Sql::Blob(mark_bytes(b))); } }
    if let Value::Obj(o) = v { if let crate::objects::Obj::Types(t) = &**o { return Ok(Sql::Blob(mark('T', &types_text(cfg, t)))); } }
    Ok(match to_sql(cfg, v)? {
        Sql::Bool(b) => Sql::Blob(mark('B', if b { "1" } else { "0" })), Sql::Int(i) => Sql::Blob(mark('D', &i.to_string())),
        Sql::Num(n) => Sql::Blob(mark('N', &num_sql(n))), Sql::Text(s) => Sql::Blob(mark('S', &s)), x => x,
    })
}
/// A type of values as the function `type_code` gives it: a letter of `mark`, or the number of an object.
pub fn type_code(cfg: &Config, t: &str) -> Option<String> {
    Some(match t { "число" => "N".into(), "строка" => "S".into(), "дата" => "D".into(), "булево" => "B".into(), "неопределено" => "U".into(), "уникальныйидентификатор" => "I".into(), _ => { let (k, n) = t.split_once('.')?; let k = k.strip_suffix("ссылка").or_else(|| k.strip_suffix("ref")).unwrap_or(k); value::hex(&cfg.objects.iter().find(|o| o.low == n && (o.kind.ru().to_lowercase() == k || o.kind.tag().to_lowercase() == k))?.uuid) } })
}
/// A marked value is never 32 bytes long: that is a reference.
pub(crate) fn mark(c: char, s: &str) -> Vec<u8> {
    let mut b = format!("{c}{s}").into_bytes();
    if b.len() == 32 { b.push(0) }
    b
}
/// The bytes of `ХранилищеЗначения`; a zero at the end does no harm to them.
fn mark_bytes(b: &[u8]) -> Vec<u8> {
    let mut o = vec![b'V'];
    o.extend(b);
    if o.len() == 32 { o.push(0) }
    o
}
pub(crate) fn unmark(b: &[u8]) -> Option<(char, &str)> {
    if b.is_empty() || b.len() == 32 { return None; }
    Some((b[0] as char, std::str::from_utf8(if b.len() == 33 && b[32] == 0 { &b[1..32] } else { &b[1..] }).ok()?))
}
/// `ОписаниеТипов` as text, for the types of characteristics.
pub fn types_text(cfg: &Config, t: &Ty) -> String {
    let mut v = vec![];
    let f = t.fine.get();
    if let Some(n) = t.num { v.push(crate::typing::number_text(t, n)) }
    if let Some(n) = t.str { v.push(if f.fixed { format!("строка:{n}:1") } else { format!("строка:{n}") }) }
    if t.date { v.push(if f.part > 0 { format!("дата:{}", f.part) } else { "дата".into() }) }
    v.extend(f.others.iter().map(|o| format!("тип:{o}")));
    if t.boolean { v.push("булево".into()) }
    v.extend(t.refs.iter().map(|r| value::hex(&cfg.objects[*r].uuid)));
    v.join(",")
}
pub(crate) fn types_of(cfg: &Config, s: &str) -> Ty {
    let (mut t, mut f) = (Ty::default(), crate::typing::Fine::default());
    for x in s.split(',') {
        match x.split_once(':') {
            Some(("число", n)) => { let mut p = n.split(':'); t.num = p.next().and_then(|n| n.parse().ok()); f.digits = p.next().and_then(|n| n.parse().ok()).unwrap_or(0); f.positive = p.next() == Some("1") }
            Some(("строка", n)) => { let mut p = n.split(':'); t.str = p.next().and_then(|n| n.parse().ok()); f.fixed = p.next() == Some("1") }
            Some(("дата", n)) => { t.date = true; f.part = n.parse().unwrap_or(0) }
            Some(("тип", n)) => { t.any = true; f.others.push(n.into()) }
            _ => match x { "дата" => t.date = true, "булево" => t.boolean = true, x => t.refs.extend(crate::meta::uuid(x).and_then(|u| cfg.by_uuid.get(&u))) },
        }
    }
    t.fine = crate::typing::Exact::of(f);
    t
}
/// A row as the language sees it.
pub(crate) fn values<'a>(cfg: &Config, r: &[Sql], ty: impl Iterator<Item = &'a Ty>) -> R<Vec<Value>> {
    let mut out = Vec::with_capacity(r.len());
    for (v, t) in r.iter().zip(ty) { out.push(from_sql(cfg, v, t)?) }
    Ok(out)
}
pub fn from_sql(cfg: &Config, v: &Sql, ty: &Ty) -> R<Value> {
    Ok(match v {
        Sql::Null => Value::Null,
        Sql::Bool(b) => Value::Bool(*b),
        Sql::Num(n) => number(*n, ty),
        Sql::Int(i) if ty.boolean => Value::Bool(*i != 0),
        Sql::Int(i) if ty.date => Value::Date(*i),
        Sql::Int(i) => Value::int(*i),
        Sql::Text(s) => if ty.num.is_some() { number(s.parse().map_err(e)?, ty) } else { Value::str(s) },
        Sql::Blob(b) if b.is_empty() && ty.store => default(ty),
        Sql::Blob(b) if b.is_empty() => Value::Undefined,
        Sql::Blob(b) if b.len() == 32 => {
            let m = b[..16].try_into().ok().and_then(|u: [u8; 16]| cfg.by_uuid.get(&u)).ok_or("ссылка на объект, которого нет в конфигурации")?;
            Value::Ref(*m, b[16..].try_into().map_err(e)?)
        }
        Sql::Blob(b) if b[0] == b'V' => Value::obj(crate::objects::Obj::Store(std::rc::Rc::new(b[1..].to_vec()))),
        Sql::Blob(b) => match unmark(b).ok_or("неизвестное двоичное значение")? {
            ('N', s) => Value::Num(s.parse().map_err(e)?), ('S', s) => Value::str(s), ('D', s) => Value::Date(s.parse().map_err(e)?), ('B', s) => Value::Bool(s == "1"),
            ('T', s) => Value::obj(crate::objects::Obj::Types(types_of(cfg, s))),
            ('I', s) => Value::Sys("УникальныйИдентификатор".into(), s.into()),
            ('Y', s) => Value::Type(match s { "N" => "число".into(), "S" => "строка".into(), "D" => "дата".into(), "B" => "булево".into(), "U" => "неопределено".into(), "I" => "уникальныйидентификатор".into(), s => { let o = cfg.objects.iter().find(|o| value::hex(&o.uuid) == s).ok_or("тип объекта, которого нет в конфигурации")?; format!("{}ссылка.{}", o.kind.ru().to_lowercase(), o.low).into() } }),
            _ => return Err("неизвестное двоичное значение".into()),
        },
    })
}
fn number(n: Decimal, ty: &Ty) -> Value { ty.sys.and_then(|t| Some(Value::Sys(t.into(), crate::builtins::enum_at(t, n)?.into()))).unwrap_or(Value::Num(n.normalize())) }
pub fn default(ty: &Ty) -> Value {
    if ty.store { return Value::obj(crate::objects::Obj::Store(Default::default())); }
    if ty.count() == 0 && matches!(ty.fine.others(), [o] if o == "уникальныйидентификатор") { return value::uuid(&[0; 16]) }
    if ty.count() == 0 { if let [o] = ty.fine.others() {
        // a column of tables has a table in every row
        use crate::objects::Obj;
        match o.as_str() { "картинка" => return Value::obj(Obj::Picture(None)), "тип" => return Value::Type("неопределено".into()), "таблицазначений" => return Value::obj(Obj::Table(Default::default())), "деревозначений" => return Value::obj(crate::tree::new_tree(vec![])), "списокзначений" => return Value::obj(Obj::Choice(crate::form::choice_table())), "массив" => return Value::obj(Obj::Array(Default::default())), "структура" => return Value::obj(Obj::Struct(Default::default())), "соответствие" => return Value::obj(Obj::Map(Default::default())), _ => {} }
    } }
    if ty.any || ty.count() != 1 { return Value::Undefined; }
    if ty.num.is_some() { number(Decimal::ZERO, ty) } else if ty.str.is_some() { Value::str("") } else if ty.date { Value::Date(0) }
    else if ty.boolean { Value::Bool(false) } else { Value::Ref(ty.refs[0], [0; 16]) }
}
/// The value as the field keeps it: rounded, cut, or the default when the type does not fit.
pub fn fit(ty: &Ty, v: &Value) -> Value { if ty.any && matches!(v, Value::Undefined) { return default(ty) } let v = rough(ty, v); if ty.fine.0.is_some() { crate::typing::cut(ty, v) } else { v } }
fn rough(ty: &Ty, v: &Value) -> Value {
    if ty.store && !matches!(v, Value::Obj(o) if matches!(**o, crate::objects::Obj::Store(_))) { return default(ty); }
    if ty.any { return v.clone(); }
    match v {
        Value::Num(n) if ty.sys.is_some() => number(*n, ty),
        Value::Num(n) if ty.num.is_some() => Value::Num(value::round(*n, ty.num.unwrap_or(0) as i32)),
        Value::Str(s) if ty.str.is_some() => match ty.str { Some(l) if l > 0 && s.chars().count() > l as usize => Value::str(&s.chars().take(l as usize).collect::<String>()), _ => v.clone() },
        Value::Date(_) if ty.date => v.clone(),
        Value::Bool(_) if ty.boolean => v.clone(),
        Value::Ref(m, _) if ty.refs.contains(m) => v.clone(),
        Value::Sys(t, _) if ty.sys == Some(t) => v.clone(),
        Value::Str(s) if ty.date && matches!(s.len(), 8 | 14) => Value::Date(value::parse_date(s).unwrap_or(0)),
        Value::Str(s) if ty.num.is_some() => s.trim().replace(',', ".").parse().map_or(default(ty), |n| Value::Num(value::round(n, ty.num.unwrap_or(0) as i32))),
        Value::Num(_) | Value::Date(_) | Value::Bool(_) if ty.str.is_some() => Value::str(&v.text()),
        Value::Sys(t, n) if &**t == "УникальныйИдентификатор" && ty.str.is_some() => rough(ty, &Value::str(n)),
        _ => default(ty),
    }
}
/// SQL of a value of type `ty` as a mixed field keeps it.
pub fn mix(x: String, ty: &Ty) -> String {
    let f = if ty.mixed() { return x } else if ty.num.is_some() { "mix_n" } else if ty.str.is_some() { "mix_s" } else if ty.date { "mix_d" } else if ty.boolean { "mix_b" } else { return x };
    format!("{f}({x})")
}

pub(crate) fn dec(c: &Context, i: usize) -> rusqlite::Result<Option<Decimal>> { dec_of(c.get_raw(i)) }
fn dec_of(v: ValueRef) -> rusqlite::Result<Option<Decimal>> {
    match v {
        ValueRef::Null => Ok(None),
        ValueRef::Integer(n) => Ok(Some(n.into())),
        ValueRef::Text(t) => std::str::from_utf8(t).ok().and_then(|s| s.parse().ok()).map(Some).ok_or_else(|| user("не число")),
        _ => Err(user("не число")),
    }
}
pub(crate) fn user(s: &str) -> rusqlite::Error { rusqlite::Error::UserFunctionError(s.to_string().into()) }
/// A number as most of them are kept: up to 18 digits. The mantissa and the count of digits after the point.
pub(crate) fn short(t: &[u8]) -> Option<(i64, usize)> {
    let (neg, d) = match t { [b'-', d @ ..] => (true, d), d => (false, d) };
    if d.is_empty() || d.len() > 19 { return None; }
    let (mut n, mut point) = (0i64, None);
    for (i, c) in d.iter().enumerate() {
        match c { b'0'..=b'9' => n = n.checked_mul(10)?.checked_add((c - b'0') as i64)?, b'.' if point.is_none() => point = Some(i), _ => return None }
    }
    Some((if neg { -n } else { n }, point.map_or(0, |i| d.len() - 1 - i)))
}
/// The order of numbers kept as text.
fn order(a: &str, b: &str) -> std::cmp::Ordering {
    if a == b { return std::cmp::Ordering::Equal; }
    if let (Some(x), Some(y)) = (short(a.as_bytes()), short(b.as_bytes())) {
        let up = |x: (i64, usize), s: usize| x.0 as i128 * POWERS[s - x.1];
        let s = x.1.max(y.1);
        return up(x, s).cmp(&up(y, s));
    }
    match (a.parse::<Decimal>(), b.parse::<Decimal>()) { (Ok(x), Ok(y)) => x.cmp(&y), _ => a.cmp(b) }
}
pub(crate) const POWERS: [i128; 20] = { let mut p = [1; 20]; let mut i = 1; while i < 20 { p[i] = p[i - 1] * 10; i += 1 } p };
/// Digits after the point a sum keeps by itself; numbers with more of them go to `rest`.
pub(crate) const KEPT: usize = 10;
#[derive(Default)]
struct Total { sum: i128, rest: Decimal, n: i64 }
impl Total {
    fn add(&mut self, v: ValueRef, away: bool) -> rusqlite::Result<bool> {
        let over = || user("переполнение суммы");
        let quick = match v { ValueRef::Null => return Ok(false), ValueRef::Integer(n) => Some((n, 0)), ValueRef::Text(t) => short(t).filter(|x| x.1 <= KEPT), _ => None };
        match quick {
            Some((n, s)) => { let x = n as i128 * POWERS[KEPT - s]; self.sum = if away { self.sum.checked_sub(x) } else { self.sum.checked_add(x) }.ok_or_else(over)?; }
            None => { let d = dec_of(v)?.unwrap_or_default(); self.rest = if away { self.rest.checked_sub(d) } else { self.rest.checked_add(d) }.ok_or_else(over)?; }
        }
        Ok(true)
    }
    fn value(&self) -> rusqlite::Result<Decimal> {
        scaled(self.sum)?.checked_add(self.rest).ok_or_else(|| user("переполнение суммы"))
    }
}
/// A sum of `KEPT` digits after the point as a number.
pub(crate) fn scaled(mut n: i128) -> rusqlite::Result<Decimal> {
    let mut s = KEPT as u32;
    while s > 0 && n % 10 == 0 { n /= 10; s -= 1 }
    Decimal::try_from_i128_with_scale(n, s).map_err(|_| user("переполнение суммы"))
}
/// `dec_sum(n)`; `dec_avg(n)`; `dec_net(kind, n)`: a receipt (kind 0) is added, an expense taken away.
#[derive(Clone, Copy, PartialEq)]
enum Sum { All, Mean, Net }
impl Sum {
    fn take(self, c: &Context<'_>, a: &mut Total, back: bool) -> rusqlite::Result<()> {
        let (at, away) = if self == Sum::Net { (1, !matches!(c.get_raw(0), ValueRef::Text(b"0") | ValueRef::Integer(0))) } else { (0, false) };
        if a.add(c.get_raw(at), away != back)? { a.n += if back { -1 } else { 1 } }
        Ok(())
    }
    fn result(self, a: Option<&Total>) -> rusqlite::Result<Option<String>> {
        a.filter(|a| a.n > 0).map(|a| Ok(num_sql(if self == Sum::Mean { a.value()? / Decimal::from(a.n) } else { a.value()? }))).transpose()
    }
}
impl Aggregate<Total, Option<String>> for Sum {
    fn init(&self, _: &mut Context<'_>) -> rusqlite::Result<Total> { Ok(Total::default()) }
    fn step(&self, c: &mut Context<'_>, a: &mut Total) -> rusqlite::Result<()> { self.take(c, a, false) }
    fn finalize(&self, _: &mut Context<'_>, a: Option<Total>) -> rusqlite::Result<Option<String>> { self.result(a.as_ref()) }
}
impl rusqlite::functions::WindowAggregate<Total, Option<String>> for Sum {
    fn value(&self, a: Option<&mut Total>) -> rusqlite::Result<Option<String>> { self.result(a.as_deref()) }
    fn inverse(&self, c: &mut Context<'_>, a: &mut Total) -> rusqlite::Result<()> { self.take(c, a, true) }
}
/// `LIKE` without regard to case in any alphabet; SQLite's own knows only Latin.
fn like(p: &[char], s: &[char]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some(('%', p)) => (0..=s.len()).any(|i| like(p, &s[i..])),
        Some((c, p)) => s.split_first().is_some_and(|(x, s)| (*c == '_' || c == x) && like(p, s)),
    }
}
/// Small letters into `to`, without memory of its own for each row.
pub(crate) fn lower(s: &str, to: &mut String) {
    to.clear();
    for c in s.chars() {
        match c {
            '\0'..='\u{7f}' => to.push(c.to_ascii_lowercase()),
            'а'..='я' => to.push(c),
            'А'..='Я' => to.push(char::from_u32(c as u32 + 32).unwrap_or(c)),
            _ => to.extend(c.to_lowercase()),
        }
    }
}
/// A mask of `LIKE` made ready: most are a word with `%` around it.
enum Mask { Word { word: String, open: bool, close: bool }, Any(Vec<char>) }
impl Mask {
    fn new(p: &str) -> Mask {
        let mut m = String::new();
        lower(p, &mut m);
        let word = m.trim_matches('%');
        if word.is_empty() || word.contains(['%', '_']) { return Mask::Any(m.chars().collect()) }
        Mask::Word { word: word.into(), open: m.starts_with('%'), close: m.ends_with('%') }
    }
    fn fits(&self, s: &str) -> bool {
        thread_local!(static LOW: RefCell<String> = const { RefCell::new(String::new()) });
        LOW.with_borrow_mut(|b| {
            lower(s, b);
            match self {
                Mask::Word { word, open: true, close: true } => b.contains(word.as_str()),
                Mask::Word { word, open: false, close: true } => b.starts_with(word.as_str()),
                Mask::Word { word, open: true, close: false } => b.ends_with(word.as_str()),
                Mask::Word { word, .. } => b == word,
                Mask::Any(p) => like(p, &b.chars().collect::<Vec<_>>()),
            }
        })
    }
}
#[test]
fn masks() {
    for (p, s, want) in [("%ГАЙ%", "Болт и гайка", true), ("болт%", "БОЛТ и гайка", true), ("%болт", "Болт и гайка", false), ("болт", "Болт", true), ("болт", "Болты", false), ("%", "", true), ("", "", true), ("", "а", false), ("б_лт%", "Болты", true), ("%o%k%", "BOOK", true), ("%ё%", "ЁЛКА", true), ("%оʻ%", "Oʻzbek ОʻЗ", true), ("%%", "x", true)] {
        assert_eq!(Mask::new(p).fits(s), want, "{p} {s}");
    }
    for (a, b, o) in [("2", "10", -1), ("-2", "-10", 1), ("1.5", "1.50", 0), ("0.1", "0.09", 1), ("12345678901234567890", "3", 1), ("-0.5", "0", -1)] { assert_eq!(order(a, b) as i32, o, "{a} {b}") }
    assert_eq!((short(b"-12.50"), short(b""), short(b"1e5"), short(b"9223372036854775808")), (Some((-1250, 2)), None, None, None));
}
/// `ПОДОБНО` with sets of characters: `[абв]`, `[а-я]`, `[^0-9]`. The character `e` takes the meaning from the one after it. A bracket that is not closed is a character.
fn like_set(p: &[char], s: &[char], e: Option<char>) -> bool {
    let Some((c, rest)) = p.split_first() else { return s.is_empty() };
    let one = |x: char, rest: &[char]| s.first() == Some(&x) && like_set(rest, &s[1..], e);
    if Some(*c) == e { return match rest.split_first() { Some((x, rest)) => one(*x, rest), None => false } }
    match c {
        '%' => (0..=s.len()).any(|i| like_set(rest, &s[i..], e)),
        '_' => !s.is_empty() && like_set(rest, &s[1..], e),
        '[' => {
            let not = rest.first() == Some(&'^');
            let set = &rest[not as usize..];
            // a bracket right at the beginning belongs to the set
            let Some(n) = set.iter().skip(1).position(|c| *c == ']').map(|n| n + 1) else { return one('[', rest) };
            let Some(x) = s.first() else { return false };
            let (mut i, mut hit) = (0, false);
            while i < n { if i + 2 < n && set[i + 1] == '-' { hit |= crate::collate::is_between(*x, set[i], set[i + 2]); i += 3 } else { hit |= set[i] == *x; i += 1 } }
            hit != not && like_set(&set[n + 1..], &s[1..], e)
        }
        c => one(*c, rest),
    }
}
fn open(path: &str, look: bool) -> R<Connection> {
    let c = if look { Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) } else { Connection::open(path) }.map_err(e)?;
    // FULL: what a person has been told is posted stays posted when the power goes out; with NORMAL the last documents could be lost
    // opening writes, too, and among programs that post all the time one may wait long for its turn: 5 seconds of `rusqlite` were not enough
    c.busy_timeout(std::time::Duration::from_secs(20)).map_err(e)?;
    // 8000 pages, about 32 MB: with the usual thousand every twentieth document waited until the log had gone into the base
    if !look { c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=OFF; PRAGMA cache_size=-65536; PRAGMA wal_autocheckpoint=8000; ATTACH '' AS work;").map_err(e)?; }
    // posting one document takes about forty statements, and the usual sixteen places made each of them be read anew
    c.set_prepared_statement_cache_capacity(128);
    // the plan of a statement does not follow the values it is given: SQLite read those with a condition of a partial index anew at every run
    c.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true).map_err(e)?;
    c.create_collation("DEC", order).map_err(e)?;
    c.create_collation("WORDS", crate::collate::in_base).map_err(e)?;
    let f = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    type Fun = fn(Decimal, Decimal) -> Option<Decimal>;
    let two: [(&str, Fun); 4] = [("dec_add", |a, b| a.checked_add(b)), ("dec_sub", |a, b| a.checked_sub(b)), ("dec_mul", |a, b| a.checked_mul(b)), ("dec_div", value::quotient)];
    for (n, op) in two {
        // a division is not told to be the same each time: SQLite would count one of constants before `CASE` has checked for zero
        c.create_scalar_function(n, 2, if n == "dec_div" { FunctionFlags::SQLITE_UTF8 } else { f }, move |x| match (dec(x, 0)?, dec(x, 1)?) {
            (Some(a), Some(b)) => op(a, b).map(|d| Some(num_sql(d))).ok_or_else(|| user("деление на ноль или переполнение")),
            _ => Ok(None),
        }).map_err(e)?;
    }
    c.create_scalar_function("dec_cmp", 2, f, |x| Ok(match (dec(x, 0)?, dec(x, 1)?) { (Some(a), Some(b)) => Some(a.cmp(&b) as i64), _ => None })).map_err(e)?;
    c.create_scalar_function("dec_round", 2, f, |x| Ok(dec(x, 0)?.map(|d| num_sql(value::round(d, x.get::<i64>(1).unwrap_or(0) as i32))))).map_err(e)?;
    c.create_scalar_function("like", 2, f, |x| {
        if matches!(x.get_raw(0), ValueRef::Null) || matches!(x.get_raw(1), ValueRef::Null) { return Ok(None) }
        // the mask is the same for all rows
        let m = x.get_or_create_aux(0, |v| -> Result<Mask, rusqlite::types::FromSqlError> { Ok(Mask::new(v.as_str()?)) })?;
        let s = x.get_raw(1).as_str().map_err(|_| user("не строка"))?;
        Ok(Some(m.fits(s)))
    }).map_err(e)?;
    c.create_scalar_function("like_set", 3, f, |x| {
        let text = |i: usize| -> rusqlite::Result<Option<Vec<char>>> { Ok(x.get::<Option<String>>(i)?.map(|s| s.chars().collect())) };
        Ok(match (text(0)?, text(1)?, text(2)?) { (Some(p), Some(s), Some(e)) => Some(like_set(&p, &s, e.first().copied())), _ => None })
    }).map_err(e)?;
    // those of SQLite know only Latin letters
    c.create_scalar_function("upper", 1, f, |x| Ok(x.get::<Option<String>>(0)?.map(|s| s.to_uppercase()))).map_err(e)?;
    c.create_scalar_function("lower", 1, f, |x| Ok(x.get::<Option<String>>(0)?.map(|s| s.to_lowercase()))).map_err(e)?;
    c.create_scalar_function("date_trunc", 2, f, |x| {
        let p: String = x.get(1)?;
        x.get::<Option<i64>>(0)?.map(|d| value::trunc(d, &p).ok_or_else(|| user("вид периода"))).transpose()
    }).map_err(e)?;
    c.create_scalar_function("date_next", 2, f, |x| {
        let p: String = x.get(1)?;
        x.get::<Option<i64>>(0)?.map(|d| value::next_period(d, &p).ok_or_else(|| user("вид периода"))).transpose()
    }).map_err(e)?;
    c.create_scalar_function("date_part", 2, f, |x| {
        let p: String = x.get(1)?;
        Ok(x.get::<Option<i64>>(0)?.map(|d| value::date_part(d, &p).to_string()))
    }).map_err(e)?;
    c.create_scalar_function("date_add", 3, f, |x| {
        let p: String = x.get(1)?;
        Ok(match (x.get::<Option<i64>>(0)?, dec(x, 2)?) { (Some(d), Some(n)) => Some(rust_decimal::prelude::ToPrimitive::to_i64(&n).and_then(|n| value::date_add(d, &p, n)).ok_or_else(|| user("вид периода"))?), _ => None })
    }).map_err(e)?;
    c.create_scalar_function("date_diff", 3, f, |x| {
        let p: String = x.get(2)?;
        Ok(match (x.get::<Option<i64>>(0)?, x.get::<Option<i64>>(1)?) { (Some(a), Some(b)) => Some(value::date_diff(a, b, &p).ok_or_else(|| user("вид периода"))?.to_string()), _ => None })
    }).map_err(e)?;
    for (n, k) in [("mix_n", 'N'), ("mix_s", 'S'), ("mix_d", 'D'), ("mix_b", 'B')] {
        c.create_scalar_function(n, 1, f, move |x| Ok(match x.get_raw(0) {
            ValueRef::Null => None,
            ValueRef::Integer(i) => Some(mark(k, &i.to_string())),
            ValueRef::Text(t) => Some(mark(k, &if k == 'N' { std::str::from_utf8(t).ok().and_then(|s| s.parse().ok()).map(num_sql).ok_or_else(|| user("не число"))? } else { String::from_utf8_lossy(t).into_owned() })),
            _ => return Err(user("неверный тип значения")),
        })).map_err(e)?;
    }
    fn unmixed(x: &Context, k: char) -> rusqlite::Result<Option<String>> { Ok(x.get::<Option<Vec<u8>>>(0)?.and_then(|b| unmark(&b).filter(|u| u.0 == k).map(|u| u.1.to_string()))) }
    c.create_scalar_function("unmix_n", 1, f, |x| unmixed(x, 'N')).map_err(e)?;
    c.create_scalar_function("unmix_s", 1, f, |x| unmixed(x, 'S')).map_err(e)?;
    c.create_scalar_function("unmix_d", 1, f, |x| Ok(unmixed(x, 'D')?.and_then(|s| s.parse::<i64>().ok()))).map_err(e)?;
    c.create_scalar_function("unmix_b", 1, f, |x| Ok(unmixed(x, 'B')?.and_then(|s| s.parse::<i64>().ok()))).map_err(e)?;
    c.create_scalar_function("type_code", 1, f, |x| Ok(x.get::<Option<Vec<u8>>>(0)?.map(|b| mark('Y', &match b.len() { 0 => "U".to_string(), 32 => value::hex(b[..16].try_into().unwrap_or(&[0; 16])), _ => (b[0] as char).to_string() })))).map_err(e)?;
    crate::query::scalar::register(&c).map_err(e)?;
    c.create_window_function("dec_net", 2, f, Sum::Net).map_err(e)?;
    c.create_window_function("dec_sum", 1, f, Sum::All).map_err(e)?;
    c.create_aggregate_function("dec_avg", 1, f, Sum::Mean).map_err(e)?;
    Ok(c)
}

pub(crate) fn column(pg: bool, f: &Field) -> String { typed(pg, &f.name, &f.ty) }
pub(crate) fn typed(pg: bool, name: &str, ty: &Ty) -> String {
    let t = if ty.mixed() { if pg { "bytea" } else { "BLOB" } } else if pg { pg_type(ty) } else if ty.num.is_some() { "TEXT COLLATE DEC" } else if ty.str.is_some() { "TEXT COLLATE WORDS" } else if ty.date || ty.boolean { "INTEGER" } else { "BLOB" };
    format!("\"{name}\" {t}")
}
pub(crate) fn pg_type(ty: &Ty) -> &'static str {
    // the same order of texts as `WORDS` in SQLite, whatever the locale of the server
    if ty.num.is_some() { "numeric" } else if ty.str.is_some() { "text COLLATE registr_words" } else if ty.date { "bigint" } else if ty.boolean { "boolean" } else { "bytea" }
}
/// A column of every table of objects; no field of a configuration can have such a name.
pub(crate) const VERSION: &str = "#Версия";
/// Who made the last change: seconds, the computer, the user, with tabs between.
pub(crate) const AUTHOR: &str = "#Автор";
/// Makes the tables as the configuration has them. Data of what it has no more stay where they are.
pub fn migrate(c: &Db, cfg: &Config) -> R<()> {
    let plan = crate::shape::plan(c, cfg)?;
    migrate_by(c, cfg, plan)
}
/// The same, when what the configuration wants is known already. The lock is taken: `plan` has looked at the tables under it.
pub(crate) fn migrate_by(c: &Db, cfg: &Config, plan: crate::shape::Plan) -> R<()> {
    crate::shape::apply(c, cfg, &plan)?;
    let there = There::new(c)?;
    let mut sql = String::new();
    for m in &cfg.objects {
        if matches!(m.kind, Kind::Enum | Kind::Points | Kind::Report | Kind::Processor | Kind::Journal) { continue; }
        let t = m.table();
        let pk = if m.kind.stored() { "Ссылка" } else { "" };
        table(c, &there, &mut sql, &t, &m.fields, pk, cfg)?;
        if m.kind.stored() && !there.columns(c, &t)?.iter().any(|x| x == VERSION) { sql += &format!("ALTER TABLE \"{t}\" ADD COLUMN \"{VERSION}\" BIGINT NOT NULL DEFAULT 0;") }
        if m.kind.stored() && !there.columns(c, &t)?.iter().any(|x| x == AUTHOR) { sql += &format!("ALTER TABLE \"{t}\" ADD COLUMN \"{AUTHOR}\" TEXT;") }
        for s in &m.tabs {
            let mut f = vec![Field { title: String::new(), name: "Ссылка".into(), low: "ссылка".into(), ty: Ty::refs(vec![cfg.by_uuid[&m.uuid]]), role: crate::meta::Role::Std, required: false, side: "", flag: String::new(), index: false, rule: None }];
            f.extend(s.fields.iter().cloned());
            let t = format!("{t}_{}", s.name);
            table(c, &there, &mut sql, &t, &f, "", cfg)?;
            sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_i\" ON \"{t}\"(\"Ссылка\");");
            for x in s.fields.iter().filter(|x| x.index) { sql += &index(&t, &x.name) }
        }
        let has = |n: &str| m.fields.iter().any(|f| f.name == n);
        if has("Регистратор") { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_r\" ON \"{t}\"(\"Регистратор\");"); }
        if m.kind == Kind::Recalc && !m.fields.is_empty() { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_r\" ON \"{t}\"(\"ОбъектПерерасчета\");"); }
        if m.kind == Kind::Sequence { table(c, &there, &mut sql, &format!("{t}_Границы"), &m.fields, "", cfg)?; }
        if m.kind == Kind::Calc && has("ПериодДействия") {
            let f: Vec<Field> = m.fields.iter().filter(|f| matches!(f.name.as_str(), "Регистратор" | "НомерСтроки" | "ПериодДействияНачало" | "ПериодДействияКонец")).cloned().collect();
            table(c, &there, &mut sql, &format!("{t}_ФПД"), &f, "", cfg)?;
            sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_ФПД_r\" ON \"{t}_ФПД\"(\"Регистратор\");");
        }
        if has("Период") { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_p\" ON \"{t}\"(\"Период\");"); }
        if has("Код") { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_n\" ON \"{t}\"(\"Код\");"); }
        // numbers repeat in every period, and the next one is looked for within its own
        let numbered = has("Номер") && has("Дата");
        if numbered { sql += &format!("DROP INDEX IF EXISTS \"{t}_n\"; CREATE INDEX IF NOT EXISTS \"{t}_nd\" ON \"{t}\"(\"Номер\", \"Дата\");"); }
        if let Some(k) = numbered.then(|| period_key(c, m.number_period, "\"Дата\"")).flatten() { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_pn\" ON \"{t}\"({k}, \"Номер\");") }
        // documents are shown by their dates, and by numbers within one second
        if m.kind.stored() && has("Дата") { sql += &if has("Номер") { format!("DROP INDEX IF EXISTS \"{t}_Дата_x\"; CREATE INDEX IF NOT EXISTS \"{t}_dn\" ON \"{t}\"(\"Дата\", \"Номер\");") } else { index(&t, "Дата") }; }
        if m.kind.stored() { for n in ["Наименование", "Родитель", "Владелец"] { if has(n) { sql += &index(&t, n) } } }
        let dims: Vec<String> = m.fields.iter().filter(|f| f.role == crate::meta::Role::Dim).take(8).map(|f| format!("\"{}\"", f.name)).collect();
        if crate::slice::has_index(m) {
            sql += &format!("DROP INDEX IF EXISTS \"{t}_d\"; CREATE INDEX IF NOT EXISTS \"{t}_dp\" ON \"{t}\"({}, \"Период\");", dims.join(","));
        } else if !dims.is_empty() { sql += &format!("CREATE INDEX IF NOT EXISTS \"{t}_d\" ON \"{t}\"({});", dims.join(",")); }
        // the first dimension already leads that index
        let led = m.fields.iter().find(|f| f.role == crate::meta::Role::Dim).map(|f| &f.name);
        for f in m.fields.iter().filter(|f| f.index && Some(&f.name) != led) { sql += &index(&t, &f.name) }
    }
    // changes of the objects of exchange plans
    for (i, m) in cfg.objects.iter().enumerate() {
        let Some(f) = crate::exchange::changes_fields(cfg, i) else { continue };
        let t = crate::exchange::changes_table(m);
        table(c, &there, &mut sql, &t, &f, "", cfg)?;
        let key: Vec<String> = f.iter().filter(|x| x.name != "НомерСообщения").map(|x| format!("\"{}\"", x.name)).collect();
        sql += &format!("CREATE UNIQUE INDEX IF NOT EXISTS \"{t}_u\" ON \"{t}\"({});", key.join(","));
    }
    sql += crate::schedule::TABLES;
    sql += &crate::settings::table(c);
    sql += &crate::ext::table(c);
    sql += &crate::queue::tables(c, cfg, &|t| there.columns(c, t))?;
    sql += &crate::find::state(c);
    sql += &crate::live::state(c);
    if !c.is_pg() { sql += crate::columns::TABLE }
    // even `IF NOT EXISTS` waits for all who write into the table (PostgreSQL), and may cross with them: an index that is there is not named at all, nor one to be dropped that is not
    let have: std::collections::HashSet<String> = c.rows(if c.is_pg() { "SELECT indexname::text FROM pg_indexes WHERE schemaname = current_schema()" } else { "SELECT name FROM sqlite_master WHERE type = 'index'" }, &[])?.into_iter().flatten().filter_map(|v| if let Sql::Text(s) = v { Some(s) } else { None }).collect();
    let known = |s: &str, how: &str| s.split_once(how).and_then(|x| x.1.split_once('"')).map(|x| have.contains(&c.name(x.0)));
    let done = |s: &str| { let s = s.trim_start(); s.starts_with("CREATE") && known(s, "INDEX IF NOT EXISTS \"") == Some(true) || s.starts_with("DROP") && known(s, "INDEX IF EXISTS \"") == Some(false) };
    let sql: String = sql.split_inclusive(';').filter(|s| !done(s)).collect();
    c.batch(&sql)?;
    for m in &cfg.objects { totals_by(c, m, false, |t| there.columns(c, t))? }
    crate::shape::note(c, &plan)
}
/// The period of numbers that a date is in: an expression that an index keeps, so that the last number of a new year is found without a walk through the old one.
pub(crate) fn period_key(c: &Db, period: &str, date: &str) -> Option<String> {
    if period == "день" { return Some(format!("({date} / 86400)")) }
    // dates are seconds since 01.01.0001
    if c.is_pg() {
        let unit = match period { "год" => "year", "квартал" => "quarter", "месяц" => "month", _ => return None };
        return Some(format!("date_trunc('{unit}', timestamp '0001-01-01' + {date} * interval '1 second')"));
    }
    let part = |f: &str| format!("strftime('{f}', {date} - 62135596800, 'unixepoch')");
    Some(match period { "год" => part("%Y"), "месяц" => part("%Y%m"), "квартал" => format!("(({} * 12 + {} - 1) / 3)", part("%Y"), part("%m")), _ => return None })
}
/// An index by one field.
fn index(t: &str, f: &str) -> String { format!("CREATE INDEX IF NOT EXISTS \"{t}_{f}_x\" ON \"{t}\"(\"{f}\");") }
/// The totals of a register. `again`: counted anew.
pub fn totals(c: &Db, m: &crate::meta::MetaObj, again: bool) -> R<()> { totals_by(c, m, again, |t| columns(c, t)) }
fn totals_by(c: &Db, m: &crate::meta::MetaObj, again: bool, of: impl Fn(&str) -> R<Vec<String>>) -> R<()> {
    for t in crate::totals::tables(m) { crate::totals::build(c, m, &t, &of(&t.0)?, again, |f| column(c.is_pg(), f))? }
    crate::columns::build(c, m, again)
}
pub(crate) fn columns(c: &Db, t: &str) -> R<Vec<String>> {
    let q = if c.is_pg() { "SELECT attname::text FROM pg_attribute WHERE attrelid = to_regclass(?1) AND attnum > 0 AND NOT attisdropped" } else { "SELECT name FROM pragma_table_info(?1)" };
    let t0 = if c.is_pg() { format!("\"{}\"", c.name(t)) } else { t.to_string() };
    Ok(c.rows(q, &[Sql::Text(t0)])?.into_iter().filter_map(|r| if let Some(Sql::Text(s)) = r.into_iter().next() { Some(s) } else { None }).collect())
}
/// Columns of all tables, asked for at once.
struct There(std::collections::HashMap<String, Vec<String>>);
impl There {
    fn new(c: &Db) -> R<There> {
        let q = if c.is_pg() { "SELECT c.relname::text, a.attname::text FROM pg_class c JOIN pg_attribute a ON a.attrelid = c.oid WHERE c.relkind IN ('r', 'p') AND pg_table_is_visible(c.oid) AND a.attnum > 0 AND NOT a.attisdropped" } else { "SELECT m.name, p.name FROM sqlite_master m JOIN pragma_table_info(m.name) p WHERE m.type = 'table'" };
        let mut all = std::collections::HashMap::<String, Vec<String>>::new();
        for r in c.rows(q, &[])? { if let [Sql::Text(t), Sql::Text(n)] = &r[..] { match all.get_mut(t) { Some(v) => v.push(n.clone()), None => { all.insert(t.clone(), vec![n.clone()]); } } } }
        Ok(There(all))
    }
    fn columns(&self, c: &Db, t: &str) -> R<Vec<String>> { match self.0.get(&c.name(t)) { Some(v) => Ok(v.clone()), None => columns(c, t) } }
}
fn table(c: &Db, there: &There, sql: &mut String, t: &str, f: &[Field], pk: &str, cfg: &Config) -> R<()> {
    let have = there.columns(c, t)?;
    if have.is_empty() {
        let cols: Vec<String> = f.iter().map(|f| column(c.is_pg(), f) + if f.name == pk { " PRIMARY KEY" } else { "" }).collect();
        *sql += &format!("CREATE TABLE \"{t}\"({}){};", cols.join(","), if pk.is_empty() || c.is_pg() { "" } else { " WITHOUT ROWID" });
        return Ok(());
    }
    for x in f.iter().filter(|x| !have.contains(&c.name(&x.name))) {
        let d = match store(cfg, &x.ty, &default(&x.ty))? { Sql::Int(i) => i.to_string(), Sql::Bool(b) => b.to_string(), Sql::Num(n) => format!("'{n}'"), Sql::Text(s) => format!("'{s}'"), Sql::Blob(b) => format!("x'{}'", value::hex(&b)), _ => "NULL".into() };
        *sql += &format!("ALTER TABLE \"{t}\" ADD COLUMN {} DEFAULT {d};", column(c.is_pg(), x));
    }
    Ok(())
}
/// Bytes nobody can guess, from the system.
pub fn random(b: &mut [u8]) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        extern "system" { fn BCryptGenRandom(kind: *mut std::ffi::c_void, to: *mut u8, size: u32, flags: u32) -> i32; }
        // 2: the generator the system prefers
        if unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, 2) } == 0 { Ok(()) } else { Err(std::io::Error::other("BCryptGenRandom")) }
    }
    #[cfg(not(windows))]
    { std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, b)) }
}
/// An id of a new object: the time comes first (version 7), so objects written together lie together in the database, and a
/// large catalog or journal grows at its end instead of all over the file.
pub fn new_ref() -> [u8; 16] {
    let mut b = new_id();
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    b[..6].copy_from_slice(&ms.to_be_bytes()[2..]);
    b[6] = b[6] & 0x0f | 0x70;
    b
}
pub fn new_id() -> [u8; 16] {
    let mut b = [0u8; 16];
    if random(&mut b).is_err() {
        // no random device: RandomState is seeded by the system. Enough for an id, not for a secret
        use std::hash::{BuildHasher, Hasher};
        for k in b.chunks_mut(8) { k.copy_from_slice(&std::hash::RandomState::new().build_hasher().finish().to_le_bytes()); }
    }
    (b[6], b[8]) = (b[6] & 0x0f | 0x40, b[8] & 0x3f | 0x80);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The database and `value::trunc` divide time alike, and the last number of a period comes from the index.
    #[test]
    fn periods_of_numbers() {
        let base = |c: &Db| {
            c.batch("CREATE TEMP TABLE numbered(\"Дата\" BIGINT, \"Номер\" TEXT)").unwrap();
            for period in ["день", "месяц", "квартал", "год"] {
                let key = |x: &str| period_key(c, period, x).unwrap();
                let first = value::make_date(1, 1, 1, 0, 0, 0);
                let mut dates = vec![first, value::make_date(3999, 12, 31, 23, 59, 59)];
                for y in [1899, 1900, 1970, 2000, 2024, 2025, 2026, 2100] { for m in 1..=12 { let t = value::make_date(y, m, 1, 0, 0, 0); dates.extend([t - 1, t, t + 86400 * 27 + 86399]) } }
                for w in dates.windows(2) {
                    let r = c.rows(&format!("SELECT CASE WHEN {} = {} THEN 1 ELSE 0 END", key(&w[0].to_string()), key(&w[1].to_string())), &[]).unwrap();
                    let same = matches!(r[0][0], Sql::Int(1));
                    assert_eq!(same, value::trunc(w[0], period) == value::trunc(w[1], period), "{period} {:?} {:?}", value::split_date(w[0]), value::split_date(w[1]));
                }
            }
        };
        let c = Db::open(":memory:").unwrap();
        base(&c);
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") { base(&Db::open(&url).unwrap()) }
        let key = |x: &str| period_key(&c, "год", x).unwrap();
        c.batch(&format!("CREATE TABLE own(\"Дата\" BIGINT, \"Номер\" TEXT); CREATE INDEX numbered_pn ON own({}, \"Номер\")", key("\"Дата\""))).unwrap();
        let plan = c.rows(&format!("EXPLAIN QUERY PLAN SELECT \"Номер\" FROM own WHERE {} = {} AND \"Номер\" >= '' ORDER BY \"Номер\" DESC LIMIT 1", key("\"Дата\""), key("63800000000")), &[]).unwrap();
        assert!(plan.len() == 1 && plan[0].iter().any(|v| matches!(v, Sql::Text(t) if t.contains("numbered_pn"))), "{plan:?}");
    }
}
