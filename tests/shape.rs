//! A configuration changes, the data of its base stay.
use andoza::bsl_text;
use registr::change::{self, Draft, Part};
use registr::db::{Db, Sql};
use registr::interp::Interp;
use registr::meta::{self, Kind};
use registr::shape::{self, What};
use std::path::{Path, PathBuf};

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
}
fn start(name: &str) -> (Dir, PathBuf, String) {
    let d = std::env::temp_dir().join(format!("registr-shape-{name}-{}", std::process::id()));
    let cfg = d.join("cfg");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &cfg);
    let base = std::env::var("REGISTR_PG").ok().map_or(d.join("b.db").to_string_lossy().into_owned(), |u| {
        // a schema of its own for each test
        let s = format!("shape_{name}_{}", std::process::id());
        Db::open(&u).unwrap().batch(&format!("DROP SCHEMA IF EXISTS \"{s}\" CASCADE; CREATE SCHEMA \"{s}\"")).unwrap();
        format!("{u}?options=-csearch_path%3D{s}")
    });
    let m = cfg.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + FILL).unwrap();
    Interp::open(&cfg, &base).unwrap().call_export("Торговля.Наполнить", vec![]).map_err(|x| x.to_string()).unwrap();
    (Dir(d), cfg, base)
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
    |  Для Каждого Д Из Новый Структура("Приход, Расход", Приход, Расход) Цикл Д.Значение.Склад = Склад.Ссылка; Д.Значение.Контрагент = Кому.Ссылка; КонецЦикла;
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
fn text(c: &Db, q: &str) -> Vec<String> { c.rows(q, &[]).unwrap().into_iter().map(|r| r.into_iter().map(|v| match v { Sql::Text(s) => s, Sql::Num(n) => n.normalize().to_string(), Sql::Int(i) => i.to_string(), Sql::Null => "NULL".into(), v => format!("{v:?}") }).collect::<Vec<_>>().join("|")).collect() }
/// What the configurator shows, then what a program does.
fn turn(cfg: &Path, base: &str) -> Vec<shape::Change> {
    let m = meta::load(cfg).unwrap();
    let c = Db::open(base).unwrap();
    let p = shape::plan(&c, &m).unwrap();
    let v = shape::changes(&c, &m, &p).unwrap();
    drop(c);
    Interp::open(cfg, base).unwrap();
    assert!(!shape::plan(&Db::open(base).unwrap(), &m).unwrap().moves());
    v
}
fn edit(cfg: &Path, k: Kind, n: &str, f: impl FnOnce(&mut Draft)) { let mut d = Draft::open(&change::file(cfg, k, n)).unwrap(); f(&mut d); d.save().unwrap() }

#[test]
fn names_and_types_change_and_data_stay() {
    let (d, cfg, base) = start("types");
    let (f, len) = ("Справочник_Товары", |n| [Part::Text { len: n, fixed: false }]);
    {
        let c = Db::open(&base).unwrap();
        let before = text(&c, &format!("SELECT COUNT(*) FROM \"{f}\""));
        assert_ne!(before, ["0"]);
        c.batch(&format!("UPDATE \"{f}\" SET \"Артикул\" = '', \"Штрихкод\" = '', \"Цена\" = '0'")).unwrap();
        for (i, (a, s, p)) in [("12", "1 500,5", "7.25"), ("АБВГД", "нет", "7.25"), ("3", "", "1234.5")].iter().enumerate() {
            c.batch(&format!("UPDATE \"{f}\" SET \"Артикул\" = '{a}', \"Штрихкод\" = '{s}', \"Цена\" = '{p}' WHERE \"Ссылка\" = (SELECT \"Ссылка\" FROM \"{f}\" ORDER BY \"Ссылка\" LIMIT 1 OFFSET {i})")).unwrap();
        }
    }
    edit(&cfg, Kind::Catalog, "Товары", |d| {
        let w = |n: &'static str| [("Attribute", n)];
        d.set_types(&w("Артикул"), &len(3)).unwrap();
        d.set_types(&w("Штрихкод"), &[Part::Num { digits: 15, frac: 2, plus: false }]).unwrap();
        d.set_types(&w("Цена"), &len(50)).unwrap();
        d.set(&w("Цена"), "Name", "ЦенаПродажи").unwrap();
        d.add(&[], "Attribute", "Вес", "ru", &[Part::Num { digits: 10, frac: 3, plus: true }]).unwrap();
        d.remove(&w("Единица")).unwrap();
    });
    let v = turn(&cfg, &base);
    let find = |n: &str| v.iter().filter(|c| c.object == "Товары" && c.field == n).map(|c| c.what.clone()).collect::<Vec<_>>();
    assert_eq!(find("Артикул"), [What::Retyped { from: "Строка, 25".into(), to: "Строка, 3".into(), lost: 1 }]);
    assert_eq!(find("Штрихкод"), [What::Retyped { from: "Строка, 13".into(), to: "Число, 2 после запятой".into(), lost: 1 }]);
    assert_eq!(find("ЦенаПродажи"), [What::Renamed { from: "Цена".into() }, What::Retyped { from: "Число, 2 после запятой".into(), to: "Строка, 50".into(), lost: 0 }]);
    assert_eq!(find("Вес"), [What::New]);
    assert!(matches!(find("Единица")[..], [What::Gone { rows }] if rows > 0), "{v:?}");
    let c = Db::open(&base).unwrap();
    assert_eq!(text(&c, &format!("SELECT \"Артикул\", \"Штрихкод\", \"ЦенаПродажи\", \"Вес\" FROM \"{f}\" ORDER BY \"Ссылка\" LIMIT 3")), ["12|1500.5|7,25|0", "АБВ|0|7,25|0", "3|0|1\u{a0}234,5|0"]);
    if !c.is_pg() { assert_eq!(std::fs::read_dir(&d.0).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("копия")).count(), 1); }
    drop(c);
    // wider types and nothing new: no work and no copy
    edit(&cfg, Kind::Catalog, "Товары", |d| d.set_types(&[("Attribute", "Артикул")], &len(30)).unwrap());
    assert_eq!(turn(&cfg, &base).iter().filter(|c| c.serious() && !matches!(c.what, What::Gone { .. })).count(), 0);
    // a number again
    edit(&cfg, Kind::Catalog, "Товары", |d| d.set_types(&[("Attribute", "ЦенаПродажи")], &[Part::Num { digits: 15, frac: 2, plus: false }]).unwrap());
    turn(&cfg, &base);
    assert_eq!(text(&Db::open(&base).unwrap(), &format!("SELECT \"ЦенаПродажи\" FROM \"{f}\" ORDER BY \"Ссылка\" LIMIT 3")), ["7.25", "7.25", "1234.5"]);
}
#[test]
fn objects_change_names_and_come_back() {
    let (_d, cfg, base) = start("names");
    let count = |t: &str| text(&Db::open(&base).unwrap(), &format!("SELECT COUNT(*) FROM \"{t}\""));
    let sum = |t: &str, f: &str| text(&Db::open(&base).unwrap(), &format!("SELECT dec_sum(\"{f}\") FROM \"{t}\""));
    let (goods, docs, rows, left) = (count("Справочник_Товары"), count("Документ_Реализация"), count("Документ_Реализация_Товары"), sum("РегистрНакопления_ОстаткиТоваров_Итоги", "Количество"));
    assert!(docs != ["0"] && rows != ["0"] && left != ["0"], "{docs:?} {rows:?} {left:?}");
    let code = [change::rename(&cfg, Kind::Document, "Реализация", "Продажа").unwrap(), change::rename(&cfg, Kind::Accum, "ОстаткиТоваров", "Запасы").unwrap()].concat();
    for p in &code { let t = std::fs::read_to_string(p).unwrap(); std::fs::write(p, t.replace("Документ.Реализация", "Документ.Продажа").replace("Документы.Реализация", "Документы.Продажа").replace("ОстаткиТоваров", "Запасы")).unwrap() }
    // two fields change places
    edit(&cfg, Kind::Catalog, "Товары", |d| for (a, b) in [("Артикул", "Временный"), ("Штрихкод", "Артикул"), ("Временный", "Штрихкод")] { d.set(&[("Attribute", a)], "Name", b).unwrap() });
    let old = text(&Db::open(&base).unwrap(), "SELECT \"Штрихкод\", \"Артикул\" FROM \"Справочник_Товары\" ORDER BY \"Ссылка\"");
    let v = turn(&cfg, &base);
    assert!(v.contains(&shape::Change { object: "Продажа".into(), field: String::new(), what: What::Renamed { from: "Реализация".into() } }), "{v:?}");
    assert_eq!(v.iter().filter(|c| c.field.is_empty()).count(), 2, "{v:?}");
    assert_eq!((count("Справочник_Товары"), count("Документ_Продажа"), count("Документ_Продажа_Товары"), sum("РегистрНакопления_Запасы_Итоги", "Количество")), (goods, docs.clone(), rows.clone(), left));
    assert_eq!(text(&Db::open(&base).unwrap(), "SELECT \"Артикул\", \"Штрихкод\" FROM \"Справочник_Товары\" ORDER BY \"Ссылка\""), old);
    assert!(!v.iter().any(|c| matches!(c.what, What::Gone { .. })), "{v:?}");
    // a table goes away with its rows, and the same configuration finds them again
    let file = change::file(&cfg, Kind::Document, "Продажа");
    let whole = std::fs::read_to_string(&file).unwrap();
    edit(&cfg, Kind::Document, "Продажа", |d| d.remove(&[("TabularSection", "Товары")]).unwrap());
    let v = turn(&cfg, &base);
    assert_eq!(v, [shape::Change { object: "Продажа, таблица Товары".into(), field: String::new(), what: What::Gone { rows: rows[0].parse().unwrap() } }]);
    std::fs::write(&file, whole).unwrap();
    assert_eq!(turn(&cfg, &base), []);
    assert_eq!(count("Документ_Продажа_Товары"), rows);
}
#[test]
fn a_name_of_what_is_gone_can_be_taken() {
    let (_d, cfg, base) = start("taken");
    let get = |f: &str| text(&Db::open(&base).unwrap(), &format!("SELECT \"{f}\" FROM \"Справочник_Товары\" ORDER BY \"Ссылка\""));
    let codes = get("Штрихкод");
    edit(&cfg, Kind::Catalog, "Товары", |d| d.remove(&[("Attribute", "Артикул")]).unwrap());
    turn(&cfg, &base);
    edit(&cfg, Kind::Catalog, "Товары", |d| d.set(&[("Attribute", "Штрихкод")], "Name", "Артикул").unwrap());
    turn(&cfg, &base);
    assert_eq!(get("Артикул"), codes);
    // made again with another type: the old data are turned
    edit(&cfg, Kind::Catalog, "Товары", |d| { d.remove(&[("Attribute", "Цена")]).unwrap(); d.add(&[], "Attribute", "Цена", "ru", &[Part::Text { len: 20, fixed: false }]).unwrap() });
    let v = turn(&cfg, &base);
    assert!(v.iter().any(|c| c.field == "Цена" && matches!(&c.what, What::Retyped { lost: 0, .. })), "{v:?}");
}
