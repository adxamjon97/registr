//! `СГРУППИРОВАТЬ ПО`: grouping sets become several queries put together, `СГРУППИРОВАНОПО` is known before the query runs, and a field outside of the
//! groups is an error: one of the databases would give any of its values.
use super::*;

/// A field that the set of this query does not group by: NULL, with what it was inside.
pub(super) const ABSENT: &str = "\u{1}нет в наборе";
const BY: [&str; 2] = ["сгруппированопо", "groupedby"];
pub(super) const SUMS: [&str; 5] = ["сумма", "количество", "минимум", "максимум", "среднее"];

/// An expression as text; a field without the name of its table is the same one.
pub(super) fn print(q: &Q, from: &[Sym]) -> String {
    let mut q = q.clone();
    turn(&mut q, &mut |q| { if let Q::Path(p) = q { if p.len() > 1 && from.iter().any(|a| a.low == p[0].low) { p.remove(0); } } true });
    format!("{q:?}").to_lowercase()
}
/// Goes through an expression and may change it; `false`: not into its parts.
pub(super) fn turn(q: &mut Q, f: &mut dyn FnMut(&mut Q) -> bool) {
    if !f(q) { return }
    match q {
        Q::Not(a) | Q::Neg(a) | Q::Cast(a, ..) | Q::IsNull(a, _) | Q::RefIs(a, _) | Q::Dot(a, _) => turn(a, f),
        Q::Bin(_, a, b) | Q::Like(a, b) => { turn(a, f); turn(b, f) }
        Q::Between(a, b, c) => { turn(a, f); turn(b, f); turn(c, f) }
        Q::Case(v, o) => { for (a, b) in v { turn(a, f); turn(b, f) } if let Some(o) = o { turn(o, f) } }
        Q::Func(_, v, _) => for a in v { turn(a, f) },
        Q::In(a, v, _) => for x in a.iter_mut().chain(v) { turn(x, f) },
        Q::InTree(a, v, _) => for x in std::iter::once(&mut **a).chain(v) { turn(x, f) },
        _ => {}
    }
}
/// `КОЛИЧЕСТВО(Т.Товары.Товар)` in a query without groups is about the rows of each `Т`: it becomes a query over the tabular section.
pub(super) fn over_tabs(cfg: &crate::meta::Config, s: &Sel) -> Option<Sel> {
    if !s.group.is_empty() || s.having.is_some() || s.fields.iter().all(|f| f.0.sums() || matches!(f.0, Q::Const(_) | Q::Param(_))) { return None }
    let owner = |a: &Sym| s.from.iter().find(|f| f.alias.low == a.low).and_then(|f| match &f.t { Tbl::Named(p, x) if p.len() == 2 && x.is_empty() => cfg.find(crate::meta::Kind::by_word(ru(&p[0].low))?, &p[1].low), _ => None });
    let (mut new, mut done) = (s.clone(), false);
    for (q, _) in &mut new.fields {
        turn(q, &mut |q| {
            let Q::Func(n, a, d) = &*q else { return true };
            let [Q::Path(p)] = &a[..] else { return true };
            let (true, [t, tab, rest @ ..]) = (SUMS.contains(&n.as_str()) && p.len() > 2, &p[..]) else { return true };
            let Some(m) = owner(t).map(|m| &cfg.objects[m]).filter(|m| m.tabs.iter().any(|x| *x.low == *tab.low)) else { return true };
            let own = Sym::new("СтрокиТабЧасти");
            let mut path = vec![own.clone()];
            path.extend(rest.iter().cloned());
            let same = Q::Bin("=", Q::Path(vec![own.clone(), Sym::new("Ссылка")]).into(), Q::Path(vec![t.clone(), Sym::new("Ссылка")]).into());
            let from = vec![Src { t: Tbl::Named(vec![Sym::new(m.kind.ru()), Sym::new(&m.name), tab.clone()], vec![]), alias: own, join: None, inner: 0 }];
            let one = Sel { allowed: s.allowed, distinct: false, top: None, skip: 0, fields: vec![(Q::Func(n.clone(), vec![Q::Path(path)], *d), None)], into: None, from, filter: Some(same), group: vec![], having: None };
            *q = Q::In(vec![], vec![], Some(Box::new(Union { parts: vec![(true, one)], ..Default::default() })));
            done = true;
            false
        });
    }
    done.then_some(new)
}
fn aggregate(q: &Q) -> bool { matches!(q, Q::Func(n, ..) if SUMS.contains(&n.as_str())) }
/// Whether the queries of a union are the sets of one.
pub(super) fn split(s: &Sel) -> bool { s.fields.iter().any(|f| { let mut y = false; walk(&f.0, &mut |q| y |= matches!(q, Q::Func(n, ..) if n == ABSENT)); y }) }
fn name(q: &Q, i: usize) -> Sym { match q { Q::Path(p) => Sym::new(&p[if p.len() > 1 { 1 } else { 0 }..].iter().map(|s| &*s.name).collect::<String>()), _ => Sym::new(&format!("Поле{}", i + 1)) } }

/// One query for each set. `ПЕРВЫЕ` and `РАЗЛИЧНЫЕ` belong to all of them together.
pub(super) fn sets(mut s: Sel, sets: Vec<Vec<Q>>) -> R<Vec<(bool, Sel)>> {
    if s.fields.iter().any(|f| matches!(f.0, Q::Star(_) | Q::Nested(..))) { return Err("Запрос: ГРУППИРУЮЩИМ НАБОРАМ: поля нужно назвать по одному".into()) }
    let from: Vec<Sym> = s.from.iter().map(|f| f.alias.clone()).collect();
    for (i, f) in s.fields.iter_mut().enumerate() { if f.1.is_none() { f.1 = Some(name(&f.0, i)) } }
    let all: Vec<String> = sets.iter().flatten().map(|q| print(q, &from)).collect();
    let (top, distinct, into) = (s.top.take(), std::mem::take(&mut s.distinct), s.into.take());
    let mut parts = vec![];
    for set in sets {
        let mut p = s.clone();
        let have: Vec<String> = set.iter().map(|q| print(q, &from)).collect();
        let mut lost = |q: &mut Q| {
            if aggregate(q) { return false }
            if by(q, &have, &all, &from) { return false }
            // a field of what is grouped by goes with it
            let own = |q: &Q| { let p = print(q, &from); all.contains(&p) && !have.contains(&p) };
            let gone = own(q) || if let Q::Path(p) = &*q { let least = 1 + from.iter().any(|a| p.len() > 1 && a.low == p[0].low) as usize; (least..p.len()).any(|n| own(&Q::Path(p[..n].to_vec()))) && !(least..=p.len()).any(|n| have.contains(&print(&Q::Path(p[..n].to_vec()), &from))) } else { false };
            if gone { *q = Q::Func(ABSENT.into(), vec![q.clone()], false) }
            !gone
        };
        for f in &mut p.fields { turn(&mut f.0, &mut lost) }
        if let Some(h) = &mut p.having { turn(h, &mut lost) }
        // the set of everything is one row
        if set.is_empty() && p.having.is_none() { p.having = Some(Q::Bin(">=", Q::Func("количество".into(), vec![Q::Star(None)], false).into(), Q::Const(Value::int(0)).into())) }
        p.group = set;
        parts.push((true, p));
    }
    if top.is_some() || distinct {
        let q = Sym::new("Наборы");
        let fields = s.fields.iter().filter_map(|f| f.1.clone()).map(|n| (Q::Path(vec![q.clone(), n.clone()]), Some(n))).collect();
        let t = Tbl::Sub(Box::new(Union { parts, ..Default::default() }));
        return Ok(vec![(true, Sel { allowed: s.allowed, top, distinct, into, fields, from: vec![Src { t, alias: q, join: None, inner: 0 }], ..Default::default() })])
    }
    parts[0].1.into = into;
    Ok(parts)
}
/// `СГРУППИРОВАНОПО(…)` becomes yes or no; `false`: it is something else, or what it names is not among the groups.
fn by(q: &mut Q, have: &[String], all: &[String], from: &[Sym]) -> bool {
    let Q::Func(f, a, _) = &*q else { return false };
    let ([a], true) = (&a[..], BY.contains(&f.as_str())) else { return false };
    let p = print(a, from);
    if !all.contains(&p) { return false }
    *q = Q::Const(Value::Bool(have.contains(&p)));
    true
}
/// The same in a query with one set.
pub(super) fn plain(s: &mut Sel) {
    if s.group.is_empty() { return }
    let from: Vec<Sym> = s.from.iter().map(|f| f.alias.clone()).collect();
    let have: Vec<String> = s.group.iter().map(|q| print(q, &from)).collect();
    for q in s.fields.iter_mut().map(|f| &mut f.0).chain(&mut s.having) { turn(q, &mut |q| !by(q, &have, &have, &from)) }
}
/// An order by an expression that is a field of the query is an order by its name.
pub(super) fn order(parts: &[(bool, Sel)], order: &mut [Order]) {
    let s = &parts[0].1;
    let mut from: Vec<Sym> = s.from.iter().map(|f| f.alias.clone()).collect();
    let inner = match &s.from[..] { [Src { t: Tbl::Sub(u), alias, .. }] if &*alias.name == "Наборы" => &u.parts[0].1, _ => s };
    from.extend(inner.from.iter().map(|f| f.alias.clone()));
    let was = |q: &Q| { let mut q = q.clone(); turn(&mut q, &mut |q| { if let Q::Func(n, a, _) = q { if n == ABSENT { *q = a.remove(0) } } true }); print(&q, &from) };
    let names: Vec<(String, Option<Sym>)> = parts.iter().map(|p| &p.1).chain([inner]).flat_map(|s| s.fields.iter().map(|f| (was(&f.0), f.1.clone()))).collect();
    for o in order {
        if matches!(&o.q, Q::Path(p) if p.len() == 1 && names.iter().any(|n| n.1.as_ref().is_some_and(|n| n.low == p[0].low))) { continue }
        let p = print(&o.q, &from);
        if let Some(n) = names.iter().find(|n| n.0 == p).and_then(|n| n.1.clone()) { o.q = Q::Path(vec![n]) }
    }
}

impl Tr<'_> {
    /// Every field of a query with groups must be one of them, a part of one or inside a function of the group.
    pub(super) fn grouped(&mut self, q: &Q, groups: &mut Vec<String>, sc: &Scopes) -> R<()> {
        if aggregate(q) || matches!(q, Q::Const(_) | Q::Param(_) | Q::Val(_) | Q::Star(_)) || matches!(q, Q::Func(n, ..) if n == ABSENT) { return Ok(()) }
        let Ok((x, _)) = self.expr(q, sc) else { return Ok(()) };
        if groups.contains(&x) { return Ok(()) }
        match q {
            Q::Path(p) => {
                // a field of another query around this one is the same for all rows
                if !sc[0].iter().any(|s| x.contains(&format!("{}.\"", s.alias))) { return Ok(()) }
                for n in 1..p.len() { if let Ok((x, _)) = self.path(&p[..n], sc) { if groups.contains(&x) { return Ok(()) } } }
                // a row of a table grouped by its reference: its other fields are the same for the group, and the database is told so
                for n in 1..=p.len() { if let Ok((f, _)) = self.path(&p[..n], sc) { if sc[0].iter().any(|s| f.starts_with(&format!("{}.\"", s.alias)) && s.cols.iter().any(|c| c.low == "ссылка" && groups.contains(&format!("{}.\"{}\"", s.alias, c.name)))) { groups.push(x); return Ok(()) } } }
                Err(format!("Запрос: поле «{}» не входит в группу", p.iter().map(|s| &*s.name).collect::<Vec<_>>().join(".")))
            }
            Q::Not(a) | Q::Neg(a) | Q::Cast(a, ..) | Q::IsNull(a, _) | Q::RefIs(a, _) | Q::Dot(a, _) => self.grouped(a, groups, sc),
            Q::Bin(_, a, b) | Q::Like(a, b) => { self.grouped(a, groups, sc)?; self.grouped(b, groups, sc) }
            Q::Between(a, b, c) => [a, b, c].into_iter().try_for_each(|q| self.grouped(q, groups, sc)),
            Q::Case(v, o) => { for (a, b) in v { self.grouped(a, groups, sc)?; self.grouped(b, groups, sc)? } o.iter().try_for_each(|q| self.grouped(q, groups, sc)) }
            // names of periods are words
            Q::Func(_, v, _) => v.iter().filter(|q| !matches!(q, Q::Path(p) if p.len() == 1 && crate::value::trunc(0, ru(&p[0].low)).is_some())).try_for_each(|q| self.grouped(q, groups, sc)),
            Q::In(a, v, None) => a.iter().chain(v).try_for_each(|q| self.grouped(q, groups, sc)),
            Q::InTree(a, v, None) => std::iter::once(&**a).chain(v).try_for_each(|q| self.grouped(q, groups, sc)),
            Q::In(a, ..) => a.iter().try_for_each(|q| self.grouped(q, groups, sc)),
            Q::InTree(a, ..) => self.grouped(a, groups, sc),
            _ => Ok(()),
        }
    }
}
/// Adds to an error of a query the lines where what it names stands: `Запрос, строка 3: поле «Т.Цена» не найдено`.
pub(super) fn place(text: &str, x: String) -> String {
    let Some(rest) = x.strip_prefix("Запрос: ") else { return x };
    let Some(what) = rest.split_once('«').and_then(|r| r.1.split_once('»')).map(|r| r.0.to_lowercase()) else { return x };
    let Ok(t) = lex(text, true) else { return x };
    let words: Vec<&str> = what.split('.').collect();
    let call = rest.starts_with("функция «");
    let word = |i: usize| match t.get(i).map(|t| &t.tok) { Some(Tok::Ident(s)) => Some(&*s.low), _ => None };
    let is = |i: usize, p: &str| matches!(t.get(i).map(|t| &t.tok), Some(Tok::P(x)) if *x == p);
    let mut lines: Vec<usize> = (0..t.len()).filter(|i| words.iter().enumerate().all(|(k, w)| word(i + 2 * k).is_some_and(|x| x == *w || ru(x) == *w) && (k == 0 || is(i + 2 * k - 1, ".")))
        && !(*i > 0 && is(i - 1, ".")) && (!call || is(i + 2 * words.len() - 1, "("))).map(|i| t[i].line as usize).collect();
    lines.dedup();
    match &lines[..] {
        [] => x,
        [n] => format!("Запрос, строка {n}: {rest}"),
        v => format!("Запрос, строки {}: {rest}", v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")),
    }
}
