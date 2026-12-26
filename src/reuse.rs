//! `ПовторноеИспользованиеВозвращаемыхЗначений` of a common module: a function called from another module with the same parameters gives what it gave before.
//! «На время вызова»: until the action of the person or of a job is over; «На время сеанса»: 20 minutes, or 6 without a use. `ОбновитьПовторноИспользуемыеЗначения` forgets everything.
use crate::text::Text;
use crate::interp::{Interp, Res};
use crate::objects::{Key, Obj};
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const LIFE: Duration = Duration::from_secs(20 * 60);
const IDLE: Duration = Duration::from_secs(6 * 60);
/// So many values of a session are kept; one more, and all are forgotten.
const MOST: usize = 20_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Reuse { No, Call, Session }
/// What was computed and when it was asked for last.
struct Had { value: Value, made: Instant, used: Cell<Instant>, call: bool }
/// The module, the method, whether rights were looked at, the parameters.
type What = (usize, Text, bool, Vec<Key>);
#[derive(Default)]
pub struct Kept { of: RefCell<crate::fast::Map<usize, Reuse>>, all: RefCell<HashMap<What, Had>>, /** There is something of the call. */ short: Cell<bool>, /** Changes when everything is forgotten: what was being computed then is not kept. */ turn: Cell<u64> }
impl Kept {
    /// `all`: values of the session, too.
    pub(crate) fn clear(&self, all: bool) {
        if all { self.turn.set(self.turn.get() + 1) } else if !self.short.get() { return }
        self.short.set(false);
        let mut m = self.all.borrow_mut();
        // values may be big and are let go after the map is free
        let gone: Vec<Had> = if all { m.drain().map(|x| x.1).collect() } else { let k: Vec<What> = m.iter().filter(|x| x.1.call).map(|x| x.0.clone()).collect(); k.iter().filter_map(|k| m.remove(k)).collect() };
        drop(m);
        drop(gone);
    }
}
/// Parameters that can be compared: plain values, and fixed collections of them. `None`: the function runs each time.
fn keys(a: &[Value]) -> Option<Vec<Key>> {
    fn put(v: &Value, out: &mut Vec<Key>) -> Option<()> {
        let Value::Obj(o) = v else { out.push(Key::of(v)); return Some(()) };
        // a mark and a length before the parts, so that different shapes never look alike
        let mark = |t: &str, n: usize, out: &mut Vec<Key>| out.push(Key::Name(format!("\0{t}").into(), n.to_string().into()));
        match &**o {
            Obj::Fixed(x) => match &**x {
                Obj::Array(l) => { mark("м", l.borrow().len(), out); for v in l.borrow().iter() { put(v, out)? } }
                Obj::Struct(s) => { mark("с", s.borrow().len(), out); for n in s.borrow().iter() { out.push(Key::Str(n.low.clone())); put(&n.value, out)? } }
                Obj::Map(m) => { let m = m.borrow(); mark("т", m.index.len(), out); for (k, v) in m.items.iter().flatten() { put(k, out)?; put(v, out)? } }
                _ => return None,
            },
            Obj::Module(_) | Obj::Manager(_) => return None,
            _ => return None,
        }
        Some(())
    }
    let mut out = vec![];
    for v in a { put(v, &mut out)? }
    Some(out)
}
impl Interp {
    fn reuse_of(&self, module: usize) -> Reuse {
        if let Some(r) = self.modes.reuse.of.borrow().get(&module) { return *r }
        let (name, _, _) = &self.cfg.modules[module];
        let t = crate::meta::read(&self.cfg.root.join("CommonModules").join(format!("{name}.xml"))).unwrap_or_default();
        let r = if t.contains("<ReturnValuesReuse>DuringSession<") { Reuse::Session } else if t.contains("<ReturnValuesReuse>DuringRequest<") { Reuse::Call } else { Reuse::No };
        self.modes.reuse.of.borrow_mut().insert(module, r);
        r
    }
    /// Whether functions of this module run each time they are called.
    pub(crate) fn never_reused(&self, module: usize) -> bool { self.reuse_of(module) == Reuse::No }
    /// A function of a common module that another module calls; `run` computes it.
    pub(crate) fn reused(&self, module: usize, low: &str, func: bool, a: &mut Vec<Value>, run: impl FnOnce(&mut Vec<Value>) -> Res) -> Res {
        let how = self.reuse_of(module);
        let kept = &self.modes.reuse;
        let key = if how == Reuse::No || !func { None } else { keys(a) };
        let Some(key) = key.map(|k| (module, Text::from(low), self.limited(), k)) else { return run(a) };
        let now = Instant::now();
        if let Some(h) = kept.all.borrow().get(&key) { if now - h.made < LIFE && now - h.used.get() < IDLE { h.used.set(now); return Ok(h.value.clone()) } }
        let turn = kept.turn.get();
        let v = run(a)?;
        if kept.turn.get() == turn {
            if kept.all.borrow().len() >= MOST { kept.clear(true) }
            let call = how == Reuse::Call;
            if call { kept.short.set(true) }
            let now = Instant::now();
            let old = kept.all.borrow_mut().insert(key, Had { value: v.clone(), made: now, used: Cell::new(now), call });
            drop(old);
        }
        Ok(v)
    }
}
