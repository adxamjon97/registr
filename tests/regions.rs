//! Methods laid into the regions of the standards, and events of modules.
use andoza::bsl_text;
use registr::form_draft::put_method;
use registr::meta::Kind;
use registr::module_events::Module;
use registr::regions::{Refusal, lay, structure};

fn laid(code: &str, module: Module) -> Result<Option<String>, Refusal> { lay(code, |method, is_export| module.region(method, is_export).into()) }

#[test]
fn methods_go_into_regions_of_the_standards() {
    let code = bsl_text! {
        |Перем Кэш;
        |
        |// Скидка покупателя.
        |Функция Скидка(Покупатель, Знак = ")") Экспорт
        |  Возврат 0;
        |КонецФункции
        |
        |Процедура ПередЗаписью(Отказ, РежимЗаписи, РежимПроведения)
        |  Пересчитать();
        |КонецПроцедуры
        |
        |Процедура Пересчитать()
        |  Сумма = 0;
        |КонецПроцедуры
        |
        |Кэш = Новый Соответствие();
    };
    let expected = bsl_text! {
        |Перем Кэш;
        |
        |#Область ПрограммныйИнтерфейс
        |
        |// Скидка покупателя.
        |Функция Скидка(Покупатель, Знак = ")") Экспорт
        |  Возврат 0;
        |КонецФункции
        |
        |#КонецОбласти
        |
        |#Область ОбработчикиСобытий
        |
        |Процедура ПередЗаписью(Отказ, РежимЗаписи, РежимПроведения)
        |  Пересчитать();
        |КонецПроцедуры
        |
        |#КонецОбласти
        |
        |#Область СлужебныеПроцедурыИФункции
        |
        |Процедура Пересчитать()
        |  Сумма = 0;
        |КонецПроцедуры
        |
        |#КонецОбласти
        |
        |Кэш = Новый Соответствие();
    };
    let once = laid(&code, Module::Object(Kind::Document)).unwrap().unwrap();
    assert_eq!(once.trim_end(), expected.trim_end(), "regions stand in the order of the standards, nothing is lost");
    assert_eq!(laid(&once, Module::Object(Kind::Document)), Ok(None), "the second time changes nothing");
}

#[test]
fn a_method_outside_goes_into_the_region_that_is_there() {
    let code = bsl_text! {
        |#Если Сервер Тогда
        |
        |#Область СлужебныеПроцедурыИФункции
        |
        |Процедура Первая()
        |КонецПроцедуры
        |
        |#КонецОбласти
        |
        |Процедура Вторая()
        |КонецПроцедуры
        |
        |#КонецЕсли
    };
    let text = laid(&code, Module::Common).unwrap().unwrap();
    assert_eq!(text.matches("#Область").count(), 1, "{text}");
    assert!(text.find("Вторая").unwrap() < text.find("#КонецОбласти").unwrap(), "{text}");
    assert!(text.starts_with("#Если Сервер Тогда") && text.trim_end().ends_with("#КонецЕсли"), "{text}");
}

#[test]
fn what_cannot_be_cut_is_left() {
    let condition = bsl_text! {
        |Процедура Первая()
        |КонецПроцедуры
        |#Если Клиент Тогда
        |Процедура Вторая()
        |КонецПроцедуры
        |#КонецЕсли
    };
    assert_eq!(laid(&condition, Module::Common), Err(Refusal::Condition), "a method of the client stays in its condition");
    assert_eq!(laid("Процедура Первая()\n  А = 1;\n", Module::Common), Err(Refusal::Unfinished), "a method without an end");
    assert_eq!(laid("А = 1;\n", Module::Common), Ok(None), "no methods, no regions");
}

#[test]
fn a_new_handler_gets_its_region() {
    let code = "#Область СлужебныеПроцедурыИФункции\n\n#КонецОбласти\n";
    let event = &Module::Object(Kind::Document).events()[0];
    let put = put_method(code, event.ru, event.at, event.params, "ОбработчикиСобытий");
    assert!(put.code.starts_with("#Область ОбработчикиСобытий\n\nПроцедура ОбработкаПроведения(Отказ, РежимПроведения)\n  \nКонецПроцедуры\n\n#КонецОбласти\n\n#Область Служебные"), "{}", put.code);
    assert_eq!(put.code.lines().nth(put.line - 1), Some("  "), "the caret goes into its body");
}

#[test]
fn the_structure_of_a_module_has_levels() {
    let code = bsl_text! {
        |#Область Продажи
        |#Область Итоги
        |Функция Сумма() Экспорт
        |  Возврат 1;
        |КонецФункции
        |#КонецОбласти
        |Процедура Записать()
        |КонецПроцедуры
        |#КонецОбласти
        |Процедура Лишняя()
        |КонецПроцедуры
    };
    let seen: Vec<_> = structure(&code).into_iter().map(|spot| (spot.depth, spot.name, spot.line, spot.end, spot.is_region, spot.is_export)).collect();
    let row = |depth, name: &str, line, end, is_region, is_export| (depth, name.to_string(), line, end, is_region, is_export);
    let expected = vec![row(0, "Продажи", 1, 9, true, false), row(1, "Итоги", 2, 6, true, false), row(2, "Сумма", 3, 5, false, true), row(1, "Записать", 7, 8, false, false), row(0, "Лишняя", 10, 11, false, false)];
    assert_eq!(seen, expected, "regions stand one in another, a method inside its region");
}

#[test]
fn an_unfinished_module_has_a_structure() {
    let names: Vec<_> = structure("#Область Одна\nПроцедура Первая(\n\nПроцедура Вторая()\nКонецПроцедуры\n").into_iter().map(|spot| spot.name).collect();
    assert_eq!(names.first().map(String::as_str), Some("Одна"), "the region has no end yet");
    assert_eq!(names.last().map(String::as_str), Some("Вторая"), "what comes after an unfinished heading is seen");
}
