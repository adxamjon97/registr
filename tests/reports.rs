//! A report as a person works with it: what is chosen, how it is kept, and the thread that composes.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::report::{Cond, Drill, Item, Key, Made, Maker, Plain, Report, Setup, Sort, Span, Unit};
use registr::chart::Chart;
use registr::sheet::Data;
use registr::value::{Value, make_date};
use std::path::{Path, PathBuf};

fn cfg() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms") }
fn base(at: &str) -> Interp { let i = Interp::open(&cfg(), at).unwrap(); i.call_export("Начало.Заполнить", vec![]).unwrap(); i }
fn open(i: &Interp) -> Report { Report::open(i, i.cfg.objects.iter().position(|o| o.name == "АнализПродаж").unwrap()).unwrap().unwrap() }
fn lines(d: &Data) -> Vec<String> { d.rows.iter().map(|r| r.cells.values().map(|c| c.text.replace('\u{a0}', "")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("|")).filter(|t| !t.is_empty()).collect() }
fn made(i: &Interp, r: &Report, s: &Setup) -> Vec<String> { lines(&r.compose(i, s).unwrap_or_else(|x| panic!("{}", x.text)).data()) }

#[test]
fn what_is_chosen_changes_the_report() {
    let i = base(":memory:");
    let r = open(&i);
    assert_eq!(r.variants[0], ("Основной".into(), "По клиентам".into()));
    let mut s = r.setup(&i, "Основной").unwrap();
    assert_eq!(s.span.unwrap().text(), "2025 год");
    assert_eq!(s.groups.as_ref().unwrap().iter().map(|g| g.path.as_str()).collect::<Vec<_>>(), ["Клиент", ""]);
    assert_eq!(s.fields.iter().map(|f| r.title_of(&f.path)).collect::<Vec<_>>(), ["Клиент", "Заказ", "Показатели", "Доля, %"]);
    // as the variant is
    assert_eq!(made(&i, &r, &s)[4..], ["ООО «Восток»|4,00|6000,00|66,67", "Заказ 000003 от 03.05.2025 10:00:00|3,00|4500,00|50", "Заказ 000001 от 01.05.2025 10:00:00|1,00|1500,00|16,67", "ИП Каримов|2,00|3000,00|33,33", "Заказ 000002 от 02.05.2025 10:00:00|2,00|3000,00|33,33", "Итого|6,00|9000,00|100"]);
    // one group less, another one in its place, a field less, another order
    s.groups = Some(vec![Item { path: "Клиент".into(), on: true }, Item { path: String::new(), on: false }, Item { path: "Товар".into(), on: true }]);
    s.fields[3].on = false;
    s.order = vec![Sort { path: "Сумма".into(), on: true, down: false }];
    assert_eq!(made(&i, &r, &s)[4..], ["ИП Каримов|2,00|3000,00", "Кольцо|2,00|3000,00", "ООО «Восток»|4,00|6000,00", "Кольцо|4,00|6000,00", "Итого|6,00|9000,00"]);
    // one day, one client
    s.span = Some(Span::of(Unit::Day, make_date(2025, 5, 3, 0, 0, 0)));
    assert_eq!(made(&i, &r, &s)[4..], ["ООО «Восток»|3,00|4500,00", "Кольцо|3,00|4500,00", "Итого|3,00|4500,00"]);
    s.span = Some(Span::of(Unit::Year, make_date(2025, 5, 3, 0, 0, 0)));
    assert_eq!(r.type_of(&i, "Клиент").refs, [i.cfg.objects.iter().position(|o| o.name == "Клиенты").unwrap()]);
    let k = registr::ui::query(&i, "ВЫБРАТЬ К.Ссылка ИЗ Справочник.Клиенты КАК К ГДЕ К.Наименование = \"ИП Каримов\"").unwrap().rows[0][0].clone();
    s.filter[0] = Cond { path: "Клиент".into(), on: true, how: "Равно".into(), value: Plain::of(&k) };
    let one = made(&i, &r, &s);
    assert_eq!(one[1..], ["Параметры: Период: 01.01.2025 - 31.12.2025", "Отбор: Клиент Равно \"ИП Каримов\"", "Клиент|Показатели", "Товар|Количество|Сумма", "ИП Каримов|2,00|3000,00", "Кольцо|2,00|3000,00", "Итого|2,00|3000,00"]);
    // the file gives the same back, and the same report
    let t = s.write(&i.cfg);
    let day = make_date(2026, 12, 24, 0, 0, 0);
    assert_eq!(r.read(&i, &t, day, day).unwrap(), s);
    // a period with the day of the last visit in it goes on with today
    let may = make_date(2025, 5, 3, 0, 0, 0);
    assert_eq!(r.read(&i, &t, day, may).unwrap().span.unwrap().text(), "2026 год");
    // a filter that is on without a value filters nothing
    s.filter[0].value = Plain::None;
    assert_eq!(made(&i, &r, &s).last().unwrap(), "Итого|6,00|9000,00");
    // a table keeps its structure; what the schema has no more is left out
    assert!(r.setup(&i, "Таблица").unwrap().groups.is_none());
    let old = r.read(&i, "variant\tСписок\nauto\t0\nfield\tНетТакого\t1\nfield\tТовар\t1\nfilter\tНет\t1\tРавно\ts1\norder\tСумма\t1\t1\n", day, day).unwrap();
    assert_eq!((old.auto, old.variant.as_str(), old.fields.len(), old.filter.len()), (false, "Список", 1, 0));
}
#[test]
fn periods_go_back_and_forth() {
    let day = make_date(2026, 12, 24, 15, 0, 0);
    let t = |u: Unit, by: i64| Span::of(u, day).step(by).text();
    assert_eq!([t(Unit::Day, 0).as_str(), &t(Unit::Day, -1), &t(Unit::Day, 1), &t(Unit::Month, 1), &t(Unit::Quarter, -1), &t(Unit::Year, -1)], ["25.12.2026, пт", "23.12.2026, ср", "25.12.2026, пт", "Январь 2027", "3 квартал 2026", "2025 год"]);
    assert_eq!(Span::of(Unit::Day, day).text(), "24.12.2026, чт");
    assert_eq!(Span::of(Unit::Week, day).text(), "21.12.2026 – 27.12.2026");
    let free = Span::dates(make_date(2026, 12, 1, 0, 0, 0), make_date(2026, 12, 10, 23, 59, 59));
    assert_eq!((free.unit, free.step(-1).text().as_str()), (Unit::Free, "21.11.2026 – 30.11.2026"));
    assert_eq!(Span::of(Unit::Month, day).turn(Unit::Day, day).text(), "24.12.2026, чт");
    assert_eq!(Span::of(Unit::Month, day).step(-1).turn(Unit::Day, day).text(), "01.11.2026, вс");
}
#[test]
fn a_new_order_stops_the_one_before() {
    let dir = std::env::temp_dir().join(format!("registr-reports-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = dir.join("base.db");
    let i = base(at.to_str().unwrap());
    let r = open(&i);
    let s = r.setup(&i, "Основной").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut m = Maker::start(&cfg(), at.to_str().unwrap(), move || { let _ = tx.send(()); });
    let wait = |m: &mut Maker| -> Made { loop { rx.recv_timeout(std::time::Duration::from_secs(20)).expect("made"); if let Some(x) = m.take() { return x } } };
    // many orders at once: only the last one comes
    for k in 1..=12 { let mut s = s.clone(); s.span = Some(Span::of(Unit::Month, make_date(2025, k, 1, 0, 0, 0))); m.order(r.meta, s) }
    let mut may = s.clone();
    may.span = Some(Span::of(Unit::Month, make_date(2025, 5, 1, 0, 0, 0)));
    m.order(r.meta, may.clone());
    assert!(m.busy());
    let x = wait(&mut m);
    assert_eq!(x.setup, may);
    let (page, _) = x.page.unwrap_or_else(|x| panic!("{x}"));
    assert_eq!(page.fixed, 5);
    let d = page.data();
    assert_eq!(lines(&d).last().unwrap(), "Итого|6,00|9000,00|100");
    assert_eq!(d.rows.iter().map(|r| r.level).collect::<Vec<_>>()[5..], [Some(0), Some(1), Some(1), Some(0), Some(1), None]);
    assert!(matches!(d.rows[6].cells[&0].details, Some(Value::Ref(..))));
    // it goes on after a stop, and sees what was written since
    m.cancel();
    assert!(!m.busy());
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    m.order(r.meta, s);
    assert_eq!(lines(&wait(&mut m).page.unwrap_or_else(|x| panic!("{x}")).0.data()).last().unwrap(), "Итого|12,00|18000,00|100");
    drop((m, i));
    let _ = std::fs::remove_dir_all(dir);
}

/// Two orders more: a chain in May and two products in July.
fn more(i: &Interp) { i.call_export("Начало.ЕщеЗаказы", vec![]).unwrap_or_else(|x| panic!("{}", x.text)); }
fn word(i: &Interp, k: &Key) -> String { k.iter().map(|(p, v)| format!("{p}={}", if let Plain::Date(d) = v { registr::value::date_text(*d, "MM.yyyy") } else { i.text(&v.value()).unwrap() })).collect::<Vec<_>>().join(" ") }
fn drill(i: &Interp, r: &Report, s: &Setup, k: &[Key], sum: &str) -> Drill { r.drill(i, s, k, sum).unwrap_or_else(|x| panic!("{}", x.text)) }
fn told(d: &Drill) -> Vec<String> { d.docs.iter().map(|d| format!("{}|{}|{}|{}|{}", d.title, registr::value::date_text(d.date.unwrap_or(0), "dd.MM"), d.note, d.detail, d.sum.normalize())).collect() }
fn number(v: &Option<Value>) -> registr::Decimal { if let Some(Value::Num(n)) = v { *n } else { panic!("no number") } }

#[test]
fn numbers_know_their_groups() {
    let i = base(":memory:");
    more(&i);
    let r = open(&i);
    let keys = |variant: &str| -> Vec<String> { let s = r.setup(&i, variant).unwrap(); let d = r.compose(&i, &s).unwrap_or_else(|x| panic!("{}", x.text)).data(); d.rows.iter().map(|r| r.cells.values().map(|c| c.key.as_ref().map_or("-".into(), |k| word(&i, k))).collect::<Vec<_>>().join("|")).filter(|t| t.contains('=')).collect() };
    // four numbers and the title; neither records nor the total have one
    let client = |n: &str| vec![format!("клиент={n}"); 4].join("|");
    assert_eq!(keys("Основной"), [client("ИП Каримов"), client("ООО «Восток»")]);
    // the row, then the column; the total of a row has only its own; where there is no number there is no key
    assert_eq!(keys("Таблица"), ["клиент=ИП Каримов|клиент=ИП Каримов товар=Кольцо|клиент=ИП Каримов товар=Кольцо|клиент=ИП Каримов товар=Цепь|клиент=ИП Каримов товар=Цепь|клиент=ИП Каримов|клиент=ИП Каримов", "клиент=ООО «Восток»|клиент=ООО «Восток» товар=Кольцо|клиент=ООО «Восток» товар=Кольцо|-|-|клиент=ООО «Восток»|клиент=ООО «Восток»"]);
    // one key for the cells of a row, also behind the thread
    let d = r.compose(&i, &r.setup(&i, "МесяцыИТовары").unwrap()).unwrap_or_else(|x| panic!("{}", x.text)).data();
    let row = d.rows.iter().find(|r| r.level == Some(1)).unwrap();
    let k: Vec<_> = row.cells.values().map(|c| c.key.clone().unwrap()).collect();
    assert_eq!((k.len(), word(&i, &k[0]).as_str()), (3, "период=05.2025 товар=Кольцо"));
    assert!(k.iter().all(|x| std::rc::Rc::ptr_eq(x, &k[0])));
}
#[test]
fn a_report_offers_a_chart() {
    let i = base(":memory:");
    more(&i);
    let r = open(&i);
    let of = |variant: &str| { let p = r.compose(&i, &r.setup(&i, variant).unwrap()).unwrap_or_else(|x| panic!("{}", x.text)); let auto = p.auto.clone(); (auto, p.data().rows.iter().find_map(|r| r.chart.clone())) };
    let show = |c: &Chart| c.series.iter().map(|s| format!("{}|{}|{}|{}|{}", s.name, s.own, s.sum, word(&i, &s.key), s.values.iter().map(|v| v.map_or("-".into(), |v| v.normalize().to_string())).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
    // the chart of the schema: June is there without sales
    let (auto, own) = of("ПоМесяцам");
    let c = own.expect("a chart of the schema");
    assert!(auto.is_none());
    assert_eq!((c.points.join(","), c.sums.join(","), c.time), ("май 2025,июнь 2025,июль 2025".into(), "Сумма,Количество".into(), true));
    assert_eq!(c.keys.iter().map(|k| word(&i, k)).collect::<Vec<_>>(), ["период=05.2025", "период=06.2025", "период=07.2025"]);
    let want = ["Кольцо, Сумма|Кольцо|0|товар=Кольцо|9000 - 1500", "Кольцо, Количество|Кольцо|1|товар=Кольцо|6 - 1", "Цепь, Сумма|Цепь|0|товар=Цепь|4801 - 7201.5", "Цепь, Количество|Цепь|1|товар=Цепь|2 - 3"];
    assert_eq!(show(&c), want);
    // groups under each other give the same chart, and the document has none
    let (auto, own) = of("МесяцыИТовары");
    let a = auto.expect("a chart of its own");
    assert!(own.is_none());
    assert_eq!((&a.points, &a.sums, &a.keys, a.time, show(&a)), (&c.points, &c.sums, &c.keys, true, show(&c)));
    // records are no series; one group: a series for each resource
    let a = of("Основной").0.expect("a chart");
    assert_eq!((a.points.join(","), a.time, a.sums.join(",")), ("ИП Каримов,ООО «Восток»".into(), false, "Количество,Сумма,Доля, %".into()));
    assert_eq!(show(&a)[..2], ["Количество||0||8 4", "Сумма||1||16502.5 6000"]);
    // a cross table is not a chain of groups; no data, no chart
    assert!(of("Таблица").0.is_none());
    let mut s = r.setup(&i, "МесяцыИТовары").unwrap();
    s.span = Some(Span::of(Unit::Year, make_date(2030, 1, 1, 0, 0, 0)));
    assert!(r.compose(&i, &s).unwrap_or_else(|x| panic!("{}", x.text)).auto.is_none());
}
#[test]
fn documents_behind_a_number() {
    let i = base(":memory:");
    more(&i);
    let r = open(&i);
    // every number of every variant is the sum of its documents
    for v in ["Основной", "Таблица", "Список", "ПоМесяцам", "МесяцыИТовары"] {
        let s = r.setup(&i, v).unwrap();
        let d = r.compose(&i, &s).unwrap_or_else(|x| panic!("{}", x.text)).data();
        let heads: Vec<String> = (0..12).map(|c| d.rows.iter().take_while(|r| r.level.is_none()).filter_map(|r| r.cells.get(&c)).map(|c| c.text.clone()).filter(|t| !t.is_empty()).last().unwrap_or_default()).collect();
        let mut n = 0;
        for (c, x) in d.rows.iter().flat_map(|r| &r.cells) {
            let (Some(k), Some(Value::Num(_)), true) = (&x.key, &x.value, ["Сумма", "Количество", "Доля, %"].contains(&heads[*c].as_str())) else { continue };
            let f = drill(&i, &r, &s, &[(**k).clone()], &heads[*c]);
            let near = |a: registr::Decimal, b: registr::Decimal| (a - b).abs() < registr::Decimal::new(1, 9);
            assert!(near(f.total, number(&x.value)) && near(f.docs.iter().map(|d| d.sum).sum(), f.total) && f.count == f.docs.len(), "{v}, {}, {}: {f:?}", word(&i, k), heads[*c]);
            assert!(f.docs.iter().all(|d| matches!(d.link, Plain::Ref(..))), "{f:?}");
            n += 1;
        }
        assert!(n > 0 || v == "Список", "{v}");
    }
    let s = r.setup(&i, "ПоМесяцам").unwrap();
    let c = r.compose(&i, &s).unwrap_or_else(|x| panic!("{}", x.text)).data().rows.iter().find_map(|r| r.chart.clone()).unwrap();
    let key = |p: usize, s: usize| -> Key { c.keys[p].iter().chain(&c.series[s].key).cloned().collect() };
    // a point and a series; by the path of the resource, too
    assert_eq!(told(&drill(&i, &r, &s, &[key(0, 0)], "Сумма")), ["Заказ 000001|01.05|ООО «Восток»|Кольцо, 1|1500", "Заказ 000002|02.05|ИП Каримов|Кольцо, 2|3000", "Заказ 000003|03.05|ООО «Восток»|Кольцо, 3|4500"]);
    assert_eq!(told(&drill(&i, &r, &s, &[key(2, 2)], "количество")), ["Заказ 000005|20.07|ИП Каримов|Цепь, 3|3"]);
    // several numbers together; one document has two of them
    let d = drill(&i, &r, &s, &[key(0, 2), key(2, 0), key(2, 2)], "Сумма");
    assert_eq!((d.total.normalize().to_string(), d.count, told(&d)), ("13502.5".into(), 2, vec!["Заказ 000004|20.05|ИП Каримов|Цепь, 2|4801".into(), "Заказ 000005|20.07|ИП Каримов|Кольцо, 1; Цепь, 3|8701.5".into()]));
    // the whole report, a month without sales, the choice of the person
    assert_eq!(drill(&i, &r, &s, &[], "Сумма").count, 5);
    assert_eq!(drill(&i, &r, &s, &[key(1, 0)], "Сумма"), Drill::default());
    let mut may = s.clone();
    may.span = Some(Span::of(Unit::Day, make_date(2025, 5, 2, 0, 0, 0)));
    assert_eq!(told(&drill(&i, &r, &may, &[key(0, 0)], "Сумма")), ["Заказ 000002|02.05|ИП Каримов|Кольцо, 2|3000"]);
    assert!(r.drill(&i, &s, &[], "Прибыль").unwrap_err().text.contains("«Прибыль»"));
}
#[test]
fn a_breakdown_beside_the_window() {
    let dir = std::env::temp_dir().join(format!("registr-drill-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = dir.join("base.db");
    let i = base(at.to_str().unwrap());
    let r = open(&i);
    let s = r.setup(&i, "МесяцыИТовары").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut m = Maker::start(&cfg(), at.to_str().unwrap(), move || { let _ = tx.send(()); });
    let next = || rx.recv_timeout(std::time::Duration::from_secs(20)).expect("made");
    m.order(r.meta, s.clone());
    let page = loop { next(); if let Some(x) = m.take() { break x.page.unwrap_or_else(|x| panic!("{x}")).0 } };
    assert_eq!(page.auto.as_ref().map(|c| c.points.len()), Some(1));
    let k = page.data().rows.iter().find(|r| r.level == Some(1)).and_then(|r| r.cells.values().next_back()).and_then(|c| c.key.clone()).unwrap();
    // only the last question is answered
    for t in ["Сумма", "Количество"] { m.drill(r.meta, s.clone(), vec![(*k).clone()], t) }
    assert!(m.drilling() && !m.busy());
    let x = loop { next(); if let Some(x) = m.take_drill() { break x } };
    assert_eq!((x.sum.as_str(), x.keys.len(), m.drilling()), ("Количество", 1, false));
    let d = x.drill.unwrap_or_else(|x| panic!("{x}"));
    assert_eq!((d.total.normalize().to_string().as_str(), d.count), ("6", 3));
    // an error comes as a text
    m.drill(r.meta, s.clone(), vec![], "Прибыль");
    let x = loop { next(); if let Some(x) = m.take_drill() { break x } };
    assert!(x.drill.unwrap_err().contains("«Прибыль»"));
    // a new report gives the question up; one that is asked while it is made waits for it
    m.drill(r.meta, s.clone(), vec![], "Сумма");
    m.order(r.meta, s.clone());
    assert!(!m.drilling());
    loop { next(); if m.take().is_some() { break } }
    assert!(m.take_drill().is_none());
    m.order(r.meta, s.clone());
    m.drill(r.meta, s, vec![], "Сумма");
    let (mut made, mut found) = (false, false);
    while !made || !found { next(); made |= m.take().is_some(); found |= m.take_drill().is_some_and(|x| x.drill.is_ok_and(|d| d.count == 3)) }
    drop((m, i));
    let _ = std::fs::remove_dir_all(dir);
}

/// A configuration of tests with a report of one query beside it. A group with `^` is by its hierarchy.
fn probe(name: &str, root: &str, query: &str, fields: &str, set: &str) -> PathBuf {
    fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap().path(); let to = b.join(e.file_name().unwrap()); if e.is_dir() { copy(&e, &to) } else { std::fs::copy(&e, &to).unwrap(); } } }
    const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
    let dir = std::env::temp_dir().join(format!("registr-probe-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(root), &dir);
    let at = dir.join("Reports/Проба/Templates");
    std::fs::create_dir_all(at.join("Схема/Ext")).unwrap();
    std::fs::write(dir.join("Reports/Проба.xml"), format!("<MetaDataObject {NS}><Report uuid=\"5b0c7f1a-3c52-4f0e-9d5e-6a1f3a7b9c11\"><Properties><Name>Проба</Name><MainDataCompositionSchema>Report.Проба.Template.Схема</MainDataCompositionSchema></Properties><ChildObjects><Template>Схема</Template></ChildObjects></Report></MetaDataObject>")).unwrap();
    std::fs::write(at.join("Схема.xml"), format!("<MetaDataObject {NS}><Template uuid=\"7d1f2c5e-8b1a-4c62-a0d4-2f9f4be1a212\"><Properties><Name>Схема</Name><TemplateType>DataCompositionSchema</TemplateType></Properties></Template></MetaDataObject>")).unwrap();
    let pick = |f: &str| format!("<item xsi:type=\"SelectedItemField\"><field>{f}</field></item>");
    let group = |f: &str, inner: &str| format!("<item xsi:type=\"StructureItemGroup\"><groupItems><item xsi:type=\"GroupItemField\"><field>{}</field><groupType>{}</groupType></item></groupItems><selection><item xsi:type=\"SelectedItemAuto\"/></selection>{inner}</item>", f.trim_end_matches('^'), if f.ends_with('^') { "Hierarchy" } else { "Items" });
    let groups = set.split(',').rev().fold(String::new(), |t, f| group(f, &t));
    let field = |f: &str| { let (n, role) = f.split_once(':').unwrap_or((f, "")); format!("<field xsi:type=\"DataSetFieldField\"><dataPath>{n}</dataPath><field>{n}</field>{}</field>", match role { "" => String::new(), "period" => "<role><periodNumber>1</periodNumber><periodType>Main</periodType></role>".into(), r => format!("<role><balance>true</balance><balanceType>{r}</balanceType></role>") }) };
    std::fs::write(at.join("Схема/Ext/Template.xml"), format!("<DataCompositionSchema {NS}><dataSet xsi:type=\"DataSetQuery\"><name>Н</name>{}<query>{query}</query></dataSet><totalField><dataPath>Х</dataPath><expression>Сумма(Х)</expression></totalField><settingsVariant><name>Основной</name><settings><selection>{}{}</selection>{groups}</settings></settingsVariant></DataCompositionSchema>", fields.split(',').map(field).collect::<String>(), set.split(',').map(|f| pick(f.trim_end_matches('^'))).collect::<String>(), pick("Х"))).unwrap();
    dir
}
fn found(i: &Interp) -> Report { Report::open(i, i.cfg.objects.iter().position(|o| o.name == "Проба").unwrap()).unwrap().unwrap() }
/// Two sales in January and one in February.
fn stock(name: &str, query: &str, fields: &str, set: &str) -> (PathBuf, Interp, Report) {
    let dir = probe(name, "cfg", query, fields, set);
    let m = dir.join("CommonModules/Тест/Ext/Module.bsl");
    let t = std::fs::read_to_string(&m).unwrap();
    std::fs::write(&m, t + bsl_text!(
        r#"
        |
        |Процедура ПродатьПотом() Экспорт
        |  Д = Документы.Продажа.СоздатьДокумент();
        |  Д.Дата = '20260215';
        |  Д.Склад = Справочники.Склады.НайтиПоНаименованию("Главный");
        |  С = Д.Товары.Добавить();
        |  С.Товар = Справочники.Товары.НайтиПоНаименованию("Кольцо");
        |  С.Количество = 3;
        |  Д.Записать(РежимЗаписиДокумента.Проведение);
        |КонецПроцедуры
        |
        "#
    )).unwrap();
    let i = Interp::open(&dir, ":memory:").unwrap();
    i.call_export("Тест.Начать", vec![]).unwrap();
    for (n, c) in [("Кольцо", 2), ("Цепь", 0), ("Кольцо", 1)] { if c > 0 { i.call_export("Тест.Продать", vec![Value::str(n), Value::int(c)]).unwrap_or_else(|x| panic!("{}", x.text)); } }
    i.call_export("Тест.ПродатьПотом", vec![]).unwrap_or_else(|x| panic!("{}", x.text));
    let r = found(&i);
    (dir, i, r)
}
#[test]
fn recorders_are_found_through_the_query() {
    let goods = "Товар,Период:period,Х";
    // the last word: `-`, no number has documents; `?`, some do
    for (name, query, fields, set, want) in [
        ("turnovers", "ВЫБРАТЬ О.Товар КАК Товар, О.Период КАК Период, О.КоличествоОборот КАК Х ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О", goods, "Период,Товар", ""),
        ("records", "ВЫБРАТЬ О.Товар КАК Товар, О.Количество КАК Х ИЗ РегистрНакопления.Остатки КАК О ГДЕ О.ВидДвижения = ЗНАЧЕНИЕ(ВидДвиженияНакопления.Расход)", "Товар,Х", "Товар", ""),
        ("balance", "ВЫБРАТЬ О.Товар КАК Товар, О.Склад КАК Склад, О.КоличествоОстаток КАК Х ИЗ РегистрНакопления.Остатки.Остатки(ДАТАВРЕМЯ(2026, 2, 1)) КАК О", "Товар,Склад,Х", "Товар", ""),
        ("opening", "ВЫБРАТЬ О.Товар КАК Товар, О.КоличествоНачальныйОстаток КАК Х ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(ДАТАВРЕМЯ(2026, 2, 1), , Авто) КАК О", "Товар,Х:OpeningBalance", "Товар", ""),
        ("closing", "ВЫБРАТЬ О.Товар КАК Товар, О.ПериодМесяц КАК Период, О.КоличествоКонечныйОстаток КАК Х ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(, , Авто) КАК О", "Товар,Период:period,Х:ClosingBalance", "Товар", ""),
        ("nested", "ВЫБРАТЬ О.Товар КАК Товар, СУММА(О.КоличествоОборот) КАК Х ПОМЕСТИТЬ ВТ ИЗ РегистрНакопления.Остатки.Обороты(, , , ) КАК О СГРУППИРОВАТЬ ПО О.Товар; ВЫБРАТЬ Т.Ссылка КАК Товар, СУММА(В.Х) КАК Х ИЗ Справочник.Товары КАК Т ЛЕВОЕ СОЕДИНЕНИЕ (ВЫБРАТЬ ВТ.Товар КАК Товар, ВТ.Х КАК Х ИЗ ВТ КАК ВТ) КАК В ПО В.Товар = Т.Ссылка СГРУППИРОВАТЬ ПО Т.Ссылка", "Товар,Х", "Товар", ""),
        ("union", "ВЫБРАТЬ О.Товар КАК Товар, О.КоличествоПриход КАК Х ИЗ РегистрНакопления.Остатки.Обороты КАК О ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ П.Товар, -П.Количество ИЗ Документ.Продажа.Товары КАК П", "Товар,Х", "Товар", ""),
        // of the first ones nobody knows the document, and a running balance by months is not a sum: the records are given
        ("first", "ВЫБРАТЬ ПЕРВЫЕ 100 О.Товар КАК Товар, О.КоличествоОборот КАК Х ИЗ РегистрНакопления.Остатки.Обороты КАК О", "Товар,Х", "Товар", "-"),
        ("months", "ВЫБРАТЬ О.Товар КАК Товар, О.ПериодМесяц КАК Период, О.КоличествоКонечныйОстаток КАК Х ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(, , Авто) КАК О", "Товар,Период:period,Х:ClosingBalance", "Период,Товар", "?"),
        // a document of the data itself
        ("own", "ВЫБРАТЬ ПЕРВЫЕ 100 О.Товар КАК Товар, О.Регистратор КАК Регистратор, О.Количество КАК Х ИЗ РегистрНакопления.Остатки КАК О", "Товар,Регистратор,Х", "Товар", ""),
    ] {
        let (dir, i, r) = stock(name, query, fields, set);
        let s = r.setup(&i, "Основной").unwrap();
        let d = r.compose(&i, &s).unwrap_or_else(|x| panic!("{name}: {}", x.text)).data();
        let mut seen = 0;
        for x in d.rows.iter().flat_map(|r| r.cells.values()).filter(|c| matches!(c.value, Some(Value::Num(_)))) {
            let Some(k) = &x.key else { continue };
            let f = drill(&i, &r, &s, &[(**k).clone()], "Х");
            assert_eq!(f.total, number(&x.value), "{name}, {}: {f:?}", word(&i, k));
            assert_eq!(f.docs.iter().map(|d| d.sum).sum::<registr::Decimal>(), f.total, "{name}, {}: {f:?}", word(&i, k));
            if want != "?" { assert_eq!(f.docs.iter().all(|d| matches!(d.link, Plain::Ref(..))), want.is_empty(), "{name}, {}: {f:?}", word(&i, k)) }
            seen += 1;
        }
        assert!(seen > 0, "{name}");
        // the first group of a balance: what came and what went, with its place
        if name == "balance" {
            let k = d.rows.iter().find_map(|r| r.cells.get(&1).filter(|c| c.key.is_some()).and_then(|c| c.key.clone())).unwrap();
            assert_eq!(told(&drill(&i, &r, &s, &[(*k).clone()], "Х")), ["Приход 000001|10.01|Главный|Кольцо|10.5", "Продажа 000001|11.01|Главный|Кольцо|-2", "Продажа 000002|11.01|Главный|Кольцо|-1"]);
        }
        drop(i);
        let _ = std::fs::remove_dir_all(dir);
    }
}
#[test]
fn a_breakdown_shows_no_more_than_the_report() {
    let query = "ВЫБРАТЬ О.Товар КАК Товар, О.КоличествоОборот КАК Х ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О";
    let dir = probe("rights", "rights", query, "Товар,Х", "Товар");
    let at = dir.join("base.db");
    for role in ["Менеджер", "Администратор"] { let p = dir.join(format!("Roles/{role}/Ext/Rights.xml")); let t = std::fs::read_to_string(&p).unwrap().replace("</Rights>", "<object><name>Report.Проба</name><right><name>Use</name><value>true</value></right><right><name>View</name><value>true</value></right></object></Rights>"); std::fs::write(&p, t).unwrap() }
    Interp::open(&dir, at.to_str().unwrap()).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    let seen = |name: &str, password: &str| {
        let i = Interp::open_as(&dir, at.to_str().unwrap(), registr::users::Login::Name { name: name.into(), password: password.into() }).unwrap();
        let r = found(&i);
        told(&drill(&i, &r, &r.setup(&i, "Основной").unwrap(), &[], "Х"))
    };
    assert_eq!(seen("Администратор", "Пароль1").len(), 6);
    assert_eq!(seen("Менеджер", ""), ["Накладная 000001|10.01||Стол|10", "Накладная 000003|10.02||Стол|10", "Накладная 000005|10.03||Стол|10"]);
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn entries_and_folders_are_broken_down() {
    // the turnovers of clients, by their folders
    let query = "ВЫБРАТЬ О.Счет КАК Счет, О.Субконто2 КАК Клиент, О.СуммаОборотКт КАК Х ИЗ РегистрБухгалтерии.Проводки.Обороты(, , , Счет.Код = \"62\") КАК О";
    let dir = probe("ledger", "kinds", query, "Счет,Клиент,Х", "Клиент^");
    let m = dir.join("CommonModules/Виды/Ext/Module.bsl");
    let text = std::fs::read_to_string(&m).unwrap();
    std::fs::write(&m, text + bsl_text! {
        |
        |Функция ВПапку() Экспорт
        |  Объект = Справочники.Клиенты.НайтиПоНаименованию("Борис").ПолучитьОбъект();
        |  Объект.Родитель = Справочники.Клиенты.НайтиПоНаименованию("Оптовые");
        |  Объект.Записать();
        |КонецФункции
        |
    }).unwrap();
    let i = Interp::open(&dir, ":memory:").unwrap();
    for f in ["ПроСправочник", "ПроСчета", "ВПапку"] { i.call_export(&format!("Виды.{f}"), vec![]).unwrap_or_else(|x| panic!("{}", x.text)); }
    let r = found(&i);
    let s = r.setup(&i, "Основной").unwrap();
    let p = r.compose(&i, &s).unwrap_or_else(|x| panic!("{}", x.text));
    // folders are no points
    assert_eq!(p.auto.as_ref().map(|c| c.points.join(",")).as_deref(), Some("Борис,Анна"));
    let mut all = vec![];
    for x in p.data().rows.iter().flat_map(|r| r.cells.values()) { if let (Some(k), Some(Value::Num(n))) = (&x.key, &x.value) { let d = drill(&i, &r, &s, &[(**k).clone()], "Х"); assert_eq!(d.total, *n); all.push(format!("{}: {}", word(&i, k), told(&d).join("; "))) } }
    assert_eq!(all, ["клиент=Оптовые: Операция 00005|05.01|62, Борис||150", "клиент=Борис: Операция 00005|05.01|62, Борис||150", "клиент=Анна: Операция 00004|04.01|62, Анна||200"]);
    let _ = std::fs::remove_dir_all(&dir);
}
