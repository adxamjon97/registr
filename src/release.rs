//! Releases: a package with a manifest signed by Ed25519, and their installation side by side with a pointer that is switched at once.
//! The public keys are named by the administrator of this computer; what comes from the net alone is never believed.
//! `versions/<name>/<version>/` is one version, `versions/<name>/current` says which one works: a version of this folder or a path of its own, the place the
//! program was in before the first update. `previous` is the one to go back to, `trial` stands there while a new version is being tried: whoever finds it after a fall goes back.
use crate::mcp::{obj, J};
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use std::cmp::Ordering;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// Stands before a manifest when it is signed: the key signs nothing else that way.
const MARK: &str = "registr-manifest-1\n";
/// A package and what is in it, bytes.
pub const PACKAGE: u64 = 2 << 30;
const FILES: usize = 60_000;
/// A local check of health may think so long.
const CHECK: Duration = Duration::from_secs(60);
/// An allowed way back ends by itself: an old file must not bring an old version for ever.
const BACK_DAYS: i64 = 30;

pub(crate) fn utc(t: i64) -> String { format!("{}Z", crate::xml::date_text(t)) }
pub(crate) fn random_hex(n: usize) -> R<String> { let mut b = vec![0; n]; crate::db::random(&mut b).map_err(|x| x.to_string())?; Ok(crate::value::hex(&b)) }
/// The kind of the system and of the processor, as `linux-x86_64`.
pub fn build() -> String { format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH) }
fn at(p: &Path) -> impl Fn(std::io::Error) -> String + '_ { move |x| format!("{}: {x}", p.display()) }

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest { pub platform: bool, pub name: String, pub version: String, /** Empty: for any. */ pub build: String, pub file: String, pub size: u64, pub sha256: String, /** This version may replace a newer one, but only this. */ pub back_from: Option<String> }
/// Versions are numbers with points: `1.2.10` is after `1.2.9`.
pub fn order(a: &str, b: &str) -> Ordering {
    let n = |t: &str| { let mut v: Vec<u64> = t.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect(); while v.last() == Some(&0) { v.pop(); } v };
    n(a).cmp(&n(b))
}
pub(crate) fn good_version(v: &str) -> bool { let p: Vec<&str> = v.split('.').collect(); p.len() <= 6 && p.iter().all(|p| (1..=9).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())) }
fn good_name(n: &str) -> bool { (1..=80).contains(&n.chars().count()) && n.chars().all(|c| c.is_alphanumeric() || c == '_') }
fn good_build(b: &str) -> bool { b.len() <= 40 && b.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) }

// ---- keys and signatures

/// A new private key in a file only its owner reads; gives the public one.
pub fn new_key(to: &Path) -> R<String> {
    let d = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).map_err(|_| "Не удалось создать ключ")?;
    if to.exists() { return Err(format!("{}: файл уже есть, ключ в нём не заменяется", to.display())) }
    keep(to, format!("{}\n", crate::picture::base64(d.as_ref())).as_bytes())?;
    public_key(to)
}
fn pair(file: &Path) -> R<Ed25519KeyPair> {
    let t = std::fs::read_to_string(file).map_err(at(file))?;
    crate::picture::unbase64(t.trim()).ok().and_then(|d| Ed25519KeyPair::from_pkcs8(&d).ok()).ok_or_else(|| format!("{}: это не закрытый ключ registr sign --new", file.display()))
}
pub fn public_key(file: &Path) -> R<String> { Ok(crate::picture::base64(pair(file)?.public_key().as_ref())) }
/// The signature of a text by a key of `registr sign --new`.
pub(crate) fn signed(key: &Path, text: &[u8]) -> R<String> { Ok(crate::picture::base64(pair(key)?.sign(text).as_ref())) }
/// A public key as a person has typed it.
pub fn good_key(k: &str) -> R<String> { let k = k.trim(); if crate::picture::unbase64(k).is_ok_and(|d| d.len() == 32) { Ok(k.into()) } else { Err(format!("«{}»: это не открытый ключ Ed25519 (44 знака base64)", k.chars().take(60).collect::<String>())) } }
/// Believes the manifest only when one of `keys` has signed it, it is of a known format, is for this computer and has not run out.
pub fn verify(text: &str, signature: &str, keys: &[String], now: i64) -> R<Manifest> {
    if keys.is_empty() { return Err("Нет открытых ключей: их называет администратор (registr agent set key <ключ>)".into()) }
    let s = crate::picture::unbase64(signature.trim()).map_err(|_| "Подпись обновления повреждена")?;
    let said = [MARK.as_bytes(), text.as_bytes()].concat();
    if !keys.iter().filter_map(|k| crate::picture::unbase64(k).ok()).any(|k| UnparsedPublicKey::new(&ED25519, k).verify(&said, &s).is_ok()) { return Err("Подпись обновления неверна: его не ставим".into()) }
    let j = J::read(text)?;
    let word = |j: &J, k: &str| j.text_of(k).unwrap_or("").to_string();
    let number = |j: &J, k: &str| j.get(k).and_then(|x| if let J::Num(n) = x { u64::try_from(*n).ok() } else { None });
    if number(&j, "format") != Some(1) { return Err("Манифест обновления другого формата: нужна более новая версия Registr".into()) }
    let f = j.get("file").ok_or("Манифест обновления без файла")?;
    let platform = match j.text_of("what") { Some("platform") => true, Some("configuration") => false, _ => return Err("Манифест обновления: непонятно, что ставить".into()) };
    let m = Manifest { platform, name: word(&j, "name"), version: word(&j, "version"), build: word(&j, "build"), file: word(f, "name"), size: number(f, "size").unwrap_or(0), sha256: word(f, "sha256"), back_from: j.text_of("rollback_from").map(Into::into) };
    if !good_name(&m.name) || !good_version(&m.version) || m.sha256.len() != 64 || m.size == 0 || m.size > PACKAGE || platform && m.name != "registr" { return Err("Манифест обновления заполнен неверно".into()) }
    if !m.build.is_empty() && m.build != build() { return Err(format!("Обновление для {}, а здесь {}", m.build, build())) }
    if j.text_of("expires").is_some_and(|e| *e < *utc(now)) { return Err("Срок этого обновления вышел".into()) }
    Ok(m)
}
/// Whether `m` may come after `now`. Down only when the one who signs has said so, and only from that version.
pub fn allowed(m: &Manifest, now: &str) -> R<()> {
    match &m.back_from {
        Some(b) if b == now => Ok(()),
        Some(b) => Err(format!("{} {}: возврат разрешён только с версии {b}, а стоит {now}", m.name, m.version)),
        None if order(&m.version, now) == Ordering::Greater => Ok(()),
        None => Err(format!("{} {}: версия не новее той, что стоит ({now})", m.name, m.version)),
    }
}
pub(crate) fn sum(file: &Path) -> R<String> {
    use sha2::Digest;
    let (mut f, mut h, mut b) = (std::fs::File::open(file).map_err(at(file))?, sha2::Sha256::new(), vec![0; 1 << 16]);
    loop { let n = f.read(&mut b).map_err(at(file))?; if n == 0 { return Ok(crate::value::hex(&h.finalize())) } h.update(&b[..n]) }
}
/// What `registr sign` is told.
#[derive(Default)]
pub struct Order { pub platform: bool, pub name: String, pub version: String, pub build: Option<String>, pub back_from: Option<String>, pub days: Option<i64> }
/// Makes a release of a folder or of a ready archive: a line with the manifest and its signature, then the archive. Gives the size of the package.
pub fn sign(key: &Path, o: &Order, from: &Path, to: &Path) -> R<u64> {
    let key = pair(key)?;
    let build = o.build.clone().unwrap_or_else(|| if o.platform { build() } else { String::new() });
    if !good_name(&o.name) || o.platform && o.name != "registr" { return Err("Имя: буквы, цифры и «_», как в свойстве «Имя» конфигурации; платформа зовётся registr".into()) }
    if !good_version(&o.version) { return Err("Версия: числа через точку, например 1.4.2".into()) }
    if !good_build(&build) { return Err("Система: как linux-x86_64 или windows-x86_64".into()) }
    if !o.platform && from.is_dir() { agrees(from, &o.name, &o.version)? }
    let near = |e: &str| to.with_file_name(format!("{}.{e}", to.file_name().unwrap_or_default().to_string_lossy()));
    let pack = near("pack");
    let made = (|| {
        if from.is_dir() || from.extension().is_none_or(|e| !e.eq_ignore_ascii_case("zip")) { crate::zip::pack(from, &pack)? } else { std::fs::copy(from, &pack).map_err(at(from))?; }
        let size = std::fs::metadata(&pack).map_err(at(&pack))?.len();
        if size > PACKAGE { return Err("Пакет больше 2 ГБ".to_string()) }
        let now = crate::zones::now_universal();
        let text = |t: &Option<String>| t.clone().map_or(J::Null, J::Str);
        let days = o.days.or(o.back_from.is_some().then_some(BACK_DAYS));
        let m = obj([("format", 1i64.into()), ("what", if o.platform { "platform" } else { "configuration" }.into()), ("name", o.name.clone().into()), ("version", o.version.clone().into()), ("build", build.clone().into()),
            ("file", obj([("name", format!("{}-{}.zip", o.name, o.version).into()), ("size", (size as i64).into()), ("sha256", sum(&pack)?.into())])),
            ("rollback_from", text(&o.back_from)), ("made", utc(now).into()), ("expires", days.map_or(J::Null, |d| utc(now + d * 86_400).into()))]).write();
        let s = crate::picture::base64(key.sign(&[MARK.as_bytes(), m.as_bytes()].concat()).as_ref());
        let new = near("new");
        let mut f = std::fs::File::create(&new).map_err(at(&new))?;
        f.write_all(format!("{}\n", obj([("manifest", m.into()), ("signature", s.into())]).write()).as_bytes()).map_err(at(&new))?;
        std::io::copy(&mut std::fs::File::open(&pack).map_err(at(&pack))?, &mut f).map_err(at(&new))?;
        f.sync_all().map_err(at(&new))?;
        std::fs::rename(&new, to).map_err(at(to))?;
        Ok(size)
    })();
    let _ = std::fs::remove_file(&pack);
    made
}

// ---- where versions lie

pub fn versions() -> PathBuf {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(h) = var("REGISTR_AGENT_HOME") { return h.join("versions") }
    if cfg!(windows) { var("LOCALAPPDATA") } else if cfg!(target_os = "macos") { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share"))) }.unwrap_or_else(|| ".".into()).join("registr/versions")
}
pub(crate) fn read(place: &Path, what: &str) -> Option<String> { std::fs::read_to_string(place.join(what)).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) }
/// A version of the folder or a path of its own.
pub(crate) fn folder(place: &Path, said: &str) -> PathBuf { if good_version(said) { place.join(said) } else { said.into() } }
/// Which version works now, when `place` is a folder with a pointer.
pub fn pointed(place: &Path) -> Option<PathBuf> { read(place, "current").map(|v| folder(place, &v)) }
/// The same for a place that may be an ordinary folder with a configuration as well.
pub fn follow(path: &Path) -> PathBuf { if path.is_dir() && !path.join("Configuration.xml").exists() { pointed(path).unwrap_or_else(|| path.into()) } else { path.into() } }
/// Writes the whole file or nothing, readable only for its owner.
pub(crate) fn keep(file: &Path, d: &[u8]) -> R<()> {
    if let Some(p) = file.parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(p).map_err(at(p))? }
    let new = file.with_file_name(format!("{}.{}.new", file.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&new).map_err(at(&new))?;
    f.write_all(d).and_then(|_| f.sync_all()).map_err(at(&new))?;
    drop(f);
    std::fs::rename(&new, file).map_err(at(file))
}
pub(crate) fn point(place: &Path, to: &str) -> R<()> { keep(&place.join("current"), to.as_bytes()) }
/// A fall while a version was being tried: the one before it works again. Gives the names of what was turned back.
pub fn recover(all: &Path) -> Vec<String> {
    std::fs::read_dir(all).into_iter().flatten().flatten().filter_map(|e| {
        let old = read(&e.path(), "trial")?;
        point(&e.path(), &old).ok()?;
        std::fs::remove_file(e.path().join("trial")).ok()?;
        Some(e.file_name().to_string_lossy().into_owned())
    }).collect()
}
/// What a configuration says of itself: name, title, version. Only its first file is read.
pub fn about(dir: &Path) -> Option<(String, String, String)> {
    let t = std::fs::read_to_string(dir.join("Configuration.xml")).ok()?;
    let d = roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).ok()?;
    let p = d.descendants().find(|n| n.has_tag_name_local("Configuration"))?.children().find(|n| n.has_tag_name_local("Properties"))?;
    let text = |n: &str| p.children().find(|c| c.has_tag_name_local(n)).and_then(|c| c.text()).unwrap_or("").trim().to_string();
    let name = text("Name");
    let title = p.children().find(|c| c.has_tag_name_local("Synonym")).and_then(|s| s.descendants().find(|c| c.has_tag_name_local("content")).and_then(|c| c.text())).unwrap_or(&name).trim().to_string();
    (!name.is_empty()).then(|| (name.clone(), title, text("Version")))
}
trait Local { fn has_tag_name_local(&self, n: &str) -> bool; }
impl Local for roxmltree::Node<'_, '_> { fn has_tag_name_local(&self, n: &str) -> bool { self.is_element() && self.tag_name().name() == n } }
pub(crate) fn agrees(dir: &Path, name: &str, version: &str) -> R<()> {
    match about(dir) {
        Some((n, _, v)) if n == name && v == version => Ok(()),
        Some((n, _, v)) => Err(format!("В пакете конфигурация «{n}» версии «{v}», а названа «{name}» {version}")),
        None => Err("В пакете нет Configuration.xml конфигурации".into()),
    }
}
/// The program of the platform in a folder.
pub fn program(dir: &Path) -> PathBuf { dir.join(if cfg!(windows) { "registr.exe" } else { "registr" }) }
/// Loads the configuration on an empty base in memory and reads every module: what cannot start is never switched to.
fn try_configuration(dir: &Path) -> R<()> {
    fn walk(d: &Path, bad: &mut Option<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) { walk(&p, bad) } else if bad.is_none() && p.extension().is_some_and(|x| x == "bsl") {
                if let Err(x) = crate::parser::parse_module("", &String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()), &Default::default()) { *bad = Some(format!("{}: {x}", p.file_name().unwrap_or_default().to_string_lossy())) }
            }
        }
    }
    let mut bad = None;
    walk(dir, &mut bad);
    if let Some(x) = bad { return Err(format!("модуль не читается: {x}")) }
    crate::interp::Interp::open(dir, ":memory:").map(|_| ()).map_err(|x| format!("конфигурация не загружается: {x}"))
}
/// Starts a program that may turn out to be spoiled. Windows would tell the person about it in a box of its own
/// and hold us until somebody presses the button; here the fault only comes back.
pub(crate) fn start(command: &mut Command) -> R<Child> {
    #[cfg(windows)]
    unsafe extern "system" { fn SetThreadErrorMode(new: u32, old: *mut u32) -> i32; }
    #[cfg(windows)]
    let mut old = 0;
    // SAFETY: the mode belongs to this thread only. 0x8001: neither boxes about critical errors nor about files that are not found
    #[cfg(windows)]
    unsafe { SetThreadErrorMode(0x8001, &mut old); }
    let child = command.spawn();
    #[cfg(windows)]
    // SAFETY: the mode that was there is put back
    unsafe { SetThreadErrorMode(old, std::ptr::null_mut()); }
    // the text of Windows leaves the place of the name empty
    child.map_err(|error| error.to_string().replace("%1", &command.get_program().to_string_lossy()))
}
/// Runs a program with a limit of time and gives the start of what it said.
pub(crate) fn ask(mut c: Command) -> R<String> {
    // no black window beside a program with windows
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut p = start(c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())).map_err(|x| format!("проверка не запустилась: {x}"))?;
    let mut out = p.stdout.take();
    let said = std::thread::spawn(move || { let mut t = vec![]; if let Some(o) = &mut out { let _ = o.take(64 << 10).read_to_end(&mut t); } String::from_utf8_lossy(&t).trim().to_string() });
    let t = Instant::now();
    loop {
        match p.try_wait().map_err(|x| x.to_string())? {
            Some(s) if s.success() => return Ok(said.join().unwrap_or_default()),
            Some(s) => return Err(format!("проверка не прошла: {s}")),
            None if t.elapsed() > CHECK => { let _ = p.kill(); let _ = p.wait(); return Err(format!("проверка не ответила за {} с", CHECK.as_secs())) }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}
/// A command of the administrator, as he would type it.
pub(crate) fn shell(line: &str, dir: &Path) -> R<String> {
    // `cmd` does not know the marks that are put before quotes for other programs: it takes the line as it is
    #[cfg(windows)]
    let mut command = { let mut command = Command::new("cmd"); std::os::windows::process::CommandExt::raw_arg(command.args(["/D", "/S", "/C"]), format!("\"{line}\"")); command };
    #[cfg(not(windows))]
    let mut command = { let mut command = Command::new("sh"); command.arg("-c").arg(line); command };
    command.env("REGISTR_VERSION_DIR", dir);
    ask(command)
}
/// How an installation ended. After `Back` the version before works.
#[derive(Debug, PartialEq)]
pub enum End { Installed(PathBuf), Back(String), /** Nothing was switched. */ Refused(String) }
/// Puts a checked package beside the versions there are; nothing is switched yet. Gives what works now, as the pointer names it.
/// `old`: where this program or configuration is. Files of a working version are never touched.
pub(crate) fn put_beside(m: &Manifest, package: &Path, old: &Path, all: &Path) -> R<String> {
    let place = all.join(&m.name);
    let dir = place.join(&m.version);
    let size = std::fs::metadata(package).map_err(at(package))?.len();
    if size != m.size || !sum(package)?.eq_ignore_ascii_case(&m.sha256) { return Err("Файл обновления повреждён или подменён: SHA-256 не сходится".into()) }
    let now = read(&place, "current").unwrap_or_else(|| old.to_string_lossy().into_owned());
    if folder(&place, &now) == dir { return Err("Эта версия уже работает".into()) }
    let new = place.join(format!("{}.new", m.version));
    for d in [&new, &dir] { if d.exists() { std::fs::remove_dir_all(d).map_err(at(d))? } }
    let done = crate::zip::unpack(package, &new, PACKAGE, FILES).and_then(|_| {
        if m.platform {
            #[cfg(unix)]
            for e in std::fs::read_dir(&new).into_iter().flatten().flatten().filter(|e| e.path().is_file()) { let _ = std::fs::set_permissions(e.path(), std::os::unix::fs::PermissionsExt::from_mode(0o755)); }
            let mut c = Command::new(program(&new));
            c.arg("version");
            let v = ask(c)?;
            if v == m.version { Ok(()) } else { Err(format!("программа назвала версию «{}»", v.chars().take(40).collect::<String>())) }
        } else { agrees(&new, &m.name, &m.version)?; try_configuration(&new) }
    }).and_then(|_| std::fs::rename(&new, &dir).map_err(at(&dir)));
    if let Err(x) = done { let _ = std::fs::remove_dir_all(&new); return Err(x) }
    Ok(now)
}
/// Puts a checked package beside the versions there are, switches the pointer, asks the health and goes back when it is bad.
pub fn install(m: &Manifest, package: &Path, old: &Path, all: &Path, check: Option<&str>) -> End {
    let place = all.join(&m.name);
    let dir = place.join(&m.version);
    let old = match put_beside(m, package, old, all) { Ok(o) => o, Err(x) => return End::Refused(x) };
    let switched = keep(&place.join("trial"), old.as_bytes()).and_then(|_| point(&place, &m.version));
    let health = switched.and_then(|_| check.map_or(Ok(()), |c| shell(c, &dir).map(|_| ())));
    let end = match health {
        Ok(()) => match keep(&place.join("previous"), old.as_bytes()) { Ok(()) => End::Installed(dir.clone()), Err(x) => End::Back(x) },
        Err(x) => End::Back(x),
    };
    if let End::Back(x) = &end { if let Err(y) = point(&place, &old) { return End::Back(format!("{x}; вернуть прежнюю версию не вышло: {y}")) } let _ = std::fs::remove_dir_all(&dir); }
    let _ = std::fs::remove_file(place.join("trial"));
    if matches!(end, End::Installed(_)) { tidy(&place) }
    end
}
/// Only the working version, the one before it and the one that waits for its turn stay.
pub(crate) fn tidy(place: &Path) {
    let stay: Vec<PathBuf> = ["current", "previous", crate::upgrade::PREPARED].iter().filter_map(|w| read(place, w)).map(|v| folder(place, &v)).collect();
    for e in std::fs::read_dir(place).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() && good_version(&e.file_name().to_string_lossy()) && !stay.contains(&p) { let _ = std::fs::remove_dir_all(p); } }
}
/// A person goes back to the version before; the two change places.
pub fn back(all: &Path, name: &str) -> R<PathBuf> {
    if !good_name(name) { return Err(format!("«{name}»: нет такого имени")) }
    let place = all.join(name);
    let (Some(old), Some(now)) = (read(&place, "previous"), read(&place, "current")) else { return Err(format!("{name}: прежней версии нет")) };
    if !folder(&place, &old).exists() { return Err(format!("{name}: папки прежней версии больше нет")) }
    point(&place, &old)?;
    keep(&place.join("previous"), now.as_bytes())?;
    Ok(folder(&place, &old))
}

/// `registr sign …`
pub fn sign_command(a: &[&str]) -> R<String> {
    const HOW: &str = "registr sign --new <файл ключа> | --public <файл ключа> | --site <выпуск> <папка сайта> | --catalogue <файл ключа> <katalog.json> <папка сайта> | <файл ключа> <configuration|platform> <имя> <версия> <папка, файл или .zip> <куда> [--rollback-from версия] [--build linux-x86_64] [--days N]";
    match a {
        ["--new", f] => Ok(format!("Закрытый ключ: {f}. Берегите его: кто его имеет, тот выпускает обновления.\nОткрытый ключ: {}", new_key(Path::new(f))?)),
        ["--public", f] => public_key(Path::new(f)),
        ["--site", release, folder] => crate::upgrade::publish(Path::new(release), Path::new(folder)).map(|file| format!("Готово для сайта: {}", file.display())),
        ["--catalogue", key, list, folder] => crate::catalogue::publish(Path::new(key), Path::new(list), Path::new(folder)).map(|file| format!("Каталог готов: {}", file.display())),
        [key, what @ ("configuration" | "platform"), name, version, from, to, more @ ..] => {
            let mut o = Order { platform: *what == "platform", name: name.to_string(), version: version.to_string(), ..Default::default() };
            for w in more.chunks(2) { match w { ["--rollback-from", v] => o.back_from = Some(v.to_string()), ["--build", b] => o.build = Some(b.to_string()), ["--days", d] => o.days = Some(d.parse().map_err(|_| "--days: число дней")?), _ => return Err(HOW.into()) } }
            let n = sign(Path::new(key), &o, Path::new(from), Path::new(to))?;
            Ok(format!("Выпуск готов: {to}, пакет {} КБ", n.div_ceil(1024)))
        }
        _ => Err(HOW.into()),
    }
}
/// `registr latest …`: the platform the pointer names, or this one when nothing was installed.
pub fn latest(args: &[&str]) -> R<i32> {
    let p = pointed(&versions().join("registr")).map(|d| program(&d)).filter(|p| p.is_file()).map_or_else(std::env::current_exe, Ok).map_err(|x| x.to_string())?;
    let mut c = Command::new(&p);
    c.args(args);
    #[cfg(unix)]
    { Err(format!("{}: {}", p.display(), std::os::unix::process::CommandExt::exec(&mut c))) }
    #[cfg(not(unix))]
    { c.status().map(|s| s.code().unwrap_or(1)).map_err(|x| format!("{}: {x}", p.display())) }
}
