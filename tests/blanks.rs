//! Empty lines inside a method: after a query, after its parameters, with the step of the lines around.
use andoza::text;
use registr::style::module;

#[test]
fn a_query_and_its_parameters_are_parted() {
    let code = text! {
        |Функция ЦенаТовара(Товар, Период)
        |  Запрос = Новый Запрос("
        |    |ВЫБРАТЬ
        |    |  Цены.Цена КАК Цена
        |    |ИЗ
        |    |  РегистрСведений.Цены.СрезПоследних(&Период, Товар = &Товар) КАК Цены
        |    |");
        |  Запрос.УстановитьПараметр("Период", Период);
        |  Запрос.УстановитьПараметр("Товар",
        |    Товар);
        |  Выборка = Запрос.Выполнить().Выбрать();
        |
        |  Возврат Выборка;
        |КонецФункции
    };
    let laid = module(&code);
    let lines: Vec<&str> = laid.lines().collect();
    let after = |start: &str| { let index = lines.iter().position(|line| line.trim_start().starts_with(start)).unwrap(); lines[index + 1] };
    assert_eq!(after("|\");"), "  ", "an empty line with the step of its neighbours:\n{laid}");
    assert_eq!(after("Товар);"), "  ", "after the last parameter:\n{laid}");
    assert_eq!(after("Запрос.УстановитьПараметр(\"Период\""), "  Запрос.УстановитьПараметр(\"Товар\",", "parameters stand together:\n{laid}");
    assert_eq!(module(&laid), laid, "the second time changes nothing");
}

#[test]
fn an_empty_line_takes_the_smaller_step() {
    let code = "Процедура Записать()\n  Если Готово Тогда\n    Первое();\n\n    Второе();\n  КонецЕсли;\n      \n  Третье();\nКонецПроцедуры\n  \nПроцедура Вторая()\n  Четвёртое();\nКонецПроцедуры\n";
    let laid = module(code);
    assert!(laid.contains("Первое();\n    \n    Второе();"), "four spaces between lines of four: {laid:?}");
    assert!(laid.contains("КонецЕсли;\n  \n  Третье();"), "two between lines of two: {laid:?}");
    assert!(laid.contains("КонецПроцедуры\n\nПроцедура Вторая"), "none between methods: {laid:?}");
}

#[test]
fn nothing_stands_before_the_end_of_a_block() {
    let code = text! {
        |Процедура Проверить()
        |  Если Готово Тогда
        |    Запрос = Новый Запрос("
        |      |ВЫБРАТЬ
        |      |  Товары.Код КАК Код
        |      |ИЗ
        |      |  Справочник.Товары КАК Товары
        |      |");
        |  Иначе
        |    Запрос.УстановитьПараметр("Код", 1);
        |  КонецЕсли;
        |  Текст = "Первая
        |    |вторая";
        |  Сообщить(Текст);
        |КонецПроцедуры
    };
    let laid = module(&code);
    assert!(laid.contains("|\");\n  Иначе") && laid.contains("1);\n  КонецЕсли;"), "nothing before the end of a block:\n{laid}");
    assert!(laid.contains("|вторая\";\n  Сообщить"), "a text that is no query:\n{laid}");
}
