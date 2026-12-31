//! What is done to the rows of a query after they are chosen: an order by names of the fields or by fields that are not chosen, tabular sections among the fields of a union.
use super::*;

/// An order item that names chosen fields inside of a path or an expression: `К.Наименование`, `ВЫБОР КОГДА С > 5 …`. The names give way to what they stand for; `None`: there are none.
pub(super) fn by_names(s: &Sel, q: &Q) -> Option<Q> {
    let mut found = false;
    let mut q = q.clone();
    grouping::turn(&mut q, &mut |q| {
        let Q::Path(p) = q else { return true };
        if p.len() > 1 && s.from.iter().any(|f| f.alias.low == p[0].low) { return true }
        let Some((x, _)) = s.fields.iter().find(|f| f.1.as_ref().is_some_and(|n| n.low == p[0].low)) else { return true };
        found = true;
        *q = follow(x, &p[1..]);
        false
    });
    found.then_some(q)
}
/// An attribute of what an expression gives.
fn follow(x: &Q, rest: &[Sym]) -> Q {
    match x {
        x if rest.is_empty() => x.clone(),
        Q::Path(p) => Q::Path(p.iter().chain(rest).cloned().collect()),
        x => Q::Dot(x.clone().into(), rest.to_vec()),
    }
}
/// In the order of a union a field of its first part means the column made of it: `Т.Клиент.Наименование` is `Клиент.Наименование`. `cols`: names of the columns.
pub(super) fn of_first(s: &Sel, cols: &[Col], q: &Q) -> Q {
    let mut q = q.clone();
    // a star hides which column a field is
    if s.fields.iter().any(|f| matches!(f.0, Q::Star(_))) { return q }
    grouping::turn(&mut q, &mut |q| {
        let Q::Path(p) = q else { return true };
        if place_of(cols, &p[0].low).is_some() { return false }
        let hit = s.fields.iter().enumerate().filter_map(|(i, f)| match &f.0 { Q::Path(x) if x.len() <= p.len() && x.iter().zip(p.iter()).all(|(a, b)| a.low == b.low) => Some((x.len(), i)), _ => None }).max();
        if let Some((n, i)) = hit { p.splice(..n, [Sym::new(&cols[i].name)]); }
        false
    });
    q
}
/// `РАЗЛИЧНЫЕ` with an order by what is not chosen: of rows that look the same the first one stays, at its place. `sql` gives the columns and the hidden ones, `by` are the items of the order.
pub(super) fn first_of(sql: &str, join: &str, cols: &[Col], by: &[String]) -> String {
    let own: Vec<String> = cols.iter().map(|c| format!("q.\"{}\"", c.name)).collect();
    let (own, by) = (own.join(", "), by.join(", "));

    format!("SELECT {own} FROM (SELECT {own}, ROW_NUMBER() OVER (PARTITION BY {own} ORDER BY {by}) AS \"#k\", ROW_NUMBER() OVER (ORDER BY {by}) AS \"#m\" FROM ({sql}) AS q{join}) AS q WHERE q.\"#k\" = 1 ORDER BY q.\"#m\"")
}

/// A tabular section among the fields of a query: its rows are read when the owners are known. `of`: the object that has it, `None` for `ПУСТАЯТАБЛИЦА`.
#[derive(Clone, Debug)]
pub(super) struct Nest { pub of: Option<usize>, pub tab: Sym, pub fields: Vec<(Q, Option<Sym>)> }
/// One column of a query may hold sections of several objects: each part of a union has its own.
pub(super) type Nests = std::rc::Rc<Vec<Nest>>;

/// Sections that a column of a union holds, gathered from its parts.
pub(super) fn gather(parts: &[(String, Vec<Col>)], i: usize) -> R<Option<Nests>> {
    if parts.iter().all(|p| p.1[i].tab.is_none()) { return Ok(None) }
    let name = &parts[0].1[i].name;
    let mut all: Vec<Nest> = vec![];
    for (_, cols) in parts {
        let Some(t) = &cols[i].tab else {
            // `NULL` in place of a section is an empty one
            if cols[i].ty.count() == 0 && !cols[i].ty.any { continue }
            return Err(format!("Запрос: поле «{name}»: в одной части объединения табличная часть, а в другой нет"));
        };
        for n in t.iter() {
            match all.iter().find(|o| o.of == n.of) {
                Some(o) if o.of.is_none() || format!("{o:?}") == format!("{n:?}") => {}
                // only the owner says whose rows they are
                Some(_) => return Err(format!("Запрос: поле «{name}»: части объединения берут разные поля табличной части «{}» одного объекта", n.tab.name)),
                None => all.push(n.clone()),
            }
        }
    }
    Ok(Some(std::rc::Rc::new(all)))
}
/// Puts the rows of sections in place of their owners in column `k`. Names of the fields are those of the first section.
pub(super) fn fill(who: &Interp, allowed: bool, rows: &mut [Vec<Value>], k: usize, nests: &[Nest], params: &HashMap<String, Value>, lists: &HashMap<String, Vec<Value>>, temps: &mut Temps) -> R<()> {
    let path = |n: &str| Q::Path(vec![Sym::new("Т"), Sym::new(n)]);
    let mut found = HashMap::<(usize, [u8; 16]), Vec<Vec<Value>>>::new();
    let mut cols: Vec<(String, Ty)> = vec![];
    for nest in nests {
        let Some(at) = nest.of else {
            if cols.is_empty() { cols = nest.fields.iter().map(|(q, n)| (n.as_ref().or_else(|| if let Q::Path(p) = q { p.last() } else { None }).map_or(String::new(), |n| n.name.to_string()), null_ty())).collect() }
            continue;
        };
        let m = &who.cfg.objects[at];
        let owners: Vec<Value> = rows.iter().map(|r| r[k].clone()).filter(|v| matches!(v, Value::Ref(m, _) if *m == at)).collect();
        let mut fields = vec![(path("Ссылка"), Some(Sym::new("ВладелецСтроки")))];
        fields.extend(nest.fields.iter().cloned());
        // without owners the query still gives the names of the columns
        for part in if owners.is_empty() { vec![&owners[..]] } else { owners.chunks(500).collect() } {
            let from = vec![Src { t: Tbl::Named(vec![Sym::new(m.kind.ru()), Sym::new(&m.name), nest.tab.clone()], vec![]), alias: Sym::new("Т"), join: None, inner: 0 }];
            let filter = if part.is_empty() { Q::Const(Value::Bool(false)) } else { Q::In(vec![path("Ссылка")], part.iter().cloned().map(Q::Const).collect(), None) };
            let s = Sel { allowed, fields: fields.clone(), from, filter: Some(filter), ..Default::default() };
            let u = Union { parts: vec![(true, s)], order: vec![Order { q: path("НомерСтроки"), desc: false, tree: false }], ..Default::default() };
            let r = run_items(who, &[Item::Select(u)], params, lists, temps, false)?.pop().unwrap_or_default();
            let own = &r.cols[1..];
            if cols.is_empty() { cols = own.to_vec() }
            if cols.len() != own.len() { return Err(format!("Запрос: табличная часть «{}»: разное количество полей в частях объединения", nest.tab.name)) }
            cols.iter_mut().zip(own).for_each(|(c, o)| c.1 = std::mem::take(&mut c.1).merge(o.1.clone()));
            for mut r in r.rows { if let Value::Ref(m, id) = r.remove(0) { found.entry((m, id)).or_default().push(r); } }
        }
    }
    for r in rows {
        let of = match &r[k] { Value::Ref(m, id) => found.get(&(*m, *id)).cloned().unwrap_or_default(), _ => vec![] };
        r[k] = Value::obj(Obj::Result(Rc::new(Rows { cols: cols.clone(), rows: of, ..Default::default() })));
    }
    Ok(())
}
