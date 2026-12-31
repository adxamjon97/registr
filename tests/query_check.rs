//! Texts of queries in modules: what is wrong in them is told at its place, and what cannot be known is not spoken of.
use andoza::text;
use registr::meta::{load, Config};
use registr::query_check::{faults, whole, Fault};
use std::path::Path;

fn shop() -> Config { load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo")).unwrap() }
/// A module with one query, whose lines begin with `|`.
fn module(query: &str) -> String { format!("Процедура П()\n\tЗапрос = Новый Запрос(\n\t\"{}\");\nКонецПроцедуры\n", query.replace('\n', "\n\t|")) }
fn found(query: &str) -> Vec<Fault> { faults(&shop(), &module(query)) }
fn texts(query: &str) -> Vec<String> { found(query).into_iter().map(|f| f.text).collect() }
/// The piece of the module that a fault points at.
fn pointed(module: &str, f: &Fault) -> String { module.lines().nth(f.line - 1).unwrap().chars().skip(f.from - 1).take(f.to - f.from).collect() }
#[track_caller]
fn one(query: &str, at: &str, text: &str) {
    let found = found(query);
    assert_eq!(found.iter().map(|f| (pointed(&module(query), f), f.text.clone())).collect::<Vec<_>>(), [(at.to_string(), text.to_string())]);
}

#[test]
fn a_table_that_the_configuration_lacks() {
    one(text! {
        |ВЫБРАТЬ
        |	Т.Ссылка
        |ИЗ
        |	Справочник.Товар КАК Т
    }, "Товар", "Запрос: таблицы «Справочник.Товар» нет в конфигурации");
    one("ВЫБРАТЬ Т.Ссылка ИЗ Документ.Реализация.Услуги КАК Т", "Услуги", "Запрос: таблицы «Документ.Реализация.Услуги» нет в конфигурации");
    one("SELECT T.Ref FROM Catalog.Goods AS T", "Goods", "Запрос: таблицы «Catalog.Goods» нет в конфигурации");
}
#[test]
fn a_field_that_the_table_lacks() {
    one(text! {
        |ВЫБРАТЬ
        |	Т.Ссылка КАК Ссылка,
        |	Т.Цвет КАК Цвет
        |ИЗ
        |	Справочник.Товары КАК Т
    }, "Цвет", "Запрос: поля «Цвет» нет в таблице «Т»");
    one("ВЫБРАТЬ О.Количество ИЗ РегистрНакопления.ОстаткиТоваров.Остатки(&Дата, Склад = &Склад) КАК О", "Количество", "Запрос: поля «Количество» нет в таблице «О»");
    one("ВЫБРАТЬ О.Товар ИЗ РегистрНакопления.ОстаткиТоваров.Остатки(, Магазин = &Склад) КАК О", "Магазин", "Запрос: поля «Магазин» нет ни в одной таблице");
}
#[test]
fn a_field_through_a_reference_is_a_warning() {
    let query = "ВЫБРАТЬ Т.Ссылка.Склад.Адресс ИЗ Документ.Реализация.Товары КАК Т";
    one(query, "Адресс", "Запрос: «Т.Ссылка.Склад.Адресс»: поля «Адресс» нет в таблице «Справочник.Склады»");
    assert!(found(query)[0].warn);
}
#[test]
fn aliases_that_nothing_has_or_two_have() {
    one("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Тов.Цена > 0", "Тов", "Запрос: таблицы с псевдонимом «Тов» нет");
    one("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т, Справочник.Склады КАК Т", "Т", "Запрос: псевдоним «Т» уже есть у другой таблицы");
    one("ВЫБРАТЬ Т.Ссылка КАК А, Т.Цена КАК А ИЗ Справочник.Товары КАК Т", "А", "Запрос: поле «А» уже есть среди полей");
}
#[test]
fn parts_of_a_union_with_different_numbers_of_fields() {
    one("ВЫБРАТЬ Т.Ссылка, Т.Цена ИЗ Справочник.Товары КАК Т ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ С.Ссылка ИЗ Справочник.Склады КАК С", "С", "Запрос: полей в частях ОБЪЕДИНИТЬ разное количество: 2 и 1");
}
#[test]
fn an_error_of_syntax_at_its_line() {
    let query = text! {
        |ВЫБРАТЬ
        |	Т.Ссылка
        |ИЗ
        |	Справочник.Товары КАК Т
        |ГДЕ
        |	Т.Цена > > 5
    };
    one(query, ">", "Запрос: ожидается выражение, а здесь «>»");
    assert_eq!((found(query)[0].line, found(query)[0].warn), (8, false));
    assert_eq!(texts("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ (Т.Цена > 5"), ["Запрос: ожидается ), а текст кончился"]);
}
#[test]
fn values_and_types_by_their_names() {
    one("ВЫБРАТЬ Т.Ссылка ИЗ Документ.Оплата КАК Т ГДЕ Т.Дата > &Д И &Вид = ЗНАЧЕНИЕ(Перечисление.ВидыОплаты.Бартер)", "Бартер", "Запрос: значения «Перечисление.ВидыОплаты.Бартер» нет в конфигурации");
    one("ВЫБРАТЬ Т.Ссылка ИЗ Документ.Оплата КАК Т ГДЕ Т.Основание ССЫЛКА Документ.Счет", "Счет", "Запрос: «Документ.Счет» нет в конфигурации");
}

#[test]
fn a_batch_knows_its_own_temporary_tables() {
    let first = "ВЫБРАТЬ Т.Ссылка КАК Товар, Т.Цена КАК Цена ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т;\n";
    assert!(texts(&format!("{first}ВЫБРАТЬ ВТ.Товар.Наименование, ВТ.Цена ИЗ ВТ КАК ВТ УПОРЯДОЧИТЬ ПО Цена ИТОГИ СУММА(Цена) ПО ОБЩИЕ")).is_empty());
    one(&format!("{first}ВЫБРАТЬ ВТ.Количество ИЗ ВТ КАК ВТ"), "Количество", "Запрос: поля «Количество» нет в таблице «ВТ»");
    one(&format!("{first}ВЫБРАТЬ ВТ.Товар.Вес ИЗ ВТ КАК ВТ"), "Вес", "Запрос: «ВТ.Товар.Вес»: поля «Вес» нет в таблице «Справочник.Товары»");
}
#[test]
fn what_cannot_be_known_is_not_spoken_of() {
    let silent = [
        "ВЫБРАТЬ В.Что ИЗ ВТ_ИзДругогоМеста КАК В ГДЕ Нечто = 1",
        "ВЫБРАТЬ В.Что ИЗ &Таблица КАК В",
        "ВЫБРАТЬ Т.%1 ИЗ Справочник.%2 КАК Т",
        "ВЫБРАТЬ Т.Ссылка ИЗ #Таблица КАК Т",
        "ВЫБРАТЬ &Поля ИЗ Справочник.Товары КАК Т ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ 1, 2",
        "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т &Соединения ГДЕ Т.Цена > 0",
        "ВЫБРАТЬ Т.Представление, Т.ВерсияДанных, Т.Ссылка.Представление, Т.Предопределенный ИЗ Справочник.Товары КАК Т",
        "ВЫБРАТЬ Т.Товары.(Товар, Количество), Т.Товары.Товар ИЗ Документ.Реализация КАК Т",
        "ВЫБРАТЬ Т.Товар ИЗ Документ.Реализация.Товары КАК Т ГДЕ (Т.Товар, Т.Ссылка.Склад) В (ВЫБРАТЬ О.Товар, О.Склад ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК О ГДЕ О.КоличествоОстаток > Т.Количество)",
        "ВЫБРАТЬ НАЧАЛОПЕРИОДА(Т.Дата, МЕСЯЦ) КАК Месяц, О.Период ИЗ Документ.Реализация КАК Т ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Продажи.Обороты(, , Месяц, ) КАК О ПО О.Период = НАЧАЛОПЕРИОДА(Т.Дата, МЕСЯЦ)",
        "Выбрать товар из списка",
    ];
    silent.iter().for_each(|q| assert_eq!(texts(q), [""; 0], "{q}"));

    let cfg = shop();
    let pieces = [
        "Т = \"ВЫБРАТЬ Т.Нет ИЗ Справочник.Товары КАК Т\" + Условие;",
        "Т = \"ВЫБРАТЬ Т.Нет ИЗ Справочник.Товары КАК Т ГДЕ\";\nТ = Т + \" Т.Цена > 0\";",
        "Т = \"ВЫБРАТЬ Т.Нет ИЗ Справочник.Заглушка КАК Т\";\nТ = СтрЗаменить(Т, \"Справочник.Заглушка\", Имя);",
    ];
    pieces.iter().for_each(|p| assert_eq!(faults(&cfg, &format!("Процедура П()\n{p}\nКонецПроцедуры")), [], "{p}"));
}
#[test]
fn places_after_quotes_remarks_and_empty_lines() {
    let module = "Процедура П()\r\n\tТекст = \"// список\r\n\t|ВЫБРАТЬ \"\"а\"\" КАК А,\r\n\t// remark\r\n\r\n\t|\tТ.Ой, Т.Ах\r\n\t|ИЗ Справочник.Товары КАК Т\";\r\nКонецПроцедуры";
    let found = faults(&shop(), module);
    assert_eq!(found.iter().map(|f| (f.line, pointed(module, f))).collect::<Vec<_>>(), [(6, "Ой".to_string()), (6, "Ах".to_string())]);
}
#[test]
fn the_examples_have_no_faults() {
    // not every copy of the source has both
    for dir in ["examples/savdo", "examples/markaz"].into_iter().filter(|dir| Path::new(env!("CARGO_MANIFEST_DIR")).join(dir).is_dir()) {
        let whole = whole(&load(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).unwrap()).unwrap();
        assert!(whole.modules > 0 && whole.faults.is_empty(), "{:?}", whole.faults);
    }
}
