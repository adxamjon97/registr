//! Extensions of a configuration: modules woven together, objects of their own, the order, what cannot be applied, the dump in the cache, the command line and the methods for modules.
use andoza::bsl_text;
use registr::ext_code::{place, weave, Note, Part, Woven};
use registr::ext_xml::{Call, Glue};
use registr::interp::Interp;
use registr::users::Login;
use registr::value::Value;
use std::fs::{create_dir_all, read_to_string, write};
use std::path::{Path, PathBuf};

/// A base with a copy of the configuration of the tests, which has two common modules more, and a folder for extensions.
struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }

fn here(p: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(p) }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, t) = (e.path(), to.join(e.file_name()));
        if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); }
    }
}
fn put(p: PathBuf, text: &str) { create_dir_all(p.parent().unwrap()).unwrap(); write(p, text).unwrap() }

const MODULE: &str = bsl_text! {
    |
    |Процедура Шаг(Список, Знач Имя = "сам") Экспорт
    |  Список.Добавить(Имя);
    |КонецПроцедуры
    |Функция Сумма(А, Б = 2) Экспорт
    |  Возврат А + Б;
    |КонецФункции
    |Функция Скидка(Число) Экспорт
    |  // размер скидки
    |  Размер = 5;
    |  Возврат Число - Размер;
    |КонецФункции
    |Функция Пройти() Экспорт
    |  Список = Новый Массив;
    |  Шаг(Список);
    |  Возврат СтрСоединить(Список, ",");
    |КонецФункции
    |Процедура Упасть() Экспорт
    |  ВызватьИсключение "база";
    |КонецПроцедуры
    |
};
const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" version="2.18""#;
fn module(name: &str, uuid: &str, adopted: bool) -> String {
    let own = if adopted { "<ObjectBelonging>Adopted</ObjectBelonging>" } else { "" };
    format!("<MetaDataObject {NS}><CommonModule uuid=\"{uuid}\"><Properties>{own}<Name>{name}</Name><Global>false</Global><Server>true</Server></Properties></CommonModule></MetaDataObject>")
}
fn base() -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("ext_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tmp").join(&s);
    std::env::set_var("REGISTR_CACHE", Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/ext_cache_{}", std::process::id())));
    copy(&here("cfg"), &dir.join("cfg"));
    put(dir.join("cfg/CommonModules/Расчет.xml"), &module("Расчет", "5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c31", false));
    put(dir.join("cfg/CommonModules/Расчет/Ext/Module.bsl"), MODULE);
    put(dir.join("cfg/Configuration.xml"), &format!("<MetaDataObject {NS}><Configuration uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c32\"><Properties><Name>Проба</Name></Properties><ChildObjects>\n\t\t\t<CommonModule>Расчет</CommonModule>\n\t\t</ChildObjects></Configuration></MetaDataObject>"));
    #[allow(unused_mut)]
    let mut at = dir.join("base.db").to_string_lossy().into_owned();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        at = format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    Base { dir, at }
}
impl Base {
    fn cfg(&self) -> PathBuf { self.dir.join("cfg") }
    fn open(&self) -> Interp { Interp::open(&self.cfg(), &self.at).unwrap() }
    fn try_ext(&self, words: &[&str]) -> Result<String, String> { Interp::open_for_extensions(&self.cfg(), &self.at, Login::Env)?.extensions_by_words(words) }
    #[track_caller]
    fn ext(&self, words: &[&str]) -> String { self.try_ext(words).unwrap() }
    /// The extension of the folder `tests/ext_cfg`.
    fn sample(&self) -> PathBuf { let d = self.dir.join("sample"); copy(&here("ext_cfg"), &d); d }
    /// An extension that has only a module for `Расчет`.
    fn small(&self, name: &str, purpose: &str, code: &str) -> String {
        let d = self.dir.join(name);
        put(d.join("Configuration.xml"), &format!("<MetaDataObject {NS}><Configuration uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c33\"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>{name}</Name><ConfigurationExtensionPurpose>{purpose}</ConfigurationExtensionPurpose><Version>1.0</Version></Properties><ChildObjects><CommonModule>Расчет</CommonModule></ChildObjects></Configuration></MetaDataObject>"));
        put(d.join("CommonModules/Расчет.xml"), &module("Расчет", "5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c34", true));
        put(d.join("CommonModules/Расчет/Ext/Module.bsl"), code);
        d.to_string_lossy().into_owned()
    }
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).unwrap(), want, "{text}") }

fn part<'a>(who: &'a str, text: &'a str) -> Part<'a> { Part { who, text, glue: &[] } }
fn notes(w: &Woven) -> Vec<&str> { w.notes.iter().map(|n| &*n.text).collect() }
/// What a function of a woven module gives.
fn result(w: &Woven, call: &str) -> String {
    let b = base();
    write(b.cfg().join("CommonModules/Расчет/Ext/Module.bsl"), &w.text).unwrap();
    run(&b.open(), &format!("Р = {call}")).unwrap()
}

#[test]
fn hooks_nest_in_the_order_of_the_extensions() {
    let one = bsl_text! {
        |&Перед("Шаг")
        |Процедура Один_До(Список, Знач Имя)
        |  Список.Добавить("д1");
        |КонецПроцедуры
        |&После("Шаг")
        |Процедура Один_После(Список, Знач Имя)
        |  Список.Добавить("п1");
        |КонецПроцедуры
        |
    };
    let two = bsl_text! {
        |&Before("Шаг")
        |Procedure Два_До(Список, Val Имя)
        |  Список.Добавить("д2");
        |EndProcedure
        |&вместо("шаг")
        |Процедура Два_Вместо(Список, Знач Имя)
        |  Список.Добавить("в2");
        |  // ПродолжитьВызов(1)
        |  ПродолжитьВызов(Список, "ПродолжитьВызов(");
        |КонецПроцедуры
        |&After("Шаг")
        |Процедура Два_После(Список, Знач Имя)
        |  Список.Добавить("п2");
        |КонецПроцедуры
        |
    };
    let w = weave(MODULE, &[part("Е1", one), part("Е2", two)]);
    assert_eq!(notes(&w), [""; 0]);
    assert_eq!(result(&w, "Расчет.Пройти()"), "д2,в2,д1,ПродолжитьВызов(,п1,п2");
    let w = weave(MODULE, &[part("Е1", one), part("Е2", one)]);
    assert_eq!(notes(&w), [""; 0]);
    assert_eq!(result(&w, "Расчет.Пройти()"), "д1,д1,сам,п1,п1");
}
#[test]
fn the_text_of_the_configuration_keeps_its_lines() {
    let w = weave(MODULE, &[part("Е1", bsl_text!(
        r#"
        |&Вместо("Сумма")
        |Функция Е1_Сумма(А, Б)
        |  Возврат ПродолжитьВызов(А, Б) * 10;
        |КонецФункции
        "#
    ))]);
    let changed: Vec<_> = MODULE.lines().zip(w.text.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(changed, [("Функция Сумма(А, Б = 2) Экспорт", "Функция Сумма__1(А, Б = 2) Экспорт")]);
    assert_eq!(result(&w, "Расчет.Сумма(1)"), "30");
    let at = w.text.lines().position(|l| l.contains("* 10")).unwrap() as u32 + 1;
    assert_eq!(place(&w.text, at), Some(("Е1".into(), 3)));
    assert_eq!(place(&w.text, 5), None);
}
#[test]
fn before_and_after_are_not_for_functions() {
    let w = weave(MODULE, &[part("Е", bsl_text! {
        |&Перед("Сумма")
        |Процедура Е_До(А, Б)
        |КонецПроцедуры
        |&После("Нет")
        |Процедура Е_После()
        |КонецПроцедуры
        |&Вместо("Шаг")
        |Процедура Е_Шаг(Список)
        |КонецПроцедуры
    })]);
    assert_eq!(w.notes, [
        Note { who: "Е".into(), text: "&Перед(\"Сумма\"): только для процедур, а это функция".into() },
        Note { who: "Е".into(), text: "метод «Нет» не найден, &После метода «Е_После» не действует".into() },
        Note { who: "Е".into(), text: "&Вместо(\"Шаг\"): у метода «Е_Шаг» другое число параметров".into() },
    ]);
    assert_eq!(result(&w, "\"\" + Расчет.Сумма(1) + Расчет.Пройти()"), "3сам");
}
const CONTROL: &str = bsl_text! {
    |&ИзменениеИКонтроль("Скидка")
    |Функция Е_Скидка(Число) Экспорт
    |#Удаление
    |  Размер = 5;
    |#КонецУдаления
    |#Вставка
    |  Размер = 50;
    |#КонецВставки
    |  Возврат   Число -
    |    Размер; // то же
    |КонецФункции
    |
};
#[test]
fn a_controlled_change_is_applied_while_the_method_is_the_same() {
    let w = weave(MODULE, &[part("Е", CONTROL)]);
    assert_eq!(notes(&w), [""; 0]);
    assert_eq!(result(&w, "Расчет.Скидка(100)"), "50");
    let wrap = bsl_text! {
        |&Вместо("Скидка")
        |Функция Е_Вокруг(Число)
        |  Возврат -ПродолжитьВызов(Число);
        |КонецФункции
        |
    };
    let w = weave(MODULE, &[part("Е", &format!("{CONTROL}{wrap}")), part("Д", CONTROL)]);
    assert_eq!(notes(&w), ["Метод \"Скидка\" уже изменен другим расширением"]);
    assert_eq!(result(&w, "Расчет.Скидка(100)"), "-50");
}
#[test]
fn a_controlled_change_of_another_text_is_not_applied() {
    let w = weave(&MODULE.replace("Размер = 5", "Размер = 7"), &[part("Е", CONTROL)]);
    assert_eq!(notes(&w), ["Текст модуля для метода \"Скидка\" изменился"]);
    assert_eq!(result(&w, "Расчет.Скидка(100)"), "93");
}
#[test]
fn a_change_inside_a_text_of_a_query() {
    let base = bsl_text! {
        |Функция Т() Экспорт
        |  Возврат "ВЫБРАТЬ 1
        |  |ИЗ А";
        |КонецФункции
    };
    let ext = bsl_text!(
        r#"
        |&ChangeAndValidate("Т")
        |Функция Е_Т()
        |  Возврат "ВЫБРАТЬ 1
        |  #Удаление
        |  |ИЗ А";
        |  #КонецУдаления
        |  #Вставка
        |  |ИЗ Б";
        |  #КонецВставки
        |КонецФункции
        "#
    );
    let w = weave(base, &[part("Е", ext)]);
    assert_eq!(notes(&w), ["Текст модуля для метода \"Т\" изменился"], "the word Экспорт belongs to the text");
    let w = weave(base, &[part("Е", &ext.replace("Е_Т()", "Е_Т() Экспорт"))]);
    assert_eq!(notes(&w), [""; 0]);
    assert_eq!(result(&w, "СтрЗаменить(Расчет.Т(), Символы.ПС, \" \")"), "ВЫБРАТЬ 1 ИЗ Б");
}
#[test]
fn helpers_with_one_name_work_each_for_its_own() {
    let code = |n: &str| format!("Функция Помощь(Х)\n\tВозврат \"{n}\" + Х;\nКонецФункции\n&После(\"Шаг\")\nПроцедура {n}_Шаг(Список, Знач Имя)\n\tСписок.Добавить(Помощь(1));\nКонецПроцедуры\n");
    let (one, two) = (code("А"), code("Б"));
    let w = weave(MODULE, &[part("А", &one), part("Б", &two)]);
    assert_eq!(w.notes.len(), 1);
    assert_eq!(result(&w, "Расчет.Пройти()"), "сам,А1,Б1");
}
#[test]
fn variables_and_statements_of_all_modules_stay() {
    let base = bsl_text! {
        |Перем А;
        |Функция Дать() Экспорт
        |  Возврат "" + А;
        |КонецФункции
        |А = 1;
    };
    let ext = bsl_text! {
        |Перем Б;
        |&НаСервере
        |&Вместо("Дать")
        |Функция Е_Дать()
        |  Возврат ПродолжитьВызов() + Б;
        |КонецФункции
        |Б = А + 1
    };
    let w = weave(base, &[part("Е", ext), part("Д", &ext.replace("Е_", "Д_").replace("Перем Б;", "").replace("Б = А + 1", "А = 7"))]);
    assert_eq!(notes(&w), [""; 0]);
    let m = registr::parser::parse_module("М", &w.text, &Default::default()).unwrap();
    assert_eq!((m.body.len(), m.vars.len(), m.methods.len()), (3, 2, 4));
    assert!(registr::parser::parse_module("М", "А = 1;\nФункция Б() КонецФункции", &Default::default()).is_err());
}
#[test]
fn async_handlers_and_directives_are_kept() {
    let base = bsl_text! {
        |&НаКлиенте
        |Асинх Процедура Выбрать(Команда)
        |  Ждать Другое();
        |КонецПроцедуры
        |&НаСервереБезКонтекста
        |Процедура На()
        |КонецПроцедуры
        |Асинх Процедура Другое()
        |КонецПроцедуры
    };
    let ext = bsl_text! {
        |&НаКлиенте
        |&Перед("Выбрать")
        |Асинх Процедура Е_Выбрать(Команда)
        |КонецПроцедуры
        |&НаСервереБезКонтекста
        |&После("На")
        |Процедура Е_На()
        |КонецПроцедуры
    };
    let w = weave(base, &[part("Е", ext)]);
    assert!(w.text.contains(bsl_text! {
        |&НаКлиенте
        |Асинх Процедура Выбрать(Команда)
        |  Ждать Выбрать__2(Команда);
    }) && w.text.contains("\tЖдать Е_Выбрать(Команда);\n\tЖдать Выбрать__1(Команда);"), "{}", w.text);
    let m = registr::parser::parse_module("М", &w.text, &Default::default()).unwrap();
    assert!(m.method("выбрать").unwrap().later && m.method("на").unwrap().bare);
}
#[test]
fn handlers_of_a_form_are_called_together() {
    let base = bsl_text! {
        |&НаКлиенте
        |Процедура ПриОткрытии(Отказ)
        |КонецПроцедуры
        |
    };
    let ext = bsl_text! {
        |&НаКлиенте
        |Процедура Е_Открыть(Отказ)
        |КонецПроцедуры
        |
    };
    let glue = |call| [Glue { name: "Е_Вместе".into(), base: "ПриОткрытии".into(), ext: "Е_Открыть".into(), call }];
    let text = |call| weave(base, &[Part { who: "Е", text: ext, glue: &glue(call) }]).text;
    assert!(text(Call::Before).contains(bsl_text! {
        |//#расширение =2 Е
        |&НаКлиенте
        |Процедура Е_Вместе(Отказ)
        |  Е_Открыть(Отказ);
        |  ПриОткрытии(Отказ);
        |КонецПроцедуры
        |
    }));
    assert!(text(Call::After).contains("\tПриОткрытии(Отказ);\n\tЕ_Открыть(Отказ);\n"));
    assert!(!text(Call::Override).contains("\tПриОткрытии(Отказ);"));
    let w = weave(base, &[Part { who: "Е", text: "", glue: &glue(Call::After) }]);
    assert_eq!(notes(&w), ["в модуле формы нет обработчика «Е_Открыть»"]);
}
#[test]
fn a_module_that_does_not_read_hurts_nobody_else() {
    let w = weave(MODULE, &[part("Плохое", "Процедура А("), part("Е", CONTROL)]);
    assert_eq!((w.notes.len(), &*w.notes[0].who), (1, "Плохое"));
    assert_eq!(result(&w, "Расчет.Скидка(100)"), "50");
}

#[test]
fn an_extension_lives_in_the_base() {
    let b = base();
    let i = b.open();
    is(&i, "Р = Метаданные.Справочники.Количество()", "2");
    drop(i);
    assert_eq!(b.ext(&[]), "Расширений нет");
    assert_eq!(b.ext(&["add", &b.sample().to_string_lossy()]), "Доработки\t1.2\tДополнение\tвключено");

    let i = b.open();
    // objects of its own, with their modules; its hook for a document
    is(&i, "Э = Справочники.Д_Марки.СоздатьЭлемент(); Э.Наименование = \"Альфа\"; Э.Склад = Справочники.Склады.ПустаяСсылка(); Э.Записать(); Р = Э.Наименование + Д_Работа.Удвоить(4)", "Альфа!8");
    is(&i, "Р = Расчет.Сумма(1)", "300");
    is(&i, "Д = Документы.Приход.СоздатьДокумент(); Д.Дата = '20260101'; Попытка Д.Записать(); Исключение КонецПопытки; Р = Расчет.Пройти()", "сам,после");
    // where it went wrong: a line of the module of the extension
    let x = run(&i, "Расчет.Сумма(\"а\")").unwrap_err();
    assert!(x.contains("{Доработки ОбщийМодуль.Расчет(4)}"), "{x}");
    assert!(run(&i, "Расчет.Упасть()").unwrap_err().contains("{ОбщийМодуль.Расчет(19)}"));
    // what the configuration lacks is said, in the journal too
    is(&i, "Л = РасширенияКонфигурации.ПолучитьИнформациюОПроблемахПримененияВСеансе(); Р = \"\" + Л.Количество() + Л[0].Описание + Л[0].Расширение.Имя", "1Catalogs/Чужие: в конфигурации нет такого объекта, расширение к нему не примененоДоработки");
    is(&i, "Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, Новый Структура(\"Событие\", \"_$Session$_.ConfigExtensionApplyError\")); Р = \"\" + Т.Количество() + Т[0].Уровень", "1Предупреждение");
    assert!(i.cfg.root != i.cfg.origin && i.cfg.origin.ends_with("cfg"));
    assert!(b.ext(&["check"]).starts_with("Доработки\tCatalogs/Чужие"));
    drop(i);

    // turned off, it leaves its data; turned on, they are there again
    assert!(b.ext(&["off", "доработки"]).ends_with("выключено"));
    let i = b.open();
    is(&i, "Р = \"\" + Метаданные.Справочники.Количество() + Расчет.Сумма(1)", "23");
    assert_eq!(i.cfg.root, i.cfg.origin);
    drop(i);
    b.ext(&["on", "Доработки"]);
    is(&b.open(), "Р = Справочники.Д_Марки.НайтиПоНаименованию(\"Альфа\", Ложь).Пустая()", "Да");
    is(&b.open(), "З = Новый Запрос(\"ВЫБРАТЬ Наименование ИЗ Справочник.Д_Марки\"); Р = З.Выполнить().Выгрузить()[0].Наименование", "Альфа!");
    assert_eq!(b.ext(&["remove", "Доработки"]), "Расширений нет");
    assert!(b.try_ext(&["remove", "Доработки"]).is_err());
}
#[test]
fn purposes_come_first_and_places_then() {
    let b = base();
    let code = |n: &str| format!("&После(\"Шаг\")\nПроцедура {n}_Шаг(Список, Знач Имя)\n\tСписок.Добавить(\"{n}\");\nКонецПроцедуры\n");
    for (n, p) in [("Доп", "AddOn"), ("А1", "Customization"), ("А2", "Customization"), ("Ис", "Patch")] { b.ext(&["add", &b.small(n, p, &code(n))]); }
    is(&b.open(), "Р = Расчет.Пройти()", "сам,Ис,А1,А2,Доп");
    b.ext(&["up", "А2"]);
    is(&b.open(), "Р = Расчет.Пройти()", "сам,Ис,А2,А1,Доп");
    assert!(b.try_ext(&["down", "А1"]).is_err());
}
#[test]
fn the_dump_is_made_anew_only_when_something_changed() {
    let b = base();
    b.ext(&["add", &b.sample().to_string_lossy()]);
    let first = b.open().cfg.root.clone();
    assert_eq!(b.open().cfg.root, first);
    assert!(cfg!(windows) || first.join("Documents").is_symlink() && !first.join("CommonModules").is_symlink() && first.join("CommonModules/Код").is_symlink());
    // a program that opens the dump itself works with the configuration and not with the dump of a dump
    assert_eq!(Interp::open(&first, &b.at).unwrap().cfg.root, first);
    let f = b.cfg().join("CommonModules/Расчет/Ext/Module.bsl");
    write(&f, read_to_string(&f).unwrap().replace("А + Б", "А + Б + 100")).unwrap();
    let i = b.open();
    assert_ne!(i.cfg.root, first);
    is(&i, "Р = Расчет.Сумма(1)", "10300");
}
#[test]
fn a_linked_folder_is_read_at_each_start() {
    let b = base();
    let code = |n: u32| format!("&Вместо(\"Сумма\")\nФункция Л_Сумма(А, Б)\n\tВозврат {n};\nКонецФункции\n");
    let d = b.small("Л", "Customization", &code(1));
    b.ext(&["add", &d, "--link"]);
    is(&b.open(), "Р = Расчет.Сумма(1)", "1");
    write(Path::new(&d).join("CommonModules/Расчет/Ext/Module.bsl"), code(2)).unwrap();
    is(&b.open(), "Р = Расчет.Сумма(1)", "2");
    // a folder that is gone stops the start and says what to do
    std::fs::remove_dir_all(&d).unwrap();
    assert!(Interp::open(&b.cfg(), &b.at).err().unwrap().contains("registr ext"));
    b.ext(&["off", "Л"]);
    is(&b.open(), "Р = Расчет.Сумма(1)", "3");
}
#[test]
fn modules_manage_extensions() {
    let b = base();
    let d = b.small("М", "Patch", bsl_text! {
        |&Вместо("Сумма")
        |Функция М_Сумма(А, Б)
        |  Возврат 77;
        |КонецФункции
        |
    });
    b.ext(&["add", &d]);
    let i = b.open();
    is(&i, "Л = РасширенияКонфигурации.Получить(Новый Структура(\"Имя\", \"М\")); Х = Л[0]; Р = \"\" + Х.Имя + Х.Version + Х.Активно + Х.БезопасныйРежим + Х.Назначение + (Х.ХешСумма.Размер()) + Х.ИспользуетсяВРаспределеннойИнформационнойБазе", "М1.0ДаДаИсправление32Нет");
    is(&i, "Х = РасширенияКонфигурации.Получить()[0]; Х.Активно = Ложь; Д = Х.ПолучитьДанные(); Х.Записать(); Р = \"\" + РасширенияКонфигурации.Получить(, ИсточникРасширенийКонфигурации.СеансАктивные).Количество() + Расчет.Сумма(1)", "177");
    drop(i);
    let i = b.open();
    is(&i, "Р = Расчет.Сумма(1)", "3");
    is(&i, "Х = РасширенияКонфигурации.Получить()[0]; Д = Х.ПолучитьДанные(); Х.Удалить(); Н = РасширенияКонфигурации.Создать(); Р = \"\" + РасширенияКонфигурации.Получить().Количество() + Н.ПроверитьВозможностьПрименения(Д).Количество(); Н.Записать(Д); Р = Р + Н.Имя + РасширенияКонфигурации.Получить().Количество()", "00М1");
    assert!(run(&i, "РасширенияКонфигурации.Создать().Записать()").is_err());
    drop(i);
    is(&b.open(), "Р = Расчет.Сумма(1)", "77");
}
#[test]
fn a_control_sum_tells_the_same_files() {
    let b = base();
    let d = b.small("К", "AddOn", bsl_text! {
        |&Вместо("Сумма")
        |Функция К_Сумма(А, Б)
        |  Возврат 5;
        |КонецФункции
        |
    });
    let bare = registr::ext::checksum(&b.cfg()).unwrap();
    b.ext(&["add", &d]);
    let i = b.open();
    // an extension that works changes nothing in the sum of the configuration
    is(&i, "Р = ПолучитьКонтрольнуюСуммуКонфигурации()", &bare);
    let own = registr::ext::checksum(Path::new(&d)).unwrap();
    is(&i, "Р = ПолучитьКонтрольнуюСуммуРасширенияКонфигурации(\"К\")", &own);
    is(&i, "Р = ПолучитьКонтрольнуюСуммуРасширенияКонфигурации(РасширенияКонфигурации.Получить()[0])", &own);
    assert!(run(&i, "ПолучитьКонтрольнуюСуммуРасширенияКонфигурации(\"Нет\")").unwrap_err().contains("нет в этой базе"));

    // the time of a dump is not a change, a letter in a module is
    write(b.cfg().join("ConfigDumpInfo.xml"), "<a/>").unwrap();
    assert_eq!(registr::ext::checksum(&b.cfg()).unwrap(), bare);
    write(b.cfg().join("Лишний.bsl"), "А").unwrap();
    assert_ne!(registr::ext::checksum(&b.cfg()).unwrap(), bare);
}
/// A file .cfe goes through the converter; here it is a program that gives a folder.
#[cfg(unix)]
#[test]
fn a_file_is_converted() {
    use std::os::unix::fs::PermissionsExt;
    let b = base();
    let d = b.small("Ф", "AddOn", bsl_text! {
        |&Вместо("Сумма")
        |Функция Ф_Сумма(А, Б)
        |  Возврат 5;
        |КонецФункции
        |
    });
    let conv = b.dir.join("edtconv");
    write(&conv, format!("#!/bin/sh\n[ \"$1\" = cfe2xml ] || exit 1\nmkdir -p \"$3\" && cp -r '{d}/.' \"$3/\"\n")).unwrap();
    std::fs::set_permissions(&conv, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("REGISTR_EDTCONV", &conv);
    let f = b.dir.join("файл.cfe");
    write(&f, format!("не настоящий {}", b.dir.display())).unwrap();
    b.ext(&["add", &f.to_string_lossy()]);
    is(&b.open(), "Р = Расчет.Сумма(1)", "5");
    assert!(b.try_ext(&["add", &b.cfg().to_string_lossy()]).unwrap_err().contains("не расширение"));
}
/// `REGISTR_EXTENSIONS`: a folder with dumps of real extensions; their modules are woven over nothing and packed.
#[test]
fn real_ones_do_not_break_it() {
    let Some(all) = std::env::var_os("REGISTR_EXTENSIONS") else { return };
    fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else { out.push(p) } } }
    let mut files = vec![];
    walk(Path::new(&all), &mut files);
    let bsl: Vec<_> = files.iter().filter(|p| p.extension().is_some_and(|e| e == "bsl")).collect();
    let (mut notes, mut faults) = (0, 0);
    for p in &bsl {
        let t = read_to_string(p).unwrap();
        let w = weave("", &[part("Р", &t)]);
        notes += w.notes.len();
        faults += w.notes.iter().filter(|n| n.text.contains("не читается") || n.text.contains("не применено")).count();
        // over itself: every method has a namesake
        let w = weave(&t, &[part("Р", &t)]);
        assert!(registr::parser::parse_module("", &w.text, &Default::default()).is_ok());
    }
    let (b, mut added) = (base(), 0);
    for p in files.iter().filter(|p| p.ends_with("Configuration.xml")) { added += b.try_ext(&["add", &p.parent().unwrap().to_string_lossy()]).is_ok() as usize }
    println!("{} modules, {notes} notes, {faults} do not read, {added} extensions, check: {} lines", bsl.len(), b.ext(&["check"]).lines().count());
}
