//! The table of HTTP services, its check against a server that works, and the description for other programs.
mod wire;
use andoza::bsl_text;
use registr::jwt::J;
use registr::openapi::{call, check, denied, document, roles, rows, Asker, Call, Said};
use registr::service::Server;
use wire::base;

fn xml(all: &[(&str, &str, &str)]) -> String {
    let one = |(k, (template, method, handler)): (usize, &(&str, &str, &str))| format!("<URLTemplate><Properties><Name>Т{k}</Name><Template>{template}</Template></Properties><ChildObjects><Method><Properties><Name>М</Name><HTTPMethod>{method}</HTTPMethod><Handler>{handler}</Handler></Properties></Method></ChildObjects></URLTemplate>");
    format!(r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><HTTPService><Properties><Name>Обмен</Name><RootURL>api</RootURL><ReuseSessions>DontUse</ReuseSessions></Properties><ChildObjects>{}</ChildObjects></HTTPService></MetaDataObject>"#, all.iter().enumerate().map(one).collect::<String>())
}
const MODULE: &str = bsl_text!(
    r#"
    |// GET /hs/api/goods: товары по страницам.
    |Функция Товары(Запрос)
    |  Ответ = Новый HTTPСервисОтвет(200);
    |  Ответ.Заголовки.Вставить("Content-Type", "application/json");
    |  Ответ.УстановитьТелоИзСтроки("[{""id"": 5, ""page"": """ + Запрос.ПараметрыЗапроса["page"] + """}]");
    |  Возврат Ответ;
    |КонецФункции
    |Функция Товар(Запрос)
    |  Возврат Новый HTTPСервисОтвет(?(Запрос.ПараметрыURL["id"] = "5", 200, 404));
    |КонецФункции
    |Функция Записать(Запрос)
    |  ЗаписьТекста = Новый ЗаписьТекста("СЛЕД"); ЗаписьТекста.Записать("был"); ЗаписьТекста.Закрыть();
    |  Возврат Новый HTTPСервисОтвет(201);
    |КонецФункции
    |Функция Падает(Запрос)
    |  ВызватьИсключение "Тайна";
    |КонецФункции
    |Процедура Молчит(Запрос)
    |КонецПроцедуры
    |
    "#
);
#[test]
fn a_check_calls_what_only_reads() {
    let b = base();
    let d = b.dir.join("HTTPServices");
    std::fs::create_dir_all(d.join("Обмен/Ext")).unwrap();
    std::fs::write(d.join("Обмен.xml"), xml(&[("/goods", "GET", "Товары"), ("/goods/{id}", "GET", "Товар"), ("/goods", "POST", "Записать"), ("/bad", "GET", "Падает"), ("/quiet", "GET", "Молчит"), ("/goods/{x}", "GET", "Нет")])).unwrap();
    let trace = b.file("trace.txt");
    std::fs::write(d.join("Обмен/Ext/Module.bsl"), MODULE.replace("СЛЕД", &trace)).unwrap();
    let c = registr::meta::load(&b.dir).unwrap();
    let all = rows(&c).unwrap();
    let wrong: Vec<_> = all.iter().map(|r| r.wrong.join("; ")).collect();
    assert_eq!(wrong, ["", "", "", "", "Молчит это процедура, а нужна функция", "в модуле нет функции Нет; такой метод у такого адреса уже есть"]);
    assert_eq!((&*all[0].path, &*all[0].text, all[0].line), ("/hs/api/goods", "товары по страницам.", 2));

    registr::interp::Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    let s = Server::start(&b.open("Администратор"), "127.0.0.1:0", Default::default()).unwrap();
    let at = format!("http://{}", s.address());
    let ask = |password: &str, with: &[(&str, &str)]| check(&all, &Asker::new(&at, "Администратор", password, with.iter().map(|w| (w.0.into(), w.1.into())).collect()).unwrap());
    let (said, learned) = ask("Пароль1", &[]);
    assert!(matches!(said[0], Said::Answer { code: 200, .. }), "{said:?}");
    // there is no value for `id`, and `POST` would write: both are only known to the server
    assert_eq!(&said[1..3], [Said::Known, Said::Known]);
    assert!(matches!(said[3], Said::Answer { code: 500, .. }) && said[3].is_bad() && said[4].is_bad() && said[5].is_bad(), "{said:?}");
    assert!(!std::path::Path::new(&trace).exists(), "a check has started a module that writes");
    assert!(matches!(ask("Пароль1", &[("id", "7")]).0[1], Said::Answer { code: 404, .. }));
    assert!(ask("wrong", &[]).0.iter().all(Said::is_bad));

    let asker = |password: &str| Asker::new(&at, "Администратор", password, vec![]).unwrap();
    let by_hand = |row: usize, value: &str, body: &str| call(&all[row], &asker("Пароль1"), &Call { values: vec![value.into(); all[row].params.len()], body: body.into() });
    let page = by_hand(0, "2 & 3", "").unwrap();
    assert_eq!((page.code, page.text.contains(r#""page":"2 & 3""#)), (200, true), "the value of a query arrives whole: {}", page.text);
    assert_eq!(by_hand(1, "5", "").unwrap().code, 200, "the value stands in the address");
    assert_eq!(by_hand(1, "6", "").unwrap().code, 404, "the code of the module is shown as it is");
    assert!(by_hand(1, " ", "").is_err(), "an address without its value is not asked");
    assert_eq!(by_hand(2, "", "{}").unwrap().code, 201, "a call by hand may write");
    assert!(std::path::Path::new(&trace).exists(), "the module has written");
    assert_eq!(call(&all[0], &asker("чужой"), &Call::default()).unwrap().code, 401, "a wrong password: {}", denied());
    assert!(roles(&c.root, &all[0]).iter().all(|role| c.root.join("Roles").join(format!("{role}.xml")).exists()), "roles are of this configuration");

    let o = document(&c, &all, &at, &learned).unwrap();
    assert_eq!(J::read(&o.text()).unwrap(), o);
    let paths = o.get("paths").unwrap();
    let J::Map(p) = paths else { panic!() };
    assert_eq!(p.iter().map(|x| &*x.0).collect::<Vec<_>>(), ["/hs/api/goods", "/hs/api/goods/{id}", "/hs/api/bad"]);
    let get = p[0].1.get("get").unwrap();
    assert_eq!(get.str("summary"), Some("Товары по страницам"));
    assert_eq!(get.items("parameters")[0].str("name"), Some("page"));
    assert!(get.text().contains(r#""properties":{"id":{"type":"integer"},"page":{"type":"string"}}"#), "{}", get.text());
    assert!(p[0].1.get("post").unwrap().get("responses").unwrap().get("201").is_some());
}
