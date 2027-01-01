//! A stand-in for the program of a fiscal module, made by its published description: methods, fields and sums are checked as there.
//! It is not the program itself: what that one does beyond its description is not known here.
use registr::mcp::J;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct State {
    pub is_open: bool,
    pub is_unlocked: bool,
    /// Receipts by their numbers in the base, from one.
    pub receipts: Vec<J>,
    /// Numbers that are registered, in their order.
    pub registered: Vec<usize>,
    pub sent: usize,
    /// The next registration happens, but its answer is lost.
    pub loses_an_answer: bool,
    /// The module is pulled out.
    pub is_out: bool,
}
pub struct Module { pub address: String, pub state: Arc<Mutex<State>> }

const FACTORY: &str = "002024083000152503000000000000000000";
const METHODS: [(&str, &str, &str); 10] = [
    ("get", "/FiscalDrive/List", ""), ("get", "/FiscalDrive/Info/{FactoryID}", ""), ("get", "/FiscalDrive/FiscalMemory/Info/{FactoryID}", ""), ("post", "/FiscalDrive/State/Sync/{FactoryID}", ""),
    ("post", "/FiscalDrive/ZReport/Open/{FactoryID}", ""), ("post", "/FiscalDrive/ZReport/Close/{FactoryID}", ""), ("post", "/FiscalDrive/Receipt/GetTXID/{FactoryID}", "JsonReceipt"),
    ("post", "/FiscalDrive/Receipt/RegisterTXID/{FactoryID}", "TXID"), ("post", "/DataBase/Files/Sync/FullReceipts/{FactoryID}", "ItemsCount"), ("post", "/DataBase/Files/Sync/ZReports/{FactoryID}", "ItemsCount"),
];

/// Starts it on a free port. `as_form`: the receipt is waited for as a field of a form and not as a body.
pub fn start(as_form: bool) -> Module {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(State::default()));
    let own = state.clone();
    std::thread::spawn(move || for stream in listener.incoming().flatten() { let _ = answer(stream, &own, as_form); });
    Module { address, state }
}
fn description(as_form: bool) -> String {
    let paths: Vec<String> = METHODS.iter().map(|(verb, path, field)| {
        let place = match *field { "" => String::new(), "JsonReceipt" => format!(r#",{{"name":"JsonReceipt","in":"{}"}}"#, if as_form { "formData" } else { "body" }), name => format!(r#",{{"name":"{name}","in":"query"}}"#) };
        format!(r#""{path}":{{"{verb}":{{"parameters":[{{"name":"FactoryID","in":"path"}}{place}]}}}}"#)
    }).collect();
    format!(r#"{{"swagger":"2.0","basePath":"/","paths":{{{}}}}}"#, paths.join(","))
}
fn plain(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (vec![], 0);
    while at < bytes.len() {
        match bytes[at] { b'%' => { out.push(u8::from_str_radix(&text[at + 1..at + 3], 16).unwrap()); at += 3 } b'+' => { out.push(b' '); at += 1 } sign => { out.push(sign); at += 1 } }
    }
    String::from_utf8(out).unwrap()
}
fn field(text: &str, name: &str) -> String { text.split('&').filter_map(|pair| pair.split_once('=')).find(|pair| pair.0 == name).map(|pair| plain(pair.1)).unwrap_or_default() }

fn answer(stream: TcpStream, state: &Mutex<State>, as_form: bool) -> std::io::Result<()> {
    let mut input = BufReader::new(stream.try_clone()?);
    let (mut first, mut long) = (String::new(), 0);
    input.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        input.read_line(&mut line)?;
        if line.trim().is_empty() { break }
        if let Some((name, value)) = line.split_once(':') { if name.eq_ignore_ascii_case("content-length") { long = value.trim().parse().unwrap() } }
    }
    let mut body = vec![0; long];
    input.read_exact(&mut body)?;
    let body = String::from_utf8(body).unwrap();
    let mut words = first.split_whitespace();
    let (verb, target) = (words.next().unwrap_or("").to_lowercase(), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (code, text) = match serve(&mut state.lock().unwrap(), &verb, path, query, &body, as_form) { Some(Ok(text)) => (200, text), Some(Err(text)) => (400, text), None => return Ok(()) };
    write!(&stream, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}
/// `None`: the connection breaks.
fn serve(state: &mut State, verb: &str, path: &str, query: &str, body: &str, as_form: bool) -> Option<Result<String, String>> {
    if path == "/swagger/doc.json" { return Some(Ok(description(as_form))) }
    let name = path.replace(FACTORY, "{FactoryID}");
    if !METHODS.iter().any(|method| method.0 == verb && method.1 == name) { return Some(Err(format!("404 page not found: {verb} {path}"))) }
    if state.is_out { return Some(if path == "/FiscalDrive/List" { Ok("[]".into()) } else { Err("SCARD_E_NO_SMARTCARD".into()) }) }
    let works = state.is_open && state.is_unlocked;
    Some(match name.as_str() {
        "/FiscalDrive/List" => Ok(format!(r#"[{{"ReaderName":"127.0.0.1:4387","FactoryID":"{FACTORY}","AppletVersion":"0400"}}]"#)),
        "/FiscalDrive/Info/{FactoryID}" => Ok(format!(r#"{{"AppletVersion":"0400","TerminalID":"ZZ000000000000","Locked":{}}}"#, !state.is_unlocked)),
        "/FiscalDrive/FiscalMemory/Info/{FactoryID}" => Ok(format!(r#"{{"TerminalID":"ZZ000000000000","ReceiptSeq":{},"ReceiptsCount":{}}}"#, state.registered.len(), state.registered.len() - state.sent)),
        "/FiscalDrive/State/Sync/{FactoryID}" => { state.is_unlocked = true; Ok("OK".into()) }
        "/FiscalDrive/ZReport/Open/{FactoryID}" if state.is_unlocked && !state.is_open => { state.is_open = true; Ok("OK".into()) }
        "/FiscalDrive/ZReport/Close/{FactoryID}" if works => { state.is_open = false; Ok("OK".into()) }
        "/FiscalDrive/Receipt/GetTXID/{FactoryID}" => {
            let text = if as_form { field(body, "JsonReceipt") } else { body.to_string() };
            J::read(&text).and_then(|receipt| check(&receipt).map(|()| receipt)).map(|receipt| { state.receipts.push(receipt); format!("\"{}\"", state.receipts.len()) })
        }
        "/FiscalDrive/Receipt/RegisterTXID/{FactoryID}" if works => {
            let number: usize = field(query, "TXID").parse().unwrap_or(0);
            if number == 0 || number > state.receipts.len() { return Some(Err("TXID not found".into())) }
            if !state.registered.contains(&number) { state.registered.push(number) }
            if std::mem::take(&mut state.loses_an_answer) { return None }
            let place = state.registered.iter().position(|own| *own == number).unwrap() + 1;
            Ok(format!(r#"{{"TerminalID":"ZZ000000000000","ReceiptSeq":{place},"DateTime":"2024-09-04 09:45:38","FiscalSign":"32026250853{place}","QRCodeURL":"https://ofd.example/check?t=ZZ000000000000&r={place}&c=20240904094538&s=32026250853{place}"}}"#))
        }
        "/DataBase/Files/Sync/FullReceipts/{FactoryID}" => { state.sent = state.registered.len(); Ok(r#"{"Items":[],"SuccessfulsCount":0}"#.into()) }
        "/DataBase/Files/Sync/ZReports/{FactoryID}" => Ok(r#"{"Items":[],"SuccessfulsCount":1}"#.into()),
        _ => Err("ERROR_ZREPORT_IS_NOT_OPEN".into()),
    })
}
pub fn number(from: &J, name: &str) -> i64 { if let Some(J::Num(number)) = from.get(name) { i64::try_from(*number).unwrap() } else { -1 } }
/// What the description demands of a receipt.
fn check(receipt: &J) -> Result<(), String> {
    let Some(J::Arr(items)) = receipt.get("Items") else { return Err("Items".into()) };
    let goods: i64 = items.iter().map(|item| number(item, "Price") - number(item, "Discount") - number(item, "Other")).sum();
    let paid = number(receipt, "ReceivedCash") + number(receipt, "ReceivedCard");
    if (paid - goods).abs() > 10_000 { return Err(format!("sums: {paid} and {goods}")) }
    let is_good = |item: &J| item.get("SPIC").and_then(J::str).is_some_and(|code| code.len() == 17) && item.get("PackageCode").and_then(J::str).is_some_and(|code| !code.is_empty()) && number(item, "Price") > 0 && number(item, "Amount") > 0;
    if !items.iter().all(is_good) { return Err("item".into()) }
    let refund = receipt.get("RefundInfo");
    if (number(receipt, "Operation") == 1) != refund.is_some() { return Err("RefundInfo".into()) }
    if refund.is_some_and(|sale| sale.get("DateTime").and_then(J::str).is_none_or(|time| time.len() != 14 || !time.bytes().all(|sign| sign.is_ascii_digit()))) { return Err("RefundInfo.DateTime".into()) }
    Ok(())
}
