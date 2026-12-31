//! Names of columns that a query does not name itself, wherever such a name may be used.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::meta::load;
use registr::objects::Obj;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn root() -> std::path::PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms") }
fn base() -> Interp {
    #[allow(unused_mut)]
    let mut at = ":memory:".to_string();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let s = format!("columns_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        at = format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    let i = Interp::open(&root(), &at).unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    i
}
/// The columns of the last query and its rows as texts.
fn run(i: &Interp, text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let r = i.query(text, &Rc::new(Obj::Struct(Default::default()))).unwrap_or_else(|x| panic!("{x}\n{text}"));
    let r = r.last().unwrap();
    (r.cols.iter().map(|c| c.0.clone()).collect(), r.rows.iter().map(|r| r.iter().map(|v| i.text(v).unwrap()).collect()).collect())
}
fn names(i: &Interp, text: &str) -> String { run(i, text).0.join(" ") }
fn first(i: &Interp, text: &str) -> String { run(i, text).1.iter().map(|r| r[0].clone()).collect::<Vec<_>>().join(" ") }

#[test]
fn words_after_the_table_are_joined() {
    let i = base();
    assert_eq!(names(&i, "ВЫБРАТЬ Т.Ссылка.Наименование, Т.Ссылка, Т.Код, 1, Т.Ссылка.Ссылка.Код ИЗ Справочник.Товары КАК Т"), "СсылкаНаименование Ссылка Код Поле4 СсылкаСсылкаКод");
    // the first word is a field and not a table
    assert_eq!(names(&i, "ВЫБРАТЬ Ссылка.Наименование ИЗ Справочник.Товары"), "СсылкаНаименование");
    // the table by its whole name
    assert_eq!(names(&i, "ВЫБРАТЬ Справочник.Товары.Наименование ИЗ Справочник.Товары КАК Товары"), "Наименование");
}
#[test]
fn the_same_name_gets_a_number() {
    let i = base();
    assert_eq!(names(&i, "ВЫБРАТЬ А.Ссылка, Б.Ссылка, А.Ссылка, Б.Ссылка ИЗ Справочник.Товары КАК А, Справочник.Товары КАК Б"), "Ссылка Ссылка1 Ссылка2 Ссылка3");
}
#[test]
fn such_a_name_is_seen_everywhere() {
    let i = base();
    let all = first(&i, "ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Наименование");
    assert!(all.contains("Цепь"));
    // the short name is what modules that work use, too: `Т.Ссылка.Вид` and then `Вид`
    for n in ["СсылкаНаименование", "Наименование"] {
        let inner = "ВЫБРАТЬ Т.Ссылка.Наименование ИЗ Справочник.Товары КАК Т";
        assert_eq!(first(&i, &format!("{inner} УПОРЯДОЧИТЬ ПО {n}")), all);
        assert_eq!(first(&i, &format!("{inner} ГДЕ ЛОЖЬ ОБЪЕДИНИТЬ ВСЕ {inner} УПОРЯДОЧИТЬ ПО {n}")), all);
        assert_eq!(first(&i, &format!("ВЫБРАТЬ В.{n} ИЗ ({inner}) КАК В УПОРЯДОЧИТЬ ПО В.{n}")), all);
        assert_eq!(first(&i, &format!("ВЫБРАТЬ В.{n} ИЗ ({inner} ОБЪЕДИНИТЬ {inner}) КАК В УПОРЯДОЧИТЬ ПО В.{n}")), all);
        assert_eq!(first(&i, &format!("ВЫБРАТЬ Т.Ссылка.Наименование ПОМЕСТИТЬ В ИЗ Справочник.Товары КАК Т ИНДЕКСИРОВАТЬ ПО {n}; ВЫБРАТЬ В.{n} ИЗ В КАК В УПОРЯДОЧИТЬ ПО {n}")), all);
        let totals = run(&i, &format!("{inner} УПОРЯДОЧИТЬ ПО {n} ИТОГИ ПО {n}"));
        assert_eq!((totals.0.join(" "), totals.1.len()), ("СсылкаНаименование".to_string(), 2 * run(&i, inner).1.len()));
        assert_eq!(registr::query_check::faults(&load(&root()).unwrap(), &format!("Процедура П()\n\tЗ = Новый Запрос(\"ВЫБРАТЬ В.{n} ИЗ ({inner}) КАК В\");\nКонецПроцедуры")), []);
    }
}
#[test]
fn a_name_that_was_given_has_no_short_form() {
    let i = base();
    let e = i.query("ВЫБРАТЬ В.Наименование ИЗ (ВЫБРАТЬ Т.Ссылка.Наименование КАК СсылкаНаименование ИЗ Справочник.Товары КАК Т) КАК В", &Rc::new(Obj::Struct(Default::default()))).err().unwrap().to_string();
    assert!(e.contains("Наименование"), "{e}");
}
#[test]
fn a_selection_knows_both_names() {
    let d = std::env::temp_dir().join(format!("registr-columns-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let t = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
    copy(&root(), &d);
    let m = d.join("CommonModules/Начало/Ext/Module.bsl");
    let t = std::fs::read_to_string(&m).unwrap() + bsl_text! {
        |
        |Функция Оба() Экспорт
        |  З = Новый Запрос("ВЫБРАТЬ Т.Ссылка.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = ""Цепь""");
        |  В = З.Выполнить().Выбрать();
        |  В.Следующий();
        |  Возврат В.СсылкаНаименование + В.Наименование;
        |КонецФункции
        |
    };
    std::fs::write(&m, t).unwrap();
    let i = Interp::open(&d, ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    assert!(matches!(i.call_export("Начало.Оба", vec![]).unwrap(), Value::Str(s) if &*s == "ЦепьЦепь"));
    std::fs::remove_dir_all(d).unwrap();
}
