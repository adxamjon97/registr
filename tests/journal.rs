//! The event journal: what is written by itself, what modules write and read, transactions, rights, a broken file.
use registr::interp::Interp;
use registr::journal::{file, Filter, Level, Status};
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A copy of the configuration with rights, where the role `Кладовщик` may also read the journal, and a base. With `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
impl Base {
    fn new(name: &str) -> Base {
        let dir = std::env::temp_dir().join(format!("registr-journal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &dir.join("cfg"));
        let role = dir.join("cfg/Roles/Кладовщик/Ext/Rights.xml");
        let t = std::fs::read_to_string(&role).unwrap();
        std::fs::write(&role, t.replacen("<object>", "<object><name>Configuration.Права</name><right><name>EventLog</name><value>true</value></right></object><object>", 1)).unwrap();
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            let s = format!("journal_{name}_{}", std::process::id());
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
            return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
        }
        Base { at: dir.join("b.db").to_string_lossy().into_owned(), dir }
    }
    fn is_file(&self) -> bool { !self.at.contains("://") }
    fn open(&self) -> Interp { Interp::open(&self.dir.join("cfg"), &self.at).unwrap() }
    fn enter(&self, name: &str, password: &str) -> Result<Interp, String> { Interp::open_as(&self.dir.join("cfg"), &self.at, Login::Name { name: name.into(), password: password.into() }) }
    fn filled(name: &str) -> Base { let b = Base::new(name); b.open().call_export("Тест.Начать", vec![]).unwrap(); b }
    fn admin(&self) -> Interp { self.enter("Администратор", "Пароль1").unwrap() }
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn ok(i: &Interp, text: &str) -> String { run(i, text).unwrap_or_else(|x| panic!("{text}: {x}")) }
fn all(i: &Interp, f: &Filter) -> Vec<registr::journal::Entry> { let mut v = i.events(f, None, 100_000).unwrap(); v.reverse(); v }
fn of(events: &[&str]) -> Filter { Filter { events: events.iter().map(|e| e.to_string()).collect(), ..Default::default() } }
fn short(i: &Interp, f: &Filter) -> Vec<String> { all(i, f).iter().map(|e| format!("{} {}", e.event.trim_start_matches("_$").replace("$_", ""), e.status.name())).collect() }
/// Rows of a table: what `ВыгрузитьЖурналРегистрации` gives.
fn table(cols: &str, filter: &str) -> String { format!("Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, {filter}, \"{cols}\"); Р = \"\"; Для Каждого С Из Т Цикл Для Каждого К Из Т.Колонки Цикл Р = Р + С[К.Имя] + \"|\"; КонецЦикла; Р = Р + \";\"; КонецЦикла") }

#[test]
fn a_module_writes_and_reads() {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), ":memory:").unwrap();
    ok(&i, "Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"Стол\"; Т.Записать();
        ЗаписьЖурналаРегистрации(\"Обмен.Загрузка\", УровеньЖурналаРегистрации.Предупреждение, Метаданные.Справочники.Товары, Т.Ссылка, \"Цена не указана\");
        WriteLogEvent(\"Обмен.Конец\", EventLogLevel.Note, , 42, \"готово\");
        ЗаписьЖурналаРегистрации(\"Просто\")");
    let own = "Новый Структура(\"Событие\", СтрРазделить(\"Обмен.Загрузка,Обмен.Конец,Просто\", \",\"))";
    assert_eq!(ok(&i, &table("Событие, Уровень, Метаданные, ПредставлениеМетаданных, Данные, ПредставлениеДанных, Комментарий, СтатусТранзакции", own)),
        "Обмен.Загрузка|Предупреждение|Справочник.Товары|Справочник. Товары|Стол|Стол|Цена не указана|НетТранзакции|;Обмен.Конец|Примечание|||42|42|готово|НетТранзакции|;Просто|Информация||||||НетТранзакции|;");
    // the data are the value itself
    assert_eq!(ok(&i, "Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, Новый Структура(\"Данные\", Справочники.Товары.НайтиПоНаименованию(\"Стол\")), \"Событие,Данные\"); Р = \"\" + Т.Количество() + Т[0].Событие + ТипЗнч(Т[0].Данные)"), "2_$Data$_.NewТовары");
    // each property of a filter
    let count = |f: &str| ok(&i, &format!("Т = Новый ТаблицаЗначений; О = Новый Структура; {f}; ВыгрузитьЖурналРегистрации(Т, О); Р = Т.Количество()"));
    let every: u32 = count("").parse().unwrap();
    assert!(every >= 5);
    for (f, n) in [
        ("О.Вставить(\"Уровень\", УровеньЖурналаРегистрации.Примечание)", 1), ("О.Вставить(\"Комментарий\", \"ЦЕНА\")", 1), ("О.Вставить(\"ПредставлениеДанных\", \"стол\")", 2), ("О.Вставить(\"Метаданные\", Метаданные.Справочники.Товары)", 2),
        ("О.Вставить(\"Метаданные\", \"Справочник.Организации\")", 0), ("О.Вставить(\"ДатаНачала\", ТекущаяДата() + 3600)", 0), ("О.Вставить(\"ДатаОкончания\", ТекущаяДата() - 3600)", 0), ("О.Вставить(\"Компьютер\", \"NOWHERE\")", 0), ("О.Вставить(\"ИмяПриложения\", \"1CV8C\")", every),
        ("О.Вставить(\"Сеанс\", НомерСеансаИнформационнойБазы())", every), ("О.Вставить(\"СтатусТранзакции\", СтатусТранзакцииЗаписиЖурналаРегистрации.Отменена)", 0), ("О.Вставить(\"ДатаНачала\", Дата(1, 1, 1))", every), ("О.Вставить(\"Level\", EventLogLevel.Note)", 1),
    ] { assert_eq!(count(f), n.to_string(), "{f}") }
    assert!(run(&i, "О = Новый Структура(\"Погода\", 1); Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, О)").unwrap_err().contains("Погода"));
    assert!(run(&i, "Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, , \"Погода\")").unwrap_err().contains("Погода"));
    // a limit: the last ones, still from the oldest to the newest
    assert_eq!(ok(&i, &format!("Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т, {own}, \"Событие\", , 2); Р = \"\" + Т.Количество() + Т[0].Событие + Т[1].Событие")), "2Обмен.КонецПросто");
    assert_eq!(ok(&i, "Т = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Т); Р = Т.Колонки.Количество()"), "21");
    assert_eq!(ok(&i, "З = ПолучитьЗначенияОтбораЖурналаРегистрации(\"Событие,ИмяПриложения,Уровень\"); Р = З.Событие[\"_$Data$_.New\"] + \"|\" + З.Событие[\"Просто\"] + \"|\" + З.ИмяПриложения[\"1CV8C\"] + \"|\" + З.Уровень.Количество()"), "Данные. Добавление|Просто|Тонкий клиент|4");
    assert_eq!(ok(&i, "Р = ПредставлениеСобытияЖурналаРегистрации(\"_$Data$_.Post\") + \"|\" + EventLogEventPresentation(\"Свое\")"), "Данные. Проведение|Свое");
    assert!(!i.events_known().unwrap().is_empty());
}
#[test]
fn an_event_keeps_the_end_of_its_transaction() {
    let b = Base::new("tx");
    let i = b.open();
    let write = |n: &str| format!("О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"{n}\"; О.Записать(); ЗаписьЖурналаРегистрации(\"В{n}\", , , , , РежимТранзакцииЗаписиЖурналаРегистрации.Транзакционная); ЗаписьЖурналаРегистрации(\"Н{n}\");");
    ok(&i, &format!("НачатьТранзакцию(); {} ЗафиксироватьТранзакцию(); НачатьТранзакцию(); {} ОтменитьТранзакцию()", write("А"), write("Б")));
    let whole = ["Transaction.Begin", "Data.New", "ВА", "НА", "Transaction.Commit", "Transaction.Begin", "Data.New", "ВБ", "НБ", "Transaction.Rollback"].map(|e| format!("{e} {}", match e { "НА" | "НБ" => "НетТранзакции", _ => "" }));
    let mut want = vec![];
    for (n, e) in whole.iter().enumerate() { want.push(if e.ends_with(' ') { format!("{e}{}", if n < 5 { "Зафиксирована" } else { "Отменена" }) } else { e.clone() }) }
    let seen: Vec<String> = short(&i, &Filter::default()).into_iter().filter(|e| !e.starts_with("Session") && !e.starts_with("InfoBase")).collect();
    assert_eq!(seen, want);
    // the object itself is gone, its event is not; both know one transaction
    let gone = all(&i, &Filter { statuses: vec![Status::RolledBack], ..Default::default() });
    assert_eq!((gone.len(), gone[1].data_text.as_str(), gone.iter().all(|e| e.transaction == gone[0].transaction && !e.transaction.is_empty())), (4, "Б", true));
    assert_eq!(ok(&i, "Р = Справочники.Организации.НайтиПоНаименованию(\"Б\").Пустая()"), "Да");
    let other = b.open();
    // a transaction that is going on, seen from another session, when it was already written into the file
    ok(&i, &format!("НачатьТранзакцию(); {}", write("В")));
    assert_eq!(short(&other, &of(&["ВВ", "НВ"])), ["ВВ НеЗавершена", "НВ НетТранзакции"]);
    ok(&i, "ЗафиксироватьТранзакцию()");
    assert_eq!(short(&other, &of(&["ВВ"])), ["ВВ Зафиксирована"]);
    // a transaction that nobody has ended goes away with its session
    let left = b.open();
    ok(&left, &format!("НачатьТранзакцию(); {}", write("Г")));
    drop(left);
    assert_eq!(short(&other, &of(&["ВГ", "НГ"])), ["ВГ Отменена", "НГ НетТранзакции"]);
}
#[test]
fn what_is_done_is_written_by_itself() {
    let b = Base::filled("own");
    let i = b.admin();
    let of_nakl = |e: &str| Filter { metadata: vec!["Документ.Накладная".into()], ..of(&[e]) };
    assert_eq!((all(&i, &of_nakl("_$Data$_.New")).len(), all(&i, &of_nakl("_$Data$_.Post")).len()), (6, 6));
    ok(&i, "В = Документы.Накладная.Выбрать(); В.Следующий(); О = В.ПолучитьОбъект(); О.Записать(РежимЗаписиДокумента.ОтменаПроведения); О.Записать(); О.Удалить(); Константы.Курс.Установить(13)");
    let mine = all(&i, &Filter { users: vec![i.events(&of_nakl("_$Data$_.Delete"), None, 1).unwrap()[0].user], from: None, ..Default::default() });
    let names: Vec<&str> = mine.iter().map(|e| &*e.event).filter(|e| e.starts_with("_$Data$_")).collect();
    assert_eq!(names, ["_$Data$_.Update", "_$Data$_.Unpost", "_$Data$_.Update", "_$Data$_.Delete", "_$Data$_.Update"]);
    let last = mine.iter().rfind(|e| e.event == "_$Data$_.Update").unwrap();
    assert_eq!((last.metadata.as_str(), last.user_name.as_str(), last.app.as_str(), last.level), ("Константа.Курс", "Администратор", "1CV8C", Level::Information));
    assert!(!last.computer.is_empty());
    // people
    assert_eq!(all(&i, &of(&["_$User$_.New"])).len(), 6);
    assert!(b.enter("Менеджер", "чужой").is_err());
    let bad = all(&i, &of(&["_$Session$_.AuthenticationError"]));
    assert_eq!((bad.len(), bad[0].level, bad[0].user_name.as_str()), (1, Level::Error, "Менеджер"));
    assert!(all(&i, &Filter::default()).iter().all(|e| !e.comment.contains("чужой") && !e.data_text.contains("чужой") && !e.comment.contains("Пароль1")));
    assert!(!all(&i, &of(&["_$Session$_.Authentication"])).is_empty() && !all(&i, &of(&["_$Session$_.Start"])).is_empty() && !all(&i, &of(&["_$Session$_.Finish"])).is_empty());
    // an error that nobody has caught
    run(&i, "ВызватьИсключение \"Нет связи с example.ru\"").unwrap_err();
    ok(&i, "Попытка ВызватьИсключение \"поймано\"; Исключение КонецПопытки");
    let e = all(&i, &of(&["_$PerformError$_"]));
    assert_eq!(e.len(), 1);
    assert!(e[0].comment.contains("Нет связи с example.ru"), "{}", e[0].comment);
    assert!(i.events_users().unwrap().iter().any(|u| u.1 == "Администратор"));
}
#[test]
fn the_journal_is_for_those_who_may_read_it() {
    let b = Base::filled("may");
    let (m, k, a) = (b.enter("Менеджер", "").unwrap(), b.enter("Кладовщик", "").unwrap(), b.admin());
    assert_eq!((m.may_see_events(), k.may_see_events(), a.may_see_events()), (false, true, true));
    // anybody writes
    ok(&m, "ЗаписьЖурналаРегистрации(\"Мое\")");
    for f in ["ВыгрузитьЖурналРегистрации(Новый ТаблицаЗначений)", "Р = ПолучитьЗначенияОтбораЖурналаРегистрации(\"Событие\")", "ОчиститьЖурналРегистрации()", "УстановитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\", Ложь)"] { assert!(run(&m, f).unwrap_err().contains("Нарушение прав доступа"), "{f}") }
    assert!(m.events(&Filter::default(), None, 1).is_err() && m.events_known().is_err() && m.events_users().is_err());
    let e = all(&k, &of(&["Мое"]));
    assert_eq!((e.len(), e[0].user_name.as_str()), (1, "Менеджер"));
    assert!(run(&k, "ОчиститьЖурналРегистрации()").is_err());
    // a right that was refused is an event too
    assert!(run(&m, "О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"Х\"; О.Записать()").is_err());
    let no = all(&a, &of(&["_$Access$_.AccessDenied"]));
    assert!(no.iter().any(|e| e.metadata == "Справочник.Организации" && e.user_name == "Менеджер"), "{no:?}");
    // the oldest are taken away
    ok(&a, "О = Новый Структура(\"ДатаОкончания\", ТекущаяДата() - 100); ОчиститьЖурналРегистрации(О)");
    assert_eq!(all(&k, &of(&["Мое"])).len(), 1);
    assert!(run(&a, "ОчиститьЖурналРегистрации(Новый Структура(\"Событие\", \"Мое\"))").is_err());
    ok(&a, "ОчиститьЖурналРегистрации()");
    assert_eq!(short(&k, &Filter { users: vec![], ..Default::default() }), ["InfoBase.EventLogReduce НетТранзакции"]);
}
#[test]
fn what_is_written_is_chosen() {
    let b = Base::new("rules");
    let i = b.open();
    assert_eq!(ok(&i, "Р = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\").Использование"), "Да");
    let new = "О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"А\"; О.Записать();";
    ok(&i, &format!("Исп = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\"); Исп.Использование = Ложь; УстановитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\", Исп); {new} О.Записать()"));
    assert_eq!(short(&i, &of(&["_$Data$_.New", "_$Data$_.Update"])), ["Data.Update Зафиксирована"]);
    // another session of the base sees the same
    assert_eq!(ok(&b.open(), "Р = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Data$_.New\").Использование"), "Нет");
    ok(&i, "М = Новый Массив; М.Добавить(УровеньЖурналаРегистрации.Ошибка); УстановитьИспользованиеЖурналаРегистрации(М); ЗаписьЖурналаРегистрации(\"Тихо\"); ЗаписьЖурналаРегистрации(\"Громко\", УровеньЖурналаРегистрации.Ошибка)");
    assert_eq!(short(&i, &of(&["Тихо", "Громко"])), ["Громко НетТранзакции"]);
    assert_eq!(ok(&i, "М = ПолучитьИспользованиеЖурналаРегистрации(); Р = \"\" + М.Количество() + Строка(М[0])"), "1Ошибка");
    // fields of an access event are kept
    ok(&i, "Д = Новый ОписаниеИспользованияСобытияДоступЖурналаРегистрации(\"Справочник.Товары\"); Д.ПоляДоступа = СтрРазделить(\"Цена\", \",\"); Исп = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Access$_.Access\"); Р = Исп.Использование; Исп.Использование = Истина; М = Новый Массив; М.Добавить(Д); Исп.ОписаниеИспользования = М; УстановитьИспользованиеСобытияЖурналаРегистрации(\"_$Access$_.Access\", Исп)");
    assert_eq!(ok(&i, "Исп = ПолучитьИспользованиеСобытияЖурналаРегистрации(\"_$Access$_.Access\"); Р = Строка(Исп.Использование) + Исп.ОписаниеИспользования[0].Объект + Исп.ОписаниеИспользования[0].ПоляДоступа[0]"), "ДаСправочник.ТоварыЦена");
    assert!(run(&i, "УстановитьИспользованиеСобытияЖурналаРегистрации(\"Нет такого\", Истина)").is_err());
}
#[test]
fn a_window_reads_by_pages() {
    let b = Base::new("pages");
    let i = b.open();
    ok(&i, "Для Н = 1 По 1234 Цикл ЗаписьЖурналаРегистрации(\"Много\", , , Н); КонецЦикла");
    let f = of(&["Много"]);
    let (mut at, mut seen) = (None, vec![]);
    loop {
        let p = i.events(&f, at, 100).unwrap();
        let Some(l) = p.last() else { break };
        at = Some(l.place());
        seen.extend(p.iter().map(|e| e.data_text.replace('\u{a0}', "").parse::<u32>().unwrap()));
    }
    assert_eq!(seen, (1..=1234).rev().collect::<Vec<_>>());
    let e = i.events(&f, None, 1).unwrap();
    assert_eq!(i.event_data(&e[0]).text().replace('\u{a0}', ""), "1234");
}
#[test]
fn jobs_write_their_life() {
    let b = Base::new("jobs");
    let i = b.open();
    ok(&i, "П = Новый Массив; П.Добавить(\"Р = 1\"); З = ФоновыеЗадания.Выполнить(\"Код.Пуск\", П); З.ОжидатьЗавершения(20); П[0] = \"ВызватьИсключение \"\"Не вышло\"\"\"; З = ФоновыеЗадания.Выполнить(\"Код.Пуск\", П); Попытка З.ОжидатьЗавершения(20); Исключение КонецПопытки");
    let f = Filter { apps: vec!["BackgroundJob".into()], ..of(&["_$Job$_.Start", "_$Job$_.Succeed", "_$Job$_.Fail", "_$PerformError$_"]) };
    let end = Instant::now() + Duration::from_secs(10);
    while all(&i, &f).len() < 4 && Instant::now() < end { std::thread::sleep(Duration::from_millis(50)) }
    let e = all(&i, &f);
    assert_eq!(e.iter().map(|e| &*e.event).collect::<Vec<_>>(), ["_$Job$_.Start", "_$Job$_.Succeed", "_$Job$_.Start", "_$Job$_.Fail"]);
    assert!(e[3].comment.contains("Не вышло") && e[3].level == Level::Error, "{:?}", e[3]);
}
#[test]
fn a_journal_goes_into_a_file() {
    let b = Base::new("xml");
    let i = b.open();
    let to = b.dir.join("log.xml");
    ok(&i, &format!("ЗаписьЖурналаРегистрации(\"Знаки\", УровеньЖурналаРегистрации.Ошибка, Метаданные.Справочники.Товары, 5, \"<a> & \" + Символ(1) + \"б\"); ВыгрузитьЖурналРегистрации(\"{}\", Новый Структура(\"Событие\", \"Знаки\"))", to.display()));
    let t = std::fs::read_to_string(&to).unwrap();
    for x in ["<v8e:EventLog xmlns:v8e=\"http://v8.1c.ru/eventLog\">", "<v8e:Level>Error</v8e:Level>", "<v8e:Event>Знаки</v8e:Event>", "<v8e:Comment>&lt;a&gt; &amp; б</v8e:Comment>", "<v8e:Metadata>Справочник.Товары</v8e:Metadata>"] { assert!(t.contains(x), "{x}: {t}") }
    assert_eq!(t.matches("<v8e:Level>").count(), 1);
}
#[test]
fn the_journal_never_harms_the_base() {
    let b = Base::new("harm");
    if !b.is_file() { return }
    let i = b.open();
    ok(&i, "ЗаписьЖурналаРегистрации(\"Старое\")");
    assert_eq!(all(&i, &of(&["Старое"])).len(), 1);
    // nothing of it is in the base
    assert!(i.db.rows("SELECT name FROM sqlite_master WHERE name LIKE '%Журнал%' AND name LIKE '\\_%' ESCAPE '\\'", &[]).unwrap().is_empty());
    drop(i);
    let j = file(&b.at);
    assert!(Path::new(&j).exists());
    for t in ["-wal", "-shm"] { let _ = std::fs::remove_file(format!("{j}{t}")); }
    std::fs::write(&j, vec![7u8; 9000]).unwrap();
    let i = b.open();
    ok(&i, "О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"А\"; О.Записать(); ЗаписьЖурналаРегистрации(\"Новое\")");
    assert_eq!((all(&i, &of(&["Старое"])).len(), all(&i, &of(&["Новое"])).len()), (0, 1));
    assert!(std::fs::read_dir(&b.dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".events.bad-")));
    drop(i);
    // a place where nothing can be written: the work goes on, and only reading says why
    for t in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{j}{t}")); }
    std::fs::create_dir(&j).unwrap();
    let i = b.open();
    ok(&i, "О = Справочники.Организации.СоздатьЭлемент(); О.Наименование = \"Б\"; О.Записать(); ЗаписьЖурналаРегистрации(\"Никуда\")");
    assert_eq!(ok(&i, "Р = Справочники.Организации.НайтиПоНаименованию(\"Б\").Пустая()"), "Нет");
    assert!(i.events(&Filter::default(), None, 1).unwrap_err().text.contains("Журнал регистрации"));
}
/// Names of files in the folder of a base that begin with the name of its journal.
fn beside(b: &Base) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(&b.dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".events") && !n.ends_with("-wal") && !n.ends_with("-shm")).collect(); v.sort(); v }
/// A copy of a base has its journal, the journal comes back with it, and what is wrong with it does not stop the base.
#[test]
fn a_copy_has_the_journal() {
    use registr::keep::{self, Events};
    let b = Base::new("keep");
    if !b.is_file() { return }
    let at = |n: &str| b.dir.join(n).to_string_lossy().into_owned();
    let own = of(&["До", "После"]);
    let i = b.open();
    ok(&i, "ЗаписьЖурналаРегистрации(\"До\")");
    // while the base is open and its journal has pages in the write-ahead file
    let copy = at("copy.db");
    let n = all(&i, &Filter::default()).len() as i64; // waits for what is on its way into the file
    let c = keep::save(&b.at, &copy).unwrap();
    assert_eq!(c.events, Events::Kept(n));
    assert_eq!(keep::check(&copy).unwrap().events, Events::Kept(n));
    ok(&i, "ЗаписьЖурналаРегистрации(\"После\")");
    assert_eq!(all(&i, &own).len(), 2);
    drop(i);
    let Events::Kept(more) = keep::check(&b.at).unwrap().events else { panic!("журнала нет") };
    assert!(more > n);
    // the journal of the base that was there stays beside its file
    let (c, old) = keep::restore(&copy, &b.at).unwrap();
    let old = old.unwrap().to_string_lossy().into_owned();
    assert_eq!(c.events, Events::Kept(n));
    assert_eq!(keep::check(&old).unwrap().events, Events::Kept(more));
    let i = b.open();
    assert_eq!(all(&i, &own).iter().map(|e| e.event.clone()).collect::<Vec<_>>(), ["До"]);
    ok(&i, "ЗаписьЖурналаРегистрации(\"После\")");
    drop(i);
    // a copy without a journal: that of the same base goes on
    std::fs::remove_file(file(&copy)).unwrap();
    assert_eq!(keep::restore(&copy, &b.at).unwrap().0.events, Events::None);
    assert_eq!(all(&b.open(), &own).len(), 2);
    // a journal that is spoiled is told of, the base is copied and brought back all the same
    std::fs::write(file(&copy), "не журнал").unwrap();
    assert!(matches!(keep::check(&copy).unwrap().events, Events::Bad(_)));
    assert!(matches!(keep::save(&copy, &at("second.db")).unwrap().events, Events::Bad(_)));
    assert!(matches!(keep::restore(&copy, &b.at).unwrap().0.events, Events::Bad(_)));
    assert_eq!(all(&b.open(), &own).len(), 0);
    // a base that is given by its folder
    std::fs::create_dir(at("folder")).unwrap();
    std::fs::rename(&b.at, at("folder/registr.db")).unwrap();
    std::fs::rename(file(&b.at), file(&at("folder/registr.db"))).unwrap();
    assert!(matches!(keep::save(&at("folder"), &at("third.db")).unwrap().events, Events::Kept(_)));
    std::fs::rename(at("folder/registr.db"), &b.at).unwrap();
    // a file that is there is not written over
    let busy = at("busy.db");
    std::fs::write(file(&busy), "чужое").unwrap();
    assert!(keep::save(&b.at, &busy).unwrap_err().contains("уже есть"));
    assert_eq!(std::fs::read_to_string(file(&busy)).unwrap(), "чужое");
}
/// A new base in the place of an old one, or another base put there by hand, does not take the journal that lies there.
#[test]
fn a_journal_knows_its_base() {
    let b = Base::new("mine");
    if !b.is_file() { return }
    let own = of(&["Старое", "Новое"]);
    let i = b.open();
    ok(&i, "ЗаписьЖурналаРегистрации(\"Старое\")");
    drop(i);
    assert_eq!(all(&b.open(), &own).len(), 1, "свой журнал остается");
    let first = b.dir.join("first.db");
    std::fs::rename(&b.at, &first).unwrap();
    let i = b.open();
    assert_eq!(all(&i, &own).len(), 0);
    ok(&i, "ЗаписьЖурналаРегистрации(\"Новое\")");
    drop(i);
    assert_eq!(all(&b.open(), &own).len(), 1);
    assert_eq!(beside(&b).len(), 2, "{:?}", beside(&b));
    // the first base is put back by hand: the journal there is of the second one
    std::fs::rename(&first, &b.at).unwrap();
    assert_eq!(all(&b.open(), &own).len(), 0);
    assert_eq!(beside(&b).len(), 3, "{:?}", beside(&b));
}
/// A window reads a long journal by steps: a rare word, what went wrong, a file.
#[test]
fn a_window_reads_by_steps() {
    let b = Base::new("steps");
    let i = b.open();
    ok(&i, "Для Н = 1 По 300 Цикл ЗаписьЖурналаРегистрации(\"Шаг\", ?(Н = 7, УровеньЖурналаРегистрации.Предупреждение, УровеньЖурналаРегистрации.Информация), , \"Накладная \" + Формат(Н, \"ЧГ=\"), ?(Н = 5, \"=Редкое; слово\", \"\")) КонецЦикла");
    let steps = |f: &Filter, limit: usize, most: usize| {
        let (mut at, mut v, mut n) = (None, vec![], 0);
        loop { let (p, next) = i.events_some(f, at, limit, most).unwrap(); assert!(p.len() <= limit); v.extend(p); n += 1; match next { Some(x) => { assert!(at.is_none_or(|a| x < a), "идет назад"); at = Some(x) } None => return (v, n) } }
    };
    let mine = of(&["Шаг"]);
    let whole = i.events(&mine, None, 1000).unwrap();
    assert_eq!(whole.len(), 300);
    for (limit, most) in [(1000, 1000), (7, 1000), (1000, 13), (3, 50), (50, 3), (1, 1)] { assert_eq!(steps(&mine, limit, most).0, whole, "{limit} {most}") }
    // the comment or the name of the data, with any letters
    let text = |t: &str| Filter { text: t.into(), ..mine.clone() };
    let (v, n) = steps(&text("РЕДКОЕ"), 100, 50);
    assert!(v.len() == 1 && n >= 6 && v[0].data_text == "Накладная 5", "{n}");
    assert_eq!((steps(&text("накладная 29"), 100, 1000).0.len(), steps(&text("нет такого"), 100, 40).0.len()), (11, 0));
    // a warning, and a change that was taken back though nobody calls it an error
    assert_eq!(steps(&Filter { faults: true, ..mine.clone() }, 100, 1000).0.len(), 1);
    ok(&i, "НачатьТранзакцию(); Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"Стул\"; Т.Записать(); ОтменитьТранзакцию()");
    assert_eq!(steps(&Filter { faults: true, ..of(&["_$Data$_.New"]) }, 100, 1000).0.iter().map(|e| (e.data_text.as_str(), e.status)).collect::<Vec<_>>(), [("Стул", Status::RolledBack)]);
    // files: the oldest first
    for (name, first, last) in [("ж.xml", "Накладная 1<", "</v8e:EventLog>\n"), ("ж.CSV", "Накладная 1;", "НетТранзакции\r\n")] {
        let p = b.dir.join(name).to_string_lossy().into_owned();
        let mut s = i.save_events(&p, &mine).unwrap();
        while !s.step(&i).unwrap() {}
        assert_eq!(s.count, 300);
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains(first) && t.ends_with(last), "{name}");
        assert!(t.find("Накладная 1").unwrap() < t.find("Накладная 300").unwrap());
        if name.ends_with("CSV") { assert!(t.starts_with("\u{feff}Дата;") && t.contains(";\"'=Редкое; слово\";"), "{t}"); assert_eq!(t.lines().count(), 301) }
    }
    // given up in the middle: nothing is left behind
    let p = b.dir.join("брошен.xml");
    let mut s = i.save_events(&p.to_string_lossy(), &Filter::default()).unwrap();
    assert!(b.dir.join("брошен.xml.part").exists());
    s.step(&i).unwrap();
    if !p.exists() { drop(s); assert!(!p.exists() && !b.dir.join("брошен.xml.part").exists()) }
    // the events that a list does not want
    let all = steps(&Filter::default(), 100, 1000).0.len();
    let some = steps(&Filter { without: vec!["Шаг".into()], ..Filter::default() }, 100, 1000).0;
    assert!(!some.is_empty() && some.len() + 300 == all && some.iter().all(|e| e.event != "Шаг"));
    drop(i);
    let i = Base::filled("steps_right");
    assert!(i.enter("Менеджер", "").unwrap().events_some(&Filter::default(), None, 1, 1).is_err());
    let p = i.dir.join("нет.xml");
    assert!(i.enter("Менеджер", "").unwrap().save_events(&p.to_string_lossy(), &Filter::default()).is_err() && !p.exists());
}
/// `cargo test --release --test journal -- --ignored million --nocapture`
#[test]
#[ignore]
fn a_million_events() {
    let b = Base::new("million");
    let i = b.open();
    ok(&i, "ЗаписьЖурналаРегистрации(\"Первое\")");
    all(&i, &of(&["Первое"]));
    drop(i);
    if !b.is_file() { return }
    let c = registr::db::Db::open(&file(&b.at)).unwrap();
    c.batch(&format!("WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 1000000) INSERT INTO \"{0}\"(\"Дата\", \"Уровень\", \"Событие\", \"Пользователь\", \"ИмяПользователя\", \"Компьютер\", \"Приложение\", \"Сеанс\", \"Метаданные\", \"Данные\", \"ПредставлениеДанных\", \"Комментарий\", \"Транзакция\", \"Номер\", \"Статус\")
        SELECT {1} - 1000000 * 30 + k * 30, 2, CASE k % 3 WHEN 0 THEN '_$Data$_.New' ELSE '_$Data$_.Update' END, zeroblob(16), 'Сотрудник ' || (k % 40), 'sklad-' || (k % 9), '1CV8C', k / 500, 'Справочник.Товары', randomblob(32), 'Накладная номер ' || k, '', '', 0, 1 FROM n", "_Журнал", registr::value::now())).unwrap();
    drop(c);
    let i = b.open();
    let t = |what: &str, f: &mut dyn FnMut()| { let s = Instant::now(); f(); println!("{what}: {:.1} мс", s.elapsed().as_secs_f64() * 1000.0) };
    t("открытие", &mut || { i.events(&Filter::default(), None, 1).unwrap(); });
    t("первая страница", &mut || { assert_eq!(i.events_some(&Filter::default(), None, 100, 20_000).unwrap().0.len(), 100) });
    let mut at = None;
    t("тысяча страниц подряд", &mut || for _ in 0..1000 { at = i.events_some(&Filter::default(), at, 100, 20_000).unwrap().1 });
    let rare = Filter { text: "номер 777 ".into(), ..Default::default() };
    t("шаг поиска, 20 000 событий", &mut || { i.events_some(&rare, None, 100, 20_000).unwrap(); });
    t("слово, которого нет, весь журнал", &mut || { let mut at = None; loop { at = i.events_some(&rare, at, 100, 20_000).unwrap().1; if at.is_none() { break } } });
    t("кто есть в журнале", &mut || { i.events_users().unwrap(); });
    let p = b.dir.join("ж.xml").to_string_lossy().into_owned();
    let mut s = i.save_events(&p, &Filter::default()).unwrap();
    t("страница файла", &mut || { s.step(&i).unwrap(); });
    t("весь файл", &mut || while !s.step(&i).unwrap() {});
}
