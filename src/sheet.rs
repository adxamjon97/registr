//! `ТабличныйДокумент` and templates: reading `Template.xml`, areas, parameters, output. It knows nothing of the window.
use crate::text::Text;
use crate::interp::{Interp, Res, struct_put, truth};
use crate::meta::{Config, N, child, txt};
use crate::objects::Obj;
use crate::picture::{Fit, Image, Picture};
use crate::value::Value;
use rust_decimal::prelude::ToPrimitive;
use std::cell::{Cell as Slot, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align { Left, Center, Right, Justify, Top, Middle, Bottom }
#[derive(Clone, PartialEq, Debug)]
pub struct Font { pub name: String, pub size: f32, pub bold: bool, pub italic: bool, pub under: bool, pub strike: bool }
impl Default for Font { fn default() -> Font { Font { name: "Arial".into(), size: 8.0, bold: false, italic: false, under: false, strike: false } } }
/// How a cell looks. `None`: as the row, the column or the document has it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Style {
    pub font: Option<Font>,
    /// Lines at the left, top, right and bottom: their width.
    pub border: [Option<u8>; 4],
    pub across: Option<Align>, pub down: Option<Align>, pub back: Option<[u8; 3]>, pub fore: Option<[u8; 3]>,
    pub wrap: bool, /** The text ends at the border of the cell. */ pub cut: bool, pub indent: u8, pub turned: bool, pub format: String,
}
impl Style {
    fn over(&self, base: &Style) -> Style {
        let mut s = self.clone();
        s.font = s.font.or_else(|| base.font.clone());
        for (a, b) in s.border.iter_mut().zip(base.border) { *a = a.or(b) }
        (s.across, s.down, s.back, s.fore) = (s.across.or(base.across), s.down.or(base.down), s.back.or(base.back), s.fore.or(base.fore));
        (s.wrap, s.cut, s.turned, s.indent) = (s.wrap || base.wrap, s.cut || base.cut, s.turned || base.turned, s.indent.max(base.indent));
        if s.format.is_empty() { s.format = base.format.clone() }
        s
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fill { #[default] Text, Param, Template }
#[derive(Clone, Default)]
pub struct Cell {
    pub text: String, pub param: String, pub detail: String, pub fill: Fill, pub style: Rc<Style>,
    /// How many columns and rows are joined to this one.
    pub span: (usize, usize),
    /// The value of the parameter and what is opened by a double click.
    pub value: Option<Value>, pub details: Option<Value>,
    /// The groups of a report whose number it is.
    pub key: Option<Rc<crate::report::Key>>,
    /// `Примечание`: what is said about the cell, seen under the pointer.
    pub note: Option<Rc<str>>,
}
/// `Область.Примечание`.
struct Note(Rc<Obj>, (usize, usize));
impl crate::extra::Extra for Note {
    fn kind(&self) -> &'static str { "РисунокТабличногоДокумента" }
    fn any(&self) -> &dyn std::any::Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        if !matches!(low, "текст" | "text") { return Ok(None) }
        Ok(Some(Value::str(&sheet(&self.0).and_then(|s| s.data.borrow().rows.get(self.1.0)?.cells.get(&self.1.1)?.note.clone()).unwrap_or_default())))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        if !matches!(low, "текст" | "text") { return Ok(false) }
        let t = i.text(v)?;
        if let Some(s) = sheet(&self.0) { s.data.borrow_mut().row(self.1.0).cells.at(self.1.1).note = Some(t.into()).filter(|t: &Rc<str>| !t.is_empty()) }
        Ok(true)
    }
}
#[derive(Clone, Default)]
pub struct Row { pub cells: crate::cells::Cells, pub height: Option<f32>, /** Widths of columns, in eighths of a character. */ pub cols: Rc<Vec<f32>>, /** A page ends after it. */ pub page: bool, /** How deep the row is among the groups of a report: the ones under it may be folded. */ pub level: Option<u8>, /** A chart that stands here. Its row is hidden (height 0): a window that draws charts gives it the room it asks for. */ pub chart: Option<Rc<crate::chart::Chart>> }
/// Rows and columns from 0, both ends belong to it. `None`: whole columns or whole rows.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area { pub rows: Option<(usize, usize)>, pub cols: Option<(usize, usize)> }
/// `breaks`: columns a page ends after, from `ВывестиВертикальныйРазделительСтраниц`.
#[derive(Clone, Default)]
pub struct Data { pub rows: Vec<Row>, pub names: Vec<(String, Area)>, pub width: f32, pub pictures: Vec<Picture>, pub breaks: Vec<usize>, /** The page setup of a template, for the document made of it. */ pub setup: Vec<(&'static str, Value)>, /** The template it was made of. */ pub from: Text }
/// The width of a column nobody has set.
pub const WIDTH: f32 = 72.0;
pub struct Sheet {
    pub data: RefCell<Data>, pub params: Rc<Obj>, pub props: RefCell<HashMap<&'static str, Value>>,
    /// Where the last output stands: its top row and the column after it.
    last: Slot<Option<(usize, usize)>>,
    /// Rows whose groups a person has folded.
    pub folded: RefCell<std::collections::BTreeSet<usize>>,
    /// Areas a person has selected in the window.
    pub chosen: RefCell<Vec<[usize; 4]>>,
    /// How deep the rows being put are among groups; `None`: no groups are made. `auto`: `Вывести` says the depth itself.
    group: Slot<Option<u8>>, auto: Slot<bool>,
}
impl Default for Sheet { fn default() -> Sheet { Sheet::new(Data::default()) } }
/// Pictures whose first cell is among `rows` (numbers of rows of a document), anchored to the new numbers. One that goes on after the last row ends with it.
pub fn pictures_of_rows(d: &Data, rows: &[usize]) -> Vec<Picture> {
    d.pictures.iter().filter_map(|p| {
        let r0 = rows.iter().position(|r| *r == p.rows.0)?;
        let (r1, cut) = match rows[r0..].iter().position(|r| *r >= p.rows.1) { Some(k) => (r0 + k, rows[r0 + k] != p.rows.1), None => (rows.len(), true) };
        let mut p = p.clone();
        p.rows = (r0, r1);
        if cut { p.offset[3] = 0.0 }
        Some(p)
    }).collect()
}
impl Data {
    /// Makes room for rows before row `at`, each with its height and columns. An area grows when the rows come inside it, also right before its first row.
    fn push_down(&mut self, at: usize, rows: Vec<(Option<f32>, Rc<Vec<f32>>)>) {
        let (count, at) = (rows.len(), at.min(self.rows.len()));
        self.rows.splice(at..at, rows.into_iter().map(|(height, cols)| Row { height, cols, ..Default::default() }));
        for (_, area) in &mut self.names { if let Some(own) = &mut area.rows { if own.0 > at { own.0 += count } if own.1 >= at { own.1 += count } } }
        for picture in &mut self.pictures { if picture.rows.0 >= at { picture.rows.0 += count } if picture.rows.1 > at { picture.rows.1 += count } }
    }
    /// `УдалитьОбласть`: whole rows and whole columns go away; the cells of a part of them leave their place to those on the right or below, when it is asked for.
    fn remove(&mut self, a: Area, shift: &str) {
        let [t, l, b, r] = self.bounds(a);
        let (n, wide) = (self.rows.len(), r + 1 - l);
        if a.cols.is_none() {
            let (from, till) = (t.min(n), (b + 1).min(n));
            self.rows.drain(from..till);
            let gone = till - from;
            // an area loses the rows that went away, one that lay among them goes, too
            self.names.retain_mut(|(_, area)| match &mut area.rows {
                Some(rows) if rows.0 >= from && rows.1 < till => false,
                Some(rows) => { let first = if rows.0 >= till { rows.0 - gone } else { rows.0.min(from) }; let after = if rows.1 + 1 >= till { rows.1 + 1 - gone } else { (rows.1 + 1).min(from) }; *rows = (first, after - 1); true }
                None => true,
            });
            self.pictures.retain_mut(|picture| {
                if (from..till).contains(&picture.rows.0) { return false }
                if picture.rows.0 >= till { picture.rows.0 -= gone }
                picture.rows.1 = if picture.rows.1 >= till { picture.rows.1 - gone } else { picture.rows.1.min(from) };
                true
            });
            return
        }
        let whole = a.rows.is_none() || shift == "ПоГоризонтали" && t == 0 && b + 1 >= n;
        for x in self.rows.iter_mut().skip(t).take(b + 1 - t) {
            let cells = std::mem::take(&mut x.cells);
            x.cells = cells.into_iter().filter(|(c, _)| *c < l || *c > r).map(|(c, mut v)| {
                // a cell that reaches over the place gets narrower
                if whole && c < l && c + v.span.0 >= l { v.span.0 -= (c + v.span.0).min(r) + 1 - l }
                (if (whole || shift == "ПоГоризонтали") && c > r { c - wide } else { c }, v)
            }).collect();
            if whole && x.cols.len() > l { let mut w = x.cols.to_vec(); w.drain(l..(r + 1).min(w.len())); x.cols = Rc::new(w) }
        }
        if whole { self.names.retain(|n| n.1.cols.is_none_or(|c| c.0 < l || c.1 > r)); for n in &mut self.names { if let Some(c) = &mut n.1.cols { if c.0 > r { *c = (c.0 - wide, c.1 - wide) } } } }
        if shift == "ПоВертикали" && !whole {
            let high = b + 1 - t;
            for y in t..n { let v: Vec<(usize, Cell)> = self.rows.get(y + high).map(|x| x.cells.range(l..=r).map(|(c, v)| (*c, v.clone())).collect()).unwrap_or_default(); let to = &mut self.rows[y].cells; to.retain(|c, _| *c < l || *c > r); to.extend(v) }
        }
    }
    pub fn size(&self) -> (usize, usize) { (self.rows.len(), self.rows.iter().map(|r| r.cols.len().max(r.cells.last_key_value().map_or(0, |(c, x)| c + 1 + x.span.0))).max().unwrap_or(0)) }
    /// The width of a column of a row; one nobody has set (or set to 0) is of the usual width.
    pub fn col(&self, row: usize, c: usize) -> f32 { self.rows.get(row).and_then(|r| r.cols.get(c)).copied().filter(|w| *w > 0.0).unwrap_or(if self.width > 0.0 { self.width } else { WIDTH }) }
    fn row(&mut self, r: usize) -> &mut Row { while self.rows.len() <= r { let cols = self.rows.last().map(|r| r.cols.clone()).unwrap_or_default(); self.rows.push(Row { cols, ..Default::default() }) } &mut self.rows[r] }
    /// Bounds of an area: top, left, bottom, right.
    fn bounds(&self, a: Area) -> [usize; 4] {
        let (h, w) = self.size();
        let (r, c) = (a.rows.unwrap_or((0, h.max(1) - 1)), a.cols.unwrap_or((0, w.max(1) - 1)));
        [r.0, c.0, r.1, c.1]
    }
    fn cut(&self, a: Area) -> Data {
        let [t, l, b, r] = self.bounds(a);
        let take = |x: &Row| {
            let n = r + 1 - l;
            let cols = if a.cols.is_none() { x.cols.clone() } else { Rc::new((l..=r).map(|c| x.cols.get(c).copied().unwrap_or(if self.width > 0.0 { self.width } else { WIDTH })).collect()) };
            Row { level: x.level, chart: x.chart.clone().filter(|_| l == 0), cells: x.cells.range(l..=r).map(|(c, x)| { let mut x = x.clone(); x.span.0 = x.span.0.min(n - 1 - (c - l)); (c - l, x) }).collect(), height: x.height, cols, page: x.page }
        };
        let mut rows: Vec<Row> = self.rows.iter().skip(t).take(b + 1 - t).map(take).collect();
        if a.rows.is_some() { let cols = rows.last().map(|r| r.cols.clone()).unwrap_or_default(); rows.resize_with(b + 1 - t, || Row { cols: cols.clone(), ..Default::default() }) }
        // pictures that begin in the area come with it
        let pictures = self.pictures.iter().filter(|p| (t..=b).contains(&p.rows.0) && (l..=r).contains(&p.cols.0)).map(|p| { let mut p = p.clone(); p.rows = (p.rows.0 - t, p.rows.1.saturating_sub(t)); p.cols = (p.cols.0 - l, p.cols.1.saturating_sub(l)); p }).collect();
        // names that lie in the area whole stay with it
        let inside = |x: Option<(usize, usize)>, a: usize, b: usize| match x { None => Some(None), Some(x) if x.0 >= a && x.1 <= b => Some(Some((x.0 - a, x.1 - a))), _ => None };
        let names = self.names.iter().filter_map(|(n, x)| Some((n.clone(), Area { rows: inside(x.rows, t, b)?, cols: inside(x.cols, l, r)? }))).collect();
        Data { rows, names, width: self.width, pictures, breaks: self.breaks.iter().filter(|c| (l..r).contains(c)).map(|c| c - l).collect(), setup: vec![], from: self.from.clone() }
    }
    /// `R1C1`, `R1C1:R3C5`, `R2`, `C2:C4`, a name, or two names: `Строка|Колонка`.
    /// The template itself says that its page lies on its side.
    #[must_use]
    pub fn is_landscape(&self) -> bool { self.setup.iter().any(|(name, value)| *name == "ориентациястраницы" && matches!(value, Value::Sys(_, way) if &**way == "Ландшафт")) }
    pub(crate) fn find(&self, t: &str) -> Option<Area> {
        if let Some((a, b)) = t.split_once('|') {
            let (a, b) = (self.find(a)?, self.find(b)?);
            return Some(Area { rows: if a.rows.is_some() && (a.cols.is_none() || b.rows.is_none()) { a.rows } else { b.rows }, cols: if b.cols.is_some() && (b.rows.is_none() || a.cols.is_none()) { b.cols } else { a.cols } });
        }
        let low = t.trim().to_lowercase();
        if let Some(a) = self.names.iter().find(|n| n.0.to_lowercase() == low) { return Some(a.1) }
        type End = (Option<usize>, Option<usize>);
        fn one(t: &str) -> Option<End> {
            let (mut r, mut c, mut t) = (None, None, t.trim());
            while !t.is_empty() {
                let k = t.chars().next()?;
                let d = &t[k.len_utf8()..];
                let n = d.find(|c: char| !c.is_ascii_digit()).unwrap_or(d.len());
                let v = d[..n].parse::<usize>().ok()?.checked_sub(1)?;
                match k { 'r' => r = Some(v), 'c' => c = Some(v), _ => return None }
                t = &d[n..];
            }
            (r.is_some() || c.is_some()).then_some((r, c))
        }
        let (a, b) = low.split_once(':').unwrap_or((&low, &low));
        let (a, b) = (one(a)?, one(b)?);
        let both = |a: Option<usize>, b: Option<usize>| Some((a?.min(b?), a?.max(b?)));
        Some(Area { rows: both(a.0, b.0), cols: both(a.1, b.1) })
    }
    /// The cell a joined place belongs to, or the place itself.
    pub fn owner(&self, r: usize, c: usize) -> (usize, usize) {
        for y in (0..=r).rev().take(60) { if let Some((x, _)) = self.rows.get(y).and_then(|w| w.cells.range(..=c).rev().find(|(x, k)| **x + k.span.0 >= c && y + k.span.1 >= r)) { return (y, *x) } }
        (r, c)
    }
}

// ---- reading a template

pub fn color(cfg: &Config, t: &str) -> Option<[u8; 3]> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix('#') { return u32::from_str_radix(h, 16).ok().map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8]) }
    let (k, n) = t.split_once(':').unwrap_or(("", t));
    match k {
        // what every configuration has without an element of style of its own
        "style" => style_item(cfg, n, "Color").and_then(|v| color(cfg, &v.1)).or(match n.to_lowercase().as_str() { "negativetextcolor" | "цветотрицательногочисла" => Some([0xC6, 0x28, 0x28]), _ => None }),
        "web" | "d3p1" | "" => web(&n.to_lowercase()).map(|c| c.2),
        _ => None,
    }
}
/// The value of an element of style: the text of the node and its attributes.
fn style_item(cfg: &Config, name: &str, kind: &str) -> Option<(HashMap<String, String>, String)> {
    let p = cfg.root.join("StyleItems").join(format!("{}.xml", name.rsplit(['.', ':']).next()?));
    let t = crate::meta::read(&p).ok()?;
    let d = crate::meta::parse(&p, &t).ok()?;
    let v = d.descendants().find(|n| n.tag_name().name() == "Value")?;
    if txt(v.parent()?, "Type") != kind { return None }
    Some((v.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect(), v.text().unwrap_or("").trim().to_string()))
}
fn font(cfg: &Config, n: N) -> Font {
    let own: HashMap<String, String> = n.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect();
    let base = own.get("ref").and_then(|r| style_item(cfg, r, "Font")).map(|x| x.0).unwrap_or_default();
    let g = |k: &str| own.get(k).or_else(|| base.get(k)).map(String::as_str);
    let d = Font::default();
    let on = |k: &str| g(k) == Some("true");
    Font { name: g("faceName").unwrap_or(&d.name).into(), size: g("height").and_then(|h| h.parse().ok()).unwrap_or(d.size) * own.get("scale").filter(|_| !own.contains_key("height")).and_then(|s| s.parse::<f32>().ok()).filter(|s| *s > 0.0).unwrap_or(100.0) / 100.0, bold: on("bold"), italic: on("italic"), under: on("underline"), strike: on("strikeout") }
}
pub(crate) fn font_node(cfg: &Config, n: N) -> Value { font_value(&font(cfg, n)) }
/// Reads `Template.xml` of a spreadsheet document.
pub fn read(cfg: &Config, p: &Path) -> Result<Data, String> { read_text(cfg, p, &crate::meta::read(p)?) }
/// The same of a text that is not on the disk yet; `p` only names it in errors.
pub fn read_text(cfg: &Config, p: &Path, t: &str) -> Result<Data, String> {
    let d = crate::meta::parse(p, t.trim_start_matches('\u{feff}'))?;
    let r = d.root_element();
    let each = |t: &'static str| r.children().filter(move |c| c.tag_name().name() == t);
    let num = |n: N, t: &str| txt(n, t).parse::<i64>().ok();
    let fonts: Vec<Font> = each("font").map(|n| font(cfg, n)).collect();
    let lines: Vec<u8> = each("line").map(|n| if txt(n, "style") == "None" { 0 } else { n.attribute("width").and_then(|w| w.parse().ok()).unwrap_or(1) }).collect();
    // styles, widths, heights and how a cell is filled, by the number of the format
    struct Format { style: Style, width: Option<f32>, height: Option<f32>, fill: Fill }
    let formats: Vec<Format> = each("format").map(|n| {
        let line = |t: &str| num(n, t).and_then(|i| lines.get(i as usize)).copied();
        let all = line("border");
        let place = |t: &str| match txt(n, t).as_str() { "Left" => Some(Align::Left), "Center" if t == "verticalAlignment" => Some(Align::Middle), "Center" => Some(Align::Center), "Right" => Some(Align::Right), "Justify" => Some(Align::Justify), "Top" => Some(Align::Top), "Bottom" => Some(Align::Bottom), _ => None };
        let how = txt(n, "textPlacement");
        Format {
            style: Style {
                font: num(n, "font").and_then(|i| fonts.get(i as usize)).cloned(), border: ["leftBorder", "topBorder", "rightBorder", "bottomBorder"].map(|b| line(b).or(all)),
                across: place("horizontalAlignment"), down: place("verticalAlignment"), back: color(cfg, &txt(n, "backColor")), fore: color(cfg, &txt(n, "textColor")),
                wrap: how == "Wrap", cut: matches!(how.as_str(), "Cut" | "Block"), indent: num(n, "indent").unwrap_or(0) as u8, turned: matches!(num(n, "textOrientation"), Some(900 | 2700)), format: child(n, "format").map(|f| cfg.say(f)).unwrap_or_default(),
            },
            width: num(n, "width").map(|w| w as f32), height: num(n, "height").map(|w| w as f32),
            fill: match txt(n, "fillType").as_str() { "Parameter" => Fill::Param, "Template" => Fill::Template, _ => Fill::Text },
        }
    }).collect();
    let of = |i: Option<i64>| i.and_then(|i| formats.get((i as usize).wrapping_sub(1)));
    let plain = of(num(r, "defaultFormatIndex"));
    let mut out = Data { width: plain.and_then(|f| f.width).unwrap_or(WIDTH), ..Default::default() };
    let blank = Style::default();
    let base = plain.map_or(&blank, |f| &f.style);
    // rows may have their own sets of columns
    let mut sets: HashMap<String, (Rc<Vec<f32>>, Vec<Option<&Format>>)> = HashMap::new();
    for c in each("columns") {
        let n = num(c, "size").unwrap_or(0).clamp(0, 16_384) as usize;
        let mut f = vec![None; n];
        for i in c.children().filter(|x| x.tag_name().name() == "columnsItem") {
            let at = num(i, "index").unwrap_or(0) as usize;
            for x in at..=num(i, "indexTo").map_or(at, |t| t as usize).min(n.max(1) - 1) { if let Some(s) = f.get_mut(x) { *s = child(i, "column").and_then(|c| of(num(c, "formatIndex"))) } }
        }
        sets.insert(txt(c, "id"), (Rc::new(f.iter().map(|x| x.and_then(|x| x.width).unwrap_or(out.width)).collect()), f));
    }
    let main = sets.get("").cloned().unwrap_or_default();
    let mut styles: HashMap<(usize, usize, usize), Rc<Style>> = HashMap::new();
    let rows = num(r, "height").unwrap_or(0).clamp(0, 1_048_576) as usize;
    out.rows = vec![Row { cols: main.0.clone(), ..Default::default() }; rows];
    for i in each("rowsItem") {
        let Some(n) = child(i, "row") else { continue };
        let at = num(i, "index").unwrap_or(0) as usize;
        let set = Some(txt(n, "columnsID")).filter(|t| !t.is_empty()).and_then(|t| sets.get(&t)).unwrap_or(&main);
        let row_format = num(n, "formatIndex").unwrap_or(0) as usize;
        let of_row = of(Some(row_format as i64));
        let mut row = Row { height: of_row.and_then(|f| f.height), cols: set.0.clone(), ..Default::default() };
        let mut style = |c: usize, f: usize| {
            let col = set.1.get(c).copied().flatten();
            let key = (col.map_or(0, |c| formats.iter().position(|x| std::ptr::eq(x, c)).map_or(0, |p| p + 1)), row_format, f);
            styles.entry(key).or_insert_with(|| {
                let mut s = col.map_or(base.clone(), |c| c.style.over(base));
                if let Some(r) = of_row { s = r.style.over(&s) }
                if let Some(f) = of(Some(f as i64)) { s = f.style.over(&s) }
                Rc::new(s)
            }).clone()
        };
        // a row that is painted as a whole has all its cells
        if of_row.is_some_and(|f| f.style.back.is_some() || f.style.border.iter().any(Option::is_some)) { for c in 0..set.0.len() { row.cells.insert(c, Cell { style: style(c, 0), ..Default::default() }); } }
        let mut next = 0;
        for c in n.children().filter(|x| x.tag_name().name() == "c") {
            let k = num(c, "i").map_or(next, |i| i as usize);
            next = k + 1;
            let Some(x) = child(c, "c") else { continue };
            let f = num(x, "f").unwrap_or(0) as usize;
            let param = txt(x, "parameter");
            let mut fill = of(Some(f as i64)).map_or(Fill::Text, |f| f.fill);
            if !param.is_empty() { fill = Fill::Param }
            row.cells.insert(k, Cell { text: child(x, "tl").map(|t| cfg.say(t)).unwrap_or_default(), param, detail: txt(x, "detailParameter"), fill, style: style(k, f), ..Default::default() });
        }
        for k in at..=num(i, "indexTo").map_or(at, |t| t as usize).min(at + 65_536) { if k >= out.rows.len() { out.rows.resize(k + 1, Row { cols: main.0.clone(), ..Default::default() }) } out.rows[k] = row.clone(); }
    }
    for m in each("merge") {
        let (Some(r), Some(c)) = (num(m, "r"), num(m, "c")) else { continue };
        // a row of -1 is all of them
        if r < 0 || c < 0 { continue }
        out.row(r as usize).cells.at(c as usize).span = (num(m, "w").unwrap_or(0).max(0) as usize, num(m, "h").unwrap_or(0).max(0) as usize);
    }
    let mut drawing_names: HashMap<i64, String> = HashMap::new();
    for n in each("namedItem") {
        if let Some(id) = num(n, "drawingID") { drawing_names.insert(id, txt(n, "name")); continue }
        let Some(a) = child(n, "area") else { continue };
        let pair = |a1: &str, a2: &str| num(a, a1).zip(num(a, a2)).filter(|x| x.0 >= 0 && x.1 >= 0).map(|x| (x.0.min(x.1) as usize, x.0.max(x.1) as usize));
        out.names.push((txt(n, "name"), Area { rows: pair("beginRow", "endRow"), cols: pair("beginColumn", "endColumn") }));
    }
    // pictures of the template by their numbers; an empty one is filled by a module later
    let images: HashMap<i64, Rc<Image>> = each("picture").filter_map(|n| { let i = num(n, "index")?; let t = child(n, "picture")?.text()?.trim().to_string(); Some((i, Rc::new(Image::new(crate::picture::unbase64(&t).ok()?).ok()?))) }).collect();
    for n in each("drawing").filter(|n| matches!(txt(*n, "drawingType").as_str(), "Picture" | "GanttChart" | "Chart")) {
        let at = |t: &str| num(n, t).unwrap_or(0).max(0) as usize;
        // offsets inside the cells: taken as tenths of a point
        let off = |t: &str| num(n, t).unwrap_or(0) as f32 / 7.5;
        let id = num(n, "id").unwrap_or(0);
        out.pictures.push(Picture {
            name: drawing_names.get(&id).cloned().unwrap_or_else(|| format!("Рисунок{id}")), image: num(n, "pictureIndex").and_then(|i| images.get(&i)).cloned(),
            rows: (at("beginRow"), at("endRow")), cols: (at("beginColumn"), at("endColumn")), offset: [off("beginColumnOffset"), off("beginRowOffset"), off("endColumnOffset"), off("endRowOffset")],
            fit: match txt(n, "pictureSize").as_str() { "RealSize" | "Tile" => Fit::Real, "Proportionally" => Fit::Keep, _ => Fit::Stretch },
            gantt: child(n, "object").and_then(|o| crate::placed::read(cfg, &txt(n, "drawingType"), o)),
        });
    }
    if let Some(n) = child(r, "printSettings") { out.setup = setup(n) }
    Ok(out)
}
/// The page setup a template keeps: only what differs from the usual, the rest is as nobody has set it.
fn setup(n: N) -> Vec<(&'static str, Value)> {
    let mut out = vec![];
    for x in n.children().filter(|x| x.is_element()) {
        let (t, name) = (x.text().unwrap_or("").trim(), x.tag_name().name());
        let int = t.parse::<rust_decimal::Decimal>().ok().filter(|n| !n.is_sign_negative());
        match name {
            "pageOrientation" | "orientation" => if t == "Landscape" { out.push(("ориентациястраницы", Value::Sys("ОриентацияСтраницы".into(), "Ландшафт".into()))) } else if t == "Portrait" { out.push(("ориентациястраницы", Value::Sys("ОриентацияСтраницы".into(), "Портрет".into()))) },
            "paper" => if let Some(p) = t.parse().ok().and_then(crate::pages::paper_name) { out.push(("размерстраницы", Value::str(p))) },
            "scale" => if let Some(n) = int.filter(|n| !n.is_zero() && *n != 100.into()) { out.push(("масштабпечати", Value::Num(n))) },
            "pageWidth" | "pageHeight" | "copies" => if let Some(n) = int.filter(|n| !n.is_zero()) { out.push((prop(&name.to_lowercase()).map_or("", |p| p.0), Value::Num(n))) },
            "topMargin" | "leftMargin" | "bottomMargin" | "rightMargin" | "headerSize" | "footerSize" => if let (Some(n), Some(p)) = (int, prop(&name.to_lowercase())) { out.push((p.0, Value::Num(n))) },
            "fitToPage" | "collate" => if let Some(p) = prop(&name.to_lowercase()) { out.push((p.0, Value::Bool(t == "true"))) },
            _ => {}
        }
    }
    out
}
/// `[Имя]` in a text.
fn marks(t: &str) -> impl Iterator<Item = &str> { t.split('[').skip(1).filter_map(|x| x.split_once(']').map(|x| x.0)).filter(|n| !n.is_empty()) }

// ---- the language

/// Properties that are kept and read by the window or by the output: names and the first value.
const PROPS: &[(&str, &str, i64)] = &[
    ("фиксациясверху", "fixedtop", 0), ("фиксацияслева", "fixedleft", 0), ("отображатьсетку", "showgrid", -1), ("отображатьзаголовки", "showheaders", -1), ("отображатьгруппировки", "showgroups", -1), ("толькопросмотр", "readonly", -2), ("защита", "protection", -2),
    ("полесверху", "topmargin", 10), ("полеслева", "leftmargin", 10), ("полеснизу", "bottommargin", 10), ("полесправа", "rightmargin", 10), ("автомасштаб", "fittopage", -2), ("масштабпечати", "printscale", 100), ("размерстраницы", "pagesize", -3), ("ориентациястраницы", "pageorientation", -4),
    ("чернобелаяпечать", "blackandwhite", -2), ("экземпляровнастранице", "perpage", 1), ("количествоэкземпляров", "copies", 1), ("разборпокопиям", "collate", -1), ("ширинастраницы", "pagewidth", 0), ("высотастраницы", "pageheight", 0), ("ключпараметровпечати", "printparameterskey", -3), ("имяпараметровпечати", "printparametersname", -3), ("имяпринтера", "printername", -3), ("кодязыка", "languagecode", -3), ("использованиерасшифровки", "detailsuse", -1),
    ("размерколонтитуласверху", "headersize", 10), ("размерколонтитуласнизу", "footersize", 10), ("черезстрочнаяпечать", "duplexprinting", -2), ("вывод", "output", -5), ("макет", "template", -2), ("отображатьименаячеек", "showcellnames", -2), ("отображатьименастрокиколонок", "showrowandcolumnnames", -2),
];
fn prop(low: &str) -> Option<&'static (&'static str, &'static str, i64)> { PROPS.iter().find(|p| p.0 == low || p.1 == low) }
/// The name of a property the document may keep, as it is kept.
pub(crate) fn known(low: &str) -> Option<&'static str> { prop(low).map(|p| p.0).or_else(|| repeats(low)).or_else(|| ["верхнийколонтитул", "нижнийколонтитул"].into_iter().find(|b| *b == low)) }
/// Rows and columns that stand on every page.
fn repeats(low: &str) -> Option<&'static str> { match low { "повторятьприпечатистроки" | "repeatonrowprint" => Some("повторятьприпечатистроки"), "повторятьприпечатиколонки" | "повторятьприпечатистолбцы" | "repeatoncolumnprint" => Some("повторятьприпечатиколонки"), _ => None } }
/// Columns of ruled output keep the widths of what was put first; what stands beside continues them.
fn beside(a: &[f32], at: usize, b: &[f32], other: f32) -> Rc<Vec<f32>> { let mut v = a[..a.len().min(at)].to_vec(); v.resize(at, other); v.extend(b); if a.len() > v.len() { v.extend(&a[v.len()..]) } Rc::new(v) }
impl Sheet {
    pub fn new(mut d: Data) -> Sheet {
        let props = RefCell::new(std::mem::take(&mut d.setup).into_iter().collect());
        let p = RefCell::new(vec![]);
        for c in d.rows.iter().flat_map(|r| r.cells.values()) {
            for n in Some(&*c.param).filter(|_| c.fill == Fill::Param).into_iter().chain(Some(&*c.detail)).chain(marks(&c.text).filter(|_| c.fill == Fill::Template)) { if !n.is_empty() { let _ = struct_put(&p, n, Value::Undefined); } }
        }
        Sheet { data: RefCell::new(d), params: Rc::new(Obj::Struct(p)), props, last: Slot::new(None), folded: Default::default(), chosen: Default::default(), group: Slot::new(None), auto: Slot::new(false) }
    }
    pub fn prop(&self, low: &str) -> Option<Value> {
        let p = prop(low)?;
        Some(self.props.borrow().get(p.0).cloned().unwrap_or_else(|| match p.2 { -1 => Value::Bool(true), -2 => Value::Bool(false), -3 => Value::str(""), -4 => Value::Sys("ОриентацияСтраницы".into(), "Портрет".into()), -5 => Value::Sys("ИспользованиеВывода".into(), "Авто".into()), n => Value::int(n) }))
    }
    pub fn number(&self, low: &str) -> usize { match self.prop(low) { Some(Value::Num(n)) => n.to_usize().unwrap_or(0), _ => 0 } }
    pub fn flag(&self, low: &str) -> bool { matches!(self.prop(low), Some(Value::Bool(true))) }
    /// Puts ready rows after the ones there are. `fixed`: how many of them stay at the top when it is scrolled.
    pub fn append(&self, x: Data, fixed: usize) {
        let mut d = self.data.borrow_mut();
        if d.rows.is_empty() && fixed > 0 { self.props.borrow_mut().insert("фиксациясверху", Value::int(fixed as i64)); }
        self.last.set(Some((d.rows.len(), x.size().1)));
        d.rows.extend(x.rows);
    }
    pub fn clear(&self) { *self.data.borrow_mut() = Data::default(); self.last.set(None); self.chosen.borrow_mut().clear(); self.folded.borrow_mut().clear(); self.group.set(None); self.auto.set(false) }
    /// Folds the groups deeper than `level`, opens the others: `ПоказатьУровеньГруппировокСтрок`.
    pub fn show_level(&self, level: u8) {
        let d = self.data.borrow();
        let mut f = self.folded.borrow_mut();
        f.clear();
        for r in 0..d.rows.len() { if let (Some(l), Some(next)) = (d.rows[r].level, d.rows.get(r + 1).and_then(|n| n.level)) { if next > l && l >= level { f.insert(r); } } }
    }
}
/// `Рисунки` of a document: its pictures, then the charts a report has put into its rows.
fn drawn(d: &Data) -> usize { d.pictures.len() + d.rows.iter().filter(|r| r.chart.is_some()).count() }
/// Named areas of a document and its charts, which 1C counts among them.
pub(crate) fn areas(o: &Rc<Obj>) -> Vec<(String, Value)> {
    let Some(s) = sheet(o) else { return vec![] };
    let data = s.data.borrow();
    let charts = data.pictures.iter().enumerate().filter(|(_, picture)| picture.gantt.is_some()).map(|(at, picture)| (picture.name.clone(), Value::obj(Obj::Drawing(o.clone(), at))));
    data.names.iter().map(|(name, area)| (name.clone(), Value::obj(Obj::Area(o.clone(), *area)))).chain(charts).collect()
}
/// The row of the chart with this number among the drawings.
fn chart_row(d: &Data, k: usize) -> Option<usize> { let n = k.checked_sub(d.pictures.len())?; d.rows.iter().enumerate().filter(|r| r.1.chart.is_some()).nth(n).map(|r| r.0) }
/// `sizes`: endings of names in a set of pictures, the best one first: `200.png` is made for a screen of double density.
pub fn common_picture(i: &Interp, name: &str, sizes: &[&str]) -> Res<Rc<Image>> {
    // a common picture of the configuration: the file beside its description, the name in any case
    let low = name.to_lowercase();
    let all = i.cfg.root.join("CommonPictures");
    let dir = std::fs::read_dir(&all).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == low)).map(|p| p.join("Ext").join("Picture"));
    let p = dir.and_then(|dir| std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg") || e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("zip")))).ok_or_else(|| format!("Картинка «{name}» не найдена в общих картинках"))?;
    Ok(Rc::new(if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) { Image::new(crate::zip::one_of(std::fs::read(&p).map_err(|e| e.to_string())?, sizes)?)? } else { Image::read(&p)? }))
}
/// A picture of the language: `Новый Картинка`, `БиблиотекаКартинок.Имя`.
pub(crate) fn picture_of(i: &Interp, v: &Value) -> Res<Option<Rc<Image>>> {
    Ok(match v {
        Value::Undefined => None,
        Value::Obj(o) => match &**o { Obj::Picture(p) => p.clone(), Obj::Bytes(b) => Some(Rc::new(Image::new((**b).clone())?)), _ => return Err("Нужна картинка".into()) },
        Value::Sys(k, name) if &**k == "Картинка" => {
            return common_picture(i, name, &["100.png", "picture.png", ".png", ".svg"]).map(Some)
        }
        Value::Str(p) => Some(Rc::new(Image::read(Path::new(&**p))?)),
        _ => return Err("Нужна картинка".into()),
    })
}
pub fn sheet(o: &Rc<Obj>) -> Option<&Sheet> { match &**o { Obj::Sheet(s) => Some(s), _ => None } }
fn omitted(v: &Value) -> bool { matches!(v, Value::Sys(x, _) if &**x == "\0omitted") }
/// A colour of the language and back.
pub fn color_value(c: [u8; 3]) -> Value { Value::Sys("Цвет".into(), format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]).into()) }
pub(crate) fn font_value(f: &Font) -> Value { Value::Sys("Шрифт".into(), format!("{}, {}, {}{}{}{}", f.name, f.size, if f.bold { "b" } else { "" }, if f.italic { "i" } else { "" }, if f.under { "u" } else { "" }, if f.strike { "s" } else { "" }).into()) }
pub(crate) fn font_of(t: &str) -> Option<Font> { let mut p = t.rsplitn(3, ", "); let (m, s, n) = (p.next()?, p.next()?, p.next()?); Some(Font { name: n.into(), size: s.parse().ok()?, bold: m.contains('b'), italic: m.contains('i'), under: m.contains('u'), strike: m.contains('s') }) }

/// Fields of `ВерхнийКолонтитул` and `НижнийКолонтитул`.
const BAND: [(&str, &str, &str); 7] = [("Выводить", "выводить", "enabled"), ("НачальнаяСтраница", "начальнаястраница", "startpage"), ("ТекстСлева", "текстслева", "lefttext"), ("ТекстВЦентре", "текствцентре", "centertext"), ("ТекстСправа", "текстсправа", "righttext"), ("Шрифт", "шрифт", "font"), ("ВертикальноеПоложение", "вертикальноеположение", "verticalalign")];
/// The Russian name of a field of a band by either one.
pub(crate) fn band_ru(low: &str) -> Option<&'static str> { BAND.iter().find(|b| b.1 == low || b.2 == low).map(|b| b.1) }
impl Sheet {
    /// `name`: of the property in lower case. The band is made at the first look at it.
    fn band(&self, name: &'static str) -> Value {
        self.props.borrow_mut().entry(name).or_insert_with(|| {
            let v = RefCell::new(vec![]);
            let all = [Value::Bool(false), Value::int(1), Value::str(""), Value::str(""), Value::str(""), font_value(&Font::default()), Value::Sys("ВертикальноеПоложение".into(), if name.starts_with('в') { "Верх" } else { "Низ" }.into())];
            for (b, x) in BAND.iter().zip(all) { let _ = struct_put(&v, b.0, x); }
            Value::obj(Obj::Band(Rc::new(Obj::Struct(v))))
        }).clone()
    }
}
impl Interp {
    /// What a cell shows with the parameters of its area.
    fn filled(&self, d: &mut Data, params: &Rc<Obj>) -> Res<()> {
        let get = |n: &str| self.get(&Value::Obj(params.clone()), &n.to_lowercase()).unwrap_or(Value::Undefined);
        for c in d.rows.iter_mut().flat_map(|r| r.cells.values_mut()) {
            match c.fill {
                Fill::Param if !c.param.is_empty() => {
                    let v = get(&c.param);
                    c.text = if c.style.format.is_empty() { self.text(&v)? } else { self.text(&self.format(&v, &c.style.format)?)? };
                    c.value = Some(v);
                }
                Fill::Template => {
                    let mut t = c.text.clone();
                    for n in marks(&c.text) { t = t.replace(&format!("[{n}]"), &self.text(&get(n))?) }
                    c.text = t;
                }
                _ => {}
            }
            if !c.detail.is_empty() { let v = get(&c.detail); if !matches!(v, Value::Undefined) { c.details = Some(v) } }
            (c.fill, c.param, c.detail) = (Fill::Text, String::new(), String::new());
        }
        Ok(())
    }
    fn area(&self, d: &Data, a: &[Value]) -> Res<Area> {
        let n = |i: usize| -> Res<Option<usize>> { a.get(i).filter(|v| !omitted(v) && !matches!(v, Value::Undefined)).map(crate::interp::idx).transpose().map(|n| n.and_then(|n| n.checked_sub(1))) };
        match a.first() {
            Some(Value::Str(t)) => d.find(t).ok_or_else(|| format!("Область «{t}» не найдена").into()),
            Some(Value::Obj(o)) => match &**o { Obj::Area(_, a) => Ok(*a), _ => Err("Нужно имя области или номера строк и колонок".into()) },
            _ => { let (t, l, b, r) = (n(0)?, n(1)?, n(2)?, n(3)?); Ok(Area { rows: t.map(|t| (t, b.unwrap_or(t).max(t))).or(b.map(|b| (0, b))), cols: l.map(|l| (l, r.unwrap_or(l).max(l))).or(r.map(|r| (0, r))) }) }
        }
    }
    pub(crate) fn sheet_get(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        Ok(Some(match low {
            "параметры" | "parameters" => Value::obj(Obj::Params(s.params.clone())),
            "высотатаблицы" | "tableheight" => Value::int(s.data.borrow().size().0 as i64),
            "ширинатаблицы" | "tablewidth" => Value::int(s.data.borrow().size().1 as i64),
            "области" | "areas" => Value::obj(Obj::Areas(o.clone())),
            "рисунки" | "drawings" => Value::obj(Obj::Drawings(o.clone())),
            "текущаяобласть" | "currentarea" => { let c = s.chosen.borrow(); let [t, l, b, r] = c.last().copied().unwrap_or_default(); Value::obj(Obj::Area(o.clone(), Area { rows: Some((t, b)), cols: Some((l, r)) })) }
            "выделенныеобласти" | "selectedareas" => self.selected(o),
            "верхнийколонтитул" | "header" => s.band("верхнийколонтитул"), "нижнийколонтитул" | "footer" => s.band("нижнийколонтитул"),
            _ if repeats(low).is_some() => { let d = s.data.borrow(); match repeats(low).and_then(|p| s.props.borrow().get(p).cloned()) { Some(Value::Str(t)) => d.find(&t).map_or(Value::Undefined, |a| Value::obj(Obj::Area(o.clone(), a))), _ => Value::Undefined } }
            _ => match s.prop(low) { Some(v) => v, None => return Ok(None) },
        }))
    }
    pub(crate) fn selected(&self, o: &Rc<Obj>) -> Value { Value::obj(Obj::Array(RefCell::new(sheet(o).map(|s| s.chosen.borrow().iter().map(|[t, l, b, r]| Value::obj(Obj::Area(o.clone(), Area { rows: Some((*t, *b)), cols: Some((*l, *r)) }))).collect()).unwrap_or_default()))) }
    pub(crate) fn sheet_set(&self, s: &Sheet, low: &str, v: Value) -> Res<()> {
        match low {
            "текущаяобласть" | "currentarea" => { if let Value::Obj(a) = &v { if let Obj::Area(_, a) = &**a { let b = s.data.borrow().bounds(*a); *s.chosen.borrow_mut() = vec![b] } } }
            "верхнийколонтитул" | "header" | "нижнийколонтитул" | "footer" => return Err("Колонтитул меняется через свои поля: ВерхнийКолонтитул.ТекстСлева".into()),
            _ if repeats(low).is_some() => {
                let p = repeats(low).unwrap_or_default();
                let rows = p.ends_with("строки");
                let t = match &v {
                    Value::Undefined => { s.props.borrow_mut().remove(p); return Ok(()) }
                    Value::Str(t) if s.data.borrow().find(t).is_some() => t.to_string(),
                    Value::Obj(x) => match &**x {
                        // the area of whole rows or columns; the document itself is not kept inside of itself
                        Obj::Area(_, a) => { let [t, l, b, r] = s.data.borrow().bounds(*a); if rows { format!("R{}:R{}", t + 1, b + 1) } else { format!("C{}:C{}", l + 1, r + 1) } }
                        _ => return Err("Нужна область табличного документа".into()),
                    },
                    _ => return Err("Нужна область табличного документа".into()),
                };
                s.props.borrow_mut().insert(p, Value::str(&t));
            }
            _ => { let p = prop(low).ok_or("Поле объекта не обнаружено")?; s.props.borrow_mut().insert(p.0, v); }
        }
        Ok(())
    }
    pub(crate) fn sheet_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        let source = || -> Res<Data> {
            let Some(Value::Obj(x)) = a.first() else { return Err("Нужен табличный документ или область".into()) };
            match &**x {
                Obj::Sheet(x) => { let mut d = x.data.borrow().clone(); self.filled(&mut d, &x.params)?; Ok(d) }
                Obj::Area(x, a) => Ok(sheet(x).map(|s| s.data.borrow().cut(*a)).unwrap_or_default()),
                _ => Err("Нужен табличный документ или область".into()),
            }
        };
        Ok(Some(match low {
            "получитьобласть" | "getarea" => { let d = s.data.borrow(); let c = d.cut(self.area(&d, a)?); Value::obj(Obj::Sheet(Box::new(Sheet::new(c)))) }
            "область" | "area" => { let r = self.area(&s.data.borrow(), a)?; Value::obj(Obj::Area(o.clone(), r)) }
            "вывести" | "put" => {
                let mut x = source()?;
                // the depth among groups: said by the caller when rows are grouped by themselves, else that of the group being made
                let level = match a.get(1).filter(|v| !omitted(v) && !matches!(v, Value::Undefined)) { Some(v) if s.auto.get() => Some(crate::interp::idx(v)?.min(255) as u8), _ => s.group.get() };
                if let Some(l) = level { for r in &mut x.rows { r.level = Some(l) } }
                let mut d = s.data.borrow_mut();
                if d.width == 0.0 { d.width = x.width }
                if d.from.is_empty() { d.from = x.from.clone() }
                let top = d.rows.len();
                s.last.set(Some((top, x.size().1)));
                d.rows.extend(x.rows);
                d.pictures.extend(x.pictures.into_iter().map(|mut p| { p.rows = (p.rows.0 + top, p.rows.1 + top); p }));
                Value::obj(Obj::Area(o.clone(), Area { rows: Some((top, d.rows.len().max(top + 1) - 1)), cols: None }))
            }
            "присоединить" | "join" => {
                let x = source()?;
                let mut d = s.data.borrow_mut();
                if d.width == 0.0 { d.width = x.width }
                if d.from.is_empty() { d.from = x.from.clone() }
                let (top, left) = s.last.get().unwrap_or((0, d.size().1));
                let (w, wide) = (x.size().1, d.width);
                let n = x.rows.len();
                for (k, r) in x.rows.into_iter().enumerate() {
                    let to = d.row(top + k);
                    to.cols = beside(&to.cols, left, &r.cols, wide);
                    to.height = match (to.height, r.height) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) };
                    to.chart = to.chart.take().or(r.chart);
                    to.cells.extend(r.cells.into_iter().map(|(c, x)| (c + left, x)));
                }
                d.pictures.extend(x.pictures.into_iter().map(|mut p| { p.rows = (p.rows.0 + top, p.rows.1 + top); p.cols = (p.cols.0 + left, p.cols.1 + left); p }));
                s.last.set(Some((top, left + w)));
                Value::obj(Obj::Area(o.clone(), Area { rows: Some((top, top + n.max(1) - 1)), cols: Some((left, left + w.max(1) - 1)) }))
            }
            "вставитьобласть" | "insertarea" => {
                let (Some(Value::Obj(f)), Some(Value::Obj(t))) = (a.first(), a.get(1)) else { return Err("Нужны две области".into()) };
                let (Obj::Area(f, fa), Obj::Area(_, ta)) = (&**f, &**t) else { return Err("Нужны две области".into()) };
                let x = sheet(f).map(|s| s.data.borrow().cut(*fa)).unwrap_or_default();
                let mut d = s.data.borrow_mut();
                let [top, left, ..] = d.bounds(*ta);
                if matches!(a.get(2), Some(Value::Sys(_, shift)) if &**shift == "ПоВертикали") { d.push_down(top, x.rows.iter().map(|row| (row.height, row.cols.clone())).collect()) }
                for (k, r) in x.rows.into_iter().enumerate() { d.row(top + k).cells.extend(r.cells.into_iter().map(|(c, x)| (c + left, x))) }
                Value::Undefined
            }
            "удалитьобласть" | "deletearea" => { let Some(Value::Obj(x)) = a.first() else { return Err("Нужна область".into()) }; if let Obj::Area(_, x) = &**x { s.data.borrow_mut().remove(*x, match a.get(1) { Some(Value::Sys(_, h)) => h, _ => "" }) } Value::Undefined }
            "очистить" | "clear" => { s.clear(); Value::Undefined }
            "вывестигоризонтальныйразделительстраниц" | "puthorizontalpagebreak" => { if let Some(r) = s.data.borrow_mut().rows.last_mut() { r.page = true } Value::Undefined }
            // a page ends after the last column that was joined
            "вывестивертикальныйразделительстраниц" | "putverticalpagebreak" => { let mut d = s.data.borrow_mut(); let c = s.last.get().map_or_else(|| d.size().1, |l| l.1); if c > 0 && !d.breaks.contains(&(c - 1)) { d.breaks.push(c - 1); d.breaks.sort_unstable() } Value::Undefined }
            "начатьавтогруппировкустрок" | "startrowautogrouping" => { s.auto.set(true); s.group.set(Some(0)); Value::Undefined }
            "закончитьавтогруппировкустрок" | "endrowautogrouping" => { s.auto.set(false); s.group.set(None); Value::Undefined }
            // the row put before the group is its header: the group may be folded under it
            "начатьгруппустрок" | "startrowgroup" => {
                let was = s.group.get();
                s.group.set(Some(was.map_or(1, |d| d.saturating_add(1))));
                let mut d = s.data.borrow_mut();
                if let Some(r) = d.rows.len().checked_sub(1) {
                    if was.is_none() && d.rows[r].level.is_none() { d.rows[r].level = Some(0) }
                    if a.get(1).is_some_and(|v| !omitted(v) && matches!(v, Value::Bool(false))) { s.folded.borrow_mut().insert(r); }
                }
                Value::Undefined
            }
            "закончитьгруппустрок" | "endrowgroup" => { s.group.set(s.group.get().map(|d| d.saturating_sub(1))); Value::Undefined }
            "показатьуровеньгруппировокстрок" | "showrowgrouplevel" => { s.show_level(a.first().map_or(Ok(0), crate::interp::secs)?.clamp(0, 255) as u8); Value::Undefined }
            "количествоуровнейгруппировокстрок" | "rowgrouplevelcount" => Value::int(s.data.borrow().rows.iter().filter_map(|r| r.level).max().map_or(0, |l| l as i64)),
            // columns are not grouped
            "количествоуровнейгруппировокколонок" | "columngrouplevelcount" => Value::int(0),
            "начатьавтогруппировкуколонок" | "startcolumnautogrouping" | "закончитьавтогруппировкуколонок" | "endcolumnautogrouping" | "начатьгруппуколонок" | "startcolumngroup" | "закончитьгруппуколонок" | "endcolumngroup" | "показатьуровеньгруппировокколонок" | "showcolumngrouplevel" => Value::Undefined,
            "проверитьвывод" | "checkput" | "проверитьприсоединение" | "checkjoin" => {
                // a document, an area or an array of them
                let one = |v: &Value| -> Res<Data> { match v { Value::Obj(x) => match &**x { Obj::Sheet(x) => { let mut d = x.data.borrow().clone(); self.filled(&mut d, &x.params)?; Ok(d) } Obj::Area(x, a) => Ok(sheet(x).map(|s| s.data.borrow().cut(*a)).unwrap_or_default()), _ => Err("Нужен табличный документ или массив таких документов".into()) }, _ => Err("Нужен табличный документ или массив таких документов".into()) } };
                let v = a.first().ok_or("Недостаточно фактических параметров")?;
                let all = match v { Value::Obj(x) => match &**x { Obj::Array(l) => l.borrow().iter().map(one).collect::<Res<Vec<_>>>()?, _ => vec![one(v)?] }, _ => vec![one(v)?] };
                Value::Bool(if low.ends_with("вывод") || low == "checkput" { crate::pages::may_put(s, &all) } else { let left = s.last.get().map_or_else(|| s.data.borrow().size().1, |l| l.1); crate::pages::may_join(s, left, &all) })
            }
            "количествостраниц" | "pagecount" => Value::int(crate::pages::Paged::of(s, crate::pages::turned(s)).pages.len() as i64),
            "получитьвыделенныеобласти" | "getselectedareas" => self.selected(o),
            "найтитекст" | "findtext" => {
                let t = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?.to_lowercase();
                let at = s.data.borrow().rows.iter().enumerate().find_map(|(r, x)| x.cells.iter().find(|c| c.1.text.to_lowercase().contains(&t)).map(|c| (r, *c.0)));
                at.map_or(Value::Undefined, |(r, c)| Value::obj(Obj::Area(o.clone(), Area { rows: Some((r, r)), cols: Some((c, c)) })))
            }
            "показать" | "show" => { let title = a.iter().find_map(|v| if let Value::Str(t) = v { Some(t.to_string()) } else { None }).unwrap_or_else(|| "Табличный документ".into()); self.asks.borrow_mut().push(crate::form::Ask::Sheet { sheet: o.clone(), title, print: false }); Value::Undefined }
            // `Истина` is the older «do not show the dialog»
            "напечатать" | "print" if matches!(a.first(), Some(Value::Bool(true))) || matches!(a.first(), Some(Value::Sys(k, v)) if &**k == "РежимИспользованияДиалогаПечати" && &**v == "НеИспользовать") => {
                let p = crate::pages::Paged::of(s, crate::pages::turned(s));
                let sent = crate::printer::Job::of(s, &p, "").start(&self.spool.borrow(), || {});
                // a window does not wait long for a service that is silent: the answer is shown when it comes
                let wait = std::time::Duration::from_secs(if self.picks.get().is_some() { 2 } else { 600 });
                match sent.recv_timeout(wait) { Ok(r) => { r?; } Err(_) => self.asks.borrow_mut().push(crate::form::Ask::Printing(sent)) }
                Value::Undefined
            }
            "напечатать" | "print" => { self.asks.borrow_mut().push(crate::form::Ask::Sheet { sheet: o.clone(), title: "Печать".into(), print: true }); Value::Undefined }
            "записать" | "write" => {
                let to = a.first().ok_or("Недостаточно фактических параметров")?;
                if let Some(crate::wire::Thing::Stream(stream)) = crate::wire::thing(to) {
                    // a stream has no name whose end could say the format; 1C writes MXL then, we do not have it
                    let Some(Value::Sys(_, kind)) = a.get(1) else { return Err(t!("Записать: для потока укажите тип файла табличного документа").to_string().into()) };
                    stream.write(&crate::sheet_out::save_sheet(s, &kind.to_uppercase(), "")?)?;
                    return Ok(Some(Value::Undefined))
                }
                let p = self.text(to)?;
                let kind = match a.get(1) { Some(Value::Sys(_, k)) => k.to_uppercase(), _ => Path::new(&p).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default() };
                let bytes = crate::sheet_out::save_sheet(s, &kind, &Path::new(&p).file_stem().unwrap_or_default().to_string_lossy())?;
                crate::allow::write(&p)?;
                std::fs::write(&p, bytes).map_err(|e| format!("{p}: {}", crate::files::why(std::path::Path::new(&p), e)))?;
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn area_get(&self, o: &Rc<Obj>, a: Area, low: &str) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        let d = s.data.borrow();
        let [t, l, b, r] = d.bounds(a);
        let c = d.rows.get(t).and_then(|x| x.cells.get(&l)).cloned().unwrap_or_default();
        let side = |a: Option<Align>, n: &str, d: &str| Value::Sys(n.into(), match a { Some(Align::Left) => "Лево", Some(Align::Center | Align::Middle) => "Центр", Some(Align::Right) => "Право", Some(Align::Justify) => "ПоШирине", Some(Align::Top) => "Верх", Some(Align::Bottom) => "Низ", None => d }.into());
        let line = |k: usize| Value::Sys("ТипЛинииЯчейкиТабличногоДокумента".into(), if c.style.border[k].unwrap_or(0) == 0 { "НетЛинии" } else { "Сплошная" }.into());
        Ok(Some(match low {
            "текст" | "text" => Value::str(&c.text),
            "значение" | "value" => c.value.unwrap_or(Value::Undefined),
            "расшифровка" | "details" => c.details.unwrap_or(Value::Undefined),
            "примечание" | "comment" => crate::extra::value(Note(o.clone(), (t, l))),
            "параметр" | "parameter" => Value::str(&c.param), "параметррасшифровки" | "detailsparameter" => Value::str(&c.detail),
            "верх" | "top" => Value::int(t as i64 + 1), "лево" | "left" => Value::int(l as i64 + 1), "низ" | "bottom" => Value::int(b as i64 + 1), "право" | "right" => Value::int(r as i64 + 1),
            "имя" | "name" => Value::str(&d.names.iter().find(|n| n.1 == a).map_or_else(|| match (a.rows, a.cols) { (Some(_), None) => format!("R{}:R{}", t + 1, b + 1), (None, Some(_)) => format!("C{}:C{}", l + 1, r + 1), _ if (t, l) == (b, r) => format!("R{}C{}", t + 1, l + 1), _ => format!("R{}C{}:R{}C{}", t + 1, l + 1, b + 1, r + 1) }, |n| n.0.clone())),
            "цветфона" | "backcolor" => c.style.back.map_or(Value::Sys("Цвет".into(), "".into()), color_value), "цветтекста" | "textcolor" => c.style.fore.map_or(Value::Sys("Цвет".into(), "".into()), color_value),
            "шрифт" | "font" => font_value(&c.style.font.clone().unwrap_or_default()),
            "горизонтальноеположение" | "horizontalalign" => side(c.style.across, "ГоризонтальноеПоложение", "Авто"), "вертикальноеположение" | "verticalalign" => side(c.style.down, "ВертикальноеПоложение", "Авто"),
            "ширинаколонки" | "columnwidth" => Value::Num(rust_decimal::Decimal::from(d.col(t, l) as i64) / rust_decimal::Decimal::from(8)), "высотастроки" | "rowheight" => Value::Num(rust_decimal::Decimal::from(d.rows.get(t).and_then(|r| r.height).unwrap_or(0.0) as i64) / rust_decimal::Decimal::from(4)),
            "размещениетекста" | "textplacement" => Value::Sys("ТипРазмещенияТекстаТабличногоДокумента".into(), if c.style.wrap { "Переносить" } else if c.style.cut { "Обрезать" } else { "Авто" }.into()),
            "формат" | "format" => Value::str(&c.style.format), "отступ" | "indent" => Value::int(c.style.indent as i64),
            "границаслева" | "leftborder" => line(0), "границасверху" | "topborder" => line(1), "границасправа" | "rightborder" => line(2), "границаснизу" | "bottomborder" => line(3),
            "заполнение" | "filltype" => Value::Sys("ТипЗаполненияОбластиТабличногоДокумента".into(), match c.fill { Fill::Text => "Текст", Fill::Param => "Параметр", Fill::Template => "Шаблон" }.into()),
            "видимость" | "visible" => Value::Bool(true),
            // our composition makes no headers whose width changes the whole document
            "режимизмененияразмераколонки" | "columnsizechangemode" => crate::dcs::sys("РежимИзмененияРазмера", "Обычный"),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn area_set(&self, o: &Rc<Obj>, a: Area, low: &str, v: Value) -> Res<()> {
        let Some(s) = sheet(o) else { return Ok(()) };
        let mut d = s.data.borrow_mut();
        let [t, l, b, r] = d.bounds(a);
        let number = |v: &Value| -> Res<f32> { crate::interp::num(v).map(|n| n.to_f32().unwrap_or(0.0)) };
        let tone = |v: &Value| match v { Value::Sys(_, c) => color(&self.cfg, c), _ => None };
        let line = |v: &Value| match v { Value::Sys(_, c) => Some(if &**c == "НетЛинии" { 0 } else { c.split(' ').nth(1).and_then(|w| w.parse().ok()).unwrap_or(1) }), _ => None };
        let place = |v: &Value| match v { Value::Sys(_, c) => match &**c { "Лево" => Some(Align::Left), "Центр" => Some(Align::Center), "Право" => Some(Align::Right), "ПоШирине" => Some(Align::Justify), "Верх" => Some(Align::Top), "Низ" => Some(Align::Bottom), _ => None }, _ => None };
        match low {
            "ширинаколонки" | "columnwidth" => {
                // in characters
                let w = number(&v)? * 8.0;
                let wide = d.width;
                for y in 0..=b { if a.rows.is_none() || y >= t { let x = d.row(y); let mut c = x.cols.to_vec(); if c.len() <= r { c.resize(r + 1, if wide > 0.0 { wide } else { WIDTH }) } c[l..=r].fill(w); x.cols = Rc::new(c) } }
                return Ok(())
            }
            "высотастроки" | "rowheight" => { let h = number(&v)? * 4.0; for y in t..=b { d.row(y).height = Some(h).filter(|h| *h > 0.0) } return Ok(()) }
            "имя" | "name" => { let n = self.text(&v)?; d.names.retain(|x| x.0 != n); d.names.push((n, a)); return Ok(()) }
            "видимость" | "visible" => { if !truth(&v)? { for y in t..=b { d.row(y).height = Some(0.0) } } return Ok(()) }
            _ => {}
        }
        let text = if matches!(low, "текст" | "text" | "параметр" | "parameter" | "параметррасшифровки" | "detailsparameter" | "формат" | "format") { self.text(&v)? } else { String::new() };
        // equal cells stay equal: one new style for each old one
        let mut done: Vec<(Rc<Style>, Rc<Style>)> = vec![];
        for y in t..=b { for x in l..=r {
            // a text of an area goes to its first cell
            if matches!(low, "текст" | "text" | "значение" | "value" | "расшифровка" | "details" | "параметр" | "parameter") && (y, x) != (t, l) { continue }
            let c = d.row(y).cells.at(x);
            match low {
                "текст" | "text" => { c.text = text.clone(); continue }
                "значение" | "value" => { c.text = if c.style.format.is_empty() { self.text(&v)? } else { self.text(&self.format(&v, &c.style.format)?)? }; c.value = Some(v.clone()); continue }
                "расшифровка" | "details" => { c.details = Some(v.clone()); continue }
                "параметр" | "parameter" => { (c.param, c.fill) = (text.clone(), Fill::Param); continue }
                "параметррасшифровки" | "detailsparameter" => { c.detail = text.clone(); continue }
                "заполнение" | "filltype" => { c.fill = match &v { Value::Sys(_, k) if &**k == "Параметр" => Fill::Param, Value::Sys(_, k) if &**k == "Шаблон" => Fill::Template, _ => Fill::Text }; continue }
                _ => {}
            }
            if let Some(n) = done.iter().find(|x| Rc::ptr_eq(&x.0, &c.style)) { c.style = n.1.clone(); continue }
            let mut n = (*c.style).clone();
            match low {
                "цветфона" | "backcolor" => n.back = tone(&v), "цветтекста" | "textcolor" => n.fore = tone(&v),
                "шрифт" | "font" => n.font = match &v { Value::Sys(k, f) if &**k == "Шрифт" => font_of(f), _ => None },
                "горизонтальноеположение" | "horizontalalign" => n.across = place(&v), "вертикальноеположение" | "verticalalign" => n.down = place(&v).map(|p| if p == Align::Center { Align::Middle } else { p }),
                "формат" | "format" => n.format = text.clone(), "отступ" | "indent" => n.indent = number(&v)? as u8,
                "размещениетекста" | "textplacement" => { let k = if let Value::Sys(_, k) = &v { &**k } else { "" }; (n.wrap, n.cut) = (k == "Переносить", matches!(k, "Обрезать" | "Забивать")) }
                "границаслева" | "leftborder" => n.border[0] = line(&v), "границасверху" | "topborder" => n.border[1] = line(&v), "границасправа" | "rightborder" => n.border[2] = line(&v), "границаснизу" | "bottomborder" => n.border[3] = line(&v),
                "ориентациятекста" | "textorientation" => n.turned = number(&v)? != 0.0,
                "цветрамки" | "bordercolor" | "защита" | "protection" | "гиперссылка" | "hyperlink" | "узор" | "pattern" | "содержитзначение" | "containsvalue" | "типзначения" | "valuetype" | "автовысотастроки" | "autorowheight" | "режимизмененияразмераколонки" | "columnsizechangemode" => return Ok(()),
                _ => return Err("Поле объекта не обнаружено".into()),
            }
            let n = Rc::new(n);
            done.push((c.style.clone(), n.clone()));
            c.style = n;
        } }
        Ok(())
    }
    pub(crate) fn area_call(&self, o: &Rc<Obj>, a: Area, low: &str, v: &[Value]) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        let mut d = s.data.borrow_mut();
        let [t, l, b, r] = d.bounds(a);
        match low {
            "объединить" | "merge" => {
                for y in t..=b { d.row(y).cells.retain(|c, _| (y, *c) == (t, l) || *c < l || *c > r) }
                d.row(t).cells.at(l).span = (r - l, b - t);
            }
            "разъединить" | "unmerge" => { if let Some(c) = d.row(t).cells.get_mut(&l) { c.span = (0, 0) } }
            // each area keeps the widths of its columns anyway
            "создатьформатстрок" | "createformatofrows" => {}
            "очистить" | "clear" => for y in t..=b { d.row(y).cells.retain(|c, _| *c < l || *c > r) },
            // the left, top, right, bottom of the whole area
            "обвести" | "outline" => for (k, v) in v.iter().take(4).enumerate() {
                let Value::Sys(_, w) = v else { continue };
                if omitted(v) { continue }
                let w = Some(if &**w == "НетЛинии" { 0 } else { w.split(' ').nth(1).and_then(|w| w.parse().ok()).unwrap_or(1) });
                for y in t..=b { for x in l..=r { if [x == l, y == t, x == r, y == b][k] { let c = d.row(y).cells.at(x); let mut n = (*c.style).clone(); n.border[k] = w; c.style = Rc::new(n) } } }
            },
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
    pub(crate) fn areas_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let mut all = areas(o);
        let need = || a.first().ok_or("Недостаточно фактических параметров");
        Ok(Some(match low {
            "количество" | "count" => Value::int(all.len() as i64),
            "найти" | "find" => { let name = self.text(need()?)?.to_lowercase(); all.into_iter().find(|one| one.0.to_lowercase() == name).map_or(Value::Undefined, |one| one.1) }
            "получить" | "get" => { let at = crate::interp::idx(need()?)?; if at >= all.len() { return Err("Индекс за границами".into()) } all.swap_remove(at).1 }
            _ => return Ok(None),
        }))
    }
    // ---- drawings: pictures on a document
    /// `Рисунки.Имя`, `Рисунки[0]`.
    pub(crate) fn drawings_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> {
        let s = sheet(o)?;
        let k = s.data.borrow().pictures.iter().position(|p| p.name.to_lowercase() == low)?;
        Some(Value::obj(Obj::Drawing(o.clone(), k)))
    }
    pub(crate) fn drawings_nth(&self, o: &Rc<Obj>, i: usize) -> Option<Value> { sheet(o).filter(|s| i < drawn(&s.data.borrow())).map(|_| Value::obj(Obj::Drawing(o.clone(), i))) }
    pub(crate) fn drawings_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        let need = |i: usize| a.get(i).ok_or("Недостаточно фактических параметров");
        Ok(Some(match low {
            "количество" | "count" => Value::int(drawn(&s.data.borrow()) as i64),
            "добавить" | "add" | "вставить" | "insert" => {
                let chart = match a.first() { Some(Value::Sys(_, k)) if !matches!(&**k, "Картинка" | "Picture") => Some(crate::placed::Placed::new(k).ok_or_else(|| format!("Рисунок «{k}» пока не поддерживается: есть картинки и диаграммы"))?), _ => None };
                let mut d = s.data.borrow_mut();
                let name = (1..).map(|n| format!("Р{n}")).find(|n| !d.pictures.iter().any(|p| p.name == *n)).unwrap_or_default();
                d.pictures.push(Picture { gantt: chart, ..Picture::new(&name) });
                Value::obj(Obj::Drawing(o.clone(), d.pictures.len() - 1))
            }
            "найти" | "find" => { let n = self.text(need(0)?)?.to_lowercase(); self.drawings_get(o, &n).unwrap_or(Value::Undefined) }
            "индекс" | "indexof" => match need(0)? { Value::Obj(x) => match &**x { Obj::Drawing(_, k) => Value::int(*k as i64), _ => Value::int(-1) }, _ => Value::int(-1) },
            "удалить" | "delete" => {
                let k = match need(0)? { Value::Obj(x) => match &**x { Obj::Drawing(_, k) => *k, _ => return Err("Нужен рисунок".into()) }, v => crate::interp::idx(v)? };
                let mut d = s.data.borrow_mut();
                if k < d.pictures.len() { d.pictures.remove(k); } else if let Some(r) = chart_row(&d, k) {
                    // the rows a report has left for its chart stay
                    let high = crate::pages::Lay::with_charts(&d, &Default::default()).high(r);
                    (d.rows[r].chart, d.rows[r].height) = (None, Some(high * 3.0));
                }
                Value::Undefined
            }
            "очистить" | "clear" => { s.data.borrow_mut().pictures.clear(); Value::Undefined }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn drawing_get(&self, o: &Rc<Obj>, k: usize, low: &str) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        let d = s.data.borrow();
        let lay = || crate::pages::Lay::with_charts(&d, &Default::default());
        if let Some(r) = chart_row(&d, k) {
            let q = || lay().plot(r).unwrap_or_default().map(|x| x / crate::pages::MM);
            let mm = |x: f32| Value::Num(rust_decimal::Decimal::from_f32_retain(x).unwrap_or_default().round_dp(2).normalize());
            return Ok(Some(match low { "имя" | "name" => Value::str(&format!("Диаграмма{}", k + 1 - d.pictures.len())), "типрисунка" | "drawingtype" => Value::Sys("ТипРисункаТабличногоДокумента".into(), "Диаграмма".into()), "лево" | "left" => mm(q()[0]), "верх" | "top" => mm(q()[1]), "ширина" | "width" => { let q = q(); mm(q[2] - q[0]) } "высота" | "height" => { let q = q(); mm(q[3] - q[1]) } _ => return Ok(None) }))
        }
        let Some(p) = d.pictures.get(k) else { return Err("Рисунок удалён".into()) };
        let frame = || lay().frame(p);
        // as in 1C: millimetres, not dots
        let mm = |x: f32| Value::Num(rust_decimal::Decimal::from_f32_retain(x / crate::pages::MM).unwrap_or_default().round_dp(2).normalize());
        Ok(Some(match low {
            "имя" | "name" => Value::str(&p.name),
            "картинка" | "picture" => Value::obj(Obj::Picture(p.image.clone())),
            "лево" | "left" => mm(frame()[0]), "верх" | "top" => mm(frame()[1]), "ширина" | "width" => { let f = frame(); mm(f[2] - f[0]) } "высота" | "height" => { let f = frame(); mm(f[3] - f[1]) }
            "размеркартинки" | "picturesize" => Value::Sys("РазмерКартинки".into(), match p.fit { Fit::Real => "РеальныйРазмер", Fit::Stretch => "Растянуть", Fit::Keep => "Пропорционально" }.into()),
            "типрисунка" | "drawingtype" => Value::Sys("ТипРисункаТабличногоДокумента".into(), p.gantt.as_ref().map_or("Картинка", |g| g.kind()).into()),
            "объект" | "object" if p.gantt.is_some() => p.gantt.as_ref().map_or(Value::Undefined, |g| g.value()),
            "текст" | "text" | "подсказка" | "tooltip" | "расшифровка" | "details" => Value::str(""),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn drawing_set(&self, o: &Rc<Obj>, k: usize, low: &str, v: Value) -> Res<()> {
        let Some(s) = sheet(o) else { return Ok(()) };
        let image = if matches!(low, "картинка" | "picture") { picture_of(self, &v)? } else { None };
        let mut d = s.data.borrow_mut();
        let lay = crate::pages::Lay::with_charts(&d, &Default::default());
        let Some(p) = d.pictures.get_mut(k) else { return Err("Рисунок удалён".into()) };
        let number = |v: &Value| -> Res<f32> { crate::interp::num(v).map(|n| n.to_f32().unwrap_or(0.0).max(0.0) * crate::pages::MM) };
        let f = lay.frame(p);
        match low {
            "имя" | "name" => p.name = self.text(&v)?,
            "картинка" | "picture" => p.image = image,
            "размеркартинки" | "picturesize" => p.fit = match &v { Value::Sys(_, k) => match &**k { "РеальныйРазмер" | "Черепица" | "АвтоРазмер" => Fit::Real, "Пропорционально" => Fit::Keep, _ => Fit::Stretch }, _ => Fit::Stretch },
            // the frame moves in millimetres, the other edges stay
            "лево" | "left" => { let x = number(&v)?; lay.anchor(p, [x, f[1], x + f[2] - f[0], f[3]]) }
            "верх" | "top" => { let y = number(&v)?; lay.anchor(p, [f[0], y, f[2], y + f[3] - f[1]]) }
            "ширина" | "width" => lay.anchor(p, [f[0], f[1], f[0] + number(&v)?, f[3]]),
            "высота" | "height" => lay.anchor(p, [f[0], f[1], f[2], f[1] + number(&v)?]),
            "текст" | "text" | "подсказка" | "tooltip" | "расшифровка" | "details" | "цветфона" | "backcolor" | "цветлинии" | "linecolor" | "линия" | "line" | "прозрачныйфон" | "transparentbackground" | "видимость" | "visible" => {}
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        Ok(())
    }
    pub(crate) fn drawing_call(&self, o: &Rc<Obj>, k: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Some(s) = sheet(o) else { return Ok(None) };
        Ok(Some(match low {
            // over an area: its cells, whole
            "расположить" | "place" => {
                let area = { let d = s.data.borrow(); self.area(&d, a)? };
                let mut d = s.data.borrow_mut();
                let [t, l, b, r] = d.bounds(area);
                let Some(p) = d.pictures.get_mut(k) else { return Err("Рисунок удалён".into()) };
                (p.rows, p.cols, p.offset) = ((t, b + 1), (l, r + 1), [0.0; 4]);
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn picture_call(&self, p: &Option<Rc<Image>>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "получитьдвоичныеданные" | "getbinarydata" => Value::obj(Obj::Bytes(Rc::new(p.as_ref().map(|i| i.bytes.clone()).unwrap_or_default()))),
            "записать" | "write" => { let path = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?; crate::allow::write(&path)?; std::fs::write(&path, p.as_ref().map(|i| &i.bytes[..]).unwrap_or(&[])).map_err(|e| format!("{path}: {}", crate::files::why(std::path::Path::new(&path), e)))?; Value::Undefined }
            "формат" | "format" => Value::Sys("ФорматКартинки".into(), match p.as_ref().map(|i| i.kind) { Some(crate::picture::Kind::Png) => "PNG", Some(crate::picture::Kind::Jpeg) => "JPG", None => "Неизвестный" }.into()),
            "ширина" | "width" => Value::int(p.as_ref().map_or(0, |image| image.width).into()),
            "высота" | "height" => Value::int(p.as_ref().map_or(0, |image| image.height).into()),
            "размер" | "size" => { let s = RefCell::new(vec![]); let (w, h) = p.as_ref().map_or((0, 0), |i| (i.width, i.height)); struct_put(&s, "Ширина", Value::int(w as i64))?; struct_put(&s, "Высота", Value::int(h as i64))?; Value::obj(Obj::Struct(s)) }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn bytes_call(&self, b: &Rc<Vec<u8>>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "размер" | "size" => Value::int(b.len() as i64),
            "записать" | "write" => { let path = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?; crate::allow::write(&path)?; std::fs::write(&path, &b[..]).map_err(|e| format!("{path}: {}", crate::files::why(std::path::Path::new(&path), e)))?; Value::Undefined }
            "открытьпотокдлячтения" | "openstreamforread" => Value::obj(Obj::Wire(Box::new(crate::wire::Thing::Stream(Rc::new(crate::raw::Stream::shared(b.clone())))))),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn params_method(&self, p: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Obj::Struct(s) = &**p else { return Ok(None) };
        let need = |i: usize| a.get(i).ok_or("Недостаточно фактических параметров");
        Ok(Some(match low {
            "количество" | "count" => Value::int(s.borrow().len() as i64),
            "получить" | "get" => s.borrow().get(crate::interp::idx(need(0)?)?).map(|n| n.value.clone()).ok_or("Индекс за границами")?,
            "установить" | "set" => { let i = crate::interp::idx(need(0)?)?; s.borrow_mut().get_mut(i).ok_or("Индекс за границами")?.value = need(1)?.clone(); Value::Undefined }
            "заполнить" | "fill" => {
                let from = need(0)?.clone();
                let names: Vec<Text> = s.borrow().iter().map(|n| n.low.clone()).collect();
                for (i, n) in names.iter().enumerate() { if let Ok(v) = self.get(&from, n) { s.borrow_mut()[i].value = v } }
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }

    // ---- templates
    /// `ПолучитьМакет` of an object (`meta`) or `ПолучитьОбщийМакет`.
    pub(crate) fn template(&self, meta: Option<usize>, name: &str) -> Res {
        let dir = match meta { Some(m) => self.meta(m).dir.join("Templates"), None => self.cfg.root.join("CommonTemplates") };
        // the template may be given by its metadata, whose text is the full name
        let name = name.rsplit('.').next().unwrap_or(name);
        let low = name.to_lowercase();
        let file = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "xml") && p.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == low)).ok_or_else(|| format!("Макет «{name}» не найден"))?;
        let ext = file.with_extension("").join("Ext");
        let kind = { let t = crate::meta::read(&file)?; let d = crate::meta::parse(&file, &t)?; d.descendants().find(|n| n.tag_name().name() == "TemplateType").and_then(|n| n.text()).unwrap_or("").trim().to_string() };
        match kind.as_str() {
            "SpreadsheetDocument" => {
                let p = ext.join("Template.xml");
                if let Some(d) = self.sheets.borrow().get(&p) { return Ok(Value::obj(Obj::Sheet(Box::new(Sheet::new((**d).clone()))))) }
                let mut d = read(&self.cfg, &p)?;
                d.from = match meta { Some(m) => format!("{}.{}.{name}", self.meta(m).word(), self.meta(m).name), None => format!("Макет.{name}") }.to_lowercase().into();
                let d = Rc::new(d);
                self.sheets.borrow_mut().insert(p, d.clone());
                Ok(Value::obj(Obj::Sheet(Box::new(Sheet::new((*d).clone())))))
            }
            "DataCompositionSchema" => Ok(crate::dcs::read(&self.cfg, &ext.join("Template.xml"))?),
            "TextDocument" => Ok(Value::obj(Obj::Text(RefCell::new(crate::meta::read(&ext.join("Template.txt"))?.replace("\r\n", "\n"))))),
            "HTMLDocument" => {
                // a page for each language
                let own = ext.join("Template").join(format!("{}.html", self.cfg.lang));
                let p = if own.exists() { own } else { std::fs::read_dir(ext.join("Template")).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "html")).ok_or("У макета нет страницы HTML")? };
                Ok(Value::obj(Obj::Text(RefCell::new(crate::meta::read(&p)?.replace("\r\n", "\n")))))
            }
            "BinaryData" | "AddIn" => { let p = ext.join("Template.bin"); Ok(Value::obj(Obj::Bytes(std::fs::read(&p).map_err(|x| format!("{}: {x}", p.display()))?.into()))) }
            k => Err(format!("Макет «{name}»: тип {k} пока не поддерживается").into()),
        }
    }
    /// `Показать` of a text document: its lines on a sheet that can only be read.
    pub(crate) fn show_words(&self, text: &str, title: &str) -> Res<()> {
        let title = if title.is_empty() { "Текстовый документ" } else { title };
        let lines = text.lines().map(|l| vec![l.to_string()]).collect();
        self.asks.borrow_mut().push(crate::form::Ask::Sheet { sheet: crate::feed::paper(title, &[(String::new(), false)], lines, &Default::default()), title: title.into(), print: false });
        Ok(())
    }
    pub(crate) fn text_call(&self, t: &RefCell<String>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let arg = |i: usize| a.get(i).map_or(Ok(String::new()), |v| self.text(v));
        Ok(Some(match low {
            "получитьтекст" | "gettext" => Value::str(&t.borrow()),
            "установитьтекст" | "settext" => { *t.borrow_mut() = arg(0)?; Value::Undefined }
            "добавитьстроку" | "addline" => { let s = arg(0)?; let mut t = t.borrow_mut(); if !t.is_empty() { t.push('\n') } t.push_str(&s); Value::Undefined }
            "количествострок" | "linecount" => Value::int(t.borrow().lines().count() as i64),
            "получитьстроку" | "getline" => Value::str(t.borrow().lines().nth(a.first().map_or(Ok(1), crate::interp::idx)?.wrapping_sub(1)).unwrap_or("")),
            // lines are counted from one
            "вставитьстроку" | "insertline" | "заменитьстроку" | "replaceline" | "удалитьстроку" | "deleteline" => {
                let n = crate::interp::idx(a.first().ok_or("Недостаточно фактических параметров")?)?;
                let new = arg(1)?;
                let mut t = t.borrow_mut();
                let mut v: Vec<&str> = t.lines().collect();
                let insert = low.starts_with("вст") || low.starts_with("ins");
                if n == 0 || n > v.len() + insert as usize { return Err(format!("Строки с номером {n} в тексте нет").into()) }
                if insert { v.insert(n - 1, &new) } else if low.starts_with("зам") || low.starts_with("rep") { v[n - 1] = &new } else { v.remove(n - 1); }
                let r = v.join("\n");
                *t = r;
                Value::Undefined
            }
            "очистить" | "clear" => { t.borrow_mut().clear(); Value::Undefined }
            "записать" | "write" => { let p = arg(0)?; self.text_write(&p, &t.borrow(), self.code(a.get(1))?)?; Value::Undefined }
            "прочитать" | "read" => { let p = arg(0)?; *t.borrow_mut() = self.text_read(&p, self.code(a.get(1))?)?; Value::Undefined }
            _ => return Ok(None),
        }))
    }
}

/// Colours of the web: Russian and English names.
const WEB: &[(&str, &str, [u8; 3])] = &[
    ("черный", "black", [0, 0, 0]), ("белый", "white", [255, 255, 255]), ("красный", "red", [255, 0, 0]), ("зеленый", "green", [0, 128, 0]), ("синий", "blue", [0, 0, 255]), ("желтый", "yellow", [255, 255, 0]), ("серый", "gray", [128, 128, 128]), ("циан", "cyan", [0, 255, 255]), ("фуксин", "magenta", [255, 0, 255]), ("фуксия", "fuchsia", [255, 0, 255]),
    ("оранжевый", "orange", [255, 165, 0]), ("розовый", "pink", [255, 192, 203]), ("фиолетовый", "violet", [238, 130, 238]), ("пурпурный", "purple", [128, 0, 128]), ("коричневый", "brown", [165, 42, 42]), ("темнокрасный", "darkred", [139, 0, 0]), ("темнозеленый", "darkgreen", [0, 100, 0]), ("темносиний", "darkblue", [0, 0, 139]), ("темносерый", "darkgray", [169, 169, 169]), ("светлосерый", "lightgray", [211, 211, 211]),
    ("серебристый", "silver", [192, 192, 192]), ("золотой", "gold", [255, 215, 0]), ("лимонный", "lemonchiffon", [255, 250, 205]), ("кремовый", "cream", [255, 251, 240]), ("бежевый", "beige", [245, 245, 220]), ("бирюзовый", "turquoise", [64, 224, 208]), ("голубой", "deepskyblue", [0, 191, 255]), ("небесноголубой", "skyblue", [135, 206, 235]), ("светлоголубой", "lightblue", [173, 216, 230]), ("светлозеленый", "lightgreen", [144, 238, 144]), ("бледнозеленый", "palegreen", [152, 251, 152]),
    ("серебристосерый", "gainsboro", [220, 220, 220]), ("лазурный", "azure", [240, 255, 255]), ("серебряный", "silver", [192, 192, 192]), ("золотистый", "goldenrod", [218, 165, 32]), ("навахобелый", "navajowhite", [255, 222, 173]), ("нейтральносерый", "slategray", [112, 128, 144]), ("роса", "honeydew", [240, 255, 240]), ("тусклорозовый", "mistyrose", [255, 228, 225]), ("тусклосерый", "dimgray", [105, 105, 105]),
    ("светложелтый", "lightyellow", [255, 255, 224]), ("светлорозовый", "lightpink", [255, 182, 193]), ("лосось", "salmon", [250, 128, 114]), ("томатный", "tomato", [255, 99, 71]), ("коралловый", "coral", [255, 127, 80]), ("кирпичный", "firebrick", [178, 34, 34]), ("малиновый", "crimson", [220, 20, 60]), ("оливковый", "olive", [128, 128, 0]), ("темноморской", "teal", [0, 128, 128]), ("нейтральносиний", "navy", [0, 0, 128]), ("лайм", "lime", [0, 255, 0]), ("индиго", "indigo", [75, 0, 130]), ("дымчатобелый", "whitesmoke", [245, 245, 245]), ("оранжевокрасный", "orangered", [255, 69, 0]), ("цветморскойволны", "seagreen", [46, 139, 87]),
];
fn web(low: &str) -> Option<&'static (&'static str, &'static str, [u8; 3])> { WEB.iter().find(|c| c.0 == low || c.1 == low) }
/// A property of `WebЦвета`, `ЦветаСтиля`, `ШрифтыСтиля`.
pub fn look_value(cfg: &Config, kind: &str, low: &str) -> Option<Value> {
    match kind {
        "WebЦвета" => web(low).map(|c| color_value(c.2)),
        "ЦветаСтиля" => Some(color(cfg, &format!("style:{}", item_name(cfg, low).unwrap_or_else(|| low.into()))).map_or(Value::Sys("Цвет".into(), "".into()), color_value)),
        "ШрифтыСтиля" => Some(font_value(&item_name(cfg, low).and_then(|n| style_item(cfg, &n, "Font")).map_or(Font::default(), |(a, _)| Font { name: a.get("faceName").cloned().unwrap_or("Arial".into()), size: a.get("height").and_then(|h| h.parse().ok()).unwrap_or(8.0), bold: a.get("bold").is_some_and(|b| b == "true"), italic: a.get("italic").is_some_and(|b| b == "true"), under: false, strike: false }))),
        "БиблиотекаКартинок" => Some(Value::Sys("Картинка".into(), low.into())),
        _ => None,
    }
}
/// The name of an element of style as its file has it.
fn item_name(cfg: &Config, low: &str) -> Option<String> { std::fs::read_dir(cfg.root.join("StyleItems")).into_iter().flatten().flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned())).find(|s| s.to_lowercase() == low) }
/// `Новый Цвет`, `Новый Шрифт`, `Новый Линия`.
pub(crate) fn new_look(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    let has = |k: usize| a.get(k).filter(|v| !omitted(v) && !matches!(v, Value::Undefined));
    let n = |k: usize| has(k).map_or(Ok(0.0), |v| crate::interp::num(v).map(|n| n.to_f32().unwrap_or(0.0)));
    Ok(Some(match low {
        "цвет" | "color" => if a.is_empty() { Value::Sys("Цвет".into(), "".into()) } else { color_value([n(0)? as u8, n(1)? as u8, n(2)? as u8]) },
        "шрифт" | "font" => {
            // the first one is a name or a font to change
            let mut f = match has(0) { Some(Value::Sys(_, f)) => font_of(f).unwrap_or_default(), Some(v) => Font { name: i.text(v)?, ..Default::default() }, None => Font::default() };
            if has(1).is_some() { f.size = n(1)? }
            for (k, to) in [(2, &mut f.bold), (3, &mut f.italic), (4, &mut f.under), (5, &mut f.strike)] { if let Some(v) = has(k) { *to = truth(v)? } }
            // `Масштаб`, in percent
            if has(6).is_some() { f.size *= n(6)? / 100.0 }
            font_value(&f)
        }
        "линия" | "line" => match has(0) { Some(Value::Sys(k, v)) => Value::Sys(k.clone(), if &**v == "НетЛинии" { v.clone() } else { format!("{v} {}", n(1)?.max(1.0)).into() }), _ => return Err("Нужен тип линии".into()) },
        _ => return Ok(None),
    }))
}
pub(crate) fn look_get(kind: &str, v: &str, low: &str) -> Option<Value> {
    match kind {
        // a colour of a style is kept as the colour itself
        "Цвет" if matches!(low, "вид" | "type") => Some(crate::dcs::sys("ВидЦвета", if v.is_empty() { "АвтоЦвет" } else { "Абсолютный" })),
        "Цвет" => { let n = u32::from_str_radix(v.trim_start_matches('#'), 16).unwrap_or(0); Some(Value::int(match low { "к" | "красный" | "r" | "red" => n >> 16, "з" | "зеленый" | "g" | "green" => n >> 8, "с" | "синий" | "b" | "blue" => n, _ => return None } as u8 as i64)) }
        "Шрифт" if matches!(low, "вид" | "type") => Some(crate::dcs::sys("ВидШрифта", if v.is_empty() { "АвтоШрифт" } else { "Абсолютный" })),
        // an automatic one has the properties of the usual one
        "Шрифт" => { let f = if v.is_empty() { Font::default() } else { font_of(v)? }; Some(match low { "имя" | "name" => Value::str(&f.name), "размер" | "size" => Value::Num(rust_decimal::Decimal::from_f32_retain(f.size)?.round_dp(1).normalize()), "жирный" | "полужирный" | "bold" => Value::Bool(f.bold), "наклонный" | "italic" => Value::Bool(f.italic), "подчеркивание" | "underline" => Value::Bool(f.under), "зачеркивание" | "strikeout" => Value::Bool(f.strike), _ => return None }) }
        _ => None,
    }
}
