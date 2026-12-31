//! A measurement: methods, lines, the tree of calls, queries in a loop, coverage, the file and a comparison.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::profile::{self, Data, Kind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const CODE: &str = bsl_text! {
    |Функция Остаток(Код)
    |  З = Новый Запрос("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Н ИЗ Справочник.Товары КАК Т ГДЕ Т.Код <> &Код");
    |  З.УстановитьПараметр("Код", Код);
    |  Возврат З.Выполнить().Выгрузить()[0].Н;
    |КонецФункции
    |Функция Обойти(Сколько) Экспорт
    |  Всего = 0;
    |  Для К = 1 По Сколько Цикл
    |    Всего = Всего + Остаток(К);
    |  КонецЦикла;
    |  Если Всего < 0 Тогда
    |    Всего = 1;
    |    Всего = 2;
    |  КонецЕсли;
    |  Возврат Всего;
    |КонецФункции
    |Функция Разные(Сколько) Экспорт
    |  Для К = 1 По Сколько Цикл
    |    З = Новый Запрос("ВЫБРАТЬ " + К + " КАК Н");
    |    З.Выполнить();
    |  КонецЦикла;
    |  Возврат 0;
    |КонецФункции
    |Функция Реквизиты() Экспорт
    |  В = Новый Массив;
    |  З = Новый Запрос("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т");
    |  Для Каждого С Из З.Выполнить().Выгрузить() Цикл
    |    В.Добавить(С.Ссылка.Группа);
    |  КонецЦикла;
    |  Возврат В.Количество();
    |КонецФункции
    |Функция Фиб(Н) Экспорт
    |  Если Н < 2 Тогда
    |    Возврат Н;
    |  КонецЕсли;
    |  Возврат Фиб(Н - 1) + Фиб(Н - 2);
    |КонецФункции
    |Функция Падает() Экспорт
    |  Для К = 1 По 3 Цикл
    |    Попытка
    |      Упасть();
    |    Исключение
    |      А = 1; Б = 2;
    |    КонецПопытки;
    |  КонецЦикла;
    |  Возврат К;
    |КонецФункции
    |Процедура Упасть()
    |  ВызватьИсключение "нет";
    |КонецПроцедуры
    |Функция Текстом() Экспорт
    |  Сумма = 0;
    |  Выполнить("Для К = 1 По 5 Цикл Сумма = Сумма + Фиб(1); КонецЦикла");
    |  Возврат Сумма;
    |КонецФункции
    |Функция Много() Экспорт
    |  Для К = 1 По 12 Цикл
    |    Элемент = Справочники.Товары.СоздатьЭлемент();
    |    Элемент.Наименование = "Т" + К;
    |    Элемент.Записать();
    |  КонецЦикла;
    |  Возврат 0;
    |КонецФункции
    |Асинх Функция Ждущая() Экспорт
    |  А = 1;
    |  Б = Ждать А + 1;
    |  Возврат Б;
    |КонецФункции
    |
};
const NAME: &str = "ОбщийМодуль.Тест";

/// The measurement is one for the whole program, so tests go one after another.
struct Base { i: Option<Interp>, dir: PathBuf, first: u32, _alone: MutexGuard<'static, ()> }
impl Drop for Base { fn drop(&mut self) { self.i = None; let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
fn base(name: &str) -> Base {
    static ONE: Mutex<()> = Mutex::new(());
    let alone = ONE.lock().unwrap_or_else(|x| x.into_inner());
    let dir = std::env::temp_dir().join(format!("registr-profile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &dir);
    let m = dir.join("CommonModules/Тест/Ext/Module.bsl");
    let old = std::fs::read_to_string(&m).unwrap() + "\n";
    std::fs::write(&m, format!("{old}{CODE}")).unwrap();
    let i = Interp::open(&dir, dir.join("base.db").to_str().unwrap()).unwrap();
    Base { i: Some(i), dir, first: old.lines().count() as u32, _alone: alone }
}
impl Base {
    fn call(&self, f: &str, a: &[i64]) -> String {
        let i = self.i.as_ref().unwrap();
        i.text(&i.call_export(&format!("Тест.{f}"), a.iter().map(|n| registr::value::Value::int(*n)).collect()).unwrap()).unwrap()
    }
    fn measure(&self, f: &str, a: &[i64]) -> Data { profile::start(); self.call(f, a); profile::stop() }
    /// The line of the module that has this text of `CODE`.
    fn line(&self, t: &str) -> u32 { self.first + 1 + CODE.lines().position(|l| l.contains(t)).unwrap() as u32 }
}
fn at(d: &Data, line: u32) -> profile::Line { *d.module(NAME).unwrap().lines.iter().find(|l| l.line == line).unwrap_or_else(|| panic!("{line}")) }

#[test]
fn lines_have_counts_and_times() {
    let b = base("lines");
    let d = b.measure("Обойти", &[20]);

    let (call, cycle, ask) = (at(&d, b.line("Всего + Остаток")), at(&d, b.line("Обойти") + 2), at(&d, b.line("З.Выполнить().Выгрузить()[0]")));
    assert_eq!((call.times, cycle.times, ask.times), (20, 1, 20));
    assert!(call.all >= ask.all && call.own < call.all && ask.db > 0 && call.db >= ask.db && call.db <= call.all, "{call:?} {ask:?}");
    // the body of a loop is not the time of its head
    assert!(cycle.all < call.all, "{cycle:?} {call:?}");
    assert_eq!(at(&d, b.line("Всего = 1;")).times, 0);

    let m = d.rows(Kind::Method);
    let row = |n: &str| m.iter().find(|r| *r.name == *format!("{NAME}.{n}")).unwrap();
    assert_eq!((row("Обойти").times, row("Остаток").times), (1, 20));
    assert!(row("Обойти").all >= row("Остаток").all && row("Обойти").all <= d.wall && row("Остаток").db > 0);
}

#[test]
fn a_tree_is_merged_by_path() {
    let b = base("tree");
    let d = b.measure("Обойти", &[5]);
    let k = d.nodes.iter().position(|n| n.name.ends_with(".Остаток")).unwrap();
    assert_eq!((d.nodes[k].times, d.nodes[k].kind), (5, Kind::Method));
    assert!(d.nodes[d.nodes[k].parent.unwrap()].name.ends_with(".Обойти"));
    let q = d.nodes.iter().position(|n| n.kind == Kind::Query).unwrap();
    assert_eq!((d.nodes[q].parent, d.nodes[q].times), (Some(k), 5));

    let all = d.branches();
    assert_eq!(all.iter().zip(&d.nodes).filter(|(_, n)| n.parent.is_none()).map(|(b, _)| b.all).sum::<u64>(), d.total().all);
    assert!(all[k].db > 0 && all[k].db < all[k].all);
}

#[test]
fn a_query_in_a_loop_is_found_where_the_loop_is() {
    let b = base("repeats");
    let d = b.measure("Обойти", &[30]);
    assert_eq!(d.repeats.len(), 1, "{:?}", d.repeats);
    let r = &d.repeats[0];
    assert_eq!((&*r.module, &*r.method, r.line, r.calls, r.times, r.most), (NAME, "ОбщийМодуль.Тест.Обойти", b.line("Всего + Остаток"), 1, 30, 30));
    assert!(r.text.starts_with("ВЫБРАТЬ КОЛИЧЕСТВО") && r.time > 0);

    assert_eq!(b.measure("Обойти", &[3]).repeats, []);
}

#[test]
fn a_query_with_a_new_text_each_time_is_found_by_its_line() {
    let b = base("texts");
    let d = b.measure("Разные", &[15]);
    assert_eq!(d.repeats.iter().map(|r| (r.line, r.times, &*r.text)).collect::<Vec<_>>(), [(b.line("З.Выполнить();"), 15, "")]);
}

#[test]
fn a_property_through_a_reference_in_a_loop_is_found() {
    let b = base("property");
    b.call("Много", &[]);
    let d = b.measure("Реквизиты", &[]);
    let line = b.line("С.Ссылка.Группа");
    assert!(d.repeats.iter().any(|r| r.line == line && r.times >= 12 && r.text.starts_with("SELECT")), "{:?}", d.repeats);
}

#[test]
fn a_recursion_has_its_time_once() {
    let b = base("recursion");
    let d = b.measure("Фиб", &[12]);
    let r = d.rows(Kind::Method).into_iter().find(|r| r.name.ends_with(".Фиб")).unwrap();
    assert_eq!(r.times, 465);
    let l = at(&d, b.line("Возврат Фиб"));
    assert!(r.all == r.own && l.all <= r.all && l.times == 232, "{r:?} {l:?}");
}

#[test]
fn an_exception_leaves_nothing_open() {
    let b = base("exceptions");
    let d = b.measure("Падает", &[]);
    assert_eq!([b.line("Упасть();"), b.line("А = 1;"), b.line("ВызватьИсключение \"нет\"")].map(|l| at(&d, l).times), [3, 3, 3]);
    let k = d.nodes.iter().position(|n| n.name.ends_with(".Упасть")).unwrap();
    assert!(d.nodes[d.nodes[k].parent.unwrap()].name.ends_with(".Падает"));
}

#[test]
fn a_text_that_runs_is_its_line() {
    let b = base("text");
    let d = b.measure("Текстом", &[]);
    let (l, f) = (at(&d, b.line("Выполнить(\"Для")), d.rows(Kind::Method).into_iter().find(|r| r.name.ends_with(".Фиб")).unwrap());
    assert!(l.times == 1 && f.times == 5 && l.all >= f.all);
}

#[test]
fn a_method_that_may_wait_is_measured() {
    let b = base("async");
    let d = b.measure("Ждущая", &[]);
    assert_eq!([b.line("Ждать А + 1"), b.line("Возврат Б;")].map(|l| d.module(NAME).unwrap().lines.iter().find(|x| x.line == l).map_or(0, |x| x.times)), [1, 1]);
    assert!(d.rows(Kind::Method).iter().any(|r| r.name.ends_with(".Ждущая") && r.times == 1));
}

#[test]
fn nothing_is_counted_outside_of_a_measurement() {
    let b = base("off");
    b.call("Обойти", &[3]);
    assert!(!profile::running());
    profile::start();
    assert!(profile::running());
    b.call("Обойти", &[3]);
    assert_eq!(profile::data().rows(Kind::Query)[0].times, 3);
    let d = profile::stop();
    assert_eq!(d.rows(Kind::Query)[0].times, 3);
    b.call("Обойти", &[3]);
    assert_eq!(profile::stop().nodes, []);
}

#[test]
fn a_file_comes_back_as_it_was() {
    let b = base("file");
    let d = b.measure("Обойти", &[12]);
    let (json, text) = (b.dir.join("a.json"), b.dir.join("a.txt"));
    d.save(&json).unwrap();
    d.save(&text).unwrap();
    assert_eq!(Data::load(&json).unwrap(), d);
    assert_eq!(std::fs::read_to_string(&text).unwrap(), d.report());
    assert!(Data::load(&text).is_err());
}

fn program(b: &Base, a: &[&str], file: Option<&Path>) -> (bool, String) {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_registr"));
    c.args(a).env_remove("REGISTR_PROFILE").current_dir(&b.dir);
    if let Some(f) = file { c.env("REGISTR_PROFILE", f); }
    let o = c.output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn the_command_reports_compares_and_covers() {
    let mut b = base("command");
    b.i = None;
    let (dir, db) = (b.dir.to_str().unwrap().to_string(), b.dir.join("base.db"));
    let call = |f: &str, file: &str| { let r = program(&b, &["call", &dir, db.to_str().unwrap(), f], Some(&b.dir.join(file))); assert!(r.0, "{}", r.1) };
    call("Тест.Много", "a.json");
    call("Тест.Реквизиты", "b.json");
    call("Тест.Текстом", "c.txt");
    assert!(std::fs::read_to_string(b.dir.join("c.txt")).unwrap().starts_with("Процедуры и функции: 2, вызовов 6, "));

    let (ok, t) = program(&b, &["profile", "a.json"], None);
    assert!(ok && t.starts_with("Процедуры и функции: 1, вызовов 1, ") && t.contains("ОбщийМодуль.Тест.Много") && t.contains("Выполнено строк"), "{t}");
    let (ok, t) = program(&b, &["profile", "a.json", "b.json"], None);
    assert!(ok && t.lines().any(|l| l.starts_with("1\t0\t") && l.ends_with(".Много")) && t.lines().any(|l| l.starts_with("0\t1\t") && l.ends_with(".Реквизиты")), "{t}");

    let (ok, t) = program(&b, &["profile", "a.json", "--lcov", "a.info"], None);
    assert!(ok, "{t}");
    let info = std::fs::read_to_string(b.dir.join("a.info")).unwrap();
    assert!(info.contains("CommonModules/Тест/Ext/Module.bsl\n") && info.contains(&format!("DA:{},12\n", b.line("Элемент.Записать"))) && info.contains(&format!("DA:{},0\n", b.line("Всего = 1;"))) && info.ends_with("end_of_record\n"), "{info}");
    assert!(!program(&b, &["profile", "c.txt"], None).0);
}
