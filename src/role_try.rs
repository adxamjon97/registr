//! A restriction of a role is tried before it is saved: as a query, without a base, and on the rows of the base that is open in the configurator.
//! Nothing is written: the base only reads, and the module that sets session parameters runs in the safe mode: outside of the temporary folder it opens no files, no addresses and no programs.
use crate::db::{Db, Stopper};
use crate::interp::{Interp, Res};
use crate::lexer::{Sym, lex};
use crate::meta::{Config, Kind};
use crate::objects::Obj;
use crate::query_check::Checker;
use crate::rights::Role;
use crate::value::Value;
use std::path::Path;
use std::sync::Arc;

/// `role`: the whole text of the rights, `object`: `Catalog.Товары`, `text`: the restriction, `values`: what was typed for session parameters.
pub struct Ask { pub cfg: Arc<Config>, pub base: String, pub role: String, pub object: String, pub text: String, pub values: Vec<(String, String)> }
/// A session parameter that the restriction asks for.
#[derive(Clone, PartialEq, Debug)]
pub struct Param { pub name: String, /** How a person reads its value; `None`: it is not set. */ pub value: Option<String> }
#[derive(Clone, PartialEq, Debug)]
pub struct Tried { /** Rows that are seen, and all of them; `None`: some parameter is not set. */ pub rows: Option<(u64, u64)>, pub params: Vec<Param> }

/// The number of the object that a path of rights names.
pub fn object(cfg: &Config, path: &str) -> Option<usize> { let mut p = path.split('.'); cfg.find(Kind::by_tag(p.next()?)?, &p.next()?.to_lowercase()) }

/// Instructions of the preprocessor of restrictions.
const ORDERS: [&str; 20] = ["если", "if", "тогда", "then", "иначеесли", "elsif", "elseif", "иначе", "else", "конецесли", "endif", "параметр", "parameter", "имятекущейтаблицы", "currenttablename", "текущаятаблица", "currenttable", "имятекущегоправадоступа", "currentaccessrightname", "currentaccessright"];
/// Words after `sign` outside of strings and remarks, each one once.
fn words(text: &str, sign: char) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i, mut quoted) = (Vec::<String>::new(), 0, false);
    while i < c.len() {
        if c[i] == '"' { quoted = !quoted }
        if !quoted && c[i] == '/' && c.get(i + 1) == Some(&'/') { while i < c.len() && c[i] != '\n' { i += 1 } continue }
        if !quoted && c[i] == sign {
            let w: String = c[i + 1..].iter().take_while(|x| x.is_alphanumeric() || **x == '_').collect();
            if !w.is_empty() && !out.iter().any(|x| x.to_lowercase() == w.to_lowercase()) { out.push(w) }
        }
        i += 1;
    }
    out
}

/// What is wrong with a restriction, found without a base. Templates are only looked up: what they give depends on the session.
pub fn check(cfg: &Config, role: &str, path: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() { return Err(t!("Напишите условие").into()) }
    let role = Role::read(Path::new("Rights.xml"), role.trim_start_matches('\u{feff}'))?;
    let used = words(text, '#');
    for w in &used { let low = w.to_lowercase(); if !ORDERS.contains(&&*low) && role.template(&low).is_none() { return Err(t!("Нет шаблона «{name}» в этой роли", name = w)) } }
    if !used.is_empty() { return Ok(()) }
    let Some(o) = object(cfg, path) else { return Ok(()) };

    // the condition stands on a line of its own, so that lines are counted from the first one of the text
    let tokens = lex(text, true)?;
    let (head, skip) = crate::query::access::head(&cfg.objects[o], &tokens);
    let from = tokens.get(skip).map_or(0, |t| t.at as usize);
    let above = text[..from].matches('\n').count();
    let faults = Checker::new(cfg).text(&format!("{head}\n{}", &text[from..]));
    let known: Vec<&String> = cfg.session.iter().map(|p| &p.1).chain(cfg.options.keys()).collect();
    for p in words(text, '&') { if !known.contains(&&p.to_lowercase()) { return Err(t!("Нет параметра сеанса «{name}»", name = p)) } }
    match faults.into_iter().find(|f| !f.warn) { Some(f) if f.line < 2 => Err(f.text), Some(f) => Err(t!("Строка {n}: {text}", n = f.line - 1 + above, text = f.text)), None => Ok(()) }
}

/// How many rows of the object the restriction leaves. `begun` takes what can stop it.
pub fn count(ask: &Ask, begun: impl FnOnce(Stopper) + Send) -> Result<Tried, String> {
    check(&ask.cfg, &ask.role, &ask.object, &ask.text)?;
    // the safe mode is a mark of the thread
    std::thread::scope(|s| s.spawn(|| counted(ask, begun)).join().unwrap_or_else(|_| Err(t!("Внутренняя ошибка").into())))
}
fn counted(ask: &Ask, begun: impl FnOnce(Stopper)) -> Result<Tried, String> {
    let far = ask.base.contains("://");
    if !far && !Path::new(&ask.base).exists() { return Err(t!("Базы ещё нет: F5 создаст её").into()) }
    let meta = object(&ask.cfg, &ask.object).ok_or_else(|| t!("Нет «{w}»", w = ask.object))?;
    let db = if far { Db::open(&ask.base)? } else { Db::look(&ask.base)? };
    let plan = crate::shape::plan(&db, &ask.cfg)?;
    if !crate::shape::changes(&db, &ask.cfg, &plan)?.is_empty() { return Err(t!("База отстала от конфигурации: F5 обновит её").into()) }
    // queries of the session module may need temporary tables, see `query_try`
    let db = if far { db } else { drop(db); Db::open(&ask.base)? };
    begun(db.stopper());
    let i = Interp::around(ask.cfg.clone(), db, crate::jobs::Here::new(&ask.base), None);
    i.make_safe("");
    let r = crate::mcp_tools::only_read(&i, || tried(&i, ask, meta));

    r.map_err(|x| { let x = x.to_string(); if crate::db::stopped(&x) { t!("Прервано").into() } else { x.split_once("» не понято: ").map_or(x.clone(), |x| x.1.to_string()) } })
}
fn tried(i: &Interp, ask: &Ask, meta: usize) -> Res<Tried> {
    let read = || Role::read(Path::new("Rights.xml"), ask.role.trim_start_matches('\u{feff}'));
    let role = read()?;
    // with the templates it calls, and those that they call
    let (mut texts, mut met) = (vec![ask.text.clone()], vec![]);
    let mut k = 0;
    while k < texts.len() {
        for w in words(&texts[k], '#') { let low = w.to_lowercase(); if !met.contains(&low) { if let Some(t) = role.template(&low) { texts.push(t.into()); met.push(low) } } }
        k += 1;
    }
    let mut names: Vec<String> = vec![];
    for t in &texts { for p in words(t, '&') { if !names.contains(&p) { names.push(p) } } }
    let tokens = lex(&ask.text, true).unwrap_or_default();
    let (head, skip) = crate::query::access::head(i.meta(meta), &tokens);
    let from = tokens.get(skip).map_or(0, |t| t.at as usize);
    let whole = lex(&format!("{head} {}", &ask.text[from..]), true).unwrap_or_default();

    let (mut params, mut unset) = (vec![], false);
    for n in names {
        let low = n.to_lowercase();
        let Some(p) = i.cfg.session.iter().find(|p| p.1 == low) else { continue };
        if let Some((_, typed)) = ask.values.iter().find(|v| v.0.to_lowercase() == low && !v.1.trim().is_empty()) {
            let v = i.freely(|| crate::query_try::given(i, &whole, &Sym::new(&n), typed))?;
            if matches!(v, Value::Obj(_)) { i.session.borrow_mut().insert(low, v); } else { i.session_set(&low, v)? }
            params.push(Param { name: p.0.clone(), value: Some(typed.trim().into()) });
            continue
        }
        let value = i.freely(|| i.session_get(&low)).and_then(|v| shown(i, &v)).ok();
        unset |= value.is_none();
        params.push(Param { name: p.0.clone(), value });
    }
    let all = i.db.rows(&format!("SELECT COUNT(*) FROM \"{}\"", i.meta(meta).table()), &[])?;
    let all = match all.first().and_then(|r| r.first()) { Some(crate::db::Sql::Int(n)) => *n as u64, _ => 0 };
    // an arm of a template that is not taken may ask for a parameter that nobody needs
    match i.rows_with(role, meta, &ask.text) {
        Ok(n) => Ok(Tried { rows: Some((n, all)), params }),
        Err(_) if unset => Ok(Tried { rows: None, params }),
        Err(x) => Err(x.into()),
    }
}
fn shown(i: &Interp, v: &Value) -> Res<String> {
    i.freely(|| match v {
        Value::Obj(o) => match &**o { Obj::Array(a) => Ok(a.borrow().iter().take(20).map(|x| i.text(x).map(|t| t.to_string())).collect::<Res<Vec<_>>>()?.join("; ")), _ => Ok(i.text(v)?.to_string()) },
        v => Ok(i.text(v)?.to_string()),
    })
}
