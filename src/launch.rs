//! The start and the end of the work in a window: events of the module of the managed application, its exported variables and procedures that all client modules see, and idle handlers that belong to no form.
use crate::text::Text;
use crate::interp::{truth, Interp, Res};
use crate::jobs::{given, need};
use crate::parser::Module;
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct App {
    module: RefCell<Option<Option<Rc<Module>>>>,
    vars: RefCell<HashMap<Text, Value>>,
    /// Names of its exported variables, in lower case.
    open: RefCell<Option<Rc<Vec<Text>>>>,
    /// Whether the statements outside its methods have run, or run now.
    begun: Cell<bool>,
    waits: RefCell<Vec<crate::form::Wait>>,
    /// Work in threads of its own that a promise waits for.
    pub(crate) away: RefCell<Vec<crate::oauth::Away>>,
    /// See `programs.rs`: whether there is a window, programs that somebody waits for, what is written at its foot, whether the person holds the keys of a break.
    pub(crate) window: Cell<bool>, pub(crate) programs: RefCell<Vec<crate::programs::Working>>, pub(crate) state: RefCell<Option<crate::programs::State>>,
    /// Forms of a test, see `form_steps.rs`.
    pub(crate) steps: Rc<crate::form_steps::Screen>,
    pub(crate) held: Cell<Option<fn() -> bool>>, pub(crate) looked: Cell<Option<Instant>>, pub(crate) broken: Cell<bool>,
}
const NAME: &str = "МодульУправляемогоПриложения";
/// Its place in the folder of a configuration.
const FILE: &str = "Ext/ManagedApplicationModule.bsl";
/// Whether modules of this configuration run when a window opens: that may take seconds, and the person has to see that something goes on.
pub fn begins(root: &std::path::Path) -> bool {
    std::fs::read(root.join(FILE)).is_ok_and(|t| { let t = String::from_utf8_lossy(&t).to_lowercase(); ["началаработысистемы", "началеработысистемы", "beforestart", "onstart"].iter().any(|n| t.contains(n)) })
}

impl Interp {
    fn app_module(&self) -> Res<Option<Rc<Module>>> {
        if let Some(m) = &*self.modes.app.module.borrow() { return Ok(m.clone()) }
        let m = crate::outline::module(NAME, &self.cfg.root.join(FILE), &HashSet::new()).map_err(|x| format!("{NAME}: {x}"))?;
        let m = (!m.methods.is_empty() || !m.vars.is_empty() || !m.body.is_empty()).then(|| Rc::new(m));
        *self.modes.app.module.borrow_mut() = Some(m.clone());
        if let Some(m) = &m { for v in &m.vars { self.modes.app.vars.borrow_mut().entry(v.low.clone()).or_insert(Value::Undefined); } }
        Ok(m)
    }
    /// Runs the statements of the module that stand outside its methods, once: before the first event, or before a client module needs its variables or methods.
    fn app_begin(&self) -> Res<()> {
        let Some(m) = self.app_module()? else { return Ok(()) };
        if m.body.is_empty() || self.modes.app.begun.replace(true) { return Ok(()) }
        self.run_body(&m, None)
    }
    /// The same where nobody waits for an error: it is told to the person.
    fn app_ready(&self) { if let Err(x) = self.app_begin() { self.say(format!("{NAME}: {x}"), None) } }
    /// Variables that every client module sees, those with `Экспорт`: its modules must not take them for their own.
    pub(crate) fn app_names(&self) -> Rc<Vec<Text>> {
        if let Some(v) = &*self.modes.app.open.borrow() { return v.clone() }
        let v = Rc::new(self.app_module().ok().flatten().map(|m| m.shown.clone()).unwrap_or_default());
        *self.modes.app.open.borrow_mut() = Some(Rc::clone(&v));
        v
    }
    /// A variable that all see.
    pub(crate) fn app_get(&self, low: &str) -> Option<Value> { if !self.app_names().iter().any(|n| **n == *low) { return None } self.app_ready(); self.modes.app.vars.borrow().get(low).cloned() }
    /// A variable of the module as its own methods see it.
    pub(crate) fn app_own(&self, m: &Module, low: &str) -> Option<Value> { if m.name == NAME { self.modes.app.vars.borrow().get(low).cloned() } else { None } }
    /// `false`: there is no such variable, or the module `m` does not see it.
    pub(crate) fn app_put(&self, m: &Module, low: &str, v: Value) -> bool {
        if m.name != NAME { if !self.app_names().iter().any(|n| **n == *low) { return false } self.app_ready() }
        match self.modes.app.vars.borrow_mut().get_mut(low) { Some(x) => { *x = v; true } None => false }
    }
    /// An exported method of the module of the application, called by its name alone.
    pub(crate) fn app_call(&self, low: &str, a: &mut Vec<Value>) -> Option<Res> {
        match self.app_module() { Ok(Some(m)) if m.method(low).is_some_and(|f| f.export) => Some(self.app_begin().and_then(|_| self.call_module(m, low, a, None))), Ok(_) => None, Err(x) => Some(Err(x)) }
    }
    /// An event of the application; gives back its parameters. `None`: nobody handles it.
    fn app_event(&self, name: &str, mut a: Vec<Value>) -> Res<Option<Vec<Value>>> {
        let Some(m) = self.app_module()? else { return Ok(None) };
        self.app_begin()?;
        let low = name.to_lowercase();
        let Some(f) = m.method(&low) else { return Ok(None) };
        a.truncate(f.params.len());
        self.call_module(m, &low, &mut a, None)?;
        Ok(Some(a))
    }
    /// A window has opened for a user: `ПередНачаломРаботыСистемы`, then `ПриНачалеРаботыСистемы`. `false`: the configuration does not let him work.
    pub fn begin_work(&self) -> Res<bool> {
        let a = self.app_event("ПередНачаломРаботыСистемы", vec![Value::Bool(false)]);
        self.caption.begun.set(true);
        let a = a?;
        if a.is_some_and(|a| matches!(a.first(), Some(Value::Bool(true)))) { return Ok(false) }
        self.app_event("ПриНачалеРаботыСистемы", vec![])?;
        Ok(true)
    }
    /// The start of the work without a window: what the modules open and ask goes to `say`. Whether they let the person work, and how long their handlers were waited for.
    pub fn begin_alone(&self, say: &dyn Fn(String)) -> Result<(bool, Duration), String> {
        let i = self;
        let (t, mut waited) = (Instant::now(), Duration::ZERO);
        let r = i.begin_work();
        // forms of the start that are open still: such a one may look every few seconds whether its job is done
        let open = std::cell::Cell::new(0);
        let tell = || {
            if let Err(x) = i.ended_all() { say(format!("ошибка: {x}")) }
            for m in i.messages.borrow_mut().drain(..).chain(i.notices.borrow_mut().drain(..)) { say(format!("сообщение: {m}")) }
            for a in std::mem::take(&mut *i.asks.borrow_mut()) {
                use crate::form::{form, Ask};
                open.set(open.get() + match a { Ask::Open(_) => 1, Ask::Close(_) => -1, _ => 0 });
                say(match a {
                    Ask::Open(f) => format!("форма: {}", form(&f).def.name), Ask::Close(f) => format!("закрыта: {}", form(&f).def.name), Ask::Question { text, buttons, .. } => format!("вопрос: {text} [{}]", buttons.iter().map(|b| b.1.as_str()).collect::<Vec<_>>().join(", ")),
                    Ask::Warning { text, .. } => format!("предупреждение: {text}"), Ask::Link(l) => format!("переход: {l}"), _ => "окно ждет ответа".into(),
                })
            }
        };
        tell();
        let ok = r.map_err(|x| x.to_string())?;
        // handlers that wait a moment belong to the start, too
        let mut long = 0;
        while ok && t.elapsed() < Duration::from_secs(60) {
            let near = Duration::from_secs(if open.get() > 0 && long < 3 { 6 } else { 2 });
            let Some(rest) = i.idle_at().map(|at| at.saturating_duration_since(Instant::now())).filter(|rest| *rest < near) else { break };
            long += (rest > Duration::from_secs(2)) as u32;
            waited += rest;
            std::thread::sleep(rest);
            let now = Instant::now();
            for x in i.app_idle(now).into_iter().chain(i.idle(now).into_iter().map(|x| x.1)) { if let Err(x) = x { say(format!("ошибка: {x}")) } }
            tell();
            if let Some(l) = i.leaving() { say(format!("завершение работы{}", if l.again { ", затем новый запуск" } else { "" })); break }
        }
        for x in i.finish_jobs() { say(format!("ошибка задания: {x}")) }
        tell();
        Ok((ok, waited))
    }
    /// The person closes the program: the reason not to, a question for him, or nothing. `ПередЗавершениемРаботыСистемы`.
    pub fn may_end(&self) -> Res<Option<String>> {
        let a = self.app_event("ПередЗавершениемРаботыСистемы", vec![Value::Bool(false), Value::str("")])?.unwrap_or_default();
        Ok(if matches!(a.first(), Some(Value::Bool(true))) { Some(a.get(1).map(Value::text).unwrap_or_default()) } else { None })
    }
    /// `ПриЗавершенииРаботыСистемы`
    pub fn end_work(&self) -> Res<()> { self.app_event("ПриЗавершенииРаботыСистемы", vec![]).map(|_| ()) }

    // ---- idle handlers of the application
    pub(crate) fn away(&self) -> std::cell::RefMut<'_, Vec<crate::oauth::Away>> { self.modes.app.away.borrow_mut() }
    pub(crate) fn app_idle_at(&self) -> Option<Instant> { self.modes.app.waits.borrow().iter().map(|w| w.next).min().into_iter().chain((!self.modes.app.away.borrow().is_empty() || !self.modes.app.programs.borrow().is_empty()).then(|| Instant::now() + Duration::from_millis(100))).min() }
    /// Runs those that are due; a fault of one does not stop the others.
    pub fn app_idle(&self, now: Instant) -> Vec<Res<()>> {
        let mut due: Vec<(Instant, String)> = self.modes.app.waits.borrow().iter().filter(|w| w.next <= now).map(|w| (w.next, w.method.clone())).collect();
        due.sort();
        let mut out = self.come_back();
        out.append(&mut self.programs_ended());
        for (at, m) in due {
            { let mut w = self.modes.app.waits.borrow_mut(); let Some(k) = w.iter().position(|w| w.method == m && w.next == at) else { continue }; if w[k].once { w.remove(k); } else { w[k].next = now + w[k].every } }
            out.push(self.global_method(&m, &mut vec![]).map(|_| ()));
        }
        out
    }
    /// A method of the application or of a global common module.
    fn global_method(&self, low: &str, a: &mut Vec<Value>) -> Res {
        if let Some((m, f)) = low.split_once('.') { return self.call_handler(&format!("{m}.{f}"), a) }
        if let Some(r) = self.app_call(low, a) { return r }
        for (i, _) in self.cfg.modules.iter().enumerate().filter(|m| m.1.2) { let m = self.module(i)?; if m.method(low).is_some_and(|x| x.export) { return self.call_module(m, low, a, None) } }
        Err(format!("Процедура или функция «{low}» не определена").into())
    }
    pub(crate) fn launch_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        Some(match low {
            "подключитьобработчикожидания" | "attachidlehandler" => (|| {
                let (n, s) = (self.text(need(a, 0)?)?.to_lowercase(), crate::interp::num(need(a, 1)?)?);
                if s <= rust_decimal::Decimal::ZERO { return Err("ПодключитьОбработчикОжидания: интервал должен быть больше нуля".into()) }
                let once = given(a, 2).map_or(Ok(false), truth)?;
                let every = Duration::from_secs_f64(rust_decimal::prelude::ToPrimitive::to_f64(&s).unwrap_or(1.0).clamp(if once { 0.1 } else { 1.0 }, 1e9));
                let mut w = self.modes.app.waits.borrow_mut();
                w.retain(|w| w.method != n);
                w.push(crate::form::Wait { method: n, every, once, next: Instant::now() + every });
                Ok(Value::Undefined)
            })(),
            "отключитьобработчикожидания" | "detachidlehandler" => (|| { let n = self.text(need(a, 0)?)?.to_lowercase(); self.modes.app.waits.borrow_mut().retain(|w| w.method != n); Ok(Value::Undefined) })(),
            // windows of the program: ours shows forms as tabs of one window
            "получитьокна" | "getwindows" => (|| { let mut v = vec![self.window_of(None)?]; for f in self.opened.borrow().iter() { v.push(self.window_of(Some(f))?) } Ok(Value::obj(crate::objects::Obj::Array(RefCell::new(v)))) })(),
            "активноеокно" | "activewindow" => self.window_of(self.opened.borrow().last()),
            _ => return None,
        })
    }
}
