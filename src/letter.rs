//! A letter as it comes over the net (RFC 5322, 2045–2047, 2231), taken apart: fields of the head, texts, attachments, letters inside of it.
//! It is written by strangers, so nothing here fails: what cannot be understood stays as it is and the letter is marked `broken`. Parts, their depth and heads have limits.
use crate::files::{decode, Code};
use crate::http::{token, unpercent};
use crate::value;
use std::rc::Rc;

/// Bytes of one head, fields in it, parts of one letter with all that is inside, parts in parts, letters in letters (each keeps its own bytes).
const HEAD: usize = 1 << 20;
const FIELDS: usize = 5000;
const PARTS: usize = 2000;
const DEEP: usize = 30;
const LETTERS: usize = 5;
/// Longer than any honest `=?…?=`, though RFC 2047 allows but 75.
const WORD: usize = 1000;

#[derive(Default)]
pub struct Letter { pub raw: Rc<Vec<u8>>, /** As it came, lines end with one sign. */ pub head: String, pub fields: Vec<(String, String)>, pub code: String, pub texts: Vec<Text>, pub files: Vec<File>, pub broken: bool }
/// `kind`: `plain`, `html`, `richtext`.
pub struct Text { pub kind: String, pub code: String, pub text: String, pub data: Vec<u8> }
pub struct File { pub name: String, pub cid: String, pub kind: String, pub code: String, pub data: Inner }
pub enum Inner { Bytes(Vec<u8>), Letter(Box<Letter>) }

const KOI: &str = "─│┌┐└┘├┤┬┴┼▀▄█▌▐░▒▓⌠■∙√≈≤≥\u{a0}⌡°²·÷═║╒ё╓╔╕╖╗╘╙╚╛╜╝╞╟╠╡Ё╢╣╤╥╦╧╨╩╪╫╬©юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";
const LATIN: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
/// Bytes in a charset by its name on the net. A name that is not known or is not true: UTF-8 if the bytes are, else windows-1251. No zeros: a base would not take them.
pub fn read(b: &[u8], charset: &str) -> String {
    let guess = || match std::str::from_utf8(b) { Ok(t) => t.trim_start_matches('\u{feff}').to_string(), Err(_) => decode(b, Code::Ansi) };
    let by = |f: &dyn Fn(u8) -> char| b.iter().map(|c| if *c < 0x80 { *c as char } else { f(*c) }).collect::<String>();
    let n: String = charset.split('*').next().unwrap_or("").trim().to_ascii_lowercase().replace(['-', '_', ' '], "");
    let t = match &*n {
        "utf8" => decode(b, Code::Utf8),
        "windows1251" | "cp1251" | "xcp1251" | "win1251" => decode(b, Code::Ansi), "cp866" | "ibm866" | "866" => decode(b, Code::Oem),
        "koi8r" | "koi8u" | "koi8ru" | "koi8" => {
            let p: Vec<char> = KOI.chars().collect();
            by(&|c| match (c, n != "koi8r") { (0xA4, true) => 'є', (0xA6, true) => 'і', (0xA7, true) => 'ї', (0xAD, true) => 'ґ', (0xB4, true) => 'Є', (0xB6, true) => 'І', (0xB7, true) => 'Ї', (0xBD, true) => 'Ґ', _ => p[c as usize - 0x80] })
        }
        "iso88595" => by(&|c| match c { 0x80..=0xA0 | 0xAD => c as char, 0xF0 => '№', 0xFD => '§', _ => char::from_u32(0x360 + c as u32).unwrap_or('?') }),
        "iso88591" | "latin1" | "windows1252" | "cp1252" | "iso885915" => { let p: Vec<char> = LATIN.chars().collect(); by(&|c| if c < 0xA0 { p[c as usize - 0x80] } else { c as char }) }
        "utf16" | "utf16le" => decode(b, Code::Utf16),
        "utf16be" if !b.starts_with(b"\xFF\xFE") => String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => guess(),
    };
    if t.contains('\0') { t.replace('\0', "") } else { t }
}
/// Base64 as it comes: strange signs are passed over, pieces with ends of their own are put together. True: nothing strange was there.
pub(crate) fn base64(b: &[u8]) -> (Vec<u8>, bool) {
    let (mut o, mut n, mut bits, mut clean) = (Vec::with_capacity(b.len() / 4 * 3), 0u32, 0, true);
    for c in b {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' => { (n, bits) = (0, 0); continue } b' ' | b'\n' | b'\r' | b'\t' => continue, _ => { clean = false; continue } };
        n = n << 6 | v as u32; bits += 6;
        if bits >= 8 { bits -= 8; o.push((n >> bits) as u8); n &= (1 << bits) - 1 }
    }
    (o, clean && bits < 6)
}
fn quoted(b: &[u8], word: bool) -> Vec<u8> {
    let digit = |i: usize| b.get(i).and_then(|c| (*c as char).to_digit(16)).map(|d| d as u8);
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        match (b[i], digit(i + 1), digit(i + 2)) {
            (b'=', Some(x), Some(y)) => { o.push(x << 4 | y); i += 3 }
            (b'=', ..) if !word => {
                // a line that goes on; spaces after the sign are the work of the road
                let mut k = i + 1;
                while k < b.len() && matches!(b[k], b' ' | b'\t') && k - i < 80 { k += 1 }
                if b[k..].starts_with(b"\r\n") { i = k + 2 } else if b.get(k) == Some(&b'\n') { i = k + 1 } else if k >= b.len() { i = k } else { o.push(b'='); i += 1 }
            }
            (b'_', ..) if word => { o.push(b' '); i += 1 }
            (c, ..) => { o.push(c); i += 1 }
        }
    }
    o
}
/// `=?charset?B|Q?…?=` at the start: charset, bytes, how long it is.
fn word_at(t: &str) -> Option<(&str, Vec<u8>, usize)> {
    let mut end = t.len().min(WORD);
    while !t.is_char_boundary(end) { end -= 1 }
    let r = t[..end].strip_prefix("=?")?;
    let (set, r) = r.split_once('?')?;
    if set.is_empty() || set.len() > 60 || !token(set) { return None }
    let (how, r) = r.split_once('?')?;
    let (x, _) = r.split_once("?=")?;
    let b = match how { "B" | "b" => base64(x.as_bytes()).0, "Q" | "q" => quoted(x.as_bytes(), true), _ => return None };
    Some((set, b, set.len() + how.len() + x.len() + 6))
}
/// The text of a field with its words of RFC 2047 read. A letter that is cut between two words becomes whole again.
pub fn words(t: &str) -> String {
    let (mut o, mut r) = (String::new(), t);
    let mut held: Option<(&str, Vec<u8>)> = None;
    fn put(o: &mut String, h: &mut Option<(&str, Vec<u8>)>) { if let Some((s, b)) = h.take() { o.extend(read(&b, s).chars().map(|c| if c.is_control() { ' ' } else { c })) } }
    while let Some(k) = r.find("=?") {
        let Some((set, b, n)) = word_at(&r[k..]) else { put(&mut o, &mut held); o += &r[..k + 2]; r = &r[k + 2..]; continue };
        // blanks between words are not of the text
        if held.is_none() || !r[..k].trim().is_empty() { put(&mut o, &mut held); o += &r[..k] }
        match &mut held { Some((s, all)) if s.eq_ignore_ascii_case(set) => all.extend(b), h => { put(&mut o, h); *h = Some((set, b)) } }
        r = &r[k + n..];
    }
    put(&mut o, &mut held);
    o + r
}
/// `value; name=…; name*0*=…` with names in lower case. The parameters are as they were, a name in pieces is put together and read.
pub fn params(v: &str) -> (String, Vec<(String, String)>) {
    let mut all: Vec<String> = vec![];
    let (mut p, mut q, mut esc) = (String::new(), false, false);
    for c in v.chars() {
        if esc { p.push(c); esc = false; continue }
        match c { '\\' if q => { p.push(c); esc = true } '"' => { q = !q; p.push(c) } ';' if !q => all.push(std::mem::take(&mut p)), c => p.push(c) }
    }
    all.push(p);
    let mut all = all.into_iter();
    let first = all.next().unwrap_or_default().trim().to_string();
    let (mut out, mut cut): (Vec<(String, String)>, Vec<(String, usize, bool, String)>) = (vec![], vec![]);
    for p in all.take(200) {
        let Some((n, v)) = p.split_once('=') else { continue };
        let (n, v) = (n.trim().to_ascii_lowercase(), v.trim());
        let v = match v.strip_prefix('"') { Some(v) => { let v = v.strip_suffix('"').unwrap_or(v); let (mut o, mut esc) = (String::new(), false); for c in v.chars() { if c == '\\' && !esc { esc = true } else { o.push(c); esc = false } } o } None => v.to_string() };
        match n.split_once('*') {
            None => out.push((n, v)),
            Some((n, "")) => cut.push((n.into(), 0, true, v)),
            Some((n, k)) => { let (k, star) = k.strip_suffix('*').map_or((k, false), |k| (k, true)); if let Ok(k) = k.parse() { cut.push((n.into(), k, star, v)) } }
        }
    }
    cut.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let mut k = 0;
    while k < cut.len() {
        let (n, from) = (cut[k].0.clone(), k);
        while k < cut.len() && cut[k].0 == n { k += 1 }
        let (mut set, mut b) = (String::new(), vec![]);
        for (i, (_, _, star, v)) in cut[from..k].iter().enumerate() {
            let mut v = &**v;
            if i == 0 && *star { let mut s = v.splitn(3, '\''); if let (Some(x), Some(_), Some(r)) = (s.next(), s.next(), s.next()) { set = x.into(); v = r } }
            if *star { b.extend(unpercent(v, false)) } else { b.extend(v.as_bytes()) }
        }
        // a new form of a name goes before the old one
        out.insert(0, (n, read(&b, &set)));
    }
    (first, out)
}
fn param(p: &[(String, String)], n: &str) -> Option<String> { p.iter().find(|x| x.0 == n).map(|x| words(&x.1)) }
/// The name of a file without folders: it may be written to a disk as it is.
fn file_name(t: &str) -> String {
    let t: String = t.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|c| !c.is_control()).take(250).collect();
    let t = t.trim();
    if t.chars().all(|c| c == '.') { String::new() } else { t.into() }
}
/// Addresses of a field with names for people: `Имя <a@b>, "Фамилия, Имя" <c@d>, группа: e@f;`.
pub fn addresses(t: &str) -> Vec<(String, String)> {
    let (mut out, mut name, mut at, mut note) = (vec![], String::new(), String::new(), String::new());
    let (mut q, mut esc, mut angle, mut deep) = (false, false, false, 0usize);
    let mut end = |name: &mut String, at: &mut String, note: &mut String| {
        let (n, a, c) = (std::mem::take(name), std::mem::take(at), std::mem::take(note));
        let (n, a) = if a.trim().is_empty() { (c, n) } else { (if n.trim().is_empty() { c } else { n }, a) };
        let line = |t: &str| words(t).split_whitespace().collect::<Vec<_>>().join(" ");
        let a: String = line(&a).chars().filter(|c| !c.is_whitespace()).collect();
        if !a.is_empty() && out.len() < 5000 { out.push((a, line(&n))) }
    };
    for c in t.chars() {
        if esc { esc = false; if deep > 0 { note.push(c) } else if angle { at.push(c) } else { name.push(c) } continue }
        match c {
            '\\' if q || deep > 0 => esc = true,
            '"' if deep == 0 => q = !q,
            c if q => if angle { at.push(c) } else { name.push(c) },
            '(' => { if deep > 0 { note.push(c) } deep += 1 }
            ')' if deep > 0 => { deep -= 1; if deep > 0 { note.push(c) } }
            c if deep > 0 => note.push(c),
            '<' => { angle = true; at.clear() } '>' => angle = false,
            ',' | ';' => { angle = false; end(&mut name, &mut at, &mut note) }
            ':' if !angle => name.clear(),
            c => if angle { at.push(c) } else { name.push(c) },
        }
    }
    end(&mut name, &mut at, &mut note);
    out
}
/// `Tue, 1 Jul 2003 10:52:37 +0200`: the clock of the sender and how far it is from the universal one, in seconds.
pub fn date(t: &str) -> Option<(i64, i64)> {
    let t = t.split('(').next()?.replace(['-', ','], " -").replace(" - ", " ");
    // `17-Jul-1996` of IMAP and `Tue,` leave a sign that is not of a number
    let mut w = t.split_whitespace().skip_while(|w| !w.trim_start_matches('-').starts_with(|c: char| c.is_ascii_digit()));
    let d: i64 = w.next()?.trim_start_matches('-').parse().ok()?;
    let m = w.next()?.trim_start_matches('-').get(..3)?.to_ascii_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| *x == m)? as i64 + 1;
    let y: i64 = w.next()?.trim_start_matches('-').parse().ok()?;
    let y = match y { 0..=49 => y + 2000, 50..=999 => y + 1900, _ => y };
    if !(1900..=9999).contains(&y) || d < 1 || d > value::days_in_month(y, m) { return None }
    let mut c = w.next()?.split(':').map(|x| x.parse::<i64>().ok());
    let (h, mi, s) = (c.next()??, c.next()??, c.next().unwrap_or(Some(0))?);
    if !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..=60).contains(&s) { return None }
    let z = w.next().unwrap_or("");
    let off = match z.as_bytes() {
        [sign @ (b'+' | b'-'), n @ ..] if n.len() == 4 && n.iter().all(u8::is_ascii_digit) => { let n: i64 = z[1..].parse().ok()?; let o = (n / 100 * 60 + n % 100) * 60; if *sign == b'-' { -o } else { o } }
        _ => (match &*z.to_ascii_uppercase() { "EDT" => -4, "EST" | "CDT" => -5, "CST" | "MDT" => -6, "MST" | "PDT" => -7, "PST" => -8, "MSK" => 3, _ => 0 }) * 3600,
    };
    if off.abs() > 14 * 3600 { return None }
    Some((value::make_date(y, m, d, h, mi, s.min(59)), off))
}

/// The head and what is after the empty line; without one all of it is the head.
fn split(b: &[u8]) -> (&[u8], &[u8]) {
    let mut at = 0;
    while at < b.len() {
        let n = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |k| at + k + 1);
        if matches!(&b[at..n], b"\n" | b"\r\n") { return (&b[..at], &b[n..]) }
        at = n;
    }
    (b, &[])
}
/// Fields with long ones put together, not read yet. False: something there is no field.
fn fields(t: &str) -> (Vec<(String, String)>, bool) {
    let (mut out, mut good): (Vec<(String, String)>, bool) = (vec![], true);
    for (k, l) in t.split('\n').enumerate() {
        let l = l.trim_end_matches('\r');
        if l.starts_with([' ', '\t']) { match out.last_mut() { Some(f) => { f.1 += " "; f.1 += l.trim_start() } None => good = false } continue }
        if l.is_empty() || k == 0 && l.starts_with("From ") { continue }
        match l.split_once(':') { Some((n, v)) if token(n.trim_end()) => { if out.len() >= FIELDS { return (out, false) } out.push((n.trim_end().into(), v.trim().into())) } _ => good = false }
    }
    (out, good)
}
fn field<'a>(f: &'a [(String, String)], n: &str) -> &'a str { f.iter().find(|x| x.0.eq_ignore_ascii_case(n)).map_or("", |x| &x.1) }
/// One field of a head by its name, read; `None`: there is no such.
pub fn field_of(head: &str, name: &str) -> Option<String> { fields(head).0.into_iter().find(|x| x.0.eq_ignore_ascii_case(name)).map(|x| words(&x.1)) }
/// The bytes of a head as a text, and its fields.
fn head_of(b: &[u8]) -> (String, Vec<(String, String)>, bool) {
    let cut = &b[..b.len().min(HEAD)];
    let t = read(cut, "").replace("\r\n", "\n");
    let (f, good) = fields(&t);
    (t, f, good && cut.len() == b.len())
}

struct Walk { parts: usize }
impl Letter {
    pub fn new(b: Vec<u8>) -> Letter { Walk { parts: 0 }.letter(b, 0, 0) }
    pub fn get(&self, n: &str) -> &str { field(&self.fields, n) }
}
impl Walk {
    fn letter(&mut self, raw: Vec<u8>, deep: usize, inside: usize) -> Letter {
        let raw = Rc::new(raw);
        let (h, body) = split(&raw);
        let (head, f, good) = head_of(h);
        let mut l = Letter { head, broken: !good, ..Default::default() };
        // bytes of something else are no letter
        if !["from", "date", "subject", "to", "message-id", "received", "mime-version", "content-type"].iter().any(|n| f.iter().any(|x| x.0.eq_ignore_ascii_case(n))) { l.broken = true }
        self.part(&mut l, &f, body, "text/plain", deep, inside);
        l.code = l.texts.first().map(|t| t.code.clone()).unwrap_or_default();
        l.fields = f;
        l.raw = raw.clone();
        l
    }
    fn part(&mut self, l: &mut Letter, f: &[(String, String)], body: &[u8], usual: &str, deep: usize, inside: usize) {
        self.parts += 1;
        if self.parts > PARTS { l.broken = true; return }
        let (kind, p) = params(field(f, "content-type"));
        let kind = kind.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let kind = if kind.split_once('/').is_some_and(|(a, b)| token(a) && token(b)) { kind } else { usual.to_string() };
        if let Some(sort) = kind.strip_prefix("multipart/") {
            match param(&p, "boundary").filter(|b| !b.trim().is_empty() && b.len() <= 200) {
                Some(b) if deep < DEEP => {
                    let (parts, whole) = cut(body, b.trim_end().as_bytes());
                    if !whole { l.broken = true }
                    for x in parts {
                        if self.parts > PARTS { l.broken = true; break }
                        // a part may have no head: then it begins with an empty line
                        let (h, body) = split(x);
                        let (_, f, good) = head_of(h);
                        if !good { l.broken = true }
                        self.part(l, &f, body, if sort == "digest" { "message/rfc822" } else { "text/plain" }, deep + 1, inside);
                    }
                    return
                }
                _ => { l.broken = true; if deep >= DEEP { l.files.push(File { name: String::new(), cid: String::new(), kind, code: String::new(), data: Inner::Bytes(body.to_vec()) }); return } }
            }
        }
        let data = match &*field(f, "content-transfer-encoding").trim().to_ascii_lowercase() {
            "base64" => { let (b, clean) = base64(body); if !clean { l.broken = true } b }
            "quoted-printable" => quoted(body, false),
            _ => body.to_vec(),
        };
        let (place, dp) = params(field(f, "content-disposition"));
        let name = file_name(&param(&dp, "filename").or_else(|| param(&p, "name")).unwrap_or_default());
        let code = param(&p, "charset").map(|c| c.trim().chars().filter(|c| c.is_ascii_graphic()).take(60).collect::<String>()).unwrap_or_default();
        let beside = place.eq_ignore_ascii_case("attachment") || !name.is_empty();
        let sort = match &*kind { _ if beside => None, "text/plain" => Some("plain"), "text/html" => Some("html"), "text/richtext" | "text/enriched" | "text/rtf" => Some("richtext"), k if k.starts_with("multipart/") => Some("plain"), _ => None };
        if let Some(sort) = sort { let text = read(&data, &code).replace("\r\n", "\n"); l.texts.push(Text { kind: sort.into(), code, text, data }); return }
        let cid = words(field(f, "content-id")).trim().trim_matches(['<', '>']).to_string();
        let data = if kind == "message/rfc822" && inside < LETTERS && deep < DEEP { Inner::Letter(Box::new(self.letter(data, deep + 1, inside + 1))) } else { Inner::Bytes(data) };
        l.files.push(File { name, cid, kind, code, data });
    }
}
/// What lies between lines `--boundary`. False: the last line is not there.
fn cut<'a>(b: &'a [u8], by: &[u8]) -> (Vec<&'a [u8]>, bool) {
    let (mut out, mut from, mut at) = (vec![], None, 0);
    while at < b.len() {
        let n = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |k| at + k + 1);
        if let Some(r) = b[at..n].strip_prefix(b"--").and_then(|l| l.strip_prefix(by)) {
            let r = r.trim_ascii_end();
            if r.is_empty() || r == b"--" {
                // the end of the line before belongs to the boundary
                if let Some(f) = from { let x: &[u8] = &b[f..at.max(f)]; out.push(x.strip_suffix(b"\r\n").or_else(|| x.strip_suffix(b"\n")).unwrap_or(x)) }
                if !r.is_empty() { return (out, true) }
                from = Some(n);
                if out.len() > PARTS { return (out, false) }
            }
        }
        at = n;
    }
    if let Some(f) = from { out.push(&b[f..]) }
    (out, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::base64 as b64;
    #[test]
    fn heads() {
        assert_eq!(words("=?UTF-8?B?0KHRh9GR0YI=?= =?utf-8?q?_=E2=84=961?= от =?koi8-r?B?79TexdQ=?="), "Счёт №1 от Отчет");
        // a letter cut in two, a word with blanks inside, what is no word
        let w = b64("Счёт".as_bytes());
        let (a, b) = w.split_at(4);
        assert_eq!(words(&format!("=?utf-8?B?{a}?=\t=?UTF-8?B?{b}?=")), "Счёт");
        assert_eq!((words("=?windows-1251?Q?=D1=F7 =E5=F2?="), words("a =?x?= b =?utf-8?Z?a?= =?"), words("=?utf-8?B?QQpC?=")), ("Сч ет".into(), "a =?x?= b =?utf-8?Z?a?= =?".into(), "A B".into()));
        assert_eq!(params("attachment; filename*0*=UTF-8''%D0%9E%D1; filename*1*=%82; filename*2=\".txt\"; filename=\"x;\\\"y\""), ("attachment".into(), vec![("filename".into(), "От.txt".into()), ("filename".into(), "x;\"y".into())]));
        assert_eq!(params("a; name*=windows-1251''%CE%F2").1[0].1, "От");
        assert_eq!(addresses("\"Иванов, Иван\" <a@example.ru>, b@example.ru (Пётр \\) (сам)), =?utf-8?B?0K/QvdCw?= <c@example.ru>, все: d@example.ru; <>, ,"), [("a@example.ru", "Иванов, Иван"), ("b@example.ru", "Пётр ) (сам)"), ("c@example.ru", "Яна"), ("d@example.ru", "")].map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(["../../etc/passwd", "C:\\x\\у.txt", "..", "a\r\nb"].map(file_name), ["passwd", "у.txt", "", "ab"]);
    }
    #[test]
    fn dates() {
        let show = |t: &str| date(t).map(|(d, o)| { let (y, m, d, h, mi, s) = value::split_date(d); format!("{y}-{m}-{d} {h}:{mi}:{s} {o}") }).unwrap_or_default();
        assert_eq!(["Tue, 1 Jul 2003 10:52:37 +0200 (x)", "1 Jul 03 10:52 -0330", "17-Jul-1996 02:44:25 -0700", " 7-Jul-1996 02:44:25 +0000", "Tue,1 Jul 2003 10:52:37 GMT"].map(show), ["2003-7-1 10:52:37 7200", "2003-7-1 10:52:0 -12600", "1996-7-17 2:44:25 -25200", "1996-7-7 2:44:25 0", "2003-7-1 10:52:37 0"]);
        assert_eq!(["", "31 Feb 2003 10:00:00 +0000", "1 Jul 2003", "1 Jul 2003 25:00 +0000", "1 Ю 2003 1:1", "1 Jul 99999999999999999999 1:1", "1 Jul 2003 10:00 +9999"].map(show), [""; 7]);
    }
    fn letter() -> Vec<u8> {
        let mut b = b"From: a@example.ru\r\nSubject: =?koi8-r?Q?=F4=C5=CD=C1?=\r\n =?koi8-r?Q?_2?=\r\nContent-Type: multipart/mixed;\r\n boundary=\"x y\"\r\n\r\nnothing\r\n--x y\r\nContent-Type: multipart/alternative; boundary=z\r\n\r\n--z\r\nContent-Type: text/plain; charset=windows-1251\r\nContent-Transfer-Encoding: 8bit\r\n\r\n".to_vec();
        b.extend(crate::files::encode("Привет\r\nмир", Code::Ansi));
        b.extend(b"\r\n--z\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<b>=D0=9F= \r\n=D1=80</b>=\r\n\r\n--z--\r\n--x y\r\nContent-Type: application/pdf; name=\"=?utf-8?B?0L4ucGRm?=\"\r\nContent-Transfer-Encoding: base64\r\nContent-ID: <c1>\r\n\r\nJVBE\r\nRg==\r\n--x y\r\nContent-Type: message/rfc822\r\n\r\nSubject: in\r\n\r\nbody\r\n--x y--\r\n".as_slice());
        b
    }
    #[test]
    fn parts() {
        let l = Letter::new(letter());
        assert!(!l.broken && words(l.get("subject")) == "Тема 2", "{}", l.get("subject"));
        assert_eq!(l.texts.iter().map(|t| (&*t.kind, &*t.text, &*t.code)).collect::<Vec<_>>(), [("plain", "Привет\nмир", "windows-1251"), ("html", "<b>Пр</b>", "utf-8")]);
        assert_eq!((l.files.len(), &*l.files[0].name, &*l.files[0].cid), (2, "о.pdf", "c1"));
        assert!(matches!(&l.files[0].data, Inner::Bytes(b) if b == b"%PDF"));
        assert!(matches!(&l.files[1].data, Inner::Letter(x) if x.get("Subject") == "in" && x.texts[0].text == "body" && !x.broken));
        assert!(Letter::new(b"%PDF-1.4 \x00\xFF".to_vec()).broken && Letter::new(vec![]).broken);
    }
    #[test]
    fn damage_does_not_stop_it() {
        let whole = letter();
        let mut n = 7u64;
        let mut next = move |to: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n % to.max(1) as u64) as usize };
        for _ in 0..20_000 {
            let mut b = whole.clone();
            for _ in 0..1 + next(8) { match next(4) { 0 => { let k = next(b.len()); b[k] = next(256) as u8 } 1 => { let k = next(b.len()); b.truncate(k.max(1)) } 2 => { let (k, m) = (next(b.len()), next(60)); let m = (k + m).min(b.len()); b.drain(k..m); if b.is_empty() { b.push(b'=') } } _ => { let (k, m) = (next(b.len()), next(b.len())); let x = b[k.min(m)..k.max(m)].to_vec(); let at = next(b.len()); b.splice(at..at, x); } } }
            let l = Letter::new(b);
            for (_, v) in &l.fields { words(v); addresses(v); date(v); params(v); }
        }
        // bombs: parts in parts, letters in letters, a million of parts, a long head
        let t = std::time::Instant::now();
        let mut b = String::new();
        for k in 0..20_000 { b += &format!("Content-Type: multipart/mixed; boundary=b{k}\r\n\r\n--b{k}\r\n") }
        assert!(Letter::new(b.into_bytes()).broken);
        let l = Letter::new("Content-Type: message/rfc822\r\n\r\n".repeat(20_000).into_bytes());
        let (mut n, mut at) = (0, &l);
        while let Some(File { data: Inner::Letter(x), .. }) = at.files.first() { n += 1; at = x }
        assert_eq!(n, LETTERS);
        let l = Letter::new(["Content-Type: multipart/mixed; boundary=b\r\n\r\n".into(), "--b\r\n\r\n".repeat(500_000)].concat().into_bytes());
        assert!(l.broken && l.texts.len() <= PARTS);
        for x in ["=?a?B?xxxx", "=?a?B?", "<", "(", "\"", "a;b*0*=", "\\", ","] { let l = Letter::new(format!("Subject: {}\r\n\r\n", x.repeat(HEAD / x.len())).into_bytes()); for (_, v) in &l.fields { words(v); addresses(v); params(v); } }
        assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
    }
}
