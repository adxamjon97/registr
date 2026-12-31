//! Tests of «Настроить список…» in the window: a list made here and a dynamic list of a form are set by the same dialog.
use super::asks::Person;
use super::*;
use eframe::egui::{Key, PointerButton};
use registr::feed::{Cond, Sort};
use registr::form::{What, form};

fn orders(p: &Person) -> usize { p.w.i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap() }
/// The list of the form of the configuration: its form and its table.
fn table(p: &Person) -> (Rc<registr::objects::Obj>, usize) { let Page::Own(_, w) = &p.w.page else { panic!("{}", p.w.note) }; (w.f.clone(), form(&w.f).items.borrow().iter().position(|x| x.what == What::Table).unwrap()) }
fn open(p: &mut Person) { p.w.go(orders(p)); p.press(Key::F24); }
fn dialog(p: &mut Person) { p.click("Ещё"); p.click("Настроить список…"); assert!(p.place("Настройка списка").is_some()); }

#[test]
fn a_form_is_grouped_and_painted_by_the_dialog() {
    let (_d, mut p) = Person::with("setup-form", |_| ());
    open(&mut p);
    dialog(&mut p);
    p.click("Цвет: Добавить");
    // the dialog is not left by the menu of fields
    p.click("Проведен");
    p.click("Группировка: Добавить");
    p.click("Проведен");
    assert!(p.place("Место: Проведен").is_some());
    p.click("Применить");
    let (f, k) = table(&p);
    let s = p.w.i.list_settings(&f, k).unwrap().now;
    assert_eq!((s.groups.clone(), s.paints.len(), &*s.paints[0].cond.path), (vec!["Проведен".to_string()], 1, "Проведен"));
    p.w.i.settle_list(&f, k, registr::feed::Setup { groups: vec!["Клиент".into()], ..s }, &Default::default()).unwrap();
    p.press(Key::F24);
    let h = p.w.i.list_heads(&f, k).unwrap().unwrap();
    let name = |n: usize| format!("{}: {}, {}", h.all[n].label, h.all[n].text, h.all[n].count);
    assert!(h.all.len() > 1 && p.place(&name(0)).is_some() && p.place(&name(1)).is_some());
    // a folded group takes its rows away, and arrows go past it
    let was = p.place(&name(1)).unwrap().y;
    p.click(&name(0));
    assert!(p.place(&name(1)).unwrap().y < was - 20.0);
    form(&f).items.borrow_mut()[k].row = Some(h.all[1].from);
    p.press(Key::Home);
    assert_eq!(form(&f).items.borrow()[k].row, Some(h.all[1].from));
}
#[test]
fn a_condition_that_is_off_waits_in_the_dialog() {
    let (_d, mut p) = Person::with("setup-off", |_| ());
    open(&mut p);
    let (f, k) = table(&p);
    let n = p.w.i.count_rows(&f, k).unwrap();
    let mut s = p.w.i.list_settings(&f, k).unwrap().now;
    s.filter.push(Cond { how: "Больше".into(), value: Value::int(1_000_000_000), ..Cond::new("СуммаДокумента") });
    p.w.i.settle_list(&f, k, s, &Default::default()).unwrap();
    p.press(Key::F24);
    assert_eq!(p.w.i.count_rows(&f, k).unwrap(), 0);
    p.click("Убрать отбор");
    assert_eq!((p.w.i.count_rows(&f, k).unwrap(), p.w.i.list_settings(&f, k).unwrap().now.filter.len()), (n, 1));
    dialog(&mut p);
    p.click("Использовать");
    p.click("Применить");
    assert_eq!(p.w.i.count_rows(&f, k).unwrap(), 0);
    // the first state is what the configuration gives
    dialog(&mut p);
    p.click("Начальное состояние");
    p.click("Применить");
    assert_eq!((p.w.i.count_rows(&f, k).unwrap(), p.w.i.list_settings(&f, k).unwrap().now.filter.len()), (n, 0));
}
#[test]
fn a_list_of_the_window_has_the_same_dialog() {
    let (_d, mut p) = Person::with("setup-list", |_| ());
    let m = orders(&p);
    let l = List::open(&p.w.i, m, "").unwrap();
    p.w.turn_to(Page::List(l.into()));
    p.press(Key::F24);
    dialog(&mut p);
    // the order of the list is there; one more field goes before it with the arrows
    p.click("Порядок: Добавить");
    p.click("Номер");
    let at = p.place("Место: Номер").unwrap();
    p.point(at, PointerButton::Primary);
    p.press(Key::Tab);
    while p.focus() != "Место: Номер" { p.press(Key::Tab) }
    p.press(Key::ArrowUp);
    p.click("Применить");
    let Page::List(x) = &p.w.page else { panic!() };
    let by = |n: &str, down| Sort { path: n.into(), down };
    assert_eq!(x.feed.settings(&p.w.i, None).now.order, [by("Номер", false), by("Дата", true)]);
    // the other window of the list has it, too
    let l = List::open(&p.w.i, m, "").unwrap();
    assert_eq!(l.feed.settings(&p.w.i, None).now.order.len(), 2);
}
