//! The story of a business process, `src/route_story.rs`, on the map of `tests/route`: what is told of a point, whose task it is, what comes next.
use registr::interp::Interp;
use registr::route_story::{State, Story, Teller};
use registr::users::{check, Login};
use registr::value::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/route") }
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn folder(name: &str) -> Folder { let d = std::env::temp_dir().join(format!("registr-story-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Folder(d) }
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for f in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(f.file_name()); if f.path().is_dir() { copy(&f.path(), &to) } else { std::fs::copy(f.path(), to).unwrap(); } } }
fn change(p: PathBuf, from: &str, to: &str) { let t = std::fs::read_to_string(&p).unwrap(); assert!(t.contains(from), "{from}"); std::fs::write(p, t.replace(from, to)).unwrap() }
/// The place of a base: a file, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn place(d: &Folder) -> String {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = format!("story_{}", registr::value::hex(&{ let mut id = [0; 16]; for (k, b) in d.0.to_string_lossy().bytes().enumerate() { id[k % 16] ^= b.rotate_left(k as u32 % 7) } id }));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    d.0.join("base.db").to_string_lossy().into_owned()
}
fn start(i: &Interp, sum: i64, debt: bool) -> Teller { let Value::Ref(m, id) = i.call_export("Путь.Начать", vec![Value::int(sum), Value::Bool(debt)]).unwrap() else { panic!() }; assert!(i.has_map(m)); i.teller(m, id).unwrap() }
fn done(i: &Interp, name: &str) { i.call_export("Путь.Выполнить_", vec![Value::str(name), Value::str("да")]).unwrap_or_else(|x| panic!("{name}: {x}")); }
/// `+` is done, `*` goes on now, `-` waits; then who does it and the answer.
fn told(s: &Story) -> String { s.rows.iter().map(|r| format!("{}{}{}{}{}", match r.state { State::Done => "+", State::Now => "*", State::Next => "-" }, r.title, if r.who.is_empty() { String::new() } else { format!(" ({})", r.who) }, r.answer.as_ref().map(|a| format!(" {a}")).unwrap_or_default(), if r.times > 1 { format!(" x{}", r.times) } else { String::new() })).collect::<Vec<_>>().join("; ") }

#[test]
fn a_story_goes_on_with_the_process() {
    let d = folder("goes");
    let i = Interp::open(&root(), &place(&d)).unwrap();
    let t = start(&i, 5000, false);
    let s = i.story(&t).unwrap();
    // nobody knows what the condition will say, so nothing is told after it
    assert_eq!(told(&s), "*Проверить цену (Алиев); -Сумма большая?");
    assert!(s.title == "Продажа №1" && s.about.replace('\u{a0}', "") == "5000" && s.subject.is_none() && !s.over && s.started > 0, "{s:?}");
    // there are no users: every open task may be done by the one who looks
    assert_eq!(s.mine.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["Проверьте цену"]);
    let (task, id) = s.mine[0].0;
    assert_eq!(i.process_of(task, &id), Some((t.process, t.id)));
    i.do_task(task, id).unwrap();
    let s = i.story(&t).unwrap();
    assert_eq!(told(&s), "+Проверить цену (Алиев); +Сумма большая? Да; *Согласие директора; -Собрать груз; -Выписать счёт; -В долг?; -Провести продажу; -Контроль качества; -Что дальше");
    assert!(s.rows[0].at > 0 && s.rows[0].task == Some((task, id)));
    // the second press comes too late, and a point may refuse
    assert!(i.do_task(task, id).unwrap_err().to_string().contains("Задача не выполнена. Задача уже выполнена"));
    let (task, id) = s.mine[0].0;
    assert!(i.do_task(task, id).unwrap_err().to_string().contains("Не удалось выполнить"));
    assert_eq!(i.story(&t).unwrap(), s);
    done(&i, "Согласие директора");
    done(&i, "Собрать 1");
    // several tasks of a point are called by their own names
    assert_eq!(told(&i.story(&t).unwrap()), "+Проверить цену (Алиев); +Сумма большая? Да; +Согласие директора; +Собрать груз; *Собрать груз; *Выписать счёт; -В долг?; -Провести продажу; -Контроль качества; -Что дальше");
    for n in ["Собрать 2", "Выписать счёт", "Принять деньги", "Посмотреть товар"] { done(&i, n) }
    let s = i.story(&t).unwrap();
    assert!(s.over && s.mine.is_empty() && s.rows.iter().all(|r| r.state == State::Done), "{}", told(&s));
    for x in ["+Собрать 1; +Собрать 2", "+В долг? Нет", "+Провести продажу", "+Контроль качества", "+Что дальше Готово", "+Завершение"] { assert!(told(&s).contains(x), "{x}: {}", told(&s)) }
}
#[test]
fn a_way_that_went_twice_is_told_once() {
    let d = folder("twice");
    let i = Interp::open(&root(), &place(&d)).unwrap();
    let t = start(&i, 5, true);
    for _ in 0..2 { for n in ["Проверьте цену", "Собрать 1", "Собрать 2", "Выписать счёт", "Посмотреть товар"] { done(&i, n) } }
    let s = told(&i.story(&t).unwrap());
    assert!(s.contains("+Проверить цену (Алиев) x2") && s.contains("+Собрать 1 x2; +Собрать 2 x2") && s.contains("+Что дальше x2"), "{s}");
}
#[test]
fn a_user_sees_his_own_tasks_and_no_more_than_his_rights() {
    let d = folder("rights");
    let xml = d.0.join("cfg");
    copy(&root(), &xml);
    // tasks go to users by name; there is a term
    std::fs::rename(xml.join("Catalogs/Сотрудники.xml"), xml.join("Catalogs/Пользователи.xml")).unwrap();
    change(xml.join("Catalogs/Пользователи.xml"), "Сотрудники", "Пользователи");
    change(xml.join("Tasks/Поручение.xml"), "Сотрудники", "Пользователи");
    change(xml.join("Tasks/Поручение.xml"), "<Attribute uuid=\"42978d6d", "<Attribute uuid=\"42978d6d-aaf4-5f38-9014-1409f1ff2600\"><Properties><Name>СрокИсполнения</Name><Type><v8:Type>xs:dateTime</v8:Type></Type></Properties></Attribute>\n<Attribute uuid=\"42978d6d");
    change(xml.join("CommonModules/Путь/Ext/Module.bsl"), "Сотрудники", "Пользователи");
    change(xml.join("BusinessProcesses/Продажа/Ext/ObjectModule.bsl"), "Сотрудники", "Пользователи");
    change(xml.join("BusinessProcesses/Продажа/Ext/ObjectModule.bsl"), "НайтиПоНаименованию(\"Алиев\");", "НайтиПоНаименованию(\"Алиев\");\n\t\tЗадача.СрокИсполнения = '20301231140000';");
    let right = |o: &str, r: &[&str]| format!("<object><name>{o}</name>{}</object>", r.iter().map(|r| format!("<right><name>{r}</name><value>true</value></right>")).collect::<String>());
    let role = |n: &str, id: &str, body: String| {
        std::fs::create_dir_all(xml.join(format!("Roles/{n}/Ext"))).unwrap();
        std::fs::write(xml.join(format!("Roles/{n}.xml")), format!("<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><Role uuid=\"{id}\"><Properties><Name>{n}</Name></Properties></Role></MetaDataObject>")).unwrap();
        std::fs::write(xml.join(format!("Roles/{n}/Ext/Rights.xml")), format!("<Rights xmlns=\"http://v8.1c.ru/8.2/roles\"><setForNewObjects>false</setForNewObjects><setForAttributesByDefault>true</setForAttributesByDefault><independentRightsOfChildObjects>false</independentRightsOfChildObjects>{body}</Rights>")).unwrap();
    };
    let see = |o: &str| right(o, &["Read", "View"]);
    let work = [right("BusinessProcess.Продажа", &["Read", "View", "Update"]), right("Task.Поручение", &["Read", "View", "Update", "Insert", "Execute", "InteractiveExecute"]), see("Catalog.Пользователи")].concat();
    role("Работник", "11111111-1111-4111-8111-111111111111", work);
    role("Гость", "22222222-2222-4222-8222-222222222222", see("BusinessProcess.Продажа"));
    role("Админ", "33333333-3333-4333-8333-333333333333", right("Configuration.Маршрут", &["Administration"]));
    let base = place(&d);
    let i = Interp::open(&xml, &base).unwrap();
    i.add_user("Главный", "п", &["Админ"]).unwrap();
    for (n, r) in [("Алиев", "Работник"), ("Валиев", "Работник"), ("Гость", "Гость")] { i.add_user(n, "п", &[r]).unwrap() }
    let t = start(&i, 5000, false);
    let term = i.story(&t).unwrap().rows[0].term;
    assert_eq!(registr::value::date_text(term, "dd.MM.yyyy HH:mm"), "31.12.2030 14:00");
    drop(i);
    let enter = |n: &str| Interp::open_as(&xml, &base, Login::Pass(check(&base, n, "п").unwrap().unwrap())).unwrap();
    let story = |n: &str| { let i = enter(n); i.story(&i.teller(t.process, t.id).unwrap()).unwrap() };
    let (his, other, guest) = (story("Алиев"), story("Валиев"), story("Гость"));
    assert_eq!((his.mine.len(), other.mine.len(), told(&other)), (1, 0, told(&his)));
    // the guest may not read tasks: he sees the map and nobody's name
    assert_eq!((told(&guest).as_str(), guest.mine.len(), guest.rows[0].term), ("*Проверить цену; -Сумма большая?", 0, 0));
    let i = enter("Гость");
    let (task, id) = his.mine[0].0;
    assert!(i.do_task(task, id).is_err() && i.process_of(task, &id).is_none());
    drop(i);
    let i = enter("Главный");
    assert!(!i.has_map(t.process) && i.teller(t.process, t.id).is_err());
}
/// `ПолучитьКартуМаршрута`: the map of a kind of processes and that of one of them, with its place; its blocks have the types and the points of 1C.
#[test]
fn the_map_of_a_route_is_a_value() {
    let d = folder("map");
    let i = Interp::open(&root(), &place(&d)).unwrap();
    let t = start(&i, 50, false);
    let m = Value::Ref(t.process, t.id);
    let plan = |v: &Value| if let Value::Obj(o) = v { if let registr::objects::Obj::Own(registr::own::Own::Scheme(registr::route_value::Scheme::Plan(p))) = &**o { return p.clone() } panic!() } else { panic!("{v:?}") };
    let object = i.call_method(&m, "ПолучитьОбъект", vec![]).unwrap();
    let own = i.call_method(&object, "ПолучитьКартуМаршрута", vec![]).unwrap();
    assert_eq!(plan(&own).stand, Some(i.way_of(t.process, &t.id).unwrap()));
    let all = i.call_method(&Value::obj(registr::objects::Obj::Manager(t.process)), "ПолучитьКартуМаршрута", vec![]).unwrap();
    assert!(plan(&all).stand.is_none() && plan(&all).process == Some(t.process));
    let r = i.route(t.process).unwrap().0;
    let blocks = i.get(&own, "элементыграфическойсхемы").unwrap();
    let at = |k: usize| i.call_method(&blocks, "Получить", vec![Value::int(k as i64)]).unwrap();
    for (k, p) in r.points.iter().enumerate() {
        let b = i.call_method(&blocks, "Найти", vec![Value::str(&p.name)]).unwrap();
        assert!(b.eq(&at(k)));
        assert!(matches!(i.get(&b, "значение").unwrap(), Value::Ref(_, id) if id == p.id));
    }
    let first = at(0);
    assert!(matches!(&first, Value::Obj(o) if o.type_name().starts_with("ЭлементГрафическойСхемы")));
}
