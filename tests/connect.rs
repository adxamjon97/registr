//! `ПакетProtobuf`, `КлиентConnect`, `ВызовConnect`: bytes of protobuf as its documentation has them, calls of our own server by our own client, and by hands that write bad requests.
mod wire;
use andoza::bsl_text;
use registr::service::{Limits, Server};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use wire::{base, fails, is, Base};

/// Text of a module that makes the package `П` of this .proto.
fn pack(body: &str) -> String { format!("П = Новый ПакетProtobuf(\"syntax = \"\"proto3\"\";\n{}\"); ", body.replace('"', "\"\"").replace('\n', "\n|")).replace("\"proto3\"\";\n", "\"proto3\"\";\n|") }
const HEX: &str = "Р = ПолучитьHexСтрокуИзДвоичныхДанных(П.Записать(";

#[test]
fn bytes_are_those_of_the_documentation() {
    let b = base();
    let i = b.open("Администратор");
    let p = pack("message Test1 { int32 a = 1; } message Test2 { string b = 2; } message Test3 { Test1 c = 3; } message Test4 { string d = 4; repeated int32 e = 5 [packed = false]; } message Test5 { repeated int32 f = 6; } message N { int64 n = 1; sint64 z = 2; uint64 u = 3; map<string, int32> g = 7; double d = 8; float f = 9; }");
    for (m, v, want) in [
        ("Test1", "\"a\", 150", "089601"), ("Test2", "\"b\", \"testing\"", "120774657374696E67"), ("Test3", "\"c\", Новый Структура(\"a\", 150)", "1A03089601"),
        ("Test4", "\"d, e\", \"hello\", Ч(\"1,2,3\")", "220568656C6C6F280128022803"), ("Test5", "\"f\", Ч(\"3,270,86942\")", "3206038E029EA705"),
        ("N", "\"n\", -2", "08FEFFFFFFFFFFFFFFFF01"), ("N", "\"z\", -2", "1003"), ("N", "\"z\", 2147483647", "10FEFFFFFF0F"), ("N", "\"z\", -2147483648", "10FFFFFFFF0F"), ("N", "\"d\", 1.5", "41000000000000F83F"), ("N", "\"f\", 0.1", "4DCDCCCC3D"),
        ("N", "\"g\", Новый Структура(\"x\", 5)", "3A050A01781005"), ("N", "\"n, u\", 0, 0", ""),
    ] {
        let v = v.replace("Ч(\"1,2,3\")", "М").replace("Ч(\"3,270,86942\")", "М2");
        is(&i, &format!("{p}М = Новый Массив; М.Добавить(1); М.Добавить(2); М.Добавить(3); М2 = Новый Массив; М2.Добавить(3); М2.Добавить(270); М2.Добавить(86942); {HEX}\"{m}\", Новый Структура({v})));"), want);
        if m == "Test1" { is(&i, &format!("{p}Р = П.Прочитать(\"Test1\", ПолучитьДвоичныеДанныеИзHexСтроки(\"{want}\")).a;"), "150") }
    }
    // packed or not, a reader takes both; the last value counts; what is not known is passed over
    is(&i, &format!("{p}Х = П.Прочитать(\"Test5\", ПолучитьДвоичныеДанныеИзHexСтроки(\"30033206038E029EA7053001\")).f; Р = \"\" + Х.Количество() + \"|\" + Х[0] + \"|\" + Х[3] + \"|\" + Х[4];"), "5|3|86942|1");
    is(&i, &format!("{p}Р = П.Прочитать(\"Test1\", ПолучитьДвоичныеДанныеИзHexСтроки(\"08011207746573740102032D0000000008960118017A0100\")).a;"), "150");
    is(&i, &format!("{p}Х = П.Прочитать(\"N\", ПолучитьДвоичныеДанныеИзHexСтроки(\"\")); Р = \"\" + Х.n + Х.g.Количество() + ТипЗнч(Х.g);"), "00Соответствие");
}
const RICH: &str = r#"package shop.v1;
import "google/protobuf/timestamp.proto"; import "google/protobuf/duration.proto"; import "google/protobuf/wrappers.proto";
option java_package = "x"; // a comment
message Item { string name = 1 [json_name = "title", deprecated = true]; int64 big_id = 2; uint64 most = 3; Kind kind = 4; repeated Item parts = 5; map<int32, Item> by_num = 6;
  oneof price { double real = 7; string text = 8; Inner inner = 9; } optional int32 rest = 10; google.protobuf.Timestamp made = 11; google.protobuf.Duration life = 12; google.protobuf.Int64Value maybe = 13; bytes raw = 14; bool ok = 15;
  message Inner { .shop.v1.Item.Inner next = 1; Kind kind = 2; enum Kind { ZERO = 0; ONE = 1; } } reserved 20, 30 to max; reserved "old"; }
/* and one more */ enum Kind { KIND_UNKNOWN = 0; KIND_GOOD = 1; KIND_BAD = -1; }"#;
#[test]
fn values_come_back_as_they_were() {
    let b = base();
    let i = b.open("Администратор");
    let p = pack(RICH);
    let back = "Х = П.Прочитать(\"shop.v1.Item\", П.Записать(\"shop.v1.Item\", Т)); ";
    is(&i, &format!("{p}Т = Новый Структура(\"name, big_id, most, kind\", \"Ёж\", -9223372036854775808, 18446744073709551615, \"KIND_BAD\"); {back}Р = Х.name + Формат(Х.big_id, \"ЧГ=\") + \"|\" + Формат(Х.most, \"ЧГ=\") + Х.kind + Х.parts.Количество() + (Х.rest = Неопределено) + (Х.real = Неопределено) + (Х.made = Неопределено) + (Х.maybe = Неопределено) + Х.ok;"), "Ёж-9223372036854775808|18446744073709551615KIND_BAD0ДаДаДаДаНет");
    is(&i, &format!("{p}В = Новый Структура(\"kind\", \"ONE\"); Т = Новый Структура(\"title, inner, rest, made, life, maybe, raw\", \"а\", Новый Структура(\"next\", В), 0, '20261226101500', 1.5, 0, ПолучитьДвоичныеДанныеИзСтроки(\"аб\")); {back}Р = Х.name + Х.inner.next.kind + Х.inner.kind + Х.rest + Х.made + Х.life + Х.maybe + Х.raw;"), "аONEZERO026.12.2026 10:15:001,50D0 B0 D0 B1");
    is(&i, &format!("{p}Д = Новый Соответствие; Д[-3] = Новый Структура(\"name\", \"в\"); М = Новый Массив; М.Добавить(Новый Структура); М.Добавить(Новый Структура(\"kind\", 7)); Т = Новый Соответствие; Т[\"by_num\"] = Д; Т[\"parts\"] = Новый ФиксированныйМассив(М); Т[\"real\"] = 0; {back}Р = Х.by_num[-3].name + Х.parts.Количество() + Х.parts[1].kind + Х.real; Т = Х; {back}Р = Р + Х.by_num[-3].name;"), "в270в");
    is(&i, &format!("{p}Т = Новый Структура(\"made, real\", Дата(1, 1, 1), \"NaN\"); {back}Р = \"\" + (Х.made = Дата(1, 1, 1)) + Х.real;"), "ДаNaN");
    // the largest and the smallest numbers with a point that a Число holds
    is(&i, &format!("{p}Т = Новый Структура(\"real\", 0.1); {back}Р = \"\" + (Х.real = 0.1); Т = Новый Структура(\"real\", 1234567.8912345); {back}Р = Р + (Х.real = 1234567.8912345);"), "ДаДа");
    // 1e-300 is as good as nothing, 1e300 is refused
    is(&i, &format!("{p}Р = П.Прочитать(\"shop.v1.Item\", ПолучитьДвоичныеДанныеИзHexСтроки(\"3959F3F8C21F6EA501\")).real;"), "0");
    fails(&i, &format!("{p}П.Прочитать(\"shop.v1.Item\", ПолучитьДвоичныеДанныеИзHexСтроки(\"399C7500883CE4377E\"));"), "вне границ");
    for (v, with) in [("\"big_id\", 9223372036854775808", "int64"), ("\"big_id\", 1.5", "«big_id»"), ("\"most\", -1", "uint64"), ("\"rest\", 2147483648", "int32"), ("\"nope\", 1", "нет поля «nope»"), ("\"name\", 5", "Строка"), ("\"kind\", \"NO\"", "нет значения «NO»"), ("\"real, text\", 1, \"2\"", "oneof"), ("\"name, title\", \"а\", \"б\"", "дважды"), ("\"parts\", 1", "Массив"), ("\"inner\", Новый Структура(\"next\", 5)", "поле «inner»: поле «next»"), ("\"life\", 0.0000000001", "наносекунды"), ("\"ok\", \"да\"", "Булево")] {
        fails(&i, &format!("{p}П.Записать(\"shop.v1.Item\", Новый Структура({v}));"), with);
    }
    fails(&i, &format!("{p}Т = Новый Структура(\"parts\", Новый Массив); Т.parts.Добавить(Т); П.Записать(\"shop.v1.Item\", Т);"), "содержит само себя");
    fails(&i, &format!("{p}П.Записать(\"Item\", Новый Структура);"), "нет в описании");
    for (hex, with) in [("08", "кончились"), ("0AFFFFFFFF0F", "кончились"), ("0A02C328", "UTF-8"), ("10FFFFFFFFFFFFFFFFFF7F", "64"), ("0001", "номер"), ("07", ""), ("39FFFFFFFFFFFFEF7F", "вне границ"), ("0C", "групп")] {
        fails(&i, &format!("{p}П.Прочитать(\"shop.v1.Item\", ПолучитьДвоичныеДанныеИзHexСтроки(\"{hex}\"));"), with);
    }
}
#[test]
fn texts_import_each_other_and_say_what_is_wrong() {
    let b = base();
    let i = b.open("Администратор");
    is(&i, "С = Новый Соответствие; С[\"b/base.proto\"] = \"syntax = 'proto3'; package b; message M { int32 x = 1; }\"; С[\"a.proto\"] = \"syntax = 'proto3'; import 'b/base.proto'; message A { b.M m = 1; }\"; П = Новый ПакетProtobuf(С); Р = П.Прочитать(\"A\", П.Записать(\"A\", Новый Структура(\"m\", Новый Структура(\"x\", 5)))).m.x;", "5");
    std::fs::create_dir_all(b.dir.join("p/b")).unwrap();
    std::fs::write(b.dir.join("p/a.proto"), "syntax = \"proto3\"; import \"b/base.proto\"; message A { b.M m = 1; }").unwrap();
    std::fs::write(b.dir.join("p/b/base.proto"), "syntax = \"proto3\"; package b; message M { int32 x = 1; }").unwrap();
    is(&i, &format!("П = Новый ProtobufPackage(\"{}\"); Р = П.Read(\"A\", П.Write(\"A\", Новый Структура(\"m\", Новый Структура(\"x\", 5)))).m.x;", b.file("p/a.proto")), "5");
    for (text, with) in [("message A { b.M m = 1; }", "«b.M» не найден"), ("import 'x.proto'; message A { X m = 1; }", "x.proto"), ("message A { int32 a = 1; int32 b = 1; }", "занят дважды"), ("message A { int32 a = 0; }", "номер"), ("message A { int32 a = 19500; }", "номер"), ("message A { int32 a = 1; int32 A = 2; }", "не различаются"), ("message A {\n|int32 a 1; }", "строка 2"), ("message A { map<double, int32> a = 1; }", "ключ"), ("message A { required int32 a = 1; }", "proto2"), ("enum E { A = 1; }", "первое"), ("message A {", "«}»"), ("message A {} message A {}", "дважды"), ("message A { google.protobuf.Any a = 1; }", "не поддерживается"), ("/* ", "комментарий")] {
        fails(&i, &format!("П = Новый ПакетProtobuf(\"syntax = 'proto3'; {text}\");"), with);
    }
    fails(&i, "П = Новый ПакетProtobuf(\"syntax = 'proto2'; message A {}\");", "proto3");
    fails(&i, "П = Новый ПакетProtobuf(\"message A {}\");", "syntax");
}

const PROTO: &str = r#"package shop.v1;
service Shop { rpc Find(FindRequest) returns (Item) { option idempotency_level = NO_SIDE_EFFECTS; } rpc Watch(FindRequest) returns (stream Item); rpc Load(stream FindRequest) returns (Item); rpc Talk(stream FindRequest) returns (stream Item); rpc Other(FindRequest) returns (Item); }
message FindRequest { int64 id = 1; string what = 2; }
message Item { int64 id = 1; string name = 2; repeated string tags = 3; }"#;
const XML: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><HTTPService><Properties><Name>Вызовы</Name><RootURL>rpc</RootURL><ReuseSessions>DontUse</ReuseSessions></Properties><ChildObjects>
<URLTemplate><Properties><Name>Все</Name><Template>/*</Template></Properties><ChildObjects><Method><Properties><Name>Вызвать</Name><HTTPMethod>POST</HTTPMethod><Handler>Вызвать</Handler></Properties></Method></ChildObjects></URLTemplate>
</ChildObjects></HTTPService></MetaDataObject>"#;
const MODULE: &str = bsl_text!(
    r#"
    |
    |Функция Вызвать(Запрос)
    |  ПАКЕТ
    |  Вызов = Новый ВызовConnect(Запрос, П);
    |  Если Вызов.Отказ <> Неопределено Тогда Возврат Вызов.Отказ; КонецЕсли;
    |  Если Вызов.Метод = "shop.v1.Shop/Watch" Тогда
    |    Если Вызов.Значение.what = "no" Тогда Возврат Вызов.Ошибка("not_found", "Нет: 5%"); КонецЕсли;
    |    М = Новый Массив; Для Н = 1 По Вызов.Значение.id Цикл М.Добавить(Новый Структура("id, name", Н, Вызов.Значение.what)); КонецЦикла;
    |    Возврат Вызов.Ответить(М);
    |  ИначеЕсли Вызов.Метод = "shop.v1.Shop/Load" Тогда
    |    С = 0; Для Каждого Х Из Вызов.Значение Цикл С = С + Х.id; КонецЦикла;
    |    Возврат Вызов.Ответить(Новый Структура("id, name", С, Строка(Вызов.Значение.Количество())));
    |  ИначеЕсли Вызов.Метод = "shop.v1.Shop/Talk" Тогда
    |    М = Новый Массив; Для Каждого Х Из Вызов.Значение Цикл М.Добавить(Новый Структура("id", Х.id * 2)); КонецЦикла;
    |    Возврат Вызов.Ответить(М);
    |  КонецЕсли;
    |  Если Вызов.Метод <> "shop.v1.Shop/Find" Тогда Возврат Вызов.Ошибка("unimplemented", "Не сделано"); КонецЕсли;
    |  Что = Вызов.Значение.what;
    |  Если Что = "no" Тогда
    |    Возврат Вызов.Ошибка("not_found", "Товара «" + Вызов.Значение.id + "» нет");
    |  ИначеЕсли Что = "fault" Тогда
    |    ВызватьИсключение "Тайна модуля";
    |  ИначеЕсли Что = "slow" Тогда
    |    Начало = ТекущаяУниверсальнаяДатаВМиллисекундах();
    |    Пока ТекущаяУниверсальнаяДатаВМиллисекундах() - Начало < 1200 Цикл КонецЦикла;
    |  КонецЕсли;
    |  Метки = Новый Массив; Метки.Добавить(ИмяПользователя()); Метки.Добавить(Запрос.Заголовки["Content-Type"]);
    |  Возврат Вызов.Ответить(Новый Структура("id, name, tags", Вызов.Значение.id, "Кольцо «" + Что + "»", Метки));
    |КонецФункции
    |
    "#
);
fn served() -> (Base, Server) {
    let b = base();
    let d = b.dir.join("HTTPServices");
    std::fs::create_dir_all(d.join("Вызовы/Ext")).unwrap();
    std::fs::write(d.join("Вызовы.xml"), XML).unwrap();
    std::fs::write(d.join("Вызовы/Ext/Module.bsl"), MODULE.replace("ПАКЕТ", &pack(PROTO))).unwrap();
    registr::interp::Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Limits { workers: 2, body: 100_000, ..Default::default() }).unwrap();
    (b, s)
}
fn basic(who: &str) -> String { registr::picture::base64(who.as_bytes()) }
fn client(at: &str, more: &str) -> String { format!("{}К = Новый КлиентConnect(\"{at}\", П{more}); К.Заголовки[\"Authorization\"] = \"Basic {}\"; ", pack(PROTO), basic("Администратор:Пароль1")) }
const CODE: &str = "Исключение О = ИнформацияОбОшибке(); Р = О.Код + \"|\" + СтрЗаменить(О.Описание, \" (Вызвать)\", \"\"); КонецПопытки;";

#[test]
fn a_client_calls_our_server() {
    let (b, s) = served();
    let i = b.open("Администратор");
    let to = client(&format!("http://{}/hs/rpc/", s.address()), "");
    for (json, kind) in [("Ложь", "application/proto"), ("Истина", "application/json")] {
        // more than a double holds
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Х = К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 9007199254740993, \"а\"\"б\")); Р = Формат(Х.id, \"ЧГ=\") + Х.name + Х.tags[0] + Х.tags[1];"), &format!("9007199254740993Кольцо «а\"б»Администратор{kind}"));
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5, \"no\")); {CODE}"), "not_found|Connect, shop.v1.Shop/Find: not_found: Товара «5» нет");
        // a fault of the module tells nothing to a stranger
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"fault\")); {CODE}"), "unknown|Connect, shop.v1.Shop/Find: unknown: код HTTP 500");
        let t = Instant::now();
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"slow\"), 0.3); {CODE}"), "deadline_exceeded|Connect, shop.v1.Shop/Find: deadline_exceeded: время ожидания истекло");
        assert!(t.elapsed() < Duration::from_millis(1100), "{:?}", t.elapsed());
    }
    // one connection serves many calls
    is(&i, &format!("{to}Р = 0; Для Н = 1 По 20 Цикл Р = Р + К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)).id; КонецЦикла;"), "210");
    is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Other\", Новый Структура); {CODE}"), "unimplemented|Connect, shop.v1.Shop/Other: unimplemented: Не сделано");
    is(&i, &format!("{to}К.Заголовки.Очистить(); Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); {CODE}"), "unauthenticated|Connect, shop.v1.Shop/Find: unauthenticated: код HTTP 401");
    // the role of a storekeeper does not open the service
    is(&i, &format!("{to}К.Заголовки[\"Authorization\"] = \"Basic {}\"; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); {CODE}", basic("Кладовщик:")), "permission_denied|Connect, shop.v1.Shop/Find: permission_denied: код HTTP 403");
    // the limit of the server holds
    is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", СтрСоединить(Новый Массив(200000), \"я\"))); {CODE} Р = СтрНайти(Р, \"413\") > 0;"), "Да");
    // streams: where the text says so, a value is an array
    let sum = "Р = Строка(М.Количество()) + \"|\"; Для Каждого Х Из М Цикл Р = Р + Х.id + Х.name + \" \"; КонецЦикла;";
    for json in ["Ложь", "Истина"] {
        let to = format!("{to}К.ИспользоватьJSON = {json}; ");
        is(&i, &format!("{to}М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 3, \"ш\")); {sum}"), "3|1ш 2ш 3ш ");
        is(&i, &format!("{to}М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура); {sum}"), "0|");
        is(&i, &format!("{to}М = Новый Массив; Для Н = 1 По 1000 Цикл М.Добавить(Новый Структура(\"id\", Н)); КонецЦикла; Х = К.Вызвать(\"shop.v1.Shop/Load\", М); Р = Формат(Х.id, \"ЧГ=\") + \"|\" + СтрЗаменить(Х.name, Символы.НПП, \"\"); М = К.Вызвать(\"shop.v1.Shop/Talk\", М); Р = Р + \"|\" + Формат(М[999].id, \"ЧГ=\");"), "500500|1000|2000");
        is(&i, &format!("{to}Х = К.Вызвать(\"shop.v1.Shop/Load\", Новый Массив); Р = Х.name;"), "0");
        is(&i, &format!("{to}Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"what\", \"no\")); {CODE}"), "not_found|Connect, shop.v1.Shop/Watch: not_found: Нет: 5%");
    }
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Load\", Новый Структура);"), "нужен массив");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 5, Новый ОписаниеОповещения(\"А\", Тест));"), "обработчик не нужен");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура, 5, \"А\");"), "ОписаниеОповещения");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Nope\", Новый Структура);"), "нет в пакете");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"nope\", 1));"), "нет поля");
    fails(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 0);"), "таймаут");
}
fn send(s: &Server, line: &str, fields: &str, body: &[u8]) -> (u16, String, String) {
    let mut c = TcpStream::connect(s.address()).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    c.write_all(&[format!("{line} HTTP/1.1\r\nHost: {}\r\nAuthorization: Basic {}\r\n{fields}Content-Length: {}\r\nConnection: close\r\n\r\n", s.address(), basic("Администратор:Пароль1"), body.len()).as_bytes(), body].concat()).unwrap();
    let mut b = vec![];
    let _ = c.read_to_end(&mut b);
    let t = String::from_utf8_lossy(&b);
    let (h, b) = t.split_once("\r\n\r\n").unwrap();
    (h.split(' ').nth(1).unwrap().parse().unwrap(), h.into(), b.into())
}
#[test]
fn bad_requests_get_answers_of_the_protocol() {
    let (_b, s) = served();
    let json = "content-type: application/json; charset=utf-8\r\n";
    let find = "POST /hs/rpc/shop.v1.Shop/Find";
    // a client that is not ours: unknown fields, a number in place of a text, no version
    let r = send(&s, find, json, r#"{"id": 7, "what": "x", "more": [1, {}]}"#.as_bytes());
    assert_eq!((r.0, &*r.2), (200, r#"{"id":"7","name":"Кольцо «x»","tags":["Администратор","application/json; charset=utf-8"]}"#));
    assert!(r.1.contains("Content-Type: application/json"), "{}", r.1);
    for (line, fields, body, code, want) in [
        (find, "Content-Type: application/json\r\n", &b"{"[..], 400, "\"code\":\"invalid_argument\""), (find, "Content-Type: application/json\r\n", b"", 400, "invalid_argument"), (find, "Content-Type: application/proto\r\n", b"\x08", 400, "invalid_argument"), (find, "Content-Type: application/json\r\n", b"\xff\xfe", 400, "invalid_argument"),
        (find, "Content-Type: application/json\r\n", br#"{"id":"9223372036854775808"}"#, 400, "int64"),
        (find, "Content-Type: application/json\r\nConnect-Protocol-Version: 2\r\n", b"{}", 400, "invalid_argument"), (find, "Content-Type: application/json\r\nConnect-Timeout-Ms: 12345678901\r\n", b"{}", 400, "invalid_argument"), (find, "Content-Type: application/json\r\nConnect-Timeout-Ms: -1\r\n", b"{}", 400, "invalid_argument"),
        (find, "Content-Type: application/json\r\nConnect-Timeout-Ms: 200\r\n", br#"{"what":"slow"}"#, 504, "deadline_exceeded"), (find, "Content-Type: application/json\r\nContent-Encoding: gzip\r\n", b"{}", 501, "unimplemented"),
        (find, "Content-Type: application/connect+json\r\n", b"\0\0\0\0\x02{}", 200, "не потоковый"), ("POST /hs/rpc/shop.v1.Shop/Load", "Content-Type: application/connect+json\r\n", b"\0\0\0\0\x09{}", 200, "invalid_argument"), ("POST /hs/rpc/shop.v1.Shop/Load", "Content-Type: application/connect+json\r\nConnect-Content-Encoding: gzip\r\n", b"", 200, "unimplemented"), ("POST /hs/rpc/shop.v1.Shop/Watch", "Content-Type: application/connect+json\r\n", b"\0\0\0\0\x0a{\"id\":\"1\"}", 200, "\u{2}\0\0\0\u{2}{}"), (find, "Content-Type: application/grpc\r\n", b"", 415, "gRPC"), (find, "", b"{}", 415, "application/json"),
        ("POST /hs/rpc/shop.v1.Shop/Watch", "Content-Type: application/json\r\n", b"{}", 501, "потоковый"), ("POST /hs/rpc/shop.v1.Shop/find", "Content-Type: application/json\r\n", b"{}", 501, "unimplemented"), ("POST /hs/rpc/x", "Content-Type: application/json\r\n", b"{}", 501, "unimplemented"), ("GET /hs/rpc/shop.v1.Shop/Find", "", b"", 405, "Method"),
    ] {
        let r = send(&s, line, fields, body);
        assert_eq!(r.0, code, "{line} {fields} {r:?}");
        assert!(r.2.contains(want), "{line} {fields} {r:?}");
    }
    assert!(send(&s, find, "Content-Type: text/plain\r\n", b"").1.contains("Accept-Post: application/json, application/proto"));
}
/// A server that answers once with these bytes, or never.
fn stub(answer: &'static str) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    std::thread::spawn(move || { let (mut c, _) = l.accept().unwrap(); let mut b = [0; 4096]; let n = c.read(&mut b).unwrap(); let t = String::from_utf8_lossy(&b[..n]).into_owned(); if answer.is_empty() { std::thread::sleep(Duration::from_secs(3)) } let _ = c.write_all(answer.replace("ECHO", &t.lines().filter(|l| l.starts_with("Authorization") || l.starts_with("Connect")).map(|l| l.replace('"', "")).collect::<Vec<_>>().join(";")).as_bytes()); });
    format!("http://{at}")
}
#[test]
fn a_client_believes_no_server() {
    let b = base();
    let i = b.open("Администратор");
    let ask = |answer: &'static str, more: &str| format!("{}Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура, 0.5); Р = \"взято\"; {CODE}", client(&stub(answer), more));
    for (answer, want) in [
        ("HTTP/1.1 400 X\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"code\":\"resource_exhausted\",\"message\":\"ECHO\",\"details\":[{\"type\":\"a.B\",\"value\":\"AA\"}]}", "resource_exhausted|"), ("HTTP/1.1 503 X\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"code\":\"own\"}", "unavailable|"),
        ("HTTP/1.1 502 X\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html>", "unavailable|"), ("HTTP/1.1 302 X\r\nLocation: http://example.ru/\r\nConnection: close\r\n\r\n", "unknown|"), ("HTTP/1.1 200 X\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html>", "unknown|"),
        ("HTTP/1.1 200 X\r\nContent-Type: application/proto\r\nConnection: close\r\n\r\n\x12\x7f", "internal|"), ("nonsense\r\n\r\n", "unavailable|"), ("", "deadline_exceeded|"),
    ] { let r = wire::run(&i, &ask(answer, "")).unwrap(); assert!(r.starts_with(want), "{answer}\n{r}") }
    let r = wire::run(&i, &ask("HTTP/1.1 401 X\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"code\":\"unauthenticated\",\"message\":\"ECHO\"}", ", \"abc.def\"")).unwrap();
    assert!(r.contains("Authorization: Bearer abc.def") && !r.contains("Basic") && r.contains("Connect-Protocol-Version: 1") && r.contains("Connect-Timeout-Ms: 500"), "{r}");
    let p = pack(PROTO);
    fails(&i, &format!("{p}К = Новый КлиентConnect(\"http://example.ru\", П);"), "без шифрования");
    fails(&i, &format!("{p}К = Новый КлиентConnect(\"https://example.ru\", П, \"a b\");"), "токен");
    fails(&i, "К = Новый КлиентConnect(\"https://example.ru\", 5);", "ПакетProtobuf");
}
/// `cargo test --release --test connect -- --ignored --nocapture`
#[test]
#[ignore]
fn speed_of_calls() {
    let (b, s) = served();
    let i = b.open("Администратор");
    let ms = "Т0 = ТекущаяУниверсальнаяДатаВМиллисекундах(); ";
    let to = client(&format!("http://{}/hs/rpc", s.address()), "");
    let p = pack("message L { repeated I l = 1; } message I { int64 id = 1; string name = 2; double price = 3; bool ok = 4; }");
    println!("{}", wire::run(&i, &format!("{to}К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура); {ms}Для Н = 1 По 1000 Цикл К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id\", Н)); КонецЦикла; Р = \"1000 вызовов, мс: \" + (ТекущаяУниверсальнаяДатаВМиллисекундах() - Т0);")).unwrap());
    println!("{}", wire::run(&i, &format!("{p}М = Новый Массив; Для Н = 1 По 100000 Цикл М.Добавить(Новый Структура(\"id, name, price, ok\", Н, \"Товар номер \" + Н, Н / 100, Истина)); КонецЦикла; {ms}Д = П.Записать(\"L\", Новый Структура(\"l\", М)); Т1 = ТекущаяУниверсальнаяДатаВМиллисекундах(); Х = П.Прочитать(\"L\", Д); Р = \"100000 строк, байтов \" + Д.Размер() + \", запись мс \" + (Т1 - Т0) + \", чтение мс \" + (ТекущаяУниверсальнаяДатаВМиллисекундах() - Т1);")).unwrap());
}

/// Our client and server against the official library, see `tests/connect_js/other.mjs`.
#[test]
#[ignore]
fn the_official_library_understands_us() {
    use std::io::BufRead;
    let dir = std::env::var("REGISTR_CONNECT_JS").expect("REGISTR_CONNECT_JS");
    let (b, s) = served();
    std::fs::write(b.dir.join("shop.proto"), format!("syntax = \"proto3\";\n{PROTO}\n")).unwrap();
    let node = |more: &[&str]| { let mut c = std::process::Command::new("node"); c.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/connect_js/other.mjs")).arg(&dir).arg(b.dir.join("shop.proto")).args(more).stderr(std::process::Stdio::inherit()); c };
    let o = node(&[&format!("http://{}/hs/rpc", s.address()), &format!("Basic {}", basic("Администратор:Пароль1"))]).output().unwrap();
    let one = "9007199254740993 Кольцо «Ş» 2\nNotFound: Товара «5» нет\nUnimplemented: Не сделано\nUnknown: HTTP 500\nDeadlineExceeded: the operation timed out\n1ш 2ш 3ш|6 3|NotFound: Нет: 5%|2 4 6\n";
    assert_eq!(String::from_utf8(o.stdout).unwrap(), one.repeat(2) + &one.replace("HTTP 500", "Internal server error. See the event journal").repeat(2));
    let mut other = node(&[]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut port = String::new();
    std::io::BufReader::new(other.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let i = b.open("Администратор");
    let to = ["connect", "grpc"].iter().zip(port.split_whitespace()).map(|(p, port)| format!("{}К.Протокол = \"{p}\"; ", client(&format!("http://127.0.0.1:{port}"), ""))).collect::<Vec<_>>();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| for (to, json) in to.iter().flat_map(|t| [(t, "Ложь"), (t, "Истина")]) {
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Х = К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 9007199254740993, \"Ş\")); Р = Формат(Х.id, \"ЧГ=\") + Х.name + Х.tags[1];"), "9007199254740993«Ş»b");
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"id, what\", 5, \"no\")); {CODE}"), &format!("not_found|{}, shop.v1.Shop/Find: not_found: нет 5", if to.contains("\"grpc\"") { "gRPC" } else { "Connect" }));
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Other\", Новый Структура); {CODE} Р = Лев(Р, 13);"), "unimplemented");
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; Попытка К.Вызвать(\"shop.v1.Shop/Find\", Новый Структура(\"what\", \"slow\"), 0.3); {CODE} Р = Лев(Р, 17);"), "deadline_exceeded");
        is(&i, &format!("{to}К.ИспользоватьJSON = {json}; М = К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 3, \"ш\")); Р = \"\"; Для Каждого Х Из М Цикл Р = Р + Х.id + Х.name; КонецЦикла; Попытка К.Вызвать(\"shop.v1.Shop/Watch\", Новый Структура(\"id, what\", 2, \"no\")); Исключение Р = Р + ИнформацияОбОшибке().Код; КонецПопытки; З = Новый Массив; Для Каждого Х Из М Цикл З.Добавить(Новый Структура(\"id\", Х.id)); КонецЦикла; Р = Р + К.Вызвать(\"shop.v1.Shop/Load\", З).id;"), "1ш2ш3шnot_found6");
        if to.contains("\"grpc\"") { is(&i, &format!("{to}К.ИспользоватьJSON = {json}; М = Новый Массив; М.Добавить(Новый Структура(\"id\", 5)); М.Добавить(М[0]); М = К.Вызвать(\"shop.v1.Shop/Talk\", М); Р = \"\" + М[0].id + М[1].id;"), "1010") }
    }));
    let _ = other.kill(); let _ = other.wait();
    if let Err(x) = r { std::panic::resume_unwind(x) }
}
