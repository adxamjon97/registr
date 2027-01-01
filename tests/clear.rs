//! What makes code clear: full names in queries, parts of a method, how hard a method is to follow.
use andoza::{bsl_text, text};
use registr::burden::{self, Why};
use registr::{aliases, style};

fn full(query: &str) -> Option<String> { aliases::full(query).map(|named| named.text) }

#[test]
fn tables_get_full_names() {
    let cases = [
        ("a catalog", "ВЫБРАТЬ Т.Код КАК Код ИЗ Справочник.Товары КАК Т ГДЕ Т.Код > 1", "ВЫБРАТЬ Товары.Код КАК Код ИЗ Справочник.Товары КАК Товары ГДЕ Товары.Код > 1"),
        ("a part of a document", "ВЫБРАТЬ Т.Цена ИЗ Документ.Приход.Товары КАК Т", "ВЫБРАТЬ ПриходТовары.Цена ИЗ Документ.Приход.Товары КАК ПриходТовары"),
        ("a virtual table", "ВЫБРАТЬ О.Товар ИЗ РегистрНакопления.Запасы.Остатки(&Дата, Склад = &Склад) КАК О", "ВЫБРАТЬ ЗапасыОстатки.Товар ИЗ РегистрНакопления.Запасы.Остатки(&Дата, Склад = &Склад) КАК ЗапасыОстатки"),
        ("a virtual table that is called like its register", "ВЫБРАТЬ О.Товар ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК О", "ВЫБРАТЬ ОстаткиТоваров.Товар ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК ОстаткиТоваров"),
        ("a table twice", "ВЫБРАТЬ А.Код, Б.Код ИЗ Справочник.Товары КАК А, Справочник.Товары КАК Б", "ВЫБРАТЬ Товары.Код, Товары2.Код ИЗ Справочник.Товары КАК Товары, Справочник.Товары КАК Товары2"),
        ("a field of the same name", "ВЫБРАТЬ Товары ИЗ Справочник.Товары КАК Т ГДЕ Т.Код = 1", "ВЫБРАТЬ Товары ИЗ Справочник.Товары КАК Товары2 ГДЕ Товары2.Код = 1"),
        ("one inside another", "ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т ГДЕ Т.Код В (ВЫБРАТЬ Ц.Код ИЗ Справочник.Цены КАК Ц ГДЕ Ц.Товар = Т.Ссылка)", "ВЫБРАТЬ Товары.Код ИЗ Справочник.Товары КАК Товары ГДЕ Товары.Код В (ВЫБРАТЬ Цены.Код ИЗ Справочник.Цены КАК Цены ГДЕ Цены.Товар = Товары.Ссылка)"),
        ("one letter for two tables", "ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Т.Код ИЗ Справочник.Услуги КАК Т", "ВЫБРАТЬ Товары.Код ИЗ Справочник.Товары КАК Товары ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Услуги.Код ИЗ Справочник.Услуги КАК Услуги"),
        ("a query as a table", "ВЫБРАТЬ А.Код ИЗ (ВЫБРАТЬ Код ИЗ Справочник.Товары) КАК А", "ВЫБРАТЬ ВложенныйЗапрос.Код ИЗ (ВЫБРАТЬ Код ИЗ Справочник.Товары) КАК ВложенныйЗапрос"),
        ("in English", "SELECT T.Code FROM Catalog.Goods AS T", "SELECT Goods.Code FROM Catalog.Goods AS Goods"),
    ];
    for (what, was, want) in cases { assert_eq!(full(was).as_deref(), Some(want), "{what}") }
}

#[test]
fn names_that_are_clear_or_doubtful_stay() {
    for (what, query) in [
        ("long ones", "ВЫБРАТЬ Товары.Код ИЗ Справочник.Товары КАК Товары"),
        ("a short table", "ВЫБРАТЬ А.Код ИЗ ВТ КАК А"),
        ("a name from nowhere", "ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т; ВЫБРАТЬ Т.Код ИЗ Справочник.Цены КАК Цены"),
    ] { assert_eq!(full(query), None, "{what}") }
}

#[test]
fn short_names_of_a_query_are_told_of() {
    let rules = |query: &str| registr::standards::find(&format!("Текст = \"{query}\";")).iter().filter(|finding| finding.rule == "K-1").count();
    assert_eq!(rules("ВЫБРАТЬ Т.Код КАК К ИЗ Справочник.Товары КАК Т"), 1, "one line is told of once");
    assert_eq!(rules("ВЫБРАТЬ Устройства.ОС КАК ОС ИЗ Справочник.Устройства КАК Устройства"), 0, "the field is called so where it is kept");
}

#[test]
fn a_name_another_text_speaks_of_stays() {
    let code = |more: &str| format!("Запрос = Новый Запрос(\"ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т\");\n{more}\n");
    assert!(style::module(&code("Сообщить(\"Счёт.\");")).contains("КАК Товары\n"), "other words do not matter");
    assert!(style::module(&code("Запрос.Текст = СтрЗаменить(Запрос.Текст, \"Т.Код\", \"Т.Имя\");")).contains("КАК Т\n"), "the code looks for the short name");
}

#[test]
fn a_long_method_is_parted() {
    let was = bsl_text! {
        |Функция Цена(Товар, Дата) Экспорт
        |  Если Товар.Пустая() Тогда Возврат 0; КонецЕсли;
        |  Граница = Дата + 1;
        |  Запрос = Новый Запрос("
        |    |ВЫБРАТЬ
        |    |  Цены.Цена КАК Цена
        |    |ИЗ
        |    |  РегистрСведений.Цены КАК Цены
        |    |");
        |  Запрос.УстановитьПараметр("Товар", Товар);
        |  Выборка = Запрос.Выполнить().Выбрать();
        |  Если Выборка.Следующий() Тогда
        |    Цена = Выборка.Цена;
        |    Скидка = 0;
        |  КонецЕсли;
        |  // what is told
        |  Возврат Цена;
        |КонецФункции
    };
    let want = text! {
        |Функция Цена(Товар, Дата) Экспорт
        |  Если Товар.Пустая() Тогда Возврат 0; КонецЕсли;
        |  Граница = Дата + 1;
        |  
        |  Запрос = Новый Запрос("
        |    |ВЫБРАТЬ
        |    |  Цены.Цена КАК Цена
        |    |ИЗ
        |    |  РегистрСведений.Цены КАК Цены
        |    |");
        |  
        |  Запрос.УстановитьПараметр("Товар", Товар);
        |  
        |  Выборка = Запрос.Выполнить().Выбрать();
        |  Если Выборка.Следующий() Тогда
        |    Цена   = Выборка.Цена;
        |    Скидка = 0;
        |  КонецЕсли;
        |  
        |  // what is told
        |  Возврат Цена;
        |КонецФункции
    };
    let now = style::module(was);
    assert_eq!(now.trim_end(), want, "parts are apart");
    assert_eq!(style::module(&now), now, "the second time nothing changes");
}

#[test]
fn a_short_method_is_one_part() {
    let code = "Процедура Дело()\n  Для Каждого Строка Из Товары Цикл\n    Строка.Дело();\n  КонецЦикла;\n  Записать();\nКонецПроцедуры\n";
    assert_eq!(style::module(code), code);
}

#[test]
fn a_method_costs_what_breaks_its_way() {
    let sums = |code: &str| burden::of(code).iter().map(burden::Burden::sum).collect::<Vec<_>>();
    let cases = [
        ("a straight one", "Процедура Дело() А = 1; Б(); КонецПроцедуры", 0),
        ("branches", "Процедура Дело() Если А Тогда Б(); ИначеЕсли В Тогда Г(); Иначе Д(); КонецЕсли; КонецПроцедуры", 3),
        ("depth", "Процедура Дело() Для Каждого А Из Б Цикл Если А Тогда Пока В Цикл КонецЦикла; КонецЕсли; КонецЦикла; КонецПроцедуры", 1 + 2 + 3),
        ("one chain", "Функция Дело() Возврат А И Б И В; КонецФункции", 1),
        ("two chains", "Функция Дело() Возврат А И Б ИЛИ В; КонецФункции", 2),
        ("an error", "Процедура Дело() Попытка А(); Исключение Б(); КонецПопытки; КонецПроцедуры", 1),
        ("a choice in a choice", "Функция Дело() Возврат ?(А, ?(Б, 1, 2), 3); КонецФункции", 1 + 2),
        ("itself", "Функция Дело(А) Экспорт Возврат Дело(А - 1); КонецФункции", 1),
        ("a method of an object", "Функция Дело(А) Возврат А.Дело(1); КонецФункции", 0),
    ];
    for (what, code, sum) in cases { assert_eq!(sums(code), [sum], "{what}") }
}

#[test]
fn reasons_know_their_lines() {
    let code = "// first\nФункция Дело(А,\n  Б) Экспорт\n  Если А Тогда\n    Для Н = 1 По Б Цикл\n    КонецЦикла;\n  КонецЕсли;\nКонецФункции\n\nПроцедура Ещё()\n  Если А Тогда";
    let found = burden::of(code);
    assert_eq!((found[0].head, found[0].after, found[0].end), (2, 3, 8), "the heading has two lines");
    assert_eq!(found[0].reasons.iter().map(|reason| (reason.line, reason.why, reason.cost)).collect::<Vec<_>>(), [(4, Why::Branch, 1), (5, Why::Loop, 2)]);
    assert_eq!((found[1].name.as_str(), found[1].sum()), ("Ещё", 1), "a method that is being written");
}
