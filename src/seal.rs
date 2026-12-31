//! HTTPS of our own server: a certificate from a file, and a connection under TLS that one thread reads while others write to it, as HTTP/2 needs.
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection};
use std::io::{Error, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// One record of TLS holds so much.
const RECORD: usize = 16 << 10;
/// How often the files are looked at: a certificate lives for weeks, and a new one comes without a restart.
const LOOK: Duration = Duration::from_secs(60);
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> { shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) }

struct Loaded { config: Arc<ServerConfig>, changed: [Option<SystemTime>; 2], looked: Instant }
/// The certificate of a server and its key.
pub struct Seal { certificate: PathBuf, key: PathBuf, loaded: Mutex<Loaded> }
impl std::fmt::Debug for Seal { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Seal({})", self.certificate.display()) } }

fn load(certificate: &PathBuf, key: &PathBuf) -> Result<Arc<ServerConfig>, String> {
    let shown = certificate.display();
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(certificate).and_then(Iterator::collect).map_err(|error| format!("Сертификат сервера, {shown}: {error}"))?;
    if chain.is_empty() { return Err(format!("Сертификат сервера, {shown}: в файле нет сертификата PEM")) }
    // what the library says of a key could hold a part of the file: it is not told
    let secret = PrivateKeyDer::from_pem_file(key).map_err(|_| format!("Ключ сертификата, {}: файл не читается или в нём нет закрытого ключа PEM без пароля", key.display()))?;
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|error| error.to_string())?
        .with_no_client_auth().with_single_cert(chain, secret).map_err(|error| match error {
            rustls::Error::InconsistentKeys(_) => format!("Сертификат сервера, {shown}: ключ не от этого сертификата"),
            other => format!("Сертификат сервера, {shown}: {other}"),
        })?;
    // our HTTP/2 is for gRPC only: a browser, which speaks both, must get HTTP/1.1, and programs with gRPC offer nothing but `h2`
    config.alpn_protocols = vec![b"http/1.1".to_vec(), b"h2".to_vec()];
    Ok(Arc::new(config))
}

impl Seal {
    /// Files in PEM; both may be one file.
    pub fn read(certificate: &str, key: &str) -> Result<Seal, String> {
        let (certificate, key) = (PathBuf::from(certificate), PathBuf::from(if key.is_empty() { certificate } else { key }));
        let config = load(&certificate, &key)?;
        let changed = [&certificate, &key].map(|path| changed(path));
        Ok(Seal { certificate, key, loaded: Mutex::new(Loaded { config, changed, looked: Instant::now() }) })
    }

    /// The certificate as it is now. A new one that cannot be read does not stop the server: the old one stays.
    pub fn config(&self) -> Arc<ServerConfig> { self.config_after(LOOK) }

    fn config_after(&self, pause: Duration) -> Arc<ServerConfig> {
        let mut loaded = lock(&self.loaded);
        if loaded.looked.elapsed() >= pause {
            loaded.looked = Instant::now();
            let now = [&self.certificate, &self.key].map(|path| changed(path));
            if now != loaded.changed {
                match load(&self.certificate, &self.key) {
                    Ok(config) => (loaded.config, loaded.changed) = (config, now),
                    Err(error) => eprintln!("HTTP-сервисы: новый сертификат не принят, работает прежний. {error}"),
                }
            }
        }
        loaded.config.clone()
    }
}
fn changed(path: &PathBuf) -> Option<SystemTime> { std::fs::metadata(path).and_then(|about| about.modified()).ok() }

/// The state of TLS for several threads. `out` is taken before `state`, so that records leave in their order while the reader waits for neither.
pub struct Sealed { state: Mutex<ServerConnection>, out: Mutex<TcpStream> }
impl Sealed {
    pub fn new(config: Arc<ServerConfig>, tcp: &TcpStream) -> std::io::Result<Sealed> {
        let state = ServerConnection::new(config).map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
        Ok(Sealed { state: Mutex::new(state), out: Mutex::new(tcp.try_clone()?) })
    }

    /// `rest`: bytes that have come and are not opened yet.
    pub fn read(&self, tcp: &mut TcpStream, rest: &mut Vec<u8>, into: &mut [u8]) -> std::io::Result<usize> {
        if into.is_empty() { return Ok(0) }
        loop {
            let wants_write = {
                let mut state = lock(&self.state);
                let mut opened = 0;
                loop {
                    match state.reader().read(into) {
                        Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                        Ok(count) => { opened = count; break }
                        Err(error) => return Err(error),
                    }
                    if rest.is_empty() { break }
                    let mut unread = &rest[..];
                    state.read_tls(&mut unread)?;
                    let taken = rest.len() - unread.len();
                    rest.drain(..taken);
                    if let Err(error) = state.process_new_packets() {
                        // the other side is told why
                        drop(state);
                        let _ = self.give(&[]);
                        return Err(Error::new(ErrorKind::InvalidData, error))
                    }
                }
                if opened > 0 { return Ok(opened) }
                state.wants_write()
            };
            if wants_write { self.give(&[])?; }
            let mut raw = [0; RECORD];
            match tcp.read(&mut raw)? {
                // the end without a farewell is an error only for one who still waits for something
                0 => { let _ = lock(&self.state).read_tls(&mut std::io::empty()); return lock(&self.state).reader().read(into) }
                count => rest.extend_from_slice(&raw[..count]),
            }
        }
    }

    /// Seals the bytes, no more than one record, and sends them with everything that waits to go.
    pub fn give(&self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut out = lock(&self.out);
        let mut sealed = vec![];
        let count = {
            let mut state = lock(&self.state);
            let count = state.writer().write(&bytes[..bytes.len().min(RECORD)])?;
            while state.wants_write() { state.write_tls(&mut sealed)?; }
            count
        };
        out.write_all(&sealed)?;
        Ok(count)
    }

    pub fn farewell(&self) {
        lock(&self.state).send_close_notify();
        let _ = self.give(&[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> String { format!("{}/tests/net/{name}", env!("CARGO_MANIFEST_DIR")) }

    #[test]
    fn new_certificate_comes_without_a_restart() {
        let folder = std::env::temp_dir().join(format!("registr-seal-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("server.pem");
        std::fs::copy(file("server.pem"), &path).unwrap();
        let seal = Seal::read(&path.to_string_lossy(), "").unwrap();
        let first = seal.config_after(Duration::ZERO);
        assert!(Arc::ptr_eq(&first, &seal.config_after(Duration::ZERO)), "nothing has changed");
        std::fs::write(&path, "no certificate").unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(5)).unwrap();
        assert!(Arc::ptr_eq(&first, &seal.config_after(Duration::ZERO)), "a spoilt file leaves the old one");
        std::fs::copy(file("server.pem"), &path).unwrap();
        // Windows gives a copy the time of its source
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(10)).unwrap();
        assert!(!Arc::ptr_eq(&first, &seal.config_after(Duration::ZERO)), "a good file is taken");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn faults_of_files_are_told_in_words() {
        assert!(Seal::read("/no/such.pem", "").unwrap_err().contains("Сертификат сервера, /no/such.pem"), "the file is named");
        assert!(Seal::read(&file("ca.pem"), "").unwrap_err().contains("нет закрытого ключа"), "a certificate without its key");
    }
}
