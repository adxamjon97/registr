//! JSON: `ЧтениеJSON` and `ЗаписьJSON` token by token, `ПрочитатьJSON` and `ЗаписатьJSON` whole values, dates in three formats.
use crate::text::Text;
use crate::builtins::props;
use crate::files::Code;
use crate::interp::{map_put, truth, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::lexer::Sym;
use crate::objects::{MapObj, Named, Obj};
use crate::stream::{Out, Src};
use crate::value::Value;
use crate::zones;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type R<T> = Result<T, String>;
/// A function of a module that converts values wants the thing it was called from.
const BUSY: &str = "Объект JSON занят: сейчас через него читается или пишется значение";
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Tok { #[default] None, Open(bool), Close(bool), Name(Text), Str(Text), Num(Decimal), Bool(bool), Null, Note(String) }
/// What may come next.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Next { #[default] Value, /** After `[`: a value or the end. */ First, /** After `{`: a name or the end. */ FirstName, Name, After, End }
/// `ЧтениеJSON`. `open` has `true` for an object and `false` for an array.
#[derive(Default)]
pub struct Reader { src: Src, ready: bool, open: Vec<bool>, next: Next, pub now: Tok }
impl Reader {
    pub fn new(src: Src) -> Reader { Reader { src, ready: true, ..Default::default() } }
    fn bad(&self, what: &str) -> String { format!("Ошибка разбора JSON, строка {}: {what}", self.src.line()) }
    fn seen(&self) -> String { self.src.rest().chars().next().map_or("конец текста".into(), |c| format!("«{c}»")) }
    /// The next token; `None` at the end.
    pub fn read(&mut self) -> R<bool> {
        if !self.ready { return Err("Чтение JSON не открыто".into()) }
        self.now = self.token()?;
        Ok(self.now != Tok::None)
    }
    fn token(&mut self) -> R<Tok> {
        loop {
            self.src.space()?;
            let c = self.src.peek()?;
            if c == Some(b'/') { return self.note() }
            match (self.next, c) {
                (Next::End, None) => return Ok(Tok::None),
                (Next::End, _) => return Err(self.bad(&format!("после значения не ожидается {}", self.seen()))),
                (Next::Value, None) if self.open.is_empty() => return Err(self.bad("нет значения")),
                (_, None) => return Err(self.bad(if self.open.last() == Some(&true) { "не закрыт объект, нет «}»" } else { "не закрыт массив, нет «]»" })),
                (Next::After, Some(b',')) => { self.src.skip(1); self.next = if self.open.last() == Some(&true) { Next::Name } else { Next::Value } }
                (Next::After | Next::FirstName, Some(b'}')) if self.open.last() == Some(&true) => return Ok(self.close(true)),
                (Next::After | Next::First, Some(b']')) if self.open.last() == Some(&false) => return Ok(self.close(false)),
                (Next::After, _) => return Err(self.bad(&format!("ожидается «,» или {}, а не {}", if self.open.last() == Some(&true) { "«}»" } else { "«]»" }, self.seen()))),
                (Next::FirstName | Next::Name, Some(b'"' | b'\'')) => {
                    let n = self.string()?;
                    self.src.space()?;
                    if self.src.peek()? != Some(b':') { return Err(self.bad(&format!("после имени «{n}» ожидается «:», а не {}", self.seen()))) }
                    self.src.skip(1);
                    self.next = Next::Value;
                    return Ok(Tok::Name(n.into()));
                }
                (Next::FirstName | Next::Name, _) => return Err(self.bad(&format!("ожидается имя свойства в кавычках, а не {}", self.seen()))),
                (Next::Value | Next::First, Some(c)) => return self.value(c),
            }
        }
    }
    fn close(&mut self, object: bool) -> Tok { self.src.skip(1); self.open.pop(); self.done(); Tok::Close(object) }
    fn done(&mut self) { self.next = if self.open.is_empty() { Next::End } else { Next::After } }
    fn note(&mut self) -> R<Tok> {
        let (end, over) = if self.src.starts("/*")? { ("*/", 2) } else if self.src.starts("//")? { ("\n", 0) } else { return Err(self.bad("не ожидается «/»")) };
        let n = match self.src.find(end)? { Some(n) => n, None if over == 0 => self.src.rest().len(), None => return Err(self.bad("не закрыт комментарий")) };
        let t = self.src.take(n)[2..].to_string();
        self.src.skip(over);
        Ok(Tok::Note(t))
    }
    fn value(&mut self, c: u8) -> R<Tok> {
        let t = match c {
            b'{' | b'[' => { self.src.skip(1); self.open.push(c == b'{'); self.next = if c == b'{' { Next::FirstName } else { Next::First }; return Ok(Tok::Open(c == b'{')) }
            b'"' | b'\'' => Tok::Str(self.string()?.into()),
            _ => {
                let (n, _) = self.src.until(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.')))?;
                let w = &self.src.rest()[..n];
                let t = match w { "true" => Tok::Bool(true), "false" => Tok::Bool(false), "null" => Tok::Null, _ => match number(w) { Some(n) => Tok::Num(n), None => return Err(self.bad(&if n == 0 { format!("ожидается значение, а не {}", self.seen()) } else { format!("неизвестное значение «{w}»") })) } };
                self.src.skip(n);
                t
            }
        };
        self.done();
        Ok(t)
    }
    fn string(&mut self) -> R<String> {
        let q = self.src.peek()?.unwrap_or(b'"');
        self.src.skip(1);
        let mut out = String::new();
        loop {
            let (n, found) = self.src.until(|b| b == q || b == b'\\' || b < 0x20)?;
            if !found { return Err(self.bad("не закрыта строка")) }
            out.push_str(self.src.take(n));
            match self.src.peek()? {
                Some(b) if b == q => { self.src.skip(1); return Ok(out) }
                Some(b'\\') => {
                    self.src.skip(1);
                    let c = self.src.peek()?.ok_or("Ошибка разбора JSON: не закрыта строка")?;
                    out.push(match c {
                        b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}', b'"' | b'\'' | b'\\' | b'/' => c as char,
                        b'u' => {
                            let mut u = self.unit(1)?;
                            // two halves of one sign
                            if (0xD800..0xDC00).contains(&u) && self.src.have(11)? && self.src.rest().get(5..7) == Some("\\u") {
                                let low = self.unit(7)?;
                                if (0xDC00..0xE000).contains(&low) { u = 0x10000 + ((u - 0xD800) << 10) + (low - 0xDC00); self.src.skip(6) }
                            }
                            self.src.skip(4);
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        _ => return Err(self.bad("неверный знак после «\\»")),
                    });
                    self.src.skip(1);
                }
                _ => return Err(self.bad("управляющий символ внутри строки, его пишут как \\n или \\u000A")),
            }
        }
    }
    /// Four hexadecimal digits, so many bytes from here.
    fn unit(&mut self, from: usize) -> R<u32> {
        self.src.have(from + 4)?;
        self.src.rest().get(from..from + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| self.bad("после \\u нужны четыре шестнадцатеричные цифры"))
    }
    /// Over the current value with all that is in it.
    fn skip(&mut self) -> R<()> {
        if matches!(self.now, Tok::None) && !self.read()? { return Ok(()) }
        if matches!(self.now, Tok::Name(_)) { self.read()?; }
        if !matches!(self.now, Tok::Open(_)) { return Ok(()) }
        let deep = self.open.len();
        while self.open.len() >= deep { if !self.read()? { break } }
        Ok(())
    }
}
/// By the rules of JSON; a number longer than ours is rounded.
fn number(w: &str) -> Option<Decimal> {
    let b = w.strip_prefix('-').unwrap_or(w);
    let (m, e) = b.split_once(['e', 'E']).unwrap_or((b, "0"));
    let (i, f) = m.split_once('.').unwrap_or((m, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(i) || i.len() > 1 && i.starts_with('0') || !digits(f) || !digits(e.strip_prefix(['+', '-']).unwrap_or(e)) { return None }
    let n = w.parse().ok().or_else(|| Decimal::from_scientific(w).ok()).or_else(|| w.parse::<f64>().ok().and_then(Decimal::from_f64))?;
    Some(if m.contains('.') { n.normalize() } else { n })
}

/// `ПараметрыЗаписиJSON`
#[derive(Clone)]
struct Look { line: &'static str, indent: String, quote: char, ascii: u8, angles: bool, lines: bool, amp: bool, single: bool, slash: bool }
impl Default for Look { fn default() -> Look { Look { line: "\n", indent: String::new(), quote: '"', ascii: 0, angles: false, lines: true, amp: false, single: false, slash: false } } }
/// `ЗаписьJSON`. `open`: an object or an array, and how many things it has.
#[derive(Default)]
pub struct Writer { out: Out, ready: bool, look: Look, open: Vec<(bool, usize)>, /** A name waits for its value. */ named: bool, done: bool, /** `ПроверятьСтруктуру` turned off. */ free: bool }
impl Writer {
    fn new(out: Out, look: Look) -> Writer { Writer { out, look, ready: true, ..Default::default() } }
    fn line(&mut self) { if !self.look.line.is_empty() { self.out.text += self.look.line; for _ in 0..self.open.len() { self.out.text += &self.look.indent } } }
    /// Before a value or a name.
    fn begin(&mut self, name: bool) -> R<()> {
        if !self.ready { return Err("Запись JSON не открыта".into()) }
        if !self.free {
            match self.open.last() {
                _ if name && self.named => return Err("Запись JSON: после имени свойства нужно значение".into()),
                Some((true, _)) if !name && !self.named => return Err("Запись JSON: внутри объекта сначала нужно имя свойства".into()),
                Some((false, _)) | None if name => return Err("Запись JSON: имя свойства можно записать только внутри объекта".into()),
                None if self.done => return Err("Запись JSON: значение уже записано, второго рядом с ним быть не может".into()),
                _ => {}
            }
        }
        if !std::mem::take(&mut self.named) && !self.open.is_empty() {
            let Some(last) = self.open.last_mut() else { return Ok(()) };
            last.1 += 1;
            if last.1 > 1 { self.out.text.push(',') }
            self.line();
        }
        self.out.flush(false)
    }
    pub fn start(&mut self, object: bool) -> R<()> { self.begin(false)?; self.out.text.push(if object { '{' } else { '[' }); self.open.push((object, 0)); Ok(()) }
    pub fn end(&mut self, object: bool) -> R<()> {
        if self.named || self.open.last().is_none_or(|o| o.0 != object) { return Err(format!("Запись JSON: здесь нельзя закончить {}", if object { "объект" } else { "массив" })) }
        let n = self.open.pop().map_or(0, |o| o.1);
        if n > 0 { self.line() }
        self.out.text.push(if object { '}' } else { ']' });
        self.done = self.open.is_empty();
        Ok(())
    }
    pub fn name(&mut self, n: &str) -> R<()> { self.begin(true)?; self.quoted(n); self.out.text += if self.look.line.is_empty() { ":" } else { ": " }; self.named = true; Ok(()) }
    fn plain(&mut self, t: &str) -> R<()> { self.begin(false)?; self.out.text += t; self.done = self.open.is_empty(); Ok(()) }
    fn string(&mut self, t: &str) -> R<()> { self.begin(false)?; self.quoted(t); self.done = self.open.is_empty(); Ok(()) }
    fn quoted(&mut self, t: &str) {
        let (l, o) = (&self.look, &mut self.out.text);
        o.push(l.quote);
        for c in t.chars() {
            let code = match c {
                '\\' => { o.push_str("\\\\"); continue } '\n' => { o.push_str("\\n"); continue } '\r' => { o.push_str("\\r"); continue } '\t' => { o.push_str("\\t"); continue } '\u{8}' => { o.push_str("\\b"); continue } '\u{c}' => { o.push_str("\\f"); continue }
                c if c == l.quote && !(c == '\'' && l.single) => { o.push('\\'); o.push(c); continue }
                '/' if l.slash => { o.push_str("\\/"); continue }
                c if c < ' ' || c == '\u{7f}' => true,
                '<' | '>' => l.angles, '&' => l.amp, '\'' => l.single, '\u{2028}' | '\u{2029}' => l.lines,
                c => match l.ascii { 1 => !c.is_ascii(), 2 => c > '\u{ffff}', _ => false },
            };
            if code { for u in c.encode_utf16(&mut [0; 2]) { o.push_str(&format!("\\u{u:04X}")) } } else { o.push(c) }
        }
        o.push(l.quote);
    }
}

/// How dates are written: ISO, JavaScript, Microsoft; local, local with the shift, universal.
#[derive(Clone, Copy, Default)]
struct Dates { format: u8, kind: u8 }
pub(crate) const EPOCH: i64 = 62_135_596_800;
fn shift_text(s: i64, colon: bool) -> String { format!("{}{:02}{}{:02}", if s < 0 { '-' } else { '+' }, s.abs() / 3600, if colon { ":" } else { "" }, s.abs() / 60 % 60) }
/// `+05:00`, `+0500`, `+05`, `Z`: seconds.
fn shift(t: &str) -> Option<i64> {
    if t.eq_ignore_ascii_case("z") { return Some(0) }
    let (sign, d) = if let Some(d) = t.strip_prefix('+') { (1, d) } else { (-1, t.strip_prefix('-')?) };
    let d: String = d.chars().filter(|c| *c != ':').collect();
    if !matches!(d.len(), 2 | 4) || !d.bytes().all(|b| b.is_ascii_digit()) { return None }
    let n = |a: usize, b: usize| d.get(a..b).map_or(Some(0), |x| x.parse::<i64>().ok());
    Some(sign * (n(0, 2)? * 3600 + n(2, 4)? * 60))
}
fn word<'a>(v: &'a Value, of: &str) -> Res<&'a str> { match v { Value::Sys(t, x) if &**t == of => Ok(x), _ => Err(format!("Нужно значение перечисления {of}").into()) } }
fn date_format(v: &Value) -> Res<u8> { Ok(match word(v, "ФорматДатыJSON")? { "ISO" => 0, "JavaScript" => 1, _ => 2 }) }
fn date_kind(v: &Value) -> Res<u8> { Ok(match word(v, "ВариантЗаписиДатыJSON")? { "ЛокальнаяДата" => 0, "ЛокальнаяДатаСоСмещением" => 1, _ => 2 }) }

/// Whom to ask about each value.
struct Ask { name: String, module: Value, extra: Value }
/// Settings of `ПрочитатьJSON`.
struct Read { map: bool, dates: Vec<String>, format: u8, ask: Option<Ask>, only: Vec<String>, deep: usize }
enum Box_ { Map(MapObj), Struct(Vec<Named>, HashMap<Text, usize>), Array(Vec<Value>) }

impl Interp {
    fn json_date_text(&self, d: i64, how: Dates) -> Res<String> {
        let z = self.session_zone()?;
        let u = if how.format > 0 || how.kind > 0 { zones::universal(&z, d)? } else { d };
        let off = d - u;
        let iso = |d: i64| crate::xml::date_text(d);
        Ok(match (how.format, how.kind) {
            (0, 0) => iso(d), (0, 1) => iso(d) + &shift_text(off, true), (0, _) => iso(u) + "Z",
            (1, _) => format!("new Date({})", (u - EPOCH) * 1000),
            (_, k) => format!("/Date({}{})/", (u - EPOCH) * 1000, if k == 1 { shift_text(off, false) } else { String::new() }),
        })
    }
    fn json_date(&self, t: &str, format: u8) -> Res<i64> {
        let bad = || Exc::from(format!("Не дата в формате {}: «{t}»", ["ISO", "JavaScript", "Microsoft"][format as usize]));
        let s = t.trim();
        if format == 0 {
            // 2026-12-25, …T10:00, …:15, .123, Z or +05:00
            if s.is_empty() || !s.is_ascii() || s.len() < 10 { return Err(bad()) }
            let (day, time) = s.split_at(10);
            let digits = |t: &str, by: char, n: usize| -> Option<Vec<i64>> { let v = t.split(by).map(|x| if x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<Vec<i64>>>()?; (v.len() == n).then_some(v) };
            let v = digits(day, '-', 3).ok_or_else(bad)?;
            let (mut c, mut off) = (vec![0, 0, 0], None);
            if !time.is_empty() {
                let r = time.strip_prefix(['T', 't', ' ']).ok_or_else(bad)?;
                let end = r.find(['Z', 'z', '+', '-']).unwrap_or(r.len());
                if end < r.len() { off = Some(shift(&r[end..]).ok_or_else(bad)?) }
                let r = r[..end].split('.').next().unwrap_or("");
                c = digits(r, ':', 3).or_else(|| digits(r, ':', 2)).ok_or_else(bad)?;
                c.resize(3, 0);
            }
            let d = if v == [1, 1, 1] { crate::value::make_date(1, 1, 1, c[0], c[1], c[2]) } else { crate::value::parse_date(&format!("{:04}{:02}{:02}{:02}{:02}{:02}", v[0], v[1], v[2], c[0], c[1], c[2])).ok_or_else(bad)? };
            return Ok(match off { Some(o) => zones::local(&self.session_zone()?, (d - o).max(0))?, None => d });
        }
        let inner = if format == 1 { s.strip_prefix("new Date(").and_then(|x| x.trim_end_matches(';').strip_suffix(')')) } else { s.trim_matches(['/', '\\']).strip_prefix("Date(").and_then(|x| x.strip_suffix(')')) }.ok_or_else(bad)?;
        // the shift says where it was written, the moment is known without it
        let end = inner[1.min(inner.len())..].find(['+', '-']).map_or(inner.len(), |i| i + 1);
        let ms: i64 = inner[..end].trim().parse().map_err(|_| bad())?;
        Ok(zones::local(&self.session_zone()?, ms.div_euclid(1000).saturating_add(EPOCH).max(0))?)
    }
    fn json_names(&self, v: Option<&Value>) -> Res<Vec<String>> {
        Ok(match v {
            None | Some(Value::Undefined) => vec![],
            Some(Value::Obj(o)) => { let o = if let Obj::Fixed(x) = &**o { x } else { o }; let Obj::Array(a) = &**o else { return Err("Имена свойств: нужна строка или массив".into()) }; a.borrow().iter().map(|v| self.text(v)).collect::<Res<_>>()? }
            Some(v) => self.text(v)?.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        })
    }
    fn json_ask(&self, a: &[Value], i: usize) -> Res<Option<Ask>> {
        let name = given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| self.text(v))?;
        if name.is_empty() { return Ok(None) }
        Ok(Some(Ask { module: given(a, i + 1).filter(|v| !matches!(v, Value::Undefined)).cloned().ok_or_else(|| Exc::from(format!("Не указан модуль функции «{name}»")))?, name, extra: given(a, i + 2).cloned().unwrap_or(Value::Undefined) }))
    }
    /// What `ПрочитатьJSON` takes after the reader.
    fn read_settings(&self, a: &[Value], i: usize) -> Res<Read> {
        Ok(Read {
            map: given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(false), truth)?, dates: self.json_names(given(a, i + 1))?,
            format: given(a, i + 2).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(0), date_format)?, ask: self.json_ask(a, i + 3)?, only: self.json_names(given(a, i + 6))?,
            deep: given(a, i + 7).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(500), crate::interp::idx)?,
        })
    }
    /// The value the reader stands at, or the next one.
    fn json_value(&self, r: &mut Reader, how: &Read) -> Res<Value> {
        while matches!(r.now, Tok::None | Tok::Name(_) | Tok::Note(_)) { if !r.read()? { return Ok(Value::Undefined) } }
        let mut open: Vec<(Box_, Option<Text>)> = vec![];
        // names repeat in every row: each is made once
        let mut syms: HashMap<Text, Sym> = HashMap::new();
        loop {
            let mut v = match std::mem::take(&mut r.now) {
                Tok::Open(o) => {
                    if open.len() >= how.deep { return Err(r.bad(&format!("вложенность больше {}", how.deep)).into()) }
                    open.push((if !o { Box_::Array(vec![]) } else if how.map { Box_::Map(MapObj::default()) } else { Box_::Struct(vec![], HashMap::new()) }, None));
                    r.read()?;
                    continue;
                }
                Tok::Name(n) => { if let Some(o) = open.last_mut() { o.1 = Some(n) } r.read()?; continue }
                Tok::Note(_) => { r.read()?; continue }
                Tok::Close(_) => match open.pop() { Some((Box_::Array(a), _)) => Value::obj(Obj::Array(RefCell::new(a))), Some((Box_::Map(m), _)) => Value::obj(Obj::Map(RefCell::new(m))), Some((Box_::Struct(s, _), _)) => Value::obj(Obj::Struct(RefCell::new(s))), None => return Err(r.bad("здесь нет значения").into()) },
                Tok::Str(s) => Value::Str(s), Tok::Num(n) => Value::Num(n), Tok::Bool(b) => Value::Bool(b), Tok::Null => Value::Undefined,
                Tok::None => return Err(r.bad("неожиданный конец текста").into()),
            };
            let name = open.last_mut().and_then(|o| o.1.take());
            if let Some(n) = &name {
                if how.dates.iter().any(|d| **d == **n) { v = match &v { Value::Str(s) if s.trim().is_empty() => Value::Date(0), Value::Str(s) => Value::Date(self.json_date(s, how.format)?), Value::Undefined => v, _ => return Err(format!("Свойство «{n}»: дата должна быть строкой").into()) } }
            }
            if let Some(ask) = how.ask.as_ref().filter(|_| how.only.is_empty() || name.as_ref().is_some_and(|n| how.only.iter().any(|o| **o == **n))) {
                // a function that gives nothing back for a value leaves it as it was read
                v = match self.call_method(&ask.module, &ask.name, vec![name.clone().map_or(Value::Undefined, Value::Str), v.clone(), ask.extra.clone()])? { Value::Undefined => v, x => x };
            }
            match open.last_mut() {
                None => {
                    // after the value of the whole text there is nothing else
                    if r.open.is_empty() { while r.token()? != Tok::None {} }
                    return Ok(v);
                }
                Some((Box_::Array(a), _)) => a.push(v),
                Some((Box_::Map(m), _)) => map_put(m, name.map_or(Value::Undefined, Value::Str), v),
                Some((Box_::Struct(s, at), _)) => {
                    let n = name.unwrap_or_else(|| "".into());
                    let k = match syms.get(&n) { Some(k) => k, None => {
                        if !n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') || !n.chars().all(|c| c.is_alphanumeric() || c == '_') { return Err(format!("Имя «{n}» не может быть именем свойства структуры: такой JSON читают в соответствие, второй параметр ПрочитатьJSON: Истина").into()) }
                        syms.entry(n.clone()).or_insert(Sym::new(&n))
                    } };
                    // a name that comes twice leaves the last value
                    match at.get(&k.low) { Some(i) => s[*i].value = v, None => { at.insert(k.low.clone(), s.len()); s.push(Named { name: k.name.clone(), low: k.low.clone(), value: v }) } }
                }
            }
            r.read()?;
        }
    }
    fn json_write(&self, w: &mut Writer, v: &Value, name: &str, dates: Dates, lists: bool, ask: Option<&Ask>, deep: usize) -> Res<()> {
        if deep > 200 { return Err("ЗаписатьJSON: слишком глубокая вложенность, возможно, значение содержит само себя".into()) }
        match v {
            Value::Str(s) => return Ok(w.string(s)?), Value::Num(n) => return Ok(w.plain(&n.normalize().to_string())?), Value::Bool(b) => return Ok(w.plain(if *b { "true" } else { "false" })?),
            Value::Undefined | Value::Null => return Ok(w.plain("null")?), Value::Date(d) => return Ok(w.string(&self.json_date_text(*d, dates)?)?),
            Value::Obj(o) => {
                let o = if let Obj::Fixed(x) = &**o { x } else { o };
                match &**o {
                    Obj::Struct(s) => {
                        w.start(true)?;
                        // a copy: the function that converts values may change it
                        let all = s.borrow().clone();
                        for n in &all { w.name(&n.name)?; self.json_write(w, &n.value, &n.name, dates, lists, ask, deep + 1)? }
                        return Ok(w.end(true)?);
                    }
                    Obj::Map(m) => {
                        w.start(true)?;
                        let all: Vec<_> = m.borrow().items.iter().flatten().cloned().collect();
                        for (k, v) in &all { let Value::Str(k) = k else { return Err(format!("ЗаписатьJSON: ключ соответствия должен быть строкой, а не «{}»", k.text()).into()) }; w.name(k)?; self.json_write(w, v, k, dates, lists, ask, deep + 1)? }
                        return Ok(w.end(true)?);
                    }
                    Obj::Array(a) => {
                        w.start(lists)?;
                        let all = a.borrow().clone();
                        for (i, v) in all.iter().enumerate() { if lists { w.name(&i.to_string())? } self.json_write(w, v, "", dates, lists, ask, deep + 1)? }
                        return Ok(w.end(lists)?);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        let Some(x) = ask else {
            let t = match v { Value::Obj(o) => o.type_name().to_string(), v => self.text(&self.type_of(v))? };
            return Err(format!("ЗаписатьJSON: значение типа «{t}» нельзя записать{}. Нужна функция преобразования", if name.is_empty() { String::new() } else { format!(", свойство «{name}»") }).into())
        };
        let mut a = vec![Value::str(name), v.clone(), x.extra.clone(), Value::Bool(false)];
        let r = self.method(&x.module, &Sym::new(&x.name), &mut a)?;
        // refused: nothing can stand here, so it is empty
        if truth(&a[3])? { return Ok(w.plain("null")?) }
        if matches!(&r, Value::Obj(o) if matches!(v, Value::Obj(p) if Rc::ptr_eq(o, p))) || r.eq(v) { return Err(format!("ЗаписатьJSON: функция «{}» вернула то же значение, записать его нельзя", x.name).into()) }
        self.json_write(w, &r, name, dates, lists, ask, deep + 1)
    }
    /// `НастройкиСериализацииJSON`
    fn write_settings(&self, v: Option<&Value>) -> Res<(Dates, bool)> {
        let Some(v) = v.filter(|v| !matches!(v, Value::Undefined)) else { return Ok((Dates::default(), false)) };
        if !matches!(v, Value::Obj(o) if matches!(&**o, Obj::Props("НастройкиСериализацииJSON", _))) { return Err("Нужны НастройкиСериализацииJSON".into()) }
        Ok((Dates { format: date_format(&self.get(v, "форматсериализациидаты")?)?, kind: date_kind(&self.get(v, "вариантзаписидаты")?)? }, truth(&self.get(v, "сериализовыватьмассивыкакобъекты")?)?))
    }
    fn json_look(&self, v: Option<&Value>, file: bool) -> Res<Look> {
        let mut l = Look::default();
        let auto = if file && cfg!(windows) { "\r\n" } else { "\n" };
        l.line = auto;
        let Some(v) = v.filter(|v| !matches!(v, Value::Undefined)) else { return Ok(l) };
        if !matches!(v, Value::Obj(o) if matches!(&**o, Obj::Props("ПараметрыЗаписиJSON", _))) { return Err("Нужны ПараметрыЗаписиJSON".into()) }
        let on = |n: &str| self.get(v, n).and_then(|v| truth(&v));
        l.line = match word(&self.get(v, "переносстрок")?, "ПереносСтрокJSON")? { "Нет" => "", "Unix" => "\n", "Windows" => "\r\n", _ => auto };
        l.indent = self.text(&self.get(v, "символыотступа")?)?;
        l.quote = if on("использоватьдвойныекавычки")? { '"' } else { '\'' };
        l.ascii = match word(&self.get(v, "экранированиесимволов")?, "ЭкранированиеСимволовJSON")? { "Нет" => 0, "СимволыВнеASCII" => 1, _ => 2 };
        (l.angles, l.lines, l.amp, l.single, l.slash) = (on("экранироватьугловыескобки")?, on("экранироватьразделителистрок")?, on("экранироватьамперсанд")?, on("экранироватьодинарныекавычки")?, on("экранироватьслеш")?);
        Ok(l)
    }
    /// Constructors of what JSON needs.
    pub(crate) fn json_new(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let e = |t: &str, v: &str| Value::Sys(t.into(), v.into());
        let or = |i: usize, d: Value| given(a, i).filter(|v| !matches!(v, Value::Undefined)).cloned().unwrap_or(d);
        Ok(Some(match low {
            "чтениеjson" | "jsonreader" => Value::obj(Obj::JsonReader(Default::default())),
            "записьjson" | "jsonwriter" => Value::obj(Obj::JsonWriter(Default::default())),
            "параметрызаписиjson" | "jsonwritersettings" => {
                let v = vec![("ПереносСтрок", or(0, e("ПереносСтрокJSON", "Авто"))), ("СимволыОтступа", or(1, Value::str(""))), ("ИспользоватьДвойныеКавычки", or(2, Value::Bool(true))), ("ЭкранированиеСимволов", or(3, e("ЭкранированиеСимволовJSON", "Нет"))), ("ЭкранироватьУгловыеСкобки", or(4, Value::Bool(false))),
                    ("ЭкранироватьРазделителиСтрок", or(5, Value::Bool(true))), ("ЭкранироватьАмперсанд", or(6, Value::Bool(false))), ("ЭкранироватьОдинарныеКавычки", or(7, Value::Bool(false))), ("ЭкранироватьСлеш", or(8, Value::Bool(false)))];
                let p = props("ПараметрыЗаписиJSON", v)?;
                // a wrong one is an error here, not when something is written
                self.json_look(Some(&p), false)?;
                p
            }
            "настройкисериализацииjson" | "jsonserializersettings" => props("НастройкиСериализацииJSON", vec![("ФорматСериализацииДаты", e("ФорматДатыJSON", "ISO")), ("ВариантЗаписиДаты", e("ВариантЗаписиДатыJSON", "ЛокальнаяДата")), ("СериализовыватьМассивыКакОбъекты", Value::Bool(false))])?,
            _ => return Ok(None),
        }))
    }
    pub(crate) fn json_get(&self, r: &RefCell<Reader>, low: &str) -> Res<Option<Value>> {
        let r = r.try_borrow().map_err(|_| BUSY)?;
        Ok(Some(match low {
            "типтекущегозначения" | "currentvaluetype" => Value::Sys("ТипЗначенияJSON".into(), match r.now { Tok::None => "Ничего", Tok::Open(true) => "НачалоОбъекта", Tok::Open(_) => "НачалоМассива", Tok::Close(true) => "КонецОбъекта", Tok::Close(_) => "КонецМассива", Tok::Name(_) => "ИмяСвойства", Tok::Str(_) => "Строка", Tok::Num(_) => "Число", Tok::Bool(_) => "Булево", Tok::Null => "Null", Tok::Note(_) => "Комментарий" }.into()),
            "текущеезначение" | "currentvalue" => match &r.now { Tok::Name(s) | Tok::Str(s) => Value::Str(s.clone()), Tok::Num(n) => Value::Num(*n), Tok::Bool(b) => Value::Bool(*b), Tok::Null => Value::Undefined, Tok::Note(t) => Value::str(t), _ => return Err("Текущее значение JSON не может быть получено: здесь не значение и не имя свойства".into()) },
            _ => return Ok(None),
        }))
    }
    pub(crate) fn json_read_call(&self, r: &RefCell<Reader>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let mut r = r.try_borrow_mut().map_err(|_| BUSY)?;
        Ok(Some(match low {
            "установитьстроку" | "setstring" => { *r = Reader::new(Src::text(&self.text(need(a, 0)?)?)); Value::Undefined }
            "открытьфайл" | "openfile" => { let c = self.code(given(a, 1))?; *r = Reader::new(Src::file(&self.text(need(a, 0)?)?, |_| Ok(c))?); Value::Undefined }
            "открытьпоток" | "openstream" => { let code = self.code(given(a, 1))?; let bytes = self.bytes_of(need(a, 0)?)?; *r = Reader::new(Src::text(&crate::files::decode(&bytes, code))); Value::Undefined }
            "прочитать" | "read" => Value::Bool(r.read()?),
            "пропустить" | "skip" => { r.skip()?; Value::Bool(r.now != Tok::None) }
            "закрыть" | "close" => { *r = Reader::default(); Value::Undefined }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn json_write_call(&self, w: &RefCell<Writer>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let mut w = w.try_borrow_mut().map_err(|_| BUSY)?;
        let w = &mut *w;
        match low {
            "установитьстроку" | "setstring" => *w = Writer { free: w.free, ..Writer::new(Out::default(), self.json_look(given(a, 0), false)?) },
            // name, encoding, whether the mark of the encoding goes first, how it looks
            "открытьфайл" | "openfile" => { let c = self.code(given(a, 1))?; let mark = given(a, 2).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(false), truth)?; let look = self.json_look(given(a, 3), true)?; *w = Writer { free: w.free, ..Writer::new(Out::file(&self.text(need(a, 0)?)?, if c == Code::Utf8 { Code::Utf8Bare } else { c }, mark)?, look) } }
            "открытьпоток" | "openstream" => { let c = self.code(given(a, 1))?; let mark = given(a, 2).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(false), truth)?; let look = self.json_look(given(a, 3), true)?; *w = Writer { free: w.free, ..Writer::new(Out::stream(self.source(need(a, 0)?)?.0, if c == Code::Utf8 { Code::Utf8Bare } else { c }, mark)?, look) } }
            "записатьначалообъекта" | "writestartobject" => w.start(true)?, "записатьконецобъекта" | "writeendobject" => w.end(true)?,
            "записатьначаломассива" | "writestartarray" => w.start(false)?, "записатьконецмассива" | "writeendarray" => w.end(false)?,
            "записатьимясвойства" | "writepropertyname" => w.name(&self.text(need(a, 0)?)?)?,
            "записатьзначение" | "writevalue" => match need(a, 0)? {
                Value::Num(n) if given(a, 1).map_or(Ok(false), truth)? => { let t = format!("{:e}", n.to_f64().unwrap_or(0.0)); w.plain(&t)? }
                v @ (Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Undefined | Value::Null) => self.json_write(w, v, "", Dates::default(), false, None, 0)?,
                v => return Err(format!("ЗаписатьЗначение: можно записать строку, число, булево или Неопределено, а не «{}». Для других значений есть ЗаписатьJSON", self.text(&self.type_of(v))?).into()),
            },
            "записатьбезобработки" | "writeraw" => { if !w.ready { return Err("Запись JSON не открыта".into()) } let t = self.text(need(a, 0)?)?; w.out.text += &t }
            "закрыть" | "close" => {
                if !w.ready { return Err("Запись JSON не открыта".into()) }
                let w = std::mem::take(w);
                if !w.free && (!w.open.is_empty() || w.named) { return Err("Запись JSON: не закрыт объект или массив".into()) }
                return Ok(Some(w.out.close()?.map_or(Value::Undefined, |t| Value::str(&t))));
            }
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
    /// `ПроверятьСтруктуру`
    pub(crate) fn json_checks(&self, w: &RefCell<Writer>, set: Option<bool>) -> bool { let Ok(mut w) = w.try_borrow_mut() else { return true }; if let Some(x) = set { w.free = !x } !w.free }
    /// Functions of the global context.
    pub(crate) fn json_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let date = |i: usize| match need(a, i)? { Value::Date(d) => Ok(*d), _ => Err(Exc::from("Неверный тип параметра: нужна дата")) };
        let r = || -> Res<Option<Value>> {
            Ok(Some(match low {
                "прочитатьjson" | "readjson" => {
                    let how = self.read_settings(a, 1)?;
                    let Value::Obj(o) = need(a, 0)? else { return Err("ПрочитатьJSON: нужно ЧтениеJSON".into()) };
                    let Obj::JsonReader(r) = &**o else { return Err("ПрочитатьJSON: нужно ЧтениеJSON".into()) };
                    let mut r = r.try_borrow_mut().map_err(|_| BUSY)?;
                    self.json_value(&mut r, &how)?
                }
                "прочитатьзначениеjson" | "readjsonvalue" => {
                    let how = self.read_settings(a, 1)?;
                    let mut r = Reader::new(Src::text(&self.text(need(a, 0)?)?));
                    let v = self.json_value(&mut r, &how)?;
                    while r.read()? {}
                    v
                }
                "записатьjson" | "writejson" => {
                    let Value::Obj(o) = need(a, 0)? else { return Err("ЗаписатьJSON: нужна ЗаписьJSON".into()) };
                    let Obj::JsonWriter(w) = &**o else { return Err("ЗаписатьJSON: нужна ЗаписьJSON".into()) };
                    let (dates, lists) = self.write_settings(given(a, 2))?;
                    let ask = self.json_ask(a, 3)?;
                    let mut w = w.try_borrow_mut().map_err(|_| BUSY)?;
                    self.json_write(&mut w, need(a, 1)?, "", dates, lists, ask.as_ref(), 0)?;
                    Value::Undefined
                }
                "записатьзначениеjson" | "writejsonvalue" => {
                    let (dates, lists) = self.write_settings(given(a, 1))?;
                    let ask = self.json_ask(a, 2)?;
                    let mut w = Writer::new(Out::default(), Look::default());
                    self.json_write(&mut w, need(a, 0)?, "", dates, lists, ask.as_ref(), 0)?;
                    Value::str(&w.out.text)
                }
                "записатьдатуjson" | "writejsondate" => Value::str(&self.json_date_text(date(0)?, Dates { format: date_format(need(a, 1)?)?, kind: given(a, 2).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(0), date_kind)? })?),
                "прочитатьдатуjson" | "readjsondate" => Value::Date(self.json_date(&self.text(need(a, 0)?)?, date_format(need(a, 1)?)?)?),
                _ => return Ok(None),
            }))
        };
        r().transpose()
    }
}
