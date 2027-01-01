//! Commands of the configuration: which are in the sections, which fit a thing, who sees them, and what they get.
#[path = "shared/actions.rs"]
mod actions;
#[path = "shared/orders.rs"]
mod orders;
use registr::form::Ask;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::sections::interface;
use registr::users::Login;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn made(name: &str) -> orders::Folder { let d = orders::made(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), name); actions::add(&d.0); d }
fn base(d: &orders::Folder) -> Interp { let i = Interp::open(&d.0, ":memory:").unwrap(); i.call_export("Начало.Заполнить", vec![]).unwrap(); i.messages.borrow_mut().clear(); i }
fn shown(i: &Interp) -> Vec<String> { interface(i).iter().map(|s| format!("{}: {}", s.title, s.actions.iter().map(|(t, g)| format!("{t} [{}]", names(i, g))).collect::<Vec<_>>().join(", "))).collect() }
fn names(i: &Interp, k: &[usize]) -> String { k.iter().map(|k| i.cfg.actions[*k].title.as_str()).collect::<Vec<_>>().join(", ") }
fn meta(i: &Interp, n: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
fn at(i: &Interp, n: &str) -> usize { i.cfg.actions.iter().position(|a| a.name.rsplit('.').next() == Some(n)).unwrap() }
fn said(i: &Interp) -> String { i.messages.borrow_mut().drain(..).collect::<Vec<_>>().join("|") }
fn set(i: &Interp, n: &str) { let d = i.create_object(meta(i, n)).unwrap(); i.set(&d, "значение", Value::Bool(true)).unwrap(); i.call_method(&d, "Записать", vec![]).unwrap(); }

#[test]
fn a_section_has_its_commands() {
    let d = made("section");
    let i = base(&d);
    let v = shown(&i);
    // hidden by the command interface, switched off by an option, waiting for a parameter: these are not there
    assert_eq!(v, ["Торговля: Перейти [Очередь заказов], Отчёты [Сводка дня], Сервис [Обменяться данными], Разное [Сверка]", "Обмены: Сервис [Обменяться данными]", "Все объекты: "]);
    set(&i, "Прочее");
    assert!(shown(&i)[0].contains("Лишняя"));
    i.act_on(at(&i, "Обмен"), &[], None).unwrap();
    assert_eq!(said(&i), "Обмен: Неопределено Неопределено");
    // another group and another order by the command interface
    let f = d.0.join("Subsystems/Торговля/Ext/CommandInterface.xml");
    let t = std::fs::read_to_string(&f).unwrap().replace("</CommandInterface>", "<CommandsPlacement><Command name=\"CommonCommand.Сводка\"><CommandGroup>ActionsPanelTools</CommandGroup><Placement>Auto</Placement></Command></CommandsPlacement><CommandsOrder><Command name=\"CommonCommand.Сводка\"><CommandGroup>ActionsPanelTools</CommandGroup></Command></CommandsOrder></CommandInterface>");
    std::fs::write(&f, t).unwrap();
    assert_eq!(shown(&base(&d))[0], "Торговля: Перейти [Очередь заказов], Сервис [Сводка дня, Обменяться данными], Разное [Сверка]");
    // without subsystems they stand beside the things
    std::fs::remove_dir_all(d.0.join("Subsystems")).unwrap();
    let v = shown(&base(&d));
    assert!(v[0].starts_with("Документы: Перейти [Очередь заказов], Отчёты [Сводка дня]") && v[1..].iter().all(|s| s.ends_with(": ")), "{v:?}");
}
#[test]
fn a_command_gets_its_things() {
    let d = made("things");
    let i = base(&d);
    let (order, clients) = (meta(&i, "Заказ"), meta(&i, "Клиенты"));
    assert_eq!(names(&i, &i.actions(order)), "Напечатать ярлыки, Повторить заказ");
    assert_eq!(names(&i, &i.actions(clients)), "");
    set(&i, "Письма");
    assert_eq!(names(&i, &i.actions(clients)), "Написать письмо");
    let all = i.query("ВЫБРАТЬ З.Ссылка ИЗ Документ.Заказ КАК З", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows.iter().map(|r| r[0].clone()).collect::<Vec<_>>();
    assert!(all.len() > 1);
    i.act_on(at(&i, "Ярлыки"), &all, None).unwrap();
    assert_eq!(said(&i), format!("Ярлыки: {} Заказ Неопределено", all.len()));
    i.act_on(at(&i, "Повтор"), &all[..1], None).unwrap();
    assert_eq!(said(&i), "Повтор: Заказ");
    assert!(i.act_on(at(&i, "Повтор"), &all, None).is_err());
    // in the form of an order: it is the source; a form that was changed is written first
    let Value::Ref(_, id) = all[0] else { panic!() };
    i.object_form(order, Some(id)).unwrap();
    let f = i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).unwrap();
    assert_eq!(names(&i, &i.actions_in(&f)), "Напечатать ярлыки, Повторить заказ");
    // a narrow window shows the number and not the name of the kind
    let (full, short) = (i.form_title(&f), i.form_title_short(&f));
    assert!(full.len() > short.len() && full.ends_with(&short) && short.starts_with(|sign: char| sign.is_ascii_digit()), "«{full}» and «{short}»");
    said(&i);
    i.act_in(&f, at(&i, "Ярлыки")).unwrap();
    assert!(said(&i).starts_with("Ярлыки: 1 Заказ Форма"));
    // in a list: every chosen row for a command that takes many, the current one for the others
    let list = i.create_form("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    i.show_form(&list).unwrap();
    let table = registr::form::form(&list).items.borrow().iter().position(|item| item.what == registr::form::What::Table).unwrap();
    i.stand(&list, table, Some(0)).unwrap();
    registr::form::form(&list).items.borrow_mut()[table].picks = vec![0, 1];
    said(&i);
    i.act_in(&list, at(&i, "Ярлыки")).unwrap();
    assert!(said(&i).starts_with("Ярлыки: 2 Заказ Форма"));
    registr::form::form(&f).dirty.set(true);
    assert!(i.act_in(&f, at(&i, "Ярлыки")).unwrap_err().to_string().contains("Сначала запишите"));
    // a button with the same command
    i.command(&f, "CommonCommand.Ярлыки").unwrap();
    assert!(said(&i).starts_with("Ярлыки: 1 Заказ"));
    // what the form hides, and what it shows itself
    let x = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
    let t = std::fs::read_to_string(&x).unwrap();
    let hide = "<CommandInterface><CommandBar><Item><Command>CommonCommand.Ярлыки</Command><Type>Auto</Type><Visible><xr:Common>false</xr:Common></Visible></Item></CommandBar></CommandInterface></Form>";
    std::fs::write(&x, t.replace("</Form>", hide)).unwrap();
    let i = base(&d);
    let r = i.query("ВЫБРАТЬ ПЕРВЫЕ 1 З.Ссылка ИЗ Документ.Заказ КАК З", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    let Value::Ref(_, id) = r else { panic!() };
    i.asks.borrow_mut().clear();
    i.object_form(order, Some(id)).unwrap();
    let f = i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).unwrap();
    assert_eq!(names(&i, &i.actions_in(&f)), "Повторить заказ");
}
#[test]
fn rights_hide_commands() {
    let d = made("rights");
    let at = d.0.join("base.db").to_string_lossy().into_owned();
    let i = Interp::open(&d.0, &at).unwrap();
    i.add_user("Хозяин", "", &["Хозяин"]).unwrap();
    let enter = |n: &str| Interp::open_as(&d.0, &at, Login::Name { name: n.into(), password: String::new() }).unwrap();
    let i = enter("Хозяин");
    i.add_user("Продавец", "", &["Продавец"]).unwrap();
    let i = enter("Продавец");
    assert_eq!(shown(&i), ["Торговля: Перейти [Очередь заказов], Сервис [Обменяться данными]", "Все объекты: "]);
    assert_eq!(names(&i, &i.actions(meta(&i, "Заказ"))), "");
}
