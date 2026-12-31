//! What a person does with rows of a form and with links, without a window: cells of a spreadsheet, standard commands, limits of a field.
use andoza::bsl_text;
use registr::form::{form, Ask};
use registr::interp::Interp;
use registr::links::Goal;
use registr::objects::Obj;
use registr::paste::{grid, told, Job};
use registr::ui::masked;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

fn base() -> Interp {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    i
}
fn meta(i: &Interp, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == name).unwrap() }
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn opened(i: &Interp) -> Rc<Obj> { i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).expect("a form opens") }
fn text(i: &Interp, f: &Rc<Obj>, name: &str, row: usize) -> String { i.show_text(f, item(f, name), Some(row)).replace('\u{a0}', "") }
fn order(i: &Interp) -> (Rc<Obj>, usize) { i.object_form(meta(i, "Заказ"), None).unwrap(); let f = opened(i); let t = item(&f, "Товары"); (f, t) }
fn paste(i: &Interp, f: &Rc<Obj>, from: &str, row: usize, t: &str) -> Job {
    let mut j = i.paste(f, item(f, "Товары"), Some(item(f, from)), row, grid(t)).unwrap().expect("a place for it");
    while !i.paste_more(&mut j, Duration::from_millis(5)).unwrap() {}
    j
}

#[test]
fn cells_of_a_spreadsheet_fill_the_rows() {
    let i = base();
    let (f, t) = order(&i);
    let j = paste(&i, &f, "ТоварыТовар", 0, "Кольцо\t2\tлишнее\r\nцепь\t1,5\r\nКоробка\tдва\r\n");
    assert_eq!((j.len(), j.added), (3, 3));
    // the price came from `ПриИзменении` of the thing, the sum from that of the quantity
    assert_eq!([text(&i, &f, "ТоварыТовар", 1), text(&i, &f, "ТоварыКоличество", 1), text(&i, &f, "ТоварыСумма", 1)], ["Цепь", "1,50", "3600,75"]);
    let bad: Vec<(String, String)> = j.bad.iter().map(|b| (format!("{}:{}", b.row, i.title_of(&f, b.item)), b.why.clone())).collect();
    assert_eq!(bad.iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), ["«лишнее» не число", "«Коробка» не найдено", "«два» не число"].into_iter().filter(|w| j.spare == 0 || !w.contains("лишнее")).collect::<Vec<_>>());
    assert!(told(3, &bad, j.spare, j.left).starts_with("Вставлено строк: 3"));
    assert!(form(&f).dirty.get());
    // over the rows that are there: the first is changed, one is added
    let two = paste(&i, &f, "ТоварыКоличество", 2, "5\n7");
    assert_eq!((two.added, i.count_rows(&f, t).unwrap()), (1, 4));
    assert_eq!(text(&i, &f, "ТоварыКоличество", 2), "5,00");
    i.put_back(&f, t, two.into_before()).unwrap();
    assert_eq!(i.count_rows(&f, t).unwrap(), 3);
    i.put_back(&f, t, j.into_before()).unwrap();
    assert_eq!((i.count_rows(&f, t).unwrap(), form(&f).dirty.get()), (0, false));
}
#[test]
fn two_things_of_one_name_are_not_guessed() {
    let i = base();
    let m = meta(&i, "Товары");
    let v = i.new_with(m, &[("Наименование", Value::str("Кольцо"))], "").unwrap();
    // there is no form of its own for goods: it is written by hand
    assert!(!v);
    i.asks.borrow_mut().clear();
    let c = registr::ui::Form::open(&i, m, None).unwrap();
    let mut c = c;
    c.begin(&i, "наименование", &Value::str("кольцо"));
    assert!(c.write(&i, None), "{:?}", c.error);
    let (f, _) = order(&i);
    let j = paste(&i, &f, "ТоварыТовар", 0, "Кольцо\t2\nСерьги\t1");
    assert_eq!(j.bad.len(), 1);
    assert!(j.bad[0].why.contains("найдено 2"), "{}", j.bad[0].why);
    assert_eq!(text(&i, &f, "ТоварыТовар", 1), "Серьги");
}
#[test]
fn rows_are_sorted_moved_chosen_and_taken_out() {
    let i = base();
    let (f, t) = order(&i);
    paste(&i, &f, "ТоварыТовар", 0, "Цепь\t1\nКольцо\t2\nСерьги\t3");
    let names = |i: &Interp| (0..i.count_rows(&f, t).unwrap()).map(|r| text(i, &f, "ТоварыТовар", r)).collect::<Vec<_>>().join(" ");
    let run = |c: &str| i.command(&f, &format!("Form.Item.Товары.StandardCommand.{c}")).unwrap();
    form(&f).current.set(Some(item(&f, "ТоварыТовар")));
    run("SortListAsc");
    assert_eq!(names(&i), "Кольцо Серьги Цепь");
    run("SortListDesc");
    assert_eq!(names(&i), "Цепь Серьги Кольцо");
    i.stand(&f, t, Some(2)).unwrap();
    run("MoveUp");
    assert_eq!(names(&i), "Цепь Кольцо Серьги");
    run("Copy");
    assert_eq!(names(&i), "Цепь Кольцо Серьги Кольцо");
    run("SelectAll");
    form(&f).items.borrow_mut()[t].picks.retain(|r| *r != 1);
    run("Delete");
    assert_eq!(names(&i), "Кольцо");
    run("OutputList");
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::Sheet { .. })));
    // what does nothing here is not shown
    for (c, y) in [("Form.Item.Товары.StandardCommand.Add", true), ("Form.Item.Товары.StandardCommand.CheckAll", false), ("Form.StandardCommand.PostAndClose", true), ("Form.StandardCommand.CreateFolder", false), ("Form.StandardCommand.Help", false)] { assert_eq!(i.works(&f, c), y, "{c}") }
    assert!(!i.table_commands(&f, t).contains(&"post"));
}
#[test]
fn a_field_is_emptied() {
    let i = base();
    let (f, _) = order(&i);
    let k = item(&f, "Комментарий");
    assert_eq!(i.show_text(&f, k, None), "Новый заказ");
    i.clear(&f, k, None).unwrap();
    assert_eq!(i.show_text(&f, k, None), "");
}
#[test]
fn a_link_leads_to_its_thing() {
    let i = base();
    let r = i.query("ВЫБРАТЬ ПЕРВЫЕ 1 З.Ссылка ИЗ Документ.Заказ КАК З", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    let Value::Ref(m, id) = r else { panic!() };
    let link = i.link_to(m, &id, "");
    assert!(link.starts_with("e1cib/data/Документ.Заказ?ref="));
    assert_eq!(i.goal(&link), Ok(Goal::Thing(m, id)));
    assert_eq!(i.goal(&format!("e1c://filev/C/Base#{link}")), Ok(Goal::Thing(m, id)));
    i.object_form(m, Some(id)).unwrap();
    assert_eq!(i.form_link(&opened(&i)), Some(link));
    assert_eq!(i.goal("e1cib/list/Документ.Заказ"), Ok(Goal::Section(m)));
    assert_eq!(i.goal("e1cib/app/Отчет.Продажи"), Ok(Goal::Section(meta(&i, "Продажи"))));
    assert_eq!(i.goal("https://example.org/a?b=1"), Ok(Goal::Web("https://example.org/a?b=1".into())));
    for t in ["", "file:///etc/passwd", "javascript:alert(1)", "calc.exe", "e1cib/data/Документ.Заказ", "e1cib/data/Документ.Нет?ref=00000000000000000000000000000001", "e1cib/data/Документ.Заказ?ref=00000000000000000000000000000001"] { assert!(i.goal(t).is_err(), "{t}") }
}
#[test]
fn a_mask_leads_the_typing() {
    for (m, t, r) in [("99.99.9999", "25122026", "25.12.2026"), ("+7(999)999-99-99", "9051234567", "+7(905)123-45-67"), ("+7(999)999-99-99", "+7(905)123-45-67", "+7(905)123-45-67"), ("99", "a1b2c3", "12"), ("!!-99", "аб12", "АБ-12"), ("hh:hh", "1fzE", "1f:E")] { assert_eq!(masked(m, t), r, "{m} {t}") }
}
#[path = "shared/orders.rs"]
mod orders;
#[test]
fn the_form_takes_a_link_for_itself() {
    let d = orders::made(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), "own-link");
    let f = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext");
    let x = std::fs::read_to_string(f.join("Form.xml")).unwrap().replacen("<Events>", "<Events><Event name=\"URLProcessing\">Ссылка</Event>", 1);
    std::fs::write(f.join("Form.xml"), x).unwrap();
    let m = std::fs::read_to_string(f.join("Form/Module.bsl")).unwrap() + bsl_text! {
        |
        |&НаКлиенте
        |Процедура Ссылка(Элемент, Адрес, СтандартнаяОбработка)
        |  Если Адрес = "свой" Тогда СтандартнаяОбработка = Ложь; Объект.Комментарий = Адрес; КонецЕсли;
        |КонецПроцедуры
        |
    };
    std::fs::write(f.join("Form/Module.bsl"), m).unwrap();
    let i = Interp::open(&d.0, ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let (f, _) = order(&i);
    let k = item(&f, "Комментарий");
    i.follow(&f, k, "свой").unwrap();
    assert!(i.asks.borrow().is_empty() && i.show_text(&f, k, None) == "свой");
    i.follow(&f, k, "e1cib/list/Документ.Заказ").unwrap();
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::Link(t)) if t == "e1cib/list/Документ.Заказ"));
}
