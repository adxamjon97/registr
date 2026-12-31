//! Background jobs, the temporary storage, scheduled jobs with their scheduler, and idle handlers of forms.
use andoza::text;
use registr::db::Sql;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::schedule::{Schedule, Scheduler};
use registr::value::{Value, make_date};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jobs") }
/// A base in a folder that goes away. With `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
struct Base { dir: PathBuf, at: String }
impl Base {
    fn new(name: &str) -> Base {
        let dir = std::env::temp_dir().join(format!("registr-jobs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            let s = format!("jobs_{name}_{}", std::process::id());
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
            return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
        }
        Base { at: dir.join("b.db").to_string_lossy().into_owned(), dir }
    }
    fn open(&self) -> Interp { Interp::open(&root(), &self.at).unwrap() }
}
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Задания.Пуск", vec![Value::str(text)]).map_err(|x| x.text.clone()).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")) }
fn ok(i: &Interp, text: &str) -> String { run(i, text).unwrap_or_else(|x| panic!("{text}: {x}")) }
fn no(i: &Interp, text: &str) -> String { run(i, text).err().unwrap_or_else(|| panic!("no error: {text}")) }
fn names(i: &Interp) -> String { ok(i, "Р = СтрСоединить(Новый Массив, \"\"); В = Справочники.Записи.Выбрать(); Пока В.Следующий() Цикл Р = Р + В.Наименование + \";\"; КонецЦикла") }

#[test]
fn a_job_has_its_own_session_and_gives_its_result_through_the_storage() {
    let b = Base::new("result");
    let i = b.open();
    // the table goes over by value: the one here does not change
    assert_eq!(ok(&i, "ПараметрыСеанса.Метка = \"старый сеанс\";
        Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"Имя\"); Т.Колонки.Добавить(\"Цена\"); С = Т.Добавить(); С.Имя = \"Кольцо\"; С.Цена = 5;
        П = Новый Структура(\"Таблица\", Т);
        Адрес = ПоместитьВоВременноеХранилище(Неопределено);
        М = Новый Массив; М.Добавить(П); М.Добавить(Адрес);
        З = ФоновыеЗадания.Выполнить(\"Задания.Собрать\", М, \"к\", \"Сбор\").ОжидатьЗавершенияВыполнения();
        Ит = ПолучитьИзВременногоХранилища(Адрес);
        С = З.ПолучитьСообщенияПользователю(Истина);
        Р = СтрШаблон(\"%1|%2|%3|%4\", З.Состояние, З.Ключ, З.Наименование, З.Конец >= З.Начало) + \"|\" + Т[0].Цена + \"/\" + Т.Количество() + \"|\" + Ит.Таблица[0].Цена + \"/\" + Ит.Таблица[1].Имя + \"/\" + Ит.Готово + \"|\" + С[0].Текст + \"|\" + З.ПолучитьСообщенияПользователю().Количество() + \"|\" + ПараметрыСеанса.Метка"),
        "Завершено|к|Сбор|Да|5/1|777/новый сеанс/Да|Собрано: 2|0|старый сеанс");
    // another session has another storage
    let a = ok(&i, "Р = ПоместитьВоВременноеХранилище(1)");
    let j = b.open();
    assert_eq!(ok(&j, &format!("А = \"{a}\"; Р = Строка(ТипЗнч(ПолучитьИзВременногоХранилища(А))) + ЭтоАдресВременногоХранилища(А) + ЭтоАдресВременногоХранилища(\"нет\")")), "НеопределеноДаНет");
    // the same address keeps the last value, and a deleted one is empty
    assert_eq!(ok(&i, &format!("А = \"{a}\"; Б = ПоместитьВоВременноеХранилище(2, А); Р = \"\" + (А = Б) + ПолучитьИзВременногоХранилища(А); УдалитьИзВременногоХранилища(А); Р = Р + (ПолучитьИзВременногоХранилища(А) = Неопределено)")), "Да2Да");
    assert!(no(&i, "ПолучитьИзВременногоХранилища(\"нет\")").contains("Неверный адрес"));
    // both see the jobs of the base
    assert_eq!(ok(&j, "З = ФоновыеЗадания.ПолучитьФоновыеЗадания(Новый Структура(\"Ключ,Состояние\", \"к\", СостояниеФоновогоЗадания.Завершено)); Р = \"\" + З.Количество() + З[0].ИмяМетода + (ФоновыеЗадания.НайтиПоУникальномуИдентификатору(З[0].УникальныйИдентификатор) <> Неопределено)"), "1Задания.СобратьДа");
}
#[test]
fn copies_keep_what_they_hold() {
    let i = Interp::open(&root(), ":memory:").unwrap();
    assert_eq!(ok(&i, "Д = Новый ДеревоЗначений; Д.Колонки.Добавить(\"К\"); В = Д.Строки.Добавить(); В.К = 1; В.Строки.Добавить().К = Новый МоментВремени(Дата(2026, 1, 2));
        С = Новый Соответствие; С.Вставить(Справочники.Записи.ПустаяСсылка(), Null); С.Вставить(\"тип\", Тип(\"Число\"));
        Л = Новый СписокЗначений; Л.Добавить(5, \"пять\");
        Т = Новый ТабличныйДокумент; Т.Область(\"R1C2\").Текст = \"ячейка\"; Т.ОриентацияСтраницы = ОриентацияСтраницы.Ландшафт;
        О = Новый Структура(\"Д,С,Л,Т,Э\", Д, С, Л, Т, Новый УникальныйИдентификатор(\"11111111-2222-4333-8444-555555555555\"));
        К = ПолучитьИзВременногоХранилища(ПоместитьВоВременноеХранилище(О));
        Р = \"\" + К.Д.Строки[0].Строки[0].К.Дата + \"|\" + К.Д.Строки[0].Строки[0].Родитель.К + \"|\" + (К.С[Справочники.Записи.ПустаяСсылка()] = Null) + (К.С[\"тип\"] = Тип(\"Число\")) + \"|\" + К.Л[0].Представление + \"|\" + К.Т.Область(\"R1C2\").Текст + К.Т.ОриентацияСтраницы + \"|\" + (К.Э = О.Э) + (К.Д = О.Д)"),
        "02.01.2026 0:00:00|1|ДаДа|пять|ячейкаЛандшафт|ДаНет");
    // what cannot go is named with its place
    let x = no(&i, "С = Новый Структура(\"Строки\", Новый Массив); С.Строки.Добавить(1); С.Строки.Добавить(Справочники.Записи.СоздатьЭлемент()); ПоместитьВоВременноеХранилище(С)");
    assert!(x.contains("Строки[1]: значение типа «Объект» нельзя скопировать"), "{x}");
    assert!(no(&i, "М = Новый Массив; М.Добавить(М); ПоместитьВоВременноеХранилище(М)").contains("содержит само себя"));
    // a base in memory has one connection only
    assert!(no(&i, "ФоновыеЗадания.Выполнить(\"Задания.Записать\")").contains(":memory:"));
}
#[test]
fn a_composed_report_goes_over_whole() {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let m = i.cfg.objects.iter().position(|o| o.name == "АнализПродаж").unwrap();
    let (_, _, v) = i.report_variants(m).unwrap().remove(0);
    let v = i.compose_variant(m, &v).unwrap();
    let show = |v: &Value| { let Value::Obj(o) = v else { panic!("a sheet") }; let d = registr::sheet::sheet(o).unwrap().data.borrow().clone(); (d.width, d.names.clone(), d.rows.iter().flat_map(|r| r.cells.iter().map(|(k, c)| (*k, c.text.clone(), (*c.style).clone(), c.details.as_ref().map(|d| format!("{d:?}")))).collect::<Vec<_>>()).collect::<Vec<_>>()) };
    let c = std::thread::spawn({ let c = registr::jobs::Cargo::of(&v).unwrap(); move || c }).join().unwrap().value();
    assert!(show(&v) == show(&c) && show(&c).2.len() > 10);
}
#[test]
fn wrong_orders_failures_and_keys() {
    let b = Base::new("keys");
    let i = b.open();
    for (text, says) in [("ФоновыеЗадания.Выполнить(\"Задания.Нет\")", "не найден"), ("ФоновыеЗадания.Выполнить(\"Задания.Закрытая\")", "не экспортный"), ("М = Новый Массив(3); ФоновыеЗадания.Выполнить(\"Задания.Записать\", М)", "параметров 3"),
        ("М = Новый Массив; М.Добавить(Новый Запрос); ФоновыеЗадания.Выполнить(\"Задания.Упасть\", М)", "Параметры фонового задания: [0]: значение типа «Запрос»"), ("ФоновыеЗадания.ПолучитьФоновыеЗадания(Новый Структура(\"Цвет\", 1))", "«цвет»")] {
        let x = no(&i, text);
        assert!(x.contains(says), "{x}");
    }
    assert_eq!(ok(&i, "З = ФоновыеЗадания.Выполнить(\"Задания.Упасть\"); З.ОжидатьЗавершенияВыполнения(30); Р = \"\" + З.Состояние + \"|\" + КраткоеПредставлениеОшибки(З.ИнформацияОбОшибке) + \"|\" + (СтрНайти(ПодробноеПредставлениеОшибки(З.ИнформацияОбОшибке), \"ОбщийМодуль.Задания(\") > 0)"), "ЗавершеноАварийно|Нет связи|Да");
    assert!(no(&i, "ФоновыеЗадания.Выполнить(\"Задания.НеЗакрыта\").ОжидатьЗавершения(30)").contains("Транзакция осталась"));
    assert_eq!(names(&i), "");
    // a key is taken while the job runs; the method is another one: it may go
    let start = Instant::now();
    assert!(no(&i, "ФоновыеЗадания.Выполнить(\"Задания.Крутить\", , \"один\"); ФоновыеЗадания.Выполнить(\"Задания.Крутить\", , \"один\")").contains("уже выполняется"));
    assert_eq!(ok(&i, text! {
        |ФоновыеЗадания.Выполнить("Задания.Пусто", , "один"); З = ФоновыеЗадания.ПолучитьФоновыеЗадания(Новый Структура("Состояние", СостояниеФоновогоЗадания.Активно)); Р = "" + З.Количество();
        |        ФоновыеЗадания.ОжидатьЗавершенияВыполнения(З, 0.05); Р = Р + З[0].Состояние; Для Каждого Х Из З Цикл Х.Отменить() КонецЦикла;
        |        З = ФоновыеЗадания.ОжидатьЗавершенияВыполнения(З, 30); Р = Р + З[0].Состояние + З[1].Состояние
    }), "2АктивноОтмененоОтменено");
    // and then it is free
    assert_eq!(ok(&i, "З = ФоновыеЗадания.Выполнить(\"Задания.Крутить\", , \"один\"); Р = З.Состояние; З.Отменить(); З.ОжидатьЗавершенияВыполнения(30)"), "Активно");
    assert!(start.elapsed() < Duration::from_secs(20));
}
#[test]
fn a_query_is_stopped_too() {
    let b = Base::new("query");
    let i = b.open();
    ok(&i, "НачатьТранзакцию(); Для Н = 1 По 60 Цикл С = Справочники.Записи.СоздатьЭлемент(); С.Наименование = Н; С.Записать(); КонецЦикла; ЗафиксироватьТранзакцию()");
    let start = Instant::now();
    assert_eq!(ok(&i, "З = ФоновыеЗадания.Выполнить(\"Задания.ДолгийЗапрос\"); Пока З.ПолучитьСообщенияПользователю().Количество() = 0 Цикл З.ОжидатьЗавершенияВыполнения(0.01) КонецЦикла; З.ОжидатьЗавершенияВыполнения(0.05); Р = \"\" + З.Состояние; З.Отменить(); З.ОжидатьЗавершенияВыполнения(30); Р = Р + З.Состояние"), "АктивноОтменено");
    assert!(start.elapsed() < Duration::from_secs(20));
}
#[test]
fn a_program_waits_for_its_jobs() {
    let b = Base::new("finish");
    let i = b.open();
    ok(&i, "ФоновыеЗадания.Выполнить(\"Задания.Записать\"); ФоновыеЗадания.Выполнить(\"Задания.Упасть\", , , \"Сбой\")");
    let e = i.finish_jobs();
    assert!(e.len() == 1 && e[0].starts_with("Фоновое задание «Сбой»: ") && e[0].ends_with("Нет связи"), "{e:?}");
    assert_eq!(names(&i), "запись;");
}

const MONDAY: i64 = 5;
/// January 2026: the 5th is a Monday.
fn at(d: i64, h: i64, m: i64) -> i64 { make_date(2026, 1, d, h, m, 0) }
#[test]
fn a_schedule_knows_when_it_is_time() {
    let day = Schedule { from: 9 * 3600, days: 1, ..Default::default() };
    assert!(!day.due(at(5, 8, 59), None, None) && day.due(at(5, 9, 0), None, None));
    // once a day, a day that was missed is not made up for at night
    assert!(!day.due(at(5, 23, 0), Some(at(5, 9, 0)), Some(at(5, 9, 1))) && !day.due(at(6, 8, 0), Some(at(5, 9, 0)), Some(at(5, 9, 1))) && day.due(at(6, 9, 0), Some(at(5, 9, 0)), Some(at(5, 9, 1))));
    // it ran today before the time came: the time still counts
    assert!(day.due(at(5, 9, 0), Some(at(5, 7, 0)), Some(at(5, 7, 0))));
    let hours = Schedule { to: 18 * 3600, every: 3600, pause: 600, ..day.clone() };
    assert!(!hours.due(at(5, 10, 0), Some(at(5, 9, 1)), Some(at(5, 9, 2))) && hours.due(at(5, 10, 1), Some(at(5, 9, 1)), Some(at(5, 9, 2))));
    assert!(!hours.due(at(5, 10, 1), Some(at(5, 9, 1)), Some(at(5, 9, 55))) && !hours.due(at(5, 12, 0), Some(at(5, 9, 1)), None) && !hours.due(at(5, 18, 1), Some(at(5, 9, 0)), Some(at(5, 9, 0))));
    // a window over midnight belongs to the day it opened on
    let night = Schedule { from: 22 * 3600, to: 6 * 3600, days: 1, week_days: vec![1], ..Default::default() };
    assert!(night.due(at(MONDAY, 23, 0), None, None) && night.due(at(6, 5, 0), None, None) && !night.due(at(6, 23, 0), None, None) && !night.due(at(MONDAY, 5, 0), None, None) && !night.due(at(6, 5, 0), Some(at(5, 22, 0)), Some(at(5, 22, 5))));
    // once and never again
    let once = Schedule::default();
    assert!(once.due(at(5, 0, 0), None, None) && !once.due(at(9, 0, 0), Some(at(5, 0, 0)), Some(at(5, 0, 0))));
    let on = |s: &Schedule| (1..=31).filter(|d| s.due(at(*d, 12, 0), None, None)).collect::<Vec<_>>();
    let all = Schedule { days: 1, ..Default::default() };
    assert_eq!(on(&Schedule { day_in_month: -1, ..all.clone() }), [31]);
    assert_eq!(on(&Schedule { day_in_month: 15, months: vec![2], ..all.clone() }), [0; 0]);
    assert_eq!(on(&Schedule { week_in_month: 2, week_days: vec![1, 7], ..all.clone() }), [11, 12]);
    assert_eq!(on(&Schedule { week_in_month: -1, week_days: vec![1], ..all.clone() }), [26]);
    assert_eq!(on(&Schedule { weeks: 2, week_days: vec![1], begin: at(5, 0, 0), end: at(25, 0, 0), ..all.clone() }), [5, 19]);
    assert!(!Schedule { days: 3, ..all.clone() }.due(at(7, 0, 0), Some(at(5, 0, 0)), Some(at(5, 0, 0))) && Schedule { days: 3, ..all.clone() }.due(at(9, 0, 0), Some(at(5, 0, 0)), Some(at(5, 0, 0))));
    // times of the day in detail
    let twice = Schedule { daily: vec![Schedule { from: 9 * 3600, ..Default::default() }, Schedule { from: 15 * 3600, to: 16 * 3600, ..Default::default() }], ..all };
    let ran = |h| Some(at(5, h, 0));
    assert!(!twice.due(at(5, 14, 0), ran(9), ran(9)) && twice.due(at(5, 15, 0), ran(9), ran(9)) && !twice.due(at(5, 15, 30), ran(15), ran(15)) && !twice.due(at(5, 17, 0), ran(15), ran(15)));
    assert_eq!(Schedule::read(&twice.write()).unwrap(), twice);
    assert_eq!(Schedule::read(&Schedule { begin: at(5, 0, 0), finish: 3661, week_in_month: -1, ..night.clone() }.write()).unwrap(), Schedule { begin: at(5, 0, 0), finish: 3661, week_in_month: -1, ..night });
}
#[test]
fn modules_change_scheduled_jobs() {
    let b = Base::new("settings");
    let i = b.open();
    assert_eq!(ok(&i, "З = РегламентныеЗадания.НайтиПредопределенное(\"Ежечасное\"); С = З.Расписание;
        Р = З.Наименование + \"|\" + З.Использование + З.Предопределенное + \"|\" + З.Метаданные.ИмяМетода + \"|\" + Формат(С.ВремяНачала, \"ДФ=HH:mm\") + С.ПериодПовтораВТечениеДня + \"|\" + С.ДниНедели.Количество() + С.Месяцы[11] + \"|\" + (З.ПоследнееЗадание = Неопределено) + \"|\" + С.ТребуетсяВыполнение(Дата(2026, 1, 5, 9, 30, 0)) + С.ТребуетсяВыполнение(Дата(2026, 1, 4, 9, 30, 0))"),
        "Ежечасное задание|ДаДа|Задания.Записать|09:003600|512|Да|ДаНет");
    // a module changes it: another session sees that only after it is written
    ok(&i, "З = РегламентныеЗадания.НайтиПредопределенное(Метаданные.РегламентныеЗадания.Ежечасное); З.Использование = Ложь; З.Расписание.ПериодПовтораВТечениеДня = 60; Д = Новый Массив; Д.Добавить(7); З.Расписание.ДниНедели = Д; З.Записать()");
    let j = b.open();
    assert_eq!(ok(&j, "З = РегламентныеЗадания.НайтиПредопределенное(\"Ежечасное\"); Р = \"\" + З.Использование + З.Расписание.ПериодПовтораВТечениеДня + З.Расписание.ДниНедели[0] + РегламентныеЗадания.ПолучитьРегламентныеЗадания(Новый Структура(\"Использование\", Истина)).Количество()"), "Нет6072");
    // one that is made in the base
    ok(&i, "З = РегламентныеЗадания.СоздатьРегламентноеЗадание(\"Шаблон\"); З.Наименование = \"своё\"; Ч = Новый Массив; Ч.Добавить(1.5); Ч.Добавить(\"два: 2\"); М = Новый Массив; М.Добавить(Новый Структура(\"Имя,Числа\", \"Имя\", Ч)); З.Параметры = М; Р = Новый РасписаниеРегламентногоЗадания; Р.ПериодПовтораДней = 1; З.Расписание = Р; З.Записать()");
    assert_eq!(ok(&j, "З = РегламентныеЗадания.ПолучитьРегламентныеЗадания(Новый Структура(\"Метаданные\", \"Шаблон\"))[0]; Р = З.Наименование + З.Параметры[0].Числа[0] + З.Параметры[0].Числа[1] + З.Предопределенное; З.Удалить(); Р = Р + РегламентныеЗадания.ПолучитьРегламентныеЗадания(Новый Структура(\"Метаданные\", \"Шаблон\")).Количество()"), "своё1,5два: 2Нет0");
    assert!(no(&i, "РегламентныеЗадания.НайтиПредопределенное(\"Ежечасное\").Удалить()").contains("Предопределённое"));
    assert!(no(&i, "РегламентныеЗадания.НайтиПредопределенное(\"Шаблон\")").contains("не предопределённое"));
}
/// Ticks at `now` until nothing runs any more.
fn settle(s: &mut Scheduler, now: i64) -> Vec<String> {
    let (mut said, till) = (vec![], Instant::now() + Duration::from_secs(30));
    loop {
        said.extend(s.tick(now).unwrap());
        let started = said.iter().filter(|x: &&String| x.contains(": начато")).count();
        if said.iter().filter(|x| [": выполнено", ": ошибка", ": отменено"].iter().any(|w| x.contains(w))).count() == started { return said }
        assert!(Instant::now() < till, "{said:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn the_scheduler_runs_what_is_due_and_goes_on_after_failures() {
    let b = Base::new("scheduler");
    let i = b.open();
    let mut s = Scheduler::start(b.open()).unwrap();
    assert!(Scheduler::start(b.open()).err().unwrap().contains("уже работает"));
    assert!(s.jobs().unwrap().contains(&("БезРасписания".into(), false)));
    assert_eq!(s.tick(at(MONDAY, 8, 0)).unwrap(), [""; 0]);
    let said = settle(&mut s, at(MONDAY, 9, 0));
    assert!(said.contains(&"Ежечасное: выполнено".into()) && said.iter().any(|x| x.starts_with("Сбойное: ошибка: ") && x.ends_with("Нет связи")), "{said:?}");
    // the failed one is tried again twice, a minute after each failure
    assert_eq!(settle(&mut s, at(5, 9, 0) + 59), [""; 0]);
    assert!(settle(&mut s, at(5, 9, 1)).contains(&"Сбойное: начато, повтор 1".into()));
    assert!(settle(&mut s, at(5, 9, 2)).contains(&"Сбойное: начато, повтор 2".into()));
    assert_eq!(settle(&mut s, at(5, 9, 30)), [""; 0]);
    assert_eq!(settle(&mut s, at(5, 10, 0)).len(), 2);
    assert_eq!(names(&i), "запись;запись;");
    // the journal says which scheduled job it was, and each run is a session of its own
    assert_eq!(ok(&i, "Ж = Новый ТаблицаЗначений; ВыгрузитьЖурналРегистрации(Ж, Новый Структура(\"Событие\", \"_$Job$_.Fail\")); Р = \"\" + Ж.Количество() + Ж[0].Метаданные + Ж[0].Данные; Ж.Свернуть(\"Сеанс\"); Р = Р + Ж.Количество();"), "3РегламентноеЗадание.СбойноеСбойное задание3");
    // the module sees the last run, with its error
    assert_eq!(ok(&i, "П = РегламентныеЗадания.НайтиПредопределенное(\"Сбойное\").ПоследнееЗадание; Р = \"\" + П.Состояние + (СтрНайти(П.ИнформацияОбОшибке.Описание, \"Нет связи\") > 0) + П.РегламентноеЗадание.Ключ"), "ЗавершеноАварийноДаошибка");
    // one that does not end is stopped by its schedule, and it does not hold the others
    ok(&i, "З = РегламентныеЗадания.НайтиПредопределенное(\"Вечное\"); З.Использование = Истина; З.Записать()");
    let mut said = s.tick(at(5, 11, 0)).unwrap();
    assert!(said.contains(&"Вечное: начато".into()));
    said = settle_others(&mut s, at(5, 11, 0));
    assert!(said.contains(&"Ежечасное: выполнено".into()), "{said:?}");
    s.tick(at(5, 11, 0) + 30).unwrap();
    let t = Instant::now() + Duration::from_secs(30);
    while !said.iter().any(|x| x.starts_with("Вечное: отменено: Превышено время")) { assert!(Instant::now() < t, "{said:?}"); std::thread::sleep(Duration::from_millis(5)); said = s.tick(at(5, 11, 1)).unwrap(); }
    // after a restart it knows what has run; the lock is free
    drop(s);
    let mut s = Scheduler::start(b.open()).unwrap();
    assert_eq!(s.tick(at(5, 11, 30)).unwrap(), [""; 0]);
    let n = i.db.rows("SELECT COUNT(*) FROM \"_ЗапускиЗаданий\" WHERE \"Состояние\" = 'ЗавершеноАварийно'", &[]).unwrap();
    assert_eq!(n[0][0], Sql::Int(3));
    assert!(Scheduler::start(Interp::open(&root(), ":memory:").unwrap()).is_err());
}
fn settle_others(s: &mut Scheduler, now: i64) -> Vec<String> {
    let (mut said, till) = (vec![], Instant::now() + Duration::from_secs(30));
    while !said.iter().any(|x: &String| x.starts_with("Ежечасное: выполнено")) { assert!(Instant::now() < till); std::thread::sleep(Duration::from_millis(5)); said.extend(s.tick(now).unwrap()); }
    said
}

#[test]
fn a_form_waits_and_its_data_go_with_it() {
    let i = Interp::open(&root(), ":memory:").unwrap();
    assert!(i.idle_at().is_none());
    let f = i.create_form("ОбщаяФорма.Ожидание", &Value::Undefined).unwrap().unwrap();
    i.show_form(&f).unwrap();
    let get = |n: &str| i.text(&i.path_value(&f, n).unwrap()).unwrap();
    let now = Instant::now();
    let sec = |n| now + Duration::from_secs(n);
    assert!(i.idle_at().unwrap() <= now + Duration::from_millis(100));
    // once; then every five seconds, and what was missed is not made up for
    assert_eq!((i.idle(sec(1)).len(), get("ход")), (1, "1".into()));
    assert_eq!(i.idle(sec(2)).len(), 0);
    i.idle(sec(20));
    assert_eq!((get("ход"), i.idle(sec(21)).len(), i.idle_at()), ("1п".into(), 0, Some(sec(25))));
    i.idle(sec(25));
    i.idle(sec(30));
    // it has put another one in its place: that one fails, and says so
    assert_eq!(get("ход"), "1ппп");
    let r = i.idle(sec(40));
    assert!(r.len() == 1 && r[0].1.as_ref().unwrap_err().text == "сбой обработчика");
    let me = Value::Obj(f.clone());
    assert!(i.call_method(&me, "ПодключитьОбработчикОжидания", vec![Value::str("Нет"), Value::int(5)]).unwrap_err().text.contains("нет процедуры"));
    let a = get("адрес");
    let stored = |a: &str| ok(&i, &format!("Р = ПолучитьИзВременногоХранилища(\"{a}\")"));
    assert_eq!(stored(&a), "данные формы");
    i.close_form(&f, Value::Undefined, true).unwrap();
    assert!(i.idle_at().is_none() && matches!(&*f, Obj::Form(_)) && form(&f).waits.borrow().is_empty());
    assert_eq!(stored(&a), "");
}
