//! Modules shown in Uzbek: there and back.
use andoza::bsl_text;
use registr::tongue::{Own, Tongue::{self, English, Russian, Uzbek}, View, translate};
use std::path::{Path, PathBuf};

fn there(text: &str) -> String { translate(text, Tongue::of(text), Uzbek, &Own::default()) }
fn back(text: &str) -> String { translate(text, Uzbek, Russian, &Own::default()) }

#[test]
fn a_module_is_shown_in_uzbek_and_goes_back() {
    let file = bsl_text! {r#"
        |#Область Цены
        |&НаСервере
        |Функция ЦенаТовара(Товар, Дата) Экспорт
        |  Запрос = Новый Запрос("
        |    |ВЫБРАТЬ ПЕРВЫЕ 1
        |    |  Цены.Цена КАК Цена
        |    |ИЗ
        |    |  РегистрСведений.Цены.СрезПоследних(&Дата, ) КАК Цены
        |    |ГДЕ
        |    |  Цены.Товар = &Товар И НЕ Цены.Цена = 0
        |    |");
        |  Запрос.УстановитьПараметр("Товар", Товар); // Если нужно
        |  Выборка = Запрос.Выполнить().Выбрать();
        |  Если Выборка.Следующий() Тогда
        |    Возврат Выборка.Цена;
        |  КонецЕсли;
        |  Сообщить(СтрШаблон("Если нет: %1", Товар));
        |  Возврат Неопределено;
        |КонецФункции
        |#КонецОбласти
    "#};
    let shown = there(&file);
    assert_eq!(shown, bsl_text! {r#"
        |#Soha Цены
        |&Serverda
        |Funksiya ЦенаТовара(Товар, Дата) Eksport
        |  Запрос = Yangi Sörov("
        |    |TANLA BIRINÇI 1
        |    |  Цены.Цена DEB Цена
        |    |MANBA
        |    |  MalumotRegistri.Цены.OxirgiKesim(&Дата, ) DEB Цены
        |    |QAYERDA
        |    |  Цены.Товар = &Товар VA EMAS Цены.Цена = 0
        |    |");
        |  Запрос.ParametrQöy("Товар", Товар); // Если нужно
        |  Выборка = Запрос.Bajar().Tanla();
        |  Agar Выборка.Keyingi() Unda
        |    Qaytar Выборка.Цена;
        |  AgarTamom;
        |  Xabar(SatrŞablon("Если нет: %1", Товар));
        |  Qaytar Noaniq;
        |FunksiyaTamom
        |#SohaTamom
    "#}, "words are in Uzbek, names, remarks and other strings are not touched");
    assert_eq!(back(&shown), file, "nothing is lost");
}

#[test]
fn a_name_like_a_word_is_marked() {
    let file = "Davom = 1;\nХ = Agar + Davom;\nТ.Qöş(1);\nХ.Son = 2;\nQirq(3);\n";
    let shown = there(file);
    assert_eq!(shown, "@Davom = 1;\nХ = @Agar + @Davom;\nТ.@Qöş(1);\nХ.Son = 2;\n@Qirq(3);\n", "only where a word would stand");
    assert_eq!(back(&shown), file, "the marks go away");
    let file = "Т = \"ВЫБРАТЬ 1 ИЗ @Документ.А КАК А\";";
    assert_eq!(back(&there(file)), file, "a mark that the file has stays");
}

#[test]
fn own_methods_and_modules_are_left_alone() {
    let file = "Процедура Xabar(Т) Экспорт\n  Savdo.Qöş(Т);\n  Savdo.Добавить(Т);\nКонецПроцедуры\nXabar(1);\n";
    let own = Own { modules: ["savdo".to_string()].into(), ..Own::default() };
    let shown = translate(file, Russian, Uzbek, &own);
    assert_eq!(shown, "Amal Xabar(Т) Eksport\n  Savdo.Qöş(Т);\n  Savdo.Добавить(Т);\nAmalTamom\nXabar(1);\n", "a method of the module and those of a common module");
    assert_eq!(translate(&shown, Uzbek, Russian, &own), file, "and back");
}

#[test]
fn an_alias_of_a_query_is_not_a_kind_of_objects() {
    let file = "Т = \"ВЫБРАТЬ Hujjat.Номер ИЗ Документ.Продажа КАК Hujjat\";";
    assert_eq!(there(file), "Т = \"TANLA Hujjat.Номер MANBA Hujjat.Продажа DEB Hujjat\";", "the name of the table is not touched where it stands before a dot");
    assert_eq!(back(&there(file)), file, "and back");
}

#[test]
fn joins_and_groups_have_words_of_their_own() {
    let file = "Т = \"ВЫБРАТЬ Т.А ИЗ Справочник.Т КАК Т ЛЕВОЕ СОЕДИНЕНИЕ (ВЫБРАТЬ С.Т ИЗ Документ.С КАК С СГРУППИРОВАТЬ ПО С.Т) КАК С ПО С.Т = Т.А УПОРЯДОЧИТЬ ПО Т.А\";";
    let english = translate(file, Russian, English, &Own::default());
    assert_eq!(english, "Т = \"SELECT Т.А FROM Catalog.Т AS Т LEFT JOIN (SELECT С.Т FROM Document.С AS С GROUP BY С.Т) AS С ON С.Т = Т.А ORDER BY Т.А\";", "BY and ON");
    assert_eq!(translate(&english, English, Russian, &Own::default()), file, "and back");
    assert_eq!(back(&there(file)), file, "through Uzbek");
}

#[test]
fn untouched_lines_keep_every_letter() {
    let file = "если А тогда\r\n\tIf Б Then Возврат; EndIf;\r\nКонецЕсли;\r\nСообщить(1);\r\n";
    let own = Own::default();
    let view = View::open(file, Uzbek, &own);
    let shown = view.text();
    assert_eq!(view.back(&shown, &own), file, "nothing was changed");
    let now = shown.replace("Xabar(1);", "Agar А Unda Xabar(2); AgarTamom;");
    assert_eq!(view.back(&now, &own), file.replace("Сообщить(1);", "Если А Тогда Сообщить(2); КонецЕсли;"), "only the changed line is written anew");
    let now = format!("Qaytar;\r\n{shown}");
    assert_eq!(view.back(&now, &own), format!("Возврат;\r\n{file}"), "a new line");
}

#[test]
fn an_english_file_stays_english() {
    let file = "Procedure Test() Export\n  If True Then Message(1); EndIf;\nEndProcedure\n";
    let own = Own::default();
    let view = View::open(file, Uzbek, &own);
    assert_eq!(view.file, English, "by its words");
    assert_eq!(view.text(), "Amal Test() Eksport\n  Agar Rost Unda Xabar(1); AgarTamom;\nAmalTamom\n", "shown in Uzbek");
    assert_eq!(view.back(&view.text().replace("Rost", "Yolğon"), &own), file.replace("True", "False"), "and written in English");
}

fn modules(folder: &Path, found: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    entries.for_each(|path| if path.is_dir() { modules(&path, found) } else if path.extension().is_some_and(|kind| kind == "bsl") { found.push(path) });
}

/// Every module of a folder goes to Uzbek and back: `REGISTR_TONGUE=<folder>` names another one.
#[test]
fn modules_of_a_configuration_mean_the_same_after_the_way_back() {
    let folder = std::env::var("REGISTR_TONGUE").unwrap_or_else(|_| "examples".into());
    let mut found = vec![];
    modules(Path::new(&folder), &mut found);
    assert!(!found.is_empty(), "{folder}: no modules");
    // letters of words of the language may change their size, names and strings may not
    let plain = |text: &str| text.to_lowercase().replace('ё', "е");
    let mut bad = vec![];
    for path in &found {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let file = Tongue::of(&text);
        let shown = translate(&text, file, Uzbek, &Own::default());
        let again = translate(&shown, Uzbek, file, &Own::default());
        if plain(&again) != plain(&text) { bad.push(first_difference(path, &text, &again)) }
    }
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), found.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

fn first_difference(path: &Path, one: &str, two: &str) -> String {
    let pair = one.lines().zip(two.lines()).find(|(one, two)| one.to_lowercase() != two.to_lowercase());
    format!("{}: {pair:?}", path.display())
}

/// A copy of a configuration in Uzbek, in a folder that goes away.
struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn free(name: &str) -> Copy { Copy(std::env::temp_dir().join(format!("registr-tongue-{name}-{}", std::process::id()))) }
fn in_uzbek(from: &Path, name: &str) -> Copy {
    let copy = free(name);
    let done = registr::tongue_files::translate(from, Uzbek, Some(&copy.0)).unwrap();
    assert_eq!(done.changed, done.modules, "every module has words of the language");
    copy
}

/// Every method without parameters gives the same from a configuration in Russian and from the same one in Uzbek.
#[test]
fn a_configuration_in_uzbek_works_the_same() {
    std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg");
        let copy = in_uzbek(&folder, "cfg");
        let [one, two] = [&folder, &copy.0].map(|folder| registr::interp::Interp::open(folder, ":memory:").unwrap());
        let mut count = 0;
        for module in ["Тест", "Код"] {
            let text = std::fs::read_to_string(folder.join(format!("CommonModules/{module}/Ext/Module.bsl"))).unwrap();
            let names = text.lines().filter_map(|line| line.strip_prefix("Функция ").or(line.strip_prefix("Процедура "))?.strip_suffix("() Экспорт"));
            for name in names {
                let [one, two] = [&one, &two].map(|base| base.call_export(&format!("{module}.{name}"), vec![]).map(|value| base.text(&value).unwrap()).map_err(|error| error.to_string()));
                assert_eq!(two, one, "{module}.{name}");
                count += 1;
            }
        }
        assert!(count > 15, "{count} methods were tried");
    }).unwrap().join().unwrap();
}

#[test]
fn a_module_in_uzbek_is_read_as_it_is() {
    let base = registr::interp::Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
    let run = |text: &str| base.call_export("Код.Пуск", vec![registr::value::Value::str(text)]).map(|value| base.text(&value).unwrap()).map_err(|error| error.to_string());
    let text = andoza::text! {
        |Royxat = Yangi Massiv;
        |Uçun Har Son Içida SatrBöl("3,4", ",") Sikl
        |  Royxat.Qöş(Son(Son) * 2);
        |SiklTamom;
        |@Agar = 0;
        |Uçun Har Qiymat Içida Royxat Sikl
        |  @Agar = @Agar + Qiymat;
        |SiklTamom;
        |Р = @Agar;
    };
    assert_eq!(run(text), Ok("14".into()), "the loops, a name that is marked and a function");
    let why = run("Agar Rost Unda\n  Р = 1;\n  Р = ;\nAgarTamom;").unwrap_err();
    assert!(why.contains("строка 3"), "the line of the person's text: {why}");
}

#[test]
fn a_query_in_uzbek_needs_no_module() {
    let tokens = |text: &str| registr::lexer::lex(text, true).unwrap().into_iter().map(|token| format!("{:?}", token.tok).to_lowercase()).collect::<Vec<_>>();
    let uzbek = "TANLA BIRINÇI 2 Т.Имя DEB @Manba, \"Agar \"\"Emas\"\"\" DEB Б MANBA Spravoçnik.Товары DEB Т QAYERDA Т.Имя ÖXŞAŞ &Agar TARTIBLA BÖYIÇA Т.Имя KAMAYIŞ";
    let russian = "ВЫБРАТЬ ПЕРВЫЕ 2 Т.Имя КАК Manba, \"Agar \"\"Emas\"\"\" КАК Б ИЗ Справочник.Товары КАК Т ГДЕ Т.Имя ПОДОБНО &Agar УПОРЯДОЧИТЬ ПО Т.Имя УБЫВ";
    assert_eq!(tokens(uzbek), tokens(russian), "words are read, strings and parameters are not touched");
}

#[test]
fn a_module_is_known_by_its_words() {
    let is = |text: &str| registr::tongue::uzbek(text).is_some();
    assert!(is("Запрос = Yangi Sörov;\nAgar А Unda\nAgarTamom;"), "names may be Russian");
    assert!(is("Xabar(1);"), "a function alone");
    assert!(!is("Процедура А()\n  Qaytar = 1;\n  Xabar(1);\nКонецПроцедуры"), "names that look like words");
    assert!(!is("Procedure A()\n  Return;\nEndProcedure"), "English");
}

#[test]
fn the_layout_keeps_the_language() {
    let laid = registr::style::module("Amal А()\n\n\tЗапрос = Yangi Sörov(\"TANLA Т.Имя MANBA Spravoçnik.Т DEB Т\");\n\nAmalTamom\n");
    assert_eq!(laid, "Amal А()\n  Запрос = Yangi Sörov(\"\n    |TANLA\n    |  Т.Имя DEB Имя\n    |MANBA\n    |  Spravoçnik.Т DEB Т\n    |\");\nAmalTamom\n", "two spaces, and words in Uzbek");
}

#[test]
fn a_configuration_goes_to_1c_in_russian() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let (uzbek, russian) = (in_uzbek(&examples, "savdo"), free("back"));
    let (some, all) = registr::tongue_files::count(&uzbek.0).unwrap();
    assert_eq!((some, some > 5), (all, true), "all are in Uzbek");

    let done = registr::tongue_files::translate(&uzbek.0, Russian, Some(&russian.0)).unwrap();
    assert_eq!((done.changed, done.doubts), (all, vec![]), "nothing is left for a person");
    let mut found = vec![];
    modules(&examples, &mut found);
    for path in found {
        let new = std::fs::read_to_string(russian.0.join(path.strip_prefix(&examples).unwrap())).unwrap();
        assert_eq!(new, std::fs::read_to_string(&path).unwrap(), "{}", path.display());
    }
    assert!(registr::tongue_files::translate(&uzbek.0, Russian, Some(&russian.0)).is_err(), "a folder with files is not written over");
    assert!(registr::tongue_files::translate(&uzbek.0, Russian, Some(&uzbek.0.join("ичида"))).is_err(), "nor one inside");
}

#[test]
fn what_1c_may_not_read_is_told() {
    let folder = free("doubts");
    std::fs::create_dir_all(folder.0.join("CommonModules/Б/Ext")).unwrap();
    let (module, form) = (folder.0.join("CommonModules/Б/Ext/Module.bsl"), folder.0.join("Form.xml"));
    std::fs::write(&module, "Amal Б() Eksport\n  Шарт = \"\n    | QAYERDA Т.Ç > 1\";\n  Öğil = 1;\nAmalTamom\n").unwrap();
    std::fs::write(&form, "<a><QueryText>TANLA Т.А MANBA Hujjat.Т DEB Т QAYERDA Т.А &lt; &amp;А</QueryText></a>").unwrap();

    let done = registr::tongue_files::translate(&folder.0, Russian, None).unwrap();
    assert_eq!(done.doubts.iter().map(|doubt| doubt.line).collect::<Vec<_>>(), [2, 4], "{:?}", done.doubts);
    assert!(std::fs::read_to_string(&module).unwrap().starts_with("Процедура Б() Экспорт"), "the module itself is changed");
    assert_eq!(std::fs::read_to_string(&form).unwrap(), "<a><QueryText>ВЫБРАТЬ Т.А ИЗ Документ.Т КАК Т ГДЕ Т.А &lt; &amp;А</QueryText></a>", "the query of a list");
}

#[test]
fn a_place_is_found_in_the_text_a_person_sees() {
    let text = "Agar Цена > 1 Unda\n  Xabar(Цена);\nAgarTamom;";
    let edits = registr::tongue::edits(text, Uzbek, Russian, &Own::default());
    let read = registr::tongue::apply(text, &edits);
    let places = |text: &str| text.match_indices("Цена").map(|(at, _)| at).collect::<Vec<_>>();
    assert_eq!(places(&read).into_iter().map(|at| registr::tongue::place_before(&edits, at)).collect::<Vec<_>>(), places(text), "names stand where they are");
}
