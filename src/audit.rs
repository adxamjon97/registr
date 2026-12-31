//! `registr check <configuration> <base>`: whether the data of a base agree with each other. Totals are counted anew from records,
//! rows and movements must have their documents. People may work meanwhile: everything is read as of one moment, nothing is written.
use crate::db::{self, Db, Sql, R};
use crate::meta::{Config, Kind, MetaObj};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Rows of totals that differ from the records; `repair` counts them anew.
    Totals,
    /// Rows of a tabular section without their object.
    Rows,
    /// Movements without their document.
    Movements,
}

#[derive(Debug, PartialEq)]
pub struct Finding {
    pub object: String,
    pub fault: Fault,
    pub count: i64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Tables of totals, sections and movements that were looked at.
    pub checked: usize,
    pub findings: Vec<Finding>,
}

/// Looks at everything and changes nothing.
pub fn audit(root: &Path, base: &str) -> R<Report> {
    let base = &*crate::keep::place(base);
    let data = if base.contains("://") { Db::open(base)? } else { crate::keep::check(base)?; Db::look(base)? };
    let config = crate::ext::config(root, &data)?;
    data.wait(20_000)?;
    // one moment for all tables; the end of the transaction takes the temporary tables with it
    data.batch(if data.is_pg() { "BEGIN ISOLATION LEVEL REPEATABLE READ" } else { "BEGIN" })?;
    let report = look(&data, &config);
    data.batch("ROLLBACK")?;
    report
}

/// Counts anew the totals that `audit` has found wrong, and says which registers they were.
pub fn repair(root: &Path, base: &str) -> R<Vec<String>> {
    let names: Vec<String> = audit(root, base)?.findings.into_iter().filter(|finding| finding.fault == Fault::Totals).map(|finding| finding.object).collect();
    let data = Db::open(&crate::keep::place(base))?;
    let config = crate::ext::config(root, &data)?;
    data.wait(20_000)?;
    data.atomic(|| config.objects.iter().filter(|object| names.contains(&title(object))).try_for_each(|object| db::totals(&data, object, true)))?;
    Ok(names)
}

fn title(object: &MetaObj) -> String { format!("{}.{}", object.kind.ru(), object.name) }

fn look(data: &Db, config: &Config) -> R<Report> {
    let mut report = Report::default();
    for object in &config.objects {
        let table = object.table();
        for totals in crate::totals::tables(object) {
            if db::columns(data, &totals.0)?.is_empty() { continue }
            let count = crate::totals::differences(data, object, &totals, |field| db::column(data.is_pg(), field))?;
            report.add(object, Fault::Totals, count);
        }
        for section in &object.tabs {
            let rows = format!("{table}_{}", section.name);
            if db::columns(data, &rows)?.is_empty() { continue }
            let count = number(data, &format!("SELECT COUNT(*) FROM \"{rows}\" AS r WHERE NOT EXISTS(SELECT 1 FROM \"{table}\" AS o WHERE o.\"Ссылка\" = r.\"Ссылка\")"))?;
            report.add(object, Fault::Rows, count);
        }
        if let Some(count) = lost_movements(data, config, object)? { report.add(object, Fault::Movements, count) }
    }
    Ok(report)
}

/// `None`: the object is not a register that documents write into.
fn lost_movements(data: &Db, config: &Config, object: &MetaObj) -> R<Option<i64>> {
    let is_register = matches!(object.kind, Kind::Accum | Kind::Ledger | Kind::Calc | Kind::Info);
    let Some(recorder) = object.fields.iter().find(|field| is_register && field.name == "Регистратор") else { return Ok(None) };
    // a reference is the type of the document and its identifier
    let documents: Vec<String> = recorder.ty.refs.iter().map(|index| &config.objects[*index]).filter(|document| document.kind == Kind::Document).map(|document| format!("SELECT \"Ссылка\" FROM \"{}\"", document.table())).collect();
    let table = object.table();
    if documents.is_empty() || db::columns(data, &table)?.is_empty() { return Ok(None) }
    number(data, &format!("SELECT COUNT(*) FROM \"{table}\" WHERE \"Регистратор\" NOT IN ({})", documents.join(" UNION ALL "))).map(Some)
}

fn number(data: &Db, query: &str) -> R<i64> {
    Ok(match data.rows(query, &[])?.into_iter().flatten().next() { Some(Sql::Int(count)) => count, _ => 0 })
}

impl Report {
    fn add(&mut self, object: &MetaObj, fault: Fault, count: i64) {
        self.checked += 1;
        if count > 0 { self.findings.push(Finding { object: title(object), fault, count }) }
    }
}
