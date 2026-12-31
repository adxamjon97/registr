//! `ИнтернетПочта` reads boxes of an IMAP and a POP3 server of the test itself: letters in many charsets, flags, folders, deletion only when asked, servers and letters that are broken.
mod wire;
use registr::picture::{base64, unbase64};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use wire::{base, fails, is, pem, run, tls, Both};

#[derive(Clone)]
struct Mail { uid: u32, flags: Vec<String>, body: Vec<u8> }
#[derive(Clone, Copy, PartialEq, Default)]
enum Bad { #[default] No, /** Lines without end to a command, one line without end, stops in the middle, is silent, a literal too big. */ Lines, Line, Stop, Silent, Huge }
#[derive(Clone, Default)]
struct How { first: bool, later: bool, cert: &'static str, can: &'static str, bad: Bad }
struct Server { port: u16, log: Arc<Mutex<Vec<String>>>, box_: Arc<Mutex<Vec<Mail>>> }
impl Server {
    fn heard(&self) -> Vec<String> { std::mem::take(&mut *self.log.lock().unwrap()) }
    fn left(&self) -> String { self.box_.lock().unwrap().iter().map(|m| format!("{}{}", m.uid, m.flags.concat())).collect::<Vec<_>>().join(" ") }
}
fn secured(s: Box<dyn Both>, cert: &str) -> Box<dyn Both> { Box::new(rustls::StreamOwned::new(rustls::ServerConnection::new(tls(cert, false)).unwrap(), s)) }
type Line = BufReader<Box<dyn Both>>;
fn serve(imap: bool, h: How, letters: Vec<Vec<u8>>) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let s = Server { port: l.local_addr().unwrap().port(), log: Default::default(), box_: Arc::new(Mutex::new(letters.into_iter().enumerate().map(|(k, body)| Mail { uid: 11 + k as u32, flags: vec![], body }).collect())) };
    let (log, box_) = (s.log.clone(), s.box_.clone());
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let (h, log, box_) = (h.clone(), log.clone(), box_.clone());
        std::thread::spawn(move || { let s: Box<dyn Both> = Box::new(c); let r = BufReader::new(if h.first { secured(s, h.cert) } else { s }); let _ = if imap { imap_talk(r, h, &log, &box_) } else { pop_talk(r, h, &log, &box_) }; });
    });
    s
}
fn say(r: &mut Line, t: impl AsRef<[u8]>) -> std::io::Result<()> { r.get_mut().write_all(t.as_ref())?; r.get_mut().flush() }
fn bad(r: &mut Line, b: Bad, line: &str) -> std::io::Result<()> {
    match b {
        Bad::Lines => loop { say(r, line.repeat(30))? },
        Bad::Line => loop { say(r, [b'x'; 65536])? },
        Bad::Stop => { say(r, "* 1 FETCH (UID 11 BODY[] {5000}\r\nFrom: a")?; Err(std::io::ErrorKind::Other.into()) }
        Bad::Huge => { say(r, "* 1 FETCH (UID 11 BODY[] {99999999999}\r\nFrom: a")?; std::thread::sleep(std::time::Duration::from_secs(5)); Ok(()) }
        _ => { std::thread::sleep(std::time::Duration::from_secs(5)); Err(std::io::ErrorKind::Other.into()) }
    }
}
fn imap_talk(mut r: Line, h: How, log: &Mutex<Vec<String>>, box_: &Mutex<Vec<Mail>>) -> std::io::Result<()> {
    let mut on = h.first;
    say(&mut r, "* OK test\r\n")?;
    loop {
        // a command with its literals put in as they are
        let mut t = String::new();
        loop {
            let mut l = String::new();
            if r.read_line(&mut l)? == 0 { return Ok(()) }
            let l = l.trim_end_matches(['\r', '\n']);
            match l.strip_suffix('}').and_then(|x| x.rsplit_once('{')) {
                Some((a, n)) => { t += a; say(&mut r, "+ go\r\n")?; let mut b = vec![0; n.parse().unwrap()]; r.read_exact(&mut b)?; t += &format!("«{}»", String::from_utf8(b).unwrap()); }
                None => { t += l; break }
            }
        }
        log.lock().unwrap().push(format!("{}{t}", if on { "+" } else { "" }));
        let (tag, cmd) = t.split_once(' ').unwrap_or(("", &t));
        let (word, rest) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let mut a = String::new();
        let mut end = "OK done".to_string();
        match word {
            "CAPABILITY" => a = format!("* CAPABILITY IMAP4rev1 {}{}\r\n", h.can, if h.later && !on { " STARTTLS" } else { "" }),
            "STARTTLS" => { say(&mut r, format!("{tag} OK\r\n"))?; r = BufReader::new(secured(r.into_inner(), h.cert)); on = true; continue }
            "LOGIN" => if rest != "\"user\" «слово»" && rest != "\"user\" \"a\\\"b\"" { end = format!("NO wrong {rest}") },
            "AUTHENTICATE" => {
                say(&mut r, if rest == "CRAM-MD5" { "+ PDEyMz4=\r\n" } else { "+ \r\n" })?;
                let mut l = String::new(); r.read_line(&mut l)?;
                let l = String::from_utf8(unbase64(l.trim()).unwrap()).unwrap();
                log.lock().unwrap().push(l.clone());
                if l.contains("wrong") { say(&mut r, "+ e30=\r\n")?; r.read_line(&mut String::new())?; end = format!("NO {l}") }
            }
            "LIST" if rest == "\"\" \"\"" => a = "* LIST (\\Noselect) \"/\" \"\"\r\n".into(),
            "LIST" => a = "* LIST (\\HasNoChildren) \"/\" INBOX\r\n* LIST () \"/\" {28}\r\n&BB4EQgQ,BEAEMAQyBDsENQQ9-/x\r\n* LIST (\\Noselect) \"/\" \"[G]\"\r\n* LIST () \"/\" \"a \\\"b\"\r\n".into(),
            "LSUB" => a = "* LSUB () NIL INBOX\r\n".into(),
            "SELECT" => if rest.contains("none") { end = "NO no such".into() } else { a = "* 2 EXISTS\r\n* OK [UIDVALIDITY 1] x\r\n".into() },
            "APPEND" => { let b = rest.split_once(" «").unwrap().1.trim_end_matches('»').to_string(); let mut x = box_.lock().unwrap(); let uid = x.last().map_or(11, |m| m.uid + 1); x.push(Mail { uid, flags: vec![], body: b.into_bytes() }) }
            "EXPUNGE" => box_.lock().unwrap().retain(|m| !m.flags.iter().any(|f| f == "\\Deleted")),
            "UID" => {
                let w: Vec<&str> = rest.splitn(3, ' ').collect();
                let of = |u: u32| w[1].split(',').any(|p| { let (a, b) = p.split_once(':').unwrap_or((p, p)); (a.parse().unwrap()..=b.parse().unwrap()).contains(&u) });
                if h.bad != Bad::No && w[0] == "FETCH" && rest.contains("BODY") { bad(&mut r, h.bad, &format!("* 1 FETCH (FLAGS ({}))\r\n", "x".repeat(2000)))? }
                let mut x = box_.lock().unwrap();
                match w[0] {
                    "SEARCH" => {
                        let ids = x.iter().filter(|m| if let Some((_, id)) = rest.split_once("Message-ID ") { String::from_utf8_lossy(&m.body).contains(id.trim_matches('"')) } else if rest.contains("UNSEEN") { !m.flags.iter().any(|f| f == "\\Seen") } else if rest.contains(" DELETED") { m.flags.iter().any(|f| f == "\\Deleted") } else { true }).map(|m| format!(" {}", m.uid)).collect::<String>();
                        a = format!("* SEARCH{ids}\r\n")
                    }
                    "STORE" => for m in x.iter_mut().filter(|m| of(m.uid)) { let (how, f) = w[2].split_once(' ').unwrap(); for f in f.trim_matches(['(', ')']).split(' ') { m.flags.retain(|x| x != f); if how.starts_with('+') { m.flags.push(f.into()) } } },
                    "EXPUNGE" => x.retain(|m| !of(m.uid) || !m.flags.iter().any(|f| f == "\\Deleted")),
                    _ => {
                        let mut o = vec![];
                        for (k, m) in x.iter().enumerate().filter(|x| of(x.1.uid)) {
                            o.extend(format!("* {} FETCH (UID {} FLAGS ({}) INTERNALDATE \"17-Jul-2026 02:44:25 +0000\" RFC822.SIZE {}", k + 1, m.uid, m.flags.join(" "), m.body.len()).bytes());
                            if rest.contains("BODY") { let head = rest.contains("HEADER"); let n = m.body.windows(4).position(|w| w == b"\r\n\r\n").map_or(m.body.len(), |k| k + 4); let b = if head { &m.body[..n] } else { &m.body[..] }; o.extend(format!(" BODY[{}] {{{}}}\r\n", if head { "HEADER" } else { "" }, b.len()).bytes()); o.extend(b) }
                            o.extend(b")\r\n");
                        }
                        drop(x);
                        say(&mut r, o)?;
                    }
                }
            }
            _ => {}
        }
        say(&mut r, format!("{a}{tag} {end}\r\n"))?;
        if word == "LOGOUT" { return Ok(()) }
    }
}
fn pop_talk(mut r: Line, h: How, log: &Mutex<Vec<String>>, box_: &Mutex<Vec<Mail>>) -> std::io::Result<()> {
    let mut on = h.first;
    let (mut gone, all) = (vec![], box_.lock().unwrap().clone());
    say(&mut r, "+OK test <1@example.ru>\r\n")?;
    loop {
        let mut t = String::new();
        if r.read_line(&mut t)? == 0 { return Ok(()) }
        let t = t.trim_end().to_string();
        log.lock().unwrap().push(format!("{}{t}", if on { "+" } else { "" }));
        let w: Vec<&str> = t.split(' ').collect();
        let mail = || all.iter().enumerate().filter(|m| !gone.contains(&m.1.uid));
        let one = |n: &str| n.parse::<usize>().ok().and_then(|n| all.get(n - 1)).unwrap();
        let dots = |b: &[u8]| { let mut o = b"+OK\r\n".to_vec(); for l in b.split_inclusive(|c| *c == b'\n') { if l[0] == b'.' { o.push(b'.') } o.extend(l) } if !o.ends_with(b"\n") { o.extend(b"\r\n") } o.extend(b".\r\n"); o };
        let a: Vec<u8> = match w[0] {
            "CAPA" => format!("+OK\r\nUIDL\r\n{}{}.\r\n", if h.can.is_empty() { String::new() } else { format!("SASL {}\r\n", h.can) }, if h.later && !on { "STLS\r\n" } else { "" }).into(),
            "STLS" => { say(&mut r, "+OK\r\n")?; r = BufReader::new(secured(r.into_inner(), h.cert)); on = true; continue }
            "PASS" => if t == "PASS слово" { "+OK\r\n".into() } else { format!("-ERR {t}\r\n").into() },
            "AUTH" => { say(&mut r, "+ \r\n")?; let mut l = String::new(); r.read_line(&mut l)?; log.lock().unwrap().push(String::from_utf8(unbase64(l.trim()).unwrap()).unwrap()); "+OK\r\n".into() }
            "STAT" => format!("+OK {} 100\r\n", mail().count()).into(),
            "UIDL" => format!("+OK\r\n{}.\r\n", mail().map(|(k, m)| format!("{} id{}\r\n", k + 1, m.uid)).collect::<String>()).into(),
            "LIST" => format!("+OK\r\n{}.\r\n", mail().map(|(k, m)| format!("{} {}\r\n", k + 1, m.body.len())).collect::<String>()).into(),
            "RETR" if h.bad == Bad::Stop => { say(&mut r, "+OK\r\nFrom: a@example.ru\r\n")?; return Ok(()) }
            "RETR" if h.bad != Bad::No => { say(&mut r, "+OK\r\n")?; bad(&mut r, h.bad, &("a".repeat(2000) + "\r\n"))?; vec![] }
            "RETR" => dots(&one(w[1]).body),
            "TOP" => { let b = &one(w[1]).body; dots(&b[..b.windows(4).position(|w| w == b"\r\n\r\n").map_or(b.len(), |k| k + 4)]) }
            "DELE" => { gone.push(one(w[1]).uid); "+OK\r\n".into() }
            "QUIT" => { box_.lock().unwrap().retain(|m| !gone.contains(&m.uid)); say(&mut r, "+OK\r\n")?; return Ok(()) }
            _ => "+OK\r\n".into(),
        };
        say(&mut r, a)?;
    }
}
fn trusted() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| std::env::set_var("SSL_CERT_FILE", pem("ca.pem"))); }
fn imap(port: u16, more: &str) -> String { format!("П = Новый ИнтернетПочтовыйПрофиль; П.АдресСервераIMAP = \"localhost\"; П.ПортIMAP = {port}; П.ПользовательIMAP = \"user\"; П.ПарольIMAP = \"слово\"; П.Таймаут = 2; {more} С = Новый ИнтернетПочта; С.Подключиться(П, ПротоколИнтернетПочты.IMAP); ") }
fn pop(port: u16, more: &str) -> String { format!("П = Новый ИнтернетПочтовыйПрофиль; П.АдресСервераPOP3 = \"localhost\"; П.ПортPOP3 = {port}; П.Пользователь = \"user\"; П.Пароль = \"слово\"; П.Таймаут = 2; {more} С = Новый ИнтернетПочта; С.Подключиться(П, ПротоколИнтернетПочты.POP3); ") }
fn ansi(t: &str) -> Vec<u8> { t.chars().map(|c| match c { 'А'..='я' => (c as u32 - 'А' as u32 + 0xC0) as u8, c => c as u8 }).collect() }
/// Letters of all kinds: windows-1251 as it is, koi8-r in words, UTF-8 in parts with files and a letter inside.
fn letters() -> Vec<Vec<u8>> {
    let mut a = b"Received: from x; Fri, 25 Dec 2026 10:00:05 +0000\r\nFrom: ".to_vec();
    a.extend(ansi("\"Иванов, Иван\" <ivan@example.ru>\r\nSubject: Просто письмо\r\n"));
    a.extend(b"To: a@example.ru, =?windows-1251?B?z@8=?= <b@example.ru>\r\nMessage-ID: <one@example.ru>\r\nDate: Fri, 25 Dec 2026 13:00:00 +0300\r\nX-Long: one\r\n two\r\nContent-Type: text/plain; charset=windows-1251\r\nContent-Transfer-Encoding: 8bit\r\n\r\n".as_slice());
    a.extend(ansi("Привет\r\n.точка\r\n"));
    let b = format!("From: =?koi8-r?B?8MXU0g==?= <petr@example.ru>\r\nSubject: =?koi8-r?Q?=EF=D4=DE=A3=D4?=\r\n =?koi8-r?Q?_=DA=C1_=C7=CF=C4?=\r\nMessage-ID: <two@example.ru>\r\nDate: Sat, 26 Dec 2026 01:00:00 +0500\r\nImportance: high\r\nDisposition-Notification-To: petr@example.ru\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"=_1\"\r\n\r\n--=_1\r\nContent-Type: multipart/alternative; boundary=\"=_2\"\r\n\r\n--=_2\r\nContent-Type: text/plain; charset=koi8-r\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n=F4=C5=\r\n=CB=D3=D4\r\n--=_2\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--=_2--\r\n--=_1\r\nContent-Type: application/octet-stream\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment;\r\n filename*0*=UTF-8''..%2F%D0%9E%D1%82%D1%87;\r\n filename*1*=%D1%91%D1%82.pdf\r\n\r\n{}\r\n--=_1\r\nContent-Type: image/png; name=\"=?utf-8?B?{}?=\"\r\nContent-ID: <pic>\r\nContent-Transfer-Encoding: base64\r\n\r\nAAEC\r\n--=_1\r\nContent-Type: message/rfc822\r\n\r\nFrom: in@example.ru\r\nSubject: inside\r\n\r\ndeep\r\n--=_1--\r\n", base64("<p>Тёкст</p>".as_bytes()), base64(b"%PDF"), base64("лого.png".as_bytes()));
    vec![a, b.into_bytes()]
}
const SHOW: &str = "Р = \"\"; Для Каждого М Из Н Цикл Р = Р + М.Тема + \"|\" + М.ИмяОтправителя + \"|\" + М.Отправитель.Адрес + \"|\" + М.ИдентификаторСообщения + \"|\" + Формат(М.ДатаОтправления, \"ДФ='dd.MM HH:mm'\") + \"|\" + М.СмещениеДатыОтправления; Для Каждого Т Из М.Тексты Цикл Р = Р + \"|\" + Т.ТипТекста + \":\" + СтрЗаменить(Т.Текст, Символы.ПС, \"/\") + Т.Данные.Размер(); КонецЦикла; Для Каждого В Из М.Вложения Цикл Р = Р + \"|\" + В.ИмяФайла + \",\" + В.Идентификатор + \",\" + ?(ТипЗнч(В.Данные) = Тип(\"ДвоичныеДанные\"), В.Данные.Размер(), В.Данные.Тема + В.Данные.Тексты[0].Текст + В.Данные.ПолучитьИсходныеДанные().Размер()); КонецЦикла; Р = Р + \";\" КонецЦикла;";
const SHOWN: &str = "Просто письмо|Иванов, Иван|ivan@example.ru|one@example.ru|25.12 13:00|10800|Простой текст:Привет/.точка/16;Отчёт за год|Петр|petr@example.ru|two@example.ru|26.12 01:00|18000|Простой текст:Текст5|HTML:<p>Тёкст</p>17|Отчёт.pdf,,4|лого.png,pic,3|,,insidedeep44;";

#[test]
fn a_box_of_imap() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let s = serve(true, How { first: true, cert: "server.pem", can: "AUTH=PLAIN UIDPLUS", ..Default::default() }, letters());
    let on = imap(s.port, "П.ИспользоватьSSLIMAP = Истина;");
    // what is shown of kinds of texts is the name of the value
    is(&i, &format!("{on} Н = С.Выбрать(Ложь, , Ложь); {SHOW} С.Отключиться();"), &SHOWN.replace("Простой текст", &run(&i, "Р = \"\" + ТипТекстаПочтовогоСообщения.ПростойТекст;").unwrap()));
    let log = s.heard();
    assert!(log.contains(&"\0user\0слово".to_string()) && !log.iter().any(|l| l.contains("STORE") || l.contains("EXPUNGE")) && log.last().unwrap().ends_with("LOGOUT"), "{log:?}");
    assert_eq!(s.left(), "11 12");
    // heads, ids, fields as БСП reads them
    is(&i, &format!("{on} О = Новый Структура; О.Вставить(\"ПослеДатыОтправления\", '20261225101500'); О.Вставить(\"Удаленные\", Ложь); О.Вставить(\"Тема\", \"Счёт\"); З = С.ПолучитьЗаголовки(О); М = З[1]; Р = \"\" + З.Количество() + М.Тема + М.Идентификатор[0] + М.Тексты.Количество() + М.Частичное + (М.Размер > 1000) + М.УведомитьОПрочтении + М.Важность + СокрЛП(З[0].ПолучитьПолеЗаголовка(\"X-Long\", \"Строка\")) + СтрНайти(З[0].Заголовок, \"Received\") + С.ПолучитьКоличествоСообщений() + СтрСоединить(С.ПолучитьИдентификаторы(), \",\") + СтрСоединить(С.ПолучитьИдентификаторы(СтрРазделить(\"12,99\", \",\")), \",\") + М.Получатели.Количество() + З[0].Получатели[1].Адрес;"), "2Отчёт за год120ДаДаДаВысокаяone two1211,12120b@example.ru");
    assert!(s.heard().iter().any(|l| l.ends_with("UID SEARCH CHARSET UTF-8 SENTSINCE 25-Dec-2026 UNDELETED SUBJECT «Счёт»")));
    // chosen ones, by a head or by an id; read ones are marked, one is deleted, the rest stay
    is(&i, &format!("{on} З = С.ПолучитьЗаголовки(); М = Новый Массив; М.Добавить(З[1]); М.Добавить(\"999\"); Н = С.Выбрать(, М); Р = \"\" + Н.Количество() + Н[0].Идентификатор[0];"), "112");
    assert_eq!(s.left(), "11 12\\Seen");
    is(&i, &format!("{on} Ф = Новый ФлагиИнтернетПочтовогоСообщения; Ф.Помеченное = Истина; Ф.Прочитанное = Ложь; Д = Новый Соответствие; Д.Вставить(\"two@example.ru\", Ф); С.УстановитьФлагиСообщений(Д); Р = С.ПолучитьФлагиСообщений(СтрРазделить(\"12\", \",\"))[\"12\"]; Р = \"\" + Р.Помеченное + Р.Прочитанное;"), "ДаНет");
    is(&i, &format!("{on} С.УдалитьСообщения(Новый Массив); С.УдалитьСообщения(СтрРазделить(\"12\", \",\")); Р = С.ПолучитьКоличествоСообщений();"), "1");
    assert_eq!(s.left(), "11");
    is(&i, &format!("{on} Н = С.Выбрать(Истина); Р = Н.Количество();"), "1");
    assert_eq!(s.left(), "");
    fails(&i, &format!("{on} О = Новый Структура(\"Нет\", 1); С.ПолучитьЗаголовки(О);"), "неизвестное поле «Нет»");
}
#[test]
fn folders_and_letters_put_there() {
    let b = base();
    let i = b.open("Администратор");
    let s = serve(true, How::default(), letters());
    let on = imap(s.port, "");
    is(&i, &format!("{on} Р = СтрСоединить(С.ПолучитьПочтовыеЯщики(), \";\") + СтрСоединить(С.ПолучитьПочтовыеЯщикиПоПодписке(), \";\") + С.СимволРазделитель + С.ТекущийПочтовыйЯщик; Попытка С.ТекущийПочтовыйЯщик = \"none\"; Исключение Р = Р + \"нет\"; КонецПопытки; Р = Р + С.ТекущийПочтовыйЯщик; С.ТекущийПочтовыйЯщик = \"a\"\" \" + Символы.ВК + Символы.ПС + \"x LOGOUT\"; Р = Р + С.ПолучитьКоличествоСообщений();"), "INBOX;Отправлен/x;a \"bINBOX/INBOXнетINBOX2");
    let log = s.heard();
    assert!(log.iter().any(|l| l.ends_with("SELECT \"a\\\" &AA0ACg-x LOGOUT\"")) && !log.iter().any(|l| l.starts_with("x LOGOUT")), "{log:?}");
    // as БСП keeps what it has sent
    is(&i, &format!("{on} М = Новый ИнтернетПочтовоеСообщение; М.Отправитель = \"a@example.ru\"; М.Тема = \"Копия\"; М.Тексты.Добавить(\"т\"); С.ТекущийПочтовыйЯщик = \"Отправленные\"; С.Послать(М, ОбработкаТекстаИнтернетПочтовогоСообщения.НеОбрабатывать, ПротоколИнтернетПочты.IMAP); Ф = Новый ФлагиИнтернетПочтовогоСообщения; Ф.Прочитанное = Истина; Д = Новый Соответствие; Д.Вставить(М.ИдентификаторСообщения, Ф); С.УстановитьФлагиСообщений(Д); Р = С.Выбрать(, СтрРазделить(\"13\", \",\"))[0].Тема;"), "Копия");
    assert_eq!(s.left(), "11 12 13\\Seen");
    // without UIDPLUS a letter somebody else has marked is not swept away with ours
    s.box_.lock().unwrap()[0].flags.push("\\Deleted".into());
    is(&i, &format!("{on} С.УдалитьСообщения(СтрРазделить(\"12\", \",\")); Р = 1;"), "1");
    assert_eq!(s.left(), "11\\Deleted 12\\Deleted 13\\Seen");
    is(&i, &format!("{on} С.ОчиститьУдаленныеСообщения(); Р = 1;"), "1");
    assert_eq!(s.left(), "13\\Seen");
    fails(&i, &format!("{on} М = Новый ИнтернетПочтовоеСообщение; М.Отправитель = \"a@example.ru\"; С.Послать(М);"), "не подключена");
}
#[test]
fn a_box_of_pop3() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let s = serve(false, How { later: true, cert: "server.pem", ..Default::default() }, letters());
    let on = pop(s.port, "");
    is(&i, &format!("{on} Н = С.Выбрать(Ложь); {SHOW} С.Отключиться();"), &SHOWN.replace("Простой текст", &run(&i, "Р = \"\" + ТипТекстаПочтовогоСообщения.ПростойТекст;").unwrap()));
    let log = s.heard();
    assert!(log.contains(&"+PASS слово".to_string()) && !log.iter().any(|l| l.contains("DELE")) && log.last().unwrap() == "+QUIT", "{log:?}");
    // as БСП: ids, letters by ids, deletion; the filter works here too
    is(&i, &format!("{on} Ид = С.ПолучитьИдентификаторы(); Н = С.Выбрать(Ложь, СтрРазделить(\"id12,id99\", \",\"), Истина); З = С.ПолучитьЗаголовки(Новый Структура(\"ПослеДатыОтправления\", '20261226')); Р = СтрСоединить(Ид, \",\") + Н.Количество() + Н[0].Идентификатор[0] + З.Количество() + З[0].Тема + С.ПолучитьКоличествоСообщений(); С.УдалитьСообщения(СтрРазделить(\"id11\", \",\")); Р = Р + С.ПолучитьИдентификаторы().Количество() + С.Выбрать().Количество(); С.Отключиться();"), "id11,id121id121Отчёт за год211");
    assert_eq!(s.left(), "12");
    is(&i, &format!("{on} Р = С.Выбрать(Истина).Количество(); С.Отключиться();"), "1");
    assert_eq!(s.left(), "");
    fails(&i, &format!("{on} С.ТекущийПочтовыйЯщик = \"x\";"), "только IMAP");
    fails(&i, &format!("{on} С.ПолучитьЗаголовки(Новый Структура(\"Прочитанные\", Ложь));"), "только IMAP");
    fails(&i, "П = Новый ИнтернетПочтовыйПрофиль; П.АдресСервераSMTP = \"\"; С = Новый ИнтернетПочта; С.Подключиться(П);", "не указан адрес сервера POP3");
    fails(&i, "С = Новый ИнтернетПочта; С.Выбрать();", "не подключена");
}
#[test]
fn ways_in() {
    trusted();
    let b = base();
    let i = b.open("Администратор");
    let go = |h: How, more: &str| { let s = serve(true, h, vec![]); let r = run(&i, &(imap(s.port, more) + "Р = С.ПолучитьКоличествоСообщений();")); (r, s.heard()) };
    let (r, log) = go(How { later: true, cert: "server.pem", ..Default::default() }, "");
    assert!(r.as_deref() == Ok("0") && log.iter().any(|l| l.starts_with('+') && l.contains("LOGIN")) && !log.iter().any(|l| !l.starts_with('+') && l.contains("LOGIN")), "{r:?} {log:?}");
    for cert in ["other.pem", "expired.pem", "unknown.pem"] { let (r, log) = go(How { later: true, cert, ..Default::default() }, ""); assert!(r.unwrap_err().contains("сертификат сервера не принят") && !log.iter().any(|l| l.contains("LOGIN"))) }
    let (r, log) = go(How { can: "AUTH=CRAM-MD5 AUTH=PLAIN", ..Default::default() }, "");
    assert!(r.is_ok() && log.iter().any(|l| l.starts_with("user ") && l.len() == 37), "{r:?} {log:?}");
    let (r, log) = go(How { can: "AUTH=XOAUTH2", ..Default::default() }, "П.АутентификацияПоТокену = Истина; П.ТокенДоступа = \"tok\";");
    assert!(r.is_ok() && log.contains(&"user=user\x01auth=Bearer tok\x01\x01".to_string()), "{r:?} {log:?}");
    let e = go(How { can: "AUTH=XOAUTH2", ..Default::default() }, "П.АутентификацияПоТокену = Истина; П.ТокенДоступа = \"wrong\";").0.unwrap_err();
    assert!(e.contains("не принял") && !e.contains("wrong"), "{e}");
    assert!(go(How { can: "LOGINDISABLED", ..Default::default() }, "").0.unwrap_err().contains("не предлагает вход"));
    // a password with signs of the protocol in it, a wrong one that the server repeats, one with a line of its own
    assert!(go(How::default(), "П.ПарольIMAP = \"a\"\"b\";").0.is_ok());
    let e = go(How::default(), "П.ПарольIMAP = \"не\"\"то\";").0.unwrap_err();
    assert!(e.contains("не принял имя или пароль") && !e.contains("то»") && !e.contains("не\\"), "{e}");
    let (r, log) = go(How::default(), "П.ПользовательIMAP = \"a\" + Символы.ПС + \"x DELETE INBOX\";");
    assert!(r.unwrap_err().contains("недопустимый символ") && !log.iter().any(|l| l.contains("DELETE")));
    let s = serve(false, How { can: "PLAIN XOAUTH2", ..Default::default() }, vec![]);
    let e = run(&i, &pop(s.port, "П.Пароль = \"секрет\";")).unwrap_err();
    assert!(e.contains("не принял имя или пароль") && !e.contains("секрет"), "{e}");
    is(&i, &(pop(s.port, "П.АутентификацияPOP3 = СпособPOP3Аутентификации.APOP;") + "Р = 1;"), "1");
    is(&i, &(pop(s.port, "П.АутентификацияПоТокену = Истина; П.ТокенДоступа = \"tok\";") + "Р = 1;"), "1");
    assert!(s.heard().iter().any(|l| l.starts_with("APOP user ") && l.len() == 42));
}
#[test]
fn servers_that_are_broken() {
    let b = base();
    let i = b.open("Администратор");
    let t = std::time::Instant::now();
    for (bad, why) in [(Bad::Lines, "слишком длинный"), (Bad::Line, "слишком длинный"), (Bad::Huge, "слишком длинный"), (Bad::Stop, "закрыл соединение"), (Bad::Silent, "время ожидания")] {
        let s = serve(true, How { bad, ..Default::default() }, letters());
        fails(&i, &(imap(s.port, "") + "С.Выбрать(Истина);"), why);
        // after it nothing is said over this connection, and nothing is deleted
        is(&i, &(imap(s.port, "") + "Попытка С.Выбрать(Истина); Исключение КонецПопытки; Попытка С.Выбрать(); Исключение Р = ИнформацияОбОшибке().Описание; КонецПопытки; Р = СтрНайти(Р, \"подключитесь заново\") > 0;"), "Да");
        assert_eq!(s.left(), "11 12");
        if bad == Bad::Huge { continue }
        let s = serve(false, How { bad, ..Default::default() }, letters());
        fails(&i, &(pop(s.port, "") + "С.Выбрать(Истина);"), why);
        assert_eq!(s.left(), "11 12");
    }
    // what does not speak the protocol at all
    for (say, imap_) in [("HTTP/1.1 400 Bad\r\n\r\n", true), ("* BYE busy\r\n", true), ("-ERR busy\r\n", false), ("", false), ("\r\n", true)] {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || for c in l.incoming().flatten() { let _ = (&c).write_all(say.as_bytes()); });
        assert!(run(&i, &if imap_ { imap(port, "") } else { pop(port, "") }).is_err());
    }
    assert!(t.elapsed().as_secs() < 100, "{:?}", t.elapsed());
}
#[test]
fn letters_that_are_broken() {
    let b = base();
    let i = b.open("Администратор");
    let whole = letters();
    let mut n = 99u64;
    let mut next = move |to: usize| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n % to as u64) as usize };
    let mut all = vec![vec![], b"\r\n\r\n".to_vec(), vec![0xFF; 1000]];
    for k in 0..300 { let mut b = whole[k % 2].clone(); for _ in 0..1 + next(6) { let at = next(b.len()); match next(3) { 0 => b[at] = next(256) as u8, 1 => b.truncate(at.max(1)), _ => { let to = (at + 40).min(b.len()); b.drain(at..to); if b.is_empty() { b.push(b':') } } } } all.push(b) }
    let count = all.len();
    let show = "Р = 0; Для Каждого М Из С.Выбрать() Цикл Р = Р + 1; Х = М.Тема + М.Отправитель.Адрес + М.ДатаПолучения + М.СтатусРазбора + М.Важность; Для Каждого Т Из М.Тексты Цикл Х = Х + Т.Текст; КонецЦикла; Для Каждого В Из М.Вложения Цикл Х = Х + В.Имя; КонецЦикла; КонецЦикла;";
    for imap_ in [true, false] { let s = serve(imap_, How::default(), all.clone()); is(&i, &(if imap_ { imap(s.port, "") } else { pop(s.port, "") } + show), &count.to_string()); }
}
#[test]
fn a_letter_from_bytes() {
    let b = base();
    let i = b.open("Администратор");
    let f = b.file("a.eml");
    std::fs::write(&f, &letters()[1]).unwrap();
    is(&i, &format!("Д = Новый ДвоичныеДанные(\"{f}\"); М = Новый ИнтернетПочтовоеСообщение; М.УстановитьИсходныеДанные(Д); Р = М.Тема + (М.СтатусРазбора = СтатусРазбораИнтернетПочтовогоСообщения.ОшибокНеОбнаружено) + (Base64Строка(М.ПолучитьИсходныеДанные()) = Base64Строка(Д)) + М.Вложения.Количество(); М.УстановитьИсходныеДанные(ПолучитьДвоичныеДанныеИзСтроки(\"просто текст\")); Р = Р + (М.СтатусРазбора = СтатусРазбораИнтернетПочтовогоСообщения.ОшибокНеОбнаружено);"), "Отчёт за годДаДа3Нет");
    // what we write ourselves is read back; a letter inside goes on as a file
    is(&i, &format!("В = Новый ИнтернетПочтовоеСообщение; В.УстановитьИсходныеДанные(Новый ДвоичныеДанные(\"{f}\")); М = Новый ИнтернетПочтовоеСообщение; М.Отправитель = \"a@example.ru\"; М.ИмяОтправителя = \"Фирма, ООО\"; М.Тема = \"Очень длинная тема письма, которая не помещается в одну строку заголовка\"; М.Тексты.Добавить(\"раз\" + Символы.ПС + \"два\"); М.Вложения.Добавить(ПолучитьДвоичныеДанныеИзСтроки(\"x\"), \"Очень длинное имя файла вложения, тоже в несколько строк.txt\"); М.Вложения.Добавить(ПолучитьДвоичныеДанныеИзСтроки(\"x\"), \"y\").Данные = В.Вложения[2].Данные; К = Новый ИнтернетПочтовоеСообщение; К.УстановитьИсходныеДанные(М.ПолучитьИсходныеДанные()); Р = \"\" + (К.Тема = М.Тема) + К.ИмяОтправителя + К.Тексты[0].Текст + (К.Вложения[0].Имя = М.Вложения[0].Имя) + К.Вложения[1].Данные.Размер() + (К.ИдентификаторСообщения = М.ИдентификаторСообщения);"), "ДаФирма, ОООраз\nдваДа44Да");
}
