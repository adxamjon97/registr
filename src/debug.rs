//! Debugging over a local socket. A program started with `REGISTR_DEBUG=port:token` connects to the studio that
//! listens on 127.0.0.1: any window or the command line can be debugged the same way.
//! A message is a line of fields with tabs between them.
//!
//! Background jobs run on threads of their own, and the studio sees one program: one thread stands at a time (`Floor`), the others go on until they
//! come to a stop of their own and wait there for their turn. Whoever steps comes first for a moment, so that steps do not jump between threads.
//! A thread that stands keeps its transaction with its locks, as in 1C: others that want them wait as long as they always do, and get their error then.
use crate::interp::{Frame, Interp, Res};
use crate::objects::Obj;
use crate::profile::{self, Data};
use crate::lexer::Sym;
use crate::parser::{parse_expr, Expr, Method, Module};
use crate::value::Value;
use values::PORTION;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::{Acquire, Relaxed, Release, SeqCst}};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

mod values;

pub const VAR: &str = "REGISTR_DEBUG";
const STOPPED: &str = "Выполнение остановлено отладчиком";
/// A place in the code: a module (`Документ.Продажа.ObjectModule`) and a line from 1.
pub type Place = (String, u32);

/// A breakpoint. `when`: an expression in the language of modules, empty for always; `nth`: stops only when it is passed for the time with this number, 0 for each;
/// `say`: an expression to be written to the output instead of a stop.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Point { pub module: String, pub line: u32, pub when: String, pub nth: u32, pub say: String }
impl From<Place> for Point { fn from((module, line): Place) -> Self { Self { module, line, ..Self::default() } } }
/// Where a program stops. `faults`: at the place where an error arises; the text is a part of what the error says, empty for any.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Stops { pub points: Vec<Point>, pub faults: Option<String> }
impl From<Vec<Place>> for Stops { fn from(p: Vec<Place>) -> Self { Self { points: p.into_iter().map(Point::from).collect(), faults: None } } }
impl Stops {
    fn packed(&self) -> String {
        let mut f = vec!["stops".to_string(), self.faults.is_some().to_string(), self.faults.clone().unwrap_or_default()];
        self.points.iter().for_each(|p| f.extend([p.module.clone(), p.line.to_string(), p.when.clone(), p.nth.to_string(), p.say.clone()]));
        pack(&f.iter().map(String::as_str).collect::<Vec<_>>())
    }
    fn read(m: &[String]) -> Self {
        let point = |c: &[String]| Some(Point { module: c[0].clone(), line: c[1].parse().ok()?, when: c[2].clone(), nth: c[3].parse().ok()?, say: c[4].clone() });
        Self { faults: m.get(1).filter(|x| *x == "true").and_then(|_| m.get(2).cloned()), points: m.get(3..).unwrap_or_default().chunks_exact(5).filter_map(point).collect() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Run, Into, Over, Out, Stop }
#[derive(Clone, PartialEq, Debug)]
/// `code`: the text that `Выполнить` or `Вычислить` runs, `method` is that word and `line` is a line of the text; empty for a method of the module.
pub struct Level { pub module: String, pub method: String, pub line: u32, pub code: String }
/// `inside`: the number to ask for its parts with (`Studio::parts`) while the program stands, 0 when it has none.
#[derive(Clone, PartialEq, Debug)]
pub struct Var { pub name: String, pub ty: String, pub text: String, pub inside: u64 }
/// What the program tells the studio.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// Comes before `Fault` and `Stopped` when a background job stands: what it is called.
    Job(String),
    /// Comes before `Stopped` when it is not a usual point: the error that has arisen, or what is wrong with a condition.
    Fault(String),
    Stopped(Vec<Level>),
    /// What stood goes on by itself: the job was cancelled.
    Went,
    Vars(usize, Vec<Var>),
    /// The answer to `Studio::parts`: some of the parts of a value from the number `from`, of `total` in all.
    Parts { of: u64, from: usize, total: usize, list: Vec<Var> },
    /// The answer to `Studio::eval` and `Studio::set`: its number and the value or the error.
    Value(u64, Result<String, String>),
    Message(String),
    /// The program has let its pages go to begin anew with the new texts: whose session it was and links to what was open.
    Renewed(Vec<String>),
    /// What was measured: the answer to `Studio::measure(false)`, or it comes by itself when the program ends.
    Measured(Result<Box<Data>, String>),
    Closed,
}

fn pack(f: &[&str]) -> String {
    let mut s = f.iter().map(|x| x.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")).collect::<Vec<_>>().join("\t");
    s.push('\n');
    s
}
fn unpack(l: &str) -> Vec<String> {
    l.trim_end_matches(['\n', '\r']).split('\t').map(|x| {
        let (mut s, mut c) = (String::with_capacity(x.len()), x.chars());
        while let Some(a) = c.next() { s.push(if a != '\\' { a } else { match c.next() { Some('t') => '\t', Some('n') => '\n', Some('r') => '\r', Some(x) => x, None => '\\' } }); }
        s
    }).collect()
}

// ---- the side of the program ----

struct Call { module: Rc<Module>, method: Rc<Method>, /** The text of `Выполнить`: a call of its own that has the variables of the one below. */ code: Option<Rc<Code>>, line: u32, locals: Vec<Value>, this: Option<Rc<Obj>>, /** Points of the module, and of which turn of `Shared` they are. */ marks: Option<Rc<Marks>>, turn: usize }
impl Call { fn names(&self) -> &[Sym] { self.code.as_ref().map_or(&self.method.locals, |c| &c.names) } }
struct Code { how: &'static str, text: String, names: Vec<Sym> }
type Marks = HashMap<u32, Mark>;
/// A point with what is known of it after it was passed.
struct Mark { point: Point, passed: Cell<u32>, when: RefCell<Ready>, say: RefCell<Ready> }
/// An expression that is read once: `None`, nobody has asked for it yet.
type Ready = Option<Result<Rc<Expr>, String>>;
impl Mark { fn new(point: Point) -> Self { Self { point, passed: Cell::new(0), when: Default::default(), say: Default::default() } } }
/// What all threads of the program share.
struct Shared {
    out: Mutex<TcpStream>, cmds: Mutex<Receiver<Vec<String>>>,
    stops: Mutex<Stops>, /** Grows each time when `stops` change. */ turn: AtomicUsize, pause: AtomicBool, /** The texts of modules are new. */ stale: AtomicBool, /** Shows the window that they are: one that rests asks nothing. */ told_new: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>, gone: AtomicBool, stop: AtomicBool,
    /** A measurement goes, and its end is asked for. */ measured: AtomicBool, enough: AtomicBool, /** How many calls run now. */ deep: AtomicUsize,
    floor: Mutex<Floor>, bell: Condvar, /** Numbers for threads and for values that can be opened. */ threads: AtomicU64, values: AtomicU64,
}
/// Who stands. `steps`: the thread that was let go for a step, and when.
#[derive(Default)]
struct Floor { busy: bool, steps: Option<(u64, Instant)> }
impl Shared {
    /// So long others wait for the end of a step: it may be waiting for them itself.
    const STEP: Duration = Duration::from_millis(300);
    /// So often a thread that waits looks whether it is still wanted.
    const LOOK: Duration = Duration::from_millis(100);
    fn send(&self, f: &[&str]) { if lock(&self.out).write_all(pack(f).as_bytes()).is_err() { self.leave() } }
    /// Ends the measurement when it is asked for. The thread that runs the code does it, for only it knows of calls that have not ended; when nothing runs, the one that has heard the studio does.
    fn give(&self) { if self.enough.swap(false, SeqCst) && self.measured.swap(false, SeqCst) { self.send(&["measured", &profile::stop().to_json()]) } }
    /// Says that nothing more comes and waits until the studio has read all of it: Windows throws away what is on its way when a program ends.
    fn farewell(&self) {
        let _ = lock(&self.out).shutdown(std::net::Shutdown::Write);
        let till = Instant::now() + Duration::from_secs(2);
        while !self.gone.load(Relaxed) && Instant::now() < till { std::thread::sleep(Duration::from_millis(2)) }
    }
    /// The studio is gone, or everything has to end: nobody waits any longer.
    fn leave(&self) { self.gone.store(true, Relaxed); self.wake() }
    fn wake(&self) { drop(lock(&self.floor)); self.bell.notify_all() }
    /// Waits for the turn to stand; `None`: there is nobody to stand before.
    fn stand(&self, me: u64, i: &Interp) -> Res<Option<Standing<'_>>> {
        let mut f = lock(&self.floor);
        loop {
            if self.gone.load(Relaxed) { return Ok(None) }
            if self.stop.load(Relaxed) { return Err(STOPPED.into()) }
            wanted(i)?;
            let other = f.steps.is_some_and(|(who, since)| who != me && since.elapsed() < Self::STEP);
            if !f.busy && !other { *f = Floor { busy: true, steps: None }; return Ok(Some(Standing(self))) }
            f = self.bell.wait_timeout(f, Self::LOOK).unwrap_or_else(|x| x.into_inner()).0;
        }
    }
}
/// A job that was cancelled does not stand.
fn wanted(i: &Interp) -> Res<()> { i.jobs.me.as_ref().map_or(Ok(()), |t| t.alive()) }
/// The floor is free again when this ends.
struct Standing<'a>(&'a Shared);
impl Drop for Standing<'_> { fn drop(&mut self) { lock(&self.0.floor).busy = false; self.0.bell.notify_all() } }
/// The program as its sessions hold it: when the last of them ends, what was measured is not lost.
struct Program(Arc<Shared>);
impl Drop for Program {
    fn drop(&mut self) {
        self.0.enough.store(true, SeqCst);
        self.0.give();
        self.0.farewell();
    }
}
/// Goes to the thread of a background job and becomes its `Runtime` there.
pub(crate) struct Seed { all: Arc<Program>, job: String }
impl Seed { pub(crate) fn grow(self) -> Runtime { Runtime::new(self.all, self.job) } }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
pub struct Runtime {
    all: Arc<Program>, shared: Arc<Shared>, me: u64, /** What the background job is called, empty for the program itself. */ job: String,
    calls: RefCell<Vec<Call>>,
    /// Points by modules, as of the turn; `filter`: the text of errors to stop at, in lower case.
    marks: RefCell<HashMap<String, Rc<Marks>>>, /** Modules whose points of extensions are among `marks`. */ woven: RefCell<HashSet<String>>, turn: Cell<usize>, filter: RefCell<Option<String>>,
    /// How the run goes on, and the depth of calls it was asked at.
    go: Cell<(Go, usize)>,
    /// An expression of the studio is being counted: its code does not stop.
    busy: Cell<bool>,
    /// The error has stood already where it arose: the statement around it does not stop once more.
    told: Cell<bool>,
    /// Values that may be opened while the program stands.
    held: RefCell<HashMap<u64, values::Held>>,
}
impl Runtime {
    fn new(all: Arc<Program>, job: String) -> Self {
        let shared = all.0.clone();
        let me = shared.threads.fetch_add(1, Relaxed);
        Self { all, shared, me, job, calls: Default::default(), marks: Default::default(), woven: Default::default(), turn: Cell::new(0), filter: Default::default(), go: Cell::new((Go::Run, 0)), busy: Cell::new(false), told: Cell::new(false), held: Default::default() }
    }
    /// The same for a background job that this session starts.
    pub(crate) fn seed(&self, job: impl Into<String>) -> Seed { Seed { all: self.all.clone(), job: job.into() } }
    pub(crate) fn from_env() -> Result<Option<Runtime>, String> {
        let Ok(a) = std::env::var(VAR) else { return Ok(None) };
        let (port, token) = a.split_once(':').ok_or(format!("{VAR}: нужно порт:ключ"))?;
        Runtime::connect(port.parse().map_err(|_| format!("{VAR}: неверный порт"))?, token).map(Some)
    }
    fn connect(port: u16, token: &str) -> Result<Runtime, String> {
        let err = |x: std::io::Error| format!("Отладка: нет связи со студией ({x})");
        let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(err)?;
        s.set_nodelay(true).map_err(err)?;
        s.write_all(pack(&["hello", token]).as_bytes()).map_err(err)?;
        let mut r = BufReader::new(s.try_clone().map_err(err)?);
        let (tx, cmds) = channel();
        let shared = Arc::new(Shared {
            out: Mutex::new(s), cmds: Mutex::new(cmds), stops: Default::default(), turn: Default::default(), pause: Default::default(), stale: Default::default(), told_new: Default::default(), gone: Default::default(), stop: Default::default(),
            measured: Default::default(), enough: Default::default(), deep: Default::default(), floor: Default::default(), bell: Default::default(), threads: Default::default(), values: AtomicU64::new(1),
        });
        // the points come first, so that nothing runs past them
        let mut l = String::new();
        r.read_line(&mut l).map_err(err)?;
        // a measurement from the very start is asked for before them
        if unpack(&l) == ["measure", "true"] { shared.measured.store(true, SeqCst); profile::start(); l.clear(); r.read_line(&mut l).map_err(err)?; }
        put(&shared, &unpack(&l));
        let sh = shared.clone();
        std::thread::spawn(move || {
            for l in r.lines() {
                let Ok(l) = l else { break };
                let m = unpack(&l);
                match &*m[0] {
                    "stops" => put(&sh, &m),
                    "pause" => sh.pause.store(true, Relaxed),
                    "renew" => { sh.stale.store(true, SeqCst); if let Some(tell) = sh.told_new.get() { tell() } }
                    "measure" if m.get(1).is_some_and(|x| x == "true") => { sh.measured.store(true, SeqCst); profile::start() }
                    // a program that stands is woken
                    "measure" => { sh.enough.store(true, SeqCst); if sh.deep.load(SeqCst) == 0 { sh.give() } else if tx.send(m).is_err() { break } }
                    _ => { if m[0] == "go" && m.get(1).is_some_and(|x| x == "Stop") { sh.stop.store(true, Relaxed); sh.wake() } if tx.send(m).is_err() { break; } }
                }
            }
            // whoever stands hears that there is nobody any more
            drop(tx);
            sh.leave();
        });
        Ok(Self::new(Arc::new(Program(shared)), String::new()))
    }
    fn send(&self, f: &[&str]) { self.shared.send(f) }
    pub(crate) fn say(&self, t: &str) { self.send(&["message", t]); }
    fn is_stale(&self) -> bool { self.shared.stale.load(Relaxed) }
    fn renewed(&self, open: &[String]) { self.send(&std::iter::once("renewed").chain(open.iter().map(String::as_str)).collect::<Vec<_>>()) }
    fn push(&self, f: &Frame, method: Rc<Method>, code: Option<Rc<Code>>) {
        self.calls.borrow_mut().push(Call { module: f.module.clone(), method, code, line: 0, locals: f.locals.clone(), this: f.this.clone(), marks: None, turn: usize::MAX });
        self.shared.deep.fetch_add(1, SeqCst);
    }
    pub(crate) fn enter(&self, f: &Frame, m: &Rc<Method>) { self.push(f, m.clone(), None) }
    /// `Выполнить` or `Вычислить` begins to run its text; `leave` is its end, too.
    pub(crate) fn enter_code(&self, f: &Frame, how: &'static str, text: &str) {
        let method = f.method.clone().unwrap_or_else(|| f.module.start());
        self.push(f, method, Some(Rc::new(Code { how, text: text.into(), names: f.names() })))
    }
    pub(crate) fn leave(&self) {
        let left = { let mut c = self.calls.borrow_mut(); c.pop(); c.len() };
        // the thread has nothing more to step over
        if left == 0 && self.go.replace((Go::Run, 0)).0 != Go::Run { let mut f = lock(&self.shared.floor); if f.steps.is_some_and(|s| s.0 == self.me) { f.steps = None } drop(f); self.shared.bell.notify_all() }
        if self.shared.deep.fetch_sub(1, SeqCst) == 1 { self.shared.give() }
    }
    /// Before every statement.
    pub(crate) fn step(&self, i: &Interp, f: &mut Frame, line: u32) -> Res<()> {
        if self.busy.get() || self.shared.gone.load(Relaxed) { return Ok(()); }
        if self.shared.enough.load(Relaxed) { self.shared.give() }
        if self.shared.stop.load(Relaxed) { return Err(STOPPED.into()); }
        self.told.set(false);
        let (depth, marks, turn) = {
            let mut c = self.calls.borrow_mut();
            let mut marks = None;
            let turn = self.shared.turn.load(Acquire);
            if let Some(c) = c.last_mut() {
                c.line = line;
                c.locals.clone_from(&f.locals);
                if c.turn != turn { (c.marks, c.turn) = (self.marks_of(&c.module, turn), turn); }
                marks = c.marks.as_ref().filter(|m| m.contains_key(&line)).cloned();
                // the lines of a text that `Выполнить` runs are not lines of the module
                if c.code.is_some() { marks = None }
            }
            (c.len(), marks, turn)
        };
        let (go, at) = self.go.get();
        let stepped = match go { Go::Into => true, Go::Over => depth <= at, Go::Out => depth < at, _ => false };
        let hit = marks.and_then(|m| self.hit(i, f, &m[&line]));
        let own = stepped || self.shared.pause.swap(false, Relaxed);
        let Some(why) = hit.or(own.then_some(None)) else { return Ok(()) };
        // a point that was taken away while others stood stops nobody
        let still = || own || { let now = self.shared.turn.load(Acquire); let module = f.module.clone(); now == turn || self.marks_of(&module, now).is_some_and(|m| m.contains_key(&line)) };
        let Some(floor) = profile::apart(|| self.shared.stand(self.me, i))?.filter(|_| still()) else { return Ok(()) };
        self.stand(i, f, floor, depth, why)
    }
    /// The points of a module after they have changed: those that stayed as they were go on with their counts.
    fn renew(&self, turn: usize) {
        if self.turn.get() != turn {
            self.turn.set(turn);
            let stops = self.shared.stops.lock().map(|s| s.clone()).unwrap_or_default();
            *self.filter.borrow_mut() = stops.faults.map(|t| t.trim().to_lowercase());
            let old = self.marks.take();
            let mut all: HashMap<String, Marks> = HashMap::new();
            for p in stops.points {
                let m = Mark::new(p);
                if let Some(o) = old.get(&m.point.module).and_then(|o| o.get(&m.point.line)).filter(|o| o.point == m.point) { m.passed.set(o.passed.get()) }
                all.entry(m.point.module.clone()).or_default().insert(m.point.line, m);
            }
            *self.marks.borrow_mut() = all.into_iter().map(|(n, m)| (n, Rc::new(m))).collect();
            self.woven.borrow_mut().clear();
        }
    }
    fn marks_of(&self, module: &Module, turn: usize) -> Option<Rc<Marks>> {
        self.renew(turn);
        self.weave_marks(module);
        self.marks.borrow().get(&module.name).cloned()
    }
    /// Points of `Расширение/ОбщийМодуль.Код` stand on the lines that this extension has in the module of the configuration.
    fn weave_marks(&self, module: &Module) {
        let of_extensions = |name: &String| name.split_once('/').is_some_and(|(_, own)| own == module.name);
        if !self.marks.borrow().keys().any(of_extensions) || !self.woven.borrow_mut().insert(module.name.clone()) { return }

        let mut marks = self.marks.borrow_mut();
        let mut whole: Marks = marks.get(&module.name).map(|own| own.iter().map(|(line, mark)| (*line, Mark::new(mark.point.clone()))).collect()).unwrap_or_default();
        for (who, own, line) in crate::ext_code::spread(&module.text) {
            let Some(mark) = marks.get(&format!("{who}/{}", module.name)).and_then(|all| all.get(&own)) else { continue };
            whole.insert(line, Mark::new(mark.point.clone()));
        }
        marks.insert(module.name.clone(), Rc::new(whole));
    }
    /// Whether a point stops here; the text says what is wrong with its condition.
    fn hit(&self, i: &Interp, f: &mut Frame, m: &Mark) -> Option<Option<String>> {
        let p = &m.point;
        if !p.when.trim().is_empty() {
            match self.quietly(i, f, &m.when, &p.when).and_then(|v| crate::interp::truth(&v)) {
                Ok(false) => return None,
                Ok(true) => {}
                Err(x) => return Some(Some(format!("Условие точки останова «{}»: {x}", p.when))),
            }
        }
        if p.nth > 0 {
            m.passed.set(m.passed.get().saturating_add(1));
            if m.passed.get() != p.nth { return None }
        }
        if p.say.trim().is_empty() { return Some(None) }
        let text = self.quietly(i, f, &m.say, &p.say).and_then(|v| i.text(&v));
        self.say(&text.unwrap_or_else(|x| format!("Сообщение точки останова «{}»: {x}", p.say)));
        None
    }
    /// The value of an expression of a point in the frame that runs.
    fn quietly(&self, i: &Interp, f: &mut Frame, ready: &RefCell<Ready>, text: &str) -> Res {
        let locals = || f.method.as_ref().map_or(&[][..], |m| &m.locals);
        let x = ready.borrow_mut().get_or_insert_with(|| parse_expr(text, locals()).map(Rc::new)).clone()?;
        self.busy.set(true);
        let r = profile::apart(|| i.eval(f, &x));
        self.busy.set(false);
        r
    }
    /// An error has arisen at this line; the ones that only go up through the calls do not come here.
    pub(crate) fn fault(&self, i: &Interp, f: &mut Frame, text: &str) -> Res<()> {
        if self.told.replace(false) || self.busy.get() || self.shared.gone.load(Relaxed) || self.shared.stop.load(Relaxed) || wanted(i).is_err() { return Ok(()) }
        self.renew(self.shared.turn.load(Acquire));
        if !self.filter.borrow().as_ref().is_some_and(|t| text.to_lowercase().contains(t)) { return Ok(()) }
        let depth = {
            let mut c = self.calls.borrow_mut();
            if let Some(c) = c.last_mut() { c.locals.clone_from(&f.locals); }
            c.len()
        };
        let Some(floor) = profile::apart(|| self.shared.stand(self.me, i))? else { return Ok(()) };
        self.stand(i, f, floor, depth, Some(text.into()))
    }
    /// The same for an error in the text of `Вычислить`, which has no statements.
    pub(crate) fn fault_code(&self, i: &Interp, f: &mut Frame, text: &str) -> Res<()> {
        self.fault(i, f, text)?;
        self.told.set(true);
        Ok(())
    }
    /// The program stands and does what the studio says until it is let go. This time is not measured.
    fn stand(&self, i: &Interp, f: &mut Frame, floor: Standing, depth: usize, why: Option<String>) -> Res<()> {
        let r = profile::apart(|| self.stands(i, f, depth, why));
        self.held.take();
        drop(floor);
        r
    }
    fn stands(&self, i: &Interp, f: &mut Frame, depth: usize, why: Option<String>) -> Res<()> {
        self.go.set((Go::Run, 0));
        if !self.job.is_empty() { self.send(&["job", &self.job]) }
        if let Some(x) = why { self.send(&["fault", &x]) }
        let calls: Vec<[String; 4]> = self.calls.borrow().iter().rev().map(|c| { let (how, code) = c.code.as_ref().map_or((&*c.method.name.name, ""), |x| (x.how, &x.text)); 
            let (module, line) = crate::ext_code::place(&c.module.text, c.line).map_or_else(|| (c.module.name.clone(), c.line), |(who, own)| (format!("{who}/{}", c.module.name), own));
            [module, how.into(), line.to_string(), values::cut(code, 20_000)]
        }).collect();
        self.send(&["stopped"].into_iter().chain(calls.iter().flatten().map(|x| &**x)).collect::<Vec<_>>());
        self.vars(i, 0);
        let cmds = lock(&self.shared.cmds);
        loop {
            let m = match cmds.recv_timeout(Shared::LOOK) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => { if let Err(x) = wanted(i) { self.send(&["went"]); return Err(x) } continue }
                // the studio is closed: the program goes on without it
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            let word = |k: usize| m.get(k).map_or("", |x| &**x);
            let n = |k: usize| word(k).parse::<usize>().unwrap_or(0);
            let answer = |r: Res<String>| { let (ok, t) = match r { Ok(t) => ("1", t), Err(x) => ("0", x.to_string()) }; self.send(&["value", word(1), ok, &t]) };
            match word(0) {
                "go" => {
                    let go = match word(1) { "Into" => Go::Into, "Over" => Go::Over, "Out" => Go::Out, "Stop" => return Err(STOPPED.into()), _ => Go::Run };
                    self.go.set((go, depth));
                    if go != Go::Run { lock(&self.shared.floor).steps = Some((self.me, Instant::now())) }
                    return Ok(());
                }
                "measure" => self.shared.give(),
                "vars" => self.vars(i, n(1)),
                "parts" => self.parts(i, n(1) as u64, n(2)),
                "eval" => answer(self.count(i, n(2), word(3)).map(|v| values::show(i, &v).1)),
                "set" => answer(self.put(i, f, n(2), n(3) as u64, n(4), word(5)).map(|v| values::show(i, &v).1)),
                _ => {}
            }
        }
    }
    /// The value of an expression in a call, from the inside out.
    fn count(&self, i: &Interp, level: usize, text: &str) -> Res {
        let (mut f, x) = {
            let c = self.calls.borrow();
            let k = c.len().checked_sub(level + 1).ok_or("Нет такого вызова")?;
            let (names, own) = (c[k].names(), &c[k].method.locals);
            let mut f = Frame::new(c[k].module.clone(), Some(c[k].method.clone()), locals_of(&c, k).iter().take(names.len()).cloned().collect(), c[k].this.clone());
            f.more = names[own.len().min(names.len())..].to_vec();
            (f, parse_expr(text, names)?)
        };
        self.busy.set(true);
        let r = i.eval(&mut f, &x);
        self.busy.set(false);
        r
    }
    /// Gives another value to a variable (`of` is 0) or to a part of a value that was shown; `at`: which one of the list. The text is counted in the call of the level.
    fn put(&self, i: &Interp, f: &mut Frame, level: usize, of: u64, at: usize, text: &str) -> Res {
        let v = self.count(i, level, text)?;
        if of > 0 {
            let owner = self.held.borrow().get(&of).cloned().ok_or("Этого значения уже нет")?;
            self.busy.set(true);
            let r = owner.put(i, f, at, v.clone());
            self.busy.set(false);
            return r.map(|_| v)
        }
        let slot = self.shown(level).into_iter().nth(at).ok_or("Нет такой переменной")?.slot.ok_or("ЭтотОбъект изменить нельзя")?;
        // a call that waits for another one keeps its variables to itself
        let top = { let c = self.calls.borrow(); c[c.len() - level..].iter().all(|c| c.code.is_some()) };
        if !top { return Err("Переменные можно менять только в том методе, где программа стоит".into()) }
        f.locals[slot] = v.clone();
        i.var_changed(f, slot)?;
        if let Some(c) = self.calls.borrow_mut().last_mut() { c.locals.clone_from(&f.locals) }
        Ok(v)
    }
    /// The variables of a call, from the inside out.
    fn shown(&self, level: usize) -> Vec<Seen> {
        let c = self.calls.borrow();
        let Some(k) = c.len().checked_sub(level + 1) else { return vec![] };
        let this = c[k].this.iter().map(|t| Seen { name: "ЭтотОбъект".into(), value: Value::Obj(t.clone()), slot: None });
        this.chain(c[k].names().iter().zip(locals_of(&c, k)).enumerate().filter(|(_, x)| !x.0.name.starts_with('\0')).map(|(n, x)| Seen { name: x.0.name.to_string(), value: x.1.clone(), slot: Some(n) })).collect()
    }
    fn vars(&self, i: &Interp, level: usize) {
        let list = self.shown(level).into_iter().map(|x| (x.name, x.value));
        self.tell(i, vec!["vars".into(), level.to_string()], list, false)
    }
    /// The next parts of a value: a large one is never sent whole.
    fn parts(&self, i: &Interp, of: u64, from: usize) {
        let Some(h) = self.held.borrow().get(&of).cloned() else { return };
        self.busy.set(true);
        let (total, list, still) = h.parts(i, from, PORTION);
        self.busy.set(false);
        self.tell(i, vec!["parts".into(), of.to_string(), from.to_string(), total.to_string()], list.into_iter(), still)
    }
    /// Sends names and values; `still`: they are copies, there is no use in changing them.
    fn tell(&self, i: &Interp, mut m: Vec<String>, list: impl Iterator<Item = (String, Value)>, still: bool) {
        for (n, v) in list {
            let (ty, text) = values::show(i, &v);
            let inside = if values::opens(i, &v) { let k = self.shared.values.fetch_add(1, Relaxed); self.held.borrow_mut().insert(k, values::Held::new(v, still)); k } else { 0 };
            m.extend([n, ty, text, inside.to_string()]);
        }
        self.send(&m.iter().map(|x| &**x).collect::<Vec<_>>());
    }
}
impl Interp {
    /// The studio that has started this program has new texts of modules.
    #[must_use]
    pub fn has_new_texts(&self) -> bool { self.debug.as_ref().is_some_and(Runtime::is_stale) }
    /// `tell` is called, from another thread, when texts are new; only the first one is taken.
    pub fn on_new_texts(&self, tell: impl Fn() + Send + Sync + 'static) { if let Some(own) = &self.debug { let _ = own.shared.told_new.set(Box::new(tell)); } }
    /// Tells the studio that this program ends to begin anew. `open`: the user, then links to what is open.
    pub fn begins_anew(&self, open: &[String]) { if let Some(debug) = &self.debug { debug.renewed(open) } }
}
/// A variable; `slot`: its place in the frame.
struct Seen { name: String, value: Value, slot: Option<usize> }
/// The variables of the call `k` as they are now: the text of `Выполнить` works with those of the call below it.
fn locals_of(c: &[Call], k: usize) -> &[Value] { let more = c[k + 1..].iter().take_while(|c| c.code.is_some()).count(); &c[k + more].locals }
fn put(s: &Shared, m: &[String]) {
    if let Ok(mut p) = s.stops.lock() { *p = Stops::read(m); s.turn.fetch_add(1, Release); }
}

// ---- the side of the studio ----

/// Listens for one program.
pub struct Studio { pub port: u16, pub token: String, pub events: Receiver<Event>, out: Arc<Mutex<Link>>, closed: Arc<AtomicBool>, next: Cell<u64> }
#[derive(Default)]
struct Link { to: Option<TcpStream>, stops: Stops, measure: bool }
impl Studio {
    /// `wake` is called after every event.
    pub fn listen(stops: impl Into<Stops>, wake: impl Fn() + Send + 'static) -> Result<Studio, String> {
        let l = TcpListener::bind(("127.0.0.1", 0)).map_err(|x| x.to_string())?;
        l.set_nonblocking(true).map_err(|x| x.to_string())?;
        let port = l.local_addr().map_err(|x| x.to_string())?.port();
        // other programs of this computer can reach the port: only the one we started knows the key
        let token = crate::value::hex(&crate::db::new_id());
        let (tx, events) = channel();
        let out = Arc::new(Mutex::new(Link { stops: stops.into(), ..Link::default() }));
        let closed = Arc::new(AtomicBool::new(false));
        let (o, c, t) = (out.clone(), closed.clone(), token.clone());
        std::thread::spawn(move || { serve(&l, &t, &o, &c, &tx, &wake); let _ = tx.send(Event::Closed); wake(); });
        Ok(Studio { port, token, events, out, closed, next: Cell::new(0) })
    }
    /// What to put in `REGISTR_DEBUG`.
    pub fn address(&self) -> String { format!("{}:{}", self.port, self.token) }
    fn send(&self, f: &[&str]) { if let Ok(mut l) = self.out.lock() { if let Some(s) = &mut l.to { let _ = s.write_all(pack(f).as_bytes()); } } }
    /// Other points from now on.
    pub fn points(&self, stops: impl Into<Stops>) {
        let stops = stops.into();
        if let Ok(mut l) = self.out.lock() { let m = stops.packed(); l.stops = stops; if let Some(s) = &mut l.to { let _ = s.write_all(m.as_bytes()); } }
    }
    pub fn go(&self, g: Go) { self.send(&["go", &format!("{g:?}")]); }
    /// Begins to measure how fast the program runs (`profile.rs`), before it has begun, too; `false`: `Event::Measured` comes.
    pub fn measure(&self, on: bool) { if let Ok(mut l) = self.out.lock() { l.measure = on } self.send(&["measure", &on.to_string()]); }
    pub fn pause(&self) { self.send(&["pause"]); }
    /// Modules are saved: the program begins anew when nothing in it waits for a person. `Event::Renewed` comes then.
    pub fn renew(&self) { self.send(&["renew"]); }
    pub fn vars(&self, level: usize) { self.send(&["vars", &level.to_string()]); }
    /// Asks for parts of a value (`Var::inside`), a hundred from the number `from`: `Event::Parts` comes.
    pub fn parts(&self, inside: u64, from: usize) { self.send(&["parts", &inside.to_string(), &from.to_string()]); }
    fn number(&self) -> u64 { self.next.set(self.next.get() + 1); self.next.get() }
    pub fn eval(&self, level: usize, text: &str) -> u64 {
        let n = self.number();
        self.send(&["eval", &n.to_string(), &level.to_string(), text]);
        n
    }
    /// Gives the value of the expression `text` to the variable number `at` of `Event::Vars` (`inside` is 0) or to the part number `at` of a value. `Event::Value` comes with what it is now, or with the error.
    pub fn set(&self, level: usize, inside: u64, at: usize, text: &str) -> u64 {
        let n = self.number();
        self.send(&["set", &n.to_string(), &level.to_string(), &inside.to_string(), &at.to_string(), text]);
        n
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        self.closed.store(true, Relaxed);
        if let Ok(l) = self.out.lock() { if let Some(s) = &l.to { let _ = s.shutdown(std::net::Shutdown::Both); } }
    }
}
fn serve(l: &TcpListener, token: &str, out: &Mutex<Link>, closed: &AtomicBool, tx: &Sender<Event>, wake: &impl Fn()) {
    let mut r = loop {
        if closed.load(Relaxed) { return; }
        let Ok((s, _)) = l.accept() else { std::thread::sleep(Duration::from_millis(15)); continue };
        let _ = (s.set_nonblocking(false), s.set_nodelay(true), s.set_read_timeout(Some(Duration::from_secs(2))));
        let Ok(c) = s.try_clone() else { continue };
        let (mut r, mut m) = (BufReader::new(c), String::new());
        let t = Instant::now();
        if r.read_line(&mut m).is_err() || t.elapsed() > Duration::from_secs(3) || unpack(&m) != ["hello", token] { continue; }
        // Windows keeps the patience of each copy of a connection apart: this has to be the copy that is read
        let _ = r.get_ref().set_read_timeout(None);
        let Ok(mut o) = out.lock() else { return };
        let mut s = s;
        let first = if o.measure { pack(&["measure", "true"]) } else { String::new() };
        if s.write_all((first + &o.stops.packed()).as_bytes()).is_err() { continue; }
        o.to = Some(s);
        break r;
    };
    let mut l = String::new();
    while { l.clear(); r.read_line(&mut l).is_ok_and(|n| n > 0) } {
        let m = unpack(&l);
        let n = |k: usize| m.get(k).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let list = |from: usize| m.get(from..).unwrap_or_default().chunks_exact(4).map(|c| Var { name: c[0].clone(), ty: c[1].clone(), text: c[2].clone(), inside: c[3].parse().unwrap_or(0) }).collect();
        let e = match &*m[0] {
            "job" if m.len() > 1 => Event::Job(m[1].clone()),
            "went" => Event::Went,
            "fault" if m.len() > 1 => Event::Fault(m[1].clone()),
            "stopped" => Event::Stopped(m[1..].chunks_exact(4).map(|c| Level { module: c[0].clone(), method: c[1].clone(), line: c[2].parse().unwrap_or(0), code: c[3].clone() }).collect()),
            "vars" if m.len() > 1 => Event::Vars(n(1) as usize, list(2)),
            "parts" if m.len() > 3 => Event::Parts { of: n(1), from: n(2) as usize, total: n(3) as usize, list: list(4) },
            "value" if m.len() > 3 => Event::Value(n(1), if m[2] == "1" { Ok(m[3].clone()) } else { Err(m[3].clone()) }),
            "measured" if m.len() > 1 => Event::Measured(Data::from_json(&m[1]).map(Box::new)),
            "message" if m.len() > 1 => Event::Message(m[1].clone()),
            "renewed" => Event::Renewed(m[1..].to_vec()),
            _ => continue,
        };
        if tx.send(e).is_err() { return; }
        wake();
    }
    // all is read: the program that waits for this may end
    if let Some(program) = out.lock().ok().and_then(|mut link| link.to.take()) { let _ = program.shutdown(std::net::Shutdown::Both); }
}
