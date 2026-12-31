//! Business processes on their maps: `tests/route` has one with every kind of point, one that is a part of it, and one that goes round.
use registr::interp::Interp;
use registr::value::Value;
use std::path::Path;

fn root() -> std::path::PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/route") }
/// An empty base: in memory, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn base() -> Interp {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let s = format!("route_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Interp::open(&root(), &format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" })).unwrap();
    }
    Interp::open(&root(), ":memory:").unwrap()
}
fn call(i: &Interp, f: &str, a: Vec<Value>) -> Result<Value, String> { i.call_export(&format!("Путь.{f}"), a).map_err(|x| x.to_string()) }
fn text(i: &Interp, f: &str, a: Vec<Value>) -> String { let v = call(i, f, a).unwrap(); i.text(&v).unwrap().replace('\u{a0}', "") }
fn start(i: &Interp, sum: i64, debt: bool) -> Value { call(i, "Начать", vec![Value::int(sum), Value::Bool(debt)]).unwrap() }
fn open(i: &Interp, p: &Value) -> String { text(i, "Открытые", vec![p.clone()]) }
fn done(i: &Interp, name: &str) { call(i, "Выполнить_", vec![Value::str(name), Value::str("да")]).unwrap_or_else(|x| panic!("{name}: {x}")); }
/// Names of points: passed with counts, open, waiting.
fn stand(i: &Interp, p: &Value) -> String {
    let Value::Ref(m, id) = p else { panic!() };
    let (r, s) = (i.route(*m).unwrap().0, i.way_of(*m, id).unwrap());
    let n = |k: &usize| r.points[*k].name.clone();
    format!("{}|{}|{}", s.passed.iter().map(|p| if p.1 > 1 { format!("{}{}", n(&p.0), p.1) } else { n(&p.0) }).collect::<Vec<_>>().join(" "), s.open.iter().map(n).collect::<Vec<_>>().join(" "), s.waits.iter().map(n).collect::<Vec<_>>().join(" "))
}
fn index(i: &Interp, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.kind == registr::meta::Kind::Process && o.name == name).unwrap() }

#[test]
fn a_map_is_read_and_its_points_are_values() {
    let i = base();
    assert_eq!(text(&i, "Точки", vec![]), "Проверить цену,Проверить,Проверьте цену,Да,14,Да,Нет");
    let (r, _) = i.route(index(&i, "Продажа")).unwrap();
    assert_eq!((r.points.len(), r.lines.len(), r.faults()), (14, 17, vec![]));
    // what is wrong is said of the point
    let mut bad = r.clone();
    bad.lines.retain(|l| r.points[l.to].name != "Кассир" && r.points[l.from].name != "Собрать");
    let f: Vec<String> = bad.faults().into_iter().map(|f| f.1).collect();
    assert_eq!(f, ["Из точки «Собрать груз» нет выхода", "В точке «В долг?» не у каждого ответа есть линия", "К точке «Принять деньги» не ведёт ни одна линия"]);
}
#[test]
fn a_process_goes_by_every_kind_of_point() {
    let i = base();
    let p = start(&i, 5000, false);
    assert_eq!(open(&i, &p), "Проверьте цену");
    assert_eq!(text(&i, "Проверка", vec![Value::str("")]), "Нет Проверить цену Алиев");
    assert_eq!(text(&i, "Проверка", vec![Value::str("да")]), "Да Проверить цену Алиев");
    done(&i, "Проверьте цену");
    assert_eq!((open(&i, &p).as_str(), stand(&i, &p).as_str()), ("Согласие директора", "Старт Проверить Много|Директор|"));
    // the point refuses: nothing is changed
    assert!(call(&i, "Выполнить_", vec![Value::str("Согласие директора")]).unwrap_err().contains("Не удалось выполнить"));
    assert_eq!(open(&i, &p), "Согласие директора");
    done(&i, "Согласие директора");
    assert_eq!(open(&i, &p), "Выписать счёт; Собрать 1; Собрать 2");
    done(&i, "Собрать 1");
    // one of two tasks: the point is not over
    assert_eq!(stand(&i, &p).split('|').skip(1).collect::<Vec<_>>(), ["Собрать Счет", ""]);
    done(&i, "Собрать 2");
    assert!(stand(&i, &p).ends_with("|Счет|Слияние"), "{}", stand(&i, &p));
    done(&i, "Выписать счёт");
    assert!(stand(&i, &p).ends_with("|Кассир|Слияние"));
    done(&i, "Принять деньги");
    // the process inside has a task that leads it and one of its own
    assert_eq!(open(&i, &p), "Контроль качества; Посмотреть товар");
    assert_eq!(text(&i, "Итог", vec![p.clone()]), "Проверить Провести|Да Нет 1");
    done(&i, "Посмотреть товар");
    assert_eq!((open(&i, &p).as_str(), text(&i, "Итог", vec![p.clone()]).as_str()), ("", "Проверить Провести Конец|Да Да 1"));
    assert!(stand(&i, &p).ends_with("Завершение||"), "{}", stand(&i, &p));
}
#[test]
fn a_branch_led_aside_does_not_hold_the_join() {
    let i = base();
    // no director, and no cashier: the bill goes to the join at once
    let p = start(&i, 1, true);
    for t in ["Проверьте цену", "Выписать счёт", "Собрать 1", "Собрать 2"] { done(&i, t) }
    // the process inside had nothing to do and was over at once
    assert_eq!((open(&i, &p).as_str(), text(&i, "Итог", vec![p]).as_str()), ("", "Проверить Провести Конец|Да Да 1"));
}
#[test]
fn a_choice_leads_back() {
    let i = base();
    let p = start(&i, 5, true);
    for _ in 0..2 { for t in ["Проверьте цену", "Собрать 1", "Собрать 2", "Выписать счёт", "Посмотреть товар"] { done(&i, t) } }
    assert_eq!((open(&i, &p).as_str(), text(&i, "Итог", vec![p.clone()]).as_str()), ("", "Проверить Провести Проверить Провести Конец|Да Да 2"));
    assert!(stand(&i, &p).contains("Проверить2") && stand(&i, &p).contains("Слияние2"), "{}", stand(&i, &p));
}
#[test]
fn what_cannot_go_on_leaves_nothing_behind() {
    let i = base();
    assert!(call(&i, "Начать", vec![Value::int(-1)]).unwrap_err().contains("Старт отменён"));
    assert!(call(&i, "Круг", vec![]).unwrap_err().contains("по кругу"));
    let p = start(&i, 5, true);
    assert!(text(&i, "Итог", vec![p.clone()]).contains("Да Нет"));
    assert_eq!(i.query("ВЫБРАТЬ П.Ссылка ИЗ БизнесПроцесс.Продажа КАК П ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ К.Ссылка ИЗ БизнесПроцесс.Круг КАК К", &std::rc::Rc::new(registr::objects::Obj::Struct(Default::default()))).unwrap()[0].rows.len(), 1);
}
#[test]
fn a_line_bends_round_blocks() {
    let (a, below, right, above) = ([0, 0, 100, 60], [200, 160, 300, 220], [200, 0, 300, 60], [0, -200, 100, -140]);
    let f = |b, port, into| registr::route::bend(a, port, b, into, (false, false));
    assert_eq!(f(below, 4, 2), [[50, 60], [50, 110], [250, 110], [250, 160]]);
    assert_eq!(f(right, 3, 1), [[100, 30], [200, 30]]);
    assert_eq!(f(below, 3, 2), [[100, 30], [250, 30], [250, 160]]);
    // back to a block above: round its side, and into it from the top
    assert_eq!(f(above, 4, 2), [[50, 60], [50, 80], [120, 80], [120, -220], [50, -220], [50, -200]]);
    assert_eq!(registr::route::bend([0, 0, 240, 14], 4, [150, 100, 250, 160], 2, (true, false)), [[200, 14], [200, 100]]);
}
