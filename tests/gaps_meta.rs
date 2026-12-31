//! Properties of objects that change a write and a delete, and small things that modules of a big library ask for: streams of XML, the zone of a base, the place of a person on a form.
use andoza::bsl_text;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::users::Login;
use registr::value::Value;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};

struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const HEAD: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">"#;
const CODE: &str = bsl_text! {
    |
    |Функция Пуск(Текст) Экспорт
    |  Перем Р;
    |  Выполнить(Текст);
    |  Возврат Р;
    |КонецФункции
    |Функция Товар(Имя) Экспорт
    |  О = Справочники.Товары.СоздатьЭлемент();
    |  О.Наименование = Имя;
    |  О.Записать();
    |  Возврат О.Ссылка;
    |КонецФункции
    |Функция Место(Имя, Владелец, Родитель = Неопределено) Экспорт
    |  О = Справочники.Места.СоздатьЭлемент();
    |  О.Наименование = Имя;
    |  О.Владелец = Владелец;
    |  О.Родитель = Родитель;
    |  О.Записать();
    |  Возврат О.Ссылка;
    |КонецФункции
    |Процедура Цена(Товар, Вид) Экспорт
    |  М = РегистрыСведений.Цены.СоздатьМенеджерЗаписи();
    |  М.Товар = Товар;
    |  М.Вид = Вид;
    |  М.Цена = 5;
    |  М.Записать();
    |КонецПроцедуры
    |
};
const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<AutoCommandBar name="Панель" id="-1"><ChildItems><Button name="Верхняя" id="10"><Type>CommandBarButton</Type><CommandName>Form.Command.Где</CommandName></Button><Button name="Пустая" id="11"><Type>CommandBarButton</Type><CommandName>0</CommandName></Button></ChildItems></AutoCommandBar>
<Events><Event name="BeforeClose">ПередЗакрытием</Event></Events>
<ChildItems><Table name="Строки" id="3"><DataPath>Строки</DataPath><ContextMenu name="Меню" id="4"><ChildItems><Button name="ВМеню" id="5"><Type>CommandBarButton</Type><CommandName>Form.Command.Где</CommandName></Button></ChildItems></ContextMenu>
<ChildItems><InputField name="Код" id="6"><DataPath>Строки.Код</DataPath></InputField><InputField name="Имя" id="7"><DataPath>Строки.Имя</DataPath></InputField></ChildItems></Table>
<InputField name="Поле" id="8"><DataPath>Итог</DataPath></InputField></ChildItems>
<Attributes>
<Attribute name="Строки" id="7"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns><Column name="Код" id="1"><Type><v8:Type>xs:decimal</v8:Type></Type></Column><Column name="Имя" id="2"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute>
<Attribute name="Итог" id="6"><Type><v8:Type>xs:string</v8:Type></Type></Attribute>
</Attributes>
<Commands><Command name="Где" id="1"><Action>Где</Action></Command></Commands>
</Form>"#;
const MODULE: &str = bsl_text! {
    |
    |&НаКлиенте
    |Процедура Где(Команда)
    |  Итог = ТекущийЭлемент.Имя;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура ПередЗакрытием(Отказ, ЗавершениеРаботы, ТекстПредупреждения, СтандартнаяОбработка)
    |  Закрыть(5);
    |КонецПроцедуры
    |&НаКлиенте
    |Функция Встать() Экспорт
    |  Элементы.Строки.ТекущийЭлемент = Элементы.Имя;
    |  Возврат ТекущийЭлемент.Имя + " " + Элементы.Строки.ТекущийЭлемент.Имя;
    |КонецФункции
    |
};
fn thing(tag: &str, n: u32, body: &str) -> String { format!("{HEAD}<{tag} uuid=\"{}\">{body}</{tag}></MetaDataObject>", id(n)) }
fn id(n: u32) -> String { format!("00000000-0000-4000-8000-0000000001{n:02x}") }
fn part(tag: &str, n: u32, name: &str, ty: &str, more: &str) -> String { format!("<{tag} uuid=\"{}\"><Properties><Name>{name}</Name><Type><v8:Type>{ty}</v8:Type></Type>{more}</Properties></{tag}>", id(n)) }
fn base() -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("gaps_meta_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &dir);
    let put = |p: &str, t: String| { let p = dir.join(p); create_dir_all(p.parent().unwrap()).unwrap(); write(p, t).unwrap() };
    put("CommonModules/Код.xml", thing("CommonModule", 1, "<Properties><Name>Код</Name><Global>false</Global><Server>true</Server></Properties>"));
    put("CommonModules/Код/Ext/Module.bsl", CODE.into());
    put("CommonForms/Место/Ext/Form.xml", FORM.into());
    put("CommonForms/Место/Ext/Form/Module.bsl", MODULE.into());
    let dims = [part("Dimension", 3, "Товар", "cfg:CatalogRef.Товары", "<Master>true</Master><DenyIncompleteValues>true</DenyIncompleteValues>"), part("Dimension", 4, "Вид", "xs:string", ""), part("Resource", 5, "Цена", "xs:decimal", "")].concat();
    put("InformationRegisters/Цены.xml", thing("InformationRegister", 2, &format!("<Properties><Name>Цены</Name></Properties><ChildObjects>{dims}</ChildObjects>")));
    put("Catalogs/Места.xml", thing("Catalog", 6, "<Properties><Name>Места</Name><Hierarchical>true</Hierarchical><HierarchyType>HierarchyOfItems</HierarchyType><LimitLevelCount>true</LimitLevelCount><LevelCount>2</LevelCount><Owners><xr:Item xsi:type=\"xr:MDObjectRef\">Catalog.Товары</xr:Item></Owners><CodeLength>5</CodeLength><CodeType>String</CodeType><DescriptionLength>50</DescriptionLength><CodeSeries>WithinOwnerSubordination</CodeSeries><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering></Properties>"));
    put("Catalogs/Виды.xml", thing("Catalog", 7, "<Properties><Name>Виды</Name><CodeLength>5</CodeLength><CodeType>String</CodeType><DescriptionLength>50</DescriptionLength><PredefinedDataUpdate>DontAutoUpdate</PredefinedDataUpdate></Properties>"));
    put("Catalogs/Виды/Ext/Predefined.xml", format!("<PredefinedData xmlns=\"http://v8.1c.ru/8.3/xcf/predef\"><Item id=\"{}\"><Name>Главный</Name><Code>1</Code><Description>Главный</Description><IsFolder>false</IsFolder></Item></PredefinedData>", id(8)));
    let op = format!("<Operation uuid=\"{}\"><Properties><Name>Проверить</Name><ProcedureName>Проверить</ProcedureName></Properties></Operation>", id(10));
    put("WebServices/Обмен.xml", thing("WebService", 9, &format!("<Properties><Name>Обмен</Name><Namespace>http://example.ru/ws</Namespace></Properties><ChildObjects>{op}</ChildObjects>")));
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    let at = dir.join("base.db").to_string_lossy().into();
    Base { dir, at }
}
impl Base { fn open(&self) -> Interp { Interp::open_as(&self.dir, &self.at, Login::Name { name: String::new(), password: String::new() }).unwrap() } }
fn run(i: &Interp, text: &str) -> String { i.call_export("Код.Пуск", vec![Value::str(text)]).map_or_else(|x| format!("! {x}"), |v| i.text(&v).unwrap().replace('\u{a0}', "")) }
#[track_caller]
fn all(i: &Interp, cases: &[(&str, &str)]) {
    let bad: Vec<String> = cases.iter().filter_map(|(t, want)| { let r = run(i, t); (if let Some(w) = want.strip_prefix("! ") { !(r.starts_with("! ") && r.contains(w)) } else { r != *want }).then(|| format!("{t}\n  wanted {want}\n  here   {r}")) }).collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn dimensions_that_must_be_filled() {
    let b = base();
    all(&b.open(), &[
        ("Код.Цена(Справочники.Товары.ПустаяСсылка(), \"опт\")", "! измерение «Товар» не может быть пустым"),
        ("Код.Цена(Код.Товар(\"А\"), \"\"); Н = РегистрыСведений.Цены.СоздатьНаборЗаписей(); Н.Прочитать(); Р = Н.Количество()", "1"),
    ]);
}
#[test]
fn records_go_with_their_leading_thing() {
    let b = base();
    all(&b.open(), &[("А = Код.Товар(\"А\"); Б = Код.Товар(\"Б\"); Код.Цена(А, \"опт\"); Код.Цена(А, \"розница\"); Код.Цена(Б, \"опт\"); А.ПолучитьОбъект().Удалить(); Н = РегистрыСведений.Цены.СоздатьНаборЗаписей(); Н.Прочитать(); Р = \"\" + Н.Количество() + Н[0].Товар", "1Б")]);
}
#[test]
fn codes_within_an_owner_and_levels() {
    let b = base();
    all(&b.open(), &[
        ("А = Код.Товар(\"А\"); Б = Код.Товар(\"Б\"); Р = Код.Место(\"1\", А).Код + Код.Место(\"2\", А).Код + Код.Место(\"3\", Б).Код", "000010000200001"),
        ("А = Код.Место(\"4\", Справочники.Товары.НайтиПоНаименованию(\"А\")).ПолучитьОбъект(); А.Код = \"00001\"; А.Записать()", "! не уникально"),
        ("Т = Справочники.Товары.НайтиПоНаименованию(\"А\"); Код.Место(\"6\", Т, Код.Место(\"5\", Т)); Р = \"да\"", "да"),
        ("Т = Справочники.Товары.НайтиПоНаименованию(\"А\"); Код.Место(\"7\", Т, Справочники.Места.НайтиПоНаименованию(\"6\"))", "! уровней не может быть больше 2"),
    ]);
}
#[test]
fn predefined_items_that_wait_for_a_module() {
    let b = base();
    let count = "В = Справочники.Виды.Выбрать(); Р = 0; Пока В.Следующий() Цикл Р = Р + 1; КонецЦикла";
    all(&b.open(), &[(count, "0"), (&format!("ИнициализироватьПредопределенныеДанные(); {count}"), "1")]);
}
#[test]
fn web_services_in_the_metadata() {
    let b = base();
    assert!(!registr::unread::Unread::of(&b.dir).unwrap().folders.contains_key("WebServices"));
    all(&b.open(), &[
        ("С = Метаданные.WebСервисы.Обмен; Р = С.ПолноеИмя() + \" \" + С.ПространствоИмен + \" \" + С.Операции[0].Имя", "WebСервис.Обмен http://example.ru/ws Проверить"),
        ("Р = \"\" + Метаданные.WebСервисы.Количество() + (Метаданные.НайтиПоПолномуИмени(\"WebСервис.Обмен\") = Метаданные.WebСервисы.Обмен)", "1Да"),
    ]);
}
#[test]
fn small_things_of_the_platform() {
    let b = base();
    let i = b.open();
    all(&i, &[
        ("Т = Новый ТабличныйДокумент; О = Т.Область(\"R1C1:R2C2\"); О.Шрифт = Новый Шрифт(\"Arial\", 10, Истина); Р = \"\" + О.Шрифт.Полужирный + О.Шрифт.Жирный + О.Шрифт.Наклонный", "ДаДаНет"),
        ("Т = Новый ТабличныйДокумент; О = Т.Область(\"R1C1\"); Р = \"\" + О.РазмещениеТекста; О.РазмещениеТекста = ТипРазмещенияТекстаТабличногоДокумента.Переносить; Р = Р + О.РазмещениеТекста", "АвтоПереносить"),
        ("Л = Новый ИспользованиеСобытияЖурналаРегистрации; Л.Использование = Истина; Р = ПолучитьИзВременногоХранилища(ПоместитьВоВременноеХранилище(Л)).Использование", "Да"),
        ("П = Новый ПотокВПамяти; З = Новый ЗаписьXML; З.ОткрытьПоток(П); З.ЗаписатьНачалоЭлемента(\"а\"); З.ЗаписатьТекст(\"привет\"); З.ЗаписатьКонецЭлемента(); З.Закрыть(); П.Перейти(0, ПозицияВПотоке.Начало); Ч = Новый ЧтениеXML; Ч.ОткрытьПоток(П); Ч.Прочитать(); Ч.Прочитать(); Р = Ч.Значение", "привет"),
        ("П = Новый ПотокВПамяти; З = Новый ЗаписьJSON; З.ОткрытьПоток(П); ЗаписатьJSON(З, Новый Структура(\"а\", 1)); З.Закрыть(); Д = П.ЗакрытьИПолучитьДвоичныеДанные(); Р = СтрНайти(ПолучитьСтрокуИзДвоичныхДанных(Д), \"\"\"а\"\"\") > 0", "Да"),
        ("С = Новый Структура; С.Вставить(\"Имя \", 5); Р = С.Имя", "5"),
        ("С = Новый Структура; С.Вставить(\"Мое имя\", 5)", "! Неправильное имя свойства"),
        ("С = Новый СписокЗначений; Э = С.Добавить(7); Р = С.НайтиПоИдентификатору(Э.ПолучитьИдентификатор()).Значение", "7"),
        ("Л = Новый ИспользованиеСобытияЖурналаРегистрации; Л.Использование = Истина; УстановитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\", Л); Р = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\").Использование", "Да"),
        ("Р = ТипЗнч(ПолучитьЧасовойПоясИнформационнойБазы()); УстановитьЧасовойПоясИнформационнойБазы(\"Asia/Tashkent\"); Р = \"\" + Р + ПолучитьЧасовойПоясИнформационнойБазы()", "НеопределеноAsia/Tashkent"),
        ("УстановитьЧасовойПоясИнформационнойБазы(\"Нет/Такого\")", "! Нет/Такого"),
    ]);
    // a session that begins later has the zone of the base
    assert_eq!(run(&b.open(), "Р = ЧасовойПоясСеанса(); УстановитьЧасовойПоясИнформационнойБазы()"), "Asia/Tashkent");
}
#[test]
fn a_file_under_a_base_that_is_a_file() {
    let b = base();
    let i = b.open();
    if b.at.contains("://") { return }
    for t in [format!("Т = Новый ТекстовыйДокумент; Т.УстановитьТекст(\"а\"); Т.Записать(\"{}/заметка.txt\")", b.at), format!("СоздатьКаталог(\"{}/папка\")", b.at), format!("З = Новый ЗаписьXML; З.ОткрытьФайл(\"{}/а.xml\")", b.at)] {
        let r = run(&i, &t);
        assert!(r.contains("это база в файле") && r.contains("Задайте базу папкой"), "{r}");
    }
    let r = run(&i, &format!("СоздатьКаталог(\"{}/папка\")", b.dir.join("Catalogs/Товары.xml").display()));
    assert!(r.contains("это файл, а не папка"), "{r}");
}
#[test]
fn the_place_of_a_person_on_a_form() {
    let b = base();
    let i = b.open();
    let f = i.create_form("ОбщаяФорма.Место", &Value::Undefined).unwrap().unwrap();
    i.show_form(&f).unwrap();
    let at = |n: &str| form(&f).items.borrow().iter().position(|x| x.name == n).unwrap();
    let said = |n: &str| { i.press(&f, at(n)).unwrap(); i.text(&i.path_value(&f, "итог").unwrap()).unwrap() };
    // nothing is touched yet: the first element
    assert_eq!(said("Верхняя"), "Строки");
    form(&f).current.set(Some(at("Поле")));
    assert_eq!((said("Верхняя"), said("ВМеню")), ("Поле".into(), "Строки".into()));
    let v = i.call_method(&Value::Obj(f.clone()), "Встать", vec![]).unwrap();
    assert_eq!(i.text(&v).unwrap(), "Строки Имя");
    // a button whose command is gone is not shown and does nothing
    assert!(!i.works(&f, "0") && i.press(&f, at("Пустая")).is_ok());
}
#[test]
fn a_form_that_closes_itself_while_it_closes() {
    let b = base();
    let i = b.open();
    let f = i.create_form("ОбщаяФорма.Место", &Value::Undefined).unwrap().unwrap();
    i.show_form(&f).unwrap();
    assert!(i.close_form(&f, Value::Undefined, false).unwrap() && !form(&f).open.get());
    assert!(matches!(&*f, Obj::Form(_)));
}
#[test]
fn buttons_are_pressed_and_counted() {
    let b = base();
    let mut p = registr::pressing::Pressed::default();
    b.open().press_form("ОбщаяФорма.Место", &mut p);
    assert_eq!((p.all, p.faults), (2, vec![]));
}
/// On PostgreSQL the scheduler is a program of its own: the start says that nobody runs the jobs, and says nothing while the scheduler works.
#[test]
fn jobs_that_wait_for_the_scheduler() {
    let b = base();
    for d in ["ScheduledJobs", "CommonModules"] { copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jobs").join(d), &b.dir.join(d)); }
    let i = b.open();
    if !b.at.contains("://") { assert_eq!(i.jobs_wait().unwrap(), 0); return }
    assert!(i.jobs_wait().unwrap() > 0);
    let s = registr::schedule::Scheduler::start(b.open()).unwrap();
    assert_eq!(i.jobs_wait().unwrap(), 0);
    drop(s);
}
