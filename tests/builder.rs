//! `ПостроительОтчета`: a query with `{…}`, its settings, the filter by names, totals and the document in its usual look.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::path::{Path, PathBuf};

struct Base(PathBuf);
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const CODE: &str = bsl_text! {
    |
    |Функция Пуск(Текст) Экспорт
    |  Перем Р;
    |  Выполнить(Текст);
    |  Возврат Р;
    |КонецФункции
    |Функция Лист(Д) Экспорт
    |  Т = "";
    |  Для У = 1 По Д.ВысотаТаблицы Цикл
    |    С = "";
    |    Для Х = 1 По Д.ШиринаТаблицы Цикл Ч = Д.Область(У, Х).Текст; С = С + ?(Х = 1, "", "|") + Ч; КонецЦикла;
    |    Т = Т + ?(У = 1, "", Символы.ПС) + С;
    |  КонецЦикла;
    |  Возврат Т;
    |КонецФункции
    |Функция Ряды(Т) Экспорт
    |  Р = "";
    |  Для Каждого С Из Т Цикл Для Каждого К Из Т.Колонки Цикл Р = Р + С[К.Имя] + "|"; КонецЦикла; Р = Р + ";"; КонецЦикла;
    |  Возврат Р;
    |КонецФункции
    |
};
fn base() -> (Base, Interp) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("registr-builder-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &dir);
    std::fs::create_dir_all(dir.join("CommonModules/Код/Ext")).unwrap();
    std::fs::write(dir.join("CommonModules/Код.xml"), "<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9d13\"><Properties><Name>Код</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>").unwrap();
    std::fs::write(dir.join("CommonModules/Код/Ext/Module.bsl"), CODE).unwrap();
    let i = Interp::open(&dir, ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    (Base(dir), i)
}
fn run(i: &Interp, text: &str) -> String { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).unwrap_or_else(|x| format!("! {x}")) }
const START: &str = "П = Новый ПостроительОтчета; П.Текст = \"ВЫБРАТЬ Т.Ссылка.Клиент КАК Клиент, Т.Ссылка.Дата КАК Дата, Т.Количество КАК Количество, Т.Сумма КАК Сумма {ВЫБРАТЬ Клиент.*, Т.Товар.* КАК Товар, Количество, Сумма} ИЗ Документ.Заказ.Товары КАК Т {ГДЕ Т.Ссылка.Клиент.* КАК Клиент, Т.Товар.* КАК Товар, Т.Количество КАК Количество} УПОРЯДОЧИТЬ ПО Дата {УПОРЯДОЧИТЬ ПО Количество, Сумма} ИТОГИ СУММА(Количество), СУММА(Сумма) ПО ОБЩИЕ, Клиент {ИТОГИ ПО Клиент.*, Товар.*}\"; ";

#[test]
fn a_filter_chosen_fields_and_an_order_change_the_query() {
    let (_b, i) = base();
    let with = |t: &str| run(&i, &format!("{START}{t}"));
    let rows = "Р = Код.Ряды(П.ПолучитьЗапрос().Выполнить().Выгрузить(ОбходРезультатаЗапроса.Прямой))";
    // as the text says: an overall total, then clients
    let all = with(rows);
    assert!(all.starts_with("||6|9000|;ООО «Восток»||4|6000|;"), "{all}");
    assert_eq!(with("П.ЗаполнитьНастройки(); Р = \"\" + П.ВыбранныеПоля.Количество() + П.ИзмеренияСтроки.Количество() + П.ИзмеренияСтроки[0].Имя + П.Порядок[0].ПутьКДанным + П.Отбор.Количество()"), "41КлиентДата0");
    // a filter by an attribute of what a field refers to
    let some = with(&format!("П.ЗаполнитьНастройки(); О = П.Отбор.Добавить(\"Клиент.Наименование\"); О.ВидСравнения = ВидСравнения.Равно; О.Значение = \"ИП Каримов\"; О.Использование = Истина; {rows}"));
    assert!(some.starts_with("||2|3000|;ИП Каримов||2|3000|;") && !some.contains("Восток"), "{some}");
    // one that is not in use changes nothing; `Установить` puts a value and turns it on
    assert_eq!(with(&format!("П.Отбор.Добавить(\"Количество\"); {rows}")), all);
    assert_eq!(with("П.Отбор.Добавить(\"Количество\"); П.Отбор.Количество.Установить(3); П.ИзмеренияСтроки.Очистить(); П.Выполнить(); Р = П.Результат.Выгрузить().Итог(\"Количество\")"), "6");
    // between two values, in a list
    assert_eq!(with("П.ЗаполнитьНастройки(); О = П.Отбор.Добавить(\"Количество\"); О.ВидСравнения = ВидСравнения.ИнтервалВключаяГраницы; О.ЗначениеС = 2; О.ЗначениеПо = 3; О.Использование = Истина; П.Выполнить(); В = П.Результат.Выбрать(); В.Следующий(); Р = В.Количество"), "5");
    // an order and fields of a person
    let down = with("П.ЗаполнитьНастройки(); П.Порядок.Очистить(); П.Порядок.Добавить(\"Сумма\", , , НаправлениеСортировки.Убыв); П.ИзмеренияСтроки.Очистить(); З = П.ПолучитьЗапрос(); Р = Код.Ряды(З.Выполнить().Выгрузить())");
    assert!(down.find("4500").unwrap() < down.find("|3000").unwrap(), "{down}");
    // parameters go with the query
    assert_eq!(run(&i, "П = Новый ПостроительОтчета(); П.Текст = \"ВЫБРАТЬ &Число + 1 КАК А\"; П.Параметры.Вставить(\"Число\", 41); П.Выполнить(); Р = П.Результат.Выгрузить()[0].А"), "42");
    // settings are taken from one and given to another
    assert_eq!(with("П.ЗаполнитьНастройки(); О = П.Отбор.Добавить(\"Количество\"); О.Значение = 2; О.Использование = Истина; Н = П.ПолучитьНастройки(); П.Отбор.Очистить(); П.УстановитьНастройки(Н); П.ИзмеренияСтроки.Очистить(); П.Выполнить(); В = П.Результат.Выбрать(); В.Следующий(); Р = В.Количество"), "2");
}
#[test]
fn a_document_in_the_usual_look() {
    let (_b, i) = base();
    let sheet = run(&i, &format!("{START}П.ЗаполнитьНастройки(); П.АвтоДетальныеЗаписи = Ложь; П.ТекстЗаголовка = \"Продажи\"; Д = Новый ТабличныйДокумент; П.Вывести(Д); Р = Код.Лист(Д)"));
    let rows: Vec<&str> = sheet.lines().collect();
    assert!(rows[1].contains("Продажи"), "{sheet}");
    assert!(rows[3].starts_with("||Клиент|"), "{sheet}");
    assert!(sheet.contains("ООО «Восток»") && rows.iter().any(|r| r.contains("Итого") && r.contains("9")), "{sheet}");
    // rows across columns
    let cross = run(&i, &format!("{START}П.ЗаполнитьНастройки(); П.ИзмеренияКолонки.Добавить(\"Товар\"); П.ВыбранныеПоля.Очистить(); П.ВыбранныеПоля.Добавить(\"Сумма\"); Д = Новый ТабличныйДокумент; П.Вывести(Д); Р = Код.Лист(Д)"));
    assert!(cross.contains("Кольцо") && cross.contains("ИП Каримов"), "{cross}");
    // a table instead of a query; the first three rows and two columns are the frame, which modules cut off
    let table = run(&i, "Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"Имя\", , \"Название\"); Т.Колонки.Добавить(\"Сколько\"); Для А = 1 По 2 Цикл С = Т.Добавить(); С.Имя = \"Строка \" + А; С.Сколько = А; КонецЦикла; П = Новый ПостроительОтчета; П.ИсточникДанных = Новый ОписаниеИсточникаДанных(Т); Д = Новый ТабличныйДокумент; П.Вывести(Д); Д.УдалитьОбласть(Д.Область(\"R1:R3\"), ТипСмещенияТабличногоДокумента.ПоВертикали); Д.УдалитьОбласть(Д.Область(\"R1C1:R\" + Д.ВысотаТаблицы + \"C2\"), ТипСмещенияТабличногоДокумента.ПоГоризонтали); Р = Код.Лист(Д)");
    assert!(table.starts_with("Название|Сколько\nСтрока 1|1\nСтрока 2|2"), "{table}");
    // a part of the cells goes and the others take its place
    let cut = |how: &str| run(&i, &format!("Д = Новый ТабличныйДокумент; Для У = 1 По 3 Цикл Для Х = 1 По 3 Цикл Д.Область(У, Х).Текст = \"\" + У + Х; КонецЦикла; КонецЦикла; Д.УдалитьОбласть(Д.Область(1, 1, 1, 2){how}); Р = Код.Лист(Д)"));
    assert_eq!(cut(", ТипСмещенияТабличногоДокумента.ПоГоризонтали"), "13||\n21|22|23\n31|32|33");
    assert_eq!(cut(", ТипСмещенияТабличногоДокумента.ПоВертикали"), "21|22|13\n31|32|23\n||33");
    assert_eq!(cut(""), "||13\n21|22|23\n31|32|33");
}

#[test]
fn rows_of_a_template_move_its_areas_and_pictures() {
    let (_dir, i) = base();
    let start = "Д = Новый ТабличныйДокумент; Для У = 1 По 4 Цикл Д.Область(У, 1).Текст = У; КонецЦикла; Д.Область(1, , 1, ).Имя = \"Шапка\"; Д.Область(2, , 3, ).Имя = \"Строка\"; Д.Область(4, , 4, ).Имя = \"Подвал\"; \
                 Р1 = Д.Рисунки.Добавить(ТипРисункаТабличногоДокумента.Картинка); Р1.Имя = \"Знак\"; Р1.Расположить(Д.Область(4, 1, 4, 1)); ";
    let told = " Р = Код.Лист(Д); Для Каждого Часть Из Д.Области Цикл Р = Р + \";\" + Часть.Имя + Часть.Верх + \"-\" + Часть.Низ; КонецЦикла; Р = Р + \";\" + Д.Рисунки.Количество()";
    let after = |act: &str| run(&i, &format!("{start}{act}{told}"));
    let down = "ТипСмещенияТабличногоДокумента.ПоВертикали";
    assert_eq!(after(&format!("Д.ВставитьОбласть(Д.Область(3, , 3, ), Д.Область(3, , 3, ), {down});")), "1\n2\n3\n3\n4;Шапка1-1;Строка2-4;Подвал5-5;1", "a row inside an area makes it longer");
    assert_eq!(after("Д.УдалитьОбласть(Д.Область(2, , 2, ));"), "1\n3\n4;Шапка1-1;Строка2-2;Подвал3-3;1", "the areas below go up");
    assert_eq!(after("Д.УдалитьОбласть(Д.Область(2, , 4, ));"), "1;Шапка1-1;0", "areas and pictures of rows that are gone go, too");
}
