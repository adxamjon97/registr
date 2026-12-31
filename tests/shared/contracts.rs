//! The example with contracts of clients: `Торговля.ДляВыбора` fills it.
use andoza::bsl_text;
use std::path::Path;

const CODE: &str = bsl_text! {
    |
    |Процедура ДляВыбора() Экспорт
    |  Для Каждого Кто Из СтрРазделить("ООО Сад,ООО Восток,Садовод", ",") Цикл
    |    К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = Кто; К.Записать();
    |    Для Н = 1 По 3 Цикл Д = Справочники.Договоры.СоздатьЭлемент(); Д.Владелец = К.Ссылка; Д.Наименование = Кто + ", договор " + Н; Д.ДляПокупок = Н = 3; Д.Записать(); КонецЦикла;
    |  КонецЦикла;
    |  Д = Справочники.Договоры.СоздатьЭлемент(); Д.Владелец = Справочники.Контрагенты.НайтиПоНаименованию("ООО Сад"); Д.Наименование = "ООО Сад, старый"; Д.ПометкаУдаления = Истина; Д.Записать();
    |КонецПроцедуры
    |
};
pub struct Folder(pub std::path::PathBuf);
impl Drop for Folder { fn drop(&mut self) { if std::env::var_os("REGISTR_KEEP").is_some() { return } let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { std::fs::copy(e.path(), to.join(e.file_name())).unwrap(); } } }
fn attribute(n: u32, name: &str, ty: &str, more: &str) -> String { format!(r#"<Attribute uuid="a0000000-0000-4000-8000-00000000000{n}"><Properties><Name>{name}</Name><Type>{ty}</Type>{more}</Properties></Attribute>"#) }
fn change(f: &Path, a: &str, b: &str) { let t = std::fs::read_to_string(f).unwrap(); assert!(t.contains(a), "{f:?}: {a}"); std::fs::write(f, t.replacen(a, b, 1)).unwrap(); }
/// The example with contracts of clients and a payment that knows them.
pub fn made(from: &Path, name: &str) -> Folder {
    let d = Folder(std::env::temp_dir().join(format!("registr-choice-{name}-{}", std::process::id())));
    copy(from, &d.0);
    let m = d.0.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap() + CODE).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?><MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">"#;
    std::fs::write(d.0.join("Catalogs/Договоры.xml"), format!(r#"{head}<Catalog uuid="b0000000-0000-4000-8000-000000000001"><Properties><Name>Договоры</Name><Owners><xr:Item xsi:type="xr:MDObjectRef">Catalog.Контрагенты</xr:Item></Owners><CodeLength>5</CodeLength><CodeType>String</CodeType><DescriptionLength>100</DescriptionLength><Autonumbering>true</Autonumbering><InputByString><xr:Field>Catalog.Договоры.StandardAttribute.Description</xr:Field></InputByString></Properties><ChildObjects>{}</ChildObjects></Catalog></MetaDataObject>"#,
        attribute(1, "ДляПокупок", "<v8:Type>xs:boolean</v8:Type>", ""))).unwrap();
    change(&d.0.join("Configuration.xml"), "<Catalog>Контрагенты</Catalog>", "<Catalog>Контрагенты</Catalog><Catalog>Договоры</Catalog>");
    let pay = d.0.join("Documents/Оплата.xml");
    change(&pay, r#"xmlns:xr="#, r#"xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:xr="#);
    let more = [
        attribute(2, "Договор", "<v8:Type>cfg:CatalogRef.Договоры</v8:Type>", r#"<ChoiceParameterLinks><xr:Link><xr:Name>Отбор.Владелец</xr:Name><xr:DataPath xsi:type="xs:string">Document.Оплата.Attribute.Контрагент</xr:DataPath><xr:ValueChange>Clear</xr:ValueChange></xr:Link></ChoiceParameterLinks><ChoiceParameters><app:item name="Отбор.ДляПокупок"><app:value xsi:type="xs:boolean">false</app:value></app:item></ChoiceParameters>"#),
        attribute(3, "Скидка", "<v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>5</v8:Digits><v8:FractionDigits>2</v8:FractionDigits></v8:NumberQualifiers>", r#"<MinValue xsi:type="xs:decimal">0</MinValue><MaxValue xsi:type="xs:decimal">100</MaxValue><FillValue xsi:type="xs:decimal">5</FillValue>"#),
        attribute(4, "Срок", "<v8:Type>xs:dateTime</v8:Type><v8:DateQualifiers><v8:DateFractions>Date</v8:DateFractions></v8:DateQualifiers>", r#"<MinValue xsi:nil="true"/><MaxValue xsi:nil="true"/><FillValue xsi:nil="true"/>"#),
    ];
    change(&pay, "<Form>", &format!("{}<Form>", more.concat()));
    let of = |id: u32, n: &str| format!(r#"<InputField name="{n}" id="{id}"><DataPath>Объект.{n}</DataPath></InputField>"#);
    change(&d.0.join("Documents/Оплата/Forms/ФормаДокумента/Ext/Form.xml"), r#"<InputField name="Сумма""#, &format!(r#"{}{}{}<InputField name="Сумма""#, of(201, "Договор"), of(202, "Скидка"), of(203, "Срок")));
    d
}
