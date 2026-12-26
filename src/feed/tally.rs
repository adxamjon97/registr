//! What a list says of all its rows at once: how many there are and the totals of its columns, a column that a person has made of
//! two others, what is remembered between visits, and the list on paper.
//!
//! The totals of a million rows take a second. The query is made here, where the rights of the user are known, and is run by a
//! thread with a connection of its own, so that nothing in the window waits for it.
use super::*;
use crate::db::{Db, Sql, Stopper};
use crate::interp::struct_put;
use crate::meta::{Role, Ty};
use crate::report::{Span, Unit};
use crate::settings::Store;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Words of a name whose numbers are not added up: a sum of prices says nothing.
const APART: [&str; 17] = ["цен", "курс", "ставк", "процент", "коэффициент", "кратност", "приоритет", "price", "rate", "percent", "coefficient", "ratio", "priority", "narx", "kurs", "foiz", "stavka"];
const ALONE: [&str; 12] = ["код", "номер", "год", "месяц", "порядок", "%", "code", "number", "year", "month", "kod", "raqam"];
/// Such a number is added up whatever else its name says: `СуммаПроцентов`.
const MONEY: [&str; 8] = ["сумм", "количеств", "стоимост", "amount", "sum", "total", "summa", "miqdor"];
/// Whether a total of a number makes sense, by its name.
pub fn money(name: &str) -> bool {
    let low = crate::ui::label(name).to_lowercase();
    let mut w = low.split(|c: char| !c.is_alphanumeric() && c != '%').filter(|w| !w.is_empty()).peekable();
    let all: Vec<&str> = w.by_ref().collect();
    all.iter().any(|w| MONEY.iter().any(|m| w.starts_with(m))) || !all.iter().any(|w| ALONE.contains(w) || APART.iter().any(|a| w.starts_with(a)))
}
/// An attribute of the table itself, not one behind a reference and not a calculation: it is never NULL in a base of ours.
pub(super) fn plain(by: &str) -> bool { by.strip_prefix("Т.").is_some_and(|x| x.chars().all(|c| c.is_alphanumeric() || c == '_')) }

/// A column of two others: `a` and `b` are names of fields in lower case, `op` is one of `×÷+−`.
#[derive(Clone, PartialEq, Debug)]
pub struct Calc { pub name: String, pub a: String, pub op: char, pub b: String }
pub const OPS: [char; 4] = ['×', '÷', '+', '−'];
impl Calc {
    /// Digits after the point: hundredths, or as many as the terms of a sum have.
    fn digits(&self, a: &Ty, b: &Ty) -> u32 { let most = a.num.unwrap_or(0).max(b.num.unwrap_or(0)); if matches!(self.op, '×' | '÷') { 2 } else { most.min(10) } }
    /// The same as the database makes, for a sample. Nothing is divided by zero.
    pub fn of(&self, a: Decimal, b: Decimal, digits: u32) -> Option<Decimal> {
        let x = match self.op { '×' => a.checked_mul(b), '÷' => if b.is_zero() { Some(Decimal::ZERO) } else { a.checked_div(b) }, '+' => a.checked_add(b), _ => a.checked_sub(b) }?;
        Some(x.round_dp_with_strategy(digits, rust_decimal::RoundingStrategy::MidpointAwayFromZero))
    }
}

/// Numbers of a whole list. `all`: rows without the filters. `marked`: rows left out of the sums, for they wait to be deleted.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Tally { pub count: usize, pub all: usize, pub marked: usize, /** Columns by their numbers. */ pub sums: Vec<(usize, Decimal)> }
type Query = (String, Vec<Sql>);
/// Queries that are ready to be run anywhere, and the columns they give.
pub struct Job { ask: Vec<Query>, cols: Vec<usize> }
fn number(x: &Sql) -> Decimal { match x { Sql::Int(n) => (*n).into(), Sql::Num(n) => *n, Sql::Text(t) => t.parse().unwrap_or_default(), _ => Decimal::ZERO } }
fn whole(x: Decimal) -> usize { usize::try_from(x).unwrap_or(0) }
impl Job {
    /// Takes the queries as the base will get them, with the rights of the user in them.
    pub(super) fn of(i: &Interp, texts: [(String, Vec<Named>); 2], cols: Vec<usize>) -> Option<Job> {
        let mut ask = vec![];
        for (t, p) in texts {
            *i.db.caught.borrow_mut() = Some(vec![]);
            let r = i.leniently(|| i.query(&t, &Rc::new(Obj::Struct(RefCell::new(p)))));
            let mut got = i.db.caught.borrow_mut().take().unwrap_or_default();
            // temporary tables live in one connection
            if r.is_err() || got.len() != 1 || got[0].0.contains(&format!("{}.vt", i.db.temp())) { return None }
            ask.append(&mut got);
        }
        Some(Job { ask, cols })
    }
    fn run(&self, db: &Db) -> Result<Tally, String> {
        let mut t = Tally::default();
        if let Some(r) = db.rows(&self.ask[0].0, &self.ask[0].1)?.first() { t.read(&r.iter().map(number).collect::<Vec<_>>(), &self.cols) }
        t.all = match self.ask.get(1) { Some(q) => db.rows(&q.0, &q.1)?.first().map_or(0, |r| whole(number(&r[0]))), None => t.count };
        Ok(t)
    }
}
impl Tally {
    pub(super) fn of(i: &Interp, [a, b]: [(String, Vec<Named>); 2], cols: &[usize]) -> Result<Tally, String> {
        let mut t = Tally::default();
        let ask = |(t, p): (String, Vec<Named>)| -> Result<Vec<Decimal>, String> { let r = i.leniently(|| i.query(&t, &Rc::new(Obj::Struct(RefCell::new(p))))).map_err(|x| x.to_string())?; Ok(r.last().and_then(|r| r.rows.first()).map(|r| r.iter().map(|v| if let Value::Num(n) = v { *n } else { Decimal::ZERO }).collect()).unwrap_or_default()) };
        let r = ask(a)?;
        if r.len() > 1 { t.read(&r, cols) }
        t.all = ask(b)?.first().copied().map_or(0, whole);
        Ok(t)
    }
    fn read(&mut self, r: &[Decimal], cols: &[usize]) { self.count = whole(r[0]); self.marked = whole(r[1]); self.sums = cols.iter().copied().zip(r[2..].iter().copied()).collect() }
}

/// Counts beside the window, with a connection of its own. A new order stops the one before.
pub struct Counter { orders: Sender<(u64, Job)>, made: Receiver<(u64, Result<Tally, String>)>, last: Arc<AtomicU64>, stop: Arc<Mutex<Option<Stopper>>>, waits: bool }
impl Counter {
    /// `ready` is called when something is counted.
    pub fn start(base: &str, ready: impl Fn() + Send + 'static) -> Counter {
        let ((orders, inbox), (out, made)) = (channel::<(u64, Job)>(), channel());
        let (last, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(Mutex::new(None)));
        let (base, l, s) = (base.to_string(), last.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("totals".into()).spawn(move || {
            let mut db: Option<Db> = None;
            while let Ok(mut x) = inbox.recv() {
                while let Ok(y) = inbox.try_recv() { x = y }
                let (n, job) = x;
                let mut go = || {
                    if db.is_none() { let d = Db::open(&base)?; if let Ok(mut s) = s.lock() { *s = Some(d.stopper()) } db = Some(d) }
                    let d = db.as_ref().ok_or("нет базы")?;
                    d.until(Some((l.clone(), n)));
                    match job.run(d) {
                        // the order to stop was for the one before
                        Err(_) if d.interrupted() && l.load(SeqCst) == n => job.run(d),
                        r => r,
                    }
                };
                let r = go();
                // a server may have closed the connection meanwhile
                if r.is_err() { db = None }
                if l.load(SeqCst) == n { if out.send((n, r)).is_err() { return } ready() }
            }
        });
        Counter { orders, made, last, stop, waits: false }
    }
    pub fn order(&mut self, job: Job) { self.cancel(); self.waits = self.orders.send((self.last.load(SeqCst), job)).is_ok() }
    /// What is being counted is not wanted any more.
    pub fn cancel(&mut self) {
        self.last.fetch_add(1, SeqCst);
        if self.waits { if let Ok(s) = self.stop.lock() { if let Some(s) = &*s { s.stop() } } }
        self.waits = false;
    }
    pub fn busy(&self) -> bool { self.waits }
    /// What was ordered last, once.
    pub fn take(&mut self) -> Option<Result<Tally, String>> {
        while let Ok((n, r)) = self.made.try_recv() { if n == self.last.load(SeqCst) { self.waits = false; return Some(r) } }
        None
    }
}
impl Drop for Counter { fn drop(&mut self) { self.cancel() } }

impl Feed {
    /// How many columns are of the object itself: the one made by the person stands after them.
    pub(super) fn own(&self) -> usize { self.fields.len() - self.calc.is_some() as usize }
    /// A column as the query names it.
    pub(super) fn by(&self, k: usize) -> String {
        let Some(c) = self.calc.as_ref().filter(|_| k == self.own()) else { return format!("Т.{}", self.fields[k].name) };
        let name = |n: &str| self.fields.iter().find(|f| f.low == *n).map_or("NULL".into(), |f| format!("Т.{}", f.name));
        let (a, b) = (name(&c.a), name(&c.b));
        let x = match c.op { '×' => format!("{a} * {b}"), '÷' => format!("ВЫБОР КОГДА {b} = 0 ТОГДА 0 ИНАЧЕ {a} / {b} КОНЕЦ"), '+' => format!("{a} + {b}"), _ => format!("{a} - {b}") };
        format!("ВЫРАЗИТЬ({x} КАК ЧИСЛО(31, {}))", self.fields[k].ty.num.unwrap_or(2))
    }
    /// Columns that hold numbers and may be counted with.
    pub fn numbers(&self) -> Vec<usize> { (0..self.own()).filter(|k| { let f = &self.fields[*k]; f.ty.num.is_some() && f.ty.count() == 1 && f.ty.sys.is_none() && !matches!(f.low.as_str(), "код" | "номер") }).collect() }
    /// Whether a column has a total: as the person has said, else by its name.
    pub fn adds(&self, k: usize) -> bool {
        let f = &self.fields[k];
        if k < self.own() && !self.numbers().contains(&k) { return false }
        self.said.get(&f.low).copied().unwrap_or_else(|| money(&f.name) && (f.title.is_empty() || money(&f.title)) && !(k == self.own() && self.calc.as_ref().is_some_and(|c| c.op == '÷')))
    }
    pub fn summed(&self) -> Vec<usize> { (0..self.fields.len()).filter(|k| self.adds(*k)).collect() }
    /// Sums of these columns for a query.
    pub(super) fn what(&self, cols: &[usize]) -> String { cols.iter().map(|k| { let x = self.by(*k); if self.mark { format!("СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 0 ИНАЧЕ {x} КОНЕЦ) КАК С{k}") } else { format!("СУММА({x}) КАК С{k}") } }).collect::<Vec<_>>().join(", ") }
    /// Makes a column of two others, changes it or takes it away. The rows are to be read again.
    pub fn count_by(&mut self, c: Option<Calc>) {
        let had = self.own();
        if self.calc.take().is_some() { self.fields.truncate(had); }
        let c = c.filter(|c| OPS.contains(&c.op) && [&c.a, &c.b].iter().all(|n| self.numbers().iter().any(|k| self.fields[*k].low == **n)));
        if let Some(c) = c {
            let ty = |n: &str| self.fields.iter().find(|f| f.low == *n).map(|f| f.ty.clone()).unwrap_or_default();
            let name = if c.name.trim().is_empty() { t!("Расчёт").to_string() } else { c.name.trim().to_string() };
            // a space keeps it apart from the names of the configuration
            self.fields.push(Field { low: format!(" {}", name.to_lowercase()), title: name.clone(), name: name.clone(), ty: Ty::num(c.digits(&ty(&c.a), &ty(&c.b))), role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None });
            self.calc = Some(Calc { name, ..c });
        }
        // what was asked of a column that is not there any more
        let n = self.fields.len();
        self.ask.only.retain(|o| o.field < had);
        if self.ask.sort.0 >= n { let by = if self.doc { "дата" } else { "наименование" }; self.ask.sort = (self.fields.iter().position(|f| f.low == by).unwrap_or(0), self.doc) }
    }
    /// Whether the person sees only a part of the rows.
    pub fn narrowed(&self) -> bool { self.ask.span.is_some() || self.ask.posted.is_some() || !self.ask.only.is_empty() || !self.ask.find.trim().is_empty() }

    fn tally_texts(&self, i: &Interp) -> [(String, Vec<Named>); 2] {
        let cols = self.summed();
        let (c, p) = self.cond(i);
        let marked = if self.mark { "СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 1 ИНАЧЕ 0 КОНЕЦ)" } else { "0" };
        let sums = if cols.is_empty() { String::new() } else { format!(", {}", self.what(&cols)) };
        // the same list with nothing asked of it
        let bare = Feed { meta: self.meta, title: String::new(), fields: vec![], ask: Ask::default(), count: 0, fixed: self.fixed.clone(), tree: self.tree, calc: None, said: HashMap::new(), posts: false, doc: self.doc, mark: self.mark, pages: RefCell::default(), whole: RefCell::default(), slow: Cell::new(false) };
        let (all, q) = bare.cond(i);
        let t = self.table(i);
        [(format!("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К, {marked} КАК П{sums} ИЗ {t} КАК Т{c}"), p), (format!("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ {t} КАК Т{all}"), q)]
    }
    /// The question of [`Feed::tally`] for a [`Counter`]. `None`: only this connection can answer it.
    pub fn job(&self, i: &Interp) -> Option<Job> { Job::of(i, self.tally_texts(i), self.summed()) }
    /// How many rows there are and the totals over all of them, not only over those that were read.
    pub fn tally(&self, i: &Interp) -> Result<Tally, String> { Tally::of(i, self.tally_texts(i), &self.summed()) }
    /// A total as it is shown in its column.
    pub fn sum_text(&self, i: &Interp, k: usize, v: Decimal) -> String { show_field(i, &Value::Num(v), &self.fields[k].ty) }

    // ---- between visits
    fn kept_under(&self, i: &Interp) -> String { let o = &i.cfg.objects[self.meta]; format!("{}.{}", o.kind.ru(), o.name) }
    /// Keeps the filters, the period, the column of the person and the choice of totals for the user who works.
    pub fn keep(&self, i: &Interp, span: Option<Span>) -> Result<(), String> {
        let make = |all: Vec<(&str, Value)>| -> Result<Value, String> { let s = RefCell::new(vec![]); for (n, v) in all { struct_put(&s, n, v).map_err(|x| x.to_string())? } Ok(Value::obj(Obj::Struct(s))) };
        let mut all = vec![];
        if let Some(s) = span { all.push(("Период", pack_span(s)?)) }
        if let Some(y) = self.ask.posted { all.push(("Проведен", Value::Bool(y))) }
        let only = self.ask.only.iter().filter(|o| o.field < self.own()).map(|o| make(vec![("Поле", Value::str(&self.fields[o.field].low)), ("Значение", o.value.clone())])).collect::<Result<Vec<_>, _>>()?;
        if !only.is_empty() { all.push(("Отбор", Value::obj(Obj::Array(RefCell::new(only))))) }
        if let Some(c) = &self.calc { all.push(("Расчет", make(vec![("Имя", Value::str(&c.name)), ("А", Value::str(&c.a)), ("Действие", Value::str(&c.op.to_string())), ("Б", Value::str(&c.b))])?)) }
        let mut said: Vec<_> = self.said.iter().collect();
        said.sort();
        if !said.is_empty() { all.push(("Итоги", Value::obj(Obj::Array(RefCell::new(said.into_iter().map(|(n, y)| make(vec![("Поле", Value::str(n)), ("Да", Value::Bool(*y))])).collect::<Result<Vec<_>, _>>()?))))) }
        let v = if all.is_empty() { None } else { Some(make(all)?) };
        i.keep_settings(&[(Store::System, &self.kept_under(i), KEY, v)]).map_err(|x| x.to_string())
    }
    /// Takes what was kept; what does not suit any more is left out. Gives the period. The rows are to be read again when the answer is `true`.
    pub fn recall(&mut self, i: &Interp) -> (bool, Option<Span>) {
        let Some(v) = i.settings(Store::System, &self.kept_under(i)).unwrap_or_default().into_iter().find(|x| x.0 == KEY).map(|x| x.1) else { return (false, None) };
        let get = |v: &Value, n: &str| if has(v, n) { i.get(v, n).ok() } else { None };
        let text = |v: &Value, n: &str| match get(v, n) { Some(Value::Str(t)) => t.to_string(), _ => String::new() };
        let list = |n: &str| match get(&v, n) { Some(Value::Obj(o)) => if let Obj::Array(a) = &*o { a.borrow().clone() } else { vec![] }, _ => vec![] };
        if let Some(c) = get(&v, "расчет") { self.count_by(Some(Calc { name: text(&c, "имя"), a: text(&c, "а"), op: text(&c, "действие").chars().next().unwrap_or(' '), b: text(&c, "б") })) }
        self.said = list("итоги").iter().map(|x| (text(x, "поле"), matches!(get(x, "да"), Some(Value::Bool(true))))).collect();
        for x in list("отбор") {
            let Some(field) = self.fields.iter().position(|f| f.low == text(&x, "поле")) else { continue };
            let Some(value) = get(&x, "значение") else { continue };
            let t = if matches!(value, Value::Bool(_)) { show(i, &value) } else { show_field(i, &value, &self.fields[field].ty) };
            // a thing that is gone has no name
            if matches!(value, Value::Ref(_, id) if id != ROOT) && (t.is_empty() || t.starts_with('<')) { continue }
            self.ask.only.push(Only { field, value, text: t });
        }
        if let (true, Some(Value::Bool(y))) = (self.posts, get(&v, "проведен")) { self.ask.posted = Some(y) }
        let span = if self.doc { get(&v, "период") } else { None }.and_then(|p| span_of(i, &p));
        self.ask.span = span.map(|s| (s.from, s.to));
        (true, span)
    }

    /// What the rows are chosen by, in words.
    pub fn words(&self, span: Option<Span>) -> Vec<String> {
        let mut w = vec![];
        if let Some(s) = span { w.push(t!("Период: {t}", t = s.text())) }
        if let Some(y) = self.ask.posted { w.push(if y { t!("Проведён") } else { t!("Не проведён") }.to_string()) }
        w.extend(self.ask.only.iter().map(|o| format!("{}: {}", self.fields[o.field].label(), if o.text.trim().is_empty() { t!("пусто") } else { &o.text })));
        if !self.ask.find.trim().is_empty() { w.push(t!("Найти: {t}", t = self.ask.find.trim())) }
        w
    }
    /// These rows on paper with the totals under them. `base`: whose data it is. `of`: how many rows there are, when not all of them are here.
    pub fn sheet(&self, i: &Interp, ids: &[Id], base: &str, span: Option<Span>, t: &Tally) -> Result<Rc<Obj>, String> {
        let mut lines = vec![];
        for x in ids.chunks(PORTION) { lines.extend(self.lines(i, x)?.into_iter().map(|l| l.cells)) }
        let w = self.words(span);
        let mut foot: Vec<(usize, String)> = t.sums.iter().map(|(k, v)| (*k, self.sum_text(i, *k, *v))).collect();
        let n = t.count.to_string();
        let word = t!("Итого: {n}", n);
        if foot.iter().all(|f| f.0 != 0) { foot.push((0, word)) }
        let mut after = vec![];
        if ids.len() < t.count { after.push(t!("Напечатаны первые {n} {n|строка|строки|строк} из {all}. Итоги посчитаны по всем", n = ids.len(), all = t.count)) }
        if t.marked > 0 { after.push(t!("Помеченные на удаление не входят в итоги: {n}", n = t.marked)) }
        let under = vec![if w.is_empty() { t!("Без отборов").to_string() } else { w.join(" · ") }, format!("{}{}", if base.is_empty() { String::new() } else { format!("{base}, ") }, crate::value::date_text(crate::value::now(), "dd.MM.yyyy HH:mm"))];
        Ok(paper(&self.title, &self.fields.iter().map(|f| (f.label(), f.ty.num.is_some())).collect::<Vec<_>>(), lines, &super::Around { under, foot, after: after.join(". ") }))
    }
}
const KEY: &str = "СписокОкна";


pub(super) fn has(v: &Value, low: &str) -> bool { matches!(v, Value::Obj(o) if matches!(&**o, Obj::Struct(s) if s.borrow().iter().any(|n| *n.low == *low))) }
/// A period as it is kept between visits.
pub(super) fn pack_span(s: Span) -> Result<Value, String> {
    let (now, o) = (crate::value::now(), RefCell::new(vec![]));
    for (n, v) in [("Вид", Value::int(s.unit as i64)), ("С", Value::Date(s.from)), ("По", Value::Date(s.to)), ("Текущий", Value::Bool((s.from..=s.to).contains(&now)))] { struct_put(&o, n, v).map_err(|x| x.to_string())? }
    Ok(Value::obj(Obj::Struct(o)))
}
pub(super) fn span_of(i: &Interp, p: &Value) -> Option<Span> {
    let get = |n: &str| if has(p, n) { i.get(p, n).ok() } else { None };
    let (Some(Value::Num(u)), Some(Value::Date(from)), Some(Value::Date(to))) = (get("вид"), get("с"), get("по")) else { return None };
    let unit = Unit::ALL.get(whole(u)).copied()?;
    // the month that was the current one is so again
    Some(if matches!(get("текущий"), Some(Value::Bool(true))) && unit != Unit::Free { Span::of(unit, crate::value::now()) } else { Span { unit, from, to } })
}
