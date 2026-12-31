//! An extension that does everything at once over `examples/savdo`, and a second one over the same document and form: put into a base and worked with as people do.
#[path = "shared/gone.rs"]
mod gone;
use andoza::{bsl_text, text};
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::users::Login;
use registr::value::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18""#;
const DOCUMENT: &str = "Documents/Реализация.xml";
const OBJECT: &str = "Documents/Реализация/Ext/ObjectModule.bsl";
const FORM: &str = "Documents/Реализация/Forms/ФормаДокумента/Ext/Form.xml";
const NUMBER: &str = "<v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>5</v8:Digits><v8:FractionDigits>2</v8:FractionDigits><v8:AllowedSign>Any</v8:AllowedSign></v8:NumberQualifiers>";
const TEXT: &str = "<v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>50</v8:Length><v8:AllowedLength>Variable</v8:AllowedLength></v8:StringQualifiers>";

/// A copy of the example with a module more, a base and folders of extensions.
struct Shop { dir: PathBuf, base: String }
impl Drop for Shop {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); }
}

fn uuid(n: u32) -> String { format!("6c1f0a52-0000-4000-8000-{n:012}") }
fn put(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap()
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    fs::read_dir(from).unwrap().flatten().for_each(|e| {
        let (p, t) = (e.path(), to.join(e.file_name()));
        if p.is_dir() { copy(&p, &t) } else { fs::copy(&p, &t).map(|_| ()).unwrap() }
    });
}
/// An object or a part of one with these properties and children.
fn thing(tag: &str, name: &str, n: u32, adopted: bool, props: &str, kids: &str) -> String {
    let own = if adopted { "<ObjectBelonging>Adopted</ObjectBelonging>" } else { "" };
    let kids = if kids.is_empty() { String::new() } else { format!("<ChildObjects>{kids}</ChildObjects>") };
    format!("<{tag} uuid=\"{}\"><Properties>{own}<Name>{name}</Name>{props}</Properties>{kids}</{tag}>", uuid(n))
}
fn file(inner: &str) -> String { format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MetaDataObject {NS}>{inner}</MetaDataObject>") }
fn typed(ty: &str) -> String { format!("<Type>{ty}</Type>") }

impl Shop {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let name = format!("ext_all_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let (root, dir) = (Path::new(env!("CARGO_MANIFEST_DIR")), std::env::temp_dir().join(format!("registr_{name}")));
        std::env::set_var("REGISTR_CACHE", gone::later(std::env::temp_dir().join(format!("registr_ext_all_cache_{}", std::process::id()))));
        copy(&root.join("examples/savdo"), &dir.join("cfg"));
        for f in ["Код.xml", "Код/Ext/Module.bsl"] { put(dir.join("cfg/CommonModules").join(f), &fs::read_to_string(root.join("tests/cfg/CommonModules").join(f)).unwrap()) }
        #[allow(unused_mut)]
        let mut base = dir.join("base.db").to_string_lossy().into_owned();
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {name} CASCADE; CREATE SCHEMA {name}")).unwrap();
            base = format!("{url}{}options=-csearch_path%3D{name}", if url.contains('?') { "&" } else { "?" });
        }
        Self { dir, base }
    }
    fn cfg(&self) -> PathBuf { self.dir.join("cfg") }
    fn read(&self, rel: &str) -> String { fs::read_to_string(self.cfg().join(rel)).unwrap() }
    fn open(&self) -> Interp { Interp::open(&self.cfg(), &self.base).unwrap() }
    #[track_caller]
    fn ext(&self, words: &[&str]) -> String { Interp::open_for_extensions(&self.cfg(), &self.base, Login::Env).unwrap().extensions_by_words(words).unwrap() }
    #[track_caller]
    fn add(&self, folder: &Path) { self.ext(&["add", &folder.to_string_lossy()]); }

    /// The adopted form: the elements, handlers and commands as `change` makes them, with `BaseForm` as it was.
    fn form(&self, change: &dyn Fn(String) -> String) -> String {
        let old = self.read(FORM);
        let inner = &old[old.find("<AutoCommandBar").unwrap()..old.rfind("</Form>").unwrap()];
        change(old.clone()).replace("</Form>", &format!("<BaseForm version=\"2.18\">{inner}</BaseForm></Form>"))
    }
    /// Discounts: everything an extension may have.
    fn discounts(&self, version: &str) -> PathBuf {
        let d = self.dir.join("ДД_Скидки");
        let _ = fs::remove_dir_all(&d);
        let more = if version == "1.0" { String::new() } else { thing("Attribute", "ДД_Причина", 20, false, &typed(TEXT), "") };
        let list = "<Document>Реализация</Document><Catalog>ДД_Акции</Catalog><InformationRegister>ДД_Проценты</InformationRegister><CommonModule>ДД_Общий</CommonModule><CommonModule>Торговля</CommonModule><Report>ДД_ПоСкидкам</Report><Subsystem>ДД_Скидки</Subsystem><Role>ДД_Роль</Role><Role>ДД_Пустая</Role>";
        put(d.join("Configuration.xml"), &file(&thing("Configuration", "ДД_Скидки", 1, true, &format!("<ConfigurationExtensionPurpose>AddOn</ConfigurationExtensionPurpose><NamePrefix>ДД_</NamePrefix><Version>{version}</Version>"), list)));

        let section = thing("TabularSection", "Товары", 3, true, "", &thing("Attribute", "ДД_Подарок", 4, false, &typed("<v8:Type>xs:boolean</v8:Type>"), ""));
        let kids = [thing("Attribute", "ДД_Скидка", 5, false, &typed(NUMBER), ""), thing("Attribute", "ДД_Акция", 6, false, &typed("<v8:Type>cfg:CatalogRef.ДД_Акции</v8:Type>"), ""), more, section, "<Form>ФормаДокумента</Form>".into()].concat();
        put(d.join(DOCUMENT), &file(&thing("Document", "Реализация", 2, true, "", &kids)));
        put(d.join("Documents/Реализация/Forms/ФормаДокумента.xml"), &file(&thing("Form", "ФормаДокумента", 7, true, "<FormType>Managed</FormType>", "")));
        put(d.join(FORM), &self.form(&|f| {
            f.replace("<Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event>", "<Event name=\"OnCreateAtServer\" callType=\"After\">ДД_ПриСоздании</Event><Event name=\"OnOpen\" callType=\"After\">ДД_ПриОткрытии</Event>")
                .replace("<InputField name=\"СуммаДокумента\"", "<InputField name=\"ДД_Скидка\" id=\"200\"><DataPath>Объект.ДД_Скидка</DataPath><Events><Event name=\"OnChange\">ДД_СкидкаПриИзменении</Event></Events></InputField>\n<InputField name=\"СуммаДокумента\"")
                .replace("<InputField name=\"ТоварыСумма\"", "<CheckBoxField name=\"ТоварыДД_Подарок\" id=\"201\"><DataPath>Объект.Товары.ДД_Подарок</DataPath></CheckBoxField>\n<InputField name=\"ТоварыСумма\"")
                .replace("<DataPath>Объект.Товары.Количество</DataPath><Events><Event name=\"OnChange\">ТоварыКоличествоПриИзменении</Event>", "<DataPath>Объект.Товары.Количество</DataPath><Events><Event name=\"OnChange\" callType=\"After\">ДД_КоличествоПосле</Event>")
                .replace("<Event name=\"OnChange\">ТоварыСуммаПриИзменении</Event>", "<Event name=\"OnChange\" callType=\"Override\">ДД_СуммаВместо</Event>")
                .replace("</ChildItems></AutoCommandBar>", "<Button name=\"ДД_Проверить\" id=\"202\"><Type>CommandBarButton</Type><CommandName>Form.Command.ДД_Проверить</CommandName></Button>\n</ChildItems></AutoCommandBar>")
                .replace("<Action>Накладная</Action></Command>", "<Action callType=\"Before\">ДД_НакладнаяПеред</Action></Command>\n<Command name=\"ДД_Проверить\" id=\"2\"><Action>ДД_Проверить</Action></Command>")
        }));
        put(d.join("Documents/Реализация/Forms/ФормаДокумента/Ext/Form/Module.bsl"), bsl_text! {
            |
            |&НаСервере
            |Процедура ДД_ПриСоздании(Отказ, СтандартнаяОбработка)
            |  Объект.Комментарий = Объект.Комментарий + "создан" + ?(ЗначениеЗаполнено(Объект.Склад), " со складом", "") + ";";
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_ПриОткрытии(Отказ)
            |  Объект.Комментарий = Объект.Комментарий + "открыт;";
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_СкидкаПриИзменении(Элемент)
            |  ПосчитатьИтог();
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_КоличествоПосле(Элемент)
            |  Строка = Элементы.Товары.ТекущиеДанные;
            |  Строка.ДД_Подарок = Строка.Количество > 9;
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_СуммаВместо(Элемент)
            |  Объект.Комментарий = "сумму не меняют";
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_НакладнаяПеред(Команда)
            |  Сообщить("перед накладной");
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ДД_Проверить(Команда)
            |  Сообщить("скидка " + ДД_Наибольшая());
            |КонецПроцедуры
            |&НаСервере
            |Функция ДД_Наибольшая()
            |  Возврат ДД_Общий.Наибольшая();
            |КонецФункции
            |&НаКлиенте
            |&Вместо("ПосчитатьИтог")
            |Процедура ДД_ПосчитатьИтог()
            |  ПродолжитьВызов();
            |  Объект.СуммаДокумента = Объект.СуммаДокумента * (100 - Объект.ДД_Скидка) / 100;
            |КонецПроцедуры
            |
        });
        put(d.join(OBJECT), bsl_text! {
            |
            |&Перед("ПередЗаписью")
            |Процедура ДД_ДоЗаписи(Отказ, РежимЗаписи, РежимПроведения)
            |  Если ДД_Скидка > ДД_Общий.Наибольшая() Тогда
            |    ДД_Скидка = ДД_Общий.Наибольшая();
            |  КонецЕсли;
            |КонецПроцедуры
            |&После("ПередЗаписью")
            |Процедура ДД_ПослеЗаписи(Отказ, РежимЗаписи, РежимПроведения)
            |  СуммаДокумента = СуммаДокумента * (100 - ДД_Скидка) / 100;
            |КонецПроцедуры
            |&Вместо("ОбработкаПроведения")
            |Процедура ДД_Проведение(Отказ, РежимПроведения)
            |  Если Комментарий = "не проводить" Тогда
            |    Отказ = Истина;
            |    Возврат;
            |  КонецЕсли;
            |  ПродолжитьВызов(Отказ, РежимПроведения);
            |КонецПроцедуры
            |Процедура ПриКопировании(ОбъектКопирования)
            |  ДД_Скидка = 0;
            |КонецПроцедуры
            |
        });

        put(d.join("CommonModules/Торговля.xml"), &file(&thing("CommonModule", "Торговля", 8, true, "", "")));
        let module = self.read("CommonModules/Торговля/Ext/Module.bsl");
        let last = &module[module.rfind("Функция ").unwrap()..];
        let changed = last.replace("ЦенаПоследнегоПоступления", "ДД_Цена").replace("  Возврат ?(Выборка.Следующий(), Выборка.Цена, 0);", text! {
            |#Удаление
            |  Возврат ?(Выборка.Следующий(), Выборка.Цена, 0);
            |#КонецУдаления
            |#Вставка
            |  Возврат ?(Выборка.Следующий(), Выборка.Цена, -1);
            |#КонецВставки
        });
        put(d.join("CommonModules/Торговля/Ext/Module.bsl"), &format!("&ИзменениеИКонтроль(\"ЦенаПоследнегоПоступления\")\n{changed}"));
        put(d.join("CommonModules/ДД_Общий.xml"), &file(&thing("CommonModule", "ДД_Общий", 9, false, "<Global>false</Global><Server>true</Server>", "")));
        put(d.join("CommonModules/ДД_Общий/Ext/Module.bsl"), bsl_text! {
            |Функция Наибольшая() Экспорт
            |  Запрос = Новый Запрос("ВЫБРАТЬ МАКСИМУМ(Т.Процент) КАК Процент ИЗ РегистрСведений.ДД_Проценты КАК Т");
            |  Строки = Запрос.Выполнить().Выгрузить();
            |  Возврат ?(Строки[0].Процент = Null, 50, Строки[0].Процент);
            |КонецФункции
            |
        });
        put(d.join("Catalogs/ДД_Акции.xml"), &file(&thing("Catalog", "ДД_Акции", 10, false, "<CodeLength>9</CodeLength><CodeType>String</CodeType><DescriptionLength>50</DescriptionLength>", &thing("Attribute", "Склад", 11, false, &typed("<v8:Type>cfg:CatalogRef.Склады</v8:Type>"), ""))));
        let parts = [thing("Dimension", "Акция", 13, false, &typed("<v8:Type>cfg:CatalogRef.ДД_Акции</v8:Type>"), ""), thing("Resource", "Процент", 14, false, &typed(NUMBER), "")].concat();
        put(d.join("InformationRegisters/ДД_Проценты.xml"), &file(&thing("InformationRegister", "ДД_Проценты", 12, false, "<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode>", &parts)));
        put(d.join("Reports/ДД_ПоСкидкам.xml"), &file(&thing("Report", "ДД_ПоСкидкам", 15, false, "<MainDataCompositionSchema>Report.ДД_ПоСкидкам.Template.Основная</MainDataCompositionSchema>", "<Template>Основная</Template>")));
        put(d.join("Reports/ДД_ПоСкидкам/Templates/Основная.xml"), &self.read("Reports/ОстаткиТоваров/Templates/Основная.xml").replace("60ba4c35", "60ba4c36"));
        put(d.join("Reports/ДД_ПоСкидкам/Templates/Основная/Ext/Template.xml"), "<DataCompositionSchema xmlns=\"http://v8.1c.ru/8.1/data-composition-system/schema\" xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dataSource><name>И</name><dataSourceType>Local</dataSourceType></dataSource><dataSet xsi:type=\"DataSetQuery\"><name>Данные</name><field xsi:type=\"DataSetFieldField\"><dataPath>Скидка</dataPath><field>Скидка</field></field><field xsi:type=\"DataSetFieldField\"><dataPath>Сумма</dataPath><field>Сумма</field></field><dataSource>И</dataSource><query>ВЫБРАТЬ Т.ДД_Скидка КАК Скидка, Т.СуммаДокумента КАК Сумма ИЗ Документ.Реализация КАК Т</query></dataSet><totalField><dataPath>Сумма</dataPath><expression>Сумма(Сумма)</expression></totalField><settingsVariant><dcsset:name>Основной</dcsset:name><dcsset:settings><dcsset:selection><dcsset:item xsi:type=\"dcsset:SelectedItemField\"><dcsset:field>Скидка</dcsset:field></dcsset:item><dcsset:item xsi:type=\"dcsset:SelectedItemField\"><dcsset:field>Сумма</dcsset:field></dcsset:item></dcsset:selection><dcsset:item xsi:type=\"dcsset:StructureItemGroup\"><dcsset:order/><dcsset:selection><dcsset:item xsi:type=\"dcsset:SelectedItemAuto\"/></dcsset:selection></dcsset:item></dcsset:settings></settingsVariant></DataCompositionSchema>");
        put(d.join("Subsystems/ДД_Скидки.xml"), &file(&thing("Subsystem", "ДД_Скидки", 16, false, "<IncludeInCommandInterface>true</IncludeInCommandInterface><Content><xr:Item xsi:type=\"xr:MDObjectRef\">Catalog.ДД_Акции</xr:Item><xr:Item xsi:type=\"xr:MDObjectRef\">Report.ДД_ПоСкидкам</xr:Item></Content>", "")));
        put(d.join("Roles/ДД_Пустая.xml"), &file(&thing("Role", "ДД_Пустая", 18, false, "", "")));
        put(d.join("Roles/ДД_Роль.xml"), &file(&thing("Role", "ДД_Роль", 17, false, "", "")));
        put(d.join("Roles/ДД_Роль/Ext/Rights.xml"), "<Rights xmlns=\"http://v8.1c.ru/8.2/roles\" version=\"2.18\"><setForNewObjects>false</setForNewObjects><setForAttributesByDefault>true</setForAttributesByDefault><independentRightsOfChildObjects>false</independentRightsOfChildObjects><object><name>Catalog.ДД_Акции</name><right><name>Read</name><value>true</value></right><right><name>View</name><value>true</value></right><right><name>Insert</name><value>true</value></right></object><object><name>Subsystem.ДД_Скидки</name><right><name>View</name><value>true</value></right></object></Rights>");
        d
    }
    /// The second one: over the same document and form, with names that the configuration has.
    fn marks(&self) -> PathBuf {
        let d = self.dir.join("Метки");
        put(d.join("Configuration.xml"), &file(&thing("Configuration", "Метки", 101, true, "<ConfigurationExtensionPurpose>AddOn</ConfigurationExtensionPurpose><Version>1</Version>", "<Document>Реализация</Document>")));
        put(d.join(DOCUMENT), &file(&thing("Document", "Реализация", 102, true, "", &(thing("Attribute", "Метка", 103, false, &typed(TEXT), "") + "<Form>ФормаДокумента</Form>"))));
        put(d.join("Documents/Реализация/Forms/ФормаДокумента.xml"), &file(&thing("Form", "ФормаДокумента", 104, true, "", "")));
        put(d.join(FORM), &self.form(&|f| {
            f.replace("<Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event>", "<Event name=\"OnCreateAtServer\" callType=\"Before\">Метка_До</Event><Event name=\"OnCreateAtServer\" callType=\"After\">Метка_После</Event>")
                .replace("<InputField name=\"СуммаДокумента\"", "<InputField name=\"Метка\" id=\"300\"><DataPath>Объект.Метка</DataPath></InputField>\n<InputField name=\"СуммаДокумента\"")
                .replace("<Action>Накладная</Action></Command>", "<Action callType=\"Before\">Метка_Накладная</Action></Command>")
        }));
        put(d.join("Documents/Реализация/Forms/ФормаДокумента/Ext/Form/Module.bsl"), bsl_text! {
            |
            |&НаСервере
            |Процедура Метка_До(Отказ, СтандартнаяОбработка)
            |  Объект.Комментарий = "до" + ?(ЗначениеЗаполнено(Объект.Склад), " со складом", "") + ";";
            |КонецПроцедуры
            |&НаСервере
            |Процедура Метка_После(Отказ, СтандартнаяОбработка)
            |  ПосчитатьСтроку(Неопределено);
            |КонецПроцедуры
            |&НаСервере
            |Процедура ПосчитатьСтроку(Строка)
            |  Объект.Комментарий = Объект.Комментарий + "после;";
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура Метка_Накладная(Команда)
            |  Сообщить("метка");
            |КонецПроцедуры
            |
        });
        put(d.join(OBJECT), bsl_text! {
            |
            |&После("ПередЗаписью")
            |Процедура Метка_ПослеЗаписи(Отказ, РежимЗаписи, РежимПроведения)
            |  Метка = Метка + "[" + СуммаДокумента + "]";
            |КонецПроцедуры
            |
        });
        d
    }
}

fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).unwrap(), want, "{text}") }
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn shown(i: &Interp, f: &Rc<Obj>, name: &str, row: Option<usize>) -> String { i.show_text(f, item(f, name), row).replace('\u{a0}', "") }
fn sale(i: &Interp) -> Rc<Obj> {
    assert!(i.object_form(i.cfg.objects.iter().position(|o| o.name == "Реализация").unwrap(), None).unwrap());
    let opened = i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None });
    opened.expect("a form opens")
}
fn reference(i: &Interp, table: &str) -> Value { i.query(&format!("ВЫБРАТЬ ПЕРВЫЕ 1 Т.Ссылка ИЗ Справочник.{table} КАК Т"), &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone() }
fn said(i: &Interp) -> String { i.messages.borrow_mut().drain(..).map(|m| m.to_string()).collect::<Vec<_>>().join("|") }

const GOODS: &str = "С = Справочники.Склады.СоздатьЭлемент(); С.Наименование = \"Главный\"; С.Записать(); К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = \"Покупатель\"; К.Записать(); Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"Гвоздь\"; Т.Цена = 10; Т.Записать(); Константы.РазрешитьМинус.Установить(Истина)";
const LAST: &str = "Д = Новый Запрос(\"ВЫБРАТЬ Т.Ссылка ИЗ Документ.Реализация КАК Т\"); Д = Д.Выполнить().Выгрузить()[0].Ссылка.ПолучитьОбъект(); ";

#[test]
fn a_document_with_everything_new_is_filled_written_and_read() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    assert_eq!(shop.ext(&["check"]), "Все включенные расширения применяются полностью");
    let i = shop.open();
    run(&i, GOODS).unwrap();

    let f = sale(&i);
    assert_eq!(shown(&i, &f, "Комментарий", None), "создан со складом;открыт;");
    let goods = item(&f, "Товары");
    assert!(i.add_row(&f, goods, false).unwrap());
    i.enter(&f, item(&f, "ТоварыТовар"), Some(0), reference(&i, "Товары")).unwrap();
    i.enter(&f, item(&f, "ТоварыКоличество"), Some(0), Value::int(20)).unwrap();
    assert_eq!(["ТоварыСумма", "ТоварыДД_Подарок"].map(|n| shown(&i, &f, n, Some(0))), ["200,00", "Да"]);
    i.enter(&f, item(&f, "ДД_Скидка"), None, Value::int(10)).unwrap();
    assert_eq!(shown(&i, &f, "СуммаДокумента", None), "180,00");
    i.enter(&f, item(&f, "ТоварыСумма"), Some(0), Value::int(100)).unwrap();
    assert_eq!([shown(&i, &f, "Комментарий", None), shown(&i, &f, "СуммаДокумента", None)], ["сумму не меняют", "180,00"]);
    i.press(&f, item(&f, "ДД_Проверить")).unwrap();
    assert_eq!(said(&i), "скидка 50");

    i.enter(&f, item(&f, "Контрагент"), None, reference(&i, "Контрагенты")).unwrap();
    i.enter(&f, item(&f, "ДД_Скидка"), None, Value::int(80)).unwrap();
    i.press(&f, item(&f, "Накладная")).unwrap();
    assert_eq!(said(&i), "перед накладной");
    // the module of the object: not more than 50, taken off the sum
    is(&i, &format!("{LAST}Р = \"\" + Д.ДД_Скидка + \"/\" + Д.СуммаДокумента + \"/\" + Д.Товары[0].ДД_Подарок"), "50/50/Да");
    is(&i, &format!("{LAST}Д.Записать(РежимЗаписиДокумента.Проведение); Р = Д.Проведен"), "Да");
    assert!(run(&i, &format!("{LAST}Д.Комментарий = \"не проводить\"; Д.Записать(РежимЗаписиДокумента.Проведение)")).is_err());
    is(&i, &format!("{LAST}Р = Д.Скопировать().ДД_Скидка"), "0");
}

#[test]
fn queries_reports_and_metadata_know_what_is_new() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    let i = shop.open();
    run(&i, GOODS).unwrap();
    is(&i, "Р = Торговля.ЦенаПоследнегоПоступления(Справочники.Товары.ПустаяСсылка())", "-1");
    run(&i, "А = Справочники.ДД_Акции.СоздатьЭлемент(); А.Наименование = \"Осень\"; А.Склад = Справочники.Склады.НайтиПоНаименованию(\"Главный\"); А.Записать(); З = РегистрыСведений.ДД_Проценты.СоздатьМенеджерЗаписи(); З.Акция = А.Ссылка; З.Процент = 30; З.Записать(); Д = Документы.Реализация.СоздатьДокумент(); Д.Дата = '20260301'; Д.ДД_Скидка = 40; Д.ДД_Акция = А.Ссылка; С = Д.Товары.Добавить(); С.Сумма = 1000; С.ДД_Подарок = Истина; Д.Записать()").unwrap();
    is(&i, "З = Новый Запрос(\"ВЫБРАТЬ Т.Ссылка.ДД_Скидка КАК С, Т.ДД_Подарок КАК П, Т.Ссылка.ДД_Акция.Склад.Наименование КАК Н ИЗ Документ.Реализация.Товары КАК Т\"); С = З.Выполнить().Выгрузить()[0]; Р = \"\" + С.С + С.П + С.Н", "30ДаГлавный");

    let report = i.cfg.objects.iter().position(|o| o.name == "ДД_ПоСкидкам").unwrap();
    let variant = i.report_variants(report).unwrap().remove(0);
    let result = i.compose_variant(report, &variant.2).unwrap();
    let Value::Obj(sheet) = &result else { panic!("a document") };
    let data = registr::sheet::sheet(sheet).unwrap().data.borrow().clone();
    let texts: Vec<_> = data.rows.iter().flat_map(|r| r.cells.values()).map(|c| c.text.replace('\u{a0}', "")).collect();
    assert!(texts.iter().any(|t| t == "700,00"), "{texts:?}");

    is(&i, "М = Метаданные.Документы.Реализация; Р = \"\" + (М.Реквизиты.Найти(\"ДД_Скидка\") <> Неопределено) + (М.ТабличныеЧасти.Товары.Реквизиты.Найти(\"ДД_Подарок\") <> Неопределено) + (Метаданные.Подсистемы.Найти(\"ДД_Скидки\") <> Неопределено)", "ДаДаДа");
    is(&i, "М = Метаданные.Документы.Реализация; Р = \"\" + М.Реквизиты.ДД_Скидка.РасширениеКонфигурации().Имя + М.ТабличныеЧасти.Товары.Реквизиты.ДД_Подарок.РасширениеКонфигурации().Имя + Метаданные.Справочники.ДД_Акции.РасширениеКонфигурации().Имя + Метаданные.Справочники.ДД_Акции.Реквизиты.Склад.РасширениеКонфигурации().Имя", "ДД_СкидкиДД_СкидкиДД_СкидкиДД_Скидки");
    is(&i, "М = Метаданные.Документы.Реализация; Р = \"[\" + М.РасширениеКонфигурации() + М.Реквизиты.Склад.РасширениеКонфигурации() + Метаданные.ОбщиеМодули.Торговля.РасширениеКонфигурации() + \"]\" + Метаданные.ОбщиеМодули.ДД_Общий.РасширениеКонфигурации().Имя + Метаданные.Роли.ДД_Роль.РасширениеКонфигурации().Имя", "[]ДД_СкидкиДД_Скидки");
    // what modules of the БСП ask of every extension, and whose an object is
    is(&i, "Р = \"\"; Для Каждого Р1 Из РасширенияКонфигурации.Получить() Цикл Р = Р + (Р1.Назначение = Метаданные.СвойстваОбъектов.НазначениеРасширенияКонфигурации.Исправление) + (Р1.Назначение = Метаданные.СвойстваОбъектов.НазначениеРасширенияКонфигурации.Дополнение) + \" \"; КонецЦикла; Р = СокрЛП(Р) + (Метаданные.Документы.Реализация.ПринадлежностьОбъекта = Метаданные.СвойстваОбъектов.ПринадлежностьОбъекта.Собственный)", "НетДаДа");
    is(&i, "Р = \"\"; Для Каждого Р1 Из РасширенияКонфигурации.Получить() Цикл Р = Р + Р1.ИспользоватьОсновныеРолиДляВсехПользователей; КонецЦикла", "Нет");
}

#[test]
fn two_extensions_nest_around_one_form() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    shop.add(&shop.marks());
    let i = shop.open();
    run(&i, GOODS).unwrap();

    let f = sale(&i);
    assert_eq!(shown(&i, &f, "Комментарий", None), "до;создан со складом;после;открыт;");
    i.enter(&f, item(&f, "Метка"), None, Value::str("м")).unwrap();
    i.enter(&f, item(&f, "ДД_Скидка"), None, Value::int(10)).unwrap();
    i.enter(&f, item(&f, "Контрагент"), None, reference(&i, "Контрагенты")).unwrap();
    assert!(i.add_row(&f, item(&f, "Товары"), false).unwrap());
    i.enter(&f, item(&f, "ТоварыТовар"), Some(0), reference(&i, "Товары")).unwrap();
    i.press(&f, item(&f, "Накладная")).unwrap();
    assert_eq!(said(&i), "метка|перед накладной");
    is(&i, &format!("{LAST}Р = Д.Метка"), "м[9]");
    // the other way round: the one that is applied last stands outside
    drop(f);
    drop(i);
    shop.ext(&["up", "Метки"]);
    let i = shop.open();
    assert_eq!(shown(&i, &sale(&i), "Комментарий", None), "до;после;создан со складом;открыт;");
    is(&i, &format!("{LAST}Д.Записать(); Р = Д.Метка"), "м[9][10]");
}

#[test]
fn data_outlive_an_extension_that_is_off_and_a_new_version() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    let i = shop.open();
    run(&i, "А = Справочники.ДД_Акции.СоздатьЭлемент(); А.Наименование = \"Осень\"; А.Записать(); Д = Документы.Реализация.СоздатьДокумент(); Д.Дата = '20260301'; Д.ДД_Скидка = 40; Д.ДД_Акция = А.Ссылка; Д.Товары.Добавить().ДД_Подарок = Истина; Д.Записать()").unwrap();
    drop(i);

    shop.ext(&["off", "ДД_Скидки"]);
    let i = shop.open();
    assert!(run(&i, &format!("{LAST}Р = Д.ДД_Скидка")).is_err());
    is(&i, &format!("{LAST}Д.Комментарий = \"без расширения\"; Д.Записать(); Р = Д.Товары.Количество()"), "1");
    assert_eq!(shown(&i, &sale(&i), "Комментарий", None), "");
    drop(i);

    shop.ext(&["on", "ДД_Скидки"]);
    is(&shop.open(), &format!("{LAST}Р = \"\" + Д.ДД_Скидка + Д.ДД_Акция + Д.Комментарий"), "40Осеньбез расширения");
    // a new version with one attribute more
    shop.add(&shop.discounts("2.0"));
    assert_eq!(shop.ext(&[]), "ДД_Скидки\t2.0\tДополнение\tвключено");
    let i = shop.open();
    is(&i, &format!("{LAST}Д.ДД_Причина = \"постоянный\"; Д.Записать(); Р = \"\" + Д.ДД_Скидка + Д.ДД_Причина"), "40постоянный");
}

#[test]
fn the_form_of_the_configuration_changes_after_it_was_adopted() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    let now = shop.read(FORM)
        .replace("<InputField name=\"Комментарий\" id=\"114\"><DataPath>Объект.Комментарий</DataPath></InputField>", "<UsualGroup name=\"Низ\" id=\"400\"><ChildItems><InputField name=\"Комментарий\" id=\"114\"><DataPath>Объект.Комментарий</DataPath></InputField><InputField name=\"Организация\" id=\"401\"/></ChildItems></UsualGroup>")
        .replace("ПриСозданииНаСервере", "СозданиеИначе");
    put(shop.cfg().join(FORM), &now);
    let module = "Documents/Реализация/Forms/ФормаДокумента/Ext/Form/Module.bsl";
    put(shop.cfg().join(module), &shop.read(module).replace("ПриСозданииНаСервере", "СозданиеИначе"));
    let i = shop.open();
    run(&i, GOODS).unwrap();

    let f = sale(&i);
    assert_eq!(shown(&i, &f, "Комментарий", None), "создан со складом;открыт;");
    [item(&f, "Организация"), item(&f, "ДД_Скидка"), item(&f, "ТоварыДД_Подарок")].into_iter().for_each(|k| assert!(form(&f).items.borrow()[k].visible));
}

#[test]
fn a_role_of_an_extension_opens_its_own_objects() {
    let shop = Shop::new();
    shop.add(&shop.discounts("1.0"));
    let i = shop.open();
    run(&i, "А = Справочники.ДД_Акции.СоздатьЭлемент(); А.Наименование = \"Осень\"; А.Записать()").unwrap();
    std::env::set_var("REGISTR_FAST_HASH", "1");
    for (name, roles) in [("Главный", &["Администратор"][..]), ("Скидочник", &["Продавец", "ДД_Роль", "ДД_Пустая"]), ("Продавец", &["Продавец"])] { i.add_user(name, "", roles).unwrap() }
    drop(i);

    let enter = |name: &str| Interp::open_as(&shop.cfg(), &shop.base, Login::Name { name: name.into(), password: String::new() }).unwrap();
    let count = "З = Новый Запрос(\"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.ДД_Акции КАК Т\"); Р = З.Выполнить().Выгрузить().Количество()";
    is(&enter("Скидочник"), count, "1");
    assert!(run(&enter("Продавец"), count).unwrap_err().contains("прав"));
    is(&enter("Скидочник"), "Р = \"\" + РольДоступна(\"ДД_Роль\") + ПравоДоступа(\"Чтение\", Метаданные.Справочники.ДД_Акции) + ПравоДоступа(\"Изменение\", Метаданные.Справочники.ДД_Акции)", "ДаДаНет");
    // without the extension its role gives nothing, and the user still comes in
    let admin = Login::Name { name: "Главный".into(), password: String::new() };
    Interp::open_for_extensions(&shop.cfg(), &shop.base, admin).unwrap().extensions_by_words(&["off", "ДД_Скидки"]).unwrap();
    is(&enter("Скидочник"), "Р = Метаданные.Справочники.Найти(\"ДД_Акции\") = Неопределено", "Да");
}
