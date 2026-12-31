//! Dynamic lists and data composition: what large configurations ask of their queries, on a small configuration of the tests.
use andoza::bsl_text;
use registr::form::{form, What};
use registr::interp::Interp;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A copy of a configuration of the tests with the common module `Проба`: `Пуск(Текст, А)` runs a text and gives `Р`.
struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
fn tests(name: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name) }
impl Copy {
    fn of(name: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let c = Self(std::env::temp_dir().join(format!("registr-lists-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
        copy(&tests(name), &c.0);
        c.module("Проба", "<Server>true</Server>", bsl_text! {
            |Функция Пуск(Текст, А = Неопределено) Экспорт
            |Перем Р;
            |Выполнить(Текст);
            |Возврат Р;
            |КонецФункции
            |
        });
        c
    }
    fn write(&self, at: &str, text: &str) { let p = self.0.join(at); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    fn module(&self, name: &str, flags: &str, text: &str) {
        self.write(&format!("CommonModules/{name}.xml"), &format!("<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><CommonModule><Properties><Name>{name}</Name>{flags}</Properties></CommonModule></MetaDataObject>"));
        self.write(&format!("CommonModules/{name}/Ext/Module.bsl"), text);
    }
    /// Adds a text to the end of a module.
    fn more(&self, at: &str, text: &str) { let old = std::fs::read_to_string(self.0.join(at)).unwrap_or_default(); self.write(at, &(old + "\n" + text)); }
    /// The base in memory, or with `REGISTR_PG=postgres://…` in a new schema.
    fn open(&self) -> Interp {
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            let s = self.0.file_name().unwrap().to_string_lossy().replace('-', "_");
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
            return Interp::open(&self.0, &format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" })).unwrap();
        }
        Interp::open(&self.0, ":memory:").unwrap()
    }
}

const FORM: &str = "Documents/Заказ/Forms/ФормаСписка/Ext/Form.xml";
const MODULE: &str = "Documents/Заказ/Forms/ФормаСписка/Ext/Form/Module.bsl";
const FILTER: &str = bsl_text! {
    |Процедура Отобрать(Поле, Значение, Куда = Неопределено)
    |Если Куда = Неопределено Тогда Куда = Список.Отбор; КонецЕсли;
    |У = Куда.Элементы.Добавить(Тип("ЭлементОтбораКомпоновкиДанных"));
    |У.ЛевоеЗначение = Новый ПолеКомпоновкиДанных(Поле);
    |У.ПравоеЗначение = Значение;
    |КонецПроцедуры
    |
};

/// The numbers of the orders that a list with this query shows after this code of its form.
fn in_order(query: &str, code: &str) -> Result<String, String> {
    let c = Copy::of("forms");
    let old = std::fs::read_to_string(c.0.join(FORM)).unwrap();
    let (a, b) = (old.find("<QueryText>").unwrap() + 11, old.find("</QueryText>").unwrap());
    c.write(FORM, &format!("{}{}{}", &old[..a], query.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"), &old[b..]));
    c.more(MODULE, &format!("{FILTER}&НаСервере\nФункция Дело() Экспорт\nР = \"\";\n{code}\nВозврат Р;\nКонецФункции"));
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).map_err(|x| x.to_string())?;
    let f = i.create_form("Документ.Заказ.ФормаСписка", &Value::Undefined).map_err(|x| x.to_string())?.unwrap();
    let said = i.call_method(&Value::Obj(f.clone()), "Дело", vec![]).and_then(|v| i.text(&v)).map_err(|x| x.to_string())?;
    if !said.is_empty() { return Ok(said) }
    let (t, n) = { let x = form(&f).items.borrow(); (x.iter().position(|x| x.what == What::Table).unwrap(), x.iter().position(|x| x.name == "СписокНомер").unwrap()) };
    let count = i.count_rows(&f, t).map_err(|x| x.to_string())?;
    Ok((0..count).map(|r| i.show_text(&f, n, Some(r)).trim_start_matches('0').to_string()).collect::<Vec<_>>().join(","))
}
/// The same without their order.
fn shown(query: &str, code: &str) -> Result<String, String> { in_order(query, code).map(|t| { let mut all: Vec<&str> = t.split(',').collect(); all.sort(); all.join(",") }) }
#[track_caller]
fn is(query: &str, code: &str, want: &str) { assert_eq!(shown(query, code).as_deref(), Ok(want), "\n{query}\n{code}") }

const PLAIN: &str = "ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер КАК Номер, Заказ.Дата КАК Когда ИЗ Документ.Заказ КАК Заказ";

#[test]
fn a_filter_by_a_field_of_the_main_table_that_is_not_selected() {
    is(PLAIN, "Отобрать(\"Срочный\", Истина);", "2");
    is(PLAIN, "Отобрать(\"Клиент.Наименование\", \"ИП Каримов\");", "2");
    is(&format!("{PLAIN} ГДЕ Заказ.СуммаДокумента > 2000 ИЛИ ЛОЖЬ УПОРЯДОЧИТЬ ПО Заказ.Дата"), "Отобрать(\"Срочный\", Ложь);", "3");
}
#[test]
fn a_field_that_nobody_knows_is_an_error() { assert!(shown(PLAIN, "Отобрать(\"Небылица\", 1);").is_err_and(|x| x.contains("Небылица"))) }
#[test]
fn a_group_of_a_filter_joins_selected_fields_and_others() {
    is(PLAIN, "Г = Список.Отбор.Элементы.Добавить(Тип(\"ГруппаЭлементовОтбораКомпоновкиДанных\"));\nГ.ТипГруппы = ТипГруппыЭлементовОтбораКомпоновкиДанных.ГруппаИли;\nОтобрать(\"Срочный\", Истина, Г);\nОтобрать(\"Когда\", Дата(2025, 5, 3, 10, 0, 0), Г);", "2,3");
}
#[test]
fn a_filter_by_a_field_in_braces() {
    let q = "ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер КАК Номер ИЗ Документ.Заказ КАК Заказ ГДЕ Заказ.Проведен {ГДЕ Заказ.Клиент.Наименование КАК Покупатель, Заказ.СуммаДокумента}";
    is(q, "", "1,2,3");
    is(q, "Отобрать(\"Покупатель\", \"ИП Каримов\");", "2");
    is(q, "Отобрать(\"СуммаДокумента\", 4500);", "3");
    is(q, "Р = Строка(Список.Отбор.ДоступныеПоляОтбора.НайтиПоле(Новый ПолеКомпоновкиДанных(\"Покупатель\")) <> Неопределено);", "Да");
}
#[test]
fn a_filter_by_a_parameter_of_the_list() {
    let q = &format!("{PLAIN} ГДЕ Заказ.СуммаДокумента >= &Сумма");
    let set = "Список.Параметры.УстановитьЗначениеПараметра(\"Сумма\", 3000);\n";
    is(q, &format!("{set}Отобрать(\"ПараметрыДанных.Сумма\", 3000);"), "2,3");
    is(q, &format!("{set}Отобрать(\"ПараметрыДанных.Сумма\", 1);"), "");
    is(&format!("{PLAIN} {{ГДЕ Заказ.СуммаДокумента >= &Сумма}}"), "Отобрать(\"ПараметрыДанных.Сумма\", Неопределено);", "1,2,3");
}
#[test]
fn a_field_in_the_braces_of_an_inner_query() {
    is("ВЫБРАТЬ В.Ссылка, В.Номер КАК Номер ИЗ (ВЫБРАТЬ З.Ссылка, З.Номер, З.Клиент ИЗ Документ.Заказ КАК З {ГДЕ З.Срочный КАК Спешка}) КАК В", "Отобрать(\"Спешка\", Истина);", "2");
}
#[test]
fn a_condition_in_braces_works_when_its_parameter_is_set() {
    let q = &format!("{PLAIN} {{ГДЕ Заказ.СуммаДокумента >= &Сумма}}");
    is(q, "", "1,2,3");
    is(q, "Список.Параметры.УстановитьЗначениеПараметра(\"Сумма\", 3000);", "2,3");
    is(q, "Список.Параметры.УстановитьЗначениеПараметра(\"Сумма\", 3000); Список.Параметры.Элементы[0].Использование = Ложь;", "1,2,3");
}
#[test]
fn a_parameter_that_nobody_has_set_is_undefined() {
    // nothing is less than any value
    is(&format!("{PLAIN} ГДЕ Заказ.СуммаДокумента >= &Сумма"), "", "1,2,3");
    is(&format!("{PLAIN} ГДЕ НЕ &Все И &Все ИЛИ НЕ &Все И Заказ.Срочный"), "", "2");
    is(&format!("{PLAIN} ГДЕ &Сумма = НЕОПРЕДЕЛЕНО ИЛИ Заказ.СуммаДокумента >= &Сумма"), "", "1,2,3");
    is(&format!("{PLAIN} ГДЕ ВЫБОР КОГДА &Все ТОГДА ИСТИНА ИНАЧЕ Заказ.Срочный КОНЕЦ"), "", "2");
    is(&format!("{PLAIN} ГДЕ НЕ Заказ.Ссылка В (&Кроме) И Заказ.Дата > &После И Заказ.Клиент = &Кто"), "", "");
}
#[test]
fn a_join_in_braces_is_there_only_when_it_is_needed() {
    // each client has bought something, but the rows are not repeated
    let q = "ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер КАК Номер ИЗ Документ.Заказ КАК Заказ {ВНУТРЕННЕЕ СОЕДИНЕНИЕ Справочник.Товары КАК Т ПО (Т.Цена <= Заказ.СуммаДокумента)} {ГДЕ Т.Наименование КАК Товар}";
    is(q, "", "1,2,3");
    is(q, "Отобрать(\"Товар\", \"Цепь\");", "2,3");
}
#[test]
fn columns_without_a_value_stand_in_a_union_with_any_other() {
    is("ВЫБРАТЬ Заказ.Ссылка, NULL КАК Номер, NULL КАК Кто ИЗ Документ.Заказ КАК Заказ ГДЕ ЛОЖЬ ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ NULL, NULL, NULL ГДЕ ЛОЖЬ ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер, Заказ.Клиент ИЗ Документ.Заказ КАК Заказ", "", "1,2,3");
}
#[test]
fn a_column_of_texts_begins_without_a_value() {
    is("ВЫБРАТЬ NULL КАК Ссылка, NULL КАК Номер, NULL КАК Имя ГДЕ ЛОЖЬ ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ NULL, NULL, NULL ГДЕ ЛОЖЬ ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер, Заказ.Клиент.Наименование ИЗ Документ.Заказ КАК Заказ", "", "1,2,3");
}
#[test]
fn a_schema_offers_the_fields_in_braces_for_its_filter() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let code = bsl_text! {
        |С = Новый СхемаКомпоновкиДанных;
        |Ист = С.ИсточникиДанных.Добавить(); Ист.Имя = "И"; Ист.ТипИсточникаДанных = "Local";
        |Н = С.НаборыДанных.Добавить(Тип("НаборДанныхЗапросСхемыКомпоновкиДанных")); Н.Имя = "Н"; Н.ИсточникДанных = "И";
        |Н.Запрос = "ВЫБРАТЬ Заказ.СуммаДокумента КАК Сумма ИЗ Документ.Заказ КАК Заказ {ГДЕ Заказ.Срочный КАК Спешка}";
        |П = Н.Поля.Добавить(Тип("ПолеНабораДанныхСхемыКомпоновкиДанных")); П.Поле = "Сумма"; П.ПутьКДанным = "Сумма";
        |К = Новый КомпоновщикНастроекКомпоновкиДанных; К.Инициализировать(Новый ИсточникДоступныхНастроекКомпоновкиДанных(С));
        |Есть = К.Настройки.ДоступныеПоляОтбора.НайтиПоле(Новый ПолеКомпоновкиДанных("Спешка")) <> Неопределено;
        |Выбор = К.Настройки.ДоступныеПоляВыбора.НайтиПоле(Новый ПолеКомпоновкиДанных("Спешка")) <> Неопределено;
        |Д = К.Настройки.Структура.Добавить(Тип("ГруппировкаКомпоновкиДанных"));
        |В = К.Настройки.Выбор.Элементы.Добавить(Тип("ВыбранноеПолеКомпоновкиДанных")); В.Поле = Новый ПолеКомпоновкиДанных("Сумма");
        |Д.Выбор.Элементы.Добавить(Тип("АвтоВыбранноеПолеКомпоновкиДанных"));
        |О = К.Настройки.Отбор.Элементы.Добавить(Тип("ЭлементОтбораКомпоновкиДанных")); О.ЛевоеЗначение = Новый ПолеКомпоновкиДанных("Спешка"); О.ПравоеЗначение = Истина;
        |М = Новый КомпоновщикМакетаКомпоновкиДанных; М = М.Выполнить(С, К.Настройки,,, Тип("ГенераторМакетаКомпоновкиДанныхДляКоллекцииЗначений"));
        |Пр = Новый ПроцессорКомпоновкиДанных; Пр.Инициализировать(М);
        |Т = Новый ТаблицаЗначений; Вывод = Новый ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений; Вывод.УстановитьОбъект(Т); Вывод.Вывести(Пр);
        |Р = "" + Есть + Выбор + Т.Количество() + ":" + Т[0].Сумма;
    };
    let r = i.call_export("Проба.Пуск", vec![Value::str(code)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string());
    assert_eq!(r.as_deref(), Ok("ДаНет1:3000"));
}
#[test]
fn a_filter_by_a_column_that_is_always_empty() {
    let q = "ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер КАК Номер, ВЫРАЗИТЬ(NULL КАК ЧИСЛО(10, 2)) КАК Курс ИЗ Документ.Заказ КАК Заказ";
    is(q, "Отобрать(\"Курс\", 5);", "");
    is(q, "Отобрать(\"Курс\", Неопределено);", "");
}

#[test]
fn an_order_by_a_field_that_the_list_does_not_select() {
    const NO_DATE: &str = "ВЫБРАТЬ Заказ.Ссылка, Заказ.Номер КАК Номер ИЗ Документ.Заказ КАК Заказ";
    let by = |f: &str, down: bool| format!("У = Список.Порядок.Элементы.Добавить(Тип(\"ЭлементПорядкаКомпоновкиДанных\"));\nУ.Поле = Новый ПолеКомпоновкиДанных(\"{f}\");\nУ.ТипУпорядочивания = НаправлениеСортировкиКомпоновкиДанных.{};", if down { "Убыв" } else { "Возр" });
    for q in [PLAIN, NO_DATE] {
        // by the main table: through the reference, or by the column with another name
        assert_eq!(in_order(q, &by("СуммаДокумента", true)).as_deref(), Ok("3,2,1"), "{q}");
        assert_eq!(in_order(q, &by("Дата", false)).as_deref(), Ok("1,2,3"), "{q}");
        assert_eq!(in_order(q, &(by("Клиент.Наименование", false) + &by("Номер", true))).as_deref(), Ok("2,3,1"), "{q}");
    }
    // nobody has said how: the newest first, though the date has another name here
    assert_eq!(in_order(PLAIN, "").as_deref(), Ok("3,2,1"));
    // neither the date nor the reference is here: such an order is left out
    assert_eq!(in_order("ВЫБРАТЬ Заказ.Номер КАК Номер ИЗ Документ.Заказ КАК Заказ", &(by("Дата", true) + &by("Номер", true))).as_deref(), Ok("3,2,1"));
}

/// A form of `tests/kinds` with these elements and attributes.
fn form_at(c: &Copy, at: &str, items: &str, attrs: &str, module: &str) {
    c.write(&format!("{at}/Ext/Form.xml"), &format!("<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><Events><Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event></Events><ChildItems>{items}</ChildItems><Attributes>{attrs}</Attributes></Form>"));
    c.write(&format!("{at}/Ext/Form/Module.bsl"), &format!("&НаСервере\nПроцедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)\n{module}\nКонецПроцедуры\n"));
    let name = at.rsplit('/').next().unwrap();
    c.write(&format!("{at}.xml"), &format!("<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><Form><Properties><Name>{name}</Name><FormType>Managed</FormType></Properties></Form></MetaDataObject>"));
}
fn field(table: &str, name: &str, path: &str) -> String { format!("<LabelField name=\"{table}{name}\" id=\"9\"><DataPath>{path}</DataPath></LabelField>") }
/// The cells of a row, and that the form knows each of their fields.
fn cells(i: &Interp, name: &str, columns: &[&str], row: usize) -> Vec<String> {
    let f = i.create_form(name, &Value::Undefined).unwrap().unwrap();
    let at = |n: &str| form(&f).items.borrow().iter().position(|x| x.name == n).unwrap();
    let table = form(&f).items.borrow().iter().position(|x| x.what == What::Table).unwrap();
    assert!(i.count_rows(&f, table).unwrap() > row);
    columns.iter().map(|n| { let path = form(&f).items.borrow()[at(n)].path.clone(); assert!(i.path_field(&f, &path).is_some(), "{path}"); i.show_text(&f, at(n), Some(row)) }).collect()
}
#[test]
fn a_list_of_a_journal_says_what_kind_a_document_is() {
    let c = Copy::of("kinds");
    let table = format!("<Table name=\"Список\" id=\"1\"><DataPath>Список</DataPath><ChildItems>{}{}</ChildItems></Table>", field("Список", "Тип", "Список.Type"), field("Список", "Деньги", "Список.Деньги"));
    form_at(&c, "DocumentJournals/Продажи/Forms/Окно", &table, "<Attribute name=\"Список\" id=\"1\"><Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute><Settings xsi:type=\"DynamicList\"><ManualQuery>false</ManualQuery><DynamicDataRead>true</DynamicDataRead><MainTable>DocumentJournal.Продажи</MainTable></Settings></Attribute>", "");
    let i = c.open();
    i.call_export("Проба.Пуск", vec![Value::str("Д = Документы.Оплата.СоздатьДокумент(); Д.Дата = Дата(2026, 1, 5); Д.Сумма = 40; Д.Записать(); Р = 1;")]).unwrap();
    assert_eq!(cells(&i, "ЖурналДокументов.Продажи.Форма.Окно", &["СписокТип", "СписокДеньги"], 0), ["Оплата", "40,00"]);
}
#[test]
fn a_tree_in_an_attribute_of_the_object_has_columns_of_the_form() {
    let c = Copy::of("kinds");
    let at = "DataProcessors/Расчет.xml";
    let old = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &old.replacen("<ChildObjects>", "<ChildObjects><Attribute uuid=\"9cc08c3a-6aad-5639-8dc7-9bc6b37d0e01\"><Properties><Name>Правила</Name><Type><v8:Type>v8:ValueTree</v8:Type></Type></Properties></Attribute>", 1));
    let table = format!("<Table name=\"Правила\" id=\"1\"><Representation>Tree</Representation><DataPath>Объект.Правила</DataPath><ChildItems>{}{}</ChildItems></Table>", field("Правила", "Имя", "Объект.Правила.Имя"), field("Правила", "Брать", "Объект.Правила.Брать"));
    let attrs = "<Attribute name=\"Объект\" id=\"1\"><Type><v8:Type>cfg:DataProcessorObject.Расчет</v8:Type></Type><MainAttribute>true</MainAttribute><Columns><AdditionalColumns table=\"Объект.Правила\"><Column name=\"Имя\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Column><Column name=\"Брать\" id=\"2\"><Type><v8:Type>xs:boolean</v8:Type></Type></Column></AdditionalColumns></Columns></Attribute>";
    form_at(&c, "DataProcessors/Расчет/Forms/Окно", &table, attrs, "С = Объект.Правила.ПолучитьЭлементы().Добавить();\nС.Имя = \"Первое\";\nС.Брать = Истина;");
    assert_eq!(cells(&c.open(), "Обработка.Расчет.Форма.Окно", &["ПравилаИмя", "ПравилаБрать"], 0), ["Первое", "Да"]);
}
#[test]
fn a_table_over_the_settings_of_a_person() {
    let c = Copy::of("kinds");
    let names = ["Use", "SettingPicture", "Setting", "ComparisonType", "ValuePicture", "Value", "EditInReportForm"];
    let table = format!("<Table name=\"Т\" id=\"1\"><DataPath>Сборка.UserSettings</DataPath><ChildItems>{}</ChildItems></Table>", names.iter().map(|n| field("Т", n, &format!("Сборка.UserSettings.{n}"))).collect::<String>());
    form_at(&c, "DataProcessors/Расчет/Forms/Окно", &table, "<Attribute name=\"Сборка\" id=\"1\"><Type><v8:Type>dcsset:SettingsComposer</v8:Type></Type></Attribute>",
        "О = Сборка.Настройки.Отбор.Элементы.Добавить(Тип(\"ЭлементОтбораКомпоновкиДанных\"));\nО.ЛевоеЗначение = Новый ПолеКомпоновкиДанных(\"Склад\");\nО.ВидСравнения = ВидСравненияКомпоновкиДанных.Равно;\nО.ПравоеЗначение = \"Главный\";\nО.Использование = Истина;\nО.РежимОтображения = РежимОтображенияЭлементаНастройкиКомпоновкиДанных.БыстрыйДоступ;\nО.ИдентификаторПользовательскойНастройки = \"а1\";");
    let columns: Vec<String> = names.iter().map(|n| format!("Т{n}")).collect();
    let columns: Vec<&str> = columns.iter().map(String::as_str).collect();
    assert_eq!(cells(&c.open(), "Обработка.Расчет.Форма.Окно", &columns, 0), ["Да", "", "Склад", "Равно", "", "Главный", "Да"]);
}
