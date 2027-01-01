//! Plugins of the editor: a module of BSL with a few lines about itself at the top. It is run by our own interpreter over an empty base of its own, in the safe mode;
//! what it may see and change is what its heading says and the person has agreed to.
//!
//! ```text
//! // Плагин: Подпись автора
//! // Описание: Ставит дату и имя автора над методом
//! // Права: меняет модуль; интернет: api.example.ru
//! // Клавиши: Ctrl+Alt+S
//! ```
use crate::allow::Profile;
use crate::extra::{Extra, value};
use crate::interp::{Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type R<T> = Result<T, String>;
/// The profile of the safe mode a plugin works in.
const PROFILE: &str = "Плагин";
/// A program that writes more than this is not a plugin.
const MOST: usize = 64 << 20;

/// What a plugin may do outside of itself.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rights { /** Sees the open module. */ pub reads: bool, pub changes: bool, /** Sees names and texts of all modules. */ pub config: bool, /** Servers it may ask. */ pub hosts: Vec<String> }
impl Rights {
    /// `читает модуль; меняет модуль; читает конфигурацию; интернет: a.ru, b.ru`, in Russian, English or Uzbek.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut rights = Self::default();
        for part in text.split(';').map(|part| part.trim().to_lowercase()) {
            let has = |words: &[&str]| words.iter().any(|word| part.contains(word));
            if let Some((_, hosts)) = part.split_once(':').filter(|_| has(&["интернет", "internet"])) { rights.hosts.extend(hosts.split(',').map(|host| host.trim().to_string()).filter(|host| !host.is_empty())) }
            else if has(&["конфигурац", "configuration", "konfiguratsiya"]) { rights.config = true }
            else if has(&["меняет", "change", "zgartir"]) { (rights.reads, rights.changes) = (true, true) }
            else if has(&["читает", "read", "qiydi"]) { rights.reads = true }
        }
        rights
    }
    /// Whether these are no more than the others.
    #[must_use]
    pub fn within(&self, given: &Self) -> bool { (!self.reads || given.reads) && (!self.changes || given.changes) && (!self.config || given.config) && self.hosts.iter().all(|host| given.hosts.contains(host)) }
    /// What several lines of a heading ask for together.
    fn add(&mut self, more: Self) {
        (self.reads, self.changes, self.config) = (self.reads || more.reads, self.changes || more.changes, self.config || more.config);
        self.hosts.extend(more.hosts.into_iter().filter(|host| !self.hosts.contains(host)).collect::<Vec<_>>());
    }
    #[must_use]
    pub fn is_empty(&self) -> bool { *self == Self::default() }
    /// As it is written in a heading.
    #[must_use]
    pub fn text(&self) -> String {
        let hosts = format!("интернет: {}", self.hosts.join(", "));
        [(self.reads && !self.changes, "читает модуль"), (self.changes, "меняет модуль"), (self.config, "читает конфигурацию"), (!self.hosts.is_empty(), hosts.as_str())].into_iter().filter(|part| part.0).map(|part| part.1).collect::<Vec<_>>().join("; ")
    }
}
/// When a plugin is called.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When { /** Its line in the menu, or its keys. */ Pressed, /** All modules have been checked. */ Checked }
impl When {
    pub const ALL: [When; 2] = [When::Pressed, When::Checked];
    #[must_use]
    pub fn method(self) -> &'static str { match self { Self::Pressed => "ПриНажатии", Self::Checked => "ПослеПроверки" } }
}

/// What the heading and the text of a plugin say about it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct About { pub name: String, pub note: String, pub rights: Rights, pub keys: String, pub icon: String, /** Names of settings a person fills in. */ pub settings: Vec<String>, /** Those of them that nobody else should see. */ pub secrets: Vec<String>, /** Colours of the window: a name and `#RRGGBB`. */ pub colors: Vec<(String, String)>, /** `Тёмная`: they are for the dark window. */ pub is_dark: bool, /** Events it answers. */ pub calls: Vec<&'static str> }
/// Words as they are, or in the language of the window: `ru = '…'; uz = '…'`.
fn told(text: &str) -> String { if text.contains("ru = '") { crate::form::nstr(text, crate::tr::code(), "ru") } else { text.into() } }
/// Reads the comments at the top of the module.
pub fn about(code: &str) -> R<About> {
    let mut about = About { is_dark: true, ..About::default() };
    for line in code.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let Some(line) = line.strip_prefix("//") else { if line.is_empty() { continue } else { break } };
        let Some((word, rest)) = line.trim().split_once(':') else { continue };
        let (word, rest) = (word.trim().to_lowercase(), rest.trim().to_string());
        match word.as_str() {
            "плагин" | "plugin" | "plagin" => about.name = told(&rest),
            "описание" | "about" | "tavsif" => about.note = told(&rest),
            "права" | "rights" | "ruxsat" => about.rights.add(Rights::read(&rest)),
            "клавиши" | "keys" | "tugmalar" => about.keys = rest,
            "значок" | "icon" | "belgi" => about.icon = rest,
            "настройка" | "setting" | "sozlama" => about.settings.push(rest),
            "секрет" | "secret" | "sir" => { about.secrets.push(rest.clone()); about.settings.push(rest) }
            "тема" | "theme" | "mavzu" => about.is_dark = !["свет", "light", "yorug"].iter().any(|word| rest.to_lowercase().contains(word)),
            _ => if let Some(color) = word.strip_prefix("цвет ").or_else(|| word.strip_prefix("color ")).or_else(|| word.strip_prefix("rang ")) { about.colors.push((color.trim().into(), rest)) },
        }
    }
    if about.name.is_empty() { return Err(t!("В начале файла нет строки «// Плагин: Имя»").into()) }
    let has = |method: &str| crate::route_code::find(code, method).is_some();
    about.calls = When::ALL.into_iter().map(When::method).filter(|method| has(method)).collect();
    if about.calls.is_empty() && about.colors.is_empty() { return Err(t!("В плагине нет процедуры ПриНажатии(Редактор) или ПослеПроверки(Редактор)").into()) }
    Ok(about)
}

/// A place in a text: the line and the letter, from 0.
type Place = (usize, usize);
/// What the editor shows to a plugin. Only what it may see is put here.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Desk { pub author: String, pub module: String, pub text: String, pub caret: Place, /** Its beginning and its end. */ pub selection: Option<(Place, Place)>, /** The method around the caret: its name and the line of its heading. */ pub method: Option<(String, usize)>, /** Names and texts of all modules. */ pub modules: Vec<(String, String)>, pub settings: Vec<(String, String)>, /** What the check has found: the module, the line, what is wrong. */ pub problems: Vec<(String, usize, String)> }
/// What a plugin has done.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Answer { /** The new text of the module. */ pub text: Option<String>, pub line: usize, /** `Сообщить` */ pub said: Vec<String>, /** Remarks to lines, from 1. */ pub notes: Vec<(usize, String)>, pub fault: Option<String> }

struct State { desk: Desk, rights: Rights, lines: Vec<String>, is_changed: bool, notes: Vec<(usize, String)> }
struct Editor(RefCell<State>);
impl State {
    fn change(&mut self) -> Res<()> { if !self.rights.changes { return Err(t!("Плагину не разрешено менять модуль: в его начале нет «Права: меняет модуль»").into()) } self.is_changed = true; Ok(()) }
    fn see(&self) -> Res<()> { if self.rights.reads { Ok(()) } else { Err(t!("Плагину не разрешено читать модуль: в его начале нет «Права: читает модуль»").into()) } }
    fn put(&mut self, at: usize, text: &str) {
        let new: Vec<String> = text.split('\n').map(String::from).collect();
        let count = new.len();
        self.lines.splice(at..at, new);
        if self.desk.caret.0 >= at { self.desk.caret.0 += count }
        if let Some((_, line)) = &mut self.desk.method { if *line >= at { *line += count } }
        self.desk.selection = None;
    }
    /// Where the word before the caret begins.
    fn word(&self) -> usize {
        let letters: Vec<char> = self.lines.get(self.desk.caret.0).map(|line| line.chars().take(self.desk.caret.1).collect()).unwrap_or_default();
        letters.len() - letters.iter().rev().take_while(|letter| letter.is_alphanumeric() || **letter == '_').count()
    }
    fn span(&self, from: Place, till: Place) -> String {
        let part = |line: usize, from: usize, till: usize| self.lines.get(line).map(|line| line.chars().skip(from).take(till.saturating_sub(from)).collect::<String>()).unwrap_or_default();
        if from.0 == till.0 { return part(from.0, from.1, till.1) }
        (from.0..=till.0).map(|line| part(line, if line == from.0 { from.1 } else { 0 }, if line == till.0 { till.1 } else { usize::MAX })).collect::<Vec<_>>().join("\n")
    }
    fn replace(&mut self, from: Place, till: Place, new: &str) {
        let head = self.span((from.0, 0), from);
        let tail = self.span(till, (till.0, usize::MAX));
        let text: Vec<String> = format!("{head}{new}{tail}").split('\n').map(String::from).collect();
        self.desk.caret = (from.0 + text.len() - 1, text.last().map_or(0, |line| line.chars().count()) - tail.chars().count());
        self.lines.splice(from.0..=till.0.min(self.lines.len().max(1) - 1), text);
        self.desk.selection = None;
    }
    fn line(&self, number: i64) -> Res<usize> { usize::try_from(number - 1).ok().filter(|line| *line < self.lines.len()).ok_or_else(|| t!("Строки {row} в модуле нет", row = number).into()) }
}
fn whole(interp: &Interp, value: &Value) -> Res<i64> { interp.text(value)?.replace(['\u{a0}', ' '], "").parse().map_err(|_| t!("Нужен номер строки").into()) }
impl Extra for Editor {
    fn kind(&self) -> &'static str { "Редактор" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let state = self.0.borrow();
        Ok(Some(match low {
            "автор" | "author" => Value::str(&state.desk.author),
            "имямодуля" | "modulename" => { state.see()?; Value::str(&state.desk.module) }
            "текст" | "text" => { state.see()?; Value::str(&state.lines.join("\n")) }
            "выделенныйтекст" | "selectedtext" => { state.see()?; Value::str(&state.desk.selection.map(|(from, till)| state.span(from, till)).unwrap_or_default()) }
            "номерстроки" | "linenumber" => { state.see()?; Value::int(state.desk.caret.0 as i64 + 1) }
            "текстстроки" | "linetext" => { state.see()?; Value::str(state.lines.get(state.desk.caret.0).map_or("", String::as_str)) }
            "словопередкурсором" | "wordbeforecaret" => { state.see()?; Value::str(&state.span((state.desk.caret.0, state.word()), state.desk.caret)) }
            "имяметода" | "methodname" => { state.see()?; Value::str(state.desk.method.as_ref().map_or("", |method| method.0.as_str())) }
            _ => return Ok(None),
        }))
    }
    fn set(&self, interp: &Interp, _: &Rc<Obj>, low: &str, new: &Value) -> Res<bool> {
        let new = interp.text(new)?.replace("\r\n", "\n");
        let mut state = self.0.borrow_mut();
        match low {
            "текст" | "text" => { state.change()?; state.lines = new.split('\n').map(String::from).collect(); state.desk.selection = None; state.desk.caret.0 = state.desk.caret.0.min(state.lines.len() - 1) }
            "выделенныйтекст" | "selectedtext" => { state.change()?; let (from, till) = state.desk.selection.unwrap_or((state.desk.caret, state.desk.caret)); state.replace(from, till, &new) }
            "текстстроки" | "linetext" => { state.change()?; let line = state.desk.caret.0; state.replace((line, 0), (line, usize::MAX), &new) }
            "словопередкурсором" | "wordbeforecaret" => { state.change()?; let (from, till) = ((state.desk.caret.0, state.word()), state.desk.caret); state.replace(from, till, &new) }
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn call(&self, interp: &Interp, _: &Rc<Obj>, low: &str, given: &mut [Value]) -> Res<Option<Value>> {
        let words = |number: usize| -> Res<String> { Ok(interp.text(need(given, number)?)?.replace("\r\n", "\n")) };
        let list = |all: Vec<Value>| Value::obj(Obj::Array(RefCell::new(all)));
        Ok(Some(match low {
            "вставитьстрокувыше" | "insertlineabove" => {
                let text = words(0)?;
                let mut state = self.0.borrow_mut();
                state.change()?;
                // directives stand with their method
                let mut at = state.desk.method.as_ref().map_or(state.desk.caret.0, |method| method.1);
                while at > 0 && state.lines[at - 1].trim_start().starts_with('&') { at -= 1 }
                state.put(at, &text);
                Value::Undefined
            }
            "вставитьстрокуниже" | "insertlinebelow" => {
                let text = words(0)?;
                let mut state = self.0.borrow_mut();
                state.change()?;
                let line = state.desk.caret.0;
                let tabs: String = state.lines.get(line).map(|own| own.chars().take_while(|letter| letter.is_whitespace()).collect()).unwrap_or_default();
                state.put(line + 1, &text.split('\n').map(|own| format!("{tabs}{own}")).collect::<Vec<_>>().join("\n"));
                Value::Undefined
            }
            "количествострок" | "linecount" => { let state = self.0.borrow(); state.see()?; Value::int(state.lines.len() as i64) }
            "получитьстроку" | "getline" => { let number = whole(interp, need(given, 0)?)?; let state = self.0.borrow(); state.see()?; Value::str(&state.lines[state.line(number)?]) }
            "заменитьстроку" | "replaceline" => { let (number, text) = (whole(interp, need(given, 0)?)?, words(1)?); let mut state = self.0.borrow_mut(); state.change()?; let line = state.line(number)?; state.lines.splice(line..=line, text.split('\n').map(String::from)); Value::Undefined }
            "замечание" | "remark" => { let (number, text) = (whole(interp, need(given, 0)?)?, words(1)?); let mut state = self.0.borrow_mut(); state.see()?; let line = state.line(number)?; state.notes.push((line + 1, text)); Value::Undefined }
            "настройка" | "setting" => { let name = words(0)?.to_lowercase(); Value::str(self.0.borrow().desk.settings.iter().find(|own| own.0.to_lowercase() == name).map_or("", |own| own.1.as_str())) }
            "ошибкипроверки" | "problems" => list({ let state = self.0.borrow(); state.see()?; state.desk.problems.clone() }.iter().map(|(module, line, what)| Value::str(&format!("{module}, {}: {what}", t!("строка {line}", line = line)))).collect()),
            "именамодулей" | "modulenames" => { let state = self.0.borrow(); if !state.rights.config { return Err(t!("Плагину не разрешено читать конфигурацию: в его начале нет «Права: читает конфигурацию»").into()) } list(state.desk.modules.iter().map(|own| Value::str(&own.0)).collect()) }
            "текстмодуля" | "moduletext" => {
                let name = words(0)?.to_lowercase();
                let state = self.0.borrow();
                if !state.rights.config { return Err(t!("Плагину не разрешено читать конфигурацию: в его начале нет «Права: читает конфигурацию»").into()) }
                state.desk.modules.iter().find(|own| own.0.to_lowercase() == name).map_or(Value::Undefined, |own| Value::str(&own.1))
            }
            _ => return Ok(None),
        }))
    }
}

/// A folder that goes away with the run.
struct Nest(PathBuf);
impl Drop for Nest { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
/// Runs a plugin here and now. The editor calls it in a program of its own, see [`answer`], so that a plugin that never ends can be stopped.
pub fn run(code: &str, when: When, desk: Desk, given: &Rights) -> R<Answer> {
    let about = about(code)?;
    if !about.rights.within(given) { return Err(t!("Плагин просит больше прав, чем ему дано: {rights}", rights = about.rights.text())) }
    let nest = Nest(std::env::temp_dir().join(format!("registr-plugin-{}", crate::change::fresh()?)));
    let fail = |fault: std::io::Error| fault.to_string();
    std::fs::create_dir_all(nest.0.join("CommonModules/Плагин/Ext")).map_err(fail)?;
    std::fs::write(nest.0.join("CommonModules/Плагин.xml"), format!("{}<CommonModule uuid=\"{}\"><Properties><Name>Плагин</Name><Global>false</Global><Server>true</Server></Properties></CommonModule></MetaDataObject>", crate::change::HEAD, crate::change::fresh()?)).map_err(fail)?;
    std::fs::write(nest.0.join("CommonModules/Плагин/Ext/Module.bsl"), code).map_err(fail)?;
    let interp = Interp::open(&nest.0, ":memory:")?;
    interp.keep_profiles(&[Profile { addresses: Some(about.rights.hosts.clone()), ..Profile::closed(PROFILE) }]).map_err(|fault| fault.to_string())?;
    // it stays on: a method cannot take off what was put on before it
    interp.make_safe(PROFILE);
    let caret = desk.caret;
    let lines = desk.text.split('\n').map(|line| line.trim_end_matches('\r').to_string()).collect();
    let editor = value(Editor(RefCell::new(State { desk, rights: about.rights, lines, is_changed: false, notes: vec![] })));
    let done = interp.call_export(&format!("Плагин.{}", when.method()), vec![editor.clone()]);
    let said = interp.messages.take().into_iter().chain(interp.notices.take()).collect::<Vec<_>>();
    let own = crate::extra::of::<Editor>(&editor).ok_or("Редактор")?;
    let state = own.0.borrow();
    Ok(match done {
        // a plugin that has failed half way changes nothing
        Err(fault) => Answer { said, line: caret.0, fault: Some(fault.to_string()), ..Answer::default() },
        Ok(_) => Answer { text: state.is_changed.then(|| state.lines.join("\n")), line: state.desk.caret.0, said, notes: state.notes.clone(), fault: None },
    })
}

// ---- a program of its own ----

/// Texts one after another, each with its length before it.
fn pack(parts: &[String]) -> Vec<u8> { parts.iter().flat_map(|part| [format!("{}\n", part.len()).as_bytes(), part.as_bytes()].concat()).collect() }
fn unpack(mut bytes: &[u8]) -> R<std::vec::IntoIter<String>> {
    let mut parts = vec![];
    while !bytes.is_empty() {
        let end = bytes.iter().position(|byte| *byte == b'\n').ok_or("plugin")?;
        let size: usize = std::str::from_utf8(&bytes[..end]).ok().and_then(|text| text.parse().ok()).ok_or("plugin")?;
        let part = bytes.get(end + 1..end + 1 + size).ok_or("plugin")?;
        parts.push(String::from_utf8_lossy(part).into_owned());
        bytes = &bytes[end + 1 + size..];
    }
    Ok(parts.into_iter())
}
fn pairs(list: &[(String, String)]) -> Vec<String> { std::iter::once(list.len().to_string()).chain(list.iter().flat_map(|(name, text)| [name.clone(), text.clone()])).collect() }
fn number(parts: &mut std::vec::IntoIter<String>) -> R<usize> { parts.next().and_then(|part| part.parse().ok()).ok_or_else(|| "plugin".to_string()) }
fn word(parts: &mut std::vec::IntoIter<String>) -> R<String> { parts.next().ok_or_else(|| "plugin".to_string()) }
fn pairs_of(parts: &mut std::vec::IntoIter<String>) -> R<Vec<(String, String)>> { (0..number(parts)?).map(|_| Ok((word(parts)?, word(parts)?))).collect() }

/// What the program of a plugin gets.
#[must_use]
pub fn order(code: &str, when: When, desk: &Desk, given: &Rights) -> Vec<u8> {
    let place = |place: Place| [place.0.to_string(), place.1.to_string()];
    let mut parts = vec![crate::tr::code().to_string(), code.to_string(), when.method().into(), given.text(), desk.author.clone(), desk.module.clone(), desk.text.clone()];
    parts.extend(place(desk.caret));
    match desk.selection { Some((from, till)) => { parts.push("1".into()); parts.extend(place(from)); parts.extend(place(till)) } None => parts.push("0".into()) }
    match &desk.method { Some((name, line)) => parts.extend(["1".into(), name.clone(), line.to_string()]), None => parts.push("0".into()) }
    parts.extend(pairs(&desk.modules));
    parts.extend(pairs(&desk.settings));
    parts.push(desk.problems.len().to_string());
    parts.extend(desk.problems.iter().flat_map(|(module, line, what)| [module.clone(), line.to_string(), what.clone()]));
    pack(&parts)
}
/// The whole program of a plugin: the order from the input, the answer to the output.
pub fn answer(mut input: impl Read, mut output: impl Write) -> R<()> {
    let mut bytes = vec![];
    input.read_to_end(&mut bytes).map_err(|fault| fault.to_string())?;
    let mut parts = unpack(&bytes)?;
    crate::tr::set(&word(&mut parts)?);
    let (code, method, given) = (word(&mut parts)?, word(&mut parts)?, Rights::read(&word(&mut parts)?));
    let when = When::ALL.into_iter().find(|when| when.method() == method).ok_or("plugin")?;
    let mut desk = Desk { author: word(&mut parts)?, module: word(&mut parts)?, text: word(&mut parts)?, caret: (number(&mut parts)?, number(&mut parts)?), ..Desk::default() };
    if number(&mut parts)? == 1 { desk.selection = Some(((number(&mut parts)?, number(&mut parts)?), (number(&mut parts)?, number(&mut parts)?))) }
    if number(&mut parts)? == 1 { desk.method = Some((word(&mut parts)?, number(&mut parts)?)) }
    (desk.modules, desk.settings) = (pairs_of(&mut parts)?, pairs_of(&mut parts)?);
    desk.problems = (0..number(&mut parts)?).map(|_| Ok((word(&mut parts)?, number(&mut parts)?, word(&mut parts)?))).collect::<R<_>>()?;
    let answer = run(&code, when, desk, &given).unwrap_or_else(|fault| Answer { fault: Some(fault), ..Answer::default() });
    let mut parts = vec![answer.text.is_some().to_string(), answer.text.unwrap_or_default(), answer.line.to_string(), answer.fault.is_some().to_string(), answer.fault.unwrap_or_default(), answer.said.len().to_string()];
    parts.extend(answer.said);
    parts.extend(pairs(&answer.notes.into_iter().map(|(line, what)| (line.to_string(), what)).collect::<Vec<_>>()));
    output.write_all(&pack(&parts)).and_then(|()| output.flush()).map_err(|fault| fault.to_string())
}
/// The answer of such a program.
pub fn answered(bytes: &[u8]) -> R<Answer> {
    let mut parts = unpack(bytes)?;
    let (has_text, text, line, has_fault, fault) = (word(&mut parts)? == "true", word(&mut parts)?, number(&mut parts)?, word(&mut parts)? == "true", word(&mut parts)?);
    let said = (0..number(&mut parts)?).map(|_| word(&mut parts)).collect::<R<_>>()?;
    let notes = pairs_of(&mut parts)?.into_iter().map(|(line, what)| (line.parse().unwrap_or(1), what)).collect();
    Ok(Answer { text: has_text.then_some(text), line, said, notes, fault: has_fault.then_some(fault) })
}
/// Starts the program and waits for it no longer than `wait`.
pub fn ask(program: &Path, order: &[u8], wait: std::time::Duration) -> R<Answer> {
    use std::process::{Command, Stdio};
    let mut command = Command::new(program);
    command.arg("--plugin").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    // it knows nothing of the person's surroundings but where temporary files go and how the network is reached
    command.env_clear();
    for name in ["PATH", "SystemRoot", "SystemDrive", "TEMP", "TMP", "TMPDIR", "HOME", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY", "https_proxy", "http_proxy", "no_proxy", "SSL_CERT_FILE", "SSL_CERT_DIR"] { if let Some(own) = std::env::var_os(name) { command.env(name, own); } }
    let mut child = command.spawn().map_err(|fault| fault.to_string())?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let given = order.to_vec();
    std::thread::spawn(move || { if let Some(mut input) = input { let _ = input.write_all(&given); } });
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut bytes = vec![]; if let Some(output) = output { let _ = output.take(MOST as u64).read_to_end(&mut bytes); } let _ = sender.send(bytes); });
    let bytes = receiver.recv_timeout(wait);
    let _ = child.kill();
    let _ = child.wait();
    match bytes {
        Ok(bytes) if bytes.is_empty() => Err(t!("Плагин остановился с ошибкой").into()),
        Ok(bytes) => answered(&bytes),
        Err(_) => Err(t!("Плагин не ответил за {n} секунд и остановлен", n = wait.as_secs())),
    }
}
