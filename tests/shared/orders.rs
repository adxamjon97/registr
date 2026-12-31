//! The example with orders, where things are made on the basis of others, modules say how clients are called, and a form asks for values.
use andoza::bsl_text;
use std::path::Path;

pub struct Folder(pub std::path::PathBuf);
impl Drop for Folder { fn drop(&mut self) { if std::env::var_os("REGISTR_KEEP").is_some() { return } let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
fn change(f: &Path, a: &str, b: &str) { let t = std::fs::read_to_string(f).unwrap(); assert!(t.contains(a), "{f:?}: {a}"); std::fs::write(f, t.replacen(a, b, 1)).unwrap(); }
fn attribute(n: u32, name: &str, ty: &str) -> String { format!(r#"<Attribute uuid="c0000000-0000-4000-8000-00000000000{n}"><Properties><Name>{name}</Name><Type>{ty}</Type></Properties></Attribute>"#) }

const ASKS: &str = bsl_text!(
    r#"
    |
    |&НаКлиенте
    |Процедура Спросить(Команда)
    |  Кто = Новый ОписаниеОповещения("Ответ", ЭтотОбъект, Команда.Имя + ": ");
    |  Если Команда.Имя = "Строку" Тогда ПоказатьВводСтроки(Кто, "Привет", "Что передать?", 10);
    |  ИначеЕсли Команда.Имя = "Строки" Тогда ПоказатьВводСтроки(Кто, , "Письмо", , Истина);
    |  ИначеЕсли Команда.Имя = "Число" Тогда ПоказатьВводЧисла(Кто, 5, "Сколько?", 4, 1);
    |  ИначеЕсли Команда.Имя = "Дату" Тогда ПоказатьВводДаты(Кто, '20250501', "Когда?", ЧастиДаты.Дата);
    |  ИначеЕсли Команда.Имя = "Клиента" Тогда ПоказатьВводЗначения(Кто, , "Кому?", Новый ОписаниеТипов("СправочникСсылка.Клиенты"));
    |  ИначеЕсли Команда.Имя = "Любое" Тогда ПоказатьВводЗначения(Кто, 7, "Значение", Новый ОписаниеТипов("Строка,Число,Булево"));
    |  ИначеЕсли Команда.Имя = "Срок" Тогда Диалог = Новый ДиалогРедактированияСтандартногоПериода; Диалог.Период = Новый СтандартныйПериод('20250101', '20250131235959'); Диалог.Показать(Кто);
    |  ИначеЕсли Команда.Имя = "График" Тогда Р = Новый РасписаниеРегламентногоЗадания; Р.ПериодПовтораДней = 1; Р.ВремяНачала = '00010101090000'; Диалог = Новый ДиалогРасписанияРегламентногоЗадания(Р); Диалог.Показать(Кто);
    |  ИначеЕсли Команда.Имя = "Буквы" Тогда Диалог = Новый ДиалогВыбораШрифта; Диалог.Шрифт = Новый Шрифт("Arial", 14); Диалог.Показать(Кто);
    |  КонецЕсли;
    |КонецПроцедуры
    |&НаКлиенте
    |Процедура Ответ(Значение, Начало) Экспорт
    |  Объект.Комментарий = Начало + ?(Значение = Неопределено, "нет", ТипЗнч(Значение)) + " " + Строка(Значение);
    |КонецПроцедуры
    |
    "#
);
const CLIENTS: &str = bsl_text!(
    r#"
    |
    |Процедура ОбработкаПолученияПолейПредставления(Поля, СтандартнаяОбработка)
    |  СтандартнаяОбработка = Ложь;
    |  Поля.Добавить("Наименование");
    |  Поля.Добавить("Код");
    |  Сообщить("поля");
    |КонецПроцедуры
    |Процедура ОбработкаПолученияПредставления(Данные, Представление, СтандартнаяОбработка)
    |  Если Данные.Наименование = "Обычный" Тогда Возврат КонецЕсли;
    |  СтандартнаяОбработка = Ложь;
    |  Представление = Данные.Наименование + " № " + Число(Данные.Код);
    |КонецПроцедуры
    |
    "#
);
const ORDERS: &str = bsl_text! {
    |
    |Процедура ОбработкаПолученияФормы(ВидФормы, Параметры, ВыбраннаяФорма, ДополнительнаяИнформация, СтандартнаяОбработка)
    |  Если ВидФормы = "ФормаОбъекта" И Параметры.Свойство("Списком") Тогда
    |    СтандартнаяОбработка = Ложь;
    |    ВыбраннаяФорма = "ФормаСписка";
    |  КонецЕсли;
    |КонецПроцедуры
    |
};
const ORDER: &str = bsl_text! {
    |
    |Процедура ОбработкаЗаполнения(ДанныеЗаполнения, ТекстЗаполнения, СтандартнаяОбработка)
    |  Если ТипЗнч(ДанныеЗаполнения) = Тип("СправочникСсылка.Клиенты") Тогда Клиент = ДанныеЗаполнения КонецЕсли;
    |КонецПроцедуры
    |
};
const RETURN: &str = bsl_text! {
    |
    |Процедура ОбработкаЗаполнения(ДанныеЗаполнения, СтандартнаяОбработка)
    |  Если ТипЗнч(ДанныеЗаполнения) <> Тип("ДокументСсылка.Заказ") Тогда Возврат КонецЕсли;
    |  Заказ = ДанныеЗаполнения;
    |  Клиент = ДанныеЗаполнения.Клиент;
    |  Для Каждого Откуда Из ДанныеЗаполнения.Товары Цикл ЗаполнитьЗначенияСвойств(Товары.Добавить(), Откуда) КонецЦикла;
    |КонецПроцедуры
    |
};
const GOODS: &str = bsl_text! {
    |
    |Процедура ОбработкаПолученияДанныхВыбора(ДанныеВыбора, Параметры, СтандартнаяОбработка)
    |  Если Параметры.СтрокаПоиска <> "дорогое" Тогда Возврат КонецЕсли;
    |  СтандартнаяОбработка = Ложь;
    |  ДанныеВыбора = Новый СписокЗначений;
    |  ДанныеВыбора.Добавить(Справочники.Товары.НайтиПоНаименованию("Цепь"), "Цепь, 2400,50");
    |КонецПроцедуры
    |
};
pub fn made(from: &Path, name: &str) -> Folder {
    let d = Folder(std::env::temp_dir().join(format!("registr-orders-{name}-{}", std::process::id())));
    copy(from, &d.0);
    let put = |f: &str, t: &str| { let p = d.0.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() };
    let head = r#"<?xml version="1.0" encoding="UTF-8"?><MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">"#;
    let basis = |of: &str| format!(r#"<BasedOn><xr:Item xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="xr:MDObjectRef">{of}</xr:Item></BasedOn>"#);
    put("Documents/Возврат.xml", &format!(r#"{head}<Document uuid="d0000000-0000-4000-8000-000000000001"><Properties><Name>Возврат</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>Возврат от клиента</v8:content></v8:item></Synonym><NumberType>String</NumberType><NumberLength>6</NumberLength><Autonumbering>true</Autonumbering>{}</Properties><ChildObjects>{}{}<TabularSection uuid="d0000000-0000-4000-8000-000000000002"><Properties><Name>Товары</Name></Properties><ChildObjects>{}{}</ChildObjects></TabularSection></ChildObjects></Document></MetaDataObject>"#,
        basis("Document.Заказ"), attribute(1, "Клиент", "<v8:Type>cfg:CatalogRef.Клиенты</v8:Type>"), attribute(2, "Заказ", "<v8:Type>cfg:DocumentRef.Заказ</v8:Type>"), attribute(3, "Товар", "<v8:Type>cfg:CatalogRef.Товары</v8:Type>"), attribute(4, "Количество", "<v8:Type>xs:decimal</v8:Type>")));
    change(&d.0.join("Documents/Заказ.xml"), "<DefaultObjectForm>", &format!("{}<DefaultObjectForm>", basis("Catalog.Клиенты")));
    put("Documents/Возврат/Ext/ObjectModule.bsl", RETURN);
    put("Documents/Заказ/Ext/ObjectModule.bsl", ORDER);
    put("Documents/Заказ/Ext/ManagerModule.bsl", ORDERS);
    put("Catalogs/Клиенты/Ext/ManagerModule.bsl", CLIENTS);
    put("Catalogs/Товары/Ext/ManagerModule.bsl", GOODS);
    let form = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
    let m = form.with_file_name("Form").join("Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + ASKS).unwrap();
    let all = ["Строку", "Строки", "Число", "Дату", "Клиента", "Любое", "Срок", "График", "Буквы"];
    let button = |n: usize, name: &str, command: &str| format!(r#"<Button name="{name}" id="{}"><Type>UsualButton</Type><CommandName>{command}</CommandName></Button>"#, 300 + n);
    change(&form, "<ChildItems>\n<UsualGroup name=\"Шапка\"", &format!("<ChildItems>\n<UsualGroup name=\"Вопросы\" id=\"299\"><Group>Horizontal</Group><ShowTitle>false</ShowTitle><ChildItems>{}{}{}</ChildItems></UsualGroup>\n<UsualGroup name=\"Шапка\"", all.iter().enumerate().map(|(n, c)| button(n, &format!("Кнопка{c}"), &format!("Form.Command.{c}"))).collect::<String>(), button(40, "НаОсновании", "Form.StandardCommand.CreateBasedOn"), button(41, "ВозвратПоЗаказу", "Document.Возврат.StandardCommand.CreateBasedOn")));
    change(&form, "<Commands>", &format!("<Commands>{}", all.iter().enumerate().map(|(n, c)| format!(r#"<Command name="{c}" id="{}"><Action>Спросить</Action></Command>"#, 330 + n)).collect::<String>()));
    d
}
