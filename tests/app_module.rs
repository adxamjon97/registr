//! The module of the managed application: statements outside its methods, its variables and methods in the other modules of the client. Forms that fail to open tell why.
use andoza::bsl_text;
use registr::interp::Interp;
use std::path::{Path, PathBuf};

const FORM: &str = "Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl";
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let t = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
fn made(name: &str) -> Dir {
    let d = Dir(std::env::temp_dir().join(format!("registr-app-{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&d.0);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &d.0);
    d.write("CommonModules/Клиентский.xml", &std::fs::read_to_string(d.0.join("CommonModules/Начало.xml")).unwrap().replace("Начало", "Клиентский").replace("087ba9d4", "087ba9d5").replace("<Server>true</Server>", "<ClientManagedApplication>true</ClientManagedApplication>"));
    d
}
impl Dir {
    fn write(&self, file: &str, text: &str) { let p = self.0.join(file); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap() }
    fn app(&self, text: &str) { self.write("Ext/ManagedApplicationModule.bsl", text) }
    fn client(&self, text: &str) { self.write("CommonModules/Клиентский/Ext/Module.bsl", text) }
    fn open(&self) -> Interp { Interp::open(&self.0, ":memory:").unwrap() }
}
fn call(i: &Interp, f: &str) -> String { i.call_export(&format!("Клиентский.{f}"), vec![]).unwrap_or_else(|x| panic!("{f}: {x}")).text() }
fn order(i: &Interp) -> usize { i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap() }

#[test]
fn statements_outside_methods_run_once_before_the_first_event() {
    let d = made("body");
    d.app(bsl_text! {
        |Перем глСчет Экспорт;
        |Перем Своя;
        |Процедура ПередНачаломРаботыСистемы(Отказ)
        |  глСчет = глСчет + Своя;
        |КонецПроцедуры
        |глСчет = 1;
        |Своя = 10;
        |
    });
    d.client(bsl_text! {
        |Функция Счет() Экспорт
        |  Возврат глСчет;
        |КонецФункции
        |
    });
    let i = d.open();
    assert!(i.begin_work().unwrap());
    assert_eq!((call(&i, "Счет"), call(&i, "Счет")), ("11".into(), "11".into()));
}
#[test]
fn a_module_of_statements_alone_runs() {
    let d = made("alone");
    d.app("Сообщить(\"начало\");\n");
    d.client("");
    let i = d.open();
    i.begin_work().unwrap();
    assert_eq!(*i.messages.borrow(), ["начало"]);
}
#[test]
fn exported_names_are_global_on_the_client() {
    let d = made("global");
    d.app(bsl_text! {
        |Перем глИмя Экспорт;
        |Перем Тайна;
        |Функция Привет(Кому) Экспорт
        |  Тайна = Тайна + 1;
        |  Возврат глИмя + Кому + Тайна;
        |КонецФункции
        |Тайна = 0;
        |глИмя = "а";
        |
    });
    d.client(bsl_text! {
        |Функция Проба() Экспорт
        |  глИмя = "б";
        |  Возврат Привет("в") + Привет("г");
        |КонецФункции
        |Функция Чужое() Экспорт
        |  Тайна = 5;
        |  Возврат Привет("д");
        |КонецФункции
        |Функция Нет() Экспорт
        |  Возврат Тайна;
        |КонецФункции
        |
    });
    let i = d.open();
    // a client module may be the first to need them
    assert_eq!(call(&i, "Проба"), "бв1бг2");
    // a variable without `Экспорт` belongs to the module of the application alone
    assert_eq!(call(&i, "Чужое"), "бд3");
    assert!(i.call_export("Клиентский.Нет", vec![]).is_err());
}
#[test]
fn a_form_keeps_its_own_variable_of_the_same_name() {
    let d = made("form");
    d.app(bsl_text! {
        |Перем глИмя Экспорт;
        |Перем Тайна;
        |глИмя = "общее";
        |Тайна = "чужая";
        |
    });
    d.write(FORM, bsl_text! {
        |&НаКлиенте
        |Перем Тайна;
        |&НаКлиенте
        |Процедура ПриОткрытии(Отказ)
        |  Заголовок = глИмя + (Тайна = Неопределено);
        |  глИмя = "из формы";
        |КонецПроцедуры
        |
    });
    d.client(bsl_text! {
        |Функция Имя() Экспорт
        |  Возврат глИмя;
        |КонецФункции
        |
    });
    let i = d.open();
    assert!(i.object_form(order(&i), None).unwrap());
    let f = i.opened.borrow()[0].clone();
    assert_eq!(i.get(&registr::value::Value::Obj(f), "заголовок").unwrap().text(), "общееДа");
    assert_eq!(call(&i, "Имя"), "из формы");
}
#[test]
fn an_error_in_the_statements_is_told() {
    let d = made("error");
    d.app("Перем глИмя Экспорт;\nВызватьИсключение \"нет связи\";\n");
    d.client(bsl_text! {
        |Функция Имя() Экспорт
        |  Возврат глИмя;
        |КонецФункции
        |
    });
    assert!(d.open().begin_work().unwrap_err().to_string().contains("нет связи"));
    let i = d.open();
    call(&i, "Имя");
    assert!(i.messages.borrow().iter().any(|m| m.contains("нет связи")));
}

#[test]
fn a_form_that_fails_to_open_gives_the_error() {
    for (head, event) in [("&НаКлиенте\nПроцедура ПриОткрытии(Отказ)", "ПриОткрытии"), ("&НаСервере\nПроцедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)", "ПриСозданииНаСервере"), ("&НаКлиенте\nАсинх Процедура ПриОткрытии(Отказ)", "Асинх ПриОткрытии")] {
        let d = made("fails");
        d.write(FORM, &format!("{head}\n\tВызватьИсключение \"не открою\";\nКонецПроцедуры\n"));
        d.client("");
        let i = d.open();
        i.call_export("Начало.Заполнить", vec![]).unwrap();
        let v = i.query("ВЫБРАТЬ Т.Ссылка ИЗ Документ.Заказ КАК Т", &std::rc::Rc::new(registr::objects::Obj::Struct(Default::default()))).unwrap().last().unwrap().rows[0][0].clone();
        let registr::value::Value::Ref(m, id) = v else { panic!() };
        let told = [
            ("object_form", i.object_form(m, Some(id)).err()), ("new_in", i.new_in(m, None).err()), ("show_ref", i.show_ref(&v).err()),
            ("open_named", i.open_named("Документ.Заказ.ФормаОбъекта", &registr::value::Value::Undefined).and_then(|f| i.show_form(&f.unwrap())).err()),
        ];
        for (how, e) in told { let e = e.unwrap_or_else(|| panic!("{event}, {how}: no error")).to_string(); assert!(e.contains("не открою"), "{event}, {how}: {e}") }
        // nothing half open stays
        assert!(i.opened.borrow().is_empty() && i.asks.borrow().is_empty());
    }
}
#[test]
fn a_module_that_fails_to_name_the_form_is_heard() {
    let d = made("which");
    d.write("Documents/Заказ/Ext/ManagerModule.bsl", bsl_text! {
        |Процедура ОбработкаПолученияФормы(ВидФормы, Параметры, ВыбраннаяФорма, ДополнительнаяИнформация, СтандартнаяОбработка)
        |  ВызватьИсключение "какая форма";
        |КонецПроцедуры
        |
    });
    d.client("");
    let i = d.open();
    // the window asks this first, and with `false` it silently made a plain list
    assert!(i.has_form("Документ.Заказ.ФормаСписка"));
    assert!(i.create_form("Документ.Заказ.ФормаСписка", &registr::value::Value::Undefined).err().unwrap().to_string().contains("какая форма"));
    assert!(!i.has_form("Документ.НетТакого.ФормаСписка"));
}
