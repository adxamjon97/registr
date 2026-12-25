//! A spreadsheet document on paper: where its rows and columns stand and how it is divided into pages of A4. The window, the printer and PDF share it.
use crate::chart::{Chart, Form, Shape};
use crate::face::face;
use crate::picture::Picture;
use crate::sheet::{Cell, Data, Sheet};
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// Pixels of A4, and of its margins. There are 96 of them in an inch.
pub const PAGE: (f32, f32) = (794.0, 1123.0);
pub const EDGE: f32 = 45.0;
/// Pixels in an eighth of a character and in a quarter of a point.
const X: f32 = 0.875;
const Y: f32 = 1.0 / 3.0;
/// Between the border of a cell and its text.
pub const PAD: f32 = 4.0;

/// Free paper above and under a chart.
pub const AIR: (f32, f32) = (4.0, 14.0);

/// The width and height of a chart on a page, in its own pixels: the whole width between the margins; lying bars are as high as they need, but some of the page is left for the table.
pub fn plot(c: &Chart, wide: bool) -> (f32, f32) {
    let ((w, h), tall) = if wide { ((PAGE.1, PAGE.0), 270.0) } else { (PAGE, 256.0) };
    (w - 2.0 * EDGE, if c.form == Form::Bar { c.size().1 } else { tall }.min(h - 2.0 * EDGE - 140.0))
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
/// Where rows and columns stand, in pixels of paper.
pub struct Lay { /** One more than there are rows. */ pub tops: Vec<f32>, pub lefts: Vec<Arc<Vec<f32>>>, pub wide: f32, cols: usize, /** Groups that may be folded; true: folded. */ pub folds: BTreeMap<usize, bool>, /** Cells that lie under a joined one. */ under: BTreeSet<(usize, usize)>, /** Rows of charts that are seen and how high their drawings are. */ plots: BTreeMap<usize, f32>, /** How wide the drawings are. */ across: f32, /** Pixels of the document in a pixel of a chart: a table may be made smaller on paper, its chart is not. */ pub near: f32, /** The width of a column beyond the last one, in pixels. */ fill: f32 }
impl Lay {
    /// Charts have no room here: the window of a report shows them at another place.
    pub fn of(d: &Data, folded: &BTreeSet<usize>) -> Lay { Lay::build(d, folded, None) }
    /// Each chart stands in its row, as wide as the table, but not narrower than a page.
    pub fn with_charts(d: &Data, folded: &BTreeSet<usize>) -> Lay {
        let mut l = Lay::build(d, folded, Some((false, 1.0)));
        if !l.plots.is_empty() { l.across = l.wide.clamp(PAGE.0 - 2.0 * EDGE, PAGE.1 - 2.0 * EDGE); l.wide = l.wide.max(l.across) }
        l
    }
    /// `charts`: whether the page lies on its side, and `near`.
    fn build(d: &Data, folded: &BTreeSet<usize>, charts: Option<(bool, f32)>) -> Lay {
        let (across, near) = charts.map_or((0.0, 1.0), |(wide, near)| ((if wide { PAGE.1 } else { PAGE.0 } - 2.0 * EDGE) * near, near));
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
                (Some(c), Some((wide, _))) => { let h = plot(c, wide).1 * near; plots.insert(r, h); h + (AIR.0 + AIR.1) * near }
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
/// How a page lies when nobody has turned it: as the document says, else on its side for a table that is wider than a page.
pub fn turned(s: &Sheet) -> bool {
    if let Some(Value::Sys(_, v)) = s.props.borrow().get("ориентациястраницы") { return &**v == "Ландшафт" }
    Lay::of(&s.data.borrow(), &s.folded.borrow()).wide > (PAGE.0 - 2.0 * EDGE) * 1.15
}
/// The columns of a document between `x0` and `x1` pixels as a document of their own, with the first `fixed` columns before them when `x0` is not the left edge.
/// A cell that begins before `x0` is not here: it is on the strip before, cut at its edge.
pub fn strip(d: &Data, x0: f32, x1: f32, fixed: usize) -> Data {
    let lay = Lay::of(d, &Default::default());
    let fixed = if x0 > 0.5 { fixed } else { 0 };
    let mut out = Data { rows: Vec::with_capacity(d.rows.len()), names: vec![], width: d.width, pictures: vec![], breaks: vec![] };
    let mut sets: HashMap<*const Vec<f32>, (Rc<Vec<f32>>, usize, usize, usize)> = HashMap::new();
    for (r, row) in d.rows.iter().enumerate() {
        let (cols, first, last, base) = sets.entry(Rc::as_ptr(&row.cols)).or_insert_with(|| {
            let e = &lay.lefts[r];
            let first = e.partition_point(|v| *v < x0 - 0.01).min(lay.cols);
            let last = if x1.is_finite() { e.partition_point(|v| *v < x1 - 0.01).min(lay.cols).max(first) } else { lay.cols };
            let mut v: Vec<f32> = (0..fixed.min(first)).map(|c| d.col(r, c)).collect();
            let spacer = e[first] - x0;
            if spacer > 0.01 { v.push(spacer / X) }
            let base = v.len();
            v.extend((first..last).map(|c| d.col(r, c)));
            (Rc::new(v), first, last, base)
        }).clone();
        let (first, last, base) = (first, last, base);
        let mut cells = std::collections::BTreeMap::new();
        for (c, x) in &row.cells {
            if *c < fixed.min(first) { cells.insert(*c, x.clone()); }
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
/// A document divided into pages. `wide`: they lie on their side, `scale`: how big things are on them.
pub struct Paged { pub wide: bool, pub scale: f32, pub pages: Vec<(Data, Lay)>, /** How many pages stand side by side. */ pub across: usize }
impl Paged {
    /// The width and height of a page.
    pub fn size(&self) -> (f32, f32) { if self.wide { (PAGE.1, PAGE.0) } else { PAGE } }
    pub fn of(s: &Sheet, wide: bool) -> Paged {
        let d = s.data.borrow();
        let lay = Lay::of(&d, &s.folded.borrow());
        let has = d.rows.iter().any(|r| r.chart.is_some());
        let mut out = Paged { wide, scale: 1.0, pages: vec![], across: 1 };
        let (w, h) = out.size();
        let room_w = w - 2.0 * EDGE;
        let edges = lay.main();
        // the columns at the left that each strip repeats, if they leave room for the rest
        let mut fixed = s.number("фиксацияслева").min(edges.len() - 1);
        let mut fixed_w = edges[fixed];
        if fixed_w > room_w / 2.0 { (fixed, fixed_w) = (0, 0.0) }
        let breaks: Vec<f32> = d.breaks.iter().filter_map(|c| edges.get(c + 1)).copied().filter(|x| *x > 0.5 && *x < lay.wide - 0.5).collect();
        // strips of columns, in pixels; the last goes on to the right edge
        let mut strips: Vec<(f32, f32)> = vec![];
        let need = room_w / lay.wide.max(1.0);
        if !breaks.is_empty() {
            let mut x0 = 0.0;
            for b in breaks { strips.push((x0, b)); x0 = b }
            strips.push((x0, f32::INFINITY));
        } else if lay.wide <= room_w || s.flag("автомасштаб") || need >= 0.5 {
            // a table a little wider than a page is made smaller, so no column is lost
            strips.push((0.0, f32::INFINITY));
        } else {
            let mut x0 = 0.0;
            while x0 < lay.wide - 0.5 {
                let avail = room_w - if x0 > 0.5 { fixed_w } else { 0.0 };
                let next: Vec<f32> = edges.iter().copied().filter(|e| *e > x0 + 0.5).collect();
                let e = next.iter().copied().filter(|e| e - x0 <= avail).last().or(next.first().copied()).unwrap_or(lay.wide);
                if e >= lay.wide - 0.5 || next.is_empty() { strips.push((x0, f32::INFINITY)); break }
                strips.push((x0, e));
                x0 = e;
            }
        }
        // the widest strip must fit
        out.scale = if strips.len() > 1 { strips.iter().map(|(a, b)| { let width = if b.is_finite() { b - a } else { lay.wide - a }; (room_w - if *a > 0.5 { fixed_w } else { 0.0 }) / width.max(1.0) }).fold(1.0, f32::min) } else { need }.clamp(0.25, 1.0);
        let charts = Some((wide, 1.0 / out.scale));
        let lay = if has { Lay::build(&d, &s.folded.borrow(), charts) } else { lay };
        let room = (h - 2.0 * EDGE) / out.scale;
        let head = head(&d, s.number("фиксациясверху"));
        let top: f32 = head.clone().map(|r| lay.high(r)).sum();
        // a header as high as a half of the page is not repeated
        let again: Vec<usize> = if top < room / 2.0 { head.clone().collect() } else { vec![] };
        let (mut rows, mut all, mut y) = (vec![], vec![], 0.0);
        // a page began with a chart: the header stands under it
        let mut late = false;
        for r in 0..lay.rows() {
            let x = lay.high(r);
            if x > 0.0 {
                let chart = lay.plot(r).is_some();
                let due = late && !chart;
                if y + x + if due { top } else { 0.0 } > room && !rows.is_empty() {
                    all.push(std::mem::take(&mut rows));
                    (y, late) = (0.0, false);
                    if r >= head.end && !again.is_empty() { if chart { late = true } else { rows.extend(&again); y = top } }
                } else if due { rows.extend(&again); y += top; late = false }
                rows.push(r);
                y += x;
            }
            if d.rows[r].page && !rows.is_empty() { all.push(std::mem::take(&mut rows)); (y, late) = (0.0, false) }
        }
        if !rows.is_empty() || all.is_empty() { all.push(rows) }
        out.across = strips.len();
        // pages go down a strip, then to the next strip
        for (x0, x1) in strips {
            for rows in &all {
                let p = crate::sheet_out::part(&d, rows, |r| if lay.plot(r).is_some() { 0.0 } else { lay.high(r) * 3.0 });
                let p = if x0 > 0.5 || x1.is_finite() { strip(&p, x0, x1, fixed) } else { p };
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
        // rows of a file keep their numbers, that of the chart is hidden
        let x = crate::sheet_out::save_sheet(&s, "XLSX", "").unwrap();
        assert!(x.starts_with(b"PK") && x.windows(22).any(|w| w == b"<row r=\"2\" hidden=\"1\">"));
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
        let right = strip(&d, 200.0, f32::INFINITY, 0);
        assert_eq!((right.pictures.len(), right.pictures[0].cols, right.rows[0].cells.len()), (1, (0, 0), 1));
        assert!(strip(&d, 0.0, 200.0, 0).pictures.is_empty());
    }
}
