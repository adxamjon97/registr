//! Exchange plans: registration of changes and messages of exchange (`tests/exchange`).
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn root() -> std::path::PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/exchange") }
/// An empty base: in memory, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn base() -> Interp {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let s = format!("exchange_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Interp::open(&root(), &format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" })).unwrap();
    }
    Interp::open(&root(), ":memory:").unwrap()
}
fn call(i: &Interp, f: &str, a: Vec<Value>) -> Value { i.call_export(&format!("Обмен.{f}"), a).unwrap_or_else(|x| panic!("{f}: {x}")) }
fn text(i: &Interp, f: &str, a: Vec<Value>) -> String { call(i, f, a).text().replace('\u{a0}', "") }
fn q(i: &Interp, text: &str) -> String {
    let r = i.query(text, &Rc::new(Obj::Struct(Default::default()))).unwrap_or_else(|x| panic!("{text}: {x}"));
    r.last().unwrap().rows.iter().map(|r| r.iter().map(|v| i.text(v).unwrap()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; ").replace('\u{a0}', "")
}
fn s(t: &str) -> Value { Value::str(t) }
/// `Выбрать`: the changes of a node with a message number; objects of one kind come in no particular order, so they are sorted here.
fn selected(i: &Interp, node: &str, n: i64) -> String {
    let t = text(i, "Выбрать", vec![s(node), Value::int(n)]);
    let (count, items) = t.split_once(':').unwrap();
    let mut items: Vec<&str> = items.split_whitespace().collect();
    items.sort_by_key(|x| { let mut c = x.chars(); (c.next(), x.to_string()) });
    format!("{count}: {}", items.join(" ")).trim().to_string()
}
fn codes(v: &[&str]) -> Value { Value::obj(Obj::Array(std::cell::RefCell::new(v.iter().map(|c| s(c)).collect()))) }
/// A base whose node is `me`, with the other nodes.
fn prepared(me: &str, others: &[&str]) -> Interp { let i = base(); call(&i, "Подготовить", vec![s(me), codes(others)]); i }

#[test]
fn changes_are_registered_by_the_content_of_the_plan() {
    let i = prepared("A", &["B", "C"]);
    call(&i, "Клиент", vec![s("Анна")]);
    // for every node but this one
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код КАК К, И.НомерСообщения ЕСТЬ NULL ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Ссылка.Наименование = \"Анна\" УПОРЯДОЧИТЬ ПО К"), "B Да; C Да");
    // not for the sender
    call(&i, "Клиент", vec![s("Борис"), s("B")]);
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Ссылка.Наименование = \"Борис\""), "C");
    // only for the recipients that are named
    call(&i, "Клиент", vec![s("Вера"), Value::Undefined, s("B")]);
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Ссылка.Наименование = \"Вера\""), "B");
    // a document and its records, by the recorder
    let anna = call(&i, "Клиент", vec![s("Галина")]);
    call(&i, "Заказ", vec![anna.clone(), Value::int(100)]);
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код КАК К, И.Ссылка.Сумма ИЗ Документ.Заказ.Изменения КАК И УПОРЯДОЧИТЬ ПО К"), "B 100; C 100");
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код КАК К, И.Регистратор.Сумма ИЗ РегистрСведений.СостоянияЗаказов.Изменения КАК И УПОРЯДОЧИТЬ ПО К"), "B 100; C 100");
    // an independent register by the field of its main filter: one change for two records of a client
    call(&i, "Настройка", vec![anna.clone(), s("цвет"), s("синий")]);
    call(&i, "Настройка", vec![anna.clone(), s("размер"), Value::int(18)]);
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код КАК К, И.Клиент.Наименование ИЗ РегистрСведений.Настройки.Изменения КАК И УПОРЯДОЧИТЬ ПО К"), "B Галина; C Галина");
    // the constant is in the content without registration by itself
    call(&i, "Валюта", vec![s("UZS")]);
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Константа.Валюта.Изменения КАК И"), "0");
}

#[test]
fn changes_are_registered_and_unregistered_by_hand() {
    let i = prepared("A", &["B", "C"]);
    call(&i, "Клиент", vec![s("Анна")]);
    call(&i, "Клиент", vec![s("Борис")]);
    call(&i, "УдалитьРегистрацию", vec![s("B"), Value::Undefined]);
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Узел.Код = \"B\""), "0");
    assert_eq!([text(&i, "Есть", vec![s("B"), s("Анна")]), text(&i, "Есть", vec![s("C"), s("Анна")])], ["Нет", "Да"]);
    assert_eq!(text(&i, "Явно", vec![s("C")]), "отказ отказ отказ отказ");
    assert_eq!(q(&i, "ВЫБРАТЬ И.Узел.Код КАК К, КОЛИЧЕСТВО(*) ИЗ Константа.Валюта.Изменения КАК И СГРУППИРОВАТЬ ПО И.Узел.Код УПОРЯДОЧИТЬ ПО К"), "B 1; C 1");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Узел.Код = \"B\""), "2");
    // by a metadata object: the whole table of the node
    call(&i, "УдалитьРегистрацию", vec![s("B"), registr::metadata::value("Справочник.Клиенты")]);
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Узел.Код = \"B\""), "0");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Узел.Код = \"C\""), "2");
}

#[test]
fn changes_are_selected_with_a_message_number() {
    let i = prepared("A", &["B"]);
    let anna = call(&i, "Клиент", vec![s("Анна")]);
    call(&i, "Клиент", vec![s("Борис")]);
    call(&i, "Заказ", vec![anna.clone(), Value::int(100)]);
    call(&i, "Настройка", vec![anna, s("цвет"), s("синий")]);
    call(&i, "Явно", vec![s("B")]);
    assert_eq!(selected(&i, "B", 1), "6: В= Д=100 К=Анна К=Борис Н=Анна/1 С=1");
    assert_eq!(q(&i, "ВЫБРАТЬ РАЗЛИЧНЫЕ И.НомерСообщения ИЗ Справочник.Клиенты.Изменения КАК И"), "1");
    // a change after the message waits for the next one; a deleted object goes as a deletion
    call(&i, "УдалитьКлиента", vec![s("Борис")]);
    assert_eq!(q(&i, "ВЫБРАТЬ И.НомерСообщения ЕСТЬ NULL ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.Ссылка.Наименование = \"Анна\""), "Нет");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И ГДЕ И.НомерСообщения ЕСТЬ NULL"), "1");
    // the second message takes everything that is not confirmed, too
    assert_eq!(selected(&i, "B", 2), "6: В= Д=100 К=Анна Н=Анна/1 С=1 У=Клиенты");
    // the other side confirms message 1 only: all went with message 2, so everything stays; then it confirms 3
    call(&i, "УдалитьРегистрацию", vec![s("B"), Value::int(1)]);
    assert_eq!(selected(&i, "B", 3), "6: В= Д=100 К=Анна Н=Анна/1 С=1 У=Клиенты");
    call(&i, "УдалитьРегистрацию", vec![s("B"), Value::int(3)]);
    assert_eq!(selected(&i, "B", 4), "0:");
}

#[test]
fn a_message_goes_from_one_base_to_another_and_back() {
    let a = prepared("A", &["B"]);
    let b = prepared("B", &["A"]);
    let anna = call(&a, "Клиент", vec![s("Анна")]);
    call(&a, "Клиент", vec![s("Борис")]);
    call(&a, "Заказ", vec![anna.clone(), Value::int(100)]);
    call(&a, "Настройка", vec![anna, s("цвет"), s("синий")]);
    call(&a, "Явно", vec![s("B")]);
    let m1 = text(&a, "Выгрузить", vec![s("B")]);
    assert!(m1.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Message xmlns=\"http://www.1c.ru/e1c/exchange\""), "{m1}");
    assert!(m1.contains("<Header><ExchangePlan>Филиалы</ExchangePlan><To>B</To><From>A</From><MessageNo>1</MessageNo><ReceivedNo>0</ReceivedNo></Header><Body>"), "{m1}");
    assert!(m1.contains("<CatalogObject.Клиенты xmlns=\"http://v8.1c.ru/8.1/data/enterprise/current-config\""), "{m1}");
    assert!(m1.contains("<Свойства><Row><LineNumber>1</LineNumber><Название>число</Название><Значение xsi:type=\"xs:decimal\">7.25</Значение></Row>"), "{m1}");
    assert!(m1.contains("<Значение xsi:type=\"xs:dateTime\">2026-03-01T00:00:00</Значение>") && m1.contains("<Значение xsi:type=\"xs:boolean\">true</Значение>") && m1.contains("<Значение xsi:type=\"CatalogRef.Клиенты\">00000000-0000-0000-0000-000000000000</Значение>") && m1.contains("<Значение xsi:nil=\"true\"/>"), "{m1}");
    assert!(m1.contains("<InformationRegisterRecordSet.СостоянияЗаказов xmlns=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><Filter><Recorder>"), "{m1}");
    assert!(m1.contains("<ConstantValueManager.Валюта") && m1.ends_with("</Body></Message>"), "{m1}");
    assert_eq!(q(&a, "ВЫБРАТЬ У.Код, У.НомерОтправленного, У.НомерПринятого ИЗ ПланОбмена.Филиалы КАК У ГДЕ НЕ У.ЭтотУзел"), "B 1 0");
    // the other base takes it
    assert_eq!(text(&b, "Загрузить", vec![s(&m1)]), "6 от A №1 принято 0");
    assert_eq!(q(&b, "ВЫБРАТЬ К.Наименование КАК Н, К.ИНН, К.Скидка, К.ДатаДоговора ИЗ Справочник.Клиенты КАК К УПОРЯДОЧИТЬ ПО Н"), "Анна 123456789 2,5 15.01.2026 12:00:00; Борис 123456789 2,5 15.01.2026 12:00:00");
    assert_eq!(q(&b, "ВЫБРАТЬ С.Название, С.Значение ИЗ Справочник.Клиенты.Свойства КАК С ГДЕ С.Ссылка.Наименование = \"Анна\" УПОРЯДОЧИТЬ ПО С.НомерСтроки"), "число 7,25; дата 01.03.2026 0:00:00; да Да; сам ; пусто ");
    assert_eq!(q(&b, "ВЫБРАТЬ Д.Клиент.Наименование, Д.Сумма, Д.Проведен, Д.Номер ИЗ Документ.Заказ КАК Д"), "Анна 100 Да 0000001");
    assert_eq!(q(&b, "ВЫБРАТЬ С.Название, С.Количество ИЗ Документ.Заказ.Строки КАК С"), "Стол 1,5");
    assert_eq!(q(&b, "ВЫБРАТЬ С.Заказ.Сумма, С.Состояние ИЗ РегистрСведений.СостоянияЗаказов КАК С"), "100 Принят");
    assert_eq!(q(&b, "ВЫБРАТЬ Н.Клиент.Наименование, Н.Ключ, Н.Значение ИЗ РегистрСведений.Настройки КАК Н"), "Анна цвет синий");
    assert_eq!(q(&b, "ВЫБРАТЬ У.Код, У.НомерОтправленного, У.НомерПринятого ИЗ ПланОбмена.Филиалы КАК У ГДЕ НЕ У.ЭтотУзел"), "A 0 1");
    // what came from A is not registered for A again; the same objects have the same references in both bases
    assert_eq!(q(&b, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И"), "0");
    assert_eq!(q(&a, "ВЫБРАТЬ К.Ссылка ИЗ Справочник.Клиенты КАК К ГДЕ К.Наименование = \"Анна\""), q(&b, "ВЫБРАТЬ К.Ссылка ИЗ Справочник.Клиенты КАК К ГДЕ К.Наименование = \"Анна\""));
    // a message that was taken is not taken twice
    assert!(text(&b, "Повтор", vec![s(&m1)]).contains("уже принималось"));
    // B changes a client and deletes another; the answer confirms message 1, A takes it
    call(&b, "Клиент", vec![s("Вера")]);
    call(&b, "УдалитьКлиента", vec![s("Борис")]);
    let m2 = text(&b, "Выгрузить", vec![s("A")]);
    assert!(m2.contains("<MessageNo>1</MessageNo><ReceivedNo>1</ReceivedNo>") && m2.contains("<ObjectDeletion xmlns=\"http://v8.1c.ru/8.1/data/enterprise\""), "{m2}");
    assert_eq!(text(&a, "Загрузить", vec![s(&m2)]), "2 от B №1 принято 1");
    assert_eq!(q(&a, "ВЫБРАТЬ К.Наименование КАК Н ИЗ Справочник.Клиенты КАК К УПОРЯДОЧИТЬ ПО Н"), "Анна; Вера");
    assert_eq!(q(&a, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Клиенты.Изменения КАК И"), "0");
    assert_eq!(q(&a, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Константа.Валюта.Изменения КАК И"), "0");
    // nothing new: an empty message
    assert_eq!(text(&a, "Выгрузить", vec![s("B")]).contains("<Body/>"), true);
}

#[test]
fn xml_is_written_and_read() {
    let i = base();
    assert_eq!(text(&i, "ПроXML", vec![]), "<?xml version=\"1.0\" encoding=\"UTF-8\"?><a xmlns=\"urn:x\" n=\"1 &lt; 2\"><b>т&amp;т</b><c/></a>|?<a:1 < 2:1<b::0=т&т><c::0>>");
    assert_eq!(text(&i, "ПроЗначения", vec![]), "6 текст 12,5 02.01.2026 3:04:05 Нет Да Да|Иван 3|7 строка|Да Да|КонецЭлемента");
}
