//! Messages of integration services: from the transaction of a document to a handler of another base, once each, whatever happens on the way.
use registr::interp::Interp;
use registr::queue::Rules;
use registr::service::{Limits, Server};
use registr::users::Login;
use registr::value::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PASSWORD: &str = "Тайна-19";
struct Base { file: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { if let Some(d) = self.file.parent() { let _ = std::fs::remove_dir_all(d); } } }
fn cfg() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/queue") }
/// An empty base: a file, or with `REGISTR_PG` a new schema.
fn base() -> Base {
    static N: AtomicU32 = AtomicU32::new(0);
    let s = format!("queue_{}_{}", std::process::id(), N.fetch_add(1, SeqCst));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("base.db");
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { file, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    Base { at: file.to_string_lossy().into(), file }
}
impl Base {
    fn open(&self) -> Interp { Interp::open(&cfg(), &self.at).unwrap() }
    fn admin(&self) -> Interp { Interp::open_as(&cfg(), &self.at, Login::Name { name: "Обменщик".into(), password: PASSWORD.into() }).unwrap() }
    /// The base that receives, with one user who may do everything and one who may do nothing.
    fn center() -> Base {
        let b = base();
        let i = b.open();
        i.add_user("Обменщик", PASSWORD, &["Администратор"]).unwrap();
        drop(i);
        b.admin().add_user("Гость", PASSWORD, &["Гость"]).unwrap();
        b
    }
    fn serve(&self, at: &str) -> Server {
        let t = Instant::now();
        loop { match Server::start(&self.admin(), at, Limits { workers: 3, ..Default::default() }) { Ok(s) => return s, Err(x) => { assert!(t.elapsed().as_secs() < 10, "{x}"); std::thread::sleep(Duration::from_millis(50)) } } }
    }
    fn got(&self) -> String { let i = self.admin(); let v = i.call_export("Код.Принято", vec![]).unwrap(); i.text(&v).unwrap() }
}
fn point(i: &Interp, to: SocketAddr, user: &str, secret: &str) { i.queue_by_words("set", &["обмен", &format!("http://{to}/queue/Обмен"), user], &|| Ok(secret.into())).unwrap(); }
fn order(i: &Interp, text: &str) { i.call_export("Код.Заказать", vec![Value::str(text)]).unwrap_or_else(|x| panic!("{x}")); }
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string()) }
fn status(i: &Interp) -> String { i.queue_by_words("status", &[], &|| unreachable!()).unwrap() }
fn quick(tries: i64) -> Rules { Rules { tries, first: Duration::from_millis(1), most: Duration::from_millis(1) } }
/// Passes one after another until this many are sent.
fn send(i: &Interp, want: usize) { let (mut n, t) = (0, Instant::now()); while n < want { n += i.send_messages(&quick(10_000)).unwrap().sent; assert!(t.elapsed().as_secs() < 90, "{}", status(i)); std::thread::sleep(Duration::from_millis(5)) } assert_eq!(n, want) }

/// Stands between two bases: gives the first `lose` connections to the server and throws its answers away. How many requests it has seen is counted.
fn cut(to: SocketAddr, lose: usize) -> (SocketAddr, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, seen) = (l.local_addr().unwrap(), Arc::new(AtomicUsize::new(0)));
    let count = seen.clone();
    std::thread::spawn(move || for (k, c) in l.incoming().enumerate() {
        let (mut c, count) = (c.unwrap(), count.clone());
        std::thread::spawn(move || {
            let mut s = TcpStream::connect(to).unwrap();
            let (mut from, mut up) = (c.try_clone().unwrap(), s.try_clone().unwrap());
            std::thread::spawn(move || { let mut b = [0; 65536]; while let Ok(n @ 1..) = from.read(&mut b) { count.fetch_add(b[..n].windows(6).filter(|x| x == b"POST /").count(), SeqCst); if up.write_all(&b[..n]).is_err() { break } } });
            let mut b = vec![0; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            if k >= lose { let _ = c.write_all(&b[..n]); let _ = std::io::copy(&mut s, &mut c); }
            let _ = c.shutdown(std::net::Shutdown::Both);
            let _ = s.shutdown(std::net::Shutdown::Both);
        });
    });
    (at, seen)
}
/// A request by hand: the code of the answer.
fn post(at: SocketAddr, path: &str, who: &str, id: &str, body: &str) -> u16 {
    let mut c = TcpStream::connect(at).unwrap();
    let who = if who.is_empty() { String::new() } else { format!("Authorization: Basic {}\r\n", registr::picture::base64(who.as_bytes())) };
    c.write_all(format!("POST {path} HTTP/1.1\r\nHost: {at}\r\n{who}X-Message-Id: {id}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    let mut t = String::new();
    c.read_to_string(&mut t).unwrap();
    t.split(' ').nth(1).unwrap().parse().unwrap()
}
const PATH: &str = "/queue/%D0%9E%D0%B1%D0%BC%D0%B5%D0%BD/%D0%9F%D1%80%D0%B8%D0%B5%D0%BC";

#[test]
fn a_commit_sends_once_and_a_rollback_nothing() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let i = from.open();
    // nobody has said where: it waits and no try is lost
    order(&i, "первый");
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, 0);
    assert!(status(&i).contains("адрес не задан\tждет 1, не отправлено 0"), "{}", status(&i));
    point(&i, s.address(), "Обменщик", PASSWORD);
    run(&i, "НачатьТранзакцию(); Код.Заказать(\"отмененный\"); СервисыИнтеграции.ВыполнитьОбработку(); ОтменитьТранзакцию()").unwrap();
    assert!(run(&i, "НачатьТранзакцию(); Код.Заказать(\"сломанный\"); ВызватьИсключение \"стоп\"").is_err());
    let _ = run(&i, "Если ТранзакцияАктивна() Тогда ОтменитьТранзакцию() КонецЕсли");
    run(&i, "НачатьТранзакцию(); Код.Заказать(\"второй\"); Код.Заказать(\"третий\"); ЗафиксироватьТранзакцию(); СервисыИнтеграции.ВыполнитьОбработку()").unwrap();
    assert_eq!(to.got(), "первый,второй,третий");
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, 0);
    assert!(status(&i).contains("ждет 0, не отправлено 0, отправлено 3"), "{}", status(&i));
    let c = to.admin();
    assert_eq!(run(&c, "В = Справочники.Принятые.Выбрать(,,, \"Код\"); В.Следующий(); Р = В.Наименование").unwrap(), "первый|Филиал №1|Центр|1.5");
}
#[test]
fn a_lost_answer_does_not_double() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let (at, seen) = cut(s.address(), 3);
    let i = from.open();
    point(&i, at, "Обменщик", PASSWORD);
    for n in 1..=3 { order(&i, &format!("з{n}")) }
    send(&i, 3);
    assert_eq!((to.got(), seen.load(SeqCst)), ("з1,з2,з3".to_string(), 6));
}
#[test]
fn a_receiver_that_was_down_gets_all_in_order() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let at = s.address();
    drop(s);
    let i = from.open();
    point(&i, at, "Обменщик", PASSWORD);
    let names: Vec<String> = (1..=20).map(|n| format!("з{n}")).collect();
    for n in &names[..10] { order(&i, n) }
    // three tries, and the channel stands: those behind do not overtake
    for _ in 0..5 { i.send_messages(&quick(3)).unwrap(); std::thread::sleep(Duration::from_millis(5)) }
    let t = status(&i);
    assert!(t.contains("ждет 9, не отправлено 1") && t.contains("попыток 3") && !t.contains(PASSWORD), "{t}");
    for n in &names[10..] { order(&i, n) }
    let s = to.serve(&at.to_string());
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, 0);
    i.queue_by_words("retry", &[], &|| unreachable!()).unwrap();
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, 20);
    assert_eq!(to.got(), names.join(","));
    drop(s);
    // the server of the sender's base sends by itself
    let s = to.serve(&at.to_string());
    let mine = Server::start(&i, "127.0.0.1:0", Default::default()).unwrap();
    order(&i, "сам");
    let t = Instant::now();
    while !to.got().ends_with(",сам") { assert!(t.elapsed().as_secs() < 15, "{}", status(&i)); std::thread::sleep(Duration::from_millis(50)) }
    drop((mine, s));
}
#[test]
fn many_senders_send_each_message_once() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let (at, seen) = cut(s.address(), 0);
    let i = from.open();
    point(&i, at, "Обменщик", PASSWORD);
    let names: Vec<String> = (1..=30).map(|n| format!("з{n}")).collect();
    for n in &names { order(&i, n) }
    let sent: usize = std::thread::scope(|x| {
        let all: Vec<_> = (0..3).map(|_| x.spawn(|| { let i = from.open(); let (mut n, t) = (0, Instant::now()); while t.elapsed() < Duration::from_secs(4) { n += i.send_messages(&quick(1000)).unwrap().sent; std::thread::sleep(Duration::from_millis(1)) } n })).collect();
        all.into_iter().map(|t| t.join().unwrap()).sum()
    });
    // the receiver has not even been asked twice
    assert_eq!((sent, seen.load(SeqCst), to.got()), (30, 30, names.join(",")));
}
#[test]
fn a_wrong_password_and_a_stranger_get_nothing_in() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let i = from.open();
    let wrong = "Чужая-тайна";
    order(&i, "з1");
    point(&i, s.address(), "Обменщик", wrong);
    let d = i.send_messages(&quick(1)).unwrap();
    assert!(d.sent == 0 && d.faults[0].contains("ответ 401"), "{d:?}");
    std::thread::sleep(Duration::from_millis(300));
    let journal: String = i.events(&Default::default(), None, 1000).unwrap().iter().map(|e| format!("{}|{}|{}\n", e.event, e.data_text, e.comment)).collect();
    assert!(journal.contains("ответ 401") && !format!("{journal}{}{d:?}", status(&i)).contains(wrong), "{journal}");
    // a token where the base knows no issuer
    i.queue_by_words("set", &["Обмен.Отправка", &format!("http://{}{PATH}", s.address())], &|| Ok("token-19".into())).unwrap();
    i.queue_by_words("retry", &[], &|| unreachable!()).unwrap();
    assert!(i.send_messages(&quick(1)).unwrap().faults[0].contains("ответ 401"));
    assert!(status(&i).contains("вход по токену") && !status(&i).contains("token-19"));
    let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
    let own = format!("Обменщик:{PASSWORD}");
    assert_eq!(post(s.address(), PATH, "", id, "x"), 401);
    assert_eq!(post(s.address(), PATH, &format!("Гость:{PASSWORD}"), id, "x"), 403);
    assert_eq!(post(s.address(), PATH, &own, "17", "x"), 400);
    assert_eq!(post(s.address(), "/queue/x/y", &own, id, "x"), 404);
    assert_eq!(to.got(), "");
    // a handler that fails, refuses or leaves the transaction keeps nothing, and the same id is taken later
    for (text, code) in [("сбой", 500), ("отказ", 409), ("выход", 500)] { assert_eq!((post(s.address(), PATH, &own, id, text), to.got()), (code, String::new()), "{text}") }
    for _ in 0..2 { assert_eq!(post(s.address(), PATH, &own, &id.to_uppercase(), "хорошее"), 200) }
    assert_eq!(to.got(), "хорошее");
    // the same message by many connections at the same moment
    std::thread::scope(|x| for _ in 0..6 { x.spawn(|| assert_eq!(post(s.address(), PATH, &own, "1f8fad5b-d9cb-469f-a165-70867728950e", "разом"), 200)); });
    assert_eq!(to.got(), "хорошее,разом");
    to.admin().queue_by_words("off", &["Обмен"], &|| unreachable!()).unwrap();
    assert_eq!(post(s.address(), PATH, &own, id, "x"), 503);
}
#[test]
fn the_language_and_the_words() {
    let b = base();
    let i = b.open();
    let is = |t: &str, want: &str| assert_eq!(run(&i, t).as_deref(), Ok(want), "{t}");
    is("М = Метаданные.СервисыИнтеграции.Обмен; Р = М.Представление() + М.АдресВнешнегоСервисаИнтеграции + М.КаналыСервисаИнтеграции.Количество()", "Обмен заказамиhttps://esb.example.ru2");
    is("Р = \"\"; Для Каждого К Из Метаданные.СервисыИнтеграции[\"Обмен\"].КаналыСервисаИнтеграции Цикл Если К.НаправлениеСообщения = Метаданные.СвойстваОбъектов.НаправлениеСообщенияКаналаСервисаИнтеграции.Отправка Тогда Р = Р + К.Имя КонецЕсли КонецЦикла", "Отправка");
    is("Р = СервисыИнтеграции.Обмен.ПолучитьАктивность()", "Нет");
    is("Н = Новый НастройкиСервисаИнтеграции; Н.АдресВнешнегоСервисаИнтеграции = \"https://a.example.ru/x\"; Н.ИмяПользователяВнешнегоСервисаИнтеграции = \"u\"; Н.ПарольПользователяВнешнегоСервисаИнтеграции = \"Секрет\"; С = СервисыИнтеграции.Обмен; С.УстановитьНастройки(Н); Н = С.ПолучитьНастройки(); Р = \"\" + С.ПолучитьАктивность() + Н.АдресВнешнегоСервисаИнтеграции + Н.ПарольПользователяВнешнегоСервисаИнтеграции", "Даhttps://a.example.ru/x");
    is("С = СервисыИнтеграции.Обмен; С.УстановитьАктивность(Ложь); Р = С.ПолучитьАктивность()", "Нет");
    let fails = |t: &str, with: &str| { let x = run(&i, t).unwrap_err(); assert!(x.contains(with), "{x}") };
    fails("С = СервисыИнтеграции.Обмен; С.Прием.ОтправитьСообщение(С.СоздатьСообщение())", "только получает");
    fails("С = СервисыИнтеграции.Обмен; М = С.СоздатьСообщение(); С.Отправка.ОтправитьСообщение(М); С.Отправка.ОтправитьСообщение(М)", "уже отправлено");
    assert!(i.queue_by_words("set", &["Нет", "https://a.example.ru"], &|| Ok(String::new())).unwrap_err().contains("Нет"));
    assert!(i.queue_by_words("drop", &["0f8fad5b-d9cb-469f-a165-70867728950e"], &|| unreachable!()).is_err());
}
/// A message with `ДатаУстаревания` this many seconds from now.
fn till(i: &Interp, text: &str, seconds: i64) { run(i, &format!("С = СервисыИнтеграции.Обмен; М = С.СоздатьСообщение(); М.ДатаУстаревания = ТекущаяДата() + ({seconds}); М.КодОтправителя = \"ф\"; П = М.ПолучитьТелоКакПоток(); З = Новый ЗаписьДанных(П); З.ЗаписатьСимволы(\"{text}\"); З.Закрыть(); П.Закрыть(); С.Отправка.ОтправитьСообщение(М)")).unwrap(); }
#[test]
fn what_is_out_of_date_does_not_go_and_holds_nobody() {
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let i = from.open();
    // nobody has said where: it grows old while it waits
    till(&i, "старое", -5);
    order(&i, "з1");
    assert_eq!(i.send_messages(&quick(3)).unwrap().late, 1);
    // the first one stops the channel, until its time is over
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    point(&i, nobody, "Обменщик", PASSWORD);
    i.send_messages(&quick(1)).unwrap();
    let id = status(&i).lines().find_map(|l| l.trim().split_once(" от ").map(|x| x.0.to_string())).unwrap();
    i.queue_by_words("drop", &[&id], &|| unreachable!()).unwrap();
    // long enough for a machine that is busy with other tests
    till(&i, "недолгое", 8);
    let over = Instant::now() + Duration::from_millis(8100);
    order(&i, "з2");
    till(&i, "долгое", 3600);
    assert_eq!(i.send_messages(&quick(1)).unwrap().faults.len(), 1);
    assert!(status(&i).contains("ждет 2, не отправлено 1, отправлено 0, устарело 1"), "{}", status(&i));
    point(&i, s.address(), "Обменщик", PASSWORD);
    std::thread::sleep(over.saturating_duration_since(Instant::now()));
    let d = i.send_messages(&quick(1)).unwrap();
    assert_eq!((d.sent, d.late, to.got()), (2, 1, "з2,долгое".to_string()));
    assert!(status(&i).contains("ждет 0, не отправлено 0, отправлено 2, устарело 2"), "{}", status(&i));
    // the receiver looks at his own clock; one that he has already is not late
    let own = format!("Обменщик:{PASSWORD}");
    let id = "2f8fad5b-d9cb-469f-a165-70867728950e";
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let past = format!("{id}\r\nX-Message-Expires: {}", ms - 1000);
    assert_eq!((post(s.address(), PATH, &own, &past, "опоздало"), to.got()), (410, "з2,долгое".to_string()));
    assert_eq!(post(s.address(), PATH, &own, id, "вовремя"), 200);
    assert_eq!((post(s.address(), PATH, &own, &past, "вовремя"), to.got()), (200, "з2,долгое,вовремя".to_string()));
    assert_eq!(run(&i, "М = СервисыИнтеграции.Обмен.СоздатьСообщение(); Р = ЗначениеЗаполнено(М.ДатаУстаревания)").unwrap(), "Нет");
}
/// A request to its last byte: what is left unread when a connection closes makes Windows throw the answer away.
fn whole_request(from: &mut impl Read) -> String {
    let mut got = vec![];
    let mut part = [0; 8192];
    loop {
        let count = from.read(&mut part).unwrap();
        got.extend_from_slice(&part[..count]);
        let text = String::from_utf8_lossy(&got).into_owned();
        let body = text.split_once("\r\n\r\n").map(|(head, body)| (head.to_lowercase().split("content-length: ").nth(1).and_then(|rest| rest.lines().next()?.trim().parse().ok()).unwrap_or(0), body.len()));
        if count == 0 || body.is_some_and(|(wanted, has)| has >= wanted) { return text }
    }
}
/// One who takes a message and says that it is late: the sender believes him and goes on.
#[test]
fn the_receiver_may_say_that_it_is_late() {
    let from = base();
    let i = from.open();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    point(&i, l.local_addr().unwrap(), "Обменщик", PASSWORD);
    std::thread::spawn(move || for c in l.incoming() {
        let mut c = c.unwrap();
        let text = whole_request(&mut c);
        let status = if text.contains("X-Message-Expires: ") { 410 } else { 200 };
        c.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
    });
    till(&i, "а", 3600);
    order(&i, "б");
    let d = i.send_messages(&quick(3)).unwrap();
    assert_eq!((d.sent, d.late, d.faults.len()), (1, 1, 0));
}
#[test]
fn a_base_of_the_first_version_gets_the_new_column() {
    let b = base();
    drop(b.open());
    if b.at.starts_with("postgres") { return }
    let c = registr::db::Db::open(&b.at).unwrap();
    c.batch("DROP INDEX \"_Исходящие_l\"; ALTER TABLE \"_Исходящие\" DROP COLUMN \"Срок\"").unwrap();
    drop(c);
    let i = Interp::open(&cfg(), &b.at).unwrap();
    till(&i, "а", 60);
    assert!(status(&i).contains("ждет 1"));
}
/// How many messages a second go: `cargo test --release --test queue -- --ignored --nocapture`, `REGISTR_N` says how many of them.
#[test]
#[ignore]
fn pace() {
    let n: usize = std::env::var("REGISTR_N").ok().and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let (from, to) = (base(), Base::center());
    let s = to.serve("127.0.0.1:0");
    let i = from.open();
    let told = |what: &str, t: Instant| println!("{what}: {:.0} a second", n as f64 / t.elapsed().as_secs_f64());
    let t = Instant::now();
    run(&i, &format!("Для Н = 1 По {n} Цикл Код.Заказать(\"з\" + Формат(Н, \"ЧГ=0\")) КонецЦикла")).unwrap();
    told("a document and its message, a transaction each", t);
    // somebody who takes everything and does nothing: what the sender itself costs
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    point(&i, l.local_addr().unwrap(), "Обменщик", PASSWORD);
    std::thread::spawn(move || for c in l.incoming() { let mut c = std::io::BufReader::new(c.unwrap()); std::thread::spawn(move || loop {
        let (mut size, mut line) = (0, String::new());
        loop { line.clear(); if std::io::BufRead::read_line(&mut c, &mut line).unwrap_or(0) == 0 { return } if let Some(x) = line.strip_prefix("Content-Length: ") { size = x.trim().parse().unwrap() } if line == "\r\n" { break } }
        c.read_exact(&mut vec![0; size]).unwrap();
        c.get_mut().write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
    }); });
    let t = Instant::now();
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, n);
    told("sent to nobody", t);
    let t = Instant::now();
    run(&i, &format!("НачатьТранзакцию(); С = СервисыИнтеграции.Обмен; Для Н = 1 По {n} Цикл М = С.СоздатьСообщение(); П = М.ПолучитьТелоКакПоток(); З = Новый ЗаписьДанных(П); З.ЗаписатьСимволы(\"з\" + Формат(Н, \"ЧГ=0\")); З.Закрыть(); П.Закрыть(); С.Отправка.ОтправитьСообщение(М) КонецЦикла; ЗафиксироватьТранзакцию()")).unwrap();
    told("messages alone, one transaction", t);
    point(&i, s.address(), "Обменщик", PASSWORD);
    let t = Instant::now();
    assert_eq!(i.send_messages(&quick(3)).unwrap().sent, n);
    told("from base to base, an element of a catalog each", t);
    assert!(to.got() == (1..=n).map(|k| format!("з{k}")).collect::<Vec<_>>().join(","));
}
