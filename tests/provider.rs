//! Entry to a base by the account of an organisation, with a provider of the test itself on 127.0.0.1.
mod wire;
use registr::interp::Interp;
use registr::jwt::{b64, now, sign, Alg};
use registr::login::{SignIn, Start};
use registr::provider::{offer, Proof, Provider, Signing, Step};
use registr::users::Login;
use ring::signature::{EcdsaKeyPair, KeyPair, RsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use sha2::Digest;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wire::{base, pem, run, Base};

type Words = HashMap<String, String>;
/// `fault`: what is wrong this time; `who`: claims about the person; `asked`: what the browser was sent with.
#[derive(Default)]
struct State { fault: &'static str, who: String, asked: Words, paths: Vec<String>, secret: String }
struct Idp { at: String, s: Arc<Mutex<State>> }
fn text(n: &str) -> String { std::fs::read_to_string(pem(&format!("keys/{n}"))).unwrap() }
fn der(n: &str) -> Vec<u8> { registr::picture::unbase64(&text(n).lines().filter(|l| !l.starts_with('-')).collect::<String>()).unwrap() }
fn words(t: &str) -> Words { t.split('&').filter_map(|p| p.split_once('=')).map(|(n, v)| (n.into(), String::from_utf8(registr::http::unpercent(v, true)).unwrap())).collect() }
fn jwks() -> String {
    let p = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der("ec.pem"), &ring::rand::SystemRandom::new()).unwrap().public_key().as_ref().to_vec();
    // RFC 8017: a sequence of the modulus of 2048 bits and 65537
    let r = RsaKeyPair::from_pkcs8(&der("rsa.pem")).unwrap().public_key().as_ref().to_vec();
    assert_eq!(r.len(), 270);
    format!("{{\"keys\":[{{\"kty\":\"EC\",\"crv\":\"P-256\",\"use\":\"sig\",\"kid\":\"e\",\"x\":\"{}\",\"y\":\"{}\"}},{{\"kty\":\"RSA\",\"use\":\"sig\",\"kid\":\"r\",\"n\":\"{}\",\"e\":\"AQAB\"}}]}}", b64(&p[1..33]), b64(&p[33..]), b64(&r[9..265]))
}
/// The token of identity, spoilt as `fault` says.
fn identity(me: &str, s: &State) -> String {
    let f = |n: &str| s.fault == n;
    let mut c = format!("\"iss\":\"{}\",\"nonce\":\"{}\",{}", if f("iss") { "https://evil.example.ru" } else { me }, if f("nonce") { "x" } else { &s.asked["nonce"] }, s.who);
    c += match s.fault { "aud" => ",\"aud\":\"other\"", "two" => ",\"aud\":[\"registr\",\"other\"]", "azp" => ",\"aud\":\"registr\",\"azp\":\"other\"", _ => ",\"aud\":\"registr\"" };
    c += &format!(",\"exp\":{}", now() + if f("exp") { -100 } else { 100 });
    if !f("noiat") { c += &format!(",\"iat\":{}", now() + match s.fault { "iat" => -5000, "early" => 5000, _ => 0 }) }
    let c = format!("{{{c}}}");
    let ec = |kid: &str| sign(&format!("{{\"alg\":\"ES256\",\"kid\":\"{kid}\"}}"), &c, text("ec.pem").as_bytes(), Alg::ES256).unwrap();
    match s.fault {
        "rsa" => sign("{\"alg\":\"RS256\",\"kid\":\"r\"}", &c, text("rsa.pem").as_bytes(), Alg::RS256).unwrap(),
        "none" => format!("{}.{}.", b64(b"{\"alg\":\"none\"}"), b64(c.as_bytes())),
        "sign" => { let t = ec("e"); let (h, _) = t.rsplit_once('.').unwrap(); format!("{h}.{}", b64(&[7; 64])) }
        "kid" => ec("unknown"),
        // the open key of the provider as a secret
        "hmac" => sign("{\"alg\":\"HS256\",\"kid\":\"r\"}", &c, &[5; 32], Alg::HS256).unwrap(),
        _ => ec("e"),
    }
}
fn idp() -> Idp {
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
        let path = first.split(' ').nth(1).unwrap_or("").to_string();
        let mut s = st.lock().unwrap();
        s.paths.push(path.clone());
        let (code, out) = match &*path {
            "/.well-known/openid-configuration" => (200, format!("{{\"issuer\":\"{me}{}\",\"authorization_endpoint\":\"{me}/auth\",\"token_endpoint\":\"{}/token\",\"jwks_uri\":\"{me}/keys\"}}", if s.fault == "issuer" { "/" } else { "" }, if s.fault == "plain" { "http://id.example.ru" } else { &me })),
            "/keys" => (200, jwks()),
            "/token" => {
                let q = words(&String::from_utf8(b).unwrap());
                let good = q["grant_type"] == "authorization_code" && q["code"] == "код" && q["redirect_uri"] == s.asked["redirect_uri"] && s.asked["code_challenge"] == b64(&sha2::Sha256::digest(q["code_verifier"].as_bytes())) && (s.secret.is_empty() && q["client_id"] == "registr" || !s.secret.is_empty() && auth == format!("Basic {}", registr::picture::base64(format!("registr:{}", s.secret).as_bytes())));
                if good { (200, format!("{{\"access_token\":\"ACCESSTOKEN\",\"token_type\":\"Bearer\",\"id_token\":\"{}\"}}", identity(&me, &s))) } else { (400, "{\"error\":\"invalid_grant\"}".into()) }
            }
            _ => (404, String::new()),
        };
        drop(s);
        let _ = r.get_mut().write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
    });
    Idp { at, s }
}
fn get(url: &str) -> String { let (at, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap(); let mut c = TcpStream::connect(at).unwrap(); c.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {at}\r\n\r\n").as_bytes()).unwrap(); let mut t = String::new(); let _ = c.read_to_string(&mut t); t }
fn next(s: &Signing) -> Step { let t = Instant::now(); loop { match s.step() { Step::Busy => { assert!(t.elapsed() < Duration::from_secs(20), "nothing has come"); std::thread::sleep(Duration::from_millis(10)) } x => return x } } }
impl Idp {
    fn set(&self, fault: &'static str, who: &str) { let mut s = self.s.lock().unwrap(); s.fault = fault; s.who = who.into() }
    /// Begins an entry and gives what the browser is sent with.
    fn begin(&self, b: &Base) -> (Signing, Words) {
        let s = Signing::start(&b.at, || ()).unwrap();
        let Step::Browser(url) = next(&s) else { panic!("no address") };
        let q = words(url.strip_prefix(&format!("{}/auth?", self.at)).unwrap());
        self.s.lock().unwrap().asked = q.clone();
        (s, q)
    }
    /// The whole way of a person who is known to the provider.
    fn proof(&self, b: &Base) -> Result<Proof, String> {
        let (s, q) = self.begin(b);
        assert!(get(&format!("{}?code={}&state={}", q["redirect_uri"], registr::http::percent("код", ""), q["state"])).starts_with("HTTP/1.1 200"));
        let Step::Done(r) = next(&s) else { panic!("not the end") };
        r
    }
    fn setup(&self) -> Provider { Provider { issuer: self.at.clone(), client: "registr".into(), name: "Организация".into(), ..Default::default() } }
}
fn enter(b: &Base, p: Proof) -> Result<String, String> { Interp::open_as(&b.dir, &b.at, Login::Provider(p)).map(|i| i.user_name()) }
fn ready() -> (Base, Interp, Idp) { let b = base(); Interp::open(&b.dir, &b.at).unwrap().call_export("Тест.Начать", vec![]).unwrap(); let i = b.open("Администратор"); (b, i, idp()) }
fn journal(i: &Interp) -> String { std::thread::sleep(Duration::from_millis(300)); i.events(&Default::default(), None, 1000).unwrap().iter().map(|e| format!("{}|{}|{}|{}\n", e.event, e.user_name, e.data_text, e.comment)).collect() }

#[test]
fn a_bound_person_enters() {
    let (b, i, p) = ready();
    // off until an administrator has named somebody
    assert_eq!(offer(&b.at), Ok(None));
    assert!(matches!(next(&Signing::start(&b.at, || ()).unwrap()), Step::Done(Err(x)) if x.contains("не настроен")));
    p.s.lock().unwrap().secret = "s3cret".into();
    i.set_provider(Some(&p.setup()), Some("s3cret")).unwrap();
    assert_eq!(offer(&b.at), Ok(Some("Организация".into())));
    p.set("", "\"sub\":\"u-1\"");
    // nobody is made, nobody is guessed
    let before = i.users().unwrap().len();
    assert!(enter(&b, p.proof(&b).unwrap()).unwrap_err().contains("не связана"));
    assert_eq!(i.users().unwrap().len(), before);
    i.bind_account("менеджер", Some("u-1")).unwrap();
    assert_eq!(i.accounts().unwrap(), [("Менеджер".to_string(), "u-1".to_string())]);
    let proof = p.proof(&b).unwrap();
    assert_eq!(enter(&b, proof.clone()).unwrap(), "Менеджер");
    // the same with a key of the other kind, through the screen of entry
    p.set("rsa", "\"sub\":\"u-1\"");
    let Start::Ask(mut s) = SignIn::start(&b.dir, &b.at).unwrap() else { panic!("the base asks nobody") };
    assert_eq!(s.enter_proved(p.proof(&b).unwrap()).unwrap().user_name(), "Менеджер");
    // letters of `sub` differ in case
    p.set("", "\"sub\":\"U-1\"");
    let Start::Ask(mut s) = SignIn::start(&b.dir, &b.at).unwrap() else { panic!("the base asks nobody") };
    assert!(s.enter_proved(p.proof(&b).unwrap()).is_none() && s.error.contains("не связана") && s.failed == 1);
    // an account has one user, and a stranger may not change anything
    assert!(i.bind_account("Кладовщик", Some("u-1")).unwrap_err().contains("другим пользователем"));
    let k = b.open("Кладовщик");
    assert!(k.bind_account("Кладовщик", Some("u-2")).is_err() && k.set_provider(None, None).is_err() && k.accounts().is_err() && k.provider_by_words(&[], None).is_err());
    // one who is shut out is not let in; by this way alone he may be
    let change = |t: &str| run(&i, &format!("П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); {t} П.Записать();")).unwrap();
    change("П.АутентификацияСтандартная = Ложь;");
    assert!(enter(&b, proof.clone()).is_err());
    change("П.АутентификацияOpenIDConnect = Истина;");
    assert_eq!(enter(&b, proof.clone()).unwrap(), "Менеджер");
    assert!(Interp::open_as(&b.dir, &b.at, Login::Name { name: "Менеджер".into(), password: String::new() }).is_err());
    // a proof for another client, or when there is no provider any more
    i.set_provider(Some(&Provider { client: "другой".into(), ..p.setup() }), None).unwrap();
    assert!(enter(&b, proof.clone()).unwrap_err().contains("устарел") && !i.provider().unwrap().unwrap().secret);
    i.set_provider(None, None).unwrap();
    assert!(enter(&b, proof.clone()).unwrap_err().contains("устарел"));
    i.set_provider(Some(&p.setup()), None).unwrap();
    // a user who is gone takes his account along
    change("П.Удалить(); П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"Новый\";");
    assert!(enter(&b, proof).unwrap_err().contains("не связана") && i.accounts().unwrap().is_empty());
    let j = journal(&i);
    assert!(j.contains(&format!("_$Session$_.Authentication|Менеджер||Провайдер {}, учётная запись «u-1»", p.at)) && j.contains("_$Session$_.AuthenticationError|") && j.contains("учётная запись «U-1»: не связана") && j.contains("пользователю запрещён вход"), "{j}");
    assert!(!j.contains("eyJ") && !j.contains("ACCESSTOKEN") && !j.contains("s3cret"), "{j}");
}

#[test]
fn a_spoilt_answer_opens_nothing() {
    let (b, i, p) = ready();
    i.set_provider(Some(&p.setup()), None).unwrap();
    i.bind_account("Менеджер", Some("u-1")).unwrap();
    for (f, x) in [("nonce", "nonce"), ("aud", "другому получателю"), ("two", "другой программе"), ("azp", "другой программе"), ("exp", "истёк"), ("noiat", "iat"), ("iat", "iat"), ("early", "iat"), ("sign", "подпись неверна"), ("kid", "неизвестным ключом"), ("none", "не разрешён"), ("hmac", "не разрешён"), ("iss", "другой эмитент")] {
        p.set(f, "\"sub\":\"u-1\"");
        let e = p.proof(&b).expect_err(f);
        assert!(e.contains(x) && !e.contains("КлиентOAuth"), "{f}: {e}");
    }
    p.set("", "\"name\":\"x\"");
    assert!(p.proof(&b).unwrap_err().contains("sub"));
    // the provider calls himself otherwise, be it by one sign; a way without encryption
    for (f, x) in [("issuer", "он называет себя"), ("plain", "без шифрования")] { p.set(f, ""); assert!(matches!(next(&Signing::start(&b.at, || ()).unwrap()), Step::Done(Err(e)) if e.contains(x)), "{f}") }
    // a wrong `state` is not our answer: no code goes to the provider, and the right one may still come
    p.set("", "\"sub\":\"u-1\"");
    let tokens = || p.s.lock().unwrap().paths.iter().filter(|x| *x == "/token").count();
    let n = tokens();
    let (s, q) = p.begin(&b);
    assert!(get(&format!("{}?code=x&state={}", q["redirect_uri"], "y".repeat(43))).starts_with("HTTP/1.1 404"));
    std::thread::sleep(Duration::from_millis(200));
    assert!(matches!(s.step(), Step::Busy) && tokens() == n);
    // cancelled: the door is shut, and what was on its way is of no use
    s.cancel();
    assert!(matches!(s.step(), Step::Done(Err(x)) if x == "Вход отменён"));
    let door = q["redirect_uri"].strip_prefix("http://").unwrap().split('/').next().unwrap().to_string();
    let t = Instant::now();
    while TcpStream::connect(&door).is_ok() { assert!(t.elapsed() < Duration::from_secs(5)); std::thread::sleep(Duration::from_millis(20)) }
    // the person has said no
    let (s, q) = p.begin(&b);
    get(&format!("{}?error=access_denied&state={}", q["redirect_uri"], q["state"]));
    assert!(matches!(next(&s), Step::Done(Err(x)) if x.contains("access_denied")));
    let j = journal(&i);
    assert!(j.contains(&format!("Провайдер {}: токен идентификации: подпись неверна", p.at)) && j.contains("access_denied") && !j.contains("отменён") && !j.contains("eyJ"), "{j}");
}

#[test]
fn mail_finds_a_user_once() {
    let (b, i, p) = ready();
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Менеджер\"); П.АдресЭлектроннойПочты = \"M@example.ru\"; П.Записать();").unwrap();
    let who = |sub: &str, more: &str| { p.set("", &format!("\"sub\":\"{sub}\",\"email\":\"m@example.ru\"{more}")); enter(&b, p.proof(&b).unwrap()) };
    let sure = ",\"email_verified\":true";
    // the administrator has not allowed it
    i.set_provider(Some(&p.setup()), None).unwrap();
    assert!(who("u-1", sure).is_err());
    i.set_provider(Some(&Provider { mail: true, ..p.setup() }), None).unwrap();
    for m in ["", ",\"email_verified\":false", ",\"email_verified\":\"true\""] { assert!(who("u-1", m).is_err(), "{m}") }
    assert_eq!(who("u-1", sure).unwrap(), "Менеджер");
    assert_eq!(i.accounts().unwrap(), [("Менеджер".to_string(), "u-1".to_string())]);
    // from now on the account counts, not the mail: neither for him nor for the next owner of the address
    assert_eq!(who("u-1", "").unwrap(), "Менеджер");
    assert!(who("u-2", sure).is_err());
    // two users with one address are none
    i.bind_account("Менеджер", None).unwrap();
    run(&i, "П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Кладовщик\"); П.АдресЭлектроннойПочты = \"m@example.ru\"; П.Записать();").unwrap();
    assert!(who("u-1", sure).is_err() && i.accounts().unwrap().is_empty());
}

#[test]
fn words_of_an_administrator() {
    let (_b, i, _) = ready();
    assert!(i.provider_by_words(&[], None).unwrap().contains("не настроен"));
    let t = i.provider_by_words(&["--set", "https://id.example.ru/realm", "registr", "--mail", "--name", "Компания"], Some("s3cret")).unwrap();
    assert_eq!(t, "https://id.example.ru/realm\tregistr\t«Компания»\tсекрет задан\tпервый вход по адресу почты");
    assert!(i.provider_by_words(&["bind", "Менеджер", "u-1"], None).unwrap().ends_with("\n  Менеджер\tu-1"));
    // the same client keeps his secret
    assert!(i.provider_by_words(&["--set", "https://id.example.ru/realm", "registr"], None).unwrap().contains("секрет задан"));
    assert!(!i.provider_by_words(&["--set", "https://id.example.ru/other", "registr"], None).unwrap().contains("секрет"));
    assert!(!format!("{:?}", i.provider()).contains("s3cret"));
    for w in [&["--set", "http://id.example.ru", "registr"][..], &["--set", "https://id.example.ru?x", "registr"], &["--set", "https://id.example.ru", ""], &["--set", "https://id.example.ru", "registr", "--x"], &["bind", "Нет такого", "u-1"], &["bind", "Менеджер", ""], &["bind", "Менеджер", "кто"], &["show"]] { assert!(i.provider_by_words(w, None).is_err(), "{w:?}") }
    assert!(i.provider_by_words(&["unbind", "Менеджер"], None).is_ok() && i.provider_by_words(&["off"], None).unwrap().contains("не настроен"));
}
