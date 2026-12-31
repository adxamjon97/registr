//! A form is changed as in the configurator: elements, data, commands, events. What is not touched stays to the byte.
use andoza::bsl_text;
use registr::change::Part;
use registr::form_design::Design;
use registr::form_draft::{Draft, Element, FORM, New, Place, Section, data, method_name, put_method, region};
use registr::form_words;
use registr::meta;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
/// `Form.xml` as the platform writes it: a mark at the start, CRLF, companions of elements.
fn dumped(name: &str) -> (Copy, Draft, String) {
    let to = std::env::temp_dir().join(format!("registr-form-draft-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&to).unwrap();
    let text = format!("\u{feff}{}", include_str!("form_draft/Form.xml").replace("\r\n", "\n").replace('\n', "\r\n"));
    std::fs::write(to.join("Form.xml"), &text).unwrap();
    let d = Draft::open(&to.join("Form.xml"), "ru").unwrap();
    (Copy(to), d, text)
}
fn find(d: &Draft, name: &str) -> Element { d.tree().unwrap().into_iter().find(|e| e.name == name).unwrap_or_else(|| panic!("no {name}")) }
fn id(d: &Draft, name: &str) -> i64 { find(d, name).id }
fn names(d: &Draft) -> Vec<String> { d.tree().unwrap().into_iter().map(|e| format!("{}{}", " ".repeat(e.depth), e.name)).collect() }
fn field(path: &str) -> New { New::Field { path: path.into(), tag: String::new() } }

#[test]
fn an_element_is_added_moved_and_removed() {
    let (_c, mut d, was) = dumped("move");
    assert_eq!(names(&d), ["", " ФормаКоманднаяПанель", "  ФормаЗаполнить", " Шапка", "  Контрагент", "  Дата", " Страницы", "  СтраницаТовары", "   Товары", "    ТоварыКоманднаяПанель", "    ТоварыНомерСтроки", "    ТоварыКоличество", "  СтраницаПрочее", " Комментарий"]);
    let new = d.add(&field("Объект.Склад"), Place::After(id(&d, "Контрагент"))).unwrap();
    let e = d.element(new).unwrap();
    assert_eq!((e.name.as_str(), e.tag.as_str(), e.path.as_str(), e.depth), ("Склад", "InputField", "Объект.Склад", 2));
    // what goes with it is made as the platform makes it, in lines of the same kind
    let made = ["\t\t\t\t<InputField name=\"Склад\" id=\"30\">", "\t\t\t\t\t<DataPath>Объект.Склад</DataPath>", "\t\t\t\t\t<ContextMenu name=\"СкладКонтекстноеМеню\" id=\"31\"/>", "\t\t\t\t\t<ExtendedTooltip name=\"СкладРасширеннаяПодсказка\" id=\"32\"/>", "\t\t\t\t</InputField>", ""].join("\r\n");
    assert!(d.text().contains(&made), "{}", d.text());
    assert_eq!(d.text().replace(&made, ""), was);
    // there and back
    d.shift(new, Place::Into(id(&d, "СтраницаПрочее"))).unwrap();
    assert_eq!(find(&d, "Склад").up, id(&d, "СтраницаПрочее"));
    assert!(d.text().contains("\t\t\t\t\t\t<InputField name=\"Склад\" id=\"30\">\r\n\t\t\t\t\t\t\t<DataPath>"), "{}", d.text());
    d.shift(new, Place::After(id(&d, "Контрагент"))).unwrap();
    assert_eq!(d.text().replace(&made, ""), was);
    d.remove(new).unwrap();
    assert_eq!(d.text(), was);
    // every step back, and forward
    for _ in 0..4 { assert!(d.back(false)) }
    assert!(!d.back(false) && d.text() == was && d.back(true) && d.text() != was);
}

#[test]
fn what_may_stand_where() {
    let (_c, mut d, was) = dumped("stands");
    let all = d.tree().unwrap();
    let of = |n: &str| all.iter().find(|e| e.name == n).unwrap().id;
    let bad = [(of("Контрагент"), Place::Into(of("Страницы"))), (of("Контрагент"), Place::Into(of("Товары"))), (of("ТоварыКоличество"), Place::Into(of("Шапка"))), (of("СтраницаТовары"), Place::Into(FORM)), (of("Страницы"), Place::Into(of("СтраницаПрочее"))), (of("ФормаКоманднаяПанель"), Place::Into(of("Шапка"))), (FORM, Place::Into(of("Шапка"))), (of("Контрагент"), Place::Into(of("ФормаКоманднаяПанель")))];
    for (e, p) in bad { assert!(d.may(e, p).is_err(), "{e} {p:?}"); assert!(d.shift(e, p).is_err()) }
    assert!(d.text() == was && !d.can_back(false));
    for new in [New::Plain { tag: "Page".into() }, New::Plain { tag: "ColumnGroup".into() }] { assert!(d.add(&new, Place::Into(FORM)).is_err()) }
    // Alt+Down goes out of the group and into the next one
    let (date, pages) = (of("Дата"), of("Страницы"));
    assert_eq!(Draft::next_place(&all, date, true), Some(Place::After(of("Шапка"))));
    assert_eq!(Draft::next_place(&all, date, false), Some(Place::Before(of("Контрагент"))));
    assert_eq!(Draft::next_place(&all, of("Шапка"), true), Some(Place::After(pages)));
    assert_eq!(Draft::next_place(&all, of("Комментарий"), true), None);
    assert_eq!(Draft::next_place(&all, of("СтраницаТовары"), false), None);
}

#[test]
fn new_things_of_every_kind() {
    let (_c, mut d, was) = dumped("kinds");
    let mut ids = vec![];
    for tag in ["UsualGroup", "Pages", "LabelDecoration", "PictureDecoration", "CommandBar"] { ids.push(d.add(&New::Plain { tag: tag.into() }, Place::Into(FORM)).unwrap()) }
    let page = d.add(&New::Plain { tag: "Page".into() }, Place::Into(id(&d, "Страницы"))).unwrap();
    let cols = d.add(&New::Plain { tag: "ColumnGroup".into() }, Place::Into(id(&d, "Товары"))).unwrap();
    let sum = d.add(&field("Объект.Товары.Сумма"), Place::Into(cols)).unwrap();
    assert_eq!(d.element(sum).unwrap().name, "ТоварыСумма");
    let command = New::Button { command: "Form.Command.Заполнить".into() };
    let (here, there) = (d.add(&command, Place::Into(FORM)).unwrap(), d.add(&command, Place::Into(-1)).unwrap());
    assert_eq!((d.get(here, "Type").unwrap().as_str(), d.get(there, "Type").unwrap().as_str(), d.element(here).unwrap().name.as_str()), ("UsualButton", "CommandBarButton", "Заполнить"));
    // a button becomes another one when it goes to the bar
    d.shift(here, Place::Into(-1)).unwrap();
    assert_eq!(d.get(here, "Type").unwrap(), "CommandBarButton");
    let table = d.add(&New::Table { path: "Объект.Услуги".into(), cols: vec![("Объект.Услуги.LineNumber".into(), "LabelField".into()), ("Объект.Услуги.Сумма".into(), "InputField".into())] }, Place::Into(page)).unwrap();
    let t = names(&d).join("|");
    assert!(t.contains("   Услуги|    УслугиКоманднаяПанель|    УслугиНомерСтроки|    УслугиСумма"), "{t}");
    for n in ["Услуги", "УслугиКонтекстноеМеню", "УслугиКоманднаяПанель", "УслугиРасширеннаяПодсказка", "УслугиСтрокаПоиска", "УслугиСтрокаПоискаКонтекстноеМеню", "УслугиСостояниеПросмотра", "УслугиУправлениеПоиском"] { assert_eq!(d.text().matches(&format!("name=\"{n}\"")).count(), 1, "{n}") }
    // all numbers are different
    let mut seen = std::collections::HashSet::new();
    let elements = d.text().split("<Attributes>").next().unwrap();
    assert!(elements.split(" id=\"").skip(1).all(|x| seen.insert(x.split('"').next().unwrap())));
    for x in ids.into_iter().chain([page, here, there, cols]) { d.remove(x).unwrap(); }
    assert!(d.element(table).is_err());
    assert_eq!(d.text(), was);
}

#[test]
fn a_new_name_goes_everywhere() {
    let (_c, mut d, was) = dumped("names");
    let goods = id(&d, "Товары");
    d.rename(goods, "Строки").unwrap();
    for n in ["СтрокиКонтекстноеМеню", "СтрокиКоманднаяПанель", "СтрокиРасширеннаяПодсказка"] { assert!(d.text().contains(&format!("name=\"{n}\"")), "{n}") }
    assert_eq!(d.get(id(&d, "ФормаЗаполнить"), "CommandName").unwrap(), "Form.Item.Строки.StandardCommand.Add");
    assert!(d.rename(goods, "Дата").is_err() && d.rename(goods, "Мои строки").is_err() && d.rename(-1, "Панель").is_err());
    d.rename(goods, "Товары").unwrap();
    assert_eq!(d.text(), was);
    // an attribute: paths follow
    d.rename_part(Section::Attributes, "Объект", None, "Док").unwrap();
    assert!(d.tree().unwrap().iter().all(|e| !e.path.starts_with("Объект")) && find(&d, "ТоварыКоличество").path == "Док.Товары.Количество");
    d.rename_part(Section::Commands, "Заполнить", None, "ЗаполнитьВсё").unwrap();
    assert_eq!(d.commands().unwrap()[0].name, "ЗаполнитьВсё");
    assert_eq!(d.remove(goods).unwrap(), ["ФормаЗаполнить"]);
}

#[test]
fn properties_and_events() {
    let (_c, mut d, was) = dumped("props");
    let who = id(&d, "Контрагент");
    d.set(who, "Title", "Покупатель & Ко").unwrap();
    assert!(d.text().contains("<v8:content>Покупатель &amp; Ко</v8:content>"));
    d.set(who, "ReadOnly", "true").unwrap();
    d.set(who, "AutoMarkIncomplete", "true").unwrap();
    d.set(who, "Width", "20").unwrap();
    assert!(d.set(who, "Width", "много").is_err());
    d.set(who, "Visible", "false").unwrap();
    let e = |p: &str| d.get(who, p).unwrap();
    assert_eq!((e("Title").as_str(), e("ReadOnly").as_str(), e("Visible").as_str(), e("Width").as_str()), ("Покупатель & Ко", "true", "false", "20"));
    // properties stand in the order of the platform
    let at = |t: &str| d.text().find(t).unwrap();
    assert!(at("<DataPath>Объект.Контрагент") < at("<Visible>false") && at("<Visible>false") < at("<ReadOnly>true") && at("<ReadOnly>true") < at("Покупатель"));
    assert!(d.properties(who).unwrap().len() > 40);
    for (p, v) in [("Title", ""), ("ReadOnly", "false"), ("AutoMarkIncomplete", ""), ("Width", ""), ("Visible", "true")] { d.set(who, p, v).unwrap() }
    assert_eq!(d.text(), was);
    d.set_event(who, "OnChange", Some("КонтрагентПриИзменении")).unwrap();
    d.set_event(who, "StartChoice", Some("КонтрагентНачалоВыбора")).unwrap();
    assert_eq!(d.element(who).unwrap().events.len(), 2);
    d.set_event(who, "OnChange", None).unwrap();
    d.set_event(who, "StartChoice", None).unwrap();
    assert_eq!(d.text(), was);
    let l = d.looks().unwrap();
    assert_eq!((l[0].when.as_str(), l[0].names.as_slice()), ("Объект.Проведен", &["Контрагент".to_string()][..]));
}

#[test]
fn attributes_and_commands() {
    let (_c, mut d, was) = dumped("parts");
    d.add_part(Section::Attributes, "Итоги", &[Part::Other("v8:ValueTable".into(), false)], "").unwrap();
    d.add_column("Итоги", "Сумма", &[Part::Num { digits: 15, frac: 2, plus: false }]).unwrap();
    d.add_part(Section::Commands, "Проверить", &[], "Проверить").unwrap();
    d.add_part(Section::Parameters, "Режим", &[Part::Bool], "").unwrap();
    let a = d.attributes().unwrap();
    assert_eq!((a.len(), a[0].main, a[1].name.as_str(), a[1].cols[0].title.as_str()), (2, true, "Итоги", "Сумма"));
    assert_eq!((d.commands().unwrap().len(), d.parameters().unwrap()[0].types.clone()), (2, vec![Part::Bool]));
    // a path that begins with the word is not one of the attribute
    d.add_part(Section::Attributes, "ИтогиВсе", &[Part::Bool], "").unwrap();
    d.add(&field("ИтогиВсе"), Place::Into(FORM)).unwrap();
    d.add(&New::Table { path: "Итоги".into(), cols: vec![("Итоги.Сумма".into(), String::new())] }, Place::Into(FORM)).unwrap();
    d.rename_part(Section::Attributes, "Итоги", Some("Сумма"), "Всего").unwrap();
    d.rename_part(Section::Attributes, "Итоги", None, "Свод").unwrap();
    assert_eq!((find(&d, "ИтогиСумма").path.as_str(), find(&d, "ИтогиВсе").path.as_str()), ("Свод.Всего", "ИтогиВсе"));
    assert!(d.remove_part(Section::Attributes, "Объект", None).is_err() && d.add_part(Section::Attributes, "свод", &[], "").is_err());
    d.remove(id(&d, "ИтогиВсе")).unwrap();
    d.remove(id(&d, "Итоги")).unwrap();
    for (s, n) in [(Section::Attributes, "Свод"), (Section::Attributes, "ИтогиВсе"), (Section::Commands, "Проверить"), (Section::Parameters, "Режим")] { d.remove_part(s, n, None).unwrap(); }
    assert_eq!(d.text(), was);
}

#[test]
fn a_procedure_of_an_event() {
    let e = form_words::events("InputField").iter().find(|e| e.name == "OnChange").unwrap();
    let code = bsl_text! {
        |#Область ОбработчикиСобытийФормы
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  А = 1;
        |КонецПроцедуры
        |
        |#КонецОбласти
        |
        |#Область ОбработчикиСобытийЭлементовШапкиФормы
        |
        |#КонецОбласти
    };
    let name = method_name(&code, "Склад", e);
    assert_eq!(name, "СкладПриИзменении");
    let p = put_method(&code, &name, e.at, e.params, "ОбработчикиСобытийЭлементовШапкиФормы");
    assert!(p.code.contains("ШапкиФормы\n\n&НаКлиенте\nПроцедура СкладПриИзменении(Элемент)\n\t\nКонецПроцедуры\n\n#КонецОбласти"), "{}", p.code);
    assert_eq!(p.code.lines().nth(p.line - 1), Some("\t"));
    // no region: after the last procedure; an empty module; the name is taken
    let q = put_method("Процедура А()\nКонецПроцедуры\n", "Б", "НаСервере", "Отказ", "Нет");
    assert_eq!((q.code.as_str(), q.line), ("Процедура А()\nКонецПроцедуры\n\n&НаСервере\nПроцедура Б(Отказ)\n\t\nКонецПроцедуры\n", 6));
    assert_eq!(put_method("", "Б", "НаКлиенте", "", "").line, 3);
    assert_ne!(method_name(&p.code, "Склад", e), name);
    let (_c, d, _) = dumped("region");
    let all = d.tree().unwrap();
    assert_eq!([FORM, id(&d, "Дата"), id(&d, "ТоварыКоличество")].map(|x| region(&all, x)), ["ОбработчикиСобытийФормы", "ОбработчикиСобытийЭлементовШапкиФормы", "ОбработчикиСобытийЭлементовТаблицыФормыТовары"]);
}

#[test]
fn a_picture_with_values_of_a_sample() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let cfg = Arc::new(meta::load(&root).unwrap());
    let draw = Design::new(cfg.clone()).unwrap();
    let mut seen = 0;
    for (k, o) in cfg.objects.iter().enumerate() {
        for f in std::fs::read_dir(o.dir.join("Forms")).into_iter().flatten().flatten().filter(|f| f.path().join("Ext/Form.xml").is_file()) {
            let p = f.path().join("Ext/Form.xml");
            let mut d = Draft::open(&p, "ru").unwrap();
            assert!(!d.changed());
            let was = d.text().to_string();
            let form = draw.form(&f.path(), Some(k), "Форма", d.text()).unwrap();
            let all = data(&cfg, &d.attributes().unwrap());
            assert!(!all.is_empty(), "{}", p.display());
            for i in 0..registr::form::form(&form).items.borrow().len() { let table = registr::form::form(&form).items.borrow()[i].what == registr::form::What::Table; if table { assert!(draw.interp.count_rows(&form, i).unwrap() >= 2) } }
            let new = d.add(&New::Plain { tag: "UsualGroup".into() }, Place::Into(FORM)).unwrap();
            draw.form(&f.path(), Some(k), "Форма", d.text()).unwrap();
            d.remove(new).unwrap();
            assert_eq!(d.text(), was);
            seen += 1;
        }
    }
    assert!(seen > 2, "{seen}");
}

/// All forms of a big configuration, when its folder is given: `REGISTR_FORMS=/path cargo test --release --test form_draft all_forms -- --nocapture`.
#[test]
fn all_forms_of_a_folder() {
    let Some(root) = std::env::var_os("REGISTR_FORMS").map(PathBuf::from) else { return };
    fn walk(p: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()) { if e.is_dir() { walk(&e, out) } else if e.ends_with("Ext/Form.xml") { out.push(e) } } }
    let mut all = vec![];
    walk(&root, &mut all);
    let (mut told, mut slow, mut elements, begin) = (vec![], std::time::Duration::ZERO, 0, std::time::Instant::now());
    let mut count = [0; 5];
    for p in &all {
        let bytes = std::fs::read(p).unwrap();
        let t = std::time::Instant::now();
        let mut d = Draft::open(p, "ru").unwrap();
        let tree = d.tree().unwrap();
        slow = slow.max(t.elapsed());
        elements += tree.len();
        let was = d.text().to_string();
        if was.as_bytes() == bytes { count[0] += 1 } else { told.push(format!("{}: open", p.display())) }
        let mut same = |d: &Draft, k: usize, what: &str| if d.text() == was { count[k] += 1 } else { told.push(format!("{}: {what}", p.display())) };
        let new = d.add(&New::Plain { tag: "UsualGroup".into() }, Place::Into(FORM)).unwrap();
        d.remove(new).unwrap();
        same(&d, 1, "group");
        // a field into the first group, a group of columns into the first table
        if let Some(g) = tree.iter().find(|e| e.tag == "UsualGroup" || e.tag == "Page") { let new = d.add(&New::Field { path: "ПробныйРеквизит".into(), tag: "InputField".into() }, Place::Into(g.id)).unwrap(); d.remove(new).unwrap(); }
        if let Some(g) = tree.iter().find(|e| e.tag == "Table") { let new = d.add(&New::Plain { tag: "ColumnGroup".into() }, Place::Into(g.id)).unwrap(); d.remove(new).unwrap(); }
        same(&d, 2, "field");
        // to its neighbour and back
        if let Some((a, b)) = tree.iter().filter(|e| !e.inner && e.id != FORM).find_map(|e| Some((e, tree.iter().find(|x| x.up == e.up && !x.inner && x.id != e.id && x.id != FORM)?))) {
            let k = tree.iter().filter(|x| x.up == a.up && !x.inner && x.id != FORM).position(|x| x.id == a.id).unwrap();
            assert_eq!(k, 0);
            d.shift(a.id, Place::After(b.id)).unwrap();
            d.shift(a.id, Place::Before(b.id)).unwrap();
        }
        same(&d, 3, "move");
        if let Some(e) = tree.iter().find(|e| !e.inner && e.id != FORM) { let n = e.name.clone(); d.rename(e.id, "ПробноеИмяЭлемента").unwrap(); d.rename(e.id, &n).unwrap(); }
        same(&d, 4, "rename");
    }
    println!("{} forms, {elements} elements, {:?}, the slowest is read in {slow:?}; the same after open, group, field, move, name: {count:?}", all.len(), begin.elapsed());
    for t in told.iter().take(40) { println!("{t}") }
    assert_eq!(count, [all.len(); 5]);
}

/// The same forms drawn with a sample: `REGISTR_FORMS` is the folder of a whole configuration.
#[test]
fn all_forms_are_drawn() {
    let Some(root) = std::env::var_os("REGISTR_FORMS").map(PathBuf::from) else { return };
    let cfg = Arc::new(meta::load(&root).unwrap());
    let draw = Design::new(cfg.clone()).unwrap();
    let folders = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("Ext/Form.xml").is_file()).collect::<Vec<_>>();
    let mut all: Vec<(Option<usize>, PathBuf)> = folders(root.join("CommonForms")).into_iter().map(|p| (None, p)).collect();
    all.extend(cfg.objects.iter().enumerate().flat_map(|(k, o)| folders(o.dir.join("Forms")).into_iter().map(move |p| (Some(k), p))));
    let (mut bad, mut slow, begin) = (vec![], (std::time::Duration::ZERO, PathBuf::new()), std::time::Instant::now());
    for (of, p) in &all {
        let text = std::fs::read_to_string(p.join("Ext/Form.xml")).unwrap();
        let t = std::time::Instant::now();
        if let Err(x) = draw.form(p, *of, "Форма", &text) { bad.push(format!("{}: {x}", p.display())) }
        if t.elapsed() > slow.0 { slow = (t.elapsed(), p.clone()) }
    }
    println!("{} forms are drawn in {:?}, the slowest {slow:?}; failed {}", all.len() - bad.len(), begin.elapsed(), bad.len());
    for b in bad.iter().take(30) { println!("{b}") }
    assert!(bad.is_empty());
}
