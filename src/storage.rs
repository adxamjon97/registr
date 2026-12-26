//! `ХранилищеЗначения`: any value as bytes in a field of the base. The format is ours and open:
//! `RGV1`, a byte (1: the rest is packed by zlib), the value. A value is a letter and what it needs;
//! numbers of length are 32 bits, little-endian; objects of the configuration are named by their uuid.
use crate::db::{types_of, types_text};
use crate::interp::{Exc, Interp, Res};
use crate::jobs::{Cargo, Heads, Twig};
use crate::meta::{Config, Ty};
use crate::value::Value;

const MARK: &[u8] = b"RGV1";
/// Smaller ones are not worth packing.
const PACK: usize = 512;
type R<T> = Result<T, String>;

struct Out<'a> { cfg: &'a Config, b: Vec<u8> }
impl Out<'_> {
    fn n(&mut self, n: usize) -> R<()> { self.b.extend(u32::try_from(n).map_err(|_| "ХранилищеЗначения: значение слишком большое")?.to_le_bytes()); Ok(()) }
    fn bytes(&mut self, b: &[u8]) -> R<()> { self.n(b.len())?; self.b.extend(b); Ok(()) }
    fn s(&mut self, s: &str) -> R<()> { self.bytes(s.as_bytes()) }
    fn ty(&mut self, t: &Ty) -> R<()> { self.b.push(t.any as u8 + 2 * t.store as u8); self.s(&types_text(self.cfg, t)) }
    fn heads(&mut self, h: &Heads) -> R<()> { self.n(h.len())?; for (n, t) in h { self.s(n)?; self.ty(t)? } Ok(()) }
    fn list(&mut self, v: &[Cargo]) -> R<()> { self.n(v.len())?; for x in v { self.put(x)? } Ok(()) }
    fn twigs(&mut self, v: &[Twig]) -> R<()> { self.n(v.len())?; for t in v { self.list(&t.cells)?; self.twigs(&t.kids)? } Ok(()) }
    /// `!`: a text and a place; `J`: all that is known besides, with the cause.
    fn error(&mut self, x: &Exc) -> R<()> {
        let k = x.keep();
        self.b.push(if k.is_some() { b'J' } else { b'!' });
        self.s(&x.text)?; self.s(&x.place)?;
        let Some((texts, line, raised, calls, cause)) = k else { return Ok(()) };
        for t in &texts { self.s(t)? }
        self.n(line as usize)?; self.b.push(raised as u8); self.n(calls.len())?;
        for c in &calls { self.s(c)? }
        self.b.push(cause.is_some() as u8);
        cause.map_or(Ok(()), |c| self.error(&c))
    }
    fn put(&mut self, c: &Cargo) -> R<()> {
        let mut tag = |t: u8| self.b.push(t);
        match c {
            Cargo::None => tag(b'U'), Cargo::Null => tag(b'Z'), Cargo::Bool(b) => tag(if *b { b'T' } else { b'F' }),
            Cargo::Num(n) => { tag(b'N'); self.s(&n.to_string())? }
            Cargo::Text(s) => { tag(b'S'); self.s(s)? }
            Cargo::Date(d) => { tag(b'D'); self.b.extend(d.to_le_bytes()) }
            Cargo::Ref(m, id) => { tag(b'R'); let u = self.cfg.objects[*m].uuid; self.b.extend(u); self.b.extend(id) }
            Cargo::Sys(k, v) => { tag(b'E'); self.s(k)?; self.s(v)? }
            Cargo::Type(t) => { tag(b'Y'); self.s(t)? }
            Cargo::Array(v) => { tag(b'A'); self.list(v)? }
            Cargo::Part(k, p, i) => { tag(b'd'); self.s(k)?; self.n(p.len())?; for (n, x) in p { self.s(n)?; self.put(x)? } self.list(i)? }
            Cargo::Plan(s) => { tag(b'j'); self.s(&s.write())? }
            Cargo::Plain(k, v) => { tag(b'p'); self.s(k)?; self.put(v)? }
            Cargo::Struct(v) => { tag(b'M'); self.n(v.len())?; for (n, x) in v { self.s(n)?; self.put(x)? } }
            Cargo::Map(v) => { tag(b'K'); self.n(v.len())?; for (k, x) in v { self.put(k)?; self.put(x)? } }
            Cargo::Pair(p) => { tag(b'P'); self.put(&p.0)?; self.put(&p.1)? }
            Cargo::Table(h, rows) => { tag(b'W'); self.heads(h)?; self.n(rows.len())?; for r in rows { self.list(r)? } }
            Cargo::Choice(rows) => { tag(b'L'); self.n(rows.len())?; for r in rows { self.list(r)? } }
            Cargo::Tree(h, rows) => { tag(b'G'); self.heads(h)?; self.twigs(rows)? }
            Cargo::Types(t) => { tag(b'Q'); self.ty(t)? }
            Cargo::Doc(t) => { tag(b'O'); self.s(t)? }
            Cargo::Moment(d, r) => { tag(b'H'); self.b.extend(d.to_le_bytes()); self.put(r)? }
            Cargo::Bound(v, y) => { tag(b'B'); self.b.push(*y as u8); self.put(v)? }
            Cargo::Error(x) => self.error(x)?,
            // for jobs and the temporary storage alone
            Cargo::Manager(_) => return Err("ХранилищеЗначения: значение типа «Менеджер» нельзя сохранить".into()),
            Cargo::Bytes(b) => { tag(b'X'); self.bytes(b)? }
            Cargo::Picture(b) => { tag(b'I'); match b { Some(b) => self.bytes(b)?, None => self.n(0)? } }
            Cargo::Fixed(x) => { tag(b'C'); self.put(x)? }
            Cargo::Store(b) => { tag(b'V'); self.bytes(b)? }
            Cargo::Band(x) => { tag(b'f'); self.put(x)? }
            Cargo::Sheet(p) => { tag(b'w'); self.put(&p.pack()?)? }
        }
        Ok(())
    }
}
struct In<'a> { cfg: &'a Config, b: &'a [u8] }
impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> { let (a, b) = self.b.split_at_checked(n).ok_or("ХранилищеЗначения: данные оборваны")?; self.b = b; Ok(a) }
    fn n(&mut self) -> R<usize> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap_or_default()) as usize) }
    /// How many things follow: each takes a byte at least.
    fn many(&mut self) -> R<usize> { let n = self.n()?; if n > self.b.len() { Err("ХранилищеЗначения: данные оборваны".into()) } else { Ok(n) } }
    fn bytes(&mut self) -> R<Vec<u8>> { let n = self.n()?; Ok(self.take(n)?.to_vec()) }
    fn s(&mut self) -> R<String> { String::from_utf8(self.bytes()?).map_err(|_| "ХранилищеЗначения: данные испорчены".into()) }
    fn date(&mut self) -> R<i64> { Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap_or_default())) }
    fn ty(&mut self) -> R<Ty> { let f = self.take(1)?[0]; let mut t = types_of(self.cfg, &self.s()?); (t.any, t.store) = (f & 1 != 0, f & 2 != 0); Ok(t) }
    fn heads(&mut self) -> R<Heads> { (0..self.many()?).map(|_| Ok((self.s()?, self.ty()?))).collect() }
    fn list(&mut self) -> R<Vec<Cargo>> { (0..self.many()?).map(|_| self.get()).collect() }
    fn rows(&mut self) -> R<Vec<Vec<Cargo>>> { (0..self.many()?).map(|_| self.list()).collect() }
    fn twigs(&mut self) -> R<Vec<Twig>> { (0..self.many()?).map(|_| Ok(Twig { cells: self.list()?, kids: self.twigs()? })).collect() }
    fn error(&mut self, more: bool) -> R<Exc> {
        let mut x = Exc::from(self.s()?);
        x.place = self.s()?;
        if !more { return Ok(x) }
        let texts = [self.s()?, self.s()?, self.s()?, self.s()?];
        let (line, raised) = (self.n()? as u32, self.take(1)?[0] != 0);
        let calls = (0..self.many()?).map(|_| self.s()).collect::<R<_>>()?;
        let cause = if self.take(1)?[0] == 0 { None } else { let more = self.take(1)?[0] == b'J'; Some(self.error(more)?) };
        Ok(x.kept((texts, line, raised, calls, cause)))
    }
    fn get(&mut self) -> R<Cargo> {
        Ok(match self.take(1)?[0] {
            b'U' => Cargo::None, b'Z' => Cargo::Null, b'T' => Cargo::Bool(true), b'F' => Cargo::Bool(false),
            b'N' => Cargo::Num(self.s()?.parse().map_err(|_| "ХранилищеЗначения: данные испорчены")?),
            b'S' => Cargo::Text(self.s()?), b'D' => Cargo::Date(self.date()?),
            b'R' => {
                let u: [u8; 16] = self.take(16)?.try_into().unwrap_or_default();
                let id = self.take(16)?.try_into().unwrap_or_default();
                Cargo::Ref(*self.cfg.by_uuid.get(&u).ok_or("ХранилищеЗначения: ссылка на объект, которого нет в конфигурации")?, id)
            }
            b'E' => Cargo::Sys(self.s()?, self.s()?), b'Y' => Cargo::Type(self.s()?), b'A' => Cargo::Array(self.list()?),
            b'M' => Cargo::Struct((0..self.many()?).map(|_| Ok((self.s()?, self.get()?))).collect::<R<_>>()?),
            b'K' => Cargo::Map((0..self.many()?).map(|_| Ok((self.get()?, self.get()?))).collect::<R<_>>()?),
            b'd' => Cargo::Part(self.s()?, (0..self.many()?).map(|_| Ok((self.s()?, self.get()?))).collect::<R<_>>()?, self.list()?),
            b'j' => Cargo::Plan(Box::new(crate::schedule::Schedule::read(&self.s()?)?)),
            b'p' => Cargo::Plain(self.s()?, Box::new(self.get()?)),
            b'P' => Cargo::Pair(Box::new((self.get()?, self.get()?))),
            b'W' => Cargo::Table(self.heads()?, self.rows()?), b'L' => Cargo::Choice(self.rows()?), b'G' => Cargo::Tree(self.heads()?, self.twigs()?),
            b'Q' => Cargo::Types(self.ty()?), b'O' => Cargo::Doc(self.s()?),
            b'H' => Cargo::Moment(self.date()?, Box::new(self.get()?)),
            b'B' => { let y = self.take(1)?[0] != 0; Cargo::Bound(Box::new(self.get()?), y) }
            b'!' => Cargo::Error(self.error(false)?), b'J' => Cargo::Error(self.error(true)?),
            b'X' => Cargo::Bytes(self.bytes()?), b'I' => Cargo::Picture(Some(self.bytes()?).filter(|b| !b.is_empty())),
            b'f' => Cargo::Band(Box::new(self.get()?)), b'w' => Cargo::Sheet(Box::new(crate::jobs::Paper::unpack(&self.get()?).ok_or("ХранилищеЗначения: данные испорчены")?)),
            b'C' => Cargo::Fixed(Box::new(self.get()?)), b'V' => Cargo::Store(self.bytes()?),
            _ => return Err("ХранилищеЗначения: данные записаны более новой версией программы".into()),
        })
    }
}

impl Interp {
    /// `Новый ХранилищеЗначения(Значение, Сжатие)`: `hard` packs a small one, too.
    pub(crate) fn store_new(&self, v: &Value, hard: bool) -> Res<Vec<u8>> {
        if matches!(v, Value::Undefined) { return Ok(vec![]) }
        let mut o = Out { cfg: &self.cfg, b: vec![] };
        o.put(&Cargo::of(v)?)?;
        let small = if hard || o.b.len() >= PACK { Some(crate::zlib::deflate(&o.b)).filter(|z| z.len() < o.b.len()) } else { None };
        let mut b = MARK.to_vec();
        b.push(small.is_some() as u8);
        b.extend(small.unwrap_or(o.b));
        Ok(b)
    }
    /// `Получить()`
    pub(crate) fn store_value(&self, b: &[u8]) -> Res<Value> {
        if b.is_empty() { return Ok(Value::Undefined) }
        let Some((zip, rest)) = b.strip_prefix(MARK).and_then(|r| r.split_first()) else { return Err("ХранилищеЗначения записано другой программой: его содержимое сохранено, но не читается".into()) };
        let plain = if *zip == 1 { crate::zlib::inflate(rest)? } else { rest.to_vec() };
        Ok(In { cfg: &self.cfg, b: &plain }.get()?.value())
    }
}
