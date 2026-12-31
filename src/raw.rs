//! Bytes in the hands of a module: `БуферДвоичныхДанных`, `ПотокВПамяти`, `ФайловыйПоток`, `ЧтениеДанных`, `ЗаписьДанных`, hex and base64 texts, bits of numbers.
//! A reader keeps nothing beside its stream: the place in the stream is always the one the module sees.
use crate::files::{decode, encode, head, Code};
use crate::interp::{idx, num, secs, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::value::Value;
use crate::wire::{bytes, choice, list, obj, said, thing, Thing};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::io::{Read, Seek, SeekFrom, Write};
use std::rc::Rc;

type R<T> = Result<T, String>;
const PIECE: usize = 64 << 10;
/// One read into memory is not longer: a number with a mistake in it must not eat the computer.
const MOST: usize = 2 << 30;
const LITTLE: &str = "LittleEndian";

/// A part of bytes that other buffers may share: `ПолучитьСрез`.
#[derive(Clone)]
pub struct Buffer { all: Rc<RefCell<Vec<u8>>>, from: usize, len: usize, big: Cell<bool>, fixed: Cell<bool> }
impl Buffer {
    pub fn new(b: Vec<u8>) -> Buffer { Buffer { from: 0, len: b.len(), all: Rc::new(RefCell::new(b)), big: Cell::new(false), fixed: Cell::new(false) } }
    fn with_order(self, big: bool) -> Buffer { self.big.set(big); self }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn byte(&self, i: usize) -> Option<u8> { (i < self.len).then(|| self.all.borrow()[self.from + i]) }
    pub fn bytes(&self) -> Vec<u8> { self.all.borrow()[self.from..self.from + self.len].to_vec() }
    fn part(&self, at: usize, n: usize) -> Res<Vec<u8>> { self.fits(at, n)?; Ok(self.all.borrow()[self.from + at..self.from + at + n].to_vec()) }
    fn fits(&self, at: usize, n: usize) -> Res<()> { if at.checked_add(n).is_some_and(|e| e <= self.len) { Ok(()) } else { Err("Индекс находится за границами буфера".into()) } }
    pub fn put(&self, at: usize, b: &[u8]) -> Res<()> {
        if self.fixed.get() { return Err("Буфер доступен только для чтения".into()) }
        self.fits(at, b.len())?;
        self.all.borrow_mut()[self.from + at..self.from + at + b.len()].copy_from_slice(b);
        Ok(())
    }
    fn slice(&self, at: usize, n: usize) -> Res<Buffer> { self.fits(at, n)?; Ok(Buffer { from: self.from + at, len: n, ..self.clone() }) }
}
pub(crate) fn buffer(b: Vec<u8>) -> Value { Value::obj(obj(Thing::Buffer(Buffer::new(b)))) }

enum Source { Closed, Memory(Vec<u8>, usize), /** Of `ДвоичныеДанные`: nobody writes there. */ Shared(Rc<Vec<u8>>, usize), Buffer(Buffer, usize), File(std::fs::File, String) }
/// `kept`: what a message has when the module has closed its stream; `None`: nobody needs it.
pub struct Stream { s: RefCell<Source>, read: bool, write: bool, file: bool, kept: RefCell<Option<Rc<Vec<u8>>>> }
impl Stream {
    fn new(s: Source, read: bool, write: bool) -> Stream { Stream { file: matches!(s, Source::File(..)), s: RefCell::new(s), read, write, kept: Default::default() } }
    /// The body of a message: it is there after the stream is closed, too.
    pub fn lasting(b: Vec<u8>) -> Stream { let s = Stream::memory(b); *s.kept.borrow_mut() = Some(Default::default()); s }
    /// All of it, wherever the place is.
    pub fn all(&self) -> R<Rc<Vec<u8>>> {
        if matches!(*self.s.borrow(), Source::Closed) { if let Some(d) = &*self.kept.borrow() { return Ok(d.clone()) } }
        let at = self.at()?;
        self.seek(0)?;
        let d = self.take(usize::MAX)?;
        self.seek(at)?;
        Ok(Rc::new(d))
    }
    pub fn memory(b: Vec<u8>) -> Stream { Stream::new(Source::Memory(b, 0), true, true) }
    pub fn shared(b: Rc<Vec<u8>>) -> Stream { Stream::new(Source::Shared(b, 0), true, false) }
    pub fn open(name: &str) -> R<Stream> { crate::allow::read(name)?; Ok(Stream::new(Source::File(std::fs::File::open(name).map_err(|e| format!("{name}: {e}"))?, name.into()), true, false)) }
    pub fn create(name: &str) -> R<Stream> { crate::allow::write(name)?; Ok(Stream::new(Source::File(std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(name).map_err(|e| format!("{name}: {}", crate::files::why(std::path::Path::new(name), e)))?, name.into()), true, true)) }
    pub fn kind(&self) -> &'static str { if self.file { "ФайловыйПоток" } else { "ПотокВПамяти" } }
    /// Fills as much as there is.
    pub fn read(&self, to: &mut [u8]) -> R<usize> {
        if !self.read { return Err("Поток не доступен для чтения".into()) }
        let copy = |d: &[u8], at: &mut usize, to: &mut [u8]| { let n = d.len().saturating_sub(*at).min(to.len()); if n > 0 { to[..n].copy_from_slice(&d[*at..*at + n]) } *at += n; n };
        Ok(match &mut *self.s.borrow_mut() {
            Source::Closed => return Err("Поток закрыт".into()),
            Source::Memory(d, at) => copy(d, at, to), Source::Shared(d, at) => copy(d, at, to),
            Source::Buffer(b, at) => { let d = b.all.borrow(); copy(&d[b.from..b.from + b.len], at, to) }
            Source::File(f, name) => { let mut n = 0; while n < to.len() { match f.read(&mut to[n..]) { Ok(0) => break, Ok(k) => n += k, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(e) => return Err(format!("{name}: {e}")) } } n }
        })
    }
    /// No more than `max` bytes from here on.
    pub fn take(&self, max: usize) -> R<Vec<u8>> {
        let there = self.size()?.saturating_sub(self.at()?);
        let n = (max as u64).min(there) as usize;
        if n > MOST { return Err(format!("Данных больше {} ГБ: читайте их по частям", MOST >> 30)) }
        let mut b = vec![0; n];
        let n = self.read(&mut b)?;
        b.truncate(n);
        Ok(b)
    }
    pub fn write(&self, b: &[u8]) -> R<()> {
        if !self.write { return Err("Поток не доступен для записи".into()) }
        match &mut *self.s.borrow_mut() {
            Source::Closed => return Err("Поток закрыт".into()),
            Source::Memory(d, at) => { if *at > d.len() { d.resize(*at, 0) } let over = b.len().min(d.len() - *at); d[*at..*at + over].copy_from_slice(&b[..over]); d.extend(&b[over..]); *at += b.len() }
            Source::Shared(..) => return Err("Поток не доступен для записи".into()),
            Source::Buffer(x, at) => { x.put(*at, b).map_err(|_| "Буфер потока заполнен")?; *at += b.len() }
            Source::File(f, name) => f.write_all(b).map_err(|e| format!("{name}: {e}"))?,
        }
        Ok(())
    }
    pub fn size(&self) -> R<u64> { Ok(match &*self.s.borrow() { Source::Closed => return Err("Поток закрыт".into()), Source::Memory(d, _) => d.len() as u64, Source::Shared(d, _) => d.len() as u64, Source::Buffer(b, _) => b.len as u64, Source::File(f, name) => f.metadata().map_err(|e| format!("{name}: {e}"))?.len() }) }
    pub fn at(&self) -> R<u64> { Ok(match &mut *self.s.borrow_mut() { Source::Closed => return Err("Поток закрыт".into()), Source::Memory(_, at) | Source::Shared(_, at) | Source::Buffer(_, at) => *at as u64, Source::File(f, name) => f.stream_position().map_err(|e| format!("{name}: {e}"))? }) }
    pub fn seek(&self, to: u64) -> R<()> { match &mut *self.s.borrow_mut() { Source::Closed => return Err("Поток закрыт".into()), Source::Memory(_, at) | Source::Shared(_, at) | Source::Buffer(_, at) => *at = to.min(MOST as u64) as usize, Source::File(f, name) => { f.seek(SeekFrom::Start(to)).map_err(|e| format!("{name}: {e}"))?; } } Ok(()) }
    pub(crate) fn resize(&self, n: u64) -> R<()> {
        if !self.write { return Err("Поток не доступен для записи".into()) }
        match &mut *self.s.borrow_mut() { Source::Memory(d, _) if n <= MOST as u64 => d.resize(n as usize, 0), Source::File(f, name) => f.set_len(n).map_err(|e| format!("{name}: {e}"))?, _ => return Err("Размер этого потока не меняется".into()) }
        Ok(())
    }
    /// Copies the rest, or `n` bytes, piece by piece.
    pub fn copy(&self, to: &Stream, n: Option<u64>) -> R<u64> {
        let (mut b, mut left, mut all) = (vec![0; PIECE], n.unwrap_or(u64::MAX), 0);
        while left > 0 { let k = self.read(&mut b[..(left.min(PIECE as u64)) as usize])?; if k == 0 { break } to.write(&b[..k])?; left -= k as u64; all += k as u64 }
        Ok(all)
    }
    fn end(&self) { let open = !matches!(*self.s.borrow(), Source::Closed); let d = self.close(); if open { if let Some(k) = &mut *self.kept.borrow_mut() { *k = Rc::new(d) } } }
    pub fn close(&self) -> Vec<u8> { match std::mem::replace(&mut *self.s.borrow_mut(), Source::Closed) { Source::Memory(d, _) => d, Source::Shared(d, _) => d.to_vec(), Source::Buffer(b, _) => b.bytes(), _ => vec![] } }
    /// Bytes up to the first of the marks and which one it was; the place is after the mark. `wide`: marks stand at even places.
    fn until(&self, marks: &[Vec<u8>], wide: bool) -> R<(Vec<u8>, bool)> {
        let start = self.at()?;
        let (mut all, mut seen, mut piece) = (vec![], 0, 4096);
        let longest = marks.iter().map(Vec::len).max().unwrap_or(0);
        loop {
            let mut b = vec![0; piece];
            let n = self.read(&mut b)?;
            all.extend(&b[..n]);
            let end = n < piece;
            let step = if wide { 2 } else { 1 };
            // a longer mark may go on in the next piece: it is looked for there
            let stop = if end { all.len() } else { all.len().saturating_sub(longest) };
            if let Some((at, m)) = (seen..stop).step_by(step).find_map(|i| marks.iter().filter(|m| !m.is_empty() && all[i..].starts_with(m)).max_by_key(|m| m.len()).map(|m| (i, m.len()))) {
                self.seek(start + (at + m) as u64)?;
                all.truncate(at);
                return Ok((all, true))
            }
            if end { return Ok((all, false)) }
            if all.len() > MOST { return Err("Разделитель не найден в первых гигабайтах данных".into()) }
            seen = stop.div_ceil(step) * step;
            piece = (piece * 2).min(1 << 20);
        }
    }
}

/// How numbers and texts lie in the data. `line`: the end of a line; `conv`: what stands for it in the data, too.
struct Manner { code: Code, big: Cell<bool>, line: String, conv: String }
pub struct Reader { s: Rc<Stream>, m: Manner, done: Cell<bool>, own: bool }
pub struct Writer { s: Rc<Stream>, m: Manner, own: bool }

pub(crate) fn byte(v: &Value) -> Res<u8> { u8::try_from(secs(v)?).map_err(|_| "Байт: число от 0 до 255".into()) }
fn number(b: &[u8], big: bool) -> Value { let n = b.iter().enumerate().fold(0u64, |n, (i, x)| n | (*x as u64) << (8 * if big { b.len() - 1 - i } else { i })); Value::Num(n.into()) }
fn laid(v: &Value, n: usize, big: bool) -> Res<Vec<u8>> {
    let x = num(v)?;
    // a negative one goes as its two's complement
    let x = match x.to_u64() { Some(x) => x, None => x.to_i64().ok_or("Число не помещается")? as u64 };
    if n < 8 && x >> (8 * n) != 0 && (x as i64) >> (8 * n - 1) != -1 { return Err(format!("Число не помещается в {} бит", 8 * n).into()) }
    let mut b = x.to_le_bytes()[..n].to_vec();
    if big { b.reverse() }
    Ok(b)
}
/// `...Целое16`: how many bytes.
fn whole<'a>(low: &'a str) -> Option<(&'a str, usize)> { [("16", 2), ("32", 4), ("64", 8)].iter().find_map(|(t, n)| Some((low.strip_suffix(t)?, *n))) }
fn unhex(t: &str) -> Res<Vec<u8>> {
    let d: Vec<u8> = t.bytes().filter(|c| !c.is_ascii_whitespace()).map(|c| (c as char).to_digit(16).map(|d| d as u8).ok_or("Шестнадцатеричная строка: неверный символ")).collect::<Result<_, _>>()?;
    if d.len() % 2 == 1 { return Err("Шестнадцатеричная строка: нечётное число знаков".into()) }
    Ok(d.chunks(2).map(|c| c[0] << 4 | c[1]).collect())
}
fn hex(b: &[u8]) -> String { let mut o = String::with_capacity(2 * b.len()); for x in b { for d in [x >> 4, x & 15] { o.push(b"0123456789ABCDEF"[d as usize] as char) } } o }
/// The text of binary data: pairs of digits with spaces between them.
pub(crate) fn shown(b: &[u8]) -> String { let mut o = String::with_capacity(3 * b.len()); for (i, x) in b.iter().enumerate() { if i > 0 { o.push(' ') } o += &hex(&[*x]) } o }

impl Interp {
    /// The bytes of a value that has some: binary data, a buffer, what a reader gave, the rest of a stream.
    pub(crate) fn bytes_of(&self, v: &Value) -> Res<Rc<Vec<u8>>> {
        Ok(match v {
            Value::Obj(o) => match &**o {
                Obj::Bytes(b) => b.clone(),
                Obj::Wire(t) => match &**t { Thing::Buffer(b) => Rc::new(b.bytes()), Thing::Piece(b, _) => b.clone(), Thing::Stream(s) => Rc::new(s.take(usize::MAX)?), _ => return Err("Нужны ДвоичныеДанные".into()) },
                _ => return Err("Нужны ДвоичныеДанные".into()),
            },
            _ => return Err("Нужны ДвоичныеДанные".into()),
        })
    }
    /// A stream to read from a file by its name, binary data, a buffer or a stream; and whether it was opened here.
    pub(crate) fn source(&self, v: &Value) -> Res<(Rc<Stream>, bool)> {
        if let Some(Thing::Stream(s)) = thing(v) { return Ok((s.clone(), false)) }
        if matches!(v, Value::Obj(_)) { return Ok((Rc::new(Stream::shared(self.bytes_of(v)?)), true)) }
        Ok((Rc::new(Stream::open(&self.text(v)?)?), true))
    }
    fn big(&self, v: Option<&Value>) -> Res<bool> { Ok(choice(v, "ПорядокБайтов")?.is_some_and(|x| x != LITTLE)) }
    fn manner(&self, a: &[Value], line: usize, conv: usize, usual: &str) -> Res<Manner> {
        let text = |i: usize, d: &str| said(a, i).map_or(Ok(d.to_string()), |v| self.text(v));
        Ok(Manner { code: self.code(said(a, 1))?, big: Cell::new(self.big(said(a, 2))?), line: text(line, usual)?, conv: text(conv, "\r\n")? })
    }
    fn file_stream(&self, a: &[Value]) -> Res<Stream> {
        let name = self.text(need(a, 0)?)?;
        let mode = choice(said(a, 1), "РежимОткрытияФайла")?.unwrap_or("ОткрытьИлиСоздать");
        let (r, w) = match choice(said(a, 2), "ДоступКФайлу")? { Some("Чтение") => (true, false), Some("Запись") => (false, true), _ => (true, true) };
        let mut o = std::fs::OpenOptions::new();
        o.read(r).write(w);
        match mode { "Открыть" => {} "Создать" => { o.write(true).create(true).truncate(true); } "СоздатьНовый" => { o.write(true).create_new(true); } "Обрезать" => { o.write(true).truncate(true); } _ => { if w { o.create(true); } } }
        if w || mode != "Открыть" { crate::allow::write(&name)? } else { crate::allow::read(&name)? }
        let mut f = o.open(&name).map_err(|e| format!("{name}: {e}"))?;
        if mode == "Дописать" { f.seek(SeekFrom::End(0)).map_err(|e| format!("{name}: {e}"))?; }
        Ok(Stream::new(Source::File(f, name), r, w))
    }
    pub(crate) fn raw_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        Ok(Some(match low {
            "буфердвоичныхданных" => { let n = idx(need(a, 0)?)?; if n > MOST { return Err("Слишком большой буфер".into()) } Thing::Buffer(Buffer::new(vec![0; n]).with_order(self.big(said(a, 1))?)) }
            "потоквпамяти" => Thing::Stream(Rc::new(match said(a, 0) { Some(v @ Value::Obj(_)) => match thing(v) { Some(Thing::Buffer(b)) => Stream::new(Source::Buffer(b.clone(), 0), true, !b.fixed.get()), _ => return Err("ПотокВПамяти: нужен БуферДвоичныхДанных или число".into()) }, _ => Stream::memory(vec![]) })),
            "файловыйпоток" => Thing::Stream(Rc::new(self.file_stream(a)?)),
            "чтениеданных" => { let (s, own) = self.source(need(a, 0)?)?; Thing::Reader(Reader { s, m: self.manner(a, 3, 4, "\n")?, done: Cell::new(false), own }) }
            "записьданных" => {
                let to = need(a, 0)?;
                // a file has one parameter more: whether to add to it
                let (s, own, conv) = match thing(to) { Some(Thing::Stream(s)) => (s.clone(), false, 4), _ => { let add = said(a, 4).filter(|v| matches!(v, Value::Bool(_))).map_or(Ok(false), truth)?; (Rc::new(self.file_stream(&[to.clone(), Value::Sys("РежимОткрытияФайла".into(), if add { "Дописать" } else { "Создать" }.into())])?), true, 5) } };
                let m = self.manner(a, 3, conv, "\n")?;
                if said(a, conv + 1).map_or(Ok(false), truth)? && s.at()? == 0 { s.write(head(if m.code == Code::Utf8Bare { Code::Utf8 } else { m.code }))? }
                Thing::Writer(Writer { s, m, own })
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn raw_get(&self, t: &Thing, low: &str) -> Option<Value> {
        let order = |big: bool| Value::Sys("ПорядокБайтов".into(), if big { "BigEndian" } else { LITTLE }.into());
        let code = |c: Code| Value::Sys("КодировкаТекста".into(), match c { Code::Utf8 | Code::Utf8Bare => "UTF8", Code::Utf16 => "UTF16", Code::Ansi => "ANSI", Code::Oem => "OEM" }.into());
        let manner = |m: &Manner| Some(match low { "порядокбайтов" | "byteorder" => order(m.big.get()), "кодировкатекста" | "textencoding" => code(m.code), "разделительстрок" | "linesplitter" => Value::str(&m.line), "конвертируемыйразделительстрок" | "convertiblelinesplitter" => Value::str(&m.conv), _ => return None });
        Some(match (t, low) {
            (Thing::Buffer(b), "размер" | "size") => Value::int(b.len as i64),
            (Thing::Buffer(b), "порядокбайтов" | "byteorder") => order(b.big.get()),
            (Thing::Buffer(b), "толькочтение" | "readonly") => Value::Bool(b.fixed.get()),
            (Thing::Stream(s), "доступначтение" | "доступночтение" | "canread") => Value::Bool(s.read),
            (Thing::Stream(s), "доступназапись" | "canwrite") => Value::Bool(s.write),
            (Thing::Stream(_), "доступноизменениепозиции" | "canseek") => Value::Bool(true),
            (Thing::Reader(r), "чтениезавершено" | "readcompleted") => Value::Bool(r.done.get()),
            (Thing::Reader(r), _) => manner(&r.m)?, (Thing::Writer(w), _) => manner(&w.m)?,
            (Thing::Piece(b, _), "размер" | "size") => Value::int(b.len() as i64),
            (Thing::Piece(_, y), "разделительнайден" | "splitterfound") => Value::Bool(*y),
            _ => return None,
        })
    }
    pub(crate) fn raw_set(&self, t: &Thing, low: &str, v: &Value) -> Res<()> {
        let big = match t { Thing::Buffer(b) => &b.big, Thing::Reader(r) => &r.m.big, Thing::Writer(w) => &w.m.big, _ => return Err("Поле объекта недоступно для записи".into()) };
        if !matches!(low, "порядокбайтов" | "byteorder") { return Err("Поле объекта недоступно для записи".into()) }
        big.set(self.big(Some(v))?);
        Ok(())
    }
    pub(crate) fn raw_call(&self, t: &Thing, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let int = |i: usize| said(a, i).map(idx).transpose();
        match t {
            Thing::Buffer(b) => self.buffer_call(b, low, a),
            Thing::Files => {
                let mode = |m: &str, acc: &str| -> Res<Option<Value>> { Ok(Some(Value::obj(obj(Thing::Stream(Rc::new(self.file_stream(&[need(a, 0)?.clone(), Value::Sys("РежимОткрытияФайла".into(), m.into()), Value::Sys("ДоступКФайлу".into(), acc.into())])?)))))) };
                match low {
                    "открыть" | "open" => Ok(Some(Value::obj(obj(Thing::Stream(Rc::new(self.file_stream(a)?)))))),
                    "открытьдлячтения" | "openforread" => mode("Открыть", "Чтение"), "открытьдлязаписи" | "openforwrite" => mode("ОткрытьИлиСоздать", "Запись"), "открытьдлядописывания" | "openforappend" => mode("Дописать", "Запись"), "создать" | "create" => mode("Создать", "ЧтениеИЗапись"),
                    "создатьвременныйфайл" | "createtempfile" => { let n = self.file_function("получитьимявременногофайла", &[]).ok_or("Нет временного файла")??; Ok(Some(Value::obj(obj(Thing::Stream(Rc::new(self.file_stream(&[n])?)))))) }
                    _ => Ok(None),
                }
            }
            Thing::Stream(s) => Ok(Some(match low {
                "размер" | "size" => Value::Num(s.size()?.into()), "текущаяпозиция" | "currentposition" => Value::Num(s.at()?.into()),
                "прочитать" | "read" => {
                    let Some(Thing::Buffer(b)) = thing(need(a, 0)?) else { return Err("Прочитать: нужен БуферДвоичныхДанных".into()) };
                    let (at, n) = (int(1)?.unwrap_or(0), int(2)?);
                    let n = n.unwrap_or(b.len.saturating_sub(at));
                    b.fits(at, n)?;
                    let d = s.take(n)?;
                    b.put(at, &d)?;
                    Value::int(d.len() as i64)
                }
                "записать" | "write" => { let d = self.bytes_of(need(a, 0)?)?; let at = int(1)?.unwrap_or(0); let n = int(2)?.unwrap_or(d.len().saturating_sub(at)); s.write(at.checked_add(n).and_then(|e| d.get(at..e)).ok_or("Индекс находится за границами буфера")?)?; Value::Undefined }
                "перейти" | "seek" => {
                    let from = match choice(said(a, 1), "ПозицияВПотоке")? { Some("Текущая") => s.at()?, Some("Конец") => s.size()?, _ => 0 };
                    let to = from.checked_add_signed(secs(need(a, 0)?)?).ok_or("Позиция в потоке меньше нуля")?;
                    s.seek(to)?;
                    Value::Num(to.into())
                }
                "установитьразмер" | "setsize" => { s.resize(idx(need(a, 0)?)? as u64)?; Value::Undefined }
                "копироватьв" | "copyto" => { let Some(Thing::Stream(to)) = thing(need(a, 0)?) else { return Err("КопироватьВ: нужен поток".into()) }; if Rc::ptr_eq(to, s) { return Err("Поток нельзя копировать в самого себя".into()) } s.copy(to, None)?; Value::Undefined }
                "получитьпотоктолькодлячтения" | "getreadonlystream" => { let at = s.at()?; s.seek(0)?; let d = s.take(usize::MAX)?; s.seek(at)?; Value::obj(obj(Thing::Stream(Rc::new(Stream::shared(Rc::new(d)))))) }
                "сброситьбуферы" | "flush" => Value::Undefined,
                "закрыть" | "close" => { s.end(); Value::Undefined }
                "закрытьиполучитьдвоичныеданные" | "closeandgetbinarydata" if !s.file => bytes(s.close()),
                _ => return Ok(None),
            })),
            Thing::Piece(b, _) => Ok(Some(match low {
                "получитьдвоичныеданные" | "getbinarydata" => Value::obj(Obj::Bytes(b.clone())), "получитьбуфердвоичныхданных" | "getbinarydatabuffer" => buffer(b.to_vec()),
                "открытьпотокдлячтения" | "openstreamforread" => Value::obj(obj(Thing::Stream(Rc::new(Stream::shared(b.clone()))))),
                _ => return Ok(None),
            })),
            Thing::Reader(r) => self.data_read(r, low, a),
            Thing::Writer(w) => self.data_write(w, low, a),
            _ => Ok(None),
        }
    }
    fn buffer_call(&self, b: &Buffer, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = || idx(need(a, 0)?);
        let int = |i: usize| said(a, i).map(idx).transpose();
        let order = |i: usize| said(a, i).map_or(Ok(b.big.get()), |v| self.big(Some(v)));
        if let Some((w, n)) = whole(low) {
            match w {
                "прочитатьцелое" | "readint" | "получитьцелое" | "getint" => { let at = at()?; return Ok(Some(number(&b.part(at, n)?, order(1)?))) }
                "записатьцелое" | "writeint" | "установитьцелое" | "setint" => { b.put(at()?, &laid(need(a, 1)?, n, order(2)?)?)?; return Ok(Some(Value::Undefined)) }
                _ => {}
            }
        }
        let bits = |f: fn(u8, u8) -> u8| -> Res<Option<Value>> {
            let (at, d) = (at()?, self.bytes_of(need(a, 1)?)?);
            let n = int(2)?.unwrap_or(d.len()).min(d.len());
            let old = b.part(at, n)?;
            b.put(at, &old.iter().zip(&d[..]).map(|(x, y)| f(*x, *y)).collect::<Vec<_>>())?;
            Ok(Some(Value::Undefined))
        };
        Ok(Some(match low {
            "получить" | "get" => b.byte(at()?).map(|x| Value::int(x as i64)).ok_or("Индекс находится за границами буфера")?,
            "установить" | "set" => { b.put(at()?, &[byte(need(a, 1)?)?])?; Value::Undefined }
            "количество" | "count" => Value::int(b.len as i64),
            "прочитать" | "read" => { let at = at()?; Value::obj(obj(Thing::Buffer(Buffer::new(b.part(at, int(1)?.unwrap_or(b.len.saturating_sub(at)))?).with_order(b.big.get())))) }
            "записать" | "write" => { let (at, d) = (at()?, self.bytes_of(need(a, 1)?)?); let n = int(2)?.unwrap_or(d.len()); b.put(at, d.get(..n).ok_or("Индекс находится за границами буфера")?)?; Value::Undefined }
            "получитьсрез" | "getslice" => { let at = at()?; Value::obj(obj(Thing::Buffer(b.slice(at, int(1)?.unwrap_or(b.len.saturating_sub(at)))?))) }
            "скопировать" | "copy" => Value::obj(obj(Thing::Buffer(Buffer::new(b.bytes()).with_order(b.big.get())))),
            "соединить" | "concat" => { let mut d = b.bytes(); d.extend(&self.bytes_of(need(a, 0)?)?[..]); Value::obj(obj(Thing::Buffer(Buffer::new(d).with_order(b.big.get())))) }
            "перевернуть" | "reverse" => { let mut d = b.bytes(); d.reverse(); b.put(0, &d)?; Value::obj(obj(Thing::Buffer(b.clone()))) }
            "инвертировать" | "invert" => { let d: Vec<u8> = b.bytes().iter().map(|x| !x).collect(); b.put(0, &d)?; Value::Undefined }
            "записатьпобитовоеи" | "writebitwiseand" => return bits(|x, y| x & y), "записатьпобитовоеили" | "writebitwiseor" => return bits(|x, y| x | y),
            "записатьпобитовоеисключительноеили" | "writebitwisexor" => return bits(|x, y| x ^ y), "записатьпобитовоеине" | "writebitwiseandnot" => return bits(|x, y| x & !y),
            "разделить" | "split" => {
                let m = self.bytes_of(need(a, 0)?)?;
                if m.is_empty() { return Err("Разделить: пустой разделитель".into()) }
                let (d, mut from, mut out) = (b.bytes(), 0, vec![]);
                while let Some(n) = d[from..].windows(m.len()).position(|w| w == &m[..]) { out.push(buffer(d[from..from + n].to_vec())); from += n + m.len() }
                out.push(buffer(d[from..].to_vec()));
                list(out)
            }
            "установитьтолькочтение" | "setreadonly" => { b.fixed.set(true); Value::Undefined }
            _ => return Ok(None),
        }))
    }
    /// Marks for `ПрочитатьДо`: a text, binary data, a buffer, or an array of them.
    fn marks(&self, v: &Value, code: Code) -> Res<Vec<Vec<u8>>> {
        match v {
            Value::Str(t) => Ok(vec![encode(t, code)]),
            Value::Obj(o) if matches!(&**o, Obj::Array(_)) => { let mut out = vec![]; for i in 0.. { match self.nth(v, i)? { Some(x) => out.extend(self.marks(&x, code)?), None => break } } Ok(out) }
            v => Ok(vec![self.bytes_of(v)?.to_vec()]),
        }
    }
    fn data_read(&self, r: &Reader, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let s = &r.s;
        let most = |i: usize| -> Res<usize> { Ok(said(a, i).map(idx).transpose()?.unwrap_or(usize::MAX)) };
        let code = |i: usize| -> Res<Code> { match said(a, i) { Some(v) => self.code(Some(v)), None => Ok(r.m.code) } };
        let piece = |b: Vec<u8>, y: bool| Value::obj(obj(Thing::Piece(Rc::new(b), y)));
        let get = |n: usize| -> Res<Vec<u8>> { let b = s.take(n)?; if b.len() < n { r.done.set(true) } Ok(b) };
        // the mark of an encoding is not a part of the text
        let text = |b: &[u8], c: Code| Value::str(decode(b, c).trim_start_matches('\u{feff}'));
        if let Some(("прочитатьцелое" | "readint", n)) = whole(low) {
            let b = get(n)?;
            return if b.len() < n { Err("Данные закончились".into()) } else { Ok(Some(number(&b, said(a, 0).map_or(Ok(r.m.big.get()), |v| self.big(Some(v)))?))) }
        }
        Ok(Some(match low {
            "прочитатьбайт" | "readbyte" => get(1)?.first().map(|b| Value::int(*b as i64)).ok_or("Данные закончились")?,
            "прочитать" | "read" => piece(get(most(0)?)?, false),
            "прочитатьвбуфердвоичныхданных" | "readintobinarydatabuffer" => match said(a, 0).and_then(thing) {
                // into a buffer that is there: from which place and how many
                Some(Thing::Buffer(b)) => { let at = said(a, 1).map(idx).transpose()?.unwrap_or(0); let n = said(a, 2).map(idx).transpose()?.unwrap_or(b.len.saturating_sub(at)); b.fits(at, n)?; let d = get(n)?; b.put(at, &d)?; Value::int(d.len() as i64) }
                _ => Value::obj(obj(Thing::Buffer(Buffer::new(get(most(0)?)?).with_order(r.m.big.get())))),
            },
            "прочитатьсимволы" | "readchars" => {
                let c = code(1)?;
                let Some(n) = said(a, 0).map(idx).transpose()? else { let b = get(usize::MAX)?; return Ok(Some(text(&b, c))) };
                let start = s.at()?;
                let b = s.take(n.saturating_add(1).saturating_mul(4))?;
                let mark = if start == 0 && b.starts_with(head(if c == Code::Utf8Bare { Code::Utf8 } else { c })) { head(if c == Code::Utf8Bare { Code::Utf8 } else { c }).len() } else { 0 };
                let d = &b[mark..];
                let used = match c {
                    Code::Utf8 | Code::Utf8Bare => d.iter().enumerate().filter(|x| x.1 & 0xC0 != 0x80).nth(n).map_or(d.len(), |x| x.0),
                    Code::Utf16 => (2 * n).min(d.len()), _ => n.min(d.len()),
                };
                if used == d.len() && s.at()? == s.size()? { r.done.set(true) }
                s.seek(start + (mark + used) as u64)?;
                text(&d[..used], c)
            }
            "прочитатьстроку" | "readline" => {
                let c = code(0)?;
                if s.at()? >= s.size()? { r.done.set(true); return Ok(Some(Value::Undefined)) }
                let own = said(a, 1);
                let m = match own { Some(v) => self.marks(v, c)?, None => vec![encode(&r.m.line, c), encode(&r.m.conv, c)] };
                let (b, y) = s.until(&m, c == Code::Utf16)?;
                if !y { r.done.set(true) }
                text(&b, c)
            }
            "прочитатьдо" | "readto" | "пропуститьдо" | "skipto" => { let c = code(1)?; let (b, y) = s.until(&self.marks(need(a, 0)?, c)?, c == Code::Utf16)?; if !y { r.done.set(true) } if matches!(low, "прочитатьдо" | "readto") { piece(b, y) } else { Value::Undefined } }
            "пропустить" | "skip" => { let (at, end, n) = (s.at()?, s.size()?, idx(need(a, 0)?)? as u64); if n > end.saturating_sub(at) { r.done.set(true) } let n = n.min(end.saturating_sub(at)); s.seek(at + n)?; Value::Num(n.into()) }
            "разделить" | "split" => {
                let c = code(1)?;
                let m = self.marks(need(a, 0)?, c)?;
                let mut out = vec![];
                loop { let (b, y) = s.until(&m, c == Code::Utf16)?; out.push(piece(b, y)); if !y { break } }
                r.done.set(true);
                list(out)
            }
            "разделитьначастипо" | "splitinpartsof" => { let n = idx(need(a, 0)?)?.max(1); let mut out = vec![]; loop { let b = s.take(n)?; if b.is_empty() { break } out.push(piece(b, false)) } r.done.set(true); list(out) }
            "копироватьв" | "copyto" => {
                let to = match thing(need(a, 0)?) { Some(Thing::Stream(t)) => t.clone(), Some(Thing::Writer(w)) => w.s.clone(), _ => return Err("КопироватьВ: нужен поток или ЗаписьДанных".into()) };
                let n = said(a, 1).map(idx).transpose()?.map(|n| n as u64);
                let k = s.copy(&to, n)?;
                if n.is_none_or(|n| k < n) { r.done.set(true) }
                Value::Num(k.into())
            }
            "исходныйпоток" | "sourcestream" => Value::obj(obj(Thing::Stream(s.clone()))),
            "закрыть" | "close" => { if r.own { s.close(); } Value::Undefined }
            _ => return Ok(None),
        }))
    }
    fn data_write(&self, w: &Writer, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let s = &w.s;
        if let Some(("записатьцелое" | "writeint", n)) = whole(low) { s.write(&laid(need(a, 0)?, n, said(a, 1).map_or(Ok(w.m.big.get()), |v| self.big(Some(v)))?)?)?; return Ok(Some(Value::Undefined)) }
        let text = |t: &str, i: usize| -> Res<()> { let c = match said(a, i) { Some(v) => self.code(Some(v))?, None => w.m.code }; Ok(s.write(&encode(t, c))?) };
        // the end of a line inside a text becomes the one of the data
        let laid_out = |t: String| if w.m.line.is_empty() || w.m.conv.is_empty() { t } else { let t = t.replace(&w.m.conv, &w.m.line); t.replace(&w.m.line, &w.m.conv) };
        match low {
            "записатьбайт" | "writebyte" => s.write(&[byte(need(a, 0)?)?])?,
            "записать" | "write" => { let v = need(a, 0)?; if let Some(Thing::Stream(from)) = thing(v) { from.copy(s, None)?; } else { s.write(&self.bytes_of(v)?)? } }
            "записатьбуфердвоичныхданных" | "writebinarydatabuffer" => { let d = self.bytes_of(need(a, 0)?)?; let at = said(a, 1).map(idx).transpose()?.unwrap_or(0); let n = said(a, 2).map(idx).transpose()?.unwrap_or(d.len().saturating_sub(at)); s.write(at.checked_add(n).and_then(|e| d.get(at..e)).ok_or("Индекс находится за границами буфера")?)? }
            "записатьсимволы" | "writechars" => text(&laid_out(self.text(need(a, 0)?)?), 1)?,
            "записатьстроку" | "writeline" => { let end = said(a, 2).map(|v| self.text(v)).transpose()?; let t = laid_out(self.text(need(a, 0)?)?) + &end.unwrap_or_else(|| laid_out(w.m.line.clone())); text(&t, 1)? }
            "целевойпоток" | "targetstream" => return Ok(Some(Value::obj(obj(Thing::Stream(s.clone()))))),
            "сброситьбуферы" | "flush" => {}
            "закрыть" | "close" => if w.own { s.close(); },
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
    /// Functions of the global context about bytes and bits.
    pub(crate) fn raw_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        let b = |i: usize| self.bytes_of(need(a, i)?);
        let t = |i: usize| self.text(need(a, i)?);
        let base64 = |b: &[u8]| Value::str(&crate::picture::base64(b));
        // bits are those of 32 of them, without a sign
        let bits = |i: usize| -> Res<u32> { let n = num(need(a, i)?)?; n.to_u32().filter(|x| Decimal::from(*x) == n).ok_or_else(|| Exc::from("Битовые операции: целое число от 0 до 4294967295")) };
        let place = |i: usize| -> Res<u32> { bits(i).and_then(|n| if n < 32 { Ok(n) } else { Err("Номер бита: от 0 до 31".into()) }) };
        let of_bits = |n: u32| Ok(Some(Value::int(n as i64)));
        (|| -> Res<Option<Value>> { Ok(Some(match low {
            "получитьhexстрокуиздвоичныхданных" | "gethexstringfrombinarydata" | "получитьhexстрокуизбуферадвоичныхданных" | "gethexstringfrombinarydatabuffer" => Value::str(&hex(&b(0)?)),
            "получитьhexдвоичныеданныеиздвоичныхданных" | "gethexbinarydatafrombinarydata" => bytes(hex(&b(0)?).into_bytes()),
            "получитьдвоичныеданныеизhexстроки" | "getbinarydatafromhexstring" => bytes(unhex(&t(0)?)?), "получитьбуфердвоичныхданныхизhexстроки" | "getbinarydatabufferfromhexstring" => buffer(unhex(&t(0)?)?),
            "получитьдвоичныеданныеизhexдвоичныхданных" | "getbinarydatafromhexbinarydata" => bytes(unhex(&String::from_utf8_lossy(&b(0)?))?),
            "получитьbase64строкуиздвоичныхданных" | "getbase64stringfrombinarydata" | "получитьbase64строкуизбуферадвоичныхданных" | "getbase64stringfrombinarydatabuffer" => base64(&b(0)?),
            "получитьbase64двоичныеданныеиздвоичныхданных" | "getbase64binarydatafrombinarydata" => bytes(crate::picture::base64(&b(0)?).into_bytes()),
            "получитьдвоичныеданныеизbase64строки" | "getbinarydatafrombase64string" => bytes(crate::picture::unbase64(&t(0)?)?), "получитьбуфердвоичныхданныхизbase64строки" | "getbinarydatabufferfrombase64string" => buffer(crate::picture::unbase64(&t(0)?)?),
            "получитьдвоичныеданныеизbase64двоичныхданных" | "getbinarydatafrombase64binarydata" => bytes(crate::picture::unbase64(&String::from_utf8_lossy(&b(0)?))?),
            "получитьбуфердвоичныхданныхиздвоичныхданных" | "getbinarydatabufferfrombinarydata" => buffer(b(0)?.to_vec()), "получитьдвоичныеданныеизбуферадвоичныхданных" | "getbinarydatafrombinarydatabuffer" => bytes(b(0)?.to_vec()),
            "получитьбуфердвоичныхданныхизстроки" | "getbinarydatabufferfromstring" => { let c = self.code(said(a, 1))?; let mut d = if said(a, 2).map_or(Ok(false), truth)? { head(c).to_vec() } else { vec![] }; d.extend(encode(&t(0)?, c)); buffer(d) }
            "получитьстрокуизбуферадвоичныхданных" | "getstringfrombinarydatabuffer" => Value::str(&decode(&b(0)?, self.code(said(a, 1))?)),
            "соединитьдвоичныеданные" | "concatbinarydata" => { let (v, mut out) = (need(a, 0)?, vec![]); for i in 0.. { match self.nth(v, i)? { Some(x) => out.extend(&self.bytes_of(&x)?[..]), None => break } } bytes(out) }
            "разделитьдвоичныеданные" | "splitbinarydata" => { let n = idx(need(a, 1)?)?; if n == 0 { return Err("РазделитьДвоичныеДанные: размер части больше нуля".into()) } list(b(0)?.chunks(n).map(|c| bytes(c.to_vec())).collect()) }
            "числоизшестнадцатеричнойстроки" | "numberfromhexstring" | "числоиздвоичнойстроки" | "numberfrombinarystring" => {
                let (t, base) = (t(0)?, if low.contains("hex") || low.contains("шест") { 16 } else { 2 });
                let d = t.trim();
                let d = d.strip_prefix(if base == 16 { "0x" } else { "0b" }).unwrap_or(d);
                Value::Num(u64::from_str_radix(d, base).map_err(|_| format!("«{t}» не число по основанию {base}"))?.into())
            }
            "побитовоеи" | "bitwiseand" => return of_bits(bits(0)? & bits(1)?), "побитовоеили" | "bitwiseor" => return of_bits(bits(0)? | bits(1)?),
            "побитовоеисключительноеили" | "bitwisexor" => return of_bits(bits(0)? ^ bits(1)?), "побитовоеине" | "bitwiseandnot" => return of_bits(bits(0)? & !bits(1)?), "побитовоене" | "bitwisenot" => return of_bits(!bits(0)?),
            "побитовыйсдвигвлево" | "bitwiseshiftleft" => return of_bits(bits(0)? << place(1)?), "побитовыйсдвигвправо" | "bitwiseshiftright" => return of_bits(bits(0)? >> place(1)?),
            "проверитьбит" | "checkbit" => Value::Bool(bits(0)? >> place(1)? & 1 == 1), "проверитьпобитовоймаске" | "checkbybitmask" => { let m = bits(1)?; Value::Bool(bits(0)? & m == m) }
            "установитьбит" | "setbit" => { let m = 1 << place(1)?; return of_bits(if truth(need(a, 2)?)? { bits(0)? | m } else { bits(0)? & !m }) }
            _ => return Ok(None),
        })) })().transpose()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mark_on_the_border_of_pieces_is_found() {
        for n in [4090usize, 4094, 4095, 4096, 12_287, 12_288] {
            let d: Vec<u8> = [vec![b'x'; n], b"\r\n".to_vec(), b"tail".to_vec()].concat();
            let s = Stream::memory(d);
            let (b, y) = s.until(&[b"\n".to_vec(), b"\r\n".to_vec()], false).unwrap();
            assert!(b.len() == n && y && s.at().unwrap() == n as u64 + 2, "{n}: {} {}", b.len(), s.at().unwrap());
            assert_eq!(s.until(&[b"\n".to_vec()], false).unwrap(), (b"tail".to_vec(), false));
        }
    }
    #[test]
    fn numbers_lie_in_both_orders() {
        assert_eq!(laid(&Value::int(258), 2, false).unwrap(), [2, 1]);
        assert_eq!(laid(&Value::int(258), 4, true).unwrap(), [0, 0, 1, 2]);
        assert_eq!(laid(&Value::int(-1), 2, true).unwrap(), [255, 255]);
        assert!(laid(&Value::int(65_536), 2, false).is_err() && laid(&Value::int(-40_000), 2, false).is_err());
        assert!(number(&[2, 1], false).eq(&Value::int(258)) && number(&[1, 2], true).eq(&Value::int(258)));
        assert_eq!((hex(&[0, 171, 255]), shown(&[0, 171, 255]), unhex("00 ab FF").unwrap()), ("00ABFF".into(), "00 AB FF".into(), vec![0, 171, 255]));
        assert!(unhex("0").is_err() && unhex("zz").is_err());
    }
}
