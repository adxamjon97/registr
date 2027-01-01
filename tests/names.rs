//! A part of an object gets another name: the program goes on as before with the code that was put right.
use andoza::bsl_text;
use registr::change::{self, Draft};
use registr::form::{Ask, form};
use registr::interp::Interp;
use registr::meta::{self, Kind};
use registr::names::{self, Moved, Place};
use registr::objects::Obj;
use registr::report::Report;
use registr::ui;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
}
fn start(name: &str) -> (Dir, PathBuf) {
    let d = std::env::temp_dir().join(format!("registr-names-{name}-{}", std::process::id()));
    let cfg = d.join("cfg");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &cfg);
    let m = cfg.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + FILL).unwrap();
    (Dir(d), cfg)
}
const FILL: &str = bsl_text!(
    r#"
    |
    |Процедура Наполнить() Экспорт
    |  Единица = Справочники.Единицы.СоздатьЭлемент(); Единица.Наименование = "шт"; Единица.Записать();
    |  Склад = Справочники.Склады.СоздатьЭлемент(); Склад.Наименование = "Главный"; Склад.Записать();
    |  Кому = Справочники.Контрагенты.СоздатьЭлемент(); Кому.Наименование = "Иванов"; Кому.Записать();
    |  Приход = Документы.Поступление.СоздатьДокумент(); Приход.Дата = '20260110';
    |  Расход = Документы.Реализация.СоздатьДокумент(); Расход.Дата = '20260111';
    |  Приход.Склад = Склад.Ссылка; Приход.Контрагент = Кому.Ссылка; Расход.Склад = Склад.Ссылка; Расход.Контрагент = Кому.Ссылка;
    |  Для Н = 1 По 5 Цикл
    |    Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = "Товар " + Н; Т.Артикул = "А" + Н; Т.Штрихкод = "460" + Н; Т.Единица = Единица.Ссылка; Т.Цена = Н * 10; Т.Записать();
    |    С = Приход.Товары.Добавить(); С.Товар = Т.Ссылка; С.Количество = 10; С.Цена = 5; С.Сумма = 50;
    |    С = Расход.Товары.Добавить(); С.Товар = Т.Ссылка; С.Количество = Н; С.Цена = 10; С.Сумма = Н * 10;
    |  КонецЦикла;
    |  Приход.Записать(РежимЗаписиДокумента.Проведение);
    |  Расход.Записать(РежимЗаписиДокумента.Проведение);
    |КонецПроцедуры
    |
    "#
);
fn rename(cfg: &Path, k: Kind, object: &str, way: &[(&str, &str)], new: &str) -> Vec<Place> {
    let c = meta::load(cfg).unwrap();
    let mut d = Draft::open(&change::file(cfg, k, object)).unwrap();
    let was = d.text().to_string();
    d.set(way, "Name", new).unwrap();
    let m = names::moved(k, object, &was, d.text()).unwrap();
    assert_eq!(m, [Moved { kind: k, object: object.into(), table: if way.len() > 1 { Some(way[0].1.into()) } else { None }, old: way[way.len() - 1].1.into(), new: new.into() }]);
    d.save().unwrap();
    names::places(cfg, &c, &m).unwrap()
}
/// Goods come and go, a form is filled by hand, reports are made.
fn work(cfg: &Path, base: &Path, sale: [&str; 4]) -> Vec<String> {
    let i = Interp::open(cfg, base.to_str().unwrap()).unwrap();
    i.call_export("Торговля.Наполнить", vec![]).map_err(|x| x.to_string()).unwrap();
    let doc = i.cfg.find(Kind::Document, "реализация").unwrap();
    assert!(i.object_form(doc, None).unwrap());
    let f: Rc<Obj> = i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).unwrap();
    let item = |n: &str| form(&f).items.borrow().iter().position(|i| i.name == n).unwrap();
    let mut out = vec![];
    let [whom, .., good, n] = sale;
    i.enter(&f, item(whom), None, ui::query(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Контрагенты КАК Т").unwrap().rows[0][0].clone()).unwrap();
    i.add_row(&f, item("Товары"), false).unwrap();
    i.enter(&f, item(good), Some(0), ui::query(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Код = \"000003\"").unwrap().rows[0][0].clone()).unwrap();
    i.enter(&f, item(n), Some(0), Value::Num(4.into())).unwrap();
    for x in ["Склад", "ТоварыЦена", "ТоварыСумма", "СуммаДокумента"] { out.push(format!("{x}: {}", i.show_text(&f, item(x), x.starts_with("Товары").then_some(0)))) }
    i.command(&f, &format!("Form.StandardCommand.{}", i.standard(&f)[0].0)).unwrap();
    out.append(&mut i.messages.borrow_mut().drain(..).collect());
    assert!(!form(&f).open.get(), "{out:?}");
    for o in (0..i.cfg.objects.len()).filter(|o| i.cfg.objects[*o].kind == Kind::Report) {
        let r = Report::open(&i, o).unwrap().unwrap();
        for v in &r.variants {
            let mut s = r.setup(&i, &v.0).unwrap();
            s.span = None;
            let d = r.compose(&i, &s).unwrap_or_else(|x| panic!("{}: {x}", i.cfg.objects[o].name)).data();
            out.extend(d.rows.iter().map(|r| r.cells.values().map(|c| c.text.clone()).collect::<Vec<_>>().join("|")));
        }
    }
    out
}

const DESK: &str = "CommonForms/Касса/Ext/Form/Module.bsl";

#[test]
fn every_part_of_the_example_may_have_another_name() {
    let (d, cfg) = start("plain");
    let sale = ["Контрагент", "", "ТоварыТовар", "ТоварыКоличество"];
    let good = work(&cfg, &d.0.join("b.db"), sale);
    assert!(good.iter().any(|x| x.contains("Товар 3")), "{good:#?}");
    let c = meta::load(&cfg).unwrap();
    let mut n = 0;
    for o in &c.objects {
        if !matches!(o.kind, Kind::Catalog | Kind::Document | Kind::Accum | Kind::Enum) { continue }
        let own = Draft::open(&change::file(&cfg, o.kind, &o.name)).unwrap();
        let mut ways: Vec<Vec<(String, String)>> = vec![];
        for x in own.items(&[], "ru").unwrap() {
            if matches!(x.tag.as_str(), "Form" | "Template" | "Command") { continue }
            let w = vec![(x.tag.clone(), x.name.clone())];
            if x.tag == "TabularSection" { for y in own.items(&[(&x.tag, &x.name)], "ru").unwrap() { let mut w = w.clone(); w.push((y.tag, y.name)); ways.push(w) } }
            ways.push(w);
        }
        for w in ways {
            n += 1;
            let (d, cfg) = start(&format!("n{n}"));
            let w: Vec<(&str, &str)> = w.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
            let label = format!("{} {} {w:?}", o.kind.ru(), o.name);
            let p = rename(&cfg, o.kind, &o.name, &w, "СовсемДругоеИмя");
            names::put(&p.iter().filter(|p| p.sure).collect::<Vec<_>>()).unwrap();
            let r = std::panic::catch_unwind(|| work(&cfg, &d.0.join("b.db"), sale)).unwrap_or_else(|_| panic!("{label}"));
            assert_eq!(r, good, "{label}");
            // the path of a message is put together from pieces, the cash desk fills rows of its form from others: only a person can tell
            for x in p.iter().filter(|p| !p.sure && !p.path.ends_with(DESK)) { assert!(x.text.starts_with("Сообщение.Поле ="), "{label}: {}", x.text) }
        }
    }
    assert!(n > 40);
}

const WAS: &str = bsl_text! {
    |
    |Процедура Проба(Чужое) Экспорт
    |  Т = Справочники.Товары.НайтиПоРеквизиту("Цена", 5);
    |  Т.Цена = 1; // Т.Цена
    |  Чужое.Цена = Т.Единица;
    |  Если ТипЗнч(Чужое) = Тип("СправочникСсылка.Товары") Тогда А = Чужое.Цена; ИначеЕсли Истина Тогда А = Чужое.Цена КонецЕсли;
    |  Строки = Документы.Реализация.ПустаяСсылка().Товары;
    |  Для Каждого С Из Строки Цикл С.Цена = С.Товар.Цена; КонецЦикла;
    |  Цена = Новый Структура("Код", 1);
    |  Для Н = 1 По 2 Цикл Х.Цена = 1; Х = Т.ПолучитьОбъект(); Х.Цена = 2; Х = Строки[0]; Х.Цена = 3; КонецЦикла;
    |  З = Новый Запрос("ВЫБРАТЬ РАЗЛИЧНЫЕ Т.Цена, Т.Единица.Код, МАКСИМУМ(Т.Цена) КАК Цена
    |  |ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена > &Цена И ВЫРАЗИТЬ(&Т КАК Справочник.Товары).Цена > 0
    |  |;
    |  |ВЫБРАТЬ В.Цена, С.Цена, С.Товар.Цена ИЗ (ВЫБРАТЬ Цена ИЗ Справочник.Товары) КАК В, Документ.Реализация.Товары КАК С УПОРЯДОЧИТЬ ПО Цена");
    |  В = З.Выполнить().Выбрать(); В.Цена = В.Товар.Цена;
    |КонецПроцедуры
    |
};
#[test]
fn a_field_of_another_table_is_left_alone() {
    let (_d, cfg) = start("types");
    let m = cfg.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, WAS.replace('\n', "\r\n")).unwrap();
    let p = rename(&cfg, Kind::Catalog, "Товары", &[("Attribute", "Цена")], "Стоит");
    names::put(&p.iter().filter(|p| p.sure).collect::<Vec<_>>()).unwrap();
    let now = WAS.replace("\"Цена\", 5", "\"Стоит\", 5").replace("\tТ.Цена = 1;", "\tТ.Стоит = 1;").replace("Тогда А = Чужое.Цена; ", "Тогда А = Чужое.Стоит; ").replace("С.Товар.Цена; К", "С.Товар.Стоит; К").replace("Х.Цена = 2", "Х.Стоит = 2")
        .replace("РАЗЛИЧНЫЕ Т.Цена,", "РАЗЛИЧНЫЕ Т.Стоит КАК Цена,").replace("(Т.Цена)", "(Т.Стоит)").replace("ГДЕ Т.Цена", "ГДЕ Т.Стоит").replace(").Цена > 0", ").Стоит > 0")
        .replace("С.Товар.Цена ИЗ (ВЫБРАТЬ Цена ИЗ", "С.Товар.Стоит КАК ТоварЦена ИЗ (ВЫБРАТЬ Цена ИЗ");
    assert_eq!(std::fs::read_to_string(&m).unwrap().replace("\r\n", "\n"), now);
    let doubt: Vec<&str> = p.iter().filter(|p| !p.sure && !p.path.ends_with(DESK)).map(|p| p.text.split(' ').next().unwrap()).collect();
    assert_eq!(doubt, ["Чужое.Цена", "Если", "ВЫБРАТЬ", "В"]);
    // the same places once more: the files are others now
    assert!(names::put(&p.iter().filter(|p| p.sure).collect::<Vec<_>>()).unwrap_err().contains("изменился"));
}
