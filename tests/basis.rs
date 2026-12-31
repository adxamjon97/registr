//! Input dialogs of modules, entering on the basis of something, texts and forms that a manager gives.
use registr::feed::Feed;
use registr::form::{form, Ask};
use registr::input::Own;
use registr::interp::Interp;
use registr::sheet::Font;
use registr::objects::Obj;
use registr::ui::{Edit, Form};
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

#[path = "shared/orders.rs"]
mod orders;
fn base(name: &str) -> (orders::Folder, Interp) {
    let d = orders::made(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), name);
    let i = Interp::open(&d.0, ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    i.messages.borrow_mut().clear();
    (d, i)
}
fn meta(i: &Interp, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == name).unwrap() }
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn opened(i: &Interp) -> Rc<Obj> { i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).expect("a form opens") }
fn rows(i: &Interp, q: &str) -> Vec<Vec<Value>> { i.query(q, &Rc::new(Obj::Struct(Default::default()))).unwrap().pop().unwrap().rows }
fn order(i: &Interp) -> Value { rows(i, "ВЫБРАТЬ Т.Ссылка ИЗ Документ.Заказ КАК Т УПОРЯДОЧИТЬ ПО Т.Дата")[1][0].clone() }
fn open(i: &Interp, v: &Value) -> Rc<Obj> { i.show_ref(v).unwrap(); opened(i) }

#[test]
fn a_module_asks_for_a_value() {
    let (_d, i) = base("ask");
    let f = open(&i, &order(&i));
    let ask = |c: &str| { i.press(&f, item(&f, &format!("Кнопка{c}"))).unwrap(); match i.asks.borrow_mut().pop() { Some(Ask::Input(x, n)) => (x, n), _ => panic!("a question about a value") } };
    let said = || i.show_text(&f, item(&f, "Комментарий"), None);
    let text = |t: &str| Edit::Text(t.into());

    let (x, who) = ask("Строку");
    assert_eq!((x.title.as_str(), x.value.text().as_str(), x.kinds.len(), x.lines), ("Что передать?", "Привет", 1, false));
    // no longer than it may be
    i.notify(&who, x.take(0, &text("Доброе утро, мир")).unwrap()).unwrap();
    assert_eq!(said(), "Строку: Строка Доброе утр");
    // the person has changed his mind
    i.notify(&who, Value::Undefined).unwrap();
    assert_eq!(said(), "Строку: нет ");
    assert!(ask("Строки").0.lines);

    let (x, who) = ask("Число");
    assert_eq!(x.take(0, &text("1000")).unwrap_err(), "не больше 999,9");
    assert!(x.take(0, &text("много")).is_err());
    i.notify(&who, x.take(0, &text("12*2,5")).unwrap()).unwrap();
    assert_eq!(said(), "Число: Число 30");

    let (x, who) = ask("Дату");
    i.notify(&who, x.take(0, &text("25.12.2026 14:30")).unwrap()).unwrap();
    assert_eq!(said(), "Дату: Дата 25.12.2026 0:00:00");

    let (x, _) = ask("Клиента");
    assert!(matches!(&x.value, Value::Ref(m, id) if *m == meta(&i, "Клиенты") && *id == [0; 16]));
    // several types: the one the value has goes first, another begins empty
    let (x, _) = ask("Любое");
    assert_eq!(x.kinds.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["Строка", "Число", "Булево"]);
    assert_eq!((x.at, x.first(1).text(), x.first(0).text()), (1, "7".into(), String::new()));
    // a period: the dialog begins with that of the module
    let (x, who) = ask("Срок");
    assert_eq!(x.period.unwrap().unwrap().text(), "Январь 2025");
    i.notify(&who, registr::input::period_of(x.period.unwrap().map(|s| s.step(1)))).unwrap();
    assert_eq!(said(), "Срок: Стандартный период 01.02.2025 - 28.02.2025");
    i.notify(&who, Value::Undefined).unwrap();
}
/// The dialogs of a schedule and of a font: what they begin with, the answer, and none.
#[test]
fn a_schedule_and_a_font_are_asked_for() {
    let (_d, i) = base("own");
    let f = open(&i, &order(&i));
    let ask = |c: &str| { i.press(&f, item(&f, &format!("Кнопка{c}"))).unwrap(); match i.asks.borrow_mut().pop() { Some(Ask::Input(x, n)) => (x, n), _ => panic!("a question about a value") } };
    let said = || i.show_text(&f, item(&f, "Комментарий"), None);

    let (x, who) = ask("График");
    let Some(Own::Schedule(s)) = x.own else { panic!("a schedule") };
    assert_eq!((s.from, s.days, s.told().as_str()), (9 * 3600, 1, "Каждый день, в 09:00"));
    i.notify(&who, registr::schedule::schedule_value(s)).unwrap();
    assert!(said().starts_with("График: Расписание"), "{}", said());
    let (_, who) = ask("График");
    i.notify(&who, Value::Undefined).unwrap();
    assert_eq!(said(), "График: нет ");

    let (x, who) = ask("Буквы");
    let Some(Own::Font(Some(font))) = x.own else { panic!("a font") };
    assert_eq!((font.name.as_str(), font.size), ("Arial", 14.0));
    i.notify(&who, registr::input::font_answer(Some(Font { bold: true, ..font }))).unwrap();
    assert!(said().starts_with("Буквы: Шрифт"), "{}", said());
    let auto = registr::input::font_answer(None);
    assert_eq!(["Вид", "Имя"].map(|n| i.text(&i.get(&auto, &n.to_lowercase()).unwrap()).unwrap()), ["АвтоШрифт", "Arial"]);
}
#[test]
fn a_document_is_made_on_the_basis_of_another() {
    let (_d, i) = base("basis");
    let (orders, returns, clients) = (meta(&i, "Заказ"), meta(&i, "Возврат"), meta(&i, "Клиенты"));
    assert_eq!((i.makes(orders), i.makes(clients), i.makes(returns)), (vec![returns], vec![orders], vec![]));
    let from = order(&i);
    let f = open(&i, &from);
    // what is typed is not in the base yet, and it is the base that the new one is filled from
    i.enter(&f, item(&f, "Срочный"), None, Value::Bool(false)).unwrap();
    assert!(i.press(&f, item(&f, "НаОсновании")).unwrap_err().text.contains("Сначала запишите"));
    i.command(&f, "Form.StandardCommand.Reread").unwrap();
    for button in ["НаОсновании", "ВозвратПоЗаказу"] {
        i.press(&f, item(&f, button)).unwrap();
        let Some(Ask::New(m, params)) = i.asks.borrow_mut().pop() else { panic!("a form made from the metadata") };
        assert_eq!(m, returns);
        let mut x = Form::begun(&i, m, &params).unwrap();
        assert!(i.get(x.object(), "Заказ".to_lowercase().as_str()).unwrap().eq(&from));
        assert_eq!(x.tabs[0].rows.len(), 1);
        assert!(x.write(&i, Some("Запись")), "{:?}", x.error);
    }
    assert_eq!(rows(&i, "ВЫБРАТЬ Т.Количество ИЗ Документ.Возврат.Товары КАК Т ГДЕ Т.Ссылка.Клиент = Т.Ссылка.Заказ.Клиент").len(), 2);
    // an order has a form of its own, and it is opened filled
    let client = rows(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Клиенты КАК Т ГДЕ Т.Наименование = \"ИП Каримов\"")[0][0].clone();
    i.make(orders, &client).unwrap();
    let f = opened(&i);
    assert_eq!(i.show_text(&f, item(&f, "Клиент"), None), "ИП Каримов № 2");
    // nothing is made from what is not written
    assert!(i.basis(&f).is_none() && i.more(&f).is_empty());
    assert!(i.command(&f, "Form.StandardCommand.SetDeletionMark").is_err());
    i.write_form(&f, None).unwrap();
    assert!(i.basis(&f).is_some());
}
#[test]
fn commands_of_a_form_and_of_a_list() {
    let (_d, i) = base("more");
    let v = order(&i);
    let f = open(&i, &v);
    let names = |f: &Rc<Obj>| i.more(f).into_iter().map(|c| c.1).collect::<Vec<_>>();
    let run = |f: &Rc<Obj>, c: &str| i.command(f, &format!("Form.StandardCommand.{c}")).unwrap();
    assert_eq!(names(&f), ["Скопировать", "Перечитать", "Отменить проведение", "Пометить на удаление"]);
    run(&f, "UndoPosting");
    assert_eq!(names(&f), ["Скопировать", "Перечитать", "Пометить на удаление"]);
    run(&f, "SetDeletionMark");
    assert!(names(&f).contains(&"Снять пометку удаления") && !form(&f).dirty.get());
    run(&f, "SetDeletionMark");
    // what is typed goes away
    i.enter(&f, item(&f, "ПричинаСрочности"), None, Value::str("ждут")).unwrap();
    run(&f, "Reread");
    assert_eq!((i.show_text(&f, item(&f, "ПричинаСрочности"), None), form(&f).dirty.get()), (String::new(), false));
    run(&f, "Copy");
    let c = opened(&i);
    assert_eq!(i.show_text(&c, item(&c, "Клиент"), None), "ИП Каримов № 2");
    run(&f, "PostAndClose");
    assert!(!form(&f).open.get());
    // the list does the same to its row; a plain catalog is copied by the form made from the metadata
    let l = i.create_form("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    i.show_form(&l).unwrap();
    let t = (0..form(&l).items.borrow().len()).find(|t| form(&l).items.borrow()[*t].what == registr::form::What::Table).unwrap();
    i.stand(&l, t, None).unwrap();
    // without a row there is only the setting of the list itself
    assert_eq!(names(&l), ["Настроить список…"]);
    assert!(i.count_rows(&l, t).unwrap() > 1);
    i.stand(&l, t, Some(0)).unwrap();
    assert!(names(&l).contains(&"Провести"));
    i.asks.borrow_mut().clear();
    run(&l, "CreateBasedOn");
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::New(m, _)) if m == meta(&i, "Возврат")));
    assert!(i.command(&l, "Form.StandardCommand.CreateFolder").is_err());
    let goods = rows(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Цепь\"")[0][0].clone();
    let p = Obj::Struct(Default::default());
    if let Obj::Struct(s) = &p { registr::interp::struct_put(s, "ЗначениеКопирования", goods).unwrap() }
    i.open_named("Справочник.Товары.ФормаОбъекта", &Value::obj(p)).unwrap();
    let Some(Ask::New(m, p)) = i.asks.borrow_mut().pop() else { panic!("a copy") };
    let x = Form::begun(&i, m, &p).unwrap();
    assert_eq!(i.get(x.object(), "наименование").unwrap().text(), "Цепь");
}
#[test]
fn a_manager_says_how_things_are_called() {
    let (_d, i) = base("called");
    let clients = meta(&i, "Клиенты");
    let asked = || i.messages.borrow_mut().drain(..).filter(|t| t == "поля").count();
    let all = rows(&i, "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Клиенты КАК Т УПОРЯДОЧИТЬ ПО Т.Код");
    assert_eq!(i.text(&all[0][0]).unwrap(), "ООО «Восток» № 1");
    assert_eq!(asked(), 1);
    // a page of a list asks once for all its rows, a query does, too
    let feed = Feed::open(&i, meta(&i, "Заказ")).unwrap();
    let (page, _) = feed.line(&i, 0).unwrap().unwrap();
    let n = feed.fields.iter().position(|f| f.name == "Клиент").unwrap();
    assert_eq!(page.iter().map(|l| l.cells[n].as_str()).collect::<Vec<_>>(), ["ООО «Восток» № 1", "ИП Каримов № 2", "ООО «Восток» № 1"]);
    assert_eq!(asked(), 1);
    let q = rows(&i, "ВЫБРАТЬ ПРЕДСТАВЛЕНИЕ(Т.Клиент), Т.Клиент.Представление ИЗ Документ.Заказ КАК Т УПОРЯДОЧИТЬ ПО Т.Дата");
    assert!(q[1].iter().all(|v| v.text() == "ИП Каримов № 2"));
    assert_eq!(asked(), 2);
    let l = i.create_form("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    i.show_form(&l).unwrap();
    let k = (0..form(&l).items.borrow().len()).find(|k| form(&l).items.borrow()[*k].path.ends_with(".клиент")).unwrap();
    let t = i.table_of(&l, k).unwrap();
    asked();
    for _ in 0..3 { let v: Vec<String> = (0..i.count_rows(&l, t).unwrap()).map(|r| i.show_text(&l, k, Some(r))).collect(); assert!(v.iter().all(|t| t.contains(" № ")), "{v:?}"); }
    assert_eq!(asked(), 1);
    // the usual text stays when the module leaves it to the platform
    let o = i.create_object(clients).unwrap();
    i.set(&o, "наименование", Value::str("Обычный")).unwrap();
    i.call_method(&o, "Записать", vec![]).unwrap();
    assert_eq!(i.text(&i.get(&o, "ссылка").unwrap()).unwrap(), "Обычный");
    // one that is not there
    assert!(i.text(&Value::Ref(clients, [7; 16])).unwrap().starts_with("<Объект не найден>"));
    // the choice shows the same
    let w = registr::choice::Wish { metas: vec![clients], ..Default::default() };
    assert_eq!(i.offer(&w, "ИП", 20).unwrap()[0].text, "ИП Каримов № 2");
    // or what the module offers itself
    let w = registr::choice::Wish { metas: vec![meta(&i, "Товары")], ..Default::default() };
    let offer = |t: &str| i.offer(&w, t, 20).unwrap().into_iter().map(|c| c.text).collect::<Vec<_>>();
    assert_eq!((offer("дорогое"), offer("цепь")), (vec!["Цепь, 2400,50".to_string()], vec!["Цепь".to_string()]));
}
#[test]
fn a_manager_gives_the_form() {
    let (_d, i) = base("gives");
    let p = Obj::Struct(Default::default());
    if let Obj::Struct(s) = &p { registr::interp::struct_put(s, "Списком", Value::Bool(true)).unwrap() }
    let f = i.open_named("Документ.Заказ.ФормаОбъекта", &Value::obj(p)).unwrap().unwrap();
    assert_eq!(form(&f).def.name, "Документ.Заказ.Форма.ФормаСписка");
    let f = i.open_named("Документ.Заказ.ФормаОбъекта", &Value::Undefined).unwrap().unwrap();
    assert_eq!(form(&f).def.name, "Документ.Заказ.Форма.ФормаДокумента");
}
