//! `registr test`: runs tests that a configuration has inside. A test is an exported procedure of a common module without parameters, with `// @Тест` or `&Тест` above it.
//! `ПередКаждым` and `ПослеКаждого` mark what is done before and after each test of the module, in the transaction of the test.
//!
//! The base that is given is never changed: tests run on copies of it, in a session of its own each. The transaction of a test lies around everything that it does and is always cancelled;
//! transactions that modules begin and end live inside of it as savepoints (`Db::cover`), so they work as always, and nothing of them stays. Where SQLite has cancelled the whole itself, the copy is made anew.
use crate::interp::{Exc, Interp};
use crate::jobs::{unbroken, Here};
use crate::lexer::Tok;
use crate::meta::Config;
use crate::users::{Login, Pass};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;

/// What to run and where. No `base`: a new one, filled by the first start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order { pub base: Option<String>, /** A part of `Модуль.Метод`, with any letters, big or small. */ pub filter: String, pub junit: Option<PathBuf>, /** 0: as many as there are cores. */ pub jobs: usize }
impl Order {
    /// `[<база>] [--filter текст] [--junit файл] [--jobs N]`
    pub fn by_words(words: &[&str]) -> R<Self> {
        let mut o = Self::default();
        let mut words = words.iter();
        while let Some(w) = words.next() {
            let mut next = || words.next().ok_or(format!("{w}: нужно значение"));
            match *w {
                "--filter" => o.filter = next()?.to_string(),
                "--junit" => o.junit = Some(next()?.into()),
                "--jobs" => o.jobs = next()?.parse().ok().filter(|n| *n > 0).ok_or("--jobs: нужно число больше нуля")?,
                x if x.starts_with("--") => return Err(format!("Непонятно: {x}")),
                x if o.base.is_none() => o.base = Some(x.into()),
                x => return Err(format!("Непонятно: {x}")),
            }
        }
        Ok(o)
    }
}

/// How a test has ended. `Broken`: not an expectation but something else has failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict { Passed, Failed, Broken }
#[derive(Clone, Debug)]
pub struct Case { pub module: String, pub name: String, pub verdict: Verdict, /** What went wrong, with places of modules. */ pub text: String, /** What the test has said with `Сообщить`. */ pub messages: Vec<String>, pub time: Duration }
/// Tests in the order of the modules of the configuration and of their texts.
#[derive(Clone, Debug, Default)]
pub struct Report { pub cases: Vec<Case>, pub time: Duration, /** How many copies of the base have worked. */ pub jobs: usize }

/// A test in the text of a module; `fault`: why it cannot be run.
#[derive(Debug)]
struct Found { name: String, fault: Option<String> }
#[derive(Debug, Default)]
struct Suite { module: String, tests: Vec<Found>, before: Vec<String>, after: Vec<String> }

#[derive(Clone, Copy, PartialEq)]
enum Mark { Test, Before, After }
impl Mark {
    fn by_name(low: &str) -> Option<Self> { Some(match low { "тест" | "test" => Self::Test, "передкаждым" | "beforeeach" => Self::Before, "послекаждого" | "aftereach" => Self::After, _ => return None }) }
    /// `// @Тест`: the word after `@`, and nothing that goes on after it as a sentence.
    fn by_comment(line: &str) -> Option<Self> { Self::by_name(line.trim().strip_prefix("//")?.trim().strip_prefix('@')?.to_lowercase().as_str()) }
}

/// Marked methods of a text: the name, the mark, the line. Marks stand in the lines right above the method, among other comments and annotations.
fn marked(text: &str) -> R<Vec<(String, Mark, u32)>> {
    let t = crate::parser::preprocess(crate::lexer::lex(text, false)?, &mut vec![])?;
    let lines: Vec<&str> = text.lines().collect();
    let low = |k: usize| if let Some(Tok::Ident(s)) = t.get(k).map(|t| &t.tok) { &*s.low } else { "" };
    let mut out = vec![];
    let mut own = vec![];

    for (k, x) in t.iter().enumerate() {
        if matches!(x.tok, Tok::P("&")) { own.extend(Mark::by_name(low(k + 1))); continue }
        if matches!(low(k), "конецпроцедуры" | "endprocedure" | "конецфункции" | "endfunction") { own.clear(); continue }
        if !matches!(low(k), "процедура" | "procedure" | "функция" | "function") || k > 0 && matches!(t[k - 1].tok, Tok::P(".")) { continue }
        let Some(Tok::Ident(name)) = t.get(k + 1).map(|t| &t.tok) else { continue };
        let above = lines[..(x.line as usize - 1).min(lines.len())].iter().rev().map(|l| l.trim_start_matches('\u{feff}').trim()).take_while(|l| l.starts_with("//") || l.starts_with('&'));
        let mut marks: Vec<Mark> = std::mem::take(&mut own);
        for m in above.filter_map(Mark::by_comment) { if !marks.contains(&m) { marks.push(m) } }
        out.extend(marks.into_iter().map(|m| (name.name.to_string(), m, x.line)));
    }
    Ok(out)
}
/// Suites of the configuration, those that have something for the filter.
fn suites(i: &Interp, filter: &str) -> Vec<Suite> {
    let filter = filter.to_lowercase();
    let mut out = vec![];
    for (k, (module, path, _)) in i.cfg.modules.iter().enumerate() {
        let Ok(text) = std::fs::read(path) else { continue };
        let text = String::from_utf8_lossy(&text);
        let low = text.to_lowercase();
        if !["тест", "test"].iter().any(|w| low.contains(&format!("@{w}")) || low.contains(&format!("&{w}"))) { continue }

        let mut s = Suite { module: module.clone(), ..Default::default() };
        let wanted = |name: &str| format!("{module}.{name}").to_lowercase().contains(&filter);
        let client = i.flag("CommonModules", module, "ClientManagedApplication") && !i.flag("CommonModules", module, "Server");
        // a module that is not read is a failure, not a module without tests
        let (m, all) = match i.module(k).map_err(|x| x.text.clone()).and_then(|m| Ok((m, marked(&text)?))) {
            Ok(x) => x,
            Err(x) => { if wanted("") { s.tests.push(Found { name: "(модуль)".into(), fault: Some(x) }); out.push(s) } continue }
        };
        for (name, mark, line) in all {
            let Some(f) = m.method(&name.to_lowercase()) else { continue };
            let why = if client { Some("модуль не серверный") } else if !f.params.is_empty() { Some("у метода есть параметры") } else if mark == Mark::Test && !f.export { Some("нет слова Экспорт") } else if mark == Mark::Test && f.func { Some("это функция, а нужна процедура") } else { None };
            let fault = why.map(|w| format!("{{{}({line})}}: выполнить нельзя: {w}", m.name));
            match mark {
                Mark::Test => if wanted(&name) { s.tests.push(Found { name, fault }) },
                _ if fault.is_some() => s.tests.push(Found { name, fault }),
                Mark::Before => s.before.push(name),
                Mark::After => s.after.push(name),
            }
        }
        // a hook that is wrong matters only where there are tests
        if s.tests.iter().any(|t| wanted(&t.name)) { out.push(s) }
    }
    out
}

/// A folder for copies of the base that nobody else may read; it goes away with this value.
struct Folder(PathBuf);
impl Folder {
    fn new() -> R<Self> {
        let mut b = [0; 8];
        crate::db::random(&mut b).map_err(crate::db::e)?;
        let dir = std::env::temp_dir().join(format!("registr-test-{}", crate::value::hex(&b)));
        #[cfg_attr(windows, allow(unused_mut))]
        let mut make = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.create(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        Ok(Self(dir))
    }
    /// A place for one more base. It is given by its folder: modules may keep files of their own beside it.
    fn base(&self, name: &str) -> R<String> {
        let dir = self.0.join(name);
        std::fs::create_dir(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        dir.to_str().map(crate::keep::place).ok_or_else(|| format!("Имя папки не в UTF-8: {}", self.0.display()))
    }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Everything that workers share. They only read `origin`.
struct Shared { cfg: Arc<Config>, pass: Pass, dir: Folder, origin: String, suites: Vec<Suite>, next: AtomicUsize, done: Mutex<Vec<Vec<Case>>> }
impl Shared {
    fn work(&self, worker: usize) -> R<()> {
        let mut base = String::new();
        let mut copies = 0;
        while let Some((k, s)) = Some(self.next.fetch_add(1, Ordering::Relaxed)).and_then(|k| Some((k, self.suites.get(k)?))) {
            let mut cases = vec![];
            for t in &s.tests {
                if crate::host::asked() { return Err("Прервано".into()) }
                if let Some(x) = &t.fault { cases.push(Case { module: s.module.clone(), name: t.name.clone(), verdict: Verdict::Broken, text: x.clone(), messages: vec![], time: Duration::ZERO }); continue }
                if base.is_empty() {
                    copies += 1;
                    base = self.dir.base(&format!("{worker}-{copies}"))?;
                    crate::db::Db::look(&self.origin)?.run("VACUUM INTO ?1", &[crate::db::Sql::Text(base.clone())])?;
                }
                // what a test leaves in memory (parameters of the session, kept values of modules) goes with its session
                let i = Interp::beside(self.cfg.clone(), &base, self.pass.clone(), Here::new(&base), None)?;
                i.journal_hush();
                let (case, whole) = one(&i, s, &t.name)?;
                cases.push(case);
                drop(i);
                if !whole { let _ = std::fs::remove_file(std::mem::take(&mut base)); }
            }
            self.done.lock().unwrap_or_else(|x| x.into_inner())[k] = cases;
        }
        Ok(())
    }
}
/// One test with what goes before and after it; `false`: the base may have changed.
fn one(i: &Interp, s: &Suite, name: &str) -> R<(Case, bool)> {
    let start = Instant::now();
    i.db.cover()?;
    let call = |name: &str| -> Result<(), Exc> {
        let r = unbroken(|| i.call_export(&format!("{}.{name}", s.module), vec![])).map(|_| ());
        if i.trans.replace((0, false)).0 == 0 { return r }
        i.db.rollback()?;
        r.and(Err(format!("{}.{name}: транзакция осталась незавершённой", s.module).into()))
    };
    let before = s.before.iter().try_for_each(|n| call(n));
    let ready = before.is_ok();
    let mut faults: Vec<Exc> = before.and_then(|_| call(name)).err().into_iter().collect();
    // what is on the screen is told before anything closes it
    let screen = if faults.is_empty() { None } else { i.steps_told() };
    // a fault of one does not stop the others: they may let go of something outside of the base
    faults.extend(s.after.iter().filter_map(|n| call(n).err()));
    i.stop_jobs();
    let whole = i.db.uncover()?;

    let verdict = match faults.first() { None => Verdict::Passed, Some(x) if x.is_unmet() && ready => Verdict::Failed, Some(_) => Verdict::Broken };
    let text = faults.iter().map(Exc::full).chain(screen).collect::<Vec<_>>().join("\n");
    Ok((Case { module: s.module.clone(), name: name.into(), verdict, text, messages: i.messages.take().into_iter().chain(i.notices.take()).collect(), time: start.elapsed() }, whole))
}

/// Runs the tests of a configuration (a folder of XML) and writes the file for JUnit, when it was asked for.
pub fn run(root: &Path, order: &Order, who: Login) -> R<Report> {
    let start = Instant::now();
    if order.base.as_deref().is_some_and(|b| b.contains("://")) { return Err("registr test: нужна база в файле, с копией которой можно работать. Для PostgreSQL запустите тесты без базы".into()) }
    let dir = Folder::new()?;
    let origin = dir.base("base")?;
    if let Some(b) = &order.base { crate::keep::save(b, &origin)?; }

    let i = Interp::open_as(root, &origin, who)?;
    let suites = suites(&i, &order.filter);
    let mut report = Report::default();
    if !suites.is_empty() {
        let told = std::cell::RefCell::new(vec![]);
        let (ready, _) = i.begin_alone(&|x| told.borrow_mut().push(x)).map_err(|x| format!("начало работы: {x}"))?;
        if !ready { return Err(format!("конфигурация отказала в начале работы\n{}", told.take().join("\n"))) }
        let shared = Shared { cfg: i.cfg.clone(), pass: i.pass(), dir, origin, next: AtomicUsize::new(0), done: Mutex::new(suites.iter().map(|_| vec![]).collect()), suites };
        // the base is whole in its file when nobody has it open
        drop(i);
        let jobs = if order.jobs > 0 { order.jobs } else { std::thread::available_parallelism().map_or(1, |n| n.get()) }.min(shared.suites.len());
        std::thread::scope(|scope| {
            let all: Vec<_> = (0..jobs).map(|n| { let shared = &shared; std::thread::Builder::new().name("test".into()).stack_size(256 << 20).spawn_scoped(scope, move || shared.work(n)) }).collect();
            all.into_iter().try_for_each(|t| t.map_err(|x| format!("поток не создан: {x}"))?.join().map_err(|_| "Внутренняя ошибка".to_string())?)
        })?;
        (report.cases, report.jobs) = (shared.done.into_inner().unwrap_or_else(|x| x.into_inner()).into_iter().flatten().collect(), jobs);
    }
    report.time = start.elapsed();
    if let Some(f) = &order.junit { std::fs::write(f, report.junit()).map_err(|x| format!("{}: {x}", f.display()))? }
    Ok(report)
}

/// For an attribute and for a text alike; what XML cannot hold becomes a mark.
fn esc(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '"' => o += "&quot;", '\'' => o += "&apos;",
            '\n' => o += "&#10;", '\r' => o += "&#13;", '\t' => o += "&#9;",
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => o.push('\u{fffd}'),
            c => o.push(c),
        }
    }
    o
}
impl Report {
    fn count(&self, v: Verdict) -> usize { self.cases.iter().filter(|c| c.verdict == v).count() }
    /// How many tests have not passed.
    pub fn failed(&self) -> usize { self.cases.len() - self.count(Verdict::Passed) }
    /// For a person: tests by modules, what went wrong right under the name, the sums.
    pub fn text(&self) -> String {
        let mut o = String::new();
        for suite in self.cases.chunk_by(|a, b| a.module == b.module) {
            let _ = writeln!(o, "{}", suite[0].module);
            for c in suite {
                let word = match c.verdict { Verdict::Passed => "ок", Verdict::Failed => "НЕ ПРОШЕЛ", Verdict::Broken => "ОШИБКА" };
                let _ = writeln!(o, "  {word:<9}  {}  {} мс", c.name, c.time.as_millis());
                if c.verdict == Verdict::Passed { continue }
                c.text.lines().for_each(|l| { let _ = writeln!(o, "      {l}"); });
                c.messages.iter().for_each(|m| { let _ = writeln!(o, "      сообщение: {m}"); });
            }
        }
        let _ = writeln!(o, "тестов {}, прошло {}, не прошло {}, ошибок {}; {:.1} с, потоков {}", self.cases.len(), self.count(Verdict::Passed), self.count(Verdict::Failed), self.count(Verdict::Broken), self.time.as_secs_f64(), self.jobs);
        o
    }
    /// The same for a build server.
    pub fn junit(&self) -> String {
        let sums = |c: &[Case]| { let n = |v| c.iter().filter(|c| c.verdict == v).count(); format!("tests=\"{}\" failures=\"{}\" errors=\"{}\"", c.len(), n(Verdict::Failed), n(Verdict::Broken)) };
        let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites {} time=\"{:.3}\">\n", sums(&self.cases), self.time.as_secs_f64());
        for suite in self.cases.chunk_by(|a, b| a.module == b.module) {
            let _ = writeln!(o, "  <testsuite name=\"{}\" {} skipped=\"0\" time=\"{:.3}\">", esc(&suite[0].module), sums(suite), suite.iter().map(|c| c.time).sum::<Duration>().as_secs_f64());
            for c in suite {
                let _ = writeln!(o, "    <testcase classname=\"{}\" name=\"{}\" time=\"{:.3}\">", esc(&c.module), esc(&c.name), c.time.as_secs_f64());
                let tag = match c.verdict { Verdict::Passed => None, Verdict::Failed => Some("failure"), Verdict::Broken => Some("error") };
                if let Some(t) = tag { let _ = writeln!(o, "      <{t} message=\"{}\">{}</{t}>", esc(c.text.lines().next().unwrap_or("")), esc(&c.text)); }
                if !c.messages.is_empty() { let _ = writeln!(o, "      <system-out>{}</system-out>", esc(&c.messages.join("\n"))); }
                o += "    </testcase>\n";
            }
            o += "  </testsuite>\n";
        }
        o + "</testsuites>\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(t: &str) -> Vec<String> { marked(t).unwrap().into_iter().map(|(n, m, l)| format!("{n}{}{l}", match m { Mark::Test => "=", Mark::Before => "<", Mark::After => ">" })).collect() }

    #[test]
    fn marks_are_found_in_both_forms() {
        assert_eq!(names("&Тест\nПроцедура А() Экспорт КонецПроцедуры\n// @Тест\n// что он делает\n&НаСервере\nПроцедура Б() Экспорт КонецПроцедуры\n&BeforeEach Procedure C() EndProcedure\n//@ПослеКаждого\nПроцедура Д() КонецПроцедуры"), ["А=2", "Б=6", "C<7", "Д>9"]);
    }
    #[test]
    fn other_words_are_no_marks() {
        assert!(names("// @Тест\n\nПроцедура А() Экспорт КонецПроцедуры\n// @Тесты\n// см. @Тест\nПроцедура Б() Экспорт\n// @Тест\nКонецПроцедуры\nПроцедура В() Экспорт А = \"\n|// @Тест\n|\"; КонецПроцедуры").is_empty());
    }
    #[test]
    fn words_of_the_command() {
        assert_eq!(Order::by_words(&["б.db", "--jobs", "3", "--filter", "Про"]), Ok(Order { base: Some("б.db".into()), filter: "Про".into(), jobs: 3, junit: None }));
        assert_eq!(Order::by_words(&["--jobs", "0"]), Err("--jobs: нужно число больше нуля".into()));
        assert_eq!(Order::by_words(&["--junit"]), Err("--junit: нужно значение".into()));
    }
}
