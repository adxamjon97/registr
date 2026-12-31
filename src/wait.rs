//! `Асинх`, `Ждать` and `Обещание`: a method that waits for an answer is put aside and goes on when the answer comes; the window works meanwhile.
//!
//! The parser takes every `Ждать` out of its expression into a statement of its own, in the order things are counted. So a method stops only between statements, and its place is a short list of numbers: which statement of which block, how far a loop has come.

use crate::extra::{made, of, Extra};
use crate::interp::{num, Exc, Flow, Frame, Interp, Res};
use crate::lexer::Sym;
use crate::parser::{Expr, Op, St, Stmt};
use crate::value::Value;
use std::any::Any;
use std::cell::RefCell;

/// The name `Ждать` is called by inside.
pub(crate) const WAIT: &str = "\0ждать";
pub(crate) fn wait_for(x: Expr) -> Expr { let a = vec![Some(x)]; Expr::Call(crate::parser::Spot::new(Sym::new(WAIT), &a), a) }

// ---- the parser's part
fn any(e: &Expr, f: &dyn Fn(&Expr) -> bool) -> bool {
    f(e) || match e {
        Expr::Const(_) | Expr::Local(_) | Expr::Name(_) => false,
        Expr::Prop(a, _) | Expr::Not(a) | Expr::Neg(a) | Expr::Sum(a) => any(a, f),
        Expr::Index(a, b) | Expr::Bin(_, a, b) => any(a, f) || any(b, f),
        Expr::Call(_, a) | Expr::New(_, a) | Expr::NewDyn(a) => a.iter().flatten().any(|x| any(x, f)),
        Expr::Method(o, _, a) => any(o, f) || a.iter().flatten().any(|x| any(x, f)),
        Expr::Tern(t) => any(&t.0, f) || any(&t.1, f) || any(&t.2, f),
    }
}
fn is_wait(e: &Expr) -> bool { matches!(e, Expr::Call(n, _) if &*n.low == WAIT) }
fn has(e: &Expr) -> bool { any(e, &is_wait) }
fn calls(e: &Expr) -> bool { any(e, &|x| matches!(x, Expr::Call(..) | Expr::Method(..) | Expr::New(..) | Expr::NewDyn(_))) }
/// Makes the statements of a method so that each `Ждать` stands alone: `А = Ждать Б`, `Ждать Б` or `Возврат Ждать Б`.
#[derive(Default)]
pub(crate) struct Lower { n: usize, line: u32 }
impl Lower {
    fn temp(&mut self, x: Expr, pre: &mut Vec<Stmt>) -> Expr {
        self.n += 1;
        let s = Sym::new(&format!("\0{}", self.n));
        pre.push(Stmt { line: self.line, kind: St::Assign(Expr::Name(s.clone()), x) });
        Expr::Name(s)
    }
    fn take(e: &mut Expr) -> Expr { std::mem::replace(e, Expr::Const(Value::Undefined)) }
    fn lift(&mut self, e: &mut Expr, pre: &mut Vec<Stmt>) {
        if !has(e) { return }
        let mut kids: Vec<&mut Expr> = match e {
            // the second one is not always counted
            Expr::Bin(op @ (Op::And | Op::Or), a, b) if has(b) => {
                self.lift(a, pre);
                let t = self.temp(Self::take(a), pre);
                let yes = matches!(op, Op::And);
                let mut inner = vec![];
                self.lift(b, &mut inner);
                let Expr::Name(s) = &t else { return };
                inner.push(Stmt { line: self.line, kind: St::Assign(Expr::Name(s.clone()), Self::take(b)) });
                pre.push(Stmt { line: self.line, kind: St::If(vec![(if yes { Expr::Name(s.clone()) } else { Expr::Not(Expr::Name(s.clone()).into()) }, inner)], vec![]) });
                *e = t;
                return;
            }
            Expr::Tern(t) if has(&t.1) || has(&t.2) => {
                self.lift(&mut t.0, pre);
                let v = self.temp(Expr::Const(Value::Undefined), pre);
                let Expr::Name(s) = &v else { return };
                let mut arm = |x: &mut Expr| { let mut p = vec![]; self.lift(x, &mut p); p.push(Stmt { line: self.line, kind: St::Assign(Expr::Name(s.clone()), Self::take(x)) }); p };
                let (y, n) = (arm(&mut t.1), arm(&mut t.2));
                pre.push(Stmt { line: self.line, kind: St::If(vec![(Self::take(&mut t.0), y)], n) });
                *e = v;
                return;
            }
            Expr::Const(_) | Expr::Local(_) | Expr::Name(_) => return,
            Expr::Prop(a, _) | Expr::Not(a) | Expr::Neg(a) | Expr::Sum(a) => vec![a],
            Expr::Index(a, b) | Expr::Bin(_, a, b) => vec![a, b],
            Expr::Call(_, a) | Expr::New(_, a) | Expr::NewDyn(a) => a.iter_mut().flatten().collect(),
            Expr::Method(o, _, a) => std::iter::once(&mut **o).chain(a.iter_mut().flatten()).collect(),
            Expr::Tern(t) => vec![&mut t.0],
        };
        // what is called before the last `Ждать` keeps its turn
        let last = kids.iter().rposition(|k| has(k)).unwrap_or(0);
        for (n, k) in kids.iter_mut().enumerate().take(last + 1) {
            self.lift(k, pre);
            if n < last && calls(k) { let x = Self::take(k); **k = self.temp(x, pre) }
        }
        if is_wait(e) { let x = Self::take(e); *e = self.temp(x, pre) }
    }
    /// The same for a place where `Ждать` itself may stay.
    fn top(&mut self, e: &mut Expr, pre: &mut Vec<Stmt>) { if let (true, Expr::Call(_, a)) = (is_wait(e), &mut *e) { if let Some(Some(x)) = a.first_mut() { self.lift(x, pre) } } else { self.lift(e, pre) } }
    pub(crate) fn block(&mut self, b: Vec<Stmt>) -> Vec<Stmt> {
        let mut out = Vec::with_capacity(b.len());
        for s in b {
            self.line = s.line;
            let line = s.line;
            let kind = match s.kind {
                St::Assign(mut t, mut x) => { if has(&t) { self.lift(&mut t, &mut out) } self.top(&mut x, &mut out); St::Assign(t, x) }
                St::Expr(mut x) => { self.top(&mut x, &mut out); St::Expr(x) }
                St::Return(Some(mut x)) => { self.top(&mut x, &mut out); St::Return(Some(x)) }
                St::Execute(mut x) => { self.lift(&mut x, &mut out); St::Execute(x) }
                St::Raise(mut a) => { for x in a.iter_mut().flatten() { self.lift(x, &mut out) } St::Raise(a) }
                St::If(arms, other) => self.arms(arms.into(), other, &mut out),
                St::While(mut c, b) => {
                    if has(&c) {
                        let mut all = vec![];
                        self.lift(&mut c, &mut all);
                        all.push(Stmt { line, kind: St::If(vec![(Expr::Not(c.into()), vec![Stmt { line, kind: St::Break }])], vec![]) });
                        all.append(&mut self.block(b));
                        St::While(Expr::Const(Value::Bool(true)), all)
                    } else { St::While(c, self.block(b)) }
                }
                St::For(v, mut a, mut z, b) => {
                    self.lift(&mut a, &mut out);
                    if has(&z) && calls(&a) { a = self.temp(a, &mut out) }
                    self.lift(&mut z, &mut out);
                    St::For(v, a, z, self.block(b))
                }
                St::Each(v, mut x, b) => { self.lift(&mut x, &mut out); St::Each(v, x, self.block(b)) }
                St::Try(a, b) => St::Try(self.block(a), self.block(b)),
                k => k,
            };
            out.push(Stmt { line, kind });
        }
        out
    }
    /// A condition that waits begins an `Если` of its own inside `Иначе`.
    fn arms(&mut self, mut arms: std::collections::VecDeque<(Expr, Vec<Stmt>)>, other: Vec<Stmt>, pre: &mut Vec<Stmt>) -> St {
        let mut done = vec![];
        while let Some((mut c, b)) = arms.pop_front() {
            if has(&c) {
                if !done.is_empty() {
                    arms.push_front((c, b));
                    let (mut inner, line) = (vec![], self.line);
                    let kind = self.arms(arms, other, &mut inner);
                    inner.push(Stmt { line, kind });
                    return St::If(done, inner);
                }
                self.lift(&mut c, pre);
            }
            done.push((c, self.block(b)));
        }
        St::If(done, self.block(other))
    }
}
/// Whether something is waited for inside a statement that `Lower` has made.
fn waits(s: &Stmt) -> bool {
    let all = |b: &[Stmt]| b.iter().any(waits);
    match &s.kind {
        St::Assign(_, x) | St::Expr(x) | St::Return(Some(x)) => is_wait(x),
        St::If(a, o) => a.iter().any(|a| all(&a.1)) || all(o),
        St::While(_, b) | St::For(_, _, _, b) | St::Each(_, _, b) => all(b),
        St::Try(a, b) => all(a) || all(b),
        _ => false,
    }
}

// ---- a promise
type Then = Box<dyn FnOnce(&Interp, Res) -> Res<()>>;
enum State { Open(Vec<Then>), Done(Res) }
/// `Обещание`: what an `Асинх` function gives at once; the value comes later.
pub(crate) struct Promise(RefCell<State>);
impl Extra for Promise {
    fn kind(&self) -> &'static str { "Обещание" }
    fn any(&self) -> &dyn Any { self }
}
impl Promise {
    pub(crate) fn open() -> Value { Value::Obj(made(Promise(RefCell::new(State::Open(vec![]))))) }
    pub(crate) fn done(r: Res) -> Value { Value::Obj(made(Promise(RefCell::new(State::Done(r))))) }
    /// The answer has come; the second one is not listened to. An error that nobody waits for is given back.
    pub(crate) fn settle(&self, i: &Interp, r: Res) -> Res<()> {
        let mut s = self.0.borrow_mut();
        let State::Open(all) = &mut *s else { return Ok(()) };
        let all = std::mem::take(all);
        *s = State::Done(r.clone());
        drop(s);
        if all.is_empty() { return r.map(|_| ()) }
        let mut bad = Ok(());
        for f in all { let x = f(i, r.clone()); if bad.is_ok() { bad = x } }
        bad
    }
    fn then(&self, i: &Interp, f: Then) -> Res<()> {
        let mut s = self.0.borrow_mut();
        let r = match &mut *s { State::Open(all) => { all.push(f); return Ok(()) } State::Done(r) => r.clone() };
        drop(s);
        f(i, r)
    }
}
/// Does something with the value, now or when it comes. What is no promise is its own value.
pub(crate) fn then(i: &Interp, v: &Value, f: impl FnOnce(&Interp, Res) -> Res<()> + 'static) -> Res<()> { match of::<Promise>(v) { Some(p) => p.then(i, Box::new(f)), None => f(i, Ok(v.clone())) } }
/// `Ждать` where nothing can be put aside: only what has come already.
pub(crate) fn now(v: &Value) -> Res {
    match of::<Promise>(v).map(|p| p.0.borrow()) { None => Ok(v.clone()), Some(s) => match &*s { State::Done(r) => r.clone(), State::Open(_) => Err("«Ждать» можно употреблять только в процедурах и функциях «Асинх»".into()) } }
}

// ---- a method that can be put aside
/// Where a block, a loop or an attempt has stopped; the outer ones are last.
enum Place { At(usize), Arm(usize), For(rust_decimal::Decimal, rust_decimal::Decimal), Each(Value, usize), Try(Option<Option<Exc>>) }
enum Step { Go(Flow), Wait(Value) }
struct Run { f: Frame, places: Vec<Place>, answer: Option<Res>, promise: Value, /** The safe mode it was called in. */ safe: Option<String> }
impl Run {
    fn block(&mut self, i: &Interp, b: &[Stmt]) -> Res<Step> {
        let from = if self.answer.is_some() { match self.places.pop() { Some(Place::At(k)) => k, _ => 0 } } else { 0 };
        let measured = crate::profile::on();
        // the statement that goes on was counted when it began
        let mut past = if self.answer.is_some() { b.get(from).map_or(0, |s| s.line) } else { 0 };
        for (k, s) in b.iter().enumerate().skip(from) {
            let mark = if measured { crate::profile::line(s.line, std::mem::replace(&mut past, s.line)) } else { None };
            let end = || if let Some(m) = mark { crate::profile::line_end(m) };
            if !waits(s) { let r = i.block(&mut self.f, std::slice::from_ref(s)); end(); match r? { Flow::Next => continue, x => return Ok(Step::Go(x)) } }
            if self.answer.is_none() { i.step_on(&mut self.f, s.line)? }
            let r = self.stmt(i, s);
            end();
            match r {
                Ok(Step::Go(Flow::Next)) => {}
                Ok(Step::Wait(p)) => { self.places.push(Place::At(k)); return Ok(Step::Wait(p)) }
                Ok(x) => return Ok(x),
                Err(mut x) => { if let Some(d) = &i.debug { if x.place.is_empty() { d.fault(i, &mut self.f, &x.text)? } } let f = &self.f; x.at(|| format!("{}({})", f.module.name, s.line), &f.module.text, s.line); return Err(x) }
            }
        }
        Ok(Step::Go(Flow::Next))
    }
    /// The value of `Ждать`; the second `Err`: it has not come.
    fn wait(&mut self, i: &Interp, x: &Expr) -> Res<Result<Value, Value>> {
        if let Some(r) = self.answer.take() { return r.map(Ok) }
        let Expr::Call(_, a) = x else { return Ok(Ok(Value::Undefined)) };
        let v = match a.first() { Some(Some(x)) => i.eval(&mut self.f, x)?, _ => Value::Undefined };
        if of::<Promise>(&v).is_some_and(|p| matches!(&*p.0.borrow(), State::Open(_))) { return Ok(Err(v)) }
        now(&v).map(Ok)
    }
    fn stmt(&mut self, i: &Interp, s: &Stmt) -> Res<Step> {
        // inside of what has been put aside the way goes back to its place
        let back = if self.answer.is_some() && !matches!(&s.kind, St::Assign(..) | St::Expr(_) | St::Return(_) | St::While(..)) { self.places.pop() } else { None };
        // a loop: `Some` ends it
        let end = |r: Step| match r { Step::Go(Flow::Break) => Some(Step::Go(Flow::Next)), Step::Go(Flow::Next | Flow::Continue) => None, r => Some(r) };
        match &s.kind {
            St::Assign(t, x) => match self.wait(i, x)? { Ok(v) => i.assign(&mut self.f, t, v)?, Err(p) => return Ok(Step::Wait(p)) },
            St::Expr(x) => if let Err(p) = self.wait(i, x)? { return Ok(Step::Wait(p)) },
            St::Return(Some(x)) => return Ok(match self.wait(i, x)? { Ok(v) => { self.f.ret = v; Step::Go(Flow::Return) } Err(p) => Step::Wait(p) }),
            St::If(arms, other) => {
                let mut k = arms.len();
                if let Some(Place::Arm(n)) = back { k = n } else { for (n, (c, _)) in arms.iter().enumerate() { if i.cond(&mut self.f, c)? { k = n; break } } }
                let r = self.block(i, arms.get(k).map_or(other, |a| &a.1))?;
                if let Step::Wait(_) = r { self.places.push(Place::Arm(k)) }
                return Ok(r);
            }
            St::While(c, b) => while self.answer.is_some() || i.cond(&mut self.f, c)? { if let Some(r) = end(self.block(i, b)?) { return Ok(r) } },
            St::For(v, a, z, b) => {
                let (mut n, z) = match back { Some(Place::For(n, z)) => (n, z), _ => (num(&i.eval(&mut self.f, a)?)?, num(&i.eval(&mut self.f, z)?)?) };
                loop {
                    if self.answer.is_none() { i.assign(&mut self.f, v, Value::Num(n))?; if n > z { break } }
                    let r = self.block(i, b)?;
                    if let Step::Wait(_) = r { self.places.push(Place::For(n, z)) }
                    if let Some(r) = end(r) { return Ok(r) }
                    n = num(&i.eval(&mut self.f, v)?)? + rust_decimal::Decimal::ONE;
                }
            }
            St::Each(v, x, b) => {
                let (c, mut n) = match back { Some(Place::Each(c, n)) => (c, n), _ => (i.eval(&mut self.f, x)?, 0) };
                loop {
                    if self.answer.is_none() { let Some(x) = i.nth(&c, n)? else { break }; i.assign(&mut self.f, v, x)? }
                    let r = self.block(i, b)?;
                    if let Step::Wait(_) = r { self.places.push(Place::Each(c, n)); return Ok(r) }
                    if let Some(r) = end(r) { return Ok(r) }
                    n += 1;
                }
            }
            St::Try(a, b) => {
                let old = if let Some(Place::Try(Some(old))) = back { old } else {
                    match self.block(i, a) { Err(x) if i.broken() => return Err(x), Err(x) => self.f.error.replace(x), Ok(r) => { if let Step::Wait(_) = r { self.places.push(Place::Try(None)) } return Ok(r) } }
                };
                let r = self.block(i, b);
                if let Ok(Step::Wait(_)) = r { self.places.push(Place::Try(Some(old))) } else { self.f.error = old }
                return r;
            }
            _ => {}
        }
        Ok(Step::Go(Flow::Next))
    }
}
impl Interp {
    /// Runs an `Асинх` method up to the first answer that has not come. Its parameters go by value.
    pub(crate) fn begin(&self, f: Frame) -> Res {
        let promise = Promise::open();
        let func = f.method.as_ref().is_some_and(|m| m.func);
        let r = self.go_on(Run { f, places: vec![], answer: None, promise: promise.clone(), safe: self.safe_profile() });
        // nobody holds the promise of a procedure, so its error goes the usual way; that of a function waits for `Ждать`
        if !func { r? }
        Ok(promise)
    }
    fn go_on(&self, mut run: Run) -> Res<()> {
        let Some(m) = run.f.method.clone() else { return Ok(()) };
        self.depth.set(self.depth.get() + 1);
        if let Some(d) = &self.debug { d.enter(&run.f, &m) }
        let modes = self.begin_module(&run.f.module, &m.body);
        self.safe_again(&run.safe);
        let watch = crate::profile::method(&run.f.module, &m.name.name, run.answer.is_none());
        let r = run.block(self, &m.body);
        drop(watch);
        self.end_module(modes);
        if let Some(d) = &self.debug { d.leave() }
        self.depth.set(self.depth.get() - 1);
        if self.depth.get() == 0 { self.modes.reuse.clear(false); self.modes.app.broken.set(false) }
        let r = match r {
            Ok(Step::Wait(p)) => return then(self, &p, move |i, v| { run.answer = Some(v); i.go_on(run) }),
            Ok(_) => Ok(std::mem::replace(&mut run.f.ret, Value::Undefined)), Err(mut x) => { x.leaves(); Err(x) }
        };
        let Some(p) = of::<Promise>(&run.promise) else { return Ok(()) };
        let alone = matches!(&*p.0.borrow(), State::Open(all) if all.is_empty());
        if let (true, Err(x), 0) = (alone, &r, self.depth.get()) { self.journal_fault(x) }
        p.settle(self, r)
    }
}
#[cfg(test)]
mod tests {
    use crate::parser::parse_module;
    /// Every `Ждать` stands alone, and a method without it is left as it was.
    #[test]
    fn a_wait_stands_alone() {
        let m = parse_module("М", "Асинх Функция А()\nВозврат 1 + (Ждать Б(Ждать В())) * 2;\nКонецФункции\nАсинх Функция Г()\nВозврат 1;\nКонецФункции\nФункция Д()\nВозврат 1;\nКонецФункции", &Default::default()).unwrap();
        assert_eq!(m.all().map(|f| (f.later, f.body.len())).collect::<Vec<_>>(), [(true, 3), (true, 1), (false, 1)]);
    }
}
