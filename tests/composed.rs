//! Reports whose own module composes them, piece by piece, and what the settings of such a report have.
#[path = "shared/gone.rs"]
mod gone;
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
fn base(schema: &str, set: &str, module: &str) -> Interp {
    static NO: AtomicUsize = AtomicUsize::new(0);
    let dir = gone::later(std::env::temp_dir().join(format!("registr-composed-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::SeqCst))));
    let at = dir.join("Reports/Проба/Templates");
    std::fs::create_dir_all(at.join("Схема/Ext")).unwrap();
    std::fs::create_dir_all(dir.join("Reports/Проба/Ext")).unwrap();
    std::fs::write(dir.join("Reports/Проба.xml"), format!("<MetaDataObject {NS}><Report uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9d11\"><Properties><Name>Проба</Name><MainDataCompositionSchema>Report.Проба.Template.Схема</MainDataCompositionSchema></Properties><ChildObjects><Template>Схема</Template></ChildObjects></Report></MetaDataObject>")).unwrap();
    std::fs::write(at.join("Схема.xml"), format!("<MetaDataObject {NS}><Template uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a312\"><Properties><Name>Схема</Name><TemplateType>DataCompositionSchema</TemplateType></Properties></Template></MetaDataObject>")).unwrap();
    std::fs::write(at.join("Схема/Ext/Template.xml"), format!("<DataCompositionSchema {NS}>{schema}<settingsVariant><name>Основной</name><settings>{set}</settings></settingsVariant></DataCompositionSchema>")).unwrap();
    std::fs::write(dir.join("Reports/Проба/Ext/ObjectModule.bsl"), module).unwrap();
    std::fs::create_dir_all(dir.join("CommonModules/Модуль/Ext")).unwrap();
    std::fs::write(dir.join("CommonModules/Модуль.xml"), format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9d12\"><Properties><Name>Модуль</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>")).unwrap();
    std::fs::write(dir.join("CommonModules/Модуль/Ext/Module.bsl"), "").unwrap();
    Interp::open(&dir, ":memory:").unwrap()
}
/// The cells of a document, row by row.
fn text(i: &Interp, v: &Value) -> Vec<String> {
    let n = |p: &str| match i.get(v, p).unwrap() { Value::Num(n) => n.to_string().parse::<i64>().unwrap(), _ => 0 };
    (1..=n("высотатаблицы")).map(|r| (1..=n("ширинатаблицы")).map(|c| { let a = i.call_method(v, "Область", vec![Value::int(r), Value::int(c)]).unwrap(); i.text(&i.get(&a, "текст").unwrap()).unwrap().replace('\u{a0}', "") }).collect::<Vec<_>>().join("|")).collect()
}
fn made(i: &Interp) -> Result<Vec<String>, String> {
    let m = i.cfg.objects.iter().position(|o| o.name == "Проба").unwrap();
    let set = i.report_variants(m).unwrap().remove(0).2;
    i.compose_variant(m, &set).map(|v| text(i, &v)).map_err(|x| x.to_string())
}
const SET: &str = "<dataSet xsi:type=\"DataSetObject\"><name>Н</name><field xsi:type=\"DataSetFieldField\"><dataPath>Город</dataPath><field>Город</field></field><field xsi:type=\"DataSetFieldField\"><dataPath>Лишнее</dataPath><field>Лишнее</field></field><objectName>Строки</objectName></dataSet>";
const ROWS: &str = "<item xsi:type=\"StructureItemGroup\"><order><item xsi:type=\"OrderItemAuto\"/></order><selection><item xsi:type=\"SelectedItemField\"><field>SystemFields.SerialNumber</field></item><item xsi:type=\"SelectedItemField\"><field>Город</field></item><item xsi:type=\"SelectedItemField\"><field>Лишнее</field></item><item xsi:type=\"SelectedItemField\"><field>DataParameters.Проверка</field></item></selection></item>";
const PARAMS: &str = "<parameter><name>Проверка</name><title xsi:type=\"xs:string\">Когда проверено</title><value xsi:type=\"xs:string\">вчера</value><useRestriction>true</useRestriction></parameter><parameter><name>Шаг</name><valueType><v8:Type>xs:decimal</v8:Type></valueType><value xsi:type=\"xs:decimal\">2</value><useRestriction>false</useRestriction><availableValue><value xsi:type=\"xs:decimal\">1</value><presentation xsi:type=\"xs:string\">День</presentation></availableValue><availableValue><value xsi:type=\"xs:decimal\">2</value><presentation xsi:type=\"xs:string\">Час</presentation></availableValue></parameter>";
const MODULE: &str = bsl_text! {
    |
    |Процедура ПриКомпоновкеРезультата(ДокументРезультат, ДанныеРасшифровки, СтандартнаяОбработка, АдресХранилища)
    |  СтандартнаяОбработка = Ложь;
    |  Строки = Новый ТаблицаЗначений;
    |  Строки.Колонки.Добавить("Город");
    |  Строки.Добавить().Город = "Бухара";
    |  Строки.Добавить().Город = "Хива";
    |  Настройки = КомпоновщикНастроек.ПолучитьНастройки();
    |  // a parameter that the settings do not name is there, with the value of the schema
    |  Параметр = Настройки.ПараметрыДанных.Элементы.Найти("Проверка");
    |  Если Параметр.Значение <> "вчера" Тогда
    |    ВызватьИсключение "Значение параметра: " + Параметр.Значение;
    |  КонецЕсли;
    |  Параметр.Значение = "сегодня";
    |  Параметр.Использование = Истина;
    |  Компоновщик = Новый КомпоновщикМакетаКомпоновкиДанных;
    |  Процессор = Новый ПроцессорКомпоновкиДанных;
    |  Процессор.Инициализировать(Компоновщик.Выполнить(СхемаКомпоновкиДанных, Настройки, ДанныеРасшифровки), Новый Структура("Строки", Строки), ДанныеРасшифровки, Истина);
    |  Вывод = Новый ПроцессорВыводаРезультатаКомпоновкиДанныхВТабличныйДокумент;
    |  Вывод.УстановитьДокумент(ДокументРезультат);
    |  Вывод.НачатьВывод();
    |  Элемент = Процессор.Следующий();
    |  Пустой = Истина;
    |  Пока Элемент <> Неопределено Цикл
    |    Вывод.ВывестиЭлемент(Элемент);
    |    Для Каждого Значение Из Элемент.ЗначенияПараметров Цикл
    |      Пустой = Ложь;
    |    КонецЦикла;
    |    Элемент = Процессор.Следующий();
    |  КонецЦикла;
    |  Вывод.ЗакончитьВывод();
    |  Если Пустой Тогда
    |    ВызватьИсключение "Пустой отчет";
    |  КонецЕсли;
    |  // a row that a module takes away by the text of its first cell
    |  Для Номер = 1 По ДокументРезультат.ВысотаТаблицы Цикл
    |    Область = ДокументРезультат.Область("R" + Формат(Номер, "ЧГ=0"));
    |    Если СтрНайти(Область.Текст, "Параметры:") <> 0 Тогда
    |      ДокументРезультат.УдалитьОбласть(ДокументРезультат.Область("R" + Номер + ":R" + Номер), ТипСмещенияТабличногоДокумента.ПоВертикали);
    |      Прервать;
    |    КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |
};

#[test]
fn a_module_composes_piece_by_piece() {
    let i = base(&format!("{SET}{PARAMS}"), ROWS, MODULE);
    let t = made(&i).unwrap();
    assert_eq!(t[t.len() - 3..], ["№ п/п|Город|Лишнее|Когда проверено", "1|Бухара||сегодня", "2|Хива||сегодня"], "{t:?}");
    assert!(!t.iter().any(|t| t.contains("Параметры:")), "{t:?}");
}
#[test]
fn a_parameter_is_said_by_the_words_of_its_list() {
    let set = "<dataSet xsi:type=\"DataSetQuery\"><name>Н</name><query>ВЫБРАТЬ \"Хива\" КАК Город</query></dataSet>";
    let i = base(&format!("{set}{PARAMS}"), "<item xsi:type=\"StructureItemGroup\"><selection><item xsi:type=\"SelectedItemField\"><field>Город</field></item></selection></item>", "");
    let t = made(&i).unwrap();
    assert_eq!(t[0], "Параметры: Шаг: Час", "{t:?}");
}
/// What a module changes in the schema before the report is made.
#[test]
fn a_module_changes_the_schema() {
    let limits = SET.replace("<field>Город</field></field>", "<field>Город</field><useRestriction><field>true</field><order>true</order></useRestriction></field>");
    let i = base(&format!("{limits}{PARAMS}"), ROWS, bsl_text!(
        r#"
        |
        |Процедура ПриКомпоновкеРезультата(ДокументРезультат, ДанныеРасшифровки, СтандартнаяОбработка)
        |  // a report has no `ДополнительныеСвойства`: it is a variable
        |  ДополнительныеСвойства = КомпоновщикНастроек.Настройки.ДополнительныеСвойства;
        |  Поле = СхемаКомпоновкиДанных.НаборыДанных[0].Поля[0];
        |  Ответ = "" + ДополнительныеСвойства.Количество() + Поле.ОграничениеИспользования.Поле + Поле.ОграничениеИспользования.Условие + Поле.ОграничениеИспользованияРеквизитов.Поле;
        |  ЗаполнитьЗначенияСвойств(СхемаКомпоновкиДанных.НаборыДанных[0].Поля[1].ОграничениеИспользования, Поле.ОграничениеИспользования);
        |  Ответ = Ответ + СхемаКомпоновкиДанных.НаборыДанных[0].Поля[1].ОграничениеИспользования.Порядок;
        |  Параметр = СхемаКомпоновкиДанных.Параметры.Шаг;
        |  Список = Новый СписокЗначений;
        |  Список.Добавить(7, "Неделя");
        |  Параметр.УстановитьДоступныеЗначения(Список);
        |  Ответ = Ответ + Параметр.ПолучитьДоступныеЗначения().Количество() + Параметр.ПолучитьДоступныеЗначения()[0].Представление;
        |  Ответ = Ответ + КомпоновщикНастроек.Настройки.ПараметрыВывода.Элементы.Найти("ВыводитьЗаголовок").Использование;
        |  СхемаКомпоновкиДанных = Новый СхемаКомпоновкиДанных;
        |  Ответ = Ответ + ЭтотОбъект.СхемаКомпоновкиДанных.Параметры.Количество();
        |  ВызватьИсключение "[" + Ответ + "]";
        |КонецПроцедуры
        |
        "#
    ));
    let x = made(&i).unwrap_err();
    assert!(x.contains("[0ДаНетНетДа1НеделяНет0]"), "{x}");
}
