//! What 1C:Enterprise 8.5.4.2072 has answered to our own questions (`bench/`) is what Registr answers.
use registr::db::Db;
use registr::interp::Interp;
use registr::value::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const ANSWERS: &str = include_str!("../bench/1c-8.5.4.2072.txt");
/// Where the two differ on purpose, and why.
const DIFFERENT: [(&str, &str); 5] = [
    ("1000000/7", "1C keeps more than 28 digits of a number"),
    ("0.001/7", "1C keeps more than 28 digits of a number"),
    ("1/7/7", "1C keeps more than 28 digits of a number"),
    ("(1/3)*(1/3)", "1C keeps more than 28 digits of a number"),
    ("100/3*3", "1C keeps more than 28 digits of a number"),
];

struct Bench(PathBuf);
impl Bench {
    fn new(name: &str) -> Bench {
        let folder = std::env::temp_dir().join(format!("registr-bench-{name}-{}", std::process::id()));
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy(&root.join("examples/savdo"), &folder.join("cfg"));
        copy(&root.join("bench/cfg"), &folder.join("cfg"));
        let configuration = folder.join("cfg/Configuration.xml");
        let text = std::fs::read_to_string(&configuration).unwrap();
        let module = "<CommonModule>Торговля</CommonModule>";
        std::fs::write(configuration, text.replace(module, &format!("{module}<CommonModule>Стенд</CommonModule>"))).unwrap();
        Bench(folder)
    }
    /// With `REGISTR_PG` the same questions go to PostgreSQL, to a schema of this folder.
    fn base(&self) -> String {
        #[cfg(feature = "postgres")]
        if let Ok(url) = std::env::var("REGISTR_PG") {
            let schema = self.0.file_name().unwrap().to_string_lossy().replace('-', "_");
            postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("CREATE SCHEMA IF NOT EXISTS {schema}")).unwrap();
            return format!("{url}{}options=-csearch_path%3D{schema}", if url.contains('?') { "&" } else { "?" });
        }
        self.0.join("base.db").to_string_lossy().into_owned()
    }
    fn open(&self) -> Interp { Interp::open(&self.0.join("cfg"), &self.base()).unwrap() }
}
impl Drop for Bench { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() { copy(&path, &target) } else { std::fs::copy(&path, &target).unwrap(); }
    }
}
/// Texts of a catalog, written and asked for.
const MORE: &str = r#"
Функция Завести() Экспорт
	Для Каждого Слово Из СтрРазделить("Ель|ёж|Яма", "|") Цикл
		Контрагент = Справочники.Контрагенты.СоздатьЭлемент();
		Контрагент.Наименование = Слово;
		Контрагент.Записать();
	КонецЦикла;
	Возврат "";
КонецФункции
Функция Слова(Конец) Экспорт
	Запрос = Новый Запрос("ВЫБРАТЬ Слова.Наименование КАК Слово ИЗ Справочник.Контрагенты КАК Слова " + Конец);
	Возврат СтрСоединить(Запрос.Выполнить().Выгрузить().ВыгрузитьКолонку("Слово"), "; ");
КонецФункции
"#;
fn read(lines: &str) -> HashMap<&str, &str> { lines.lines().filter_map(|line| line.strip_prefix("=|")?.split_once('|')).collect() }

#[test]
fn answers_are_those_of_1c() {
    let bench = Bench::new("answers");
    let given = bench.open().call_export("Стенд.Сверка", vec![]).unwrap().text();
    let (given, wanted) = (read(&given), read(ANSWERS));
    assert!(given.len() > 100, "all the questions were asked: {}", given.len());

    // spaces at the end of a text count in PostgreSQL
    let is_file = !bench.base().contains("://");
    let without_documents = |question: &str| (is_file || question != "base = \"аб \"") && !question.starts_with("query average") && !question.starts_with("query share") && !question.starts_with("count of");
    let mut wrong: Vec<String> = given.iter().filter(|(question, _)| without_documents(question) && DIFFERENT.iter().all(|known| known.0 != **question)).filter_map(|(question, ours)| {
        let theirs = wanted.get(question)?;
        // a sorted table of 1C puts `Ель` and `ель` in any order
        let is_same = if question.starts_with("table by text") { theirs.to_lowercase() == ours.to_lowercase() } else { theirs == ours };
        (!is_same).then(|| format!("{question}\n  1C:      {theirs}\n  Registr: {ours}"))
    }).collect();
    wrong.sort();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A base of a release before 0.3.2 had texts by their bytes; the data stay, and the order becomes that of words.
#[test]
fn an_old_base_learns_the_order_of_words() {
    let bench = Bench::new("old");
    let module = bench.0.join("cfg/CommonModules/Стенд/Ext/Module.bsl");
    std::fs::write(&module, std::fs::read_to_string(&module).unwrap() + MORE).unwrap();
    bench.open().call_export("Стенд.Завести", vec![]).unwrap();
    let is_file = !bench.base().contains("://");
    let old = Db::open(&bench.base()).unwrap();
    old.batch(if is_file {
        "PRAGMA writable_schema = ON; UPDATE sqlite_schema SET sql = replace(sql, ' COLLATE WORDS', ''); PRAGMA writable_schema = RESET; DROP TABLE \"_Программа\";"
    } else {
        "ALTER TABLE \"Справочник_Контрагенты\" ALTER COLUMN \"Наименование\" TYPE text COLLATE \"C\"; DROP TABLE \"_Программа\";"
    }).unwrap();
    drop(old);
    let base = bench.open();
    let ask = |end: &str| base.call_export("Стенд.Слова", vec![Value::str(end)]).unwrap().text();
    assert_eq!(ask("УПОРЯДОЧИТЬ ПО Слово"), "ёж; Ель; Яма", "the order");
    assert_eq!(ask("ГДЕ Слова.Наименование = \"ЕЛЬ\""), "Ель", "the search by an index made anew");
    if is_file {
        let table = format!("{:?}", Db::open(&bench.base()).unwrap().rows("SELECT sql FROM sqlite_schema WHERE name = 'Справочник_Контрагенты'", &[]).unwrap()).replace('\\', "");
        assert!(table.contains("\"Наименование\" TEXT COLLATE WORDS") && table.contains("\"#Автор\" TEXT)"), "{table}");
    }
}
