//! What tests of bytes, nets, services and mail share: a base of their own in a folder of their own.
#![allow(dead_code)]
use registr::interp::Interp;
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Base { pub dir: PathBuf, pub at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
/// The configuration with roles: `Администратор`, `Кладовщик`…
pub fn base() -> Base {
    static N: AtomicU32 = AtomicU32::new(0);
    let s = format!("wire_{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &dir);
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    let at = dir.join("base.db").to_string_lossy().into();
    Base { dir, at }
}
impl Base {
    pub fn open(&self, name: &str) -> Interp { Interp::open_as(&self.dir, &self.at, Login::Name { name: name.into(), password: if name == "Администратор" { "Пароль1".into() } else { String::new() } }).unwrap() }
    /// A file of this base's folder, for the text of a module.
    pub fn file(&self, name: &str) -> String { self.dir.join(name).to_string_lossy().into_owned() }
}
/// Runs a text and gives what is in `Р`.
pub fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
pub fn is(i: &Interp, text: &str, want: &str) { let r = run(i, text); assert_eq!(r.as_deref(), Ok(want), "\n{text}") }
/// The text fails, and the error speaks of this.
#[track_caller]
pub fn fails(i: &Interp, text: &str, with: &str) -> String { let r = run(i, text).expect_err(text); assert!(r.to_lowercase().contains(&with.to_lowercase()), "\n{text}\n{r}"); r }

/// A path of one of the certificates in `tests/net`.
pub fn pem(name: &str) -> String { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/net").join(name).to_string_lossy().into_owned() }
/// The server's side of TLS. `client`: he must show a certificate of our centre.
pub fn tls(cert: &str, client: bool) -> std::sync::Arc<rustls::ServerConfig> {
    use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
    let read = |f: &str| CertificateDer::pem_file_iter(pem(f)).unwrap().map(|c| c.unwrap()).collect::<Vec<_>>();
    #[allow(deprecated)]
    let p = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let b = rustls::ServerConfig::builder_with_provider(p.clone()).with_safe_default_protocol_versions().unwrap();
    let b = if client {
        let mut r = rustls::RootCertStore::empty();
        for c in read("ca.pem") { r.add(c).unwrap() }
        b.with_client_cert_verifier(rustls::server::WebPkiClientVerifier::builder_with_provider(r.into(), p).build().unwrap())
    } else { b.with_no_client_auth() };
    std::sync::Arc::new(b.with_single_cert(read(cert), PrivateKeyDer::from_pem_file(pem(cert)).unwrap()).unwrap())
}
pub trait Both: std::io::Read + std::io::Write + Send {}
impl<T: std::io::Read + std::io::Write + Send> Both for T {}
