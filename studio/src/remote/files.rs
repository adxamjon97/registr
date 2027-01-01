//! Files of a person who sits at a browser. A dialog of the system would open on the server, where nobody looks: the page asks for
//! a file and sends it here, and what is saved or printed goes back to the page. Between the two a file lies in a folder of this window.
use registr::printer::Printer;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The most of one choice.
const MOST: usize = 512 << 20;
/// A file is written to the end when nobody has touched it for so long.
const QUIET: Duration = Duration::from_millis(400);
/// A module may work long before it writes what it has asked a place for.
const PATIENCE: Duration = Duration::from_secs(3600);
/// The name of the printer that stands beside the person.
const OWN_PRINTER: &str = "browser";

/// What the page does with a file that came to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use { Save, Print }
struct Choice { answer: Sender<Option<Vec<PathBuf>>>, files: Vec<PathBuf>, size: usize }
#[derive(Default)]
struct Desk { choice: Option<Choice>, orders: Vec<String>, awaited: Vec<(PathBuf, Instant)>, ready: Vec<(Use, String, Vec<u8>)>, count: usize }
static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);
fn desk() -> MutexGuard<'static, Desk> { DESK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) }

fn folder() -> PathBuf { std::env::temp_dir().join(format!("registr-window-{}", std::process::id())) }
/// Each file has a folder of its own: two may have one name. Only this user of the server sees them.
fn place(desk: &mut Desk, name: &str) -> std::io::Result<PathBuf> {
    desk.count += 1;
    let folder = folder().join(desk.count.to_string());
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    maker.create(&folder)?;
    Ok(folder.join(clean(name)))
}
/// Only a name, never a way to another folder.
fn clean(name: &str) -> String {
    let name: String = name.chars().map(|letter| if letter.is_control() || "/\\:*?\"<>|".contains(letter) { ' ' } else { letter }).collect();
    let name = name.trim_start_matches(['.', ' ']).trim();
    if name.is_empty() { "file".into() } else { name.chars().take(120).collect() }
}

/// The page shows its dialog; waits until the person has chosen. `kinds`: ends of names, without a dot.
pub fn pick(many: bool, kinds: &[String]) -> Option<Vec<PathBuf>> {
    let (answer, chosen) = channel();
    {
        let mut desk = desk();
        desk.choice = Some(Choice { answer, files: vec![], size: 0 });
        let ends: Vec<String> = kinds.iter().filter(|kind| *kind != "*" && !kind.is_empty()).map(|kind| format!(".{kind}")).collect();
        desk.orders.push(format!("pick {} {}", u8::from(many), registr::http::percent(&ends.join(","), "")));
    }
    // a module that waits holds the window: the order must not wait for the next picture
    if super::flush().is_err() { return None }
    chosen.recv().ok().flatten()
}
/// A place for a file that the page will get as soon as it is written.
pub fn save_as(name: &str) -> Option<PathBuf> {
    let mut desk = desk();
    let path = place(&mut desk, name).ok()?;
    desk.awaited.push((path.clone(), Instant::now()));
    Some(path)
}
pub fn give(what: Use, name: &str, bytes: Vec<u8>) { desk().ready.push((what, clean(name), bytes)) }
/// A file of the server opens at the person's.
pub fn show(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    give(Use::Save, &path.file_name().unwrap_or_default().to_string_lossy(), bytes);
    Ok(())
}

/// Lines about files do not wait for the window. True: it was one of them.
pub fn hear(line: &str) -> bool {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    if !matches!(verb, "file" | "part" | "picked") { return false }
    let mut desk = desk();
    match verb {
        "file" => if let Ok(path) = place(&mut desk, &super::plain(rest)) { if let Some(choice) = &mut desk.choice && std::fs::write(&path, "").is_ok() { choice.files.push(path) } },
        "part" => if let Some(choice) = &mut desk.choice {
            let bytes = registr::picture::unbase64(rest).unwrap_or_default();
            choice.size += bytes.len();
            let written = choice.files.last().filter(|_| choice.size <= MOST).and_then(|path| std::fs::OpenOptions::new().append(true).open(path).ok()).map(|mut file| std::io::Write::write_all(&mut file, &bytes));
            // half of a file is worse than none
            if !matches!(written, Some(Ok(()))) && let Some(choice) = desk.choice.take() { let _ = choice.answer.send(None); }
        },
        _ => if let Some(choice) = desk.choice.take() { let _ = choice.answer.send(Some(choice.files).filter(|files| rest == "1" && !files.is_empty())); },
    }
    true
}
pub fn orders() -> Vec<String> { std::mem::take(&mut desk().orders) }
/// Files for the page, and whether more of them are awaited.
pub fn ready() -> (Vec<(Use, String, Vec<u8>)>, bool) {
    let mut desk = desk();
    let mut ready = std::mem::take(&mut desk.ready);
    desk.awaited.retain(|(path, since)| {
        let is_written = std::fs::metadata(path).and_then(|about| about.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|quiet| quiet >= QUIET));
        if is_written && let Ok(bytes) = std::fs::read(path) { ready.push((Use::Save, path.file_name().unwrap_or_default().to_string_lossy().into_owned(), bytes)); return false }
        since.elapsed() < PATIENCE
    });
    (ready, !desk.awaited.is_empty())
}
pub fn sweep() { let _ = std::fs::remove_dir_all(folder()); }

/// Printers of the server, and before them the one the person has.
pub fn with_own(found: Result<Vec<Printer>, String>) -> Result<Vec<Printer>, String> {
    if !super::here() { return found }
    let others = found.unwrap_or_default();
    let own = Printer { name: OWN_PRINTER.into(), title: t!("Это устройство").into(), usual: true, ..Printer::default() };
    Ok(std::iter::once(own).chain(others.into_iter().map(|other| Printer { usual: false, ..other })).collect())
}
/// True: the pages went to the page, no printer of the server is needed.
pub fn is_printed(printer: &str, title: &str, pages: impl FnOnce() -> Vec<u8>) -> bool {
    if !super::here() || printer != OWN_PRINTER { return false }
    give(Use::Print, &format!("{title}.pdf"), pages());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_leads_nowhere() {
        assert_eq!(clean("../../etc/passwd"), "etc passwd", "no other folder");
        assert_eq!(clean(" Счёт №5.pdf"), "Счёт №5.pdf", "a usual name stays");
        assert_eq!(clean("..."), "file", "nothing is left");
    }
    #[test]
    fn files_go_both_ways() {
        let chosen = std::thread::spawn(|| pick(true, &["csv".into(), "*".into()]));
        let asked = Instant::now();
        while desk().choice.is_none() { assert!(asked.elapsed() < Duration::from_secs(5), "nobody asks"); std::thread::yield_now() }
        assert!(["file a%2Fb.csv", "part MTsy", "part OzM=", "file c.csv", "picked 1"].into_iter().all(hear), "all are about files");
        let files = chosen.join().unwrap().expect("two files");
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "1;2;3", "the parts are one file");
        assert_eq!(files[0].file_name().unwrap(), "a b.csv", "only a name");

        let place = save_as("Отчёт.xlsx").unwrap();
        assert!(ready().1, "it is awaited");
        std::fs::write(&place, "report").unwrap();
        std::thread::sleep(QUIET + Duration::from_millis(100));
        assert_eq!(ready(), (vec![(Use::Save, "Отчёт.xlsx".into(), b"report".to_vec())], false), "it goes to the page once");
        sweep();
        assert!(!place.exists(), "nothing stays on the server");
    }
}
