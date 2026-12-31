//! `ЗаписьFastInfoset` and `ЧтениеFastInfoset`: XML as short bytes, ITU-T X.891. A name or a value that came once is told by its number the next time.
//! The writers and the readers of XML work as they do with a text; only the way into bytes and back is here.
use crate::xml::{esc, Node, Reader};
use std::collections::HashMap;

type R<T> = Result<T, String>;
const HEAD: [u8; 4] = [0xE0, 0, 0, 1];
const XML: &str = "http://www.w3.org/XML/1998/namespace";
/// The most that a table of names or values may hold, and that a text made of bytes may take: numbers make a long text of a short one.
const MANY: usize = 1 << 20;
const LONG: usize = 1 << 30;
/// Values longer than this are written as they are each time.
const SHORT: usize = 64;

/// A name with its prefix and space.
type Name = (String, String, String);
#[derive(Default)]
struct Told(HashMap<String, usize>);
impl Told {
    fn new(first: &[&str]) -> Told { Told(first.iter().enumerate().map(|(k, x)| (x.to_string(), k + 1)).collect()) }
    /// The number of what was told before; else it is remembered.
    fn number(&mut self, s: &str) -> Option<usize> { if let Some(k) = self.0.get(s) { return Some(*k) } if self.0.len() < MANY { let k = self.0.len() + 1; self.0.insert(s.into(), k); } None }
}
struct Writer { out: Vec<u8>, /** `1111` was written into the first half of the last byte. */ half: bool, prefixes: Told, spaces: Told, locals: Told, others: Told, values: Told, texts: Told, elements: HashMap<Name, usize>, attrs: HashMap<Name, usize> }
impl Writer {
    /// A length or a number, the last bits of a byte that begins with `lead`: `steps` are how many go into those bits and with one byte more, `long` is the mark of four bytes.
    fn length(&mut self, lead: u8, n: usize, small: usize, marks: (u8, u8)) {
        if n <= small { self.out.push(lead | (n - 1) as u8) }
        else if n <= small + 256 { self.out.extend([lead | marks.0, (n - small - 1) as u8]) }
        else { self.out.push(lead | marks.1); self.out.extend(((n - small - 257) as u32).to_be_bytes()) }
    }
    /// A number of a table from the second bit of a byte.
    fn index2(&mut self, lead: u8, k: usize) {
        let n = k - 1;
        if n < 64 { self.out.push(lead | n as u8) } else if n < 8256 { let n = n - 64; self.out.extend([lead | 0x40 | (n >> 8) as u8, n as u8]) } else { let n = n - 8256; self.out.extend([lead | 0x60 | (n >> 16) as u8, (n >> 8) as u8, n as u8]) }
    }
    fn index3(&mut self, lead: u8, k: usize) {
        let n = k - 1;
        if n < 32 { self.out.push(lead | n as u8) } else if n < 2080 { let n = n - 32; self.out.extend([lead | 0x20 | (n >> 8) as u8, n as u8]) } else if n < 526_368 { let n = n - 2080; self.out.extend([lead | 0x28 | (n >> 16) as u8, (n >> 8) as u8, n as u8]) } else { let n = n - 526_368; self.out.extend([lead | 0x30, (n >> 16) as u8, (n >> 8) as u8, n as u8]) }
    }
    fn word(&mut self, s: &str, of: fn(&mut Writer) -> &mut Told) -> R<()> {
        if s.is_empty() { return Err("FastInfoset: пустое имя".into()) }
        match of(self).number(s) { Some(k) => self.index2(0x80, k), None => { self.length(0, s.len(), 64, (0x40, 0x60)); self.out.extend(s.as_bytes()) } }
        Ok(())
    }
    fn value(&mut self, s: &str, of: fn(&mut Writer) -> &mut Told) {
        if s.is_empty() { self.out.push(0xFF); return }
        let keep = s.len() <= SHORT && of(self).0.len() < MANY;
        if keep { if let Some(k) = of(self).number(s) { self.index2(0x80, k); return } }
        self.length(if keep { 0x40 } else { 0 }, s.len(), 8, (0x08, 0x0C));
        self.out.extend(s.as_bytes());
    }
    fn name(&mut self, n: Name, lead: u8, attr: bool) -> R<()> {
        let map = if attr { &mut self.attrs } else { &mut self.elements };
        if let Some(k) = map.get(&n).copied() { if attr { self.index2(lead, k) } else { self.index3(lead, k) } return Ok(()) }
        if map.len() < MANY { let k = map.len() + 1; map.insert(n.clone(), k); }
        self.out.push(lead | if attr { 0x78 } else { 0x3C } | if n.0.is_empty() { 0 } else { 2 } | !n.1.is_empty() as u8);
        if !n.0.is_empty() { self.word(&n.0, |w| &mut w.prefixes)? }
        if !n.1.is_empty() { self.word(&n.1, |w| &mut w.spaces)? }
        self.word(&n.2, |w| &mut w.locals)
    }
    /// The end of an element or of a list.
    fn end(&mut self) { if std::mem::take(&mut self.half) { if let Some(b) = self.out.last_mut() { *b = 0xFF } } else { self.out.push(0xF0); self.half = true } }
}
fn apart(n: &str) -> (&str, &str) { n.split_once(':').unwrap_or(("", n)) }

pub(crate) fn encode(text: &str) -> R<Vec<u8>> {
    let mut r = Reader::open(text);
    let first = [XML];
    let mut w = Writer { out: HEAD.to_vec(), half: false, prefixes: Told::new(&["xml"]), spaces: Told::new(&first), locals: Told::default(), others: Told::default(), values: Told::default(), texts: Told::default(), elements: HashMap::new(), attrs: HashMap::new() };
    w.out.push(0);
    while r.read()? {
        let declared: Vec<(String, String)> = if matches!(r.node(), Node::Start { .. }) { r.declared().to_vec() } else { vec![] };
        match r.node() {
            Node::Start { name, ns, attrs, .. } => {
                w.half = false;
                let own: Vec<_> = attrs.iter().filter(|a| a.0 != "xmlns" && !a.0.starts_with("xmlns:")).collect();
                let mut lead = if own.is_empty() { 0 } else { 0x40 };
                if !declared.is_empty() {
                    w.out.push(lead | 0x38);
                    for (p, u) in &declared {
                        w.out.push(0xCC | if p.is_empty() { 0 } else { 2 } | !u.is_empty() as u8);
                        if !p.is_empty() { w.word(p, |w| &mut w.prefixes)? }
                        if !u.is_empty() { w.word(u, |w| &mut w.spaces)? }
                    }
                    w.out.push(0xF0);
                    lead = 0;
                }
                let (p, l) = apart(name);
                w.name((p.into(), ns.clone(), l.into()), lead, false)?;
                for (n, v) in &own {
                    let (p, l) = apart(n);
                    let u = if p.is_empty() { "" } else { r.space(p).ok_or_else(|| format!("FastInfoset: у префикса «{p}» нет пространства имён"))? };
                    w.name((p.into(), u.into(), l.into()), 0, true)?;
                    w.value(v, |w| &mut w.values);
                }
                if !own.is_empty() { w.end() }
            }
            Node::End { .. } => w.end(),
            Node::Text(t) | Node::Space(t) | Node::Data(t) if !t.is_empty() && r.nested() => {
                w.half = false;
                let keep = t.len() <= SHORT && w.texts.0.len() < MANY;
                match if keep { w.texts.number(t) } else { None } {
                    Some(k) => { let n = k - 1; if n < 16 { w.out.push(0xA0 | n as u8) } else if n < 1040 { let n = n - 16; w.out.extend([0xB0 | (n >> 8) as u8, n as u8]) } else if n < 263_184 { let n = n - 1040; w.out.extend([0xB4 | (n >> 16) as u8, (n >> 8) as u8, n as u8]) } else { let n = n - 263_184; w.out.extend([0xB8, (n >> 16) as u8, (n >> 8) as u8, n as u8]) } }
                    None => { w.length(if keep { 0x90 } else { 0x80 }, t.len(), 2, (0x02, 0x03)); w.out.extend(t.as_bytes()) }
                }
            }
            Node::Comment(t) => { w.half = false; w.out.push(0xE2); w.value(t, |w| &mut w.others) }
            _ => {}
        }
    }
    w.end();
    Ok(w.out)
}

struct Tables { prefixes: Vec<String>, spaces: Vec<String>, locals: Vec<String>, others: Vec<String>, targets: Vec<String>, values: Vec<String>, texts: Vec<String>, elements: Vec<Name>, attrs: Vec<Name>, alphabets: Vec<Vec<char>> }
struct Bytes<'a> { b: &'a [u8], at: usize }
fn bad() -> String { "FastInfoset: данные повреждены или это не FastInfoset".into() }
fn known<T: Clone>(v: &[T], k: usize) -> R<T> { v.get(k).cloned().ok_or_else(bad) }
fn keep<T>(v: &mut Vec<T>, x: T) { if v.len() < MANY { v.push(x) } }
impl Bytes<'_> {
    fn byte(&mut self) -> R<u8> { let b = *self.b.get(self.at).ok_or_else(bad)?; self.at += 1; Ok(b) }
    fn peek(&self) -> R<u8> { self.b.get(self.at).copied().ok_or_else(bad) }
    fn big(&mut self, n: usize) -> R<usize> { let mut x = 0; for _ in 0..n { x = x << 8 | self.byte()? as usize } Ok(x) }
    fn take(&mut self, n: usize) -> R<&[u8]> { let e = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(bad)?; let r = &self.b[self.at..e]; self.at = e; Ok(r) }
    /// The number that begins in the second bit of `b`, from 0.
    fn index2(&mut self, b: u8) -> R<usize> { Ok(if b & 0x40 == 0 { (b & 0x3F) as usize } else if b & 0x20 == 0 { (((b & 0x1F) as usize) << 8 | self.big(1)?) + 64 } else { (((b & 15) as usize) << 16 | self.big(2)?) + 8256 }) }
    fn index3(&mut self, b: u8) -> R<usize> { Ok(match b & 0x38 { x if x & 0x20 == 0 => (b & 0x1F) as usize, 0x20 => (((b & 7) as usize) << 8 | self.big(1)?) + 32, 0x28 => (((b & 7) as usize) << 16 | self.big(2)?) + 2080, 0x30 => (((b & 7) as usize) << 24 | self.big(3)?) + 526_368, _ => return Err(bad()) }) }
    fn word(&mut self, v: &mut Vec<String>) -> R<String> {
        let b = self.byte()?;
        if b & 0x80 != 0 { let k = self.index2(b)?; return known(v, k) }
        let n = if b & 0x40 == 0 { (b & 0x3F) as usize + 1 } else if b & 0x20 == 0 { self.big(1)? + 65 } else { self.big(4)? + 321 };
        let s = std::str::from_utf8(self.take(n)?).map_err(|_| bad())?.to_string();
        keep(v, s.clone());
        Ok(s)
    }
    /// Signs written as `form` says: UTF-8, UTF-16, an alphabet, an algorithm.
    fn signs(&mut self, form: u8, n: usize, code: usize, t: &Tables) -> R<String> {
        let b = self.take(n)?;
        match form {
            0 => std::str::from_utf8(b).map(Into::into).map_err(|_| bad()),
            1 => { if b.len() % 2 != 0 { return Err(bad()) } String::from_utf16(&b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()).map_err(|_| bad()) }
            2 => {
                let own; let a: &[char] = match code { 0 => { own = "0123456789-+.E ".chars().collect::<Vec<_>>(); &own } 1 => { own = "0123456789-:TZ ".chars().collect::<Vec<_>>(); &own } k => t.alphabets.get(k.wrapping_sub(16)).ok_or_else(bad)? };
                let bits = (usize::BITS - a.len().leading_zeros()).max(1);
                let (mut out, mut have, mut left) = (String::new(), 0usize, 0);
                for x in b { have = have << 8 | *x as usize; left += 8; while left >= bits { left -= bits; let k = have >> left & ((1 << bits) - 1); if let Some(c) = a.get(k) { out.push(*c) } else if k != (1 << bits) - 1 { return Err(bad()) } } have &= (1 << left) - 1 }
                Ok(out)
            }
            _ => algorithm(code, b),
        }
    }
    fn value(&mut self, kind: fn(&mut Tables) -> &mut Vec<String>, t: &mut Tables) -> R<String> {
        let b = self.byte()?;
        if b & 0x80 != 0 { if b == 0xFF { return Ok(String::new()) } let k = self.index2(b)?; return known(kind(t), k) }
        let (form, mut b2) = (b >> 4 & 3, b);
        let mut code = 0;
        if form >= 2 { let c = self.byte()?; code = ((b & 15) << 4 | c >> 4) as usize; b2 = c }
        let n = if b2 & 8 == 0 { (b2 & 7) as usize + 1 } else if b2 & 4 == 0 { self.big(1)? + 9 } else { self.big(4)? + 265 };
        let s = self.signs(form, n, code, t)?;
        if b & 0x40 != 0 { keep(kind(t), s.clone()) }
        Ok(s)
    }
    fn text(&mut self, b: u8, t: &mut Tables) -> R<String> {
        if b & 0x20 != 0 { let k = match b & 0x1C { x if x & 0x10 == 0 => (b & 15) as usize, 0x10 => (((b & 3) as usize) << 8 | self.big(1)?) + 16, 0x14 => (((b & 3) as usize) << 16 | self.big(2)?) + 1040, 0x18 => self.big(3)? + 263_184, _ => return Err(bad()) }; return known(&t.texts, k) }
        let form = b >> 2 & 3;
        let (mut code, mut b2) = (0, b);
        if form >= 2 { let c = self.byte()?; code = ((b & 3) << 6 | c >> 2) as usize; b2 = c }
        let n = if b2 & 2 == 0 { (b2 & 1) as usize + 1 } else if b2 & 1 == 0 { self.big(1)? + 3 } else { self.big(4)? + 259 };
        let s = self.signs(form, n, code, t)?;
        if b & 0x10 != 0 { keep(&mut t.texts, s.clone()) }
        Ok(s)
    }
    fn name(&mut self, b: u8, attr: bool, t: &mut Tables) -> R<Name> {
        if if attr { b & 0x7C != 0x78 } else { b & 0x3C != 0x3C } { let k = if attr { self.index2(b)? } else { self.index3(b)? }; return known(if attr { &t.attrs } else { &t.elements }, k) }
        let p = if b & 2 != 0 { self.word(&mut t.prefixes)? } else { String::new() };
        let u = if b & 1 != 0 { self.word(&mut t.spaces)? } else { String::new() };
        let n = (p, u, self.word(&mut t.locals)?);
        keep(if attr { &mut t.attrs } else { &mut t.elements }, n.clone());
        Ok(n)
    }
}
/// The algorithms that the standard has itself; numbers go with spaces between them.
fn algorithm(code: usize, b: &[u8]) -> R<String> {
    fn all<const N: usize>(b: &[u8], f: impl Fn([u8; N]) -> String) -> R<String> { if b.len() % N != 0 { return Err(bad()) } Ok(b.chunks(N).map(|c| f(c.try_into().unwrap_or([0; N]))).collect::<Vec<_>>().join(" ")) }
    match code {
        0 => Ok(b.iter().map(|x| format!("{x:02X}")).collect()), 1 => Ok(crate::picture::base64(b)),
        2 => all::<2>(b, |x| i16::from_be_bytes(x).to_string()), 3 => all::<4>(b, |x| i32::from_be_bytes(x).to_string()), 4 => all::<8>(b, |x| i64::from_be_bytes(x).to_string()),
        6 => all::<4>(b, |x| f32::from_be_bytes(x).to_string()), 7 => all::<8>(b, |x| f64::from_be_bytes(x).to_string()),
        8 => all::<16>(b, |x| { let h: String = x.iter().map(|x| format!("{x:02x}")).collect(); format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]) }),
        9 => String::from_utf8(b.to_vec()).map_err(|_| bad()),
        k => Err(format!("FastInfoset: способ записи {k} не поддерживается")),
    }
}
pub(crate) fn decode(b: &[u8]) -> R<String> {
    // a declaration may stand before
    let at = if b.starts_with(b"<?xml") { b.iter().position(|x| *x == b'>').ok_or_else(bad)? + 1 } else { 0 };
    let mut r = Bytes { b, at };
    if r.take(4)? != HEAD { return Err(bad()) }
    let mut t = Tables { prefixes: vec!["xml".into()], spaces: vec![XML.into()], locals: vec![], others: vec![], targets: vec![], values: vec![], texts: vec![], elements: vec![], attrs: vec![], alphabets: vec![] };
    let more = r.byte()?;
    if more & 0b0111_1000 != 0 { return Err("FastInfoset: начальный словарь, нотации и дополнительные данные не поддерживаются".into()) }
    if more & 4 != 0 { r.value(|t| &mut t.others, &mut t)?; }
    if more & 2 != 0 { r.byte()?; }
    if more & 1 != 0 { r.value(|t| &mut t.others, &mut t)?; }
    let mut out = String::new();
    let mut open: Vec<String> = vec![];
    // the second half of a byte whose first half ended something
    let mut half = false;
    loop {
        if out.len() > LONG { return Err("FastInfoset: документ слишком большой".into()) }
        let ends = if std::mem::take(&mut half) { r.b[r.at - 1] & 15 == 15 } else { r.peek()? & 0xF0 == 0xF0 && { r.byte()?; half = true; true } };
        if ends { let Some(n) = open.pop() else { return Ok(out) }; out += &format!("</{n}>"); continue }
        if r.at < r.b.len() && r.peek()? & 0xF0 == 0xF0 { continue }
        let mut b = r.byte()?;
        if b & 0x80 == 0 {
            let has = b & 0x40 != 0;
            let mut at = String::new();
            if b & 0x3F == 0x38 {
                loop {
                    let x = r.byte()?;
                    if x == 0xF0 { break }
                    if x & 0xFC != 0xCC { return Err(bad()) }
                    let p = if x & 2 != 0 { format!(":{}", r.word(&mut t.prefixes)?) } else { String::new() };
                    let u = if x & 1 != 0 { r.word(&mut t.spaces)? } else { String::new() };
                    at += &format!(" xmlns{p}=\"{}\"", esc(&u, true));
                }
                b = r.byte()?;
            }
            let full = |n: Name| if n.0.is_empty() { n.2 } else { format!("{}:{}", n.0, n.2) };
            let n = full(r.name(b, false, &mut t)?);
            if has {
                loop {
                    let x = r.byte()?;
                    if x & 0xF0 == 0xF0 { half = true; break }
                    if x & 0x80 != 0 { return Err(bad()) }
                    let a = full(r.name(x, true, &mut t)?);
                    let v = r.value(|t| &mut t.values, &mut t)?;
                    at += &format!(" {a}=\"{}\"", esc(&v, true));
                    if out.len() + at.len() > LONG { return Err("FastInfoset: документ слишком большой".into()) }
                }
            }
            out += &format!("<{n}{at}>");
            open.push(n);
        } else if b & 0xC0 == 0x80 { let s = r.text(b, &mut t)?; out += &esc(&s, false) }
        else if b == 0xE2 { let s = r.value(|t| &mut t.others, &mut t)?; out += &format!("<!--{s}-->") }
        else if b == 0xE1 { let n = r.word(&mut t.targets)?; let s = r.value(|t| &mut t.others, &mut t)?; out += &format!("<?{n} {s}?>") }
        else { return Err("FastInfoset: описание типа документа не поддерживается".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02X}")).collect() }
    #[test]
    fn bytes_are_those_of_the_standard() {
        // the head, <a> literal of one letter, the text «hi» that is remembered, two ends in one byte
        assert_eq!(hex(&encode("<a>hi</a>").unwrap()), "E0000001003C0061916869FF");
        // an attribute, whose list ends in the same byte as the element
        assert_eq!(hex(&encode("<a b='c'/>").unwrap()), "E0000001007C0061780062 4063FFF0".replace(' ', ""));
        assert_eq!(hex(&encode("<a xmlns='u'/>").unwrap()), "E00000010038CD0075F03D810061FF");
    }
    #[test]
    fn what_is_written_is_read() {
        let long = "ж".repeat(700);
        let many: String = (0..3000).map(|k| format!("<n{k} a{k}=\"v{k}\">t{k}</n{k}><n{k} a{k}=\"v{k}\">t{k}</n{k}>")).collect();
        for x in [
            "<a></a>".to_string(), "<a><b></b><b></b></a>".into(), "<a>1<b>2</b>3</a>".into(), "<a xml:lang=\"uz\" x=\"\"></a>".into(),
            "<p:a xmlns:p=\"urn:p\" xmlns=\"urn:d\" p:x=\"1\" y=\"&lt;&amp;&quot;\"><b xmlns=\"\">&lt;x&gt;</b><p:a p:x=\"1\"></p:a></p:a>".into(), "<a><!--Izoh--> <b>Ş Ç 😀</b></a>".into(),
            format!("<a x=\"{long}\">{long}</a>"), format!("<a x=\"{0}\">{0}</a>", "q".repeat(9)), format!("<{0}>{1}</{0}>", "n".repeat(65), "z".repeat(258)), format!("<a>{many}</a>"),
        ] {
            let b = encode(&x).unwrap();
            assert_eq!(decode(&b).unwrap(), x);
            // nothing falls on bytes that are cut or spoiled
            for k in 0..b.len().min(400) { let _ = decode(&b[..k]); let mut c = b.clone(); for v in [0, 0x3F, 0x7F, 0xF0, 0xFF] { c[k] = v; let _ = decode(&c); } }
        }
        assert!(encode(&format!("<a>{many}</a>")).unwrap().len() * 4 < many.len() * 3);
        assert!(decode(b"<a/>").is_err());
    }
    #[test]
    fn numbers_and_alphabets_of_others_are_read() {
        // `12` by the alphabet of numbers: four bits a sign
        let mut b = HEAD.to_vec(); b.extend([0, 0x3C, 0, b'a', 0x88, 0x00, 0x12, 0xFF]);
        assert_eq!(decode(&b).unwrap(), "<a>12</a>");
        // the algorithm of base64: the number 1, one byte
        let mut b = HEAD.to_vec(); b.extend([0, 0x3C, 0, b'a', 0x8C, 0x04, 0x01, 0xFF]);
        assert_eq!(decode(&b).unwrap(), "<a>AQ==</a>");
    }
}
