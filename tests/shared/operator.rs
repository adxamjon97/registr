//! A stand-in for an operator of electronic documents. It answers the way the public sources about Didox tell; it is not Didox itself.
use registr::mcp::J;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct State {
    /// Invoices of ours: the number here is the place in the list, from one.
    pub drafts: Vec<J>,
    /// Their codes of states.
    pub codes: Vec<u8>,
    /// A supplier's invoice as JSON and its code of a state.
    pub incoming: Vec<(String, u8)>,
    /// Methods that have signed or rejected, with what came in the body.
    pub signed: Vec<(String, String)>,
    /// The next draft is made, but the answer about it is lost.
    pub loses_an_answer: bool,
    pub is_down: bool,
    /// Requests without the key of the partner or of the session.
    pub strangers: usize,
}
pub struct Operator { pub address: String, pub state: Arc<Mutex<State>> }

/// Starts it on a free port of this computer.
pub fn start() -> Operator {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(State::default()));
    let own = state.clone();
    std::thread::spawn(move || for stream in listener.incoming().flatten() { let _ = answer(&stream, &own); });
    Operator { address, state }
}

fn answer(stream: &TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut input = BufReader::new(stream.try_clone()?);
    let (mut first, mut long, mut keys) = (String::new(), 0, (String::new(), String::new()));
    input.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        input.read_line(&mut line)?;
        if line.trim().is_empty() { break }
        if let Some((name, value)) = line.split_once(':') {
            match name.to_lowercase().as_str() { "content-length" => long = value.trim().parse().unwrap(), "partner-authorization" => keys.0 = value.trim().into(), "user-key" => keys.1 = value.trim().into(), _ => {} }
        }
    }
    let mut body = vec![0; long];
    input.read_exact(&mut body)?;
    let mut words = first.split_whitespace();
    let (verb, target) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    let mut state = state.lock().unwrap();
    if state.is_down { return Ok(()) }
    let is_open = target.starts_with("/v1/auth/") || target.starts_with("/v1/dsvs/");
    let (code, text) = if keys.0 != "PARTNER" || !is_open && keys.1 != "SESSION" { state.strangers += 1; (401, "{}".to_string()) } else {
        match serve(&mut state, verb, target, &String::from_utf8(body).unwrap()) { Some(text) => (200, text), None if state.loses_an_answer => { state.loses_an_answer = false; return Ok(()) } None => (404, r#"{"message":"no such document"}"#.into()) }
    };
    let mut stream = stream;
    write!(stream, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}

fn told(document: &J, path: &[&str]) -> String { path.iter().try_fold(document, |at, name| at.get(name)).and_then(J::str).unwrap_or_default().to_string() }

fn serve(state: &mut State, verb: &str, target: &str, body: &str) -> Option<String> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    Some(match (verb, parts.as_slice()) {
        ("POST", ["v1", "auth", "300000001", "token", "ru"]) if body.contains("SIGNED") => r#"{"token":"SESSION"}"#.into(),
        ("POST", ["v1", "dsvs", "timestamp"]) => { let body = J::read(body).ok()?; format!(r#"{{"pkcs7b64":"{}+{}"}}"#, told(&body, &["pkcs7"]), told(&body, &["signatureHex"])) }
        ("POST", ["v1", "documents", "002", "create"]) => {
            state.drafts.push(J::read(body).ok()?);
            state.codes.push(0);
            if state.loses_an_answer { return None }
            format!(r#"{{"_id":"OUT{}"}}"#, state.drafts.len())
        }
        ("GET", ["v2", "documents"]) => {
            let rows: Vec<String> = if query.contains("owner=1") {
                state.drafts.iter().zip(&state.codes).enumerate().map(|(at, (one, code))| format!(r#"{{"doc_id":"OUT{}","doc_status":{code},"name":"{}","partnerTin":"{}","reject_comment":"{}"}}"#, at + 1, told(one, &["FacturaDoc", "FacturaNo"]), told(one, &["BuyerTin"]), if *code == 4 { "Narx notöğri" } else { "" })).collect()
            } else { state.incoming.iter().enumerate().map(|(at, (_, code))| format!(r#"{{"doc_id":"IN{}","doc_status":{code}}}"#, at + 1)).collect() };
            format!(r#"{{"data":[{}]}}"#, rows.join(","))
        }
        ("GET", ["v1", "documents", id]) => {
            let at = id.trim_start_matches(char::is_alphabetic).parse::<usize>().ok()?.checked_sub(1)?;
            if id.starts_with("OUT") { format!(r#"{{"data":{{"doc_status":{}}}}}"#, state.codes.get(at)?) } else { let (text, code) = state.incoming.get(at)?; format!(r#"{{"data":{{"doc_status":{code},"document_json":{text}}}}}"#) }
        }
        ("POST", ["v1", "documents", _, "tosign"]) => r#"{"data":{"toSign":"dG9zaWdu"}}"#.into(),
        ("POST", ["v1", "documents", id, action @ ("sign" | "reject")]) => {
            let at = id.trim_start_matches(char::is_alphabetic).parse::<usize>().ok()? - 1;
            if id.starts_with("OUT") { *state.codes.get_mut(at)? = 1 } else { state.incoming.get_mut(at)?.1 = if *action == "sign" { 3 } else { 4 } }
            state.signed.push((format!("{id}/{action}"), body.to_string()));
            r#"{"success":true}"#.into()
        }
        ("GET", ["v1", "utils", "info", "302222222"]) => r#"{"name":"\"NAMUNA SAVDO\" MCHJ","address":"Toshkent","account":"20208000000000000001","mfo":"00001","VATRegCode":"326000000001"}"#.into(),
        ("GET", ["v1", "profile", "productClassCodes"]) => r#"{"data":[{"classCode":"02202001001000001","className":"Mineral suv","packages":[{"code":1504957,"name":"dona"},{"code":1504958,"name":"quti"}]}]}"#.into(),
        _ => return None,
    })
}
