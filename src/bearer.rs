//! Sign-in with a token of another provider (Keycloak, Entra, Google, a program of ours): `Authorization: Bearer` of `registr http` (RFC 6750).
//! The administrator names issuers and their keys: `registr tokens`; the base keeps them. A claim of the token finds the user, and only one who has `АутентификацияТокеномДоступа`.
//! A right token is checked anew with every request, so its end and a user who is shut out are seen at once.
use crate::db::Db;
use crate::interp::Interp;
use crate::journal::{entry_by, Journal};
use crate::jwt::{keys, verify, Alg, Key, Rules, J, NO_KEY, R, SKEW};
use crate::users::{of_token, wrong_token, Pass, Refusal};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const NOTE: &str = "ЭмитентыТокеновДоступа";
/// How old a set of keys from the net may be; how long it serves when the provider does not answer; how often he is asked at most.
const FRESH: Duration = Duration::from_secs(900);
const OLD: Duration = Duration::from_secs(24 * 3600);
const AGAIN: Duration = Duration::from_secs(60);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }

/// `aud`: how this base is called in tokens. `keys`: the bytes the administrator gave, or `url`: where the provider keeps his. `claim`: whose value finds the user, `property`: `name`, `email` or `osuser`.
#[derive(Clone, Debug, PartialEq)]
struct Issuer { iss: String, aud: String, url: String, keys: Vec<Key>, data: String, claim: String, property: String }
impl Issuer {
    fn read(j: &J) -> R<Issuer> {
        let t = |n: &str| j.str(n).unwrap_or("").to_string();
        let data = t("keys");
        Ok(Issuer { keys: if data.is_empty() { vec![] } else { keys(&crate::picture::unbase64(&data)?)? }, iss: t("iss"), aud: t("aud"), url: t("url"), claim: t("claim"), property: t("property"), data })
    }
    fn tree(&self) -> J { J::Map([("iss", &self.iss), ("aud", &self.aud), ("url", &self.url), ("keys", &self.data), ("claim", &self.claim), ("property", &self.property)].into_iter().filter(|x| !x.1.is_empty()).map(|(n, v)| (n.to_string(), J::Str(v.clone()))).collect()) }
}
fn read(t: &str) -> R<Vec<Issuer>> { let j = J::read(t)?; if let J::List(l) = j { l.iter().map(Issuer::read).collect() } else { Ok(vec![]) } }

/// The token is no good, or nobody can tell now: the base or the provider does not answer.
enum No { Bad(String), Down(String) }
impl From<String> for No { fn from(x: String) -> No { No::Bad(x) } }
struct Kept { keys: Vec<Key>, since: Instant, asked: Instant }
/// What a server remembers: the settings as they were read last, sets of keys from the net, tokens that the journal has heard of.
#[derive(Default)]
pub(crate) struct Issuers { said: Mutex<(String, Arc<Vec<Issuer>>)>, sets: Mutex<HashMap<String, Kept>>, asking: Mutex<()>, told: Mutex<HashMap<[u8; 32], Instant>> }
impl Issuers {
    /// The settings as they are now; an administrator changes them while the server works.
    fn all(&self, c: &Db) -> R<Arc<Vec<Issuer>>> {
        let t = crate::settings::note(c, NOTE)?.unwrap_or_default();
        let mut s = lock(&self.said);
        if s.0 != t { *s = (t.clone(), Arc::new(if t.is_empty() { vec![] } else { read(&t)? })) }
        Ok(s.1.clone())
    }
    /// Whether tokens are taken here at all.
    pub(crate) fn any(&self, c: &Db) -> R<bool> { Ok(!self.all(c)?.is_empty()) }
    fn kept(&self, url: &str) -> Option<(Vec<Key>, Duration, Duration)> { lock(&self.sets).get(url).map(|k| (k.keys.clone(), k.since.elapsed(), k.asked.elapsed())) }
    /// `new`: a token has a key we have not seen. One thread asks the provider, the others wait for what it brings.
    fn set(&self, j: &Arc<Journal>, url: &str, new: bool) -> Result<Vec<Key>, No> {
        let some = |k: Vec<Key>| if k.is_empty() { Err(No::Down("Ключи эмитента не получены".into())) } else { Ok(k) };
        let good = |k: &Option<(Vec<Key>, Duration, Duration)>| k.as_ref().filter(|k| k.2 < AGAIN || !new && k.1 < FRESH).map(|k| k.0.clone());
        if let Some(k) = good(&self.kept(url)) { return some(k) }
        let _one = lock(&self.asking);
        let old = self.kept(url);
        if let Some(k) = good(&old) { return some(k) }
        let got = set(url);
        let now = Instant::now();
        let mut sets = lock(&self.sets);
        match (got, old) {
            (Ok(k), _) => { sets.insert(url.into(), Kept { keys: k.clone(), since: now, asked: now }); Ok(k) }
            (Err(x), old) => {
                entry_by(j, "", None, format!("Токен доступа: ключи эмитента не получены: {x}"));
                let (keys, age) = old.filter(|k| k.1 < OLD).map_or((vec![], Duration::ZERO), |k| (k.0, k.1));
                sets.insert(url.into(), Kept { keys: keys.clone(), since: now.checked_sub(age).unwrap_or(now), asked: now });
                some(keys)
            }
        }
    }
    fn check(&self, c: &Mutex<Db>, journal: &Arc<Journal>, t: &str) -> Result<(Issuer, String), No> {
        let iss = crate::jwt::claimed(t).ok_or_else(|| "Токен доступа: это не подписанный токен JWT".to_string())?;
        let all = self.all(&lock(c)).map_err(No::Down)?;
        let i = all.iter().find(|i| i.iss == iss).ok_or_else(|| "Токен доступа: неизвестный эмитент".to_string())?;
        let go = |k: &[Key], algs: &[Alg]| verify(t, k, &Rules { algs, iss: &i.iss, aud: &i.aud, now: crate::jwt::now(), skew: SKEW });
        let j = if i.url.is_empty() { go(&i.keys, &Alg::ALL)? } else { match go(&self.set(journal, &i.url, false)?, &Alg::OPEN) { Err(x) if x == NO_KEY => go(&self.set(journal, &i.url, true)?, &Alg::OPEN)?, r => r? } };
        // an address nobody has confirmed may be another's
        if i.claim == "email" && j.get("email_verified").is_some_and(|v| *v != J::Bool(true) && *v != J::Str("true".into())) { return Err(No::Bad("Токен доступа: адрес почты не подтверждён".into())) }
        let who = match j.get(&i.claim) { Some(J::Str(s)) => s.clone(), Some(J::Num(n)) => n.to_string(), _ => return Err(No::Bad(format!("Токен доступа: нет поля «{}»", i.claim))) };
        Ok((i.clone(), who))
    }
    /// Whom a token lets in. Whoever comes with a wrong one again and again from the same address waits, as with wrong passwords; a right one never waits: it cannot be guessed, and strangers must not shut it out.
    pub(crate) fn admit(&self, c: &Mutex<Db>, j: &Arc<Journal>, t: &str, sum: [u8; 32], from: &str) -> Result<Pass, Refusal> {
        let r = self.check(c, j, t).and_then(|(i, who)| of_token(&lock(c), &i.property, &who).map_err(No::Down)?.map(|(p, name)| (p, name, i.iss)).ok_or_else(|| No::Bad("Токен доступа: нет пользователя, которому он открывает базу".into())));
        match r {
            Ok((p, name, iss)) => {
                let mut told = lock(&self.told);
                told.retain(|_, x| x.elapsed() < FRESH);
                if told.len() < 10_000 && told.insert(sum, Instant::now()).is_none() { entry_by(j, &name, p.id(), format!("Токен доступа, эмитент {iss}")) }
                Ok(p)
            }
            Err(No::Down(x)) => Err(Refusal::Other(x)),
            Err(No::Bad(x)) => { let w = wrong_token(&lock(c), from); if w == Refusal::Wrong { entry_by(j, "", None, format!("{x}; адрес {from}")) } Err(w) }
        }
    }
}
/// The keys of a provider, by an address the administrator or the provider's own description has given. A secret among them would be known to everybody.
pub(crate) fn set(url: &str) -> R<Vec<Key>> {
    let (code, b) = crate::http_client::fetch("GET", url, vec![], vec![])?;
    if code != 200 { return Err(format!("Ключи эмитента: ответ с кодом {code}")) }
    if !b.trim_ascii_start().starts_with(b"{") { return Err("Ключи эмитента: это не набор JWKS".into()) }
    let mut k = keys(&b)?;
    k.retain(|k| Alg::OPEN.contains(&k.alg()));
    if k.is_empty() { Err("Набор ключей JWKS: нет ни одного подходящего ключа".into()) } else { Ok(k) }
}

impl Interp {
    /// `registr tokens`: without words what is set; `add <issuer> <audience> <file or address of keys> [claim] [property]`, `forget <issuer>`. Secrets are never shown.
    pub fn tokens_by_words(&self, words: &[&str]) -> R<String> {
        self.admin().map_err(|x| x.to_string())?;
        if self.safe() { return Err(crate::allow::UNSAFE.into()) }
        let mut all = crate::settings::note(&self.db, NOTE)?.map_or(Ok(vec![]), |t| read(&t))?;
        match words {
            [] => {}
            ["add", iss, aud, from, rest @ ..] if rest.len() < 3 && !iss.is_empty() && !aud.is_empty() => {
                let property = match rest.get(1).copied().unwrap_or("name") { p @ ("name" | "email" | "osuser") => p.to_string(), p => return Err(format!("registr tokens: пользователя находят по name, email или osuser, а не «{p}»")) };
                let mut i = Issuer { iss: iss.to_string(), aud: aud.to_string(), url: String::new(), keys: vec![], data: String::new(), claim: rest.first().unwrap_or(&"sub").to_string(), property };
                if from.contains("://") { crate::http_client::address(from)?; i.url = from.to_string() } else {
                    crate::allow::read(from)?;
                    let b = std::fs::read(from).map_err(|x| format!("{from}: {x}"))?;
                    // an editor ends the only line of a secret; bytes that are no text stay as they are
                    let b = std::str::from_utf8(&b).map_or(&b[..], |t| t.trim_end_matches(['\r', '\n']).as_bytes());
                    (i.keys, i.data) = (keys(b).map_err(|x| format!("{from}: {x}"))?, crate::picture::base64(b));
                }
                all.retain(|x| x.iss != i.iss);
                all.push(i);
            }
            ["forget", iss] => { let n = all.len(); all.retain(|x| x.iss != *iss); if n == all.len() { return Err(format!("Эмитента «{iss}» нет")) } }
            w => return Err(format!("registr tokens: не понято «{}»", w.join(" "))),
        }
        if !words.is_empty() { crate::settings::put_note(&self.db, NOTE, &J::List(all.iter().map(Issuer::tree).collect()).text())?; self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), "Эмитенты токенов доступа".into()) }
        if all.is_empty() { return Ok("Вход по токенам не настроен".into()) }
        Ok(all.iter().map(|i| format!("{}\t{}\t{}\t{} -> {}", i.iss, i.aud, if i.url.is_empty() { i.keys.iter().map(|k| k.alg().name()).collect::<Vec<_>>().join(",") } else { i.url.clone() }, i.claim, i.property)).collect::<Vec<_>>().join("\n"))
    }
}
