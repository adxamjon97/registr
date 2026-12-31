//! Files of an extension joined with those of the configuration: objects, rights, predefined items, forms.
use andoza::text;
use registr::ext_xml::{merge, Call, Glue, Merged};
use registr::form::form;
use registr::interp::Interp;
use registr::meta::{load, Config, Kind, MetaObj};
use registr::objects::Obj;
use registr::value::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema">"#;
const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:xs="http://www.w3.org/2001/XMLSchema">"#;

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Folder {
    /// A copy of a configuration of the tests, to be changed.
    fn new(name: &str, of: &str) -> Self {
        fn copy(a: &Path, b: &Path) {
            fs::create_dir_all(b).unwrap();
            fs::read_dir(a).unwrap().flatten().for_each(|e| {
                let (from, to) = (e.path(), b.join(e.file_name()));
                if from.is_dir() { copy(&from, &to) } else { fs::copy(&from, &to).map(|_| ()).unwrap() }
            });
        }
        let folder = Self(std::env::temp_dir().join(format!("registr-ext-{name}-{}", std::process::id())));
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(of), &folder.0);
        folder
    }
    fn read(&self, rel: &str) -> String { fs::read_to_string(self.0.join(rel)).unwrap() }
    /// Joins a file of the copy with the text of an extension.
    fn join(&self, rel: &str, ext: &str, who: &str) -> Merged {
        let merged = merge(Path::new(rel), &self.read(rel), ext, who).unwrap();
        fs::write(self.0.join(rel), &merged.text).unwrap();
        merged
    }
    fn load(&self) -> Config { load(&self.0).unwrap() }
}

fn meta<'a>(cfg: &'a Config, kind: Kind, low: &str) -> &'a MetaObj { &cfg.objects[cfg.find(kind, low).unwrap()] }
/// An adopted object: what stands in its properties and in `ChildObjects`.
fn adopted(tag: &str, name: &str, props: &str, kids: &str) -> String {
    format!(r#"{HEAD}<{tag} uuid="00000000-0000-0000-0000-000000000001"><InternalInfo/><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>{name}</Name><Comment/><ExtendedConfigurationObject>00000000-0000-0000-0000-000000000002</ExtendedConfigurationObject>{props}</Properties><ChildObjects>{kids}</ChildObjects></{tag}></MetaDataObject>"#)
}
fn part(tag: &str, name: &str, own: bool, props: &str, kids: &str) -> String {
    let belonging = if own { "" } else { "<ObjectBelonging>Adopted</ObjectBelonging>" };
    let kids = if kids.is_empty() { String::new() } else { format!("<ChildObjects>{kids}</ChildObjects>") };
    format!(r#"<{tag} uuid="00000000-0000-0000-0000-00000000000a"><Properties>{belonging}<Name>{name}</Name>{props}</Properties>{kids}</{tag}>"#)
}
fn types(inner: &str) -> String { format!("<Type>{inner}</Type>") }
fn joined(rel: &str, base: &str, ext: &str) -> Merged { merge(Path::new(rel), base, ext, "Р").unwrap() }

// ---- objects

const SALE: &str = "Documents/Продажа.xml";

#[test]
fn an_adopted_object_that_says_nothing_changes_nothing() {
    let d = Folder::new("still", "cfg");
    let was = d.read(SALE);
    let merged = d.join(SALE, &adopted("Document", "Продажа", "<RegisterRecords/>", ""), "Р");

    assert_eq!(merged.text, was);
    assert!(merged.notes.is_empty());
}

#[test]
fn own_and_adopted_parts_of_an_object() {
    let d = Folder::new("parts", "cfg");
    let was = d.read(SALE);
    let ext = adopted("Document", "Продажа", "<NumberLength>9</NumberLength><RegisterRecords><xr:Item>AccumulationRegister.Остатки</xr:Item><xr:Item>AccumulationRegister.Р_Долги</xr:Item></RegisterRecords>", &[
        part("Attribute", "Р_Кассир", true, &types("<v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>50</v8:Length></v8:StringQualifiers>"), ""),
        part("Attribute", "Склад", false, &types("<v8:Type>cfg:CatalogRef.Склады</v8:Type><v8:Type>cfg:CatalogRef.Товары</v8:Type>"), ""),
        part("Attribute", "Пропавший", false, "", ""),
        part("TabularSection", "Товары", false, "", &(part("Attribute", "Р_Скидка", true, &types("<v8:Type>xs:decimal</v8:Type>"), "") + &part("Attribute", "Цена", false, "", ""))),
        part("TabularSection", "Р_Оплаты", true, "", &part("Attribute", "Сумма", true, &types("<v8:Type>xs:decimal</v8:Type>"), "")),
    ].concat());
    let merged = d.join(SALE, &ext, "Р");

    assert_eq!(merged.notes, ["Р: Реквизит Пропавший: в конфигурации нет, пропущено"]);
    assert!(merged.text.contains("<NumberLength>9</NumberLength>") && merged.text.contains("AccumulationRegister.Р_Долги"));
    assert_eq!(merged.text.matches("AccumulationRegister.Остатки").count(), 1);
    // the number of the object is that of the configuration
    assert!(merged.text.contains("74413f62-a876-52a7-9040-4843f908aa61") && !merged.text.contains("00000000-0000-0000-0000-000000000001"));
    // every line of the configuration that had nothing to add is there
    assert!(was.lines().filter(|l| l.contains("</Document>") || l.contains("b9706035")).all(|l| merged.text.contains(l.split("<Attribute").next().unwrap())));

    let cfg = d.load();
    let sale = meta(&cfg, Kind::Document, "продажа");
    let names = |f: &[registr::meta::Field]| f.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
    assert!(names(&sale.fields).ends_with(&["Склад".into(), "Р_Кассир".into()]), "{:?}", names(&sale.fields));
    assert_eq!(sale.fields.iter().find(|f| f.name == "Склад").unwrap().ty.refs.len(), 2);
    assert_eq!(sale.tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Товары", "Р_Оплаты"]);
    assert!(names(&sale.tabs[0].fields).contains(&"Р_Скидка".to_string()));
}

#[test]
fn two_extensions_one_after_another() {
    let d = Folder::new("two", "cfg");
    let own = |name: &str| adopted("Enum", "ГруппыТоваров", "", &part("EnumValue", name, true, "", ""));
    d.join("Enums/ГруппыТоваров.xml", &own("А_Платина"), "А");
    let merged = d.join("Enums/ГруппыТоваров.xml", &own("Б_Палладий"), "Б");
    // the same extension once more
    let again = d.join("Enums/ГруппыТоваров.xml", &own("Б_Палладий"), "Б");

    assert!(merged.notes.is_empty());
    assert_eq!(again.notes, ["Б: Значение Б_Палладий: уже есть в конфигурации, оставлен исходный"]);
    assert_eq!(again.text, merged.text);
    let cfg = d.load();
    let values: Vec<_> = meta(&cfg, Kind::Enum, "группытоваров").values.iter().map(|v| v.0.clone()).collect();
    assert_eq!(values, ["Золото", "Серебро", "А_Платина", "Б_Палладий"]);
}

#[test]
fn a_property_that_is_only_checked_stays() {
    let base = format!("{HEAD}<Catalog><Properties><Name>Т</Name></Properties><ChildObjects><Attribute><Properties><Name>Код2</Name><Type><v8:Type>xs:string</v8:Type></Type><ToolTip>а</ToolTip></Properties></Attribute></ChildObjects></Catalog></MetaDataObject>");
    let kid = r#"<Attribute><InternalInfo><xr:PropertyState><xr:Property>Type</xr:Property><xr:State>Checked</xr:State></xr:PropertyState><xr:PropertyState><xr:Property>ToolTip</xr:Property><xr:State>Extended</xr:State></xr:PropertyState></InternalInfo><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Код2</Name><Type><v8:Type>xs:boolean</v8:Type></Type><ToolTip>б</ToolTip></Properties></Attribute>"#;
    let merged = joined("Catalogs/Т.xml", &base, &adopted("Catalog", "Т", "", kid));

    assert_eq!(merged.notes, ["Р: Реквизит Код2: тип отличается, оставлен исходный"]);
    assert_eq!(merged.text, base.replace("<ToolTip>а<", "<ToolTip>б<"));
}

#[test]
fn a_defined_type_becomes_wider() {
    let base = format!("{HEAD}\r\n\t<DefinedType>\r\n\t\t<Properties>\r\n\t\t\t<Name>Т</Name>\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type>xs:string</v8:Type>\r\n\t\t\t\t<v8:TypeSet>cfg:DefinedType.Д</v8:TypeSet>\r\n\t\t\t\t<v8:StringQualifiers>\r\n\t\t\t\t\t<v8:Length>10</v8:Length>\r\n\t\t\t\t</v8:StringQualifiers>\r\n\t\t\t</Type>\r\n\t\t</Properties>\r\n\t</DefinedType>\r\n</MetaDataObject>");
    // the same space of names under another prefix is the same type
    let ext = adopted("DefinedType", "Т", r#"<Type><v8:Type>xs:string</v8:Type><v8:TypeSet xmlns:d4p1="http://v8.1c.ru/8.1/data/enterprise/current-config">d4p1:DefinedType.Д</v8:TypeSet><v8:Type xmlns:d4p1="http://v8.1c.ru/8.1/data/enterprise/current-config">d4p1:CatalogRef.Р_Новый</v8:Type><v8:StringQualifiers><v8:Length>20</v8:Length></v8:StringQualifiers></Type>"#, "");
    let merged = joined("DefinedTypes/Т.xml", &format!("\u{feff}{base}"), &ext);

    let expected = base
        .replace("Д</v8:TypeSet>", "Д</v8:TypeSet>\r\n\t\t\t\t<v8:Type xmlns:d4p1=\"http://v8.1c.ru/8.1/data/enterprise/current-config\">d4p1:CatalogRef.Р_Новый</v8:Type>")
        .replace("<v8:StringQualifiers>\r\n\t\t\t\t\t<v8:Length>10</v8:Length>\r\n\t\t\t\t</v8:StringQualifiers>", "<v8:StringQualifiers><v8:Length>20</v8:Length></v8:StringQualifiers>");
    assert_eq!(merged.text, format!("\u{feff}{expected}"));
}

#[test]
fn prefixes_come_along_when_the_configuration_has_no_such_ones() {
    let base = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:cfg="urn:other"><Catalog><Properties><Name>Т</Name></Properties><ChildObjects/></Catalog></MetaDataObject>"#;
    let ext = adopted("Catalog", "Т", "", &part("Attribute", "Р_Склад", true, &types("<v8:Type>cfg:CatalogRef.Склады</v8:Type>"), ""));
    let merged = joined("Catalogs/Т.xml", base, &ext);

    let doc = roxmltree::Document::parse(&merged.text).unwrap();
    let ty = doc.descendants().filter(|n| n.tag_name().name() == "Type").last().unwrap();
    assert_eq!(ty.tag_name().namespace(), Some("http://v8.1c.ru/8.1/data/core"));
    assert_eq!(ty.lookup_namespace_uri(Some("cfg")), Some("http://v8.1c.ru/8.1/data/enterprise/current-config"));
}

#[test]
fn the_configuration_gets_new_objects() {
    let base = format!("{HEAD}\n<Configuration>\n<Properties><Name>Склад</Name><Version>1</Version></Properties>\n<ChildObjects>\n<Role>Полные</Role>\n<Catalog>Товары</Catalog>\n<Document>Продажа</Document>\n</ChildObjects>\n</Configuration></MetaDataObject>");
    let ext = adopted("Configuration", "Расширение", "<Version>7</Version>", "<Role>Р_Роль</Role><Constant>Р_Курс</Constant><Catalog>Товары</Catalog><Catalog>Р_Кассы</Catalog>");
    let merged = joined("Configuration.xml", &base, &ext);

    assert!(merged.notes.is_empty());
    assert_eq!(merged.text, base.replace("Полные</Role>", "Полные</Role>\n<Role>Р_Роль</Role>\n<Constant>Р_Курс</Constant>").replace("Товары</Catalog>", "Товары</Catalog>\n<Catalog>Р_Кассы</Catalog>"));
}

#[test]
fn a_subsystem_and_a_subscription_get_longer() {
    let base = format!("{HEAD}<Subsystem><Properties><Name>П</Name><Content><xr:Item>Catalog.А</xr:Item></Content></Properties><ChildObjects/></Subsystem></MetaDataObject>");
    let merged = joined("Subsystems/П.xml", &base, &adopted("Subsystem", "П", "<Content><xr:Item>Catalog.А</xr:Item><xr:Item>Catalog.Р_Б</xr:Item></Content>", "<Subsystem>Р_В</Subsystem>"));
    let doc = roxmltree::Document::parse(&merged.text).unwrap();
    let texts: Vec<_> = doc.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).map(str::trim).filter(|t| !t.is_empty()).collect();
    assert_eq!(texts, ["П", "Catalog.А", "Catalog.Р_Б", "Р_В"]);

    let base = format!("{HEAD}<EventSubscription><Properties><Name>С</Name><Source/><Event>BeforeWrite</Event></Properties></EventSubscription></MetaDataObject>");
    let ext = adopted("EventSubscription", "С", "<Source><v8:Type>cfg:CatalogObject.А</v8:Type></Source>", "").replace("<ChildObjects></ChildObjects>", "");
    let merged = joined("EventSubscriptions/С.xml", &base, &ext);
    assert!(merged.text.contains("<v8:Type>cfg:CatalogObject.А</v8:Type>\n</Source><Event>"), "{}", merged.text);
}

// ---- other files

#[test]
fn rights_are_united() {
    let role = |inner: &str| format!(r#"<Rights xmlns="http://v8.1c.ru/8.2/roles"><setForNewObjects>false</setForNewObjects>{inner}</Rights>"#);
    let object = |name: &str, rights: &[(&str, bool)]| {
        let rights: String = rights.iter().map(|(n, v)| format!("<right><name>{n}</name><value>{v}</value></right>")).collect();
        format!("<object><name>{name}</name>{rights}</object>")
    };
    let template = |name: &str, text: &str| format!("<restrictionTemplate><name>{name}</name><condition>{text}</condition></restrictionTemplate>");
    let base = role(&(object("Catalog.А", &[("Read", true), ("Delete", true)]) + &template("Т", "1")));
    let ext = role(&(object("Catalog.А", &[("Delete", false), ("Insert", true)]) + &object("Catalog.Б", &[("Read", true)]) + &template("Р_Т", "2"))).replace("NewObjects>false", "NewObjects>true");
    let merged = joined("Roles/Р/Ext/Rights.xml", &base, &ext);

    let expected = role(&(object("Catalog.А", &[("Read", true), ("Delete", false), ("Insert", true)]) + &object("Catalog.Б", &[("Read", true)]) + &template("Т", "1") + &template("Р_Т", "2")));
    assert_eq!(merged.text.replace(['\n', '\t'], ""), expected);
}

#[test]
fn predefined_items_and_the_content_of_an_exchange_plan() {
    let data = |inner: &str| format!(r#"<PredefinedData xmlns="http://v8.1c.ru/8.3/xcf/predef">{inner}</PredefinedData>"#);
    let base = data("<Item id=\"1\"><Name>Папка</Name><IsFolder>true</IsFolder></Item><Item id=\"2\"><Name>Б</Name></Item>");
    let ext = data("<Item id=\"9\"><Name>Папка</Name><ChildItems><Item id=\"3\"><Name>Р_Внутри</Name></Item></ChildItems></Item><Item id=\"4\"><Name>Р_Рядом</Name></Item>");
    let once = joined("Catalogs/Т/Ext/Predefined.xml", &base, &ext);
    let twice = joined("Catalogs/Т/Ext/Predefined.xml", &once.text, &ext);
    assert_eq!(once.text.replace('\n', "").replace('\t', ""), data("<Item id=\"1\"><Name>Папка</Name><IsFolder>true</IsFolder><ChildItems><Item id=\"3\"><Name>Р_Внутри</Name></Item></ChildItems></Item><Item id=\"2\"><Name>Б</Name></Item><Item id=\"4\"><Name>Р_Рядом</Name></Item>"));
    assert_eq!(twice.text, once.text);

    let content = |names: &[&str]| format!(r#"<ExchangePlanContent xmlns="http://v8.1c.ru/8.3/xcf/extrnprops">{}</ExchangePlanContent>"#, names.iter().map(|n| format!("<Item><Metadata>{n}</Metadata><AutoRecord>Deny</AutoRecord></Item>")).collect::<String>());
    let merged = joined("ExchangePlans/О/Ext/Content.xml", &content(&["Catalog.А"]), &content(&["Catalog.А", "Catalog.Б"]));
    assert_eq!(merged.text.replace('\n', ""), content(&["Catalog.А", "Catalog.Б"]));
}

#[test]
fn a_command_interface_is_said_anew_and_a_template_is_replaced() {
    let face = |inner: &str| format!(r#"<CommandInterface xmlns="http://v8.1c.ru/8.3/xcf/extrnprops">{inner}</CommandInterface>"#);
    let base = face("<CommandsVisibility><Command name=\"А\"><V>true</V></Command><Command name=\"Б\"><V>true</V></Command></CommandsVisibility>");
    let ext = face("<CommandsVisibility><Command name=\"Б\"><V>false</V></Command><Command name=\"В\"><V>true</V></Command></CommandsVisibility><GroupsOrder><Group>Г</Group></GroupsOrder>");
    let merged = joined("Subsystems/П/Ext/CommandInterface.xml", &base, &ext);
    assert_eq!(merged.text.replace('\n', ""), face("<CommandsVisibility><Command name=\"А\"><V>true</V></Command><Command name=\"Б\"><V>false</V></Command><Command name=\"В\"><V>true</V></Command></CommandsVisibility><GroupsOrder><Group>Г</Group></GroupsOrder>"));

    let merged = joined("CommonTemplates/М/Ext/Template.xml", "<document><a/></document>", "<document><b/></document>");
    assert_eq!((merged.text.as_str(), merged.notes.len()), ("<document><b/></document>", 0));
}

// ---- forms

const ORDER: &str = "Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml";
fn inner(form: &str) -> &str { &form[form.find("<Events>").unwrap()..form.rfind("</Form>").unwrap()] }
/// An extended form: what the developer has made of the adopted one.
fn extended(old: &str, new: &str) -> String { new.replace("</Form>", &format!("<BaseForm version=\"2.18\">{}</BaseForm></Form>", inner(old))) }

#[test]
fn an_extension_that_changed_nothing_leaves_the_form_as_it_is() {
    let d = Folder::new("same", "forms");
    let was = d.read(ORDER);
    // things that were not adopted are not resolved in the extension; the form has other numbers now
    let seen = was.replace("Form.Command.Скидка", "0").replace("<DataPath>Объект.Клиент</DataPath>", "").replace("id=\"3\"", "id=\"300\"");
    let merged = d.join(ORDER, &extended(&seen, &seen), "Р");

    assert_eq!(merged.text, was);
    assert!(merged.notes.is_empty() && merged.glue.is_empty());
}

#[test]
fn an_extended_form_opens_and_its_handlers_run() {
    let d = Folder::new("opens", "forms");
    let old = d.read(ORDER);
    let was = old.replace("<Action>Скидка</Action>", "");
    let new = was
        // a group with an own field and a field of the configuration
        .replace("<InputField name=\"Комментарий\" id=\"18\"><DataPath>Объект.Комментарий</DataPath><MultiLine>true</MultiLine></InputField>", "<UsualGroup name=\"Р_Группа\" id=\"1000000\"><ChildItems><InputField name=\"Р_Поле\" id=\"1000001\"><DataPath>Р_Сказано</DataPath></InputField><InputField name=\"Комментарий\" id=\"18\"><DataPath>Объект.Комментарий</DataPath></InputField></ChildItems></UsualGroup>")
        // an own button after `Дата`, a property that is set
        .replace("Объект.Date</DataPath></InputField>", "Объект.Date</DataPath><ReadOnly>true</ReadOnly></InputField><Button name=\"Р_Кнопка\" id=\"1000002\"><CommandName>Form.Command.Р_Команда</CommandName><Events><Event name=\"Click\" callType=\"After\">Р_Нажатие</Event></Events></Button>")
        .replace("<Event name=\"OnOpen\">ПриОткрытии</Event>", "<Event name=\"OnOpen\" callType=\"Before\">Р_До</Event><Event name=\"OnOpen\" callType=\"After\">Р_После</Event><Event name=\"OnClose\" callType=\"After\">Р_ПриЗакрытии</Event>")
        .replace("Скидка 10%</v8:content></v8:item></Title>", "Скидка 10%</v8:content></v8:item></Title><Action callType=\"Override\">Р_Скидка</Action>")
        .replace("</Attributes>", "<Attribute name=\"Р_Сказано\" id=\"1000000\"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes>")
        .replace("</Commands>", "<Command name=\"Р_Команда\" id=\"1000000\"><Action callType=\"After\">Р_Команда</Action></Command></Commands>");
    let merged = d.join(ORDER, &extended(&was, &new), "Расш 1");

    assert!(merged.notes.is_empty() && !merged.text.contains("callType"), "{:?}", merged.notes);
    let glue = |name: &str, base: &str, ext: &str, call| Glue { name: name.into(), base: base.into(), ext: ext.into(), call };
    assert_eq!(merged.glue, [glue("ПриОткрытии_Расш_1", "ПриОткрытии", "Р_До", Call::Before), glue("ПриОткрытии_Расш_1_Расш_1", "ПриОткрытии_Расш_1", "Р_После", Call::After)]);

    // the other half of the work, the module, is done by hand here
    let module = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl");
    let own = ["До", "После"].map(|n| format!("&НаКлиенте\nПроцедура Р_{n}(Отказ)\n Р_Сказано = Р_Сказано + \"{n}\";\nКонецПроцедуры\n")).concat()
        + text!(
            r#"
            |&НаКлиенте
            |Процедура ПриОткрытии_Расш_1(Отказ)
            | Р_До(Отказ); ПриОткрытии(Отказ);
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура ПриОткрытии_Расш_1_Расш_1(Отказ)
            | ПриОткрытии_Расш_1(Отказ); Р_После(Отказ);
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура Р_Команда(Команда)
            | Р_Сказано = "!";
            |КонецПроцедуры
            |&НаКлиенте
            |Процедура Р_Скидка(Команда)
            |КонецПроцедуры
            |
            "#
        );
    fs::write(&module, fs::read_to_string(&module).unwrap() + "\n" + &own).unwrap();
    let i = Interp::open(&d.0, ":memory:").unwrap();
    let o: Rc<Obj> = i.create_form("Документ.Заказ.ФормаОбъекта", &Value::Undefined).unwrap().unwrap();
    assert!(i.show_form(&o).unwrap());
    let said = i.get(&Value::Obj(o.clone()), "р_сказано").unwrap();
    assert_eq!(i.text(&said).unwrap(), "ДоПосле");

    let f = form(&o);
    let items = f.items.borrow();
    let at = |name: &str| items.iter().find(|x| x.name == name).unwrap();
    let kids = |name: &str| at(name).kids.iter().map(|k| items[*k].name.clone()).collect::<Vec<_>>();
    assert_eq!(kids("Шапка"), ["Номер", "Дата", "Р_Кнопка", "Клиент"]);
    assert_eq!(kids("СтраницаДополнительно"), ["Р_Группа"]);
    assert_eq!(kids("Р_Группа"), ["Р_Поле", "Комментарий"]);
    // `MultiLine` was taken away by the extension
    assert!(at("Дата").read_only && !at("Комментарий").multiline && at("Комментарий").path == "объект.комментарий");
    assert_eq!(items[0].event("onopen"), Some("приоткрытии_расш_1_расш_1"));
    assert_eq!(items[0].event("onclose"), Some("р_призакрытии"));
    assert_eq!(at("Р_Кнопка").event("click"), Some("р_нажатие"));
    let commands: Vec<_> = f.commands.borrow().iter().map(|c| (c.name.clone(), c.action.clone())).collect();
    assert_eq!(commands, [("Скидка".into(), "р_скидка".into()), ("Р_Команда".to_string(), "р_команда".to_string())]);
    assert!(f.attrs.borrow().iter().any(|a| a.name == "Р_Сказано"));
}

fn small(items: &str, rest: &str) -> String { format!("{FORM}\n<Events></Events>\n<ChildItems>\n{items}\n</ChildItems>\n{rest}</Form>") }
fn field(name: &str) -> String { format!("<InputField name=\"{name}\" id=\"1\"/>") }
fn group(name: &str, kids: &[&str]) -> String { format!("<UsualGroup name=\"{name}\" id=\"2\"><ChildItems>{}</ChildItems></UsualGroup>", kids.concat()) }
/// Names of the elements as they stand: `Г(А Б) В`.
fn outline(text: &str) -> String {
    fn go(n: roxmltree::Node) -> String {
        let kids = n.children().filter(|c| c.tag_name().name() == "ChildItems").flat_map(|c| c.children()).filter(|c| c.is_element());
        let names: Vec<String> = kids
            .map(|c| (c.attribute("name").unwrap(), go(c)))
            .map(|(name, inside)| if inside.is_empty() { name.into() } else { format!("{name}({inside})") })
            .collect();
        names.join(" ")
    }
    go(roxmltree::Document::parse(text).unwrap().root_element())
}

#[test]
fn a_form_that_has_changed_since_it_was_adopted() {
    let [a, b, c, n, x] = ["А", "Б", "В", "Р_Н", "Новый"].map(field);
    let old = small(&[a.clone(), group("Г", &[&b, &c])].concat(), "");
    let mine = small(&[a.clone(), group("Г", &[&b, &n, &c]), field("Р_К")].concat(), "");
    // since then `Б` has gone, `В` has moved out, `Новый` came
    let now = small(&[c.clone(), group("Г", &[&x]), a.clone()].concat(), "");
    let merged = joined("Ext/Form.xml", &now, &extended(&old, &mine));

    assert_eq!(outline(&merged.text), "В Г(Р_Н Новый) Р_К А");
    assert!(merged.notes.is_empty(), "{:?}", merged.notes);
}

#[test]
fn elements_of_the_configuration_move() {
    let [a, b, c, d] = ["А", "Б", "В", "Д"].map(field);
    let old = small(&[a.clone(), b.clone(), c.clone(), group("Г", &[&d])].concat(), "");
    let mine = small(&[c.clone(), a.clone(), group("Г", &[&d, &b])].concat(), "");
    let merged = joined("Ext/Form.xml", &old, &extended(&old, &mine));
    assert_eq!(outline(&merged.text), "В А Г(Д Б)");

    // the group now stands inside the one that has to go into it
    let old = small(&[group("Г", &[&a]), group("Ж", &[&b])].concat(), "");
    let mine = small(&group("Г", &[&a, &group("Ж", &[&b])]), "");
    let now = small(&group("Ж", &[&b, &group("Г", &[&a])]), "");
    let merged = joined("Ext/Form.xml", &now, &extended(&old, &mine));
    assert_eq!(outline(&merged.text), outline(&now));
    assert_eq!(merged.notes, ["Р: Элемент Ж: не перенесён, новое место теперь внутри него"]);
}

#[test]
fn a_lost_group_gives_its_new_elements_to_the_one_above() {
    let [a, b, n] = ["А", "Б", "Р_Н"].map(field);
    let old = small(&group("Верх", &[&a, &group("Г", &[&b])]), "");
    let mine = small(&group("Верх", &[&a, &group("Г", &[&b, &n])]), "");
    let merged = joined("Ext/Form.xml", &small(&group("Верх", &[&a]), ""), &extended(&old, &mine));

    assert_eq!(outline(&merged.text), "Верх(А Р_Н)");
    assert_eq!(merged.notes, ["Р: Элемент Г: в форме его больше нет, пропущен"]);
}

#[test]
fn a_closed_bar_opens_for_a_button() {
    let table = |bar: &str| format!("<Table name=\"Т\" id=\"1\"><AutoCommandBar name=\"ТПанель\" id=\"2\"{bar}</Table>");
    let old = small(&table("/>"), "");
    let mine = small(&table("><ChildItems><Button name=\"Р_К\" id=\"3\"/></ChildItems></AutoCommandBar>"), "");
    let merged = joined("Ext/Form.xml", &old, &extended(&old, &mine));

    let doc = roxmltree::Document::parse(&merged.text).unwrap();
    let button = doc.descendants().find(|n| n.attribute("name") == Some("Р_К")).unwrap();
    assert_eq!(button.parent().unwrap().parent().unwrap().attribute("name"), Some("ТПанель"));
}

#[test]
fn without_the_adopted_form_only_new_things_are_added() {
    let [a, n] = ["А", "Р_Н"].map(field);
    let now = small(&a, "").replace("<Events></Events>", "<Events><Event name=\"OnOpen\">Открыть</Event></Events>");
    let mine = small(&[a.replace("/>", "><ReadOnly>true</ReadOnly></InputField>"), n].concat(), "<Commands><Command name=\"Р_К\"/></Commands>").replace("<Events></Events>", "<Events><Event name=\"OnOpen\" callType=\"Override\">Р_Открыть</Event><Event name=\"OnOpen\" callType=\"Before\">Р_До</Event></Events>");
    let merged = joined("Ext/Form.xml", &now, &mine);

    assert_eq!(outline(&merged.text), "А Р_Н");
    assert!(!merged.text.contains("ReadOnly") && merged.text.contains("<Command name=\"Р_К\"/>"));
    assert!(merged.text.contains("<Event name=\"OnOpen\">Р_Открыть_Р</Event>"));
    assert_eq!(merged.glue, [Glue { name: "Р_Открыть_Р".into(), base: "Р_Открыть".into(), ext: "Р_До".into(), call: Call::Before }]);
}

#[test]
fn two_extensions_wrap_one_handler() {
    let now = small(&field("А"), "").replace("<Events></Events>", "<Events><Event name=\"OnOpen\">Открыть</Event></Events>");
    let mine = |own: &str| extended(&now, &small(&(field("А") + &field(own)), "").replace("<Events></Events>", &format!("<Events><Event name=\"OnOpen\" callType=\"After\">{own}_После</Event></Events>")));
    let one = merge(Path::new("Ext/Form.xml"), &now, &mine("Р1"), "Р1").unwrap();
    let two = merge(Path::new("Ext/Form.xml"), &one.text, &mine("Р2"), "Р2").unwrap();

    assert_eq!(outline(&two.text), "А Р2 Р1");
    assert!(two.text.contains("<Event name=\"OnOpen\">Открыть_Р1_Р2</Event>"));
    assert_eq!(two.glue, [Glue { name: "Открыть_Р1_Р2".into(), base: "Открыть_Р1".into(), ext: "Р2_После".into(), call: Call::After }]);
}

#[test]
fn columns_parameters_the_query_of_a_list_and_colours() {
    let look = |n: u8| format!("<dcsset:item><dcsset:use>{n}</dcsset:use></dcsset:item>");
    let rest = |columns: &str, looks: &str, query: &str, table: &str| {
        format!("<Attributes><Attribute name=\"Т\" id=\"1\"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns>{columns}</Columns></Attribute><Attribute name=\"С\" id=\"2\"><Settings><QueryText>{query}</QueryText><MainTable>{table}</MainTable></Settings></Attribute><ConditionalAppearance>{looks}</ConditionalAppearance></Attributes>")
    };
    let column = |n: &str| format!("<Column name=\"{n}\" id=\"1\"/>");
    let more = |c: &str| format!("<AdditionalColumns table=\"Объект.Т\">{c}</AdditionalColumns>");
    let old = small("", &rest(&(column("А") + &more(&column("Б"))), &look(1), "1", ""));
    let mine = small("", &(rest(&(column("А") + &column("Р_А") + &more(&(column("Б") + &column("Р_Б")))), &(look(1) + &look(2)), "2", "") + "<Parameters><Parameter name=\"Р_П\"/></Parameters>"));
    let now = small("", &rest(&(column("А") + &column("Е") + &more(&column("Б"))), &(look(1) + &look(3)), "1", "Catalog.С"));
    let merged = joined("Ext/Form.xml", &now, &extended(&old, &mine));

    let expected = small("", &(rest(&(column("А") + &column("Р_А") + &column("Е") + &more(&(column("Б") + &column("Р_Б")))), &(look(1) + &look(3) + &look(2)), "2", "Catalog.С") + "<Parameters><Parameter name=\"Р_П\"/></Parameters>"));
    let flat = |t: &str| t.replace(['\n', '\t'], "");
    assert_eq!(flat(&merged.text), flat(&expected));
    assert!(merged.notes.is_empty());
}

#[test]
fn a_broken_file_names_itself_and_the_extension() {
    let error = merge(Path::new("Catalogs/Т.xml"), "<a/>", "<a>", "Р").unwrap_err();
    assert!(error.starts_with("Р: Catalogs/Т.xml:"), "{error}");
}
