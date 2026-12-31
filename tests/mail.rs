//! `ИнтернетПочта` against a mail server of the test itself: TLS from the start and by STARTTLS, passwords, letters with attachments, refusals.
mod wire;
use registr::interp::Interp;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use wire::{base, fails, is, pem, run, tls, Both};

#[derive(Clone, Default)]
struct How { /** TLS before a word is said, or offered. */ first: bool, later: bool, cert: &'static str, auth: &'static str, /** Refuses this recipient. */ no: &'static str, /** Says something before TLS that it should not. */ early: bool }
struct Server { port: u16, log: Arc<Mutex<Vec<String>>>, letters: Arc<Mutex<Vec<String>>> }
fn secured(s: Box<dyn Both>, cert: &str) -> Box<dyn Both> { Box::new(rustls::StreamOwned::new(rustls::ServerConnection::new(tls(cert, false)).unwrap(), s)) }
fn serve(h: How) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let s = Server { port: l.local_addr().unwrap().port(), log: Default::default(), letters: Default::default() };
    let (log, letters) = (s.log.clone(), s.letters.clone());
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let (h, log, letters) = (h.clone(), log.clone(), letters.clone());
        std::thread::spawn(move || -> std::io::Result<()> {
            let mut on = h.first;
            let s: Box<dyn Both> = Box::new(c);
            let mut r = BufReader::new(if h.first { secured(s, h.cert) } else { s });
            r.get_mut().write_all(b"220 test\r\n")?;
            loop {
                let mut t = String::new();
                if r.read_line(&mut t)? == 0 { return Ok(()) }
                let t = t.trim_end().to_string();
                log.lock().unwrap().push(format!("{}{t}", if on { "+" } else { "" }));
                let word = t.split([' ', ':']).next().unwrap().to_uppercase();
                let a = match &*word {
                    "EHLO" => format!("250-test\r\n{}{}250 DSN\r\n", if h.later && !on { "250-STARTTLS\r\n" } else { "" }, if h.auth.is_empty() { String::new() } else { format!("250-AUTH {}\r\n", h.auth) }),
                    "STARTTLS" => {
                        r.get_mut().write_all(if h.early { b"220 go\r\n250 early\r\n" } else { b"220 go\r\n" })?;
                        r = BufReader::new(secured(r.into_inner(), h.cert));
                        on = true;
                        continue
                    }
                    "AUTH" if t.ends_with("LOGIN") => "334 VXNlcm5hbWU6\r\n".into(),
                    "AUTH" if t.ends_with("CRAM-MD5") => "334 PDEyMz4=\r\n".into(),
                    "AUTH" => if t.contains(&registr::picture::base64("\0имя\0слово".as_bytes())) || t.contains("XOAUTH2") { "235 ok\r\n".into() } else { format!("535 wrong {t}\r\n") },
                    "RCPT" if !h.no.is_empty() && t.contains(h.no) => "550 no such user\r\n".into(),
                    "DATA" => {
                        r.get_mut().write_all(b"354 go\r\n")?;
                        let mut all = String::new();
                        loop { let mut t = String::new(); r.read_line(&mut t)?; if t == ".\r\n" { break } all += t.strip_prefix('.').unwrap_or(&t); }
                        letters.lock().unwrap().push(all);
                        "250 taken\r\n".into()
                    }
                    "MAIL" | "RCPT" | "RSET" => "250 ok\r\n".into(),
                    "QUIT" => "221 bye\r\n".into(),
                    // the name and the password of LOGIN, the sum of CRAM-MD5
                    _ if registr::picture::unbase64(&t).is_ok_and(|b| b == "имя".as_bytes()) => "334 UGFzc3dvcmQ6\r\n".into(),
                    _ => "235 ok\r\n".into(),
                };
                r.get_mut().write_all(a.as_bytes())?;
                r.get_mut().flush()?;
            }
        });
    });
    s
}
impl Server { fn heard(&self) -> Vec<String> { std::mem::take(&mut *self.log.lock().unwrap()) } }
/// The centre of the test is trusted as one of the system.
fn trusted() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| std::env::set_var("SSL_CERT_FILE", pem("ca.pem"))); }
fn joined(port: u16, more: &str) -> String { format!("П = Новый ИнтернетПочтовыйПрофиль; П.АдресСервераSMTP = \"localhost\"; П.ПортSMTP = {port}; П.Таймаут = 3; {more} С = Новый ИнтернетПочта; С.Подключиться(П, ПротоколИнтернетПочты.SMTP); ") }
const USER: &str = "П.ПользовательSMTP = \"имя\"; П.ПарольSMTP = \"слово\";";
const LETTER: &str = "М = Новый ИнтернетПочтовоеСообщение; М.Отправитель = \"от@нет\"; М.Отправитель.Адрес = \"from@example.ru\"; М.ИмяОтправителя = \"Фирма \"\"Ромашка\"\"\"; М.Получатели.Добавить(\"to@example.ru\"); М.Тема = \"Счёт №1\"; М.Тексты.Добавить(\"Здравствуйте\", ТипТекстаПочтовогоСообщения.ПростойТекст); ";
/// The text of a part that is written in base64.
fn part(letter: &str, head: &str) -> String { let t = &letter[letter.find(head).unwrap_or_else(|| panic!("{head}\n{letter}"))..]; let t = &t[t.find("\r\n\r\n").unwrap() + 4..]; String::from_utf8(registr::picture::unbase64(&t[..t.find("--=_").unwrap_or(t.len())]).unwrap()).unwrap() }

#[test]
fn a_letter_goes_by_tls() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let s = serve(How { first: true, cert: "server.pem", auth: "LOGIN PLAIN", ..Default::default() });
    let f = b.file("Отчёт за год.txt");
    std::fs::write(&f, "данные").unwrap();
    is(&i, &(joined(s.port, &format!("{USER} П.ИспользоватьSSLSMTP = Истина;")) + LETTER + &format!("М.Копии.Добавить(\"cc@example.ru\").ОтображаемоеИмя = \"Копия, Иван\"; М.СлепыеКопии.Добавить(\"bcc@example.ru\"); М.ОбратныйАдрес.Добавить(\"Ответ <re@example.ru>\"); М.Тексты.Добавить(\"<b>HTML</b><img src=cid:logo>\", ТипТекстаПочтовогоСообщения.HTML); М.Вложения.Добавить(\"{f}\"); В = М.Вложения.Добавить(ПолучитьДвоичныеДанныеИзСтроки(\"рисунок\"), \"logo.png\"); В.Идентификатор = \"logo\"; М.УстановитьПолеЗаголовка(\"X-Own\", \"1\" + Символы.ПС + \"Y: 2\"); М.УстановитьПолеЗаголовка(\"Bcc\", \"x@example.ru\"); М.Важность = ВажностьИнтернетПочтовогоСообщения.Высокая; Н = С.Послать(М, ОбработкаТекстаИнтернетПочтовогоСообщения.НеОбрабатывать); С.Отключиться(); Р = \"\" + Н.Количество() + СтрЗаканчиваетсяНа(М.ИдентификаторСообщения, \"@example.ru\") + М.Вложения[0].Имя;")), "0ДаОтчёт за год.txt");
    let log = s.heard();
    assert!(log.iter().all(|l| l.starts_with('+')) && log.iter().any(|l| l.starts_with("+AUTH PLAIN")) && log.last().unwrap() == "+QUIT", "{log:?}");
    assert_eq!(log.iter().filter(|l| l.starts_with("+RCPT") || l.starts_with("+MAIL")).collect::<Vec<_>>(), ["+MAIL FROM:<from@example.ru>", "+RCPT TO:<to@example.ru>", "+RCPT TO:<cc@example.ru>", "+RCPT TO:<bcc@example.ru>"]);
    let l = s.letters.lock().unwrap()[0].clone();
    assert!(l.is_ascii() && l.lines().all(|x| x.len() < 200) && !l.contains("bcc@") && !l.contains("x@example.ru") && !l.contains("\r\nY:"), "{l}");
    for x in ["X-Own: 1 Y: 2\r\n", "Importance: high", "To: to@example.ru\r\n", "<re@example.ru>", "Content-ID: <logo>", "Content-Type: image/png", "multipart/mixed", "multipart/related", "multipart/alternative", &format!("Subject: =?UTF-8?B?{}?=", registr::picture::base64("Счёт №1".as_bytes()))] { assert!(l.contains(x), "{x}\n{l}") }
    assert_eq!((part(&l, "Content-Type: text/plain; charset=utf-8"), part(&l, "Content-Type: text/html"), part(&l, "Content-Disposition: attachment"), part(&l, "Content-Disposition: inline")), ("Здравствуйте".into(), "<b>HTML</b><img src=cid:logo>".into(), "данные".into(), "рисунок".into()));
    // a reader that knows its business finds the same
    let p = b.file("письмо.eml");
    std::fs::write(&p, &l).unwrap();
    if let Ok(o) = std::process::Command::new("python3").args(["-I", "-X", "utf8", "-c", "import email,sys\nfrom email import policy\nm=email.message_from_binary_file(open(sys.argv[1],'rb'),policy=policy.default)\nprint(m['subject'],m['from'],m['cc'],[a.get_filename() for a in m.walk() if a.get_filename()],m.get_body(('html',)).get_content().strip(),sep='|')", &p]).output() {
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "Счёт №1|\"Фирма \\\"Ромашка\\\"\" <from@example.ru>|\"Копия, Иван\" <cc@example.ru>|['logo.png', 'Отчёт за год.txt']|<b>HTML</b><img src=cid:logo>", "{}", String::from_utf8_lossy(&o.stderr));
    }
}
#[test]
fn starttls_and_passwords() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let go = |h: How, more: &str| { let s = serve(h); let r = run(&i, &(joined(s.port, more) + LETTER + "М.Тексты.Очистить(); М.Тексты.Добавить(\"а\"); Н = С.Послать(М); Р = \"\" + Н.Количество();")); (r, s.heard()) };
    // offered, so it is used, and the password goes only after it
    let (r, log) = go(How { later: true, cert: "server.pem", auth: "PLAIN", ..Default::default() }, USER);
    assert!(r.as_deref() == Ok("0") && log.iter().any(|l| l.starts_with("+AUTH PLAIN")) && !log.iter().any(|l| l.starts_with("AUTH")), "{r:?} {log:?}");
    // a wrong certificate: nothing is said to such a server
    for cert in ["other.pem", "expired.pem", "unknown.pem"] { let (r, log) = go(How { later: true, cert, auth: "PLAIN", ..Default::default() }, USER); assert!(r.unwrap_err().contains("сертификат сервера не принят") && !log.iter().any(|l| l.contains("AUTH")), "{log:?}") }
    let (r, log) = go(How { later: true, early: true, cert: "server.pem", auth: "PLAIN", ..Default::default() }, USER);
    assert!(r.is_err() && !log.iter().any(|l| l.contains("AUTH")));
    // without TLS: the best way is chosen, and with `ТолькоЗащищенная…` the password stays here
    let (r, log) = go(How { auth: "PLAIN CRAM-MD5", ..Default::default() }, USER);
    assert!(r.is_ok() && log.iter().any(|l| l == "AUTH CRAM-MD5"), "{r:?} {log:?}");
    let (r, log) = go(How { auth: "PLAIN", ..Default::default() }, &format!("{USER} П.ТолькоЗащищеннаяАутентификацияSMTP = Истина;"));
    assert!(r.unwrap_err().contains("пароль не отправлен") && !log.iter().any(|l| l.starts_with("AUTH")));
    let (r, log) = go(How { first: true, cert: "server.pem", auth: "LOGIN", ..Default::default() }, &format!("{USER} П.ИспользоватьSSLSMTP = Истина; П.АутентификацияSMTP = СпособSMTPАутентификации.Login;"));
    assert!(r.is_ok() && log.iter().any(|l| l == "+AUTH LOGIN"), "{r:?}");
    let (r, _) = go(How { first: true, cert: "server.pem", auth: "XOAUTH2", ..Default::default() }, "П.ИспользоватьSSLSMTP = Истина; П.ПользовательSMTP = \"имя\"; П.АутентификацияПоТокену = Истина; П.ТокенДоступа = \"т\";");
    assert!(r.is_ok(), "{r:?}");
    // a wrong password: the server repeats it, the error does not
    let (r, _) = go(How { auth: "PLAIN", ..Default::default() }, "П.ПользовательSMTP = \"имя\"; П.ПарольSMTP = \"неверное\";");
    let e = r.unwrap_err();
    assert!(e.contains("не принял имя или пароль: 535") && !e.contains("wrong") && !e.contains("неверное"), "{e}");
}
fn refused(i: &Interp, s: &Server, letter: &str, with: &str) { fails(i, &format!("{}{letter} С.Послать(М);", joined(s.port, "")), with); }
#[test]
fn what_is_refused() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let s = serve(How { no: "none@", ..Default::default() });
    is(&i, &(joined(s.port, "") + LETTER + "М.Получатели.Добавить(\"none@example.ru\"); Н = С.Послать(М); Р = Н[\"none@example.ru\"]; М.Получатели.Удалить(1); Н = С.Послать(М); Р = Р + Н.Количество();"), "550 no such user0");
    refused(&i, &s, &format!("{LETTER} М.Получатели.Очистить(); М.Получатели.Добавить(\"none@example.ru\");"), "не принял получателей");
    refused(&i, &s, &format!("{LETTER} М.Получатели.Очистить();"), "нет получателей");
    s.heard();
    for a in ["a@example.ru>\" + Символы.ВК + Символы.ПС + \"RCPT TO:<x@example.ru", "a b@example.ru", "нет"] { refused(&i, &s, &format!("{LETTER} М.Получатели.Добавить(\"{a}\");"), "почтовый адрес") }
    assert!(!s.heard().iter().any(|l| l.contains("RCPT")));
    // lines that begin with a dot stay whole
    is(&i, &(joined(s.port, "") + LETTER + "М.УстановитьПолеЗаголовка(\"X-Dot\", \".\"); С.Послать(М); Р = 1;"), "1");
    fails(&i, &(joined(s.port, "") + "С.Выбрать();"), "не подключена к серверу IMAP или POP3");
    fails(&i, "П = Новый ИнтернетПочтовыйПрофиль; П.АдресСервераPOP3 = \"localhost\"; С = Новый ИнтернетПочта; С.Подключиться(П);", "POP3");
    fails(&i, &format!("{LETTER} С = Новый ИнтернетПочта; С.Послать(М);"), "не подключена");
    let none = { TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() };
    // Windows tries a refused address for two seconds, and `localhost` has two of them
    fails(&i, &joined(none, "П.Таймаут = 15;"), "отказано");
    let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
    fails(&i, &joined(quiet.local_addr().unwrap().port(), ""), "время ожидания");
}
