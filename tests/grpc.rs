//! gRPC: calls of our own server by our own client, bytes of HTTP/2 written by hands that mean harm, and the implementations of others.
mod wire;
use andoza::bsl_text;
use registr::service::{Limits, Server};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use wire::{base, fails, is, pem, Base};

const PROTO: &str = r#"package shop.v1;
service Shop { rpc Find(FindRequest) returns (Item) { option idempotency_level = NO_SIDE_EFFECTS; } rpc Watch(FindRequest) returns (stream Item); rpc Load(stream FindRequest) returns (Item); rpc Talk(stream FindRequest) returns (stream Item); rpc Other(FindRequest) returns (Item); }
message FindRequest { int64 id = 1; string what = 2; }
message Item { int64 id = 1; string name = 2; repeated string tags = 3; }"#;
fn pack() -> String { format!("П = Новый ПакетProtobuf(\"syntax = \"\"proto3\"\";\n|{}\"); ", PROTO.replace('"', "\"\"").replace('\n', "\n|")) }
fn xml(name: &str, root: &str) -> String { format!(r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><HTTPService><Properties><Name>{name}</Name><RootURL>{root}</RootURL><ReuseSessions>DontUse</ReuseSessions></Properties><ChildObjects>
<URLTemplate><Properties><Name>Все</Name><Template>/*</Template></Properties><ChildObjects><Method><Properties><Name>Вызвать</Name><HTTPMethod>POST</HTTPMethod><Handler>Вызвать</Handler></Properties></Method></ChildObjects></URLTemplate>
</ChildObjects></HTTPService></MetaDataObject>"#) }
const MODULE: &str = bsl_text!(
    r#"
    |
    |Функция Вызвать(Запрос)
    |  ПАКЕТ
    |  Вызов = Новый ВызовConnect(Запрос, П);
    |  Если Вызов.Отказ <> Неопределено Тогда Возврат Вызов.Отказ; КонецЕсли;
    |  Если Вызов.Метод = "shop.v1.Shop/Watch" Тогда
    |    Если Вызов.Значение.what = "no" Тогда Возврат Вызов.Ошибка("not_found", "Нет: 5%"); КонецЕсли;
    |    М = Новый Массив; Для Н = 1 По Вызов.Значение.id Цикл М.Добавить(Новый Структура("id, name", Н, Вызов.Значение.what)); КонецЦикла;
    |    Возврат Вызов.Ответить(М);
    |  ИначеЕсли Вызов.Метод = "shop.v1.Shop/Load" Тогда
    |    С = 0; Для Каждого Х Из Вызов.Значение Цикл С = С + Х.id; КонецЦикла;
    |    Возврат Вызов.Ответить(Новый Структура("id, name", С, Строка(Вызов.Значение.Количество())));
    |  ИначеЕсли Вызов.Метод = "shop.v1.Shop/Talk" Тогда
    |    М = Новый Массив; Для Каждого Х Из Вызов.Значение Цикл М.Добавить(Новый Структура("id", Х.id * 2)); КонецЦикла;
    |    Возврат Вызов.Ответить(М);
    |  КонецЕсли;
    |  Если Вызов.Метод <> "shop.v1.Shop/Find" Тогда Возврат Вызов.Ошибка("unimplemented", "Не сделано"); КонецЕсли;
    |  Что = Вызов.Значение.what;
    |  Если Что = "no" Тогда
    |    Возврат Вызов.Ошибка("not_found", "Товара «" + Вызов.Значение.id + "» нет: 5%");
    |  ИначеЕсли Что = "fault" Тогда
    |    ВызватьИсключение "Тайна модуля";
    |  ИначеЕсли Что = "big" Тогда
    |    Что = СтрСоединить(Новый Массив(Вызов.Значение.id + 1), "x");
    |  ИначеЕсли Что = "slow" Тогда
    |    Начало = ТекущаяУниверсальнаяДатаВМиллисекундах();
    |    Пока ТекущаяУниверсальнаяДатаВМиллисекундах() - Начало < 1200 Цикл КонецЦикла;
    |  КонецЕсли;
    |  Метки = Новый Массив; Метки.Добавить(ИмяПользователя()); Метки.Добавить(Запрос.Заголовки["Content-Type"]);
    |  Возврат Вызов.Ответить(Новый Структура("id, name, tags", Вызов.Значение.id, "Кольцо «" + Что + "»", Метки));
    |КонецФункции
    |
    "#
);
const TAKE: &str = bsl_text! {
    |
    |Процедура Взять(Х, Куда) Экспорт
    |  Куда.Добавить(Х.id);
    |  Если Х.id = 7 Тогда ВызватьИсключение "Хватит"; КонецЕсли;
    |КонецПроцедуры
    |
};
fn served() -> (Base, Server) {
    let b = base();
    let d = b.dir.join("HTTPServices");
    for (name, root) in [("Вызовы", "rpc"), ("Магазин", "shop.v1.Shop")] {
        std::fs::create_dir_all(d.join(name).join("Ext")).unwrap();
        std::fs::write(d.join(format!("{name}.xml")), xml(name, root)).unwrap();
        std::fs::write(d.join(name).join("Ext/Module.bsl"), MODULE.replace("ПАКЕТ", &pack())).unwrap();
    }
    let m = b.dir.join("CommonModules/Тест/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + TAKE).unwrap();
    registr::interp::Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { workers: 2, body: 100_000, head: Duration::from_secs(2), ..Default::default() }).unwrap();
    (b, s)
}
fn basic(who: &str) -> String { format!("Basic {}", registr::picture::base64(who.as_bytes())) }
const ADMIN: &str = "Администратор:Пароль1";
fn client(at: &str, more: &str) -> String { format!("{}К = Новый КлиентConnect(\"{at}\", П{more}); К.Протокол = \"gRPC\"; К.Заголовки[\"Authorization\"] = \"{}\"; ", pack(), basic(ADMIN)) }
const CODE: &str = "Исключение О = ИнформацияОбОшибке(); Р = О.Код + \"|\" + СтрЗаменить(О.Описание, \" (Вызвать)\", \"\"); КонецПопытки;";

#[test]
fn a_client_calls_our_server() {
    let (b, s) = served();
    let i = b.open("Администратор");
    // a usual address of a service, and that of other clients, which know only the server and the method
    for at in [format!("http://{}/hs/rpc/", s.address()), format!("http://{}", s.address())] {
        let to = client(&at, "");
        for (json, kind) in [("Ложь", "application/grpc+proto"), ("Истина", "application/grpc+json")] {
            is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Х = К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 9007199254740993, \"а\"\"б\")); Р = К.Протокол + Формат(Х.id, \"ЧГ=\") + Х.name + Х.tags[0] + Х.tags[1];"), &format!("grpc9007199254740993Кольцо «а\"б»Администратор{kind}"));
            is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5, \"no\")); {CODE}"), "not_found|gRPC, shop.v1.Shop/Find: not_found: Товара «5» нет: 5%");
            // a fault of the module tells nothing to a stranger
            is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"fault\")); {CODE}"), "unknown|gRPC, shop.v1.Shop/Find: unknown: Internal server error. See the event journal");
        }
    }
    let to = client(&format!("http://{}/hs/rpc", s.address()), "");
    let t = Instant::now();
    is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"slow\"), 0.3); {CODE}"), "deadline_exceeded|gRPC, shop.v1.Shop/Find: deadline_exceeded: время ожидания истекло");
    assert!(t.elapsed() < Duration::from_millis(1100), "{:?}", t.elapsed());
    // one connection serves many calls, after an error and a call that was given up, too
    is(&i, &format!("{to}Р = 0; Для Н = 1 По 20 Цикл Р = Р + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)).id; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"no\")); Исключение КонецПопытки; Если Н = 10 Тогда Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"slow\"), 0.05); Исключение КонецПопытки; КонецЕсли; КонецЦикла;"), "210");
    // more than any window at once
    is(&i, &format!("{to}Р = СтрДлина(К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5000000, \"big\")).name); Р = Р + СтрДлина(К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", СтрСоединить(Новый Массив(90001), \"x\"))).name);"), "5090018");
    is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Other\", Новый Структура); {CODE}"), "unimplemented|gRPC, shop.v1.Shop/Other: unimplemented: Не сделано");
    is(&i, &format!("{to}К.Заголовки.Очистить(); Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); {CODE}"), "unauthenticated|gRPC, shop.v1.Shop/Find: unauthenticated: Name and password are required");
    // the role of a storekeeper does not open the service
    is(&i, &format!("{to}К.Заголовки[\"Authorization\"] = \"{}\"; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); {CODE}", basic("Кладовщик:")), "permission_denied|gRPC, shop.v1.Shop/Find: permission_denied: Access denied");
    // the limit of the server holds
    is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", СтрСоединить(Новый Массив(3000000), \"я\"))); {CODE}"), "resource_exhausted|gRPC, shop.v1.Shop/Find: resource_exhausted: Request body is too large");
    // the same object speaks both
    is(&i, &format!("{to}Р = К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура).tags[1]; К.Протокол = \"connect\"; Р = Р + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура).tags[1];"), "application/grpc+protoapplication/proto");
    // streams: where the text says so, a value is an array
    let sum = "Р = Строка(М.Количество()) + \"|\"; Для Каждого Х Из М Цикл Р = Р + Х.id + Х.name + \" \"; КонецЦикла;";
    for json in ["Ложь", "Истина"] {
        let to = format!("{to}К.ИспользоватьJSON = {json}; ");
        is(&i, &format!("{to}М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 3, \"ш\")); {sum}"), "3|1ш 2ш 3ш ");
        is(&i, &format!("{to}М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура); {sum}"), "0|");
        is(&i, &format!("{to}М = Новый Массив; Для Н = 1 По 1000 Цикл М.Добавить(Новый Структура(\"id\", Н)); КонецЦикла; Х = К.Вызвать(\"shop.v1.Shop/Load\", М); Р = Формат(Х.id, \"ЧГ=\") + \"|\" + СтрЗаменить(Х.name, Символы.НПП, \"\"); М = К.Вызвать(\"shop.v1.Shop/Talk\", М); Р = Р + \"|\" + Формат(М[999].id, \"ЧГ=\");"), "500500|1000|2000");
        is(&i, &format!("{to}Х = К.Вызвать(\"shop.v1.Shop/Load\", Новый Массив); Р = Х.name;"), "0");
        is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"what\", \"no\")); {CODE}"), "not_found|gRPC, shop.v1.Shop/Watch: not_found: Нет: 5%");
    }
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Load\", Новый Структура);"), "нужен массив");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 5, Новый ОписаниеОповещения(\"А\", Тест));"), "обработчик не нужен");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура, 5, \"А\");"), "ОписаниеОповещения");
    fails(&i, &format!("{to}К.Протокол = \"soap\";"), "grpc");
}

// ---- by hand
fn fr(kind: u8, flags: u8, id: u32, body: &[u8]) -> Vec<u8> { [&(body.len() as u32).to_be_bytes()[1..], &[kind, flags], &id.to_be_bytes(), body].concat() }
fn text(t: &str) -> Vec<u8> { let n = t.len(); let mut o = if n < 127 { vec![n as u8] } else { vec![127, ((n - 127) & 127) as u8 | 128, ((n - 127) >> 7) as u8] }; o.extend(t.bytes()); o }
fn block(f: &[(&str, &str)]) -> Vec<u8> { f.iter().flat_map(|f| [vec![0], text(f.0), text(f.1)].concat()).collect() }
fn ask(path: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let who = basic(ADMIN);
    let mut f = vec![(":method", "POST"), (":scheme", "http"), (":path", path), (":authority", "127.0.0.1"), ("te", "trailers"), ("authorization", &who), ("content-type", "application/grpc")];
    for m in more { f.retain(|x| x.0 != m.0); if m.0.starts_with(':') { f.insert(0, *m) } else { f.push(*m) } }
    block(&f)
}
const FIND: &str = "/shop.v1.Shop/Find";
struct Raw { c: TcpStream, b: Vec<u8> }
impl Raw {
    fn new(s: &Server) -> Raw { let mut c = TcpStream::connect(s.address()).unwrap(); c.set_read_timeout(Some(Duration::from_secs(20))).unwrap(); c.write_all(&[&b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"[..], &fr(4, 0, 0, &[])].concat()).unwrap(); Raw { c, b: vec![] } }
    fn put(&mut self, b: &[u8]) -> &mut Raw { let _ = self.c.write_all(b); self }
    /// `None`: the connection is over.
    fn next(&mut self) -> Option<(u8, u8, u32, Vec<u8>)> {
        loop {
            if self.b.len() >= 9 { let n = u32::from_be_bytes([0, self.b[0], self.b[1], self.b[2]]) as usize; if self.b.len() >= 9 + n { let f: Vec<u8> = self.b.drain(..9 + n).collect(); return Some((f[3], f[4], u32::from_be_bytes([f[5], f[6], f[7], f[8]]), f[9..].to_vec())) } }
            let mut b = [0; 4096];
            match self.c.read(&mut b) { Ok(n) if n > 0 => self.b.extend(&b[..n]), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => panic!("the server is silent"), _ => return None }
        }
    }
    /// How the stream ends: `status N`, `reset N`, `goaway N`.
    fn end(&mut self, id: u32) -> String {
        while let Some((kind, flags, of, b)) = self.next() {
            let code = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
            match kind {
                1 if of == id && flags & 1 != 0 => { let k = b.windows(11).position(|w| w == b"grpc-status").map(|k| k + 12); return match k { Some(k) => format!("status {}", String::from_utf8_lossy(&b[k..k + usize::from(b[k - 1])])), None => "no status".into() } }
                1 if of == id && b.windows(3).any(|w| w == b"415" || w == b"405") => return format!("http {}", String::from_utf8_lossy(&b).chars().filter(char::is_ascii_digit).take(3).collect::<String>()),
                3 if of == id => return format!("reset {}", code(0)), 7 if code(4) != 0 => return format!("goaway {}", code(4)), _ => {}
            }
        }
        "closed".into()
    }
}
const HI: &[u8] = &[0, 0, 0, 0, 4, 0x12, 2, b'h', b'i'];
#[test]
fn bad_calls_get_answers_of_the_protocol() {
    let (_b, s) = served();
    let mut r = Raw::new(&s);
    let mut id = 1;
    for (path, more, body, want) in [
        (FIND, &[][..], HI, "status 0"), ("/hs/rpc/shop.v1.Shop/Find", &[], HI, "status 0"), ("/base/hs/rpc/shop.v1.Shop/Find", &[], HI, "status 0"), (FIND, &[], b"\0\0\0\0\0", "status 0"),
        (FIND, &[], b"", "status 3"), (FIND, &[], b"\0\0\0\0\x05ab", "status 3"), (FIND, &[], b"\0\0\0\0\x01\x08", "status 3"), (FIND, &[], b"\x01\0\0\0\0", "status 12"), (FIND, &[], b"\0\0\0\0\0\0\0\0\0\0", "status 12"), (FIND, &[("grpc-timeout", "5x")], HI, "status 3"), (FIND, &[("grpc-timeout", "123456789m")], HI, "status 3"), (FIND, &[("grpc-timeout", "1n")], HI, "status 4"),
        (FIND, &[("authorization", "Basic eA==")], HI, "status 16"), ("/other.Service/Find", &[], HI, "status 12"), ("/hs/rpc/shop.v1.Shop/Watch", &[], HI, "status 0"), ("/hs/rpc/shop.v1.Shop/Watch", &[], b"", "status 3"), ("/hs/rpc/shop.v1.Shop/Load", &[], b"", "status 0"), ("/hs/rpc/shop.v1.Shop/Load", &[], b"\0\0\0\0\0\0\0\0\0\0", "status 0"), ("/hs/rpc/shop.v1.Shop/Load", &[], b"\0\0\0\0\0\0\0", "status 3"), ("/hs/rpc/shop.v1.Shop/Load", &[], b"\x01\0\0\0\0", "status 12"), ("/hs/rpc/shop.v1.Shop/Nope", &[], HI, "status 12"), ("/", &[], HI, "status 12"), ("/healthz", &[], HI, "status 12"),
        (FIND, &[("content-type", "application/json")], b"{}", "http 415"), (FIND, &[("content-type", "application/grpc-web")], HI, "http 415"), (FIND, &[(":method", "GET")], b"", "http 405"),
        (FIND, &[("content-length", "9")], HI, "status 0"), (FIND, &[("content-length", "8")], HI, "reset 1"), (FIND, &[("content-length", "10")], HI, "reset 1"), (FIND, &[("connection", "close")], HI, "reset 1"), (FIND, &[(":path", "x")], HI, "reset 1"), (FIND, &[("Big", "x")], HI, "reset 1"), (FIND, &[("transfer-encoding", "chunked")], HI, "reset 1"),
    ] {
        r.put(&fr(1, 4, id, &ask(path, more))).put(&fr(0, 1, id, body));
        assert_eq!(r.end(id), want, "{path} {more:?} {body:?}");
        id += 2;
    }
    // a body by pieces, with padding, and fields after it
    r.put(&fr(1, 0, id, &ask(FIND, &[])[..20])).put(&fr(9, 4, id, &ask(FIND, &[])[20..]));
    r.put(&fr(0, 8, id, &[&[3][..], &HI[..2], &[0; 3]].concat())).put(&fr(0, 0, id, &HI[2..])).put(&fr(1, 5, id, &block(&[("x", "y")])));
    assert_eq!(r.end(id), "status 0");
    // two at once do not wait for each other
    let t = Instant::now();
    let slow = [&[0, 0, 0, 0, 6, 0x12, 4][..], b"slow"].concat();
    for k in [2, 4] { r.put(&fr(1, 4, id + k, &ask(FIND, &[]))).put(&fr(0, 1, id + k, &slow)); }
    let mut left = vec![id + 2, id + 4];
    while !left.is_empty() { let f = r.next().unwrap(); if f.0 == 1 && f.1 & 1 != 0 { left.retain(|x| *x != f.2) } }
    assert!(t.elapsed() < Duration::from_millis(2200), "{:?}", t.elapsed());
    // HTTP/1.1 is not for gRPC
    let mut c = TcpStream::connect(s.address()).unwrap();
    c.write_all(format!("POST {FIND} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: {}\r\nContent-Type: application/grpc\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", basic(ADMIN)).replace(FIND, "/hs/rpc/x/y").as_bytes()).unwrap();
    let mut t = String::new();
    c.read_to_string(&mut t).unwrap();
    assert!(t.starts_with("HTTP/1.1 415") && t.ends_with("gRPC needs HTTP/2"), "{t}");
}
#[test]
fn floods_end_the_connection_and_nothing_else() {
    let (_b, s) = served();
    let call = |r: &mut Raw, id: u32| { r.put(&fr(1, 4, id, &ask(FIND, &[]))).put(&fr(0, 1, id, HI)); r.end(id) };
    let open = |id: u32| fr(1, 4, id, &ask(FIND, &[]));
    let many = |n: usize, f: &[u8]| f.repeat(n);
    let floods: Vec<(&str, Vec<u8>, &str)> = vec![
        // CVE-2023-44487
        ("rapid reset", (0..5000u32).flat_map(|k| [open(2 * k + 1), fr(3, 0, 2 * k + 1, &[0, 0, 0, 8])].concat()).collect(), "goaway 11"),
        ("streams that never end", (0..5000u32).flat_map(|k| open(2 * k + 1)).collect(), "goaway 11"),
        ("pings", many(5000, &fr(6, 0, 0, &[7; 8])), "goaway 11"), ("settings", many(5000, &fr(4, 0, 0, &[0, 4, 0, 0, 1, 0])), "goaway 11"), ("empty data", [open(1), many(5000, &fr(0, 0, 1, &[]))].concat(), "goaway 11"), ("priorities", many(5000, &fr(2, 0, 1, &[0; 5])), "goaway 11"), ("unknown", many(5000, &fr(99, 0, 1, &[])), "goaway 11"),
        // CVE-2024-27316 and its kin
        ("continuation", [fr(1, 0, 1, &[]), many(5000, &fr(9, 0, 1, &[]))].concat(), "goaway 11"), ("long fields", [fr(1, 0, 1, &[]), many(50, &fr(9, 0, 1, &block(&[("x", &"y".repeat(9000))])))].concat(), "goaway 11"), ("a bomb", fr(1, 4, 1, &[&[0x40, 1, b'a', 0x7f, 0xa1, 0x1e][..], &[b'x'; 4000], &[0xbe; 9000]].concat()), "goaway 11"),
        ("a long frame", vec![0, 64, 1, 0, 0, 0, 0, 0, 1], "goaway 6"), ("a broken block", fr(1, 4, 1, &[0xff; 12]), "goaway 9"), ("a frame between fields", [fr(1, 0, 1, &[]), fr(6, 0, 0, &[0; 8])].concat(), "goaway 1"), ("an even stream", open(2), "goaway 1"), ("a stream that is not open", fr(0, 0, 5, b"x"), "goaway 1"), ("a push", fr(5, 4, 1, &[0; 4]), "goaway 1"),
        ("a window over the most", fr(8, 0, 0, &[0x7f, 255, 255, 255]), "goaway 3"), ("a window of nothing", fr(8, 0, 0, &[0; 4]), "goaway 1"), ("a big window", fr(4, 0, 0, &[0, 4, 255, 255, 255, 255]), "goaway 3"), ("padding over the frame", [open(1), fr(0, 8, 1, &[9, 1])].concat(), "goaway 1"), ("a window of a stream", [open(1), fr(8, 0, 1, &[0x7f, 255, 255, 255])].concat(), "reset 3"),
    ];
    // the first check of a password is long, above all in a build for tests: two hundred of them at once are not what is looked at here
    assert_eq!(call(&mut Raw::new(&s), 1), "status 0");
    for (what, bytes, want) in floods {
        let mut r = Raw::new(&s);
        let mut c = r.c.try_clone().unwrap();
        let t = std::thread::spawn(move || { let _ = c.write_all(&bytes); });
        let mut got = r.end(1);
        while got.starts_with("status") || want.starts_with("goaway") && got.starts_with("reset") { got = r.end(1) }
        // the last word may be lost with a connection that is closed under a flood
        assert!(got == want || got == "closed" && want == "goaway 11", "{what}: {got}, not {want}");
        t.join().unwrap();
        // calls that were thrown away leave the queue in a moment
        let till = Instant::now() + Duration::from_secs(5);
        while call(&mut Raw::new(&s), 1) != "status 0" { assert!(Instant::now() < till, "after {what}"); std::thread::sleep(Duration::from_millis(50)) }
    }
    // more than the window at once
    let mut r = Raw::new(&s);
    r.put(&open(1));
    for _ in 0..40 { r.put(&fr(0, 0, 3, &[])); }
    assert_eq!(r.end(1), "goaway 1");
    // who begins a frame and falls silent is not waited for
    for bytes in [&[0, 0, 9][..], &fr(1, 0, 1, &[])] {
        let t = Instant::now();
        assert_eq!(Raw::new(&s).put(bytes).end(1), "goaway 11");
        assert!(t.elapsed() < Duration::from_secs(5));
    }
    // who promises a body and does not send it
    let mut r = Raw::new(&s);
    assert_eq!(r.put(&open(1)).end(1), "status 2");
    // who does not take the answer holds only himself: the window of a stream is nothing
    let mut r = Raw::new(&s);
    r.put(&fr(4, 0, 0, &[0, 4, 0, 0, 0, 0])).put(&fr(1, 4, 1, &ask(FIND, &[]))).put(&fr(0, 1, 1, HI));
    assert_eq!(call(&mut Raw::new(&s), 1), "status 0");
    r.put(&fr(8, 0, 1, &[0, 0, 1, 0]));
    assert_eq!(r.end(1), "status 0");
    // an idle connection is let go, with a word
    let t = Instant::now();
    let mut r = Raw::new(&s);
    while let Some(f) = r.next() { if f.0 == 7 { assert_eq!(f.3[4..], [0; 4]) } }
    assert!(t.elapsed() < Duration::from_secs(5));
}

/// A server that answers each connection with its bytes, as soon as the first request has come. Empty: silence.
fn stub(answers: Vec<Vec<u8>>, tls: Option<std::sync::Arc<rustls::ServerConfig>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap().port();
    std::thread::spawn(move || for a in answers {
        let (c, _) = l.accept().unwrap();
        let mut c: Box<dyn wire::Both> = match &tls { Some(t) => Box::new(rustls::StreamOwned::new(rustls::ServerConnection::new(t.clone()).unwrap(), c)), None => Box::new(c) };
        let mut b = [0; 4096];
        if !matches!(c.read(&mut b), Ok(n) if n > 0) { continue }
        if a.is_empty() { std::thread::sleep(Duration::from_secs(2)) }
        let _ = c.write_all(&a).and_then(|_| c.flush());
        // until the client goes
        while matches!(c.read(&mut b), Ok(n) if n > 0) {}
    });
    at
}
fn said(head: &[(&str, &str)], body: &[u8], tail: &[(&str, &str)]) -> Vec<u8> {
    let end = u8::from(tail.is_empty());
    [fr(4, 0, 0, &[]), fr(1, 4 | if body.is_empty() { end } else { 0 }, 1, &block(head)), if body.is_empty() { vec![] } else { fr(0, end, 1, body) }, if end == 1 { vec![] } else { fr(1, 5, 1, &block(tail)) }].concat()
}
const OK: (&str, &str) = (":status", "200");
const GRPC: (&str, &str) = ("content-type", "application/grpc");
#[test]
fn a_client_believes_no_server() {
    std::env::set_var("SSL_CERT_FILE", pem("ca.pem"));
    let b = base();
    let i = b.open("Администратор");
    let go = |answers: Vec<Vec<u8>>| wire::run(&i, &format!("{}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 0.5); Р = \"взято\"; {CODE}", client(&format!("http://127.0.0.1:{}", stub(answers, None)), ""))).unwrap();
    let good = said(&[OK, GRPC], b"\0\0\0\0\x02\x08\x05", &[("grpc-status", "0")]);
    for (answer, want) in [
        (good.clone(), "взято"), (said(&[OK, GRPC, ("grpc-status", "7"), ("grpc-message", "%D0%9D%D0%B5%D1%82 5%")], b"", &[]), "permission_denied|gRPC, shop.v1.Shop/Find: permission_denied: Нет 5%"), (said(&[OK, GRPC], b"", &[("grpc-status", "8")]), "resource_exhausted|"), (said(&[OK, GRPC], b"", &[("grpc-status", "99")]), "unknown|"),
        (said(&[OK, GRPC], b"", &[("grpc-status", "0")]), "internal|"), (said(&[OK, GRPC], b"\0\0\0\0\x09ab", &[("grpc-status", "0")]), "internal|"), (said(&[OK, GRPC], b"\0\0\0\0\x02\x12\x7f", &[("grpc-status", "0")]), "internal|"), (said(&[OK, GRPC], b"\x01\0\0\0\0", &[("grpc-status", "0")]), "unimplemented|"), (said(&[OK, GRPC], b"\0\0\0\0\0", &[]), "unknown|"),
        (said(&[OK, ("content-type", "text/html")], b"<html>", &[]), "unknown|"), (said(&[(":status", "502")], b"x", &[]), "unavailable|"), (said(&[(":status", "302"), ("location", "http://example.ru/")], b"", &[]), "unknown|"), (said(&[("x", "y")], b"", &[]), "unavailable|"),
        (b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n".to_vec(), "unavailable|gRPC, shop.v1.Shop/Find: unavailable: 127.0.0.1: сервер не говорит HTTP/2"), (vec![], "deadline_exceeded|"), ([fr(4, 0, 0, &[]), fr(3, 0, 1, &[0, 0, 0, 8])].concat(), "canceled|"), ([fr(4, 0, 0, &[]), fr(3, 0, 1, &[0, 0, 0, 2])].concat(), "internal|"),
        ([fr(4, 0, 0, &[]), fr(1, 0, 1, &[]), fr(9, 0, 1, &[]).repeat(200)].concat(), "unavailable|"), ([fr(4, 0, 0, &[]), fr(1, 4, 1, &[0xff; 20])].concat(), "unavailable|"), ([fr(4, 0, 0, &[]), fr(1, 4, 1, &block(&[(":status", "100")])).repeat(100)].concat(), "unavailable|"), ([fr(4, 0, 0, &[]), fr(0, 0, 1, b"x")].concat(), "unavailable|"), ([fr(4, 0, 0, &[]), fr(6, 0, 0, &[0; 8]).repeat(9000)].concat(), ""),
    ] { let r = go(vec![answer]); assert!(r.starts_with(want), "{want}\n{r}") }
    // what the server has not begun is asked once more, and only once
    let refused = [fr(4, 0, 0, &[]), fr(3, 0, 1, &[0, 0, 0, 7])].concat();
    let away = [fr(4, 0, 0, &[]), fr(7, 0, 0, &[0; 8])].concat();
    assert_eq!(go(vec![refused.clone(), good.clone()]), "взято");
    assert_eq!(go(vec![away.clone(), good.clone()]), "взято");
    assert!(go(vec![refused, away, good.clone()]).starts_with("unavailable|"));
    // under TLS both agree upon HTTP/2 first
    let tls = |names: &[&[u8]]| { let mut c = (*wire::tls("server.pem", false)).clone(); c.alpn_protocols = names.iter().map(|n| n.to_vec()).collect(); std::sync::Arc::new(c) };
    let ask = |port: u16| wire::run(&i, &format!("{}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 5); Р = \"взято\"; {CODE}", client(&format!("https://localhost:{port}"), ""))).unwrap();
    assert_eq!(ask(stub(vec![good.clone()], Some(tls(&[b"http/1.1", b"h2"])))), "взято");
    let r = ask(stub(vec![good.clone()], Some(tls(&[]))));
    assert!(r.contains("сервер не говорит HTTP/2"), "{r}");
    assert!(ask(stub(vec![good], Some(tls(&[b"http/1.1"])))).starts_with("unavailable|"));
    fails(&i, &format!("{}К = Новый КлиентConnect(\"http://example.ru\", П);", pack()), "без шифрования");
}
/// Messages reach the handler as they come, and it may end a stream that has no end.
#[test]
fn a_handler_takes_a_live_stream() {
    let (b, s) = served();
    let i = b.open("Администратор");
    let take = "Куда = Новый Массив; О = Новый ОписаниеОповещения(\"Взять\", Тест, Куда); ";
    let to = client(&format!("http://{}", s.address()), "");
    for p in ["grpc", "connect"] { is(&i, &format!("{to}{take}К.Протокол = \"{p}\"; К.Адрес; Х = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id\", 5), 30, О); Р = \"\" + (Х = Неопределено) + Куда.Количество() + Куда[4];").replace("К.Адрес; ", if p == "connect" { "К = Новый КлиентConnect(К.Адрес + \"/hs/rpc\", П); К.Заголовки[\"Authorization\"] = \"@\"; " } else { "" }).replace('@', &basic(ADMIN)), "Да55"); }
    // more than a window of messages, and an error after some of them
    is(&i, &format!("{to}{take}К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id\", 6), 30, О); Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id\", 20000), 20, О); {CODE} Р = Р + Куда.Количество() + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", 1)).id;"), "|Хватит131");
    let msg = |n: u8| fr(0, 0, 1, &[0, 0, 0, 0, 2, 8, n]);
    let live = |more: Vec<u8>| {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0; 4096];
            let _ = c.read(&mut b);
            c.write_all(&[fr(4, 0, 0, &[]), fr(1, 4, 1, &block(&[OK, GRPC])), msg(1)].concat()).unwrap();
            std::thread::sleep(Duration::from_millis(200));
            // half of a message now, the rest later
            let two = fr(0, 0, 1, &[&[0, 0, 0, 0, 2, 8, 2][..], &[0, 0, 0]].concat());
            c.write_all(&two).unwrap();
            std::thread::sleep(Duration::from_millis(200));
            c.write_all(&[fr(0, 0, 1, &[0, 2, 8, 3]), more].concat()).unwrap();
            let mut rest: Vec<u8> = vec![];
            while let Ok(n) = c.read(&mut b) { if n == 0 { break } rest.extend(&b[..n]) }
            // he has said that he wants no more
            rest.windows(13).any(|w| w == fr(3, 0, 1, &[0, 0, 0, 8]))
        });
        (at, t)
    };
    for (more, wait, want, stopped) in [
        (msg(7), 20, "|Хватит41", true), (fr(1, 5, 1, &block(&[("grpc-status", "5"), ("grpc-message", "no")])), 20, "not_found|gRPC, shop.v1.Shop/Watch: not_found: no31", false),
        (vec![], 1, "deadline_exceeded|gRPC, shop.v1.Shop/Watch: deadline_exceeded: время ожидания истекло31", true), (fr(3, 0, 1, &[0, 0, 0, 7]), 20, "unavailable|gRPC, shop.v1.Shop/Watch: unavailable: сервер прервал вызов: код HTTP/2 731", false),
    ] {
        let (at, t) = live(more);
        let begun = Instant::now();
        is(&i, &format!("{}{take}Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура, {wait}, О); {CODE} К = Неопределено; Р = Р + Куда.Количество() + Куда[0];", client(&format!("http://127.0.0.1:{at}"), "")), want);
        assert!(begun.elapsed() < Duration::from_secs(5), "{want}");
        assert_eq!(t.join().unwrap(), stopped, "{want}");
    }
}
/// `cargo test --release --test grpc -- --ignored --nocapture speed`
#[test]
#[ignore]
fn speed_of_calls() {
    let (b, s) = served();
    let i = b.open("Администратор");
    let to = client(&format!("http://{}/hs/rpc", s.address()), "");
    for _ in 0..3 { for p in ["connect", "grpc"] {
        println!("{p}: {}", wire::run(&i, &format!("{to}К.Протокол = \"{p}\"; К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); Т0 = ТекущаяУниверсальнаяДатаВМиллисекундах(); Для Н = 1 По 2000 Цикл К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)); КонецЦикла; Т1 = ТекущаяУниверсальнаяДатаВМиллисекундах(); Для Н = 1 По 20 Цикл К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5000000, \"big\")); КонецЦикла; Р = \"2000 вызовов, мс: \" + (Т1 - Т0) + \"; 20 ответов по 5 МБ, мс: \" + (ТекущаяУниверсальнаяДатаВМиллисекундах() - Т1);")).unwrap());
    } }
}
/// Our client and server against `@grpc/grpc-js`, see `tests/connect_js/grpc.mjs`.
#[test]
#[ignore]
fn the_reference_library_understands_us() {
    use std::io::BufRead;
    std::env::set_var("SSL_CERT_FILE", pem("ca.pem"));
    let dir = std::env::var("REGISTR_GRPC_JS").expect("REGISTR_GRPC_JS");
    let (b, s) = served();
    std::fs::write(b.dir.join("shop.proto"), format!("syntax = \"proto3\";\n{PROTO}\n")).unwrap();
    let node = |more: &[&str]| { let mut c = std::process::Command::new("node"); c.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/connect_js/grpc.mjs")).arg(&dir).arg(b.dir.join("shop.proto")).args(more).stderr(std::process::Stdio::inherit()); c };
    let o = node(&["ask", &s.address().to_string(), &basic(ADMIN)]).output().unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), "9007199254740993 Кольцо «Ş» 2\n5 NOT_FOUND Товара «5» нет: 5%\n12 UNIMPLEMENTED Не сделано\n2 UNKNOWN Internal server error. See the event journal\n4 DEADLINE_EXCEEDED\n16 UNAUTHENTICATED Name and password are required\n8 RESOURCE_EXHAUSTED Request body is too large\n3000009\n1ш 2ш 3ш|6 3|2 4 6\n60 из 60\n");
    let mut other = node(&["serve", &pem("server.pem")]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut ports = String::new();
    std::io::BufReader::new(other.stdout.take().unwrap()).read_line(&mut ports).unwrap();
    let i = b.open("Администратор");
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| for (at, port) in ["http://127.0.0.1", "https://localhost"].iter().zip(ports.split_whitespace()) {
        let to = client(&format!("{at}:{port}"), "");
        is(&i, &format!("{to}Х = К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 9007199254740993, \"Ş\")); Р = Формат(Х.id, \"ЧГ=\") + Х.name + Х.tags[1];"), "9007199254740993«Ş»b");
        is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5, \"no\")); {CODE}"), "not_found|gRPC, shop.v1.Shop/Find: not_found: нет 5%");
        is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Other\", Новый Структура); {CODE} Р = Лев(Р, 13);"), "unimplemented");
        is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"slow\"), 0.3); {CODE} Р = Лев(Р, 17);"), "deadline_exceeded");
        is(&i, &format!("{to}М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 3000, \"ш\")); З = Новый Массив; Для Каждого Х Из М Цикл З.Добавить(Новый Структура(\"id\", Х.id)); КонецЦикла; Р = М.Количество() + К.Вызвать(\"shop.v1.Shop/Load\", З).id + К.Вызвать(\"shop.v1.Shop/Talk\", З)[2999].id; Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 2, \"no\")); Исключение Р = Формат(Р, \"ЧГ=\") + ИнформацияОбОшибке().Код; КонецПопытки;"), "4510500not_found");
        is(&i, &format!("{to}Р = 0; Для Н = 1 По 300 Цикл Р = Р + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)).id; КонецЦикла; Р = Р + СтрДлина(К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", СтрСоединить(Новый Массив(3000001), \"x\"))).name);"), "3045152");
    }));
    let _ = other.kill(); let _ = other.wait();
    if let Err(x) = r { std::panic::resume_unwind(x) }
}

#[test]
fn calls_go_under_tls() {
    // the centre of the tests is what this computer trusts
    std::env::set_var("SSL_CERT_FILE", wire::pem("ca.pem"));
    let (b, plain) = served();
    drop(plain);
    let seal = registr::seal::Seal::read(&wire::pem("server.pem"), "").unwrap();
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { workers: 2, seal: Some(std::sync::Arc::new(seal)), ..Default::default() }).unwrap();
    let to = client(&format!("https://localhost:{}", s.address().port()), "");
    let i = b.open("Администратор");
    is(&i, &format!("{to}Р = 0; Для Н = 1 По 20 Цикл Р = Р + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)).id; КонецЦикла;"), "210");
    // answers of several threads, of many records, over one connection
    is(&i, &format!("{to}Р = СтрДлина(К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 3000000, \"big\")).name) > 3000000;"), "Да");
    is(&i, &format!("{to}Р = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 1000, \"а\")).Количество();"), "1000");
}
