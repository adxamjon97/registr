//! `КлиентOAuth`: ours, 1C has none. Tokens from a provider (Keycloak, Entra, Google) by the rules of RFC 9700 and OpenID Connect Core: a person enters in the browser of
//! the system, the password never comes to this program; the code comes back to 127.0.0.1 (RFC 8252) with PKCE S256, `state` and `nonce`. A program enters by its secret (`client_credentials`).
//! There is no way for a password of a person and no implicit flow. All addresses are `https`, but for this computer.
use crate::extra::{of, value, Extra};
use crate::form::Ask;
use crate::http::{self, Conn, Head};
use crate::http_client::{address, basic, fetch};
use crate::interp::{Interp, Res};
use crate::jobs::need;
use crate::jwt::{b64, same, verify, Alg, Rules, J, NO_KEY, R, SKEW};
use crate::objects::Obj;
use crate::value::Value;
use crate::wait::Promise;
use crate::wire::{list, said};
use sha2::Digest;
use std::any::Any;
use std::cell::RefCell;
use std::io::{BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a person may take in the browser, in seconds.
const WAIT: i64 = 300;
const BACK: &str = "/callback";
#[derive(Clone)]
struct Setup { iss: String, id: String, secret: String, scopes: Vec<String>, wait: Duration }
/// What the provider says about himself.
struct Meta { auth: String, token: String, jwks: String, /** The secret goes in the body. */ post: bool, /** His name comes back with the code (RFC 9207). */ named: bool }
struct Grant { access: String, refresh: String, id: String, claims: Option<J>, life: Option<i64>, scopes: Vec<String> }
type Fields = Vec<(String, String)>;

/// 256 bits nobody can guess, from the system or not at all.
fn secret() -> R<String> { let mut b = [0; 32]; crate::db::random(&mut b).map_err(|x| format!("нет источника случайных чисел: {x}"))?; Ok(b64(&b)) }
fn challenge(v: &str) -> String { b64(&sha2::Sha256::digest(v.as_bytes())) }
fn form(p: &[(&str, &str)]) -> String { p.iter().map(|(n, v)| format!("{n}={}", http::percent(v, "-_.~"))).collect::<Vec<_>>().join("&") }
fn plain(t: &str) -> String { t.chars().filter(|c| !c.is_control()).take(300).collect() }

fn discover(s: &Setup) -> R<Meta> {
    let bad = |x: String| format!("КлиентOAuth: описание провайдера: {x}");
    let (code, b) = fetch("GET", &format!("{}/.well-known/openid-configuration", s.iss.trim_end_matches('/')), vec![], vec![]).map_err(bad)?;
    if code != 200 { return Err(bad(format!("ответ с кодом {code}"))) }
    let j = J::read(&String::from_utf8_lossy(&b)).map_err(bad)?;
    // else one provider could speak for another
    if j.str("issuer") != Some(&s.iss) { return Err(bad(format!("он называет себя «{}», а не «{}»", plain(j.str("issuer").unwrap_or("")), s.iss))) }
    let at = |n: &str| -> R<String> { let u = j.str(n).unwrap_or(""); if !u.is_empty() { address(u).map_err(bad)?; } Ok(u.into()) };
    let has = |n: &str, v: &str| j.items(n).contains(&J::Str(v.into()));
    if j.get("code_challenge_methods_supported").is_some() && !has("code_challenge_methods_supported", "S256") { return Err(bad("он не умеет PKCE S256".into())) }
    let ways = "token_endpoint_auth_methods_supported";
    let m = Meta { auth: at("authorization_endpoint")?, token: at("token_endpoint")?, jwks: at("jwks_uri")?, post: has(ways, "client_secret_post") && !has(ways, "client_secret_basic"), named: j.get("authorization_response_iss_parameter_supported") == Some(&J::Bool(true)) };
    if m.token.is_empty() { return Err(bad("нет адреса token_endpoint".into())) }
    Ok(m)
}
/// Asks for tokens. `nonce`: the one the token of identity must have; `None`: there may be none.
fn ask(s: &Setup, m: &Meta, p: &[(&str, &str)], nonce: Option<&str>) -> R<Grant> {
    let bad = |x: &str| format!("КлиентOAuth: {x}");
    let mut p = p.to_vec();
    let mut f: Fields = vec![("Content-Type".into(), "application/x-www-form-urlencoded".into())];
    if s.secret.is_empty() || m.post { p.push(("client_id", &s.id)) }
    if !s.secret.is_empty() { if m.post { p.push(("client_secret", &s.secret)) } else { f.push(("Authorization".into(), basic(&http::percent(&s.id, "-_.~"), &http::percent(&s.secret, "-_.~")))) } }
    let (code, b) = fetch("POST", &m.token, f, form(&p).into_bytes()).map_err(|x| bad(&x))?;
    let j = J::read(&String::from_utf8_lossy(&b)).unwrap_or(J::Null);
    if code != 200 { return Err(bad(&format!("провайдер отказал, код {code}: {} {}", plain(j.str("error").unwrap_or("")), plain(j.str("error_description").unwrap_or(""))))) }
    let t = |n: &str| j.str(n).unwrap_or("").to_string();
    if t("access_token").is_empty() || !t("token_type").eq_ignore_ascii_case("bearer") { return Err(bad("в ответе провайдера нет токена доступа Bearer")) }
    let mut g = Grant { access: t("access_token"), refresh: t("refresh_token"), id: t("id_token"), claims: None, life: match j.get("expires_in") { Some(J::Num(n)) => rust_decimal::prelude::ToPrimitive::to_i64(n), Some(J::Str(n)) => n.parse().ok(), _ => None }, scopes: match j.str("scope") { Some(x) => x.split_whitespace().map(Into::into).collect(), None => s.scopes.clone() } };
    if g.id.is_empty() { return if nonce.is_some() && s.scopes.iter().any(|x| x == "openid") { Err(bad("в ответе провайдера нет токена идентификации")) } else { Ok(g) } }
    let c = verify(&g.id, &crate::bearer::set(&m.jwks).map_err(|x| bad(&x))?, &Rules { algs: &Alg::OPEN, iss: &s.iss, aud: &s.id, now: crate::jwt::now(), skew: SKEW }).map_err(|x| bad(&if x == NO_KEY { "токен идентификации подписан неизвестным ключом".to_string() } else { x.replace("Токен доступа", "токен идентификации") }))?;
    // made for several, it must say that it was asked for by us
    if c.items("aud").len() > 1 && c.get("azp").is_none() || c.get("azp").is_some_and(|a| *a != J::Str(s.id.clone())) { return Err(bad("токен идентификации выдан другой программе")) }
    if nonce.is_some_and(|n| !same(n.as_bytes(), c.str("nonce").unwrap_or("").as_bytes())) { return Err(bad("токен идентификации от другого входа (nonce)")) }
    g.claims = Some(c);
    Ok(g)
}

// ---- the way through the browser
fn page(c: &mut Conn, code: &str, text: &str) {
    let b = format!("<!doctype html><meta charset=\"utf-8\"><title>Registr</title><body style=\"font:18px sans-serif;margin:20vh auto;max-width:28em;text-align:center\">{text}");
    let _ = c.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{b}", b.len()).as_bytes());
    c.end();
}
/// What the browser has brought: the code. `None`: this is not the answer to our question; the right one may come yet.
fn brought(h: &Head, state: &str, s: &Setup, m: &Meta) -> Option<R<String>> {
    let q = h.first.strip_prefix("GET ")?.split(' ').next()?.strip_prefix(BACK)?.strip_prefix('?')?;
    let q: Fields = q.split('&').filter_map(|p| p.split_once('=')).map(|(n, v)| (n.into(), String::from_utf8_lossy(&http::unpercent(v, true)).into_owned())).collect();
    let one = |n: &str| { let mut i = q.iter().filter(|x| x.0 == n); let x = i.next(); if i.next().is_some() { None } else { x.map(|x| &*x.1) } };
    if !same(one("state")?.as_bytes(), state.as_bytes()) { return None }
    let bad = |x: String| Some(Err(format!("КлиентOAuth: {x}")));
    // the answer of another provider must not go to this one
    match one("iss") { Some(x) if x != s.iss => return bad("ответ другого провайдера".into()), None if m.named => return bad("провайдер не назвал себя в ответе".into()), _ => {} }
    if let Some(e) = one("error") { return bad(format!("вход не выполнен: {} {}", plain(e), plain(one("error_description").unwrap_or("")))) }
    match one("code") { Some(c) if !c.is_empty() => Some(Ok(c.into())), _ => bad("провайдер не прислал код".into()) }
}
fn login(s: &Setup, stop: &AtomicBool, go: &dyn Fn(String)) -> R<Grant> {
    let bad = |x: &str| format!("КлиентOAuth: {x}");
    let m = discover(s)?;
    if m.auth.is_empty() { return Err(bad("у провайдера нет адреса authorization_endpoint")) }
    let (_, host, port, _) = address(&m.auth)?;
    // the browser goes there for this code: only where the code itself might
    crate::allow::net(&host, port)?;
    let l = TcpListener::bind("127.0.0.1:0").map_err(|x| bad(&x.to_string()))?;
    l.set_nonblocking(true).map_err(|x| bad(&x.to_string()))?;
    let back = format!("http://127.0.0.1:{}{BACK}", l.local_addr().map_err(|x| bad(&x.to_string()))?.port());
    let (state, nonce, proof) = (secret()?, secret()?, secret()?);
    let open = s.scopes.iter().any(|x| x == "openid");
    let (scope, sum) = (s.scopes.join(" "), challenge(&proof));
    let mut p = vec![("response_type", "code"), ("client_id", &*s.id), ("redirect_uri", &back), ("state", &state), ("code_challenge", &sum), ("code_challenge_method", "S256")];
    if !scope.is_empty() { p.push(("scope", &scope)) }
    if open { p.push(("nonce", &nonce)) }
    go(format!("{}{}{}", m.auth, if m.auth.contains('?') { '&' } else { '?' }, form(&p)));
    let till = Instant::now() + s.wait;
    let (tx, rx) = channel::<(BufReader<Conn>, Head)>();
    let busy = Arc::new(());
    let code = loop {
        if stop.load(SeqCst) { return Err(bad("вход отменён")) }
        if Instant::now() > till { return Err(bad("время ожидания входа истекло")) }
        // a browser opens connections it says nothing in: each has a thread, and not many
        if let Ok((c, _)) = l.accept() {
            let (tx, busy) = (tx.clone(), busy.clone());
            if Arc::strong_count(&busy) < 34 && c.set_nonblocking(false).is_ok() {
                let _ = std::thread::Builder::new().name("oauth-back".into()).spawn(move || { let _busy = busy; let mut r = BufReader::new(Conn::plain(c, Duration::from_secs(5), Duration::from_secs(5))); if let Ok(Some(h)) = http::read_head(&mut r) { let _ = tx.send((r, h)); } });
            }
            continue
        }
        let Ok((mut r, h)) = rx.recv_timeout(Duration::from_millis(50)) else { continue };
        match brought(&h, &state, s, &m) {
            None => page(r.get_mut(), "404 Not Found", &t!("Здесь ничего нет")),
            Some(Ok(c)) => { page(r.get_mut(), "200 OK", &t!("Вход выполнен. Это окно можно закрыть")); break c }
            Some(Err(x)) => { page(r.get_mut(), "200 OK", &t!("Вход не выполнен. Вернитесь в программу")); return Err(x) }
        }
    };
    drop(l);
    ask(s, &m, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &back), ("code_verifier", &proof)], open.then_some(&nonce))
}

/// For the entry to a base (`provider.rs`): what a checked token of identity says, always with our `nonce`. Tokens themselves go no further.
pub(crate) fn person(iss: &str, id: &str, secret: &str, stop: &AtomicBool, go: &dyn Fn(String)) -> R<J> {
    let s = Setup { iss: iss.into(), id: id.into(), secret: secret.into(), scopes: ["openid", "email"].map(String::from).into(), wait: Duration::from_secs(WAIT as u64) };
    login(&s, stop, go)?.claims.ok_or_else(|| "в ответе провайдера нет токена идентификации".into())
}

// ---- for modules
enum News { Browser(String), Done(Box<R<Grant>>) }
/// A thread that works for a promise; it is told to stop when nobody waits any more.
pub(crate) struct Away { news: Receiver<News>, stop: Arc<AtomicBool>, promise: Value }
impl Drop for Away { fn drop(&mut self) { self.stop.store(true, SeqCst) } }
struct Client { iss: String, id: String, secret: RefCell<String>, scopes: Value, wait: RefCell<i64> }
impl Client {
    fn setup(&self, i: &Interp) -> Res<Setup> {
        let mut scopes = vec![];
        for k in 0.. { let Some(x) = i.nth(&self.scopes, k)? else { break }; let x = i.text(&x)?.trim().to_string(); if x.is_empty() || x.contains(char::is_whitespace) { return Err("КлиентOAuth: в области одно слово".into()) } scopes.push(x) }
        Ok(Setup { iss: self.iss.clone(), id: self.id.clone(), secret: self.secret.borrow().clone(), scopes, wait: Duration::from_secs((*self.wait.borrow()).clamp(1, 3600) as u64) })
    }
}
fn told(i: &Interp, g: Grant) -> Res {
    let s = RefCell::new(vec![]);
    let until = match g.life { Some(n) => Value::Date(crate::zones::local(&i.session_zone()?, crate::zones::now_universal() + n.clamp(0, 1 << 32))?), None => Value::Undefined };
    let or = |t: &str| if t.is_empty() { Value::Undefined } else { Value::str(t) };
    for (n, v) in [("ТокенДоступа", Value::str(&g.access)), ("ТокенОбновления", or(&g.refresh)), ("ТокенИдентификации", or(&g.id)), ("ДанныеПользователя", g.claims.map_or(Value::Undefined, |c| c.value())), ("СрокДействия", until), ("Области", list(g.scopes.iter().map(|x| Value::str(x)).collect()))] { crate::interp::struct_put(&s, n, v)? }
    Ok(Value::obj(Obj::Struct(s)))
}
impl Extra for Client {
    fn kind(&self) -> &'static str { "КлиентOAuth" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "эмитент" | "issuer" => Value::str(&self.iss), "идентификаторклиента" | "clientid" => Value::str(&self.id), "области" | "scopes" => self.scopes.clone(), "времяожидания" | "timeout" => Value::int(*self.wait.borrow()),
            // goes in and never out
            "секретклиента" | "clientsecret" => Value::str(""), _ => return Ok(None),
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        match low { "секретклиента" | "clientsecret" => *self.secret.borrow_mut() = i.text(v)?, "времяожидания" | "timeout" => *self.wait.borrow_mut() = crate::interp::secs(v)?, _ => return Ok(false) }
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let bad = |x: String| crate::interp::Exc::from(x);
        Ok(Some(match low {
            "войтиасинх" | "loginasync" => {
                let (s, stop, (tx, news)) = (self.setup(i)?, Arc::new(AtomicBool::new(false)), channel());
                let (promise, ended, rule) = (Promise::open(), stop.clone(), crate::allow::rule());
                std::thread::Builder::new().name("oauth".into()).spawn(move || {
                    // what the code may not reach itself, its thread may not either
                    crate::allow::put(rule.map(|(profile, safe)| Rc::new(crate::allow::Jail { profile, safe })));
                    let say = |tx: &Sender<News>, n: News| { let _ = tx.send(n); };
                    let r = login(&s, &ended, &|url| say(&tx, News::Browser(url)));
                    say(&tx, News::Done(r.into()));
                }).map_err(|x| bad(x.to_string()))?;
                i.away().push(Away { news, stop, promise: promise.clone() });
                promise
            }
            "получитьтокендоступа" | "getaccesstoken" => {
                let s = self.setup(i)?;
                if s.secret.is_empty() { return Err("КлиентOAuth: для входа программы нужен СекретКлиента. Человек входит через ВойтиАсинх".into()) }
                let scope = s.scopes.join(" ");
                let mut p = vec![("grant_type", "client_credentials")];
                if !scope.is_empty() { p.push(("scope", &scope)) }
                told(i, discover(&s).and_then(|m| ask(&s, &m, &p, None)).map_err(bad)?)?
            }
            "обновитьтокендоступа" | "refreshaccesstoken" => {
                let (s, old) = (self.setup(i)?, i.text(need(a, 0)?)?);
                if old.is_empty() { return Err("КлиентOAuth: нет токена обновления".into()) }
                let mut g = discover(&s).and_then(|m| ask(&s, &m, &[("grant_type", "refresh_token"), ("refresh_token", &old)], None)).map_err(bad)?;
                // a provider that does not change it does not repeat it
                if g.refresh.is_empty() { g.refresh = old }
                told(i, g)?
            }
            _ => return Ok(None),
        }))
    }
}
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    if !matches!(low, "клиентoauth" | "oauthclient") { return Ok(None) }
    let (iss, id) = (i.text(need(a, 0)?)?.trim().to_string(), i.text(need(a, 1)?)?);
    address(&iss)?;
    if iss.contains('?') || id.is_empty() { return Err("КлиентOAuth: нужны адрес эмитента и идентификатор клиента".into()) }
    let secret = said(a, 2).map_or(Ok(String::new()), |v| i.text(v))?;
    Ok(Some(value(Client { iss, id, secret: RefCell::new(secret), scopes: list(vec![]), wait: RefCell::new(WAIT) })))
}
impl Interp {
    /// Hears what the threads have to say: opens the browser, keeps promises.
    pub(crate) fn come_back(&self) -> Vec<Res<()>> {
        let (mut done, mut k) = (vec![], 0);
        while k < self.away().len() {
            let n = self.away()[k].news.try_recv();
            match n {
                Ok(News::Browser(url)) => self.asks.borrow_mut().push(Ask::Link(url)),
                Err(TryRecvError::Empty) => k += 1,
                Ok(News::Done(r)) => { let a = self.away().remove(k); done.push((a.promise.clone(), *r)) }
                Err(TryRecvError::Disconnected) => { let a = self.away().remove(k); done.push((a.promise.clone(), Err("КлиентOAuth: вход прерван".into()))) }
            }
        }
        done.into_iter().map(|(p, r)| { let r = r.map_err(Into::into).and_then(|g| told(self, g)); of::<Promise>(&p).map_or(Ok(()), |p| p.settle(self, r)) }).collect()
    }
}
#[test]
fn vector_of_pkce() {
    // RFC 7636, appendix B
    assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    let (a, b) = (secret().unwrap(), secret().unwrap());
    assert!(a != b && a.len() == 43);
}
#[test]
fn what_a_browser_may_bring() {
    let s = Setup { iss: "https://id.example.ru".into(), id: "к".into(), secret: String::new(), scopes: vec![], wait: Duration::ZERO };
    let go = |t: &str, named: bool| brought(&Head { first: format!("{t} HTTP/1.1"), fields: vec![] }, "abc", &s, &Meta { auth: String::new(), token: String::new(), jwks: String::new(), post: false, named });
    assert_eq!(go("GET /callback?code=1%2F2&state=abc", false), Some(Ok("1/2".into())));
    // not ours: the one who waits goes on waiting
    for t in ["GET /callback?code=1&state=abd", "GET /callback?code=1", "GET /favicon.ico", "GET /callback", "GET /callbackx?code=1&state=abc", "POST /callback?code=1&state=abc", "GET /callback?code=1&state=abc&state=abc"] { assert_eq!(go(t, false), None, "{t}") }
    for (t, named, x) in [("GET /callback?state=abc", false, "код"), ("GET /callback?code=1&code=2&state=abc", false, "код"), ("GET /callback?error=access_denied&state=abc", false, "access_denied"), ("GET /callback?code=1&state=abc&iss=https://evil.example.ru", false, "другого"), ("GET /callback?code=1&state=abc", true, "не назвал")] { assert!(go(t, named).unwrap().unwrap_err().contains(x), "{t}") }
}
