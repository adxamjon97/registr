//! The rights of a role are changed as a person does it. The file keeps every byte that was not touched, and the program understands it as the window shows it.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::role_draft::{Column, Flag, KINDS, Mark, More, RoleDraft, Rule, Template, objects, parts, rights_of, roles, tag_of};
use registr::role_try::{self, Ask};
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &str, name: &str) -> Copy {
    fn go(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { go(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
    let to = std::env::temp_dir().join(format!("registr-role-{name}-{}", std::process::id()));
    go(&Path::new(env!("CARGO_MANIFEST_DIR")).join(from), &to);
    Copy(to)
}
fn rule(text: &str) -> Rule { Rule { fields: vec![], text: text.into() } }
fn marks(d: &RoleDraft, path: &str) -> [Mark; 5] { Column::ALL.map(|c| d.column(path, c)) }

/// As the platform writes it: with its mark, tabs and both ends of lines.
const DUMP: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Rights xmlns=\"http://v8.1c.ru/8.2/roles\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"Rights\" version=\"2.20\">\r\n\t<setForNewObjects>false</setForNewObjects>\r\n\t<setForAttributesByDefault>true</setForAttributesByDefault>\r\n\t<independentRightsOfChildObjects>false</independentRightsOfChildObjects>\r\n\t<object>\r\n\t\t<name>Catalog.Товары</name>\r\n\t\t<right>\r\n\t\t\t<name>Read</name>\r\n\t\t\t<value>true</value>\r\n\t\t</right>\r\n\t\t<right>\r\n\t\t\t<name>View</name>\r\n\t\t\t<value>true</value>\r\n\t\t</right>\r\n\t</object>\r\n\t<restrictionTemplate>\r\n\t\t<name>Свои(Поле)</name>\r\n\t\t<condition>ГДЕ #Поле = &amp;Склад</condition>\r\n\t</restrictionTemplate>\r\n</Rights>";
fn dump(name: &str) -> (Copy, RoleDraft) {
    let at = Copy(std::env::temp_dir().join(format!("registr-role-{name}-{}", std::process::id())));
    std::fs::create_dir_all(at.0.join("Roles/Своя/Ext")).unwrap();
    std::fs::write(at.0.join("Roles/Своя/Ext/Rights.xml"), DUMP).unwrap();
    let d = RoleDraft::open(&at.0, "Своя").unwrap();
    (at, d)
}

#[test]
fn a_right_changes_only_its_own_lines() {
    let (at, mut d) = dump("lines");
    d.save().unwrap();
    assert_eq!(std::fs::read_to_string(at.0.join("Roles/Своя/Ext/Rights.xml")).unwrap(), DUMP);

    // a right between two others, in the order of the platform
    assert!(d.set("Catalog.Товары", "Update", true).unwrap().on.is_empty());
    let update = "\r\n\t\t<right>\r\n\t\t\t<name>Update</name>\r\n\t\t\t<value>true</value>\r\n\t\t</right>";
    let at_view = DUMP.find("\r\n\t\t<right>\r\n\t\t\t<name>View").unwrap();
    assert_eq!(d.text(), format!("{}{update}{}", &DUMP[..at_view], &DUMP[at_view..]));
    d.set("Catalog.Товары", "Update", false).unwrap();
    assert_eq!(d.text(), DUMP);

    // an object nobody spoke of stands before the templates and goes without a trace
    d.set_column("Report.Продажи", Column::See, true).unwrap();
    assert!(d.text().contains("\t</object>\r\n\t<object>\r\n\t\t<name>Report.Продажи</name>\r\n\t\t<right>\r\n\t\t\t<name>Use</name>"), "{}", d.text());
    assert!(d.text().find("Report.Продажи") < d.text().find("restrictionTemplate"));
    d.set_column("Report.Продажи", Column::See, false).unwrap();
    assert_eq!(d.text(), DUMP);

    // back and forward
    for _ in 0..4 { assert!(d.back(false)) }
    assert!(!d.back(false) && !d.changed());
    assert!(d.back(true) && d.given("Catalog.Товары", "Update") && d.changed());
}
#[test]
fn rights_bring_what_they_need_and_take_what_needs_them() {
    let (_at, mut d) = dump("needs");
    let path = "Document.Продажа";
    let moved = d.set(path, "InteractivePosting", true).unwrap();
    assert_eq!(moved.on, ["Read", "Update", "View", "Posting"]);
    assert_eq!(moved.said(), "Без этого не работает, поэтому дано тоже: Чтение, Изменение, Просмотр, Проведение");
    assert_eq!(marks(&d, path), [Mark::On, Mark::Off, Mark::Half, Mark::Off, Mark::Half]);

    // without reading nothing else is left, and the object is gone from the file
    let moved = d.set(path, "Read", false).unwrap();
    assert_eq!(moved.off, ["Update", "View", "Posting", "InteractivePosting"]);
    assert_eq!(d.text(), DUMP);

    d.set_column(path, Column::Post, true).unwrap();
    assert_eq!(d.column(path, Column::Post), Mark::On);
    d.set_column(path, Column::Add, true).unwrap();
    assert_eq!(marks(&d, path), [Mark::On, Mark::On, Mark::On, Mark::Off, Mark::On]);
    // a mark for deletion is not a deletion
    d.set_more(path, More::Mark, true).unwrap();
    assert_eq!((d.more(path, More::Mark), d.column(path, Column::Delete)), (Mark::On, Mark::Off));
    // one step for all of them
    d.back(false);
    assert_eq!(d.more(path, More::Mark), Mark::Off);
}
#[test]
fn columns_fit_the_kind() {
    let (_at, mut d) = dump("kinds");
    assert_eq!(marks(&d, "Report.Продажи"), [Mark::Off, Mark::None, Mark::None, Mark::None, Mark::None]);
    assert_eq!(marks(&d, "Catalog.Товары"), [Mark::On, Mark::Off, Mark::Off, Mark::Off, Mark::None]);
    assert_eq!(marks(&d, "SessionParameter.Склад"), [Mark::Off, Mark::None, Mark::Off, Mark::None, Mark::None]);
    assert_eq!(d.set_column("Report.Продажи", Column::See, true).unwrap().on.len(), 0);
    assert!(rights_of("Document").contains(&"UndoPosting") && !rights_of("Catalog").contains(&"Posting") && rights_of("Enum").is_empty());
    assert_eq!(tag_of("Catalog.Товары.TabularSection.Цены.Attribute.Цена"), "Attribute");
}
#[test]
fn restrictions_and_templates_are_written() {
    let (_at, mut d) = dump("rules");
    let path = "Catalog.Товары";
    d.set_column(path, Column::Add, true).unwrap();
    let with = d.text().to_string();
    d.set_rules(path, &["Read", "Insert", "Update", "Delete"], &[rule("ГДЕ Склад = &Склад\nИ Цена < 5")]).unwrap();
    assert!(d.text().contains("\t\t\t<value>true</value>\r\n\t\t\t<restrictionByCondition>\r\n\t\t\t\t<condition>ГДЕ Склад = &amp;Склад\r\nИ Цена &lt; 5</condition>\r\n\t\t\t</restrictionByCondition>\r\n\t\t</right>"), "{}", d.text());
    // what is not given is not restricted
    assert!(d.limited(path) && d.rules(path, "Delete").is_empty());
    assert_eq!(d.rules(path, "Update"), [rule("ГДЕ Склад = &Склад\nИ Цена < 5")]);

    // two of them, one for its fields
    let two = [rule("ГДЕ ИСТИНА"), Rule { fields: vec!["Цена".into(), "Код".into()], text: "ГДЕ ЛОЖЬ".into() }];
    d.set_rules(path, &["Read"], &two).unwrap();
    assert_eq!(d.rules(path, "Read"), two);
    assert!(d.text().contains("<field>Цена</field>\r\n\t\t\t\t<field>Код</field>\r\n\t\t\t\t<condition>ГДЕ ЛОЖЬ"));
    // only one of them changes: the other keeps its place
    let other = [rule("ГДЕ ЛОЖЬ"), two[1].clone()];
    d.set_rules(path, &["Read"], &other).unwrap();
    assert_eq!(d.rules(path, "Read"), other);
    d.set_rules(path, &["Read", "Insert", "Update"], &[]).unwrap();
    assert_eq!(d.text(), with);

    let new = Template { name: "Все".into(), text: "ГДЕ ИСТИНА".into() };
    d.set_template(None, Some(&new)).unwrap();
    assert!(d.set_template(None, Some(&new)).is_err() && d.set_template(None, Some(&Template { name: "Два слова".into(), text: String::new() })).is_err());
    assert_eq!(d.templates().iter().map(Template::call).collect::<Vec<_>>(), ["#Свои(\"\")", "#Все"]);
    d.set_template(Some("Все"), None).unwrap();
    assert_eq!(d.text(), with);
}
#[test]
fn a_part_follows_its_object_until_it_is_named() {
    let (_at, mut d) = dump("parts");
    let price = "Catalog.Товары.Attribute.Цена";
    assert!(d.given(price, "View") && !d.given(price, "Edit"));
    d.set(price, "View", false).unwrap();
    assert!(!d.given(price, "View") && d.given("Catalog.Товары", "View") && d.named_parts("Catalog.Товары") == [price]);
    d.set(price, "View", true).unwrap();
    assert_eq!(d.text(), DUMP);
    // a command is named whichever it is
    let print = "Catalog.Товары.Command.Печать";
    d.set(print, "View", false).unwrap();
    assert!(d.text().contains(print) && !d.given(print, "View"));
}
#[test]
fn the_flag_for_new_objects_leaves_the_old_ones_as_they_are() {
    let c = copy("examples/savdo", "flag");
    let all = objects(&c.0).unwrap();
    let mut d = RoleDraft::open(&c.0, "Продавец").unwrap();
    let was = d.text().to_string();
    let state = |d: &RoleDraft| all.iter().map(|o| d.rights(&o.path).into_iter().map(|r| d.given(&o.path, &r)).collect::<Vec<_>>()).collect::<Vec<_>>();
    let before = state(&d);
    d.set_flag(Flag::New, true, &all).unwrap();
    assert!(d.flag(Flag::New) && d.given("Catalog.Новый", "Delete"));
    assert_eq!(state(&d), before);
    d.set_flag(Flag::New, false, &all).unwrap();
    assert_eq!(state(&d), before);
    assert!(!d.given("Catalog.Новый", "Read"));
    d.back(false);
    d.back(false);
    assert_eq!(d.text(), was);
}
#[test]
fn a_file_changed_by_another_program_is_not_written_over() {
    let (at, mut d) = dump("other");
    d.set("Catalog.Товары", "Delete", true).unwrap();
    std::fs::write(at.0.join("Roles/Своя/Ext/Rights.xml"), format!("{DUMP}\r\n")).unwrap();
    assert!(d.save().unwrap_err().contains("другой программой"));
}
#[test]
fn a_role_without_a_file_gets_one() {
    let c = copy("examples/savdo", "fresh");
    std::fs::remove_dir_all(c.0.join("Roles/Продавец")).unwrap();
    let mut d = RoleDraft::open(&c.0, "Продавец").unwrap();
    assert!(!d.changed() && !d.any("Catalog.Товары"));
    d.set_column("Catalog.Товары", Column::See, true).unwrap();
    d.save().unwrap();
    let d = RoleDraft::open(&c.0, "Продавец").unwrap();
    assert_eq!(d.column("Catalog.Товары", Column::See), Mark::On);
    assert_eq!(RoleDraft::open(&c.0, "Никто").err().unwrap(), "Нет роли «Никто»");
    assert_eq!(roles(&c.0), ["Администратор", "Кассир", "Продавец"]);
}
#[test]
fn objects_and_their_parts_are_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let all = objects(&root).unwrap();
    assert_eq!((all[0].tag, all.iter().find(|o| o.path == "Document.Реализация").map(|o| o.name.as_str())), ("Configuration", Some("Реализация")));
    assert!(!all.iter().any(|o| o.path.starts_with("Enum.") || o.path.starts_with("Role.")));
    let v = parts(&root, "Document.Реализация").unwrap();
    assert!(v.contains(&"Document.Реализация.Attribute.Склад".to_string()) && v.iter().any(|p| p.starts_with("Document.Реализация.TabularSection.Товары.Attribute.")), "{v:?}");
    assert!(parts(&root, "HTTPService.Остатки").unwrap().iter().any(|p| p == "HTTPService.Остатки.URLTemplate.Товары.Method.Получить"));
}

// ---- the program understands the file as the window does

#[test]
fn the_window_and_the_program_agree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights");
    let i = Interp::open(&root, &std::env::temp_dir().join(format!("registr-role-agree-{}.db", std::process::id())).to_string_lossy()).unwrap();
    let ask = "Р = ПравоДоступа(\"{right}\", Метаданные.{object}, Метаданные.Роли.{role});";
    let mut seen = 0;
    for role in roles(&root) {
        let d = RoleDraft::open(&root, &role).unwrap();
        for (path, object) in [("Catalog.Товары", "Справочники.Товары"), ("Document.Накладная", "Документы.Накладная"), ("AccumulationRegister.Остатки", "РегистрыНакопления.Остатки"), ("Constant.Секрет", "Константы.Секрет"), ("Catalog.Товары.Attribute.Цена", "Справочники.Товары.Реквизиты.Цена")] {
            for right in rights_of(tag_of(path)) {
                let text = ask.replace("{right}", right).replace("{object}", object).replace("{role}", &role);
                let v = i.call_export("Код.Пуск", vec![Value::str(&text)]).map(|v| i.text(&v).unwrap().to_string()).unwrap();
                assert_eq!(v == "Да", d.given(path, right), "{role} {path} {right}");
                seen += 1;
            }
        }
    }
    assert!(seen > 300, "{seen}");
}

// ---- a restriction is tried

fn base(name: &str) -> (PathBuf, Copy) {
    let at = Copy(std::env::temp_dir().join(format!("registr-role-try-{name}-{}", std::process::id())));
    std::fs::create_dir_all(&at.0).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights");
    Interp::open(&root, &at.0.join("base.db").to_string_lossy()).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    (root, at)
}
fn ask(root: &Path, base: &Path, object: &str, text: &str, values: &[(&str, &str)]) -> Ask {
    let role = RoleDraft::open(root, "Менеджер").unwrap().text().to_string();
    Ask { cfg: Arc::new(registr::meta::load(root).unwrap()), base: base.to_string_lossy().into(), role, object: object.into(), text: text.into(), values: values.iter().map(|v| (v.0.to_string(), v.1.to_string())).collect() }
}
#[test]
fn rows_that_a_restriction_leaves_are_counted() {
    let (root, at) = base("rows");
    let file = at.0.join("base.db");
    let rows = |object: &str, text: &str, values: &[(&str, &str)]| role_try::count(&ask(&root, &file, object, text, values), |_| ()).map(|t| t.rows);
    let before = std::fs::read(&file).unwrap();
    assert_eq!(rows("Catalog.Товары", "ГДЕ Организация.Наименование = \"Наша\"", &[]), Ok(Some((1, 3))));
    // the session module sets this one, and a template works as in the program
    assert_eq!(rows("Catalog.Товары", "ГДЕ Организация В (&МоиОрганизации)", &[]), Ok(Some((1, 3))));
    assert_eq!(rows("Catalog.Товары", "#ПоОрганизации(\"Организация\")", &[]), Ok(Some((1, 3))));
    assert_eq!(rows("Document.Накладная", "ГДЕ ИСТИНА", &[]), Ok(Some((6, 6))));
    // a value that was typed
    assert_eq!(rows("Catalog.Товары", "ГДЕ Организация В (&МоиОрганизации)", &[("МоиОрганизации", "Чужая")]), Ok(Some((2, 3))));
    let t = role_try::count(&ask(&root, &file, "Catalog.Товары", "ГДЕ Организация В (&МоиОрганизации)", &[]), |_| ()).unwrap();
    assert_eq!(t.params, [role_try::Param { name: "МоиОрганизации".into(), value: Some("Наша".into()) }]);
    assert_eq!(std::fs::read(&file).unwrap(), before);
}
#[test]
fn a_parameter_that_is_not_set_is_named_instead_of_a_number() {
    let c = copy("tests/rights", "unset");
    let (_, at) = base("unset");
    std::fs::write(c.0.join("Ext/SessionModule.bsl"), "").unwrap();
    let t = role_try::count(&ask(&c.0, &at.0.join("base.db"), "Catalog.Товары", "ГДЕ Организация В (&МоиОрганизации)", &[]), |_| ()).unwrap();
    assert_eq!((t.rows, t.params), (None, vec![role_try::Param { name: "МоиОрганизации".into(), value: None }]));
}
#[test]
fn the_session_module_writes_nothing_while_rows_are_counted() {
    let c = copy("tests/rights", "still");
    let (_, at) = base("still");
    // the temporary folder is open to the safe mode, this one is not
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("role-written-{}.txt", std::process::id()));
    let module = bsl_text! {r#"
        |Процедура УстановкаПараметровСеанса(Имена)
        |  Т = Новый ТекстовыйДокумент;
        |  Т.Записать("{file}");
        |КонецПроцедуры
    "#}.replace("{file}", &out.to_string_lossy());
    std::fs::write(c.0.join("Ext/SessionModule.bsl"), module).unwrap();
    let t = role_try::count(&ask(&c.0, &at.0.join("base.db"), "Catalog.Товары", "ГДЕ Организация В (&МоиОрганизации)", &[]), |_| ()).unwrap();
    assert_eq!((t.rows, out.exists()), (None, false));
}
#[test]
fn a_wrong_restriction_is_told_in_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights");
    let cfg = registr::meta::load(&root).unwrap();
    let role = RoleDraft::open(&root, "Менеджер").unwrap().text().to_string();
    let bad = |text: &str| role_try::check(&cfg, &role, "Catalog.Товары", text).err().unwrap_or_default();
    assert_eq!(bad("ГДЕ Организация В (&МоиОрганизации)"), "");
    assert_eq!(bad("Организация.Наименование = \"Наша\""), "");
    assert_eq!(bad("Товары ГДЕ Товары.Организация В (&МоиОрганизации)"), "");
    assert_eq!(bad("#ПоОрганизации(\"Организация\")"), "");
    assert_eq!(bad(" "), "Напишите условие");
    assert_eq!(bad("ГДЕ Организация В (&Чужие)"), "Нет параметра сеанса «Чужие»");
    assert_eq!(bad("#Нет()"), "Нет шаблона «Нет» в этой роли");
    let field = bad("ГДЕ ИСТИНА\nИ Склад = 1");
    assert!(field.starts_with("Строка 2: ") && field.contains("Склад"), "{field}");
    assert!(!bad("ГДЕ (Организация").is_empty());
}

// ---- a big configuration: REGISTR_CF names the folder of its dump, it is only read

#[test]
#[ignore = "нужна выгрузка: REGISTR_CF=<папка>"]
fn every_role_of_a_big_configuration_keeps_its_bytes() {
    let Ok(root) = std::env::var("REGISTR_CF") else { return };
    let root = Path::new(&root);
    let t = std::time::Instant::now();
    let all = objects(root).unwrap();
    println!("объектов {}, видов {}, {:?}", all.len(), KINDS.iter().filter(|k| all.iter().any(|o| o.tag == k.0)).count(), t.elapsed());
    let (mut strange, mut worst) = (std::collections::BTreeSet::new(), std::time::Duration::ZERO);
    let v = roles(root);
    for r in &v {
        let mut d = RoleDraft::open(root, r).unwrap();
        let file = root.join("Roles").join(r).join("Ext/Rights.xml");
        assert!(!d.changed());
        let was = d.text().to_string();
        if file.exists() { assert_eq!(std::fs::read_to_string(&file).unwrap(), was) }
        strange.extend(d.strange());
        // whatever is changed comes back
        let some: Vec<_> = all.iter().filter(|o| d.any(&o.path)).take(40).chain(all.iter().filter(|o| o.tag == "Document").take(3)).collect();
        for o in some {
            for c in Column::ALL {
                if d.column(&o.path, c) == Mark::None { continue }
                let (on, t) = (d.column(&o.path, c) != Mark::On, std::time::Instant::now());
                d.set_column(&o.path, c, on).unwrap();
                worst = worst.max(t.elapsed());
                assert_eq!(d.column(&o.path, c), if on { Mark::On } else { Mark::Off }, "{r} {} {c:?}", o.path);
            }
        }
        while d.back(false) {}
        assert!(d.text() == was, "{r}");
    }
    println!("ролей {}, самая долгая правка {worst:?}, незнакомые права: {strange:?}", v.len());
}
