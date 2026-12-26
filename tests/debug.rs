//! Debugging over the socket: a real program under a studio.
use registr::debug::{Event, Go, Place, Studio, Var, VAR};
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
    let v = |n: &str| vars.iter().position(|v| v.depth == 0 && v.name == n).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(vars[v("Отказ")].text, "Ложь");
    let k = v("Строка");
    assert!(vars[k..].iter().any(|v| v.depth == 1 && v.name == "Товар" && v.text == "Кольцо" && v.ty == "СправочникСсылка.Товары"), "{vars:?}");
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
/// The text of `Выполнить` stands on one line of the module: points and steps do not stop in it, calls from it do.
#[test]
fn executed_text_is_one_step() {
    let code = "ОбщийМодуль.Код";
    let base = std::env::temp_dir().join(format!("registr-debug-{}-code.db", std::process::id()));
    let s = Studio::listen([1, 2, 3, 41].map(|l| (code.to_string(), l)).to_vec(), || {}).unwrap();
    let p = cli(&base, "Код.ДляОтладки").env(VAR, s.address()).spawn().unwrap();
    let r = Run { s, p, base, said: Default::default() };
    assert_eq!(r.stop().0, [at("ДляОтладки", 41)]);
    r.s.go(Go::Into);
    let (calls, vars) = r.stop();
    assert_eq!(calls, [at("Удвоить", 9), at("ДляОтладки", 41)]);
    assert!(vars.iter().any(|v| v.name == "Число" && v.text == "6"), "{vars:?}");
    assert_eq!(r.eval(1, "Вычислить(\"А * 10\")").unwrap(), "60");
    r.s.go(Go::Out);
    assert_eq!(r.stop().0, [at("ДляОтладки", 44)]);
    r.s.go(Go::Run);
    r.end();
    assert_eq!(*r.said.borrow(), ["12"]);
}
