//! Two dumps are compared and merged as a person does it. The second one is a changed copy of `examples/savdo`.
use andoza::bsl_text;
use registr::change::{self, Draft, Part};
use registr::compare::{Comparison, Mark, What, Who};
use registr::compare_side::{Other, Progress};
use registr::join::Pick;
use registr::merge::{undo, undoable, Links, Missing, Plan, Rule, Stop};
use registr::meta::{self, Kind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Our copy in `own`, another one in `other`; old versions of files go beside them.
struct Two { dir: PathBuf, own: PathBuf, other: PathBuf }
impl Drop for Two { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
impl Two {
    fn new(name: &str) -> Self {
        static CACHE: std::sync::Once = std::sync::Once::new();
        CACHE.call_once(|| std::env::set_var("REGISTR_CACHE", std::env::temp_dir().join(format!("registr-compare-cache-{}", std::process::id()))));
        let dir = std::env::temp_dir().join(format!("registr-compare-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Self { own: dir.join("own"), other: dir.join("other"), dir };
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
        copy(&from, &t.own);
        copy(&from, &t.other);
        t
    }
    fn compare(&self) -> Comparison { Comparison::run(&self.own, &Other::Folder { path: self.other.clone() }, &Progress::default()).unwrap() }
    fn write(&self, side: &Path, file: &str, t: &str) { let p = side.join(file); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() }
    fn read(&self, file: &str) -> String { std::fs::read_to_string(self.own.join(file)).unwrap() }
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> { files(&self.own) }
    /// Both folders without a trace of the work.
    fn clean(&self) -> bool { std::fs::read_dir(&self.dir).unwrap().count() == 2 }
}
fn files(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn go(top: &Path, d: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { go(top, &p, out) } else { out.insert(p.strip_prefix(top).unwrap().into(), std::fs::read(&p).unwrap()); } } }
    let mut out = BTreeMap::new();
    go(d, d, &mut out);
    out
}
fn merge(c: &Comparison, p: &Plan) -> Result<usize, Stop> { c.merge(p, Links::Checked, &Progress::default()).map(|d| d.files) }
fn titles(c: &Comparison) -> Vec<String> { c.nodes.iter().map(|x| format!("{}{} {}", "  ".repeat(x.depth), match x.mark { Mark::Added => "+", Mark::Removed => "-", Mark::Changed => "~" }, x.title)).collect() }
fn at(c: &Comparison, title: &str) -> usize { c.nodes.iter().position(|x| x.title == title).unwrap_or_else(|| panic!("{title}: {:#?}", titles(c))) }
fn goods(d: &Path) -> PathBuf { change::file(d, Kind::Catalog, "Товары") }

#[test]
fn equal_dumps_have_no_differences() {
    let t = Two::new("equal");
    let c = t.compare();
    assert!(c.nodes.is_empty() && c.counts.same > 10, "{:?} {:#?}", c.counts, titles(&c));
    assert!(c.html().unwrap().contains("Различий нет"));
}

#[test]
fn ends_of_lines_are_not_a_difference() {
    let t = Two::new("crlf");
    let p = goods(&t.other);
    std::fs::write(&p, std::fs::read_to_string(&p).unwrap().replace('\n', "\r\n")).unwrap();
    assert!(t.compare().nodes.is_empty());
}

#[test]
fn differences_make_a_tree() {
    let t = Two::new("tree");
    let mut d = Draft::open(&goods(&t.other)).unwrap();
    d.add(&[], "Attribute", "Скидка", "ru", &[Part::Num { digits: 5, frac: 2, plus: true }]).unwrap();
    d.set(&[("Attribute", "Цена")], "FillChecking", "ShowError").unwrap();
    d.save().unwrap();
    change::create(&t.other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    change::create(&t.own, Kind::Constant, "СтарыйКурс", "Старый курс", "ru").unwrap();
    let c = t.compare();
    assert_eq!((c.counts.changed, c.counts.added, c.counts.removed), (1, 1, 1));
    assert_eq!(titles(&c), ["- Константа.СтарыйКурс", "+ Справочник.Полки", "~ Справочник.Товары", "  ~ Реквизит «Цена»", "    + Проверка заполнения", "  + Реквизит «Скидка»"]);
    assert_eq!(c.texts(at(&c, "Проверка заполнения")).unwrap(), ["", "ShowError"]);
}

/// Everything taken: nothing is left to compare, and one action brings the old files back to the last byte.
#[test]
fn all_taken_is_the_other_dump_and_it_goes_back() {
    let t = Two::new("take");
    let mut d = Draft::open(&goods(&t.other)).unwrap();
    d.add(&[], "TabularSection", "Аналоги", "ru", &[]).unwrap();
    d.add(&[("TabularSection", "Аналоги")], "Attribute", "Товар", "ru", &[Part::Ref("Catalog".into(), "Товары".into())]).unwrap();
    d.remove(&[("Attribute", "Единица")]).unwrap();
    d.save().unwrap();
    change::create(&t.other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    change::create(&t.own, Kind::Constant, "СтарыйКурс", "Старый курс", "ru").unwrap();
    t.write(&t.other, "Catalogs/Товары/Ext/ManagerModule.bsl", "Процедура А() Экспорт\nКонецПроцедуры\n");
    let was = t.files();
    let c = t.compare();
    let r = c.merge(&Plan::of(&c, Some(Rule::Take)), Links::Allowed, &Progress::default()).unwrap();
    assert!(r.files >= 4 && t.clean(), "{r:?}");
    let left = t.compare();
    assert!(left.nodes.is_empty(), "{:#?}", titles(&left));
    meta::load(&t.own).unwrap();

    assert!(undoable(&t.own));
    assert_eq!(undo(&t.own).unwrap(), r.files);
    assert!(t.files() == was && !undoable(&t.own));
}

#[test]
fn nothing_but_the_chosen_place_changes() {
    let t = Two::new("place");
    let mut d = Draft::open(&goods(&t.other)).unwrap();
    d.add(&[], "Attribute", "Скидка", "ru", &[Part::Bool]).unwrap();
    d.set_title(&[("Attribute", "Цена")], "ru", "Другая").unwrap();
    d.save().unwrap();
    let was = t.read("Catalogs/Товары.xml");
    let c = t.compare();
    let mut p = Plan::of(&c, Some(Rule::Keep));
    p.set(&c, at(&c, "Реквизит «Скидка»"), Rule::Take);
    assert_eq!(merge(&c, &p), Ok(1));
    let now = t.read("Catalogs/Товары.xml");
    let new: Vec<&str> = now.lines().filter(|l| !was.contains(l)).collect();
    assert!(new.len() == 1 && new[0].contains("Скидка") && now.lines().count() == was.lines().count() + 1, "{new:?}");
}

/// The same uuid under another name is one change, and what names the object in our files follows it.
#[test]
fn a_renamed_object_is_one_change() {
    let t = Two::new("rename");
    change::rename(&t.other, Kind::Catalog, "Товары", "Номенклатура").unwrap();
    let c = t.compare();
    let n = at(&c, "Справочник.Товары → Номенклатура");
    assert_eq!((c.nodes[n].mark, c.counts.added, c.counts.removed), (Mark::Changed, 0, 0));
    merge(&c, &Plan::of(&c, Some(Rule::Take))).unwrap();
    assert!(goods(&t.own).metadata().is_err() && change::file(&t.own, Kind::Catalog, "Номенклатура").is_file());
    let left = t.compare();
    assert!(left.nodes.is_empty(), "{:#?}", titles(&left));
}

#[test]
fn methods_changed_on_both_sides_wait_for_a_person() {
    let t = Two::new("dispute");
    const FILE: &str = "CommonModules/Скидки/Ext/Module.bsl";
    const HEAD: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" version="2.18"><CommonModule uuid="11111111-1111-4111-8111-111111111111"><Properties><Name>Скидки</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"#;
    for d in [&t.own, &t.other] {
        t.write(d, "CommonModules/Скидки.xml", HEAD);
        let p = d.join("Configuration.xml");
        let x = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, x.replacen("<ChildObjects>", "<ChildObjects><CommonModule>Скидки</CommonModule>", 1)).unwrap();
    }
    t.write(&t.own, FILE, &bsl_text! {
        |Функция Сумма(Строка) Экспорт
        |  Возврат Строка.Цена;
        |КонецФункции
        |
        |Процедура Чек(Документ) Экспорт
        |КонецПроцедуры
    });
    t.write(&t.other, FILE, &bsl_text! {
        |Функция Сумма(Строка) Экспорт
        |  Возврат Строка.Цена - Строка.Скидка;
        |КонецФункции
        |
        |Процедура Новая() Экспорт
        |КонецПроцедуры
    });
    let was = t.files();
    let c = t.compare();
    let n = at(&c, "Модуль");
    let mut p = Plan::of(&c, None);
    let Err(Stop::Disputes { all }) = merge(&c, &p) else { panic!() };
    assert_eq!((all.len(), all[0].node, all[0].title.as_str()), (1, n, "ОбщийМодуль.Скидки, Модуль, Сумма"));
    assert!(t.files() == was && t.clean());

    p.settled.insert((n, all[0].place), Pick::Other);
    assert_eq!(merge(&c, &p), Ok(1));
    let now = t.read(FILE);
    assert!(["Скидка;", "Процедура Чек", "Процедура Новая"].iter().all(|x| now.contains(x)) && !now.contains("Возврат Строка.Цена;"), "{now}");
}

/// A register comes with a field of a type that nobody has taken.
#[test]
fn links_to_what_is_not_taken_are_named_before() {
    let t = Two::new("links");
    change::create(&t.other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    let mut d = Draft::open(&goods(&t.other)).unwrap();
    d.add(&[], "Attribute", "Склад", "ru", &[Part::Ref("Catalog".into(), "Полки".into())]).unwrap();
    d.save().unwrap();
    let was = t.files();
    let c = t.compare();
    let mut p = Plan::of(&c, None);
    let n = at(&c, "Справочник.Полки");
    p.set(&c, n, Rule::Keep);
    assert_eq!(merge(&c, &p), Err(Stop::Missing { all: vec![Missing { what: "Справочник.Полки".into(), files: vec!["Catalogs/Товары.xml".into()], node: Some(n) }] }));
    assert!(t.files() == was && t.clean());
    p.set(&c, n, Rule::Take);
    merge(&c, &p).unwrap();
}

#[test]
fn an_object_that_is_needed_does_not_go() {
    let t = Two::new("needed");
    change::create(&t.own, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    t.write(&t.own, "Catalogs/Товары/Ext/ManagerModule.bsl", "Процедура А()\n\tХ = Справочники.Полки;\nКонецПроцедуры\n");
    let c = t.compare();
    let mut p = Plan::of(&c, Some(Rule::Keep));
    p.set(&c, at(&c, "Справочник.Полки"), Rule::Take);
    let Err(Stop::Missing { all }) = merge(&c, &p) else { panic!() };
    assert_eq!((all[0].what.as_str(), all[0].files.join(" ").as_str()), ("Справочник.Полки", "Catalogs/Товары/Ext/ManagerModule.bsl"));
}

#[test]
fn a_dump_that_does_not_load_changes_nothing() {
    let t = Two::new("broken");
    change::create(&t.other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    // an object without its number
    let p = change::file(&t.other, Kind::Catalog, "Полки");
    std::fs::write(&p, std::fs::read_to_string(&p).unwrap().replacen(" uuid=\"", " no=\"", 1)).unwrap();
    let was = t.files();
    let c = t.compare();
    let Err(Stop::Failed { why }) = merge(&c, &Plan::of(&c, None)) else { panic!() };
    assert!(why.contains("не загружается") && why.contains("Полки") && t.files() == was && t.clean() && !undoable(&t.own), "{why}");
}

#[test]
fn work_done_after_is_not_lost() {
    let t = Two::new("after");
    t.write(&t.other, "Catalogs/Товары/Ext/ManagerModule.bsl", "Процедура А()\nКонецПроцедуры\n");
    let c = t.compare();
    merge(&c, &Plan::of(&c, None)).unwrap();
    // the same comparison is old now
    assert!(matches!(merge(&c, &Plan::of(&c, None)), Err(Stop::Failed { why }) if why.contains("Сравните заново")));
    t.write(&t.own, "Catalogs/Товары/Ext/ManagerModule.bsl", "// моя правка\n");
    assert!(undo(&t.own).unwrap_err().contains("Catalogs/Товары/Ext/ManagerModule.bsl"));
    assert_eq!(t.read("Catalogs/Товары/Ext/ManagerModule.bsl"), "// моя правка\n");
}

fn git(d: &Path, a: &[&str]) { assert!(Command::new("git").arg("-C").arg(d).args(a).env("GIT_CONFIG_GLOBAL", "/dev/null").status().unwrap().success(), "{a:?}") }
/// With a common ancestor it is known who has changed what, and only the same place of both is a dispute.
#[test]
fn a_branch_is_joined_by_the_common_ancestor() {
    let t = Two::new("branch");
    const MODULE: &str = "Catalogs/Товары/Ext/ManagerModule.bsl";
    git(&t.dir, &["init", "-q", "-b", "main"]);
    for a in [["user.name", "Т"], ["user.email", "t@example.ru"], ["commit.gpgsign", "false"], ["core.autocrlf", "false"]] { git(&t.dir, &["config", a[0], a[1]]) }
    let commit = |m: &str| { git(&t.dir, &["add", "-A"]); git(&t.dir, &["commit", "-q", "-m", m]) };
    t.write(&t.own, MODULE, "Процедура А()\n\tх = 1;\n\ty = 1;\n\tz = 1;\nКонецПроцедуры\n");
    commit("Начало");
    git(&t.dir, &["checkout", "-q", "-b", "feature"]);
    t.write(&t.own, MODULE, "Процедура А()\n\tх = 2;\n\ty = 1;\n\tz = 1;\nКонецПроцедуры\n");
    let mut d = Draft::open(&goods(&t.own)).unwrap();
    d.set_title(&[("Attribute", "Цена")], "ru", "Из ветки").unwrap();
    d.set_title(&[], "ru", "Ветка").unwrap();
    d.save().unwrap();
    commit("Ветка");
    git(&t.dir, &["checkout", "-q", "main"]);
    t.write(&t.own, MODULE, "Процедура А()\n\tх = 1;\n\ty = 1;\n\tz = 3;\nКонецПроцедуры\n");
    let mut d = Draft::open(&goods(&t.own)).unwrap();
    d.set_title(&[("Attribute", "Артикул")], "ru", "Наш").unwrap();
    d.set_title(&[], "ru", "Главная").unwrap();
    d.save().unwrap();
    commit("Главная");

    let other = Other::of(&t.own, "feature").unwrap();
    assert_eq!(other, Other::Git { name: "feature".into() });
    let c = Comparison::run(&t.own, &other, &Progress::default()).unwrap();
    let by = |up: &str| { let n = at(&c, up); c.under(n).map(|k| (c.nodes[k].title.clone(), c.nodes[k].who)).collect::<Vec<_>>() };
    assert!(c.traced());
    assert_eq!((by("Реквизит «Цена»"), by("Реквизит «Артикул»")), (vec![("Синоним".into(), Who::Other)], vec![("Синоним".into(), Who::Own)]));
    let mut p = Plan::of(&c, Some(Rule::Join));
    let Err(Stop::Disputes { all }) = merge(&c, &p) else { panic!() };
    assert_eq!((all.len(), all[0].title.as_str(), all[0].own.as_str(), all[0].other.as_str()), (1, "Справочник.Товары, Синоним", "Главная", "Ветка"));
    p.settled.insert((all[0].node, 0), Pick::Own);
    merge(&c, &p).unwrap();
    assert_eq!(t.read(MODULE), "Процедура А()\n\tх = 2;\n\ty = 1;\n\tz = 3;\nКонецПроцедуры\n");
    let x = t.read("Catalogs/Товары.xml");
    assert!(["Из ветки", "Наш", "Главная"].iter().all(|w| x.contains(w)) && !x.contains(">Ветка<"));
    assert!(Other::of(&t.own, "--output=x").is_err() && Other::of(&t.own, "нет-такой").is_err());
}

#[test]
fn a_right_is_a_line_of_its_own() {
    let t = Two::new("rights");
    let role = std::fs::read_dir(t.own.join("Roles")).unwrap().flatten().map(|e| e.path().join("Ext/Rights.xml")).find(|p| p.is_file()).unwrap();
    let rel = role.strip_prefix(&t.own).unwrap().to_str().unwrap().to_string();
    let x = t.read(&rel);
    t.write(&t.other, &rel, &x.replacen("</Rights>", "<object><name>Catalog.Товары.Command.Х</name><right><name>View</name><value>true</value></right></object></Rights>", 1));
    let c = t.compare();
    let n = at(&c, "Справочник.Товары.Команда.Х");
    assert_eq!((c.nodes[n].what, c.nodes[n].mark), (What::Right, Mark::Added));
    merge(&c, &Plan::of(&c, None)).unwrap();
    assert!(t.read(&rel).contains("Catalog.Товары.Command.Х") && t.compare().nodes.is_empty());
}

/// `edtconv` is not here: it is said, with what to do.
#[cfg(unix)]
#[test]
fn a_cf_file_goes_through_the_converter() {
    use std::os::unix::fs::PermissionsExt;
    let t = Two::new("cf");
    let cf = t.dir.join("Новая.cf");
    std::fs::write(&cf, "cf").unwrap();
    let say = |converter: &Path| Command::new(env!("CARGO_BIN_EXE_registr")).arg("compare").arg(&t.own).arg(&cf).env("REGISTR_EDTCONV", converter).env("REGISTR_CACHE", t.dir.join("cache")).output().unwrap();
    let o = say(&t.dir.join("нет"));
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stderr).contains("edtconv")), (Some(1), true), "{o:?}");
    let tool = t.dir.join("edtconv");
    std::fs::write(&tool, format!("#!/bin/sh\n[ \"$1\" = estimate ] && echo '{{\"ms\":1}}' && exit 0\ncp -r '{}' \"$3\"\n", t.other.display())).unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = say(&tool);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
}

#[test]
fn the_terminal_has_its_codes() {
    let t = Two::new("cli");
    let run = |a: &[&str]| { let o = Command::new(env!("CARGO_BIN_EXE_registr")).args(a).env("REGISTR_CACHE", t.dir.join("cache")).output().unwrap(); (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))) };
    let (own, other, html) = (t.own.to_str().unwrap(), t.other.to_str().unwrap(), t.dir.join("r.html"));
    assert_eq!(run(&["compare", own, other]).0, 0);
    change::create(&t.other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    let mut d = Draft::open(&goods(&t.other)).unwrap();
    d.set_title(&[], "ru", "Новые <товары>").unwrap();
    d.save().unwrap();
    let (code, said) = run(&["compare", own, other, "--report", html.to_str().unwrap()]);
    assert!(code == 3 && said.contains("+ Справочник.Полки"), "{said}");
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(page.contains("Новые &lt;товары&gt;") && page.matches("<details>").count() == page.matches("</details>").count() && !page.contains("http"));
    // without an ancestor two headings are a dispute
    let was = t.files();
    let (code, said) = run(&["merge", own, other]);
    assert!(code == 3 && said.contains("Справочник.Товары, Синоним") && t.files() == was, "{said}");
    assert_eq!(run(&["merge", own, other, "--take"]).0, 0);
    assert_eq!(run(&["compare", own, other]).0, 0);
    assert_eq!(run(&["merge", own, "--undo"]).0, 0);
    assert!(t.files() == was);
}
