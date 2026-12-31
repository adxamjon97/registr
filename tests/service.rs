//! `registr http`: HTTP services of a configuration, asked over real connections: addresses, users, rights, faults, many at once and bad clients.
mod wire;
use andoza::bsl_text;
use registr::service::{Limits, Server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use wire::{base, Base};

const XML: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><HTTPService><Properties><Name>Обмен</Name><RootURL>api</RootURL><ReuseSessions>DontUse</ReuseSessions></Properties><ChildObjects>
<URLTemplate><Properties><Name>Товар</Name><Template>/items/{id}</Template></Properties><ChildObjects>
<Method><Properties><Name>Взять</Name><HTTPMethod>GET</HTTPMethod><Handler>Взять</Handler></Properties></Method>
<Method><Properties><Name>Положить</Name><HTTPMethod>POST</HTTPMethod><Handler>Положить</Handler></Properties></Method></ChildObjects></URLTemplate>
<URLTemplate><Properties><Name>Разное</Name><Template>/do/*</Template></Properties><ChildObjects>
<Method><Properties><Name>Любой</Name><HTTPMethod>ANY</HTTPMethod><Handler>Любой</Handler></Properties></Method></ChildObjects></URLTemplate>
</ChildObjects></HTTPService></MetaDataObject>"#;
const MODULE: &str = bsl_text! {
    |
    |Функция Взять(Запрос)
    |  Ответ = Новый HTTPСервисОтвет(200);
    |  Ответ.Заголовки["Content-Type"] = "text/plain; charset=utf-8";
    |  Ответ.УстановитьТелоИзСтроки(СтрШаблон("%1|%2|%3|%4|%5|%6", Запрос.HTTPМетод, Запрос.БазовыйURL, Запрос.ОтносительныйURL, Запрос.ПараметрыURL["id"], Запрос.ПараметрыЗапроса.Получить("q"), ИмяПользователя()));
    |  Возврат Ответ;
    |КонецФункции
    |Функция Положить(Запрос)
    |  Ответ = Новый HTTPServiceResponse(201, "Made");
    |  Ответ.SetBodyFromBinaryData(Запрос.ПолучитьТелоКакДвоичныеДанные());
    |  Ответ.Headers.Insert("X-Type", Запрос.Заголовки["Content-Type"]);
    |  Возврат Ответ;
    |КонецФункции
    |Функция Любой(Запрос)
    |  Ответ = Новый HTTPСервисОтвет(200);
    |  Что = Запрос.ПараметрыURL["*"];
    |  Если Что = "fault" Тогда
    |    ВызватьИсключение "Тайна модуля";
    |  ИначеЕсли Что = "nothing" Тогда
    |    Возврат Неопределено;
    |  ИначеЕсли Что = "split" Тогда
    |    Ответ.Заголовки.Вставить("X-A", "1" + Символы.ВК + Символы.ПС + "X-B: 2");
    |  ИначеЕсли Что = "from" Тогда
    |    Кто = Запрос.Заголовки.Получить("X-Forwarded-For");
    |    Если Кто <> Неопределено Тогда Ответ.УстановитьТелоИзСтроки(Кто, "UTF-8", ИспользованиеByteOrderMark.НеИспользовать); КонецЕсли;
    |  ИначеЕсли Что = "second" Тогда
    |    Начало = ТекущаяУниверсальнаяДатаВМиллисекундах();
    |    Пока ТекущаяУниверсальнаяДатаВМиллисекундах() - Начало < 1500 Цикл КонецЦикла;
    |    Ответ.УстановитьТелоИзСтроки("готово", "UTF-8", ИспользованиеByteOrderMark.НеИспользовать);
    |  ИначеЕсли Что = "long" Тогда
    |    Пока Истина Цикл КонецЦикла;
    |  ИначеЕсли Что = "file" Тогда
    |    Имя = ПолучитьИмяВременногоФайла("txt");
    |    Текст = Новый ТекстовыйДокумент;
    |    Текст.УстановитьТекст("из файла");
    |    Текст.Записать(Имя, "UTF-8");
    |    Ответ.УстановитьИмяФайлаТела(Имя);
    |  ИначеЕсли Что = "leave" Тогда
    |    УстановитьПривилегированныйРежим(Истина);
    |    НачатьТранзакцию();
    |    Товар = Справочники.Товары.СоздатьЭлемент();
    |    Товар.Наименование = "Брошенный";
    |    Товар.Записать();
    |  ИначеЕсли Что = "state" Тогда
    |    УстановитьПривилегированныйРежим(Истина);
    |    Запрос = Новый Запрос("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = ""Брошенный""");
    |    Н = Запрос.Выполнить().Выгрузить()[0].Р;
    |    УстановитьПривилегированныйРежим(Ложь);
    |    Ответ.УстановитьТелоИзСтроки("" + ПривилегированныйРежим() + ТранзакцияАктивна() + Н, "UTF-8", ИспользованиеByteOrderMark.НеИспользовать);
    |  ИначеЕсли Что = "free" Тогда
    |    Ответ.УстановитьТелоИзСтроки("" + ПривилегированныйРежим() + ТранзакцияАктивна());
    |  ИначеЕсли Что = "write" Тогда
    |    НачатьТранзакцию();
    |    Товар = Справочники.Товары.СоздатьЭлемент();
    |    Товар.Наименование = "Записанный";
    |    Товар.Записать();
    |    ЗафиксироватьТранзакцию();
    |  Иначе
    |    Ответ.УстановитьТелоИзСтроки(Запрос.HTTPМетод);
    |  КонецЕсли;
    |  Возврат Ответ;
    |КонецФункции
    |
};
const ADMIN: &str = "Администратор:Пароль1";
fn prepared() -> Base {
    let b = base();
    let d = b.dir.join("HTTPServices");
    std::fs::create_dir_all(d.join("Обмен/Ext")).unwrap();
    std::fs::write(d.join("Обмен.xml"), XML).unwrap();
    std::fs::write(d.join("Обмен/Ext/Module.bsl"), MODULE).unwrap();
    registr::interp::Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    b
}
fn start(b: &Base, l: Limits) -> Server { Server::start(&b.open("Администратор"), "127.0.0.1:0", l).unwrap() }
fn small() -> Limits { Limits { workers: 2, head: Duration::from_secs(1), request: Duration::from_secs(3), work: Duration::from_secs(20), body: 100_000, ..Default::default() } }
struct Answer { code: u16, head: String, body: String }
fn send(s: &Server, raw: &[u8]) -> Answer {
    let mut c = TcpStream::connect(s.address()).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
    let _ = c.write_all(raw);
    let mut b = vec![];
    let _ = c.read_to_end(&mut b);
    read(&b)
}
fn read(b: &[u8]) -> Answer { let t = String::from_utf8_lossy(b); let (head, body) = t.split_once("\r\n\r\n").unwrap_or((&t, "")); Answer { code: head.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), head: head.into(), body: body.into() } }
fn ask(s: &Server, who: &str, line: &str, body: &[u8]) -> Answer {
    let who = if who.is_empty() { String::new() } else { format!("Authorization: Basic {}\r\n", registr::picture::base64(who.as_bytes())) };
    send(s, &[format!("{line} HTTP/1.1\r\nHost: {}\r\n{who}content-type: text/x-own\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", s.address(), body.len()).as_bytes(), body].concat())
}
fn journal(b: &Base) -> String {
    let i = b.open("Администратор");
    // the journal is written by a thread of its own
    std::thread::sleep(Duration::from_millis(300));
    i.events(&Default::default(), None, 1000).unwrap().iter().map(|e| format!("{}|{}|{}|{}|{}\n", e.event, e.user_name, e.app, e.data_text, e.comment)).collect()
}

#[test]
fn a_service_answers() {
    let b = prepared();
    let s = start(&b, small());
    let a = ask(&s, ADMIN, "GET /hs/api/items/%D1%8F%2F5?q=%D0%B0+b&x", b"");
    assert_eq!((a.code, &*a.body), (200, &*format!("GET|http://{}/hs/api|/items/я/5|я/5|а b|Администратор", s.address())), "{}", a.head);
    assert!(a.head.contains("Content-Type: text/plain; charset=utf-8") && a.head.contains("\r\nDate: "));
    let a = ask(&s, ADMIN, "GET /base/hs/API/Items/5/", b"");
    assert!(a.code == 200 && a.body.starts_with(&format!("GET|http://{}/base/hs/API|/Items/5|5|", s.address())), "{}", a.body);
    let a = ask(&s, ADMIN, "POST /hs/api/items/5", "тело".as_bytes());
    assert!(a.code == 201 && a.head.starts_with("HTTP/1.1 201 Made\r\n") && a.head.contains("X-Type: text/x-own") && a.body == "тело", "{} {}", a.head, a.body);
    let a = ask(&s, ADMIN, "PUT /hs/api/items/5", b"");
    assert!(a.code == 405 && a.head.contains("Allow: GET, POST"), "{}", a.head);
    assert_eq!(ask(&s, ADMIN, "REPORT /hs/api/do/x", b"").body, "REPORT");
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/file", b"").body.trim_start_matches('\u{feff}').trim(), "из файла");
    for t in ["/", "/hs/other/x", "/hs/api/none", "/hs/api/items/1/2"] { assert_eq!(ask(&s, ADMIN, &format!("GET {t}"), b"").code, 404, "{t}") }
    // HEAD tells the length and sends nothing
    let a = ask(&s, ADMIN, "HEAD /hs/api/do/x", b"");
    assert!(a.head.contains("Content-Length: 4") && a.body.is_empty(), "{} {}", a.head, a.body);
    // many requests in one connection, one of them in pieces
    let who = registr::picture::base64(ADMIN.as_bytes());
    let one = format!("POST /hs/api/items/5 HTTP/1.1\r\nHost: localhost\r\nAuthorization: Basic {who}\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n");
    let two = format!("GET /hs/api/do/x HTTP/1.1\r\nHost: localhost\r\nAuthorization: Basic {who}\r\nConnection: close\r\n\r\n");
    let a = send(&s, (one + &two).as_bytes());
    assert!(a.head.starts_with("HTTP/1.1 100 Continue") && a.body.contains("\r\n\r\nabcdeHTTP/1.1 200 OK") && a.body.ends_with("\r\n\r\nGET"), "{}", a.body);
}
#[test]
fn who_asks_and_what_he_may() {
    let b = prepared();
    let s = start(&b, small());
    let a = ask(&s, "", "GET /hs/api/items/5", b"");
    assert!(a.code == 401 && a.head.contains("WWW-Authenticate: Basic realm="), "{}", a.head);
    // a stranger does not learn what addresses there are
    assert_eq!(ask(&s, "", "GET /hs/none", b"").code, 401);
    // no role says that a storekeeper may use the service; then his role says it of one method
    let a = ask(&s, "Кладовщик:", "GET /hs/api/items/5", b"");
    assert_eq!((a.code, &*a.body), (403, "Access denied"));
    drop(s);
    let f = b.dir.join("Roles/Кладовщик/Ext/Rights.xml");
    let t = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, t.replace("</Rights>", "<object><name>HTTPService.Обмен.URLTemplate.Товар.Method.Взять</name><right><name>Use</name><value>true</value></right></object><object><name>HTTPService.Обмен.URLTemplate.Разное.Method.Любой</name><right><name>Use</name><value>true</value></right></object></Rights>")).unwrap();
    let s = start(&b, Limits { workers: 1, ..small() });
    let a = ask(&s, "Кладовщик:", "GET /hs/api/items/5", b"");
    assert!(a.code == 200 && a.body.ends_with("|Кладовщик"), "{} {}", a.code, a.body);
    assert_eq!(ask(&s, "Кладовщик:", "POST /hs/api/items/5", b"x").code, 403);
    // rights inside are his own, and nothing of one request stays for the next, though the session is one
    let a = ask(&s, "Кладовщик:", "GET /hs/api/do/write", b"");
    assert_eq!((a.code, a.body.contains("прав")), (500, false));
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/write", b"").code, 200);
    assert_eq!(ask(&s, "Кладовщик:", "GET /hs/api/do/write", b"").code, 500);
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/leave", b"").code, 200);
    assert_eq!(ask(&s, "Кладовщик:", "GET /hs/api/do/free", b"").body, "НетНет");
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/state", b"").body, "НетНет0");
    // wrong passwords, then a pause; the right one that is known already goes on
    let mut codes = vec![];
    for n in 0..12 { codes.push(ask(&s, &format!("Менеджер:подбор{n}"), "GET /hs/api/items/5", b"").code); if codes[n] == 429 { break } }
    assert!(codes[0] == 401 && codes.last() == Some(&429), "{codes:?}");
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/items/5", b"").code, 200);
    drop(s);
    let j = journal(&b);
    assert!(j.contains("AuthenticationError") && j.contains("AccessDenied|Кладовщик|HTTPServiceConnection") && !j.contains("подбор") && !j.contains("Пароль1"), "{j}");
}
#[test]
fn a_new_password_ends_the_old_one() {
    let b = prepared();
    let s = start(&b, small());
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/x", b"").code, 200);
    let i = b.open("Администратор");
    let u = i.users().unwrap().into_iter().find(|u| u.name == "Администратор").unwrap();
    i.save_user(Some(u.id), &u.name, &u.full, Some("Другой2"), &u.roles, true, true).unwrap();
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/x", b"").code, 401);
    assert_eq!(ask(&s, "Администратор:Другой2", "GET /hs/api/do/x", b"").code, 200);
}
#[test]
fn faults_stay_inside() {
    let b = prepared();
    let s = start(&b, Limits { work: Duration::from_secs(5), ..small() });
    for t in ["fault", "nothing", "split"] {
        let a = ask(&s, ADMIN, &format!("GET /hs/api/do/{t}"), b"");
        assert!(a.code == 500 && !a.body.contains("Тайна") && !a.body.contains("Обмен") && !a.head.contains("X-B"), "{t}: {} {}", a.head, a.body);
    }
    // a module that never ends is stopped, and the server works on
    let t = Instant::now();
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/long", b"").code, 504);
    assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/long", b"").code, 504);
    assert!(t.elapsed().as_secs() < 20);
    for _ in 0..4 { assert_eq!(ask(&s, ADMIN, "GET /hs/api/do/x", b"").code, 200) }
    drop(s);
    let j = journal(&b);
    assert!(j.contains("Тайна модуля") && j.contains("HTTPСервис.Обмен") && j.contains("не вернул HTTPСервисОтвет"), "{j}");
}
#[test]
fn many_at_once() {
    let b = prepared();
    let s = start(&b, Limits { workers: 4, ..small() });
    let t = Instant::now();
    std::thread::scope(|x| for _ in 0..8 { x.spawn(|| for n in 0..25 { let a = ask(&s, ADMIN, &format!("GET /hs/api/items/{n}"), b""); assert!(a.code == 200 && a.body.contains(&format!("|{n}|")), "{} {}", a.head, a.body); }); });
    println!("200 запросов: {:?}", t.elapsed());
    std::thread::scope(|x| for _ in 0..4 { x.spawn(|| for _ in 0..5 { assert_eq!(ask(&s, ADMIN, "POST /hs/api/do/write", b"").code, 200) }); });
    let i = b.open("Администратор");
    assert_eq!(wire::run(&i, "З = Новый Запрос(\"ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"\"Записанный\"\"\"); Р = З.Выполнить().Выгрузить()[0].К;").unwrap(), "20");
}
#[test]
fn bad_clients_do_not_hang_it() {
    let b = prepared();
    let s = start(&b, Limits { connections: 20, ..small() });
    let who = registr::picture::base64(ADMIN.as_bytes());
    let code = |t: &str| send(&s, t.replace("ME", &format!("Host: localhost\r\nAuthorization: Basic {who}")).as_bytes()).code;
    for t in ["x\r\n\r\n", "GET / HTTP/1.1\r\n\r\n", "GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", "GET /hs/api/do/x HTTP/1.1\r\nME\r\nContent-Length: 3\r\nTransfer-Encoding: chunked\r\n\r\n", "GET /hs/api/do/x HTTP/1.1\r\nME\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab", "G@T / HTTP/1.1\r\nHost: a\r\n\r\n", "POST /hs/api/do/x HTTP/1.1\r\nME\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n"] { assert_eq!(code(t), 400, "{t:?}") }
    assert_eq!(code("GET / HTTP/3.0\r\nHost: a\r\n\r\n"), 505);
    assert_eq!(code("POST /hs/api/do/x HTTP/1.1\r\nME\r\nContent-Length: 200000\r\n\r\n"), 413);
    assert_eq!(code(&format!("POST /hs/api/do/x HTTP/1.1\r\nME\r\nTransfer-Encoding: chunked\r\n\r\n30000\r\n{}\r\n0\r\n\r\n", "x".repeat(0x30000))), 413);
    assert_eq!(code(&format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "x".repeat(70_000))), 400);
    // a body that never comes, and a head that comes a letter at a time
    let t = Instant::now();
    assert_eq!(code("POST /hs/api/do/x HTTP/1.1\r\nME\r\nContent-Length: 10\r\n\r\nabc"), 408);
    let mut slow = TcpStream::connect(s.address()).unwrap();
    slow.set_read_timeout(Some(Duration::from_secs(5))).unwrap(); // macOS refuses this for a connection that is closed already
    for b in b"GET / HTTP/1.1\r\nHost: a" { let _ = slow.write_all(&[*b]); std::thread::sleep(Duration::from_millis(100)); }
    assert!(!matches!(slow.read(&mut [0; 10]), Ok(n) if n > 0));
    assert!(t.elapsed().as_secs() < 9, "{:?}", t.elapsed());
    // silent ones take all the places; those who come after hear it at once, and later there is room again
    let idle: Vec<_> = (0..20).map(|_| TcpStream::connect(s.address()).unwrap()).collect();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(code("GET /hs/api/do/x HTTP/1.1\r\nME\r\nConnection: close\r\n\r\n"), 503);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(code("GET /hs/api/do/x HTTP/1.1\r\nME\r\nConnection: close\r\n\r\n"), 200);
    drop(idle);
    let t = Instant::now();
    drop(s);
    assert!(t.elapsed().as_secs() < 3);
}
#[test]
fn behind_a_proxy() {
    let b = prepared();
    let go = |s: &Server, line: &str, more: &str| send(s, format!("GET {line} HTTP/1.1\r\nHost: shop.example.ru\r\nConnection: close\r\n{more}Authorization: Basic {}\r\n\r\n", registr::picture::base64(ADMIN.as_bytes())).as_bytes()).body;
    let said = "X-Forwarded-Proto: https\r\nX-Forwarded-For: 192.0.2.7\r\n";
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { proxies: registr::host::Nets::read("10.0.0.0/8, 127.0.0.1").unwrap(), ..small() }).unwrap();
    assert!(go(&s, "/hs/api/items/5", said).starts_with("GET|https://shop.example.ru/hs/api|") && go(&s, "/hs/api/items/5", "").starts_with("GET|http://shop"));
    assert_eq!(go(&s, "/hs/api/do/from", said), "192.0.2.7");
    drop(s);
    // a stranger's word is worth nothing, and modules do not hear it
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { proxies: registr::host::Nets::read("10.0.0.0/8").unwrap(), ..small() }).unwrap();
    assert!(go(&s, "/hs/api/items/5", said).starts_with("GET|http://shop"));
    assert_eq!(go(&s, "/hs/api/do/from", said), "");
}
#[test]
fn it_tells_that_it_is_well() {
    let b = prepared();
    let s = start(&b, small());
    let a = send(&s, b"GET /healthz HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
    assert_eq!((a.code, &*a.body), (200, "ok"));
    registr::host::health(&s.address().to_string()).unwrap();
    assert_eq!(ask(&s, "", "POST /healthz", b"").code, 401);
    let at = s.address().to_string();
    drop(s);
    assert!(registr::host::health(&at).is_err());
}
#[test]
fn it_goes_when_the_work_is_done() {
    let b = prepared();
    let s = start(&b, small());
    // a request that takes its time gets the answer, and nobody else gets in
    let at = s.address();
    let who = registr::picture::base64(ADMIN.as_bytes());
    let line = |p: &str| format!("GET /hs/api/do/{p} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Basic {who}\r\n\r\n");
    let go = |p: &str| { let l = line(p); std::thread::spawn(move || { let mut c = TcpStream::connect(at).unwrap(); c.write_all(l.as_bytes()).unwrap(); let mut b = vec![]; let _ = c.read_to_end(&mut b); read(&b) }) };
    let one = go("second");
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(s.finish(Duration::from_secs(20)), 0);
    let a = one.join().unwrap();
    assert!(a.code == 200 && a.head.contains("Connection: close") && a.body.ends_with("готово"), "{} {}", a.head, a.body);
    assert!(TcpStream::connect(at).is_err());
    // one that never ends is broken off, and its client hears so
    let s = start(&b, small());
    let at = s.address();
    let l = line("long");
    let two = std::thread::spawn(move || { let mut c = TcpStream::connect(at).unwrap(); c.write_all(l.as_bytes()).unwrap(); let mut b = vec![]; let _ = c.read_to_end(&mut b); read(&b) });
    std::thread::sleep(Duration::from_millis(600));
    let t = Instant::now();
    assert_eq!(s.finish(Duration::from_millis(300)), 1);
    assert_eq!(two.join().unwrap().code, 503);
    assert!(t.elapsed().as_secs() < 15, "{:?}", t.elapsed());
}
#[cfg(unix)]
#[test]
fn a_signal_stops_the_program() {
    use std::io::BufRead;
    let b = prepared();
    let word = b.dir.join("word");
    std::fs::write(&word, "Пароль1\n").unwrap();
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).args(["http", b.dir.to_str().unwrap(), &b.at, "127.0.0.1:0"]).env_remove("REGISTR_PASSWORD").env("REGISTR_USER", "Администратор").env("REGISTR_PASSWORD_FILE", &word).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut out = std::io::BufReader::new(p.stdout.take().unwrap()).lines();
    let at = out.next().unwrap().unwrap().split('/').nth(2).unwrap().to_string();
    registr::host::health(&at).unwrap();
    assert!(std::process::Command::new("kill").arg(p.id().to_string()).status().unwrap().success());
    assert_eq!(p.wait().unwrap().code(), Some(0));
    assert!(out.map_while(Result::ok).any(|l| l == "HTTP-сервисы остановлены"));
}
#[test]
fn a_base_without_users_is_for_this_computer() {
    let b = prepared();
    // another base in the same folder: nobody is in it
    if b.at.starts_with("postgres") { return }
    let i = registr::interp::Interp::open(&b.dir, &format!("{}.open", b.at)).unwrap();
    let s = Server::start(&i, "127.0.0.1:0", small()).unwrap();
    let go = |more: &str| send(&s, format!("GET /hs/api/do/x HTTP/1.1\r\nConnection: close\r\n{more}\r\n\r\n").as_bytes()).code;
    assert_eq!(go("Host: 127.0.0.1"), 200);
    assert_eq!(go("Host: evil.example.ru"), 403);
    assert_eq!(go("Host: localhost\r\nOrigin: http://evil.example.ru"), 403);
    // a proxy on this computer that forgot to say the name of the host lets nobody in either
    assert_eq!(go("Host: 127.0.0.1\r\nX-Forwarded-For: 192.0.2.7"), 403);
    assert_eq!(go("Host: evil.example.ru\r\nAuthorization: Basic eDp5"), 403);
    assert!(Server::start(&registr::interp::Interp::open(&b.dir, ":memory:").unwrap(), "127.0.0.1:0", small()).is_err_and(|x| x.contains(":memory:")));
}

/// One request over TLS, as a client that trusts our own centre does it.
fn ask_sealed(s: &Server, name: &str, line: &str, body: &[u8]) -> Result<Answer, String> {
    use rustls::pki_types::{pem::PemObject, CertificateDer};
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(wire::pem("ca.pem")).unwrap()).unwrap();
    #[allow(deprecated)]
    let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth();
    let state = rustls::ClientConnection::new(std::sync::Arc::new(config), name.to_string().try_into().unwrap()).unwrap();
    let to = TcpStream::connect(s.address()).unwrap();
    to.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut c = rustls::StreamOwned::new(state, to);
    let head = format!("{line} HTTP/1.1\r\nHost: {}\r\nAuthorization: Basic {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", s.address(), registr::picture::base64(ADMIN.as_bytes()), body.len());
    c.write_all(&[head.as_bytes(), body].concat()).map_err(|x| x.to_string())?;
    let mut all = vec![];
    // without a farewell of the server this is an error
    c.read_to_end(&mut all).map_err(|x| x.to_string())?;
    Ok(read(&all))
}
#[test]
fn https_needs_no_other_server() {
    let b = prepared();
    let seal = registr::seal::Seal::read(&wire::pem("server.pem"), "").unwrap();
    let s = start(&b, Limits { seal: Some(std::sync::Arc::new(seal)), ..small() });
    let a = ask_sealed(&s, "localhost", "GET /hs/api/items/5", b"").unwrap();
    assert_eq!(a.code, 200, "{}", a.head);
    assert!(a.body.starts_with(&format!("GET|https://{}/hs/api|/items/5|5|", s.address())), "a module knows that it is HTTPS: {}", a.body);
    let much = vec![b'x'; 90_000];
    assert_eq!(ask_sealed(&s, "localhost", "POST /hs/api/items/5", &much).unwrap().body.len(), much.len(), "many records in both directions");
    assert!(ask_sealed(&s, "example.ru", "GET /hs/api/items/5", b"").is_err(), "a certificate of another name");
    // a program of this computer may ask without TLS: a proxy, `registr health`
    assert_eq!(registr::host::health(&s.address().to_string()), Ok(()), "the check of health works as before");
    assert!(ask(&s, ADMIN, "GET /hs/api/items/5", b"").body.starts_with("GET|http://"), "and it is not taken for HTTPS");
    // one who says nothing or nonsense does not hold the others
    let _silent = TcpStream::connect(s.address()).unwrap();
    let _ = send(&s, &[0x16, 3, 1, 0, 5, 1, 2, 3, 4, 5]);
    assert_eq!(ask_sealed(&s, "localhost", "GET /hs/api/items/5", b"").unwrap().code, 200, "the server lives");
}
#[test]
fn only_chosen_services_answer() {
    let b = prepared();
    let with = |only: &str| Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { only: vec![only.into()], ..small() });
    assert_eq!(ask(&with("api").unwrap(), ADMIN, "GET /hs/api/items/5", b"").code, 200, "the chosen one");
    assert!(with("other").err().unwrap().contains("«other» нет"), "a wrong name is told at once");
}
