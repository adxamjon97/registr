//! Apache Parquet by its public specification: a table of plain columns in groups of rows. We write pages of the first version packed with gzip and a dictionary where it pays;
//! we read what others write: PLAIN and dictionary pages of both versions, plain, gzip or snappy. A foreign file is not believed: every length, count and depth in it has a limit.
use crate::hash::crc32;
use crate::json::EPOCH;
use crate::objects::Obj;
use crate::value::Value;
use crate::{zlib, zones};
use jiff::tz::TimeZone;
use rust_decimal::prelude::FromPrimitive;
use rust_decimal::Decimal;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::rc::Rc;

pub(crate) type R<T> = Result<T, String>;
const MARK: &[u8] = b"PAR1";
/// Of a foreign file: its description; the parts of that; bytes that all its pages may give; cells of one table.
const FOOTER: u64 = 64 << 20;
const NODES: usize = 10_000_000;
const UNPACKED: u64 = 4 << 30;
pub(crate) const CELLS: u64 = 50_000_000;
/// A page of ours is not longer than this and one value.
const PAGE: usize = 4 << 20;
/// Types that a file keeps.
const BOOL: i64 = 0; const I32: i64 = 1; const I64: i64 = 2; const I96: i64 = 3; const F32: i64 = 4; const F64: i64 = 5; const BYTES: i64 = 6; const FIXED: i64 = 7;
/// How values are written.
const PLAIN: i64 = 0; const OLD_DICT: i64 = 2; const RLE: i64 = 3; const DICT: i64 = 8;

fn bad(t: &str) -> String { format!("Parquet: {t}") }
fn short() -> String { bad("данные кончились раньше времени, файл поврежден или обрезан") }

// ---- the compact protocol of Thrift
#[derive(Default)]
struct Thrift { o: Vec<u8>, last: i16, outer: Vec<i16> }
fn varint(o: &mut Vec<u8>, mut n: u64) { while n > 127 { o.push(n as u8 | 128); n >>= 7 } o.push(n as u8) }
fn zigzag(n: i64) -> u64 { (n << 1 ^ n >> 63) as u64 }
impl Thrift {
    fn field(&mut self, id: i16, kind: u8) { self.o.push(((id - self.last) as u8) << 4 | kind); self.last = id }
    fn i32(&mut self, id: i16, n: i64) { self.field(id, 5); varint(&mut self.o, zigzag(n)) }
    fn i64(&mut self, id: i16, n: i64) { self.field(id, 6); varint(&mut self.o, zigzag(n)) }
    fn bool(&mut self, id: i16, x: bool) { self.field(id, if x { 1 } else { 2 }) }
    fn raw(&mut self, t: &str) { varint(&mut self.o, t.len() as u64); self.o.extend(t.as_bytes()) }
    fn text(&mut self, id: i16, t: &str) { self.field(id, 8); self.raw(t) }
    fn list(&mut self, id: i16, kind: u8, n: usize) { self.field(id, 9); if n < 15 { self.o.push((n as u8) << 4 | kind) } else { self.o.push(0xF0 | kind); varint(&mut self.o, n as u64) } }
    /// A structure in a list, or the outer one.
    fn open(&mut self) { self.outer.push(self.last); self.last = 0 }
    fn begin(&mut self, id: i16) { self.field(id, 12); self.open() }
    fn end(&mut self) { self.o.push(0); self.last = self.outer.pop().unwrap_or(0) }
}
/// What a description says, as a tree; numbers of fields say what is what.
enum Node { Bool(bool), Int(i64), Text(Vec<u8>), List(Vec<Node>), Of(Vec<(i16, Node)>), Other }
impl Node {
    fn get(&self, id: i16) -> Option<&Node> { if let Node::Of(v) = self { v.iter().find(|x| x.0 == id).map(|x| &x.1) } else { None } }
    fn int(&self, id: i16) -> Option<i64> { if let Some(Node::Int(n)) = self.get(id) { Some(*n) } else { None } }
    fn list(&self, id: i16) -> &[Node] { if let Some(Node::List(v)) = self.get(id) { v } else { &[] } }
    fn text(&self, id: i16) -> Option<String> { if let Some(Node::Text(t)) = self.get(id) { Some(String::from_utf8_lossy(t).into_owned()) } else { None } }
}
struct In<'a> { b: &'a [u8], at: usize, nodes: usize }
impl<'a> In<'a> {
    fn new(b: &'a [u8]) -> In<'a> { In { b, at: 0, nodes: 0 } }
    fn take(&mut self, n: usize) -> R<&'a [u8]> { let p = self.at.checked_add(n).and_then(|e| self.b.get(self.at..e)).ok_or_else(short)?; self.at += n; Ok(p) }
    fn byte(&mut self) -> R<u8> { Ok(self.take(1)?[0]) }
    fn varint(&mut self) -> R<u64> { let mut n = 0; for k in 0..10 { let b = self.byte()?; n |= ((b & 127) as u64) << (7 * k); if b < 128 { return Ok(n) } } Err(bad("неверное число в описании")) }
    fn int(&mut self) -> R<i64> { let n = self.varint()?; Ok((n >> 1) as i64 ^ -((n & 1) as i64)) }
    fn node(&mut self, kind: u8, deep: usize) -> R<Node> {
        self.nodes += 1;
        if deep > 32 || self.nodes > NODES { return Err(bad("описание файла слишком большое")) }
        Ok(match kind {
            1 => Node::Bool(true), 2 => Node::Bool(false), 3 => Node::Int(self.byte()? as i8 as i64), 4..=6 => Node::Int(self.int()?), 7 => { self.take(8)?; Node::Other }
            8 => { let n = usize::try_from(self.varint()?).map_err(|_| short())?; Node::Text(self.take(n)?.to_vec()) }
            9 | 10 => {
                let h = self.byte()?;
                let n = if h >> 4 == 15 { self.varint()? } else { (h >> 4) as u64 };
                // each takes a byte at least
                if n > (self.b.len() - self.at) as u64 { return Err(short()) }
                let mut v = Vec::with_capacity((n as usize).min(1024));
                for _ in 0..n { v.push(if h & 15 <= 2 { Node::Bool(self.byte()? == 1) } else { self.node(h & 15, deep + 1)? }) }
                Node::List(v)
            }
            12 => {
                let (mut v, mut last) = (vec![], 0i16);
                loop {
                    let h = self.byte()?;
                    if h == 0 { break }
                    last = if h >> 4 == 0 { self.int()? as i16 } else { last.wrapping_add((h >> 4) as i16) };
                    v.push((last, self.node(h & 15, deep + 1)?));
                }
                Node::Of(v)
            }
            _ => return Err(bad("неизвестная запись в описании файла")),
        })
    }
}

// ---- repeated and packed small numbers
fn hybrid(v: &[u32], width: u32) -> Vec<u8> {
    let run = |at: usize, most: usize| v[at..].iter().take(most).take_while(|x| **x == v[at]).count();
    let (mut o, mut at) = (vec![], 0);
    while at < v.len() {
        let n = run(at, usize::MAX);
        if n >= 8 { varint(&mut o, (n as u64) << 1); o.extend(&v[at].to_le_bytes()[..width.div_ceil(8) as usize]); at += n; continue }
        let from = at;
        while at < v.len() && run(at, 8) < 8 { at = (at + 8).min(v.len()) }
        let eights = (at - from).div_ceil(8);
        varint(&mut o, (eights as u64) << 1 | 1);
        let (mut now, mut n) = (0u64, 0);
        for k in from..from + eights * 8 { now |= (if k < at { v[k] } else { 0 } as u64) << n; n += width; while n >= 8 { o.push(now as u8); now >>= 8; n -= 8 } }
    }
    o
}
struct Hybrid<'a> { src: In<'a>, width: u32, same: u64, value: u32, packed: u64, now: u64, n: u32 }
impl<'a> Hybrid<'a> {
    fn new(b: &'a [u8], width: u32) -> R<Hybrid<'a>> { if width > 32 { return Err(bad("неверная ширина номеров словаря")) } Ok(Hybrid { src: In::new(b), width, same: 0, value: 0, packed: 0, now: 0, n: 0 }) }
    fn next(&mut self) -> R<u32> {
        while self.same == 0 && self.packed == 0 {
            let h = self.src.varint()?;
            if h & 1 == 1 { (self.packed, self.now, self.n) = ((h >> 1).saturating_mul(8), 0, 0) }
            else { self.same = h >> 1; self.value = self.src.take(self.width.div_ceil(8) as usize)?.iter().rev().fold(0, |a, b| a << 8 | *b as u32) }
        }
        if self.same > 0 { self.same -= 1; return Ok(self.value) }
        self.packed -= 1;
        while self.n < self.width { self.now |= (self.src.byte()? as u64) << self.n; self.n += 8 }
        let x = self.now & ((1u64 << self.width) - 1);
        self.now >>= self.width; self.n -= self.width;
        Ok(x as u32)
    }
}

// ---- writing
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind { Bool, Int, Decimal { digits: u32, scale: u32 }, Date, Text, Bytes }
struct Chunk { dict: Option<u64>, data: u64, packed: u64, raw: u64, empty: u64 }
pub(crate) struct Writer<W> { to: W, at: u64, cols: Vec<(String, Kind)>, groups: Vec<(u64, Vec<Chunk>)> }
/// How a decimal number is kept: its type and how many bytes a fixed one takes.
fn decimal(digits: u32) -> (i64, usize) { match digits { 0..=9 => (I32, 4), 10..=18 => (I64, 8), _ => (FIXED, (9..16).find(|n| 1i128 << (8 * n - 1) > 10i128.pow(digits)).unwrap_or(16)) } }
fn kept(k: Kind) -> (i64, usize) { match k { Kind::Bool => (BOOL, 0), Kind::Int | Kind::Date => (I64, 8), Kind::Decimal { digits, .. } => decimal(digits), Kind::Text | Kind::Bytes => (BYTES, 0) } }
/// The number of units of the last digit; `None`: it does not fit.
fn units(n: Decimal, digits: u32, scale: u32) -> Option<i128> {
    let n = if n.scale() > scale { n.normalize() } else { n };
    let m = n.mantissa().checked_mul(10i128.checked_pow(scale.checked_sub(n.scale())?)?)?;
    (m.unsigned_abs() < 10u128.pow(digits)).then_some(m)
}
fn plain(o: &mut Vec<u8>, k: Kind, v: &Value) -> R<()> {
    let long = |n: usize| u32::try_from(n).ok().filter(|n| *n < 1 << 30).ok_or("значение длиннее 1 ГБ");
    match (k, v) {
        (Kind::Int, Value::Num(n)) => o.extend(units(*n, 38, 0).and_then(|n| i64::try_from(n).ok()).ok_or_else(|| format!("число {n} не помещается в целую колонку: укажите точность, например ВЫРАЗИТЬ(… КАК ЧИСЛО(28, 2))"))?.to_le_bytes()),
        (Kind::Decimal { digits, scale }, Value::Num(n)) => {
            let m = units(*n, digits, scale).ok_or_else(|| format!("число {n} не помещается в точность ({digits}, {scale}) колонки: укажите другую, например ВЫРАЗИТЬ(… КАК ЧИСЛО(28, 2))"))?;
            match decimal(digits) { (I32, _) => o.extend((m as i32).to_le_bytes()), (I64, _) => o.extend((m as i64).to_le_bytes()), (_, n) => o.extend(&m.to_be_bytes()[16 - n..]) }
        }
        (Kind::Date, Value::Date(d)) => o.extend(((d - EPOCH) * 1_000_000).to_le_bytes()),
        (Kind::Text, Value::Str(t)) => { o.extend(long(t.len())?.to_le_bytes()); o.extend(t.as_bytes()) }
        (Kind::Bytes, Value::Obj(b)) => if let Obj::Bytes(b) = &**b { o.extend(long(b.len())?.to_le_bytes()); o.extend(&b[..]) } else { return Err("нужны двоичные данные".into()) },
        _ => return Err(format!("значение «{}» другого типа, чем вся колонка", v.text().chars().take(60).collect::<String>())),
    }
    Ok(())
}
fn gzip(d: &[u8]) -> Vec<u8> { let mut o = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF]; o.extend(zlib::deflate_raw(d)); o.extend(crc32(d, 0).to_le_bytes()); o.extend((d.len() as u32).to_le_bytes()); o }
/// Numbers of the different values and these values one after another, when that is shorter.
fn dictionary(all: &[u8], ends: &[usize]) -> Option<(Vec<u32>, Vec<u8>, u32)> {
    let (mut known, mut out, mut ids, mut from): (HashMap<&[u8], u32>, _, _, _) = (HashMap::new(), vec![], Vec::with_capacity(ends.len()), 0);
    for (k, end) in ends.iter().enumerate() {
        let next = known.len() as u32;
        let v = &all[from..*end];
        let id = *known.entry(v).or_insert(next);
        if id == next { out.extend(v); if k > 1000 && next as usize > k / 4 * 3 { return None } }
        ids.push(id);
        from = *end;
    }
    let n = known.len() as u32;
    (n > 0 && out.len() + ids.len() * bits(n) as usize / 8 < all.len() / 10 * 9).then_some((ids, out, n))
}
/// Bits that the numbers of so many values take.
fn bits(n: u32) -> u32 { (32 - (n - 1).leading_zeros()).max(1) }
impl<W: Write> Writer<W> {
    pub(crate) fn new(to: W, cols: Vec<(String, Kind)>) -> R<Writer<W>> { let mut w = Writer { to, at: 0, cols, groups: vec![] }; w.put(MARK)?; Ok(w) }
    fn put(&mut self, b: &[u8]) -> R<()> { self.to.write_all(b).map_err(|e| e.to_string())?; self.at += b.len() as u64; Ok(()) }
    /// A page; gives the length of its header and what is in it before packing.
    fn page(&mut self, dict: bool, n: usize, how: i64, body: &[u8]) -> R<u64> {
        let packed = gzip(body);
        let mut t = Thrift::default();
        t.open();
        t.i32(1, if dict { 2 } else { 0 });
        t.i32(2, i32::try_from(body.len()).map_err(|_| "страница больше 2 ГБ")? as i64);
        t.i32(3, i32::try_from(packed.len()).map_err(|_| "страница больше 2 ГБ")? as i64);
        t.begin(if dict { 7 } else { 5 });
        t.i32(1, n as i64); t.i32(2, how);
        if !dict { t.i32(3, RLE); t.i32(4, RLE) }
        t.end(); t.end();
        self.put(&t.o)?;
        self.put(&packed)?;
        Ok((t.o.len() + body.len()) as u64)
    }
    pub(crate) fn kind(&self, c: usize) -> Kind { self.cols[c].1 }
    /// One more group. What is in the cells is `Неопределено`, `Null` or of the kind of the column.
    pub(crate) fn group(&mut self, rows: &[Vec<Value>]) -> R<()> {
        if rows.is_empty() { return Ok(()) }
        let mut chunks = vec![];
        for c in 0..self.cols.len() {
            let (name, kind) = self.cols[c].clone();
            let there: Vec<u32> = rows.iter().map(|r| !matches!(r[c], Value::Undefined | Value::Null) as u32).collect();
            let from = self.at;
            let mut k = Chunk { dict: None, data: from, packed: 0, raw: 0, empty: there.iter().filter(|x| **x == 0).count() as u64 };
            let full = || rows.iter().map(|r| &r[c]).filter(|v| !matches!(v, Value::Undefined | Value::Null));
            let body = |levels: &[u32], v: &[&[u8]]| { let l = hybrid(levels, 1); let mut b = (l.len() as u32).to_le_bytes().to_vec(); b.extend(l); for v in v { b.extend(*v) } b };
            let fail = |x: String| format!("Колонка «{name}»: {x}");
            if kind == Kind::Bool {
                let mut b = vec![0u8; full().count().div_ceil(8)];
                for (i, v) in full().enumerate() { if let Value::Bool(x) = v { b[i / 8] |= (*x as u8) << (i % 8) } else { return Err(fail("нужно Булево".into())) } }
                k.raw += self.page(false, rows.len(), PLAIN, &body(&there, &[&b]))?;
            } else {
                let (mut all, mut ends) = (vec![], vec![]);
                for v in full() { plain(&mut all, kind, v).map_err(fail)?; ends.push(all.len()) }
                if let Some((ids, words, n)) = dictionary(&all, &ends) {
                    k.dict = Some(from);
                    k.raw += self.page(true, n as usize, PLAIN, &words)?;
                    k.data = self.at;
                    k.raw += self.page(false, rows.len(), DICT, &body(&there, &[&[bits(n) as u8], &hybrid(&ids, bits(n))]))?;
                } else {
                    let (mut row, mut at, mut seen) = (0, 0, 0);
                    while row < rows.len() {
                        let (first, start) = (row, at);
                        while row < rows.len() && at - start < PAGE { if there[row] == 1 { at = ends[seen]; seen += 1 } row += 1 }
                        k.raw += self.page(false, row - first, PLAIN, &body(&there[first..row], &[&all[start..at]]))?;
                    }
                }
            }
            k.packed = self.at - from;
            chunks.push(k);
        }
        self.groups.push((rows.len() as u64, chunks));
        Ok(())
    }
    /// The description of all that is written, and the file is ready.
    pub(crate) fn finish(mut self) -> R<W> {
        let mut t = Thrift::default();
        t.open();
        t.i32(1, 2);
        t.list(2, 12, self.cols.len() + 1);
        t.open(); t.text(4, "schema"); t.i32(5, self.cols.len() as i64); t.end();
        for (name, k) in &self.cols {
            let (typ, len) = kept(*k);
            t.open();
            t.i32(1, typ);
            if typ == FIXED { t.i32(2, len as i64) }
            t.i32(3, 1); t.text(4, name);
            match *k {
                Kind::Text => { t.i32(6, 0); t.begin(10); t.begin(1); t.end(); t.end() }
                Kind::Decimal { digits, scale } => { t.i32(6, 5); t.i32(7, scale as i64); t.i32(8, digits as i64); t.begin(10); t.begin(5); t.i32(1, scale as i64); t.i32(2, digits as i64); t.end(); t.end() }
                // the clock on the wall: no zone moves it
                Kind::Date => { t.begin(10); t.begin(8); t.bool(1, false); t.begin(2); t.begin(2); t.end(); t.end(); t.end(); t.end() }
                _ => {}
            }
            t.end();
        }
        t.i64(3, self.groups.iter().map(|g| g.0 as i64).sum());
        t.list(4, 12, self.groups.len());
        for (rows, chunks) in &self.groups {
            t.open();
            t.list(1, 12, chunks.len());
            for (k, (name, kind)) in chunks.iter().zip(&self.cols) {
                t.open();
                t.i64(2, k.dict.unwrap_or(k.data) as i64);
                t.begin(3);
                t.i32(1, kept(*kind).0);
                let how: &[i64] = if k.dict.is_some() { &[PLAIN, RLE, DICT] } else { &[PLAIN, RLE] };
                t.list(2, 5, how.len());
                for x in how { varint(&mut t.o, zigzag(*x)) }
                t.list(3, 8, 1); t.raw(name);
                t.i32(4, 2); t.i64(5, *rows as i64); t.i64(6, k.raw as i64); t.i64(7, k.packed as i64); t.i64(9, k.data as i64);
                if let Some(d) = k.dict { t.i64(11, d as i64) }
                t.begin(12); t.i64(3, k.empty as i64); t.end();
                t.end(); t.end();
            }
            t.i64(2, chunks.iter().map(|c| c.raw as i64).sum());
            t.i64(3, *rows as i64);
            t.end();
        }
        t.text(6, concat!("registr version ", env!("CARGO_PKG_VERSION")));
        t.end();
        let n = u32::try_from(t.o.len()).map_err(|_| "описание файла больше 4 ГБ")?;
        self.put(&t.o)?;
        self.put(&n.to_le_bytes())?;
        self.put(MARK)?;
        self.to.flush().map_err(|e| e.to_string())?;
        Ok(self.to)
    }
}

// ---- reading
/// What the bytes of a column mean.
#[derive(Clone, Copy, PartialEq, Debug)]
enum As { Bool, Int, Unsigned, Decimal(u32), Day, /** So many in a second; of the world, not of the wall. */ Moment(i64, bool), Time(i64), Moment96, Float, Double, Text, Uuid, Bytes }
struct Field { name: String, typ: i64, len: usize, empty: bool, is: As }
/// A file that is open: what is in it is known, its rows are not read yet.
pub(crate) struct File<S> { src: S, size: u64, fields: Vec<Field>, groups: Vec<(u64, Vec<Node>)>, /** Bytes that pages may still give. */ left: u64, /** Bytes of the file that columns may still take. */ body: u64 }
fn field(n: &Node) -> R<Field> {
    let name = n.text(4).unwrap_or_default();
    let odd = |t: &str| format!("Parquet: колонка «{}»: {t}", name.chars().take(100).collect::<String>());
    if n.int(5).unwrap_or(0) != 0 || n.int(3) == Some(2) { return Err(odd("вложенные данные и списки не поддерживаются")) }
    let typ = n.int(1).filter(|t| (0..8).contains(t)).ok_or_else(|| odd("неизвестный тип"))?;
    let len = if typ == FIXED { n.int(2).and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=1 << 20).contains(n)).ok_or_else(|| odd("неверная длина значения"))? } else { 0 };
    // the new way to say it, and the old one
    let (said, old) = (n.get(10).and_then(|x| if let Node::Of(v) = x { v.first() } else { None }), n.int(6));
    let unit = |x: &Node| match x.get(2) { Some(Node::Of(v)) => match v.first().map(|u| u.0) { Some(1) => 1000, Some(3) => 1_000_000_000, _ => 1_000_000 }, _ => 1_000_000 };
    let world = |x: &Node| matches!(x.get(1), Some(Node::Bool(true)));
    let scale = || u32::try_from(said.filter(|s| s.0 == 5).and_then(|s| s.1.int(1)).or(n.int(7)).unwrap_or(0)).ok().filter(|s| *s <= 76).ok_or_else(|| odd("неверная точность"));
    let is = match (typ, said, old) {
        (BOOL, ..) => As::Bool, (I96, ..) => As::Moment96, (F32, ..) => As::Float, (F64, ..) => As::Double,
        (_, Some((5, _)), _) | (_, None, Some(5)) => As::Decimal(scale()?),
        (BYTES, Some((1 | 4 | 12, _)), _) | (BYTES, None, Some(0 | 4 | 19)) => As::Text,
        (FIXED, Some((14, _)), _) if len == 16 => As::Uuid,
        (BYTES | FIXED, ..) => As::Bytes,
        (I32, Some((6, _)), _) | (I32, None, Some(6)) => As::Day,
        (_, Some((7, x)), _) => As::Time(unit(x)), (_, None, Some(7)) => As::Time(1000), (_, None, Some(8)) => As::Time(1_000_000),
        (I64, Some((8, x)), _) => As::Moment(unit(x), world(x)), (I64, None, Some(9)) => As::Moment(1000, true), (I64, None, Some(10)) => As::Moment(1_000_000, true),
        (_, Some((10, x)), _) if matches!(x.get(2), Some(Node::Bool(false))) => As::Unsigned,
        (_, None, Some(11..=14)) => As::Unsigned,
        _ => As::Int,
    };
    Ok(Field { name: name.clone(), typ, len, empty: n.int(3) == Some(1), is })
}
fn snappy(d: &[u8], max: usize) -> R<Vec<u8>> {
    let mut s = In::new(d);
    let want = s.varint()?;
    if want > max as u64 { return Err(bad("неверная длина страницы snappy")) }
    let want = want as usize;
    // three bytes give no more than 64
    let mut o: Vec<u8> = Vec::with_capacity(want.min(d.len().saturating_mul(24)));
    while s.at < d.len() {
        let t = s.byte()? as usize;
        let le = |b: &[u8]| b.iter().rev().fold(0usize, |a, b| a << 8 | *b as usize);
        let (n, far) = match t & 3 {
            0 => { let n = if t >> 2 < 60 { t >> 2 } else { le(s.take((t >> 2) - 59)?) } + 1; if n > want - o.len() { return Err(bad("страница snappy повреждена")) } o.extend(s.take(n)?); continue }
            1 => ((t >> 2 & 7) + 4, (t >> 5) << 8 | s.byte()? as usize), 2 => ((t >> 2) + 1, le(s.take(2)?)), _ => ((t >> 2) + 1, le(s.take(4)?)),
        };
        if far == 0 || far > o.len() || n > want - o.len() { return Err(bad("страница snappy повреждена")) }
        let from = o.len() - far;
        if far >= n { o.extend_from_within(from..from + n) } else { for k in 0..n { o.push(o[from + k]) } }
    }
    if o.len() != want { return Err(short()) }
    Ok(o)
}
fn whole(b: &[u8]) -> i64 { if b.len() == 4 { i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i64 } else { b.iter().rev().fold(0, |a, b| a << 8 | *b as i64) } }
fn moment(s: i64, zone: Option<&TimeZone>) -> R<Value> {
    let d = s.checked_add(EPOCH).filter(|d| (0..315_537_897_600).contains(d)).ok_or_else(|| bad("дата вне допустимых границ"))?;
    Ok(Value::Date(match zone { Some(z) => zones::local(z, d)?, None => d }))
}
/// Money is not rounded in silence.
fn exact(b: &[u8], mut scale: u32) -> R<Decimal> {
    let big = || bad("число не помещается в 28 цифр");
    let minus = b.first().is_some_and(|b| b & 128 != 0);
    let b = &b[b.iter().take_while(|x| **x == if minus { 255 } else { 0 }).count()..];
    if b.len() > 15 { return Err(big()) }
    let mut m = b.iter().fold(if minus { -1i128 } else { 0 }, |a, b| a << 8 | *b as i128);
    if m == 0 { return Ok(Decimal::ZERO) }
    while scale > 0 && m % 10 == 0 { m /= 10; scale -= 1 }
    Decimal::try_from_i128_with_scale(m, scale).map_err(|_| big())
}
impl Field {
    fn value(&self, b: &[u8], z: &TimeZone) -> R<Value> {
        let float = |x: f64, d: Option<Decimal>| if x.is_nan() { Ok(Value::Undefined) } else { d.map(|d| Value::Num(d.normalize())).ok_or_else(|| bad("дробное число вне границ типа Число")) };
        Ok(match self.is {
            As::Bool => Value::Bool(b.first() == Some(&1)),
            As::Int => Value::int(whole(b)),
            As::Unsigned => Value::Num(if b.len() == 4 { Decimal::from(whole(b) as u32) } else { Decimal::from(whole(b) as u64) }),
            As::Decimal(s) => Value::Num(if matches!(self.typ, I32 | I64) { exact(&whole(b).to_be_bytes(), s)? } else { exact(b, s)? }),
            As::Day => moment(whole(b) * 86_400, None)?,
            As::Moment(per, world) => moment(whole(b).div_euclid(per), world.then_some(z))?,
            // a time stands on the first day, as in the language
            As::Time(per) => Value::Date(Some(whole(b).div_euclid(per)).filter(|s| (0..86_400).contains(s)).ok_or_else(|| bad("неверное время"))?),
            // nanoseconds of a day and the number of the day by Julius; which zone, nobody said
            As::Moment96 => moment((whole(&b[8..12]) - 2_440_588) * 86_400 + whole(&b[..8]).div_euclid(1_000_000_000), None)?,
            As::Float => { let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]); float(x as f64, Decimal::from_f32(x))? }
            As::Double => { let x = f64::from_bits(whole(b) as u64); float(x, Decimal::from_f64(x))? }
            As::Text => Value::str(std::str::from_utf8(b).map_err(|_| bad("строка не в UTF-8"))?),
            As::Uuid => crate::value::uuid(b.try_into().map_err(|_| short())?),
            As::Bytes => Value::obj(Obj::Bytes(Rc::new(b.to_vec()))),
        })
    }
    /// The next value written as it is.
    fn plain(&self, s: &mut In, z: &TimeZone) -> R<Value> {
        let n = match self.typ { I32 | F32 => 4, I64 | F64 => 8, I96 => 12, FIXED => self.len, _ => whole(s.take(4)?) as u32 as usize };
        self.value(s.take(n)?, z).map_err(|x| format!("{x} (колонка «{}»)", self.name))
    }
}
/// Where values of a page come from.
enum Of<'a> { Plain(In<'a>), Bits(&'a [u8], usize), Runs(Hybrid<'a>), Dict(Hybrid<'a>) }
/// A run of numbers with its length in front.
fn led<'a>(s: &mut In<'a>) -> R<&'a [u8]> { let n = whole(s.take(4)?) as u32 as usize; s.take(n) }
impl<S: Read + Seek> File<S> {
    pub(crate) fn open(mut src: S) -> R<File<S>> {
        let io = |e: std::io::Error| e.to_string();
        let size = src.seek(SeekFrom::End(0)).map_err(io)?;
        let not = || bad("это не файл Parquet или он обрезан");
        if size < 12 { return Err(not()) }
        let mut at = |from: u64, n: u64| -> R<Vec<u8>> { src.seek(SeekFrom::Start(from)).map_err(io)?; let mut b = vec![0; n as usize]; src.read_exact(&mut b).map_err(io)?; Ok(b) };
        let (head, tail) = (at(0, 4)?, at(size - 8, 8)?);
        if &tail[4..] == b"PARE" || head == b"PARE" { return Err(bad("файл зашифрован")) }
        if head != MARK || &tail[4..] != MARK { return Err(not()) }
        let n = u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]) as u64;
        if n > size - 12 { return Err(short()) }
        if n > FOOTER { return Err(bad("описание файла слишком большое")) }
        let d = at(size - 8 - n, n)?;
        let mut all = In::new(&d).node(12, 0)?;
        let schema = all.list(2);
        let Some(root) = schema.first() else { return Err(bad("в файле нет описания колонок")) };
        let fields = schema[1..].iter().map(field).collect::<R<Vec<_>>>()?;
        if root.int(5) != Some(fields.len() as i64) { return Err(bad("описание колонок повреждено")) }
        let mut groups = vec![];
        if let Node::Of(v) = &mut all { for (id, x) in v { if let (4, Node::List(g)) = (*id, x) { for g in std::mem::take(g) {
            let rows = g.int(3).and_then(|n| u64::try_from(n).ok()).ok_or_else(|| bad("неверное число строк"))?;
            let Node::Of(v) = g else { return Err(bad("описание файла повреждено")) };
            let cols = v.into_iter().find_map(|x| if let (1, Node::List(c)) = x { Some(c) } else { None }).unwrap_or_default();
            if cols.len() != fields.len() { return Err(bad("в части файла не все колонки")) }
            groups.push((rows, cols));
        } } } }
        Ok(File { src, size, fields, groups, left: UNPACKED, body: size })
    }
    pub(crate) fn names(&self) -> Vec<String> { self.fields.iter().map(|f| f.name.clone()).collect() }
    /// Rows from a place on, not more than `most`, group by group. `go`: whether to go on.
    pub(crate) fn rows(&mut self, mut skip: u64, mut most: u64, z: &TimeZone, go: &dyn Fn() -> R<()>, to: &mut dyn FnMut(Vec<Value>)) -> R<()> {
        let (mut cells, wide) = (0u64, self.fields.len().max(1) as u64);
        for g in 0..self.groups.len() {
            go()?;
            let rows = self.groups[g].0;
            if rows <= skip { skip -= rows; continue }
            if most == 0 { break }
            let need = rows.min(skip.saturating_add(most));
            cells = cells.saturating_add(need.saturating_mul(wide));
            if cells > CELLS { return Err(format!("В файле больше {CELLS} значений: читайте его по частям, параметры Пропустить и Первые")) }
            let mut cols = vec![];
            for c in 0..self.fields.len() { cols.push(self.column(g, c, rows, need, z)?.into_iter()) }
            for k in 0..need { let r: Vec<Value> = cols.iter_mut().filter_map(|c| c.next()).collect(); if k >= skip { to(r) } }
            most -= need - skip;
            skip = 0;
        }
        Ok(())
    }
    fn unpack(&mut self, codec: i64, b: &[u8], n: usize) -> R<Vec<u8>> {
        self.left = self.left.checked_sub(n as u64).ok_or_else(|| bad("распакованных данных слишком много"))?;
        let o = match codec {
            0 => b.to_vec(), 1 => snappy(b, n)?, 2 => zlib::gunzip(b, n).map_err(|x| bad(&x))?,
            n => return Err(bad(&format!("сжатие {} не поддерживается, есть gzip и snappy", match n { 3 => "LZO", 4 => "Brotli", 5 | 7 => "LZ4", 6 => "Zstandard", _ => "неизвестного вида" }))),
        };
        if o.len() != n { return Err(bad("длина страницы не сходится")) }
        Ok(o)
    }
    /// The first `need` values of a column of a group that has `rows`.
    fn column(&mut self, g: usize, c: usize, rows: u64, need: u64, z: &TimeZone) -> R<Vec<Value>> {
        let k = &self.groups[g].1[c];
        if k.text(1).is_some_and(|t| !t.is_empty()) { return Err(bad("данные лежат в другом файле")) }
        let m = k.get(3).ok_or_else(|| bad("колонка без описания"))?;
        let place = |id| m.int(id).and_then(|n| u64::try_from(n).ok());
        let (codec, data) = (m.int(4).unwrap_or(0), place(9).ok_or_else(|| bad("колонка без места в файле"))?);
        let from = place(11).filter(|d| *d > 0 && *d < data).unwrap_or(data);
        let n = place(7).filter(|n| from.checked_add(*n).is_some_and(|e| e <= self.size)).ok_or_else(short)?;
        if m.int(1) != Some(self.fields[c].typ) { return Err(bad("тип колонки не сходится")) }
        // columns do not share their bytes
        self.body = self.body.checked_sub(n).ok_or_else(|| bad("колонки занимают больше места, чем весь файл"))?;
        let mut all = vec![0; n as usize];
        self.src.seek(SeekFrom::Start(from)).and_then(|_| self.src.read_exact(&mut all)).map_err(|e| e.to_string())?;
        let mut s = In::new(&all);
        let mut out: Vec<Value> = Vec::with_capacity(need.min(1 << 16) as usize);
        let mut words: Option<Vec<Value>> = None;
        while (out.len() as u64) < need {
            s.nodes = 0;
            let h = s.node(12, 0)?;
            let size = |id| h.int(id).and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= i32::MAX as usize).ok_or_else(|| bad("неверная длина страницы"));
            let (raw, packed) = (size(2)?, size(3)?);
            let body = s.take(packed)?;
            let count = |p: &Node| p.int(1).and_then(|n| u64::try_from(n).ok()).ok_or_else(|| bad("неверное число значений"));
            let levels = self.fields[c].empty;
            let (total, how, lev, vals);
            match (h.int(1), h.get(5), h.get(7), h.get(8)) {
                (Some(2), _, Some(p), _) => {
                    if words.is_some() { return Err(bad("два словаря у одной колонки")) }
                    let n = count(p)?;
                    let b = self.unpack(codec, body, raw)?;
                    let mut w = Vec::with_capacity(n.min(1 << 16) as usize);
                    let mut s = In::new(&b);
                    let f = &self.fields[c];
                    if f.typ == BOOL || n > b.len() as u64 { return Err(bad("словарь поврежден")) }
                    for _ in 0..n { w.push(f.plain(&mut s, z)?) }
                    words = Some(w);
                    continue;
                }
                (Some(0), Some(p), ..) => {
                    (total, how) = (count(p)?, p.int(2));
                    let b = self.unpack(codec, body, raw)?;
                    let mut s = In::new(&b);
                    if levels && p.int(3) != Some(RLE) { return Err(bad("такая запись пустых значений не поддерживается")) }
                    lev = if levels { led(&mut s)?.to_vec() } else { vec![] };
                    vals = b[s.at..].to_vec();
                }
                (Some(3), _, _, Some(p)) => {
                    (total, how) = (count(p)?, p.int(4));
                    let part = |id| p.int(id).and_then(|n| usize::try_from(n).ok()).ok_or_else(short);
                    let (d, r) = (part(5)?, part(6)?);
                    if r != 0 { return Err(bad("списки не поддерживаются")) }
                    let rest = body.get(d..).ok_or_else(short)?;
                    lev = if levels { body[..d].to_vec() } else { vec![] };
                    let packed = !matches!(p.get(7), Some(Node::Bool(false)));
                    vals = self.unpack(if packed { codec } else { 0 }, rest, raw.checked_sub(d).ok_or_else(short)?)?;
                }
                // an index of pages, or what we do not know
                _ => continue,
            }
            if total > rows - out.len() as u64 { return Err(bad("значений больше, чем строк")) }
            let f = &self.fields[c];
            let mut there = if levels { Some(Hybrid::new(&lev, 1)?) } else { None };
            let mut src = match (how, f.typ) {
                (Some(PLAIN), BOOL) => Of::Bits(&vals, 0), (Some(PLAIN), _) => Of::Plain(In::new(&vals)),
                (Some(RLE), BOOL) => Of::Runs(Hybrid::new(led(&mut In::new(&vals))?, 1)?),
                // a page where all is empty may have nothing at all
                (Some(OLD_DICT | DICT), _) => Of::Dict(Hybrid::new(vals.get(1..).unwrap_or(&[]), vals.first().copied().unwrap_or(0) as u32)?),
                _ => return Err(format!("Parquet: колонка «{}»: кодирование {} не поддерживается", f.name, how.unwrap_or(-1))),
            };
            for _ in 0..total.min(need - out.len() as u64) {
                if let Some(t) = &mut there { if t.next()? == 0 { out.push(Value::Undefined); continue } }
                out.push(match &mut src {
                    Of::Plain(s) => f.plain(s, z)?,
                    Of::Bits(b, at) => { let x = *b.get(*at / 8).ok_or_else(short)? >> (*at % 8) & 1; *at += 1; Value::Bool(x == 1) }
                    Of::Runs(h) => Value::Bool(h.next()? == 1),
                    Of::Dict(h) => { let n = h.next()? as usize; words.as_ref().and_then(|w| w.get(n)).cloned().ok_or_else(|| bad("значения нет в словаре"))? }
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_numbers_go_there_and_back() {
        let mut x = 5u32;
        for width in [1, 3, 8, 13, 20, 32] {
            let v: Vec<u32> = (0..5003).map(|k| { x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345); if k % 100 < 40 { 1 } else { x >> (32 - width) } }).collect();
            let b = hybrid(&v, width);
            let mut h = Hybrid::new(&b, width).unwrap();
            for y in v { assert_eq!(h.next().unwrap(), y) }
        }
    }
    #[test]
    fn snappy_pages() {
        // "abcd", then a copy of 8 from 4 back: it overlaps itself
        assert_eq!(snappy(&[12, 3 << 2, b'a', b'b', b'c', b'd', (8 - 4) << 2 | 1, 4], 100).unwrap(), b"abcdabcdabcd");
        for b in [&[][..], &[12], &[12, 3 << 2, b'a'], &[200, 1, 0, b'a'], &[4, 1, 0], &[4, 0, b'a', 1, 9], &[255, 255, 255, 255, 15, 0, b'a'], &[2, 0, b'a', 63 << 2, 255, 255, 255, 255]] { assert!(snappy(b, 100).is_err(), "{b:?}") }
    }
    #[test]
    fn decimals_of_any_length() {
        for t in ["0", "-1", "0.01", "-123456.78", "79228162514264337593543950.335", "-7922816251426433759354395.0335"] {
            let n: Decimal = t.parse().unwrap();
            for digits in [38, 30] { let mut o = vec![]; if plain(&mut o, Kind::Decimal { digits, scale: 4 }, &Value::Num(n)).is_ok() { assert_eq!(exact(&o, 4).unwrap(), n, "{t}") } else { assert!(digits == 30 && t.len() > 25, "{t}") } }
        }
        assert!(plain(&mut vec![], Kind::Decimal { digits: 9, scale: 2 }, &Value::Num("0.001".parse().unwrap())).is_err());
        assert!(plain(&mut vec![], Kind::Int, &Value::Num("9223372036854775808".parse().unwrap())).is_err());
        assert!(exact(&[127; 16], 0).is_err());
    }
}
