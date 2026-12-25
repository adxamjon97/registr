//! The two fonts documents are drawn with (Inter, SIL OFL, `studio/fonts/Inter-LICENSE.txt`): widths of texts, lines of a cell, a part of the font for a file.
use std::collections::HashMap;
use std::sync::OnceLock;

pub static REGULAR: &[u8] = include_bytes!("../studio/fonts/Inter-Regular.ttf");
pub static BOLD: &[u8] = include_bytes!("../studio/fonts/Inter-SemiBold.ttf");

fn u16_at(d: &[u8], at: usize) -> u16 { u16::from_be_bytes([d[at], d[at + 1]]) }
fn i16_at(d: &[u8], at: usize) -> i16 { u16_at(d, at) as i16 }
fn u32_at(d: &[u8], at: usize) -> usize { u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) as usize }

/// Sizes are parts of the size of the letters.
pub struct Face { pub name: &'static str, data: &'static [u8], pub up: f32, /** Below the line, it is positive. */ pub down: f32, pub cap: f32, pub under: (f32, f32), pub frame: [f32; 4], /** Glyphs of the first 65 536 characters. */ glyphs: Vec<u16>, advances: Vec<f32> }
pub fn face(bold: bool) -> &'static Face {
    static ALL: [OnceLock<Face>; 2] = [const { OnceLock::new() }; 2];
    ALL[bold as usize].get_or_init(|| if bold { Face::read("Inter-SemiBold", BOLD) } else { Face::read("Inter-Regular", REGULAR) })
}
fn table(d: &'static [u8], tag: &[u8; 4]) -> &'static [u8] {
    (0..u16_at(d, 4) as usize).map(|k| 12 + k * 16).find(|t| &d[*t..*t + 4] == tag).map_or(&[], |t| &d[u32_at(d, t + 8)..][..u32_at(d, t + 12)])
}
/// One line of a text. `last`: a paragraph ends with it.
pub struct Line { pub text: String, pub width: f32, pub last: bool }
impl Face {
    fn read(name: &'static str, data: &'static [u8]) -> Face {
        let (head, hhea, post) = (table(data, b"head"), table(data, b"hhea"), table(data, b"post"));
        let units = u16_at(head, 18) as f32;
        let part = |t: &[u8], at: usize| i16_at(t, at) as f32 / units;
        // the map of characters with ranges of two bytes
        let cmap = table(data, b"cmap");
        let map = (0..u16_at(cmap, 2) as usize).map(|k| &cmap[u32_at(cmap, 8 + k * 8)..]).find(|m| u16_at(m, 0) == 4).unwrap_or(&[0; 16]);
        let n = u16_at(map, 6) as usize;
        let mut glyphs = vec![0; 65_536];
        for k in (0..n).step_by(2) {
            let (end, start, delta, at) = (u16_at(map, 14 + k), u16_at(map, 16 + n + k), u16_at(map, 16 + 2 * n + k), 16 + 3 * n + k);
            for c in start..=end {
                let shift = u16_at(map, at) as usize;
                let g = if shift == 0 { c.wrapping_add(delta) } else { match map.get(at + shift + 2 * (c - start) as usize..).filter(|m| m.len() > 1).map_or(0, |m| u16_at(m, 0)) { 0 => 0, g => g.wrapping_add(delta) } };
                glyphs[c as usize] = g;
            }
        }
        let (hmtx, n) = (table(data, b"hmtx"), u16_at(hhea, 34) as usize);
        let advances = glyphs.iter().map(|g| u16_at(hmtx, 4 * (*g as usize).min(n - 1)) as f32 / units).collect();
        Face { name, data, up: part(hhea, 4), down: -part(hhea, 6), cap: part(table(data, b"OS/2"), 88), under: (part(post, 8), part(post, 10)), frame: [36, 38, 40, 42].map(|at| part(head, at)), glyphs, advances }
    }
    /// The number of a glyph, 0 for what the font has not.
    fn glyph(&self, c: char) -> u16 { self.glyphs.get(c as usize).copied().unwrap_or(0) }
    /// The advance and the space at the left, as the font has them.
    fn metric(&self, g: u16) -> (u16, i16) {
        let (t, n, g) = (table(self.data, b"hmtx"), u16_at(table(self.data, b"hhea"), 34) as usize, g as usize);
        (u16_at(t, 4 * g.min(n - 1)), if g < n { i16_at(t, 4 * g + 2) } else { i16_at(t, 4 * n + 2 * (g - n)) })
    }
    pub fn advance(&self, c: char) -> f32 { self.advances.get(c as usize).copied().unwrap_or(self.advances[0]) }
    pub fn width(&self, t: &str) -> f32 { t.chars().map(|c| self.advance(c)).sum() }
    /// Lines of a text; `width`: where they are broken, in sizes of the letters. The rules are those of the window: after a space, then after a dash, a sign, anywhere.
    pub fn lines(&self, t: &str, width: Option<f32>) -> Vec<Line> {
        let mut out = vec![];
        let mut put = |x: &[char], last| { let text: String = x.iter().collect(); let text = if last && width.is_none() { text } else { text.trim_end().to_string() }; out.push(Line { width: self.width(&text), text, last }) };
        for p in t.lines() {
            let x: Vec<char> = p.chars().flat_map(|c| std::iter::repeat_n(if c == '\t' { ' ' } else { c }, if c == '\t' { 4 } else { !(c.is_control() || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}' | '\u{feff}')) as usize })).collect();
            let (mut from, mut at, mut w) = (0, 0, 0.0);
            // the last places to break at: how good they are and where the next line begins
            let mut breaks = [None; 4];
            while let (Some(limit), Some(c)) = (width, x.get(at)) {
                w += self.advance(*c);
                if w > limit { if let Some(k) = breaks.iter().flatten().next().copied() { put(&x[from..k], false); (from, w, breaks) = (k, 0.0, [None; 4]); at = k; continue } }
                at += 1;
                breaks[match c { ' ' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{3000}' => 0, '-' => 1, c if c.is_ascii_punctuation() => 2, _ => 3 }] = Some(at);
                breaks[3] = Some(at);
            }
            put(&x[from..], true);
        }
        out
    }
    /// The outlines of a letter in sizes of the letters, `y` goes up. Curves are short lines already.
    pub fn outline(&self, c: char) -> Vec<Vec<(f32, f32)>> {
        let mut out = vec![];
        self.shape(self.glyph(c), &mut out, 0);
        let units = u16_at(table(self.data, b"head"), 18) as f32;
        for p in out.iter_mut().flatten() { *p = (p.0 / units, p.1 / units) }
        out
    }
    fn shape(&self, g: u16, out: &mut Vec<Vec<(f32, f32)>>, deep: u8) {
        let (d, loca, glyf) = (self.data, table(self.data, b"loca"), table(self.data, b"glyf"));
        let place = |g: usize| if u16_at(table(d, b"head"), 50) == 1 { u32_at(loca, 4 * g) } else { 2 * u16_at(loca, 2 * g) as usize };
        let s = &glyf[place(g as usize)..place(g as usize + 1)];
        if s.is_empty() || deep > 5 { return }
        let n = i16_at(s, 0);
        if n < 0 {
            // a glyph of other glyphs, each moved and scaled
            let mut at = 10;
            loop {
                let how = u16_at(s, at);
                let from = out.len();
                self.shape(u16_at(s, at + 2), out, deep + 1);
                let (x, y) = if how & 1 != 0 { (i16_at(s, at + 4) as f32, i16_at(s, at + 6) as f32) } else { (s[at + 4] as i8 as f32, s[at + 5] as i8 as f32) };
                at += if how & 1 != 0 { 8 } else { 6 };
                let mut part = || { at += 2; i16_at(s, at - 2) as f32 / 16_384.0 };
                let [a, b, c, d] = if how & 8 != 0 { let k = part(); [k, 0.0, 0.0, k] } else if how & 0x40 != 0 { [part(), 0.0, 0.0, part()] } else if how & 0x80 != 0 { [part(), part(), part(), part()] } else { [1.0, 0.0, 0.0, 1.0] };
                for p in out[from..].iter_mut().flatten() { *p = (a * p.0 + c * p.1 + x, b * p.0 + d * p.1 + y) }
                if how & 0x20 == 0 { return }
            }
        }
        let ends: Vec<usize> = (0..n as usize).map(|k| u16_at(s, 10 + 2 * k) as usize + 1).collect();
        let count = ends.last().copied().unwrap_or(0);
        let mut at = 12 + 2 * n as usize;
        at += u16_at(s, at - 2) as usize;
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count {
            let f = s[at];
            at += 1;
            flags.push(f);
            if f & 8 != 0 { flags.extend(std::iter::repeat_n(f, s[at] as usize)); at += 1 }
        }
        // `short`: one byte, `same`: its sign, or the number is the one before
        let mut side = |short: u8, same: u8| { let mut v = 0i32; flags.iter().take(count).map(|f| { if f & short != 0 { v += if f & same != 0 { s[at] as i32 } else { -(s[at] as i32) }; at += 1 } else if f & same == 0 { v += i16_at(s, at) as i32; at += 2 } v as f32 }).collect::<Vec<_>>() };
        let (xs, ys) = (side(2, 16), side(4, 32));
        let mut from = 0;
        for end in ends {
            let n = end - from;
            let p = |k: usize| { let k = from + k % n; (xs[k], ys[k], flags[k] & 1 != 0) };
            let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if n > 1 {
                // it begins at a point of the line, or between two that are not on it
                let first = (0..n).find(|k| p(*k).2);
                let (start, shift) = match first { Some(k) => ((p(k).0, p(k).1), k + 1), None => (mid((p(n - 1).0, p(n - 1).1), (p(0).0, p(0).1)), 0) };
                let mut line = vec![start];
                let mut pull: Option<(f32, f32)> = None;
                let bend = |line: &mut Vec<(f32, f32)>, c: (f32, f32), to: (f32, f32)| { let a = line[line.len() - 1]; for i in 1..=6 { let t = i as f32 / 6.0; let u = 1.0 - t; line.push((u * u * a.0 + 2.0 * u * t * c.0 + t * t * to.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * to.1)) } };
                for k in 0..n {
                    let (x, y, on) = p(shift + k);
                    match (pull.take(), on) {
                        (None, true) => line.push((x, y)),
                        (None, false) => pull = Some((x, y)),
                        (Some(c), true) => bend(&mut line, c, (x, y)),
                        (Some(c), false) => { bend(&mut line, c, mid(c, (x, y))); pull = Some((x, y)) }
                    }
                }
                if let Some(c) = pull { bend(&mut line, c, start) }
                out.push(line);
            }
            from = end;
        }
    }
    /// A font of these characters only: the first has the glyph 1. Hints for small screens are left out.
    pub fn subset(&self, chars: &[char]) -> Vec<u8> {
        let (d, loca, glyf) = (self.data, table(self.data, b"loca"), table(self.data, b"glyf"));
        let long = u16_at(table(d, b"head"), 50) == 1;
        let place = |g: usize| if long { u32_at(loca, 4 * g) } else { 2 * u16_at(loca, 2 * g) as usize };
        let mut from: Vec<u16> = std::iter::once(0).chain(chars.iter().map(|c| self.glyph(*c))).collect();
        let mut seen: HashMap<u16, u16> = HashMap::new();
        for (k, g) in from.iter().enumerate() { seen.entry(*g).or_insert(k as u16); }
        let (mut shapes, mut places, mut metrics, mut k) = (vec![], vec![], vec![], 0);
        while let Some(g) = from.get(k).copied() {
            places.extend((shapes.len() as u32).to_be_bytes());
            let (w, left) = self.metric(g);
            metrics.extend(w.to_be_bytes()); metrics.extend(left.to_be_bytes());
            let s = &glyf[place(g as usize)..place(g as usize + 1)];
            if s.is_empty() {
            } else if i16_at(s, 0) >= 0 {
                let n = 10 + 2 * i16_at(s, 0) as usize;
                shapes.extend(&s[..n]); shapes.extend([0, 0]); shapes.extend(&s[n + 2 + u16_at(s, n) as usize..]);
            } else {
                // a glyph of other glyphs: they come, too, with new numbers
                shapes.extend(&s[..10]);
                let mut at = 10;
                loop {
                    let (how, g) = (u16_at(s, at), u16_at(s, at + 2));
                    let n = *seen.entry(g).or_insert_with(|| { from.push(g); (from.len() - 1) as u16 });
                    let next = at + 4 + if how & 1 != 0 { 4 } else { 2 } + if how & 8 != 0 { 2 } else if how & 0x40 != 0 { 4 } else if how & 0x80 != 0 { 8 } else { 0 };
                    shapes.extend((how & !0x100).to_be_bytes()); shapes.extend(n.to_be_bytes()); shapes.extend(&s[at + 4..next]);
                    at = next;
                    if how & 0x20 == 0 { break }
                }
            }
            while shapes.len() % 4 != 0 { shapes.push(0) }
            k += 1;
        }
        places.extend((shapes.len() as u32).to_be_bytes());
        let n = (from.len() as u16).to_be_bytes();
        let (mut head, mut hhea, mut maxp) = (table(d, b"head").to_vec(), table(d, b"hhea").to_vec(), table(d, b"maxp").to_vec());
        head[8..12].fill(0); head[50..52].copy_from_slice(&[0, 1]);
        hhea[34..36].copy_from_slice(&n); maxp[4..6].copy_from_slice(&n); maxp[26..28].fill(0);
        let sum = |t: &[u8]| t.chunks(4).fold(0u32, |a, c| { let mut x = [0; 4]; x[..c.len()].copy_from_slice(c); a.wrapping_add(u32::from_be_bytes(x)) });
        let tables = [(b"glyf", shapes), (b"head", head), (b"hhea", hhea), (b"hmtx", metrics), (b"loca", places), (b"maxp", maxp)];
        let mut out = vec![0, 1, 0, 0, 0, 6, 0, 64, 0, 2, 0, 32];
        let (mut body, mut head_at) = (vec![], 0);
        for (tag, t) in &tables {
            let at = 12 + 16 * tables.len() + body.len();
            if *tag == b"head" { head_at = at }
            out.extend(*tag);
            for x in [sum(t), at as u32, t.len() as u32] { out.extend(x.to_be_bytes()) }
            body.extend(t);
            while body.len() % 4 != 0 { body.push(0) }
        }
        out.extend(body);
        let fix = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
        out[head_at + 8..head_at + 12].copy_from_slice(&fix.to_be_bytes());
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_break_where_the_window_breaks_them() {
        let f = face(false);
        let of = |t: &str, w: f32| f.lines(t, Some(w)).into_iter().map(|l| (l.text, l.last)).collect::<Vec<_>>();
        let l = |t: &str, last| (t.to_string(), last);
        assert_eq!(of("Гулистон шаҳри\nОʻzbekiston", 6.0), [l("Гулистон", false), l("шаҳри", true), l("Оʻzbekiston", true)]);
        assert_eq!(of("аааа-бббб", 3.5), [l("аааа-", false), l("бббб", true)]);
        // a word longer than the line is not lost
        assert_eq!(of("абвгдежзик", 2.0).iter().map(|x| x.0.as_str()).collect::<String>(), "абвгдежзик");
        assert_eq!(of("аб", 0.0).len(), 2);
        assert_eq!(f.lines("а\tб\r\n", None)[0].text, "а    б");
        for c in "ўқғҳЎҚҒҲʻʼ№₽«»—\u{a0}".chars() { assert!(f.glyph(c) > 0 && face(true).glyph(c) > 0, "{c}") }
    }
}
