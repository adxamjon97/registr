//! HTTP/2 (RFC 9113) with HPACK (RFC 7541), as much of it as calls with one request and one answer need: `serve` for the server, `Client` for one call after another. gRPC stands on it, see `grpc.rs`.
//! Everything that comes is hostile until it is read: sizes, counts and times have limits, numbers cannot overflow, and whoever breaks the rules loses his connection and nothing else.
//! We never send pushes, priorities or a table of our own fields: a peer needs none of them.
use crate::http::{self, Conn, Head, Size, HEAD};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Error, ErrorKind, Read, Write};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub type Field = (String, String);
/// The connection cannot go on: a code of RFC 9113, 7 and a word for people.
#[derive(Debug, PartialEq)]
pub struct Bad(pub u32, pub &'static str);
pub const NO_ERROR: u32 = 0;
const PROTOCOL: u32 = 1;
const INTERNAL: u32 = 2;
const FLOW: u32 = 3;
const CLOSED: u32 = 5;
const FRAME: u32 = 6;
pub const REFUSED: u32 = 7;
pub const CANCEL: u32 = 8;
const COMPRESSION: u32 = 9;
pub const CALM: u32 = 11;
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

// ---- HPACK
/// The dynamic table a peer may fill: the size that everybody has until told otherwise.
const TABLE: usize = 4096;
#[rustfmt::skip]
const STATIC: [(&str, &str); 61] = [(":authority", ""), (":method", "GET"), (":method", "POST"), (":path", "/"), (":path", "/index.html"), (":scheme", "http"), (":scheme", "https"), (":status", "200"), (":status", "204"), (":status", "206"), (":status", "304"), (":status", "400"), (":status", "404"), (":status", "500"),
    ("accept-charset", ""), ("accept-encoding", "gzip, deflate"), ("accept-language", ""), ("accept-ranges", ""), ("accept", ""), ("access-control-allow-origin", ""), ("age", ""), ("allow", ""), ("authorization", ""), ("cache-control", ""), ("content-disposition", ""), ("content-encoding", ""), ("content-language", ""), ("content-length", ""), ("content-location", ""), ("content-range", ""), ("content-type", ""), ("cookie", ""), ("date", ""), ("etag", ""), ("expect", ""), ("expires", ""), ("from", ""), ("host", ""), ("if-match", ""), ("if-modified-since", ""), ("if-none-match", ""), ("if-range", ""), ("if-unmodified-since", ""), ("last-modified", ""), ("link", ""), ("location", ""), ("max-forwards", ""), ("proxy-authenticate", ""), ("proxy-authorization", ""), ("range", ""), ("referer", ""), ("refresh", ""), ("retry-after", ""), ("server", ""), ("set-cookie", ""), ("strict-transport-security", ""), ("transfer-encoding", ""), ("user-agent", ""), ("vary", ""), ("via", ""), ("www-authenticate", "")];
/// Bits in the code of each byte, one digit of base 36 for each. The codes themselves follow from the lengths: they grow with the length, and with the byte within one length (true for the whole table of RFC 7541, appendix B).
const BITS: &[u8; 256] = b"dnsssssssoussussssssssusssssssss6aacd68baa8b8666555666666678f6cad67777777777777777777777878djde6f56565666577666567655677777fbedskmkkmmmnmnnnnnonoomnonnnnlmnmnnomlkmmnnlnmmolmnnllmlnmnnkmmmnmmnqqkjmnmpqqqrrqopjlqrrqrollqqsrrrkoklmllnmmppooqnqrqqrrrrrsrrrrrq";
const LONGEST: usize = 30;
/// For each length: the first code, how many codes, and where their bytes begin in `signs`.
struct Codes { rows: [(u32, u32, usize); LONGEST + 1], signs: Vec<u16> }
fn codes() -> &'static Codes {
    static C: OnceLock<Codes> = OnceLock::new();
    C.get_or_init(|| {
        let bits = |s: u16| BITS.get(s as usize).map_or(LONGEST, |b| (*b as char).to_digit(36).unwrap_or(0) as usize);
        let mut c = Codes { rows: [(0, 0, 0); LONGEST + 1], signs: vec![] };
        let mut code = 0;
        for n in 1..=LONGEST {
            code <<= 1;
            let from = c.signs.len();
            c.signs.extend((0..=256).filter(|s| bits(*s) == n));
            let many = (c.signs.len() - from) as u32;
            c.rows[n] = (code, many, from);
            code += many;
        }
        c
    })
}
fn unhuffman(b: &[u8]) -> Option<Vec<u8>> {
    let c = codes();
    let mut out = Vec::with_capacity(b.len() * 8 / 5);
    let (mut code, mut n) = (0u32, 0);
    for k in 0..b.len() * 8 {
        code = code << 1 | u32::from(b[k / 8] >> (7 - k % 8) & 1);
        n += 1;
        let (first, many, from) = *c.rows.get(n)?;
        if let Some(d) = code.checked_sub(first).filter(|d| *d < many) {
            // the sign of the end may not stand in a text
            out.push(u8::try_from(*c.signs.get(from + d as usize)?).ok()?);
            (code, n) = (0, 0);
        }
    }
    // what is left is the beginning of the sign of the end, shorter than a byte
    (n < 8 && code == (1 << n) - 1).then_some(out)
}
/// A number whose first `bits` bits stand in the byte at `at`; more than 2^28 is nobody's honest number.
fn int(b: &[u8], at: &mut usize, bits: u32) -> Option<usize> {
    let most = (1usize << bits) - 1;
    let mut n = usize::from(*b.get(*at)?) & most;
    *at += 1;
    if n < most { return Some(n) }
    for shift in [0, 7, 14, 21] { let c = usize::from(*b.get(*at)?); *at += 1; n += (c & 127) << shift; if c < 128 { return Some(n) } }
    None
}
fn put_int(out: &mut Vec<u8>, mark: u8, bits: u32, mut n: usize) {
    let most = (1usize << bits) - 1;
    if n < most { return out.push(mark | n as u8) }
    out.push(mark | most as u8);
    n -= most;
    while n >= 128 { out.push(n as u8 | 128); n >>= 7 }
    out.push(n as u8);
}
/// A text and its size in bytes; what is not UTF-8 is taken letter by letter, as in HTTP/1.1.
fn text(b: &[u8], at: &mut usize) -> Option<(String, usize)> {
    let packed = b.get(*at)? & 128 != 0;
    let n = int(b, at, 7)?;
    let raw = b.get(*at..at.checked_add(n)?)?;
    *at += n;
    let raw = if packed { unhuffman(raw)? } else { raw.to_vec() };
    let n = raw.len();
    Some((String::from_utf8(raw).unwrap_or_else(|x| x.into_bytes().iter().map(|b| *b as char).collect()), n))
}
/// Reads blocks of fields, and remembers what the peer has put into the table.
pub struct Decoder { table: VecDeque<(String, String, usize)>, size: usize, max: usize }
impl Default for Decoder { fn default() -> Decoder { Decoder { table: VecDeque::new(), size: 0, max: TABLE } } }
impl Decoder {
    fn fit(&mut self, room: usize) { while self.size > room { match self.table.pop_back() { Some(x) => self.size -= x.2, None => self.size = 0 } } }
    fn at(&self, n: usize) -> Option<(String, String, usize)> {
        let n = n.checked_sub(1)?;
        match STATIC.get(n) { Some(x) => Some((x.0.into(), x.1.into(), x.0.len() + x.1.len() + 32)), None => self.table.get(n - STATIC.len()).cloned() }
    }
    /// `max`: bytes of all fields as RFC 9113, 6.5.2 counts them. A few bytes may name a long field a thousand times, so it is counted while it is read.
    pub fn read(&mut self, b: &[u8], max: usize) -> Result<Vec<Field>, Bad> {
        let bad = Bad(COMPRESSION, "HPACK");
        let (mut out, mut at, mut all) = (vec![], 0, 0usize);
        while let Some(&c) = b.get(at) {
            let one = if c & 128 != 0 { int(b, &mut at, 7).and_then(|n| self.at(n)) } else if c & 0xE0 == 0x20 {
                // the size of the table changes: only before the fields
                match int(b, &mut at, 5) { Some(n) if out.is_empty() && n <= TABLE => { self.max = n; self.fit(n); continue } _ => return Err(bad) }
            } else {
                let keep = c & 64 != 0;
                let n = int(b, &mut at, if keep { 6 } else { 4 });
                let name = match n { Some(0) => text(b, &mut at), Some(n) => self.at(n).map(|x| { let l = x.0.len(); (x.0, l) }), None => None };
                let f = name.and_then(|n| text(b, &mut at).map(|v| (n.0, v.0, n.1 + v.1 + 32)));
                if let Some(f) = f.as_ref().filter(|_| keep) { if f.2 > self.max { self.fit(0) } else { self.fit(self.max - f.2); self.size += f.2; self.table.push_front(f.clone()) } }
                f
            };
            let Some((n, v, size)) = one else { return Err(bad) };
            all += size;
            if all > max { return Err(Bad(CALM, "too many fields")) }
            out.push((n, v));
        }
        Ok(out)
    }
}
/// Fields as a block. The table of the peer is not used, and those who pass passwords on are asked not to remember them.
pub fn block(fields: &[Field]) -> Vec<u8> {
    let mut o = vec![];
    for (n, v) in fields {
        if let Some(k) = STATIC.iter().position(|x| x.0 == n && x.1 == v && !v.is_empty()) { put_int(&mut o, 128, 7, k + 1); continue }
        let mark = if matches!(&**n, "authorization" | "cookie" | "set-cookie" | "proxy-authorization") { 16 } else { 0 };
        match STATIC.iter().position(|x| x.0 == n) { Some(k) => put_int(&mut o, mark, 4, k + 1), None => { o.push(mark); put_int(&mut o, 0, 7, n.len()); o.extend(n.as_bytes()) } }
        put_int(&mut o, 0, 7, v.len());
        o.extend(v.as_bytes());
    }
    o
}

// ---- frames
const DATA: u8 = 0;
const HEADERS: u8 = 1;
const PRIORITY: u8 = 2;
const RESET: u8 = 3;
const SETTINGS: u8 = 4;
const PUSH: u8 = 5;
const PING: u8 = 6;
const GOAWAY: u8 = 7;
const WINDOW: u8 = 8;
const MORE: u8 = 9;
/// Flags: the last frame of a stream (an acknowledgement in frames of the connection), the last piece of fields, padding, a priority inside.
const END: u8 = 1;
const ACK: u8 = 1;
const WHOLE: u8 = 4;
const PADDED: u8 = 8;
const RANKED: u8 = 32;
/// The longest frame we take: nobody may send a longer one without our word.
const LONG: usize = 16 << 10;
/// Pieces of one block of fields: a flood of CONTINUATION ends here.
const PIECES: usize = 64;
const MOST: i64 = i32::MAX as i64;
fn frame(o: &mut Vec<u8>, kind: u8, flags: u8, id: u32, body: &[u8]) { o.extend(&(body.len() as u32).to_be_bytes()[1..]); o.extend([kind, flags]); o.extend(id.to_be_bytes()); o.extend(body) }
fn heads(o: &mut Vec<u8>, id: u32, fields: &[Field], end: bool, long: usize) {
    let b = block(fields);
    let n = b.chunks(long).count().max(1);
    if b.is_empty() { return frame(o, HEADERS, WHOLE | if end { END } else { 0 }, id, &[]) }
    for (k, p) in b.chunks(long).enumerate() { frame(o, if k == 0 { HEADERS } else { MORE }, if k == 0 && end { END } else { 0 } | if k + 1 == n { WHOLE } else { 0 }, id, p) }
}
fn window(o: &mut Vec<u8>, id: u32, n: i64) { frame(o, WINDOW, 0, id, &(n as u32).to_be_bytes()) }
fn reset(id: u32, code: u32) -> Vec<u8> { let mut o = vec![]; frame(&mut o, RESET, 0, id, &code.to_be_bytes()); o }
fn number(b: &[u8]) -> u32 { b.iter().take(4).fold(0, |n, b| n << 8 | u32::from(*b)) }
enum Got { Head(u32, bool, Vec<Field>), Data { id: u32, end: bool, /** With the padding: so much of the window it took. */ size: i64, body: Vec<u8> }, Reset(u32, u32), /** Only the last word about each: the window of a new stream and the length of a frame. */ Settings(Option<i64>, Option<usize>), Acked, Ping([u8; 8], bool), Away(u32), Window(u32, i64), Other }
/// Bytes that have come, and frames made of them.
#[derive(Default)]
struct Feed { b: Vec<u8>, at: usize, fields: Decoder, /** A block of fields that is not whole yet. */ open: Option<(u32, bool, Vec<u8>, usize)> }
impl Feed {
    fn add(&mut self, b: &[u8]) { if self.at == self.b.len() { self.b.clear(); self.at = 0 } else if self.at > 1 << 16 { self.b.drain(..self.at); self.at = 0 } self.b.extend(b) }
    /// Something has begun and has not ended.
    fn half(&self) -> bool { self.at < self.b.len() || self.open.is_some() }
    fn next(&mut self) -> Result<Option<Got>, Bad> {
        loop {
            let rest = &self.b[self.at..];
            if rest.len() < 9 { return Ok(None) }
            let (size, kind, flags, id) = (number(&rest[..3]) as usize, rest[3], rest[4], number(&rest[5..9]) & 0x7FFF_FFFF);
            if size > LONG { return Err(Bad(FRAME, "a frame is too long")) }
            let Some(body) = rest.get(9..9 + size) else { return Ok(None) };
            self.at += 9 + size;
            let wrong = |t| Err(Bad(PROTOCOL, t));
            if self.open.is_some() != (kind == MORE) { return wrong("CONTINUATION") }
            if matches!(kind, SETTINGS | PING | GOAWAY) && id != 0 || matches!(kind, DATA | HEADERS | PRIORITY | RESET | MORE) && id == 0 { return wrong("the stream of a frame") }
            let fixed = match kind { PRIORITY => Some(5), RESET | WINDOW => Some(4), PING => Some(8), _ => None };
            if fixed.is_some_and(|n| n != size) || kind == GOAWAY && size < 8 { return Err(Bad(FRAME, "the length of a frame")) }
            let mut bare = body;
            if matches!(kind, DATA | HEADERS) && flags & PADDED != 0 {
                let Some((n, b)) = bare.split_first() else { return Err(Bad(FRAME, "padding")) };
                let Some(n) = b.len().checked_sub(usize::from(*n)) else { return wrong("padding") };
                bare = &b[..n];
            }
            return Ok(Some(match kind {
                DATA => Got::Data { id, end: flags & END != 0, size: size as i64, body: bare.to_vec() },
                HEADERS | MORE => {
                    if kind == HEADERS && flags & RANKED != 0 { bare = match bare.get(5..) { Some(b) => b, None => return Err(Bad(FRAME, "priority")) } }
                    let (of, end, mut b, n) = self.open.take().unwrap_or((id, flags & END != 0, vec![], 0));
                    if of != id { return wrong("CONTINUATION") }
                    b.extend(bare);
                    if b.len() > HEAD || n >= PIECES { return Err(Bad(CALM, "too many fields")) }
                    if flags & WHOLE == 0 { self.open = Some((of, end, b, n + 1)); continue }
                    Got::Head(id, end, self.fields.read(&b, HEAD)?)
                }
                RESET => Got::Reset(id, number(body)),
                SETTINGS if flags & ACK != 0 => if size == 0 { Got::Acked } else { return Err(Bad(FRAME, "SETTINGS")) },
                SETTINGS => {
                    if size % 6 != 0 { return Err(Bad(FRAME, "SETTINGS")) }
                    let (mut first, mut long) = (None, None);
                    for s in body.chunks_exact(6) {
                        let v = number(&s[2..]);
                        match u16::from_be_bytes([s[0], s[1]]) {
                            2 if v > 1 => return wrong("SETTINGS"),
                            4 => if i64::from(v) > MOST { return Err(Bad(FLOW, "SETTINGS")) } else { first = Some(i64::from(v)) },
                            5 => if (16_384..=16_777_215).contains(&v) { long = Some(v as usize) } else { return wrong("SETTINGS") },
                            // the table: we use none
                            _ => {}
                        }
                    }
                    Got::Settings(first, long)
                }
                // we have refused them, or he is a client
                PUSH => return wrong("PUSH_PROMISE"),
                PING => { let mut p = [0; 8]; p.copy_from_slice(body); Got::Ping(p, flags & ACK != 0) }
                GOAWAY => Got::Away(number(body) & 0x7FFF_FFFF),
                WINDOW => Got::Window(id, i64::from(number(body) & 0x7FFF_FFFF)),
                _ => Got::Other,
            }))
        }
    }
}
/// Fields that speak of a connection of HTTP/1.1: there is no place for them here (RFC 9113, 8.2.2).
pub fn of_connection(n: &str) -> bool { ["connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade"].iter().any(|x| n.eq_ignore_ascii_case(x)) }
/// A request as HTTP/1.1 would have it, so that all rules are the same; `None`: it is malformed (RFC 9113, 8).
fn request(fields: Vec<Field>) -> Option<Head> {
    let mut own: [Option<String>; 4] = Default::default();
    let mut rest: Vec<Field> = vec![];
    for (n, v) in fields {
        if v.contains(['\r', '\n', '\0']) || v.starts_with([' ', '\t']) || v.ends_with([' ', '\t']) { return None }
        if n.starts_with(':') {
            let k = [":method", ":scheme", ":authority", ":path"].iter().position(|x| *x == n)?;
            if !rest.is_empty() || own[k].is_some() { return None }
            own[k] = Some(v);
            continue
        }
        if !http::token(&n) || n.bytes().any(|b| b.is_ascii_uppercase()) || of_connection(&n) || n == "te" && v != "trailers" { return None }
        rest.push((n, v));
    }
    let [method, scheme, host, path] = own;
    let (method, path) = (method?, path?);
    if !matches!(&*scheme?, "http" | "https") || !http::token(&method) || !path.starts_with('/') || path.contains(|c: char| c.is_whitespace() || c.is_control()) { return None }
    let named = rest.iter().find(|f| f.0 == "host").map(|f| f.1.clone());
    if let (Some(a), Some(b)) = (&host, &named) { if a != b { return None } }
    rest.retain(|f| f.0 != "host");
    rest.insert(0, ("Host".into(), host.or(named)?));
    Some(Head { first: format!("{method} {path} HTTP/1.1"), fields: rest })
}

// ---- the server
/// What the server of services gives: places, and answers.
pub trait House: Sync {
    /// No new requests.
    fn closing(&self) -> bool;
    /// Whether there is room for one more request; `leave` is called when it is over.
    fn enter(&self) -> bool;
    fn leave(&self);
    fn answer(&self, h: &Head, b: &mut Body) -> Reply;
}
pub struct Reply { pub code: u16, pub fields: Vec<Field>, pub body: Box<dyn Read>, pub size: u64, /** Fields after the body. */ pub tail: Vec<Field> }
/// `head`: how long a client may be silent or be writing one frame, `request`: a whole request and a whole answer.
pub struct Rules { pub head: Duration, pub request: Duration }
/// Requests of one connection at a time. Those that the client has thrown away count until their work is over: else a flood of them (CVE-2023-44487) would have no limit.
pub const STREAMS: usize = 100;
/// What may lie here unread, of one stream and of all of them.
const ROOM: i64 = 256 << 10;
const ROOM_ALL: i64 = 512 << 10;
/// In a second: requests thrown away or refused, frames that bring nothing, small ones of any kind.
const RESETS: u32 = 200;
const IDLE: u32 = 500;
const SMALL: u32 = 50_000;
#[derive(Default)]
struct Stream { /** So much he lets us send. */ out: i64, /** So much he may send yet. */ room: i64, got: Vec<u8>, ended: bool, reset: bool, /** Bytes that `content-length` has promised. */ left: Option<u64> }
struct State { streams: HashMap<u32, Stream>, out: i64, first: i64, long: usize, room: i64, owed: i64, dead: bool, active: usize }
struct Side { st: Mutex<State>, turn: Condvar, w: Mutex<Conn>, request: Duration }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }
impl Side {
    fn write(&self, b: &[u8]) -> bool {
        if b.is_empty() { return true }
        let mut w = lock(&self.w);
        w.till = Instant::now() + self.request;
        let good = w.write_all(b).and_then(|_| w.flush()).is_ok();
        drop(w);
        if !good { lock(&self.st).dead = true; self.turn.notify_all() }
        good
    }
    /// Bytes have been read or thrown away: the client may send as many again.
    fn credit(st: &mut State, n: i64, o: &mut Vec<u8>) { st.owed += n; if st.owed >= ROOM_ALL / 2 { window(o, 0, st.owed); st.room += st.owed; st.owed = 0 } }
    /// Waits until bytes may go, and says how many; `None`: nobody wants them any more, or it takes too long.
    fn allowed(&self, id: u32, want: usize, till: Instant) -> Option<usize> {
        let mut st = lock(&self.st);
        loop {
            if st.dead { return None }
            let (all, long) = (st.out, st.long);
            let s = st.streams.get_mut(&id).filter(|s| !s.reset)?;
            let n = s.out.min(all).min(want.min(long) as i64);
            if n > 0 { s.out -= n; st.out -= n; return Some(n as usize) }
            let left = till.saturating_duration_since(Instant::now());
            if left.is_zero() { return None }
            st = self.turn.wait_timeout(st, left).unwrap_or_else(|x| x.into_inner()).0;
        }
    }
    /// False: the stream must be reset.
    fn send(&self, id: u32, mut r: Reply) -> bool {
        let till = Instant::now() + self.request;
        let long = lock(&self.st).long;
        let mut h = vec![(":status".to_string(), r.code.to_string())];
        h.append(&mut r.fields);
        // without a body the tail is one with the head
        if r.size == 0 { h.append(&mut r.tail) }
        // a stream that has been reset meanwhile has had its last word
        if lock(&self.st).streams.get(&id).is_none_or(|s| s.reset) { return true }
        let mut o = vec![];
        heads(&mut o, id, &h, r.size == 0, long);
        let mut b = vec![0; (r.size.min(LONG as u64)) as usize];
        while r.size > 0 {
            // what is ready goes before we wait
            let want = r.size.min(b.len() as u64) as usize;
            let ready = { let st = lock(&self.st); st.out > 0 && st.streams.get(&id).is_some_and(|s| s.out > 0) };
            if (!ready || o.len() > 1 << 16) && !self.write(&std::mem::take(&mut o)) { return true }
            let Some(n) = self.allowed(id, want, till) else { return false };
            if r.body.read_exact(&mut b[..n]).is_err() { return false }
            r.size -= n as u64;
            frame(&mut o, DATA, if r.size == 0 && r.tail.is_empty() { END } else { 0 }, id, &b[..n]);
            if r.size == 0 && !r.tail.is_empty() { heads(&mut o, id, &r.tail, true, long) }
        }
        self.write(&o);
        true
    }
    /// The answer is over, or there will be none: the stream is forgotten.
    fn end(&self, id: u32, good: bool, ate: i64) {
        let mut o = vec![];
        let mut st = lock(&self.st);
        st.active = st.active.saturating_sub(1);
        if let Some(s) = st.streams.remove(&id) {
            Side::credit(&mut st, ate + s.got.len() as i64, &mut o);
            // an answer before the end of the request: the rest of it is not wanted
            if !s.reset && !(good && s.ended) { o.extend(reset(id, if good { NO_ERROR } else { INTERNAL })) }
        } else { Side::credit(&mut st, ate, &mut o) }
        let dead = st.dead;
        drop(st);
        if !dead { self.write(&o); }
    }
}
/// The body of a request, as it comes.
pub struct Body<'a> { side: &'a Side, id: u32, b: Vec<u8>, at: usize, /** Read, and not said to the client yet. */ ate: i64, size: Size, idle: Duration, till: Instant, peer: Option<std::net::IpAddr>, safe: bool }
impl Body<'_> {
    pub fn peer(&self) -> Option<std::net::IpAddr> { self.peer }
    /// It came by HTTPS.
    pub fn safe(&self) -> bool { self.safe }
    /// The client does not wait any more.
    pub fn gone(&self) -> bool { let st = lock(&self.side.st); st.dead || st.streams.get(&self.id).is_none_or(|s| s.reset) }
    /// What the client has promised; without a promise it is until he ends.
    pub fn size(&self) -> Size { self.size }
}
impl BufRead for Body<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.at >= self.b.len() {
            let till = self.till.min(Instant::now() + self.idle);
            let mut o = vec![];
            let mut st = lock(&self.side.st);
            loop {
                if st.dead { return Err(ErrorKind::ConnectionReset.into()) }
                let s = st.streams.get_mut(&self.id).filter(|s| !s.reset).ok_or(ErrorKind::ConnectionReset)?;
                if !s.got.is_empty() {
                    self.b = std::mem::take(&mut s.got);
                    self.at = 0;
                    self.ate += self.b.len() as i64;
                    if !s.ended && self.ate >= ROOM / 2 { window(&mut o, self.id, self.ate); s.room += self.ate; Side::credit(&mut st, std::mem::take(&mut self.ate), &mut o) }
                    break
                }
                if s.ended { self.b.clear(); self.at = 0; break }
                let left = till.saturating_duration_since(Instant::now());
                if left.is_zero() { return Err(ErrorKind::TimedOut.into()) }
                st = self.side.turn.wait_timeout(st, left).unwrap_or_else(|x| x.into_inner()).0;
            }
            drop(st);
            self.side.write(&o);
        }
        Ok(&self.b[self.at..])
    }
    fn consume(&mut self, n: usize) { self.at = (self.at + n).min(self.b.len()) }
}
impl Read for Body<'_> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = { let s = self.fill_buf()?; let n = s.len().min(b.len()); b[..n].copy_from_slice(&s[..n]); n }; self.consume(n); Ok(n) } }
/// How many of a kind have come within this second.
struct Count(Instant, u32);
impl Count { fn more(&mut self, max: u32) -> Result<(), Bad> { if self.0.elapsed() > Duration::from_secs(1) { *self = Count(Instant::now(), 0) } self.1 += 1; if self.1 > max { Err(Bad(CALM, "a flood")) } else { Ok(()) } } }

/// Serves a connection to its end. `seen`: bytes after the first empty line of the preface.
pub fn serve(c: Conn, seen: &[u8], rules: &Rules, house: &dyn House) {
    let Ok(mut w) = c.twin() else { return };
    w.idle = rules.head;
    let mut c = c;
    let side = Side { st: Mutex::new(State { streams: HashMap::new(), out: 65_535, first: 65_535, long: LONG, room: ROOM_ALL, owed: 0, dead: false, active: 0 }), turn: Condvar::new(), w: Mutex::new(w), request: rules.request };
    std::thread::scope(|sc| {
        let mut last = 0;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hear(&mut c, seen, rules, house, &side, sc, &mut last))).unwrap_or(Err(Bad(INTERNAL, "")));
        let code = match &r { Ok(_) => NO_ERROR, Err(x) => x.0 };
        let mut o = vec![];
        frame(&mut o, GOAWAY, 0, 0, &[last.to_be_bytes(), code.to_be_bytes()].concat());
        if !lock(&side.st).dead { side.write(&o); }
        lock(&side.st).dead = true;
        side.turn.notify_all();
        // what he still sends is thrown away for a moment, else he would lose our last word
        c.end();
        (c.idle, c.till) = (Duration::from_millis(500), Instant::now() + Duration::from_secs(1));
        let mut b = [0; 4096];
        for _ in 0..1024 { if !matches!(c.read(&mut b), Ok(n) if n > 0) { break } }
    });
}
fn hear<'s, 'e: 's>(c: &mut Conn, seen: &[u8], rules: &'e Rules, house: &'e dyn House, side: &'e Side, sc: &'s std::thread::Scope<'s, 'e>, last: &mut u32) -> Result<(), Bad> {
    let (peer, safe) = (c.peer(), c.is_secure());
    let mut feed = Feed::default();
    feed.add(seen);
    let mut b = vec![0; 32 << 10];
    let mut o = vec![];
    // streams at a time, the window of a stream, fields; and the window of all of them
    frame(&mut o, SETTINGS, 0, 0, &[(3u16, STREAMS as u32), (4, ROOM as u32), (6, HEAD as u32)].iter().flat_map(|s| [&s.0.to_be_bytes()[..], &s.1.to_be_bytes()[..]].concat()).collect::<Vec<_>>());
    window(&mut o, 0, ROOM_ALL - 65_535);
    if !side.write(&o) { return Ok(()) }
    let (mut resets, mut idle, mut small) = (Count(Instant::now(), 0), Count(Instant::now(), 0), Count(Instant::now(), 0));
    let (mut opened, mut met, mut leaving) = (false, false, false);
    let (mut quiet, mut whole) = (Instant::now(), Instant::now());
    loop {
        if !opened && feed.b.len() >= 6 { if !feed.b.starts_with(b"SM\r\n\r\n") { return Err(Bad(PROTOCOL, "preface")) } feed.at = 6; opened = true }
        while let Some(g) = if opened { feed.next()? } else { None } {
            whole = Instant::now();
            if !met && !matches!(g, Got::Settings(..)) { return Err(Bad(PROTOCOL, "SETTINGS must be the first")) }
            met = true;
            let mut o = vec![];
            match g {
                Got::Head(id, end, fields) => {
                    if id % 2 == 0 { return Err(Bad(PROTOCOL, "the number of a stream")) }
                    if id <= *last {
                        let mut st = lock(&side.st);
                        match st.streams.get_mut(&id) {
                            // the answer has gone before the end of the request
                            None => idle.more(IDLE)?,
                            Some(s) if s.reset => idle.more(IDLE)?,
                            Some(s) if s.ended => return Err(Bad(CLOSED, "a stream that has ended")),
                            // fields after the body: read and left out
                            Some(s) => if end && s.left.unwrap_or(0) == 0 { s.ended = true } else { s.reset = true; o = reset(id, PROTOCOL) }
                        }
                        side.turn.notify_all();
                    } else {
                        *last = id;
                        let mut st = lock(&side.st);
                        if leaving || st.active >= STREAMS || !house.enter() { resets.more(RESETS)?; o = reset(id, REFUSED) }
                        else {
                            let h = request(fields).and_then(|h| http::size(&h).ok().map(|s| (h, s)));
                            let left = h.as_ref().and_then(|h| match h.1 { Some(Size::Exact(n)) => Some(n), _ => None });
                            match h {
                                Some((h, size)) if size != Some(Size::Chunked) && !(end && left.unwrap_or(0) > 0) => {
                                    let first = st.first;
                                    st.active += 1;
                                    st.streams.insert(id, Stream { out: first, room: ROOM, ended: end, left, ..Default::default() });
                                    let mut body = Body { side, id, b: vec![], at: 0, ate: 0, size: if end { Size::Exact(0) } else { size.unwrap_or(Size::Close) }, idle: rules.head, till: Instant::now() + rules.request, peer, safe };
                                    let go = move || {
                                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let r = house.answer(&h, &mut body); side.send(id, r) }));
                                        side.end(id, r.unwrap_or(false), body.ate);
                                        house.leave();
                                    };
                                    if std::thread::Builder::new().name("http-stream".into()).stack_size(1 << 20).spawn_scoped(sc, go).is_err() { st.active -= 1; st.streams.remove(&id); house.leave(); o = reset(id, REFUSED) }
                                }
                                _ => { house.leave(); resets.more(RESETS)?; o = reset(id, PROTOCOL) }
                            }
                        }
                    }
                }
                Got::Data { id, end, size, body } => {
                    if id % 2 == 0 || id > *last { return Err(Bad(PROTOCOL, "a stream that is not open")) }
                    if size < 256 { small.more(SMALL)? }
                    if body.is_empty() && !end { idle.more(IDLE)? }
                    let mut st = lock(&side.st);
                    st.room -= size;
                    if st.room < 0 { return Err(Bad(FLOW, "more than the window")) }
                    let mut spare = size;
                    match st.streams.get_mut(&id) {
                        Some(s) if s.ended => return Err(Bad(CLOSED, "a stream that has ended")),
                        Some(s) if !s.reset => {
                            s.room -= size;
                            if s.room < 0 { return Err(Bad(FLOW, "more than the window")) }
                            let n = body.len() as u64;
                            let good = match &mut s.left { Some(l) if *l < n || end && *l != n => false, Some(l) => { *l -= n; true } None => true };
                            if good {
                                // the padding is nobody's
                                spare -= n as i64;
                                s.room += spare;
                                if spare > 0 && !end { window(&mut o, id, spare) }
                                s.got.extend(body);
                                s.ended = end;
                            } else { s.reset = true; o = reset(id, PROTOCOL) }
                        }
                        _ => {}
                    }
                    Side::credit(&mut st, spare, &mut o);
                    side.turn.notify_all();
                }
                Got::Reset(id, _) => {
                    if id % 2 == 0 || id > *last { return Err(Bad(PROTOCOL, "a stream that is not open")) }
                    resets.more(RESETS)?;
                    let mut st = lock(&side.st);
                    if let Some(s) = st.streams.get_mut(&id) { s.reset = true; let n = std::mem::take(&mut s.got).len() as i64; Side::credit(&mut st, n, &mut o) }
                    side.turn.notify_all();
                }
                Got::Settings(first, long) => {
                    idle.more(IDLE)?;
                    let mut st = lock(&side.st);
                    if let Some(n) = long { st.long = n.min(1 << 16) }
                    if let Some(n) = first {
                        let d = n - st.first;
                        st.first = n;
                        for s in st.streams.values_mut() { s.out += d; if s.out > MOST { return Err(Bad(FLOW, "SETTINGS")) } }
                    }
                    side.turn.notify_all();
                    frame(&mut o, SETTINGS, ACK, 0, &[]);
                }
                Got::Ping(p, ack) => { idle.more(IDLE)?; if !ack { frame(&mut o, PING, ACK, 0, &p) } }
                Got::Window(id, n) => {
                    small.more(SMALL)?;
                    if id > *last || id != 0 && id % 2 == 0 { return Err(Bad(PROTOCOL, "a stream that is not open")) }
                    let mut st = lock(&side.st);
                    if id == 0 {
                        if n == 0 { return Err(Bad(PROTOCOL, "WINDOW_UPDATE")) }
                        st.out += n;
                        if st.out > MOST { return Err(Bad(FLOW, "WINDOW_UPDATE")) }
                    } else if let Some(s) = st.streams.get_mut(&id).filter(|s| !s.reset) {
                        s.out += n;
                        if n == 0 || s.out > MOST { s.reset = true; o = reset(id, if n == 0 { PROTOCOL } else { FLOW }) }
                    }
                    side.turn.notify_all();
                }
                Got::Acked | Got::Away(_) | Got::Other => idle.more(IDLE)?,
            }
            if !side.write(&o) { return Ok(()) }
        }
        let (dead, active) = { let st = lock(&side.st); (st.dead, st.active) };
        if dead { return Ok(()) }
        // numbers of streams end some day, too
        if !leaving && (house.closing() || *last > 1 << 30) { leaving = true; let mut o = vec![]; frame(&mut o, GOAWAY, 0, 0, &[last.to_be_bytes(), [0; 4]].concat()); side.write(&o); }
        if !feed.half() { whole = Instant::now() } else if whole.elapsed() > rules.head { return Err(Bad(CALM, "too slow")) }
        if active > 0 { quiet = Instant::now() } else if leaving || quiet.elapsed() > rules.head && !feed.half() { return Ok(()) }
        // a short sleep at a time: somebody may want us to stop
        (c.idle, c.till) = (Duration::from_millis(250), Instant::now() + Duration::from_secs(60));
        match c.read(&mut b) { Ok(0) => { lock(&side.st).dead = true; return Ok(()) } Ok(n) => feed.add(&b[..n]), Err(x) if matches!(x.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => {} Err(_) => { lock(&side.st).dead = true; return Ok(()) } }
    }
}

// ---- the client
/// Why there is no answer. `Again`: the server has not touched the request, so it may be asked once more.
#[derive(Debug)]
pub enum Fault { Again(String), Reset(u32), Late, Net(String), Long, /** Whoever takes the body wants no more of it. */ Stop }
#[derive(Debug, Default)]
pub struct Answer { pub code: u16, pub head: Vec<Field>, pub body: Vec<u8>, pub tail: Vec<Field> }
/// A connection for calls one after another.
pub struct Client { c: Conn, feed: Feed, /** Bytes that go with the next ones. */ ahead: Vec<u8>, next: u32, out: i64, mine: i64, first: i64, long: usize, owed: i64, met: bool, away: Option<u32>, broken: bool, since: Instant }
/// What a server may send before we have read it.
const WIDE: i64 = 1 << 20;
impl Client {
    pub fn new(c: Conn) -> Client {
        let mut ahead = PREFACE.to_vec();
        // no pushes, the window of a stream, fields; and the window of all of them
        frame(&mut ahead, SETTINGS, 0, 0, &[(2u16, 0u32), (4, WIDE as u32), (6, HEAD as u32)].iter().flat_map(|s| [&s.0.to_be_bytes()[..], &s.1.to_be_bytes()[..]].concat()).collect::<Vec<_>>());
        window(&mut ahead, 0, WIDE);
        Client { c, feed: Feed::default(), ahead, next: 1, out: 65_535, mine: 0, first: 65_535, long: LONG, owed: 0, met: false, away: None, broken: false, since: Instant::now() }
    }
    /// Whether it may take one more call: what has come meanwhile is read, and the server has not left.
    pub fn ready(&mut self) -> bool {
        if self.broken || self.away.is_some() || self.next > 1 << 30 || self.since.elapsed() > Duration::from_secs(60) { return false }
        (self.c.idle, self.c.till) = (Duration::from_secs(1), Instant::now() + Duration::from_secs(1));
        for _ in 0..100 {
            match self.c.waits() { None => return false, Some(false) => return true, Some(true) => {} }
            if self.read().is_err() { return false }
            loop { match self.feed.next() { Ok(None) => break, Ok(Some(g)) => if self.common(g, 0).is_err() || self.away.is_some() { return false }, Err(_) => return false } }
        }
        false
    }
    fn write(&mut self, b: &[u8]) -> Result<(), Fault> {
        let r = if self.ahead.is_empty() { self.c.write_all(b) } else { let mut a = std::mem::take(&mut self.ahead); a.extend(b); self.c.write_all(&a) };
        r.and_then(|_| self.c.flush()).map_err(|x| { self.broken = true; Client::net(x) })
    }
    fn net(x: Error) -> Fault { if x.kind() == ErrorKind::TimedOut { Fault::Late } else { Fault::Net(http::why(&x)) } }
    fn read(&mut self) -> Result<(), Fault> {
        let mut b = [0; 16 << 10];
        match self.c.read(&mut b) { Ok(0) => { self.broken = true; Err(Fault::Net("сервер закрыл соединение, не ответив".into())) } Ok(n) => { self.feed.add(&b[..n]); Ok(()) } Err(x) => { self.broken |= x.kind() != ErrorKind::TimedOut; Err(Client::net(x)) } }
    }
    /// Frames of the connection itself; what belongs to the stream `id` comes back.
    fn common(&mut self, g: Got, id: u32) -> Result<Option<Got>, Fault> {
        let bad = |c: &mut Client, t: &str| { c.broken = true; Err(Fault::Net(format!("сервер нарушил HTTP/2: {t}"))) };
        if !std::mem::replace(&mut self.met, true) && !matches!(g, Got::Settings(..)) { return bad(self, "SETTINGS") }
        match g {
            Got::Settings(first, long) => {
                if let Some(n) = long { self.long = n.min(1 << 16) }
                if let Some(n) = first { self.mine += n - self.first; self.first = n }
                if self.mine > MOST { return bad(self, "SETTINGS") }
                frame(&mut self.ahead, SETTINGS, ACK, 0, &[]);
            }
            Got::Ping(p, false) => frame(&mut self.ahead, PING, ACK, 0, &p),
            Got::Away(n) => self.away = Some(n),
            Got::Window(0, n) => { self.out += n; if n == 0 || self.out > MOST { return bad(self, "WINDOW_UPDATE") } }
            Got::Data { size, id: of, .. } => {
                self.owed += size;
                if self.owed > WIDE + 65_535 { return bad(self, "DATA") }
                if self.owed >= WIDE / 2 { let n = std::mem::take(&mut self.owed); window(&mut self.ahead, 0, n) }
                if of == id { return Ok(Some(g)) }
                if of == 0 || of >= self.next { return bad(self, "DATA") }
            }
            Got::Head(of, ..) | Got::Reset(of, _) | Got::Window(of, _) => { if of == id { return Ok(Some(g)) } if of >= self.next || of % 2 == 0 { return bad(self, "поток") } }
            _ => {}
        }
        // answers to settings and pings wait for our own bytes, but not for long
        if self.ahead.len() > 1 << 16 { return bad(self, "PING") }
        Ok(None)
    }
    /// One call: fields with those of the protocol, the body, how long an answer may be and when all must be over.
    /// `take` sees the answer each time a piece of its body has come and may take from it what it needs; `false`: that is enough.
    pub fn call(&mut self, fields: &[Field], body: &[u8], max: u64, till: Instant, take: &mut dyn FnMut(&mut Answer) -> bool) -> Result<Answer, Fault> {
        (self.c.idle, self.c.till) = (till.saturating_duration_since(Instant::now()), till);
        let id = self.next;
        self.next += 2;
        self.mine = self.first;
        let r = self.talk(id, fields, body, max, take);
        // the server may forget what nobody waits for
        if matches!(r, Err(Fault::Late | Fault::Long | Fault::Stop)) && !self.broken { let b = reset(id, CANCEL); (self.c.idle, self.c.till) = (Duration::from_millis(100), Instant::now() + Duration::from_millis(100)); let _ = self.write(&b); }
        self.since = Instant::now();
        r
    }
    fn talk(&mut self, id: u32, fields: &[Field], mut body: &[u8], max: u64, take: &mut dyn FnMut(&mut Answer) -> bool) -> Result<Answer, Fault> {
        let mut o = vec![];
        heads(&mut o, id, fields, body.is_empty(), self.long);
        let (mut a, mut room, mut eaten, mut blocks) = (Answer::default(), WIDE, 0, 0);
        loop {
            while !body.is_empty() {
                let n = self.out.min(self.mine).min(body.len().min(self.long) as i64).max(0) as usize;
                if n == 0 || o.len() > 1 << 18 { break }
                (self.out, self.mine) = (self.out - n as i64, self.mine - n as i64);
                frame(&mut o, DATA, if n == body.len() { END } else { 0 }, id, &body[..n]);
                body = &body[n..];
            }
            if !o.is_empty() || !self.ahead.is_empty() { self.write(&std::mem::take(&mut o))?; if !body.is_empty() && self.out > 0 && self.mine > 0 { continue } }
            // everything that has come is looked at before we wait again
            loop {
                let g = loop { match self.feed.next() { Ok(Some(g)) => break g, Ok(None) => self.read()?, Err(x) => return Err(self.fail(x)) } };
                match self.common(g, id)? {
                    Some(Got::Head(_, end, f)) => {
                        blocks += 1;
                        let code = f.iter().find(|x| x.0 == ":status").and_then(|x| x.1.parse::<u16>().ok()).filter(|c| (100..=599).contains(c));
                        if a.code != 0 { if !end { return Err(self.fail(Bad(PROTOCOL, "поля после ответа"))) } a.tail = f }
                        else if let Some(c) = code { if c >= 200 { a.code = c; a.head = f } else if end || blocks > 20 { return Err(self.fail(Bad(PROTOCOL, "код ответа"))) } }
                        else { return Err(self.fail(Bad(PROTOCOL, "нет кода ответа"))) }
                        if end { if !body.is_empty() { let b = reset(id, CANCEL); self.write(&b)? } return Ok(a) }
                    }
                    Some(Got::Data { end, size, body: b, .. }) => {
                        room -= size;
                        if room < 0 || a.code == 0 { return Err(self.fail(Bad(FLOW, "DATA"))) }
                        if (a.body.len() + b.len()) as u64 > max { return Err(Fault::Long) }
                        a.body.extend(b);
                        if !take(&mut a) { return Err(Fault::Stop) }
                        if end { if !body.is_empty() { let b = reset(id, CANCEL); self.write(&b)? } return Ok(a) }
                        eaten += size;
                        if eaten >= WIDE / 2 { window(&mut self.ahead, id, eaten); room += eaten; eaten = 0 }
                    }
                    Some(Got::Reset(_, REFUSED)) if a.code == 0 => return Err(Fault::Again("сервер не принял вызов".into())),
                    Some(Got::Reset(_, c)) => return Err(Fault::Reset(c)),
                    Some(Got::Window(_, n)) => { self.mine += n; if n == 0 || self.mine > MOST { return Err(self.fail(Bad(FLOW, "WINDOW_UPDATE"))) } }
                    _ => {}
                }
                if a.code == 0 && self.away.is_some_and(|n| n < id) { return Err(Fault::Again("сервер закрывает соединение".into())) }
                if !self.ahead.is_empty() || !body.is_empty() && self.out > 0 && self.mine > 0 { break }
            }
        }
    }
    fn fail(&mut self, x: Bad) -> Fault { self.broken = true; Fault::Net(if self.met { format!("сервер нарушил HTTP/2: {}", x.1) } else { "сервер не говорит HTTP/2".into() }) }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hex(t: &str) -> Vec<u8> { let t: String = t.split_whitespace().collect(); (0..t.len() / 2).map(|k| u8::from_str_radix(&t[2 * k..2 * k + 2], 16).unwrap()).collect() }
    fn list(f: &[Field]) -> String { f.iter().map(|f| format!("{}={}", f.0, f.1)).collect::<Vec<_>>().join("|") }
    /// RFC 7541, appendix C, written down from memory: the texts of packed ones agree with those that are not packed.
    #[test]
    fn examples_of_the_rfc() {
        let mut o = vec![];
        put_int(&mut o, 0, 5, 1337);
        assert_eq!((o.as_slice(), int(&o, &mut 0, 5), int(&[0x0a], &mut 0, 5), int(&[42], &mut 0, 8)), (&[0x1f, 0x9a, 0x0a][..], Some(1337), Some(10), Some(42)));
        for (b, want, size) in [("400a637573746f6d2d6b65790d637573746f6d2d686561646572", "custom-key=custom-header", 55), ("040c2f73616d706c652f70617468", ":path=/sample/path", 0), ("100870617373776f726406736563726574", "password=secret", 0), ("82", ":method=GET", 0)] {
            let mut d = Decoder::default();
            assert_eq!((list(&d.read(&hex(b), HEAD).unwrap()), d.size), (want.to_string(), size));
        }
        let first = ":method=GET|:scheme=http|:path=/|:authority=www.example.com";
        let asks = [(first.to_string(), 57), (format!("{first}|cache-control=no-cache"), 110), (":method=GET|:scheme=https|:path=/index.html|:authority=www.example.com|custom-key=custom-value".into(), 164)];
        for three in [["828684410f7777772e6578616d706c652e636f6d", "828684be58086e6f2d6361636865", "828785bf400a637573746f6d2d6b65790c637573746f6d2d76616c7565"], ["828684418cf1e3c2e5f23a6ba0ab90f4ff", "828684be5886a8eb10649cbf", "828785bf408825a849e95ba97d7f8925a849e95bb8e8b4bf"]] {
            let mut d = Decoder::default();
            for (b, want) in three.iter().zip(&asks) { assert_eq!((list(&d.read(&hex(b), HEAD).unwrap()), d.size), *want) }
        }
        // a table of 256 bytes: the old ones leave it
        let mut d = Decoder { max: 256, ..Default::default() };
        let rest = "cache-control=private|date=Mon, 21 Oct 2013 20:13:21 GMT|location=https://www.example.com";
        for (b, want, size) in [
            ("488264025885aec3771a4b6196d07abe941054d444a8200595040b8166e082a62d1bff6e919d29ad171863c78f0b97c8e9ae82ae43d3", format!(":status=302|{rest}"), 222), ("4883640effc1c0bf", format!(":status=307|{rest}"), 222),
            ("88c16196d07abe941054d444a8200595040b8166e084a62d1bffc05a839bd9ab77ad94e7821dd7f2e6c7b335dfdfcd5b3960d5af27087f3672c1ab270fb5291f9587316065c003ed4ee5b1063d5007", ":status=200|cache-control=private|date=Mon, 21 Oct 2013 20:13:22 GMT|location=https://www.example.com|content-encoding=gzip|set-cookie=foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1".into(), 215),
        ] { assert_eq!((list(&d.read(&hex(b), HEAD).unwrap()), d.size), (want, size)) }
    }
    #[test]
    fn fields_go_there_and_back_and_bad_ones_are_refused() {
        let f: Vec<Field> = [(":method", "POST"), (":path", "/a"), ("authorization", "Bearer x"), ("x-long", &*"я".repeat(5000)), ("empty", ""), ("te", "trailers")].map(|f| (f.0.into(), f.1.into())).into();
        let b = block(&f);
        assert_eq!(Decoder::default().read(&b, HEAD).unwrap(), f);
        assert!(b.contains(&0x1f), "a password must not be remembered on the way");
        for (b, what) in [("80", "index 0"), ("be", "nothing in the table"), ("ffffffffffffffffffff01", "a big number"), ("ffffffff", "a cut number"), ("3fe21f", "a table over 4096"), ("8220", "the size of a table after a field"), ("0005616263", "a cut name"), ("000161ff8080808080", "a long value"), ("00016182ffff", "padding of 8 bits and more"), ("00016181fe", "wrong padding"), ("00016184ffffffff", "the sign of the end"), ("40", "")] {
            assert_eq!(Decoder::default().read(&hex(b), HEAD), Err(Bad(COMPRESSION, "HPACK")), "{what}");
        }
        // a small block that names a long field many times
        let mut bomb = vec![0x40, 1, b'a', 0x7f, 0xa1, 0x1e];
        bomb.extend(vec![b'x'; 4000]);
        bomb.extend(vec![0xbe; 10_000]);
        assert_eq!(Decoder::default().read(&bomb, HEAD), Err(Bad(CALM, "too many fields")));
        // the table never grows over its size
        let mut d = Decoder::default();
        for k in 0..2000 { let mut b = vec![0x40, 4]; b.extend(format!("{k:04}").bytes()); b.extend([0x7f, 100]); b.extend([b'v'; 227]); d.read(&b, HEAD).unwrap(); assert!(d.size <= TABLE && d.size == d.table.iter().map(|x| x.2).sum::<usize>()) }
        d.read(&[0x20], HEAD).unwrap();
        assert!(d.table.is_empty() && d.size == 0);
    }
    #[test]
    fn requests_are_checked() {
        let good = [(":method", "POST"), (":scheme", "http"), (":path", "/a.B/C"), (":authority", "localhost:1"), ("te", "trailers")];
        let go = |f: &[(&str, &str)]| request(f.iter().map(|f| (f.0.to_string(), f.1.to_string())).collect());
        let h = go(&good).unwrap();
        assert_eq!((&*h.first, h.get("host")), ("POST /a.B/C HTTP/1.1", Some("localhost:1")));
        for more in [("Upper", "x"), ("connection", "close"), ("transfer-encoding", "chunked"), ("te", "gzip"), (":path", "/b"), (":status", "200"), ("x y", ""), ("", "x"), ("x", "a\r\nb"), ("x", "a\0"), ("x", " a"), ("host", "other")] { let mut f = good.to_vec(); f.push(more); assert!(go(&f).is_none(), "{more:?}") }
        for k in 0..4 { let mut f = good.to_vec(); f.remove(k); assert!(go(&f).is_none(), "{k}") }
        for (k, v) in [(2, "/a b"), (2, "*"), (2, ""), (0, "PO ST"), (1, "ftp")] { let mut f = good.to_vec(); f[k].1 = v; assert!(go(&f).is_none(), "{v}") }
    }
    struct Dice(u64);
    impl Dice { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn to(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize } }
    struct Echo;
    impl House for Echo {
        fn closing(&self) -> bool { false }
        fn enter(&self) -> bool { true }
        fn leave(&self) {}
        fn answer(&self, h: &Head, b: &mut Body) -> Reply {
            let mut d = vec![];
            let r = http::read_body(b, b.size(), 1 << 24, |x| { d.extend(x); Ok(()) });
            let n = d.len() as u64;
            Reply { code: if r.is_ok() { 200 } else { 400 }, fields: vec![("path".into(), h.first.clone())], body: Box::new(std::io::Cursor::new(d)), size: n, tail: vec![("grpc-status".into(), "0".into())] }
        }
    }
    fn pair() -> (Conn, Conn) { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap(); let s = Duration::from_secs(20); (Conn::plain(a, s, s), Conn::plain(l.accept().unwrap().0, s, s)) }
    fn ask(n: usize) -> Vec<Field> { [(":method", "POST"), (":scheme", "http"), (":path", "/a.B/C"), (":authority", "localhost"), ("x", &*"y".repeat(n))].map(|f| (f.0.into(), f.1.into())).into() }
    const RULES: Rules = Rules { head: Duration::from_millis(300), request: Duration::from_secs(5) };
    #[test]
    fn our_client_and_server_understand_each_other() {
        let (a, b) = pair();
        let t = std::thread::spawn(move || serve(b, b"SM\r\n\r\n", &Rules { head: Duration::from_secs(5), request: Duration::from_secs(20) }, &Echo));
        let mut c = Client::new(a);
        c.ahead.drain(..18);
        c.ahead.drain(..6);
        for n in [0, 1, 5, 16_384, 65_535, 65_536, 3_000_000, 7] {
            assert!(c.ready() || n == 0);
            let body: Vec<u8> = (0..n).map(|k| (k * 7 % 251) as u8).collect();
            // fields longer than a frame, too
            let r = c.call(&ask(if n == 7 { 40_000 } else { 10 }), &body, 1 << 24, Instant::now() + Duration::from_secs(20), &mut |_| true).unwrap();
            assert!(r.code == 200 && r.body == body && (n > 0 && r.tail == [("grpc-status".to_string(), "0".to_string())] || n == 0 && r.head.iter().any(|f| f.0 == "grpc-status")), "{n}");
        }
        assert!(matches!(c.call(&ask(1), &[0; 100_000], 50_000, Instant::now() + Duration::from_secs(20), &mut |_| true), Err(Fault::Long)));
        assert!(c.ready() && c.call(&ask(1), b"z", 9, Instant::now() + Duration::from_secs(20), &mut |_| true).unwrap().body == b"z");
        drop(c);
        t.join().unwrap();
    }
    /// Random bytes, and good ones with a few of them damaged, cut or said twice: nobody falls, and nobody waits for ever.
    #[test]
    fn damaged_bytes_break_nothing() {
        let mut good = PREFACE[18..].to_vec();
        frame(&mut good, SETTINGS, 0, 0, &[0, 4, 0, 0, 255, 255, 0, 5, 0, 0, 64, 0]);
        heads(&mut good, 1, &ask(100), false, 40);
        frame(&mut good, DATA, PADDED, 1, b"\x02abc\0\0");
        frame(&mut good, PING, 0, 0, &[1; 8]);
        window(&mut good, 0, 1000);
        window(&mut good, 1, 1000);
        frame(&mut good, PRIORITY, 0, 3, &[0; 5]);
        frame(&mut good, DATA, END, 1, b"def");
        heads(&mut good, 3, &ask(1), true, LONG);
        good.extend(reset(3, CANCEL));
        frame(&mut good, 77, 0, 9, b"new");
        let mut d = Dice(0x9E37_79B9_7F4A_7C15);
        let damaged = |d: &mut Dice, good: &[u8]| {
            let mut b = good.to_vec();
            for _ in 0..d.to(4) + 1 { let (k, n) = (d.to(b.len()), d.to(40)); match d.to(5) { 0 => b.truncate(k), 1 => { let p = b[k..(k + n).min(b.len())].to_vec(); b.splice(k..k, p); } 2 => { b.drain(k..(k + n).min(b.len())); } _ => if let Some(x) = b.get_mut(k) { *x = d.next() as u8 } } }
            b
        };
        for k in 0..100_000 {
            let b = if k % 4 == 0 { (0..d.to(200)).map(|_| d.next() as u8).collect() } else { damaged(&mut d, &good[6..]) };
            let mut f = Feed::default();
            let mut n = 0;
            for p in b.chunks(d.to(60) + 1) { f.add(p); while let Ok(Some(_)) = f.next() { n += 1 } }
            assert!(n <= b.len() / 9 + 1);
            let _ = Decoder::default().read(&b, 4000);
            let _ = unhuffman(&b);
        }
        // the whole server, and the whole client before a bad server
        let mut answer = vec![];
        frame(&mut answer, SETTINGS, 0, 0, &[]);
        heads(&mut answer, 1, &[(":status".into(), "200".into())], false, LONG);
        frame(&mut answer, DATA, 0, 1, b"abc");
        heads(&mut answer, 1, &[("grpc-status".into(), "0".into())], true, LONG);
        std::thread::scope(|sc| for part in 0..8u64 {
            let mut d = Dice(part * 77 + 5);
            let (good, answer) = (&good, &answer);
            sc.spawn(move || for _ in 0..12 {
                let (mut a, b) = pair();
                let bad = if d.to(5) == 0 { good.clone() } else { damaged(&mut d, good) };
                let t = std::thread::spawn(move || serve(b, &[], &RULES, &Echo));
                a.write_all(&bad).unwrap();
                let mut all = vec![];
                a.till = Instant::now() + Duration::from_secs(20);
                let r = a.read_to_end(&mut all);
                assert!(!matches!(r, Err(e) if e.kind() == ErrorKind::TimedOut));
                drop(a);
                t.join().unwrap();
                let (a, mut b) = pair();
                b.write_all(&damaged(&mut d, answer)).unwrap();
                let _ = Client::new(a).call(&ask(1), b"abc", 1000, Instant::now() + Duration::from_millis(50), &mut |_| true);
            });
        });
    }
}
