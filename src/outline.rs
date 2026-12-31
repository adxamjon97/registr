//! What is known of modules that were read before: where each method stands in the text. Such a module opens at once, and a method is read when somebody calls it.
//!
//! The outlines are shared by the sessions of the program and kept between its runs in the user's cache (`modules-….bin`, `REGISTR_CACHE` names another folder). The key is the text itself (SHA-256), and the name of the file has the version of our parser in it, so what is there is never old.
//! The file holds places in texts and names of variables, nothing that is run; one that is damaged is thrown away, and modules are read as if there were none.
//! A tree of a module that several threads could hold would need atomic counters in every constant and name the interpreter touches; places in a text need none, and most methods of a large configuration are never called.
use crate::text::Text;
use crate::parser::{parse_known, parse_whole, Module};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

/// A method: the first and the last byte with all that belongs to it, the number of its first line, its name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Part { pub start: u32, pub end: u32, pub line: u32, pub name: u32, pub long: u32 }
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Outline { /** `Перем` of the module. */ pub vars: Vec<Box<str>>, /** Those with `Экспорт`, in lower case. */ pub shown: Vec<Box<str>>, pub parts: Vec<Part>, /** Statements after the methods: where they begin and on which line. */ pub rest: Option<(u32, u32)> }

type Key = [u8; 32];
/// A text that some session holds, and what its file was like.
struct Seen { time: SystemTime, size: u64, key: Key, text: Weak<str> }
#[derive(Default)]
struct Store { read: bool, known: HashMap<Key, Arc<Outline>>, /** Outlines the file has not. */ fresh: HashSet<Key>, saved: Option<Instant>, seen: HashMap<PathBuf, Seen> }
static STORE: Mutex<Option<Store>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut Store) -> T) -> T { f(STORE.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default()) }

/// A shorter text is read sooner than looked for.
const SHORT: usize = 1500;
/// So many outlines are kept; a file with more begins anew.
const MOST: usize = 60_000;
/// Another one after every change of the parser.
#[allow(long_running_const_eval)]
const STAMP: u64 = {
    const fn mix(mut h: u64, b: &[u8]) -> u64 { let mut i = 0; while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1 } h }
    mix(mix(mix(mix(0xcbf2_9ce4_8422_2325, include_bytes!("parser.rs")), include_bytes!("lexer.rs")), include_bytes!("outline.rs")), env!("CARGO_PKG_VERSION").as_bytes())
};
fn hash(b: &[u8]) -> Key { use sha2::Digest; sha2::Sha256::digest(b).into() }

/// A module from its file; there may be none. `context`: names it gets from outside.
pub(crate) fn module(name: &str, path: &Path, context: &HashSet<Text>) -> Result<Module, String> { from(name, path, false, context).map(|m| Module { file: path.into(), ..m }) }
/// The same for a module that has to be there.
pub(crate) fn needed(name: &str, path: &Path, context: &HashSet<Text>) -> Result<Module, String> { from(name, path, true, context).map(|m| Module { file: path.into(), ..m }) }
fn from(name: &str, path: &Path, must: bool, context: &HashSet<Text>) -> Result<Module, String> {
    let stamp = std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
    // a text another session holds; one that was changed a moment ago may be changed again within the same tick of the clock
    let near = stamp.filter(|s| s.0.elapsed().is_ok_and(|d| d > Duration::from_secs(2))).and_then(|(time, size)| with(|s| s.seen.get(path).filter(|x| x.time == time && x.size == size).and_then(|x| Some((x.key, x.text.upgrade()?)))));
    let (key, text) = match near {
        Some((k, t)) => (Some(k), t),
        None => match std::fs::read_to_string(path) { Ok(t) => (None, t.into()), Err(x) if must => return Err(x.to_string()), Err(_) => (None, "".into()) },
    };
    if text.len() < SHORT { return Ok(parse_whole(name, text, context)?.0) }
    let key = key.unwrap_or_else(|| hash(text.as_bytes()));
    let known = with(|s| {
        if !s.read { s.read = true; if let Some(k) = file().and_then(|f| std::fs::read(f).ok()).and_then(|b| unpack(&b)) { for (k, o) in k { s.known.entry(k).or_insert(Arc::new(o)); } } }
        if let Some((time, size)) = stamp {
            if s.seen.len() > 1000 { s.seen.retain(|_, x| x.text.strong_count() > 0) }
            s.seen.insert(path.into(), Seen { time, size, key, text: Arc::downgrade(&text) });
        }
        s.known.get(&key).cloned()
    });
    if let Some(m) = known.and_then(|o| parse_known(name, text.clone(), context, &o)) { return Ok(m) }
    let (m, o) = parse_whole(name, text, context)?;
    if let Some(o) = o {
        with(|s| { s.known.insert(key, Arc::new(o)); s.fresh.insert(key); s.saved.get_or_insert_with(Instant::now); });
        if with(|s| s.saved.is_some_and(|t| t.elapsed() > Duration::from_secs(5))) { save() }
    }
    Ok(m)
}

/// A part of a session: when it goes, what was learned is written.
#[derive(Default)]
pub(crate) struct Session;
impl Drop for Session { fn drop(&mut self) { save() } }

fn file() -> Option<PathBuf> { Some(crate::source::cache().join(format!("modules-{STAMP:016x}.bin"))) }
/// Another program may have written the file meanwhile, so what is there is read again. A fault here is nobody's business: next time modules are read as today.
fn save() {
    // the file is written outside of the lock
    let Some(mut all) = with(|s| { s.saved = None; if s.fresh.is_empty() { return None } Some(s.fresh.drain().filter_map(|k| Some((k, s.known.get(&k)?.clone()))).collect::<HashMap<_, _>>()) }) else { return };
    let Some(f) = file() else { return };
    if let Some(k) = std::fs::read(&f).ok().and_then(|b| unpack(&b)) { if k.len() + all.len() <= MOST { for (k, o) in k { all.entry(k).or_insert(Arc::new(o)); } } }
    let Some(dir) = f.parent() else { return };
    let part = f.with_extension(format!("{}-{:x}", std::process::id(), all.len()));
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let old = !f.exists();
        std::fs::write(&part, pack(all.iter().map(|x| (x.0, &**x.1))))?;
        std::fs::rename(&part, &f)?;
        // files of other versions of the program that nobody has written for a month
        if old { for e in std::fs::read_dir(dir)?.flatten() { if e.file_name().to_string_lossy().starts_with("modules-") && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 30 * 86400)) { let _ = std::fs::remove_file(e.path()); } } }
        Ok(())
    };
    if write().is_err() { let _ = std::fs::remove_file(&part); }
}

// ---- the file: numbers by seven bits, then the hash of all that
fn put(out: &mut Vec<u8>, mut n: u32) { while n > 127 { out.push(n as u8 | 128); n >>= 7 } out.push(n as u8) }
fn pack<'a>(all: impl Iterator<Item = (&'a Key, &'a Outline)>) -> Vec<u8> {
    let mut out = STAMP.to_le_bytes().to_vec();
    for (k, o) in all {
        out.extend(k);
        for l in [&o.vars, &o.shown] { put(&mut out, l.len() as u32); for v in l { put(&mut out, v.len() as u32); out.extend(v.as_bytes()) } }
        put(&mut out, o.parts.len() as u32);
        let (mut at, mut line) = (0, 0);
        for p in &o.parts { put(&mut out, p.start - at); put(&mut out, p.end - p.start); put(&mut out, p.line - line); put(&mut out, p.name - p.start); put(&mut out, p.long); (at, line) = (p.end, p.line) }
        match o.rest { None => put(&mut out, 0), Some((a, l)) => { put(&mut out, 1); put(&mut out, a); put(&mut out, l) } }
    }
    let h = hash(&out);
    out.extend(h);
    out
}
/// `None`: the file is not whole, or it is not ours.
fn unpack(b: &[u8]) -> Option<Vec<(Key, Outline)>> {
    let (mut b, h) = b.split_at_checked(b.len().checked_sub(32)?)?;
    if hash(b) != *h || !b.starts_with(&STAMP.to_le_bytes()) { return None }
    b = &b[8..];
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (x, y) = b.split_at_checked(n)?; *b = y; Some(x) }
    fn num(b: &mut &[u8]) -> Option<u32> { let (mut n, mut k) = (0u32, 0); loop { let x = take(b, 1)?[0]; n |= (x as u32 & 127).checked_shl(k)?; if x < 128 { return Some(n) } k += 7 } }
    let mut out = vec![];
    while !b.is_empty() {
        let key: Key = take(&mut b, 32)?.try_into().ok()?;
        let mut o = Outline::default();
        for l in [&mut o.vars, &mut o.shown] { for _ in 0..num(&mut b)? { let n = num(&mut b)? as usize; l.push(std::str::from_utf8(take(&mut b, n)?).ok()?.into()) } }
        let (mut at, mut from) = (0u32, 0u32);
        for _ in 0..num(&mut b)? {
            let mut next = || num(&mut b);
            let start = at.checked_add(next()?)?;
            let end = start.checked_add(next()?)?;
            let line = from.checked_add(next()?)?;
            o.parts.push(Part { start, end, line, name: start.checked_add(next()?)?, long: next()? });
            (at, from) = (end, line);
        }
        if num(&mut b)? != 0 { o.rest = Some((num(&mut b)?, num(&mut b)?)) }
        out.push((key, o));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn modules(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { modules(&p, out) } else if p.extension().is_some_and(|x| x == "bsl") { out.push(p) } } }
    fn shown(m: &Module) -> String { format!("{:?} {:?} {:?} {:?} {:?}", m.vars, m.shown, m.body, { let mut i: Vec<_> = m.index.iter().collect(); i.sort(); i }, m.all().collect::<Vec<_>>()) }
    /// A module read by parts is the one read whole.
    fn same(text: &str) -> bool {
        let context: HashSet<Text> = ["код", "товары", "объект"].map(Text::from).into();
        let Ok((m, Some(o))) = parse_whole("М", text.into(), &context) else { return false };
        let back = unpack(&pack([(&[7; 32], &o)].into_iter())).unwrap();
        assert_eq!((back.len(), &back[0].1), (1, &o));
        let k = parse_known("М", text.into(), &context, &Arc::new(o)).unwrap();
        let (a, b) = (shown(&m), shown(&k));
        if a != b { let n = a.bytes().zip(b.bytes()).take_while(|x| x.0 == x.1).count(); let cut = |s: &str| String::from_utf8_lossy(&s.as_bytes()[n.saturating_sub(200)..(n + 200).min(s.len())]).into_owned(); panic!("{}\n---\n{}", cut(&a), cut(&b)) }
        true
    }
    #[test]
    fn by_parts_as_whole() {
        assert!(same("Перем А, Б Экспорт;\n&НаКлиенте\nПроцедура Один(Знач Х, У = -1)\n\tЗ = Х; А = 1; К = \"а\n\t|б\";\n#Если Сервер Тогда\n\tВ = 1;\n#Иначе\n\tГ = 1;\n#КонецЕсли\nКонецПроцедуры;\nАсинх Функция Два() Экспорт Перем М; Возврат Ждать Три(М) + Д; КонецФункции // конец\n#Область О\nФункция Три(М) М = 1; Возврат Код КонецФункции\n#КонецОбласти\nД = 5; Если Д > 1 Тогда Е = 1 КонецЕсли;\n"));
        // the whole module is for the server
        assert!(same("#Если Сервер Тогда\nФункция А() Возврат Объект; КонецФункции\n#Иначе\nВызватьИсключение \"нет\";\n#КонецЕсли\n"));
        // these are not cut
        for t in ["#Если Сервер Тогда\nФункция А()\n#Иначе\nФункция Б()\n#КонецЕсли\nВозврат 1; КонецФункции", "Функция А()\n#Удаление\nБ = 1;\n#КонецУдаления\nКонецФункции", "#Если Сервер Тогда\nФункция А() КонецФункции\nБ = 1;\n#КонецЕсли\nВ = 2;"] { assert!(parse_whole("М", t.into(), &HashSet::new()).unwrap().1.is_none(), "{t}") }
        assert!(parse_whole("М", "Функция А() КонецФункции\n#Если Сервер Тогда\nФункция Б(\n#КонецЕсли".into(), &HashSet::new()).is_err());
        // `REGISTR_MODULES`: a folder with more of them
        let (mut all, mut cut) = (vec![], 0);
        for d in ["tests", "examples"] { modules(&Path::new(env!("CARGO_MANIFEST_DIR")).join(d), &mut all) }
        if let Some(d) = std::env::var_os("REGISTR_MODULES") { modules(Path::new(&d), &mut all) }
        for p in &all { cut += same(&std::fs::read_to_string(p).unwrap()) as usize }
        println!("{} modules, {cut} by parts", all.len());
        assert!(all.len() > 20 && cut * 10 > all.len() * 9, "{cut} {}", all.len());
    }
    #[test]
    fn a_damaged_file_is_nothing() {
        let o = Outline { vars: vec!["Товар".into()], shown: vec!["товар".into()], parts: vec![Part { start: 300, end: 5000, line: 7, name: 320, long: 9 }], rest: Some((70_000, 900)) };
        let b = pack([(&[1; 32], &o)].into_iter());
        assert!(unpack(&b).is_some_and(|v| v.len() == 1 && v[0].1 == o));
        for n in 0..b.len() { assert!(unpack(&b[..n]).is_none()); let mut c = b.clone(); c[n] ^= 1; assert!(unpack(&c).is_none()) }
        // the hash is right and the places are not: the text says no, and a method is read out of the whole
        let t: Arc<str> = "Функция А() Возврат 1; КонецФункции Функция Б() Возврат 2; КонецФункции".into();
        assert!(parse_known("М", t.clone(), &HashSet::new(), &Arc::new(o)).is_none());
        let (m, o) = parse_whole("М", t.clone(), &HashSet::new()).unwrap();
        let mut o = o.unwrap();
        o.parts[1].end -= 4;
        assert_eq!(shown(&parse_known("М", t, &HashSet::new(), &Arc::new(o)).unwrap()), shown(&m));
    }
}
