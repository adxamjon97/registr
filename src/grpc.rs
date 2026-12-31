//! gRPC on top of `http2.rs`: how a message lies in a body, codes, times and texts of errors. The calls themselves are in `connect.rs`, for both protocols are one to a module.
use crate::http::Head;
use crate::http2::{Answer, Fault, Reply, CALM, CANCEL, REFUSED};
use std::time::Duration;

type R<T> = Result<T, String>;
/// By their numbers, from 1; the names are those of Connect.
pub const CODES: [(&str, i64); 16] = [("canceled", 499), ("unknown", 500), ("invalid_argument", 400), ("deadline_exceeded", 504), ("not_found", 404), ("already_exists", 409), ("permission_denied", 403), ("resource_exhausted", 429), ("failed_precondition", 400), ("aborted", 409), ("out_of_range", 400), ("unimplemented", 501), ("internal", 500), ("unavailable", 503), ("data_loss", 500), ("unauthenticated", 401)];
/// What an answer means that is not of the protocol: a proxy or a server before the module has said it.
pub fn code_of(http: u16) -> &'static str { match http { 400 => "internal", 401 => "unauthenticated", 403 => "permission_denied", 404 => "unimplemented", 429 | 502..=504 => "unavailable", _ => "unknown" } }
fn number(code: &str) -> usize { CODES.iter().position(|c| c.0 == code).map_or(2, |n| n + 1) }
/// `application/grpc`, `application/grpc+proto` and `+json`; not gRPC-Web, which is another protocol.
pub fn kind(t: &str) -> Option<bool> { match t.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str() { "application/grpc" | "application/grpc+proto" => Some(false), "application/grpc+json" => Some(true), _ => None } }
pub fn is(t: &str) -> bool { kind(t).is_some() }
/// A message as a body: not packed, its length, itself.
pub fn wrap(m: Vec<u8>) -> R<Vec<u8>> { let n = u32::try_from(m.len()).map_err(|_| "gRPC: сообщение больше 4 ГБ")?; let mut o = Vec::with_capacity(m.len() + 5); o.push(0); o.extend(n.to_be_bytes()); o.extend(m); Ok(o) }
/// Messages of a stream that are looked at in one piece: each of them becomes a value, and an empty one takes five bytes only.
pub const MANY: usize = 100_000;
/// The next whole message at the start of `b`: its flags, itself, and how much it takes.
pub fn first(b: &[u8]) -> Option<(u8, &[u8], usize)> {
    let (h, m) = b.split_at_checked(5)?;
    let n = u32::from_be_bytes([h[1], h[2], h[3], h[4]]) as usize;
    Some((h[0], m.get(..n)?, n + 5))
}
/// All messages of a body.
pub fn all(mut b: &[u8]) -> Result<Vec<&[u8]>, (&'static str, &'static str)> {
    let mut v = vec![];
    while !b.is_empty() {
        let Some((flags, m, n)) = first(b) else { return Err(("invalid_argument", "Сообщение не целое")) };
        if flags != 0 { return Err(("unimplemented", "Сжатые сообщения не поддерживаются")) }
        if v.len() == MANY { return Err(("resource_exhausted", "Слишком много сообщений")) }
        v.push(m);
        b = &b[n..];
    }
    Ok(v)
}
/// The only message of a body, or a code and what is wrong.
pub fn unwrap(b: &[u8]) -> Result<&[u8], (&'static str, &'static str)> {
    let Some((h, m)) = b.split_at_checked(5) else { return Err(("invalid_argument", if b.is_empty() { "Нет сообщения" } else { "Сообщение не целое" })) };
    if h[0] != 0 { return Err(("unimplemented", "Сжатые сообщения не поддерживаются")) }
    let n = u32::from_be_bytes([h[1], h[2], h[3], h[4]]) as usize;
    match m.len() { l if l == n => Ok(m), l if l < n => Err(("invalid_argument", "Сообщение не целое")), _ => Err(("unimplemented", "Больше одного сообщения, а метод не потоковый")) }
}
/// `grpc-timeout`: no more than 8 digits and a unit.
pub fn wait(t: &str) -> Option<Duration> {
    let (n, u) = t.split_at_checked(t.len().checked_sub(1)?)?;
    let n = n.parse::<u64>().ok().filter(|_| n.len() <= 8 && n.bytes().all(|b| b.is_ascii_digit()))?;
    Some(match u { "H" => Duration::from_secs(n * 3600), "M" => Duration::from_secs(n * 60), "S" => Duration::from_secs(n), "m" => Duration::from_millis(n), "u" => Duration::from_micros(n), "n" => Duration::from_nanos(n), _ => return None })
}
/// All signs of ASCII that may stand in `grpc-message` as they are.
const PLAIN: &str = " !\"#$&'()*+,-./:;<=>?@[\\]^_`{|}~";
/// How a call has ended, as fields.
pub fn status(code: &str, text: &str) -> Vec<(&'static str, String)> {
    let mut f = vec![("Grpc-Status", number(code).to_string())];
    if !text.is_empty() { f.push(("Grpc-Message", crate::http::percent(text, PLAIN))) }
    f
}
/// What is not a call of gRPC has nothing to look for in HTTP/2: other programs speak HTTP/1.1 to us.
pub fn only(h: &Head) -> Option<Reply> {
    let no = |code: u16, more: (&str, &str), t: &'static str| Some(Reply { code, fields: vec![("content-type".into(), "text/plain; charset=utf-8".into()), (more.0.into(), more.1.into())], body: Box::new(t.as_bytes()), size: t.len() as u64, tail: vec![] });
    if !h.get("content-type").is_some_and(is) { return no(415, ("accept-post", "application/grpc"), "HTTP/2 is for gRPC only here, use HTTP/1.1") }
    if !h.first.starts_with("POST ") { return no(405, ("allow", "POST"), "Method not allowed") }
    None
}
/// An answer of a module or of the server before it, as gRPC has it: how the call has ended stands after the body. What knows nothing of gRPC becomes an error.
pub fn reply(code: u16, fields: Vec<(String, String)>, body: Box<dyn std::io::Read>, size: u64) -> Reply {
    let mut fields: Vec<(String, String)> = fields.into_iter().map(|(n, v)| (n.to_ascii_lowercase(), v.trim().replace(['\r', '\n', '\0'], " "))).filter(|(n, _)| crate::http::token(n) && !crate::http2::of_connection(n) && !matches!(&**n, "content-length" | "date" | "te")).collect();
    let at = fields.iter().position(|f| f.0 == "grpc-status");
    if let (200, Some(_)) = (code, at) {
        let (tail, fields) = fields.into_iter().partition(|f| matches!(&*f.0, "grpc-status" | "grpc-message" | "grpc-status-details-bin"));
        return Reply { code, fields, body, size, tail }
    }
    // our own words are short and tell nothing; those of a module are for its client
    let plain = fields.iter().any(|f| f.0 == "content-type" && f.1.to_ascii_lowercase().starts_with("text/plain"));
    let mut said = vec![];
    if plain { let _ = std::io::Read::read_to_end(&mut std::io::Read::take(body, 1000), &mut said); }
    let said = match String::from_utf8_lossy(&said).trim() { "" => format!("HTTP {code}"), t => t.to_string() };
    fields.retain(|f| !f.0.starts_with("content-") && !f.0.starts_with("grpc-"));
    fields.insert(0, ("content-type".into(), "application/grpc".into()));
    let name = if code == 413 { "resource_exhausted" } else { code_of(code) };
    Reply { code: 200, fields, body: Box::new(std::io::empty()), size: 0, tail: status(name, &said).into_iter().map(|f| (f.0.to_ascii_lowercase(), f.1)).collect() }
}
/// It is an answer of gRPC, so what stands in its body are messages.
pub fn ours(a: &Answer) -> bool { a.code == 200 && a.head.iter().any(|f| f.0 == "content-type" && f.1.to_ascii_lowercase().starts_with("application/grpc")) }
/// The body of an answer that has ended well, or the code of an error, its text and its details.
pub fn read(a: Result<Answer, Fault>) -> Result<Vec<u8>, (&'static str, String, String)> {
    let no = |c: &'static str, t: &str| Err((c, t.to_string(), String::new()));
    let a = match a {
        Ok(a) => a,
        Err(Fault::Late) => return no("deadline_exceeded", "время ожидания истекло"),
        Err(Fault::Long) => return no("resource_exhausted", crate::http::LONG),
        Err(Fault::Stop) => return no("canceled", "вызов прерван"),
        Err(Fault::Net(x) | Fault::Again(x)) => return no("unavailable", &x),
        Err(Fault::Reset(c)) => return no(match c { REFUSED => "unavailable", CANCEL => "canceled", CALM => "resource_exhausted", 12 => "permission_denied", _ => "internal" }, &format!("сервер прервал вызов: код HTTP/2 {c}")),
    };
    // an answer without a body has everything in its head
    let from = if a.tail.is_empty() { &a.head } else { &a.tail };
    let field = |f: &[(String, String)], n: &str| f.iter().find(|x| x.0 == n).map(|x| x.1.clone());
    let kind_ok = field(&a.head, "content-type").is_some_and(|t| t.to_ascii_lowercase().starts_with("application/grpc"));
    let Some(s) = field(from, "grpc-status").filter(|_| kind_ok || a.code != 200) else {
        return if a.code != 200 { no(code_of(a.code), &format!("код HTTP {}", a.code)) } else if !kind_ok { no("unknown", &format!("ответ не похож на gRPC: Content-Type «{}»", field(&a.head, "content-type").unwrap_or_default().chars().filter(|c| !c.is_control()).take(100).collect::<String>())) } else { no("unknown", "сервер не сказал, чем кончился вызов") }
    };
    if s != "0" {
        let code = s.parse::<usize>().ok().and_then(|n| CODES.get(n.checked_sub(1)?)).map_or("unknown", |c| c.0);
        let text = String::from_utf8_lossy(&crate::http::unpercent(&field(from, "grpc-message").unwrap_or_default(), false)).into_owned();
        return Err((code, text, field(from, "grpc-status-details-bin").unwrap_or_default()))
    }
    Ok(a.body)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_and_messages() {
        assert_eq!(["1H", "2M", "3S", "4m", "5u", "6n", "99999999H"].map(|t| wait(t).unwrap().as_nanos()), [3_600_000_000_000, 120_000_000_000, 3_000_000_000, 4_000_000, 5_000, 6, 359_999_996_400_000_000_000]);
        for t in ["", "m", "5", "123456789m", "-1m", "+1m", "1.5S", "1x", "1ы"] { assert!(wait(t).is_none(), "{t}") }
        assert_eq!(unwrap(&wrap(b"abc".to_vec()).unwrap()), Ok(&b"abc"[..]));
        for b in [&b""[..], b"\0\0\0\0", b"\0\0\0\0\x02a", b"\0\0\0\0\x01ab", b"\x01\0\0\0\0", b"\0\xff\xff\xff\xff"] { assert!(unwrap(b).is_err(), "{b:?}") }
        assert_eq!(status("not_found", "Товара 5%\n"), [("Grpc-Status", "5".to_string()), ("Grpc-Message", "%D0%A2%D0%BE%D0%B2%D0%B0%D1%80%D0%B0 5%25%0A".to_string())]);
    }
}
