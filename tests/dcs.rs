//! Data composition over small schemas: the expected numbers are counted by hand.
#[path = "shared/gone.rs"]
mod gone;
use andoza::bsl_text;
use registr::chart::Form;
use registr::dcs::part_of;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::sheet::{sheet, Data};
use registr::value::{make_date, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Sales: a city, a product, a month, an amount and a sum.
const ROWS: [(&str, &str, u8, i64, i64); 6] = [("Ташкент", "Кольцо", 1, 1, 500), ("Ташкент", "Цепь", 1, 2, 100), ("Ташкент", "Серьги", 2, 5, 50), ("Самарканд", "Кольцо", 1, 3, 300), ("Бухара", "Цепь", 2, 4, 40), ("Бухара", "Серьги", 2, 1, 10)];
const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";

const MODULE: &str = bsl_text! {
    |
    |// How many groups there are, their sum and that of the current one.
    |Функция Описать(Группы) Экспорт
    |  // the total is not among groups
    |  Если Группы = Null Тогда
    |    Возврат "";
    |  КонецЕсли;
    |  Возврат Строка(Группы.Данные.Количество()) + "/" + Группы.Данные.Итог("С") + "/" + Группы.ТекущийЭлемент.С;
    |КонецФункции
    |Функция СвоиПоля() Экспорт
    |  Настройки = Новый НастройкиКомпоновкиДанных;
    |  Поле = Настройки.ПользовательскиеПоля.Элементы.Добавить(Тип("ПользовательскоеПолеВыражениеКомпоновкиДанных"));
    |  Поле.Заголовок = "Дважды";
    |  Поле.УстановитьВыражениеДетальныхЗаписей("Сумма * 2");
    |  Поле.УстановитьВыражениеИтоговыхЗаписей("Сумма(Сумма) * 2");
    |  Поле = Настройки.ПользовательскиеПоля.Элементы.Добавить(Тип("ПользовательскоеПолеВыборКомпоновкиДанных"));
    |  Вариант = Поле.Варианты.Элементы.Добавить();
    |  Вариант.Значение = "Все";
    |  Для Каждого Поле Из Настройки.ПользовательскиеПоля.Элементы Цикл
    |    Выбранное = Настройки.Выбор.Элементы.Добавить(Тип("ВыбранноеПолеКомпоновкиДанных"));
    |    Выбранное.Поле = Новый ПолеКомпоновкиДанных(Поле.ПутьКДанным);
    |  КонецЦикла;
    |  Диаграмма = Настройки.Структура.Добавить(Тип("ДиаграммаКомпоновкиДанных"));
    |  Точка = Диаграмма.Точки.Добавить();
    |  Поле = Точка.ПоляГруппировки.Элементы.Добавить(Тип("ПолеГруппировкиКомпоновкиДанных"));
    |  Поле.Поле = Новый ПолеКомпоновкиДанных("Город");
    |  Диаграмма.ПараметрыВывода.УстановитьЗначениеПараметра("ТипДиаграммы", ТипДиаграммы.Круговая);
    |  Возврат Настройки;
    |КонецФункции
    |// The query of a layout run by the module itself. Менять: the text of the layout is changed, and it is composed.
    |Функция Готовый(Поле, Значение, Менять) Экспорт
    |  Схема = Отчеты.Проба.ПолучитьМакет("Схема");
    |  Компоновщик = Новый КомпоновщикНастроекКомпоновкиДанных;
    |  Компоновщик.Инициализировать(Новый ИсточникДоступныхНастроекКомпоновкиДанных(Схема));
    |  Компоновщик.ЗагрузитьНастройки(Схема.НастройкиПоУмолчанию);
    |  Отбор = Компоновщик.Настройки.Отбор.Элементы.Добавить(Тип("ЭлементОтбораКомпоновкиДанных"));
    |  Отбор.ЛевоеЗначение = Новый ПолеКомпоновкиДанных(Поле);
    |  Отбор.ВидСравнения = ВидСравненияКомпоновкиДанных.НеРавно;
    |  Отбор.ПравоеЗначение = Значение;
    |  КомпоновщикМакета = Новый КомпоновщикМакетаКомпоновкиДанных;
    |  Макет = КомпоновщикМакета.Выполнить(Схема, Компоновщик.ПолучитьНастройки(), , , Тип("ГенераторМакетаКомпоновкиДанныхДляКоллекцииЗначений"));
    |  Набор = Макет.НаборыДанных[0];
    |  Если Менять Тогда
    |    Набор.Запрос = СтрЗаменить(Набор.Запрос, "ВЫРАЗИТЬ(500", "ВЫРАЗИТЬ(900");
    |    Процессор = Новый ПроцессорКомпоновкиДанных;
    |    Процессор.Инициализировать(Макет);
    |    Вывод = Новый ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений;
    |    Таблица = Новый ТаблицаЗначений;
    |    Вывод.УстановитьОбъект(Таблица);
    |    Вывод.Вывести(Процессор);
    |  Иначе
    |    Запрос = Новый Запрос(Набор.Запрос);
    |    Для Каждого Параметр Из Макет.ЗначенияПараметров Цикл
    |      Запрос.Параметры.Вставить(Параметр.Имя, Параметр.Значение);
    |    КонецЦикла;
    |    Таблица = Запрос.Выполнить().Выгрузить();
    |  КонецЕсли;
    |  Таблица.Сортировать("Сумма");
    |  Возврат Строка(СтрНайти(Набор.Запрос, "{")) + ": " + СтрСоединить(Таблица.ВыгрузитьКолонку("Сумма"), " ");
    |КонецФункции
    |
};
/// A base with one report. `schema`: fields, totals and parameters; `set`: the settings.
fn base(query: &str, schema: &str, set: &str) -> (Interp, usize) {
    static NO: AtomicUsize = AtomicUsize::new(0);
    let dir = gone::later(std::env::temp_dir().join(format!("registr-dcs-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::SeqCst))));
    let at = dir.join("Reports/Проба/Templates");
    std::fs::create_dir_all(at.join("Схема/Ext")).unwrap();
    std::fs::write(dir.join("Reports/Проба.xml"), format!("<MetaDataObject {NS}><Report uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9c11\"><Properties><Name>Проба</Name><MainDataCompositionSchema>Report.Проба.Template.Схема</MainDataCompositionSchema></Properties><ChildObjects><Template>Схема</Template></ChildObjects></Report></MetaDataObject>")).unwrap();
    std::fs::write(at.join("Схема.xml"), format!("<MetaDataObject {NS}><Template uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a212\"><Properties><Name>Схема</Name><TemplateType>DataCompositionSchema</TemplateType></Properties></Template></MetaDataObject>")).unwrap();
    std::fs::write(at.join("Схема/Ext/Template.xml"), format!("<DataCompositionSchema {NS}><dataSet xsi:type=\"DataSetQuery\"><name>Н</name>{}<query>{query}</query></dataSet>{schema}<settingsVariant><name>Основной</name><settings>{set}</settings></settingsVariant></DataCompositionSchema>", ["Город", "Товар", "Месяц", "Количество", "Сумма"].map(|f| format!("<field xsi:type=\"DataSetFieldField\"><dataPath>{f}</dataPath><field>{f}</field></field>")).concat())).unwrap();
    std::fs::create_dir_all(dir.join("CommonModules/Модуль/Ext")).unwrap();
    std::fs::write(dir.join("CommonModules/Модуль.xml"), format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9c12\"><Properties><Name>Модуль</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>")).unwrap();
    std::fs::write(dir.join("CommonModules/Модуль/Ext/Module.bsl"), MODULE).unwrap();
    let i = Interp::open(&dir, ":memory:").unwrap();
    let report = i.cfg.objects.iter().position(|o| o.name == "Проба").unwrap();
    (i, report)
}
fn made(i: &Interp, meta: usize, set: &Value) -> Result<Data, String> {
    let v = i.compose_variant(meta, set).map_err(|x| x.text.clone())?;
    let Value::Obj(o) = &v else { panic!("a document") };
    let d = sheet(o).unwrap().data.borrow().clone();
    Ok(d)
}
fn sales() -> String {
    ROWS.iter().map(|r| format!("ВЫБРАТЬ \"{}\" КАК Город, \"{}\" КАК Товар, ДАТАВРЕМЯ(2026, {}, 1) КАК Месяц, ВЫРАЗИТЬ({} КАК ЧИСЛО(10, 0)) КАК Количество, ВЫРАЗИТЬ({} КАК ЧИСЛО(10, 0)) КАК Сумма", r.0, r.1, r.2, r.3, r.4)).collect::<Vec<_>>().join(" ОБЪЕДИНИТЬ ВСЕ ")
}
fn compose(schema: &str, set: &str) -> Result<Data, String> {
    let (i, m) = base(&sales(), schema, set);
    let s = i.report_variants(m).unwrap().remove(0).2;
    made(&i, m, &s)
}
/// Rows under the header.
fn lines(d: &Data) -> Vec<String> { d.rows.iter().map(|r| r.cells.values().map(|c| c.text.replace('\u{a0}', "")).collect::<Vec<_>>().join("|")).collect() }
fn total(path: &str, e: &str) -> String { format!("<totalField><dataPath>{path}</dataPath><expression>{}</expression></totalField>", e.replace('<', "&lt;")) }
fn calc(path: &str, e: &str) -> String { format!("<calculatedField><dataPath>{path}</dataPath><expression>{e}</expression></calculatedField>") }
fn pick(f: &[&str]) -> String { format!("<selection>{}</selection>", f.iter().map(|f| format!("<item xsi:type=\"SelectedItemField\"><field>{f}</field></item>")).collect::<String>()) }
/// A group by a field, `*` for records, with what is inside.
fn by(tag: &str, kind: &str, f: &str, inner: &str) -> String { format!("<{tag}{kind}>{}<selection><item xsi:type=\"SelectedItemAuto\"/></selection>{inner}</{tag}>", if f == "*" { String::new() } else { format!("<groupItems><item xsi:type=\"GroupItemField\"><field>{f}</field></item></groupItems>") }) }
fn group(f: &str, inner: &str) -> String { by("item", " xsi:type=\"StructureItemGroup\"", f, inner) }
/// One resource `Х` by cities, without the header.
fn one(e: &str) -> Vec<String> {
    let d = compose(&(calc("Х", "0") + &total("Х", e)), &(pick(&["Город", "Х"]) + &group("Город", ""))).unwrap_or_else(|x| panic!("{e}: {x}"));
    lines(&d)[1..].iter().map(|l| l.split('|').nth(1).unwrap().to_string()).collect()
}

// the cities go by their names: Бухара 50, Самарканд 300, Ташкент 650; 1000 in all
#[test]
fn classes_and_places() {
    // Ташкент begins at 0%, Самарканд at 65%, Бухара at 95%
    assert_eq!(one("КлассификацияABC(\"Сумма(Сумма)\", 3, \"60, 90\")"), ["3", "2", "1", ""]);
    assert_eq!(one("ClassificationABC(\"Сумма(Сумма)\", 2, \"96\")"), ["1", "1", "1", ""]);
    // without limits: a third each
    assert_eq!(one("КлассификацияABC(\"Сумма(Сумма)\", 3)"), ["3", "2", "1", ""]);
    assert_eq!(one("МестоВПорядке(\"Сумма(Сумма) Убыв\")"), ["3", "2", "1", ""]);
    // 5, 3 and 8 pieces, then the number of records: 2, 1, 3
    assert_eq!(one("Rank(\"Количество(*) Возр, Сумма(Количество)\")"), ["2", "1", "3", ""]);
    // two cities have the same place: which have a sum over 100
    assert_eq!(one("МестоВПорядке(\"Выбор Когда Сумма(Сумма) > 100 Тогда 1 Иначе 2 Конец\")"), ["3", "1", "1", ""]);
    assert!(compose(&(calc("Х", "0") + &total("Х", "КлассификацияABC(\"Сумма(Сумма)\", 3, \"60\")")), &(pick(&["Х"]) + &group("Город", ""))).err().unwrap().contains("на один процент меньше"));
}
#[test]
fn classes_inside_of_groups_and_across() {
    let schema = calc("Класс", "0") + &total("Класс", "КлассификацияABC(\"Сумма(Сумма)\", 2, \"70\")") + &total("Сумма", "Сумма(Сумма)") + &calc("КлассГорода", "0") + &total("КлассГорода", "КлассификацияABC(\"Сумма(Сумма)\", 2, \"70\", \"Город\")");
    let d = compose(&schema, &(pick(&["Город", "Товар", "Сумма", "Класс", "КлассГорода"]) + &group("Город", &group("Товар", "")))).unwrap();
    // each product is among those of its city: Ташкент 500, 100, 50 of 650; Бухара 40, 10 of 50
    assert_eq!(lines(&d)[2..], ["Бухара|50|2|2", "Серьги|10|2|2", "Цепь|40|1|2", "Самарканд|300|1|1", "Кольцо|300|1|1", "Ташкент|650|1|1", "Кольцо|500|1|1", "Серьги|50|2|1", "Цепь|100|2|1", "Итого|1000||"]);
    // in a table a class is counted in its column: January 300 and 600, 300 begins at 66,7%; February 50 and 50, the same class
    let table = format!("<item xsi:type=\"StructureItemTable\">{}{}{}</item>", by("row", "", "Город", ""), by("column", "", "Месяц", ""), pick(&["Класс"]));
    let d = compose(&schema, &(pick(&["Город", "Месяц", "Класс"]) + &table)).unwrap();
    assert_eq!(lines(&d)[1..], ["Бухара||1|2", "Самарканд|1||1", "Ташкент|1|1|1", "Итого|||"]);
}
#[test]
fn collections() {
    assert_eq!(one("СоединитьСтроки(Упорядочить(Массив(Различные Товар), \"Убыв\"), \"+\")"), ["Цепь+Серьги", "Кольцо", "Цепь+Серьги+Кольцо", "Цепь+Серьги+Кольцо"]);
    assert_eq!(one("СоединитьСтроки(Упорядочить(ТаблицаЗначений(Товар КАК Т, Сумма КАК С), \"С Убыв\"), \"/\", \"=\")"), ["Цепь=40/Серьги=10", "Кольцо=300", "Кольцо=500/Цепь=100/Серьги=50", "Кольцо=500/Кольцо=300/Цепь=100/Серьги=50/Цепь=40/Серьги=10"]);
    assert_eq!(one("СоединитьСтроки(ПолучитьЧасть(ТаблицаЗначений(Различные Месяц, Количество КАК К), \"К, 1\"), \"/\")")[1], "3; 01.01.2026");
    // the first row of each month stays
    assert_eq!(one("Количество(Свернуть(ТаблицаЗначений(Месяц КАК М, Товар), \"М\"))"), ["1", "1", "2", "2"]);
    // 650, 300 and 50: the greatest of cities; only the cities with more than one record; only records over 45
    assert_eq!(one("Максимум(ВычислитьВыражениеСГруппировкойМассив(\"Сумма(Сумма)\", \"Город\"))")[3], "650");
    assert_eq!(one("Сумма(ВычислитьВыражениеСГруппировкойМассив(\"Сумма(Сумма)\", \"Город\", , \"Количество(*) > 1\"))")[3], "700");
    assert_eq!(one("СоединитьСтроки(ВычислитьВыражениеСГруппировкойТаблицаЗначений(\"Товар, Сумма(Сумма) КАК С\", \"Товар\", \"Сумма > 45\"), \"/\", \" \")"), ["", "Кольцо 300", "Кольцо 500/Цепь 100/Серьги 50", "Кольцо 800/Цепь 100/Серьги 50"]);
}
#[test]
fn other_functions() {
    assert_eq!(one("Каждый(Сумма > 45)"), ["Нет", "Да", "Да", "Нет"]);
    assert_eq!(one("Any(Сумма > 400)"), ["Нет", "Нет", "Да", "Да"]);
    // a condition inside of a total
    assert_eq!(one("Сумма(Выбор Когда Товар Подобно \"%ь%о\" Тогда Сумма Иначе 0 Конец)"), ["0", "300", "500", "800"]);
    // 10 and 40: the middle is 25, both are 15 from it
    assert_eq!(one("ДисперсияГенеральнойСовокупности(Сумма)")[..2], ["225", "0"]);
    assert_eq!(one("ДисперсияВыборки(Сумма)")[..2], ["450", ""]);
    assert_eq!(one("Stddev_Pop(Сумма)")[0], "15");
    // Бухара: 4 pieces for 40, 1 for 10: a line through 0 that goes up by 10
    assert_eq!(one("РегрессияНаклон(Сумма, Количество)")[0], "10");
    assert_eq!(one("РегрессияОтрезок(Сумма, Количество)")[0], "0");
    assert_eq!(one("Корреляция(Сумма, Количество)")[0], "1");
    assert_eq!(one("КовариацияВыборки(Сумма, Количество)")[0], "45");
    assert_eq!(one("Pow(Количество(*), 2) + Sqrt(16)"), ["8", "5", "13", "40"]);
    assert_eq!(one("Уровень() * 10 + НомерПоПорядку()"), ["11", "12", "13", "0"]);
    assert_eq!(one("ДлинаСтроки(Город)")[..3], ["6", "9", "7"]);
    // a running total: as the groups go, then from the greatest one; the last function is one more way to write it
    assert_eq!(one("ВычислитьВыражение(\"Сумма(Сумма)\", , , \"Первая\", \"Текущая\")")[..3], ["50", "350", "1000"]);
    assert_eq!(one("ВычислитьВыражение(\"Сумма(Сумма)\", , , \"Первая\", \"Текущая\", \"Сумма(Сумма) Убыв\")")[..3], ["1000", "950", "650"]);
    assert_eq!(one("Вычислить(\"Сумма(Сумма)\", \"ОбщийИтог\")")[0], "1000");
    assert_eq!(one("ЕстьNull(Формат(НачалоПериода(ДобавитьКДате(Максимум(Месяц), \"Месяц\", 2), \"Квартал\"), \"ДФ=dd.MM.yyyy\"), \"\")"), ["01.04.2026", "01.01.2026", "01.04.2026", "01.04.2026"]);
}

const NUM: &str = "xsi:type=\"xs:decimal\"";
fn cond(f: &str, how: &str, v: &str) -> String { format!("<filter><item xsi:type=\"FilterItemComparison\"><left xsi:type=\"Field\">{f}</left><comparisonType>{how}</comparisonType><right {NUM}>{v}</right></item></filter>") }
#[test]
fn fields_of_the_settings() {
    let title = |t: &str| format!("<lwsTitle><v8:item><v8:lang>ru</v8:lang><v8:content>{t}</v8:content></v8:item></lwsTitle>");
    // the price: of a record, and the mean one of a group; the size: of a record by its sum
    let user = format!("<userFields><item xsi:type=\"UserFieldExpression\"><dataPath>ПользовательскиеПоля.Поле1</dataPath>{}<detailExpression>Сумма / Количество</detailExpression><totalExpression>Сумма(Сумма) / Сумма(Количество)</totalExpression></item>\
        <item xsi:type=\"UserFieldCase\"><dataPath>ПользовательскиеПоля.Поле2</dataPath>{}<item>{}<value xsi:type=\"xs:string\">Крупная</value></item><item><value {NUM}>0</value><presentationValue xsi:type=\"xs:string\">Мелкая</presentationValue></item></item></userFields>", title("Цена"), title("Размер"), cond("Сумма", "GreaterOrEqual", "100"));
    let schema = total("Сумма", "Сумма(Сумма)");
    let (price, size) = ("ПользовательскиеПоля.Поле1", "ПользовательскиеПоля.Поле2");
    let look = format!("<conditionalAppearance><item><selection><item><field>{price}</field></item></selection>{}<appearance><item><parameter>ЦветТекста</parameter><value xsi:type=\"v8ui:Color\">#FF0000</value></item></appearance></item></conditionalAppearance>", cond(price, "Greater", "90"));
    let d = compose(&schema, &(user.clone() + &pick(&["Город", "Товар", "Сумма", price]) + &look + &group("Город", &group("*", "")))).unwrap();
    // 50/5, 10/1, 40/4; 300/3; 650/8 = 81.25, 500/1, 100/2, 50/5; 1000/16 = 62.5
    let l = lines(&d);
    assert_eq!(l[0], "Город|Сумма|Цена");
    let mut records: Vec<&str> = l[7..10].iter().map(String::as_str).collect();
    records.sort();
    assert_eq!(l[2..7], ["Бухара|50|10", "Цепь|40|10", "Серьги|10|10", "Самарканд|300|100", "Кольцо|300|100"]);
    assert_eq!((l[7].as_str(), l[11].as_str()), ("Ташкент|650|81,25", "Итого|1000|62,5"));
    // red are the prices over 90: Самарканд, its record, Кольцо of Ташкент
    let red: Vec<String> = d.rows.iter().filter(|r| r.cells.values().any(|c| c.style.fore == Some([255, 0, 0]))).map(|r| r.cells[&(r.cells.len() - 1).max(2)].text.clone()).collect();
    assert_eq!(red, ["100", "100", "500"]);
    // groups by the size: 500 + 300 + 100 and 50 + 40 + 10
    let d = compose(&schema, &(user.clone() + &pick(&[size, "Сумма"]) + &group(size, ""))).unwrap();
    assert_eq!(lines(&d), ["Размер|Сумма", "Мелкая|100", "Крупная|900", "Итого|1000"]);
    // not among groups: the size of a city by its own sum
    let d = compose(&schema, &(user.clone() + &pick(&["Город", "Сумма", size]) + &group("Город", ""))).unwrap();
    assert_eq!(lines(&d)[1..], ["Бухара|50|Мелкая", "Самарканд|300|Крупная", "Ташкент|650|Крупная", "Итого|1000|Крупная"]);
    // a filter of records by the price: 500, 300
    let d = compose(&schema, &(user + &cond(price, "Greater", "90") + &pick(&["Город", "Сумма"]) + &group("Город", ""))).unwrap();
    assert_eq!(lines(&d)[2..], ["Город|Сумма", "Самарканд|300", "Ташкент|500", "Итого|800"]);
}
#[test]
fn a_chart_is_data_and_a_drawing() {
    let schema = total("Сумма", "Сумма(Сумма)") + &total("Количество", "Сумма(Количество)");
    let kind = |k: &str| format!("<outputParameters><item><parameter>ТипДиаграммы</parameter><value xsi:type=\"v8ui:ChartType\">{k}</value></item><item><parameter>Заголовок</parameter><value xsi:type=\"xs:string\">Продажи &amp;amp; города</value></item></outputParameters>");
    let chart = |inner: &str| format!("<item xsi:type=\"StructureItemChart\">{inner}</item>");
    let of = |d: &Data| d.rows.iter().find_map(|r| r.chart.clone()).expect("a chart");
    let set = pick(&["Город", "Месяц", "Сумма"]) + &chart(&(by("point", "", "Город", "") + &by("series", "", "Месяц", "") + &pick(&["Сумма"]) + &kind("StackedColumn")));
    let d = compose(&schema, &set).unwrap();
    let c = of(&d);
    let n = |v: i64| Some(v.into());
    assert_eq!((c.kind.as_str(), c.form, c.stacked, c.title.as_str()), ("ГистограммаСНакоплением", Form::Column, true, "Продажи &amp; города"));
    assert_eq!(c.points, ["Бухара", "Самарканд", "Ташкент"]);
    assert_eq!(c.series.iter().map(|s| (s.name.as_str(), s.values.clone())).collect::<Vec<_>>(), [("01.01.2026", vec![None, n(300), n(600)]), ("01.02.2026", vec![n(50), None, n(50)])]);
    // the same numbers stay as a table; the file has the drawing
    assert_eq!(lines(&d).last().unwrap(), "Итого|900|100|1000");
    let h = String::from_utf8(registr::sheet_out::save(&d, "HTML").unwrap()).unwrap();
    assert_eq!((h.matches("<svg ").count(), h.matches("<title>Ташкент, 01.01.2026: 600</title>").count()), (1, 1));
    assert!(h.contains("aria-label=\"Продажи &amp;amp; города\""));
    // it goes through the thread that composes
    assert_eq!(registr::report::Page::of(d.clone(), 0).data().rows[0].chart.as_deref(), Some(&*c));
    // no series: one for each resource
    let c = of(&compose(&schema, &(pick(&["Сумма", "Количество"]) + &chart(&(by("point", "", "Город", "") + &kind("Line"))))).unwrap());
    assert_eq!((c.form, c.stacked), (Form::Line, false));
    assert_eq!(c.series.iter().map(|s| (s.name.as_str(), s.values.clone())).collect::<Vec<_>>(), [("Сумма", vec![n(50), n(300), n(650)]), ("Количество", vec![n(5), n(3), n(8)])]);
}
#[test]
fn a_point_in_time_is_a_parameter() {
    let q = "ВЫБРАТЬ \"А\" КАК Город, \"Б\" КАК Товар, &amp;Дата КАК Месяц, 1 КАК Количество, ВЫРАЗИТЬ(2 КАК ЧИСЛО(10, 0)) КАК Сумма";
    let p = |n: &str, e: &str| format!("<parameter><name>{n}</name><useRestriction>{}</useRestriction><expression>{e}</expression></parameter>", !e.is_empty());
    let (i, m) = base(q, &(total("Сумма", "Сумма(Сумма)") + &p("Момент", "") + &p("Дата", "НачалоПериода(&amp;Момент.Дата, \"Месяц\")")), &(pick(&["Месяц", "Сумма"]) + &group("Месяц", "")));
    let s = i.report_variants(m).unwrap().remove(0).2;
    let given = part_of(&s).unwrap().at("параметрыданных");
    part_of(&given).unwrap().set_param("Момент", Value::obj(Obj::Moment(make_date(2026, 12, 24, 10, 30, 0), Value::Undefined)));
    let l = lines(&made(&i, m, &s).unwrap());
    assert_eq!((l[0].as_str(), l[3].as_str()), ("Параметры: Момент: 24.12.2026 10:30:00", "01.12.2026|2"));
}
#[test]
fn a_module_makes_fields_and_takes_groups() {
    // three groups, 1000 in all, and the current one
    assert_eq!(one("Модуль.Описать(ГрупповаяОбработка(\"Сумма(Сумма) КАК С\"))")[..3], ["3/1000/50", "3/1000/300", "3/1000/650"]);
    let (i, m) = base(&sales(), &total("Сумма", "Сумма(Сумма)"), "");
    let set = i.call_export("Модуль.СвоиПоля", vec![]).unwrap();
    let c = made(&i, m, &set).unwrap().rows.iter().find_map(|r| r.chart.clone()).unwrap();
    assert_eq!((c.form, c.title.as_str(), &c.series[0].values[..]), (Form::Pie, "Дважды", &[Some(100.into()), Some(600.into()), Some(1300.into())][..]));
}

/// A layout for a collection of values has queries without braces, with the filter and the values it needs: modules run them themselves.
#[test]
fn a_layout_gives_ready_queries() {
    let query = format!("ВЫБРАТЬ Т.Город КАК Город, Т.Товар КАК Товар, Т.Месяц КАК Месяц, Т.Количество КАК Количество, Т.Сумма КАК Сумма ИЗ ({}) КАК Т ГДЕ Т.Сумма &gt; &amp;Порог {{ГДЕ Т.Город}}", sales());
    let limit = "<parameter><name>Порог</name><valueType><v8:Type>xs:decimal</v8:Type></valueType><value xsi:type=\"xs:decimal\">40</value><use>Always</use></parameter>";
    let (i, _) = base(&query, limit, &(pick(&["Город", "Товар", "Сумма"]) + &group("*", "")));
    let ask = |f: &str, v: &str, change: bool| { let v = i.call_export("Модуль.Готовый", vec![Value::str(f), Value::str(v), Value::Bool(change)]).unwrap_or_else(|x| panic!("{x}")); i.text(&v).unwrap().replace('\u{a0}', "") };
    // the brace takes the filter; a field that no brace has goes around the query
    assert_eq!(ask("Город", "Бухара", false), "0: 50 100 300 500");
    assert_eq!(ask("Товар", "Кольцо", false), "0: 50 100");
    // composed as before, with the text that the module has changed
    assert_eq!(ask("Город", "Бухара", true), "0: 50 100 300 900");
}
