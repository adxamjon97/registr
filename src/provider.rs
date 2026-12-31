//! Entry to a base by the account of an organisation: OpenID Connect, a code with PKCE through the browser of the system (`oauth.rs` goes that way, `jwt.rs` checks the token).
//! An administrator names one provider and binds his accounts to users: the issuer and `sub`, which never changes. Only when he has allowed it does a first entry find the user by a
//! confirmed address of mail, and then the account is bound, too. Nobody is made here: a person without a user is refused.
//! A window: `offer` says whether to show the button, `Signing::start` works in its thread, `Step::Browser` is the address to open, `Step::Done` brings a `Proof` for `Login::Provider`.
use crate::db::{Db, Sql};
use crate::interp::Interp;
use crate::journal::{entry_by, Journal};
use crate::jwt::{J, R, SKEW};
use crate::settings::{note, put_note};
use crate::users::{by_id, by_mail, by_name, Refusal, User};
use rust_decimal::prelude::ToPrimitive;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const NOTE: &str = "ПровайдерВхода";
/// Accounts lie in the table of settings under their users, so they go when a user goes: `Объект` is the issuer, `Ключ` is `sub`.
const TABLE: &str = "_Настройки";
const KIND: &str = "Провайдер";
/// How long a proof is good: from the browser to the open base.
const LIFE: Duration = Duration::from_secs(300);
/// A token made longer ago is not of this entry. Some providers write a time five minutes back.
const AGE: i64 = 600;

/// What an administrator has said about the provider. The secret of the client is not here: only whether there is one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Provider { /** Compared exactly with what the provider calls himself. */ pub issuer: String, pub client: String, /** For the button, may be empty. */ pub name: String, /** A first entry may find the user by a confirmed address of mail. */ pub mail: bool, pub secret: bool }
fn read(c: &Db) -> R<Option<(Provider, String)>> {
    let Some(t) = note(c, NOTE)?.filter(|t| !t.is_empty()) else { return Ok(None) };
    let j = J::read(&t)?;
    let s = |n: &str| j.str(n).unwrap_or("").to_string();
    Ok(Some((Provider { issuer: s("iss"), client: s("id"), name: s("name"), mail: j.get("mail") == Some(&J::Bool(true)), secret: !s("secret").is_empty() }, s("secret"))))
}
/// A base that is there already: a wrong path must not make a new one.
fn there(base: &str) -> R<Option<Db>> { let base = &*crate::keep::place(base); if !base.contains("://") && !std::path::Path::new(base).exists() { return Ok(None) } Db::open(base).map(Some) }
/// Before anybody has entered: whether there is a provider here, and how the button calls him.
pub fn offer(base: &str) -> R<Option<String>> { let Some(c) = there(base)? else { return Ok(None) }; if !crate::sessions::exists(&c, TABLE)? { return Ok(None) } Ok(read(&c)?.map(|p| p.0.name)) }

/// A person whom the provider has just named, with everything in the token checked. Nothing else makes it, it holds no token, and it opens only a base with the same provider, for a few minutes.
#[derive(Clone)]
pub struct Proof { iss: String, client: String, sub: String, /** Only a confirmed one. */ mail: Option<String>, at: Instant }
impl std::fmt::Debug for Proof { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Proof({})", self.iss) } }
/// OpenID Connect Core: no more than 255 ASCII letters.
fn subject(t: &str) -> R<&str> { if t.is_empty() || t.len() > 255 || !t.bytes().all(|b| (b' '..=b'~').contains(&b)) || t.trim() != t { Err("идентификатор у провайдера (sub): от 1 до 255 знаков ASCII".into()) } else { Ok(t) } }
fn proof(p: &Provider, j: &J, now: i64) -> R<Proof> {
    let made = match j.get("iat") { Some(J::Num(n)) => n.floor().to_i64(), _ => None }.ok_or("в токене идентификации нет времени создания (iat)")?;
    if made > now + SKEW || made < now - AGE { return Err("токен идентификации создан в другое время (iat)".into()) }
    Ok(Proof { iss: p.issuer.clone(), client: p.client.clone(), sub: subject(j.str("sub").unwrap_or(""))?.into(), mail: j.str("email").filter(|m| m.contains('@') && j.get("email_verified") == Some(&J::Bool(true))).map(|m| m.trim().into()), at: Instant::now() })
}

/// What a window does next.
#[derive(Debug)]
pub enum Step { Busy, /** Comes once: the address to open in the browser of the system. */ Browser(String), /** The end: the proof, or why there is none, in words for a person. */ Done(Result<Proof, String>) }
/// An entry under way in a thread of its own. Who drops it, cancels it.
pub struct Signing { news: Receiver<Step>, stop: Arc<AtomicBool> }
impl Drop for Signing { fn drop(&mut self) { self.stop.store(true, SeqCst) } }
impl Signing {
    /// `ready` is called from the thread when `step` has something new: a window draws itself again.
    pub fn start(base: &str, ready: impl Fn() + Send + 'static) -> R<Signing> {
        let ((tx, news), stop, base) = (channel(), Arc::new(AtomicBool::new(false)), base.to_string());
        let ended = stop.clone();
        std::thread::Builder::new().name("provider".into()).spawn(move || {
            let say = |s: Step| { let _ = tx.send(s); ready() };
            say(Step::Done(go(&base, &ended, &|url| say(Step::Browser(url)))))
        }).map_err(|x| x.to_string())?;
        Ok(Signing { news, stop })
    }
    pub fn cancel(&self) { self.stop.store(true, SeqCst) }
    pub fn step(&self) -> Step {
        // what comes after it is of no use any more, be it a proof
        if self.stop.load(SeqCst) { return Step::Done(Err(t!("Вход отменён").into())) }
        match self.news.try_recv() { Ok(s) => s, Err(TryRecvError::Empty) => Step::Busy, Err(TryRecvError::Disconnected) => Step::Done(Err("вход прерван".into())) }
    }
}
fn go(base: &str, stop: &AtomicBool, open: &dyn Fn(String)) -> R<Proof> {
    let none = || t!("Вход через учётную запись организации не настроен").to_string();
    // the base is not kept busy while a person is in the browser
    let (p, secret) = { let c = there(base)?.ok_or_else(none)?; if !crate::sessions::exists(&c, TABLE)? { return Err(none()) } read(&c)?.ok_or_else(none)? };
    let r = crate::oauth::person(&p.issuer, &p.client, &secret, stop, open).and_then(|j| proof(&p, &j, crate::jwt::now())).map_err(|x| x.replace("КлиентOAuth: ", ""));
    if let Err(x) = &r { if !stop.load(SeqCst) { entry_by(&Journal::beside(&crate::keep::place(base)), "", None, format!("Провайдер {}: {x}", p.issuer)) } }
    r
}

fn text(s: &str) -> Sql { Sql::Text(s.into()) }
/// Users who have this account. There may be only one; more are a base somebody has spoilt.
fn owners(c: &Db, iss: &str, sub: &str) -> R<Vec<String>> { Ok(c.rows(&format!("SELECT \"Кто\" FROM \"{TABLE}\" WHERE \"Вид\" = ?1 AND \"Объект\" = ?2 AND \"Ключ\" = ?3"), &[text(KIND), text(iss), text(sub)])?.into_iter().filter_map(|mut r| if let Some(Sql::Text(t)) = r.pop() { Some(t) } else { None }).collect()) }
fn account(c: &Db, iss: &str, id: &[u8; 16]) -> R<Option<String>> { Ok(c.rows(&format!("SELECT \"Ключ\" FROM \"{TABLE}\" WHERE \"Вид\" = ?1 AND \"Объект\" = ?2 AND \"Кто\" = ?3"), &[text(KIND), text(iss), Sql::Text(crate::value::hex(id))])?.pop().and_then(|mut r| if let Some(Sql::Text(t)) = r.pop() { Some(t) } else { None })) }
fn tie(c: &Db, iss: &str, sub: &str, id: &[u8; 16]) -> R<()> { c.run(&format!("INSERT INTO \"{TABLE}\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES(?1, ?2, ?3, ?4, '', ?5, ?5)"), &[text(KIND), Sql::Text(crate::value::hex(id)), text(iss), text(sub), Sql::Blob(vec![])]).map(|_| ()) }
fn untie(c: &Db, iss: &str, id: &[u8; 16]) -> R<()> { c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Вид\" = ?1 AND \"Объект\" = ?2 AND \"Кто\" = ?3"), &[text(KIND), text(iss), Sql::Text(crate::value::hex(id))]).map(|_| ()) }
/// The user of a proof, and whether he was found by his mail just now; `Err`: words for the journal.
fn whom(c: &Db, p: &Proof, mail: bool) -> R<Result<(User, bool), &'static str>> {
    const SHUT: &str = "пользователю запрещён вход";
    let bound = |o: &[String]| -> R<Result<(User, bool), &'static str>> { let [id] = o else { return Ok(Err("связана с несколькими пользователями")) }; let id = (0..16).map(|k| id.get(2 * k..2 * k + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect::<Option<Vec<u8>>>().and_then(|v| v.try_into().ok()); Ok(match id.map_or(Ok(None), |id| by_id(c, &id))? { Some(u) if u.by_provider() => Ok((u, false)), Some(_) => Err(SHUT), None => Err("пользователя нет") }) };
    let o = owners(c, &p.iss, &p.sub)?;
    if !o.is_empty() { return bound(&o) }
    let Some(m) = p.mail.as_deref().filter(|_| mail) else { return Ok(Err("не связана с пользователем")) };
    c.atomic(|| {
        c.lock(KIND)?;
        // another entry may have been first
        let o = owners(c, &p.iss, &p.sub)?;
        if !o.is_empty() { return bound(&o) }
        let Some(u) = by_mail(c, m)? else { return Ok(Err("не связана с пользователем, по адресу почты он не найден")) };
        if !u.by_provider() { return Ok(Err(SHUT)) }
        // an address may pass to another person, the account does not
        if account(c, &p.iss, &u.id)?.is_some() { return Ok(Err("у пользователя с этим адресом почты другая учётная запись")) }
        tie(c, &p.iss, &p.sub, &u.id)?;
        Ok(Ok((u, true)))
    })
}
/// Whom a proof lets in. The settings are read anew: they may have changed, or the proof is from another base.
pub(crate) fn admit(c: &Db, j: &Arc<Journal>, p: &Proof) -> Result<User, Refusal> {
    let mail = match read(c)? { Some((s, _)) if s.issuer == p.iss && s.client == p.client && p.at.elapsed() < LIFE => s.mail, _ => { entry_by(j, "", None, format!("Провайдер {}: вход устарел или провайдер другой", p.iss)); return Err(Refusal::Other(t!("Вход через учётную запись организации устарел. Войдите ещё раз").into())) } };
    match whom(c, p, mail)? {
        Ok((u, new)) => { entry_by(j, &u.name, Some(u.id), format!("Провайдер {}, учётная запись «{}»{}", p.iss, p.sub, if new { ", связана по адресу почты" } else { "" })); Ok(u) }
        Err(x) => { entry_by(j, "", None, format!("Провайдер {}: учётная запись «{}»: {x}", p.iss, p.sub)); Err(Refusal::Other(t!("Учётная запись организации не связана с пользователем базы, которому разрешён вход. Обратитесь к администратору").into())) }
    }
}

impl Interp {
    fn provider_master(&self) -> R<()> { self.admin().map_err(|x| x.to_string())?; if self.safe() { Err(crate::allow::UNSAFE.into()) } else { Ok(()) } }
    /// The provider of this base; `None`: there is none, entry is by passwords only.
    pub fn provider(&self) -> R<Option<Provider>> { Ok(read(&self.db)?.map(|p| p.0)) }
    /// Names the provider; `None` turns him off, accounts of users stay for his return. `secret`: `None` keeps the old one when the client is the same; `Provider::secret` is not looked at.
    pub fn set_provider(&self, p: Option<&Provider>, secret: Option<&str>) -> R<()> {
        self.provider_master()?;
        let t = match p {
            None => String::new(),
            Some(p) => {
                crate::http_client::address(&p.issuer)?;
                if p.issuer.contains('?') || p.client.trim().is_empty() || [&p.client, &p.name].iter().any(|t| t.len() > 500 || t.contains(char::is_control)) { return Err("Провайдер: нужны адрес эмитента и идентификатор клиента".into()) }
                let secret = match secret { Some(s) => s.to_string(), None => read(&self.db)?.filter(|o| o.0.issuer == p.issuer && o.0.client == p.client).map(|o| o.1).unwrap_or_default() };
                J::Map([("iss", &p.issuer), ("id", &p.client), ("name", &p.name), ("secret", &secret)].into_iter().map(|(n, v)| (n.to_string(), J::Str(v.clone()))).chain([("mail".to_string(), J::Bool(p.mail))]).collect()).text()
            }
        };
        put_note(&self.db, NOTE, &t)?;
        self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), p.map_or("Провайдер входа выключен".into(), |p| format!("Провайдер входа {}{}", p.issuer, if p.mail { ", первый вход по адресу почты" } else { "" })));
        Ok(())
    }
    /// Binds a user to his account at the provider of this base; `None` unbinds him. An account of one user is not given to another.
    pub fn bind_account(&self, user: &str, sub: Option<&str>) -> R<()> {
        self.provider_master()?;
        let iss = self.provider()?.ok_or_else(|| t!("Вход через учётную запись организации не настроен").to_string())?.issuer;
        let c = &self.db;
        let name = c.atomic(|| -> R<String> {
            c.lock(KIND)?;
            let u = by_name(c, user)?.ok_or_else(|| t!("Пользователь «{name}» не найден", name = user).to_string())?;
            if let Some(s) = sub { if owners(c, &iss, subject(s)?)?.iter().any(|o| *o != crate::value::hex(&u.id)) { return Err("Эта учётная запись связана с другим пользователем".into()) } }
            untie(c, &iss, &u.id)?;
            if let Some(s) = sub { tie(c, &iss, s, &u.id)? }
            Ok(u.name)
        })?;
        self.journal_note("_$User$_.Update", name, sub.map_or(format!("Провайдер {iss}: связь снята"), |s| format!("Провайдер {iss}: связана учётная запись «{s}»")));
        Ok(())
    }
    /// Users who are bound to accounts of the provider of now: the name and `sub`.
    pub fn accounts(&self) -> R<Vec<(String, String)>> {
        let all = self.users().map_err(|x| x.to_string())?;
        let Some(p) = self.provider()? else { return Ok(vec![]) };
        all.into_iter().filter_map(|u| account(&self.db, &p.issuer, &u.id).map(|s| s.map(|s| (u.name, s))).transpose()).collect()
    }
    /// `registr provider`: without words what is set, else `--set <issuer> <client id> [--mail] [--name <text>]`, `off`, `bind <user> <sub>`, `unbind <user>`.
    pub fn provider_by_words(&self, words: &[&str], secret: Option<&str>) -> R<String> {
        self.provider_master()?;
        match words {
            [] => {}
            ["off"] | ["--set", "off"] => self.set_provider(None, None)?,
            ["--set", iss, id, rest @ ..] => {
                let mut p = Provider { issuer: iss.to_string(), client: id.to_string(), ..Default::default() };
                let mut r = rest;
                loop { r = match r { [] => break, ["--mail", r @ ..] => { p.mail = true; r } ["--name", n, r @ ..] => { p.name = n.to_string(); r } _ => return Err(format!("registr provider: не понято «{}»", r.join(" "))) } }
                self.set_provider(Some(&p), secret)?
            }
            ["bind", user, sub] => self.bind_account(user, Some(sub))?,
            ["unbind", user] => self.bind_account(user, None)?,
            // a word may be a secret put in a wrong place
            _ => return Err("registr provider: слова не поняты; нужно --set <эмитент> <идентификатор клиента>, off, bind или unbind".into()),
        }
        let Some(p) = self.provider()? else { return Ok(t!("Вход через учётную запись организации не настроен").into()) };
        let mut out = format!("{}\t{}{}{}{}", p.issuer, p.client, if p.name.is_empty() { String::new() } else { format!("\t«{}»", p.name) }, if p.secret { "\tсекрет задан" } else { "" }, if p.mail { "\tпервый вход по адресу почты" } else { "" });
        for (n, s) in self.accounts()? { out += &format!("\n  {n}\t{s}") }
        Ok(out)
    }
}
