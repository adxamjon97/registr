//! One run of a query for the window that builds it: the base is only read and never brought up to the configuration, values of parameters are typed as text.
use crate::db::{Db, Sql, Stopper};
use crate::interp::{Exc, Interp, Res};
use crate::lexer::{Sym, Tok, Token, lex};
use crate::meta::{Config, Kind, Ty};
use crate::objects::{Named, Obj};
use crate::query::Window;
use crate::value::{self, Value};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

pub struct Ask { pub cfg: Arc<Config>, pub base: String, pub text: String, /** Names without `&` and what was typed for them. */ pub values: Vec<(String, String)> }
/// Rows as a person reads them.
#[derive(Default, Debug)]
pub struct Tried { pub cols: Vec<Col>, pub rows: Vec<Vec<String>>, /** There are more rows than these. */ pub more: bool, pub ms: u128, /** Whether a table was sought by an index; `None`: the database does not say. */ pub index: Option<bool> }
#[derive(Debug, PartialEq)]
pub struct Col { pub name: String, pub number: bool }

impl Tried { pub const MOST: usize = 200; }

/// The base as it stands, for reading only: it is not brought up to the configuration. `begun` takes what can stop it.
pub(crate) fn opened(cfg: &Arc<Config>, base: &str, begun: impl FnOnce(Stopper)) -> Result<Interp, String> {
    let far = base.contains("://");
    if !far && !Path::new(base).exists() { return Err(t!("Базы ещё нет: F5 создаст её").into()) }
    let db = if far { Db::open(base)? } else { Db::look(base)? };
    let plan = crate::shape::plan(&db, cfg)?;
    if !crate::shape::changes(&db, cfg, &plan)?.is_empty() { return Err(t!("База отстала от конфигурации: F5 обновит её").into()) }
    // temporary tables stand beside the base, and a connection that only reads has no place for them; `only_read` keeps the base itself
    let db = if far { db } else { drop(db); Db::open(base)? };
    begun(db.stopper());
    Ok(Interp::around(cfg.clone(), db, crate::jobs::Here::new(base), None))
}
/// Runs the query and gives the rows of its last part. `begun` takes what can stop it.
pub fn run(ask: &Ask, begun: impl FnOnce(Stopper)) -> Result<Tried, String> {
    let i = opened(&ask.cfg, &ask.base, begun)?;
    crate::mcp_tools::only_read(&i, || i.freely(|| tried(&i, ask))).map_err(|x| if crate::db::stopped(&x.to_string()) { t!("Прервано").to_string() } else { x.to_string() })
}
fn tried(i: &Interp, ask: &Ask) -> Res<Tried> {
    let tokens = lex(&ask.text, true)?;
    let values = ask.values.iter().map(|(n, t)| { let s = Sym::new(n); Ok(Named { value: given(i, &tokens, &s, t)?, name: s.name, low: s.low }) }).collect::<Res<Vec<_>>>()?;
    let values = Rc::new(Obj::Struct(RefCell::new(values)));
    let start = Instant::now();
    let window = || Window::Rows(0, Tried::MOST as u64 + 1);
    let (mut rows, _) = i.piece(&ask.text, &values, window())?;
    let ms = start.elapsed().as_millis();
    let more = rows.rows.len() > Tried::MOST;
    rows.rows.truncate(Tried::MOST);

    let index = if i.db.is_pg() { None } else { *i.db.caught.borrow_mut() = Some(vec![]); let _ = i.piece(&ask.text, &values, window()); let sql = i.db.caught.borrow_mut().take().unwrap_or_default(); indexed(&i.db, &sql) };
    let names = i.texts_of(rows.rows.iter().flatten())?;
    let text = |v: &Value| -> Res<String> {
        Ok(match v {
            Value::Null | Value::Undefined => String::new(),
            Value::Bool(b) => (if *b { t!("Да") } else { t!("Нет") }).into(),
            Value::Num(n) => value::num_text(*n, None, "\u{a0}", ","),
            Value::Date(d) => value::date_text(*d, if d % value::DAY == 0 { "dd.MM.yyyy" } else { "dd.MM.yyyy HH:mm:ss" }),
            Value::Ref(m, id) => match names.get(&(*m, *id)) { Some(t) => t.clone(), None => i.text(v)? },
            v => i.text(v)?,
        })
    };
    let shown = rows.rows.iter().map(|r| r.iter().map(text).collect()).collect::<Res<_>>()?;
    Ok(Tried { cols: rows.cols.iter().map(|(name, ty)| Col { name: name.clone(), number: ty.num.is_some() && ty.count() == 1 }).collect(), rows: shown, more, ms, index })
}
/// What SQLite says of the way it goes: a search by an index, or only whole tables.
fn indexed(db: &Db, sql: &[(String, Vec<Sql>)]) -> Option<bool> {
    db.still.set(false);
    let plans: Vec<String> = sql.iter().filter_map(|(s, p)| db.rows(&format!("EXPLAIN QUERY PLAN {s}"), p).ok()).flatten().filter_map(|r| if let Some(Sql::Text(t)) = r.into_iter().next_back() { Some(t) } else { None }).collect();
    db.still.set(true);
    let any = |f: fn(&str) -> bool| plans.iter().any(|x| f(x));
    if any(|x| x.starts_with("SEARCH")) { Some(true) } else { any(|x| x.starts_with("SCAN") && !x.contains("CONSTANT")).then_some(false) }
}

// ---- values

/// The type of a parameter, by the field that it is compared with, and whether it stands in a list `В (&П)`.
fn kind(cfg: &Config, t: &[Token], name: &Sym) -> (Option<Ty>, bool) {
    let sign = |k: usize, s: &str| matches!(t.get(k).map(|t| &t.tok), Some(Tok::P(p)) if *p == s);
    let word = |k: usize| if let Some(Tok::Ident(s)) = t.get(k).map(|t| &t.tok) { Some(s) } else { None };
    let tables: Vec<usize> = (0..t.len()).filter(|k| sign(k + 1, ".") && !(*k > 0 && sign(k - 1, "."))).filter_map(|k| cfg.find(Kind::by_word(crate::query::ru(&word(k)?.low))?, &word(k + 2)?.low)).collect();
    for k in (2..t.len()).filter(|k| sign(k - 1, "&") && word(*k).is_some_and(|w| w.low == name.low)) {
        let list = sign(k - 2, "(") && k > 3 && word(k - 3).is_some_and(|w| matches!(&*w.low, "в" | "in" | "иерархии" | "hierarchy"));
        let mut at = if list { k - 3 } else { k - 2 };
        while at > 0 && word(at).is_some_and(|w| matches!(&*w.low, "в" | "in" | "не" | "not" | "иерархии" | "hierarchy" | "между" | "between" | "и" | "and")) || at > 0 && ["=", "<", ">", "<=", ">=", "<>"].iter().any(|s| sign(at, s)) { at -= 1 }
        let Some(field) = word(at) else { continue };
        let ty = tables.iter().find_map(|o| { let f = &cfg.objects[*o].fields; crate::meta::place(f, &field.low).map(|n| f[n].ty.clone()).or_else(|| cfg.objects[*o].tabs.iter().find_map(|t| crate::meta::place(&t.fields, &field.low).map(|n| t.fields[n].ty.clone()))) });
        if ty.is_some() || list { return (ty, list) }
    }
    (None, false)
}
pub(crate) fn given(i: &Interp, t: &[Token], name: &Sym, typed: &str) -> Res {
    let (ty, list) = kind(&i.cfg, t, name);
    if !list { return read(i, ty.as_ref(), typed.trim()) }
    Ok(Value::obj(Obj::Array(RefCell::new(typed.split(';').map(str::trim).filter(|x| !x.is_empty()).map(|x| read(i, ty.as_ref(), x)).collect::<Res<_>>()?))))
}
/// `31.01.2026 12:30`
fn day(x: &str) -> Option<i64> {
    let n: Vec<&str> = x.split(|c: char| matches!(c, '.' | ' ' | ':')).filter(|x| !x.is_empty()).collect();
    let [d, m, y, rest @ ..] = &n[..] else { return None };
    if y.len() != 4 || n.iter().any(|x| !x.bytes().all(|b| b.is_ascii_digit())) { return None }
    let time: String = rest.iter().map(|x| format!("{x:0>2}")).collect();
    value::parse_date(&format!("{y}{m:0>2}{d:0>2}{}", if time.is_empty() { time } else { format!("{time:0<6}") }))
}
fn read(i: &Interp, ty: Option<&Ty>, x: &str) -> Res {
    if x.is_empty() { return Ok(Value::Undefined) }
    let fits = |f: fn(&Ty) -> bool| ty.is_none_or(|t| t.any || f(t));
    if fits(|t| t.boolean) { match x.to_lowercase().as_str() { "да" | "истина" | "ha" | "yes" | "true" => return Ok(Value::Bool(true)), "нет" | "ложь" | "yoq" | "yöq" | "no" | "false" => return Ok(Value::Bool(false)), _ => {} } }
    if fits(|t| t.date) { if let Some(d) = day(x) { return Ok(Value::Date(d)) } }
    if fits(|t| t.num.is_some()) { if let Ok(n) = x.replace([' ', '\u{a0}'], "").replace(',', ".").parse() { return Ok(Value::Num(n)) } }
    let Some(ty) = ty else { return Ok(Value::str(x)) };

    let low = x.to_lowercase();
    for m in &ty.refs {
        let o = i.meta(*m);
        let table = format!("{}.{}", o.kind.ru(), o.name);
        if let Some(v) = o.values.iter().find(|v| v.0.to_lowercase() == low || v.1.to_lowercase() == low) { if let Some(v) = one(i, &format!("ВЫБРАТЬ ЗНАЧЕНИЕ({table}.{})", v.0), x)? { return Ok(v) } }
        for f in ["Наименование", "Номер", "Код"].iter().filter(|f| o.field(&f.to_lowercase()).is_some_and(|k| o.fields[k].ty.str.is_some())) { if let Some(v) = one(i, &format!("ВЫБРАТЬ ПЕРВЫЕ 1 Т.Ссылка ИЗ {table} КАК Т ГДЕ Т.{f} = &Значение"), x)? { return Ok(v) } }
    }
    if ty.any || ty.str.is_some() { return Ok(Value::str(x)) }
    Err(Exc::from(t!("Значение «{x}» не найдено", x)))
}
/// The first value that a query gives.
fn one(i: &Interp, text: &str, x: &str) -> Res<Option<Value>> {
    let s = Sym::new("Значение");
    let with = Rc::new(Obj::Struct(RefCell::new(vec![Named { name: s.name, low: s.low, value: Value::str(x) }])));
    Ok(i.query(text, &with)?.pop().and_then(|r| r.rows.into_iter().next()?.into_iter().next()))
}
