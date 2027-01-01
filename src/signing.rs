//! Signatures of E-IMZO, the program of the state for keys: it stands on the computer of the person and is asked over a WebSocket.
//! The key and its password never come here: the window of E-IMZO asks for the password. `ПолучитьКлючиЭИмзо`, `ПодписатьЭИмзо`.
use crate::interp::{Interp, Res, struct_put};
use crate::jobs::{given, need};
use crate::mcp::{J, obj};
use crate::objects::Obj;
use crate::value::{Value, parse_date};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

type R<T> = Result<T, String>;
const HOME: &str = "127.0.0.1:64646";
const PATH: &str = "/service/cryptapi";
const ACCEPT: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const LIMIT: usize = 64 << 20;
/// A list comes at once; a signature waits until the person has typed the password.
const SOON: Duration = Duration::from_secs(10);
const TYPED: Duration = Duration::from_secs(180);

/// What a server of WebSocket answers to the key of a client, as RFC 6455 says.
#[must_use]
pub fn accept(nonce: &str) -> String { crate::picture::base64(&crate::hash::sha1(format!("{nonce}{ACCEPT}").as_bytes())) }

/// A key as E-IMZO lists it: where its file is and what its certificate says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Key { pub place: [String; 4], pub person: String, pub company: String, pub tin: String, pub pinfl: String, pub serial: String, pub from: Option<i64>, pub to: Option<i64> }

impl Key {
    /// Reads `CN=…,O=…,1.2.860.3.16.1.1=…,VALIDTO=2027.10.14 23:59:59`.
    fn new(place: [String; 4]) -> Key {
        let fields: Vec<(String, String)> = place[3].split(',').filter_map(|part| part.split_once('=')).map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_string())).collect();
        let of = |names: &[&str]| fields.iter().find(|(name, _)| names.contains(&name.as_str())).map_or(String::new(), |(_, value)| value.clone());
        let day = |name: &str| parse_date(&of(&[name]).chars().filter(char::is_ascii_digit).collect::<String>());
        let (person, own) = (of(&["cn"]).to_uppercase(), of(&["uid"]));
        // a key of a company names the company in a field of its own, a key of a person has only the number of the person
        let tin = Some(of(&["1.2.860.3.16.1.1", "inn"])).filter(|tin| !tin.is_empty()).unwrap_or(own);
        Key { person, company: of(&["o"]), tin, pinfl: of(&["1.2.860.3.16.1.2", "pinfl"]), serial: of(&["serialnumber"]), from: day("validfrom"), to: day("validto"), place }
    }
}

/// What E-IMZO gives for a signature: PKCS#7 in Base64, the bare value of the signature in hex (a stamp of time is asked by it), the number of the certificate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signed { pub pkcs7: String, pub value: String, pub serial: String }

/// An open line to E-IMZO.
pub struct Line { stream: TcpStream }

impl Line {
    /// Joins the program at `address` of this computer.
    ///
    /// # Errors
    /// E-IMZO is not there, or something else answers at its place.
    pub fn open(address: &str) -> R<Line> {
        let place: SocketAddr = address.parse().map_err(|_| format!("{address}: {}", t!("неверный адрес")))?;
        if !place.ip().is_loopback() { return Err(t!("E-IMZO спрашивают только на этом компьютере").into()) }
        let stream = TcpStream::connect_timeout(&place, Duration::from_secs(3)).map_err(|_| t!("Программа E-IMZO не запущена. Запустите её и повторите").to_string())?;
        let mut line = Line { stream };
        line.hello(address).map_err(|error| format!("{}: {error}", t!("E-IMZO не отвечает")))?;
        Ok(line)
    }

    fn hello(&mut self, address: &str) -> std::io::Result<()> {
        let wrong = || std::io::Error::new(std::io::ErrorKind::InvalidData, "WebSocket");
        self.stream.set_read_timeout(Some(SOON))?;
        self.stream.set_write_timeout(Some(SOON))?;
        let mut nonce = [0; 16];
        crate::db::random(&mut nonce)?;
        let nonce = crate::picture::base64(&nonce);
        write!(self.stream, "GET {PATH} HTTP/1.1\r\nHost: {address}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nOrigin: http://localhost\r\nSec-WebSocket-Key: {nonce}\r\nSec-WebSocket-Version: 13\r\n\r\n")?;
        let (mut head, mut byte) = (vec![], [0]);
        // by bytes: a frame may come right after the head
        while !head.ends_with(b"\r\n\r\n") {
            self.stream.read_exact(&mut byte)?;
            head.push(byte[0]);
            if head.len() > 8192 { return Err(wrong()) }
        }
        let head = String::from_utf8_lossy(&head).into_owned();
        let told = head.lines().filter_map(|row| row.split_once(':')).find(|(name, _)| name.eq_ignore_ascii_case("sec-websocket-accept")).map(|(_, value)| value.trim().to_string());
        let awaited = accept(&nonce);
        if !head.starts_with("HTTP/1.1 101") || told.as_deref() != Some(awaited.as_str()) { return Err(wrong()) }
        Ok(())
    }

    fn send(&mut self, kind: u8, body: &[u8]) -> std::io::Result<()> {
        let mut frame = vec![0x80 | kind];
        match body.len() {
            size @ ..=125 => frame.push(0x80 | size as u8),
            size @ 126..=65535 => { frame.push(0x80 | 126); frame.extend((size as u16).to_be_bytes()) }
            size => { frame.push(0x80 | 127); frame.extend((size as u64).to_be_bytes()) }
        }
        let mut mask = [0; 4];
        crate::db::random(&mut mask)?;
        frame.extend(mask);
        frame.extend(body.iter().zip(mask.iter().cycle()).map(|(byte, key)| byte ^ key));
        self.stream.write_all(&frame)?;
        self.stream.flush()
    }

    fn message(&mut self) -> std::io::Result<Vec<u8>> {
        let wrong = |text: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, text.to_string());
        let mut whole = vec![];
        loop {
            let mut head = [0; 2];
            self.stream.read_exact(&mut head)?;
            let size = match head[1] & 0x7f {
                126 => { let mut long = [0; 2]; self.stream.read_exact(&mut long)?; u64::from(u16::from_be_bytes(long)) }
                127 => { let mut long = [0; 8]; self.stream.read_exact(&mut long)?; u64::from_be_bytes(long) }
                size => u64::from(size),
            };
            if head[1] & 0x80 != 0 || size > LIMIT as u64 || whole.len() + size as usize > LIMIT { return Err(wrong("frame")) }
            let mut body = vec![0; size as usize];
            self.stream.read_exact(&mut body)?;
            match head[0] & 0x0f {
                8 => return Err(wrong("closed")),
                9 => self.send(10, &body)?,
                10 => {}
                _ => { whole.extend(body); if head[0] & 0x80 != 0 { return Ok(whole) } }
            }
        }
    }

    /// One question and its answer.
    fn ask(&mut self, question: &J, patience: Duration) -> R<J> {
        let broken = |error: std::io::Error| match error.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => t!("E-IMZO долго не отвечает. Закройте его окно и повторите").to_string(),
            _ => format!("{}: {error}", t!("E-IMZO не отвечает")),
        };
        self.stream.set_read_timeout(Some(patience)).map_err(broken)?;
        self.send(1, question.write().as_bytes()).map_err(broken)?;
        let answer = J::read(&String::from_utf8_lossy(&self.message().map_err(broken)?))?;
        if answer.get("success") == Some(&J::Bool(true)) { return Ok(answer) }
        let why = answer.get("reason").and_then(J::str).unwrap_or_default();
        Err(if why.is_empty() { t!("E-IMZO отказала без причины").into() } else { format!("E-IMZO: {why}") })
    }

    /// `access`: pairs «address, key» that the makers of E-IMZO give to a program; without them it answers only to itself.
    ///
    /// # Errors
    /// The key of access is refused.
    pub fn admit(&mut self, access: &[String]) -> R<()> {
        if access.is_empty() { return Ok(()) }
        self.ask(&obj([("name", "apikey".into()), ("arguments", J::Arr(access.iter().cloned().map(J::from).collect()))]), SOON).map(|_| ())
    }

    /// The keys on this computer.
    ///
    /// # Errors
    /// E-IMZO refuses or is silent.
    pub fn keys(&mut self) -> R<Vec<Key>> {
        let answer = self.ask(&obj([("plugin", "pfx".into()), ("name", "list_all_certificates".into())]), SOON)?;
        let Some(J::Arr(list)) = answer.get("certificates") else { return Ok(vec![]) };
        Ok(list.iter().map(|one| Key::new(["disk", "path", "name", "alias"].map(|field| one.get(field).and_then(J::str).unwrap_or_default().to_string()))).collect())
    }

    /// Signs each of `items`; the key is opened once, so the password is typed once. `is_apart`: the data do not stand inside the signature.
    ///
    /// # Errors
    /// The password is wrong, the person has closed the window, the key is out of date.
    pub fn sign(&mut self, place: [String; 4], items: &[Vec<u8>], is_apart: bool) -> R<Vec<Signed>> {
        let opened = self.ask(&obj([("plugin", "pfx".into()), ("name", "load_key".into()), ("arguments", J::Arr(place.into_iter().map(J::from).collect()))]), TYPED)?;
        let key = opened.get("keyId").and_then(J::str).ok_or_else(|| t!("E-IMZO не открыла ключ").to_string())?.to_string();
        items.iter().map(|data| self.sign_one(&key, data, is_apart)).collect()
    }

    fn sign_one(&mut self, key: &str, data: &[u8], is_apart: bool) -> R<Signed> {
        let asked = vec![crate::picture::base64(data).into(), key.into(), if is_apart { "yes" } else { "no" }.into()];
        let signed = self.ask(&obj([("plugin", "pkcs7".into()), ("name", "create_pkcs7".into()), ("arguments", J::Arr(asked))]), TYPED)?;
        let of = |name: &str| signed.get(name).and_then(J::str).unwrap_or_default().to_string();
        let all = Signed { pkcs7: of("pkcs7_64"), value: of("signature_hex"), serial: of("signer_serial_number") };
        if all.pkcs7.is_empty() { Err(t!("E-IMZO не отдала подпись").into()) } else { Ok(all) }
    }
}

const PLACE: [&str; 4] = ["Диск", "Путь", "Имя", "Описание"];

impl Interp {
    pub(crate) fn signing_function(&self, low: &str, given_values: &[Value]) -> Option<Res<Value>> {
        Some(match low {
            "получитьключиэимзо" | "geteimzokeys" => self.signing_keys(given_values),
            "подписатьэимзо" | "signwitheimzo" => self.sign_with(given_values),
            _ => return None,
        })
    }

    /// «address=key» by commas, as the makers of E-IMZO send them.
    fn signing_line(&self, access: Option<&Value>) -> Res<Line> {
        let access = access.map_or(Ok(String::new()), |value| self.text(value))?;
        let pairs: Vec<String> = access.split([',', ';', '\n']).filter_map(|pair| pair.split_once('=')).flat_map(|(address, key)| [address.trim().to_string(), key.trim().to_string()]).collect();
        let address = std::env::var("REGISTR_EIMZO_ADDRESS").ok().filter(|address| !address.is_empty());
        let mut line = Line::open(address.as_deref().unwrap_or(HOME))?;
        line.admit(&pairs)?;
        Ok(line)
    }

    fn signing_keys(&self, given_values: &[Value]) -> Res<Value> {
        let keys = self.signing_line(given(given_values, 0))?.keys()?;
        let date = |day: Option<i64>| day.map_or(Value::Undefined, Value::Date);
        let all = keys.into_iter().map(|key| {
            let fields = RefCell::new(vec![]);
            for (name, value) in [("Владелец", key.person), ("Организация", key.company), ("ИНН", key.tin), ("ПИНФЛ", key.pinfl), ("СерийныйНомер", key.serial)] { struct_put(&fields, name, Value::str(&value))? }
            struct_put(&fields, "ДействуетС", date(key.from))?;
            struct_put(&fields, "ДействуетДо", date(key.to))?;
            for (name, value) in PLACE.iter().zip(key.place) { struct_put(&fields, name, Value::str(&value))? }
            Ok(Value::obj(Obj::Struct(fields)))
        }).collect::<Res<Vec<Value>>>()?;
        Ok(Value::obj(Obj::Array(RefCell::new(all))))
    }

    fn sign_with(&self, given_values: &[Value]) -> Res<Value> {
        let Value::Obj(key) = need(given_values, 0)? else { return Err(t!("Ключ берут из списка ключей E-IMZO").into()) };
        let Obj::Struct(fields) = &**key else { return Err(t!("Ключ берут из списка ключей E-IMZO").into()) };
        let mut place = <[String; 4]>::default();
        for (name, slot) in PLACE.iter().zip(&mut place) {
            let value = fields.borrow().iter().find(|field| *field.low == *name.to_lowercase()).map(|field| field.value.clone());
            *slot = self.text(&value.ok_or_else(|| t!("Ключ берут из списка ключей E-IMZO").to_string())?)?;
        }
        let given_data = need(given_values, 1)?;
        let bytes = |value: &Value| Ok(match value { Value::Obj(_) => self.bytes_of(value)?.to_vec(), text => self.text(text)?.into_bytes() });
        let many = match given_data { Value::Obj(one) => match &**one { Obj::Array(list) => Some(list.borrow().clone()), _ => None }, _ => None };
        let items = match &many { Some(list) => list.iter().map(bytes).collect::<Res<Vec<_>>>()?, None => vec![bytes(given_data)?] };
        let is_apart = matches!(given(given_values, 2), Some(Value::Bool(true)));
        let mut all = self.signing_line(given(given_values, 3))?.sign(place, &items, is_apart)?.into_iter().map(|signed| {
            let fields = RefCell::new(vec![]);
            for (name, value) in [("Подпись", signed.pkcs7), ("ЗначениеПодписи", signed.value), ("СерийныйНомер", signed.serial)] { struct_put(&fields, name, Value::str(&value))? }
            Ok(Value::obj(Obj::Struct(fields)))
        }).collect::<Res<Vec<Value>>>()?;
        Ok(if many.is_some() { Value::obj(Obj::Array(RefCell::new(all))) } else { all.pop().unwrap_or(Value::Undefined) })
    }
}
