//! The query of a dynamic list for its settings: `{ГДЕ … КАК …}` and the other extensions in braces, and a filter by a field that the query does not select.
use crate::dcs::{part_of, Part};
use crate::dcs_run::expand_by;
use crate::form::{plain_query, List};
use crate::interp::{Interp, Res};
use crate::objects::Named;
use crate::value::Value;
use std::collections::{BTreeMap, HashSet};

/// The text without its braces, and the conditions over its rows `Т`.
pub(crate) struct Asked { pub text: String, pub cond: Vec<String> }

/// Fields in braces, `{ГДЕ А.Б КАК В}`: the name in lower case and the expression, each name once.
pub(crate) fn offered(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    if !text.contains('{') { return out }
    // what cannot be read here is an error when the list is
    let _ = expand_by(text, &HashSet::new(), &BTreeMap::new(), &mut |name, e| { if !out.iter().any(|x| x.0 == name) { out.push((name.into(), e.into())) } Ok(vec![]) });
    out
}
/// The same as fields of a schema, named as the text writes them.
pub(crate) fn offered_fields(text: &str) -> Vec<Value> {
    let word = |low: &str| text.split(|c: char| !c.is_alphanumeric() && c != '_').find(|w| w.to_lowercase() == low).unwrap_or(low).to_string();
    offered(text).iter().map(|(n, _)| { let f = Part::new("ПолеНабораДанныхСхемыКомпоновкиДанных"); if let Some(p) = part_of(&f) { for k in ["поле", "путькданным"] { p.put(k, Value::str(&word(n))) } } f }).collect()
}
/// The longest beginning of a path that is a field in braces, as an expression with the rest of the path.
fn by_offer(offers: &[(String, String)], path: &str) -> Option<(String, String)> {
    let low = path.to_lowercase();
    let mut end = low.len();
    loop {
        if let Some((n, e)) = offers.iter().find(|x| x.0 == low[..end]) { return Some((n.clone(), format!("{e}{}", path.get(end..)?))) }
        end = low[..end].rfind('.')?;
    }
}
/// `ПараметрыДанных.Имя`: the parameter.
fn parameter(path: &str) -> Option<&str> { path.split_once('.').filter(|p| matches!(&*p.0.to_lowercase(), "параметрыданных" | "dataparameters")).map(|p| p.1) }
/// A field over the rows of the list.
fn over(path: &str) -> String { parameter(path).map_or_else(|| format!("Т.{path}"), |n| format!("&{n}")) }
/// Paths that an element of a filter names.
fn paths(x: &Part, i: &Interp, to: &mut Vec<String>) {
    if x.kind.starts_with("Группа") { x.list().iter().filter_map(part_of).filter(|x| x.used()).for_each(|x| paths(x, i, to)); return }
    if let Ok(t) = i.text(&x.at("левоезначение")) { to.push(t) }
    if let Value::Sys(k, f) = x.at("правоезначение") { if &*k == "ПолеКомпоновкиДанных" { to.push(f.to_string()) } }
}

/// Where the fields an order names stand among the columns of the list's query.
pub(crate) struct Order { columns: Option<Vec<String>>, own: Vec<(String, String)>, alias: Option<String> }
impl Order {
    /// Names of one column: a text of a query may have the English one.
    fn has(&self, f: &str) -> bool {
        let low = f.split('.').next().unwrap_or("").to_lowercase();
        let names = [Some(&*low), crate::meta::std_ru(&low), crate::meta::std_en(&low)];
        self.columns.as_ref().is_none_or(|c| names.iter().flatten().any(|n| c.iter().any(|c| c == n)))
    }
    /// The column under any name: `Заказ.Дата КАК Когда`.
    pub fn column(&self, f: &str) -> Option<String> {
        if self.has(f) { return Some(format!("Т.{f}")) }
        let (first, rest) = f.split_once('.').map_or((f, String::new()), |(a, r)| (a, format!(".{r}")));
        let inside = format!("{}.{first}", self.alias.as_ref()?).to_lowercase();
        self.own.iter().find(|x| x.1.to_lowercase() == inside).map(|x| format!("Т.{}{rest}", x.0))
    }
    /// The same, or an attribute of the reference that the query selects.
    pub fn path(&self, f: &str) -> Option<String> { self.column(f).or_else(|| Some(format!("{}.{f}", self.column("Ссылка")?))) }
}

impl Interp {
    pub(crate) fn order_of_list(&self, l: &List) -> Order {
        let plain = plain_query(&l.text.borrow());
        let last = plain.trim().trim_end_matches(';').rsplit(';').next().unwrap_or("");
        let main = l.table.get().map(|m| self.meta(m));
        if last.trim().is_empty() { return Order { columns: None, own: vec![], alias: None } }

        let own = crate::query::selected(&plain, main.map(|m| (m.kind, &*m.low))).unwrap_or_default();
        Order { columns: crate::query::columns(last).ok().flatten(), own: own.fields, alias: own.alias }
    }
    /// What the query of a list becomes with its filters: those by its columns are over its rows, the others go inside.
    /// `more`: conditions of the person.
    pub(crate) fn list_asked(&self, l: &List, more: Vec<Value>, params: &mut Vec<Named>) -> Res<Asked> {
        let full = l.text.borrow().clone();
        let plain = plain_query(&full);
        let mut filters = self.list_filters(l);
        filters.extend(more);
        let ty = |n: &str| self.path_type(l.table.get()?, n);
        let columns = if filters.is_empty() || plain.trim().is_empty() { None } else { let last = plain.trim().trim_end_matches(';').rsplit(';').next().unwrap_or(""); crate::query::columns(last).ok().flatten() };
        let offers = if filters.is_empty() { vec![] } else { offered(&full) };
        let main = l.table.get().map(|m| self.meta(m));
        let mut selected = None;
        let has = |f: &str| {
            let low = f.split('.').next().unwrap_or("").to_lowercase();
            let names = [Some(&*low), crate::meta::std_ru(&low), crate::meta::std_en(&low)];
            columns.as_ref().is_none_or(|c| names.iter().flatten().any(|n| c.iter().any(|c| c == n)))
        };
        let (mut cond, mut inside, mut n) = (vec![], vec![], 0);
        // braces work with the parameters that are set; a filter may name others, those are empty
        let mut given: HashSet<String> = params.iter().map(|p| p.low.to_string()).collect();
        let empty = |names: &[String], params: &mut Vec<Named>| names.iter().filter_map(|f| parameter(f)).for_each(|p| { let s = crate::lexer::Sym::new(p); if !params.iter().any(|x| x.low == s.low) { params.push(Named { name: s.name, low: s.low, value: Value::Undefined }) } });
        for x in filters {
            let Some(p) = part_of(&x) else { continue };
            let mut names = vec![];
            paths(p, self, &mut names);
            if names.iter().all(|f| parameter(f).is_some() || has(f)) { empty(&names, params); cond.extend(self.list_condition(&ty, &x, &mut n, params, &over)?); continue }
            // the place is the braces that offer one of the fields; without such ones, the end of the query
            let place = names.iter().find_map(|f| by_offer(&offers, f)).map(|x| x.0);
            let own = selected.get_or_insert_with(|| crate::query::selected(&plain, main.map(|m| (m.kind, &*m.low))).unwrap_or_default());
            let field = |f: &str| {
                if let Some(n) = parameter(f) { return Some(format!("&{n}")) }
                if let Some((_, e)) = by_offer(&offers, f) { return Some(e) }
                let (a, rest) = f.split_once('.').map_or((f, String::new()), |(a, r)| (a, format!(".{r}")));
                let low = a.to_lowercase();
                own.fields.iter().find(|x| x.0 == low).map(|x| format!("{}{rest}", x.1)).or_else(|| main.and_then(|m| m.field(&low)).and_then(|_| own.alias.as_ref()).map(|t| format!("{t}.{f}")))
            };
            // nobody can tell where such a field is from: the query says so itself
            if names.iter().any(|f| field(f).is_none()) { cond.extend(self.list_condition(&ty, &x, &mut n, params, &over)?); continue }
            empty(&names, params);
            let old = n;
            if let Some(t) = self.list_condition(&ty, &x, &mut n, params, &|f| field(f).unwrap_or_default())? { inside.push((place, t)) }
            given.extend(names.iter().filter_map(|f| parameter(f)).map(str::to_lowercase).chain((old..n).map(|k| format!("отбор{k}"))));
        }
        if !full.contains('{') && inside.is_empty() { return Ok(Asked { text: full, cond }) }

        let mut text = full.trim().trim_end_matches(';').to_string();
        for (_, t) in inside.iter().filter(|x| x.0.is_none()) { text += &format!("\n{{ГДЕ ({t})}}") }
        let text = expand_by(&text, &given, &BTreeMap::new(), &mut |name, _| Ok(inside.iter().filter(|x| x.0.as_deref() == Some(name)).map(|x| format!("({})", x.1)).collect()))?.join(";\n");
        Ok(Asked { text, cond })
    }
}
