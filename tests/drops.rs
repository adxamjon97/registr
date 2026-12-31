//! Files dropped onto elements of a form, files that go to the server with handlers, and pictures that are drawn.
use andoza::bsl_text;
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::picture::Image;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema"><ChildItems>
<Table name="Вложения" id="1"><DataPath>Вложения</DataPath><EnableDrag>true</EnableDrag><FileDragMode>AsFile</FileDragMode><Events><Event name="DragCheck">Можно</Event><Event name="Drag">Принять</Event></Events>
<ChildItems><InputField name="ВложенияИмя" id="2"><DataPath>Вложения.Имя</DataPath></InputField></ChildItems></Table>
<UsualGroup name="Группа" id="3"><Events><Event name="Drag">ПринятьСсылку</Event></Events><ChildItems><InputField name="Сказано" id="4"><DataPath>Сказано</DataPath></InputField></ChildItems></UsualGroup>
<InputField name="Рядом" id="5"><DataPath>Сказано</DataPath></InputField>
<Table name="Закрыта" id="6"><DataPath>Вложения</DataPath><EnableDrag>false</EnableDrag><Events><Event name="Drag">Принять</Event></Events></Table>
</ChildItems><Attributes><Attribute name="Вложения" id="1"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns><Column name="Имя" id="1"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute>
<Attribute name="Сказано" id="2"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes></Form>"#;
const MODULE: &str = bsl_text! {
    |
    |&НаКлиенте
    |Процедура Можно(Элемент, ПараметрыПеретаскивания, СтандартнаяОбработка, Строка, Поле)
    |  СтандартнаяОбработка = Ложь;
    |  Если ТипЗнч(ПараметрыПеретаскивания.Значение) = Тип("Файл") И ПараметрыПеретаскивания.Значение.Расширение = ".exe" Тогда ПараметрыПеретаскивания.Действие = ДействиеПеретаскивания.Отмена КонецЕсли;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Принять(Элемент, ПараметрыПеретаскивания, СтандартнаяОбработка, Строка, Поле)
    |  Файлы = ПараметрыПеретаскивания.Значение;
    |  Если ТипЗнч(Файлы) <> Тип("Массив") Тогда Ф = Файлы; Файлы = Новый Массив; Файлы.Добавить(Ф) КонецЕсли;
    |  Для Каждого Ф Из Файлы Цикл Вложения.Добавить().Имя = Ф.Имя КонецЦикла;
    |  Сказано = Элемент.Имя + ?(Поле = Неопределено, "", Поле.Имя) + Строка + " " + ПараметрыПеретаскивания.Действие + " " + Элемент.СпособПеретаскиванияФайлов;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура ПринятьСсылку(Элемент, ПараметрыПеретаскивания, СтандартнаяОбработка)
    |  С = ПараметрыПеретаскивания.Значение;
    |  Сказано = "" + (ТипЗнч(С) = Тип("СсылкаНаФайл")) + С.Имя + С.Файл.Размер();
    |  НачатьПомещениеФайлаНаСервер(Новый ОписаниеОповещения("Помещен", ЭтотОбъект, "!"), Новый ОписаниеОповещения("Ход", ЭтотОбъект), Новый ОписаниеОповещения("Начало", ЭтотОбъект), , С, УникальныйИдентификатор);
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Начало(Файл, Отказ, Ещё) Экспорт
    |  Сказано = Сказано + "|" + Файл.Имя; Отказ = Файл.Расширение = ".exe";
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Ход(Файл, Сколько, Отказ, Ещё) Экспорт
    |  Сказано = Сказано + "|" + Сколько;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Помещен(Описание, Ещё) Экспорт
    |  Сказано = Сказано + "|" + ?(Описание.ПомещениеФайлаОтменено, "отменено", ПолучитьИзВременногоХранилища(Описание.Адрес).Размер()) + Ещё;
    |КонецПроцедуры
    |
};
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn put(p: PathBuf, t: &[u8]) -> PathBuf { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, t).unwrap(); p }

#[test]
fn files_are_dropped_onto_a_form() {
    let d = Folder(std::env::temp_dir().join(format!("registr-drops-{}", std::process::id())));
    fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let (p, t) = (e.path(), b.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } } }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d.0);
    put(d.0.join("CommonForms/Файлы/Ext/Form.xml"), FORM.as_bytes());
    put(d.0.join("CommonForms/Файлы/Ext/Form/Module.bsl"), MODULE.as_bytes());
    let (a, b, bad) = (put(d.0.join("f/а.txt"), b"12345"), put(d.0.join("f/б.txt"), b"1"), put(d.0.join("f/в.exe"), b"1"));
    let i = Interp::open(&d.0, ":memory:").unwrap();
    let o: Rc<Obj> = i.create_form("ОбщаяФорма.Файлы", &Value::Undefined).unwrap().unwrap();
    let at = |n: &str| form(&o).items.borrow().iter().position(|x| x.name == n).unwrap();
    let said = || i.text(&i.get(&Value::Obj(o.clone()), "сказано").unwrap()).unwrap();
    let rows = || i.count_rows(&o, at("Вложения")).unwrap();
    // a column belongs to its table, a field to the group around it; a table that does not allow it takes nothing
    assert_eq!(["Вложения", "ВложенияИмя", "Группа", "Сказано", "Рядом", "Закрыта"].map(|n| i.takes_files(&o, at(n))), [Some(at("Вложения")), Some(at("Вложения")), Some(at("Группа")), Some(at("Группа")), None, None]);
    assert!(i.drop_files(&o, at("Вложения"), None, None, &[&a, &b]).unwrap());
    assert_eq!((rows(), said().as_str()), (2, "Вложения Копирование КакФайл"));
    assert!(i.drop_files(&o, at("Вложения"), Some(1), Some(at("ВложенияИмя")), &[&a]).unwrap());
    assert_eq!((rows(), said().as_str()), (3, "ВложенияВложенияИмя1 Копирование КакФайл"));
    assert!(!i.drop_files(&o, at("Вложения"), None, None, &[&bad]).unwrap() && rows() == 3);
    // `СсылкаНаФайл` goes to the server, handlers see it
    assert!(i.drop_files(&o, at("Группа"), None, None, &[&a]).unwrap());
    i.ended_all().unwrap();
    assert_eq!(said(), "Даа.txt5|а.txt|100|5!");
    i.drop_files(&o, at("Группа"), None, None, &[&bad]).unwrap();
    assert_eq!(said(), "Дав.exe1|в.exe|отменено!");
    i.asks.borrow_mut().retain(|a| !matches!(a, Ask::Open(_)));
    assert!(i.asks.borrow().is_empty());
}
/// Red on the left, blue on the right: 16 by 8, plain and progressive.
const JPEG: [&str; 2] = ["/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wAARCAAIABADAREAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD5Dr8LP9VDg6/3QP8ACc//2Q==", "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wgARCAAIABADAREAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAABQf/xAAVAQEBAAAAAAAAAAAAAAAAAAAIBv/aAAwDAQACEAMQAAABkMKqgXQE/wD/xAAUEAEAAAAAAAAAAAAAAAAAAAAQ/9oACAEBAAEFAj//xAAUEQEAAAAAAAAAAAAAAAAAAAAQ/9oACAEDAQE/AT//xAAUEQEAAAAAAAAAAAAAAAAAAAAQ/9oACAECAQE/AT//xAAUEAEAAAAAAAAAAAAAAAAAAAAQ/9oACAEBAAY/Aj//xAAUEAEAAAAAAAAAAAAAAAAAAAAQ/9oACAEBAAE/IT//2gAMAwEAAgADAAAAEAP/xAAUEQEAAAAAAAAAAAAAAAAAAAAQ/9oACAEDAQE/ED//xAAUEQEAAAAAAAAAAAAAAAAAAAAQ/9oACAECAQE/ED//xAAUEAEAAAAAAAAAAAAAAAAAAAAQ/9oACAEBAAE/ED//2Q=="];
#[test]
fn a_jpeg_has_pixels() {
    for t in JPEG {
        let b = registr::picture::unbase64(t).unwrap();
        let p = Image::new(b.to_vec()).unwrap();
        let px = p.rgba().unwrap();
        let near = |at: usize, c: [u8; 4]| px[at * 4..at * 4 + 4].iter().zip(c).all(|(a, b)| a.abs_diff(b) < 12);
        assert!((p.width, p.height, px.len()) == (16, 8, 512) && near(17, [200, 30, 30, 255]) && near(30, [20, 60, 220, 255]), "{:?} {:?}", &px[68..72], &px[120..124]);
        // a file that is cut off does not stop the window
        let cut = Image::new(b[..b.len() / 2].to_vec());
        if let Ok(p) = cut { let _ = p.rgba(); }
    }
}
