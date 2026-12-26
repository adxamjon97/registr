//! Finds the document of each row of a query: the recorder of a register, a document itself or its tabular section. The query is changed so that it gives one more column.
use super::{ru, Item, Kind, Q, Sel, Src, Tbl, Union};
use crate::lexer::Sym;
use crate::meta::Config;
use crate::value::Value;

/// The column with the document. A query that names it gets it; where no document is found it is empty.
pub(crate) const DOC: &str = "ДокументРасшифровки";
/// A `Периодичность` that has the recorder besides what it was.
const WITH: &str = "\u{1}регистратор";
/// The kind of a period a query had before the recorder came to it.
pub(super) fn inner(q: &Q) -> Option<Option<&Q>> { match q { Q::Func(f, a, _) if f == WITH => Some(a.first()), _ => None } }

/// Adds the column to the query that data composition wrapped: the last one of a batch.
pub(super) fn add(cfg: &Config, items: &mut [Item]) {
    let Some((Item::Select(u), before)) = items.split_last_mut() else { return };
    for s in &mut u.parts { for f in &mut s.1.from { if let Tbl::Sub(u) = &mut f.t { if !union(cfg, before, u) { for p in &mut u.parts { p.1.fields.push((Q::Const(Value::Undefined), Some(Sym::new(DOC)))) } } } } }
}
fn has(s: &Sel) -> bool { s.fields.iter().any(|f| f.1.as_ref().is_some_and(|n| &*n.name == DOC)) }
/// Whether some part of a union knows the document; the others have none.
fn union(cfg: &Config, before: &mut [Item], u: &mut Union) -> bool {
    if u.parts.iter().any(|p| has(&p.1)) { return true }
    // the first ones would not be the same rows
    let found: Vec<Option<Q>> = u.parts.iter_mut().map(|(_, s)| if s.top.is_some() || super::grouping::split(s) { None } else { s.from.iter_mut().find_map(|f| source(cfg, before, f)) }).collect();
    if found.iter().all(Option::is_none) { return false }
    for ((_, s), q) in u.parts.iter_mut().zip(found) {
        if let Some(q) = &q { if !s.group.is_empty() || s.fields.iter().any(|f| f.0.sums()) { s.group.push(q.clone()) } }
        s.fields.push((q.unwrap_or(Q::Const(Value::Undefined)), Some(Sym::new(DOC))));
    }
    true
}
/// The document of a row of a table, if there is one.
fn source(cfg: &Config, before: &mut [Item], f: &mut Src) -> Option<Q> {
    let alias = f.alias.clone();
    let field = |n: &str| Some(Q::Path(vec![alias, Sym::new(n)]));
    let (p, a) = match &mut f.t { Tbl::Sub(u) => return if union(cfg, before, u) { field(DOC) } else { None }, Tbl::Named(p, a) => (p, a) };
    if p.len() == 1 {
        // a temporary table: the query that made it
        let k = before.iter().rposition(|i| matches!(i, Item::Select(u) if u.parts[0].1.into.as_ref().is_some_and(|n| n.low == p[0].low)))?;
        let (b, u) = before[..=k].split_at_mut(k);
        return match &mut u[0] { Item::Select(u) => if union(cfg, b, u) { field(DOC) } else { None }, _ => None };
    }
    let kind = Kind::by_word(ru(&p[0].low))?;
    let m = &cfg.objects[cfg.find(kind, &p[1].low)?];
    if kind.numbered() || kind == Kind::Journal { return field("Ссылка") }
    m.field("регистратор")?;
    let by = match (kind, p.get(2).map(|v| ru(&v.low))) {
        (Kind::Accum, Some("обороты" | "остатки" | "остаткииобороты")) | (Kind::Ledger, Some("обороты" | "остаткииобороты" | "оборотыдткт")) => true,
        (_, None) | (Kind::Info, Some("срезпоследних" | "срезпервых")) | (Kind::Ledger, Some("движенияссубконто")) => false,
        _ => return None,
    };
    if by {
        if a.len() < 3 { a.resize(3, None) }
        let was = a[2].take().filter(|q| inner(q).is_none());
        a[2] = Some(Q::Func(WITH.into(), was.into_iter().collect(), false));
    }
    field("Регистратор")
}
