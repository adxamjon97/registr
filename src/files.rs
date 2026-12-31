//! Files and texts: `Файл`, `НайтиФайлы`, `ЧтениеТекста`, `ЗаписьТекста`, their encodings, binary data as text.
use crate::interp::{Interp, Res, secs, truth};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::{self, Value};
use std::cell::RefCell;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

type R<T> = Result<T, String>;
/// `ЧтениеТекста`: the text is read whole; `at` is a place in it.
#[derive(Default)]
pub struct TextIn { text: Option<String>, at: usize }
/// `ЗаписьТекста`
#[derive(Default)]
pub struct TextOut { to: Option<(std::fs::File, String)>, code: Code, /** Between lines in the text, and in the file. */ line: String, end: String }
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Code { /** With its mark at the start of a file. */ #[default] Utf8, Utf8Bare, Utf16, Ansi, Oem }

/// Windows-1251 from 0x80 on.
const ANSI: &str = "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{98}™љ›њќћџ\u{a0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{ad}®Ї°±Ііґµ¶·ё№є»јЅѕїАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюя";
/// Code page 866 from 0x80 on.
const OEM: &str = "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмноп░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀рстуфхцчшщъыьэюяЁёЄєЇїЎў°∙·√№¤■\u{a0}";
pub fn decode(b: &[u8], code: Code) -> String {
    let wide = |b: &[u8], big: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    let page = |b: &[u8], p: &str| { let p: Vec<char> = p.chars().collect(); b.iter().map(|c| if *c < 0x80 { *c as char } else { p[*c as usize - 0x80] }).collect() };
    // the mark of a file says more than the caller
    if let Some(b) = b.strip_prefix(b"\xEF\xBB\xBF") { return String::from_utf8_lossy(b).into_owned() }
    if let Some(b) = b.strip_prefix(b"\xFF\xFE") { return wide(b, false) }
    if let Some(b) = b.strip_prefix(b"\xFE\xFF") { return wide(b, true) }
    match code { Code::Utf8 | Code::Utf8Bare => String::from_utf8_lossy(b).into_owned(), Code::Utf16 => wide(b, false), Code::Ansi => page(b, ANSI), Code::Oem => page(b, OEM) }
}
pub fn encode(t: &str, code: Code) -> Vec<u8> {
    let page = |p: &str| { let p: std::collections::HashMap<char, u8> = p.chars().zip(0x80..=255).collect(); t.chars().map(|c| if c.is_ascii() { c as u8 } else { p.get(&c).copied().unwrap_or(b'?') }).collect() };
    match code { Code::Utf8 | Code::Utf8Bare => t.as_bytes().to_vec(), Code::Utf16 => t.encode_utf16().flat_map(u16::to_le_bytes).collect(), Code::Ansi => page(ANSI), Code::Oem => page(OEM) }
}
pub(crate) fn head(code: Code) -> &'static [u8] { match code { Code::Utf8 => b"\xEF\xBB\xBF", Code::Utf16 => b"\xFF\xFE", _ => b"" } }

fn fail(p: &Path) -> impl Fn(std::io::Error) -> String { let p = p.to_path_buf(); move |e| format!("{}: {}", p.display(), why(&p, e)) }
/// Why there is no such file. A configuration keeps files of its own beside a base that is a folder; when the base is a file, their path leads through it.
pub(crate) fn why(p: &Path, e: std::io::Error) -> String {
    let Some(file) = p.ancestors().skip(1).find(|a| a.is_file()) else { return e.to_string() };
    let mut head = [0; 15];
    let base = std::fs::File::open(file).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && &head == b"SQLite format 3";
    if !base { return format!("«{}» это файл, а не папка", file.display()) }
    format!("«{}» это база в файле, а конфигурация хранит свои файлы рядом с базой. Задайте базу папкой: registr start <конфигурация> <папка>", file.display())
}
fn path(s: &str) -> R<PathBuf> { if s.trim().is_empty() { Err("Не указано имя файла".into()) } else { Ok(PathBuf::from(s)) } }
fn show(p: &Path) -> Value { Value::str(&p.to_string_lossy()) }
/// `*` and `?` in the name of a file, without regard to case.
fn fits(mask: &[char], name: &[char]) -> bool {
    match mask.split_first() {
        None => name.is_empty(),
        Some(('*', m)) => (0..=name.len()).any(|i| fits(m, &name[i..])),
        Some(('?', m)) => !name.is_empty() && fits(m, &name[1..]),
        Some((c, m)) => name.first() == Some(c) && fits(m, &name[1..]),
    }
}
/// Files and folders of a folder whose names fit, in the order of names. A link to a folder is not entered.
pub(crate) fn find(dir: &Path, mask: &str, deep: bool, out: &mut Vec<PathBuf>) {
    let m: Vec<char> = match mask { "*.*" | "" => "*", m => m }.to_lowercase().chars().collect();
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    v.sort_by_key(|e| e.file_name());
    for e in v {
        if fits(&m, &e.file_name().to_string_lossy().to_lowercase().chars().collect::<Vec<_>>()) { out.push(e.path()) }
        if deep && e.file_type().is_ok_and(|t| t.is_dir()) { find(&e.path(), mask, true, out) }
    }
}
/// The time of a file as the clock on the wall shows it.
pub(crate) fn local(t: SystemTime) -> i64 { let ago = SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs() as i64); value::now() - ago }
/// Folders and files that `ПолучитьИмяВременногоФайла` gave: they go with the session.
#[derive(Default)]
pub struct Drafts(RefCell<Vec<PathBuf>>);
impl Drop for Drafts { fn drop(&mut self) { for p in self.0.borrow().iter() { let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; } } }

pub(crate) fn code_named(n: &str) -> Option<Code> {
    Some(match n.trim().to_lowercase().replace(['-', '_', ' '], "").as_str() {
        "" | "utf8" => Code::Utf8, "utf8nobom" | "utf8безbom" => Code::Utf8Bare, "utf16" | "utf16le" | "unicode" => Code::Utf16,
        "ansi" | "windows1251" | "cp1251" | "1251" | "системная" | "system" => Code::Ansi, "oem" | "cp866" | "ibm866" | "866" => Code::Oem,
        _ => return None,
    })
}
impl Interp {
    /// An encoding by its name or a value of `КодировкаТекста`.
    pub(crate) fn code(&self, v: Option<&Value>) -> Res<Code> {
        let n = match v { None | Some(Value::Undefined) => return Ok(Code::Utf8), Some(Value::Sys(t, x)) if &**t == "КодировкаТекста" => x.to_string(), Some(v) => self.text(v)? };
        Ok(code_named(&n).ok_or_else(|| format!("Кодировка «{n}» не поддерживается. Есть UTF-8, UTF-16, windows-1251, cp866"))?)
    }
    pub(crate) fn text_write(&self, p: &str, t: &str, code: Code) -> R<()> {
        let p = path(p)?;
        let mut b = head(code).to_vec();
        b.extend(encode(&t.replace("\r\n", "\n").replace('\n', "\r\n"), code));
        crate::allow::write(&p)?;
        std::fs::write(&p, b).map_err(fail(&p))
    }
    pub(crate) fn text_read(&self, p: &str, code: Code) -> R<String> { let p = path(p)?; crate::allow::read(&p)?; Ok(decode(&std::fs::read(&p).map_err(fail(&p))?, code).replace("\r\n", "\n")) }
    pub(crate) fn file_new(&self, a: &[Value]) -> Res<Obj> { Ok(Obj::File(PathBuf::from(given(a, 0).map_or(Ok(String::new()), |v| self.text(v))?))) }
    pub(crate) fn file_get(&self, p: &Path, low: &str) -> Option<Value> {
        let part = |x: Option<&std::ffi::OsStr>| x.map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        Some(match low {
            "имя" | "name" => Value::str(&part(p.file_name())),
            "имябезрасширения" | "basename" => Value::str(&part(p.file_stem())),
            "расширение" | "extension" => Value::str(&p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()),
            "полноеимя" | "fullname" => show(&std::path::absolute(p).unwrap_or(p.into())),
            // with the sign at the end, so that a name may be added
            "путь" | "path" => { let f = std::path::absolute(p).unwrap_or(p.into()); let s = f.parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(); Value::str(&if s.is_empty() || s.ends_with(MAIN_SEPARATOR) { s } else { s + &MAIN_SEPARATOR.to_string() }) }
            _ => return None,
        })
    }
    pub(crate) fn file_call(&self, p: &Path, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let known = || std::fs::metadata(p).map_err(fail(p));
        if matches!(low, "существует" | "exist" | "exists" | "этокаталог" | "isdirectory" | "этофайл" | "isfile" | "размер" | "size" | "получитьвремяизменения" | "getmodificationtime" | "получитьтолькочтение" | "getreadonly") { crate::allow::read(p)? }
        Ok(Some(match low {
            "существует" | "exist" | "exists" => Value::Bool(p.exists()),
            "этокаталог" | "isdirectory" => Value::Bool(p.is_dir()),
            "этофайл" | "isfile" => Value::Bool(p.is_file()),
            "размер" | "size" => Value::int(known()?.len() as i64),
            "получитьвремяизменения" | "getmodificationtime" => Value::Date(local(known()?.modified().map_err(fail(p))?)),
            "получитьуниверсальноевремяизменения" | "getmodificationuniversaltime" => Value::Date(known()?.modified().map_err(fail(p))?.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + crate::json::EPOCH),
            "установитьуниверсальноевремяизменения" | "setmodificationuniversaltime" => {
                let Value::Date(d) = need(a, 0)? else { return Err("Несоответствие типов (параметр 1)".into()) };
                let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs((d - crate::json::EPOCH).max(0) as u64);
                crate::allow::write(p)?;
                std::fs::File::options().write(true).open(p).and_then(|f| f.set_modified(t)).map_err(fail(p))?;
                Value::Undefined
            }
            // a name with a dot in front is hidden where the system knows no such mark
            "получитьневидимость" | "gethidden" => { known()?; Value::Bool(p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))) }
            "установитьневидимость" | "sethidden" => { known()?; Value::Undefined }
            "получитьтолькочтение" | "getreadonly" => Value::Bool(known()?.permissions().readonly()),
            "установитьтолькочтение" | "setreadonly" => {
                crate::allow::write(p)?;
                let mut x = known()?.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                x.set_readonly(truth(need(a, 0)?)?);
                std::fs::set_permissions(p, x).map_err(fail(p))?;
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn reader_new(&self, a: &[Value]) -> Res<Obj> { let r = RefCell::new(TextIn::default()); if given(a, 0).is_some() { self.reader_call(&r, "открыть", a)?; } Ok(Obj::TextIn(r)) }
    pub(crate) fn reader_call(&self, r: &RefCell<TextIn>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let mut r = r.borrow_mut();
        let r = &mut *r;
        Ok(Some(match low {
            "открыть" | "open" => { *r = TextIn { text: Some(self.text_read(&self.text(need(a, 0)?)?, self.code(given(a, 1))?)?), at: 0 }; Value::Undefined }
            "закрыть" | "close" => { *r = TextIn::default(); Value::Undefined }
            "прочитать" | "read" | "прочитатьстроку" | "readline" => {
                let t = r.text.as_deref().ok_or("Файл не открыт")?;
                let rest = &t[r.at..];
                if rest.is_empty() { return Ok(Some(Value::Undefined)) }
                let (n, skip) = if matches!(low, "прочитать" | "read") {
                    match given(a, 0) { Some(n) => { let n = secs(n)?.max(0) as usize; (rest.char_indices().nth(n).map_or(rest.len(), |x| x.0), 0) } None => (rest.len(), 0) }
                } else {
                    let end = given(a, 0).map_or(Ok("\n".to_string()), |v| self.text(v))?;
                    rest.find(&end).filter(|_| !end.is_empty()).map_or((rest.len(), 0), |n| (n, end.len()))
                };
                r.at += n + skip;
                Value::str(&rest[..n])
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn writer_new(&self, a: &[Value]) -> Res<Obj> { let w = RefCell::new(TextOut::default()); if given(a, 0).is_some() { self.writer_call(&w, "открыть", a)?; } Ok(Obj::TextOut(Box::new(w))) }
    pub(crate) fn writer_call(&self, w: &RefCell<TextOut>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        use std::io::Write;
        let mut w = w.borrow_mut();
        let w = &mut *w;
        let put = |w: &mut TextOut, t: &str| -> R<()> {
            let t = if w.end == w.line || w.line.is_empty() { t.to_string() } else if w.end == "\r\n" && w.line == "\n" { t.replace("\r\n", "\n").replace('\n', "\r\n") } else { t.replace(&w.line, &w.end) };
            let (f, p) = w.to.as_mut().ok_or("Файл не открыт")?;
            f.write_all(&encode(&t, w.code)).map_err(|e| format!("{p}: {e}"))
        };
        Ok(Some(match low {
            // name, encoding, end of a line, to add to the file, what the end of a line becomes in the file
            "открыть" | "open" => {
                let p = path(&self.text(need(a, 0)?)?)?;
                let text = |i: usize, d: &str| given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(d.to_string()), |v| self.text(v));
                let add = given(a, 3).map_or(Ok(false), truth)?;
                crate::allow::write(&p)?;
                *w = TextOut { to: None, code: self.code(given(a, 1))?, line: text(2, "\n")?, end: text(4, "\r\n")? };
                let mut f = std::fs::OpenOptions::new().create(true).write(true).append(add).truncate(!add).open(&p).map_err(fail(&p))?;
                if f.metadata().map_err(fail(&p))?.len() == 0 { f.write_all(head(w.code)).map_err(fail(&p))? }
                w.to = Some((f, p.display().to_string()));
                Value::Undefined
            }
            "записать" | "write" => { put(w, &self.text(need(a, 0)?)?)?; Value::Undefined }
            "записатьстроку" | "writeline" => { let t = given(a, 0).map_or(Ok(String::new()), |v| self.text(v))?; let e = given(a, 1).map_or(Ok(w.line.clone()), |v| self.text(v))?; put(w, &(t + &e))?; Value::Undefined }
            "закрыть" | "close" => { w.to = None; Value::Undefined }
            _ => return Ok(None),
        }))
    }
    /// Functions of the global context about files.
    pub(crate) fn file_function(&self, low: &str, a: &[Value]) -> Option<Res<Value>> {
        let s = |i: usize| -> Res<String> { self.text(need(a, i)?) };
        let r = || -> Res<Option<Value>> {
            self.guard(low, a)?;
            Ok(Some(match low {
                "найтифайлы" | "findfiles" => {
                    let (dir, mask, deep) = (s(0)?, given(a, 1).map_or(Ok(String::new()), |v| self.text(v))?, given(a, 2).map_or(Ok(false), truth)?);
                    let (dir, mut out) = (path(&dir)?, vec![]);
                    crate::allow::read(if given(a, 1).is_none() && dir.to_string_lossy().contains(['*', '?']) { dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")) } else { &dir })?;
                    // without a mask the first parameter names the file itself, maybe with a mask in it
                    if given(a, 1).is_some() { find(&dir, &mask, deep, &mut out) } else if dir.to_string_lossy().contains(['*', '?']) {
                        find(dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), &dir.file_name().unwrap_or_default().to_string_lossy(), deep, &mut out)
                    } else if dir.exists() { out.push(dir) }
                    Value::obj(Obj::Array(RefCell::new(out.into_iter().map(|p| Value::obj(Obj::File(p))).collect())))
                }
                "удалитьфайлы" | "deletefiles" => {
                    let p = path(&s(0)?)?;
                    crate::allow::write(&p)?;
                    let mut out = vec![];
                    match given(a, 1) { Some(m) => { find(&p, &self.text(m)?, false, &mut out) } None => if p.symlink_metadata().is_ok() { out.push(p) } }
                    for p in out { if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) }.map_err(fail(&p))? }
                    Value::Undefined
                }
                "копироватьфайл" | "filecopy" | "copyfile" => { let (x, y) = (path(&s(0)?)?, path(&s(1)?)?); crate::allow::read(&x)?; crate::allow::write(&y)?; std::fs::copy(&x, &y).map_err(|e| format!("{} в {}: {e}", x.display(), y.display()))?; Value::Undefined }
                "переместитьфайл" | "movefile" => {
                    let (x, y) = (path(&s(0)?)?, path(&s(1)?)?);
                    crate::allow::write(&x)?;
                    crate::allow::write(&y)?;
                    // to another disk a file is copied
                    if std::fs::rename(&x, &y).is_err() { std::fs::copy(&x, &y).and_then(|_| std::fs::remove_file(&x)).map_err(|e| format!("{} в {}: {e}", x.display(), y.display()))? }
                    Value::Undefined
                }
                "создатькаталог" | "createdirectory" => { let p = path(&s(0)?)?; crate::allow::write(&p)?; std::fs::create_dir_all(&p).map_err(fail(&p))?; Value::Undefined }
                "каталогдокументов" | "documentsdir" | "рабочийкаталогданныхпользователя" | "userdataworkdir" => self.plainly(low, &mut []).unwrap_or(Ok(Value::Undefined))?,
                "каталогвременныхфайлов" | "tempfilesdir" => { let t = std::env::temp_dir().to_string_lossy().into_owned(); Value::str(&if t.ends_with(MAIN_SEPARATOR) { t } else { t + &MAIN_SEPARATOR.to_string() }) }
                "получитьимявременногофайла" | "gettempfilename" => {
                    let ext = given(a, 0).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| self.text(v))?;
                    let ext = ext.trim_start_matches('.');
                    let mut id = [0; 8];
                    crate::db::random(&mut id).map_err(|e| e.to_string())?;
                    let id = value::hex(&id);
                    let p = std::env::temp_dir().join(format!("v8_{}{}", id, if ext.is_empty() { ".tmp".into() } else { format!(".{ext}") }));
                    self.drafts.0.borrow_mut().push(p.clone());
                    show(&p)
                }
                "получитьразделительпути" | "getpathseparator" | "получитьразделительпутиклиента" | "getclientpathseparator" | "получитьразделительпутисервера" | "getserverpathseparator" => Value::str(&MAIN_SEPARATOR.to_string()),
                "получитьмаскувсефайлы" | "getallfilesmask" => Value::str("*"),
                "base64строка" | "base64string" => match need(a, 0)? { Value::Obj(o) => match &**o { Obj::Bytes(b) => Value::str(&crate::picture::base64(b)), Obj::Store(b) => Value::str(&crate::picture::base64(b)), _ => return Err("Base64Строка: нужны ДвоичныеДанные".into()) }, _ => return Err("Base64Строка: нужны ДвоичныеДанные".into()) },
                "base64значение" | "base64value" => Value::obj(Obj::Bytes(Rc::new(crate::picture::unbase64(&s(0)?)?))),
                "получитьдвоичныеданныеизстроки" | "getbinarydatafromstring" => { let c = self.code(given(a, 1))?; let mut b = if given(a, 2).map_or(Ok(false), truth)? { head(c).to_vec() } else { vec![] }; b.extend(encode(&s(0)?, c)); Value::obj(Obj::Bytes(Rc::new(b))) }
                "получитьстрокуиздвоичныхданных" | "getstringfrombinarydata" => match need(a, 0)? { Value::Obj(o) => match &**o { Obj::Bytes(b) => Value::str(&decode(b, self.code(given(a, 1))?)), _ => return Err("Нужны ДвоичныеДанные".into()) }, _ => return Err("Нужны ДвоичныеДанные".into()) },
                _ => return Ok(None),
            }))
        };
        r().transpose()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_pages_go_there_and_back() {
        assert_eq!((ANSI.chars().count(), OEM.chars().count()), (128, 128));
        for c in [Code::Utf8, Code::Utf8Bare, Code::Utf16, Code::Ansi, Code::Oem] { assert_eq!(decode(&encode("Чай №1, Ёлка ўзбек", c), c), "Чай №1, Ёлка ўзбек", "{c:?}") }
        assert_eq!(encode("Аяё€", Code::Ansi), [0xC0, 0xFF, 0xB8, 0x88]);
        assert_eq!(encode("Аяё", Code::Oem), [0x80, 0xEF, 0xF1]);
        assert!(fits(&['*', '.', 't', '?', 't'], &"а.txt".chars().collect::<Vec<_>>()) && !fits(&['a', '*'], &['b']));
    }
}
