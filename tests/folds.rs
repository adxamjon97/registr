//! Groups of a form that fold and pop up: their headings, the module and what a person has folded.
use andoza::bsl_text;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::shown::folded;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Base(PathBuf);
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<Events><Event name="OnCreateAtServer">ПриСозданииНаСервере</Event></Events>
<ChildItems>
<UsualGroup name="Первая" id="1"><Title><v8:item><v8:lang>ru</v8:lang><v8:content>Подробно</v8:content></v8:item></Title><Behavior>Collapsible</Behavior><CollapsedRepresentationTitle><v8:item><v8:lang>ru</v8:lang><v8:content>Подробно: пусто</v8:content></v8:item></CollapsedRepresentationTitle><Collapsed>true</Collapsed><ControlRepresentation>TitleHyperlink</ControlRepresentation><ChildItems><InputField name="Имя" id="2"><DataPath>Имя</DataPath></InputField></ChildItems></UsualGroup>
<UsualGroup name="Вторая" id="3"><Title><v8:item><v8:lang>ru</v8:lang><v8:content>Еще</v8:content></v8:item></Title><Behavior>PopUp</Behavior><ChildItems><InputField name="Имя2" id="4"><DataPath>Имя</DataPath></InputField></ChildItems></UsualGroup>
<UsualGroup name="Третья" id="5"><Title><v8:item><v8:lang>ru</v8:lang><v8:content>Простая</v8:content></v8:item></Title><ChildItems><InputField name="Имя3" id="6"><DataPath>Имя</DataPath></InputField></ChildItems></UsualGroup>
</ChildItems>
<Attributes><Attribute name="Имя" id="1"><Type><v8:Type>xs:string</v8:Type></Type></Attribute><Attribute name="Сказано" id="2"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes></Form>"#;
const MODULE: &str = bsl_text! {
    |
    |&НаСервере
    |Процедура ПриСозданииНаСервере(Отказ, Стандартная)
    |  Сказать();
    |КонецПроцедуры
    |Процедура Сказать() Экспорт
    |  Сказано = "" + Элементы.Первая.Скрыта() + Элементы.Вторая.Скрыта() + Элементы.Третья.Скрыта();
    |КонецПроцедуры
    |Процедура Изменить() Экспорт
    |  Элементы.Третья.Поведение = ПоведениеОбычнойГруппы.Свертываемая;
    |  Элементы.Третья.ЗаголовокСвернутогоОтображения = "Свернуто";
    |  Элементы.Третья.Скрыть();
    |  Элементы.Первая.ОтображениеУправления = ОтображениеУправленияОбычнойГруппы.Картинка;
    |КонецПроцедуры
    |
};
#[test]
fn groups_fold_and_the_next_form_knows_it() {
    let dir = std::env::temp_dir().join(format!("registr-folds-{}", std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &dir);
    let f = dir.join("CommonForms/Группы/Ext");
    std::fs::create_dir_all(f.join("Form")).unwrap();
    std::fs::write(f.join("Form.xml"), FORM).unwrap();
    std::fs::write(f.join("Form/Module.bsl"), MODULE).unwrap();
    let b = Base(dir);
    let i = Interp::open(&b.0, ":memory:").unwrap();
    let open = |p: &Value| i.create_form("ОбщаяФорма.Группы", p).unwrap().unwrap();
    let k = |f: &Rc<Obj>, n: &str| form(f).items.borrow().iter().position(|x| x.name == n).unwrap();
    let said = |f: &Rc<Obj>| i.text(&i.path_value(f, "сказано").unwrap()).unwrap();
    let state = |f: &Rc<Obj>, n: &str| { let k = k(f, n); (folded(&form(f).items.borrow()[k]), i.group_title(f, k)) };
    let f = open(&Value::Undefined);
    // the file says how each of them begins; one that pops up is shut, an usual one is never
    assert_eq!(said(&f), "ДаДаНет");
    assert_eq!(state(&f, "Первая"), (Some(true), "Подробно: пусто".into()));
    assert_eq!(state(&f, "Вторая"), (Some(true), "Еще".into()));
    assert_eq!(state(&f, "Третья").0, None);
    let first = |f: &Rc<Obj>| form(f).items.borrow()[k(f, "Первая")].clone();
    assert!(registr::folds::by_link(&first(&f)) && registr::folds::pops(&form(&f).items.borrow()[k(&f, "Вторая")]));
    // the module changes a group
    i.call_method(&Value::Obj(f.clone()), "Изменить", vec![]).unwrap();
    assert_eq!(state(&f, "Третья"), (Some(true), "Свернуто".into()));
    assert!(!registr::folds::by_link(&first(&f)));
    // the person opens one, and it is open the next time; what has popped up is not remembered
    i.turn_group(&f, k(&f, "Первая"), false);
    i.turn_group(&f, k(&f, "Вторая"), false);
    assert_eq!(state(&f, "Первая"), (Some(false), "Подробно".into()));
    let f = open(&Value::Undefined);
    assert_eq!(said(&f), "НетДаНет");
    i.turn_group(&f, k(&f, "Первая"), true);
    i.call_method(&Value::Obj(f.clone()), "Сказать", vec![]).unwrap();
    assert_eq!(said(&f), "ДаДаНет");
    assert_eq!(said(&open(&Value::Undefined)), "ДаДаНет");
}
