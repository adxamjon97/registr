//! Copies of a base that is one file: `save` makes one while people work, `restore` puts it back.
//! A copy is a base like any other: it may be opened to look what is in it.
use crate::db::{e, Db, Sql, R};
use std::path::{Path, PathBuf};

/// What a copy is: bytes of its file and tables in it.
#[derive(Debug, PartialEq)]
pub struct Copy { pub bytes: u64, pub tables: i64, pub events: Events }
/// The event journal beside a base: how many events are in it, or what is wrong with it. The base itself is whole all the same.
#[derive(Clone, Debug, PartialEq)]
pub enum Events { None, Kept(i64), Bad(String) }

/// A name beside `p`, so that a rename stays inside one disk.
fn beside(p: &Path, tail: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(tail); p.with_file_name(n) }
fn text(p: &Path) -> R<&str> { p.to_str().ok_or_else(|| format!("Имя файла не в UTF-8: {}", p.display())) }
fn file(base: &str) -> R<&Path> {
    if base.contains("://") { return Err("Копию базы PostgreSQL делает pg_dump, а возвращает pg_restore".into()); }
    let p = Path::new(base);
    if p.is_file() { Ok(p) } else { Err(format!("Нет файла базы: {base}")) }
}
/// A file that is there only until it is given its name.
struct Draft(PathBuf);
impl Draft {
    fn new(near: &Path) -> R<Draft> {
        let mut b = [0; 6];
        crate::db::random(&mut b).map_err(e)?;
        Ok(Draft(beside(near, &format!(".{}.tmp", crate::value::hex(&b)))))
    }
    fn name(self, to: &Path) -> R<()> {
        // open for writing: Windows refuses to flush a file that is open only for reading
        std::fs::OpenOptions::new().write(true).open(&self.0).and_then(|f| f.sync_all()).map_err(|x| format!("{}: {x}", self.0.display()))?;
        std::fs::rename(&self.0, to).map_err(|x| format!("{}: {x}", to.display()))?;
        // the name itself must reach the disk too; Windows does not open folders as files and does not need it
        #[cfg(unix)]
        if let Some(d) = to.parent() { let d = if d.as_os_str().is_empty() { Path::new(".") } else { d }; std::fs::File::open(d).and_then(|f| f.sync_all()).map_err(|x| format!("{}: {x}", d.display()))?; }
        Ok(())
    }
}
impl Drop for Draft { fn drop(&mut self) { for t in ["", "-wal", "-shm", "-journal"] { let _ = std::fs::remove_file(beside(&self.0, t)); } } }

/// The journal of a base, if there is one: every page of it is read.
fn events(base: &str) -> Events {
    let f = crate::journal::file(base);
    if !Path::new(&f).is_file() { return Events::None }
    let r = whole(&f).and_then(|db| match db.rows(&format!("SELECT count(*) FROM \"{}\"", crate::journal::TABLE), &[])?.first().map(|r| &r[..]) { Some([Sql::Int(n)]) => Ok(*n), _ => Err("нет таблицы".into()) });
    match r { Ok(n) => Events::Kept(n), Err(x) => Events::Bad(format!("{f}: {x}")) }
}
/// Copies the journal beside a copy of its base; what goes wrong is told, the base goes on without it.
fn copy_events(from: &str, to: &str) -> Events {
    let (f, t) = (crate::journal::file(from), crate::journal::file(to));
    match events(from) {
        Events::Kept(_) => {}
        x => return x,
    }
    let r = (|| {
        let d = Draft::new(Path::new(&t))?;
        let db = Db::look(&f)?;
        db.wait(20_000)?;
        db.run("VACUUM INTO ?1", &[Sql::Text(text(&d.0)?.into())])?;
        d.name(Path::new(&t))
    })();
    match r { Ok(()) => events(to), Err(x) => Events::Bad(format!("{f}: {x}")) }
}
/// Opens a file to look at it when every page of it is good.
fn whole(base: &str) -> R<Db> {
    let p = Path::new(base);
    let mut head = [0; 16];
    { use std::io::Read; std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut head)).map_err(|_| format!("Это не файл базы: {base}"))?; }
    if &head != b"SQLite format 3\0" { return Err(format!("Это не файл базы: {base}")); }
    let db = Db::look(base).map_err(|x| format!("Файл базы поврежден: {x}"))?;
    let bad: Vec<String> = db.rows("PRAGMA integrity_check(5)", &[]).map_err(|x| format!("Файл базы поврежден: {x}"))?.into_iter().filter_map(|r| match &r[..] { [Sql::Text(t)] if t != "ok" => Some(t.clone()), _ => None }).collect();
    if !bad.is_empty() { return Err(format!("Файл базы поврежден:\n{}", bad.join("\n"))); }
    Ok(db)
}
/// Whether the file of a base is whole and a base of Registr, and its journal.
pub fn check(base: &str) -> R<Copy> {
    let base = &*place(base);
    let p = file(base)?;
    let db = whole(base)?;
    let tables = match db.rows("SELECT count(*) FROM sqlite_master WHERE type = 'table'", &[])?.first().map(|r| &r[..]) { Some([Sql::Int(n)]) => *n, _ => 0 };
    if tables == 0 { return Err(format!("В базе нет ни одной таблицы: {base}")); }
    Ok(Copy { bytes: std::fs::metadata(p).map_err(e)?.len(), tables, events: events(base) })
}
/// Makes a copy of a base as it is at one moment; others go on working and are not in it with what they have not finished.
/// The copy gets its name only when it is whole and has been read again. A file that is there already is not touched.
pub fn save(base: &str, to: &str) -> R<Copy> {
    let mut copy = save_data(base, to)?;
    copy.events = copy_events(&place(base), to);
    Ok(copy)
}
/// The same without the journal: a copy before an update.
pub(crate) fn save_data(base: &str, to: &str) -> R<Copy> {
    let base = &*place(base);
    file(base)?;
    let to = Path::new(to);
    for p in [to.to_path_buf(), crate::journal::file(text(to)?).into()] { if p.exists() { return Err(format!("Файл уже есть: {}", p.display())); } }
    let d = Draft::new(to)?;
    let db = Db::look(base)?;
    db.wait(20_000)?;
    db.run("VACUUM INTO ?1", &[Sql::Text(text(&d.0)?.into())])?;
    let copy = check(text(&d.0)?)?;
    d.name(to)?;
    Ok(copy)
}
/// Puts a copy in the place of a base. The base that was there stays beside under a name with the time, and that name is given back.
pub fn restore(copy: &str, base: &str) -> R<(Copy, Option<PathBuf>)> {
    if base.contains("://") { return Err("Копию базы PostgreSQL делает pg_dump, а возвращает pg_restore".into()); }
    let base = &*place(base);
    let mut c = check(copy)?;
    let to = Path::new(base);
    if to.exists() && std::fs::canonicalize(to).ok() == std::fs::canonicalize(copy).ok() { return Err("Копия и база: один и тот же файл".into()); }
    let d = Draft::new(to)?;
    // not a copy of bytes: the copy may be open, with its last changes in a file beside
    Db::look(copy)?.run("VACUUM INTO ?1", &[Sql::Text(text(&d.0)?.into())])?;
    let old = if to.exists() {
        alone(base)?;
        let stamp = crate::value::date_text(crate::value::now(), "yyyyMMdd-HHmmss");
        let old = (1..).map(|n| beside(to, &if n == 1 { format!(".{stamp}.old") } else { format!(".{stamp}-{n}.old") })).find(|p| !p.exists()).unwrap_or_default();
        std::fs::rename(to, &old).map_err(|x| format!("{base}: {x}"))?;
        Some(old)
    } else { None };
    if let Err(x) = d.name(to) {
        if let Some(o) = &old { std::fs::rename(o, to).map_err(|y| format!("{x}; прежняя база осталась в файле {}: {y}", o.display()))?; }
        return Err(x);
    }
    // the journal goes with its base; a copy without one leaves the journal where it is: by its number it knows whether it is of this base
    if !matches!(c.events, Events::None) {
        let f = crate::journal::file(base);
        if Path::new(&f).exists() { crate::journal::aside(&f, &match &old { Some(o) => crate::journal::file(text(o)?), None => crate::journal::stamped(&f, "old") }); }
        let left = Path::new(&f).exists();
        c.events = if left { Events::Bad(format!("{f}: файл занят или остался от другой базы")) } else { copy_events(copy, base) };
    }
    Ok((c, old))
}
/// Moves all changes into the file of a base. SQLite lets only the last connection do it: others that are open give an error.
fn alone(base: &str) -> R<()> {
    let busy = |x: String| format!("База открыта в другой программе, закройте ее: {x}");
    let db = Db::open(base)?;
    db.wait(2_000)?;
    match db.rows("PRAGMA journal_mode=DELETE", &[]).map_err(busy)?.first().map(|r| &r[..]) {
        Some([Sql::Text(m)]) if m == "delete" => Ok(()),
        _ => Err(busy(base.into())),
    }
}

/// The file of a base that is given by its folder, as 1C gives them. Modules may keep files of their own beside it.
const INSIDE: &str = "registr.db";
pub fn place(base: &str) -> String { if !base.contains("://") && (base.ends_with(std::path::MAIN_SEPARATOR) || std::path::Path::new(base).is_dir()) { std::path::Path::new(base).join(INSIDE).to_string_lossy().into_owned() } else { base.into() } }
/// The folder that a module sees as the place of such a base.
pub(crate) fn folder_of(file: &str) -> Option<&str> { file.strip_suffix(INSIDE)?.strip_suffix(std::path::MAIN_SEPARATOR).filter(|d| !d.is_empty()) }
#[test]
fn a_base_is_a_file_or_a_folder() {
    let d = std::env::temp_dir();
    let f = place(&d.to_string_lossy());
    assert!(f.ends_with(INSIDE) && std::path::Path::new(folder_of(&f).unwrap()) == std::path::Path::new(d.to_string_lossy().trim_end_matches('/')));
    assert_eq!((place("/x/y.db"), folder_of("/x/y.db"), place("postgres://h/b/")), ("/x/y.db".into(), None, "postgres://h/b/".into()));
}
