//! `REGISTR_PROFILE=file`: how many times each method and each text of a query has run and how long, all sessions of the program together. The file is written when a session ends.
//! Turned off, it costs one look at a flag.
use crate::fast::Map;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Calls, time without that of other methods called from here, time with it.
#[derive(Default, Clone, Copy)]
struct Sum { times: u64, own: Duration, all: Duration }
type Sums = Map<(u8, String), Sum>;
#[derive(Default)]
struct Here { open: Vec<(Instant, Duration)>, sums: Sums }
const METHOD: u8 = 0;
const QUERY: u8 = 1;
const SQL: u8 = 2;
thread_local!(static HERE: RefCell<Here> = RefCell::default());
fn file() -> Option<&'static std::path::PathBuf> { static FILE: OnceLock<Option<std::path::PathBuf>> = OnceLock::new(); FILE.get_or_init(|| std::env::var_os("REGISTR_PROFILE").filter(|f| !f.is_empty()).map(Into::into)).as_ref() }

/// Whether anybody wants to know.
#[inline]
pub(crate) fn on() -> bool {
    static ON: AtomicU8 = AtomicU8::new(2);
    match ON.load(Ordering::Relaxed) { 2 => { let y = file().is_some(); ON.store(y as u8, Ordering::Relaxed); y } y => y == 1 }
}
/// Something that is being measured; it ends with this value, an error or not.
pub(crate) struct Watch(u8, String);
pub(crate) fn method(module: &str, name: &str) -> Option<Watch> { begin(METHOD, || format!("{module}.{name}")) }
pub(crate) fn query(text: &str) -> Option<Watch> { begin(QUERY, || line(text)) }
pub(crate) fn sql(text: &str) -> Option<Watch> { begin(SQL, || line(text)) }
#[inline]
fn begin(kind: u8, name: impl FnOnce() -> String) -> Option<Watch> {
    if !on() { return None }
    let name = name();
    HERE.with_borrow_mut(|h| h.open.push((Instant::now(), Duration::ZERO)));
    Some(Watch(kind, name))
}
fn line(t: &str) -> String { t.split_whitespace().collect::<Vec<_>>().join(" ") }
impl Drop for Watch {
    fn drop(&mut self) {
        let name = std::mem::take(&mut self.1);
        HERE.with_borrow_mut(|h| {
            let Some((start, inner)) = h.open.pop() else { return };
            let all = start.elapsed();
            // the time of a query belongs to the method that has asked it, too
            if self.0 == METHOD { if let Some(up) = h.open.last_mut() { up.1 += all } }
            add(h.sums.entry((self.0, name)).or_default(), &Sum { times: 1, own: all.saturating_sub(inner), all });
        })
    }
}
fn add(a: &mut Sum, b: &Sum) { a.times += b.times; a.own += b.own; a.all += b.all }

/// A part of a session: when it goes, the file is written.
#[derive(Default)]
pub(crate) struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        if !on() { return }
        static ALL: Mutex<Option<Sums>> = Mutex::new(None);
        let mut all = ALL.lock().unwrap_or_else(|x| x.into_inner());
        let all = all.get_or_insert_default();
        // the thread may be ending
        let _ = HERE.try_with(|h| for (k, s) in h.borrow_mut().sums.drain() { add(all.entry(k).or_default(), &s) });
        if let Some(f) = file() { if let Err(x) = std::fs::write(f, report(all)) { eprintln!("{}: {x}", f.display()) } }
    }
}
fn report(all: &Sums) -> String {
    let mut out = String::new();
    for (kind, title) in [(METHOD, "Процедуры и функции"), (QUERY, "Запросы"), (SQL, "Команды СУБД")] {
        let mut v: Vec<_> = all.iter().filter(|x| x.0.0 == kind).collect();
        v.sort_by(|a, b| b.1.own.cmp(&a.1.own).then_with(|| a.0.cmp(b.0)));
        let ms = |d: Duration| format!("{:.3}", d.as_secs_f64() * 1000.0);
        out += &format!("{title}: {}, вызовов {}, {} мс\nчистое, мс\tполное, мс\tвызовов\tчто\n", v.len(), v.iter().map(|x| x.1.times).sum::<u64>(), ms(v.iter().map(|x| x.1.own).sum()));
        for ((_, n), s) in v { out += &format!("{}\t{}\t{}\t{n}\n", ms(s.own), ms(s.all), s.times) }
        out.push('\n');
    }
    out
}
#[test]
fn a_report_says_what_was_long() {
    let mut all = Sums::default();
    all.insert((METHOD, "М.А".into()), Sum { times: 2, own: Duration::from_millis(5), all: Duration::from_millis(9) });
    all.insert((METHOD, "М.Б".into()), Sum { times: 1, own: Duration::from_millis(7), all: Duration::from_millis(7) });
    let t = report(&all);
    assert!(t.contains("Процедуры и функции: 2, вызовов 3, 12.000 мс\n") && t.find("7.000\t7.000\t1\tМ.Б") < t.find("5.000\t9.000\t2\tМ.А"), "{t}");
}
