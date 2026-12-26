//! What modules ask about the computer, the program and the session.
use registr::interp::Interp;
use registr::value::Value;
use std::path::Path;

fn open(at: &str) -> Interp { Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), at).unwrap() }
#[track_caller]
fn ok(i: &Interp, text: &str) -> String { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).unwrap_or_else(|x| panic!("{text}: {x}")) }

#[test]
fn the_computer_and_the_program() {
    let i = open(":memory:");
    let s = ok(&i, "С = Новый СистемнаяИнформация; Р = С.ВерсияОС + \"|\" + С.ВерсияПриложения + \"|\" + С.ТипПлатформы + \"|\" + С.Процессор + \"|\" + (С.ОперативнаяПамять >= 0) + \"|\" + ТипЗнч(С.ИдентификаторКлиента)");
    let p: Vec<&str> = s.split('|').collect();
    assert!(!p[0].is_empty() && p[1].starts_with("8.3.") && p[1].split('.').count() == 4 && !p[2].is_empty() && !p[3].is_empty(), "{s}");
    assert_eq!((p[4], p[5]), ("Да", "Уникальный идентификатор"));
    // the same number each time, and nothing about the person in it
    assert_eq!(ok(&i, "А = Новый СистемнаяИнформация; Б = New SystemInfo; Р = (А.ИдентификаторКлиента = Б.ClientID)"), "Да");
    assert_eq!(ok(&i, "Э = ПолучитьИнформациюЭкрановКлиента(); Р = \"\" + Э.Количество() + (Э[0].Ширина > 0) + (Э[0].Высота > 0) + (Э[0].DPI > 0)"), "1ДаДаДа");
    i.set_screens(vec![[2560, 1440, 120], [1280, 1024, 96]]);
    assert_eq!(ok(&i, "Э = ПолучитьИнформациюЭкрановКлиента(); Р = \"\" + Э.Количество() + \" \" + Формат(Э[0].Ширина, \"ЧГ=\") + \" \" + Э[1].DPI"), "2 2560 96");
    assert_eq!(ok(&i, "Р = \"\" + ПолучитьСкоростьКлиентскогоСоединения() + (ПолучитьСкоростьКлиентскогоСоединения() = СкоростьКлиентскогоСоединения.Обычная)"), "ОбычнаяДа");
}
#[test]
fn the_session() {
    // on Windows the folder may have a short name, and the base knows the whole one
    let f = std::env::temp_dir().canonicalize().unwrap().join(format!("registr-system-{}.db", std::process::id()));
    let at = f.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let i = open(&at);
    assert_eq!(ok(&i, "Р = СтрокаСоединенияИнформационнойБазы()"), format!("File=\"{at}\";"));
    assert_eq!(ok(&open(":memory:"), "Р = СтрокаСоединенияИнформационнойБазы()"), "File=\":memory:\";");
    i.sit(&at, || {}).unwrap();
    assert_eq!(ok(&i, "С = ПолучитьТекущийСеансИнформационнойБазы(); Р = \"\" + (С.НомерСеанса = НомерСеансаИнформационнойБазы()) + (С.НомерСеанса > 0) + С.ИмяПриложения + (С.НачалоСеанса <= ТекущаяДата())"), "ДаДа1CV8CДа");
    assert_eq!(ok(&i, "Все = ПолучитьСеансыИнформационнойБазы(); Р = \"\" + Все.Количество() + (Все[0].НомерСеанса = НомерСеансаИнформационнойБазы()) + (Все[0].Пользователь.Имя = \"\")"), "1ДаДа");
    drop(i);
    for t in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{at}{t}")); }
}
#[test]
fn the_window() {
    let i = open(":memory:");
    assert!(i.caption().is_none() && !i.interface_stale());
    ok(&i, "УстановитьЗаголовокКлиентскогоПриложения(\"Склад № 1\"); УстановитьКраткийЗаголовокПриложения(\"Склад\"); ОбновитьИнтерфейс()");
    assert_eq!((i.caption().as_deref(), i.caption_short().as_deref()), (Some("Склад № 1"), Some("Склад")));
    assert_eq!(ok(&i, "Р = ПолучитьЗаголовокКлиентскогоПриложения() + ПолучитьКраткийЗаголовокПриложения()"), "Склад № 1Склад");
    assert!(i.interface_stale() && !i.interface_stale());
}
