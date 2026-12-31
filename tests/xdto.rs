//! `ФабрикаXDTO`: packages of a configuration, schemas in files, objects and the serializer.
#[path = "shared/gone.rs"]
mod gone;
use registr::{interp::Interp, value::Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PACKAGE: &str = r#"<package xmlns="http://v8.1c.ru/8.1/xdto" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" targetNamespace="urn:shop">
  <property name="Order" type="d2p1:Order" xmlns:d2p1="urn:shop"/>
  <valueType name="Size" base="xs:string"><enumeration>S</enumeration><enumeration>L</enumeration></valueType>
  <valueType name="Code" base="xs:string" maxLength="4"><pattern>[A-Z]\d+</pattern></valueType>
  <valueType name="Share" base="xs:decimal" minInclusive="0" maxInclusive="100" fractionDigits="2"/>
  <objectType name="Party" abstract="true"><property name="Name" type="xs:string"/></objectType>
  <objectType name="Firm" base="d2p1:Party" xmlns:d2p1="urn:shop"><property name="Tax" type="xs:string" lowerBound="0"/></objectType>
  <objectType name="Order">
    <property name="Id" type="d3p1:Code" form="Attribute" xmlns:d3p1="urn:shop"/>
    <property name="Date" type="xs:date"/>
    <property name="Buyer" type="d3p1:Party" lowerBound="0" xmlns:d3p1="urn:shop"/>
    <property name="Line" lowerBound="0" upperBound="-1"><typeDef xsi:type="ObjectType"><property name="Item" type="xs:string"/><property name="Count" type="xs:decimal" nillable="true"/><property name="Size" type="d5p1:Size" lowerBound="0" default="S" xmlns:d5p1="urn:shop"/></typeDef></property>
    <property name="Extra" type="xs:anyType" lowerBound="0"/>
  </objectType>
</package>"#;
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
fn cfg() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let d = gone::later(std::env::temp_dir().join(format!("registr-xdto-{}", std::process::id())));
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
        let p = d.join("XDTOPackages/Shop/Ext");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("Package.bin"), format!("\u{feff}{PACKAGE}")).unwrap();
        std::fs::write(d.join("XDTOPackages/Shop.xml"), "<MetaDataObject><XDTOPackage><Properties><Name>Shop</Name><Namespace>urn:shop</Namespace></Properties></XDTOPackage></MetaDataObject>").unwrap();
        d
    })
}
fn go(text: &str) -> Result<String, String> {
    let i = Interp::open(cfg(), ":memory:").unwrap();
    i.call_export("Код.Пуск", vec![Value::str(&text.replace("Возврат ", "Р = "))]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string())
}
#[track_caller]
fn run(text: &str) -> String { go(text).unwrap_or_else(|x| panic!("{text}\n{x}")) }
#[track_caller]
fn fails(text: &str, with: &str) { let x = go(text).expect_err(text); assert!(x.contains(with), "{x}") }

const NEW: &str = "Ф = ФабрикаXDTO; З = Ф.Создать(Ф.Тип(\"urn:shop\", \"Order\")); З.Id = \"A17\"; З.Date = Дата(2024, 5, 6); С = З.Line.Добавить(Ф.Создать(З.Line.ВладеющееСвойство.Тип)); С.Item = \"Чай\"; С.Count = 2.5; ";
const OUT: &str = "Зп = Новый ЗаписьXML; Зп.УстановитьСтроку(); Ф.ЗаписатьXML(Зп, З); Возврат Зп.Закрыть();";
const TEXT: &str = "<Order xmlns=\"urn:shop\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" Id=\"A17\"><Date>2024-05-06</Date><Line><Item>Чай</Item><Count>2.5</Count></Line></Order>";
fn read(t: &str) -> String { format!("Ф = ФабрикаXDTO; Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"{}\"); З = Ф.ПрочитатьXML(Ч); ", t.replace('"', "\"\"")) }

#[test]
fn an_object_is_made_and_written() {
    assert_eq!(run(&(NEW.to_string() + OUT)), TEXT);
    assert_eq!(run(&(read(TEXT) + OUT)), TEXT);
    assert_eq!(run(&(NEW.to_string() + "П = Ф.Создать(Ф.Тип(\"urn:shop\", \"Firm\")); П.Name = \"Рога\"; З.Buyer = П; З.Extra = 5; " + OUT)), TEXT.replace("<Line>", "<Buyer xsi:type=\"Firm\"><Name>Рога</Name></Buyer><Line>").replace("</Order>", "<Extra xsi:type=\"xs:decimal\">5</Extra></Order>"));
    // a name of its own says the type beside
    assert!(run(&(NEW.to_string() + "Зп = Новый ЗаписьXML; Зп.УстановитьСтроку(); Ф.ЗаписатьXML(Зп, З, \"Заказ\", \"urn:x\"); Возврат Зп.Закрыть();")).contains("<Заказ xmlns=\"urn:x\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:d1p1=\"urn:shop\" xsi:type=\"d1p1:Order\" Id"));
}
#[test]
fn an_object_answers_for_its_properties() {
    let q = |x: &str| run(&(read(TEXT) + "Возврат " + x + ";"));
    assert_eq!(q("Строка(З.Тип()) + З.Id + З.Line.Количество() + З.Line[0].Item + З.Line.Получить(0).Count + ТипЗнч(З) + ТипЗнч(З.Line)"), "{urn:shop}OrderA171Чай2,5Объект XDTOСписок XDTO".replace(" XDTO", "XDTO"));
    assert_eq!(q("Строка(З.Установлено(\"Buyer\")) + (З.Buyer = Неопределено) + З.Установлено(\"Id\") + З.Line[0].Size + З.Line[0].Установлено(\"Size\")"), "НетДаДаSНет");
    assert_eq!(q("З.Получить(\"Line[Item='Чай']/Count\") + З.Получить(\"Line[1]/Count\")"), "5");
    assert_eq!(q("З.ПолучитьXDTO(\"Date\").ЛексическоеЗначение + З.ПолучитьXDTO(\"Date\").Тип().Имя"), "2024-05-06date");
    assert_eq!(run(&(read(TEXT) + "Р = \"\"; Для Каждого П Из З.Свойства() Цикл Р = Р + П.Имя + П.НижняяГраница + П.ВерхняяГраница + П.Форма + П.Тип.Имя + \" \"; КонецЦикла;")), "Id11АтрибутCode Date11Элементdate Buyer01ЭлементParty Line0-1Элемент Extra01ЭлементanyType ");
    assert_eq!(run(&(read(TEXT) + "З.Line.Вставить(0, Ф.Создать(З.Line.ВладеющееСвойство.Тип)); З.Line[0].Item = \"0\"; З.Line.Удалить(1); З.Сбросить(\"Id\"); Возврат З.Line[0].Item + З.Line.Количество() + (З.Id = Неопределено);")), "01Да");
    // `[Имя]`, and a loop over a list
    assert_eq!(run(&(read(TEXT) + "Имя = \"Id\"; Р = З[Имя]; З[Имя] = \"B1\"; Р = Р + З[Имя]; Для Каждого С Из З.Line Цикл Р = Р + С.Item; КонецЦикла;")), "A17B1Чай");
}
#[test]
fn types_are_told() {
    let q = |x: &str| run(&format!("Ф = ФабрикаXDTO; Возврат {x};"));
    assert_eq!(q("Ф.Тип(\"urn:shop\", \"Order\") = Ф.Тип(\"urn:shop\", \"Order\")"), "Да");
    assert_eq!(q("Ф.Тип(\"urn:shop\", \"Нет\") = Неопределено"), "Да");
    assert_eq!(q("Ф.Тип(\"urn:shop\", \"Party\").ЭтоПотомок(Ф.Тип(\"urn:shop\", \"Firm\"))"), "Да");
    assert_eq!(q("Ф.Тип(\"urn:shop\", \"Firm\").БазовыйТип.Имя + Ф.Тип(\"urn:shop\", \"Firm\").Свойства.Количество() + Ф.Тип(\"urn:shop\", \"Party\").Абстрактный"), "Party2Да");
    assert_eq!(q("Строка(Ф.Тип(\"urn:shop\", \"Size\").Фасеты.Количество()) + Ф.Тип(\"urn:shop\", \"Size\").Фасеты.Перечисления[1].Значение + Ф.Тип(\"urn:shop\", \"Code\").Фасеты.МаксДлина.Значение + Ф.Тип(\"urn:shop\", \"Code\").Фасеты[0].Вид"), "2L4МаксДлина");
    assert_eq!(q("Ф.Пакеты.Получить(\"urn:shop\").КорневыеСвойства.Получить(\"Order\").Тип.Имя + Ф.Пакеты.Получить(\"urn:shop\").Количество()"), "Order6");
    assert_eq!(q("Ф.Тип(Новый РасширенноеИмяXML(\"urn:shop\", \"Size\")).Имя + Строка(Новый РасширенноеИмяXML(\"urn:shop\", \"Size\"))"), "Size{urn:shop}Size");
    assert_eq!(q("Ф.Создать(Ф.Тип(\"http://www.w3.org/2001/XMLSchema\", \"hexBinary\"), \"0aff\").ЛексическоеЗначение"), "0AFF");
    // the types of the configuration
    assert_eq!(q("Ф.Тип(\"http://v8.1c.ru/8.1/data/enterprise/current-config\", \"CatalogObject.Нет\") = Неопределено"), "Да");
}
#[test]
fn wrong_data_is_refused() {
    // the limits of depth are reached here: frames of a build without optimization do not fit in the 2 MB of a test
    std::thread::Builder::new().stack_size(32 << 20).spawn(refused).unwrap().join().unwrap();
}
fn refused() {
    fails(&read(&TEXT.replace("A17", "17")), "образец");
    fails(&read(&TEXT.replace("A17", "A1777")), "maxLength");
    fails(&read(&TEXT.replace("<Date>2024-05-06</Date>", "")), "«Date» не установлено");
    fails(&read(&TEXT.replace("2.5", "два")), "не подходит");
    fails(&read(&TEXT.replace("<Line>", "<Lime/><Line>")), "неизвестное свойство «Lime»");
    fails(&read(&TEXT.replace("<Line>", "<Buyer><Name/></Buyer><Line>")), "абстрактный");
    fails("Ф = ФабрикаXDTO; Р = Ф.Создать(Ф.Тип(\"urn:shop\", \"Party\"));", "абстрактного");
    fails(&(NEW.to_string() + "З.Date = \"вчера\";"), "Date");
    fails(&(NEW.to_string() + "З.Нет = 1;"), "Поле объекта");
    fails(&(NEW.to_string() + "З.Сбросить(\"Id\"); З.Проверить();"), "«Id» не установлено");
    fails(&(NEW.to_string() + "З.Line[0].Size = \"M\"; З.Проверить();"), "перечисление");
    // an object that holds itself ends with an error, not with a crash
    fails(&(NEW.to_string() + "Т = Ф.Создать(Ф.Тип(\"http://www.w3.org/2001/XMLSchema\", \"anyType\")); Т.Добавить(ФормаXML.Элемент, \"\", \"я\", Т); З.Extra = Т; " + OUT), "вложенность");
    fails(&format!("Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"{}\"); З = ФабрикаXDTO.ПрочитатьXML(Ч);", "<a>".repeat(3000)), "вложенность");
}
#[test]
fn any_document_is_an_object() {
    let t = "<cfg v=\"2\"><name>Чай</name><row k=\"1\">один</row><row k=\"2\">два</row><none/></cfg>";
    assert_eq!(run(&(read(t) + "Возврат З.v + З.name + З.row.Количество() + З.row[1].k + З.row[1].__content + (З.none = \"\");")), "2Чай22дваДа");
}
#[test]
fn values_go_through_the_serializer() {
    let v = "М = Новый Массив; М.Добавить(1); М.Добавить(Дата(2024, 1, 2)); В = Новый Структура(\"А, Б, В\", \"т\", М, Неопределено); Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"К\"); Т.Добавить().К = 7; В.Вставить(\"Т\", Т); Х = СериализаторXDTO.ЗаписатьXDTO(В); ";
    assert_eq!(run(&(v.to_string() + "Возврат Строка(Х.Тип()) + Х.Property.Количество() + Х.Property[1].name;")), "{http://v8.1c.ru/8.1/data/core}Structure4Б");
    assert_eq!(run(&(v.to_string() + "О = СериализаторXDTO.ПрочитатьXDTO(Х); Возврат О.А + О.Б[0] + Год(О.Б[1]) + (О.В = Неопределено) + О.Т[0].К;")), "т12\u{a0}024Да7");
    // inside an object of a package
    assert!(run(&(NEW.to_string() + v + "З.Extra = Х; " + OUT)).contains("<Extra xmlns:d2p1=\"http://v8.1c.ru/8.1/data/core\" xsi:type=\"d2p1:Structure\"><Property xmlns=\"http://v8.1c.ru/8.1/data/core\" name=\"А\"><Value xsi:type=\"xs:string\">т</Value></Property>"));
    assert_eq!(run("С = Новый СериализаторXDTO(ФабрикаXDTO); Возврат Строка(ТипЗнч(С)) + С.ПрочитатьXDTO(С.ЗаписатьXDTO(15)) + С.XMLСтрока(Истина);"), "СериализаторXDTO15true");
    assert_eq!(run("Т = Новый ОписаниеТипов(\"Строка,Число\"); Х = СериализаторXDTO.ЗаписатьXDTO(Т); Возврат СериализаторXDTO.ПрочитатьXDTO(Х).СодержитТип(Тип(\"Число\")) И Х.Type.Количество() = 2;"), "Да");
    // a value of an enumeration goes by its name; a schedule has a type of its own
    assert_eq!(run("Р = СериализаторXDTO.ЗаписатьXDTO(Новый РасписаниеРегламентногоЗадания); С = Строка(Р.Тип()); Х = СериализаторXDTO.ПрочитатьXDTO(Р); Возврат С + Х.ПериодПовтораДней;"), "{http://v8.1c.ru/8.1/data/enterprise}JobSchedule0");
}
#[test]
fn a_schema_in_a_file_makes_a_factory() {
    let p = std::env::temp_dir().join(format!("registr-xdto-{}.xsd", std::process::id()));
    std::fs::write(&p, r##"<?xml version="1.0" encoding="UTF-8"?><xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns="urn:b" targetNamespace="urn:b" elementFormDefault="qualified">
<xs:element name="book"><xs:complexType><xs:sequence><xs:element name="title" type="xs:string"/><xs:element name="author" type="Person" maxOccurs="unbounded"/><xs:group ref="more"/></xs:sequence><xs:attribute name="year" type="xs:gYear" use="required"/></xs:complexType></xs:element>
<xs:group name="more"><xs:choice><xs:element name="pages" type="xs:int"/><xs:element name="price" type="Price"/></xs:choice></xs:group>
<xs:complexType name="Person"><xs:simpleContent><xs:extension base="xs:string"><xs:attribute name="role" default="author"/></xs:extension></xs:simpleContent></xs:complexType>
<xs:simpleType name="Price"><xs:restriction base="xs:decimal"><xs:minExclusive value="0"/></xs:restriction></xs:simpleType></xs:schema>"##).unwrap();
    let made = format!("Ф = СоздатьФабрикуXDTO(\"{}\"); Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"", p.display());
    let book = "<book xmlns=\"urn:b\" year=\"2024\"><title>Т</title><author>А</author><author role=\"editor\">Б</author><price>5</price></book>".replace('"', "\"\"");
    assert_eq!(run(&(made.clone() + &book + "\"); З = Ф.ПрочитатьXML(Ч); Возврат З.title + З.author.Количество() + З.author[1].role + З.author[1].__content + З.price + З.author[0].role + (З.pages = Неопределено);")), "Т2editorБ5authorДа");
    fails(&(made.clone() + &book.replace(">5<", ">0<") + "\"); З = Ф.ПрочитатьXML(Ч);"), "minExclusive");
    fails(&(made + &book.replace(">5<", ">5</price><price>x<") + "\"); З = Ф.ПрочитатьXML(Ч);"), "не подходит");
    let _ = std::fs::remove_file(p);
}
#[test]
fn a_reader_tells_the_namespaces_around() {
    assert_eq!(run("Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"<a xmlns=\"\"urn:1\"\" xmlns:p=\"\"urn:2\"\"/>\"); Ч.Прочитать(); К = Ч.КонтекстПространствИмен; Возврат К.ПространствоИменПоУмолчанию + К.СоответствияПространствИмен().Получить(\"p\") + К.URIПространствИмен().Количество();"), "urn:1urn:22");
}
