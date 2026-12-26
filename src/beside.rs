//! Fields of a tabular section named through the table of its owner: `ГДЕ Т.Товары.Товар = &Товар`, `КОЛИЧЕСТВО(Т.Товары.Товар)`. The section is joined to the owner, so an owner with three lines gives three rows.
use super::*;

/// The query with such sections among its sources, `None` when it names none. A section as a field of its own stays a nested table.
pub(super) fn sections(cfg: &Config, s: &Sel, order: &[Order]) -> Option<(Sel, Vec<Order>)> {
    // the sources that have sections: the alias, the names of the table
    let of: Vec<(Sym, Vec<Sym>, &MetaObj)> = s.from.iter().filter_map(|f| match &f.t { Tbl::Named(p, _) if p.len() == 2 => Some((f.alias.clone(), p.clone(), &cfg.objects[cfg.find(Kind::by_word(ru(&p[0].low))?, &p[1].low)?])), _ => None }).filter(|x| !x.2.tabs.is_empty()).collect();
    if of.is_empty() { return None }
    let mut more: Vec<(Sym, Src)> = vec![];
    let mut see = |q: &mut Q| {
        let Q::Path(p) = q else { return true };
        let named = of.iter().find(|x| p.len() > 2 && x.0.low == p[0].low);
        let (owner, at) = match named { Some(x) => (x, 1), None if p.len() > 1 && !s.from.iter().any(|f| f.alias.low == p[0].low) => match of.iter().find(|x| x.2.tabs.iter().any(|t| *t.low == *p[0].low)) { Some(x) => (x, 0), None => return true }, None => return true };
        let (alias, table, m) = owner;
        if !m.tabs.iter().any(|t| *t.low == *p[at].low) { return true }
        let name = Sym::new(&format!("{}#{}", alias.name, p[at].low));
        if !more.iter().any(|x| x.0.low == name.low) {
            let link = |a: &Sym| Q::Path(vec![a.clone(), Sym::new("Ссылка")]).into();
            let t = Tbl::Named(table.iter().chain([&p[at]]).cloned().collect(), vec![]);
            more.push((name.clone(), Src { t, alias: name.clone(), join: Some(("LEFT JOIN", Some(Q::Bin("=", link(alias), link(&name))))), inner: 0 }));
        }
        p.splice(..=at, [name]);
        true
    };
    let (mut s2, mut order) = (s.clone(), order.to_vec());
    for f in s2.fields.iter_mut().filter(|f| !matches!(f.0, Q::Path(_))) { grouping::turn(&mut f.0, &mut see) }
    for q in s2.filter.iter_mut().chain(&mut s2.group).chain(&mut s2.having).chain(order.iter_mut().map(|o| &mut o.q)) { grouping::turn(q, &mut see) }
    if more.is_empty() { return None }
    s2.from.extend(more.into_iter().map(|x| x.1));
    Some((s2, order))
}
