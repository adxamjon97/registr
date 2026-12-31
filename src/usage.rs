//! What people use, counted: which form, list or report is opened, what is done with its columns, filters and commands. Sums of a day, in a table of the base and nowhere else.
//! Until an administrator turns it on (`registr usage … on`) nothing is counted and there is no table. A user may refuse for himself, see his counts and wipe them.
//! Only names from the configuration are written, never a value of a field, what was typed or what a module has called something: see `Place` and `Part`.
//! A filter that is offered to stay needs its value: that one lies among the settings of the user himself, see `feed/habit.rs`.
//! Whoever counts only adds to a sum in memory; a thread of its own writes the sums once a minute by its own connection. A fault here is nobody's fault: the counts wait or are lost, the work goes on.
//! From the counts and from the data simple rules make suggestions: `Interp::suggest`. Nothing is ever applied by itself.
use crate::db::{Db, Sql, R};
use crate::form::form;
use crate::interp::{struct_put, Interp, Res};
use crate::meta::{Field, Kind, Role};
use crate::objects::Obj;
use crate::value::{self, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::hash::BuildHasher;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

const TABLE: &str = "_Использование";
/// The note about the whole base, and the kind of the rows of users in the table of settings.
const NOTE: &str = "Использование";
const PAUSE: Duration = Duration::from_secs(60);
/// So many different sums wait in memory at most.
const LONG: usize = 10_000;
/// A form closed sooner than this was opened by mistake, or was not what was wanted.
const QUICK: Duration = Duration::from_secs(3);
/// Older days are dropped.
pub const DAYS: i64 = 90;
/// Sums of fewer people than this are not shown: they would tell of one person.
pub const PEOPLE: i64 = 5;

// ---- the rules: first guesses, to be tuned by what people answer
/// Opened on `.1` days of the last `.0`.
const FAVOURITE: (i64, i64) = (14, 8);
/// The same filter so many times in a row, not longer than so many days ago.
const FILTER: (i64, u32) = (14, 5);
/// Pressed in the menu `.1` times in `.0` days.
const COMMAND: (i64, i64) = (7, 5);
/// The same value in `.1` of the last `.0` documents of the user.
const VALUE: (usize, usize) = (20, 18);
/// Empty in all of so many last documents.
const UNFILLED: usize = 50;
/// Days a column was not touched, days its list was opened on, rows that are looked at, and how many of a hundred are empty.
const COLUMN: (i64, i64, usize, usize) = (30, 5, 100, 80);
/// So many days a suggestion that was declined is not made again.
const REST: i64 = 30;
/// How many of the most used documents and lists are looked into.
const LOOKED: usize = 5;

/// What is counted.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Event { Open, /** Closed within three seconds. */ Quick, Filter, /** The same filter for the fifth time in a row. */ Same, Sort, Width, Hide, /** A command from «Ещё». */ More }
impl Event {
    pub const ALL: [Event; 8] = [Event::Open, Event::Quick, Event::Filter, Event::Same, Event::Sort, Event::Width, Event::Hide, Event::More];
    pub fn name(self) -> &'static str { ["Открытие", "ЗакрытоСразу", "Отбор", "ТотЖеОтбор", "Сортировка", "Ширина", "Скрытие", "Еще"][self as usize] }
}
/// Where. `Card`: the form that is made from the metadata.
#[derive(Clone, Copy)]
pub enum Place<'a> { List(usize), Report(usize), Card(usize), Form(&'a Rc<Obj>) }
/// The element. What is not in the configuration has no name here and is not counted.
#[derive(Clone, Copy)]
pub enum Part<'a> { None, Field(&'a str), /** The number of an element of the form. */ Item(usize), /** A command of the configuration, a number in `Config::actions`. */ Act(usize), /** Something new on the basis of this one. */ Make(usize), /** A command of the platform. */ Standard(&'static str) }
/// One sum. `who`: the name of the user when it is asked for; `days`: on how many days; `people`: how many users.
#[derive(Clone, Debug, PartialEq)]
pub struct Sum { pub kind: String, pub place: String, pub element: String, pub event: String, pub count: i64, pub days: i64, pub people: i64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What { /** Put the list or the report among the favourites. */ Favourite, /** Bring the command out of «Ещё». */ Command, /** Keep the filter. */ Filter, /** Fill the field by itself. */ Value, /** Hide the columns. */ Columns, /** Put the fields nobody fills together. */ Unfilled }
const WHATS: [What; 6] = [What::Favourite, What::Command, What::Filter, What::Value, What::Columns, What::Unfilled];
/// `have` of `of`: 8 of 14 days, 18 of 20 documents. `value`: the usual value, taken from the documents now; it is nowhere in the counts.
#[derive(Clone, Debug)]
pub struct Suggestion { pub what: What, /** `Список`, `Отчет`, `Форма` */ pub kind: String, pub place: String, pub elements: Vec<String>, pub have: usize, pub of: usize, pub value: Option<Value> }
impl Suggestion { fn key(&self) -> String { let e = if matches!(self.what, What::Columns | What::Unfilled) { "" } else { self.elements.first().map_or("", |e| e) }; format!("{:?}|{}|{}|{e}", self.what, self.kind, self.place) } }
/// `No`: not now, it may be asked again in a month. `Never`: do not ask about this any more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer { Yes, No, Never }

// ---- the sums that wait
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key { who: String, day: i64, kind: &'static str, place: String, element: String, event: Event }
/// One for all sessions of a base in this program.
struct Hub { base: String, queue: Mutex<BTreeMap<Key, i64>>, store: Mutex<()>, busy: AtomicBool }
static ALL: Mutex<Vec<(String, Weak<Hub>)>> = Mutex::new(vec![]);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
fn today() -> i64 { value::now().div_euclid(86400) }
fn is_on(c: &Db) -> R<bool> { Ok(crate::settings::note(c, NOTE)?.is_some_and(|t| t == "on")) }
fn there(c: &Db) -> R<bool> { Ok(!crate::db::columns(c, TABLE)?.is_empty()) }
fn tidy(c: &Db) -> R<()> { c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"День\" <= ?1"), &[Sql::Int(today() - DAYS)]).map(|_| ()) }
/// A user who is gone leaves no counts behind.
pub(crate) fn forget(c: &Db, who: &str) -> R<()> { if there(c)? { c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Кто\" = ?1"), &[Sql::Text(who.into())])?; } Ok(()) }
fn text(v: &Sql) -> String { if let Sql::Text(t) = v { t.clone() } else { String::new() } }
fn int(v: &Sql) -> i64 { if let Sql::Int(n) = v { *n } else { 0 } }

impl Hub {
    fn of(base: &str) -> Arc<Hub> {
        let mut l = lock(&ALL);
        l.retain(|x| x.1.strong_count() > 0);
        if let Some(h) = l.iter().find(|x| x.0 == base).and_then(|x| x.1.upgrade()) { return h }
        let h = Arc::new(Hub { base: base.into(), queue: Default::default(), store: Default::default(), busy: AtomicBool::new(false) });
        l.push((base.into(), Arc::downgrade(&h)));
        h
    }
    fn add(self: &Arc<Hub>, k: Key) {
        { let mut q = lock(&self.queue); if q.len() >= LONG && !q.contains_key(&k) { return } *q.entry(k).or_default() += 1; }
        if self.busy.swap(true, SeqCst) { return }
        let me = Arc::downgrade(self);
        let go = move || loop {
            std::thread::sleep(PAUSE);
            let Some(h) = me.upgrade() else { return };
            let _ = h.flush(5000);
            if !lock(&h.queue).is_empty() { continue }
            h.busy.store(false, SeqCst);
            // something may have come after the last look
            if lock(&h.queue).is_empty() || h.busy.swap(true, SeqCst) { return }
        };
        if std::thread::Builder::new().name("usage".into()).spawn(go).is_err() { self.busy.store(false, SeqCst) }
    }
    /// Writes what waits; what could not be written waits on.
    fn flush(&self, patience: u32) -> R<()> {
        let _one = lock(&self.store);
        let all = std::mem::take(&mut *lock(&self.queue));
        if all.is_empty() { return Ok(()) }
        let r = self.write(&all, patience);
        if r.is_err() { let mut q = lock(&self.queue); for (k, n) in all { if q.len() < LONG { *q.entry(k).or_default() += n } } }
        r
    }
    fn write(&self, all: &BTreeMap<Key, i64>, patience: u32) -> R<()> {
        // the file may be gone already: a new one is not made
        if !self.base.contains("://") && !std::path::Path::new(&self.base).is_file() { return Ok(()) }
        let c = Db::open(&self.base)?;
        c.wait(patience)?;
        // it may have been turned off, or a user may have refused, by another program
        if !is_on(&c)? { return Ok(()) }
        let refused = kept(&c, None, "отказ")?;
        c.atomic(|| {
            c.lock(TABLE)?;
            if !there(&c)? {
                let t = if c.is_pg() { "text COLLATE \"C\"" } else { "TEXT" };
                c.batch(&format!("CREATE TABLE \"{TABLE}\"(\"Кто\" {t} NOT NULL, \"День\" BIGINT NOT NULL, \"Вид\" {t} NOT NULL, \"Место\" {t} NOT NULL, \"Элемент\" {t} NOT NULL, \"Событие\" {t} NOT NULL, \"Число\" BIGINT NOT NULL, PRIMARY KEY(\"Кто\", \"День\", \"Вид\", \"Место\", \"Элемент\", \"Событие\"))"))?;
            }
            for (k, n) in all.iter().filter(|x| !refused.iter().any(|r| r.0 == x.0.who)) {
                c.run(&format!("INSERT INTO \"{TABLE}\"(\"Кто\", \"День\", \"Вид\", \"Место\", \"Элемент\", \"Событие\", \"Число\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(\"Кто\", \"День\", \"Вид\", \"Место\", \"Элемент\", \"Событие\") DO UPDATE SET \"Число\" = \"{TABLE}\".\"Число\" + excluded.\"Число\""),
                    &[Sql::Text(k.who.clone()), Sql::Int(k.day), Sql::Text(k.kind.into()), Sql::Text(k.place.clone()), Sql::Text(k.element.clone()), Sql::Text(k.event.name().into()), Sql::Int(*n)])?;
            }
            tidy(&c)
        })
    }
}

// ---- what is kept of a user: his refusal, his answers, the last suggestion
const KEPT: &str = "_Настройки";
/// The owner, the key and the text of each row.
fn kept(c: &Db, who: Option<&str>, what: &str) -> R<Vec<(String, String, String)>> {
    let (w, mut p) = (if who.is_some() { " AND \"Кто\" = ?3" } else { "" }, vec![Sql::Text(NOTE.into()), Sql::Text(what.into())]);
    p.extend(who.map(|w| Sql::Text(w.into())));
    Ok(c.rows(&format!("SELECT \"Кто\", \"Ключ\", \"Представление\" FROM \"{KEPT}\" WHERE \"Вид\" = ?1 AND \"Объект\" = ?2{w}"), &p)?.iter().map(|r| (text(&r[0]), text(&r[1]), text(&r[2]))).collect())
}
fn keep(c: &Db, who: &str, what: &str, key: &str, t: &str) -> R<()> {
    c.run(&format!("INSERT INTO \"{KEPT}\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?6) ON CONFLICT(\"Вид\", \"Кто\", \"Объект\", \"Ключ\") DO UPDATE SET \"Представление\" = excluded.\"Представление\""),
        &[Sql::Text(NOTE.into()), Sql::Text(who.into()), Sql::Text(what.into()), Sql::Text(key.into()), Sql::Text(t.into()), Sql::Blob(vec![])]).map(|_| ())
}

/// What a session has for it. `runs`: how many times in a row the same filter was set; the value itself is not here, only a number that means nothing in another session.
#[derive(Default)]
pub(crate) struct Here { hub: Option<Arc<Hub>>, /** Whether this user is counted, and when it was asked. */ on: RefCell<Option<(Instant, String, bool)>>, runs: RefCell<HashMap<(String, String), (u64, u32)>>, salt: std::hash::RandomState, forms: RefCell<HashMap<String, Instant>>, card: Cell<Option<(usize, Instant)>> }
impl Here { pub(crate) fn new(base: Option<&str>) -> Here { let mut h = Here::default(); h.hub = base.map(Hub::of); h } }
/// The program may end right now; it does not wait for others long.
impl Drop for Here { fn drop(&mut self) { if let Some(h) = &self.hub { if !lock(&h.queue).is_empty() { let _ = h.flush(300); } } } }

impl Interp {
    fn here(&self, m: usize) -> Option<String> { let o = self.cfg.objects.get(m)?; o.outer.is_none().then(|| format!("{}.{}", o.kind.ru(), o.name)) }
    fn place_name(&self, p: Place) -> Option<(&'static str, String)> {
        Some(match p {
            Place::List(m) => ("Список", self.here(m)?), Place::Report(m) => ("Отчет", self.here(m)?), Place::Card(m) => ("Форма", self.here(m)?),
            Place::Form(f) => { let d = &form(f).def; let last = d.name.rsplit('.').next()?; ("Форма", match d.meta { Some(m) => format!("{}.Форма.{last}", self.here(m)?), None => format!("ОбщаяФорма.{last}") }) }
        })
    }
    fn part_name(&self, p: Place, e: Part) -> Option<String> {
        Some(match e {
            Part::None => String::new(),
            Part::Field(n) => { let (Place::List(m) | Place::Report(m) | Place::Card(m)) = p else { return None }; let n = n.to_lowercase(); self.cfg.objects.get(m)?.fields.iter().find(|f| f.low == n)?.name.clone() }
            // an element that a module has added may be called after a value
            Part::Item(k) => { let Place::Form(f) = p else { return None }; let f = form(f); let low = f.items.borrow().get(k)?.low.clone(); f.def.items.iter().find(|x| x.low == low)?.name.clone() }
            Part::Act(k) => format!(">{}", self.cfg.actions.get(k)?.path),
            Part::Make(m) => format!("+{}", self.here(m)?),
            Part::Standard(c) => c.into(),
        })
    }
    /// Whether this user is counted now. Asked of the base once a minute, never inside of a transaction.
    pub(crate) fn counted(&self) -> bool {
        if self.usage.hub.is_none() || self.db.still.get() || self.db.dry.get() { return false }
        let who = self.owner();
        if let Some((at, w, on)) = &*self.usage.on.borrow() { if *w == who && (at.elapsed() < PAUSE || self.db.alone()) { return *on } }
        if self.db.alone() { return false }
        let on = is_on(&self.db).unwrap_or(false) && kept(&self.db, Some(&who), "отказ").is_ok_and(|v| v.is_empty());
        *self.usage.on.borrow_mut() = Some((Instant::now(), who, on));
        on
    }
    /// Counts one more. Only memory is touched; what the configuration does not know is left out.
    pub fn used(&self, p: Place, e: Part, event: Event) {
        if !self.counted() { return }
        let (Some(h), Some((kind, place)), Some(element)) = (&self.usage.hub, self.place_name(p), self.part_name(p, e)) else { return };
        h.add(Key { who: self.owner(), day: today(), kind, place, element, event })
    }
    /// A filter by a value was set. The value is only compared with the one before it, in this session.
    pub fn used_filter(&self, p: Place, e: Part, v: &Value) {
        if !self.counted() { return }
        let (Some((_, place)), Some(element)) = (self.place_name(p), self.part_name(p, e)) else { return };
        self.used(p, e, Event::Filter);
        let n = self.usage.salt.hash_one(self.event_bytes(v));
        let full = { let mut r = self.usage.runs.borrow_mut(); let r = r.entry((place, element)).or_default(); *r = if r.0 == n { (n, r.1 + 1) } else { (n, 1) }; if r.1 == FILTER.1 { r.1 = 0; true } else { false } };
        if full { self.used(p, e, Event::Same) }
    }
    /// The same in a list on a form: the column that shows the field is the element.
    pub fn used_form_filter(&self, f: &Rc<Obj>, field: &str, v: &Value) {
        let tail = format!(".{}", field.to_lowercase());
        let k = form(f).items.borrow().iter().position(|x| x.path.to_lowercase().ends_with(&tail));
        if let Some(k) = k { self.used_filter(Place::Form(f), Part::Item(k), v) }
    }
    /// A form of the configuration is on the screen, or has gone from it.
    pub fn used_form(&self, f: &Rc<Obj>, open: bool) {
        if !self.counted() { return }
        let mut t = self.usage.forms.borrow_mut();
        if open { t.insert(form(f).id.clone(), Instant::now()); self.used(Place::Form(f), Part::None, Event::Open) }
        else if t.remove(&form(f).id).is_some_and(|x| x.elapsed() < QUICK) { self.used(Place::Form(f), Part::None, Event::Quick) }
    }
    /// The page changes: to a form made from the metadata of this object, or to something else.
    pub fn used_card(&self, m: Option<usize>) {
        if !self.counted() { return }
        if let Some((m, at)) = self.usage.card.replace(m.map(|m| (m, Instant::now()))) { if at.elapsed() < QUICK { self.used(Place::Card(m), Part::None, Event::Quick) } }
        if let Some(m) = m { self.used(Place::Card(m), Part::None, Event::Open) }
    }
    /// Writes what waits now.
    pub fn flush_usage(&self) -> Res<()> { if let Some(h) = &self.usage.hub { h.flush(5000)? } Ok(()) }

    // ---- who is counted
    pub fn usage_on(&self) -> Res<bool> { Ok(is_on(&self.db)?) }
    /// For the whole base, by an administrator. What was counted before stays until it is old.
    pub fn set_usage(&self, on: bool) -> Res<()> {
        self.admin()?;
        if self.usage.hub.is_none() { return Err("База в памяти: использование не считается".into()) }
        crate::settings::put_note(&self.db, NOTE, if on { "on" } else { "off" })?;
        *self.usage.on.borrow_mut() = None;
        self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), format!("Учет использования: {}", if on { "включен" } else { "выключен" }));
        Ok(())
    }
    pub fn usage_refused(&self) -> Res<bool> { Ok(!kept(&self.db, Some(&self.owner()), "отказ")?.is_empty()) }
    /// The user does not want to be counted, or lets it again. No suggestions are made to him either.
    pub fn refuse_usage(&self, on: bool) -> Res<()> {
        let who = self.owner();
        if on { keep(&self.db, &who, "отказ", "", "")? } else { self.db.run(&format!("DELETE FROM \"{KEPT}\" WHERE \"Вид\" = ?1 AND \"Кто\" = ?2 AND \"Объект\" = 'отказ'"), &[Sql::Text(NOTE.into()), Sql::Text(who.clone())])?; }
        if on { self.unqueue(&who); self.forget_habits()? }
        *self.usage.on.borrow_mut() = None;
        Ok(())
    }
    fn unqueue(&self, who: &str) { if let Some(h) = &self.usage.hub { let _one = lock(&h.store); lock(&h.queue).retain(|k, _| k.who != who) } }
    /// Wipes the counts of the user who works.
    pub fn forget_usage(&self) -> Res<()> { let who = self.owner(); self.unqueue(&who); self.forget_habits()?; Ok(forget(&self.db, &who)?) }

    // ---- what was counted
    fn sums(&self, by: &str, w: &str, p: &[Sql]) -> Res<Vec<Sum>> {
        if !there(&self.db)? { return Ok(vec![]) }
        let mut p = p.to_vec();
        p.push(Sql::Int(today() - DAYS));
        let n = p.len();
        Ok(self.db.rows(&format!("SELECT {by}, \"Вид\", \"Место\", \"Элемент\", \"Событие\", CAST(SUM(\"Число\") AS BIGINT), COUNT(DISTINCT \"День\"), COUNT(DISTINCT \"Кто\") FROM \"{TABLE}\" WHERE {w} AND \"День\" > ?{n} GROUP BY 1, 2, 3, 4, 5 ORDER BY 1, 2, 3, 4, 5"), &p)?.iter()
            .map(|r| Sum { kind: text(&r[1]), place: text(&r[2]), element: text(&r[3]), event: text(&r[4]), count: int(&r[5]), days: int(&r[6]), people: int(&r[7]) }).collect())
    }
    /// The counts of the user who works: nobody needs a right for his own.
    pub fn usage_mine(&self) -> Res<Vec<Sum>> { self.sums("''", "\"Кто\" = ?1", &[Sql::Text(self.owner())]) }
    /// Sums of all users without their names, for an administrator; and how many sums are left out, as fewer than `PEOPLE` have a part in them.
    pub fn usage_all(&self) -> Res<(Vec<Sum>, usize)> {
        self.admin()?;
        let (all, few): (Vec<_>, Vec<_>) = self.sums("''", "1 = 1", &[])?.into_iter().partition(|s| s.people >= PEOPLE);
        Ok((all, few.len()))
    }
    /// `registr usage`: what it prints.
    pub fn usage_by_words(&self, verb: &str) -> Res<String> {
        match verb {
            "on" | "off" => { self.set_usage(verb == "on")?; Ok(if verb == "on" { format!("Учет использования включен: дневные суммы по формам, спискам и отчетам, без значений; хранятся {DAYS} дней") } else { "Учет использования выключен".into() }) }
            "show" => {
                let mut out = format!("Учет использования {}", if self.usage_on()? { "включен" } else { "выключен" });
                let mut few = 0;
                let all = if self.is_admin() && !self.user_name().is_empty() { let (v, n) = self.usage_all()?; few = n; v } else { self.usage_mine()? };
                for s in &all {
                    out += &format!("\n{} {}\t{}\t{}\t{}\tдней {}", s.kind, s.place, s.element, s.event, s.count, s.days);
                    let opens = all.iter().find(|x| s.event == Event::Quick.name() && x.event == Event::Open.name() && (&x.kind, &x.place) == (&s.kind, &s.place));
                    if let Some(o) = opens.filter(|o| o.count > 0) { out += &format!("\t{}% открытий", s.count * 100 / o.count) }
                }
                if few > 0 { out += &format!("\nНе показано: {few}, там меньше {PEOPLE} пользователей") }
                Ok(out)
            }
            _ => Err("usage: on, off или show".into()),
        }
    }

    // ---- suggestions
    /// What may be offered to the user who works: one thing a day at most, the same one until he answers. Empty when he is not counted or when anything goes wrong.
    pub fn suggest(&self) -> Vec<Suggestion> {
        if !self.counted() || self.db.alone() { return vec![] }
        self.suggested().unwrap_or_default().into_iter().collect()
    }
    fn suggested(&self) -> Res<Option<Suggestion>> {
        let (who, day) = (self.owner(), today());
        let (answers, last) = (kept(&self.db, Some(&who), "ответ")?, self.offered_today(&who, day)?);
        let silent = |k: &str| silent(&answers, k, day);
        if last.as_ref().is_some_and(|l| silent(&l.1)) { return Ok(None) }
        for w in WHATS {
            if last.as_ref().is_some_and(|l| !l.1.starts_with(&format!("{w:?}|"))) { continue }
            // a rule that fails does not hide the others
            let Some(s) = self.offers(w, &who, day).unwrap_or_default().into_iter().find(|s| { let k = s.key(); match &last { Some(l) => l.1 == k, None => !silent(&k) } }) else { continue };
            if last.is_none() { self.remember_offer(&who, day, &s.key())? }
            return Ok(Some(s))
        }
        Ok(None)
    }
    /// What was offered today, if anything.
    fn offered_today(&self, who: &str, day: i64) -> Res<Option<(i64, String)>> { Ok(kept(&self.db, Some(who), "предложено")?.pop().and_then(|r| r.2.split_once(' ').and_then(|(d, k)| Some((d.parse::<i64>().ok()?, k.to_string())))).filter(|l| l.0 == day)) }
    fn remember_offer(&self, who: &str, day: i64, key: &str) -> Res<()> { self.db.wait(1000)?; let r = keep(&self.db, who, "предложено", "", &format!("{day} {key}")); self.patience()?; Ok(r?) }
    /// The same rule for one who has found by himself what to offer: whether it may be shown today. Then it is what is offered today.
    pub(crate) fn may_offer(&self, key: &str) -> bool {
        let (who, day) = (self.owner(), today());
        let look = || -> Res<bool> {
            if silent(&kept(&self.db, Some(&who), "ответ")?, key, day) { return Ok(false) }
            match self.offered_today(&who, day)? { Some(l) => Ok(l.1 == key), None => { self.remember_offer(&who, day, key)?; Ok(true) } }
        };
        look().unwrap_or(false)
    }
    pub(crate) fn answer_offer(&self, key: &str, a: Answer) -> Res<()> { Ok(keep(&self.db, &self.owner(), "ответ", key, &format!("{a:?} {}", today()))?) }
    /// What the person has said to a suggestion. Doing what it offers is for the one who has shown it.
    pub fn answer_suggestion(&self, s: &Suggestion, a: Answer) -> Res<()> { self.answer_offer(&s.key(), a) }
    fn offers(&self, w: What, who: &str, day: i64) -> Res<Vec<Suggestion>> {
        let since = |days: i64, event: Event| self.sums("''", "\"Кто\" = ?1 AND \"День\" > ?2 AND \"Событие\" = ?3", &[Sql::Text(who.into()), Sql::Int(day - days), Sql::Text(event.name().into())]);
        let one = |s: Sum, have: usize, of: usize| Suggestion { what: w, kind: s.kind, place: s.place, elements: Some(s.element).filter(|e| !e.is_empty()).into_iter().collect(), have, of, value: None };
        let most = |mut v: Vec<Sum>| { v.sort_by_key(|s| std::cmp::Reverse(s.count)); v };
        // documents by the forms they are opened in
        let papers = || -> Res<Vec<(usize, Sum)>> { Ok(most(since(FAVOURITE.0, Event::Open)?).into_iter().filter(|s| s.kind == "Форма").filter_map(|s| Some((self.object_at(&s.place)?, s))).filter(|x| self.meta(x.0).kind == Kind::Document).take(LOOKED).collect()) };
        let mut out = vec![];
        match w {
            What::Favourite => for s in most(since(FAVOURITE.0, Event::Open)?) { if s.kind != "Форма" && s.days >= FAVOURITE.1 { let d = s.days as usize; out.push(one(s, d, FAVOURITE.0 as usize)) } },
            What::Command => for s in most(since(COMMAND.0, Event::More)?) { if s.count >= COMMAND.1 { let n = s.count as usize; out.push(one(s, n, COMMAND.0 as usize)) } },
            What::Filter => for s in most(since(FILTER.0, Event::Same)?) { let n = FILTER.1 as usize; out.push(one(s, n, n)) },
            What::Value => for (m, s) in papers()? {
                let fields = self.fields_on(m, &s.place, |f| !f.ty.refs.is_empty() && !f.ty.any && f.rule.as_ref().is_none_or(|r| r.fill.is_none()));
                let rows = self.own_rows(m, &fields)?;
                if rows.len() < VALUE.0 { continue }
                for (k, f) in fields.iter().enumerate() {
                    let mut n: HashMap<Vec<u8>, (usize, &Value)> = HashMap::new();
                    for r in rows.iter().filter(|r| !blank(&r[k])) { n.entry(self.event_bytes(&r[k])).or_insert((0, &r[k])).0 += 1 }
                    if let Some((have, v)) = n.into_values().max_by_key(|x| x.0).filter(|x| x.0 >= VALUE.1) { out.push(Suggestion { elements: vec![f.name.clone()], value: Some(v.clone()), ..one(s.clone(), have, VALUE.0) }) }
                }
            },
            What::Unfilled => for (m, s) in papers()? {
                let fields = self.fields_on(m, &s.place, |f| !f.required && !f.ty.boolean);
                let rows = self.last_rows(m, &fields, UNFILLED)?;
                let elements: Vec<String> = fields.iter().enumerate().filter(|(k, _)| rows.iter().all(|r| blank(&r[*k]))).map(|x| x.1.name.clone()).collect();
                if rows.len() == UNFILLED && !elements.is_empty() { out.push(Suggestion { elements, ..one(s, 0, UNFILLED) }) }
            },
            What::Columns => {
                // it was counted long enough to say that nobody has touched them
                let first = self.db.rows(&format!("SELECT MIN(\"День\") FROM \"{TABLE}\" WHERE \"Кто\" = ?1"), &[Sql::Text(who.into())])?;
                if !matches!(first.first().map(|r| &r[..]), Some([Sql::Int(d)]) if *d <= day - COLUMN.0) { return Ok(out) }
                let mut touched = vec![];
                for e in [Event::Filter, Event::Sort, Event::Width, Event::Hide] { touched.extend(since(COLUMN.0, e)?) }
                for s in most(since(COLUMN.0, Event::Open)?).into_iter().filter(|s| s.kind == "Список" && s.days >= COLUMN.1).take(LOOKED) {
                    let Some(m) = self.object_at(&s.place).filter(|m| self.meta(*m).kind.stored()) else { continue };
                    // a list that the configuration draws has columns of its own
                    if self.has_form(&format!("{}.ФормаСписка", s.place)) { continue }
                    let fields: Vec<Field> = self.attributes(m, |f| !f.required).into_iter().filter(|f| !touched.iter().any(|t| (&t.kind, &t.place, &t.element) == (&s.kind, &s.place, &f.name))).collect();
                    let rows = self.last_rows(m, &fields, COLUMN.2)?;
                    if rows.len() < COLUMN.2 { continue }
                    let empty = |k: usize| rows.iter().filter(|r| blank(&r[k])).count();
                    let v: Vec<(String, usize)> = fields.iter().enumerate().map(|(k, f)| (f.name.clone(), empty(k))).filter(|x| x.1 * 100 >= rows.len() * COLUMN.3).collect();
                    if let Some(least) = v.iter().map(|x| x.1).min() { out.push(Suggestion { elements: v.into_iter().map(|x| x.0).collect(), ..one(s, least, COLUMN.2) }) }
                }
            }
        }
        Ok(out)
    }
    /// `Документ.Заказ.Форма.ФормаДокумента`: the number of the object.
    fn object_at(&self, place: &str) -> Option<usize> { let mut p = place.split('.'); let (k, n) = (p.next()?, p.next()?); self.cfg.objects.iter().position(|o| o.kind.ru() == k && o.name == n) }
    /// Attributes that the configuration has added and the user may see.
    fn attributes(&self, m: usize, good: impl Fn(&Field) -> bool) -> Vec<Field> { self.meta(m).fields.iter().filter(|f| f.role != Role::Std && !f.ty.store && good(f) && self.may(false, m, None, Some(f))).cloned().collect() }
    /// Those of them that stand on a form; of a form that was not opened in this session it is not known.
    fn fields_on(&self, m: usize, place: &str, good: impl Fn(&Field) -> bool) -> Vec<Field> {
        let Some(last) = place.split_once(".Форма.").map(|x| x.1) else { return self.attributes(m, good) };
        let forms = self.forms.borrow();
        let Some(d) = forms.values().find(|d| d.meta == Some(m) && d.name.rsplit('.').next() == Some(last)) else { return vec![] };
        let on: Vec<String> = d.items.iter().filter_map(|x| x.path.to_lowercase().strip_prefix("объект.").map(Into::into)).collect();
        self.attributes(m, |f| good(f) && on.contains(&f.low))
    }
    /// Values of fields in the last rows that the user may see; for documents the last by their dates.
    fn last_rows(&self, m: usize, fields: &[Field], n: usize) -> Res<Vec<Vec<Value>>> {
        if fields.is_empty() { return Ok(vec![]) }
        let doc = self.meta(m).kind == Kind::Document;
        let t = format!("ВЫБРАТЬ РАЗРЕШЕННЫЕ ПЕРВЫЕ {n} {} ИЗ {} КАК Т{}", listed(fields), self.here(m).unwrap_or_default(), if doc { " УПОРЯДОЧИТЬ ПО Т.Дата УБЫВ" } else { "" });
        Ok(self.query(&t, &Rc::new(Obj::Struct(Default::default())))?.pop().map(|r| r.rows.clone()).unwrap_or_default())
    }
    /// The same of the last documents that this user has made himself, as the event journal knows.
    fn own_rows(&self, m: usize, fields: &[Field]) -> Res<Vec<Vec<Value>>> {
        let user = self.access.user.borrow().as_ref().map_or([0; 16], |u| u.id);
        let Some(name) = self.here(m).filter(|_| !fields.is_empty()) else { return Ok(vec![]) };
        let f = crate::journal::Filter { from: Some(value::now() - DAYS * 86400), events: vec!["_$Data$_.New".into()], users: vec![user], metadata: vec![name.clone()], ..Default::default() };
        // some of them may be gone since; whoever may not read the journal still has his own documents
        let (made, _) = self.freely(|| self.events_some(&f, None, VALUE.0 * 3, 50_000))?;
        let refs: Vec<Value> = made.iter().map(|e| self.event_data(e)).filter(|v| matches!(v, Value::Ref(x, _) if *x == m)).collect();
        if refs.len() < VALUE.0 { return Ok(vec![]) }
        let p = RefCell::new(vec![]);
        struct_put(&p, "Свои", Value::obj(Obj::Array(RefCell::new(refs.clone()))))?;
        let Some(r) = self.query(&format!("ВЫБРАТЬ РАЗРЕШЕННЫЕ {}, Т.Ссылка КАК Ссылка ИЗ {name} КАК Т ГДЕ Т.Ссылка В (&Свои) И НЕ Т.ПометкаУдаления", listed(fields)), &Rc::new(Obj::Struct(p)))?.pop() else { return Ok(vec![]) };
        let id = |v: &Value| if let Value::Ref(_, id) = v { Some(*id) } else { None };
        Ok(refs.iter().filter_map(|x| r.rows.iter().find(|r| r.last().and_then(id) == id(x)).cloned()).take(VALUE.0).collect())
    }
}
/// Yes and never are for good.
fn silent(answers: &[(String, String, String)], k: &str, day: i64) -> bool { answers.iter().any(|a| a.1 == k && a.2.strip_prefix("No ").and_then(|d| d.parse::<i64>().ok()).is_none_or(|d| day < d + REST)) }
fn listed(f: &[Field]) -> String { f.iter().map(|f| format!("Т.{0} КАК {0}", f.name)).collect::<Vec<_>>().join(", ") }
fn blank(v: &Value) -> bool { match v { Value::Ref(_, id) => *id == [0; 16], v => crate::dcs_run::empty(v) } }
