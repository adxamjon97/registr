//! Files of PDF: pages, their pictures, stamps, passwords.
mod wire;
use andoza::bsl_text;
use registr::picture::{to_png, Image};
use wire::{base, fails, is};

/// A file as another program could have written it: one page of 200 by 100 points with a grey box, turned as asked.
fn foreign(turn: i32, more: &str) -> Vec<u8> {
    let draw = "0.5 g 2 0 0 2 0 0 cm 0 0 10 10 re f";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        format!("<</Type/Pages/Kids[3 0 R]/Count 1/MediaBox[0 0 200 100]/Rotate {turn}/Resources<<>>>>"),
        format!("<</Type/Page/Parent 2 0 R/Contents 4 0 R{more}>>"),
        format!("<</Length {}>>\nstream\n{draw}\nendstream", draw.len()),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places = vec![];
    for (number, object) in objects.iter().enumerate() {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", number + 1).into_bytes());
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).into_bytes());
    places.iter().for_each(|place| out.extend(format!("{place:010} 00000 n \n").into_bytes()));
    out.extend(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1).into_bytes());
    out
}
/// The colour of a point that is so many millimetres from the left top corner, with 254 dots in an inch: ten in a millimetre.
fn dot(image: &Image, across: usize, down: usize) -> [u8; 3] {
    let at = (down * 10 * image.width as usize + across * 10) * 4;
    image.rgba().unwrap()[at..at + 3].try_into().unwrap()
}
const WHITE: [u8; 3] = [255; 3];
const RED: [u8; 3] = [255, 0, 0];

#[test]
fn a_page_says_its_size_and_becomes_a_picture() {
    let base = base();
    let who = base.open("Администратор");
    let file = base.file("чужой.pdf");
    std::fs::write(&file, foreign(90, "/CropBox[0 0 200 90]")).unwrap();
    is(&who, &bsl_text! {
        |Документ = Новый ДокументPDF;
        |Документ.Прочитать("ФАЙЛ");
        |Страница = Документ.Страницы[0];
        |Р = "" + Документ.КоличествоСтраниц() + " " + Страница.Номер + " " + Страница.Ширина + "x" + Страница.Высота
        |  + " " + Страница.Ориентация + " " + Страница.ПолеСверху + " " + ТипЗнч(Страница);
    }.replace("ФАЙЛ", &file), "1 1 70,56x31,75 90 3,53 СтраницаPDF");
    let picture = base.file("страница.png");
    is(&who, &bsl_text! {
        |Документ = Новый PDFDocument;
        |Документ.Read("ФАЙЛ");
        |Для Каждого Страница Из Документ.Pages Цикл
        |  Картинка = Страница.ПолучитьКартинку(254);
        |КонецЦикла;
        |Картинка.Записать("КАРТИНКА");
        |Р = "" + Картинка.Ширина() + "x" + Картинка.Высота();
    }.replace("ФАЙЛ", &file).replace("КАРТИНКА", &picture), "317x705");
    let image = Image::read(picture.as_ref()).unwrap();
    // the left bottom corner has come to the left top one
    assert_eq!((dot(&image, 3, 3)[0].abs_diff(128) < 3, dot(&image, 20, 3), dot(&image, 3, 20)), (true, WHITE, WHITE));
}
/// What `БСП` does with scanned pages, and a page that is turned.
#[test]
fn a_picture_is_put_on_a_page() {
    let base = base();
    let who = base.open("Администратор");
    let (file, red) = (base.file("чужой.pdf"), base.file("красная.png"));
    std::fs::write(&red, to_png(2, 1, &[RED, RED].concat())).unwrap();
    for turn in [0, 90, 180, 270] {
        std::fs::write(&file, foreign(turn, "")).unwrap();
        is(&who, &bsl_text! {
            |Документ = Новый ДокументPDF();
            |Документ.Прочитать("ФАЙЛ");
            |Описание = Новый ОписаниеОтображаемогоОбъектаPDF;
            |Описание.Имя = "Штамп";
            |Описание.Объект = Новый Картинка("КАРТИНКА");
            |Описание.НомерСтраницы = 1;
            |Описание.Лево = 20;
            |Описание.Верх = 10;
            |Описание.Ширина = 10;
            |Документ.ДобавитьОтображаемыйОбъект(Описание);
            |Поток = Новый ПотокВПамяти;
            |Документ.Записать(Поток);
            |Второй = Новый ДокументPDF;
            |Второй.Прочитать(Поток);
            |Второй.Страницы[0].ПолучитьКартинку(254).Записать("ФАЙЛ.png");
            |Р = Второй.КоличествоСтраниц();
        }.replace("ФАЙЛ", &file).replace("КАРТИНКА", &red), "1");
        let image = Image::read(format!("{file}.png").as_ref()).unwrap();
        // 10 by 5 millimetres, the height comes from the shape of the picture
        let found = [(21, 11), (29, 14), (18, 12), (32, 12), (25, 8), (25, 17)].map(|(across, down)| dot(&image, across, down));
        assert_eq!(found, [RED, RED, WHITE, WHITE, WHITE, WHITE], "a page turned by {turn}");
    }
}
#[test]
fn a_table_is_put_on_our_own_page() {
    let base = base();
    let who = base.open("Администратор");
    let file = base.file("свой.pdf");
    is(&who, &bsl_text! {
        |Лист = Новый ТабличныйДокумент;
        |Лист.Область(1, 1).Текст = "Накладная";
        |Поток = Новый ПотокВПамяти;
        |Лист.Записать(Поток, ТипФайлаТабличногоДокумента.PDF);
        |Документ = Новый ДокументPDF;
        |Документ.Прочитать(Поток);
        |Штамп = Новый ТабличныйДокумент;
        |Штамп.Область(1, 1).Текст = "Оплачено";
        |Штамп.Область(1, 1).ЦветФона = Новый Цвет(255, 0, 0);
        |Описание = Новый ОписаниеОтображаемогоОбъектаPDF;
        |Описание.Объект = Штамп;
        |Описание.Лево = 100;
        |Описание.Верх = 100;
        |Описание.Ширина = 60;
        |Документ.ДобавитьОтображаемыйОбъект(Описание);
        |Документ.Записать("ФАЙЛ", , ТипФайлаДокументаPDF.PDF);
        |Документ.Страницы.Получить(0).ПолучитьКартинку(254).Записать("ФАЙЛ.png");
        |Р = Окр(Документ.Страницы[0].Ширина);
    }.replace("ФАЙЛ", &file), "210");
    let image = Image::read(format!("{file}.png").as_ref()).unwrap();
    let reds = image.rgba().unwrap().chunks_exact(4).filter(|dot| dot[..3] == RED).count();
    assert!(reds > 1000, "{reds}");
}
#[test]
fn a_password_closes_a_file_and_opens_it() {
    let base = base();
    let who = base.open("Администратор");
    let file = base.file("закрытый.pdf");
    std::fs::write(&file, foreign(0, "")).unwrap();
    is(&who, &bsl_text! {
        |Документ = Новый ДокументPDF;
        |Документ.Прочитать("ФАЙЛ");
        |Документ.Записать("ФАЙЛ", "ключ-1");
        |Документ.Прочитать("ФАЙЛ", "ключ-1");
        |Документ.Записать("ФАЙЛ.open");
        |Документ = Новый ДокументPDF;
        |Документ.Прочитать("ФАЙЛ.open");
        |Р = Документ.КоличествоСтраниц();
    }.replace("ФАЙЛ", &file), "1");
    let read = |rest: &str| format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\"{rest});");
    fails(&who, &read(""), "нужен пароль");
    fails(&who, &read(", \"нет\""), "Неверный пароль");
}
#[test]
fn what_is_no_document_is_said_so() {
    let base = base();
    let who = base.open("Администратор");
    let file = base.file("не.pdf");
    std::fs::write(&file, "не документ").unwrap();
    fails(&who, &format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\");"), "не документ PDF");
    fails(&who, "Документ = Новый ДокументPDF; Документ.Записать(Новый ПотокВПамяти);", "сначала прочитайте");
    std::fs::write(&file, foreign(0, "")).unwrap();
    fails(&who, &format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\"); Описание = Новый ОписаниеОтображаемогоОбъектаPDF; Описание.НомерСтраницы = 2; Документ.ДобавитьОтображаемыйОбъект(Описание);"), "нет страницы 2");
    fails(&who, &format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\"); Документ.Страницы[0].ПолучитьКартинку(0);"), "от 1 до 1200");
    // a damaged file is an error and not a fall
    let whole = foreign(0, "");
    for cut in (0..whole.len()).step_by(7) {
        std::fs::write(&file, &whole[..cut]).unwrap();
        let _ = wire::run(&who, &format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\"); Р = Документ.Страницы[0].ПолучитьКартинку().Ширина();"));
    }
}
/// Our own XLSX goes through LibreOffice. Where it is not installed there is nothing to try.
#[test]
fn a_book_of_excel_is_read_as_pages() {
    // Wine sees the program of Linux beside it and cannot run it
    if cfg!(windows) || !["/usr/bin/soffice", "/usr/local/bin/soffice"].iter().any(|path| std::path::Path::new(path).is_file()) { return }
    let base = base();
    let who = base.open("Администратор");
    let file = base.file("книга.xlsx");
    is(&who, &bsl_text! {
        |Лист = Новый ТабличныйДокумент;
        |Лист.Область(1, 1).Текст = "Накладная";
        |Лист.Записать("ФАЙЛ");
        |Документ = Новый ДокументPDF;
        |Документ.Прочитать("ФАЙЛ");
        |Документ.Страницы[0].ПолучитьКартинку().Записать("ФАЙЛ.png");
        |Р = Документ.КоличествоСтраниц();
    }.replace("ФАЙЛ", &file), "1");
    let image = Image::read(format!("{file}.png").as_ref()).unwrap();
    assert!(image.rgba().unwrap().chunks_exact(4).any(|dot| dot[0] < 100), "the page is empty");
    std::fs::write(&file, [b"PK\x03\x04".as_slice(), b"word/document"].concat()).unwrap();
    fails(&who, &format!("Документ = Новый ДокументPDF; Документ.Прочитать(\"{file}\");"), "LibreOffice не смог");
}
