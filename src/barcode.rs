//! Bar codes drawn by our own hand: EAN-13, EAN-8, Code 128, Code 39, ITF-14, QR, Data Matrix. 1C needs a component for them.
//! `НарисоватьШтрихкод` gives a picture. It is a PNG that remembers what it is made of, so a window, a printer and a PDF draw its bars as boxes and not as pixels.
use crate::face::face;
use crate::interp::{Interp, Res, idx, truth};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use std::rc::Rc;

type R<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Ean13, Ean8, Code128, Gs1128, Code39, Itf14, Qr, Matrix, Gs1Matrix }
/// Names people write; only letters and digits of them matter.
const KINDS: [(&str, Kind); 9] = [("EAN13", Kind::Ean13), ("EAN8", Kind::Ean8), ("Code128", Kind::Code128), ("GS1-128", Kind::Gs1128), ("Code39", Kind::Code39), ("ITF14", Kind::Itf14), ("QR", Kind::Qr), ("DataMatrix", Kind::Matrix), ("GS1DataMatrix", Kind::Gs1Matrix)];
fn bare(t: &str) -> String { t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }
impl Kind {
    fn of(t: &str) -> R<Kind> {
        let b = bare(t);
        let b = match b.as_str() { "qrcode" | "qrкод" => "qr", "ean128" => "gs1128", b => b };
        KINDS.iter().find(|k| bare(k.0) == b).map(|k| k.1).ok_or_else(|| format!("Вид штрихкода «{t}» неизвестен. Есть: {}", KINDS.map(|k| k.0).join(", ")))
    }
    fn name(self) -> &'static str { KINDS.iter().find(|k| k.1 == self).map_or("", |k| k.0) }
    pub fn flat(self) -> bool { matches!(self, Kind::Qr | Kind::Matrix | Kind::Gs1Matrix) }
}
/// How much of a QR may be lost.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level { L, M, Q, H }
/// What a code is and how it is drawn. `module`: pixels of the thinnest bar; `high`: of the bars, in modules; `words`: the text under them; `edge`: free paper around.
#[derive(Clone, PartialEq, Debug)]
pub struct Code { pub kind: Kind, pub text: String, pub module: usize, pub high: usize, pub words: bool, pub edge: bool, pub level: Level }
/// The code in modules: black boxes (left, top, width, height) and texts (their middle, line, size) on white paper.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drawing { pub wide: f32, pub high: f32, pub boxes: Vec<[f32; 4]>, pub texts: Vec<(f32, f32, f32, String)> }
/// Squares of a flat code in rows; `true` is black.
#[derive(Clone, PartialEq, Debug)]
pub struct Grid { pub side: usize, pub on: Vec<bool> }
impl Grid {
    fn new(side: usize) -> Grid { Grid { side, on: vec![false; side * side] } }
    fn at(&self, x: usize, y: usize) -> bool { self.on[y * self.side + x] }
    fn set(&mut self, x: usize, y: usize, v: bool) { self.on[y * self.side + x] = v }
}

/// Between the parts of a GS1 code whose length may differ.
const GS: char = '\u{1D}';
/// The size of letters under bars, in modules: a digit of an EAN is as wide as its bars.
const LETTERS: f32 = 11.0;

impl Code {
    pub fn new(kind: Kind, text: &str) -> Code { Code { kind, text: text.into(), module: 4, high: match kind { Kind::Ean13 => 69, Kind::Ean8 => 55, _ => 50 }, words: true, edge: true, level: Level::M } }
    pub fn draw(&self) -> R<Drawing> {
        if self.text.is_empty() { return Err("Нет текста для штрихкода".into()) }
        if self.kind.flat() {
            let g = match self.kind { Kind::Qr => qr(&self.text, self.level)?, k => matrix(&self.text, k == Kind::Gs1Matrix)? };
            let e = if !self.edge { 0 } else if self.kind == Kind::Qr { 4 } else { 2 };
            let mut d = Drawing { wide: (g.side + 2 * e) as f32, high: (g.side + 2 * e) as f32, ..Default::default() };
            // a row of black squares is one box, and so are equal rows
            let mut open: Vec<(usize, usize, usize)> = vec![];
            for y in 0..=g.side {
                let mut row = vec![];
                let mut x = 0;
                while y < g.side && x < g.side {
                    if !g.at(x, y) { x += 1; continue }
                    let from = x;
                    while x < g.side && g.at(x, y) { x += 1 }
                    row.push((from, x, open.iter().find(|o| (o.0, o.1) == (from, x)).map_or(y, |o| o.2)));
                }
                for o in open.iter().filter(|o| !row.contains(o)) { d.boxes.push([(o.0 + e) as f32, (o.2 + e) as f32, (o.1 - o.0) as f32, (y - o.2) as f32]) }
                open = row;
            }
            return Ok(d)
        }
        // widths of bars and gaps by turns, the first is a bar
        let (bars, words) = match self.kind {
            Kind::Ean13 | Kind::Ean8 => { let t = checked(&self.text, if self.kind == Kind::Ean13 { 13 } else { 8 })?; (ean(&t), t) }
            Kind::Itf14 => { let t = checked(&self.text, 14)?; (itf(&t), t) }
            Kind::Code39 => (code39(&self.text)?, self.text.clone()),
            k => { let t = if k == Kind::Gs1128 { gs1(&self.text)? } else { self.text.clone() }; (code128(&t, k == Kind::Gs1128)?, if k == Kind::Gs1128 { shown(&self.text) } else { t }) }
        };
        let size: usize = bars.iter().map(|b| *b as usize).sum();
        let (left, right) = match self.kind { _ if !self.edge => (if self.words && self.kind == Kind::Ean13 { 8 } else { 0 }, 0), Kind::Ean13 => (11, 7), Kind::Ean8 => (7, 7), _ => (10, 10) };
        let wide = (left + size + right) as f32;
        let frame = if self.kind == Kind::Itf14 { 2.0 } else { 0.0 };
        let (top, high) = (frame + if self.edge { 1.0 } else { 0.0 }, self.high as f32);
        let mut d = Drawing { wide, high: top + high + frame + if self.words { LETTERS } else if self.edge { 1.0 } else { 0.0 }, ..Default::default() };
        // bars that divide an EAN go down between its digits
        let guard = |x: usize| self.words && match self.kind { Kind::Ean13 => matches!(x, 0..3 | 45..50 | 92..), Kind::Ean8 => matches!(x, 0..3 | 31..36 | 64..), _ => false };
        let mut x = 0;
        for (k, b) in bars.iter().enumerate() { if k % 2 == 0 { d.boxes.push([(left + x) as f32, top, *b as f32, high + if guard(x) { 5.0 } else { 0.0 }]) } x += *b as usize }
        // ink along the ends of the bars keeps a reader from a part of the code
        if frame > 0.0 { for y in [top - frame, top + high] { d.boxes.push([0.0, y, wide, frame]) } }
        if self.words {
            let line = top + high + frame + 1.5 + LETTERS * face(false).cap;
            let digits = |d: &mut Drawing, t: &str, from: usize| for (k, c) in t.chars().enumerate() { d.texts.push(((left + from + 7 * k) as f32 + 3.5, line, LETTERS, c.to_string())) };
            match self.kind {
                Kind::Ean13 => { d.texts.push((left as f32 - 5.0, line, LETTERS, words[..1].into())); digits(&mut d, &words[1..7], 3); digits(&mut d, &words[7..], 50) }
                Kind::Ean8 => { digits(&mut d, &words[..4], 3); digits(&mut d, &words[4..], 36) }
                _ => { let t: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect(); let s = LETTERS.min(wide / face(false).width(&t).max(0.01)); d.texts.push((wide / 2.0, line, s, t)) }
            }
        }
        Ok(d)
    }
    /// The picture. The chunk `rgBC` of the file keeps what is drawn; programs that change the pixels drop it.
    pub fn png(&self) -> R<Vec<u8>> {
        let d = self.draw()?;
        let k = self.module.max(1);
        if d.wide * k as f32 > 30_000.0 || d.wide * d.high * (k * k) as f32 > 40e6 { return Err("Штрихкод слишком велик: уменьшите «Модуль»".into()) }
        let c = crate::pdf::code(&d, k as f32);
        let say = format!("{}\n{k}\n{}\n{}\n{}\n{:?}\n{}", self.kind.name(), self.high, self.words as u8, self.edge as u8, self.level, self.text);
        Ok(crate::picture::to_png_with(c.width, c.height, &c.pixels, Some((b"rgBC", say.as_bytes()))))
    }
    /// What the chunk of a file says.
    pub(crate) fn read(b: &[u8]) -> Option<Code> {
        let mut p = std::str::from_utf8(b).ok()?.splitn(7, '\n');
        let mut next = || p.next();
        Some(Code { kind: Kind::of(next()?).ok()?, module: next()?.parse().ok()?, high: next()?.parse().ok()?, words: next()? == "1", edge: next()? == "1", level: level(next()?)?, text: next()?.into() })
    }
}
fn level(t: &str) -> Option<Level> { Some(match t.trim() { "L" | "l" => Level::L, "M" | "m" => Level::M, "Q" | "q" => Level::Q, "H" | "h" => Level::H, _ => return None }) }

// ---- bars
/// Digits with the last one checked, or added when it is not there.
fn checked(t: &str, n: usize) -> R<String> {
    let t = t.trim();
    if !t.bytes().all(|b| b.is_ascii_digit()) || !(n - 1..=n).contains(&t.len()) { return Err(format!("Штрихкод «{t}»: нужны {} или {n} цифр", n - 1)) }
    let sum: u32 = t.bytes().take(n - 1).enumerate().map(|(k, b)| (b - b'0') as u32 * if (n - k) % 2 == 0 { 3 } else { 1 }).sum();
    let own = char::from(b'0' + ((10 - sum % 10) % 10) as u8);
    match t.chars().nth(n - 1) { Some(c) if c != own => Err(format!("Штрихкод «{t}»: контрольная цифра должна быть {own}")), Some(_) => Ok(t.into()), None => Ok(format!("{t}{own}")) }
}
/// Gap, bar, gap, bar of each digit on the left side; on the right the same begins with a bar.
const DIGITS: [[u8; 4]; 10] = [[3, 2, 1, 1], [2, 2, 2, 1], [2, 1, 2, 2], [1, 4, 1, 1], [1, 1, 3, 2], [1, 2, 3, 1], [1, 1, 1, 4], [1, 3, 1, 2], [1, 2, 1, 3], [3, 1, 1, 2]];
/// Which of the six digits on the left are mirrored: the first digit of an EAN-13 is told by it.
const FIRST: [u8; 10] = [0b000000, 0b001011, 0b001101, 0b001110, 0b010011, 0b011001, 0b011100, 0b010101, 0b010110, 0b011010];
fn ean(t: &str) -> Vec<u8> {
    let d: Vec<usize> = t.bytes().map(|b| (b - b'0') as usize).collect();
    let (turned, d) = if d.len() == 13 { (FIRST[d[0]], &d[1..]) } else { (0, &d[..]) };
    let half = d.len() / 2;
    let mut o = vec![1, 1, 1];
    for (k, n) in d.iter().enumerate() {
        if k == half { o.extend([1; 5]) }
        let mut w = DIGITS[*n];
        if k < half && turned >> (half - 1 - k) & 1 == 1 { w.reverse() }
        o.extend(w);
    }
    o.extend([1, 1, 1]);
    o
}
/// Two digits go together: one in bars, the other in gaps. A wide one is 3 modules.
fn itf(t: &str) -> Vec<u8> {
    const WIDE: [u8; 10] = [0b00110, 0b10001, 0b01001, 0b11000, 0b00101, 0b10100, 0b01100, 0b00011, 0b10010, 0b01010];
    let mut o = vec![1; 4];
    for p in t.as_bytes().chunks(2) { for k in (0..5).rev() { for b in p { o.push(if WIDE[(b - b'0') as usize] >> k & 1 == 1 { 3 } else { 1 }) } } }
    o.extend([3, 1, 1]);
    o
}
fn code39(t: &str) -> R<Vec<u8>> {
    const SIGNS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*";
    // the wide ones of five bars and four gaps
    const WIDE: [u16; 44] = [0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064, 0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C, 0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016, 0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4, 0x0A8, 0x0A2, 0x08A, 0x02A, 0x094];
    let mut o = vec![];
    for c in format!("*{t}*").chars().enumerate() {
        let n = SIGNS.find(c.1).filter(|n| *n < 43 || c.0 == 0 || c.0 == t.chars().count() + 1).ok_or_else(|| format!("Code 39 не содержит знака «{}»: возможны цифры, большие латинские буквы и - . $ / + % пробел", c.1))?;
        o.extend((0..9).rev().map(|k| if WIDE[n] >> k & 1 == 1 { 3 } else { 1 }));
        o.push(1);
    }
    o.pop();
    Ok(o)
}
const CODE128: [&str; 107] = ["212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213", "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321",
    "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214", "112412", "122114",
    "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141", "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112"];
/// Numbers of the signs: the shortest way through the sets A, B and C. In a GS1 code each `GS` is the sign FNC1.
fn signs(t: &str, gs1: bool) -> R<Vec<usize>> {
    let b: Vec<u8> = t.chars().map(|c| if c.is_ascii() { Ok(c as u8) } else { Err(format!("Code 128 не содержит знака «{c}»: возможны только латинские буквы, цифры и знаки. Для других букв есть QR")) }).collect::<R<_>>()?;
    // how a sign at a place is written in a set: its number and how many characters it takes
    let one = |i: usize, set: usize| -> Option<(usize, usize)> {
        let c = b[i] as usize;
        if gs1 && c == 0x1D { return Some((102, 1)) }
        match set {
            0 if c < 96 => Some(((c + 64) % 96, 1)),
            1 if c >= 32 => Some((c - 32, 1)),
            2 => b.get(i..i + 2).filter(|p| p.iter().all(u8::is_ascii_digit)).map(|p| ((p[0] - b'0') as usize * 10 + (p[1] - b'0') as usize, 2)),
            _ => None,
        }
    };
    // how many signs the rest takes when its first one is in a set
    let mut best = vec![[0usize; 3]; b.len() + 1];
    const FAR: usize = usize::MAX / 4;
    let go = |best: &[[usize; 3]], i: usize, from: usize| (0..3).min_by_key(|s| best[i][*s] + (*s != from) as usize).unwrap_or(1);
    for i in (0..b.len()).rev() { for s in 0..3 { best[i][s] = one(i, s).map_or(FAR, |(_, n)| { let to = go(&best, i + n, s); 1 + best[i + n][to] + (to != s) as usize }) } }
    let mut set = (0..3).rev().min_by_key(|s| best[0][*s]).unwrap_or(1);
    let mut o = vec![103 + set];
    if gs1 { o.push(102) }
    let mut i = 0;
    while i < b.len() {
        let Some((n, k)) = one(i, set) else { return Err("Code 128: неверный текст".into()) };
        o.push(n);
        i += k;
        let to = go(&best, i, set);
        if to != set { o.push([101, 100, 99][to]); set = to }
    }
    o.push(o.iter().enumerate().map(|(k, n)| n * k.max(1)).sum::<usize>() % 103);
    o.push(106);
    Ok(o)
}
fn code128(t: &str, gs1: bool) -> R<Vec<u8>> { Ok(signs(t, gs1)?.iter().flat_map(|n| CODE128[*n].bytes().map(|b| b - b'0')).collect()) }

// ---- GS1
/// The parts of `(01)04601234567893(21)ABC`. `None`: the text is written without brackets.
fn parts(t: &str) -> Option<Vec<(&str, &str)>> {
    let head = |t: &str| -> Option<usize> { let n = t.strip_prefix('(')?.find(')')?; ((2..=4).contains(&n) && t[1..=n].bytes().all(|b| b.is_ascii_digit())).then_some(n) };
    head(t)?;
    let (mut o, mut t) = (vec![], t);
    while let Some(n) = head(t) {
        let end = t[1..].char_indices().map(|c| c.0 + 1).find(|k| head(&t[*k..]).is_some()).unwrap_or(t.len());
        o.push((&t[1..=n], &t[n + 2..end]));
        t = &t[end..];
    }
    Some(o)
}
/// Data as the bars have them: no brackets, `GS` after each part whose length may differ. A text without brackets is already so: this is how a scanner reads the code of marked goods.
fn gs1(t: &str) -> R<String> {
    let t = t.trim_end_matches(['\r', '\n']);
    let mut o = String::new();
    match parts(t) {
        Some(p) => for (k, (n, x)) in p.iter().enumerate() {
            // the standard gives these their lengths once and for ever
            let long = match n[..2].parse::<u8>().unwrap_or(99) { 0 => Some(18), 1..=3 => Some(14), 4 => Some(16), 11..=19 => Some(6), 20 => Some(2), 31..=36 => Some(6), 41 => Some(13), _ => None };
            if let Some(l) = long { if x.len() != l { return Err(format!("GS1: в ({n}) должно быть знаков: {l}, а не {}", x.len())) } }
            if x.is_empty() { return Err(format!("GS1: в ({n}) нет данных")) }
            if matches!(*n, "01" | "02") { checked(x, 14)?; }
            o += n;
            o += x;
            if long.is_none() && k + 1 < p.len() { o.push(GS) }
        },
        None => o += t.strip_prefix("]d2").or(t.strip_prefix("]C1")).unwrap_or(t).trim_start_matches([GS, '\u{E8}']),
    }
    match o.chars().find(|c| !(c.is_ascii_graphic() || *c == GS)) { Some(c) => Err(format!("GS1: знак «{}» не допускается", c.escape_default())), None if o.is_empty() => Err("Нет текста для штрихкода".into()), None => Ok(o) }
}
fn shown(t: &str) -> String { t.replace(GS, " ") }

// ---- the arithmetic of both flat codes
/// Check bytes of Reed and Solomon: a field of 256 by `poly`, roots from the power `first`.
fn check(data: &[u8], n: usize, poly: u32, first: u32) -> Vec<u8> {
    let mul = |a: u8, b: u8| (0..8).rev().fold(0u32, |z, k| { let z = z << 1; (if z & 256 != 0 { z ^ poly } else { z }) ^ if b >> k & 1 == 1 { a as u32 } else { 0 } }) as u8;
    let mut root = (0..first).fold(1, |r, _| mul(r, 2));
    let mut g = vec![0u8; n];
    g[n - 1] = 1;
    for _ in 0..n {
        for k in 0..n { g[k] = mul(g[k], root) ^ g.get(k + 1).copied().unwrap_or(0) }
        root = mul(root, 2);
    }
    let mut rest = vec![0u8; n];
    for b in data {
        let f = b ^ rest[0];
        rest.rotate_left(1);
        rest[n - 1] = 0;
        if f != 0 { for (r, g) in rest.iter_mut().zip(&g) { *r ^= mul(*g, f) } }
    }
    rest
}

// ---- QR, ISO/IEC 18004
/// Check bytes of a block and how many blocks there are, by levels and versions.
const EACH: [[u8; 40]; 4] = [
    [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28],
    [13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
];
const BLOCKS: [[u8; 40]; 4] = [
    [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25],
    [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49],
    [1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68],
    [1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81],
];
const ALNUM: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
/// Squares that carry data, with those left over.
fn squares(v: usize) -> usize {
    let mut n = (16 * v + 128) * v + 64;
    if v >= 2 { let a = v / 7 + 2; n -= (25 * a - 10) * a - 55; if v >= 7 { n -= 36 } }
    n
}
fn room(v: usize, l: Level) -> usize { squares(v) / 8 - EACH[l as usize][v - 1] as usize * BLOCKS[l as usize][v - 1] as usize }
struct Bits(Vec<bool>);
impl Bits {
    fn put(&mut self, v: usize, n: usize) { self.0.extend((0..n).rev().map(|k| v >> k & 1 == 1)) }
    fn bytes(&self) -> Vec<u8> { self.0.chunks(8).map(|c| c.iter().enumerate().fold(0, |b, (k, x)| b | (*x as u8) << (7 - k))).collect() }
}
/// Bits in the length of a part: digits, capital letters with signs, bytes.
fn count(v: usize) -> [usize; 3] { match v { 1..=9 => [10, 9, 8], 10..=26 => [12, 11, 16], _ => [14, 13, 16] } }
/// The way of each character that makes the whole the shortest. The costs are sixths of a bit.
fn ways(t: &[char], v: usize) -> Vec<usize> {
    const FAR: usize = usize::MAX / 4;
    let head = count(v).map(|n| (4 + n) * 6);
    let mut cost = head;
    let mut from = Vec::with_capacity(t.len());
    for c in t {
        let add = [if c.is_ascii_digit() { 20 } else { FAR }, if ALNUM.contains(*c) { 33 } else { FAR }, 48 * c.len_utf8()];
        let mut now = std::array::from_fn(|m| (cost[m] + add[m]).min(FAR));
        let mut way = [0, 1, 2];
        for to in 0..3 { for m in 0..3 { let x = now[m].div_ceil(6) * 6 + head[to]; if now[m] < FAR && x < now[to] { now[to] = x; way[to] = m } } }
        cost = now;
        from.push(way);
    }
    let mut m = (0..3).min_by_key(|m| cost[*m]).unwrap_or(2);
    let mut o: Vec<usize> = from.iter().rev().map(|w| { m = w[m]; m }).collect();
    o.reverse();
    o
}
fn pack(t: &[char], v: usize) -> Bits {
    // nothing in the code tells the letters are UTF-8: a reader guesses, and it needs the whole text for that
    let (w, n) = (if t.iter().all(char::is_ascii) { ways(t, v) } else { vec![2; t.len()] }, count(v));
    let mut b = Bits(vec![]);
    let mut at = 0;
    while at < t.len() {
        let m = w[at];
        let end = at + w[at..].iter().take_while(|x| **x == m).count();
        let part: String = t[at..end].iter().collect();
        b.put(1 << m, 4);
        b.put(part.len(), n[m]);
        match m {
            0 => for p in part.as_bytes().chunks(3) { b.put(p.iter().fold(0, |n, d| n * 10 + (d - b'0') as usize), 3 * p.len() + 1) },
            1 => for p in part.as_bytes().chunks(2) { let n = |c: u8| ALNUM.find(c as char).unwrap_or(0); if let [a, c] = p { b.put(n(*a) * 45 + n(*c), 11) } else { b.put(n(p[0]), 6) } },
            _ => for x in part.bytes() { b.put(x as usize, 8) },
        }
        at = end;
    }
    b
}
/// The smallest code that takes the text. Letters other than Latin go as UTF-8.
pub fn qr(t: &str, l: Level) -> R<Grid> {
    let t: Vec<char> = t.chars().collect();
    let mut found = None;
    for (from, to) in [(1, 9), (10, 26), (27, 40)] {
        if t.len() > 8000 { break }
        let b = pack(&t, from);
        if let Some(v) = (from..=to).find(|v| b.0.len() <= room(*v, l) * 8) { found = Some((v, b)); break }
    }
    let Some((v, mut b)) = found else { return Err("Текст слишком длинный для QR".into()) };
    let size = room(v, l);
    let left = (size * 8 - b.0.len()).min(4);
    b.put(0, left);
    b.put(0, b.0.len().wrapping_neg() % 8);
    let mut d = b.bytes();
    d.extend([0xEC, 0x11].into_iter().cycle().take(size - d.len()));
    Ok(placed(v, l, &blocks(v, l, &d)))
}
/// Data and check bytes, one of each block by turns.
fn blocks(v: usize, l: Level, d: &[u8]) -> Vec<u8> {
    let (n, each, all) = (BLOCKS[l as usize][v - 1] as usize, EACH[l as usize][v - 1] as usize, squares(v) / 8);
    // the first blocks are a byte shorter
    let (short, few) = (all / n - each, n - all % n);
    let mut at = 0;
    let parts: Vec<&[u8]> = (0..n).map(|k| { let m = short + (k >= few) as usize; at += m; &d[at - m..at] }).collect();
    let sums: Vec<Vec<u8>> = parts.iter().map(|p| check(p, each, 0x11D, 0)).collect();
    (0..=short).flat_map(|k| parts.iter().filter_map(move |p| p.get(k)).copied()).chain((0..each).flat_map(|k| sums.iter().map(move |s| s[k]))).collect()
}
fn placed(v: usize, l: Level, d: &[u8]) -> Grid {
    let n = 17 + 4 * v;
    let (mut g, mut own) = (Grid::new(n), Grid::new(n));
    let mut put = |g: &mut Grid, x: usize, y: usize, on: bool| { g.set(x, y, on); own.set(x, y, true) };
    for k in 0..n { put(&mut g, 6, k, k % 2 == 0); put(&mut g, k, 6, k % 2 == 0) }
    for (cx, cy) in [(3, 3), (n - 4, 3), (3, n - 4)] {
        for y in 0..9 { for x in 0..9 {
            let (px, py) = ((cx + x).wrapping_sub(4), (cy + y).wrapping_sub(4));
            if px < n && py < n { let r = x.abs_diff(4).max(y.abs_diff(4)); put(&mut g, px, py, r != 2 && r != 4) }
        } }
    }
    if v > 1 {
        let a = v / 7 + 2;
        let step = (v * 8 + a * 3 + 5) / (a * 4 - 4) * 2;
        let at: Vec<usize> = (0..a).map(|k| if k == 0 { 6 } else { n - 7 - (a - 1 - k) * step }).collect();
        for (i, cx) in at.iter().enumerate() { for (j, cy) in at.iter().enumerate() {
            if (i, j) == (0, 0) || (i, j) == (0, a - 1) || (i, j) == (a - 1, 0) { continue }
            for y in 0..5 { for x in 0..5 { put(&mut g, cx + x - 2, cy + y - 2, x.abs_diff(2).max(y.abs_diff(2)) != 1) } }
        } }
    }
    if v >= 7 {
        let rem = (0..12).fold(v, |r, _| r << 1 ^ (r >> 11) * 0x1F25);
        let bits = v << 12 | rem;
        for k in 0..18 { let (a, b, on) = (n - 11 + k % 3, k / 3, bits >> k & 1 == 1); put(&mut g, a, b, on); put(&mut g, b, a, on) }
    }
    let format = |g: &mut Grid, mask: usize, put: &mut dyn FnMut(&mut Grid, usize, usize, bool)| {
        let data = [1, 0, 3, 2][l as usize] << 3 | mask;
        let rem = (0..10).fold(data, |r, _| r << 1 ^ (r >> 9) * 0x537);
        let bits = (data << 10 | rem) ^ 0x5412;
        for k in 0..15 {
            let on = bits >> k & 1 == 1;
            let (x, y) = match k { 0..=5 => (8, k), 6 => (8, 7), 7 => (8, 8), 8 => (7, 8), _ => (14 - k, 8) };
            put(g, x, y, on);
            if k < 8 { put(g, n - 1 - k, 8, on) } else { put(g, 8, n - 15 + k, on) }
        }
        put(g, 8, n - 8, true);
    };
    format(&mut g, 0, &mut put);
    // two columns at a time, up and down from the right; the column of the marks is passed over
    let mut bits = d.iter().flat_map(|b| (0..8).rev().map(move |k| b >> k & 1 == 1));
    let mut right = n as isize - 1;
    let mut up = true;
    while right >= 1 {
        if right == 6 { right = 5 }
        for k in 0..n { for x in [right as usize, right as usize - 1] { let y = if up { n - 1 - k } else { k }; if !own.at(x, y) { g.set(x, y, bits.next().unwrap_or(false)) } } }
        up = !up;
        right -= 2;
    }
    let masked = |mask: usize| {
        let mut m = g.clone();
        for y in 0..n { for x in 0..n {
            let flip = match mask { 0 => (x + y) % 2 == 0, 1 => y % 2 == 0, 2 => x % 3 == 0, 3 => (x + y) % 3 == 0, 4 => (x / 3 + y / 2) % 2 == 0, 5 => x * y % 2 + x * y % 3 == 0, 6 => (x * y % 2 + x * y % 3) % 2 == 0, _ => ((x + y) % 2 + x * y % 3) % 2 == 0 };
            if flip && !own.at(x, y) { let on = m.at(x, y); m.set(x, y, !on) }
        } }
        format(&mut m, mask, &mut |g, x, y, on| g.set(x, y, on));
        m
    };
    (0..8).map(masked).min_by_key(ugly).unwrap_or(g)
}
/// How hard a code is to read by the rules of the standard: long runs, blocks, what looks like a corner, too much of one colour.
fn ugly(g: &Grid) -> usize {
    let n = g.side;
    let mut sum = 0;
    for turn in [false, true] { for a in 0..n {
        let line: Vec<bool> = (0..n).map(|b| if turn { g.at(a, b) } else { g.at(b, a) }).collect();
        let mut run = 1;
        for k in 1..=n { if k < n && line[k] == line[k - 1] { run += 1 } else { if run >= 5 { sum += run - 2 } run = 1 } }
        const EYE: [bool; 7] = [true, false, true, true, true, false, true];
        for k in 0..n - 6 { if line[k..k + 7] == EYE {
            // paper around the code is light, too
            let light = |from: isize| (from..from + 4).all(|p| p < 0 || p >= n as isize || !line[p as usize]);
            if light(k as isize - 4) || light(k as isize + 7) { sum += 40 }
        } }
    } }
    for y in 1..n { for x in 1..n { let c = g.at(x, y); if c == g.at(x - 1, y) && c == g.at(x, y - 1) && c == g.at(x - 1, y - 1) { sum += 3 } } }
    let dark = g.on.iter().filter(|x| **x).count();
    sum + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
}

// ---- Data Matrix ECC 200, ISO/IEC 16022
/// Side, regions in a row, bytes of data, check bytes, blocks.
const SIZES: [(usize, usize, usize, usize, usize); 24] = [(10, 1, 3, 5, 1), (12, 1, 5, 7, 1), (14, 1, 8, 10, 1), (16, 1, 12, 12, 1), (18, 1, 18, 14, 1), (20, 1, 22, 18, 1), (22, 1, 30, 20, 1), (24, 1, 36, 24, 1), (26, 1, 44, 28, 1), (32, 2, 62, 36, 1), (36, 2, 86, 42, 1), (40, 2, 114, 48, 1), (44, 2, 144, 56, 1), (48, 2, 174, 68, 1), (52, 2, 204, 84, 2),
    (64, 4, 280, 112, 2), (72, 4, 368, 144, 4), (80, 4, 456, 192, 4), (88, 4, 576, 224, 4), (96, 4, 696, 272, 4), (104, 4, 816, 336, 6), (120, 6, 1050, 408, 6), (132, 6, 1304, 496, 8), (144, 6, 1558, 620, 10)];
fn words(t: &str, gs1: bool) -> Vec<u8> {
    let b = t.as_bytes();
    let mut o = if gs1 { vec![232] } else { vec![] };
    if t.is_ascii() {
        let mut k = 0;
        while k < b.len() { match b.get(k..k + 2) { Some([x @ b'0'..=b'9', y @ b'0'..=b'9']) => { o.push(130 + (x - b'0') * 10 + (y - b'0')); k += 2 } _ => { o.push(b[k] + 1); k += 1 } } }
        return o
    }
    // the code says that its bytes are UTF-8
    o.extend([241, 27, 231]);
    let long = if b.len() < 250 { vec![b.len() as u8] } else { vec![(b.len() / 250 + 249) as u8, (b.len() % 250) as u8] };
    for x in long.iter().chain(b) { o.push(x.wrapping_add((149 * (o.len() + 1) % 255 + 1) as u8)) }
    o
}
/// The smallest square that takes the text.
pub fn matrix(t: &str, gs1_code: bool) -> R<Grid> {
    let text = if gs1_code { gs1(t)? } else { t.to_string() };
    let mut d = if text.len() > 3200 { vec![0; 3200] } else { words(&text, gs1_code) };
    let &(side, regions, size, sums, blocks) = SIZES.iter().find(|s| s.2 >= d.len()).ok_or("Текст слишком длинный для Data Matrix")?;
    if d.len() < size { d.push(129) }
    while d.len() < size { let v = 129 + 149 * (d.len() + 1) % 253 + 1; d.push(if v > 254 { v - 254 } else { v } as u8) }
    // bytes go to the blocks by turns, and so do the check bytes after them
    d.resize(size + sums, 0);
    for k in 0..blocks {
        let part: Vec<u8> = d[..size].iter().skip(k).step_by(blocks).copied().collect();
        for (at, b) in (size..size + sums).filter(|at| at % blocks == k).zip(check(&part, sums / blocks, 0x12D, 1)) { d[at] = b }
    }
    let inner = side - 2 * regions;
    let map = spread(inner);
    let (one, mut g) = (side / regions, Grid::new(side));
    for y in 0..side { for x in 0..side {
        let (rx, ry) = (x % one, y % one);
        g.set(x, y, if rx == 0 || ry == one - 1 { true } else if ry == 0 { rx % 2 == 0 } else if rx == one - 1 { ry % 2 == 1 } else {
            match map[(y - 2 * (y / one) - 1) * inner + x - 2 * (x / one) - 1] { (0, on) => on == 1, (c, bit) => d[c - 1] >> (8 - bit) & 1 == 1 }
        });
    } }
    Ok(g)
}
/// Which bit of which byte stands on each square, as annex F of the standard puts them: bytes from 1, bits from the highest one. Byte 0: the square is always dark or light.
fn spread(n: usize) -> Vec<(usize, u8)> {
    let mut m = vec![(0, 0); n * n];
    let s = n as isize;
    fn set(m: &mut [(usize, u8)], s: isize, mut r: isize, mut c: isize, byte: usize, bit: u8) {
        if r < 0 { r += s; c += 4 - (s + 4) % 8 }
        if c < 0 { c += s; r += 4 - (s + 4) % 8 }
        m[(r * s + c) as usize] = (byte, bit);
    }
    let shape = |m: &mut [(usize, u8)], byte: usize, at: [(isize, isize); 8]| for (k, (r, c)) in at.into_iter().enumerate() { set(m, s, r, c, byte, k as u8 + 1) };
    let free = |m: &[(usize, u8)], r: isize, c: isize| m[(r * s + c) as usize].0 == 0;
    let leg = |r: isize, c: isize| [(r - 2, c - 2), (r - 2, c - 1), (r - 1, c - 2), (r - 1, c - 1), (r - 1, c), (r, c - 2), (r, c - 1), (r, c)];
    let (mut byte, mut r, mut c) = (1, 4, 0);
    loop {
        let corner = match (r, c) {
            (x, 0) if x == s => Some([(s - 1, 0), (s - 1, 1), (s - 1, 2), (0, s - 2), (0, s - 1), (1, s - 1), (2, s - 1), (3, s - 1)]),
            (x, 0) if x == s - 2 && s % 8 == 4 => Some([(s - 3, 0), (s - 2, 0), (s - 1, 0), (0, s - 2), (0, s - 1), (1, s - 1), (2, s - 1), (3, s - 1)]),
            (x, 0) if x == s - 2 && s % 4 != 0 => Some([(s - 3, 0), (s - 2, 0), (s - 1, 0), (0, s - 4), (0, s - 3), (0, s - 2), (0, s - 1), (1, s - 1)]),
            (x, 2) if x == s + 4 && s % 8 == 0 => Some([(s - 1, 0), (s - 1, s - 1), (0, s - 3), (0, s - 2), (0, s - 1), (1, s - 3), (1, s - 2), (1, s - 1)]),
            _ => None,
        };
        if let Some(at) = corner { shape(&mut m, byte, at); byte += 1 }
        while { if r < s && c >= 0 && free(&m, r, c) { shape(&mut m, byte, leg(r, c)); byte += 1 } r -= 2; c += 2; r >= 0 && c < s } {}
        r += 1;
        c += 3;
        while { if r >= 0 && c < s && free(&m, r, c) { shape(&mut m, byte, leg(r, c)); byte += 1 } r += 2; c -= 2; r < s && c >= 0 } {}
        r += 3;
        c += 1;
        if r >= s && c >= s { break }
    }
    if free(&m, s - 1, s - 1) { m[n * n - 1] = (0, 1); m[n * n - n - 2] = (0, 1) }
    m
}

impl Interp {
    /// What `НарисоватьШтрихкод` is given: the kind, the text, a structure `Модуль`, `Высота`, `Подпись`, `Поля`, `Коррекция`.
    pub(crate) fn barcode(&self, a: &[Value]) -> Res<Code> {
        let mut c = Code::new(Kind::of(&self.text(need(a, 0)?)?)?, &self.text(need(a, 1)?)?);
        let more = given(a, 2).filter(|v| !matches!(v, Value::Undefined));
        let Some(v) = more else { return Ok(c) };
        let fields = match v { Value::Obj(o) => match &**o { Obj::Struct(s) => s, Obj::Fixed(o) if matches!(&**o, Obj::Struct(_)) => match &**o { Obj::Struct(s) => s, _ => unreachable!("a structure") }, _ => return Err("Параметры штрихкода: нужна структура".into()) }, _ => return Err("Параметры штрихкода: нужна структура".into()) };
        for f in fields.borrow().iter() {
            match &*f.low {
                "модуль" | "module" => c.module = idx(&f.value)?.clamp(1, 100), "высота" | "height" => c.high = idx(&f.value)?.clamp(1, 1000),
                "подпись" | "caption" => c.words = truth(&f.value)?, "поля" | "margins" => c.edge = truth(&f.value)?,
                "коррекция" | "correction" => c.level = level(&self.text(&f.value)?).ok_or("Коррекция QR: L, M, Q или H")?,
                _ => return Err(format!("Параметр штрихкода «{}» неизвестен. Есть: Модуль, Высота, Подпись, Поля, Коррекция", f.name).into()),
            }
        }
        Ok(c)
    }
    pub(crate) fn barcode_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        if !matches!(low, "нарисоватьштрихкод" | "drawbarcode") { return None }
        Some((|| Ok(Value::obj(Obj::Picture(Some(Rc::new(crate::picture::Image::new(self.barcode(a)?.png()?)?))))))())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `REGISTR_BARS=folder cargo test --lib -- --ignored independent`: draws the lines of `list.txt` (kind, level, pixels, the text in Base64) as `0.png`, `1.png`… for a reader that is not ours.
    #[test]
    #[ignore = "a list of texts is needed"]
    fn pictures_for_an_independent_reader() {
        let dir = std::path::PathBuf::from(std::env::var("REGISTR_BARS").unwrap());
        for (n, l) in std::fs::read_to_string(dir.join("list.txt")).unwrap().lines().enumerate() {
            let p: Vec<&str> = l.split('\t').collect();
            let mut c = Code::new(Kind::of(p[0]).unwrap(), &String::from_utf8(crate::picture::unbase64(p[3]).unwrap()).unwrap());
            (c.level, c.module) = (level(p[1]).unwrap(), p[2].parse().unwrap());
            std::fs::write(dir.join(format!("{n}.png")), c.png().unwrap_or_else(|x| panic!("{l}: {x}"))).unwrap();
        }
    }
    fn stripes(k: Kind, t: &str) -> String {
        let mut c = Code::new(k, t);
        (c.edge, c.words) = (false, false);
        let d = c.draw().unwrap();
        (0..d.wide as usize).map(|x| if d.boxes.iter().any(|b| (b[0] as usize..(b[0] + b[2]) as usize).contains(&x)) { '1' } else { '0' }).collect()
    }
    fn why(k: Kind, t: &str) -> String { Code::new(k, t).draw().unwrap_err() }

    #[test]
    fn the_example_of_the_standard_of_qr() {
        // ISO/IEC 18004, annex I: «01234567», version 1, level M
        let b = pack(&"01234567".chars().collect::<Vec<_>>(), 1).bytes();
        assert_eq!(b, [0x10, 0x20, 0x0C, 0x56, 0x61, 0x80]);
        let mut d = b;
        d.extend([0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11]);
        assert_eq!(check(&d, 10, 0x11D, 0), [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55]);
        let g = qr("01234567", Level::M).unwrap();
        let rows: Vec<u32> = g.on.chunks(g.side).map(|r| r.iter().fold(0, |n, x| n << 1 | *x as u32)).collect();
        assert_eq!(rows, [0x1fcb7f, 0x104f41, 0x17505d, 0x17585d, 0x17575d, 0x105141, 0x1fd57f, 0x1300, 0x17c97c, 0x2b52c, 0x46a9f, 0x1083c, 0x3f290, 0x17cc, 0x1fcd60, 0x1057c5, 0x17512c, 0x175920, 0x175694, 0x104036, 0x1fde94]);
    }
    #[test]
    fn the_example_of_the_standard_of_data_matrix() {
        // ISO/IEC 16022, annex O: «123456»
        assert_eq!((words("123456", false), check(&[142, 164, 186], 5, 0x12D, 1)), (vec![142, 164, 186], vec![114, 25, 5, 88, 102]));
        let g = matrix("123456", false).unwrap();
        let rows: Vec<String> = g.on.chunks(g.side).map(|r| r.iter().map(|x| if *x { '#' } else { '.' }).collect()).collect();
        assert_eq!(rows, ["#.#.#.#.#.", "##..#.##.#", "##.....#..", "##...###.#", "##....#...", "#.....####", "###.##....", "####.##..#", "#..###.#..", "##########"]);
    }
    #[test]
    fn bars_are_those_everybody_knows() {
        assert_eq!(stripes(Kind::Ean13, "590123412345"), "10100010110100111011001100100110111101001110101010110011011011001000010101110010011101000100101");
        assert_eq!(stripes(Kind::Ean8, "96385074"), "1010001011010111101111010110111010101001110111001010001001011100101");
        assert_eq!(stripes(Kind::Code128, "PJJ123C"), "1101001000011101110110101101110001011011100010011100110110011100101100101110010001000110111010001101100011101011");
    }
    #[test]
    fn code_128_takes_the_shortest_way() {
        // digits by twos, a letter between them, control characters, FNC1 in front of a GS1 code
        assert_eq!(signs("123456", false).unwrap()[..4], [105, 12, 34, 56]);
        assert_eq!(signs("A1234", false).unwrap()[..5], [104, 33, 99, 12, 34]);
        assert_eq!(signs("\tA", false).unwrap()[..3], [103, 73, 33]);
        assert_eq!(signs("0112", true).unwrap()[..4], [105, 102, 1, 12]);
        // a sign that has no set of its own costs one switch
        assert_eq!(signs("ab\u{1D}12", true).unwrap()[..7], [104, 102, 65, 66, 102, 17, 18]);
    }
    #[test]
    fn a_gs1_text_has_its_parts() {
        let s = '\u{1D}';
        assert_eq!(gs1("(01)04601234567893(21)ab(c)(91)EE").unwrap(), format!("010460123456789321ab(c){s}91EE"));
        assert_eq!(gs1("(10)A1(11)261225(3103)001250").unwrap(), format!("10A1{s}112612253103001250"));
        // as a scanner gives it
        assert_eq!(gs1(&format!("]d2010460123456789321x{s}93abcd\r\n")).unwrap(), format!("010460123456789321x{s}93abcd"));
        assert_eq!(words("0112", true), [232, 131, 142]);
        assert!(gs1("(01)123").unwrap_err().contains("14") && gs1("(01)04601234567890").unwrap_err().contains("цифра должна быть 3") && gs1("(21)Ж").is_err() && gs1("(21)").is_err());
    }
    #[test]
    fn what_is_wrong_is_said() {
        assert!(why(Kind::Ean13, "5901234123450").contains("должна быть 7") && why(Kind::Ean8, "12").contains("7 или 8 цифр") && why(Kind::Itf14, "1540014128876Х").contains("14 цифр"));
        assert!(why(Kind::Code128, "Чай").contains("«Ч»") && why(Kind::Code39, "abc").contains("«a»") && why(Kind::Code39, "A*B").contains("«*»") && why(Kind::Qr, "").contains("Нет текста"));
        assert!(why(Kind::Qr, &"ж".repeat(1200)).contains("длинный") && why(Kind::Matrix, &"x".repeat(1559)).contains("длинный"));
        assert!(Kind::of("Код").unwrap_err().contains("GS1DataMatrix"));
        assert_eq!(["ean-13", "QR-код", "gs1 128", "Code_39"].map(|t| Kind::of(t).unwrap()), [Kind::Ean13, Kind::Qr, Kind::Gs1128, Kind::Code39]);
    }
    #[test]
    fn a_picture_remembers_what_it_is_made_of() {
        let mut c = Code::new(Kind::Qr, "две\nстроки");
        (c.level, c.module) = (Level::H, 3);
        let i = crate::picture::Image::new(c.png().unwrap()).unwrap();
        let d = c.draw().unwrap();
        assert_eq!((i.width as f32, i.height as f32, i.bars()), (d.wide * 3.0, d.high * 3.0, Some(&d)));
        // the pixels are the same code, black and white only
        let g = qr(&c.text, Level::H).unwrap();
        let px = i.rgba().unwrap();
        for y in 0..i.height as usize { for x in 0..i.width as usize {
            let (a, b) = ((x / 3).wrapping_sub(4), (y / 3).wrapping_sub(4));
            assert_eq!(px[(y * i.width as usize + x) * 4], if a < g.side && b < g.side && g.at(a, b) { 0 } else { 255 }, "{x} {y}");
        } }
        let other = crate::picture::to_png(1, 1, &[1, 2, 3]);
        assert!(crate::picture::Image::new(other).unwrap().bars().is_none());
    }
}
