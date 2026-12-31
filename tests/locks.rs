//! Locks by values: who waits for whom, and that nothing is sold twice. In SQLite one transaction is all, so there everybody waits.
#[path = "shared/gone.rs"]
mod gone;
use andoza::bsl_text;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);
/// An empty base for several programs: a file, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
struct Base(String);
impl Base {
    fn new() -> Base {
        let s = format!("locks_{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
            return Base(format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }));
        }
        Base(std::env::temp_dir().join(format!("registr-{s}.db")).to_string_lossy().into())
    }
}
impl Drop for Base { fn drop(&mut self) { if !self.0.starts_with("postgres") { for e in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{}{e}", self.0)); } } } }

/// Reads the balance first, as people wrote before; `ВТ`: with a lock of its own.
const OLD: &str = bsl_text! {
    |Процедура ОбработкаПроведения(Отказ, РежимПроведения)
    |  #lock
    |  Запрос = Новый Запрос("ВЫБРАТЬ С.Товар КАК Товар, СУММА(С.Количество) КАК Количество ПОМЕСТИТЬ ВТ ИЗ Документ.#name.Товары КАК С ГДЕ С.Ссылка = &Ссылка СГРУППИРОВАТЬ ПО С.Товар;
    |  |ВЫБРАТЬ Т.Товар КАК Товар, Т.Количество КАК Количество, ЕСТЬNULL(О.КоличествоОстаток, 0) КАК Есть ИЗ ВТ КАК Т
    |  |ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Остатки.Остатки(, Склад = &Склад) КАК О ПО О.Товар = Т.Товар");
    |  Запрос.УстановитьПараметр("Ссылка", Ссылка);
    |  Запрос.УстановитьПараметр("Склад", Склад);
    |  В = Запрос.Выполнить().Выбрать();
    |  Движения.Остатки.Записывать = Истина;
    |  Пока В.Следующий() Цикл
    |    Если В.Есть < В.Количество Тогда
    |      Сообщить("Не хватает");
    |      Отказ = Истина;
    |    КонецЕсли;
    |    Д = Движения.Остатки.Добавить();
    |    Д.ВидДвижения = ВидДвиженияНакопления.Расход;
    |    Д.Период = Дата;
    |    Д.Товар = В.Товар;
    |    Д.Склад = Склад;
    |    Д.Количество = В.Количество;
    |  КонецЦикла;
    |КонецПроцедуры
    |
};
const LOCK: &str = "Б = Новый БлокировкаДанных; Э = Б.Добавить(\"РегистрНакопления.Остатки\"); Э.УстановитьЗначение(\"Склад\", Склад); Э.ИсточникДанных = Товары; Э.ИспользоватьИзИсточникаДанных(\"Товар\", \"Товар\"); Б.Заблокировать();";
/// The configuration of the tests with other ways of selling: `Списание` reads without a lock, `Отпуск` locks what it reads, `Выдача` has automatic locks.
fn cfg() -> PathBuf {
    static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
    D.get_or_init(|| {
        let d = gone::later(std::env::temp_dir().join(format!("registr-locks-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&d);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
        let docs = d.join("Documents");
        let (x, code) = (std::fs::read_to_string(docs.join("Продажа.xml")).unwrap(), std::fs::read_to_string(docs.join("Продажа/Ext/ObjectModule.bsl")).unwrap());
        for (n, name) in ["Списание", "Отпуск", "Выдача"].into_iter().enumerate() {
            let mut t = x.replace("<Name>Продажа<", &format!("<Name>{name}<"));
            for id in ["74413f62", "b02758b3", "b9706035", "2ef913a1", "a6c0b1b6", "65cf2b8c"] { t = t.replace(id, &format!("{n}{}", &id[1..])); }
            if name == "Выдача" { t = t.replace("<NumberType>", "<DataLockControlMode>Automatic</DataLockControlMode><NumberType>"); }
            std::fs::write(docs.join(format!("{name}.xml")), t).unwrap();
            std::fs::create_dir_all(docs.join(name).join("Ext")).unwrap();
            let text = if name == "Выдача" { code.replace("Документ.Продажа.", "Документ.Выдача.") } else { OLD.replace("#lock", if name == "Отпуск" { LOCK } else { "" }).replace("#name", name) };
            std::fs::write(docs.join(name).join("Ext/ObjectModule.bsl"), text).unwrap();
        }
        d
    }).clone()
}
fn open(b: &Base) -> Interp { Interp::open(&cfg(), &b.0).unwrap() }
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
fn ok(i: &Interp, text: &str) -> String { run(i, text).unwrap_or_else(|x| panic!("{text}\n{x}")) }
/// Starts a transaction that stays open; with an error it is over.
fn hold(i: &Interp, text: &str) -> Result<String, String> { run(i, &format!("НачатьТранзакцию(); Попытка {text} Исключение ОтменитьТранзакцию(); ВызватьИсключение; КонецПопытки;")) }
fn end(i: &Interp) { ok(i, "ЗафиксироватьТранзакцию()"); }
fn undo(i: &Interp) { ok(i, "ОтменитьТранзакцию()"); }
fn q(i: &Interp, text: &str) -> String {
    let r = i.query(text, &Rc::new(Obj::Struct(Default::default()))).unwrap_or_else(|x| panic!("{text}: {x}"));
    r.last().unwrap().rows.iter().map(|r| r.iter().map(|v| i.text(v).unwrap()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; ").replace('\u{a0}', "")
}
const BUSY: &str = "Конфликт блокировок при выполнении транзакции: данные заняты другим пользователем, время ожидания истекло";
const LEFT: &str = "ВЫБРАТЬ О.Товар.Наименование КАК Имя, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О УПОРЯДОЧИТЬ ПО Имя";
fn two(b: &Base) -> [Interp; 2] {
    let i = [open(b), open(b)];
    i[0].call_export("Тест.Начать", vec![]).unwrap();
    for i in &i { i.db.wait(300).unwrap(); }
    i
}
/// What the first holds, what the second wants, whether the second waits in PostgreSQL. In SQLite it always does. When the first is done, the second goes on.
fn meet(a: &Interp, b: &Interp, one: &str, two: &str, waits: bool) {
    hold(a, one).unwrap_or_else(|x| panic!("{one}: {x}"));
    let r = hold(b, two);
    if waits || !b.db.is_pg() {
        let x = r.expect_err(&format!("did not wait:\n{one}\n{two}"));
        assert!(x.contains(BUSY), "{one}\n{two}\n{x}");
        undo(a);
        hold(b, two).unwrap_or_else(|x| panic!("{two}: {x}"));
    } else { r.unwrap_or_else(|x| panic!("{one}\n{two}\n{x}")); undo(a); }
    undo(b);
}
fn item(name: &str) -> String { format!("Справочники.Товары.НайтиПоНаименованию(\"{name}\")") }
const STORE: &str = "Справочники.Склады.НайтиПоНаименованию(\"Главный\")";
/// A lock of `Остатки`: the mode and pairs of a field and a value.
fn lock(mode: &str, set: &[(&str, &str)]) -> String {
    let set: String = set.iter().map(|(n, v)| format!("Э.УстановитьЗначение(\"{n}\", {v}); ")).collect();
    format!("Б = Новый БлокировкаДанных; Э = Б.Добавить(\"РегистрНакопления.Остатки\"); Э.Режим = РежимБлокировкиДанных.{mode}; {set}Б.Заблокировать();")
}
fn sell(doc: &str, lines: &[(&str, &str)]) -> String {
    let lines: String = lines.iter().map(|(n, k)| format!("С = Д.Товары.Добавить(); С.Товар = {}; С.Количество = {k}; ", item(n))).collect();
    format!("Д = Документы.{doc}.СоздатьДокумент(); Д.Дата = '20260111120000'; Д.Склад = {STORE}; {lines}Д.Записать(РежимЗаписиДокумента.Проведение);")
}
const X: &str = "Исключительный";
const S: &str = "Разделяемый";

#[test]
fn locks_meet_only_when_their_values_do() {
    let base = Base::new();
    let [a, b] = two(&base);
    let (ring, chain) = (&*item("Кольцо"), &*item("Цепь"));
    let (jan, feb, all, day) = ("Новый Диапазон('20260101', '20260131235959')", "Новый Диапазон('20260201', '20260228235959')", "Новый Диапазон(, '20260115')", "'20260110'");
    for (one, other, waits) in [
        // different values, the same one
        (lock(X, &[("Товар", ring)]), lock(X, &[("Товар", chain)]), false),
        (lock(X, &[("Товар", ring)]), lock(X, &[("Товар", ring)]), true),
        // a dimension nobody has named is any value of it
        (lock(X, &[]), lock(X, &[("Товар", chain)]), true),
        (lock(X, &[("Товар", chain)]), lock(X, &[]), true),
        (lock(X, &[("Товар", ring)]), lock(X, &[("Товар", ring), ("Склад", STORE)]), true),
        (lock(X, &[("Товар", ring)]), lock(X, &[("Склад", STORE)]), true),
        (lock(X, &[("Склад", STORE), ("Товар", ring)]), lock(X, &[("Товар", chain), ("Склад", STORE)]), false),
        (lock(X, &[("Товар", ring), ("Склад", STORE)]), lock(X, &[("Товар", ring), ("Склад", "Справочники.Склады.ПустаяСсылка()")]), false),
        // modes
        (lock(S, &[("Товар", ring)]), lock(S, &[("Товар", ring)]), false),
        (lock(S, &[("Товар", ring)]), lock(X, &[("Товар", ring)]), true),
        (lock(X, &[("Товар", ring)]), lock(S, &[("Товар", ring)]), true),
        (lock(S, &[]), lock(S, &[("Товар", ring)]), false),
        (lock(S, &[]), lock(S, &[]), false),
        (lock(S, &[]), lock(X, &[("Товар", ring)]), true),
        (lock(X, &[("Товар", ring)]), lock(S, &[]), true),
        (lock(X, &[]), lock(S, &[("Товар", ring)]), true),
        // ranges of the period
        (lock(X, &[("Период", jan)]), lock(X, &[("Период", feb)]), false),
        (lock(X, &[("Период", jan)]), lock(X, &[("Период", all)]), true),
        (lock(X, &[("Период", feb)]), lock(X, &[("Период", all)]), false),
        (lock(X, &[("Период", jan)]), lock(X, &[("Период", day)]), true),
        (lock(X, &[("Период", day)]), lock(X, &[("Период", feb)]), false),
        (lock(X, &[("Период", jan)]), lock(X, &[("Товар", ring)]), true),
        (lock(X, &[("Период", jan), ("Товар", ring)]), lock(X, &[("Период", all), ("Товар", chain)]), false),
        // a reference has no order: a range of it is any value
        (lock(X, &[("Товар", &format!("Новый Диапазон({ring}, {ring})"))]), lock(X, &[("Товар", chain)]), true),
        // recorders are apart from values, and all of the register has them, too
        (lock(X, &[("Регистратор", "Документы.Приход.ПустаяСсылка()")]), lock(X, &[("Регистратор", "Документы.Приход.ПустаяСсылка()")]), true),
        (lock(X, &[("Регистратор", "Документы.Приход.ПустаяСсылка()")]), lock(X, &[("Регистратор", "Документы.Продажа.ПустаяСсылка()")]), false),
        (lock(X, &[("Регистратор", "Документы.Приход.ПустаяСсылка()")]), lock(X, &[]), true),
    ] { meet(&a, &b, &one, &other, waits); }
    for bad in ["Новый Диапазон(1, 2)", "Новый Диапазон(, \"я\")"] { let x = hold(&a, &lock(X, &[("Период", bad)])).unwrap_err(); assert!(x.contains("граница диапазона"), "{x}"); }
}
#[test]
fn a_source_gives_values_by_rows() {
    let base = Base::new();
    let [a, b] = two(&base);
    let from = |goods: &[&str]| format!("Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"Номенклатура\"); {} Б = Новый БлокировкаДанных; Э = Б.Добавить(\"РегистрНакопления.Остатки\"); Э.УстановитьЗначение(\"Склад\", {STORE}); Э.ИсточникДанных = Т; Э.ИспользоватьИзИсточникаДанных(\"Товар\", \"Номенклатура\"); Б.Заблокировать();", goods.iter().map(|g| format!("Н = Т.Добавить(); Н.Номенклатура = {};", item(g))).collect::<String>());
    meet(&a, &b, &from(&["Кольцо"]), &from(&["Цепь"]), false);
    meet(&a, &b, &from(&["Цепь", "Кольцо"]), &from(&["Цепь"]), true);
    meet(&a, &b, &from(&["Кольцо"]), &sell("Продажа", &[("Цепь", "0.1")]), false);
    meet(&a, &b, &from(&["Кольцо"]), &sell("Продажа", &[("Цепь", "0.1"), ("Кольцо", "1")]), true);
    // nothing to lock
    meet(&a, &b, &from(&[]), &lock(X, &[]), false);
    // so many values that the whole register is taken instead
    let many = "Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"Товар\"); Для Н = 1 По 3000 Цикл С = Т.Добавить(); С.Товар = Справочники.Товары.ПолучитьСсылку(Новый УникальныйИдентификатор()); КонецЦикла; Б = Новый БлокировкаДанных; Э = Б.Добавить(\"РегистрНакопления.Остатки\"); Э.ИсточникДанных = Т; Э.ИспользоватьИзИсточникаДанных(\"Товар\", \"Товар\"); Б.Заблокировать();";
    meet(&a, &b, many, &lock(X, &[("Товар", &item("Цепь"))]), true);
    meet(&a, &b, &many.replace("3000", "700"), &lock(X, &[("Товар", &item("Цепь"))]), false);
}
#[test]
fn postings_wait_for_their_goods_only() {
    let base = Base::new();
    let [a, b] = two(&base);
    let (ring, chain) = (&[("Кольцо", "1")][..], &[("Цепь", "0.1")][..]);
    for (one, other, waits) in [
        (sell("Продажа", ring), sell("Продажа", chain), false),
        (sell("Продажа", ring), sell("Продажа", ring), true),
        (sell("Отпуск", ring), sell("Отпуск", chain), false),
        (sell("Отпуск", ring), sell("Отпуск", ring), true),
        (sell("Отпуск", ring), sell("Продажа", chain), false),
        (sell("Продажа", ring), sell("Отпуск", ring), true),
        // what is read without a lock must not change; automatic locks take all, too
        (sell("Списание", ring), sell("Списание", chain), true),
        (sell("Списание", ring), sell("Продажа", chain), true),
        (sell("Продажа", ring), sell("Списание", chain), true),
        (sell("Выдача", ring), sell("Продажа", chain), true),
        (sell("Продажа", ring), sell("Выдача", chain), true),
        // locks of modules and writing
        (lock(X, &[("Товар", &item("Кольцо"))]), sell("Продажа", chain), false),
        (lock(X, &[("Товар", &item("Кольцо"))]), sell("Продажа", ring), true),
        (lock(S, &[("Товар", &item("Кольцо"))]), sell("Продажа", ring), true),
        (lock(S, &[]), sell("Продажа", ring), true),
        (sell("Продажа", ring), lock(S, &[]), true),
        (sell("Продажа", ring), lock(S, &[("Склад", STORE)]), true),
        (sell("Продажа", ring), lock(X, &[("Товар", &item("Цепь"))]), false),
        // the balance after a sale changes whatever the period
        (lock(X, &[("Товар", &item("Кольцо")), ("Период", "Новый Диапазон(, '20260101')")]), sell("Продажа", ring), true),
        (sell("Продажа", ring), "РегистрыНакопления.Остатки.ПересчитатьИтоги();".into(), true),
        // a new number does not wait, all of the documents do
        ("Б = Новый БлокировкаДанных; Б.Добавить(\"Документ.Продажа\"); Б.Заблокировать();".into(), sell("Продажа", ring), true),
        (sell("Продажа", ring), "Б = Новый БлокировкаДанных; Б.Добавить(\"Документ.Продажа\"); Б.Заблокировать();".into(), true),
    ] { meet(&a, &b, &one, &other, waits); }
    assert_eq!(q(&a, LEFT), "Кольцо 10,5; Цепь 0,3");
    // an old document: it is taken off by its values, posted again under a lock of the register
    ok(&a, &sell("Продажа", ring));
    let again = |what: &str| format!("В = Документы.Продажа.Выбрать(); В.Следующий(); О = В.ПолучитьОбъект(); {what}");
    meet(&a, &b, &again("О.Записать(РежимЗаписиДокумента.ОтменаПроведения);"), &sell("Продажа", chain), false);
    meet(&a, &b, &again("О.Записать(РежимЗаписиДокумента.ОтменаПроведения);"), &sell("Продажа", ring), true);
    meet(&a, &b, &again("О.Удалить();"), &sell("Продажа", ring), true);
    meet(&a, &b, &again("О.Записать(РежимЗаписиДокумента.Проведение);"), &sell("Продажа", chain), true);
    assert_eq!(q(&a, LEFT), "Кольцо 9,5; Цепь 0,3");
}
#[test]
fn a_savepoint_gives_its_locks_back() {
    let base = Base::new();
    let [a, b] = two(&base);
    // the first sale fails and leaves no locks, the lock before it stays
    let (chain, ring) = (lock(X, &[("Товар", &item("Цепь"))]), lock(X, &[("Товар", &item("Кольцо"))]));
    hold(&a, &format!("{chain} Попытка {} Исключение КонецПопытки;", sell("Отпуск", &[("Кольцо", "100")]))).unwrap();
    if b.db.is_pg() { hold(&b, &ring).unwrap(); undo(&b); }
    assert!(hold(&b, &chain).unwrap_err().contains(BUSY));
    // and what is taken after it is held, too
    ok(&a, &ring);
    assert!(hold(&b, &ring).unwrap_err().contains(BUSY));
    end(&a);
    hold(&b, &format!("{chain} {ring}")).unwrap();
    end(&b);
}
#[test]
fn information_registers_are_locked_by_their_keys() {
    let base = Base::new();
    let [a, b] = [(); 2].map(|_| Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &base.0).unwrap());
    for i in [&a, &b] { i.db.wait(300).unwrap(); }
    let rate = |v: &str, d: &str, k: &str| format!("М = РегистрыСведений.Курсы.СоздатьМенеджерЗаписи(); М.Период = {d}; М.Валюта = \"{v}\"; М.Курс = {k}; М.Записать();");
    let lock = |set: &str| format!("Б = Новый БлокировкаДанных; Э = Б.Добавить(\"РегистрСведений.Курсы\"); {set} Б.Заблокировать();");
    let usd = "Э.УстановитьЗначение(\"Валюта\", \"USD\");";
    for (one, two, waits) in [
        (rate("USD", "'20260105'", "1"), rate("EUR", "'20260105'", "1"), false),
        (rate("USD", "'20260105'", "1"), rate("USD", "'20260106'", "1"), false),
        // the period goes down to the start of the day
        (rate("USD", "'20260105'", "1"), rate("USD", "'20260105130000'", "2"), true),
        (rate("USD", "'20260105'", "1"), lock(usd), true),
        (rate("EUR", "'20260105'", "1"), lock(usd), false),
        (lock(&format!("{usd} Э.УстановитьЗначение(\"Период\", Новый Диапазон('20260101', '20260110'));")), rate("USD", "'20260111'", "1"), false),
        (lock(&format!("{usd} Э.УстановитьЗначение(\"Период\", Новый Диапазон('20260101', '20260110'));")), rate("USD", "'20260110'", "1"), true),
        // a set without a filter replaces everything
        ("Н = РегистрыСведений.Курсы.СоздатьНаборЗаписей(); Н.Записать();".into(), rate("USD", "'20260105'", "1"), true),
        ("Н = РегистрыСведений.Курсы.СоздатьНаборЗаписей(); Н.Отбор.Валюта.Установить(\"USD\"); Н.Записать();".into(), rate("EUR", "'20260105'", "1"), false),
        ("Н = РегистрыСведений.Курсы.СоздатьНаборЗаписей(); Н.Отбор.Валюта.Установить(\"USD\"); Н.Записать();".into(), rate("USD", "'20260105'", "1"), true),
    ] { meet(&a, &b, &one, &two, waits); }
}
/// A lock of both goods in any order of the elements: there is nothing to wait for each other. Taken one after another, they may cross, and one hears about it.
#[test]
fn one_lock_does_not_cross_with_itself() {
    let base = Base::new();
    let i = two(&base);
    let both = |a: &str, b: &str| format!("Б = Новый БлокировкаДанных; Для Каждого Имя Из СтрРазделить(\"{a},{b}\", \",\") Цикл Э = Б.Добавить(\"РегистрНакопления.Остатки\"); Э.УстановитьЗначение(\"Товар\", Справочники.Товары.НайтиПоНаименованию(Имя)); КонецЦикла; Б.Заблокировать();");
    drop(i);
    std::thread::scope(|s| for (x, y) in [("Кольцо", "Цепь"), ("Цепь", "Кольцо"), ("Кольцо", "Цепь")] {
        let (base, both) = (&base, &both);
        s.spawn(move || { let i = open(base); for _ in 0..25 { hold(&i, &both(x, y)).unwrap(); end(&i); } });
    });
    let i = open(&base);
    if !i.db.is_pg() { return }
    let start = std::sync::Barrier::new(2);
    let r: Vec<Result<String, String>> = std::thread::scope(|s| {
        let t = [("Кольцо", "Цепь"), ("Цепь", "Кольцо")].map(|(x, y)| { let (base, start) = (&base, &start); s.spawn(move || {
            let i = open(base);
            hold(&i, &lock(X, &[("Товар", &item(x))])).unwrap();
            start.wait();
            let r = run(&i, &lock(X, &[("Товар", &item(y))]));
            undo(&i);
            r
        }) });
        t.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let bad: Vec<&String> = r.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(bad.len() == 1 && bad[0].contains("взаимная блокировка"), "{r:?}");
}
/// Many sellers of a few goods, each in its own way, with several goods in a document and in different orders. No good goes below zero, no error but «не хватает».
#[test]
fn nobody_oversells() {
    let base = Base::new();
    let i = open(&base);
    i.call_export("Тест.Начать", vec![]).unwrap();
    let goods = ["А", "Б", "В", "Г", "Д", "Е"];
    ok(&i, &format!("П = Документы.Приход.СоздатьДокумент(); П.Дата = '20260110'; П.Склад = {STORE}; Для Каждого Имя Из СтрРазделить(\"{}\", \",\") Цикл Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = Имя; Т.Записать(); С = П.Товары.Добавить(); С.Товар = Т.Ссылка; С.Количество = 12; КонецЦикла; П.Записать(РежимЗаписиДокумента.Проведение);", goods.join(",")));
    let (threads, each) = (6, 24);
    let start = std::sync::Barrier::new(threads);
    let sold: Vec<[u32; 6]> = std::thread::scope(|s| {
        let t: Vec<_> = (0..threads).map(|k| { let (base, start) = (&base, &start); s.spawn(move || {
            let i = open(base);
            start.wait();
            let (mut n, mut sold) = (0x9e3779b9u32.wrapping_mul(k as u32 + 1), [0; 6]);
            let mut rnd = |m: u32| { n ^= n << 13; n ^= n >> 17; n ^= n << 5; (n % m) as usize };
            for _ in 0..each {
                let (x, y) = (rnd(6), rnd(6));
                let lines = if x == y { vec![(goods[x], "1")] } else { vec![(goods[x], "1"), (goods[y], "1")] };
                match run(&i, &sell(["Продажа", "Отпуск", "Продажа", "Отпуск", "Списание", "Выдача"][rnd(6)], &lines)) {
                    Ok(_) => { sold[x] += 1; if x != y { sold[y] += 1 } }
                    Err(x) => assert!(x.contains("Не удалось провести"), "{x}"),
                }
            }
            sold
        }) }).collect();
        t.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let want: Vec<String> = goods.iter().enumerate().filter_map(|(g, n)| { let left = 12 - sold.iter().map(|s| s[g]).sum::<u32>() as i32; assert!(left >= 0, "{n}: {left}"); (left > 0).then(|| format!("{n} {left}")) }).collect();
    let want = format!("{}{}Кольцо 10,5; Цепь 0,3", want.join("; "), if want.is_empty() { "" } else { "; " });
    assert_eq!(q(&i, LEFT), want);
    // the totals are the same when they are counted anew
    ok(&i, "РегистрыНакопления.Остатки.ПересчитатьИтоги()");
    assert_eq!(q(&i, LEFT), want);
    for d in ["Продажа", "Отпуск", "Списание", "Выдача"] { let r = q(&i, &format!("ВЫБРАТЬ КОЛИЧЕСТВО(*), КОЛИЧЕСТВО(РАЗЛИЧНЫЕ П.Номер) ИЗ Документ.{d} КАК П")); let (a, b) = r.split_once(' ').unwrap(); assert_eq!(a, b, "{d}"); }
}
/// Documents are posted again with another good, both ways at once, while others sell: nobody waits for ever, and the records are those of the documents.
#[test]
fn posting_again_does_not_cross() {
    let base = Base::new();
    let i = open(&base);
    i.call_export("Тест.Начать", vec![]).unwrap();
    for n in 1..=3 { ok(&i, &sell("Продажа", &[(["Кольцо", "Цепь"][n % 2], "0.1")])); }
    std::thread::scope(|s| {
        for n in 1..=3 { let base = &base; s.spawn(move || {
            let i = open(base);
            for k in 0..12 { ok(&i, &format!("О = Документы.Продажа.НайтиПоНомеру(\"00000{n}\", '20260111').ПолучитьОбъект(); О.Товары[0].Товар = {}; О.Записать(РежимЗаписиДокумента.{});", item(["Кольцо", "Цепь"][(n + k) % 2]), if k % 5 == 4 { "ОтменаПроведения" } else { "Проведение" })); }
        }); }
        let base = &base;
        s.spawn(move || { let i = open(base); for _ in 0..12 { ok(&i, &sell("Отпуск", &[("Кольцо", "0.1")])); } });
    });
    let sums = "ВЫБРАТЬ СУММА(О.КоличествоОстаток) ИЗ РегистрНакопления.Остатки.Остатки КАК О";
    assert_eq!(q(&i, sums), "9,3");
    ok(&i, "РегистрыНакопления.Остатки.ПересчитатьИтоги()");
    assert_eq!(q(&i, sums), "9,3");
}
/// Two transactions add documents at once: the numbers go on, and one that comes from nobody is not given twice.
#[test]
fn numbers_do_not_wait_and_do_not_repeat() {
    let base = Base::new();
    let [a, b] = two(&base);
    let number = "Р = Д.Номер;";
    let new = |g: &str| format!("{} {number}", sell("Продажа", &[(g, "0.1")]));
    if a.db.is_pg() {
        assert_eq!(hold(&a, &new("Кольцо")).unwrap(), "000001");
        assert_eq!(hold(&b, &new("Цепь")).unwrap(), "000002");
        assert_eq!(run(&a, &new("Кольцо")).unwrap(), "000003");
        end(&b);
        end(&a);
    } else { for n in 1..=3 { assert_eq!(ok(&a, &new("Кольцо")), format!("00000{n}")); } }
    // a transaction of many documents, and one beside it
    let r = hold(&a, "Для Н = 1 По 150 Цикл Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"н\" + Н; Т.Записать(); КонецЦикла; Р = Т.Код;").unwrap();
    assert_eq!(r, "000000152");
    if a.db.is_pg() { ok(&b, "Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"рядом\"; Т.Записать();"); }
    ok(&a, "Для Н = 1 По 150 Цикл Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"н\" + Н; Т.Записать(); КонецЦикла;");
    end(&a);
    let r = q(&a, "ВЫБРАТЬ КОЛИЧЕСТВО(*), КОЛИЧЕСТВО(РАЗЛИЧНЫЕ Т.Код) ИЗ Справочник.Товары КАК Т");
    assert_eq!(r, if a.db.is_pg() { "303 303" } else { "302 302" });
}

/// `ДЛЯ ИЗМЕНЕНИЯ`: only tables with automatic locks, named ones or all of the query.
#[test]
fn a_query_for_update_holds_its_tables() {
    let base = Base::new();
    let [a, b] = two(&base);
    let ask = |from: &str| format!("З = Новый Запрос(\"ВЫБРАТЬ К.Ссылка ИЗ {from}\"); З.Выполнить();");
    for (one, other, waits) in [
        ("Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ", "Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ", true),
        ("Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ Документ.Выдача", "Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ", true),
        ("Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ Документ.Продажа", "Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ", false),
        ("Документ.Выдача КАК К", "Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ", false),
        ("Документ.Продажа КАК К ДЛЯ ИЗМЕНЕНИЯ", "Документ.Продажа КАК К ДЛЯ ИЗМЕНЕНИЯ", false),
    ] { meet(&a, &b, &ask(one), &ask(other), waits); }
    let x = hold(&a, &ask("Документ.Выдача КАК К ДЛЯ ИЗМЕНЕНИЯ Документ.НетТакого")).unwrap_err();
    assert!(x.contains("«Документ.НетТакого» не найдена"), "{x}");
}
