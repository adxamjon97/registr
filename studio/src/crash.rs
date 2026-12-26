//! What is left when a window falls: a report beside the settings, and the texts that were being typed. Nothing goes to the network.
use crate::app::hide_password;
use crate::bases::keep;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Texts are put aside this often.
pub const EVERY: Duration = Duration::from_secs(10);
/// Old reports that stay.
const REPORTS: usize = 10;
/// A fault in a thread of the window: it goes on without the thread.
static FAULT: Mutex<Option<String>> = Mutex::new(None);
pub fn fault() -> Option<String> { FAULT.lock().unwrap_or_else(|x| x.into_inner()).take() }

/// Addresses in a text lose their passwords.
fn clean(t: &str) -> String {
    let mut o: String = t.split_inclusive(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>')).map(hide_password).collect();
    let mut from = 0;
    while let Some(at) = o[from..].to_lowercase().find("password=").map(|a| from + a + 9).filter(|a| o.is_char_boundary(*a)) {
        let end = o[at..].find(|c: char| c.is_whitespace() || matches!(c, '&' | '"' | '\'')).map_or(o.len(), |e| at + e);
        o.replace_range(at..end, "…");
        from = at;
    }
    o.chars().take(4000).collect()
}
fn report(file: &Path, said: &str, place: &str) -> std::io::Result<()> {
    keep(file, &format!("Registr {}, {} {}\n{}\n{place}\n{}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, registr::value::date_text(registr::value::now(), "dd.MM.yyyy HH:mm:ss"), clean(said)))
}
/// From now on a fault of the window leaves a report in `file`, and one of its threads is told about by the window.
pub fn watch(file: PathBuf) {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let said = i.payload().downcast_ref::<String>().cloned().or_else(|| i.payload().downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        let place = i.location().map(|l| l.to_string()).unwrap_or_default();
        match std::thread::current().name() {
            Some("main") => { let _ = report(&file, &said, &place); }
            // these tell of their faults themselves
            Some("job" | "reports") => {}
            _ => *FAULT.lock().unwrap_or_else(|x| x.into_inner()) = Some(clean(&format!("{said} ({place})"))),
        }
        old(i);
    }));
}
/// A line about the fall before this start. The next start says nothing: the report gets a name of its own.
pub fn last(file: &Path) -> Option<String> {
    let to = file.with_file_name(format!("crash-{}.txt", registr::value::date_text(registr::value::now(), "yyyyMMdd-HHmmss")));
    std::fs::rename(file, &to).ok()?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(file.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("crash-") && n.ends_with(".txt") })).collect();
    old.sort();
    for p in &old[..old.len().saturating_sub(REPORTS)] { let _ = std::fs::remove_file(p); }
    Some(t!("В прошлый раз программа закрылась из-за внутренней ошибки. Отчёт: {to}", to = to.display()))
}

/// A sum of a text: whether a file is still the one that was changed.
pub fn sum(t: &str) -> u64 { t.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }
/// A text that was not saved. `was`: the sum of the file it was made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft { pub path: PathBuf, pub was: u64, pub caret: (usize, usize), pub text: String }
/// A lock that goes at once. Closing the file is not enough: a program started at that moment still holds its copy.
struct Hold(File);
impl Drop for Hold { fn drop(&mut self) { let _ = self.0.unlock(); } }
/// Unsaved texts of this program in a folder of its own. While the program lives, it holds the lock of the folder, so others leave it alone.
pub struct Drafts { root: PathBuf, own: Option<(PathBuf, Hold)>, /** Which edit of a text is in its file. */ kept: HashMap<PathBuf, u64>, pub at: Instant }
impl Drop for Drafts {
    fn drop(&mut self) {
        if std::thread::panicking() { return }
        if let Some((d, lock)) = self.own.take() { drop(lock); let _ = std::fs::remove_dir_all(d); }
    }
}
impl Drafts {
    pub fn new(root: PathBuf) -> Drafts { Drafts { root, own: None, kept: HashMap::new(), at: Instant::now() } }
    fn file(dir: &Path, path: &Path) -> PathBuf { dir.join(format!("{:016x}.txt", sum(&path.to_string_lossy()))) }
    /// Whether this edit of a text is not in a file yet.
    pub fn late(&self, path: &Path, edit: u64) -> bool { self.kept.get(path) != Some(&edit) }
    pub fn keep(&mut self, d: &Draft, edit: u64) -> std::io::Result<()> {
        if self.own.is_none() {
            let dir = self.root.join(format!("{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_nanos())));
            std::fs::create_dir_all(&dir)?;
            let lock = File::create(dir.join("lock"))?;
            lock.try_lock()?;
            self.own = Some((dir, Hold(lock)));
        }
        let Some((dir, _)) = &self.own else { return Ok(()) };
        keep(&Self::file(dir, &d.path), &format!("{}\n{:x} {} {}\n{}", d.path.display(), d.was, d.caret.0, d.caret.1, d.text))?;
        self.kept.insert(d.path.clone(), edit);
        Ok(())
    }
    /// Texts that are saved or closed need no copy.
    pub fn only(&mut self, open: impl Fn(&Path) -> bool) {
        let Some((dir, _)) = &self.own else { return };
        self.kept.retain(|p, _| open(p) || { let _ = std::fs::remove_file(Self::file(dir, p)); false });
    }
    /// Texts of programs that fell, with their files.
    pub fn left(&self) -> Vec<(PathBuf, Draft)> {
        let mut out = vec![];
        for d in std::fs::read_dir(&self.root).into_iter().flatten().flatten().map(|e| e.path()) {
            if self.own.as_ref().is_some_and(|o| o.0 == d) { continue }
            let Ok(lock) = File::open(d.join("lock")) else { continue };
            if lock.try_lock_shared().is_err() { continue }
            let lock = Hold(lock);
            let files: Vec<PathBuf> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
            drop(lock);
            if files.is_empty() { let _ = std::fs::remove_dir_all(&d); }
            for f in files {
                let Ok(t) = std::fs::read_to_string(&f) else { continue };
                let mut p = t.splitn(3, '\n');
                let (Some(path), Some(head), Some(text)) = (p.next(), p.next(), p.next()) else { continue };
                let mut h = head.split(' ');
                let mut num = |r| h.next().and_then(|x| u64::from_str_radix(x, r).ok()).unwrap_or(0);
                out.push((f.clone(), Draft { path: path.into(), was: num(16), caret: (num(10) as usize, num(10) as usize), text: text.into() }));
            }
        }
        out.sort_by(|a, b| a.1.path.cmp(&b.1.path));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("registr-crash-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    #[test]
    fn a_report_is_told_about_once_and_has_no_passwords() {
        let f = dir("report").join("crash.txt");
        assert_eq!(last(&f), None);
        report(&f, "нет связи: \"postgres://u:тайна@h/b?password=секрет&x=1\"", "src/a.rs:1:2").unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.starts_with("Registr ") && t.contains("src/a.rs:1:2") && t.contains("postgres://u@h/b?password=…&x=1"), "{t}");
        assert!(!t.contains("тайна") && !t.contains("секрет"));
        let said = last(&f).unwrap();
        assert!(said.contains("crash-") && Path::new(said.split("Отчёт: ").nth(1).unwrap()).exists());
        assert_eq!(last(&f), None);
        std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test]
    fn only_texts_of_a_program_that_is_gone_are_offered() {
        let root = dir("drafts");
        let text = |t: &str| Draft { path: "/к/Модуль.bsl".into(), was: sum("было"), caret: (3, 4), text: t.into() };
        let mut a = Drafts::new(root.clone());
        a.keep(&text("раз"), 1).unwrap();
        a.keep(&text("строка\n\nещё\n"), 2).unwrap();
        assert!(!a.late(Path::new("/к/Модуль.bsl"), 2) && a.late(Path::new("/к/Модуль.bsl"), 3));
        let b = Drafts::new(root.clone());
        assert!(b.left().is_empty(), "the first one still works");
        // it falls: the lock goes, the folder stays
        a.own = None;
        assert_eq!(b.left().into_iter().map(|x| x.1).collect::<Vec<_>>(), [text("строка\n\nещё\n")]);
        for (f, _) in b.left() { std::fs::remove_file(f).unwrap() }
        assert!(b.left().is_empty() && std::fs::read_dir(&root).unwrap().next().is_none());
        // a usual end leaves nothing
        let mut c = Drafts::new(root.clone());
        c.keep(&text("раз"), 1).unwrap();
        c.only(|_| false);
        assert!(c.late(Path::new("/к/Модуль.bsl"), 1));
        drop(c);
        assert!(std::fs::read_dir(&root).unwrap().next().is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
