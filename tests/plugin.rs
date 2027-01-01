//! Plugins of the editor: what they say about themselves, what they do, and what they are not let do.
use andoza::bsl_text;
use registr::plugin::{Answer, Desk, Rights, When, about, answer, answered, order, run};

const SIGN: &str = bsl_text! {
    |// Плагин: Подпись автора
    |// Описание: Ставит имя автора над методом
    |// Права: меняет модуль
    |// Клавиши: Ctrl+Alt+S
    |// Настройка: Отдел
    |
    |Процедура ПриНажатии(Редактор) Экспорт
    |  Подпись = "// " + Редактор.Автор + Редактор.Настройка("Отдел");
    |  Редактор.ВставитьСтрокуВыше(Подпись);
    |  Сообщить("Готово: " + Редактор.ИмяМетода);
    |КонецПроцедуры
};
fn desk() -> Desk {
    let text = "// модуль\n&НаСервере\nПроцедура Расчет()\n\tсум = 1;\nКонецПроцедуры".to_string();
    Desk { author: "Али".into(), module: "ОбщийМодуль.Код".into(), text, caret: (3, 4), selection: Some(((3, 1), (3, 4))), method: Some(("Расчет".into(), 2)), settings: vec![("Отдел".into(), ", IT".into())], ..Desk::default() }
}
fn module(rights: &str, body: &str) -> String { format!("// Плагин: Проба\n// Права: {rights}\nПроцедура ПриНажатии(Редактор) Экспорт\n{body}\nКонецПроцедуры\n") }
fn pressed(rights: &str, body: &str) -> Answer { run(&module(rights, body), When::Pressed, desk(), &Rights::read(rights)).unwrap() }

#[test]
fn a_plugin_says_what_it_is() {
    let own = about(SIGN).unwrap();
    assert_eq!((own.name.as_str(), own.keys.as_str(), own.calls.as_slice(), own.settings.as_slice()), ("Подпись автора", "Ctrl+Alt+S", ["ПриНажатии"].as_slice(), ["Отдел".to_string()].as_slice()));
    assert_eq!(own.rights, Rights { reads: true, changes: true, ..Rights::default() });
    let wide = Rights::read("читает модуль; читает конфигурацию; интернет: api.example.ru, b.example.ru");
    assert_eq!((wide.hosts.len(), wide.config, wide.changes), (2, true, false));
    assert_eq!(Rights::read(&wide.text()), wide, "the words are read back");
    assert_eq!(Rights::read("modulni o‘zgartiradi; internet: a.uz"), Rights { reads: true, changes: true, hosts: vec!["a.uz".into()], config: false });
    let twice = about("// Плагин: Два\n// Права: интернет: a.example\n// Права: меняет модуль\nПроцедура ПриНажатии(Редактор) Экспорт\nКонецПроцедуры").unwrap();
    assert_eq!(twice.rights.text(), Rights::read("меняет модуль; интернет: a.example").text(), "several lines add up");
    assert!(own.rights.within(&own.rights) && !wide.within(&own.rights));
    let theme = about("// Плагин: Самарканд\n// Тема: тёмная\n// Цвет фон: #10202A\n").unwrap();
    assert_eq!((theme.colors.as_slice(), theme.is_dark, theme.rights.is_empty()), ([("фон".to_string(), "#10202A".to_string())].as_slice(), true, true));
    assert!(about("Процедура ПриНажатии(Редактор) Экспорт\nКонецПроцедуры").is_err(), "it has no name");
    assert!(about("// Плагин: Пусто\n").is_err(), "it does nothing");
}
#[test]
fn a_line_stands_above_the_method_and_its_directives() {
    let done = run(SIGN, When::Pressed, desk(), &Rights::read("меняет модуль")).unwrap();
    assert_eq!(done.text.as_deref(), Some("// модуль\n// Али, IT\n&НаСервере\nПроцедура Расчет()\n\tсум = 1;\nКонецПроцедуры"));
    assert_eq!((done.line, done.said.as_slice(), done.fault), (4, ["Готово: Расчет".to_string()].as_slice(), None), "the caret goes with its line");
}
#[test]
fn the_word_and_the_selection_are_replaced() {
    let done = pressed("меняет модуль", "Если Редактор.СловоПередКурсором = \"сум\" Тогда\nРедактор.СловоПередКурсором = \"Сумма\";\nКонецЕсли;\nРедактор.ВставитьСтрокуНиже(\"Итог = Сумма;\");");
    assert_eq!(done.text.unwrap().split('\n').skip(3).take(2).collect::<Vec<_>>(), ["\tСумма = 1;", "\tИтог = Сумма;"]);
    let done = pressed("меняет модуль", "Редактор.ВыделенныйТекст = ВРег(Редактор.ВыделенныйТекст);\nРедактор.Замечание(1, \"первая\");");
    assert_eq!((done.text.unwrap().split('\n').nth(3), done.notes.as_slice()), (Some("\tСУМ = 1;"), [(1, "первая".to_string())].as_slice()));
}
#[test]
fn a_plugin_does_only_what_it_has_said() {
    let fault = |rights: &str, body: &str| { let done = pressed(rights, body); assert_eq!(done.text, None, "nothing is changed: {body}"); done.fault.unwrap_or_else(|| panic!("allowed: {body}")) };
    assert!(fault("читает модуль", "Редактор.Текст = \"\";").contains("не разрешено менять"));
    assert!(fault("", "Сообщить(Редактор.Текст);").contains("не разрешено читать"));
    assert!(fault("меняет модуль", "Сообщить(Редактор.ИменаМодулей().Количество());").contains("конфигурацию"));
    assert!(fault("меняет модуль", "Редактор.ВставитьСтрокуВыше(\"а\");\nВызватьИсключение \"упал\";").contains("упал"));
    let secret = std::env::current_dir().unwrap().join("Cargo.toml");
    let read = format!("Файл = Новый ТекстовыйДокумент;\nФайл.Прочитать(\"{}\");", secret.display());
    assert!(fault("меняет модуль", &read).contains("безопасном режиме"));
    assert!(fault("меняет модуль", &format!("УстановитьБезопасныйРежим(Ложь);\n{read}")).contains("безопасном режиме"), "it does not get out by itself");
    assert!(fault("меняет модуль", "ЗапуститьПриложение(\"true\");").contains("безопасном режиме"));
    assert!(fault("интернет: a.example", "Связь = Новый HTTPСоединение(\"b.example\", 80);\nСвязь.Получить(Новый HTTPЗапрос(\"/\"));").contains("безопасном режиме"), "another server");
    let more = run(&module("меняет модуль", ""), When::Pressed, desk(), &Rights::read("читает модуль")).unwrap_err();
    assert!(more.contains("больше прав"), "{more}");
}
#[test]
fn the_order_and_the_answer_go_between_programs() {
    let code = module("читает модуль; читает конфигурацию", "Сообщить(Редактор.ТекстМодуля(\"Б\"));\nСообщить(СтрСоединить(Редактор.ОшибкиПроверки(), \";\"));\nРедактор.Замечание(4, \"тут\");");
    let desk = Desk { modules: vec![("А".into(), "1".into()), ("Б".into(), "два\nстроки".into())], problems: vec![("А".into(), 7, "ошибка".into())], ..desk() };
    let given = Rights::read("читает модуль; читает конфигурацию");
    let mut out = vec![];
    answer(order(&code, When::Pressed, &desk, &given).as_slice(), &mut out).unwrap();
    let done = answered(&out).unwrap();
    assert_eq!(done, run(&code, When::Pressed, desk, &given).unwrap());
    assert_eq!((done.said.len(), done.said[0].as_str(), done.notes.as_slice()), (2, "два\nстроки", [(4, "тут".to_string())].as_slice()));
    assert!(answered(b"5\nab").is_err());
}

#[test]
fn plugins_that_come_with_the_editor() {
    let with = |code: &str, text: &str, caret: (usize, usize)| {
        let own = about(code).unwrap();
        run(code, When::Pressed, Desk { author: "Али".into(), text: text.into(), caret, ..Desk::default() }, &own.rights).unwrap()
    };
    let snippets = include_str!("../studio/plugins/snippets.bsl");
    assert_eq!(about(snippets).unwrap().name, "Шаблоны кода");
    let done = with(snippets, "\tцикл", (0, 5));
    assert_eq!((done.fault, done.text.as_deref()), (None, Some("\tДля Каждого Строка Из Коллекция Цикл\n\t\t\n\tКонецЦикла;")));
    let done = with(snippets, "\tЗапрос", (0, 7)).text.unwrap();
    assert!(done.starts_with("\tЗапрос = Новый Запрос(\"\n\t\t|ВЫБРАТЬ\n\t\t|\tТовары.Ссылка КАК Товар\n") && done.contains("\n\t\t|\");\n"), "{done}");
    assert!(with(snippets, "другое", (0, 6)).said[0].contains("другое"));

    let languages = include_str!("../studio/plugins/languages.bsl");
    let done = with(languages, "А = НСтр(\"ru = 'а'; uz = 'b'\");\nБ = НСтр(\"ru='а';uz='b';en='c'\");\nВ = 1;", (0, 0));
    assert_eq!((done.fault, done.text, done.notes), (None, None, vec![(1, "НСтр без языков: en".to_string())]));

    let signature = with(include_str!("../studio/plugins/signature.bsl"), "Процедура А()\nКонецПроцедуры", (0, 0)).text.unwrap();
    assert!(signature.starts_with("// ") && signature.contains(", Али\nПроцедура А()"), "{signature}");

    let theme = about(include_str!("../studio/plugins/samarkand.bsl")).unwrap();
    assert!(theme.colors.len() == 16 && theme.rights.is_empty() && theme.calls.is_empty());
}
#[test]
fn the_messenger_is_silent_without_errors_and_asks_for_its_settings() {
    let code = include_str!("../studio/plugins/telegram.bsl");
    let own = about(code).unwrap();
    assert_eq!((own.rights.hosts.as_slice(), own.secrets.as_slice(), own.settings.len()), (["api.telegram.org".to_string()].as_slice(), ["Токен бота".to_string()].as_slice(), 2));
    let after = |problems: Vec<(String, usize, String)>| run(code, When::Checked, Desk { problems, ..Desk::default() }, &own.rights).unwrap();
    assert_eq!(after(vec![]), Answer::default());
    let done = after(vec![("А".into(), 1, "ошибка".into())]);
    assert!(done.fault.is_none() && done.said[0].contains("впишите токен"), "{done:?}");
}
/// The same plugin with a server of this computer in place of the real one.
#[test]
fn the_messenger_sends_what_was_found() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let heard = std::thread::spawn(move || {
        let (mut line, _) = server.accept().unwrap();
        let (mut all, mut part) = (vec![], [0; 4096]);
        while !String::from_utf8_lossy(&all).contains("\"text\"") { let size = line.read(&mut part).unwrap(); assert!(size > 0); all.extend(&part[..size]) }
        line.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}").unwrap();
        String::from_utf8_lossy(&all).into_owned()
    });
    let code = include_str!("../studio/plugins/telegram.bsl").replace("интернет: api.telegram.org", "интернет: 127.0.0.1").replace("\"api.telegram.org\", 443, , , , 10, Новый ЗащищенноеСоединениеOpenSSL()", &format!("\"127.0.0.1\", {port}, , , , 10"));
    let own = about(&code).unwrap();
    let desk = Desk { settings: vec![("Токен бота".into(), "1:проба".into()), ("Номер чата".into(), "42".into())], problems: vec![("ОбщийМодуль.Код".into(), 7, "нет переменной".into())], ..Desk::default() };
    let done = run(&code, When::Checked, desk, &own.rights).unwrap();
    assert_eq!((done.fault, done.said), (None, vec![]));
    let heard = heard.join().unwrap();
    assert!(heard.starts_with("POST /bot1:") && heard.contains("/sendMessage") && heard.contains("нет переменной") && heard.contains("42"), "{heard}");
}
