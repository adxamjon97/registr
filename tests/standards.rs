//! Our standards: their texts are whole, the wrong example is found by the program and the right one is not.
use andoza::bsl_text;
use registr::docs::rules;
use registr::standards::{self, CHECKED, find};
use std::path::Path;

fn numbers(code: &str) -> Vec<&'static str> { find(code).into_iter().map(|finding| finding.rule).collect() }

#[test]
fn every_text_is_whole() {
    let all: Vec<_> = rules::rules().collect();
    assert!(all.len() >= CHECKED.len(), "fewer texts than checks");
    CHECKED.iter().for_each(|number| assert!(rules::find(number).is_some(), "{number} is checked and has no text"));
    for (index, rule) in all.iter().enumerate() {
        assert!(!rule.lead[0].is_empty() && !rule.why.is_empty() && !rule.wrong.is_empty() && !rule.right.is_empty() && rule.unless.is_some(), "{} lacks a part", rule.number);
        assert!(all[..index].iter().all(|other| other.number != rule.number), "{} stands twice", rule.number);
        rule.near.iter().for_each(|near| assert!(rules::find(near).is_some(), "{} leads to {near}, there is none", rule.number));
    }
}

#[test]
fn the_wrong_example_is_found_and_the_right_one_is_not() {
    let shop = registr::meta::load(Path::new("examples/savdo")).unwrap();
    for rule in rules::rules() {
        for code in [&rule.wrong, &rule.right] {
            registr::parser::parse_module("", code, &Default::default()).unwrap_or_else(|error| panic!("{}: {error}\n{code}", rule.number));
            let faults = registr::query_check::faults(&shop, code);
            assert!(faults.is_empty(), "{}: the query is wrong: {faults:?}", rule.number);
        }
        if rule.is_checked() { assert!(numbers(&rule.wrong).contains(&rule.number), "{} is not found in its wrong example: {:?}", rule.number, find(&rule.wrong)) }
        assert_eq!(find(&rule.right), [], "{}: the right example breaks a standard", rule.number);
    }
}

#[test]
fn a_place_is_told_by_its_line() {
    let code = bsl_text! {
        |Процедура Проверка(Товары)
        |  Для Каждого Товар Из Товары Цикл
        |    Запрос = Новый Запрос("
        |      |ВЫБРАТЬ
        |      |  *
        |      |ИЗ
        |      |  Справочник.Товары КАК Товары
        |      |");
        |    Результат = Запрос.Выполнить();
        |  КонецЦикла;
        |КонецПроцедуры
    };
    assert_eq!(find(code).iter().map(|finding| (finding.line, finding.rule)).collect::<Vec<_>>(), [(5, "S-4"), (9, "S-1")], "the line of the star and the line of the call");
}

#[test]
fn a_remark_with_the_number_says_that_it_is_meant() {
    let code = bsl_text! {
        |Для Каждого Склад Из Склады Цикл
        |  // S-1: складов всегда два
        |  Результат = Запрос.Выполнить();
        |КонецЦикла;
        |Запрос = Новый Запрос("ВЫБРАТЬ * ИЗ Справочник.Товары"); // S-4: разовая проверка
    };
    assert_eq!(numbers(code), Vec::<&str>::new(), "both places are explained");
    assert_eq!(numbers(&code.replace("S-1:", "S-12:")), ["S-1"], "another number explains nothing");
}

#[test]
fn doubtful_places_are_passed_over() {
    let quiet = [
        ("a method of another object", "Пока Истина Цикл\n  Команда.Выполнить();\nКонецЦикла;"),
        ("portions", "Запрос = Новый Запрос();\nПока Истина Цикл\n  Порция = Запрос.Выполнить();\nКонецЦикла;"),
        ("a condition on the figure", "Текст = \"ВЫБРАТЬ Остатки.Товар КАК Товар ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК Остатки ГДЕ Остатки.КоличествоОстаток = &Сколько\";"),
        ("rows are counted", "Текст = \"ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Всего ИЗ Справочник.Товары КАК Товары\";"),
        ("a product", "Текст = \"ВЫБРАТЬ 2 * Товары.Цена КАК Цена ИЗ Справочник.Товары КАК Товары\";"),
        ("a period that the program gives", "Текст = \"ВЫБРАТЬ Замеры.Длительность / &Период КАК Доля ИЗ РегистрСведений.Замеры КАК Замеры\";"),
        ("a mark of EDT", "Запрос = Новый Запрос();\nПока Выборка.Следующий() Цикл\n  Запрос.Выполнить(); // @skip-check query-in-loop\nКонецЦикла;"),
        ("a label", "Элементы.Пароль.Подсказка = \"Не короче восьми букв\";"),
        ("no password", "Пароль = \"\";"),
        ("the name of a table", "Текст = \"ВЫБРАТЬ Ссылка ИЗ Справочник.\" + ИмяТаблицы;"),
        ("a module with an error", "Если Тогда"),
    ];
    for (what, code) in quiet { assert_eq!(numbers(code), Vec::<&str>::new(), "{what}") }
}

#[test]
fn our_own_configurations_keep_them() {
    for name in ["savdo", "biznes", "markaz"] {
        let root = Path::new("examples").join(name);
        if !root.exists() { continue }
        let (modules, findings) = standards::whole(&root);
        assert!(modules > 0 && findings.is_empty(), "{name}: {findings:?}");
    }
}

#[test]
fn places_are_counted_by_standards() {
    let counts = standards::count(find("Т = 1;\nПароль = \"секрет\";\nЦ = 2;"));
    assert_eq!((counts.get("K-1"), counts.get("X-1")), (Some(&2), Some(&1)), "{counts:?}");
}
