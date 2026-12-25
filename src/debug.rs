//! Debugging over a local socket. A program started with `REGISTR_DEBUG=port:token` connects to the studio that
//! listens on 127.0.0.1: any window or the command line can be debugged the same way.
//! A message is a line of fields with tabs between them.
use crate::interp::{Frame, Interp, Res};
use crate::objects::Obj;
use crate::parser::{parse_expr, Method, Module};
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const VAR: &str = "REGISTR_DEBUG";
/// A place in the code: a module (`Документ.Продажа.ObjectModule`) and a line from 1.
pub type Place = (String, u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Run, Into, Over, Out, Stop }
#[derive(Clone, PartialEq, Debug)]
pub struct Level { pub module: String, pub method: String, pub line: u32 }
/// `depth` 1: a part of the variable above.
#[derive(Clone, PartialEq, Debug)]
pub struct Var { pub depth: u8, pub name: String, pub ty: String, pub text: String }
/// What the program tells the studio.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Stopped(Vec<Level>),
    Vars(usize, Vec<Var>),
    /// The answer to `Studio::eval`: its number and the value or the error.
    Value(u64, Result<String, String>),
    Message(String),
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

struct Call { module: Rc<Module>, method: Rc<Method>, line: u32, locals: Vec<Value>, this: Option<Rc<Obj>> }
#[derive(Default)]
struct Shared { points: Mutex<HashSet<Place>>, pause: AtomicBool, gone: AtomicBool, stop: AtomicBool }
pub struct Runtime {
    out: RefCell<TcpStream>, cmds: Receiver<Vec<String>>, shared: Arc<Shared>,
    calls: RefCell<Vec<Call>>,
    /// How the run goes on, and the depth of calls it was asked at.
    go: Cell<(Go, usize)>,
    /// An expression of the studio is being counted: its code does not stop.
    busy: Cell<bool>,
}
impl Runtime {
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
        let shared = Arc::new(Shared::default());
        // the points come first, so that nothing runs past them
        let mut l = String::new();
        r.read_line(&mut l).map_err(err)?;
        points(&shared, &unpack(&l));
        let (tx, cmds) = channel();
        let sh = shared.clone();
        std::thread::spawn(move || {
            for l in r.lines() {
                let Ok(l) = l else { break };
                let m = unpack(&l);
                match &*m[0] {
                    "points" => points(&sh, &m),
                    "pause" => sh.pause.store(true, Relaxed),
                    _ => { if m[0] == "go" && m.get(1).is_some_and(|x| x == "Stop") { sh.stop.store(true, Relaxed); } if tx.send(m).is_err() { break; } }
                }
            }
            sh.gone.store(true, Relaxed);
        });
        Ok(Runtime { out: RefCell::new(s), cmds, shared, calls: Default::default(), go: Cell::new((Go::Run, 0)), busy: Cell::new(false) })
    }
    fn send(&self, f: &[&str]) { if self.out.borrow_mut().write_all(pack(f).as_bytes()).is_err() { self.shared.gone.store(true, Relaxed); } }
    pub(crate) fn say(&self, t: &str) { self.send(&["message", t]); }
    pub(crate) fn enter(&self, f: &Frame, m: &Rc<Method>) { self.calls.borrow_mut().push(Call { module: f.module.clone(), method: m.clone(), line: 0, locals: f.locals.clone(), this: f.this.clone() }); }
    pub(crate) fn leave(&self) { self.calls.borrow_mut().pop(); }
    /// Before every statement.
    pub(crate) fn step(&self, i: &Interp, f: &Frame, line: u32) -> Res<()> {
        if self.busy.get() || self.shared.gone.load(Relaxed) { return Ok(()); }
        if self.shared.stop.load(Relaxed) { return Err("Выполнение остановлено отладчиком".into()); }
        // the lines of a text that `Выполнить` runs are not lines of the module
        let code = f.code.is_some();
        let depth = {
            let mut c = self.calls.borrow_mut();
            if let Some(c) = c.last_mut() { if !code { c.line = line; } c.locals.clone_from(&f.locals); }
            c.len()
        };
        let (go, at) = self.go.get();
        let stepped = match go { Go::Into => true, Go::Over => depth <= at, Go::Out => depth < at, _ => false };
        let here = || self.shared.points.lock().is_ok_and(|p| !p.is_empty() && p.contains(&(f.module.name.clone(), line)));
        if !(!code && stepped || self.shared.pause.swap(false, Relaxed) || !code && here()) { return Ok(()); }
        self.go.set((Go::Run, 0));
        let calls: Vec<(String, String, String)> = self.calls.borrow().iter().rev().map(|c| (c.module.name.clone(), c.method.name.name.to_string(), c.line.to_string())).collect();
        let mut m = vec!["stopped"];
        for c in &calls { m.extend([&*c.0, &*c.1, &*c.2]); }
        self.send(&m);
        self.vars(i, 0);
        loop {
            // the studio is closed: the program goes on without it
            let Ok(m) = self.cmds.recv() else { return Ok(()) };
            let n = |k: usize| m.get(k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            match &*m[0] {
                "go" => {
                    let go = match m.get(1).map(|x| &**x) { Some("Into") => Go::Into, Some("Over") => Go::Over, Some("Out") => Go::Out, Some("Stop") => return Err("Выполнение остановлено отладчиком".into()), _ => Go::Run };
                    self.go.set((go, depth));
                    return Ok(());
                }
                "vars" => self.vars(i, n(1)),
                "eval" => {
                    let r = self.count(i, n(2), m.get(3).map_or("", |x| x)).and_then(|v| Ok(self.show(i, &v)));
                    let (ok, t) = match r { Ok((_, t)) => ("1", t), Err(x) => ("0", x.to_string()) };
                    self.send(&["value", &m[1], ok, &t]);
                }
                _ => {}
            }
        }
    }
    fn count(&self, i: &Interp, level: usize, text: &str) -> Res {
        let (mut f, x) = {
            let c = self.calls.borrow();
            let c = c.iter().rev().nth(level).ok_or("Нет такого вызова")?;
            (Frame { module: c.module.clone(), method: Some(c.method.clone()), locals: c.locals.iter().take(c.method.locals.len()).cloned().collect(), more: vec![], code: None, this: c.this.clone(), error: None }, parse_expr(text, &c.method.locals)?)
        };
        self.busy.set(true);
        let r = i.eval(&mut f, &x);
        self.busy.set(false);
        r
    }
    fn vars(&self, i: &Interp, level: usize) {
        let vars: Vec<(Rc<str>, Value)> = {
            let c = self.calls.borrow();
            let Some(c) = c.iter().rev().nth(level) else { return };
            c.this.iter().map(|t| ("ЭтотОбъект".into(), Value::Obj(t.clone()))).chain(c.method.locals.iter().map(|s| s.name.clone()).zip(c.locals.iter().cloned())).collect()
        };
        let mut m = vec!["vars".to_string(), level.to_string()];
        let mut add = |d: &str, n: String, v: &Value| { let (ty, t) = self.show(i, v); m.extend([d.to_string(), n, ty, t]); };
        for (n, v) in &vars {
            add("0", n.to_string(), v);
            for (n, v) in parts(i, v) { add("1", n, &v); }
        }
        self.send(&m.iter().map(|x| &**x).collect::<Vec<_>>());
    }
    /// The type and the text of a value.
    fn show(&self, i: &Interp, v: &Value) -> (String, String) {
        let cut = |s: String| if s.chars().count() > 300 { s.chars().take(300).chain(['…']).collect() } else { s };
        match v {
            Value::Obj(o) => {
                let n = match &**o {
                    Obj::Array(a) => Some(a.borrow().len()), Obj::Struct(s) => Some(s.borrow().len()), Obj::Map(m) => Some(m.borrow().items.iter().flatten().count()),
                    Obj::RecordSet(s) => Some(s.rows.borrow().len()), Obj::Table(t) => Some(t.rows.borrow().len()), Obj::Branch(b) => Some(b.rows.rows.borrow().len()), Obj::Result(r) => Some(r.rows.len()), Obj::Selection { list, .. } => Some(list.len()),
                    _ => None,
                };
                let t = match &**o { Obj::Data(d) => { let m = &i.cfg.objects[d.meta]; format!("{}.{}", m.kind.ru(), m.name) } x => x.type_name().to_string() };
                (t, n.map_or(String::new(), |n| format!("({n})")))
            }
            Value::Str(s) => ("Строка".into(), cut(format!("\"{}\"", s.replace('"', "\"\"")))),
            Value::Ref(m, _) => { let m = &i.cfg.objects[*m]; (format!("{}Ссылка.{}", m.kind.ru(), m.name), cut(i.text(v).unwrap_or_else(|x| x.to_string()))) }
            v => (match v { Value::Num(_) => "Число", Value::Bool(_) => "Булево", Value::Date(_) => "Дата", Value::Undefined => "Неопределено", Value::Null => "NULL", _ => "Значение" }.into(), match v { Value::Undefined => "Неопределено".into(), Value::Bool(b) => if *b { "Истина" } else { "Ложь" }.into(), v => cut(v.text()) }),
        }
    }
}
/// What a value is made of, no more than a hundred parts.
fn parts(i: &Interp, v: &Value) -> Vec<(String, Value)> {
    let Value::Obj(o) = v else { return vec![] };
    let fields = |m: usize, t: Option<usize>, f: &RefCell<Vec<Value>>| { let m = &i.cfg.objects[m]; let n = match t { Some(t) => &m.tabs[t].fields, None => &m.fields }; n.iter().map(|x| x.name.clone()).zip(f.borrow().iter().cloned()).collect::<Vec<_>>() };
    match &**o {
        Obj::Struct(s) => s.borrow().iter().take(100).map(|n| (n.name.to_string(), n.value.clone())).collect(),
        Obj::KeyValue(k, v) => vec![("Ключ".into(), k.clone()), ("Значение".into(), v.clone())],
        Obj::Record(r) | Obj::RecordManager(r) => fields(r.meta, r.tab, &r.fields),
        Obj::Data(d) => { let mut f = fields(d.meta, None, &d.fields); f.extend(i.cfg.objects[d.meta].tabs.iter().map(|t| t.name.clone()).zip(d.tabs.iter().map(|t| Value::Obj(t.clone())))); f }
        Obj::Tree(t) => vec![("Строки".into(), Value::Obj(t.rows.clone()))],
        Obj::Leaf(l) => l.cols.borrow().iter().map(|c| c.name.to_string()).zip(l.cells.borrow().iter().cloned()).chain([("Строки".into(), Value::Obj(l.rows.clone()))]).collect(),
        Obj::Row(c, v) => c.borrow().iter().map(|c| c.name.to_string()).zip(v.borrow().iter().cloned()).collect(),
        Obj::Selection { rows, list, at } => match at.get().checked_sub(1).and_then(|k| list.get(k)) { Some(k) => rows.cols.iter().map(|c| c.0.clone()).zip(rows.rows[*k].iter().cloned()).collect(), None => vec![] },
        Obj::Array(_) | Obj::Map(_) | Obj::RecordSet(_) | Obj::Table(_) | Obj::Branch(_) => (0..100).map_while(|k| i.nth(v, k).ok().flatten().map(|x| (format!("[{k}]"), x))).collect(),
        _ => vec![],
    }
}
fn points(s: &Shared, m: &[String]) {
    if let Ok(mut p) = s.points.lock() { *p = m[1..].chunks_exact(2).filter_map(|c| Some((c[0].clone(), c[1].parse().ok()?))).collect(); }
}

// ---- the side of the studio ----

/// Listens for one program.
pub struct Studio { pub port: u16, pub token: String, pub events: Receiver<Event>, out: Arc<Mutex<Link>>, closed: Arc<AtomicBool>, next: Cell<u64> }
#[derive(Default)]
struct Link { to: Option<TcpStream>, points: Vec<Place> }
impl Studio {
    /// `wake` is called after every event.
    pub fn listen(points: Vec<Place>, wake: impl Fn() + Send + 'static) -> Result<Studio, String> {
        let l = TcpListener::bind(("127.0.0.1", 0)).map_err(|x| x.to_string())?;
        l.set_nonblocking(true).map_err(|x| x.to_string())?;
        let port = l.local_addr().map_err(|x| x.to_string())?.port();
        // other programs of this computer can reach the port: only the one we started knows the key
        let token = crate::value::hex(&crate::db::new_id());
        let (tx, events) = channel();
        let out = Arc::new(Mutex::new(Link { to: None, points }));
        let closed = Arc::new(AtomicBool::new(false));
        let (o, c, t) = (out.clone(), closed.clone(), token.clone());
        std::thread::spawn(move || { serve(&l, &t, &o, &c, &tx, &wake); let _ = tx.send(Event::Closed); wake(); });
        Ok(Studio { port, token, events, out, closed, next: Cell::new(0) })
    }
    /// What to put in `REGISTR_DEBUG`.
    pub fn address(&self) -> String { format!("{}:{}", self.port, self.token) }
    fn send(&self, f: &[&str]) { if let Ok(mut l) = self.out.lock() { if let Some(s) = &mut l.to { let _ = s.write_all(pack(f).as_bytes()); } } }
    pub fn points(&self, p: Vec<Place>) {
        if let Ok(mut l) = self.out.lock() { let m = pack_points(&p); l.points = p; if let Some(s) = &mut l.to { let _ = s.write_all(m.as_bytes()); } }
    }
    pub fn go(&self, g: Go) { self.send(&["go", &format!("{g:?}")]); }
    pub fn pause(&self) { self.send(&["pause"]); }
    pub fn vars(&self, level: usize) { self.send(&["vars", &level.to_string()]); }
    pub fn eval(&self, level: usize, text: &str) -> u64 {
        let n = self.next.get() + 1;
        self.next.set(n);
        self.send(&["eval", &n.to_string(), &level.to_string(), text]);
        n
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        self.closed.store(true, Relaxed);
        if let Ok(l) = self.out.lock() { if let Some(s) = &l.to { let _ = s.shutdown(std::net::Shutdown::Both); } }
    }
}
fn pack_points(p: &[Place]) -> String {
    let n: Vec<String> = p.iter().map(|p| p.1.to_string()).collect();
    pack(&std::iter::once("points").chain(p.iter().zip(&n).flat_map(|(p, n)| [&*p.0, &**n])).collect::<Vec<_>>())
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
        let _ = s.set_read_timeout(None);
        let Ok(mut o) = out.lock() else { return };
        let mut s = s;
        if s.write_all(pack_points(&o.points).as_bytes()).is_err() { continue; }
        o.to = Some(s);
        break r;
    };
    let mut l = String::new();
    while { l.clear(); r.read_line(&mut l).is_ok_and(|n| n > 0) } {
        let m = unpack(&l);
        let n = |k: usize| m.get(k).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let e = match &*m[0] {
            "stopped" => Event::Stopped(m[1..].chunks_exact(3).map(|c| Level { module: c[0].clone(), method: c[1].clone(), line: c[2].parse().unwrap_or(0) }).collect()),
            "vars" if m.len() > 1 => Event::Vars(n(1) as usize, m[2..].chunks_exact(4).map(|c| Var { depth: (c[0] == "1") as u8, name: c[1].clone(), ty: c[2].clone(), text: c[3].clone() }).collect()),
            "value" if m.len() > 3 => Event::Value(n(1), if m[2] == "1" { Ok(m[3].clone()) } else { Err(m[3].clone()) }),
            "message" if m.len() > 1 => Event::Message(m[1].clone()),
            _ => continue,
        };
        if tx.send(e).is_err() { return; }
        wake();
    }
}
