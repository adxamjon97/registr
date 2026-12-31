//! `ИнтернетПочта`: letters go out by SMTP (RFC 5321), over TLS or STARTTLS, with attachments and pictures inside (RFC 5322, 2045, 2047, 2231).
//! The certificate of the server is always checked. Letters are written in 7 bits, so any server takes them. Reading of a box (POP3, IMAP) is in `mailin.rs`.
//! Nothing that a person has typed gets into a head as a line of its own, and a password never gets into the text of an error.
use crate::hash::md5;
use crate::http::{self, Link};
use crate::http_client::new_map;
use crate::interp::{idx, map_put, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::letter::Letter;
use crate::mailin::{Held, Inbox};
use crate::objects::{MapObj, Obj};
use crate::picture::base64;
use crate::value::Value;
use crate::wire::{as_bag, bag, bytes, choice, said, Bag, Body, Thing};
use std::cell::RefCell;
use std::io::{BufRead, Read, Write};
use std::rc::Rc;
use std::time::Duration;

type R<T> = Result<T, String>;
pub(crate) const ALL: Duration = Duration::from_secs(1800);

/// One answer of the server: its code and what it says.
fn heard(l: &mut Link) -> R<(u16, Vec<String>)> {
    let mut all = vec![];
    loop {
        let mut b = vec![];
        l.r.by_ref().take(4096).read_until(b'\n', &mut b).map_err(|x| http::why(&x))?;
        if b.last() != Some(&b'\n') { return Err("сервер закрыл соединение".into()) }
        let t: String = String::from_utf8_lossy(&b).trim_end().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let code = t.get(..3).and_then(|c| c.parse::<u16>().ok()).filter(|c| (200..600).contains(c)).ok_or("ответ сервера не похож на SMTP")?;
        all.push(t.get(4..).unwrap_or("").to_string());
        if t.as_bytes().get(3) != Some(&b'-') { return Ok((code, all)) }
        if all.len() > 200 { return Err("ответ сервера слишком длинный".into()) }
    }
}
fn say(l: &mut Link, t: &str) -> R<(u16, Vec<String>)> {
    let c = l.r.get_mut();
    c.write_all(format!("{t}\r\n").as_bytes()).and_then(|_| c.flush()).map_err(|x| http::why(&x))?;
    heard(l)
}
/// Says a line and wants a good answer. `what` names the step.
fn must(l: &mut Link, t: &str, what: &str) -> R<Vec<String>> { match say(l, t)? { (200..=399, a) => Ok(a), (n, a) => Err(format!("{what}: {n} {}", a.join(" "))) } }
fn hello(l: &mut Link) -> R<Vec<String>> {
    let own = l.r.get_ref().own();
    match say(l, &format!("EHLO {own}"))? { (200..=299, a) => Ok(a.iter().skip(1).map(|x| x.to_uppercase()).collect()), _ => must(l, &format!("HELO {own}"), "приветствие").map(|_| vec![]) }
}
/// Where a server is and how to come in.
pub struct Door { pub host: String, pub port: u16, pub user: String, pub password: String, pub token: bool, pub ssl: bool, pub safe: bool, pub how: String, pub wait: Duration }
fn enter(d: &Door) -> R<Link> {
    let tls = || http::trust(None, None);
    crate::allow::net(&d.host, d.port)?;
    let c = http::connect(&d.host, d.port, d.wait, ALL)?;
    // 25 and 587 begin in the open and turn to TLS after the greeting
    let later = matches!(d.port, 25 | 587);
    let c = if d.ssl && !later { c.secure(&d.host, tls()?)? } else { c };
    let mut l = Link::new(c, String::new());
    match heard(&mut l)? { (200..=299, _) => {} (n, a) => return Err(format!("сервер не принимает: {n} {}", a.join(" "))) }
    let mut can = hello(&mut l)?;
    if !l.r.get_ref().is_secure() {
        if can.iter().any(|c| c == "STARTTLS") {
            must(&mut l, "STARTTLS", "STARTTLS")?;
            // what came before TLS came from anybody
            if !l.r.buffer().is_empty() { return Err("сервер прислал лишнее перед защищённым соединением".into()) }
            l = Link::new(l.r.into_inner().secure(&d.host, tls()?)?, String::new());
            can = hello(&mut l)?;
        } else if d.ssl { return Err("сервер не предлагает защищённое соединение (STARTTLS)".into()) }
    }
    if d.user.is_empty() || d.how == "БезАутентификации" { return Ok(l) }
    let ways: Vec<&str> = can.iter().filter_map(|c| c.strip_prefix("AUTH").and_then(|w| w.strip_prefix([' ', '=']))).flat_map(str::split_whitespace).collect();
    let secure = l.r.get_ref().is_secure();
    let has = |w: &str| ways.contains(&w);
    let way = match &*d.how {
        _ if d.token => "XOAUTH2", "CRAMMD5" => "CRAM-MD5", "Login" => "LOGIN", "Plain" => "PLAIN",
        // under TLS the password itself may go, without it a sum of it is better
        _ => (if secure { ["PLAIN", "LOGIN", "CRAM-MD5"] } else { ["CRAM-MD5", "PLAIN", "LOGIN"] }).into_iter().find(|w| has(w)).unwrap_or("PLAIN"),
    };
    if !has(way) { return Err(format!("сервер не предлагает вход {way}")) }
    if !secure && way != "CRAM-MD5" && (d.safe || d.token) { return Err("защищённого соединения нет, пароль не отправлен (ТолькоЗащищеннаяАутентификацияSMTP)".into()) }
    let ask = |l: &mut Link, t: &str| -> R<Vec<String>> { match say(l, t)? { (200..=399, a) => Ok(a), (n, a) => { let a = a.join(" "); Err(format!("сервер не принял имя или пароль: {n}{}", if a.contains(&d.password) || a.contains(&base64(d.password.as_bytes())) || a.contains(t) { String::new() } else { format!(" {a}") })) } } };
    match way {
        "PLAIN" => { ask(&mut l, &format!("AUTH PLAIN {}", base64(format!("\0{}\0{}", d.user, d.password).as_bytes())))?; }
        "LOGIN" => { ask(&mut l, "AUTH LOGIN")?; ask(&mut l, &base64(d.user.as_bytes()))?; ask(&mut l, &base64(d.password.as_bytes()))?; }
        "XOAUTH2" => { let r = say(&mut l, &format!("AUTH XOAUTH2 {}", base64(format!("user={}\x01auth=Bearer {}\x01\x01", d.user, d.password).as_bytes())))?; if r.0 >= 300 { if r.0 == 334 { let _ = say(&mut l, ""); } return Err(format!("сервер не принял маркер доступа: {}", r.0)) } }
        _ => { let q = ask(&mut l, "AUTH CRAM-MD5")?; let q = crate::picture::unbase64(q.first().map_or("", |q| q.trim()))?; ask(&mut l, &base64(format!("{} {}", d.user, hmac(d.password.as_bytes(), &q)).as_bytes()))?; }
    }
    Ok(l)
}
pub(crate) fn hmac(key: &[u8], t: &[u8]) -> String {
    let mut k = if key.len() > 64 { md5(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let with = |x: u8, t: &[u8]| md5(&k.iter().map(|b| b ^ x).chain(t.iter().copied()).collect::<Vec<_>>());
    with(0x5C, &with(0x36, t)).iter().map(|b| format!("{b:02x}")).collect()
}

/// A text of a person as one line.
fn flat(t: &str) -> String { t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().into() }
/// A text for a head: letters that are not Latin go as `=?UTF-8?B?…?=`.
fn word(t: &str) -> String {
    let t = flat(t);
    if t.is_ascii() && t.len() < 70 && !t.contains("=?") { return t }
    let (mut o, mut p) = (vec![], String::new());
    for c in t.chars() { if p.len() + c.len_utf8() > 45 { o.push(std::mem::take(&mut p)) } p.push(c) }
    if !p.is_empty() { o.push(p) }
    o.iter().map(|p| format!("=?UTF-8?B?{}?=", base64(p.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}
/// An address as it goes to the server.
fn address(t: &str) -> R<String> {
    let t = t.trim();
    let bad = || format!("неверный почтовый адрес «{}»", flat(t));
    let (n, d) = t.rsplit_once('@').ok_or_else(bad)?;
    if n.is_empty() || n.len() > 200 || n.contains(|c: char| !c.is_ascii() || c.is_whitespace() || c.is_control() || "<>()[],;:\\\"@".contains(c)) { return Err(bad()) }
    Ok(format!("{n}@{}", http::host(d).map_err(|_| bad())?))
}
/// `name="…"` of a head's field, long names too.
fn param(name: &str, v: &str) -> String {
    let v = flat(v);
    if v.is_ascii() && v.len() < 60 { return format!(";\r\n {name}=\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"")) }
    let (mut o, mut p) = (vec![], String::new());
    for c in v.chars() { let c = http::percent(&c.to_string(), "-_.~"); if p.len() + c.len() > 55 { o.push(std::mem::take(&mut p)) } p += &c }
    o.push(p);
    if let [p] = &o[..] { return format!(";\r\n {name}*=UTF-8''{p}") }
    o.iter().enumerate().map(|(k, p)| format!(";\r\n {name}*{k}*={}{p}", if k == 0 { "UTF-8''" } else { "" })).collect()
}
fn wrapped(b: &[u8]) -> String { let t = base64(b); let mut o = String::with_capacity(t.len() + t.len() / 38 + 2); for c in t.as_bytes().chunks(76) { o.push_str(std::str::from_utf8(c).unwrap_or("")); o += "\r\n" } o }
fn chance() -> R<String> { let mut b = [0; 16]; crate::db::random(&mut b).map_err(|x| x.to_string())?; Ok(b.iter().map(|b| format!("{b:02x}")).collect()) }
fn kind_of(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|x| x.1.to_lowercase()).as_deref().unwrap_or("") { "pdf" => "application/pdf", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "svg" => "image/svg+xml", "txt" => "text/plain", "csv" => "text/csv", "htm" | "html" => "text/html", "xml" => "text/xml", "zip" => "application/zip", "xls" => "application/vnd.ms-excel", "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "doc" => "application/msword", "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", _ => "application/octet-stream" }
}
/// Parts put together; one alone stays as it is.
fn joined(kind: &str, mut p: Vec<String>) -> R<String> {
    if p.len() == 1 { return Ok(p.remove(0)) }
    let b = format!("=_{}", chance()?);
    let mut o = format!("Content-Type: multipart/{kind};\r\n boundary=\"{b}\"\r\n\r\n");
    for x in p { o += &format!("--{b}\r\n{x}"); if !o.ends_with("\r\n") { o += "\r\n" } }
    Ok(o + &format!("--{b}--\r\n"))
}
const LISTS: [&str; 6] = ["Получатели", "Копии", "СлепыеКопии", "ОбратныйАдрес", "АдресаУведомленияОПрочтении", "АдресаУведомленияОДоставке"];

impl Interp {
    pub(crate) fn mail_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        let empty = || Value::str("");
        Ok(Some(Thing::Bag(match low {
            "интернетпочта" => Bag::new("ИнтернетПочта", vec![]),
            "интернетпочтовыйпрофиль" => {
                let b = Bag::new("ИнтернетПочтовыйПрофиль", vec![("ПортSMTP", Value::int(25)), ("ПортPOP3", Value::int(110)), ("ПортIMAP", Value::int(143)), ("Таймаут", Value::int(30))]);
                for n in ["АдресСервераSMTP", "ПользовательSMTP", "ПарольSMTP", "Пользователь", "Пароль", "АдресСервераPOP3", "АдресСервераIMAP", "ПользовательIMAP", "ПарольIMAP", "ТокенДоступа"] { b.put(n, empty()) }
                for n in ["ИспользоватьSSLSMTP", "ТолькоЗащищеннаяАутентификацияSMTP", "POP3ПередSMTP", "ИспользоватьSSLPOP3", "ИспользоватьSSLIMAP", "АутентификацияПоТокену"] { b.put(n, Value::Bool(false)) }
                // the password to a box goes without TLS only when a module says so itself
                for n in ["ТолькоЗащищеннаяАутентификацияPOP3", "ТолькоЗащищеннаяАутентификацияIMAP"] { b.put(n, Value::Bool(true)) }
                b.put("АутентификацияPOP3", Value::Sys("СпособPOP3Аутентификации".into(), "Обычная".into()));
                b.put("АутентификацияIMAP", Value::Sys("СпособIMAPАутентификации".into(), "ПоУмолчанию".into()));
                b.put("АутентификацияSMTP", Value::Sys("СпособSMTPАутентификации".into(), "ПоУмолчанию".into()));
                b
            }
            "интернетпочтовоесообщение" => {
                let b = Bag::new("ИнтернетПочтовоеСообщение", vec![("Отправитель", self.address(said(a, 0), None)?), ("Вложения", bag("ИнтернетПочтовыеВложения", vec![])), ("Тексты", bag("ИнтернетТекстыПочтовогоСообщения", vec![])), ("Поля", new_map()), ("Важность", Value::Sys("ВажностьИнтернетПочтовогоСообщения".into(), "Обычная".into())), ("УведомитьОДоставке", Value::Bool(false)), ("УведомитьОПрочтении", Value::Bool(false)), ("Частичное", Value::Bool(false)), ("Идентификатор", crate::wire::list(vec![])), ("Кодировка", Value::str("UTF-8"))]);
                for n in LISTS { b.put(n, bag("ИнтернетПочтовыеАдреса", vec![])) }
                for n in ["Тема", "ИмяОтправителя", "Организация", "ИдентификаторСообщения", "Категории", "Заголовок"] { b.put(n, empty()) }
                b
            }
            "флагиинтернетпочтовогосообщения" => Bag::new("ФлагиИнтернетПочтовогоСообщения", vec![]),
            _ => return Ok(None),
        })))
    }
    /// An address from a text; `Имя <адрес>` is taken apart.
    fn address(&self, v: Option<&Value>, name: Option<&Value>) -> Res<Value> {
        let t = v.map_or(Ok(String::new()), |v| self.text(v))?;
        let (n, t) = match t.trim().strip_suffix('>').and_then(|t| t.rsplit_once('<')) { Some((n, t)) => (n.trim().trim_matches('"').to_string(), t.trim().to_string()), None => (String::new(), t.trim().to_string()) };
        let n = match name { Some(v) => self.text(v)?, None => n };
        Ok(bag("ИнтернетПочтовыйАдрес", vec![("Адрес", Value::str(&t)), ("ОтображаемоеИмя", Value::str(&n)), ("Кодировка", Value::str("UTF-8"))]))
    }
    /// A value on its way into a property.
    pub(crate) fn mail_fit(&self, b: &Bag, prop: &str, v: Value) -> Res<Value> {
        Ok(match (b.shape.ru, prop) {
            ("ИнтернетПочтовоеСообщение", "Отправитель") => if as_bag(&v, "ИнтернетПочтовыйАдрес").is_some() { v } else { self.address(Some(&v), None)? },
            ("ИнтернетПочтовоеВложение", "Данные") if as_bag(&v, "ИнтернетПочтовоеСообщение").is_some() => v,
            ("ИнтернетПочта", "ТекущийПочтовыйЯщик") => { let n = self.text(&v)?; self.mail_with(b, |s| s.folder(&n))?; Value::str(&n) }
            ("ИнтернетПочтовоеВложение", "Данные") => bytes(self.bytes_of(&v)?.to_vec()),
            _ => v,
        })
    }
    pub(crate) fn mail_call(&self, _: &Rc<Obj>, b: &Bag, low: &str, a: &[Value]) -> Res<Option<Value>> {
        match b.shape.ru {
            "ИнтернетПочтовыеАдреса" | "ИнтернетПочтовыеВложения" | "ИнтернетТекстыПочтовогоСообщения" => return self.mail_items(b, low, a),
            "ИнтернетПочтовоеСообщение" => return Ok(Some(match low {
                "установитьполезаголовка" | "setfield" => { let n = self.text(need(a, 0)?)?; if !http::token(&n) { return Err("Недопустимое имя поля заголовка".into()) } let v = Value::str(&flat(&self.text(need(a, 1)?)?)); if let Value::Obj(m) = b.at("Поля") { if let Obj::Map(m) = &*m { map_put(&mut m.borrow_mut(), Value::str(&n), v) } } Value::Undefined }
                "получитьполезаголовка" | "getfield" => { let n = self.text(need(a, 0)?)?; self.fields(&b.at("Поля"))?.into_iter().find(|f| f.0.eq_ignore_ascii_case(&n)).map(|f| Value::str(&f.1)).map_or_else(|| self.mail_field(b, &n), |v| Ok(Some(v)))?.unwrap_or(Value::Undefined) }
                // texts are kept as they were given
                "обработатьтексты" | "processtexts" => Value::Undefined,
                "получитьисходныеданные" | "getsourcedata" => { let came = match &*b.body.borrow() { Body::Bytes(b) => Some(b.clone()), _ => None }; match came { Some(x) => Value::obj(Obj::Bytes(x)), None => bytes(self.letter(b)?.into_bytes()) } }
                "установитьисходныеданные" | "setsourcedata" => { self.mail_fill(b, Letter::new(self.bytes_of(need(a, 0)?)?.to_vec()), None, false)?; Value::Undefined }
                _ => return Ok(None),
            })),
            "ИнтернетПочта" => {}
            _ => return Ok(None),
        }
        let failed = |x: String| Exc::from(format!("Ошибка работы с Интернет: {x}"));
        Ok(Some(match low {
            "подключиться" | "logon" | "connect" => {
                let p = need(a, 0)?;
                let door = as_bag(p, "ИнтернетПочтовыйПрофиль").ok_or("Нужен ИнтернетПочтовыйПрофиль")?;
                let way = choice(said(a, 1), "ПротоколИнтернетПочты")?.unwrap_or("POP3");
                self.mail_off(b)?;
                let named = |way: &str, d: &Door, x: String| failed(format!("{way}, {}: {x}", d.host));
                let smtp = self.smtp_door(door)?;
                let before = if smtp.is_some() && truth(&door.at("POP3ПередSMTP"))? { Some(self.mail_door(door, false)?.ok_or_else(|| failed("не указан адрес сервера POP3".into()))?) } else { None };
                let inbox = if way == "SMTP" { None } else { self.mail_door(door, way == "IMAP")? };
                match (inbox, smtp) {
                    (None, None) => return Err(failed(format!("не указан адрес сервера {way}"))),
                    // letters go out only if a module sends some: a box can be read when there is no way out
                    (Some(d), smtp) => { let s = Inbox::enter(&d, way == "IMAP").map_err(|x| named(way, &d, x))?; *b.mail.borrow_mut() = Held { inbox: Some(s), smtp: smtp.map(|s| (before.filter(|_| way != "POP3"), s)) }; self.mail_sign(b) }
                    (None, Some(d)) => *b.link.borrow_mut() = Some(way_out(before.as_ref(), &d).map_err(failed)?),
                }
                b.put("Профиль", p.clone());
                Value::Undefined
            }
            "отключиться" | "logoff" | "disconnect" => { self.mail_off(b)?; Value::Undefined }
            "послать" | "send" => {
                let m = need(a, 0)?;
                let m = as_bag(m, "ИнтернетПочтовоеСообщение").ok_or("Нужно ИнтернетПочтовоеСообщение")?;
                match choice(said(a, 2), "ПротоколИнтернетПочты")? { Some("IMAP") => { self.mail_append(b, self.letter(m)?.into_bytes())?; return Ok(Some(new_map())) } Some("POP3") => return Err(failed("по POP3 письма не отправляются".into())), _ => {} }
                if b.link.borrow().is_none() { if let Some((before, d)) = &b.mail.borrow().smtp { *b.link.borrow_mut() = Some(way_out(before.as_ref(), d).map_err(failed)?) } }
                let mut l = b.link.borrow_mut().take().ok_or_else(|| failed("почта не подключена".into()))?;
                // the letter is composed first: a mistake in it leaves the connection as it was
                let ready = (|| -> Res<_> { let mut to: Vec<String> = vec![]; for n in &LISTS[..3] { for x in self.addresses(m, n)? { if !to.iter().any(|t| t.eq_ignore_ascii_case(&x.0)) { to.push(x.0) } } } if to.is_empty() { return Err(failed("у письма нет получателей".into())) } Ok((self.sender(m)?, to, self.letter(m)?, truth(&m.at("УведомитьОДоставке"))?)) })();
                let (from, to, text, notice) = match ready { Ok(x) => x, Err(x) => { *b.link.borrow_mut() = Some(l); return Err(x) } };
                l.r.get_mut().till = std::time::Instant::now() + ALL;
                let (refused, sent) = post(&mut l, &from, &to, &text, notice).map_err(failed)?;
                // it answers and may take the next letter
                *b.link.borrow_mut() = Some(l);
                if let Err(x) = sent { return Err(failed(x)) }
                let mut out = MapObj::default();
                for (n, t) in refused { map_put(&mut out, Value::str(&n), Value::str(&t)) }
                Value::obj(Obj::Map(RefCell::new(out)))
            }
            low => return self.mail_read(b, low, a),
        }))
    }
    /// How long one step may take.
    pub(crate) fn mail_wait(&self, p: &Bag) -> Res<Duration> { Ok(Duration::from_secs_f64(rust_decimal::prelude::ToPrimitive::to_f64(&crate::interp::num(&p.at("Таймаут"))?).filter(|w| *w > 0.0).unwrap_or(30.0).clamp(0.001, 3600.0))) }
    /// `None`: the profile has no server for letters that go out.
    fn smtp_door(&self, p: &Bag) -> Res<Option<Door>> {
        let text = |n: &str| self.text(&p.at(n));
        let host = text("АдресСервераSMTP")?;
        if host.trim().is_empty() { return Ok(None) }
        let token = truth(&p.at("АутентификацияПоТокену"))?;
        Ok(Some(Door {
            host: http::host(&host)?, port: u16::try_from(crate::interp::secs(&p.at("ПортSMTP"))?).map_err(|_| "Неверный порт SMTP")?, user: text("ПользовательSMTP")?, password: text(if token { "ТокенДоступа" } else { "ПарольSMTP" })?, token,
            ssl: truth(&p.at("ИспользоватьSSLSMTP"))?, safe: truth(&p.at("ТолькоЗащищеннаяАутентификацияSMTP"))?, how: choice(Some(&p.at("АутентификацияSMTP")).filter(|v| !matches!(v, Value::Undefined)), "СпособSMTPАутентификации")?.unwrap_or("").into(), wait: self.mail_wait(p)?,
        }))
    }
    /// Says goodbye to all servers.
    fn mail_off(&self, b: &Bag) -> Res<()> {
        if let Some(mut l) = b.link.borrow_mut().take() { l.r.get_mut().idle = Duration::from_secs(3); let _ = say(&mut l, "QUIT"); }
        let held = b.mail.take();
        match held.inbox { Some(s) => s.quit().map_err(|x| Exc::from(format!("Ошибка работы с Интернет: {x}"))), None => Ok(()) }
    }
    fn mail_items(&self, b: &Bag, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = |v: &Value| -> Res<usize> { match v { Value::Obj(o) => b.items.borrow().iter().position(|x| Rc::ptr_eq(x, o)).ok_or_else(|| "Элемента нет в коллекции".into()), v => idx(v).map(|i| i.min(usize::MAX - 1)) } };
        Ok(Some(match low {
            "количество" | "count" => Value::int(b.items.borrow().len() as i64),
            "очистить" | "clear" => { b.items.borrow_mut().clear(); Value::Undefined }
            "получить" | "get" => b.items.borrow().get(idx(need(a, 0)?)?).cloned().map(Value::Obj).ok_or("Индекс за границами")?,
            "удалить" | "delete" => { let i = at(need(a, 0)?)?; let mut l = b.items.borrow_mut(); if i >= l.len() { return Err("Индекс за границами".into()) } l.remove(i); Value::Undefined }
            "добавить" | "add" => {
                let v = need(a, 0)?;
                let new = match b.shape.ru {
                    "ИнтернетПочтовыеАдреса" => self.address(Some(v), said(a, 1))?,
                    "ИнтернетТекстыПочтовогоСообщения" => { let kind = choice(said(a, 1), "ТипТекстаПочтовогоСообщения")?.unwrap_or("ПростойТекст"); bag("ИнтернетТекстПочтовогоСообщения", vec![("Текст", Value::str(&self.text(v)?)), ("ТипТекста", Value::Sys("ТипТекстаПочтовогоСообщения".into(), kind.into())), ("Кодировка", Value::str("UTF-8"))]) }
                    _ => {
                        let (file, data) = match v { Value::Str(n) => (n.to_string(), { crate::allow::read(&**n)?; std::fs::read(&**n).map_err(|x| format!("{n}: {x}"))? }), v => (String::new(), self.bytes_of(v)?.to_vec()) };
                        let short = std::path::Path::new(&file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let name = said(a, 1).map_or(Ok(short), |v| self.text(v))?;
                        bag("ИнтернетПочтовоеВложение", vec![("Имя", Value::str(&name)), ("ИмяФайла", Value::str(&file)), ("Данные", bytes(data)), ("Идентификатор", Value::str("")), ("ТипСодержимого", Value::str("")), ("Кодировка", Value::str(""))])
                    }
                };
                if let Value::Obj(o) = &new { b.items.borrow_mut().push(o.clone()) }
                new
            }
            _ => return Ok(None),
        }))
    }
    /// Checked addresses of a list with the names for people.
    fn addresses(&self, m: &Bag, list: &str) -> Res<Vec<(String, String)>> {
        let l = m.at(list);
        let Some(l) = as_bag(&l, "ИнтернетПочтовыеАдреса") else { return Ok(vec![]) };
        let all = l.items.borrow().clone();
        all.into_iter().map(|x| { let x = Value::Obj(x); let b = as_bag(&x, "ИнтернетПочтовыйАдрес").ok_or("Нужен ИнтернетПочтовыйАдрес")?; Ok((address(&self.text(&b.at("Адрес"))?).map_err(|x| Exc::from(format!("Ошибка работы с Интернет: {x}")))?, self.text(&b.at("ОтображаемоеИмя"))?)) }).collect()
    }
    fn sender(&self, m: &Bag) -> Res<String> {
        let v = m.at("Отправитель");
        let b = as_bag(&v, "ИнтернетПочтовыйАдрес").ok_or("У письма нет отправителя")?;
        Ok(address(&self.text(&b.at("Адрес"))?).map_err(|x| format!("Ошибка работы с Интернет: отправитель: {x}"))?)
    }
    /// The letter as it goes over the net. Gives it its number.
    fn letter(&self, m: &Bag) -> Res<String> {
        let from = self.sender(m)?;
        let text = |n: &str| self.text(&m.at(n));
        let who = |(a, n): &(String, String)| if n.trim().is_empty() { a.clone() } else { let n = flat(n); let w = word(&n); format!("{} <{a}>", if w == n { format!("\"{}\"", n.replace('\\', "\\\\").replace('"', "\\\"")) } else { w }) };
        let list = |n: &str| -> Res<String> { Ok(self.addresses(m, n)?.iter().map(who).collect::<Vec<_>>().join(",\r\n ")) };
        let mut name = text("ИмяОтправителя")?;
        if name.trim().is_empty() { name = as_bag(&m.at("Отправитель"), "ИнтернетПочтовыйАдрес").map_or(Ok(String::new()), |b| self.text(&b.at("ОтображаемоеИмя")))? }
        let id = format!("{}@{}", chance()?, from.rsplit('@').next().unwrap_or("localhost"));
        let sender = who(&(from.clone(), name));
        let mut h: Vec<(String, String)> = vec![("Date".into(), crate::service::date().replace("GMT", "+0000")), ("From".into(), sender.clone())];
        let mut put = |n: &str, v: String| if !v.is_empty() { h.push((n.into(), v)) };
        for (n, l) in [("Reply-To", "ОбратныйАдрес"), ("To", "Получатели"), ("Cc", "Копии")] { put(n, list(l)?) }
        put("Subject", word(&text("Тема")?));
        put("Message-ID", format!("<{id}>"));
        put("Organization", word(&text("Организация")?));
        put("Keywords", word(&text("Категории")?));
        match &m.at("Важность") { Value::Sys(_, x) => match &**x { "Высокая" | "Наивысшая" => { put("Importance", "high".into()); put("X-Priority", if &**x == "Высокая" { "2" } else { "1" }.into()) } "Низкая" | "Наименьшая" => { put("Importance", "low".into()); put("X-Priority", if &**x == "Низкая" { "4" } else { "5" }.into()) } _ => {} }, _ => {} }
        if truth(&m.at("УведомитьОПрочтении"))? { let to = list("АдресаУведомленияОПрочтении")?; put("Disposition-Notification-To", if to.is_empty() { sender } else { to }) }
        for (n, v) in self.fields(&m.at("Поля"))? {
            // who gets a blind copy stays between us and the server; what the letter is made of is ours to say
            if !http::token(&n) || n.eq_ignore_ascii_case("Bcc") || n.eq_ignore_ascii_case("MIME-Version") || n.to_ascii_lowercase().starts_with("content-") { continue }
            h.retain(|x| !x.0.eq_ignore_ascii_case(&n));
            h.push((n, word(&v)));
        }
        let mut texts = vec![];
        for x in as_bag(&m.at("Тексты"), "ИнтернетТекстыПочтовогоСообщения").map(|b| b.items.borrow().clone()).unwrap_or_default() {
            let x = Value::Obj(x);
            let Some(b) = as_bag(&x, "ИнтернетТекстПочтовогоСообщения") else { continue };
            let (rank, kind) = match &b.at("ТипТекста") { Value::Sys(_, k) if &**k == "HTML" => (2, "html"), Value::Sys(_, k) if &**k == "РазмеченныйТекст" => (1, "richtext"), _ => (0, "plain") };
            texts.push((rank, format!("Content-Type: text/{kind}; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}", wrapped(self.text(&b.at("Текст"))?.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes()))));
        }
        // the last one is what a reader shows if he can
        texts.sort_by_key(|t| t.0);
        if texts.is_empty() { texts.push((0, "Content-Type: text/plain; charset=utf-8\r\n\r\n\r\n".into())) }
        let (mut inside, mut beside) = (vec![], vec![]);
        for x in as_bag(&m.at("Вложения"), "ИнтернетПочтовыеВложения").map(|b| b.items.borrow().clone()).unwrap_or_default() {
            let x = Value::Obj(x);
            let Some(b) = as_bag(&x, "ИнтернетПочтовоеВложение") else { continue };
            let s = |n: &str| self.text(&b.at(n));
            let (name, cid, kind) = (flat(&s("Имя")?), flat(&s("Идентификатор")?), flat(&s("ТипСодержимого")?));
            let good = |k: &str| { let (a, b) = k.split(';').next().unwrap_or("").trim().split_once('/').unwrap_or(("", "")); http::token(a) && http::token(b) && k.is_ascii() && !a.eq_ignore_ascii_case("multipart") };
            let kind = if good(&kind) { kind } else { kind_of(&name).into() };
            let cid: String = cid.trim_matches(['<', '>']).chars().filter(|c| c.is_ascii_graphic() && !"<>".contains(*c)).take(200).collect();
            // a letter inside goes as it has come, as a file: base64 is not for `message/rfc822`
            let data = b.at("Данные");
            let inner = as_bag(&data, "ИнтернетПочтовоеСообщение").map(|m| match &*m.body.borrow() { Body::Bytes(b) => Ok(b.clone()), _ => Err(Exc::from("Во вложение можно поместить только полученное письмо")) }).transpose()?;
            let (kind, name) = if inner.is_some() || kind.to_ascii_lowercase().starts_with("message/") { ("application/octet-stream".to_string(), if name.is_empty() { "message.eml".into() } else { name }) } else { (kind, name) };
            let data = match inner { Some(b) => b, None => self.bytes_of(&data)? };
            let head = format!("Content-Type: {kind}{}\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: {}{}\r\n", param("name", &name), if cid.is_empty() { "attachment" } else { "inline" }, param("filename", &name));
            if cid.is_empty() { beside.push(format!("{head}\r\n{}", wrapped(&data))) } else { inside.push(format!("{head}Content-ID: <{cid}>\r\n\r\n{}", wrapped(&data))) }
        }
        let mut body = joined("alternative", texts.into_iter().map(|t| t.1).collect())?;
        if !inside.is_empty() { inside.insert(0, body); body = joined("related", inside)? }
        if !beside.is_empty() { beside.insert(0, body); body = joined("mixed", beside)? }
        m.put("ИдентификаторСообщения", Value::str(&id));
        Ok(h.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect::<String>() + "MIME-Version: 1.0\r\n" + &body)
    }
}
/// A connection for letters that go out. `before`: a server that wants to see the box opened first.
fn way_out(before: Option<&Door>, d: &Door) -> R<Link> {
    if let Some(p) = before { let _ = Inbox::enter(p, false).map_err(|x| format!("POP3, {}: {x}", p.host))?.quit(); }
    enter(d).map_err(|x| format!("{}: {x}", d.host))
}
/// `Err` outside: the connection is lost. Those whom the server has refused, and whether the letter went to the rest.
type Sent = (Vec<(String, String)>, R<()>);
fn post(l: &mut Link, from: &str, to: &[String], text: &str, notice: bool) -> R<Sent> {
    let notice = notice && hello(l)?.iter().any(|c| c == "DSN");
    let bad = |n: u16, a: &[String]| format!("{n} {}", a.join(" "));
    let (n, a) = say(l, &format!("MAIL FROM:<{from}>"))?;
    if n >= 300 { let _ = say(l, "RSET")?; return Ok((vec![], Err(format!("сервер не принял отправителя: {}", bad(n, &a))))) }
    let mut refused = vec![];
    for t in to { let (n, a) = say(l, &format!("RCPT TO:<{t}>{}", if notice { " NOTIFY=SUCCESS,FAILURE" } else { "" }))?; if n >= 300 { refused.push((t.clone(), bad(n, &a))) } }
    if refused.len() == to.len() { let _ = say(l, "RSET")?; let why = format!("сервер не принял получателей: {}", refused.iter().map(|r| format!("{}: {}", r.0, r.1)).collect::<Vec<_>>().join("; ")); return Ok((refused, Err(why))) }
    let (n, a) = say(l, "DATA")?;
    if n != 354 { let _ = say(l, "RSET")?; return Ok((refused, Err(format!("сервер не принял письмо: {}", bad(n, &a))))) }
    // a line that begins with a dot would end the letter
    let mut b = Vec::with_capacity(text.len() + 16);
    for x in text.split_inclusive("\r\n") { if x.starts_with('.') { b.push(b'.') } b.extend(x.as_bytes()) }
    if !b.ends_with(b"\r\n") { b.extend(b"\r\n") }
    b.extend(b".");
    let c = l.r.get_mut();
    for p in b.chunks(64 << 10) { c.write_all(p).map_err(|x| http::why(&x))? }
    let (n, a) = say(l, "")?;
    Ok((refused, if n < 300 { Ok(()) } else { Err(format!("сервер не принял письмо: {}", bad(n, &a))) }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heads_of_letters() {
        assert_eq!(word("Hello"), "Hello");
        assert_eq!(word("Счёт\r\nBcc: x@example.ru"), format!("=?UTF-8?B?{}?=", base64("Счёт  Bcc: x@example.ru".as_bytes())));
        let long = word(&"Ж".repeat(100));
        assert!(long.split("\r\n ").all(|l| l.len() <= 75) && long.split("\r\n ").count() == 5);
        assert_eq!(address(" Ivan@Почта.example.ru ").unwrap(), "Ivan@xn--80a1acny.example.ru");
        for t in ["", "a", "@example.ru", "a@", "a b@example.ru", "a@example.ru>\r\nRCPT TO:<b", "a@b@example.ru", "имя@example.ru", "a@example.ru,b@example.ru"] { assert!(address(t).is_err(), "{t:?}") }
        assert_eq!(param("name", "a \"b\".txt"), ";\r\n name=\"a \\\"b\\\".txt\"");
        assert_eq!(param("filename", "ю.txt"), ";\r\n filename*=UTF-8''%D1%8E.txt");
        assert!(param("filename", &"ю".repeat(30)).contains(";\r\n filename*1*=%D1"));
    }
    #[test]
    fn sum_of_a_password() { assert_eq!(hmac(b"tanstaaftanstaaf", b"<1896.697170952@postoffice.reston.mci.net>"), "b913a602c7eda7a495b4e6e7334d3890") }
}
