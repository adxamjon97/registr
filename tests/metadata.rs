//! `Метаданные`: whatever the files of a configuration say, collections, names in both languages, values of properties.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
const HEAD: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">"#;
/// `tests/kinds` with more objects in it.
fn base(name: &str) -> (Folder, Interp) {
    let d = std::env::temp_dir().join(format!("registr-metadata-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &d);
    let f = |p: &str, t: &str| { let p = d.join(p); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() };
    let mut n = 0;
    let mut object = |p: &str, tag: &str, props: &str, kids: &str| { n += 1; f(p, &format!("{HEAD}<{tag} uuid=\"d0000000-0000-4000-8000-0000000000{n:02}\"><Properties>{props}</Properties><ChildObjects>{kids}</ChildObjects></{tag}></MetaDataObject>")) };
    let title = |ru: &str| format!("<v8:item><v8:lang>en</v8:lang><v8:content>English</v8:content></v8:item><v8:item><v8:lang>ru</v8:lang><v8:content>{ru}</v8:content></v8:item>");
    object("CommonModules/Проба.xml", "CommonModule", "<Name>Проба</Name><Comment>для проверки</Comment><Server>true</Server><ServerCall>true</ServerCall><ReturnValuesReuse>DuringSession</ReturnValuesReuse>", "");
    object("Catalogs/Товары.xml", "Catalog", &format!("<Name>Товары</Name><Synonym>{}</Synonym><Comment>все, что продаётся</Comment><Hierarchical>true</Hierarchical><HierarchyType>HierarchyOfItems</HierarchyType><Owners><xr:Item xsi:type=\"xr:MDObjectRef\">Catalog.Клиенты</xr:Item></Owners><CodeLength>7</CodeLength><DescriptionLength>40</DescriptionLength><CodeType>String</CodeType><PredefinedDataUpdate>DontAutoUpdate</PredefinedDataUpdate>
        <StandardAttributes><xr:StandardAttribute name=\"Description\"><xr:FillChecking>ShowError</xr:FillChecking><xr:Synonym>{}</xr:Synonym><xr:ToolTip/></xr:StandardAttribute></StandardAttributes>
        <Characteristics><xr:Characteristic><xr:CharacteristicTypes from=\"Catalog.Клиенты\"><xr:KeyField>Catalog.Клиенты.StandardAttribute.Ref</xr:KeyField><xr:TypesFilterField/><xr:TypesFilterValue xsi:type=\"xs:string\">Вид 1</xr:TypesFilterValue></xr:CharacteristicTypes>
        <xr:CharacteristicValues from=\"Catalog.Товары.TabularSection.Свойства\"><xr:ObjectField>Catalog.Товары.TabularSection.Свойства.StandardAttribute.LineNumber</xr:ObjectField><xr:TypeField>Catalog.Товары.TabularSection.Свойства.Attribute.Свойство</xr:TypeField><xr:ValueField>Catalog.Товары.TabularSection.Свойства.Attribute.Значение</xr:ValueField></xr:CharacteristicValues></xr:Characteristic></Characteristics>
        <InputByString><xr:Field>Catalog.Товары.StandardAttribute.Description</xr:Field><xr:Field>Catalog.Товары.Attribute.Цена</xr:Field></InputByString><DefaultObjectForm>Catalog.Товары.Form.ФормаЭлемента</DefaultObjectForm><DefaultListForm/><ObjectPresentation>{}</ObjectPresentation><DataLockControlMode>Managed</DataLockControlMode><FutureProperty>1</FutureProperty>", title("Товары и услуги"), title("Название"), title("Товар")),
        "<Attribute uuid=\"d0000000-0000-4000-8000-000000000101\"><Properties><Name>Цена</Name><Comment>с налогом</Comment><Type><v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>10</v8:Digits><v8:FractionDigits>2</v8:FractionDigits></v8:NumberQualifiers></Type><MinValue xsi:type=\"xs:decimal\">0</MinValue><MaxValue xsi:nil=\"true\"/><Indexing>Index</Indexing><Use>ForFolderAndItem</Use>
         <ChoiceParameters><app:item name=\"Отбор.Активен\"><app:value xsi:type=\"xs:boolean\">true</app:value></app:item></ChoiceParameters><ChoiceParameterLinks><xr:Link><xr:Name>Отбор.Владелец</xr:Name><xr:DataPath xsi:type=\"xs:string\">Объект.Владелец</xr:DataPath><xr:ValueChange>Clear</xr:ValueChange></xr:Link></ChoiceParameterLinks></Properties></Attribute>
         <TabularSection uuid=\"d0000000-0000-4000-8000-000000000102\"><Properties><Name>Свойства</Name><Comment>свои</Comment></Properties><ChildObjects><Attribute uuid=\"d0000000-0000-4000-8000-000000000103\"><Properties><Name>Свойство</Name><Comment>какое</Comment><Type><v8:Type>xs:string</v8:Type></Type></Properties></Attribute><Attribute uuid=\"d0000000-0000-4000-8000-000000000104\"><Properties><Name>Значение</Name><Type><v8:Type>xs:string</v8:Type></Type></Properties></Attribute></ChildObjects></TabularSection>
         <Form>ФормаЭлемента</Form><Command uuid=\"d0000000-0000-4000-8000-000000000105\"><Properties><Name>Печать</Name><Group>FormCommandBarImportant</Group><ParameterUseMode>Multiple</ParameterUseMode><ModifiesData>true</ModifiesData></Properties></Command>");
    object("Catalogs/Товары/Forms/ФормаЭлемента.xml", "Form", "<Name>ФормаЭлемента</Name><Comment>главная</Comment><FormType>Managed</FormType>", "");
    object("Subsystems/Продажи.xml", "Subsystem", "<Name>Продажи</Name><Content><xr:Item xsi:type=\"xr:MDObjectRef\">Catalog.Товары</xr:Item><xr:Item xsi:type=\"xr:MDObjectRef\">CommonModule.Проба</xr:Item></Content>", "<Subsystem>Розница</Subsystem>");
    object("Subsystems/Продажи/Subsystems/Розница.xml", "Subsystem", "<Name>Розница</Name><Comment>внутри</Comment><IncludeInCommandInterface>false</IncludeInCommandInterface><Content><xr:Item xsi:type=\"xr:MDObjectRef\">Document.Заказ</xr:Item></Content>", "");
    object("CommonCommands/Обмен.xml", "CommonCommand", "<Name>Обмен</Name><CommandParameterType><v8:Type>cfg:CatalogRef.Товары</v8:Type></CommandParameterType>", "");
    object("HTTPServices/Склад.xml", "HTTPService", "<Name>Склад</Name><RootURL>stock</RootURL><SessionMaxAge>20</SessionMaxAge>", "<URLTemplate uuid=\"d0000000-0000-4000-8000-000000000106\"><Properties><Name>Остаток</Name><Template>/rest/{id}</Template></Properties><ChildObjects><Method uuid=\"d0000000-0000-4000-8000-000000000107\"><Properties><Name>Взять</Name><HTTPMethod>GET</HTTPMethod><Handler>ОстатокВзять</Handler></Properties></Method></ChildObjects></URLTemplate>");
    object("CommandGroups/Печать.xml", "CommandGroup", "<Name>Печать</Name><Category>FormCommandBar</Category>", "");
    object("ExchangePlans/Узлы.xml", "ExchangePlan", "<Name>Узлы</Name><CodeLength>3</CodeLength><DescriptionLength>50</DescriptionLength><DistributedInfoBase>true</DistributedInfoBase>", "");
    f("ExchangePlans/Узлы/Ext/Content.xml", "<ExchangePlanContent xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\"><Item><Metadata>Catalog.Товары</Metadata><AutoRecord>Allow</AutoRecord></Item><Item><Metadata>Document.Заказ</Metadata><AutoRecord>Deny</AutoRecord></Item></ExchangePlanContent>");
    f("CommonModules/Проба/Ext/Module.bsl", bsl_text! {
        |Функция Пуск(Текст) Экспорт
        |  Перем Р;
        |  Выполнить(Текст);
        |  Возврат Р;
        |КонецФункции
        |
    });
    let i = Interp::open(&d, ":memory:").unwrap();
    (Folder(d), i)
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Проба.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
/// The value of an expression as a text.
#[track_caller]
fn is(i: &Interp, what: &str, want: &str) { assert_eq!(run(i, &if what.contains("\"|\"") { format!("Т = Метаданные.Справочники.Товары; Р = \"\" + {what}") } else { format!("Т = Метаданные.Справочники.Товары; Р = \"\" + ({what})") }).unwrap_or_else(|x| panic!("{what}: {x}")), want, "{what}"); }
/// Names in a collection.
#[track_caller]
fn has(i: &Interp, what: &str, want: &str) { assert_eq!(run(i, &format!("Т = Метаданные.Справочники.Товары; Р = \"\"; Для Каждого Э Из {what} Цикл Р = Р + Э.Имя + \" \"; КонецЦикла")).unwrap_or_else(|x| panic!("{what}: {x}")).trim(), want, "{what}"); }

#[test]
fn properties_come_from_files() {
    let (_d, i) = base("props");
    is(&i, "Т.Комментарий", "все, что продаётся");
    is(&i, "Т.Synonym + \"|\" + Т.ПредставлениеОбъекта + \"|\" + Т.ПолноеИмя() + \"|\" + Т.Представление()", "Товары и услуги|Товар|Справочник.Товары|Товары и услуги");
    is(&i, "Т.Иерархический + \"|\" + Т.ДлинаКода + \"|\" + Т.ДлинаНаименования + \"|\" + Т.CodeLength", "Да|7|40|7");
    is(&i, "Т.ВидИерархии = Метаданные.СвойстваОбъектов.ВидИерархии.ИерархияЭлементов", "Да");
    is(&i, "Т.HierarchyType = Metadata.ObjectProperties.HierarchyType.HierarchyFoldersAndItems", "Нет");
    is(&i, "Т.ОбновлениеПредопределенныхДанных = Метаданные.СвойстваОбъектов.ОбновлениеПредопределенныхДанных.НеОбновлятьАвтоматически", "Да");
    is(&i, "Т.РежимУправленияБлокировкойДанных", "Управляемый");
    is(&i, "Т.ОсновнаяФормаОбъекта.ПолноеИмя() + \"|\" + Т.ОсновнаяФормаОбъекта.Комментарий + \"|\" + Т.ОсновнаяФормаОбъекта.ТипФормы + \"|\" + (Т.ОсновнаяФормаСписка = Неопределено)", "Справочник.Товары.Форма.ФормаЭлемента|главная|Управляемая|Да");
    has(&i, "Т.Владельцы", "Клиенты");
    has(&i, "Т.ВводПоСтроке", "Наименование Цена");
    is(&i, "Т.Владельцы.Содержит(Метаданные.Справочники.Клиенты)", "Да");
    // of attributes and of rows
    is(&i, "Т.Реквизиты.Цена.Комментарий + \"|\" + Т.Реквизиты.Цена.МинимальноеЗначение + \"|\" + (Т.Реквизиты.Цена.МаксимальноеЗначение = Неопределено) + \"|\" + Т.Реквизиты.Цена.Индексирование + \"|\" + Т.Реквизиты.Цена.Использование", "с налогом|0|Да|Индексировать|ДляГруппыИЭлемента");
    is(&i, "Т.Реквизиты.Цена.ПараметрыВыбора[0].Имя + Т.Реквизиты.Цена.ПараметрыВыбора[0].Значение + \"|\" + Т.Реквизиты.Цена.СвязиПараметровВыбора[0].ПутьКДанным + \"|\" + Т.Реквизиты.Цена.СвязиПараметровВыбора.Количество()", "Отбор.АктивенДа|Объект.Владелец|1");
    is(&i, "Т.ТабличныеЧасти.Свойства.Комментарий + \"|\" + Т.ТабличныеЧасти.Свойства.Реквизиты.Свойство.Комментарий + \"|\" + Т.ТабличныеЧасти.Свойства.Реквизиты.Свойство.Родитель().Имя", "свои|какое|Свойства");
    // the file is silent: what the platform means by that
    is(&i, "Т.Реквизиты.Цена.МногострочныйРежим + \"|\" + Т.Реквизиты.Цена.Подсказка + \"|\" + Т.ВводитсяНаОсновании.Количество() + \"|\" + Т.ПолнотекстовыйПоиск + \"|\" + Метаданные.Документы.Заказ.Проведение", "Нет||0|Использовать|Разрешить");
    is(&i, "Метаданные.Документы.Заказ.Проведение = Метаданные.СвойстваОбъектов.Проведение.Разрешить", "Да");
    // the configuration itself
    is(&i, "Метаданные.РежимСовместимостиРасширенияКонфигурации + \"|\" + Метаданные.ОсновнойРежимЗапуска + \"|\" + Метаданные.ВариантВстроенногоЯзыка + \"|\" + (Метаданные.ВариантВстроенногоЯзыка = Метаданные.СвойстваОбъектов.ВариантВстроенногоЯзыка.Русский)", "Версия8_3_24|УправляемоеПриложение|Русский|Да");
    // what is no property is still an error
    for x in ["Т.Погода", "Т.Проведение", "Метаданные.СвойстваОбъектов.Погода", "Метаданные.СвойстваОбъектов.Проведение.Иногда", "Т.Реквизиты.Вес", "Метаданные.Погода"] { assert!(run(&i, &format!("Т = Метаданные.Справочники.Товары; Р = {x}")).is_err(), "{x}") }
}
#[test]
fn what_the_platform_gives_has_two_names() {
    let (_d, i) = base("std");
    is(&i, "Т.СтандартныеРеквизиты.Наименование.Синоним + \"|\" + Т.СтандартныеРеквизиты.Description.ПроверкаЗаполнения + \"|\" + Т.StandardAttributes.Ref.Имя + \"|\" + Т.СтандартныеРеквизиты.Код.ПроверкаЗаполнения", "Название|ВыдаватьОшибку|Ссылка|НеПроверять");
    is(&i, "Т.ТабличныеЧасти.Свойства.СтандартныеРеквизиты.НомерСтроки.Имя + ТипЗнч(Т.СтандартныеРеквизиты.Наименование.Тип)", "НомерСтрокиОписание типов");
    // tables of the platform are apart
    has(&i, "Метаданные.ПланыСчетов.Основной.СтандартныеТабличныеЧасти", "ВидыСубконто");
    has(&i, "Метаданные.ПланыСчетов.Основной.ТабличныеЧасти", "");
    has(&i, "Метаданные.ПланыВидовРасчета.Начисления.СтандартныеТабличныеЧасти", "ВедущиеВидыРасчета ВытесняющиеВидыРасчета БазовыеВидыРасчета");
    has(&i, "Метаданные.ПланыСчетов.Основной.СтандартныеТабличныеЧасти[0].СтандартныеРеквизиты", "НомерСтроки ВидСубконто Предопределенное ТолькоОбороты");
    is(&i, "Т.Характеристики.Количество()", "1");
    is(&i, "Т.Характеристики[0].ТипыХарактеристик.ПолноеИмя() + \"|\" + Т.Характеристики[0].ПолеКлюча.Имя + \"|\" + Т.Характеристики[0].ЗначениеОтбораВидов + \"|\" + Т.Characteristics[0].ЗначенияХарактеристик.ПолноеИмя() + \"|\" + Т.Характеристики[0].ПолеЗначения.ПолноеИмя() + \"|\" + Т.Характеристики[0].ПолеОбъекта.Имя",
        "Справочник.Клиенты|Ссылка|Вид 1|Справочник.Товары.ТабличнаяЧасть.Свойства|Справочник.Товары.ТабличнаяЧасть.Свойства.Реквизит.Значение|НомерСтроки");
}
#[test]
fn collections_of_the_configuration() {
    let (_d, i) = base("lists");
    has(&i, "Метаданные.Подсистемы", "Продажи");
    has(&i, "Метаданные.Подсистемы.Продажи.Подсистемы", "Розница");
    has(&i, "Метаданные.Подсистемы.Продажи.Состав", "Товары Проба");
    is(&i, "Метаданные.Подсистемы.Продажи.Подсистемы.Розница.ПолноеИмя() + \"|\" + Метаданные.Подсистемы.Продажи.Подсистемы.Розница.Комментарий + \"|\" + Метаданные.Подсистемы.Продажи.Подсистемы.Розница.Родитель().Имя + \"|\" + Метаданные.Подсистемы.Продажи.Подсистемы.Розница.ВключатьВКомандныйИнтерфейс", "Подсистема.Продажи.Подсистема.Розница|внутри|Продажи|Нет");
    is(&i, "Метаданные.Подсистемы.Продажи.Подсистемы.Розница.Состав.Содержит(Метаданные.Документы.Заказ)", "Да");
    is(&i, "Метаданные.ОбщиеМодули.Проба.Сервер + \"|\" + Метаданные.ОбщиеМодули.Проба.Глобальный + \"|\" + Метаданные.ОбщиеМодули.Проба.ПовторноеИспользованиеВозвращаемыхЗначений + \"|\" + Метаданные.ОбщиеМодули.Проба.Комментарий", "Да|Нет|НаВремяСеанса|для проверки");
    has(&i, "Метаданные.ОбщиеКоманды", "Обмен");
    is(&i, "Метаданные.ОбщиеКоманды.Обмен.ТипПараметраКоманды.СодержитТип(Тип(\"СправочникСсылка.Товары\"))", "Да");
    has(&i, "Т.Команды", "Печать");
    is(&i, "Т.Команды.Печать.ПолноеИмя() + \"|\" + Т.Команды.Печать.ИзменяетДанные + \"|\" + Т.Команды.Печать.РежимИспользованияПараметра", "Справочник.Товары.Команда.Печать|Да|Множественный");
    is(&i, "Метаданные.HTTPСервисы.Склад.КорневойURL + Метаданные.HTTPСервисы.Склад.ШаблоныURL.Остаток.Шаблон + \"|\" + Метаданные.HTTPСервисы.Склад.ШаблоныURL.Остаток.Методы.Взять.Обработчик + \"|\" + Метаданные.HTTPСервисы.Склад.ВремяЖизниСеанса", "stock/rest/{id}|ОстатокВзять|20");
    is(&i, "Метаданные.ГруппыКоманд.Печать.Категория", "КоманднаяПанельФормы");
    has(&i, "Метаданные.Задачи.Поручение.РеквизитыАдресации", "Исполнитель");
    is(&i, "Метаданные.ПодпискиНаСобытия.ПроверкаКомментария.Событие + \"|\" + Метаданные.ПодпискиНаСобытия.ПроверкаКомментария.Обработчик", "ПередЗаписью|События.ПередЗаписью");
    is(&i, "Метаданные.Стили.Количество() + Метаданные.ПакетыXDTO.Количество()", "0");
    // what an exchange plan says of its objects
    has(&i, "Метаданные.ПланыОбмена.Узлы.Состав", "Справочник:Товары Документ:Заказ");
    is(&i, "Метаданные.ПланыОбмена.Узлы.Состав.Содержит(Т) + \"|\" + Метаданные.ПланыОбмена.Узлы.Состав.Содержит(Метаданные.Документы.Оплата) + \"|\" + Метаданные.ПланыОбмена.Узлы.Состав[0].Метаданные.ПолноеИмя() + \"|\" + Метаданные.ПланыОбмена.Узлы.Состав.Найти(Метаданные.Документы.Заказ).АвтоРегистрация + \"|\" + Метаданные.ПланыОбмена.Узлы.Состав[0].АвтоРегистрация", "Да|Нет|Справочник.Товары|Запретить|Разрешить");
}
#[test]
fn objects_are_found() {
    let (_d, i) = base("find");
    for (n, want) in [("Справочник.Товары", ""), ("Catalog.Товары", "Справочник.Товары"), ("Catalog.Товары.Attribute.Цена", "Справочник.Товары.Реквизит.Цена"), ("Справочник.Товары.ТабличнаяЧасть.Свойства.Реквизит.Свойство", ""), ("Подсистема.Продажи.Подсистема.Розница", ""), ("Subsystem.Продажи.Subsystem.Розница", "Подсистема.Продажи.Подсистема.Розница"),
        ("ОбщийМодуль.Проба", ""), ("Справочник.Товары.Команда.Печать", ""), ("Catalog.Товары.StandardAttribute.Description", "Справочник.Товары.СтандартныйРеквизит.Наименование"), ("Справочник.Товары.Форма.ФормаЭлемента", "")] {
        is(&i, &format!("Метаданные.НайтиПоПолномуИмени(\"{n}\").ПолноеИмя()"), if want.is_empty() { n } else { want });
    }
    for n in ["Справочник.Нет", "Нет.Товары", "Справочник", "", "Справочник.Товары.Реквизит", "Подсистема.Продажи.Подсистема.Нет"] { is(&i, &format!("Метаданные.НайтиПоПолномуИмени(\"{n}\") = Неопределено"), "Да"); }
    for t in ["СправочникСсылка.Товары", "СправочникОбъект.Товары", "CatalogRef.Товары"] { is(&i, &format!("Метаданные.НайтиПоТипу(Тип(\"{t}\")).ПолноеИмя()"), "Справочник.Товары"); }
    is(&i, "(Метаданные.НайтиПоТипу(Тип(\"Строка\")) = Неопределено) + \"|\" + Метаданные.НайтиПоТипу(Тип(\"ДокументСсылка.Заказ\")).Имя", "Да|Заказ");
    is(&i, "Метаданные.Справочники.Содержит(Т) + \"|\" + Метаданные.Документы.Содержит(Т) + \"|\" + Метаданные.Содержит(Т) + \"|\" + Метаданные.Справочники.Индекс(Т) + \"|\" + (Т.Родитель() = Метаданные)", "Да|Нет|Да|1|Да");
    is(&i, "Т.РасширениеКонфигурации() = Неопределено", "Да");
}
#[test]
fn a_structure_takes_what_an_object_has() {
    let (_d, i) = base("fill");
    assert_eq!(run(&i, "С = Новый Структура(\"Реквизиты, СтандартныеРеквизиты, ТабличныеЧасти, СтандартныеТабличныеЧасти, РеквизитыАдресации\"); ЗаполнитьЗначенияСвойств(С, Метаданные.Справочники.Товары); Р = \"\" + С.Реквизиты.Количество() + (С.СтандартныеРеквизиты.Количество() > 3) + С.ТабличныеЧасти.Количество() + (С.СтандартныеТабличныеЧасти = Неопределено) + (С.РеквизитыАдресации = Неопределено)").unwrap(), "1Да1ДаДа");
    assert_eq!(run(&i, "С = Новый Структура(\"Имя, Комментарий, Нечто\", , , 5); ЗаполнитьЗначенияСвойств(С, Метаданные.ОбщиеМодули.Проба); Р = С.Имя + \"|\" + С.Комментарий + \"|\" + С.Нечто").unwrap(), "Проба|для проверки|5");
}
#[test]
fn a_broken_file_is_no_disaster() {
    let (d, i) = base("broken");
    std::fs::write(d.0.join("CommonCommands/Обмен.xml"), "<MetaDataObject><Common").unwrap();
    is(&i, "Метаданные.ОбщиеКоманды.Обмен.Имя", "Обмен");
    assert!(run(&i, "Р = Метаданные.ОбщиеКоманды.Обмен.Комментарий").is_err());
}
