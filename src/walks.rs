//! `РезультатЗапроса.Выбрать(обход, группировки, группировки для значений)`: which rows of a result with totals a selection goes through.
use super::*;

/// Names of groupings in one string as their numbers from 1; 0 is the overall total.
fn points(r: &Rows, names: &str) -> R<Vec<usize>> {
    names.split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| match r.plan.points.iter().position(|p| p.name.to_lowercase() == n) {
        Some(p) => Ok(p + 1),
        None if matches!(n, "общие" | "overall") => Ok(0),
        None => Err(format!("В результате запроса нет группировки «{n}»")),
    }).collect()
}
/// The rows under `of` (or of the whole result) as numbers in the given rows. `deep`: parents of a hierarchy stand above their items; otherwise
/// all of them go one after another. `names`: which groupings, else the next one; the rows of several go as they stand in the result, with
/// `deep` those of an inner one are under the row of an outer one. `all`: a row for each value the grouping has in the whole result («все», the periods
/// of `ПЕРИОДАМИ` among them) or, with names of groupings, in what the values of those above have in the whole result.
pub(crate) fn pick(r: &Rc<Rows>, of: Option<usize>, deep: bool, names: &str, all: &str) -> R<(Rc<Rows>, Vec<usize>)> {
    let want = points(r, names)?;
    let node = of.and_then(|i| r.tree.get(i)).copied();
    if !all.is_empty() && !r.plan.points.is_empty() {
        let like = if matches!(all, "все" | "all") { vec![] } else { points(r, all)? };
        if want.len() > 1 { return Err("Выбрать() со всеми значениями нескольких группировок сразу не поддерживается, обходите их одну в другой".into()) }
        let inside = node.is_some_and(|n| matches!(n.kind, RowKind::Tree(_)));
        let k = want.first().copied().unwrap_or(node.map_or(1, |n| n.point + !(deep && inside) as usize));
        // under the last grouping there are only detail rows
        if let Some(p) = k.checked_sub(1).and_then(|k| r.plan.points.get(k)) {
            if node.is_some_and(|n| n.point > k || n.point == k && !inside) { return Ok((r.clone(), vec![])); }
            return every(r, of, node, deep, !want.is_empty(), k, p, &like);
        }
    }
    if r.tree.is_empty() { return Ok((r.clone(), r.children(of))); }
    let here = node.map(|n| n.point);
    let mut list = vec![];
    if want.is_empty() {
        if deep { list = r.children(of) } else {
            // what is under a parent of a hierarchy was given beside it
            for i in r.children(of) { if here.is_none_or(|h| r.tree[i].point > h) { flat(r, i, &mut list) } }
        }
    } else {
        let last = want.iter().copied().max().unwrap_or(0);
        fn find(r: &Rows, of: Option<usize>, want: &[usize], last: usize, deep: bool, list: &mut Vec<usize>) {
            for i in r.children(of) {
                let p = r.tree[i].point;
                if p > last { continue }
                let is = want.contains(&p);
                if is { list.push(i) }
                if !is || !deep { find(r, Some(i), want, last, deep, list) }
            }
        }
        find(r, of, &want, last, deep, &mut list);
    }
    Ok((r.clone(), list))
}
/// Rows of one point; a parent of a hierarchy may hold others of the same point.
fn flat(r: &Rows, i: usize, out: &mut Vec<usize>) {
    out.push(i);
    if let RowKind::Tree(_) = r.tree[i].kind { for k in r.children(Some(i)) { if r.tree[k].point == r.tree[i].point { flat(r, k, out) } } }
}
/// New rows for each value of the grouping `k`, also for those without records under `of`.
#[allow(clippy::too_many_arguments)]
fn every(r: &Rc<Rows>, of: Option<usize>, node: Option<Node>, deep: bool, named: bool, k: usize, p: &Point, like: &[usize]) -> R<(Rc<Rows>, Vec<usize>)> {
    let detail = |i: &usize| r.tree[*i].kind == RowKind::Detail;
    let (from, to) = match of { Some(i) => (i + 1, r.tree[i].end), None => (0, r.rows.len()) };
    let rows: Vec<Vec<Value>> = (from..to).filter(detail).map(|i| r.rows[i].clone()).collect();
    let above = node.map_or(0, |n| n.point);
    let mut by: Vec<(usize, Value)> = of.map_or(vec![], |i| r.plan.points[..above].iter().map(|p| (p.col, r.rows[i][p.col].clone())).collect());
    // a value is of a group when it is the same or, for a parent, somewhere under it
    let under = |v: &Value, top: &Value| Key::of(v) == Key::of(top) || r.plan.above(v).iter().any(|u| Key::of(u) == Key::of(top));
    let mut values: Vec<&Value> = p.values.iter().collect();
    let near: Vec<&(usize, Value)> = like.iter().filter(|l| **l > 0 && **l <= above && **l != k).map(|l| &by[*l - 1]).collect();
    if !near.is_empty() {
        let (mut seen, mut known) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        for x in (0..r.rows.len()).filter(detail).map(|i| &r.rows[i]) { seen.insert(Key::of(&x[p.col])); if near.iter().all(|(c, v)| under(&x[*c], v)) { known.insert(Key::of(&x[p.col])); } }
        // periods that `ПЕРИОДАМИ` adds have no records anywhere
        values.retain(|v| { let v = Key::of(v); known.contains(&v) || !seen.contains(&v) });
    }
    let mut parts: HashMap<Key, Vec<usize>> = HashMap::new();
    for (i, x) in rows.iter().enumerate() { parts.entry(Key::of(&x[p.col])).or_default().push(i); }
    let mut out = Rows { cols: r.cols.clone(), plan: r.plan.clone(), ..Default::default() };
    let level = node.map_or(0, |n| n.level + 1);
    if let Some(only) = p.tree {
        // under a parent of the same hierarchy: what is in it
        let top = by.get(k - 1).map(|b| Key::of(&b.1));
        let mut groups = vec![];
        for v in values {
            let mut up = r.plan.above(v);
            if let Some(t) = &top { match up.iter().position(|u| Key::of(u) == *t) { Some(n) => up.truncate(n), None if Key::of(v) == *t => up.clear(), None => continue } }
            groups.push((up, v.clone(), parts.remove(&Key::of(v)).unwrap_or_default()));
        }
        r.plan.branch(&rows, forest(groups, only), k - 1, level, &mut by, &mut out)?;
    } else { for v in values { r.plan.group(&rows, parts.remove(&Key::of(v)).unwrap_or_default(), v.clone(), k - 1, level, &mut by, &mut out)?; } }
    let mut list = vec![];
    for i in out.children(None) { if named && out.tree[i].point != k { continue } if deep { list.push(i) } else { flat(&out, i, &mut list) } }
    Ok((Rc::new(out), list))
}
