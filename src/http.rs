//! Messages of HTTP/1.1 (RFC 9112) as bytes, and connections with and without TLS: the client, the server and mail stand on it.
//! Every reading and writing has a time limit, and the whole exchange has one; heads and bodies have limits of size. Certificates are always checked.
use crate::seal::Sealed;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// A head that is longer is a mistake or an attack.
pub const HEAD: usize = 64 << 10;

enum Sock { Plain, Tls(Box<StreamOwned<ClientConnection, TcpStream>>), /** Our side is the server; bytes that are not opened yet. */ Served(Arc<Sealed>, Vec<u8>) }
/// `idle`: how long one step may take, `till`: when all must be over.
pub struct Conn { tcp: TcpStream, s: Sock, pub idle: Duration, pub till: Instant }
impl Conn {
    pub fn plain(tcp: TcpStream, idle: Duration, all: Duration) -> Conn { let _ = tcp.set_nodelay(true); Conn { tcp, s: Sock::Plain, idle, till: Instant::now() + all } }
    fn left(&self) -> std::io::Result<Duration> { let d = self.till.saturating_duration_since(Instant::now()).min(self.idle); if d.is_zero() { Err(ErrorKind::TimedOut.into()) } else { Ok(d) } }
    /// From now on under TLS; the server must prove that it is `host`.
    pub fn secure(self, host: &str, c: Arc<ClientConfig>) -> R<Conn> {
        let bad = |x: String| format!("защищённое соединение с {host} не установлено: {x}");
        if self.is_secure() { return Ok(self) }
        let name = ServerName::try_from(host.trim_matches(['[', ']']).to_string()).map_err(|_| bad("неверное имя сервера".into()))?;
        let t = ClientConnection::new(c, name).map_err(|x| bad(told(&x)))?;
        let copy = self.tcp.try_clone().map_err(|x| bad(x.to_string()))?;
        let mut s = StreamOwned::new(t, copy);
        while s.conn.is_handshaking() {
            let d = self.left().map_err(|x| bad(why(&x)))?;
            let _ = (self.tcp.set_read_timeout(Some(d)), self.tcp.set_write_timeout(Some(d)));
            s.conn.complete_io(&mut s.sock).map_err(|x| bad(x.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()).map_or_else(|| why(&x), told)))?;
        }
        Ok(Conn { s: Sock::Tls(Box::new(s)), ..self })
    }
    /// From now on under TLS, we are the server. The first reading shakes hands.
    pub(crate) fn serve(self, c: Arc<rustls::ServerConfig>) -> std::io::Result<Conn> { let s = Sock::Served(Arc::new(Sealed::new(c, &self.tcp)?), vec![]); Ok(Conn { s, ..self }) }
    /// The first byte that comes; it stays to be read. `None`: he has gone.
    pub(crate) fn first(&self) -> std::io::Result<Option<u8>> { let mut b = [0]; self.tcp.set_read_timeout(Some(self.left()?))?; self.tcp.peek(&mut b).map(|n| (n > 0).then_some(b[0])).map_err(slow) }
    pub fn is_secure(&self) -> bool { !matches!(self.s, Sock::Plain) }
    /// Our address, as SMTP wants it.
    pub fn own(&self) -> String { self.tcp.local_addr().map_or("localhost".into(), |a| match a.ip() { std::net::IpAddr::V4(x) => format!("[{x}]"), std::net::IpAddr::V6(x) => format!("[IPv6:{x}]") }) }
    /// Whose address the other side has.
    pub fn peer(&self) -> Option<std::net::IpAddr> { self.tcp.peer_addr().ok().map(|a| a.ip().to_canonical()) }
    /// The other side is on this computer.
    pub fn near(&self) -> bool { self.tcp.peer_addr().is_ok_and(|a| a.ip().to_canonical().is_loopback()) }
    /// The same connection for another thread, which only writes; not for a client under TLS.
    pub(crate) fn twin(&self) -> std::io::Result<Conn> {
        let s = match &self.s { Sock::Plain => Sock::Plain, Sock::Served(s, _) => Sock::Served(s.clone(), vec![]), Sock::Tls(_) => return Err(ErrorKind::Unsupported.into()) };
        Ok(Conn { tcp: self.tcp.try_clone()?, s, idle: self.idle, till: self.till })
    }
    /// Whether something has come and waits to be read; `None`: the other side has closed the connection.
    pub(crate) fn waits(&self) -> Option<bool> { if self.quiet() { Some(false) } else if self.gone() { None } else { Some(true) } }
    /// Whether the other side has agreed under TLS to speak this protocol.
    pub(crate) fn speaks(&self, name: &[u8]) -> bool { matches!(&self.s, Sock::Tls(s) if s.conn.alpn_protocol() == Some(name)) }
    /// Nothing more will be written.
    pub fn end(&self) { if let Sock::Served(s, _) = &self.s { s.farewell() } let _ = self.tcp.shutdown(std::net::Shutdown::Write); }
    /// Whether the other side has closed the connection.
    pub(crate) fn gone(&self) -> bool {
        if self.tcp.set_nonblocking(true).is_err() { return true }
        let r = match self.tcp.peek(&mut [0]) { Ok(n) => n == 0, Err(e) => e.kind() != ErrorKind::WouldBlock };
        self.tcp.set_nonblocking(false).is_err() || r
    }
    /// Nobody has closed it and nothing unasked has come.
    fn quiet(&self) -> bool {
        if self.tcp.set_nonblocking(true).is_err() { return false }
        let r = matches!(self.tcp.peek(&mut [0]), Err(e) if e.kind() == ErrorKind::WouldBlock);
        self.tcp.set_nonblocking(false).is_ok() && r
    }
}
fn slow(e: Error) -> Error { if e.kind() == ErrorKind::WouldBlock { ErrorKind::TimedOut.into() } else { e } }
impl Read for Conn { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.tcp.set_read_timeout(Some(self.left()?))?; match &mut self.s { Sock::Plain => self.tcp.read(b), Sock::Tls(s) => s.read(b), Sock::Served(s, rest) => s.read(&mut self.tcp, rest, b) }.map_err(slow) } }
impl Write for Conn {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.tcp.set_write_timeout(Some(self.left()?))?; match &mut self.s { Sock::Plain => self.tcp.write(b), Sock::Tls(s) => s.write(b), Sock::Served(s, _) => s.give(b) }.map_err(slow) }
    fn flush(&mut self) -> std::io::Result<()> { match &mut self.s { Sock::Plain => self.tcp.flush(), Sock::Tls(s) => s.flush(), Sock::Served(..) => Ok(()) }.map_err(slow) }
}
/// A fault of the net in words.
pub fn why(e: &Error) -> String {
    if let Some(x) = e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) { return told(x) }
    match e.kind() { ErrorKind::TimedOut | ErrorKind::WouldBlock => "время ожидания истекло".into(), ErrorKind::ConnectionRefused => "в соединении отказано".into(), ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe => "соединение разорвано".into(), ErrorKind::UnexpectedEof => "соединение закрыто раньше времени".into(), _ => e.to_string() }
}
fn told(e: &rustls::Error) -> String {
    use rustls::CertificateError as C;
    match e {
        rustls::Error::InvalidCertificate(c) => format!("сертификат сервера не принят: {}", match c {
            C::Expired | C::ExpiredContext { .. } => "срок его действия истёк".into(), C::NotValidYet | C::NotValidYetContext { .. } => "срок его действия ещё не начался".into(), C::UnknownIssuer => "он выдан неизвестным центром".into(),
            C::NotValidForName | C::NotValidForNameContext { .. } => "он выдан другому серверу".into(), C::Revoked => "он отозван".into(), c => format!("{c:?}"),
        }),
        e => e.to_string(),
    }
}
/// How long one address is waited for before the next one is tried beside it.
const HEAD_START: Duration = Duration::from_millis(250);

/// Every address the name has is tried, each a moment after the one before it: a dead one does not take the time of the others.
pub fn connect(host: &str, port: u16, idle: Duration, all: Duration) -> R<Conn> {
    let bad = |x: String| format!("нет соединения с {host}:{port}: {x}");
    let list: Vec<_> = (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|_| bad("имя сервера не найдено".into()))?.collect();

    match list[..] {
        [] => Err("у имени нет адресов".to_string()),
        [only] => TcpStream::connect_timeout(&only, idle.min(all)).map_err(|x| why(&x)),
        _ => first_of(&list, idle.min(all)),
    }.map(|tcp| Conn::plain(tcp, idle, all)).map_err(bad)
}
/// The connection of the address that answers first; without any, the fault of the last one.
fn first_of(list: &[SocketAddr], patience: Duration) -> R<TcpStream> {
    let till = Instant::now() + patience;
    let (tx, answers) = std::sync::mpsc::channel();
    let mut waiting = list.iter().copied();
    let mut begun = 0;
    let mut last = String::new();

    loop {
        let left = till.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err("время ожидания истекло".into()) }
        let next = waiting.next();
        if let Some(address) = next {
            let tx = tx.clone();
            begun += 1;
            std::thread::spawn(move || { let _ = tx.send(TcpStream::connect_timeout(&address, left)); });
        }
        if begun == 0 { return Err(last) }
        let Ok(answer) = answers.recv_timeout(if waiting.len() > 0 { HEAD_START.min(left) } else { left }) else { continue };
        begun -= 1;
        match answer { Ok(tcp) => return Ok(tcp), Err(x) => last = why(&x) }
    }
}
/// Certificates of a file, there must be some.
pub(crate) fn certificates(f: &str) -> R<Vec<CertificateDer<'static>>> {
    let all = CertificateDer::pem_file_iter(f).and_then(|i| i.collect::<Result<Vec<_>, _>>()).map_err(|x| format!("Сертификаты удостоверяющих центров, {f}: {x}"))?;
    if all.is_empty() { Err(format!("Сертификаты удостоверяющих центров, {f}: в файле нет сертификатов PEM")) } else { Ok(all) }
}
/// The centres of a file, or those the system trusts.
pub(crate) fn roots(file: Option<&str>) -> R<RootCertStore> {
    let mut roots = RootCertStore::empty();
    match file {
        Some(f) => for c in certificates(f)? { roots.add(c).map_err(|x| format!("Сертификаты удостоверяющих центров, {f}: {x}"))? },
        None => { roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs); if roots.is_empty() { return Err("В системе не найдены сертификаты удостоверяющих центров: проверить сервер нечем. Укажите СертификатыУдостоверяющихЦентровФайл".into()) } }
    }
    Ok(roots)
}
/// Whose signature is trusted: that of the system, or of the certificates in a file. `client`: a file with a certificate of ours and its key.
pub fn trust(file: Option<&str>, client: Option<&str>) -> R<Arc<ClientConfig>> {
    static SYSTEM: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if file.is_none() && client.is_none() { if let Some(c) = SYSTEM.get() { return Ok(c.clone()) } }
    let roots = roots(file)?;
    // `ring` has no exchange of keys that stands against quantum computers; the other provider needs cmake and a big C library
    #[allow(deprecated)]
    let b = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().map_err(|x| x.to_string())?.with_root_certificates(roots);
    let c = match client {
        None => b.with_no_client_auth(),
        Some(f) => {
            let certs = CertificateDer::pem_file_iter(f).and_then(|i| i.collect::<Result<Vec<_>, _>>()).map_err(|x| format!("Сертификат клиента, {f}: {x}"))?;
            if certs.is_empty() { return Err(format!("Сертификат клиента, {f}: в файле нет сертификата PEM")) }
            // what the library says of a key could hold a part of the file: it is not told
            let key = PrivateKeyDer::from_pem_file(f).map_err(|_| format!("Сертификат клиента, {f}: нет закрытого ключа PEM без пароля. Ключи с паролем и файлы PFX пока не поддерживаются"))?;
            b.with_client_auth_cert(certs, key).map_err(|x| format!("Сертификат клиента, {f}: {x}"))?
        }
    };
    let c = Arc::new(c);
    if file.is_none() && client.is_none() { let _ = SYSTEM.set(c.clone()); }
    Ok(c)
}

/// A connection that may serve the next request. `to`: whom it leads to.
pub struct Link { pub r: BufReader<Conn>, pub to: String, pub since: Instant }
impl Link {
    pub fn new(c: Conn, to: String) -> Link { Link { r: BufReader::with_capacity(16 << 10, c), to, since: Instant::now() } }
    pub fn fresh(&self) -> bool { self.since.elapsed() < Duration::from_secs(60) && self.r.buffer().is_empty() && self.r.get_ref().quiet() }
}

/// The first line and the fields, in the order they came.
#[derive(Debug, Default, Clone)]
pub struct Head { pub first: String, pub fields: Vec<(String, String)> }
impl Head {
    pub fn get(&self, name: &str) -> Option<&str> { self.fields.iter().find(|f| f.0.eq_ignore_ascii_case(name)).map(|f| &*f.1) }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> { self.fields.iter().filter(move |f| f.0.eq_ignore_ascii_case(name)).map(|f| &*f.1) }
    /// Whether a list of words in a field has this one.
    pub fn says(&self, name: &str, word: &str) -> bool { self.all(name).any(|v| v.split(',').any(|w| w.trim().eq_ignore_ascii_case(word))) }
}
fn wrong(t: &str) -> Error { Error::new(ErrorKind::InvalidData, t) }
/// A sign that a name of a field and a method may have.
pub fn token(t: &str) -> bool { !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)) }
/// `None`: the other side has closed the connection before the first byte.
pub fn read_head(r: &mut impl BufRead) -> std::io::Result<Option<Head>> {
    let (mut h, mut size, mut first) = (Head::default(), 0, true);
    loop {
        let mut l = vec![];
        let n = r.by_ref().take((HEAD - size + 1) as u64).read_until(b'\n', &mut l)?;
        size += n;
        if size > HEAD { return Err(wrong("слишком длинный заголовок")) }
        if n == 0 && first && h.first.is_empty() { return Ok(None) }
        if l.last() != Some(&b'\n') { return Err(ErrorKind::UnexpectedEof.into()) }
        l.pop();
        if l.last() == Some(&b'\r') { l.pop(); }
        if l.iter().any(|b| matches!(b, 0 | b'\r')) { return Err(wrong("недопустимый знак в заголовке")) }
        // what is not UTF-8 is taken letter by letter: nothing may be lost
        let l = String::from_utf8(l).unwrap_or_else(|x| x.into_bytes().iter().map(|b| *b as char).collect());
        if first {
            // an empty line before a message is forgiven
            if l.is_empty() { continue }
            h.first = l;
            first = false;
            continue
        }
        if l.is_empty() { return Ok(Some(h)) }
        // a line that goes on is out of use, and it hides fields from those who still know it
        let (n, v) = l.split_once(':').filter(|x| token(x.0)).ok_or_else(|| wrong("неверная строка заголовка"))?;
        h.fields.push((n.into(), v.trim().into()));
    }
}
/// How long a body is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Size { Exact(u64), Chunked, /** Until the connection is closed. */ Close }
/// By the fields; `None`: they say nothing. Two different lengths, or a length and pieces at once, is how requests are hidden in each other: refused.
pub fn size(h: &Head) -> std::io::Result<Option<Size>> {
    let mut n = None;
    for v in h.all("Content-Length").flat_map(|v| v.split(',')) {
        let v = v.trim();
        let x: u64 = v.parse().ok().filter(|_| v.bytes().all(|b| b.is_ascii_digit())).ok_or_else(|| wrong("неверный Content-Length"))?;
        if n.is_some_and(|n| n != x) { return Err(wrong("разные Content-Length")) }
        n = Some(x);
    }
    let coded: Vec<String> = h.all("Transfer-Encoding").flat_map(|v| v.split(',')).map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty()).collect();
    match coded.as_slice() { [] => Ok(n.map(Size::Exact)), [c] if c == "chunked" => if n.is_some() { Err(wrong("Content-Length вместе с Transfer-Encoding")) } else { Ok(Some(Size::Chunked)) }, _ => Err(wrong("неизвестный Transfer-Encoding")) }
}
pub const LONG: &str = "данных больше, чем разрешено";
/// Reads a body piece by piece; more than `max` bytes is an error.
pub fn read_body(r: &mut impl BufRead, size: Size, max: u64, mut to: impl FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<u64> {
    let mut all = 0u64;
    let mut buf = vec![0; 32 << 10];
    let mut some = |r: &mut dyn BufRead, mut n: u64, end: bool, all: &mut u64| -> std::io::Result<()> {
        while n > 0 {
            let k = match r.read(&mut buf[..n.min(32 << 10) as usize]) { Ok(k) => k, Err(e) if e.kind() == ErrorKind::Interrupted => continue, Err(e) => return Err(e) };
            if k == 0 { return if end { Ok(()) } else { Err(ErrorKind::UnexpectedEof.into()) } }
            *all += k as u64;
            if *all > max { return Err(wrong(LONG)) }
            to(&buf[..k])?;
            n -= k as u64;
        }
        Ok(())
    };
    let line = |r: &mut dyn BufRead| -> std::io::Result<String> { let mut l = vec![]; Read::take(&mut *r, 4097).read_until(b'\n', &mut l)?; if l.last() != Some(&b'\n') { return Err(if l.len() > 4096 { wrong("неверная часть тела") } else { ErrorKind::UnexpectedEof.into() }) } Ok(String::from_utf8_lossy(&l).trim_end_matches(['\r', '\n']).to_string()) };
    match size {
        Size::Exact(n) => { if n > max { return Err(wrong(LONG)) } some(r, n, false, &mut all)? }
        Size::Close => some(r, u64::MAX, true, &mut all)?,
        Size::Chunked => {
            loop {
                let l = line(r)?;
                let t = l.split(';').next().unwrap_or("").trim();
                let n = u64::from_str_radix(t, 16).ok().filter(|_| t.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| wrong("неверная часть тела"))?;
                if n == 0 { break }
                if n > max { return Err(wrong(LONG)) }
                some(r, n, false, &mut all)?;
                if !line(r)?.is_empty() { return Err(wrong("неверная часть тела")) }
            }
            // fields after the body: read and left out
            let mut left = HEAD;
            loop { let l = line(r)?; if l.is_empty() { break } left = left.checked_sub(l.len()).ok_or_else(|| wrong("слишком длинный заголовок"))? }
        }
    }
    Ok(all)
}
/// The name of a server for the net: letters that are not Latin go in punycode (RFC 3492).
pub fn host(name: &str) -> R<String> {
    let bad = || format!("Неверное имя сервера: «{}»", name.chars().filter(|c| !c.is_control()).collect::<String>());
    let n = name.trim().to_lowercase().replace(['。', '．'], ".");
    if n.is_empty() || n.contains(|c: char| c.is_whitespace() || c.is_control() || "/@?#\\\"'<>%".contains(c)) { return Err(bad()) }
    // an address of version 6 has colons
    if n.contains(':') { return if n.trim_matches(['[', ']']).parse::<std::net::Ipv6Addr>().is_ok() { Ok(format!("[{}]", n.trim_matches(['[', ']']))) } else { Err(bad()) } }
    Ok(n.split('.').map(|l| if l.is_ascii() { l.to_string() } else { format!("xn--{}", punycode(l)) }).collect::<Vec<_>>().join("."))
}
fn punycode(l: &str) -> String {
    let c: Vec<u32> = l.chars().map(|c| c as u32).collect();
    let mut out: String = l.chars().filter(char::is_ascii).collect();
    let base = out.len() as u32;
    if base > 0 { out.push('-') }
    let (mut n, mut delta, mut bias, mut done) = (128u32, 0u32, 72u32, base);
    while (done as usize) < c.len() {
        let m = c.iter().copied().filter(|x| *x >= n).min().unwrap_or(n);
        delta = delta.wrapping_add((m - n).wrapping_mul(done + 1));
        n = m;
        for x in &c {
            if *x < n { delta += 1 }
            if *x != n { continue }
            let (mut q, mut k) = (delta, 36);
            loop {
                let t = if k <= bias { 1 } else { (k - bias).min(26) };
                let d = if q < t { q } else { t + (q - t) % (36 - t) };
                out.push(char::from(if d < 26 { b'a' + d as u8 } else { b'0' + (d - 26) as u8 }));
                if q < t { break }
                q = (q - t) / (36 - t);
                k += 36;
            }
            // the next step is as long as the last ones were
            let mut d = delta / if done == base { 700 } else { 2 };
            d += d / (done + 1);
            let mut k = 0;
            while d > 455 { d /= 35; k += 36 }
            bias = k + 36 * d / (d + 38);
            delta = 0;
            done += 1;
        }
        delta += 1;
        n += 1;
    }
    out
}
/// Bytes as `%D0%90`. `keep`: which ASCII signs stay besides letters and digits.
pub fn percent(t: &str, keep: &str) -> String { let mut o = String::new(); for b in t.bytes() { if b.is_ascii_alphanumeric() || b.is_ascii() && keep.contains(b as char) { o.push(b as char) } else { o += &format!("%{b:02X}") } } o }
/// Back. What only looks like a code stays as it is.
pub fn unpercent(t: &str, plus: bool) -> Vec<u8> {
    let b = t.as_bytes();
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    let digit = |i: usize| b.get(i).and_then(|c| (*c as char).to_digit(16)).map(|d| d as u8);
    while i < b.len() {
        match (b[i], digit(i + 1), digit(i + 2)) { (b'%', Some(x), Some(y)) => { o.push(x << 4 | y); i += 3 } (b'+', ..) if plus => { o.push(b' '); i += 1 } (c, ..) => { o.push(c); i += 1 } }
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_servers() {
        assert_eq!(host("Пример.испытание").unwrap(), "xn--e1afmkfd.xn--80akhbyknj4f");
        assert_eq!(host("bücher.example.ru").unwrap(), "xn--bcher-kva.example.ru");
        assert_eq!((host(" Example.RU ").unwrap(), host("::1").unwrap(), host("127.0.0.1").unwrap()), ("example.ru".into(), "[::1]".into(), "127.0.0.1".into()));
        for n in ["", "a b", "https://example.ru", "example.ru/x", "a@b", "a\r\nb", "example.ru:80"] { assert!(host(n).is_err(), "{n:?}") }
    }
    #[test]
    fn heads_and_bodies() {
        let head = |t: &str| read_head(&mut t.as_bytes());
        let h = head("GET / HTTP/1.1\r\nHost: a\r\nX: 1, Two\r\n\r\nrest").unwrap().unwrap();
        assert!(h.first == "GET / HTTP/1.1" && h.get("host") == Some("a") && h.says("x", "two") && !h.says("x", "tw"));
        assert!(head("").unwrap().is_none());
        for t in ["GET", "GET / HTTP/1.1\r\nno field\r\n\r\n", "GET / HTTP/1.1\r\nA : b\r\n\r\n", "GET / HTTP/1.1\r\nA: b\r\n c\r\n\r\n", "GET / HTTP/1.1\r\nA: b\rc\r\n\r\n"] { assert!(head(t).is_err(), "{t:?}") }
        assert!(head(&format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "x".repeat(HEAD))).is_err());
        let size_of = |f: &str| size(&head(&format!("X\r\n{f}\r\n")).unwrap().unwrap());
        assert_eq!((size_of("").unwrap(), size_of("Content-Length: 5\r\n").unwrap(), size_of("Transfer-Encoding: Chunked\r\n").unwrap()), (None, Some(Size::Exact(5)), Some(Size::Chunked)));
        for f in ["Content-Length: 5\r\nContent-Length: 6\r\n", "Content-Length: +5\r\n", "Content-Length: 5\r\nTransfer-Encoding: chunked\r\n", "Transfer-Encoding: gzip, chunked\r\n", "Content-Length:\r\n"] { assert!(size_of(f).is_err(), "{f:?}") }
        let body = |t: &str, s: Size, max: u64| { let mut o = vec![]; read_body(&mut t.as_bytes(), s, max, |b| { o.extend(b); Ok(()) }).map(|_| String::from_utf8(o).unwrap()) };
        assert_eq!(body("5;x=y\r\nabcde\r\n1\r\nf\r\n0\r\nT: 1\r\n\r\n", Size::Chunked, 6).unwrap(), "abcdef");
        assert_eq!((body("abcdef", Size::Exact(3), 9).unwrap(), body("abc", Size::Close, 3).unwrap()), ("abc".into(), "abc".into()));
        assert!(body("5\r\nabcde\r\n1\r\nf\r\n0\r\n\r\n", Size::Chunked, 5).is_err() && body("abcd", Size::Close, 3).is_err() && body("ab", Size::Exact(3), 9).is_err() && body("ffffffffffffffff\r\n", Size::Chunked, 9).is_err() && body("+5\r\nabcde\r\n0\r\n\r\n", Size::Chunked, 9).is_err());
    }
    #[test]
    fn percents() {
        assert_eq!(percent("А б/&", "-_.~"), "%D0%90%20%D0%B1%2F%26");
        assert_eq!(unpercent("%D0%90%20+%zz%", false), "А +%zz%".as_bytes());
        assert_eq!(unpercent("a+b", true), b"a b");
    }
}
