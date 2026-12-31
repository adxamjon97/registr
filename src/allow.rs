//! What code may touch outside of the base: folders, addresses, programs. `ПрофильБезопасности`: a list with a name, kept in the base beside the settings.
//! The profile without a name is for the whole base; until somebody limits it, the configuration may do everything, as in 1C. The safe mode gives nothing but the
//! temporary folder; `УстановитьБезопасныйРежим("Имя")` gives what the profile `Имя` allows. External files that are trusted run without the safe mode.
//! The rule in force lies in the thread: the lowest function that opens a file or a connection asks it, whoever has called it. Work of the platform itself, outside of modules, has none.
use crate::builtins::props;
use crate::interp::{truth, Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

const KEY: &str = "ПрофилиБезопасности";
pub(crate) const UNSAFE: &str = "Нарушение прав доступа: операция недоступна в безопасном режиме";
const CLOSED: &str = "Нарушение прав доступа: операция не разрешена настройками базы";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder { pub path: PathBuf, pub write: bool }
/// `None` of a list: everything.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String, pub note: String,
    pub folders: Option<Vec<Folder>>, pub addresses: Option<Vec<String>>, pub programs: Option<Vec<String>>,
    /// The privileged mode may be turned on inside the safe one.
    pub privileged: bool,
    /// External reports and processors, or folders with them, that may run without the safe mode.
    pub trusted: Vec<PathBuf>,
}
impl Profile {
    /// Nothing is allowed.
    pub fn closed(name: &str) -> Profile { Profile { name: name.into(), folders: Some(vec![]), addresses: Some(vec![]), programs: Some(vec![]), ..Default::default() } }
    fn free(&self) -> bool { self.folders.is_none() && self.addresses.is_none() && self.programs.is_none() }
    /// Whether an external file may do without the safe mode.
    pub fn trusts(&self, file: &Path) -> bool { real(file).is_some_and(|f| self.trusted.iter().filter_map(|t| real(t)).any(|t| f.starts_with(t))) }
}
/// The rule for the code that runs now.
pub(crate) struct Jail { pub profile: Profile, pub safe: bool }
thread_local! { static NOW: RefCell<Option<Rc<Jail>>> = const { RefCell::new(None) }; }
pub(crate) fn put(j: Option<Rc<Jail>>) -> Option<Rc<Jail>> { NOW.with(|n| n.replace(j)) }
/// The rule of this thread, to be put into another one that works for the same code.
pub(crate) fn rule() -> Option<(Profile, bool)> { NOW.with(|n| n.borrow().as_ref().map(|j| (j.profile.clone(), j.safe))) }
fn ask(ok: impl FnOnce(&Profile) -> bool, what: &str) -> Result<(), String> {
    let Some(j) = NOW.with(|n| n.borrow().clone()) else { return Ok(()) };
    if ok(&j.profile) { Ok(()) } else { Err(format!("{}: {what}", if j.safe { UNSAFE } else { CLOSED })) }
}
/// Where a path really leads: links are followed; the end of it may not exist yet, but then it has no `..`.
fn real(p: &Path) -> Option<PathBuf> {
    let p = std::path::absolute(p).ok()?;
    for up in p.ancestors() {
        if let Ok(r) = up.canonicalize() {
            let rest = p.strip_prefix(up).ok()?;
            return rest.components().all(|c| matches!(c, Component::Normal(_))).then(|| if rest.as_os_str().is_empty() { r } else { r.join(rest) })
        }
        // a link that leads nowhere would be followed by the one who writes
        if up.symlink_metadata().is_ok() { return None }
    }
    None
}
fn file(p: &Path, write: bool) -> Result<(), String> {
    ask(|a| { let Some(l) = &a.folders else { return true }; let Some(r) = real(p) else { return false }; let within = |d: &Path| real(d).is_some_and(|d| r.starts_with(d)); within(&std::env::temp_dir()) || l.iter().any(|f| (f.write || !write) && within(&f.path)) }, &p.display().to_string())
}
pub(crate) fn read(p: impl AsRef<Path>) -> Result<(), String> { file(p.as_ref(), false) }
pub(crate) fn write(p: impl AsRef<Path>) -> Result<(), String> { file(p.as_ref(), true) }
/// `https://api.example.ru/x` → the server and the port, when it is said.
fn server(a: &str) -> (String, Option<u16>) {
    let a = a.trim().to_lowercase();
    let a = a.split_once("://").map_or(&*a, |x| x.1);
    let a = a.split('/').next().unwrap_or("");
    match a.rsplit_once(':') { Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h.trim_matches(['[', ']']).into(), p.parse().ok()), _ => (a.trim_matches(['[', ']']).into(), None) }
}
pub(crate) fn net(host: &str, port: u16) -> Result<(), String> {
    let h = host.trim().trim_matches(['[', ']']).trim_end_matches('.').to_lowercase();
    ask(|a| a.addresses.as_ref().is_none_or(|l| l.iter().map(|x| server(x)).any(|(n, p)| p.is_none_or(|p| p == port) && (n == h || n.strip_prefix('*').is_some_and(|n| n.starts_with('.') && h.ends_with(n))))), &format!("{host}:{port}"))
}
/// Another program, a device, or a link that leads out of the base.
pub(crate) fn run(command: &str) -> Result<(), String> {
    let c = command.trim().trim_start_matches('"');
    ask(|a| a.programs.as_ref().is_none_or(|l| l.iter().any(|p| c.strip_prefix(p.trim().trim_matches('"')).is_some_and(|r| r.is_empty() || r.starts_with([' ', '"'])))), command)
}

/// A program with its words. The name has to be the same as in the list, and words that stand there after it come first; `*` in the list: any.
pub(crate) fn program(line: &[String]) -> Result<(), String> {
    let fits = |entry: &String| { let w = crate::programs::words(entry); w == ["*"] || !w.is_empty() && line.starts_with(&w) || line.first().is_some_and(|p| p == entry.trim()) };
    ask(|a| a.programs.as_ref().is_none_or(|l| l.iter().any(fits)), &line.join(" "))
}
/// An address that a browser or another program of the system opens: a server is looked for among the addresses.
pub(crate) fn link(url: &str) -> Result<(), String> {
    let low = url.trim().to_lowercase();
    let port = if low.starts_with("https://") { 443 } else if low.starts_with("http://") { 80 } else { return run(url) };
    // «https://a.example.ru@b.example» goes to the second one
    let host = low.split("://").nth(1).unwrap_or("").split(['/', '?', '#', '\\']).next().unwrap_or("");
    let (host, own) = server(host.rsplit('@').next().unwrap_or(""));
    net(&host, own.unwrap_or(port))
}

fn texts(l: &[Value]) -> Vec<String> { l.iter().map(Value::text).collect() }
fn array(v: impl Iterator<Item = Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v.collect()))) }
/// Lists of a profile on the command line: the word, the property that opens all of it, the list.
const KINDS: [(&str, &str); 3] = [("folder", "папки"), ("address", "адреса"), ("program", "программы")];

impl Interp {
    /// All the profiles; the first one has no name and is of the whole base.
    pub fn profiles(&self) -> Res<Vec<Profile>> {
        let mut all = vec![];
        if let Some(Value::Obj(o)) = self.about(KEY)? { if let Obj::Array(l) = &*o { for v in l.borrow().iter() { all.push(self.profile_of(v)?) } } }
        if all.first().is_none_or(|p| !p.name.is_empty()) { all.insert(0, Profile::default()) }
        Ok(all)
    }
    pub fn keep_profiles(&self, all: &[Profile]) -> Res<()> {
        self.admin()?;
        if self.safe() { return Err(UNSAFE.into()) }
        let l = all.iter().map(|p| match profile_value(p)? { Value::Obj(o) => Ok(if let Obj::Props(_, s) = &*o { Value::Obj(s.clone()) } else { Value::Undefined }), v => Ok(v) }).collect::<Res<Vec<_>>>()?;
        self.say_about(KEY, &array(l.into_iter()))?;
        self.modes.fresh();
        Ok(())
    }
    fn profile_of(&self, v: &Value) -> Res<Profile> {
        let text = |n: &str| self.get(v, n).and_then(|v| self.text(&v));
        let list = |n: &str| -> Res<Vec<Value>> { let l = self.get(v, n)?; let mut out = vec![]; if matches!(l, Value::Undefined) { return Ok(out) } while let Some(x) = self.nth(&l, out.len())? { out.push(x) } Ok(out) };
        let some = |all: &str, n: &str| -> Res<Option<Vec<Value>>> { if truth(&self.get(v, all)?)? { Ok(None) } else { list(n).map(Some) } };
        let folder = |v: &Value| -> Res<Folder> { Ok(match v { Value::Str(s) => Folder { path: PathBuf::from(&**s), write: true }, v => Folder { path: self.text(&self.get(v, "физическийпуть")?)?.into(), write: truth(&self.get(v, "разрешеназапись")?)? } }) };
        Ok(Profile {
            name: text("имя")?.trim().into(), note: text("описание")?,
            folders: some("полныйдоступкфайловойсистеме", "виртуальныекаталоги")?.map(|l| l.iter().map(folder).collect::<Res<_>>()).transpose()?,
            addresses: some("полныйдоступкинтернетресурсам", "интернетресурсы")?.map(|l| texts(&l)), programs: some("полныйдоступквнешнимприложениям", "внешниеприложения")?.map(|l| texts(&l)),
            privileged: truth(&self.get(v, "разрешенпривилегированныйрежим")?)?, trusted: texts(&list("доверенныевнешниефайлы")?).into_iter().map(PathBuf::from).collect(),
        })
    }
    /// The rule of the safe mode with this profile; one that is not there gives nothing.
    pub(crate) fn safe_rule(&self, name: &str) -> Rc<Jail> {
        let p = if name.is_empty() { None } else { self.profiles().ok().and_then(|l| l.into_iter().find(|p| p.name.to_lowercase() == name.to_lowercase())) };
        Rc::new(Jail { profile: p.unwrap_or_else(|| Profile::closed(name)), safe: true })
    }
    /// The rule of the whole base; `None`: it has not been limited.
    pub(crate) fn base_rule(&self) -> Option<Rc<Jail>> {
        // limits that cannot be read are not «no limits»
        let p = self.profiles().map_or_else(|_| Profile::closed(""), |mut l| l.swap_remove(0));
        (!p.free()).then(|| Rc::new(Jail { profile: p, safe: false }))
    }
    /// Methods of `ПрофилиБезопасности`.
    pub(crate) fn profiles_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let named = |n: &str| -> Res<Option<Profile>> { let n = n.trim().to_lowercase(); Ok(self.profiles()?.into_iter().find(|p| p.name.to_lowercase() == n)) };
        Ok(Some(match low {
            "создатьпрофиль" | "createprofile" => profile_value(&Profile::closed(""))?,
            "получить" | "get" => { self.admin()?; array(self.profiles()?.iter().map(profile_value).collect::<Res<Vec<_>>>()?.into_iter()) }
            "найтипоимени" | "findbyname" => { self.admin()?; named(&self.text(need(a, 0)?)?)?.map_or(Ok(Value::Undefined), |p| profile_value(&p))? }
            "записать" | "write" => {
                let p = self.profile_of(need(a, 0)?)?;
                let mut all = self.profiles()?;
                match all.iter_mut().find(|x| x.name.to_lowercase() == p.name.to_lowercase()) { Some(x) => *x = p, None => all.push(p) }
                self.keep_profiles(&all)?;
                Value::Undefined
            }
            "удалить" | "delete" => {
                let n = self.text(need(a, 0)?)?.trim().to_lowercase();
                let mut all = self.profiles()?;
                let was = all.len();
                if n.is_empty() { all[0] = Profile::default() } else { all.retain(|p| p.name.to_lowercase() != n); if all.len() == was { return Err(format!("Профиль безопасности «{n}» не найден").into()) } }
                self.keep_profiles(&all)?;
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    /// `registr allow`: what the words after the base ask for. Gives the text for the person.
    pub fn allow_by_words(&self, words: &[&str]) -> Result<String, String> {
        let say = |x: crate::interp::Exc| x.to_string();
        let (name, w) = match words { ["--profile", n, rest @ ..] => (n.trim(), rest), w => ("", w) };
        let mut all = self.profiles().map_err(say)?;
        let at = all.iter().position(|p| p.name.to_lowercase() == name.to_lowercase());
        if w.is_empty() { self.admin().map_err(say)?; return Ok(all.iter().filter(|p| name.is_empty() || p.name.to_lowercase() == name.to_lowercase()).map(shown).collect::<Vec<_>>().join("\n")) }
        let at = at.unwrap_or_else(|| { all.push(Profile::closed(name)); all.len() - 1 });
        let p = &mut all[at];
        let bad = || format!("registr allow: не понято «{}»", w.join(" "));
        let forget = w[0] == "forget";
        let absent = |v: &str| Err(format!("В списке нет «{v}»"));
        match if forget { &w[1..] } else { w } {
            ["profile"] if forget => { if name.is_empty() { *p = Profile::default() } else { all.remove(at); } }
            [k, how @ ("all" | "list")] if !forget && KINDS.iter().any(|x| x.0 == *k) => { let on = *how == "all"; match *k {
                "folder" => p.folders = if on { None } else { Some(p.folders.take().unwrap_or_default()) }, "address" => p.addresses = if on { None } else { Some(p.addresses.take().unwrap_or_default()) }, _ => p.programs = if on { None } else { Some(p.programs.take().unwrap_or_default()) },
            } }
            ["privileged", y @ ("yes" | "no")] if !forget => p.privileged = *y == "yes",
            ["folder", path, rest @ ..] if matches!(rest, [] | ["read"]) => {
                let path = std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?;
                let l = p.folders.get_or_insert_with(Vec::new);
                let n = l.len();
                l.retain(|f| f.path != path);
                if !forget { l.push(Folder { path, write: rest.is_empty() }) } else if n == l.len() { return absent(&path.display().to_string()) }
            }
            [k @ ("address" | "program"), v] => {
                let l = if *k == "address" { &mut p.addresses } else { &mut p.programs }.get_or_insert_with(Vec::new);
                let n = l.len();
                l.retain(|x| x != v);
                if !forget { l.push(v.to_string()) } else if n == l.len() { return absent(v) }
            }
            ["code", path] => {
                let path = std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?;
                let n = p.trusted.len();
                p.trusted.retain(|x| *x != path);
                if !forget { p.trusted.push(path) } else if n == p.trusted.len() { return absent(&path.display().to_string()) }
            }
            _ => return Err(bad()),
        }
        self.keep_profiles(&all).map_err(say)?;
        Ok(all.iter().find(|p| p.name.to_lowercase() == name.to_lowercase()).map_or_else(|| format!("Профиль «{name}» удален"), shown))
    }
}
fn shown(p: &Profile) -> String {
    let mut t = vec![if p.name.is_empty() { "Вся база:".to_string() } else { format!("Профиль «{}»{}:", p.name, if p.note.is_empty() { String::new() } else { format!(", {}", p.note) }) }];
    let folders = p.folders.as_ref().map(|l| l.iter().map(|f| format!("{}{}", f.path.display(), if f.write { "" } else { " (только чтение)" })).collect::<Vec<_>>());
    for ((_, n), l) in KINDS.iter().zip([folders, p.addresses.clone(), p.programs.clone()]) { t.push(format!("  {n}: {}", match l { None => "все".into(), Some(l) if l.is_empty() => "нет".into(), Some(l) => l.join("; ") })) }
    if p.privileged { t.push("  привилегированный режим разрешен".into()) }
    if !p.trusted.is_empty() { t.push(format!("  внешние файлы без безопасного режима: {}", p.trusted.iter().map(|x| x.display().to_string()).collect::<Vec<_>>().join("; "))) }
    t.join("\n")
}
fn profile_value(p: &Profile) -> Res {
    let folder = |f: &Folder| -> Res { let s = RefCell::new(vec![]); crate::interp::struct_put(&s, "ФизическийПуть", Value::str(&f.path.to_string_lossy()))?; crate::interp::struct_put(&s, "РазрешенаЗапись", Value::Bool(f.write))?; Ok(Value::obj(Obj::Struct(s))) };
    let list = |l: &Option<Vec<String>>| array(l.iter().flatten().map(|x| Value::str(x)));
    props("ПрофильБезопасности", vec![("Имя", Value::str(&p.name)), ("Описание", Value::str(&p.note)),
        ("ПолныйДоступКФайловойСистеме", Value::Bool(p.folders.is_none())), ("ВиртуальныеКаталоги", array(p.folders.iter().flatten().map(folder).collect::<Res<Vec<_>>>()?.into_iter())),
        ("ПолныйДоступКИнтернетРесурсам", Value::Bool(p.addresses.is_none())), ("ИнтернетРесурсы", list(&p.addresses)),
        ("ПолныйДоступКВнешнимПриложениям", Value::Bool(p.programs.is_none())), ("ВнешниеПриложения", list(&p.programs)),
        ("РазрешенПривилегированныйРежим", Value::Bool(p.privileged)), ("ДоверенныеВнешниеФайлы", array(p.trusted.iter().map(|x| Value::str(&x.to_string_lossy()))))])
}
#[cfg(test)]
mod tests {
    use super::*;
    fn with(p: Profile, f: impl FnOnce()) { put(Some(Rc::new(Jail { profile: p, safe: true }))); f(); put(None); }
    #[test]
    fn addresses_and_programs() {
        assert!(net("any.example.ru", 1).is_ok() && run("rm").is_ok() && write("/etc/x").is_ok());
        let p = Profile { addresses: Some(vec!["https://api.example.ru/v1".into(), "*.shop.example.ru".into(), "127.0.0.1:8080".into()]), programs: Some(vec!["/usr/bin/scan".into()]), ..Profile::closed("Обмен") };
        with(p, || {
            assert!(net("API.example.ru", 443).is_ok() && net("a.shop.example.ru", 80).is_ok() && net("127.0.0.1", 8080).is_ok());
            assert!(net("shop.example.ru", 80).is_err() && net("evilshop.example.ru", 80).is_err() && net("127.0.0.1", 81).is_err() && net("api.example.ru.evil.example", 443).is_err());
            let line = |t: &str| program(&crate::programs::words(t));
            assert!(line("/usr/bin/scan -q").is_ok() && line("\"/usr/bin/scan\" -q").is_ok() && line("/usr/bin/scanner").is_err() && line("\"/usr/bin/scan evil\"").is_err() && line("").is_err());
            assert!(link("https://api.example.ru/x?y").is_ok() && link("https://api.example.ru@evil.example/").is_err() && link("https://evil.example\\@api.example.ru/").is_err() && link("mailto:a@example.ru").is_err());
            assert!(run("/usr/bin/scan -q").is_ok() && run("/usr/bin/scanner").is_err() && run("").is_err());
        });
    }
    #[cfg(unix)]
    #[test]
    fn a_link_does_not_lead_out() {
        let d = std::env::temp_dir().join(format!("registr-allow-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::os::unix::fs::symlink("/etc", d.join("link")).unwrap();
        std::os::unix::fs::symlink("/etc/nobody-made-it", d.join("dead")).unwrap();
        with(Profile { folders: Some(vec![Folder { path: "/usr/share".into(), write: false }]), ..Profile::closed("") }, || {
            assert!(write(d.join("x/y.txt")).is_ok() && read(d.join("x")).is_ok());
            assert!(read(d.join("link/passwd")).is_err() && write(d.join("dead")).is_err() && write(d.join("nothing/../../../etc/x")).is_err());
            assert!(read("/usr/share/x").is_ok() && write("/usr/share/x").is_err() && read("/usr/shared").is_err());
        });
        std::fs::remove_dir_all(d).unwrap();
    }
}
