//! The map of a process as it is drawn: the file changes only where it was asked to, and the engine goes by what was drawn.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::route::{Route, Step};
use registr::route_code::{ACT, Act, TEST, Term, Test, Val, body, find, put};
use registr::route_draft::{Draft, troubles};
use registr::value::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/route") }
fn map(p: &str) -> PathBuf { root().join(format!("BusinessProcesses/{p}/Ext/Flowchart.xml")) }
/// A copy that goes when the test is over.
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } } }
fn dir(name: &str) -> Dir { let d = std::env::temp_dir().join(format!("registr-draft-{name}-{}", std::process::id())); copy(&root(), &d); Dir(d) }
fn names(r: &Route) -> Vec<String> { r.points.iter().map(|p| p.name.clone()).collect() }
fn lines(r: &Route) -> Vec<String> { r.lines.iter().map(|l| format!("{} {} {}", r.points[l.from].name, l.port, r.points[l.to].name)).collect() }
fn apart(r: &Route) { for (k, a) in r.points.iter().enumerate() { for b in &r.points[..k] { assert!(a.at[0] >= b.at[2] || b.at[0] >= a.at[2] || a.at[1] >= b.at[3] || b.at[1] >= a.at[3], "{} over {}", a.name, b.name) } } }
/// A part of a real dump: marks of the platform, a decoration, a decorative line, lines moved by hand.
const DUMP: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<GraphicalSchema xmlns=\"http://v8.1c.ru/8.3/xcf/scheme\" xmlns:sch=\"http://v8.1c.ru/8.2/data/graphscheme\" xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"2.20\">\r\n\t<GridEnabled>true</GridEnabled>\r\n\t<Items>\r\n\t\t<Start id=\"1\" uuid=\"0e506886-d155-46df-9ace-ce806b7c0b61\">\r\n\t\t\t<Properties>\r\n\t\t\t\t<Name>Старт</Name>\r\n\t\t\t\t<Title/>\r\n\t\t\t\t<TabOrder>1</TabOrder>\r\n\t\t\t\t<Location top=\"20\" left=\"380\" bottom=\"60\" right=\"420\"/>\r\n\t\t\t</Properties>\r\n\t\t\t<Events>\r\n\t\t\t\t<Event name=\"BeforeStart\"/>\r\n\t\t\t</Events>\r\n\t\t</Start>\r\n\t\t<Completion id=\"74\" uuid=\"de38fbf1-a4c1-4f42-ae7f-4760652559e1\">\r\n\t\t\t<Properties>\r\n\t\t\t\t<Name>Завершение</Name>\r\n\t\t\t\t<Title/>\r\n\t\t\t\t<TabOrder>41</TabOrder>\r\n\t\t\t\t<Location top=\"100\" left=\"380\" bottom=\"140\" right=\"420\"/>\r\n\t\t\t</Properties>\r\n\t\t</Completion>\r\n\t\t<Decoration id=\"25\">\r\n\t\t\t<Properties>\r\n\t\t\t\t<Name>Декорация1</Name>\r\n\t\t\t\t<Title>\r\n\t\t\t\t\t<v8:item>\r\n\t\t\t\t\t\t<v8:lang>ru</v8:lang>\r\n\t\t\t\t\t\t<v8:content>раз:\n- два.</v8:content>\r\n\t\t\t\t\t</v8:item>\r\n\t\t\t\t</Title>\r\n\t\t\t\t<Location top=\"100\" left=\"20\" bottom=\"160\" right=\"140\"/>\r\n\t\t\t</Properties>\r\n\t\t</Decoration>\r\n\t\t<ConnectionLine id=\"26\">\r\n\t\t\t<Properties>\r\n\t\t\t\t<Name>ДекоративнаяЛиния1</Name>\r\n\t\t\t\t<PivotPoints>\r\n\t\t\t\t\t<Point x=\"140\" y=\"120\"/>\r\n\t\t\t\t\t<Point x=\"240\" y=\"120\"/>\r\n\t\t\t\t\t<Point x=\"380\" y=\"120\"/>\r\n\t\t\t\t</PivotPoints>\r\n\t\t\t\t<Connect>\r\n\t\t\t\t\t<From>\r\n\t\t\t\t\t\t<Item>Декорация1</Item>\r\n\t\t\t\t\t\t<PortIndex>5</PortIndex>\r\n\t\t\t\t\t</From>\r\n\t\t\t\t\t<To>\r\n\t\t\t\t\t\t<Item>Завершение</Item>\r\n\t\t\t\t\t\t<PortIndex>1</PortIndex>\r\n\t\t\t\t\t</To>\r\n\t\t\t\t</Connect>\r\n\t\t\t\t<DecorativeLine>true</DecorativeLine>\r\n\t\t\t</Properties>\r\n\t\t</ConnectionLine>\r\n\t\t<ConnectionLine id=\"2\">\r\n\t\t\t<Properties>\r\n\t\t\t\t<Name>Линия1</Name>\r\n\t\t\t\t<Title/>\r\n\t\t\t\t<PivotPoints>\r\n\t\t\t\t\t<Point x=\"400\" y=\"60\"/>\r\n\t\t\t\t\t<Point x=\"300\" y=\"80\"/>\r\n\t\t\t\t\t<Point x=\"400\" y=\"100\"/>\r\n\t\t\t\t</PivotPoints>\r\n\t\t\t\t<ManualyMovedSegments>\r\n\t\t\t\t\t<Segment index=\"1\"/>\r\n\t\t\t\t</ManualyMovedSegments>\r\n\t\t\t\t<Connect>\r\n\t\t\t\t\t<From>\r\n\t\t\t\t\t\t<Item>Старт</Item>\r\n\t\t\t\t\t\t<PortIndex>4</PortIndex>\r\n\t\t\t\t\t</From>\r\n\t\t\t\t\t<To>\r\n\t\t\t\t\t\t<Item>Завершение</Item>\r\n\t\t\t\t\t\t<PortIndex>2</PortIndex>\r\n\t\t\t\t\t</To>\r\n\t\t\t\t</Connect>\r\n\t\t\t</Properties>\r\n\t\t</ConnectionLine>\r\n\t</Items>\r\n</GraphicalSchema>";
fn dump(name: &str) -> (Dir, Draft) {
    let d = Dir(std::env::temp_dir().join(format!("registr-dump-{name}-{}", std::process::id())));
    std::fs::create_dir_all(&d.0).unwrap();
    let f = d.0.join("Flowchart.xml");
    std::fs::write(&f, DUMP).unwrap();
    let r = Draft::open(&f, "ru").unwrap();
    (d, r)
}

#[test]
fn what_is_not_changed_stays_to_the_byte() {
    let d = dir("same");
    let mut all: Vec<PathBuf> = ["Продажа", "Круг", "Контроль"].map(|p| d.0.join(format!("BusinessProcesses/{p}/Ext/Flowchart.xml"))).into();
    // a real dump, on the machine that has one
    if let Ok(p) = std::env::var("REGISTR_MAP") { let to = d.0.join("real.xml"); std::fs::copy(p, &to).unwrap(); all.push(to) }
    for f in all {
        let was = std::fs::read(&f).unwrap();
        let mut x = Draft::open(&f, "ru").unwrap();
        assert!(!x.changed());
        x.save().unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), was);
        // there and back: a block that came and went leaves nothing
        let r = x.route().unwrap();
        let text = x.text().to_string();
        let n = x.add(Step::Condition, [2000, 20]).unwrap();
        x.remove(&n).unwrap();
        let bare = |t: &str| { let i = t.find("<GraphicalSchema").unwrap(); let j = i + t[i..].find('>').unwrap(); format!("{}{}", &t[..i], &t[j..]) };
        assert_eq!(bare(x.text()), bare(&text), "{}", f.display());
        // every block is moved and moved back: only lines are drawn anew
        for p in &r.points { x.shift(&[&p.name], [40, 20]).unwrap() }
        let m = x.route().unwrap();
        assert!(m.points.iter().zip(&r.points).all(|(a, b)| a.at == [b.at[0] + 40, b.at[1] + 20, b.at[2] + 40, b.at[3] + 20]) && lines(&m) == lines(&r));
    }
}
#[test]
fn a_dump_of_the_platform_keeps_its_own() {
    let (d, mut x) = dump("own");
    x.shift(&["Завершение"], [40, 100]).unwrap();
    let r = x.route().unwrap();
    // from side to side without corners that are not needed, and no trace of the hand
    assert_eq!((r.lines[0].way.clone(), x.text().contains("ManualyMovedSegments")), (vec![[400, 60], [400, 130], [440, 130], [440, 200]], false));
    // the decorative line comes to the block as before, straight
    assert!(x.text().contains("<Point x=\"140\" y=\"120\"/>\r\n\t\t\t\t\t<Point x=\"240\" y=\"220\"/>\r\n\t\t\t\t\t<Point x=\"420\" y=\"220\"/>"), "{}", x.text());
    let n = x.add_after(Some("Старт"), Step::Task).unwrap();
    x.set_title(&n, "Проверить <цену>").unwrap();
    x.save().unwrap();
    let t = std::fs::read_to_string(d.0.join("Flowchart.xml")).unwrap();
    assert!(t.starts_with('\u{feff}') && t.contains("<v8:content>раз:\n- два.</v8:content>") && t.contains("Проверить &lt;цену&gt;") && t.ends_with("</GraphicalSchema>"));
    // line ends are those of the file; the only bare one is in the words of the decoration
    assert_eq!(t.matches('\n').count() - t.matches("\r\n").count(), 1);
    assert_eq!(lines(&x.route().unwrap()), ["Старт 4 Действие1", "Действие1 4 Завершение"]);
    // another program has written the file
    std::fs::write(d.0.join("Flowchart.xml"), DUMP).unwrap();
    x.remove(&n).unwrap();
    assert!(x.save().unwrap_err().contains("другой программой"));
}
#[test]
fn edits_are_read_back() {
    let d = dir("edits");
    let mut x = Draft::open(&d.0.join("BusinessProcesses/Продажа/Ext/Flowchart.xml"), "ru").unwrap();
    let was = x.route().unwrap();
    x.rename("Много", "СуммаБольшая").unwrap();
    assert!(x.rename("Счет", "директор").unwrap_err().contains("уже есть") && x.rename("Счет", "1").is_err());
    x.set_title("Счет", "Счёт & накладная").unwrap();
    x.set_title("Собрать", "").unwrap();
    x.set_address("Счет", "Поручение", "Исполнитель", Some(&("DesignTimeRef".into(), "Catalog.Сотрудники.EmptyRef".into()))).unwrap();
    x.set_address("Директор", "Поручение", "Роль", Some(&("string".into(), "Директор".into()))).unwrap();
    x.set_nested("Контроль", "Круг").unwrap();
    x.set_ways("Итог", &[("Готово".into(), 6), ("Отказ".into(), 7)]).unwrap();
    x.set_event("Счет", "OnExecute", "СчетПриВыполнении").unwrap();
    x.set_event("Много", "x", "y").unwrap_err();
    let r = x.route().unwrap();
    let p = |n: &str| r.points.iter().find(|p| p.name == n).unwrap();
    assert_eq!((names(&r).len(), p("СуммаБольшая").title.as_str(), p("Счет").title.as_str(), p("Собрать").title.as_str()), (14, "Сумма большая?", "Счёт & накладная", ""));
    assert_eq!((p("Счет").address.clone(), p("Директор").address.clone()), (vec![("Исполнитель".into(), ("DesignTimeRef".into(), "Catalog.Сотрудники.EmptyRef".into()))], vec![("Роль".into(), ("string".into(), "Директор".into()))]));
    assert_eq!((p("Контроль").nested.as_str(), p("Итог").ports.clone(), p("Счет").events.clone()), ("Круг", vec![("Готово".into(), 6), ("Отказ".into(), 7)], vec![("OnExecute".into(), "счетпривыполнении".into())]));
    // the way back went with its variant, all else is joined as it was
    assert_eq!(lines(&r).len(), was.lines.len() - 1);
    assert!(lines(&r).contains(&"СуммаБольшая 3 Директор".to_string()));
    x.set_address("Счет", "Поручение", "Исполнитель", None).unwrap();
    assert!(x.route().unwrap().points.iter().all(|p| p.name != "Счет" || p.address.iter().all(|a| a.1.1.is_empty())));
    // a line of a port gives way to a new one, parallel ways are many
    x.join("Директор", 4, "Завершение").unwrap();
    x.join("Разделение", 4, "Директор").unwrap();
    assert!(x.join("Завершение", 4, "Директор").is_err() && x.join("Директор", 4, "Старт").is_err() && x.join("Директор", 4, "Директор").is_err());
    let r = x.route().unwrap();
    assert!(lines(&r).iter().filter(|l| l.starts_with("Директор")).eq(["Директор 4 Завершение"]) && lines(&r).iter().filter(|l| l.starts_with("Разделение")).count() == 3);
    x.remove("Разделение").unwrap();
    assert!(!lines(&x.route().unwrap()).iter().any(|l| l.contains("Разделение")));
}
#[test]
fn simple_code_is_written_and_read() {
    let t = |f: &str, s, v| Term { field: f.into(), sign: s, value: v };
    let all = Test { any: true, terms: vec![t("Сумма", ">", Val::Num("10000000".into())), t("Контрагент.Долг", "<=", Val::Num("-1.5".into())), t("Город", "<>", Val::Text("\"Хива\"".into())), t("Вид", "=", Val::Item("Перечисления".into(), "Виды".into(), "Опт".into())), t("Кто", "=", Val::Item("Справочники".into(), "Люди".into(), String::new())), t("Срок", "<", Val::Date(registr::value::make_date(2026, 12, 27, 0, 0, 0))), t("ВДолг", "=", Val::Bool(false))] };
    assert_eq!(all.code(), "\tРезультат = Сумма > 10000000 ИЛИ Контрагент.Долг <= -1.5 ИЛИ Город <> \"\"\"Хива\"\"\" ИЛИ Вид = Перечисления.Виды.Опт ИЛИ Кто = Справочники.Люди.ПустаяСсылка() ИЛИ Срок < '20261227' ИЛИ ВДолг = Ложь;");
    assert_eq!(Test::read(&all.code()), Some(all));
    assert_eq!(Test::read("Результат = ВДолг И НЕ Оплачен").unwrap().terms, [t("ВДолг", "=", Val::Bool(true)), t("Оплачен", "=", Val::Bool(false))]);
    for x in ["Результат = А > 1 И Б > 2 ИЛИ В > 3;", "Результат = Проверить(Сумма);", "// моё\nРезультат = А > 1;", "А = 1;\nРезультат = А > 1;", "Результат = А > Б;", "Результат = А + 1 > 2;", ""] { assert_eq!(Test::read(x), None, "{x}") }
    for a in [Act::Post("Предмет".into()), Act::Set("Сумма".into(), Val::Num("5".into())), Act::Call("Сообщить".into())] { assert_eq!(Act::read(&a.code()), Some(a)) }
    for x in ["Сумма = 5;", "Шаг(\"Провести\");", "Модуль.Сделать();"] { assert_eq!(Act::read(x), None, "{x}") }
    // a new procedure stands after the others, before the statements of the module and inside of `#Если`
    let m = bsl_text! {
        |#Если Сервер Тогда
        |Процедура А(Б) Экспорт
        |  Б = 1;
        |КонецПроцедуры
        |#КонецЕсли
        |
    };
    let n = put(m, "Условие1ПроверкаУсловия", TEST, "\tРезультат = Сумма > 1;");
    assert_eq!(n, bsl_text!(
        r#"
        |#Если Сервер Тогда
        |Процедура А(Б) Экспорт
        |  Б = 1;
        |КонецПроцедуры
        |
        |Процедура Условие1ПроверкаУсловия(ТочкаМаршрутаБизнесПроцесса, Результат)
        |  Результат = Сумма > 1;
        |КонецПроцедуры
        |
        |#КонецЕсли
        |
        "#
    ));
    let n = put(&n, "условие1проверкаусловия", TEST, "\tРезультат = Сумма > 2;");
    let f = find(&n, "Условие1ПроверкаУсловия").unwrap();
    assert_eq!((f.line, body(&n, &f), n.matches("Процедура ").count()), (6, "\tРезультат = Сумма > 2;", 2));
    assert_eq!(body(&n, &find(&n, "а").unwrap()), "\tБ = 1;");
    assert_eq!(put("", "А", ACT, "\tБ();"), bsl_text! {
        |Процедура А(ТочкаМаршрутаБизнесПроцесса)
        |  Б();
        |КонецПроцедуры
        |
    });
}
/// The mockup is drawn from nothing, and the process goes by it.
#[test]
fn a_process_drawn_from_nothing_works() {
    let d = dir("new");
    let (map, module) = (d.0.join("BusinessProcesses/Продажа/Ext/Flowchart.xml"), d.0.join("BusinessProcesses/Продажа/Ext/ObjectModule.bsl"));
    std::fs::remove_file(&map).unwrap();
    let mut x = Draft::open(&map, "ru").unwrap();
    assert!(!x.changed() && x.route().unwrap().faults().is_empty() && !map.exists());
    let check = x.add_after(Some("Старт"), Step::Task).unwrap();
    let much = x.add_after(Some(&check), Step::Condition).unwrap();
    let boss = x.add_after(Some(&much), Step::Task).unwrap();
    let split = x.add_after(Some(&much), Step::Split).unwrap();
    x.join(&boss, 4, &split).unwrap();
    let join = x.add_after(Some(&split), Step::Join).unwrap();
    let load = x.add_after(Some(&split), Step::Task).unwrap();
    let bill = x.add_after(Some(&split), Step::Task).unwrap();
    let act = x.add_after(None, Step::Action).unwrap();
    for (n, t) in [(&check, "Цена"), (&boss, "Директор"), (&load, "Груз"), (&bill, "Счёт")] { x.set_title(n, t).unwrap() }
    let r = x.route().unwrap();
    apart(&r);
    let l = lines(&r);
    for w in [["Старт 4", &check], [&format!("{much} 3"), &boss], [&format!("{much} 4"), &split], [&format!("{boss} 4"), &split], [&format!("{split} 4"), &load], [&format!("{split} 4"), &bill], [&format!("{load} 4"), &join], [&format!("{bill} 4"), &join], [&format!("{join} 4"), &act], [&format!("{act} 4"), "Завершение"]] { assert!(l.contains(&w.join(" ")), "{w:?} {l:?}") }
    assert_eq!(troubles(&r, "").len(), 2, "{:?}", troubles(&r, ""));
    // conditions and actions without code
    let mut code = std::fs::read_to_string(&module).unwrap();
    let (a, b) = (format!("{much}ПроверкаУсловия"), format!("{act}Обработка"));
    code = put(&code, &a, TEST, &Test { terms: vec![Term { field: "Сумма".into(), sign: ">", value: Val::Num("1000".into()) }], any: false }.code());
    code = put(&code, &b, ACT, &Act::Set("След".into(), Val::Text("готово".into())).code());
    x.set_event(&much, "ConditionCheck", &a).unwrap();
    x.set_event(&act, "Processing", &b).unwrap();
    assert!(troubles(&x.route().unwrap(), &code).is_empty(), "{:?}", troubles(&x.route().unwrap(), &code));
    x.save().unwrap();
    std::fs::write(&module, code).unwrap();
    let i = Interp::open(&d.0, ":memory:").unwrap();
    let call = |f: &str, a: Vec<Value>| i.call_export(&format!("Путь.{f}"), a).unwrap_or_else(|x| panic!("{f}: {x}"));
    for (sum, ways) in [(5000, vec!["Цена", "Директор"]), (5, vec!["Цена"])] {
        let p = call("Начать", vec![Value::int(sum), Value::Bool(false)]);
        let open = || i.text(&call("Открытые", vec![p.clone()])).unwrap();
        for t in ways { assert_eq!(open(), t); call("Выполнить_", vec![Value::str(t), Value::str("да")]); }
        assert_eq!(open(), "Груз; Счёт");
        for t in ["Груз", "Счёт"] { call("Выполнить_", vec![Value::str(t), Value::str("да")]); }
        assert_eq!((open().as_str(), i.text(&call("Итог", vec![p.clone()])).unwrap().as_str()), ("", "готово|Да Да 0"));
    }
}
#[test]
fn ways_meet_in_a_join() {
    let mut x = Draft::open(&map("Контроль").with_file_name("нет.xml"), "ru").unwrap();
    let s = x.add_after(None, Step::Split).unwrap();
    let a = x.add_after(Some(&s), Step::Task).unwrap();
    let b = x.add_after(Some(&s), Step::Task).unwrap();
    let c = x.add_after(Some(&b), Step::Action).unwrap();
    // the second way led nowhere until there was a join
    let j = x.add_after(Some(&s), Step::Join).unwrap();
    let r = x.route().unwrap();
    apart(&r);
    let mut l = lines(&r);
    l.sort();
    let mut must = vec![format!("Старт 4 {s}"), format!("{s} 4 {a}"), format!("{s} 4 {b}"), format!("{b} 4 {c}"), format!("{a} 4 {j}"), format!("{c} 4 {j}"), format!("{j} 4 Завершение")];
    must.sort();
    assert_eq!((l, r.faults().len()), (must, 1));
}
#[test]
fn a_map_without_a_way_out_is_seen() {
    let mut x = Draft::open(&map("Контроль").with_file_name("нет.xml"), "ru").unwrap();
    let a = x.add_after(Some("Старт"), Step::Task).unwrap();
    let b = x.add_after(Some(&a), Step::Nested).unwrap();
    x.join(&b, 4, &a).unwrap();
    let t: Vec<String> = troubles(&x.route().unwrap(), "").into_iter().map(|t| t.1).collect();
    assert_eq!(t.iter().filter(|t| t.contains("нельзя дойти")).count(), 3, "{t:?}");
    assert!(t.iter().any(|t| t.contains("не указан вложенный процесс")));
}
