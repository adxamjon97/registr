//! The event journal (`Журнал регистрации`): who did what and when. It is apart from the data: a file `base.db.events` beside a base in one file,
//! a table of its own in PostgreSQL, memory for a base in memory. A fault of the journal never stops the work and never touches the base.
//! Whoever says something only puts it into a queue; a thread of its own writes the queue many events at once, five times a second.
//! Events of a transaction know it: when it ends, all of them get its outcome. A program that was cut off leaves them `НеЗавершена`.
//! Names of the events are those of the public documentation as remembered. The functions of the language are in `journal_call.rs`.
use crate::db::{Db, Sql, R};
use crate::interp::{Interp, Res};
use crate::meta::Kind;
use crate::objects::{Data, Obj};
use crate::rights::DENIED;
use crate::value::{self, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

pub(crate) const TABLE: &str = "_Журнал";
/// Which levels and events are written: names and `0` or `1`; what is not here is written, but for `OFF`.
const RULES: &str = "_ЖурналНастройки";
/// Events that nobody writes until they are turned on.
const OFF: [&str; 1] = ["_$Access$_.Access"];
const PAUSE: Duration = Duration::from_millis(200);
/// So many pauses without events, and the thread goes away until the next one.
const IDLE: u32 = 25;
/// Whoever finds a queue this long writes it himself.
const LONG: usize = 20_000;
/// So many failures in a row, and the queue is thrown away: a full disk must not eat the memory.
const TRIES: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level { Error, Warning, Information, Note }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { /** Not in a transaction. */ None, Committed, Unfinished, RolledBack }
impl Level {
    pub const ALL: [Level; 4] = [Level::Error, Level::Warning, Level::Information, Level::Note];
    /// As `УровеньЖурналаРегистрации` calls it, and as XML does.
    pub fn name(self) -> &'static str { ["Ошибка", "Предупреждение", "Информация", "Примечание"][self as usize] }
}
impl Status {
    pub const ALL: [Status; 4] = [Status::None, Status::Committed, Status::Unfinished, Status::RolledBack];
    /// As `СтатусТранзакцииЗаписиЖурналаРегистрации` calls it.
    pub fn name(self) -> &'static str { ["НетТранзакции", "Зафиксирована", "НеЗавершена", "Отменена"][self as usize] }
}
/// Who says it: the same for all events of a session.
#[derive(Debug, PartialEq)]
pub(crate) struct Who { pub user: [u8; 16], pub name: String, pub computer: String, pub app: &'static str, pub session: i64 }
/// What is said. `meta`: a full name; `data`: a value as `storage.rs` keeps it.
#[derive(Debug, Default)]
pub(crate) struct Said { pub event: std::borrow::Cow<'static, str>, pub meta: String, pub data: Vec<u8>, pub text: String, pub comment: String }
/// The transaction it was said in, and the number of the event in it.
type Tx = Option<(Arc<str>, u32)>;
#[derive(Debug)]
struct Event { date: i64, level: Level, who: Arc<Who>, said: Said, tx: Tx }
/// How a transaction goes on: `Back`, a part of it from this event on is taken back.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum End { Kept, Gone, Back(u32) }
enum Op { Say(Box<Event>), End(Arc<str>, End) }

/// The journal of a base, one for all its sessions in this program.
pub(crate) struct Journal { /** `None`: memory. */ base: Option<String>, queue: Mutex<Vec<Op>>, store: Mutex<Store>, busy: AtomicBool }
/// `open`: transactions that have not ended and have events in the table, with the number of a row before the first of them.
#[derive(Default)]
struct Store { db: Option<Db>, open: HashMap<Arc<str>, i64>, failed: u32, error: String }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
static ALL: Mutex<Vec<(String, Weak<Journal>)>> = Mutex::new(vec![]);
/// The file of the journal of a base that is a file. Not `-journal`: that name is SQLite's own.
pub fn file(base: &str) -> String { format!("{base}.events") }
/// The files of a journal get names with `tail`. False: they stay, somebody has them open.
pub(crate) fn aside(file: &str, to: &str) -> bool { if std::fs::rename(file, to).is_err() { return false } for t in ["-wal", "-shm"] { let _ = std::fs::rename(format!("{file}{t}"), format!("{to}{t}")); } true }
pub(crate) fn stamped(file: &str, why: &str) -> String { let s = value::date_text(value::now(), "yyyyMMdd-HHmmss"); (1..).map(|n| if n == 1 { format!("{file}.{why}-{s}") } else { format!("{file}.{why}-{s}-{n}") }).find(|p| !std::path::Path::new(p).exists()).unwrap_or_default() }
/// The number that a base in one file and its journal have in common, `user_version` of SQLite: by it a journal knows that the base beside it is another one. Zero: made by an earlier program.
fn mark(c: &Db) -> i64 { match c.rows("PRAGMA user_version", &[]).ok().and_then(|r| r.into_iter().next()).as_deref() { Some([Sql::Int(n)]) => *n, _ => 0 } }
/// Inside of the transaction that makes the tables of a base: it gets its number. `new`: it had no tables, so the journal that lies there is of a base that is no more.
pub(crate) fn number(c: &Db, base: &str, new: bool) -> R<()> {
    if c.is_pg() || mark(c) != 0 { return Ok(()) }
    let mut b = [0; 4];
    crate::db::random(&mut b).map_err(crate::db::e)?;
    c.batch(&format!("PRAGMA user_version = {}", (u32::from_le_bytes(b) >> 1).max(1)))?;
    let f = file(base);
    if new && base != ":memory:" && std::path::Path::new(&f).exists() { aside(&f, &stamped(&f, "old")); }
    Ok(())
}
/// The journal is of this base; one of another base is put aside. A journal without a number takes the number of the base.
fn of_base(c: Db, f: &str, base: &str) -> R<Db> {
    let is = Db::look(base).map(|b| mark(&b)).unwrap_or(0);
    let has = mark(&c);
    if is == 0 || is == has { return Ok(c) }
    if has != 0 { drop(c); if aside(f, &stamped(f, "old")) { let c = Db::open(f)?; c.batch(&format!("PRAGMA user_version = {is}"))?; return Ok(c) } return Db::open(f) }
    c.batch(&format!("PRAGMA user_version = {is}"))?;
    Ok(c)
}
impl Journal {
    /// `base`: the whole path or the address.
    pub(crate) fn of(base: Option<&str>) -> Arc<Journal> {
        let new = || Arc::new(Journal { base: base.map(Into::into), queue: Default::default(), store: Default::default(), busy: AtomicBool::new(false) });
        let Some(b) = base else { return new() };
        let mut l = lock(&ALL);
        l.retain(|x| x.1.strong_count() > 0);
        if let Some(j) = l.iter().find(|x| x.0 == b).and_then(|x| x.1.upgrade()) { return j }
        let j = new();
        l.push((b.into(), Arc::downgrade(&j)));
        j
    }
    /// The same for a base that is not open yet.
    pub(crate) fn beside(base: &str) -> Arc<Journal> { Journal::of(crate::jobs::Here::new(base).file()) }
    fn push(self: &Arc<Journal>, op: Op) {
        let n = { let mut q = lock(&self.queue); q.push(op); q.len() };
        if n >= LONG { let _ = self.flush(); }
        self.wake();
    }
    pub(crate) fn say(self: &Arc<Journal>, level: Level, who: Arc<Who>, said: Said, tx: Tx) { self.push(Op::Say(Box::new(Event { date: value::now(), level, who, said, tx }))) }
    /// Starts the thread that writes, when there is none.
    fn wake(self: &Arc<Journal>) {
        if self.busy.swap(true, SeqCst) { return }
        let me = Arc::downgrade(self);
        let go = move || {
            let mut idle = 0;
            loop {
                std::thread::sleep(PAUSE);
                let Some(j) = me.upgrade() else { return };
                if lock(&j.queue).is_empty() { idle += 1 } else { idle = 0; let _ = j.flush(); }
                if idle < IDLE { continue }
                j.busy.store(false, SeqCst);
                // something may have come after the last look
                if lock(&j.queue).is_empty() || j.busy.swap(true, SeqCst) { return }
                idle = 0;
            }
        };
        if std::thread::Builder::new().name("journal".into()).spawn(go).is_err() { self.busy.store(false, SeqCst); let _ = self.flush(); }
    }
    /// Writes what waits. Nobody takes the queue out of turn: the store is held first.
    pub(crate) fn flush(&self) -> R<()> { self.with(|_| Ok(())) }
    /// The store with everything that was said before.
    fn with<T>(&self, f: impl FnOnce(&Db) -> R<T>) -> R<T> {
        let mut s = lock(&self.store);
        let ops = std::mem::take(&mut *lock(&self.queue));
        let r = s.ready(self.base.as_deref()).and_then(|_| if ops.is_empty() { Ok(()) } else { s.write(&ops) });
        match r {
            Ok(()) => s.failed = 0,
            Err(x) => {
                s.failed += 1;
                s.error = x.clone();
                // later, in the same order
                if s.failed < TRIES { let mut q = lock(&self.queue); let new = std::mem::replace(&mut *q, ops); q.extend(new) } else { s.failed = 0; s.db = None }
                return Err(format!("Журнал регистрации: {x}"))
            }
        }
        f(s.db.as_ref().ok_or("Журнал регистрации не открыт")?)
    }
}
fn make(c: &Db) -> R<()> {
    let (id, int, text, blob) = if c.is_pg() { ("bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY", "bigint", "text COLLATE \"C\"", "bytea") } else { ("INTEGER PRIMARY KEY", "INTEGER", "TEXT", "BLOB") };
    c.atomic(|| {
        c.lock(TABLE)?;
        if crate::sessions::exists(c, TABLE)? { return Ok(()) }
        c.batch(&format!("CREATE TABLE \"{TABLE}\"(\"Ид\" {id}, \"Дата\" {int}, \"Уровень\" {int}, \"Событие\" {text}, \"Пользователь\" {blob}, \"ИмяПользователя\" {text}, \"Компьютер\" {text}, \"Приложение\" {text}, \"Сеанс\" {int}, \"Метаданные\" {text}, \"Данные\" {blob}, \"ПредставлениеДанных\" {text}, \"Комментарий\" {text}, \"Транзакция\" {text}, \"Номер\" {int}, \"Статус\" {int}); CREATE INDEX \"{TABLE}Дата\" ON \"{TABLE}\"(\"Дата\"); CREATE TABLE \"{RULES}\"(\"Ключ\" {text} PRIMARY KEY, \"Вкл\" {int}, \"Прочее\" {blob})"))
    })
}
impl Store {
    fn ready(&mut self, base: Option<&str>) -> R<()> {
        if self.db.is_some() { return Ok(()) }
        let c = match base {
            None => Db::open(":memory:")?,
            Some(b) if b.contains("://") => Db::open(b)?,
            Some(b) => {
                let f = file(b);
                match Db::open(&f).and_then(|c| { c.wait(5000)?; make(&c)?; Ok(c) }) {
                    // a file that is not whole any more stays beside, and a new one begins
                    Err(x) if x.contains("not a database") || x.contains("malformed") => {
                        aside(&f, &stamped(&f, "bad"));
                        of_base(Db::open(&f)?, &f, b)?
                    }
                    r => of_base(r?, &f, b)?,
                }
            }
        };
        c.wait(5000)?;
        make(&c)?;
        self.db = Some(c);
        Ok(())
    }
    fn write(&mut self, ops: &[Op]) -> R<()> {
        let c = self.db.as_ref().ok_or("не открыт")?;
        let before = self.open.clone();
        let open = &mut self.open;
        let r = c.atomic(|| -> R<()> {
            let off = Rules::read(c)?;
            // rows with their status, and rows of each transaction that is still going
            let (mut rows, mut going): (Vec<(&Event, Status)>, HashMap<&Arc<str>, Vec<usize>>) = Default::default();
            for op in ops { match op {
                Op::Say(e) if !off.wanted(e.level, &e.said.event) => {}
                Op::Say(e) => { if let Some(t) = &e.tx { going.entry(&t.0).or_default().push(rows.len()) } rows.push((e, if e.tx.is_some() { Status::Unfinished } else { Status::None })) }
                Op::End(t, how) => {
                    let (new, from) = match how { End::Kept => (Status::Committed, 0), End::Gone => (Status::RolledBack, 0), End::Back(n) => (Status::RolledBack, *n) };
                    for i in going.get(t).into_iter().flatten() { let r = &mut rows[*i]; if r.1 == Status::Unfinished && r.0.tx.as_ref().is_some_and(|x| x.1 >= from) { r.1 = new } }
                    if let Some(first) = open.get(t) {
                        c.run(&format!("UPDATE \"{TABLE}\" SET \"Статус\" = ?1 WHERE \"Ид\" > ?2 AND \"Транзакция\" = ?3 AND \"Номер\" >= ?4 AND \"Статус\" = ?5"), &[Sql::Int(new as i64), Sql::Int(*first), Sql::Text(t.to_string()), Sql::Int(from.into()), Sql::Int(Status::Unfinished as i64)])?;
                    }
                    if !matches!(how, End::Back(_)) { going.remove(t); open.remove(t); }
                }
            } }
            let new: Vec<_> = going.keys().filter(|t| !open.contains_key(**t)).map(|t| (*t).clone()).collect();
            if !new.is_empty() {
                let last = match c.rows(&format!("SELECT max(\"Ид\") FROM \"{TABLE}\""), &[])?.first().map(|r| &r[0]) { Some(Sql::Int(n)) => *n, _ => 0 };
                open.extend(new.into_iter().map(|t| (t, last)));
            }
            let mut rest = &rows[..];
            while !rest.is_empty() {
                // few statements of different lengths: each is prepared once
                let n = 1 << rest.len().ilog2().min(6);
                let (part, more) = rest.split_at(n);
                insert(c, part)?;
                rest = more;
            }
            Ok(())
        });
        if r.is_err() { self.open = before }
        r
    }
}
const COLS: [&str; 15] = ["Дата", "Уровень", "Событие", "Пользователь", "ИмяПользователя", "Компьютер", "Приложение", "Сеанс", "Метаданные", "Данные", "ПредставлениеДанных", "Комментарий", "Транзакция", "Номер", "Статус"];
fn insert(c: &Db, rows: &[(&Event, Status)]) -> R<()> {
    let mut p = Vec::with_capacity(rows.len() * COLS.len());
    let text = |s: &str| Sql::Text(if s.contains('\0') { s.replace('\0', " ") } else { s.into() });
    for (e, s) in rows {
        let (tx, n) = e.tx.as_ref().map_or(("", 0), |t| (&*t.0, t.1));
        p.extend([Sql::Int(e.date), Sql::Int(e.level as i64), text(&e.said.event), Sql::Blob(e.who.user.to_vec()), text(&e.who.name), text(&e.who.computer), text(e.who.app), Sql::Int(e.who.session), text(&e.said.meta), Sql::Blob(e.said.data.clone()), text(&e.said.text), text(&e.said.comment), text(tx), Sql::Int(n.into()), Sql::Int(*s as i64)]);
    }
    let mut q = format!("INSERT INTO \"{TABLE}\"({}) VALUES", COLS.map(|c| format!("\"{c}\"")).join(","));
    for r in 0..rows.len() { q += if r > 0 { ",(" } else { "(" }; for k in 1..=COLS.len() { q += &format!("{}?{}", if k > 1 { "," } else { "" }, r * COLS.len() + k) } q.push(')') }
    c.run(&q, &p).map(|_| ())
}
/// What is written: levels by their numbers `0`…`3` and names of events.
#[derive(Default)]
pub(crate) struct Rules(HashMap<String, (bool, Vec<u8>)>);
impl Rules {
    fn read(c: &Db) -> R<Rules> {
        Ok(Rules(c.rows(&format!("SELECT \"Ключ\", \"Вкл\", \"Прочее\" FROM \"{RULES}\""), &[])?.into_iter().filter_map(|r| if let [Sql::Text(k), Sql::Int(y), Sql::Blob(b)] = &r[..] { Some((k.clone(), (*y != 0, b.clone()))) } else { None }).collect()))
    }
    pub(crate) fn event(&self, name: &str) -> (bool, Vec<u8>) { self.0.get(name).cloned().unwrap_or((!OFF.contains(&name), vec![])) }
    pub(crate) fn level(&self, l: Level) -> bool { self.0.get(&(l as u8).to_string()).is_none_or(|x| x.0) }
    fn wanted(&self, l: Level, event: &str) -> bool { self.level(l) && self.0.get(event).map_or_else(|| !OFF.contains(&event), |x| x.0) }
}

// ---- what a session says
/// What a session keeps for its journal. Its end is said when it goes away.
pub(crate) struct Here { pub(crate) journal: Arc<Journal>, who: RefCell<Option<Arc<Who>>>, /** When the session has begun, until this is written. */ start: Cell<Option<i64>>, pub(crate) began: i64, /** `Start` is written, so `Finish` will be. */ on: Cell<bool> }
impl Here { pub(crate) fn new(base: Option<&str>) -> Here { Here { journal: Journal::of(base), who: Default::default(), start: Cell::new(None), began: value::now(), on: Cell::new(false) } } }
impl Drop for Here {
    fn drop(&mut self) {
        if let Some(w) = self.who.take().filter(|_| self.on.get()) { self.journal.say(Level::Information, w, said("_$Session$_.Finish"), None); }
        // the program may end right now; what was in memory goes with it
        if self.journal.base.is_some() && !lock(&self.journal.queue).is_empty() { let _ = self.journal.flush(); }
    }
}
/// Tells the end of a transaction; one that nobody has ended is over with its connection.
pub(crate) struct Watch { journal: Arc<Journal>, tx: Arc<str>, who: Arc<Who>, open: bool }
impl Watch {
    pub(crate) fn tell(&mut self, how: End, count: u32) {
        if !matches!(how, End::Back(_)) {
            self.open = false;
            self.journal.say(Level::Information, self.who.clone(), said(if how == End::Kept { "_$Transaction$_.Commit" } else { "_$Transaction$_.Rollback" }), Some((self.tx.clone(), count)));
        }
        self.journal.push(Op::End(self.tx.clone(), how));
    }
}
impl Drop for Watch { fn drop(&mut self) { if self.open { self.tell(End::Gone, u32::MAX >> 1) } } }
fn said(event: &'static str) -> Said { Said { event: event.into(), ..Default::default() } }
/// Somebody has entered the base, or has not. The password is nowhere here.
pub(crate) fn entry(j: &Arc<Journal>, name: &str, id: Option<[u8; 16]>) { entry_by(j, name, id, String::new()) }
/// `comment`: how, when it was not with a password.
pub(crate) fn entry_by(j: &Arc<Journal>, name: &str, id: Option<[u8; 16]>, comment: String) {
    let who = Arc::new(Who { user: id.unwrap_or_default(), name: name.trim().into(), computer: crate::sessions::computer(), app: "1CV8C", session: 0 });
    let what = if id.is_some() { said("_$Session$_.Authentication") } else { Said { text: name.trim().into(), ..said("_$Session$_.AuthenticationError") } };
    let what = Said { comment, ..what };
    j.say(if id.is_some() { Level::Information } else { Level::Error }, who, what, None);
}
impl Interp {
    fn journal_who(&self) -> Arc<Who> {
        let session = self.seat_number();
        let u = self.access.user.borrow();
        let user = u.as_ref().map_or([0; 16], |u| u.id);
        let mut w = self.journal.who.borrow_mut();
        match &*w {
            Some(w) if w.session == session && w.user == user => w.clone(),
            _ => w.insert(Arc::new(Who { user, name: u.as_ref().map(|u| u.name.clone()).unwrap_or_default(), computer: crate::sessions::computer(), app: self.jobs.app(), session })).clone(),
        }
    }
    /// The session is open. It is written with the first event, or when others see the session: only then its number is known.
    pub(crate) fn journal_opened(&self) { self.journal.start.set(Some(value::now())) }
    /// A helper of another session: that it comes and goes is nobody's concern.
    pub(crate) fn journal_hush(&self) { self.journal.start.set(None) }
    pub(crate) fn journal_start(&self) {
        let Some(t) = self.journal.start.take() else { return };
        self.journal.on.set(true);
        self.journal.journal.push(Op::Say(Box::new(Event { date: t, level: Level::Information, who: self.journal_who(), said: said("_$Session$_.Start"), tx: None })));
    }
    /// `with`: the event belongs to the transaction that is open.
    pub(crate) fn journal_say(&self, level: Level, what: Said, with: bool) {
        self.journal_start();
        let (j, who) = (&self.journal.journal, self.journal_who());
        let tx = (with && self.db.in_tx()).then(|| {
            let mut w = self.db.watch.borrow_mut();
            let w = w.get_or_insert_with(|| {
                let mut n = [0; 4];
                let _ = crate::db::random(&mut n);
                let tx: Arc<str> = format!("{} ({})", value::date_text(value::now(), "dd.MM.yyyy HH:mm:ss"), u32::from_le_bytes(n)).into();
                j.say(Level::Information, who.clone(), said("_$Transaction$_.Begin"), Some((tx.clone(), 0)));
                self.db.told.set(1);
                Watch { journal: j.clone(), tx, who: who.clone(), open: true }
            });
            let n = self.db.told.get();
            self.db.told.set(n + 1);
            (w.tx.clone(), n)
        });
        j.say(level, who, what, tx);
    }
    pub(crate) fn journal_note(&self, event: &'static str, text: String, comment: String) { self.journal_say(Level::Information, Said { event: event.into(), text, comment, ..Default::default() }, false) }
    /// An object is written: inside the transaction that has done it.
    pub(crate) fn journal_data(&self, d: &Data, event: &'static str) {
        let m = self.meta(d.meta);
        let stored = m.kind.stored();
        // as `Interp::name_of` says it, without a query and copies of the fields
        let f = d.fields.borrow();
        let g = |n: &str| m.field(n).and_then(|k| f.get(k)).map(Value::text).unwrap_or_default();
        let title = if !stored { String::new() } else if matches!(m.kind, Kind::Document | Kind::Process) { crate::langs::document(self.cfg.tongue(), if m.synonym.is_empty() { &m.name } else { &m.synonym }, &g("номер"), &g("дата")) } else { g(if m.by_code { "код" } else { "наименование" }) };
        let data = if stored { crate::db::ref_blob(&self.cfg, d.meta, &d.id.get()) } else { vec![] };
        self.journal_say(Level::Information, Said { event: event.into(), meta: format!("{}.{}", m.kind.ru(), m.name), data, text: title, ..Default::default() }, true)
    }
    pub(crate) fn journal_meta(&self, meta: usize, event: &'static str) { let m = self.meta(meta); self.journal_say(Level::Information, Said { event: event.into(), meta: format!("{}.{}", m.kind.ru(), m.name), ..Default::default() }, true) }
    /// Nobody has caught an error of a module.
    pub(crate) fn journal_fault(&self, x: &crate::interp::Exc) {
        // a job says it by itself; work that a person has stopped is not an error
        if self.jobs.me.is_some() || crate::db::stopped(&x.text) { return }
        self.journal_say(Level::Error, Said { event: "_$PerformError$_".into(), comment: x.full(), ..Default::default() }, false)
    }
    pub(crate) fn journal_denied(&self, right: &str, meta: usize) { let m = self.meta(meta); self.journal_say(Level::Error, Said { event: "_$Access$_.AccessDenied".into(), meta: format!("{}.{}", m.kind.ru(), m.name), text: right.into(), ..Default::default() }, false) }
}

// ---- reading, for a window and for modules
/// What to show; an empty list, an empty text or `None`: any. `to` belongs to the period. Texts are looked for inside, with any letters, big or small.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub from: Option<i64>, pub to: Option<i64>, pub levels: Vec<Level>, pub events: Vec<String>, /** Ids; zeros: no user. */ pub users: Vec<[u8; 16]>, /** Names, besides the ids. */ pub names: Vec<String>, pub computers: Vec<String>, pub apps: Vec<String>, pub sessions: Vec<i64>,
    /// Full names: `Справочник.Товары`.
    pub metadata: Vec<String>, /** `event_bytes` of a value. */ pub data: Option<Vec<u8>>, pub data_text: String, pub comment: String, pub statuses: Vec<Status>, pub transaction: String,
    /// Looked for both in what the data are called and in the comment.
    pub text: String, /** What went wrong: errors, warnings, changes of data that were taken back. */ pub faults: bool, /** Events that are not shown. */ pub without: Vec<String>,
}
/// One event. `data` is read by `event_data`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: i64, pub date: i64, pub level: Level, pub event: String, pub user: [u8; 16], pub user_name: String, pub computer: String, pub app: String, pub session: i64, pub metadata: String, pub data: Vec<u8>, pub data_text: String, pub comment: String, pub transaction: String, pub status: Status,
}
impl Entry {
    /// Where the next page begins.
    pub fn place(&self) -> (i64, i64) { (self.date, self.id) }
}
/// Only what comes after a place: `up`, to the newer ones.
fn beyond(w: &mut String, p: &mut Vec<Sql>, at: Option<(i64, i64)>, up: bool) {
    let Some((d, id)) = at else { return };
    let s = if up { '>' } else { '<' };
    p.extend([Sql::Int(d), Sql::Int(id)]);
    let n = p.len();
    // the first condition lets the index of dates be used
    *w += &format!(" AND \"Дата\" {s}= ?{} AND (\"Дата\" {s} ?{} OR \"Ид\" {s} ?{n})", n - 1, n - 1);
}
impl Interp {
    /// `Администрирование` or `ЖурналРегистрации`.
    pub fn may_see_events(&self) -> bool { self.administers() || self.can_named("eventlog", "configuration.") }
    fn journal_right(&self) -> Res<()> { if self.may_see_events() { Ok(()) } else { Err(format!("{DENIED} Журнал регистрации").into()) } }
    /// The newest first, `limit` of them; the next page is `before` the place of the last one.
    pub fn events(&self, f: &Filter, before: Option<(i64, i64)>, limit: usize) -> Res<Vec<Entry>> {
        self.journal_right()?;
        self.journal_start();
        let (mut w, mut p) = self.journal_where(f)?;
        beyond(&mut w, &mut p, before, false);
        self.event_rows(&w, &p, false, limit)
    }
    /// The same, but no more than `most` events are looked through at once: a window does not stand still while a rare word is looked for in a long journal.
    /// Gives where to go on from, `None`: that was all.
    pub fn events_some(&self, f: &Filter, before: Option<(i64, i64)>, limit: usize, most: usize) -> Res<(Vec<Entry>, Option<(i64, i64)>)> {
        self.journal_right()?;
        self.journal_start();
        // the place of the last event of this step is found by the index alone
        // a bound that a nearer one has made idle goes away: the database takes one of the two for its index, maybe the farther
        let to = if before.is_some() { None } else { f.to };
        let (mut w, mut p) = self.journal_where(&Filter { from: f.from, to, ..Default::default() })?;
        beyond(&mut w, &mut p, before, false);
        let end = self.journal.journal.with(|c| c.rows(&format!("SELECT \"Дата\", \"Ид\" FROM \"{TABLE}\" WHERE {w} ORDER BY \"Дата\" DESC, \"Ид\" DESC LIMIT 1 OFFSET {}", most.max(1) - 1), &p))?;
        let end = end.first().and_then(|r| if let [Sql::Int(d), Sql::Int(id)] = r[..] { Some((d, id)) } else { None });
        let (mut w, mut p) = self.journal_where(&Filter { from: if end.is_some() { None } else { f.from }, to, ..f.clone() })?;
        beyond(&mut w, &mut p, before, false);
        if let Some((d, id)) = end { beyond(&mut w, &mut p, Some((d, id - 1)), true) }
        let v = self.event_rows(&w, &p, false, limit)?;
        let next = if v.len() >= limit { v.last().map(Entry::place) } else { end };
        Ok((v, next))
    }
    /// The oldest first, those `after` a place.
    pub(crate) fn events_up(&self, f: &Filter, after: Option<(i64, i64)>, limit: usize) -> Res<Vec<Entry>> {
        self.journal_right()?;
        let (mut w, mut p) = self.journal_where(&Filter { from: if after.is_some() { None } else { f.from }, ..f.clone() })?;
        beyond(&mut w, &mut p, after, true);
        self.event_rows(&w, &p, true, limit)
    }
    fn event_rows(&self, w: &str, p: &[Sql], up: bool, limit: usize) -> Res<Vec<Entry>> {
        let way = if up { "" } else { " DESC" };
        let cols = ["Ид", "Дата", "Уровень", "Событие", "Пользователь", "ИмяПользователя", "Компьютер", "Приложение", "Сеанс", "Метаданные", "Данные", "ПредставлениеДанных", "Комментарий", "Транзакция", "Статус"].map(|c| format!("\"{c}\"")).join(",");
        let rows = self.journal.journal.with(|c| c.rows(&format!("SELECT {cols} FROM \"{TABLE}\" WHERE {w} ORDER BY \"Дата\"{way}, \"Ид\"{way} LIMIT {limit}"), p))?;
        Ok(rows.into_iter().map(|r| {
            let mut r = r.into_iter();
            let mut next = || r.next().unwrap_or(Sql::Null);
            fn int(v: Sql) -> i64 { if let Sql::Int(n) = v { n } else { 0 } }
            fn text(v: Sql) -> String { if let Sql::Text(t) = v { t } else { String::new() } }
            fn blob(v: Sql) -> Vec<u8> { if let Sql::Blob(b) = v { b } else { vec![] } }
            Entry {
                id: int(next()), date: int(next()), level: Level::ALL[int(next()).clamp(0, 3) as usize], event: text(next()), user: blob(next()).try_into().unwrap_or_default(), user_name: text(next()), computer: text(next()), app: text(next()), session: int(next()),
                metadata: text(next()), data: blob(next()), data_text: text(next()), comment: text(next()), transaction: text(next()), status: Status::ALL[int(next()).clamp(0, 3) as usize],
            }
        }).collect())
    }
    /// The value an event is about; `Неопределено` for one the configuration knows no more.
    pub fn event_data(&self, e: &Entry) -> Value {
        if e.data.len() == 32 { return crate::db::from_sql(&self.cfg, &Sql::Blob(e.data.clone()), &crate::meta::Ty { any: true, ..Default::default() }).unwrap_or(Value::Undefined) }
        self.store_value(&e.data).unwrap_or(Value::Undefined)
    }
    /// The bytes of a value; a reference is always 32 of them, so that it may be looked for.
    pub fn event_bytes(&self, v: &Value) -> Vec<u8> {
        match v {
            Value::Undefined => vec![],
            Value::Ref(m, id) => crate::db::ref_blob(&self.cfg, *m, id),
            Value::Obj(o) if matches!(&**o, Obj::Data(d) if self.meta(d.meta).kind.stored()) => if let Obj::Data(d) = &**o { crate::db::ref_blob(&self.cfg, d.meta, &d.id.get()) } else { vec![] },
            v => { let mut b = self.store_new(v, false).unwrap_or_default(); if b.len() == 32 { b.push(0) } b }
        }
    }
    fn journal_where(&self, f: &Filter) -> Res<(String, Vec<Sql>)> {
        let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
        // the columns of PostgreSQL are in the order of bytes, where only Latin letters have two cases
        let has = |c: &str, n: usize| if self.db.is_pg() { format!("strpos(lower(\"{c}\" COLLATE \"und-x-icu\"), ?{n}) > 0") } else { format!("instr(lower(\"{c}\"), ?{n}) > 0") };
        let mut any = |w: &mut Vec<String>, col: &str, v: Vec<Sql>| { if !v.is_empty() { let q: Vec<String> = v.into_iter().map(|x| { p.push(x); format!("?{}", p.len()) }).collect(); w.push(format!("\"{col}\" IN ({})", q.join(","))) } };
        let text = |v: &[String]| v.iter().map(|s| Sql::Text(s.clone())).collect::<Vec<_>>();
        any(&mut w, "Уровень", f.levels.iter().map(|x| Sql::Int(*x as i64)).collect());
        any(&mut w, "Событие", text(&f.events));
        any(&mut w, "Компьютер", text(&f.computers));
        any(&mut w, "Приложение", text(&f.apps));
        any(&mut w, "Метаданные", text(&f.metadata));
        any(&mut w, "Сеанс", f.sessions.iter().map(|x| Sql::Int(*x)).collect());
        any(&mut w, "Статус", f.statuses.iter().map(|x| Sql::Int(*x as i64)).collect());
        if !f.transaction.is_empty() { any(&mut w, "Транзакция", vec![Sql::Text(f.transaction.clone())]) }
        if let Some(v) = &f.data { any(&mut w, "Данные", vec![Sql::Blob(v.clone())]) }
        // a user by his id or by his name
        let mut either = vec![];
        any(&mut either, "Пользователь", f.users.iter().map(|x| Sql::Blob(x.to_vec())).collect());
        any(&mut either, "ИмяПользователя", text(&f.names));
        if !either.is_empty() { w.push(format!("({})", either.join(" OR "))) }
        for e in &f.without { p.push(Sql::Text(e.clone())); w.push(format!("\"Событие\" <> ?{}", p.len())) }
        for (sign, d) in [(">=", f.from), ("<=", f.to)] { if let Some(d) = d { p.push(Sql::Int(d)); w.push(format!("\"Дата\" {sign} ?{}", p.len())) } }
        for (c, t) in [("ПредставлениеДанных", &f.data_text), ("Комментарий", &f.comment)] {
            if t.is_empty() { continue }
            p.push(Sql::Text(t.to_lowercase()));
            w.push(has(c, p.len()));
        }
        if !f.text.is_empty() {
            p.push(Sql::Text(f.text.to_lowercase()));
            w.push(format!("({} OR {})", has("ПредставлениеДанных", p.len()), has("Комментарий", p.len())));
        }
        if f.faults { w.push(format!("(\"Уровень\" <= {} OR \"Статус\" = {} AND \"Событие\" IN ({}))", Level::Warning as i64, Status::RolledBack as i64, ["New", "Update", "Delete", "Post", "Unpost"].map(|e| format!("'_$Data$_.{e}'")).join(","))) }
        Ok((w.join(" AND "), p))
    }
    /// What there is to choose from in a column of the table, with how it is shown: `Событие`, `ИмяПользователя`…
    pub(crate) fn event_values(&self, cols: &str, f: &Filter) -> Res<Vec<Vec<Sql>>> {
        self.journal_right()?;
        self.journal_start();
        let (w, p) = self.journal_where(f)?;
        Ok(self.journal.journal.with(|c| c.rows(&format!("SELECT DISTINCT {cols} FROM \"{TABLE}\" WHERE {w} ORDER BY 1"), &p))?)
    }
    /// Names of the events there are, for a filter of a window.
    pub fn events_known(&self) -> Res<Vec<String>> { Ok(self.event_values("\"Событие\"", &Filter::default())?.into_iter().filter_map(|r| if let Some(Sql::Text(s)) = r.into_iter().next() { Some(s) } else { None }).collect()) }
    /// Users of the journal, those who are gone too: ids and names.
    pub fn events_users(&self) -> Res<Vec<([u8; 16], String)>> { Ok(self.event_values("\"ИмяПользователя\", \"Пользователь\"", &Filter::default())?.into_iter().filter_map(|r| if let [Sql::Text(n), Sql::Blob(b)] = &r[..] { Some((b[..].try_into().ok()?, n.clone())) } else { None }).collect()) }
    /// Takes away the events up to a time, that one too; `None`: all. Only an administrator, and that it was done is an event itself.
    pub fn clear_events(&self, to: Option<i64>) -> Res<u64> {
        self.admin()?;
        self.journal_start();
        let n = self.journal.journal.with(|c| { let n = c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Дата\" <= ?1"), &[Sql::Int(to.unwrap_or(i64::MAX))])?; if !c.is_pg() && n > 10_000 { let _ = c.batch("VACUUM"); } Ok(n) })?;
        self.journal_note("_$InfoBase$_.EventLogReduce", String::new(), to.map_or(String::new(), |t| value::date_text(t, "dd.MM.yyyy HH:mm:ss")));
        Ok(n)
    }
    pub(crate) fn event_rules(&self) -> Res<Rules> { Ok(self.journal.journal.with(Rules::read)?) }
    pub(crate) fn event_rule(&self, key: &str, on: bool, more: Vec<u8>) -> Res<()> {
        self.admin()?;
        self.journal.journal.with(|c| c.run(&format!("INSERT INTO \"{RULES}\"(\"Ключ\", \"Вкл\", \"Прочее\") VALUES(?1, ?2, ?3) ON CONFLICT(\"Ключ\") DO UPDATE SET \"Вкл\" = excluded.\"Вкл\", \"Прочее\" = excluded.\"Прочее\""), &[Sql::Text(key.into()), Sql::Int(on as i64), Sql::Blob(more)]))?;
        self.journal_note("_$InfoBase$_.EventLogSettingsUpdate", key.into(), String::new());
        Ok(())
    }
}
