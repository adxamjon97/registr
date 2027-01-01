//! A spreadsheet document on paper: where its rows and columns stand and how it is divided into pages. The window, the printer and PDF share it.
use crate::chart::{Chart, Form, Shape};
use crate::face::face;
use crate::picture::Picture;
use crate::sheet::{Cell, Data, Font, Sheet};
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// Pixels of A4, and of its margins. There are 96 of them in an inch.
pub const PAGE: (f32, f32) = (794.0, 1123.0);
pub const EDGE: f32 = 45.0;
/// Pixels in an eighth of a character and in a quarter of a point.
pub(crate) const X: f32 = 0.875;
const Y: f32 = 1.0 / 3.0;
/// Between the border of a cell and its text.
pub const PAD: f32 = 4.0;

/// Free paper above and under a chart.
pub const AIR: (f32, f32) = (4.0, 14.0);

/// The room between the margins of A4 nobody has set up.
fn usual(wide: bool) -> (f32, f32) { let (w, h) = (PAGE.0 - 2.0 * EDGE, PAGE.1 - 2.0 * EDGE); if wide { (h, w) } else { (w, h) } }
/// The width and height of a chart on a page of A4, in its own pixels.
pub fn plot(c: &Chart, wide: bool) -> (f32, f32) { plot_in(c, usual(wide)) }
/// The whole width between the margins; lying bars are as high as they need, but some of the page is left for the table.
fn plot_in(c: &Chart, room: (f32, f32)) -> (f32, f32) {
    (room.0, if c.form == Form::Bar { c.size().1 } else if room.0 > room.1 { 270.0 } else { 256.0 }.min((room.1 - 140.0).max(room.1 / 2.0)))
}
/// A part of a circle of radius `r` with a little paper around it: where its corner stands from the centre, and the angles its arc begins and ends at. Angles are clockwise from the top.
pub fn wedge(r: f32, from: f32, to: f32) -> ((f32, f32), f32, f32) {
    let (a, b) = (from * std::f32::consts::TAU, to * std::f32::consts::TAU);
    let half = (b - a) / 2.0;
    // a thin part gives less of itself
    let gap = (r * half.sin().abs() / 2.0).min(1.0);
    let (far, turn) = (gap / half.sin().abs().max(1e-6), (gap / r.max(0.01)).min(1.0).asin());
    (((a + half).sin() * far, -(a + half).cos() * far), a + turn, b - turn)
}

/// The size of the letters of a cell on paper, in pixels.
pub fn points(c: &Cell) -> f32 { c.style.font.as_ref().map_or(8.0, |f| f.size) * 4.0 / 3.0 }
/// The height of a row that has none: by its texts.
fn height(d: &Data, r: usize) -> f32 {
    let row = &d.rows[r];
    if let Some(h) = row.height { return h * Y }
    row.cells.iter().map(|(c, x)| {
        let size = points(x);
        let lines = if x.style.wrap && !x.style.turned && x.span.1 == 0 {
            let w: f32 = (*c..=c + x.span.0).map(|c| d.col(r, c) * X).sum::<f32>() - 2.0 * PAD - x.style.indent as f32 * 8.0;
            // a little narrower: the window moves some pairs of letters
            face(x.style.font.as_ref().is_some_and(|f| f.bold)).lines(&x.text, Some(w.max(8.0) * 0.98 / size.max(1.0))).len()
        } else { x.text.lines().count() };
        if x.span.1 > 0 { 0.0 } else { lines.max(1) as f32 * size * 1.3 + 3.0 }
    }).fold(45.0 * Y, f32::max)
}
/// The height of a row in the numbers of a file, from pixels of paper.
#[must_use]
pub fn high_in_file(pixels: f32) -> f32 { pixels / Y }
/// Where rows and columns stand, in pixels of paper.
pub struct Lay { /** One more than there are rows. */ pub tops: Vec<f32>, pub lefts: Vec<Arc<Vec<f32>>>, pub wide: f32, cols: usize, /** Groups that may be folded; true: folded. */ pub folds: BTreeMap<usize, bool>, /** Cells that lie under a joined one. */ under: BTreeSet<(usize, usize)>, /** Rows of charts that are seen and how high their drawings are. */ plots: BTreeMap<usize, f32>, /** How wide the drawings are. */ across: f32, /** Pixels of the document in a pixel of a chart: a table may be made smaller on paper, its chart is not. */ pub near: f32, /** The width of a column beyond the last one, in pixels. */ fill: f32 }
impl Lay {
    /// Charts have no room here: the window of a report shows them at another place.
    pub fn of(d: &Data, folded: &BTreeSet<usize>) -> Lay { Lay::build(d, folded, None) }
    /// Each chart stands in its row, as wide as the table, but not narrower than a page.
    pub fn with_charts(d: &Data, folded: &BTreeSet<usize>) -> Lay {
        let mut l = Lay::build(d, folded, Some((usual(false), 1.0)));
        if !l.plots.is_empty() { l.across = l.wide.clamp(PAGE.0 - 2.0 * EDGE, PAGE.1 - 2.0 * EDGE); l.wide = l.wide.max(l.across) }
        l
    }
    /// `charts`: the room for them on a page, and `near`.
    fn build(d: &Data, folded: &BTreeSet<usize>, charts: Option<((f32, f32), f32)>) -> Lay {
        let (across, near) = charts.map_or((0.0, 1.0), |(room, near)| (room.0 * near, near));
        let mut plots = BTreeMap::new();
        let (rows, cols) = d.size();
        let (mut tops, mut folds) = (Vec::with_capacity(rows + 1), BTreeMap::new());
        let (mut y, mut shut) = (0.0, None::<u8>);
        for r in 0..rows {
            tops.push(y);
            let level = d.rows[r].level;
            // what lies under a folded group ends with a row that is not deeper
            if shut.is_some_and(|u| level.is_none_or(|l| l <= u)) { shut = None }
            if let (Some(l), Some(next)) = (level, d.rows.get(r + 1).and_then(|n| n.level)) { if next > l { folds.insert(r, folded.contains(&r)); } }
            if shut.is_some() { continue }
            if folds.get(&r) == Some(&true) { shut = level }
            y += match (&d.rows[r].chart, charts) {
                (Some(c), Some((room, _))) => { let h = plot_in(c, room).1 * near; plots.insert(r, h); h + (AIR.0 + AIR.1) * near }
                _ => height(d, r),
            };
        }
        tops.push(y);
        // rows of one block share their columns
        let mut edges: HashMap<*const Vec<f32>, Arc<Vec<f32>>> = HashMap::new();
        let lefts: Vec<Arc<Vec<f32>>> = (0..rows).map(|r| edges.entry(Rc::as_ptr(&d.rows[r].cols)).or_insert_with(|| { let mut x = 0.0; let mut v = vec![0.0]; for c in 0..cols { x += d.col(r, c) * X; v.push(x) } Arc::new(v) }).clone()).collect();
        // empty columns at the right take no place
        let last = |r: usize| d.rows[r].cells.iter().map(|(c, x)| c + x.span.0 + 1).max().unwrap_or(0).min(cols);
        let mut wide = lefts.iter().enumerate().map(|(r, e)| e[last(r)]).fold(0.0, f32::max);
        let mut under = BTreeSet::new();
        for (r, row) in d.rows.iter().enumerate() { for (c, x) in &row.cells {
            if x.span == (0, 0) || under.contains(&(r, *c)) { continue }
            for (y, row) in d.rows.iter().enumerate().skip(r).take(x.span.1 + 1) { under.extend(row.cells.range(c..=&(c + x.span.0)).map(|k| (y, *k.0)).filter(|k| *k != (r, *c))) }
        } }
        let mut lay = Lay { tops, lefts, wide, cols, folds, under, plots, across, near, fill: if d.width > 0.0 { d.width } else { crate::sheet::WIDTH } * X };
        // a picture may go to the right of the last cell
        for p in &d.pictures { wide = wide.max(lay.frame(p)[2]) }
        lay.wide = wide;
        lay
    }
    pub fn high(&self, r: usize) -> f32 { self.tops[r + 1] - self.tops[r] }
    pub fn rows(&self) -> usize { self.tops.len() - 1 }
    /// The left, top, right and bottom of the chart in this row.
    pub fn plot(&self, r: usize) -> Option<[f32; 4]> { self.plots.get(&r).map(|h| { let y = self.tops[r] + AIR.0 * self.near; [0.0, y, self.across, y + h] }) }
    /// Charts in these rows: their places and what is drawn there, `near` times bigger.
    pub fn drawings<'a>(&'a self, d: &'a Data, rows: std::ops::Range<usize>) -> impl Iterator<Item = ([f32; 4], Vec<Shape>)> + 'a {
        rows.filter_map(|r| { let q = self.plot(r)?; Some((q, d.rows[r].chart.as_ref()?.draw((q[2] - q[0]) / self.near, (q[3] - q[1]) / self.near))) })
    }
    /// Whether a joined cell covers this one: nothing of it is seen.
    pub fn covered(&self, r: usize, c: usize) -> bool { self.under.contains(&(r, c)) }
    /// The left, top, right and bottom of a cell with the ones joined to it.
    pub fn place(&self, r: usize, c: usize, span: (usize, usize)) -> [f32; 4] {
        let e = &self.lefts[r];
        [e[c.min(self.cols)], self.tops[r], e[(c + span.0 + 1).min(self.cols)], self.tops[(r + span.1 + 1).min(self.rows())]]
    }
    /// The columns most rows share: the edges of the document as a whole. Among equals, the widest.
    pub fn main(&self) -> Arc<Vec<f32>> {
        let mut seen: Vec<(Arc<Vec<f32>>, usize)> = vec![];
        for e in &self.lefts { match seen.iter_mut().find(|s| Arc::ptr_eq(&s.0, e) || s.0[..] == e[..]) { Some(s) => s.1 += 1, None => seen.push((e.clone(), 1)) } }
        seen.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.last().unwrap_or(&0.0).total_cmp(b.0.last().unwrap_or(&0.0)))).map_or_else(|| Arc::new(vec![0.0]), |s| s.0)
    }
    fn edges(&self, r: usize) -> &[f32] { self.lefts.get(r.min(self.rows().saturating_sub(1))).map_or(&[0.0], |e| e) }
    /// The left edge of a column of a row; beyond the last column the columns are of the usual width. Beyond the last row the rows are 15 pixels high.
    fn x_of(&self, r: usize, c: usize) -> f32 { let e = self.edges(r); if c < e.len() { e[c] } else { e[e.len() - 1] + (c + 1 - e.len()) as f32 * self.fill } }
    fn y_of(&self, r: usize) -> f32 { if r < self.tops.len() { self.tops[r] } else { self.tops[self.tops.len() - 1] + (r + 1 - self.tops.len()) as f32 * 15.0 } }
    /// The frame of a picture: left, top, right and bottom. Its rows and columns may be beyond the document.
    pub fn frame(&self, p: &Picture) -> [f32; 4] {
        let (x0, y0) = (self.x_of(p.rows.0, p.cols.0) + p.offset[0], self.y_of(p.rows.0) + p.offset[1]);
        let (x1, y1) = (self.x_of(p.rows.1, p.cols.1) + p.offset[2], self.y_of(p.rows.1) + p.offset[3]);
        [x0, y0, x1.max(x0), y1.max(y0)]
    }
    /// Where the row begins that a picture is anchored to: above it lie rows of another part of the document.
    pub fn top(&self, p: &Picture) -> f32 { self.y_of(p.rows.0) }
    /// How high the document is with the pictures that go on under its last row.
    pub fn deep(&self, d: &Data) -> f32 { d.pictures.iter().filter(|p| p.seen()).map(|p| self.frame(p)[3]).fold(self.tops[self.rows()], f32::max) }
    /// Anchors a picture to the cells under the corners of `q`.
    pub fn anchor(&self, p: &mut Picture, q: [f32; 4]) {
        let row_at = |y: f32| { let r = self.tops.partition_point(|t| *t <= y).saturating_sub(1).min(self.rows()); (r, y - self.tops[r]) };
        let col_at = |r: usize, x: f32| { let e = self.edges(r); let c = e.partition_point(|v| *v <= x).saturating_sub(1).min(self.cols); (c, x - e[c]) };
        let ((r0, dy0), (r1, dy1)) = (row_at(q[1]), row_at(q[3].max(q[1])));
        let ((c0, dx0), (c1, dx1)) = (col_at(r0, q[0]), col_at(r1, q[2].max(q[0])));
        (p.rows, p.cols, p.offset) = ((r0, r1), (c0, c1), [dx0, dy0, dx1, dy1]);
    }
}

/// Rows of the header that every page repeats: those with a frame just above the first row that moves.
fn head(d: &Data, fixed: usize) -> std::ops::Range<usize> {
    let fixed = fixed.min(d.rows.len());
    let framed = |r: usize| d.rows[r].cells.values().any(|c| c.style.border.iter().any(|b| b.is_some_and(|w| w > 0)));
    (0..fixed).rev().take_while(|r| framed(*r)).last().unwrap_or(fixed)..fixed
}
/// How wide a document is, in pixels: the same as `Lay` says, without the rest of it.
fn width(d: &Data) -> f32 {
    if !d.pictures.is_empty() { return Lay::of(d, &Default::default()).wide }
    let cols = d.size().1;
    let mut edges: HashMap<*const Vec<f32>, Vec<f32>> = HashMap::new();
    (0..d.rows.len()).map(|r| {
        let last = d.rows[r].cells.iter().map(|(c, x)| c + x.span.0 + 1).max().unwrap_or(0).min(cols);
        edges.entry(Rc::as_ptr(&d.rows[r].cols)).or_insert_with(|| { let mut x = 0.0; let mut v = vec![0.0]; for c in 0..cols { x += d.col(r, c) * X; v.push(x) } v })[last]
    }).fold(0.0, f32::max)
}
/// How a page lies when nobody has turned it: as the document says, else on its side for a table that is wider than a page.
pub fn turned(s: &Sheet) -> bool { lies(s, || width(&s.data.borrow())) }
/// The same on the paper a person has chosen.
pub fn turned_on(s: &Sheet, by: &Setup) -> bool { lies_on(s, by, || width(&s.data.borrow())) }
fn lies(s: &Sheet, width: impl FnOnce() -> f32) -> bool { lies_on(s, &Setup::default(), width) }
fn lies_on(s: &Sheet, by: &Setup, width: impl FnOnce() -> f32) -> bool {
    if let Some(Value::Sys(_, v)) = s.props.borrow().get("ориентациястраницы") { return &**v == "Ландшафт" }
    // paper of one's own size lies as it was given
    let p = Paper::set(s, false, by);
    p.name != "Custom" && width() > p.room().0 * 1.15
}

/// Names of paper, its width and height in millimetres and its number in Windows.
pub const SIZES: [(&str, f32, f32, i64); 6] = [("A4", 210.0, 297.0, 9), ("A5", 148.0, 210.0, 11), ("A3", 297.0, 420.0, 8), ("A6", 105.0, 148.0, 70), ("Letter", 215.9, 279.4, 1), ("Legal", 215.9, 355.6, 5)];
/// Pixels and points in a millimetre.
pub(crate) const MM: f32 = 96.0 / 25.4;
/// The name of paper by its number in Windows.
pub(crate) fn paper_name(n: i64) -> Option<&'static str> { SIZES.iter().find(|s| s.3 == n).map(|s| s.0) }
#[cfg(windows)]
pub(crate) fn paper_number(name: &str) -> i16 { SIZES.iter().find(|s| s.0 == name).map_or(9, |s| s.3 as i16) }
/// Three texts above or under the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Band { pub texts: [String; 3], pub font: Font, /** The first page that has it. */ pub from: usize }
/// A line of a band on its page. `x`: its left edge, its middle or its right edge by `side` (0, 1, 2); `y`: its top. In pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub text: String, pub x: f32, pub y: f32, pub side: usize, pub font: Font }
/// Paper of a document as it lies: pixels, margins at the left, top, right and bottom.
#[derive(Clone, Debug)]
pub struct Paper {
    pub name: &'static str, pub mm: (f32, f32), pub size: (f32, f32), pub edge: [f32; 4], /** Above and under the table. `None` under it: the number of the page. */ pub bands: [Option<Band>; 2],
    /** From the edge of paper to the bands. */ far: [f32; 2], /** Nobody has said what is under the table. */ numbers: bool, scale: Option<f32>, fit: bool,
}
impl Band {
    fn of(v: &Value) -> Option<Band> {
        let Value::Obj(o) = v else { return None };
        let crate::objects::Obj::Band(o) = &**o else { return None };
        let crate::objects::Obj::Struct(s) = &**o else { return None };
        let s = s.borrow();
        let get = |n: &str| s.iter().find(|x| &*x.low == n).map(|x| &x.value);
        let text = |n| match get(n) { Some(Value::Str(t)) => t.to_string(), _ => String::new() };
        if !matches!(get("выводить"), Some(Value::Bool(true))) { return None }
        Some(Band {
            texts: [text("текстслева"), text("текствцентре"), text("текстсправа")], font: match get("шрифт") { Some(Value::Sys(_, f)) => crate::sheet::font_of(f).unwrap_or_default(), _ => Font::default() },
            from: match get("начальнаястраница") { Some(Value::Num(n)) => rust_decimal::prelude::ToPrimitive::to_usize(n).unwrap_or(1), _ => 1 },
        })
    }
    fn line(&self) -> f32 { self.font.size * 4.0 / 3.0 * 1.25 }
    fn high(&self) -> f32 { self.texts.iter().map(|t| t.lines().count()).max().unwrap_or(0) as f32 * self.line() }
}
/// How big a document is on paper: as wide as the paper lets it be, or in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale { Fit, Percent(u16) }
/// What a person has set up for this printing: it goes before what the document says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup { /** A name from `SIZES`; any other is the paper of the document. */ pub paper: Option<String>, pub scale: Option<Scale> }
/// Pages by a text like «1-3, 5», from 0 and in their order; an empty one means all of them. «4-» goes to the end.
pub fn picked(t: &str, all: usize) -> Vec<usize> {
    if t.chars().all(|c| !c.is_ascii_digit()) { return if t.trim().is_empty() { (0..all).collect() } else { vec![] } }
    let mut on = vec![false; all];
    for p in t.split([',', ';', ' ']).filter(|p| !p.is_empty()) {
        let num = |t: &str, no: usize| if t.is_empty() { Some(no) } else { t.parse::<usize>().ok() };
        let (a, b) = match p.split_once(['-', '–']) { Some(("", "")) => continue, Some((a, b)) => (num(a, 1), num(b, all)), None => (num(p, 1), num(p, 1)) };
        let (Some(a), Some(b)) = (a, b) else { continue };
        for k in a.min(b).max(1)..=a.max(b).min(all) { on[k - 1] = true }
    }
    (0..all).filter(|k| on[*k]).collect()
}
impl Paper {
    pub fn of(s: &Sheet, wide: bool) -> Paper { Paper::set(s, wide, &Setup::default()) }
    /// What was said of the scale. `None`: nothing.
    pub fn scale(&self) -> Option<Scale> { if self.fit { Some(Scale::Fit) } else { self.scale.map(|k| Scale::Percent((k * 100.0).round() as u16)) } }
    fn set(s: &Sheet, wide: bool, by: &Setup) -> Paper {
        let p = s.props.borrow();
        let num = |n: &str| match p.get(n) { Some(Value::Num(x)) => rust_decimal::prelude::ToPrimitive::to_f32(x).filter(|x| *x >= 0.0), _ => None };
        // «А» is often typed in Russian, and a size may follow the name
        let said = match p.get("размерстраницы") { Some(Value::Str(t)) => t.trim().split([' ', '(']).next().unwrap_or("").to_uppercase().replace('А', "A"), _ => String::new() };
        let own = num("ширинастраницы").zip(num("высотастраницы")).filter(|x| x.0 >= 10.0 && x.1 >= 10.0).map(|(w, h)| ("Custom", w.min(5000.0), h.min(5000.0)));
        let known = by.paper.as_ref().and_then(|n| SIZES.iter().find(|x| x.0 == n)).or_else(|| SIZES.iter().find(|x| x.0.to_uppercase() == said)).map(|x| (x.0, x.1, x.2));
        let (name, w, h) = known.or(own).unwrap_or(("A4", 210.0, 297.0));
        let mm = if wide { (h, w) } else { (w, h) };
        let size = ((mm.0 * MM).round(), (mm.1 * MM).round());
        let side = |n: &str, all: f32| num(n).map_or(EDGE, |x| x * MM).min(all * 0.45);
        let mut edge = [side("полеслева", size.0), side("полесверху", size.1), side("полесправа", size.0), side("полеснизу", size.1)];
        let bands = ["верхнийколонтитул", "нижнийколонтитул"].map(|n| p.get(n).and_then(Band::of));
        let far = ["размерколонтитуласверху", "размерколонтитуласнизу"].map(|n| (num(n).unwrap_or(10.0) * MM).min(size.1 * 0.3));
        // the table begins where the texts end, if the margin is not enough for them
        for (k, b) in bands.iter().enumerate() { if let Some(b) = b { let at = 1 + 2 * k; edge[at] = edge[at].max(far[k] + b.high() + 4.0).min(size.1 * 0.45) } }
        let (scale, fit) = match by.scale { Some(Scale::Fit) => (None, true), Some(Scale::Percent(k)) => (Some(k as f32), false), None => (num("масштабпечати"), s.flag("автомасштаб")) };
        Paper { name, mm, size, edge, bands, far, numbers: !p.contains_key("нижнийколонтитул"), scale: scale.filter(|x| *x > 0.0).map(|x| (x / 100.0).clamp(0.1, 4.0)), fit }
    }
    /// The width and height between the margins.
    pub fn room(&self) -> (f32, f32) { (self.size.0 - self.edge[0] - self.edge[2], self.size.1 - self.edge[1] - self.edge[3]) }
    /// How big a document of this width is on this paper when it is not cut into strips.
    fn whole(&self, width: f32) -> Option<f32> {
        let need = self.room().0 / width.max(1.0);
        match self.scale { _ if self.fit => Some(need.clamp(0.1, 1.0)), Some(k) => (need >= k * 0.999).then_some(k), None => (need >= 0.5).then_some(need.clamp(0.25, 1.0)) }
    }
    /// What stands above and under the table of a page: `page` of `all`, printed at `now`.
    pub fn marks(&self, page: usize, all: usize, now: i64) -> Vec<Mark> {
        let mut out = vec![];
        let x = |side: usize| match side { 0 => self.edge[0], 1 => (self.edge[0] + self.size.0 - self.edge[2]) / 2.0, _ => self.size.0 - self.edge[2] };
        for (k, b) in self.bands.iter().enumerate() {
            let Some(b) = b.as_ref().filter(|b| page >= b.from) else { continue };
            for (side, t) in b.texts.iter().enumerate() {
                let t = fill(t, page, all, now);
                let top = if k == 0 { self.far[0] } else { self.size.1 - self.far[1] - t.lines().count() as f32 * b.line() };
                for (n, l) in t.lines().enumerate().filter(|l| !l.1.trim().is_empty()) { out.push(Mark { text: l.into(), x: x(side), y: top + n as f32 * b.line(), side, font: b.font.clone() }) }
            }
        }
        let (f, size) = (face(false), Font::default().size * 4.0 / 3.0);
        if self.numbers && self.edge[3] >= size * 1.3 { out.push(Mark { text: format!("{page} из {all}"), x: x(2), y: self.size.1 - self.edge[3] / 2.0 - (f.up + f.down) / 2.0 * size, side: 2, font: Font::default() }) }
        out
    }
}
/// A text with the number of its page and the time in it.
fn fill(t: &str, page: usize, all: usize, now: i64) -> String {
    let (mut o, mut t) = (String::new(), t);
    while let Some((head, tail)) = t.split_once("[&") {
        o.push_str(head);
        let Some((name, rest)) = tail.split_once(']') else { o.push_str("[&"); t = tail; continue };
        match name.trim().to_lowercase().as_str() {
            "номерстраницы" | "pagenumber" => o.push_str(&page.to_string()), "страницвсего" | "pagestotal" => o.push_str(&all.to_string()),
            "дата" | "date" => o.push_str(&crate::value::date_text(now, "dd.MM.yyyy")), "время" | "time" => o.push_str(&crate::value::date_text(now, "HH:mm:ss")),
            _ => { o.push_str("[&"); o.push_str(name); o.push(']') }
        }
        t = rest;
    }
    o + t
}

/// Puts rows on pages one after another: the only place that decides where a page ends.
struct Flow { room: f32, head: std::ops::Range<usize>, /** Rows every page begins with and their height. */ again: Vec<usize>, top: f32, /** The document asks for it: after its own breaks, too. */ each: bool, rows: Vec<usize>, all: Vec<Vec<usize>>, y: f32, /** A page began with a chart: the header stands under it. */ late: bool, /** Pages before these rows. */ before: bool }
impl Flow {
    fn new(s: &Sheet, d: &Data, room: f32, high: impl Fn(usize) -> f32) -> Flow {
        let own = repeated(s, d, "повторятьприпечатистроки").and_then(|a| a.rows).map(|r| r.0.min(d.rows.len())..(r.1 + 1).min(d.rows.len())).filter(|r| !r.is_empty());
        let (head, each) = match own { Some(r) => (r, true), None => (head(d, s.number("фиксациясверху")), false) };
        let top: f32 = head.clone().map(high).sum();
        // a header as high as a half of the page is not repeated
        let again = if top < room / 2.0 { head.clone().collect() } else { vec![] };
        Flow { room, head, top: if again.is_empty() { 0.0 } else { top }, again, each, rows: vec![], all: vec![], y: 0.0, late: false, before: false }
    }
    fn end(&mut self) { self.all.push(std::mem::take(&mut self.rows)); (self.y, self.late) = (0.0, false) }
    /// Whether rows of this height go on the page there is.
    fn fits(&self, high: f32) -> bool { self.y + high <= self.room }
    /// `forced`: the page before ended because the document said so.
    fn put(&mut self, r: usize, high: f32, chart: bool, forced: &mut bool) {
        if high > 0.0 {
            let due = self.late && !chart;
            if !self.fits(high + if due { self.top } else { 0.0 }) && !self.rows.is_empty() { self.end(); *forced = false }
            if self.rows.is_empty() && (!self.all.is_empty() || self.before) && r >= self.head.end && !self.again.is_empty() && (self.each || !*forced) {
                if chart { self.late = true } else { self.rows.extend(&self.again); self.y = self.top }
            } else if self.late && !chart { self.rows.extend(&self.again); self.y += self.top; self.late = false }
            self.rows.push(r);
            self.y += high;
        }
    }
    fn run(&mut self, d: &Data, from: usize, high: impl Fn(usize) -> f32, chart: impl Fn(usize) -> bool) {
        self.before = from > 0;
        let mut forced = from > 0;
        for r in from..d.rows.len() {
            self.put(r, high(r), chart(r), &mut forced);
            if d.rows[r].page && !self.rows.is_empty() { self.end(); forced = true }
        }
    }
}
/// Rows or columns a document wants on every page.
fn repeated(s: &Sheet, d: &Data, prop: &str) -> Option<crate::sheet::Area> { match s.props.borrow().get(prop) { Some(Value::Str(t)) => d.find(t), _ => None } }
/// `ПроверитьВывод`: whether these areas, put one after another, stay on the page that is being filled.
pub(crate) fn may_put(s: &Sheet, more: &[Data]) -> bool {
    let d = s.data.borrow();
    let wide = more.iter().map(width).fold(width(&d), f32::max);
    let paper = Paper::of(s, lies(s, || wide));
    let k = paper.whole(wide).unwrap_or(paper.scale.unwrap_or(1.0));
    let (room, near) = (paper.room(), 1.0 / k);
    let high = |d: &Data, r: usize| match &d.rows[r].chart { Some(c) => (plot_in(c, room).1 + AIR.0 + AIR.1) * near, None => height(d, r) };
    let from = d.rows.iter().rposition(|r| r.page).map_or(0, |r| r + 1);
    let mut f = Flow::new(s, &d, room.1 * near, |r| high(&d, r));
    f.run(&d, from, |r| high(&d, r), |r| d.rows[r].chart.is_some());
    // the next page would begin with the header
    if f.rows.is_empty() && f.before && f.each && from >= f.head.end { f.y = f.top }
    f.fits(more.iter().map(|x| (0..x.rows.len()).map(|r| high(x, r)).sum::<f32>()).sum::<f32>() - 0.01)
}
/// `ПроверитьПрисоединение`: whether these areas, joined one after another from the column `left` on, stay on the paper.
pub(crate) fn may_join(s: &Sheet, left: usize, more: &[Data]) -> bool {
    let d = s.data.borrow();
    let paper = Paper::of(s, lies(s, || width(&d)));
    if paper.fit { return true }
    let at = |c: usize| (0..c).map(|c| d.col(d.rows.len().max(1) - 1, c) * X).sum::<f32>();
    let from = d.breaks.iter().rev().find(|b| **b < left).map_or(0, |b| b + 1);
    (at(left) - at(from) + more.iter().map(width).sum::<f32>()) * paper.scale.unwrap_or(1.0) <= paper.room().0 + 0.01
}
/// The columns of a document between `x0` and `x1` pixels as a document of their own, with the columns `fixed` before them when they are not among them.
/// A cell that begins before `x0` is not here: it is on the strip before, cut at its edge.
pub fn strip(d: &Data, x0: f32, x1: f32, fixed: std::ops::Range<usize>) -> Data {
    let lay = Lay::of(d, &Default::default());
    let mut out = Data { rows: Vec::with_capacity(d.rows.len()), names: vec![], width: d.width, ..Default::default() };
    let mut sets: HashMap<*const Vec<f32>, (Rc<Vec<f32>>, usize, usize, usize, bool)> = HashMap::new();
    for (r, row) in d.rows.iter().enumerate() {
        let (cols, first, last, base, again) = sets.entry(Rc::as_ptr(&row.cols)).or_insert_with(|| {
            let e = &lay.lefts[r];
            let first = e.partition_point(|v| *v < x0 - 0.01).min(lay.cols);
            let last = if x1.is_finite() { e.partition_point(|v| *v < x1 - 0.01).min(lay.cols).max(first) } else { lay.cols };
            let again = first > 0 && first >= fixed.end;
            let mut v: Vec<f32> = if again { fixed.clone().map(|c| d.col(r, c)).collect() } else { vec![] };
            let spacer = e[first] - x0;
            if spacer > 0.01 { v.push(spacer / X) }
            let base = v.len();
            v.extend((first..last).map(|c| d.col(r, c)));
            (Rc::new(v), first, last, base, again)
        }).clone();
        let mut cells = crate::cells::Cells::default();
        for (c, x) in &row.cells {
            if again && fixed.contains(c) { let mut x = x.clone(); x.span.0 = x.span.0.min(fixed.end - 1 - c); cells.insert(c - fixed.start, x); }
            else if (first..last).contains(c) { let mut x = x.clone(); x.span.0 = x.span.0.min(last - 1 - c); cells.insert(base + c - first, x); }
        }
        out.rows.push(crate::sheet::Row { cells, height: row.height, cols, page: row.page, level: row.level, chart: row.chart.clone().filter(|_| x0 <= 0.5) });
        for p in d.pictures.iter().filter(|p| p.rows.0 == r && (first..last).contains(&p.cols.0)) {
            let mut p = p.clone();
            let end = if p.cols.1 > last { p.offset[2] = 0.0; last } else { p.cols.1 };
            p.cols = (base + p.cols.0 - first, base + end - first);
            out.pictures.push(p);
        }
    }
    out
}
/// The document with empty rows under a chart that goes on after the last one: it needs paper, too.
fn roomy(d: &Data) -> Option<Data> {
    if !d.pictures.iter().any(|p| p.gantt.is_some()) { return None }
    let lay = Lay::with_charts(d, &Default::default());
    let more = ((lay.deep(d) - lay.tops[lay.rows()]) / 15.0).ceil().max(0.0) as usize;
    let mut d = d.clone();
    let cols = d.rows.last().map(|r| r.cols.clone()).unwrap_or_default();
    d.rows.extend((0..more).map(|_| crate::sheet::Row { cols: cols.clone(), height: Some(45.0), ..Default::default() }));
    Some(d)
}
/// A page `p` made of `rows` with its part of a chart: one that is cut by the end of a page goes on at the next one, in its own size.
fn going_on(mut p: Data, g: &Picture, lay: &Lay, rows: &[usize]) -> Data {
    let q = lay.frame(g);
    let Some(k) = rows.iter().position(|r| *r >= g.rows.0 && lay.tops[*r + 1] > q[1] && lay.tops[*r] < q[3]) else { return p };
    let y = lay.tops[rows[k]];
    let mut g = g.clone();
    (g.rows, g.offset[1], g.offset[3]) = ((k, k), q[1] - y, q[3] - y);
    p.pictures.push(g);
    p
}
/// A document divided into pages. `wide`: they lie on their side, `scale`: how big things are on them.
pub struct Paged { pub wide: bool, pub scale: f32, pub pages: Vec<(Data, Lay)>, /** How many pages stand side by side. */ pub across: usize, pub paper: Paper, /** When it was printed. */ pub now: i64, /** The only pages that go to a printer or into a file, from 0. Empty: all. */ pub only: Vec<usize> }
impl Paged {
    /// The width and height of a page.
    pub fn size(&self) -> (f32, f32) { self.paper.size }
    /// Texts above and under the table of a page, from 0.
    pub fn marks(&self, page: usize) -> Vec<Mark> { self.paper.marks(page + 1, self.pages.len(), self.now) }
    /// Pages that are printed.
    pub fn given(&self) -> Vec<usize> { if self.only.is_empty() { (0..self.pages.len()).collect() } else { self.only.iter().copied().filter(|k| *k < self.pages.len()).collect() } }
    pub fn of(s: &Sheet, wide: bool) -> Paged { Paged::set(s, wide, &Setup::default()) }
    pub fn set(s: &Sheet, wide: bool, by: &Setup) -> Paged {
        let held = s.data.borrow();
        let own = roomy(&held);
        let d = own.as_ref().unwrap_or(&held);
        let lay = Lay::of(&d, &s.folded.borrow());
        let has = d.rows.iter().any(|r| r.chart.is_some());
        let paper = Paper::set(s, wide, by);
        let (page_w, page_h) = paper.room();
        // on such paper this much of the document stands side by side
        let room_w = page_w / paper.scale.filter(|_| !paper.fit).unwrap_or(1.0);
        let mut out = Paged { wide, scale: 1.0, pages: vec![], across: 1, paper, now: crate::value::now(), only: vec![] };
        let edges = lay.main();
        // the columns at the left that each strip repeats, if they leave room for the rest
        let last = edges.len() - 1;
        let mut fixed = repeated(s, &d, "повторятьприпечатиколонки").and_then(|a| a.cols).map_or(0..s.number("фиксацияслева").min(last), |c| c.0.min(last)..(c.1 + 1).min(last));
        let mut fixed_w = edges[fixed.end] - edges[fixed.start];
        if fixed_w > room_w / 2.0 { (fixed, fixed_w) = (0..0, 0.0) }
        // a strip that begins before their end has no need of them
        let own = |x0: f32| if x0 > 0.5 && x0 >= edges[fixed.end] - 0.01 { fixed_w } else { 0.0 };
        let breaks: Vec<f32> = d.breaks.iter().filter_map(|c| edges.get(c + 1)).copied().filter(|x| *x > 0.5 && *x < lay.wide - 0.5).collect();
        // strips of columns, in pixels; the last goes on to the right edge
        let mut strips: Vec<(f32, f32)> = vec![];
        let gantts: Vec<&Picture> = d.pictures.iter().filter(|p| p.gantt.is_some()).collect();
        // a chart is not cut into strips: the page is made smaller
        let whole = out.paper.whole(lay.wide).or_else(|| (!gantts.is_empty() && d.breaks.is_empty()).then(|| (page_w / lay.wide.max(1.0)).min(1.0)));
        if !breaks.is_empty() {
            let mut x0 = 0.0;
            for b in breaks { strips.push((x0, b)); x0 = b }
            strips.push((x0, f32::INFINITY));
        } else if whole.is_some() {
            // a table a little wider than a page is made smaller, so no column is lost
            strips.push((0.0, f32::INFINITY));
        } else {
            let mut x0 = 0.0;
            while x0 < lay.wide - 0.5 {
                let avail = room_w - own(x0) + 0.01;
                let next: Vec<f32> = edges.iter().copied().filter(|e| *e > x0 + 0.5).collect();
                let e = next.iter().copied().filter(|e| e - x0 <= avail).last().or(next.first().copied()).unwrap_or(lay.wide);
                if e >= lay.wide - 0.5 || next.is_empty() { strips.push((x0, f32::INFINITY)); break }
                strips.push((x0, e));
                x0 = e;
            }
        }
        // the widest strip must fit
        let most = out.paper.scale.filter(|_| !out.paper.fit).unwrap_or(1.0);
        out.scale = if strips.len() > 1 { strips.iter().map(|(a, b)| { let width = if b.is_finite() { b - a } else { lay.wide - a }; page_w / (width + own(*a)).max(1.0) }).fold(most, f32::min).max(0.1) } else { whole.unwrap_or_else(|| (page_w / lay.wide.max(1.0)).clamp(0.1, 1.0)) };
        let charts = Some(((page_w, page_h), 1.0 / out.scale));
        let lay = if has { Lay::build(&d, &s.folded.borrow(), charts) } else { lay };
        let mut flow = Flow::new(s, &d, page_h / out.scale, |r| lay.high(r));
        flow.run(&d, 0, |r| lay.high(r), |r| lay.plot(r).is_some());
        if !flow.rows.is_empty() || flow.all.is_empty() { flow.end() }
        let all = flow.all;
        out.across = strips.len();
        // pages go down a strip, then to the next strip
        for (x0, x1) in strips {
            for rows in &all {
                let mut p = crate::sheet_out::part(&d, rows, |r| if lay.plot(r).is_some() { 0.0 } else { lay.high(r) * 3.0 });
                p.pictures.retain(|x| x.gantt.is_none());
                let p = gantts.iter().fold(p, |p, g| going_on(p, g, &lay, rows));
                let p = if x0 > 0.5 || x1.is_finite() { strip(&p, x0, x1, fixed.clone()) } else { p };
                let l = Lay::build(&p, &Default::default(), charts);
                out.pages.push((p, l));
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::Series;
    use crate::sheet::{Row, Style};
    /// A name, a chart, a header with a frame and lines of 20 pixels, each cell 63 pixels wide.
    fn doc(kind: &str, points: usize, lines: usize, cols: usize) -> Sheet {
        let style = Rc::new(Style { border: [Some(1); 4], ..Default::default() });
        let row = |t: &str, style: &Rc<Style>| Row { cells: (0..cols).map(|c| (c, Cell { text: t.into(), style: style.clone(), ..Default::default() })).collect(), height: Some(60.0), ..Default::default() };
        let chart = Chart::new(kind, "Продажи".into(), (0..points).map(|p| format!("т{p}")).collect(), vec![Series { name: "с".into(), values: vec![Some(5.into()); points], sum: 0, own: String::new(), key: vec![] }]);
        let mut rows = vec![row("Отчёт", &Default::default()), Row { chart: Some(Rc::new(chart)), height: Some(0.0), ..Default::default() }, row("Шапка", &style)];
        rows.extend((0..lines).map(|k| row(&k.to_string(), &style)));
        let s = Sheet::new(Data { rows, ..Default::default() });
        s.props.borrow_mut().insert("фиксациясверху", Value::int(3));
        s
    }
    fn first(p: &Paged, page: usize) -> Vec<&str> { p.pages[page].0.rows.iter().map(|r| r.cells.get(&0).map_or("", |c| &c.text)).collect() }
    #[test]
    fn a_chart_has_its_room_everywhere_but_in_the_window_of_a_report() {
        let s = doc("Гистограмма", 3, 5, 2);
        let d = s.data.borrow();
        let l = Lay::of(&d, &Default::default());
        assert_eq!((l.high(1), l.plot(1), l.tops[2], l.wide), (0.0, None, 20.0, 126.0));
        let l = Lay::with_charts(&d, &Default::default());
        assert_eq!((l.high(1), l.plot(1), l.plot(2), l.tops[2], l.wide), (274.0, Some([0.0, 24.0, 704.0, 280.0]), None, 294.0, 704.0));
        assert_eq!(l.place(2, 1, (0, 0)), [63.0, 294.0, 126.0, 314.0]);
        // bars that lie are as high as they need, but a page is not theirs alone
        let bars = |n: usize, wide| plot(doc("ГистограммаГоризонтальная", n, 0, 1).data.borrow().rows[1].chart.as_ref().unwrap(), wide).1;
        assert!(bars(3, false) < bars(9, false) && bars(200, false) == 893.0 && bars(200, true) == 564.0);
    }
    #[test]
    fn a_page_does_not_cut_a_chart_and_a_small_table_does_not_make_it_small() {
        let s = doc("Гистограмма", 3, 60, 2);
        let p = Paged::of(&s, false);
        // 1033 pixels: the name, the chart, the header and 35 lines; the next page has the header and no chart
        assert_eq!(p.pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [38, 26]);
        assert_eq!((&first(&p, 0)[..4], &first(&p, 1)[..2]), (&["Отчёт", "", "Шапка", "0"][..], &["Шапка", "35"][..]));
        assert_eq!((p.pages[0].1.plot(1), p.pages[0].1.tops[2]), (Some([0.0, 24.0, 704.0, 280.0]), 294.0));
        // a table of 30 columns is made smaller, the chart keeps its size on paper
        let s = doc("Гистограмма", 3, 60, 30);
        assert!(turned(&s));
        let p = Paged::of(&s, true);
        let [x, y, x2, y2] = p.pages[0].1.plot(1).unwrap().map(|x| x * p.scale);
        assert!(p.scale < 0.6 && (x2 - x - 1033.0).abs() < 0.01 && (y2 - y - 270.0).abs() < 0.01);
        assert!(p.pages.iter().all(|(_, l)| l.tops[l.rows()] * p.scale <= 704.01));
        // a folded group hides its chart
        let mut d = s.data.borrow_mut();
        (d.rows[0].level, d.rows[1].level) = (Some(0), Some(1));
        assert_eq!(Lay::with_charts(&d, &[0].into()).plot(1), None);
    }
    #[test]
    fn a_chart_that_does_not_fit_goes_whole_to_the_next_page_and_the_header_under_it() {
        let s = doc("Гистограмма", 3, 60, 2);
        // the chart after 45 lines: 940 pixels are taken
        { let mut d = s.data.borrow_mut(); let c = d.rows.remove(1); d.rows.insert(47, c); }
        s.props.borrow_mut().insert("фиксациясверху", Value::int(2));
        let p = Paged::of(&s, false);
        assert_eq!(p.pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [47, 17]);
        assert_eq!(first(&p, 1)[..3], ["", "Шапка", "45"]);
        assert_eq!(p.pages[1].1.plot(0), Some([0.0, 4.0, 704.0, 260.0]));
    }
    #[test]
    fn a_browser_and_excel_get_the_same_document() {
        let s = doc("Гистограмма", 3, 60, 30);
        let p = Paged::of(&s, true);
        let h = crate::sheet_out::paper(&p.pages.iter().map(|p| &p.0).collect::<Vec<_>>(), "Отчёт", true, p.scale);
        // the page is made smaller as a whole, so the drawing is as much bigger in it
        assert_eq!((h.matches("<svg ").count(), h.matches("viewBox=\"0 0 1033 270\"").count()), (1, 1));
        assert!(h.contains(&format!("width=\"{:.2}\"", 1033.0 / p.scale)) && h.find("Отчёт</td>") < h.find("<svg ") && h.find("<svg ") < h.find("Шапка"));
        // rows of a file keep their numbers, that of the chart has its room
        let x = crate::sheet_out::save_sheet(&s, "XLSX", "").unwrap();
        assert!(x.starts_with(b"PK") && x.windows(13).any(|w| w == b"<row r=\"2\" ht") && x.windows(20).any(|w| w == b"xl/charts/chart1.xml"));
    }
    #[test]
    fn parts_of_a_circle_have_paper_between_them() {
        let ((x, y), a, b) = wedge(100.0, 0.0, 0.25);
        assert!((x - 1.0).abs() < 1e-3 && (y + 1.0).abs() < 1e-3 && (a - 0.01).abs() < 1e-3 && (b - 1.5608).abs() < 1e-3);
        // more than a half: the corner is on the side of the part; a very thin one is not lost
        let ((x, y), ..) = wedge(100.0, 0.0, 0.75);
        assert!((x - 1.0).abs() < 1e-3 && (y - 1.0).abs() < 1e-3);
        let (at, a, b) = wedge(100.0, 0.5, 0.501);
        assert!(b > a && at.0.hypot(at.1) <= 51.0);
    }
}
#[cfg(test)]
mod strips {
    use super::*;
    use crate::sheet::{Row, Style};
    fn cell(t: &str) -> Cell { Cell { text: t.into(), style: Rc::new(Style { border: [Some(1); 4], ..Default::default() }), ..Default::default() } }
    /// Rows of `n` columns, each 200 pixels wide; a page has room for 704.
    fn doc(rows: usize, n: usize) -> Sheet {
        let cols = Rc::new(vec![200.0 / X; n]);
        let d = Data { rows: (0..rows).map(|r| Row { cells: (0..n).map(|c| (c, cell(&format!("{r}:{c}")))).collect(), height: Some(60.0), cols: cols.clone(), ..Default::default() }).collect(), ..Default::default() };
        Sheet::new(d)
    }
    #[test]
    fn a_wide_table_is_cut_into_strips_of_whole_columns() {
        let s = doc(3, 8);
        let p = Paged::of(&s, false);
        let texts = |d: &Data| d.rows[0].cells.values().map(|c| c.text.clone()).collect::<Vec<_>>();
        assert_eq!((p.across, p.pages.len(), p.scale), (3, 3, 1.0));
        assert_eq!(texts(&p.pages[0].0), ["0:0", "0:1", "0:2"]);
        assert_eq!(texts(&p.pages[1].0), ["0:3", "0:4", "0:5"]);
        assert_eq!(texts(&p.pages[2].0), ["0:6", "0:7"]);
        // the first column stays on every strip
        s.props.borrow_mut().insert("фиксацияслева", Value::int(1));
        let p = Paged::of(&s, false);
        assert_eq!(p.pages.len(), 4);
        assert_eq!(texts(&p.pages[1].0), ["0:0", "0:3", "0:4"]);
        assert_eq!(texts(&p.pages[3].0), ["0:0", "0:7"]);
        assert_eq!(p.pages[1].1.lefts[0][1], 200.0);
        // a break the document asks for
        let s = doc(2, 4);
        s.data.borrow_mut().breaks.push(1);
        let p = Paged::of(&s, false);
        assert_eq!((p.pages.len(), texts(&p.pages[0].0), texts(&p.pages[1].0)), (2, vec!["0:0".to_string(), "0:1".into()], vec!["0:2".to_string(), "0:3".into()]));
        // a little wider than a page: made smaller, as before
        let s = doc(1, 4);
        let p = Paged::of(&s, false);
        assert!(p.across == 1 && (p.scale - 704.0 / 800.0).abs() < 0.001);
    }
    #[test]
    fn a_picture_hangs_on_its_cells_and_goes_with_them() {
        let s = doc(3, 2);
        let mut p = Picture::new("Р1");
        {
            let d = s.data.borrow();
            let lay = Lay::of(&d, &Default::default());
            lay.anchor(&mut p, [250.0, 25.0, 390.0, 55.0]);
            assert_eq!((p.rows, p.cols, p.offset), ((1, 2), (1, 1), [50.0, 5.0, 190.0, 15.0]));
            assert_eq!(lay.frame(&p), [250.0, 25.0, 390.0, 55.0]);
        }
        s.data.borrow_mut().pictures.push(p);
        // the second row is alone on its page: the picture comes with it, anchored anew
        let on = crate::sheet::pictures_of_rows(&s.data.borrow(), &[1]);
        assert_eq!((on.len(), on[0].rows, on[0].offset[3]), (1, (0, 1), 0.0));
        assert!(crate::sheet::pictures_of_rows(&s.data.borrow(), &[0, 2]).is_empty());
        // and goes to the strip of its column
        let d = s.data.borrow();
        let right = strip(&d, 200.0, f32::INFINITY, 0..0);
        assert_eq!((right.pictures.len(), right.pictures[0].cols, right.rows[0].cells.len()), (1, (0, 0), 1));
        assert!(strip(&d, 0.0, 200.0, 0..0).pictures.is_empty());
    }
}
