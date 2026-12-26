//! A spreadsheet document as a picture. The drawing is the one that goes into a PDF, so the two look the same. No library is needed.
use crate::face::Face;
use crate::picture::Image;
use std::rc::Rc;

/// Paper around the document, in its pixels.
const MARGIN: f32 = 8.0;
/// Pixels of the biggest picture: about 180 MB while it is made.
const MOST: f32 = 60e6;
/// Windows and other programs do not take a longer side.
const SIDE: f32 = 30_000.0;
/// Lines of a pixel that are looked at.
const LINES: usize = 4;

/// RGB in rows.
pub struct Canvas { pub width: usize, pub height: usize, pub pixels: Vec<u8> }
/// What is drawn: words of a PDF page whose height is `high` points, with the fonts and pictures they name.
pub(crate) struct Drawing<'a> { pub words: &'a str, pub high: f32, pub fonts: [(&'static Face, &'a [char]); 2], pub images: &'a [Rc<Image>] }

/// Pixels of a picture for a part of a document, given in its pixels: left, top, right, bottom. A big document has fewer of them; `Err`: it is too big even so.
pub(crate) fn paint(g: &Drawing, [x0, y0, x1, y1]: [f32; 4], unit: f32, edge: f32) -> Result<Canvas, String> {
    let (w, h) = (x1 - x0 + 2.0 * MARGIN, y1 - y0 + 2.0 * MARGIN);
    let k = [2.0, 1.5, 1.0].into_iter().find(|k| w * k <= SIDE && h * k <= SIDE && w * k * h * k <= MOST).ok_or("Документ слишком велик для картинки: сохраните его в PDF или XLSX либо выделите часть")?;
    let (width, height) = ((w * k).ceil().max(1.0) as usize, (h * k).ceil().max(1.0) as usize);
    let mut c = Canvas { width, height, pixels: vec![255; width * height * 3] };
    let to = |x: f32, y: f32| ((x / unit - edge - x0 + MARGIN) * k, ((g.high - y) / unit - edge - y0 + MARGIN) * k);
    // nothing of the rest of the document is on the margins
    let clip = [(MARGIN * k) as usize - 1, (MARGIN * k) as usize - 1, width - (MARGIN * k) as usize + 1, height - (MARGIN * k) as usize + 1];
    c.draw(g, &to, k / unit, clip);
    Ok(c)
}

/// A whole page as a printer wants it: `wide` points across and `g.high` down, with this many dots in an inch.
pub(crate) fn page(g: &Drawing, wide: f32, dots: f32) -> Canvas {
    let k = dots / 72.0;
    let (width, height) = (((wide * k).round() as usize).max(1), ((g.high * k).round() as usize).max(1));
    let mut c = Canvas { width, height, pixels: vec![255; width * height * 3] };
    c.draw(g, &|x, y| (x * k, (g.high - y) * k), k, [0, 0, width, height]);
    c
}

#[derive(Clone)]
struct State { fill: [u8; 3], ink: [u8; 3], width: f32, square: bool, round: bool, alpha: f32, clip: [usize; 4], place: [f32; 6] }
type Path = Vec<Vec<(f32, f32)>>;

impl Canvas {
    fn draw(&mut self, g: &Drawing, to: &dyn Fn(f32, f32) -> (f32, f32), k: f32, clip: [usize; 4]) {
        let mut s = State { fill: [0; 3], ink: [0; 3], width: 1.0, square: false, round: false, alpha: 1.0, clip, place: [0.0; 6] };
        // what stands before a word: numbers, a name, a row of letters
        let (mut n, mut name, mut row) = (Vec::<f32>::with_capacity(8), "", "");
        let (mut path, mut boxes): (Path, Vec<[f32; 4]>) = (vec![], vec![]);
        let (mut kept, mut font, mut size, mut at) = (vec![], 0, 0.0, [0.0; 6]);
        for w in g.words.split_ascii_whitespace() {
            if w.starts_with('/') { name = w; continue }
            if w.starts_with('[') { row = w; continue }
            if let Ok(x) = w.parse::<f32>() { n.push(x); continue }
            let part = |i: usize| (n.get(i).copied().unwrap_or(0.0) * 255.0).round() as u8;
            match (w, n.as_slice()) {
                ("q", _) => kept.push(s.clone()),
                ("Q", _) => if let Some(x) = kept.pop() { s = x },
                ("rg", _) => s.fill = [part(0), part(1), part(2)],
                ("RG", _) => s.ink = [part(0), part(1), part(2)],
                ("G", _) => s.ink = [part(0); 3],
                ("w", [x]) => s.width = x * k,
                ("J", [x]) => s.square = *x == 2.0,
                ("j", [x]) => s.round = *x == 1.0,
                ("gs", _) => s.alpha = name[2..].parse::<f32>().unwrap_or(100.0) / 100.0,
                ("cm", [..]) if n.len() == 6 => s.place.copy_from_slice(&n),
                ("re", [x, y, w, h]) => { let (a, b) = (to(*x, y + h), to(x + w, *y)); boxes.push([a.0, a.1, b.0, b.1]) }
                ("m", [x, y]) => path.push(vec![to(*x, *y)]),
                ("l", [x, y]) => if let Some(p) = path.last_mut() { p.push(to(*x, *y)) },
                ("c", [a, b, c, d, e, f]) => if let Some(p) = path.last_mut() { curve(p, to(*a, *b), to(*c, *d), to(*e, *f)) },
                ("W", _) => for b in &boxes { for i in 0..2 { s.clip[i] = s.clip[i].max(b[i].round().max(0.0) as usize); s.clip[i + 2] = s.clip[i + 2].min(b[i + 2].round().max(0.0) as usize) } },
                ("n", _) => { boxes.clear(); path.clear() }
                ("f", _) => {
                    for b in boxes.drain(..) { self.block(b, s.fill, &s) }
                    self.fill(&path, s.fill, &s);
                    path.clear();
                }
                ("S", _) => for p in path.drain(..) { self.stroke(&p, &s) },
                ("Do", _) => if let Some(i) = name[3..].parse::<usize>().ok().and_then(|i| g.images.get(i.wrapping_sub(1))) {
                    let [w, _, _, h, x, y] = s.place;
                    let (a, b) = (to(x, y + h), to(x + w, y));
                    self.image(i, [a.0, a.1, b.0, b.1], &s);
                },
                ("Tf", [x]) => (font, size) = ((name == "/F2") as usize, *x),
                ("Tm", [..]) if n.len() == 6 => at.copy_from_slice(&n),
                ("TJ", _) => {
                    let (face, chars) = g.fonts[font];
                    let [a, b, c, d, e, f] = at;
                    let mut x = 0.0;
                    for (i, t) in row.trim_matches(['[', ']']).split(['<', '>']).enumerate() {
                        // between the letters stand gaps, in thousandths
                        if i % 2 == 0 { x -= t.parse::<f32>().unwrap_or(0.0) / 1000.0; continue }
                        for code in t.as_bytes().chunks(4) {
                            let Some(ch) = std::str::from_utf8(code).ok().and_then(|c| usize::from_str_radix(c, 16).ok()).and_then(|c| chars.get(c.wrapping_sub(1))) else { continue };
                            let put = |(u, v): (f32, f32)| { let (u, v) = ((u + x) * size, v * size); to(a * u + c * v + e, b * u + d * v + f) };
                            // letters out of the picture are not looked at
                            let q = put((0.5, 0.3));
                            let far = 2.0 * size * k;
                            if q.0 > s.clip[0] as f32 - far && q.0 < s.clip[2] as f32 + far && q.1 > s.clip[1] as f32 - far && q.1 < s.clip[3] as f32 + far {
                                let shape: Path = face.outline(*ch).iter().map(|c| c.iter().map(|p| put(*p)).collect()).collect();
                                self.fill(&shape, s.fill, &s);
                            }
                            x += face.advance(*ch);
                        }
                    }
                }
                _ => {}
            }
            n.clear();
        }
    }
    fn mix(&mut self, x: usize, y: usize, c: [u8; 3], a: f32) {
        let p = &mut self.pixels[(y * self.width + x) * 3..][..3];
        for (p, c) in p.iter_mut().zip(c) { *p = (*p as f32 + (c as f32 - *p as f32) * a).round() as u8 }
    }
    /// A box stands on whole pixels: neighbours have no light line between them, and a thin one does not vanish.
    fn block(&mut self, q: [f32; 4], c: [u8; 3], s: &State) {
        let side = |a: f32, b: f32, from: usize, to: usize| { let a = a.round().max(0.0) as usize; (a.max(from), (b.round().max(0.0) as usize).max(a + 1).min(to)) };
        let ((x0, x1), (y0, y1)) = (side(q[0], q[2], s.clip[0], s.clip[2]), side(q[1], q[3], s.clip[1], s.clip[3]));
        for y in y0..y1 { for x in x0..x1 { self.mix(x, y, c, s.alpha) } }
    }
    /// Closed outlines; what lies in two of them is filled once.
    fn fill(&mut self, path: &Path, c: [u8; 3], s: &State) {
        let edges: Vec<((f32, f32), (f32, f32))> = path.iter().flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()]))).filter(|e| e.0.1 != e.1.1).collect();
        let (top, low) = edges.iter().fold((f32::MAX, f32::MIN), |m, e| (m.0.min(e.0.1.min(e.1.1)), m.1.max(e.0.1.max(e.1.1))));
        let (from, to) = (s.clip[0] as f32, s.clip[2] as f32);
        if edges.is_empty() || from >= to { return }
        let mut cover = vec![0.0f32; s.clip[2] - s.clip[0]];
        let mut hits: Vec<(f32, i32)> = vec![];
        for y in s.clip[1].max(top.max(0.0) as usize)..s.clip[3].min(low.max(0.0).ceil() as usize) {
            let (mut first, mut last) = (cover.len(), 0);
            for l in 0..LINES {
                let at = y as f32 + (l as f32 + 0.5) / LINES as f32;
                hits.clear();
                hits.extend(edges.iter().filter(|(a, b)| (a.1 <= at) != (b.1 <= at)).map(|(a, b)| (a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0), if a.1 < b.1 { 1 } else { -1 })));
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut turns = 0;
                for i in 1..hits.len() {
                    turns += hits[i - 1].1;
                    let (a, b) = (hits[i - 1].0.clamp(from, to) - from, hits[i].0.clamp(from, to) - from);
                    if turns == 0 || b <= a { continue }
                    let (i, j) = (a as usize, (b.ceil() as usize).min(cover.len()));
                    (first, last) = (first.min(i), last.max(j));
                    for (x, v) in cover[i..j].iter_mut().enumerate() { let x = (i + x) as f32; *v += (b.min(x + 1.0) - a.max(x)) / LINES as f32 }
                }
            }
            for x in first..last { let v = std::mem::take(&mut cover[x]); if v > 0.0 { self.mix(s.clip[0] + x, y, c, v.min(1.0) * s.alpha) } }
        }
    }
    fn stroke(&mut self, p: &[(f32, f32)], s: &State) {
        let half = s.width / 2.0;
        let more = if s.square { half } else { 0.0 };
        // a line of a table is a box
        if let [a, b] = p { if a.0 == b.0 || a.1 == b.1 {
            let (l, r, t, d) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
            let (x, y) = if a.1 == b.1 { (more, half) } else { (half, more) };
            return self.block([l - x, t - y, r + x, d + y], s.ink, s)
        } }
        // the parts go round one way, so they do not take each other away
        let mut all: Path = vec![];
        for w in p.windows(2) {
            let (x, y) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let long = x.hypot(y);
            if long == 0.0 { continue }
            let (x, y) = (x / long * half, y / long * half);
            let (a, b) = ((w[0].0 - x * more / half, w[0].1 - y * more / half), (w[1].0 + x * more / half, w[1].1 + y * more / half));
            all.push(vec![(a.0 + y, a.1 - x), (b.0 + y, b.1 - x), (b.0 - y, b.1 + x), (a.0 - y, a.1 + x)]);
        }
        if s.round && p.len() > 2 { for c in &p[1..p.len() - 1] { all.push((0..12).map(|i| { let t = i as f32 / 12.0 * std::f32::consts::TAU; (c.0 + t.cos() * half, c.1 + t.sin() * half) }).collect()) } }
        self.fill(&all, s.ink, s);
    }
    fn image(&mut self, i: &Image, q: [f32; 4], s: &State) {
        // the place of a file whose pixels cannot be read yet
        let Ok(rgba) = i.rgba() else { return self.block(q, [0xE7; 3], s) };
        let (w, h) = (i.width as usize, i.height as usize);
        let (kx, ky) = (w as f32 / (q[2] - q[0]).max(0.01), h as f32 / (q[3] - q[1]).max(0.01));
        for y in s.clip[1].max(q[1].round().max(0.0) as usize)..s.clip[3].min(q[3].round().max(0.0) as usize) {
            for x in s.clip[0].max(q[0].round().max(0.0) as usize)..s.clip[2].min(q[2].round().max(0.0) as usize) {
                // the mean of all pixels that come here, but not more than 8 x 8 of them
                let span = |at: f32, k: f32, n: usize| { let a = (at * k).max(0.0) as usize; let b = ((at + 1.0) * k).ceil() as usize; let (a, b) = (a.min(n - 1), b.clamp(1, n)); let b = b.max(a + 1); (a..b).step_by(((b - a) / 8).max(1)) };
                let (mut sum, mut count) = ([0.0f32; 4], 0.0);
                for v in span(y as f32 - q[1], ky, h) { for u in span(x as f32 - q[0], kx, w) {
                    let p = &rgba[(v * w + u) * 4..][..4];
                    let a = p[3] as f32 / 255.0;
                    for (s, p) in sum.iter_mut().zip(p) { *s += *p as f32 * a }
                    sum[3] += a - p[3] as f32 * a;
                    count += 1.0;
                } }
                if sum[3] > 0.0 { let a = sum[3]; self.mix(x, y, [0, 1, 2].map(|i| (sum[i] / a).round() as u8), a / count * s.alpha) }
            }
        }
    }
}
fn curve(p: &mut Vec<(f32, f32)>, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
    let Some(from) = p.last().copied() else { return };
    let n = (((c.0 - from.0).hypot(c.1 - from.1)).sqrt() * 2.0).ceil().clamp(4.0, 64.0) as usize;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let [k0, k1, k2, k3] = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        p.push((from.0 * k0 + a.0 * k1 + b.0 * k2 + c.0 * k3, from.1 * k0 + a.1 * k1 + b.1 * k2 + c.1 * k3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::canvas;
    use crate::sheet::{Cell, Data, Font, Row, Sheet, Style};

    fn cell(t: &str, s: Style) -> Cell { Cell { text: t.into(), style: Rc::new(s), ..Default::default() } }
    fn sheet(rows: Vec<Vec<Cell>>) -> Sheet { Sheet::new(Data { rows: rows.into_iter().map(|r| Row { cells: r.into_iter().enumerate().collect(), height: Some(60.0), ..Default::default() }).collect(), ..Default::default() }) }
    /// A point of the document, in its pixels.
    fn at(c: &Canvas, x: f32, y: f32) -> [u8; 3] { let (x, y) = (((x + MARGIN) * 2.0) as usize, ((y + MARGIN) * 2.0) as usize); c.pixels[(y * c.width + x) * 3..][..3].try_into().unwrap() }

    #[test]
    fn a_table_is_a_picture_with_its_colours_lines_and_texts() {
        let red = Style { back: Some([255, 0, 0]), border: [Some(1); 4], ..Default::default() };
        let blue = Style { fore: Some([0, 0, 255]), font: Some(Font { bold: true, ..Default::default() }), ..Default::default() };
        // columns are 63 pixels wide, rows are 20 high
        let s = sheet(vec![vec![cell("", red.clone()), cell("ШШШ", blue)], vec![cell("", Style::default()), cell("", red)]]);
        let c = canvas(&s, None).unwrap();
        assert_eq!((c.width, c.height), ((126 + 16) * 2, (40 + 16) * 2));
        assert_eq!((at(&c, 30.0, 10.0), at(&c, 100.0, 30.0), at(&c, 30.0, 30.0), at(&c, -4.0, -4.0)), ([255, 0, 0], [255, 0, 0], [255; 3], [255; 3]));
        // a line is black in its whole width and as sharp as a line can be
        assert_eq!((at(&c, 30.0, 0.0), at(&c, 30.0, -0.5), at(&c, 30.0, 0.5), at(&c, 30.0, -1.0)), ([0; 3], [0; 3], [255, 0, 0], [255; 3]));
        // the letters: only paper and blue, and enough of it
        let ink = (0..63 * 2).flat_map(|x| (0..19 * 2).map(move |y| (x as f32 / 2.0 + 64.0, y as f32 / 2.0 + 0.5))).filter(|(x, y)| { let p = at(&c, *x, *y); assert!(p[0] == p[1] && p[2] == 255 || p == [0; 3] || p[0] == 255, "{p:?}"); p == [0, 0, 255] }).count();
        assert!((60..400).contains(&ink), "{ink}");
        // some cells only
        let c = canvas(&s, Some([1, 1, 9, 1])).unwrap();
        assert_eq!((c.width, c.height, at(&c, 30.0, 10.0)), ((63 + 16) * 2, (20 + 16) * 2, [255, 0, 0]));
        // the file is read back as it was
        let png = crate::picture::Image::new(crate::sheet_out::save_sheet(&s, "PNG", "").unwrap()).unwrap();
        let c = canvas(&s, None).unwrap();
        assert_eq!((png.width as usize, png.height as usize), (c.width, c.height));
        assert!(png.rgba().unwrap().chunks(4).zip(c.pixels.chunks(3)).all(|(a, b)| a[..3] == *b && a[3] == 255));
        assert!(crate::sheet_out::save_sheet(&sheet(vec![]), "PNG", "").is_ok());
    }
    #[test]
    fn a_long_document_has_fewer_pixels_or_says_that_it_is_too_long() {
        let of = |n: usize| canvas(&sheet((0..n).map(|k| vec![cell(&k.to_string(), Style::default())]).collect()), None).map(|c| (c.width, c.height));
        assert_eq!(of(700).unwrap(), (79 * 2, 14_016 * 2));
        assert_eq!(of(1400).unwrap(), (79, 28_016));
        assert!(of(2000).unwrap_err().contains("PDF"));
    }
    #[test]
    fn letters_have_their_holes() {
        // the middle of «О» is paper, its side is not; «Ё» is made of other glyphs and has three parts
        let f = crate::face::face(false);
        assert_eq!(["О", "Ё", "ў", " "].map(|t| f.outline(t.chars().next().unwrap()).len() > 1), [true, true, true, false]);
        let mut c = Canvas { width: 100, height: 100, pixels: vec![255; 30_000] };
        let s = State { fill: [0; 3], ink: [0; 3], width: 1.0, square: false, round: false, alpha: 1.0, clip: [0, 0, 100, 100], place: [0.0; 6] };
        let path: Path = f.outline('О').iter().map(|p| p.iter().map(|p| (p.0 * 100.0, 90.0 - p.1 * 100.0)).collect()).collect();
        c.fill(&path, [0; 3], &s);
        let row: Vec<bool> = (0..100).map(|x| c.pixels[(54 * 100 + x) * 3] < 128).collect();
        assert_eq!(row.windows(2).filter(|w| w[0] != w[1]).count(), 4);
    }
}
