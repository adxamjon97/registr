//! What is looked for is found by the index just as without it, and quickly in a large base.
use andoza::bsl_text;
use registr::feed::Feed;
use registr::interp::Interp;
use registr::objects::{Named, Obj};
use registr::value::Value;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

const CODE: &str = bsl_text! {
    |
    |Процедура Завести(Сколько, Разом) Экспорт
    |  Если Разом Тогда НачатьТранзакцию(); КонецЕсли;
    |  Для Н = 1 По Сколько Цикл Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = "Кабель силовой ВВГ " + Формат(Н * 7919, "ЧГ="); Т.Артикул = "АРТ-" + Формат(Н, "ЧГ="); Т.Цена = Н; Т.Записать(); КонецЦикла;
    |  Если Разом Тогда ЗафиксироватьТранзакцию(); КонецЕсли;
    |КонецПроцедуры
    |Процедура Товар(Кто, Имя, Артикул, Цена) Экспорт
    |  Если Кто = Неопределено Тогда Т = Справочники.Товары.СоздатьЭлемент(); Иначе Т = Кто.ПолучитьОбъект(); КонецЕсли;
    |  Т.Наименование = Имя; Т.Артикул = Артикул; Т.Цена = Цена; Т.Записать();
    |КонецПроцедуры
    |Процедура Оплата(Кто, Клиент, Дата, Сумма, Комментарий) Экспорт
    |  Если Кто = Неопределено Тогда Д = Документы.Оплата.СоздатьДокумент(); Иначе Д = Кто.ПолучитьОбъект(); КонецЕсли;
    |  Д.Дата = Дата; Д.Контрагент = Клиент; Д.Сумма = Сумма; Д.Комментарий = Комментарий; Д.Записать();
    |КонецПроцедуры
    |Процедура Клиент(Имя) Экспорт К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = Имя; К.Записать(); КонецПроцедуры
    |Процедура Убрать(Кто) Экспорт Кто.ПолучитьОбъект().Удалить(); КонецПроцедуры
    |
};
struct Folder(std::path::PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
fn shop(name: &str) -> Folder {
    let d = Folder(std::env::temp_dir().join(format!("registr-find-{name}-{}", std::process::id())));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &d.0);
    let m = d.0.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + CODE).unwrap();
    d
}
fn at(i: &Interp, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == name).unwrap() }

/// `FIND_DB=/tmp/find.db ROWS=1000000 cargo test --release --test find speed -- --ignored --nocapture`; the base is kept for the next time.
#[test]
#[ignore]
fn speed_of_search() {
    let d = shop("speed");
    let file = if std::env::var_os("REGISTR_PG").is_some() { address("speed") } else { std::env::var("FIND_DB").unwrap_or_else(|_| d.0.join("base.db").to_string_lossy().into_owned()) };
    let rows: usize = std::env::var("ROWS").ok().and_then(|x| x.parse().ok()).unwrap_or(1_000_000);
    let new = !Path::new(&file).exists();
    let i = Interp::open(&d.0, &file).unwrap();
    if new {
        let u = |n: &str| registr::value::hex(&i.cfg.objects[at(&i, n)].uuid);
        let fill = |t: &str, n: usize, cols: &str| i.db.batch(&format!("INSERT INTO \"{t}\"({}) WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < {n}) SELECT {} FROM n", cols.split(';').map(|c| format!("\"{}\"", c.split_once('=').unwrap().0.trim())).collect::<Vec<_>>().join(","), cols.split(';').map(|c| c.split_once('=').unwrap().1).collect::<Vec<_>>().join(","))).unwrap();
        let pg = i.db.is_pg();
        let pad = |n: usize, x: &str| if pg { format!("lpad(({x})::text, {n}, '0')") } else { format!("printf('%0{n}d', {x})") };
        let num = |x: &str| format!("CAST({x} AS {})", if pg { "numeric" } else { "TEXT" });
        let word = |m: usize| { let c: Vec<String> = [format!("{m} % 31"), format!("{m} / 31 % 31"), format!("{m} / 961 % 31"), format!("{m} / 29791 % 31"), "7 % 29".into()].iter().map(|x| format!("{}(CAST(1072 + CAST(k AS BIGINT) * {x} AS INTEGER))", if pg { "chr" } else { "char" })).collect(); format!("(CASE (CAST(k AS BIGINT) * {m} >> 3) % 8 WHEN 0 THEN 'Кабель' WHEN 1 THEN 'Болт' WHEN 2 THEN 'Лампа' WHEN 3 THEN 'Розетка' WHEN 4 THEN 'Труба' WHEN 5 THEN 'Oʻlçov' WHEN 6 THEN 'Краска' ELSE 'Гвоздь' END || ' ' || {})", c.join(" || ")) };
        let blob = |t: &str, of: &str| if pg { format!("x'{}' || {}", u(t), if of == "0" { format!("x'{}'", "00".repeat(16)) } else { format!("convert_to({}, 'UTF8')", pad(16, of)) }) } else if of == "0" { format!("CAST(x'{}{}' AS BLOB)", u(t), "00".repeat(16)) } else { format!("CAST(x'{}' || {} AS BLOB)", u(t), pad(16, of)) };
        fill("Справочник_Контрагенты", 50_000, &format!("Ссылка={}; Код={}; Наименование='Клиент ' || {}; ИНН={}; Телефон=''; Адрес=''; ПометкаУдаления=FALSE", blob("Контрагенты", "k"), pad(9, "k"), word(7919), pad(12, "k * 7919 % 999999937")));
        fill("Справочник_Товары", rows, &format!("Ссылка={}; Код={}; Наименование={} || ' ' || k; Артикул='АРТ-' || {}; Штрихкод='460' || {}; Цена={}; ПометкаУдаления=FALSE; ЭтоГруппа=FALSE; Родитель={}", blob("Товары", "k"), pad(9, "k"), word(104_729), pad(7, "k * 31 % 9999991"), pad(10, "CAST(k AS BIGINT) * 7919 % 9999999967"), num("k % 9973"), blob("Товары", "0")));
        fill("Документ_Оплата", rows, &format!("Ссылка={}; Номер={}; Дата=63870000000 + k * 60; Контрагент={}; Сумма={}; Комментарий=CASE WHEN k % 5 = 0 THEN {} ELSE '' END; ПометкаУдаления=FALSE; Проведен=FALSE", blob("Оплата", "k"), pad(9, "k"), blob("Контрагенты", "(CAST(k AS BIGINT) * 7919 % 50000 + 1)"), num("k % 99991"), word(31)));
        println!("size: {:.0} MB", std::fs::metadata(&file).map_or(0, |m| m.len()) as f64 / 1e6);
    }
    if i.db.is_pg() { i.db.batch("ANALYZE").unwrap() }
    let t = Instant::now();
    if i.db.find.get() != Some(false) {
        for n in ["Контрагенты", "Товары", "Оплата"] { let mut f = Feed::open(&i, at(&i, n)).unwrap(); f.ask.find = "что угодно".into(); f.read(&i).unwrap(); println!("{n}: {:.0?}", t.elapsed()); assert!(registr::find::wait(std::time::Duration::from_secs(600))); }
        println!("made in {:.0?}, size: {:.0} MB", t.elapsed(), std::fs::metadata(&file).map_or(0, |m| m.len()) as f64 / 1e6);
    }
    // both ways: the index is left out the first time
    for on in [Some(false), None] { i.db.find.set(on); println!("{}", if on.is_some() { "without the index" } else { "with the index" });
    for (what, words) in if let Ok(w) = std::env::var("WORDS") { let w: &'static str = w.leak(); vec![("Товары", w.split(';').collect::<Vec<_>>()), ("Оплата", w.split(';').collect())] } else { vec![("Товары", ["кабель абв", "777777", "арт-0012345", "труба", "вж", "4600000791"].to_vec()), ("Оплата", ["клиент лампа а", "000777777", "777", "клиент", "вж", "краска аб"].to_vec())] } {
        let mut f = Feed::open(&i, at(&i, what)).unwrap();
        for w in words {
            f.ask.find = w.into();
            let t = Instant::now();
            f.read(&i).unwrap();
            f.line(&i, 0).unwrap();
            let first = t.elapsed();
            let t = Instant::now();
            f.line(&i, 100.min(f.count)).unwrap();
            let next = t.elapsed();
            let t = Instant::now();
            f.line(&i, f.count / 2).unwrap();
            println!("{what} «{w}»: {} rows, first page {first:.0?}, next {next:.0?}, middle {:.0?}", f.count, t.elapsed());
        }
    }    }
}
/// The address of a new base: in memory, or with `REGISTR_PG` a new schema.
fn address(name: &str) -> String {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = format!("find_{name}_{}", std::process::id());
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    let _ = name;
    ":memory:".into()
}
struct Dice(u64);
impl Dice {
    fn of(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 20) as usize % n }
    fn text(&mut self, most: usize) -> String {
        const LETTERS: [&str; 24] = ["а", "А", "б", "Б", "в", "ё", "Ё", "ў", "Ў", "қ", "Қ", "oʻ", "Oʻ", "Ş", "ş", "İ", "ß", "Σ", "ς", "1", "2", "-", " ", "%"];
        const ODD: [&str; 7] = ["_", "[", "]", "~", "\\", "\"", "'"];
        (0..self.of(most + 1)).map(|_| if self.of(25) == 0 { ODD[self.of(7)] } else { LETTERS[self.of(24)] }).collect()
    }
}
fn query(i: &Interp, t: &str, p: Vec<(&str, Value)>) -> Vec<String> {
    let p = p.into_iter().map(|(n, value)| Named { name: n.into(), low: n.to_lowercase().into(), value }).collect();
    let mut v: Vec<String> = i.query(t, &Rc::new(Obj::Struct(RefCell::new(p)))).unwrap_or_else(|x| panic!("{t}: {x}")).pop().unwrap().rows.iter().map(|r| r.iter().map(|v| format!("{v:?} ")).collect()).collect();
    v.sort();
    v
}
/// The same with the index and without it.
fn both<T: PartialEq + std::fmt::Debug>(i: &Interp, what: &str, f: impl Fn() -> T) -> T {
    i.db.find.set(Some(false));
    let plain = f();
    i.db.find.set(Some(true));
    assert_eq!(f(), plain, "{what}");
    plain
}
fn refs(i: &Interp, kind: &str) -> Vec<Value> { let p = Rc::new(Obj::Struct(RefCell::new(vec![]))); i.query(&format!("ВЫБРАТЬ Т.Ссылка ИЗ {kind} КАК Т УПОРЯДОЧИТЬ ПО Т.Ссылка"), &p).unwrap().pop().unwrap().rows.into_iter().map(|mut r| r.remove(0)).collect() }

#[test]
fn the_index_changes_no_answer() {
    let d = shop("same");
    let i = Interp::open(&d.0, &address("same")).unwrap();
    let mut x = Dice(0x9E37_79B9_7F4A_7C15);
    let call = |f: &str, a: Vec<Value>| i.call_export(&format!("Торговля.{f}"), a).unwrap_or_else(|e| panic!("{f}: {}", e.text));
    for _ in 0..30 { call("Клиент", vec![Value::str(&x.text(9))]); }
    let who = refs(&i, "Справочник.Контрагенты");
    let day = |x: &mut Dice| Value::Date(63_900_000_000 + x.of(12) as i64 * 40_000);
    let (mut hits, mut seen) = (0, 0);
    for round in 0..4 {
        for _ in 0..130 {
            call("Товар", vec![Value::Undefined, Value::str(&x.text(14)), Value::str(&x.text(5)), Value::int(x.of(30) as i64)]);
            call("Оплата", vec![Value::Undefined, who[x.of(30)].clone(), day(&mut x), Value::int(x.of(30) as i64), Value::str(&x.text(10))]);
        }
        // the index is there from the second round on: rows change, go away and wait to be put into it
        let (goods, pays) = (refs(&i, "Справочник.Товары"), refs(&i, "Документ.Оплата"));
        for k in 0..25 * round {
            call("Товар", vec![goods[k * 3].clone(), Value::str(&x.text(14)), Value::str(""), Value::int(x.of(30) as i64)]);
            call("Оплата", vec![pays[k * 3].clone(), who[x.of(30)].clone(), day(&mut x), Value::int(7), Value::str(&x.text(10))]);
            if k % 5 == 0 { call("Убрать", vec![goods[k * 3 + 1].clone()]); call("Убрать", vec![pays[k * 3 + 1].clone()]); }
        }
        let mut looked: Vec<String> = ["1", "7", "12", "25", "10.11.2025", "а", "абв", "", "0"].map(String::from).to_vec();
        looked.extend((0..40).map(|_| x.text(4)));
        for name in ["Товары", "Оплата"] {
            let mut f = Feed::open(&i, at(&i, name)).unwrap();
            for w in &looked {
                f.ask.find = w.clone();
                let n = both(&i, &format!("{name} «{w}»"), || { let mut f = Feed::open(&i, f.meta).unwrap(); f.ask.find = w.clone(); f.ask.folder = None; f.read(&i).unwrap(); f.ids(&i, 0, f.count).unwrap() }).len();
                (hits, seen) = (hits + n, seen + 1);
            }
        }
        for _ in 0..60 {
            let (a, b) = (x.text(5), x.text(3));
            let mask = match x.of(5) { 0 => format!("{a}%"), 1 => format!("%{a}"), 2 => format!("%{a}%{b}%"), 3 => format!("%{a}_{b}%"), _ => format!("%{a}[{b}1]%") };
            let p = || vec![("М", Value::str(&mask)), ("Кто", who[3].clone()), ("Н", Value::int(7))];
            for t in [
                "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование ПОДОБНО &М",
                "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование ПОДОБНО &М СПЕЦСИМВОЛ \"~\" ИЛИ Т.Цена = &Н И Т.Артикул ПОДОБНО &М",
                "ВЫБРАТЬ Ссылка ИЗ Справочник.Товары ГДЕ НЕ Наименование ПОДОБНО &М И Description ПОДОБНО \"%а%\" И Цена = 7",
                "ВЫБРАТЬ Т.Ссылка, О.Ссылка КАК О ИЗ Документ.Оплата КАК О ЛЕВОЕ СОЕДИНЕНИЕ Справочник.Товары КАК Т ПО Т.Цена = О.Сумма ГДЕ О.Контрагент.Наименование ПОДОБНО &М И (Т.Наименование ПОДОБНО &М ИЛИ О.Комментарий ПОДОБНО &М)",
                "ВЫБРАТЬ О.Ссылка ИЗ Документ.Оплата КАК О ГДЕ О.Комментарий ПОДОБНО &М И О.Контрагент В (&Кто) ИЛИ О.Контрагент.Наименование ПОДОБНО &М И О.Сумма = &Н",
                "ВЫБРАТЬ О.Ссылка ИЗ Документ.Оплата КАК О ГДЕ О.Комментарий ПОДОБНО &М ИЛИ О.Комментарий = \"\"",
                "ВЫБРАТЬ К.Ссылка ИЗ Справочник.Контрагенты КАК К ГДЕ К.Ссылка В (ВЫБРАТЬ О.Контрагент ИЗ Документ.Оплата КАК О ГДЕ О.Комментарий ПОДОБНО &М)",
            ] { hits += both(&i, &format!("{t} «{mask}»"), || query(&i, t, p())).len(); seen += 1 }
            let w = registr::choice::Wish { metas: vec![at(&i, "Товары")], ..Default::default() };
            both(&i, &format!("offer «{a}»"), || i.offer(&w, &a, 500).unwrap().iter().map(|c| c.id).collect::<std::collections::BTreeSet<_>>());
        }
    }
    println!("{hits} rows in {seen} answers");
    assert!(hits > 3 * seen);
    assert_eq!(query(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т", vec![]).len(), refs(&i, "Справочник.Товары").len());
    let n = |t: &str| match i.db.rows(t, &[]).unwrap()[0][0] { registr::db::Sql::Int(n) => n, _ => panic!() };
    assert_eq!(n("SELECT COUNT(*) FROM \"_Поиск\" WHERE \"Готово\" = 1 AND \"Таблица\" IN ('Справочник_Товары', 'Справочник_Контрагенты', 'Документ_Оплата')"), 3);
}

/// Nobody waits for the index of an old base; it lives through a copy and through changes of the configuration.
#[test]
fn a_large_table_gets_its_index_by_itself() {
    if std::env::var_os("REGISTR_PG").is_some() { return }
    let d = shop("itself");
    let (file, copy) = (d.0.join("base.db").to_string_lossy().into_owned(), d.0.join("copy.db").to_string_lossy().into_owned());
    let open = |f: &str| { let i = Interp::open(&d.0, f).unwrap(); i.db.find.set(None); i };
    let state = |i: &Interp, t: &str| i.db.rows("SELECT \"Готово\" FROM \"_Поиск\" WHERE \"Таблица\" = ?1", &[registr::db::Sql::Text(t.into())]).unwrap().pop().map(|r| r[0] == registr::db::Sql::Int(1));
    let find = |i: &Interp, w: &str| { let mut f = Feed::open(i, at(i, "Товары")).unwrap(); f.ask.find = w.into(); f.read(i).unwrap(); f.count };
    let i = open(&file);
    i.call_export("Торговля.Завести", vec![Value::int(500), Value::Bool(true)]).unwrap();
    assert_eq!((find(&i, "ввг 3959500"), state(&i, "Справочник_Товары")), (1, None), "a small table needs none");
    i.call_export("Торговля.Завести", vec![Value::int(20_000), Value::Bool(true)]).unwrap();
    // while the index is being made another writes, and finds what has been written
    let mut n = 0;
    while n < 5 || state(&i, "Справочник_Товары") != Some(true) {
        n += 1;
        i.call_export("Торговля.Товар", vec![Value::Undefined, Value::str(&format!("Новинка {n} года")), Value::str(""), Value::int(1)]).unwrap();
        assert_eq!((find(&i, "новинка"), find(&i, &format!("новинка {n} г"))), (n, 1));
        assert!(n < 5000);
    }
    assert!(registr::find::wait(Duration::from_secs(30)));
    let many = find(&i, "новинка");
    assert_eq!(many, n);
    let some = both(&i, "after it is made", || ["ввг 1583", "силовой ввг 77", "арт-777", "7919"].map(|w| find(&i, w)));
    assert!(some.iter().all(|n| *n > 0), "{some:?}");
    i.db.find.set(None);
    let used = |i: &Interp| i.db.rows("SELECT COUNT(*) FROM zf1 WHERE zf1 MATCH '\"нов\"'", &[]).unwrap()[0][0].clone();
    // a program that knows nothing of us changes the table, and an update that touches no text leaves no trace
    let late = |i: &Interp| i.db.rows("SELECT COUNT(*) FROM zf1_l", &[]).unwrap()[0][0].clone();
    let was = late(&i);
    i.db.batch("UPDATE \"Справочник_Товары\" SET \"ПометкаУдаления\" = 1 - \"ПометкаУдаления\" WHERE \"Код\" < '000000100'").unwrap();
    assert_eq!(late(&i), was);
    i.db.batch("UPDATE \"Справочник_Товары\" SET \"Наименование\" = 'Новинка прошлая' WHERE \"Наименование\" = 'Новинка 1 года'").unwrap();
    assert_eq!((find(&i, "новинка"), find(&i, "новинка 1 г"), find(&i, "прошлая")), (n, 0, 1));
    registr::keep::save(&file, &copy).unwrap();
    let c = open(&copy);
    assert_eq!((state(&c, "Справочник_Товары"), find(&c, "новинка"), used(&c)), (Some(true), n, used(&i)));
    drop((c, i));
    // a field has another name, a table too: the old index goes, a new one is made
    let own = d.0.join("Catalogs/Товары.xml");
    let was = std::fs::read_to_string(&own).unwrap();
    std::fs::write(&own, was.replace("<Name>Артикул</Name>", "<Name>Модель</Name>")).unwrap();
    let i = open(&file);
    assert_eq!((state(&i, "Справочник_Товары"), find(&i, "новинка")), (None, n));
    assert!(registr::find::wait(Duration::from_secs(60)));
    assert_eq!((state(&i, "Справочник_Товары"), find(&i, "новинка"), find(&i, "арт-777")), (Some(true), n, 11));
    let left = i.db.rows("SELECT name FROM sqlite_master WHERE name LIKE 'zf1%'", &[]).unwrap();
    assert!(left.len() < 12, "{left:?}");
}
/// `WRITES=10000 cargo test --release --test find cost -- --ignored --nocapture`: what the index costs those who write.
#[test]
#[ignore]
fn cost_of_writing() {
    let n: i64 = std::env::var("WRITES").ok().and_then(|x| x.parse().ok()).unwrap_or(10_000);
    let make = |name: &str, on: bool| {
        let d = shop(name);
        let to = std::env::var("REGISTR_PG").map_or_else(|_| d.0.join("base.db").to_string_lossy().into_owned(), |_| address(name));
        let i = Interp::open(&d.0, &to).unwrap();
        i.call_export("Торговля.Завести", vec![Value::int(n * 3), Value::Bool(true)]).unwrap();
        i.db.find.set(Some(on));
        let mut f = Feed::open(&i, at(&i, "Товары")).unwrap();
        f.ask.find = "абвгд".into();
        f.read(&i).unwrap();
        (d, i)
    };
    let two = [make("without", false), make("with", true)];
    for whole in [true, false] {
        let mut t = [vec![], vec![]];
        for k in 0..10 { let k = k % 2; let from = Instant::now(); two[k].1.call_export("Торговля.Завести", vec![Value::int(n), Value::Bool(whole)]).unwrap(); t[k].push(from.elapsed().as_secs_f64() * 1e6 / n as f64) }
        for v in &mut t { v.sort_by(f64::total_cmp) }
        println!("{}: without {:.1} µs a row, with {:.1}: {:+.1} %", if whole { "one transaction" } else { "each by itself" }, t[0][2], t[1][2], (t[1][2] / t[0][2] - 1.0) * 100.0);
    }
}
