//! `ФоновыеЗадания` and `ВременноеХранилище`. A job runs on its own thread as a session of its own: another `Interp` with its own
//! connection and session parameters. Values of the language do not leave their thread: what goes over is a copy, a `Cargo`.
use crate::journal::{Level, Said};
use crate::text::Text;
use crate::db::{Db, R, Stopper};
use crate::interp::{Exc, Interp, Res, num, struct_put, truth};
use crate::meta::{Config, Ty};
use crate::objects::*;
use crate::report::Plain;
use crate::schedule::{Regular, Schedule};
use crate::sheet;
use crate::value::{self, Value};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// Objects of this file and of `schedule.rs`.
pub enum Thing { /** `ФоновыеЗадания`, `РегламентныеЗадания` */ Jobs, Regulars, Task(Arc<Task>), Regular(Box<Regular>), Schedule(Box<RefCell<Schedule>>) }
impl Thing {
    pub fn type_name(&self) -> &'static str { match self { Thing::Jobs => "МенеджерФоновыхЗаданий", Thing::Regulars => "МенеджерРегламентныхЗаданий", Thing::Task(_) => "ФоновоеЗадание", Thing::Regular(_) => "РегламентноеЗадание", Thing::Schedule(_) => "РасписаниеРегламентногоЗадания" } }
}
pub(crate) fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
pub(crate) fn need(a: &[Value], i: usize) -> Res<&Value> { given(a, i).ok_or_else(|| "Недостаточно фактических параметров".into()) }
/// `Отбор` of the managers: names in lower case and values.
pub(crate) fn filter(v: Option<&Value>) -> Res<Vec<(Text, Value)>> {
    match v { None | Some(Value::Undefined) => Ok(vec![]), Some(Value::Obj(o)) => match &**o { Obj::Struct(s) => Ok(s.borrow().iter().map(|n| (n.low.clone(), n.value.clone())).collect()), _ => Err("Отбор: нужна структура".into()) }, _ => Err("Отбор: нужна структура".into()) }
}
/// A panic of a job does not spoil what the others share.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }

// ---- values that go to another thread

pub(crate) type Heads = Vec<(String, Ty)>;
#[derive(Clone, Debug)]
pub struct Twig { pub(crate) cells: Vec<Cargo>, pub(crate) kids: Vec<Twig> }
#[derive(Clone, Debug)]
pub(crate) struct Spot { pub(crate) col: usize, pub(crate) text: String, pub(crate) param: String, pub(crate) detail: String, pub(crate) fill: sheet::Fill, pub(crate) style: usize, pub(crate) span: (usize, usize), pub(crate) value: Option<Cargo>, pub(crate) details: Option<Cargo> }
#[derive(Clone, Debug)]
pub(crate) struct Lane { pub(crate) cells: Vec<Spot>, pub(crate) height: Option<f32>, pub(crate) cols: usize, pub(crate) page: bool, pub(crate) level: Option<u8>, pub(crate) chart: Option<crate::chart::Chart> }
/// `ТабличныйДокумент`. Styles and widths that rows share stay shared.
#[derive(Clone, Debug)]
pub struct Paper { pub(crate) rows: Vec<Lane>, pub(crate) cols: Vec<Vec<f32>>, pub(crate) styles: Vec<sheet::Style>, pub(crate) names: Vec<(String, sheet::Area)>, pub(crate) width: f32, pub(crate) params: Vec<(String, Cargo)>, pub(crate) props: Vec<(&'static str, Cargo)>, pub(crate) pictures: Vec<crate::picture::Pack>, pub(crate) breaks: Vec<usize>, pub(crate) from: String }
/// A copy of a value.
#[derive(Clone, Debug)]
pub enum Cargo {
    None, Null, Bool(bool), Num(Decimal), Text(String), Date(i64), Ref(usize, [u8; 16]), Sys(String, String), Type(String),
    Array(Vec<Cargo>), Struct(Vec<(String, Cargo)>), Map(Vec<(Cargo, Cargo)>), Pair(Box<(Cargo, Cargo)>), Table(Heads, Vec<Vec<Cargo>>), Tree(Heads, Vec<Twig>), Choice(Vec<Vec<Cargo>>),
    Types(Ty), /** Of a kind of objects, by its place in the configuration. */ Manager(usize), Doc(String), Moment(i64, Box<Cargo>), Bound(Box<Cargo>, bool), Error(crate::interp::Exc), Sheet(Box<Paper>),
    Bytes(Vec<u8>), Picture(Option<Vec<u8>>), Fixed(Box<Cargo>), /** `ХранилищеЗначения` */ Store(Vec<u8>), /** An object of data composition: its kind, properties, elements. */ Part(String, Vec<(String, Cargo)>, Vec<Cargo>), /** `РасписаниеРегламентногоЗадания` */ Plan(Box<Schedule>), /** An object of `plain.rs`. */ Plain(String, Box<Cargo>), /** `КолонтитулТабличногоДокумента` */ Band(Box<Cargo>),
}
const DEPTH: usize = 64;
/// The objects a value is inside of.
struct Way<'a> { up: Option<&'a Way<'a>>, at: *const Obj, deep: usize }
impl Way<'_> { fn has(&self, o: *const Obj) -> bool { self.at == o || self.up.is_some_and(|u| u.has(o)) } }
/// Where a value was that cannot go, from the inside out, and what is wrong with it.
struct Bad(Vec<String>, String);
impl Bad { fn at(mut self, p: impl Into<String>) -> Bad { self.0.push(p.into()); self } }
impl Cargo {
    pub fn of(v: &Value) -> R<Cargo> {
        copy(v, None).map_err(|x| { let at: String = x.0.into_iter().rev().collect(); if at.is_empty() { x.1 } else { format!("{}: {}", at.trim_start_matches('.'), x.1) } })
    }
    pub fn value(&self) -> Value {
        let list = |v: &[Cargo]| v.iter().map(Cargo::value).collect::<Vec<_>>();
        let named = |v: &[(String, Cargo)]| RefCell::new(v.iter().map(|(n, v)| { let k = crate::lexer::Sym::new(n); Named { name: k.name, low: k.low, value: v.value() } }).collect::<Vec<_>>());
        let heads = |h: &Heads| h.iter().map(|(n, t)| Col { name: n.as_str().into(), low: n.to_lowercase().into(), ty: t.clone() }).collect::<Vec<_>>();
        Value::obj(match self {
            Cargo::None => return Value::Undefined, Cargo::Null => return Value::Null, Cargo::Bool(b) => return Value::Bool(*b), Cargo::Num(n) => return Value::Num(*n), Cargo::Text(s) => return Value::str(s), Cargo::Date(d) => return Value::Date(*d),
            Cargo::Ref(m, id) => return Value::Ref(*m, *id), Cargo::Sys(k, v) => return Value::Sys(k.as_str().into(), v.as_str().into()), Cargo::Type(t) => return Value::Type(t.as_str().into()),
            Cargo::Array(v) => Obj::Array(RefCell::new(list(v))),
            Cargo::Struct(v) => Obj::Struct(named(v)),
            Cargo::Part(k, p, i) => return crate::dcs::Part::again(k, p.iter().map(|(n, v)| (n.clone(), v.value())).collect(), list(i)).unwrap_or(Value::Undefined),
            Cargo::Plan(s) => return crate::schedule::schedule_value((**s).clone()),
            Cargo::Plain(k, v) if k == "ФорматированныйДокумент" => return Value::Obj(crate::rich::unpack(&v.value().text())),
            Cargo::Plain(k, v) if k == "СообщениеПользователю" => match v.value() { Value::Obj(x) => Obj::Say(x), v => return v },
            Cargo::Plain(k, v) => match (crate::plain::known(k), v.value()) { (Some(k), Value::Obj(x)) => Obj::Props(k, x), (_, v) => return v },
            Cargo::Map(v) => { let mut m = MapObj::default(); for (k, v) in v { let k = k.value(); m.index.insert(Key::of(&k), m.items.len()); m.items.push(Some((k, v.value()))) } Obj::Map(RefCell::new(m)) }
            Cargo::Pair(p) => Obj::KeyValue(p.0.value(), p.1.value()),
            Cargo::Table(h, rows) => { let t = Table::default(); *t.cols.borrow_mut() = heads(h); for r in rows { t.push(list(r)); } Obj::Table(t) }
            Cargo::Choice(rows) => { let t = crate::form::choice_table(); for r in rows { t.push(list(r)); } Obj::Choice(t) }
            Cargo::Tree(h, rows) => {
                fn grow(to: &Rc<Obj>, rows: &[Twig]) { if let Obj::Branch(b) = &**to { for r in rows { if let Obj::Leaf(l) = &*b.add(r.cells.iter().map(Cargo::value).collect()) { grow(&l.rows, &r.kids) } } } }
                let t = crate::tree::new_tree(heads(h));
                if let Obj::Tree(t) = &t { grow(&t.rows, rows) }
                t
            }
            Cargo::Manager(m) => Obj::Manager(*m), Cargo::Types(t) => Obj::Types(t.clone()), Cargo::Doc(t) => Obj::Text(RefCell::new(t.clone())), Cargo::Moment(d, r) => Obj::Moment(*d, r.value()), Cargo::Bound(v, y) => Obj::Bound(v.value(), *y), Cargo::Error(x) => Obj::Error(x.clone()),
            Cargo::Bytes(b) => Obj::Bytes(Rc::new(b.clone())), Cargo::Store(b) => Obj::Store(Rc::new(b.clone())), Cargo::Picture(b) => Obj::Picture(b.as_ref().and_then(|b| crate::picture::Image::new(b.clone()).ok()).map(Rc::new)),
            Cargo::Band(x) => match x.value() { Value::Obj(o) => Obj::Band(o), v => return v },
            Cargo::Fixed(x) => match x.value() { Value::Obj(o) => Obj::Fixed(o), v => return v },
            Cargo::Sheet(p) => {
                let cols: Vec<Rc<Vec<f32>>> = p.cols.iter().cloned().map(Rc::new).collect();
                let styles: Vec<Rc<sheet::Style>> = p.styles.iter().cloned().map(Rc::new).collect();
                let rows = p.rows.iter().map(|r| sheet::Row { height: r.height, page: r.page, level: r.level, chart: r.chart.clone().map(Rc::new), cols: cols[r.cols].clone(),
                    cells: r.cells.iter().map(|c| (c.col, sheet::Cell { text: c.text.clone(), param: c.param.clone(), key: None, note: None, detail: c.detail.clone(), fill: c.fill, style: styles[c.style].clone(), span: c.span, value: c.value.as_ref().map(Cargo::value), details: c.details.as_ref().map(Cargo::value) })).collect() }).collect();
                let mut s = sheet::Sheet::new(sheet::Data { rows, names: p.names.clone(), width: p.width, pictures: p.pictures.iter().map(|p| p.picture()).collect(), breaks: p.breaks.clone(), setup: vec![], from: p.from.as_str().into() });
                s.params = Rc::new(Obj::Struct(named(&p.params)));
                *s.props.borrow_mut() = p.props.iter().map(|(k, v)| (*k, v.value())).collect();
                Obj::Sheet(Box::new(s))
            }
        })
    }
}
fn copy(v: &Value, up: Option<&Way>) -> Result<Cargo, Bad> {
    let v = match v {
        Value::Undefined => return Ok(Cargo::None), Value::Null => return Ok(Cargo::Null), Value::Bool(b) => return Ok(Cargo::Bool(*b)), Value::Num(n) => return Ok(Cargo::Num(*n)), Value::Str(s) => return Ok(Cargo::Text(s.to_string())), Value::Date(d) => return Ok(Cargo::Date(*d)),
        Value::Ref(m, id) => return Ok(Cargo::Ref(*m, *id)), Value::Sys(k, v) => return Ok(Cargo::Sys(k.to_string(), v.to_string())), Value::Type(t) => return Ok(Cargo::Type(t.to_string())),
        Value::Obj(o) => o,
    };
    if up.is_some_and(|u| u.has(Rc::as_ptr(v))) { return Err(Bad(vec![], "значение содержит само себя".into())) }
    let way = Way { up, at: Rc::as_ptr(v), deep: up.map_or(0, |u| u.deep + 1) };
    if way.deep > DEPTH { return Err(Bad(vec![], "слишком глубокая вложенность".into())) }
    let go = |v: &Value, at: &dyn Fn() -> String| copy(v, Some(&way)).map_err(|x| x.at(at()));
    let named = |s: &[Named]| s.iter().map(|n| Ok((n.name.to_string(), go(&n.value, &|| format!(".{}", n.name))?))).collect::<Result<Vec<_>, Bad>>();
    let heads = |c: &Cols| c.borrow().iter().map(|c| (c.name.to_string(), c.ty.clone())).collect::<Heads>();
    let cells = |v: &[Value], h: &Cols, i: usize| v.iter().enumerate().map(|(k, v)| go(v, &|| format!("[{i}].{}", h.borrow().get(k).map_or("", |c| &c.name)))).collect::<Result<Vec<_>, Bad>>();
    let rows = |t: &Table| t.rows.borrow().iter().enumerate().filter_map(|(i, r)| if let Obj::Row(c, v) = &**r { Some(cells(&v.borrow(), c, i)) } else { None }).collect::<Result<Vec<_>, Bad>>();
    Ok(match &**v {
        Obj::Array(a) => Cargo::Array(a.borrow().iter().enumerate().map(|(i, v)| go(v, &|| format!("[{i}]"))).collect::<Result<_, _>>()?),
        Obj::Struct(s) => Cargo::Struct(named(&s.borrow())?),
        Obj::Part(p) => Cargo::Part(p.kind.to_string(), named(&p.props.borrow())?, p.items.borrow().iter().enumerate().map(|(i, v)| go(v, &|| format!("[{i}]"))).collect::<Result<_, _>>()?),
        Obj::Say(x) => Cargo::Plain("СообщениеПользователю".into(), Box::new(go(&Value::Obj(x.clone()), &String::new)?)),
        Obj::Props(k, x) if crate::plain::known(k).is_some() => Cargo::Plain(k.to_string(), Box::new(go(&Value::Obj(x.clone()), &String::new)?)),
        Obj::Map(m) => Cargo::Map(m.borrow().items.iter().flatten().map(|(k, v)| Ok((go(k, &|| "[ключ]".into())?, go(v, &|| format!("[{}]", k.text()))?))).collect::<Result<_, Bad>>()?),
        Obj::KeyValue(k, v) => Cargo::Pair(Box::new((go(k, &|| ".Ключ".into())?, go(v, &|| ".Значение".into())?))),
        Obj::Table(t) => Cargo::Table(heads(&t.cols), rows(t)?),
        Obj::Choice(t) => Cargo::Choice(rows(t)?),
        Obj::Tree(t) => {
            fn cut(b: &Obj, deep: usize, cells: &dyn Fn(&[Value], &Cols, usize) -> Result<Vec<Cargo>, Bad>) -> Result<Vec<Twig>, Bad> {
                let Obj::Branch(b) = b else { return Ok(vec![]) };
                if deep > DEPTH { return Err(Bad(vec![], "слишком глубокая вложенность".into())) }
                b.rows.rows.borrow().iter().enumerate().filter_map(|(i, r)| if let Obj::Leaf(l) = &**r { Some((i, l)) } else { None }).map(|(i, l)| Ok(Twig { cells: cells(&l.cells.borrow(), &l.cols, i)?, kids: cut(&l.rows, deep + 1, cells)? })).collect()
            }
            Cargo::Tree(heads(&t.cols), cut(&t.rows, 0, &cells)?)
        }
        Obj::Types(t) => Cargo::Types(t.clone()), Obj::Manager(m) => Cargo::Manager(*m), Obj::Text(t) => Cargo::Doc(t.borrow().clone()), Obj::Moment(d, r) => Cargo::Moment(*d, Box::new(go(r, &|| ".Ссылка".into())?)), Obj::Bound(v, y) => Cargo::Bound(Box::new(go(v, &|| ".Значение".into())?), *y),
        Obj::Bytes(b) => Cargo::Bytes(b.to_vec()), Obj::Store(b) => Cargo::Store(b.to_vec()), Obj::Picture(p) => Cargo::Picture(p.as_ref().map(|p| p.bytes.clone())), Obj::Fixed(x) => Cargo::Fixed(Box::new(go(&Value::Obj(x.clone()), &String::new)?)), Obj::Band(x) => Cargo::Band(Box::new(go(&Value::Obj(x.clone()), &String::new)?)),
        Obj::Error(x) => Cargo::Error(x.clone()),
        Obj::Job(Thing::Schedule(s)) => Cargo::Plan(Box::new(s.borrow().clone())),
        Obj::Wire(_) if crate::rich::pack(v).is_some() => Cargo::Plain("ФорматированныйДокумент".into(), Box::new(Cargo::Text(crate::rich::pack(v).unwrap_or_default()))),
        Obj::Sheet(s) => {
            let d = s.data.borrow();
            let (mut cols, mut styles, mut c, mut st) = (vec![], vec![], HashMap::new(), HashMap::new());
            let mut out = vec![];
            for (i, r) in d.rows.iter().enumerate() {
                let mut line = vec![];
                for (k, x) in &r.cells {
                    let one = |v: &Option<Value>| v.as_ref().map(|v| go(v, &|| format!("ячейка R{}C{}", i + 1, k + 1))).transpose();
                    line.push(Spot { col: *k, text: x.text.clone(), param: x.param.clone(), detail: x.detail.clone(), fill: x.fill, span: x.span, value: one(&x.value)?, details: one(&x.details)?, style: *st.entry(Rc::as_ptr(&x.style)).or_insert_with(|| { styles.push((*x.style).clone()); styles.len() - 1 }) });
                }
                out.push(Lane { cells: line, height: r.height, page: r.page, level: r.level, chart: r.chart.as_deref().cloned(), cols: *c.entry(Rc::as_ptr(&r.cols)).or_insert_with(|| { cols.push((*r.cols).clone()); cols.len() - 1 }) });
            }
            let params = if let Obj::Struct(p) = &*s.params { named(&p.borrow())? } else { vec![] };
            let props = s.props.borrow().iter().map(|(k, v)| Ok((*k, go(v, &|| format!(".{k}"))?))).collect::<Result<_, Bad>>()?;
            Cargo::Sheet(Box::new(Paper { rows: out, cols, styles, names: d.names.clone(), width: d.width, params, props, from: d.from.to_string(), pictures: d.pictures.iter().map(|p| p.pack()).collect(), breaks: d.breaks.clone() }))
        }
        o => return Err(Bad(vec![], format!("значение типа «{}» нельзя скопировать. Можно: простые значения, ссылки, массив, структура, соответствие, таблица, дерево, список значений, документы", o.type_name()))),
    })
}
/// Parameters of a scheduled job as the base keeps them: simple values, arrays, structures and maps.
pub(crate) fn pack(cfg: &Config, c: &Cargo) -> R<String> {
    let one = |p: Plain| { let w = p.word(cfg); format!("p{}:{w}", w.len()) };
    Ok(match c {
        Cargo::None => one(Plain::None), Cargo::Bool(b) => one(Plain::Flag(*b)), Cargo::Num(n) => one(Plain::Num(*n)), Cargo::Text(t) => one(Plain::Text(t.clone())), Cargo::Date(d) => one(Plain::Date(*d)), Cargo::Ref(m, id) => one(Plain::Ref(*m, *id)), Cargo::Sys(k, v) => one(Plain::Sys(k.clone(), v.clone())),
        Cargo::Array(v) => { let mut o = format!("a{}:", v.len()); for x in v { o += &pack(cfg, x)? } o }
        Cargo::Struct(v) => { let mut o = format!("s{}:", v.len()); for (n, x) in v { o += &one(Plain::Text(n.clone())); o += &pack(cfg, x)? } o }
        Cargo::Map(v) => { let mut o = format!("m{}:", v.len()); for (k, x) in v { o += &pack(cfg, k)?; o += &pack(cfg, x)? } o }
        _ => return Err("Параметры регламентного задания: в базе хранятся только простые значения, ссылки, массивы, структуры и соответствия".into()),
    })
}
pub(crate) fn unpack(cfg: &Config, t: &str) -> Option<Cargo> {
    fn go(cfg: &Config, t: &mut &str) -> Option<Cargo> {
        let (h, rest) = t.split_once(':')?;
        let n: usize = h.get(1..)?.parse().ok()?;
        *t = rest;
        Some(match &h[..1] {
            "p" => { let w = t.get(..n)?; *t = &t[n..]; copy(&Plain::read(w, cfg)?.value(), None).ok()? }
            "a" => Cargo::Array((0..n).map(|_| go(cfg, t)).collect::<Option<_>>()?),
            "s" => Cargo::Struct((0..n).map(|_| { let Cargo::Text(k) = go(cfg, t)? else { return None }; Some((k, go(cfg, t)?)) }).collect::<Option<_>>()?),
            "m" => Cargo::Map((0..n).map(|_| Some((go(cfg, t)?, go(cfg, t)?))).collect::<Option<_>>()?),
            _ => return None,
        })
    }
    let mut t = t;
    go(cfg, &mut t)
}

// ---- the temporary storage

const ADDRESS: &str = "e1cib/tempstorage/";
/// What a session and its jobs hand to each other: address, the form it lives with, the value.
#[derive(Default)]
pub struct Store(Mutex<HashMap<String, (String, Arc<Cargo>)>>);
fn is_address(t: &str) -> bool { t.strip_prefix(ADDRESS).is_some_and(|u| crate::meta::uuid(u).is_some()) }
impl Interp {
    /// Functions of the language of this file. `None`: there is no such one.
    pub(crate) fn storage_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let address = || -> Res<String> { let t = self.text(need(a, 0)?)?; if is_address(&t) { Ok(t) } else { Err(format!("Неверный адрес временного хранилища: «{t}»").into()) } };
        Some((|| Ok(match low {
            "поместитьвовременноехранилище" | "puttotempstorage" => {
                let c = Cargo::of(need(a, 0)?).map_err(|x| format!("Временное хранилище: {x}"))?;
                let to = match given(a, 1) { None | Some(Value::Undefined) => String::new(), Some(v) => self.text(v)? };
                if !to.is_empty() && !is_address(&to) && crate::meta::uuid(&to).is_none() { return Err(format!("ПоместитьВоВременноеХранилище: «{to}» не адрес и не идентификатор формы").into()) }
                let mut s = lock(&self.jobs.store.0);
                if is_address(&to) {
                    // the value lives as long as the one before
                    let owner = s.get(&to).map(|x| x.0.clone()).unwrap_or_default();
                    s.insert(to.clone(), (owner, Arc::new(c)));
                    return Ok(Value::str(&to))
                }
                let t = format!("{ADDRESS}{}", value::uuid(&crate::db::new_id()).text());
                s.insert(t.clone(), (to, Arc::new(c)));
                Value::str(&t)
            }
            "получитьизвременногохранилища" | "getfromtempstorage" => { let t = address()?; let c = lock(&self.jobs.store.0).get(&t).map(|x| x.1.clone()); c.map_or(Value::Undefined, |c| c.value()) }
            "удалитьизвременногохранилища" | "deletefromtempstorage" => { let t = address()?; lock(&self.jobs.store.0).remove(&t); Value::Undefined }
            "этоадресвременногохранилища" | "istempstorageurl" => Value::Bool(matches!(need(a, 0)?, Value::Str(t) if is_address(t))),
            "получитьсообщенияпользователю" | "getusermessages" => { let drop = given(a, 0).map_or(Ok(false), truth)?; match &self.jobs.me { Some(t) => t.messages(drop), None => messages(&if drop { std::mem::take(&mut *self.messages.borrow_mut()) } else { self.messages.borrow().clone() }) } }
            _ => return Err(Exc::nothing()),
        }))()).filter(|r: &Res| !matches!(r, Err(x) if x.place == "\0"))
    }
    /// A form is closed: what was put for it goes away.
    pub(crate) fn drop_stored(&self, form: &str) { lock(&self.jobs.store.0).retain(|_, v| v.0 != form) }
}
fn messages(m: &[String]) -> Value {
    Value::obj(Obj::Array(RefCell::new(m.iter().map(|t| { let s = RefCell::new(vec![]); let _ = struct_put(&s, "Текст", Value::str(t)); for n in ["Поле", "ПутьКДанным"] { let _ = struct_put(&s, n, Value::str("")); } for n in ["КлючДанных", "ИдентификаторНазначения"] { let _ = struct_put(&s, n, Value::Undefined); } Value::obj(Obj::Say(Rc::new(Obj::Struct(s)))) }).collect())))
}

// ---- jobs

/// `СостояниеФоновогоЗадания`
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Active, Done, Failed, Cancelled }
impl State {
    const ALL: [State; 4] = [State::Active, State::Done, State::Failed, State::Cancelled];
    pub fn name(self) -> &'static str { ["Активно", "Завершено", "ЗавершеноАварийно", "Отменено"][self as usize] }
    pub(crate) fn by_name(n: &str) -> State { State::ALL.into_iter().find(|s| s.name() == n).unwrap_or(State::Failed) }
}
struct Live { state: State, end: i64, error: Option<Exc>, messages: Vec<String>, why: String }
/// People have the first numbers, each job another one of these: reports tell runs by them.
static NEXT: AtomicI64 = AtomicI64::new(1001);
/// `ФоновоеЗадание`: what the threads know about a job.
pub struct Task { id: String, /** Of the session it is. */ number: i64, method: String, key: String, title: String, /** The scheduled job it was started for. */ regular: String, start: i64, /** It runs in another program, or has ended there. */ foreign: bool, live: Mutex<Live>, cancelled: AtomicBool, stop: Mutex<Option<Stopper>>, hub: Weak<Hub> }
impl Task {
    fn new(o: &Order, start: i64, hub: Weak<Hub>) -> Task { Task { id: value::uuid(&crate::db::new_id()).text(), number: NEXT.fetch_add(1, Ordering::Relaxed), method: o.method.clone(), key: o.key.clone(), title: o.title.clone(), regular: o.regular.clone(), start, foreign: false, live: Mutex::new(Live { state: State::Active, end: 0, error: None, messages: vec![], why: String::new() }), cancelled: AtomicBool::new(false), stop: Mutex::new(None), hub } }
    /// A run that the base remembers.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn past(id: &crate::db::Sql, method: &str, key: &str, title: &str, regular: &str, start: i64, end: i64, state: State, error: String) -> Arc<Task> {
        let mut t = Task::new(&Order { method: method.into(), args: vec![], key: key.into(), title: title.into(), regular: regular.into(), user: String::new(), about: Default::default() }, start, Weak::new());
        if let crate::db::Sql::Text(id) = id { t.id = id.clone() }
        t.foreign = true;
        t.live = Mutex::new(Live { state, end, error: (!error.is_empty()).then(|| error.into()), messages: vec![], why: String::new() });
        Arc::new(t)
    }
    pub fn state(&self) -> State { lock(&self.live).state }
    pub fn done(&self) -> bool { self.state() != State::Active }
    pub fn error(&self) -> Option<Exc> { lock(&self.live).error.clone() }
    pub fn title(&self) -> &str { if self.title.is_empty() { &self.method } else { &self.title } }
    /// The module stops at its next statement, a query at once.
    pub fn cancel(self: &Arc<Self>, why: &str) {
        if self.done() { return }
        lock(&self.live).why = why.into();
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(s) = &*lock(&self.stop) { s.stop() }
        // a query that was only about to begin did not hear it: it is told again until the job ends
        let t = Arc::downgrade(self);
        let _ = std::thread::Builder::new().name("cancel".into()).spawn(move || {
            let mut wait = 50;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                let Some(t) = t.upgrade().filter(|t| !t.done()) else { return };
                if let Some(s) = &*lock(&t.stop) { s.stop() }
                wait = (wait * 2).min(1000);
            }
        });
        // it may wait for another job
        if let Some(h) = self.hub.upgrade() { h.wake() }
    }
    /// An error when the job is asked to stop: before every statement.
    pub(crate) fn alive(&self) -> Res<()> { if self.cancelled.load(Ordering::Relaxed) { Err("Фоновое задание отменено".into()) } else { Ok(()) } }
    /// Messages of the module go where the other session can take them.
    pub(crate) fn tell(&self, from: &RefCell<Vec<String>>) { lock(&self.live).messages.append(&mut from.borrow_mut()) }
    fn messages(&self, drop: bool) -> Value { let mut l = lock(&self.live); if drop { messages(&std::mem::take(&mut l.messages)) } else { messages(&l.messages) } }
    fn finish(&self, r: Result<(), Exc>) {
        let mut l = lock(&self.live);
        let cut = self.cancelled.load(Ordering::SeqCst);
        l.state = match &r { Ok(()) => State::Done, Err(_) if cut => State::Cancelled, Err(_) => State::Failed };
        l.error = match r { Ok(()) => None, Err(_) if cut => (!l.why.is_empty()).then(|| l.why.clone().into()), Err(x) => Some(x) };
        l.end = value::now().max(self.start);
    }
}
/// The jobs of a base in this program.
#[derive(Default)]
pub struct Hub { list: Mutex<Vec<Arc<Task>>>, bell: Condvar }
/// Bases that are open, and their jobs.
static HUBS: Mutex<Vec<(String, Weak<Hub>)>> = Mutex::new(vec![]);
/// Jobs that have ended are remembered while there are no more than this.
const KEPT: usize = 1000;
impl Hub {
    fn of(base: &str) -> Arc<Hub> {
        let mut all = lock(&HUBS);
        all.retain(|h| h.1.strong_count() > 0);
        if let Some(h) = all.iter().find(|h| h.0 == base).and_then(|h| h.1.upgrade()) { return h }
        let h = Arc::new(Hub::default());
        all.push((base.into(), Arc::downgrade(&h)));
        h
    }
    /// The state is seen under the lock, so nobody misses the bell.
    fn wake(&self) { drop(lock(&self.list)); self.bell.notify_all() }
    pub(crate) fn last_of(&self, regular: &str) -> Option<Arc<Task>> { lock(&self.list).iter().rev().find(|t| t.regular == regular).cloned() }
    /// Waits until all have ended; false: the time is over. `me`: the job that waits.
    fn wait(&self, all: &[Arc<Task>], time: Option<Duration>, me: Option<&Task>) -> Res<bool> {
        let till = time.and_then(|t| Instant::now().checked_add(t));
        let mut l = lock(&self.list);
        loop {
            if all.iter().all(|t| t.done()) { return Ok(true) }
            if let Some(me) = me { me.alive()? }
            let left = match till { Some(t) => { let d = t.saturating_duration_since(Instant::now()); if d.is_zero() { return Ok(false) } d } None => Duration::from_secs(3600) };
            l = self.bell.wait_timeout(l, left).unwrap_or_else(|x| x.into_inner()).0;
        }
    }
}
/// What to run: `Модуль.Метод` and its parameters.
pub(crate) struct Order { pub method: String, pub args: Vec<Cargo>, pub key: String, pub title: String, pub regular: String, /** Of the base; empty: who starts it. */ pub user: String, /** For the journal: the full name of the scheduled job and what it is called in the base. */ pub about: (String, String) }
/// What a session has for its jobs.
pub struct Here { base: String, /** `None`: a base in memory. */ file: Option<String>, pub(crate) hub: Arc<Hub>, store: Arc<Store>, /** The job this session is. */ pub(crate) me: Option<Arc<Task>>, /** It answers requests of others: `me` is one of them. */ pub(crate) serves: bool }
impl Here {
    /// The base is open already.
    pub(crate) fn new(base: &str) -> Here {
        let pg = base.starts_with("postgres://") || base.starts_with("postgresql://");
        let file = if pg { Some(base.to_string()) } else { std::fs::canonicalize(base).ok().filter(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()) };
        Here { base: base.into(), hub: file.as_deref().map(Hub::of).unwrap_or_default(), file, store: Default::default(), me: None, serves: false }
    }
    /// What the journal calls this session.
    /// The number of the job this session is.
    pub(crate) fn number(&self) -> Option<i64> { self.me.as_ref().filter(|_| !self.serves).map(|t| t.number) }
    pub(crate) fn app(&self) -> &'static str { if self.serves { "HTTPServiceConnection" } else if self.me.is_some() { "BackgroundJob" } else { "1CV8C" } }
    /// The file of the base, or its address.
    pub(crate) fn file(&self) -> Option<&str> { self.file.as_deref() }
}
/// A fault inside becomes an error with its text: whoever called goes on.
pub(crate) fn unbroken<T, E: From<String>>(f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| Err(format!("Внутренняя ошибка: {}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()).into()))
}
/// Modules may go deep.
const STACK: usize = 256 << 20;

impl Interp {
    /// Starts a job of this base.
    pub(crate) fn start_job(&self, o: Order) -> Res<Arc<Task>> {
        if self.db.still.get() { return Err("Фоновое задание запустить нельзя: этот сеанс только читает".into()) }
        if self.jobs.file.is_none() { return Err("Фоновое задание запустить нельзя: база открыта в памяти (:memory:), второго соединения с ней не бывает. Откройте базу из файла или PostgreSQL".into()) }
        let n = self.exported(&o.method)?;
        if o.args.len() > n { return Err(format!("Фоновое задание «{}»: параметров {}, а метод принимает {n}", o.method, o.args.len()).into()) }
        // the same user, with the rights he has now
        let who = if o.user.is_empty() { self.pass() } else { self.pass_of(&o.user)? };
        let hub = self.jobs.hub.clone();
        let task = {
            let mut l = lock(&hub.list);
            let low = o.method.to_lowercase();
            if !o.key.is_empty() && l.iter().any(|t| !t.done() && t.key == o.key && t.method.to_lowercase() == low) { return Err(format!("Фоновое задание «{}» с ключом «{}» уже выполняется", o.method, o.key).into()) }
            let t = Arc::new(Task::new(&o, value::now(), Arc::downgrade(&hub)));
            let mut extra = (l.len() + 1).saturating_sub(KEPT);
            l.retain(|t| if extra > 0 && t.done() { extra -= 1; false } else { true });
            l.push(t.clone());
            t
        };
        // a scheduled job has nobody to hand things to
        let store = if o.regular.is_empty() { self.jobs.store.clone() } else { Default::default() };
        let (cfg, base, file, t) = (self.cfg.clone(), self.jobs.base.clone(), self.jobs.file.clone(), task.clone());
        let safe = self.safe_profile();
        let tested = self.db.covered();
        // the studio that debugs this session debugs the job, too
        let debug = self.debug.as_ref().map(|d| d.seed(task.title()));
        let run = move || {
            let r = unbroken(|| -> Result<(), Exc> {
                if cfg!(test) && o.key == "паника" { panic!("проба") }
                let i = Interp::beside(cfg, &base, who, Here { base: base.clone(), file, hub: hub.clone(), store, me: Some(t.clone()), serves: false }, debug)?;
                *lock(&t.stop) = Some(i.db.stopper());
                // the transaction of the test does not end before the job does: there is nothing to wait for
                if tested { i.db.wait(0)? }
                if let Some(p) = &safe { i.make_safe(p) }
                t.alive()?;
                let told = |event: &'static str| Said { event: event.into(), meta: o.about.0.clone(), data: i.event_bytes(&Value::str(&o.about.1)), text: t.title().into(), comment: o.method.clone() };
                let note = |event| i.journal_say(Level::Information, told(event), false);
                note("_$Job$_.Start");
                let r = i.call_export(&o.method, o.args.iter().map(Cargo::value).collect());
                t.tell(&i.messages);
                let r = r.map_err(|mut x| { if tested && x.text.starts_with("Конфликт блокировок") { x.text = "Фоновое задание, которое запустил тест, не может писать в базу: транзакция теста еще открыта. Вызовите метод задания прямо из теста".into() } x });
                let r = r.and_then(|_| if i.trans.get().0 > 0 { Err("Транзакция осталась незавершённой, её изменения отменены".into()) } else { Ok(()) });
                match &r {
                    Ok(()) => note("_$Job$_.Succeed"),
                    Err(_) if t.cancelled.load(Ordering::SeqCst) => note("_$Job$_.Cancel"),
                    Err(x) => i.journal_say(Level::Error, Said { comment: x.full(), ..told("_$Job$_.Fail") }, false),
                }
                r
            });
            // the session is closed by now: whoever waits finds the base free
            *lock(&t.stop) = None;
            t.finish(r);
            hub.wake();
        };
        if let Err(x) = std::thread::Builder::new().name("job".into()).stack_size(STACK).spawn(run) {
            task.finish(Err(format!("поток не создан: {x}").into()));
            return Err(format!("Фоновое задание не запущено: {x}").into());
        }
        Ok(task)
    }
    /// For a program that ends after its work: waits for the jobs of this base and gives the errors of those that failed.
    pub fn finish_jobs(&self) -> Vec<String> {
        let mut seen: Vec<Arc<Task>> = vec![];
        loop {
            // a job may start another one
            let all = lock(&self.jobs.hub.list).clone();
            if all.iter().all(|t| t.done()) { seen.extend(all); break }
            let _ = self.jobs.hub.wait(&all, None, None);
        }
        seen.iter().filter_map(|t| t.error().map(|x| format!("Фоновое задание «{}»: {x}", t.title()))).collect()
    }
    /// Stops the jobs of this base that still work and waits for them.
    pub(crate) fn stop_jobs(&self) {
        // the list is free before a job is told: it takes the list itself
        let all = lock(&self.jobs.hub.list).clone();
        all.iter().for_each(|t| t.cancel(""));
        self.finish_jobs();
    }
    fn wait_jobs(&self, all: &[Arc<Task>], time: Option<&Value>) -> Res<bool> {
        let time = match time { None | Some(Value::Undefined) => None, Some(v) => Some(Duration::try_from_secs_f64(rust_decimal::prelude::ToPrimitive::to_f64(&num(v)?).unwrap_or(-1.0)).map_err(|_| "Неверное время ожидания")?) };
        if let Some(me) = &self.jobs.me { if all.iter().any(|t| Arc::ptr_eq(t, me)) { return Err("Фоновое задание не может ждать само себя".into()) } }
        if all.iter().any(|t| t.foreign && !t.done()) { return Err("Задание выполняет другая программа (registr jobs): дождаться его отсюда нельзя".into()) }
        self.jobs.hub.wait(all, time, self.jobs.me.as_deref())
    }
    pub(crate) fn job_get(&self, t: &Thing, low: &str) -> Res<Option<Value>> {
        let t = match t { Thing::Task(t) => t, Thing::Regular(r) => return self.regular_get(r, low), Thing::Schedule(s) => return Ok(self.schedule_get(&s.borrow(), low)), _ => return Ok(None) };
        let l = lock(&t.live);
        Ok(Some(match low {
            "состояние" | "state" => Value::Sys("СостояниеФоновогоЗадания".into(), l.state.name().into()),
            "ключ" | "key" => Value::str(&t.key), "наименование" | "description" => Value::str(&t.title), "имяметода" | "methodname" => Value::str(&t.method),
            "начало" | "begin" => Value::Date(t.start), "конец" | "end" => Value::Date(l.end),
            "уникальныйидентификатор" | "uuid" => Value::Sys("УникальныйИдентификатор".into(), t.id.as_str().into()),
            "информацияобошибке" | "errorinfo" => l.error.as_ref().map_or(Value::Undefined, |x| Value::obj(Obj::Error(x.clone()))),
            "регламентноезадание" | "scheduledjob" => { drop(l); if t.regular.is_empty() { Value::Undefined } else { self.regulars_call("findbyuuid", &[Value::str(&t.regular)])?.unwrap_or(Value::Undefined) } }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn job_set(&self, t: &Thing, low: &str, v: Value) -> Res<()> {
        match t { Thing::Regular(r) => self.regular_set(r, low, v), Thing::Schedule(s) => self.schedule_set(s, low, &v), _ => Err("Поле объекта недоступно для записи".into()) }
    }
    pub(crate) fn job_call(&self, o: &Rc<Obj>, t: &Thing, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let one = |t: Arc<Task>| Value::obj(Obj::Job(Thing::Task(t)));
        let text = |i: usize| match given(a, i) { None | Some(Value::Undefined) => Ok(String::new()), Some(v) => self.text(v) };
        Ok(Some(match (t, low) {
            (Thing::Regulars, _) => return self.regulars_call(low, a),
            (Thing::Regular(r), _) => return self.regular_call(r, low),
            (Thing::Schedule(s), _) => return self.schedule_call(&s.borrow(), low, a),
            (Thing::Task(t), "отменить" | "cancel") => { if t.foreign && !t.done() { return Err("Задание выполняет другая программа (registr jobs): отменить его отсюда нельзя".into()) } t.cancel(""); Value::Undefined }
            (Thing::Task(t), "ожидатьзавершениявыполнения" | "waitforexecutioncompletion") => { self.wait_jobs(std::slice::from_ref(t), given(a, 0))?; Value::Obj(o.clone()) }
            (Thing::Task(t), "ожидатьзавершения" | "waitforcompletion") => { self.wait_all(std::slice::from_ref(t), given(a, 0))?; Value::Undefined }
            (Thing::Task(t), "получитьсообщенияпользователю" | "getusermessages") => t.messages(given(a, 0).map_or(Ok(false), truth)?),
            (Thing::Jobs, "выполнить" | "execute") => {
                let args = match given(a, 1) {
                    None | Some(Value::Undefined) => vec![],
                    Some(Value::Obj(x)) if matches!(&**x, Obj::Array(_)) => { let Cargo::Array(v) = Cargo::of(&a[1]).map_err(|x| format!("Параметры фонового задания: {x}"))? else { return Ok(None) }; v }
                    _ => return Err("Параметры фонового задания: нужен массив".into()),
                };
                one(self.start_job(Order { method: self.text(need(a, 0)?)?.trim().to_string(), args, key: text(2)?, title: text(3)?, regular: String::new(), user: String::new(), about: Default::default() })?)
            }
            (Thing::Jobs, "найтипоуникальномуидентификатору" | "findbyuuid") => { let id = self.text(need(a, 0)?)?.to_lowercase(); let t = lock(&self.jobs.hub.list).iter().find(|t| t.id == id).cloned(); t.map_or(Value::Undefined, one) }
            (Thing::Jobs, "получитьфоновыезадания" | "getbackgroundjobs") => {
                let want = filter(given(a, 0))?;
                // the newest first
                let mut all: Vec<Arc<Task>> = lock(&self.jobs.hub.list).iter().rev().cloned().collect();
                for (k, v) in &want {
                    let s = self.text(v)?;
                    let date = || if let Value::Date(d) = v { Ok(*d) } else { Err(Exc::from("Отбор: нужна дата")) };
                    match &**k {
                        "ключ" | "key" => all.retain(|t| t.key == s), "наименование" | "description" => all.retain(|t| t.title == s), "имяметода" | "methodname" => all.retain(|t| t.method.to_lowercase() == s.to_lowercase()),
                        "состояние" | "state" => { if !matches!(v, Value::Sys(k, _) if &**k == "СостояниеФоновогоЗадания") { return Err("Отбор: нужно СостояниеФоновогоЗадания".into()) } all.retain(|t| t.state().name() == s) }
                        "уникальныйидентификатор" | "uuid" => all.retain(|t| t.id == s.to_lowercase()),
                        "начало" | "begin" => { let d = date()?; all.retain(|t| t.start >= d) }
                        "конец" | "end" => { let d = date()?; all.retain(|t| { let e = lock(&t.live).end; e != 0 && e <= d }) }
                        "регламентноезадание" | "scheduledjob" => { let id = match v { Value::Obj(_) => self.text(&self.get(v, "уникальныйидентификатор")?)?, _ => s }; all.retain(|t| !id.is_empty() && t.regular == id) }
                        k => return Err(format!("ПолучитьФоновыеЗадания: отбор «{k}» пока не поддерживается").into()),
                    }
                }
                Value::obj(Obj::Array(RefCell::new(all.into_iter().map(one).collect())))
            }
            (Thing::Jobs, "ожидатьзавершениявыполнения" | "waitforexecutioncompletion" | "ожидатьзавершения" | "waitforcompletion") => {
                let bad = || Exc::from("Нужен массив фоновых заданий");
                let task = |v: &Value| match v { Value::Obj(o) => match &**o { Obj::Job(Thing::Task(t)) => Some(t.clone()), _ => None }, _ => None };
                let v = need(a, 0)?;
                let all = match task(v) { Some(t) => vec![t], None => { let mut l = vec![]; for i in 0.. { match self.nth(v, i).map_err(|_| bad())? { Some(x) => l.push(task(&x).ok_or_else(bad)?), None => break } } l } };
                if matches!(low, "ожидатьзавершения" | "waitforcompletion") { self.wait_all(&all, given(a, 1))?; Value::Undefined } else { self.wait_jobs(&all, given(a, 1))?; Value::obj(Obj::Array(RefCell::new(all.into_iter().map(one).collect()))) }
            }
            _ => return Ok(None),
        }))
    }
    /// `ОжидатьЗавершения`: time that is over and a job that failed are errors.
    /// The job that this session is.
    pub(crate) fn my_job(&self) -> Value { self.jobs.me.as_ref().map_or(Value::Undefined, |t| Value::obj(Obj::Job(Thing::Task(t.clone())))) }
    fn wait_all(&self, all: &[Arc<Task>], time: Option<&Value>) -> Res<()> {
        if !self.wait_jobs(all, time)? { return Err("Время ожидания завершения фоновых заданий истекло".into()) }
        match all.iter().find(|t| t.state() != State::Done) { Some(t) => Err(format!("Фоновое задание «{}»: {}", t.title(), t.error().map_or("отменено".into(), |x| x.text.clone())).into()), None => Ok(()) }
    }
    /// Another session of the same base. The tables are there already.
    pub(crate) fn beside(cfg: Arc<Config>, base: &str, who: crate::users::Pass, here: Here, debug: Option<crate::debug::Seed>) -> R<Interp> {
        let i = Interp::around(cfg, Db::open(base)?, here, debug.map(crate::debug::Seed::grow));
        i.patience()?;
        i.sign_in(crate::users::Login::Pass(who))?;
        i.journal_opened();
        Ok(i)
    }
    /// A session of a server: it answers one request after another, each for its own user.
    pub(crate) fn guest(cfg: Arc<Config>, base: &str) -> R<Interp> {
        let i = Interp::around(cfg, Db::open(base)?, Here { serves: true, ..Here::new(base) }, None);
        i.patience()?;
        Ok(i)
    }
    /// The next request begins: `t` lets it be stopped.
    pub(crate) fn welcome(&mut self, who: crate::users::Pass, t: Arc<Task>) -> R<()> {
        *lock(&t.stop) = Some(self.db.stopper());
        self.jobs.me = Some(t);
        Ok(self.sign_in(crate::users::Login::Pass(who))?)
    }
    /// A request is over: nothing of it stays for the next one, and a transaction that was left open is cancelled.
    pub(crate) fn farewell(&mut self) -> R<()> {
        if let Some(t) = self.jobs.me.take() { *lock(&t.stop) = None; t.finish(Ok(())) }
        let r = if self.db.in_tx() { self.db.rollback() } else { Ok(()) };
        self.trans.set((0, false));
        self.access.leave();
        self.away().clear();
        self.db.dry.set(false); self.db.still.set(false);
        (self.extra, self.caption) = (Default::default(), Default::default());
        self.window.set(None); self.parted.set(false); self.telling.borrow_mut().clear();
        self.jobs.store = Default::default();
        self.seat.borrow_mut().take();
        self.holds = Default::default();
        self.drafts = Default::default();
        self.session.borrow_mut().clear(); self.messages.borrow_mut().clear(); self.marks.borrow_mut().clear(); self.opened.borrow_mut().clear(); self.asks.borrow_mut().clear(); *self.zone.borrow_mut() = crate::words::zone_of(&self.db);
        r
    }
    /// Work that may be stopped as a job, though no list of jobs has it.
    pub(crate) fn errand(title: &str) -> Arc<Task> { Arc::new(Task::new(&Order { method: title.into(), args: vec![], key: String::new(), title: String::new(), regular: String::new(), user: String::new(), about: Default::default() }, value::now(), Weak::new())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_job_that_panics_says_so_and_the_session_goes_on() {
        let dir = std::env::temp_dir().join(format!("registr-panic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let i = Interp::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jobs"), &dir.join("b.db").to_string_lossy()).unwrap();
        let run = |t: &str| i.call_export("Задания.Пуск", vec![Value::str(t)]).and_then(|v| i.text(&v)).unwrap_or_else(|x| panic!("{}", x.text));
        let job = |key: &str| run(&format!("З = ФоновыеЗадания.Выполнить(\"Задания.Пуск\", Новый Массив, \"{key}\"); З = З.ОжидатьЗавершенияВыполнения(10); Р = \"\" + З.Состояние; Если З.ИнформацияОбОшибке <> Неопределено Тогда Р = Р + \": \" + З.ИнформацияОбОшибке.Описание КонецЕсли"));
        assert_eq!(job("паника"), "ЗавершеноАварийно: Внутренняя ошибка: проба");
        // the next one works on the same base
        assert!(!job("другое").contains("Внутренняя ошибка"));
        assert_eq!(unbroken(|| Ok::<_, String>(5)), Ok(5));
        drop(i);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
