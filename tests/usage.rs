//! Counts of what people use, and the suggestions made from them: off until it is turned on, only names, each user his own.
use registr::db::Sql;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::usage::{Answer, Event, Part, Place, Suggestion, What};
use registr::users::Login;
use registr::value::{Value, now};
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Base { dir: PathBuf, cfg: &'static str, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn base(cfg: &'static str) -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("usage_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { dir, cfg, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    let at = dir.join("base.db").to_string_lossy().into();
    Base { dir, cfg, at }
}
impl Base {
    fn open(&self, name: &str) -> Interp { Interp::open_as(&Path::new(env!("CARGO_MANIFEST_DIR")).join(self.cfg), &self.at, Login::Name { name: name.into(), password: if name == "Администратор" { "Пароль1".into() } else { String::new() } }).unwrap() }
}
fn meta(i: &Interp, n: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
fn no() -> Rc<Obj> { Rc::new(Obj::Struct(Default::default())) }
/// Whether there is such a table at all.
fn table(i: &Interp) -> bool { i.db.rows("SELECT count(*) FROM \"_Использование\"", &[]).is_ok() }
fn me(i: &Interp) -> String { let n = i.user_name(); if n.is_empty() { return n } i.db.rows("SELECT \"Ид\" FROM \"_Пользователи\" WHERE \"Имя\" = ?1", &[Sql::Text(n)]).unwrap().pop().map(|r| if let Sql::Blob(b) = &r[0] { b.iter().map(|x| format!("{x:02x}")).collect() } else { panic!() }).unwrap() }
/// As if it was counted so many days ago.
fn past(i: &Interp, ago: i64, kind: &str, place: &str, element: &str, event: Event, n: i64) {
    i.db.run("INSERT INTO \"_Использование\" VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)", &[Sql::Text(me(i)), Sql::Int(now() / 86400 - ago), Sql::Text(kind.into()), Sql::Text(place.into()), Sql::Text(element.into()), Sql::Text(event.name().into()), Sql::Int(n)]).unwrap();
}
/// Turned on, with the table made by the first count.
fn on(b: &Base) -> Interp {
    let i = b.open("");
    i.set_usage(true).unwrap();
    i.used(Place::Report(meta(&i, if b.cfg.ends_with("forms") { "АнализПродаж" } else { "Товары" })), Part::None, Event::Width);
    i.flush_usage().unwrap();
    i
}
fn clean(i: &Interp) { i.db.batch("DELETE FROM \"_Использование\"; DELETE FROM \"_Настройки\" WHERE \"Вид\" = 'Использование'").unwrap() }
#[track_caller]
fn one(i: &Interp, w: What) -> Suggestion { let mut v = i.suggest(); assert_eq!(v.len(), 1); let s = v.remove(0); assert_eq!(s.what, w); s }

#[test]
fn nothing_is_written_until_it_is_on() {
    let b = base("tests/forms");
    let i = b.open("");
    let m = meta(&i, "Заказ");
    i.used(Place::List(m), Part::None, Event::Open);
    i.used_filter(Place::List(m), Part::Field("Клиент"), &Value::Bool(true));
    i.used_card(Some(m));
    i.flush_usage().unwrap();
    assert!(!i.usage_on().unwrap() && !table(&i) && i.suggest().is_empty() && i.usage_mine().unwrap().is_empty());
    assert_eq!(i.usage_by_words("show").unwrap(), "Учет использования выключен");
    // on, then off by another session while a count waits
    i.set_usage(true).unwrap();
    i.used(Place::List(m), Part::None, Event::Open);
    b.open("").set_usage(false).unwrap();
    i.flush_usage().unwrap();
    assert!(!table(&i));
}
#[test]
fn counts_add_up() {
    let b = base("tests/forms");
    let (i, j) = (on(&b), b.open(""));
    clean(&i);
    let m = meta(&i, "Заказ");
    // two sessions at once, and two programs: another connection writes the same rows
    for _ in 0..3 { i.used(Place::List(m), Part::None, Event::Open); j.used(Place::List(m), Part::None, Event::Open) }
    i.flush_usage().unwrap();
    j.used(Place::List(m), Part::None, Event::Open);
    drop(j);
    past(&i, 1, "Список", "Документ.Заказ", "", Event::Open, 5);
    past(&i, registr::usage::DAYS, "Список", "Документ.Заказ", "", Event::Open, 100);
    let v = i.usage_mine().unwrap();
    assert_eq!((v.len(), &*v[0].place, v[0].count, v[0].days), (1, "Документ.Заказ", 12, 2));
    // the old day goes with the next writing
    i.used(Place::List(m), Part::None, Event::Open);
    i.flush_usage().unwrap();
    assert!(matches!(i.db.rows("SELECT CAST(SUM(\"Число\") AS BIGINT) FROM \"_Использование\"", &[]).unwrap()[0][0], Sql::Int(13)));
    // a form that is closed at once
    let f = i.create_form("Документ.Заказ.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap();
    i.used_form(&f, true);
    i.used_form(&f, false);
    i.used_card(Some(m));
    i.used_card(None);
    i.flush_usage().unwrap();
    let t = i.usage_by_words("show").unwrap();
    for p in ["Форма Документ.Заказ\t", "Форма Документ.Заказ.Форма.ФормаДокумента\t"] { assert!(t.contains(&format!("{p}\tОткрытие\t1\tдней 1")) && t.contains(&format!("{p}\tЗакрытоСразу\t1\tдней 1\t100% открытий")), "{t}") }
}
/// Many programs write the same sums at the same moment.
#[test]
fn writers_do_not_lose_counts() {
    let b = base("tests/forms");
    let i = on(&b);
    clean(&i);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| { let j = b.open(""); let m = meta(&j, "Заказ"); for _ in 0..50 { j.used(Place::List(m), Part::None, Event::Open); j.flush_usage().unwrap() } }); });
    assert_eq!(i.usage_mine().unwrap()[0].count, 200);
}
#[test]
fn a_value_is_never_written() {
    let b = base("tests/forms");
    let i = on(&b);
    clean(&i);
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let m = meta(&i, "Заказ");
    for v in [Value::str("Восток"), Value::str("Каримов")] { i.used_filter(Place::List(m), Part::Field("Клиент"), &v) }
    // what is not a name of the configuration is not an element
    i.used(Place::List(m), Part::Field("Восток"), Event::Sort);
    i.used(Place::Report(9999), Part::None, Event::Open);
    // nor is an element that a module has added to a form
    let f = i.create_form("Документ.Заказ.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap();
    let k = { let f = registr::form::form(&f); let mut x = f.items.borrow()[1].clone(); (x.name, x.low) = ("Восток".into(), "восток".into()); f.items.borrow_mut().push(x); f.items.borrow().len() - 1 };
    i.used(Place::Form(&f), Part::Item(k), Event::More);
    i.used_form_filter(&f, "Клиент", &Value::str("Восток"));
    i.flush_usage().unwrap();
    let all = i.db.rows("SELECT * FROM \"_Использование\"", &[]).unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    let t = format!("{all:?}{:?}", i.db.rows("SELECT * FROM \"_Настройки\" WHERE \"Вид\" = 'Использование'", &[]).unwrap());
    assert!(t.contains("Клиент") && !t.contains("Восток") && !t.contains("Каримов"), "{t}");
}
#[test]
fn a_user_sees_his_own_and_may_refuse() {
    let b = base("tests/rights");
    { let i = b.open(""); i.call_export("Тест.Начать", vec![]).unwrap(); }
    let admin = b.open("Администратор");
    admin.add_user("Склад", "", &["Кладовщик"]).unwrap();
    admin.set_usage(true).unwrap();
    let (store, goods) = (b.open("Склад"), meta(&admin, "Товары"));
    assert!(store.set_usage(false).is_err() && store.usage_all().is_err());
    store.used(Place::List(goods), Part::None, Event::Open);
    admin.used(Place::List(goods), Part::Field("Цена"), Event::Sort);
    admin.flush_usage().unwrap();
    assert_eq!(store.usage_mine().unwrap().iter().map(|s| (&*s.event, s.count)).collect::<Vec<_>>(), [("Открытие", 1)]);
    // few people: their sums are not shown to anybody without names either
    let (all, few) = admin.usage_all().unwrap();
    assert!(all.is_empty() && few == 2);
    for n in 0..4 { admin.db.run("INSERT INTO \"_Использование\" VALUES(?1, ?2, 'Список', 'Справочник.Товары', '', 'Открытие', 2)", &[Sql::Text(format!("{n}")), Sql::Int(now() / 86400)]).unwrap(); }
    let t = admin.usage_by_words("show").unwrap();
    assert!(t.contains("Список Справочник.Товары\t\tОткрытие\t9") && !t.contains("Склад\t") && t.contains("Не показано: 1"), "{t}");
    // he refuses: what waits is dropped, nothing new comes, and the rest is wiped when he says so
    store.used(Place::List(goods), Part::None, Event::Open);
    store.refuse_usage(true).unwrap();
    store.used(Place::List(goods), Part::None, Event::Open);
    store.flush_usage().unwrap();
    assert!(store.usage_refused().unwrap() && store.suggest().is_empty());
    assert_eq!(store.usage_mine().unwrap()[0].count, 1);
    store.forget_usage().unwrap();
    assert!(store.usage_mine().unwrap().is_empty() && admin.usage_mine().unwrap().len() == 1);
    store.refuse_usage(false).unwrap();
    store.used(Place::List(goods), Part::None, Event::Open);
    store.flush_usage().unwrap();
    assert_eq!(store.usage_mine().unwrap().len(), 1);
    // a user who is deleted leaves nothing
    let id = admin.users().unwrap().into_iter().find(|u| u.name == "Склад").unwrap().id;
    let who = me(&store);
    admin.delete_user(id).unwrap();
    assert!(admin.db.rows("SELECT 1 FROM \"_Использование\" WHERE \"Кто\" = ?1", &[Sql::Text(who)]).unwrap().is_empty());
}
#[test]
fn rules_that_count() {
    let b = base("tests/forms");
    let i = on(&b);
    let (order, list) = (meta(&i, "Заказ"), "Документ.Заказ");
    // a favourite: 8 days of 14
    clean(&i);
    i.set_usage(true).unwrap();
    for d in 0..7 { past(&i, d, "Список", list, "", Event::Open, 30) }
    past(&i, 14, "Список", list, "", Event::Open, 30);
    assert!(i.suggest().is_empty());
    past(&i, 13, "Список", list, "", Event::Open, 1);
    let s = one(&i, What::Favourite);
    assert_eq!((&*s.kind, &*s.place, s.have, s.of), ("Список", list, 8, 14));
    // a command: 5 times in 7 days. One suggestion a day: the first one stays until it is answered
    past(&i, 0, "Форма", list, "uses", Event::More, 4);
    past(&i, 7, "Форма", list, "uses", Event::More, 4);
    past(&i, 6, "Форма", list, "uses", Event::More, 1);
    one(&i, What::Favourite);
    i.answer_suggestion(&s, Answer::No).unwrap();
    assert!(i.suggest().is_empty());
    let next = |i: &Interp| i.db.batch("DELETE FROM \"_Настройки\" WHERE \"Вид\" = 'Использование' AND \"Объект\" = 'предложено'").unwrap();
    next(&i);
    let c = one(&i, What::Command);
    assert_eq!((&c.elements[..], c.have, c.of), (&["uses".to_string()][..], 5, 7));
    i.answer_suggestion(&c, Answer::Never).unwrap();
    next(&i);
    assert!(i.suggest().is_empty());
    // a month later «no» is forgotten, «never» is not
    let day = now() / 86400;
    i.db.run("UPDATE \"_Настройки\" SET \"Представление\" = replace(\"Представление\", ?1, ?2) WHERE \"Вид\" = 'Использование' AND \"Объект\" = 'ответ'", &[Sql::Text(day.to_string()), Sql::Text((day - 30).to_string())]).unwrap();
    let s = one(&i, What::Favourite);
    i.answer_suggestion(&s, Answer::Yes).unwrap();
    next(&i);
    assert!(i.suggest().is_empty());
    // a filter: the same one five times in a row
    let set = |v: &str| i.used_filter(Place::List(order), Part::Field("Клиент"), &Value::str(v));
    for v in ["а", "а", "а", "а", "б", "а"] { set(v) }
    i.flush_usage().unwrap();
    assert!(i.suggest().is_empty());
    for _ in 0..4 { set("а") }
    i.flush_usage().unwrap();
    let s = one(&i, What::Filter);
    assert_eq!((&s.elements[..], s.have, s.of), (&["Клиент".to_string()][..], 5, 5));
}
#[test]
fn rules_that_look_at_the_data() {
    let b = base("tests/forms");
    let i = on(&b);
    let order = meta(&i, "Заказ");
    clean(&i);
    i.set_usage(true).unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let clients: Vec<Value> = i.query("ВЫБРАТЬ К.Ссылка ИЗ Справочник.Клиенты КАК К УПОРЯДОЧИТЬ ПО К.Наименование", &no()).unwrap()[0].rows.iter().map(|r| r[0].clone()).collect();
    let make = |client: &Value, why: &str| {
        let v = registr::ui::Form::open(&i, order, None).unwrap().object().clone();

        for (f, x) in [("дата", Value::Date(now())), ("клиент", client.clone()), ("суммадокумента", Value::Num(5.into())), ("причинасрочности", Value::str(why))] { i.set(&v, f, x).unwrap() }
        i.call_method(&v, "Записать", vec![]).unwrap();
    };
    // 17 of 20 are not enough, 18 are
    for n in 0..20 { make(&clients[(n % 7 == 0) as usize], "") }
    let f = i.create_form("Документ.Заказ.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap();
    i.used_form(&f, true);
    i.flush_usage().unwrap();
    assert!(i.suggest().is_empty());
    make(&clients[0], "");
    let s = one(&i, What::Value);
    assert_eq!((&s.elements[..], s.have, s.of, &*s.place), (&["Клиент".to_string()][..], 18, 20, "Документ.Заказ.Форма.ФормаДокумента"));
    assert!(matches!((&s.value, &clients[0]), (Some(Value::Ref(_, a)), Value::Ref(_, b)) if a == b));
    i.answer_suggestion(&s, Answer::Never).unwrap();
    i.db.batch("DELETE FROM \"_Настройки\" WHERE \"Вид\" = 'Использование' AND \"Объект\" = 'предложено'").unwrap();
    // nobody fills it in 50 documents; a field that must be filled is never offered
    for _ in 0..25 { make(&clients[0], "") }
    make(&clients[0], "есть");
    for _ in 0..49 { make(&clients[0], "") }
    let s = i.suggest();
    assert!(s.iter().all(|s| s.what == What::Unfilled && !s.elements.contains(&"ПричинаСрочности".to_string())), "{s:?}");
    i.db.batch("DELETE FROM \"_Настройки\" WHERE \"Вид\" = 'Использование' AND \"Объект\" = 'предложено'").unwrap();
    make(&clients[0], "");
    let s = one(&i, What::Unfilled);
    assert!(s.elements.contains(&"ПричинаСрочности".to_string()) && !s.elements.contains(&"Клиент".to_string()) && (s.have, s.of) == (0, 50), "{s:?}");
}
#[test]
fn a_column_nobody_touches() {
    let b = base("tests/rights");
    let i = on(&b);
    let place = "Справочник.Организации";
    let m = meta(&i, "Организации");
    let make = |chief: &str| { let v = registr::ui::Form::open(&i, m, None).unwrap().object().clone(); i.set(&v, "наименование", Value::str("О")).unwrap(); i.set(&v, "директор", Value::str(chief)).unwrap(); i.call_method(&v, "Записать", vec![]).unwrap(); };
    for n in 0..99 { make(if n < 20 { "Есть" } else { "" }) }
    let ready = || { clean(&i); i.set_usage(true).unwrap(); for d in 0..5 { past(&i, d, "Список", place, "", Event::Open, 1) } };
    // a hundred rows are needed, and a month of counting
    ready();
    past(&i, 30, "Список", place, "", Event::Open, 1);
    assert!(i.suggest().is_empty());
    make("");
    let s = one(&i, What::Columns);
    assert_eq!((&s.elements[..], s.have, s.of), (&["Директор".to_string()][..], 80, 100));
    ready();
    past(&i, 29, "Список", place, "", Event::Open, 1);
    assert!(i.suggest().is_empty());
    ready();
    past(&i, 30, "Список", place, "", Event::Open, 1);
    past(&i, 29, "Список", place, "Директор", Event::Sort, 1);
    assert!(i.suggest().is_empty());
}
/// A base that somebody holds does not stop the one who is counted, and the counts are not lost.
#[test]
fn a_busy_base_does_not_stop_the_work() {
    let b = base("tests/forms");
    let (i, j) = (on(&b), b.open(""));
    clean(&i);
    let m = meta(&i, "Заказ");
    i.used(Place::List(m), Part::None, Event::Open);
    j.db.begin().unwrap();
    j.db.lock("_Использование").unwrap();
    let t = std::time::Instant::now();
    for _ in 0..1000 { i.used(Place::List(m), Part::None, Event::Open) }
    assert!(t.elapsed().as_millis() < 500);
    assert!(i.flush_usage().is_err());
    j.db.rollback().unwrap();
    i.flush_usage().unwrap();
    assert_eq!(i.usage_mine().unwrap()[0].count, 1001);
}
#[test]
fn counting_costs_nothing() {
    let b = base("tests/forms");
    let i = b.open("");
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let m = meta(&i, "Заказ");
    let lists = || { let t = std::time::Instant::now(); for _ in 0..1000 { registr::feed::Feed::open(&i, m).unwrap(); i.used(Place::List(m), Part::None, Event::Open) } t.elapsed().as_secs_f64() * 1000.0 };
    lists();
    let off = lists();
    i.set_usage(true).unwrap();
    let on = lists();
    let t = std::time::Instant::now();
    for _ in 0..1000 { i.used(Place::List(m), Part::None, Event::Open) }
    let bare = t.elapsed().as_secs_f64() * 1000.0;
    println!("1000 lists: off {off:.1} ms, on {on:.1} ms; 1000 counts alone {bare:.2} ms");
    assert!(bare < 100.0 && bare < off / 5.0 + 20.0);
    i.flush_usage().unwrap();
    assert_eq!(i.usage_mine().unwrap()[0].count, 2000);
}
/// A filter set again and again is offered to its owner only, one thing a day, and his refusal wipes what was noticed.
#[test]
fn a_usual_filter_is_noticed() {
    let b = base("tests/forms");
    let i = b.open("");
    let ty = |n: &str| (n == "срочный").then(|| registr::meta::Ty { boolean: true, ..Default::default() });
    let set = |v: bool, n: usize| for _ in 0..n { i.notice_filter("Документ.Заказ", "Срочный", &Value::Bool(v)) };
    let seen = || i.habit("Документ.Заказ", &ty);
    let next_day = || i.db.batch("DELETE FROM \"_Настройки\" WHERE \"Объект\" = 'предложено'").unwrap();
    set(true, 9);
    assert!(seen().is_none());
    i.set_usage(true).unwrap();
    set(true, 4);
    set(false, 1);
    set(true, 4);
    assert!(seen().is_none());
    set(true, 1);
    let h = seen().unwrap();
    assert_eq!((h.place.as_str(), h.field.as_str(), h.text.as_str()), ("Документ.Заказ", "срочный", "Да"));
    // another list, or a list that has no such column any more
    assert!(i.habit("Документ.Возврат", &ty).is_none() && i.habit("Документ.Заказ", &|_| None).is_none());
    for _ in 0..5 { i.notice_filter("Документ.Возврат", "Срочный", &Value::Bool(true)) }
    assert!(i.habit("Документ.Возврат", &ty).is_none() && seen().is_some());
    i.answer_habit(&h, Answer::No).unwrap();
    assert!(seen().is_none());
    next_day();
    assert!(seen().is_none() && i.habit("Документ.Возврат", &ty).is_some());
    next_day();
    i.answer_habit(&h, Answer::Yes).unwrap();
    assert_eq!(i.pinned_filters("Документ.Заказ", &ty).len(), 1);
    assert!(i.pinned_filters("Документ.Заказ", &|_| None).is_empty() && i.pinned_filters("Документ.Возврат", &ty).is_empty());
    // a refusal wipes what was noticed; what the person has agreed to stays
    i.refuse_usage(true).unwrap();
    i.refuse_usage(false).unwrap();
    assert!(i.habit("Документ.Возврат", &ty).is_none() && i.pinned_filters("Документ.Заказ", &ty).len() == 1);
    i.pin_filter(&h, false).unwrap();
    assert!(i.pinned_filters("Документ.Заказ", &ty).is_empty());
}
