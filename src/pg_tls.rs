//! TLS under the connection to PostgreSQL, by the same library as our other requests. `sslmode` in the address says what is asked of it, as in libpq:
//! `disable` never, `allow` and `prefer` (the usual one) when the server has it, `require` always, `verify-ca` with a certificate that a trusted centre has signed, `verify-full` and issued to this very host.
//! Only the last two protect from a server that pretends to be ours. `sslrootcert` names a file with certificates of centres, `system` those the system trusts; without it `~/.postgresql/root.crt`, and when there is none, the system.
//! As in libpq `require` with a file of centres is `verify-ca`. A certificate that signs itself is trusted when it stands in that file.
use postgres::config::{Config, SslMode};
use postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{verify_server_cert_signed_by_trust_anchor, verify_server_name};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme};
use std::future::Future;
use std::io::{Error, ErrorKind, Read, Result as Io, Write};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{ready, Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

type R<T> = Result<T, String>;

/// What is asked of a certificate.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Check { No, Signed, Full }

/// Makes connections safe; kept for orders to stop a statement, which go by connections of their own.
#[derive(Clone)]
pub struct Tls { config: Arc<ClientConfig>, /** The last attempt did not get as far as a safe connection. */ failed: Arc<AtomicBool> }

/// The address read with what concerns TLS. `true`: a connection without it is good enough when this one fails.
pub fn read(url: &str) -> R<(Config, Tls, bool)> {
    let (head, tail) = url.split_once('?').unwrap_or((url, ""));
    let (mut mode, mut file, mut rest) = (None, None, vec![]);
    for p in tail.split('&').filter(|p| !p.is_empty()) {
        match p.split_once('=') { Some(("sslmode", v)) => mode = Some(unescaped(v)?), Some(("sslrootcert", v)) => file = Some(unescaped(v)?).filter(|f| !f.is_empty()), _ => rest.push(p) }
    }
    let mut c: Config = if rest.is_empty() { head.to_string() } else { format!("{head}?{}", rest.join("&")) }.parse().map_err(|x: postgres::Error| crate::db::e(&x))?;
    let own = || std::env::var_os(if cfg!(windows) { "APPDATA" } else { "HOME" }).map(|h| std::path::Path::new(&h).join(if cfg!(windows) { "postgresql/root.crt" } else { ".postgresql/root.crt" })).filter(|f| f.is_file()).map(|f| f.to_string_lossy().into_owned());

    let (ask, check, plain) = match mode.as_deref().unwrap_or("prefer") {
        "disable" => (SslMode::Disable, Check::No, false),
        "allow" | "prefer" => (SslMode::Prefer, Check::No, true),
        "require" => { file = file.or_else(own); (SslMode::Require, if file.is_some() { Check::Signed } else { Check::No }, false) }
        "verify-ca" => { file = file.or_else(own); (SslMode::Require, Check::Signed, false) }
        "verify-full" => { file = file.or_else(own); (SslMode::Require, Check::Full, false) }
        m => return Err(format!("Адрес базы: неизвестный sslmode «{m}». Можно disable, allow, prefer, require, verify-ca, verify-full")),
    };
    // a socket of this computer needs no TLS, and without a name of the server there is nobody to greet
    #[cfg(unix)]
    let local = c.get_hosts().iter().all(|h| matches!(h, postgres::config::Host::Unix(_)));
    #[cfg(not(unix))]
    let local = c.get_hosts().is_empty();
    c.ssl_mode(if local && (plain || !c.get_hosts().is_empty()) { SslMode::Disable } else { ask });

    let roots = if check == Check::No { RootCertStore::empty() } else { crate::http::roots(file.as_deref().filter(|f| *f != "system"))? };
    let own = if check == Check::No { vec![] } else { file.filter(|f| f != "system").map(|f| crate::http::certificates(&f)).transpose()?.unwrap_or_default() };
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let judge = Arc::new(Judge { check, roots, own, provider: provider.clone() });
    let config = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|x| x.to_string())?.dangerous().with_custom_certificate_verifier(judge).with_no_client_auth();
    Ok((c, Tls { config: Arc::new(config), failed: Default::default() }, plain))
}
/// `%2F` → `/`
fn unescaped(t: &str) -> R<String> {
    let (mut out, mut b) = (vec![], t.bytes());
    while let Some(c) = b.next() {
        if c != b'%' { out.push(c); continue }
        let hex = [b.next().unwrap_or(0), b.next().unwrap_or(0)];
        out.push(std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or("Адрес базы: неверный знак после %")?)
    }
    String::from_utf8(out).map_err(|_| "Адрес базы: неверный знак после %".into())
}
/// An error of TLS in words, `None`: it is about something else.
pub fn told(x: &postgres::Error) -> Option<String> {
    let mut at: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(x);
    while let Some(e) = at {
        let why = if e.to_string() == "server does not support TLS" { Some("сервер не умеет шифровать, а sslmode этого требует".to_string()) }
            else { e.downcast_ref::<Error>().filter(|e| e.get_ref().is_some_and(|e| e.is::<rustls::Error>())).map(crate::http::why) };
        if let Some(w) = why { return Some(format!("защищённое соединение с PostgreSQL не установлено: {w}")) }
        at = e.source();
    }
    None
}
impl Tls {
    /// Whether the last connection broke at TLS.
    pub fn failed(&self) -> bool { self.failed.swap(false, Ordering::Relaxed) }
}

/// Looks at the certificate of a server.
#[derive(Debug)]
struct Judge { check: Check, roots: RootCertStore, /** Certificates of the file as they are. */ own: Vec<CertificateDer<'static>>, provider: Arc<CryptoProvider> }
impl ServerCertVerifier for Judge {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, more: &[CertificateDer<'_>], name: &ServerName<'_>, _ocsp: &[u8], now: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        if self.check == Check::No { return Ok(ServerCertVerified::assertion()) }
        let parsed = ParsedCertificate::try_from(cert)?;
        // one that signs itself is no centre and nobody's; the person has named it, so only its days are to be looked at
        if self.own.iter().any(|c| c == cert) { lasts(cert, now)? } else {
            // the library has no word for a stranger that signs itself, only that a centre is no server
            verify_server_cert_signed_by_trust_anchor(&parsed, &self.roots, more, now, self.provider.signature_verification_algorithms.all).map_err(|x| if format!("{x:?}").contains("CaUsedAsEndEntity") { CertificateError::UnknownIssuer.into() } else { x })?
        }
        if self.check == Check::Full { verify_server_name(&parsed, name)? }
        Ok(ServerCertVerified::assertion())
    }
    // the server has the key of its certificate: that is checked in every mode
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { verify_tls12_signature(m, c, s, &self.provider.signature_verification_algorithms) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { verify_tls13_signature(m, c, s, &self.provider.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.provider.signature_verification_algorithms.supported_schemes() }
}

// ---- the few fields of a certificate that the library keeps to itself
/// The first value of DER: its tag, what it holds, what goes after it.
fn der(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (tag, n, b) = (*b.first()?, *b.get(1)?, b.get(2..)?);
    let (n, b) = if n < 128 { (n as usize, b) } else { let k = (n & 127) as usize; if k == 0 || k > 4 { return None } (b.get(..k)?.iter().fold(0, |a, x| a << 8 | *x as usize), &b[k..]) };
    Some((tag, b.get(..n)?, &b[n..]))
}
/// From when and till when it is good, as `20260131235959`.
fn days(cert: &[u8]) -> Option<[String; 2]> {
    let (_, mut b, _) = der(der(cert)?.1)?;
    // the version may be left out; then the number, the algorithm and who has issued it
    if b.first() == Some(&0xA0) { b = der(b)?.2 }
    for _ in 0..3 { b = der(b)?.2 }
    let (_, from, _) = der(b)?;
    let (a, x, rest) = der(from)?;
    let (c, y, _) = der(rest)?;
    let whole = |tag: u8, t: &[u8]| { let t = std::str::from_utf8(t).ok()?.strip_suffix('Z')?; Some(match tag { 0x17 => format!("{}{t}", if t.get(..2)? < "50" { "20" } else { "19" }), 0x18 => t.into(), _ => return None }) };
    Some([whole(a, x)?, whole(c, y)?])
}
fn lasts(cert: &[u8], now: UnixTime) -> Result<(), rustls::Error> {
    let bad = |c| Err(rustls::Error::InvalidCertificate(c));
    let Some([from, till]) = days(cert) else { return bad(CertificateError::BadEncoding) };
    let Ok(t) = jiff::Timestamp::from_second(now.as_secs() as i64) else { return bad(CertificateError::BadEncoding) };
    let t = t.strftime("%Y%m%d%H%M%S").to_string();
    if t < from { bad(CertificateError::NotValidYet) } else if t > till { bad(CertificateError::Expired) } else { Ok(()) }
}
/// `tls-server-end-point` of RFC 5929: the password is proved for this certificate only, so nobody between can pass it on.
fn binding(cert: &[u8]) -> Option<Vec<u8>> {
    let (_, whole, _) = der(cert)?;
    let (_, _, rest) = der(whole)?;
    let (_, of, _) = der(der(rest)?.1)?;
    use ring::digest::{digest, SHA256, SHA384, SHA512};
    let by = match of {
        // sha256, sha1 and md5 with RSA, sha256 and sha1 with ECDSA: all are taken as SHA-256
        [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 4 | 5 | 11] | [0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 2] | [0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 1] => &SHA256,
        [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 12] | [0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 3] => &SHA384,
        [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 13] | [0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 4] => &SHA512,
        _ => return None,
    };
    Some(digest(by, cert).as_ref().to_vec())
}

// ---- the connection
impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> MakeTlsConnect<S> for Tls {
    type Stream = Safe<S>;
    type TlsConnect = Greeting;
    type Error = Error;
    fn make_tls_connect(&mut self, host: &str) -> Io<Greeting> {
        let name = ServerName::try_from(host.trim_matches(['[', ']']).to_string()).map_err(|_| Error::other(format!("неверное имя сервера «{host}»")))?;
        Ok(Greeting { c: ClientConnection::new(self.config.clone(), name).map_err(Error::other)?, failed: self.failed.clone() })
    }
}
pub struct Greeting { c: ClientConnection, failed: Arc<AtomicBool> }
impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> TlsConnect<S> for Greeting {
    type Stream = Safe<S>;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Io<Safe<S>>> + Send>>;
    fn connect(self, io: S) -> Self::Future {
        let mut s = Some(Safe { io, c: self.c, closed: false });
        Box::pin(std::future::poll_fn(move |cx| {
            let Some(x) = s.as_mut() else { return Poll::Ready(Err(Error::other("соединение уже отдано"))) };
            let r = ready!(x.greet(cx));
            if r.is_err() { self.failed.store(true, Ordering::Relaxed) }
            Poll::Ready(r.and_then(|_| s.take().ok_or_else(|| Error::other("соединение уже отдано"))))
        }))
    }
}
/// The bytes of a connection under TLS.
pub struct Safe<S> { io: S, c: ClientConnection, closed: bool }
/// The connection as the library wants it: what is not ready now is `WouldBlock`.
struct Now<'a, 'b, S> { io: &'a mut S, cx: &'a mut Context<'b> }
fn now<T>(p: Poll<Io<T>>) -> Io<T> { match p { Poll::Ready(r) => r, Poll::Pending => Err(ErrorKind::WouldBlock.into()) } }
impl<S: AsyncRead + Unpin> Read for Now<'_, '_, S> { fn read(&mut self, b: &mut [u8]) -> Io<usize> { let mut b = ReadBuf::new(b); now(Pin::new(&mut *self.io).poll_read(self.cx, &mut b))?; Ok(b.filled().len()) } }
impl<S: AsyncWrite + Unpin> Write for Now<'_, '_, S> {
    fn write(&mut self, b: &[u8]) -> Io<usize> { now(Pin::new(&mut *self.io).poll_write(self.cx, b)) }
    fn flush(&mut self) -> Io<()> { now(Pin::new(&mut *self.io).poll_flush(self.cx)) }
}
fn later<T>(r: Io<T>) -> Poll<Io<T>> { match r { Err(e) if e.kind() == ErrorKind::WouldBlock => Poll::Pending, r => Poll::Ready(r) } }
impl<S: AsyncRead + AsyncWrite + Unpin> Safe<S> {
    /// Sends what is ready.
    fn send(&mut self, cx: &mut Context) -> Poll<Io<()>> {
        while self.c.wants_write() { if ready!(later(self.c.write_tls(&mut Now { io: &mut self.io, cx: &mut *cx })))? == 0 { return Poll::Ready(Err(ErrorKind::WriteZero.into())) } }
        Poll::Ready(Ok(()))
    }
    /// Takes what has come; zero: the other side has finished.
    fn take(&mut self, cx: &mut Context) -> Poll<Io<usize>> {
        let n = ready!(later(self.c.read_tls(&mut Now { io: &mut self.io, cx: &mut *cx })))?;
        if let Err(x) = self.c.process_new_packets() {
            // the server gets to know why
            let _ = self.send(cx);
            return Poll::Ready(Err(Error::new(ErrorKind::InvalidData, x)))
        }
        Poll::Ready(Ok(n))
    }
    fn greet(&mut self, cx: &mut Context) -> Poll<Io<()>> {
        loop {
            ready!(self.send(cx))?;
            ready!(Pin::new(&mut self.io).poll_flush(cx))?;
            if !self.c.is_handshaking() { return Poll::Ready(Ok(())) }
            if ready!(self.take(cx))? == 0 { return Poll::Ready(Err(ErrorKind::UnexpectedEof.into())) }
        }
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for Safe<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &mut ReadBuf<'_>) -> Poll<Io<()>> {
        let s = &mut *self;
        if b.remaining() == 0 { return Poll::Ready(Ok(())) }
        loop {
            match s.c.reader().read(b.initialize_unfilled()) {
                Ok(n) => { b.advance(n); return Poll::Ready(Ok(())) }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                // closed without a farewell: messages of PostgreSQL know their own lengths, so a cut one is seen
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Poll::Ready(Ok(())),
                Err(e) => return Poll::Ready(Err(e)),
            }
            ready!(s.take(cx))?;
            // an answer of the protocol itself; what does not go now goes with the next writing
            if let Poll::Ready(r) = s.send(cx) { r? }
        }
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for Safe<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &[u8]) -> Poll<Io<usize>> {
        let s = &mut *self;
        loop {
            // the library holds only so much: nothing is taken while it is full
            let n = s.c.writer().write(b)?;
            let sent = s.send(cx);
            if let Poll::Ready(Err(e)) = sent { return Poll::Ready(Err(e)) }
            if n > 0 || b.is_empty() { return Poll::Ready(Ok(n)) }
            if sent.is_pending() { return Poll::Pending }
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Io<()>> { ready!(self.send(cx))?; Pin::new(&mut self.io).poll_flush(cx) }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Io<()>> {
        if !std::mem::replace(&mut self.closed, true) { self.c.send_close_notify() }
        ready!(self.as_mut().poll_flush(cx))?;
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for Safe<S> {
    fn channel_binding(&self) -> ChannelBinding { self.c.peer_certificates().and_then(|c| binding(c.first()?)).map_or_else(ChannelBinding::none, ChannelBinding::tls_server_end_point) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::pem::PemObject;
    use std::time::Duration;
    /// It signs itself; made for this test.
    const OWN: &[u8] = b"-----BEGIN CERTIFICATE-----
MIIBoDCCAUWgAwIBAgIUeIyreyOhwh9M199LKYP/uPVDKgkwCgYIKoZIzj0EAwIw
GDEWMBQGA1UEAwwNZGIuZXhhbXBsZS5ydTAeFw0yNjEyMjcyMTQzMDFaFw0zNjEy
MjQyMTQzMDFaMBgxFjAUBgNVBAMMDWRiLmV4YW1wbGUucnUwWTATBgcqhkjOPQIB
BggqhkjOPQMBBwNCAAQrMRT5LCkWbzrqDObaj0aNbARxZzIiLQ1NiCAfzEeH+1i2
4CKUTwIbMJ/Y8u3iLqMWrYHRqKNKP9stQKvNeIrqo20wazAdBgNVHQ4EFgQU/Cwx
DleZr6jZ5FNHEVRKuJiSeeUwHwYDVR0jBBgwFoAU/CwxDleZr6jZ5FNHEVRKuJiS
eeUwDwYDVR0TAQH/BAUwAwEB/zAYBgNVHREEETAPgg1kYi5leGFtcGxlLnJ1MAoG
CCqGSM49BAMCA0kAMEYCIQD7nzcbuFjz+UUnoT5cQjlkeo+C1IZuADXuIof7zWer
xwIhAOUiPSdlclX4aE4L455eft/PMpq664mEgvdN6B71HUpG
-----END CERTIFICATE-----";
    fn cert() -> CertificateDer<'static> { CertificateDer::from_pem_slice(OWN).unwrap() }
    #[test]
    fn fields_of_a_certificate() {
        assert_eq!(days(&cert()), Some(["20261227214301".into(), "20361224214301".into()]));
        assert_eq!(binding(&cert()).unwrap().iter().map(|b| format!("{b:02x}")).collect::<String>(), "65c16a1560c569727deeadc7653ea4803820b22fe7a0927a0b3c475adbb9fdfe");
        // cut anywhere it is refused and nothing falls
        for n in 0..cert().len() { let _ = (days(&cert()[..n]), binding(&cert()[..n])); }
        assert_eq!(days(&cert()[..100]), None);
    }
    #[test]
    fn a_certificate_of_its_own_is_good_only_in_its_days() {
        let at = |s: u64| lasts(&cert(), UnixTime::since_unix_epoch(Duration::from_secs(s)));
        assert_eq!(at(1798407780), Err(CertificateError::NotValidYet.into()));
        assert_eq!((at(1798407781), at(2113767781)), (Ok(()), Ok(())));
        assert_eq!(at(2113767782), Err(CertificateError::Expired.into()));
    }
    #[test]
    fn what_the_address_asks() {
        let mode = |u: &str| read(u).map(|(c, _, plain)| (c.get_ssl_mode(), plain));
        assert_eq!(mode("postgres://a@db.example.ru/x"), Ok((SslMode::Prefer, true)));
        assert_eq!(mode("postgres://a@db.example.ru/x?sslmode=disable"), Ok((SslMode::Disable, false)));
        assert_eq!(mode("postgres://a@db.example.ru/x?connect_timeout=5&sslmode=require"), Ok((SslMode::Require, false)));
        assert_eq!(mode("postgres://a@%2Ftmp/x?sslmode=require"), Ok((SslMode::Disable, false)));
        assert!(mode("postgres://a@db.example.ru/x?sslmode=off").unwrap_err().contains("неизвестный sslmode «off»"));
        assert!(mode("postgres://a@db.example.ru/x?sslmode=verify-full&sslrootcert=%2Fno%2Fsuch.crt").unwrap_err().contains("/no/such.crt"));
    }
}
