use super::*;
use crate::app::{Stand, stand_of};
use eframe::egui::{Event as In, Key, Modifiers, PointerButton, pos2};
use registr::role_draft::tag_of;

const CTRL: Modifiers = Modifiers::COMMAND;
/// The shop with the page of the seller open.
fn shop(name: &str) -> Stand {
    let mut s = stand_of(name, "../examples/savdo");
    s.open("Роль Продавец");
    assert!(s.app.role().is_some(), "{}", s.app.status);
    s
}
fn page(s: &mut Stand) -> &mut RolePage { s.app.role().unwrap() }
fn click(s: &mut Stand, x: f32, y: f32) {
    let at = pos2(x, y);
    s.frame(vec![In::PointerMoved(at)]);
    for pressed in [true, false] { s.frame(vec![In::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) }
    s.turn();
}

#[test]
fn the_page_opens_on_what_is_given_and_the_filters_count() {
    let mut s = shop("role-open");
    let p = page(&mut s);
    assert_eq!((p.shown, p.counts[1], p.chosen().map(|o| o.tag)), (Shown::Given, 0, Some("Document")));
    assert!(p.counts[0] > 5 && p.counts[0] < p.counts[2], "{:?}", p.counts);
    let objects = |p: &RolePage| p.rows.iter().filter(|r| matches!(r, Row::Object(_))).count();
    assert_eq!(objects(p), p.counts[0]);
    p.show(Shown::All);
    assert_eq!(objects(p), p.counts[2]);
    // what was found is seen in a folded group, too
    let Some(Row::Group(k, n)) = p.rows.iter().find(|r| matches!(r, Row::Group(k, _) if KINDS[*k].0 == "Catalog")).copied() else { panic!() };
    p.fold(k);
    assert_eq!(objects(p), p.counts[2] - n);
    p.query = "товар".into();
    p.list();
    assert!(p.rows.contains(&Row::Group(k, 1)), "{:?}", p.rows);
    // the node of the tree leads to the same page
    let pages = s.app.pages.len();
    let n = s.app.project.as_ref().unwrap().tree(&[crate::project::ROLES.to_string()].into()).into_iter().find(|n| n.label == "Продавец").unwrap();
    s.app.click(&n);
    assert_eq!(s.app.pages.len(), pages);
}

#[test]
fn arrows_and_space_change_a_right_and_undo_and_save_work() {
    let mut s = shop("role-keys");
    let path = page(&mut s).chosen().unwrap().path.clone();
    let source = page(&mut s).draft.text().to_string();
    for _ in 0..3 { s.press(Key::ArrowRight) }
    assert_eq!(page(&mut s).draft.column(&path, Column::Delete), Mark::Off);
    s.press(Key::Space);
    assert_eq!(page(&mut s).draft.column(&path, Column::Delete), Mark::On);
    assert!(page(&mut s).dirty());
    s.press(Key::ArrowDown);
    assert_ne!(page(&mut s).chosen().unwrap().path, path);
    s.key(CTRL, Key::Z);
    assert_eq!(page(&mut s).draft.text(), source);
    s.key(CTRL, Key::Y);
    s.key(CTRL, Key::S);
    assert!(!page(&mut s).dirty(), "{}", s.app.status);
    let file = s.dir.join("cfg/Roles/Продавец/Ext/Rights.xml");
    assert_eq!(std::fs::read_to_string(file).unwrap(), page(&mut s).draft.text());
}

#[test]
fn a_restriction_is_typed_and_holds_for_other_rights() {
    let mut s = shop("role-rows");
    page(&mut s).choose("Document.Реализация");
    s.turn();
    assert!(page(&mut s).same());
    page(&mut s).set_rules("Read", vec![Rule { fields: vec![], text: "ГДЕ Склад = &Нет".into() }]);
    let limited = |p: &RolePage, r: &str| p.draft.rules("Document.Реализация", r).first().map(|r| r.text.clone());
    for r in ["Read", "Insert", "Update"] { assert_eq!(limited(page(&mut s), r).as_deref(), Some("ГДЕ Склад = &Нет")) }
    assert_eq!((page(&mut s).counts[1], limited(page(&mut s), "Delete")), (1, None));
    // the parameter is not there: said in words
    s.until(|a| matches!(a.pages.iter().find_map(|p| if let crate::app::Page::Role(r) = p { r.trial.done.as_ref() } else { None }), Some(Err(x)) if x.contains("Нет параметра сеанса «Нет»")));
    page(&mut s).set_same(false);
    page(&mut s).set_rules("Update", vec![]);
    assert!(!page(&mut s).same() && limited(page(&mut s), "Update").is_none() && limited(page(&mut s), "Insert").is_some());
    // typed letters go into the text when the page is saved
    page(&mut s).typed = Some(("Read".into(), 0, "ГДЕ ПометкаУдаления = ЛОЖЬ".into()));
    assert!(page(&mut s).dirty());
    s.key(CTRL, Key::S);
    assert_eq!(limited(page(&mut s), "Read").as_deref(), Some("ГДЕ ПометкаУдаления = ЛОЖЬ"));
    // the base is not there yet: nothing is counted, and why is said
    s.until(|a| matches!(a.pages.iter().find_map(|p| if let crate::app::Page::Role(r) = p { r.trial.done.as_ref() } else { None }), Some(Ok(Err(_)))));
    page(&mut s).set_same(true);
    assert_eq!(limited(page(&mut s), "Update"), limited(page(&mut s), "Read"));
}

#[test]
fn the_mouse_presses_the_box_under_it() {
    let mut s = shop("role-mouse");
    // boxes are looked for by moving along the first line, not by numbers of the look
    let path = page(&mut s).chosen().unwrap().path.clone();
    let before = page(&mut s).draft.text().to_string();
    let mut hit = false;
    'all: for y in (150..420).step_by(12) { for x in (560..900).step_by(16) { click(&mut s, x as f32, y as f32); if s.app.role().is_some_and(|p| p.draft.text() != before) { hit = true; break 'all } } }
    assert!(hit);
    assert!(!path.is_empty() && page(&mut s).draft.can_back(false));
}

/// Five thousand objects: a frame costs as much as the lines that are seen.
#[test]
fn five_thousand_objects_are_quick() {
    let mut s = shop("role-big");
    let p = page(&mut s);
    p.objects.extend((0..5000).map(|n| Object { tag: "InformationRegister", name: format!("Регистр{n}"), path: format!("InformationRegister.Регистр{n}") }));
    let t = Instant::now();
    p.count();
    p.show(Shown::All);
    let list = t.elapsed();
    s.turn();
    s.press(Key::End);
    assert_eq!(page(&mut s).chosen().map(|o| tag_of(&o.path).to_string()).as_deref(), page(&mut s).objects.last().map(|o| o.tag));
    let t = Instant::now();
    for _ in 0..50 { s.frame(vec![]) }
    let frame = t.elapsed() / 50;
    let t = Instant::now();
    s.press(Key::Space);
    println!("list {list:?}, frame {frame:?}, change {:?}", t.elapsed());
    assert!(frame < Duration::from_millis(16) && list < Duration::from_millis(100), "{list:?} {frame:?}");
}
