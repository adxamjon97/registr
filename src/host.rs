//! What a program that works alone on a server needs of the system around it: a request to stop, secrets in files, proxies that may be believed.
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

static ASKED: AtomicBool = AtomicBool::new(false);
/// From now on SIGTERM (systemd, docker, kubernetes) and Ctrl+C only ask to stop; the second one ends the program at once.
/// The first process of a container needs it: the system does not end it by a signal that it does not handle. Windows ends the program at once, as before.
pub fn listen() {
    #[cfg(unix)]
    {
        extern "C" fn stop(_: libc::c_int) { if ASKED.swap(true, SeqCst) { unsafe { libc::_exit(130) } } }
        let f: extern "C" fn(libc::c_int) = stop;
        // SAFETY: the handler touches one atomic and calls `_exit`, both are allowed in it
        unsafe { libc::signal(libc::SIGTERM, f as libc::sighandler_t); libc::signal(libc::SIGINT, f as libc::sighandler_t); }
    }
}
pub fn asked() -> bool { ASKED.load(SeqCst) }
/// Sleeps this long, or until somebody asks to stop: then it is `false`.
pub fn rest(d: Duration) -> bool { let t = std::time::Instant::now(); while !asked() && t.elapsed() < d { std::thread::sleep(Duration::from_millis(100).min(d)) } !asked() }

/// A secret by the name of its variable: `NAME`, or the first line of the file that `NAME_FILE` names, as docker, kubernetes and systemd give them.
pub fn secret(name: &str) -> Result<Option<String>, String> {
    if let Ok(v) = std::env::var(name) { return Ok(Some(v)) }
    let var = format!("{name}_FILE");
    let Some(f) = std::env::var_os(&var).filter(|f| !f.is_empty()) else { return Ok(None) };
    let t = std::fs::read_to_string(&f).map_err(|x| format!("{var}, {}: {x}", f.to_string_lossy()))?;
    Ok(Some(t.lines().next().unwrap_or("").into()))
}

/// Networks by their addresses: `127.0.0.1, 10.0.0.0/8, fd00::/8`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nets(Vec<(u128, u32)>);
/// All addresses in one row; those of version 4 have their place in version 6.
fn wide(a: IpAddr) -> u128 { match a.to_canonical() { IpAddr::V4(a) => a.to_ipv6_mapped().to_bits(), IpAddr::V6(a) => a.to_bits() } }
impl Nets {
    pub fn read(t: &str) -> Result<Nets, String> {
        t.split([',', ' ']).filter(|p| !p.is_empty()).map(|p| {
            let (a, n) = p.split_once('/').map_or((p, None), |x| (x.0, Some(x.1)));
            let a: IpAddr = a.parse().map_err(|_| format!("неверный адрес: {p}"))?;
            let most = if a.is_ipv4() { 32 } else { 128 };
            let n = n.map_or(Ok(most), |n| n.parse().ok().filter(|n| *n <= most).ok_or_else(|| format!("неверный адрес: {p}")))?;
            Ok((wide(a), n + 128 - most))
        }).collect::<Result<_, _>>().map(Nets)
    }
    pub fn has(&self, a: IpAddr) -> bool { let a = wide(a); self.0.iter().any(|(b, n)| (a ^ b).checked_shr(128 - n).unwrap_or(0) == 0) }
}

/// Asks a server that works on this computer whether it is well: `registr health`, for a container that has nothing else to ask with.
pub fn health(at: &str) -> Result<(), String> {
    let mut c = crate::http::connect(at.rsplit_once(':').map_or(at, |x| x.0), at.rsplit_once(':').and_then(|x| x.1.parse().ok()).unwrap_or(8080), Duration::from_secs(3), Duration::from_secs(5))?;
    use std::io::Write;
    c.write_all(format!("GET /healthz HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n").as_bytes()).map_err(|x| crate::http::why(&x))?;
    let h = crate::http::read_head(&mut std::io::BufReader::new(c)).map_err(|x| crate::http::why(&x))?.ok_or("соединение закрыто")?;
    if h.first.split(' ').nth(1) == Some("200") { Ok(()) } else { Err(h.first) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn networks() {
        let n = Nets::read("127.0.0.1, 10.0.0.0/8 fd00::/8,192.168.1.77/24").unwrap();
        for a in ["127.0.0.1", "::ffff:127.0.0.1", "10.200.3.4", "fd12::1", "192.168.1.5"] { assert!(n.has(a.parse().unwrap()), "{a}") }
        for a in ["127.0.0.2", "11.0.0.1", "fe80::1", "192.168.2.1", "::1"] { assert!(!n.has(a.parse().unwrap()), "{a}") }
        assert!(!Nets::read("").unwrap().has("127.0.0.1".parse().unwrap()));
        assert!(Nets::read("0.0.0.0/0").unwrap().has("8.8.8.8".parse().unwrap()) && !Nets::read("0.0.0.0/0").unwrap().has("fd00::1".parse().unwrap()) && Nets::read("::/0").unwrap().has("fd00::1".parse().unwrap()));
        for t in ["example.ru", "10.0.0.0/33", "10.0.0.0/x", "10.0.0"] { assert!(Nets::read(t).is_err(), "{t}") }
    }
    #[test]
    fn secrets() {
        let f = std::env::temp_dir().join(format!("registr-secret-{}", std::process::id()));
        std::fs::write(&f, "слово \r\nещё\n").unwrap();
        std::env::set_var("REGISTR_TRIAL_FILE", &f);
        assert_eq!(secret("REGISTR_TRIAL").unwrap().as_deref(), Some("слово "));
        std::env::set_var("REGISTR_TRIAL", "сам");
        assert_eq!(secret("REGISTR_TRIAL").unwrap().as_deref(), Some("сам"));
        std::env::remove_var("REGISTR_TRIAL");
        std::fs::remove_file(&f).unwrap();
        assert!(secret("REGISTR_TRIAL").unwrap_err().starts_with("REGISTR_TRIAL_FILE"));
        std::env::remove_var("REGISTR_TRIAL_FILE");
        assert_eq!(secret("REGISTR_TRIAL"), Ok(None));
    }
}
