//! The documentation: every example of the reference is really run, every name is known to the interpreter, and the site has no broken links.
use andoza::bsl_text;
use registr::docs::refs::{self, Entry, Group, What};
use std::collections::{BTreeSet, HashSet};
use registr::interp::Interp;
use std::path::{Path, PathBuf};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn dir(name: &str) -> Dir { let d = std::env::temp_dir().join(format!("registr-docs-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Dir(d) }
/// A module of its own with this code as `Пример.Начать`; methods written in the example stand before its body.
fn module(at: &Path, name: &str, code: &str) {
    let xml = std::fs::read_to_string("examples/savdo/CommonModules/Торговля.xml").unwrap();
    std::fs::write(at.join(format!("CommonModules/{name}.xml")), xml.replace("Торговля", name)).unwrap();
    std::fs::create_dir_all(at.join(format!("CommonModules/{name}/Ext"))).unwrap();
    let code = &here(code, name)[..];
    let end = ["КонецПроцедуры\n", "КонецФункции\n"].iter().filter_map(|w| code.rfind(w).map(|k| k + w.len())).max().unwrap_or(0);
    std::fs::write(at.join(format!("CommonModules/{name}/Ext/Module.bsl")), format!("{}\nПроцедура Начать() Экспорт\n{}\nКонецПроцедуры\n", &code[..end], &code[end..])).unwrap();
}

/// The text of a type keeps the capitals of its name: `ЧтениеJSON`, not `Чтениеjson`.
#[test]
fn types_are_called_by_their_names() {
    let i = Interp::open(Path::new("examples/savdo"), ":memory:").unwrap();
    for t in ["ЧтениеJSON", "ЗаписьXML", "HTTPЗапрос", "БлокировкаДанных", "ДокументDOM", "Структура"] { assert_eq!(i.text(&registr::value::Value::Type(t.to_lowercase().into())).unwrap(), t) }
}

/// What the examples find in their base: three things, what came and what was sold.
const GOODS: &str = bsl_text!(
    r#"
    |
    |Товары = Новый Соответствие;
    |Для Каждого Строка Из СтрРазделить("Чай 25,Хлеб 4,Соль 2", ",") Цикл
    |  Товар = Справочники.Товары.СоздатьЭлемент();
    |  Товар.Наименование = СтрРазделить(Строка, " ")[0];
    |  Товар.Цена = Число(СтрРазделить(Строка, " ")[1]);
    |  Товар.Записать();
    |  Товары[Товар.Наименование] = Товар.Ссылка;
    |КонецЦикла;
    |Склад = Справочники.Склады.СоздатьЭлемент();
    |Склад.Наименование = "Основной";
    |Склад.Записать();
    |Клиент = Справочники.Контрагенты.СоздатьЭлемент();
    |Клиент.Наименование = "ООО «Восток»";
    |Клиент.Записать();
    |Для Каждого Что Из СтрРазделить("Поступление 20261201 Чай 10 20 Хлеб 50 3,Реализация 20261205 Чай 4 25 Хлеб 20 4", ",") Цикл
    |  Части = СтрРазделить(Что, " ");
    |  Документ = Документы[Части[0]].СоздатьДокумент();
    |  Документ.Дата = Дата(Части[1]) + 43200;
    |  Документ.Контрагент = Клиент.Ссылка;
    |  Документ.Склад = Склад.Ссылка;
    |  Для Каждого К Из СтрРазделить("2,5", ",") Цикл
    |    К = Число(К);
    |    Строка = Документ.Товары.Добавить();
    |    Строка.Товар = Товары[Части[К]];
    |    Строка.Количество = Число(Части[К + 1]);
    |    Строка.Цена = Число(Части[К + 2]);
    |    Строка.Сумма = Строка.Количество * Строка.Цена;
    |  КонецЦикла;
    |  Документ.Записать(РежимЗаписиДокумента.Проведение);
    |КонецЦикла;
    "#
);
/// A site and a device of the test itself: the addresses of the examples lead to them.
fn near() -> &'static [u16; 2] {
    static PORTS: std::sync::LazyLock<[u16; 2]> = std::sync::LazyLock::new(|| {
        use std::io::{Read, Write};
        let (site, scales) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), std::net::TcpListener::bind("127.0.0.1:0").unwrap());
        let ports = [site.local_addr().unwrap().port(), scales.local_addr().unwrap().port()];
        std::thread::spawn(move || for c in site.incoming().flatten() {
            let mut c = c;
            let (mut b, mut n) = (vec![0; 1 << 16], 0);
            while !b[..n].windows(4).any(|w| w == b"\r\n\r\n") { match c.read(&mut b[n..]) { Ok(k) if k > 0 => n += k, _ => break } }
            let (code, body) = if b.starts_with(b"POST") { ("201 Created", "{\"ok\": true}") } else { ("200 OK", "{\"rate\": 12650}") };
            let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        std::thread::spawn(move || for c in scales.incoming().flatten() { std::thread::spawn(move || { let (mut c, mut b) = (c, [0; 64]); while c.read(&mut b).is_ok_and(|n| n > 0) { let _ = c.write_all(b"1.250 kg\r\n"); } }); });
        ports
    });
    &PORTS
}
/// The code as the page has it, with the addresses of the test and the name its own module has.
fn here(code: &str, module: &str) -> String {
    let [site, scales] = near();
    code.replace("ОтветСервера()", "Новый HTTPСоединение(\"api.example.ru\", 80).Получить(Новый HTTPЗапрос(\"/\"))").replace("ПортПрибора()", "Новый ПоследовательныйПорт(\"192.0.2.10:4001\")")
        .replace("\"api.example.ru\", 80", &format!("\"127.0.0.1\", {site}")).replace("192.0.2.10:4001", &format!("127.0.0.1:{scales}")).replace("МойМодуль", module).replace("ЭтотОбъект", module)
}
/// The file as it is now: a new text does not wait for the library to be built again.
fn groups() -> &'static [Group] {
    static ALL: std::sync::LazyLock<Vec<Group>> = std::sync::LazyLock::new(|| refs::read(Box::leak(std::fs::read_to_string("src/docs/ref.txt").unwrap().into_boxed_str())).unwrap());
    &ALL
}
fn entries() -> impl Iterator<Item = &'static Entry> { groups().iter().flat_map(|g| &g.entries) }

/// `REGISTR_DOCS=write` puts the answers into `ref.txt`; look at them before a commit.
#[test]
fn every_example_answers_as_the_page_says() {
    let d = dir("examples");
    copy(Path::new("examples/savdo"), &d.0);
    module(&d.0, "Начало", GOODS);
    let all: Vec<_> = entries().flat_map(|e| e.examples.iter().map(move |x| (e, x))).collect();
    for (k, (_, x)) in all.iter().enumerate() { module(&d.0, &format!("Пример{k}"), &x.code) }
    let write = std::env::var("REGISTR_DOCS").is_ok_and(|v| v == "write");
    let (mut bad, mut news) = (vec![], vec![]);
    for (k, (e, x)) in all.iter().enumerate() {
        let i = Interp::open(&d.0, ":memory:").unwrap();
        i.call_export("Начало.Начать", vec![]).unwrap();
        i.messages.borrow_mut().clear();
        let r = i.call_export(&format!("Пример{k}.Начать"), vec![]);
        let says: Vec<String> = i.messages.borrow().iter().chain(&i.notices.take()).flat_map(|m| m.to_string().split('\n').map(String::from).collect::<Vec<_>>()).collect();
        if let Err(x) = r { bad.push(format!("{}: {x}", e.ru)) }
        else if says != x.says { if write { news.push((x.line, x.says.len(), says)) } else { bad.push(format!("{}: {says:?}, а на странице {:?}", e.ru, x.says)) } }
        let own = format!("{} {}", x.code, e.near.join(" ")).to_lowercase();
        // a result of something else has no word of its own
        let shown = e.what == What::Function || e.what == What::Object && (e.made.is_empty() || e.made.starts_with(&format!("Новый {}", e.ru)));
        if shown && !own.contains(&e.ru.to_lowercase()) { bad.push(format!("{}: пример его не показывает", e.ru)) }
    }
    if write && !news.is_empty() {
        let mut l: Vec<String> = std::fs::read_to_string("src/docs/ref.txt").unwrap().lines().map(String::from).collect();
        for (at, was, says) in news.into_iter().rev() { l.splice(at..at + was, says.into_iter().map(|s| format!(">{s}"))); }
        std::fs::write("src/docs/ref.txt", l.join("\n") + "\n").unwrap();
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Code that says «да» when nothing there is unknown to the interpreter.
fn asks(i: &Interp, name: &str) -> String {
    i.messages.borrow_mut().clear();
    if let Err(x) = i.call_export(&format!("{name}.Начать"), vec![]) { return x.to_string() }
    let v = i.messages.borrow().iter().map(|m| m.to_string()).collect::<Vec<_>>().join("\n");
    v
}
#[test]
fn the_interpreter_knows_every_name() {
    let d = dir("names");
    copy(Path::new("examples/savdo"), &d.0);
    let (mut names, mut code) = (HashSet::new(), vec![]);
    for e in entries() {
        assert!(names.insert(e.ru.to_lowercase()), "{} описано дважды", e.ru);
        for n in [e.ru, e.en] {
            match e.what {
                What::Function => code.push((format!("{} ({n})", e.ru), format!("Попытка\n\tА = {n}();\nИсключение\n\tСообщить(ОписаниеОшибки());\nКонецПопытки;"))),
                What::Object if e.made.is_empty() => code.push((format!("{} ({n})", e.ru), format!("Попытка\n\tА = Новый {n};\nИсключение\n\tСообщить(ОписаниеОшибки());\nКонецПопытки;"))),
                _ => {}
            }
        }
        let made = if e.made.is_empty() { format!("Новый {}", e.ru) } else { e.made.clone() };
        for m in &e.members {
            // nothing is sent to a real printer
            if matches!(m.name, "Напечатать") { continue }
            for n in [m.name, m.en] {
                let ask = if m.args.is_some() { format!("А.{n}()") } else { format!("Б = А.{n}") };
                code.push((format!("{}.{} ({n})", e.ru, m.name), format!("А = {made};\nПопытка\n\t{ask};\nИсключение\n\tСообщить(ОписаниеОшибки());\nКонецПопытки;")));
            }
        }
    }
    for (k, x) in code.iter().enumerate() { module(&d.0, &format!("Имя{k}"), &x.1) }
    let i = Interp::open(&d.0, ":memory:").unwrap();
    let unknown = ["не определен", "не обнаружен", "Неизвестный тип", "нет такого типа"];
    let bad: Vec<String> = code.iter().enumerate().filter_map(|(k, x)| { let r = asks(&i, &format!("Имя{k}")); unknown.iter().any(|u| r.contains(u)).then(|| format!("{}: {}", x.0, r.lines().next().unwrap_or(""))) }).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // a check that finds nothing would be no check
    module(&d.0, "Нет1", bsl_text! {
        |Попытка
        |  А = ТакойФункцииНет();
        |Исключение
        |  Сообщить(ОписаниеОшибки());
        |КонецПопытки;
    });
    module(&d.0, "Нет2", bsl_text! {
        |Попытка
        |  А = Новый ТакогоТипаНет;
        |Исключение
        |  Сообщить(ОписаниеОшибки());
        |КонецПопытки;
    });
    module(&d.0, "Нет3", bsl_text! {
        |Попытка
        |  А = Новый Массив; А.ТакогоМетодаНет();
        |Исключение
        |  Сообщить(ОписаниеОшибки());
        |КонецПопытки;
    });
    let i = Interp::open(&d.0, ":memory:").unwrap();
    for n in ["Нет1", "Нет2", "Нет3"] { let r = asks(&i, n); assert!(unknown.iter().any(|u| r.contains(u)), "{n}: {r}") }
}

/// Names in both languages the code answers to: `"стрнайти" | "strfind"` in the bodies of these functions.
fn known() -> BTreeSet<String> {
    const WHERE: &[(&str, &str)] = &[
        ("interp", "call"), ("form", "client"), ("form", "form_data"), ("input", "input"), ("rights", "rights_call"), ("builtins", "builtin"), ("builtins", "create"), ("words", "word_call"), ("files", "file_function"), ("port", "port_function"), ("scales", "device_function"), ("signing", "signing_function"), ("barcode", "barcode_function"),
        ("later", "later_function"), ("cbor", "cbor_function"), ("errors", "error_text"), ("holds", "holds_call"), ("http_client", "url_function"), ("http_client", "http_new"), ("inner", "inner_call"), ("jobs", "storage_call"), ("journal_call", "journal_call"), ("json", "json_new"), ("json", "json_call"),
        ("jwt", "token_function"), ("jwt", "new"), ("launch", "launch_call"), ("modes", "modes_call"), ("oauth", "new"), ("pieces", "pieces"), ("plural", "plural_call"), ("raw", "raw_function"), ("regex", "regex_call"), ("rich", "new"), ("system", "system_call"), ("uses", "uses_call"), ("xdto", "new"), ("xml", "xdto_call"), ("hash", "hash_new"),
    ];
    let mut out = BTreeSet::new();
    for (file, name) in WHERE {
        let t = std::fs::read_to_string(format!("src/{file}.rs")).unwrap();
        let a = t.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("src/{file}.rs: fn {name}"));
        let head = &t[t[..a].rfind('\n').map_or(0, |k| k + 1)..a];
        let end = format!("\n{}}}\n", &head[..head.len() - head.trim_start().len()]);
        let body = &t[a..a + t[a..].find(&end).unwrap()];
        let p: Vec<&str> = body.split('"').collect();
        for w in p.windows(3) { if w[1] == " | " && w[0].chars().any(|c| ('а'..='я').contains(&c)) && w[2].is_ascii() && !w[2].is_empty() && !matches!(w[0], "истина" | "ложь") && w[0].chars().chain(w[2].chars()).all(char::is_alphanumeric) { out.insert(w[0].to_string()); } }
    }
    out
}
/// The floor may only fall: write a page for a new function, or for an old one, and lower it.
#[test]
fn what_is_not_described_yet_is_counted() {
    const FLOOR: usize = 0;
    let have: HashSet<String> = entries().map(|e| e.ru.to_lowercase()).collect();
    let all = known();
    // a function that only gives a promise stands in the code without its `Асинх`
    let lack: Vec<&String> = all.iter().filter(|n| !have.contains(*n) && !have.contains(&format!("{n}асинх"))).collect();
    println!("описано {}, интерпретатор знает {}, без описания {}: {}", have.len(), all.len(), lack.len(), lack.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "));
    assert!(have.len() >= 390, "описаний только {}", have.len());
    assert!(lack.len() <= FLOOR, "без описания {}, а было {FLOOR}", lack.len());
    // every link «near» leads to a page
    for e in entries() { for n in &e.near { assert!(have.contains(&n.to_lowercase()), "{}: нет страницы {n}", e.ru) } }
}

/// Each ready solution is run in the base of the examples, says what its page says and keeps our standards.
#[test]
fn every_solution_works() {
    let shelves = registr::docs::solutions::read(Box::leak(std::fs::read_to_string("src/docs/solutions.txt").unwrap().into_boxed_str())).unwrap();
    let all: Vec<_> = shelves.iter().flat_map(|shelf| &shelf.solutions).collect();
    let base = dir("solutions");
    copy(Path::new("examples/savdo"), &base.0);
    module(&base.0, "Начало", GOODS);
    all.iter().enumerate().for_each(|(index, solution)| module(&base.0, &format!("Решение{index}"), &solution.code));
    let shop = registr::meta::load(&base.0).unwrap();
    let mut bad = vec![];
    for (index, solution) in all.iter().enumerate() {
        let interp = Interp::open(&base.0, ":memory:").unwrap();
        interp.call_export("Начало.Начать", vec![]).unwrap();
        interp.messages.borrow_mut().clear();
        if let Err(error) = interp.call_export(&format!("Решение{index}.Начать"), vec![]) { bad.push(format!("{}: {error}", solution.id)); continue }
        let says: Vec<String> = interp.messages.borrow().iter().map(ToString::to_string).collect();
        if says != solution.says { bad.push(format!("{}:\n>{}", solution.id, says.join("\n>"))) }
        let faults = registr::query_check::faults(&shop, &solution.code);
        if !faults.is_empty() { bad.push(format!("{}: {faults:?}", solution.id)) }
        let findings = registr::standards::find(&solution.code);
        if !findings.is_empty() { bad.push(format!("{}: {findings:?}", solution.id)) }
        for name in &solution.near { if registr::docs::rules::find(name).is_none() && refs::find(name).is_none() { bad.push(format!("{}: {name} has no page", solution.id)) } }
        if solution.steps.is_empty() || solution.cautions.is_empty() || solution.task[0].is_empty() { bad.push(format!("{}: a part is missing", solution.id)) }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Code of the guide of a developer can be read, its queries are right and it keeps our standards; every language has the same chapters.
#[test]
fn the_guide_of_a_developer_is_right() {
    let shop = registr::meta::load(Path::new("examples/savdo")).unwrap();
    let texts = ["ru", "uz", "en"].map(|lang| std::fs::read_to_string(format!("docs/site/dasturchi.{lang}.md")).unwrap());
    let marks = |text: &str| text.lines().filter(|line| line.starts_with(['#', '|']) || line.starts_with("```")).map(|line| line.chars().take_while(|letter| !letter.is_whitespace()).collect::<String>()).collect::<Vec<_>>();
    for text in &texts {
        assert!(text.lines().filter(|line| line.starts_with("## ")).count() >= 11, "the chapters have lost their headings");
        assert_eq!(marks(text), marks(&texts[0]), "the languages have different parts");
        for code in text.split("```bsl\n").skip(1).map(|rest| rest.split("\n```").next().unwrap()) {
            registr::parser::parse_module("", code, &Default::default()).unwrap_or_else(|error| panic!("{error}\n{code}"));
            let faults = registr::query_check::faults(&shop, code);
            assert!(faults.is_empty(), "{faults:?}\n{code}");
            assert_eq!(registr::standards::find(code), [], "{code}");
        }
    }
}
