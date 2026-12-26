//! The tables of a base follow the configuration: a table, a field or a type that has changed keeps its data.
//! The base remembers in `_Структура` which number of the configuration each table and column belongs to, so a new name is not taken for a new field.
//! What the configuration has no more stays in the base and comes back when the configuration has it again.
use crate::db::{self, Db, R, Sql};
use crate::meta::{Config, Field, Kind, Ty};
use crate::value::{self, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

const TABLE: &str = "_Структура";
/// The row that says what the whole is like, to see at once that nothing has changed.
const ALL: &str = "*";

/// A table (`field` is empty) or a column of the configuration.
#[derive(Clone, Debug, PartialEq)]
struct Place { key: String, table: String, field: String, ty: String, /** Of the object, in `Config::objects`. */ object: usize }

/// What a person is told about one change of the base.
#[derive(Clone, Debug, PartialEq)]
pub struct Change { pub object: String, /** Empty: the object itself, or its table when `object` names one. */ pub field: String, pub what: What }
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    New,
    Renamed { from: String },
    /// How the type was called and is called; rows whose value does not fit the new one.
    Retyped { from: String, to: String, lost: u64 },
    /// The configuration has it no more; rows where it is filled.
    Gone { rows: u64 },
}
impl Change {
    /// Data are rewritten or go out of sight: a person has to agree.
    pub fn serious(&self) -> bool { !matches!(self.what, What::New) }
}

struct Turn { table: String, field: String, from: String, to: Ty, name: Field }
#[derive(Default)]
pub struct Plan { tables: Vec<(String, String, bool)>, /** Table by its new name, old and new name of the column. */ columns: Vec<(String, String, String)>, types: Vec<Turn>, news: Vec<Place>, gone: Vec<Place>, want: Vec<Place>, seal: String, /** Nothing to do. */ same: bool, first: bool }
impl Plan {
    /// Data are rewritten: a copy of the base is worth making.
    pub fn moves(&self) -> bool { !self.tables.is_empty() || !self.columns.is_empty() || !self.types.is_empty() }
}

/// A type as the base remembers it: `S25`, `N2`, `D B R…`.
fn code(cfg: &Config, t: &Ty) -> String {
    let mut v = vec![];
    if let Some(n) = t.num { v.push(format!("N{n}")) }
    if let Some(n) = t.str { v.push(format!("S{n}")) }
    if t.date { v.push("D".into()) }
    if t.boolean { v.push("B".into()) }
    if t.store { v.push("V".into()) } else if t.any { v.push("A".into()) }
    if !t.refs.is_empty() {
        let mut r: Vec<String> = t.refs.iter().map(|i| value::hex(&cfg.objects[*i].uuid)).collect();
        r.sort();
        // a type of hundreds of objects changes with every new one, and never loses anything by it
        v.push(if r.len() > 8 { "R#".into() } else { format!("R{}", r.join(",")) })
    }
    v.join(" ")
}
/// The type for reading what is kept: references are only told from other values.
fn decode(s: &str) -> Ty {
    let mut t = Ty::default();
    for p in s.split(' ').filter(|p| !p.is_empty()) {
        let n = || p[1..].parse().ok();
        match p.as_bytes()[0] { b'N' => t.num = n(), b'S' => t.str = n(), b'D' => t.date = true, b'B' => t.boolean = true, b'V' => (t.any, t.store) = (true, true), b'A' => t.any = true, _ => t.refs = vec![0] }
    }
    t
}
/// For a person: `Строка, 25`.
fn words(cfg: &Config, s: &str) -> String {
    let v: Vec<String> = s.split(' ').filter(|p| !p.is_empty()).flat_map(|p| match (p.as_bytes()[0], &p[1..]) {
        (b'N', "0") => vec!["Число".into()], (b'N', n) => vec![format!("Число, {n} после запятой")], (b'S', "0") => vec!["Строка без ограничения".into()], (b'S', n) => vec![format!("Строка, {n}")],
        (b'D', _) => vec!["Дата".into()], (b'B', _) => vec!["Да или нет".into()], (b'V', _) => vec!["Хранилище значения".into()], (b'A', _) => vec!["Любой тип".into()], (_, "#") => vec!["Ссылка".into()],
        (_, r) => r.split(',').map(|u| cfg.objects.iter().find(|o| value::hex(&o.uuid) == u).map_or("Удалённый объект".into(), |o| o.name.clone())).collect(),
    }).collect();
    if v.len() > 3 { format!("{} и ещё {}", v[..3].join("; "), v.len() - 3) } else { v.join("; ") }
}
/// Everything kept as the old type can stay as it is under the new one.
fn wider(old: &str, new: &str) -> bool {
    let (a, b) = (decode(old), decode(new));
    let class = |t: &Ty| if t.mixed() { 0 } else if t.num.is_some() { 1 } else if t.str.is_some() { 2 } else if t.date { 3 } else if t.boolean { 4 } else { 5 };
    if class(&a) != class(&b) || a.store != b.store { return false }
    if b.any { return true }
    let refs = |s: &'_ str| -> Vec<String> { s.split(' ').find_map(|p| p.strip_prefix('R')).map(|r| r.split(',').map(String::from).collect()).unwrap_or_default() };
    let (ra, rb) = (refs(old), refs(new));
    let len = |a: Option<u32>, b: Option<u32>, free: bool| match (a, b) { (None, _) => true, (Some(_), None) => false, (Some(a), Some(b)) => free && b == 0 || a <= b && !(free && a == 0) };
    len(a.num, b.num, false) && len(a.str, b.str, true) && (!a.date || b.date) && (!a.boolean || b.boolean) && !a.any
        && (ra.iter().all(|r| rb.contains(r)) || !rb.is_empty() && (ra == ["#"] || rb == ["#"]))
}

fn wanted(cfg: &Config) -> Vec<Place> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    for (object, m) in cfg.objects.iter().enumerate() {
        if matches!(m.kind, Kind::Enum | Kind::Report | Kind::Processor | Kind::Journal) { continue }
        let own = value::hex(&m.uuid);
        let mut table = |key: String, table: String, prefix: &str, fields: &[Field]| {
            // a number written by hand may be there twice: then the name tells
            let key = if seen.insert(key.clone()) { key } else { format!("{own}.{prefix}") };
            for f in fields {
                let n = m.ids.get(&format!("{prefix}{}", crate::fast::low(f.base()))).map_or_else(|| format!("{key}.{}", f.low), |u| format!("{}{}", value::hex(u), f.side));
                let n = if seen.insert(n.clone()) { n } else { format!("{key}.{}", f.low) };
                out.push(Place { key: n, table: table.clone(), field: f.name.clone(), ty: code(cfg, &f.ty), object });
            }
            out.push(Place { key, table, field: String::new(), ty: String::new(), object });
        };
        table(own.clone(), m.table(), "", &m.fields);
        for t in &m.tabs { table(m.ids.get(&format!("{}.", t.low)).map_or_else(|| format!("{own}.{}.", t.low), |u| value::hex(u)), format!("{}_{}", m.table(), t.name), &format!("{}.", t.low), &t.fields) }
    }
    out
}

/// What has to be done with a base for this configuration.
pub fn plan(c: &Db, cfg: &Config) -> R<Plan> {
    let want = wanted(cfg);
    let mut h = Sha256::new();
    for p in &want { for s in [&p.key, &p.table, &p.field, &p.ty] { h.update(s.as_bytes()); h.update([0]) } }
    plan_of(c, cfg, value::hex(&h.finalize()), want)
}
/// Looks at the tables again; what the configuration wants is the same.
pub(crate) fn plan_again(c: &Db, cfg: &Config, p: Plan) -> R<Plan> { plan_of(c, cfg, p.seal, p.want) }
fn plan_of(c: &Db, cfg: &Config, seal: String, want: Vec<Place>) -> R<Plan> {
    let mut o = Plan { seal, want, ..Default::default() };
    if db::columns(c, TABLE)?.is_empty() { o.first = true; return Ok(o) }
    let t = |s: Sql| if let Sql::Text(s) = s { s } else { String::new() };
    if c.rows(&format!("SELECT \"Вид\" FROM \"{TABLE}\" WHERE \"Ключ\" = ?1"), &[Sql::Text(ALL.into())])?.into_iter().flatten().next().map(t).as_ref() == Some(&o.seal) { o.same = true; return Ok(o) }
    let have: Vec<Place> = c.rows(&format!("SELECT \"Ключ\", \"Таблица\", \"Поле\", \"Вид\" FROM \"{TABLE}\" WHERE \"Ключ\" <> ?1"), &[Sql::Text(ALL.into())])?.into_iter().filter_map(|r| { let mut r = r.into_iter().map(t); Some(Place { key: r.next()?, table: r.next()?, field: r.next()?, ty: r.next()?, object: usize::MAX }) }).collect();
    let keys: HashSet<&str> = o.want.iter().map(|p| p.key.as_str()).collect();
    let by_key: HashMap<&str, &Place> = have.iter().map(|p| (p.key.as_str(), p)).collect();
    // a field made again under its old name gets its old data; a number that is still used belongs to another
    let by_name: HashMap<(&str, &str), &Place> = have.iter().filter(|p| !keys.contains(p.key.as_str())).map(|p| ((p.table.as_str(), p.field.as_str()), p)).collect();
    let mut old_name: HashMap<&str, &str> = HashMap::new();
    let mut taken: HashSet<&str> = HashSet::new();
    // tables first: a column is looked for in its table by the old name of that
    for p in o.want.iter().filter(|p| p.field.is_empty()) {
        let Some(h) = by_key.get(p.key.as_str()).or_else(|| by_name.get(&(p.table.as_str(), ""))) else { o.news.push(p.clone()); continue };
        taken.insert(&h.key);
        old_name.insert(&p.table, &h.table);
        if h.table != p.table { o.tables.push((h.table.clone(), p.table.clone(), cfg.objects[p.object].kind.register())) }
    }
    let mut turns = vec![];
    for p in o.want.iter().filter(|p| !p.field.is_empty()) {
        let was = old_name.get(p.table.as_str());
        let h = by_key.get(p.key.as_str()).filter(|h| was.is_some_and(|w| *w == h.table)).or_else(|| was.and_then(|w| by_name.get(&(*w, p.field.as_str()))));
        let Some(h) = h else { if was.is_some() { o.news.push(p.clone()) } continue };
        taken.insert(&h.key);
        if h.field != p.field { o.columns.push((p.table.clone(), h.field.clone(), p.field.clone())) }
        if h.ty != p.ty && !wider(&h.ty, &p.ty) { turns.push((p.clone(), h.ty.clone())) }
    }
    for (p, from) in turns { if let Some(f) = field_of(cfg, &p) { o.types.push(Turn { table: p.table, field: p.field, from, to: f.ty.clone(), name: f }) } }
    o.gone = have.iter().filter(|h| !taken.contains(h.key.as_str())).cloned().collect();
    Ok(o)
}
fn field_of(cfg: &Config, p: &Place) -> Option<Field> {
    let m = cfg.objects.get(p.object)?;
    let v = if m.table() == p.table { &m.fields } else { &m.tabs.iter().find(|t| format!("{}_{}", m.table(), t.name) == p.table)?.fields };
    v.iter().find(|f| f.name == p.field).cloned()
}

/// A kept value under another type, and whether something of it is lost.
fn turn(cfg: &Config, from: &Ty, to: &Ty, v: &Sql) -> R<(Sql, bool)> {
    let old = db::from_sql(cfg, v, from).unwrap_or(Value::Undefined);
    let new = match &old { Value::Bool(b) if to.num.is_some() && !to.boolean => db::fit(to, &Value::int(*b as i64)), Value::Null => db::default(to), Value::Str(s) if to.num.is_some() && to.str.is_none() => db::fit(to, &Value::str(&s.replace([' ', '\u{a0}'], ""))), v => db::fit(to, v) };
    let empty = |v: &Value| match v { Value::Null | Value::Undefined => true, Value::Ref(_, id) => *id == [0; 16], Value::Str(s) => s.is_empty(), Value::Num(n) => n.is_zero(), Value::Date(0) | Value::Bool(false) => true, _ => false };
    let unread = matches!((v, &old), (Sql::Blob(b), Value::Undefined) if !b.is_empty() && (b.len() != 32 || b[16..] != [0; 16]));
    let lost = unread || !empty(&old) && (empty(&new) || matches!((&old, &new), (Value::Str(a), Value::Str(b)) if a != b) || matches!((&old, &new), (Value::Num(a), Value::Num(b)) if a != b));
    Ok((db::store(cfg, to, &new)?, lost))
}
fn quoted(s: &str) -> String { format!("\"{s}\"") }

/// The changes in the words of a person, with counts of rows. `c` is a base before them.
pub fn changes(c: &Db, cfg: &Config, p: &Plan) -> R<Vec<Change>> {
    let owner: HashMap<&str, usize> = p.want.iter().map(|w| (w.table.as_str(), w.object)).collect();
    let title = |table: &str| -> String { match owner.get(table).map(|o| &cfg.objects[*o]) { Some(m) => match table.strip_prefix(&format!("{}_", m.table())) { Some(t) => format!("{}, таблица {t}", m.name), None => m.name.clone() }, 
        // a table of an object that is still there, or one of nobody
        None => match cfg.objects.iter().find_map(|m| Some((m, table.strip_prefix(&m.table())?.strip_prefix('_')?))) { Some((m, t)) => format!("{}, таблица {t}", m.name), None => table.split_once('_').map_or(table, |x| x.1).into() },
    } };
    let was = |table: &str| p.tables.iter().find(|t| t.1 == table).map_or(table.to_string(), |t| t.0.clone());
    let mut out = vec![];
    for (a, b, _) in &p.tables {
        // tables of an object take its new name with it
        let own = p.want.iter().find(|w| &w.table == b).map(|w| &cfg.objects[w.object]);
        if own.is_some_and(|m| *b != m.table() && p.tables.iter().any(|t| t.1 == m.table()) && a.rsplit('_').next() == b.rsplit('_').next()) { continue }
        out.push(Change { object: title(b), field: String::new(), what: What::Renamed { from: a.split_once('_').map_or(a.as_str(), |x| x.1).replace('_', ", таблица ") } });
    }
    for (t, a, b) in &p.columns { out.push(Change { object: title(t), field: b.clone(), what: What::Renamed { from: a.clone() } }) }
    for x in &p.types {
        let col = p.columns.iter().find(|k| k.0 == x.table && k.2 == x.field).map_or(&x.field, |k| &k.1);
        let (from, mut lost) = (decode(&x.from), 0);
        for r in c.rows(&format!("SELECT {0}, COUNT(*) FROM \"{1}\" GROUP BY {0}", quoted(col), was(&x.table)), &[])? { if let [v, Sql::Int(n)] = r.as_slice() { if turn(cfg, &from, &x.to, v)?.1 { lost += *n as u64 } } }
        out.push(Change { object: title(&x.table), field: x.field.clone(), what: What::Retyped { from: words(cfg, &x.from), to: words(cfg, &code(cfg, &x.to)), lost } });
    }
    for g in &p.gone {
        let table = quoted(&g.table);
        if db::columns(c, &g.table)?.is_empty() { continue }
        let new = p.tables.iter().find(|t| t.0 == g.table).map_or(g.table.as_str(), |t| t.1.as_str());
        let count = |w: String| -> R<u64> { Ok(match c.rows(&format!("SELECT COUNT(*) FROM {table}{w}"), &[])?.into_iter().flatten().next() { Some(Sql::Int(n)) => n as u64, _ => 0 }) };
        if g.field.is_empty() { out.push(Change { object: title(new), field: String::new(), what: What::Gone { rows: count(String::new())? } }); continue }
        // the fields of a table that is gone are gone with it
        if p.gone.iter().any(|x| x.field.is_empty() && x.table == g.table) { continue }
        let (t, f) = (decode(&g.ty), quoted(&g.field));
        let empty = if t.mixed() { format!("LENGTH({f}) = 0") } else if t.num.is_some() { format!("{f} = '0'") } else if t.str.is_some() { format!("{f} = ''") } else if t.date { format!("{f} = 0") } else if t.boolean { format!("{f} = FALSE") } else { format!("substr({f}, 17) = x'{}'", "00".repeat(16)) };
        let empty = if c.is_pg() { empty.replace("x'", "'\\x") } else { empty };
        out.push(Change { object: title(new), field: g.field.clone(), what: What::Gone { rows: count(format!(" WHERE {f} IS NOT NULL AND NOT ({empty})"))? } });
    }
    // of a new object only its name is said, of a new table nothing about its columns
    let made: HashSet<&str> = p.news.iter().filter(|n| n.field.is_empty()).map(|n| n.table.as_str()).collect();
    for n in &p.news {
        let main = cfg.objects[n.object].table();
        if n.table != main && made.contains(main.as_str()) || !n.field.is_empty() && made.contains(n.table.as_str()) { continue }
        out.push(Change { object: title(&n.table), field: n.field.clone(), what: What::New })
    }
    Ok(out)
}

/// Before `migrate` makes what is missing: old tables and columns get their new names and types.
pub fn apply(c: &Db, cfg: &Config, p: &Plan) -> R<()> {
    if !p.moves() { return Ok(()) }
    let there = |t: &str| -> R<Vec<String>> { db::columns(c, t) };
    let known: HashSet<&str> = p.want.iter().chain(&p.gone).map(|w| w.table.as_str()).collect();
    // tables that go with the main one and are not in the configuration by themselves
    let with = |t: &str| -> R<Vec<String>> { let mut v = vec![]; for s in ["Границы", "ФПД", "Изменения"] { let x = format!("{t}_{s}"); if !known.contains(x.as_str()) && !there(&x)?.is_empty() { v.push(s.to_string()) } } Ok(v) };
    let mut touched: HashSet<String> = p.tables.iter().map(|t| t.0.clone()).collect();
    let new_to_old = |t: &str| p.tables.iter().find(|x| x.1 == t).map_or(t.to_string(), |x| x.0.clone());
    touched.extend(p.columns.iter().map(|x| new_to_old(&x.0)).chain(p.types.iter().map(|x| new_to_old(&x.table))));
    // indexes and totals are made anew by `migrate`
    for t in &touched {
        crate::find::forget(c, t)?;
        let mut all = vec![t.clone()];
        all.extend(with(t)?.iter().map(|s| format!("{t}_{s}")));
        for t in all {
            let q = if c.is_pg() { "SELECT indexname::text FROM pg_indexes WHERE schemaname = current_schema() AND tablename = ?1 AND indexname NOT IN (SELECT conname FROM pg_constraint)" } else { "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = ?1 AND sql IS NOT NULL" };
            for r in c.rows(q, &[Sql::Text(c.name(&t))])? { if let Some(Sql::Text(i)) = r.first() { c.batch(&format!("DROP INDEX \"{i}\""))? } }
        }
        if [Kind::Accum, Kind::Ledger].iter().any(|k| t.starts_with(&format!("{}_", k.ru()))) { c.batch(&format!("DROP TABLE IF EXISTS \"{t}_Итоги\"; DROP TABLE IF EXISTS \"{t}_ИтогиСчетов\";"))? }
        if !there("_Колонки")?.is_empty() { c.run("DELETE FROM \"_Колонки\" WHERE \"Таблица\" = ?1", &[Sql::Text(t.clone())])?; }
    }
    // through names nobody has: two may have changed places
    let mut steps = vec![];
    for (i, (a, b, _)) in p.tables.iter().enumerate() {
        if there(a)?.is_empty() { continue }
        for s in with(a)? { steps.push((format!("{a}_{s}"), format!("#t{i}{s}"), format!("{b}_{s}"))) }
        steps.push((a.clone(), format!("#t{i}"), b.clone()));
    }
    for (a, x, _) in &steps { c.batch(&format!("ALTER TABLE \"{a}\" RENAME TO \"{x}\""))? }
    for (i, (_, x, b)) in steps.iter().enumerate() {
        if !there(b)?.is_empty() { aside(c, &format!("ALTER TABLE \"{b}\" RENAME TO"), b, i, "", |n| there(n).map(|v| !v.is_empty()))? }
        c.batch(&format!("ALTER TABLE \"{x}\" RENAME TO \"{b}\""))?;
    }
    let near = |t: &str| -> R<Vec<String>> { let mut v = vec![t.to_string()]; v.extend(with(t)?.iter().map(|s| format!("{t}_{s}"))); Ok(v) };
    let mut steps = vec![];
    for (i, (t, a, b)) in p.columns.iter().enumerate() { for t in near(t)? { if there(&t)?.contains(&c.name(a)) { steps.push((t, a, format!("#c{i}"), b)) } } }
    for (t, a, x, _) in &steps { c.batch(&format!("ALTER TABLE \"{t}\" RENAME COLUMN \"{a}\" TO \"{x}\""))? }
    for (i, (t, _, x, b)) in steps.iter().enumerate() {
        if there(t)?.contains(&c.name(b)) { aside(c, &format!("ALTER TABLE \"{t}\" RENAME COLUMN \"{b}\" TO"), b, i, &new_to_old(t), |n| Ok(there(t)?.contains(&c.name(n))))? }
        c.batch(&format!("ALTER TABLE \"{t}\" RENAME COLUMN \"{x}\" TO \"{b}\""))?;
    }
    let mut n = 0;
    for x in &p.types { for t in near(&x.table)? { if there(&t)?.contains(&c.name(&x.field)) { n += 1; retype(c, cfg, &t, x, &format!("#map{n}"))? } } }
    Ok(())
}
/// What nobody uses any more gives its name to another, and keeps its data under a name of its own.
fn aside(c: &Db, sql: &str, name: &str, i: usize, table: &str, busy: impl Fn(&str) -> R<bool>) -> R<()> {
    let mut n = i;
    let new = loop { let x = format!("{name}~{n}"); if !busy(&x)? { break x } n += 1 };
    c.batch(&format!("{sql} \"{new}\""))?;
    let (set, w) = if table.is_empty() { ("Таблица", String::new()) } else { ("Поле", " AND \"Таблица\" = ?3".to_string()) };
    let mut p = vec![Sql::Text(new), Sql::Text(name.into())];
    if !table.is_empty() { p.push(Sql::Text(table.into())) }
    c.run(&format!("UPDATE \"{TABLE}\" SET \"{set}\" = ?1 WHERE \"{set}\" = ?2{w}"), &p)?;
    Ok(())
}
fn retype(c: &Db, cfg: &Config, t: &str, x: &Turn, map: &str) -> R<()> {
    let (from, f) = (decode(&x.from), &x.field);
    let new = format!("#{f}");
    let old = Field { ty: from.clone(), name: "a".into(), ..x.name.clone() };
    c.batch(&format!("ALTER TABLE \"{t}\" ADD COLUMN {}", db::column(c.is_pg(), &Field { name: new.clone(), ..x.name.clone() })))?;
    // each value is turned once, however many rows have it
    c.batch(&format!("CREATE TEMP TABLE \"{map}\"({} PRIMARY KEY, {})", db::column(c.is_pg(), &old), db::column(c.is_pg(), &Field { name: "b".into(), ..x.name.clone() })))?;
    for r in c.rows(&format!("SELECT DISTINCT \"{f}\" FROM \"{t}\" WHERE \"{f}\" IS NOT NULL"), &[])? { for v in r { let n = turn(cfg, &from, &x.to, &v)?.0; c.run(&format!("INSERT INTO \"{map}\"(\"a\", \"b\") VALUES(?1, ?2)"), &[v, n])?; } }
    c.run(&format!("UPDATE \"{t}\" SET \"{new}\" = (SELECT m.\"b\" FROM \"{map}\" AS m WHERE m.\"a\" = \"{t}\".\"{f}\")"), &[])?;
    c.run(&format!("UPDATE \"{t}\" SET \"{new}\" = ?1 WHERE \"{f}\" IS NULL"), &[db::store(cfg, &x.to, &db::default(&x.to))?])?;
    c.batch(&format!("DROP TABLE \"{map}\"; ALTER TABLE \"{t}\" DROP COLUMN \"{f}\"; ALTER TABLE \"{t}\" RENAME COLUMN \"{new}\" TO \"{f}\""))
}

/// After `migrate`: the base remembers what it is like now. Those that are gone stay in the list, for they may come back.
pub fn note(c: &Db, p: &Plan) -> R<()> {
    if p.same { return Ok(()) }
    c.batch(&format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"Ключ\" TEXT PRIMARY KEY, \"Таблица\" TEXT, \"Поле\" TEXT, \"Вид\" TEXT)"))?;
    // names and types of those that are gone, but not of those that were taken over by their name
    let names: HashSet<(&str, &str)> = p.want.iter().map(|w| (w.table.as_str(), w.field.as_str())).collect();
    let gone: HashSet<&str> = p.gone.iter().map(|g| g.key.as_str()).collect();
    for r in c.rows(&format!("SELECT \"Ключ\", \"Таблица\", \"Поле\" FROM \"{TABLE}\""), &[])? {
        let [Sql::Text(k), Sql::Text(t), Sql::Text(f)] = r.as_slice() else { continue };
        let moved = p.tables.iter().find(|x| x.0 == *t).map(|x| x.1.as_str());
        if !gone.contains(k.as_str()) || names.contains(&(moved.unwrap_or(t), f.as_str())) { c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ключ\" = ?1"), &[r[0].clone()])?; }
        else if let Some(n) = moved { c.run(&format!("UPDATE \"{TABLE}\" SET \"Таблица\" = ?1 WHERE \"Ключ\" = ?2"), &[Sql::Text(n.into()), r[0].clone()])?; }
    }
    let q = format!("INSERT INTO \"{TABLE}\"(\"Ключ\", \"Таблица\", \"Поле\", \"Вид\") VALUES(?1, ?2, ?3, ?4)");
    let t = |s: &str| Sql::Text(s.into());
    for w in &p.want { c.run(&q, &[t(&w.key), t(&w.table), t(&w.field), t(&w.ty)])?; }
    c.run(&q, &[t(ALL), t(""), t(""), t(&p.seal)])?;
    Ok(())
}

/// A copy of a file base beside it, before its data are rewritten. `None`: there is no file.
pub fn backup(c: &Db, path: &str) -> R<Option<String>> {
    if c.is_pg() || path == ":memory:" || path.is_empty() { return Ok(None) }
    let stamp = value::date_text(value::now(), "yyyyMMdd-HHmmss");
    let p = std::path::Path::new(path);
    let name = |k: usize| p.with_file_name(format!("{}.копия-{stamp}{}.db", p.file_stem().unwrap_or_default().to_string_lossy(), if k == 0 { String::new() } else { format!("-{k}") }));
    let to = (0..).map(name).find(|f| !f.exists()).unwrap_or_default().to_string_lossy().into_owned();
    c.run("VACUUM INTO ?1", &[Sql::Text(to.clone())])?;
    Ok(Some(to))
}
