//! `РазвернутьАвтоПоля` of the composer of settings: in place of automatic fields and orders stand those they mean.
use crate::dcs::{copy, part_of, Part};
use crate::dcs_run::path_of;
use crate::value::Value;
use std::collections::HashSet;

const INNER: [&str; 5] = ["структура", "строки", "колонки", "точки", "серии"];
fn field(p: &Part) -> Option<String> { path_of(&p.at("поле")).map(|p| p.to_lowercase()) }
/// `sums`: resources of the schema. A field goes to the group it belongs to, a resource to every one, and the rest to detailed records.
fn go(part: &Part, chosen: &[Value], order: &[Value], sums: &HashSet<String>, up: &[String]) {
    for low in INNER {
        for g in part.inside(low) {
            let Some(g) = part_of(&g) else { continue };
            let by: Vec<String> = g.inside("полягруппировки").iter().filter_map(part_of).filter_map(field).collect();
            if let Some(f) = part_of(&g.at("полягруппировки")) { f.items.borrow_mut().retain(|x| part_of(x).is_none_or(|x| x.kind != "АвтоПолеГруппировкиКомпоновкиДанных")) }
            let of = |list: &[String], f: &str| list.iter().any(|n| f == n || f.strip_prefix(&**n).is_some_and(|r| r.starts_with('.')));
            let keep = |v: &&Value| part_of(v).and_then(field).is_some_and(|f| sums.contains(&f) || if by.is_empty() { !of(up, &f) } else { of(&by, &f) });
            let spread = |low: &str, auto: &str, all: &[Value]| {
                if let Some(l) = part_of(&g.at(low)) {
                    let old = l.list();
                    *l.items.borrow_mut() = old.into_iter().flat_map(|x| if part_of(&x).is_some_and(|p| p.kind == auto) { all.iter().filter(keep).map(copy).collect() } else { vec![x] }).collect();
                }
            };
            spread("выбор", "АвтоВыбранноеПолеКомпоновкиДанных", chosen);
            spread("порядок", "АвтоЭлементПорядкаКомпоновкиДанных", order);
            let mut up = up.to_vec();
            up.extend(by.iter().cloned());
            go(g, chosen, order, sums, &up);
        }
    }
}
/// Folders of fields give what is in them.
fn flat(v: Vec<Value>, out: &mut Vec<Value>) { for x in v { match part_of(&x) { Some(p) if p.kind == "ГруппаВыбранныхПолейКомпоновкиДанных" => flat(p.list(), out), _ => out.push(x) } } }
pub(crate) fn spread(schema: &Value, settings: &Value) {
    let Some(set) = part_of(settings) else { return };
    let sums = part_of(schema).map(|s| s.inside("поляитога")).unwrap_or_default().iter().filter_map(part_of).map(|t| t.str("путькданным").to_lowercase()).collect();
    let mut chosen = vec![];
    flat(set.inside("выбор"), &mut chosen);
    go(set, &chosen, &set.inside("порядок"), &sums, &[]);
}
