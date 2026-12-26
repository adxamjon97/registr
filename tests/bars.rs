//! Bar codes and receipts from the language.
use registr::interp::Interp;
use registr::objects::Obj;
use registr::sheet::sheet;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn base() -> Interp { Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), ":memory:").unwrap() }
fn run(i: &Interp, text: &str) -> Result<Value, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map_err(|x| x.to_string()) }
fn is(i: &Interp, text: &str, want: &str) { let v = run(i, text).unwrap_or_else(|x| panic!("{text}\n{x}")); assert_eq!(i.text(&v).unwrap().replace('\u{a0}', ""), want, "{text}") }
fn doc(i: &Interp, text: &str) -> Rc<Obj> { match run(i, text).unwrap_or_else(|x| panic!("{text}\n{x}")) { Value::Obj(o) => o, _ => panic!("no document") } }

#[test]
fn a_bar_code_is_a_picture_and_stays_sharp_on_a_document() {
    let i = base();
    is(&i, r#"К = НарисоватьШтрихкод("EAN13", "590123412345", Новый Структура("Модуль, Высота", 2, 40)); С = К.Размер(); Р = "" + ТипЗнч(К) + " " + К.Формат() + " " + С.Ширина + "x" + С.Высота;"#, "Картинка PNG 226x104");
    is(&i, r#"Р = DrawBarcode("QR", "A", Новый Структура("Модуль, Поля, Коррекция", 1, Ложь, "L")).Размер().Ширина;"#, "21");
    let x = run(&i, r#"Р = НарисоватьШтрихкод("QR", "A", Новый Структура("Цвет", 1));"#).unwrap_err();
    assert!(x.contains("«Цвет»") && x.contains("Коррекция"), "{x}");
    // a copy through the temporary storage is still a bar code
    let o = doc(&i, r#"
        Т = Новый ТабличныйДокумент; Т.Область("R1C1").Текст = "Товар"; Т.Область("R1C1").ВысотаСтроки = 150;
        Рис = Т.Рисунки.Добавить(ТипРисункаТабличногоДокумента.Картинка);
        Рис.Картинка = НарисоватьШтрихкод("QR", "https://example.org/чек");
        Мм = 25.4 / 96; Рис.Лево = 10 * Мм; Рис.Верх = 20 * Мм; Рис.Ширина = 66 * Мм; Рис.Высота = 66 * Мм;
        Р = ПолучитьИзВременногоХранилища(ПоместитьВоВременноеХранилище(Т));"#);
    let s = sheet(&o).unwrap();
    let d = s.data.borrow().pictures[0].image.as_ref().unwrap().bars().unwrap().clone();
    assert_eq!(d.wide, 33.0);
    // 33 modules on 66 pixels, two dots in each: every one has its colour to the edge
    let c = registr::pdf::canvas(s, None).unwrap();
    let on = |x: f32, y: f32| { let at = |v: f32| ((v + 8.0) * 2.0) as usize; c.pixels[(at(y) * c.width + at(x)) * 3] };
    for y in 0..132 { for x in 0..132 {
        let (mx, my) = (x as f32 / 4.0, y as f32 / 4.0);
        let dark = d.boxes.iter().any(|b| mx >= b[0] && mx < b[0] + b[2] && my >= b[1] && my < b[1] + b[3]);
        assert_eq!(on(10.0 + x as f32 / 2.0, 20.0 + y as f32 / 2.0), if dark { 0 } else { 255 }, "{x} {y}");
    } }
    // no pixels in the PDF
    let pdf = registr::sheet_out::save_sheet(s, "PDF", "").unwrap();
    assert!(!pdf.windows(14).any(|w| w == b"/Subtype/Image"));
}
/// A printer that keeps what it is sent.
fn printer() -> (String, std::thread::JoinHandle<Vec<u8>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap().to_string();
    (at, std::thread::spawn(move || { use std::io::{Read, Write}; let mut s = l.accept().unwrap().0; let _ = s.write_all(&[0x12]); let mut b = vec![]; s.read_to_end(&mut b).unwrap(); b }))
}
/// Rows of dots of the pictures in a receipt, and the rest of it.
fn dots(b: &[u8]) -> (Vec<Vec<bool>>, Vec<u8>) {
    let (mut rows, mut rest, mut at) = (vec![], vec![], 0);
    while at < b.len() {
        if !b[at..].starts_with(&[0x1D, b'v', b'0', 0]) { rest.push(b[at]); at += 1; continue }
        let n = |k: usize| b[at + k] as usize + b[at + k + 1] as usize * 256;
        let (w, h) = (n(4), n(6));
        at += 8;
        for r in b[at..at + w * h].chunks(w) { rows.push(r.iter().flat_map(|x| (0..8).map(move |k| x >> (7 - k) & 1 == 1)).collect()) }
        at += w * h;
    }
    (rows, rest)
}
#[test]
fn a_receipt_goes_to_a_printer_of_the_network() {
    let i = base();
    let (at, far) = printer();
    is(&i, &format!(r#"
        Чек = Новый ПринтерЧеков("{at}", 58);
        Чек.ДобавитьСтроку("Магазин", ГоризонтальноеПоложение.Центр, Истина, 2);
        Чек.ДобавитьКолонки("Чай", 12000);
        Чек.ДобавитьЛинию();
        Чек.ДобавитьШтрихкод("QR", "https://example.org", Новый Структура("Модуль", 4));
        Чек.ОткрытьЯщик();
        Чек.Отрезать();
        Чек.Отправить();
        Р = "" + ТипЗнч(Чек) + " " + Чек.ПолучитьДвоичныеДанные().Размер();"#), "Принтер чеков 5");
    let b = far.join().unwrap();
    let (rows, rest) = dots(&b);
    // the sign, the money at the end of 32 letters, a line, a drawer and a knife
    let mut want = b"\x1B@\x1Bt\x11\x1Ba\x01\x1BE\x01\x1D!\x11".to_vec();
    want.extend([0x8C, 0xA0, 0xA3, 0xA0, 0xA7, 0xA8, 0xAD, b'\n']);
    want.extend(b"\x1Ba\0\x1BE\0\x1D!\0");
    want.extend([0x97, 0xA0, 0xA9]);
    want.extend([b' '; 23]);
    want.extend(b"12 000\n\x1Ba\0\x1BE\0\x1D!\0--------------------------------\n\x1Ba\0\x1Bp\0\x19\xFA\x1DVB\0");
    assert_eq!(rest, want, "{:?}", String::from_utf8_lossy(&rest));
    // the code stands in the middle, 4 dots in a module
    let g = registr::barcode::qr("https://example.org", registr::barcode::Level::M).unwrap();
    let side = (g.side + 8) * 4;
    assert_eq!((rows.len(), rows[0].len()), (side, 384));
    for y in 0..g.side { for x in 0..g.side { assert_eq!(rows[(y + 4) * 4 + 1][(384 - side) / 2 + (x + 4) * 4 + 1], g.on[y * g.side + x], "{x} {y}") } }
}
#[test]
fn a_document_is_printed_on_the_paper_of_receipts() {
    let i = base();
    let (at, far) = printer();
    // a frame wider than the paper: its right line is seen; under it a picture of its own height
    run(&i, &format!(r#"
        Т = Новый ТабличныйДокумент;
        Для К = 1 По 10 Цикл Т.Область(1, К).ШиринаКолонки = 10; КонецЦикла;
        Л = Новый Линия(ТипЛинииЯчейкиТабличногоДокумента.Сплошная, 1);
        О = Т.Область("R1C1:R1C10"); Т.Область("R1C1").Текст = "Қаҳва"; О.ВысотаСтроки = 30; О.Обвести(Л, Л, Л, Л);
        Рис = Т.Рисунки.Добавить(ТипРисункаТабличногоДокумента.Картинка); Рис.Картинка = НарисоватьШтрихкод("DataMatrix", "123456", Новый Структура("Поля", Ложь));
        Мм = 25.4 / 96; Рис.Лево = 0; Рис.Верх = 50 * Мм; Рис.Ширина = 100 * Мм; Рис.Высота = 100 * Мм;
        Чек = Новый ПринтерЧеков("{at}"); Чек.ДобавитьТабличныйДокумент(Т); Чек.Отправить();"#)).unwrap();
    let (rows, _) = dots(&far.join().unwrap());
    // 700 pixels on 576 dots
    assert!((rows.len() as i32 - (151.0f32 * 576.0 / 701.0) as i32).abs() <= 1, "{}", rows.len());
    assert!(rows[0].iter().filter(|x| **x).count() > 570, "{}", rows[0].iter().filter(|x| **x).count());
    let ink: Vec<usize> = (0..576).filter(|x| rows[10][*x]).collect();
    assert!(ink[0] == 0 && ink[ink.len() - 1] >= 574, "{ink:?}");
    // the solid side of the code goes down to its end
    let k = 576.0 / 701.0;
    for y in 52..149 { assert!(rows[(y as f32 * k) as usize][(5.0 * k) as usize], "{y}") }
    let x = run(&i, r#"Чек = Новый ПринтерЧеков("x:1", 70);"#).unwrap_err();
    assert!(x.contains("58 или 80"), "{x}");
    assert!(run(&i, r#"Чек = Новый ПринтерЧеков("x:1", 58); Чек.ДобавитьШтрихкод("Code39", "ОЧЕНЬ");"#).is_err());
    let x = run(&i, r#"Чек = Новый ПринтерЧеков("x:1", 58); Чек.ДобавитьШтрихкод("Code39", "0123456789012345678901234567890123456789");"#).unwrap_err();
    assert!(x.contains("не помещается"), "{x}");
}
/// The file of a USB printer is no port and only takes bytes.
#[cfg(unix)]
#[test]
fn a_receipt_goes_to_a_file_of_a_device() {
    let i = base();
    let f = std::env::temp_dir().join(format!("registr-lp-{}", std::process::id()));
    std::fs::write(&f, "").unwrap();
    run(&i, &format!(r#"Чек = Новый ПринтерЧеков("{}", 80, "windows-1251", , 6); Чек.ДобавитьСтроку("Ї", , , 1); Чек.Отправить();"#, f.display())).unwrap();
    let b = std::fs::read(&f).unwrap();
    std::fs::remove_file(&f).unwrap();
    assert_eq!(b, b"\x1B@\x1Bt\x06\x1Ba\0\x1BE\0\x1D!\0\xAF\n");
    let x = run(&i, r#"Чек = Новый ПринтерЧеков("/dev/net-takogo"); Чек.Отправить();"#).unwrap_err();
    assert!(x.contains("не найдено"), "{x}");
}
