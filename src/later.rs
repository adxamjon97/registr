//! Functions of a client that answer later: `…Асинх` give an `Обещание`, `Начать…` call a handler. The work with files itself is done at once, only a person is waited for.
//! What an extension of the client or an outer component would do is not there: such a function answers `Ложь`, as on a computer where nothing is installed.
use crate::extra::of;
use crate::form::Ask;
use crate::interp::{truth, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::lexer::Sym;
use crate::objects::Obj;
use crate::value::Value;
use crate::wait::{then, Promise};
use std::path::{Path, PathBuf};

/// What the dialog of files is asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Files { pub save: bool, pub folder: bool, pub many: bool, pub title: String, pub dir: String, pub name: String, /** What people see and the endings of names, `*` for any. */ pub kinds: Vec<(String, Vec<String>)> }
pub struct Done { notify: Value, result: Res<Vec<Value>> }

/// `Текст (*.txt)|*.txt|Все|*.*`
fn kinds(t: &str) -> Vec<(String, Vec<String>)> {
    let p: Vec<&str> = t.split('|').collect();
    p.chunks(2).filter(|c| !c[0].trim().is_empty()).map(|c| (c[0].trim().to_string(), c.last().unwrap_or(&"").split([';', ',']).filter_map(|m| m.trim().rsplit_once('.').map(|m| m.1.to_string())).collect())).collect()
}
/// Puts the files a person has chosen into the dialog.
pub(crate) fn picked(i: &Interp, me: &Value, v: &Value) -> Res<()> {
    i.set(me, "выбранныефайлы", v.clone())?;
    if let Some(f) = i.nth(v, 0)? { i.set(me, if i.files_of(me)?.folder { "каталог" } else { "полноеимяфайла" }, f)? }
    Ok(())
}
/// The handler of a dialog: before it is called, the dialog gets what was chosen.
pub(crate) fn told(i: &Interp, notify: Value, dialog: &Value) -> Value {
    let p = Promise::open();
    let me = dialog.clone();
    let _ = then(i, &p, move |i, r| {
        if let Ok(v @ Value::Obj(_)) = &r {
            picked(i, &me, v)?;
        }
        i.notify(&notify, r?)
    });
    p
}
fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Array(v.into())) }
/// The answer of the dialog of files.
pub fn paths_value(p: impl Iterator<Item = String>) -> Value { array(p.map(|p| Value::str(&p)).collect()) }
fn name_of(p: &str) -> String { Path::new(p).file_name().map_or(p.into(), |n| n.to_string_lossy().into_owned()) }
/// The function that asks a person, by the name of the one that gives a promise.
const ASKS: &[(&str, &str, &str)] = &[
    ("вопрос", "querybox", "показатьвопрос"), ("предупреждение", "messagebox", "показатьпредупреждение"), ("ввестистроку", "inputstring", "показатьвводстроки"), ("ввестичисло", "inputnumber", "показатьвводчисла"),
    ("ввестидату", "inputdate", "показатьвводдаты"), ("ввестизначение", "inputvalue", "показатьвводзначения"),
];
/// `Начать…`: both names, the function with a promise it stands for, what its handler gets: `r` the result, digits are parameters.
const BEGINS: &[(&str, &str, &str, &str)] = &[
    ("начатьудалениефайлов", "begindeletingfiles", "удалитьфайлы", ""), ("начатькопированиефайла", "begincopyingfile", "копироватьфайл", "1"), ("начатьперемещениефайла", "beginmovingfile", "переместитьфайл", "1"),
    ("начатьсозданиекаталога", "begincreatingdirectory", "создатькаталог", "0"), ("начатьпоискфайлов", "beginfindingfiles", "найтифайлы", "r"), ("начатьполучениекаталогавременныхфайлов", "begingettingtempfilesdir", "каталогвременныхфайлов", "r"),
    ("начатьполучениекаталогадокументов", "begingettingdocumentsdir", "каталогдокументов", "r"), ("начатьполучениерабочегокаталогаданныхпользователя", "begingettinguserdataworkdir", "рабочийкаталогданныхпользователя", "r"),
    ("начатьсозданиедвоичныхданныхизфайла", "begincreatebinarydatafromfile", "создатьдвоичныеданныеизфайла", "r"),
    ("начатьподключениерасширенияработысфайлами", "beginattachingfilesystemextension", "подключитьрасширениеработысфайлами", "r"), ("начатьустановкурасширенияработысфайлами", "begininstallfilesystemextension", "установитьрасширениеработысфайлами", ""),
    ("начатьподключениерасширенияработыскриптографией", "beginattachingcryptoextension", "подключитьрасширениеработыскриптографией", "r"), ("начатьустановкурасширенияработыскриптографией", "begininstallcryptoextension", "установитьрасширениеработыскриптографией", ""),
    ("начатьподключениевнешнейкомпоненты", "beginattachingaddin", "подключитьвнешнююкомпоненту", "r"), ("начатьустановкувнешнейкомпоненты", "begininstalladdin", "установитьвнешнююкомпоненту", ""),
];
/// The same of a file and of documents.
const PARTS: &[(&str, &str, &str, &str)] = &[
    ("начатьпроверкусуществования", "begincheckingexistence", "существует", "r"), ("начатьпроверкуэтокаталог", "begincheckingisdirectory", "этокаталог", "r"), ("начатьпроверкуэтофайл", "begincheckingisfile", "этофайл", "r"),
    ("начатьполучениеразмера", "begingettingsize", "размер", "r"), ("начатьполучениевремениизменения", "begingettingmodificationtime", "получитьвремяизменения", "r"), ("начатьполучениеуниверсальноговремениизменения", "begingettingmodificationuniversaltime", "получитьуниверсальноевремяизменения", "r"), ("начатьустановкууниверсальноговремениизменения", "beginsettingmodificationuniversaltime", "установитьуниверсальноевремяизменения", ""), ("начатьполучениеневидимости", "begingettinghidden", "получитьневидимость", "r"), ("начатьустановкуневидимости", "beginsettinghidden", "установитьневидимость", ""), ("начатьполучениетолькочтения", "begingettingreadonly", "получитьтолькочтение", "r"),
    ("начатьустановкутолькочтения", "beginsettingreadonly", "установитьтолькочтение", ""), ("начатьинициализацию", "begininitialization", "инициализировать", "r"), ("начатьзапись", "beginwriting", "записать", "r"), ("начатьчтение", "beginreading", "прочитать", "r"),
];
fn begins(of: &'static [(&str, &str, &str, &str)], low: &str) -> Option<(&'static str, &'static str)> { of.iter().find(|b| b.0 == low || b.1 == low).map(|b| (b.2, b.3)) }
fn stem(low: &str) -> Option<&str> { low.strip_suffix("асинх").or_else(|| low.strip_suffix("async")) }

impl Interp {
    /// What `ДиалогВыбораФайла` says.
    pub(crate) fn files_of(&self, d: &Value) -> Res<Files> {
        let t = |n: &str| self.text(&self.get(d, n)?);
        let mode = t("режим")?;
        let full = t("полноеимяфайла")?;
        let (dir, name) = match Path::new(&full).parent() { Some(p) if !p.as_os_str().is_empty() => (p.to_string_lossy().into_owned(), name_of(&full)), _ => (t("каталог")?, full) };
        Ok(Files { save: mode == "Сохранение", folder: mode == "ВыборКаталога" || mode == "Выбор каталога", many: truth(&self.get(d, "множественныйвыбор")?)?, title: t("заголовок")?, dir, name, kinds: kinds(&t("фильтр")?) })
    }
    fn ask_files(&self, f: Files) -> Value { let p = Promise::open(); self.asks.borrow_mut().push(Ask::Files(f, p.clone())); p }
    /// The handler is called after the module that has begun the work has ended; the window does it.
    fn later(&self, notify: Value, result: Res<Vec<Value>>) { self.asks.borrow_mut().push(Ask::Done(Done { notify, result })) }
    pub(crate) fn after(&self, notify: Value, v: Value) { self.later(notify, Ok(vec![v])) }
    /// Runs the handler of what has ended. An error goes to the handler of errors, if there is one.
    pub fn ended(&self, d: Done) -> Res<()> {
        let x = match d.result { Ok(a) => return self.notify_all(&d.notify, a), Err(x) => x };
        let Value::Obj(n) = &d.notify else { return Err(x) };
        let Obj::Notify { extra, fault, .. } = &**n else { return Err(x) };
        let (m, to) = &**fault;
        if m.is_empty() { return Err(x) }
        let a = self.notify_call(to, m, vec![Value::obj(Obj::Error(x.clone())), Value::Bool(true), extra.clone()])?;
        if matches!(a.get(1), Some(Value::Bool(true))) { Err(x) } else { Ok(()) }
    }
    /// Runs what has ended without a window; questions stay where they are.
    pub fn ended_all(&self) -> Res<()> {
        loop {
            let k = self.asks.borrow().iter().position(|a| matches!(a, Ask::Done(_)));
            let Some(k) = k else { return Ok(()) };
            let a = self.asks.borrow_mut().remove(k);
            if let Ask::Done(d) = a { self.ended(d)? }
        }
    }
    /// The handler gets the promised value the way it wants it.
    fn hand(&self, p: &Value, notify: Value, how: impl FnOnce(&Interp, Value) -> Res<Vec<Value>> + 'static) -> Res<()> {
        if matches!(notify, Value::Undefined | Value::Sys(..)) { return then(self, p, |_, r| r.map(|_| ())) }
        then(self, p, move |i, r| { let r = r.and_then(|v| how(i, v)); i.later(notify, r); Ok(()) })
    }
    fn begun_by(&self, p: Value, how: &'static str, a: &[Value]) -> Res {
        let args = a.get(1..).unwrap_or_default().to_vec();
        self.hand(&p, a.first().cloned().unwrap_or(Value::Undefined), move |_, r| Ok(how.chars().map(|c| match c.to_digit(10) { None => r.clone(), Some(n) => args.get(n as usize).cloned().unwrap_or(Value::Undefined) }).collect()))?;
        Ok(Value::Undefined)
    }
    /// The handler gets what the promise brings.
    pub(crate) fn handed(&self, p: &Value, notify: Value) -> Res<()> { self.hand(p, notify, |_, r| Ok(vec![r])) }
    /// `None`: there is no such function.
    pub(crate) fn later_function(&self, low: &str, a: &mut Vec<Value>) -> Option<Res> {
        if let Some((f, how)) = begins(BEGINS, low) { let p = self.promised(f, a.get_mut(1..).unwrap_or_default()); return Some(self.begun_by(p, how, a)) }
        if let "запуститьприложениеасинх" | "runappasync" | "beginrunapp" = low { return self.program_call(low, a) }
        if let Some(r) = self.put_now(low, a) { return Some(r) }
        if let Some(r) = self.carry(low, a) { return Some(r) }
        if let "подключитьрасширениеработысфайлами" | "attachfilesystemextension" | "подключитьрасширениеработыскриптографией" | "attachcryptoextension" | "подключитьвнешнююкомпоненту" | "attachaddin" = low { return self.plainly(low, a) }
        let f = stem(low)?;
        let ask = |to: &str, rest: &[Value]| { let p = Promise::open(); let mut all = vec![p.clone()]; all.extend_from_slice(rest); Some(self.client(to, &mut all).or_else(|| self.builtin(to, &mut all))?.map(|_| p)) };
        if let Some((_, _, to)) = ASKS.iter().find(|x| x.0 == f || x.1 == f || x.1.strip_prefix("input").is_some_and(|x| f.strip_prefix("enter") == Some(x))) { return ask(to, a) }
        match f {
            "выбратьизсписка" | "choosefromlist" | "выбратьизменю" | "choosefrommenu" => return ask("показатьвыборизсписка", a),
            "открытьзначение" | "openvalue" => { let r = self.client("показатьзначение", &mut [Value::Undefined, a.first().cloned().unwrap_or(Value::Undefined)])?; return Some(Ok(Promise::done(r))) }
            _ => {}
        }
        let r = self.plainly(f, a)?;
        Some(Ok(Promise::done(r)))
    }
    fn promised(&self, f: &str, a: &mut [Value]) -> Value { Promise::done(self.plainly(f, a).unwrap_or_else(|| Err(format!("Процедура или функция «{f}» не определена").into()))) }
    /// The function without `Асинх`.
    pub(crate) fn plainly(&self, f: &str, a: &mut [Value]) -> Option<Res> {
        Some(match f {
            "подключитьрасширениеработысфайлами" | "attachfilesystemextension" => Ok(Value::Bool(true)),
            "подключитьрасширениеработыскриптографией" | "attachcryptoextension" | "подключитьвнешнююкомпоненту" | "attachaddin" => Ok(Value::Bool(false)),
            "установитьрасширениеработысфайлами" | "installfilesystemextension" | "установитьрасширениеработыскриптографией" | "installcryptoextension" | "установитьвнешнююкомпоненту" | "installaddin" => Ok(Value::Undefined),
            "каталогдокументов" | "documentsdir" | "рабочийкаталогданныхпользователя" | "userdataworkdir" => {
                let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map_or_else(std::env::temp_dir, PathBuf::from);
                let p = if f.starts_with('к') || f.starts_with("doc") { home.join("Documents") } else { home.join(".registr") };
                Ok(Value::str(&format!("{}{}", p.display(), std::path::MAIN_SEPARATOR)))
            }
            "создатьдвоичныеданныеизфайла" | "createbinarydatafromfile" => self.create("двоичныеданные", a),
            f => return self.client(f, a).or_else(|| self.builtin(f, a)).or_else(|| self.file_function(f, a)),
        })
    }
    /// The same for a method of an object. `None`: there is none.
    pub(crate) fn later_method(&self, v: &Value, low: &str, a: &mut Vec<Value>) -> Option<Res> {
        let file = matches!(v, Value::Obj(o) if matches!(&**o, Obj::File(_)));
        let list = matches!(v, Value::Obj(o) if matches!(&**o, Obj::Choice(_)));
        let run = |f: &str, mut a: Vec<Value>| if file && matches!(f, "инициализировать" | "init" | "initialize") { self.create("файл", &a) } else { self.method(v, &Sym::new(f), &mut a) };
        if let Some((f, how)) = begins(PARTS, low) {
            let r = run(f, a.get(1..).unwrap_or_default().to_vec());
            if let Err(x) = &r { if x.text.starts_with("Метод объекта не обнаружен") { return None } }
            // a document says whether it has been written, bytes say nothing
            let bytes = matches!(v, Value::Obj(o) if matches!(&**o, Obj::Bytes(_)));
            return Some(self.begun_by(Promise::done(r.map(|r| if matches!(f, "записать" | "прочитать") && matches!(r, Value::Undefined) { Value::Bool(true) } else { r })), if bytes { "" } else { how }, a));
        }
        let f = stem(low)?;
        if list && matches!(f, "выбратьэлемент" | "chooseitem") { let p = Promise::open(); let mut all = vec![p.clone()]; all.append(a); return Some(self.method(v, &Sym::new("ПоказатьВыборЭлемента"), &mut all).map(|_| p)) }
        let r = run(f, a.clone());
        if let Err(x) = &r { if x.text.starts_with("Метод объекта не обнаружен") { return None } }
        Some(Ok(Promise::done(r)))
    }

    // ---- files between a person and the base
    /// Reads a file into the temporary storage and gives its address.
    fn put_in(&self, path: &str, address: &Value, form: &Value) -> Res {
        let b = self.create("двоичныеданные", &[Value::str(path)])?;
        let to = if matches!(address, Value::Str(t) if !t.is_empty()) { address } else { form };
        self.storage_call("поместитьвовременноехранилище", &[b, if matches!(to, Value::Sys(..)) { Value::Undefined } else { to.clone() }]).unwrap_or(Ok(Value::Undefined))
    }
    /// Writes what lies at an address into a file.
    fn put_out(&self, address: &Value, path: &Path) -> Res<()> {
        let v = self.storage_call("получитьизвременногохранилища", std::slice::from_ref(address)).unwrap_or(Ok(Value::Undefined))?;
        if matches!(v, Value::Undefined) { return Err(format!("Нет данных для файла {}", path.display()).into()) }
        self.method(&v, &Sym::new("Записать"), &mut vec![Value::str(&path.to_string_lossy())]).map(|_| ())
    }
    /// Paths of what is given: a name, a dialog, an array of names or of descriptions; the dialog is shown when a person has to choose.
    fn paths(&self, what: Option<&Value>, ask: bool, many: bool) -> Res {
        let dialog = |v: &Value| matches!(v, Value::Obj(_)) && self.get(v, "множественныйвыбор").is_ok();
        Ok(match what.filter(|v| !matches!(v, Value::Undefined)) {
            Some(v) if dialog(v) => { let mut f = self.files_of(v)?; f.many &= many; let p = Promise::open(); self.asks.borrow_mut().push(Ask::Files(f, told(self, p.clone(), v))); p }
            Some(Value::Str(t)) if ask => { let t = t.to_string(); self.ask_files(Files { many, name: name_of(&t), dir: Path::new(&t).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), ..Files::default() }) }
            Some(v @ Value::Str(_)) => array(vec![v.clone()]),
            // one `СсылкаНаФайл` or `Файл`
            Some(v @ Value::Obj(o)) if matches!(&**o, Obj::File(_) | Obj::Props("СсылкаНаФайл", _)) => array(vec![self.file_path(v)?]),
            Some(v) => { let mut out = vec![]; for n in 0.. { let Some(x) = self.nth(v, n)? else { break }; out.push(if let Value::Str(_) = x { x } else { let p = self.file_path(&x)?; Value::str(&self.text(&p)?) }) } array(out) }
            None => self.ask_files(Files { many, ..Files::default() }),
        })
    }
    fn file_path(&self, v: &Value) -> Res { self.get(v, "полноеимя").or_else(|_| self.get(&self.get(v, "файл")?, "полноеимя")).or_else(|_| self.get(v, "имя")) }
    fn file_note(&self, name: &str, at: Value) -> Res { let mut v = crate::plain::new("описаниепередаваемогофайла", &[Value::str(name), at])?; v.take().ok_or_else(|| Exc::from("ОписаниеПередаваемогоФайла")) }
    /// `ПоместитьФайл` and `ПоместитьФайлы`, which end at once: a file that is not told is asked for with the dialog that waits.
    fn put_now(&self, low: &str, a: &mut [Value]) -> Option<Res> {
        if matches!(low, "получитьфайлы" | "getfiles") { return Some(self.get_now(a)) }
        let many = match low { "поместитьфайлы" | "putfiles" => true, "поместитьфайл" | "putfile" => false, _ => return None };
        Some((|| {
            let at = |n: usize| given(a, n).cloned().unwrap_or(Value::Undefined);
            let ask = |v: &Value| -> Res<Vec<Value>> {
                let f = match v { Value::Obj(_) => self.files_of(v)?, v => Files { many, name: match v { Value::Str(t) => t.to_string(), _ => String::new() }, ..Files::default() } };
                let Some(p) = self.picks.get() else { return Err("Выбрать файл можно только в окне".into()) };
                Ok(p(f).iter().map(|t| Value::str(t)).collect())
            };
            let talk = !matches!(at(3), Value::Bool(false));
            if !many {
                let files = if talk { ask(&at(1))? } else { vec![at(1)] };
                let Some(f) = files.first() else { return Ok(Value::Bool(false)) };
                let to = self.put_in(&self.text(f)?, &at(0), &at(4))?;
                for (n, v) in [(0, to), (2, f.clone())] { if let Some(x) = a.get_mut(n) { *x = v } }
                return Ok(Value::Bool(true));
            }
            let mut files: Vec<(Value, Value)> = vec![];
            for n in 0.. {
                let Some(x) = (if let Value::Obj(_) = at(0) { self.nth(&at(0), n)? } else { None }) else { break };
                files.push(if let Value::Obj(_) = x { (self.get(&x, "полноеимя").or_else(|_| self.get(&x, "имя"))?, self.get(&x, "хранение").unwrap_or(Value::Undefined)) } else { (x, Value::Undefined) });
            }
            if files.is_empty() && talk { files = ask(&at(2))?.into_iter().map(|f| (f, Value::Undefined)).collect() }
            for (f, to) in &files {
                let t = self.text(f)?;
                let note = self.file_note(&t, self.put_in(&t, to, &at(4))?)?;
                self.method(&at(1), &Sym::new("Добавить"), &mut vec![note])?;
            }
            Ok(Value::Bool(!files.is_empty()))
        })())
    }
    /// `ПолучитьФайлы(Получаемые, Полученные, Расположение, Интерактивно)`: whether the files are written. The place is a folder or a dialog; without a talk and a place the names are whole.
    fn get_now(&self, a: &[Value]) -> Res {
        let at = |n: usize| given(a, n).cloned().unwrap_or(Value::Undefined);
        let (files, talk) = (need(a, 0)?.clone(), !matches!(at(3), Value::Bool(false)));
        let place = match at(2) {
            Value::Str(t) if !t.is_empty() && !talk => array(vec![Value::Str(t)]),
            v if talk => {
                let f = match &v { Value::Obj(_) => self.files_of(&v)?, v => Files { folder: true, dir: match v { Value::Str(t) => t.to_string(), _ => String::new() }, ..Files::default() } };
                let Some(p) = self.picks.get() else { return Err("Выбрать папку можно только в окне".into()) };
                match p(f).first() { Some(t) => array(vec![Value::str(t)]), None => return Ok(Value::Bool(false)) }
            }
            _ => Value::Undefined,
        };
        let out = if let Value::Obj(_) = place { self.take_out(&place, &files)? } else {
            let mut out = vec![];
            for n in 0.. { let Some(f) = self.nth(&files, n)? else { break }; let (name, at) = (self.text(&self.get(&f, "имя")?)?, self.get(&f, "хранение")?); self.put_out(&at, Path::new(&name))?; out.push(self.file_note(&name, at)?) }
            array(out)
        };
        if let Value::Obj(_) = at(1) { for n in 0.. { let Some(x) = self.nth(&out, n)? else { break }; self.method(&at(1), &Sym::new("Добавить"), &mut vec![x])?; } }
        Ok(Value::Bool(true))
    }
    /// Files that go to the server and come from it.
    fn carry(&self, low: &str, a: &[Value]) -> Option<Res> {
        let at = |n: usize| given(a, n).cloned().unwrap_or(Value::Undefined);
        let yes = |n: usize, d: bool| match at(n) { Value::Bool(b) => b, _ => d };
        let notify = |v: &Value| matches!(v, Value::Undefined) || matches!(v, Value::Obj(o) if matches!(&**o, Obj::Notify { .. })) || of::<Promise>(v).is_some();
        Some((|| match low {
            // (Оповещение, Адрес, Файл, Интерактивно, Форма): the handler gets (Результат, Адрес, ВыбранноеИмяФайла)
            "начатьпомещениефайла" | "beginputfile" => {
                let (address, form) = (at(1), at(4));
                let p = self.paths(given(a, 2), yes(3, true), false)?;
                self.hand(&p, at(0), move |i, v| {
                    let Value::Obj(_) = v else { return Ok(vec![Value::Bool(false), Value::Undefined, Value::Undefined]) };
                    let Some(n) = i.nth(&v, 0)? else { return Ok(vec![Value::Bool(false), Value::Undefined, Value::Undefined]) };
                    Ok(vec![Value::Bool(true), i.put_in(&i.text(&n)?, &address, &form)?, n])
                })?;
                Ok(Value::Undefined)
            }
            // (Оповещение, Файлы, Диалог, Интерактивно, Форма): an array of `ОписаниеПереданногоФайла`
            "начатьпомещениефайлов" | "beginputtingfiles" | "beginputfiles" => {
                let form = at(4);
                let own = given(a, 1).filter(|v| !matches!(v, Value::Undefined));
                let p = if own.is_some() && !yes(3, false) { self.paths(own, false, true)? } else { self.paths(given(a, 2).filter(|v| matches!(v, Value::Obj(_) | Value::Str(_))), yes(3, true), true)? };
                self.hand(&p, at(0), move |i, v| {
                    if let Value::Undefined = v { return Ok(vec![v]) }
                    let mut out = vec![];
                    for n in 0.. { let Some(x) = i.nth(&v, n)? else { break }; let t = i.text(&x)?; let to = i.put_in(&t, &Value::Undefined, &form)?; out.push(i.file_note(&t, to)?) }
                    Ok(vec![array(out)])
                })?;
                Ok(Value::Undefined)
            }
            // (ПроцессПомещения, ПередПомещением, Адрес, Файл, Форма)
            "поместитьфайлнасерверасинх" | "putfiletoserverasync" | "поместитьфайлынасерверасинх" | "putfilestoserverasync" => {
                let (many, address, form) = (low.starts_with("поместитьфайлы") || low.starts_with("putfiles"), at(2), at(4));
                let p = if many { self.paths(given(a, 2), !matches!(at(2), Value::Str(_)), true)? } else { self.paths(given(a, 3), !matches!(at(3), Value::Str(_)), false)? };
                let a = a.to_vec();
                crate::drag::made_of(self, &p, move |i, v| i.put_refs(&a, &v, many, |t| i.put_in(t, if many { &Value::Undefined } else { &address }, &form)))
            }
            // (Завершение, ХодВыполнения, ПередНачалом, Адрес, Файл, Форма), without an address of several
            "начатьпомещениефайланасервер" | "beginputfiletoserver" => self.begin_put(a, false),
            "начатьпомещениефайловнасервер" | "beginputfilestoserver" => self.begin_put(a, true),
            // ([Оповещение], Файлы, Каталог или диалог) and (Оповещение, Файлы, Диалог, Интерактивно)
            "начатьполучениефайлов" | "begingettingfiles" | "начатьполучениефайловссервера" | "begingetfilesfromserver" => {
                let k = usize::from(notify(&at(0)) && a.len() > 1);
                let files = need(a, k)?.clone();
                let ask = low.ends_with("файлов") && low.starts_with("начать") && yes(k + 2, true);
                let to = given(a, k + 1).filter(|v| matches!(v, Value::Str(_)) || self.get(v, "режим").is_ok_and(|m| matches!(m, Value::Sys(e, _) if &*e == "РежимДиалогаВыбораФайла")));
                let p = match to { Some(v @ Value::Str(_)) if !ask => array(vec![v.clone()]), Some(v) if !matches!(v, Value::Str(_)) => self.paths(Some(v), true, false)?, _ => self.ask_files(Files { folder: true, ..Files::default() }) };
                self.hand(&p, if k == 1 { at(0) } else { Value::Undefined }, move |i, v| i.take_out(&v, &files).map(|v| vec![v]))?;
                Ok(Value::Undefined)
            }
            // (Адрес, Имя, Интерактивно) and ([Оповещение], Адрес, Имя, Параметры)
            "получитьфайл" | "getfile" | "начатьполучениефайлассервера" | "begingetfilefromserver" => {
                let k = usize::from(low.starts_with("нач") && matches!(at(0), Value::Obj(_)));
                let (address, name) = (need(a, k)?.clone(), self.text(&at(k + 1))?);
                let p = if low.starts_with("нач") || yes(2, true) || name.is_empty() { self.ask_files(Files { save: true, name: name_of(&name), ..Files::default() }) } else { array(vec![Value::str(&name)]) };
                let write = move |i: &Interp, v: Value| -> Res<Vec<Value>> { let Value::Obj(_) = v else { return Ok(vec![Value::Undefined]) }; let Some(n) = i.nth(&v, 0)? else { return Ok(vec![Value::Undefined]) }; let t = i.text(&n)?; i.put_out(&address, Path::new(&t))?; Ok(vec![array(vec![i.file_note(&t, address)?])]) };
                if k == 1 { self.hand(&p, at(0), write)? } else { then(self, &p, move |i, r| write(i, r?).map(|_| ()))? }
                Ok(Value::Bool(true))
            }
            _ => Err(Exc::nothing()),
        })()).filter(|r: &Res| !matches!(r, Err(x) if x.place == "\0"))
    }
    /// Writes files into the folder that was chosen; the names are of the folder only.
    fn take_out(&self, folder: &Value, files: &Value) -> Res {
        let Value::Obj(_) = folder else { return Ok(Value::Undefined) };
        let Some(dir) = self.nth(folder, 0)? else { return Ok(Value::Undefined) };
        let dir = PathBuf::from(self.text(&dir)?);
        let mut out = vec![];
        for n in 0.. {
            let Some(f) = self.nth(files, n)? else { break };
            let (name, at) = (self.text(&self.get(&f, "имя")?)?, self.get(&f, "хранение")?);
            // a name may have folders in it, but it does not lead out
            let mut to = dir.clone();
            for c in name.replace('\\', "/").split('/').filter(|c| !matches!(*c, "" | "." | "..") && !c.contains(':')) { to.push(c) }
            if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(|x| format!("{}: {x}", p.display()))? }
            self.put_out(&at, &to)?;
            out.push(self.file_note(&to.to_string_lossy(), at)?);
        }
        Ok(array(out))
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_filter_of_files() { assert_eq!(super::kinds("Текст (*.txt)|*.txt;*.log|Все|*.*"), [("Текст (*.txt)".to_string(), vec!["txt".to_string(), "log".into()]), ("Все".into(), vec!["*".into()])]); }
}
