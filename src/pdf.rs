//! Pages of a spreadsheet document as PDF: white paper, texts with a part of their fonts inside, so they can be selected and found. No library is needed.
use crate::chart::{Anchor, Shape};
use crate::face::{Face, face};
use crate::pages::{EDGE, PAD, Paged, points};
use crate::picture::{Image, Kind};
use crate::sheet::{Align, Cell, Data};
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::rc::Rc;

/// Points in a pixel.
const PT: f32 = 0.75;
/// How far the top of a slanted letter goes to the right.
const SLANT: f32 = 0.2;

/// A number with two digits after the point: exponents and infinity are not for PDF.
struct N(f32);
impl std::fmt::Display for N {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let n = (self.0 as f64 * 100.0).round().clamp(-1e9, 1e9) as i64;
        let (sign, n) = (if n < 0 { "-" } else { "" }, n.abs());
        match (n / 100, n % 100) { (a, 0) => write!(f, "{sign}{a}"), (a, b) if b % 10 == 0 => write!(f, "{sign}{a}.{}", b / 10), (a, b) => write!(f, "{sign}{a}.{b:02}") }
    }
}
/// Characters of one font the document has: their numbers are the numbers of the glyphs.
struct Used { face: &'static Face, chars: Vec<char>, codes: BTreeMap<char, u16> }
impl Used {
    fn code(&mut self, c: char) -> u16 { if self.chars.len() >= 60_000 { return self.codes.get(&c).copied().unwrap_or(0) } *self.codes.entry(c).or_insert_with(|| { self.chars.push(c); self.chars.len() as u16 }) }
}
/// Where a text stands: `at` is on its line, in points.
#[derive(Clone, Copy)]
struct Place { at: (f32, f32), size: f32, bold: bool, italic: bool, turned: bool, fore: [u8; 3], /** Added to each space. */ gap: f32 }
/// `images`: pictures of the whole file, each once; `/Im1` is the first.
struct Page<'a> { out: String, high: f32, /** The left and the top margin, in pixels. */ edge: (f32, f32), scale: f32, fonts: &'a mut [Used; 2], images: &'a mut Vec<Rc<Image>>, /** Hundredths of colour in what paper is seen through. */ thin: &'a mut BTreeSet<u8> }
fn color(o: &mut String, c: [u8; 3]) { for x in c { let _ = write!(o, "{} ", N(x as f32 / 255.0)); } o.push_str("rg\n") }
/// The same for lines.
fn ink(o: &mut String, c: [u8; 3]) { for x in c { let _ = write!(o, "{} ", N(x as f32 / 255.0)); } o.push_str("RG\n") }
/// Curves of a circle around `c` from one angle to another: clockwise from the top. The pen is where they begin.
fn arc(o: &mut String, c: (f32, f32), r: f32, from: f32, to: f32) {
    let n = ((to - from) / std::f32::consts::FRAC_PI_2 - 1e-3).ceil().max(1.0);
    let step = (to - from) / n;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
    for i in 0..n as usize {
        let (a, b) = (from + step * i as f32, from + step * (i + 1) as f32);
        let _ = writeln!(o, "{} {} {} {} {} {} c", N(c.0 + a.sin() * r + a.cos() * k), N(c.1 + a.cos() * r - a.sin() * k), N(c.0 + b.sin() * r - b.cos() * k), N(c.1 + b.cos() * r + b.sin() * k), N(c.0 + b.sin() * r), N(c.1 + b.cos() * r));
    }
}
fn circle(o: &mut String, c: (f32, f32), r: f32) { let _ = writeln!(o, "{} {} m", N(c.0), N(c.1 + r)); arc(o, c, r, 0.0, std::f32::consts::TAU); o.push_str("h f\n") }
impl Page<'_> {
    /// Points from pixels of the document.
    fn x(&self, x: f32) -> f32 { (self.edge.0 + x * self.scale) * PT }
    fn y(&self, y: f32) -> f32 { self.high - (self.edge.1 + y * self.scale) * PT }
    fn rect(&self, [a, b, c, d]: [f32; 4]) -> String { let (x, y) = (self.x(a), self.y(d)); format!("{} {} {} {} re", N(x), N(y), N(self.x(c) - x), N(self.y(b) - y)) }
    fn text(&mut self, t: &str, p: Place) {
        let f = &mut self.fonts[p.bold as usize];
        color(&mut self.out, p.fore);
        let k = if p.italic { SLANT } else { 0.0 };
        let _ = write!(self.out, "BT /F{} {} Tf ", p.bold as u8 + 1, N(p.size));
        let _ = if p.turned { write!(self.out, "0 1 -1 {}", N(k)) } else { write!(self.out, "1 0 {} 1", N(k)) };
        let _ = write!(self.out, " {} {} Tm [<", N(p.at.0), N(p.at.1));
        for c in t.chars() {
            let _ = write!(self.out, "{:04X}", f.code(c));
            if c == ' ' && p.gap > 0.0 { let _ = write!(self.out, ">{}<", N(-p.gap * 1000.0 / p.size.max(0.01))); }
        }
        self.out.push_str(">] TJ ET\n");
    }
    /// A line above or under the table of a page.
    fn mark(&mut self, m: &crate::pages::Mark) {
        let (f, size) = (face(m.font.bold), m.font.size);
        let w = f.width(&m.text) * size;
        let at = (m.x * PT - w * [0.0, 0.5, 1.0][m.side], self.high - m.y * PT - f.up * size);
        let p = Place { at, size, bold: m.font.bold, italic: m.font.italic, turned: false, fore: [0; 3], gap: 0.0 };
        self.text(&m.text, p);
        if m.font.under { self.bar(p, f.under.0, f.under.1, w) }
    }
    /// A line under or through a text.
    fn bar(&mut self, p: Place, up: f32, thick: f32, width: f32) {
        let (up, thick) = (up * p.size, thick * p.size);
        let (x, y, w, h) = if p.turned { (p.at.0 - up - thick, p.at.1, thick, width) } else { (p.at.0, p.at.1 + up, width, thick) };
        let _ = writeln!(self.out, "{} {} {} {} re f", N(x), N(y), N(w), N(h));
    }
    fn draw(&mut self, d: &Data, lay: &crate::pages::Lay) {
        let seen: Vec<(usize, usize, &Cell)> = (0..lay.rows()).filter(|r| lay.high(*r) > 0.0).flat_map(|r| d.rows[r].cells.iter().filter(move |c| !lay.covered(r, *c.0)).map(move |(c, x)| (r, *c, x))).collect();
        // neighbours of one colour are one: no light lines between them
        let mut fills: Vec<([u8; 3], [f32; 4])> = vec![];
        // lines of one width and place: `true` for the ones that go down
        let mut lines: BTreeMap<(u8, bool, i64), Vec<(f32, f32)>> = BTreeMap::new();
        for (r, c, x) in &seen {
            let q = lay.place(*r, *c, x.span);
            if let Some(b) = x.style.back {
                match fills.last_mut() { Some((k, l)) if *k == b && l[2] == q[0] && (l[1], l[3]) == (q[1], q[3]) => l[2] = q[2], _ => fills.push((b, q)) }
            }
            for (k, w) in x.style.border.iter().enumerate() { if let Some(w @ 1..) = w {
                let (from, to) = if k % 2 == 0 { (q[1], q[3]) } else { (q[0], q[2]) };
                lines.entry((*w, k % 2 == 0, (q[k] as f64 * 100.0).round() as i64)).or_default().push((from, to));
            } }
        }
        for (c, q) in fills { color(&mut self.out, c); let _ = writeln!(self.out, "{} f", self.rect(q)); }
        // ends of lines are square, so corners have no holes
        if !lines.is_empty() { self.out.push_str("0 G 2 J\n") }
        let mut wide = 0;
        for ((w, down, at), mut v) in lines {
            if w != wide { wide = w; let _ = writeln!(self.out, "{} w", N(w as f32 * PT * self.scale)); }
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut one = v[0];
            let mut put = |(a, b): (f32, f32)| { let at = at as f32 / 100.0; let ((x, y), (x2, y2)) = if down { ((at, a), (at, b)) } else { ((a, at), (b, at)) }; let _ = writeln!(self.out, "{} {} m {} {} l S", N(self.x(x)), N(self.y(y)), N(self.x(x2)), N(self.y(y2))); };
            for x in v { if x.0 <= one.1 + 0.01 { one.1 = one.1.max(x.1) } else { put(one); one = x } }
            put(one);
        }
        for (r, c, x) in seen { if !x.text.is_empty() { self.cell(d, lay, r, c, x) } }
        for (q, shapes) in lay.drawings(d, 0..lay.rows()) { self.chart(&shapes, (self.x(q[0]), self.y(q[1])), PT * self.scale * lay.near) }
        // pictures lie over the cells
        for p in &d.pictures {
            if let Some(g) = &p.gantt {
                let q = lay.frame(p);
                let (w, h) = (q[2] - q[0], q[3] - q[1]);
                if w < 1.0 || h < 1.0 { continue }
                let _ = writeln!(self.out, "q {} W n", self.rect([q[0], q[1].max(lay.top(p)), q[2], q[3]]));
                self.chart(&g.draw(w, h), (self.x(q[0]), self.y(q[1])), PT * self.scale);
                self.out.push_str("Q\n");
                continue
            }
            let (Some(i), Some(q)) = (&p.image, p.frame(lay.frame(p))) else { continue };
            if q[2] - q[0] < 0.01 || q[3] - q[1] < 0.01 { continue }
            self.picture(i, q);
        }
    }
    fn picture(&mut self, i: &Rc<Image>, q: [f32; 4]) {
        if let Some(b) = i.bars() { return self.bars(b, q) }
        let k = match self.images.iter().position(|x| Rc::ptr_eq(x, i)) { Some(k) => k, None => { self.images.push(i.clone()); self.images.len() - 1 } };
        let (x, y) = (self.x(q[0]), self.y(q[3]));
        let _ = writeln!(self.out, "q {} 0 0 {} {} {} cm /Im{} Do Q", N(self.x(q[2]) - x), N(self.y(q[1]) - y), N(x), N(y), k + 1);
    }
    /// A bar code in its place. All boxes are one outline, so no light lines are seen between them.
    fn bars(&mut self, d: &crate::barcode::Drawing, q: [f32; 4]) {
        let (kx, ky) = ((q[2] - q[0]) / d.wide, (q[3] - q[1]) / d.high);
        color(&mut self.out, [255; 3]);
        let _ = writeln!(self.out, "{} f", self.rect(q));
        color(&mut self.out, [0; 3]);
        for b in &d.boxes { let r = self.rect([q[0] + b[0] * kx, q[1] + b[1] * ky, q[0] + (b[0] + b[2]) * kx, q[1] + (b[1] + b[3]) * ky]); self.out.push_str(&r); self.out.push('\n') }
        self.out.push_str("f\n");
        for (x, y, size, t) in &d.texts {
            let size = size * kx.min(ky);
            let at = (self.x(q[0] + x * kx - face(false).width(t) * size / 2.0), self.y(q[1] + y * ky));
            self.text(t, Place { at, size: size * PT * self.scale, bold: false, italic: false, turned: false, fore: [0; 3], gap: 0.0 });
        }
    }
    /// Shapes of a chart whose top left corner is at `at`. `k`: points in their pixel.
    fn chart(&mut self, shapes: &[Shape], at: (f32, f32), k: f32) {
        let p = |x: f32, y: f32| (at.0 + x * k, at.1 - y * k);
        let path = |v: &[(f32, f32)]| v.iter().enumerate().fold(String::new(), |mut o, (n, (x, y))| { let q = p(*x, *y); let _ = write!(o, "{} {} {} ", N(q.0), N(q.1), if n == 0 { "m" } else { "l" }); o });
        self.out.push_str("q 0 J 1 j\n");
        for s in shapes {
            match s {
                Shape::Rect { x, y, w, h, fill, round, .. } if round.iter().any(|r| *r > 0.0) => {
                    color(&mut self.out, *fill);
                    // from the end of each side round the corner to the next one
                    let [a, b, c, d] = *round;
                    let (r, low) = (x + w, y + h);
                    const K: f32 = 0.4477;
                    self.out.push_str(&path(&[(x + a, *y), (r - b, *y)]));
                    for (one, two, end, next) in [((r - b * K, *y), (r, y + b * K), (r, y + b), (r, low - c)), ((r, low - c * K), (r - c * K, low), (r - c, low), (x + d, low)), ((x + d * K, low), (*x, low - d * K), (*x, low - d), (*x, y + a)), ((*x, y + a * K), (x + a * K, *y), (x + a, *y), (x + a, *y))] {
                        let v = [one, two, end].map(|q| p(q.0, q.1));
                        if one != end { let _ = write!(self.out, "{} {} {} {} {} {} c ", N(v[0].0), N(v[0].1), N(v[1].0), N(v[1].1), N(v[2].0), N(v[2].1)); }
                        let q = p(next.0, next.1);
                        let _ = write!(self.out, "{} {} l ", N(q.0), N(q.1));
                    }
                    self.out.push_str("h f\n");
                }
                Shape::Rect { x, y, w, h, fill, .. } => { let q = p(*x, y + h); color(&mut self.out, *fill); let _ = writeln!(self.out, "{} {} {} {} re f", N(q.0), N(q.1), N(w * k), N(h * k)); }
                Shape::Line { points, color, width, .. } if points.len() > 1 => { ink(&mut self.out, *color); let _ = writeln!(self.out, "{} w {}S", N(width * k), path(points)); }
                Shape::Line { .. } => {}
                Shape::Area { points, fill, alpha, .. } => {
                    let a = (alpha * 100.0).round().clamp(0.0, 100.0) as u8;
                    self.thin.insert(a);
                    let _ = writeln!(self.out, "q /G{a} gs");
                    color(&mut self.out, *fill);
                    let _ = writeln!(self.out, "{}h f Q", path(points));
                }
                Shape::Dot { x, y, r, fill, .. } => {
                    // a ring of paper parts a dot from its line
                    if *r >= 3.0 { color(&mut self.out, [255; 3]); circle(&mut self.out, p(*x, *y), (r + 0.75) * k) }
                    color(&mut self.out, *fill);
                    circle(&mut self.out, p(*x, *y), (if *r >= 3.0 { r - 0.75 } else { r + 0.75 }) * k);
                }
                Shape::Slice { x, y, r, from, to, fill, .. } => {
                    color(&mut self.out, *fill);
                    if to - from > 0.9999 { circle(&mut self.out, p(*x, *y), r * k); continue }
                    let (c, a, b) = crate::pages::wedge(*r, *from, *to);
                    self.out.push_str(&path(&[(x + c.0, y + c.1), (x + a.sin() * r, y - a.cos() * r)]));
                    arc(&mut self.out, p(*x, *y), r * k, a, b);
                    self.out.push_str("h f\n");
                }
                Shape::Text { x, y, text, size, bold, anchor, color, .. } => {
                    let w = face(*bold).width(text) * size;
                    let at = p(x - match anchor { Anchor::Start => 0.0, Anchor::Middle => w / 2.0, Anchor::End => w }, *y);
                    self.text(text, Place { at, size: size * k, bold: *bold, italic: false, turned: false, fore: *color, gap: 0.0 });
                }
            }
        }
        self.out.push_str("Q\n");
    }
    fn cell(&mut self, d: &Data, lay: &crate::pages::Lay, r: usize, c: usize, x: &Cell) {
        let s = &x.style;
        let font = s.font.clone().unwrap_or_default();
        let f = self.fonts[font.bold as usize].face;
        let q = lay.place(r, c, x.span);
        let (size, pad) = (points(x), s.indent as f32 * 8.0);
        let inner = [q[0] + PAD, q[1] + 1.0, q[2] - PAD, q[3] - 1.0];
        let folded = s.wrap && !s.turned;
        let lines = f.lines(&x.text, folded.then(|| (inner[2] - inner[0] - pad).max(8.0) / size.max(0.01)));
        let (one, wide) = (size * (f.up + f.down), lines.iter().map(|l| l.width).fold(0.0, f32::max) * size);
        let number = matches!(x.value, Some(Value::Num(_)));
        // the place of something `w` wide and `h` high
        let left = |w: f32| match s.across { Some(Align::Center) => (inner[0] + inner[2] - w) / 2.0, Some(Align::Right) => inner[2] - w - pad, None if number => inner[2] - w, _ => inner[0] + pad };
        let top = |h: f32| match s.down { Some(Align::Top) => inner[1], Some(Align::Middle) => (inner[1] + inner[3] - h) / 2.0, _ => inner[3] - h };
        let high = lines.len() as f32 * one;
        let (w, h) = if s.turned { (high, wide) } else { (wide, high) };
        let (x0, y0) = (left(w), top(h));
        // where the text must end: at its border, or before the next cell with something in it
        let mut room = q;
        if !s.wrap && !s.cut {
            let row = &d.rows[r].cells;
            room[2] = row.range(c + x.span.0 + 1..).find(|k| !k.1.text.is_empty()).map_or(f32::INFINITY, |k| lay.place(r, *k.0, (0, 0))[0]);
            if x0 < q[0] { room[0] = row.range(..c).rev().find(|k| !k.1.text.is_empty()).map_or(f32::NEG_INFINITY, |k| lay.place(r, *k.0, (k.1.span.0, 0))[2]) }
        }
        let cut = x0 < room[0] - 0.01 || x0 + w > room[2] + 0.01 || y0 < room[1] - 0.01 || y0 + h > room[3] + 0.01;
        if cut { let page = (2.0 * crate::pages::PAGE.1 / self.scale).max(lay.wide); room = [room[0].max(-page), room[1], room[2].min(page), room[3]]; let _ = writeln!(self.out, "q {} W n", self.rect(room)); }
        for (k, l) in lines.iter().enumerate() {
            let (w, base) = (l.width * size, k as f32 * one + size * f.up);
            let at = if s.turned { (x0 + base, top(w) + w) } else { (left(w), y0 + base) };
            let gaps = l.text.matches(' ').count() as f32;
            let gap = if s.across == Some(Align::Justify) && folded && !l.last && gaps > 0.0 { ((inner[2] - inner[0] - pad - w) / gaps).max(0.0) } else { 0.0 };
            let to = PT * self.scale;
            let p = Place { at: (self.x(at.0), self.y(at.1)), size: size * to, bold: font.bold, italic: font.italic, turned: s.turned, fore: s.fore.unwrap_or([0; 3]), gap: gap * to };
            self.text(&l.text, p);
            if font.under { self.bar(p, f.under.0, f.under.1, (w + gap * gaps) * to) }
            if font.strike { self.bar(p, f.cap * 0.38, f.under.1, (w + gap * gaps) * to) }
        }
        if cut { self.out.push_str("Q\n") }
    }
}
/// A text for a person outside of pages: a title.
fn words(t: &str) -> String { t.encode_utf16().fold("<FEFF".to_string(), |s, c| s + &format!("{c:04X}")) + ">" }
fn stream(more: &str, body: &[u8]) -> Vec<u8> {
    let small = crate::zlib::deflate(body);
    let (how, body) = if small.len() < body.len() { ("/Filter/FlateDecode", &small[..]) } else { ("", body) };
    let mut o = format!("<<{more}{how}/Length {}>>\nstream\n", body.len()).into_bytes();
    o.extend(body);
    o.extend(b"\nendstream");
    o
}
/// A document, or some of its cells (top, left, bottom, right), as pixels of a picture.
pub fn canvas(s: &crate::sheet::Sheet, only: Option<[usize; 4]>) -> Result<crate::raster::Canvas, String> {
    let d = s.data.borrow();
    let lay = crate::pages::Lay::with_charts(&d, &s.folded.borrow());
    let mut q = [0.0, 0.0, lay.wide.max(1.0), lay.deep(&d).max(1.0)];
    if let Some([t, l, b, r]) = only.filter(|_| lay.rows() > 0) {
        let b = b.min(lay.rows() - 1);
        let (one, two) = (lay.place(t.min(b), l, (0, 0)), lay.place(b, r, (0, 0)));
        q = [one[0], one[1], two[2].max(one[0] + 1.0), two[3].max(one[1] + 1.0)];
    }
    let mut fonts = [false, true].map(|b| Used { face: face(b), chars: vec![], codes: BTreeMap::new() });
    let (high, mut images, mut thin) = ((lay.deep(&d) + 2.0 * EDGE) * PT, vec![], BTreeSet::new());
    let mut page = Page { out: String::new(), high, edge: (EDGE, EDGE), scale: 1.0, fonts: &mut fonts, images: &mut images, thin: &mut thin };
    page.draw(&d, &lay);
    let words = page.out;
    crate::raster::paint(&crate::raster::Drawing { words: &words, high, fonts: [(fonts[0].face, &fonts[0].chars), (fonts[1].face, &fonts[1].chars)], images: &images }, q, PT, EDGE)
}
/// What `draw` puts on paper `wide` and `high` pixels big, as a picture with `k` dots in each of them. No margins.
fn bare(wide: f32, high: f32, k: f32, draw: impl FnOnce(&mut Page)) -> crate::raster::Canvas {
    let mut fonts = [false, true].map(|b| Used { face: face(b), chars: vec![], codes: BTreeMap::new() });
    let (mut images, mut thin) = (vec![], BTreeSet::new());
    let mut page = Page { out: String::new(), high: high * PT, edge: (0.0, 0.0), scale: 1.0, fonts: &mut fonts, images: &mut images, thin: &mut thin };
    draw(&mut page);
    let words = page.out;
    crate::raster::page(&crate::raster::Drawing { words: &words, high: high * PT, fonts: [(fonts[0].face, &fonts[0].chars), (fonts[1].face, &fonts[1].chars)], images: &images }, wide * PT, k * 72.0 / PT)
}
/// A bar code with `k` dots in a module.
pub(crate) fn code(d: &crate::barcode::Drawing, k: f32) -> crate::raster::Canvas { bare(d.wide, d.high, k, |p| p.bars(d, [0.0, 0.0, d.wide, d.high])) }
/// Shapes of a chart in a place of this size, with `k` dots in a pixel.
pub(crate) fn shapes(s: &[Shape], wide: f32, high: f32, k: f32) -> crate::raster::Canvas { bare(wide, high, k, |p| { let at = (p.x(0.0), p.y(0.0)); p.chart(s, at, PT) }) }
/// A picture of this size.
pub(crate) fn picture(i: &Rc<Image>, wide: f32, high: f32) -> crate::raster::Canvas { bare(wide, high, 1.0, |p| p.picture(i, [0.0, 0.0, wide, high])) }
/// Texts on white paper: where each begins, its line, all of one size.
pub(crate) fn texts(wide: f32, high: f32, all: &[(f32, f32, &str)], size: f32, bold: bool) -> crate::raster::Canvas {
    bare(wide, high, 1.0, |p| for (x, y, t) in all { let at = (p.x(*x), p.y(*y)); p.text(t, Place { at, size: size * PT, bold, italic: false, turned: false, fore: [0; 3], gap: 0.0 }) })
}
/// A document on the paper of a receipt `dots` wide, 203 of them in an inch: a wide one is made smaller, a narrow one is not made bigger.
pub(crate) fn tape(s: &crate::sheet::Sheet, dots: f32, most: f32) -> Result<crate::raster::Canvas, String> {
    let d = s.data.borrow();
    let lay = crate::pages::Lay::with_charts(&d, &s.folded.borrow());
    // pictures may stand beside the cells
    let (wide, high) = d.pictures.iter().filter(|p| p.seen()).map(|p| lay.frame(p)).fold((lay.wide.max(1.0), lay.tops[lay.rows()].max(1.0)), |m, f| (m.0.max(f[2]), m.1.max(f[3])));
    // a line at the edge is seen whole
    let (wide, high) = (wide + 1.0, high + 1.0);
    let k = (dots / wide).min(203.0 / 96.0);
    if high * k > most { return Err("Документ слишком длинный для чека".into()) }
    Ok(bare(wide, high, k, |p| { p.edge = (0.5, 0.5); p.draw(&d, &lay) }))
}
/// Words of one page.
fn page(p: &Paged, k: usize, fonts: &mut [Used; 2], images: &mut Vec<Rc<Image>>, thin: &mut BTreeSet<u8>) -> String {
    let ((d, lay), (w, h)) = (&p.pages[k], points_of(p));
    // nothing goes beyond the margins of a page
    let e = p.paper.edge.map(|e| e * PT);
    let mut page = Page { out: format!("q {} {} {} {} re W n\n", N(e[0]), N(e[3]), N(w - e[0] - e[2]), N(h - e[1] - e[3])), high: h, edge: (p.paper.edge[0], p.paper.edge[1]), scale: p.scale, fonts, images, thin };
    page.draw(d, lay);
    page.out.push_str("Q\n");
    for m in p.marks(k) { page.mark(&m) }
    page.out
}
fn points_of(p: &Paged) -> (f32, f32) { (p.paper.mm.0 * 72.0 / 25.4, p.paper.mm.1 * 72.0 / 25.4) }
/// Pages for a printer that takes only pixels. They may go to another thread.
pub struct Plates { pages: Vec<String>, chars: [Vec<char>; 2], images: Vec<Vec<u8>>, size: (f32, f32) }
impl Plates {
    pub fn of(p: &Paged) -> Plates {
        let mut fonts = [false, true].map(|b| Used { face: face(b), chars: vec![], codes: BTreeMap::new() });
        let (mut images, mut thin) = (vec![], BTreeSet::new());
        let pages = p.given().into_iter().map(|k| page(p, k, &mut fonts, &mut images, &mut thin)).collect();
        Plates { pages, chars: fonts.map(|f| f.chars), images: images.iter().map(|i| i.bytes.clone()).collect(), size: points_of(p) }
    }
    pub fn len(&self) -> usize { self.pages.len() }
    pub fn is_empty(&self) -> bool { self.pages.is_empty() }
    /// A page with this many dots in an inch.
    pub fn draw(&self, page: usize, dots: f32) -> crate::raster::Canvas {
        let images: Vec<Rc<Image>> = self.images.iter().filter_map(|b| Image::new(b.clone()).ok()).map(Rc::new).collect();
        crate::raster::page(&crate::raster::Drawing { words: &self.pages[page], high: self.size.1, fonts: [(face(false), &self.chars[0]), (face(true), &self.chars[1])], images: &images }, self.size.0, dots)
    }
}
pub fn write(p: &Paged, title: &str) -> Vec<u8> {
    let mut fonts = [false, true].map(|b| Used { face: face(b), chars: vec![], codes: BTreeMap::new() });
    let (w, h) = points_of(p);
    // objects by their numbers from 1: the catalog, the list of pages, what is known of the file, fonts of pages
    let mut all: Vec<Vec<u8>> = vec![format!("<</Type/Catalog/Pages 2 0 R{}>>", if title.is_empty() { "" } else { "/ViewerPreferences<</DisplayDocTitle true>>" }).into_bytes(), vec![], format!("<<{}/Producer(Registr)>>", if title.is_empty() { String::new() } else { format!("/Title{}", words(title)) }).into_bytes(), vec![]];
    let (mut kids, mut thin) = (String::new(), BTreeSet::new());
    let mut images: Vec<Rc<Image>> = vec![];
    let given = p.given();
    for k in given.iter().copied() {
        let page = page(p, k, &mut fonts, &mut images, &mut thin);
        all.push(stream("", page.as_bytes()));
        all.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources 4 0 R/Contents {} 0 R>>", N(w), N(h), all.len()).into_bytes());
        let _ = write!(kids, "{} 0 R ", all.len());
    }
    all[1] = format!("<</Type/Pages/Count {}/Kids[{}]>>", given.len(), kids.trim_end()).into_bytes();
    let mut list = String::new();
    for (k, u) in fonts.iter().enumerate().filter(|f| !f.1.chars.is_empty()) {
        let (f, n) = (u.face, all.len());
        // six letters say that it is a part of a font
        let name = format!("{}+{}", if k == 0 { "RGSTRA" } else { "RGSTRB" }, f.name);
        let mil = |x: f32| N(x * 1000.0);
        let _ = write!(list, "/F{} {} 0 R", k + 1, n + 1);
        all.push(format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{} 0 R]/ToUnicode {} 0 R>>", n + 2, n + 5).into_bytes());
        let widths: String = u.chars.iter().map(|c| format!("{} ", mil(f.advance(*c)))).collect();
        all.push(format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/CIDToGIDMap/Identity/FontDescriptor {} 0 R/W[1[{}]]>>", n + 3, widths.trim_end()).into_bytes());
        let b = f.frame.map(mil);
        all.push(format!("<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight {}/StemV {}/FontFile2 {} 0 R>>", b[0], b[1], b[2], b[3], mil(f.up), mil(-f.down), mil(f.cap), if k == 0 { 80 } else { 120 }, n + 4).into_bytes());
        let part = f.subset(&u.chars);
        all.push(stream(&format!("/Length1 {}", part.len()), &part));
        all.push(stream("", unicode(&u.chars).as_bytes()));
    }
    let thin: String = thin.iter().map(|a| format!("/G{a}<</ca {}>>", N(*a as f32 / 100.0))).collect();
    let mut xobjects = String::new();
    for (k, i) in images.iter().enumerate() {
        let _ = write!(xobjects, "/Im{} {} 0 R", k + 1, all.len() + 1);
        let size = format!("/Type/XObject/Subtype/Image/Width {}/Height {}/BitsPerComponent 8", i.width, i.height);
        match i.kind {
            // a JPEG goes in as it is
            Kind::Jpeg => all.push(stream(&format!("{size}/ColorSpace/{}/Filter/DCTDecode", if i.components() == 1 { "DeviceGray" } else { "DeviceRGB" }), &i.bytes)),
            Kind::Png => {
                let rgba = i.rgba().unwrap_or_default();
                let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
                let alpha: Vec<u8> = rgba.chunks(4).map(|p| p[3]).collect();
                let clear = alpha.iter().any(|a| *a < 255);
                all.push(stream(&format!("{size}/ColorSpace/DeviceRGB{}", if clear { format!("/SMask {} 0 R", all.len() + 2) } else { String::new() }), &rgb));
                if clear { all.push(stream(&format!("{size}/ColorSpace/DeviceGray"), &alpha)) }
            }
        }
    }
    all[3] = format!("<</Font<<{list}>>{}{}>>", if thin.is_empty() { thin } else { format!("/ExtGState<<{thin}>>") }, if xobjects.is_empty() { String::new() } else { format!("/XObject<<{xobjects}>>") }).into_bytes();
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut refs = format!("xref\n0 {}\n0000000000 65535 f \n", all.len() + 1);
    for (k, x) in all.iter().enumerate() {
        let _ = write!(refs, "{:010} 00000 n \n", out.len());
        out.extend(format!("{} 0 obj\n", k + 1).as_bytes());
        out.extend(x);
        out.extend(b"\nendobj\n");
    }
    let at = out.len();
    out.extend(format!("{refs}trailer\n<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{at}\n%%EOF\n", all.len() + 1).as_bytes());
    out
}
/// Which character each glyph is: for search and copying.
fn unicode(chars: &[char]) -> String {
    let mut o = "/CIDInit/ProcSet findresource begin 12 dict begin begincmap/CIDSystemInfo<</Registry(Adobe)/Ordering(UCS)/Supplement 0>>def/CMapName/Adobe-Identity-UCS def/CMapType 2 def\n1 begincodespacerange<0000><FFFF>endcodespacerange\n".to_string();
    for (n, part) in chars.chunks(100).enumerate() {
        let _ = writeln!(o, "{} beginbfchar", part.len());
        for (k, c) in part.iter().enumerate() { let _ = writeln!(o, "<{:04X}><{}>", n * 100 + k + 1, c.encode_utf16(&mut [0; 2]).iter().map(|x| format!("{x:04X}")).collect::<String>()); }
        o.push_str("endbfchar\n");
    }
    o + "endcmap CMapName currentdict/CMap defineresource pop end end\n"
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sheet::{Font, Row, Sheet, Style};
    use crate::zlib::inflate;

    /// Objects of a file by the places its table gives.
    fn objects(f: &[u8]) -> Vec<Vec<u8>> {
        let find = |from: usize, t: &str| from + f[from..].windows(t.len()).position(|w| w == t.as_bytes()).unwrap_or_else(|| panic!("no {t}"));
        let tail = String::from_utf8_lossy(&f[f.len() - 40..]).into_owned();
        let at: usize = tail.split("startxref\n").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
        assert!(f[at..].starts_with(b"xref\n0 "));
        let table = String::from_utf8(f[at..find(at, "trailer")].to_vec()).unwrap();
        table.lines().skip(3).enumerate().map(|(k, l)| {
            // each line of the table is 20 bytes with its end
            assert_eq!(l.len(), 19);
            let from: usize = l[..10].parse().unwrap();
            let name = format!("{} 0 obj\n", k + 1);
            assert!(f[from..].starts_with(name.as_bytes()), "{name}");
            let o = &f[from + name.len()..find(from, "\nendobj")];
            match o.windows(8).position(|w| w == b"\nstream\n") {
                None => o.to_vec(),
                Some(p) => {
                    let head = String::from_utf8_lossy(&o[..p]).into_owned();
                    let n: usize = head.rsplit("/Length ").next().unwrap().trim_end_matches('>').parse().unwrap();
                    let body = &o[p + 8..p + 8 + n];
                    assert_eq!(&o[p + 8 + n..], b"\nendstream");
                    if head.contains("Flate") { inflate(body).unwrap() } else { body.to_vec() }
                }
            }
        }).collect()
    }
    /// The texts of pages, read through `ToUnicode` as a viewer does it.
    fn texts(f: &[u8]) -> Vec<Vec<String>> {
        let all: Vec<String> = objects(f).iter().map(|o| String::from_utf8_lossy(o).into_owned()).collect();
        let link = |o: &str, key: &str| -> usize { o.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap() };
        let maps: Vec<(String, BTreeMap<u16, String>)> = all[3].split("/F").skip(2).map(|x| {
            let font = &all[link(&format!("/F{x}"), &format!("/F{} ", &x[..1])) - 1];
            let map = &all[link(font, "/ToUnicode ") - 1];
            let num = |h: &str| h.as_bytes().chunks(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect::<Vec<_>>();
            (format!("/F{} ", &x[..1]), map.lines().filter_map(|l| l.strip_prefix('<')?.strip_suffix('>')?.split_once("><")).filter(|x| x.0.len() == 4).map(|(a, b)| (num(a)[0], String::from_utf16(&num(b)).unwrap())).collect())
        }).collect();
        all.iter().filter(|o| o.starts_with("<</Type/Page/")).map(|p| all[link(p, "/Contents ") - 1].lines().filter(|l| l.starts_with("BT ")).map(|l| {
            let map = &maps.iter().find(|m| l.contains(&m.0)).unwrap().1;
            l.split('[').nth(1).unwrap().split('<').skip(1).flat_map(|h| h.split('>').next().unwrap().as_bytes().chunks(4)).map(|c| map[&u16::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()].clone()).collect()
        }).collect()).collect()
    }
    fn cell(t: &str, s: Style) -> Cell { Cell { text: t.into(), style: Rc::new(s), ..Default::default() } }
    fn framed() -> Style { Style { border: [Some(1); 4], ..Default::default() } }
    fn row(cells: Vec<(usize, Cell)>) -> Row { Row { cells: cells.into_iter().collect(), height: Some(60.0), ..Default::default() } }
    fn sheet(rows: Vec<Row>) -> Sheet { Sheet::new(Data { rows, ..Default::default() }) }
    fn file(s: &Sheet) -> Vec<u8> { crate::sheet_out::save_sheet(s, "PDF", "Отчёт").unwrap() }

    #[test]
    fn every_page_repeats_the_header_and_its_text_can_be_found() {
        let mut rows = vec![row(vec![(0, cell("Ҳисобот", Style::default()))]), row(vec![(0, cell("Шапка", framed())), (1, cell("Oʻzbekcha", framed()))])];
        rows.extend((0..120).map(|k| row(vec![(0, cell(&format!("Қатор {k}"), framed())), (1, cell("ўғил — 3\u{a0}000,00 ₽", framed()))])));
        let s = sheet(rows);
        s.props.borrow_mut().insert("фиксациясверху", Value::int(2));
        let f = file(&s);
        let t = texts(&f);
        assert_eq!(t.iter().map(Vec::len).collect::<Vec<_>>(), [102, 103, 45]);
        assert_eq!(t[0][..5], ["Ҳисобот", "Шапка", "Oʻzbekcha", "Қатор 0", "ўғил — 3\u{a0}000,00 ₽"]);
        assert_eq!(t[1][..3], ["Шапка", "Oʻzbekcha", "Қатор 49"]);
        assert_eq!((t[2][0].as_str(), t[2].last().unwrap().as_str()), ("Шапка", "3 из 3"));
        let all = objects(&f);
        assert!(all[1].starts_with(b"<</Type/Pages/Count 3/"));
        // equal pages of 124 rows with the fonts inside
        assert!(f.len() < 60_000, "{}", f.len());
        s.props.borrow_mut().insert("ориентациястраницы", Value::Sys("ОриентацияСтраницы".into(), "Ландшафт".into()));
        let f = file(&s);
        assert!(texts(&f).len() == 4 && String::from_utf8_lossy(&f).contains("/MediaBox[0 0 841.89 595.28]"));
    }
    #[test]
    fn texts_above_and_under_the_table_are_in_the_file() {
        let s = sheet(vec![row(vec![(0, cell("Şölgem Çeğara", framed()))])]);
        let band = |t: &str| Value::obj(crate::objects::Obj::Band(Rc::new(crate::objects::Obj::Struct(std::cell::RefCell::new(vec![crate::objects::Named { name: "Выводить".into(), low: "выводить".into(), value: Value::Bool(true) }, crate::objects::Named { name: "ТекстВЦентре".into(), low: "текствцентре".into(), value: Value::str(t) }])))));
        { let mut p = s.props.borrow_mut(); p.insert("верхнийколонтитул", band("Юқори ғ")); p.insert("нижнийколонтитул", band("Лист [&НомерСтраницы] / [&СтраницВсего]")); p.insert("размерстраницы", Value::str("Letter")); }
        let f = file(&s);
        assert_eq!(texts(&f), [["Şölgem Çeğara", "Юқори ғ", "Лист 1 / 1"]]);
        assert!(String::from_utf8_lossy(&f).contains("/MediaBox[0 0 612 792]"));
        // the same page as pixels, for a printer that knows no PDF
        let p = Plates::of(&crate::pages::Paged::of(&s, false));
        let c = p.draw(0, 100.0);
        assert_eq!((p.len(), c.width, c.height), (1, 850, 1100));
        assert!(c.pixels.iter().any(|x| *x < 100) && c.pixels[..850 * 3 * 30].iter().all(|x| *x == 255));
    }
    #[test]
    fn a_page_ends_where_the_document_says_and_a_wide_one_is_made_smaller() {
        let mut rows: Vec<Row> = (0..3).map(|k| row(vec![(0, cell(&format!("{k}"), Style::default())), (29, cell("край", Style::default()))])).collect();
        rows[0].page = true;
        let s = sheet(rows);
        let p = crate::pages::Paged::of(&s, crate::pages::turned(&s));
        assert!(p.wide && (p.scale - 1033.0 / (30.0 * 63.0)).abs() < 0.001);
        assert_eq!(texts(&file(&s)), [vec!["0", "край", "1 из 2"], vec!["1", "край", "2", "край", "2 из 2"]]);
        assert_eq!(texts(&file(&sheet(vec![]))), [["1 из 1"]]);
    }
    #[test]
    fn cells_look_as_the_document_says() {
        let font = |bold, italic, under| Some(Font { bold, italic, under, strike: under, ..Default::default() });
        let mut joined = cell("Общая ячейка", Style { back: Some([255, 0, 0]), font: font(true, true, true), ..framed() });
        joined.span = (1, 1);
        let s = sheet(vec![
            // what lies under a joined cell is not drawn
            row(vec![(0, joined), (1, cell("не видно", framed()))]), row(vec![(0, cell("не видно", framed()))]),
            row(vec![(0, cell("текст идёт на пустую соседнюю", Style { fore: Some([0, 0, 255]), ..Default::default() })), (2, cell("сосед", Style { turned: true, ..Default::default() }))]),
            Row { height: None, ..row(vec![(0, cell("слова по ширине ячейки переносят", Style { wrap: true, across: Some(Align::Justify), ..Default::default() }))]) },
        ]);
        let f = file(&s);
        assert_eq!(texts(&f)[0], ["Общая ячейка", "текст идёт на пустую соседнюю", "сосед", "слова по", "ширине", "ячейки", "переносят", "1 из 1"]);
        let page = objects(&f).into_iter().map(|o| String::from_utf8_lossy(&o).into_owned()).find(|o| o.contains(" Tm ")).unwrap();
        assert_eq!(page.lines().filter(|l| l.ends_with(" l S")).count(), 4);
        for x in ["1 0 0 rg\n33.75 778.14 94.5 30 re f", "/F2 8 Tf 1 0 0.2 1 ", "0 0 1 rg\nBT /F1 8 Tf 1 0 0 1 36.75 ", "0 1 -1 0 "] { assert!(page.contains(x), "{x} in\n{page}") }
        // the title goes to the properties of the file
        assert!(String::from_utf8_lossy(&f).contains("/Title<FEFF041E0442044704510442>"));
        // the row is as high as its lines
        let d = s.data.borrow();
        let lay = crate::pages::Lay::of(&d, &Default::default());
        assert!(lay.high(3) > 4.0 * 1.21 * 8.0 * 4.0 / 3.0);
    }
    #[test]
    fn a_chart_is_drawn_with_lines_and_curves() {
        use crate::chart::{Chart, Series};
        let page = |kind: &str, v: &[i64]| {
            let c = Chart::new(kind, "Продажи".into(), (0..v.len()).map(|k| format!("т{k}")).collect(), vec![Series { name: "с".into(), values: v.iter().map(|x| Some((*x).into())).collect(), sum: 0, own: String::new(), key: vec![] }]);
            let f = file(&sheet(vec![Row { chart: Some(Rc::new(c)), height: Some(0.0), ..Default::default() }, row(vec![(0, cell("под ней", Style::default()))])]));
            assert!(texts(&f)[0].contains(&"Продажи".to_string()));
            let all: Vec<String> = objects(&f).iter().map(|o| String::from_utf8_lossy(o).into_owned()).collect();
            (all.iter().find(|o| o.contains("q 0 J 1 j")).unwrap().clone(), all[3].clone())
        };
        let (p, res) = page("Гистограмма", &[100, 50]);
        // the blue columns, one twice as high; the table is under the chart: 20 pixels under 274
        let high: Vec<f32> = p.lines().skip_while(|l| *l != "0.15 0.49 0.88 rg").filter(|l| l.ends_with(" h f")).map(|l| { let v: Vec<f32> = l.split(' ').filter_map(|x| x.parse().ok()).skip(1).step_by(2).collect(); v.iter().copied().fold(0.0, f32::max) - v.iter().copied().fold(9999.0, f32::min) }).collect();
        assert!(high.len() == 2 && (high[0] - 2.0 * high[1]).abs() < 0.05, "{p}");
        assert!(!res.contains("ExtGState") && p.matches("q ").count() == p.matches("Q\n").count());
        assert!(p.lines().any(|l| l.starts_with("BT ") && l.contains(" 36.75 590.32 ")), "{p}");
        // a half and two quarters: a curve for each quarter; a whole circle has four
        assert_eq!(page("Круговая", &[1, 1, 2]).0.matches(" c\n").count(), 4);
        assert_eq!(page("Круговая", &[7]).0.matches(" c\n").count(), 4);
        let (p, res) = page("ГрафикСОбластями", &[1, 3, 2]);
        assert!(p.contains("q /G12 gs\n") && res.contains("/ExtGState<</G12<</ca 0.12>>>>") && p.contains("0.15 0.49 0.88 RG\n1.5 w "), "{p}{res}");
    }
    #[test]
    fn pictures_go_in_with_their_transparency() {
        let s = sheet(vec![row(vec![(0, cell("Лого", framed()))]), row(vec![(0, cell("ниже", framed()))])]);
        let png = crate::picture::tests::encode(2, 2, 6, &[255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 9, 9, 9, 0], 0);
        let mut p = crate::picture::Picture::new("Лого");
        p.image = Some(Rc::new(Image::new(png).unwrap()));
        (p.rows, p.cols, p.offset) = ((0, 1), (1, 2), [0.0, 0.0, 0.0, 0.0]);
        s.data.borrow_mut().pictures.push(p.clone());
        let f = file(&s);
        let all: Vec<String> = objects(&f).iter().map(|o| String::from_utf8_lossy(o).into_owned()).collect();
        let page = all.iter().find(|o| o.contains(" Tm ")).unwrap();
        // 63 pixels wide and 20 high, at the second column; the page is cut at its margins
        assert!(page.starts_with("q 33.75 33.75 527.78 774.39 re W n\n") && page.contains(" cm /Im1 Do Q\n"), "{page}");
        assert!(page.contains("q 47.25 0 0 15 81 793.14 cm"), "{page}");
        assert_eq!(all[3], "<</Font<</F1 7 0 R>>/XObject<</Im1 12 0 R>>>>");
        assert!(String::from_utf8_lossy(&f).contains("<</Type/XObject/Subtype/Image/Width 2/Height 2/BitsPerComponent 8/ColorSpace/DeviceRGB/SMask 13 0 R"));
        // the bodies of the streams: the colours, then how clear each pixel is
        let pixels = objects(&f);
        assert!(pixels[11].ends_with(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]));
        assert!(pixels[12].ends_with(&[255, 128, 255, 0]));
        // a JPEG goes in as it is
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0, 1, 0, 1, 1]; jpeg.extend([0; 9]); jpeg.extend([0xFF, 0xD9]);
        let mut q = p.clone();
        q.image = Some(Rc::new(Image::new(jpeg).unwrap()));
        s.data.borrow_mut().pictures.push(q);
        let f = file(&s);
        assert!(String::from_utf8_lossy(&f).contains("/ColorSpace/DeviceGray/Filter/DCTDecode"));
        assert!(String::from_utf8_lossy(&objects(&f)[4]).contains("/Im2 Do"));
    }
}
