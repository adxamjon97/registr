//! CBOR (RFC 8949): `ЗаписатьCBOR`, `ПрочитатьCBOR`, beside JSON for exchange between bases. A sum stays a decimal number (tag 4) and never becomes binary; dates (tags 0, 1),
//! bytes and identifiers (tag 37) come back as they were. The reader takes from its source only what is there: lengths that lie, depth and the number of things have limits.
use crate::interp::{map_put, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::json::EPOCH;
use crate::lexer::Sym;
use crate::objects::{Key, MapObj, Named, Obj};
use crate::raw::Stream;
use crate::text::Text;
use crate::value::Value;
use crate::wire::{said, thing, Thing};
use crate::zones;
use jiff::tz::TimeZone;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type R<T> = Result<T, String>;
/// How deep things may lie in each other, as JSON writes them.
const DEEP: usize = 200;
/// One text or one piece of bytes; all the things of one value; those of them that hold others: an empty array is one byte there and a hundred here.
const PIECE: u64 = 512 << 20;
const THINGS: usize = 50_000_000;
const BOXES: usize = 5_000_000;
const UUID: &str = "УникальныйИдентификатор";

// ---- writing
fn head(o: &mut Vec<u8>, kind: u8, n: u64) {
    let k = kind << 5;
    match n { 0..=23 => o.push(k | n as u8), 24..=0xFF => o.extend([k | 24, n as u8]), 0x100..=0xFFFF => { o.push(k | 25); o.extend((n as u16).to_be_bytes()) } 0x1_0000..=0xFFFF_FFFF => { o.push(k | 26); o.extend((n as u32).to_be_bytes()) } _ => { o.push(k | 27); o.extend(n.to_be_bytes()) } }
}
/// A whole number; one of more than 64 bits as bytes (tags 2 and 3).
fn whole(o: &mut Vec<u8>, n: i128) {
    let (kind, m) = if n < 0 { (1, (-1 - n) as u128) } else { (0, n as u128) };
    match u64::try_from(m) { Ok(m) => head(o, kind, m), Err(_) => { head(o, 6, 2 + kind as u64); let b = m.to_be_bytes(); let b = &b[(m.leading_zeros() / 8) as usize..]; head(o, 2, b.len() as u64); o.extend(b) } }
}
fn number(o: &mut Vec<u8>, n: Decimal) { let n = n.normalize(); if n.scale() > 0 { head(o, 6, 4); head(o, 4, 2); whole(o, -(n.scale() as i128)) } whole(o, n.mantissa()) }
fn text(o: &mut Vec<u8>, t: &str) { head(o, 3, t.len() as u64); o.extend(t.as_bytes()) }
/// A moment (tag 1); the empty date is no moment, so it is a text (tag 0).
fn date(o: &mut Vec<u8>, z: &TimeZone, d: i64) -> R<()> { if d == 0 { head(o, 6, 0); text(o, "0001-01-01T00:00:00Z") } else { head(o, 6, 1); whole(o, (zones::universal(z, d)? - EPOCH) as i128) } Ok(()) }

// ---- reading
/// Bytes that are in memory, or a stream that is read piece by piece.
struct In<'a> { b: Vec<u8>, at: usize, from: Option<&'a Stream>, /** Bytes of the stream that are not in `b`. */ left: u64 }
impl In<'_> {
    fn left(&self) -> u64 { (self.b.len() - self.at) as u64 + self.left }
    /// The next `n` bytes; more than there is are not even asked for.
    #[inline]
    fn take(&mut self, n: usize) -> R<&[u8]> {
        if self.b.len() - self.at < n { self.fill(n)? }
        self.at += n;
        Ok(&self.b[self.at - n..self.at])
    }
    #[cold]
    fn fill(&mut self, n: usize) -> R<()> {
        let short = || "CBOR: данные кончились раньше времени".to_string();
        if self.left() < n as u64 { return Err(short()) }
        let s = self.from.ok_or_else(short)?;
        self.b.drain(..self.at);
        self.at = 0;
        let more = s.take((n - self.b.len()).max(64 << 10))?;
        self.left = self.left.saturating_sub(more.len() as u64);
        self.b.extend(more);
        if self.b.len() < n { Err(short()) } else { Ok(()) }
    }
    fn byte(&mut self) -> R<u8> { Ok(self.take(1)?[0]) }
}
struct Reader<'a> { src: In<'a>, map: bool, zone: TimeZone, things: usize, boxes: usize, syms: HashMap<Text, Sym> }
/// What a first byte says: the kind and the number after it; `None`: the length is not known, the end is marked.
type Head = (u8, u8, Option<u64>);
fn power(n: Decimal, e: i64) -> Option<Decimal> {
    if n.is_zero() { return Some(Decimal::ZERO) }
    let mut n = n;
    for _ in 0..u32::try_from(e).ok().filter(|e| *e < 40)? { n = n.checked_mul(Decimal::TEN)? }
    Some(n)
}
impl Reader<'_> {
    fn head(&mut self) -> R<Head> {
        let b = self.src.byte()?;
        let (kind, low) = (b >> 5, b & 31);
        let n = match low { 0..=23 => low as u64, 24..=27 => self.src.take(1 << (low - 24))?.iter().fold(0u64, |a, b| a << 8 | *b as u64), 31 if matches!(kind, 2..=5 | 7) => return Ok((kind, low, None)), _ => return Err("CBOR: недопустимый байт".into()) };
        Ok((kind, low, Some(n)))
    }
    /// Texts and bytes, whole or in pieces of the same kind.
    fn bytes(&mut self, kind: u8, n: Option<u64>) -> R<Vec<u8>> {
        let long = || "CBOR: слишком длинная строка".to_string();
        if let Some(n) = n { if n > PIECE { return Err(long()) } return Ok(self.src.take(n as usize)?.to_vec()) }
        let mut all = vec![];
        loop {
            match self.head()? {
                (7, 31, None) => return Ok(all),
                (k, _, Some(n)) if k == kind => {
                    if n > PIECE || all.len() as u64 + n > PIECE { return Err(long()) }
                    let p = self.src.take(n as usize)?;
                    if kind == 3 && std::str::from_utf8(p).is_err() { return Err("CBOR: строка не в UTF-8".into()) }
                    all.extend(p)
                }
                _ => return Err("CBOR: чужая часть внутри строки".into()),
            }
        }
    }
    fn text(&mut self, n: Option<u64>) -> R<Text> {
        if let Some(n) = n.filter(|n| *n <= PIECE) { return Ok(std::str::from_utf8(self.src.take(n as usize)?).map_err(|_| "CBOR: строка не в UTF-8")?.into()) }
        String::from_utf8(self.bytes(3, n)?).map(Into::into).map_err(|_| "CBOR: строка не в UTF-8".into())
    }
    /// How many things are said to come, and whether so many can: each takes a byte at least.
    fn count(&mut self, n: Option<u64>, by: u64) -> R<usize> {
        self.boxes += 1;
        if self.boxes > BOXES { return Err("CBOR: слишком много вложенных значений".into()) }
        match n { None => Ok(0), Some(n) => if n.checked_mul(by).is_none_or(|n| n > self.src.left()) { Err("CBOR: данные кончились раньше времени".into()) } else { Ok(n as usize) } }
    }
    fn value(&mut self, deep: usize) -> R<Value> { let h = self.head()?; self.after(h, deep) }
    fn after(&mut self, h: Head, deep: usize) -> R<Value> {
        self.things += 1;
        if self.things > THINGS { return Err("CBOR: слишком много значений".into()) }
        Ok(match h {
            (0, _, Some(n)) => Value::Num(n.into()), (1, _, Some(n)) => Value::Num(Decimal::from(-1 - n as i128)),
            (2, _, n) => Value::obj(Obj::Bytes(Rc::new(self.bytes(2, n)?))), (3, _, n) => Value::Str(self.text(n)?),
            (4..=6, ..) if deep >= DEEP => return Err(format!("CBOR: вложенность больше {DEEP}")),
            (4, _, n) => self.list(n, deep)?, (5, _, n) => if self.map { self.pairs(n, deep)? } else { self.fields(n, deep)? },
            (6, _, Some(t)) => self.tagged(t, deep)?,
            (7, 20, _) => Value::Bool(false), (7, 21, _) => Value::Bool(true), (7, 22, _) => Value::Null, (7, 23, _) => Value::Undefined,
            (7, low @ 25..=27, Some(n)) => Value::Num(float(low, n)?),
            (7, 31, None) => return Err("CBOR: конец там, где должно быть значение".into()),
            _ => return Err("CBOR: неизвестное простое значение".into()),
        })
    }
    fn list(&mut self, n: Option<u64>, deep: usize) -> R<Value> {
        // room for what is said, but no more than a little on trust
        let mut v = Vec::with_capacity(self.count(n, 1)?.min(4096));
        let mut k = 0;
        while n != Some(k) { let h = self.head()?; if n.is_none() && h == (7, 31, None) { break } v.push(self.after(h, deep + 1)?); k += 1 }
        Ok(Value::obj(Obj::Array(RefCell::new(v))))
    }
    fn pairs(&mut self, n: Option<u64>, deep: usize) -> R<Value> {
        self.count(n, 2)?;
        let mut m = MapObj::default();
        let mut k = 0;
        while n != Some(k) {
            let h = self.head()?;
            if n.is_none() && h == (7, 31, None) { break }
            let name = self.after(h, deep + 1)?;
            if m.index.contains_key(&Key::of(&name)) { return Err(format!("CBOR: ключ «{}» повторяется", name.text().chars().take(100).collect::<String>())) }
            let v = self.value(deep + 1)?;
            map_put(&mut m, name, v);
            k += 1;
        }
        Ok(Value::obj(Obj::Map(RefCell::new(m))))
    }
    fn fields(&mut self, n: Option<u64>, deep: usize) -> R<Value> {
        let mut s: Vec<Named> = Vec::with_capacity(self.count(n, 2)?.min(64));
        let mut seen: HashSet<Text> = HashSet::new();
        let mut k = 0;
        while n != Some(k) {
            let h = self.head()?;
            if n.is_none() && h == (7, 31, None) { break }
            let (3, _, len) = h else { return Err("CBOR: ключ не строка: такие данные читают в соответствие, второй параметр ПрочитатьCBOR: Истина".into()) };
            let name = self.text(len)?;
            // names repeat in every row: each is made once
            let sym = match self.syms.get(&name) { Some(x) => x.clone(), None => {
                if !crate::quick::good(&name) { return Err(format!("Имя «{}» не может быть именем свойства структуры: такие данные читают в соответствие, второй параметр ПрочитатьCBOR: Истина", name.chars().take(100).collect::<String>())) }
                let x = Sym::new(&name);
                if self.syms.len() < 10_000 { self.syms.insert(name, x.clone()); }
                x
            } };
            if if s.len() < 32 { s.iter().any(|x| x.low == sym.low) } else { if seen.is_empty() { seen.extend(s.iter().map(|x| x.low.clone())) } !seen.insert(sym.low.clone()) } { return Err(format!("CBOR: ключ «{}» повторяется", sym.name)) }
            let value = self.value(deep + 1)?;
            s.push(Named { name: sym.name, low: sym.low, value });
            k += 1;
        }
        Ok(Value::obj(Obj::Struct(RefCell::new(s))))
    }
    fn tagged(&mut self, t: u64, deep: usize) -> R<Value> {
        let odd = |what: &str| format!("CBOR: тег {t}: {what}");
        Ok(match t {
            0 => { let (3, _, n) = self.head()? else { return Err(odd("нужна строка")) }; let s = self.text(n)?; Value::Date(self.moment(&s).ok_or_else(|| odd("не дата"))?) }
            1 => { let v = self.value(deep + 1)?; let Value::Num(n) = v else { return Err(odd("нужно число")) }; let d = n.floor().to_i64().and_then(|n| n.checked_add(EPOCH)).filter(|d| (0..315_537_897_600).contains(d)).ok_or_else(|| odd("дата вне допустимых границ"))?; Value::Date(zones::local(&self.zone, d)?) }
            2 | 3 => {
                let (2, _, n) = self.head()? else { return Err(odd("нужны байты")) };
                let b = self.bytes(2, n)?;
                let b: Vec<u8> = b.into_iter().skip_while(|b| *b == 0).collect();
                if b.len() > 12 { return Err(odd("число длиннее 28 цифр")) }
                let n = b.iter().fold(0i128, |a, b| a << 8 | *b as i128);
                Value::Num(Decimal::try_from_i128_with_scale(if t == 3 { -1 - n } else { n }, 0).map_err(|_| odd("число длиннее 28 цифр"))?)
            }
            4 => {
                if self.head()? != (4, 2, Some(2)) { return Err(odd("нужны порядок и мантисса")) }
                let e = match self.head()? { (0, _, Some(n)) => i64::try_from(n).unwrap_or(i64::MAX), (1, _, Some(n)) => i64::try_from(n).map_or(i64::MIN, |n| -1 - n), _ => return Err(odd("порядок не целый")) };
                let Value::Num(m) = self.value(deep + 1)? else { return Err(odd("мантисса не число")) };
                if m.scale() > 0 { return Err(odd("мантисса не целая")) }
                // money is not rounded in silence
                let n = if e >= 0 { power(m, e) } else { let mut m = m.mantissa(); let mut e = e.unsigned_abs(); while e > 28 && m != 0 && m % 10 == 0 { m /= 10; e -= 1 } if m == 0 { Some(Decimal::ZERO) } else { u32::try_from(e).ok().and_then(|e| Decimal::try_from_i128_with_scale(m, e).ok()) } };
                Value::Num(n.ok_or_else(|| odd("число не помещается в 28 цифр"))?)
            }
            5 => return Err(odd("двоичные дроби не поддерживаются")),
            37 => { let (2, _, n) = self.head()? else { return Err(odd("нужны байты")) }; let b = self.bytes(2, n)?; crate::value::uuid(b[..].try_into().map_err(|_| odd("нужно 16 байтов"))?) }
            // what a tag we do not know stands before is itself all the same (RFC 8949, 3.4)
            _ => self.value(deep + 1)?,
        })
    }
    /// RFC 3339; the empty date is the empty one in any zone.
    fn moment(&self, t: &str) -> Option<i64> {
        let b = t.as_bytes();
        if !t.is_ascii() || b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' { return None }
        let n = |a: usize, z: usize| t.get(a..z).filter(|x| x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse::<i64>().ok());
        let (y, mo, d, h, mi, s) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?.min(59));
        if y < 1 || !(1..=12).contains(&mo) || d < 1 || d > crate::value::days_in_month(y, mo) || h > 23 || mi > 59 { return None }
        let local = crate::value::make_date(y, mo, d, h, mi, s);
        let rest = &t[19..];
        let rest = rest.strip_prefix('.').map_or(rest, |r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
        let off = if rest.eq_ignore_ascii_case("z") { 0 } else { let sign = match rest.as_bytes().first()? { b'+' => 1, b'-' => -1, _ => return None }; if rest.len() != 6 || rest.as_bytes()[3] != b':' { return None } let k = t.len() - 6; sign * (n(k + 1, k + 3)? * 3600 + n(k + 4, k + 6)? * 60) };
        if local == 0 { return Some(0) }
        zones::local(&self.zone, (local - off).max(0)).ok()
    }
}
/// Half, single and double precision. What a decimal number cannot be is refused.
fn float(low: u8, n: u64) -> R<Decimal> {
    let bad = || "CBOR: число с плавающей точкой вне границ типа Число".to_string();
    let r = match low {
        25 => { let (e, m) = (n >> 10 & 31, (n & 1023) as f64); let x = match e { 0 => m * 2f64.powi(-24), 31 => f64::INFINITY, e => (m + 1024.0) * 2f64.powi(e as i32 - 25) }; Decimal::from_f64(if n >> 15 == 1 { -x } else { x }) }
        26 => Decimal::from_f32(f32::from_bits(n as u32)), _ => Decimal::from_f64(f64::from_bits(n)),
    };
    r.map(|d| d.normalize()).ok_or_else(bad)
}

struct Ask { name: String, module: Value, extra: Value }
impl Interp {
    fn cbor_write(&self, o: &mut Vec<u8>, z: &TimeZone, v: &Value, name: &str, ask: Option<&Ask>, deep: usize) -> Res<()> {
        if deep > DEEP { return Err("ЗаписатьCBOR: слишком глубокая вложенность, возможно, значение содержит само себя".into()) }
        match v {
            Value::Undefined => return Ok(o.push(0xF7)), Value::Null => return Ok(o.push(0xF6)), Value::Bool(b) => return Ok(o.push(0xF4 | *b as u8)),
            Value::Num(n) => return Ok(number(o, *n)), Value::Str(s) => return Ok(text(o, s)), Value::Date(d) => return Ok(date(o, z, *d)?),
            Value::Sys(k, x) if &**k == UUID => { if let Some(b) = crate::meta::uuid(x) { head(o, 6, 37); head(o, 2, 16); o.extend(b); return Ok(()) } }
            Value::Obj(x) => match &**(if let Obj::Fixed(x) = &**x { x } else { x }) {
                Obj::Bytes(b) => { head(o, 2, b.len() as u64); o.extend(&b[..]); return Ok(()) }
                Obj::Struct(s) => {
                    // a copy: the function that converts values may change it
                    let all = s.borrow().clone();
                    head(o, 5, all.len() as u64);
                    for n in &all { text(o, &n.name); self.cbor_write(o, z, &n.value, &n.name, ask, deep + 1)? }
                    return Ok(())
                }
                Obj::Map(m) => {
                    let all: Vec<_> = m.borrow().items.iter().flatten().cloned().collect();
                    head(o, 5, all.len() as u64);
                    for (k, v) in &all { if matches!(k, Value::Obj(_)) { return Err("ЗаписатьCBOR: ключ соответствия должен быть простым значением".into()) } self.cbor_write(o, z, k, "", None, deep + 1)?; self.cbor_write(o, z, v, if let Value::Str(k) = k { k } else { "" }, ask, deep + 1)? }
                    return Ok(())
                }
                Obj::Array(a) => { let all = a.borrow().clone(); head(o, 4, all.len() as u64); for v in &all { self.cbor_write(o, z, v, "", ask, deep + 1)? } return Ok(()) }
                _ => {}
            },
            _ => {}
        }
        let Some(x) = ask else {
            let t = match v { Value::Obj(o) => o.type_name().to_string(), v => self.text(&self.type_of(v))? };
            return Err(format!("ЗаписатьCBOR: значение типа «{t}» нельзя записать{}. Нужна функция преобразования", if name.is_empty() { String::new() } else { format!(", свойство «{name}»") }).into())
        };
        let mut a = vec![Value::str(name), v.clone(), x.extra.clone(), Value::Bool(false)];
        let r = self.method(&x.module, &Sym::new(&x.name), &mut a)?;
        if truth(&a[3])? { o.push(0xF6); return Ok(()) }
        if r.eq(v) { return Err(format!("ЗаписатьCBOR: функция «{}» вернула то же значение, записать его нельзя", x.name).into()) }
        self.cbor_write(o, z, &r, name, ask, deep + 1)
    }
    pub(crate) fn cbor_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        Some(match low {
            // (Поток, Значение, ИмяФункцииПреобразования, Модуль, ДополнительныеПараметры), as in JSON
            "записатьcbor" | "writecbor" => (|| {
                let Some(Thing::Stream(s)) = thing(need(a, 0)?) else { return Err("ЗаписатьCBOR: нужен поток: ПотокВПамяти или ФайловыйПоток".into()) };
                let name = said(a, 2).map_or(Ok(String::new()), |v| self.text(v))?;
                let ask = if name.is_empty() { None } else { Some(Ask { module: said(a, 3).cloned().ok_or_else(|| Exc::from(format!("Не указан модуль функции «{name}»")))?, name, extra: said(a, 4).cloned().unwrap_or(Value::Undefined) }) };
                let mut o = vec![];
                self.cbor_write(&mut o, &self.session_zone()?, need(a, 1)?, "", ask.as_ref(), 0)?;
                s.write(&o)?;
                Ok(Value::Undefined)
            })(),
            // (Поток или ДвоичныеДанные, ПрочитатьВСоответствие). A stream is left after the value: another one may follow
            "прочитатьcbor" | "readcbor" => (|| {
                let v = need(a, 0)?;
                let map = said(a, 1).map_or(Ok(false), truth)?;
                let zone = self.session_zone()?;
                let with = |src| Reader { src, map, zone, things: 0, boxes: 0, syms: HashMap::new() };
                if let Some(Thing::Stream(s)) = thing(v) {
                    let mut r = with(In { b: vec![], at: 0, from: Some(s), left: s.size()?.saturating_sub(s.at()?) });
                    let x = r.value(0)?;
                    let over = (r.src.b.len() - r.src.at) as u64;
                    if over > 0 { s.seek(s.at()? - over)? }
                    return Ok(x)
                }
                let mut r = with(In { b: self.bytes_of(v)?.to_vec(), at: 0, from: None, left: 0 });
                let x = r.value(0)?;
                if r.src.left() > 0 { return Err("CBOR: после значения есть лишние байты".into()) }
                Ok(x)
            })(),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(b: &[u8], map: bool) -> R<Value> { let mut r = Reader { src: In { b: b.to_vec(), at: 0, from: None, left: 0 }, map, zone: TimeZone::UTC, things: 0, boxes: 0, syms: HashMap::new() }; let v = r.value(0)?; if r.src.left() > 0 { Err("over".into()) } else { Ok(v) } }
    fn hex(t: &str) -> Vec<u8> { (0..t.len() / 2).map(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).unwrap()).collect() }
    /// As the diagnostic notation of the standard.
    fn show(v: &Value) -> String {
        match v {
            Value::Null => "null".into(), Value::Undefined => "undefined".into(), Value::Bool(b) => b.to_string(), Value::Num(n) => n.to_string(), Value::Str(s) => format!("{s:?}"), Value::Date(d) => crate::xml::date_text(*d), Value::Sys(_, x) => format!("u'{x}'"),
            Value::Obj(o) => match &**o {
                Obj::Bytes(b) => format!("h'{}'", crate::value::hex(b)), Obj::Array(a) => format!("[{}]", a.borrow().iter().map(show).collect::<Vec<_>>().join(", ")),
                Obj::Map(m) => format!("{{{}}}", m.borrow().items.iter().flatten().map(|(k, v)| format!("{}: {}", show(k), show(v))).collect::<Vec<_>>().join(", ")), _ => "?".into(),
            },
            _ => "?".into(),
        }
    }
    #[test]
    fn examples_of_the_standard() {
        // RFC 8949, appendix A
        for (b, want) in [
            ("00", "0"), ("01", "1"), ("0a", "10"), ("17", "23"), ("1818", "24"), ("1819", "25"), ("1864", "100"), ("1903e8", "1000"), ("1a000f4240", "1000000"), ("1b000000e8d4a51000", "1000000000000"), ("1bffffffffffffffff", "18446744073709551615"), ("c249010000000000000000", "18446744073709551616"),
            ("3bffffffffffffffff", "-18446744073709551616"), ("c349010000000000000000", "-18446744073709551617"), ("20", "-1"), ("29", "-10"), ("3863", "-100"), ("3903e7", "-1000"),
            ("f90000", "0"), ("f98000", "0"), ("f93c00", "1"), ("fb3ff199999999999a", "1.1"), ("f93e00", "1.5"), ("f97bff", "65504"), ("fa47c35000", "100000"), ("f90001", "0.0000000596046447753906"), ("f90400", "0.00006103515625"), ("f9c400", "-4"), ("fbc010666666666666", "-4.1"),
            ("f4", "false"), ("f5", "true"), ("f6", "null"), ("f7", "undefined"), ("c074323031332d30332d32315432303a30343a30305a", "2013-03-21T20:04:00"), ("c11a514b67b0", "2013-03-21T20:04:00"), ("c1fb41d452d9ec200000", "2013-03-21T20:04:00"), ("d74401020304", "h'01020304'"), ("d818456449455446", "h'6449455446'"),
            ("d82076687474703a2f2f7777772e6578616d706c652e636f6d", "\"http://www.example.com\""), ("40", "h''"), ("4401020304", "h'01020304'"), ("60", "\"\""), ("6161", "\"a\""), ("6449455446", "\"IETF\""), ("62225c", "\"\\\"\\\\\""), ("62c3bc", "\"ü\""), ("63e6b0b4", "\"水\""), ("64f0908591", "\"𐅑\""),
            ("80", "[]"), ("83010203", "[1, 2, 3]"), ("8301820203820405", "[1, [2, 3], [4, 5]]"), ("98190102030405060708090a0b0c0d0e0f101112131415161718181819", "[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25]"), ("a0", "{}"), ("a201020304", "{1: 2, 3: 4}"), ("a26161016162820203", "{\"a\": 1, \"b\": [2, 3]}"), ("826161a161626163", "[\"a\", {\"b\": \"c\"}]"),
            ("5f42010243030405ff", "h'0102030405'"), ("7f657374726561646d696e67ff", "\"streaming\""), ("9fff", "[]"), ("9f018202039f0405ffff", "[1, [2, 3], [4, 5]]"), ("83019f0203ff820405", "[1, [2, 3], [4, 5]]"), ("bf61610161629f0203ffff", "{\"a\": 1, \"b\": [2, 3]}"), ("bf6346756ef563416d7421ff", "{\"Fun\": true, \"Amt\": -2}"),
            // 3.4.4: 273.15; RFC 9562 and tag 37
            ("c48221196ab3", "273.15"), ("c4820319 0fa0".replace(' ', "").leak(), "4000000"), ("d82550f81d4fae7dec11d0a76500a0c91e6bf6", "u'f81d4fae-7dec-11d0-a765-00a0c91e6bf6'"), ("d9d9f701", "1"),
        ] { assert_eq!(read(&hex(b), true).map(|v| show(&v)), Ok(want.into()), "{b}") }
        // not well-formed (appendix F), or more than our numbers hold
        for b in ["", "18", "19 01", "1b01020304050607", "41", "61", "7a00000001", "81", "8200", "a1", "a101", "a2010203", "5f", "5f4100", "9f", "9f01", "bf", "bf01ff", "bf0102", "c0", "1c", "1d", "1e", "1f", "3f", "df", "fc", "fd", "fe", "f800", "f818", "ff", "81ff", "8200ff", "a1ff", "5f00ff", "5f6100ff", "7f4100ff", "5f5f4100ffff", "61ff", "f97c00", "f97e00", "fb7ff0000000000000", "fb7e37e43c8800759c", "f8ff", "f0",
            "9bffffffffffffffff", "bbffffffffffffffff", "5bffffffffffffffff", "7b7fffffffffffffff", "9a7fffffff00", "a20101 0102", "c24d01000000000000000000000000", "c482181d01", "c4823a7fffffff01", "c48201f5", "c40102", "c582200 1", "d82541ff", "c06130", "c074323031332d31332d32315432303a30343a30305a", "c11bffffffffffffffff", "0000"] { let b = b.replace(' ', ""); if b.len() % 2 == 0 { assert!(read(&hex(&b), true).is_err(), "{b}") } }
        // depth: arrays, maps and tags alike
        for k in [0x81u8, 0x9F, 0xC6, 0xBF] { assert!(read(&vec![k; 1_000_000], true).is_err()) }
        let deep = |n: usize| [vec![0x81; n], vec![0]].concat();
        assert!(read(&deep(DEEP), true).is_ok() && read(&deep(DEEP + 1), true).is_err());
        assert!(read(&hex("a0"), false).is_ok() && read(&hex("a10102"), false).is_err() && read(&hex("a2616101614102"), false).is_err() && read(&hex("a163612062f6"), false).is_err());
    }
    #[test]
    fn numbers_and_dates_come_back() {
        for t in ["0", "-1", "0.1", "-273.15", "79228162514264337593543950335", "-79228162514264337593543950335", "0.0000000000000000000000000001", "7.9228162514264337593543950335", "18446744073709551615", "18446744073709551616", "-18446744073709551616", "-18446744073709551617", "4294967296", "1000000.00"] {
            let n: Decimal = t.parse().unwrap();
            let mut o = vec![];
            number(&mut o, n);
            assert!(matches!(read(&o, true), Ok(Value::Num(x)) if x == n), "{t}");
        }
        let mut o = vec![];
        number(&mut o, "273.15".parse().unwrap());
        assert_eq!(o, hex("c48221196ab3"));
        for z in ["UTC", "Asia/Tashkent", "GMT-3"] { let z = zones::named(z).unwrap(); for d in [0, 1, 86_400, 63_900_000_000, 126_227_000_000] { let mut o = vec![]; date(&mut o, &z, d).unwrap(); let mut r = Reader { src: In { b: o, at: 0, from: None, left: 0 }, map: true, zone: z.clone(), things: 0, boxes: 0, syms: HashMap::new() }; if d > 86_400 || d == 0 { assert!(matches!(r.value(0), Ok(Value::Date(x)) if x == d), "{d}") } } }
    }
    #[test]
    fn random_bytes_break_nothing() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
        let good = hex("a66161c48221196ab361629f0203ff6163c11a514b67b06164d82550f81d4fae7dec11d0a76500a0c91e6bf661657f657374726561646d696e67ff6166c249010000000000000000");
        let mut fine = 0;
        for k in 0..300_000 {
            let mut b: Vec<u8> = if k % 2 == 0 { (0..next() % 64).map(|_| next() as u8).collect() } else { good.clone() };
            if k % 2 == 1 { for _ in 0..1 + next() % 3 { let n = b.len() as u64; b[(next() % n) as usize] = next() as u8 } if k % 5 == 0 { b.truncate((next() % 70) as usize) } }
            fine += read(&b, k % 3 != 0).is_ok() as u32;
        }
        assert!(fine > 1000, "{fine}");
    }
}
