//! What a module may ask about the computer, the program and the session: `СистемнаяИнформация`, sessions, screens, the title of the window, `СтрокаСоединенияИнформационнойБазы`.
//! All of it is found here and stays here: nothing is asked of other computers and nothing is sent.
use crate::builtins::props;
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::sessions::Session;
use crate::value::Value;
use crate::window_mode::WindowMode;
use std::cell::{Cell, RefCell};

/// The version of the platform whose behaviour is followed: configurations compare it with the least one they need.
pub const PLATFORM: &str = "8.3.27.1719";

/// What modules want of the main window, and what the window knows. `title`: `None`, that of the configuration.
#[derive(Default)]
pub struct Caption { title: RefCell<Option<String>>, short: RefCell<Option<String>>, stale: Cell<bool>, screens: RefCell<Vec<[i64; 3]>>, /** The mode of the window a module has set. */ pub(crate) mode: Cell<Option<WindowMode>>, /** The mode of this base on this computer. */ pub(crate) local_mode: Cell<Option<WindowMode>>, /** The window is there: its mode stays. */ pub(crate) begun: Cell<bool> }

/// `Новый СистемнаяИнформация`
pub(crate) fn info() -> Res {
    props("СистемнаяИнформация", vec![
        ("ВерсияОС", Value::str(&os())), ("ВерсияПриложения", Value::str(PLATFORM)), ("ИдентификаторКлиента", crate::value::uuid(&client())), ("ИнформацияПрограммыПросмотра", Value::str("")),
        ("ОперативнаяПамять", Value::int(memory())), ("Процессор", Value::str(&processor())), ("ТипПлатформы", Value::Sys("ТипПлатформы".into(), platform().into())), ("ВариантПриложения", Value::str("")),
    ])
}
fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86") => "Windows_x86", ("windows", _) => "Windows_x86_64", ("macos", _) => "MacOS_x86_64",
        (_, "x86") => "Linux_x86", (_, "aarch64") => "Linux_ARM64", _ => "Linux_x86_64",
    }
}
/// The value of a line `name = value` or `name: value` in a text of the system.
fn line(text: &str, name: &str, sign: char) -> Option<String> { text.lines().filter_map(|l| l.split_once(sign)).find(|l| l.0.trim() == name).map(|l| l.1.trim().trim_matches('"').to_string()) }
#[cfg(not(windows))]
fn os() -> String {
    std::fs::read_to_string("/etc/os-release").ok().and_then(|t| line(&t, "PRETTY_NAME", '=')).unwrap_or_else(|| std::env::consts::OS.into())
}
#[cfg(windows)]
fn os() -> String {
    #[repr(C)]
    struct Version { size: u32, major: u32, minor: u32, build: u32, platform: u32, pack: [u16; 128] }
    #[link(name = "ntdll")]
    unsafe extern "system" { fn RtlGetVersion(v: *mut Version) -> i32; }
    let mut v = Version { size: size_of::<Version>() as u32, major: 0, minor: 0, build: 0, platform: 0, pack: [0; 128] };
    // it fills the structure whose size it is told, and nothing else
    if unsafe { RtlGetVersion(&mut v) } == 0 { format!("Microsoft Windows version {}.{} (Build {})", v.major, v.minor, v.build) } else { "Microsoft Windows".into() }
}
/// Megabytes; 0: not known.
fn memory() -> i64 { crate::agent_state::memory().0 as i64 }
fn processor() -> String { std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|t| line(&t, "model name", ':')).or_else(|| std::env::var("PROCESSOR_IDENTIFIER").ok()).unwrap_or_else(|| std::env::consts::ARCH.into()) }
/// A number of this computer and its user, for settings that belong to them. It is made by chance once and says nothing about either.
fn client() -> [u8; 16] {
    static ID: std::sync::OnceLock<[u8; 16]> = std::sync::OnceLock::new();
    *ID.get_or_init(|| {
        let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
        let dir = if cfg!(windows) { var("APPDATA") } else if cfg!(target_os = "macos") { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config"))) };
        let Some(f) = dir.map(|d| d.join("registr").join("client-id")) else { return crate::db::new_id() };
        let read = || std::fs::read_to_string(&f).ok().and_then(|t| crate::meta::uuid(t.trim()));
        if let Some(id) = read() { return id }
        let id = crate::db::new_id();
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        // two programs that start together: the first one names it
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) { Ok(mut o) => { let _ = std::io::Write::write_all(&mut o, crate::value::hex(&id).as_bytes()); id } Err(_) => read().unwrap_or(id) }
    })
}
/// `File="…";` or `Srvr="…";Ref="…";`: only the place of a base. The name of the user, the password and the settings of the connection are left out.
pub(crate) fn connection(base: Option<&str>) -> String {
    let q = |s: &str| s.replace('"', "\"\"");
    let Some(b) = base else { return "File=\":memory:\";".into() };
    let Some((_, rest)) = b.split_once("://") else { return format!("File=\"{}\";", q(&crate::source::plain(crate::keep::folder_of(b).unwrap_or(b).into()).to_string_lossy())) };
    let (rest, more) = rest.find(['?', '#']).map_or((rest, ""), |i| rest.split_at(i));
    let cut = !rest.contains('@') && more.contains('@');
    // a password may have any signs in it, `/` and `@` too
    let rest = rest.rsplit_once('@').map_or(rest, |x| x.1);
    let (host, name) = rest.split_once('/').unwrap_or((rest, ""));
    // a sign that had to be written as `%3F` has cut the password: what is left may be a part of it
    let port = host.rsplit_once(':').is_none_or(|x| x.1.ends_with(']') || x.1.bytes().all(|c| c.is_ascii_digit()));
    let (host, name) = if !port || cut && !rest.contains('/') { ("", "") } else { (host, name) };
    format!("Srvr=\"{}\";Ref=\"{}\";", q(host), q(name))
}
impl Interp {
    /// What a module has made the title of the main window; `None`: that of the configuration stays. The short one is for a list of windows.
    pub fn caption(&self) -> Option<String> { self.caption.title.borrow().clone() }
    pub fn caption_short(&self) -> Option<String> { self.caption.short.borrow().clone() }
    /// `ОбновитьИнтерфейс` was called: a window makes its sections again. True once.
    pub fn interface_stale(&self) -> bool { self.caption.stale.take() }
    /// A window says what screens there are: the width, the height, dots per inch.
    pub fn set_screens(&self, s: Vec<[i64; 3]>) { *self.caption.screens.borrow_mut() = s }
    /// `СеансИнформационнойБазы`
    fn session_value(&self, s: &Session, app: &str) -> Res {
        let all = Value::obj(Obj::Users);
        let user = match &all { Value::Obj(u) if s.user.is_empty() && s.mine => self.users_call(u, "текущийпользователь", &[])?.unwrap_or(Value::Undefined), Value::Obj(u) if !s.user.is_empty() => self.users_call(u, "найтипоимени", &[Value::str(&s.user)])?.unwrap_or(Value::Undefined), _ => Value::Undefined };
        props("СеансИнформационнойБазы", vec![("НомерСеанса", Value::int(s.number)), ("НомерСоединения", Value::int(s.number)), ("ИмяКомпьютера", Value::str(&s.computer)), ("ИмяПриложения", Value::str(app)), ("НачалоСеанса", Value::Date(s.start)), ("Пользователь", user), ("ФоновоеЗадание", if s.mine { self.my_job() } else { Value::Undefined })])
    }
    /// The session that asks, even when it has no seat: a job, a command.
    fn session_here(&self) -> Session { Session { id: [0; 16], number: self.seat_number(), user: self.user_name(), computer: crate::sessions::computer(), start: self.journal.began, active: 0, mine: true } }
    /// Those who work now; the one that asks is always among them.
    fn sessions_here(&self) -> Res<Vec<Session>> {
        let mut all = self.sessions()?;
        if !all.iter().any(|s| s.mine) { all.push(self.session_here()) }
        Ok(all)
    }
    pub(crate) fn system_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let text = |i: usize| given(a, i).map_or(Ok(String::new()), |v| self.text(v));
        (|| Ok(Some(match low {
            "строкасоединенияинформационнойбазы" | "infobaseconnectionstring" => Value::str(&connection(self.jobs.file())),
            "номерсеансаинформационнойбазы" | "infobasesessionnumber" | "номерсоединенияинформационнойбазы" | "infobaseconnectionnumber" => Value::int(self.seat_number()),
            "получитьсеансыинформационнойбазы" | "getinfobasesessions" => Value::obj(Obj::Array(RefCell::new(self.sessions_here()?.iter().map(|s| self.session_value(s, "1CV8C")).collect::<Res<_>>()?))),
            "получитьтекущийсеансинформационнойбазы" | "getcurrentinfobasesession" => {
                let me = self.session_here();
                self.session_value(&me, self.jobs.app())?
            }
            "видклиентскогоприложения" | "clientapplicationtype" => Value::Sys("ВидКлиентскогоПриложения".into(), "ТонкийКлиент".into()),
            "получитьскоростьклиентскогосоединения" | "getclientconnectionspeed" => Value::Sys("СкоростьКлиентскогоСоединения".into(), "Обычная".into()),
            "получитьинформациюэкрановклиента" | "getclientdisplaysinformation" => {
                let s = self.caption.screens.borrow();
                // without a window: what most people have
                let all = if s.is_empty() { vec![[1920, 1080, 96]] } else { s.clone() };
                Value::obj(Obj::Array(RefCell::new(all.iter().map(|x| props("ИнформацияЭкранаКлиента", vec![("Ширина", Value::int(x[0])), ("Высота", Value::int(x[1])), ("DPI", Value::int(x[2]))])).collect::<Res<_>>()?)))
            }
            "установитьзаголовокклиентскогоприложения" | "setclientapplicationcaption" => { need(a, 0)?; *self.caption.title.borrow_mut() = Some(text(0)?); Value::Undefined }
            "получитьзаголовокклиентскогоприложения" | "getclientapplicationcaption" => match self.caption() { Some(t) => Value::str(&t), None => self.meta_call("", "представление", &[])?.unwrap_or(Value::Undefined) },
            "установитькраткийзаголовокприложения" | "setshortapplicationcaption" => { need(a, 0)?; *self.caption.short.borrow_mut() = Some(text(0)?); Value::Undefined }
            "получитькраткийзаголовокприложения" | "getshortapplicationcaption" => Value::str(&self.caption_short().unwrap_or_default()),
            "обновитьинтерфейс" | "refreshinterface" => { self.access.fits.borrow_mut().clear(); self.caption.stale.set(true); Value::Undefined }
            _ => return Ok(None),
        })))().transpose()
    }
}
#[test]
fn a_connection_string_has_no_secrets() {
    assert_eq!(connection(Some("/tmp/base.db")), "File=\"/tmp/base.db\";");
    for u in ["postgres://ivan:p@ss/word@db.example.ru:5432/shop?password=x&sslmode=off", "postgresql://db.example.ru:5432/shop?user=ivan&password=p@ss"] { assert_eq!(connection(Some(u)), "Srvr=\"db.example.ru:5432\";Ref=\"shop\";"); }
    for u in ["postgres://ivan:p?x@db.example.ru/shop", "postgres://ivan:77?x@db.example.ru/shop", "postgres://ivan:p/a#x@db.example.ru/shop"] { assert_eq!(connection(Some(u)), "Srvr=\"\";Ref=\"\";"); }
}
