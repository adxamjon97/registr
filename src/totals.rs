//! Monthly totals of registers. Beside the records of a register there is a table with one row for a month and all the details a
//! virtual table may show: sums of the resources and the number of records. In accumulation registers the details are the kind of
//! movement and the dimensions; in accounting ones the side, the account, its subcontos and the dimensions. A virtual table takes
//! whole months from it and only the edges of its period from the records, so a balance does not read all that was ever written.
//! Turnovers between two accounts have a table of their own, without subcontos: it is small, since accounts are few.
use crate::db::{Db, R, Sql};
use crate::meta::{Field, Kind, MetaObj, Role};

pub const MONTH: &str = "месяц";
/// The side of an account a row is about: 0 debit, 1 credit. Names of a configuration have no such sign.
pub const SIDE: &str = "#side";
const COUNT: &str = "#n";
pub fn table(m: &MetaObj) -> String { format!("{}_Итоги", m.table()) }
/// Turnovers between accounts: the columns are named as in the records.
pub fn pairs(m: &MetaObj) -> String { format!("{}_ИтогиСчетов", m.table()) }
/// The tables of totals of a register, and whether it is `pairs`.
pub fn tables(m: &MetaObj) -> Vec<(String, bool)> {
    let mut v = vec![];
    if has(m) { v.push((table(m), false)); if m.kind == Kind::Ledger && m.double { v.push((pairs(m), true)) } }
    v
}
pub fn has(m: &MetaObj) -> bool {
    (m.kind == Kind::Accum || m.kind == Kind::Ledger && m.chart.is_some()) && ["период", "активность"].iter().all(|f| m.field(f).is_some()) && m.fields.iter().any(|f| f.role == Role::Res)
        // an index of PostgreSQL has no more columns; such a register is read by its records
        && m.fields.iter().filter(|f| f.side != "Кт" && matches!(f.role, Role::Dim | Role::Sub)).count() <= 28
}
fn quoted(n: &str) -> String { format!("\"{n}\"") }

/// A column: its name, the type of the field it is taken from (`None`: a side), and what it is in a record, for each side.
struct Col<'a> { name: String, of: Option<&'a Field>, from: Vec<String> }
/// What makes a row its own, and the resources.
fn columns(m: &MetaObj, pairs: bool) -> (Vec<Col<'_>>, Vec<Col<'_>>) {
    let double = m.kind == Kind::Ledger && m.double && !pairs;
    let sides: &[&str] = if double { &["Дт", "Кт"] } else { &[""] };
    // a field that each side has is seen once, by its name without the side
    let once = |f: &&Field| pairs || f.side != "Кт";
    let col = |f: &'_ Field| -> (String, Vec<String>) { if pairs || f.side.is_empty() { (f.name.clone(), vec![quoted(&f.name); sides.len()]) } else { let n = f.name.replacen("Дт", "", 1); let b = f.base(); (if f.role == Role::Std || f.role == Role::Sub { n.clone() } else { b.to_string() }, sides.iter().map(|s| quoted(&if f.role == Role::Std || f.role == Role::Sub { f.name.replacen("Дт", s, 1) } else { format!("{b}{s}") })).collect()) } };
    let mut keys = vec![];
    for f in m.fields.iter().filter(once) {
        let take = match f.role { Role::Dim => true, Role::Sub => m.kind == Kind::Ledger && !pairs, Role::Std => f.low == "период" || f.low == "виддвижения" && (m.kind == Kind::Ledger || m.balance) || m.kind == Kind::Ledger && matches!(f.low.as_str(), "счет" | "счетдт" | "счеткт"), _ => false };
        if !take { continue }
        let (name, from) = col(f);
        keys.push(match f.low.as_str() {
            "период" => Col { from: from.iter().map(|x| format!("date_trunc({x}, '{MONTH}')")).collect(), name, of: Some(f) },
            "виддвижения" if m.kind == Kind::Ledger => Col { name: SIDE.into(), of: None, from: vec![format!("CASE {} WHEN '0' THEN 0 ELSE 1 END", from[0])] },
            _ => Col { name, of: Some(f), from },
        });
    }
    if double { keys.insert(1, Col { name: SIDE.into(), of: None, from: vec!["0".into(), "1".into()] }) }
    (keys, m.fields.iter().filter(once).filter(|f| f.role == Role::Res).map(|f| { let (name, from) = col(f); Col { name, of: Some(f), from } }).collect())
}
/// What tells rows apart. A subconto an account does not have is NULL, and no NULL is the same as another for an index.
fn unique(keys: &[Col]) -> String {
    keys.iter().map(|k| {
        let n = quoted(&k.name);
        let Some(f) = k.of.filter(|f| f.role == Role::Sub) else { return n };
        let t = &f.ty;
        // no value is kept as one zero byte
        let empty = if t.mixed() || !t.refs.is_empty() { return format!("COALESCE({n}, x'00')") } else if t.num.is_some() { "0" } else if t.str.is_some() { "''" } else if t.boolean { "FALSE" } else { "0" };
        let order = if t.str.is_some() { " COLLATE WORDS" } else { "" };
        format!("COALESCE({n}, {empty}){order},({n} IS NULL)")
    }).collect::<Vec<_>>().join(",")
}

/// SQL that adds (or takes away) records under a condition to the totals.
fn flow(m: &MetaObj, of: &(String, bool), w: &str, away: bool) -> String {
    let (rows, set) = sums(m, of, w, away);
    format!("{rows} ON CONFLICT({}) DO UPDATE SET {}", unique(&columns(m, of.1).0), set.join(","))
}
/// SQL that writes sums of records under a condition into the table of totals, and what is to be done with a row that is there already.
fn sums(m: &MetaObj, (t, pairs): &(String, bool), w: &str, away: bool) -> (String, Vec<String>) {
    let (keys, sums) = columns(m, *pairs);
    let names: Vec<String> = keys.iter().map(|k| quoted(&k.name)).collect();
    let arms: Vec<String> = (0..keys[0].from.len()).map(|s| format!("SELECT {} FROM \"{}\" WHERE \"Активность\" = TRUE AND ({w})", keys.iter().chain(&sums).map(|c| format!("{} AS \"{}\"", c.from[s], c.name)).collect::<Vec<_>>().join(","), m.table())).collect();
    let (mut into, mut from, mut set) = (names.clone(), names.clone(), vec![]);
    for c in &sums {
        let n = quoted(&c.name);
        from.push(if away { format!("dec_sub('0', dec_sum({n}))") } else { format!("dec_sum({n})") });
        set.push(format!("{n} = dec_add(\"{t}\".{n}, excluded.{n})"));
        into.push(n);
    }
    from.push(format!("{}COUNT(*)", if away { "-" } else { "" }));
    into.push(quoted(COUNT));
    set.push(format!("\"{COUNT}\" = \"{t}\".\"{COUNT}\" + excluded.\"{COUNT}\""));
    (format!("INSERT INTO \"{t}\"({}) SELECT {} FROM ({}) AS x WHERE TRUE GROUP BY {}", into.join(","), from.join(","), arms.join(" UNION ALL "), names.join(",")), set)
}
/// Before records under a condition go away. `false`: there are none, as when a new document is posted, and there is nothing to delete.
pub fn take(c: &Db, m: &MetaObj, w: &str, p: &[Sql]) -> R<bool> {
    let all = tables(m);
    if !all.is_empty() && c.rows(&format!("SELECT 1 FROM \"{}\" WHERE {w} LIMIT 1", m.table()), p)?.is_empty() { return Ok(false) }
    for t in all { c.run(&flow(m, &t, w, true), p)?; }
    crate::columns::touch(c, m, w, p)?;
    Ok(true)
}
/// After records under a condition are written. `old`: some were taken away before, and rows nobody has records for are left out.
pub fn give(c: &Db, m: &MetaObj, w: &str, p: &[Sql], old: bool) -> R<()> { for t in tables(m) { c.run(&flow(m, &t, w, false), p)?; } crate::columns::touch(c, m, w, p)?; if old { clean(c, m)? } Ok(()) }
pub fn clean(c: &Db, m: &MetaObj) -> R<()> { for (t, _) in tables(m) { c.run(&format!("DELETE FROM \"{t}\" WHERE \"{COUNT}\" = 0"), &[])?; } Ok(()) }

/// Makes the table when it is not there or its register has other fields now. `again`: counts the totals anew in any case.
pub fn build(c: &Db, m: &MetaObj, of: &(String, bool), have: &[String], again: bool, column: impl Fn(&Field) -> String) -> R<()> {
    let t = &of.0;
    let (keys, resources) = columns(m, of.1);
    let mut want: Vec<&str> = keys.iter().chain(&resources).map(|k| k.name.as_str()).collect();
    want.push(COUNT);
    if !again && have.len() == want.len() && want.iter().all(|w| have.contains(&c.name(w))) { return Ok(()) }
    let cols: Vec<String> = keys.iter().chain(&resources).map(|k| match k.of { Some(f) => column(&Field { name: k.name.clone(), ..f.clone() }), None => format!("\"{}\" BIGINT", k.name) }).collect();
    c.batch(&format!("DROP TABLE IF EXISTS \"{t}\"; CREATE TABLE \"{t}\"({}, \"{COUNT}\" BIGINT);", cols.join(",")))?;
    // indexes come after the rows: sorted at once they are written from end to end, and row by row a big register would read its disk all over
    c.run(&sums(m, of, "1=1", false).0, &[])?;
    c.batch(&format!("CREATE UNIQUE INDEX \"{t}_k\" ON \"{t}\"({}); CREATE INDEX \"{t}_0\" ON \"{t}\"(\"{COUNT}\") WHERE \"{COUNT}\" = 0;", unique(&keys)))?;
    // by an item or an account, whatever the month: what a check of the balance asks for
    let dims: Vec<String> = keys.iter().filter(|k| k.name != SIDE && k.of.is_some_and(|f| !matches!(f.low.as_str(), "период" | "виддвижения")) && !k.name.starts_with("ВидСубконто")).take(8).map(|k| quoted(&k.name)).collect();
    if !dims.is_empty() { c.batch(&format!("CREATE INDEX \"{t}_d\" ON \"{t}\"({});", dims.join(",")))? }
    Ok(())
}

/// How many rows of the totals differ from what the records give. Nothing is changed: the sums go into a temporary table.
pub(crate) fn differences(c: &Db, m: &MetaObj, of: &(String, bool), column: impl Fn(&Field) -> String) -> R<i64> {
    const FRESH: &str = "Сверка";
    let (keys, resources) = columns(m, of.1);
    let cols: Vec<String> = keys.iter().chain(&resources).map(|k| match k.of { Some(f) => column(&Field { name: k.name.clone(), ..f.clone() }), None => format!("\"{}\" BIGINT", k.name) }).collect();
    c.batch(&format!("DROP TABLE IF EXISTS \"{FRESH}\"; CREATE TEMP TABLE \"{FRESH}\"({}, \"{COUNT}\" BIGINT);", cols.join(",")))?;
    c.run(&sums(m, &(FRESH.into(), of.1), "1=1", false).0, &[])?;
    let names: Vec<String> = keys.iter().chain(&resources).map(|k| quoted(&k.name)).chain([quoted(COUNT)]).collect();
    let rows = |table: &str| format!("SELECT {} FROM \"{table}\" WHERE \"{COUNT}\" <> 0", names.join(","));
    let missing = |left: &str, right: &str| -> R<i64> { Ok(match c.rows(&format!("SELECT COUNT(*) FROM ({} EXCEPT {}) AS d", rows(left), rows(right)), &[])?.into_iter().flatten().next() { Some(Sql::Int(n)) => n, _ => 0 }) };
    let found = missing(&of.0, FRESH)?.max(missing(FRESH, &of.0)?);
    c.batch(&format!("DROP TABLE \"{FRESH}\""))?;
    Ok(found)
}

/// The end of a period as a query gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge { pub at: i64, /** The date itself belongs to the period. */ pub with: bool, /** A place among the records of one second. */ pub moment: bool }
/// Which months are taken from the totals (`from ≤ month < to`, `before`: and those before it) and which records are read.
#[derive(Debug, PartialEq)]
pub struct Split { pub months: String, pub records: Vec<String> }
/// `low`, `high`: `None` when there is no such edge. `open`: records before `low` are needed, too, only as a sum. `fine`: within the period every record is needed.
pub fn split(low: Option<Edge>, high: Option<Edge>, open: bool, fine: bool) -> Option<Split> {
    let start = |d: i64| crate::value::trunc(d, MONTH);
    if low.is_some_and(|l| l.moment) { return None }
    let from = match low { Some(l) => Some(if l.with { l.at } else { l.at + 1 }), None => None };
    // whole months end not later than this
    let end = match high { Some(h) => Some(start(if h.with && !h.moment { h.at + 1 } else { h.at })?), None => None };
    let p = |s: String| format!("r.\"Период\" {s}");
    let mut records = vec![];
    let after = |records: &mut Vec<String>, end: Option<i64>| if let Some(e) = end { records.push(p(format!(">= {e}"))) };
    let Some(from) = from else {
        if fine { return None }
        after(&mut records, end);
        return Some(Split { months: end.map_or("1=1".into(), |e| p(format!("< {e}"))), records })
    };
    let first = start(from)?;
    let whole = if first == from { from } else { crate::value::next_period(from, MONTH)? };
    let some = !fine && end.is_none_or(|e| whole < e);
    if !some {
        if !open { return None }
        let cut = end.map_or(first, |e| e.min(first));
        return Some(Split { months: p(format!("< {cut}")), records: vec![p(format!(">= {cut}"))] })
    }
    if from < whole { records.push(format!("{} AND {}", p(format!(">= {}", if open { first } else { from })), p(format!("< {whole}")))) }
    after(&mut records, end);
    let last = end.map_or(String::new(), |e| format!(" AND {}", p(format!("< {e}"))));
    let months = p(format!(">= {whole}"));
    Some(Split { months: format!("{}{last}", if open { if first == whole { "1=1".into() } else { format!("({} OR {months})", p(format!("< {first}"))) } } else { months }), records })
}
