//! `СрезПоследних` and `СрезПервых` over a whole register: the walk of the index gives what the records give, and is quick.
use registr::interp::Interp;
use registr::objects::Obj;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const REGISTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" version="2.18">
<InformationRegister uuid="aaec4136-973a-595d-8411-1ba8bb49e145">
<Properties><Name>Прейскурант</Name><InformationRegisterPeriodicity>Second</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode></Properties>
<ChildObjects>
<Dimension uuid="32163f64-2480-53d4-960e-9e443f711da1"><Properties><Name>Код</Name><Type><v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>10</v8:Digits><v8:FractionDigits>1</v8:FractionDigits></v8:NumberQualifiers></Type></Properties></Dimension>
<Dimension uuid="32163f64-2480-53d4-960e-9e443f711da2"><Properties><Name>Вид</Name><Type><v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>20</v8:Length></v8:StringQualifiers></Type></Properties></Dimension>
<Dimension uuid="32163f64-2480-53d4-960e-9e443f711da3"><Properties><Name>Место</Name><Type><v8:Type>xs:string</v8:Type><v8:Type>xs:decimal</v8:Type><v8:Type>cfg:CatalogRef.Клиенты</v8:Type></Type></Properties></Dimension>
<Resource uuid="bfafb722-e22a-5e73-8b7d-de5e46673081"><Properties><Name>Цена</Name><Type><v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>15</v8:Digits><v8:FractionDigits>2</v8:FractionDigits></v8:NumberQualifiers></Type></Properties></Resource>
</ChildObjects>
</InformationRegister>
</MetaDataObject>
"#;
const MODULE: &str = r#"
Процедура Наполнить() Экспорт
  Прохожий = Справочники.Клиенты.Прохожий;
  Места = Новый Массив();
  Места.Добавить(Неопределено); Места.Добавить("Склад"); Места.Добавить(7); Места.Добавить(Прохожий);
  Для Номер = 0 По 599 Цикл
    Запись = РегистрыСведений.Прейскурант.СоздатьМенеджерЗаписи();
    Запись.Период = '20260101' + (Номер * 7919 % 1000) * 3600;
    Запись.Код = Номер % 12 - 1.5;
    Запись.Вид = ?(Номер % 3 = 0, "", ?(Номер % 3 = 1, "Опт", "Розница"));
    Запись.Место = Места[Номер % 7 % 4];
    Запись.Цена = Номер;
    Запись.Записать();
  КонецЦикла;
КонецПроцедуры
"#;

struct Base { folder: PathBuf, interp: Option<Interp> }
impl std::ops::Deref for Base { type Target = Interp; fn deref(&self) -> &Interp { self.interp.as_ref().unwrap() } }
impl Drop for Base { fn drop(&mut self) { drop(self.interp.take()); let _ = std::fs::remove_dir_all(&self.folder); } }

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let place = to.join(entry.file_name());
        if entry.path().is_dir() { copy(&entry.path(), &place) } else { std::fs::copy(entry.path(), place).unwrap(); }
    }
}
fn base(name: &str) -> Base {
    let folder = std::env::temp_dir().join(format!("registr-slice-{name}-{}", std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &folder);
    std::fs::write(folder.join("InformationRegisters/Прейскурант.xml"), REGISTER).unwrap();
    let list = folder.join("Configuration.xml");
    let text = std::fs::read_to_string(&list).unwrap();
    std::fs::write(&list, text.replace("<InformationRegister>Курсы<", "<InformationRegister>Прейскурант</InformationRegister><InformationRegister>Курсы<")).unwrap();
    let module = folder.join("CommonModules/Код/Ext/Module.bsl");
    let text = std::fs::read_to_string(&module).unwrap();
    std::fs::write(&module, text + MODULE).unwrap();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let schema = format!("slice_{name}_{}", std::process::id());
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}")).unwrap();
        let interp = Interp::open(&folder, &format!("{url}{}options=-csearch_path%3D{schema}", if url.contains('?') { "&" } else { "?" })).unwrap();
        return Base { folder, interp: Some(interp) };
    }
    let interp = Interp::open(&folder, ":memory:").unwrap();
    Base { folder, interp: Some(interp) }
}
fn rows(interp: &Interp, text: &str) -> Vec<String> {
    let result = interp.query(text, &Rc::new(Obj::Struct(Default::default()))).unwrap_or_else(|error| panic!("{text}: {error}"));
    let mut lines: Vec<String> = result.last().unwrap().rows.iter().map(|row| row.iter().map(|value| interp.text(value).unwrap()).collect::<Vec<_>>().join("|")).collect();
    lines.sort();
    lines
}

/// The same rows by the words of the query language, without a virtual table.
fn plain(is_last: bool, date: &str, filter: &str) -> String {
    let (edge, sign) = if is_last { ("МАКСИМУМ", "<=") } else { ("МИНИМУМ", ">=") };
    let when = if date.is_empty() { String::new() } else { format!(" И П.Период {sign} {date}") };
    let filter = if filter.is_empty() { "ИСТИНА" } else { filter };
    format!("ВЫБРАТЬ Ц.Период, Ц.Код, Ц.Вид, Ц.Место, Ц.Цена ИЗ РегистрСведений.Прейскурант КАК Ц ВНУТРЕННЕЕ СОЕДИНЕНИЕ
        (ВЫБРАТЬ П.Код КАК Код, П.Вид КАК Вид, П.Место КАК Место, {edge}(П.Период) КАК Период ИЗ РегистрСведений.Прейскурант КАК П ГДЕ ({filter}){when} СГРУППИРОВАТЬ ПО П.Код, П.Вид, П.Место) КАК К
        ПО Ц.Код = К.Код И Ц.Вид = К.Вид И Ц.Место = К.Место И Ц.Период = К.Период")
}

#[test]
fn walk_gives_what_the_records_give() {
    let interp = base("same");
    let whole = "ВЫБРАТЬ С.Период, С.Код, С.Вид, С.Место, С.Цена ИЗ РегистрСведений.Прейскурант";
    assert!(rows(&interp, &format!("{whole}.СрезПоследних КАК С")).is_empty(), "an empty register has no rows");
    interp.call_export("Код.Наполнить", vec![]).unwrap();
    let early = "ДАТАВРЕМЯ(2025, 1, 1)";
    for date in ["", "ДАТАВРЕМЯ(2026, 1, 20, 5, 0, 0)", early] {
        for filter in ["", "Вид = \"Опт\"", "Вид В (\"Опт\", \"\") И НЕ Код = 2.5", "Цена > 300", "Код МЕЖДУ 0 И 5", "Место = 7", "Место ССЫЛКА Справочник.Клиенты"] {
            for (is_last, name) in [(true, "СрезПоследних"), (false, "СрезПервых")] {
                let given = rows(&interp, &format!("{whole}.{name}({date}, {filter}) КАК С"));
                assert_eq!(given, rows(&interp, &plain(is_last, date, filter)), "{name}({date}, {filter})");
                assert_eq!(given.is_empty(), is_last && date == early, "{name}({date}, {filter}): rows are there");
            }
        }
    }
    // within another query, by its rows
    let joined = rows(&interp, "ВЫБРАТЬ Т.Код, С.Цена ИЗ (ВЫБРАТЬ РАЗЛИЧНЫЕ П.Код КАК Код ИЗ РегистрСведений.Прейскурант КАК П) КАК Т ЛЕВОЕ СОЕДИНЕНИЕ РегистрСведений.Прейскурант.СрезПоследних(, Вид = \"Опт\") КАК С ПО С.Код = Т.Код");
    assert!(joined.len() >= 12, "each code has its row: {joined:?}");
}

/// Half a million records of five thousand prices: the history is not read.
#[test]
fn walk_does_not_read_the_history() {
    if std::env::var("REGISTR_PG").is_ok() { return }
    let interp = base("quick");
    interp.db.run("INSERT INTO \"РегистрСведений_Прейскурант\"(\"Период\", \"Код\", \"Вид\", \"Место\", \"Цена\") WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 499999) SELECT 63900000000 + i, CAST(i % 2500 AS TEXT), CASE i / 2500 % 2 WHEN 0 THEN 'Опт' ELSE 'Розница' END, x'', CAST(i AS TEXT) FROM n", &[]).unwrap();
    let text = |name: &str| format!("ВЫБРАТЬ КОЛИЧЕСТВО(*), СУММА(С.Цена) ИЗ РегистрСведений.Прейскурант.{name} КАК С");
    let time = |text: &str| { let start = std::time::Instant::now(); let found = rows(&interp, text); (found, start.elapsed().as_secs_f64()) };
    let (last, seconds) = time(&text("СрезПоследних"));
    let start = std::time::Instant::now();
    interp.db.rows("SELECT COUNT(*), dec_sum(\"Цена\") FROM (SELECT r.*, ROW_NUMBER() OVER (PARTITION BY r.\"Код\", r.\"Вид\", r.\"Место\" ORDER BY r.\"Период\" DESC) AS n FROM \"РегистрСведений_Прейскурант\" r) AS q WHERE n = 1", &[]).unwrap();
    let whole = start.elapsed().as_secs_f64();
    println!("slice {seconds:.3} s, by all records {whole:.3} s");
    let sum: i64 = (495_000..500_000).sum();
    assert_eq!(last.join("").replace(['\u{a0}', ' '], ""), format!("5000|{sum}"), "the last five thousand records");
    assert!(seconds < whole, "slice {seconds:.3} s, by all records {whole:.3} s");
}
