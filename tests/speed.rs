//! How long everyday work takes: `cargo test --release --test speed -- --ignored --nocapture`.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::path::Path;

const CODE: &str = bsl_text!(
    r#"
    |
    |Процедура Товары(Сколько) Экспорт
    |  НачатьТранзакцию();
    |  С = Справочники.Склады.СоздатьЭлемент(); С.Наименование = "Склад"; С.Записать();
    |  Для К = 1 По Сколько Цикл
    |    Т = Справочники.Товары.СоздатьЭлемент();
    |    Т.Наименование = "Товар номер " + Формат(К, "ЧГ=");
    |    Т.Записать();
    |  КонецЦикла;
    |  ЗафиксироватьТранзакцию();
    |КонецПроцедуры
    |Функция Ссылки() Экспорт
    |  З = Новый Запрос("ВЫБРАТЬ Т.Ссылка, Т.Код, Т.Наименование ИЗ Справочник.Товары КАК Т");
    |  Возврат З.Выполнить().Выгрузить();
    |КонецФункции
    |Процедура Документы(Т, Сколько) Экспорт
    |  С = Справочники.Склады.НайтиПоНаименованию("Склад");
    |  Для К = 1 По Сколько Цикл
    |    Д = Документы.Приход.СоздатьДокумент();
    |    Д.Дата = '20250101' + К * 7000;
    |    Д.Склад = С;
    |    Для Н = 1 По 10 Цикл
    |      Стр = Д.Товары.Добавить();
    |      Стр.Товар = Т[(К * 37 + Н * 101) % Т.Количество()].Ссылка;
    |      Стр.Количество = Н;
    |    КонецЦикла;
    |    Д.Записать(РежимЗаписиДокумента.Проведение);
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Перепровести(Сколько) Экспорт
    |  В = Документы.Приход.Выбрать();
    |  Для К = 1 По Сколько Цикл
    |    В.Следующий();
    |    Д = В.Ссылка.ПолучитьОбъект();
    |    Д.Записать(РежимЗаписиДокумента.Проведение);
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Прочитать(Т, Сколько) Экспорт
    |  Для К = 1 По Сколько Цикл О = Т[(К * 7919) % Т.Количество()].Ссылка.ПолучитьОбъект(); КонецЦикла;
    |КонецПроцедуры
    |Процедура ПоКоду(Т, Сколько) Экспорт
    |  Для К = 1 По Сколько Цикл
    |    С = Т[(К * 7919) % Т.Количество()];
    |    Если Справочники.Товары.НайтиПоКоду(С.Код) <> С.Ссылка Тогда ВызватьИсключение "код"; КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура ПоНаименованию(Т, Сколько) Экспорт
    |  Для К = 1 По Сколько Цикл
    |    С = Т[(К * 7919) % Т.Количество()];
    |    Если Справочники.Товары.НайтиПоНаименованию(С.Наименование) <> С.Ссылка Тогда ВызватьИсключение "имя"; КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Запрос(Текст, Сколько) Экспорт
    |  Для К = 1 По Сколько Цикл
    |    З = Новый Запрос(Текст);
    |    З.УстановитьПараметр("Д", '20250601');
    |    З.Выполнить().Выгрузить();
    |  КонецЦикла;
    |КонецПроцедуры
    |
    "#
);
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }

#[test]
#[ignore]
fn everyday_work() {
    let d = std::env::temp_dir().join(format!("registr-speed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
    let m = d.join("CommonModules/Тест/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + CODE).unwrap();
    let file = d.join("base.db");
    let i = Interp::open(&d, &std::env::var("REGISTR_PG").unwrap_or(file.to_string_lossy().into_owned())).unwrap();
    let time = |name: &str, n: i64, f: &str, mut a: Vec<Value>| {
        a.push(Value::int(n));
        let t = std::time::Instant::now();
        i.call_export(&format!("Тест.{f}"), a).unwrap_or_else(|x| panic!("{name}: {}", x.text));
        println!("{name}: {:.3} ms each", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    };
    time("new item", 50_000, "Товары", vec![]);
    let all = i.call_export("Тест.Ссылки", vec![]).unwrap();
    time("document of 10 lines, posted", 3000, "Документы", vec![all.clone()]);
    time("posted again", 1000, "Перепровести", vec![]);
    time("item read", 500, "Прочитать", vec![all.clone()]);
    time("item by code", 500, "ПоКоду", vec![all.clone()]);
    time("item by name", 5000, "ПоНаименованию", vec![all]);
    for (name, n, text) in [
        ("last 50 documents", 50, "ВЫБРАТЬ ПЕРВЫЕ 50 Д.Ссылка, Д.Дата, Д.Номер ИЗ Документ.Приход КАК Д УПОРЯДОЧИТЬ ПО Д.Дата УБЫВ"),
        ("documents of a day", 50, "ВЫБРАТЬ Д.Ссылка, Д.Номер ИЗ Документ.Приход КАК Д ГДЕ Д.Дата МЕЖДУ &Д И КОНЕЦПЕРИОДА(&Д, ДЕНЬ)"),
        ("first 50 items by name", 20, "ВЫБРАТЬ ПЕРВЫЕ 50 Т.Ссылка, Т.Наименование ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Наименование"),
        ("items that contain a word", 5, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование ПОДОБНО \"%НОМЕР 777%\""),
        ("lines of documents by item", 5, "ВЫБРАТЬ Т.Товар, СУММА(Т.Количество) КАК К ИЗ Документ.Приход.Товары КАК Т ГДЕ Т.Ссылка.Дата >= &Д СГРУППИРОВАТЬ ПО Т.Товар"),
    ] { time(name, n, "Запрос", vec![Value::str(text)]) }
    println!("size: {:.1} MB", std::fs::metadata(&file).map_or(0, |m| m.len()) as f64 / 1e6);
    drop(i);
    let _ = std::fs::remove_dir_all(d);
}

const SHOP: &str = bsl_text!(
    r#"
    |
    |Процедура Наполнить(Товаров, Клиентов, Документов) Экспорт
    |  НачатьТранзакцию();
    |  Константы.РазрешитьМинус.Установить(Истина);
    |  С = Справочники.Склады.СоздатьЭлемент(); С.Наименование = "Основной"; С.Записать(); Склад = С.Ссылка;
    |  Т = Новый Массив; К = Новый Массив;
    |  Для Н = 1 По Товаров Цикл О = Справочники.Товары.СоздатьЭлемент(); О.Наименование = "Товар номер " + Формат(Н, "ЧГ="); О.Цена = 1000 + Н; О.Записать(); Т.Добавить(О.Ссылка); КонецЦикла;
    |  Для Н = 1 По Клиентов Цикл О = Справочники.Контрагенты.СоздатьЭлемент(); О.Наименование = "Клиент " + Формат(Н, "ЧГ="); О.Записать(); К.Добавить(О.Ссылка); КонецЦикла;
    |  Для Н = 1 По Документов Цикл
    |    Д = Документы.Реализация.СоздатьДокумент(); Д.Дата = '20230101090000' + Н; Д.Контрагент = К[Н % Клиентов]; Д.Склад = Склад;
    |    Для Х = 1 По 10 Цикл С = Д.Товары.Добавить(); С.Товар = Т[(Н * 37 + Х * 101) % Товаров]; С.Количество = Х; С.Цена = 1000 + Н; С.Сумма = С.Цена * Х; КонецЦикла;
    |    Д.Записать(РежимЗаписиДокумента.Проведение);
    |  КонецЦикла;
    |  ЗафиксироватьТранзакцию();
    |КонецПроцедуры
    |Процедура Продать(Н) Экспорт
    |  З = Новый Запрос("ВЫБРАТЬ ПЕРВЫЕ 10 Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена > &Ц"); З.УстановитьПараметр("Ц", Н * 11);
    |  Д = Документы.Реализация.СоздатьДокумент(); Д.Дата = '20251231120000' + Н; Д.Контрагент = Справочники.Контрагенты.НайтиПоНаименованию("Клиент 77"); Д.Склад = Торговля.ОсновнойСклад();
    |  Для Каждого Т Из З.Выполнить().Выгрузить() Цикл С = Д.Товары.Добавить(); С.Товар = Т.Ссылка; С.Количество = 1; С.Цена = 5; С.Сумма = 5; КонецЦикла;
    |  Д.Записать(РежимЗаписиДокумента.Проведение);
    |КонецПроцедуры
    |
    "#
);
/// How big a base in one file may grow while a person does not wait: `ROWS=3000000 cargo test --release --test speed size -- --ignored --nocapture`.
/// Sales of three years by documents of ten lines, 20 000 goods, 3000 clients. `cold`: the system has forgotten the file.
#[test]
#[ignore]
fn size_of_a_base() {
    use registr::report::{Report, Span, Unit};
    let rows: i64 = std::env::var("ROWS").map_or(1_000_000, |r| r.parse().unwrap());
    // `KEEP=folder`: the base stays there, and is not filled again
    let keep = std::env::var_os("KEEP").map(std::path::PathBuf::from);
    let d = keep.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("registr-size-{}", std::process::id())));
    let ready = d.join("base.db").exists();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &d);
    let m = d.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + SHOP).unwrap();
    let file = d.join("base.db");
    let open = || Interp::open(&d, file.to_str().unwrap()).unwrap();
    let sec = |t: std::time::Instant| t.elapsed().as_secs_f64();
    if !ready {
        let i = open();
        i.call_export("Торговля.Наполнить", vec![Value::int(20_000), Value::int(3000), Value::int(500)]).unwrap();
        // the documents the platform posted are multiplied: other days, other goods, other clients
        let t = std::time::Instant::now();
        let sql = |s: &str| { i.db.run(s, &[]).unwrap_or_else(|x| panic!("{x}\n{s}")); };
        sql("CREATE TEMP TABLE g AS SELECT (row_number() OVER ()) - 1 AS n, \"Ссылка\" AS b FROM \"Справочник_Товары\"");
        sql("CREATE TEMP TABLE k AS SELECT (row_number() OVER ()) - 1 AS n, \"Ссылка\" AS b FROM \"Справочник_Контрагенты\"");
        sql("CREATE UNIQUE INDEX temp.g1 ON g(n)"); sql("CREATE UNIQUE INDEX temp.g2 ON g(b)"); sql("CREATE UNIQUE INDEX temp.k1 ON k(n)"); sql("CREATE UNIQUE INDEX temp.k2 ON k(b)");
        let names = i.db.rows("SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL AND (tbl_name LIKE 'Документ_Реализация%' OR tbl_name LIKE 'РегистрНакопления_%') AND name NOT LIKE '%Итоги%'", &[]).unwrap();
        for n in names { if let registr::db::Sql::Text(n) = &n[0] { sql(&format!("DROP INDEX \"{n}\"")) } }
        let copies = rows / 5000;
        let step = 1094 * 86400 / copies;
        i.db.begin().unwrap();
        for o in i.cfg.objects.iter().filter(|o| o.kind != registr::meta::Kind::Report && ["Реализация", "ОстаткиТоваров", "Продажи", "Расчеты"].contains(&o.name.as_str())) {
            let fields = |f: &[registr::meta::Field]| f.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
            let mut all = vec![(o.table(), fields(&o.fields))];
            for t in &o.tabs { all.push((format!("{}_{}", o.table(), t.name), [vec!["Ссылка".to_string()], fields(&t.fields)].concat())) }
            for (table, cols) in all {
                let (mut from, mut join) = (vec![], String::new());
                for c in &cols { from.push(match c.as_str() {
                    // a reference: the type, then the number; what is joined is a text until it is told otherwise
                    "Ссылка" | "Регистратор" => format!("CAST(substr(r.\"{c}\", 1, 16) || unhex(printf('%08X', n.k)) || substr(r.\"{c}\", 21) AS BLOB)"),
                    "Дата" | "Период" => format!("r.\"{c}\" + n.k * {step}"),
                    "Товар" => { join += " JOIN g a ON a.b = r.\"Товар\" JOIN g b ON b.n = (a.n * (1 + n.k % 13) + n.k * 7919) % 20000"; "b.b".into() }
                    "Контрагент" => { join += " JOIN k c ON c.b = r.\"Контрагент\" JOIN k e ON e.n = (c.n + n.k * 1009) % 3000"; "e.b".into() }
                    "Номер" => "printf('%09d', CAST(r.\"Номер\" AS INTEGER) + n.k * 500)".into(),
                    c => format!("r.\"{c}\""),
                }) }
                sql(&format!("CREATE TEMP TABLE one AS SELECT * FROM \"{table}\""));
                sql(&format!("INSERT INTO \"{table}\"({}) SELECT {} FROM (WITH RECURSIVE x(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM x WHERE k < {copies} - 1) SELECT k FROM x) n CROSS JOIN temp.one r{join}", cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","), from.join(",")));
                sql("DROP TABLE temp.one");
            }
        }
        i.db.commit().unwrap();
        println!("rows: {:.0} s", sec(t));
    }
    let t = std::time::Instant::now();
    let i = open();
    println!("indexes: {:.0} s", sec(t));
    let t = std::time::Instant::now();
    i.db.begin().unwrap();
    if !ready { for o in i.cfg.objects.iter().filter(|o| o.kind == registr::meta::Kind::Accum) { registr::db::totals(&i.db, o, true).unwrap() } }
    i.db.commit().unwrap();
    println!("totals: {:.0} s", sec(t));
    let n = registr::ui::query(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Реализация.Товары КАК Т").unwrap().rows[0][0].text();
    drop(i);
    println!("{n} lines, {:.2} GB", std::fs::metadata(&file).unwrap().len() as f64 / 1e9);

    let forget = || { let _ = std::process::Command::new("sync").status(); std::fs::write("/proc/sys/vm/drop_caches", "3").is_ok() };
    println!("cold: {}", forget());
    let t = std::time::Instant::now();
    drop(open());
    println!("{:<44}{:>8.2} s", "open the base", sec(t));
    let report = |i: &Interp, name: &str, variant: &str, unit: Option<(Unit, i64)>| {
        let r = Report::open(i, i.cfg.objects.iter().position(|o| o.kind.ru() == "Отчет" && o.name == name).unwrap()).unwrap().unwrap();
        let mut s = r.setup(i, variant).unwrap();
        if s.span.is_some() { s.span = Some(match unit { Some((u, y)) => Span::of(u, registr::value::make_date(y, 5, 5, 0, 0, 0)), None => Span::dates(registr::value::make_date(2023, 1, 1, 0, 0, 0), registr::value::make_date(2025, 12, 31, 23, 59, 59)) }) }
        r.compose(i, &s).unwrap_or_else(|x| panic!("{name}: {}", x.text)).data().rows.len()
    };
    let list = |i: &Interp, name: &str| registr::ui::list(i, i.cfg.objects.iter().position(|o| o.name == name).unwrap()).unwrap().rows.len();
    let q = |i: &Interp, t: &str| registr::ui::query(i, t).unwrap().rows.len();
    type Work<'a> = Box<dyn Fn(&Interp) -> usize + 'a>;
    let k = std::cell::Cell::new(0);
    let work: Vec<(&str, Work)> = vec![
        ("list of documents", Box::new(|i| list(i, "Реализация"))),
        ("list of goods", Box::new(|i| list(i, "Товары"))),
        ("post a sale", Box::new(|i| { k.set(k.get() + 1); i.call_export("Торговля.Продать", vec![Value::int(k.get())]).unwrap(); 1 })),
        ("document by its number", Box::new(|i| q(i, "ВЫБРАТЬ Д.Ссылка ИЗ Документ.Реализация КАК Д ГДЕ Д.Номер = \"000012345\""))),
        ("a word among goods", Box::new(|i| q(i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование ПОДОБНО \"%номер 777%\""))),
        ("documents of a client", Box::new(|i| q(i, "ВЫБРАТЬ Д.Ссылка ИЗ Документ.Реализация КАК Д ГДЕ Д.Контрагент.Наименование = \"Клиент 77\""))),
        ("a word among comments of documents", Box::new(|i| q(i, "ВЫБРАТЬ Д.Ссылка ИЗ Документ.Реализация КАК Д ГДЕ Д.Комментарий ПОДОБНО \"%срочно%\""))),
        ("report: stock", Box::new(|i| report(i, "ОстаткиТоваров", "ПоТоварам", None))),
        ("report: debts, a month", Box::new(|i| report(i, "РасчетыСКонтрагентами", "Основной", Some((Unit::Month, 2025))))),
        ("report: sales by goods, a month", Box::new(|i| report(i, "АнализПродаж", "ПоТоварам", Some((Unit::Month, 2025))))),
        ("report: sales by goods, a year", Box::new(|i| report(i, "АнализПродаж", "ПоТоварам", Some((Unit::Year, 2025))))),
        ("report: sales by months, three years", Box::new(|i| report(i, "АнализПродаж", "ПоМесяцам", None))),
        ("report: clients and goods, a month", Box::new(|i| report(i, "АнализПродаж", "ПоПокупателям", Some((Unit::Month, 2025))))),
        ("report: clients and goods, three years", Box::new(|i| report(i, "АнализПродаж", "ПоПокупателям", None))),
        ("query: goods of a year, totals of register", Box::new(|i| q(i, "ВЫБРАТЬ П.Товар, П.СуммаОборот ИЗ РегистрНакопления.Продажи.Обороты(ДАТАВРЕМЯ(2025,1,1), ДАТАВРЕМЯ(2025,12,31,23,59,59)) КАК П"))),
        ("query: the same from lines of documents", Box::new(|i| q(i, "ВЫБРАТЬ Т.Товар, СУММА(Т.Сумма) КАК С ИЗ Документ.Реализация.Товары КАК Т ГДЕ Т.Ссылка.Дата МЕЖДУ ДАТАВРЕМЯ(2025,1,1) И ДАТАВРЕМЯ(2025,12,31,23,59,59) СГРУППИРОВАТЬ ПО Т.Товар"))),
    ];
    let only = std::env::var("ONLY").unwrap_or_default();
    for (name, f) in work.iter().filter(|w| w.0.contains(&only)) {
        forget();
        let i = open();
        let t = std::time::Instant::now();
        let n = f(&i);
        let cold = sec(t);
        let again = (0..3).map(|_| { let t = std::time::Instant::now(); f(&i); sec(t) }).fold(f64::MAX, f64::min);
        println!("{name:<44}{cold:>8.2} s cold {again:>8.3} s again {n:>7} rows");
    }
    // it takes as much disk again
    if rows <= 3_000_000 && keep.is_none() {
        let t = std::time::Instant::now();
        registr::keep::save(file.to_str().unwrap(), d.join("copy.db").to_str().unwrap()).unwrap();
        println!("{:<44}{:>8.2} s", "a copy, checked", sec(t));
    }
    let mem = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    println!("{}", mem.lines().find(|l| l.starts_with("VmHWM")).unwrap_or_default());
    if keep.is_none() { let _ = std::fs::remove_dir_all(d); }
}

/// A list of a million documents: `cargo test --release --test speed a_long_list -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_long_list() {
    use registr::feed::{Feed, Only, Pick};
    let f = std::env::temp_dir().join(format!("registr-million-{}.db", std::process::id()));
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), f.to_str().unwrap()).unwrap();
    let mark = |n: &str| i.cfg.objects.iter().find(|o| o.name == n).unwrap().uuid.iter().map(|b| format!("{b:02x}")).collect::<String>();
    i.db.batch(&"BEGIN; WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 2000) INSERT INTO \"Справочник_Контрагенты\"(\"Ссылка\", \"Код\", \"Наименование\", \"ПометкаУдаления\") SELECT CAST(x'WHO' || printf('%016d', k) AS BLOB), printf('%06d', k), 'Клиент ' || k, 0 FROM n;
        WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 1000000) INSERT INTO \"Документ_Оплата\"(\"Ссылка\", \"Номер\", \"Дата\", \"Проведен\", \"ПометкаУдаления\", \"Контрагент\", \"Сумма\") SELECT CAST(x'DOC' || randomblob(16) AS BLOB), printf('%09d', k), 63800000000 + k * 60, 1, 0, CAST(x'WHO' || printf('%016d', k * 7919 % 2000 + 1) AS BLOB), CAST(k * 37 % 100000 AS TEXT) FROM n; COMMIT;".replace("WHO", &mark("Контрагенты")).replace("DOC", &mark("Оплата"))).unwrap();
    let m = i.cfg.objects.iter().position(|o| o.name == "Оплата").unwrap();
    let time = |what: &str, w: &mut dyn FnMut() -> usize| { let t = std::time::Instant::now(); let n = w(); println!("{what:<44}{:>9.1} ms  {n}", t.elapsed().as_secs_f64() * 1000.0) };
    let mut l = None;
    time("open", &mut || { l = Some(Feed::open(&i, m).unwrap()); let f = l.as_ref().unwrap(); f.line(&i, 0).unwrap(); f.count });
    let mut l = l.unwrap();
    for k in [500_000, 999_950] { time(&format!("row {k}"), &mut || { l.line(&i, k).unwrap(); 1 }); }
    let id = l.ids(&i, 700_000, 1).unwrap()[0];
    time("the place of a row", &mut || l.place(&i, id).unwrap().unwrap());
    for c in ["Номер", "Контрагент", "Сумма", "ВидОплаты", "Комментарий"] { let n = l.fields.iter().position(|f| f.name == c).unwrap(); l.ask.sort = (n, false); l.read(&i).unwrap(); for k in [0, 500_000] { time(&format!("by {c}, row {k}"), &mut || { l.line(&i, k).unwrap(); 1 }); } }
    l.ask.sort = (0, true);
    let who = l.fields.iter().position(|f| f.name == "Контрагент").unwrap();
    let v = { l.read(&i).unwrap(); let (p, n) = l.line(&i, 0).unwrap().unwrap(); p[n].values[who].clone() };
    l.ask.only.push(Only { field: who, value: v, text: String::new() });
    time("of one client", &mut || { l.read(&i).unwrap(); l.line(&i, 0).unwrap(); l.count });
    l.ask.only.clear();
    l.ask.span = Some((63_830_000_000, 63_832_678_400));
    time("of a month", &mut || { l.read(&i).unwrap(); l.line(&i, 0).unwrap(); l.count });
    l.ask.span = None;
    l.ask.find = "клиент 77".into();
    time("a text", &mut || { l.read(&i).unwrap(); l.line(&i, 0).unwrap(); l.count });
    l.ask.find.clear();
    l.read(&i).unwrap();
    time("the total of all", &mut || l.sums(&i, &Pick { all: true, ..Pick::default() }).unwrap().len());
    drop((l, i));
    if std::env::var_os("REGISTR_KEEP").is_some() { println!("{}", f.display()); return }
    for x in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{}{x}", f.display())); }
}
