//! Small things that large configurations ask of the platform, each on a small configuration of the tests.
use andoza::bsl_text;
use registr::form::{Ask, form};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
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
        let c = Self(std::env::temp_dir().join(format!("registr-gaps-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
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
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Проба.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).as_deref(), Ok(want), "\n{text}") }
fn opened(i: &Interp) -> Rc<Obj> { i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).expect("a form opens") }
/// A method of a form, its answer as a text.
#[track_caller]
fn ask(i: &Interp, f: &Rc<Obj>, method: &str) -> String { let v = i.call_method(&Value::Obj(f.clone()), method, vec![]).unwrap_or_else(|x| panic!("{method}: {x}")); i.text(&v).unwrap().replace('\u{a0}', "") }

const ORDER: &str = "Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl";
const ORDERS: &str = "Documents/Заказ/Forms/ФормаСписка/Ext/Form/Module.bsl";
/// The configuration `forms` with three orders and these additions to the modules of its forms; the form of a new order is open.
fn order(text: &str) -> (Copy, Interp, Rc<Obj>) {
    let c = Copy::of("forms");
    c.more(ORDER, text);
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let m = i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap();
    i.object_form(m, None).unwrap();
    let f = opened(&i);
    (c, i, f)
}

#[test]
fn the_type_of_form_data_depends_on_the_side() {
    let (_c, i, f) = order(bsl_text! {
        |&НаКлиенте
        |Функция УКлиента() Экспорт
        |Возврат ТипЗнч(Объект) = Тип("ДанныеФормыСтруктура");
        |КонецФункции
        |&НаСервере
        |Функция УСервера() Экспорт
        |Возврат ТипЗнч(Объект) = Тип("ДанныеФормыСтруктура");
        |КонецФункции
    });
    assert_eq!(ask(&i, &f, "УКлиента"), "Да");
    assert_eq!(ask(&i, &f, "УСервера"), "Нет");
}
#[test]
fn a_table_of_a_form_says_its_column() {
    let (_c, i, f) = order(bsl_text! {
        |&НаКлиенте
        |Функция Колонка() Экспорт
        |Возврат Элементы.Товары.ТекущийЭлемент.Имя;
        |КонецФункции
    });
    let first = ask(&i, &f, "Колонка");
    assert!(first.starts_with("Товары"), "{first}");
}
#[test]
fn an_order_is_held_by_its_form() {
    let (_c, i, f) = order(bsl_text! {
        |&НаКлиенте
        |Функция Держать() Экспорт
        |ЗаблокироватьДанныеФормыДляРедактирования();
        |Объект.Клиент = ПредопределенноеЗначение("Справочник.Клиенты.ПустаяСсылка");
        |РазблокироватьДанныеФормыДляРедактирования();
        |Возврат 1;
        |КонецФункции
    });
    assert_eq!(ask(&i, &f, "Держать"), "1");
}
#[test]
fn a_list_gives_the_schema_and_the_settings_it_runs_by() {
    let c = Copy::of("forms");
    c.more(ORDERS, bsl_text! {
        |&НаСервере
        |Функция Исполняемое() Экспорт
        |Схема = Элементы.Список.ПолучитьИсполняемуюСхемуКомпоновкиДанных();
        |Настройки = Элементы.Список.ПолучитьИсполняемыеНастройкиКомпоновкиДанных();
        |Макет = (Новый КомпоновщикМакетаКомпоновкиДанных).Выполнить(Схема, Настройки, , , Тип("ГенераторМакетаКомпоновкиДанныхДляКоллекцииЗначений"));
        |Процессор = Новый ПроцессорКомпоновкиДанных;
        |Процессор.Инициализировать(Макет);
        |Вывод = Новый ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений;
        |Таблица = Новый ТаблицаЗначений;
        |Вывод.УстановитьОбъект(Таблица);
        |Вывод.Вывести(Процессор);
        |Возврат Таблица.Количество();
        |КонецФункции
    });
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert_eq!(ask(&i, &f, "Исполняемое"), "3");
}
#[test]
fn a_command_without_a_handler_does_nothing() {
    let c = Copy::of("forms");
    let at = "Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replace("</Commands>", "<Command name=\"Пустая\" id=\"901\"></Command></Commands>"));
    let i = c.open();
    let f = i.open_named("Документ.Заказ.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap();
    i.command(&f, "Form.Command.Пустая").unwrap();
    assert!(i.command(&f, "Form.Command.Нет").is_err());
}
#[test]
fn a_standard_command_opens_a_common_form() {
    let c = Copy::of("forms");
    copy(&tests("rights/CommonForms"), &c.0.join("CommonForms"));
    let i = c.open();
    let f = i.open_named("Документ.Заказ.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap();
    i.command(&f, "CommonForm.СписокТоваров.StandardCommand.Open").unwrap();
    assert!(form(&opened(&i)).items.borrow().iter().any(|x| x.name == "СписокНаименование"));
}
#[test]
fn a_reference_knows_what_is_above_it() {
    let c = Copy::of("kinds");
    let i = c.open();
    let two = "Г = Справочники.Клиенты.СоздатьГруппу(); Г.Наименование = \"Опт\"; Г.Записать(); К = Справочники.Клиенты.СоздатьЭлемент(); К.Наименование = \"Восток\"; К.ИНН = \"123456789\"; К.Родитель = Г.Ссылка; К.Записать(); К = К.Ссылка; Г = Г.Ссылка;";
    is(&i, &format!("{two} Р = \"\" + Г.Уровень() + К.Уровень() + \" \" + К.ПолноеНаименование() + \" \" + К.ПринадлежитЭлементу(Г) + Г.ПринадлежитЭлементу(К);"), "01 Опт/Восток ДаНет");
    is(&i, "К = Справочники.Клиенты.НайтиПоНаименованию(\"Восток\"); Р = К.ПолныйКод() = К.Родитель.Код + \"/\" + К.Код;", "Да");
}
#[test]
fn a_selection_finds_the_next_record() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let from = "З = Новый Запрос(\"ВЫБРАТЬ Т.Наименование КАК Имя, Т.Цена КАК Цена ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Цена\"); В = З.Выполнить().Выбрать();";
    is(&i, &format!("{from} Р = \"\" + В.НайтиСледующий(\"Цепь\", \"Имя\") + В.Цена + В.НайтиСледующий(\"Цепь\", \"Имя\");"), "Да2400,5Нет");
    is(&i, &format!("{from} Р = \"\" + В.НайтиСледующий(Новый Структура(\"Имя, Цена\", \"Кольцо\", 1500)) + В.Имя;"), "ДаКольцо");
    assert!(run(&i, &format!("{from} В.НайтиСледующий(1, \"Нет\");")).unwrap_err().contains("Нет"));
}
#[test]
fn the_least_and_the_greatest_of_booleans() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    is(&i, "В = Новый Запрос(\"ВЫБРАТЬ МИНИМУМ(Т.Срочный) КАК М, МАКСИМУМ(Т.Срочный) КАК Б ИЗ Документ.Заказ КАК Т\"); В = В.Выполнить().Выбрать(); В.Следующий(); Р = \"\" + В.М + В.Б + ТипЗнч(В.Б);", "НетДаБулево");
}
#[test]
fn a_handler_may_name_more_parameters_than_it_is_given() {
    let c = Copy::of("kinds");
    c.more("Catalogs/Клиенты/Ext/ObjectModule.bsl", bsl_text! {
        |Процедура ПередЗаписью(Отказ, Замещение, Лишний)
        |Если Лишний <> Неопределено Тогда
        |Отказ = Истина;
        |КонецЕсли;
        |КонецПроцедуры
    });
    let i = c.open();
    is(&i, "К = Справочники.Клиенты.СоздатьЭлемент(); К.Наименование = \"Юг\"; К.ИНН = \"123456789\"; К.Записать(); Р = К.Ссылка.Пустая();", "Нет");
}
#[test]
fn small_things_of_the_language() {
    let c = Copy::of("forms");
    let i = c.open();
    is(&i, "П = Новый ПотокВПамяти(ПолучитьБуферДвоичныхДанныхИзСтроки(\"{\"\"а\"\": 5}\")); Ч = Новый ЧтениеJSON; Ч.ОткрытьПоток(П); Р = ПрочитатьJSON(Ч).а;", "5");
    is(&i, "Р = ХранилищеПользовательскихНастроекДинамическихСписков; Р.Сохранить(\"Список\", \"\", 7); Р = Р.Загрузить(\"Список\", \"\");", "7");
    is(&i, "Р = ПолучитьСеансыИнформационнойБазы().Количество() > 0;", "Да");
    is(&i, "Д = Новый ДиалогРедактированияСтандартногоПериода; Д.Период.ДатаНачала = '20250501'; Р = Д.Период.ДатаНачала;", "01.05.2025 0:00:00");
    is(&i, "Т = Новый ТаблицаЗначений; Д = Новый ДеревоЗначений; Р = РежимПроверкиОтзываTLSСертификатаСервера.Строгий;", "Строгий");
}
#[test]
fn an_archive_is_made_in_memory() {
    let c = Copy::of("forms");
    c.write("a.txt", "привет");
    let i = c.open();
    let file = c.0.join("a.txt").to_string_lossy().into_owned();
    is(&i, &format!("З = Новый ЗаписьZipФайла(); З.Добавить(\"{file}\"); Д = З.ПолучитьДвоичныеДанные(); Ч = Новый ЧтениеZipФайла(Д.ОткрытьПотокДляЧтения()); Р = Ч.Элементы[0].Имя;"), "a.txt");
}
#[test]
fn a_text_document_is_shown() {
    let c = Copy::of("forms");
    let i = c.open();
    is(&i, "Т = Новый ТекстовыйДокумент; Т.УстановитьТекст(\"раз\" + Символы.ПС + \"два\"); Т.Показать(\"Слова\"); Р = 1;", "1");
    assert!(matches!(&i.asks.borrow()[..], [Ask::Sheet { title, .. }] if title == "Слова"));
}
#[test]
fn what_is_passed_over_is_listed() {
    let list = |p: &Path| registr::unread::Unread::of(p).unwrap();
    assert_eq!(list(&tests("cfg")), Default::default());
    let c = Copy::of("cfg");
    c.write("WSReferences/Обмен.xml", "<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><WSReference><Properties><Name>Обмен</Name></Properties></WSReference></MetaDataObject>");
    let at = "Catalogs/Склады.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replacen("</Properties>", "<Невиданное>Да</Невиданное><Пустое/></Properties>", 1));
    let found = list(&c.0);
    assert_eq!(found.folders.into_iter().collect::<Vec<_>>(), [("WSReferences".to_string(), 1)]);
    assert_eq!(found.tags.into_iter().collect::<Vec<_>>(), [("Catalog.Невиданное".to_string(), 1)]);
}
/// A text and `Неопределено` in one expression, `Предопределенный` compared with a value: PostgreSQL is strict about both.
#[test]
fn undefined_beside_plain_values() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    for (q, want) in [
        ("ЕСТЬNULL(МАКСИМУМ(Т.Наименование), НЕОПРЕДЕЛЕНО) КАК А ИЗ Справочник.Товары КАК Т", "1 Цепь"),
        ("ЕСТЬNULL(МАКСИМУМ(Т.Наименование), НЕОПРЕДЕЛЕНО) КАК А ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена = 7", "1 "),
        ("Т.Наименование КАК А ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование В (НЕОПРЕДЕЛЕНО)", "0 "),
        ("Т.Цена КАК А ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена <> НЕОПРЕДЕЛЕНО И Т.Цена = 990", "1 990"),
        ("ВЫБОР КОГДА Т.Цена = 990 ТОГДА Т.Цена ИНАЧЕ НЕОПРЕДЕЛЕНО КОНЕЦ КАК А ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена = 990 ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ НЕОПРЕДЕЛЕНО", "2 990"),
        ("МАКСИМУМ(Т.Клиент) = МИНИМУМ(Т.Клиент) КАК А ИЗ Документ.Заказ КАК Т ГДЕ Т.Срочный", "1 Да"),
        ("МАКСИМУМ(ВЫБОР КОГДА Т.Цена = 990 ТОГДА Т.Цена ИНАЧЕ Т.Наименование КОНЕЦ) КАК А ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена = 990", "1 990"),
        ("Т.Наименование КАК А ИЗ Справочник.Клиенты КАК Т ГДЕ Т.Предопределенный = ИСТИНА", "0 "),
    ] {
        is(&i, &format!("Т = Новый Запрос(\"ВЫБРАТЬ {q}\"); Т = Т.Выполнить().Выгрузить(); Р = \"\" + Т.Количество() + \" \" + ?(Т.Количество() = 0, \"\", Т[0].А);"), want);
    }
}
/// The form looks every three seconds whether its job is done: the start without a window waits for it.
#[test]
fn the_start_waits_for_a_form_that_looks_after_a_job() {
    let c = Copy::of("forms");
    c.write("Ext/ManagedApplicationModule.bsl", bsl_text! {
        |Процедура ПриНачалеРаботыСистемы()
        |ОткрытьФорму("Документ.Заказ.ФормаСписка");
        |ПодключитьОбработчикОжидания("Дальше", 3, Истина);
        |КонецПроцедуры
        |Процедура Дальше() Экспорт
        |Сообщить("готово");
        |КонецПроцедуры
        |
    });
    let i = c.open();
    let said = std::cell::RefCell::new(vec![]);
    assert!(i.begin_alone(&|x| said.borrow_mut().push(x)).unwrap().0);
    assert!(said.borrow().iter().any(|x| x == "сообщение: готово"), "{:?}", said.borrow());
}

/// `ЗаписьFastInfoset` and `ЧтениеFastInfoset`: a value and an object go into bytes and come back; bytes that are no such document say so.
#[test]
fn xml_goes_into_short_bytes() {
    let c = Copy::of("kinds");
    let i = c.open();
    let write = "З = Новый ЗаписьFastInfoset; З.УстановитьДвоичныеДанные(); З.ЗаписатьОбъявлениеXML(); ";
    let read = "Ч = Новый ЧтениеFastInfoset; Ч.УстановитьДвоичныеДанные(Д); ";
    let back = |t: &str| run(&i, t).unwrap();
    assert_eq!(back(&format!("{write} ЗаписатьXML(З, Новый Структура(\"А,Б\", 5, \"Ş < ж\")); Д = З.Закрыть(); {read} С = ПрочитатьXML(Ч); Р = \"\" + ТипЗнч(Д) + \"|\" + С.А + \"|\" + С.Б + \"|\" + ТипЗнч(З) + \"|\" + ТипЗнч(Ч);")), "Двоичные данные|5|Ş < ж|ЗаписьFastInfoset|ЧтениеFastInfoset");
    // node by node, through a file and through a stream
    let nodes = "Пока Ч.Прочитать() Цикл Если Ч.ТипУзла = ТипУзлаXML.НачалоЭлемента Тогда Р = Р + Ч.ЛокальноеИмя + \"(\" + Ч.ЗначениеАтрибута(\"к\") + \")\"; ИначеЕсли Ч.ТипУзла = ТипУзлаXML.Текст Тогда Р = Р + Ч.Значение; КонецЕсли КонецЦикла; Ч.Закрыть();";
    let some = "З.ЗаписатьНачалоЭлемента(\"а\"); З.ЗаписатьАтрибут(\"к\", \"1\"); З.ЗаписатьТекст(\"т\"); З.ЗаписатьНачалоЭлемента(\"а\"); З.ЗаписатьАтрибут(\"к\", \"1\"); З.ЗаписатьКонецЭлемента(); З.ЗаписатьКонецЭлемента();";
    assert_eq!(back(&format!("Р = \"\"; Ф = ПолучитьИмяВременногоФайла(\"fi\"); З = Новый ЗаписьFastInfoset; З.ОткрытьФайл(Ф); {some} З.Закрыть(); Ч = Новый ЧтениеFastInfoset; Ч.ОткрытьФайл(Ф); {nodes} УдалитьФайлы(Ф);")), "а(1)та(1)");
    assert_eq!(back(&format!("Р = \"\"; П = Новый ПотокВПамяти; З = Новый FastInfosetWriter; З.ОткрытьПоток(П); {some} З.Закрыть(); Д = П.ЗакрытьИПолучитьДвоичныеДанные(); {read} {nodes}")), "а(1)та(1)");
    assert!(run(&i, &format!("Д = ПолучитьДвоичныеДанныеИзСтроки(\"<a/>\"); {read}")).unwrap_err().contains("FastInfoset"));
    assert!(run(&i, "З = Новый ЗаписьFastInfoset; З.УстановитьСтроку();").is_err());
}
/// A column that the database has no place for does not hinder a query that does without it.
#[test]
fn a_list_in_a_column_is_left_out_of_a_query() {
    let c = Copy::of("kinds");
    let i = c.open();
    let q = |f: &str| run(&i, &format!("Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"А\", Новый ОписаниеТипов(\"Число\")); Т.Колонки.Добавить(\"Л\"); С = Т.Добавить(); С.А = 7; С.Л = Новый СписокЗначений; З = Новый Запрос(\"ВЫБРАТЬ Т.{f} КАК Х ПОМЕСТИТЬ В ИЗ &Т КАК Т; ВЫБРАТЬ В.Х ИЗ В КАК В\"); З.УстановитьПараметр(\"Т\", Т); Р = З.Выполнить().Выгрузить()[0].Х;"));
    assert_eq!(q("А").unwrap(), "7");
    assert!(q("Л").unwrap_err().contains("Л"));
}
/// A key of a record has a link; the link leads to the list of the register.
#[test]
fn a_key_of_a_record_has_a_link() {
    let c = Copy::of("kinds");
    let i = c.open();
    let m = i.cfg.objects.iter().position(|o| o.kind == registr::meta::Kind::Info).unwrap();
    let t = run(&i, &format!("Р = ПолучитьНавигационнуюСсылку(РегистрыСведений.{}.СоздатьКлючЗаписи(Новый Структура));", i.cfg.objects[m].name)).unwrap();
    assert!(t.starts_with(&format!("e1cib/data/РегистрСведений.{}?", i.cfg.objects[m].name)), "{t}");
    assert_eq!(i.goal(&t).unwrap(), registr::links::Goal::Section(m));
}
/// What the text of a query does not ask for may be anything; a message takes the properties of another; objects have a word for the history of data.
#[test]
fn messages_parameters_and_the_history() {
    let c = Copy::of("kinds");
    let i = c.open();
    let q = |t: &str| run(&i, &format!("З = Новый Запрос(\"{t}\"); З.УстановитьПараметр(\"Инт\", Новый СтандартныйПериод); З.УстановитьПараметр(\"Интервал\", 5); Р = З.Выполнить().Выгрузить()[0].Х;"));
    assert_eq!(q("ВЫБРАТЬ &Интервал КАК Х").unwrap(), "5");
    assert!(q("ВЫБРАТЬ &Инт КАК Х, &Интервал КАК У").unwrap_err().contains("Инт"));
    is(&i, "А = Новый СообщениеПользователю; А.Текст = \"т\"; А.Поле = \"п\"; Б = Новый СообщениеПользователю; ЗаполнитьЗначенияСвойств(Б, А); Р = Б.Текст + Б.Поле;", "тп");
    let r = i.cfg.objects.iter().find(|o| o.kind == registr::meta::Kind::Info).unwrap().name.clone();
    is(&i, &format!("Н = РегистрыСведений.{r}.СоздатьНаборЗаписей(); Н.ЗаписьИсторииДанных.ПредставленияПолейДополнительныхДанных.Вставить(\"а\", \"б\"); М = РегистрыСведений.{r}.СоздатьНаборЗаписей(); Р = Н.ЗаписьИсторииДанных.ПредставленияПолейДополнительныхДанных.Получить(\"а\") + М.ЗаписьИсторииДанных.ПредставленияПолейДополнительныхДанных.Количество();"), "б0");
}
/// `FillFromFillingValue`: a list held to one value makes new things with it, unless the field refuses.
#[test]
fn a_new_thing_takes_the_values_of_the_filter() {
    let c = Copy::of("forms");
    let at = "Documents/Заказ.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replace("<Name>ПричинаСрочности</Name>", "<Name>ПричинаСрочности</Name><FillFromFillingValue>false</FillFromFillingValue>").replace("<Name>Срочный</Name>", "<Name>Срочный</Name><FillFromFillingValue>true</FillFromFillingValue>"));
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let client = i.call_export("Проба.Пуск", vec![Value::str("Р = Справочники.Клиенты.НайтиПоНаименованию(\"ИП Каримов\");")]).unwrap();
    let with = i.call_export("Проба.Пуск", vec![Value::str("Р = Новый Структура(\"Отбор\", Новый Структура(\"Клиент, Срочный, ПричинаСрочности\", А, Истина, \"Свадьба\"));"), client.clone()]).unwrap();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &with).unwrap().unwrap();
    let t = form(&f).items.borrow().iter().position(|i| i.name == "Список").unwrap();
    assert!(i.add_row(&f, t, false).unwrap());
    let o = i.main_value(&opened(&i)).unwrap();
    let is = |n: &str| i.get(&o, n).unwrap();
    assert!(is("клиент").eq(&client) && matches!(is("срочный"), Value::Bool(true)));
    assert!(matches!(is("причинасрочности"), Value::Str(s) if s.is_empty()));
}
/// What is typed into a field that finds nothing is the name of the new item, though names do not take values of filters.
#[test]
fn a_typed_name_reaches_the_new_item() {
    let c = Copy::of("kinds");
    let i = c.open();
    let v = |t: &str| i.text(&i.call_export("Проба.Пуск", vec![Value::str(t)]).unwrap()).unwrap();
    let m = i.cfg.objects.iter().position(|o| o.name == "Клиенты").unwrap();
    let params = i.call_export("Проба.Пуск", vec![Value::str("Р = Новый Структура(\"ТекстЗаполнения\", \"Ольга\");")]).unwrap();
    let f = registr::ui::Form::begun(&i, m, &params).unwrap();
    let k = f.fields.iter().position(|f| f.low == "наименование").unwrap();
    assert!(matches!(&f.cells[k].edit, registr::ui::Edit::Text(t) if t == "Ольга"));
    assert_eq!(v("О = Справочники.Клиенты.СоздатьЭлемент(); О.Заполнить(Новый Структура(\"Наименование\", \"Вера\")); Р = О.Наименование;"), "Вера");
}
/// A record form takes the dimensions of the filter it was opened under.
#[test]
fn a_new_record_takes_the_values_of_the_filter() {
    let c = Copy::of("kinds");
    let at = "InformationRegisters/Курсы.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replacen("<ChildObjects>", "<ChildObjects><Form>Запись</Form>", 1).replace("<Name>Курс</Name>", "<Name>Курс</Name><FillValue xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"xs:decimal\">1</FillValue>"));
    c.write("InformationRegisters/Курсы/Forms/Запись.xml", "<?xml version=\"1.0\"?><MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><Form uuid=\"d1000000-0000-4000-8000-000000000001\"><Properties><Name>Запись</Name><FormType>Managed</FormType></Properties></Form></MetaDataObject>");
    c.write("InformationRegisters/Курсы/Forms/Запись/Ext/Form.xml", "<?xml version=\"1.0\"?><Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\"><Attributes><Attribute name=\"Запись\" id=\"1\"><Type><v8:Type>cfg:InformationRegisterRecordManager.Курсы</v8:Type></Type><MainAttribute>true</MainAttribute></Attribute></Attributes></Form>");
    let i = c.open();
    let given = i.call_export("Проба.Пуск", vec![Value::str("Р = Новый Структура(\"ЗначенияЗаполнения\", Новый Структура(\"Валюта\", \"USD\"));")]).unwrap();
    let f = i.open_named("РегистрСведений.Курсы.Форма.Запись", &given).unwrap().unwrap();
    let r = i.main_value(&f).unwrap();
    assert_eq!(["валюта", "курс"].map(|n| i.text(&i.get(&r, n).unwrap()).unwrap()), ["USD", "1"]);
}
/// `RegisterRecordsDeletion`: whether a module that posts again sees what it has written before, and whether that goes away with the posting.
#[test]
fn records_of_an_earlier_posting() {
    for (way, second, gone) in [("AutoDelete", "0", "0"), ("AutoDeleteOnUnpost", "2", "0"), ("AutoDeleteOff", "2", "2")] {
        let c = Copy::of("kinds");
        let (at, module) = ("Documents/Операция.xml", "Documents/Операция/Ext/ObjectModule.bsl");
        let read = |f: &str| std::fs::read_to_string(c.0.join(f)).unwrap();
        c.write(at, &read(at).replace("<Posting>", &format!("<RegisterRecordsDeletion>{way}</RegisterRecordsDeletion><Posting>")));
        c.write(module, &read(module).replacen('\n', "\n\tСообщить(Модуль1.Сколько(Ссылка));\n", 1).replace("Модуль1", "Проба"));
        c.module("Проба", "<Server>true</Server>", bsl_text! {
            |Функция Пуск(Текст, А = Неопределено) Экспорт
            |Перем Р;
            |Выполнить(Текст);
            |Возврат Р;
            |КонецФункции
            |Функция Сколько(Кто) Экспорт
            |З = Новый Запрос("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Н ИЗ РегистрБухгалтерии.Простой КАК П ГДЕ П.Регистратор = &Кто");
            |З.УстановитьПараметр("Кто", Кто);
            |Возврат З.Выполнить().Выгрузить()[0].Н;
            |КонецФункции
            |
        });
        let i = c.open();
        let left = i.call_export("Проба.Пуск", vec![Value::str("О = Документы.Операция.СоздатьДокумент(); О.Дата = '20250101'; О.Дебет = ПланыСчетов.Основной.НайтиПоКоду(\"50\"); О.Кредит = ПланыСчетов.Основной.НайтиПоКоду(\"60\"); О.Сумма = 5; О.Записать(РежимЗаписиДокумента.Проведение); О.Записать(РежимЗаписиДокумента.Проведение); Р = Проба.Сколько(О.Ссылка); О.Записать(РежимЗаписиДокумента.ОтменаПроведения); Р = Строка(Р) + \"/\" + Проба.Сколько(О.Ссылка);")]).unwrap();
        assert_eq!((i.messages.borrow().join(","), i.text(&left).unwrap()), (format!("0,{second}"), format!("2/{gone}")), "{way}");
    }
}
/// `Владелец()` of a row is the table or the tree it stands in, with its rows.
#[test]
fn a_row_knows_where_it_stands() {
    let c = Copy::of("kinds");
    let i = c.open();
    let run = |t: &str| i.text(&i.call_export("Проба.Пуск", vec![Value::str(t)]).unwrap()).unwrap();
    assert_eq!(run("Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"А\"); Т.Добавить().А = 5; С = Т.Добавить(); С.А = 7; Р = \"\" + С.Владелец().Количество() + С.Владелец().Индекс(С) + С.Владелец()[0].А;"), "215");
    assert_eq!(run("Д = Новый ДеревоЗначений; Д.Колонки.Добавить(\"А\"); Д.Строки.Добавить(); С = Д.Строки.Добавить(); П = С.Строки.Добавить(); Р = \"\" + П.Владелец().Строки.Индекс(С) + П.Владелец().Строки.Количество();"), "12");
}
/// Rows of a tabular section pass through a nested query, and a layout of data composition may have them in its query.
#[test]
fn a_tabular_section_in_a_nested_query() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let run = |t: &str| i.text(&i.call_export("Проба.Пуск", vec![Value::str(t)]).unwrap()).unwrap().replace('\u{a0}', "");
    let direct = run("З = Новый Запрос(\"ВЫБРАТЬ З.Номер КАК Номер, З.Товары.(НомерСтроки, Количество КАК Сколько) ИЗ Документ.Заказ КАК З УПОРЯДОЧИТЬ ПО Номер\"); Р = \"\"; Для Каждого С Из З.Выполнить().Выгрузить() Цикл Р = Р + С.Номер + \":\"; Для Каждого Т Из С.Товары Цикл Р = Р + Т.НомерСтроки + \"=\" + Т.Сколько + \" \"; КонецЦикла; КонецЦикла;");
    assert!(direct.contains("1="), "{direct}");
    for fields in ["*", "В.Номер, В.Товары КАК Товары"] {
        assert_eq!(run(&format!("З = Новый Запрос(\"ВЫБРАТЬ {fields} ИЗ (ВЫБРАТЬ З.Номер КАК Номер, З.Товары.(НомерСтроки, Количество КАК Сколько) ИЗ Документ.Заказ КАК З) КАК В УПОРЯДОЧИТЬ ПО Номер\"); Р = \"\"; Для Каждого С Из З.Выполнить().Выгрузить() Цикл Р = Р + С.Номер + \":\"; Для Каждого Т Из С.Товары Цикл Р = Р + Т.НомерСтроки + \"=\" + Т.Сколько + \" \"; КонецЦикла; КонецЦикла;")), direct, "{fields}");
    }
    // a query that does not read them
    assert_eq!(run("З = Новый Запрос(\"ВЫБРАТЬ КОЛИЧЕСТВО(В.Номер) КАК Н ИЗ (ВЫБРАТЬ З.Номер КАК Номер, З.Товары.(НомерСтроки) ИЗ Документ.Заказ КАК З) КАК В\"); Р = З.Выполнить().Выгрузить()[0].Н;"), "3");
}
/// `Область.Примечание.Текст`.
#[test]
fn a_cell_has_a_note() {
    let c = Copy::of("kinds");
    let i = c.open();
    let run = |t: &str| i.text(&i.call_export("Проба.Пуск", vec![Value::str(t)]).unwrap()).unwrap();
    assert_eq!(run("Т = Новый ТабличныйДокумент; О = Т.Область(2, 3, 2, 3); О.Текст = \"Цена\"; О.Примечание.Текст = \"Без НДС\"; Р = Т.Область(2, 3, 2, 3).Примечание.Текст + \"|\" + Т.Область(1, 1, 1, 1).Примечание.Текст;"), "Без НДС|");
}
/// A form of a storage of settings that the configuration has.
#[test]
fn a_form_of_a_storage_opens() {
    let c = Copy::of("forms");
    c.write("SettingsStorages/Варианты/Forms/Выбор/Ext/Form.xml", "<?xml version=\"1.0\"?><Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\"></Form>");
    let i = c.open();
    let f = i.open_named("ХранилищеНастроек.Варианты.Форма.Выбор", &Value::Undefined).unwrap().unwrap();
    assert_eq!(i.text(&i.get(&Value::Obj(f), "имяформы").unwrap()).unwrap(), "ХранилищеНастроек.Варианты.Форма.Выбор");
}
/// A table stands on its first row as soon as it is seen, and its handler hears of it.
#[test]
fn a_list_stands_on_its_first_row() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert!(i.show_form(&f).unwrap());
    assert_eq!(form(&f).items.borrow().iter().find(|x| x.name == "Список").unwrap().row, Some(0));
}
/// What is in braces is for builders: a query runs without it.
#[test]
fn a_query_leaves_out_what_is_in_braces() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    assert_eq!(i.text(&i.call_export("Проба.Пуск", vec![Value::str("З = Новый Запрос(\"ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Н {ВЫБРАТЬ З.Клиент.*} ИЗ Документ.Заказ КАК З {ГДЕ З.Клиент}\"); Р = З.Выполнить().Выгрузить()[0].Н;")]).unwrap()).unwrap(), "3");
}
/// `ЗначениеВРеквизитФормы` fills the tree that is there: what a module has taken before sees the new rows, and a copy taken out is a copy.
#[test]
fn a_tree_of_a_form_is_filled_in_its_place() {
    let c = Copy::of("forms");
    let at = "Documents/Заказ/Forms/ФормаСписка/Ext/Form.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replace("</Attributes>", "<Attribute name=\"Дерево\" id=\"77\"><Type><v8:Type>v8:ValueTree</v8:Type></Type><Columns><Column name=\"Имя\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute></Attributes>"));
    c.more(ORDERS, bsl_text! {
        |&НаСервере
        |Функция Наполнить() Экспорт
        |Было = Дерево;
        |Д = РеквизитФормыВЗначение("Дерево");
        |Д.Строки.Добавить().Имя = "а";
        |Рано = Было.ПолучитьЭлементы().Количество();
        |Д.Строки[0].Строки.Добавить().Имя = "б";
        |ЗначениеВРеквизитФормы(Д, "Дерево");
        |Возврат "" + Рано + Было.ПолучитьЭлементы().Количество() + Было.ПолучитьЭлементы()[0].ПолучитьЭлементы()[0].Имя;
        |КонецФункции
        |
    });
    let i = c.open();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert_eq!(ask(&i, &f, "Наполнить"), "01б");
}
/// The settings a list works with know the fields of its query.
#[test]
fn running_settings_of_a_list_know_its_fields() {
    let c = Copy::of("forms");
    let at = "Documents/Заказ/Forms/ФормаСписка/Ext/Form.xml";
    let text = std::fs::read_to_string(c.0.join(at)).unwrap();
    c.write(at, &text.replacen("Список.Номер", "Список.Number", 1));
    c.more(ORDERS, bsl_text! {
        |&НаСервере
        |Функция Поля() Экспорт
        |Н = Элементы.Список.ПолучитьИсполняемыеНастройкиКомпоновкиДанных();
        |Возврат Строка(Н.Структура[0].Выбор.ДоступныеПоляВыбора.Элементы.Найти("Клиент").Поле) + " " + Строка(Н.Выбор.Элементы[0].Поле);
        |КонецФункции
        |
    });
    let i = c.open();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert_eq!(ask(&i, &f, "Поля"), "Клиент Номер");
}
/// The columns of an unloaded result keep their types: an empty table goes into the next query like a full one.
#[test]
fn an_empty_table_of_a_query_keeps_its_types() {
    let c = Copy::of("forms");
    let i = c.open();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let ask = |when: &str| i.text(&i.call_export("Проба.Пуск", vec![Value::str(&format!("З = Новый Запрос(\"ВЫБРАТЬ З.Номер, З.Дата, З.Клиент, З.СуммаДокумента ИЗ Документ.Заказ КАК З ГДЕ {when}\"); Т = З.Выполнить().Выгрузить(); В = Новый Запрос(\"ВЫБРАТЬ Т.Номер, Т.Дата, Т.Клиент, Т.СуммаДокумента ПОМЕСТИТЬ Т ИЗ &Т КАК Т; ВЫБРАТЬ ВЫРАЗИТЬ(Т.Номер КАК СТРОКА(5)) КАК Н, Т.Клиент.Наименование КАК К, ГОД(Т.Дата) + Т.СуммаДокумента КАК С ИЗ Т КАК Т\"); В.УстановитьПараметр(\"Т\", Т); Р = В.Выполнить().Выгрузить().Количество();"))]).unwrap()).unwrap();
    assert_eq!(ask("ИСТИНА"), "3");
    assert_eq!(ask("ЛОЖЬ"), "0");
}
