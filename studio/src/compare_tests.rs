//! The page of the comparison without a real window. The second configuration is a changed copy of the example.
use super::*;
use crate::app::App;
use crate::app::{Stand, stand_of};
use eframe::egui::{Key, Modifiers};
use registr::change::{Draft, Part, create, file};
use registr::meta::Kind;
use std::path::Path;

const MODULE: &str = "Catalogs/Товары/Ext/ManagerModule.bsl";
const OWN: &str = "Функция Сумма(Строка) Экспорт\n\tВозврат Строка.Цена;\nКонецФункции\n\nПроцедура Чек() Экспорт\nКонецПроцедуры\n";
const NEW: &str = "Функция Сумма(Строка) Экспорт\n\tИтог = Строка.Цена;\n\tВозврат Итог;\nКонецФункции\n";

fn put(p: &Path, t: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() }
/// The page is open and compared with the folder `other`: a new catalog, a field of its type and a method that differs.
fn stand(name: &str) -> (Stand, PathBuf) {
    let mut s = stand_of(name, "../examples/savdo");
    let (own, other) = (s.dir.join("cfg"), s.dir.join("other"));
    fn copy(a: &Path, b: &Path) { for e in std::fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { put(&b.join(e.file_name()), ""); std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
    copy(&own, &other);
    put(&own.join(MODULE), OWN);
    put(&other.join(MODULE), NEW);
    create(&other, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    let mut d = Draft::open(&file(&other, Kind::Catalog, "Товары")).unwrap();
    d.add(&[], "Attribute", "Полка", "ru", &[Part::Ref("Catalog".into(), "Полки".into())]).unwrap();
    d.save().unwrap();
    s.app.command(crate::app::Cmd::Compare);
    s.turn();
    s.app.compare.as_mut().unwrap().start(Other::Folder { path: other.clone() });
    s.until(|a| ready(a));
    (s, other)
}
fn ready(a: &App) -> bool { a.compare.as_ref().unwrap().board.as_ref().is_some_and(|b| b.view.is_some() || b.c.nodes.is_empty()) }
fn board(s: &mut Stand) -> &mut Board { s.app.compare.as_mut().unwrap().board.as_mut().unwrap() }
fn labels(s: &mut Stand) -> Vec<String> { board(s).rows.iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.label)).collect() }
fn node(s: &mut Stand, title: &str) -> usize { board(s).c.nodes.iter().position(|n| n.title == title).unwrap() }
fn idle(a: &App) -> bool { a.compare.as_ref().unwrap().work.is_none() && ready(a) }

#[test]
fn the_tree_is_seen_and_goes_by_keys() {
    let (mut s, _) = stand("compare-tree");
    assert_eq!(labels(&mut s), ["Справочник.Полки", "Справочник.Товары", "  Реквизит «Полка»", "  Модуль менеджера"]);
    assert_eq!(board(&mut s).marked, 4);
    s.press(Key::ArrowDown);
    s.press(Key::ArrowLeft);
    assert_eq!(labels(&mut s).len(), 2);
    s.press(Key::Space);
    let n = node(&mut s, "Справочник.Товары");
    assert_eq!((board(&mut s).rule(n), board(&mut s).marked), (Rule::Keep, 1));
    s.press(Key::Space);
    assert_eq!(board(&mut s).marked, 4);
    // a filter hides objects, not the decisions
    board(&mut s).seen[0] = false;
    board(&mut s).lay();
    assert_eq!((labels(&mut s).len(), board(&mut s).marked), (1, 4));
}

#[test]
fn lines_stand_beside_each_other_and_f7_goes_by_places() {
    let (mut s, _) = stand("compare-lines");
    let n = node(&mut s, "Модуль менеджера");
    board(&mut s).choose(n);
    s.until(ready);
    let v = board(&mut s).view.as_ref().unwrap();
    let texts: Vec<(Option<&str>, Option<&str>)> = v.pairs.iter().map(|p| (p.own.as_ref().map(|h| h.text.trim()), p.other.as_ref().map(|h| h.text.trim()))).collect();
    assert_eq!(texts[..4], [(Some("Функция Сумма(Строка) Экспорт"), Some("Функция Сумма(Строка) Экспорт")), (Some("Возврат Строка.Цена;"), Some("Итог = Строка.Цена;")), (None, Some("Возврат Итог;")), (Some("КонецФункции"), Some("КонецФункции"))]);
    assert_eq!((v.places.clone(), v.bare.clone(), v.disputes.len()), (vec![1, 4], vec![false, true], 1));
    s.press(Key::F7);
    assert_eq!(board(&mut s).place, 1);
    s.key(Modifiers::SHIFT, Key::F7);
    assert_eq!(board(&mut s).place, 0);
}

/// A dispute stops the merge and is shown; when it is settled the files change, and one button brings them back.
#[test]
fn a_dispute_is_settled_then_merged_and_undone() {
    let (mut s, _) = stand("compare-merge");
    let was = std::fs::read_to_string(s.dir.join("cfg").join(MODULE)).unwrap();
    s.app.compare.as_mut().unwrap().merge(Links::Checked);
    s.until(idle);
    let n = node(&mut s, "Модуль менеджера");
    assert_eq!(board(&mut s).at, Some(n));
    assert!(matches!(&s.app.compare.as_ref().unwrap().note, Some(Note::Bad { text }) if text.starts_with("1 спор")));

    board(&mut s).settle(n, 0, Pick::Other);
    s.app.compare.as_mut().unwrap().merge(Links::Checked);
    s.until(|a| idle(a) && a.compare.as_ref().unwrap().back);
    let now = std::fs::read_to_string(s.dir.join("cfg").join(MODULE)).unwrap();
    assert!(now.contains("Возврат Итог;") && now.contains("Процедура Чек()"), "{now}");
    s.until(|a| a.project.as_ref().unwrap().cfg.find(Kind::Catalog, "полки").is_some());

    s.app.compare.as_mut().unwrap().undo();
    s.until(|a| idle(a) && !a.compare.as_ref().unwrap().back);
    assert_eq!(std::fs::read_to_string(s.dir.join("cfg").join(MODULE)).unwrap(), was);
}

#[test]
fn what_is_missing_can_be_taken_as_well() {
    let (mut s, _) = stand("compare-missing");
    let (shelf, module) = (node(&mut s, "Справочник.Полки"), node(&mut s, "Модуль менеджера"));
    board(&mut s).flag(shelf, false);
    board(&mut s).flag(module, false);
    s.app.compare.as_mut().unwrap().merge(Links::Checked);
    s.until(|a| !a.compare.as_ref().unwrap().missing.is_empty());
    s.turn();
    assert_eq!(s.app.compare.as_ref().unwrap().missing[0].what, "Справочник.Полки");
    s.app.compare.as_mut().unwrap().take_missing();
    s.until(|a| idle(a) && a.compare.as_ref().unwrap().back);
    assert!(s.dir.join("cfg/Catalogs/Полки.xml").is_file());
    s.app.compare.as_mut().unwrap().undo();
    s.until(idle);
}

#[test]
fn a_folder_without_a_configuration_is_said() {
    let (mut s, _) = stand("compare-empty");
    let empty = s.dir.join("drafts");
    std::fs::create_dir_all(&empty).unwrap();
    s.app.compare.as_mut().unwrap().start(Other::Folder { path: empty });
    s.until(|a| a.compare.as_ref().unwrap().work.is_none());
    let p = s.app.compare.as_ref().unwrap();
    assert!(p.other.is_none() && matches!(&p.note, Some(Note::Bad { text }) if text.contains("Configuration.xml")));
}
