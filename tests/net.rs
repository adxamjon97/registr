//! `HTTPСоединение` against servers of the test itself: bodies, answers, TLS, proxies, times and sizes.
mod wire;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use wire::{base, fails, is, pem, run, tls, Both};

#[derive(Clone, Debug, Default)]
struct Req { first: String, fields: Vec<(String, String)>, body: Vec<u8>, /** Which connection it came by. */ link: usize }
impl Req { fn get(&self, n: &str) -> &str { self.fields.iter().find(|f| f.0.eq_ignore_ascii_case(n)).map_or("", |f| &f.1) } }
struct Server { port: u16, log: Arc<Mutex<Vec<Req>>> }
fn request(r: &mut BufReader<Box<dyn Both>>) -> Option<Req> {
    let mut q = Req::default();
    let line = |r: &mut BufReader<Box<dyn Both>>| { let mut l = String::new(); r.read_line(&mut l).ok().filter(|n| *n > 0)?; Some(l.trim_end().to_string()) };
    q.first = line(r)?;
    loop { let l = line(r)?; if l.is_empty() { break } let (n, v) = l.split_once(": ").unwrap(); q.fields.push((n.into(), v.into())) }
    let mut b = vec![0; q.get("Content-Length").parse().unwrap_or(0)];
    r.read_exact(&mut b).ok()?;
    q.body = b;
    Some(q)
}
/// `answer`: the bytes of an answer; none: the connection is closed.
fn serve(secure: Option<Arc<rustls::ServerConfig>>, answer: impl Fn(&Req) -> Vec<u8> + Send + Sync + 'static) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, log) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(vec![])));
    let (out, answer) = (log.clone(), Arc::new(answer));
    std::thread::spawn(move || for (link, c) in l.incoming().flatten().enumerate() {
        let (out, answer, secure) = (out.clone(), answer.clone(), secure.clone());
        std::thread::spawn(move || {
            let s: Box<dyn Both> = match secure { None => Box::new(c), Some(t) => Box::new(rustls::StreamOwned::new(rustls::ServerConnection::new(t).unwrap(), c)) };
            let mut r = BufReader::new(s);
            while let Some(mut q) = request(&mut r) {
                q.link = link;
                out.lock().unwrap().push(q.clone());
                let a = answer(&q);
                if a.is_empty() || r.get_mut().write_all(&a).and_then(|_| r.get_mut().flush()).is_err() { return }
            }
        });
    });
    Server { port, log }
}
impl Server { fn last(&self) -> Req { self.log.lock().unwrap().last().cloned().unwrap() } fn count(&self) -> usize { self.log.lock().unwrap().len() } }
fn text(t: &str) -> Vec<u8> { format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{t}", t.len()).into_bytes() }

#[test]
fn requests_with_bodies() {
    let b = base();
    let i = b.open("Администратор");
    let s = serve(None, |q| text(&format!("ответ {}", q.first)));
    let c = format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}, \"Имя\", \"Пар:оль\"); ", s.port);
    is(&i, &format!("{c}Ф = Новый Соответствие; Ф.Вставить(\"X-Своё\", \"1\"); Ф.Удалить(\"X-Своё\"); Ф.Вставить(\"X-Own\", \"да\"); З = Новый HTTPЗапрос(\"/путь?a=1&b=я#x\", Ф); О = С.Получить(З); Р = \"\" + О.КодСостояния + О.ПолучитьТелоКакСтроку() + О.Заголовки[\"Content-Type\"] + О.Заголовки.Получить(\"нет\");"), "200ответ GET /%D0%BF%D1%83%D1%82%D1%8C?a=1&b=%D1%8F%23x HTTP/1.1text/plain; charset=utf-8");
    let q = s.last();
    assert_eq!((q.get("Host"), q.get("X-Own"), q.get("Authorization"), q.get("Content-Length")), (&*format!("127.0.0.1:{}", s.port), "да", "Basic 0JjQvNGPOtCf0LDRgDrQvtC70Yw=", ""));
    is(&i, &format!("{c}З = Новый HTTPЗапрос(\"ф\"); З.УстановитьТелоИзСтроки(\"Привет\", КодировкаТекста.ANSI); О = С.ОтправитьДляОбработки(З); Р = О.КодСостояния;"), "200");
    assert_eq!((&*s.last().first, &s.last().body[..]), ("POST /%D1%84 HTTP/1.1", &b"\xCF\xF0\xE8\xE2\xE5\xF2"[..]));
    is(&i, &format!("{c}З = Новый HTTPRequest(\"/\"); З.SetBodyFromString(\"аб\", TextEncoding.UTF8, ByteOrderMarkUse.Use); О = С.CallHTTPMethod(\"report\", З); Р = О.StatusCode;"), "200");
    assert_eq!((&*s.last().first, &s.last().body[..]), ("REPORT / HTTP/1.1", "\u{feff}аб".as_bytes()));
    let f = b.file("тело.bin");
    std::fs::write(&f, vec![7u8; 300_000]).unwrap();
    is(&i, &format!("{c}З = Новый HTTPЗапрос(\"/\"); З.УстановитьИмяФайлаТела(\"{f}\"); О = С.Записать(З); З.УстановитьТелоИзДвоичныхДанных(ПолучитьДвоичныеДанныеИзСтроки(\"x\")); О = С.Изменить(З); П = З.ПолучитьТелоКакПоток(); З = Новый HTTPЗапрос(\"/\"); О = С.Удалить(З); Р = О.КодСостояния;"), "200");
    let log = s.log.lock().unwrap().clone();
    let l = &log[log.len() - 3..];
    assert!(l[0].first.starts_with("PUT") && l[0].body == vec![7u8; 300_000] && l[1].first.starts_with("PATCH") && l[1].body == b"x" && l[2].first.starts_with("DELETE"));
    // one connection serves them all
    assert!(l[0].link == l[2].link);
    is(&i, &format!("{c}З = Новый HTTPЗапрос(\"/\"); П = З.ПолучитьТелоКакПоток(); Д = Новый ЗаписьДанных(П); Д.ЗаписатьСтроку(\"раз\"); Д.Закрыть(); С.ОтправитьДляОбработки(З); Р = \"\";"), "");
    assert_eq!(s.last().body, "раз\r\n".as_bytes());
    // nothing gets into a head as a line of its own
    let n = s.count();
    fails(&i, &format!("{c}Ф = Новый Соответствие; Ф.Вставить(\"X\", \"1\" + Символы.ПС + \"Y: 2\"); С.Получить(Новый HTTPЗапрос(\"/\", Ф));"), "заголов");
    fails(&i, &format!("{c}С.Получить(Новый HTTPЗапрос(\"/\" + Символы.ВК + Символы.ПС + \"X: 1\"));"), "адрес");
    fails(&i, "С = Новый HTTPСоединение(\"http://example.ru\"); С.Получить(Новый HTTPЗапрос(\"/\"));", "имя сервера");
    assert_eq!(s.count(), n);
}
#[test]
fn answers_of_every_kind() {
    let b = base();
    let i = b.open("Администратор");
    let packed = { let d = "упаковано ".repeat(1000); let mut o = b"\x1f\x8b\x08\0\0\0\0\0\0\x03".to_vec(); o.extend(registr::zlib::deflate_raw(d.as_bytes())); let mut c = !0u32; for b in d.bytes() { c ^= b as u32; for _ in 0..8 { c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 } } } o.extend((!c).to_le_bytes()); o.extend((d.len() as u32).to_le_bytes()); o };
    let s = serve(None, move |q| match q.first.split(' ').nth(1).unwrap() {
        "/pieces" => "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\n\r\n6;x\r\nраз\r\n0\r\n\r\n".as_bytes().to_vec(),
        "/gzip" => [format!("HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n", packed.len()).as_bytes(), &packed].concat(),
        "/moved" => b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/x\r\nContent-Length: 0\r\n\r\n".to_vec(),
        "/head" => b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n".to_vec(),
        "/1251" => b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=windows-1251\r\nContent-Length: 2\r\n\r\n\xC0\xC1".to_vec(),
        "/missing" => b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\nno".to_vec(),
        "/none" => b"HTTP/1.1 204 No Content\r\n\r\n".to_vec(),
        "/junk" => b"SSH-2.0-x\r\n\r\n".to_vec(),
        "/twice" => b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab".to_vec(),
        "/huge" => b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999999\r\n\r\nab".to_vec(),
        _ => text("да"),
    });
    let c = format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}, , , , 5); ", s.port);
    let get = |a: &str| format!("{c}О = С.Получить(Новый HTTPЗапрос(\"{a}\")); ");
    is(&i, &(get("/pieces") + "Р = \"\" + О.КодСостояния + О.ПолучитьТелоКакСтроку() + \"|\" + О.Заголовки[\"Set-Cookie\"];"), "201раз|a=1, b=2");
    is(&i, &(get("/gzip") + "Т = О.ПолучитьТелоКакСтроку(); Р = \"\" + СтрДлина(Т) + Лев(Т, 9) + (О.Заголовки[\"Content-Encoding\"] = Неопределено);"), "10000упакованоДа");
    is(&i, &(get("/moved") + "Р = \"\" + О.КодСостояния + О.Заголовки[\"Location\"];"), "302http://127.0.0.1:1/x");
    is(&i, &(get("/1251") + "Р = О.ПолучитьТелоКакСтроку() + О.ПолучитьТелоКакСтроку(\"windows-1251\") + О.ПолучитьТелоКакДвоичныеДанные().Размер();"), "АБАБ2");
    is(&i, &(get("/missing") + "Р = \"\" + О.КодСостояния + О.ПолучитьТелоКакСтроку();"), "404no");
    is(&i, &(get("/none") + "Р = \"\" + О.КодСостояния + О.ПолучитьТелоКакСтроку();"), "204");
    is(&i, &format!("{c}О = С.ПолучитьЗаголовки(Новый HTTPЗапрос(\"/head\")); Р = О.Заголовки[\"Content-Length\"]; О = С.Получить(Новый HTTPЗапрос(\"/\")); Р = Р + О.ПолучитьТелоКакСтроку();"), "1000да");
    let f = b.file("ответ.txt");
    is(&i, &format!("{c}О = С.Получить(Новый HTTPЗапрос(\"/\"), \"{f}\"); Р = (О.ПолучитьИмяФайлаТела() = \"{f}\"); Ч = Новый ЧтениеДанных(О.ПолучитьТелоКакПоток()); Р = \"\" + Р + Ч.ПрочитатьСтроку();"), "Дада");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "да");
    fails(&i, &get("/junk"), "не похож на HTTP");
    fails(&i, &get("/twice"), "Content-Length");
    fails(&i, &get("/huge"), "больше");
    fails(&i, &format!("{c}С.Получить(Новый HTTPЗапрос(\"/huge\"), \"{f}.x\");"), "больше");
    assert!(!std::path::Path::new(&format!("{f}.x")).exists());
}
#[test]
fn a_net_that_fails() {
    let b = base();
    let i = b.open("Администратор");
    // a server that is silent, one that says half, and nobody
    let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
    let t = std::time::Instant::now();
    let e = fails(&i, &format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}, \"Имя\", \"СловоТайное\", , 1); С.Получить(Новый HTTPЗапрос(\"/x?token=КлючТайный\"));", quiet.local_addr().unwrap().port()), "время ожидания");
    assert!(t.elapsed().as_secs() < 5 && !e.contains("Тайн") && e.contains("Ошибка работы с Интернет"), "{e}");
    let half = serve(None, |_| { b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc".to_vec() });
    fails(&i, &format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}, , , , 1); С.Получить(Новый HTTPЗапрос(\"/\"));", half.port), "время ожидания");
    let port = { TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() };
    fails(&i, &format!("С = Новый HTTPСоединение(\"127.0.0.1\", {port}); С.Получить(Новый HTTPЗапрос(\"/\"));"), "отказано");
    // a connection that the server has closed since: reading is repeated, sending is not when it may have been heard
    let n = Arc::new(Mutex::new(0));
    let k = n.clone();
    let s = serve(None, move |_| { let mut n = k.lock().unwrap(); *n += 1; if *n == 2 { vec![] } else { text("да") } });
    is(&i, &format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}); З = Новый HTTPЗапрос(\"/\"); С.Получить(З); Р = С.Получить(З).ПолучитьТелоКакСтроку();", s.port), "да");
    assert_eq!(s.count(), 3);
    *n.lock().unwrap() = 0;
    fails(&i, &format!("С = Новый HTTPСоединение(\"127.0.0.1\", {}); З = Новый HTTPЗапрос(\"/\"); С.Получить(З); С.ОтправитьДляОбработки(З);", s.port), "закры");
    assert_eq!(s.count(), 5);
    is(&i, &format!("Попытка С = Новый HTTPСоединение(\"127.0.0.1\", {port}); С.Получить(Новый HTTPЗапрос(\"/\")); Исключение Р = ИнформацияОбОшибке().ЯвляетсяОшибкойКатегории(КатегорияОшибки.ОшибкаСети, Истина); КонецПопытки;"), "Да");
}
#[test]
fn certificates_are_checked() {
    let b = base();
    let i = b.open("Администратор");
    let ask = |port: u16, host: &str, more: &str| format!("С = Новый HTTPСоединение(\"{host}\", {port}, , , , 5, Новый ЗащищенноеСоединениеOpenSSL({more})); О = С.Получить(Новый HTTPЗапрос(\"/\")); Р = О.ПолучитьТелоКакСтроку();");
    let ours = format!(", Новый СертификатыУдостоверяющихЦентровФайл(\"{}\")", pem("ca.pem"));
    let go = |cert: &str, client: bool| serve(Some(tls(cert, client)), |_| text("тайно"));
    let good = go("server.pem", false);
    is(&i, &ask(good.port, "127.0.0.1", &ours), "тайно");
    is(&i, &ask(good.port, "localhost", &ours), "тайно");
    // nobody in the system knows our centre, and no word about certificates means that of the system
    for own in ["", ", Новый СертификатыУдостоверяющихЦентровОС()"] { let r = run(&i, &ask(good.port, "localhost", own)).unwrap_err(); assert!(r.contains("неизвестным центром") || r.contains("не найдены сертификаты"), "{r}") }
    fails(&i, &ask(go("other.pem", false).port, "localhost", &ours), "другому серверу");
    fails(&i, &ask(go("expired.pem", false).port, "localhost", &ours), "истёк");
    fails(&i, &ask(go("unknown.pem", false).port, "localhost", &ours), "неизвестным центром");
    let strict = go("server.pem", true);
    assert!(run(&i, &ask(strict.port, "localhost", &ours)).is_err());
    is(&i, &ask(strict.port, "localhost", &format!("Новый СертификатКлиентаФайл(\"{}\"){ours}", pem("client.pem"))), "тайно");
    // a server without TLS, and TLS where a plain one was expected
    let open = serve(None, |_| text("x"));
    assert!(run(&i, &ask(open.port, "localhost", &ours)).is_err());
    assert_eq!(open.count(), 0);
    fails(&i, &ask(good.port, "localhost", &format!(", Новый СертификатыУдостоверяющихЦентровФайл(\"{}\")", b.file("нет.pem"))), "нет.pem");
}
#[test]
fn through_a_proxy() {
    let b = base();
    let i = b.open("Администратор");
    // a plain request goes to the proxy with its whole address
    let p = serve(None, |q| text(&format!("{}|{}|{}", q.first, q.get("Proxy-Authorization"), q.get("Host"))));
    let proxy = format!("П = Новый ИнтернетПрокси; П.Установить(\"http\", \"127.0.0.1\", {}, \"и\", \"п\"); ", p.port);
    is(&i, &format!("{proxy}С = Новый HTTPСоединение(\"example.ru\", , , , П, 5); Р = С.Получить(Новый HTTPЗапрос(\"/a\")).ПолучитьТелоКакСтроку();"), "GET http://example.ru/a HTTP/1.1|Basic 0Lg60L8=|example.ru");
    let s = serve(None, |_| text("прямо"));
    is(&i, &format!("{proxy}П.НеИспользоватьПроксиДляАдресов.Добавить(\"127.0.0.1\"); С = Новый HTTPСоединение(\"127.0.0.1\", {}, , , П, 5); Р = С.Получить(Новый HTTPЗапрос(\"/a\")).ПолучитьТелоКакСтроку();", s.port), "прямо");
    // under TLS it only joins the two
    let good = serve(Some(tls("server.pem", false)), |q| text(&q.first));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(String::new()));
    let out = seen.clone();
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") { if r.read_line(&mut head).unwrap() == 0 { break } }
        *out.lock().unwrap() = head;
        let mut c = c;
        c.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").unwrap();
        let mut to = TcpStream::connect(("127.0.0.1", good.port)).unwrap();
        let (mut a, mut b) = (to.try_clone().unwrap(), c.try_clone().unwrap());
        std::thread::spawn(move || { let _ = std::io::copy(&mut a, &mut b); });
        let _ = std::io::copy(&mut r, &mut to);
    });
    is(&i, &format!("П = Новый ИнтернетПрокси; П.Установить(\"https\", \"127.0.0.1\", {port}); С = Новый HTTPСоединение(\"localhost\", 443, \"имя\", \"слово\", П, 5, Новый ЗащищенноеСоединениеOpenSSL(, Новый СертификатыУдостоверяющихЦентровФайл(\"{}\"))); Р = С.Получить(Новый HTTPЗапрос(\"/тайна\")).ПолучитьТелоКакСтроку();", pem("ca.pem")), "GET /%D1%82%D0%B0%D0%B9%D0%BD%D0%B0 HTTP/1.1");
    let h = seen.lock().unwrap().clone();
    assert!(h.starts_with("CONNECT localhost:443 HTTP/1.1\r\n") && !h.contains("Authorization"), "{h}");
}
