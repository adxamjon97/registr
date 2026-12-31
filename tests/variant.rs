//! A common form that serves every report: variants, settings of a person, fields made for them, and the document it composes.
use andoza::bsl_text;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Base(PathBuf);
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:mxl="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<ReportResult>Итог</ReportResult><ReportFormType>Main</ReportFormType>
<Events><Event name="OnCreateAtServer">ПриСозданииНаСервере</Event><Event name="BeforeLoadVariantAtServer">ПередВариантом</Event><Event name="OnLoadVariantAtServer">ПриВарианте</Event><Event name="OnSaveVariantAtServer">ПриСохраненииВарианта</Event>
<Event name="OnLoadUserSettingsAtServer">ПриПользовательских</Event><Event name="OnSaveUserSettingsAtServer">ПриСохраненииПользовательских</Event></Events>
<ChildItems><UsualGroup name="Настройки" id="1"/><SpreadSheetDocumentField name="Итог" id="2"><DataPath>Итог</DataPath></SpreadSheetDocumentField></ChildItems>
<Attributes>
<Attribute name="Отчет" id="1"><Type><v8:Type>cfg:ReportObject</v8:Type></Type><MainAttribute>true</MainAttribute></Attribute>
<Attribute name="Итог" id="2"><Type><v8:Type>mxl:SpreadsheetDocument</v8:Type></Type></Attribute>
<Attribute name="Ход" id="3"><Type><v8:Type>xs:string</v8:Type></Type></Attribute>
</Attributes></Form>"#;
const MODULE: &str = bsl_text! {
    |
    |&НаСервере
    |Процедура ПриСозданииНаСервере(Отказ, Стандартная)
    |  Ход = "создание;";
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПередВариантом(Настройки)
    |  Ход = Ход + "перед " + КлючТекущегоВарианта + ";";
    |  Период = Настройки.ПараметрыДанных.Элементы.Найти("Период");
    |  Период.Значение = Новый СтандартныйПериод(Дата(2025, 1, 1), Дата(2025, 12, 31));
    |  Период.Использование = Истина;
    |  Условие = Настройки.Отбор.Элементы.Добавить(Тип("ЭлементОтбораКомпоновкиДанных"));
    |  Условие.ЛевоеЗначение = Новый ПолеКомпоновкиДанных("Количество");
    |  Условие.ВидСравнения = ВидСравненияКомпоновкиДанных.Больше;
    |  Условие.ПравоеЗначение = 1;
    |  Условие.Использование = Ложь;
    |  Условие.ИдентификаторПользовательскойНастройки = "мало";
    |  Условие.ПредставлениеПользовательскойНастройки = "Больше чем";
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПриВарианте(Настройки)
    |  Ход = Ход + "вариант " + КлючТекущегоВарианта + ";";
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПриСохраненииВарианта(Настройки)
    |  Ход = Ход + "сохранен;";
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПриПользовательских(Настройки)
    |  Ход = Ход + "свои " + Настройки.Элементы.Количество() + ";";
    |  СоздатьЭлементыФормыПользовательскихНастроек(Элементы.Настройки);
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПриСохраненииПользовательских(Настройки)
    |  Настройки.ДополнительныеСвойства.Вставить("Свое", 7);
    |КонецПроцедуры
    |
};
fn base(own: bool) -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("registr-variant-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms");
    copy(&root, &dir);
    let f = dir.join("CommonForms/ДляОтчетов/Ext");
    create_dir_all(f.join("Form")).unwrap();
    write(f.join("Form.xml"), FORM).unwrap();
    write(f.join("Form/Module.bsl"), MODULE).unwrap();
    let x = dir.join("Reports/АнализПродаж.xml");
    let t = std::fs::read_to_string(&x).unwrap();
    // the report names the form, or the configuration does for all of them
    if own { write(&x, t.replace("</Properties>", "<DefaultForm>CommonForm.ДляОтчетов</DefaultForm></Properties>")).unwrap() }
    else { write(dir.join("Configuration.xml"), r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><Configuration uuid="0f3f5a35-0a9b-4a51-8f0e-3f0b7c2f9d11"><Properties><Name>Проба</Name><DefaultReportForm>CommonForm.ДляОтчетов</DefaultReportForm></Properties><ChildObjects/></Configuration></MetaDataObject>"#).unwrap() }
    Base(dir)
}
impl Base { fn open(&self) -> Interp { let i = Interp::open(&self.0, self.0.join("base.db").to_str().unwrap()).unwrap(); if self.0.join("filled").exists() { return i } i.call_export("Начало.Заполнить", vec![]).unwrap(); write(self.0.join("filled"), "").unwrap(); i } }
fn report(i: &Interp) -> Rc<Obj> { let f = i.create_form("Отчет.АнализПродаж.Форма", &Value::Undefined).unwrap().expect("the form opens"); i.show_form(&f).unwrap(); f }
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name && !i.gone).unwrap_or_else(|| panic!("no element {name}")) }
/// The fields of the filter: its mark and its value.
fn field(f: &Rc<Obj>) -> (usize, usize) {
    let mark = form(f).items.borrow().iter().position(|i| !i.gone && i.title == "Больше чем" && i.name.ends_with("Использование")).expect("a mark");
    let name = form(f).items.borrow()[mark].name.replace("Использование", "Значение");
    assert!(name.starts_with("КомпоновщикНастроекПользовательскиеНастройкиЭлемент"));
    (mark, item(f, &name))
}
fn told(i: &Interp, f: &Rc<Obj>) -> String { i.text(&i.path_value(f, "ход").unwrap()).unwrap() }
fn cells(i: &Interp, f: &Rc<Obj>) -> String {
    let v = i.path_value(f, "итог").unwrap();
    let Value::Obj(o) = &v else { panic!("a document") };
    let d = registr::sheet::sheet(o).unwrap();
    let d = d.data.borrow();
    d.rows.iter().map(|r| r.cells.values().map(|c| c.text.replace('\u{a0}', "")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("|")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_common_form_shows_a_report_and_keeps_what_a_person_has_set() {
    for own in [true, false] {
        let b = base(own);
        let i = b.open();
        let f = report(&i);
        assert_eq!(told(&i, &f), "создание;перед Основной;вариант Основной;свои 3;", "own {own}");
        i.call_method(&Value::Obj(f.clone()), "СкомпоноватьРезультат", vec![]).unwrap();
        let whole = cells(&i, &f);
        assert!(whole.contains("ИП Каримов") && whole.contains("ООО «Восток»") && whole.contains("Итого"), "{whole}");
        // the fields of the settings stand in the group: a mark and a value of the type of the field
        let (mark, value) = field(&f);
        assert_eq!(i.show_text(&f, value, None), "1");
        i.enter(&f, mark, None, Value::Bool(true)).unwrap();
        i.enter(&f, value, None, Value::int(2)).unwrap();
        i.call_method(&Value::Obj(f.clone()), "СкомпоноватьРезультат", vec![]).unwrap();
        let part = cells(&i, &f);
        assert!(part.contains("ООО «Восток»") && !part.contains("ИП Каримов"), "{part}");
        i.close_form(&f, Value::Undefined, false).unwrap();
        // the next time all of it is there
        let f = report(&i);
        let value = field(&f).1;
        assert_eq!(i.show_text(&f, value, None), "2");
        assert_eq!(i.text(&i.path_value(&f, "отчет.компоновщикнастроек.пользовательскиенастройки.дополнительныесвойства.свое").unwrap()).unwrap(), "7");
    }
}
#[test]
fn a_variant_that_was_saved_is_a_variant_like_the_others() {
    let b = base(true);
    let i = b.open();
    let f = report(&i);
    i.save_variant(&f, "Мой", "Мой вариант").unwrap();
    assert!(told(&i, &f).ends_with("сохранен;"));
    i.call_method(&Value::Obj(f.clone()), "УстановитьТекущийВариант", vec![Value::str("Основной")]).unwrap();
    assert!(told(&i, &f).ends_with("перед Основной;вариант Основной;свои 3;"));
    i.call_method(&Value::Obj(f.clone()), "УстановитьТекущийВариант", vec![Value::str("Мой")]).unwrap();
    // the filter the module adds each time has the same identifier as the saved one: a person sees one
    assert!(told(&i, &f).ends_with("перед Мой;вариант Мой;свои 3;"), "{}", told(&i, &f));
    i.close_form(&f, Value::Undefined, false).unwrap();
    // the last variant of a person comes first
    let f = report(&i);
    assert_eq!(i.text(&i.path_value(&f, "ключтекущеговарианта").unwrap()).unwrap(), "Мой");
}
#[test]
fn an_element_of_settings_is_found_by_its_identifier_whatever_is_added() {
    let b = base(true);
    let i = b.open();
    let f = report(&i);
    let c = i.path_value(&f, "отчет.компоновщикнастроек").unwrap();
    let set = i.call_method(&c, "ПолучитьНастройки", vec![]).unwrap();
    let group = i.path_value(&f, "отчет.компоновщикнастроек.настройки.структура[0]").unwrap();
    let now = i.path_value(&f, "отчет.компоновщикнастроек.настройки").unwrap();
    let id = i.call_method(&now, "ПолучитьИдентификаторПоОбъекту", vec![group.clone()]).unwrap();
    let same = i.call_method(&now, "ПолучитьОбъектПоИдентификатору", vec![id.clone()]).unwrap();
    assert!(same.eq(&group));
    // a copy has the element on the same place
    assert!(!matches!(i.call_method(&set, "ПолучитьОбъектПоИдентификатору", vec![id]).unwrap(), Value::Undefined));
    let id = i.call_method(&now, "ПолучитьИдентификаторПоОбъекту", vec![now.clone()]).unwrap();
    assert!(i.call_method(&now, "ПолучитьОбъектПоИдентификатору", vec![id]).unwrap().eq(&now));
}
