//! The editor of templates runs the code that fills a template on a base and shows the document beside it.
use registr::interp::Interp;
use registr::layout_try::{Ask, Tried, outline, run};
use registr::sheet::{Data, read_text};
use registr::value::Value;
use std::path::Path;
use std::sync::Arc;

fn words(data: &Data) -> String { data.rows.iter().flat_map(|row| row.cells.iter().map(|(_, cell)| cell.text.clone())).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("|") }

#[test]
fn a_template_is_filled_from_the_base_by_a_code_of_its_own() {
    let folder = std::env::temp_dir().join(format!("registr-layout-try-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let base = folder.join("base.db").to_string_lossy().into_owned();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let cfg = Arc::new(registr::meta::load(&root).unwrap());
    let path = root.join("Documents/Реализация/Templates/Накладная/Ext/Template.xml");
    let layout = std::fs::read_to_string(&path).unwrap();
    let object = cfg.objects.iter().position(|about| about.name == "Реализация").unwrap();
    let of = |code: &str, sample| Ask { cfg: cfg.clone(), base: base.clone(), layout: layout.clone(), path: path.clone(), code: code.into(), object: Some(object), sample };
    let ask = |code: &str| -> Result<Tried, String> { run(&of(code, None), |_| ()) };
    assert!(ask("").unwrap_err().contains("F5"), "a base is not made by a look at it");

    let interp = Interp::open(&root, &base).unwrap();
    for (date, price) in [(86_400, 5), (172_800, 7)] {
        let sale = interp.create_object(object).unwrap();
        interp.set(&sale, "дата", Value::Date(63_000_000_000 + date)).unwrap();
        let goods = interp.get(&sale, "товары").unwrap();
        let row = interp.call_method(&goods, "Добавить", vec![]).unwrap();
        interp.set(&row, "цена", Value::int(price)).unwrap();
        interp.call_method(&sale, "Записать", vec![]).unwrap();
    }
    drop(interp);

    let code = outline(&cfg, Some(object), &read_text(&cfg, &path, &layout).unwrap());
    assert!(code.contains("Из Ссылка.Товары Цикл") && code.matches("ПолучитьОбласть").count() == 3, "sections go in their order, rows in a loop: {code}");
    let done = ask(&code).unwrap();
    assert_eq!(done.fault, "", "the first code runs as it is");
    assert_eq!(done.samples.len(), 2, "both documents may be a sample");
    assert!(words(&done.data().unwrap()).contains('7'), "the last document is printed: {}", words(&done.data().unwrap()));
    let other = run(&of(&code, Some(done.samples[1].0)), |_| ()).unwrap();
    assert!(words(&other.data().unwrap()).contains('5'), "the chosen one is printed");

    let bad = ask("Лист.Вывести(Макет.ПолучитьОбласть(\"Шапка\"));\nСообщить(\"до ошибки\");\nЛист.Вывести(НетТакого());").unwrap();
    assert!(!bad.fault.is_empty() && bad.messages == ["до ошибки"] && !words(&bad.data().unwrap()).is_empty(), "what was made before an error is seen with it: {bad:?}");
    let write = ask("Документ = Ссылка.ПолучитьОбъект();\nДокумент.Комментарий = \"х\";\nДокумент.Записать();").unwrap();
    assert!(!write.fault.is_empty(), "a trial does not change the base");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_template_is_laid_on_its_side() {
    let folder = std::env::temp_dir().join(format!("registr-layout-turn-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Template.xml");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo/Documents/Реализация/Templates/Накладная/Ext/Template.xml"), &path).unwrap();
    let cfg = registr::meta::Config::default();
    let is_wide = |draft: &registr::sheet_draft::Draft| registr::pages::turned(&registr::sheet::Sheet::new(read_text(&cfg, &path, draft.text()).unwrap()));
    let mut draft = registr::sheet_draft::Draft::open(&path, "ru").unwrap();
    assert!(!is_wide(&draft), "the page stands");
    draft.turn(true).unwrap();
    assert!(is_wide(&draft), "the page lies");
    let was = draft.text().to_string();
    draft.turn(false).unwrap();
    assert!(!is_wide(&draft) && draft.text().matches("<printSettings>").count() == 1, "the same setting is changed, not a second one added");
    assert!(draft.back(false) && draft.text() == was, "it is one step back");
    std::fs::remove_dir_all(&folder).unwrap();
}
