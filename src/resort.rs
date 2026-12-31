//! Texts of a base made before format 2 stood by their bytes: `Яблоко` before `абрикос`, `ЕЛЬ` was not `ель`. This turns their
//! columns to the order of `collate::in_base` without writing the rows again: only the indexes are made anew.
use crate::db::{Db, Sql, R};

/// May be cut short at any moment: the base remembers its format after this, and the next start does all of it again.
pub(crate) fn texts(base: &Db) -> R<()> {
    if base.is_pg() { return texts_of_postgres(base) }
    let tables: Vec<(String, String)> = base.rows("SELECT name, sql FROM sqlite_schema WHERE type = 'table' AND sql LIKE '%TEXT%'", &[])?.into_iter()
        .filter_map(|row| match <[Sql; 2]>::try_from(row) { Ok([Sql::Text(name), Sql::Text(sql)]) if is_of_configuration(&name) => Some((name, sql)), _ => None })
        .collect();
    let turned: Vec<(&String, String)> = tables.iter().map(|(name, sql)| (name, with_order(sql))).filter(|(name, sql)| tables.iter().any(|(old, was)| old == *name && was != sql)).collect();
    if !turned.is_empty() {
        // two texts that were different keys of a total may be one now: totals are counted anew from the records when they are not there
        turned.iter().filter(|(name, _)| name.contains("_Итоги")).try_for_each(|(name, _)| base.batch(&format!("DROP TABLE \"{name}\"")))?;
        base.batch("PRAGMA writable_schema = ON")?;
        let written = base.atomic(|| -> R<()> {
            for (name, sql) in &turned { base.run("UPDATE sqlite_schema SET sql = ?1 WHERE type = 'table' AND name = ?2", &[Sql::Text(sql.clone()), Sql::Text((*name).clone())])?; }
            let version = base.rows("PRAGMA schema_version", &[])?;
            let Some([Sql::Int(version)]) = version.first().map(|row| &row[..]) else { return Err("Версия схемы базы не читается".into()) };
            base.batch(&format!("PRAGMA schema_version = {}", version + 1))
        });
        base.batch("PRAGMA writable_schema = RESET")?;
        written?;
    }
    base.batch("REINDEX WORDS")
}

/// PostgreSQL makes the indexes of a changed column anew by itself.
fn texts_of_postgres(base: &Db) -> R<()> {
    let columns = base.rows("SELECT table_name::text, column_name::text FROM information_schema.columns WHERE table_schema = current_schema() AND data_type = 'text' AND collation_name IS DISTINCT FROM 'registr_words' ORDER BY 1, 2", &[])?;
    let mut tables: Vec<(String, Vec<String>)> = vec![];
    for row in columns {
        let Ok([Sql::Text(table), Sql::Text(column)]) = <[Sql; 2]>::try_from(row) else { continue };
        if !is_of_configuration(&table) || column.starts_with('#') { continue }
        if tables.last().is_none_or(|last| last.0 != table) { tables.push((table, vec![])) }
        if let Some(last) = tables.last_mut() { last.1.push(column) }
    }
    base.atomic(|| tables.iter().try_for_each(|(table, columns)| {
        if table.contains("_Итоги") { return base.batch(&format!("DROP TABLE \"{table}\"")) }
        let changes: Vec<String> = columns.iter().map(|column| format!("ALTER COLUMN \"{column}\" TYPE text COLLATE registr_words")).collect();
        base.batch(&format!("ALTER TABLE \"{table}\" {}", changes.join(", ")))
    }))
}

/// Tables of the program itself begin with a line, those of the search with small Latin letters.
fn is_of_configuration(name: &str) -> bool { name.chars().next().is_some_and(|first| first.is_alphabetic() && !first.is_ascii()) }

/// The text of `CREATE TABLE` where columns of texts have the order of words. Numbers are kept as texts, too, and have an order already.
fn with_order(sql: &str) -> String {
    const COLUMN: &str = "\" TEXT";
    let mut out = String::with_capacity(sql.len() + 64);
    let mut rest = sql;
    while let Some(at) = rest.find(COLUMN) {
        let (before, after) = rest.split_at(at + COLUMN.len());
        out.push_str(before);
        let is_own = before[..at].rsplit('"').next().is_some_and(|name| name.starts_with('#'));
        if !is_own && !after.trim_start().starts_with("COLLATE") { out.push_str(" COLLATE WORDS") }
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_texts_get_an_order() {
        let old = "CREATE TABLE \"Справочник_Товары\"(\"Ссылка\" BLOB PRIMARY KEY,\"Код\" TEXT,\"Цена\" TEXT COLLATE DEC, \"#Автор\" TEXT,\"Адрес\" TEXT)";
        let new = "CREATE TABLE \"Справочник_Товары\"(\"Ссылка\" BLOB PRIMARY KEY,\"Код\" TEXT COLLATE WORDS,\"Цена\" TEXT COLLATE DEC, \"#Автор\" TEXT,\"Адрес\" TEXT COLLATE WORDS)";
        assert_eq!(with_order(old), new, "numbers and the author stay");
        assert_eq!(with_order(new), new, "the second time changes nothing");
    }
}
