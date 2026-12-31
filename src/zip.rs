//! `ЗаписьZipФайла` and `ЧтениеZipФайла` after the public APPNOTE of the format: stored and deflated entries, names in UTF-8 or cp866, the old password cipher.
//! An archive comes from strangers, so nothing in it is believed: names may not lead out of the folder, links are not made, entries may not lie on each other, and what comes out has a limit.
//! Not here: AES, archives of 4 GB and more, archives in several volumes.
use crate::files::{decode, encode, Code};
use crate::hash::crc32;
use crate::interp::{Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::raw::Stream;
use crate::value::{self, Value};
use crate::wire::{choice, obj, said, thing, Thing};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type R<T> = Result<T, String>;
/// So much may come out of any archive; of a big one, so many times its size.
const FREE: u64 = 256 << 20;
const TIMES: u64 = 100;
const AES: &str = "Шифрование AES в архивах ZIP пока не поддерживается, есть Zip20";
/// `REGISTR_ZIP_LIMIT`: megabytes, for whoever knows his archives.
fn limit(size: u64) -> u64 { std::env::var("REGISTR_ZIP_LIMIT").ok().and_then(|s| s.trim().parse::<u64>().ok()).map_or_else(|| FREE.max(size.saturating_mul(TIMES)), |m| m.saturating_mul(1 << 20)) }
fn too_big(n: u64, max: u64) -> String { format!("Архив: после распаковки {} МБ, это больше предела в {} МБ. Если архиву можно верить, задайте предел в мегабайтах переменной REGISTR_ZIP_LIMIT", n >> 20, max >> 20) }

/// The cipher of the first zip programs. It stops a curious person and not a skilled one.
struct Keys(u32, u32, u32);
impl Keys {
    fn new(password: &[u8]) -> Keys { let mut k = Keys(0x1234_5678, 0x2345_6789, 0x3456_7890); for b in password { k.turn(*b) } k }
    fn step(b: u8, c: u32) -> u32 { !crc32(&[b], !c) }
    fn turn(&mut self, b: u8) { self.0 = Keys::step(b, self.0); self.1 = self.1.wrapping_add(self.0 & 0xFF).wrapping_mul(134_775_813).wrapping_add(1); self.2 = Keys::step((self.1 >> 24) as u8, self.2) }
    fn mask(&self) -> u8 { let t = (self.2 | 2) as u16; (t.wrapping_mul(t ^ 1) >> 8) as u8 }
    fn open(&mut self, d: &mut [u8]) { for b in d { *b ^= self.mask(); self.turn(*b) } }
    fn close(&mut self, d: &mut [u8]) { for b in d { let x = *b; *b ^= self.mask(); self.turn(x) } }
}
/// `ЭлементZipФайла`: as the list at the end of the archive has it.
#[derive(Clone, Debug)]
pub struct Entry { pub name: String, flags: u16, method: u16, time: u32, crc: u32, packed: u64, size: u64, attrs: u32, unix: bool, at: u64 }
impl Entry {
    fn folder(&self) -> bool { self.name.ends_with('/') }
    fn secret(&self) -> bool { self.flags & 1 != 0 }
    fn date(&self) -> i64 {
        let (d, t) = (self.time >> 16, self.time & 0xFFFF);
        let (y, m, day) = (1980 + (d >> 9) as i64, (d >> 5 & 15) as i64, (d & 31) as i64);
        if !(1..=12).contains(&m) || day < 1 || day > value::days_in_month(y, m) { return 0 }
        value::make_date(y, m, day, (t >> 11).min(23) as i64, (t >> 5 & 63).min(59) as i64, ((t & 31) * 2).min(59) as i64)
    }
}
fn dos(t: i64) -> u32 { let (y, m, d, h, mi, s) = value::split_date(t); if !(1980..=2107).contains(&y) { return 0x0021_0000 } (((y - 1980) << 25) | (m << 21) | (d << 16) | (h << 11) | (mi << 5) | (s / 2)) as u32 }
fn u16_at(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32_at(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

/// `ЧтениеZipФайла`. `shift`: how many bytes stand before the archive in its file.
#[derive(Default)]
pub struct Unzip { from: Option<Rc<Stream>>, own: bool, shift: u64, pub(crate) all: Vec<Rc<Entry>>, comment: String, password: Vec<u8> }
impl Unzip {
    fn read(s: Rc<Stream>, own: bool, password: Vec<u8>) -> R<Unzip> {
        const BAD: &str = "Это не архив ZIP, или он повреждён";
        let size = s.size()?;
        let tail = size.min(22 + 65_535);
        s.seek(size - tail)?;
        let t = s.take(tail as usize)?;
        // the comment stands after the end mark and its length must fit
        let e = (0..(t.len() + 1).saturating_sub(22)).rev().find(|i| t[*i..].starts_with(b"PK\x05\x06") && i + 22 + u16_at(&t, i + 20) as usize <= t.len()).ok_or(BAD)?;
        let end = &t[e..];
        if u16_at(end, 4) != 0 || u16_at(end, 8) != u16_at(end, 10) { return Err("Архив ZIP из нескольких томов не поддерживается".into()) }
        let (count, len, at) = (u16_at(end, 10) as usize, u32_at(end, 12) as u64, u32_at(end, 16) as u64);
        if count == 0xFFFF || len == 0xFFFF_FFFF || at == 0xFFFF_FFFF { return Err("Архив ZIP64 (4 ГБ и больше или 65535 файлов и больше) пока не поддерживается".into()) }
        let list = size - tail + e as u64;
        let shift = list.checked_sub(len + at).ok_or(BAD)?;
        s.seek(shift + at)?;
        let d = s.take(len as usize)?;
        let (mut p, mut all) = (0, vec![]);
        for _ in 0..count {
            let h = d.get(p..p + 46).filter(|h| h.starts_with(b"PK\x01\x02")).ok_or(BAD)?;
            let (n, x, c) = (u16_at(h, 28) as usize, u16_at(h, 30) as usize, u16_at(h, 32) as usize);
            let name = d.get(p + 46..p + 46 + n).ok_or(BAD)?;
            let flags = u16_at(h, 8);
            // old programs of Windows and DOS write names in cp866, others forget to say that theirs are in UTF-8
            let name = match std::str::from_utf8(name) { Ok(t) => t.to_string(), Err(_) if flags & 0x800 == 0 => decode(name, Code::Oem), Err(_) => String::from_utf8_lossy(name).into_owned() }.replace('\\', "/");
            let e = Entry { name, flags, method: u16_at(h, 10), time: u32_at(h, 12), crc: u32_at(h, 16), packed: u32_at(h, 20) as u64, size: u32_at(h, 24) as u64, attrs: u32_at(h, 38), unix: h[5] == 3, at: u32_at(h, 42) as u64 };
            if e.packed == 0xFFFF_FFFF || e.size == 0xFFFF_FFFF || e.at == 0xFFFF_FFFF { return Err("Архив ZIP64 (4 ГБ и больше) пока не поддерживается".into()) }
            all.push(Rc::new(e));
            p += 46 + n + x + c;
        }
        // one piece of data under many names is how a small archive becomes endless
        let mut places: Vec<(u64, u64)> = all.iter().map(|e| (e.at, e.at + 30 + e.packed)).collect();
        places.sort();
        if places.windows(2).any(|w| w[0].1 > w[1].0) || places.last().is_some_and(|l| l.1 > at) { return Err("Архив ZIP повреждён: файлы в нём лежат друг на друге".into()) }
        let c = &end[22..22 + u16_at(end, 20) as usize];
        Ok(Unzip { from: Some(s), own, shift, all, comment: std::str::from_utf8(c).map_or_else(|_| decode(c, Code::Oem), Into::into), password })
    }
    fn content(&self, e: &Entry, password: &[u8], max: u64) -> R<Vec<u8>> {
        let s = self.from.as_ref().ok_or("Архив не открыт")?;
        if e.size > max { return Err(too_big(e.size, max)) }
        if e.method == 99 || e.flags & 0x40 != 0 { return Err(AES.into()) }
        s.seek(self.shift + e.at)?;
        let h = s.take(30)?;
        if h.len() < 30 || !h.starts_with(b"PK\x03\x04") { return Err(format!("Архив ZIP повреждён: «{}»", e.name)) }
        s.seek(self.shift + e.at + 30 + u16_at(&h, 26) as u64 + u16_at(&h, 28) as u64)?;
        let mut d = s.take(e.packed as usize)?;
        if d.len() as u64 != e.packed { return Err(format!("Архив ZIP оборван: «{}»", e.name)) }
        if e.secret() {
            if password.is_empty() { return Err(format!("Файл «{}» в архиве зашифрован: нужен пароль", e.name)) }
            if d.len() < 12 { return Err(format!("Архив ZIP повреждён: «{}»", e.name)) }
            let mut k = Keys::new(password);
            k.open(&mut d);
            // the last byte of the twelve before the data is known
            if d[11] != if e.flags & 8 != 0 { (e.time >> 8) as u8 } else { (e.crc >> 24) as u8 } { return Err(format!("Неверный пароль архива: «{}»", e.name)) }
            d.drain(..12);
        }
        let d = match e.method { 0 => d, 8 => crate::zlib::unpack_raw(&d, e.size as usize).map_err(|x| format!("Архив ZIP повреждён: «{}»: {x}", e.name))?.0, m => return Err(format!("Метод сжатия {m} в архиве ZIP не поддерживается: «{}»", e.name)) };
        if d.len() as u64 != e.size || crc32(&d, 0) != e.crc { return Err(if e.secret() { format!("Неверный пароль архива, или он повреждён: «{}»", e.name) } else { format!("Архив ZIP повреждён: «{}», контрольная сумма не сходится", e.name) }) }
        Ok(d)
    }
    /// Puts an entry into a folder; `paths`: with the folders of the archive.
    fn extract(&self, e: &Entry, to: &Path, paths: bool, password: &[u8], max: u64) -> R<()> {
        let parts = safe(&e.name)?;
        // the kind of a file for Unix: a link is text about another place
        if e.unix && e.attrs >> 28 == 0xA { return Err(format!("Архив ZIP: «{}» — ссылка, такие файлы не распаковываются", e.name)) }
        let Some((last, dirs)) = parts.split_last() else { return Ok(()) };
        let mut p = to.to_path_buf();
        let step = |p: &Path| -> R<()> {
            // a link that lies in the folder already leads out of it as well
            match p.symlink_metadata() { Ok(m) if m.is_symlink() => Err(format!("{}: распаковка через ссылку запрещена", p.display())), Ok(_) => Ok(()), Err(_) => std::fs::create_dir_all(p).map_err(|x| format!("{}: {x}", p.display())) }
        };
        crate::allow::write(&p)?;
        std::fs::create_dir_all(&p).map_err(|x| format!("{}: {x}", p.display()))?;
        if paths { for d in dirs { p.push(d); step(&p)? } }
        if e.folder() { return if paths { p.push(last); step(&p) } else { Ok(()) } }
        p.push(last);
        if p.symlink_metadata().is_ok_and(|m| m.is_symlink()) { return Err(format!("{}: распаковка через ссылку запрещена", p.display())) }
        std::fs::write(&p, self.content(e, password, max)?).map_err(|x| format!("{}: {x}", p.display()))
    }
}
/// The parts of a name, when it stays inside of the folder on every system.
/// The first entry whose name ends so, in the order of the wishes: a picture of the configuration is an archive with sizes for several screens.
pub(crate) fn one_of(bytes: Vec<u8>, wish: &[&str]) -> R<Vec<u8>> {
    let z = Unzip::read(Rc::new(Stream::memory(bytes)), true, vec![])?;
    let e = wish.iter().find_map(|w| z.all.iter().find(|e| e.name.to_lowercase().ends_with(w))).ok_or("В архиве нет картинки PNG")?;
    z.content(e, b"", limit(e.size))
}
fn safe(name: &str) -> R<Vec<&str>> {
    let parts: Vec<&str> = name.trim_end_matches('/').split('/').collect();
    // `a:b` is another disk or a hidden stream on Windows; a device is not a file there, and points and spaces at the end fall off
    let device = |p: &str| { let b = p.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase(); matches!(b.as_str(), "CON" | "PRN" | "AUX" | "NUL") || b.len() == 4 && (b.starts_with("COM") || b.starts_with("LPT")) && b.ends_with(|c: char| c.is_ascii_digit()) };
    let windows = |p: &str| cfg!(windows) && (p.contains(['<', '>', '"', '|', '?', '*']) || p.ends_with(['.', ' ']) || device(p));
    if parts.iter().any(|p| p.is_empty() || matches!(*p, "." | "..") || p.contains(['\0', ':', '\\']) || p.chars().any(|c| c.is_control()) || windows(p)) { return Err(format!("Архив ZIP: недопустимое имя «{}», файл вышел бы за пределы папки", name.chars().filter(|c| !c.is_control()).collect::<String>())) }
    Ok(parts)
}
/// The whole archive into a new folder, with a limit for all of it together.
pub(crate) fn unpack(file: &Path, to: &Path, max: u64, files: usize) -> R<()> {
    let z = Unzip::read(Rc::new(Stream::open(&file.to_string_lossy())?), true, vec![])?;
    if z.all.len() > files || z.all.iter().map(|e| e.size).sum::<u64>() > max { return Err("Архив слишком большой".into()) }
    z.all.iter().try_for_each(|e| z.extract(e, to, true, b"", max))
}
/// A folder with all it has, or one file, into a new archive.
pub(crate) fn pack(from: &Path, to: &Path) -> R<()> {
    fn walk(d: &Path, name: &str, out: &mut Vec<(PathBuf, String)>) -> R<()> {
        let mut v: Vec<_> = std::fs::read_dir(d).map_err(|x| format!("{}: {x}", d.display()))?.flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v { let n = format!("{name}{}", e.file_name().to_string_lossy()); if e.path().is_dir() { walk(&e.path(), &format!("{n}/"), out)? } else { out.push((e.path(), n)) } }
        Ok(())
    }
    let mut files = vec![];
    if from.is_dir() { walk(from, "", &mut files)? } else { files.push((from.into(), from.file_name().unwrap_or_default().to_string_lossy().into_owned())) }
    Zip { to: Some((Rc::new(Stream::create(&to.to_string_lossy())?), Some(to.into()))), files, ..Default::default() }.write()
}
pub(crate) fn entry(z: &Rc<Obj>, i: usize) -> Option<Value> { let Obj::Wire(t) = &**z else { return None }; let Thing::Unzip(z) = &**t else { return None }; z.borrow().all.get(i).map(|e| Value::obj(obj(Thing::Entry(e.clone())))) }

/// `ЗаписьZipФайла`: files wait until `Записать`.
#[derive(Default)]
pub struct Zip { to: Option<(Rc<Stream>, Option<PathBuf>)>, password: Vec<u8>, comment: String, store: bool, files: Vec<(PathBuf, String)>, /** It was written: a new one has to be opened. */ done: bool }
impl Zip {
    fn write(&mut self) -> R<()> {
        let (s, own) = self.to.take().ok_or("Архив не открыт")?;
        self.done = true;
        let (mut list, mut count, start) = (vec![], 0usize, s.at()?);
        const BIG: &str = "Архив ZIP больше 4 ГБ или 65534 файлов пока не поддерживается";
        for (p, name) in std::mem::take(&mut self.files) {
            crate::allow::read(&p)?;
            let bad = |x: std::io::Error| format!("{}: {x}", p.display());
            let folder = name.ends_with('/');
            let time = std::fs::metadata(&p).and_then(|m| m.modified()).map_or(0x0021_0000, |t| dos(crate::files::local(t)));
            if !folder && std::fs::metadata(&p).map_err(bad)?.len() >= u32::MAX as u64 { return Err(BIG.into()) }
            let d = if folder { vec![] } else { std::fs::read(&p).map_err(bad)? };
            let (crc, size) = (crc32(&d, 0), d.len());
            let small = if self.store || d.is_empty() { None } else { Some(crate::zlib::deflate_raw(&d)).filter(|z| z.len() < d.len()) };
            let method: u16 = if small.is_some() { 8 } else { 0 };
            let mut d = small.unwrap_or(d);
            let secret = !self.password.is_empty() && !folder;
            if secret {
                let mut h = vec![0; 12];
                crate::db::random(&mut h).map_err(|x| x.to_string())?;
                h[11] = (crc >> 24) as u8;
                h.append(&mut d);
                Keys::new(&self.password).close(&mut h);
                d = h;
            }
            let at = u32::try_from(s.at()? - start).map_err(|_| BIG)?;
            let flags = if name.is_ascii() { 0 } else { 0x800u16 } | secret as u16;
            let mut h = [20u16.to_le_bytes(), flags.to_le_bytes(), method.to_le_bytes()].concat();
            h.extend(time.to_le_bytes()); h.extend(crc.to_le_bytes());
            h.extend(u32::try_from(d.len()).map_err(|_| BIG)?.to_le_bytes()); h.extend((size as u32).to_le_bytes());
            h.extend(u16::try_from(name.len()).map_err(|_| "Слишком длинное имя файла")?.to_le_bytes()); h.extend([0, 0]);
            s.write(b"PK\x03\x04")?; s.write(&h)?; s.write(name.as_bytes())?; s.write(&d)?;
            // the list at the end says the same once more, and where it is
            list.extend(b"PK\x01\x02\x14\x00"); list.extend(&h);
            list.extend([0; 6]); list.extend((if folder { 0x10u32 } else { 0x20 }).to_le_bytes()); list.extend(at.to_le_bytes());
            list.extend(name.as_bytes());
            count += 1;
        }
        let at = u32::try_from(s.at()? - start).map_err(|_| BIG)?;
        if count >= 0xFFFF { return Err(BIG.into()) }
        let c = self.comment.as_bytes();
        s.write(&list)?;
        s.write(b"PK\x05\x06\0\0\0\0")?;
        for n in [count as u16; 2] { s.write(&n.to_le_bytes())? }
        s.write(&u32::try_from(list.len()).map_err(|_| BIG)?.to_le_bytes())?; s.write(&at.to_le_bytes())?;
        s.write(&u16::try_from(c.len()).map_err(|_| "Слишком длинный комментарий архива")?.to_le_bytes())?; s.write(c)?;
        if own.is_some() { s.close(); }
        Ok(())
    }
}
impl Interp {
    /// A password goes as Russian programs of Windows take it when it is not ASCII.
    fn zip_key(&self, v: Option<&Value>) -> Res<Vec<u8>> { Ok(match v { None => vec![], Some(v) => { let t = self.text(v)?; if t.is_ascii() { t.into_bytes() } else { encode(&t, Code::Oem) } } }) }
    pub(crate) fn zip_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        let t = match low { "чтениеzipфайла" | "чтениефайлаархива" => Thing::Unzip(Default::default()), "записьzipфайла" => Thing::Zip(Default::default()), _ => return Ok(None) };
        if said(a, 0).is_some() { self.zip_call(&t, "открыть", a)?; }
        Ok(Some(t))
    }
    pub(crate) fn zip_get(&self, o: &Rc<Obj>, t: &Thing, low: &str) -> Option<Value> {
        match t {
            Thing::Unzip(z) => Some(match low { "элементы" | "items" => Value::obj(obj(Thing::Entries(o.clone()))), "комментарий" | "comment" => Value::str(&z.borrow().comment), _ => return None }),
            Thing::Entry(e) => {
                let full = e.name.trim_end_matches('/');
                let (dir, name) = full.rsplit_once('/').map_or(("", full), |(d, n)| (d, n));
                let (base, ext) = name.rsplit_once('.').filter(|x| !x.0.is_empty()).unwrap_or((name, ""));
                Some(match low {
                    "имя" | "name" => Value::str(name), "полноеимя" | "fullname" | "исходноеполноеимя" | "originalfullname" => Value::str(full), "имябезрасширения" | "basename" => Value::str(base), "расширение" | "extension" => Value::str(ext),
                    "путь" | "path" => Value::str(&if dir.is_empty() { String::new() } else { format!("{dir}/") }),
                    "размернесжатого" | "размернесжатогофайла" | "uncompressedsize" => Value::int(e.size as i64), "размерсжатого" | "размерсжатогофайла" | "compressedsize" => Value::int(e.packed as i64),
                    "времяизменения" | "modificationtime" => Value::Date(e.date()), "зашифрован" | "encrypted" => Value::Bool(e.secret()), "контрольнаясумма" | "crc" => Value::int(e.crc as i64),
                    "толькочтение" | "readonly" => Value::Bool(e.attrs & 1 != 0), "невидимый" | "hidden" => Value::Bool(e.attrs & 2 != 0), "системный" | "system" => Value::Bool(e.attrs & 4 != 0),
                    _ => return None,
                })
            }
            _ => None,
        }
    }
    pub(crate) fn zip_call(&self, t: &Thing, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let paths = |i: usize| -> Res<bool> { Ok(choice(said(a, i), "РежимВосстановленияПутейФайловZIP")? != Some("НеВосстанавливать")) };
        let folder = |i: usize| -> Res<PathBuf> { let t = self.text(need(a, i)?)?; if t.trim().is_empty() { return Err("Не указана папка для распаковки".into()) } Ok(t.into()) };
        Ok(Some(match (t, low) {
            (Thing::Unzip(z), "открыть" | "open") => { let (s, own) = self.source(need(a, 0)?)?; *z.borrow_mut() = Unzip::read(s, own, self.zip_key(said(a, 1))?)?; Value::Undefined }
            (Thing::Unzip(z), "закрыть" | "close") => { let z = z.take(); if let Some(s) = z.from.filter(|_| z.own) { s.close(); } Value::Undefined }
            (Thing::Unzip(z), "извлечь" | "extract") => {
                let z = z.borrow();
                let Some(Thing::Entry(e)) = thing(need(a, 0)?) else { return Err("Извлечь: нужен элемент архива".into()) };
                let max = limit(z.from.as_ref().map_or(Ok(0), |s| s.size())?);
                let own = self.zip_key(said(a, 3))?;
                z.extract(e, &folder(1)?, paths(2)?, if own.is_empty() { &z.password } else { &own }, max)?;
                Value::Undefined
            }
            (Thing::Unzip(z), "извлечьвдвоичныеданные") => {
                let z = z.borrow();
                let Some(Thing::Entry(e)) = thing(need(a, 0)?) else { return Err("ИзвлечьВДвоичныеДанные: нужен элемент архива".into()) };
                if e.folder() { return Err(format!("ИзвлечьВДвоичныеДанные: «{}» — папка", e.name).into()) }
                let max = limit(z.from.as_ref().map_or(Ok(0), |s| s.size())?);
                let own = self.zip_key(said(a, 1))?;
                Value::obj(Obj::Bytes(Rc::new(z.content(e, if own.is_empty() { &z.password } else { &own }, max)?)))
            }
            (Thing::Entry(e), "этокаталог") => Value::Bool(e.folder()),
            (Thing::Entry(e), "этофайл") => Value::Bool(!e.folder()),
            (Thing::Unzip(z), "извлечьвсе" | "extractall") => {
                let (z, to, paths) = (z.borrow(), folder(0)?, paths(1)?);
                let max = limit(z.from.as_ref().ok_or("Архив не открыт")?.size()?);
                let all: u64 = z.all.iter().map(|e| e.size).sum();
                if all > max { return Err(too_big(all, max).into()) }
                // a bad name spoils the whole archive before the first file is written
                for e in &z.all { safe(&e.name)?; }
                for e in &z.all { z.extract(e, &to, paths, &z.password, max)? }
                Value::Undefined
            }
            (Thing::Entries(z), low) => {
                let Obj::Wire(t) = &**z else { return Ok(None) };
                let Thing::Unzip(u) = &**t else { return Ok(None) };
                match low {
                    "количество" | "count" => Value::int(u.borrow().all.len() as i64),
                    "получить" | "get" => entry(z, crate::interp::idx(need(a, 0)?)?).ok_or("Индекс находится за границами коллекции")?,
                    "найти" | "find" => { let n = self.text(need(a, 0)?)?.to_lowercase().replace('\\', "/"); let k = u.borrow().all.iter().position(|e| { let f = e.name.to_lowercase(); f.trim_end_matches('/') == n || f.trim_end_matches('/').rsplit('/').next() == Some(&n) }); k.and_then(|k| entry(z, k)).unwrap_or(Value::Undefined) }
                    _ => return Ok(None),
                }
            }
            (Thing::Zip(z), "открыть" | "open") => {
                let to = need(a, 0)?;
                let store = match choice(said(a, 3), "МетодСжатияZIP")? { Some("BZIP2") => return Err("Сжатие BZIP2 в архивах ZIP пока не поддерживается".into()), m => m == Some("Копирование") };
                choice(said(a, 4), "УровеньСжатияZIP")?;
                let password = self.zip_key(said(a, 1))?;
                // a weaker cipher than was asked for would be a lie
                if !password.is_empty() && choice(said(a, 5), "МетодШифрованияZIP")?.is_some_and(|m| m != "Zip20") { return Err(AES.into()) }
                let comment = said(a, 2).map_or(Ok(String::new()), |v| self.text(v))?;
                let to = match thing(to) { Some(Thing::Stream(s)) => (s.clone(), None), _ => { let n = self.text(to)?; let s = Stream::create(&n)?; (Rc::new(s), Some(std::fs::canonicalize(&n).unwrap_or(n.into()))) } };
                *z.borrow_mut() = Zip { to: Some(to), password, comment, store, files: vec![], done: false };
                Value::Undefined
            }
            (Thing::Zip(z), "добавить" | "add") => {
                let mut z = z.borrow_mut();
                // nobody named a file: the archive is made in memory, for `ПолучитьДвоичныеДанные`
                if z.to.is_none() && !z.done { z.to = Some((Rc::new(Stream::memory(vec![])), None)) }
                let me = z.to.as_ref().ok_or("Архив не открыт")?.1.clone();
                let mask = self.text(need(a, 0)?)?;
                let mode = choice(said(a, 1), "РежимСохраненияПутейZIP")?.unwrap_or("СохранятьОтносительныеПути").to_string();
                let deep = choice(said(a, 2), "РежимОбработкиПодкаталоговZIP")? == Some("ОбрабатыватьРекурсивно");
                let p = Path::new(&mask);
                let mut found = vec![];
                let base = if p.is_dir() { crate::files::find(p, "*", deep, &mut found); p.to_path_buf() } else {
                    let dir = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    if p.exists() { found.push(p.to_path_buf()) } else if name.contains(['*', '?']) {
                        // with folders inside: the mask is for files
                        crate::files::find(dir, &name, deep, &mut found)
                    } else { return Err(format!("{mask}: нет такого файла").into()) }
                    dir.to_path_buf()
                };
                for f in found {
                    if me.is_some() && std::fs::canonicalize(&f).ok() == me { continue }
                    let full = |f: &Path| f.components().filter_map(|c| if let std::path::Component::Normal(n) = c { Some(n.to_string_lossy().into_owned()) } else { None }).collect::<Vec<_>>().join("/");
                    let name = match mode.as_str() { "НеСохранятьПути" => f.file_name().unwrap_or_default().to_string_lossy().into_owned(), "СохранятьПолныеПути" => full(&std::path::absolute(&f).unwrap_or(f.clone())), _ => full(f.strip_prefix(&base).unwrap_or(&f)) };
                    if f.is_dir() { /* a folder with something in it is known by its files */ if mode != "НеСохранятьПути" && deep && std::fs::read_dir(&f).is_ok_and(|mut d| d.next().is_none()) { z.files.push((f, name + "/")) } } else { z.files.push((f, name)) }
                }
                Value::Undefined
            }
            (Thing::Zip(z), "получитьдвоичныеданные" | "getbinarydata") => {
                let (to, file) = z.borrow().to.clone().ok_or("Архив не открыт")?;
                if file.is_some() { return Err("ПолучитьДвоичныеДанные: архив записывается в файл".into()) }
                z.borrow_mut().write()?;
                Value::obj(Obj::Bytes(Rc::new(to.close())))
            }
            (Thing::Zip(z), "записать" | "write") => { z.borrow_mut().write()?; Value::Undefined }
            _ => return Ok(None),
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_that_lead_out_are_refused() {
        for n in ["../a", "a/../../b", "/etc/passwd", "C:/x", "a//b", "./a", "a/..", "a\0b", "a:stream", "..", ""] { assert!(safe(n).is_err(), "{n}") }
        assert_eq!(safe("папка/файл..txt").unwrap(), ["папка", "файл..txt"]);
        assert_eq!(safe("папка/").unwrap(), ["папка"]);
    }
    #[test]
    fn the_old_cipher_goes_there_and_back() {
        let mut d = b"some data".to_vec();
        Keys::new(b"key").close(&mut d);
        assert_ne!(d, b"some data");
        Keys::new(b"key").open(&mut d);
        assert_eq!(d, b"some data");
    }
    #[test]
    fn times_go_there_and_back() {
        let t = value::make_date(2026, 12, 25, 13, 45, 58);
        assert_eq!(Entry { name: String::new(), flags: 0, method: 0, time: dos(t), crc: 0, packed: 0, size: 0, attrs: 0, unix: false, at: 0 }.date(), t);
    }
}
