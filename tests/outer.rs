//! External reports and processors, the safe mode they run in and the lists of what is allowed.
use andoza::bsl_text;
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::users::Login;
use registr::value::Value;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
const MODULE: &str = bsl_text! {
    |
    |Перем Счет Экспорт;
    |Функция Удвоить(Число) Экспорт Возврат Число * 2 КонецФункции
    |Функция Итог() Экспорт Возврат ЭтотОбъект.Строки.Итог("Кол") + Сумма КонецФункции
    |Функция Макет() Экспорт Возврат ПолучитьМакет("Памятка").ПолучитьТекст() КонецФункции
    |Функция Режим() Экспорт Возврат БезопасныйРежим() КонецФункции
    |Функция Сделать(Текст) Экспорт
    |  Перем Р;
    |  Выполнить(Текст);
    |  Возврат Р;
    |КонецФункции
    |Функция Попытаться(Текст) Экспорт
    |  Попытка Возврат Сделать(Текст) Исключение Возврат "нет: " + ИнформацияОбОшибке().Описание КонецПопытки
    |КонецФункции
    |Функция ЧерезБазу(Текст) Экспорт Возврат Код.Пуск(Текст) КонецФункции
    |Счет = 7;
    |
};
const FORM: &str = bsl_text! {
    |
    |&НаСервере
    |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
    |  Объект.Сумма = 5;
    |  Сказано = РеквизитФормыВЗначение("Объект").Удвоить(21) + Параметры.Добавка;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Нажать(Команда)
    |  Попытка Т = Новый ТекстовыйДокумент; Т.Прочитать("/etc/hostname"); Сказано = "прочел"; Исключение Сказано = ОписаниеОшибки(); КонецПопытки;
    |КонецПроцедуры
    |
};
struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
fn put(p: PathBuf, t: &str) { create_dir_all(p.parent().unwrap()).unwrap(); write(p, t).unwrap() }
/// The files of an external object: `tag` is `ExternalDataProcessor` or `ExternalReport`.
fn outer(dir: &Path, tag: &str, name: &str, more: &str) -> PathBuf {
    let d = dir.join(name);
    let has = |n: &str| if more.contains(n) { "<Template>Схема</Template>" } else { "<Form>Форма</Form><Template>Памятка</Template>" };
    put(dir.join(format!("{name}.xml")), &format!("<MetaDataObject {NS}><{tag} uuid=\"f6155061-6b7c-4de8-a8fa-e22f0b592f16\"><Properties><Name>{name}</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>Наша {name}</v8:content></v8:item></Synonym>{more}</Properties><ChildObjects>
<Attribute uuid=\"a6033cd7-3205-4f19-bf47-9747d8519a13\"><Properties><Name>Сумма</Name><Type><v8:Type>xs:decimal</v8:Type></Type></Properties></Attribute>
<TabularSection uuid=\"5231aef2-8f70-4fdb-9337-ecb2af6834fa\"><Properties><Name>Строки</Name></Properties><ChildObjects>
<Attribute uuid=\"ce9f9bc5-29d3-481e-a654-1ae043374e56\"><Properties><Name>Товар</Name><Type><v8:Type>cfg:CatalogRef.Товары</v8:Type></Type></Properties></Attribute>
<Attribute uuid=\"ce9f9bc5-29d3-481e-a654-1ae043374e57\"><Properties><Name>Кол</Name><Type><v8:Type>xs:decimal</v8:Type></Type></Properties></Attribute></ChildObjects></TabularSection>
{}</ChildObjects></{tag}></MetaDataObject>", has("Schema")));
    put(d.join("Ext/ObjectModule.bsl"), MODULE);
    put(d.join("Templates/Памятка.xml"), &format!("<MetaDataObject {NS}><Template uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a212\"><Properties><Name>Памятка</Name><TemplateType>TextDocument</TemplateType></Properties></Template></MetaDataObject>"));
    put(d.join("Templates/Памятка/Ext/Template.txt"), "из макета");
    put(d.join("Forms/Форма.xml"), &format!("<MetaDataObject {NS}><Form uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a213\"><Properties><Name>Форма</Name></Properties></Form></MetaDataObject>"));
    put(d.join("Forms/Форма/Ext/Form.xml"), &format!("<Form {} xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:cfg=\"c\" xmlns:xs=\"x\"><Events><Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event></Events>
<ChildItems><InputField name=\"Сумма\" id=\"1\"><DataPath>Объект.Сумма</DataPath></InputField></ChildItems>
<Attributes><Attribute name=\"Объект\" id=\"1\"><Type><v8:Type>cfg:{tag}Object.{name}</v8:Type></Type><MainAttribute>true</MainAttribute></Attribute><Attribute name=\"Сказано\" id=\"2\"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes>
<Commands><Command name=\"Нажать\" id=\"1\"><Action>Нажать</Action></Command></Commands>
<Parameters><Parameter name=\"Добавка\"><Type><v8:Type>xs:decimal</v8:Type></Type></Parameter></Parameters></Form>", "xmlns=\"http://v8.1c.ru/8.3/xcf/logform\""));
    put(d.join("Forms/Форма/Ext/Form/Module.bsl"), FORM);
    dir.join(format!("{name}.xml"))
}
fn base() -> (Base, Interp, PathBuf) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("outer_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    // not the temporary folder: that one is open to everybody
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tmp").join(s);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &dir.join("cfg"));
    #[allow(unused_mut)]
    let mut at = dir.join("base.db").to_string_lossy().into_owned();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = dir.file_name().unwrap().to_string_lossy().into_owned();
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        at = format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    let b = Base { dir, at };
    let i = Interp::open(&b.dir.join("cfg"), &b.at).unwrap();
    let f = outer(&b.dir.join("out"), "ExternalDataProcessor", "Проба", "<DefaultForm>ExternalDataProcessor.Проба.Form.Форма</DefaultForm>");
    (b, i, f)
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).unwrap(), want) }
fn q(p: &Path) -> String { format!("\"{}\"", p.display()) }

#[test]
fn a_processor_of_a_folder_works_like_our_own() {
    let (b, i, f) = base();
    is(&i, &format!("О = ВнешниеОбработки.Создать({}); О.Сумма = 1; С = О.Строки.Добавить(); С.Кол = 4; Р = \"\" + О.Удвоить(3) + О.Итог() + О.Макет() + О.Счет + О.Метаданные().Имя + О.Метаданные().Синоним + О.Метаданные().ПолноеИмя() + ТипЗнч(О)", q(&f)), "65из макета7ПробаНаша ПробаВнешняяОбработка.ПробаНаша Проба");
    // a folder with one object; a name of one's own; the name that is connected
    is(&i, &format!("К = ВнешниеОбработки.Подключить({}, \"Своя\"); Р = К + ВнешниеОбработки.Создать(\"Своя\").Удвоить(1) + ВнешниеОбработки.Создать(\"Проба\", Истина).Режим()", q(&b.dir.join("out"))), "Своя2Да");
    is(&i, "Р = \"\" + (ТипЗнч(ВнешниеОбработки.Создать(\"Своя\")) = Тип(\"ВнешняяОбработкаОбъект.Проба\")) + Метаданные.Обработки.Количество() + ВнешниеОбработки.Создать(\"Своя\").ПолучитьФорму().Сказано", "Да142");
    // the configuration does not know it
    assert!(run(&i, "Р = Обработки.Проба.Создать()").is_err());
    assert!(run(&i, "Р = ВнешниеОбработки.Создать(\"НетТакой\")").is_err());
    assert!(run(&i, &format!("Р = ВнешниеОтчеты.Создать({})", q(&f))).unwrap_err().contains("обработка, а не отчет"));
    // the form
    let v = i.call_export("Код.Пуск", vec![Value::str(&format!("ВнешниеОбработки.Подключить({}); Р = ПолучитьФорму(\"ВнешняяОбработка.Проба.Форма\", Новый Структура(\"Добавка\", 1))", q(&f)))]).unwrap();
    let Value::Obj(o) = &v else { panic!("no form") };
    assert_eq!((i.text(&i.get(&v, "сказано").unwrap()).unwrap(), i.text(&i.get(&i.get(&v, "объект").unwrap(), "сумма").unwrap()).unwrap()), ("43".into(), "5".into()));
    assert!(form(o).def.name.starts_with("ВнешняяОбработка.Проба"), "{}", form(o).def.name);
    // files that have changed are read again, even when the clock has not moved: Windows counts time in steps of up to 16 ms
    let module = b.dir.join("out/Проба/Ext/ObjectModule.bsl");
    let before = std::fs::metadata(&module).unwrap().modified().unwrap();
    write(&module, "Функция Удвоить(Ч) Экспорт Возврат Ч * 20 КонецФункции // другая").unwrap();
    std::fs::File::options().write(true).open(&module).unwrap().set_modified(before).unwrap();
    is(&i, &format!("Р = ВнешниеОбработки.Создать({}).Удвоить(1)", q(&f)), "20");
}
#[test]
fn the_safe_mode_holds_external_code() {
    let (b, i, f) = base();
    let secret = b.dir.join("cfg/Ext/SessionModule.bsl");
    let t = |code: &str, safe: &str| run(&i, &format!("О = ВнешниеОбработки.Создать({}{safe}); Р = О.Попытаться(\"{}\")", q(&f), code.replace('"', "\"\""))).unwrap();
    let s = q(&secret);
    let new = q(&b.dir.join("new.txt"));
    let port = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
    let bad = [
        format!("Т = Новый ТекстовыйДокумент; Т.Прочитать({s}); Р = 1"), format!("Т = Новый ТекстовыйДокумент; Т.Записать({new}); Р = 1"),
        format!("Р = ЗначениеВФайл({new}, 1)"), format!("Р = ЗначениеИзФайла({s})"),
        format!("Ч = Новый ЧтениеТекста({s}); Р = Ч.Прочитать()"), format!("Ч = Новый ЧтениеТекста; Ч.Открыть({s}); Р = Ч.Прочитать()"), format!("З = Новый ЗаписьТекста({new}); Р = 1"),
        format!("Д = Новый ДвоичныеДанные({s}); Р = Д.Размер()"), format!("П = Новый Файл({s}); Р = П.Размер()"), format!("Р = НайтиФайлы({}, \"*\").Количество()", q(&b.dir)),
        format!("УдалитьФайлы({s}); Р = 1"), format!("КопироватьФайл({s}, {new}); Р = 1"), format!("ПереместитьФайл({s}, {new}); Р = 1"), format!("СоздатьКаталог({}); Р = 1", q(&b.dir.join("x"))),
        format!("П = Новый ФайловыйПоток({s}, РежимОткрытияФайла.Открыть); Р = 1"), format!("Р = ФайловыеПотоки.ОткрытьДляЧтения({s}).Размер()"),
        format!("Ч = Новый ЧтениеXML; Ч.ОткрытьФайл({}); Р = Ч.Прочитать()", q(&f)), format!("З = Новый ЗаписьXML; З.ОткрытьФайл({new}); Р = 1"), format!("З = Новый ЗаписьJSON; З.ОткрытьФайл({new}); Р = 1"),
        format!("З = Новый ЗаписьZipФайла({new}); З.Добавить({s}); З.Записать(); Р = 1"), format!("Т = Новый ТабличныйДокумент; Т.Записать({new}); Р = 1"),
        format!("П = Новый Файл({s}); П.УстановитьТолькоЧтение(Истина); Р = 1"),
        format!("С = Новый HTTPСоединение(\"127.0.0.1\", {port}); Р = С.Получить(Новый HTTPЗапрос(\"/\")).КодСостояния"),
        "ЗапуститьПриложение(\"/bin/true\"); Р = 1".into(), "КомандаСистемы(\"true\"); Р = 1".into(), "Р = Новый COMОбъект(\"Excel.Application\")".into(),
    ];
    for x in &bad { let r = t(x, ""); assert!(r.starts_with("нет: ") && r.contains("безопасном режиме"), "{x}: {r}") }
    assert!(secret.exists() && !b.dir.join("new.txt").exists() && !b.dir.join("x").exists());
    // it does not get out by itself, nor by a function of the configuration
    for x in ["УстановитьБезопасныйРежим(Ложь); Р = БезопасныйРежим()", "УстановитьОтключениеБезопасногоРежима(Истина); Р = БезопасныйРежим()", "УстановитьПривилегированныйРежим(Истина); Р = Не ПривилегированныйРежим()"] { let r = t(x, ""); assert!(r == "Да" || r.starts_with("нет: "), "{x}: {r}") }
    let r = t("Р = ЭтотОбъект.ЧерезБазу(\"Т = Новый ТекстовыйДокумент; Т.Прочитать(\"\"/etc/hostname\"\"); Р = 1\")", "");
    assert!(r.contains("безопасном режиме"), "{r}");
    let r = t(&format!("Р = ВнешниеОбработки.Создать({}, Ложь).Попытаться(\"Ч = Новый ЧтениеТекста(\"\"/etc/hostname\"\"); Р = 1\")", q(&f)), "");
    assert!(r.contains("безопасном режиме"), "{r}");
    // the temporary folder and the data are open to it; the configuration goes on without limits
    assert_eq!(t("Ф = ПолучитьИмяВременногоФайла(\"txt\"); Т = Новый ТекстовыйДокумент; Т.УстановитьТекст(\"да\"); Т.Записать(Ф); Ч = Новый ТекстовыйДокумент; Ч.Прочитать(Ф); Р = СокрЛП(Ч.ПолучитьТекст()); УдалитьФайлы(Ф)", ""), "да");
    is(&i, &format!("О = ВнешниеОбработки.Создать({}); О.Режим(); Т = Новый ТекстовыйДокумент; Т.Прочитать({s}); Р = \"\" + (Т.КоличествоСтрок() > 0) + БезопасныйРежим()", q(&f)), "ДаНет");
    // the one who creates it may say otherwise
    assert_eq!(t(&format!("Т = Новый ТекстовыйДокумент; Т.Прочитать({s}); Р = Т.КоличествоСтрок() > 0"), ", Ложь"), "Да");
}
#[test]
fn profiles_and_the_limits_of_the_base() {
    let (b, i, f) = base();
    let open = b.dir.join("open");
    put(open.join("a.txt"), "в папке");
    let read = |p: &Path| format!("Т = Новый ТекстовыйДокумент; Т.Прочитать({}); Р = СокрЛП(Т.ПолучитьТекст())", q(p));
    i.allow_by_words(&["--profile", "Обмен", "folder", &open.to_string_lossy(), "read"]).unwrap();
    let said = i.allow_by_words(&["--profile", "Обмен", "address", "api.example.ru:443"]).unwrap();
    assert!(said.contains("только чтение") && said.contains("api.example.ru:443") && said.contains("программы: нет"), "{said}");
    let t = |code: &str, safe: &str| run(&i, &format!("О = ВнешниеОбработки.Создать({}{safe}); Р = О.Попытаться(\"{}\")", q(&f), code.replace('"', "\"\""))).unwrap();
    assert_eq!((t(&read(&open.join("a.txt")), ", \"Обмен\"").as_str(), t("Р = БезопасныйРежим()", ", \"обмен\"").as_str()), ("в папке", "обмен"));
    for (x, safe) in [(read(&open.join("a.txt")), ""), (read(&open.join("a.txt")), ", \"Другой\""), (read(&f), ", \"Обмен\""), (format!("УдалитьФайлы({}); Р = 1", q(&open.join("a.txt"))), ", \"Обмен\"")] { let r = t(&x, safe); assert!(r.contains("безопасном режиме"), "{x}: {r}") }
    // the language does the same
    is(&i, &format!("П = ПрофилиБезопасности.СоздатьПрофиль(); П.Имя = \"Вторая\"; П.ВиртуальныеКаталоги.Добавить({}); ПрофилиБезопасности.Записать(П); Р = ПрофилиБезопасности.НайтиПоИмени(\"вторая\").Имя + ПрофилиБезопасности.Получить().Количество()", q(&open)), "Вторая3");
    is(&i, &format!("УстановитьБезопасныйРежим(\"Вторая\"); {}; Р = Р + БезопасныйРежим()", read(&open.join("a.txt"))), "в папкеВторая");
    assert!(run(&i, &format!("УстановитьБезопасныйРежим(\"Вторая\"); {}", read(&f))).unwrap_err().contains("безопасном режиме"));
    // trusted files run without the safe mode
    i.allow_by_words(&["code", &b.dir.join("out").to_string_lossy()]).unwrap();
    assert_eq!((t(&read(&open.join("a.txt")), "").as_str(), t("Р = БезопасныйРежим()", "").as_str()), ("в папке", "Нет"));
    i.allow_by_words(&["forget", "code", &b.dir.join("out").to_string_lossy()]).unwrap();
    assert!(t(&read(&open.join("a.txt")), "").contains("безопасном режиме"));
    // the whole base
    is(&i, &read(&open.join("a.txt")), "в папке");
    i.allow_by_words(&["program", "list"]).unwrap();
    assert!(run(&i, "ЗапуститьПриложение(\"/bin/true\")").unwrap_err().contains("не разрешена настройками базы"));
    i.allow_by_words(&["folder", &b.dir.join("cfg").to_string_lossy()]).unwrap();
    assert!(run(&i, &read(&open.join("a.txt"))).unwrap_err().contains("не разрешена настройками базы"));
    is(&i, &format!("Р = ПустаяСтрока(\"{}\")", ""), "Да");
    // another session sees them, and only an administrator changes them
    drop(i);
    let i = Interp::open(&b.dir.join("cfg"), &b.at).unwrap();
    assert!(run(&i, &read(&open.join("a.txt"))).is_err());
    i.allow_by_words(&["forget", "profile"]).unwrap();
    is(&i, &read(&open.join("a.txt")), "в папке");
    assert!(i.allow_by_words(&["forget", "address", "x"]).is_err() && i.allow_by_words(&["what"]).is_err());
    i.call_export("Тест.Начать", vec![]).unwrap();
    drop(i);
    let who = |n: &str, p: &str| Interp::open_as(&b.dir.join("cfg"), &b.at, Login::Name { name: n.into(), password: p.into() }).unwrap();
    who("Администратор", "Пароль1").add_user("Склад", "", &["Кладовщик"]).unwrap();
    let store = who("Склад", "");
    assert!(store.allow_by_words(&["program", "all"]).is_err() && store.allow_by_words(&[]).is_err());
    // the right to open such files
    assert!(store.open_outer(&f).unwrap_err().to_string().contains("прав"));
}
/// What the window was asked, with the answer that is given.
fn answer(i: &Interp, button: usize) -> String {
    let a = i.asks.borrow_mut().remove(0);
    let Ask::Question { text, buttons, notify, .. } = a else { panic!("no question") };
    i.notify(&notify, buttons[button].0.clone()).unwrap();
    text
}
#[test]
fn a_person_opens_a_file_and_is_asked_once() {
    let (b, i, f) = base();
    i.open_outer(&f).unwrap();
    assert!(answer(&i, 1).contains("программный код") && i.asks.borrow().is_empty());
    i.open_outer(&f).unwrap();
    answer(&i, 0);
    let shown = |i: &Interp| -> Rc<Obj> { let Ask::Open(f) = i.asks.borrow_mut().remove(0) else { panic!("no form") }; f };
    let o = shown(&i);
    let v = Value::Obj(o.clone());
    // its commands run in the safe mode, too
    i.command(&o, "Form.Command.Нажать").unwrap();
    let said = i.text(&i.get(&v, "сказано").unwrap()).unwrap();
    assert!(said.contains("безопасном режиме"), "{said}");
    i.open_outer(&b.dir.join("out")).unwrap();
    shown(&i);
    i.ask_outer().unwrap();
    let Ask::Files(k, to) = i.asks.borrow_mut().remove(0) else { panic!("no dialog") };
    assert!(k.kinds[0].1.contains(&"epf".to_string()));
    i.notify(&to, registr::later::paths_value(std::iter::once(f.to_string_lossy().into_owned()))).unwrap();
    shown(&i);
    assert!(i.open_outer(&b.dir.join("cfg")).is_err());
}
#[test]
fn a_report_with_a_schema_is_composed_beside_the_window() {
    let (b, i, _) = base();
    let f = outer(&b.dir.join("rep"), "ExternalReport", "Сводка", "<MainDataCompositionSchema>ExternalReport.Сводка.Template.Схема</MainDataCompositionSchema>");
    let d = b.dir.join("rep/Сводка/Templates");
    put(d.join("Схема.xml"), &format!("<MetaDataObject {NS}><Template uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a214\"><Properties><Name>Схема</Name><TemplateType>DataCompositionSchema</TemplateType></Properties></Template></MetaDataObject>"));
    put(d.join("Схема/Ext/Template.xml"), &format!("<DataCompositionSchema {NS}><dataSet xsi:type=\"DataSetQuery\"><name>Н</name><field xsi:type=\"DataSetFieldField\"><dataPath>А</dataPath><field>А</field></field><query>ВЫБРАТЬ 12345 КАК А</query></dataSet><settingsVariant><name>Основной</name><settings><selection><item xsi:type=\"SelectedItemField\"><field>А</field></item></selection><item xsi:type=\"StructureItemGroup\"><selection><item xsi:type=\"SelectedItemAuto\"/></selection></item></settings></settingsVariant></DataCompositionSchema>"));
    is(&i, &format!("О = ВнешниеОтчеты.Создать({}); Т = Новый ТабличныйДокумент; О.СкомпоноватьРезультат(Т); Р = Т.ВысотаТаблицы > 0", q(&f)), "Да");
    i.open_outer(&f).unwrap();
    answer(&i, 0);
    let Ask::Section(m) = i.asks.borrow_mut().remove(0) else { panic!("no report") };
    let r = registr::report::Report::open(&i, m).unwrap().unwrap();
    let mut k = registr::report::Maker::start(&b.dir.join("cfg"), &b.at, || ());
    k.knows(&i, m);
    k.order(m, r.setup(&i, "Основной").unwrap());
    let made = (0..600).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); k.take() }).expect("made");
    let page = made.page.unwrap().0.data();
    assert!(made.meta == m && page.rows.iter().any(|r| r.cells.values().any(|c| c.text.replace('\u{a0}', "").starts_with("12345"))));
}
/// A converter that only writes down how it was called and gives the files of a folder.
#[cfg(unix)]
#[test]
fn a_file_is_converted_once() {
    use std::os::unix::fs::PermissionsExt;
    let (b, i, _) = base();
    let conv = b.dir.join("edtconv");
    write(&conv, format!("#!/bin/sh\necho \"$1\" >> '{0}/calls'\n[ -f \"$2\" ] || exit 1\nmkdir -p \"$3\" && cp -r '{0}/out/.' \"$3/\"\n", b.dir.display())).unwrap();
    std::fs::set_permissions(&conv, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("REGISTR_EDTCONV", &conv);
    std::env::set_var("REGISTR_CACHE", b.dir.join("cache"));
    let f = b.dir.join("tool.epf");
    write(&f, "не настоящий файл").unwrap();
    for _ in 0..2 { is(&i, &format!("Р = ВнешниеОбработки.Создать({}).Удвоить(2)", q(&f)), "4") }
    // the same file from the temporary storage
    is(&i, &format!("А = ПоместитьВоВременноеХранилище(Новый ДвоичныеДанные({})); Р = ВнешниеОбработки.Подключить(А, , Истина)", q(&f)), "Проба");
    assert_eq!(std::fs::read_to_string(b.dir.join("calls")).unwrap(), "epf2xml\n");
    assert!(run(&i, "Р = ВнешниеОбработки.Создать(\"/no/such.epf\")").is_err());
}
