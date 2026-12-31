//! Restrictions of rows in queries. The SQL a query became is read again: every table of the database in it that has a restriction
//! gives way to `WITH "rlsN" AS (its allowed rows)`. So nothing a query may do (nested queries, virtual tables, fields through a
//! reference, presentations) goes around it. The totals of registers know no records, and are not used then.
use super::*;
use crate::interp::Interp;
use crate::rights::{applied, Grant, Part, DENIED};
use std::collections::HashSet;

/// What became of a query.
pub(crate) enum Fence {
    /// Nothing is forbidden.
    Open,
    /// Totals of a restricted register: the query must be made without them.
    Totals,
    /// `lost`: there is no right to a table at all. `rows`: some rows may be hidden.
    Shut { sql: String, lost: Option<String>, rows: bool },
}
#[derive(Clone, Copy, PartialEq)]
enum T<'a> { Word(&'a str), Name(&'a str), P(char) }
/// Tokens of our SQL with their places; literals and parameters are left out.
fn tokens(s: &str) -> Vec<(T<'_>, usize, usize)> {
    let (mut out, mut i) = (vec![], 0);
    while let Some(c) = s[i..].chars().next() {
        let from = i;
        // a quote inside is doubled: the next piece begins with a quote and is read after this one
        let close = |q: char| s[from + 1..].find(q).map_or(s.len(), |k| from + k + 2);
        if c == '"' { i = close('"'); out.push((T::Name(&s[from + 1..(i - 1).max(from + 1)]), from, i)); }
        else if c == '\'' { i = close('\''); out.push((T::P('\''), from, i)); }
        else if c.is_alphanumeric() || c == '_' || c == '?' {
            i = s[from + c.len_utf8()..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(s.len(), |k| from + c.len_utf8() + k);
            out.push((T::Word(&s[from..i]), from, i));
        } else { i += c.len_utf8(); if !c.is_whitespace() { out.push((T::P(c), from, i)); } }
    }
    out
}
struct Seen<'a> { tables: Vec<(&'a str, usize, usize, Option<&'a str>)>, /** The alias, if any, and the column; `*` for all. */ cols: Vec<(Option<&'a str>, &'a str)> }
fn seen(sql: &str) -> Seen<'_> {
    let t = tokens(sql);
    let is = |k: Option<usize>, w: &str| matches!(k.and_then(|k| t.get(k)), Some((T::Word(x), ..)) if x.eq_ignore_ascii_case(w));
    let mut o = Seen { tables: vec![], cols: vec![] };
    // `FROM "T"`, `JOIN ("T" AS t JOIN …`
    let source = |k: usize| { let mut j = k; while j > 0 && t[j - 1].0 == T::P('(') { j -= 1 } is(j.checked_sub(1), "FROM") || is(j.checked_sub(1), "JOIN") };
    let owner = |k: usize| if k >= 2 && t[k - 1].0 == T::P('.') { match t[k - 2].0 { T::Word(a) | T::Name(a) => Some(a), _ => None } } else { None };
    for (k, (x, a, b)) in t.iter().enumerate() {
        match x {
            T::Name(n) => if let Some(of) = owner(k) { o.cols.push((Some(of), n)) } else if source(k) {
                const NEXT: [&str; 17] = ["WHERE", "ON", "JOIN", "LEFT", "RIGHT", "FULL", "INNER", "CROSS", "GROUP", "ORDER", "HAVING", "LIMIT", "UNION", "WINDOW", "EXCEPT", "INTERSECT", "NATURAL"];
                let j = if is(Some(k + 1), "AS") { k + 2 } else { k + 1 };
                o.tables.push((n, *a, *b, match t.get(j) { Some((T::Word(w), ..)) if !NEXT.iter().any(|n| n.eq_ignore_ascii_case(w)) => Some(w), _ => Some(n) }));
            } else if !is(k.checked_sub(1), "AS") { o.cols.push((None, n)) },
            T::P('*') => if let Some(of) = owner(k) { o.cols.push((Some(of), "*")) } else if (is(k.checked_sub(1), "SELECT") || is(k.checked_sub(1), "DISTINCT")) && matches!(t.get(k + 2), Some((T::Name(_), ..))) { o.cols.push((None, "*")) },
            _ => {}
        }
    }
    o
}
/// Leaves only the parameters the text names: the databases do not take more.
pub(super) fn trim(sql: &str, binds: &mut Vec<Sql>) {
    let last = sql.split('?').skip(1).filter_map(|p| p[..p.find(|c: char| !c.is_ascii_digit()).unwrap_or(p.len())].parse::<usize>().ok()).max().unwrap_or(0);
    binds.truncate(last);
}
/// One restricted object of a query: the texts of its restrictions for each role, joined by OR; `None` in place of them: no right at all.
struct Limit { meta: usize, rules: Option<Vec<Vec<String>>> }

/// For queries that see no more than a window: an error when a column is read that the user may not look at. `true`: totals are read that hold such columns.
fn veiled(who: &Interp, sql: &str) -> R<bool> {
    let (found, tables) = (seen(sql), who.tables());
    let mut totals = false;
    for (n, ..) in &found.tables {
        let Some((m, part)) = tables.get(*n) else { continue };
        let o = who.meta(*m);
        let (tab, fields) = match part { Part::Tab(t) => (Some(t.as_str()), o.tabs.iter().find(|x| x.low == *t).map_or(&[][..], |t| &t.fields[..])), _ => (None, &o.fields[..]) };
        let shut: HashSet<&str> = fields.iter().filter(|f| who.veiled(*m, tab, f)).map(|f| f.low.as_str()).collect();
        if shut.is_empty() { continue }
        if *part == Part::Totals { totals = true; continue }
        let own = |c: &(Option<&str>, &str)| c.0.is_none_or(|a| found.tables.iter().any(|t| t.0 == *n && t.3 == Some(a)));
        // a row taken whole goes on under another name: then the field is looked for everywhere
        let every = found.cols.iter().any(|c| c.1 == "*" && own(c));
        if found.cols.iter().any(|c| (every || own(c)) && shut.contains(&*c.1.to_lowercase())) { return Err(format!("{DENIED} Просмотр: {}.{}: в запросе есть поля, которых этот пользователь не видит", o.kind.ru(), o.name)) }
    }
    Ok(totals)
}
/// Puts restrictions into a statement. `whole`: the row as a whole is meant, all restrictions hold whatever columns are read. New parameters go to `binds`.
pub(crate) fn fence(who: &Interp, sql: &str, binds: &mut Vec<Sql>, right: &str, whole: bool, journals: &[usize]) -> R<Fence> {
    if who.access.eyes.get() && who.access.free.get() == 0 && veiled(who, sql)? { return Ok(Fence::Totals) }
    if !who.limited() { return Ok(Fence::Open); }
    let at = |m: usize, x: String| { let m = who.meta(m); format!("{DENIED} Ограничение доступа «{}.{}» не понято: {x}", m.kind.ru(), m.name) };
    let (found, tables) = (seen(sql), who.tables());
    let (mut lost, mut limits, mut all) = (None::<String>, Vec::<Limit>::new(), true);
    for j in journals {
        match &*who.grant(right, *j) { Grant::All => {} Grant::No => { lost.get_or_insert_with(|| who.refusal(right, *j)); } Grant::Rows(_) => return Err(at(*j, "ограничения журналов не поддерживаются, нужны ограничения его документов".into())) }
    }
    let mut parts: Vec<(&str, usize, &Part)> = vec![];
    for (n, ..) in &found.tables {
        if parts.iter().any(|p| p.0 == *n) { continue; }
        let (m, part) = tables.get(*n).ok_or_else(|| format!("{DENIED} Неизвестная таблица «{n}»"))?;
        parts.push((n, *m, part));
    }
    for (_, m, _) in &parts {
        if limits.iter().any(|l| l.meta == *m) { continue; }
        match &*who.grant(right, *m) {
            Grant::All => {}
            Grant::No => { lost.get_or_insert_with(|| who.refusal(right, *m)); limits.push(Limit { meta: *m, rules: None }); }
            Grant::Rows(roles) => {
                // which fields of the object the query reads
                let mut used = HashSet::new();
                let mut every = whole;
                for (n, _, part) in parts.iter().filter(|p| p.1 == *m) {
                    let names: Vec<_> = found.tables.iter().filter(|t| t.0 == *n).filter_map(|t| t.3).collect();
                    let tab = if let Part::Tab(t) = part { Some(t) } else { None };
                    if let Some(t) = tab { used.insert(t.clone()); }
                    for (_, c) in found.cols.iter().filter(|c| c.0.is_none_or(|a| names.contains(&a))) {
                        if *c == "*" { every = true }
                        let c = c.to_lowercase();
                        used.insert(match tab { Some(t) => format!("{t}.{c}"), None => c });
                    }
                }
                // a query that only counts rows reads no field
                if used.is_empty() { used.insert(String::new()); }
                let mut ors = vec![];
                for (role, rules) in roles {
                    let mut ands = vec![];
                    for r in applied(rules, if every { None } else { Some(&used) }) {
                        let t = who.rule_text(role, &r.text, right, *m).map_err(|x| at(*m, x))?;
                        if !always(&t) { ands.push(t) }
                    }
                    if ands.is_empty() { ors.clear(); break; }
                    if !ors.contains(&ands) { ors.push(ands) }
                }
                if !ors.is_empty() { limits.push(Limit { meta: *m, rules: Some(ors) }) }
            }
        }
        all &= limits.is_empty();
    }
    if all && lost.is_none() { return Ok(Fence::Open); }
    let shut = |m: usize| limits.iter().any(|l| l.meta == m);
    if parts.iter().any(|(_, m, p)| **p == Part::Totals && limits.iter().any(|l| l.meta == *m && l.rules.is_some())) { return Ok(Fence::Totals); }

    // parameters first: to know them modules may have to run, with queries of their own
    let (mut params, mut lists) = (HashMap::new(), HashMap::new());
    let mut rules: Vec<(usize, Option<Vec<Vec<Sel>>>)> = vec![];
    for l in &limits {
        let Some(ors) = &l.rules else { rules.push((l.meta, None)); continue };
        let mut o = vec![];
        for ands in ors {
            let mut a = vec![];
            for t in ands {
                let toks = lex(t, true).map_err(|x| at(l.meta, x))?;
                for w in toks.windows(2) {
                    let (Tok::P("&"), Tok::Ident(n)) = (&w[0].tok, &w[1].tok) else { continue };
                    if params.contains_key(&*n.low) || lists.contains_key(&*n.low) { continue; }
                    match who.rule_param(&n.low).map_err(|x| at(l.meta, x))? {
                        Value::Obj(x) => match &*x { Obj::Array(x) => { lists.insert(n.low.to_string(), x.borrow().clone()); } _ => return Err(at(l.meta, format!("неверный тип параметра «{}»", n.name))) },
                        v => { params.insert(n.low.to_string(), v); }
                    }
                }
                a.push(rule(who.meta(l.meta), toks).map_err(|x| at(l.meta, x))?);
            }
            o.push(a);
        }
        rules.push((l.meta, Some(o)));
    }
    let temps = Temps::default();
    let mut tr = Tr { reader: None, cfg: &who.cfg, params: &params, binds: std::mem::take(binds), temps: &temps, n: 0, lists: &lists, pg: who.db.is_pg(), plain: who.db.plain.get(), db: None, memo: HashMap::new(), nested: vec![], journals: vec![], coarse: false, counted: None, lone: false };
    let (mut with, mut names) = (Vec::<String>::new(), HashMap::<&str, String>::new());
    // the allowed rows of an object stand before those of its parts
    for (k, (m, ors)) in rules.iter().enumerate() {
        let t = who.meta(*m).table();
        let cond = match ors {
            None => "1 = 0".to_string(),
            Some(ors) => ors.iter().map(|a| Ok(format!("({})", a.iter().map(|s| condition(&mut tr, who.meta(*m), s)).collect::<R<Vec<_>>>()?.join(" AND ")))).collect::<R<Vec<_>>>().map_err(|x| at(*m, x))?.join(" OR "),
        };
        if !tr.nested.is_empty() || !tr.journals.is_empty() { return Err(at(*m, "журналы и табличные части среди полей здесь нельзя".into())); }
        with.push(format!("\"rls{k}\" AS NOT MATERIALIZED (SELECT t0.* FROM \"{t}\" AS t0 WHERE {cond})"));
        for (j, (n, _, part)) in parts.iter().filter(|p| p.1 == *m).enumerate() {
            let own = |join: &str| format!("\"rls{k}_{j}\" AS NOT MATERIALIZED (SELECT t0.* FROM \"{n}\" AS t0 WHERE {join})");
            match (part, ors) {
                (Part::Main, _) => { names.insert(n, format!("rls{k}")); continue; }
                (_, None) => with.push(own("1 = 0")),
                (Part::Tab(_), _) => with.push(own(&format!("t0.\"Ссылка\" IN (SELECT a.\"Ссылка\" FROM \"rls{k}\" AS a)"))),
                (Part::Actual, _) => with.push(own(&format!("EXISTS (SELECT 1 FROM \"rls{k}\" AS a WHERE a.\"Регистратор\" = t0.\"Регистратор\" AND a.\"НомерСтроки\" = t0.\"НомерСтроки\")"))),
                _ => return Err(at(*m, "границы последовательности с ограничением строк недоступны".into())),
            }
            names.insert(n, format!("rls{k}_{j}"));
        }
    }
    *binds = std::mem::take(&mut tr.binds);
    let (mut out, mut last) = (format!("WITH {} ", with.join(", ")), 0);
    for (n, a, b, _) in &found.tables {
        let Some(new) = names.get(n) else { if shut(tables[*n].0) { return Err(DENIED.into()); } continue };
        out += &sql[last..*a];
        out += &format!("\"{new}\"");
        last = *b;
    }
    if with.is_empty() { out.clear(); }
    out += &sql[last..];
    trim(&out, binds);
    Ok(Fence::Shut { sql: out, lost, rows: limits.iter().any(|l| l.rules.is_some()) })
}
/// `ГДЕ ИСТИНА`: what templates give when there is nothing to restrict.
fn always(t: &str) -> bool { let w: Vec<String> = t.split_whitespace().map(str::to_lowercase).collect(); matches!(w.iter().map(|w| w.as_str()).collect::<Vec<_>>()[..], ["где" | "where", "истина" | "true"] | [_, "где" | "where", "истина" | "true"]) }

/// What stands before a restriction when it is read as a query, and how many of its words that replaces.
pub(crate) fn head(m: &MetaObj, toks: &[Token]) -> (String, usize) {
    let own = format!("{}.{}", m.kind.ru(), m.name);
    let word = |i: usize| match toks.get(i).map(|t| &t.tok) { Some(Tok::Ident(s)) => ru(&s.low), _ => "" };
    let name = |i: usize| match toks.get(i).map(|t| &t.tok) { Some(Tok::Ident(s)) => s.name.to_string(), _ => String::new() };
    let joins = ["левое", "правое", "полное", "внутреннее", "соединение"];
    if word(0) == "где" { (format!("ВЫБРАТЬ 1 ИЗ {own} КАК ЗащищаемаяТаблица"), 0) }
        else if word(1) == "где" || joins.contains(&word(1)) { (format!("ВЫБРАТЬ 1 ИЗ {own} КАК {}", name(0)), 1) }
        // `Т ИЗ Т …`: the restricted table by the name that the restriction gives it
        else if word(1) == "из" && name(2).to_lowercase() == name(0).to_lowercase() && !matches!(toks.get(3).map(|t| &t.tok), Some(Tok::P("."))) { (format!("ВЫБРАТЬ 1 ИЗ {own} КАК {}", name(0)), 3) }
        else if word(1) == "из" { ("ВЫБРАТЬ 1".into(), 1) }
        else { (format!("ВЫБРАТЬ 1 ИЗ {own} КАК ЗащищаемаяТаблица ГДЕ"), 0) }
}
/// A restriction as a query to the restricted table, which comes first and has no join of its own.
fn rule(m: &MetaObj, toks: Vec<Token>) -> R<Sel> {
    let own = format!("{}.{}", m.kind.ru(), m.name);
    let (head, skip) = head(m, &toks);
    let mut t = lex(&head, true)?;
    t.pop();
    t.extend(toks.into_iter().skip(skip));
    let mut p = P { t, i: 0 };
    let mut u = p.union()?;
    if !matches!(p.peek(), Tok::Eof) { return p.err("конец ограничения"); }
    if u.parts.len() != 1 || !u.order.is_empty() || u.totals.is_some() { return Err("объединения, порядок и итоги в ограничении нельзя".into()); }
    let s = u.parts.remove(0).1;
    if s.fields.len() != 1 || s.distinct || s.top.is_some() || s.into.is_some() || !s.group.is_empty() || s.having.is_some() { return Err("в ограничении может быть только условие".into()); }
    let first = s.from.first().ok_or("нет таблицы")?;
    let same = matches!(&first.t, Tbl::Named(p, a) if a.is_empty() && p.len() == 2 && Kind::by_word(ru(&p[0].low)) == Some(m.kind) && *p[1].low == *m.low);
    if !same || first.join.is_some() { return Err(format!("первой должна стоять таблица «{own}»")); }
    if s.from.iter().skip(1).any(|f| f.join.is_none()) { return Err("таблицы ограничения соединяются только через СОЕДИНЕНИЕ".into()); }
    Ok(s)
}
/// The condition on `t0`, a row of the restricted table. The tables it reads are not restricted themselves.
fn condition(tr: &mut Tr, m: &MetaObj, s: &Sel) -> R<String> {
    if let [f] = &s.from[..] {
        let (_, cols) = tr.table(&f.t, None, &vec![])?;
        let own = [Scope { alias: "t0".into(), low: f.alias.low.to_string(), cols }];
        return Ok(match &s.filter { Some(q) => tr.bool(q, &vec![&own])?, None => "(1 = 1)".into() });
    }
    // with joins: the keys of the rows that the whole query leaves
    let has = |n: &str| m.fields.iter().any(|f| f.name == n);
    let keys: Vec<&str> = if m.kind.stored() { vec!["Ссылка"] } else if has("Регистратор") { ["Регистратор", "НомерСтроки"].into_iter().filter(|n| has(n)).collect() } else { m.fields.iter().filter(|f| f.role == Role::Dim || f.low == "период").map(|f| &*f.name).collect() };
    let mut s = s.clone();
    if !keys.is_empty() { s.fields = keys.iter().enumerate().map(|(i, k)| (Q::Path(vec![s.from[0].alias.clone(), Sym::new(k)]), Some(Sym::new(&format!("К{i}"))))).collect(); }
    let (q, cols) = tr.select(&s, &vec![], &[])?;
    if keys.is_empty() { return Ok(format!("EXISTS ({q})")); }
    Ok(format!("({}) IN (SELECT {} FROM ({q}) AS a)", keys.iter().map(|k| format!("t0.\"{k}\"")).collect::<Vec<_>>().join(", "), cols.iter().map(|c| format!("a.\"{}\"", c.name)).collect::<Vec<_>>().join(", ")))
}

fn order(rows: &[Vec<Sql>]) -> Vec<String> { let mut v: Vec<String> = rows.iter().map(|r| format!("{r:?}")).collect(); v.sort(); v }
/// Whether a query gives the same with the restrictions and without them: then it touched nothing that is forbidden. Its rows, if so.
pub(super) fn untouched(c: &Db, shut: &str, binds: &[Sql], open: &str, own: &[Sql]) -> R<Option<Vec<Vec<Sql>>>> {
    // numbers of the rows depend on their order, and that is nobody's business
    const NUMBER: &str = "ROW_NUMBER() OVER ()";
    let (a, b) = (shut.replace(NUMBER, "0"), open.replace(NUMBER, "0"));
    // others may write between the two
    for _ in 0..2 {
        let rows = c.rows(&a, binds)?;
        match c.rows(&b, own) {
            Ok(full) => if full.len() == rows.len() && order(&full) == order(&rows) { return Ok(Some(if a == shut { rows } else { c.rows(shut, binds)? })); },
            // an error of its own could tell about hidden rows
            Err(x) => return if crate::db::stopped(&x) { Err(x) } else { Ok(None) },
        }
        if c.in_tx() { break; }
    }
    Ok(None)
}
/// Reads a statement of the runtime itself with the rights of the user. `lenient`: what is forbidden is not there; else it is an error.
pub(crate) fn read(who: &Interp, sql: &str, p: &[Sql], lenient: bool) -> R<Vec<Vec<Sql>>> {
    if !who.limited() { return who.db.rows(sql, p); }
    let mut binds = p.to_vec();
    match fence(who, sql, &mut binds, "read", false, &[])? {
        Fence::Open => who.db.rows(sql, p),
        Fence::Totals => Err(DENIED.into()),
        Fence::Shut { lost: Some(x), .. } if !lenient => Err(x),
        Fence::Shut { sql: s, rows, .. } => if lenient || !rows { who.db.rows(&s, &binds) } else { untouched(&who.db, &s, &binds, sql, p)?.ok_or_else(|| first(who, sql, "read")) },
    }
}
/// The refusal for a query: it names the first table with a restriction.
pub(super) fn first(who: &Interp, sql: &str, right: &str) -> String { let t = who.tables(); seen(sql).tables.iter().filter_map(|x| t.get(x.0)).find(|x| matches!(*who.grant(right, x.0), Grant::Rows(_))).map_or(DENIED.into(), |x| who.refusal(right, x.0)) }
/// Whether all the rows of an object under a condition satisfy the restrictions of a right.
pub(crate) fn rows_allowed(who: &Interp, right: &str, meta: usize, w: &str, p: &[Sql]) -> R<bool> {
    if !who.limited() { return Ok(true); }
    let sql = format!("SELECT COUNT(*) FROM \"{}\" WHERE {w}", who.meta(meta).table());
    let mut binds = p.to_vec();
    match fence(who, &sql, &mut binds, right, true, &[])? {
        Fence::Open => Ok(true),
        Fence::Totals | Fence::Shut { lost: Some(_), .. } => Ok(false),
        Fence::Shut { sql: s, .. } => Ok(who.db.rows(&s, &binds)? == who.db.rows(&sql, p)?),
    }
}
#[test]
fn names_in_sql() {
    let s = seen("SELECT t1.\"А\" AS \"Б\", (SELECT d2.\"Имя\" FROM \"Т2\" d2 WHERE d2.\"Ссылка\" = t1.\"А\"), 'FROM \"нет\"' FROM (\"Т1\" AS t1 JOIN (SELECT r.* FROM \"Т3\" r WHERE \"В\" = ?1) AS t3 ON 1=1)");
    assert_eq!(s.tables.iter().map(|t| (t.0, t.3.unwrap())).collect::<Vec<_>>(), [("Т2", "d2"), ("Т1", "t1"), ("Т3", "r")]);
    assert_eq!(s.cols, [(Some("t1"), "А"), (Some("d2"), "Имя"), (Some("d2"), "Ссылка"), (Some("t1"), "А"), (Some("r"), "*"), (None, "В")]);
}
