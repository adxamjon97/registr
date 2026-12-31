//! Other programs, generated forms, the state of a long work, a break, the help: what a module does with the world around the base.
use andoza::bsl_text;
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::programs::State;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CODE: &str = bsl_text! {
    |
    |Функция Пуск(Текст) Экспорт
    |  Р = "";
    |  Выполнить(Текст);
    |  Возврат Р;
    |КонецФункции
    |Процедура После(Код, Папка) Экспорт
    |  Запись = Новый ЗаписьТекста(Папка + "/code.txt");
    |  Запись.Записать("" + ТипЗнч(Код) + Код);
    |  Запись.Закрыть();
    |КонецПроцедуры
    |
};
struct Base { dir: PathBuf, i: Interp }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
}
fn base(name: &str) -> Base {
    let dir = std::env::temp_dir().join(format!("registr-programs-{}-{name}", std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &dir);
    let head = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><CommonModule uuid="00000000-0000-4000-8000-000000000001"><Properties><Name>Код</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"#;
    std::fs::create_dir_all(dir.join("CommonModules/Код/Ext")).unwrap();
    std::fs::write(dir.join("CommonModules/Код.xml"), head).unwrap();
    std::fs::write(dir.join("CommonModules/Код/Ext/Module.bsl"), CODE).unwrap();
    std::fs::create_dir_all(dir.join("Catalogs/Товары/Ext/Help")).unwrap();
    std::fs::write(dir.join("Catalogs/Товары/Ext/Help/ru.html"), "<html><body><h1>Товары</h1><p>Что мы продаём</p></body></html>").unwrap();
    let i = Interp::open(&dir, dir.join("base.db").to_str().unwrap()).unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    Base { dir, i }
}
impl Base {
    fn run(&self, text: &str) -> Result<String, String> { self.i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| self.i.text(&v).unwrap()).map_err(|x| x.to_string()) }
    fn allow(&self, program: &str) { self.i.allow_by_words(&["program", program]).unwrap(); }
}

#[test]
#[cfg(unix)]
fn without_a_window_a_program_has_to_be_named() {
    let b = base("closed");
    let x = b.run("ЗапуститьПриложение(\"/usr/bin/true\")").unwrap_err();
    assert!(x.contains("program /usr/bin/true"), "{x}");
    assert!(b.run("КомандаСистемы(\"/usr/bin/true\")").is_err());
    assert!(b.run("НачатьЗапускПриложения(Новый ОписаниеОповещения, \"/usr/bin/true\")").is_ok());
    assert!(b.i.ended_all().is_err());
    b.allow("/usr/bin/true");
    b.run("ЗапуститьПриложение(\"/usr/bin/true\")").unwrap();
    assert!(b.run("ЗапуститьПриложение(\"/usr/bin/false\")").is_err());
}
#[test]
#[cfg(unix)]
fn a_program_is_waited_for_and_gives_its_code() {
    let b = base("code");
    b.allow("/bin/sh");
    assert_eq!(b.run("Код = Неопределено; ЗапуститьПриложение(\"/bin/sh -c \"\"exit 3\"\"\", , Истина, Код); Р = \"\" + Код").unwrap(), "3");
    assert_eq!(b.run("С = Новый Структура(\"Код\"); ЗапуститьПриложение(\"/bin/sh -c \"\"exit 4\"\"\", , Истина, С.Код); Р = \"\" + С.Код").unwrap(), "4");
    assert_eq!(b.run("Р = \"\" + КомандаСистемы(\"/bin/sh -c \"\"exit 5\"\"\")").unwrap(), "5");
    assert_eq!(b.run("Код = 7; ЗапуститьПриложение(\"/bin/sh -c \"\"exit 3\"\"\", , Ложь, Код); Р = \"\" + Код").unwrap(), "7");
}
#[test]
#[cfg(unix)]
fn words_go_to_the_program_as_they_are() {
    use std::os::unix::fs::PermissionsExt;
    let b = base("words");
    let tool = b.dir.join("tool");
    std::fs::write(&tool, "#!/bin/sh\npwd > out.txt\nfor x in \"$@\"; do echo \"[$x]\" >> out.txt; done\n").unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    b.allow(tool.to_str().unwrap());
    let there = b.dir.join("Catalogs");
    b.run(&format!("ЗапуститьПриложение(\"{} \"\"два слова\"\" $(id) a|b ; > x\", \"{}\", Истина)", tool.display(), there.display())).unwrap();
    let out = std::fs::read_to_string(there.join("out.txt")).unwrap();
    assert_eq!(out.lines().skip(1).collect::<Vec<_>>(), ["[два слова]", "[$(id)]", "[a|b]", "[;]", "[>]", "[x]"]);
    assert!(out.starts_with(&*there.canonicalize().unwrap().to_string_lossy()), "{out}");
}
#[test]
#[cfg(unix)]
fn in_a_window_a_handler_waits_and_the_rules_hold() {
    let b = base("window");
    b.i.in_window();
    let text = format!("НачатьЗапускПриложения(Новый ОписаниеОповещения(\"После\", Код, \"{}\"), \"/bin/sh -c \"\"sleep 0.2; exit 6\"\"\", , Истина)", b.dir.display());
    b.run(&text).unwrap();
    let file = b.dir.join("code.txt");
    assert!(b.i.app_idle(Instant::now()).is_empty() && !file.exists());
    let t = Instant::now();
    while !file.exists() { b.i.app_idle(Instant::now()); b.i.ended_all().unwrap(); assert!(t.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim_start_matches('\u{feff}'), "Число6");
    let x = b.run("УстановитьБезопасныйРежим(Истина); ЗапуститьПриложение(\"/usr/bin/true\")").unwrap_err();
    assert!(x.contains("безопасном режиме"), "{x}");
    assert!(b.run("ЗапуститьПриложение(\"/нет/такой\")").unwrap_err().contains("Не удалось запустить"));
}
#[test]
fn an_address_goes_to_the_browser() {
    let b = base("link");
    b.run("ЗапуститьПриложение(\"https://www.example.ru/a?b=c d\")").unwrap_err();
    b.run("ЗапуститьПриложение(\"https://www.example.ru/a?b=c\"); ЗапуститьПриложение(\"e1cib/list/Справочник.Товары\")").unwrap();
    let links: Vec<String> = b.i.asks.borrow_mut().drain(..).filter_map(|a| if let Ask::Link(t) = a { Some(t) } else { None }).collect();
    assert_eq!(links, ["https://www.example.ru/a?b=c", "e1cib/list/Справочник.Товары"]);
}

#[test]
fn an_object_without_a_form_gets_a_made_one() {
    let b = base("made");
    let text = "Ф = ПолучитьФорму(\"Справочник.Клиенты.ФормаОбъекта\"); Ф.Объект.Наименование = \"Новый клиент\"; Ф.Записать(); Ф.Открыть(); Р = Ф.ИмяФормы + \" \" + Ф.Объект.Ссылка.Наименование + \" \" + (Ф.Элементы.Найти(\"Наименование\") <> Неопределено)";
    assert_eq!(b.run(text).unwrap(), "Справочник.Клиенты.ФормаОбъекта Новый клиент Да");
    assert!(b.i.asks.borrow_mut().drain(..).any(|a| matches!(a, Ask::Open(f) if form(&f).open.get())));
    // the key opens what is there
    assert_eq!(b.run("К = Справочники.Клиенты.НайтиПоНаименованию(\"Новый клиент\"); Ф = Справочники.Клиенты.ПолучитьФорму(\"ФормаОбъекта\", Новый Структура(\"Ключ\", К)); Р = Ф.Объект.Наименование").unwrap(), "Новый клиент");
    assert_eq!(b.run("Ф = Справочники.Клиенты.НайтиПоНаименованию(\"Новый клиент\").ПолучитьОбъект().ПолучитьФорму(); Р = Ф.Объект.Наименование").unwrap(), "Новый клиент");
}
#[test]
fn a_made_list_reads_its_rows() {
    let b = base("list");
    b.run("Ф = Справочники.Клиенты.ПолучитьФорму(\"ФормаСписка\"); Ф.Открыть(); Р = Ф.ИмяФормы").unwrap();
    let f = b.i.opened.borrow().last().unwrap().clone();
    let t = form(&f).items.borrow().iter().position(|x| x.name == "Список").unwrap();
    let c = form(&f).items.borrow().iter().position(|x| x.name == "СписокНаименование").unwrap();
    assert!(b.i.count_rows(&f, t).unwrap() > 0);
    assert!(!b.i.show_text(&f, c, Some(0)).is_empty());
    // a form of the configuration is still that one
    assert_eq!(b.run("Р = Документы.Заказ.ПолучитьФорму(\"ФормаСписка\").ИмяФормы + Документы.Заказ.ПолучитьФорму(\"ФормаДокумента\").ИмяФормы").unwrap(), "Документ.Заказ.Форма.ФормаСпискаДокумент.Заказ.Форма.ФормаДокумента");
    assert!(b.run("Документы.Заказ.ПолучитьФорму(\"НетТакой\")").is_err());
}

#[test]
fn english_names_of_the_block_of_sessions() {
    let b = base("lock");
    assert_eq!(b.run("Б = Новый SessionsLock; Б.Use = Истина; Б.KeyCode = \"тайна\"; Б.Message = \"Скоро\"; Б.Parameter = \"п\"; Б.Begin = '20260102'; Б.End = '20260103'; Р = \"\" + Б.Установлена + Б.КодРазрешения + Б.Сообщение + Б.Параметр + (Б.Конец - Б.Начало) + Б.PermissionCode + Б.Setup").unwrap().replace('\u{a0}', ""), "ДатайнаСкороп86400тайнаДа");
}

#[test]
fn a_state_is_seen_for_a_while() {
    let b = base("state");
    b.run("Состояние(\"Загрузка\", 250, \"прайс\")").unwrap();
    let s = b.i.state_now().unwrap();
    assert_eq!((&*s.text, &*s.more, s.part), ("Загрузка", "прайс", Some(100)));
    b.run("Состояние()").unwrap();
    assert!(b.i.state_now().is_none() && State::LIFE > Duration::ZERO);
}
#[test]
fn a_break_is_not_caught_by_an_attempt() {
    let b = base("break");
    let text = "Попытка Для Н = 1 По 5 Цикл ОбработкаПрерыванияПользователя(); КонецЦикла; Исключение КонецПопытки; Р = \"дошли\"";
    assert_eq!(b.run(text).unwrap(), "дошли");
    b.i.break_by(|| false);
    assert_eq!(b.run(text).unwrap(), "дошли");
    std::thread::sleep(Duration::from_millis(60));
    b.i.break_by(|| true);
    assert!(b.run(text).unwrap_err().contains("Работа пользователя прервана"));
    b.i.break_by(|| false);
    // the next run catches its errors as before
    assert_eq!(b.run("Попытка А = 1 / 0; Исключение Р = \"поймано\"; КонецПопытки").unwrap(), "поймано");
}
#[test]
fn the_help_of_the_configuration_opens() {
    let b = base("help");
    b.run("ОткрытьСправку(\"Справочник.Товары\")").unwrap();
    let f = b.i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).unwrap();
    let doc = b.i.path_value(&f, "справка").unwrap();
    assert!(b.i.text(&b.i.call_method(&doc, "ПолучитьТекст", vec![]).unwrap()).unwrap().contains("Что мы продаём"));
    b.run("ОткрытьСправку(Метаданные.Справочники.Клиенты)").unwrap();
    assert!(matches!(b.i.asks.borrow().last(), Some(Ask::Warning { text, .. }) if text.contains("справки в конфигурации нет")));
}
