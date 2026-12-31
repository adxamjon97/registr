//! Data outlive a lost process, a new release and a wrong total.
use registr::audit::{Fault, audit, repair};
use registr::db::Db;
use registr::interp::Interp;
use registr::ui;
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo") }

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("registr-safe-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
    fn base(&self) -> String { self.0.join("base.db").to_string_lossy().into_owned() }
    fn copies(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0).unwrap().flatten().map(|file| file.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with("base.до-") && name.ends_with(".db")).collect();
        names.sort();
        names
    }
}

/// A base with documents, movements and totals.
fn filled(folder: &Folder) -> String {
    let base = folder.base();
    let done = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).args(["fill".as_ref(), root().as_os_str(), base.as_ref(), "--rows".as_ref(), "60".as_ref()]).output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    base
}

fn sql(base: &str, text: &str) { Db::open(base).unwrap().batch(text).unwrap() }
fn count(base: &str, text: &str) -> String { format!("{:?}", Db::open(base).unwrap().rows(text, &[]).unwrap()) }

#[test]
fn a_commit_waits_for_the_disk() {
    let folder = Folder::new("disk");
    assert_eq!(count(&folder.base(), "PRAGMA synchronous"), "[[Int(2)]]", "2 is FULL: a power cut must not take a posted document away");
}

#[test]
fn the_first_start_of_a_new_release_copies_the_base() {
    let folder = Folder::new("copy");
    let base = filled(&folder);
    assert_eq!(folder.copies().len(), 0, "a new base has nothing to copy");
    sql(&base, "UPDATE \"_Программа\" SET \"Версия\" = '0.1.0'");
    let before = count(&base, "SELECT COUNT(*) FROM \"Документ_Реализация\"");
    Interp::open(&root(), &base).unwrap();
    let copies = folder.copies();
    assert_eq!(copies.len(), 1, "one copy before the new release touches the base: {copies:?}");
    assert_eq!(count(&folder.0.join(&copies[0]).to_string_lossy(), "SELECT COUNT(*) FROM \"Документ_Реализация\""), before, "the copy holds the same documents");
    Interp::open(&root(), &base).unwrap();
    assert_eq!(folder.copies().len(), 1, "the second start of the same release copies nothing");
}

#[test]
fn a_base_without_a_mark_is_of_an_early_release() {
    let folder = Folder::new("early");
    let base = filled(&folder);
    sql(&base, "DROP TABLE \"_Программа\"");
    Interp::open(&root(), &base).unwrap();
    assert_eq!(folder.copies().len(), 1, "a base of 0.3 and earlier is copied too");
}

#[test]
fn only_three_copies_are_kept_and_other_files_are_not_touched() {
    let folder = Folder::new("three");
    let base = filled(&folder);
    let mine = ["base.до-ремонта.db", "base.до-0.1.0-важная.db", "other.до-0.1.0-20250101-101010.db"];
    let old = ["20250101", "20250201", "20250301", "20250401"].map(|day| format!("base.до-0.1.0-{day}-101010.db"));
    mine.iter().map(|name| name.to_string()).chain(old.iter().cloned()).for_each(|name| std::fs::write(folder.0.join(name), "x").unwrap());
    sql(&base, "UPDATE \"_Программа\" SET \"Версия\" = '0.1.0'");
    Interp::open(&root(), &base).unwrap();
    assert!(mine.iter().all(|name| folder.0.join(name).exists()), "files of people stay");
    assert_eq!(old.iter().map(|name| folder.0.join(name).exists()).collect::<Vec<_>>(), [false, false, true, true], "the oldest go first");
}

#[test]
fn an_older_program_does_not_open_a_base_of_a_newer_one() {
    let folder = Folder::new("newer");
    let base = filled(&folder);
    sql(&base, "UPDATE \"_Программа\" SET \"Версия\" = '9.0.0', \"Формат\" = 99");
    let before = std::fs::read(&base).unwrap();
    let refused = Interp::open(&root(), &base).err().map(|error| error.to_string()).unwrap_or_default();
    assert!(refused.contains("9.0.0") && refused.contains("Обновите программу"), "{refused}");
    assert_eq!(std::fs::read(&base).unwrap() == before, true, "not a byte is changed");
}

#[test]
fn wrong_totals_are_found_and_counted_anew() {
    let folder = Folder::new("totals");
    let base = filled(&folder);
    let clean = audit(&root(), &base).unwrap();
    assert!(clean.checked > 5 && clean.findings.is_empty(), "{clean:?}");
    let tables = count(&base, "SELECT name FROM sqlite_master WHERE type='table' AND name LIKE 'РегистрНакопления_ОстаткиТоваров%'");
    let totals = tables.split('"').find(|name| name.starts_with("РегистрНакопления_ОстаткиТоваров") && name.to_lowercase().contains("итог")).unwrap_or_else(|| panic!("{tables}")).to_string();
    sql(&base, &format!("DELETE FROM \"{totals}\" WHERE rowid = (SELECT MIN(rowid) FROM \"{totals}\")"));
    let found = audit(&root(), &base).unwrap().findings;
    assert_eq!(found.iter().map(|finding| (finding.object.as_str(), finding.fault)).collect::<Vec<_>>(), [("РегистрНакопления.ОстаткиТоваров", Fault::Totals)], "one register is wrong");
    assert_eq!(repair(&root(), &base).unwrap(), ["РегистрНакопления.ОстаткиТоваров"], "only that register is counted anew");
    assert_eq!(audit(&root(), &base).unwrap().findings, [], "and now it agrees");
}

#[test]
fn rows_and_movements_without_a_document_are_found() {
    let folder = Folder::new("lost");
    let base = filled(&folder);
    sql(&base, "DELETE FROM \"Документ_Реализация\" WHERE \"Ссылка\" = (SELECT MIN(\"Ссылка\") FROM \"Документ_Реализация\" WHERE \"Проведен\")");
    let faults: Vec<Fault> = audit(&root(), &base).unwrap().findings.into_iter().map(|finding| finding.fault).collect();
    assert!(faults.contains(&Fault::Rows) && faults.contains(&Fault::Movements) && !faults.contains(&Fault::Totals), "{faults:?}");
}

/// The process is killed in the middle of posting again and again: a document is there with all its movements or not at all.
#[cfg(unix)]
#[test]
fn a_killed_program_leaves_whole_documents() {
    let folder = Folder::new("kill");
    let base = filled(&folder);
    for turn in 0..6 {
        let mut worker = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).args(["fill".as_ref(), root().as_os_str(), base.as_ref(), "--rows".as_ref(), "5000".as_ref(), "--add".as_ref()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700 + turn * 230));
        worker.kill().unwrap();
        worker.wait().unwrap();
        let report = audit(&root(), &base).unwrap();
        assert_eq!(report.findings, [], "turn {turn}");
    }
    let interp = Interp::open(&root(), &base).unwrap();
    assert!(!ui::query(&interp, "ВЫБРАТЬ Реализация.Ссылка ИЗ Документ.Реализация КАК Реализация").unwrap().rows.is_empty(), "the base works");
}
