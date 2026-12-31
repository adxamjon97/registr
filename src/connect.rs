//! Calls between programs by the Connect protocol: `КлиентConnect` asks, `ВызовConnect` helps an HTTP service of a configuration to answer.
//! Where a `.proto` says `stream`, a value is an array of messages. A side says all it has and then listens; only a gRPC client with a handler gets messages as they come.
//! With `Протокол = "grpc"` the client speaks gRPC, and the server answers in the protocol it is asked in: a module sees no difference.
//! The names are ours: 1C has announced `GRPCКлиент` and has not described it. A call is a plain POST with JSON or protobuf, so users, rights, tokens and limits are those of HTTP services, and nothing new listens.
use crate::extra::{value, Extra};
use crate::grpc::{self, code_of, CODES};
use crate::http::Link;
use crate::interp::{num, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::jwt::J;
use crate::objects::Obj;
use crate::proto::{package, Method, Package, P};
use crate::value::Value;
use crate::wire::{as_bag, bag, said, Body};
use rust_decimal::prelude::ToPrimitive;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// Seconds an answer is waited for when nothing is said, and the longest wait.
const WAIT: i64 = 180;
const LONGEST: f64 = 86_400.0;
/// A message of another server in a text of an error.
const SAID: usize = 4000;
const JSON: &str = "application/json";
const PROTO: &str = "application/proto";
fn kind_of(t: &str) -> String { t.split(';').next().unwrap_or("").trim().to_lowercase() }
/// `пакет.Сервис/Метод`; what stands before the last two parts of an address is the way to them.
fn aim(path: &str) -> String { let mut p = path.trim_matches('/').rsplit('/'); match (p.next(), p.next()) { (Some(m), Some(s)) => format!("{s}/{m}"), (m, _) => m.unwrap_or("").into() } }
/// How messages go: one as a whole body, or many with their lengths, the last piece of which says how the call has ended.
#[derive(Clone, Copy, PartialEq)]
enum Way { Plain, Stream(/** JSON */ bool), Grpc }
fn stream_kind(json: bool) -> &'static str { if json { "application/connect+json" } else { "application/connect+proto" } }
/// The last piece of a stream of Connect.
const END: u8 = 2;
fn ending(j: Vec<(String, J)>) -> R<Vec<u8>> { let mut b = grpc::wrap(J::Map(j).text().into_bytes())?; b[0] = END; Ok(b) }
/// Messages of a value: one, or those of an array.
fn messages(i: &Interp, p: &Package, m: usize, many: bool, v: &Value) -> Res<Vec<P>> {
    if !many { return Ok(vec![p.from_value(i, m, v)?]) }
    let Value::Obj(o) = v else { return Err("Потоковый метод: нужен массив сообщений".into()) };
    let Obj::Array(a) = &**o else { return Err("Потоковый метод: нужен массив сообщений".into()) };
    let a = a.borrow().clone();
    a.iter().map(|v| p.from_value(i, m, v)).collect()
}
fn packed(p: &Package, m: usize, v: &[P], json: bool) -> R<Vec<u8>> { let mut o = vec![]; for v in v { o.extend(grpc::wrap(write(p, m, v, json)?)?) } Ok(o) }
fn write(p: &Package, m: usize, v: &P, json: bool) -> R<Vec<u8>> { if json { p.json(m, v).map(String::into_bytes) } else { p.encode(m, v) } }
fn read(p: &Package, m: usize, b: &[u8], json: bool) -> R<P> { if json { p.from_json(std::str::from_utf8(b).map_err(|_| "JSON не в UTF-8")?, m) } else { p.decode(b, m) } }

/// `КлиентConnect`
struct Client { url: String, pack: Rc<Package>, token: Option<String>, json: Cell<bool>, wait: RefCell<Value>, heads: RefCell<Value>, link: RefCell<Option<Link>>, /** gRPC, and its connection. */ grpc: Cell<bool>, two: RefCell<Option<crate::http2::Client>> }
impl Client {
    fn call(&self, i: &Interp, a: &[Value]) -> Res {
        let path = i.text(need(a, 0)?)?;
        let path = path.trim().trim_start_matches('/');
        let Some(Method { input, output, many_in, many_out }) = self.pack.method(path) else { return Err(format!("КлиентConnect: метода «{path}» нет в пакете. Имя пишут так: пакет.Сервис/Метод").into()) };
        let handler = said(a, 3).cloned();
        if let Some(h) = &handler {
            if !many_out { return Err(format!("КлиентConnect: {path} отвечает одним сообщением, обработчик не нужен").into()) }
            if !matches!(h, Value::Obj(o) if matches!(&**o, Obj::Notify { .. })) { return Err("КлиентConnect: обработчик сообщений должен быть ОписаниеОповещения".into()) }
        }
        let wait = self.wait.borrow().clone();
        let wait = num(said(a, 2).unwrap_or(&wait))?.to_f64().unwrap_or(0.0);
        if wait <= 0.0 { return Err("КлиентConnect: таймаут должен быть больше нуля".into()) }
        let wait = Duration::from_secs_f64(wait.clamp(0.001, LONGEST));
        let json = self.json.get();
        let grpc = self.grpc.get();
        let stream = !grpc && (many_in || many_out);
        let kind = if stream { stream_kind(json) } else if json { JSON } else { PROTO };
        let asked = messages(i, &self.pack, input, many_in, need(a, 1)?)?;
        let body = if grpc || stream { packed(&self.pack, input, &asked, json)? } else { write(&self.pack, input, &asked[0], json)? };
        drop(asked);
        let mut fields = i.fields(&self.heads.borrow().clone())?;
        // what belongs to the protocol is ours to say
        fields.retain(|f| !["Content-Type", "Content-Length", "Transfer-Encoding", "Content-Encoding", "Accept-Encoding"].iter().any(|n| f.0.eq_ignore_ascii_case(n)) && !f.0.to_lowercase().starts_with(if grpc { "grpc-" } else { "connect-" }) && !(self.token.is_some() && f.0.eq_ignore_ascii_case("Authorization")));
        if let Some(t) = &self.token { fields.push(("Authorization".into(), format!("Bearer {t}"))) }
        let no = |code: &str, text: &str, extra: String| Exc::told(format!("{}, {path}: {code}: {}", if grpc { "gRPC" } else { "Connect" }, text.chars().take(SAID).collect::<String>()), code, extra);
        let till = Instant::now() + wait;
        let value = |b: &[u8]| read(&self.pack, output, b, json).map_err(Exc::from).and_then(|v| self.pack.to_value(i, output, v)).map_err(|x| no("internal", &x.text, String::new()));
        // what has come at the end: to the handler, into an array, or the only one
        let give = |m: Vec<&[u8]>| -> Res {
            if let Some(h) = &handler { for m in m { i.notify(h, value(m)?)? } return Ok(Value::Undefined) }
            if many_out { return Ok(Value::obj(Obj::Array(RefCell::new(m.into_iter().map(&value).collect::<Res<_>>()?)))) }
            match m[..] { [m] => value(m), [] => Err(no("internal", "Нет сообщения", String::new())), _ => Err(no("unimplemented", "Больше одного сообщения, а метод не потоковый", String::new())) }
        };
        if grpc {
            fields.retain(|f| !crate::http2::of_connection(&f.0) && !f.0.eq_ignore_ascii_case("te") && !f.0.eq_ignore_ascii_case("host"));
            fields.iter_mut().for_each(|f| { f.0.make_ascii_lowercase(); f.1 = f.1.trim().into() });
            if !fields.iter().any(|f| f.0 == "user-agent") { fields.push(("user-agent".into(), concat!("Registr/", env!("CARGO_PKG_VERSION")).into())) }
            fields.extend([("te", "trailers".to_string()), ("content-type", if json { "application/grpc+json" } else { "application/grpc+proto" }.into()), ("grpc-timeout", format!("{}m", wait.as_millis().max(1)))].map(|f| (f.0.to_string(), f.1)));
            let mut stopped = None;
            let a = crate::http_client::call2(&self.two, &format!("{}/{path}", self.url), &fields, &body, till, &mut |a| {
                let Some(h) = handler.as_ref().filter(|_| grpc::ours(a)) else { return true };
                let mut at = 0;
                while let Some((flags, m, n)) = grpc::first(&a.body[at..]) {
                    let r = if flags != 0 { Err(no("unimplemented", "Сжатые сообщения не поддерживаются", String::new())) } else { value(m).and_then(|v| i.notify(h, v)) };
                    if let Err(x) = r { stopped = Some(x); return false }
                    at += n;
                }
                a.body.drain(..at);
                true
            });
            // the handler has had enough: its own words are what the caller reads
            if let Some(x) = stopped { return Err(x) }
            let body = grpc::read(a).map_err(|x| no(x.0, &x.1, x.2.chars().take(SAID).collect()))?;
            let m = grpc::all(&body).map_err(|x| no(if x.0 == "invalid_argument" { "internal" } else { x.0 }, x.1, String::new()))?;
            return give(m)
        }
        fields.extend([("Content-Type".into(), kind.into()), ("Connect-Protocol-Version".into(), "1".into()), ("Connect-Timeout-Ms".into(), wait.as_millis().max(1).to_string())]);
        let (code, heads, body) = crate::http_client::call(&self.link, &format!("{}/{path}", self.url), fields, body, till).map_err(|x| if Instant::now() >= till { no("deadline_exceeded", "время ожидания истекло", String::new()) } else { no("unavailable", &x, String::new()) })?;
        let came = heads.iter().find(|f| f.0.eq_ignore_ascii_case("Content-Type")).map(|f| kind_of(&f.1)).unwrap_or_default();
        if code == 200 {
            if came != kind { return Err(no("unknown", &format!("ответ не похож на Connect: Content-Type «{}»", came.chars().filter(|c| !c.is_control()).take(100).collect::<String>()), String::new())) }
            if !stream { return value(&body) }
            let (mut m, mut b) = (vec![], &body[..]);
            let end = loop {
                let Some((flags, x, n)) = grpc::first(b) else { return Err(no("unknown", "сервер не сказал, чем кончился вызов", String::new())) };
                b = &b[n..];
                match flags { 0 if m.len() < grpc::MANY => m.push(x), 0 => return Err(no("resource_exhausted", "Слишком много сообщений", String::new())), END if b.is_empty() => break x, END => return Err(no("internal", "Данные после конца потока", String::new())), _ => return Err(no("unimplemented", "Сжатые сообщения не поддерживаются", String::new())) }
            };
            let end = std::str::from_utf8(end).ok().and_then(|t| J::read_within(t, 32, 100_000).ok()).ok_or_else(|| no("internal", "Конец потока не прочитан", String::new()))?;
            let Some(j) = end.get("error") else { return give(m) };
            // messages before an error have come all the same
            if handler.is_some() { give(m)?; }
            let code = j.str("code").and_then(|c| CODES.iter().find(|x| x.0 == c)).map_or("unknown", |c| c.0);
            return Err(no(code, j.str("message").unwrap_or(""), j.get("details").map(|d| d.text().chars().take(SAID).collect()).unwrap_or_default()))
        }
        let told = if came == JSON { std::str::from_utf8(&body).ok().and_then(|t| J::read_within(t, 32, 100_000).ok()) } else { None };
        let known = told.as_ref().and_then(|j| j.str("code")).and_then(|c| CODES.iter().find(|x| x.0 == c));
        Err(match (known, &told) {
            (Some(c), Some(j)) => no(c.0, j.str("message").unwrap_or(""), j.get("details").map(|d| d.text().chars().take(SAID).collect()).unwrap_or_default()),
            _ => no(code_of(code), &format!("код HTTP {code}"), String::new()),
        })
    }
}
impl Extra for Client {
    fn kind(&self) -> &'static str { "КлиентConnect" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low { "адрес" | "address" => Value::str(&self.url), "использоватьjson" | "usejson" => Value::Bool(self.json.get()), "протокол" | "protocol" => Value::str(if self.grpc.get() { "grpc" } else { "connect" }), "таймаут" | "timeout" => self.wait.borrow().clone(), "заголовки" | "headers" => self.heads.borrow().clone(), _ => return Ok(None) }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        match low { "протокол" | "protocol" => self.grpc.set(match &*i.text(v)?.trim().to_lowercase() { "connect" => false, "grpc" => true, _ => return Err("КлиентConnect: Протокол может быть «connect» или «grpc»".into()) }), "использоватьjson" | "usejson" => self.json.set(truth(v)?), "таймаут" | "timeout" => { let n = num(v)?; *self.wait.borrow_mut() = Value::Num(n) } "заголовки" | "headers" => { i.fields(v)?; *self.heads.borrow_mut() = v.clone() } _ => return Ok(false) }
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { if matches!(low, "вызвать" | "call") { Client::call(self, i, a).map(Some) } else { Ok(None) } }
}

/// `ВызовConnect`: a request that has come to an HTTP service. `no`: the answer to one that cannot be taken; whatever the module says then, the client gets this one.
struct Call { pack: Rc<Package>, path: String, output: usize, json: bool, way: Way, /** The answer is a stream. */ many: bool, value: Value, till: Option<Instant>, no: Option<Value> }
fn reply(code: i64, kind: &str, more: &[(&str, &str)], body: Vec<u8>) -> Value {
    let heads: Vec<(String, String)> = [("Content-Type", kind)].iter().chain(more).map(|x| (x.0.into(), x.1.into())).collect();
    let v = bag("HTTPСервисОтвет", vec![("КодСостояния", Value::int(code)), ("Причина", Value::str("")), ("Заголовки", Value::obj(Obj::Map(RefCell::new(crate::http_client::map(&heads)))))]);
    if let Some(b) = as_bag(&v, "HTTPСервисОтвет") { *b.body.borrow_mut() = Body::Bytes(Rc::new(body)) }
    v
}
fn fault(way: Way, code: &str, text: &str, more: &[(&str, &str)]) -> R<Value> {
    let http = CODES.iter().find(|c| c.0 == code).ok_or_else(|| format!("ВызовConnect: кода «{}» нет. Есть {}", code.chars().take(50).collect::<String>(), CODES.map(|c| c.0).join(", ")))?.1;
    if way == Way::Grpc { let s = grpc::status(code, text); return Ok(reply(200, "application/grpc", &s.iter().map(|f| (f.0, &*f.1)).chain(more.iter().copied()).collect::<Vec<_>>(), vec![])) }
    let mut j = vec![("code".to_string(), J::Str(code.into()))];
    if !text.is_empty() { j.push(("message".into(), J::Str(text.into()))) }
    if let Way::Stream(json) = way { return Ok(reply(200, stream_kind(json), more, ending(vec![("error".into(), J::Map(j))])?)) }
    Ok(reply(http, JSON, more, J::Map(j).text().into_bytes()))
}
impl Call {
    fn new(i: &Interp, req: &Value, pack: Rc<Package>) -> Res<Call> {
        let from = as_bag(req, "HTTPСервисЗапрос").ok_or("ВызовConnect: нужен HTTPСервисЗапрос")?;
        let fields = i.fields(&from.at("Заголовки"))?;
        let field = |n: &str| fields.iter().find(|f| f.0.eq_ignore_ascii_case(n)).map(|f| f.1.trim());
        let mut c = Call { path: aim(&(i.text(&from.at("БазовыйURL"))? + &i.text(&from.at("ОтносительныйURL"))?)), pack, output: 0, json: false, way: Way::Plain, many: false, value: Value::Undefined, till: None, no: None };
        let plain = |code: i64, more: (&str, &str), t: &str| Ok(Some(reply(code, "text/plain; charset=utf-8", &[more], t.as_bytes().to_vec())));
        // `Ok(None)`: all is well
        let no = (|| -> Res<Option<Value>> {
            if i.text(&from.at("HTTPМетод"))? != "POST" { return plain(405, ("Allow", "POST"), "Connect: нужен POST") }
            let kind = kind_of(field("Content-Type").unwrap_or(""));
            if let Some(json) = grpc::kind(&kind) { (c.way, c.json) = (Way::Grpc, json) } else { c.json = match &*kind {
                JSON => true, PROTO => false,
                "application/connect+json" => { c.way = Way::Stream(true); true } "application/connect+proto" => { c.way = Way::Stream(false); false }
                k => return plain(415, ("Accept-Post", "application/json, application/proto, application/connect+json, application/connect+proto"), if k.starts_with("application/grpc") { "gRPC-Web не поддерживается, только Connect и gRPC" } else { "Нужен application/json или application/proto" }),
            } }
            let (way, grpc) = (c.way, c.way == Way::Grpc);
            let bad = |t: &str| Ok(Some(fault(way, "invalid_argument", t, &[])?));
            if grpc { if let Some(t) = field("Grpc-Timeout") { let Some(t) = grpc::wait(t) else { return bad("grpc-timeout: нужно целое число, не длиннее 8 цифр, и единица: H, M, S, m, u, n") }; c.till = Instant::now().checked_add(t) } } else {
            if field("Connect-Protocol-Version").is_some_and(|v| v != "1") { return bad("Connect-Protocol-Version: поддерживается только 1") }
            if field(if way == Way::Plain { "Content-Encoding" } else { "Connect-Content-Encoding" }).is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("identity")) { return Ok(Some(fault(way, "unimplemented", "Сжатые запросы не поддерживаются", &[("Accept-Encoding", "identity")])?)) }
            if let Some(t) = field("Connect-Timeout-Ms") {
                let Some(ms) = t.parse::<u64>().ok().filter(|_| t.len() <= 10 && t.bytes().all(|b| b.is_ascii_digit())) else { return bad("Connect-Timeout-Ms: нужно целое число, не длиннее 10 цифр") };
                c.till = Some(Instant::now() + Duration::from_millis(ms));
            } }
            let Some(m) = c.pack.method(&c.path) else { return Ok(Some(fault(way, "unimplemented", "Такого метода нет", &[])?)) };
            let stream = m.many_in || m.many_out;
            if !grpc && stream != (way != Way::Plain) { return Ok(Some(fault(way, "unimplemented", if stream { "Метод потоковый: нужен application/connect+json или application/connect+proto" } else { "Метод не потоковый: нужен application/json или application/proto" }, &[])?)) }
            (c.output, c.many) = (m.output, m.many_out);
            let body = crate::http_client::whole(&from.body.borrow())?;
            let all = if way == Way::Plain { Ok(vec![&body[..]]) } else if m.many_in { grpc::all(&body) } else { grpc::unwrap(&body).map(|b| vec![b]) };
            let all = match all { Ok(b) => b, Err(x) => return Ok(Some(fault(way, x.0, x.1, &[if grpc { ("Grpc-Accept-Encoding", "identity") } else { ("Connect-Accept-Encoding", "identity") }])?)) };
            let v = all.into_iter().map(|b| read(&c.pack, m.input, b, c.json).map_err(Exc::from).and_then(|v| c.pack.to_value(i, m.input, v))).collect::<Res<Vec<Value>>>();
            match v { Ok(mut v) => c.value = if m.many_in { Value::obj(Obj::Array(RefCell::new(v))) } else { v.remove(0) }, Err(x) => return bad(&x.text) }
            Ok(None)
        })()?;
        c.no = no;
        Ok(c)
    }
}
impl Extra for Call {
    fn kind(&self) -> &'static str { "ВызовConnect" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low { "метод" | "method" => Value::str(&self.path), "значение" | "value" => self.value.clone(), "отказ" | "refusal" => self.no.clone().unwrap_or(Value::Undefined), _ => return Ok(None) }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "ответить" | "reply" | "ошибка" | "error") { return Ok(None) }
        if let Some(n) = &self.no { return Ok(Some(n.clone())) }
        Ok(Some(if matches!(low, "ошибка" | "error") { fault(self.way, i.text(need(a, 0)?)?.trim(), &said(a, 1).map_or(Ok(String::new()), |v| i.text(v))?, &[])? } else {
            let v = messages(i, &self.pack, self.output, self.many, need(a, 0)?)?;
            let b = if self.way == Way::Plain { write(&self.pack, self.output, &v[0], self.json)? } else { packed(&self.pack, self.output, &v, self.json)? };
            // the client has stopped waiting: he must not read of a success
            if self.till.is_some_and(|t| Instant::now() >= t) { fault(self.way, "deadline_exceeded", "Время вызова вышло", &[])? } else if let Way::Stream(json) = self.way { reply(200, stream_kind(json), &[], [b, ending(vec![])?].concat()) } else if self.way == Way::Grpc { reply(200, if self.json { "application/grpc+json" } else { "application/grpc+proto" }, &[("Grpc-Status", "0")], b) } else { reply(200, if self.json { JSON } else { PROTO }, &[], b) }
        }))
    }
}
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "клиентconnect" => {
            let url = i.text(need(a, 0)?)?.trim().trim_end_matches('/').to_string();
            crate::http_client::address(&url)?;
            if url.contains('?') { return Err("КлиентConnect: в адресе не должно быть параметров".into()) }
            let token = said(a, 2).map(|v| i.text(v)).transpose()?.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            // RFC 6750, 2.1
            if token.as_ref().is_some_and(|t| !t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))) { return Err("КлиентConnect: в токене недопустимые знаки".into()) }
            value(Client { url, pack: package(need(a, 1)?)?, token, json: Cell::new(false), wait: RefCell::new(Value::int(WAIT)), heads: RefCell::new(crate::http_client::new_map()), link: Default::default(), grpc: Cell::new(false), two: Default::default() })
        }
        "вызовconnect" => value(Call::new(i, need(a, 0)?, package(need(a, 1)?)?)?),
        _ => return Ok(None),
    }))
}
