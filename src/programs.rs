//! `ЗапуститьПриложение`, `НачатьЗапускПриложения`, `КомандаСистемы`: other programs, documents and addresses.
//! No shell reads the command: it is cut into words here and they go to the program as they are, so `|`, `>` and `$(…)` are only text.
//! What may be started is said by `allow.rs`. Without a window nobody sees what starts, so there each program has to be named in the list of the base.
use crate::form::Ask;
use crate::interp::{truth, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::wait::Promise;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// What a command line asks for.
#[derive(Debug, PartialEq)]
enum Goal {
    /// A link of the base or of the Internet.
    Link(String),
    /// A file or a folder for the program that is meant for it.
    Document(PathBuf),
    Program(Vec<String>),
}
/// A program that works while the window goes on.
pub(crate) struct Working { child: Child, promise: Value }

/// Words of a command line: spaces part them, quotes keep them together, `""` inside of quotes is a quote.
pub(crate) fn words(line: &str) -> Vec<String> {
    let mut out = vec![];
    let (mut word, mut inside, mut begun) = (String::new(), None, false);
    let mut c = line.chars().peekable();
    while let Some(x) = c.next() {
        match inside {
            Some(q) if x == q => if q == '"' && c.peek() == Some(&'"') { c.next(); word.push('"') } else { inside = None },
            Some(_) => word.push(x),
            None if x == '"' || x == '\'' && cfg!(unix) => (inside, begun) = (Some(x), true),
            None if x.is_whitespace() => if begun { out.push(std::mem::take(&mut word)); begun = false },
            None => { word.push(x); begun = true }
        }
    }
    if begun { out.push(word) }
    out
}
/// `file:///home/ali/a.txt` → the path.
fn of_url(t: &str) -> Option<PathBuf> {
    let p = t.get(..7).filter(|h| h.eq_ignore_ascii_case("file://")).map(|_| &t[7..])?;
    let p = if cfg!(windows) { p.trim_start_matches('/') } else { p };
    let mut b = Vec::with_capacity(p.len());
    let mut c = p.bytes();
    while let Some(x) = c.next() {
        let hex = |n: Option<u8>| (n? as char).to_digit(16).map(|d| d as u8);
        let mut rest = c.clone();
        match (x, hex(rest.next()), hex(rest.next())) { (b'%', Some(h), Some(l)) => { b.push(h * 16 + l); c = rest } _ => b.push(x) }
    }
    String::from_utf8(b).ok().map(PathBuf::from)
}
/// `mailto:`, `https:`; one letter is a disk.
fn scheme(t: &str) -> Option<&str> { t.split_once(':').map(|x| x.0).filter(|s| s.len() > 1 && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) }
#[cfg(unix)]
fn runs(p: &Path) -> bool { use std::os::unix::fs::PermissionsExt; std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) }
#[cfg(not(unix))]
fn runs(p: &Path) -> bool { p.is_file() && p.extension().is_some_and(|e| ["exe", "com", "bat", "cmd"].iter().any(|x| e.eq_ignore_ascii_case(x))) }

impl Goal {
    fn of(line: &str, dir: Option<&Path>) -> Self {
        let line = line.trim();
        let bare = line.strip_prefix('"').and_then(|t| t.strip_suffix('"')).filter(|t| !t.contains('"')).unwrap_or(line);
        if let Some(p) = of_url(bare) { return Self::Document(p) }
        if bare.starts_with("e1cib/") || scheme(bare).is_some() && !bare.contains(char::is_whitespace) { return Self::Link(bare.into()) }
        let whole = dir.map_or_else(|| PathBuf::from(bare), |d| d.join(bare));
        if whole.is_dir() || whole.is_file() && !runs(&whole) { return Self::Document(whole) }
        if whole.is_file() { return Self::Program(vec![bare.into()]) }
        Self::Program(words(line))
    }
}
/// Opens an address or a document in the program the system has for it. Nothing reads the text on the way.
pub fn open(what: &str) -> std::io::Result<()> {
    let mut c = if cfg!(windows) { let mut c = Command::new("rundll32"); c.arg("url.dll,FileProtocolHandler"); c } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }) };
    let child = c.arg(what).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    leave(child);
    Ok(())
}
/// Somebody has to wait for a program, but not the one who has started it.
fn leave(mut child: Child) { std::thread::spawn(move || { let _ = child.wait(); }); }
fn start(line: &[String], dir: Option<&Path>) -> Result<Child, String> {
    let program = line.first().filter(|p| !p.is_empty()).ok_or("Не указано, что запустить")?;
    let mut c = Command::new(program);
    if let Some(d) = dir { c.current_dir(d); }
    c.args(&line[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|x| format!("Не удалось запустить «{program}»: {x}"))
}
/// A program that a signal has ended has no code.
fn code(s: std::process::ExitStatus) -> Value { Value::int(s.code().map_or(-1, i64::from)) }

impl Interp {
    /// The interpreter works in a window, where a person sees what is started.
    pub fn in_window(&self) { self.modes.app.window.set(true) }
    /// The rule of the base or of the safe mode comes first; without a window nothing is allowed until it is named.
    fn may_start(&self, line: &[String]) -> Res<()> {
        crate::allow::program(line)?;
        if self.modes.app.window.get() || self.names_programs() { return Ok(()) }
        Err(format!("Нарушение прав доступа: без окна программы запускаются только из списка базы: {0}. Разрешить: registr allow <конфигурация> <база> program {0}", line.first().map_or("", |x| x)).into())
    }
    fn names_programs(&self) -> bool { crate::allow::rule().is_some_and(|r| r.0.programs.is_some()) }
    /// Starts what the line says; `None`: it is not a program that can be waited for.
    fn launched(&self, line: &str, dir: Option<&Path>) -> Res<Option<Child>> {
        match Goal::of(line, dir) {
            Goal::Link(t) => {
                if !t.starts_with("e1cib/") && !t.starts_with("e1c:") { crate::allow::link(&t)? }
                self.asks.borrow_mut().push(Ask::Link(t));
                Ok(None)
            }
            Goal::Document(p) => {
                let name = p.to_string_lossy().into_owned();
                self.may_start(std::slice::from_ref(&name))?;
                if !p.exists() { return Err(format!("Файл не обнаружен «{name}»").into()) }
                open(&name).map_err(|x| format!("Не удалось открыть «{name}»: {x}"))?;
                Ok(None)
            }
            Goal::Program(w) => { self.may_start(&w)?; Ok(Some(start(&w, dir)?)) }
        }
    }
    fn waited(&self, mut child: Child) -> Res {
        loop {
            if let Some(s) = child.try_wait().map_err(|x| x.to_string())? { return Ok(code(s)) }
            if let Some(j) = &self.jobs.me { j.alive()? }
            self.interrupted()?;
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    /// Functions that start programs and go on when they are asked to; `None`: another function.
    pub(crate) fn program_call(&self, low: &str, a: &mut [Value]) -> Option<Res> {
        let dir = |i: usize| -> Res<Option<PathBuf>> { let t = given(a, i).map_or(Ok(String::new()), |v| self.text(v))?; Ok(Some(t).filter(|t| !t.trim().is_empty()).map(PathBuf::from)) };
        let wait = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(false), truth);
        let r = match low {
            "запуститьприложение" | "runapp" => (|| {
                let child = self.launched(&self.text(need(a, 0)?)?, dir(1)?.as_deref())?;
                let back = match child { Some(c) if wait(2)? => self.waited(c)?, Some(c) => { leave(c); Value::Undefined } None => Value::Undefined };
                Ok(back)
            })().map(|back| { if let (Some(v), true) = (a.get_mut(3), !matches!(back, Value::Undefined)) { *v = back } Value::Undefined }),
            "командасистемы" | "system" => (|| {
                let (line, dir) = (words(&self.text(need(a, 0)?)?), dir(1)?);
                self.may_start(&line)?;
                self.waited(start(&line, dir.as_deref())?)
            })(),
            "начатьзапускприложения" | "beginrunningapplication" | "beginrunapp" => (|| {
                let p = self.promised_program(&self.text(need(a, 1)?)?, dir(2)?.as_deref(), wait(3)?);
                self.handed(&p, a[0].clone())?;
                Ok(Value::Undefined)
            })(),
            "запуститьприложениеасинх" | "runappasync" => (|| Ok(self.promised_program(&self.text(need(a, 0)?)?, dir(1)?.as_deref(), wait(2)?)))(),
            _ => return None,
        };
        Some(r)
    }
    /// The code of the program when it has ended, `Неопределено` at once when nobody waits for it.
    fn promised_program(&self, line: &str, dir: Option<&Path>, wait: bool) -> Value {
        match self.launched(line, dir) {
            Err(x) => Promise::done(Err(x)),
            Ok(Some(c)) if wait && self.modes.app.window.get() => { let promise = Promise::open(); self.modes.app.programs.borrow_mut().push(Working { child: c, promise: promise.clone() }); promise }
            Ok(Some(c)) if wait => Promise::done(self.waited(c)),
            Ok(c) => { if let Some(c) = c { leave(c) } Promise::done(Ok(Value::Undefined)) }
        }
    }
    /// Programs that have ended meanwhile: whoever waits for them goes on.
    pub(crate) fn programs_ended(&self) -> Vec<Res<()>> {
        let mut done = vec![];
        self.modes.app.programs.borrow_mut().retain_mut(|w| match w.child.try_wait() { Ok(None) => true, r => { done.push((w.promise.clone(), r.map(|s| s.map_or(Value::Undefined, code)).map_err(|x| x.to_string().into()))); false } });
        done.into_iter().map(|(p, r)| crate::extra::of::<Promise>(&p).map_or(Ok(()), |p| p.settle(self, r))).collect()
    }
}

// ---- what a person sees and does while a handler works

/// `Состояние`
#[derive(Clone, Debug, PartialEq)]
pub struct State { pub text: String, pub more: String, /** From 0 to 100. */ pub part: Option<u8>, pub since: std::time::Instant }
impl State {
    /// How long it stays after the last word of the code.
    pub const LIFE: Duration = Duration::from_secs(3);
}
pub(crate) const BROKEN: &str = "Работа пользователя прервана";
impl Interp {
    /// `Состояние(Текст, Прогресс, Пояснение, Картинка)`; without a text it is taken away.
    fn state(&self, a: &[Value]) -> Res {
        let text = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| self.text(v));
        let part = match given(a, 1) { Some(Value::Num(n)) => Some(rust_decimal::prelude::ToPrimitive::to_u8(&(*n).clamp(0.into(), 100.into())).unwrap_or(0)), _ => None };
        let s = State { text: text(0)?, more: text(2)?, part, since: std::time::Instant::now() };
        let empty = s.text.is_empty() && s.more.is_empty() && s.part.is_none();
        *self.modes.app.state.borrow_mut() = (!empty).then_some(s);
        Ok(Value::Undefined)
    }
    /// What the window writes at its foot.
    pub fn state_now(&self) -> Option<State> {
        let mut s = self.modes.app.state.borrow_mut();
        if s.as_ref().is_some_and(|s| s.since.elapsed() >= State::LIFE) { *s = None }
        s.clone()
    }
    /// The person holds Ctrl+Break or Esc: the window tells it, the code that runs ends, and `Попытка` does not hold it back.
    pub(crate) fn interrupted(&self) -> Res<()> {
        let app = &self.modes.app;
        let Some(held) = app.held.get() else { return Ok(()) };
        // a loop may ask a million times
        let now = std::time::Instant::now();
        if app.looked.get().is_some_and(|t| now - t < Duration::from_millis(50)) { return Ok(()) }
        app.looked.set(Some(now));
        if !held() { return Ok(()) }
        app.broken.set(true);
        Err(BROKEN.into())
    }
    /// An attempt does not catch this one; when the last method has ended everything works again.
    pub(crate) fn broken(&self) -> bool { self.modes.app.broken.get() }
    /// How the window knows that the keys are held just now.
    pub fn break_by(&self, held: fn() -> bool) { self.modes.app.held.set(Some(held)) }
    /// `ОткрытьСправку(Элемент)`: the help that the configuration has for an object, a form or itself.
    fn help(&self, a: &[Value]) -> Res {
        let name = match given(a, 0) { Some(v @ Value::Obj(o)) if !matches!(&**o, Obj::Form(_)) => self.get(v, "полноеимя").and_then(|v| self.text(&v))?, Some(Value::Obj(_)) => self.get(&a[0], "имяформы").and_then(|v| self.text(&v))?, Some(v) => self.text(v)?, None => String::new() };
        match self.help_file(&name) {
            Some(f) => self.show_help(name.split('.').nth(1).unwrap_or(""), &crate::meta::read(&f)?)?,
            None => self.asks.borrow_mut().push(Ask::Warning { text: if name.is_empty() { "Справки в конфигурации нет".into() } else { format!("{name}: справки в конфигурации нет") }, title: "Справка".into(), notify: Value::Undefined }),
        }
        Ok(Value::Undefined)
    }
    fn help_file(&self, name: &str) -> Option<PathBuf> {
        let p: Vec<String> = name.split('.').map(|x| x.trim().to_lowercase()).collect();
        let dirs = match p.as_slice() {
            [n] if n.is_empty() || n == "конфигурация" || n == "configuration" => vec![self.cfg.root.clone()],
            [k, n, rest @ ..] => match k.as_str() {
                "общаяформа" | "commonform" => vec![crate::metadata::names(&self.cfg.root.join("CommonForms")).into_iter().find(|x| x.to_lowercase() == *n).map(|x| self.cfg.root.join("CommonForms").join(x))?],
                k => {
                    let own = self.cfg.objects[self.cfg.find(crate::form::kind(k)?, n)?].dir.clone();
                    // a form without a help of its own shows that of its object
                    let form = rest.last().and_then(|f| crate::metadata::names(&own.join("Forms")).into_iter().find(|x| x.to_lowercase() == *f)).map(|f| own.join("Forms").join(f));
                    form.into_iter().chain([own]).collect()
                }
            },
            _ => return None,
        };
        let langs = [self.lang(), self.cfg.lang.clone(), "ru".into(), "en".into()];
        dirs.iter().flat_map(|d| langs.iter().map(move |l| d.join(format!("Ext/Help/{l}.html")))).find(|f| f.is_file())
    }
    /// Functions of a client that speak to the person who waits.
    pub(crate) fn seen_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        Some(match low {
            "состояние" | "status" => self.state(a),
            "обработкапрерыванияпользователя" | "userinterruptprocessing" => self.interrupted().map(|_| Value::Undefined),
            "открытьсправку" | "openhelp" => self.help(a),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cut(t: &str) -> Vec<String> { words(t) }
    #[test]
    fn quotes_keep_words_together() {
        assert_eq!(cut(r#"scan  -o "C:\My files\a.txt" "" x"y z""#), ["scan", "-o", r"C:\My files\a.txt", "", "xy z"]);
        assert_eq!(cut(r#"say "he said ""yes""""#), ["say", r#"he said "yes""#]);
    }
    #[test]
    fn a_shell_would_see_more_in_it() { assert_eq!(cut("echo a|b $(id) > f; rm x"), ["echo", "a|b", "$(id)", ">", "f;", "rm", "x"]) }
    #[test]
    fn an_address_is_no_program() {
        assert_eq!(Goal::of("https://example.ru/a?b=c", None), Goal::Link("https://example.ru/a?b=c".into()));
        assert_eq!(Goal::of("e1cib/list/Справочник.Товары", None), Goal::Link("e1cib/list/Справочник.Товары".into()));
        assert_eq!(Goal::of("mailto:ali@example.ru", None), Goal::Link("mailto:ali@example.ru".into()));
    }
    #[test]
    #[cfg(unix)]
    fn a_file_of_an_address_is_a_document() { assert_eq!(Goal::of("file:///tmp/a%20%D0%B1.txt", None), Goal::Document("/tmp/a б.txt".into())) }
    #[test]
    #[cfg(unix)]
    fn a_program_and_a_folder_are_known_by_the_disk() {
        assert_eq!(Goal::of("/bin/sh", None), Goal::Program(vec!["/bin/sh".into()]));
        assert_eq!(Goal::of("\"/tmp\"", None), Goal::Document("/tmp".into()));
        assert_eq!(Goal::of("sh", Some(Path::new("/bin"))), Goal::Program(vec!["sh".into()]));
    }
}
