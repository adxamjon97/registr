//! `ДиаграммаГанта` on a spreadsheet document: points down, time across, intervals as bars. It is read from a template, changed by a module, and drawn as the shapes of `chart.rs`, so the window, paper and files show it as they show other charts.
//! Everything that a module holds (a point, a series, an interval) is a place in the chart, `What`; the data are plain, so a document may go to another thread.
use crate::chart::{Anchor, Shape, PRINT};
use crate::extra::{made, value, Extra};
use crate::face::face;
use crate::interp::{idx, secs, truth, Interp, Res};
use crate::jobs::{given, need, Cargo};
use crate::meta::{child, txt, Config, N};
use crate::objects::Obj;
use crate::sheet::{color, color_value, font_of, font_value, Font};
use crate::value::{date_add, make_date, split_date, Value, DAY};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// `parent`: the number of the point it lies under, 0: none. `named`: a module has given the text itself.
#[derive(Clone, Debug)]
struct Point { id: u32, parent: u32, text: String, named: bool, color: Option<[u8; 3]>, font: Option<Font>, folded: bool }
/// An interval of a value; one of the background has no point.
#[derive(Clone, Debug)]
struct Span { id: u32, point: u32, series: u32, from: i64, to: i64, color: Option<[u8; 3]>, text: String }
/// `ЭлементШкалыВремени`. `line`: a value of `ТипЛинииДиаграммы`, `day`: of `ФорматДняШкалыВремени`.
#[derive(Clone, Debug)]
struct Level { id: u32, unit: usize, every: i64, show: bool, line: String, day: String }
/// Numbers of points, series, intervals and levels are never given twice and go up.
#[derive(Clone, Debug)]
struct Data { next: u32, title: String, points: Vec<Point>, series: Vec<Point>, spans: Vec<Span>, back: Vec<Span>, levels: Vec<Level>, full: (i64, i64) }
impl Default for Data { fn default() -> Data { Data { next: 10, title: String::new(), points: vec![], series: vec![], spans: vec![], back: vec![], levels: vec![], full: (0, 0) } } }
/// Properties of a part of the chart by its number that are kept as values.
type More = HashMap<(u32, &'static str), Value>;
/// Numbers of the parts every chart has.
const CHART: u32 = 0;
const LEGEND: u32 = 1;
const TITLE: u32 = 2;
const PLOT: u32 = 3;
const SCALE: u32 = 4;
/// `made`: what is given to a module, so the same point is the same value.
#[derive(Default)]
pub struct Live { data: RefCell<Data>, more: RefCell<More>, made: RefCell<HashMap<What, Weak<Obj>>> }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum What { Chart, Points, Series, Point(u32), One(u32), /** `ЗначениеДиаграммыГанта`: the intervals of a point and a series. */ Meet(u32, u32), Span(u32), Backs, Back(u32), Area(u32), Levels, Level(u32) }
struct Held { g: Rc<Live>, what: What }

/// The chart of a drawing. A copy of a document has a chart of its own.
pub struct Gantt(Rc<Live>);
impl Default for Gantt { fn default() -> Gantt { Gantt(Default::default()) } }
impl Clone for Gantt { fn clone(&self) -> Gantt { Gantt(Rc::new(Live { data: self.0.data.clone(), more: self.0.more.clone(), made: Default::default() })) } }
impl std::fmt::Debug for Gantt { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { self.0.data.borrow().fmt(f) } }
/// The same for another thread.
#[derive(Clone, Debug)]
pub struct Packed { data: Data, more: Vec<((u32, &'static str), Cargo)> }
impl Packed { pub fn gantt(&self) -> Gantt { Gantt(Rc::new(Live { data: RefCell::new(self.data.clone()), more: RefCell::new(self.more.iter().map(|(k, v)| (*k, v.value())).collect()), made: Default::default() })) } }
/// What lies under the pointer. `fold`: a point whose children may be hidden or shown.
#[derive(Clone, Default, Debug)]
pub struct Hit { pub tip: String, pub fold: Option<u32>, pub details: Option<Value> }

type Names = &'static [(&'static str, &'static str)];
const KEPT: Names = &[
    ("обновление", "refreshenabled"), ("автоопределениеполногоинтервала", "autodetectwholeinterval"), ("отображениеинтервала", "intervaldrawtype"), ("растягиваниеповертикали", "verticalstretch"), ("вертикальнаяпрокрутка", "verticalscroll"), ("отображатьзаголовок", "showtitle"), ("отображатьлегенду", "showlegend"), ("отображатьпустыезначения", "showemptyvalues"),
    ("отображениетекстазначения", "valuetextrepresentation"), ("поддержкамасштаба", "scalekeeping"), ("единицапериодическоговарианта", "periodicvariantunit"), ("кратностьпериодическоговарианта", "periodicvariantrepetition"), ("цветлинийсвязей", "linkcolor"), ("линиисвязей", "linkline"), ("палитра", "palette"), ("цветфона", "backcolor"), ("рамка", "border"), ("цветрамки", "bordercolor"), ("прозрачныйфон", "transparentbackground"), ("цветтекста", "textcolor"), ("шрифт", "font"), ("подсказка", "tooltip"),
];
const AREA: Names = &[("текст", "text"), ("шрифт", "font"), ("цветтекста", "textcolor"), ("цветфона", "backcolor"), ("рамка", "border"), ("цветрамки", "bordercolor"), ("расположение", "placement"), ("положение", "position"), ("прозрачныйфон", "transparentbackground"), ("верх", "top"), ("лево", "left"), ("низ", "bottom"), ("право", "right")];
const LOOK: Names = &[("цветтекста", "textcolor"), ("цветфона", "backcolor"), ("картинка", "picture"), ("подсказка", "tooltip"), ("рамка", "border"), ("цветрамки", "bordercolor"), ("дополнительныйцвет", "additionalcolor"), ("цветлинийделений", "scalelinescolor"), ("формат", "format"), ("отображатьпериодическиеметки", "showperiodicallabels"), ("приоритетцвета", "colorpriority"), ("значение", "value")];
fn known(l: Names, low: &str) -> Option<&'static str> { l.iter().find(|x| x.0 == low || x.1 == low).map(|x| x.0) }
/// `ТипЕдиницыШкалыВремени`: the value, its name in a template and how long it is.
const UNITS: [(&str, &str, i64); 7] = [("Минута", "Minute", 60), ("Час", "Hour", 3600), ("День", "Day", DAY), ("Неделя", "Week", 7 * DAY), ("Месяц", "Month", 30 * DAY), ("Квартал", "Quarter", 91 * DAY), ("Год", "Year", 365 * DAY)];
fn sys(k: &str, v: &str) -> Value { Value::Sys(k.into(), v.into()) }
fn date(v: &Value) -> Res<i64> { if let Value::Date(d) = v { Ok(*d) } else { Err("Нужна дата".into()) } }
fn word(v: &Value) -> &str { if let Value::Sys(_, v) = v { v } else { "" } }
/// An object of the language for a place in the chart.
fn give(g: &Rc<Live>, what: What) -> Value {
    if let Some(o) = g.made.borrow().get(&what).and_then(Weak::upgrade) { return Value::Obj(o) }
    let o = made(Held { g: g.clone(), what });
    // intervals are many, and nobody looks for them
    if !matches!(what, What::Span(_) | What::Back(_)) { g.made.borrow_mut().insert(what, Rc::downgrade(&o)); }
    Value::Obj(o)
}
pub(crate) fn new(_: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> { Ok(matches!(low, "диаграммаганта" | "ganttchart").then(|| value(Held { g: Default::default(), what: What::Chart }))) }

// ---- a template

/// The element `object` of a drawing `GanttChart`.
pub(crate) fn read(cfg: &Config, n: N) -> Gantt {
    let g = Live::default();
    let date = |t: &str| { let v: Vec<i64> = txt(n, t).split(['-', 'T', ':']).filter_map(|x| x.parse().ok()).collect(); if let [y, m, d, h, mi, s] = v[..] { make_date(y, m, d, h, mi, s) } else { 0 } };
    fn kids<'a, 'b>(n: N<'a, 'b>, t: &'static str) -> impl Iterator<Item = N<'a, 'b>> { n.children().filter(move |c| c.tag_name().name() == t) }
    {
        let (mut d, mut more) = (g.data.borrow_mut(), g.more.borrow_mut());
        d.full = (date("fullIntervalBegin"), date("fullIntervalEnd"));
        // the root of points and of series is written as a point of number 0
        for (t, series) in [("points", false), ("series", true)] {
            let Some(l) = child(n, t) else { continue };
            let mut ids: HashMap<String, u32> = HashMap::new();
            for x in kids(l, "value") {
                let (key, text) = (txt(x, "key"), child(x, "title").map(|t| cfg.say(t)).unwrap_or_default());
                if matches!(key.as_str(), "" | "0") || text.is_empty() { continue }
                let id = d.id();
                let p = Point { id, parent: ids.get(&txt(x, "parentKey")).copied().unwrap_or(0), text: text.clone(), named: false, color: None, font: None, folded: false };
                ids.insert(key, id);
                more.insert((id, "значение"), Value::str(&text));
                if series { d.series.push(p) } else { d.points.push(p) }
            }
        }
        let scale = child(n, "timeScale");
        for x in scale.iter().flat_map(|s| kids(*s, "level")) {
            let line = child(x, "line").map(|l| txt(l, "style")).unwrap_or_default();
            let id = d.id();
            d.levels.push(Level {
                id, unit: UNITS.iter().position(|u| u.1 == txt(x, "measure")).unwrap_or(2), every: txt(x, "interval").parse().unwrap_or(1).max(1), show: txt(x, "show") != "false",
                line: match line.as_str() { "Dotted" => "Точечная", "Dashed" => "Пунктир", "DashDotted" => "ПунктирТочка", "DashDottedDotted" => "ПунктирТочкаТочка", "None" => "Нет", _ => "Сплошная" }.into(),
                day: match txt(x, "dayFormatRule").as_str() { "WeekDay" => "ДеньНедели", "MonthDay" => "ДеньМесяца", _ => "ДеньМесяцаДеньНедели" }.into(),
            });
            more.insert((id, "отображатьпериодическиеметки"), Value::Bool(txt(x, "showPereodicalLabels") != "false"));
        }
        more.insert((SCALE, "положение"), sys("ПоложениеШкалыВремени", if scale.is_some_and(|s| txt(s, "placement") == "Bottom") { "Низ" } else { "Верх" }));
        more.insert((CHART, "автоопределениеполногоинтервала"), Value::Bool(txt(n, "autoFullInterval") != "false"));
        more.insert((CHART, "отображениеинтервала"), sys("ОтображениеИнтервалаДиаграммыГанта", if txt(n, "intervalDrawType") == "Gradient" { "Градиентный" } else { "Плоский" }));
        more.insert((CHART, "растягиваниеповертикали"), sys("РастягиваниеПоВертикалиДиаграммыГанта", match txt(n, "verticalStretch").as_str() { "StretchRows" => "РастягиватьСтроки", "StretchRowsAndData" => "РастягиватьСтрокиИДанные", _ => "НеРастягивать" }));
        more.insert((CHART, "вертикальнаяпрокрутка"), Value::Bool(txt(n, "verticalScrollEnable") == "true"));
        if let Some(c) = child(n, "chart") {
            d.title = child(c, "title").map(|t| cfg.say(t)).unwrap_or_default();
            more.insert((CHART, "отображатьзаголовок"), Value::Bool(txt(c, "isShowTitle") != "false"));
            more.insert((CHART, "отображатьлегенду"), Value::Bool(txt(c, "isShowLegend") != "false"));
            for (id, k, t) in [(CHART, "цветфона", "bkgColor"), (PLOT, "цветфона", "chColor"), (LEGEND, "цветтекста", "legTxtColor"), (TITLE, "цветтекста", "ttlTxtColor")] { if let Some(x) = color(cfg, &txt(c, t)) { more.insert((id, k), color_value(x)); } }
        }
    }
    Gantt(Rc::new(g))
}

// ---- the data

impl Data {
    fn id(&mut self) -> u32 { self.next += 1; self.next }
    fn ends(&mut self, series: bool) -> &mut Vec<Point> { if series { &mut self.series } else { &mut self.points } }
    fn end(&mut self, id: u32) -> Option<&mut Point> { self.points.iter_mut().chain(&mut self.series).find(|p| p.id == id) }
    /// The numbers go up, so an interval is found at once.
    fn span(&mut self, id: u32) -> Option<&mut Span> { for l in [&mut self.spans, &mut self.back] { if let Ok(k) = l.binary_search_by_key(&id, |s| s.id) { return l.get_mut(k) } } None }
    /// A point goes away with everything under it.
    fn drop_end(&mut self, series: bool, id: u32) {
        let mut gone = vec![id];
        while let Some(id) = gone.pop() {
            self.ends(series).retain(|p| p.id != id);
            gone.extend(self.ends(series).iter().filter(|p| p.parent == id).map(|p| p.id));
            self.spans.retain(|s| if series { s.series } else { s.point } != id);
        }
    }
    /// Points in the order they are drawn, with their depth; those under a folded one are not here.
    fn rows(&self) -> Vec<(usize, usize)> {
        let mut kids: HashMap<u32, Vec<usize>> = HashMap::new();
        for (k, p) in self.points.iter().enumerate() { kids.entry(p.parent).or_default().push(k) }
        let mut stack: Vec<(usize, usize)> = kids.get(&0).into_iter().flatten().rev().map(|k| (*k, 0)).collect();
        let mut out = vec![];
        while let Some((k, deep)) = stack.pop() {
            out.push((k, deep));
            if !self.points[k].folded { stack.extend(kids.get(&self.points[k].id).into_iter().flatten().rev().map(|k| (*k, deep + 1))) }
        }
        out
    }
}
impl Live {
    fn flag(&self, name: &'static str, usual: bool) -> bool { self.more.borrow().get(&(CHART, name)).and_then(|v| truth(v).ok()).unwrap_or(usual) }
    fn said(&self, id: u32, name: &'static str) -> String { self.more.borrow().get(&(id, name)).map_or(String::new(), |v| word(v).into()) }
    /// The time that is drawn.
    fn whole(&self) -> (i64, i64) {
        let d = self.data.borrow();
        let mut w = d.full;
        if self.flag("автоопределениеполногоинтервала", true) { if let (Some(a), Some(b)) = (d.spans.iter().map(|s| s.from).min(), d.spans.iter().map(|s| s.to).max()) { w = (a, b) } }
        (w.0, w.1.max(w.0 + 1))
    }
}

// ---- the drawing

/// The beginning of the unit `t` is in, when `every` of them go together.
fn floor(unit: usize, every: i64, t: i64) -> i64 {
    let by = |n: i64| t.div_euclid(n * every) * n * every;
    let months = |n: i64| { let (y, m, ..) = split_date(t); let k = (y * 12 + m - 1).div_euclid(n * every) * n * every; make_date(k.div_euclid(12), k.rem_euclid(12) + 1, 1, 0, 0, 0) };
    match unit { 0..=3 => by(UNITS[unit].2), 4 => months(1), 5 => months(3), _ => months(12) }
}
fn after(unit: usize, every: i64, t: i64) -> i64 { date_add(t, &UNITS[unit].0.to_lowercase(), every).unwrap_or(t + 1) }
fn label(l: &Level, t: i64) -> String {
    let (y, m, d, h, mi, _) = split_date(t);
    let lang = crate::tr::lang();
    let day = || format!("{d} {}", lang.of_month[m as usize - 1].chars().take(3).collect::<String>());
    match l.unit {
        0 | 1 => format!("{h:02}:{mi:02}"),
        2 => { let week = lang.short_days[t.div_euclid(DAY).rem_euclid(7) as usize]; match l.day.as_str() { "ДеньНедели" => week.into(), "ДеньМесяца" => day(), _ => format!("{week}, {}", day()) } }
        3 => day(), 4 => format!("{} {y}", lang.months[m as usize - 1]), 5 => format!("{} {y}", ["I", "II", "III", "IV"][(m as usize - 1) / 3]), _ => y.to_string(),
    }
}
#[derive(Clone, Copy)]
enum Spot { Fold(u32), Point(u32), Span(u32) }
const SMALL: f32 = 12.0;
/// The height of a level of the scale, of a row that is not stretched, and of the lowest one that can be read.
const HEAD: f32 = 18.0;
const ROW: f32 = 24.0;
const LOW: f32 = 14.0;
fn wide(t: &str, bold: bool) -> f32 { face(bold).width(t) * SMALL }
fn cut(t: &str, bold: bool, room: f32) -> String {
    let t = t.lines().next().unwrap_or("");
    if wide(t, bold) <= room { return t.into() }
    let mut s: Vec<char> = t.chars().collect();
    while s.len() > 1 && wide(&(s.iter().collect::<String>() + "…"), bold) > room { s.pop(); }
    s.into_iter().collect::<String>().trim_end().to_string() + "…"
}
impl Gantt {
    pub fn pack(&self) -> Packed { Packed { data: self.0.data.borrow().clone(), more: self.0.more.borrow().iter().filter_map(|(k, v)| Some((*k, Cargo::of(v).ok()?))).collect() } }
    /// `Рисунок.Объект`: the chart itself, not a copy.
    pub(crate) fn value(&self) -> Value { give(&self.0, What::Chart) }
    /// The title for those who do not see the drawing.
    pub fn title(&self) -> String { self.0.data.borrow().title.clone() }
    /// Shapes in a place of this size.
    pub fn draw(&self, w: f32, h: f32) -> Vec<Shape> { self.place(w, h).0 }
    /// Shows what a folded point hides, or hides it.
    pub fn fold(&self, id: u32) { if let Some(p) = self.0.data.borrow_mut().end(id) { p.folded = !p.folded } }
    /// What is at this place of a drawing of this size.
    pub fn at(&self, w: f32, h: f32, x: f32, y: f32) -> Hit {
        // what is drawn last lies above
        let Some(s) = self.place(w, h).1.into_iter().rev().find(|(q, _)| x >= q[0] && x < q[0] + q[2] && y >= q[1] && y < q[1] + q[3]).map(|x| x.1) else { return Hit::default() };
        let details = |id: u32| self.0.more.borrow().get(&(id, "расшифровка")).cloned().filter(|v| !matches!(v, Value::Undefined));
        let mut d = self.0.data.borrow_mut();
        match s {
            Spot::Fold(id) => Hit { fold: Some(id), ..Default::default() },
            Spot::Point(id) => Hit { tip: d.end(id).map(|p| p.text.clone()).unwrap_or_default(), details: details(id), ..Default::default() },
            Spot::Span(id) => { let s = d.span(id).cloned(); Hit { details: details(id).or_else(|| details(s.as_ref()?.point)), tip: s.map(|s| tip(&d, &s)).unwrap_or_default(), ..Default::default() } }
        }
    }
    fn place(&self, w: f32, h: f32) -> (Vec<Shape>, Vec<([f32; 4], Spot)>) {
        let g = &self.0;
        let (from, to) = g.whole();
        let d = g.data.borrow();
        let (mut out, mut spots) = (vec![], vec![]);
        let rect = |x: f32, y: f32, w: f32, h: f32, fill: [u8; 3], r: f32, tip: String| Shape::Rect { x, y, w, h, fill, round: [r; 4], tip };
        let line = |a: (f32, f32), b: (f32, f32), color: [u8; 3]| Shape::Line { points: vec![a, b], color, width: 1.0 };
        let text = |x: f32, y: f32, text: String, bold: bool, color: [u8; 3]| Shape::Text { x, y, text, size: SMALL, bold, anchor: Anchor::Start, color };
        out.push(rect(0.0, 0.0, w, h, PRINT.paper, 0.0, String::new()));
        let mut top = 4.0;
        if g.flag("отображатьзаголовок", true) && !d.title.is_empty() { out.push(text(0.0, top + 13.0, cut(&d.title, true, w), true, PRINT.ink)); top += 24.0 }
        let tint = |id: u32| { let k = d.series.iter().position(|s| s.id == id).unwrap_or(0); d.series.get(k).and_then(|s| s.color).unwrap_or(PRINT.series[k % PRINT.series.len()]) };
        if d.series.len() > 1 && g.flag("отображатьлегенду", true) && g.said(LEGEND, "расположение") != "Нет" {
            let mut x = 0.0;
            for s in &d.series {
                let t = cut(&s.text, false, w - 20.0);
                let room = wide(&t, false) + 16.0;
                if x > 0.0 && x + room > w { x = 0.0; top += 18.0 }
                out.push(rect(x, top + 2.0, 10.0, 10.0, tint(s.id), 3.0, String::new()));
                out.push(text(x + 16.0, top + 11.5, t, false, PRINT.ink));
                x += room + 16.0;
            }
            top += 22.0;
        }
        // the names of the points take what they need, but not more than a third
        let rows = d.rows();
        let parents: std::collections::HashSet<u32> = d.points.iter().map(|p| p.parent).collect();
        let nested = rows.iter().any(|r| parents.contains(&d.points[r.0].id));
        let shift = |deep: usize| 4.0 + deep as f32 * 14.0 + if nested { 14.0 } else { 0.0 };
        let bold = |p: &Point| p.font.as_ref().is_some_and(|f| f.bold);
        let left = (rows.iter().map(|(k, deep)| { let p = &d.points[*k]; shift(*deep) + wide(p.text.lines().next().unwrap_or(""), bold(p)) }).fold(0.0, f32::max) + 10.0).min(w * 0.35).round();
        let levels: Vec<&Level> = d.levels.iter().filter(|l| l.show).collect();
        let below = g.said(SCALE, "положение") == "Низ";
        let scale = levels.len() as f32 * HEAD;
        let (y0, y1) = if below { (top, (h - scale - 1.0).max(top + 1.0)) } else { (top + scale, (h - 1.0).max(top + scale + 1.0)) };
        let field = (w - left - 1.0).max(1.0);
        let x_of = |t: i64| left + field * ((t.clamp(from, to) - from) as f64 / (to - from) as f64) as f32;

        for s in d.back.iter().filter(|s| s.to > from && s.from < to) { out.push(rect(x_of(s.from), y0, (x_of(s.to) - x_of(s.from)).max(1.0), y1 - y0, s.color.unwrap_or(PRINT.grid), 0.0, s.text.clone())) }
        for (k, l) in levels.iter().enumerate() {
            let y = if below { y1 } else { top } + k as f32 * HEAD;
            // names that do not fit are passed over: each second hour, each third one
            let one = |by: i64| field * (UNITS[l.unit].2 * l.every * by) as f32 / (to - from) as f32;
            let need = wide(&label(l, from), false).max(wide(&label(l, to), false)) + 10.0;
            let steps: &[i64] = match l.unit { 0 => &[1, 2, 5, 10, 15, 30, 60, 120, 360, 720, 1440], 1 => &[1, 2, 3, 4, 6, 12, 24, 48, 168], 2 => &[1, 2, 7, 14, 28, 56, 112, 364], 4 => &[1, 3, 6, 12, 24, 60], 5 => &[1, 2, 4, 8, 20], _ => &[1, 2, 5, 10, 20, 50] };
            let by = steps.iter().copied().find(|s| one(*s) >= need || levels.len() > 1 && one(*s) >= field);
            let grid = if one(1) >= 6.0 { Some(1) } else { by };
            if let Some(by) = grid.filter(|_| l.line != "Нет") {
                let mut t = floor(l.unit, l.every * by, from);
                while t < to { if t > from { let x = x_of(t).round() + 0.5; out.push(line((x, y0.min(y)), (x, y1.max(y + HEAD)), if l.line == "Сплошная" { PRINT.axis } else { PRINT.grid })) } t = after(l.unit, l.every * by, t) }
            }
            if let Some(by) = by {
                let mut t = floor(l.unit, l.every * by, from);
                while t < to {
                    let next = after(l.unit, l.every * by, t);
                    let (x, s) = (x_of(t), label(l, t));
                    if wide(&s, false) + 4.0 <= x_of(next) - x { out.push(text(x + 4.0, y + 13.0, s, false, PRINT.soft)) }
                    t = next;
                }
            }
        }

        let n = rows.len().max(1) as f32;
        let stretch = g.said(CHART, "растягиваниеповертикали");
        let row = if stretch.starts_with("Растягивать") { (y1 - y0) / n } else { ((y1 - y0) / n).min(ROW) }.max(LOW);
        // rows that have no room are counted, not lost in silence
        let fit = if row * n <= y1 - y0 + 0.5 { rows.len() } else { (((y1 - y0) / row) as usize).saturating_sub(1) };
        let bar = if stretch == "РастягиватьСтроки" { (ROW * 0.6).min(row * 0.7) } else { row * 0.6 };
        let mut spans: HashMap<u32, Vec<&Span>> = HashMap::new();
        for s in d.spans.iter().filter(|s| s.to >= from && s.from <= to) { spans.entry(s.point).or_default().push(s) }
        for (k, (p, deep)) in rows.iter().take(fit).enumerate() {
            let (p, y) = (&d.points[*p], y0 + k as f32 * row);
            let mid = y + row / 2.0;
            spots.push(([0.0, y, left, row], Spot::Point(p.id)));
            if parents.contains(&p.id) {
                let (x, y) = (shift(*deep) - 8.0, mid);
                out.push(Shape::Line { points: if p.folded { vec![(x - 2.0, y - 4.0), (x + 2.0, y), (x - 2.0, y + 4.0)] } else { vec![(x - 4.0, y - 2.0), (x, y + 2.0), (x + 4.0, y - 2.0)] }, color: PRINT.soft, width: 1.5 });
                spots.push(([x - 9.0, y - 9.0, 18.0, 18.0], Spot::Fold(p.id)));
            }
            out.push(text(shift(*deep), mid + 4.0, cut(&p.text, bold(p), left - shift(*deep) - 6.0), bold(p), p.color.unwrap_or(PRINT.ink)));
            out.push(line((0.0, (y + row).round() - 0.5), (w, (y + row).round() - 0.5), PRINT.grid));
            for s in spans.get(&p.id).into_iter().flatten() {
                let (a, b) = (x_of(s.from), x_of(s.to));
                let long = (b - a).max(2.0);
                let q = [a.min(w - long), mid - bar / 2.0, long, bar];
                out.push(rect(q[0], q[1], q[2], q[3], s.color.unwrap_or_else(|| tint(s.series)), 3.0f32.min(long / 2.0), tip(&d, s)));
                spots.push((q, Spot::Span(s.id)));
            }
        }
        if fit < rows.len() { out.push(text(4.0, y0 + fit as f32 * row + 11.0, t!("Ещё строк: {n}", n = rows.len() - fit), false, PRINT.soft)) }
        out.push(line((left + 0.5, if below { y0 } else { top }), (left + 0.5, if below { h } else { y1 }), PRINT.axis));
        let edge = if below { y1 } else { y0 }.round() - 0.5;
        if !levels.is_empty() { out.push(line((0.0, edge), (w, edge), PRINT.axis)) }
        (out, spots)
    }
}
/// What is said of an interval: the words of the module, or its point and times.
fn tip(d: &Data, s: &Span) -> String {
    if !s.text.is_empty() { return s.text.clone() }
    let at = |t: i64| { let (_, _, _, h, m, sec) = split_date(t); format!("{} {h:02}:{m:02}:{sec:02}", crate::tr::lang().day(t)) };
    format!("{}: {} – {}", d.points.iter().find(|p| p.id == s.point).map_or("", |p| &p.text), at(s.from), at(s.to))
}

// ---- the language

const GONE: &str = "Элемент удалён из диаграммы";
impl Held {
    fn list(&self) -> Option<Vec<What>> {
        let d = self.g.data.borrow();
        Some(match self.what {
            What::Points => d.points.iter().filter(|p| p.parent == 0).map(|p| What::Point(p.id)).collect(), What::Series => d.series.iter().filter(|p| p.parent == 0).map(|p| What::One(p.id)).collect(),
            What::Meet(p, s) => d.spans.iter().filter(|x| (x.point, x.series) == (p, s)).map(|x| What::Span(x.id)).collect(),
            What::Backs => d.back.iter().map(|x| What::Back(x.id)).collect(), What::Levels => d.levels.iter().map(|l| What::Level(l.id)).collect(),
            _ => return None,
        })
    }
    fn number(&self) -> u32 { match self.what { What::Point(i) | What::One(i) | What::Span(i) | What::Back(i) | What::Area(i) | What::Level(i) => i, _ => CHART } }
    fn names(&self) -> Names { match self.what { What::Chart => KEPT, What::Area(_) => AREA, _ => LOOK } }
    /// An element of a collection given as itself or as its number.
    fn one_of(&self, v: &Value) -> Res<What> {
        let l = self.list().unwrap_or_default();
        match crate::extra::of::<Held>(v) { Some(h) if Rc::ptr_eq(&h.g, &self.g) => l.into_iter().find(|w| *w == h.what), Some(_) => None, None => l.get(idx(v)?).copied() }.ok_or_else(|| "Элемент не принадлежит диаграмме".into())
    }
    fn found(&self, series: bool, parent: Option<u32>, v: &Value) -> Option<u32> {
        let (d, more) = (self.g.data.borrow(), self.g.more.borrow());
        let l = if series { &d.series } else { &d.points };
        l.iter().filter(|p| parent.is_none_or(|x| x == p.parent)).find(|p| more.get(&(p.id, "значение")).is_some_and(|x| x.eq(v))).map(|p| p.id)
    }
    /// A point or a series given as itself or as its value.
    fn end(&self, series: bool, v: &Value) -> Res<u32> {
        let own = match crate::extra::of::<Held>(v) { Some(h) if Rc::ptr_eq(&h.g, &self.g) => match h.what { What::Point(i) if !series => Some(i), What::One(i) if series => Some(i), _ => None }, _ => self.found(series, None, v) };
        own.filter(|i| self.g.data.borrow_mut().end(*i).is_some()).ok_or_else(|| if series { "Серия не принадлежит диаграмме" } else { "Точка не принадлежит диаграмме" }.into())
    }
    fn add_end(&self, i: &Interp, series: bool, parent: u32, v: Value) -> Res<u32> {
        let text = i.text(&v)?;
        let mut d = self.g.data.borrow_mut();
        let id = d.id();
        d.ends(series).push(Point { id, parent, text, named: false, color: None, font: None, folded: false });
        self.g.more.borrow_mut().insert((id, "значение"), v);
        Ok(id)
    }
}
impl Extra for Held {
    fn kind(&self) -> &'static str {
        match self.what {
            What::Chart => "ДиаграммаГанта", What::Points => "КоллекцияТочекДиаграммыГанта", What::Series => "КоллекцияСерийДиаграммыГанта", What::Point(_) => "ТочкаДиаграммыГанта", What::One(_) => "СерияДиаграммыГанта", What::Meet(..) => "ЗначениеДиаграммыГанта", What::Span(_) => "ИнтервалЗначенияДиаграммыГанта",
            What::Backs => "КоллекцияИнтерваловФонаДиаграммыГанта", What::Back(_) => "ИнтервалФонаДиаграммыГанта", What::Levels => "ЭлементыШкалыВремени", What::Level(_) => "ЭлементШкалыВремени", What::Area(LEGEND) => "ОбластьЛегендыДиаграммы", What::Area(TITLE) => "ОбластьЗаголовкаДиаграммы", What::Area(PLOT) => "ОбластьПостроенияДиаграммыГанта", What::Area(_) => "ШкалаВремени",
        }
    }
    fn any(&self) -> &dyn std::any::Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { match self.list() { Some(l) => Ok(l.get(n).map(|w| give(&self.g, *w))), None => Err("Итератор для значения не определен".into()) } }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let (g, id) = (&self.g, self.number());
        let tone = |c: Option<[u8; 3]>| c.map_or(sys("Цвет", ""), color_value);
        let mut d = g.data.borrow_mut();
        let own = match self.what {
            What::Chart => match low {
                "точки" | "points" => Some(give(g, What::Points)), "серии" | "series" => Some(give(g, What::Series)), "интервалыфона" | "backgroundintervals" => Some(give(g, What::Backs)),
                "областьлегенды" | "legendarea" => Some(give(g, What::Area(LEGEND))), "областьзаголовка" | "titlearea" => Some(give(g, What::Area(TITLE))), "областьпостроения" | "plotarea" => Some(give(g, What::Area(PLOT))),
                "началополногоинтервала" | "wholeintervalbegin" => { drop(d); return Ok(Some(Value::Date(g.whole().0))) } "конецполногоинтервала" | "wholeintervalend" => { drop(d); return Ok(Some(Value::Date(g.whole().1))) }
                _ => None,
            },
            What::Area(PLOT) if matches!(low, "шкалавремени" | "timescale") => Some(give(g, What::Area(SCALE))),
            What::Area(SCALE) if matches!(low, "элементы" | "items") => Some(give(g, What::Levels)),
            What::Area(TITLE) if matches!(low, "текст" | "text") => Some(Value::str(&d.title)),
            What::Point(_) | What::One(_) => { let p = d.end(id).ok_or(GONE)?; match low {
                "текст" | "text" => Some(Value::str(&p.text)), "цвет" | "color" => Some(tone(p.color)), "шрифт" | "font" => Some(font_value(&p.font.clone().unwrap_or_default())),
                "родитель" | "parent" => { let up = p.parent; Some(if up == 0 { Value::Undefined } else { give(g, if matches!(self.what, What::Point(_)) { What::Point(up) } else { What::One(up) }) }) }
                _ => None,
            } }
            What::Span(_) | What::Back(_) => { let s = d.span(id).ok_or(GONE)?; match low { "начало" | "begin" => Some(Value::Date(s.from)), "конец" | "end" => Some(Value::Date(s.to)), "цвет" | "color" => Some(tone(s.color)), "текст" | "text" => Some(Value::str(&s.text)), _ => None } }
            What::Level(_) => { let l = d.levels.iter().find(|l| l.id == id).ok_or(GONE)?; match low {
                "единица" | "unit" => Some(sys("ТипЕдиницыШкалыВремени", UNITS[l.unit].0)), "кратность" | "repetition" => Some(Value::int(l.every)), "отображать" | "show" => Some(Value::Bool(l.show)),
                "линииделений" | "scalelines" => Some(sys("ТипЛинииДиаграммы", &format!("{} 1", l.line))), "форматдня" | "dayformat" => Some(sys("ФорматДняШкалыВремени", &l.day)), _ => None,
            } }
            _ => None,
        };
        drop(d);
        if own.is_some() { return Ok(own) }
        if matches!(low, "расшифровка" | "details") && matches!(self.what, What::Point(_) | What::One(_) | What::Span(_) | What::Chart) { return Ok(Some(g.more.borrow().get(&(id, "расшифровка")).cloned().unwrap_or(Value::Undefined))) }
        if self.list().is_some() { return Ok(None) }
        let Some(n) = known(self.names(), low) else { return Ok(None) };
        let usual = || match n { "обновление" | "автоопределениеполногоинтервала" | "отображатьзаголовок" | "отображатьлегенду" => Value::Bool(true), "вертикальнаяпрокрутка" | "прозрачныйфон" => Value::Bool(false), "расположение" => sys("РасположениеЛегендыДиаграммы", "Авто"), _ => Value::Undefined };
        Ok(Some(g.more.borrow().get(&(id, n)).cloned().unwrap_or_else(usual)))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let (g, id) = (&self.g, self.number());
        let tone = |v: &Value| color(&i.cfg, word(v));
        let words = if matches!(low, "текст" | "text" | "значение" | "value") && !matches!(self.what, What::Chart) { i.text(v)? } else { String::new() };
        let done = {
            let mut d = g.data.borrow_mut();
            match self.what {
                What::Chart => match low {
                    "началополногоинтервала" | "wholeintervalbegin" => { d.full.0 = date(v)?; true } "конецполногоинтервала" | "wholeintervalend" => { d.full.1 = date(v)?; true }
                    _ => false,
                },
                What::Area(TITLE) if matches!(low, "текст" | "text") => { d.title = words; true }
                What::Point(_) | What::One(_) => { let p = d.end(id).ok_or(GONE)?; match low {
                    "текст" | "text" => { (p.text, p.named) = (words, true); true }
                    "значение" | "value" => { if !p.named { p.text = words } false }
                    "цвет" | "color" => { p.color = tone(v); true } "шрифт" | "font" => { p.font = font_of(word(v)); true }
                    _ => false,
                } }
                What::Span(_) | What::Back(_) => { let s = d.span(id).ok_or(GONE)?; match low {
                    "начало" | "begin" => { s.from = date(v)?; true } "конец" | "end" => { s.to = date(v)?; true } "цвет" | "color" => { s.color = tone(v); true } "текст" | "text" => { s.text = words; true }
                    _ => false,
                } }
                What::Level(_) => { let l = d.levels.iter_mut().find(|l| l.id == id).ok_or(GONE)?; match low {
                    "единица" | "unit" => { l.unit = UNITS.iter().position(|u| u.0 == word(v)).ok_or("Нужен ТипЕдиницыШкалыВремени")?; true }
                    "кратность" | "repetition" => { l.every = secs(v)?.max(1); true } "отображать" | "show" => { l.show = truth(v)?; true }
                    "линииделений" | "scalelines" => { l.line = word(v).split(' ').next().unwrap_or("").into(); true } "форматдня" | "dayformat" => { l.day = word(v).into(); true }
                    _ => false,
                } }
                _ => false,
            }
        };
        if done { return Ok(true) }
        if matches!(low, "расшифровка" | "details") && matches!(self.what, What::Point(_) | What::One(_) | What::Span(_) | What::Chart) { g.more.borrow_mut().insert((id, "расшифровка"), v.clone()); return Ok(true) }
        if self.list().is_some() { return Ok(false) }
        let Some(n) = known(self.names(), low) else { return Ok(false) };
        g.more.borrow_mut().insert((id, n), v.clone());
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let g = &self.g;
        let point = |series: bool, id: u32| give(g, if series { What::One(id) } else { What::Point(id) });
        if self.what == What::Chart {
            return Ok(Some(match low {
                "установитьточку" | "setpoint" | "установитьсерию" | "setseries" => {
                    let series = matches!(low, "установитьсерию" | "setseries");
                    // the parent is a point or the value of one; a new value makes it
                    let parent = match given(a, 1).filter(|v| !matches!(v, Value::Undefined)) {
                        None => 0,
                        Some(v) => match self.end(series, v) { Ok(id) => id, Err(_) if crate::extra::of::<Held>(v).is_none() => self.add_end(i, series, 0, v.clone())?, Err(e) => return Err(e) },
                    };
                    let v = need(a, 0)?;
                    point(series, match self.found(series, Some(parent), v) { Some(id) => id, None => self.add_end(i, series, parent, v.clone())? })
                }
                "получитьзначение" | "getvalue" => give(g, What::Meet(self.end(false, need(a, 0)?)?, self.end(true, need(a, 1)?)?)),
                "установитьполныйинтервал" | "setwholeinterval" => { g.data.borrow_mut().full = (date(need(a, 0)?)?, date(need(a, 1)?)?); Value::Undefined }
                // with `Истина` the points under it are folded, too
                "свернутьточку" | "collapsepoint" | "развернутьточку" | "expandpoint" => {
                    let shut = matches!(low, "свернутьточку" | "collapsepoint");
                    let mut list = vec![self.end(false, need(a, 0)?)?];
                    let deep = given(a, 1).map_or(Ok(false), truth)?;
                    let mut d = g.data.borrow_mut();
                    while let Some(id) = list.pop() { if let Some(p) = d.end(id) { p.folded = shut } if deep { list.extend(d.points.iter().filter(|p| p.parent == id).map(|p| p.id)) } }
                    Value::Undefined
                }
                "очистить" | "clear" => { let mut d = g.data.borrow_mut(); (d.points, d.series, d.spans) = (vec![], vec![], vec![]); Value::Undefined }
                _ => return Ok(None),
            }))
        }
        let Some(list) = self.list() else { return Ok(None) };
        let when = |k: usize| given(a, k).map_or(Ok(0), date);
        Ok(Some(match low {
            "добавить" | "add" => match self.what {
                What::Points | What::Series => { let s = self.what == What::Series; point(s, self.add_end(i, s, 0, given(a, 0).cloned().unwrap_or(Value::Undefined))?) }
                What::Levels => { let mut d = g.data.borrow_mut(); let id = d.id(); d.levels.push(Level { id, unit: 2, every: 1, show: true, line: "Сплошная".into(), day: "ДеньМесяца".into() }); drop(d); give(g, What::Level(id)) }
                _ => {
                    let mut d = g.data.borrow_mut();
                    let id = d.id();
                    let (point, series) = if let What::Meet(p, s) = self.what { (p, s) } else { (0, 0) };
                    let s = Span { id, point, series, from: when(0)?, to: when(1)?, color: None, text: String::new() };
                    let back = self.what == What::Backs;
                    if back { d.back.push(s) } else { d.spans.push(s) }
                    drop(d);
                    give(g, if back { What::Back(id) } else { What::Span(id) })
                }
            },
            "количество" | "count" => Value::int(list.len() as i64),
            "получить" | "get" => give(g, self.one_of(need(a, 0)?)?),
            "индекс" | "indexof" => Value::int(self.one_of(need(a, 0)?).ok().and_then(|w| list.iter().position(|x| *x == w)).map_or(-1, |k| k as i64)),
            "найти" | "find" if matches!(self.what, What::Points | What::Series) => { let s = self.what == What::Series; self.found(s, None, need(a, 0)?).map_or(Value::Undefined, |id| point(s, id)) }
            "удалить" | "delete" | "очистить" | "clear" => {
                let gone = if matches!(low, "очистить" | "clear") { list } else { vec![self.one_of(need(a, 0)?)?] };
                let mut d = g.data.borrow_mut();
                for w in &gone { match w { What::Point(id) => d.drop_end(false, *id), What::One(id) => d.drop_end(true, *id), _ => {} } }
                let gone: std::collections::HashSet<u32> = gone.into_iter().filter_map(|w| match w { What::Span(i) | What::Back(i) | What::Level(i) => Some(i), _ => None }).collect();
                if !gone.is_empty() { d.spans.retain(|s| !gone.contains(&s.id)); d.back.retain(|s| !gone.contains(&s.id)); d.levels.retain(|l| !gone.contains(&l.id)) }
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
}
impl Interp {
    /// Two clicks on a part of a drawing of a document: `ОбработкаРасшифровки`; without a handler a reference opens.
    pub fn open_drawn(&self, o: &Rc<Obj>, item: usize, d: Value) -> Res<()> {
        let a = self.fire(o, item, "detailprocessing", vec![Interp::item_value(o, item), d.clone(), Value::Bool(true), Value::Undefined])?;
        if matches!(a[2], Value::Bool(true)) && matches!(&d, Value::Ref(_, id) if *id != [0; 16]) { self.show_ref(&d)? }
        Ok(())
    }
}
