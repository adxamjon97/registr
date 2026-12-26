//! Limits, first values and links between fields, as the configuration writes them; what is typed in a field.
use registr::interp::Interp;
use registr::ui::{reckon, spoken_date, trouble, Edit, Form};
use registr::value::{date_text, Value};
use std::path::Path;

#[path = "shared/contracts.rs"]
mod contracts;
fn base(name: &str) -> (contracts::Folder, Interp) {
    let d = contracts::made(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), name);
    let i = Interp::open(&d.0, ":memory:").unwrap();
    i.call_export("Торговля.ДляВыбора", vec![]).unwrap();
    (d, i)
}

#[test]
fn a_contract_is_chosen_among_those_of_the_client() {
    let (_d, i) = base("links");
    let m = i.cfg.objects.iter().position(|o| o.name == "Оплата").unwrap();
    let mut f = Form::open(&i, m, None).unwrap();
    let at = |f: &Form, n: &str| f.fields.iter().position(|x| x.name == n).unwrap();
    let (who, what, less, due) = (at(&f, "Контрагент"), at(&f, "Договор"), at(&f, "Скидка"), at(&f, "Срок"));
    // the configuration gives the first value
    assert!(matches!(&f.cells[less].edit, Edit::Text(t) if t == "5,00"));
    let texts = |f: &Form, n: usize, t: &str| i.offer(&f.wish(&i, None, &f.fields[n]), t, 20).unwrap().into_iter().map(|c| c.text).collect::<Vec<_>>();
    // those that begin with the text go first
    assert_eq!(texts(&f, who, "сад"), ["Садовод", "ООО Сад"]);
    assert_eq!(texts(&f, who, "%"), Vec::<String>::new());
    // no client yet: nothing to choose, and it is known why
    assert!(texts(&f, what, "").is_empty());
    assert_eq!(f.first(&i, &f.wish(&i, None, &f.fields[what])).as_deref(), Some("Контрагент"));
    let pick = |f: &mut Form, n: usize, t: &str| { let c = i.offer(&f.wish(&i, None, &f.fields[n]), t, 1).unwrap().remove(0); f.cells[n].edit = Edit::Pick(Some(c)); f.relink(&i, None, n) };
    pick(&mut f, who, "ООО Сад");
    // the marked one and the one for purchases are not offered
    assert_eq!(texts(&f, what, ""), ["ООО Сад, договор 1", "ООО Сад, договор 2"]);
    pick(&mut f, what, "договор 2");
    pick(&mut f, who, "ООО Сад");
    assert!(matches!(f.cells[what].edit, Edit::Pick(Some(_))) && f.notes.is_empty());
    pick(&mut f, who, "ООО Восток");
    assert!(matches!(f.cells[what].edit, Edit::Pick(None)));
    assert_eq!(f.notes[&(None, what)], "Было «ООО Сад, договор 2», не подходит");
    // a limit and a thing that was not found stop the writing, the first mistake is known
    f.cells[less].edit = Edit::Text("120".into());
    f.cells[what].edit = Edit::Lost("дог".into());
    assert!(!f.write(&i, Some("Запись")));
    let (_, said) = f.error.clone().unwrap();
    assert!(said.concat().contains("«Договор»: «дог» не найдено") && said.concat().contains("«Скидка»: не больше 100"), "{said:?}");
    assert_eq!(f.first_bad(), Some((None, what)));
    f.cells[what].edit = Edit::Pick(None);
    f.cells[less].edit = Edit::Text("20/3".into());
    f.cells[due].edit = Edit::Text("25.12.26".into());
    // what must be filled is asked for before posting
    assert!(!f.write(&i, Some("Проведение")));
    let bad: Vec<&str> = f.fields.iter().zip(&f.cells).filter(|x| x.1.bad).map(|x| x.0.name.as_str()).collect();
    assert_eq!(bad, ["ВидОплаты", "Сумма"]);
    assert!(f.write(&i, Some("Запись")), "{:?}", f.error);
    assert!(matches!((&f.cells[less].edit, &f.cells[due].edit), (Edit::Text(a), Edit::Text(b)) if a == "6,67" && b == "25.12.2026"), "{:?} {:?}", f.cells[less].edit, f.cells[due].edit);
}
#[test]
fn a_date_and_a_number_are_typed_shortly() {
    let now = registr::value::parse_date("20261225183000").unwrap();
    let day = |t: &str| spoken_date(t, now).map(|d| date_text(d, "dd.MM.yyyy HH:mm"));
    for (t, d) in [("сегодня", "25.12.2026 00:00"), ("Вчера 9:30", "24.12.2026 09:30"), ("25", "25.12.2026 00:00"), ("+3", "28.12.2026 00:00"), ("-25", "30.11.2026 00:00"), ("1.2", "01.02.2026 00:00"), ("1.2.27", "01.02.2027 00:00"), ("010227", "01.02.2027 00:00"), ("01022027 10:00", "01.02.2027 10:00"), ("24.12.2026 11:30", "24.12.2026 11:30")] { assert_eq!(day(t).as_deref(), Some(d), "{t}") }
    for t in ["", "32", "31.02", "abc", "25 25:00", "1.2.3.4", "+"] { assert_eq!(day(t), None, "{t}") }
    let n = |t: &str| reckon(t).map(|n| Value::Num(n.normalize()).text().replace('\u{a0}', ""));
    for (t, r) in [("12*5", "60"), ("1000+10%", "1100"), ("200-50%", "100"), ("50*10%", "5"), ("(3+4)/2", "3,5"), ("2+3*4", "14"), ("-5", "-5"), ("1 000,5", "1000,5"), ("10-3-2", "5"), ("--2", "2")] { assert_eq!(n(t).as_deref(), Some(r), "{t}") }
    for t in ["", "12*", "1/0", "(1", "1)", "a", "1,2,3", "%"] { assert_eq!(n(t), None, "{t}") }
    for (m, t, r) in [("999-999", "1234", "123-4"), ("999-999", "123-456789", "123-456"), ("999-999", "123", "123"), ("+7 (999) 99", "90a55", "+7 (905) 5"), ("UU99", "аб1x2", "АБ12")] { assert_eq!(registr::ui::masked(m, t), r, "{m} {t}") }
    assert_eq!(n(&"(".repeat(300)), None);
    let f = registr::meta::Field { title: String::new(), name: "Цена".into(), low: "цена".into(), ty: registr::meta::Ty::num(2), role: registr::meta::Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None };
    assert_eq!((registr::ui::reckoned("10/3", &f).as_deref(), registr::ui::reckoned("-10", &f), trouble(&Edit::Text("1/0".into()), &f).is_some()), (Some("3,33"), None, true));
}
