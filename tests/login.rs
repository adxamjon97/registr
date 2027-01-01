//! The screen of entry, apart from any window: `registr::login::SignIn` over the base of `tests/rights`.
use registr::interp::Interp;
use registr::login::{SignIn, Start};
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights") }
struct Base(String);
impl Drop for Base { fn drop(&mut self) { for e in ["", ".events"] { let _ = std::fs::remove_file(format!("{}{e}", self.0)); } } }
fn empty(tag: &str) -> Base { Base(std::env::temp_dir().join(format!("registr-login-{tag}-{}.db", std::process::id())).to_string_lossy().into()) }
/// Six users; only `Администратор` has a password, «Пароль1».
fn base(tag: &str) -> Base {
    let b = empty(tag);
    Interp::open(&root(), &b.0).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    b
}
fn ask(b: &Base) -> Box<SignIn> { match SignIn::start(&root(), &b.0).unwrap() { Start::Ask(s) => s, Start::Open(_) => panic!("the base with users opened without a name") } }

#[test]
fn a_base_without_users_opens_at_once() {
    let b = empty("free");
    assert!(matches!(SignIn::start(&root(), &b.0), Ok(Start::Open(i)) if i.user_name().is_empty()));
    assert!(SignIn::start(&root(), "/нет/такой/папки/база.db").is_err());
}
#[test]
fn a_base_with_users_asks_and_checks() {
    let b = base("ask");
    let mut s = ask(&b);
    // the list is for the person: the names, nothing more; the screen begins clean
    assert_eq!(s.names, ["Администратор", "Кладовщик", "Менеджер", "Никто", "Поля", "Сломанный"]);
    assert!(s.name.is_empty() && s.password.is_empty() && s.error.is_empty() && s.failed == 0 && !s.ready());
    assert_eq!(s.offered().len(), 6);
    s.name = "ЕНЕ".into();
    assert_eq!(s.offered(), ["Менеджер"]);
    s.name = " менеджер ".into();
    assert!(s.offered().is_empty());
    s.name.clear();
    // nobody named
    assert!(s.enter().is_none() && s.error.contains("укажите имя") && s.failed == 1);
    // a wrong password: one answer, the password is gone, the name stays
    (s.name, s.password) = ("Администратор".into(), "пароль1".into());
    assert!(s.ready());
    assert!(s.enter().is_none());
    assert_eq!((s.error.as_str(), s.password.as_str(), s.name.as_str(), s.failed), ("Неверное имя пользователя или пароль", "", "Администратор", 2));
    // an unknown name gets the same answer
    (s.name, s.password) = ("Незнакомец".into(), "Пароль1".into());
    assert!(s.enter().is_none());
    assert_eq!(s.error, "Неверное имя пользователя или пароль");
    // the password never gets into a log by `{:?}`
    s.password = "Пароль1".into();
    let d = format!("{s:?}");
    assert!(d.contains("Незнакомец") && !d.contains("Пароль1"), "{d}");
    // the right one: in any case of letters and with spaces around
    (s.name, s.password) = (" администратор ".into(), "Пароль1".into());
    let i = s.enter().expect("the right password opens");
    assert_eq!((i.user_name().as_str(), s.error.as_str(), s.password.as_str()), ("Администратор", "", ""));
    // the screen is spent: the base went to the window
    assert!(!s.ready() && s.enter().is_none());
    // a user without a password enters with an empty one; the same base may be entered from another screen
    let mut s = ask(&b);
    s.name = "Менеджер".into();
    assert_eq!(s.enter().unwrap().user_name(), "Менеджер");
}
/// `REGISTR_USER` and `REGISTR_PASSWORD` are read by `start`: this runs in a process of its own, so as not to disturb the other tests.
#[test]
fn the_environment_names_the_user() {
    let b = base("env");
    let run = |user: &str, password: &str| {
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "environment_inner", "--ignored", "--nocapture"])
            .env("REGISTR_USER", user).env("REGISTR_PASSWORD", password).env("REGISTR_LOGIN_BASE", &b.0).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("OUT ").map(str::to_string)).unwrap_or_default()
    };
    assert_eq!(run("Администратор", "Пароль1"), "open: Администратор");
    assert_eq!(run("Менеджер", ""), "open: Менеджер");
    // named wrongly: the screen comes with the name and the reason, without the password
    assert_eq!(run("Администратор", "нет"), "ask: Администратор | Неверное имя пользователя или пароль | ");
    assert_eq!(run("", "Пароль1"), "ask:  |  | ");
}
#[test]
#[ignore]
fn environment_inner() {
    let Ok(b) = std::env::var("REGISTR_LOGIN_BASE") else { return };
    match SignIn::start(&root(), &b).unwrap() {
        Start::Open(i) => println!("OUT open: {}", i.user_name()),
        Start::Ask(s) => println!("OUT ask: {} | {} | {}", s.name, s.error, s.password),
    }
}
fn soon(what: &str, f: impl Fn() -> bool) { let t = std::time::Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 15, "не дождались: {what}"); std::thread::sleep(std::time::Duration::from_millis(100)) } }
#[test]
fn an_administrator_sees_who_works_and_ends_it() {
    let b = base("seats");
    let enter = |n: &str, p: &str| { let i = Interp::open_as(&root(), &b.0, registr::users::Login::Name { name: n.into(), password: p.into() }).unwrap(); i.sit(&b.0, || {}).unwrap(); i };
    let boss = enter("Администратор", "Пароль1");
    let other = enter("Менеджер", "");
    let s = boss.sessions().unwrap();
    assert_eq!(s.iter().map(|s| (s.number, s.user.as_str(), s.mine)).collect::<Vec<_>>(), [(1, "Администратор", true), (2, "Менеджер", false)]);
    assert!((registr::value::now() - s[1].start).abs() < 60 && !s[1].computer.is_empty());
    // those who may not administer neither see nor end
    assert!(other.sessions().is_err() && other.end_session(s[0].id).is_err());
    assert!(boss.end_session(s[0].id).unwrap_err().to_string().contains("ваш"));
    assert!(!other.act(true));
    boss.end_session(s[1].id).unwrap();
    soon("конец сеанса", || other.act(false));
    soon("сеанс ушёл", || boss.sessions().unwrap().len() == 1);
    assert!(boss.end_session(s[1].id).unwrap_err().to_string().contains("уже"));
    assert!(!boss.act(false));
    drop(other);
    // a place that is free is taken again, and goes with its program
    let third = enter("Менеджер", "");
    assert_eq!(boss.sessions().unwrap()[1].number, 2);
    drop(third);
    assert_eq!(boss.sessions().unwrap().len(), 1);
    let seen = boss.last_seen().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.values().all(|t| (registr::value::now() - t).abs() < 60));
}
#[test]
fn a_window_keeps_users() {
    let b = base("card");
    let i = Interp::open_as(&root(), &b.0, registr::users::Login::Name { name: "Администратор".into(), password: "Пароль1".into() }).unwrap();
    let all = i.users().unwrap();
    let boss = all.iter().find(|u| u.name == "Администратор").unwrap();
    // the last one who administers stays so
    for (roles, enters) in [(vec![], true), (boss.roles.clone(), false)] { assert!(i.save_user(Some(boss.id), &boss.name, "", None, &roles, enters, true).unwrap_err().to_string().contains("хотя бы один")) }
    assert!(i.save_user(None, "менеджер", "", None, &[], true, true).unwrap_err().to_string().contains("уже есть"));
    let id = i.save_user(None, "Лола", "Юсупова Лола", Some("раз"), &boss.roles, true, false).unwrap();
    let enter = |n: &str, p: &str| Interp::open_as(&root(), &b.0, registr::users::Login::Name { name: n.into(), password: p.into() }).is_ok();
    assert!(enter("Лола", "раз"));
    // another name, the same password; then another password
    i.save_user(Some(id), "Лола Ю.", "Юсупова Лола", None, &boss.roles, true, false).unwrap();
    assert!(enter("Лола Ю.", "раз") && !enter("Лола", "раз"));
    i.save_user(Some(id), "Лола Ю.", "Юсупова Лола", Some("два"), &boss.roles, true, false).unwrap();
    assert!(enter("Лола Ю.", "два") && !enter("Лола Ю.", "раз"));
    i.delete_user(id).unwrap();
    assert!(!enter("Лола Ю.", "два") && i.delete_user(boss.id).is_err());
}
#[test]
fn the_first_user_is_the_one_who_works() {
    let b = empty("first");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let i = Interp::open(&root, &b.0).unwrap();
    assert!(i.is_admin());
    assert_eq!(i.roles().iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["Администратор", "Кассир", "Продавец"]);
    assert_eq!(i.would_see(&["Продавец".into()]).unwrap(), ["Продажи", "Склад"]);
    assert_eq!(i.would_see(&["Администратор".into()]).unwrap().len(), 3);
    assert!(i.would_see(&[]).unwrap().is_empty() && registr::sections::interface(&i).len() == 4);
    assert!(i.save_user(None, "Лола", "", Some("1"), &["Продавец".into()], true, true).is_err() && i.user_name().is_empty());
    i.save_user(None, "Анвар", "", Some("1"), &["Администратор".into()], true, true).unwrap();
    assert_eq!(i.user_name(), "Анвар");
    // reports work in their own threads for the same user
    Interp::open_as(&root, &b.0, registr::users::Login::Pass(i.pass())).unwrap();
}

#[test]
fn what_one_holds_others_do_not_change() {
    let b = base("holds");
    let enter = |n: &str, p: &str| { let i = Interp::open_as(&root(), &b.0, registr::users::Login::Name { name: n.into(), password: p.into() }).unwrap(); i.sit(&b.0, || {}).unwrap(); i };
    let run = |i: &Interp, t: &str| i.call_export("Код.Пуск", vec![registr::value::Value::str(t)]).map(|v| i.text(&v).unwrap().to_string()).map_err(|x| x.to_string());
    let (one, two) = (enter("Администратор", "Пароль1"), enter("Администратор", "Пароль1"));
    run(&one, "С = Справочники.Товары.СоздатьЭлемент(); С.Наименование = \"Гвоздь\"; С.Заблокировать(); С.Записать()").unwrap();
    const F: &str = "С = Справочники.Товары.НайтиПоНаименованию(\"Гвоздь\"); О = С.ПолучитьОбъект(); ";
    // kept by a variable of a module that lives between the calls: the storage of a form does it in life
    assert_eq!(run(&one, &format!("{F}ЗаблокироватьДанныеДляРедактирования(С, О.ВерсияДанных, \"форма\"); ЗаблокироватьДанныеДляРедактирования(С, , \"форма\"); О.Записать(); Р = 1")).unwrap(), "1");
    for t in ["О.Записать()", "О.Удалить()", "О.Заблокировать()", "ЗаблокироватьДанныеДляРедактирования(С)"] {
        let x = run(&two, &format!("{F}{t}")).unwrap_err();
        assert!(x.contains("Гвоздь") && x.contains("заблокирован") && x.contains("Администратор"), "{t}: {x}");
    }
    // another owner in the same session is refused, too
    assert!(run(&one, &format!("{F}О.Заблокировать()")).unwrap_err().contains("в этом сеансе"));
    run(&one, &format!("{F}РазблокироватьДанныеДляРедактирования(С, \"другая\")")).unwrap();
    assert!(run(&two, &format!("{F}О.Записать()")).is_err());
    run(&one, "РазблокироватьДанныеДляРедактирования(, \"форма\")").unwrap();
    // an object lets go when nobody has it
    assert_eq!(run(&two, &format!("{F}О.Заблокировать(); О.Заблокировать(); Р = О.Заблокирован()")).unwrap(), "Да");
    two.act(false);
    assert_eq!(run(&one, &format!("{F}О.Заблокировать(); О.Разблокировать(); Б = С.ПолучитьОбъект(); Б.Заблокировать(); Р = О.Заблокирован()")).unwrap(), "Нет");
    // an old version is not held
    assert!(run(&one, &format!("{F}В = О.ВерсияДанных; О.Записать(); ЗаблокироватьДанныеДляРедактирования(С, В)")).unwrap_err().contains("изменены"));
    one.act(false);
    run(&two, &format!("{F}О.Записать()")).unwrap();
    // what a session held is free when it is gone; a program without a window takes a seat by itself
    let job = Interp::open_as(&root(), &b.0, registr::users::Login::Name { name: "Администратор".into(), password: "Пароль1".into() }).unwrap();
    run(&job, &format!("{F}ЗаблокироватьДанныеДляРедактирования(С)")).unwrap();
    assert!(run(&two, &format!("{F}О.Записать()")).is_err());
    drop(job);
    run(&two, &format!("{F}О.Записать()")).unwrap();
}
