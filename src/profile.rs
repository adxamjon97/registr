//! How many times and how long: methods, lines of modules, queries and commands of the database, all sessions of the program together.
//! `REGISTR_PROFILE=file` measures from the start and writes the file when a session ends: `.json` is for programs (`Data::load`), any other name gets the text of `Data::report`.
//! A window measures between `start` and `stop`. Turned off, it costs one look at a flag for a block of statements.
//!
//! Each thread counts for itself without locks; what it has counted goes to the common sums when its outermost call ends. So `stop` has all of the thread that calls it,
//! and of the other threads what they had finished.
use crate::fast::Map;
use crate::parser::{Module, St, Stmt};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

mod data;
pub use data::{comparison, Branch, Change, Data, Kind, Line, Lines, Node, Repeat, Row, Share, VERSION};

/// So many runs of one query within one call of a method are worth a word.
pub const MANY: u64 = 10;
/// A tree with more branches gets no new ones: what comes then stands at its root.
const MOST: usize = 200_000;
const NONE: u32 = u32::MAX;

/// 0: off, 1: on, 2: nobody has looked at the variable yet.
static STATE: AtomicU8 = AtomicU8::new(2);
/// The number of the measurement, another one after each `start` and `stop`.
static TURN: AtomicU32 = AtomicU32::new(1);
static ALL: Mutex<Option<All>> = Mutex::new(None);
thread_local!(static HERE: RefCell<Here> = RefCell::default());

fn file() -> Option<&'static PathBuf> { static FILE: OnceLock<Option<PathBuf>> = OnceLock::new(); FILE.get_or_init(|| std::env::var_os("REGISTR_PROFILE").filter(|f| !f.is_empty()).map(Into::into)).as_ref() }
/// Whether anybody wants to know.
#[inline(always)]
pub(crate) fn on() -> bool { STATE.load(Relaxed) != 0 && asked() }
#[cold]
fn asked() -> bool {
    if STATE.load(Relaxed) == 2 { let y = file().is_some(); if y { with(|_| ()) } let _ = STATE.compare_exchange(2, y as u8, Relaxed, Relaxed); }
    STATE.load(Relaxed) == 1
}
fn with<T>(f: impl FnOnce(&mut All) -> T) -> T { f(ALL.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_with(All::new)) }

// ---- for a window

/// Begins to measure, from nothing. What `REGISTR_PROFILE` has counted so far is lost.
pub fn start() { with(|a| { *a = All::new(); TURN.fetch_add(1, Relaxed); STATE.store(1, Relaxed) }) }
/// Whether something is being measured.
pub fn running() -> bool { on() }
/// What is counted by now; the measurement goes on.
pub fn data() -> Data { hand_over(false); with(|a| a.data()) }
/// Ends the measurement and gives what it has counted. Methods of this thread that still run are counted up to now.
pub fn stop() -> Data {
    hand_over(true);
    with(|a| { STATE.store(0, Relaxed); TURN.fetch_add(1, Relaxed); let d = a.data(); *a = All::new(); d })
}
/// `open`: calls that have not ended, too.
fn hand_over(open: bool) {
    let _ = HERE.try_with(|h| {
        let mut h = h.borrow_mut();
        if h.turn != TURN.load(Relaxed) { return }
        if open { if !h.away { h.tick() } h.close(1) }
        if h.open.is_empty() { h.give() }
        if open { *h = Here::default() }
    });
}

/// What `f` does and how long it takes is not of the program: a debugger stands at a point, a person reads.
pub(crate) fn apart<T>(f: impl FnOnce() -> T) -> T {
    if !on() { return f() }
    let set = |away| { let _ = HERE.try_with(|h| { let mut h = h.borrow_mut(); if away { h.tick() } else { h.last = Some(Instant::now()) } h.away = away }); };
    set(true);
    let r = f();
    set(false);
    r
}

// ---- for those who are measured

/// A call that is being measured; it ends with this value, an error or not.
pub(crate) struct Watch { turn: u32, at: usize }
/// A statement that runs.
pub(crate) struct Mark { turn: u32, at: usize }

/// `first`: not the rest of a method that has waited for an answer.
#[inline]
pub(crate) fn method(module: &Module, name: &str, first: bool) -> Option<Watch> { if on() { begin(|h| { let m = h.module(module); (Kind::Method, h.method(m, name), m) }, first) } else { None } }
#[inline]
pub(crate) fn query(text: &str) -> Option<Watch> { if on() { begin(|h| (Kind::Query, h.text(text), NONE), true) } else { None } }
#[inline]
pub(crate) fn sql(text: &str) -> Option<Watch> { if on() { begin(|h| (Kind::Sql, h.text(text), NONE), true) } else { None } }
#[cold]
fn begin(what: impl FnOnce(&mut Here) -> (Kind, u32, u32), first: bool) -> Option<Watch> {
    HERE.try_with(|h| {
        let h = &mut *h.borrow_mut();
        if h.away { return None }
        h.fresh();
        let (kind, name, module) = what(h);
        h.tick();
        let up = h.open.last();
        let node = put(&mut h.nodes, &mut h.places, up.map_or(NONE, |o| o.node), kind, name);
        let lines = if let (false, Some(o)) = (kind == Kind::Method, up) { o.lines } else { h.at.len() };
        h.nodes[node as usize].times += first as u64;
        h.open.push(Open { node, kind, module, name, lines, all: 0, db: 0, asked: Map::default() });
        Some(Watch { turn: h.turn, at: h.open.len() })
    }).ok().flatten()
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = HERE.try_with(|h| {
            let mut h = h.borrow_mut();
            if h.turn != self.turn { return }
            h.tick();
            h.close(self.at);
            if h.open.is_empty() { h.give() }
        });
    }
}
/// A statement of the method that runs begins; `past`: the line of the statement before it in its block, several on one line are one. `None`: its line is being measured already.
#[cold]
pub(crate) fn line(line: u32, past: u32) -> Option<Mark> {
    HERE.try_with(|h| {
        let mut h = h.borrow_mut();
        let (module, lines) = h.open.last().filter(|o| o.kind == Kind::Method).map(|o| (o.module as usize, o.lines))?;
        if h.away || h.turn != TURN.load(Relaxed) { return None }
        h.serial += 1;
        let serial = h.serial;
        if h.at.len() > lines { if let Some(a) = h.at.last_mut().filter(|a| a.line == line) { a.serial = serial; return None } }
        h.tick();
        let m = h.modules.get_mut(module)?;
        if m.lines.len() <= line as usize { m.lines.resize(line as usize + 1, Count::default()) }
        let c = &mut m.lines[line as usize];
        c.times += (line != past) as u64;
        c.active += 1;
        m.touched = true;
        h.at.push(At { module: module as u32, line, own: 0, called: 0, db: 0, serial });
        Some(Mark { turn: h.turn, at: h.at.len() })
    }).ok().flatten()
}
#[cold]
pub(crate) fn line_end(m: Mark) { let _ = HERE.try_with(|h| { let mut h = h.borrow_mut(); if h.turn == m.turn { h.tick(); h.close_lines(m.at - 1) } }); }

// ---- what a thread knows

/// `own`: without calls and without statements inside of this one. `active`: calls that stand on this line now.
#[derive(Default, Clone, Copy)]
struct Count { times: u64, own: u64, all: u64, db: u64, active: u32 }
struct Counts { name: String, file: PathBuf, text: Arc<str>, methods: Map<String, u32>, lines: Vec<Count>, touched: bool }
#[derive(Clone, Copy)]
struct Branched { kind: Kind, name: u32, parent: u32, times: u64, own: u64 }
type Places = Map<(u32, Kind, u32), u32>;
/// A call that has not ended. `lines`: how many statements stood in `Here::at` before it; `asked`: queries of this call by the line and the text.
struct Open { node: u32, kind: Kind, module: u32, name: u32, lines: usize, all: u64, db: u64, asked: Map<(u32, u32), Asked> }
/// `direct`: the statement itself has asked, not a method it calls. `passes`: how many statements have, `serial`: the last of them.
#[derive(Clone, Copy)]
struct Asked { kind: Kind, direct: bool, times: u64, passes: u64, serial: u64, time: u64 }
struct At { module: u32, line: u32, own: u64, called: u64, db: u64, serial: u64 }
/// Texts by numbers.
#[derive(Default)]
struct Names { all: Vec<Arc<str>>, by: Map<Arc<str>, u32> }
impl Names {
    fn put(&mut self, t: &str) -> u32 {
        if let Some(k) = self.by.get(t) { return *k }
        let (k, t): (u32, Arc<str>) = (self.all.len() as u32, t.into());
        self.all.push(t.clone());
        self.by.insert(t, k);
        k
    }
}
/// The module, the method, the line, the text or `NONE` when texts differ.
type Where = (u32, u32, u32, u32);
#[derive(Default, Clone, Copy)]
struct Often { calls: u64, times: u64, most: u64, time: u64 }
impl Often { fn add(&mut self, o: &Often) { self.calls += o.calls; self.times += o.times; self.most = self.most.max(o.most); self.time += o.time } }

/// `mark`: a number no other table of modules has; a module remembers its place with it.
#[derive(Default)]
struct Here { /** Nothing is counted: see `apart`. */ away: bool, turn: u32, mark: u32, last: Option<Instant>, serial: u64, open: Vec<Open>, at: Vec<At>, nodes: Vec<Branched>, places: Places, names: Names, /** Texts as they were given. */ raw: Map<String, u32>, modules: Vec<Counts>, often: Map<Where, Often> }

/// The branch of a tree, a new one when there is none.
fn put(nodes: &mut Vec<Branched>, places: &mut Places, parent: u32, kind: Kind, name: u32) -> u32 {
    if let Some(k) = places.get(&(parent, kind, name)) { return *k }
    if nodes.len() >= MOST && parent != NONE { return put(nodes, places, NONE, kind, name) }
    let k = nodes.len() as u32;
    nodes.push(Branched { kind, name, parent, times: 0, own: 0 });
    places.insert((parent, kind, name), k);
    k
}
/// A text in one line. Temporary tables have another number in every query, and the text would be new each time. The end of a very long one, as that which makes all tables of a base, is only counted.
fn plain(t: &str) -> String {
    const LONG: usize = 4000;
    let mut out = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((k, _)) = out.char_indices().nth(LONG) { let more = out[k..].chars().count(); out.truncate(k); out += &format!("… (+{more})") }
    let mut from = 0;
    while let Some(k) = out[from..].find(".vt").map(|k| k + from + 3) {
        let end = k + out[k..].bytes().take_while(|b| b.is_ascii_digit() || *b == b'm').count();
        if end > k { out.replace_range(k..end, "*") }
        from = k;
    }
    out
}

impl Here {
    /// Begins anew when another measurement goes than the one that was counted here.
    fn fresh(&mut self) {
        let turn = TURN.load(Relaxed);
        if self.turn == turn && (self.names.all.len() < MOST || !self.open.is_empty()) { return }
        static MARK: AtomicU32 = AtomicU32::new(1);
        *self = Here { turn, mark: MARK.fetch_add(1, Relaxed), ..Here::default() };
    }
    fn module(&mut self, m: &Module) -> u32 {
        let (mark, k) = m.counted.get();
        if mark == self.mark { return k }
        let k = self.modules.len() as u32;
        self.modules.push(Counts { name: m.name.clone(), file: m.file.clone(), text: m.text.clone(), methods: Map::default(), lines: vec![Count::default(); m.text.bytes().filter(|b| *b == b'\n').count() + 2], touched: false });
        m.counted.set((self.mark, k));
        k
    }
    fn method(&mut self, module: u32, name: &str) -> u32 {
        let m = &mut self.modules[module as usize];
        if let Some(k) = m.methods.get(name) { return *k }
        let k = self.names.put(&format!("{}.{name}", m.name));
        m.methods.insert(name.into(), k);
        k
    }
    fn text(&mut self, t: &str) -> u32 {
        if let Some(k) = self.raw.get(t) { return *k }
        let line = plain(t);
        let k = self.names.put(&line);
        if !line.contains(".vt*") { self.raw.insert(t.into(), k); }
        k
    }
    /// The time since the last look belongs to what runs now.
    fn tick(&mut self) {
        let now = Instant::now();
        let d = self.last.replace(now).map_or(0, |l| now.duration_since(l).as_nanos() as u64);
        let Some(o) = self.open.last_mut() else { return };
        let db = if o.kind == Kind::Sql { d } else { 0 };
        self.nodes[o.node as usize].own += d;
        (o.all, o.db) = (o.all + d, o.db + db);
        if self.at.len() > o.lines { if let Some(a) = self.at.last_mut() { (a.own, a.db) = (a.own + d, a.db + db) } }
    }
    /// Ends statements until `len` of them stay.
    fn close_lines(&mut self, len: usize) {
        while self.at.len() > len {
            let Some(a) = self.at.pop() else { return };
            let c = &mut self.modules[a.module as usize].lines[a.line as usize];
            c.active = c.active.saturating_sub(1);
            c.own += a.own;
            // in a recursion the outer one has the time of the inner ones
            if c.active == 0 { (c.all, c.db) = (c.all + a.own + a.called, c.db + a.db) }
        }
    }
    /// Ends the call number `at`, counted from 1, and all it has called.
    fn close(&mut self, at: usize) {
        while self.open.len() >= at.max(1) {
            let Some(o) = self.open.pop() else { return };
            if o.kind == Kind::Method { self.close_lines(o.lines) }
            let up = self.open.last_mut();
            let mut place = (0, 0);
            if let Some(u) = &up {
                if self.at.len() > u.lines { if let Some(a) = self.at.last_mut() {
                    // the time of a query is of the line itself: it has got it already
                    if o.kind == Kind::Method { (a.called, a.db) = (a.called + o.all, a.db + o.db) }
                    place = (a.line, a.serial);
                } }
            }
            let up = up.map(|u| { (u.all, u.db) = (u.all + o.all, u.db + o.db); u }).filter(|u| u.kind == Kind::Method);
            if o.kind == Kind::Method {
                let left = often(&mut self.often, &o);
                if let Some(u) = up { for ((_, text), a) in left { ask(u, place, text, Asked { direct: false, ..a }) } }
            } else if let Some(u) = up {
                // a command of the platform itself is of interest when the code reads by it: `Строка.Товар.Цена` in a loop
                let reads = || self.names.all[o.name as usize].get(..6).is_some_and(|w| w.eq_ignore_ascii_case("select"));
                if o.kind == Kind::Query || reads() { ask(u, place, o.name, Asked { kind: o.kind, direct: true, times: 1, passes: 1, serial: 0, time: o.all }) }
            }
        }
    }
    /// All that is counted goes to the common sums, when they are of the same measurement.
    fn give(&mut self) {
        with(|all| if self.turn == TURN.load(Relaxed) { all.take(self) });
        self.nodes.clear();
        self.places.clear();
        self.often.clear();
        for m in self.modules.iter_mut().filter(|m| m.touched) { m.lines.fill(Count::default()); m.touched = false }
    }
}
fn ask(u: &mut Open, (line, serial): (u32, u64), text: u32, a: Asked) {
    let e = u.asked.entry((line, text)).or_insert(Asked { times: 0, passes: 0, serial: 0, time: 0, ..a });
    e.passes += (e.serial != serial || serial == 0) as u64;
    (e.serial, e.times, e.time, e.direct) = (serial, e.times + a.times, e.time + a.time, e.direct && a.direct);
}
/// Queries that one call of a method has run many times are written down; the others are given back: the caller may run it many times.
fn often(all: &mut Map<Where, Often>, o: &Open) -> Vec<((u32, u32), Asked)> {
    if o.asked.is_empty() { return vec![] }
    let mut note = |line: u32, text: u32, times: u64, time: u64| all.entry((o.module, o.name, line, text)).or_default().add(&Often { calls: 1, times, most: times, time });
    let (many, mut left): (Vec<_>, Vec<_>) = o.asked.iter().map(|(k, a)| (*k, *a)).partition(|(_, a)| (if a.kind == Kind::Query { a.times } else { a.passes }) >= MANY);
    for ((line, text), a) in many { note(line, text, a.times, a.time) }

    // a query whose text is made anew in each turn of a loop
    let mut lines: Map<u32, (u64, u64)> = Map::default();
    for ((line, _), a) in left.iter().filter(|(k, a)| a.direct && a.kind == Kind::Query && k.0 > 0) { let l = lines.entry(*line).or_default(); (l.0, l.1) = (l.0 + a.times, l.1 + a.time) }
    lines.retain(|_, l| l.0 >= MANY);
    for (line, (times, time)) in &lines { note(*line, NONE, *times, *time) }
    left.retain(|((line, _), a)| !(a.direct && a.kind == Kind::Query && lines.contains_key(line)));
    left
}

// ---- all threads together

/// `able`: lines that have a statement, once somebody has asked.
struct Known { file: PathBuf, text: Arc<str>, lines: Vec<Count>, able: Option<Vec<u32>> }
struct All { began: Instant, names: Names, nodes: Vec<Branched>, places: Places, often: Map<Where, Often>, modules: std::collections::BTreeMap<String, Known> }
impl All {
    fn new() -> All { All { began: Instant::now(), names: Names::default(), nodes: vec![], places: Map::default(), often: Map::default(), modules: Default::default() } }
    fn take(&mut self, h: &Here) {
        let mut at: Vec<u32> = Vec::with_capacity(h.nodes.len());
        for n in &h.nodes {
            let name = self.names.put(&h.names.all[n.name as usize]);
            let k = put(&mut self.nodes, &mut self.places, if n.parent == NONE { NONE } else { at[n.parent as usize] }, n.kind, name);
            let to = &mut self.nodes[k as usize];
            (to.times, to.own) = (to.times + n.times, to.own + n.own);
            at.push(k);
        }
        for ((module, method, line, text), o) in &h.often {
            let module = self.names.put(&h.modules[*module as usize].name);
            let method = self.names.put(&h.names.all[*method as usize]);
            let text = if *text == NONE { NONE } else { self.names.put(&h.names.all[*text as usize]) };
            self.often.entry((module, method, *line, text)).or_default().add(o);
        }
        for m in h.modules.iter().filter(|m| m.touched) {
            let to = self.modules.entry(m.name.clone()).or_insert_with(|| Known { file: m.file.clone(), text: m.text.clone(), lines: vec![], able: None });
            if to.lines.len() < m.lines.len() { to.lines.resize(m.lines.len(), Count::default()) }
            for (a, b) in to.lines.iter_mut().zip(&m.lines) { (a.times, a.own, a.all, a.db) = (a.times + b.times, a.own + b.own, a.all + b.all, a.db + b.db) }
        }
    }
    fn data(&mut self) -> Data {
        let name = |k: u32| self.names.all[k as usize].clone();
        let mut repeats: Vec<_> = self.often.iter().map(|((module, method, line, text), o)| Repeat {
            module: name(*module).to_string(), method: name(*method).to_string(), line: *line, text: if *text == NONE { String::new() } else { name(*text).to_string() }, calls: o.calls, times: o.times, most: o.most, time: o.time,
        }).collect();
        repeats.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| (&a.method, a.line, &a.text).cmp(&(&b.method, b.line, &b.text))));
        Data {
            made: crate::value::date_text(crate::value::now(), "yyyy-MM-ddTHH:mm:ss"),
            wall: self.began.elapsed().as_nanos() as u64,
            nodes: self.nodes.iter().map(|n| Node { kind: n.kind, name: name(n.name), parent: (n.parent != NONE).then_some(n.parent as usize), times: n.times, own: n.own }).collect(),
            repeats,
            modules: self.modules.iter_mut().map(|(name, m)| Lines { module: name.clone(), file: m.file.display().to_string(), lines: m.shown() }).collect(),
        }
    }
}
impl Known {
    /// Lines with statements, those that did not run, too.
    fn shown(&mut self) -> Vec<Line> {
        let able = self.able.get_or_insert_with(|| {
            let mut all = vec![];
            if let Ok(m) = crate::parser::parse_module("", &self.text, &Default::default()) { able(&m.body, &mut all); m.all().for_each(|f| able(&f.body, &mut all)) }
            all
        });
        let mut all: Vec<u32> = able.iter().copied().chain((0u32..).zip(&self.lines).filter(|(_, c)| c.times > 0).map(|(k, _)| k)).collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().map(|line| { let c = self.lines.get(line as usize).copied().unwrap_or_default(); Line { line, times: c.times, own: c.own, all: c.all, db: c.db } }).collect()
    }
}
fn able(b: &[Stmt], out: &mut Vec<u32>) {
    for s in b {
        out.push(s.line);
        match &s.kind {
            St::If(arms, other) => { arms.iter().for_each(|a| able(&a.1, out)); able(other, out) }
            St::While(_, b) | St::For(_, _, _, b) | St::Each(_, _, b) => able(b, out),
            St::Try(a, b) => { able(a, out); able(b, out) }
            _ => {}
        }
    }
}

/// A part of a session: when it goes, the file is written.
#[derive(Default)]
pub(crate) struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        let (true, Some(f)) = (on(), file()) else { return };
        hand_over(false);
        // two sessions that end together do not write into each other
        with(|a| if let Err(x) = a.data().save(f) { eprintln!("{x}") })
    }
}
#[test]
fn a_very_long_text_is_cut() { assert!(plain(&"ы".repeat(4005)).ends_with("ы… (+5)") && plain(&"ы".repeat(4000)).ends_with('ы')) }
#[test]
fn numbers_of_temporary_tables_do_not_make_new_texts() {
    assert_eq!(plain("SELECT  *\n FROM temp.vt12 a, work.vtm3 b, x.vtorg"), "SELECT * FROM temp.vt* a, work.vt* b, x.vtorg");
}
