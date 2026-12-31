//! Debugging of background jobs, of the text of `Выполнить` and of values: a real program under a studio.
use andoza::bsl_text;
use registr::debug::{Event, Go, Level, Point, Stops, Studio, Var, VAR};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const NAME: &str = "ОбщийМодуль.Задания";
const CODE: &str = bsl_text! {
    |
    |Процедура Главная() Экспорт
    |  Задание = ФоновыеЗадания.Выполнить("Задания.Работа", Параметр(7), , "Пересчёт");
    |  Задание.ОжидатьЗавершенияВыполнения();
    |  Сообщить("готово " + Задание.Состояние);
    |КонецПроцедуры
    |Функция Параметр(Что)
    |  Массив = Новый Массив;
    |  Массив.Добавить(Что);
    |  Возврат Массив;
    |КонецФункции
    |Процедура Работа(Номер) Экспорт
    |  Итог = Номер * 2;
    |  Итог = Итог + 1; // работа
    |  Сообщить("задание " + Итог);
    |КонецПроцедуры
    |
    |Процедура Две() Экспорт
    |  А = ФоновыеЗадания.Выполнить("Задания.Работа", Параметр(1), , "Первое");
    |  Б = ФоновыеЗадания.Выполнить("Задания.Работа", Параметр(2), , "Второе");
    |  А.ОжидатьЗавершенияВыполнения();
    |  Б.ОжидатьЗавершенияВыполнения();
    |  Сообщить("обе");
    |КонецПроцедуры
    |
    |Процедура Отмена() Экспорт
    |  Задание = ФоновыеЗадания.Выполнить("Задания.Работа", Параметр(1), , "Лишнее");
    |  Задание.ОжидатьЗавершенияВыполнения(2);
    |  Задание.Отменить();
    |  Сообщить("отмена " + Задание.ОжидатьЗавершенияВыполнения(5).Состояние);
    |КонецПроцедуры
    |
    |Процедура Сбой() Экспорт
    |  Задание = ФоновыеЗадания.Выполнить("Задания.Делить", , , "Деление");
    |  Задание.ОжидатьЗавершенияВыполнения();
    |  Сообщить("сбой " + Задание.Состояние);
    |КонецПроцедуры
    |Процедура Делить() Экспорт
    |  Х = 1 / 0;
    |КонецПроцедуры
    |
    |Процедура Бегут() Экспорт
    |  Для Н = 1 По 3 Цикл ФоновыеЗадания.Выполнить("Задания.Кружить", , , "Круг " + Н) КонецЦикла;
    |  Кружить();
    |КонецПроцедуры
    |Процедура Кружить() Экспорт
    |  Н = 0;
    |  Пока Истина Цикл
    |    Н = Н + 1; // круг
    |  КонецЦикла;
    |КонецПроцедуры
    |
    |Процедура Запись() Экспорт
    |  НачатьТранзакцию();
    |  Новая = Справочники.Записи.СоздатьЭлемент();
    |  Новая.Наименование = "главная";
    |  Новая.Записать();
    |  Задание = ФоновыеЗадания.Выполнить("Задания.Писать", , , "Запись");
    |  Задание.ОжидатьЗавершенияВыполнения(1);
    |  ЗафиксироватьТранзакцию(); // держит
    |  Сообщить("запись " + Задание.ОжидатьЗавершенияВыполнения().Состояние);
    |  Если Задание.ИнформацияОбОшибке <> Неопределено Тогда Сообщить(Задание.ИнформацияОбОшибке.Описание) КонецЕсли;
    |КонецПроцедуры
    |Процедура Писать() Экспорт
    |  Новая = Справочники.Записи.СоздатьЭлемент();
    |  Новая.Наименование = "задание";
    |  Новая.Записать();
    |КонецПроцедуры
    |
    |Процедура Текст() Экспорт
    |  А = 5;
    |  Выполнить("Б = 1;
    |  |А = А + Б;
    |  |Удвоить(А);"); // текст
    |  В = Вычислить("Удвоить(А)
    |  | + 1"); // выражение
    |  Сообщить("" + А + " " + В);
    |КонецПроцедуры
    |Функция Удвоить(Число)
    |  Число = Число * 2;
    |  Возврат Число;
    |КонецФункции
    |Процедура ОшибкиТекста() Экспорт
    |  Попытка
    |    Выполнить("А = 1;
    |    |Б = А / 0;");
    |  Исключение
    |  КонецПопытки;
    |  Попытка
    |    Б = Вычислить("1 / 0");
    |  Исключение
    |    Сообщить("поймано");
    |  КонецПопытки;
    |КонецПроцедуры
    |
    |Процедура Значения() Экспорт
    |  Большая = Новый ТаблицаЗначений;
    |  Большая.Колонки.Добавить("Номер");
    |  Большая.Колонки.Добавить("Имя");
    |  Для Н = 1 По 250 Цикл Строка = Большая.Добавить(); Строка.Номер = Н; Строка.Имя = "имя " + Н КонецЦикла;
    |  Соот = Новый Соответствие;
    |  Соот.Вставить("ключ", 5);
    |  Структ = Новый Структура("Цена, Список", 10, Новый Массив);
    |  Структ.Список.Добавить("первый");
    |  Новая = Справочники.Записи.СоздатьЭлемент();
    |  Новая.Наименование = "запись";
    |  Новая.Записать();
    |  Ссылка = Новая.Ссылка;
    |  Запрос = Новый Запрос("ВЫБРАТЬ 1 КАК А, 2 КАК Б");
    |  Результат = Запрос.Выполнить();
    |  Число = 1;
    |  Внутри(Структ, Число); // значения
    |  Сообщить("" + Структ.Цена + " " + Структ.Список[0] + " " + Соот["ключ"] + " " + Большая[0].Имя + " " + Число);
    |КонецПроцедуры
    |Процедура Внутри(Что, Число)
    |  Число = Число + 1; // внутри
    |  А = 1;
    |  Выполнить("А = А + 1;
    |  |Число = Число + А;");
    |КонецПроцедуры
    |
    |Процедура Долго() Экспорт
    |  Сумма = 0;
    |  Для Номер = 1 По 3000000 Цикл
    |    Сумма = Сумма + Номер % 7;
    |  КонецЦикла;
    |  Сообщить(Сумма);
    |КонецПроцедуры
    |
};

fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
}
struct Run { s: Option<Studio>, p: Child, dir: PathBuf, said: RefCell<Vec<String>> }
impl Drop for Run { fn drop(&mut self) { let _ = self.p.kill(); let _ = self.p.wait(); let _ = std::fs::remove_dir_all(&self.dir); } }
/// Where a program stands: whose job it is, the error, calls from the inside out and the variables.
struct Stop { job: String, fault: String, calls: Vec<Level>, vars: Vec<Var> }
impl Stop {
    fn lines(&self) -> Vec<(&str, u32)> { self.calls.iter().map(|l| (&*l.method, l.line)).collect() }
    fn at(&self, n: &str) -> usize { self.vars.iter().position(|v| v.name == n).unwrap_or_else(|| panic!("{n}: {:?}", self.vars)) }
    fn value(&self, n: &str) -> &str { &self.vars[self.at(n)].text }
}
fn line_of(mark: &str) -> u32 { CODE.lines().position(|l| l.contains(mark)).unwrap() as u32 + 1 }
fn points(marks: &[&str]) -> Stops { Stops { points: marks.iter().map(|m| Point::from((NAME.to_string(), line_of(m)))).collect(), faults: None } }
fn run(name: &str, method: &str, stops: Stops) -> Run {
    let dir = std::env::temp_dir().join(format!("registr-more-{}-{name}", std::process::id()));
    copy(Path::new("tests/jobs"), &dir.join("cfg"));
    std::fs::write(dir.join("cfg/CommonModules/Задания/Ext/Module.bsl"), CODE).unwrap();
    let s = Studio::listen(stops, || {}).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_registr"));
    c.arg("call").arg(dir.join("cfg")).arg(dir.join("b.db")).arg(format!("Задания.{method}")).env("REGISTR_LOCK_WAIT", "2");
    let p = c.env(VAR, s.address()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    Run { s: Some(s), p, dir, said: Default::default() }
}
impl Run {
    fn studio(&self) -> &Studio { self.s.as_ref().unwrap() }
    fn next(&self) -> Event {
        let e = self.studio().events.recv_timeout(Duration::from_secs(10)).expect("the program is silent");
        if let Event::Message(t) = &e { self.said.borrow_mut().push(t.clone()) }
        e
    }
    fn stop(&self) -> Stop {
        let (mut job, mut fault) = (String::new(), String::new());
        loop {
            match self.next() {
                Event::Job(t) => job = t,
                Event::Fault(t) => fault = t,
                // another thread that runs may say something in between
                Event::Stopped(calls) => loop { match self.next() { Event::Vars(0, vars) => return Stop { job, fault, calls, vars }, Event::Message(_) => {} e => panic!("{e:?}") } },
                Event::Closed => panic!("the program has ended: {:?}", self.said),
                _ => {}
            }
        }
    }
    fn answer(&self, n: u64) -> Result<String, String> { loop { if let Event::Value(k, v) = self.next() { if k == n { return v } } } }
    fn set(&self, inside: u64, at: usize, text: &str) -> Result<String, String> { self.answer(self.studio().set(0, inside, at, text)) }
    fn parts(&self, inside: u64, start: usize) -> (usize, Vec<Var>) {
        self.studio().parts(inside, start);
        loop { if let Event::Parts { of, from, total, list } = self.next() { assert_eq!((of, from), (inside, start)); return (total, list) } }
    }
    fn go(&self, g: Go) { self.studio().go(g) }
    fn end(&self) -> Vec<String> { while self.next() != Event::Closed {} self.said.borrow().clone() }
    /// The program ends by itself soon.
    fn ends(&mut self) { let t = Instant::now(); while self.p.try_wait().unwrap().is_none() { assert!(t.elapsed() < Duration::from_secs(10), "it hangs"); std::thread::sleep(Duration::from_millis(20)) } }
}

// ---- background jobs

#[test]
fn a_job_stops_at_a_point_steps_and_says_what_it_is() {
    let r = run("job", "Главная", points(&["// работа"]));
    let s = r.stop();
    let l = line_of("// работа");
    assert_eq!((&*s.job, s.lines(), s.value("Итог")), ("Пересчёт", vec![("Работа", l)], "14"));
    assert_eq!(r.answer(r.studio().eval(0, "Номер + Итог")).unwrap(), "21");
    r.go(Go::Over);
    let s = r.stop();
    assert_eq!((&*s.job, s.lines(), s.value("Итог")), ("Пересчёт", vec![("Работа", l + 1)], "15"));
    // a step out of the job ends it, and the session that waits goes on
    r.go(Go::Over);
    assert_eq!(r.end(), ["задание 15", "готово Завершено"]);
}
#[test]
fn an_error_in_a_job_stops_it() {
    let r = run("fault", "Сбой", Stops { points: vec![], faults: Some("деление".into()) });
    let s = r.stop();
    assert_eq!((&*s.job, s.fault.contains("Деление на 0"), s.lines()), ("Деление", true, vec![("Делить", line_of("Х = 1 / 0"))]));
    r.go(Go::Run);
    assert_eq!(r.end(), ["сбой ЗавершеноАварийно"]);
}
#[test]
fn jobs_stand_one_after_another() {
    let r = run("two", "Две", points(&["// работа"]));
    let first = r.stop();
    // the other one has come to its point by now, and waits
    std::thread::sleep(Duration::from_millis(500));
    assert!(r.studio().events.try_recv().is_err());
    // a step stays in its thread, though another waits
    r.go(Go::Over);
    assert_eq!(r.stop().job, first.job);
    r.go(Go::Run);
    let second = r.stop();
    let mut both = [first.job, second.job];
    both.sort();
    assert_eq!(both, ["Второе", "Первое"]);
    r.go(Go::Run);
    assert_eq!(r.end().last().unwrap(), "обе");
}
#[test]
fn a_point_that_was_taken_away_does_not_stop_the_one_that_waited() {
    let r = run("away", "Две", points(&["// работа"]));
    r.stop();
    std::thread::sleep(Duration::from_millis(500));
    r.studio().points(Stops::default());
    r.go(Go::Run);
    assert_eq!(r.end().last().unwrap(), "обе");
}
#[test]
fn a_step_over_the_waiting_for_a_job_lets_the_job_stand() {
    let r = run("wait", "Главная", points(&["Задание.ОжидатьЗавершенияВыполнения();", "// работа"]));
    // either thread may be the first
    let first = r.stop();
    if !first.job.is_empty() { r.go(Go::Run); assert_eq!(r.stop().job, ""); }
    r.go(Go::Over);
    if first.job.is_empty() { assert_eq!(r.stop().job, "Пересчёт"); r.go(Go::Run); }
    r.go(Go::Run);
    r.end();
}
#[test]
fn a_job_that_is_cancelled_stands_no_longer() {
    let r = run("cancel", "Отмена", points(&["// работа"]));
    assert_eq!(r.stop().job, "Лишнее");
    while r.next() != Event::Went {}
    assert_eq!(r.end(), ["отмена Отменено"]);
}
#[test]
fn the_end_of_debugging_frees_all_threads() {
    let mut r = run("gone", "Две", points(&["// работа"]));
    r.stop();
    std::thread::sleep(Duration::from_millis(300));
    r.s = None;
    r.ends();
    assert!(r.p.wait().unwrap().success());
}
#[test]
fn stop_ends_all_threads() {
    let mut r = run("stop", "Бегут", points(&["// круг"]));
    r.stop();
    std::thread::sleep(Duration::from_millis(300));
    r.go(Go::Stop);
    r.ends();
    assert!(!r.p.wait().unwrap().success());
}
/// The one that stands keeps its locks: a job that wants them does not hang, it waits as long as always and gets the usual error.
#[test]
fn locks_of_the_one_that_stands_do_not_hang_the_others() {
    let r = run("locks", "Запись", points(&["// держит"]));
    assert_eq!(r.stop().job, "");
    std::thread::sleep(Duration::from_millis(3000));
    r.go(Go::Run);
    let said = r.end();
    assert!(said[0] == "запись ЗавершеноАварийно" && said[1].contains("Конфликт блокировок"), "{said:?}");
}

// ---- the text of Выполнить and Вычислить

#[test]
fn steps_go_into_the_text_and_the_stack_names_it() {
    let r = run("text", "Текст", points(&["Выполнить(\"Б = 1;"]));
    let l = line_of("Выполнить(\"Б = 1;");
    assert_eq!(r.stop().lines(), [("Текст", l)]);
    r.go(Go::Into);
    let s = r.stop();
    assert_eq!((s.lines(), &*s.calls[0].code, &*s.calls[1].code), (vec![("Выполнить", 1), ("Текст", l)], "Б = 1;\nА = А + Б;\nУдвоить(А);", ""));
    r.go(Go::Over);
    r.stop();
    r.go(Go::Over);
    let s = r.stop();
    assert_eq!((s.lines(), s.value("А"), s.value("Б")), (vec![("Выполнить", 3), ("Текст", l)], "6", "1"));
    // the method below has the same variables, without those of the text
    assert_eq!((r.answer(r.studio().eval(1, "А")).unwrap(), r.answer(r.studio().eval(0, "А + Б")).unwrap()), ("6".into(), "7".into()));
    assert!(r.answer(r.studio().eval(1, "Б")).is_err());
    r.go(Go::Into);
    assert_eq!(r.stop().lines(), [("Удвоить", line_of("Число = Число * 2;")), ("Выполнить", 3), ("Текст", l)]);
    r.go(Go::Out);
    // the expression is a call, too
    let l = line_of("В = Вычислить(");
    assert_eq!(r.stop().lines(), [("Текст", l)]);
    r.go(Go::Into);
    assert_eq!(r.stop().lines(), [("Вычислить", 1), ("Текст", l)]);
    r.go(Go::Into);
    assert_eq!(r.stop().lines(), [("Удвоить", line_of("Число = Число * 2;")), ("Вычислить", 1), ("Текст", l)]);
    r.go(Go::Run);
    assert_eq!(r.end(), ["24 25"]);
}
#[test]
fn an_error_in_the_text_stops_at_its_line() {
    let r = run("textfault", "ОшибкиТекста", Stops { points: vec![], faults: Some(String::new()) });
    let s = r.stop();
    assert_eq!((s.lines(), s.value("А")), (vec![("Выполнить", 2), ("ОшибкиТекста", line_of("Выполнить(\"А = 1;"))], "1"));
    r.go(Go::Run);
    // once, though the statement around it hears of the error, too
    assert_eq!(r.stop().lines(), [("Вычислить", 1), ("ОшибкиТекста", line_of("Вычислить(\"1 / 0\")"))]);
    r.go(Go::Run);
    assert_eq!(r.end(), ["поймано"]);
}

// ---- values

#[test]
fn values_open_by_portions() {
    let r = run("values", "Значения", points(&["// значения"]));
    let s = r.stop();
    let inside = |n: &str| s.vars[s.at(n)].inside;
    assert_eq!((s.value("Большая"), inside("Число")), ("(250)", 0));
    let (total, rows) = r.parts(inside("Большая"), 0);
    assert_eq!((total, rows.len(), &*rows[99].name), (250, 100, "[99]"));
    let (_, rows) = r.parts(inside("Большая"), 200);
    assert_eq!((rows.len(), &*rows[49].name), (50, "[249]"));
    let (_, cells) = r.parts(rows[49].inside, 0);
    assert_eq!(cells.iter().map(|c| (&*c.name, &*c.text)).collect::<Vec<_>>(), [("Номер", "250"), ("Имя", "\"имя 250\"")]);
    assert_eq!(r.parts(inside("Большая"), 1000).1, []);
    let (_, m) = r.parts(inside("Соот"), 0);
    assert_eq!((&*m[0].name, &*m[0].text), ("\"ключ\"", "5"));
    // a reference is read when it is opened
    let (_, f) = r.parts(inside("Ссылка"), 0);
    assert!(f.iter().any(|x| x.name == "Наименование" && x.text == "\"запись\""), "{f:?}");
    let (_, rows) = r.parts(inside("Результат"), 0);
    assert_eq!(r.parts(rows[0].inside, 0).1.iter().map(|c| (&*c.name, &*c.text)).collect::<Vec<_>>(), [("А", "1"), ("Б", "2")]);
    assert!(r.set(rows[0].inside, 0, "5").is_err() && r.set(inside("Ссылка"), 0, "5").is_err());
}
#[test]
fn values_change_while_the_program_stands() {
    let r = run("set", "Значения", points(&["// значения", "// внутри"]));
    let s = r.stop();
    let inside = |n: &str| s.vars[s.at(n)].inside;
    assert_eq!(r.set(0, s.at("Число"), "Число + 40").unwrap(), "41");
    let (_, f) = r.parts(inside("Структ"), 0);
    assert_eq!(r.set(inside("Структ"), 0, "20 + 5").unwrap(), "25");
    r.set(f[1].inside, 0, "\"второй\"").unwrap();
    r.set(inside("Соот"), 0, "6").unwrap();
    let (_, rows) = r.parts(inside("Большая"), 0);
    r.set(rows[0].inside, 1, "\"другое\"").unwrap();
    assert!(r.set(0, s.at("Число"), "НетТакой").unwrap_err().contains("НетТакой"));
    r.go(Go::Run);
    let s = r.stop();
    assert_eq!(s.value("Число"), "41");
    // the method that waits keeps its variables
    let n = r.studio().set(1, 0, 0, "1");
    assert!(r.answer(n).unwrap_err().contains("где программа стоит"));
    // inside of the text the variables of the method change
    r.go(Go::Into);
    r.stop();
    r.go(Go::Into);
    r.stop();
    r.go(Go::Into);
    let s = r.stop();
    assert_eq!(s.lines()[0], ("Выполнить", 1));
    r.set(0, s.at("А"), "7").unwrap();
    r.go(Go::Run);
    assert_eq!(r.end(), ["25 второй 6 другое 50"]);
}
