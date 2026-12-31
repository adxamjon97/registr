//! `Диаграмма` of the language: points, series and the numbers where they meet. What is drawn is `chart.rs`, the field of a form (`ПолеДиаграммы`) asks for it here.
use crate::chart::{Chart, Form, Series};
use crate::interp::{idx, num, truth, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::{Obj, Table};
use crate::own::Own;
use crate::report::Plain;
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// `ТочкаДиаграммы`, `СерияДиаграммы`. `text`: nothing while the value itself is the name, `said` is the text of the value then.
pub struct One { id: u64, series: bool, value: RefCell<Value>, said: RefCell<String>, text: RefCell<Option<String>>, tint: Cell<Option<[u8; 3]>>, details: RefCell<Value>, more: RefCell<HashMap<&'static str, Value>> }
#[derive(Clone)]
struct Meet { value: Option<Decimal>, details: Value, tip: String }
/// A chart. Its points and series are objects that a module holds, so they are kept as such: the same point is the same value.
pub struct Board { kind: RefCell<Value>, title: RefCell<String>, back: Cell<Option<[u8; 3]>>, points: RefCell<Vec<Rc<Obj>>>, series: RefCell<Vec<Rc<Obj>>>, meets: RefCell<HashMap<(u64, u64), Meet>>, more: RefCell<HashMap<(&'static str, &'static str), Value>> }
/// A point or a series of `Parts`.
#[derive(Clone, Debug)]
pub struct End<T> { pub value: T, pub said: String, pub text: Option<String>, pub tint: Option<[u8; 3]>, pub details: T, pub more: Vec<(&'static str, T)> }
/// A chart taken to pieces: for a copy of a document, for another thread, from a template. `meets`: the numbers of a point and a series, the value, the details and the tip.
#[derive(Clone, Debug)]
pub struct Parts<T> { pub kind: T, pub title: String, pub back: Option<[u8; 3]>, pub points: Vec<End<T>>, pub series: Vec<End<T>>, pub meets: Vec<(usize, usize, Option<Decimal>, T, String)>, pub more: Vec<((&'static str, &'static str), T)> }
impl<T> Parts<T> {
    pub fn map<U>(&self, f: impl Fn(&T) -> U) -> Parts<U> {
        let ends = |l: &[End<T>]| l.iter().map(|e| End { value: f(&e.value), said: e.said.clone(), text: e.text.clone(), tint: e.tint, details: f(&e.details), more: e.more.iter().map(|(k, v)| (*k, f(v))).collect() }).collect();
        Parts { kind: f(&self.kind), title: self.title.clone(), back: self.back, points: ends(&self.points), series: ends(&self.series), meets: self.meets.iter().map(|(p, s, n, d, t)| (*p, *s, *n, f(d), t.clone())).collect(), more: self.more.iter().map(|(k, v)| (*k, f(v))).collect() }
    }
}
/// The chart and what is reached through it.
#[derive(Clone)]
pub enum Plot { Chart(Rc<Board>), /** `Серии` (true) and `Точки`. */ Axis(Rc<Board>, bool), One(Rc<One>), /** `ЗначениеДиаграммы`: a point and a series. */ Meet(Rc<Board>, Rc<Obj>, Rc<Obj>), /** `ОбластьЗаголовка` and the like. */ Area(Rc<Board>, &'static str) }
impl PartialEq for Plot {
    fn eq(&self, o: &Plot) -> bool {
        match (self, o) { (Plot::Chart(a), Plot::Chart(b)) => Rc::ptr_eq(a, b), (Plot::Axis(a, x), Plot::Axis(b, y)) => Rc::ptr_eq(a, b) && x == y, (Plot::One(a), Plot::One(b)) => a.id == b.id, (Plot::Meet(_, a, b), Plot::Meet(_, x, y)) => Rc::ptr_eq(a, x) && Rc::ptr_eq(b, y), (Plot::Area(a, x), Plot::Area(b, y)) => Rc::ptr_eq(a, b) && x == y, _ => false }
    }
}
impl std::fmt::Debug for Plot { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.type_name()) } }

/// Properties that are kept and given back: what they change is not drawn.
const KEPT: &[(&str, &str)] = &[("автотранспонирование", "autotransposition"), ("обновление", "refreshenabled"), ("базовоезначение", "basevalue"), ("видподписей", "labeltype"), ("максимумсерий", "maxseries"), ("максимумсерийколичество", "maxseriescount"), ("максимумсерийпроцент", "maxseriespercent"), ("палитра", "palette"), ("цветфона", "backcolor"), ("окантовка", "outline"), ("рамка", "border"), ("прозрачныйфон", "transparentbackground"), ("ориентацияметок", "labelsorientation"), ("положениеподписейшкалызначений", "valuescalelabellocation")];
const AREA: &[(&str, &str)] = &[("текст", "text"), ("шрифт", "font"), ("цветтекста", "textcolor"), ("цветфона", "backcolor"), ("рамка", "border"), ("расположение", "placement"), ("прозрачныйфон", "transparent"), ("верх", "top"), ("лево", "left"), ("низ", "bottom"), ("право", "right"), ("формат", "format"), ("отображать", "show")];
const LOOK: &[(&str, &str)] = &[("цвет", "color"), ("линия", "line"), ("маркер", "marker"), ("индикатор", "indicator"), ("приоритетцвета", "colorpriority"), ("шрифт", "font")];
fn known(l: &[(&'static str, &'static str)], low: &str) -> Option<&'static str> { l.iter().find(|x| x.0 == low || x.1 == low).map(|x| x.0) }
fn area(low: &str) -> Option<&'static str> { known(&[("областьзаголовка", "titlearea"), ("областьлегенды", "legendarea"), ("областьпостроения", "plotarea")], low) }

thread_local!(static NEXT: Cell<u64> = const { Cell::new(1) });
fn next() -> u64 { NEXT.with(|n| { n.set(n.get() + 1); n.get() }) }
/// Another number after any chart has changed: a window looks at its own again then.
pub fn revision() -> u64 { NEXT.with(Cell::get) }

fn value(p: Plot) -> Value { Value::obj(Obj::Own(Own::Plot(p))) }
/// The value of a chart that a document holds.
pub(crate) fn chart_value(b: &Rc<Board>) -> Value { value(Plot::Chart(b.clone())) }
pub(crate) fn new() -> Value { chart_value(&Default::default()) }
impl Default for Board { fn default() -> Board { Board { kind: RefCell::new(Value::Sys("ТипДиаграммы".into(), "Гистограмма".into())), title: Default::default(), back: Default::default(), points: Default::default(), series: Default::default(), meets: Default::default(), more: Default::default() } } }
/// The chart that a value is.
pub fn board(v: &Value) -> Option<Rc<Board>> { match v { Value::Obj(o) => match &**o { Obj::Own(Own::Plot(Plot::Chart(b))) => Some(b.clone()), _ => None }, _ => None } }
fn one(o: &Rc<Obj>) -> &One { match &**o { Obj::Own(Own::Plot(Plot::One(x))) => x, _ => unreachable!("a point or a series") } }
fn table(v: &Value) -> Option<&Table> { match v { Value::Obj(o) => match &**o { Obj::Table(t) => Some(t), _ => None }, _ => None } }

impl Plot {
    pub fn type_name(&self) -> &'static str { match self { Plot::Chart(_) => "Диаграмма", Plot::Axis(_, true) => "КоллекцияСерийДиаграммы", Plot::Axis(..) => "КоллекцияТочекДиаграммы", Plot::One(x) => if x.series { "СерияДиаграммы" } else { "ТочкаДиаграммы" }, Plot::Meet(..) => "ЗначениеДиаграммы", Plot::Area(_, "областьзаголовка") => "ОбластьЗаголовкаДиаграммы", Plot::Area(_, "областьлегенды") => "ОбластьЛегендыДиаграммы", Plot::Area(..) => "ОбластьПостроенияДиаграммы" } }
}
impl Board {
    fn axis(&self, series: bool) -> &RefCell<Vec<Rc<Obj>>> { if series { &self.series } else { &self.points } }
    /// `said`: the text of the value.
    fn add(&self, series: bool, v: Value, said: String) -> Rc<Obj> {
        let x = Rc::new(Obj::Own(Own::Plot(Plot::One(Rc::new(One { id: next(), series, value: RefCell::new(v), said: RefCell::new(said), text: Default::default(), tint: Default::default(), details: RefCell::new(Value::Undefined), more: Default::default() })))));
        self.axis(series).borrow_mut().push(x.clone());
        x
    }
    fn drop_at(&self, series: bool, k: usize) {
        next();
        let x = self.axis(series).borrow_mut().remove(k);
        let id = one(&x).id;
        self.meets.borrow_mut().retain(|m, _| if series { m.1 != id } else { m.0 != id });
    }
    fn clear(&self, series: bool) { next(); self.axis(series).borrow_mut().clear(); self.meets.borrow_mut().clear() }
    fn set_count(&self, series: bool, n: usize) { while self.axis(series).borrow().len() > n { self.drop_at(series, n) } while self.axis(series).borrow().len() < n { let k = self.axis(series).borrow().len() + 1; let t = format!("{} {k}", if series { "Серия" } else { "Точка" }); self.add(series, Value::str(&t), t); } }
    /// A point or a series given as itself or as a number.
    fn at(&self, series: bool, v: &Value) -> Res<usize> {
        let a = self.axis(series).borrow();
        let k = match v { Value::Obj(o) => a.iter().position(|x| Rc::ptr_eq(x, o)), v => Some(idx(v)?) };
        k.filter(|k| *k < a.len()).ok_or_else(|| if series { "Серия не принадлежит диаграмме" } else { "Точка не принадлежит диаграмме" }.into())
    }
    fn meet(&self, p: &Rc<Obj>, s: &Rc<Obj>) -> Option<Meet> { self.meets.borrow().get(&(one(p).id, one(s).id)).cloned() }
    fn put(&self, p: &Rc<Obj>, s: &Rc<Obj>, f: impl FnOnce(&mut Meet)) { next(); f(self.meets.borrow_mut().entry((one(p).id, one(s).id)).or_insert(Meet { value: None, details: Value::Undefined, tip: String::new() })) }
    fn prop(&self, of: &'static str, name: &'static str) -> Option<Value> { self.more.borrow().get(&(of, name)).cloned() }
    fn yes(&self, name: &'static str) -> bool { self.prop("", name).is_none_or(|v| truth(&v).unwrap_or(true)) }
    pub fn titled(&self) -> bool { self.yes("отображатьзаголовок") }
    pub fn legend(&self) -> bool { self.yes("отображатьлегенду") && !matches!(self.prop("областьлегенды", "расположение"), Some(Value::Sys(_, v)) if &*v == "Нет") }
    pub fn is_empty(&self) -> bool { !self.meets.borrow().values().any(|m| m.value.is_some()) }
    /// What a module says of a number, for the pointer; empty: the usual words.
    pub fn tip(&self, point: usize, series: usize) -> String { let (p, s) = (self.points.borrow(), self.series.borrow()); p.get(point).zip(s.get(series)).and_then(|(p, s)| self.meet(p, s)).map(|m| m.tip).unwrap_or_default() }
    /// The colour behind the chart; nothing when it is clear.
    pub fn back(&self) -> Option<[u8; 3]> { self.back.get().filter(|_| !self.prop("", "прозрачныйфон").is_some_and(|v| truth(&v).unwrap_or(false))) }
    /// What a person opens at a number: its own details, those of the point, those of the series.
    pub fn details(&self, point: usize, series: usize) -> Option<Value> {
        let (p, s) = (self.points.borrow().get(point).cloned()?, self.series.borrow().get(series).cloned()?);
        let own = [self.meet(&p, &s).map_or(Value::Undefined, |m| m.details), one(&p).details.borrow().clone(), one(&s).details.borrow().clone()];
        own.into_iter().find(|d| !matches!(d, Value::Undefined))
    }
    /// The data as `chart.rs` draws them; the points stay in the order of the module.
    pub fn chart(&self) -> Chart {
        let key = |n: &str, k: usize| vec![(n.to_string(), Plain::Num(k.into()))];
        let (points, all) = (self.points.borrow(), self.series.borrow());
        let series = all.iter().enumerate().map(|(k, s)| Series { name: one(s).name(), values: points.iter().map(|p| self.meet(p, s).and_then(|m| m.value)).collect(), sum: 0, own: String::new(), key: key("s", k) }).collect();
        let kind = if let Value::Sys(_, k) = &*self.kind.borrow() { k.to_string() } else { String::new() };
        let mut c = Chart::new(&kind, if self.titled() { self.title.borrow().clone() } else { String::new() }, points.iter().map(|p| one(p).name()).collect(), series);
        (c.keys, c.still, c.legend) = ((0..points.len()).map(|k| key("p", k)).collect(), true, self.legend());
        // the parts of a circle are points when there is one series, else series
        c.tints = all.iter().chain(points.iter().filter(|_| c.form == Form::Pie && all.len() == 1)).filter_map(|x| Some((one(x).name(), one(x).tint.get()?))).collect();
        c
    }
    pub fn parts(&self) -> Parts<Value> {
        let ends = |series: bool| self.axis(series).borrow().iter().map(|x| { let x = one(x); End { value: x.value.borrow().clone(), said: x.said.borrow().clone(), text: x.text.borrow().clone(), tint: x.tint.get(), details: x.details.borrow().clone(), more: x.more.borrow().iter().map(|(k, v)| (*k, v.clone())).collect() } }).collect();
        let place = |series: bool| -> HashMap<u64, usize> { self.axis(series).borrow().iter().enumerate().map(|(k, x)| (one(x).id, k)).collect() };
        let (p, s) = (place(false), place(true));
        let meets = self.meets.borrow().iter().filter_map(|((a, b), m)| Some((*p.get(a)?, *s.get(b)?, m.value, m.details.clone(), m.tip.clone()))).collect();
        Parts { kind: self.kind.borrow().clone(), title: self.title.borrow().clone(), back: self.back.get(), points: ends(false), series: ends(true), meets, more: self.more.borrow().iter().map(|(k, v)| (*k, v.clone())).collect() }
    }
}
impl From<Parts<Value>> for Board {
    fn from(x: Parts<Value>) -> Board {
        let b = Board { kind: RefCell::new(x.kind), title: RefCell::new(x.title), back: Cell::new(x.back), more: RefCell::new(x.more.into_iter().collect()), ..Default::default() };
        for (series, l) in [(false, x.points), (true, x.series)] {
            for e in l {
                let o = b.add(series, e.value, e.said);
                let o = one(&o);
                (*o.text.borrow_mut(), *o.details.borrow_mut(), *o.more.borrow_mut()) = (e.text, e.details, e.more.into_iter().collect());
                o.tint.set(e.tint);
            }
        }
        for (p, s, value, details, tip) in x.meets {
            let (Some(p), Some(s)) = (b.points.borrow().get(p).cloned(), b.series.borrow().get(s).cloned()) else { continue };
            b.put(&p, &s, |m| *m = Meet { value, details, tip });
        }
        b
    }
}
impl One { fn name(&self) -> String { self.text.borrow().clone().unwrap_or_else(|| self.said.borrow().clone()) } }
/// The point and the series that a key of `Interp::plotted` is of.
pub fn place(k: &crate::report::Key) -> Option<(usize, usize)> { match &k[..] { [(_, Plain::Num(p)), (_, Plain::Num(s))] => Some((usize::try_from(*p).ok()?, usize::try_from(*s).ok()?)), _ => None } }

impl Interp {
    /// The chart that a field of a form shows.
    pub fn chart_in(&self, o: &Rc<Obj>, item: usize) -> Option<Rc<Board>> { let p = crate::form::form(o).items.borrow()[item].path.clone(); board(&self.path_value(o, &p).ok()?) }
    fn board_add(&self, b: &Board, series: bool, v: Value) -> Rc<Obj> { let t = self.text(&v).unwrap_or_default(); b.add(series, v, t) }
    /// The chart as `chart.rs` draws it.
    pub fn plotted(&self, b: &Board) -> Chart { b.chart() }
    /// Two clicks on a part of a chart: `Выбор`, then `ОбработкаРасшифровки`; without a handler a reference opens.
    pub fn open_part(&self, o: &Rc<Obj>, item: usize, point: usize, series: usize) -> Res<()> {
        let Some(b) = self.chart_in(o, item) else { return Ok(()) };
        let (Some(p), Some(s)) = (b.points.borrow().get(point).cloned(), b.series.borrow().get(series).cloned()) else { return Ok(()) };
        let me = || Interp::item_value(o, item);
        let v = value(Plot::Meet(b.clone(), p.clone(), s.clone()));
        if !matches!(self.fire(o, item, "selection", vec![me(), v, Value::Bool(true)])?[2], Value::Bool(true)) { return Ok(()) }
        let Some(d) = b.details(point, series) else { return Ok(()) };
        let a = self.fire(o, item, "detailprocessing", vec![me(), d.clone(), Value::Bool(true)])?;
        if matches!(a[2], Value::Bool(true)) && matches!(&d, Value::Ref(_, id) if *id != [0; 16]) { self.show_ref(&d)? }
        Ok(())
    }
    fn tone(&self, v: &Value) -> Option<[u8; 3]> { if let Value::Sys(_, t) = v { crate::sheet::color(&self.cfg, t) } else { None } }
    /// `ИсточникДанных`: the first column names the points, each of the others is a series; with `СерииВСтроках` it is turned.
    fn board_fill(&self, b: &Board) -> Res<()> {
        let Some(v) = b.prop("", "источникданных") else { return Ok(()) };
        let Some(t) = table(&v) else { return Err("ИсточникДанных: нужна таблица значений".into()) };
        let turned = b.prop("", "сериивстроках").is_some_and(|v| truth(&v).unwrap_or(false));
        for s in [true, false] { b.clear(s) }
        let heads: Vec<Rc<Obj>> = t.cols.borrow().iter().skip(1).map(|c| self.board_add(b, !turned, Value::str(&t.titles.borrow().get(&c.low).and_then(|x| x.0.clone()).unwrap_or_else(|| c.name.to_string())))).collect();
        for r in t.rows.borrow().iter() {
            let cells = crate::table::cells(r);
            let Some(name) = cells.first() else { continue };
            let me = self.board_add(b, turned, name.clone());
            for (h, v) in heads.iter().zip(&cells[1..]) { if let Value::Num(n) = v { let (p, s) = if turned { (h, &me) } else { (&me, h) }; b.put(p, s, |m| m.value = Some(*n)) } }
        }
        Ok(())
    }
    pub(crate) fn board_get(&self, p: &Plot, low: &str) -> Option<Value> {
        Some(match p {
            Plot::Chart(b) => match low {
                "типдиаграммы" | "charttype" => b.kind.borrow().clone(),
                "серии" | "series" => value(Plot::Axis(b.clone(), true)), "точки" | "points" => value(Plot::Axis(b.clone(), false)),
                "количествосерий" | "seriescount" => Value::int(b.series.borrow().len() as i64), "количествоточек" | "pointscount" => Value::int(b.points.borrow().len() as i64),
                "отображатьзаголовок" | "showtitle" => Value::Bool(b.titled()), "отображатьлегенду" | "showlegend" => Value::Bool(b.yes("отображатьлегенду")),
                "источникданных" | "datasource" => b.prop("", "источникданных").unwrap_or(Value::Undefined), "сериивстроках" | "seriesinrows" => b.prop("", "сериивстроках").unwrap_or(Value::Bool(false)),
                _ => if let Some(a) = area(low) { value(Plot::Area(b.clone(), a)) } else { let n = known(KEPT, low)?; b.prop("", n).unwrap_or(match n { "обновление" => Value::Bool(true), "автотранспонирование" | "прозрачныйфон" => Value::Bool(false), "базовоезначение" => Value::int(0), _ => Value::Undefined }) },
            },
            Plot::Axis(..) => return None,
            Plot::One(x) => match low {
                "текст" | "text" => Value::str(&x.name()), "значение" | "value" => x.value.borrow().clone(), "расшифровка" | "details" => x.details.borrow().clone(),
                _ => { let n = known(LOOK, low)?; x.more.borrow().get(n).cloned().unwrap_or(Value::Undefined) }
            },
            Plot::Meet(b, p, s) => { let m = b.meet(p, s); match low {
                "значение" | "value" => m.and_then(|m| m.value).map_or(Value::Undefined, Value::Num), "расшифровка" | "details" => m.map_or(Value::Undefined, |m| m.details), "подсказка" | "tooltip" => Value::str(&m.map(|m| m.tip).unwrap_or_default()),
                "точка" | "point" => Value::Obj(p.clone()), "серия" | "series" => Value::Obj(s.clone()), _ => return None,
            } }
            Plot::Area(b, a) => { let n = known(AREA, low)?; if (*a, n) == ("областьзаголовка", "текст") { Value::str(&b.title.borrow()) } else { b.prop(a, n).unwrap_or(Value::Undefined) } }
        })
    }
    pub(crate) fn board_set(&self, p: &Plot, low: &str, x: Value) -> Res<()> {
        const NONE: &str = "Поле объекта недоступно для записи";
        next();
        match p {
            Plot::Chart(b) => match low {
                "типдиаграммы" | "charttype" => if matches!(&x, Value::Sys(k, _) if &**k == "ТипДиаграммы") { *b.kind.borrow_mut() = x } else { return Err("Нужен ТипДиаграммы".into()) },
                "количествосерий" | "seriescount" => b.set_count(true, idx(&x)?), "количествоточек" | "pointscount" => b.set_count(false, idx(&x)?),
                "отображатьзаголовок" | "showtitle" | "отображатьлегенду" | "showlegend" => { let n = if matches!(low, "отображатьзаголовок" | "showtitle") { "отображатьзаголовок" } else { "отображатьлегенду" }; b.more.borrow_mut().insert(("", n), Value::Bool(truth(&x)?)); }
                "источникданных" | "datasource" => { if table(&x).is_none() { return Err("ИсточникДанных: нужна таблица значений".into()) } b.more.borrow_mut().insert(("", "источникданных"), x); self.board_fill(b)? }
                "сериивстроках" | "seriesinrows" => { b.more.borrow_mut().insert(("", "сериивстроках"), Value::Bool(truth(&x)?)); self.board_fill(b)? }
                _ => { let n = known(KEPT, low).ok_or(NONE)?; if n == "цветфона" { b.back.set(self.tone(&x)) } b.more.borrow_mut().insert(("", n), x); }
            },
            Plot::Axis(..) => return Err(NONE.into()),
            Plot::One(o) => match low {
                "текст" | "text" => *o.text.borrow_mut() = Some(self.text(&x)?), "значение" | "value" => { *o.said.borrow_mut() = self.text(&x).unwrap_or_default(); *o.value.borrow_mut() = x } "расшифровка" | "details" => *o.details.borrow_mut() = x,
                _ => { let n = known(LOOK, low).ok_or(NONE)?; if n == "цвет" { o.tint.set(self.tone(&x)) } o.more.borrow_mut().insert(n, x); }
            },
            Plot::Meet(b, p, s) => match low {
                "значение" | "value" => { let n = number(&x)?; b.put(p, s, |m| m.value = n) }
                "расшифровка" | "details" => b.put(p, s, |m| m.details = x), "подсказка" | "tooltip" => { let t = self.text(&x)?; b.put(p, s, |m| m.tip = t) } _ => return Err(NONE.into()),
            },
            Plot::Area(b, a) => { let n = known(AREA, low).ok_or(NONE)?; if (*a, n) == ("областьзаголовка", "текст") { *b.title.borrow_mut() = self.text(&x)? } else { b.more.borrow_mut().insert((a, n), x); } }
        }
        Ok(())
    }
    pub(crate) fn board_nth(&self, p: &Plot, k: usize) -> Option<Value> { if let Plot::Axis(b, s) = p { b.axis(*s).borrow().get(k).cloned().map(Value::Obj) } else { None } }
    pub(crate) fn board_call(&self, p: &Plot, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let find = |b: &Board, s: bool, v: &Value| b.axis(s).borrow().iter().find(|x| one(x).value.borrow().eq(v)).cloned();
        Ok(Some(match p {
            Plot::Chart(b) => match low {
                "установитьточку" | "setpoint" | "установитьсерию" | "setseries" => { let (s, v) = (matches!(low, "установитьсерию" | "setseries"), need(a, 0)?); let x = find(b, s, v); Value::Obj(x.unwrap_or_else(|| self.board_add(b, s, v.clone()))) }
                "установитьзначение" | "setvalue" => {
                    let (p, s) = (b.at(false, need(a, 0)?)?, b.at(true, need(a, 1)?)?);
                    let (p, s) = (b.points.borrow()[p].clone(), b.series.borrow()[s].clone());
                    let (n, tip) = (number(need(a, 2)?)?, given(a, 4).map(|t| self.text(t)).transpose()?);
                    b.put(&p, &s, |m| { m.value = n; if let Some(d) = given(a, 3) { m.details = d.clone() } if let Some(t) = tip { m.tip = t } });
                    Value::Undefined
                }
                "получитьзначение" | "getvalue" => { let (p, s) = (b.at(false, need(a, 0)?)?, b.at(true, need(a, 1)?)?); value(Plot::Meet(b.clone(), b.points.borrow()[p].clone(), b.series.borrow()[s].clone())) }
                "очистить" | "clear" => { for s in [true, false] { b.clear(s) } Value::Undefined }
                _ => return Ok(None),
            },
            Plot::Axis(b, s) => match low {
                "добавить" | "add" => Value::Obj(self.board_add(b, *s, given(a, 0).cloned().unwrap_or(Value::Undefined))),
                "количество" | "count" => Value::int(b.axis(*s).borrow().len() as i64),
                "найти" | "find" => find(b, *s, need(a, 0)?).map_or(Value::Undefined, Value::Obj),
                "индекс" | "indexof" => { let v = need(a, 0)?; Value::int(b.axis(*s).borrow().iter().position(|x| matches!(v, Value::Obj(o) if Rc::ptr_eq(o, x))).map_or(-1, |k| k as i64)) }
                "получить" | "get" => { let k = b.at(*s, need(a, 0)?)?; Value::Obj(b.axis(*s).borrow()[k].clone()) }
                "удалить" | "delete" => { let k = b.at(*s, need(a, 0)?)?; b.drop_at(*s, k); Value::Undefined }
                "очистить" | "clear" => { b.clear(*s); Value::Undefined }
                _ => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }
}
/// Nothing is a hole in the chart, not a zero.
fn number(v: &Value) -> Res<Option<Decimal>> { if matches!(v, Value::Undefined | Value::Null) { Ok(None) } else { num(v).map(Some) } }
