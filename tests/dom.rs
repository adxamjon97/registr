//! Trees of documents: `ДокументDOM`, `XPath`, `ДокументHTML`.
use registr::{interp::Interp, value::Value};
use std::path::Path;

fn go(text: &str) -> Result<String, String> {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
    i.call_export("Код.Пуск", vec![Value::str(&text.replace("Возврат ", "Р = "))]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string())
}
#[track_caller]
fn run(text: &str) -> String { go(text).unwrap_or_else(|x| panic!("{text}\n{x}")) }
#[track_caller]
fn fails(text: &str) -> String { go(text).expect_err(text) }

const XML: &str = "<?xml version=\"1.0\"?><cat xmlns=\"urn:a\" xmlns:p=\"urn:p\"><!-- c --><item id=\"1\" p:k=\"x\">Чай &amp; кофе</item><item id=\"2\"><![CDATA[<b>]]></item><p:item id=\"3\"/>  <deep><item id=\"4\">z</item></deep></cat>";
fn doc(text: &str) -> String { format!("Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"{}\"); Д = Новый ПостроительDOM; Д = Д.Прочитать(Ч); ", text.replace('"', "\"\"")) }
fn html(text: &str) -> String { format!("Ч = Новый ЧтениеHTML; Ч.УстановитьСтроку(\"{}\"); Д = Новый ПостроительDOM; Д = Д.Прочитать(Ч); ", text.replace('"', "\"\"")) }
const OUT: &str = " З = Новый ЗаписьXML; З.УстановитьСтроку(); ЗД = Новый ЗаписьDOM; ЗД.Записать(Д, З); Возврат З.Закрыть();";
const OUT_HTML: &str = " З = Новый ЗаписьHTML; З.УстановитьСтроку(); ЗД = Новый ЗаписьDOM; ЗД.Записать(Д, З); Возврат З.Закрыть();";

#[test]
fn a_document_is_read_and_written() {
    assert_eq!(run(&(doc(XML) + OUT)), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string() + &XML[21..]);
    assert_eq!(run(&(doc(XML) + "Возврат Д.ЭлементДокумента.ИмяУзла + Д.ЭлементДокумента.URIПространстваИмен + ТипЗнч(Д) + ТипЗнч(Д.ЭлементДокумента.ПервыйДочерний) + Д.ЭлементДокумента.ДочерниеУзлы.Количество();")), "caturn:aДокументDOMКомментарийDOM6");
    assert_eq!(run(&(doc(XML) + "Т = \"\"; Для Каждого У Из Д.ПолучитьЭлементыПоИмени(\"item\") Цикл Т = Т + У.ПолучитьАтрибут(\"id\") + \"=\" + У.ТекстовоеСодержимое + \";\"; КонецЦикла; Возврат Т + Д.ПолучитьЭлементыПоИмени(\"urn:p\", \"item\").Количество() + Д.ПолучитьЭлементыПоИмени(\"*\", \"item\")[2].Префикс;")), "1=Чай & кофе;2=<b>;4=z;1p");
    assert_eq!(run(&(doc(XML) + "Э = Д.ПолучитьЭлементПоИдентификатору(\"1\"); Возврат Строка(Э.Атрибуты.Количество()) + Э.Атрибуты.ПолучитьИменованныйЭлемент(\"p:k\").Значение + Э.Атрибуты[1].ЛокальноеИмя + (Э.ПолучитьАтрибут(\"нет\") = Неопределено) + (Э.СледующийСоседний.ПредыдущийСоседний = Э) + (Э.РодительскийУзел = Д.ЭлементДокумента);")), "2xkДаДаДа");
}
#[test]
fn a_tree_is_built_and_changed() {
    let made = "Д = Новый ДокументDOM; К = Д.СоздатьЭлемент(\"dumps\"); Д.ДобавитьДочерний(К); Э = Д.СоздатьЭлемент(\"dump\"); Э.УстановитьАтрибут(\"a\", \"1 < 2\"); К.ДобавитьДочерний(Э); К.ВставитьПеред(Д.СоздатьТекстовыйУзел(\"т&\"), Э); ";
    assert_eq!(run(&(made.to_string() + OUT)), "<?xml version=\"1.0\" encoding=\"UTF-8\"?><dumps>т&amp;<dump a=\"1 &lt; 2\"/></dumps>");
    assert_eq!(run(&(made.to_string() + "Н = К.ЗаменитьДочерний(Э.КлонироватьУзел(Истина), К.ПервыйДочерний); К.УдалитьДочерний(Э); К.ПервыйДочерний.ТекстовоеСодержимое = \"x\"; Э = К.ПервыйДочерний; Э.УдалитьАтрибут(\"a\");" + OUT)), "<?xml version=\"1.0\" encoding=\"UTF-8\"?><dumps><dump>x</dump></dumps>");
    // spaces that nobody declared are declared where they are first met
    assert_eq!(run(&("Д = Новый ДокументDOM; К = Д.СоздатьЭлемент(\"urn:s\", \"s:a\"); Д.ДобавитьДочерний(К); К.ДобавитьДочерний(Д.СоздатьЭлемент(\"urn:s\", \"s:b\")); К.ДобавитьДочерний(Д.СоздатьЭлемент(\"urn:t\", \"c\")); К.УстановитьАтрибут(\"urn:z\", \"z:q\", \"1\");".to_string() + OUT)), "<?xml version=\"1.0\" encoding=\"UTF-8\"?><s:a xmlns:s=\"urn:s\" xmlns:z=\"urn:z\" z:q=\"1\"><s:b/><c xmlns=\"urn:t\"/></s:a>");
    assert!(fails(&(made.to_string() + "Э.ДобавитьДочерний(К);")).contains("внутрь самого себя"));
    assert!(fails(&(made.to_string() + "Д.ДобавитьДочерний(Д.СоздатьЭлемент(\"b\"));")).contains("уже есть корневой элемент"));
    assert!(fails(&(made.to_string() + "Ч = Новый ДокументDOM; К.ДобавитьДочерний(Ч.СоздатьЭлемент(\"x\"));")).contains("ИмпортироватьУзел"));
    assert_eq!(run(&(made.to_string() + "Ч = Новый ДокументDOM; К.ДобавитьДочерний(Д.ИмпортироватьУзел(Ч.СоздатьЭлемент(\"x\"), Истина)); Возврат К.ДочерниеУзлы.Количество();")), "3");
    assert!(fails(&(made.to_string() + "Д.СоздатьЭлемент(\"a b\");")).contains("Недопустимое имя"));
}
#[test]
fn a_part_of_a_document_is_read_where_the_reader_stands() {
    assert_eq!(run("Ч = Новый ЧтениеXML; Ч.УстановитьСтроку(\"<a><b><c/></b><d/></a>\"); Ч.Прочитать(); Ч.Прочитать(); П = Новый ПостроительDOM; Д = П.Прочитать(Ч); Возврат Д.ЭлементДокумента.ИмяУзла + Д.ЭлементДокумента.ПервыйДочерний.ИмяУзла + Ч.Имя;"), "bcd");
}
#[test]
fn what_is_outside_is_not_read_and_depth_has_a_limit() {
    assert!(fails(&doc("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>")).contains("неизвестная ссылка"));
    assert!(fails(&doc(&("<a>".repeat(1500) + &"</a>".repeat(1500)))).contains("Вложенность"));
}
#[test]
fn expressions_of_xpath() {
    let x = |e: &str, tail: &str| run(&(doc(XML) + &format!("Р = Д.ВычислитьВыражениеXPath(\"{}\", Д, Новый РазыменовательПространствИменDOM(Д)); {tail}", e.replace('"', "\"\""))));
    let ids = "Т = \"\"; Пока Истина Цикл У = Р.ПолучитьСледующий(); Если У = Неопределено Тогда Прервать; КонецЕсли; Т = Т + ?(ТипЗнч(У) = Тип(\"АтрибутDOM\"), У.Значение, У.ПолучитьАтрибут(\"id\")) + \" \"; КонецЦикла; Возврат Т;";
    assert_eq!(x("/xmlns:cat/xmlns:item", ids), "1 2 ");
    assert_eq!(x("//*[local-name()='item']/@id", ids), "1 2 3 4 ");
    assert_eq!(x("//xmlns:item[last()]", ids), "2 4 ");
    assert_eq!(x("//xmlns:item[@id > 1 and not(@id = 4)] | //p:item", ids), "2 3 ");
    assert_eq!(x("//*[@id='4']/ancestor::*[1]/preceding-sibling::*[1]", ids), "3 ");
    assert_eq!(x("(//*[@id])[position() mod 2 = 0]", ids), "2 4 ");
    assert_eq!(x("//xmlns:item[contains(., 'кофе')]/following::*/@id", ids), "2 3 4 ");
    assert_eq!(x("count(//@id) * 2 - 1", "Возврат Р.ЧисловоеЗначение;"), "7");
    assert_eq!(x("concat(substring('12345', 2, 3), '-', normalize-space('  a  b '), string(1 div 4))", "Возврат Р.СтроковоеЗначение;"), "234-a b0.25");
    assert_eq!(x("sum(//@id) = 10", "Возврат Р.БулевоЗначение;"), "Да");
    let bad = |e: &str| fails(&(doc(XML) + &format!("Д.ВычислитьВыражениеXPath(\"{e}\", Д);")));
    assert!(bad("//z:a").contains("неизвестен префикс"));
    assert!(bad("//a[").contains("неожиданный конец"));
    assert!(bad("foo()").contains("нет функции"));
    assert!(bad(&"(".repeat(5000)).contains("вложенность"));
}
#[test]
fn a_document_of_html() {
    assert_eq!(run(&(html("<p>Один<p>Два<br>три<IMG SRC=a.png alt='x &quot;y&quot;'><ul><li>a<li>b</ul>&nbsp;&euro;&#8212;&нет;<script>if (a < b) {}</script>") + OUT_HTML)),
        "<html><head></head><body><p>Один</p><p>Два<br>три<img src=\"a.png\" alt=\"x &quot;y&quot;\"></p><ul><li>a</li><li>b</li></ul>\u{a0}€—&amp;нет;<script>if (a < b) {}</script></body></html>");
    assert_eq!(run(&(html("<!DOCTYPE html><HTML lang=ru><head><title>Имя &amp; дело</title><meta charset=utf-8></head><BODY bgcolor=red><table><tr><td>1<td>2<tr><td>3</table><b>ж</b></body></html>") + "Возврат Д.Заголовок + \"|\" + Д.Тело.ЦветФона + \"|\" + Д.ПолучитьЭлементыПоИмени(\"TD\").Количество() + \"|\" + Д.ПолучитьЭлементыПоИмени(\"tr\")[1].ТекстовоеСодержимое + \"|\" + ТипЗнч(Д) + \"|\" + ТипЗнч(Д.Тело.ПоследнийДочерний) + \"|\" + Д.ЭлементДокумента.Язык;")),
        "Имя & дело|red|3|3|ДокументHTML|ЭлементФорматированногоТекстаHTML|ru");
    assert_eq!(run(&("Д = Новый ДокументHTML; Т = Д.СоздатьЭлемент(\"body\"); П = Д.СоздатьЭлемент(\"P\"); П.УстановитьАтрибут(\"Align\", \"center\"); П.ДобавитьДочерний(Д.СоздатьТекстовыйУзел(\"a<b\")); Т.ДобавитьДочерний(П); Д.Тело = Т;".to_string() + OUT_HTML)), "<html><head></head><body><p align=\"center\">a&lt;b</p></body></html>");
    // pictures of a letter get another address
    assert_eq!(run(&(html("<img src='cid:1'><img src='http://example.ru/a.png'>") + "Для Каждого К Из Д.Картинки Цикл А = К.Атрибуты.ПолучитьИменованныйЭлемент(\"src\"); Н = А.КлонироватьУзел(Ложь); Н.ТекстовоеСодержимое = \"data:\" + А.Значение; К.Атрибуты.УстановитьИменованныйЭлемент(Н); КонецЦикла; Возврат Д.Картинки[0].Источник + Д.Картинки[1].Источник;")), "data:cid:1data:http://example.ru/a.png");
}
#[test]
fn a_filter_finds_and_removes() {
    let f = r#"{"type":"union","value":[{"type":"elementname","value":{"value":"script","operation":"equals"}},{"type":"attribute","value":{"value":"onclick","operation":"nameequals"}}]}"#.replace('"', "\"\"");
    let g = r#"{"type":"intersection","value":[{"type":"attribute","value":{"value":"src","operation":"nameequals"}},{"type":"attribute","value":{"value":"^(http|https)://","operation":"valuematchesregex"}}]}"#.replace('"', "\"\"");
    assert_eq!(run(&(html("<b onclick='x()'>a</b><script>1</script><img src=\"http://example.ru/1\"><img src=\"2\">") + &format!("Д.УдалитьПоФильтру(\"{f}\"); Н = Д.НайтиПоФильтру(\"{g}\"); Для Каждого У Из Н Цикл У.Значение = \"\"; КонецЦикла;") + OUT_HTML)), "<html><head></head><body><b>a</b><img src=\"\"><img src=\"2\"></body></html>");
}
