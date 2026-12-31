//! External reports and processors: `ВнешниеОтчеты`, `ВнешниеОбработки`, a file .epf or .erf opened by a person.
//! The configuration stays as it is: such an object lies after its own ones, has a number like them and so everything that works with a number works with it.
//! No name leads to it but `ВнешняяОбработка.Имя` in the session that has connected it. Its modules run in the safe mode, unless they are trusted, see `allow.rs`.
use crate::form::Ask;
use crate::interp::{truth, Interp, Res};
use crate::jobs::{given, need};
use crate::meta::{Kind, MetaObj};
use crate::objects::Obj;
use crate::value::Value;
use crate::wait::{then, Promise};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

/// Objects of a configuration, and after them external ones: those only come, so a reference to any stays good. A list of `iter`, `len` and the like has only the first.
#[derive(Default)]
pub struct Objects { own: Vec<MetaObj>, more: OnceLock<Box<More>> }
struct More { o: MetaObj, next: OnceLock<Box<More>> }
impl std::ops::Deref for Objects { type Target = Vec<MetaObj>; fn deref(&self) -> &Vec<MetaObj> { &self.own } }
impl std::ops::DerefMut for Objects { fn deref_mut(&mut self) -> &mut Vec<MetaObj> { &mut self.own } }
impl<'a> IntoIterator for &'a Objects { type Item = &'a MetaObj; type IntoIter = std::slice::Iter<'a, MetaObj>; fn into_iter(self) -> Self::IntoIter { self.own.iter() } }
impl std::ops::Index<usize> for Objects { type Output = MetaObj; fn index(&self, i: usize) -> &MetaObj { if let Some(o) = self.own.get(i) { return o } self.outer().nth(i - self.own.len()).expect("an external object") } }
impl std::ops::IndexMut<usize> for Objects { fn index_mut(&mut self, i: usize) -> &mut MetaObj { &mut self.own[i] } }
impl Objects {
    fn outer(&self) -> impl Iterator<Item = &MetaObj> { std::iter::successors(self.more.get(), |m| m.next.get()).map(|m| &m.o) }
    /// Puts it after the others and gives its number.
    fn add(&self, o: MetaObj) -> usize {
        let (mut at, mut n, mut new) = (&self.more, self.own.len(), Box::new(More { o, next: OnceLock::new() }));
        // another session may be quicker: then the next place is tried
        loop { match at.set(new) { Ok(()) => return n, Err(back) => { new = back; at = &at.get().expect("it is taken").next; n += 1 } } }
    }
}

/// What a session has connected: the name it is asked for by, the number of the object, the profile of the safe mode; `None`: it is trusted.
struct Known { report: bool, low: String, at: usize, safe: Option<Rc<str>> }
#[derive(Default)]
pub(crate) struct Here { all: RefCell<Vec<Known>>, /** Files that a person has agreed to open. */ agreed: RefCell<Vec<PathBuf>> }

/// `Some(true)` for a report.
pub(crate) fn word(low: &str) -> Option<bool> { match low { "внешнийотчет" | "externalreport" => Some(true), "внешняяобработка" | "externaldataprocessor" => Some(false), _ => None } }
/// The dump of one object inside of a folder: `Имя.xml` beside `Имя/`.
fn dump(p: &Path) -> Result<PathBuf, String> {
    let fits = |f: &Path| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) && std::fs::read_to_string(f).is_ok_and(|t| t.contains("<ExternalDataProcessor ") || t.contains("<ExternalReport "));
    if p.is_file() { return if fits(p) { Ok(p.into()) } else { Err(t!("{path}: это не внешний отчет и не внешняя обработка", path = p.display())) } }
    let mut all: Vec<PathBuf> = std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?.flatten().map(|e| e.path()).filter(|f| fits(f)).collect();
    // the folder of the object itself
    let beside = p.with_extension("xml");
    if all.is_empty() && beside.is_file() && fits(&beside) { return Ok(beside) }
    all.sort();
    match all.len() { 1 => Ok(all.remove(0)), 0 => Err(t!("{path}: здесь нет внешнего отчета или обработки", path = p.display())), _ => Err(t!("{path}: здесь несколько внешних отчетов и обработок, нужен файл одного", path = p.display())) }
}
/// The name, the size and the time of every file of a dump: a folder may be edited while the session works. The newest time alone
/// is not enough: Windows counts time in steps of up to 16 ms, and a copy of an older file brings its old time with it.
fn stamp(file: &Path) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    fn add(path: &Path, about: &std::fs::Metadata, sum: &mut u64) {
        let mut hash = DefaultHasher::new();
        (path, about.len(), about.modified().ok()).hash(&mut hash);
        // the order of files in a folder is not promised
        *sum = sum.wrapping_add(hash.finish());
    }
    fn go(folder: &Path, sum: &mut u64) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() { go(&entry.path(), sum) } else { add(&entry.path(), &about, sum) }
        }
    }
    let mut sum = 0_u64;
    if let Ok(about) = file.metadata() { add(file, &about, &mut sum) }
    go(&file.with_extension(""), &mut sum);
    format!("{sum:x}")
}

/// The parameter that carries the object a form is made for; the form does not see it.
pub(crate) const GIVEN: &str = "\0object";
impl Interp {
    /// `Объект.ПолучитьФорму([Форма])`: the form works with this very object.
    pub(crate) fn form_of(&self, me: &Value, meta: usize, which: Option<&Value>) -> Res {
        let o = self.meta(meta);
        let t = which.filter(|v| !matches!(v, Value::Undefined)).map(|v| self.text(v)).transpose()?.unwrap_or_default();
        let name = if t.matches('.').count() > 1 { t } else if t.is_empty() { format!("{}.{}.ФормаОбъекта", o.word(), o.name) } else { format!("{}.{}.Форма.{t}", o.word(), o.name) };
        let p = RefCell::new(vec![crate::objects::Named { name: GIVEN.into(), low: GIVEN.into(), value: me.clone() }]);
        Ok(self.got_form(&name, &Value::obj(Obj::Struct(p)))?.map_or(Value::Undefined, Value::Obj))
    }
    /// The number of a connected one by its name or by that of its metadata.
    pub(crate) fn outer_by(&self, report: bool, low: &str) -> Option<usize> { let l = self.modes.outer.all.borrow(); l.iter().rev().find(|k| k.report == report && k.low == low).or_else(|| l.iter().rev().find(|k| k.report == report && self.cfg.objects[k.at].low == low)).map(|k| k.at) }
    /// An object by the word of its full name and its own name, both in lower case.
    pub(crate) fn object_by(&self, kind: &str, low: &str) -> Option<usize> { match word(kind) { Some(r) => self.outer_by(r, low), None => self.cfg.find(crate::form::kind(kind)?, low) } }
    /// How a module runs. `None`: it is of the configuration; a profile: in the safe mode with it.
    pub(crate) fn outer_mode(&self, module: &str) -> Option<Option<Rc<str>>> {
        let mut p = module.split('.');
        let report = match p.next()? { "ВнешнийОтчет" => true, "ВнешняяОбработка" => false, _ => return None };
        let low = p.next()?.to_lowercase();
        let l = self.modes.outer.all.borrow();
        let of = |k: &&Known| k.report == report && self.cfg.objects[k.at].low == low;
        // of two with one name the stricter one is right for both
        Some(l.iter().filter(of).find(|k| k.safe.is_some()).map_or_else(|| if l.iter().any(|k| of(&k)) { None } else { Some("".into()) }, |k| k.safe.clone()))
    }
    /// Where a connected report or processor lies and the profile it runs with; `None`: it is of the configuration.
    pub(crate) fn outer_at(&self, meta: usize) -> Option<(PathBuf, Option<String>)> { self.modes.outer.all.borrow().iter().rev().find(|k| k.at == meta).map(|k| (self.meta(meta).dir.with_extension("xml"), k.safe.as_ref().map(|s| s.to_string()))) }
    /// Reads the object and gives its number. `safe`: as `Known` has it.
    pub(crate) fn connect(&self, report: bool, path: &Path, name: Option<&str>, safe: Option<Rc<str>>) -> Res<usize> {
        // code that is limited itself gives nobody more
        let safe = if let Some(p) = self.safe_profile() { Some(p.into()) } else { safe };
        crate::allow::read(path)?;
        let xml = if path.is_dir() || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) { dump(path)? } else { dump(&crate::source::outer(path, report)?)? };
        let (dir, mark) = (xml.with_extension(""), stamp(&xml));
        let old = self.cfg.objects.outer().position(|o| o.dir == dir && o.outer.as_deref() == Some(&mark)).map(|n| n + self.cfg.objects.len());
        let at = match old {
            Some(at) => at,
            None => {
                let mut m = crate::meta::outer(&self.cfg, &xml)?;
                m.outer = Some(mark);
                self.forms.borrow_mut().retain(|k, _| !k.starts_with(&dir));
                self.sheets.borrow_mut().retain(|k, _| !k.starts_with(&dir));
                self.described.forget();
                self.cfg.objects.add(m)
            }
        };
        let m = self.meta(at);
        if (m.kind == Kind::Report) != report { return Err(if report { t!("{path}: это внешняя обработка, а не отчет", path = path.display()) } else { t!("{path}: это внешний отчет, а не обработка", path = path.display()) }.into()) }
        let low = name.map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).unwrap_or_else(|| m.low.clone());
        let mut l = self.modes.outer.all.borrow_mut();
        // an older one of the same name is seen no more; objects made of it go on in the safe mode
        l.retain(|k| k.report != report || k.low != low);
        l.push(Known { report, low, at, safe });
        self.modes.watch();
        Ok(at)
    }
    /// A profile that a parameter names; `None`: without the safe mode. What is not said is the safe mode, unless the file is trusted.
    fn outer_safe(&self, v: Option<&Value>, path: Option<&Path>) -> Res<Option<Rc<str>>> {
        Ok(match v {
            None | Some(Value::Undefined) => if path.is_some_and(|p| self.profiles().is_ok_and(|l| l[0].trusts(p))) { None } else { Some("".into()) },
            Some(Value::Str(s)) if !s.is_empty() => Some((&**s).into()),
            Some(v) => truth(v)?.then(|| "".into()),
        })
    }
    /// A file that a module means: its name, or what lies at an address of the temporary storage.
    fn outer_file(&self, v: &Value, report: bool) -> Res<PathBuf> {
        let t = self.text(v)?;
        if !t.starts_with("e1cib/tempstorage/") { return Ok(t.into()) }
        let b = self.storage_call("получитьизвременногохранилища", std::slice::from_ref(v)).unwrap_or(Ok(Value::Undefined))?;
        let Value::Obj(b) = &b else { return Err("По адресу временного хранилища нет двоичных данных".into()) };
        let Obj::Bytes(b) = &**b else { return Err("По адресу временного хранилища нет двоичных данных".into()) };
        Ok(crate::source::outer_bytes(b, report)?)
    }
    /// Methods of `ВнешниеОтчеты` and `ВнешниеОбработки`.
    pub(crate) fn outer_call(&self, report: bool, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let known = |v: &Value| -> Res<Option<usize>> { Ok(self.outer_by(report, &self.text(v)?.trim().to_lowercase())) };
        Ok(Some(match low {
            // (Адрес or file, [Имя], [БезопасныйРежим], [ЗащитаОтОпасныхДействий])
            "подключить" | "connect" => {
                let f = self.outer_file(need(a, 0)?, report)?;
                let name = given(a, 1).map(|v| self.text(v)).transpose()?;
                let at = self.connect(report, &f, name.as_deref(), self.outer_safe(given(a, 2), Some(&f))?)?;
                Value::str(&name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| self.meta(at).name.clone()))
            }
            // (Имя of a connected one or a file, [БезопасныйРежим], [ЗащитаОтОпасныхДействий])
            "создать" | "create" => {
                let v = need(a, 0)?;
                let at = match known(v)? { Some(at) if given(a, 1).is_none() => at, Some(at) => { let s = self.outer_safe(given(a, 1), None)?; if self.safe_profile().is_none() { for k in self.modes.outer.all.borrow_mut().iter_mut().filter(|k| k.at == at) { k.safe = s.clone() } } at } None => { let f = self.outer_file(v, report)?; self.connect(report, &f, None, self.outer_safe(given(a, 1), Some(&f))?)? } };
                Value::Obj(self.new_data(at, None)?)
            }
            // (file, Имя, or Имя.Форма.X, [Параметры])
            "получитьформу" | "getform" => {
                let t = self.text(need(a, 0)?)?;
                let own = if report { "ВнешнийОтчет" } else { "ВнешняяОбработка" };
                let t = if t.split('.').next().and_then(|w| word(&w.to_lowercase())).is_some() { t } else if t.split('.').next().is_some_and(|n| self.outer_by(report, &n.trim().to_lowercase()).is_some()) { format!("{own}.{t}") } else { let f = self.outer_file(need(a, 0)?, report)?; let at = self.connect(report, &f, None, self.outer_safe(None, Some(&f))?)?; format!("{own}.{}", self.meta(at).name) };
                let t = if t.matches('.').count() == 1 { format!("{t}.Форма") } else { t };
                self.open_named(&t, given(a, 1).filter(|v| matches!(v, Value::Obj(_))).unwrap_or(&Value::Undefined))?.map_or(Value::Undefined, Value::Obj)
            }
            _ => return Ok(None),
        }))
    }
    /// `Файл → Открыть`: a person opens an external report or processor. The first time in a session he is asked: there is code of somebody else in it.
    pub fn open_outer(&self, path: &Path) -> Res<()> {
        let ends = |x: &str| path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case(x));
        let (report, path) = if ends("erf") { (true, path.to_path_buf()) } else if ends("epf") { (false, path.to_path_buf()) } else { let f = dump(path)?; (std::fs::read_to_string(&f).is_ok_and(|t| t.contains("<ExternalReport ")), f) };
        let right = if report { "interactiveopenextreports" } else { "interactiveopenextdataprocessors" };
        if !self.can_named(right, "configuration.") { return Err(format!("{} {}", crate::rights::DENIED, if report { "Интерактивное открытие внешних отчетов" } else { "Интерактивное открытие внешних обработок" }).into()) }
        let path = path.canonicalize().map(crate::source::plain).unwrap_or(path);
        let safe = self.outer_safe(None, Some(&path))?;
        if self.modes.outer.agreed.borrow().contains(&path) { return self.outer_shown(report, &path, safe) }
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let text = if safe.is_some() { t!("В файле «{name}» есть программный код, и написан он не вашей конфигурацией. Открывайте его, только если доверяете тому, кто его дал.\n\nКод увидит данные базы, доступные вам. Файлы компьютера, сеть и другие программы ему закрыты.", name = name) } else { t!("В файле «{name}» есть программный код, и написан он не вашей конфигурацией. Открывайте его, только если доверяете тому, кто его дал.\n\nАдминистратор разрешил этому файлу работать без ограничений.", name = name) };
        let code = |n: &str| Value::Sys("КодВозвратаДиалога".into(), n.into());
        let answer = Promise::open();
        then(self, &answer, move |i, r| {
            if !matches!(r?, Value::Sys(_, n) if &*n == "Да") { return Ok(()) }
            i.modes.outer.agreed.borrow_mut().push(path.clone());
            i.outer_shown(report, &path, safe)
        })?;
        self.asks.borrow_mut().push(Ask::Question { text, title: t!("Чужой код").into(), buttons: vec![(code("Да"), t!("Открыть").into()), (code("Нет"), t!("Отмена").into())], notify: answer });
        Ok(())
    }
    /// The menu of the window: which file it is, then as `open_outer`.
    pub fn ask_outer(&self) -> Res<()> {
        let to = Promise::open();
        then(self, &to, |i, r| {
            let l = r?;
            if matches!(l, Value::Undefined) { return Ok(()) }
            let Some(p) = i.nth(&l, 0)? else { return Ok(()) };
            i.open_outer(Path::new(&*i.text(&p)?))
        })?;
        self.asks.borrow_mut().push(Ask::Files(crate::later::Files { title: t!("Открыть внешний отчет или обработку").into(), kinds: vec![(t!("Внешние отчеты и обработки").into(), ["epf", "erf", "xml"].map(String::from).into())], ..Default::default() }, to));
        Ok(())
    }
    fn outer_shown(&self, report: bool, path: &Path, safe: Option<Rc<str>>) -> Res<()> {
        let m = self.meta(self.connect(report, path, None, safe)?);
        if let Some(f) = self.open_named(&format!("{}.{}.Форма", m.word(), m.name), &Value::Undefined)? { self.show_form(&f)?; }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_objects_come_after_the_others() {
        let c = crate::meta::load(Path::new("tests/cfg")).unwrap();
        let n = c.objects.len();
        let made = |name: &str| { let mut m = crate::meta::load(Path::new("tests/cfg")).unwrap().objects.remove(0); m.name = name.into(); m };
        assert_eq!((c.objects.add(made("А")), c.objects.add(made("Б"))), (n, n + 1));
        assert_eq!((&*c.objects[n].name, &*c.objects[n + 1].name, c.objects.len(), c.objects.iter().count()), ("А", "Б", n, n));
    }
}
