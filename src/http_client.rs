//! `HTTPСоединение`, `HTTPЗапрос`, `HTTPОтвет`, `ИнтернетПрокси`, `ЗащищенноеСоединениеOpenSSL`: requests to other servers.
//! As in 1C an answer with a redirect is an answer: nobody goes there by himself. Unlike 1C a server's certificate is always checked,
//! and without `Таймаут` one step waits three minutes and not for ever. An answer packed with gzip is given unpacked, without the fields that spoke of it.
//! Passwords and addresses of resources (they may hold keys) are never in the text of an error.
use crate::files::{decode, encode, head as mark, Code};
use crate::http::{self, Link, Size};
use crate::http2;
use crate::interp::{map_put, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::objects::{MapObj, Obj};
use crate::raw::Stream;
use crate::value::Value;
use crate::wire::{as_bag, bag, choice, list, obj, said, Bag, Body, Thing};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
const WAIT: u64 = 180;
/// The whole exchange, a big file too.
const ALL: Duration = Duration::from_secs(4 * 3600);
/// `REGISTR_HTTP_LIMIT`: megabytes of an answer.
fn limit(file: bool) -> u64 { std::env::var("REGISTR_HTTP_LIMIT").ok().and_then(|s| s.trim().parse::<u64>().ok()).map_or(if file { 64 << 30 } else { 512 << 20 }, |m| m.saturating_mul(1 << 20)) }
struct Proxy { host: String, port: u16, user: String, password: String }
impl Proxy { fn field(&self) -> Option<String> { (!self.user.is_empty()).then(|| basic(&self.user, &self.password)) } }
pub(crate) fn basic(user: &str, password: &str) -> String { format!("Basic {}", crate::picture::base64(format!("{user}:{password}").as_bytes())) }
/// One request, ready to go. `secure`: whose certificates are trusted.
struct Order<'a> { host: String, port: u16, secure: Option<(Option<String>, Option<String>)>, proxy: Option<Proxy>, idle: Duration, method: &'a str, target: String, fields: Vec<(String, String)>, body: &'a Body, out: Option<String>, /** Bytes of the answer, when it is not a module that asks. */ max: Option<u64>, /** When the whole exchange must be over. */ till: Option<Instant> }
struct Answer { code: u16, fields: Vec<(String, String)>, body: Body }

/// Bytes of a body to be sent and how many there are.
fn opened(b: &Body) -> R<(Box<dyn Read>, u64)> {
    Ok(match b {
        Body::None => (Box::new(std::io::empty()), 0),
        Body::Bytes(b) => (Box::new(std::io::Cursor::new(b.to_vec())), b.len() as u64),
        Body::File(n) => { crate::allow::read(n)?; let f = std::fs::File::open(n).map_err(|x| format!("{n}: {x}"))?; let size = f.metadata().map_err(|x| format!("{n}: {x}"))?.len(); (Box::new(f.take(size)), size) }
        Body::Stream(_) => { let d = whole(b)?; let n = d.len() as u64; (Box::new(std::io::Cursor::new(d.to_vec())), n) }
    })
}
/// A body in memory.
pub(crate) fn whole(b: &Body) -> R<Rc<Vec<u8>>> {
    Ok(match b {
        Body::None => Default::default(), Body::Bytes(b) => b.clone(),
        Body::File(n) => Rc::new(std::fs::read(n).map_err(|x| format!("{n}: {x}"))?),
        Body::Stream(s) => s.all()?,
    })
}
fn opens(o: &Order) -> R<Link> { opens_as(o, None) }
/// `speak`: the protocol to agree upon under TLS.
fn opens_as(o: &Order, speak: Option<&[u8]>) -> R<Link> {
    let all = o.till.map_or(ALL, |t| t.saturating_duration_since(Instant::now()));
    let c = match &o.proxy { Some(p) => http::connect(&p.host, p.port, o.idle, all).map_err(|x| format!("прокси: {x}"))?, None => http::connect(&o.host, o.port, o.idle, all)? };
    let Some((roots, client)) = &o.secure else { return Ok(Link::new(c, String::new())) };
    let c = match &o.proxy {
        None => c,
        Some(p) => {
            // a tunnel: the proxy sees only the name of the server
            let mut c = c;
            let to = format!("{}:{}", o.host, o.port);
            let own = p.field().map(|f| format!("Proxy-Authorization: {f}\r\n")).unwrap_or_default();
            let bad = |x: std::io::Error| format!("прокси: {}", http::why(&x));
            c.write_all(format!("CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n{own}\r\n").as_bytes()).map_err(bad)?;
            // one byte at a time: nothing of what follows may be taken
            let mut r = std::io::BufReader::with_capacity(1, c);
            let h = http::read_head(&mut r).map_err(bad)?.ok_or("прокси: соединение закрыто")?;
            match code_of(&h.first) { Some(200..=299) => {} Some(n) => return Err(format!("прокси не соединил с сервером: код {n}")), None => return Err("прокси: непонятный ответ".into()) }
            r.into_inner()
        }
    };
    let mut trust = http::trust(roots.as_deref(), client.as_deref())?;
    if let Some(p) = speak { std::sync::Arc::make_mut(&mut trust).alpn_protocols = vec![p.to_vec()] }
    Ok(Link::new(c.secure(&o.host, trust)?, String::new()))
}
fn code_of(first: &str) -> Option<u16> { let mut p = first.split_whitespace(); p.next().filter(|v| v.starts_with("HTTP/1."))?; p.next().filter(|c| c.len() == 3)?.parse().ok().filter(|c| (100..=999).contains(c)) }
/// Why a request failed, and whether the server has said nothing yet.
struct Fault(String, bool);
fn talk(l: &mut Link, o: &Order) -> Result<(Answer, bool), Fault> {
    let quiet = |x: std::io::Error| Fault(http::why(&x), !matches!(x.kind(), std::io::ErrorKind::TimedOut));
    let (mut body, size) = opened(o.body).map_err(|x| Fault(x, false))?;
    // what the platform itself asks for is short
    l.r.get_mut().till = o.till.unwrap_or_else(|| Instant::now() + if o.max.is_some() && o.out.is_none() { Duration::from_secs(600) } else { ALL });
    l.r.get_mut().idle = o.idle;
    let port = if o.port == if o.secure.is_some() { 443 } else { 80 } { String::new() } else { format!(":{}", o.port) };
    // to a proxy without a tunnel the whole address is said
    let target = if o.proxy.is_some() && o.secure.is_none() { format!("http://{}{port}{}", o.host, o.target) } else { o.target.clone() };
    let mut h = format!("{} {target} HTTP/1.1\r\n", o.method);
    let has = |n: &str| o.fields.iter().any(|f| f.0.eq_ignore_ascii_case(n));
    if !has("Host") { h += &format!("Host: {}{port}\r\n", o.host) }
    if !has("User-Agent") { h += concat!("User-Agent: Registr/", env!("CARGO_PKG_VERSION"), "\r\n") }
    if let Some(p) = o.proxy.as_ref().filter(|_| o.secure.is_none()).and_then(Proxy::field) { h += &format!("Proxy-Authorization: {p}\r\n") }
    for (n, v) in &o.fields { h += &format!("{n}: {v}\r\n") }
    if size > 0 || matches!(o.method, "POST" | "PUT" | "PATCH") { h += &format!("Content-Length: {size}\r\n") }
    h += "\r\n";
    let sent = (|| -> std::io::Result<()> {
        let c = l.r.get_mut();
        c.write_all(h.as_bytes())?;
        let (mut b, mut left) = (vec![0; 64 << 10], size);
        while left > 0 { let n = body.read(&mut b)?; if n == 0 { return Err(std::io::Error::other("файл тела запроса стал короче")) } c.write_all(&b[..n])?; left -= n as u64 }
        c.flush()
    })();
    // a server that does not want the body may answer before it has it
    let whole_sent = sent.is_ok();
    if let Err(x) = sent { let gone = matches!(x.kind(), std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted); if !gone { return Err(Fault(http::why(&x), false)) } }
    let head = loop {
        let h = http::read_head(&mut l.r).map_err(quiet)?.ok_or_else(|| Fault("сервер закрыл соединение, не ответив".into(), true))?;
        let Some(code) = code_of(&h.first) else { return Err(Fault("ответ сервера не похож на HTTP".into(), false)) };
        // «go on» and the like come before the answer itself
        if (100..200).contains(&code) && code != 101 { continue }
        break (code, h)
    };
    let (code, h) = head;
    let lost = |x: std::io::Error| Fault(http::why(&x), false);
    let none = o.method == "HEAD" || matches!(code, 101 | 204 | 304);
    let size = if none { Size::Exact(0) } else { http::size(&h).map_err(lost)?.unwrap_or(Size::Close) };
    let coded = !none && (h.says("Content-Encoding", "gzip") || h.says("Content-Encoding", "x-gzip") || h.says("Content-Encoding", "deflate")) && h.all("Content-Encoding").count() == 1;
    let mut fields = h.fields.clone();
    let max = o.max.unwrap_or_else(|| limit(o.out.is_some() && !coded));
    let keep = |n: &str, d: &[u8]| std::fs::write(n, d).map_err(|x| Fault(format!("{n}: {x}"), false));
    let body = match &o.out {
        Some(n) if !coded => {
            let f = std::fs::File::create(n).map_err(|x| Fault(format!("{n}: {x}"), false))?;
            let mut f = std::io::BufWriter::new(f);
            let r = http::read_body(&mut l.r, size, max, |b| f.write_all(b)).and_then(|_| f.flush());
            // half of a file looks like a whole one
            if let Err(x) = r { drop(f); let _ = std::fs::remove_file(n); return Err(lost(x)) }
            Body::File(n.clone())
        }
        out => {
            let mut d = vec![];
            http::read_body(&mut l.r, size, max, |b| { d.extend(b); Ok(()) }).map_err(lost)?;
            if coded {
                let r = if d.starts_with(&[0x1F, 0x8B]) { crate::zlib::gunzip(&d, max as usize) } else { crate::zlib::unpack(&d, max as usize) };
                match r {
                    Ok(x) => { d = x; fields.retain(|f| !f.0.eq_ignore_ascii_case("Content-Encoding") && !f.0.eq_ignore_ascii_case("Content-Length")) }
                    Err(x) if x == crate::zlib::LONG => return Err(Fault(http::LONG.into(), false)),
                    // it was not packed as was said: the module gets it as it came
                    Err(_) => {}
                }
            }
            match out { Some(n) => { keep(n, &d)?; Body::File(n.clone()) } None => Body::Bytes(Rc::new(d)) }
        }
    };
    let stays = h.first.starts_with("HTTP/1.1") && size != Size::Close && code != 101 && !h.says("Connection", "close") && !o.fields.iter().any(|f| f.0.eq_ignore_ascii_case("Connection") && f.1.eq_ignore_ascii_case("close")) && whole_sent;
    l.since = Instant::now();
    Ok((Answer { code, fields, body }, stays))
}
fn exchange(slot: &RefCell<Option<Link>>, o: &Order) -> R<Answer> { exchange_by(slot, o, matches!(o.method, "GET" | "HEAD" | "PUT" | "DELETE" | "OPTIONS")) }
/// `twice`: nothing is spoiled when the server gets the request two times.
fn exchange_by(slot: &RefCell<Option<Link>>, o: &Order, twice: bool) -> R<Answer> {
    let old = slot.borrow_mut().take().filter(Link::fresh);
    let mut again = old.is_some() && twice;
    crate::allow::net(&o.host, o.port)?;
    if let Some(f) = &o.out { crate::allow::write(f)? }
    if let Some((roots, client)) = &o.secure { for f in roots.iter().chain(client) { crate::allow::read(f)? } }
    let mut l = match old { Some(l) => l, None => opens(o)? };
    loop {
        match talk(&mut l, o) {
            Ok((a, stays)) => { if stays { *slot.borrow_mut() = Some(l) } return Ok(a) }
            // the server has closed a connection that was idle just now; what changes nothing twice is asked again
            Err(Fault(_, true)) if again => { again = false; l = opens(o)? }
            Err(Fault(x, _)) => return Err(x),
        }
    }
}
/// The parts of an address: whether it is `https`, the host, the port, the rest. Plain `http` is only for this computer; a name with a password in it is refused.
pub(crate) fn address(url: &str) -> R<(bool, String, u16, String)> {
    let bad = |x: &str| format!("Неверный адрес «{}»: {x}", url.split('?').next().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>());
    let (kind, rest) = url.split_once("://").ok_or_else(|| bad("нужен https://"))?;
    let secure = match kind { "https" => true, "http" => false, _ => return Err(bad("нужен https://")) };
    if url.contains(|c: char| c.is_whitespace() || c.is_control() || !c.is_ascii()) || url.contains('#') { return Err(bad("недопустимый знак")) }
    let (at, path) = rest.find(['/', '?']).map_or((rest, ""), |k| rest.split_at(k));
    if at.contains('@') { return Err(bad("имя и пароль в адресе не разрешены")) }
    let (h, p) = match at.rsplit_once(':') { Some((h, p)) if !p.ends_with(']') => (h, p.parse().ok().filter(|p| *p > 0).ok_or_else(|| bad("порт"))?), _ => (at, if secure { 443 } else { 80 }) };
    let h = http::host(h)?;
    if !secure && !local(&h) { return Err(bad("без шифрования (http) можно только к этому компьютеру")) }
    Ok((secure, h, p, if path.starts_with('/') { path.into() } else { format!("/{path}") }))
}
/// One request of the platform itself, in any thread: the code and the body, no longer than a megabyte. Nobody goes where a redirect leads.
pub(crate) fn fetch(method: &str, url: &str, fields: Vec<(String, String)>, body: Vec<u8>) -> R<(u16, Vec<u8>)> { fetch_within(method, url, fields, body, Duration::from_secs(15), 1 << 20) }
/// The same for a server that may think for as long as `idle`; `max`: bytes of the answer.
pub(crate) fn fetch_within(method: &str, url: &str, mut fields: Vec<(String, String)>, body: Vec<u8>, idle: Duration, max: u64) -> R<(u16, Vec<u8>)> {
    let (secure, host, port, target) = address(url)?;
    fields.push(("Accept".into(), "application/json".into()));
    let body = Body::Bytes(Rc::new(body));
    let o = Order { proxy: system_proxy(&host, secure), host, port, secure: secure.then_some((None, None)), idle, method, target, fields, body: &body, out: None, max: Some(max), till: None };
    let a = exchange(&RefCell::new(None), &o).map_err(|x| format!("{}: {x}", o.host))?;
    Ok((a.code, whole(&a.body)?.to_vec()))
}
/// Gives a message to its receiver, who may think it over for two minutes: the code of the answer. `slot`: the connection, for the next message to the same address.
/// A message has an id, by which the receiver knows it: so when the server has closed an old connection, it goes once more by a new one.
pub(crate) fn deliver(slot: &RefCell<Option<Link>>, url: &str, fields: Vec<(String, String)>, body: Vec<u8>) -> R<u16> {
    let (secure, host, port, target) = address(url)?;
    let body = Body::Bytes(Rc::new(body));
    let o = Order { proxy: system_proxy(&host, secure), host, port, secure: secure.then_some((None, None)), idle: Duration::from_secs(120), method: "POST", target, fields, body: &body, out: None, max: Some(1 << 20), till: None };
    exchange_by(slot, &o, true).map(|a| a.code).map_err(|x| format!("{}: {x}", o.host))
}
/// One call of a method: the code, the fields and the body of the answer; all of it is over by `till`. `slot`: the connection, for the next call to the same server.
pub(crate) fn call(slot: &RefCell<Option<Link>>, url: &str, fields: Vec<(String, String)>, body: Vec<u8>, till: Instant) -> R<(u16, Vec<(String, String)>, Rc<Vec<u8>>)> {
    let (secure, host, port, target) = address(url)?;
    let body = Body::Bytes(Rc::new(body));
    let idle = till.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
    let o = Order { proxy: system_proxy(&host, secure), host, port, secure: secure.then_some((None, None)), idle, method: "POST", target, fields, body: &body, out: None, max: Some(limit(false)), till: Some(till) };
    let a = exchange(slot, &o).map_err(|x| format!("{}: {x}", o.host))?;
    Ok((a.code, a.fields, whole(&a.body)?))
}
/// One call by HTTP/2: `more` are fields besides those of the protocol. The faults of a call are told apart, those of a connection are only words.
pub(crate) fn call2(slot: &RefCell<Option<http2::Client>>, url: &str, more: &[(String, String)], body: &[u8], till: Instant, take: &mut dyn FnMut(&mut http2::Answer) -> bool) -> Result<http2::Answer, http2::Fault> {
    use http2::Fault;
    let (secure, host, port, target) = address(url).map_err(Fault::Net)?;
    let told = |x: String| Fault::Net(format!("{host}: {x}"));
    let open = || -> Result<http2::Client, Fault> {
        crate::allow::net(&host, port).map_err(Fault::Net)?;
        let idle = till.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        let o = Order { proxy: if secure { system_proxy(&host, true) } else { None }, host: host.clone(), port, secure: secure.then_some((None, None)), idle, method: "POST", target: String::new(), fields: vec![], body: &Body::None, out: None, max: None, till: Some(till) };
        let c = opens_as(&o, Some(b"h2")).map_err(told)?.r.into_inner();
        if secure && !c.speaks(b"h2") { return Err(told("сервер не говорит HTTP/2".into())) }
        Ok(http2::Client::new(c))
    };
    let at = if port == if secure { 443 } else { 80 } { host.clone() } else { format!("{host}:{port}") };
    let mut fields: Vec<(String, String)> = [(":method", "POST"), (":scheme", if secure { "https" } else { "http" }), (":path", &target), (":authority", &at)].map(|f| (f.0.into(), f.1.into())).into();
    fields.extend(more.iter().cloned());
    let old = slot.borrow_mut().take();
    let mut again = true;
    let mut c = match old { Some(mut c) => if c.ready() { c } else { open()? }, None => open()? };
    loop {
        match c.call(&fields, body, limit(false), till, take) {
            Err(Fault::Again(_)) if again => { again = false; c = open()? }
            Err(Fault::Net(x)) => return Err(told(x)),
            r => { *slot.borrow_mut() = Some(c); return r }
        }
    }
}
/// The same with the body of the answer in a file, no longer than `max`; what is not 200 leaves no file.
pub(crate) fn fetch_file(url: &str, fields: Vec<(String, String)>, to: &std::path::Path, max: u64) -> R<u16> {
    let (secure, host, port, target) = address(url)?;
    let to = to.to_string_lossy().into_owned();
    let o = Order { proxy: system_proxy(&host, secure), host, port, secure: secure.then_some((None, None)), idle: Duration::from_secs(60), method: "GET", target, fields, body: &Body::None, out: Some(to.clone()), max: Some(max), till: None };
    let a = exchange(&RefCell::new(None), &o).map_err(|x| format!("{}: {x}", o.host))?;
    if a.code != 200 { let _ = std::fs::remove_file(&to); }
    Ok(a.code)
}
fn local(host: &str) -> bool { let h = host.trim_matches(['[', ']']); h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback()) }
/// What the variables of the system say, as other programs read them.
fn system_proxy(host: &str, secure: bool) -> Option<Proxy> {
    let var = |n: &str| std::env::var(n).or_else(|_| std::env::var(n.to_uppercase())).ok().filter(|v| !v.trim().is_empty());
    if local(host) || var("no_proxy").is_some_and(|l| l.split(',').map(|x| x.trim().trim_start_matches('.').to_lowercase()).any(|x| x == "*" || !x.is_empty() && (host == x || host.ends_with(&format!(".{x}"))))) { return None }
    let v = var(if secure { "https_proxy" } else { "http_proxy" })?;
    let v = v.trim().split_once("://").map_or(v.trim(), |x| x.1).trim_end_matches('/').to_string();
    let (who, at) = v.rsplit_once('@').map_or(("", &*v), |x| x);
    let (user, password) = who.split_once(':').unwrap_or((who, ""));
    let plain = |t: &str| String::from_utf8_lossy(&http::unpercent(t, false)).into_owned();
    let (h, p) = at.rsplit_once(':').filter(|x| x.1.bytes().all(|b| b.is_ascii_digit())).unwrap_or((at, "3128"));
    Some(Proxy { host: http::host(h).ok()?, port: p.parse().ok()?, user: plain(user), password: plain(password) })
}
fn text_code(kind: Option<&str>) -> Code {
    let set = kind.and_then(|k| k.split(';').skip(1).find_map(|p| p.trim().split_once('=').filter(|x| x.0.trim().eq_ignore_ascii_case("charset")).map(|x| x.1.trim().trim_matches('"').to_string())));
    set.and_then(|s| crate::files::code_named(&s)).unwrap_or(Code::Utf8)
}
pub(crate) fn map(v: &[(String, String)]) -> MapObj {
    let mut m = MapObj::default();
    for (n, x) in v {
        let k = Value::str(n);
        // fields that come twice are one list (RFC 9110, 5.3)
        let old = m.index.get(&crate::objects::Key::of(&k)).and_then(|i| m.items[*i].as_ref()).map(|x| x.1.text());
        map_put(&mut m, k, Value::str(&old.map_or_else(|| x.clone(), |o| format!("{o}, {x}"))));
    }
    m
}
pub(crate) fn new_map() -> Value { Value::obj(Obj::Map(Default::default())) }
/// `ПолучитьТелоКак…` and `УстановитьТелоИз…` of requests and answers on both sides.
pub(crate) fn body_call(i: &Interp, b: &Bag, low: &str, a: &[Value]) -> Res<Option<Value>> {
    // what the platform made is only read
    let mine = matches!(b.shape.ru, "HTTPЗапрос" | "HTTPСервисОтвет" | "СообщениеСервисаИнтеграции");
    if !mine && !matches!(b.shape.ru, "HTTPОтвет" | "HTTPСервисЗапрос") { return Ok(None) }
    let set = |x: Body| -> Res<Option<Value>> { *b.body.borrow_mut() = x; Ok(Some(Value::Undefined)) };
    Ok(Some(match low {
        "установитьтелоизстроки" | "setbodyfromstring" if mine => {
            let code = i.code(said(a, 1))?;
            let mut d = match choice(said(a, 2), "ИспользованиеByteOrderMark")? { Some("Использовать") => mark(if code == Code::Utf8Bare { Code::Utf8 } else { code }).to_vec(), Some("НеИспользовать") => vec![], _ if code == Code::Utf16 => mark(code).to_vec(), _ => vec![] };
            d.extend(encode(&i.text(need(a, 0)?)?, code));
            return set(Body::Bytes(Rc::new(d)))
        }
        "установитьтелоиздвоичныхданных" | "setbodyfrombinarydata" if mine => return set(Body::Bytes(i.bytes_of(need(a, 0)?)?)),
        "установитьимяфайлатела" | "setbodyfilename" if mine => { let n = i.text(need(a, 0)?)?; crate::allow::read(&n)?; if !std::path::Path::new(&n).is_file() { return Err(format!("{n}: нет такого файла").into()) } return set(Body::File(n)) }
        "добавитьтокендоступа" | "addaccesstoken" if b.is("HTTPЗапрос") => { i.add_token(&b.at("Заголовки"), need(a, 0)?)?; Value::Undefined }
        "получитьтелокакпоток" | "getbodyasstream" if mine => { let old = b.body.borrow().clone(); let s = match old { Body::Stream(s) => s, x => { let s = Rc::new(Stream::lasting(whole(&x)?.to_vec())); *b.body.borrow_mut() = Body::Stream(s.clone()); s } }; Value::obj(obj(Thing::Stream(s))) }
        "получитьтелокакпоток" | "getbodyasstream" => { let s = match &*b.body.borrow() { Body::File(n) => Stream::open(n)?, x => Stream::shared(whole(x)?) }; Value::obj(obj(Thing::Stream(Rc::new(s)))) }
        "получитьтелокакдвоичныеданные" | "getbodyasbinarydata" => Value::obj(Obj::Bytes(whole(&b.body.borrow())?)),
        "получитьтелокакстроку" | "getbodyasstring" => {
            let code = match said(a, 0) { Some(v) => i.code(Some(v))?, None => text_code(i.fields(&b.at("Заголовки"))?.iter().find(|f| f.0.eq_ignore_ascii_case("Content-Type")).map(|f| &*f.1)) };
            Value::str(&decode(&whole(&b.body.borrow())?, code))
        }
        "получитьимяфайлатела" | "getbodyfilename" => match &*b.body.borrow() { Body::File(n) => Value::str(n), _ => Value::Undefined },
        _ => return Ok(None),
    }))
}
impl Interp {
    /// `Заголовки` as pairs. A name or a value that would break the message is refused.
    pub(crate) fn fields(&self, v: &Value) -> Res<Vec<(String, String)>> {
        let mut out = vec![];
        if matches!(v, Value::Undefined) { return Ok(out) }
        for k in 0.. {
            let Some(x) = self.nth(v, k).map_err(|_| Exc::from("Заголовки: нужно Соответствие"))? else { break };
            let (n, v) = (self.text(&self.get(&x, "ключ")?)?, self.text(&self.get(&x, "значение")?)?);
            if !http::token(&n) || v.contains(['\r', '\n', '\0']) { return Err(format!("Недопустимый заголовок HTTP: «{}»", n.chars().filter(|c| !c.is_control()).collect::<String>()).into()) }
            out.push((n, v));
        }
        Ok(out)
    }
    pub(crate) fn http_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        let or = |i: usize, d: Value| said(a, i).cloned().unwrap_or(d);
        let file = |kind: &str| -> Res<Bag> { Ok(Bag::new(kind, vec![("ИмяФайла", Value::str(&self.text(need(a, 0)?)?)), ("Пароль", or(1, Value::str("")))])) };
        Ok(Some(Thing::Bag(match low {
            "httpсоединение" => {
                let host = self.text(need(a, 0)?)?;
                http::host(&host)?;
                let secure = match said(a, 6) { None | Some(Value::Bool(false)) => Value::Undefined, Some(Value::Bool(true)) => bag("ЗащищенноеСоединениеOpenSSL", vec![]), Some(v) if as_bag(v, "ЗащищенноеСоединениеOpenSSL").is_some() => v.clone(), _ => return Err("HTTPСоединение: нужно ЗащищенноеСоединениеOpenSSL".into()) };
                if let Some(p) = said(a, 4) { if as_bag(p, "ИнтернетПрокси").is_none() { return Err("HTTPСоединение: нужен ИнтернетПрокси".into()) } }
                if said(a, 7).map_or(Ok(false), truth)? { return Err("HTTPСоединение: аутентификация операционной системы пока не поддерживается".into()) }
                let port = match said(a, 1).map(crate::interp::secs).transpose()?.unwrap_or(0) { 0 => if matches!(secure, Value::Undefined) { 80 } else { 443 }, n @ 1..=65_535 => n, _ => return Err("HTTPСоединение: порт от 1 до 65535".into()) };
                let wait = said(a, 5).map(crate::interp::num).transpose()?.unwrap_or_default();
                if wait.is_sign_negative() && !wait.is_zero() { return Err("HTTPСоединение: таймаут меньше нуля".into()) }
                Bag::new("HTTPСоединение", vec![("Сервер", Value::str(&host)), ("Порт", Value::int(port)), ("Пользователь", or(2, Value::str(""))), ("Пароль", or(3, Value::str(""))), ("Прокси", or(4, Value::Undefined)), ("Таймаут", Value::Num(wait)), ("ЗащищенноеСоединение", secure), ("ИспользоватьАутентификациюОС", Value::Bool(false))])
            }
            "httpзапрос" => { let h = or(1, new_map()); self.fields(&h)?; Bag::new("HTTPЗапрос", vec![("АдресРесурса", or(0, Value::str(""))), ("Заголовки", h)]) }
            "интернетпрокси" => Bag::new("ИнтернетПрокси", vec![("Пользователь", Value::str("")), ("Пароль", Value::str("")), ("НеИспользоватьПроксиДляЛокальныхАдресов", Value::Bool(false)), ("НеИспользоватьПроксиДляАдресов", list(vec![])), ("Адреса", new_map()), ("Системный", Value::Bool(said(a, 0).map_or(Ok(false), truth)?))]),
            "защищенноесоединениеopenssl" => {
                let (c, r) = (or(0, Value::Undefined), or(1, Value::Undefined));
                if as_bag(&c, "СертификатКлиентаWindows").is_some() { return Err("СертификатКлиентаWindows пока не поддерживается: выгрузите сертификат с ключом в файл PEM и укажите СертификатКлиентаФайл".into()) }
                if !matches!(c, Value::Undefined) && as_bag(&c, "СертификатКлиентаФайл").is_none() { return Err("ЗащищенноеСоединениеOpenSSL: нужен СертификатКлиентаФайл".into()) }
                if !matches!(r, Value::Undefined) && !["ОС", "Файл", "Windows"].iter().any(|k| as_bag(&r, &format!("СертификатыУдостоверяющихЦентров{k}")).is_some()) { return Err("ЗащищенноеСоединениеOpenSSL: нужны СертификатыУдостоверяющихЦентровОС или СертификатыУдостоверяющихЦентровФайл".into()) }
                Bag::new("ЗащищенноеСоединениеOpenSSL", vec![("СертификатКлиента", c), ("СертификатыУдостоверяющихЦентров", r), ("РежимПроверкиОтзываСертификата", or(2, Value::Undefined))])
            }
            "сертификатклиентафайл" => file("СертификатКлиентаФайл")?, "сертификатыудостоверяющихцентровфайл" => file("СертификатыУдостоверяющихЦентровФайл")?,
            "сертификатклиентаwindows" => Bag::new("СертификатКлиентаWindows", vec![("СпособВыбора", or(0, Value::Undefined))]),
            "сертификатыудостоверяющихцентровос" => Bag::new("СертификатыУдостоверяющихЦентровОС", vec![]), "сертификатыудостоверяющихцентровwindows" => Bag::new("СертификатыУдостоверяющихЦентровWindows", vec![]),
            _ => return Ok(None),
        })))
    }
    /// The proxy for a server, if there is one.
    fn way(&self, p: &Value, host: &str, secure: bool) -> Res<Option<Proxy>> {
        let Some(p) = as_bag(p, "ИнтернетПрокси") else { return Ok(system_proxy(host, secure)) };
        if truth(&p.at("НеИспользоватьПроксиДляЛокальныхАдресов"))? && (local(host) || !host.contains('.')) { return Ok(None) }
        let v = p.at("НеИспользоватьПроксиДляАдресов");
        for k in 0.. { let Some(x) = self.nth(&v, k)? else { break }; let x = self.text(&x)?.trim().trim_start_matches(['*', '.']).to_lowercase(); if !x.is_empty() && (host == x || host.ends_with(&format!(".{x}"))) { return Ok(None) } }
        let Some(s) = self.proxy_of(p, if secure { "https" } else { "http" })? else { return Ok(if truth(&p.at("Системный"))? { system_proxy(host, secure) } else { None }) };
        let text = |n: &str| -> Res<String> { self.text(&self.get(&s, n)?) };
        let port = match crate::interp::secs(&self.get(&s, "порт")?)? { 0 => 3128, n => u16::try_from(n).map_err(|_| "Неверный порт прокси")? };
        // set for this protocol, or for all of them
        let (user, password) = match text("пользователь")? { u if u.is_empty() => (self.text(&p.at("Пользователь"))?, self.text(&p.at("Пароль"))?), u => (u, text("пароль")?) };
        Ok(Some(Proxy { host: http::host(&text("сервер")?)?, port, user, password }))
    }
    /// What was set for a protocol; without its own, for the empty name.
    fn proxy_of(&self, p: &Bag, name: &str) -> Res<Option<Value>> {
        let Value::Obj(m) = p.at("Адреса") else { return Ok(None) };
        let Obj::Map(m) = &*m else { return Ok(None) };
        let m = m.borrow();
        let of = |n: &str| m.index.get(&crate::objects::Key::of(&Value::str(n))).and_then(|k| m.items[*k].as_ref()).map(|x| x.1.clone());
        let r = of(&name.to_lowercase()).or_else(|| of(""));
        Ok(match r { Some(v) if !self.text(&self.get(&v, "сервер")?)?.trim().is_empty() => Some(v), _ => None })
    }
    pub(crate) fn http_call(&self, b: &Bag, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if b.is("ИнтернетПрокси") {
            let text = |i: usize| said(a, i).map_or(Ok(String::new()), |v| self.text(v));
            return Ok(Some(match low {
                "установить" | "set" => {
                    let s = RefCell::new(vec![]);
                    for (n, v) in [("Сервер", Value::str(&text(1)?)), ("Порт", said(a, 2).cloned().unwrap_or(Value::int(0))), ("Пользователь", Value::str(&text(3)?)), ("Пароль", Value::str(&text(4)?))] { crate::interp::struct_put(&s, n, v)? }
                    if let Value::Obj(m) = b.at("Адреса") { if let Obj::Map(m) = &*m { map_put(&mut m.borrow_mut(), Value::str(&text(0)?.to_lowercase()), Value::obj(Obj::Struct(s))) } }
                    Value::Undefined
                }
                "сервер" | "server" | "порт" | "port" | "пользователь" | "user" | "пароль" | "password" => {
                    let k = match low { "server" => "сервер", "port" => "порт", "user" => "пользователь", "password" => "пароль", k => k };
                    match self.proxy_of(b, &text(0)?)? { Some(s) => self.get(&s, k)?, None => if k == "порт" { Value::int(0) } else { Value::str("") } }
                }
                "использоватьаутентификациюос" | "useosauthentication" => Value::Bool(false),
                _ => return Ok(None),
            }))
        }
        let (method, req, out) = match low {
            "вызватьhttpметод" | "callhttpmethod" => (self.text(need(a, 0)?)?.trim().to_uppercase(), need(a, 1)?, said(a, 2)),
            _ => (match low { "получить" | "get" => "GET", "отправитьдляобработки" | "post" => "POST", "записать" | "put" => "PUT", "изменить" | "patch" => "PATCH", "удалить" | "delete" => "DELETE", "получитьзаголовки" | "head" => "HEAD", _ => return Ok(None) }.to_string(), need(a, 0)?, said(a, 1)),
        };
        if !http::token(&method) || method == "CONNECT" { return Err("Недопустимый метод HTTP".into()) }
        let none = Bag::new("HTTPЗапрос", vec![]);
        // `Получить(АдресРесурса, ИмяВыходногоФайла, Заголовки)`, as it was in 8.2
        let (target, heads, from) = match (as_bag(req, "HTTPЗапрос"), req) {
            (Some(r), _) => (self.text(&r.at("АдресРесурса"))?, r.at("Заголовки"), r),
            (None, Value::Str(t)) if matches!(&*method, "GET" | "DELETE" | "HEAD") => (t.to_string(), said(a, 2).cloned().unwrap_or(Value::Undefined), &none),
            _ => return Err("Нужен HTTPЗапрос".into()),
        };
        if target.contains(|c: char| c.is_control()) { return Err("Недопустимый адрес ресурса".into()) }
        let target = http::percent(target.trim(), "-_.~:/?[]@!$&'()*+,;=%\\^`{|}");
        let target = if target.starts_with('/') || method == "OPTIONS" && target == "*" { target } else { format!("/{target}") };
        // the length and the coding are ours to say
        let mut fields = self.fields(&heads)?;
        fields.retain(|f| !["Content-Length", "Transfer-Encoding"].iter().any(|n| f.0.eq_ignore_ascii_case(n)));
        let user = self.text(&b.at("Пользователь"))?;
        if !user.is_empty() && !fields.iter().any(|f| f.0.eq_ignore_ascii_case("Authorization")) { fields.push(("Authorization".into(), basic(&user, &self.text(&b.at("Пароль"))?))) }
        let secure = match as_bag(&b.at("ЗащищенноеСоединение"), "ЗащищенноеСоединениеOpenSSL") {
            None => None,
            Some(s) => {
                let name = |v: Value, kind: &str| -> Res<Option<String>> { as_bag(&v, kind).map(|f| self.text(&f.at("ИмяФайла"))).transpose() };
                Some((name(s.at("СертификатыУдостоверяющихЦентров"), "СертификатыУдостоверяющихЦентровФайл")?, name(s.at("СертификатКлиента"), "СертификатКлиентаФайл")?))
            }
        };
        let host = http::host(&self.text(&b.at("Сервер"))?)?;
        let wait = rust_decimal::prelude::ToPrimitive::to_f64(&crate::interp::num(&b.at("Таймаут"))?).filter(|w| *w > 0.0).unwrap_or(WAIT as f64);
        let body = from.body.borrow();
        let o = Order {
            proxy: self.way(&b.at("Прокси"), &host, secure.is_some())?, host, port: crate::interp::secs(&b.at("Порт"))? as u16, secure, idle: Duration::from_secs_f64(wait.clamp(0.001, 86_400.0)), method: &method, target, fields, body: &body,
            out: out.map(|v| self.text(v)).transpose()?.filter(|n| !n.trim().is_empty()), max: None, till: None,
        };
        let r = exchange(&b.link, &o).map_err(|x| Exc::from(format!("Ошибка работы с Интернет: {x}")))?;
        let answer = Bag::new("HTTPОтвет", vec![("КодСостояния", Value::int(r.code as i64)), ("Заголовки", Value::obj(Obj::Map(RefCell::new(map(&r.fields)))))]);
        *answer.body.borrow_mut() = r.body;
        Ok(Some(Value::obj(obj(Thing::Bag(answer)))))
    }
    /// `КодироватьСтроку`, `РаскодироватьСтроку`
    pub(crate) fn url_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        let back = match low { "кодироватьстроку" | "encodestring" => false, "раскодироватьстроку" | "decodestring" => true, _ => return None };
        Some((|| {
            let (t, how, code) = (self.text(need(a, 0)?)?, choice(Some(need(a, 1)?), "СпособКодированияСтроки")?, self.code(said(a, 2))?);
            if back { return Ok(Value::str(&decode(&http::unpercent(&t, false), code))) }
            let keep = if how == Some("URLВКодировкеURL") { "-_.~:/?#[]@!$&'()*+,;=%" } else { "-_.~" };
            let mut o = String::new();
            for c in t.chars() { if c.is_ascii() { o += &http::percent(&c.to_string(), keep) } else { for b in encode(&c.to_string(), code) { o += &format!("%{b:02X}") } } }
            Ok(Value::str(&o))
        })())
    }
}
