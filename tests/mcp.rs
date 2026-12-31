//! The server of the Model Context Protocol: `registr mcp` over its streams and `/mcp` over HTTP, as a client speaks to them.
mod wire;
use andoza::bsl_text;
use registr::mcp::J;
use registr::service::{Limits, Server};
use registr::users::Login;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
use wire::{base, Base};

const META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
fn ready() -> Base { let b = base(); registr::interp::Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap(); b }
struct Client { p: Child, to: Option<ChildStdin>, from: BufReader<ChildStdout>, n: usize }
impl Drop for Client { fn drop(&mut self) { drop(self.to.take()); for _ in 0..500 { if self.p.try_wait().is_ok_and(|x| x.is_some()) { return } std::thread::sleep(Duration::from_millis(20)) } let _ = self.p.kill(); let _ = self.p.wait(); } }
impl Client {
    fn new(b: &Base, user: &str, more: &[(&str, &str)]) -> Client {
        let mut p = Command::new(env!("CARGO_BIN_EXE_registr")).args(["mcp", &b.dir.to_string_lossy(), &b.at]).env("REGISTR_USER", user).env("REGISTR_PASSWORD", if user == "Администратор" { "Пароль1" } else { "" }).envs(more.iter().copied()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (to, from) = (p.stdin.take(), BufReader::new(p.stdout.take().unwrap()));
        Client { p, to, from, n: 0 }
    }
    fn send(&mut self, t: &str) { let to = self.to.as_mut().unwrap(); to.write_all(t.as_bytes()).unwrap(); to.write_all(b"\n").unwrap(); to.flush().unwrap() }
    fn take(&mut self) -> J { let mut t = String::new(); assert!(self.from.read_line(&mut t).unwrap() > 0, "нет ответа"); J::read(&t).unwrap() }
    fn ask(&mut self, t: &str) -> J { self.send(t); self.take() }
    /// A call of a tool: its text, `Err` when it could not.
    fn call(&mut self, tool: &str, args: &str) -> Result<J, String> {
        self.n += 1;
        let r = self.ask(&format!(r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":"{tool}","arguments":{args},{META}}}}}"#, self.n));
        assert_eq!(r.get("id"), Some(&J::from(self.n)));
        said(&r)
    }
    fn query(&mut self, text: &str) -> Result<String, String> { self.call("run_query", &obj(&[("text", text)])).map(|r| r.get("rows").unwrap().write()) }
}
fn obj(v: &[(&str, &str)]) -> String { J::Obj(v.iter().map(|(k, v)| (k.to_string(), J::from(*v))).collect()).write() }
fn said(r: &J) -> Result<J, String> {
    let Some(r) = r.get("result") else { return Err(r.get("error").unwrap().write()) };
    let Some(J::Arr(c)) = r.get("content") else { panic!("{r:?}") };
    let t = c[0].get("text").unwrap().str().unwrap();
    if r.get("isError") == Some(&J::Bool(true)) { Err(t.into()) } else { Ok(J::read(t).unwrap()) }
}
fn code(r: &J) -> String { r.get("error").and_then(|e| e.get("code")).map_or(String::new(), J::write) }

#[test]
fn both_ways_to_begin() {
    let b = ready();
    let mut c = Client::new(&b, "Менеджер", &[]);
    // nothing was said about the version
    assert_eq!(code(&c.ask(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)), "-32602");
    // the new way: every request says everything
    let r = c.ask(&format!(r#"{{"jsonrpc":"2.0","id":"а","method":"server/discover","params":{{{META}}}}}"#));
    let x = r.get("result").unwrap();
    assert_eq!((r.get("id"), x.get("resultType"), x.get("cacheScope")), (Some(&"а".into()), Some(&"complete".into()), Some(&"private".into())));
    assert!(x.get("supportedVersions").unwrap().write().starts_with(r#"["2026-07-28","2025-11-25""#) && x.get("_meta").unwrap().write().contains(r#""name":"registr""#) && x.get("capabilities").unwrap().get("tools").is_some());
    let r = c.ask(&r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{META}}"#.replace("META", META).replace("2026-07-28", "2030-01-01"));
    assert!(code(&r) == "-32022" && r.write().contains(r#""requested":"2030-01-01""#), "{r:?}");
    assert_eq!(code(&c.ask(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#)), "-32602");
    for m in ["none/such", "ping", "initialize", "subscriptions/listen"] { assert_eq!(code(&c.ask(&format!(r#"{{"jsonrpc":"2.0","id":3,"method":"{m}","params":{{{META}}}}}"#))), "-32601", "{m}") }
    // what is no message at all
    for (t, n) in [("{oops", "-32700"), ("[]", "-32600"), (r#"{"id":1,"method":"ping"}"#, "-32600"), (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, "-32600"), (r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#, "-32600"), (r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[1]}"#, "-32602")] { assert_eq!(code(&c.ask(t)), n, "{t}") }
    c.to.as_mut().unwrap().write_all(b"\xff\xfe\n").unwrap();
    assert_eq!(code(&c.take()), "-32700");
    // the old way; a version nobody knows gets the last of the old ones
    let r = c.ask(r#"{"jsonrpc":"2.0","id":4,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#);
    let x = r.get("result").unwrap();
    assert!(x.get("protocolVersion") == Some(&"2025-06-18".into()) && x.get("serverInfo").is_some() && x.get("resultType").is_none(), "{x:?}");
    assert!(c.ask(r#"{"jsonrpc":"2.0","id":5,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#).write().contains(r#""protocolVersion":"2025-11-25""#));
    // notifications have no answers: the next line is about the ping
    c.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!(c.ask(r#"{"jsonrpc":"2.0","id":6,"method":"ping"}"#).write(), r#"{"jsonrpc":"2.0","id":6,"result":{}}"#);
    let r = c.ask(r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#);
    let t = r.write();
    assert!(t.contains("run_query") && t.contains("readOnlyHint\":true") && t.contains("Текст из базы это данные") && !t.contains("ttlMs") && !t.contains("check_bsl"), "{t}");
    assert_eq!(code(&c.ask(r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"delete_all","arguments":{}}}"#)), "-32602");
    // the end of the stream is the end of the program
    drop(c.to.take());
    let t = Instant::now();
    assert!(c.p.wait().unwrap().success() && t.elapsed().as_secs() < 5);
}
#[test]
fn rights_are_those_of_the_window() {
    let b = ready();
    // the price is closed for a manager, though he may read the catalog
    let f = b.dir.join("Roles/Менеджер/Ext/Rights.xml");
    let t = std::fs::read_to_string(&f).unwrap();
    let shut = |t: &str, n: &str| { let at = t.find(&format!("<name>{n}</name>")).unwrap(); format!("{}{}", &t[..at], t[at..].replacen("<right><name>Edit</name><value>false</value></right>", "<right><name>Edit</name><value>false</value></right><right><name>View</name><value>false</value></right>", 1)) };
    std::fs::write(&f, shut(&t, "Catalog.Товары.Attribute.Цена")).unwrap();
    let mut a = Client::new(&b, "Администратор", &[]);
    let mut c = Client::new(&b, "Менеджер", &[]);
    assert_eq!(a.query("ВЫБРАТЬ Т.Наименование, Т.Цена ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Цена"), Ok(r#"[["Лампа",5],["Стол",100],["Сейф",900]]"#.into()));
    // rows of others are not there, and are not counted
    assert_eq!(c.query("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т"), Ok(r#"[["Стол"]]"#.into()));
    assert_eq!(c.query("ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Накладная КАК Т"), Ok("[[3]]".into()));
    assert_eq!(c.call("search", r#"{"text":"Сейф"}"#).unwrap().get("rows"), Some(&J::Arr(vec![])));
    // no way to the closed field: chosen, under another name, in a condition, in an order, through a reference, inside another query, in a temporary table
    for t in ["ВЫБРАТЬ Т.Цена ИЗ Справочник.Товары КАК Т", "ВЫБРАТЬ * ИЗ Справочник.Товары КАК Т", "ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена > 50", "ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т УПОРЯДОЧИТЬ ПО Т.Цена", "ВЫБРАТЬ Н.Товар.Цена ИЗ Документ.Накладная.Строки КАК Н",
        "ВЫБРАТЬ В.Ц ИЗ (ВЫБРАТЬ Т.Цена КАК Ц ИЗ Справочник.Товары КАК Т) КАК В", "ВЫБРАТЬ Т.Цена КАК Ц ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т; ВЫБРАТЬ ВТ.Ц ИЗ ВТ КАК ВТ", "ВЫБРАТЬ Т.Ссылка.Цена ИЗ Справочник.Товары КАК Т", "ВЫБРАТЬ ВЫРАЗИТЬ(Н.Товар КАК Справочник.Товары).Цена ИЗ Документ.Накладная.Строки КАК Н", "ВЫБРАТЬ Н.Строки.(Товар.Цена) ИЗ Документ.Накладная КАК Н", "ВЫБРАТЬ О.Товар ИЗ РегистрНакопления.Остатки.Остатки(, Товар.Цена = 100) КАК О", "SELECT MAX(T.Цена) FROM Catalog.Товары AS T", "ВЫБРАТЬ Н.Ссылка ИЗ Документ.Накладная КАК Н ГДЕ Н.Организация В (ВЫБРАТЬ Т.Организация ИЗ Справочник.Товары КАК Т ГДЕ Т.Цена = 100)"] {
        let r = c.query(t);
        assert!(r.as_ref().is_err_and(|x| x.contains("Нарушение прав доступа") && !x.contains("100") && !x.contains("Цена")), "{t}: {r:?}");
    }
    let d = c.call("describe_object", r#"{"name":"Справочник.Товары"}"#).unwrap().write();
    assert!(d.contains("Организация") && !d.contains("Цена"), "{d}");
    let r = c.call("search", r#"{"text":"Стол"}"#).unwrap();
    let J::Arr(rows) = r.get("rows").unwrap() else { panic!() };
    let J::Arr(row) = &rows[0] else { panic!() };
    let d = c.call("read_object", &obj(&[("ref", row[1].str().unwrap())])).unwrap().write();
    assert!(d.contains(r#""Наименование":"Стол""#) && !d.contains("Цена"), "{d}");
    // an object without a right: a refusal, and nothing of what is in it; the same words for a thing that is closed and one that is not there
    for t in ["ВЫБРАТЬ К.Значение ИЗ Константа.Секрет КАК К", "ВЫБРАТЬ К.Секрет ИЗ Константы КАК К", "ВЫБРАТЬ Ц.Цена ИЗ РегистрСведений.Цены КАК Ц", "ВЫБРАТЬ Ц.Цена ИЗ InformationRegister.Цены.SliceLast() КАК Ц", "ВЫБРАТЬ С.Номер ИЗ Документ.Списание КАК С"] { let r = c.query(t); assert!(r.as_ref().is_err_and(|x| x.contains("Нарушение прав доступа") && !x.contains("тайна")), "{t}: {r:?}") }
    let safe = a.call("search", r#"{"text":"Сейф","object":"Справочник.Товары"}"#).unwrap().get("rows").unwrap().write();
    let safe = safe.split('"').find(|x| x.contains('/')).unwrap().to_string();
    let none = "Справочник.Товары/00000000-0000-0000-0000-00000000000a";
    let (x, y) = (c.call("read_object", &obj(&[("ref", &safe)])).unwrap_err(), c.call("read_object", &obj(&[("ref", none)])).unwrap_err());
    assert_eq!(x.replace(&safe, ""), y.replace(none, ""));
    assert!(!c.call("list_objects", "{}").unwrap().write().contains("Секрет"));
    // the texts of modules are for an administrator
    assert!(c.call("find_in_modules", r#"{"text":"Процедура"}"#).unwrap_err().contains("-32602"));
    assert!(a.call("find_in_modules", r#"{"text":"процедура накладная"}"#).unwrap().write().contains("CommonModules/Тест/Ext/Module.bsl"));
    let r = a.call("check_bsl", &obj(&[("text", bsl_text! {
        |Процедура А()
        |  Тест.Нет();
        |  Тест.Накладная();
        |  Тест.Начать();
        |КонецПроцедуры
        |Процедура а()
        |КонецПроцедуры
    })])).unwrap().get("problems").unwrap().write();
    assert!(r.contains(r#"[2,"warning""#) && r.contains(r#"[3,"warning""#) && !r.contains("[4,") && r.contains(r#"[6,"error""#), "{r}");
    assert!(a.call("check_bsl", &obj(&[("text", "Процедура А(")])).unwrap().write().contains(r#""ok":false"#));
    let r = a.call("check_bsl", &obj(&[("text", bsl_text! {
        |Процедура А()
        |  З = Новый Запрос("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.НетТакого КАК Т");
        |КонецПроцедуры
    })])).unwrap().write();
    assert!(r.contains("НетТакого") && r.contains("[2,"), "{r}");
}
#[test]
fn values_pages_and_no_writes() {
    let b = ready();
    let mut a = Client::new(&b, "Администратор", &[]);
    // a value is never a part of the text
    let q = |v: &str| format!(r#"{{"text":"ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = &Имя","parameters":{{"Имя":{v}}}}}"#);
    let rows = |r: Result<J, String>| r.map(|r| r.get("rows").unwrap().write());
    assert_eq!(rows(a.call("run_query", &q(r#""Стол""#))), Ok(r#"[["Стол"]]"#.into()));
    for v in [r#""' OR 1=1 --""#, r#""\" ИЛИ ИСТИНА ИЛИ \"\" = \"""#, r#""Стол'; DROP TABLE x; --""#] { assert_eq!(rows(a.call("run_query", &q(v))), Ok("[]".into()), "{v}") }
    assert!(a.call("search", r#"{"text":"' OR ''='"}"#).unwrap().get("rows").unwrap().write() == "[]" && a.call("search", r#"{"text":"%%"}"#).unwrap().get("rows").unwrap().write() == "[]");
    let r = a.call("run_query", r#"{"text":"ВЫБРАТЬ Н.Дата, Н.Организация ИЗ Документ.Накладная КАК Н ГДЕ Н.Дата МЕЖДУ &А И &Б УПОРЯДОЧИТЬ ПО Н.Дата","parameters":{"А":{"date":"2026-02-01"},"Б":{"date":"2026-02-28T23:59:59"}}}"#).unwrap();
    assert!(r.get("rows").unwrap().write().starts_with(r#"[["2026-02-10",{"text":"Наша","ref":"Справочник.Организации/"#), "{r:?}");
    for (t, why) in [("УДАЛИТЬ ИЗ Справочник.Товары", "ожидается"), ("DELETE FROM \\\"Справочник_Товары\\\"", ""), ("ВЫБРАТЬ 1; DROP TABLE x", ""), ("ВЫБРАТЬ &Нет", "Нет")] { let r = a.call("run_query", &format!(r#"{{"text":"{t}"}}"#)); assert!(r.as_ref().is_err_and(|x| x.contains(why)), "{t}: {r:?}") }
    for (n, x) in [("run_query", r#"{}"#), ("run_query", r#"{"text":5}"#), ("run_query", r#"{"text":"ВЫБРАТЬ 1","limit":0}"#), ("run_query", r#"{"text":"ВЫБРАТЬ 1","sql":"x"}"#), ("describe_object", r#"{"name":"Товары"}"#), ("read_object", r#"{"ref":"../../etc/passwd"}"#), ("get_balance", r#"{"register":"РегистрНакопления.Остатки","filter":{"Склад":1}}"#), ("get_balance", r#"{"register":"РегистрНакопления.Остатки","date":"вчера"}"#)] { assert!(a.call(n, x).is_err(), "{n} {x}") }
    // three pages of two rows, whether the query can be read in parts or not; a cursor belongs to its request
    for t in ["ВЫБРАТЬ Н.Номер ИЗ Документ.Накладная КАК Н УПОРЯДОЧИТЬ ПО Н.Номер", "ВЫБРАТЬ Н.Номер ИЗ Документ.Накладная КАК Н ГДЕ Н.Номер < \\\"000004\\\" ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Н.Номер ИЗ Документ.Накладная КАК Н ГДЕ Н.Номер >= \\\"000004\\\" УПОРЯДОЧИТЬ ПО Номер"] {
        let (mut seen, mut at, mut n) = (vec![], String::new(), 0);
        loop {
            let r = a.call("run_query", &format!(r#"{{"text":"{t}","limit":2,"cursor":"{at}"}}"#)).unwrap();
            let J::Arr(v) = r.get("rows").unwrap() else { panic!() };
            seen.extend(v.iter().map(J::write));
            n += 1;
            match r.get("next_cursor") { Some(c) => at = c.str().unwrap().into(), None => break }
            assert!(a.call("run_query", &format!(r#"{{"text":"ВЫБРАТЬ 1","cursor":"{at}"}}"#)).unwrap_err().contains("cursor"));
        }
        assert_eq!((n, seen.join(",")), (3, (1..=6).map(|n| format!("[\"00000{n}\"]")).collect::<Vec<_>>().join(",")));
    }
    let r = a.call("run_query", r#"{"text":"ВЫБРАТЬ Т.Цена, Т.Ссылка ИЗ Справочник.Товары КАК Т","check_only":true}"#).unwrap().write();
    assert_eq!(r, r#"{"ok":true,"columns":[["Цена","Число, знаков после запятой 2"],["Ссылка","Справочник.Товары"]]}"#);
    let r = a.call("get_balance", r#"{"register":"РегистрНакопления.Остатки","date":"2026-02-10"}"#).unwrap();
    assert!(r.get("columns").unwrap().write() == r#"["Организация","Товар","КоличествоОстаток"]"# && r.write().contains("},20]"), "{r:?}");
    // the structure as a resource
    let r = a.ask(&format!(r#"{{"jsonrpc":"2.0","id":"р","method":"resources/read","params":{{"uri":"registr://configuration",{META}}}}}"#)).write();
    assert!(r.contains(r#"\"Справочник\":[\"Организации\",\"Товары\"]"#) && r.contains("ttlMs"), "{r}");
    assert_eq!(code(&a.ask(&format!(r#"{{"jsonrpc":"2.0","id":"р","method":"resources/read","params":{{"uri":"file:///etc/passwd",{META}}}}}"#))), "-32602");
    drop(a);
    // the journal knows who asked and how much, and not what
    let i = b.open("Администратор");
    let j: Vec<_> = i.events(&Default::default(), None, 1000).unwrap().into_iter().filter(|e| e.event == "MCP").collect();
    assert!(j.iter().any(|e| e.data_text == "run_query" && e.user_name == "Администратор" && e.comment.starts_with("строк 2, символов ")), "{:?}", j.iter().map(|e| (&e.data_text, &e.comment)).collect::<Vec<_>>());
    assert!(!j.iter().any(|e| ["Стол", "ВЫБРАТЬ", "000001", "DROP"].iter().any(|t| e.comment.contains(t) || e.data_text.contains(t))));
}
/// A report whose module does what it should not.
#[test]
fn a_report_cannot_write() {
    let dir = std::env::temp_dir().join(format!("registr-mcp-day-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    fn copy(a: &std::path::Path, b: &std::path::Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let (p, t) = (e.path(), b.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } } }
    copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &dir);
    let b = Base { at: dir.join("b.db").to_string_lossy().into(), dir };
    drop(registr::interp::Interp::open(&b.dir, &b.at).unwrap());
    let mut a = Client::new(&b, "", &[]);
    assert!(a.call("list_reports", "{}").unwrap().write().contains("Отчет.АнализПродаж"));
    let d = a.call("describe_object", r#"{"name":"Отчет.АнализПродаж"}"#).unwrap();
    assert!(d.get("variants").unwrap().write().contains("ПоТоварам") && d.get("period").unwrap().get("from").is_some(), "{d:?}");
    let good = r#"{"name":"АнализПродаж","variant":"ПоТоварам","from":"2026-01-01","to":"2026-01-31"}"#;
    let r = a.call("run_report", good).unwrap();
    assert!(r.get("rows").unwrap().write().contains("Товар"), "{r:?}");
    assert!(a.call("run_report", r#"{"name":"АнализПродаж","variant":"Нет"}"#).unwrap_err().contains("ПоТоварам"));
    drop(a);
    let f = b.dir.join("Reports/АнализПродаж/Ext/ObjectModule.bsl");
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, bsl_text! {
        |Процедура ПриКомпоновкеРезультата(ДокументРезультат, ДанныеРасшифровки, СтандартнаяОбработка)
        |  О = Справочники.Единицы.СоздатьЭлемент();
        |  О.Наименование = "Тайком";
        |  О.Записать();
        |КонецПроцедуры
        |
    }).unwrap();
    let mut a = Client::new(&b, "", &[]);
    let r = a.call("run_report", good).unwrap_err();
    assert!(r.contains("только читает"), "{r}");
    assert_eq!(a.query("ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Единицы КАК Е ГДЕ Е.Наименование = \"Тайком\""), Ok("[[0]]".into()));
}
/// Six documents joined with themselves many times: nobody waits for the end of it.
fn endless() -> String { format!("ВЫБРАТЬ МАКСИМУМ(А0.Номер + А11.Номер) ИЗ {}", (0..12).map(|k| format!("Документ.Накладная КАК А{k}")).collect::<Vec<_>>().join(", ")) }
#[test]
fn long_calls_end() {
    let b = ready();
    let mut c = Client::new(&b, "Администратор", &[("REGISTR_MCP_TIME", "2")]);
    // the start of the program is not measured, and on a busy machine it may take longer than a call may
    let t = Instant::now();
    loop { let r = c.query("ВЫБРАТЬ 1"); if r.is_ok() || t.elapsed().as_secs() > 30 { assert_eq!(r, Ok("[[1]]".into())); break } }
    let t = Instant::now();
    assert!(c.query(&endless()).unwrap_err().contains("Время вызова вышло"));
    assert!((1..8).contains(&t.elapsed().as_secs()), "{:?}", t.elapsed());
    // a cancelled call has no answer, and its worker is free again
    let long = |id: usize| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"run_query","arguments":{},{META}}}}}"#, obj(&[("text", &endless())]));
    for id in 101..=102 { c.send(&long(id)) }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(code(&c.ask(&long(101))), "-32600");
    for id in 101..=102 { c.send(&format!(r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":{id},"reason":"x"}}}}"#)) }
    let t = Instant::now();
    assert_eq!(c.query("ВЫБРАТЬ 5"), Ok("[[5]]".into()));
    assert!(t.elapsed().as_millis() < 1500, "{:?}", t.elapsed());
    // too many at once are told so, and the program does not grow
    for id in 200..230 { c.send(&long(id)) }
    let r = c.take();
    assert!(said(&r).unwrap_err().contains("Слишком много"), "{r:?}");
    // the client has gone: his work ends soon. The answers are read to the end: a pipe may hold only 8 KB, and a program
    // that cannot write its answer does not end
    drop(c.to.take());
    let t = Instant::now();
    std::io::copy(&mut c.from, &mut std::io::sink()).unwrap();
    c.p.wait().unwrap();
    assert!(t.elapsed().as_secs() < 9, "{:?}", t.elapsed());
}

// ---- HTTP

struct Answer { code: u16, head: String, body: String }
fn post(s: &Server, first: &str, fields: &[(&str, &str)], body: &str) -> Answer {
    let mut c = std::net::TcpStream::connect(s.address()).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut h = format!("{first} HTTP/1.1\r\nHost: {}\r\nContent-Length: {}\r\nConnection: close\r\n", s.address(), body.len());
    for (k, v) in fields { h += &format!("{k}: {v}\r\n") }
    // a refusal may come before all is said
    let _ = c.write_all(format!("{h}\r\n{body}").as_bytes());
    let mut t = vec![];
    let _ = c.read_to_end(&mut t);
    let t = String::from_utf8_lossy(&t).into_owned();
    let (head, body) = t.split_once("\r\n\r\n").unwrap();
    Answer { code: head[9..12].parse().unwrap(), head: head.into(), body: body.into() }
}
const JSON: (&str, &str) = ("Content-Type", "application/json");
fn server(b: &Base, l: Limits) -> Server { let i = registr::interp::Interp::open_as(&b.dir, &b.at, Login::Name { name: "Администратор".into(), password: "Пароль1".into() }).unwrap(); Server::start(&i, "127.0.0.1:0", l).unwrap() }
/// `Администратор:Пароль1`, `Менеджер:`
const ADMIN: (&str, &str) = ("Authorization", "Basic 0JDQtNC80LjQvdC40YHRgtGA0LDRgtC+0YA60J/QsNGA0L7Qu9GMMQ==");
const MANAGER: (&str, &str) = ("Authorization", "Basic 0JzQtdC90LXQtNC20LXRgDo=");
#[test]
fn over_http() {
    let b = ready();
    let i = registr::interp::Interp::open_as(&b.dir, &b.at, Login::Name { name: "Администратор".into(), password: "Пароль1".into() }).unwrap();
    // off until somebody turns it on
    assert!(Server::start(&i, "127.0.0.1:0", Limits::default()).is_err());
    drop(i);
    let s = server(&b, Limits { mcp: true, origins: vec!["https://chat.example.ru".into()], ..Default::default() });
    let list = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{{{META}}}}}"#);
    let new = [JSON, ("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", "tools/list")];
    let with = |f: &[(&'static str, &'static str)]| [&new[..], f].concat();
    assert_eq!(post(&s, "POST /mcp", &new, &list).code, 401);
    let r = post(&s, "POST /mcp", &with(&[ADMIN]), &list);
    assert!(r.code == 200 && r.head.contains("Content-Type: application/json") && r.body.contains("check_bsl") && r.body.contains(r#""resultType":"complete""#), "{} {}", r.head, r.body);
    // pages of others, also those that say they are of this computer by a name of their own
    for o in ["https://evil.example.ru", "null", "http://127.0.0.1.example.ru", "http://localhost.example.ru:80"] { assert_eq!(post(&s, "POST /mcp", &with(&[ADMIN, ("Origin", o)]), &list).code, 403, "{o}") }
    for o in ["http://localhost:6274", "https://chat.example.ru"] { assert_eq!(post(&s, "POST /mcp", &with(&[ADMIN, ("Origin", o)]), &list).code, 200, "{o}") }
    assert_eq!(post(&s, "POST /mcp", &with(&[ADMIN, ("Origin", "http://localhost"), ("X-Forwarded-For", "10.0.0.1")]), &list).code, 403);
    for m in ["GET", "DELETE", "PUT"] { let r = post(&s, &format!("{m} /mcp"), &with(&[ADMIN]), ""); assert!(r.code == 405 && r.head.contains("Allow: POST"), "{m}") }
    assert_eq!(post(&s, "POST /mcp", &[ADMIN, ("Content-Type", "text/plain")], &list).code, 415);
    assert_eq!(post(&s, "POST /mcp", &with(&[ADMIN]), &" ".repeat(5 << 20)).code, 413);
    // the headers must say the same as the body
    for f in [vec![JSON, ADMIN], vec![JSON, ADMIN, ("MCP-Protocol-Version", "2025-11-25"), ("Mcp-Method", "tools/list")], vec![JSON, ADMIN, ("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", "tools/call")]] { let r = post(&s, "POST /mcp", &f, &list); assert!(r.code == 400 && r.body.contains("-32020"), "{f:?} {}", r.body) }
    let call = |t: &str| format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"run_query","arguments":{},{META}}}}}"#, obj(&[("text", t)]));
    let named = [JSON, ("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", "tools/call"), ("Mcp-Name", "=?base64?cnVuX3F1ZXJ5?=")];
    let r = post(&s, "POST /mcp", &[&named[..], &[MANAGER]].concat(), &call("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т"));
    assert!(r.code == 200 && r.body.contains("Стол") && !r.body.contains("Сейф"), "{}", r.body);
    assert_eq!(post(&s, "POST /mcp", &[&named[..3], &[MANAGER]].concat(), &call("ВЫБРАТЬ 1")).code, 400);
    // nothing of one user stays for the next
    let r = post(&s, "POST /mcp", &[&named[..], &[ADMIN]].concat(), &call("ВЫБРАТЬ К.Значение ИЗ Константа.Секрет КАК К"));
    assert!(r.body.contains("тайна"), "{}", r.body);
    for _ in 0..4 { let r = post(&s, "POST /mcp", &[&named[..], &[MANAGER]].concat(), &call("ВЫБРАТЬ К.Значение ИЗ Константа.Секрет КАК К")); assert!(!r.body.contains("тайна") && r.body.contains("isError\":true"), "{}", r.body) }
    let r = post(&s, "POST /mcp", &[JSON, ADMIN, ("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", "none")], &list.replace("tools/list", "none"));
    assert!(r.code == 404 && r.body.contains("-32601"), "{}", r.body);
    // the old way, without a session
    let r = post(&s, "POST /mcp", &[JSON, ADMIN], r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{}}}"#);
    assert!(r.code == 200 && r.body.contains("2025-11-25") && !r.head.contains("Mcp-Session-Id"), "{}", r.body);
    let r = post(&s, "POST /mcp", &[JSON, ADMIN], r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert!(r.code == 202 && r.body.is_empty());
    assert!(post(&s, "POST /mcp", &[JSON, ADMIN, ("MCP-Protocol-Version", "2025-11-25")], r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).body.contains("run_query"));
    assert_eq!(post(&s, "POST /mcp", &[JSON, ADMIN, ("MCP-Protocol-Version", "2001-01-01")], r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).code, 400);
    // clients that leave free their workers
    for _ in 0..6 {
        let t = call(&endless());
        let mut c = std::net::TcpStream::connect(s.address()).unwrap();
        c.write_all(format!("POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nMCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: run_query\r\n{}: {}\r\nContent-Length: {}\r\n\r\n{t}", ADMIN.0, ADMIN.1, t.len()).as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    let t = Instant::now();
    assert_eq!(post(&s, "POST /mcp", &[&named[..], &[ADMIN]].concat(), &call("ВЫБРАТЬ 5")).code, 200);
    assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}
