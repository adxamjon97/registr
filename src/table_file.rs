//! Large tables in files that other programs read: `ЗаписатьТаблицуВФайл`, `ПрочитатьТаблицуИзФайла` and `registr export`. The format is said by the name: .parquet, .csv (RFC 4180, UTF-8), .csv.gz.
//! Rows go to the file in groups, so that memory does not grow with their number; the file gets its name only when it is whole.
use crate::called::Texts;
use crate::hash::crc32;
use crate::interp::{truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::lexer::Sym;
use crate::meta::{Ty, ANY_FRACTION};
use crate::objects::{Col, Obj, Table};
use crate::parquet::{self, Kind, CELLS, R};
use crate::value::{self, Value};
use crate::wire::said;
use crate::xml::date_text;
use crate::zlib;
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A text file is read whole: no longer than this, unpacked.
const TEXT: usize = 1 << 30;
/// So many digits after the point has a number about which nobody has said it, unless the first rows want more.
const FRACTION: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Format { Parquet, Csv, Gz }
fn format(said: &str, path: &str) -> R<Format> {
    let (s, p) = (said.trim().to_lowercase(), path.trim().to_lowercase());
    let of = |t: &str| [(".parquet", Format::Parquet), (".csv", Format::Csv), (".csv.gz", Format::Gz)].into_iter().find(|f| t.ends_with(f.0)).map(|f| f.1);
    of(&if s.is_empty() { p } else { format!(".{}", s.trim_start_matches('.')) }).ok_or_else(|| "Формат файла таблицы: parquet, csv или csv.gz".into())
}
/// What the last parameter says.
#[derive(Clone)]
struct Said { sep: u8, head: bool, /** References by their texts, not by their identifiers. */ shown: bool, every: usize, /** Texts of CSV become numbers, dates, booleans. */ guess: bool, skip: u64, first: u64 }
impl Default for Said { fn default() -> Said { Said { sep: b',', head: true, shown: false, every: 50_000, guess: false, skip: 0, first: u64::MAX } } }
impl Said {
    fn of(i: &Interp, v: Option<&Value>, write: bool) -> Res<Said> {
        let mut s = Said::default();
        let Some(v) = v else { return Ok(s) };
        let all = match v { Value::Obj(o) => match &**o { Obj::Struct(x) => x.borrow().clone(), Obj::Fixed(x) => if let Obj::Struct(x) = &**x { x.borrow().clone() } else { vec![] }, _ => return Err("Параметры файла таблицы: нужна структура".into()) }, _ => return Err("Параметры файла таблицы: нужна структура".into()) };
        for n in &all {
            let odd = || Exc::from(format!("Параметры файла таблицы: неверное значение «{}»", n.name));
            let count = || crate::interp::secs(&n.value).ok().and_then(|n| u64::try_from(n).ok()).ok_or_else(odd);
            match (&*n.low, write) {
                ("разделитель" | "separator", _) => { let t = i.text(&n.value)?; s.sep = match t.as_bytes() { [b] if b.is_ascii() && !matches!(b, b'"' | b'\r' | b'\n') => *b, _ => return Err(odd()) } }
                ("заголовок" | "header", _) => s.head = truth(&n.value)?,
                ("ссылки" | "references", true) => s.shown = match i.text(&n.value)?.to_lowercase().as_str() { "представление" | "presentation" => true, "идентификатор" | "id" => false, _ => return Err("Параметры файла таблицы: Ссылки: «Идентификатор» или «Представление»".into()) },
                ("строквгруппе" | "rowspergroup", true) => s.every = count()?.clamp(1, 1_000_000) as usize,
                ("определятьтипы" | "detecttypes", false) => s.guess = truth(&n.value)?,
                ("пропустить" | "skip", false) => s.skip = count()?, ("первые" | "first", false) => s.first = count()?,
                _ => return Err(format!("Параметры файла таблицы: неизвестный параметр «{}»", n.name).into()),
            }
        }
        Ok(s)
    }
}

// ---- texts of values
/// A number as other programs write it, too: no zeros in front, a point, not longer than we can keep.
fn number(t: &str) -> Option<Decimal> {
    let b = t.strip_prefix('-').unwrap_or(t);
    let (w, f) = b.split_once('.').unwrap_or((b, "0"));
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
    if !digits(w) || !digits(f) || w.len() > 1 && w.starts_with('0') || w.len() + f.len() > 28 { return None }
    t.parse().ok()
}
/// `2026-02-28`, `2026-02-28T23:59:59`, the same with a space.
fn date(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if !t.is_ascii() || !matches!(b.len(), 10 | 19) || b[4] != b'-' || b[7] != b'-' || b.len() == 19 && (!matches!(b[10], b'T' | b' ') || b[13] != b':' || b[16] != b':') { return None }
    let n = |a: usize, z: usize| t.get(a..z).filter(|x| x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse::<i64>().ok());
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, mi, s) = if b.len() == 19 { (n(11, 13)?, n(14, 16)?, n(17, 19)?) } else { (0, 0, 0) };
    if !(1..=3999).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > value::days_in_month(y, m) || h > 23 || mi > 59 || s > 59 { return None }
    Some(value::make_date(y, m, d, h, mi, s))
}
fn boolean(t: &str) -> Option<bool> { match t { "true" => Some(true), "false" => Some(false), _ => None } }
/// A value that is plain in a file: a reference, a value of an enumeration and the like become texts.
fn simple(i: &Interp, v: Value, texts: &Texts, shown: bool) -> Res<Value> {
    Ok(match &v {
        Value::Undefined | Value::Null | Value::Bool(_) | Value::Num(_) | Value::Date(_) | Value::Str(_) => v,
        Value::Ref(m, id) => Value::str(&if !shown { value::uuid(id).text() } else if let Some(t) = texts.get(&(*m, *id)) { t.clone() } else { i.text(&v)? }),
        Value::Sys(..) | Value::Type(_) => Value::str(&i.text(&v)?),
        Value::Obj(o) => if matches!(&**o, Obj::Bytes(_)) { v } else { return Err(format!("значение типа «{}» нельзя записать в файл таблицы", o.type_name()).into()) },
    })
}
/// The one text of a simple value.
fn text(v: &Value) -> String { match v { Value::Bool(b) => b.to_string(), Value::Num(n) => n.normalize().to_string(), Value::Date(d) => date_text(*d), Value::Obj(o) => if let Obj::Bytes(b) = &**o { crate::picture::base64(b) } else { String::new() }, v => v.text() } }

// ---- types of columns
/// What stands in a column.
#[derive(Default)]
struct Seen { num: bool, boolean: bool, date: bool, text: bool, bytes: bool, /** Digits before the point and after it. */ whole: u32, frac: u32 }
impl Seen {
    fn see(&mut self, v: &Value) {
        match v {
            Value::Undefined | Value::Null => {}
            Value::Num(n) => { self.num = true; let mut n = *n; if n.scale() > self.frac { n = n.normalize(); self.frac = self.frac.max(n.scale()) } let w = n.trunc().mantissa().unsigned_abs(); if w > 0 { self.whole = self.whole.max(w.ilog10() + 1) } }
            Value::Bool(_) => self.boolean = true, Value::Date(_) => self.date = true, Value::Obj(o) if matches!(&**o, Obj::Bytes(_)) => self.bytes = true, _ => self.text = true,
        }
    }
    fn kinds(&self) -> usize { [self.num, self.boolean, self.date, self.text, self.bytes].iter().filter(|x| **x).count() }
}
/// `whole`: all the rows were seen, no others will come.
fn kind(ty: &Ty, s: &Seen, all: bool) -> R<Kind> {
    if s.kinds() > 1 || !all && ty.mixed() { return Ok(Kind::Text) }
    let sole = !ty.mixed() && ty.sys.is_none();
    Ok(if s.num || s.kinds() == 0 && sole && ty.num.is_some() {
        let f = ty.num.filter(|f| *f < ANY_FRACTION && sole);
        let digits = if f.is_some() { ty.fine.0.as_ref().map_or(0, |f| f.digits) } else { 0 };
        let scale = f.unwrap_or(if all { 0 } else { FRACTION }).max(s.frac);
        let whole = digits.saturating_sub(f.unwrap_or(0)).max(s.whole);
        if scale == 0 && whole <= 18 { return Ok(Kind::Int) }
        if whole + scale > 38 { return Err(format!("нужно {whole} цифр до запятой и {scale} после, а в файл помещается 38: округлите числа, например ВЫРАЗИТЬ(… КАК ЧИСЛО(28, 2))")) }
        // more rows may have longer numbers, if nobody has said how long they are
        Kind::Decimal { digits: if digits > 0 || all { let n = whole + scale; if digits > 0 && n <= digits { digits } else if n <= 18 { 18 } else { 38 } } else { 38 }, scale }
    } else if s.boolean || s.kinds() == 0 && sole && ty.boolean { Kind::Bool } else if s.date || s.kinds() == 0 && sole && ty.date { Kind::Date } else if s.bytes { Kind::Bytes } else { Kind::Text })
}

// ---- writing
enum Out { Parquet(parquet::Writer<BufWriter<File>>), Csv(BufWriter<File>), Gz(BufWriter<File>, u32, u32) }
struct Export { path: PathBuf, /** Where it is until it is whole. */ draft: PathBuf, format: Format, said: Said, out: Option<Out>, rows: u64 }
impl Drop for Export { fn drop(&mut self) { if !self.draft.as_os_str().is_empty() { self.out = None; let _ = std::fs::remove_file(&self.draft); } } }
fn cell(o: &mut String, v: &Value, sep: u8) {
    let t: std::borrow::Cow<str> = match v { Value::Undefined | Value::Null => return, Value::Str(t) => (&**t).into(), v => text(v).into() };
    // a text that looks like a number stands in quotes, so that it comes back as a text
    let quoted = matches!(v, Value::Str(_)) && (t.is_empty() || number(&t).is_some() || date(&t).is_some() || boolean(&t).is_some()) || t.bytes().any(|b| b == sep || matches!(b, b'"' | b'\r' | b'\n')) || t.starts_with([' ', '\u{feff}']) || t.ends_with(' ');
    if quoted { o.push('"'); o.push_str(&t.replace('"', "\"\"")); o.push('"') } else { o.push_str(&t) }
}
impl Export {
    fn new(path: &str, format: Format, said: Said) -> R<Export> {
        let path = PathBuf::from(path);
        crate::allow::write(&path)?;
        if path.is_dir() { return Err(format!("{}: это папка", path.display())) }
        let mut n = path.clone().into_os_string();
        n.push(format!(".{}.part", value::hex(&crate::db::new_id()[..4])));
        Ok(Export { path, draft: n.into(), format, said, out: None, rows: 0 })
    }
    fn fail(&self) -> impl Fn(std::io::Error) -> String { let p = self.path.display().to_string(); move |e| format!("{p}: {e}") }
    /// Starts the file: names of columns, their types.
    fn start(&mut self, cols: &[(String, Ty)], kinds: impl FnOnce() -> R<Vec<Kind>>) -> R<()> {
        if cols.is_empty() { return Err("В таблице нет колонок".into()) }
        let fail = self.fail();
        let made = || File::create(&self.draft).map(|f| BufWriter::with_capacity(1 << 18, f)).map_err(&fail);
        self.out = Some(match self.format {
            Format::Parquet => { let k = kinds()?; Out::Parquet(parquet::Writer::new(made()?, cols.iter().map(|c| c.0.clone()).zip(k).collect())?) }
            Format::Csv => Out::Csv(made()?),
            Format::Gz => { let mut f = made()?; f.write_all(&[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF]).map_err(&fail)?; Out::Gz(f, 0, 0) }
        });
        if self.said.head && self.format != Format::Parquet { let mut o = String::new(); for (k, c) in cols.iter().enumerate() { if k > 0 { o.push(self.said.sep as char) } cell(&mut o, &Value::str(&c.0), self.said.sep) } o.push_str("\r\n"); self.put(o.as_bytes())? }
        Ok(())
    }
    fn put(&mut self, b: &[u8]) -> R<()> {
        let fail = self.fail();
        match &mut self.out { Some(Out::Csv(f)) => f.write_all(b), Some(Out::Gz(f, sum, n)) => { *sum = crc32(b, *sum); *n = n.wrapping_add(b.len() as u32); f.write_all(&zlib::deflate_part(b)) } _ => Ok(()) }.map_err(fail)
    }
    /// Rows of one part. `all`: there are no others, what stands in them says the types; else the types of the columns do.
    fn add(&mut self, i: &Interp, cols: &[(String, Ty)], mut rows: Vec<Vec<Value>>, seen: Option<&[Seen]>) -> Res<()> {
        i.db.go_on()?;
        let named = |c: usize, x: String| Exc::from(format!("Колонка «{}»: {x}", cols[c].0));
        let texts = if self.said.shown { i.texts_of(rows.iter().flatten())? } else { Texts::default() };
        for r in &mut rows { for (c, v) in r.iter_mut().enumerate() { if !matches!(v, Value::Undefined | Value::Null | Value::Bool(_) | Value::Num(_) | Value::Date(_) | Value::Str(_)) { *v = simple(i, std::mem::replace(v, Value::Undefined), &texts, self.said.shown).map_err(|x| named(c, x.text.clone()))? } } }
        if self.out.is_none() {
            let kinds = || cols.iter().enumerate().map(|(c, x)| match seen { Some(s) => kind(&x.1, &s[c], true), None => { let mut s = Seen::default(); for r in &rows { s.see(&r[c]) } kind(&x.1, &s, false) } }.map_err(|e| named(c, e).text.clone())).collect();
            self.start(cols, kinds)?;
        }
        self.rows += rows.len() as u64;
        if let Some(Out::Parquet(w)) = &mut self.out {
            for c in 0..cols.len() { if w.kind(c) == Kind::Text { for r in &mut rows { if !matches!(r[c], Value::Undefined | Value::Null | Value::Str(_)) { r[c] = Value::str(&text(&r[c])) } } } }
            return Ok(w.group(&rows)?)
        }
        let mut o = String::new();
        for r in &rows {
            let from = o.len();
            for (k, v) in r.iter().enumerate() { if k > 0 { o.push(self.said.sep as char) } cell(&mut o, v, self.said.sep) }
            // a line with nothing would be no row
            if o.len() == from { o.push_str("\"\"") }
            o.push_str("\r\n");
        }
        Ok(self.put(o.as_bytes())?)
    }
    fn finish(mut self) -> R<u64> {
        let fail = self.fail();
        let f = match self.out.take() {
            Some(Out::Parquet(w)) => w.finish()?, Some(Out::Csv(f)) => f,
            Some(Out::Gz(mut f, sum, n)) => { f.write_all(&[&zlib::END[..], &sum.to_le_bytes(), &n.to_le_bytes()].concat()).map_err(&fail)?; f }
            None => return Err("Файл таблицы не начат".into()),
        };
        f.into_inner().map_err(|e| fail(e.into_error()))?.sync_all().map_err(&fail)?;
        std::fs::rename(&self.draft, &self.path).map_err(&fail)?;
        self.draft = PathBuf::new();
        Ok(self.rows)
    }
}
/// Writes rows that are all here. `at` gives a row by its number.
fn write_all(i: &Interp, mut x: Export, cols: &[(String, Ty)], n: usize, at: &dyn Fn(usize, &mut dyn FnMut(&[Value]))) -> Res<u64> {
    let mut seen: Vec<Seen> = cols.iter().map(|_| Seen::default()).collect();
    if x.format == Format::Parquet { for k in 0..n { at(k, &mut |r| for (s, v) in seen.iter_mut().zip(r) { s.see(v) }) } }
    let mut from = 0;
    while from < n || x.out.is_none() {
        let to = n.min(from + x.said.every);
        let mut part = Vec::with_capacity(to - from);
        for k in from..to { at(k, &mut |r| part.push(r.to_vec())) }
        x.add(i, cols, part, Some(&seen))?;
        from = to;
    }
    Ok(x.finish()?)
}
impl Interp {
    /// `registr export`: the rows of the last query of a text go to a file, with the rights of the user as any query has. Gives their number.
    pub fn export_query(&self, query: &str, path: &str, shown: bool) -> Res<u64> {
        let said = Said { shown, ..Default::default() };
        let every = said.every;
        let x = Rc::new(RefCell::new(Export::new(path, format("", path)?, said)?));
        let to = x.clone();
        *self.sink.borrow_mut() = Some(crate::query::Sink { every, to: Rc::new(move |i, r| to.borrow_mut().add(i, &r.cols, r.rows, None)) });
        let r = self.query(query, &Rc::new(Obj::Struct(Default::default())));
        *self.sink.borrow_mut() = None;
        let mut last = r?.pop().unwrap_or_default();
        let mut x = Rc::try_unwrap(x).map_err(|_| "Запрос еще работает")?.into_inner();
        if x.out.is_none() { let rows = std::mem::take(&mut last.rows); return write_all(self, x, &last.cols, rows.len(), &|k, f| f(&rows[k])) }
        if !last.rows.is_empty() { x.add(self, &last.cols, last.rows, None)? }
        Ok(x.finish()?)
    }
    pub(crate) fn table_file_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        let named = |k: usize| said(a, k).map_or(Ok(String::new()), |v| self.text(v));
        Some(match low {
            // (Таблица, ИмяФайла, Формат, Параметры); gives the number of rows
            "записатьтаблицувфайл" | "writetabletofile" => (|| {
                let path = self.text(need(a, 1)?)?;
                if path.trim().is_empty() { return Err("Не указано имя файла".into()) }
                let (f, s) = (format(&named(2)?, &path)?, Said::of(self, said(a, 3), true)?);
                let n = match need(a, 0)? {
                    Value::Obj(o) => match &**o {
                        Obj::Table(t) => {
                            let cols: Vec<_> = t.cols.borrow().iter().map(|c| (c.name.to_string(), c.ty.clone())).collect();
                            let rows = t.rows.borrow().clone();
                            Some(write_all(self, Export::new(&path, f, s)?, &cols, rows.len(), &|k, f| f(&crate::table::cells(&rows[k])))?)
                        }
                        Obj::Result(r) => Some(write_all(self, Export::new(&path, f, s)?, &r.cols, r.rows.len(), &|k, f| f(&r.rows[k]))?),
                        _ => None,
                    },
                    _ => None,
                };
                n.map(|n| Value::Num(n.into())).ok_or_else(|| "ЗаписатьТаблицуВФайл: нужна ТаблицаЗначений или РезультатЗапроса".into())
            })(),
            // (ИмяФайла, Формат, Параметры)
            "прочитатьтаблицуизфайла" | "readtablefromfile" => (|| {
                let path = self.text(need(a, 0)?)?;
                let (f, s) = (format(&named(1)?, &path)?, Said::of(self, said(a, 2), false)?);
                crate::allow::read(&path)?;
                let file = File::open(&path).map_err(|e| format!("{path}: {e}"))?;
                self.table_read(file, f, &s).map_err(|x| format!("{path}: {}", x.text).into())
            })(),
            _ => return None,
        })
    }
    fn table_read(&self, file: File, f: Format, s: &Said) -> Res {
        if f == Format::Parquet {
            let mut p = parquet::File::open(BufReader::new(file))?;
            let t = table(p.names());
            p.rows(s.skip, s.first, &self.session_zone()?, &|| self.db.go_on(), &mut |r| { t.push(r); })?;
            return Ok(Value::obj(Obj::Table(t)))
        }
        let mut b = vec![];
        file.take(TEXT as u64 + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
        if b.len() > TEXT { return Err(format!("CSV: файл больше {} МБ", TEXT >> 20).into()) }
        if f == Format::Gz { b = zlib::gunzip(&b, TEXT).map_err(|x| if x == zlib::LONG { format!("CSV: распакованный файл больше {} МБ", TEXT >> 20) } else { x })? }
        let t = std::str::from_utf8(&b).map_err(|_| "CSV: файл не в UTF-8")?;
        Ok(Value::obj(Obj::Table(csv(t.strip_prefix('\u{feff}').unwrap_or(t), s)?)))
    }
}

// ---- reading
/// An empty table with these columns. A name that cannot be one of a column is mended, the title keeps it.
fn table(names: Vec<String>) -> Table {
    let t = Table::default();
    let mut known = std::collections::HashSet::new();
    for (k, n) in names.into_iter().enumerate() {
        let mut m: String = n.trim().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
        if m.is_empty() { m = format!("Колонка{}", k + 1) }
        if !m.starts_with(|c: char| c.is_alphabetic() || c == '_') { m.insert(0, '_') }
        let mut s = Sym::new(&m);
        let mut more = k + 1;
        while !known.insert(s.low.clone()) { s = Sym::new(&format!("{m}_{more}")); more += 1 }
        if *s.name != *n && !n.is_empty() { t.titles.borrow_mut().insert(s.low.clone(), (Some(n), 0)); }
        t.cols.borrow_mut().push(Col { name: s.name, low: s.low, ty: Ty { any: true, ..Default::default() } });
    }
    t
}
struct Csv<'a> { t: &'a str, at: usize, sep: u8, line: usize }
impl Csv<'_> {
    /// The next row: each text and whether it stood in quotes; `None`: no more.
    fn row(&mut self, to: &mut Vec<(String, bool)>) -> R<bool> {
        to.clear();
        let b = self.t.as_bytes();
        if self.at >= b.len() { return Ok(false) }
        loop {
            let from = self.at;
            if b.get(from) == Some(&b'"') {
                let (line, mut s, mut start) = (self.line, String::new(), from + 1);
                loop {
                    let k = b[start..].iter().position(|c| *c == b'"').ok_or_else(|| format!("CSV: строка {line}: кавычка не закрыта"))? + start;
                    s.push_str(&self.t[start..k]);
                    if b.get(k + 1) != Some(&b'"') { self.at = k + 1; break }
                    s.push('"');
                    start = k + 2;
                }
                self.line += s.matches('\n').count();
                if self.at < b.len() && b[self.at] != self.sep && !matches!(b[self.at], b'\r' | b'\n') { return Err(format!("CSV: строка {}: после закрывающей кавычки есть текст", self.line)) }
                to.push((s, true));
            } else {
                self.at = b[from..].iter().position(|c| *c == self.sep || matches!(c, b'\r' | b'\n')).map_or(b.len(), |k| from + k);
                to.push((self.t[from..self.at].into(), false));
            }
            match b.get(self.at) {
                Some(c) if *c == self.sep => self.at += 1,
                None => return Ok(true),
                Some(c) => { self.at += 1; if *c == b'\r' && b.get(self.at) == Some(&b'\n') { self.at += 1 } self.line += 1; return Ok(true) }
            }
        }
    }
}
fn csv(t: &str, s: &Said) -> R<Table> {
    let mut c = Csv { t, at: 0, sep: s.sep, line: 1 };
    let mut r = vec![];
    if s.head { c.row(&mut r)?; }
    let mut names: Option<Vec<String>> = s.head.then(|| r.drain(..).map(|x| x.0).collect());
    let (mut rows, mut skip, mut cells): (Vec<Vec<Value>>, _, u64) = (vec![], s.skip, 0);
    // whether all the texts of a column are numbers, dates, booleans
    let mut may: Vec<[bool; 3]> = vec![];
    while (rows.len() as u64) < s.first {
        let line = c.line;
        if !c.row(&mut r)? { break }
        let wide = names.get_or_insert_with(|| (1..=r.len()).map(|k| format!("Колонка{k}")).collect()).len();
        if may.is_empty() { may = vec![[true; 3]; wide] }
        // an empty line, mostly the last one
        if wide > 1 && matches!(&r[..], [(t, false)] if t.is_empty()) { continue }
        if r.len() != wide { return Err(format!("CSV: строка {line}: значений {}, а колонок {wide}", r.len())) }
        if skip > 0 { skip -= 1; continue }
        cells += wide as u64;
        if cells > CELLS { return Err(format!("В файле больше {CELLS} значений: читайте его по частям, параметры Пропустить и Первые")) }
        rows.push(r.iter().zip(&mut may).map(|((t, quoted), may)| {
            if s.guess { if t.is_empty() && !quoted { return Value::Undefined } *may = [may[0] && !quoted && number(t).is_some(), may[1] && !quoted && date(t).is_some(), may[2] && !quoted && boolean(t).is_some()] }
            Value::str(t)
        }).collect());
    }
    let t = table(names.unwrap_or_default());
    for mut r in rows {
        if s.guess { for (v, may) in r.iter_mut().zip(&may) { if let Value::Str(t) = &*v { let x = if may[0] { number(t).map(Value::Num) } else if may[1] { date(t).map(Value::Date) } else if may[2] { boolean(t).map(Value::Bool) } else { None }; if let Some(x) = x { *v = x } } } }
        t.push(r);
    }
    Ok(t)
}
/// The text of a query that is given itself or lies in a file.
pub fn query_text(t: &str) -> R<String> { let p = Path::new(t); if t.len() < 4096 && !t.contains('\n') && p.is_file() { std::fs::read(p).map(|b| crate::files::decode(&b, crate::files::Code::Utf8)).map_err(|e| format!("{t}: {e}")) } else { Ok(t.into()) } }
