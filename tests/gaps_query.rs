//! Queries of large configurations: sections among the fields of a union, an order by fields that are not chosen.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A copy of `tests/forms` with a second document `Возврат` like `Заказ`, and the module `Проба`: `Строки(Запрос)` gives rows as a text.
struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const MODULE: &str = bsl_text!(
    r#"
    |Функция Строки(Текст) Экспорт
    |Запрос = Новый Запрос(Текст);
    |Запрос.УстановитьПараметр("Знак", -1);
    |Т = Запрос.Выполнить().Выгрузить();
    |Ответ = "";
    |Для Каждого С Из Т Цикл
    |Ответ = Ответ + ?(Ответ = "", "", "; ");
    |Для Каждого К Из Т.Колонки Цикл
    |З = С[К.Имя];
    |Если ТипЗнч(З) = Тип("ТаблицаЗначений") Тогда
    |Ответ = Ответ + "[";
    |Для Каждого В Из З Цикл
    |Для Каждого П Из З.Колонки Цикл
    |Ответ = Ответ + П.Имя + "=" + Строка(В[П.Имя]) + " ";
    |КонецЦикла;
    |КонецЦикла;
    |Ответ = Ответ + "]";
    |Иначе
    |Ответ = Ответ + Строка(З) + " ";
    |КонецЕсли;
    |КонецЦикла;
    |КонецЦикла;
    |Возврат Ответ;
    |КонецФункции
    |Процедура Возвраты() Экспорт
    |В = Документы.Возврат.СоздатьДокумент();
    |В.Дата = Дата(2025, 5, 2);
    |В.Клиент = Справочники.Клиенты.НайтиПоНаименованию("ООО «Восток»");
    |С = В.Товары.Добавить();
    |С.Товар = Справочники.Товары.НайтиПоНаименованию("Цепь");
    |С.Количество = 7;
    |В.СуммаДокумента = 700;
    |В.Записать();
    |КонецПроцедуры
    |
    "#
);
impl Copy {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let c = Self(std::env::temp_dir().join(format!("registr-gapsq-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &c.0);
        let order = std::fs::read_to_string(c.0.join("Documents/Заказ.xml")).unwrap();
        c.write("Documents/Возврат.xml", &order.replace("Заказ", "Возврат").replace("uuid=\"0", "uuid=\"1").replace("uuid=\"a", "uuid=\"b"));
        c.write("CommonModules/Проба.xml", "<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><CommonModule><Properties><Name>Проба</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>");
        c.write("CommonModules/Проба/Ext/Module.bsl", MODULE);
        c
    }
    fn write(&self, at: &str, text: &str) { let p = self.0.join(at); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    /// The base in memory, or with `REGISTR_PG=postgres://…` in a new schema.
    fn open(&self) -> Interp {
        let i = self.base();
        for m in ["Начало.Заполнить", "Проба.Возвраты"] { i.call_export(m, vec![]).unwrap(); }
        i
    }
    fn base(&self) -> Interp {
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            let s = self.0.file_name().unwrap().to_string_lossy().replace('-', "_");
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
            return Interp::open(&self.0, &format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" })).unwrap();
        }
        Interp::open(&self.0, ":memory:").unwrap()
    }
}
/// Rows of a query as a text, or its error.
fn rows(i: &Interp, q: &str) -> String { i.call_export("Проба.Строки", vec![Value::str(q)]).and_then(|v| i.text(&v)).map_or_else(|x| format!("ошибка: {x}"), |t| t.replace('\u{a0}', "").replace(" ;", ";").trim().into()) }

const ALL: &str = "ВЫБРАТЬ З.Клиент КАК К, З.СуммаДокумента КАК С ИЗ Документ.Заказ КАК З ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ В.Клиент, В.СуммаДокумента ИЗ Документ.Возврат КАК В";

#[test]
fn an_order_by_an_attribute_of_a_named_field() {
    let c = Copy::new();
    let i = c.open();
    let by = |fields: &str, rest: &str| rows(&i, &format!("ВЫБРАТЬ {fields} ИЗ Документ.Заказ КАК З {rest}"));

    assert_eq!(by("З.Клиент КАК К, З.СуммаДокумента КАК С", "УПОРЯДОЧИТЬ ПО К.Наименование, С УБЫВ"), "ИП Каримов 3000; ООО «Восток» 4500; ООО «Восток» 1500");
    assert_eq!(by("З.СуммаДокумента КАК С, З.Клиент КАК К", "УПОРЯДОЧИТЬ ПО ВЫБОР КОГДА К.Наименование = \"ИП Каримов\" ТОГДА 1 ИНАЧЕ 2 КОНЕЦ, Дата УБЫВ"), "3000 ИП Каримов; 4500 ООО «Восток»; 1500 ООО «Восток»");
    assert_eq!(by("З.Клиент КАК К, СУММА(З.СуммаДокумента) КАК С", "СГРУППИРОВАТЬ ПО З.Клиент УПОРЯДОЧИТЬ ПО К.Наименование УБЫВ"), "ООО «Восток» 6000; ИП Каримов 3000");
    assert_eq!(by("З.Клиент КАК К, СУММА(З.СуммаДокумента) КАК С", "СГРУППИРОВАТЬ ПО З.Клиент УПОРЯДОЧИТЬ ПО 0 - С"), "ООО «Восток» 6000; ИП Каримов 3000");
    // a column of the table comes before a name inside of a function
    assert_eq!(by("З.Клиент КАК К, СУММА(З.СуммаДокумента) КАК СуммаДокумента", "СГРУППИРОВАТЬ ПО З.Клиент УПОРЯДОЧИТЬ ПО МАКСИМУМ(СуммаДокумента)"), "ИП Каримов 3000; ООО «Восток» 6000");
}
#[test]
fn different_rows_in_the_order_of_a_field_that_is_not_chosen() {
    let c = Copy::new();
    let i = c.open();
    let by = |fields: &str, rest: &str| rows(&i, &format!("ВЫБРАТЬ РАЗЛИЧНЫЕ {fields} ИЗ Документ.Заказ КАК З УПОРЯДОЧИТЬ ПО {rest}"));

    assert_eq!(by("З.Клиент КАК К", "З.Дата УБЫВ"), "ООО «Восток»; ИП Каримов");
    assert_eq!(by("ПЕРВЫЕ 1 З.Клиент КАК К", "З.СуммаДокумента УБЫВ"), "ООО «Восток»");
    assert_eq!(by("З.Клиент КАК К", "З.Клиент.Наименование"), "ИП Каримов; ООО «Восток»");
    assert_eq!(by("З.СуммаДокумента > 0 КАК Есть", "З.СуммаДокумента, З.Срочный"), "Да");
    assert_eq!(by("З.Клиент КАК К, З.СуммаДокумента КАК С", "З.Дата УБЫВ ИТОГИ СУММА(С) ПО ОБЩИЕ"), "9000; ООО «Восток» 4500; ИП Каримов 3000; ООО «Восток» 1500");
    assert_eq!(rows(&i, "ВЫБРАТЬ В.К ИЗ (ВЫБРАТЬ РАЗЛИЧНЫЕ ПЕРВЫЕ 1 З.Клиент КАК К ИЗ Документ.Заказ КАК З УПОРЯДОЧИТЬ ПО З.Срочный УБЫВ) КАК В"), "ИП Каримов");
}
#[test]
fn an_order_of_a_union() {
    let c = Copy::new();
    let i = c.open();
    let by = |rest: &str| rows(&i, &format!("{ALL} УПОРЯДОЧИТЬ ПО {rest}"));

    let want = "ИП Каримов 3000; ООО «Восток» 700; ООО «Восток» 1500; ООО «Восток» 4500";
    assert_eq!(by("К.Наименование, С"), want);
    assert_eq!(by("З.Клиент.Наименование, З.СуммаДокумента"), want);
    assert_eq!(by("ВЫБОР КОГДА С = 700 ТОГДА 0 ИНАЧЕ 1 КОНЕЦ, С УБЫВ"), "ООО «Восток» 700; ООО «Восток» 4500; ИП Каримов 3000; ООО «Восток» 1500");
    assert_eq!(by("К.Наименование УБЫВ, С ИТОГИ СУММА(С) ПО К"), "ООО «Восток» 6700; ООО «Восток» 700; ООО «Восток» 1500; ООО «Восток» 4500; ИП Каримов 3000; ИП Каримов 3000");
    // the second part has no such field
    let bad = by("З.Дата");
    assert!(bad.contains("поле «З.Дата» не найдено") && bad.contains("порядок объединения"), "{bad}");
}
#[test]
fn a_tabular_section_in_a_union() {
    let c = Copy::new();
    let i = c.open();
    let one = "ВЫБРАТЬ З.Номер КАК Н, З.Товары.(Товар, Количество КАК Штук) КАК Т ИЗ Документ.Заказ КАК З ГДЕ З.Срочный";
    let two = "ВЫБРАТЬ В.Номер, В.Товары.(Товар, Количество * &Знак) ИЗ Документ.Возврат КАК В";

    let want = "000001 [Товар=Цепь Штук=-7 ]; 000002 [Товар=Кольцо Штук=2 ]";
    assert_eq!(rows(&i, &format!("{one} ОБЪЕДИНИТЬ ВСЕ {two} УПОРЯДОЧИТЬ ПО Н")), want);
    assert_eq!(rows(&i, &format!("ВЫБРАТЬ * ИЗ ({one} ОБЪЕДИНИТЬ ВСЕ {two}) КАК О УПОРЯДОЧИТЬ ПО Н")), want);
    assert_eq!(rows(&i, &format!("ВЫБРАТЬ О.Н ИЗ ({one} ОБЪЕДИНИТЬ ВСЕ {two}) КАК О УПОРЯДОЧИТЬ ПО Н")), "000001; 000002");
    // a part without a section
    for none in ["ПУСТАЯТАБЛИЦА.(Товар, Количество)", "EMPTYTABLE.(Товар, Количество)", "NULL"] {
        assert_eq!(rows(&i, &format!("{one} ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ \"\", {none} ОБЪЕДИНИТЬ ВСЕ {two} УПОРЯДОЧИТЬ ПО Н")), format!("[]; {want}"));
    }
    assert_eq!(rows(&i, "ВЫБРАТЬ 5 КАК А, ПУСТАЯТАБЛИЦА.(Товар) КАК Т"), "5 []");
}
#[test]
fn sections_that_do_not_agree() {
    let c = Copy::new();
    let i = c.open();
    let one = "ВЫБРАТЬ З.Товары.(Количество) КАК Т ИЗ Документ.Заказ КАК З ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ";
    for (rest, why) in [("5", "в одной части объединения табличная часть"), ("В.Товары.(Цена, Сумма) ИЗ Документ.Возврат КАК В", "разное количество полей"), ("З.Товары.(Цена) ИЗ Документ.Заказ КАК З", "разные поля табличной части")] {
        let r = rows(&i, &format!("{one} {rest}"));
        assert!(r.contains(why), "{r}");
    }
}
/// `ВЫРАЗИТЬ` of what holds nothing: a column of a table without a type or without values.
#[test]
fn a_type_for_nothing() {
    let c = Copy::new();
    let i = c.open();
    assert_eq!(rows(&i, "ВЫБРАТЬ 1 КАК Н, ЕСТЬNULL(ВЫРАЗИТЬ(НЕОПРЕДЕЛЕНО КАК СТРОКА(10)), \"нет\") + \"!\" КАК А, ЕСТЬNULL(ВЫРАЗИТЬ(НЕОПРЕДЕЛЕНО КАК ЧИСЛО(5, 2)), 3) КАК Б"), "1 нет! 3");
}
