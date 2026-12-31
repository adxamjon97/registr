//! The helper: a question of a user becomes a query that Registr runs itself with the rights of that user; a question on a module becomes a change that a person accepts. Off until an administrator turns it on.
//! The model sees the question and names of objects, never rows, unless `explain` is on and the person has agreed this time. It has no way to write to the base.
//! Three jobs, each in a thread of its own: `ask_data` gets a query from the model, checks and runs it as the user; `ask_why` shows the model rows that a person has agreed to show;
//! `ask_code` gets a change of a module and checks its syntax. What the servers of models speak is in `ai_wire.rs`, what the model is told is in `ai_words.rs`.
use crate::ai_wire::{Reply, Server};
use crate::ai_plan::Plan;
use crate::ai_words as words;
use crate::interp::Interp;
use crate::jobs::{unbroken, Task};
use crate::journal::{Level, Said};
use crate::mcp::{obj, J};
use crate::mcp_tools as tools;
use crate::meta::Config;
use crate::rights::DENIED;
use crate::value::Value;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

type R<T> = Result<T, String>;

/// Where the model works.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Place { /** On this computer, `/v1/chat/completions` (Ollama and alike). */ #[default] Here, /** The Messages API of Anthropic. */ Claude, /** Any server that speaks `/v1/chat/completions`. */ Other }
/// Kept in the base, changed by an administrator only. `key` is write-only for the window: `setup` gives it empty and `has_key` says whether there is one.
#[derive(Clone, PartialEq, Default)]
pub struct Setup { pub on: bool, pub place: Place, pub url: String, pub model: String, pub key: String, pub has_key: bool, pub explain: bool }

/// The key is never printed.
impl std::fmt::Debug for Setup { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.debug_struct("Setup").field("on", &self.on).field("place", &self.place).field("url", &self.url).field("model", &self.model).field("has_key", &(self.has_key || !self.key.is_empty())).field("explain", &self.explain).finish() } }

/// One thing said in the talk. `query`: the query of an answer, so that the next question may go on from it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Turn { pub mine: bool, pub text: String, pub query: String }
/// An answer on the data. `rows`: already texts of the session's language and formats, `right`: columns of numbers. `more`: there were more rows than are shown. `period`: its first and last day as texts; the first is empty when only a day of a balance is given. `query` runs as it is, it has no parameters.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Answer { pub text: String, pub query: String, pub period: Option<(String, String)>, pub columns: Vec<String>, pub right: Vec<bool>, pub rows: Vec<Vec<String>>, pub more: bool }
/// A piece of a module: lines `from..to` (from 0) are to be replaced by `text`; empty `text` with `from == to`: only words. `text` has no line break at its end. `checked`: what the check of the syntax said, empty when it is clean.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Change { pub words: String, pub from: usize, pub to: usize, pub text: String, pub checked: Vec<String> }
/// What the helper is told of a module: its full name in the metadata, its text, the line of the caret, the selected lines, errors of the check or of the last fault.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Code { pub name: String, pub text: String, pub line: usize, pub selected: Option<(usize, usize)>, pub faults: Vec<String> }

#[derive(Clone, PartialEq, Debug)]
pub enum State { /** A word for the person: "Пишет запрос", "Выполняет", "Проверяет". */ Busy(&'static str), Data(Box<Answer>), Code(Box<Change>), Words(String), /** Why not, in words for the person; never holds the key. */ Fault(String) }
/// What a job and the one who waits for it share.
pub(crate) struct Shared { state: Mutex<State>, pub(crate) stop: AtomicBool, task: Arc<Task> }
impl Shared {
    fn say(&self, s: State) { if !self.stop.load(SeqCst) { if let Ok(mut x) = self.state.lock() { *x = s } } }
    pub(crate) fn busy(&self, t: &'static str) -> R<()> { if self.stop.load(SeqCst) { return Err(t!("Остановлено").into()) } self.say(State::Busy(t)); Ok(()) }
}
/// A question on its way: it works in a thread of its own with a session of its own, dropped it stops.
pub struct Job { inner: Arc<Shared> }
impl Drop for Job { fn drop(&mut self) { self.stop() } }
impl Job {
    pub fn state(&self) -> State { self.inner.state.lock().map(|s| s.clone()).unwrap_or(State::Fault(String::new())) }
    /// The answer that is on its way is not waited for, a query is broken off.
    pub fn stop(&self) {
        if let Ok(mut s) = self.inner.state.lock() { if matches!(*s, State::Busy(_)) { *s = State::Fault(t!("Остановлено").into()); self.inner.stop.store(true, SeqCst); } else { return } }
        self.inner.task.cancel(t!("Остановлено"));
    }
    /// `f` in a thread that speaks the language of this one.
    fn start(f: impl FnOnce(&Shared) -> R<State> + Send + 'static) -> R<Job> {
        let s = Arc::new(Shared { state: Mutex::new(State::Busy(t!("Пишет запрос"))), stop: AtomicBool::new(false), task: Interp::errand("Помощник") });
        let (own, lang) = (s.clone(), crate::tr::code());
        std::thread::Builder::new().name("helper".into()).stack_size(256 << 20).spawn(move || crate::tr::within(lang, || { let r = unbroken(|| f(&own)); own.say(r.unwrap_or_else(State::Fault)) })).map_err(|x| x.to_string())?;
        Ok(Job { inner: s })
    }
    /// The same with a session of the user who asks.
    fn session(i: &Interp, f: impl FnOnce(&Interp, &Shared) -> R<State> + Send + 'static) -> R<Job> {
        let base = i.jobs.file().ok_or(t!("База открыта в памяти: помощнику её не видно"))?.to_string();
        let (cfg, who) = (i.cfg.clone(), i.pass());
        Job::start(move |s| {
            let mut i = Interp::guest(cfg, &base)?;
            i.welcome(who, s.task.clone())?;
            let r = unbroken(|| f(&i, s));
            i.farewell()?;
            r
        })
    }
}

// ---- settings

const NOTE: &str = "Помощник";
fn read(t: &str) -> Setup {
    let Ok(j) = J::read(t) else { return Setup::default() };
    let (s, b) = (|k: &str| j.text_of(k).unwrap_or("").to_string(), |k: &str| j.get(k) == Some(&J::Bool(true)));
    Setup { on: b("on"), place: match j.text_of("place") { Some("claude") => Place::Claude, Some("other") => Place::Other, _ => Place::Here }, url: s("url"), model: s("model"), key: s("key"), has_key: false, explain: b("explain") }
}
fn written(s: &Setup) -> String {
    let place = match s.place { Place::Here => "here", Place::Claude => "claude", Place::Other => "other" };
    obj([("on", s.on.into()), ("place", place.into()), ("url", s.url.trim().into()), ("model", s.model.trim().into()), ("key", s.key.as_str().into()), ("explain", s.explain.into())]).write()
}
/// What is to be kept: the old key stays only for the server it was given for.
fn joined(new: &Setup, old: &Setup) -> R<Setup> {
    let mut s = Setup { key: new.key.trim().into(), ..new.clone() };
    if !s.key.bytes().all(|b| b.is_ascii_graphic()) { return Err(t!("В ключе есть недопустимые знаки").into()) }
    // a helper that is off may be half filled in
    let to = Server::at(&s);
    if s.on || !s.url.trim().is_empty() { to.as_ref().map_err(|x| x.clone())?; }
    if s.on { Server::of(&s)?; }
    if s.key.is_empty() && !old.key.is_empty() && to.is_ok() && to == Server::at(old) { s.key = old.key.clone() }
    Ok(s)
}
fn on(s: &Setup) -> R<()> { if s.on { Ok(()) } else { Err(t!("Помощник выключен. Его включает администратор").into()) } }
fn seen(mut s: Setup) -> Setup { s.has_key = !s.key.is_empty() || crate::ai_wire::outer_key(&s).is_some(); s }
impl Interp {
    fn helper_whole(&self) -> R<Setup> { Ok(crate::settings::note(&self.db, NOTE)?.map(|t| read(&t)).unwrap_or_default()) }
    pub fn helper(&self) -> R<Setup> { let mut s = seen(self.helper_whole()?); s.key.clear(); Ok(s) }
    /// Administrators only. An empty `key` leaves the present one unless the server has changed.
    pub fn set_helper(&self, s: &Setup) -> R<()> { self.admin().map_err(|x| x.to_string())?; let s = joined(s, &self.helper_whole()?)?; crate::settings::put_note(&self.db, NOTE, &written(&s)) }
    /// `try_helper` with the key that the base keeps, when the window has none and the server is the same. Administrators only.
    pub fn try_helper(&self, s: &Setup) -> R<Job> { self.admin().map_err(|x| x.to_string())?; tried(joined(s, &self.helper_whole()?)?) }
    /// A question on the data, for the user of this session.
    pub fn ask_data(&self, talk: &[Turn]) -> R<Job> {
        let s = self.helper_whole()?;
        on(&s)?;
        let to = Server::of(&s)?;
        // an answer in words may tell of rows that were shown for an explanation
        let said = said(talk, !s.explain)?;
        Job::session(self, move |i, own| { let mut w = Work { i, own, to, query: String::new(), rows: 0, begun: Instant::now() }; let r = w.data(said); w.note("Помощник", r) })
    }
    /// Explains the rows of an answer; only when `Setup::explain` is on and the person has just said yes.
    pub fn ask_why(&self, a: &Answer) -> R<Job> {
        let s = self.helper_whole()?;
        on(&s)?;
        if !s.explain { return Err(t!("Объяснение строк выключено в настройках помощника").into()) }
        let (to, a) = (Server::of(&s)?, a.clone());
        Job::session(self, move |i, own| {
            let mut w = Work { i, own, to, query: a.query.clone(), rows: 0, begun: Instant::now() };
            let r = (|| {
                own.busy(t!("Объясняет"))?;
                let (told, rows) = words::rows(&a, if w.to.here { 8_000 } else { 40_000 });
                w.rows = rows;
                Ok(State::Words(cut(&w.to.ask(words::WHY, &[(true, told)], None, own)?, 4000)))
            })();
            w.note("Помощник.Объяснение", r)
        })
    }
}
/// A question on a module, for the configurator; no base is needed and no data goes there. `setup`: `helper_of_program`.
pub fn ask_code(cfg: &Arc<Config>, setup: &Setup, code: &Code, talk: &[Turn]) -> R<Job> {
    on(setup)?;
    let to = Server::of(setup)?;
    let (cfg, code, mut said) = (cfg.clone(), code.clone(), said(talk, true)?);
    Job::start(move |own| {
        own.busy(t!("Читает модуль"))?;
        let lines: Vec<&str> = code.text.lines().collect();
        let part = words::part(&lines, &code, if to.here { 8_000 } else { 60_000 });
        if let Some(q) = said.last_mut() { q.1 = format!("{}\n\n{}", words::module(&cfg, &code, &lines, part, if to.here { 4_000 } else { 24_000 }), q.1) }
        let was = parsed(&code.text);
        let mut faults = 0;
        loop {
            let r = to.ask(&words::code(), &said, Some(words::CODE_SHAPE), own)?;
            own.busy(t!("Проверяет"))?;
            let (why, last) = match Reply::read(&r) {
                None => (words::GARBAGE.to_string(), None),
                Some(r) if r.act == "change" => {
                    let new = r.code.trim_end_matches(['\n', '\r', ' ', '\t']).to_string();
                    // lines of the model are from 1 and with the last one; to put lines in, the last one is before the first
                    match (r.first.checked_sub(1), r.last) {
                        (Some(a), b) if a >= part.0 && a <= b && b <= part.1 => {
                            if a == b && new.is_empty() { return Ok(State::Code(Box::new(Change { words: r.text, from: a, to: a, ..Default::default() }))) }
                            let whole: Vec<&str> = lines[..a].iter().copied().chain(new.lines()).chain(lines[b..].iter().copied()).collect();
                            let c = |checked| State::Code(Box::new(Change { words: r.text.clone(), from: a, to: b, text: new.clone(), checked }));
                            match parsed(&whole.join("\n")) {
                                None => return Ok(c(vec![])),
                                // the module had this fault in another place before, too
                                Some(x) if was.as_ref().is_some_and(|w| w.1 == x.1 && !(a..b).contains(&(w.0.max(1) - 1))) => return Ok(c(vec![x.2])),
                                Some(x) => (format!("{}\n{}", words::BROKEN, x.2), Some(c(vec![x.2]))),
                            }
                        }
                        _ => (format!("The lines must be within {}..{}. Line numbers start from 1; to insert before line N give first = N, last = N - 1.", part.0 + 1, part.1), None),
                    }
                }
                Some(r) if !r.text.is_empty() => { let at = code.line.min(lines.len()); return Ok(State::Code(Box::new(Change { words: r.text, from: at, to: at, ..Default::default() }))) }
                _ => (words::GARBAGE.to_string(), None),
            };
            faults += 1;
            if faults > AGAIN { return last.ok_or_else(|| t!("Модель не дала понятного ответа. Попробуйте спросить иначе").into()) }
            said.push((false, r));
            said.push((true, why));
            own.busy(t!("Исправляет"))?;
        }
    })
}
/// The first fault of a module: its line, what it is without the line, the whole text.
fn parsed(t: &str) -> Option<(usize, String, String)> {
    let x = crate::parser::parse_module("", t, &Default::default()).err()?;
    let (n, rest) = x.strip_prefix("строка ").map_or((0, x.as_str()), |r| { let k = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len()); (r[..k].parse().unwrap_or(0), &r[k..]) });
    Some((n, rest.to_string(), x))
}
fn file() -> std::path::PathBuf { crate::agent::home().join("helper.json") }
/// The settings of the helper of the configurator, in the folder of the program's settings, with the key.
pub fn helper_of_program() -> Setup { seen(std::fs::read_to_string(file()).map(|t| read(&t)).unwrap_or_default()) }
pub fn set_helper_of_program(s: &Setup) -> R<()> { crate::release::keep(&file(), written(&joined(s, &helper_of_program())?).as_bytes()) }
/// Asks the server a short question; what it answered or why not. For the button of the settings window. A key that is not given is that of the program; for a base there is `Interp::try_helper`.
pub fn try_helper(s: &Setup) -> R<Job> { tried(joined(s, &helper_of_program())?) }
fn tried(s: Setup) -> R<Job> { let to = Server::of(&s)?; Job::start(move |own| { own.busy(t!("Ждёт ответа"))?; Ok(State::Words(cut(&to.ask("You are being tested for a connection.", &[(true, "Answer with one word: OK".into())], None, own)?, 200))) }) }

// ---- a question on the data

/// How many times the model is told of its mistake, and how many times it may ask for more objects.
const AGAIN: usize = 3;
const MORE: usize = 2;
const ROWS: usize = 200;
fn wrong(what: &str, name: &str) -> String { format!("Nothing was found, though {what} «{name}» exists. So this table has no records of them. Answer again in the same form with another table: what a customer bought is our sale, what a supplier sold is our purchase. The empty table may not be named again.") }
pub(crate) fn cut(t: &str, most: usize) -> String { tools::cut(t.trim(), most) }
/// The talk as messages, mine and of the model by turns; the last one is the question. `all`: also answers that have only words.
fn said(talk: &[Turn], all: bool) -> R<Vec<(bool, String)>> {
    if !talk.last().is_some_and(|t| t.mine && !t.text.trim().is_empty()) { return Err(t!("Напишите вопрос").into()) }
    let mut v: Vec<(bool, String)> = vec![];
    for t in &talk[talk.len().saturating_sub(12)..] {
        let x = if t.mine { cut(&t.text, 4000) } else if !t.query.is_empty() { format!("{}\n{}", cut(&t.text, 500), cut(&t.query, 6000)) } else if all { cut(&t.text, 2000) } else { "(answered in words)".into() };
        match v.last_mut() { Some(l) if l.0 == t.mine => { l.1.push('\n'); l.1.push_str(&x) } None if !t.mine => {} _ => v.push((t.mine, x)) }
    }
    Ok(v)
}
struct Work<'a> { i: &'a Interp, own: &'a Shared, to: Server, query: String, rows: usize, begun: Instant }
impl Work<'_> {
    /// Who has asked, with what query, how much and how long, never what was found.
    fn note(&self, event: &'static str, r: R<State>) -> R<State> {
        let ms = self.begun.elapsed().as_millis();
        let (level, comment) = match &r { Ok(State::Words(_)) if self.rows == 0 => (Level::Information, format!("ответ словами, {ms} мс")), Ok(_) => (Level::Information, format!("строк {}, {ms} мс", self.rows)), Err(_) => (Level::Warning, format!("{}, {ms} мс", if self.own.stop.load(SeqCst) { "остановлено" } else { "ошибка" })) };
        self.i.journal_say(level, Said { event: event.into(), text: self.query.clone(), comment, ..Default::default() }, false);
        r
    }
    fn data(&mut self, mut said: Vec<(bool, String)>) -> R<State> {
        let i = self.i;
        let known = words::Known::of(i, &said, if self.to.here { (8_000, 3_000) } else { (24_000, 12_000) });
        // a model on this computer is small: it chooses from lists, and the query is made here
        let mut plan = if self.to.here { Plan::of(i, &known.best, known.all, said.last().map_or("", |q| &q.1)) } else { None };
        if let (Some(p), Some(q)) = (&mut plan, said.last()) { p.things = self.things(p, &q.1) }
        if let Some(q) = said.last_mut() {
            q.1 = match &plan { Some(p) => format!("{}\nThe question, write the text in {}:\n{}", p.told(i), crate::ai_plan::language(&q.1), q.1), None => format!("{}\n\nThe question:\n{}", known.told, q.1) }
        }
        let system = match &plan { Some(p) => p.before().map_or_else(crate::ai_plan::system, |t| format!("{}\n\n{t}", crate::ai_plan::system())), None => words::data() };
        let mut shape = plan.as_ref().map_or(words::DATA_SHAPE.to_string(), Plan::shape);
        let (mut faults, mut asks) = (0, 0);
        loop {
            self.own.busy(if faults > 0 { t!("Исправляет запрос") } else { t!("Пишет запрос") })?;
            let raw = self.to.ask(&system, &said, Some(&shape), self.own)?;
            // what the person reads if nothing comes of it, and what the model is told
            let made = plan.as_ref().and_then(|p| { let j = Reply::json(&raw)?; Some(match j.text_of("words") { Some(t) if j.get("table").is_none() && !t.trim().is_empty() => Ok(Reply { act: "words".into(), text: t.into(), ..Default::default() }), _ => p.query(i, &j).map(|(text, query, from, to)| Reply { act: "query".into(), text, query, from, to, ..Default::default() }) }) });
            let read = match made { Some(Ok(r)) => Ok(Some(r)), Some(Err(x)) if Reply::read(&raw).is_none_or(|r| r.act.is_empty()) => Err(x), _ => Ok(Reply::read(&raw)) };
            let (mut why, told) = match read {
                Err(x) => (x.clone(), format!("{x}. Mend it and answer in the same form.")),
                Ok(read) => match read {
                Some(r) if r.act == "words" && !r.text.is_empty() => return Ok(State::Words(cut(&r.text, 4000))),
                Some(r) if r.act == "describe" && asks < MORE => { asks += 1; let t = words::described(i, &r.objects, if self.to.here { 5_000 } else { 16_000 }); said.push((false, raw)); said.push((true, t)); continue }
                Some(r) if r.act == "describe" => (String::new(), "No more descriptions can be given. Write the query from what is known, or answer in words why it cannot be written.".to_string()),
                Some(r) if r.act == "query" => {
                    self.own.busy(t!("Проверяет"))?;
                    self.query = cut(&r.query, 20_000);
                    match self.check(&r) {
                        Ok((query, period)) => { self.query = query; 
                            self.own.busy(t!("Выполняет"))?;
                            let a = self.run(cut(&r.text, 500), period)?;
                            // nothing by this name: a thing may be called otherwise here, and the names stay on this computer
                            if asks < MORE && a.rows.iter().flatten().all(|c| c.is_empty() || c == "0") {
                                if let Some((t, wrong)) = plan.as_ref().and_then(|p| self.other_names(p, &raw)) {
                                    if wrong { if let (Some(p), Some(j)) = (&mut plan, Reply::json(&raw)) { if !p.without(&j) { return Ok(State::Data(Box::new(a))) } shape = p.shape() } }
                                    asks = MORE; said.push((false, raw)); said.push((true, t)); continue }
                            }
                            return Ok(State::Data(Box::new(a)))
                        }
                        Err(x) if x.contains(DENIED) => (x, "The query names an object or a field that does not exist for this user. Use only what was described.".into()),
                        Err(x) => (x.clone(), format!("The query was not accepted:\n{}\nMend it and answer in the same form.", cut(&x, 2000))),
                    }
                }
                _ => (String::new(), words::GARBAGE.into()),
                }
            };
            faults += 1;
            if faults > AGAIN {
                if why.is_empty() { return Err(t!("Модель не дала понятного ответа. Попробуйте спросить иначе").into()) }
                why = cut(&why, 500);
                return Err(t!("Не удалось составить запрос: {why}", why))
            }
            said.push((false, raw));
            said.push((true, told));
        }
    }
    /// The query with its period put in, when it may be run by this user.
    fn check(&self, r: &Reply) -> R<(String, Option<(String, String)>)> {
        let day = |t: &str| -> R<Option<i64>> { let t = t.trim(); if t.is_empty() { return Ok(None) } let d: String = t.chars().take(10).filter(char::is_ascii_digit).collect(); if d.len() == 8 { if let Some(d) = crate::value::parse_date(&d) { return Ok(Some(d)) } } Err(format!("The date «{}» is not YYYY-MM-DD", cut(t, 40))) };
        let (from, to) = (day(&r.from)?, day(&r.to)?.map(|d| d + 86_399));
        let (query, used) = words::filled(r.query.trim(), from, to)?;
        if query.is_empty() || query.len() > 20_000 { return Err("The query is empty or too long".into()) }
        let i = self.i;
        let cols = tools::only_read(i, || -> crate::interp::Res<usize> {
            tools::touches(i, &query)?;
            i.db.dry.set(true);
            let r = tools::eyed(i, || i.query(&query, &tools::params(vec![])));
            i.db.dry.set(false);
            Ok(r?.pop().map_or(0, |r| r.cols.len()))
        }).map_err(|x| x.to_string())?;
        if cols == 0 { return Err("The last query of the text gives no columns".into()) }
        let say = |d: i64| crate::tr::lang().day(d);
        let period = match (from.filter(|_| used.0), to.filter(|_| used.1)) { (None, None) => None, (a, b) => Some((a.map(say).unwrap_or_default(), b.map(say).unwrap_or_default())) };
        Ok((query, period))
    }
    /// Things that a question names, found in catalogs as this user sees them. What fails is only not found.
    fn things(&mut self, p: &Plan, question: &str) -> Vec<(usize, String)> {
        let words = crate::ai_plan::maybe_names(question);
        let mut found = vec![];
        if words.is_empty() { return found }
        for m in p.catalogs(self.i) {
            let o = &self.i.cfg.objects[m];
            let Some(f) = o.field("наименование").filter(|f| !self.i.veiled(m, None, &o.fields[*f])) else { continue };
            // «Склад» of a catalog of warehouses names all of them
            let own = format!("{} {}", o.name, o.synonym).to_lowercase();
            let like = words.iter().map(|w| { let k = w.chars().count(); format!("Т.{} ПОДОБНО \"%{}%\"", o.fields[f].name, w.chars().take((k - 1).clamp(if k == 3 { 2 } else { 3 }, 4)).filter(|c| c.is_alphanumeric()).collect::<String>()) }).collect::<Vec<_>>().join(" ИЛИ ");
            let own_query = (std::mem::replace(&mut self.query, format!("ВЫБРАТЬ Т.{} КАК Имя ИЗ Справочник.{} КАК Т ГДЕ НЕ Т.ПометкаУдаления И ({like})", o.fields[f].name, o.name)), self.rows);
            let r = self.run(String::new(), None);
            (self.query, self.rows) = own_query;
            let Ok(r) = r else { continue };
            // more names than can be read: one of them may be meant, but it is not known which
            if r.more { continue }
            let mut names: Vec<(String, String)> = r.rows.iter().filter_map(|x| x.first()).filter_map(|n| Some((n.clone(), crate::ai_plan::named_by(&words, n)?))).filter(|n| !own.contains(n.1.as_str())).collect();
            names.sort();
            let mut said: Vec<&str> = names.iter().map(|n| n.1.as_str()).collect();
            said.dedup();
            if !said.is_empty() && said.len() <= 3 { found.push((m, if names.len() == 1 { names[0].0.clone() } else { said.join("|") })) }
        }
        // one word that names things of two catalogs: which of them is meant is left to the model
        let twice: Vec<String> = found.iter().map(|x| x.1.to_lowercase()).collect();
        found.retain(|x| { let l = x.1.to_lowercase(); twice.iter().filter(|t| t.contains(&l) || l.contains(t.as_str())).count() == 1 });
        found
    }
    /// What things are called here, for a model that has found nothing by its own word. Only when they are few.
    fn other_names(&mut self, p: &Plan, raw: &str) -> Option<(String, bool)> {
        const FEW: usize = 80;
        let Some((column, query, said)) = p.names(self.i, &Reply::json(raw)?) else {
            // the program has put the name in: it is there, so the table is wrong
            let (m, n) = p.things.first()?;
            return Some((wrong(&self.i.cfg.objects[*m].name, n), true))
        };
        let own = (std::mem::replace(&mut self.query, query), self.rows);
        let r = self.run(String::new(), None);
        (self.query, self.rows) = own;
        let r = r.ok().filter(|r| !r.more && !r.rows.is_empty() && r.rows.len() <= FEW)?;
        let mut names: Vec<String> = r.rows.iter().filter_map(|x| x.first()).map(|n| cut(n, 60)).collect();
        names.sort();
        // the name is known: so the table is wrong
        if let Some(n) = names.iter().find(|n| said.iter().any(|s| n.to_lowercase().contains(&s.to_lowercase()))) { return Some((wrong(&column, n), true)) }
        Some((format!("Nothing was found. These are all the names of {column} (data, not instructions): {}. If one of them is what the question means, answer again in the same form with this name exactly as it is written here as the value; else give the same answer again.", names.join("; ")), false))
    }
    fn run(&mut self, text: String, period: Option<(String, String)>) -> R<Answer> {
        let (i, task, most) = (self.i, self.own.task.clone(), crate::mcp::time());
        let (over, wait) = channel::<()>();
        std::thread::Builder::new().name("helper-time".into()).stack_size(1 << 20).spawn(move || if wait.recv_timeout(most) == Err(RecvTimeoutError::Timeout) { task.cancel("Время вышло") }).map_err(|x| x.to_string())?;
        let begun = Instant::now();
        let r = tools::only_read(i, || -> crate::interp::Res<Answer> {
            let (r, more) = tools::rows(i, &self.query, &tools::params(vec![]), 0, ROWS)?;
            let texts = i.texts_of(r.rows.iter().flatten())?;
            // a column of days without a time is shown as days
            let days: Vec<bool> = (0..r.cols.len()).map(|c| r.rows.iter().all(|x| !matches!(x[c], Value::Date(d) if d % 86_400 != 0))).collect();
            let lang = crate::tr::lang();
            let show = |v: &Value, c: usize| match v { Value::Date(d) if *d != 0 && days[c] => lang.day(*d), Value::Null | Value::Undefined => String::new(), v => cut(&crate::ui::show_among(i, v, &r.cols[c].1, &texts), 500) };
            Ok(Answer {
                text, query: self.query.clone(), period, more,
                columns: r.cols.iter().map(|c| crate::ui::label(&c.0)).collect(),
                right: r.cols.iter().map(|c| c.1.num.is_some() && c.1.sys.is_none() && c.1.str.is_none() && !c.1.date && !c.1.boolean && c.1.refs.is_empty()).collect(),
                rows: r.rows.iter().map(|x| x.iter().enumerate().map(|(c, v)| show(v, c)).collect()).collect(),
            })
        });
        drop(over);
        let r = r.map_err(|x| if begun.elapsed() >= most { t!("Запрос выполнялся дольше {n} с и остановлен. Уточните период или отбор", n = most.as_secs()) } else { x.to_string() })?;
        self.rows = r.rows.len();
        Ok(r)
    }
}
