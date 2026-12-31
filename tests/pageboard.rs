//! Pages of blocks: rights and access restrictions of the user, broken sources, limits, a page kept in the base, moved to a file and into the configuration.
use registr::interp::Interp;
use registr::pageboard::{Block, Data, From, Loader, Origin, Page, Press, TIME, What};
use registr::report::{Span, Unit};
use registr::users::Login;
use registr::value::{Value, now, parse_date};
use std::fs::{create_dir_all, read_to_string, write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
fn base(of: &str) -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("pageboard_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join(of), &dir);
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    let at = dir.join("base.db").to_string_lossy().into();
    Base { dir, at }
}
impl Base { fn open(&self, name: &str) -> Interp { Interp::open_as(&self.dir, &self.at, Login::Name { name: name.into(), password: String::new() }).unwrap() } }
fn block(what: What, q: &str) -> Block { Block { from: From::Query(q.into()), compare: false, ..Block::new(what) } }
fn day(t: &str) -> i64 { parse_date(t).unwrap() }
fn data(i: &Interp, b: &Block) -> Result<Data, String> { i.block_data(b, Span::of(Unit::Day, now()), TIME).map_err(|x| x.to_string()) }
fn names(d: Result<Data, String>) -> Vec<String> { match d { Ok(Data::Lines(l)) => l.rows.into_iter().map(|r| r.cells[0].clone()).collect(), x => panic!("{x:?}") } }
const GOODS: &str = "ВЫБРАТЬ Т.Ссылка КАК Товар, Т.Цена КАК Цена ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Цена";
/// Goods for 5, 7 and 20: a storekeeper sees those cheaper than 10.
fn goods() -> Base {
    let b = base("tests/rights");
    // the configuration has no file of its own
    write(b.dir.join("Configuration.xml"), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\">\n\t<Configuration>\n\t\t<ChildObjects>\n\t\t\t<Role>Администратор</Role>\n\t\t</ChildObjects>\n\t</Configuration>\n</MetaDataObject>\n").unwrap();
    // what the storekeeper reads he also sees in a window: without that a page shows nothing of it
    let f = b.dir.join("Roles/Кладовщик/Ext/Rights.xml");
    write(&f, read_to_string(&f).unwrap().replace("<name>Catalog.Товары</name>", "<name>Catalog.Товары</name><right><name>View</name><value>true</value></right>")).unwrap();
    let i = b.open("");
    i.call_export("Код.Пуск", vec![Value::str("Для Каждого Ц Из Новый Структура(\"А, Б, В\", 5, 7, 20) Цикл Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = \"Товар \" + Ц.Значение; Т.Цена = Ц.Значение; Т.Записать(); КонецЦикла; Р = 1")]).unwrap();
    i.add_user("Главный", "", &["Администратор"]).unwrap();
    i.add_user("Петр", "", &["Кладовщик"]).unwrap();
    b
}

#[test]
fn a_block_shows_what_its_user_may_see() {
    let b = goods();
    let (all, few) = (b.open("Главный"), b.open("Петр"));
    let mut x = block(What::List, GOODS);
    assert_eq!(names(data(&all, &x)), ["Товар 5", "Товар 7", "Товар 20"]);
    assert_eq!(names(data(&few, &x)), ["Товар 5", "Товар 7"]);
    x.what = What::Rank;
    assert_eq!(names(data(&all, &x)), ["Товар 20", "Товар 7", "Товар 5"]);
    let Ok(Data::Lines(l)) = data(&few, &x) else { panic!() };
    assert!(l.rows[0].link.is_some() && l.right == [false, true], "{l:?}");
    let sum = block(What::Number, "ВЫБРАТЬ СУММА(Т.Цена) КАК Сумма ИЗ Справочник.Товары КАК Т");
    assert_eq!(data(&all, &sum), Ok(Data::Number(Some(32.into()), None)));
    assert_eq!(data(&few, &sum), Ok(Data::Number(Some(12.into()), None)));
    x.what = What::Chart;
    let Ok(Data::Chart(c)) = data(&few, &x) else { panic!() };
    assert_eq!((c.points.as_slice(), c.series[0].values.as_slice()), (&["Товар 5".to_string(), "Товар 7".into()][..], &[Some(5.into()), Some(7.into())][..]));
    // where there are no rights, there are words and no data; a press leads nowhere
    let secret = data(&few, &block(What::Number, "ВЫБРАТЬ К.Значение КАК Число ИЗ Константа.Секрет КАК К")).unwrap_err();
    assert!(!secret.is_empty());
    assert!(all.goes(&Press::New("Справочник.Товары".into())).is_some() && few.goes(&Press::New("Справочник.Товары".into())).is_none());
    assert!(few.goes(&Press::List("Справочник.Товары".into())).is_some() && few.goes(&Press::List("Справочник.Нет".into())).is_none());
    // a user may not keep pages
    assert!(few.keep_board("", &Page { name: "Моя".into(), ..Default::default() }).is_err() && few.boards().unwrap().is_empty());
}
#[test]
fn a_broken_source_says_what_is_wrong() {
    let b = goods();
    let i = b.open("Главный");
    for (what, q) in [(What::Number, "ВЫБРАТЬ"), (What::Number, "ВЫБРАТЬ Т.Нет КАК А ИЗ Справочник.Товары КАК Т"), (What::Number, "ВЫБРАТЬ \"слово\" КАК А"), (What::Chart, "ВЫБРАТЬ 1 КАК А"), (What::Rank, "ВЫБРАТЬ 1 КАК А ИЗ Справочник.НетТакого КАК Т"), (What::List, "УДАЛИТЬ ИЗ Справочник.Товары"), (What::Map, ";")] {
        let r = data(&i, &block(what, q));
        assert!(r.as_ref().is_err_and(|x| !x.is_empty()), "{q}: {r:?}");
    }
    let r = data(&i, &Block { from: From::Report("НетТакого".into(), String::new()), ..Block::new(What::Chart) });
    assert_eq!(r, Err("Отчёта «НетТакого» нет в конфигурации".into()));
    assert_eq!(data(&i, &Block::new(What::Chart)), Ok(Data::None));
    // nothing is written by it, the base works on
    assert_eq!(names(data(&i, &block(What::List, GOODS))).len(), 3);
}
#[test]
fn rows_and_time_have_limits() {
    let b = goods();
    let i = b.open("Главный");
    let ten = (0..10).map(|n| format!("ВЫБРАТЬ {n} КАК Н")).collect::<Vec<_>>().join(" ОБЪЕДИНИТЬ ВСЕ ");
    let q = |k: usize| format!("ВЫБРАТЬ \"строка\" КАК Имя, А0.Н КАК Число ИЗ {}", (0..k).map(|n| format!("({ten}) КАК А{n}")).collect::<Vec<_>>().join(", "));
    let Ok(Data::Lines(l)) = data(&i, &block(What::List, &q(4))) else { panic!() };
    assert_eq!((l.rows.len(), l.more), (1000, true));
    let began = Instant::now();
    let r = i.block_data(&block(What::Number, &format!("ВЫБРАТЬ СУММА(В.Число) КАК А ИЗ ({}) КАК В", q(9))), Span::of(Unit::Day, now()), Duration::from_millis(300));
    assert!(r.as_ref().is_err_and(|x| x.to_string().contains("не успели")), "{r:?}");
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    assert_eq!(names(data(&i, &block(What::List, GOODS))).len(), 3);
}
#[test]
fn a_page_is_kept_and_goes_to_another_base() {
    let b = goods();
    let (i, few) = (b.open("Главный"), b.open("Петр"));
    let mut p = Page { name: "ru='Склад';uz='Ombor'".into(), unit: Unit::Month, ..Default::default() };
    p.blocks = vec![Block { title: "Товары \"лучшие\"\n".into(), width: 8, press: Press::Row, look: "Круговая".into(), ..block(What::Chart, GOODS) }, Block { text: "# Привет\n&<>".into(), roles: vec!["Администратор".into()], ..Block::new(What::Text) }, Block { buttons: vec![registr::pageboard::Button { title: "Новый".into(), press: Press::New("Справочник.Товары".into()) }], ..Block::new(What::Buttons) }];
    // through a text, as through a file
    assert_eq!(Page::read(&p.write()).unwrap(), p);
    assert!(i.keep_board("", &Page::default()).is_err());
    let key = i.keep_board("", &p).unwrap();
    let v = i.boards().unwrap();
    assert_eq!((v.len(), &v[0].key, v[0].origin, v[0].page.as_ref()), (1, &key, Origin::Base, Ok(&p)));
    assert_eq!(i.said(&p.name), "Склад");
    assert_eq!((i.say_so(&p.name, "Мой 'склад'"), i.say_so("Склад", "Другой")), ("ru='Мой ''склад''';uz='Ombor'".into(), "Другой".into()));
    assert_eq!(i.said("ru='Мой ''склад''';uz='Ombor'"), "Мой 'склад'");
    // blocks of other roles are not in the page of the user
    assert_eq!(few.boards().unwrap()[0].page.as_ref().unwrap().blocks.len(), 2);
    p.roles = vec!["Менеджер".into()];
    i.keep_board(&key, &p).unwrap();
    assert!(few.boards().unwrap().is_empty() && i.boards().unwrap().len() == 1);
    // into the configuration: a common template; the page of the base goes, that of the configuration stays
    p.roles.clear();
    let name = i.board_to_config(&key, &p).unwrap();
    assert_eq!(name, "Registr_Страница_Склад");
    i.drop_board(&key).unwrap();
    assert!(read_to_string(b.dir.join("Configuration.xml")).is_ok_and(|t| t.contains("<CommonTemplate>Registr_Страница_Склад</CommonTemplate>")));
    let again = b.open("Главный");
    let v = again.boards().unwrap();
    assert_eq!((v.len(), &*v[0].key, v[0].origin, v[0].page.as_ref()), (1, &*name, Origin::Config, Ok(&p)));
    // changed in the base, then as it came
    let own = Page { name: "Мой склад".into(), ..p.clone() };
    again.keep_board(&name, &own).unwrap();
    assert_eq!(again.boards().unwrap().iter().map(|k| (k.origin, k.page.clone().unwrap().name)).collect::<Vec<_>>(), [(Origin::Changed, "Мой склад".into())]);
    again.drop_board(&name).unwrap();
    assert_eq!(again.boards().unwrap()[0].page.as_ref(), Ok(&p));
    // a broken template is seen by the administrator, with words
    write(b.dir.join(format!("CommonTemplates/{name}/Ext/Template.txt")), "{\"registr\":\"page\"").unwrap();
    assert!(b.open("Главный").boards().unwrap()[0].page.is_err() && b.open("Петр").boards().unwrap().is_empty());
}
#[test]
fn a_foreign_text_is_no_page() {
    let one = |b: &str| format!("{{\"registr\":\"page\",\"version\":1,\"name\":\"А\",\"blocks\":[{b}]}}");
    for (t, want) in [("", "не читается"), ("привет", "не читается"), ("{\"a\":1}", "Это не страница"), ("[1]", "Это не страница"), ("{\"registr\":\"page\",\"version\":2,\"blocks\":[]}", "другой версии"), ("{\"registr\":\"page\",\"version\":1}", "blocks"),
        (&*one("5"), "блок 1"), (&*one("{\"kind\":\"video\",\"width\":3}"), "video"), (&*one("{\"kind\":\"text\",\"width\":5}"), "ширина"), (&*one("{\"kind\":\"text\",\"width\":3},{\"kind\":\"list\",\"width\":3,\"title\":7}"), "блок 2"), (&*one("{\"kind\":\"list\",\"width\":3,\"press\":\"x\"}"), "press")] {
        let r = Page::read(t);
        assert!(r.as_ref().is_err_and(|x| x.contains(want)), "{t}: {r:?}");
    }
    let deep = "[".repeat(100_000);
    assert!(Page::read(&deep).is_err() && Page::read(&one(&format!("{{\"kind\":\"text\",\"width\":3,\"text\":{deep}"))).is_err());
}

const TRADE: &str = include_str!("shared/trade.bsl");
/// The page of the example over a base with a few sales.
#[test]
fn the_page_of_the_example_works() {
    let b = base("examples/savdo");
    let f = b.dir.join("CommonModules/Торговля/Ext/Module.bsl");
    write(&f, read_to_string(&f).unwrap() + TRADE).unwrap();
    let i = b.open("");
    i.call_export("Торговля.ЗаполнитьПример", vec![Value::Date(day("20260315120000"))]).unwrap();
    let v = i.boards().unwrap();
    let p = v[0].page.as_ref().unwrap();
    assert_eq!((v.len(), v[0].origin, i.said(&p.name)), (1, Origin::Config, "Рабочее место руководителя".into()));
    let s = Span::of(Unit::Day, day("20260315120000"));
    let all: Vec<Data> = p.blocks.iter().map(|b| i.block_data(b, s, TIME).unwrap_or_else(|x| panic!("{}: {x}", b.title))).collect();
    // two sales today for 300, one yesterday for 200
    assert_eq!(all[1..5], [Data::Number(Some(300.into()), Some(200.into())), Data::Number(Some(2.into()), Some(1.into())), Data::Number(Some(150.into()), Some(100.into())), Data::Number(Some(850.into()), Some(600.into()))]);
    let Data::Chart(c) = &all[5] else { panic!() };
    assert_eq!((c.points.len(), c.time, c.series[0].values.last().copied().flatten()), (7, true, Some(300.into())));
    let Data::Lines(l) = &all[6] else { panic!() };
    assert_eq!((l.rows.len(), &*l.rows[0].cells[0], l.rows[0].link.is_some()), (3, "Чай", true));
    let Data::Lines(l) = &all[7] else { panic!() };
    assert_eq!((&*l.rows[0].cells[0], l.right.as_slice()), ("ООО «Нур»", &[false, false, true][..]));
    for k in &p.blocks[0].buttons { assert!(i.goes(&k.press).is_some(), "{}", k.title) }
    // the same numbers through a report, and in a thread of its own; what was asked before is thrown away
    let from = From::Report("АнализПродаж".into(), String::new());
    let month = Span::of(Unit::Month, day("20260315120000"));
    let r = i.block_data(&Block { from: from.clone(), ..Block::new(What::Chart) }, month, TIME).unwrap();
    assert!(matches!(&r, Data::Chart(c) if !c.points.is_empty()), "{r:?}");
    let mut x = Loader::start(&b.dir, &b.at, Login::Pass(i.pass()), || {});
    x.ask(p.blocks[1].clone(), month);
    x.forget();
    let n = x.ask(p.blocks[1].clone(), s);
    let began = Instant::now();
    let got = loop { if let Some((k, d)) = x.take() { if k == n { break d } } assert!(began.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(5)) };
    assert_eq!(got, Ok(all[1].clone()));
}
