//! Which release of the program has worked with a base last: a newer one makes a copy first, and one that is too old does not touch the data.
use crate::db::{Db, Sql, R};
use std::path::{Path, PathBuf};

/// Raised when an older program could spoil what this one writes.
const FORMAT: i64 = 2;
const RELEASE: &str = env!("CARGO_PKG_VERSION");
const TABLE: &str = "_Программа";
/// Copies made before updates that are kept beside a base; older ones are removed.
const COPIES: usize = 3;

/// What a base remembers; a base of an early release remembers nothing.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Origin {
    release: String,
    format: i64,
}

impl Origin {
    pub(crate) fn of(base: &Db) -> R<Origin> {
        if crate::db::columns(base, TABLE)?.is_empty() { return Ok(Origin::default()) }
        let rows = base.rows(&format!("SELECT \"Версия\", \"Формат\" FROM \"{TABLE}\""), &[])?;
        Ok(match rows.first().map(|row| &row[..]) {
            Some([Sql::Text(release), Sql::Int(format)]) => Origin { release: release.clone(), format: *format },
            _ => Origin::default(),
        })
    }

    /// An error when the base was changed by a program that this one does not understand.
    pub(crate) fn admit(&self) -> R<()> {
        if self.format <= FORMAT { return Ok(()) }
        Err(format!("База изменена более новой версией Registr ({}), а эта программа {RELEASE}. Обновите программу: данные не тронуты", self.release))
    }

    /// Texts of the base stand by their bytes, as before format 2.
    pub(crate) fn is_unsorted(&self) -> bool { self.format < 2 }

    /// A program of a later release has not opened the base yet. Going back to an earlier release needs no copy.
    pub(crate) fn is_older(&self) -> bool { numbers(&self.release) < numbers(RELEASE) }
}

fn numbers(release: &str) -> Vec<u32> { release.split(['.', '-']).map_while(|part| part.parse().ok()).collect() }

/// The base remembers this release.
pub(crate) fn note(base: &Db) -> R<()> {
    base.batch(&format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"Версия\" TEXT, \"Формат\" BIGINT); DELETE FROM \"{TABLE}\";"))?;
    base.run(&format!("INSERT INTO \"{TABLE}\"(\"Версия\", \"Формат\") VALUES(?1, ?2)"), &[Sql::Text(RELEASE.into()), Sql::Int(FORMAT)])?;
    Ok(())
}

/// A free name beside the base: `base.копия-20261231-101500.db`.
pub(crate) fn name_of_copy(path: &str, word: &str) -> String {
    let base = Path::new(path);
    let stamp = crate::value::date_text(crate::value::now(), "yyyyMMdd-HHmmss");
    let name = |turn: usize| base.with_file_name(format!("{}.{word}-{stamp}{}.db", stem(base), if turn == 0 { String::new() } else { format!("-{turn}") }));
    (0..).map(name).find(|file| !file.exists()).unwrap_or_default().to_string_lossy().into_owned()
}

/// The first start of a new release: a copy of the base as the old one has left it.
pub(crate) fn copy_before_update(base: &Db, path: &str) -> R<()> {
    if base.is_pg() { return Err("копию базы PostgreSQL делает pg_dump".into()) }
    if path == ":memory:" || path.is_empty() { return Ok(()) }
    let word = format!("до-{RELEASE}");
    crate::keep::save_data(path, &name_of_copy(path, &word))?;
    old_copies(Path::new(path)).into_iter().skip(COPIES).for_each(|file| { let _ = std::fs::remove_file(file); });
    Ok(())
}

/// Copies made by `copy_before_update`, new ones first. A file is one only when the whole name fits.
fn old_copies(base: &Path) -> Vec<PathBuf> {
    let start = format!("{}.до-", stem(base));
    let folder = base.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (release, stamp) = name.strip_prefix(&start)?.strip_suffix(".db")?.split_once('-')?;
        let is_ours = release.split('.').all(|part| part.parse::<u32>().is_ok()) && stamp.len() >= 15 && stamp.chars().all(|sign| sign.is_ascii_digit() || sign == '-');
        is_ours.then(|| (stamp.to_string(), entry.path()))
    }).collect();
    found.sort_by(|left, right| right.0.cmp(&left.0));
    found.into_iter().map(|copy| copy.1).collect()
}

fn stem(base: &Path) -> String { base.file_stem().unwrap_or_default().to_string_lossy().into_owned() }
