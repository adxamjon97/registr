//! What a person meets in the forms of a big configuration, with a tiny one of our own: rows that a module dresses, trees, colours by rules, columns that only the form has, calendars, choices of text, checks before writing.
use andoza::bsl_text;
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"";
const FORM: &str = "xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:dcscor=\"http://v8.1c.ru/8.1/data-composition-system/core\" xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
/// The configuration in a folder of its own.
struct Base { i: Interp, dir: PathBuf }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
impl std::ops::Deref for Base { type Target = Interp; fn deref(&self) -> &Interp { &self.i } }
fn put(d: &Path, name: &str, text: &str) { let p = d.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap() }
fn id() -> String { static NO: AtomicUsize = AtomicUsize::new(1); format!("5b0c7f1a-3c52-4f0e-9d5e-{:012x}", NO.fetch_add(1, Ordering::SeqCst)) }
fn words(t: &str) -> String { format!("<v8:item><v8:lang>ru</v8:lang><v8:content>{t}</v8:content></v8:item>") }
fn unit(kind: &str, props: &str, kids: &str) -> String { format!("<MetaDataObject {NS}><{kind} uuid=\"{}\"><Properties>{props}</Properties><ChildObjects>{kids}</ChildObjects></{kind}></MetaDataObject>", id()) }
fn attribute(name: &str, ty: &str) -> String { format!("<Attribute uuid=\"{}\"><Properties><Name>{name}</Name><Type><v8:Type>{ty}</v8:Type></Type></Properties></Attribute>", id()) }
/// `module`: of the server; `items`, `attrs`, `code`: of the form `Окно`.
fn base(module: &str, items: &str, attrs: &str, code: &str) -> Base {
    let d = std::env::temp_dir().join(format!("registr-seen-{}-{}", std::process::id(), id()));
    let value = |n: &str, t: &str| format!("<EnumValue uuid=\"{}\"><Properties><Name>{n}</Name><Synonym>{}</Synonym></Properties></EnumValue>", id(), words(t));
    put(&d, "Enums/Виды.xml", &unit("Enum", "<Name>Виды</Name>", &(value("Обычный", "Обычный вид") + &value("Особый", "Особый вид"))));
    let rows = format!("<TabularSection uuid=\"{}\"><Properties><Name>Части</Name></Properties><ChildObjects>{}</ChildObjects></TabularSection>", id(), attribute("Сколько", "xs:decimal"));
    let forms = "<Form>ФормаСписка</Form>";
    put(&d, "Catalogs/Вещи.xml", &unit("Catalog", "<Name>Вещи</Name><Hierarchical>true</Hierarchical><HierarchyType>HierarchyFoldersAndItems</HierarchyType><CodeLength>9</CodeLength><DescriptionLength>50</DescriptionLength><Autonumbering>true</Autonumbering><StandardAttributes><xr:StandardAttribute name=\"Description\"><xr:FillChecking>ShowError</xr:FillChecking></xr:StandardAttribute></StandardAttributes>", &(attribute("Вид", "cfg:EnumRef.Виды") + &attribute("Цена", "xs:decimal") + &rows + forms)));
    put(&d, "Catalogs/Вещи/Ext/ObjectModule.bsl", bsl_text! {
        |Перем Спросили Экспорт;
        |Процедура ПередЗаписью(Отказ)
        |  Спросили = 7;
        |КонецПроцедуры
        |
    });
    put(&d, "Catalogs/Вещи/Forms/ФормаСписка.xml", &format!("<MetaDataObject {NS}><Form uuid=\"{}\"><Properties><Name>ФормаСписка</Name><FormType>Managed</FormType></Properties></Form></MetaDataObject>", id()));
    put(&d, "Catalogs/Вещи/Forms/ФормаСписка/Ext/Form.xml", &format!("<Form {FORM}><ChildItems><Table name=\"Список\" id=\"1\"><RowPictureDataPath>Список.Номер</RowPictureDataPath><RowsPicture><xr:Ref>CommonPicture.Полоса</xr:Ref></RowsPicture><DataPath>Список</DataPath><Events><Event name=\"OnGetDataAtServer\">Получены</Event></Events><ChildItems><LabelField name=\"Имя\" id=\"2\"><DataPath>Список.Наименование</DataPath></LabelField><LabelField name=\"Вид\" id=\"3\"><DataPath>Список.Вид</DataPath></LabelField><LabelField name=\"Сколько\" id=\"4\"><DataPath>Список.Сколько</DataPath></LabelField></ChildItems></Table></ChildItems><Attributes><Attribute name=\"Список\" id=\"1\"><Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute><Settings xsi:type=\"DynamicList\"><ManualQuery>true</ManualQuery><QueryText>ВЫБРАТЬ Т.Ссылка, Т.Наименование, Т.Вид, 0 КАК Сколько, 1 КАК Номер ИЗ Справочник.Вещи КАК Т</QueryText><MainTable>Catalog.Вещи</MainTable></Settings></Attribute></Attributes></Form>"));
    put(&d, "Catalogs/Вещи/Forms/ФормаСписка/Ext/Form/Module.bsl", LIST);
    put(&d, "CommonModules/Код.xml", &unit("CommonModule", "<Name>Код</Name><Server>true</Server>", ""));
    put(&d, "CommonModules/Код/Ext/Module.bsl", &format!("Процедура Должно(Что, Чему, Где) Экспорт\n\tЕсли Что <> Чему Тогда\n\t\tВызватьИсключение Где + \": \" + Что;\n\tКонецЕсли;\nКонецПроцедуры\n{module}"));
    put(&d, "CommonForms/Окно.xml", &format!("<MetaDataObject {NS}><Form uuid=\"{}\"><Properties><Name>Окно</Name><FormType>Managed</FormType></Properties></Form></MetaDataObject>", id()));
    put(&d, "CommonForms/Окно/Ext/Form.xml", &format!("<Form {FORM}><Events><Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event></Events><ChildItems>{items}</ChildItems><Attributes>{attrs}</Attributes><Commands><Command name=\"Делай\" id=\"1\"><Title>{}</Title><Action>Делай</Action></Command></Commands></Form>", words("Делай")));
    put(&d, "CommonForms/Окно/Ext/Form/Module.bsl", if code.is_empty() { bsl_text! {
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |КонецПроцедуры
        |
    } } else { code });
    Base { i: Interp::open(&d, ":memory:").unwrap(), dir: d }
}
const LIST: &str = bsl_text! {
    |
    |&НаСервереБезКонтекста
    |Процедура Получены(ИмяЭлемента, Настройки, Строки)
    |  Ключи = Строки.ПолучитьКлючи();
    |  Если ИмяЭлемента <> "Список" Или Ключи.Количество() <> Строки.Количество() Тогда
    |    ВызватьИсключение "Строки";
    |  КонецЕсли;
    |  Для Каждого Строка Из Строки Цикл
    |    Данные = Строка.Значение.Данные;
    |    Данные.Сколько = СтрДлина(Данные["Наименование"]) + Настройки.ДополнительныеСвойства.Количество();
    |    Если Данные.Свойство("Вид") И Данные.Сколько > 3 Тогда
    |      Строка.Значение.Оформление["Имя"].УстановитьЗначениеПараметра("ЦветТекста", Новый Цвет(255, 0, 0));
    |    КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |
};
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn open(i: &Interp, name: &str) -> Rc<Obj> { let f = i.open_named(name, &Value::Undefined).unwrap().unwrap(); i.show_form(&f).unwrap(); i.asks.borrow_mut().clear(); f }
fn text(i: &Interp, f: &Rc<Obj>, name: &str, row: Option<usize>) -> String { i.show_text(f, item(f, name), row).replace('\u{a0}', "") }
fn run(i: &Interp, name: &str) { i.call_export(&format!("Код.{name}"), vec![]).unwrap_or_else(|x| panic!("{name}: {x}")); }
fn attr(name: &str, ty: &str) -> String { format!("<Attribute name=\"{name}\" id=\"1\"><Type><v8:Type>{ty}</v8:Type></Type></Attribute>") }

const THINGS: &str = bsl_text! {
    |
    |Процедура Заполнить() Экспорт
    |  Для Каждого Имя Из СтрРазделить("Ось,Рычаг", ",") Цикл
    |    Вещь = Справочники.Вещи.СоздатьЭлемент();
    |    Вещь.Наименование = Имя;
    |    Вещь.Вид = Перечисления.Виды.Особый;
    |    Вещь.Части.Добавить().Сколько = СтрДлина(Имя);
    |    Вещь.Записать();
    |    Должно(Вещь.Спросили, 7, "экспортная переменная");
    |  КонецЦикла;
    |КонецПроцедуры
    |
};
#[test]
fn a_module_changes_and_dresses_the_rows_of_a_list() {
    let i = base(THINGS, "", "", "");
    run(&i, "Заполнить");
    let f = open(&i, "Справочник.Вещи.Форма.ФормаСписка");
    let t = item(&f, "Список");
    assert_eq!(i.count_rows(&f, t).unwrap(), 2);
    // the text of an enumeration is there, the module has counted the letters
    assert_eq!([0, 1].map(|r| [text(&i, &f, "Имя", Some(r)), text(&i, &f, "Вид", Some(r)), text(&i, &f, "Сколько", Some(r))].join("|")), ["Ось|Особый вид|3", "Рычаг|Особый вид|5"]);
    let rules = i.rules(&f);
    let color = |r: usize| i.dress(&f, &rules, item(&f, "Имя"), Some(r)).fore;
    assert_eq!((color(0), color(1)), (None, Some([255, 0, 0])));
    let (n, strip) = i.row_picture(&f, t, 1).unwrap();
    assert!(matches!(n, Value::Num(n) if n.to_string() == "1") && registr::shown::picture_name(&strip) == Some("Полоса"));
}
#[test]
fn queries_say_what_a_bare_field_means() {
    let i = base(&format!("{THINGS}
Процедура Запросы() Экспорт
	Запрос = Новый Запрос(\"ВЫБРАТЬ Представление КАК Имя, ВерсияДанных КАК Версия, Предопределенный КАК Свой, ПОДСТРОКА(Т.Наименование, 1, 1) КАК Буква ИЗ Справочник.Вещи КАК Т ГДЕ Т.Ссылка В (&Вещи) УПОРЯДОЧИТЬ ПО Т.Наименование\");
	Таблица = Новый ТаблицаЗначений;
	Таблица.Колонки.Добавить(\"Вещь\");
	Таблица.Колонки.Добавить(\"Прочее\");
	Таблица.Добавить().Вещь = Справочники.Вещи.НайтиПоНаименованию(\"Рычаг\");
	Запрос.УстановитьПараметр(\"Вещи\", Таблица);
	Найдено = Запрос.Выполнить().Выгрузить();
	Должно(Найдено.Количество(), 1, \"строк\");
	Должно(Найдено[0].Имя, \"Рычаг\", \"представление\");
	Должно(СтрДлина(Найдено[0].Версия), 16, \"версия\");
	Должно(Найдено[0].Свой, Ложь, \"предопределенный\");
	Запрос = Новый Запрос(\"ВЫБРАТЬ СУММА(Т.Части.Сколько) КАК Всего ИЗ Справочник.Вещи КАК Т\");
	Должно(Запрос.Выполнить().Выгрузить()[0].Всего, 8, \"сумма по табличной части\");
КонецПроцедуры"), "", "", "");
    run(&i, "Заполнить");
    run(&i, "Запросы");
}
#[test]
fn small_things_of_the_language() {
    let i = base(bsl_text! {
        |
        |Процедура Мелочи() Экспорт
        |  Лист = Новый ТабличныйДокумент;
        |  Должно(Лист.Вывод, ИспользованиеВывода.Авто, "вывод");
        |  Лист.Вывод = ИспользованиеВывода.Запретить;
        |  Должно(Лист.Вывод, ИспользованиеВывода.Запретить, "вывод");
        |  Лист.Макет = Истина;
        |  Должно(Лист.Макет, Истина, "макет");
        |  Расписание = Новый РасписаниеРегламентногоЗадания;
        |  Расписание.ПериодПовтораДней = 3;
        |  Должно(Новый ХранилищеЗначения(Расписание).Получить().ПериодПовтораДней, 3, "расписание в хранилище");
        |  Должно(СтрНайти(Строка(Новый ОписаниеТипов("Строка, Число")), "Строка") > 0, Истина, "текст описания типов");
        |  Должно(СтрНайтиИВыделитьОформлением("Синяя птица", "птица") <> Неопределено, Истина, "найти и выделить");
        |  Должно(ПравоДоступа("РежимОсновногоОкнаОбычный", Метаданные) = ПравоДоступа("РежимОсновногоОкнаКиоск", Метаданные), Истина, "права");
        |КонецПроцедуры
        |Процедура Проверка() Экспорт
        |  Вещь = Справочники.Вещи.СоздатьЭлемент();
        |  Вещь.Цена = 5;
        |  Должно(Вещь.ПроверитьЗаполнение(), Ложь, "без наименования");
        |  Вещь.Наименование = "Ось";
        |  Должно(Вещь.ПроверитьЗаполнение(), Истина, "с наименованием");
        |  Папка = Справочники.Вещи.СоздатьГруппу();
        |  Должно(Папка.ПроверитьЗаполнение(), Ложь, "папка");
        |  Папка.Наименование = "Папка";
        |  Должно(Папка.ПроверитьЗаполнение(), Истина, "папка");
        |КонецПроцедуры
        |
    }, "", "", "");
    run(&i, "Мелочи");
    run(&i, "Проверка");
}
#[test]
fn a_tree_opens_its_branches_and_takes_rows() {
    let items = "<Table name=\"Дерево\" id=\"1\"><Representation>Tree</Representation><InitialTreeView>ExpandTopLevel</InitialTreeView><DataPath>Дерево</DataPath><ChildItems><InputField name=\"ДеревоИмя\" id=\"2\"><DataPath>Дерево.Имя</DataPath></InputField></ChildItems></Table>";
    let attrs = "<Attribute name=\"Дерево\" id=\"1\"><Type><v8:Type>v8:ValueTree</v8:Type></Type><Columns><Column name=\"Имя\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute>";
    let i = base("", items, attrs, bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  Мир = Дерево.ПолучитьЭлементы().Добавить();
        |  Мир.Имя = "Мир";
        |  Страна = Мир.ПолучитьЭлементы().Добавить();
        |  Страна.Имя = "Страна";
        |  Страна.ПолучитьЭлементы().Добавить().Имя = "Город";
        |  // no row has been chosen yet: there is nothing to open and nothing to say
        |  Элементы.Дерево.Развернуть(-1, Истина);
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    let t = item(&f, "Дерево");
    let all = || { let n = i.count_rows(&f, t).unwrap(); let w = i.twigs(&f, t).unwrap(); (0..n).map(|r| format!("{}{}", "-".repeat(w[r].level), text(&i, &f, "ДеревоИмя", Some(r)))).collect::<Vec<_>>() };
    assert_eq!(all(), ["Мир", "-Страна"]);
    let row = i.twigs(&f, t).unwrap()[1].row.clone();
    i.turn_branch(&f, t, &row, true, false);
    assert_eq!(all(), ["Мир", "-Страна", "--Город"]);
    i.enter(&f, item(&f, "ДеревоИмя"), Some(2), Value::str("Село")).unwrap();
    assert_eq!(all()[2], "--Село");
}
#[test]
fn a_rule_colours_and_hides() {
    let rule = "<ConditionalAppearance><dcsset:item><dcsset:selection><dcsset:item><dcsset:field>СтрокиСколько</dcsset:field></dcsset:item></dcsset:selection><dcsset:filter><dcsset:item xsi:type=\"dcsset:FilterItemComparison\"><dcsset:left xsi:type=\"dcscor:Field\">Строки.Сколько</dcsset:left><dcsset:comparisonType>Greater</dcsset:comparisonType><dcsset:right xsi:type=\"xs:decimal\">5</dcsset:right></dcsset:item></dcsset:filter><dcsset:appearance><dcscor:item xsi:type=\"dcsset:SettingsParameterValue\"><dcscor:parameter>Текст</dcscor:parameter><dcscor:value xsi:type=\"xs:string\">много</dcscor:value></dcscor:item><dcscor:item xsi:type=\"dcsset:SettingsParameterValue\"><dcscor:parameter>ЦветФона</dcscor:parameter><dcscor:value xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xsi:type=\"v8ui:Color\">#00FF00</dcscor:value></dcscor:item></dcsset:appearance></dcsset:item></ConditionalAppearance>";
    let items = "<Table name=\"Строки\" id=\"1\"><DataPath>Строки</DataPath><ChildItems><InputField name=\"СтрокиСколько\" id=\"2\"><DataPath>Строки.Сколько</DataPath></InputField></ChildItems></Table>";
    let attrs = format!("<Attribute name=\"Строки\" id=\"1\"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns><Column name=\"Сколько\" id=\"1\"><Type><v8:Type>xs:decimal</v8:Type></Type></Column></Columns></Attribute>{rule}");
    let i = base("", items, &attrs, bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  Строки.Добавить().Сколько = 3;
        |  Строки.Добавить().Сколько = 8;
        |  Код.Должно(Строки.Выгрузить().Количество(), 2, "выгрузить");
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    let rules = i.rules(&f);
    let d = |r: usize| { let d = i.dress(&f, &rules, item(&f, "СтрокиСколько"), Some(r)); (d.text, d.back) };
    assert_eq!((d(0), d(1)), ((None, None), (Some("много".into()), Some([0, 255, 0]))));
}
#[test]
fn a_form_has_columns_of_its_own_beside_those_of_the_object() {
    let items = "<Table name=\"Части\" id=\"1\"><DataPath>Объект.Части</DataPath><ChildItems><InputField name=\"ЧастиСколько\" id=\"2\"><DataPath>Объект.Части.Сколько</DataPath></InputField><LabelField name=\"ЧастиЗнак\" id=\"3\"><DataPath>Объект.Части.Знак</DataPath></LabelField></ChildItems></Table>";
    let attrs = "<Attribute name=\"Объект\" id=\"1\"><Type><v8:Type>cfg:CatalogObject.Вещи</v8:Type></Type><MainAttribute>true</MainAttribute><Columns><AdditionalColumns table=\"Объект.Части\"><Column name=\"Знак\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Column></AdditionalColumns></Columns></Attribute>";
    let i = base("", items, attrs, bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  Новые = Новый Массив;
        |  Новые.Добавить(Новый РеквизитФормы("Еще", Новый ОписаниеТипов("Число"), "Объект.Части"));
        |  ИзменитьРеквизиты(Новые);
        |  Строка = Объект.Части.Добавить();
        |  Строка.Сколько = 4;
        |  Строка.Знак = "+";
        |  Строка.Еще = 9;
        |  Код.Должно(Объект.Части[0].Еще, 9, "добавленная колонка");
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    assert_eq!((text(&i, &f, "ЧастиСколько", Some(0)), text(&i, &f, "ЧастиЗнак", Some(0))), ("4".into(), "+".into()));
}
#[test]
fn a_calendar_is_dressed_and_days_are_chosen() {
    let items = "<CalendarField name=\"Дни\" id=\"1\"><DataPath>День</DataPath><WidthInMonths>2</WidthInMonths><Events><Event name=\"OnPeriodOutput\">Вывод</Event><Event name=\"Selection\">Взят</Event></Events></CalendarField>";
    let i = base("", items, &(attr("День", "xs:dateTime") + &attr("Сказано", "xs:string")), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  День = Дата(2026, 3, 8);
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Вывод(Элемент, ОформлениеПериода)
        |  Для Каждого Строка Из ОформлениеПериода.Даты Цикл
        |    Если Строка.Дата = Дата(2026, 3, 8) Тогда
        |      Строка.ЦветТекста = Новый Цвет(255, 0, 0);
        |    КонецЕсли;
        |  КонецЦикла;
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Взят(Элемент, ВыбраннаяДата)
        |  Сказано = Формат(ВыбраннаяДата, "ДФ=dd.MM") + " " + Элемент.ВыделенныеДаты.Количество();
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    let k = item(&f, "Дни");
    assert!(i.is_calendar(&f, k));
    let s = i.span(&f, k, 0);
    assert_eq!(s.wide, 2);
    let d = i.days_dress(&f, k, &s).unwrap();
    assert_eq!(d.iter().filter(|d| d.fore == Some([255, 0, 0])).count(), 1);
    i.choose_days(&f, k, &[s.from, s.from + 86400]).unwrap();
    assert_eq!(i.chosen_days(&f, k).len(), 2);
    i.take_day(&f, k, s.from).unwrap();
    assert!(i.text(&i.path_value(&f, "сказано").unwrap()).unwrap().ends_with(" 2"));
}
#[test]
fn a_module_takes_the_chosen_letters_and_puts_others() {
    let i = base("", "<InputField name=\"Письмо\" id=\"1\"><DataPath>Письмо</DataPath></InputField><Button name=\"Делай\" id=\"2\"><CommandName>Form.Command.Делай</CommandName></Button>", &attr("Письмо", "xs:string"), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  Письмо = "Добрый вечер";
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Делай(Команда)
        |  Начало = 0;
        |  Конец = 0;
        |  Элементы.Письмо.ПолучитьГраницыВыделения(Начало, Конец);
        |  Если Элементы.Письмо <> Элементы.Найти("Письмо") Тогда
        |    ВызватьИсключение "элемент формы";
        |  КонецЕсли;
        |  Элементы.Письмо.ВыделенныйТекст = "[" + Элементы.Письмо.ВыделенныйТекст + Начало + Конец + "]";
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    i.stands(&f, item(&f, "Письмо"), 7, 12);
    i.press(&f, item(&f, "Делай")).unwrap();
    assert_eq!(text(&i, &f, "Письмо", None), "Добрый [вечер813]");
}
#[test]
fn files_are_picked_and_their_names_are_known() {
    let i = base("", "<Button name=\"Делай\" id=\"2\"><CommandName>Form.Command.Делай</CommandName></Button>", &attr("Сказано", "xs:string"), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Делай(Команда)
        |  Диалог = Новый ДиалогВыбораФайла(РежимДиалогаВыбораФайла.Открытие);
        |  Если Диалог.Выбрать() Тогда
        |    Сказано = Диалог.ПолноеИмяФайла;
        |  КонецЕсли;
        |КонецПроцедуры
        |
    });
    i.picks.set(Some(|_| vec!["/tmp/a.txt".into()]));
    let f = open(&i, "ОбщаяФорма.Окно");
    i.press(&f, item(&f, "Делай")).unwrap();
    assert_eq!(i.text(&i.path_value(&f, "сказано").unwrap()).unwrap(), "/tmp/a.txt");
}
#[test]
fn a_new_thing_goes_into_the_open_folder_only_when_it_is_a_folder() {
    let i = base(THINGS, "", "", "");
    run(&i, "Заполнить");
    let m = i.cfg.objects.iter().position(|o| o.name == "Вещи").unwrap();
    i.object_form(m, None).unwrap();
    assert!(i.asks.borrow_mut().drain(..).all(|a| !matches!(a, Ask::Warning { .. })));
}
#[test]
fn a_field_shows_the_part_of_a_date_its_type_has() {
    let of = |n: &str, p: &str| format!("<Attribute name=\"{n}\" id=\"1\"><Type><v8:Type>xs:dateTime</v8:Type><v8:DateQualifiers><v8:DateFractions>{p}</v8:DateFractions></v8:DateQualifiers></Type></Attribute>");
    let field = |n: &str| format!("<LabelField name=\"{n}\" id=\"1\"><DataPath>{n}</DataPath></LabelField>");
    let i = base("", &(field("День") + &field("Час")), &(of("День", "Date") + &of("Час", "Time")), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  День = Дата(2026, 3, 8);
        |  Час = Дата(1, 1, 1, 7, 30, 0);
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    assert_eq!((text(&i, &f, "День", None), text(&i, &f, "Час", None)), ("08.03.2026".into(), "07:30".into()));
}
#[test]
fn a_bar_that_names_its_source_fills_itself() {
    let table = |source: &str| format!("<Table name=\"Строки\" id=\"1\"><Autofill>false</Autofill><DataPath>Строки</DataPath><ChildItems><InputField name=\"СтрокиСколько\" id=\"2\"><DataPath>Строки.Сколько</DataPath></InputField></ChildItems></Table><CommandBar name=\"Панель\" id=\"3\">{source}</CommandBar>");
    let attrs = "<Attribute name=\"Строки\" id=\"1\"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns><Column name=\"Сколько\" id=\"1\"><Type><v8:Type>xs:decimal</v8:Type></Type></Column></Columns></Attribute>";
    let i = base("", &table("<CommandSource>Item.Строки</CommandSource>"), attrs, "");
    let f = open(&i, "ОбщаяФорма.Окно");
    assert!(form(&f).items.borrow()[item(&f, "Строки")].autofill);
}
#[test]
fn a_client_module_knows_what_client_it_is() {
    let i = base("", "<Button name=\"Делай\" id=\"2\"><CommandName>Form.Command.Делай</CommandName></Button>", &attr("Сказано", "xs:string"), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Делай(Команда)
        |#Если ТонкийКлиент Тогда
        |  Сказано = "тонкий";
        |#КонецЕсли
        |  ПоказатьПредупреждение(, "Готово");
        |  ИсторияРаботыПользователя.Добавить("e1cib/data/Справочник.Вещи");
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    i.press(&f, item(&f, "Делай")).unwrap();
    assert_eq!(i.text(&i.path_value(&f, "сказано").unwrap()).unwrap(), "тонкий");
    let asks = i.asks.borrow();
    assert!(asks.iter().any(|a| matches!(a, Ask::Warning { .. })) && asks.iter().any(|a| matches!(a, Ask::Seen(_))));
}
#[test]
fn a_module_adds_a_rule_for_an_empty_field() {
    let i = base(THINGS, "<InputField name=\"Письмо\" id=\"1\"><DataPath>Письмо</DataPath></InputField>", &attr("Письмо", "xs:string"), bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  Правило = УсловноеОформление.Элементы.Добавить();
        |  Поле = Правило.Поля.Элементы.Добавить();
        |  Поле.Поле = Новый ПолеКомпоновкиДанных("Письмо");
        |  Отбор = Правило.Отбор.Элементы.Добавить(Тип("ЭлементОтбораКомпоновкиДанных"));
        |  Отбор.ЛевоеЗначение = Новый ПолеКомпоновкиДанных("Письмо");
        |  Отбор.ВидСравнения = ВидСравненияКомпоновкиДанных.НеЗаполнено;
        |  Правило.Оформление.УстановитьЗначениеПараметра("Текст", "пусто");
        |  Правило.Оформление.УстановитьЗначениеПараметра("Видимость", Ложь);
        |КонецПроцедуры
        |
    });
    let f = open(&i, "ОбщаяФорма.Окно");
    let k = item(&f, "Письмо");
    let look = || { let r = i.rules(&f); let d = i.dress(&f, &r, k, None); (d.text, d.visible) };
    assert_eq!(look(), (Some("пусто".into()), Some(false)));
    i.enter(&f, k, None, Value::str("да")).unwrap();
    assert_eq!(look(), (None, None));
}
