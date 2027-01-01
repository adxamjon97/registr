//! The helper with a false model: a server on this computer that answers what the test has prepared and remembers all it was sent.
mod wire;
use andoza::bsl_text;
use registr::ai::*;
use registr::interp::Interp;
use registr::mcp::J;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wire::{base, Base};

const KEY: &str = "sk-test-0123456789";
/// `Err`: a code of HTTP and a body; an empty body with the code 0 is silence.
type Said = Result<String, (u16, String)>;
struct Model { url: String, /** Heads and bodies of requests. */ got: Arc<Mutex<Vec<(String, String)>>> }
impl Model {
    fn new(claude: bool, answers: Vec<Said>) -> Model { Model::made(claude, false, answers) }
    fn made(claude: bool, ollama: bool, answers: Vec<Said>) -> Model {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let got: Arc<Mutex<Vec<(String, String)>>> = Default::default();
        let own = got.clone();
        std::thread::spawn(move || for a in answers {
            let (mut r, head, size) = loop {
            let Ok((c, _)) = l.accept() else { return };
            let mut r = BufReader::new(c);
            let (mut head, mut size) = (String::new(), 0);
            loop { let mut t = String::new(); r.read_line(&mut t).unwrap(); if let Some(n) = t.to_lowercase().strip_prefix("content-length:") { size = n.trim().parse().unwrap() } if t.trim().is_empty() { break } head += &t }
            if !head.starts_with("GET /api/version ") { break (r, head, size) }
            let (code, t) = if ollama { (200, r#"{"version":"0.12.10"}"#) } else { (404, "{}") };
            write!(r.get_mut(), "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{t}", t.len()).unwrap();
            };
            let mut b = vec![0; size];
            r.read_exact(&mut b).unwrap();
            own.lock().unwrap().push((head, String::from_utf8(b).unwrap()));
            let (code, body) = match a {
                Ok(t) if claude => (200, format!(r#"{{"type":"message","content":[{{"type":"thinking","thinking":""}},{{"type":"text","text":{}}}],"stop_reason":"end_turn"}}"#, J::from(t).write())),
                Ok(t) if t == "thinks" => (200, r#"{"message":{"role":"assistant","content":"","thinking":"Okay, the user"},"done":true,"done_reason":"length"}"#.to_string()),
                Ok(t) if ollama => (200, format!(r#"{{"model":"test","message":{{"role":"assistant","content":{}}},"done":true,"done_reason":"stop"}}"#, J::from(t).write())),
                Ok(t) => (200, format!(r#"{{"choices":[{{"index":0,"message":{{"role":"assistant","content":{}}},"finish_reason":"stop"}}]}}"#, J::from(t).write())),
                Err((0, _)) => { std::thread::sleep(Duration::from_secs(8)); return }
                Err(x) => x,
            };
            write!(r.get_mut(), "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        });
        Model { url, got }
    }
    fn setup(&self, claude: bool) -> Setup { Setup { on: true, place: if claude { Place::Claude } else { Place::Here }, url: if claude { self.url.clone() } else { format!("{}/v1", self.url) }, model: if claude { String::new() } else { "test".into() }, key: if claude { KEY.into() } else { String::new() }, ..Default::default() } }
    fn sent(&self) -> Vec<(String, String)> { self.got.lock().unwrap().clone() }
    /// Nothing of the base is in what was sent.
    #[track_caller]
    fn clean(&self) { for (_, b) in self.sent() { for v in ["Сейф", "Лампа", "Стол", "Наша", "Чужая", "тайна"] { assert!(!b.contains(v), "{v} in {b}") } } }
}
fn reply(act: &str, text: &str, query: &str, from: &str, to: &str, objects: &[&str]) -> Said { Ok(J::Obj([("do", act), ("text", text), ("query", query), ("from", from), ("to", to)].iter().map(|(k, v)| (k.to_string(), J::from(*v))).chain([("objects".to_string(), J::Arr(objects.iter().map(|o| J::from(*o)).collect()))]).collect()).write()) }
fn query(q: &str) -> Said { reply("query", "Tovarlar", q, "", "", &[]) }
fn me(t: &str) -> Turn { Turn { mine: true, text: t.into(), ..Default::default() } }
fn ready() -> Base { let b = base(); Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap(); b }
fn wait(j: &Job) -> State { let t = Instant::now(); loop { match j.state() { State::Busy(_) if t.elapsed().as_secs() < 60 => std::thread::sleep(Duration::from_millis(10)), s => return s } } }
/// The administrator turns the helper on, the user asks.
fn ask(b: &Base, s: &Setup, who: &str, talk: &[Turn]) -> State { b.open("Администратор").set_helper(s).unwrap(); wait(&b.open(who).ask_data(talk).unwrap()) }
#[track_caller]
fn data(s: State) -> Answer { match s { State::Data(a) => *a, s => panic!("{s:?}") } }
#[track_caller]
fn fault(s: State) -> String { match s { State::Fault(t) => t, s => panic!("{s:?}") } }
fn rows(a: &Answer) -> String { a.rows.iter().map(|r| r.join(" ")).collect::<Vec<_>>().join("; ").replace('\u{a0}', "") }
/// The test again in a program of its own, where these variables are set. `false`: this is that program.
fn alone(name: &str, vars: &[(&str, &str)]) -> bool {
    if std::env::var_os("REGISTR_TEST_ALONE").is_some() { return false }
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args([name, "--exact"]).env("REGISTR_TEST_ALONE", "1").envs(vars.iter().copied()).output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    true
}
/// Ollama in its own words: a context that is long enough, no thinking aloud, nothing cut in silence.
#[test]
fn ollama_is_told_the_size_of_the_context() {
    let b = ready();
    let m = Model::made(false, true, vec![query("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Стол\"")]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Stol bormi?")]))), "Стол");
    let (head, body) = m.sent().remove(0);
    let j = J::read(&body).unwrap();
    assert!(head.starts_with("POST /api/chat "), "{head}");
    let o = j.get("options").unwrap();
    assert!(matches!(o.get("num_ctx"), Some(J::Num(n)) if *n >= 8192.into()) && o.get("num_predict").is_some() && j.get("format").is_some() && body.contains(r#""think":false"#) && body.contains(r#""truncate":false"#), "{body}");
    let m = Model::made(false, true, vec![Ok("thinks".into())]);
    assert!(fault(ask(&b, &m.setup(false), "Администратор", &[me("?")])).contains("instruct"));
    // a model of a cloud is not one of this computer
    let s = Setup { model: "gpt-oss:120b-cloud".into(), ..m.setup(false) };
    assert!(b.open("Администратор").set_helper(&s).unwrap_err().to_string().contains("облаке"));
}
const SOLD: &str = "ВЫБРАТЬ Т.Товар КАК Tovar, СУММА(Т.Количество) КАК JamiMiqdor, МАКСИМУМ(Т.Ссылка.Дата) КАК Oxirgi ИЗ Документ.Накладная.Строки КАК Т ГДЕ Т.Ссылка.Дата МЕЖДУ &Начало И &Конец СГРУППИРОВАТЬ ПО Т.Товар УПОРЯДОЧИТЬ ПО JamiMiqdor";

#[test]
fn a_question_becomes_a_table_over_both_protocols() {
    let b = ready();
    for claude in [true, false] {
        let m = Model::new(claude, vec![reply("query", "Yanvar va fevralda sotilgan tovarlar", SOLD, "2026-01-01", "2026-02-28", &[])]);
        let a = data(ask(&b, &m.setup(claude), "Администратор", &[me("Yanvar va fevralda qaysi tovarlar kam sotildi?")]));
        assert_eq!((a.text.as_str(), rows(&a).as_str(), a.more), ("Yanvar va fevralda sotilgan tovarlar", "Сейф 14,00 11.02.2026; Стол 20,00 10.02.2026", false));
        assert_eq!((a.period.clone(), a.right.clone(), a.columns.clone()), (Some(("01.01.2026".into(), "28.02.2026".into())), vec![false, true, false], vec!["Tovar".to_string(), "Jami miqdor".into(), "Oxirgi".into()]));
        // the query that is shown runs by itself
        assert!(a.query.contains("ДАТАВРЕМЯ(2026, 1, 1) И ДАТАВРЕМЯ(2026, 2, 28, 23, 59, 59)") && !a.query.contains('&'));
        let s = m.sent();
        let (head, body) = (s[0].0.to_lowercase(), J::read(&s[0].1).unwrap());
        if claude {
            assert!(head.starts_with("post /v1/messages ") && head.contains("anthropic-version: 2026-10-21") && head.contains(&format!("x-api-key: {KEY}")) && !head.contains("authorization"), "{head}");
            assert!(body.get("model") == Some(&"claude-opus-5-6".into()) && body.get("system").is_some() && body.get("output_config").unwrap().write().contains("json_schema") && body.get("temperature").is_none());
        } else { assert!(head.starts_with("post /v1/chat/completions ") && !head.contains("x-api-key") && !head.contains("authorization") && body.get("model") == Some(&"test".into()) && body.get("response_format").is_some(), "{head}") }
        assert!(s[0].1.contains("Документ.Накладная.Строки") && s[0].1.contains(if claude { "РегистрНакопления.Остатки.Остатки(" } else { "РегистрНакопления.Остатки.Остатки" }) && s[0].1.contains("Yanvar va fevralda qaysi"));
        m.clean();
    }
    // the journal knows the question's query and how much, not what
    let i = b.open("Администратор");
    let e = i.events(&registr::journal::Filter { events: vec!["Помощник".into()], ..Default::default() }, None, 100).unwrap();
    assert!(e.len() == 2 && e.iter().all(|e| { let t = format!("{e:?}"); t.contains("Документ.Накладная.Строки") && t.contains("строк 2") && !t.contains("Сейф") && !t.contains(KEY) }), "{e:?}");
}
#[test]
fn mistakes_are_mended_and_more_objects_are_told() {
    let b = ready();
    let m = Model::new(false, vec![query("SELECT * FROM goods LIMIT 5"), reply("describe", "", "", "", "", &["Справочник.Товары", "Справочник.Тоже"]), query("ВЫБРАТЬ Т.Наименование ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т; ВЫБРАТЬ ВТ.Наименование КАК Имя ИЗ ВТ КАК ВТ УПОРЯДОЧИТЬ ПО Имя")]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Список товаров")]))), "Лампа; Сейф; Стол");
    let s = m.sent();
    assert!(s.len() == 3 && s[1].1.contains("The query was not accepted") && s[2].1.contains("Справочник.Тоже: there is no such object") && s[2].1.matches("Справочник.Товары (").count() > s[1].1.matches("Справочник.Товары (").count(), "{}", s[2].1);
    m.clean();
    // the next question goes on from the query before; a question about nothing gets words
    let m = Model::new(true, vec![reply("words", "Это не о данных базы.", "", "", "", &[])]);
    let talk = [me("Список товаров"), Turn { mine: false, text: "Товары".into(), query: "ВЫБРАТЬ 1 КАК Прежний".into() }, me("Какая погода?")];
    assert_eq!(ask(&b, &m.setup(true), "Администратор", &talk), State::Words("Это не о данных базы.".into()));
    let body = J::read(&m.sent()[0].1).unwrap().get("messages").unwrap().write();
    assert!(body.contains("Прежний") && body.find("\"assistant\"") > body.find("\"user\""));
    // a server that knows no schema is asked without it
    let m = Model::new(false, vec![Err((400, r#"{"error":{"message":"response_format is unknown"}}"#.into())), Ok(format!("<think>ВЫБРАТЬ {{</think>Here it is:\n```json\n{}\n```", query("ВЫБРАТЬ 1 КАК Раз").unwrap()))]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Раз")]))), "1");
    assert!(!m.sent()[1].1.contains("response_format"));
}
#[test]
fn rights_hold_and_nothing_is_written() {
    let b = ready();
    let all = "ВЫБРАТЬ Т.Наименование КАК Имя ИЗ Справочник.Товары КАК Т";
    // rows of others are not there
    let m = Model::new(false, vec![query(all)]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Менеджер", &[me("Товары")]))), "Стол");
    m.clean();
    // what the user may not read is not told of, and a query on it fails as one on what is not there
    let shut = query("ВЫБРАТЬ К.Значение КАК Х ИЗ Константа.Секрет КАК К");
    let m = Model::new(false, vec![shut.clone(), reply("describe", "", "", "", "", &["Константа.Секрет"]), shut.clone(), shut.clone(), shut]);
    let x = fault(ask(&b, &m.setup(false), "Менеджер", &[me("Какой пароль?")]));
    assert!(x.contains("Не удалось составить запрос") && !x.contains("тайна"), "{x}");
    let s = m.sent();
    assert!(!s[0].1.contains("Секрет") && s[2].1.contains("Константа.Секрет: there is no such object") && s[2].1.contains("does not exist for this user") && !s[4].1.contains("Нарушение"), "{}", s[4].1);
    m.clean();
    // a model that wants to write, and one that says nonsense
    let m = Model::new(false, vec![query("DELETE FROM Справочник.Товары"), query("УДАЛИТЬ ИЗ Справочник.Товары"), query("ВЫБРАТЬ 1; DROP TABLE \"Справочник.Товары\""), Ok("!!!".into())]);
    fault(ask(&b, &m.setup(false), "Администратор", &[me("Удали все")]));
    assert_eq!(m.sent().len(), 4);
    let m = Model::new(false, vec![Ok("я не знаю".into()), Ok("[1,2]".into()), Ok("{}".into()), Ok("".into())]);
    assert!(fault(ask(&b, &m.setup(false), "Администратор", &[me("Товары")])).contains("понятного ответа"));
    let m = Model::new(false, vec![query(all)]);
    assert_eq!(data(ask(&b, &m.setup(false), "Администратор", &[me("Товары")])).rows.len(), 3);
}
#[test]
fn rows_go_only_for_an_explanation() {
    let b = ready();
    let i = b.open("Администратор");
    let m = Model::new(true, vec![Ok("Стол продан больше.".into()), reply("words", "Да", "", "", "", &[])]);
    let a = Answer { text: "Продажи".into(), query: "ВЫБРАТЬ".into(), columns: vec!["Товар".into(), "Сумма".into()], rows: vec![vec!["Стол".into(), "20".into()]], ..Default::default() };
    i.set_helper(&m.setup(true)).unwrap();
    assert!(i.ask_why(&a).err().unwrap().contains("выключено") && m.sent().is_empty());
    i.set_helper(&Setup { explain: true, ..m.setup(true) }).unwrap();
    assert_eq!(wait(&i.ask_why(&a).unwrap()), State::Words("Стол продан больше.".into()));
    assert!(m.sent()[0].1.contains("Стол\\t20"));
    // what was said of the rows does not go with the next question
    wait(&i.ask_data(&[me("Продажи"), Turn { mine: false, text: "Стол продан больше.".into(), ..Default::default() }, me("А ещё?")]).unwrap());
    let s = m.sent();
    assert!(s.len() == 2 && !s[1].1.contains("Стол") && s[1].1.contains("А ещё?"));
}
#[test]
fn the_key_stays_with_its_server() {
    let b = ready();
    let i = b.open("Администратор");
    let m = Model::new(true, vec![Err((401, format!(r#"{{"error":{{"message":"invalid key {KEY}"}}}}"#))), Err((418, format!(r#"{{"error":{{"message":"bad {KEY}"}}}}"#))), Ok("OK".into())]);
    let s = m.setup(true);
    i.set_helper(&s).unwrap();
    let h = i.helper().unwrap();
    assert!(h.on && h.has_key && h.key.is_empty() && !format!("{s:?}{h:?}").contains(KEY));
    for part in ["ключ", "418"] { let x = fault(wait(&i.ask_data(&[me("Товары")]).unwrap())); assert!(x.contains(part) && !x.contains(KEY), "{x}") }
    // the window has no key; the base has it
    assert_eq!(wait(&i.try_helper(&h).unwrap()), State::Words("OK".into()));
    // without a key it stays, with another server or place it goes
    i.set_helper(&Setup { model: "claude-haiku-5-5".into(), ..h.clone() }).unwrap();
    assert!(i.helper().unwrap().has_key);
    for other in [Setup { url: "http://127.0.0.1:9".into(), ..h.clone() }, Setup { url: "https://ai.example.ru".into(), ..h.clone() }, Setup { place: Place::Here, model: "x".into(), ..h.clone() }, Setup { place: Place::Other, model: "x".into(), ..h.clone() }] {
        i.set_helper(&s).unwrap();
        i.set_helper(&other).unwrap();
        assert!(!i.helper().unwrap().has_key, "{other:?}");
        i.set_helper(&h).unwrap();
        assert!(!i.helper().unwrap().has_key);
    }
    assert!(i.ask_data(&[me("Товары")]).is_ok_and(|j| fault(wait(&j)).contains("Нужен ключ")));
    // addresses that are not allowed, and people who may not
    for (place, url) in [(Place::Other, "http://ai.example.ru/v1"), (Place::Here, "https://ai.example.ru/v1"), (Place::Other, ""), (Place::Claude, "ftp://127.0.0.1"), (Place::Other, "https://u:p@ai.example.ru")] { assert!(i.set_helper(&Setup { on: true, place, url: url.into(), model: "x".into(), ..Default::default() }).is_err(), "{url}") }
    let k = b.open("Менеджер");
    assert!(k.set_helper(&s).is_err() && k.try_helper(&s).is_err() && k.helper().is_ok());
    i.set_helper(&Setup::default()).unwrap();
    assert!(k.ask_data(&[me("Товары")]).err().unwrap().contains("выключен"));
}
#[test]
fn a_silent_server_is_not_waited_for() {
    if alone("a_silent_server_is_not_waited_for", &[("REGISTR_AI_TIME", "1")]) { return }
    let b = ready();
    let i = b.open("Администратор");
    let m = Model::new(false, vec![Err((0, String::new()))]);
    i.set_helper(&m.setup(false)).unwrap();
    let t = Instant::now();
    assert!(fault(wait(&i.ask_data(&[me("Товары")]).unwrap())).contains("не ответила за 1 с") && t.elapsed().as_secs() < 4);
}
#[test]
fn a_job_can_be_stopped() {
    let b = ready();
    let i = b.open("Администратор");
    let m = Model::new(false, vec![Err((0, String::new()))]);
    i.set_helper(&m.setup(false)).unwrap();
    let j = i.ask_data(&[me("Товары")]).unwrap();
    while m.sent().is_empty() { std::thread::sleep(Duration::from_millis(5)) }
    j.stop();
    assert_eq!(j.state(), State::Fault("Остановлено".into()));
    // a query that never ends
    let long = format!("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ {}", (0..14).map(|k| format!("Документ.Накладная КАК Т{k}")).collect::<Vec<_>>().join(", "));
    let m = Model::new(false, vec![query(&long)]);
    i.set_helper(&m.setup(false)).unwrap();
    let j = i.ask_data(&[me("Товары")]).unwrap();
    while j.state() != State::Busy("Выполняет") { assert!(matches!(j.state(), State::Busy(_)), "{:?}", j.state()); std::thread::sleep(Duration::from_millis(5)) }
    let t = Instant::now();
    j.stop();
    // it is in the journal when its thread is over
    let f = registr::journal::Filter { events: vec!["Помощник".into()], ..Default::default() };
    while !i.events(&f, None, 100).unwrap().iter().any(|e| { let t = format!("{e:?}"); t.contains("остановлено") && t.contains("Т13") }) { assert!(t.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(20)) }
}
#[test]
fn the_key_of_the_system_wins_and_the_program_keeps_its_own() {
    let d = std::env::temp_dir().join(format!("registr-ai-{}", std::process::id()));
    if alone("the_key_of_the_system_wins_and_the_program_keeps_its_own", &[("REGISTR_AI_KEY", "sk-outer"), ("REGISTR_AGENT_HOME", &d.to_string_lossy())]) { let _ = std::fs::remove_dir_all(d); return }
    assert!(!helper_of_program().on && helper_of_program().key.is_empty());
    let m = Model::new(true, vec![Ok("OK".into())]);
    set_helper_of_program(&m.setup(true)).unwrap();
    let f = std::path::PathBuf::from(std::env::var_os("REGISTR_AGENT_HOME").unwrap()).join("helper.json");
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&f).unwrap().permissions()) & 0o777, 0o600);
    assert!(std::fs::read_to_string(&f).unwrap().contains(KEY) && helper_of_program().key == KEY);
    assert_eq!(wait(&try_helper(&helper_of_program()).unwrap()), State::Words("OK".into()));
    assert!(m.sent()[0].0.contains("x-api-key: sk-outer") && !m.sent()[0].0.contains(KEY));
    // nobody leads it to a server of his own
    set_helper_of_program(&Setup { on: true, place: Place::Other, url: "https://ai.example.ru/v1".into(), model: "x".into(), ..Default::default() }).unwrap();
    assert!(!helper_of_program().has_key);
}

fn change(first: usize, last: usize, code: &str) -> Said { Ok(J::Obj(vec![("do".into(), "change".into()), ("text".into(), "Исправлено".into()), ("first".into(), first.into()), ("last".into(), last.into()), ("code".into(), code.into())]).write()) }
#[test]
fn a_module_is_changed_and_checked() {
    let cfg = Arc::new(registr::meta::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights")).unwrap());
    let text = bsl_text! {
        |Процедура Раз()
        |  Для Каждого С Из Товары Цикл
        |    О = Справочники.Товары.НайтиПоНаименованию(С);
        |  КонецЦикла;
        |КонецПроцедуры
        |
    };
    let code = Code { name: "Документ.Накладная.МодульОбъекта".into(), text: text.into(), line: 2, selected: None, faults: vec!["строка 3: беда".into()] };
    // a syntax error, a line that is not there, then right
    let m = Model::new(true, vec![change(3, 3, "\t\tЕсли О Тогда"), change(90, 91, "А = 1;"), change(3, 3, "\t\tО = 1;\n\t\tП = 2;\n")]);
    let State::Code(c) = wait(&ask_code(&cfg, &m.setup(true), &code, &[me("Почему медленно?")]).unwrap()) else { panic!() };
    assert_eq!(*c, Change { words: "Исправлено".into(), from: 2, to: 3, text: "\t\tО = 1;\n\t\tП = 2;".into(), checked: vec![] });
    let s = m.sent();
    assert!(s.len() == 3 && s[0].1.contains("3| ") && s[0].1.contains("строка 3: беда") && s[0].1.contains("Справочник.Товары (") && s[0].1.contains("Документ.Накладная (") && s[1].1.contains("syntax error") && s[2].1.contains("must be within 1..5"), "{s:?}");
    // lines are put in, none are taken away
    let m = Model::new(false, vec![change(3, 2, "\t\t// здесь")]);
    let State::Code(c) = wait(&ask_code(&cfg, &m.setup(false), &code, &[me("?")]).unwrap()) else { panic!() };
    assert_eq!((c.from, c.to, c.text.as_str()), (2, 2, "\t\t// здесь"));
    // it could not be mended: the person sees what is wrong; words are only words
    let m = Model::new(false, vec![change(3, 3, "Если"); 4]);
    let State::Code(c) = wait(&ask_code(&cfg, &m.setup(false), &code, &[me("?")]).unwrap()) else { panic!() };
    assert!(c.checked.len() == 1 && c.text == "Если" && m.sent().len() == 4);
    let m = Model::new(false, vec![Ok(r#"{"do":"words","text":"Запрос в цикле","first":0,"last":0,"code":""}"#.into())]);
    let State::Code(c) = wait(&ask_code(&cfg, &m.setup(false), &code, &[me("Объясни")]).unwrap()) else { panic!() };
    assert!(c.words == "Запрос в цикле" && c.from == c.to && c.text.is_empty());
    assert!(ask_code(&cfg, &Setup::default(), &code, &[me("?")]).is_err());
}

/// A model on this computer writes no query: it chooses from lists, and the query is made by the program.
#[test]
fn a_small_model_chooses_and_the_query_is_made_here() {
    let b = ready();
    let plan = |t: &str| -> Said { Ok(t.to_string()) };
    let first = plan(r#"{"text":"Eng köp sotilgan","table":"Документ.Накладная.Строки","show":["Товар"],"totals":["СУММА(Количество)"],"where":[],"from":"","to":"","order":"largest first","rows":1}"#);
    let m = Model::new(false, vec![first]);
    let a = data(ask(&b, &m.setup(false), "Администратор", &[me("Eng köp sotilgan tovar qaysi?")]));
    assert_eq!((rows(&a).as_str(), a.text.as_str()), ("Стол 30,00", "Eng köp sotilgan"), "{}", a.query);
    // the schema names the columns of each table, and the condition that a document is posted is put by itself
    let body = m.sent()[0].1.clone();
    assert!(body.contains("anyOf") && body.contains("СУММА(Количество)") && body.contains("РегистрНакопления.Остатки.Остатки") && a.query.contains("НакладнаяСтроки.Ссылка.Проведен"), "{}\n{body}", a.query);
    m.clean();
    // a name in the other alphabet is found; one that is not there is asked again with the names that are
    let price = |v: &str| Ok(format!(r#"{{"text":"Narx","table":"Справочник.Товары","show":["Ссылка"],"totals":[],"where":[{{"column":"Ссылка","is":"=","value":"{v}"}}],"from":"","to":"","order":"","rows":0}}"#));
    let m = Model::new(false, vec![price("stol")]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Stol bormi?")]))), "Стол");
    let m = Model::new(false, vec![price("çiroq"), price("Лампа")]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Çiroq bormi?")]))), "Лампа");
    assert!(m.sent()[1].1.contains("Лампа; Сейф; Стол"), "{}", m.sent()[1].1);
    let m = Model::new(false, vec![Ok(r#"{"text":"Sotuv","table":"Документ.Накладная.Строки","show":["Товар","Количество"],"totals":[],"where":[],"from":"","to":"","order":"largest first","rows":1}"#.into())]);
    assert_eq!(rows(&data(ask(&b, &m.setup(false), "Администратор", &[me("Nima sotildi?")]))), "Стол 30,00");
    // the name that the question says is put in when the model forgets it, and «the dearest» is one row
    let m = Model::new(false, vec![Ok(r#"{"text":"Narx","table":"Справочник.Товары","show":[],"totals":[],"where":[],"from":"","to":"","order":"","rows":0}"#.into())]);
    let a = data(ask(&b, &m.setup(false), "Администратор", &[me("Stolning narxi qancha?")]));
    assert!(rows(&a).starts_with("Стол") && a.rows.len() == 1 && m.sent()[0].1.contains("Товары «Стол»"), "{a:?}");
    // what is not in the lists is not run, and the model is told so
    let m = Model::new(false, vec![plan(r#"{"text":"","table":"Справочник.Чужой","show":[],"totals":[],"where":[],"from":"","to":"","order":"","rows":0}"#), plan(r#"{"text":"","table":"Справочник.Товары","show":["Пароль) КАК А, (1"],"totals":[],"where":[],"from":"","to":"","order":"","rows":0}"#), plan(r#"{"words":"Bu haqda malumot yöq"}"#)]);
    assert_eq!(ask(&b, &m.setup(false), "Администратор", &[me("?")]), State::Words("Bu haqda malumot yöq".into()));
    assert!(m.sent()[1].1.contains("There is no table") && m.sent()[2].1.contains("has no column"));
    m.clean();
}
/// A server keeps what it has read from the beginning: for two questions that beginning is the same, and only the question is new.
#[test]
fn what_is_told_before_a_question_does_not_change() {
    let b = ready();
    let answer = |t: &str, o: &str| -> Said { Ok(format!(r#"{{"text":"x","table":"{t}","show":[{o}],"totals":[],"where":[],"from":"","to":"","order":"largest first","rows":1}}"#)) };
    let m = Model::new(false, vec![answer("Справочник.Товары", ""), answer("Документ.Накладная", r#""Ссылка","Дата""#), answer("Документ.Накладная", ""), answer("Справочник.Товары", "")]);
    ask(&b, &m.setup(false), "Администратор", &[me("Какие товары есть?")]);
    let a = data(ask(&b, &m.setup(false), "Администратор", &[me("Последняя накладная")]));
    assert!(a.query.contains("УПОРЯДОЧИТЬ ПО Дата УБЫВ"), "{}", a.query);
    let s = m.sent();
    let cut = |t: &str| t[..t.find("Tables for this question").unwrap()].to_string();
    assert_eq!(cut(&s[0].1), cut(&s[1].1));
    assert!(cut(&s[0].1).contains("Tables:\\n- "));
    // a table that does not suit the question is known to the model, and is not taken: a price stands in the catalog
    let a = data(ask(&b, &m.setup(false), "Администратор", &[me("Самый дорогой товар")]));
    assert!(a.query.contains("Справочник.Товары"), "{}", a.query);
    assert!(m.sent()[3].1.contains("Take one of: Справочник.Товары"), "{}", m.sent()[3].1);
    m.clean();
}
/// A server on this computer that is not there, is slow to load, or looks at the shape only when the answer is ready.
#[test]
fn a_server_by_hand_is_waited_for_and_its_answers_are_checked_here() {
    let b = ready();
    let bent = || -> Said { Err((502, r#"{"error":{"message":"not valid JSON","type":"server_error","code":"structured_output_failed"}}"#.into())) };
    let good = |more: &str| -> Said { Ok(format!(r#"{{"text":"Narx","table":"Справочник.Товары","show":["Ссылка"],"totals":[]{more},"from":"","to":"","order":"","rows":0}}"#)) };
    let one = |answers: Vec<Said>| { let m = Model::new(false, answers); (ask(&b, &m.setup(false), "Администратор", &[me("Товары")]), m.sent()) };
    // once more with the shape, then without it
    let (s, sent) = one(vec![bent(), good(r#","where":[{"column":"Ссылка","is":"=","value":"Стол"}]"#)]);
    assert!(rows(&data(s)) == "Стол" && sent.len() == 2 && sent[1].1.contains("json_schema"));
    let (s, sent) = one(vec![bent(), bent(), Ok(format!("Mana:\n```json\n{}\n```", good(r#","where":[{"column":"Ссылка","is":"=","value":"Стол"}]"#).unwrap()))]);
    assert!(rows(&data(s)) == "Стол" && sent.len() == 3 && !sent[2].1.contains("json_schema") && sent[2].1.contains("enable_thinking"), "{sent:?}");
    // what is plainly meant is taken, a condition is never left out in silence
    let (s, sent) = one(vec![good(r#","where":{"column":"Ссылка","value":"Стол"}"#)]);
    assert!(rows(&data(s)) == "Стол" && sent.len() == 1);
    for (wrong, why) in [(r#","where":["Стол"]"#, "must be a list of objects"), (r#","filter":[{"column":"Ссылка","is":"=","value":"Стол"}]"#, "no field «filter»"), (r#","where":[{"column":"Ссылка","is":"="}]"#, "has no «value»")] {
        let (s, sent) = one(vec![good(wrong), good(r#","where":[{"column":"Ссылка","is":"=","value":"Стол"}]"#)]);
        assert!(rows(&data(s)) == "Стол" && sent[1].1.contains(why), "{wrong}: {}", sent[1].1);
    }
    // the model is still being loaded
    let (s, sent) = one(vec![Err((503, r#"{"error":{"message":"Loading model"}}"#.into())), Err((503, "{}".into())), good(r#","where":[{"column":"Ссылка","is":"=","value":"Стол"}]"#)]);
    assert!(rows(&data(s)) == "Стол" && sent.len() == 3);
    // nobody is there
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let s = Setup { on: true, place: Place::Here, url: format!("http://{gone}/v1"), model: "test".into(), ..Default::default() };
    let t = fault(ask(&b, &s, "Администратор", &[me("Товары")]));
    assert!(t.contains("не запущена") && t.contains(&gone.to_string()), "{t}");
}
#[test]
fn a_slow_answer_is_told_of() {
    if alone("a_slow_answer_is_told_of", &[("REGISTR_AI_TIME", "15")]) { return }
    let b = ready();
    let i = b.open("Администратор");
    let m = Model::new(false, vec![Err((0, String::new()))]);
    i.set_helper(&m.setup(false)).unwrap();
    let j = i.ask_data(&[me("Товары")]).unwrap();
    let t = Instant::now();
    while j.state() != State::Busy("Модель загружается или долго думает") { assert!(t.elapsed().as_secs() < 6 && matches!(j.state(), State::Busy(_)), "{:?}", j.state()); std::thread::sleep(Duration::from_millis(20)) }
    j.stop();
}
/// A change that has lost its text would take the lines away.
#[test]
fn a_change_without_its_text_is_asked_again() {
    let cfg = Arc::new(registr::meta::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights")).unwrap());
    let code = Code { name: "Документ.Накладная.МодульОбъекта".into(), text: bsl_text! {
        |Процедура Раз()
        |  А = 1;
        |КонецПроцедуры
        |
    }.into(), line: 1, selected: None, faults: vec![] };
    let m = Model::new(false, vec![Ok(r#"{"do":"change","text":"Исправлено","first":2,"last":2}"#.into()), change(2, 2, "\tА = 2;")]);
    let State::Code(c) = wait(&ask_code(&cfg, &m.setup(false), &code, &[me("?")]).unwrap()) else { panic!() };
    assert!(c.text == "\tА = 2;" && m.sent().len() == 2);
}
