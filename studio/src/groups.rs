//! Tests of the window: groups of a form that fold and pop up, with the mouse and from the keyboard.
use super::asks::Person;
use super::*;
use eframe::egui::PointerButton;
use registr::form::form as inside;

fn grouped(dir: &Path) {
    let f = dir.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
    let t = std::fs::read_to_string(&f).unwrap();
    let title = |tag: &str, t: &str| format!("<{tag}><v8:item><v8:lang>ru</v8:lang><v8:content>{t}</v8:content></v8:item></{tag}>");
    let group = |n: &str, id: u32, head: &str, how: &str, kids: &str| format!("<UsualGroup name=\"{n}\" id=\"{id}\">{}{how}<ChildItems>{kids}</ChildItems></UsualGroup>", title("Title", head));
    let add = group("Свернута", 60, "Примечания", &format!("<Behavior>Collapsible</Behavior><Collapsed>true</Collapsed><ControlRepresentation>Picture</ControlRepresentation>{}", title("CollapsedRepresentationTitle", "Примечания скрыты")), "<InputField name=\"Прим\" id=\"61\"><DataPath>Объект.Комментарий</DataPath></InputField>")
        + &group("Сверху", 70, "Параметры", "<Behavior>PopUp</Behavior>", "<InputField name=\"Клиент2\" id=\"71\"><DataPath>Объект.Клиент</DataPath></InputField><InputField name=\"Причина2\" id=\"72\"><DataPath>Объект.ПричинаСрочности</DataPath></InputField>");
    assert!(t.contains("<Pages name="));
    std::fs::write(&f, t.replacen("<Pages name=", &format!("{add}<Pages name="), 1)).unwrap();
}
fn shut(p: &Person, name: &str) -> bool { let f = &p.w.over[0].f; let i = inside(f).items.borrow().iter().find(|x| x.name == name).unwrap().clone(); registr::shown::folded(&i) == Some(true) }

#[test]
fn groups_fold_and_pop_up() {
    let (_d, mut p) = Person::with("groups", grouped);
    p.order();
    assert!(shut(&p, "Свернута") && p.place("Примечания скрыты").is_some() && p.place("Комментарий").is_none());
    let low = p.sure("Цена").y;
    p.click("Примечания скрыты");
    // the heading changes its words, the group takes its place and moves what is under it
    assert!(!shut(&p, "Свернута") && p.place("Примечания").is_some() && p.place("Примечания скрыты").is_none() && p.place("Комментарий").is_some());
    assert!(p.sure("Цена").y > low);
    // the heading has the focus after a press: Space folds, Enter opens
    let at = p.sure("Примечания");
    p.point(at, PointerButton::Primary);
    assert!(shut(&p, "Свернута"));
    // from the keyboard: Tab comes to a folded group as to a field
    for k in 0.. { assert!(k < 60, "the heading is not in the order of the keyboard"); p.press(Key::Tab); if p.focus() == "Примечания скрыты" { break } }
    p.press(Key::Space);
    assert!(!shut(&p, "Свернута"));
    p.press(Key::Enter);
    assert!(shut(&p, "Свернута") && p.w.over.len() == 1);
    // a group that pops up lies over the form: nothing moves
    let low = p.sure("Цена").y - p.sure("Параметры").y;
    p.click("Параметры");
    assert!(!shut(&p, "Сверху"));
    assert_eq!(p.sure("Цена").y - p.sure("Параметры").y, low);
    // Esc shuts the group and leaves the form where it is
    p.press(Key::Escape);
    assert!(shut(&p, "Сверху") && p.w.over.len() == 1);
    // a press beside it does the same
    p.click("Параметры");
    assert!(!shut(&p, "Сверху"));
    p.point(pos2(1240.0, 740.0), PointerButton::Primary);
    assert!(shut(&p, "Сверху"));
}
