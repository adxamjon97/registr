//! `registr test`: tests that are written in the language of the configuration, `tests/bsl` and modules made here.
use andoza::bsl_text;
use registr::bsl_test::{run, Case, Order, Report, Verdict};
use registr::interp::Interp;
use registr::users::Login;
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bsl") }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); let p = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &p) } else { std::fs::copy(e.path(), p).unwrap(); } } }
/// A copy of `tests/bsl` in a folder that goes away, with other modules in the place of its tests.
struct Cfg(PathBuf);
impl Cfg {
    fn new(name: &str, modules: &[(&str, &str)]) -> Cfg {
        let c = Cfg(std::env::temp_dir().join(format!("registr-bsl-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&c.0);
        copy(&root(), &c.0.join("cfg"));
        let common = c.0.join("cfg/CommonModules");
        let xml = std::fs::read_to_string(common.join("ТестыСклада.xml")).unwrap();
        for m in ["ТестыСклада", "ТестыПроверок"] { std::fs::remove_dir_all(common.join(m)).unwrap(); std::fs::remove_file(common.join(format!("{m}.xml"))).unwrap(); }
        for (m, text) in modules {
            std::fs::create_dir_all(common.join(m).join("Ext")).unwrap();
            std::fs::write(common.join(m).join("Ext/Module.bsl"), text).unwrap();
            std::fs::write(common.join(format!("{m}.xml")), xml.replace("ТестыСклада", m)).unwrap();
        }
        c
    }
    fn root(&self) -> PathBuf { self.0.join("cfg") }
    fn at(&self, name: &str) -> String { self.0.join(name).to_str().unwrap().into() }
    fn run(&self, words: &[&str]) -> Report { run(&self.root(), &Order::by_words(words).unwrap(), Login::Env).unwrap() }
}
impl Drop for Cfg { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn test(name: &str, body: &str) -> String { format!("// @Тест\nПроцедура {name}() Экспорт\n{body}\nКонецПроцедуры\n") }
fn case<'a>(r: &'a Report, name: &str) -> &'a Case { r.cases.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no {name}: {}", r.text())) }
fn first(r: &Report, name: &str) -> String { case(r, name).text.lines().next().unwrap_or("").replace('\u{a0}', "") }
fn names(r: &Report) -> Vec<String> { r.cases.iter().map(|c| format!("{}.{}", c.module, c.name)).collect() }

#[test]
fn the_example_passes_in_the_order_of_its_texts() {
    let r = run(&root(), &Order::default(), Login::Env).unwrap();
    assert_eq!(r.failed(), 0, "{}", r.text());
    assert_eq!(names(&r), ["ТестыПроверок.КоллекцииСравниваютсяПоСодержимому", "ТестыПроверок.РазныеТипыНеРавны", "ТестыПроверок.EnglishNames", "ТестыПроверок.ПараметрСеансаЖиветОдинТест", "ТестыПроверок.ПараметрСеансаЖиветОдинТестДальше", "ТестыСклада.СписаниеУменьшаетОстаток", "ТестыСклада.НехваткаНеМеняетНичего", "ТестыСклада.ЗафиксированноеНеОстается", "ТестыСклада.КонстантаПрошлогоТестаПуста"]);
}
#[test]
fn a_failure_shows_both_values_and_the_line() {
    let text = [
        test("Числа", "Проверить.Равно(2 + 2, 5, \"Сумма\");"), test("Типы", "Проверить.Равно(\"1\", 1);"),
        test("Внутри", "Проверить.Равно(Новый Структура(\"А, Б\", 1, СтрРазделить(\"а,б\", \",\")), Новый Структура(\"А, Б\", 1, СтрРазделить(\"а,в\", \",\")));"),
        test("Длина", "Проверить.Равно(СтрРазделить(\"а,б,в\", \",\"), СтрРазделить(\"а,б\", \",\"));"),
        test("Правда", "Проверить.Истина(Ложь);"), test("НеБулево", "Проверить.Ложь(0);"), test("Пусто", "Проверить.Заполнено(Справочники.Товары.ПустаяСсылка());"),
        test("НетИсключения", "Проверить.Исключение(\"Склад.Всего\", , \"беда\");"), test("ДругоеИсключение", "П = Новый Массив; П.Добавить(0); П.Добавить(\"слово\"); Проверить.Исключение(\"Склад.Списать\", П, \"беда\");"),
        test("Ошибка", "Сообщить(\"до ошибки\");\nА = 1 / 0;"),
    ].concat();
    let c = Cfg::new("failure", &[("Плохие", &text)]);
    let r = c.run(&[]);
    assert_eq!(first(&r, "Числа"), "{ОбщийМодуль.Плохие(3)}: Сумма: ожидалось 5, получено 4");
    assert_eq!(first(&r, "Типы"), "{ОбщийМодуль.Плохие(7)}: Проверить.Равно: ожидалось 1 (Число), получено «1» (Строка)");
    assert_eq!(first(&r, "Внутри"), "{ОбщийМодуль.Плохие(11)}: Проверить.Равно: Б[1]: ожидалось «в», получено «б»");
    assert_eq!(first(&r, "Длина"), "{ОбщийМодуль.Плохие(15)}: Проверить.Равно: Количество(): ожидалось 2, получено 3");
    assert_eq!(first(&r, "Правда"), "{ОбщийМодуль.Плохие(19)}: Проверить.Истина: ожидалось Истина, получено Ложь");
    assert_eq!(first(&r, "НеБулево"), "{ОбщийМодуль.Плохие(23)}: Проверить.Ложь: ожидалось Ложь, получено 0 (Число)");
    assert!(first(&r, "Пусто").contains("ожидалось заполненное значение, получено пустая ссылка"), "{}", r.text());
    assert!(first(&r, "НетИсключения").ends_with("ожидалось исключение «беда», но его не было"));
    assert!(first(&r, "ДругоеИсключение").contains("ожидалось исключение «беда», получено «"));
    assert_eq!((case(&r, "Числа").verdict, case(&r, "Ошибка").verdict, r.failed()), (Verdict::Failed, Verdict::Broken, 10));
    assert_eq!((first(&r, "Ошибка").as_str(), &case(&r, "Ошибка").messages[..]), ("{ОбщийМодуль.Плохие(40)}: Деление на 0", &["до ошибки".to_string()][..]));
}
#[test]
fn a_wrong_test_is_told_and_not_left_out() {
    let c = Cfg::new("wrong", &[("Кривые", bsl_text!(
        r#"
        |// @Тест
        |Процедура Скрытый()
        |КонецПроцедуры
        |&Тест
        |Процедура СПараметром(А) Экспорт
        |КонецПроцедуры
        |// @Тест
        |Функция Ф() Экспорт
        |КонецФункции
        |
        "#
    )), ("Сломанные", "// @Тест\nПроцедура А( Экспорт")]);
    let r = c.run(&[]);
    assert_eq!((r.cases.len(), r.failed()), (4, 4));
    assert_eq!(first(&r, "Скрытый"), "{ОбщийМодуль.Кривые(2)}: выполнить нельзя: нет слова Экспорт");
    assert!(first(&r, "СПараметром").ends_with("у метода есть параметры") && first(&r, "Ф").ends_with("нужна процедура"));
    assert!(first(&r, "(модуль)").contains("Сломанные"));
}
/// Every way to leave something: a commit, a transaction left open, a job in another session, an object written past any transaction, a rollback too many.
#[test]
fn nothing_stays_whatever_a_test_does() {
    let clean = |n: &str| test(n, "Проверить.Равно(Склад.Всего(), 1); Проверить.Равно(Константы.Наценка.Получить(), 7); Проверить.Ложь(ТранзакцияАктивна());");
    let text = [
        test("Фиксирует", "НачатьТранзакцию(); Склад.НовыйТовар(\"А\"); Константы.Наценка.Установить(1); ЗафиксироватьТранзакцию(); Проверить.Равно(Склад.Всего(), 2);"), clean("Чисто1"),
        test("НеЗакрывает", "НачатьТранзакцию(); НачатьТранзакцию(); Склад.НовыйТовар(\"А\");"), clean("Чисто2"),
        test("Отменяет", "Склад.НовыйТовар(\"А\"); НачатьТранзакцию(); Склад.НовыйТовар(\"Б\"); ОтменитьТранзакцию(); Проверить.Равно(Склад.Всего(), 2);"), clean("Чисто3"),
        test("ОтменяетЛишнее", "Склад.НовыйТовар(\"А\"); ОтменитьТранзакцию();"), clean("Чисто4"),
        test("ФиксируетЛишнее", "Склад.НовыйТовар(\"А\"); ЗафиксироватьТранзакцию();"), clean("Чисто5"),
        test("ФиксируетПослеОтмены", "НачатьТранзакцию(); НачатьТранзакцию(); Склад.НовыйТовар(\"А\"); ОтменитьТранзакцию(); ЗафиксироватьТранзакцию();"), clean("Чисто6"),
        test("Задание", "П = Новый Массив; П.Добавить(\"А\"); ФоновыеЗадания.Выполнить(\"Склад.НовыйТовар\", П);"), clean("Чисто7"),
        test("ФиксируетИПадает", "НачатьТранзакцию(); Склад.НовыйТовар(\"А\"); ЗафиксироватьТранзакцию(); ВызватьИсключение \"беда\";"), clean("Чисто8"),
        test("ЖдетЗадание", "П = Новый Массив; П.Добавить(\"А\"); З = ФоновыеЗадания.Выполнить(\"Склад.НовыйТовар\", П).ОжидатьЗавершенияВыполнения(30); Проверить.Равно(З.ИнформацияОбОшибке.Описание, \"\");"), clean("Чисто9"),
        test("ЗаданиеЧитает", "З = ФоновыеЗадания.Выполнить(\"Склад.Всего\").ОжидатьЗавершенияВыполнения(30); Проверить.Равно(З.Состояние, СостояниеФоновогоЗадания.Завершено);"),
    ].concat();
    let c = Cfg::new("stays", &[("Т", &text)]);
    let base = c.at("b.db");
    {
        let i = Interp::open(&c.root(), &base).unwrap();
        i.call_export("Склад.НовыйТовар", vec![registr::value::Value::str("Свой")]).unwrap();
        let m = i.cfg.objects.iter().position(|o| o.name == "Наценка").unwrap();
        i.db.run(&format!("UPDATE \"{}\" SET \"Значение\" = 7", i.cfg.objects[m].table()), &[]).unwrap();
    }
    let was = std::fs::read(&base).unwrap();
    let r = c.run(&[&base, "--jobs", "1"]);
    let bad: Vec<_> = r.cases.iter().filter(|c| c.verdict != Verdict::Passed).map(|c| &*c.name).collect();
    assert_eq!(bad, ["НеЗакрывает", "ОтменяетЛишнее", "ФиксируетЛишнее", "ФиксируетПослеОтмены", "ФиксируетИПадает", "ЖдетЗадание"], "{}", r.text());
    assert_eq!(first(&r, "НеЗакрывает"), "Т.НеЗакрывает: транзакция осталась незавершённой");
    assert!(first(&r, "ФиксируетПослеОтмены").contains("уже происходили ошибки"));
    assert!(first(&r, "ЖдетЗадание").contains("транзакция теста еще открыта"), "{}", r.text());
    assert!(std::fs::read(&base).unwrap() == was, "the given base has changed");
}
#[test]
fn after_each_runs_after_a_failure_too() {
    let hooks = bsl_text!(
        r#"
        |// @ПередКаждым
        |Процедура До() Экспорт
        |Сообщить("до");
        |КонецПроцедуры
        |// @ПослеКаждого
        |Процедура После()
        |Сообщить("после");
        |КонецПроцедуры
        |
        "#
    );
    let c = Cfg::new("hooks", &[("Т", &(test("Падает", "Сообщить(\"тест\"); Проверить.Истина(Ложь);") + hooks)), ("У", bsl_text! {
        |&BeforeEach
        |Процедура До()
        |Проверить.Истина(Ложь);
        |КонецПроцедуры
        |&Тест
        |Процедура НеНачат() Экспорт
        |Сообщить("тест");
        |КонецПроцедуры
        |
    })]);
    let r = c.run(&[]);
    assert_eq!((case(&r, "Падает").messages.join(" "), case(&r, "Падает").verdict), ("до тест после".into(), Verdict::Failed));
    assert_eq!((case(&r, "НеНачат").messages.len(), case(&r, "НеНачат").verdict), (0, Verdict::Broken));
}
#[test]
fn names_of_the_configuration_win() {
    let own = bsl_text! {
        |Функция Равно(А, Б) Экспорт
        |Сообщить("свой модуль");
        |КонецФункции
        |
    };
    let c = Cfg::new("own", &[("Проверить", own), ("Т", &(test("Модуль", "Проверить.Равно(1, 2);") + &test("Переменная", "Проверить = Новый Структура(\"Равно\", 5); Assert = 3; Сообщить(Проверить.Равно + Assert);") + &test("Второе", "Assert.Equal(1, 1);")))]);
    let r = c.run(&[]);
    assert_eq!((r.failed(), &case(&r, "Модуль").messages[..], &case(&r, "Переменная").messages[..]), (0, &["свой модуль".to_string()][..], &["8".to_string()][..]), "{}", r.text());
}
#[test]
fn many_workers_give_the_same_list() {
    let modules: Vec<(String, String)> = (0..12).map(|n| (format!("М{n:02}"), (0..5).map(|k| test(&format!("Т{k}"), &format!("Проверить.Равно(Склад.Всего(), 0); Для Н = 1 По {} Цикл Склад.НовыйТовар(\"А\"); КонецЦикла; Проверить.Равно({k}, {});", (12 - n) * 3, if n == 5 && k == 2 { 9 } else { k }))).collect())).collect();
    let c = Cfg::new("many", &modules.iter().map(|m| (&*m.0, &*m.1)).collect::<Vec<_>>());
    let (one, four) = (c.run(&["--jobs", "1"]), c.run(&["--jobs", "4"]));
    println!("60 tests: {:?} by one, {:?} by four", one.time, four.time);
    assert_eq!((one.jobs, four.jobs, one.failed(), four.failed()), (1, 4, 1, 1), "{}", four.text());
    assert_eq!(names(&one), names(&four));
    assert_eq!(names(&four)[27], "М05.Т2");
}
#[test]
fn a_filter_and_a_file_for_junit() {
    let c = Cfg::new("junit", &[("Т", &(test("Один", "Проверить.Равно(\"<a & 'b'>\", \"\"\"]]>\" + Символ(1) + \"ё\", \"x < y\");\n") + &test("Два", "Сообщить(\"<да>\");") + &test("Три", ""))), ("У", &test("Четыре", ""))]);
    let file = c.at("out.xml");
    let r = c.run(&["--filter", "т.", "--junit", &file]);
    assert_eq!(names(&r), ["Т.Один", "Т.Два", "Т.Три"]);
    let xml = std::fs::read_to_string(&file).unwrap();
    let d = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!((d.root_element().attribute("tests"), d.root_element().attribute("failures"), d.root_element().attribute("errors")), (Some("3"), Some("1"), Some("0")));
    let f = d.descendants().find(|n| n.has_tag_name("failure")).unwrap();
    assert_eq!(f.attribute("message"), Some("{ОбщийМодуль.Т(3)}: x < y: ожидалось «\"]]>\u{fffd}ё», получено «<a & 'b'>»"));
    assert_eq!(d.descendants().find(|n| n.has_tag_name("system-out")).and_then(|n| n.text()), Some("<да>"));
    assert_eq!(names(&c.run(&["--filter", "ЧЕТ"])), ["У.Четыре"]);
}
#[test]
fn the_command_says_by_its_code_whether_all_is_well() {
    let c = Cfg::new("code", &[("Т", &(test("Хорошо", "") + &test("Плохо", "Проверить.Истина(Ложь);")))]);
    let temp = c.0.join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let go = |filter: &str| { let o = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).args(["test", c.root().to_str().unwrap(), "--filter", filter]).env("TMPDIR", &temp).output().unwrap(); (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()) };
    let (code, text) = go("");
    assert!(code == Some(1) && text.contains("НЕ ПРОШЕЛ  Плохо") && text.contains("тестов 2, прошло 1, не прошло 1, ошибок 0"), "{code:?} {text}");
    assert_eq!((go("Хорошо").0, go("НетТакого").0), (Some(0), Some(1)));
    // the bases it has made are gone
    #[cfg(unix)]
    assert_eq!(std::fs::read_dir(&temp).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("registr-test-")).count(), 0);
}
