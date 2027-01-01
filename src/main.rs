use registr::interp::Interp;
use registr::objects::Obj;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use registr::users::Login;

const HELP: &str = "registr parse <папка>                       разобрать все .bsl, показать ошибки
registr meta  <конфигурация> [--unread]     что прочитано; --unread: свойства и виды объектов, которые платформа пропускает, с количеством
registr call  <конфигурация> <база> <Модуль.Метод>
registr forms [--cold] <конфигурация> <база>  начать работу и открыть каждую форму, показать ошибки; --cold: без начала работы
registr forms --press <конфигурация> <база>  то же и нажать каждую доступную кнопку каждой формы, каждую на новой форме: на копии базы, потому что кнопки в нее пишут
registr start <конфигурация> <база> [параметр]  начало работы без окна: что открылось и что спросили
registr test  <конфигурация> [<база>] [--filter текст] [--junit файл] [--jobs N]  тесты конфигурации: экспортные процедуры общих модулей с «// @Тест» или &Тест над ними
                                            каждый в транзакции, которая отменяется; без базы: во временной, с базой: на ее копии. Проверки: Проверить.Равно(Факт, Ожидание, Пояснение), .ЭтоИстина и другие. Код возврата 1, если что-то не прошло
registr reports <конфигурация> <база>       сформировать каждый вариант каждого отчета СКД, показать ошибки
registr query <конфигурация> <база> <текст запроса>
registr export <конфигурация> <база> <текст запроса или файл с ним> <файл .parquet|.csv|.csv.gz> [--text]
                                            строки запроса в файл, с правами пользователя; ссылки: идентификаторы, --text: представления
registr ask   <конфигурация> <база> <вопрос> [--rows]  вопрос ИИ-помощнику обычными словами: запрос пишет модель, выполняет Registr с правами пользователя
                                            --rows: только таблица. Настроить: --set here|claude|other|off <модель> [адрес]; ключ: REGISTR_AI_KEY или настройки базы в окне
registr users <конфигурация> <база>         пользователи базы и их роли
registr user  <конфигурация> <база> <имя> <роль>…  добавить пользователя; пароль: REGISTR_NEW_PASSWORD или строка стандартного ввода
registr compare <конфигурация> <другая> [--report файл.html]  чем отличается другая: папка XML, файл .cf, ветка или фиксация git той же папки; код возврата 0: ничем, 3: есть различия
registr checksum <конфигурация>             контрольная сумма конфигурации или расширения: у одинаковых файлов она одна
registr merge <конфигурация> <другая> [--take|--keep|--join] [--links]  внести изменения другой: --join (обычно) соединяет, --take берет новое, --keep оставляет свое; споры (код 3)
                                            и ссылки на то, чего не будет (код 4, --links разрешает), останавливают без изменений; registr merge <конфигурация> --undo вернет последнее
registr usage <конфигурация> <база> [on|off|show]  что люди открывают и чем пользуются: дневные суммы без значений полей, только в этой базе. Пока не включено (on), ничего не пишется
                                            show: суммы по местам без имен, если там не меньше 5 пользователей; не администратору: только свои
registr fill <конфигурация> <база> [--rows 10000] [--seed 1] [--until 31.12.2026] [--add]  придуманные данные для проверок: справочники,
                                            документы с проведением, регистры сведений; то же число --seed дает те же данные;
                                            только в пустую базу, --add: и в ту, где данные есть
registr grow <конфигурация> <новая база> [--limit 1000] [--rows 10000000] [--size 5000]  растить базу до размера, при котором обычные вопросы
                                            к ней длятся дольше --limit миллисекунд; --size: не больше стольких МБ на диске
registr measure <конфигурация> <база> [--limit 1000]  сколько миллисекунд занимают списки, поиск, остатки и обороты; код 1, если что-то дольше предела
registr backup  <база> <файл>               копия базы и ее журнала регистрации; работающим она не мешает
registr restore <файл> <база>               вернуть базу из копии; прежняя останется рядом в файле .old
registr merge <папка> --branch <ветка> [--take|--keep|--join] [--links]  внести ветку git: сначала конфигурации, потом расширения;
                                            фиксацию делаете вы: git commit или git merge --abort
registr check   <база>                      цел ли файл базы и ее журнала регистрации
registr check   <конфигурация> <база> [--repair]  сходятся ли данные: итоги регистров с записями, строки и движения с документами;
                                            --repair: пересчитать неверные итоги; код возврата 1, если есть расхождения
registr check   <конфигурация>              проверить модули: ошибки кода и запросов (таблицы, поля, псевдонимы) строками «модуль:строка текст»; код возврата 1, если есть ошибки
registr check   <конфигурация> --standards  места, где не соблюдены стандарты Registr: «модуль:строка номер название»; код возврата 1, если есть важные.
                                            Пояснение с номером рядом (`// S-1: причина`) означает, что так задумано
registr allow <конфигурация> <база> [--profile имя] …  что разрешено коду вне базы; без слов: показать. Пока ничего не названо, конфигурации разрешено все, внешним файлам ничего
                                            folder <папка> [read] | address <узел[:порт]> | program <команда>: добавить в список; … all: все; … list: только список
                                            code <файл или папка>: внешние отчеты и обработки без безопасного режима; privileged yes|no; forget …: убрать из списка; forget profile
registr ext   <конфигурация> <база> …       расширения конфигурации в этой базе, в порядке применения; без слов: показать. Действуют со следующего запуска
                                            add <файл .cfe или папка XML> [--link]: добавить или обновить; --link: читать папку при каждом запуске (разработчику)
                                            remove|on|off|up|down <имя>: убрать, включить, выключить, применять раньше, позже; check: что не применилось и почему; what <имя>: что оно меняет
registr tokens <конфигурация> <база>        вход в registr http по токенам доступа (Authorization: Bearer); без слов: показать. Пользователю нужно АутентификацияТокеномДоступа
                                            add <эмитент> <получатель> <ключи> [поле токена: sub] [name|email|osuser]; ключи: файл PEM, JWKS или секрет от 32 байтов, либо https-адрес JWKS
                                            forget <эмитент>: убрать
registr provider <конфигурация> <база>      вход в базу через учетную запись организации (OpenID Connect: Keycloak, Entra, Google); без слов: показать настройку и связи
                                            --set <эмитент> <идентификатор клиента> [--mail] [--name <надпись на кнопке>] | off; секрет клиента, если он есть: REGISTR_PROVIDER_SECRET
                                            --mail: при первом входе узнавать пользователя по подтвержденному адресу почты. Адрес возврата у провайдера: http://127.0.0.1/callback с любым портом
                                            bind <пользователь> <идентификатор у провайдера (sub)> | unbind <пользователь>; sub того, кому отказано, есть в журнале регистрации
registr jobs  <конфигурация> <база>         планировщик регламентных заданий: работает, пока его не остановят (Ctrl+C)
registr queue run|once|status|retry <конфигурация> <база> [ид]  сообщения сервисов интеграции: отправлять, пока не остановят; отправить один раз; что ждет; отправить снова
                                            registr http и registr jobs тоже отправляют; попыток: REGISTR_QUEUE_TRIES (50), затем канал стоит до retry; drop … <ид>: снять сообщение
                                            set … <сервис[.канал]> <адрес> [пользователь]: куда; пароль или токен: REGISTR_QUEUE_SECRET или строка стандартного ввода; on|off … <сервис>
                                            другая база registr http принимает по адресу https://узел/queue/<сервис>/<канал>; к адресу сервиса канал добавляется сам
registr http  <конфигурация> <база> [адрес]  HTTP-сервисы конфигурации: http://адрес/hs/<корневой URL>/…; адрес по умолчанию 127.0.0.1:8080; работает, пока его не остановят (Ctrl+C, SIGTERM): принятые запросы доделываются, REGISTR_HTTP_STOP секунд (20)
                                            вход: имя и пароль пользователя базы (Basic) или токен доступа (Bearer, см. registr tokens). Шифрования (TLS) здесь нет: наружу открывайте только через обратный прокси с HTTPS (nginx, Caddy, IIS)
                                            пределы: REGISTR_HTTP_ONLY (корневые URL сервисов, которые отвечают; пусто: все), REGISTR_HTTP_WORKERS (сеансов, 4), REGISTR_HTTP_BODY (МБ в теле запроса, 64), REGISTR_HTTP_TIME (секунд на запрос, 300)
                                            открыть сервис всем: REGISTR_HTTP_GUEST, корневой_URL=пользователь через запятую; запрос без имени получит права этого пользователя
                                            прокси, которым верить в X-Forwarded-For и X-Forwarded-Proto: REGISTR_HTTP_PROXY, адреса через запятую: 127.0.0.1, 10.0.0.0/8
                                            HTTPS без другого веб-сервера: REGISTR_HTTP_CERT и REGISTR_HTTP_KEY, файлы PEM; новый сертификат берётся без перезапуска
                                            /healthz: 200, если сервер работает и база отвечает; входа не просит
                                            /mcp для программ с языковой моделью выключен; включить: REGISTR_HTTP_MCP=1. Страницы других сайтов, которым он открыт: REGISTR_HTTP_ORIGINS, через запятую
registr mcp   <конфигурация> <база>         сервер MCP для программы с языковой моделью (Claude и другие): она сама его запускает и говорит с ним через стандартные потоки. Только чтение, с правами пользователя
                                            вход: REGISTR_USER и REGISTR_PASSWORD или REGISTR_PASSWORD_FILE; время одного вызова: REGISTR_MCP_TIME (секунд, 30)
registr docs  <папка> [конфигурация] …      сайт документации из обычных файлов: справочник языка с примерами, установка, отличия от 1С и страницы каждой конфигурации
                                            на трёх языках, открывается с диска и с любого веб-сервера. Свои тексты: docs/site/<папка конфигурации>/<объект>.<ru|uz|en>.md
registr translate <конфигурация> <ru|en|uz> [новая папка]  слова языка в модулях и запросах на другом языке: код на узбекском отдают в 1С на русском или английском. Имена, строки и пояснения не меняются;
                                            с новой папкой: туда идет вся конфигурация, а своя остается как есть; без нее меняются сами модули. Места, которые нужно посмотреть, печатаются
registr agent <команда>                     связь с центром своей компании, обновления, обратная связь; без команды: список
registr sign  <…>                           выпуск обновления с подписью Ed25519; без слов: как
registr latest <…> | version                запустить платформу, которую поставил агент | номер версии
registr profile <замер.json> [другой.json]  показать замер производительности; два файла: что изменилось. Замер пишет любая команда с переменной REGISTR_PROFILE=<файл.json>; файл с другим именем: сразу текст
                                            --lcov <файл> после замера: выполненные строки модулей для CI (lcov, genhtml)
registr openapi <конфигурация> [файл]       таблица HTTP-сервисов: метод, адрес, функция, параметры, ошибки; с файлом: описание OpenAPI 3.0 для Swagger, Postman и генераторов
                                            --check <адрес> спросить работающий сервер (вызываются только GET), имя и пароль: REGISTR_USER, REGISTR_PASSWORD; --with имя=значение; --server <адрес>
registr publish <через> <имя> [порт]         файл для веб-сервера перед Registr: nginx, apache, caddy, iis; имя: shop.example.ru
registr health [адрес]                      спросить /healthz у сервера на этом компьютере (127.0.0.1:8080); код возврата 0: все хорошо
пароли из файла: REGISTR_PASSWORD_FILE, REGISTR_NEW_PASSWORD_FILE; пароль PostgreSQL, если его нет в адресе базы: REGISTR_PG_PASSWORD или REGISTR_PG_PASSWORD_FILE
--user <имя>                                кто работает, если в базе есть пользователи; пароль: переменная REGISTR_PASSWORD или строка стандартного ввода
<конфигурация>: папка XML, проект EDT или файл .cf (последние два читает edtconv)";

#[cfg(target_env = "musl")]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    // deep recursion of BSL code needs a large stack
    let r = std::thread::Builder::new().stack_size(1 << 30).spawn(run).map(|t| t.join());
    match r {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(x))) => { eprintln!("{x}"); std::process::exit(1) }
        _ => std::process::exit(2),
    }
}
/// `registr openapi`: the table of HTTP services, their description in a file, a check of a server that works.
fn openapi(cfg: &str, words: &[&str]) -> Result<(), String> {
    use registr::openapi::{check, document, rows, table, Asker};
    let (mut at, mut server, mut file, mut with) = (None, None, None, vec![]);
    let mut w = words.iter();
    while let Some(x) = w.next() {
        let mut next = || w.next().copied().ok_or(format!("{x}: нужно значение"));
        match *x {
            "--check" => at = Some(next()?),
            "--server" => server = Some(next()?),
            "--with" => { let v = next()?; let (n, v) = v.split_once('=').ok_or("--with: нужно имя=значение")?; with.push((n.to_string(), v.to_string())) }
            x if x.starts_with("--") => return Err(format!("openapi: непонятное слово {x}")),
            x => file = Some(x),
        }
    }
    let c = registr::meta::load(&registr::source::xml(Path::new(cfg))?)?;
    let all = rows(&c)?;
    if all.is_empty() { return Err("В конфигурации нет HTTP-сервисов".into()) }
    let (said, learned) = match at {
        Some(at) => check(&all, &Asker::new(at, &std::env::var("REGISTR_USER").unwrap_or_default(), &registr::host::secret("REGISTR_PASSWORD")?.unwrap_or_default(), with)?),
        None => Default::default(),
    };
    print!("{}", table(&all, &said));
    if let Some(f) = file {
        std::fs::write(f, document(&c, &all, server.or(at).unwrap_or("http://127.0.0.1:8080"), &learned)?.text()).map_err(|x| format!("{f}: {x}"))?;
        println!("OpenAPI 3.0: {f}");
    }
    let bad = all.iter().enumerate().filter(|(k, r)| !r.wrong.is_empty() || said.get(*k).is_some_and(|x| x.is_bad())).count();
    if bad > 0 { Err(format!("С ошибками: {bad} из {}", all.len())) } else { Ok(()) }
}
/// What a copy has of the event journal.
/// The data of a base agree with each other, or an error that names what does not.
fn audit(cfg: &Path, db: &str, is_repair: bool) -> Result<(), String> {
    use registr::audit::{audit, repair, Fault};
    if is_repair { repair(cfg, db)?.iter().for_each(|name| println!("Итоги посчитаны заново: {name}")) }
    let report = audit(cfg, db)?;
    let lines: Vec<String> = report.findings.iter().map(|finding| match finding.fault {
        Fault::Totals => format!("{}: итоги расходятся с движениями, строк: {}. Исправит --repair", finding.object, finding.count),
        Fault::Rows => format!("{}: строк табличных частей без объекта: {}", finding.object, finding.count),
        Fault::Movements => format!("{}: движений без документа: {}", finding.object, finding.count),
    }).collect();
    if !lines.is_empty() { return Err(lines.join("\n")) }
    println!("Данные сходятся: проверено таблиц {}", report.checked);
    Ok(())
}
fn journal(c: &registr::keep::Copy) -> String { use registr::keep::Events::*; match &c.events { None => String::new(), Kept(n) => format!(", событий журнала {n}"), Bad(x) => format!("\nБез журнала регистрации: {x}") } }
fn run() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    // all its words, `--user` too, are for the other program
    if a.first().is_some_and(|x| x == "latest") { std::process::exit(registr::release::latest(&a[1..].iter().map(|x| x.as_str()).collect::<Vec<_>>())?) }
    let mut who = Login::Env;
    if let Some(k) = a.iter().position(|x| x == "--user") {
        if k + 1 >= a.len() { return Err("--user: нужно имя пользователя".into()); }
        let name = a.drain(k..k + 2).nth(1).unwrap_or_default();
        who = Login::Name { name, password: if a.first().is_some_and(|x| x == "mcp") { registr::host::secret("REGISTR_PASSWORD")?.unwrap_or_default() } else { password("REGISTR_PASSWORD", "Пароль: ")? } };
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
        ["meta", cfg, "--unread"] => { print!("{}", registr::unread::list(&registr::source::xml(Path::new(cfg))?)?); Ok(()) }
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
        ["forms", "--press", cfg, db] => { let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?; begin(&i).map_err(|x| format!("начало работы: {x}"))?; press(&i); Ok(()) }
        ["start", cfg, db, ref rest @ ..] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            if let [text] = rest { i.started_with(text) }
            start(&i)
        }
        ["test", cfg, ref words @ ..] => {
            registr::host::listen();
            let order = registr::bsl_test::Order::by_words(words)?;
            let r = registr::bsl_test::run(&registr::source::xml(Path::new(cfg))?, &order, who)?;
            print!("{}", r.text());
            // a wrong filter in a script must not look like success
            if r.cases.is_empty() { return Err("Тестов не найдено".into()) }
            if r.failed() > 0 { std::process::exit(1) }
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
        ["allow", cfg, db, ref words @ ..] => { println!("{}", Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.allow_by_words(words)?); Ok(()) }
        ["ext", cfg, db, ref words @ ..] => { println!("{}", Interp::open_for_extensions(&registr::source::xml(Path::new(cfg))?, db, who)?.extensions_by_words(words)?); Ok(()) }
        ["tokens", cfg, db, ref words @ ..] => { println!("{}", Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.tokens_by_words(words)?); Ok(()) }
        ["provider", cfg, db, ref words @ ..] => {
            // a wrong path must not make a new empty base
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            let secret = if words.first() == Some(&"--set") { registr::host::secret("REGISTR_PROVIDER_SECRET")? } else { None };
            println!("{}", Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.provider_by_words(words, secret.as_deref())?);
            Ok(())
        }
        ["usage", cfg, db, ref rest @ ..] if matches!(rest, [] | ["on" | "off" | "show"]) => {
            // a wrong path must not make a new empty base
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            println!("{}", Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.usage_by_words(rest.first().unwrap_or(&"show")).map_err(|x| x.to_string())?);
            Ok(())
        }
        ["fill", cfg, db, ref words @ ..] => {
            let order = registr::fill::Order::by_words(words)?;
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let shown = std::cell::Cell::new(0);
            let done = i.fill_base(&order, &|done, whole| { let part = done * 10 / whole.max(1); if part > shown.replace(part) { eprintln!("{} %", part * 10) } })?;
            println!("{}", done.text());
            Ok(())
        }
        ["grow", cfg, db, ref words @ ..] => {
            let growth = registr::fill::Growth::by_words(words)?;
            if db.contains("://") { return Err("registr grow: только для базы в файле".into()) }
            let place = registr::keep::place(db).to_string();
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let size = || std::fs::metadata(&place).map_or(0, |file| file.len());
            let border = i.grow_base(&growth, &size, &|step| eprintln!("{} записей, {} МБ: {:.1} мс", step.rows, step.bytes / 1_000_000, step.slowest()))?;
            println!("{}", border.text());
            Ok(())
        }
        ["measure", cfg, db, ref words @ ..] => {
            // a wrong path must not make a new empty base
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            let limit = registr::measure::limit_of(words)?;
            let found = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?.measure(limit)?;
            println!("{}", found.text());
            if found.is_slow() { std::process::exit(1) }
            Ok(())
        }
        ["backup", db, to] => { let c = registr::keep::save(db, to)?; println!("Копия готова и проверена: {to}, {} КБ, таблиц {}{}", c.bytes.div_ceil(1024), c.tables, journal(&c)); registr::agent::backed_up(); Ok(()) }
        ["restore", from, db] => {
            let (c, old) = registr::keep::restore(from, db)?;
            println!("База восстановлена: {db}, таблиц {}{}", c.tables, journal(&c));
            if let Some(o) = old { println!("Прежняя база: {}", o.display()) }
            Ok(())
        }
        ["compare", ref words @ ..] => std::process::exit(registr::compare_cli::compare(words)?),
        ["checksum", cfg] => { println!("{}", registr::ext::checksum(&registr::source::xml(Path::new(cfg))?)?); Ok(()) }
        ["merge", ref words @ ..] => std::process::exit(registr::compare_cli::merge(words)?),
        ["check", cfg] if Path::new(cfg).is_dir() || cfg.to_lowercase().ends_with(".cf") => check(&registr::source::xml(Path::new(cfg))?),
        ["check", cfg, "--standards"] => standards(&registr::source::xml(Path::new(cfg))?),
        ["check", cfg, db] => audit(&registr::source::xml(Path::new(cfg))?, db, false),
        ["check", cfg, db, "--repair"] => audit(&registr::source::xml(Path::new(cfg))?, db, true),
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
        ["queue", verb, cfg, db, ref words @ ..] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            if verb != "run" { println!("{}", i.queue_by_words(verb, words, &|| password("REGISTR_QUEUE_SECRET", "Пароль или токен: "))?); return Ok(()) }
            registr::host::listen();
            println!("Отправка сообщений запущена");
            i.run_queue(&|x| println!("{} {x}", registr::value::date_text(registr::value::now(), "dd.MM.yyyy HH:mm:ss")))?;
            println!("Отправка сообщений остановлена");
            Ok(())
        }
        ["mcp", cfg, db] => {
            // a wrong path must not make a new empty base
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            registr::mcp::serve(i, &mut std::io::stdin().lock(), &mut std::io::stdout())
        }
        ["docs", out, ref cfgs @ ..] => {
            let start = std::time::Instant::now();
            let b = registr::docs::build(Path::new(out), &cfgs.iter().map(Path::new).collect::<Vec<_>>())?;
            println!("Сайт готов: {out}/index.html, страниц {}, файлов {}, {} КБ, {:.1} с", b.pages, b.files, b.bytes.div_ceil(1024), start.elapsed().as_secs_f64());
            Ok(())
        }
        ["translate", folder, code, ref copy @ ..] if copy.len() < 2 => {
            let to = registr::tongue::Tongue::named(code).ok_or(format!("Язык «{code}»: бывает ru, en или uz"))?;
            if !Path::new(folder).join("Configuration.xml").is_file() { return Err(format!("{folder}: это не папка конфигурации, в ней нет Configuration.xml")) }
            let done = registr::tongue_files::translate(Path::new(folder), to, copy.first().map(Path::new)).map_err(|error| format!("{folder}: {error}"))?;
            done.doubts.iter().for_each(|doubt| println!("{}:{} {}", doubt.file.display(), doubt.line, doubt.text));
            println!("Модулей {}, изменено файлов {}, посмотреть мест {}", done.modules, done.changed, done.doubts.len());
            Ok(())
        }
        ["agent", ref rest @ ..] => registr::agent::command(rest),
        ["sign", ref rest @ ..] => { println!("{}", registr::release::sign_command(rest)?); Ok(()) }
        ["profile", file, "--lcov", to] => {
            let d = registr::profile::Data::load(Path::new(file))?;
            std::fs::write(to, d.lcov()).map_err(|x| format!("{to}: {x}"))?;
            let c = d.coverage();
            println!("Выполнено строк в вызванных модулях: {} из {}, {:.1} %", c.run, c.lines, c.percent());
            Ok(())
        }
        ["profile", file] => { print!("{}", registr::profile::Data::load(Path::new(file))?.report()); Ok(()) }
        ["profile", a, b] => { print!("{}", registr::profile::comparison(&registr::profile::Data::load(Path::new(a))?, &registr::profile::Data::load(Path::new(b))?)); Ok(()) }
        ["version"] => { println!("{}", env!("CARGO_PKG_VERSION")); Ok(()) }
        ["health"] => registr::host::health("127.0.0.1:8080"),
        ["health", at] => registr::host::health(at),
        ["http", cfg, db] | ["http", cfg, db, _] => {
            registr::host::listen();
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let at = a.get(3).copied().unwrap_or("127.0.0.1:8080");
            let s = registr::service::Server::start(&i, &if at.contains(':') { at.to_string() } else if at.parse::<u16>().is_ok() { format!("127.0.0.1:{at}") } else { format!("{at}:8080") }, Default::default())?;
            println!("HTTP-сервисы: {}/hs/", s.origin());
            for x in s.services() { println!("  {x}") }
            if let Some(x) = s.mcp() { println!("MCP: {x}") }
            if !s.address().ip().is_loopback() && !s.origin().starts_with("https") { eprintln!("Внимание: сервер виден другим компьютерам, а шифрования нет: пароли идут открыто. Укажите сертификат в REGISTR_HTTP_CERT и REGISTR_HTTP_KEY или поставьте перед сервером обратный прокси с HTTPS") }
            // the session that has opened the base is not needed any more
            drop(i);
            while registr::host::rest(std::time::Duration::from_secs(3600)) {}
            let wait = std::env::var("REGISTR_HTTP_STOP").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(20);
            println!("HTTP-сервисы: остановка, ответы на принятые запросы ждем до {wait} с");
            let left = s.finish(std::time::Duration::from_secs(wait));
            println!("HTTP-сервисы остановлены{}", if left == 0 { String::new() } else { format!(", прервано запросов: {left}") });
            Ok(())
        }
        ["publish", through, address] | ["publish", through, address, _] => {
            use registr::publish::{Publication, Through};
            let through = Through::read(through).filter(|x| x.is_proxy()).ok_or(format!("publish: «{through}», а нужно nginx, apache, caddy или iis"))?;
            let p = Publication { through, address: address.into(), port: a.get(3).map_or(Ok(8080), |x| x.parse()).map_err(|_| "Порт: число от 1 до 65535")?, ..Default::default() };
            p.check()?;
            print!("{}", p.text());
            Ok(())
        }
        ["openapi", cfg, ref words @ ..] => openapi(cfg, words),
        ["query", cfg, db, text] => {
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            for r in i.query(text, &Rc::new(Obj::Struct(Default::default()))).map_err(|x| x.to_string())? {
                println!("{}", r.cols.iter().map(|c| c.0.clone()).collect::<Vec<_>>().join("\t"));
                for row in &r.rows { println!("{}", row.iter().map(|v| i.text(v).unwrap_or_default()).collect::<Vec<_>>().join("\t")); }
            }
            Ok(())
        }
        ["ask", cfg, db, "--set", place, ref more @ ..] => {
            use registr::ai::{Place, Setup};
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let mut s = i.helper()?;
            s = match place { "off" => Setup { on: false, ..s }, _ => {
                let place = match place { "here" => Place::Here, "claude" => Place::Claude, "other" => Place::Other, x => return Err(format!("--set: here, claude, other или off, а не «{x}»")) };
                s.explain &= s.place == place;
                Setup { on: true, place, model: more.first().unwrap_or(&"").to_string(), url: more.get(1).unwrap_or(&"").to_string(), ..s }
            } };
            i.set_helper(&s)?;
            println!("{}", if s.on { "Помощник включен" } else { "Помощник выключен" });
            Ok(())
        }
        ["ask", cfg, db, text, ref more @ ..] if matches!(more, [] | ["--rows"]) => {
            use registr::ai::{State, Turn};
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let job = i.ask_data(&[Turn { mine: true, text: text.into(), ..Default::default() }])?;
            loop {
                match job.state() {
                    State::Busy(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
                    State::Data(a) => {
                        if more.is_empty() { println!("{}\n\n{}\n", a.text, a.query) }
                        println!("{}", a.columns.join("\t"));
                        for r in &a.rows { println!("{}", r.join("\t")) }
                        if a.more { eprintln!("Показаны не все строки") }
                        return Ok(())
                    }
                    State::Words(t) => { println!("{t}"); return Ok(()) }
                    State::Code(_) => return Ok(()),
                    State::Fault(x) => return Err(x),
                }
            }
        }
        ["export", cfg, db, text, out, ref more @ ..] if matches!(more, [] | ["--text"]) => {
            // a wrong path must not make a new empty base
            if !db.contains("://") && !Path::new(&*registr::keep::place(db)).is_file() { return Err(format!("Базы «{db}» нет")) }
            let text = registr::table_file::query_text(text)?;
            let i = Interp::open_as(&registr::source::xml(Path::new(cfg))?, db, who)?;
            let t = std::time::Instant::now();
            let n = i.export_query(&text, out, !more.is_empty()).map_err(|x| x.to_string())?;
            println!("Готово: {out}, строк {n}, {} КБ, {:.1} с", std::fs::metadata(out).map_or(0, |m| m.len()).div_ceil(1024), t.elapsed().as_secs_f64());
            Ok(())
        }
        _ => { println!("{HELP}"); Ok(()) }
    }
}
/// The start of the work as a window makes it, without the window: what the modules of the application do, which forms they show and what they ask.
fn start(i: &Interp) -> Result<(), String> { let t = std::time::Instant::now(); let (ok, waited) = begin(i)?; println!("{}, {} мс{}", if ok { "работа начата" } else { "конфигурация отказала в начале работы" }, t.elapsed().as_millis(), if waited.is_zero() { String::new() } else { format!(", из них ожидание обработчиков {} мс", waited.as_millis()) }); let n = i.jobs_wait()?; if n > 0 { println!("Планировщик заданий этой базы не работает, а регламентных заданий с расписанием включено {n}. Работу, которую конфигурация оставила им (например, завершение обновления), выполнит: registr jobs <конфигурация> <база>") } Ok(()) }
fn begin(i: &Interp) -> Result<(bool, std::time::Duration), String> { i.begin_alone(&|x| println!("{x}")) }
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
/// Full names of all forms.
fn form_names(i: &Interp) -> Vec<String> {
    let folders = |d: PathBuf| { let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().join("Ext/Form.xml").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    let mut names: Vec<String> = i.cfg.objects.iter().flat_map(|o| folders(o.dir.join("Forms")).into_iter().map(move |f| format!("{}.{}.Форма.{f}", o.kind.ru(), o.name))).collect();
    names.extend(folders(i.cfg.root.join("CommonForms")).into_iter().map(|f| format!("ОбщаяФорма.{f}")));
    names
}
/// Presses the buttons of all forms.
fn press(i: &Interp) {
    let t = std::time::Instant::now();
    let mut p = registr::pressing::Pressed::default();
    form_names(i).iter().for_each(|n| i.press_form(n, &mut p));

    p.faults.iter().for_each(|(at, x)| println!("{at}: {x}"));
    p.unknown.iter().for_each(|(n, c)| println!("не показана стандартная команда {n}: {c}"));
    println!("кнопок нажато {}, с ошибками {}, отказов конфигурации {}, {} мс", p.all, p.faults.len(), p.refused, t.elapsed().as_millis());
}
/// Creates and opens each form with nothing in it, and reads the data of each element.
fn forms(i: &Interp) {
    use registr::form::{form, What};
    let names = form_names(i);
    let (mut open, mut blank, mut shown, mut own) = (0, 0, 0, 0);
    let t = std::time::Instant::now();
    for n in &names {
        match i.create_form(n, &registr::value::Value::Undefined).and_then(|f| match f { Some(f) => i.show_form(&f).map(|y| y.then_some(f)), None => Ok(None) }) {
            // what the configuration says itself is no fault of the program
            Err(x) if x.to_string().contains(&format!("{} Просмотр: ", registr::rights::DENIED)) => { own += 1; println!("{n}: роль не видит форму") }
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
/// Errors of all modules of a configuration, those of the queries in them too.
fn check(root: &Path) -> Result<(), String> {
    let t = std::time::Instant::now();
    let cfg = registr::meta::load(root)?;
    let found = registr::query_check::whole(&cfg)?;

    found.faults.iter().for_each(|(path, f)| println!("{}:{} {}{}", path.display(), f.line, if f.warn { "предупреждение: " } else { "" }, f.text));
    let bad = found.faults.iter().filter(|f| !f.1.warn).count();
    println!("модулей {}, ошибок {bad}, предупреждений {}, {} мс", found.modules, found.faults.len() - bad, t.elapsed().as_millis());
    if bad > 0 { std::process::exit(1) }
    Ok(())
}
/// `registr check <configuration> --standards`: places that do not keep our standards; code 1 when an important one is among them.
fn standards(root: &Path) -> Result<(), String> {
    use registr::docs::rules::{self, Weight};
    let started = std::time::Instant::now();
    let (modules, findings) = registr::standards::whole(root);
    let is_important = |number: &str| rules::find(number).is_some_and(|rule| rule.weight == Weight::Important);
    let title = |number: &str| rules::find(number).map_or("", |rule| rule.title[0]);

    findings.iter().for_each(|(path, finding)| println!("{}:{} {} {}", path.display(), finding.line, finding.rule, title(finding.rule)));
    let important = findings.iter().filter(|(_, finding)| is_important(finding.rule)).count();
    println!("модулей {modules}, важных мест {important}, прочих {}, {} мс", findings.len() - important, started.elapsed().as_millis());
    let counts = registr::standards::count(findings.into_iter().map(|(_, finding)| finding));
    registr::standards::CHECKED.iter().filter_map(|number| counts.get(number).map(|count| (number, count))).for_each(|(number, count)| println!("  {number}  {count}  {}", title(number)));
    if important > 0 { std::process::exit(1) }
    Ok(())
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
