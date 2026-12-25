use registr::interp::Interp;
use registr::objects::Obj;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use registr::users::Login;

const HELP: &str = "registr parse <папка>                       разобрать все .bsl, показать ошибки
registr meta  <конфигурация>                что прочитано
registr call  <конфигурация> <база> <Модуль.Метод>
registr forms <конфигурация> <база>         открыть каждую форму, показать ошибки
registr reports <конфигурация> <база>       сформировать каждый вариант каждого отчета СКД, показать ошибки
registr query <конфигурация> <база> <текст запроса>
registr users <конфигурация> <база>         пользователи базы и их роли
registr user  <конфигурация> <база> <имя> <роль>…  добавить пользователя; пароль: REGISTR_NEW_PASSWORD или строка стандартного ввода
registr backup  <база> <файл>               копия базы; работающим она не мешает
registr restore <файл> <база>               вернуть базу из копии; прежняя останется рядом в файле .old
registr check   <база>                      цел ли файл базы
registr jobs  <конфигурация> <база>         планировщик регламентных заданий: работает, пока его не остановят (Ctrl+C)
--user <имя>                                кто работает, если в базе есть пользователи; пароль: переменная REGISTR_PASSWORD или строка стандартного ввода
<конфигурация>: папка XML, проект EDT или файл .cf (последние два читает edtconv)";

fn main() {
    // deep recursion of BSL code needs a large stack
    let r = std::thread::Builder::new().stack_size(1 << 30).spawn(run).map(|t| t.join());
    match r {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(x))) => { eprintln!("{x}"); std::process::exit(1) }
        _ => std::process::exit(2),
    }
}
fn run() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut who = Login::Env;
    if let Some(k) = a.iter().position(|x| x == "--user") {
        if k + 1 >= a.len() { return Err("--user: нужно имя пользователя".into()); }
        let name = a.drain(k..k + 2).nth(1).unwrap_or_default();
        who = Login::Name { name, password: password("REGISTR_PASSWORD", "Пароль: ")? };
    }
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match a[..] {
        ["parse", dir] => parse(Path::new(dir)),
        ["meta", cfg] => {
            let c = registr::meta::load(&registr::source::xml(Path::new(cfg))?)?;
            for k in registr::meta::Kind::ALL { println!("{}: {}", k.ru(), c.objects.iter().filter(|o| o.kind == k).count()); }
            println!("Общие модули: {}", c.modules.len());
            Ok(())
        }
        ["call", cfg, db, path] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let t = std::time::Instant::now();
            let r = i.call_export(path, vec![]);
            for m in i.messages.borrow().iter() { println!("{m}"); }
            // the process must not end before the jobs it started
            for x in i.finish_jobs() { eprintln!("{x}") }
            let r = r.map_err(|x| x.to_string())?;
            println!("{}", i.text(&r).map_err(|x| x.to_string())?);
            eprintln!("{} мс", t.elapsed().as_millis());
            Ok(())
        }
        ["forms", cfg, db] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            forms(&i);
            Ok(())
        }
        ["reports", cfg, db] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            reports(&i);
            Ok(())
        }
        ["users", cfg, db] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            for u in i.users().map_err(|x| x.to_string())? { println!("{}\t{}{}", u.name, u.roles.join(", "), if u.enters { "" } else { "\tвход запрещен" }) }
            Ok(())
        }
        ["user", cfg, db, name, ref roles @ ..] if !roles.is_empty() => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            i.add_user(name, &password("REGISTR_NEW_PASSWORD", &format!("Пароль для «{name}»: "))?, roles).map_err(|x| x.to_string())?;
            println!("Пользователь «{name}» добавлен");
            Ok(())
        }
        ["backup", db, to] => { let c = registr::keep::save(db, to)?; println!("Копия готова и проверена: {to}, {} КБ, таблиц {}", c.bytes.div_ceil(1024), c.tables); Ok(()) }
        ["restore", from, db] => {
            let (c, old) = registr::keep::restore(from, db)?;
            println!("База восстановлена: {db}, таблиц {}", c.tables);
            if let Some(o) = old { println!("Прежняя база: {}", o.display()) }
            Ok(())
        }
        ["check", db] => { let c = registr::keep::check(db)?; println!("База цела: {} КБ, таблиц {}", c.bytes.div_ceil(1024), c.tables); Ok(()) }
        ["jobs", cfg, db] => {
            let mut s = registr::schedule::Scheduler::start(Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?)?;
            println!("Планировщик заданий запущен");
            for (n, y) in s.jobs()? { println!("  {n}{}", if y { "" } else { ": нет расписания, запускаться не будет" }) }
            loop {
                let now = registr::value::now();
                for x in s.tick(now)? { println!("{} {x}", registr::value::date_text(now, "dd.MM.yyyy HH:mm:ss")) }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        ["query", cfg, db, text] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            for r in i.query(text, &Rc::new(Obj::Struct(Default::default()))).map_err(|x| x.to_string())? {
                println!("{}", r.cols.iter().map(|c| c.0.clone()).collect::<Vec<_>>().join("\t"));
                for row in &r.rows { println!("{}", row.iter().map(|v| i.text(v).unwrap_or_default()).collect::<Vec<_>>().join("\t")); }
            }
            Ok(())
        }
        _ => { println!("{HELP}"); Ok(()) }
    }
}
/// The password is never an argument: other programs see those.
fn password(var: &str, ask: &str) -> Result<String, String> {
    use std::io::{BufRead, IsTerminal};
    if let Ok(p) = std::env::var(var) { return Ok(p); }
    let hide = |on: bool| { let _ = std::process::Command::new("stty").arg(if on { "-echo" } else { "echo" }).status(); };
    let person = std::io::stdin().is_terminal();
    if person { eprint!("{ask}"); hide(true); }
    let mut s = String::new();
    let r = std::io::stdin().lock().read_line(&mut s);
    if person { hide(false); eprintln!(); }
    r.map_err(|x| x.to_string())?;
    Ok(s.trim_end_matches(['\r', '\n']).into())
}
/// Composes each variant of each report that has a schema, with the settings as they are stored.
fn reports(i: &Interp) {
    let (mut all, mut good) = (0, 0);
    let t = std::time::Instant::now();
    for (k, o) in i.cfg.objects.iter().enumerate().filter(|o| o.1.kind == registr::meta::Kind::Report) {
        match i.report_variants(k) {
            Err(x) => println!("{}: {x}", o.name),
            Ok(v) => for (n, _, s) in v { all += 1; match i.compose_variant(k, &s) { Ok(_) => good += 1, Err(x) => println!("{}.{n}: {}", o.name, x.to_string().split_whitespace().collect::<Vec<_>>().join(" ")) } }
        }
    }
    println!("Вариантов: {all}, сформировано без ошибок: {good}, {} мс", t.elapsed().as_millis());
}
/// Creates and opens each form with nothing in it, and reads the data of each element.
fn forms(i: &Interp) {
    use registr::form::{form, What};
    let folders = |d: PathBuf| { let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().join("Ext/Form.xml").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    let mut names: Vec<String> = i.cfg.objects.iter().flat_map(|o| folders(o.dir.join("Forms")).into_iter().map(move |f| format!("{}.{}.Форма.{f}", o.kind.ru(), o.name))).collect();
    names.extend(folders(i.cfg.root.join("CommonForms")).into_iter().map(|f| format!("ОбщаяФорма.{f}")));
    let (mut open, mut blank, mut shown) = (0, 0, 0);
    let t = std::time::Instant::now();
    for n in &names {
        match i.create_form(n, &registr::value::Value::Undefined).and_then(|f| match f { Some(f) => i.show_form(&f).map(|y| y.then_some(f)), None => Ok(None) }) {
            Err(x) => println!("{n}: {x}"),
            Ok(None) => println!("{n}: форма отказалась открыться"),
            Ok(Some(f)) => {
                let mut ok = true;
                let items = form(&f).items.borrow().clone();
                for (k, x) in items.iter().enumerate().filter(|x| !x.1.path.is_empty()) {
                    shown += 1;
                    let r = if x.what == What::Table { i.count_rows(&f, k).map(|_| ()) } else { i.show_value(&f, k, None).map(|_| ()) };
                    if i.table_of(&f, k).is_some() { if i.path_field(&f, &x.path).is_none() { blank += 1; println!("{n}: {}: нет данных «{}»", x.name, x.path) } } else if let Err(e) = r { ok = false; println!("{n}: {}: {e}", x.name) } else if x.what != What::Table && i.path_field(&f, &x.path).is_none() { blank += 1; println!("{n}: {}: нет данных «{}»", x.name, x.path) }
                }
                open += ok as usize;
                let _ = i.close_form(&f, registr::value::Value::Undefined, true);
            }
        }
        i.asks.borrow_mut().clear();
        i.messages.borrow_mut().clear();
    }
    println!("форм {}, открылось без ошибок {open}, полей с данными {shown}, из них не прочитано {blank}, {} мс", names.len(), t.elapsed().as_millis());
}
fn parse(dir: &Path) -> Result<(), String> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if e.file_type().is_ok_and(|t| t.is_dir()) { walk(&p, out) } else if p.extension().is_some_and(|x| x == "bsl") { out.push(p) } } }
    let mut f = vec![];
    walk(dir, &mut f);
    let (mut lines, mut bad) = (0usize, 0usize);
    let t = std::time::Instant::now();
    for p in &f {
        let s = std::fs::read(p).map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&s);
        lines += s.lines().count();
        if let Err(x) = registr::parser::parse_module("", &s, &Default::default()) { bad += 1; println!("{}: {x}", p.strip_prefix(dir).unwrap_or(p).display()); }
    }
    println!("модулей {}, строк {lines}, с ошибкой {bad}, {} мс", f.len(), t.elapsed().as_millis());
    Ok(())
}
