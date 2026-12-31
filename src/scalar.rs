//! Functions of the query language that work on one row: mathematics, parts of texts, numbers of references. Both databases must give the same answer,
//! and where they have none of their own they get one here.
use super::*;
use crate::db::{mark, num_sql, unmark, dec, user};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, MathematicalOps};

/// A function of a number that has no exact answer: its name, the one in PostgreSQL.
type Real = (&'static str, &'static str, fn(f64) -> f64);
const REAL: [Real; 10] = [("acos", "acos", f64::acos), ("asin", "asin", f64::asin), ("atan", "atan", f64::atan), ("cos", "cos", f64::cos), ("sin", "sin", f64::sin),
    ("tan", "tan", f64::tan), ("exp", "exp", f64::exp), ("log", "ln", f64::ln), ("log10", "log", f64::log10), ("sqrt", "sqrt", f64::sqrt)];
/// Fifteen digits: as many as every computer gives alike.
fn exact(x: f64) -> Option<Decimal> { if !x.is_finite() { return None } let t = format!("{x:.14e}"); if x.abs() < 1e-28 { return Some(Decimal::ZERO) } Decimal::from_scientific(&t).ok().map(|d| d.normalize()) }
fn real(f: fn(f64) -> f64, x: Decimal) -> Option<Decimal> { exact(f(x.to_f64()?)) }
/// A whole power is counted exactly while it fits.
fn power(x: Decimal, y: Decimal) -> Option<Decimal> {
    if let Some(r) = y.to_i64().filter(|n| y.is_integer() && (0..=1000).contains(n)).and_then(|n| x.checked_powi(n)) { return Some(r.normalize()) }
    exact(x.to_f64()?.powf(y.to_f64()?))
}
/// The same by its name for the totals, which are counted without the database.
pub(super) fn count(f: &str, a: &[Decimal]) -> Option<Option<Decimal>> {
    Some(match (f, a) {
        ("pow", [x, y]) => power(*x, *y),
        ("цел" | "int", [x]) => Some(x.trunc()),
        (f, [x]) => { let r = REAL.iter().find(|r| r.0 == f)?; real(r.2, *x) }
        _ => return None,
    })
}
/// The place from which `n` letters are taken begins with one; letters before the text take their part of `n`.
fn part(s: &str, from: i64, n: i64) -> String { let end = from.saturating_add(n.max(0)); s.chars().skip((from - 1).max(0) as usize).take((end - from.max(1)).max(0) as usize).collect() }

pub(crate) fn register(c: &Connection) -> rusqlite::Result<()> {
    let f = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    // may fail: SQLite would count one of constants before `CASE` has checked them
    let late = FunctionFlags::SQLITE_UTF8;
    let bad = |f: &str| user(&format!("{}: функция не определена для этого числа", f.to_uppercase()));
    for (n, _, op) in REAL { c.create_scalar_function(format!("real_{n}").as_str(), 1, late, move |x| dec(x, 0)?.map(|x| real(op, x).map(num_sql).ok_or_else(|| bad(n))).transpose())?; }
    c.create_scalar_function("real_pow", 2, late, move |x| Ok(match (dec(x, 0)?, dec(x, 1)?) { (Some(a), Some(b)) => Some(power(a, b).map(num_sql).ok_or_else(|| bad("pow"))?), _ => None }))?;
    c.create_scalar_function("dec_int", 1, f, |x| Ok(dec(x, 0)?.map(|d| num_sql(d.trunc()))))?;
    c.create_scalar_function("text_part", 3, f, |x| Ok(match (x.get::<Option<String>>(0)?, dec(x, 1)?, dec(x, 2)?) {
        (Some(s), Some(a), Some(n)) => Some(part(&s, a.trunc().to_i64().unwrap_or(0), n.trunc().to_i64().unwrap_or(0))),
        _ => None,
    }))?;
    c.create_scalar_function("text_end", 2, f, |x| Ok(match (x.get::<Option<String>>(0)?, dec(x, 1)?) {
        (Some(s), Some(n)) => { let all = s.chars().count(); Some(s.chars().skip(all.saturating_sub(n.trunc().to_i64().unwrap_or(0).max(0) as usize)).collect::<String>()) }
        _ => None,
    }))?;
    c.create_scalar_function("date_make", 6, late, |x| {
        let mut n = [0i64; 6];
        for (i, n) in n.iter_mut().enumerate() { match dec(x, i)? { Some(d) => *n = d.trunc().to_i64().unwrap_or(-1), None => return Ok(None) } }
        if n.iter().any(|n| !(0..=9999).contains(n)) { return Err(user("ДАТАВРЕМЯ: неверная дата")) }
        crate::value::parse_date(&format!("{:04}{:02}{:02}{:02}{:02}{:02}", n[0], n[1], n[2], n[3], n[4], n[5])).map(Some).ok_or_else(|| user("ДАТАВРЕМЯ: неверная дата"))
    })?;
    c.create_scalar_function("uuid_of", 1, f, |x| Ok(match x.get_raw(0) {
        ValueRef::Blob(b) if b.len() == 32 => { let mut id = [0; 16]; id.copy_from_slice(&b[16..]); Some(mark('I', &crate::value::uuid(&id).text())) }
        _ => None,
    }))?;
    c.create_scalar_function("data_size", 1, f, |x| Ok(match x.get_raw(0) {
        ValueRef::Null => None,
        ValueRef::Blob(b) if b.len() == 32 => Some(16),
        ValueRef::Blob([b'V', b @ ..]) => Some(b.len() as i64),
        ValueRef::Blob(b) => Some(unmark(b).map_or(0, |(k, s)| size(k, s))),
        _ => return Err(user("неверный тип значения")),
    }))
}
fn size(kind: char, s: &str) -> i64 { match kind { 'S' => s.encode_utf16().count() as i64 * 2, 'D' => 8, 'B' => 1, 'I' => 16, _ => s.len() as i64 } }

/// The same for PostgreSQL.
#[cfg(feature = "postgres")]
pub(crate) fn setup() -> String {
    let mut o = String::new();
    let mut add = |head: &str, body: &str| o += &format!("CREATE OR REPLACE FUNCTION {head} LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT {body} $$;\n");
    // a number out of a computer one has fifteen digits
    for (n, own, _) in REAL { add(&format!("real_{n}(numeric) RETURNS numeric"), &format!("{own}($1::float8)::numeric")); }
    add("real_pow(numeric, numeric) RETURNS numeric", "CASE WHEN $2 = trunc($2) AND $2 BETWEEN 0 AND 1000 THEN trim_scale(power($1, $2)) ELSE power($1::float8, $2::float8)::numeric END");
    add("dec_int(numeric) RETURNS numeric", "trunc($1)");
    add("text_part(text, numeric, numeric) RETURNS text", "substr($1, trunc($2)::integer, greatest(trunc($3)::integer, 0)) WHERE $3 IS NOT NULL");
    add("text_end(text, numeric) RETURNS text", "right($1, greatest(trunc($2)::integer, 0)) WHERE $2 IS NOT NULL");
    add("date_make(numeric, numeric, numeric, numeric, numeric, numeric) RETURNS bigint", "ts_date(make_timestamp(trunc($1)::int, trunc($2)::int, trunc($3)::int, trunc($4)::int, trunc($5)::int, trunc($6)::int))");
    add("uuid_of(bytea) RETURNS bytea", "CASE WHEN octet_length($1) = 32 THEN mark('I' || encode(substr($1, 17), 'hex')::uuid::text) END");
    add("text_size(text) RETURNS bigint", "2 * (length($1) + length(regexp_replace($1 COLLATE \"C\", '[^\\U00010000-\\U0010FFFF]', '', 'g')))::bigint");
    add("data_size(bytea) RETURNS bigint", "CASE octet_length($1) WHEN 0 THEN 0 WHEN 32 THEN 16 ELSE CASE chr(get_byte($1, 0)) WHEN 'V' THEN octet_length($1) - 1 WHEN 'S' THEN text_size(unmark($1, 'S')) WHEN 'D' THEN 8 WHEN 'B' THEN 1 WHEN 'I' THEN 16 ELSE octet_length(unmark($1, chr(get_byte($1, 0)))) END END");
    o
}

/// A function by the types of its parameters; `None`: there is none with such a name and so many of them.
pub(super) fn call(f: &str, x: &[(String, Ty)], icu: &str) -> R<Option<(String, Ty)>> {
    let unfit = |i: usize, what: &str| format!("Запрос: функция «{f}»: параметр {} не {what}{}", i + 1, if x[i].1.mixed() { ", нужно ВЫРАЗИТЬ" } else { "" });
    let nothing = |t: &Ty| *t == Ty::default();
    let s = |i: usize| -> R<&str> { let t = &x[i].1; if t.str.is_some() && t.count() == 1 && !t.any || nothing(t) { Ok(&x[i].0) } else { Err(unfit(i, "строка")) } };
    let n = |i: usize| -> R<&str> { let t = &x[i].1; if number(t) || nothing(t) { Ok(&x[i].0) } else { Err(unfit(i, "число")) } };
    // SQLite keeps numbers as texts
    let int = |x: String| if icu.is_empty() { format!("CAST({x} AS TEXT)") } else { x };
    let (text, whole) = (Ty::text(0), Ty::num(0));
    // PostgreSQL looks for a part of a text only by its bytes
    let exact = if icu.is_empty() { "" } else { " COLLATE \"C\"" };
    Ok(Some(match (f, x.len()) {
        ("подстрока", 3) => (format!("text_part({}, {}, {})", s(0)?, n(1)?, n(2)?), text),
        ("лев" | "левое", 2) => (format!("text_part({}, '1', {})", s(0)?, n(1)?), text),
        ("прав" | "правое", 2) => (format!("text_end({}, {})", s(0)?, n(1)?), text),
        ("врег", 1) => (format!("upper({}{icu})", s(0)?), text),
        ("нрег", 1) => (format!("lower({}{icu})", s(0)?), text),
        ("сокрлп", 1) => (format!("trim({})", s(0)?), text),
        ("сокрл" | "triml", 1) => (format!("ltrim({})", s(0)?), text),
        ("сокрп" | "trimr", 1) => (format!("rtrim({})", s(0)?), text),
        ("длинастроки", 1) => (int(format!("length({})", s(0)?)), whole),
        ("стрнайти", 2) => (int(format!("{}({}{exact}, {})", if icu.is_empty() { "instr" } else { "strpos" }, s(0)?, s(1)?)), whole),
        ("стрзаменить", 3) => (format!("replace({}{exact}, {}, {})", s(0)?, s(1)?, s(2)?), text),
        ("цел" | "int", 1) => (format!("dec_int({})", n(0)?), whole),
        ("pow", 2) => (format!("real_pow({}, {})", n(0)?, n(1)?), Ty::num(10)),
        (f, 1) if REAL.iter().any(|r| r.0 == f) => (format!("real_{f}({})", n(0)?), Ty::num(10)),
        ("датавремя", 3..=6) => { let mut p: Vec<&str> = (0..x.len()).map(&n).collect::<R<_>>()?; p.resize(6, "'0'"); (format!("date_make({})", p.join(", ")), Ty::date()) }
        ("уникальныйидентификатор" | "uuid", 1) => {
            if x[0].1.refs.is_empty() && !nothing(&x[0].1) { return Err(unfit(0, "ссылка")) }
            (format!("uuid_of({})", x[0].0), Ty { any: true, ..Ty::default() })
        }
        ("размерхранимыхданных" | "storeddatasize", 1) => {
            let (v, t) = &x[0];
            let is = |k: &str| format!("CASE WHEN {v} IS NOT NULL THEN {k} END");
            (int(if t.any || t.mixed() || !t.refs.is_empty() { format!("data_size({v})") } else if t.str.is_some() { if icu.is_empty() { format!("data_size(mix_s({v}))") } else { format!("text_size({v})") } }
                else if t.num.is_some() { if icu.is_empty() { format!("length({v})") } else { format!("length(trim_scale({v})::text)") } } else if t.date { is("8") } else { is("1") }), whole)
        }
        _ => return Ok(None),
    }))
}
