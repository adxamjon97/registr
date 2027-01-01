//! Windows of the program for browsers and phones. A page asks for a window over a WebSocket, the server starts a program for it and
//! carries what the person does there and pictures of the window back. Each window is a process of its own: one that falls takes
//! nobody with it, and sessions share no language, no user and no memory. What the program and the page say to each other is told in
//! `studio/src/remote.rs`; here it is only bytes.
use crate::http::{self, Conn, Head};
use crate::seal::Seal;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> { shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) }

/// What RFC 6455 adds to the key of a client.
const ACCEPT: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/// A message of a person: a pasted text is the longest one.
const MESSAGE: usize = 4 << 20;
/// The page says something at least every twenty seconds.
const SILENCE: Duration = Duration::from_secs(60);
/// How long a program may save its work when it is told to go.
const FAREWELL: Duration = Duration::from_secs(5);
/// The device is known by this cookie: its language and its look are kept for it.
const DEVICE: &str = "registr_device";

/// One file of the page.
pub struct Leaf { pub path: &'static str, pub kind: &'static str, pub body: &'static [u8] }
/// Who asks for a window: `device` is a random name that this server has given to the browser.
#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub device: String,
    /// He sits at this computer: nothing stands between him and the server, and he has asked for it by a name of this computer.
    pub is_near: bool,
}

pub struct Rules {
    pub address: String,
    /// HTTPS without another web server.
    pub seal: Option<Arc<Seal>>,
    pub leaves: &'static [Leaf],
    /// The program of one window: it reads lines and answers with a length in four bytes, the lowest first, and as many bytes.
    pub program: Box<dyn Fn(&Guest) -> Command + Send + Sync>,
    /// How long a window waits for its person: a phone that slept finds everything as it was.
    pub patience: Duration,
    pub windows: usize,
}

struct Window { guest: Guest, child: Mutex<Child>, asks: Mutex<Option<ChildStdin>>, /** Who looks at it now, and since when nobody does. */ eye: Mutex<Eye> }
#[derive(Default)]
struct Eye { number: usize, line: Option<Conn>, left: Option<Instant> }
struct Shared { rules: Rules, windows: Mutex<HashMap<String, Arc<Window>>>, stop: AtomicBool, open: AtomicUsize, eyes: AtomicUsize }

pub struct Relay { at: SocketAddr, shared: Arc<Shared> }
impl Relay {
    pub fn start(rules: Rules) -> Res<Relay> {
        let listener = TcpListener::bind(&rules.address).map_err(|error| format!("{}: {error}", rules.address))?;
        let at = listener.local_addr().map_err(|error| error.to_string())?;
        let shared = Arc::new(Shared { rules, windows: Default::default(), stop: Default::default(), open: Default::default(), eyes: Default::default() });
        let own = shared.clone();
        std::thread::Builder::new().name("relay".into()).spawn(move || for tcp in listener.incoming() {
            if own.stop.load(SeqCst) { return }
            // too many open files: they will be fewer in a moment
            let Ok(tcp) = tcp else { std::thread::sleep(Duration::from_millis(50)); continue };
            // pages and pictures need a few connections beside each window
            if own.open.load(SeqCst) >= own.rules.windows * 4 + 64 { continue }
            own.open.fetch_add(1, SeqCst);
            let shared = own.clone();
            let begun = std::thread::Builder::new().name("relay-client".into()).stack_size(1 << 20).spawn(move || { client(&shared, tcp); shared.open.fetch_sub(1, SeqCst); });
            if begun.is_err() { own.open.fetch_sub(1, SeqCst); }
        }).map_err(|error| error.to_string())?;
        let own = shared.clone();
        std::thread::Builder::new().name("relay-watch".into()).spawn(move || while !own.stop.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(500));
            let forgotten: Vec<Arc<Window>> = lock(&own.windows).values().filter(|window| lock(&window.eye).left.is_some_and(|since| since.elapsed() >= own.rules.patience)).cloned().collect();
            forgotten.iter().for_each(|window| window.end());
        }).map_err(|error| error.to_string())?;
        Ok(Relay { at, shared })
    }
    #[must_use]
    pub fn address(&self) -> SocketAddr { self.at }
    /// The address for a browser of this computer.
    #[must_use]
    pub fn origin(&self) -> String { format!("{}://{}", if self.shared.rules.seal.is_some() { "https" } else { "http" }, self.at) }
    /// How many windows are open.
    #[must_use]
    pub fn windows(&self) -> usize { lock(&self.shared.windows).len() }
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.shared.stop.store(true, SeqCst);
        // the thread that waits for clients wakes
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_millis(300));
        let all: Vec<Arc<Window>> = lock(&self.shared.windows).drain().map(|(_, window)| window).collect();
        let last: Vec<_> = all.into_iter().map(|window| std::thread::spawn(move || window.end())).collect();
        last.into_iter().for_each(|thread| { let _ = thread.join(); });
    }
}

impl Window {
    fn tell(&self, line: &[u8]) -> bool {
        let mut asks = lock(&self.asks);
        let Some(pipe) = asks.as_mut() else { return false };
        // one message is one line: a person cannot write two
        let mut whole: Vec<u8> = line.iter().map(|byte| if matches!(byte, b'\n' | b'\r') { b' ' } else { *byte }).collect();
        whole.push(b'\n');
        pipe.write_all(&whole).and_then(|()| pipe.flush()).is_ok()
    }
    /// The program hears that nobody will say anything more, and gets a moment to finish.
    fn end(&self) {
        lock(&self.asks).take();
        let begun = Instant::now();
        while begun.elapsed() < FAREWELL {
            if !matches!(lock(&self.child).try_wait(), Ok(None)) { return }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut child = lock(&self.child);
        let _ = (child.kill(), child.wait());
    }
    /// Only the last one looks: a page opened anew takes the window from the one that was lost.
    fn look(&self, line: Conn, number: usize) {
        let before = { let mut eye = lock(&self.eye); std::mem::replace(&mut *eye, Eye { number, line: Some(line), left: None }).line };
        if let Some(mut before) = before { let _ = send(&mut before, 8, &4000_u16.to_be_bytes()); before.end(); }
    }
    fn leave(&self, number: usize) {
        let mut eye = lock(&self.eye);
        if eye.number == number { (eye.line, eye.left) = (None, Some(Instant::now())) }
    }
    fn show(&self, kind: u8, body: &[u8]) {
        let mut eye = lock(&self.eye);
        let Some(line) = eye.line.as_mut() else { return };
        line.till = Instant::now() + SILENCE;
        if send(line, kind, body).is_err() { (eye.line, eye.left) = (None, Some(Instant::now())) }
    }
}

/// One frame of a WebSocket from the server: whole and without a mask.
fn send(line: &mut Conn, kind: u8, body: &[u8]) -> std::io::Result<()> {
    let mut frame = Vec::with_capacity(body.len() + 10);
    frame.push(0x80 | kind);
    match body.len() {
        size @ ..=125 => frame.push(size as u8),
        size @ 126..=65535 => { frame.push(126); frame.extend((size as u16).to_be_bytes()) }
        size => { frame.push(127); frame.extend((size as u64).to_be_bytes()) }
    }
    frame.extend(body);
    line.write_all(&frame)?;
    line.flush()
}
/// The next message: its kind and its bytes. An error ends the connection; a client has to mask what he sends.
fn message(from: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let wrong = |text: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, text.to_string());
    let (mut kind, mut whole) = (0, vec![]);
    loop {
        let mut head = [0; 2];
        from.read_exact(&mut head)?;
        if head[1] & 0x80 == 0 || head[0] & 0x70 != 0 { return Err(wrong("not masked")) }
        let size = match head[1] & 0x7f {
            126 => { let mut long = [0; 2]; from.read_exact(&mut long)?; u64::from(u16::from_be_bytes(long)) }
            127 => { let mut long = [0; 8]; from.read_exact(&mut long)?; u64::from_be_bytes(long) }
            size => u64::from(size),
        };
        if size > MESSAGE as u64 || whole.len() + size as usize > MESSAGE { return Err(wrong("too long")) }
        let mut mask = [0; 4];
        from.read_exact(&mut mask)?;
        let mut body = vec![0; size as usize];
        from.read_exact(&mut body)?;
        body.iter_mut().zip(mask.iter().cycle()).for_each(|(byte, key)| *byte ^= key);
        let (own, is_last) = (head[0] & 0x0f, head[0] & 0x80 != 0);
        // a ping may come between the parts of a message
        if own >= 8 { return if is_last && size <= 125 { if whole.is_empty() && kind == 0 { Ok((own, body)) } else if own == 8 { Ok((8, body)) } else { continue } } else { Err(wrong("control")) } }
        if (own == 0) != (kind != 0) { return Err(wrong("parts")) }
        if own != 0 { kind = own }
        whole.extend(body);
        if is_last { return Ok((kind, whole)) }
    }
}

fn reply(line: &mut Conn, code: &str, fields: &str, body: &[u8], with_body: bool) -> bool {
    let head = format!("HTTP/1.1 {code}\r\nDate: {}\r\n{fields}Content-Length: {}\r\n\r\n", crate::service::date(), body.len());
    line.write_all(head.as_bytes()).and_then(|()| if with_body { line.write_all(body) } else { Ok(()) }).and_then(|()| line.flush()).is_ok()
}
fn cookie<'a>(head: &'a Head, name: &str) -> Option<&'a str> { head.all("Cookie").flat_map(|line| line.split(';')).find_map(|part| part.trim().strip_prefix(name)?.strip_prefix('=')) }
fn is_name(text: &str) -> bool { text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')) }
/// A page of another site must not open a window with the cookie of this one.
fn is_ours(head: &Head) -> bool {
    let site = head.get("Origin").and_then(|origin| origin.split_once("://")).map(|(_, site)| site);
    site.is_some_and(|site| head.get("Host").is_some_and(|host| host.eq_ignore_ascii_case(site)))
}

/// A request that has come through a proxy or by a name of the net is not from here, even if the line begins at this computer.
fn is_here(head: &Head) -> bool {
    let host = head.get("Host").unwrap_or_default();
    let name = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|byte| byte.is_ascii_digit())).map_or(host, |(name, _)| name);
    let is_passed = ["X-Forwarded-For", "X-Real-IP", "Forwarded", "Via"].iter().any(|field| head.get(field).is_some());
    !is_passed && (name.eq_ignore_ascii_case("localhost") || name.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok_and(|address| address.is_loopback()))
}

fn client(shared: &Arc<Shared>, tcp: TcpStream) {
    let line = Conn::plain(tcp, Duration::from_secs(15), Duration::from_secs(15));
    let line = match &shared.rules.seal {
        Some(seal) if !line.near() || matches!(line.first(), Ok(Some(0x16))) => match line.serve(seal.config()) { Ok(line) => line, Err(_) => return },
        _ => line,
    };
    let mut from = BufReader::with_capacity(16 << 10, line);
    for _ in 0..200 {
        from.get_mut().till = Instant::now() + Duration::from_secs(15);
        let Ok(Some(head)) = http::read_head(&mut from) else { return };
        let mut words = head.first.split(' ');
        let (method, target) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let path = target.split('?').next().unwrap_or_default();
        if !matches!(method, "GET" | "HEAD") || http::size(&head).is_ok_and(|size| size.is_some_and(|size| !matches!(size, http::Size::Exact(0)))) { reply(from.get_mut(), "405 Method Not Allowed", "Connection: close\r\n", b"", true); return }
        if path == "/window" { return window(shared, &head, from) }
        let is_whole = method == "GET";
        let is_safe = from.get_ref().is_secure() || head.get("X-Forwarded-Proto").is_some_and(|word| word.eq_ignore_ascii_case("https"));
        let sent = match shared.rules.leaves.iter().find(|leaf| leaf.path == path) {
            Some(leaf) => {
                let mark = format!("\"{}\"", &crate::value::hex(&crate::hash::sha1(leaf.body))[..16]);
                let mut fields = format!("Content-Type: {}\r\nETag: {mark}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n", leaf.kind);
                if leaf.kind.starts_with("text/html") {
                    fields += "Content-Security-Policy: default-src 'self'; img-src 'self' blob: data:; frame-src blob:; frame-ancestors 'self'\r\n";
                    if !cookie(&head, DEVICE).is_some_and(is_name) {
                        let mut name = [0; 16];
                        if crate::db::random(&mut name).is_err() { return }
                        fields += &format!("Set-Cookie: {DEVICE}={}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict{}\r\n", crate::value::hex(&name), if is_safe { "; Secure" } else { "" });
                    }
                }
                if head.get("If-None-Match") == Some(&mark) { from.get_mut().write_all(format!("HTTP/1.1 304 Not Modified\r\n{fields}\r\n").as_bytes()).is_ok() } else { reply(from.get_mut(), "200 OK", &fields, leaf.body, is_whole) }
            }
            None => reply(from.get_mut(), "404 Not Found", "Content-Type: text/plain\r\n", b"Not found", is_whole),
        };
        if !sent || head.says("Connection", "close") { return }
    }
}

/// From a request to a window: the page says first which one it has had.
fn window(shared: &Arc<Shared>, head: &Head, mut from: BufReader<Conn>) {
    let key = head.get("Sec-WebSocket-Key").filter(|_| head.says("Upgrade", "websocket") && head.get("Sec-WebSocket-Version") == Some("13"));
    let device = cookie(head, DEVICE).filter(|name| is_name(name)).filter(|_| is_ours(head));
    let (Some(key), Some(device)) = (key, device) else { reply(from.get_mut(), "403 Forbidden", "Connection: close\r\n", b"", true); return };
    let accept = crate::picture::base64(&crate::hash::sha1(format!("{key}{ACCEPT}").as_bytes()));
    let hello = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n");
    if from.get_mut().write_all(hello.as_bytes()).is_err() { return }
    let guest = Guest { device: device.into(), is_near: from.get_ref().near() && is_here(head) };

    let Ok((1, first)) = message(&mut from) else { return };
    let wanted = String::from_utf8_lossy(&first).into_owned();
    let had = lock(&shared.windows).get(&wanted).filter(|window| window.guest == guest).cloned();
    let (name, window) = match had {
        Some(window) => (wanted, window),
        None => match begin(shared, guest) {
            Ok(begun) => begun,
            Err(why) => { let _ = send(from.get_mut(), 1, format!("bad {why}").as_bytes()); from.get_ref().end(); return }
        },
    };
    let Ok(mut line) = from.get_ref().twin() else { return };
    (line.idle, line.till) = (Duration::from_secs(20), Instant::now() + SILENCE);
    if send(&mut line, 1, format!("name {name}").as_bytes()).is_err() { return }
    let number = shared.eyes.fetch_add(1, SeqCst) + 1;
    window.look(line, number);
    // the page knows nothing yet: the next picture is a whole one
    window.tell(b"again");

    from.get_mut().idle = SILENCE;
    loop {
        from.get_mut().till = Instant::now() + SILENCE;
        match message(&mut from) {
            // a sign of life
            Ok((1, text)) if text.is_empty() => {}
            Ok((1, text)) => if !window.tell(&text) { break },
            Ok((9, body)) => window.show(10, &body),
            Ok((10, _)) => {}
            _ => break,
        }
    }
    window.leave(number);
}
fn begin(shared: &Arc<Shared>, guest: Guest) -> Res<(String, Arc<Window>)> {
    let mut name = [0; 16];
    crate::db::random(&mut name).map_err(|error| error.to_string())?;
    let name = crate::value::hex(&name);
    // the place is taken and filled under one lock: two that come at once do not both get the last one
    let mut windows = lock(&shared.windows);
    if shared.stop.load(SeqCst) || windows.len() >= shared.rules.windows { return Err("full".into()) }
    let mut child = (shared.rules.program)(&guest).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|error| error.to_string())?;
    let (asks, answers) = (child.stdin.take(), child.stdout.take());
    let window = Arc::new(Window { guest, child: Mutex::new(child), asks: Mutex::new(asks), eye: Mutex::new(Eye { left: Some(Instant::now()), ..Eye::default() }) });
    windows.insert(name.clone(), window.clone());
    drop(windows);
    let (own, mark, seen) = (shared.clone(), name.clone(), window.clone());
    let carry = move || {
        if let Some(answers) = answers {
            let mut answers = BufReader::with_capacity(64 << 10, answers);
            while let Some(body) = piece(&mut answers) { seen.show(2, &body) }
        }
        lock(&own.windows).remove(&mark);
        seen.show(1, b"end");
        seen.end();
    };
    std::thread::Builder::new().name("relay-window".into()).spawn(carry).map_err(|error| error.to_string())?;
    Ok((name, window))
}
/// What the program shows: `None` when it has ended.
fn piece(from: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut size = [0; 4];
    from.read_exact(&mut size).ok()?;
    let mut body = vec![];
    from.take(u64::from(u32::from_le_bytes(size))).read_to_end(&mut body).ok()?;
    (body.len() == u32::from_le_bytes(size) as usize).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn masked(first: u8, body: &[u8]) -> Vec<u8> {
        let mask = [1, 2, 3, 4];
        let mut frame = vec![first, 0x80 | body.len() as u8];
        frame.extend(mask);
        frame.extend(body.iter().zip(mask.iter().cycle()).map(|(byte, key)| byte ^ key));
        frame
    }
    #[test]
    fn messages_come_whole_and_in_parts() {
        assert_eq!(message(&mut &masked(0x81, "Salom".as_bytes())[..]).unwrap(), (1, b"Salom".to_vec()));
        let parts = [masked(0x01, b"Sa"), masked(0x89, b"?"), masked(0x80, b"lom")].concat();
        assert_eq!(message(&mut &parts[..]).unwrap(), (1, b"Salom".to_vec()), "a ping between the parts is no part");
        let bare = [0x81, 1, b'a'];
        assert!(message(&mut &bare[..]).is_err(), "a client that does not mask is refused");
        assert!(message(&mut &masked(0x80, b"a")[..]).is_err(), "nothing was begun");
    }
    #[test]
    fn who_sits_here_is_told_from_guests() {
        let head = |fields: &[(&str, &str)]| Head { first: String::new(), fields: fields.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect() };
        for host in ["localhost:8088", "127.0.0.1:8088", "[::1]:8088", "localhost"] { assert!(is_here(&head(&[("Host", host)])), "{host} is this computer") }
        for host in ["savdo.example.ru", "192.168.1.5:8088", "localhost.example.ru", ""] { assert!(!is_here(&head(&[("Host", host)])), "{host} is not") }
        assert!(!is_here(&head(&[("Host", "localhost"), ("X-Forwarded-For", "203.0.113.7")])), "a proxy has brought it");
    }
    #[test]
    fn only_our_page_opens_a_window() {
        let head = |origin: &str| Head { first: String::new(), fields: vec![("Host".into(), "savdo.example.ru".into()), ("Origin".into(), origin.into())] };
        assert!(is_ours(&head("https://savdo.example.ru")));
        assert!(!is_ours(&head("https://boshqa.example.ru")) && !is_ours(&Head { first: String::new(), fields: vec![] }));
    }
}
