//! Quiet updates of the program with windows. A new version is found, checked and put beside the old one while a person works; it takes over when the window
//! is closed. Its first start is watched: a version that shows no window gives its place back. Versions lie as in `release`; three more files stand beside them:
//! `prepared` names a version that waits for its turn, `fresh` stands while a new one has not shown itself yet and holds the old one, `fault` tells why one was turned back.
use crate::mcp::J;
use crate::release::{self, Manifest};
use std::cmp::Ordering;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
const NAME: &str = "registr";
pub(crate) const PREPARED: &str = "prepared";
const FRESH: &str = "fresh";
const FAULT: &str = "fault";
/// The program that is started, for the program itself: it does not look for another version again.
const STARTED: &str = "REGISTR_STARTED";
/// A new version must show its window within this time.
const SHOWN_WITHIN: Duration = Duration::from_secs(120);
/// A line with a manifest is never longer.
const LINE: u64 = 1 << 20;
/// Whether there is a new version is asked once in so many seconds.
const ONCE_IN: i64 = 20 * 3600;
/// Where releases of this build come from and who signs them; a build of one's own has neither.
const ADDRESS: Option<&str> = option_env!("REGISTR_UPDATE_ADDRESS");
const KEY: Option<&str> = option_env!("REGISTR_UPDATE_KEY");

/// When a version that is ready takes over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Moment {
    /// When the last window is closed.
    #[default]
    Closing,
    /// The same, and a window left open for the night starts anew by itself.
    Night,
    /// Only when a person says so.
    Asked,
}

impl Moment {
    pub const ALL: [Moment; 3] = [Moment::Closing, Moment::Night, Moment::Asked];

    fn word(self) -> &'static str {
        match self { Moment::Closing => "closing", Moment::Night => "night", Moment::Asked => "asked" }
    }
}

/// What a person has chosen, a text file beside the list of bases.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    file: PathBuf,
    pub is_automatic: bool,
    pub moment: Moment,
    /// When it was asked the last time, by the core's count of seconds; 0: never.
    pub checked: i64,
    /// This version was turned back: it is not taken by itself again.
    pub skipped: String,
    /// The version whose news were shown.
    pub seen: String,
    /// A folder or an address of releases, and the public key of the one who signs them.
    pub address: String,
    pub key: String,
}

impl Settings {
    #[must_use]
    pub fn read(file: &Path) -> Settings {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let value = |name: &str| text.lines().filter_map(|line| line.split_once(' ')).find(|pair| pair.0 == name).map(|pair| pair.1.trim().to_string());
        let moment = value("moment").and_then(|word| Moment::ALL.into_iter().find(|moment| moment.word() == word));
        Settings {
            file: file.into(),
            is_automatic: value("automatic").is_none_or(|word| word != "no"),
            moment: moment.unwrap_or_default(),
            checked: value("checked").and_then(|word| word.parse().ok()).unwrap_or(0),
            skipped: value("skipped").unwrap_or_default(),
            seen: value("seen").unwrap_or_default(),
            address: value("address").or(ADDRESS.map(Into::into)).unwrap_or_default(),
            key: value("key").or(KEY.map(Into::into)).unwrap_or_default(),
        }
    }

    pub fn save(&self) -> R<()> {
        let automatic = if self.is_automatic { "yes" } else { "no" };
        let mut lines = vec![("automatic", automatic.to_string()), ("moment", self.moment.word().into()), ("checked", self.checked.to_string()), ("skipped", self.skipped.clone()), ("seen", self.seen.clone())];
        // what the build itself knows is not written: a later build may know better
        if Some(&*self.address) != ADDRESS { lines.push(("address", self.address.clone())) }
        if Some(&*self.key) != KEY { lines.push(("key", self.key.clone())) }
        let text: String = lines.into_iter().filter(|line| !line.1.is_empty()).map(|(name, value)| format!("{name} {}\n", value.replace(['\n', '\r'], " "))).collect();
        release::keep(&self.file, text.as_bytes())
    }

    /// There is somewhere to ask.
    #[must_use]
    pub fn has_source(&self) -> bool { !self.address.trim().is_empty() && !self.key.trim().is_empty() }

    /// It is time to ask by itself.
    #[must_use]
    pub fn is_due(&self, now: i64) -> bool { self.is_automatic && self.has_source() && !(0..ONCE_IN).contains(&now.saturating_sub(self.checked)) }
}

/// Where versions of the program lie.
#[must_use]
pub fn place(all: &Path) -> PathBuf { all.join(NAME) }

/// The program with windows in a folder of a version.
#[must_use]
pub fn window_program(folder: &Path) -> PathBuf { folder.join(if cfg!(windows) { "registr-studio.exe" } else { "registr-studio" }) }

// ---- finding and taking

fn package_name(version: &str, build: &str) -> String { format!("{NAME}-{version}-{build}.zip") }

fn line_name(build: &str) -> String { format!("{NAME}-{build}.json") }

/// Whether releases come over a net that nobody can listen to, from this computer or from a folder.
pub(crate) fn is_web(address: &str) -> R<bool> {
    if address.starts_with("https://") || ["http://localhost", "http://127.0.0.1"].iter().any(|own| address.strip_prefix(own).is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))) { return Ok(true) }
    if address.contains("://") { return Err(t!("Адрес обновлений начинается с https://").into()) }
    Ok(false)
}

pub(crate) fn part_of(address: &str, name: &str) -> String { format!("{}/{name}", address.trim().trim_end_matches('/')) }

/// Asks the source for a version newer than `now`. Its manifest is believed only with a good signature.
pub fn find(settings: &Settings, now: &str) -> R<Option<Manifest>> {
    if !settings.has_source() { return Err(t!("Откуда брать обновления, не указано").into()) }
    let name = line_name(&release::build());
    let line = if is_web(settings.address.trim())? {
        match crate::http_client::fetch("GET", &part_of(&settings.address, &name), vec![], vec![])? {
            (200, body) => String::from_utf8_lossy(&body).into_owned(),
            (404, _) => return Ok(None),
            (code, _) => return Err(t!("Сайт обновлений ответил кодом {code}", code)),
        }
    } else {
        let folder = Path::new(settings.address.trim());
        if !folder.is_dir() { return Err(t!("Папки обновлений {folder} нет", folder = folder.display())) }
        match std::fs::read_to_string(folder.join(&name)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{name}: {error}")),
        }
    };
    let signed = J::read(line.trim())?;
    let word = |name: &str| signed.text_of(name).unwrap_or("");
    let manifest = release::verify(word("manifest"), word("signature"), std::slice::from_ref(&settings.key), crate::zones::now_universal())?;
    if !manifest.platform { return Err("Это обновление не программы, а конфигурации".into()) }
    let is_new = manifest.back_from.is_none() && release::order(&manifest.version, now) == Ordering::Greater;
    Ok(is_new.then_some(manifest))
}

/// The new version is asked while the old one works: whether it can open a window here. The person sees nothing of it.
fn check_window(folder: &Path) -> R<()> {
    let program = window_program(folder);
    if !program.is_file() { return Err("В пакете нет программы с окнами".into()) }
    let mut health = Command::new(&program);
    health.arg("--health").env(STARTED, &program);
    release::ask(health).map(|_| ())
}

/// Takes the package of `manifest` and puts it beside this version; it waits there for its turn.
pub fn prepare(settings: &Settings, manifest: &Manifest, own_folder: &Path, all: &Path) -> R<()> {
    let place = place(all);
    std::fs::create_dir_all(&place).map_err(|error| format!("{}: {error}", place.display()))?;
    let lock = File::create(place.join("taking.lock")).map_err(|error| error.to_string())?;
    if lock.try_lock().is_err() { return Err(t!("Обновление уже скачивается в другом окне").into()) }
    if prepared(all, "0").is_some_and(|version| version == manifest.version) { return Ok(()) }
    let name = package_name(&manifest.version, &release::build());
    let package = place.join("package.part");
    let taken = if is_web(settings.address.trim())? {
        match crate::http_client::fetch_file(&part_of(&settings.address, &name), vec![], &package, manifest.size) {
            Ok(200) => Ok(()),
            Ok(code) => Err(t!("Сайт обновлений ответил кодом {code}", code)),
            Err(error) => Err(error),
        }
    } else {
        std::fs::copy(Path::new(settings.address.trim()).join(&name), &package).map(|_| ()).map_err(|error| format!("{name}: {error}"))
    };
    let ready = taken.and_then(|()| release::put_beside(manifest, &package, own_folder, all)).and_then(|_| {
        let folder = place.join(&manifest.version);
        let checked = check_window(&folder).and_then(|()| release::keep(&place.join(PREPARED), manifest.version.as_bytes()));
        if let Err(error) = &checked {
            blame(&place, &manifest.version, error);
            let _ = std::fs::remove_dir_all(&folder);
        }
        checked
    });
    let _ = std::fs::remove_file(&package);
    ready
}

/// The version that waits for its turn, when it is newer than `now`.
#[must_use]
pub fn prepared(all: &Path, now: &str) -> Option<String> {
    let place = place(all);
    release::read(&place, PREPARED).filter(|version| release::good_version(version) && release::order(version, now) == Ordering::Greater && window_program(&place.join(version)).is_file())
}

/// Splits a signed release into the two files a site gives out. The line is written last: until then the site offers the version before.
pub(crate) fn publish(signed: &Path, folder: &Path) -> R<PathBuf> {
    let error_of = |path: &Path| { let name = path.display().to_string(); move |error: std::io::Error| format!("{name}: {error}") };
    let mut reader = BufReader::new(File::open(signed).map_err(error_of(signed))?);
    let mut line = String::new();
    reader.by_ref().take(LINE).read_line(&mut line).map_err(error_of(signed))?;
    let manifest = J::read(line.trim()).ok().and_then(|line| J::read(line.text_of("manifest")?).ok()).ok_or("Это не выпуск, подписанный registr sign")?;
    let (version, build) = (manifest.text_of("version").unwrap_or(""), manifest.text_of("build").unwrap_or(""));
    if manifest.text_of("what") != Some("platform") || !release::good_version(version) || build.is_empty() { return Err("На сайт кладут выпуск платформы для одной системы".into()) }
    std::fs::create_dir_all(folder).map_err(error_of(folder))?;
    let package = folder.join(package_name(version, build));
    std::io::copy(&mut reader, &mut File::create(&package).map_err(error_of(&package))?).map_err(error_of(&package))?;
    let to = folder.join(line_name(build));
    let part = to.with_extension("new");
    std::fs::write(&part, line).and_then(|()| std::fs::rename(&part, &to)).map_err(error_of(&to))?;
    Ok(to)
}

// ---- switching

/// Held while a window is open: a version is switched only when nobody works with the one before.
/// A lock is let go by closing its file: Wine takes `unlock` for a fault though it has unlocked.
#[derive(Debug)]
pub struct Presence { path: PathBuf, file: Option<File> }

/// Windows locks a file only for the one who may write it; to add to its end is not enough.
fn lock_file(path: &Path) -> Option<File> { File::options().create(true).truncate(false).write(true).open(path).ok() }

impl Presence {
    #[must_use]
    pub fn enter(all: &Path) -> Presence {
        let place = place(all);
        let _ = std::fs::create_dir_all(&place);
        let mut presence = Presence { path: place.join("running.lock"), file: None };
        presence.hold();
        presence
    }

    fn hold(&mut self) { self.file = lock_file(&self.path).filter(|file| file.lock_shared().is_ok()); }

    /// The lock of the only window, when there is no other.
    fn alone(&mut self) -> Option<File> {
        drop(self.file.take());
        lock_file(&self.path).filter(|file| file.try_lock().is_ok())
    }

    /// No other window of the program is open.
    #[must_use]
    pub fn is_alone(&mut self) -> bool {
        let is_alone = self.alone().is_some();
        self.hold();
        is_alone
    }

    /// This window ends its work. Whether it was the last one; then nobody can start before the answer is dropped.
    fn is_last(mut self) -> Option<File> { self.alone() }
}

/// How an attempt to switch has ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Switch {
    Done,
    /// Nothing waits.
    Nothing,
    /// Another window of the program is open.
    Busy,
    /// The new version did not pass; the old one works on.
    Bad(String),
}

/// The version that waits takes over. It is first asked to show a window nobody sees; `own_folder` is the place of this program.
pub fn switch(all: &Path, now: &str, own_folder: &Path, presence: Presence) -> Switch {
    let place = place(all);
    let Some(version) = prepared(all, now) else { return Switch::Nothing };
    let Some(_alone) = presence.is_last() else { return Switch::Busy };
    let old = release::read(&place, "current").unwrap_or_else(|| own_folder.to_string_lossy().into_owned());
    let switched = release::keep(&place.join(FRESH), old.as_bytes())
        .and_then(|()| release::point(&place, &version));
    let _ = std::fs::remove_file(place.join(PREPARED));
    let Err(error) = switched else { let _ = std::fs::remove_file(place.join(FAULT)); return Switch::Done };
    let _ = std::fs::remove_file(place.join(FRESH));
    blame(&place, &version, &error);
    let _ = std::fs::remove_dir_all(place.join(&version));
    Switch::Bad(error)
}

fn blame(place: &Path, version: &str, why: &str) { let _ = release::keep(&place.join(FAULT), format!("{version}\t{}", why.replace(['\t', '\n', '\r'], " ")).as_bytes()); }

/// Which version was turned back and why.
#[must_use]
pub fn fault(all: &Path) -> Option<(String, String)> { release::read(&place(all), FAULT)?.split_once('\t').map(|(version, why)| (version.into(), why.into())) }

pub fn forget_fault(all: &Path) { let _ = std::fs::remove_file(place(all).join(FAULT)); }

/// A window of this version stands on the screen: it has passed, and versions that are not needed any more go away.
pub fn confirm(all: &Path) {
    let place = place(all);
    let Some(old) = release::read(&place, FRESH) else { return };
    if release::keep(&place.join("previous"), old.as_bytes()).is_ok() && std::fs::remove_file(place.join(FRESH)).is_ok() { release::tidy(&place) }
}

/// The new version has not shown itself: the one before it works again.
fn turn_back(place: &Path, why: &str) -> R<()> {
    let Some(old) = release::read(place, FRESH) else { return Ok(()) };
    let bad = release::read(place, "current").unwrap_or_default();
    release::point(place, &old)?;
    blame(place, &bad, why);
    let _ = std::fs::remove_file(place.join(FRESH));
    if release::good_version(&bad) { let _ = std::fs::remove_dir_all(place.join(&bad)); }
    Ok(())
}

/// The version one can go back to, and until when it worked, by the core's count of seconds.
#[must_use]
pub fn previous(all: &Path) -> Option<(String, i64)> {
    let place = place(all);
    let said = release::read(&place, "previous")?;
    let folder = release::folder(&place, &said);
    if !window_program(&folder).is_file() { return None }
    let version = if release::good_version(&said) { said } else { let mut command = Command::new(release::program(&folder)); command.arg("version"); release::ask(command).ok().filter(|version| release::good_version(version))? };
    let until = std::fs::metadata(place.join("previous")).and_then(|about| about.modified()).ok()?;
    let ago = until.elapsed().unwrap_or_default().as_secs();
    Some((version, crate::value::now().saturating_sub(i64::try_from(ago).unwrap_or(0))))
}

/// A person goes back to the version before.
pub fn go_back(all: &Path) -> R<()> { release::back(all, NAME).map(|_| ()) }

// ---- starting

#[derive(Debug, PartialEq, Eq)]
enum Route { Here, There(PathBuf), Trial(PathBuf) }

/// The same file or folder, whatever way leads to it.
fn is_same(left: &Path, right: &Path) -> bool { left == right || left.canonicalize().is_ok_and(|left| right.canonicalize().is_ok_and(|right| left == right)) }

/// Which program works now: this one or a version beside it. `own`: this program; `now`: its version.
fn route(all: &Path, own: &Path, now: &str) -> Route {
    let place = place(all);
    let Some(folder) = release::pointed(&place) else { return Route::Here };
    let program = window_program(&folder);
    let own_folder = own.parent().unwrap_or(Path::new(""));
    let is_fresh = place.join(FRESH).is_file();
    if !program.is_file() { let _ = turn_back(&place, "файлов новой версии нет"); return Route::Here }
    if is_fresh && !is_same(&folder, own_folder) { return Route::Trial(program) }
    if is_same(&folder, own_folder) { return Route::Here }
    // the person has installed a package that is not older: it is the one that works
    let is_installed = !own_folder.starts_with(&place);
    let is_older = folder.starts_with(&place) && folder.file_name().is_some_and(|version| release::order(&version.to_string_lossy(), now) != Ordering::Greater);
    if is_installed && is_older { let _ = release::point(&place, &own_folder.to_string_lossy()); return Route::Here }
    Route::There(program)
}

fn started(program: &Path, arguments: &[std::ffi::OsString]) -> Command {
    let mut command = Command::new(program);
    command.args(arguments).env(STARTED, program);
    command
}

enum Trial { Shown, Fell(String) }

/// Waits until the new version shows its window or falls.
fn watch(mut child: Child, place: &Path) -> Trial {
    let start = Instant::now();
    loop {
        if !place.join(FRESH).exists() { return Trial::Shown }
        match child.try_wait() {
            Ok(Some(status)) => return if place.join(FRESH).exists() { Trial::Fell(ending(status)) } else { Trial::Shown },
            Err(error) => return Trial::Fell(error.to_string()),
            Ok(None) if start.elapsed() > SHOWN_WITHIN => { let _ = child.kill(); let _ = child.wait(); return Trial::Fell(format!("окно не появилось за {} с", SHOWN_WITHIN.as_secs())) }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn ending(status: ExitStatus) -> String { format!("программа закрылась до появления окна: {status}") }

/// Called first of all: when another version works now, it is started in place of this program and `true` comes back.
/// A new version is watched, and when it falls the old one is started instead.
pub fn hand_over(all: &Path, now: &str, arguments: &[std::ffi::OsString]) -> bool {
    let Ok(own) = std::env::current_exe() else { return false };
    if std::env::var_os(STARTED).is_some_and(|started| is_same(Path::new(&started), &own)) { return false }
    start_current(all, &own, now, arguments)
}

/// The same when a version has just been switched: this program has ended its own work.
pub fn start_again(all: &Path, now: &str, arguments: &[std::ffi::OsString]) {
    let Ok(own) = std::env::current_exe() else { return };
    if !start_current(all, &own, now, arguments) { let _ = release::start(&mut started(&own, arguments)); }
}

/// What is to be started in place of a program that has been asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    /// Nothing: it is the one that works.
    Own,
    Other(PathBuf),
    /// A new version has been started and shows its window.
    Shown,
}

/// Starts a new version for the first time and waits for its window; one that falls gives its place back, and the choice is made again.
pub fn choose(all: &Path, own: &Path, now: &str, arguments: &[std::ffi::OsString]) -> Choice {
    for _ in 0..3 {
        let program = match route(all, own, now) { Route::Here => return Choice::Own, Route::There(program) => return Choice::Other(program), Route::Trial(program) => program };
        let trial = release::start(&mut started(&program, arguments)).map_or_else(Trial::Fell, |child| watch(child, &place(all)));
        match trial { Trial::Shown => return Choice::Shown, Trial::Fell(why) => if turn_back(&place(all), &why).is_err() { return Choice::Own } }
    }
    Choice::Own
}

fn start_current(all: &Path, own: &Path, now: &str, arguments: &[std::ffi::OsString]) -> bool {
    let program = match choose(all, own, now, arguments) { Choice::Own => return false, Choice::Shown => return true, Choice::Other(program) => program };
    let mut command = started(&program, arguments);
    // whoever waits for this program waits for the other one
    #[cfg(unix)]
    { let _ = std::os::unix::process::CommandExt::exec(&mut command); false }
    #[cfg(not(unix))]
    { release::start(&mut command).is_ok() }
}
