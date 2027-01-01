//! Signatures of E-IMZO with a stand-in of the program. One test: its address is a variable of the whole process.
use registr::interp::Interp;
use registr::signing::Line;
use registr::value::Value;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn frame(line: &mut TcpStream) -> Option<String> {
    let mut head = [0; 2];
    line.read_exact(&mut head).ok()?;
    assert!(head[1] & 0x80 != 0, "a client masks what it sends");
    let size = match head[1] & 0x7f {
        126 => { let mut long = [0; 2]; line.read_exact(&mut long).ok()?; u16::from_be_bytes(long) as usize }
        size => size as usize,
    };
    let (mut mask, mut body) = ([0; 4], vec![0; size]);
    line.read_exact(&mut mask).ok()?;
    line.read_exact(&mut body).ok()?;
    body.iter_mut().zip(mask.iter().cycle()).for_each(|(byte, key)| *byte ^= key);
    String::from_utf8(body).ok()
}

fn answer(line: &mut TcpStream, text: &str) {
    // in two parts with a ping between them, as a server may do
    let (first, last) = text.as_bytes().split_at(text.len() / 2);
    for (kind, part) in [(1u8, first), (0x89, &b"?"[..]), (0x80, last)] {
        let mut all = vec![kind, 126];
        if part.len() < 126 { all[1] = part.len() as u8 } else { all.extend((part.len() as u16).to_be_bytes()) }
        all.extend(part);
        line.write_all(&all).unwrap();
    }
}

fn program() -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap().to_string();
    std::thread::spawn(move || for line in server.incoming().flatten() {
        let mut line = line;
        let (mut head, mut byte) = (vec![], [0]);
        while !head.ends_with(b"\r\n\r\n") { if line.read_exact(&mut byte).is_err() { break } head.push(byte[0]) }
        let head = String::from_utf8(head).unwrap();
        let Some(key) = head.lines().find_map(|row| row.strip_prefix("Sec-WebSocket-Key: ")) else { continue };
        let accept = registr::signing::accept(key);
        write!(line, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").unwrap();
        let mut is_admitted = false;
        while let Some(question) = frame(&mut line) {
            if question == "?" { continue }
            let told = if question.contains("\"apikey\"") { is_admitted = question.contains(r#"["localhost","KEY"]"#); if is_admitted { r#"{"success":true}"#.to_string() } else { r#"{"success":false,"reason":"API-KEY"}"#.into() } }
                else if !is_admitted { r#"{"success":false,"reason":"no key"}"#.into() }
                else if question.contains("list_all_certificates") { r#"{"success":true,"certificates":[{"disk":"/","path":"DSKEYS","name":"DS1","alias":"cn=namuna direktor,o=Namuna MCHJ,uid=111111111,1.2.860.3.16.1.1=300000001,1.2.860.3.16.1.2=30000000000001,serialnumber=7b,validfrom=2025.10.14 10:00:00,validto=2027.10.14 23:59:59"}]}"#.into() }
                else if question.contains("load_key") { if question.contains(r#"["/","DSKEYS","DS1","cn=namuna"#) { r#"{"success":true,"keyId":"k1"}"#.into() } else { r#"{"success":false,"reason":"wrong password"}"#.into() } }
                else { format!(r#"{{"success":true,"pkcs7_64":"{}","signature_hex":"0a","signer_serial_number":"7b"}}"#, if question.contains(r#""0YI=","k1","no""#) { "INSIDE" } else if question.contains(r#""yes""#) { "APART" } else { "?" }) };
            answer(&mut line, &told);
            // the answer to the ping
            assert_eq!(frame(&mut line).as_deref(), Some("?"), "a ping is answered");
        }
    });
    address
}

#[test]
fn a_key_signs_and_its_password_is_not_asked_here() {
    let interp = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), ":memory:").unwrap();
    let run = |text: &str| interp.call_export("Код.Пуск", vec![Value::str(text)]).map_err(|error| error.to_string()).and_then(|value| interp.text(&value).map_err(|error| error.to_string()));
    // SAFETY: this is the only test of the process
    unsafe { std::env::set_var("REGISTR_EIMZO_ADDRESS", program()) };
    let key = "К = ПолучитьКлючиЭИмзо(\"localhost=KEY\")[0]; ";
    assert_eq!(run(&format!("{key}Р = К.Владелец + \"/\" + К.Организация + \"/\" + К.ИНН + \"/\" + К.ПИНФЛ + \"/\" + Формат(К.ДействуетДо, \"ДФ=yyyy-MM-dd\");")).as_deref(), Ok("NAMUNA DIREKTOR/Namuna MCHJ/300000001/30000000000001/2027-10-14"));
    assert_eq!(run(&format!("{key}Р = ПодписатьЭИмзо(К, \"т\", , \"localhost=KEY\"); Р = Р.Подпись + Р.ЗначениеПодписи + Р.СерийныйНомер;")).as_deref(), Ok("INSIDE0a7b"), "a string goes as UTF-8");
    assert_eq!(run(&format!("{key}Р = ПодписатьЭИмзо(К, ПолучитьДвоичныеДанныеИзСтроки(\"т\"), Истина, \"localhost=KEY\").Подпись;")).as_deref(), Ok("APART"));
    assert_eq!(run(&format!("{key}Список = Новый Массив(); Список.Добавить(\"т\"); Список.Добавить(\"т\"); Р = ПодписатьЭИмзо(К, Список, , \"localhost=KEY\"); Р = Р[0].Подпись + Р[1].Подпись;")).as_deref(), Ok("INSIDEINSIDE"), "many by one password");
    assert!(run(&format!("{key}К.Имя = \"DS2\"; Р = ПодписатьЭИмзо(К, \"т\", , \"localhost=KEY\");")).is_err_and(|why| why.contains("wrong password")), "the reason of E-IMZO is told");
    assert!(run("Р = ПолучитьКлючиЭИмзо();").is_err_and(|why| why.contains("no key")), "without the key of access");
    assert!(run("Р = ПодписатьЭИмзо(\"ключ\", \"т\");").is_err(), "a key is a structure");
    assert!(Line::open("192.0.2.1:64646").is_err_and(|why| why.contains("только на этом компьютере")), "no other computer is asked");
    unsafe { std::env::set_var("REGISTR_EIMZO_ADDRESS", "127.0.0.1:1") };
    assert!(run("Р = ПолучитьКлючиЭИмзо();").is_err_and(|why| why.contains("не запущена")));
}
