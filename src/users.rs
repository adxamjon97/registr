//! Users of a base: `ПользователиИнформационнойБазы`. A password is never kept: only a salted slow hash of it.
use crate::db::{new_id, Db, Sql, R};
use crate::interp::{truth, Exc, Interp, Res};
use crate::objects::Obj;
use crate::rights::DENIED;
use crate::value::{self, Value};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The table appears with the first user: a base without users stays as it was.
const TABLE: &str = "_Пользователи";
/// Rounds of the hash for new passwords; an old one keeps the number it was made with.
const ROUNDS: u32 = 600_000;
pub const WRONG: &str = words!("Неверное имя пользователя или пароль");
pub const NAMELESS: &str = words!("В базе есть пользователи: укажите имя пользователя и пароль");

/// Why a base did not open for somebody. The text of each is for people; a window keeps the kind to know what to ask again.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// There are users, and nobody is named.
    Nameless,
    /// No such user, a wrong password, or a user who may not enter: one answer for all three.
    Wrong,
    /// Too many wrong passwords for this name one after another: seconds until the next try. The right password waits, too.
    Wait(i64),
    /// The base itself: a broken table, a connection that is lost.
    Other(String),
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(match self { Refusal::Nameless => crate::tr::tr(NAMELESS), Refusal::Wrong => crate::tr::tr(WRONG), Refusal::Wait(n) => return f.write_str(&t!("Слишком много неверных попыток. Повторите через {n} с", n)), Refusal::Other(x) => x }) }
}
impl From<String> for Refusal { fn from(x: String) -> Refusal { Refusal::Other(x) } }
impl From<&str> for Refusal { fn from(x: &str) -> Refusal { Refusal::Other(x.into()) } }
impl From<Refusal> for String { fn from(x: Refusal) -> String { x.to_string() } }

/// One user as the base keeps him.
#[derive(Clone)]
pub struct User { pub id: [u8; 16], pub name: String, pub full: String, hash: String, pub roles: Vec<String>, /** May enter with a password. */ pub enters: bool, pub shown: bool, /** The code of the language, empty: the one of the configuration. */ pub lang: String, /** What the program does not act by, see `user_more.rs`. */ pub(crate) more: crate::user_more::More }
impl User {
    pub fn has_password(&self) -> bool { !self.hash.is_empty() }
    /// `АутентификацияТокеномДоступа`
    fn by_token(&self) -> bool { self.more.iter().any(|m| m.0 == "аутентификациятокеномдоступа" && m.1 == "1") }
    /// Whether the account of an organisation may let him in, see `provider.rs`: he enters in the usual way, or has `АутентификацияOpenIDConnect`. Without both he is shut out.
    pub(crate) fn by_provider(&self) -> bool { self.enters || self.more.iter().any(|m| m.0 == "аутентификацияopenidconnect" && m.1 == "1") }
    fn has_mail(&self, mail: &str) -> bool { self.more.iter().any(|m| m.0 == "адресэлектроннойпочты" && m.1.trim().eq_ignore_ascii_case(mail)) }
}
impl std::fmt::Debug for User { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "User({})", self.name) } }
/// `ПользовательИнформационнойБазы`: changes are kept by `Записать`.
pub struct UserObj { pub(crate) rec: RefCell<User>, is_new: Cell<bool> }
/// Who opens a base.
#[derive(Clone)]
pub enum Login {
    /// From `REGISTR_USER` and `REGISTR_PASSWORD`.
    Env,
    Name { name: String, password: String },
    /// Someone who has entered already.
    Pass(Pass),
    /// By the account of an organisation: only `provider::Signing` gives a proof, and the base looks at it once more.
    Provider(crate::provider::Proof),
}
impl std::fmt::Debug for Login { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(match self { Login::Env => "Env", Login::Name { .. } => "Name", Login::Pass(_) => "Pass", Login::Provider(_) => "Provider" }) } }
/// Lets the program open the same base again for the same user: a report in its thread, a job. Only an open base gives it, and it holds no password.
#[derive(Clone)]
pub struct Pass(Option<[u8; 16]>);
impl Pass { pub(crate) fn id(&self) -> Option<[u8; 16]> { self.0 } }

fn pbkdf2(password: &[u8], salt: &[u8], rounds: u32) -> R<[u8; 32]> {
    let key = Hmac::<Sha256>::new_from_slice(password).map_err(|x| x.to_string())?;
    let step = |d: &[&[u8]]| -> [u8; 32] { let mut m = key.clone(); for d in d { m.update(d) } m.finalize().into_bytes().into() };
    // one block: the hash is as long as SHA-256
    let mut u = step(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds {
        u = step(&[&u]);
        for (o, x) in out.iter_mut().zip(u) { *o ^= x }
    }
    Ok(out)
}
fn bytes(hex: &str) -> Option<Vec<u8>> { if !hex.is_ascii() || hex.len() % 2 == 1 { return None } (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect() }
/// `pbkdf2-sha256$rounds$salt$hash`
fn hash(password: &str) -> R<String> {
    let mut salt = [0u8; 16];
    // a salt that repeats is no salt: no random device, no password
    crate::db::random(&mut salt).map_err(|x| format!("нет источника случайных чисел: {x}"))?;
    Ok(format!("pbkdf2-sha256${ROUNDS}${}${}", value::hex(&salt), value::hex(&pbkdf2(password.as_bytes(), &salt, ROUNDS)?)))
}
/// A secret code as it may be kept in a file: nobody can read it back.
pub fn sealed_code(code: &str) -> Result<String, String> { hash(code).map_err(|error| error.to_string()) }
/// Whether this is the code that was sealed.
#[must_use]
pub fn is_sealed_code(code: &str, sealed: &str) -> bool { verify(code, sealed).unwrap_or(false) }
/// Whether a text is what `hash` gives.
fn kept_well(t: &str) -> bool { matches!(t.split('$').collect::<Vec<_>>()[..], ["pbkdf2-sha256", r, s, h] if r.parse::<u32>().is_ok_and(|r| (1..=ROUNDS * 4).contains(&r)) && bytes(s).is_some() && bytes(h).is_some_and(|h| h.len() == 32)) }
/// How 1C before 8.3.26 writes a password: two SHA-1 in Base64, of the password and of it in capital letters.
fn old_pair(password: &str) -> String { let one = |t: &str| crate::picture::base64(&crate::hash::sha1(t.as_bytes())); format!("{},{}", one(password), one(&password.to_uppercase())) }
/// What the base keeps for a value of `СохраняемоеЗначениеПароля`: a quick hash of 1C goes through the slow one as if it were the password.
fn keep(t: &str) -> R<Option<String>> {
    if t.is_empty() || t == old_pair("") { return Ok(Some(String::new())) }
    if kept_well(t.strip_prefix(QUICK).unwrap_or(t)) { return Ok(Some(t.into())) }
    let half = |h: &str| h.len() == 28 && crate::picture::unbase64(h).is_ok_and(|b| b.len() == 20);
    Ok(match t.split_once(',') { Some((a, b)) if half(a) && half(b) => Some(format!("{QUICK}{}", hash(a)?)), _ => None })
}
const QUICK: &str = "sha1+";
fn verify(password: &str, kept: &str) -> R<bool> {
    if let Some(k) = kept.strip_prefix(QUICK) { return if k.starts_with(QUICK) { Ok(false) } else { verify(old_pair(password).split_once(',').map_or("", |p| p.0), k) } }
    let p: Vec<&str> = kept.split('$').collect();
    let ["pbkdf2-sha256", rounds, salt, want] = p[..] else { return Ok(false) };
    let (Some(salt), Some(want), Ok(rounds)) = (bytes(salt), bytes(want), rounds.parse::<u32>()) else { return Ok(false) };
    let got = pbkdf2(password.as_bytes(), &salt, rounds.max(1))?;
    // every byte is looked at: the time says nothing about the place of a difference
    Ok(want.len() == got.len() && std::hint::black_box(got.iter().zip(&want).fold(0u8, |d, (a, b)| d | (a ^ b))) == 0)
}

fn exists(c: &Db) -> R<bool> {
    let q = if c.is_pg() { "SELECT 1 FROM pg_class WHERE oid = to_regclass(?1)" } else { "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1" };
    Ok(!c.rows(q, &[Sql::Text(if c.is_pg() { format!("\"{TABLE}\"") } else { TABLE.into() })])?.is_empty())
}
/// Bases made before users had languages or other properties get the column when the next user is written.
fn has(c: &Db, name: &str) -> R<bool> {
    let q = if c.is_pg() { "SELECT 1 FROM pg_attribute WHERE attrelid = to_regclass(?1) AND attname = ?2 AND NOT attisdropped" } else { "SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2" };
    Ok(!c.rows(q, &[Sql::Text(if c.is_pg() { format!("\"{TABLE}\"") } else { TABLE.into() }), Sql::Text(name.into())])?.is_empty())
}
fn load(c: &Db, w: &str, p: &[Sql]) -> R<Vec<User>> {
    if !exists(c)? { return Ok(vec![]); }
    let text = |v: &Sql| if let Sql::Text(s) = v { s.clone() } else { String::new() };
    let on = |v: &Sql| matches!(v, Sql::Int(1) | Sql::Bool(true));
    let lang = if has(c, "Язык")? { "\"Язык\"" } else { "''" };
    let more = if has(c, "Прочее")? { "\"Прочее\"" } else { "''" };
    c.rows(&format!("SELECT \"Ид\", \"Имя\", \"ПолноеИмя\", \"Пароль\", \"Роли\", \"Вход\", \"Показывать\", {lang}, {more} FROM \"{TABLE}\" WHERE {w} ORDER BY \"Ключ\""), p)?.iter().map(|r| Ok(User {
        id: if let Sql::Blob(b) = &r[0] { b[..].try_into().map_err(|_| "Неверный идентификатор пользователя")? } else { return Err("Неверный идентификатор пользователя".into()) },
        name: text(&r[1]), full: text(&r[2]), hash: text(&r[3]), roles: text(&r[4]).lines().map(Into::into).collect(), enters: on(&r[5]), shown: on(&r[6]), lang: text(&r[7]), more: crate::user_more::read(&text(&r[8])),
    })).collect()
}
fn key(name: &str) -> Sql { Sql::Text(name.trim().to_lowercase()) }
/// Failed entries: how many in a row for a name, whether there is such a user or not, and when the last one was.
const TRIES: &str = "_Попытки";
/// So many are free; then each next one waits twice as long, up to a minute. After a quarter of an hour of silence the count begins again.
const FREE: i64 = 5;
const FORGET: i64 = 900;
fn pause(n: i64) -> i64 { if n < FREE { 0 } else { (5 << (n - FREE).min(4)).min(60) } }
/// The row of the table that is a rule of the administrator, not a name: keys of names never begin with a space.
const RULE: &str = " правило";
/// `БлокировкаАутентификации`: how many wrong passwords in a row, how many seconds the name is shut then. Zeros: the rule above.
pub(crate) fn rule(c: &Db) -> R<(i64, i64)> {
    if !crate::sessions::exists(c, TRIES)? { return Ok((0, 0)) }
    Ok(match c.rows(&format!("SELECT \"Число\" FROM \"{TRIES}\" WHERE \"Ключ\" = ?1"), &[Sql::Text(RULE.into())])?.first().map(|r| &r[0]) { Some(Sql::Int(n)) => (n / SPLIT, n % SPLIT), _ => (0, 0) })
}
const SPLIT: i64 = 1_000_000_000;
pub(crate) fn set_rule(c: &Db, tries: i64, seconds: i64) -> R<()> {
    if !(0..=1_000_000).contains(&tries) || !(0..SPLIT).contains(&seconds) { return Err("БлокировкаАутентификации: число попыток или длительность вне допустимых границ".into()) }
    table(c)?;
    c.run(&format!("DELETE FROM \"{TRIES}\" WHERE \"Ключ\" = ?1"), &[Sql::Text(RULE.into())])?;
    c.run(&format!("INSERT INTO \"{TRIES}\"(\"Ключ\", \"Число\", \"Когда\") VALUES(?1, ?2, ?3)"), &[Sql::Text(RULE.into()), Sql::Int(tries * SPLIT + seconds), Sql::Int(i64::MAX / 2)]).map(|_| ())
}
/// Seconds that this name still has to wait.
fn waits(c: &Db, name: &str, now: i64) -> R<i64> {
    if !crate::sessions::exists(c, TRIES)? { return Ok(0) }
    let (most, long) = rule(c)?;
    Ok(match c.rows(&format!("SELECT \"Число\", \"Когда\" FROM \"{TRIES}\" WHERE \"Ключ\" = ?1"), &[key(name)])?.first().map(|r| (&r[0], &r[1])) {
        Some((Sql::Int(n), Sql::Int(at))) if most > 0 && long > 0 => if *n >= most { (at + long - now).clamp(0, long) } else { 0 },
        // a clock that was set back does not shut anybody out for long
        Some((Sql::Int(n), Sql::Int(at))) if now - at < FORGET => (at + pause(*n) - now).clamp(0, pause(*n)),
        _ => 0,
    })
}
fn table(c: &Db) -> R<()> {
    let (text, int) = if c.is_pg() { ("text COLLATE \"C\"", "bigint") } else { ("TEXT", "INTEGER") };
    c.batch(&format!("CREATE TABLE IF NOT EXISTS \"{TRIES}\"(\"Ключ\" {text} PRIMARY KEY, \"Число\" {int}, \"Когда\" {int})"))
}
fn failed(c: &Db, name: &str, now: i64) -> R<()> {
    table(c)?;
    c.run(&format!("DELETE FROM \"{TRIES}\" WHERE \"Когда\" <= ?1"), &[Sql::Int(now - rule(c)?.1.max(FORGET))])?;
    c.run(&format!("INSERT INTO \"{TRIES}\"(\"Ключ\", \"Число\", \"Когда\") VALUES(?1, 1, ?2) ON CONFLICT(\"Ключ\") DO UPDATE SET \"Число\" = \"{TRIES}\".\"Число\" + 1, \"Когда\" = excluded.\"Когда\""), &[key(name), Sql::Int(now)]).map(|_| ())
}
fn forgive(c: &Db, name: &str) -> R<()> { if crate::sessions::exists(c, TRIES)? { c.run(&format!("DELETE FROM \"{TRIES}\" WHERE \"Ключ\" = ?1"), &[key(name)])?; } Ok(()) }
/// Who enters with this name and password, or why nobody does.
fn enter(c: &Db, name: &str, password: &str) -> Result<User, Refusal> {
    let now = crate::sessions::clock(c)?;
    match waits(c, name, now)? { 0 => {} n => return Err(Refusal::Wait(n)) }
    // a base that cannot be written now still lets the right one in
    match find(c, name, password)? { Some(u) => { let _ = forgive(c, name); Ok(u) } None => { let _ = failed(c, name, now); Err(Refusal::Wrong) } }
}
fn find(c: &Db, name: &str, password: &str) -> R<Option<User>> {
    let u = load(c, "\"Ключ\" = ?1", &[key(name)])?.pop();
    // the same work for a name that is not there: the time does not tell which names are
    let none = format!("pbkdf2-sha256${ROUNDS}$00$00");
    let kept = u.as_ref().map(|u| u.hash.as_str());
    let good = match kept { Some("") => { verify(password, &none)?; password.is_empty() } k => verify(password, k.unwrap_or(&none))? };
    Ok(u.filter(|u| good && u.enters))
}

/// Names a window may offer before anybody has entered; those who are not shown must be typed. `None`: a base without users, or one that is not made yet.
pub fn offered(base: &str) -> R<Option<Vec<String>>> {
    let base = &*crate::keep::place(base);
    if !base.contains("://") && !std::path::Path::new(base).exists() { return Ok(None); }
    let all = load(&Db::open(base)?, "1=1", &[])?;
    Ok((!all.is_empty()).then(|| all.into_iter().filter(|u| u.shown && u.enters).map(|u| u.name).collect()))
}
/// Lets a user in who has no password; `None`: he has one, or there is no such user. A wrong try is not counted: nobody has typed anything.
pub fn check_open(base: &str, name: &str) -> R<Option<Pass>> {
    let place = crate::keep::place(base);
    let has_no_password = by_name(&Db::open(&place)?, name)?.is_some_and(|user| user.hash.is_empty() && user.enters);
    if has_no_password { check(base, name, "") } else { Ok(None) }
}
/// Looks at a name and a password before the base is opened, for a thread beside a window: it takes time on purpose. `None`: one of the two is wrong, nobody says which.
pub fn check(base: &str, name: &str, password: &str) -> R<Option<Pass>> { let base = &*crate::keep::place(base); let j = crate::journal::Journal::beside(base); match enter(&Db::open(base)?, name, password) { Ok(u) => { crate::journal::entry(&j, name, Some(u.id)); Ok(Some(Pass(Some(u.id)))) } Err(Refusal::Wrong) => { crate::journal::entry(&j, name, None); Ok(None) } Err(x) => Err(x.into()) } }

/// For a server that asks for the name and the password with every request. The text is the mark of the password the user has now, see `still`.
pub(crate) fn admit(c: &Db, j: &std::sync::Arc<crate::journal::Journal>, who: Option<(&str, &str)>) -> Result<(Pass, String), Refusal> {
    if load(c, "1=1", &[])?.is_empty() { return Ok((Pass(None), String::new())) }
    let (name, password) = who.filter(|w| !w.0.trim().is_empty()).ok_or(Refusal::Nameless)?;
    let r = enter(c, name, password);
    if !matches!(r, Err(Refusal::Wait(_))) { crate::journal::entry(j, name, r.as_ref().ok().map(|u| u.id)) }
    r.map(|u| (Pass(Some(u.id)), u.hash))
}
/// The one user a right token speaks for: `АутентификацияТокеномДоступа` is on, and this property of his is the value. Two such users are none.
pub(crate) fn of_token(c: &Db, property: &str, value: &str) -> R<Option<(Pass, String)>> {
    if value.trim().is_empty() { return Ok(None) }
    let v = value.trim().to_lowercase();
    let mut all = if property == "name" { load(c, "\"Ключ\" = ?1", &[key(&v)])? } else { load(c, "1=1", &[])? };
    let n = match property { "email" => "адресэлектроннойпочты", _ => "пользовательос" };
    all.retain(|u| property == "name" || u.more.iter().any(|m| m.0 == n && m.1.trim().to_lowercase() == v));
    Ok(if let [u] = &all[..] { u.by_token().then(|| (Pass(Some(u.id)), u.name.clone())) } else { None })
}
pub(crate) fn by_id(c: &Db, id: &[u8; 16]) -> R<Option<User>> { Ok(load(c, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.pop()) }
pub(crate) fn by_name(c: &Db, name: &str) -> R<Option<User>> { Ok(load(c, "\"Ключ\" = ?1", &[key(name)])?.pop()) }
/// The user whose rights guests of an open HTTP service have; nobody asks for his password.
pub(crate) fn for_guests(c: &Db, name: &str) -> R<Option<Pass>> { Ok(by_name(c, name)?.filter(|user| user.enters).map(|user| Pass(Some(user.id)))) }
/// The one user with this address of mail; two such users are none.
pub(crate) fn by_mail(c: &Db, mail: &str) -> R<Option<User>> { let mut all = load(c, "1=1", &[])?; all.retain(|u| u.has_mail(mail)); Ok(if all.len() == 1 { all.pop() } else { None }) }
/// A wrong token counts as a wrong password does, but for the address it has come from: names in it are only words of a stranger, and nobody else may be shut out by them.
pub(crate) fn wrong_token(c: &Db, from: &str) -> Refusal {
    let name = format!("\u{1}токен {from}");
    match crate::sessions::clock(c).and_then(|now| Ok((now, waits(c, &name, now)?))) { Ok((now, 0)) => { let _ = failed(c, &name, now); Refusal::Wrong } Ok((_, n)) => Refusal::Wait(n), Err(x) => Refusal::Other(x) }
}
/// Whether nothing has changed since: the user is there, may enter and has the same password.
pub(crate) fn still(c: &Db, p: &Pass, mark: &str) -> R<bool> { Ok(match p.0 { None => false, Some(id) => load(c, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.first().is_some_and(|u| u.enters && u.hash == mark) }) }

impl Interp {
    /// Says for whom a base is open. A base without users is open for everyone.
    pub(crate) fn sign_in(&self, who: Login) -> Result<(), Refusal> {
        if !matches!(who, Login::Pass(_)) { self.door()? }
        self.modes.reuse.clear(true);
        let some = !load(&self.db, "1=1", &[])?.is_empty();
        let (name, password) = match who {
            Login::Pass(Pass(None)) => return if some { Err(Refusal::Nameless) } else { Ok(()) },
            Login::Pass(Pass(Some(id))) => { let u = load(&self.db, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.pop().filter(|u| u.by_provider() || u.by_token()).ok_or(Refusal::Wrong)?; return Ok(self.work_as(Rc::new(u))?); }
            Login::Provider(p) => { if !some { return Ok(()) } let u = crate::provider::admit(&self.db, &self.journal.journal, &p)?; return Ok(self.work_as(Rc::new(u))?); }
            Login::Name { name, password } => (name, password),
            Login::Env => (std::env::var("REGISTR_USER").unwrap_or_default(), crate::host::secret("REGISTR_PASSWORD")?.unwrap_or_default()),
        };
        if !some { return Ok(()); }
        if name.trim().is_empty() { return Err(Refusal::Nameless); }
        let r = enter(&self.db, &name, &password);
        if !matches!(r, Err(Refusal::Wait(_))) { crate::journal::entry(&self.journal.journal, &name, r.as_ref().ok().map(|u| u.id)) }
        Ok(self.work_as(Rc::new(r?))?)
    }
    /// Names to choose from before anybody has entered: the users who may enter and are not hidden from the list.
    pub(crate) fn users_shown(&self) -> R<Vec<String>> {
        Ok(load(&self.db, "1=1", &[])?.into_iter().filter(|u| u.enters && u.shown).map(|u| u.name).collect())
    }
    /// For a scheduled job: the user it is written to work for. Only an administrator names him.
    pub(crate) fn pass_of(&self, name: &str) -> R<Pass> {
        self.administers().then_some(()).ok_or(format!("{DENIED} Администрирование"))?;
        load(&self.db, "\"Ключ\" = ?1", &[key(name)])?.pop().map(|u| Pass(Some(u.id))).ok_or(t!("Пользователь «{name}» не найден", name))
    }
    /// Lets the same user open the base once more.
    pub fn pass(&self) -> Pass { Pass(self.access.user.borrow().as_ref().map(|u| u.id)) }
    /// The name of the user who works, empty in a base without users.
    pub fn user_name(&self) -> String { self.access.user.borrow().as_ref().map(|u| u.name.clone()).unwrap_or_default() }
    /// The code of the language of this session: the one of its user, else that of the window when the configuration has it, else the main one of the configuration.
    pub fn lang(&self) -> String {
        let of_user = self.user_lang();
        if !of_user.is_empty() { return of_user }
        let of_window = self.tongue.borrow();
        if of_window.is_empty() { self.cfg.lang.clone() } else { of_window.clone() }
    }
    /// The code of the language written to the user who works, empty: none.
    pub fn user_lang(&self) -> String { self.access.user.borrow().as_ref().map(|u| u.lang.clone()).unwrap_or_default() }
    /// The roles of the user who works, by their names in the configuration.
    pub fn user_roles(&self) -> Vec<String> { self.access.user.borrow().as_ref().map(|u| u.roles.clone()).unwrap_or_default() }

    /// All the users; only an administrator sees them.
    pub fn users(&self) -> Res<Vec<User>> { self.admin()?; Ok(load(&self.db, "1=1", &[])?) }
    /// Adds a user. The first one must have a role with «Администрирование».
    pub fn add_user(&self, name: &str, password: &str, roles: &[&str]) -> Res<()> {
        self.admin()?;
        let roles = roles.iter().map(|r| self.role_name(r).ok_or_else(|| Exc::from(t!("Роль «{r}» не найдена", r)))).collect::<Res<Vec<_>>>()?;
        if !password.is_empty() { self.password_fits(name, password)? }
        let hash = if password.is_empty() { String::new() } else { hash(password)? };
        self.user_write(&UserObj { rec: RefCell::new(User { id: new_id(), name: name.into(), full: name.into(), hash, roles, enters: true, shown: true, lang: String::new(), more: vec![] }), is_new: Cell::new(true) })
    }
    /// Keeps what a window has asked about a user; `id` empty: a new one. `password`: `None` leaves the old one.
    #[allow(clippy::too_many_arguments)]
    pub fn save_user(&self, id: Option<[u8; 16]>, name: &str, full: &str, password: Option<&str>, roles: &[String], enters: bool, shown: bool) -> Res<[u8; 16]> { self.save_user_in(id, name, full, password, roles, enters, shown, None) }
    /// The same with the code of his language: `None` leaves the one he has, an empty one is that of the configuration.
    #[allow(clippy::too_many_arguments)]
    pub fn save_user_in(&self, id: Option<[u8; 16]>, name: &str, full: &str, password: Option<&str>, roles: &[String], enters: bool, shown: bool, lang: Option<&str>) -> Res<[u8; 16]> {
        self.admin()?;
        let old = match id { Some(id) => Some(load(&self.db, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.pop().ok_or(t!("Пользователь удалён"))?), None => None };
        let lang = match lang { Some(l) if l.is_empty() || crate::metadata::language(&self.cfg.root, l).is_some() => l.to_string(), Some(l) => return Err(t!("В конфигурации нет языка «{l}»", l).into()), None => old.as_ref().map(|u| u.lang.clone()).unwrap_or_default() };
        let more = old.as_ref().map(|u| u.more.clone()).unwrap_or_default();
        let hash = match password { Some("") => String::new(), Some(p) => { self.password_fits(name, p)?; hash(p)? }, None => old.map(|u| u.hash).unwrap_or_default() };
        let roles = roles.iter().map(|r| self.role_name(r).ok_or_else(|| Exc::from(t!("Роль «{r}» не найдена", r)))).collect::<Res<Vec<_>>>()?;
        let new = id.is_none();
        let id = id.unwrap_or_else(new_id);
        self.user_write(&UserObj { rec: RefCell::new(User { id, name: name.into(), full: full.into(), hash, roles, enters, shown, lang, more }), is_new: Cell::new(new) })?;
        // the first user of a base is the one who has made him
        if self.access.user.borrow().is_none() { if let Some(u) = load(&self.db, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.pop() { self.work_as(Rc::new(u))? } }
        Ok(id)
    }
    pub fn delete_user(&self, id: [u8; 16]) -> Res<()> {
        self.admin()?;
        if self.access.user.borrow().as_ref().is_some_and(|u| u.id == id) { return Err(t!("Под этим пользователем вы работаете сейчас").into()) }
        let name = load(&self.db, "\"Ид\" = ?1", &[Sql::Blob(id.to_vec())])?.pop().map(|u| u.name).unwrap_or_default();
        self.atomic(|| { self.db.lock(TABLE)?; self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ид\" = ?1"), &[Sql::Blob(id.to_vec())])?; crate::settings::forget(&self.db, &id)?; self.master() })?;
        self.journal_note("_$User$_.Delete", name, String::new());
        Ok(())
    }
    pub fn is_admin(&self) -> bool { self.administers() }

    fn user_value(&self, u: User) -> Value { Value::obj(Obj::User(Box::new(UserObj { rec: RefCell::new(u), is_new: Cell::new(false) }))) }
    fn is_me(&self, u: &User) -> bool { self.access.user.borrow().as_ref().is_some_and(|m| m.id == u.id) }
    pub(crate) fn admin(&self) -> Res<()> { if self.administers() { Ok(()) } else { Err(format!("{DENIED} Администрирование").into()) } }
    fn user_write(&self, u: &UserObj) -> Res<()> {
        self.admin()?;
        let r = u.rec.borrow().clone();
        if r.name.trim().is_empty() { return Err(t!("Не задано имя пользователя").into()); }
        self.atomic(|| {
            let c = &self.db;
            c.lock(TABLE)?;
            if !exists(c)? {
                let (blob, text, yes) = if c.is_pg() { ("bytea", "text COLLATE \"C\"", "boolean") } else { ("BLOB", "TEXT", "INTEGER") };
                c.batch(&format!("CREATE TABLE \"{TABLE}\"(\"Ид\" {blob} PRIMARY KEY, \"Имя\" {text}, \"Ключ\" {text} UNIQUE, \"ПолноеИмя\" {text}, \"Пароль\" {text}, \"Роли\" {text}, \"Вход\" {yes}, \"Показывать\" {yes})"))?;
            }
            for n in ["Язык", "Прочее"] { if !has(c, n)? { c.batch(&format!("ALTER TABLE \"{TABLE}\" ADD COLUMN \"{n}\" {}", if c.is_pg() { "text COLLATE \"C\"" } else { "TEXT" }))?; } }
            let id = Sql::Blob(r.id.to_vec());
            if load(c, "\"Ключ\" = ?1", &[key(&r.name)])?.iter().any(|x| x.id != r.id) { return Err(t!("Пользователь «{name}» уже есть", name = r.name.trim()).into()); }
            if !u.is_new.get() && load(c, "\"Ид\" = ?1", std::slice::from_ref(&id))?.is_empty() { return Err(t!("Пользователь удалён").into()); }
            c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ид\" = ?1"), std::slice::from_ref(&id))?;
            c.run(&format!("INSERT INTO \"{TABLE}\"(\"Ид\", \"Имя\", \"Ключ\", \"ПолноеИмя\", \"Пароль\", \"Роли\", \"Вход\", \"Показывать\", \"Язык\", \"Прочее\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
                &[id, Sql::Text(r.name.trim().into()), key(&r.name), Sql::Text(r.full.clone()), Sql::Text(r.hash.clone()), Sql::Text(r.roles.join("\n")), Sql::Bool(r.enters), Sql::Bool(r.shown), Sql::Text(r.lang.clone()), Sql::Text(crate::user_more::write(&r.more))])?;
            // an administrator who gives a new password opens the door at once
            forgive(c, &r.name)?;
            crate::settings::meet(c, &r.name, &r.id)?;
            self.master()
        })?;
        self.journal_note(if u.is_new.get() { "_$User$_.New" } else { "_$User$_.Update" }, r.name.trim().into(), r.roles.join(", "));
        u.is_new.set(false);
        Ok(())
    }
    /// Somebody must be able to change the users; nobody at all means that there are no users again.
    fn master(&self) -> Res<()> {
        let all = load(&self.db, "1=1", &[])?;
        for u in &all { for r in u.roles.iter().filter(|_| u.enters).filter_map(|r| self.role_name(r)) { if self.role(&r)?.administers() { return Ok(()); } } }
        if all.is_empty() { Ok(()) } else { Err(t!("Должен остаться хотя бы один пользователь с правом «Администрирование»").into()) }
    }
    /// Methods of `ПользователиИнформационнойБазы`, of a user and of his `Роли`. `None`: there is no such method.
    pub(crate) fn users_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let need = || a.first().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let find = |w: &str, k: Sql| -> Res { let u = load(&self.db, w, &[k])?.pop(); if !u.as_ref().is_some_and(|u| self.is_me(u)) { self.admin()?; } Ok(u.map_or(Value::Undefined, |u| self.user_value(u))) };
        Ok(Some(match (&**o, low) {
            (Obj::Users, "создатьпользователя" | "createuser") => { Value::obj(Obj::User(Box::new(UserObj { rec: RefCell::new(User { id: new_id(), name: String::new(), full: String::new(), hash: String::new(), roles: vec![], enters: true, shown: true, lang: String::new(), more: vec![] }), is_new: Cell::new(true) }))) }
            (Obj::Users, "найтипоимени" | "findbyname") => find("\"Ключ\" = ?1", key(&self.text(need()?)?))?,
            (Obj::Users, "найтипоуникальномуидентификатору" | "findbyuuid") => match need()? { Value::Sys(t, x) if &**t == "УникальныйИдентификатор" => find("\"Ид\" = ?1", Sql::Blob(crate::meta::uuid(x).ok_or("Нужен УникальныйИдентификатор")?.to_vec()))?, _ => return Err("Нужен УникальныйИдентификатор".into()) },
            (Obj::Users, "текущийпользователь" | "currentuser") => { let u = self.access.user.borrow().clone(); self.user_value(u.map_or(User { id: [0; 16], name: String::new(), full: String::new(), hash: String::new(), roles: vec![], enters: false, shown: false, lang: String::new(), more: vec![] }, |u| (*u).clone())) }
            (Obj::Users, "получитьпользователей" | "getusers") => { self.admin()?; Value::obj(Obj::Array(RefCell::new(load(&self.db, "1=1", &[])?.into_iter().map(|u| self.user_value(u)).collect()))) }
            (Obj::User(u), "записать" | "write") => { self.user_write(u)?; Value::Undefined }
            (Obj::User(u), "удалить" | "delete") => {
                self.admin()?;
                let id = Sql::Blob(u.rec.borrow().id.to_vec());
                self.atomic(|| { self.db.lock(TABLE)?; if exists(&self.db)? { self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ид\" = ?1"), std::slice::from_ref(&id))?; crate::settings::forget(&self.db, &u.rec.borrow().id)?; } self.master() })?;
                self.journal_note("_$User$_.Delete", u.rec.borrow().name.clone(), String::new());
                u.is_new.set(true);
                Value::Undefined
            }
            (Obj::UserRoles(u), low) => {
                let Obj::User(u) = &**u else { return Ok(None) };
                let named = || -> Res<String> { let n = match need()? { Value::Sys(k, p) if &**k == crate::metadata::META => p.strip_prefix("Роль.").ok_or("Нужна роль")?.to_string(), v => self.text(v)? }; self.role_name(&n).ok_or_else(|| format!("Роль «{n}» не найдена").into()) };
                match low {
                    "добавить" | "add" => { let n = named()?; let r = &mut u.rec.borrow_mut().roles; if !r.contains(&n) { r.push(n) } Value::Undefined }
                    "удалить" | "delete" => { let n = named()?; u.rec.borrow_mut().roles.retain(|r| *r != n); Value::Undefined }
                    "содержит" | "contains" => { let n = named()?; Value::Bool(u.rec.borrow().roles.contains(&n)) }
                    "количество" | "count" => Value::int(u.rec.borrow().roles.len() as i64),
                    "очистить" | "clear" => { u.rec.borrow_mut().roles.clear(); Value::Undefined }
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn user_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> {
        let Obj::User(u) = &**o else { return None };
        let r = u.rec.borrow();
        Some(match low {
            "имя" | "name" => Value::str(&r.name), "полноеимя" | "fullname" => Value::str(&r.full), "уникальныйидентификатор" | "uuid" => value::uuid(&r.id),
            "парольустановлен" | "passwordisset" => Value::Bool(!r.hash.is_empty()), "аутентификациястандартная" | "standardauthentication" => Value::Bool(r.enters), "показыватьвспискевыбора" | "showinlist" => Value::Bool(r.shown),
            "роли" | "roles" => Value::obj(Obj::UserRoles(o.clone())),
            "язык" | "language" => crate::metadata::language(&self.cfg.root, &r.lang).map_or(Value::Undefined, |n| crate::metadata::value(&format!("Язык.{n}"))),
            // a password goes in and never out
            "пароль" | "password" => Value::str(""),
            // an administrator may carry a password to another base without knowing it
            "сохраняемоезначениепароля" | "storedpasswordvalue" => Value::str(if self.administers() { &r.hash } else { "" }),
            "защитаотопасныхдействий" | "unsafeoperationprotection" => return self.create("описаниезащитыотопасныхдействий", &[]).ok(),
            _ => return crate::user_more::get(&r.more, low),
        })
    }
    pub(crate) fn user_set(&self, u: &UserObj, low: &str, v: &Value) -> Res<()> {
        let mut r = u.rec.borrow_mut();
        match low {
            "имя" | "name" => r.name = self.text(v)?, "полноеимя" | "fullname" => r.full = self.text(v)?,
            "пароль" | "password" => { let t = self.text(v)?; if !t.is_empty() { self.password_fits(&r.name, &t)? } r.hash = if t.is_empty() { String::new() } else { hash(&t)? } }
            "аутентификациястандартная" | "standardauthentication" => r.enters = truth(v)?, "показыватьвспискевыбора" | "showinlist" => r.shown = truth(v)?,
            "язык" | "language" => r.lang = match v { Value::Undefined => String::new(), Value::Sys(k, p) if &**k == crate::metadata::META && p.starts_with("Язык.") => self.text(&self.get(v, "кодязыка")?)?, _ => return Err("Нужен язык из Метаданные.Языки или Неопределено".into()) },
            "сохраняемоезначениепароля" | "storedpasswordvalue" => { r.hash = keep(&self.text(v)?)?.ok_or("Неверное сохраняемое значение пароля")? }
            "защитаотопасныхдействий" | "unsafeoperationprotection" => {}
            _ => return crate::user_more::set(self, &mut r.more, low, v).unwrap_or_else(|| Err("Поле объекта недоступно для записи".into())),
        }
        Ok(())
    }
    /// All that is kept about a user in one line, for comparing him before and after a change; it cannot be read back.
    pub(crate) fn user_line(&self, u: &UserObj) -> String {
        let r = u.rec.borrow();
        let kept = if self.administers() { &r.hash[..] } else { "" };
        [value::hex(&r.id), r.name.clone(), r.full.clone(), kept.into(), r.enters.to_string(), r.shown.to_string(), r.lang.clone(), crate::user_more::write(&r.more)].into_iter().chain(r.roles.iter().cloned()).map(|t| format!(",\"{}\"", t.replace('"', "\"\""))).collect()
    }
    pub(crate) fn nth_role(&self, u: &Rc<Obj>, i: usize) -> Option<Value> { let Obj::User(u) = &**u else { return None }; let r = u.rec.borrow(); r.roles.get(i).map(|r| crate::metadata::value(&format!("Роль.{r}"))) }
}

#[test]
fn vectors_of_pbkdf2() {
    // RFC 7914, section 11, and the well-known ones for "password" and "salt"
    let v = |p: &str, s: &str, n: u32| value::hex(&pbkdf2(p.as_bytes(), s.as_bytes(), n).unwrap());
    assert_eq!(v("passwd", "salt", 1), "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc");
    assert_eq!(v("password", "salt", 1), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
    assert_eq!(v("password", "salt", 2), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
    assert_eq!(v("password", "salt", 4096), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
    assert_eq!(v("passwordPASSWORDpassword", "saltSALTsaltSALTsaltSALTsaltSALTsalt", 4096), "348c89dbcbd32b2f32d814b8116e84cf2b17347ebc1800181c4e2a1fb8dd53e1");
}
#[test]
fn a_password_is_kept_as_a_hash() {
    let (a, b) = (hash("секрет").unwrap(), hash("секрет").unwrap());
    assert!(a != b && !a.contains("секрет") && a.starts_with("pbkdf2-sha256$600000$"));
    assert!(verify("секрет", &a).unwrap() && !verify("Секрет", &a).unwrap() && !verify("", &a).unwrap() && !verify("x", "").unwrap() && !verify("x", "мусор$1$2$3").unwrap());
}

#[cfg(test)]
mod tests_of_entry {
    use super::*;
    #[test]
    fn a_name_waits_after_wrong_passwords() {
        let c = Db::open(":memory:").unwrap();
        let t = 1_000_000;
        assert_eq!(waits(&c, "Лола", t).unwrap(), 0);
        for _ in 0..4 { failed(&c, "Лола", t).unwrap() }
        assert_eq!(waits(&c, "Лола", t).unwrap(), 0);
        failed(&c, " лола ", t).unwrap();
        // in any case of letters; others do not wait
        assert_eq!((waits(&c, "ЛОЛА", t).unwrap(), waits(&c, "Лола", t + 3).unwrap(), waits(&c, "Лола", t + 5).unwrap(), waits(&c, "Директор", t).unwrap()), (5, 2, 0, 0));
        for n in [10, 20, 40, 60, 60] { failed(&c, "Лола", t).unwrap(); assert_eq!(waits(&c, "Лола", t).unwrap(), n) }
        // a clock set back
        assert_eq!(waits(&c, "Лола", t - 100_000).unwrap(), 60);
        // the right password waits, too
        assert_eq!(Refusal::Wait(7).to_string(), "Слишком много неверных попыток. Повторите через 7 с");
        failed(&c, "Лола", crate::sessions::clock(&c).unwrap()).unwrap();
        for _ in 0..5 { failed(&c, "Лола", crate::sessions::clock(&c).unwrap()).unwrap() }
        assert!(matches!(enter(&c, "Лола", ""), Err(Refusal::Wait(_))));
        // silence or an administrator ends it
        forgive(&c, "Лола").unwrap();
        assert!(matches!(enter(&c, "Лола", ""), Err(Refusal::Wrong)));
        failed(&c, "Кто", t).unwrap();
        assert_eq!(waits(&c, "Кто", t + FORGET).unwrap(), 0);
    }
}
