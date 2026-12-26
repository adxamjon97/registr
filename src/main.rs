use registr::interp::Interp;
use registr::objects::Obj;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use registr::users::Login;

const HELP: &str = "registr parse <папка>                       разобрать все .bsl, показать ошибки
registr meta  <конфигурация>                что прочитано
registr call  <конфигурация> <база> <Модуль.Метод>
registr forms [--cold] <конфигурация> <база>  начать работу и открыть каждую форму, показать ошибки; --cold: без начала работы
registr start <конфигурация> <база> [параметр]  начало работы без окна: что открылось и что спросили
registr reports <конфигурация> <база>       сформировать каждый вариант каждого отчета СКД, показать ошибки
registr query <конфигурация> <база> <текст запроса>
registr users <конфигурация> <база>         пользователи базы и их роли
registr user  <конфигурация> <база> <имя> <роль>…  добавить пользователя; пароль: REGISTR_NEW_PASSWORD или строка стандартного ввода
registr backup  <база> <файл>               копия базы и ее журнала регистрации; работающим она не мешает
registr restore <файл> <база>               вернуть базу из копии; прежняя останется рядом в файле .old
registr check   <база>                      цел ли файл базы и ее журнала регистрации
registr allow <конфигурация> <база> [--profile имя] …  что разрешено коду вне базы; без слов: показать. Пока ничего не названо, конфигурации разрешено все, внешним файлам ничего
                                            folder <папка> [read] | address <узел[:порт]> | program <команда>: добавить в список; … all: все; … list: только список
                                            code <файл или папка>: внешние отчеты и обработки без безопасного режима; privileged yes|no; forget …: убрать из списка; forget profile
registr jobs  <конфигурация> <база>         планировщик регламентных заданий: работает, пока его не остановят (Ctrl+C)
registr http  <конфигурация> <база> [адрес]  HTTP-сервисы конфигурации: http://адрес/hs/<корневой URL>/…; адрес по умолчанию 127.0.0.1:8080; работает, пока его не остановят (Ctrl+C, SIGTERM): принятые запросы доделываются, REGISTR_HTTP_STOP секунд (20)
                                            вход: имя и пароль пользователя базы (Basic). Шифрования (TLS) здесь нет: наружу открывайте только через обратный прокси с HTTPS (nginx, Caddy, IIS)
                                            пределы: REGISTR_HTTP_WORKERS (сеансов, 4), REGISTR_HTTP_BODY (МБ в теле запроса, 64), REGISTR_HTTP_TIME (секунд на запрос, 300)
                                            прокси, которым верить в X-Forwarded-For и X-Forwarded-Proto: REGISTR_HTTP_PROXY, адреса через запятую: 127.0.0.1, 10.0.0.0/8
                                            /healthz: 200, если сервер работает и база отвечает; входа не просит
registr health [адрес]                      спросить /healthz у сервера на этом компьютере (127.0.0.1:8080); код возврата 0: все хорошо
пароли из файла: REGISTR_PASSWORD_FILE, REGISTR_NEW_PASSWORD_FILE; пароль PostgreSQL, если его нет в адресе базы: REGISTR_PG_PASSWORD или REGISTR_PG_PASSWORD_FILE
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
/// What a copy has of the event journal.
fn journal(c: &registr::keep::Copy) -> String { use registr::keep::Events::*; match &c.events { None => String::new(), Kept(n) => format!(", событий журнала {n}"), Bad(x) => format!("\nБез журнала регистрации: {x}") } }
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
            // modules prepare their session at the start: without it every form that asks for a parameter of the application fails
            begin(&i).map_err(|x| format!("начало работы: {x}"))?;
            forms(&i);
            Ok(())
        }
        ["forms", "--cold", cfg, db] => { forms(&Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?); Ok(()) }
        ["start", cfg, db, ref rest @ ..] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            if let [text] = rest { i.started_with(text) }
            start(&i)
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
        ["allow", cfg, db, ref words @ ..] => { println!("{}", Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.allow_by_words(words)?); Ok(()) }
        ["backup", db, to] => { let c = registr::keep::save(db, to)?; println!("Копия готова и проверена: {to}, {} КБ, таблиц {}{}", c.bytes.div_ceil(1024), c.tables, journal(&c)); Ok(()) }
        ["restore", from, db] => {
            let (c, old) = registr::keep::restore(from, db)?;
            println!("База восстановлена: {db}, таблиц {}{}", c.tables, journal(&c));
            if let Some(o) = old { println!("Прежняя база: {}", o.display()) }
            Ok(())
        }
        ["check", db] => { let c = registr::keep::check(db)?; println!("База цела: {} КБ, таблиц {}{}", c.bytes.div_ceil(1024), c.tables, journal(&c)); if let registr::keep::Events::Bad(_) = c.events { return Err("Журнал регистрации поврежден: сама база работает и без него, поврежденный файл отложит при первой записи".into()) } Ok(()) }
        ["jobs", cfg, db] => {
            registr::host::listen();
            let mut s = registr::schedule::Scheduler::start(Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?)?;
            println!("Планировщик заданий запущен");
            for (n, y) in s.jobs()? { println!("  {n}{}", if y { "" } else { ": нет расписания, запускаться не будет" }) }
            loop {
                let now = registr::value::now();
                for x in s.tick(now)? { println!("{} {x}", registr::value::date_text(now, "dd.MM.yyyy HH:mm:ss")) }
                // what works now is finished as the scheduler goes
                if !registr::host::rest(std::time::Duration::from_secs(1)) { println!("Планировщик заданий остановлен"); return Ok(()) }
            }
        }
        ["health"] => registr::host::health("127.0.0.1:8080"),
        ["health", at] => registr::host::health(at),
        ["http", cfg, db] | ["http", cfg, db, _] => {
            registr::host::listen();
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let at = a.get(3).copied().unwrap_or("127.0.0.1:8080");
            let s = registr::service::Server::start(&i, &if at.contains(':') { at.to_string() } else if at.parse::<u16>().is_ok() { format!("127.0.0.1:{at}") } else { format!("{at}:8080") }, Default::default())?;
            println!("HTTP-сервисы: http://{}/hs/", s.address());
            for x in s.services() { println!("  {x}") }
            if !s.address().ip().is_loopback() { eprintln!("Внимание: сервер виден другим компьютерам, а шифрования здесь нет: пароли идут открыто. Поставьте перед ним обратный прокси с HTTPS") }
            // the session that has opened the base is not needed any more
            drop(i);
            while registr::host::rest(std::time::Duration::from_secs(3600)) {}
            let wait = std::env::var("REGISTR_HTTP_STOP").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(20);
            println!("HTTP-сервисы: остановка, ответы на принятые запросы ждем до {wait} с");
            let left = s.finish(std::time::Duration::from_secs(wait));
            println!("HTTP-сервисы остановлены{}", if left == 0 { String::new() } else { format!(", прервано запросов: {left}") });
            Ok(())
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
/// The start of the work as a window makes it, without the window: what the modules of the application do, which forms they show and what they ask.
fn start(i: &Interp) -> Result<(), String> { let t = std::time::Instant::now(); let (ok, waited) = begin(i)?; println!("{}, {} мс{}", if ok { "работа начата" } else { "конфигурация отказала в начале работы" }, t.elapsed().as_millis(), if waited.is_zero() { String::new() } else { format!(", из них ожидание обработчиков {} мс", waited.as_millis()) }); Ok(()) }
fn begin(i: &Interp) -> Result<(bool, std::time::Duration), String> {
    let (t, mut waited) = (std::time::Instant::now(), std::time::Duration::ZERO);
    let r = i.begin_work();
    let tell = || {
        if let Err(x) = i.ended_all() { println!("ошибка: {x}") }
        for m in i.messages.borrow_mut().drain(..) { println!("сообщение: {m}") }
        for a in std::mem::take(&mut *i.asks.borrow_mut()) {
            use registr::form::{form, Ask};
            println!("{}", match a {
                Ask::Open(f) => format!("форма: {}", form(&f).def.name), Ask::Close(f) => format!("закрыта: {}", form(&f).def.name), Ask::Question { text, buttons, .. } => format!("вопрос: {text} [{}]", buttons.iter().map(|b| b.1.as_str()).collect::<Vec<_>>().join(", ")),
                Ask::Warning { text, .. } => format!("предупреждение: {text}"), Ask::Link(l) => format!("переход: {l}"), _ => "окно ждет ответа".into(),
            })
        }
    };
    tell();
    let ok = r.map_err(|x| x.to_string())?;
    // handlers that wait a moment belong to the start, too
    while ok && t.elapsed() < std::time::Duration::from_secs(60) {
        let Some(at) = i.idle_at().filter(|at| *at < std::time::Instant::now() + std::time::Duration::from_secs(2)) else { break };
        let rest = at.saturating_duration_since(std::time::Instant::now());
        waited += rest;
        std::thread::sleep(rest);
        let now = std::time::Instant::now();
        for x in i.app_idle(now).into_iter().chain(i.idle(now).into_iter().map(|x| x.1)) { if let Err(x) = x { println!("ошибка: {x}") } }
        tell();
        if let Some(l) = i.leaving() { println!("завершение работы{}", if l.again { ", затем новый запуск" } else { "" }); break }
    }
    for x in i.finish_jobs() { println!("ошибка задания: {x}") }
    tell();
    Ok((ok, waited))
}
/// The password is never an argument: other programs see those.
fn password(var: &str, ask: &str) -> Result<String, String> {
    use std::io::{BufRead, IsTerminal};
    if let Some(p) = registr::host::secret(var)? { return Ok(p); }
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
    let (mut open, mut blank, mut shown, mut own) = (0, 0, 0, 0);
    let t = std::time::Instant::now();
    for n in &names {
        match i.create_form(n, &registr::value::Value::Undefined).and_then(|f| match f { Some(f) => i.show_form(&f).map(|y| y.then_some(f)), None => Ok(None) }) {
            // what the configuration says itself is no fault of the program
            Err(x) => { if x.raised() { own += 1; println!("{n}: отказ конфигурации: {x}") } else { println!("{n}: {x}") } }
            Ok(None) => { own += 1; println!("{n}: форма отказалась открыться") }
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
    println!("форм {}, открылось без ошибок {open}, конфигурация не открывает сама {own}, с ошибками {}, полей с данными {shown}, из них не прочитано {blank}, {} мс", names.len(), names.len() - open - own, t.elapsed().as_millis());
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
