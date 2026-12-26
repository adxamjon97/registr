//! The index of what people look for. A large catalog or document gets it at the first search; until it is ready, and in small tables, a search reads the
//! table. The index only names the rows that may fit: the condition itself is always checked on the row, so the answer is the same with it and without it.
//!
//! SQLite: `zfN` is FTS5 over our own words: every three letters of the texts of a row in lower case, its numbers, days and references. `zfN_r` gives the
//! reference by the number of a row. Rows go into the index in the order of their references, and `После` is the last one: new references are greater, so a new
//! row costs nothing at all. A change of a row that is there already puts its reference into `zfN_l`, in the same transaction. Both kinds of rows are looked
//! at besides what the index names, and go into it by portions. PostgreSQL: `gin` over the same, kept by the server; `zfN` is a view that names the expressions.
use crate::db::{num_sql, Db, Sql, R};
use crate::meta::{Field, MetaObj};
use rust_decimal::Decimal;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

pub(crate) const TABLE: &str = "_Поиск";
/// A table with fewer rows is read quicker than it is worth an index.
const SMALL: usize = 20_000;
/// More rows than this are found quicker by reading the table.
const MOST: usize = 50_000;
/// Rows that go into the index in one transaction: others wait for so long.
const PORTION: usize = 1000;
/// Changed rows that are looked at besides the index; and how many of them are worth to put them into it.
const LATE: usize = 2000;
const SOME: usize = 300;
/// A longer text is not cut into pieces: its row fits every search.
const LONG: usize = 10_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum What { Text, Num, Day, Ref }
impl What {
    /// `None`: such a field is not in an index.
    pub fn of(f: &Field) -> Option<What> {
        if f.ty.count() != 1 || f.ty.mixed() || f.ty.sys.is_some() || f.ty.boolean || f.name == "Ссылка" { return None }
        Some(if f.ty.str.is_some() { What::Text } else if f.ty.num.is_some() { What::Num } else if f.ty.date { What::Day } else { What::Ref })
    }
}
/// What of an object is in its index.
#[derive(Clone)]
pub(crate) struct Def { table: String, pub cols: Vec<(String, What)> }
impl Def {
    pub fn of(m: &MetaObj) -> Option<Def> {
        if !m.kind.stored() { return None }
        let cols: Vec<(String, What)> = m.fields.iter().filter_map(|f| Some((f.name.clone(), What::of(f)?))).collect();
        cols.iter().any(|c| c.1 == What::Text).then(|| Def { table: m.table(), cols })
    }
    fn sign(&self) -> String { self.cols.iter().fold(String::from("1"), |s, c| format!("{s};{}:{:?}", c.0, c.1)) }
    fn list(&self) -> String { self.cols.iter().map(|c| format!("\"{}\"", c.0)).collect::<Vec<_>>().join(", ") }
}
/// What rows must have. `Run`: these letters one after another. `Is`: one of these values, see `key`.
#[derive(Debug)]
pub(crate) enum Want { All(Vec<Want>), Any(Vec<Want>), Run(String), Is(Vec<String>) }

/// A number, a day or a reference as a word of the index; an empty one is not there.
pub(crate) fn key(w: What, v: &Sql) -> Option<String> {
    let num = |n: Decimal| (!n.is_zero()).then(|| format!("n{}", num_sql(n)));
    match (w, v) {
        (What::Num, Sql::Num(n)) => num(*n),
        (What::Num, Sql::Int(n)) => num((*n).into()),
        (What::Num, Sql::Text(t)) => num(t.parse().ok()?),
        (What::Day, Sql::Int(d)) if *d > 0 => Some(format!("d{}", d / 86_400)),
        (What::Ref, Sql::Blob(b)) if b.len() == 32 && b[16..] != [0; 16] => Some(b[16..].iter().fold(String::from("r"), |s, x| s + &format!("{x:02x}"))),
        _ => None,
    }
}
/// The pieces of a mask of `ПОДОБНО` that are written in it as they are. `escape`: the character after which any other stands for itself; `sets`: `[абв]` is a set.
pub(crate) fn runs(mask: &str, escape: Option<char>, sets: bool) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut c = mask.chars();
    while let Some(x) = c.next() {
        if Some(x) == escape { match c.next() { Some(y) => put(&mut out, y), None => break } continue }
        // what follows a set is not worth reading
        if sets && x == '[' { break }
        if matches!(x, '%' | '_') { out.push(String::new()) } else { put(&mut out, x) }
    }
    // sigma at the end of a word has a small letter of its own, and only a whole text knows its ends
    fn put(out: &mut Vec<String>, c: char) { if matches!(c, 'Σ' | 'σ' | 'ς' | '\0') { out.push(String::new()) } else if let Some(s) = out.last_mut() { s.push(c) } }
    out.retain(|r| r.chars().count() > 1);
    out
}

/// A character inside a word of FTS5, where only letters and digits stand.
fn safe(c: char) -> char { if c.is_ascii_alphanumeric() || !c.is_ascii() { c } else { char::from_u32(0x700 + c as u32).unwrap_or(c) } }
const EDGE: char = '\u{784}';
/// Every three characters, small; the last two have the edge after them, so any two characters begin some word.
fn grams(s: &str, end: bool) -> Vec<[char; 3]> {
    let mut low = String::new();
    crate::db::lower(s, &mut low);
    let mut c: Vec<char> = low.chars().map(safe).collect();
    if end { c.extend([EDGE, EDGE]) }
    c.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}
fn word(k: &str) -> String { std::iter::once('\u{783}').chain(k.chars().map(safe)).collect() }
const ANY: &str = "\u{785}";
/// The words of a row: its values in the order of the columns.
fn words(d: &Def, row: &[Sql]) -> String {
    let (mut g, mut out) = (vec![], String::new());
    for (v, (_, w)) in row.iter().zip(&d.cols) {
        match (w, v) {
            (What::Text, Sql::Text(t)) => if t.len() > LONG { if !out.contains(ANY) { out += ANY; out.push(' ') } } else if !t.is_empty() { g.extend(grams(t, true)) },
            (What::Text, _) => {}
            _ => if let Some(k) = key(*w, v) { out += &word(&k); out.push(' ') },
        }
    }
    g.sort_unstable();
    g.dedup();
    for x in g { out.extend(x); out.push(' ') }
    out
}
/// The question to FTS5.
fn matching(w: &Want) -> String {
    let join = |v: &[Want], op: &str| format!("({})", v.iter().map(matching).collect::<Vec<_>>().join(op));
    match w {
        Want::All(v) => join(v, " AND "),
        Want::Any(v) => join(v, " OR "),
        Want::Is(v) => format!("({})", v.iter().map(|k| format!("\"{}\"", word(k))).collect::<Vec<_>>().join(" OR ")),
        Want::Run(s) => {
            // a letter may become two when it is made small
            let mut g: Vec<String> = grams(s, false).into_iter().take(40).map(|x| format!("\"{}\"", x.iter().collect::<String>())).collect();
            if g.is_empty() { let mut low = String::new(); crate::db::lower(s, &mut low); g.push(format!("\"{}\" *", low.chars().map(safe).collect::<String>())) }
            format!("(({}) OR \"{ANY}\")", g.join(" AND "))
        }
    }
}
/// The same as a condition on the view of PostgreSQL. Two letters are nothing to its index.
fn condition(w: &Want, p: &mut Vec<Sql>) -> Option<String> {
    Some(match w {
        Want::All(v) => { let v: Vec<String> = v.iter().filter_map(|w| condition(w, p)).collect(); if v.is_empty() { return None } format!("({})", v.join(" AND ")) }
        Want::Any(v) => format!("({})", v.iter().map(|w| condition(w, p)).collect::<Option<Vec<_>>>()?.join(" OR ")),
        Want::Is(v) => format!("a && '{{{}}}'::text[]", v.join(",")),
        Want::Run(s) => {
            if s.chars().filter(|c| c.is_alphanumeric()).count() < 3 { return None }
            p.push(Sql::Text(format!("%{}%", s.chars().flat_map(|c| matches!(c, '\\' | '%' | '_').then_some('\\').into_iter().chain([c])).collect::<String>())));
            format!("t LIKE lower(?{} COLLATE \"und-x-icu\")", p.len())
        }
    })
}
/// Which rows may have it: a condition on `of`, the reference of a row, with its parameters from `?1` on. `None`: the table has to be read.
pub(crate) fn sift(c: &Db, d: &Def, w: &Want, of: &str) -> R<Option<(String, Vec<Sql>)>> {
    let Some(n) = ready(c, d)? else { return Ok(None) };
    let (ask, p) = if c.is_pg() { let mut p = vec![]; let Some(q) = condition(w, &mut p) else { return Ok(None) }; (format!("SELECT r FROM zf{n} WHERE {q}"), p) } else { (format!("SELECT rowid AS r FROM zf{n} WHERE zf{n} MATCH ?1"), vec![Sql::Text(matching(w))]) };
    let many = c.rows(&format!("SELECT COUNT(*) FROM ({ask} LIMIT {}) AS q", MOST + 1), &p)?;
    if !matches!(many.first().map(|r| &r[0]), Some(Sql::Int(k)) if *k <= MOST as i64) { return Ok(None) }
    Ok(Some((if c.is_pg() { format!("{of} IN ({ask})") } else { format!("{of} IN (SELECT r FROM zf{n}_r WHERE n IN ({ask}) UNION ALL SELECT r FROM zf{n}_l UNION ALL SELECT {})", rest(&d.table, n)) }, p)))
}

/// Whether an index may be asked now.
pub(crate) fn has_index(c: Option<&Db>, d: &Def) -> bool { c.is_some_and(|c| ready(c, d).is_ok_and(|n| n.is_some())) }
/// The rows after the last one that is in an index. Without quotes, see `sift.rs`.
fn rest(t: &str, n: i64) -> String { format!("Ссылка FROM {t} WHERE Ссылка > (SELECT После FROM {TABLE} WHERE Таблица = '{t}' AND Номер = {n})") }
pub(crate) fn state(c: &Db) -> String { format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"Таблица\" TEXT PRIMARY KEY, \"Номер\" BIGINT, \"Вид\" TEXT, \"Готово\" BIGINT, \"После\" {});", if c.is_pg() { "bytea" } else { "BLOB" }) }
/// The number of an index, what it is made of, whether it is ready, the last reference that is in it.
fn known(c: &Db, t: &str) -> R<Option<(i64, String, bool, Vec<u8>)>> {
    Ok(c.rows(&format!("SELECT \"Номер\", \"Вид\", \"Готово\", \"После\" FROM \"{TABLE}\" WHERE \"Таблица\" = ?1"), &[Sql::Text(t.into())])?.pop().and_then(|r| { let [Sql::Int(n), Sql::Text(s), Sql::Int(y), Sql::Blob(b)] = &r[..] else { return None }; Some((*n, s.clone(), *y != 0, b.clone())) }))
}
/// Whether a table has at least so many rows.
fn has(c: &Db, t: &str, n: usize) -> R<bool> { Ok(!c.rows(&format!("SELECT 1 FROM {t} LIMIT 1 OFFSET {}", n - 1), &[])?.is_empty()) }
/// The number of an index that may be asked; if there is none yet and the table is large, it begins to be made.
fn ready(c: &Db, d: &Def) -> R<Option<i64>> {
    if c.dry.get() || c.find.get() == Some(false) || c.look_only { return Ok(None) }
    for again in [true, false] {
        if let Some((n, sign, true, _)) = known(c, &d.table)? { if sign == d.sign() {
            if c.is_pg() { return Ok(Some(n)) }
            let late = |k: usize| -> R<bool> { Ok(has(c, &format!("zf{n}_l"), k)? || has(c, &rest(&d.table, n)["Ссылка FROM ".len()..], k)?) };
            if again && late(SOME)? { start(c, d)? }
            if !late(LATE)? { return Ok(Some(n)) }
            continue
        } }
        if !again || c.find.get().is_none() && !has(c, &format!("\"{}\"", d.table), SMALL)? { return Ok(None) }
        start(c, d)?;
    }
    Ok(None)
}
/// Tables whose index is being made now, by the address of the base.
static BUSY: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Default::default);
fn busy() -> std::sync::MutexGuard<'static, HashSet<(String, String)>> { BUSY.lock().unwrap_or_else(|x| x.into_inner()) }
fn start(c: &Db, d: &Def) -> R<()> {
    // a base in memory has one connection
    if c.find.get() == Some(true) || matches!(&*c.path, "" | ":memory:") { while step(c, d, false)? {} return Ok(()) }
    let me = (c.path.clone(), d.table.clone());
    if !busy().insert(me.clone()) { return Ok(()) }
    let (d, base) = (d.clone(), Arc::downgrade(&c.alive));
    let work = move || {
        let mut fails = 0;
        let mut go = || -> R<()> {
            let c = Db::open(&me.0)?;
            c.wait(5000)?;
            // the base is closed: the rest is made next time
            while base.strong_count() > 0 {
                let t = std::time::Instant::now();
                match step(&c, &d, true) { Ok(true) => std::thread::sleep(t.elapsed() / 3), Ok(false) => break, Err(x) => { fails += 1; if fails > 5 { return Err(x) } std::thread::sleep(Duration::from_millis(300)) } }
            }
            Ok(())
        };
        if let (Err(x), true) = (go(), std::env::var_os("REGISTR_SQL").is_some()) { eprintln!("{}: {x}", me.1) }
        busy().remove(&me);
    };
    // without a thread there is no index, and the table is read
    let _ = std::thread::Builder::new().name("find".into()).spawn(work);
    Ok(())
}
/// One portion of work on an index; whether there is more. `apart`: on a connection of its own.
fn step(c: &Db, d: &Def, apart: bool) -> R<bool> {
    if c.is_pg() { return server(c, d, apart).map(|_| false) }
    c.atomic(|| {
        let Some((n, _, done, after)) = known(c, &d.table)?.filter(|k| k.1 == d.sign()) else { return make(c, d).map(|_| true) };
        let put = |r: &[Sql]| -> R<()> {
            if c.run(&format!("INSERT OR IGNORE INTO zf{n}_r(r) VALUES(?1)"), &r[..1])? == 0 { return Ok(()) }
            c.run(&format!("INSERT INTO zf{n}(rowid, t) SELECT n, ?2 FROM zf{n}_r WHERE r = ?1"), &[r[0].clone(), Sql::Text(words(d, &r[1..]))]).map(|_| ())
        };
        let read = format!("SELECT \"Ссылка\", {} FROM \"{}\"", d.list(), d.table);
        let rows = c.rows(&format!("{read} WHERE \"Ссылка\" > ?1 ORDER BY \"Ссылка\" LIMIT {PORTION}"), &[Sql::Blob(after)])?;
        for r in &rows { put(r)? }
        if !done || !rows.is_empty() { c.run(&format!("UPDATE \"{TABLE}\" SET \"Готово\" = ?2, \"После\" = COALESCE(?3, \"После\") WHERE \"Таблица\" = ?1"), &[Sql::Text(d.table.clone()), Sql::Int((done || rows.len() < PORTION) as i64), rows.last().map_or(Sql::Null, |r| r[0].clone())])?; }
        if rows.len() == PORTION { return Ok(true) }
        let late = c.rows(&format!("SELECT r FROM zf{n}_l LIMIT {PORTION}"), &[])?;
        for r in &late {
            c.run(&format!("DELETE FROM zf{n} WHERE rowid IN (SELECT n FROM zf{n}_r WHERE r = ?1)"), r)?;
            c.run(&format!("DELETE FROM zf{n}_r WHERE r = ?1"), r)?;
            if let Some(r) = c.rows(&format!("{read} WHERE \"Ссылка\" = ?1"), r)?.pop() { put(&r)? }
            c.run(&format!("DELETE FROM zf{n}_l WHERE r = ?1"), r)?;
        }
        Ok(late.len() == PORTION)
    })
}
fn new(c: &Db, d: &Def) -> R<i64> {
    forget(c, &d.table)?;
    let n = match c.rows(&format!("SELECT MAX(\"Номер\") FROM \"{TABLE}\""), &[])?.first().map(|r| &r[0]) { Some(Sql::Int(n)) => n + 1, _ => 1 };
    c.run(&format!("INSERT INTO \"{TABLE}\"(\"Таблица\", \"Номер\", \"Вид\", \"Готово\", \"После\") VALUES(?1, ?2, ?3, 0, ?4)"), &[Sql::Text(d.table.clone()), Sql::Int(n), Sql::Text(d.sign()), Sql::Blob(vec![])])?;
    Ok(n)
}
/// Empty tables of an index, and triggers that note every change from now on. They call nothing of ours: any program may write into the base.
fn make(c: &Db, d: &Def) -> R<()> {
    let (n, t) = (new(c, d)?, &d.table);
    // a row that is not in the index yet will come there by itself
    let when = |x: &str| format!("WHEN {x}.\"Ссылка\" <= (SELECT \"После\" FROM \"{TABLE}\" WHERE \"Таблица\" = '{t}')");
    let note = |x: &str| format!("INSERT INTO zf{n}_l(r) SELECT {x}.\"Ссылка\" WHERE NOT EXISTS (SELECT 1 FROM zf{n}_l WHERE r = {x}.\"Ссылка\");");
    let other: Vec<String> = d.cols.iter().map(|(f, _)| format!("old.\"{f}\" COLLATE BINARY IS NOT new.\"{f}\"")).collect();
    c.batch(&format!("CREATE VIRTUAL TABLE zf{n} USING fts5(t, content='', contentless_delete=1, detail='none', tokenize='ascii');
        CREATE TABLE zf{n}_r(n INTEGER PRIMARY KEY, r BLOB NOT NULL UNIQUE);
        CREATE TABLE zf{n}_l(r BLOB PRIMARY KEY) WITHOUT ROWID;
        CREATE TRIGGER zf{n}_i AFTER INSERT ON \"{t}\" {} BEGIN {} END;
        CREATE TRIGGER zf{n}_d AFTER DELETE ON \"{t}\" {} BEGIN {} END;
        CREATE TRIGGER zf{n}_u AFTER UPDATE OF {} ON \"{t}\" {} AND ({}) BEGIN {} END;", when("new"), note("new"), when("old"), note("old"), d.list(), when("new"), other.join(" OR "), note("new")))
}
/// The index of PostgreSQL is made whole, and nobody waits when it is made `apart`. Without the extension there is none.
fn server(c: &Db, d: &Def, apart: bool) -> R<()> {
    let one = |q: &str| -> R<Option<Sql>> { Ok(c.rows(q, &[])?.pop().and_then(|mut r| r.pop())) };
    let at = "SELECT extnamespace::regnamespace::text FROM pg_extension WHERE extname = 'pg_trgm'";
    let space = match one(at)? { Some(Sql::Text(s)) => s, _ => {
        // nobody has to be let to do it
        if c.atomic(|| -> R<()> { c.batch("CREATE EXTENSION IF NOT EXISTS pg_trgm SCHEMA public") }).is_err() { c.find.set(Some(false)); return Ok(()) }
        match one(at)? { Some(Sql::Text(s)) => s, _ => return Ok(()) }
    } };
    if apart && one(&format!("SELECT pg_try_advisory_lock(hashtextextended(current_schema() || ' find {}', 0))", d.table))? != Some(Sql::Bool(true)) { return Ok(()) }
    if known(c, &d.table)?.is_some_and(|k| k.2 && k.1 == d.sign()) { return Ok(()) }
    let n = c.atomic(|| new(c, d))?;
    let texts = d.cols.iter().filter(|x| x.1 == What::Text).map(|x| format!("COALESCE(\"{}\", '')", x.0)).collect::<Vec<_>>().join(" || chr(1) || ");
    let texts = format!("lower(({texts}) COLLATE \"und-x-icu\")");
    let keys = d.cols.iter().filter_map(|(f, w)| Some(match w { What::Text => return None, What::Num => format!("'n' || trim_scale(\"{f}\")::text"), What::Day => format!("'d' || (\"{f}\" / 86400)::text"), What::Ref => format!("'r' || encode(substr(\"{f}\", 17), 'hex')") })).collect::<Vec<_>>().join(", ");
    let keys = format!("ARRAY[{keys}]::text[]");
    c.batch(&format!("CREATE INDEX {} zf{n}_x ON \"{}\" USING gin (({texts}) {space}.gin_trgm_ops, ({keys}))", if apart { "CONCURRENTLY" } else { "" }, d.table))?;
    // the server has to know how often the words are met
    c.batch(&format!("ANALYZE \"{}\"", d.table))?;
    c.atomic(|| {
        c.batch(&format!("CREATE VIEW zf{n} AS SELECT \"Ссылка\" AS r, {texts} AS t, {keys} AS a FROM \"{}\"", d.table))?;
        c.run(&format!("UPDATE \"{TABLE}\" SET \"Готово\" = 1 WHERE \"Таблица\" = ?1"), &[Sql::Text(d.table.clone())]).map(|_| ())
    })
}
/// Drops the index of a table: its columns are going to change.
pub(crate) fn forget(c: &Db, t: &str) -> R<()> {
    if crate::db::columns(c, TABLE)?.is_empty() { return Ok(()) }
    let Some((n, ..)) = known(c, t)? else { return Ok(()) };
    c.batch(&if c.is_pg() { format!("DROP VIEW IF EXISTS zf{n}; DROP INDEX IF EXISTS zf{n}_x;") } else { format!("DROP TRIGGER IF EXISTS zf{n}_i; DROP TRIGGER IF EXISTS zf{n}_d; DROP TRIGGER IF EXISTS zf{n}_u; DROP TABLE IF EXISTS zf{n}; DROP TABLE IF EXISTS zf{n}_r; DROP TABLE IF EXISTS zf{n}_l;") })?;
    c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Таблица\" = ?1"), &[Sql::Text(t.into())]).map(|_| ())
}
/// Waits until the indexes that are being made are ready; whether they are.
pub fn wait(most: Duration) -> bool {
    let end = std::time::Instant::now() + most;
    while !busy().is_empty() { if std::time::Instant::now() > end { return false } std::thread::sleep(Duration::from_millis(20)) }
    true
}
