//! Commands for the example with orders: common ones and those of documents and clients, two sections, a role of a seller, functional options.
use std::path::Path;

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?><MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema">"#;
fn put(f: &Path, t: &str) { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, t).unwrap() }
fn command(n: u32, tag: &str, name: &str, title: &str, group: &str, of: &str, many: bool) -> String {
    let ty = if of.is_empty() { "<CommandParameterType/>".into() } else { format!("<CommandParameterType><v8:Type>cfg:{of}</v8:Type></CommandParameterType>") };
    format!(r#"<{tag} uuid="e0000000-0000-4000-8000-0000000000{n:02}"><Properties><Name>{name}</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>{title}</v8:content></v8:item></Synonym><Group>{group}</Group>{ty}<ParameterUseMode>{}</ParameterUseMode></Properties></{tag}>"#, if many { "Multiple" } else { "Single" })
}
fn module(says: &str) -> String { format!("&НаКлиенте\nПроцедура ОбработкаКоманды(ПараметрКоманды, ПараметрыВыполненияКоманды)\n\tСообщить({says});\nКонецПроцедуры\n") }
pub fn add(d: &Path) {
    let common = |n: u32, name: &str, title: &str, group: &str, of: &str, many: bool, says: &str| {
        put(&d.join(format!("CommonCommands/{name}.xml")), &format!("{HEAD}{}</MetaDataObject>", command(n, "CommonCommand", name, title, group, of, many)));
        put(&d.join(format!("CommonCommands/{name}/Ext/CommandModule.bsl")), &module(says));
    };
    common(1, "Обмен", "Обменяться данными", "ActionsPanelTools", "", false, "\"Обмен: \" + ТипЗнч(ПараметрКоманды) + \" \" + ТипЗнч(ПараметрыВыполненияКоманды.Источник)");
    common(2, "Сводка", "Сводка дня", "ActionsPanelReports", "", false, "\"Сводка\"");
    common(3, "Скрытая", "Скрытая", "ActionsPanelTools", "", false, "1");
    common(4, "Лишняя", "Лишняя", "ActionsPanelTools", "", false, "1");
    common(5, "Ярлыки", "Напечатать ярлыки", "FormCommandBarImportant", "DocumentRef.Заказ", true, "\"Ярлыки: \" + ПараметрКоманды.Количество() + \" \" + ТипЗнч(ПараметрКоманды[0]) + \" \" + ТипЗнч(ПараметрыВыполненияКоманды.Источник)");
    common(6, "Сверка", "Сверка", "CommandGroup.Разное", "", false, "1");
    let own = |file: &str, n: u32, name: &str, title: &str, group: &str, of: &str, says: &str| {
        let f = d.join(format!("{file}.xml"));
        let t = std::fs::read_to_string(&f).unwrap();
        let (a, b) = t.rsplit_once("</ChildObjects>").unwrap();
        std::fs::write(&f, format!("{a}{}</ChildObjects>{b}", command(n, "Command", name, title, group, of, false))).unwrap();
        put(&d.join(format!("{file}/Commands/{name}/Ext/CommandModule.bsl")), &module(says));
    };
    own("Documents/Заказ", 11, "Очередь", "Очередь заказов", "NavigationPanelOrdinary", "", "\"Очередь\"");
    own("Documents/Заказ", 12, "Повтор", "Повторить заказ", "FormNavigationPanelGoTo", "DocumentRef.Заказ", "\"Повтор: \" + ТипЗнч(ПараметрКоманды)");
    own("Catalogs/Клиенты", 13, "Письмо", "Написать письмо", "FormCommandBarImportant", "CatalogRef.Клиенты", "\"Письмо\"");
    put(&d.join("CommandGroups/Разное.xml"), &format!(r#"{HEAD}<CommandGroup uuid="e0000000-0000-4000-8000-000000000021"><Properties><Name>Разное</Name><Category>ActionsPanel</Category></Properties></CommandGroup></MetaDataObject>"#));
    for (n, name) in [(31, "Письма"), (32, "Прочее")] {
        put(&d.join(format!("Constants/{name}.xml")), &format!(r#"{HEAD}<Constant uuid="e0000000-0000-4000-8000-0000000000{n}"><Properties><Name>{name}</Name><Type><v8:Type>xs:boolean</v8:Type></Type></Properties></Constant></MetaDataObject>"#));
        let of = if n == 31 { "Catalog.Клиенты.Command.Письмо" } else { "CommonCommand.Лишняя" };
        put(&d.join(format!("FunctionalOptions/{name}.xml")), &format!(r#"{HEAD}<FunctionalOption uuid="e0000000-0000-4000-8000-0000000000{}"><Properties><Name>{name}</Name><Location>Constant.{name}</Location><Content><xr:Object>{of}</xr:Object></Content></Properties></FunctionalOption></MetaDataObject>"#, n + 10));
    }
    let section = |name: &str, all: &[&str]| put(&d.join(format!("Subsystems/{name}.xml")), &format!(r#"{HEAD}<Subsystem uuid="e0000000-0000-4000-8000-0000000000{}"><Properties><Name>{name}</Name><Content>{}</Content></Properties><ChildObjects/></Subsystem></MetaDataObject>"#, 50 + all.len(), all.iter().map(|x| format!("<xr:Item>{x}</xr:Item>")).collect::<String>()));
    section("Торговля", &["Document.Заказ", "Report.Продажи", "CommonCommand.Скрытая", "CommonCommand.Сверка", "CommonCommand.Обмен", "CommonCommand.Лишняя", "CommonCommand.Сводка", "CommonCommand.Ярлыки"]);
    section("Обмены", &["CommonCommand.Обмен"]);
    put(&d.join("Subsystems/Торговля/Ext/CommandInterface.xml"), r#"<CommandInterface xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable"><CommandsVisibility><Command name="CommonCommand.Скрытая"><Visibility><xr:Common>false</xr:Common></Visibility></Command></CommandsVisibility></CommandInterface>"#);
    put(&d.join("Configuration.xml"), &format!(r#"{HEAD}<Configuration uuid="e0000000-0000-4000-8000-000000000060"><Properties><Name>Заказы</Name></Properties><ChildObjects><Subsystem>Торговля</Subsystem><Subsystem>Обмены</Subsystem></ChildObjects></Configuration></MetaDataObject>"#));
    let role = |name: &str, all: bool, rights: &str| {
        put(&d.join(format!("Roles/{name}.xml")), &format!(r#"{HEAD}<Role uuid="e0000000-0000-4000-8000-00000000007{}"><Properties><Name>{name}</Name></Properties></Role></MetaDataObject>"#, all as u8));
        put(&d.join(format!("Roles/{name}/Ext/Rights.xml")), &format!(r#"<Rights xmlns="http://v8.1c.ru/8.2/roles"><setForNewObjects>{all}</setForNewObjects><setForAttributesByDefault>true</setForAttributesByDefault><independentRightsOfChildObjects>false</independentRightsOfChildObjects>{rights}</Rights>"#));
    };
    let view = |n: &str| format!("<object><name>{n}</name><right><name>Read</name><value>true</value></right><right><name>View</name><value>true</value></right></object>");
    role("Хозяин", true, "");
    role("Продавец", false, &["Subsystem.Торговля", "Document.Заказ", "CommonCommand.Обмен"].map(view).concat());
    let no = "<object><name>Document.Заказ.Command.Повтор</name><right><name>View</name><value>false</value></right></object></Rights>";
    let f = d.join("Roles/Продавец/Ext/Rights.xml");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("</Rights>", no)).unwrap();
}
