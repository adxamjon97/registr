//! Users, roles and restrictions of rows. `Наша` is the only organization that `Менеджер` may see; all else is an attempt to see more.
use registr::interp::Interp;
use registr::ui;
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};

const DENIED: &str = "Нарушение прав доступа!";
fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights") }
/// A base of its own for a test: a file, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
struct Base(String, bool);
impl Drop for Base { fn drop(&mut self) { if self.1 { for e in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{}{e}", self.0)); } } } }
fn empty() -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("rights_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base(format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }), false);
    }
    Base(std::env::temp_dir().join(format!("registr-{s}.db")).to_string_lossy().into(), true)
}
fn base() -> Base {
    let b = empty();
    Interp::open(&root(), &b.0).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    b
}
fn enter(b: &Base, name: &str, password: &str) -> Result<Interp, String> { Interp::open_as(&root(), &b.0, Login::Name { name: name.into(), password: password.into() }) }
fn as_(b: &Base, name: &str) -> Interp { enter(b, name, if name == "Администратор" { "Пароль1" } else { "" }).unwrap() }
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
/// The column `Р` of a query.
fn q(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.ПоЗапросу", vec![Value::str(text)]).map(|v| v.text().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn denied(r: Result<String, String>) { match r { Err(x) if x.contains(DENIED) => {} r => panic!("{r:?}") } }

#[test]
fn a_base_without_users_is_open() {
    let b = empty();
    let i = Interp::open(&root(), &b.0).unwrap();
    assert_eq!(run(&i, "Р = \"[\" + ИмяПользователя() + ПолноеИмяПользователя() + \"] \" + РольДоступна(\"Менеджер\") + ПравоДоступа(\"Чтение\", Метаданные.Справочники.Товары) + ПривилегированныйРежим() + ПользователиИнформационнойБазы.ПолучитьПользователей().Количество()").unwrap(), "[] ДаДаНет0");
    // and the first user must be one who can make others
    assert!(run(&i, "П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"А\"; П.Роли.Добавить(\"Менеджер\"); П.Записать()").unwrap_err().contains("Администрирование"));
    assert_eq!(run(&i, "Р = ПользователиИнформационнойБазы.ПолучитьПользователей().Количество()").unwrap(), "0");
}
#[test]
fn users_enter_with_their_passwords() {
    let b = base();
    let wrong = enter(&b, "Администратор", "пароль1").err().unwrap();
    assert!(wrong.contains("Неверное имя пользователя или пароль"));
    assert_eq!(enter(&b, "Незнакомец", "").err().unwrap(), wrong);
    assert_eq!(enter(&b, "Администратор", "").err().unwrap(), wrong);
    assert!(enter(&b, "", "").err().unwrap().contains("укажите имя"));
    assert!(Interp::open(&root(), &b.0).err().unwrap().contains("укажите имя"));
    let i = enter(&b, "администратор", "Пароль1").unwrap();
    assert_eq!(run(&i, "Р = ИмяПользователя() + \", \" + ПолноеИмяПользователя() + \", \" + ПользователиИнформационнойБазы.ТекущийПользователь().Имя").unwrap(), "Администратор, Администратор Полный, Администратор");
    // the base keeps no password, only a hash with a salt
    let kept = i.db.rows("SELECT \"Пароль\" FROM \"_Пользователи\" WHERE \"Имя\" = 'Администратор'", &[]).unwrap();
    let kept = format!("{kept:?}");
    assert!(kept.contains("pbkdf2-sha256$") && !kept.contains("Пароль1"));
    assert_eq!(run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Администратор\"); Р = \"[\" + П.Пароль + \"]\" + П.ПарольУстановлен + П.Роли.Количество() + П.Роли.Содержит(Метаданные.Роли.Администратор)").unwrap(), "[]Да1Да");
    // the same user in another connection, without the password
    let j = Interp::open_as(&root(), &b.0, Login::Pass(as_(&b, "Менеджер").pass())).unwrap();
    assert_eq!(j.user_name(), "Менеджер");
    assert_eq!(q(&j, "ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т").unwrap(), "Стол");
    // the last administrator stays
    assert!(run(&i, "ПользователиИнформационнойБазы.НайтиПоИмени(\"Администратор\").Удалить()").unwrap_err().contains("хотя бы один"));
    assert!(run(&i, "П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"менеджер\"; П.Записать()").unwrap_err().contains("уже есть"));
    run(&i, "ПользователиИнформационнойБазы.НайтиПоИмени(\"Поля\").Удалить()").unwrap();
    assert!(enter(&b, "Поля", "").is_err());
    // others may not look at users nor change them
    let m = as_(&b, "Менеджер");
    denied(run(&m, "Р = ПользователиИнформационнойБазы.ПолучитьПользователей().Количество()"));
    denied(run(&m, "П = ПользователиИнформационнойБазы.ТекущийПользователь(); П.Роли.Добавить(\"Администратор\"); П.Записать()"));
    assert_eq!(run(&m, "УстановитьПривилегированныйРежим(Истина); Р = ПользователиИнформационнойБазы.ПолучитьПользователей().Количество()").unwrap(), "5");
}
#[test]
fn a_window_asks_before_the_base_is_open() {
    use registr::users::{check, offered};
    let b = empty();
    // a look makes no file, and a base without users asks nobody
    assert_eq!(offered(&b.0).unwrap(), None);
    assert!(!b.1 || !Path::new(&b.0).exists());
    drop(Interp::open(&root(), &b.0).unwrap());
    assert_eq!(offered(&b.0).unwrap(), None);
    drop(b);
    let b = base();
    run(&as_(&b, "Администратор"), "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Поля\"); П.ПоказыватьВСпискеВыбора = Ложь; П.Записать(); П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Никто\"); П.АутентификацияСтандартная = Ложь; П.Записать()").unwrap();
    assert_eq!(offered(&b.0).unwrap().unwrap(), ["Администратор", "Кладовщик", "Менеджер", "Сломанный"]);
    let ok = |name: &str, password: &str| check(&b.0, name, password).unwrap();
    // who is not shown enters by name; who is turned off does not enter at all
    assert!(ok("Поля", "").is_some() && ok("Никто", "").is_none() && ok("Незнакомец", "").is_none() && ok("", "").is_none());
    assert!(ok("Администратор", "").is_none() && ok("Администратор", "пароль1").is_none() && ok("Менеджер", "x").is_none());
    let i = Interp::open_as(&root(), &b.0, Login::Pass(ok(" администратор ", "Пароль1").unwrap())).unwrap();
    assert_eq!((i.user_name(), i.user_roles()), ("Администратор".into(), vec!["Администратор".to_string()]));
    // what is not a base says so; a folder holds a base inside, and in this one there is none yet
    if b.1 { let d = std::env::temp_dir().join(format!("registr-no-base-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); assert_eq!(offered(&d.to_string_lossy()).unwrap(), None); std::fs::write(d.join("registr.db"), "это не база, а текст, и он длиннее ста байт, чтобы никто не принял его за пустой файл").unwrap(); assert!(offered(&d.to_string_lossy()).is_err()); let _ = std::fs::remove_dir_all(d); }
}
#[test]
fn questions_about_rights() {
    let b = base();
    let i = as_(&b, "Менеджер");
    let r = |t: &str| run(&i, &format!("Р = {t}"));
    assert_eq!(r("\"\" + РольДоступна(\"Менеджер\") + РольДоступна(Метаданные.Роли.Кладовщик)").unwrap(), "ДаНет");
    assert_eq!(r("\"\" + ПравоДоступа(\"Чтение\", Метаданные.Справочники.Товары) + ПравоДоступа(\"Read\", Метаданные.Константы.Секрет) + ПравоДоступа(\"Удаление\", Метаданные.Документы.Накладная) + ПравоДоступа(\"Администрирование\", Метаданные)").unwrap(), "ДаНетНетНет");
    assert_eq!(r("\"\" + ПравоДоступа(\"Редактирование\", Метаданные.Справочники.Товары.Реквизиты.Цена) + ПравоДоступа(\"Редактирование\", Метаданные.Справочники.Товары.Реквизиты.Организация) + ПравоДоступа(\"Чтение\", Метаданные.Константы.Секрет, Метаданные.Роли.Администратор)").unwrap(), "НетДаДа");
    assert_eq!(r("\"\" + ПараметрыДоступа(\"Чтение\", Метаданные.Справочники.Товары).ОграничениеУсловием + ПараметрыДоступа(\"Чтение\", Метаданные.Константы.Курс).ОграничениеУсловием + ПараметрыДоступа(\"Чтение\", Метаданные.Константы.Секрет).Доступность").unwrap(), "ДаНетНет");
    denied(run(&i, "ВыполнитьПроверкуПравДоступа(\"Чтение\", Метаданные.Константы.Секрет)"));
    run(&i, "ВыполнитьПроверкуПравДоступа(\"Чтение\", Метаданные.Константы.Курс)").unwrap();
    assert!(r("ПравоДоступа(\"Полёт\", Метаданные)").unwrap_err().contains("Неизвестное право"));
    let i = as_(&b, "Поля");
    let f = |f: &str| run(&i, &format!("Р = ПараметрыДоступа(\"Чтение\", Метаданные.Справочники.Товары, \"{f}\").ОграничениеУсловием")).unwrap();
    assert_eq!([f("Цена"), f("Наименование"), f("")], ["Да", "Нет", "Да"]);
}
#[test]
fn objects_without_a_right() {
    let b = base();
    let i = as_(&b, "Менеджер");
    denied(run(&i, "Р = Константы.Секрет.Получить()"));
    denied(run(&i, "Р = Константы.Секрет.СоздатьМенеджерЗначения(); Р.Прочитать()"));
    assert_eq!(run(&i, "Р = Константы.Секрет.СоздатьМенеджерЗначения().Значение").unwrap(), "");
    denied(run(&i, "Константы.Секрет.Установить(\"я\")"));
    denied(run(&i, "Константы.Курс.Установить(1)"));
    assert_eq!(run(&i, "Р = Константы.Курс.Получить()").unwrap(), "12");
    for t in ["ВЫБРАТЬ К.Значение КАК Р ИЗ Константа.Секрет КАК К", "ВЫБРАТЬ К.Секрет КАК Р ИЗ Константы КАК К", "ВЫБРАТЬ 1 КАК Р ГДЕ \"тайна\" В (ВЫБРАТЬ К.Значение ИЗ Константа.Секрет КАК К)"] { denied(q(&i, t)); }
    assert_eq!(q(&i, "ВЫБРАТЬ К.Курс КАК Р ИЗ Константы КАК К").unwrap(), "12");
    assert_eq!(q(&i, "ВЫБРАТЬ РАЗРЕШЕННЫЕ К.Значение КАК Р ИЗ Константа.Секрет КАК К").unwrap(), "");
    denied(run(&i, "Р = Обработки.Обработка.Создать()"));
    denied(run(&i, "Р = РегистрыСведений.Доступ.СоздатьНаборЗаписей(); Р.Прочитать()"));
    denied(run(&i, "Н = РегистрыСведений.Доступ.СоздатьНаборЗаписей(); З = Н.Добавить(); З.Сотрудник = \"Менеджер\"; Н.Записать(Ложь)"));
    denied(run(&i, "О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"Я\"; О.Записать()"));
    denied(run(&i, "РегистрыНакопления.Остатки.ПересчитатьИтоги()"));
    assert_eq!(run(&i, "Р = ПараметрыСеанса.Сотрудник").unwrap(), "Менеджер");
    denied(run(&i, "ПараметрыСеанса.Сотрудник = \"Администратор\""));
    denied(run(&i, "Р = ПараметрыСеанса.МоиОрганизации"));
    // a user without roles sees nothing
    denied(q(&as_(&b, "Никто"), "ВЫБРАТЬ К.Курс КАК Р ИЗ Константы КАК К"));
    let i = as_(&b, "Администратор");
    assert_eq!(run(&i, "Р = Константы.Секрет.Получить()").unwrap(), "тайна");
}
#[test]
fn queries_do_not_go_around_a_restriction() {
    let b = base();
    let (m, a) = (as_(&b, "Менеджер"), as_(&b, "Администратор"));
    // text after ВЫБРАТЬ, what the manager gets with РАЗРЕШЕННЫЕ
    for (t, want) in [
        ("Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т", "Стол"),
        // a nested query, a condition with one, a union
        ("В.Имя КАК Р ИЗ (ВЫБРАТЬ Т.Наименование КАК Имя ИЗ Справочник.Товары КАК Т) КАК В УПОРЯДОЧИТЬ ПО Р", "Стол"),
        ("К.Курс КАК Р ИЗ Константы КАК К ГДЕ \"Сейф\" В (ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т)", ""),
        ("Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена = 100 ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена > 100", "Стол"),
        // aggregates
        ("КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары", "1"),
        ("МАКСИМУМ(Т.Цена) КАК Р ИЗ Справочник.Товары КАК Т", "100"),
        ("СУММА(ВЫБОР КОГДА \"Сейф\" В (ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т) ТОГДА К.Курс ИНАЧЕ 0 КОНЕЦ) КАК Р ИЗ Константы КАК К", "0"),
        // the totals of months know the forbidden organization
        ("О.КоличествоОстаток КАК Р ИЗ РегистрНакопления.Остатки.Остатки КАК О УПОРЯДОЧИТЬ ПО Р", "30"),
        ("СУММА(О.КоличествоОстаток) КАК Р ИЗ РегистрНакопления.Остатки.Остатки(ДАТАВРЕМЯ(2026, 3, 1), ) КАК О", "20"),
        ("О.КоличествоОборот КАК Р ИЗ РегистрНакопления.Остатки.Обороты(ДАТАВРЕМЯ(2026, 1, 1), ДАТАВРЕМЯ(2026, 2, 28, 23, 59, 59), , ) КАК О", "20"),
        ("О.КоличествоКонечныйОстаток КАК Р ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(, , Месяц, , ) КАК О УПОРЯДОЧИТЬ ПО Р", "10; 20; 30"),
        ("1 КАК Р ИЗ РегистрНакопления.Остатки.Остатки(, Товар.Наименование = \"Сейф\") КАК О", ""),
        ("Р.Количество КАК Р ИЗ РегистрНакопления.Остатки КАК Р", "10; 10; 10"),
        // slices and a restriction with joins
        ("Ц.Цена КАК Р ИЗ РегистрСведений.Цены КАК Ц", "100"),
        ("Ц.Цена КАК Р ИЗ РегистрСведений.Цены.СрезПоследних КАК Ц", "100"),
        // tabular sections, alone and among the fields
        ("С.Количество КАК Р ИЗ Документ.Накладная.Строки КАК С", "10; 10; 10"),
        ("КОЛИЧЕСТВО(*) КАК Р ИЗ Документ.Накладная.Строки КАК С ГДЕ С.Количество = 7", "0"),
        // a journal gives the documents
        ("КОЛИЧЕСТВО(*) КАК Р ИЗ ЖурналДокументов.Склад КАК Ж", "3"),
        ("ПЕРВЫЕ 1 Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Цена УБЫВ", "Стол"),
    ] {
        assert_eq!(q(&m, &format!("ВЫБРАТЬ РАЗРЕШЕННЫЕ {}", t)).unwrap_or_else(|x| panic!("{t}: {x}")), want, "{t}");
        denied(q(&m, &format!("ВЫБРАТЬ {t}")));
        assert_ne!(q(&a, &format!("ВЫБРАТЬ {t}")).unwrap(), want, "{t}");
    }
    // a query that touches only what is allowed is no error
    let own = "ГДЕ Т.Организация.Наименование = \"Наша\"";
    denied(q(&m, "ВЫБРАТЬ Т.Организация.Наименование КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Лампа\""));
    assert_eq!(q(&m, &format!("ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т {own}")).unwrap(), "Стол");
    assert_eq!(q(&m, "ВЫБРАТЬ ПЕРВЫЕ 1 С.Количество КАК Р ИЗ Документ.Накладная.Строки КАК С ГДЕ С.Количество = 10").unwrap(), "10");
    // through a temporary table
    denied(q(&m, "ВЫБРАТЬ Т.Наименование КАК Н ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т; ВЫБРАТЬ ВТ.Н КАК Р ИЗ ВТ КАК ВТ"));
    assert_eq!(q(&m, "ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование КАК Н ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т; ВЫБРАТЬ ВТ.Н КАК Р ИЗ ВТ КАК ВТ").unwrap(), "Стол");
    // the word of an outer query holds for the inner ones, not the other way round
    denied(q(&m, "ВЫБРАТЬ В.Имя КАК Р ИЗ (ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование КАК Имя ИЗ Справочник.Товары КАК Т) КАК В"));
}
#[test]
fn only_what_may_be_added_is_made_on_the_basis() {
    let b = base();
    let made = |who: &str| { let i = as_(&b, who); let goods = i.cfg.objects.iter().position(|o| o.name == "Товары").unwrap(); i.makes(goods).into_iter().map(|m| i.cfg.objects[m].name.clone()).collect::<Vec<_>>() };
    assert_eq!(made("Администратор"), ["Накладная", "Списание"]);
    // he adds documents of the second kind, too, but no form shows them to him
    assert_eq!(made("Менеджер"), ["Накладная"]);
    assert!(made("Кладовщик").is_empty());
    let k = as_(&b, "Кладовщик");
    assert!(k.make(k.cfg.objects.iter().position(|o| o.name == "Накладная").unwrap(), &Value::Undefined).unwrap_err().to_string().contains(DENIED));
}
#[test]
fn a_field_of_a_forbidden_object_is_not_read() {
    let b = base();
    // the storekeeper sees goods cheaper than 10, that is the lamp of the other organization
    let k = as_(&b, "Кладовщик");
    assert_eq!(q(&k, "ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование + \" \" + Т.Организация.Наименование КАК Р ИЗ Справочник.Товары КАК Т").unwrap(), "Лампа Чужая");
    // the manager sees documents of the second kind whole, but not the organizations nor the goods in them
    let a = as_(&b, "Администратор");
    run(&a, "Д = Документы.Списание.СоздатьДокумент(); Д.Дата = '20260401'; Д.Организация = Справочники.Организации.НайтиПоНаименованию(\"Чужая\"); С = Д.Строки.Добавить(); С.Товар = Справочники.Товары.НайтиПоНаименованию(\"Сейф\"); С.Количество = 1; Д.Записать()").unwrap();
    let m = as_(&b, "Менеджер");
    assert_eq!(q(&m, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Документ.Списание").unwrap(), "1");
    denied(q(&m, "ВЫБРАТЬ Д.Организация.Наименование КАК Р ИЗ Документ.Списание КАК Д"));
    denied(q(&m, "ВЫБРАТЬ С.Товар.Цена КАК Р ИЗ Документ.Списание.Строки КАК С"));
    denied(q(&m, "ВЫБРАТЬ ПРЕДСТАВЛЕНИЕ(Д.Организация) КАК Р ИЗ Документ.Списание КАК Д"));
    denied(q(&m, "ВЫБРАТЬ 1 КАК Р ИЗ Документ.Списание КАК Д ГДЕ Д.Организация.Директор ПОДОБНО \"Директор%\""));
    assert_eq!(q(&m, "ВЫБРАТЬ РАЗРЕШЕННЫЕ ЕСТЬNULL(Д.Организация.Наименование, \"-\") + ЕСТЬNULL(Д.Ссылка.Организация.Директор, \"-\") КАК Р ИЗ Документ.Списание КАК Д").unwrap(), "--");
    // the reference is there, what it leads to is not
    let get = "В = Документы.Списание.Выбрать(); В.Следующий(); О = В.Организация;";
    denied(run(&m, &format!("{get} Р = О.Наименование")));
    denied(run(&m, &format!("{get} Р = О.ПолучитьОбъект()")));
    assert!(run(&m, &format!("{get} Р = Строка(О)")).unwrap().starts_with("<Объект не найден>"));
    // managers of objects
    denied(run(&m, "Р = Справочники.Товары.Выбрать().Количество()"));
    denied(run(&m, "Р = Справочники.Товары.НайтиПоНаименованию(\"Сейф\").Пустая()"));
    assert_eq!(run(&m, "Р = Справочники.Товары.НайтиПоНаименованию(\"Стол\").Цена").unwrap(), "100");
    denied(run(&m, "Р = РегистрыСведений.Цены.СрезПоследних().Количество()"));
}
#[test]
fn roles_are_united_and_fields_have_restrictions_of_their_own() {
    let b = base();
    let a = as_(&b, "Администратор");
    run(&a, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Кладовщик\"); П.Роли.Добавить(\"Менеджер\"); П.Записать()").unwrap();
    let k = as_(&b, "Кладовщик");
    assert_eq!(q(&k, "ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Р").unwrap(), "Лампа; Стол");
    // one role without a restriction gives all rows
    assert_eq!(q(&k, "ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Организации КАК Т УПОРЯДОЧИТЬ ПО Р").unwrap(), "Наша; Чужая");
    let f = as_(&b, "Поля");
    assert_eq!(q(&f, "ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Р").unwrap(), "Лампа; Сейф; Стол");
    assert_eq!(q(&f, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары").unwrap(), "3");
    denied(q(&f, "ВЫБРАТЬ Т.Цена КАК Р ИЗ Справочник.Товары КАК Т"));
    denied(q(&f, "ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена > 500"));
    assert_eq!(q(&f, "ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Цена КАК Р ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Р").unwrap(), "5; 100");
}
#[test]
fn a_restriction_that_is_not_understood_forbids() {
    let b = base();
    let i = as_(&b, "Сломанный");
    for (t, why) in [("Справочник.Товары", "неизвестный шаблон"), ("Справочник.Организации", "нет параметра сеанса"), ("Документ.Накладная", "не понято"), ("Документ.Накладная.Строки", "не понято")] {
        for w in ["", "РАЗРЕШЕННЫЕ "] {
            let x = q(&i, &format!("ВЫБРАТЬ {w}КОЛИЧЕСТВО(*) КАК Р ИЗ {t} КАК Т")).unwrap_err();
            assert!(x.contains(DENIED) && x.contains(why), "{x}");
        }
    }
    assert_eq!(run(&i, "Р = Константы.Курс.Получить()").unwrap(), "12");
}
#[test]
fn writing_looks_at_the_row_before_and_after() {
    let b = base();
    let (m, a) = (as_(&b, "Менеджер"), as_(&b, "Администратор"));
    let ours = "Наша = Справочники.Организации.НайтиПоНаименованию(\"Наша\");";
    run(&m, &format!("{ours} О = Справочники.Товары.СоздатьЭлемент(); О.Наименование = \"Стул\"; О.Организация = Наша; О.Записать()")).unwrap();
    // a new row out of the restriction
    denied(run(&m, "О = Справочники.Товары.СоздатьЭлемент(); О.Наименование = \"Мой\"; О.Записать()"));
    // away from the restriction
    denied(run(&m, "О = Справочники.Товары.НайтиПоНаименованию(\"Стул\").ПолучитьОбъект(); О.Организация = Неопределено; О.Записать()"));
    assert_eq!(q(&a, "ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Организация.Наименование = \"Наша\" УПОРЯДОЧИТЬ ПО Р").unwrap(), "Стол; Стул");
    assert_eq!(q(&a, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары").unwrap(), "4");
    // a row that is hidden: neither changed under a reference given beforehand nor deleted
    let id = run(&a, "Р = Справочники.Товары.НайтиПоНаименованию(\"Сейф\").УникальныйИдентификатор()").unwrap();
    let hidden = format!("С = Справочники.Товары.ПолучитьСсылку(Новый УникальныйИдентификатор(\"{id}\"));");
    denied(run(&m, &format!("{hidden} О = С.ПолучитьОбъект(); О.Удалить()")));
    assert!(run(&m, &format!("{ours} {hidden} О = Справочники.Товары.СоздатьЭлемент(); О.УстановитьСсылкуНового(С); О.Наименование = \"Мой\"; О.Организация = Наша; О.Записать()")).is_err());
    assert_eq!(q(&a, "ВЫБРАТЬ Т.Организация.Наименование КАК Р ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Сейф\"").unwrap(), "Чужая");
    run(&m, "Справочники.Товары.НайтиПоНаименованию(\"Стул\").ПолучитьОбъект().Удалить()").unwrap();
    // records that are added, and records in place of others
    let price = |n: &str, add: &str| format!("Т = Справочники.Товары.Выбрать(); Пока Т.Следующий() Цикл Если Т.Наименование = \"{n}\" Тогда Прервать; КонецЕсли; КонецЦикла; Н = РегистрыСведений.Цены.СоздатьНаборЗаписей(); З = Н.Добавить(); З.Период = '20260201'; З.Товар = Т.Ссылка; З.Цена = 1; {add}").replace("Т = ", "УстановитьПривилегированныйРежим(Истина); Т = ").replace("Н = Рег", "УстановитьПривилегированныйРежим(Ложь); Н = Рег");
    run(&m, &price("Стол", "Н.Записать(Ложь)")).unwrap();
    denied(run(&m, &price("Сейф", "Н.Записать(Ложь)")));
    denied(run(&m, &price("Стол", "Н.Записать()")));
    assert_eq!(q(&a, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ РегистрСведений.Цены").unwrap(), "4");
    // records of others
    let id = run(&a, "В = Документы.Накладная.Выбрать(, , Новый Структура(\"Организация\", Справочники.Организации.НайтиПоНаименованию(\"Чужая\"))); В.Следующий(); Р = В.Ссылка.УникальныйИдентификатор()").unwrap();
    denied(run(&m, &format!("Н = РегистрыНакопления.Остатки.СоздатьНаборЗаписей(); Н.Отбор.Регистратор.Установить(Документы.Накладная.ПолучитьСсылку(Новый УникальныйИдентификатор(\"{id}\"))); Н.Записать()")));
    assert_eq!(q(&a, "ВЫБРАТЬ СУММА(О.КоличествоОстаток) КАК Р ИЗ РегистрНакопления.Остатки.Остатки КАК О").unwrap(), "51");
}
#[test]
fn posting_and_the_privileged_mode() {
    let b = base();
    let (m, a) = (as_(&b, "Менеджер"), as_(&b, "Администратор"));
    let sale = |d: &str, org: &str| format!("Д = Документы.{d}.СоздатьДокумент(); Д.Дата = '20260401'; Д.Организация = {org}; С = Д.Строки.Добавить(); С.Товар = Справочники.Товары.НайтиПоНаименованию(\"Стол\"); С.Количество = 1; Д.Записать(РежимЗаписиДокумента.Проведение);");
    let ours = "Справочники.Организации.НайтиПоНаименованию(\"Наша\")";
    run(&m, &sale("Накладная", ours)).unwrap();
    // the records satisfy the restriction of the register, or the document may not be posted
    run(&m, &sale("Списание", ours)).unwrap();
    denied(run(&m, &sale("Списание", "Неопределено")));
    assert_eq!(q(&m, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Документ.Списание").unwrap(), "1");
    denied(run(&m, "В = Документы.Списание.Выбрать(); В.Следующий(); В.Ссылка.ПолучитьОбъект().Записать(РежимЗаписиДокумента.ОтменаПроведения)"));
    denied(run(&m, "В = Документы.Списание.Выбрать(); В.Следующий(); В.Ссылка.ПолучитьОбъект().Удалить()"));
    assert_eq!(q(&a, "ВЫБРАТЬ О.КоличествоОстаток КАК Р ИЗ РегистрНакопления.Остатки.Остатки(, Товар.Наименование = \"Стол\") КАК О").unwrap(), "32");
    // the mode lasts until it is turned off or its method ends
    let all = "Код.ПоЗапросу(\"ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары\")";
    assert_eq!(run(&m, &format!("УстановитьПривилегированныйРежим(Истина); Р = {all} + ПривилегированныйРежим() + Константы.Секрет.Получить(); УстановитьПривилегированныйРежим(Ложь); Р = Р + ПривилегированныйРежим()")).unwrap(), "3Датайна"[..].to_string() + "Нет");
    // the mode opens data, a role stays what the person has
    assert_eq!(run(&m, "УстановитьПривилегированныйРежим(Истина); Р = \"\" + РольДоступна(\"Администратор\") + РольДоступна(\"Менеджер\")").unwrap(), "НетДа");
    // a card of a user may be made by anyone, kept only by an administrator
    assert!(run(&m, "П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"Новый\"; Р = П.Имя").is_ok());
    denied(run(&m, "П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"Новый\"; П.Записать()"));
    denied(run(&m, &format!("УстановитьПривилегированныйРежим(Истина); УстановитьПривилегированныйРежим(Ложь); Р = {all}")));
    denied(run(&m, &format!("Код.ВключитьИВыйти(); Р = {all}")));
    denied(run(&m, &format!("Р = {all}")));
    // a privileged module, and what it calls
    assert_eq!(run(&m, "Р = Доверенный.Секрет() + Доверенный.ВсегоТоваров() + ПривилегированныйРежим()").unwrap(), "тайна3Нет");
}
#[test]
fn windows_show_what_may_be_seen() {
    let b = base();
    let (m, a) = (as_(&b, "Менеджер"), as_(&b, "Администратор"));
    let names = |i: &Interp| ui::sections(i).into_iter().flat_map(|s| s.1).map(|k| i.cfg.objects[k].name.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!(names(&m), "Накладная Организации Товары Остатки");
    assert_eq!(names(&a), "Накладная Списание Организации Товары Остатки Доступ Цены Курс Секрет");
    let at = |i: &Interp, n: &str| i.cfg.objects.iter().position(|o| o.name == n).unwrap();
    let goods = at(&m, "Товары");
    let t = ui::list(&m, goods).unwrap();
    assert_eq!(t.rows.iter().map(|r| r[1].clone()).collect::<Vec<_>>(), ["Стол"]);
    assert_eq!(ui::choices(&m, goods).unwrap().len(), 1);
    assert_eq!(ui::balance(&m, at(&m, "Остатки")).unwrap().rows, [["Наша", "Стол", "30,00"]]);
    assert_eq!(ui::list(&m, at(&m, "Списание")).unwrap().rows.len(), 0);
    // the price may be seen, not changed
    let mut f = ui::Form::open(&m, goods, t.ids[0]).unwrap();
    let k = |f: &ui::Form, n: &str| f.fields.iter().position(|x| x.low == n).unwrap();
    let (name, price) = (k(&f, "наименование"), k(&f, "цена"));
    f.cells[name].edit = ui::Edit::Text("Столик".into());
    assert!(f.write(&m, None), "{:?}", f.error);
    f.cells[price].edit = ui::Edit::Text("1".into());
    assert!(!f.write(&m, None));
    assert!(f.error.unwrap().1[0].contains("Нет права изменять «Цена»"));
}
#[test]
fn dynamic_lists_have_only_the_allowed_rows() {
    use registr::form::{form, What};
    let b = base();
    let (m, a) = (as_(&b, "Менеджер"), as_(&b, "Администратор"));
    let rows = |i: &Interp, n: &str| {
        let f = i.create_form(n, &Value::Undefined).unwrap().unwrap();
        let t = form(&f).items.borrow().iter().position(|x| x.what == What::Table).unwrap();
        i.count_rows(&f, t)
    };
    assert_eq!((rows(&m, "ОбщаяФорма.СписокТоваров").unwrap(), rows(&a, "ОбщаяФорма.СписокТоваров").unwrap()), (1, 3));
}
/// The program itself: a password comes from the environment or from the standard input.
#[test]
fn the_command_line_takes_a_user() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let b = base();
    let go = |user: Option<&str>, env: Option<&str>, input: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_registr"));
        c.args(["query", root().to_str().unwrap(), &b.0, "ВЫБРАТЬ РАЗРЕШЕННЫЕ КОЛИЧЕСТВО(*) КАК Р ИЗ Справочник.Товары"]).args(user.iter().flat_map(|u| ["--user", u])).env_remove("REGISTR_PASSWORD").env_remove("REGISTR_USER").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(p) = env { c.env("REGISTR_PASSWORD", p); }
        let mut p = c.spawn().unwrap();
        let _ = p.stdin.take().unwrap().write_all(input.as_bytes());
        let o = p.wait_with_output().unwrap();
        (String::from_utf8_lossy(&o.stdout).replace(['\n', '\r'], " "), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    assert!(go(None, None, "").1.contains("укажите имя"));
    assert!(go(Some("Администратор"), None, "нет\n").1.contains("Неверное имя пользователя или пароль"));
    assert_eq!(go(Some("Администратор"), None, "Пароль1\n").0.trim(), "Р 3");
    assert_eq!(go(Some("Администратор"), Some("Пароль1"), "").0.trim(), "Р 3");
    assert_eq!(go(Some("Менеджер"), None, "\n").0.trim(), "Р 1");
}
#[test]
fn a_job_has_the_rights_of_who_starts_it() {
    let b = base();
    let i = as_(&b, "Менеджер");
    let text = "В = Новый Запрос(\"ВЫБРАТЬ РАЗРЕШЕННЫЕ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т\").Выполнить().Выбрать(); С = \"\"; Пока В.Следующий() Цикл С = С + В.Р + \";\"; КонецЦикла; ВызватьИсключение ИмяПользователя() + \": \" + С";
    let start = |i: &Interp, text: &str| run(i, &format!("П = Новый Массив; П.Добавить(\"{}\"); ФоновыеЗадания.Выполнить(\"Код.Пуск\", П)", text.replace('"', "\"\""))).unwrap();
    start(&i, text);
    let x = i.finish_jobs();
    assert!(x.len() == 1 && x[0].contains("Менеджер: Стол;"), "{x:?}");
    start(&i, "Р = Новый Запрос(\"ВЫБРАТЬ Т.Наименование КАК Р ИЗ Справочник.Товары КАК Т\").Выполнить()");
    assert!(i.finish_jobs().iter().any(|x| x.contains(DENIED)));
    // scheduled jobs are for administrators
    denied(run(&i, "Р = РегламентныеЗадания.ПолучитьРегламентныеЗадания().Количество()"));
    assert!(registr::schedule::Scheduler::start(i).err().unwrap().contains(DENIED));
    assert_eq!(run(&as_(&b, "Администратор"), "Р = РегламентныеЗадания.ПолучитьРегламентныеЗадания().Количество()").unwrap(), "0");
}
#[test]
fn a_user_has_a_language() {
    let b = base();
    let i = as_(&b, "Администратор");
    const T: &str = "НСтр(\"en = 'Yes'; ru = 'Да'\")";
    assert_eq!(run(&i, &format!("Р = {T} + ТекущийЯзык().КодЯзыка + (ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\").Язык = Неопределено)")).unwrap(), "ДаruДа");
    // a base made by an earlier program has no such column: it comes with the first user that is written
    i.db.batch("ALTER TABLE \"_Пользователи\" DROP COLUMN \"Язык\"").unwrap();
    assert_eq!(run(&as_(&b, "Менеджер"), &format!("Р = {T}")).unwrap(), "Да");
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.Язык = Метаданные.Языки.Английский; П.Записать()").unwrap();
    let m = as_(&b, "Менеджер");
    assert_eq!(run(&m, &format!("Р = {T} + ТекущийЯзык().Имя + НСтр(\"uz = 'Ha'; ru = 'Да'\") + НСтр(\"en = 'Yes'; ru = 'Да'\", \"ru\") + ЧислоПрописью(5, , \"dollar, dollars, cent, cents, 2\") + Формат(Истина, \"\")")).unwrap(), "YesАнглийскийДаДаFive dollars 00 centsДа");
    // the configuration speaks it where it can, else the main one
    let names = |i: &Interp| { let o = &i.cfg.objects[i.cfg.find(registr::meta::Kind::Catalog, "товары").unwrap()]; let f = |n: &str| o.fields.iter().find(|f| f.low == n).unwrap().label(); [registr::ui::title(i, i.cfg.find(registr::meta::Kind::Catalog, "товары").unwrap()), f("цена"), f("организация")] };
    assert_eq!((names(&m), names(&i), m.user_lang(), i.user_lang()), (["Goods", "Цена", "Организация"].map(Into::into), ["Товары", "Цена", "Организация"].map(Into::into), "en".into(), String::new()));
    // others keep theirs, and a language can be taken back
    assert_eq!(run(&as_(&b, "Администратор"), &format!("Р = {T}")).unwrap(), "Да");
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.Язык = Неопределено; П.Записать()").unwrap();
    assert_eq!(run(&as_(&b, "Менеджер"), &format!("Р = {T}")).unwrap(), "Да");
    assert!(run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.Язык = \"en\"").unwrap_err().contains("Метаданные.Языки"));
    // the card of the window does the same; without a word about the language it stays
    assert_eq!(registr::metadata::languages(&i.cfg), [("ru".to_string(), "Русский".to_string()), ("en".into(), "Английский".into())]);
    let u = || i.users().unwrap().into_iter().find(|u| u.name == "Менеджер").unwrap();
    let keep = |l: Option<&str>| { let u = u(); i.save_user_in(Some(u.id), &u.name, &u.full, None, &u.roles, true, true, l).map_err(|x| x.to_string()) };
    keep(Some("en")).unwrap();
    keep(None).unwrap();
    assert_eq!((u().lang.as_str(), run(&as_(&b, "Менеджер"), &format!("Р = {T}")).unwrap().as_str()), ("en", "Yes"));
    assert!(keep(Some("xx")).unwrap_err().contains("нет языка"));
    keep(Some("")).unwrap();
    assert_eq!(u().lang, "");
}
