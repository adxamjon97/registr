//! TLS to PostgreSQL. The test starts a server of its own with certificates of its own, so it needs `REGISTR_PG` (the wish to test with PostgreSQL at all), the programs of the server and `openssl`; without them it says so and passes.
#![cfg(all(feature = "postgres", unix))]
use registr::db::{Db, Sql};
use registr::pg::Pg;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Server { dir: PathBuf, bin: PathBuf, port: u16, root: bool }
fn ok(c: &mut Command) { let o = c.output().unwrap(); assert!(o.status.success(), "{c:?}: {}", String::from_utf8_lossy(&o.stderr)) }
impl Server {
    fn start() -> Option<Server> {
        std::env::var_os("REGISTR_PG")?;
        let bin = std::env::var_os("REGISTR_PG_BIN").map(PathBuf::from).or_else(|| std::fs::read_dir("/usr/lib/postgresql").ok()?.flatten().map(|e| e.path().join("bin")).find(|b| b.join("initdb").exists()))?;
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let root = Command::new("id").arg("-u").output().is_ok_and(|o| o.stdout.starts_with(b"0\n"));
        let s = Server { dir: std::env::temp_dir().join(format!("registr-pgtls-{}", std::process::id())), bin, port, root };
        std::fs::create_dir_all(&s.dir).unwrap();
        s.make();
        // the server does not work as root
        if root { ok(Command::new("chown").arg("-R").arg("postgres").arg(&s.dir)) }
        let d = s.dir.join("d");
        ok(s.run("initdb").arg("-D").arg(&d).args(["-U", "postgres", "-A", "trust", "--no-sync", "-E", "UTF8"]));
        std::fs::write(d.join("pg_hba.conf"), "local all all trust\nhostssl all safe 127.0.0.1/32 scram-sha-256\nhostnossl all plain 127.0.0.1/32 trust\nhost all postgres 127.0.0.1/32 trust\nhost all postgres ::1/128 trust\n").unwrap();
        s.tell("ssl", "on");
        s.certificate("server");
        ok(s.run("pg_ctl").arg("-D").arg(&d).arg("-l").arg(s.dir.join("log")).arg("-o").arg(format!("-p {} -c listen_addresses=localhost -k {}", s.port, s.dir.display())).args(["-w", "start"]).stdout(Stdio::null()));
        Some(s)
    }
    fn run(&self, p: &str) -> Command {
        let p = self.bin.join(p);
        let mut c = if self.root { let mut c = Command::new("runuser"); c.args(["-u", "postgres", "--"]).arg(p); c } else { Command::new(p) };
        c.current_dir("/");
        c
    }
    /// A centre, what it has signed for `localhost`, and one that signs itself.
    fn make(&self) {
        let s = |a: &[&str]| ok(Command::new("openssl").args(a).current_dir(&self.dir));
        let new = |name: &str, more: &[&str]| s(&[&["req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-keyout", &format!("{name}.key"), "-subj", &format!("/CN={name}")], more].concat());
        new("ca", &["-x509", "-days", "30", "-out", "ca.crt"]);
        new("other", &["-x509", "-days", "30", "-out", "other.crt"]);
        new("own", &["-x509", "-days", "30", "-out", "own.crt", "-addext", "subjectAltName=DNS:localhost"]);
        new("server", &["-out", "server.csr"]);
        std::fs::write(self.dir.join("ext"), "subjectAltName=DNS:localhost\n").unwrap();
        s(&["x509", "-req", "-in", "server.csr", "-CA", "ca.crt", "-CAkey", "ca.key", "-CAcreateserial", "-days", "30", "-extfile", "ext", "-out", "server.crt"]);
    }
    fn tell(&self, name: &str, value: &str) { use std::io::Write; writeln!(std::fs::OpenOptions::new().append(true).open(self.dir.join("d/postgresql.conf")).unwrap(), "{name} = '{value}'").unwrap() }
    fn certificate(&self, name: &str) { for (n, x) in [("ssl_cert_file", "crt"), ("ssl_key_file", "key")] { self.tell(n, &self.dir.join(format!("{name}.{x}")).to_string_lossy()) } }
    fn again(&self) { ok(self.run("pg_ctl").arg("-D").arg(self.dir.join("d")).arg("reload").stdout(Stdio::null())); std::thread::sleep(std::time::Duration::from_millis(700)) }
    fn file(&self, name: &str) -> String { self.dir.join(name).to_string_lossy().replace('/', "%2F") }
    fn url(&self, who: &str, host: &str, more: &str) -> String { format!("postgres://{who}@{host}:{}/postgres?{more}", self.port) }
    fn open(&self, who: &str, host: &str, more: &str) -> Result<bool, String> { Pg::open(&self.url(who, host, more)).and_then(|p| safe(&p)) }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.run("pg_ctl").arg("-D").arg(self.dir.join("d")).args(["-m", "immediate", "-w", "stop"]).stdout(Stdio::null()).status();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
/// Whether the server says that this connection is under TLS.
fn safe(p: &Pg) -> Result<bool, String> { Ok(matches!(p.rows("SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()", &[])?[0][0], Sql::Bool(true))) }
#[track_caller]
fn refused(r: Result<bool, String>, why: &str) { let x = r.expect_err("it has connected"); assert!(x.contains(why), "{x}") }

/// One server for all: the parts go one after another.
#[test]
fn modes_of_a_connection() {
    let Some(s) = Server::start() else { eprintln!("no REGISTR_PG or no programs of PostgreSQL: not tested"); return };
    let p = "postgres";

    // as in libpq the usual way is TLS when the server has it
    for (more, tls) in [("", true), ("sslmode=prefer", true), ("sslmode=disable", false), ("sslmode=require", true)] { assert_eq!(s.open(p, "127.0.0.1", more), Ok(tls), "{more}") }

    let (ca, other, own) = (format!("sslrootcert={}", s.file("ca.crt")), format!("sslrootcert={}", s.file("other.crt")), format!("sslrootcert={}", s.file("own.crt")));
    assert_eq!(s.open(p, "localhost", &format!("sslmode=verify-full&{ca}")), Ok(true));
    // the certificate is for a name and not for an address
    refused(s.open(p, "127.0.0.1", &format!("sslmode=verify-full&{ca}")), "он выдан другому серверу");
    assert_eq!(s.open(p, "127.0.0.1", &format!("sslmode=verify-ca&{ca}")), Ok(true));
    for m in ["verify-full", "verify-ca", "require"] { refused(s.open(p, "localhost", &format!("sslmode={m}&{other}")), "он выдан неизвестным центром") }
    refused(s.open(p, "localhost", "sslmode=verify-full&sslrootcert=system"), "неизвестным центром");

    // rules of the server: one user only with TLS and by a password that is bound to it, another only without
    Pg::open(&s.url(p, "127.0.0.1", "")).unwrap().batch("CREATE ROLE safe LOGIN PASSWORD 'тайна'; CREATE ROLE plain LOGIN SUPERUSER").unwrap();
    let raw = |who: &str, more: &str| { let (c, tls, _) = registr::pg_tls::read(&s.url(who, "127.0.0.1", more)).unwrap(); c.connect(tls).map(|_| ()).map_err(|x| x.to_string()) };
    assert_eq!(raw("safe:%D1%82%D0%B0%D0%B9%D0%BD%D0%B0", "sslmode=require&channel_binding=require"), Ok(()));
    assert!(raw("safe:%D1%82%D0%B0%D0%B9%D0%BD%D0%B0", "sslmode=disable").is_err());
    refused(s.open("plain", "127.0.0.1", "sslmode=require"), "pg_hba.conf");
    // `prefer` tries without it
    assert_eq!(s.open("plain", "127.0.0.1", "sslmode=prefer"), Ok(false));

    // more than the buffers hold, both ways
    let pg = Pg::open(&s.url(p, "localhost", &format!("sslmode=verify-full&{ca}"))).unwrap();
    let long = "Ж".repeat(3_000_000);
    assert!(matches!(&pg.rows("SELECT ?1 || 'я'", &[Sql::Text(long.clone())]).unwrap()[0][0], Sql::Text(t) if t.len() == long.len() + 2 && t.starts_with(&long)));

    // a statement is stopped by a connection as safe
    let db = Db::open(&s.url(p, "127.0.0.1", "sslmode=require")).unwrap();
    let stop = db.stopper();
    let t = std::time::Instant::now();
    let h = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(300)); stop.stop() });
    assert!(db.rows("SELECT pg_sleep(20)::text", &[]).is_err() && t.elapsed().as_secs() < 10);
    h.join().unwrap();

    // a certificate that signs itself, named by the person
    s.certificate("own");
    s.again();
    assert_eq!(s.open(p, "localhost", &format!("sslmode=verify-full&{own}")), Ok(true));
    refused(s.open(p, "127.0.0.1", &format!("sslmode=verify-full&{own}")), "он выдан другому серверу");
    refused(s.open(p, "localhost", &format!("sslmode=verify-full&{ca}")), "неизвестным центром");

    // a server without TLS
    s.tell("ssl", "off");
    s.again();
    assert_eq!(s.open(p, "127.0.0.1", ""), Ok(false));
    refused(s.open(p, "127.0.0.1", "sslmode=require"), "сервер не умеет шифровать");
}
