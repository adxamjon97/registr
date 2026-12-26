//! `ЗначениеВСтрокуВнутр`, `ЗначениеИзСтрокиВнутр`, `ЗначениеВФайл`, `ЗначениеИзФайла`: the text 1C has for values, as far as it is known.
use registr::interp::Interp;
use registr::value::Value;
use std::path::Path;

fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn ok(i: &Interp, text: &str) -> String { run(i, text).unwrap_or_else(|x| panic!("{text}: {x}")) }

#[test]
fn values_as_text_and_in_files() {
    let d = std::env::temp_dir().join(format!("registr-inner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &d);
    // the type of a reference as the XML of 1C has it
    let x = d.join("Catalogs/Товары.xml");
    let t = std::fs::read_to_string(&x).unwrap();
    let at = t.find("<Properties>").unwrap();
    std::fs::write(&x, format!("{}<InternalInfo><xr:GeneratedType name=\"CatalogObject.Товары\" category=\"Object\"><xr:TypeId>11111111-0974-4551-8659-72579c7cef1e</xr:TypeId></xr:GeneratedType><xr:GeneratedType name=\"CatalogRef.Товары\" category=\"Ref\"><xr:TypeId>41dbb66b-ff77-4b8f-aaf8-0ca2012d3a6f</xr:TypeId></xr:GeneratedType></InternalInfo>{}", &t[..at], &t[at..])).unwrap();
    let i = Interp::open(&d, ":memory:").unwrap();
    for (v, t) in [("Неопределено", "{\"U\"}"), ("Null", "{\"L\"}"), ("Истина", "{\"B\",1}"), ("-1.50", "{\"N\",-1.5}"), ("\"а \"\"б\"\"\"", "{\"S\",\"а \"\"б\"\"\"}"), ("'20260102030405'", "{\"D\",20260102030405}")] {
        assert_eq!(ok(&i, &format!("Р = ЗначениеВСтрокуВнутр({v})")), t);
        assert_eq!(ok(&i, &format!("Р = Строка(ЗначениеИзСтрокиВнутр(ЗначениеВСтрокуВнутр({v})) = {v})")), "Да", "{v}");
    }
    // 6c4e1ba8-… : the identifier has its parts in the order of the base
    let made = "{\"\"#\"\",41dbb66b-ff77-4b8f-aaf8-0ca2012d3a6f,59:b2d4001d7dda8c8711dd0f1e6c4e1ba8}";
    assert_eq!(ok(&i, &format!("С = ЗначениеИзСтрокиВнутр(\"{made}\"); Р = \"\" + (ТипЗнч(С) = Тип(\"СправочникСсылка.Товары\")) + С.УникальныйИдентификатор()")), "Да6c4e1ba8-0f1e-11dd-b2d4-001d7dda8c87");
    let no = |t: &str| run(&i, &format!("Р = ЗначениеИзСтрокиВнутр(\"{}\")", t.replace('"', "\"\""))).unwrap_err();
    assert!(no("{\"#\",51dbb66b-ff77-4b8f-aaf8-0ca2012d3a6f,59:b2d4001d7dda8c8711dd0f1e6c4e1ba8}").contains("нет типа ссылки"));
    assert!(no("{\"#\",acf6192e-81ca-46ef-93a6-5a6968b78663,{9,{0}}}").contains("acf6192e-81ca-46ef-93a6-5a6968b78663 в открытом описании"));
    for t in ["", "текст", "{\"N\",1", "{\"Я\",1}", "{\"N\",1} и"] { assert!(no(t).contains("Ошибка преобразования"), "{t}"); }
    // files
    let f = d.join("v.txt").to_string_lossy().into_owned();
    assert_eq!(ok(&i, &format!("С = Новый Структура(\"А,Б\", 1, Новый Массив); С.Б.Добавить(\"раз\"); Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"К\"); Т.Добавить().К = 5; С.Вставить(\"Т\", Т);
        Р = \"\" + ЗначениеВФайл(\"{f}\", С); Н = ЗначениеИзФайла(\"{f}\"); Р = Р + Н.А + Н.Б[0] + Н.Т[0].К")), "Да1раз5");
    assert!(std::fs::read_to_string(&f).unwrap().starts_with("\u{feff}{\"#\",4238019d-7e49-4fc9-91db-b6b951d5cf8e,"));
    assert_eq!(ok(&i, &format!("Р = \"\" + ValueToFile(\"{f}\", 7) + ValueFromFile(\"{f}\")")), "Да7");
    std::fs::write(&f, [0xFF, 0xFE, 0x00]).unwrap();
    assert!(run(&i, &format!("Р = ЗначениеИзФайла(\"{f}\")")).unwrap_err().contains("Ошибка преобразования"));
    assert!(run(&i, &format!("Р = ЗначениеИзФайла(\"{f}.нет\")")).is_err());
    let _ = std::fs::remove_dir_all(d);
}
