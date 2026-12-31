//! Tokens of access in modules, in `registr http` and from a provider of the test itself.
mod wire;
use andoza::bsl_text;
use registr::form::Ask;
use registr::interp::Interp;
use registr::jwt::{b64, now, sign, Alg};
use registr::service::{Limits, Server};
use sha2::Digest;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wire::{base, fails, is, pem, run, Base};

fn key(n: &str) -> String { pem(&format!("keys/{n}")) }
fn text(n: &str) -> String { std::fs::read_to_string(key(n)).unwrap() }
const SECRET: &str = "секрет из более чем тридцати двух байтов";

#[test]
fn modules_sign_and_check() {
    let b = base();
    let i = b.open("Администратор");
    let read = |n: &str| format!("Ч = Новый ЧтениеТекста(\"{}\"); ", key(n));
    let token = "Т = Новый ТокенДоступа; Т.Заголовки.Вставить(\"kid\", \"1\"); Т.Эмитент = \"registr\"; Т.Получатели.Добавить(\"склад\"); Т.КлючСопоставленияПользователя = \"Kassir\"; Т.ВремяЖизни = 900; Т.ПолезнаяНагрузка.Вставить(\"роль\", 5.5); ";
    for (alg, private, public) in [("RS256", "rsa.pem", "rsa.pub"), ("RS256", "rsa1.pem", "rsa1.pub"), ("ES256", "ec.pem", "ec.pub"), ("ES256", "ec1.pem", "ec.pub"), ("EdDSA", "ed.pem", "ed.pub")] {
        is(&i, &format!("{}З = Ч.Прочитать(); {}О = Ч.Прочитать(); {token}Т.Подписать(АлгоритмПодписиТокенаДоступа.{alg}, З); Д = ПроверитьТокенДоступа(Т, О, \"RS256,ES256,EdDSA\", \"registr\", \"склад\"); Р = Д[\"sub\"] + Д[\"роль\"] + (Д[\"exp\"] - Д[\"iat\"]) + СтрЧислоВхождений(Строка(Т), \".\");", read(private), read(public)), "Kassir5,59002");
        fails(&i, &format!("{}З = Ч.Прочитать(); {token}Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, З);", read(private)), "Ключ не подходит");
        // the public key as a secret
        fails(&i, &format!("{}О = Ч.Прочитать(); {token}Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, О);", read(public)), "Ключ не подходит");
    }
    let hs = format!("К = ПолучитьДвоичныеДанныеИзСтроки(\"{SECRET}\"); {token}Т.ВремяСоздания = ТекущаяДатаСеанса(); Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, К); ");
    is(&i, &format!("{hs}Д = ПроверитьТокенДоступа(Строка(Т), \"{SECRET}\", \"HS256\", \"registr\", \"склад\", 0); Р = Д[\"iss\"] + Д[\"aud\"] + ТипЗнч(Т);"), "registrскладТокенДоступа");
    for (args, x) in [("\"RS256\", \"registr\", \"склад\"", "не разрешён"), ("\"none\", \"registr\", \"склад\"", "алгоритма «none» нет"), ("\"\", \"registr\", \"склад\"", "алгоритмы"), ("\"HS256\", \"другой\", \"склад\"", "эмитент"), ("\"HS256\", \"registr\", \"касса\"", "получател"), ("\"HS256\", \"registr\", \"\"", "получатель"), ("\"HS256\", \"registr\", \"склад\", 3600", "60")] { fails(&i, &format!("{hs}Д = ПроверитьТокенДоступа(Т, К, {args});"), x); }
    fails(&i, &format!("{hs}Д = ПроверитьТокенДоступа(Лев(Строка(Т), СтрДлина(Строка(Т)) - 3), К, \"HS256\", \"registr\", \"склад\");"), "подпись неверна");
    fails(&i, &format!("{token}Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, \"короткий\");"), "32 байтов");
    fails(&i, &format!("{token}Т.Заголовки.Вставить(\"alg\", \"none\"); Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, \"{SECRET}\");"), "другой алгоритм");
    fails(&i, &format!("{token}Т.ПолезнаяНагрузка.Вставить(\"iss\", \"x\"); Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, \"{SECRET}\");"), "iss");
    fails(&i, &format!("Т = Новый ТокенДоступа; Т.Подписать(АлгоритмПодписиТокенаДоступа.HS256, \"{SECRET}\");"), "ВремяЖизни");
    is(&i, "З = Новый HTTPЗапрос(\"/\"); З.Заголовки.Вставить(\"authorization\", \"x\"); З.ДобавитьТокенДоступа(\"a.b-c\"); З.ДобавитьТокенДоступа(\"d.e\"); Р = \"\" + З.Заголовки.Количество() + З.Заголовки[\"Authorization\"];", "1Bearer d.e");
    fails(&i, "З = Новый HTTPЗапрос(\"/\"); З.ДобавитьТокенДоступа(\"a\" + Символы.ПС + \"X: 1\");", "недопустимые");
}

// ---- `registr http`
const XML: &str = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses"><HTTPService><Properties><Name>Кто</Name><RootURL>who</RootURL></Properties><ChildObjects>
<URLTemplate><Properties><Name>Я</Name><Template>/me</Template></Properties><ChildObjects><Method><Properties><Name>Взять</Name><HTTPMethod>GET</HTTPMethod><Handler>Взять</Handler></Properties></Method></ChildObjects></URLTemplate>
</ChildObjects></HTTPService></MetaDataObject>"#;
fn served() -> Base {
    let b = base();
    let d = b.dir.join("HTTPServices");
    std::fs::create_dir_all(d.join("Кто/Ext")).unwrap();
    std::fs::write(d.join("Кто.xml"), XML).unwrap();
    std::fs::write(d.join("Кто/Ext/Module.bsl"), bsl_text! {
        |Функция Взять(Запрос)
        |Ответ = Новый HTTPСервисОтвет(200);
        |Ответ.УстановитьТелоИзСтроки(ИмяПользователя() + "|" + Запрос.Заголовки["Authorization"], "UTF-8", ИспользованиеByteOrderMark.НеИспользовать);
        |Возврат Ответ;
        |КонецФункции
    }).unwrap();
    Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    b
}
fn send(s: &Server, who: &str) -> (u16, String, String) {
    let mut c = TcpStream::connect(s.address()).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
    c.write_all(format!("GET /hs/who/me HTTP/1.1\r\nHost: {}\r\n{who}Connection: close\r\n\r\n", s.address()).as_bytes()).unwrap();
    let mut t = String::new();
    let _ = c.read_to_string(&mut t);
    let (h, b) = t.split_once("\r\n\r\n").unwrap_or((&t, ""));
    (h.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), h.into(), b.into())
}
fn bearer(s: &Server, t: &str) -> (u16, String, String) { send(s, &format!("Authorization: Bearer {t}\r\n")) }
fn token(alg: Alg, k: &str, more: &str, life: i64) -> String { sign(&format!("{{\"alg\":\"{}\",\"kid\":\"k1\"}}", alg.name()), &format!("{{\"iss\":\"https://id.example.ru\",\"aud\":\"склад\",\"exp\":{}{more}}}", now() + life), k.as_bytes(), alg).unwrap() }
fn journal(b: &Base) -> String {
    let i = b.open("Администратор");
    std::thread::sleep(Duration::from_millis(300));
    i.events(&Default::default(), None, 1000).unwrap().iter().map(|e| format!("{}|{}|{}|{}\n", e.event, e.user_name, e.data_text, e.comment)).collect()
}
#[test]
fn a_token_opens_the_server() {
    let b = served();
    let i = b.open("Администратор");
    let s = Server::start(&i, "127.0.0.1:0", Limits { workers: 2, ..Default::default() }).unwrap();
    let ec = text("ec.pem");
    let good = token(Alg::ES256, &ec, ",\"sub\":\"менеджер\"", 100);
    // nobody has named an issuer: it is as if nothing had been said
    let a = bearer(&s, &good);
    assert!(a.0 == 401 && a.1.contains("WWW-Authenticate: Basic") && !a.1.contains("Bearer"), "{}", a.1);
    assert!(i.tokens_by_words(&["add", "https://id.example.ru", "склад", &key("ec.pub")]).unwrap().contains("ES256\tsub -> name"));
    let a = send(&s, "");
    assert!(a.0 == 401 && a.1.contains("WWW-Authenticate: Basic") && a.1.contains("WWW-Authenticate: Bearer realm=\"Registr\"\r\n"), "{}", a.1);
    // the user has not been allowed to
    let a = bearer(&s, &good);
    assert!(a.0 == 401 && a.1.contains("WWW-Authenticate: Bearer realm=\"Registr\", error=\"invalid_token\"") && !a.2.contains("пользовател"), "{}", a.1);
    // without a password he enters by a token all the same
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.Роли.Добавить(\"Администратор\"); П.АутентификацияТокеномДоступа = Истина; П.АутентификацияСтандартная = Ложь; П.АдресЭлектроннойПочты = \"M@example.ru\"; П.Записать();").unwrap();
    for _ in 0..3 { let a = bearer(&s, &good); assert_eq!((a.0, &*a.2), (200, "Менеджер|"), "{}", a.1); }
    assert_eq!(send(&s, &format!("Authorization: Basic {}\r\n", registr::picture::base64("Администратор:Пароль1".as_bytes()))).2, "Администратор|");
    // everything that is wrong is the same answer, and after five of them the wrong ones wait
    let body = good.split('.').nth(1).unwrap();
    let bad = [good[..good.len() - 2].to_string(), format!("{}.{body}.", b64(b"{\"alg\":\"none\"}")), token(Alg::ES256, &ec, ",\"sub\":\"Кладовщик\"", 100), token(Alg::ES256, &ec, ",\"sub\":\"Менеджер\"", -100)];
    for t in &bad { let a = bearer(&s, t); assert_eq!(a.0, 401, "{}", a.1); }
    let a = bearer(&s, &bad[0]);
    assert!(a.0 == 429 && a.1.contains("Retry-After: "), "{}", a.1);
    // the right one does not, nor do names with passwords
    assert_eq!(bearer(&s, &good).0, 200);
    assert_eq!(send(&s, &format!("Authorization: Basic {}\r\n", registr::picture::base64("Кладовщик:".as_bytes()))).2, "Access denied");
    // the pause ends by the clock, a slow server may outlive it: then the answer is again 401
    let refused = |t: &str| matches!(bearer(&s, t).0, 401 | 429);
    // another claim and another property; the settings are heard at once
    i.tokens_by_words(&["add", "https://id.example.ru", "склад", &key("ec.pub"), "email", "email"]).unwrap();
    assert!(refused(&good));
    assert_eq!(bearer(&s, &token(Alg::ES256, &ec, ",\"email\":\"m@example.ru\",\"email_verified\":true", 100)).2, "Менеджер|");
    assert!(refused(&token(Alg::ES256, &ec, ",\"email\":\"m@example.ru\",\"email_verified\":false", 100)));
    // a secret of our own
    let f = b.file("secret.txt");
    std::fs::write(&f, format!("{SECRET}\n")).unwrap();
    let said = i.tokens_by_words(&["add", "https://id.example.ru", "склад", &f]).unwrap();
    assert!(said.contains("HS256") && !said.contains("секрет"));
    assert_eq!(bearer(&s, &token(Alg::HS256, SECRET, ",\"sub\":\"Менеджер\"", 100)).0, 200);
    assert!(refused(&good));
    i.tokens_by_words(&["forget", "https://id.example.ru"]).unwrap();
    assert_eq!(bearer(&s, &good).0, 401);
    for w in [&["add", "x", "y", "http://example.ru/keys"][..], &["add", "x", "y", &key("rsa.pem")], &["add", "x", "y", &key("rsa.pub"), "sub", "password"], &["forget", "x"], &["show"]] { assert!(i.tokens_by_words(w).is_err(), "{w:?}") }
    assert!(b.open("Кладовщик").tokens_by_words(&[]).is_err());
    let j = journal(&b);
    assert!(j.contains("_$Session$_.Authentication|Менеджер||Токен доступа, эмитент https://id.example.ru") && j.contains("Токен доступа: подпись неверна; адрес 127.0.0.1") && j.contains("алгоритм подписи не разрешён") && j.contains("срок действия истёк") && j.contains("нет пользователя"), "{j}");
    // once for the one token, however often it came; the tokens themselves nowhere
    assert_eq!(j.matches("|Менеджер||Токен доступа").count(), 3, "{j}");
    assert!(!j.contains(body) && !j.contains("eyJ"), "{j}");
}

// ---- a provider
#[derive(Default)]
struct State { /** code → what the browser has brought for it */ codes: HashMap<String, HashMap<String, String>>, /** What the provider does wrong. */ fault: &'static str, asked: Vec<(String, String)>, down: bool }
struct Provider { at: String, s: Arc<Mutex<State>> }
fn query(t: &str) -> HashMap<String, String> { t.split('&').filter_map(|p| p.split_once('=')).map(|(n, v)| (n.into(), String::from_utf8(registr::http::unpercent(v, true)).unwrap())).collect() }
fn jwks(k: &str) -> String { use ring::signature::KeyPair; let d = registr::picture::unbase64(&text(k).lines().filter(|l| !l.starts_with('-')).collect::<String>()).unwrap(); let k = ring::signature::EcdsaKeyPair::from_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, &d, &ring::rand::SystemRandom::new()).unwrap(); let p = k.public_key().as_ref().to_vec(); format!("{{\"kty\":\"EC\",\"crv\":\"P-256\",\"use\":\"sig\",\"kid\":\"k1\",\"x\":\"{}\",\"y\":\"{}\"}}", b64(&p[1..33]), b64(&p[33..])) }
fn provider() -> Provider {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let s = Arc::new(Mutex::new(State::default()));
    let (me, st) = (at.clone(), s.clone());
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let mut r = BufReader::new(c);
        let (mut first, mut auth, mut n) = (String::new(), String::new(), 0);
        r.read_line(&mut first).unwrap();
        loop { let mut l = String::new(); if r.read_line(&mut l).unwrap() == 0 || l.trim().is_empty() { break } if let Some(v) = l.trim().strip_prefix("Content-Length: ") { n = v.parse().unwrap() } if let Some(v) = l.trim().strip_prefix("Authorization: ") { auth = v.into() } }
        let mut b = vec![0; n];
        r.read_exact(&mut b).unwrap();
        let b = String::from_utf8(b).unwrap();
        let path = first.split(' ').nth(1).unwrap_or("").to_string();
        let mut s = st.lock().unwrap();
        s.asked.push((path.clone(), format!("{auth} {b}")));
        let (code, out) = if s.down { (500, String::new()) } else { match &*path {
            "/.well-known/openid-configuration" => (200, format!("{{\"issuer\":\"{}\",\"authorization_endpoint\":\"{me}/auth\",\"token_endpoint\":\"{}/token\",\"jwks_uri\":\"{me}/keys\"}}", if s.fault == "issuer" { "https://evil.example.ru" } else { &me }, if s.fault == "plain" { "http://example.ru" } else { &me })),
            "/keys" => (200, format!("{{\"keys\":[{}]}}", jwks("ec.pem"))),
            "/token" => {
                let q = query(&b);
                match &*q["grant_type"] {
                    "authorization_code" => match s.codes.remove(&q["code"]) {
                        Some(a) if a["code_challenge"] == b64(&sha2::Sha256::digest(q["code_verifier"].as_bytes())) && a["redirect_uri"] == q["redirect_uri"] && a["client_id"] == q["client_id"] => {
                            let id = sign("{\"alg\":\"ES256\",\"kid\":\"k1\"}", &format!("{{\"iss\":\"{me}\",\"aud\":\"{}\",\"exp\":{},\"nonce\":\"{}\",\"name\":\"Лола\"}}", if s.fault == "aud" { "другой" } else { &a["client_id"] }, now() + 100, if s.fault == "nonce" { "x" } else { &a["nonce"] }), text("ec.pem").as_bytes(), Alg::ES256).unwrap();
                            (200, format!("{{\"access_token\":\"ДОСТУП\",\"token_type\":\"Bearer\",\"expires_in\":600,\"refresh_token\":\"r1\"{}}}", if s.fault == "none" { String::new() } else { format!(",\"id_token\":\"{id}\"") }))
                        }
                        _ => (400, "{\"error\":\"invalid_grant\"}".into()),
                    },
                    "refresh_token" if q["refresh_token"] == "r1" => (200, "{\"access_token\":\"второй\",\"token_type\":\"bearer\",\"scope\":\"a b\"}".into()),
                    "client_credentials" if auth == format!("Basic {}", registr::picture::base64(b"app%20%D0%BA:p%3Aw")) => (200, format!("{{\"access_token\":\"{}\",\"token_type\":\"Bearer\"}}", q.get("scope").cloned().unwrap_or_default())),
                    _ => (401, "{\"error\":\"invalid_client\",\"error_description\":\"нет\"}".into()),
                }
            }
            _ => (404, String::new()),
        } };
        drop(s);
        let _ = r.get_mut().write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
    });
    Provider { at, s }
}
/// Works as a window does until something is asked or said.
fn wait(i: &Interp) -> (Vec<String>, String) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) {
        let x: Vec<String> = i.app_idle(Instant::now()).into_iter().filter_map(|r| r.err()).map(|x| x.to_string()).collect();
        let links: Vec<String> = i.asks.borrow_mut().drain(..).filter_map(|a| if let Ask::Link(l) = a { Some(l) } else { None }).collect();
        let said = i.messages.borrow_mut().drain(..).map(|m| m.to_string()).chain(x).collect::<Vec<_>>().join("|");
        if !links.is_empty() || !said.is_empty() { return (links, said) }
        assert!(i.idle_at().is_some(), "nobody works");
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("nothing has come")
}
fn get(url: &str) -> String { let (at, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap(); let mut c = TcpStream::connect(at).unwrap(); c.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {at}\r\n\r\n").as_bytes()).unwrap(); let mut t = String::new(); let _ = c.read_to_string(&mut t); t }
fn enc(t: &str) -> String { registr::http::percent(t, "-_.~") }
#[test]
fn a_person_enters_through_the_browser() {
    let b = base();
    let m = b.dir.join("CommonModules/Код/Ext/Module.bsl");
    let p = provider();
    std::fs::write(&m, format!("{}
Асинх Процедура Войти() Экспорт
	Клиент = Новый КлиентOAuth(\"{}\", \"app\");
	Клиент.Области.Добавить(\"openid\");
	Клиент.Области.Добавить(\"profile\");
	Попытка
		О = Ждать Клиент.ВойтиАсинх();
		Второй = Клиент.ОбновитьТокенДоступа(О.ТокенОбновления);
		Сообщить(О.ТокенДоступа + О.ТокенОбновления + О.ДанныеПользователя[\"name\"] + (О.СрокДействия - ТекущаяДатаСеанса() > 500) + О.Области.Количество() + Второй.ТокенДоступа + Второй.ТокенОбновления + Второй.Области[1]);
	Исключение
		Сообщить(\"! \" + КраткоеПредставлениеОшибки(ИнформацияОбОшибке()));
	КонецПопытки;
КонецПроцедуры
Асинх Процедура ВойтиОграниченно() Экспорт
	УстановитьБезопасныйРежим(Истина);
	Клиент = Новый КлиентOAuth(\"{}\", \"app\");
	Попытка Ждать Клиент.ВойтиАсинх(); Исключение Сообщить(\"! \" + КраткоеПредставлениеОшибки(ИнформацияОбОшибке())); КонецПопытки;
КонецПроцедуры
", std::fs::read_to_string(&m).unwrap(), p.at, p.at)).unwrap();
    let i = b.open("Администратор");
    let begin = || -> HashMap<String, String> {
        i.call_export("Код.Войти", vec![]).unwrap();
        let (links, said) = wait(&i);
        assert_eq!((links.len(), &*said), (1, ""));
        let q = query(links[0].strip_prefix(&format!("{}/auth?", p.at)).unwrap());
        assert_eq!((&*q["response_type"], &*q["code_challenge_method"], &*q["scope"], &*q["client_id"]), ("code", "S256", "openid profile", "app"));
        assert!(q["redirect_uri"].starts_with("http://127.0.0.1:") && q["state"].len() == 43 && q["nonce"].len() == 43 && q["code_challenge"].len() == 43);
        q
    };
    let good = |q: &HashMap<String, String>| { p.s.lock().unwrap().codes.insert("ко/д".into(), q.clone()); get(&format!("{}?code={}&state={}", q["redirect_uri"], enc("ко/д"), q["state"])) };
    let q = begin();
    // a browser that only looks, a page that guesses, a connection that says nothing
    let _quiet = TcpStream::connect(q["redirect_uri"].strip_prefix("http://").unwrap().split('/').next().unwrap()).unwrap();
    assert!(get(&q["redirect_uri"].replace("callback", "favicon.ico")).starts_with("HTTP/1.1 404") && get(&format!("{}?code=x&state={}", q["redirect_uri"], "y".repeat(43))).starts_with("HTTP/1.1 404") && get(&format!("{}?error=x&state=", q["redirect_uri"])).starts_with("HTTP/1.1 404"));
    let page = good(&q);
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("Вход выполнен") && page.contains("no-store") && !page.contains("ко/д"), "{page}");
    assert_eq!(wait(&i).1, "ДОСТУПr1ЛолаДа2второйr1b");
    // the door is shut
    assert!(TcpStream::connect(q["redirect_uri"].strip_prefix("http://").unwrap().split('/').next().unwrap()).is_err());
    let q = begin();
    assert!(get(&format!("{}?error=access_denied&error_description=no&state={}", q["redirect_uri"], q["state"])).contains("Вход не выполнен"));
    assert!(wait(&i).1.contains("access_denied no"));
    for (f, x) in [("nonce", "nonce"), ("aud", "получател"), ("none", "нет токена идентификации")] { p.s.lock().unwrap().fault = f; good(&begin()); let t = wait(&i).1; assert!(t.contains(x), "{t}") }
    for (f, x) in [("issuer", "evil"), ("plain", "без шифрования")] { p.s.lock().unwrap().fault = f; i.call_export("Код.Войти", vec![]).unwrap(); let t = wait(&i); assert!(t.0.is_empty() && t.1.contains(x), "{t:?}") }
    p.s.lock().unwrap().fault = "";
    // what a module may not reach, the thread that works for it may not either
    let n = p.s.lock().unwrap().asked.len();
    i.call_export("Код.ВойтиОграниченно", vec![]).unwrap();
    assert!(wait(&i).1.contains("безопасном режиме"));
    assert_eq!(p.s.lock().unwrap().asked.len(), n);
}
#[test]
fn a_program_enters_by_its_secret() {
    let b = base();
    let p = provider();
    let i = b.open("Администратор");
    let c = format!("К = Новый КлиентOAuth(\"{}\", \"app к\", \"p:w\"); К.Области.Добавить(\"склад\"); ", p.at);
    is(&i, &format!("{c}О = К.ПолучитьТокенДоступа(); Р = О.ТокенДоступа + \"|\" + К.СекретКлиента + О.СрокДействия;"), "склад|");
    fails(&i, &format!("{c}К.СекретКлиента = \"x\"; К.ПолучитьТокенДоступа();"), "invalid_client нет");
    fails(&i, &format!("{c}К.СекретКлиента = \"\"; К.ПолучитьТокенДоступа();"), "СекретКлиента");
    for (u, x) in [("http://example.ru", "без шифрования"), ("ftp://example.ru", "https"), ("https://a:b@example.ru", "пароль"), ("https://example.ru/x#y", "знак"), ("http://127.0.0.1.example.ru", "без шифрования"), ("http://127.0.0.1@example.ru", "пароль")] { fails(&i, &format!("К = Новый КлиентOAuth(\"{u}\", \"app\");"), x); }
}
#[test]
fn keys_of_a_provider_from_the_net() {
    let b = served();
    let p = provider();
    let i = b.open("Администратор");
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.Роли.Добавить(\"Администратор\"); П.АутентификацияТокеномДоступа = Истина; П.Записать();").unwrap();
    i.tokens_by_words(&["add", "https://id.example.ru", "склад", &format!("{}/keys", p.at)]).unwrap();
    let s = Server::start(&i, "127.0.0.1:0", Limits { workers: 1, ..Default::default() }).unwrap();
    let good = token(Alg::ES256, &text("ec.pem"), ",\"sub\":\"Менеджер\"", 100);
    // a provider that does not answer is not the fault of the one who asks
    p.s.lock().unwrap().down = true;
    assert_eq!(bearer(&s, &good).0, 503);
    p.s.lock().unwrap().down = false;
    drop(s);
    let s = Server::start(&i, "127.0.0.1:0", Limits { workers: 1, ..Default::default() }).unwrap();
    for _ in 0..3 { let a = bearer(&s, &good); assert_eq!((a.0, &*a.2), (200, "Менеджер|"), "{}", a.1); }
    // an unknown key does not make us ask again and again
    let other = sign("{\"alg\":\"ES256\",\"kid\":\"k2\"}", &format!("{{\"iss\":\"https://id.example.ru\",\"aud\":\"склад\",\"sub\":\"Менеджер\",\"exp\":{}}}", now() + 100), text("ec.pem").as_bytes(), Alg::ES256).unwrap();
    for _ in 0..3 { assert_eq!(bearer(&s, &other).0, 401) }
    assert_eq!(p.s.lock().unwrap().asked.iter().filter(|a| a.0 == "/keys").count(), 2);
    assert!(journal(&b).contains("ключи эмитента не получены"));
}
