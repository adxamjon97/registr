//! Debugging over the socket: a real program under a studio.
use andoza::bsl_text;
use registr::debug::{Event, Go, Place, Point, Stops, Studio, Var, VAR};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const SALE: &str = "Документ.Продажа.ObjectModule";
struct Run { s: Studio, p: Child, base: std::path::PathBuf, said: std::cell::RefCell<Vec<String>> }
impl Drop for Run { fn drop(&mut self) { let _ = self.p.kill(); let _ = self.p.wait(); for e in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{}{e}", self.base.display())); } } }
fn cli(base: &std::path::Path, what: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_registr"));
    c.args(["call", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cfg")]).arg(base).arg(what).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
fn run(name: &str, points: &[(&str, u32)]) -> Run {
    let base = std::env::temp_dir().join(format!("registr-debug-{}-{name}.db", std::process::id()));
    assert!(cli(&base, "Тест.Начать").status().unwrap().success());
    let s = Studio::listen(points.iter().map(|p| (p.0.to_string(), p.1)).collect::<Vec<Place>>(), || {}).unwrap();
    let p = cli(&base, "Тест.ПродатьДваВТранзакции").env(VAR, s.address()).spawn().unwrap();
    Run { s, p, base, said: Default::default() }
}
impl Run {
    fn next(&self) -> Event {
        let e = self.s.events.recv_timeout(Duration::from_secs(10)).expect("the program is silent");
        if let Event::Message(t) = &e { self.said.borrow_mut().push(t.clone()); }
        e
    }
    /// Where it stopped, from the inside out, and the variables there.
    fn stop(&self) -> (Vec<(String, u32)>, Vec<Var>) {
        loop {
            match self.next() {
                Event::Stopped(l) => { let Event::Vars(0, v) = self.next() else { panic!() }; return (l.into_iter().map(|l| (l.method, l.line)).collect(), v); }
                Event::Closed => panic!("the program has ended"),
                _ => {}
            }
        }
    }
    fn eval(&self, level: usize, t: &str) -> Result<String, String> { let n = self.s.eval(level, t); loop { if let Event::Value(k, v) = self.next() { if k == n { return v; } } } }
    fn end(&self) { while self.next() != Event::Closed {} }
}
fn at(m: &str, l: u32) -> (String, u32) { (m.into(), l) }

#[test]
fn stops_at_a_point_and_shows_variables_and_calls() {
    let r = run("point", &[(SALE, 18)]);
    let (calls, vars) = r.stop();
    assert_eq!(calls, [at("ОбработкаПроведения", 18), at("Продать", 37), at("ПродатьДваВТранзакции", 43)]);
    let v = |n: &str| vars.iter().position(|v| v.name == n).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(vars[v("Отказ")].text, "Ложь");
    r.s.parts(vars[v("Строка")].inside, 0);
    let Event::Parts { list, .. } = r.next() else { panic!() };
    assert!(list.iter().any(|v| v.name == "Товар" && v.text == "Кольцо" && v.ty == "СправочникСсылка.Товары"), "{list:?}");
    assert_eq!(r.eval(0, "Строка.Количество * 2 + 1").unwrap(), "3");
    assert_eq!(r.eval(1, "Имя").unwrap(), "\"Кольцо\"");
    assert_eq!(r.eval(0, "Склад.Наименование").unwrap(), "\"Главный\"");
    assert!(r.eval(0, "НетТакой").unwrap_err().contains("НетТакой"));
    assert!(r.eval(0, "1 +").is_err());
    r.s.vars(1);
    let Event::Vars(1, v) = r.next() else { panic!() };
    assert!(v.iter().any(|v| v.name == "Количество" && v.text == "1"));
}
#[test]
fn steps_over_into_and_out() {
    let r = run("step", &[("ОбщийМодуль.Тест", 43)]);
    assert_eq!(r.stop().0, [at("ПродатьДваВТранзакции", 43)]);
    r.s.go(Go::Over);
    assert_eq!(r.stop().0[0], at("ПродатьДваВТранзакции", 44));
    r.s.go(Go::Into);
    assert_eq!(r.stop().0, [at("Продать", 31), at("ПродатьДваВТранзакции", 44)]);
    r.s.go(Go::Over);
    assert_eq!(r.stop().0[0], at("Продать", 32));
    r.s.go(Go::Out);
    // the sale fails, so the way out leads to the handler
    assert_eq!(r.stop().0[0], at("ПродатьДваВТранзакции", 47));
    r.s.go(Go::Run);
    r.end();
    assert!(r.said.borrow().iter().any(|m| m.starts_with("Не хватает: Кольцо")));
}
#[test]
fn points_change_while_stopped_and_stop_ends_the_program_without_writing() {
    let mut r = run("stop", &[("ОбщийМодуль.Тест", 43)]);
    r.stop();
    r.s.points(vec![(SALE.into(), 41)]);
    r.s.go(Go::Run);
    assert_eq!(r.stop().0[0], at("ОбработкаПроведения", 41));
    r.s.go(Go::Stop);
    r.end();
    assert!(!r.p.wait().unwrap().success());
    let o = Command::new(env!("CARGO_BIN_EXE_registr")).args(["query", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cfg")]).arg(&r.base).arg("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К ИЗ Документ.Продажа КАК Д").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "К\n0\n");
}
#[test]
fn the_program_goes_on_when_the_studio_is_gone() {
    let mut r = run("gone", &[(SALE, 18)]);
    r.stop();
    r.s = Studio::listen(vec![], || {}).unwrap();
    let t = std::time::Instant::now();
    while r.p.try_wait().unwrap().is_none() { assert!(t.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
}
#[test]
fn a_stranger_without_the_key_is_not_let_in() {
    use std::io::{Read, Write};
    let s = Studio::listen(vec![], || {}).unwrap();
    let mut c = std::net::TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    c.write_all(b"hello\tguess\n").unwrap();
    let mut b = vec![];
    let _ = c.read_to_end(&mut b);
    assert!(b.is_empty());
    assert!(s.events.recv_timeout(Duration::from_millis(100)).is_err());
}
/// Points of the module do not stop in the text of `Выполнить`, for its lines are its own.
#[test]
fn points_do_not_stop_in_executed_text() {
    let code = "ОбщийМодуль.Код";
    let base = std::env::temp_dir().join(format!("registr-debug-{}-code.db", std::process::id()));
    let s = Studio::listen([1, 2, 3, 9, 41].map(|l| (code.to_string(), l)).to_vec(), || {}).unwrap();
    let p = cli(&base, "Код.ДляОтладки").env(VAR, s.address()).spawn().unwrap();
    let r = Run { s, p, base, said: Default::default() };
    assert_eq!(r.stop().0, [at("ДляОтладки", 41)]);
    r.s.go(Go::Run);
    let (calls, vars) = r.stop();
    assert_eq!(calls, [at("Удвоить", 9), at("Выполнить", 3), at("ДляОтладки", 41)]);
    assert!(vars.iter().any(|v| v.name == "Число" && v.text == "6"), "{vars:?}");
    assert_eq!(r.eval(2, "Вычислить(\"А * 10\")").unwrap(), "60");
    r.s.go(Go::Over);
    r.stop();
    r.s.go(Go::Out);
    assert_eq!(r.stop().0, [at("ДляОтладки", 44)]);
    r.s.go(Go::Run);
    r.end();
    assert_eq!(*r.said.borrow(), ["12"]);
}

// ---- conditions, counts, messages, errors

const CODE: &str = "ОбщийМодуль.Код";
/// A program with a loop in its module: `Код.Цикл`.
fn with(name: &str, method: &str, stops: Stops) -> Run {
    let base = std::env::temp_dir().join(format!("registr-debug-{}-{name}.db", std::process::id()));
    let s = Studio::listen(stops, || {}).unwrap();
    let p = cli(&base, method).env(VAR, s.address()).spawn().unwrap();
    Run { s, p, base, said: Default::default() }
}
fn line_of(text: &str) -> u32 { let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cfg/CommonModules/Код/Ext/Module.bsl")).unwrap(); t.lines().position(|l| l.contains(text)).unwrap() as u32 + 1 }
fn point(line: u32) -> Point { (CODE.to_string(), line).into() }
fn points(p: Point) -> Stops { Stops { points: vec![p], faults: None } }
impl Run {
    /// The error that a stop comes with, and the stop.
    fn fault(&self) -> (String, Vec<(String, u32)>, Vec<Var>) { loop { match self.next() { Event::Fault(t) => { let (c, v) = self.stop(); return (t, c, v) } Event::Closed => panic!("the program has ended"), _ => {} } } }
}
fn value(v: &[Var], n: &str) -> String { v.iter().find(|v| v.name == n).unwrap_or_else(|| panic!("{n}: {v:?}")).text.clone() }

#[test]
fn a_condition_is_counted_in_the_frame() {
    let l = line_of("Сумма = Сумма + Номер;");
    let r = with("when", "Код.Цикл", points(Point { when: "Номер = 7".into(), ..point(l) }));
    let (calls, vars) = r.stop();
    assert_eq!((&calls[0], &*value(&vars, "Номер")), (&at("Цикл", l), "7"));
    r.s.go(Go::Run);
    r.end();
}
#[test]
fn a_condition_that_cannot_be_counted_stops_and_says_why() {
    let l = line_of("Сумма = Сумма + Номер;");
    let r = with("bad", "Код.Цикл", points(Point { when: "НетТакой > 1".into(), ..point(l) }));
    let (text, calls, vars) = r.fault();
    assert!(text.contains("НетТакой > 1") && text.contains("НетТакой"), "{text}");
    assert_eq!((&calls[0], &*value(&vars, "Номер")), (&at("Цикл", l), "1"));
}
#[test]
fn a_point_stops_at_the_pass_that_is_asked() {
    let l = line_of("Сумма = Сумма + Номер;");
    let r = with("nth", "Код.Цикл", points(Point { when: "Номер > 2".into(), nth: 3, ..point(l) }));
    assert_eq!(value(&r.stop().1, "Номер"), "5");
    r.s.go(Go::Run);
    r.end();
}
#[test]
fn a_point_writes_and_does_not_stop() {
    let l = line_of("Сумма = Сумма + Номер;");
    let r = with("say", "Код.Цикл", points(Point { when: "Номер > 8".into(), say: "\"проход \" + Номер".into(), ..point(l) }));
    r.end();
    assert_eq!(*r.said.borrow(), ["проход 9", "проход 10", "55"]);
}
#[test]
fn stops_where_an_error_arises_also_inside_an_attempt() {
    let r = with("fault", "Код.Ошибки", Stops { points: vec![], faults: Some("ДЕЛЕНИЕ".into()) });
    let (text, calls, vars) = r.fault();
    assert!(text.contains("Деление на 0"), "{text}");
    // the first error of the method does not fit the text, the second one arises a call deeper
    assert_eq!(calls, [at("Поделить", line_of("Возврат Что / НаЧто;")), at("Ошибки", line_of("Поделить(Итог, 0)"))]);
    assert_eq!((&*value(&vars, "Что"), &*value(&vars, "НаЧто")), ("5", "0"));
    r.s.go(Go::Run);
    r.end();
    assert_eq!(*r.said.borrow(), ["поймано"]);
}
#[test]
fn any_error_stops_when_no_text_is_given_and_none_when_it_is_off() {
    let r = with("faults", "Код.Ошибки", Stops { points: vec![], faults: Some(String::new()) });
    assert!(r.fault().0.contains("первая"));
    r.s.points(Stops::default());
    r.s.go(Go::Run);
    r.end();
    assert_eq!(*r.said.borrow(), ["поймано"]);
}
#[test]
fn stops_in_the_modules_of_the_session_and_of_the_application() {
    let dir = std::env::temp_dir().join(format!("registr-debug-own-{}", std::process::id()));
    for d in ["Ext", "SessionParameters"] { std::fs::create_dir_all(dir.join("cfg").join(d)).unwrap() }
    std::fs::copy("tests/jobs/SessionParameters/Метка.xml", dir.join("cfg/SessionParameters/Метка.xml")).unwrap();
    std::fs::write(dir.join("cfg/Ext/SessionModule.bsl"), bsl_text! {
        |Процедура УстановкаПараметровСеанса(Имена)
        |  ПараметрыСеанса.Метка = 1;
        |КонецПроцедуры
        |
    }).unwrap();
    std::fs::write(dir.join("cfg/Ext/ManagedApplicationModule.bsl"), bsl_text! {
        |Процедура ПриНачалеРаботыСистемы()
        |  Метка = ПараметрыСеанса.Метка;
        |КонецПроцедуры
        |
    }).unwrap();
    let points: Vec<Place> = [("МодульСеанса", 2), ("МодульУправляемогоПриложения", 2)].map(|p| (p.0.to_string(), p.1)).to_vec();
    let s = Studio::listen(points, || {}).unwrap();
    let base = dir.join("own.db");
    let p = Command::new(env!("CARGO_BIN_EXE_registr")).arg("start").arg(dir.join("cfg")).arg(&base).env(VAR, s.address()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let r = Run { s, p, base, said: Default::default() };
    let mut seen = vec![];
    loop {
        match r.next() {
            Event::Stopped(l) => { seen.push((l[0].module.clone(), l[0].line)); r.s.go(Go::Run) }
            Event::Closed => break,
            _ => {}
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(seen, [at("МодульУправляемогоПриложения", 2), at("МодульСеанса", 2)]);
}

// ---- how fast it runs

impl Run {
    fn measured(&self) -> registr::profile::Data { loop { match self.next() { Event::Measured(d) => return *d.unwrap(), Event::Closed => panic!("the program has ended"), _ => {} } } }
}
fn times(d: &registr::profile::Data, line: u32) -> u64 { d.module(CODE).and_then(|m| m.lines.iter().find(|l| l.line == line)).map_or(0, |l| l.times) }
#[test]
fn a_program_that_ends_gives_what_was_measured_from_its_start() {
    let base = std::env::temp_dir().join(format!("registr-debug-{}-measure.db", std::process::id()));
    let s = Studio::listen(Stops::default(), || {}).unwrap();
    s.measure(true);
    let p = cli(&base, "Код.Цикл").env(VAR, s.address()).spawn().unwrap();
    let r = Run { s, p, base, said: Default::default() };
    let d = r.measured();
    assert_eq!(times(&d, line_of("Сумма = Сумма + Номер;")), 10);
    r.end();
}
#[test]
fn a_measurement_ends_while_the_program_stands_and_has_not_the_time_of_standing() {
    let l = line_of("Сумма = Сумма + Номер;");
    let base = std::env::temp_dir().join(format!("registr-debug-{}-stand.db", std::process::id()));
    let s = Studio::listen(points(Point { when: "Номер = 8".into(), ..point(l) }), || {}).unwrap();
    s.measure(true);
    let p = cli(&base, "Код.Цикл").env(VAR, s.address()).spawn().unwrap();
    let r = Run { s, p, base, said: Default::default() };
    r.stop();
    std::thread::sleep(Duration::from_millis(400));
    r.s.measure(false);
    let first = r.measured();
    assert_eq!(times(&first, l), 8);
    r.s.measure(true);
    std::thread::sleep(Duration::from_millis(400));
    // the code of an expression is not of the program
    assert!(r.eval(0, "Номер + 1").is_ok());
    r.s.go(Go::Run);
    let second = r.measured();
    r.end();
    assert!(first.total().all < 300_000_000 && second.total().all < 300_000_000, "{first:?} {second:?}");
}
