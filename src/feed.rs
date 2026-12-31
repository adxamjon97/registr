//! A list of any length: only the rows on the screen are read, from any place of it at once.
//!
//! A page is read in two steps. The references of its rows are taken by their place in the order, which walks an index and
//! nothing else, so the middle of a million documents costs the same milliseconds as the beginning; the columns are then
//! read for those rows only.
mod formed;
mod habit;
pub(crate) mod heads;
mod of_form;
mod setup;
mod shared;
mod tally;
pub use formed::{Bar, Bars, CALC};
pub use habit::Habit;
pub use heads::{Head, Heads, MOST, Row, View};
pub use of_form::Set;
pub use setup::{Avail, Cond, IN_SPAN, Paint, SAME, Settings, Setup, Sort, TONES, how_text, of_many, values};
use crate::interp::Interp;
use crate::meta::{Field, Kind};
use crate::objects::{Named, Obj, Rows};
use crate::query::Window;
use crate::ui::{asked, show, show_among, show_field, sought, title, visible};
use crate::value::Value;
use setup::terms;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
pub use tally::{Calc, Counter, Job, OPS, Tally, money};

type Id = [u8; 16];
const ROOT: Id = [0; 16];
/// How many rows are read at once, and how many such pages are kept.
pub const PAGE: usize = 100;
const KEPT: usize = 40;
/// A page that takes longer than this has no index to help it: the order of the whole list is then kept in memory.
const SLOW: Duration = Duration::from_millis(100);
/// So many found rows are read at once with their places in the order.
const MANY: usize = 50_000;
/// How many references one query takes.
const PORTION: usize = 500;

/// Leaves the rows with one value in a column.
#[derive(Clone)]
pub struct Only { pub field: usize, pub value: Value, pub text: String }
/// What is shown and in which order. Columns are numbers in `Feed::fields`.
#[derive(Clone, Default)]
pub struct Ask {
    pub find: String,
    /// The column and whether the greatest is first.
    pub sort: (usize, bool),
    pub only: Vec<Only>,
    /// Only documents that are posted, or only those that are not and are not marked for deletion.
    pub posted: Option<bool>,
    /// The first and the last second of the period of documents.
    pub span: Option<(i64, i64)>,
    /// The folder that is open; `None`: folders do not matter, everything is shown in a row.
    pub folder: Option<Id>,
    /// Other conditions, those that are off among them; an order by several fields or through a reference, it goes before `sort`; fields of the groups; colours.
    pub more: Vec<Cond>, pub order: Vec<Sort>, pub groups: Vec<String>, pub paints: Vec<Paint>,
}
pub struct Line { pub id: Id, pub cells: Vec<String>, pub values: Vec<Value>, pub marked: bool, pub posted: bool, pub folder: bool, /** The folders a found row is in, when all of them are looked through. */ pub path: String, /** Numbers of the colours whose conditions it fits. */ pub paints: Vec<usize> }
/// The rows a person has chosen. `all`: every row of the list except `ids`.
#[derive(Clone, Default)]
pub struct Pick { pub all: bool, pub ids: HashSet<Id> }
impl Pick {
    pub fn has(&self, id: &Id) -> bool { self.all != self.ids.contains(id) }
    pub fn turn(&mut self, id: Id) { if !self.ids.remove(&id) { self.ids.insert(id); } }
    pub fn len(&self, of: usize) -> usize { if self.all { of.saturating_sub(self.ids.len()) } else { self.ids.len() } }
}
pub struct Feed {
    pub meta: usize, pub title: String, pub fields: Vec<Field>, pub ask: Ask, pub count: usize,
    /// Conditions the person does not change: a thing is chosen for a field.
    pub fixed: Vec<(String, Vec<Value>)>,
    /// Rows of the catalog are in folders.
    pub tree: bool,
    /// A column that the person has made of two others; it is the last one in `fields`.
    pub calc: Option<Calc>,
    /// Columns the person has said something about: whether they have a total.
    pub said: HashMap<String, bool>,
    /** The documents may be posted at all. */ pub posts: bool, doc: bool, mark: bool,
    pages: RefCell<HashMap<usize, Rc<Vec<Line>>>>,
    /// The order of the whole list, 16 bytes a row, when the base gives a page of it slowly.
    whole: RefCell<Option<Vec<Id>>>,
    slow: Cell<bool>,
    /// The groups, and whether they stand in the order of `sorted`.
    heads: RefCell<Option<(Option<Rc<Heads>>, bool)>>,
}

fn named(n: &str, v: Value) -> Named { Named { name: n.into(), low: n.to_lowercase().into(), value: v } }
fn id_of(v: &Value) -> Option<Id> { if let Value::Ref(_, id) = v { Some(*id) } else { None } }
/// As the bases compare: what is empty is before the rest, a text goes by its bytes.
fn compare(a: &Value, b: &Value) -> Ordering {
    let rank = |v: &Value| match v { Value::Null | Value::Undefined => 0, Value::Bool(_) => 1, Value::Num(_) => 2, Value::Date(_) => 3, Value::Str(_) => 4, _ => 5 };
    match (a, b) {
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b), (Value::Num(a), Value::Num(b)) => a.cmp(b), (Value::Date(a), Value::Date(b)) => a.cmp(b), (Value::Str(a), Value::Str(b)) => a.cmp(b), (Value::Ref(m, a), Value::Ref(n, b)) => (m, a).cmp(&(n, b)),
        _ => rank(a).cmp(&rank(b)),
    }
}
/// One of the things a list is ordered by.
struct Key { by: String, desc: bool }

impl Feed {
    pub fn open(i: &Interp, m: usize) -> Result<Feed, String> {
        let o = &i.cfg.objects[m];
        if !o.kind.stored() { return Err(format!("{}: списка нет", o.name)) }
        let doc = o.kind == Kind::Document;
        let sees = |n: &str| o.fields.iter().find(|f| f.low == n).is_some_and(|f| i.may(false, m, None, Some(f)));
        let mut fields: Vec<Field> = o.fields.iter().filter(|f| visible(f) && i.may(false, m, None, Some(f))).cloned().collect();
        // the date first, as people look for a document
        if doc { fields.sort_by_key(|f| f.low != "дата") }
        let tree = sees("родитель") && sees("этогруппа");
        let first = fields.iter().position(|f| f.low == if doc { "дата" } else { "наименование" }).unwrap_or(0);
        let posts = i.posts(m);
        let mut f = Feed { meta: m, title: title(i, m), fields, fixed: vec![], ask: Ask { sort: (first, doc), folder: tree.then_some(ROOT), ..Ask::default() }, count: 0, calc: None, said: HashMap::new(), tree, posts, doc, mark: sees("пометкаудаления"), pages: RefCell::default(), whole: RefCell::default(), slow: Cell::new(false), heads: RefCell::default() };
        f.read(i)?;
        Ok(f)
    }
    /// Reads the list again: it was changed, or something else is asked for.
    pub fn read(&mut self, i: &Interp) -> Result<(), String> {
        self.pages.borrow_mut().clear();
        *self.whole.borrow_mut() = None;
        self.slow.set(false);
        *self.heads.borrow_mut() = None;
        // what is looked for is found by going through the whole table: once is enough for both the number of rows and the rows
        if !self.ask.find.trim().is_empty() || !self.ask.only.is_empty() || self.ask.posted.is_some() || self.ask.more.iter().any(Cond::works) {
            let mut all = self.sorted(i, MANY + 1)?;
            // where at least every second row fits, a page is quick to find in the order of the list
            if all.len() <= MANY || !self.dense(i, &all)? {
                if all.len() > MANY { all = self.sorted(i, usize::MAX)? }
                self.count = all.len();
                *self.whole.borrow_mut() = Some(all);
                return Ok(())
            }
        }
        let (c, p) = self.cond(i);
        let r = asked(i, &format!("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ {} КАК Т{c}", self.table(i)), p)?;
        self.count = match r.rows.first().map(|r| &r[0]) { Some(Value::Num(n)) => usize::try_from(*n).unwrap_or(0), _ => 0 };
        Ok(())
    }
    /// Whether rows that were found first stand close to each other in the table.
    fn dense(&self, i: &Interp, found: &[Id]) -> Result<bool, String> {
        let p = vec![named("Последняя", Value::Ref(self.meta, found.iter().copied().max().unwrap_or(ROOT)))];
        let r = i.leniently(|| i.piece(&format!("ВЫБРАТЬ Т.Ссылка ИЗ {} КАК Т ГДЕ Т.Ссылка <= &Последняя", self.table(i)), &Rc::new(Obj::Struct(RefCell::new(p))), Window::Rows(2 * found.len() as u64, 1))).map_err(|x| x.to_string())?.0;
        Ok(r.rows.is_empty())
    }
    fn table(&self, i: &Interp) -> String { let o = &i.cfg.objects[self.meta]; format!("{}.{}", o.kind.ru(), o.name) }
    /// All folders are looked through when something is looked for.
    fn flat(&self) -> bool { self.ask.folder.is_none() || !self.ask.find.trim().is_empty() || !self.ask.only.is_empty() || !self.ask.groups.is_empty() || self.ask.more.iter().any(Cond::works) }
    fn cond(&self, i: &Interp) -> (String, Vec<Named>) {
        let (mut all, mut p) = (vec![], vec![]);
        if !self.ask.find.trim().is_empty() {
            let (c, v) = sought(&i.cfg, self.fields[..self.own()].iter().map(|f| (format!("Т.{}", f.name), &f.ty)), &self.ask.find);
            all.push(c);
            p.extend(v);
        }
        for (k, (n, v)) in self.fixed.iter().enumerate() {
            let Some(f) = i.cfg.objects[self.meta].fields.iter().find(|f| f.low == *n) else { continue };
            // a folder has no owner of its own kind
            all.push(format!("{}Т.{} В (&Условие{k}){}", if self.tree { "(Т.ЭтоГруппа ИЛИ " } else { "" }, f.name, if self.tree { ")" } else { "" }));
            p.push(named(&format!("Условие{k}"), Value::obj(Obj::Array(RefCell::new(v.clone())))));
        }
        for (k, x) in self.ask.only.iter().enumerate() {
            if x.field >= self.fields.len() { continue }
            let by = self.by(x.field);
            // a day is chosen, not a second
            if let Some(day) = if let Value::Date(d) = x.value { (d != 0).then(|| d - d.rem_euclid(86_400)) } else { None } {
                all.push(format!("{by} МЕЖДУ &Отбор{k} И &ОтборПо{k}"));
                p.extend([named(&format!("Отбор{k}"), Value::Date(day)), named(&format!("ОтборПо{k}"), Value::Date(day + 86_399))]);
            } else { all.push(format!("{by} = &Отбор{k}")); p.push(named(&format!("Отбор{k}"), x.value.clone())) }
        }
        let mut k = 1000;
        for c in self.ask.more.iter().filter(|c| c.works()) { all.extend(self.part_of(i, c, &mut k, &mut p)) }
        if let (true, Some(y)) = (self.posts, self.ask.posted) { all.push(if y { "Т.Проведен".into() } else if self.mark { "НЕ Т.Проведен И НЕ Т.ПометкаУдаления".into() } else { "НЕ Т.Проведен".to_string() }) }
        if let (true, Some((a, b))) = (self.doc, self.ask.span) { all.push("Т.Дата МЕЖДУ &НачалоСписка И &КонецСписка".into()); p.extend([named("НачалоСписка", Value::Date(a)), named("КонецСписка", Value::Date(b))]) }
        if self.tree {
            if !self.flat() { all.push("Т.Родитель = &ПапкаСписка".into()); p.push(named("ПапкаСписка", Value::Ref(self.meta, self.ask.folder.unwrap_or(ROOT)))) }
            // a folder is not a thing that was looked for
            else { all.push("НЕ Т.ЭтоГруппа".into()) }
        }
        (if all.is_empty() { String::new() } else { format!(" ГДЕ {}", all.join(" И ")) }, p)
    }
    /// What the list is ordered by. The reference is the last, so that the order is the same every time.
    fn keys(&self, i: &Interp) -> Vec<Key> {
        let (n, mut desc) = self.ask.sort;
        let mut keys: Vec<Key> = self.grouped(i).map(|(by, desc)| Key { by, desc }).collect();
        // things are ordered by their names
        if self.ask.order.is_empty() { if let Some(f) = self.fields.get(n) { keys.extend(terms(i, self.by(n), &f.ty, false).into_iter().map(|by| Key { by, desc })) } }
        for s in &self.ask.order { keys.extend(self.terms_of(i, &s.path, false).into_iter().map(|by| Key { by, desc: s.down })); desc = s.down }
        for x in if self.doc { &["Дата", "Номер"][..] } else { &["Наименование"] } { if self.fields.iter().any(|f| f.name == *x) { keys.push(Key { by: format!("Т.{x}"), desc }) } }
        keys.push(Key { by: "Т.Ссылка".into(), desc });
        // the first of two equal ones says it all
        let mut seen = HashSet::new();
        keys.retain(|k| seen.insert(k.by.clone()));
        if self.tree && !self.flat() { keys.insert(0, Key { by: "Т.ЭтоГруппа".into(), desc: true }) }
        keys
    }
    fn order(&self, i: &Interp) -> String { self.keys(i).iter().map(|k| format!("{}{}", k.by, if k.desc { " УБЫВ" } else { "" })).collect::<Vec<_>>().join(", ") }
    /// The base has no index for this order: a page from the middle needs the whole list to be sorted.
    pub fn slow(&self) -> bool { self.slow.get() }
    /// References of rows from a place on.
    pub fn ids(&self, i: &Interp, from: usize, count: usize) -> Result<Vec<Id>, String> {
        if self.slow.get() && self.whole.borrow().is_none() { let all = self.sorted(i, usize::MAX)?; *self.whole.borrow_mut() = Some(all); self.pages.borrow_mut().clear() }
        if let Some(all) = &*self.whole.borrow() { return Ok(all.iter().skip(from).take(count).copied().collect()) }
        let t = Instant::now();
        let (c, p) = self.cond(i);
        let r = i.leniently(|| i.piece(&format!("ВЫБРАТЬ Т.Ссылка ИЗ {} КАК Т{c} УПОРЯДОЧИТЬ ПО {}", self.table(i), self.order(i)), &Rc::new(Obj::Struct(RefCell::new(p))), Window::Rows(from as u64, count as u64))).map_err(|x| x.to_string())?.0;
        let r = r.rows.iter().filter_map(|r| id_of(&r[0])).collect();
        if t.elapsed() > if c.is_empty() { SLOW } else { 3 * SLOW } { self.slow.set(true) }
        Ok(r)
    }
    /// The whole list in its order, or `most` rows of it, any of them. The base gives the rows as they lie, which is several times quicker than sorting them there.
    fn sorted(&self, i: &Interp, most: usize) -> Result<Vec<Id>, String> {
        let (c, p) = self.cond(i);
        let keys = self.keys(i);
        let r = asked(i, &format!("ВЫБРАТЬ {}{} ИЗ {} КАК Т{c}", if most < usize::MAX { format!("ПЕРВЫЕ {most} ") } else { String::new() }, keys.iter().enumerate().map(|(k, x)| format!("{} КАК К{k}", x.by)).collect::<Vec<_>>().join(", "), self.table(i)), p)?;
        let rows = r.rows;
        // a column where all is the same orders nothing; most rows are told apart by the beginning of the next one
        let from = (0..keys.len()).find(|c| rows.iter().any(|r| compare(&r[*c], &rows[0][*c]).is_ne())).unwrap_or(0);
        let mut order: Vec<(u64, u32)> = crate::quick::heads(rows.len(), |k| match &rows[k][from] { v @ Value::Str(s) => (v, &**s), v => (v, "") }).into_iter().zip(0..).collect();
        let down = keys[from].desc;
        order.sort_unstable_by(|a, b| {
            if a.0 != b.0 { return if down { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) } }
            rows[a.1 as usize].iter().zip(&rows[b.1 as usize]).zip(&keys).map(|((a, b), k)| if k.desc { compare(b, a) } else { compare(a, b) }).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
        });
        Ok(order.iter().filter_map(|k| rows[k.1 as usize].last().and_then(id_of)).collect())
    }
    /// The page a row is in and its number there.
    pub fn line(&self, i: &Interp, k: usize) -> Result<Option<(Rc<Vec<Line>>, usize)>, String> {
        let n = k / PAGE;
        let page = self.pages.borrow().get(&n).cloned();
        let page = match page { Some(p) => p, None => {
            let p = Rc::new(self.page(i, n)?);
            let mut all = self.pages.borrow_mut();
            // those far from here are not needed soon
            if all.len() >= KEPT { let far = all.keys().copied().max_by_key(|x| x.abs_diff(n)); if let Some(x) = far { all.remove(&x); } }
            all.insert(n, p.clone());
            p
        } };
        Ok((k % PAGE < page.len()).then_some((page, k % PAGE)))
    }
    fn page(&self, i: &Interp, n: usize) -> Result<Vec<Line>, String> {
        self.lines(i, &self.ids(i, n * PAGE, PAGE)?)
    }
    /// These rows in this order.
    pub fn lines(&self, i: &Interp, ids: &[Id]) -> Result<Vec<Line>, String> {
        if ids.is_empty() { return Ok(vec![]) }
        let cols: String = (0..self.fields.len()).map(|k| format!(", {}", self.by(k))).collect();
        let more: Vec<&str> = [(self.mark, "Т.ПометкаУдаления"), (self.doc, "Т.Проведен"), (self.tree, "Т.ЭтоГруппа"), (self.tree, "Т.Родитель")].iter().filter(|x| x.0).map(|x| x.1).collect();
        // whether a row fits the condition of a colour is told by the base, with the row
        let (mut n, mut p) = (1000, vec![]);
        let tint: Vec<(usize, String)> = self.ask.paints.iter().enumerate().filter(|x| x.1.cond.works()).map(|(k, x)| (k, setup::as_column(self.part_of(i, &x.cond, &mut n, &mut p)))).collect();
        let r = self.of_with(i, &format!("Т.Ссылка{cols}{}{}", more.iter().map(|m| format!(", {m}")).collect::<String>(), tint.iter().map(|x| format!(", {} КАК Краска{}", x.1, x.0)).collect::<String>()), ids, p)?;
        let last = 1 + self.fields.len() + more.len();
        let place: HashMap<Id, usize> = r.rows.iter().enumerate().filter_map(|(k, r)| Some((id_of(&r[0])?, k))).collect();
        let at = |r: &[Value], n: &str| more.iter().position(|m| *m == n).map(|k| r[1 + self.fields.len() + k].clone());
        let yes = |r: &[Value], n: &str| matches!(at(r, n), Some(Value::Bool(true)));
        let mut paths: HashMap<Id, String> = HashMap::new();
        let texts = i.texts_of(r.rows.iter().flat_map(|r| &r[1..=self.fields.len()])).map_err(|x| x.to_string())?;
        ids.iter().filter_map(|id| place.get(id).map(|k| (id, &r.rows[*k]))).map(|(id, r)| {
            let values = r[1..=self.fields.len()].to_vec();
            let path = if self.tree && self.flat() { match at(r, "Т.Родитель") { Some(Value::Ref(_, up)) if up != ROOT => match paths.get(&up) { Some(p) => p.clone(), None => { let p = self.path(i, up)?.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" / "); paths.insert(up, p.clone()); p } }, _ => String::new() } } else { String::new() };
            Ok(Line { id: *id, cells: values.iter().zip(&self.fields).map(|(v, f)| if matches!(v, Value::Bool(_)) { show(i, v) } else { show_among(i, v, &f.ty, &texts) }).collect(), values, marked: yes(r, "Т.ПометкаУдаления"), posted: yes(r, "Т.Проведен"), folder: yes(r, "Т.ЭтоГруппа"), path, paints: tint.iter().enumerate().filter(|(k, _)| !yes(r, "Т.ЭтоГруппа") && matches!(r[last + k], Value::Bool(true))).map(|x| x.1.0).collect() })
        }).collect()
    }
    /// Something of these rows, as the right to see them allows.
    fn of(&self, i: &Interp, what: &str, ids: &[Id]) -> Result<Rows, String> { self.of_with(i, what, ids, vec![]) }
    fn of_with(&self, i: &Interp, what: &str, ids: &[Id], mut p: Vec<Named>) -> Result<Rows, String> {
        let list = Value::obj(Obj::Array(RefCell::new(ids.iter().map(|id| Value::Ref(self.meta, *id)).collect())));
        asked(i, &format!("ВЫБРАТЬ {what} ИЗ {} КАК Т ГДЕ Т.Ссылка В (&СтрокиСписка)", self.table(i)), { p.push(named("СтрокиСписка", list)); p })
    }
    /// Folders from the top down to this one, with it.
    pub fn path(&self, i: &Interp, mut id: Id) -> Result<Vec<(Id, String)>, String> {
        let mut out: Vec<(Id, String)> = vec![];
        while id != ROOT && !out.iter().any(|x| x.0 == id) {
            out.push((id, i.text(&Value::Ref(self.meta, id)).map_err(|x| x.to_string())?));
            id = self.of(i, "Т.Родитель", &[id])?.rows.first().and_then(|r| id_of(&r[0])).unwrap_or(ROOT);
        }
        out.reverse();
        Ok(out)
    }
    /// Where a row is now; `None`: the list does not show it.
    pub fn place(&self, i: &Interp, id: Id) -> Result<Option<usize>, String> {
        if let Some(all) = &*self.whole.borrow() { return Ok(all.iter().position(|x| *x == id)) }
        let keys = self.keys(i);
        let (c, mut p) = self.cond(i);
        let and = if c.is_empty() { " ГДЕ " } else { " И " };
        p.push(named("ИскомаяСтрока", Value::Ref(self.meta, id)));
        let r = asked(i, &format!("ВЫБРАТЬ {} ИЗ {} КАК Т{c}{and}Т.Ссылка = &ИскомаяСтрока", keys.iter().enumerate().map(|(k, x)| format!("{} КАК К{k}", x.by)).collect::<Vec<_>>().join(", "), self.table(i)), p.clone())?;
        let Some(r) = r.rows.into_iter().next() else { return Ok(None) };
        // rows before it: the first key that differs is before
        let sign = |k: usize| if keys[k].desc { ">" } else { "<" };
        let truth = |k: usize| matches!(r[k], Value::Bool(_));
        let same = |k: usize| match r[k] { Value::Null | Value::Undefined => format!("{} ЕСТЬ NULL", keys[k].by), _ => format!("{} = &К{k}", keys[k].by) };
        // an empty name is before the others in the order of a database, and nothing is less than it
        let before = |k: usize| match r[k] { Value::Null | Value::Undefined => if keys[k].desc { format!("НЕ {} ЕСТЬ NULL", keys[k].by) } else { "ЛОЖЬ".into() }, Value::Bool(b) => if b == keys[k].desc { "ЛОЖЬ".into() } else { format!("{} = {}", keys[k].by, if b { "ЛОЖЬ" } else { "ИСТИНА" }) }, _ => { let s = format!("{} {} &К{k}", keys[k].by, sign(k)); if keys[k].desc || tally::plain(&keys[k].by) { s } else { format!("({s} ИЛИ {} ЕСТЬ NULL)", keys[k].by) } } };
        let any: Vec<String> = (0..keys.len()).map(|k| (0..k).map(same).chain([before(k)]).collect::<Vec<_>>().join(" И ")).collect();
        for (k, v) in r.iter().enumerate() { if !matches!(v, Value::Null | Value::Undefined) { p.push(named(&format!("К{k}"), v.clone())) } }
        // the first key alone lets an index leave out the rest
        let lead = if truth(0) || keys.len() < 2 || matches!(r[0], Value::Null | Value::Undefined) || !tally::plain(&keys[0].by) { String::new() } else { format!("{} {}= &К0 И ", keys[0].by, sign(0)) };
        let n = asked(i, &format!("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ {} КАК Т{c}{and}{lead}({})", self.table(i), any.iter().map(|a| format!("({a})")).collect::<Vec<_>>().join(" ИЛИ ")), p)?;
        Ok(match n.rows.first().map(|r| &r[0]) { Some(Value::Num(n)) => usize::try_from(*n).ok(), _ => None })
    }
    /// Every chosen row in the order of the list.
    pub fn chosen(&self, i: &Interp, pick: &Pick) -> Result<Vec<Id>, String> {
        if !pick.all && pick.ids.len() < 2 { return Ok(pick.ids.iter().copied().collect()) }
        Ok(self.ids(i, 0, self.count)?.into_iter().filter(|x| pick.has(x)).collect())
    }
    /// Writes and posts documents one by one; gives how many are posted and what was said about the others.
    pub fn post(&self, i: &Interp, ids: &[Id]) -> (usize, Vec<String>) {
        // one document is posted as from its form; many keep their dates, or their order would change
        let how = (ids.len() == 1).then(crate::live::by_date);
        self.each(i, ids, &|o| i.call_method(o, "Записать", std::iter::once(Value::Sys("РежимЗаписиДокумента".into(), "Проведение".into())).chain(how.clone()).collect()).map(|_| ()))
    }
    /// Marks for deletion, or takes the marks off when all of these have them.
    pub fn mark(&self, i: &Interp, ids: &[Id]) -> Result<(usize, bool, Vec<String>), String> {
        let mut on = false;
        for x in ids.chunks(PORTION) { on |= self.of(i, "Т.ПометкаУдаления", x)?.rows.iter().any(|r| !matches!(r[0], Value::Bool(true))) }
        let (n, said) = self.each(i, ids, &|o| i.call_method(o, "УстановитьПометкуУдаления", vec![Value::Bool(on)]).map(|_| ()));
        Ok((n, on, said))
    }
    fn each(&self, i: &Interp, ids: &[Id], what: &dyn Fn(&Value) -> crate::interp::Res<()>) -> (usize, Vec<String>) {
        let (mut done, mut said) = (0, vec![]);
        for id in ids {
            let r = Value::Ref(self.meta, *id);
            i.messages.borrow_mut().clear();
            match i.call_method(&r, "ПолучитьОбъект", vec![]).and_then(|o| what(&o)) {
                Ok(()) => done += 1,
                Err(x) => { let m: Vec<String> = i.messages.borrow_mut().drain(..).collect(); said.push(format!("{}: {}", i.text(&r).unwrap_or_default(), if m.is_empty() { x.to_string() } else { m.join(" ") })) }
            }
        }
        (done, said)
    }
    /// Totals of the columns that have them over the chosen rows; those marked for deletion are left out.
    pub fn sums(&self, i: &Interp, pick: &Pick) -> Result<Vec<(usize, Decimal)>, String> {
        let f = self.summed();
        if f.is_empty() { return Ok(vec![]) }
        let mut total = vec![Decimal::ZERO; f.len()];
        let what = self.what(&f);
        let mut add = |r: Rows, sign: Decimal| if let Some(r) = r.rows.first() { for (t, v) in total.iter_mut().zip(r) { if let Value::Num(n) = v { *t += *n * sign } } };
        if pick.all { let (c, p) = self.cond(i); add(asked(i, &format!("ВЫБРАТЬ {what} ИЗ {} КАК Т{c}", self.table(i)), p)?, Decimal::ONE) }
        let ids: Vec<Id> = pick.ids.iter().copied().collect();
        for x in ids.chunks(PORTION) { add(self.of(i, &what, x)?, if pick.all { Decimal::NEGATIVE_ONE } else { Decimal::ONE }) }
        Ok(f.into_iter().zip(total).collect())
    }
}
/// Where rows of a list go on paper besides the rows: lines under the title, totals by the numbers of columns.
#[derive(Default)]
pub(crate) struct Around { pub under: Vec<String>, pub foot: Vec<(usize, String)>, /** Said under the table. */ pub after: String }
/// A list on paper. `head`: headings of columns and whether they hold numbers.
pub(crate) fn paper(title: &str, head: &[(String, bool)], mut lines: Vec<Vec<String>>, a: &Around) -> Rc<Obj> {
    use crate::sheet::{Align, Cell, Data, Font, Row, Sheet, Style};
    let foot = |c: usize| a.foot.iter().find(|f| f.0 == c).map(|f| f.1.as_str());
    let some: Vec<usize> = (0..head.len()).filter(|c| foot(*c).is_some() || lines.iter().any(|l| !l[*c].trim().is_empty())).collect();
    // eighths of a character
    let cols: Rc<Vec<f32>> = Rc::new(some.iter().map(|c| 10.0 * lines.iter().map(|l| l[*c].chars().count()).chain([head[*c].0.chars().count() + 1]).chain(foot(*c).map(|t| t.chars().count() + 1)).max().unwrap_or(0).clamp(6, 40) as f32 + 12.0).collect());
    let font = |bold: bool, size: f32| Some(Font { bold, size, ..Default::default() });
    // left, top, right, bottom
    let style = |c: usize, bold: bool, border: [Option<u8>; 4]| Rc::new(Style { font: font(bold, 9.0), across: head[c].1.then_some(Align::Right), wrap: true, border, ..Default::default() });
    let row = |cells: Vec<(usize, String, Rc<Style>)>| Row { cells: cells.into_iter().map(|(n, text, style)| (n, Cell { text, style, ..Default::default() })).collect(), cols: cols.clone(), ..Default::default() };
    let (thin, thick) = ([None, None, None, Some(1)], [None, None, None, Some(2)]);
    let (top, body): (Vec<_>, Vec<_>) = (some.iter().map(|c| style(*c, true, thick)).collect(), some.iter().map(|c| style(*c, false, thin)).collect());
    let small = Rc::new(Style { font: font(false, 9.0), ..Default::default() });
    let mut rows = vec![row(vec![(0, title.into(), Rc::new(Style { font: font(true, 14.0), ..Default::default() }))])];
    rows.extend(a.under.iter().map(|t| row(vec![(0, t.clone(), small.clone())])));
    rows.push(row(vec![]));
    let at = rows.len();
    rows.push(row(some.iter().enumerate().map(|(n, c)| (n, head[*c].0.clone(), top[n].clone())).collect()));
    rows.extend(lines.iter_mut().map(|l| row(some.iter().enumerate().map(|(n, c)| (n, std::mem::take(&mut l[*c]), body[n].clone())).collect())));
    if !a.foot.is_empty() { rows.push(row(some.iter().enumerate().map(|(n, c)| (n, foot(*c).unwrap_or_default().to_string(), style(*c, true, [None, Some(2), None, None]))).collect())) }
    if !a.after.is_empty() { rows.push(row(vec![])); rows.push(row(vec![(0, a.after.clone(), small)])) }
    let s = Sheet::new(Data { rows, ..Default::default() });
    // every page has the headings
    s.props.borrow_mut().insert("повторятьприпечатистроки", Value::str(&format!("R{0}:R{0}", at + 1)));
    Rc::new(Obj::Sheet(Box::new(s)))
}
impl Interp {
    /// Whether objects of this kind may be posted.
    pub fn posts(&self, m: usize) -> bool { let o = &self.cfg.objects[m]; o.kind == Kind::Document && !o.no_posting }
}
