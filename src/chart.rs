//! A chart as data, and its drawing as plain shapes: a window, a file or a printer only has to put them on its surface. The mockup is `docs/diagramma.html`.
//! `Chart` is what a report has made, `View` what a person has chosen for it, `Shown` both together: series that are too many are one there, and each knows its colour.
use crate::face::face;
use crate::report::{Key, Plain};
use crate::value::{num_text, split_date};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { /** Bars that stand. */ Column, /** Bars that lie. */ Bar, Line, Area, Pie }
impl Form {
    pub const ALL: [Form; 5] = [Form::Column, Form::Bar, Form::Line, Form::Area, Form::Pie];
    pub fn name(self) -> &'static str { [t!("Столбцы"), t!("Полосы"), t!("Линии"), t!("Области"), t!("Круг")][self as usize] }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Series { pub name: String, /** One for each point; `None`: there is no data. */ pub values: Vec<Option<Decimal>>, /** Which of `Chart::sums` it shows. */ pub sum: usize, /** The name without that of the sum; empty: the chart has no groups of series. */ pub own: String, /** What its group is of. */ pub key: Key }
#[derive(Clone, PartialEq, Debug)]
pub struct Chart {
    /// The value of `ТипДиаграммы`, and how it is drawn here.
    pub kind: String, pub form: Form,
    /// Series stand on each other; `share`: as parts of 100%.
    pub stacked: bool, pub share: bool,
    pub title: String, pub points: Vec<String>, pub series: Vec<Series>,
    /// Names of the resources. What each point is of; empty when nobody knows. Whether the points are periods that go one after another.
    pub sums: Vec<String>, pub keys: Vec<Key>, pub time: bool,
    /// The points stay as they came, also when a person has chosen a view: a module has put them so.
    pub still: bool,
    /// Colours that a module or a template has given to series or points, by their names; the legend may be switched off. Only a drawing of a document heeds both.
    pub tints: Vec<(String, [u8; 3])>, pub legend: bool,
    /// What a person has chosen; nothing: all sums are drawn as they came.
    pub view: Option<View>,
}
/// What is chosen for a chart. `form`: nothing while the data decide, then the two switches mean nothing, too.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct View { pub form: Option<Form>, pub stacked: bool, pub share: bool, /** Names in the legend that are switched off. */ pub hidden: BTreeSet<String>, /** Which of `Chart::sums`. */ pub sum: usize, /** Whose the first colours are: a name keeps its own while the data change. */ pub tints: Vec<String> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Anchor { Start, Middle, End }
/// Pixels from the top left corner. `tip`: what is shown under the pointer.
#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// `round`: radii of the corners: top left, top right, bottom right, bottom left.
    Rect { x: f32, y: f32, w: f32, h: f32, fill: [u8; 3], round: [f32; 4], tip: String },
    Line { points: Vec<(f32, f32)>, color: [u8; 3], width: f32 },
    /// A filled outline: along its upper line and back along the lower one.
    Area { points: Vec<(f32, f32)>, fill: [u8; 3], alpha: f32 },
    Dot { x: f32, y: f32, r: f32, fill: [u8; 3], tip: String },
    /// A part of a circle: from one angle to another, in turns, clockwise from the top.
    Slice { x: f32, y: f32, r: f32, from: f32, to: f32, fill: [u8; 3], tip: String },
    /// `y` is the base line.
    Text { x: f32, y: f32, text: String, size: f32, bold: bool, anchor: Anchor, color: [u8; 3] },
}
/// The colours of a surface. Series are told apart by people who do not see all colours; the last one is of what has no colour of its own.
pub struct Paint { pub series: [[u8; 3]; 8], pub ink: [u8; 3], pub soft: [u8; 3], pub grid: [u8; 3], pub axis: [u8; 3], pub paper: [u8; 3] }
pub const PRINT: Paint = Paint { series: [[0x25, 0x7D, 0xE0], [0xF4, 0x72, 0x30], [0x00, 0xB8, 0x94], [0xF2, 0xA6, 0x00], [0xEE, 0x7F, 0xAC], [0x00, 0x8A, 0x17], [0x6A, 0x4C, 0xE2], [0x8F, 0x93, 0x96]], ink: [0; 3], soft: [0x5C, 0x61, 0x66], grid: [0xE7; 3], axis: [0xB4, 0xB6, 0xB8], paper: [0xFF; 3] };
pub const NIGHT: Paint = Paint { series: [[0x33, 0x8C, 0xED], [0xE7, 0x66, 0x24], [0x00, 0xA8, 0x88], [0xD2, 0x8E, 0x05], [0xE2, 0x4D, 0x8B], [0x0A, 0xAC, 0x23], [0x98, 0x87, 0xEF], [0x8D, 0x91, 0x95]], ink: [0xDB; 3], soft: [0xA9, 0xAD, 0xB0], grid: [0x31, 0x33, 0x33], axis: [0x5A, 0x5D, 0x5F], paper: [0x1F; 3] };
/// Series with colours of their own; more of them are the last ones, `OTHER` together.
const OWN: usize = 7;
fn others() -> &'static str { t!("Прочие") }
const SMALL: f32 = 12.0;
/// `Янв`: three letters of the month.
fn month_name(m: u32) -> String { crate::tr::lang().months[(m as usize).clamp(1, 12) - 1].chars().take(3).enumerate().map(|(k, c)| if k == 0 { c.to_uppercase().next().unwrap_or(c) } else { c }).collect() }

fn wide(t: &str) -> f32 { face(false).width(t) * SMALL }
/// Cut with «…» when it is longer than the room.
fn cut(t: &str, room: f32) -> String {
    if wide(t) <= room { return t.into() }
    let mut n = t.chars().count();
    loop { n -= n.min(1); let s = format!("{}…", t.chars().take(n).collect::<String>().trim_end()); if n <= 1 || wide(&s) <= room { return s } }
}
fn full(v: f64) -> String { Decimal::from_f64_retain(v).map_or(String::new(), |d| exact(d.round_dp(2))) }
/// A number as people read it: groups of three, not more than two digits after the comma.
pub fn exact(v: Decimal) -> String { num_text(v.round_dp(2).normalize(), None, "\u{a0}", ",") }
fn unit(max: f64) -> (f64, &'static str) { if max >= 1e9 { (1e9, t!("млрд")) } else if max >= 1e6 { (1e6, t!("млн")) } else if max >= 1e4 { (1e3, t!("тыс.")) } else { (1.0, "") } }
/// A number for an axis or a column: a few digits and the word for thousands, millions.
fn short_in(v: f64, (by, word): (f64, &str)) -> String { let x = v / by; full(if x.abs() >= 100.0 { x.round() } else { (x * 10.0).round() / 10.0 }) + &if v == 0.0 || word.is_empty() { String::new() } else { format!("\u{a0}{word}") } }
pub fn short(v: f64) -> String { if v.abs() < 10.0 { full(v) } else { short_in(v, unit(v.abs())) } }
pub fn percent(part: f64) -> String { full((part * 1000.0).round() / 10.0) + "\u{a0}%" }
/// Round numbers from the least value to the greatest one, with 0 among them, about `n` of them.
fn ticks(low: f64, high: f64, n: f64) -> Vec<f64> {
    let (low, high) = (low.min(0.0), high.max(0.0));
    let wide = if high - low > 0.0 { high - low } else { 1.0 };
    let ten = 10f64.powf((wide / n).log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * ten).find(|s| wide / s <= n + 1e-9).unwrap_or(ten * 10.0);
    let (a, b) = ((low / step + 1e-9).floor() as i64, ((low + wide) / step - 1e-9).ceil() as i64);
    (a..=b).map(|k| k as f64 * step).collect()
}
fn below(v: &Decimal) -> bool { v.is_sign_negative() && !v.is_zero() }
/// Names for an axis of months: `Янв`, with the year when there are several. Nothing when the points are of another length.
fn months(keys: &[Key]) -> Option<Vec<String>> {
    let v: Vec<(i64, i64)> = keys.iter().map(|k| if let Some((_, Plain::Date(d))) = k.last() { let (y, m, day, h, min, s) = split_date(*d); ((day, h, min, s) == (1, 0, 0, 0)).then_some((y as i64, m as i64)) } else { None }).collect::<Option<_>>()?;
    // quarters and years begin with a month, too
    if !v.windows(2).any(|w| (w[1].0 * 12 + w[1].1 - w[0].0 * 12 - w[0].1).abs() == 1) { return None }
    let many = v.iter().any(|x| x.0 != v[0].0);
    Some(v.iter().map(|(y, m)| { let t = month_name(*m as u32); if many { format!("{t} {:02}", y % 100) } else { t } }).collect())
}

/// A name in the legend with its numbers: a series, or a part of a circle (then `values` has one). `color`: its number in `Paint::series`.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry { pub name: String, pub color: usize, pub off: bool, pub values: Vec<Option<Decimal>>, /** What each value is of. */ pub keys: Vec<Vec<Key>> }
impl Entry { pub fn total(&self) -> Decimal { self.values.iter().flatten().sum() } }
#[derive(Clone, PartialEq, Debug)]
pub struct Point { /** On the axis, and in full. */ pub name: String, pub full: String }
/// A chart as it is drawn now.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown { pub form: Form, pub stacked: bool, pub share: bool, pub time: bool, /** There are several series. */ pub many: bool, pub less: bool, pub points: Vec<Point>, /** Series, for a circle its parts. */ pub entries: Vec<Entry> }
/// A number on the drawing: where it is, what it is of. A dot of a line has no size; `pie`: the circle, and the angles of a part.
#[derive(Clone, PartialEq, Debug)]
pub struct Mark { pub entry: usize, pub point: usize, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub value: Decimal, /** Of its point in a pile, of all points when there is one series, of the circle; 0: nothing to say. */ pub part: f64, pub pie: Option<[f32; 5]> }
/// `of`: for each shape its mark. `slot`: how much of the axis a point takes.
#[derive(Clone, Default, Debug)]
pub struct Drawing { pub shapes: Vec<Shape>, pub of: Vec<Option<usize>>, pub marks: Vec<Mark>, /** Left, top, width, height of the field between the axes. */ pub field: [f32; 4], pub slot: f32 }

impl Chart {
    /// `kind`: a value of `ТипДиаграммы`. A kind that has no drawing of its own is drawn as columns.
    pub fn new(kind: &str, title: String, points: Vec<String>, series: Vec<Series>) -> Chart {
        let low = kind.to_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| low.contains(w));
        let form = if has(&["кругов"]) { Form::Pie } else if has(&["горизонтальн"]) { Form::Bar } else if has(&["график"]) { if has(&["област"]) { Form::Area } else { Form::Line } } else { Form::Column };
        let share = has(&["нормированн"]);
        Chart { stacked: share || has(&["накоплен"]), share, form, kind: kind.into(), title, points, series, sums: vec![], keys: vec![], time: false, still: false, tints: vec![], legend: true, view: None }
    }
    /// The chart as a person has chosen it, for paper and files.
    pub fn with(&self, v: &View) -> Chart {
        let s = self.show(Some(v));
        Chart { form: s.form, stacked: s.stacked, share: s.share, view: Some(v.clone()), ..self.clone() }
    }
    /// Series of the chosen sum.
    fn chosen(&self, v: Option<&View>) -> Vec<&Series> { let n = v.map(|v| if v.sum < self.sums.len().max(1) { v.sum } else { 0 }); self.series.iter().filter(|s| n.is_none_or(|n| s.sum == n)).collect() }
    /// What suits the data: a form and whether series stand on each other. A form the report asks for itself is taken.
    pub fn auto(&self, v: &View) -> (Form, bool, bool) {
        let s = self.chosen(Some(v));
        let (many, less) = (s.len() > 1, s.iter().any(|s| s.values.iter().flatten().any(below)));
        let own = Chart::new(&self.kind, String::new(), vec![], vec![]);
        if (own.form, own.stacked) != (Form::Column, false) && !(own.form == Form::Pie && less) { return (own.form, own.stacked && many, own.share && !less) }
        if !self.time { return if self.points.len() > 1 { (Form::Bar, many, false) } else { (Form::Column, false, false) } }
        if less || s.len() > 4 { return (Form::Column, many, false) }
        (if self.points.len() > 6 { Form::Line } else { Form::Column }, false, false)
    }
    /// The names of series get colours of their own. A name that had one keeps it, a new one takes that of a name which is gone.
    pub fn tint(&self, v: &mut View) {
        let s = self.show(Some(v));
        let now: Vec<&String> = s.entries.iter().filter(|e| e.name != others()).map(|e| &e.name).take(OWN).collect();
        v.tints.truncate(OWN);
        for n in now.iter().filter(|n| !v.tints.contains(n)).map(|n| n.to_string()).collect::<Vec<_>>() {
            match v.tints.iter().position(|t| !now.contains(&t)) { Some(k) if v.tints.len() == OWN => v.tints[k] = n, _ => v.tints.push(n) }
        }
    }
    /// `v`: nothing for a document that nobody has chosen a view for: all sums are there, the points in their order.
    pub fn show(&self, v: Option<&View>) -> Shown {
        let s = self.chosen(v);
        let (many, less) = (s.len() > 1, s.iter().any(|s| s.values.iter().flatten().any(below)));
        let (form, stacked, share) = match v { None => (self.form, self.stacked, self.share), Some(v) => match v.form { Some(f) => (f, v.stacked, v.share), None => self.auto(v) } };
        let form = if form == Form::Pie && less { Form::Column } else { form };
        let n = self.points.len();
        let at = |s: &Series, p: usize| s.values.get(p).copied().flatten();
        let whole = |p: usize| -> Decimal { s.iter().filter_map(|s| at(s, p)).sum() };
        // parts of a whole: the biggest is the first
        let mut order: Vec<usize> = (0..n).collect();
        if v.is_some() && !self.time && !self.still { order.sort_by_key(|p| std::cmp::Reverse(whole(*p))) }
        let short = if self.time && self.keys.len() == n { months(&self.keys) } else { None };
        let points: Vec<Point> = order.iter().map(|p| Point { name: short.as_ref().map_or_else(|| self.points[*p].clone(), |s| s[*p].clone()), full: self.points[*p].clone() }).collect();
        let key = |p: usize, s: &[&Series]| -> Vec<Key> { match self.keys.get(p) { Some(k) => s.iter().filter(|s| at(s, p).is_some()).map(|s| [k.as_slice(), &s.key].concat()).filter(|k| !k.is_empty()).collect(), None => vec![] } };
        let name = |s: &Series| if v.is_some() && !s.own.is_empty() { s.own.clone() } else { s.name.clone() };
        // what is too much for the colours: the small ones are together
        let big = |all: Vec<Decimal>| -> Vec<bool> {
            if all.len() <= OWN + 1 { return vec![true; all.len()] }
            let mut k: Vec<usize> = (0..all.len()).collect();
            k.sort_by_key(|k| std::cmp::Reverse(all[*k].abs()));
            let mut out = vec![false; all.len()];
            for k in &k[..OWN] { out[*k] = true }
            out
        };
        let mut entries: Vec<Entry> = vec![];
        let mut rest: Option<Entry> = None;
        let mut put = |e: Entry, own: bool| if own { entries.push(e) } else {
            let r = rest.get_or_insert_with(|| Entry { name: others().into(), color: OWN, off: false, values: vec![None; e.values.len()], keys: vec![vec![]; e.values.len()] });
            for (a, b) in r.values.iter_mut().zip(&e.values) { if let Some(b) = b { *a = Some(a.unwrap_or_default() + b) } }
            for (a, b) in r.keys.iter_mut().zip(e.keys) { a.extend(b) }
        };
        if many || form != Form::Pie {
            let own = big(s.iter().map(|s| s.values.iter().flatten().sum()).collect());
            for (s, own) in s.iter().zip(own) { put(Entry { name: name(s), color: 0, off: false, values: order.iter().map(|p| at(s, *p)).collect(), keys: order.iter().map(|p| key(*p, &[s])).collect() }, own) }
        } else {
            let own = big((0..n).map(whole).collect());
            for p in &order { put(Entry { name: self.points[*p].clone(), color: 0, off: false, values: vec![Some(whole(*p))], keys: vec![key(*p, &s)] }, own[*p]) }
        }
        entries.extend(rest);
        if form == Form::Pie && many { for e in &mut entries { (e.values, e.keys) = (vec![Some(e.total())], vec![std::mem::take(&mut e.keys).concat()]) } }
        let tints: &[String] = v.map_or(&[], |v| &v.tints);
        let mut free: Vec<usize> = (0..OWN).filter(|c| tints.get(*c).is_none_or(|t| !entries.iter().any(|e| e.name == *t))).rev().collect();
        for e in entries.iter_mut().filter(|e| e.name != others()) { e.color = if !many && form != Form::Pie { 0 } else { tints.iter().position(|t| *t == e.name).or_else(|| free.pop()).unwrap_or(OWN) } }
        if let Some(v) = v { if many || form == Form::Pie { for e in &mut entries { e.off = v.hidden.contains(&e.name) } } }
        let mut out = Shown { form, stacked: false, share: false, time: self.time, many, less, points, entries };
        out.stacked = stacked && out.no_stack().is_none();
        out.share = out.stacked && share && !less;
        out
    }
    /// The sum that is drawn; nothing when all are.
    pub(crate) fn caption(&self) -> &str { self.view.as_ref().and_then(|v| self.sums.get(v.sum).or(self.sums.first())).map_or("", |s| s) }
    /// The title, when it says more than the name of what is drawn.
    pub(crate) fn heading(&self) -> Option<&str> { Some(&*self.title).filter(|t| !t.is_empty() && (self.view.is_none() || *t != self.sums.join(", "))) }
    /// The colours of paper with the own ones of the series.
    pub(crate) fn ink(&self, s: &Shown) -> Paint {
        let mut p = PRINT;
        for e in &s.entries { if let Some((_, c)) = self.tints.iter().find(|t| t.0 == e.name) { p.series[e.color.min(OWN)] = *c } }
        p
    }
    /// The size it asks for on paper, in pixels.
    pub fn size(&self) -> (f32, f32) {
        let s = self.show(self.view.as_ref());
        (704.0, if s.form == Form::Bar { self.header(&s, 704.0).1 + s.tall(true, 0.0, 0.0) } else { 320.0 })
    }
    /// The title and the legend, and how high they are.
    fn header(&self, s: &Shown, w: f32) -> (Vec<Shape>, f32) {
        let ink = self.ink(s);
        let mut out = vec![];
        let mut top = 4.0;
        let text = |x: f32, y: f32, t: String, color: [u8; 3]| Shape::Text { x, y, text: t, size: SMALL, bold: false, anchor: Anchor::Start, color };
        if let Some(t) = self.heading() { out.push(Shape::Text { x: 0.0, y: top + 13.0, text: t.into(), size: 13.0, bold: true, anchor: Anchor::Start, color: PRINT.ink }); top += 24.0 }
        let mut x = 0.0;
        let mut any = false;
        let mut put = |out: &mut Vec<Shape>, t: &str, mark: Option<usize>| {
            let t = cut(t, w - 20.0);
            let room = wide(&t) + if mark.is_some() { 16.0 } else { 0.0 };
            if x > 0.0 && x + room > w { x = 0.0; top += 18.0 }
            let mut at = x;
            if let Some(c) = mark { out.push(if s.form == Form::Line { Shape::Line { points: vec![(x, top + 7.0), (x + 12.0, top + 7.0)], color: ink.series[c], width: 3.0 } } else { Shape::Rect { x, y: top + 2.0, w: 10.0, h: 10.0, fill: ink.series[c], round: [3.0; 4], tip: String::new() } }); at += 16.0 }
            out.push(text(at, top + 11.5, t, if mark.is_some() { PRINT.ink } else { PRINT.soft }));
            x += room + 16.0;
            any = true;
        };
        if !self.caption().is_empty() { put(&mut out, self.caption(), None) }
        if self.legend && (s.many || s.form == Form::Pie) { for e in s.entries.iter().filter(|e| !e.off) { put(&mut out, &e.name, Some(e.color)) } }
        let off: Vec<&str> = s.entries.iter().filter(|e| e.off).map(|e| e.name.as_str()).collect();
        if !off.is_empty() { put(&mut out, &t!("Скрыто: {off}", off = off.join(", ")), None) }
        if any { top += 22.0 }
        (out, top)
    }
    /// The drawing for paper in a place of this size.
    pub fn draw(&self, w: f32, h: f32) -> Vec<Shape> {
        let s = self.show(self.view.as_ref());
        let (mut out, top) = self.header(&s, w);
        out.extend(s.draw(w, (h - top).max(40.0), &self.ink(&s), true).shapes.into_iter().map(|s| s.moved(0.0, top)));
        out
    }
    /// What lies at a place of the drawing for paper: the key of the number and what is said of it.
    pub fn at(&self, w: f32, h: f32, x: f32, y: f32) -> Option<(Key, String)> {
        let s = self.show(self.view.as_ref());
        let top = self.header(&s, w).1;
        let d = s.draw(w, (h - top).max(40.0), &PRINT, true);
        let k = d.hit(&s, x, y - top)?;
        let m = &d.marks[k];
        let tip = d.shapes.iter().zip(&d.of).filter(|(_, of)| **of == Some(k)).find_map(|(s, _)| match s { Shape::Rect { tip, .. } | Shape::Dot { tip, .. } | Shape::Slice { tip, .. } if !tip.is_empty() => Some(tip.clone()), _ => None });
        Some((s.entries[m.entry].keys.get(m.point)?.first()?.clone(), tip.unwrap_or_else(|| if m.pie.is_some() { String::new() } else { s.tip(m.entry, m.point) })))
    }
    /// The drawing for a page of HTML.
    pub fn svg(&self) -> String {
        let (w, h) = self.size();
        let mut o = String::new();
        crate::sheet_out::svg(&mut o, &self.draw(w, h), (w, h), 1.0, &self.title);
        o + "\n"
    }
}
impl Shape {
    pub(crate) fn moved(mut self, dx: f32, dy: f32) -> Shape {
        match &mut self {
            Shape::Rect { x, y, .. } | Shape::Dot { x, y, .. } | Shape::Slice { x, y, .. } | Shape::Text { x, y, .. } => { *x += dx; *y += dy }
            Shape::Line { points, .. } | Shape::Area { points, .. } => for p in points { p.0 += dx; p.1 += dy },
        }
        self
    }
}
impl Shown {
    /// Why a form does not suit the data; nothing when it does.
    pub fn no_form(&self, f: Form) -> Option<&'static str> { (f == Form::Pie && self.less).then_some(t!("Круг: не показывает отрицательные суммы")) }
    pub fn no_stack(&self) -> Option<&'static str> {
        if !self.many { Some(t!("Накопление: нужен второй ряд")) } else if matches!(self.form, Form::Line | Form::Pie) { Some(t!("Накопление: только для столбцов, полос и областей")) } else if self.form == Form::Area && self.less { Some(t!("Накопление областей не показывает отрицательные суммы")) } else { None }
    }
    pub fn no_share(&self) -> Option<&'static str> { self.less.then_some(t!("100 %: не показывает отрицательные суммы")) }
    /// Everything that could be seen is switched off.
    pub fn hidden(&self) -> bool { !self.entries.is_empty() && self.entries.iter().all(|e| e.off) }
    /// How high the lying bars want to be: they fill the room, but a row is not higher than `most` and not lower than it can be read.
    pub fn tall(&self, paper: bool, room: f32, most: f32) -> f32 {
        let m = self.entries.iter().filter(|e| !e.off).count().max(1) as f32;
        let row = match (self.stacked || m < 1.5, paper) { (true, true) => 26.0, (true, false) => 18.0, (false, true) => m * 15.0 + 10.0, (false, false) => m * 16.0 + 12.0 };
        let n = self.points.len().max(1) as f32;
        44.0 + n * row.max(((room - 44.0) / n).min(most))
    }
    fn value(&self, e: usize, p: usize) -> Option<f64> { self.entries[e].values.get(p).copied().flatten().and_then(|v| v.to_f64()) }
    fn tip(&self, e: usize, p: usize) -> String {
        let v = self.entries[e].values.get(p).copied().flatten().map_or(String::new(), exact);
        [self.points[p].full.as_str(), if self.many { &self.entries[e].name } else { "" }].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ") + ": " + &v
    }
    /// The drawing in a place of this size, without the legend. `paper`: nobody points at it, so numbers that are only seen under the pointer are written.
    pub fn draw(&self, w: f32, h: f32, ink: &Paint, paper: bool) -> Drawing {
        let mut o = Drawing::default();
        let text = |x: f32, y: f32, t: String, anchor: Anchor, color: [u8; 3]| Shape::Text { x, y, text: t, size: SMALL, bold: false, anchor, color };
        fn put(o: &mut Drawing, s: Shape, mark: Option<usize>) { o.shapes.push(s); o.of.push(mark) }
        let seen: Vec<usize> = (0..self.entries.len()).filter(|e| !self.entries[*e].off).collect();
        let color = |e: usize| ink.series[self.entries[e].color.min(OWN)];
        if self.form == Form::Pie {
            let v: Vec<(usize, f64)> = seen.iter().filter_map(|e| Some((*e, self.value(*e, 0)?)).filter(|x| x.1 > 0.0)).collect();
            let all: f64 = v.iter().map(|x| x.1).sum();
            let r = ((h - 44.0) / 2.0).min(150.0).min(w / 2.0 - 60.0).max(24.0);
            let (cx, cy, mut at) = (w / 2.0, h / 2.0, 0.0);
            let mut last = f32::NEG_INFINITY;
            for (e, x) in v {
                let (part, to) = (x / all, at + x / all);
                let (mid, value) = ((at + to) / 2.0, self.entries[e].total());
                let on = |k: f32| { let a = mid as f32 * std::f32::consts::TAU; (cx + a.sin() * k, cy - a.cos() * k) };
                let n = o.marks.len();
                put(&mut o, Shape::Slice { x: cx, y: cy, r, from: at as f32, to: to as f32, fill: color(e), tip: format!("{}: {} ({})", self.entries[e].name, exact(value), percent(part)) }, Some(n));
                let (x, y) = on(r * 0.6);
                o.marks.push(Mark { entry: e, point: 0, x, y, w: 0.0, h: 0.0, value, part, pie: Some([cx, cy, r, at as f32, to as f32]) });
                if part >= 0.03 {
                    let (x, y) = on(r + 14.0);
                    let side = if !(0.02..=0.98).contains(&mid) || (mid - 0.5).abs() < 0.02 { Anchor::Middle } else if mid < 0.5 { Anchor::Start } else { Anchor::End };
                    // names on one side do not lie on each other
                    if (y - last).abs() >= 13.0 || side == Anchor::Middle { let p = percent(part); put(&mut o, text(x, y + 4.0, format!("{} {p}", cut(&self.entries[e].name, w / 2.0 - r - 24.0 - wide(&p))), side, ink.ink), None); last = y }
                }
                at = to;
            }
            return o
        }
        let (n, m) = (self.points.len(), seen.len());
        if n == 0 || m == 0 { return o }
        // where each value begins and ends on the scale
        let mut spans: Vec<Vec<Option<(f64, f64)>>> = vec![vec![None; n]; m];
        let (mut low, mut high) = (0f64, 0f64);
        #[allow(clippy::needless_range_loop)] // points go across the series
        for p in 0..n {
            let whole: f64 = seen.iter().filter_map(|e| self.value(*e, p)).map(f64::abs).sum();
            let (mut up, mut down) = (0.0, 0.0);
            for (k, e) in seen.iter().enumerate() {
                // a hole in an area would be one in those above it, too
                let Some(mut v) = self.value(*e, p).or((self.stacked && self.form == Form::Area).then_some(0.0)) else { continue };
                if self.share { v = if whole > 0.0 { v * 100.0 / whole } else { 0.0 } }
                let x = if !self.stacked { (0.0, v) } else { let to = if v < 0.0 { &mut down } else { &mut up }; let a = *to; *to += v; (a, *to) };
                (low, high) = (low.min(x.1), high.max(x.1));
                spans[k][p] = Some(x);
            }
        }
        let (lying, linear) = (self.form == Form::Bar, matches!(self.form, Form::Line | Form::Area));
        let marks = if self.share { vec![0.0, 25.0, 50.0, 75.0, 100.0] } else { ticks(low, high, (if lying { w / 130.0 } else { h / 45.0 }).floor().clamp(3.0, if lying { 6.0 } else { 5.0 }).into()) };
        let (low, high) = (marks[0], marks[marks.len() - 1]);
        let by = unit(low.abs().max(high));
        let name = |t: f64| if self.share { format!("{}\u{a0}%", full(t)) } else { short_in(t, if by.0 > 1.0 { by } else { (1.0, "") }) };
        // small steps need all their digits
        let name = |t: f64| if !self.share && by.0 == 1.0 { full(t) } else { name(t) };
        let sums = !self.share && !self.less;
        let total = |p: usize| -> f64 { seen.iter().filter_map(|e| self.value(*e, p)).sum() };
        let longest = |f: &dyn Fn(usize) -> f32| (0..n).map(f).fold(0.0, f32::max);
        let (top, bottom) = (20.0, 24.0);
        let mut right = 8.0;
        let left = 12.0 + if lying {
            if !(self.share || !self.stacked && m > 1 && !paper) { right = 12.0 + longest(&|p| if self.stacked || m == 1 { wide(&short(total(p))) } else { seen.iter().filter_map(|e| self.value(*e, p)).map(|v| wide(&short(v))).fold(0.0, f32::max) }) } else { right = 20.0 }
            longest(&|p| wide(&self.points[p].name)).min(200.0f32.min(w * 0.35))
        } else { marks.iter().map(|v| wide(&name(*v))).fold(0.0, f32::max) };
        let high_of = |v: f64| top + (h - top - bottom) * (1.0 - ((v - low) / (high - low)) as f32);
        // names stand at the ends of a few lines
        let mut ends: Vec<(f32, usize)> = vec![];
        if linear && !self.stacked && (2..=4).contains(&m) && n > 1 {
            ends = spans.iter().enumerate().filter_map(|(k, s)| Some((high_of(s[n - 1]?.1), k))).collect();
            ends.sort_by(|a, b| a.0.total_cmp(&b.0));
            if ends.len() < m || ends.windows(2).any(|x| x[1].0 - x[0].0 < 14.0) { ends.clear() } else { right = 16.0 + ends.iter().map(|x| wide(&self.entries[seen[x.1]].name)).fold(0.0, f32::max).min(w * 0.25) }
        }
        let field = [left, top, (w - left - right).max(1.0), (h - top - bottom).max(1.0)];
        let across = |v: f64| left + field[2] * ((v - low) / (high - low)) as f32;
        for v in &marks {
            let line = if v.abs() < 1e-9 { ink.axis } else { ink.grid };
            if lying {
                let x = across(*v).round() + 0.5;
                put(&mut o, Shape::Line { points: vec![(x, top - 6.0), (x, h - bottom)], color: line, width: 1.0 }, None);
                put(&mut o, text(x, h - bottom + 16.0, name(*v), Anchor::Middle, ink.soft), None);
            } else {
                let y = high_of(*v).round() + 0.5;
                put(&mut o, Shape::Line { points: vec![(left, y), (w - right, y)], color: line, width: 1.0 }, None);
                put(&mut o, text(left - 8.0, y + 4.0, name(*v), Anchor::End, ink.soft), None);
            }
        }
        let slot = if lying { field[3] } else { field[2] } / n as f32;
        let mid = |p: usize| if lying { top } else { left } + slot * (p as f32 + 0.5);
        (o.field, o.slot) = (field, slot);
        // names that do not fit are passed over
        let every = if lying { (14.0 / slot).ceil() } else if self.time { ((longest(&|p| wide(&self.points[p].name)) + 8.0) / slot).ceil() } else { (32.0 / slot).ceil() }.max(1.0) as usize;
        for p in (0..n).step_by(every) { put(&mut o, if lying { text(left - 10.0, mid(p) + 4.0, cut(&self.points[p].name, left - 12.0), Anchor::End, ink.ink) } else { text(mid(p), h - bottom + 17.0, cut(&self.points[p].name, slot * every as f32 - 6.0), Anchor::Middle, ink.soft) }, None) }
        let alone = self.entries[seen[0]].total().to_f64().filter(|t| *t > 0.0).unwrap_or(1.0);
        let mark = |k: usize, p: usize, [x, y, w, h]: [f32; 4]| { let (a, b) = spans[k][p].unwrap_or_default(); Mark { entry: seen[k], point: p, x, y, w, h, value: self.entries[seen[k]].values[p].unwrap_or_default(), part: if self.share { (b - a).abs() / 100.0 } else if !self.many && !self.less { b / alone } else { 0.0 }, pie: None } };
        if linear {
            let mut over = vec![];
            for (k, line) in spans.iter().enumerate() {
                let fill = color(seen[k]);
                let at: Vec<Option<(f32, f32, f32)>> = line.iter().enumerate().map(|(p, x)| x.map(|(a, b)| (mid(p), high_of(b), high_of(a)))).collect();
                // a point without data breaks the line
                for run in at.split(Option::is_none).filter(|r| !r.is_empty()) {
                    let run: Vec<_> = run.iter().flatten().copied().collect();
                    let points: Vec<(f32, f32)> = run.iter().map(|x| (x.0, x.1)).collect();
                    if run.len() == 1 { over.push(Shape::Dot { x: run[0].0, y: run[0].1, r: 5.0, fill, tip: String::new() }); continue }
                    if self.form == Form::Area { put(&mut o, Shape::Area { points: points.iter().copied().chain(run.iter().rev().map(|x| (x.0, x.2))).collect(), fill, alpha: if self.stacked { 0.8 } else { 0.12 } }, None) }
                    // between the parts of a pile there is paper
                    over.push(Shape::Line { points, color: if self.stacked { ink.paper } else { fill }, width: 2.0 });
                }
                for (p, x) in at.iter().enumerate() { if let (Some((x, y, _)), true) = (x, self.entries[seen[k]].values[p].is_some()) {
                    o.marks.push(mark(k, p, [*x, *y, 0.0, 0.0]));
                    // on paper a few dots say where the points are, a browser shows their numbers
                    if paper && !self.stacked && n > 1 { over.push(Shape::Dot { x: *x, y: *y, r: if n > 40 { 2.0 } else { 3.5 }, fill, tip: self.tip(seen[k], p) }) }
                } }
            }
            for s in over { put(&mut o, s, None) }
            for (y, k) in &ends { put(&mut o, text(w - right + 10.0, y + 4.0, cut(&self.entries[seen[*k]].name, right - 12.0), Anchor::Start, ink.ink), None) }
            // one point: its numbers stand beside it
            if n == 1 {
                let mut v: Vec<(f32, usize)> = spans.iter().enumerate().filter_map(|(k, s)| Some((high_of(s[0]?.1), k))).collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                if v.windows(2).all(|x| x[1].0 - x[0].0 >= 14.0) { for (y, k) in v { put(&mut o, text(mid(0) + 12.0, y + 4.0, format!("{} {}", if self.many { &self.entries[seen[k]].name } else { "" }, short(self.value(seen[k], 0).unwrap_or(0.0))).trim().into(), Anchor::Start, ink.ink), None) } }
            }
            return o
        }
        let side = if self.stacked { 1 } else { m } as f32;
        let gap = if (slot * 0.74 - 2.0 * (side - 1.0)) / side >= 3.0 { 2.0 } else { 0.0 };
        let thick = ((slot * 0.74 - gap * (side - 1.0)) / side).clamp(1.0, if n == 1 { 64.0 } else { 24.0 });
        let whole = thick * side + gap * (side - 1.0);
        for p in 0..n {
            let end = |up: bool| (0..m).rev().find(|k| spans[*k][p].is_some_and(|x| if up { x.1 > x.0 } else { x.1 < x.0 }));
            let (above, under) = (end(true), end(false));
            for k in 0..m {
                let Some((a, b)) = spans[k][p] else { continue };
                let (less, first) = (b < a, a == 0.0);
                let (mut from, to) = if lying { (across(a), across(b)) } else { (high_of(a), high_of(b)) };
                // the paper between the parts of a pile
                if self.stacked && !first { from += (to - from).signum() * ((to - from).abs() / 2.0).min(2.0) }
                let at = mid(p) - whole / 2.0 + if self.stacked { 0.0 } else { k as f32 * (thick + gap) };
                let (long, begin) = ((to - from).abs(), from.min(to));
                let r = if !self.stacked || above == Some(k) || under == Some(k) { 4f32.min(thick / 2.0).min(long) } else { 0.0 };
                let round = match (lying, less) { (true, false) => [0.0, r, r, 0.0], (true, true) => [r, 0.0, 0.0, r], (false, false) => [r, r, 0.0, 0.0], (false, true) => [0.0, 0.0, r, r] };
                let [x, y, w, h] = if lying { [begin, at, long, thick] } else { [at, begin, thick, long] };
                let i = o.marks.len();
                o.marks.push(mark(k, p, [x, y, w, h]));
                put(&mut o, Shape::Rect { x, y, w, h, fill: color(seen[k]), round, tip: self.tip(seen[k], p) }, Some(i));
                if self.stacked { continue }
                // a column says its value when there is room for it
                let t = short(b);
                if lying { if m == 1 && slot >= 13.0 || thick >= 12.0 { put(&mut o, text(if less { x - 6.0 } else { x + w + 6.0 }, at + thick / 2.0 + 4.0, t, if less { Anchor::End } else { Anchor::Start }, ink.ink), None) } }
                else if wide(&t) <= if m == 1 { slot - 4.0 } else { thick + 1.0 } { put(&mut o, text(at + thick / 2.0, if less { y + h + 14.0 } else { y - 6.0 }, t, Anchor::Middle, ink.ink), None) }
            }
            if self.stacked && sums && above.is_some() {
                let (v, t) = (total(p), short(total(p)));
                if lying { if slot >= 13.0 { put(&mut o, text(across(v) + 6.0, mid(p) + 4.0, t, Anchor::Start, ink.ink), None) } } else if wide(&t) <= slot - 4.0 { put(&mut o, text(mid(p), high_of(v) - 6.0, t, Anchor::Middle, ink.ink), None) }
            }
        }
        o
    }
}
impl Drawing {
    /// The mark that is meant by a place: small and thin ones are easy to hit, too.
    pub fn hit(&self, s: &Shown, x: f32, y: f32) -> Option<usize> {
        if s.form == Form::Pie {
            return self.marks.iter().position(|m| m.pie.is_some_and(|[cx, cy, r, a, b]| { let q = ((x - cx).atan2(cy - y) / std::f32::consts::TAU).rem_euclid(1.0); (x - cx).hypot(y - cy) <= r + 4.0 && q >= a && q < b }))
        }
        let ([l, t, w, h], lying) = (self.field, s.form == Form::Bar);
        let more = if lying { [l, 60.0, 14.0, 2.0] } else { [4.0, 4.0, 14.0, 22.0] };
        if self.marks.is_empty() || x < l - more[0] || x > l + w + more[1] || y < t - more[2] || y > t + h + more[3] { return None }
        let p = ((if lying { y - t } else { x - l } / self.slot).floor().max(0.0) as usize).min(s.points.len().saturating_sub(1));
        let far = |m: &Mark| {
            let (dx, dy) = ((m.x - x).max(x - m.x - m.w).max(0.0), (m.y - y).max(y - m.y - m.h).max(0.0));
            if s.stacked || m.w == 0.0 && m.h == 0.0 { dx + dy } else if lying { dy * 50.0 + dx } else { dx * 50.0 + dy }
        };
        self.marks.iter().enumerate().filter(|m| m.1.point == p).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|m| m.0)
    }
    /// The marks that are not `on` give way to the others.
    pub fn dim(&mut self, paper: [u8; 3], on: impl Fn(usize) -> bool) {
        for (s, m) in self.shapes.iter_mut().zip(&self.of) {
            if let (Shape::Rect { fill, .. } | Shape::Slice { fill, .. }, Some(m)) = (s, m) { if !on(*m) { for (c, p) in fill.iter_mut().zip(paper) { *c = (*c as f32 * 0.32 + p as f32 * 0.68) as u8 } } }
        }
    }
    /// The mark a key of the keyboard goes to: `by` points and `over` entries further.
    pub fn next(&self, at: usize, by: i64, over: i64) -> Option<usize> {
        let m = self.marks.get(at)?;
        if m.pie.is_some() { return Some((at as i64 + by + over).rem_euclid(self.marks.len() as i64) as usize) }
        let row: Vec<usize> = (0..self.marks.len()).filter(|k| { let x = &self.marks[*k]; if over != 0 { x.point == m.point } else { x.entry == m.entry } }).collect();
        let i = row.iter().position(|k| *k == at)? as i64;
        row.get((i + by + over).clamp(0, row.len() as i64 - 1) as usize).copied()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn chart(kind: &str, v: &[&[i64]]) -> Chart { Chart::new(kind, String::new(), (0..v[0].len()).map(|p| format!("т{p}")).collect(), v.iter().enumerate().map(|(k, v)| Series { name: format!("с{k}"), values: v.iter().map(|x| Some((*x).into())).collect(), sum: 0, own: String::new(), key: vec![] }).collect()) }
    fn rects(d: &Drawing) -> Vec<(f32, f32)> { d.marks.iter().map(|m| (m.y, m.h)).collect() }
    #[test]
    fn a_scale_has_round_numbers() {
        assert_eq!(ticks(0.0, 100.0, 5.0), [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
        assert_eq!(ticks(-30.0, 70.0, 5.0), [-40.0, -20.0, 0.0, 20.0, 40.0, 60.0, 80.0]);
        assert_eq!(ticks(0.0, 0.0, 5.0), [0.0, 0.2, 0.4, 0.6000000000000001, 0.8, 1.0]);
        let t = |v| short(v).replace('\u{a0}', " ");
        assert_eq!([t(0.25), t(9500.0), t(12_345.0), t(2_400_000.0), t(-153_400_000.0), t(7e9)], ["0,25", "9 500", "12,3 тыс.", "2,4 млн", "-153 млн", "7 млрд"]);
    }
    #[test]
    fn bars_stand_on_the_scale() {
        // the scale 0..100 is between y 20 and y 276
        let d = |c: &Chart| c.show(None).draw(640.0, 300.0, &PRINT, false);
        assert_eq!(rects(&d(&chart("Гистограмма", &[&[100, 50]]))), [(20.0, 256.0), (148.0, 128.0)]);
        // two series of a pile: 25% and 75%, two pixels of paper are between them
        assert_eq!(rects(&d(&chart("ГистограммаНормированная", &[&[1], &[3]]))), [(212.0, 64.0), (20.0, 190.0)]);
        // the legend of paper stands above the same drawing
        assert!(chart("Гистограмма", &[&[1], &[3]]).draw(640.0, 326.0).iter().any(|s| matches!(s, Shape::Rect { y, h, .. } if (y + h - 302.0).abs() < 0.01)));
    }
    #[test]
    fn a_circle_is_parted_by_values() {
        let c = chart("Круговая", &[&[1, 3, 0, 4]]);
        let v: Vec<(f32, f32)> = c.draw(640.0, 320.0).into_iter().filter_map(|s| if let Shape::Slice { from, to, .. } = s { Some((from, to)) } else { None }).collect();
        assert_eq!(v, [(0.0, 0.125), (0.125, 0.5), (0.5, 1.0)]);
        // ten equal parts: seven have colours, three are together; hidden ones are not in the whole
        let c = chart("КруговаяОбъемная", &[&[1; 10]]);
        let s = c.show(None);
        assert_eq!((s.entries.len(), s.entries[7].name.as_str(), s.entries[7].total(), s.entries[7].color), (8, "Прочие", 3.into(), 7));
        let v = View { hidden: ["Прочие".to_string(), "т0".into()].into(), ..Default::default() };
        let d = c.show(Some(&v)).draw(600.0, 300.0, &NIGHT, false);
        assert!(d.marks.len() == 6 && (d.marks[0].part - 1.0 / 6.0).abs() < 1e-9);
        // several series: they are the parts, not the points
        let s = chart("Круговая", &[&[1, 2], &[4, 5]]).show(None);
        assert_eq!(s.entries.iter().map(|e| (e.name.as_str(), e.total())).collect::<Vec<_>>(), [("с0", 3.into()), ("с1", 9.into())]);
    }
    #[test]
    fn the_data_choose_the_form() {
        let of = |time: bool, v: &[&[i64]]| { let mut c = chart("Гистограмма", v); c.time = time; let s = c.show(Some(&View::default())); (s.form, s.stacked) };
        assert_eq!(of(true, &[&[1; 6]]), (Form::Column, false));
        assert_eq!(of(true, &[&[1; 7], &[2; 7]]), (Form::Line, false));
        assert_eq!(of(true, &[&[1; 7][..]; 5]), (Form::Column, true));
        assert_eq!(of(true, &[&[1; 7], &[-2; 7]]), (Form::Column, true));
        assert_eq!(of(false, &[&[1, 3, 2]]), (Form::Bar, false));
        assert_eq!(of(false, &[&[1, 3], &[1, 3]]), (Form::Bar, true));
        // the report asks for a form itself
        let c = chart("График", &[&[1, 2]]);
        assert_eq!(c.show(Some(&View::default())).form, Form::Line);
        // a chosen form that cannot show negative sums is columns, and says why
        let c = chart("Гистограмма", &[&[1, 2], &[-1, 2]]);
        let s = c.show(Some(&View { form: Some(Form::Pie), ..Default::default() }));
        assert!(s.form == Form::Column && s.no_form(Form::Pie).is_some() && s.no_share().is_some());
        let s = c.show(Some(&View { form: Some(Form::Line), stacked: true, share: true, ..Default::default() }));
        assert!(!s.stacked && !s.share && s.no_stack().is_some());
        // parts of a whole: the biggest is the first
        assert_eq!(chart("", &[&[1, 3, 2]]).show(Some(&View::default())).points.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["т1", "т2", "т0"]);
    }
    #[test]
    fn many_series_keep_their_colours() {
        let rows: Vec<Vec<i64>> = (0..12).map(|k| vec![100 - k, 1]).collect();
        let mut c = chart("", &rows.iter().map(|r| &r[..]).collect::<Vec<_>>());
        for (k, s) in c.series.iter_mut().enumerate() { s.key = vec![("товар".into(), Plain::Num(k.into()))] }
        c.keys = (0..2).map(|k| vec![("клиент".into(), Plain::Num(k.into()))]).collect();
        let mut v = View::default();
        c.tint(&mut v);
        let s = c.show(Some(&v));
        assert_eq!(s.entries.iter().map(|e| e.color).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6, 7]);
        // what is together knows all it is of
        assert_eq!((s.entries[7].keys[0].len(), s.entries[7].values[1], s.entries[0].keys[1][0].len()), (5, Some(5.into()), 2));
        // the first two are gone: the others are as they were, new ones take the colours that are free
        c.series.drain(..2);
        c.tint(&mut v);
        let s = c.show(Some(&v));
        assert_eq!(s.entries.iter().map(|e| (e.name.as_str(), e.color)).collect::<Vec<_>>(), [("с2", 2), ("с3", 3), ("с4", 4), ("с5", 5), ("с6", 6), ("с7", 0), ("с8", 1), ("Прочие", 7)]);
    }
    #[test]
    fn a_place_on_the_drawing_is_a_number() {
        let c = chart("Гистограмма", &[&[100, 0], &[50, 80]]);
        let s = c.show(None);
        let mut d = s.draw(640.0, 300.0, &PRINT, false);
        let m = d.marks[1].clone();
        assert_eq!((d.hit(&s, m.x + 2.0, 30.0), d.hit(&s, 2.0, 30.0), d.hit(&s, 600.0, 270.0)), (Some(1), None, Some(3)));
        assert_eq!((d.next(0, 1, 0), d.next(0, 0, 1), d.next(0, -1, 0), d.next(3, 5, 0)), (Some(2), Some(1), Some(0), Some(3)));
        d.dim([255; 3], |k| k == 0);
        let fills: Vec<[u8; 3]> = d.shapes.iter().filter_map(|s| if let Shape::Rect { fill, .. } = s { Some(*fill) } else { None }).collect();
        assert!(fills[0] == PRINT.series[0] && fills[1] != PRINT.series[1]);
        // a part of a circle
        let c = chart("Круговая", &[&[1, 3]]);
        let s = c.show(None);
        let d = s.draw(400.0, 300.0, &PRINT, false);
        assert_eq!((d.hit(&s, 230.0, 130.0), d.hit(&s, 170.0, 150.0), d.hit(&s, 5.0, 5.0)), (Some(0), Some(1), None));
    }
    #[test]
    fn areas_stand_on_each_other_without_holes() {
        let mut c = chart("ГрафикСОбластямиСНакоплением", &[&[5, 5, 5], &[5, 5, 5]]);
        c.series[0].values[1] = None;
        let s = c.show(None);
        assert!(s.stacked);
        let d = s.draw(400.0, 300.0, &PRINT, false);
        let areas: Vec<usize> = d.shapes.iter().filter_map(|s| if let Shape::Area { points, .. } = s { Some(points.len()) } else { None }).collect();
        // both go through all points, their lines are above both, and what is not there has no mark
        assert_eq!((areas, d.marks.len()), (vec![6, 6], 5));
        assert!(d.shapes.iter().rposition(|s| matches!(s, Shape::Area { .. })) < d.shapes.iter().position(|s| matches!(s, Shape::Line { width, .. } if *width == 2.0)));
    }
    #[test]
    fn paper_says_what_is_hidden() {
        let mut c = chart("Гистограмма", &[&[1, 2], &[3, 4], &[9, 9]]);
        c.sums = vec!["Сумма".into(), "Количество".into()];
        c.title = "Сумма, Количество".into();
        (c.series[2].sum, c.series[0].own, c.series[1].own) = (1, "Кольцо".into(), "Цепь".into());
        let c = c.with(&View { hidden: ["Цепь".to_string()].into(), ..Default::default() });
        let t: Vec<String> = c.draw(700.0, 250.0).into_iter().filter_map(|s| if let Shape::Text { text, .. } = s { Some(text) } else { None }).collect();
        assert_eq!(t[..3], ["Сумма", "Кольцо", "Скрыто: Цепь"]);
        assert!(c.svg().contains("Скрыто: Цепь") && c.form == Form::Bar);
    }
    #[test]
    fn months_have_short_names() {
        let key = |y, m| vec![("период".to_string(), Plain::Date(crate::value::make_date(y, m, 1, 0, 0, 0)))];
        assert_eq!(months(&[key(2025, 5), key(2025, 6), key(2025, 9)]).unwrap(), ["Май", "Июн", "Сен"]);
        assert_eq!(months(&[key(2025, 12), key(2026, 1)]).unwrap(), ["Дек 25", "Янв 26"]);
        assert_eq!(months(&[key(2025, 1), key(2025, 4)]), None);
    }
}
