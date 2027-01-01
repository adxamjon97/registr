//! Windows for browsers: a page, a window of its own for each, the same window after a break.
#![cfg(unix)]
use registr::relay::{Leaf, Relay, Rules};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

const LEAVES: &[Leaf] = &[Leaf { path: "/", kind: "text/html; charset=utf-8", body: b"<title>Registr</title>" }];
/// Says each line back as `<five letters>` with its length before it.
const ECHO: &str = r#"while read -r line; do printf '\005\000\000\000%-5.5s' "$line"; done; printf '\003\000\000\000bye'"#;

fn relay(windows: usize, patience: Duration) -> Relay {
    let program = Box::new(|_: &registr::relay::Guest| { let mut shell = Command::new("sh"); shell.args(["-c", ECHO]); shell });
    Relay::start(Rules { address: "127.0.0.1:0".into(), seal: None, leaves: LEAVES, program, patience, windows }).unwrap()
}
fn head(from: &mut TcpStream) -> String {
    let mut text = vec![];
    let mut byte = [0];
    while !text.ends_with(b"\r\n\r\n") { from.read_exact(&mut byte).unwrap(); text.push(byte[0]) }
    String::from_utf8(text).unwrap()
}
fn page(at: SocketAddr) -> String {
    let mut tcp = TcpStream::connect(at).unwrap();
    tcp.write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let head = head(&mut tcp);
    assert!(head.starts_with("HTTP/1.1 200") && head.contains("HttpOnly; SameSite=Strict"), "{head}");
    head.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().to_string()
}
struct Page(TcpStream);
impl Page {
    fn ask(at: SocketAddr, cookie: &str, origin: &str) -> (String, Page) {
        let mut tcp = TcpStream::connect(at).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(tcp, "GET /window HTTP/1.1\r\nHost: x.example\r\nOrigin: {origin}\r\nCookie: {cookie}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n").unwrap();
        (head(&mut tcp), Page(tcp))
    }
    fn say(&mut self, text: &str) {
        let mut frame = vec![0x81, 0x80 | text.len() as u8, 0, 0, 0, 0];
        frame.extend(text.as_bytes());
        self.0.write_all(&frame).unwrap();
    }
    fn hear(&mut self) -> (u8, String) {
        let mut start = [0; 2];
        self.0.read_exact(&mut start).unwrap();
        let mut body = vec![0; usize::from(start[1])];
        self.0.read_exact(&mut body).unwrap();
        (start[0] & 15, String::from_utf8_lossy(&body).into_owned())
    }
    /// A window that is new for this page: its name.
    fn open(at: SocketAddr, cookie: &str, wanted: &str) -> (Page, String) {
        let (head, mut page) = Page::ask(at, cookie, "http://x.example");
        // the pair of the key and the answer is the one of RFC 6455
        assert!(head.starts_with("HTTP/1.1 101") && head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "{head}");
        page.say(wanted);
        let name = page.hear().1;
        assert_eq!(page.hear(), (2, "again".into()));
        (page, name.strip_prefix("name ").expect("a window").to_string())
    }
}

#[test]
fn a_window_waits_for_its_page() {
    let relay = relay(8, Duration::from_secs(60));
    let (at, cookie) = (relay.address(), page(relay.address()));
    let (mut first, name) = Page::open(at, &cookie, "new");
    first.say("Salom");
    assert_eq!(first.hear(), (2, "Salom".into()));
    drop(first);
    let (mut second, again) = Page::open(at, &cookie, &name);
    assert_eq!((again, relay.windows()), (name.clone(), 1), "the same window");
    second.say("Yana!");
    assert_eq!(second.hear(), (2, "Yana!".into()));
    // a page of another person who has learned the name gets a window of his own
    let (_third, other) = Page::open(at, &page(at), &name);
    assert!(other != name && relay.windows() == 2);
    // another place takes the window: the first one is told
    let (_fourth, _) = Page::open(at, &cookie, &name);
    assert_eq!(second.hear().0, 8, "the page before is closed");
}

#[test]
fn strangers_and_crowds_get_no_window() {
    let relay = relay(1, Duration::from_millis(100));
    let (at, cookie) = (relay.address(), page(relay.address()));
    assert!(Page::ask(at, &cookie, "https://boshqa.example").0.starts_with("HTTP/1.1 403"), "a page of another site");
    assert!(Page::ask(at, "", "http://x.example").0.starts_with("HTTP/1.1 403"), "a page without a cookie");
    let (first, _) = Page::open(at, &cookie, "new");
    let (_, mut second) = Page::ask(at, &cookie, "http://x.example");
    second.say("new");
    assert_eq!(second.hear().1, "bad full");
    // nobody looks at the window: it goes, and there is a place again
    drop(first);
    let begun = Instant::now();
    while relay.windows() > 0 { assert!(begun.elapsed() < Duration::from_secs(8), "the window stays"); std::thread::sleep(Duration::from_millis(20)) }
    let _ = Page::open(at, &cookie, "new");
}
