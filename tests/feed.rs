//! A list of any length is read by pages, and every way to look at it gives the same rows.
#[path = "shared/gone.rs"]
mod gone;
use andoza::bsl_text;
use registr::feed::{money, Calc, Counter, Feed, Only, Pick, Tally, PAGE};
use registr::interp::Interp;
use registr::value::Value;
use std::path::Path;

const CODE: &str = bsl_text!(
    r#"
    |
    |Процедура ДляСписка() Экспорт
    |  НачатьТранзакцию();
    |  Кто = Новый Массив;
    |  Для Н = 1 По 5 Цикл К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = "Клиент " + (9 - Н); К.Записать(); Кто.Добавить(К.Ссылка); КонецЦикла;
    |  Кто.Добавить(Справочники.Контрагенты.ПустаяСсылка());
    |  Для Н = 1 По 250 Цикл
    |    Д = Документы.Оплата.СоздатьДокумент(); Д.Дата = '20260101' + Цел(Н / 3) * 40000; Д.Контрагент = Кто[Н % 6]; Д.Сумма = (Н * 37) % 100 + 0.5; Д.Записать();
    |  КонецЦикла;
    |  Напитки = Справочники.Товары.СоздатьГруппу(); Напитки.Наименование = "Напитки"; Напитки.Записать();
    |  Соки = Справочники.Товары.СоздатьГруппу(); Соки.Наименование = "Соки"; Соки.Родитель = Напитки.Ссылка; Соки.Записать();
    |  Для Н = 1 По 12 Цикл
    |    Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = "Сок " + Формат(Н, "ЧЦ=2; ЧВН="); Т.Цена = Н; Если Н > 2 Тогда Т.Родитель = Соки.Ссылка; КонецЕсли; Т.Записать();
    |  КонецЦикла;
    |  ЗафиксироватьТранзакцию();
    |КонецПроцедуры
    |
    "#
);
struct Folder(std::path::PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
/// An empty base: in memory, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn base(name: &str) -> (Folder, Interp) { let (d, i) = made(name, |_| {}); i.call_export("Торговля.ДляСписка", vec![]).unwrap(); (d, i) }
fn made(name: &str, change: impl Fn(&Path)) -> (Folder, Interp) {
    let d = Folder(std::env::temp_dir().join(format!("registr-feed-{name}-{}", std::process::id())));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &d.0);
    let m = d.0.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + CODE).unwrap();
    change(&d.0);
    #[allow(unused_mut)]
    let mut address = ":memory:".to_string();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = format!("feed_{name}_{}", std::process::id());
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        address = format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    let i = Interp::open(&d.0, &address).unwrap();
    (d, i)
}
fn feed(i: &Interp, name: &str) -> Feed { Feed::open(i, i.cfg.objects.iter().position(|o| o.name == name).unwrap()).unwrap() }
/// Every row of a column by pages; the place of each row is where it is.
fn walk(i: &Interp, f: &Feed, col: &str) -> Vec<String> {
    let c = f.fields.iter().position(|x| x.name == col).unwrap();
    let all: Vec<_> = (0..f.count).map(|k| { let (p, n) = f.line(i, k).unwrap().unwrap(); (p[n].id, p[n].cells[c].clone()) }).collect();
    assert!(f.line(i, f.count).unwrap().is_none());
    for (k, x) in all.iter().enumerate().step_by(7) { assert_eq!(f.place(i, x.0).unwrap(), Some(k), "{col} {k}"); }
    let ids: std::collections::HashSet<_> = all.iter().map(|x| x.0).collect();
    assert_eq!(ids.len(), f.count);
    all.into_iter().map(|x| x.1).collect()
}
fn col(f: &Feed, n: &str) -> usize { f.fields.iter().position(|x| x.name == n).unwrap() }

#[test]
fn a_long_list_is_read_from_any_place() {
    let (_d, i) = base("long");
    let mut f = feed(&i, "Оплата");
    assert_eq!((f.count, f.count > 2 * PAGE), (250, true));
    let n = walk(&i, &f, "Номер");
    assert!(n.windows(2).all(|w| w[0] > w[1]), "the newest first");
    for c in ["Дата", "Номер", "Контрагент", "Сумма"] { for desc in [false, true] {
        f.ask.sort = (col(&f, c), desc);
        f.read(&i).unwrap();
        let v = walk(&i, &f, c);
        let key = |s: &String| if c == "Сумма" { format!("{s:0>9}") } else if c == "Дата" { format!("{}{}", &s[3..5], s) } else { s.clone() };
        assert!(v.windows(2).all(|w| if desc { key(&w[0]) >= key(&w[1]) } else { key(&w[0]) <= key(&w[1]) }), "{c} {desc}: {v:?}");
    } }
}
#[test]
fn a_list_is_narrowed_and_rows_are_chosen() {
    let (_d, i) = base("narrow");
    let mut f = feed(&i, "Оплата");
    let (who, sum) = (col(&f, "Контрагент"), col(&f, "Сумма"));
    let row = |f: &Feed, k: usize| { let (p, n) = f.line(&i, k).unwrap().unwrap(); (p[n].id, p[n].values[who].clone(), p[n].cells[who].clone(), p[n].values[0].clone()) };
    let k = (0..).find(|k| row(&f, *k).2 == "Клиент 7").unwrap();
    let (id, value, text, day) = row(&f, k);
    f.ask.only.push(Only { field: who, value, text });
    f.read(&i).unwrap();
    assert!(f.count == 42 && walk(&i, &f, "Контрагент").iter().all(|x| x == "Клиент 7"));
    // the chosen rows and their total; all but one
    let mut p = Pick::default();
    p.turn(id);
    let one = f.sums(&i, &p).unwrap();
    assert_eq!((one.len(), one[0].0, p.len(f.count)), (1, sum, 1));
    let m = |v: rust_decimal::Decimal| v.to_string().parse::<f64>().unwrap();
    let n = |s: &str| s.replace([' ', '\u{a0}'], "").replace(',', ".").parse::<f64>().unwrap();
    let (rows, all) = (walk(&i, &f, "Сумма"), Pick { all: true, ..p.clone() });
    assert_eq!((all.len(f.count), f.chosen(&i, &all).unwrap().len()), (41, 41));
    assert_eq!(m(f.sums(&i, &all).unwrap()[0].1) + m(one[0].1), rows.iter().map(|x| n(x)).sum::<f64>());
    // a day, then a period
    f.ask.only = vec![Only { field: 0, value: day.clone(), text: String::new() }];
    f.read(&i).unwrap();
    assert!(f.count >= 1 && f.count < 20 && f.place(&i, id).unwrap().is_some());
    f.ask.only.clear();
    let Value::Date(d) = day else { panic!() };
    f.ask.span = Some((d - 40_000, d - 1));
    f.read(&i).unwrap();
    assert_eq!((f.count, f.place(&i, id).unwrap()), (3, None));
    (f.ask.span, f.ask.find) = (None, "клиент 4".into());
    f.read(&i).unwrap();
    assert_eq!(walk(&i, &f, "Контрагент"), vec!["Клиент 4"; f.count]);
    assert!(f.count > 30 && f.fields[sum].ty.num.is_some());
}
#[test]
fn folders_open_and_a_search_looks_into_all() {
    let (_d, i) = base("folders");
    let mut f = feed(&i, "Товары");
    assert!(f.tree);
    assert_eq!(walk(&i, &f, "Наименование"), ["Напитки", "Сок 01", "Сок 02"]);
    for n in ["Соки", "Сок 03"] {
        let (p, k) = f.line(&i, 0).unwrap().unwrap();
        assert!(p[k].folder);
        f.ask.folder = Some(p[k].id);
        f.read(&i).unwrap();
        assert_eq!(walk(&i, &f, "Наименование")[0], n);
    }
    assert_eq!(f.path(&i, f.ask.folder.unwrap()).unwrap().into_iter().map(|x| x.1).collect::<Vec<_>>(), ["Напитки", "Соки"]);
    f.ask.find = "сок 0".into();
    f.read(&i).unwrap();
    assert_eq!(walk(&i, &f, "Наименование").len(), 9);
    let paths: Vec<String> = f.line(&i, 0).unwrap().unwrap().0.iter().map(|l| l.path.clone()).collect();
    assert_eq!((paths[0].as_str(), paths[8].as_str()), ("", "Напитки / Соки"));
}

// ---- filters, totals and the column of the person
const MORE: &str = bsl_text!(
    r#"
    |
    |Процедура ДляИтогов() Экспорт
    |  Для Н = 1 По 60 Цикл
    |    Д = Документы.Оплата.СоздатьДокумент(); Д.Дата = '20260101' + Н * 86400; Д.Сумма = Н + 0.25; Д.Количество = Н % 4; Д.Цена = 10.005; Д.Оплачен = Н % 2 = 0; Д.ПометкаУдаления = Н % 20 = 0;
    |    Д.ВидОплаты = Перечисления.ВидыОплаты.ОтПокупателя; Д.Записать();
    |    Если Н % 3 = 0 И Не Д.ПометкаУдаления Тогда К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = "К" + Н; К.Записать(); Д.Контрагент = К.Ссылка; Д.Записать(РежимЗаписиДокумента.Проведение); КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |
    "#
);
fn wide(name: &str) -> (Folder, Interp) {
    let (d, i) = made(name, |d| {
        let m = d.join("CommonModules/Торговля/Ext/Module.bsl");
        std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + MORE).unwrap();
        let x = d.join("Documents/Оплата.xml");
        let field = |n: usize, name: &str, ty: &str| format!("<Attribute uuid=\"00000000-0000-4000-8000-0000000000{n:02}\"><Properties><Name>{name}</Name><Type>{ty}</Type></Properties></Attribute>");
        let num = |f| format!("<v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>15</v8:Digits><v8:FractionDigits>{f}</v8:FractionDigits><v8:AllowedSign>Any</v8:AllowedSign></v8:NumberQualifiers>");
        let more = field(1, "Оплачен", "<v8:Type>xs:boolean</v8:Type>") + &field(2, "Количество", &num(0)) + &field(3, "Цена", &num(3));
        std::fs::write(&x, std::fs::read_to_string(&x).unwrap().replacen("<ChildObjects>", &format!("<ChildObjects>{more}"), 1)).unwrap();
    });
    i.call_export("Торговля.ДляИтогов", vec![]).unwrap();
    (d, i)
}
fn sums(f: &Feed, t: &Tally) -> Vec<(String, String)> { t.sums.iter().map(|(k, v)| (f.fields[*k].name.clone(), v.normalize().to_string())).collect() }
fn num(t: &str) -> Value { Value::Num(t.parse().unwrap()) }
fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|x| (x.0.into(), x.1.into())).collect() }

#[test]
fn a_name_says_whether_numbers_are_added_up() {
    for n in ["Сумма", "СуммаДокумента", "Количество", "Остаток", "ВесБрутто", "СуммаПоКурсу", "Miqdor", "TotalAmount"] { assert!(money(n), "{n}") }
    for n in ["Цена", "ЦенаПродажи", "Курс", "СтавкаНДС", "ПроцентСкидки", "Коэффициент", "Код", "Год", "Price", "ExchangeRate", "Narx"] { assert!(!money(n), "{n}") }
}
#[test]
fn totals_are_of_all_the_filtered_rows() {
    let (_d, i) = wide("tally");
    let mut f = feed(&i, "Оплата");
    assert!(f.posts && !f.narrowed());
    // 20, 40 and 60 wait to be deleted: they are rows, and not money
    let all = |i: &Interp, f: &mut Feed| { f.read(i).unwrap(); let t = f.tally(i).unwrap(); assert_eq!(t.count, f.count); t };
    let t = all(&i, &mut f);
    assert_eq!((t.count, t.all, t.marked), (60, 60, 3));
    assert_eq!(sums(&f, &t).into_iter().collect::<std::collections::BTreeSet<_>>(), pairs(&[("Количество", "90"), ("Сумма", "1724.25")]).into_iter().collect());
    // posted, not posted: the marked ones are neither
    f.ask.posted = Some(true);
    let t = all(&i, &mut f);
    assert_eq!((t.count, t.all, t.marked), (19, 60, 0));
    assert!(f.narrowed());
    f.ask.posted = Some(false);
    assert_eq!(all(&i, &mut f).count, 60 - 19 - 3);
    f.ask.posted = None;
    // a flag and a period together
    let paid = col(&f, "Оплачен");
    f.ask.only = vec![Only { field: paid, value: Value::Bool(true), text: "Да".into() }];
    assert_eq!(all(&i, &mut f).count, 30);
    f.ask.only[0].value = Value::Bool(false);
    let t = all(&i, &mut f);
    assert_eq!((t.count, t.marked), (30, 0));
    let from = registr::value::make_date(2026, 1, 11, 0, 0, 0);
    f.ask.span = Some((from, from + 5 * 86400 - 1));
    let t = all(&i, &mut f);
    // the 10th to the 14th, odd ones: 11 and 13
    assert_eq!((t.count, sums(&f, &t).contains(&("Сумма".into(), "24.5".into()))), (2, true));
    // the person wants no total of a sum and one of a price
    f.said.insert("сумма".into(), false);
    f.said.insert("цена".into(), true);
    let t = f.tally(&i).unwrap();
    let s = sums(&f, &t);
    assert!(s.contains(&("Цена".into(), "20.01".into())) && !s.iter().any(|x| x.0 == "Сумма"), "{s:?}");
}
#[test]
fn a_column_is_made_of_two_others() {
    let (_d, i) = wide("calc");
    let mut f = feed(&i, "Оплата");
    let had = f.fields.len();
    let make = |name: &str, a: &str, op, b: &str| Some(Calc { name: name.into(), a: a.into(), op, b: b.into() });
    f.count_by(make("Стоимость", "количество", '×', "цена"));
    f.read(&i).unwrap();
    assert_eq!((f.fields.len(), f.count), (had + 1, 60));
    // 3 × 10.005 = 30.015 is rounded away from zero
    let c = had;
    f.ask.sort = (c, true);
    f.read(&i).unwrap();
    let first = f.line(&i, 0).unwrap().unwrap().0;
    assert!(first[0].values[c].eq(&num("30.02")));
    assert_eq!(f.place(&i, first[0].id).unwrap(), Some(0));
    let v = walk(&i, &f, "Стоимость");
    assert_eq!((&*v[0], &*v[59]), (&*v[14], &*v[45]));
    // the total is of what is seen, not of what was multiplied: 15 × (10.01 + 20.01 + 30.02), less the marked, which are 0
    let t = f.tally(&i).unwrap();
    assert!(sums(&f, &t).contains(&("Стоимость".into(), "900.6".into())), "{:?}", sums(&f, &t));
    // nothing is divided by zero, and a quotient has no total until it is asked for
    f.count_by(make("", "сумма", '÷', "количество"));
    f.ask.sort = (c, false);
    f.read(&i).unwrap();
    assert!(f.fields.len() == had + 1 && f.line(&i, 0).unwrap().unwrap().0[0].values[c].eq(&num("0")) && !f.adds(c));
    f.count_by(make("Разница", "сумма", '−', "количество"));
    f.read(&i).unwrap();
    assert!(sums(&f, &f.tally(&i).unwrap()).contains(&("Разница".into(), "1634.25".into())));
    // columns that are not numbers, or are not there
    f.count_by(make("X", "сумма", '+', "контрагент"));
    assert_eq!((f.fields.len(), f.ask.sort.0 < had), (had, true));
    f.read(&i).unwrap();
}
#[test]
fn a_list_is_remembered_for_its_user() {
    let (_d, i) = wide("keep");
    let mut f = feed(&i, "Оплата");
    assert_eq!(f.recall(&i), (false, None));
    let (paid, who) = (col(&f, "Оплачен"), col(&f, "Контрагент"));
    let thing = (0..60).find_map(|k| { let (p, n) = f.line(&i, k).unwrap().unwrap(); Some((p[n].values[who].clone(), p[n].cells[who].clone())).filter(|x| !x.1.is_empty()) }).unwrap();
    f.count_by(Some(Calc { name: "Стоимость".into(), a: "количество".into(), op: '×', b: "цена".into() }));
    f.said.insert("цена".into(), true);
    f.ask.posted = Some(true);
    f.ask.only = vec![Only { field: paid, value: Value::Bool(false), text: "Нет".into() }, Only { field: who, value: thing.0.clone(), text: thing.1.clone() }];
    let span = registr::report::Span::of(registr::report::Unit::Quarter, registr::value::make_date(2026, 2, 15, 0, 0, 0));
    f.keep(&i, Some(span)).unwrap();
    let mut g = feed(&i, "Оплата");
    let (known, s) = g.recall(&i);
    let past = s.map(|s| (s.from, s.to)) == Some((span.from, span.to)) || (span.from..=span.to).contains(&registr::value::now());
    assert!(known && past && g.calc == f.calc && g.adds(col(&g, "Цена")) && g.ask.posted == Some(true));
    let text = |f: &Feed| f.ask.only.iter().map(|o| (o.field, o.text.clone())).collect::<Vec<_>>();
    assert_eq!(text(&g), text(&f));
    // a list of another kind has its own, and nothing is left when nothing is asked
    assert_eq!(feed(&i, "Реализация").recall(&i), (false, None));
    let mut h = feed(&i, "Оплата");
    h.keep(&i, None).unwrap();
    assert_eq!(h.recall(&i), (false, None));
}
#[test]
fn the_list_on_paper_has_its_filters_and_totals() {
    let (_d, i) = wide("paper");
    let mut f = feed(&i, "Оплата");
    f.ask.only = vec![Only { field: col(&f, "Оплачен"), value: Value::Bool(true), text: "Да".into() }];
    f.read(&i).unwrap();
    let t = f.tally(&i).unwrap();
    let ids = f.ids(&i, 0, 10).unwrap();
    let doc = f.sheet(&i, &ids, "Склад на Садовой", None, &t).unwrap();
    let html = registr::sheet_out::html(&registr::sheet::sheet(&doc).unwrap().data.borrow(), "");
    for x in ["Оплачен: Да", "Склад на Садовой", "Итого: 30", "Напечатаны первые 10 строк из 30", "Помеченные на удаление не входят в итоги: 3"] { assert!(html.contains(x), "{x}\n{html}") }
}
/// `REGISTR_BIG=base.db cargo test --release --test feed -- --ignored --nocapture`: a base of examples/savdo with a million payments.
#[test]
#[ignore]
fn how_long_a_million_rows_take() {
    let at = std::env::var("REGISTR_BIG").unwrap();
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &at).unwrap();
    let time = |what: &str, f: &mut dyn FnMut() -> String| { let t = std::time::Instant::now(); let s = f(); println!("{what}: {:.1} ms {s}", t.elapsed().as_secs_f64() * 1000.0) };
    let mut f = feed(&i, "Оплата");
    let who = col(&f, "Контрагент");
    let one = { let (p, n) = f.line(&i, 500).unwrap().unwrap(); (p[n].values[who].clone(), p[n].cells[who].clone()) };
    let day = { let (p, n) = f.line(&i, f.count / 2).unwrap().unwrap(); match p[n].values[0] { Value::Date(d) => d, _ => 0 } };
    for (name, posted, only, span) in [("all", None, false, None), ("not posted", Some(false), false, None), ("one client", None, true, None), ("half a year", None, false, Some((day, day + 180 * 86400)))] {
        f.ask.posted = posted;
        f.ask.only = if only { vec![Only { field: who, value: one.0.clone(), text: one.1.clone() }] } else { vec![] };
        f.ask.span = span;
        time(&format!("{name}: rows"), &mut || { f.read(&i).unwrap(); let _ = f.line(&i, 0).unwrap(); f.count.to_string() });
        time(&format!("{name}: totals"), &mut || format!("{:?}", f.tally(&i).unwrap().sums));
        let n = f.count.saturating_sub(1);
        time(&format!("{name}: a page from the middle"), &mut || { let _ = f.line(&i, n / 2).unwrap(); String::new() });
    }
    (f.ask.posted, f.ask.span) = (None, None);
    f.ask.only.clear();
    f.count_by(Some(Calc { name: String::new(), a: "сумма".into(), op: '×', b: "сумма".into() }));
    f.read(&i).unwrap();
    let mut t = Tally::default();
    time("with a calculated column: totals", &mut || { t = f.tally(&i).unwrap(); String::new() });
    let mut doc = None;
    time("50 000 rows on paper", &mut || { let ids = f.ids(&i, 0, 50_000).unwrap(); doc = Some(f.sheet(&i, &ids, "", None, &t).unwrap()); String::new() });
}
/// The same numbers from a thread with a connection of its own.
#[test]
fn a_counter_counts_beside_the_window() {
    let d = gone::later(std::env::temp_dir().join(format!("registr-feed-counter-{}.db", std::process::id())));
    let _ = std::fs::remove_file(&d);
    let (c, i) = wide("counter");
    drop(i);
    let at = d.to_str().unwrap().to_string();
    let i = Interp::open(&c.0, &at).unwrap();
    i.call_export("Торговля.ДляИтогов", vec![]).unwrap();
    let mut f = feed(&i, "Оплата");
    f.count_by(Some(Calc { name: "Стоимость".into(), a: "количество".into(), op: '×', b: "цена".into() }));
    f.ask.only = vec![Only { field: col(&f, "Оплачен"), value: Value::Bool(false), text: String::new() }];
    f.read(&i).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut c = Counter::start(&at, move || { let _ = tx.send(()); });
    c.order(f.job(&i).unwrap());
    // the first one is not wanted any more
    f.ask.only[0].value = Value::Bool(true);
    f.read(&i).unwrap();
    c.order(f.job(&i).unwrap());
    assert!(c.busy());
    let got = loop { rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap(); if let Some(r) = c.take() { break r.unwrap() } };
    assert_eq!((got.clone(), c.busy()), (f.tally(&i).unwrap(), false));
    assert_eq!((got.count, got.all, got.marked), (30, 60, 3));
    drop((c, i));
    for x in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{at}{x}")); }
}
