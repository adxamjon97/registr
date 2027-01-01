//! Devices that the window has set up, from the language. One test: the folder of the settings is a variable of the whole process.
use registr::devices::{Devices, LabelPrinter, Language, Link, Place, ReceiptPrinter, Scales};
use registr::interp::Interp;
use registr::value::Value;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread::JoinHandle;

fn run(interp: &Interp, text: &str) -> Result<String, String> {
    let value = interp.call_export("Код.Пуск", vec![Value::str(text)]).map_err(|error| error.to_string())?;
    interp.text(&value).map_err(|error| error.to_string())
}

/// A printer that gives back what it was sent.
fn printer() -> (Place, JoinHandle<Vec<u8>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap().to_string();
    let sent = std::thread::spawn(move || { let mut all = vec![]; server.accept().unwrap().0.read_to_end(&mut all).unwrap(); all });
    (Place { link: Link::Net, address, speed: 9600 }, sent)
}

#[test]
fn set_up_devices_need_no_address_in_code() {
    let folder = std::env::temp_dir().join(format!("registr-devices-language-{}", std::process::id()));
    // SAFETY: this is the only test of the process
    unsafe { std::env::set_var("REGISTR_AGENT_HOME", &folder) };
    let interp = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), ":memory:").unwrap();
    for text in ["Чек = Новый ПринтерЧеков();", "Чек = Новый ПринтерЧеков(\"Кухня\");", "Чек = Новый ПринтерЧеков(\"Бар\");", "Этикетка = Новый ПринтерЭтикеток();", "Р = ПолучитьВесСВесов();"] {
        assert!(run(&interp, text).is_err_and(|error| error.contains("«Устройства»")), "{text}: the message says where to set it up");
    }

    let ((receipt_place, receipt), (kitchen_place, kitchen), (label_place, label), scales) = (printer(), printer(), printer(), TcpListener::bind("127.0.0.1:0").unwrap());
    let scales_place = Place { link: Link::Net, address: scales.local_addr().unwrap().to_string(), speed: 9600 };
    Devices {
        receipt: Some(ReceiptPrinter { place: receipt_place, paper: 58, is_cut: false, ..ReceiptPrinter::default() }),
        kitchen: Some(ReceiptPrinter { place: kitchen_place, letters: registr::devices::Letters::Dos, ..ReceiptPrinter::default() }),
        label: Some(LabelPrinter { place: label_place, language: Language::Zpl, ..LabelPrinter::default() }),
        scales: Some(Scales { place: scales_place, prefix: 22, ..Scales::default() }),
        ..Devices::default()
    }.save(&folder).unwrap();

    run(&interp, r#"Чек = Новый ПринтерЧеков(); Чек.ДобавитьСтроку("Чай"); Чек.Отрезать(); Чек.ОткрытьЯщик(); Чек.Отправить();"#).unwrap();
    let sent = receipt.join().unwrap();
    assert!(sent.starts_with(&[0x1B, b'@']) && sent.ends_with(&[0x1B, b'p', 0, 25, 250]), "the drawer opens");
    assert!(!sent.windows(3).any(|bytes| bytes == [0x1D, b'V', 66]), "this printer has no knife");

    run(&interp, r#"Заказ = Новый ПринтерЧеков("Кухня"); Заказ.ДобавитьСтроку("Soup"); Заказ.Отправить();"#).unwrap();
    assert!(kitchen.join().unwrap().windows(4).any(|bytes| bytes == b"Soup"), "an order goes to the printer of the kitchen");

    run(&interp, r#"Этикетка = Новый LabelPrinter(); Этикетка.ДобавитьСтроку("Чай", Истина, 2); Этикетка.ДобавитьШтрихкод("QR", "чай"); Этикетка.Отправить(2);"#).unwrap();
    let sent = String::from_utf8(label.join().unwrap()).unwrap();
    assert!(sent.starts_with("^XA^PW") && sent.ends_with("^PQ2^XZ\r\n"), "two labels in ZPL");

    let device = std::thread::spawn(move || scales.accept().unwrap().0.write_all(b"US,NT,+  0.900kg\r\nST,NT,+  1.200kg\r\n").unwrap());
    assert_eq!(run(&interp, "Р = ПолучитьВесСВесов();").as_deref(), Ok("1,2"), "the weight that stands still");
    device.join().unwrap();
    assert_eq!(run(&interp, r#"Р = РазобратьВесовойШтрихкод("2100123012459") = Неопределено;"#).as_deref(), Ok("Да"), "labels here begin with 22");

    run(&interp, r#"
        Строки = Новый ТаблицаЗначений(); Строки.Колонки.Добавить("Товар"); Строки.Колонки.Добавить("Сумма");
        Строка = Строки.Добавить(); Строка.Товар = "Чай"; Строка.Сумма = 15000;
        ПоказатьПокупателю(Строки, "15 000", "https://example.ru/pay");"#).unwrap();
    let bill = interp.bill().unwrap();
    assert_eq!((bill.lines[0].0.as_str(), bill.total.as_str(), bill.code.as_str()), ("Чай", "15 000", "https://example.ru/pay"), "the customer sees the bill");
    run(&interp, "ПоказатьПокупателю();").unwrap();
    assert!(interp.bill().is_none(), "the screen is free again");
    assert!(run(&interp, "ПоказатьПокупателю(5);").is_err(), "a number is no list");
    std::fs::remove_dir_all(&folder).unwrap();
}
