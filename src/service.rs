//! HTTP services of a configuration: `registr http`. `HTTPServices/*.xml` say which address runs which function of which module.
//! A thread for each connection only reads and writes; a few workers, each a session of its own, run modules. So a slow client holds nobody but himself.
//! Heads, bodies, times, connections and the memory of all of them together have limits. Every request is one user's: his name and password come with it (Basic).
//! No TLS here: this program listens on this computer, and what stands before it (nginx, Caddy, IIS) speaks HTTPS to others.
use crate::db::Db;
use crate::host::Nets;
use crate::http::{self, Conn, Head, Size};
use crate::http_client::{map, new_map, whole};
use crate::interp::{map_put, Exc, Interp, Res};
use crate::jobs::{unbroken, Task};
use crate::journal::{Journal, Level, Said};
use crate::meta::Config;
use crate::objects::{MapObj, Obj};
use crate::parser::Module;
use crate::users::{admit, still, Pass, Refusal};
use crate::value::{self, Value};
use crate::wire::{as_bag, bag, said, Bag, Body, Thing};
use sha2::Digest;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
/// How long a password that was right is remembered: the check of one takes a fifth of a second on purpose.
const KNOWN: Duration = Duration::from_secs(300);
const REALM: &str = "WWW-Authenticate: Basic realm=\"Registr\", charset=\"UTF-8\"\r\n";

#[derive(Clone, Debug)]
pub struct Limits {
    /// Sessions that run modules, and how many requests may wait for them.
    pub workers: usize, pub queue: usize, pub connections: usize,
    /// How long a client may take for a head, and for a whole request; how long a module may work.
    pub head: Duration, pub request: Duration, pub work: Duration,
    /// Bytes of one body and of all that are here at once.
    pub body: u64, pub memory: u64,
    /// Whose word about the client and his protocol is taken: `X-Forwarded-For`, `X-Forwarded-Proto`.
    pub proxies: Nets,
}
impl Default for Limits {
    fn default() -> Limits {
        let var = |n: &str, d: u64| std::env::var(n).ok().and_then(|v| v.trim().parse().ok()).filter(|n| *n > 0).unwrap_or(d);
        let body = var("REGISTR_HTTP_BODY", 64) << 20;
        Limits { workers: var("REGISTR_HTTP_WORKERS", 4).min(64) as usize, queue: 64, connections: 256, head: Duration::from_secs(10), request: Duration::from_secs(300), work: Duration::from_secs(var("REGISTR_HTTP_TIME", 300)), body, memory: body.max(512 << 20), proxies: Default::default() }
    }
}

#[derive(Debug, PartialEq)]
enum Part { Text(String), Param(String), Rest }
#[derive(Debug)]
struct Route { template: String, parts: Vec<Part>, methods: Vec<(String, String, String)> }
#[derive(Debug)]
struct Service { name: String, root: String, routes: Vec<Route> }
fn parts(template: &str) -> Vec<Part> {
    template.split('/').filter(|p| !p.is_empty()).map(|p| if p == "*" { Part::Rest } else if let Some(n) = p.strip_prefix('{').and_then(|p| p.strip_suffix('}')) { Part::Param(n.into()) } else { Part::Text(p.to_lowercase()) }).collect()
}
/// What the parameters of a template are for a path; `None`: it is not this template.
fn fit(t: &[Part], path: &[String]) -> Option<Vec<(String, String)>> {
    let (mut out, mut at) = (vec![], 0);
    for p in t {
        match (p, path.get(at)) {
            (Part::Rest, _) => { out.push(("*".into(), path.get(at..).unwrap_or_default().join("/"))); return Some(out) }
            (Part::Text(x), Some(y)) if *x == y.to_lowercase() => {}
            (Part::Param(n), Some(y)) => out.push((n.clone(), y.clone())),
            _ => return None,
        }
        at += 1;
    }
    (at == path.len()).then_some(out)
}
/// Services of a configuration, templates with more words of their own first.
fn read(cfg: &Config) -> R<Vec<Service>> {
    use crate::meta::{child, parse, txt};
    let dir = cfg.root.join("HTTPServices");
    let mut all = vec![];
    for name in crate::metadata::names(&dir) {
        let p = dir.join(format!("{name}.xml"));
        let t = crate::meta::read(&p)?;
        let d = parse(&p, &t)?;
        let Some(s) = d.root_element().children().find(|n| n.tag_name().name() == "HTTPService") else { continue };
        let root = child(s, "Properties").map(|p| txt(p, "RootURL")).unwrap_or_default().trim_matches('/').to_string();
        let kids = |n: crate::meta::N<'_, '_>, tag: &'static str| -> Vec<_> { child(n, "ChildObjects").into_iter().flat_map(|c| c.children().map(|x| x.id()).collect::<Vec<_>>()).filter_map(|i| d.get_node(i)).filter(|x| x.tag_name().name() == tag).map(|x| x.id()).collect() };
        let mut routes = vec![];
        for u in kids(s, "URLTemplate").into_iter().filter_map(|i| d.get_node(i)) {
            let Some(p) = child(u, "Properties") else { continue };
            let methods = kids(u, "Method").into_iter().filter_map(|i| d.get_node(i)).filter_map(|m| child(m, "Properties")).map(|m| (txt(m, "Name"), match txt(m, "HTTPMethod").to_uppercase() { x if x.is_empty() => "GET".into(), x => x }, txt(m, "Handler").to_lowercase())).collect();
            routes.push(Route { template: txt(p, "Name"), parts: parts(&txt(p, "Template")), methods });
        }
        routes.sort_by_key(|r| (r.parts.contains(&Part::Rest), std::cmp::Reverse(r.parts.iter().filter(|p| matches!(p, Part::Text(_))).count())));
        all.push(Service { name, root: if root.is_empty() { "/".into() } else { root }, routes });
    }
    Ok(all)
}
/// What a request asks for: numbers of the service, the template and its method.
struct Aim { service: usize, route: usize, method: usize, base: String, tail: String, params: Vec<(String, String)>, query: Vec<(String, String)> }
enum Miss { Nothing, /** The address is right; these are the methods it has. */ Method(String) }
fn plain(t: &str, plus: bool) -> String { String::from_utf8_lossy(&http::unpercent(t, plus)).into_owned() }
fn aim(all: &[Service], method: &str, target: &str) -> Result<Aim, Miss> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let split: Vec<String> = path.split('/').filter(|p| !p.is_empty()).map(|p| plain(p, false)).collect();
    // `/hs/…`, or `/base/hs/…` as 1C publishes it
    let at = split.iter().take(2).position(|p| p.eq_ignore_ascii_case("hs")).ok_or(Miss::Nothing)?;
    let rest = split.get(at + 1..).filter(|r| !r.is_empty()).ok_or(Miss::Nothing)?;
    let service = all.iter().position(|s| s.root.to_lowercase() == rest[0].to_lowercase()).ok_or(Miss::Nothing)?;
    let mut allowed: Vec<&str> = vec![];
    for (route, r) in all[service].routes.iter().enumerate() {
        let Some(params) = fit(&r.parts, &rest[1..]) else { continue };
        let Some(m) = r.methods.iter().position(|m| m.1 == method).or_else(|| r.methods.iter().position(|m| matches!(&*m.1, "ANY" | "*"))) else { allowed.extend(r.methods.iter().map(|m| &*m.1)); continue };
        let query = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(n, v)| (plain(n, true), plain(v, true))).collect();
        return Ok(Aim { service, route, method: m, base: format!("/{}", split[..at + 2].iter().map(|p| http::percent(p, "-_.~")).collect::<Vec<_>>().join("/")), tail: format!("/{}", rest[1..].join("/")), params, query })
    }
    allowed.dedup();
    Err(if allowed.is_empty() { Miss::Nothing } else { Miss::Method(allowed.join(", ")) })
}

/// One request on its way to a worker.
struct Work { who: Pass, aim: Aim, method: String, host: String, safe: bool, fields: Vec<(String, String)>, body: Vec<u8>, task: Arc<Task>, back: SyncSender<Reply> }
enum Load { Bytes(Vec<u8>), File(std::fs::File, u64) }
struct Reply { code: u16, reason: String, fields: Vec<(String, String)>, body: Load, /** Lines of ours. */ own: String }
fn short(code: u16, text: &str) -> Reply { Reply { code, reason: String::new(), fields: vec![("Content-Type".into(), "text/plain; charset=utf-8".into())], body: Load::Bytes(text.as_bytes().to_vec()), own: String::new() } }
struct Shared {
    cfg: Arc<Config>, base: String, limits: Limits, all: Vec<Service>, journal: Arc<Journal>, stop: AtomicBool,
    queue: SyncSender<Work>, next: Mutex<Receiver<Work>>, open: AtomicUsize, /** Requests that have come and are not answered yet. */ busy: AtomicUsize, /** No new ones. */ closing: AtomicBool, bytes: AtomicU64,
    /// Where names and passwords are checked, one after another: a flood of wrong ones takes one core and no more. `waiting`: how many stand there.
    gate: Mutex<Db>, waiting: AtomicUsize, look: Mutex<Db>,
    /// Those who have shown the right password lately, by a sum with a secret that nobody else has.
    known: Mutex<HashMap<[u8; 32], (Pass, String, Instant)>>, secret: [u8; 32],
}
/// The server; it stops when it is dropped.
pub struct Server { at: SocketAddr, s: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>> }

impl Server {
    /// `i`: an open base; it only says which one. `address`: `127.0.0.1:8080`, port 0 for any that is free.
    pub fn start(i: &Interp, address: &str, limits: Limits) -> R<Server> {
        let base = i.jobs.file().ok_or("HTTP-сервисы: база открыта в памяти (:memory:), другим сеансам её не видно")?.to_string();
        let mut limits = limits;
        if let Ok(t) = std::env::var("REGISTR_HTTP_PROXY") { if limits.proxies == Nets::default() { limits.proxies = Nets::read(&t).map_err(|x| format!("REGISTR_HTTP_PROXY: {x}"))? } }
        let all = read(&i.cfg)?;
        if all.is_empty() { return Err("В конфигурации нет HTTP-сервисов".into()) }
        let l = TcpListener::bind(address).map_err(|x| format!("{address}: {x}"))?;
        let at = l.local_addr().map_err(|x| x.to_string())?;
        let (queue, next) = sync_channel(limits.queue);
        let mut secret = [0; 32];
        crate::db::random(&mut secret).map_err(|x| x.to_string())?;
        let door = || -> R<Mutex<Db>> { let c = Db::open(&base)?; c.wait(5000)?; Ok(Mutex::new(c)) };
        let s = Arc::new(Shared { cfg: i.cfg.clone(), all, journal: Journal::of(Some(&base)), stop: Default::default(), queue, next: Mutex::new(next), open: Default::default(), busy: Default::default(), closing: Default::default(), bytes: Default::default(), gate: door()?, look: door()?, waiting: Default::default(), known: Default::default(), secret, limits, base });
        let mut threads = vec![];
        let start = |name: &str, stack: usize, f: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).stack_size(stack).spawn(f).map_err(|x| x.to_string());
        for _ in 0..s.limits.workers { let s = s.clone(); threads.push(start("http-work", 256 << 20, Box::new(move || work(&s)))?) }
        let me = s.clone();
        threads.push(start("http", 1 << 20, Box::new(move || {
            for c in l.incoming() {
                if me.stop.load(SeqCst) || me.closing.load(SeqCst) { return }
                // too many open files: they will be fewer in a moment
                let Ok(c) = c else { std::thread::sleep(Duration::from_millis(50)); continue };
                if me.open.fetch_add(1, SeqCst) >= me.limits.connections {
                    me.open.fetch_sub(1, SeqCst);
                    let _ = c.set_nonblocking(true);
                    let _ = (&c).write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nRetry-After: 5\r\nConnection: close\r\n\r\n");
                    continue
                }
                let s = me.clone();
                let r = std::thread::Builder::new().name("http-client".into()).stack_size(1 << 20).spawn(move || { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| client(&s, c))); s.open.fetch_sub(1, SeqCst); });
                if r.is_err() { me.open.fetch_sub(1, SeqCst); }
            }
        }))?);
        Ok(Server { at, s, threads })
    }
    pub fn address(&self) -> SocketAddr { self.at }
    /// The addresses of all methods, for the person who starts it.
    pub fn services(&self) -> Vec<String> {
        let part = |p: &Part| match p { Part::Text(t) => t.clone(), Part::Param(n) => format!("{{{n}}}"), Part::Rest => "*".into() };
        self.s.all.iter().flat_map(|s| s.routes.iter().map(move |r| format!("{} http://{}/hs/{}/{}", r.methods.iter().map(|m| &*m.1).collect::<Vec<_>>().join(","), self.at, s.root, r.parts.iter().map(part).collect::<Vec<_>>().join("/")))).collect()
    }
    /// Nobody is let in any more; those who are in get their answers, for as long as `wait`. How many were left without one.
    pub fn finish(self, wait: Duration) -> usize {
        self.s.closing.store(true, SeqCst);
        self.wake();
        let t = Instant::now();
        // a request that has just come through an old connection is not counted yet: a moment for it
        std::thread::sleep(Duration::from_millis(100).min(wait));
        while self.s.busy.load(SeqCst) > 0 && t.elapsed() < wait { std::thread::sleep(Duration::from_millis(20)) }
        let left = self.s.busy.load(SeqCst);
        let s = self.s.clone();
        drop(self);
        // they are told that the server has gone
        let t = Instant::now();
        while s.busy.load(SeqCst) > 0 && t.elapsed() < Duration::from_secs(2) { std::thread::sleep(Duration::from_millis(20)) }
        left
    }
    /// The thread that waits for connections sees that it is time to go.
    fn wake(&self) {
        let mut to = self.at;
        if to.ip().is_unspecified() { to.set_ip(if to.is_ipv4() { std::net::Ipv4Addr::LOCALHOST.into() } else { std::net::Ipv6Addr::LOCALHOST.into() }) }
        let _ = TcpStream::connect_timeout(&to, Duration::from_secs(1));
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.s.stop.store(true, SeqCst);
        self.wake();
        for t in self.threads.drain(..) { let _ = t.join(); }
        let _ = self.s.journal.flush();
    }
}
struct Busy<'a>(&'a AtomicUsize);
impl Drop for Busy<'_> { fn drop(&mut self) { self.0.fetch_sub(1, SeqCst); } }
/// Bytes that a request holds of those all of them may.
struct Held<'a>(&'a AtomicU64, u64);
impl Drop for Held<'_> { fn drop(&mut self) { self.0.fetch_sub(self.1, SeqCst); } }

fn client(s: &Shared, c: TcpStream) {
    let mut r = BufReader::with_capacity(8 << 10, Conn::plain(c, s.limits.head, s.limits.head));
    // one connection may bring many requests, and not for ever
    for _ in 0..1000 {
        let c = r.get_mut();
        (c.idle, c.till) = (s.limits.head, Instant::now() + s.limits.head);
        let h = match http::read_head(&mut r) {
            Ok(Some(h)) => h,
            Err(x) if x.kind() == std::io::ErrorKind::InvalidData => { send(&mut r, short(400, "Bad request"), true, false); return linger(r) }
            _ => return,
        };
        r.get_mut().till = Instant::now() + s.limits.request;
        s.busy.fetch_add(1, SeqCst);
        let _busy = Busy(&s.busy);
        let head = h.first.starts_with("HEAD ");
        let old = h.first.ends_with("HTTP/1.0");
        let mut whole = false;
        let reply = answer(s, &h, &mut r, &mut whole);
        // the module has had its time; the client has as much again to take the answer
        r.get_mut().till = Instant::now() + s.limits.request;
        let last = !whole || old || h.says("Connection", "close") || s.stop.load(SeqCst) || s.closing.load(SeqCst);
        if !send(&mut r, reply, last, head) { return }
        if last { return linger(r) }
    }
}
/// What the client still sends is read and thrown away for a moment: else he would lose the answer.
fn linger(mut r: BufReader<Conn>) {
    let c = r.get_mut();
    (c.idle, c.till) = (Duration::from_millis(500), Instant::now() + Duration::from_secs(2));
    c.end();
    let mut b = [0; 4096];
    for _ in 0..1024 { if !matches!(r.read(&mut b), Ok(n) if n > 0) { return } }
}
fn reason(code: u16) -> &'static str {
    match code { 200 => "OK", 201 => "Created", 202 => "Accepted", 204 => "No Content", 206 => "Partial Content", 301 => "Moved Permanently", 302 => "Found", 303 => "See Other", 304 => "Not Modified", 307 => "Temporary Redirect", 308 => "Permanent Redirect", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 408 => "Request Timeout", 409 => "Conflict", 411 => "Length Required", 413 => "Content Too Large", 415 => "Unsupported Media Type", 417 => "Expectation Failed", 422 => "Unprocessable Content", 429 => "Too Many Requests", 500 => "Internal Server Error", 501 => "Not Implemented", 502 => "Bad Gateway", 503 => "Service Unavailable", 504 => "Gateway Timeout", 505 => "HTTP Version Not Supported", _ => "Status" }
}
pub(crate) fn date() -> String {
    let t = crate::zones::now_universal();
    let (y, m, d, h, mi, s) = value::split_date(t);
    let day = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(t.div_euclid(86_400) - value::days(1, 1, 1)).rem_euclid(7) as usize];
    format!("{day}, {d:02} {} {y:04} {h:02}:{mi:02}:{s:02} GMT", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1])
}
/// `head`: only the fields are wanted. False: the client has gone.
fn send(r: &mut BufReader<Conn>, a: Reply, last: bool, head: bool) -> bool {
    let none = matches!(a.code, 100..=199 | 204 | 304);
    let n = match &a.body { Load::Bytes(b) => b.len() as u64, Load::File(_, n) => *n };
    let mut h = format!("HTTP/1.1 {} {}\r\nDate: {}\r\n{}", a.code, if a.reason.is_empty() { reason(a.code) } else { &a.reason }, date(), a.own);
    for (k, v) in &a.fields { if !["Content-Length", "Transfer-Encoding", "Connection", "Date"].iter().any(|x| k.eq_ignore_ascii_case(x)) { h += &format!("{k}: {v}\r\n") } }
    if !none { h += &format!("Content-Length: {n}\r\n") }
    if last { h += "Connection: close\r\n" }
    h += "\r\n";
    let c = r.get_mut();
    let go = || -> std::io::Result<()> {
        c.write_all(h.as_bytes())?;
        if !none && !head { match a.body { Load::Bytes(b) => c.write_all(&b)?, Load::File(f, n) => if std::io::copy(&mut f.take(n), c)? != n { return Err(std::io::ErrorKind::UnexpectedEof.into()) } } }
        c.flush()
    };
    go().is_ok()
}
fn local(host: &str) -> bool {
    let h = host.trim();
    let h = if let Some(v6) = h.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { h.split(':').next().unwrap_or("") };
    h.eq_ignore_ascii_case("localhost") || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}
/// `whole`: the body has been read to its end, so another request may follow.
fn answer(s: &Shared, h: &Head, r: &mut BufReader<Conn>, whole: &mut bool) -> Reply {
    let mut p = h.first.split(' ');
    let (Some(method), Some(target), Some(version), None) = (p.next(), p.next(), p.next(), p.next()) else { return short(400, "Bad request") };
    if !matches!(version, "HTTP/1.1" | "HTTP/1.0") { return short(505, "HTTP/1.1 only") }
    let hosts: Vec<&str> = h.all("Host").collect();
    let host = hosts.first().copied().unwrap_or("");
    if !http::token(method) || hosts.len() > 1 || hosts.is_empty() && version == "HTTP/1.1" || host.contains(|c: char| c.is_whitespace() || c.is_control() || "/@?#\\\"<>".contains(c)) { return short(400, "Bad request") }
    // the whole address may stand there, too
    let target = match target.split_once("://") { Some((k, rest)) if !target.starts_with('/') && k.eq_ignore_ascii_case("http") => rest.find('/').map_or("/", |i| &rest[i..]), _ => target };
    let size = match http::size(h) { Ok(n) => n.unwrap_or(Size::Exact(0)), Err(_) => return short(400, "Bad request") };
    *whole = size == Size::Exact(0);
    if target == "/healthz" && matches!(method, "GET" | "HEAD") { return if well(s) { short(200, "ok") } else { short(503, "The base does not answer") } }
    let peer = r.get_ref().peer();
    let told = Told::read(h, peer.is_some_and(|a| s.limits.proxies.has(a)));
    let who = match enter(s, h, host, peer.is_some_and(|a| a.is_loopback()) && !told.passed) { Ok(p) => p, Err(r) => return r };
    let aim = match aim(&s.all, method, target) { Ok(a) => a, Err(Miss::Nothing) => return short(404, "Not found"), Err(Miss::Method(m)) => return Reply { own: format!("Allow: {m}\r\n"), ..short(405, "Method not allowed") } };
    if matches!(size, Size::Exact(n) if n > s.limits.body) { return short(413, "Request body is too large") }
    if let Some(x) = h.get("Expect") { if !x.eq_ignore_ascii_case("100-continue") { return short(417, "Expectation failed") } if !*whole && r.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").is_err() { return short(400, "Bad request") } }
    let mut held = Held(&s.bytes, 0);
    let mut body = vec![];
    let read = http::read_body(r, size, s.limits.body, |b| {
        held.1 += b.len() as u64;
        if s.bytes.fetch_add(b.len() as u64, SeqCst) + b.len() as u64 > s.limits.memory { return Err(std::io::ErrorKind::OutOfMemory.into()) }
        body.extend(b);
        Ok(())
    });
    if let Err(x) = read {
        *whole = false;
        return match x.kind() { std::io::ErrorKind::TimedOut => short(408, "Request timeout"), std::io::ErrorKind::OutOfMemory => busy(5), std::io::ErrorKind::InvalidData if x.to_string() == http::LONG => short(413, "Request body is too large"), _ => short(400, "Bad request") }
    }
    *whole = true;
    let service = &s.all[aim.service];
    let task = Interp::errand(&format!("HTTPСервис.{}.{}.{}", service.name, service.routes[aim.route].template, service.routes[aim.route].methods[aim.method].0));
    let (back, wait) = sync_channel(1);
    let w = Work { who, aim, method: method.into(), host: host.into(), safe: told.safe, fields: h.fields.iter().filter(|f| told.known || !passed(&f.0)).cloned().collect(), body, task: task.clone(), back };
    match s.queue.try_send(w) { Ok(()) => {} Err(TrySendError::Full(_)) => return busy(5), Err(_) => return busy(30) }
    let till = Instant::now() + s.limits.work;
    loop {
        match wait.recv_timeout(till.saturating_duration_since(Instant::now()).min(Duration::from_millis(200))) {
            Ok(r) => return r,
            Err(RecvTimeoutError::Timeout) if s.stop.load(SeqCst) => { task.cancel("Сервер остановлен"); return busy(5) }
            Err(RecvTimeoutError::Timeout) if Instant::now() < till => {}
            Err(RecvTimeoutError::Timeout) => { task.cancel("Время обработки запроса истекло"); return short(504, "The request took too long") }
            Err(_) => return failed(),
        }
    }
}
/// Fields by which a proxy tells whom it speaks for.
fn passed(n: &str) -> bool { n.eq_ignore_ascii_case("Forwarded") || n.eq_ignore_ascii_case("X-Real-IP") || n.get(..12).is_some_and(|p| p.eq_ignore_ascii_case("X-Forwarded-")) }
/// `known`: the proxy is one of ours, else modules do not see what it says. `passed`: somebody stands between us and the client, whoever says it. `safe`: he came by HTTPS.
struct Told { known: bool, passed: bool, safe: bool }
impl Told { fn read(h: &Head, known: bool) -> Told { Told { known, passed: h.fields.iter().any(|f| passed(&f.0) || f.0.eq_ignore_ascii_case("Via")), safe: known && h.get("X-Forwarded-Proto").is_some_and(|p| p.trim().eq_ignore_ascii_case("https")) } } }
/// Whether the base answers. A server of a base that was started again has closed our connections: new ones are made.
fn well(s: &Shared) -> bool {
    if s.stop.load(SeqCst) || s.closing.load(SeqCst) { return false }
    let good = |m: &Mutex<Db>| lock(m).rows("SELECT 1", &[]).is_ok();
    // the gate may be busy with a password for long; whoever is there will find out himself
    good(&s.look) || mend(s, &s.look) && good(&s.look)
}
fn mend(s: &Shared, m: &Mutex<Db>) -> bool { match Db::open(&s.base) { Ok(c) => { let _ = c.wait(5000); *lock(m) = c; true } Err(_) => false } }
fn busy(n: u32) -> Reply { Reply { own: format!("Retry-After: {n}\r\n"), ..short(503, "The server is busy") } }
/// What is wrong stands in the journal: a stranger is told nothing.
fn failed() -> Reply { short(500, "Internal server error. See the event journal") }
/// `near`: he is on this computer.
fn enter(s: &Shared, h: &Head, host: &str, near: bool) -> Result<Pass, Reply> {
    let given = h.get("Authorization").and_then(|v| v.split_once(' ')).filter(|v| v.0.eq_ignore_ascii_case("Basic")).and_then(|v| crate::picture::unbase64(v.1.trim()).ok()).and_then(|b| String::from_utf8(b).ok());
    let who = given.as_deref().and_then(|t| t.split_once(':'));
    let ask = || Reply { own: REALM.into(), ..short(401, "Name and password are required") };
    let key: Option<[u8; 32]> = who.map(|w| { let mut d = sha2::Sha256::new(); d.update(s.secret); d.update((w.0.len() as u64).to_le_bytes()); d.update(w.0); d.update(w.1); d.finalize().into() });
    let shown = |k: &[u8; 32]| -> Option<Pass> {
        let (p, mark, _) = lock(&s.known).get(k).filter(|x| x.2.elapsed() < KNOWN).cloned()?;
        if still(&lock(&s.look), &p, &mark).unwrap_or(false) { return Some(p) }
        lock(&s.known).remove(k);
        None
    };
    if let Some(p) = key.as_ref().and_then(&shown) { return Ok(p) }
    let who = if who.is_none() {
        // nobody is named: a base without users is open, and this costs nothing
        let r = admit(&lock(&s.look), &s.journal, None);
        return match r {
            // pages of other sites that a browser on this computer shows must not get in through it
            Ok((p, _)) => if near && local(host) && h.get("Origin").is_none_or(|o| o.split_once("://").is_some_and(|o| local(o.1))) { Ok(p) } else { Err(short(403, "This base has no users, so it is open for this computer only")) },
            Err(Refusal::Nameless) => Err(ask()),
            Err(_) => { mend(s, &s.look); Err(busy(5)) }
        }
    } else { who };
    if s.waiting.fetch_add(1, SeqCst) >= 16 { s.waiting.fetch_sub(1, SeqCst); return Err(busy(5)) }
    let gate = lock(&s.gate);
    // the same client may have come by several connections, and one of them has been here already
    let r = match key.as_ref().and_then(&shown) { Some(p) => Ok((p, None)), None => admit(&gate, &s.journal, who).map(|(p, m)| (p, Some(m))) };
    drop(gate);
    s.waiting.fetch_sub(1, SeqCst);
    match r {
        Ok((p, None)) => Ok(p),
        Ok((p, Some(mark))) => {
            if mark.is_empty() && !(near && local(host)) && admit(&lock(&s.look), &s.journal, None).is_ok() { return Err(short(403, "This base has no users, so it is open for this computer only")) }
            if let Some(k) = key { let mut m = lock(&s.known); m.retain(|_, x| x.2.elapsed() < KNOWN); if m.len() < 1000 { m.insert(k, (p.clone(), mark, Instant::now())); } }
            Ok(p)
        }
        Err(Refusal::Wait(n)) => Err(Reply { own: format!("Retry-After: {n}\r\n"), ..short(429, "Too many wrong passwords") }),
        Err(Refusal::Wrong | Refusal::Nameless) => Err(ask()),
        Err(Refusal::Other(_)) => { mend(s, &s.look); mend(s, &s.gate); Err(busy(5)) }
    }
}

/// A worker: its session is made with the first request and lives on; one that broke is made anew.
fn work(s: &Shared) {
    let mut me: Option<(Interp, HashMap<usize, Rc<Module>>)> = None;
    loop {
        let w = lock(&s.next).recv_timeout(Duration::from_millis(200));
        if s.stop.load(SeqCst) { return }
        let w = match w { Ok(w) => w, Err(RecvTimeoutError::Timeout) => continue, Err(_) => return };
        // nobody waits for it any more
        if w.task.alive().is_err() { continue }
        let title = format!("HTTPСервис.{}", s.all[w.aim.service].name);
        let say = |i: &Interp, x: &Exc| i.journal_say(Level::Error, Said { event: "_$PerformError$_".into(), text: title.clone(), comment: x.full(), ..Default::default() }, false);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> R<Reply> {
            if me.is_none() { me = Some((Interp::guest(s.cfg.clone(), &s.base)?, HashMap::new())) }
            let Some((i, modules)) = &mut me else { return Err(String::new()) };
            i.welcome(w.who.clone(), w.task.clone())?;
            let r = unbroken(|| handle(i, modules, s, &w));
            let r = match r { Ok(r) => r, Err(x) => { say(i, &x); failed() } };
            Ok(r)
        }));
        // what is open is closed before the client hears: the next request must see the base as this one has left it
        let mut good = matches!(r, Ok(Ok(_)));
        if let Some((i, _)) = &mut me { good &= std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| i.farewell().is_ok())).unwrap_or(false) }
        if !good { me = None }
        let _ = w.back.send(match r { Ok(Ok(r)) => r, _ => failed() });
    }
}
fn fixed(m: MapObj) -> Value { Value::obj(Obj::Fixed(Rc::new(Obj::Map(RefCell::new(m))))) }
/// `content-type` as modules look for it. A name with capital letters stays as it came.
fn title(n: &str) -> String { if n.bytes().any(|b| b.is_ascii_uppercase()) { return n.into() } n.split('-').map(|p| { let mut c = p.chars(); c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join("-") }
fn handle(i: &Interp, modules: &mut HashMap<usize, Rc<Module>>, s: &Shared, w: &Work) -> Res<Reply> {
    let service = &s.all[w.aim.service];
    let route = &service.routes[w.aim.route];
    let (name, _, handler) = &route.methods[w.aim.method];
    if !i.can_named("use", &format!("httpservice.{}.urltemplate.{}.method.{}", service.name, route.template, name).to_lowercase()) {
        i.journal_say(Level::Error, Said { event: "_$Access$_.AccessDenied".into(), text: format!("Использование: HTTPСервис.{}.{}.{name}", service.name, route.template), ..Default::default() }, false);
        return Ok(short(403, "Access denied"))
    }
    let m = match modules.get(&w.aim.service) {
        Some(m) => m.clone(),
        None => {
            let p = s.cfg.root.join("HTTPServices").join(&service.name).join("Ext/Module.bsl");
            let title = format!("HTTPСервис.{}.Модуль", service.name);
            let m = Rc::new(crate::outline::needed(&title, &p, &Default::default()).map_err(|x| format!("{title}: {x}"))?);
            modules.insert(w.aim.service, m.clone());
            m
        }
    };
    if handler.is_empty() { return Err(format!("HTTPСервис.{}.{}.{name}: не указан обработчик", service.name, route.template).into()) }
    let strings = |v: &[(String, String)]| { let mut m = MapObj::default(); for (n, x) in v { map_put(&mut m, Value::str(n), Value::str(x)) } fixed(m) };
    let fields: Vec<(String, String)> = w.fields.iter().filter(|f| !f.0.eq_ignore_ascii_case("Authorization")).map(|f| (title(&f.0), f.1.clone())).collect();
    let req = bag("HTTPСервисЗапрос", vec![("HTTPМетод", Value::str(&w.method)), ("БазовыйURL", Value::str(&format!("{}://{}{}", if w.safe { "https" } else { "http" }, w.host, w.aim.base))), ("ОтносительныйURL", Value::str(&w.aim.tail)), ("Заголовки", fixed(map(&fields))), ("ПараметрыURL", strings(&w.aim.params)), ("ПараметрыЗапроса", strings(&w.aim.query))]);
    if let Some(b) = as_bag(&req, "HTTPСервисЗапрос") { *b.body.borrow_mut() = Body::Bytes(Rc::new(w.body.clone())) }
    let v = i.call_module(m, handler, &mut vec![req], None)?;
    let a = as_bag(&v, "HTTPСервисОтвет").ok_or_else(|| Exc::from(format!("HTTPСервис.{}: обработчик «{handler}» не вернул HTTPСервисОтвет", service.name)))?;
    let code = crate::interp::secs(&a.at("КодСостояния"))?;
    if !(200..=599).contains(&code) { return Err(format!("HTTPСервисОтвет: код состояния {code}").into()) }
    let reason: String = i.text(&a.at("Причина"))?.chars().filter(|c| matches!(c, ' '..='~')).collect();
    let body = match &*a.body.borrow() {
        Body::File(n) => { let f = std::fs::File::open(n).map_err(|x| format!("{n}: {x}"))?; let size = f.metadata().map_err(|x| format!("{n}: {x}"))?.len(); Load::File(f, size) }
        b => Load::Bytes(whole(b)?.to_vec()),
    };
    Ok(Reply { code: code as u16, reason: reason.trim().into(), fields: i.fields(&a.at("Заголовки"))?, body, own: String::new() })
}
impl Interp {
    pub(crate) fn service_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        if low != "httpсервисответ" { return Ok(None) }
        let code = said(a, 0).map_or(Ok(200), crate::interp::secs)?;
        Ok(Some(Thing::Bag(Bag::new("HTTPСервисОтвет", vec![("КодСостояния", Value::int(code)), ("Причина", said(a, 1).cloned().unwrap_or(Value::str(""))), ("Заголовки", said(a, 2).cloned().unwrap_or_else(new_map))]))))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_find_their_methods() {
        let route = |t: &str, m: &[&str]| Route { template: t.into(), parts: parts(t), methods: m.iter().map(|m| (m.to_string(), m.to_string(), "h".into())).collect() };
        let all = [Service { name: "Обмен".into(), root: "Обмен".into(), routes: vec![route("/version", &["GET"]), route("/{id}/file", &["GET", "POST"]), route("/{id}", &["ANY"]), route("/files/*", &["GET"])] }];
        let go = |m: &str, t: &str| aim(&all, m, t).map(|a| (a.route, a.params, a.tail));
        assert!(matches!(go("GET", "/hs/%D0%9E%D0%B1%D0%BC%D0%B5%D0%BD/version/"), Ok((0, p, t)) if p.is_empty() && t == "/version"));
        assert!(matches!(go("POST", "/base/hs/обмен/a%2Fb/FILE?x=1"), Ok((1, p, _)) if p == [("id".to_string(), "a/b".to_string())]));
        assert!(matches!(go("PUT", "/hs/обмен/5"), Ok((2, ..))) && matches!(go("GET", "/hs/обмен/files/a/b.txt"), Ok((3, p, _)) if p[0].1 == "a/b.txt"));
        assert!(matches!(go("PUT", "/hs/обмен/5/file"), Err(Miss::Method(m)) if m == "GET, POST"));
        for t in ["/", "/hs", "/hs/", "/hs/other/version", "/a/b/hs/обмен/version", "/version"] { assert!(matches!(go("GET", t), Err(Miss::Nothing)), "{t}") }
        assert_eq!(aim(&all, "GET", "/hs/обмен/version?a=%D0%90+%D0%91&b&&c=1=2").ok().unwrap().query, [("a".to_string(), "А Б".to_string()), ("b".into(), "".into()), ("c".into(), "1=2".into())]);
    }
    #[test]
    fn hosts_of_this_computer() {
        for h in ["localhost", "LocalHost:8080", "127.0.0.1:80", "[::1]:80"] { assert!(local(h), "{h}") }
        for h in ["", "example.ru", "localhost.example.ru", "10.0.0.1", "127.0.0.1.example.ru:80"] { assert!(!local(h), "{h}") }
        assert_eq!((title("content-type"), title("X-My-id")), ("Content-Type".into(), "X-My-id".into()));
        assert!(date().ends_with(" GMT") && date().len() == 29);
    }
}
