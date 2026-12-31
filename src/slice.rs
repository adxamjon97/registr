//! `СрезПоследних` and `СрезПервых` over a whole register without reading its history. The index of the dimensions with the period
//! is walked from one set of dimensions to the next, and each set takes its one record from the same index. A million prices of
//! ten thousand goods take ten thousand steps instead of a million rows and their sorting.
use crate::meta::{Kind, MetaObj, Role};
use crate::query::Q;

/// An index of `MAX_DIMENSIONS` fields and the period; a register with more is read by its records.
const MAX_DIMENSIONS: usize = 7;

fn dimensions(register: &MetaObj) -> Vec<&crate::meta::Field> { register.fields.iter().filter(|field| field.role == Role::Dim).collect() }

/// Whether the index of the dimensions ends with the period, so that a slice may walk it.
#[must_use]
pub(crate) fn has_index(register: &MetaObj) -> bool {
    let count = dimensions(register).len();
    register.kind == Kind::Info && register.periodic && (1..=MAX_DIMENSIONS).contains(&count)
}

/// Whether to walk all sets of dimensions under this filter. A filter by the first dimension or by one with its own index finds
/// its few records itself; one by a resource says nothing about the sets.
#[must_use]
pub(crate) fn is_walk_better(register: &MetaObj, filter: &Q) -> bool {
    let all = dimensions(register);
    let mut is_better = true;
    crate::query::walk(filter, &mut |part| match part {
        Q::Path(path) => is_better &= path.len() == 1 && all.iter().skip(1).any(|field| field.low == *path[0].low && !field.index),
        Q::In(_, _, Some(_)) | Q::InTree(..) | Q::Nested(..) | Q::Dot(..) | Q::Star(_) => is_better = false,
        _ => {}
    });
    is_better
}

/// The rows of the slice. `records`: a condition on a record `r`; `sets`: the same filter on a set of dimensions `k`.
#[must_use]
pub(crate) fn walk(register: &MetaObj, is_pg: bool, is_last: bool, records: &str, sets: Option<&str>) -> String {
    let table = register.table();
    let names: Vec<String> = dimensions(register).iter().map(|field| format!("\"{}\"", field.name)).collect();
    let of = |alias: &str| names.iter().map(|name| format!("{alias}.{name}")).collect::<Vec<_>>().join(", ");
    let (own, next, set) = (names.join(", "), of("y"), of("k"));
    let same = names.iter().map(|name| format!("r.{name} = k.{name}")).collect::<Vec<_>>().join(" AND ");
    let fields = register.fields.iter().map(|field| format!("r.\"{}\"", field.name)).collect::<Vec<_>>().join(", ");
    let order = if is_last { "DESC" } else { "ASC" };
    let filter = sets.map_or(String::new(), |sets| format!(" WHERE {sets}"));
    let first = format!("SELECT * FROM (SELECT {next} FROM \"{table}\" y ORDER BY {next} LIMIT 1) AS q");
    let after = |what: &str| format!("SELECT {what} FROM \"{table}\" y WHERE ({next}) > ({set}) ORDER BY {next} LIMIT 1");
    let one = |what: &str| format!("SELECT {what} FROM \"{table}\" r WHERE {same} AND {records} ORDER BY r.\"Период\" {order} LIMIT 1");
    let (step, record) = if is_pg {
        (format!("CROSS JOIN LATERAL ({}) AS x", after(&next)), format!("CROSS JOIN LATERAL ({}) AS r", one("r.*")))
    } else {
        (format!("CROSS JOIN \"{table}\" x ON x.rowid = ({})", after("y.rowid")), format!("CROSS JOIN \"{table}\" r ON r.rowid = ({})", one("r.rowid")))
    };
    format!("(WITH RECURSIVE k({own}) AS ({first} UNION ALL SELECT {} FROM k {step}) SELECT {fields} FROM k {record}{filter})", of("x"))
}

