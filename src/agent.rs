//! `registr agent`: tells the centre of one's own company how this computer is, takes signed updates from it and carries requests.
//! Three switches, each off until a person turns it on: `centre` (the company's own centre), `develop` (an anonymous count for those who make Registr),
//! `journal` (the journal goes with a fault, each time after it was shown). `registr agent show` prints the very bytes: they are made by the same functions that send them.
//! Settings lie beside the list of bases and only their owner reads them. Each step opens them anew under a lock, so a command and a running agent do not spoil each other's work.
use crate::agent_state as state;
use crate::http_client::{address, basic, fetch, fetch_file};
use crate::mcp::{obj, J};
use crate::release::{self, keep, End, Manifest};
use std::path::{Path, PathBuf};
use std::time::Duration;

type R<T> = Result<T, String>;
/// Events that wait for the net; older ones fall out.
pub const QUEUE: usize = 500;
/// Events of one message, as the centre takes them.
const TOGETHER: usize = 200;
/// Lines of a journal that go with a fault.
const LINES: usize = 50;
const DAY: i64 = 86_400;
/// Hours of the night when a computer may be updated without a person.
pub const NIGHT: std::ops::RangeInclusive<i64> = 1..=5;

/// Kinds of events: what broke, a copy of a base, a disk that is nearly full.
fn event(time: i64, kind: &str, text: &str) -> R<J> { Ok(obj([("id", release::random_hex(16)?.into()), ("time", release::utc(time).into()), ("kind", kind.into()), ("text", text.into())])) }

/// Where the settings of the window and of the agent are.
pub fn home() -> PathBuf {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(h) = var("REGISTR_AGENT_HOME") { return h }
    let dir = if cfg!(windows) { var("APPDATA") } else if cfg!(target_os = "macos") { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config"))) };
    dir.unwrap_or_else(|| ".".into()).join("registr")
}
/// The address of a build from the site; a build of one's own has none.
const REPORTS: Option<&str> = option_env!("REGISTR_REPORT_ADDRESS");
/// Where the anonymous count goes; an empty `REGISTR_FEEDBACK_URL` takes the place away. Without a place nothing is sent.
pub fn makers() -> Option<String> { std::env::var("REGISTR_FEEDBACK_URL").ok().or_else(|| REPORTS.map(Into::into)).map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub centre: bool, pub develop: bool, pub journal: bool, /** Updates at night without a question. */ pub night: bool,
    pub address: String, pub device: String, /** The secret of this device, 256 random bits. */ key: String, user: String, password: String,
    /// Those who may sign updates.
    pub keys: Vec<String>, pub region: String, pub kind: String,
    /// Commands of the administrator of this computer: is a new version well, and what to start anew after it.
    pub check: String, pub restart: String,
    pub interval: i64, /** The journals are read up to here. */ seen: i64, /** The last count sent to the makers. */ told: i64, /** The last talk with the centre. */ pub last: i64, pub backup: String,
    /// Results of installs that the centre has not heard yet.
    results: Vec<J>,
}
impl Settings {
    fn read(t: &str) -> R<Settings> {
        let j = J::read(t)?;
        let (w, b) = (|k: &str| j.text_of(k).unwrap_or("").to_string(), |k: &str| matches!(j.get(k), Some(J::Bool(true))));
        let n = |k: &str| j.get(k).and_then(|x| if let J::Num(n) = x { i64::try_from(*n).ok() } else { None }).unwrap_or(0);
        let l = |k: &str| if let Some(J::Arr(v)) = j.get(k) { v.clone() } else { vec![] };
        // `count` and not `develop` as in 0.4: versions of configurations are counted since, so a person is asked again
        Ok(Settings { centre: b("centre"), develop: b("count"), journal: b("journal"), night: b("night"), address: w("address"), device: w("device"), key: w("key"), user: w("user"), password: w("password"), keys: l("keys").iter().filter_map(|k| Some(k.str()?.into())).collect(),
            region: w("region"), kind: w("kind"), check: w("check"), restart: w("restart"), interval: n("interval"), seen: n("seen"), told: n("told"), last: n("last"), backup: w("backup"), results: l("results") })
    }
    fn write(&self) -> String {
        let t = |t: &String| J::Str(t.clone());
        obj([("centre", self.centre.into()), ("count", self.develop.into()), ("journal", self.journal.into()), ("night", self.night.into()), ("address", t(&self.address)), ("device", t(&self.device)), ("key", t(&self.key)), ("user", t(&self.user)), ("password", t(&self.password)),
            ("keys", J::Arr(self.keys.iter().map(t).collect())), ("region", t(&self.region)), ("kind", t(&self.kind)), ("check", t(&self.check)), ("restart", t(&self.restart)), ("interval", self.interval.into()), ("seen", self.seen.into()), ("told", self.told.into()), ("last", self.last.into()), ("backup", t(&self.backup)), ("results", J::Arr(self.results.clone()))]).write()
    }
    /// The journals are read anew from their first line.
    pub fn from_the_start(&mut self) { self.seen = 1 }
    /// It is allowed and a day has passed since the last one.
    fn owes_count(&self) -> bool { self.develop && crate::value::now() - self.told >= DAY }
    pub fn joined(&self) -> bool { !self.device.is_empty() && !self.key.is_empty() }
    pub fn kind(&self) -> &str { if self.kind.is_empty() { state::kind() } else { &self.kind } }
}
/// An update the centre offers and this computer believes.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer { pub id: String, pub manifest: Manifest, /** What stands now. */ pub now: String }
pub struct Agent { pub home: PathBuf, pub all: PathBuf, pub s: Settings, /** Holds the lock. */ _lock: Option<std::fs::File> }
/// The settings as they are, without waiting for anybody.
pub fn look(home: &Path) -> Settings { std::fs::read_to_string(home.join("agent/agent.json")).ok().and_then(|t| Settings::read(&t).ok()).unwrap_or_default() }

/// The same count from the program with windows, where no agent may be at work; whether it went out.
///
/// # Errors
/// The place did not answer, or another agent is busy.
pub fn tell_makers(home: &Path) -> R<bool> {
    if makers().is_none() || !look(home).owes_count() { return Ok(false) }
    Agent::open_in(home, &release::versions(), Duration::from_secs(1))?.tell_count()
}

impl Agent {
    pub fn open(home: &Path) -> R<Agent> { Self::open_in(home, &release::versions(), Duration::from_secs(20)) }
    /// `all`: the folder of versions; `wait`: for another agent that is at work.
    pub fn open_in(home: &Path, all: &Path, wait: Duration) -> R<Agent> {
        let dir = home.join("agent");
        std::fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        #[cfg(unix)]
        let _ = std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("lock")).map_err(|x| format!("{}: {x}", dir.display()))?;
        let t = std::time::Instant::now();
        while let Err(std::fs::TryLockError::WouldBlock) = f.try_lock() { if t.elapsed() >= wait { return Err(t!("Агент сейчас занят, повторите чуть позже").into()) } std::thread::sleep(Duration::from_millis(50)) }
        let file = dir.join("agent.json");
        // a spoilt file is an error: with empty settings the device would be lost
        let s = match std::fs::read_to_string(&file) { Ok(t) => Settings::read(&t).map_err(|x| format!("{}: {x}", file.display()))?, Err(x) if x.kind() == std::io::ErrorKind::NotFound => Settings::default(), Err(x) => return Err(format!("{}: {x}", file.display())) };
        Ok(Agent { home: home.into(), all: all.into(), s, _lock: Some(f) })
    }
    fn file(&self, n: &str) -> PathBuf { self.home.join("agent").join(n) }
    pub fn save(&self) -> R<()> { keep(&self.file("agent.json"), self.s.write().as_bytes()) }

    // ---- what goes out

    /// The version of the platform that works here: what the agent has installed, or this program.
    pub fn platform(&self) -> String { release::pointed(&self.all.join("registr")).and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned())).unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()) }
    pub fn state_body(&self) -> String { state::state(&self.home, &release::build(), &self.platform(), self.s.kind(), &self.s.region, &self.s.backup).write() }
    pub fn queue(&self) -> Vec<J> { std::fs::read_to_string(self.file("queue.txt")).unwrap_or_default().lines().filter_map(|l| J::read(l).ok()).collect() }
    fn keep_queue(&self, q: &[J]) -> R<()> { keep(&self.file("queue.txt"), q[q.len().saturating_sub(QUEUE)..].iter().map(|e| e.write() + "\n").collect::<String>().as_bytes()) }
    pub fn add(&self, more: Vec<J>) -> R<()> { if more.is_empty() { return Ok(()) } let mut q = self.queue(); q.extend(more); self.keep_queue(&q) }
    fn events_body(q: &[J]) -> String { obj([("events", J::Arr(q.iter().take(TOGETHER).cloned().collect()))]).write() }
    /// For the makers: nothing here says whose it is, and no number ties two counts together.
    pub fn develop_body(&self) -> String {
        let mut errors: Vec<String> = vec![];
        for f in state::faults(&state::bases(&self.home), crate::value::now() - 7 * DAY, 200) { if !matches!(&*f.text, "" | "…") && !errors.contains(&f.text) && errors.len() < 20 { errors.push(f.text) } }
        let (major, region) = (self.platform(), if self.s.region.is_empty() { "XX".to_string() } else { self.s.region.clone() });
        obj([("platform", major.into()), ("os", std::env::consts::OS.into()), ("region", region.into()), ("configurations", J::Arr(self.ours())), ("errors", J::Arr(errors.into_iter().map(J::Str).collect())), ("windows", J::Obj(windows(&self.home).into_iter().map(|(k, n)| (k, n.into())).collect()))]).write()
    }
    /// Ready configurations of Registr among the bases and their versions. A configuration of anybody else is never named.
    fn ours(&self) -> Vec<J> {
        let mut all: Vec<(String, String)> = state::bases(&self.home).iter().filter_map(|base| release::about(&state::dump(base)?)).map(|about| (about.0, about.2)).filter(|about| crate::catalogue::OURS.contains(&about.0.as_str())).collect();
        all.sort();
        all.dedup();
        all.into_iter().map(|(name, version)| obj([("name", name.into()), ("version", version.into())])).collect()
    }
    /// Reads the journals from the last time on. New errors stand in the queue; with the third switch the newest is made ready to be shown and sent.
    pub fn collect(&mut self) -> R<()> {
        let list = state::bases(&self.home);
        if self.s.seen == 0 { self.s.seen = crate::value::now() }
        let new = state::faults(&list, self.s.seen, TOGETHER);
        let Some(last) = new.first() else { return self.save() };
        self.s.seen = last.at;
        if self.s.journal {
            let lines: Vec<String> = state::faults(&list, 0, LINES).iter().map(|f| format!("{} {} {}", crate::value::date_text(f.at, "yyyy-MM-dd HH:mm:ss"), f.event, f.text)).collect();
            keep(&self.file("fault.json"), obj([("id", release::random_hex(16)?.into()), ("kind", "error".into()), ("text", if last.text.is_empty() { "…".into() } else { last.text.clone() }.into()), ("journal", lines.join("\n").into())]).write().as_bytes())?;
        }
        if self.s.centre { let shift = crate::value::now() - crate::zones::now_universal(); self.add(new.iter().rev().map(|f| event(f.at - shift, "error", &format!("{} {}", f.event, f.text))).collect::<R<_>>()?)? }
        self.save()
    }
    /// The body with a journal that waits for a person to say yes.
    pub fn fault(&self) -> Option<String> { std::fs::read_to_string(self.file("fault.json")).ok() }
    /// What would go out now, as pairs of an address and the bytes. A switch that is off is shown too: a person decides by what he sees.
    pub fn show(&mut self) -> R<Vec<(String, String)>> {
        let (on, asked) = (|b: bool| if b { "" } else { t!(" (выключено: не уходит)") }, self.s.address.clone());
        let q = if self.s.centre { self.collect()?; self.queue() } else { vec![] };
        let to = if asked.is_empty() { "…".to_string() } else { asked };
        let mut v = vec![(format!("POST {to}/hs/agent/v1/state{}", on(self.s.centre)), self.state_body())];
        if !q.is_empty() { v.push((format!("POST {to}/hs/agent/v1/events"), Self::events_body(&q))) }
        v.push((format!("POST {}{}", makers().as_deref().unwrap_or(t!("(адреса пока нет: никуда не уходит)")), on(self.s.develop)), self.develop_body()));
        if let Some(f) = self.fault() { v.push((format!("POST {to}/hs/agent/v1/feedback{}", on(self.s.journal)), f)) }
        Ok(v)
    }

    // ---- the centre

    fn fields(&self) -> Vec<(String, String)> { vec![("Authorization".into(), basic(&self.s.user, &self.s.password)), ("X-Registr-Device".into(), self.s.key.clone()), ("Content-Type".into(), "application/json; charset=utf-8".into())] }
    fn url(&self, what: &str) -> String { format!("{}/hs/agent/v1/{what}", self.s.address) }
    fn ask(&self, method: &str, what: &str, body: String) -> R<J> {
        let (code, d) = fetch(method, &self.url(what), self.fields(), body.into_bytes())?;
        let j = J::read(&String::from_utf8_lossy(&d)).unwrap_or(J::Null);
        match (code, j.text_of("error").unwrap_or("")) {
            (200, _) => Ok(j),
            (401, _) => Err("Центр не принял вход службы: проверьте пользователя с ролью «Агент» (REGISTR_AGENT_USER, REGISTR_AGENT_PASSWORD при подключении)".into()),
            (403, "code") => Err("Центр не принял код: он неверный, уже использован или устарел. Попросите новый".into()),
            (403, _) => Err("Центр больше не знает это устройство: его отключили. Подключите заново: registr agent leave, затем join".into()),
            (n, x) => Err(format!("Центр ответил кодом {n} {}", x.chars().take(60).collect::<String>())),
        }
    }
    /// Joins a centre with the code of one use. The secret is made here and only its hash goes; it is kept before it is sent, so an answer that was lost does no harm.
    pub fn join(&mut self, to: &str, code: &str, keys: &[String]) -> R<()> {
        if self.s.joined() { return Err(format!("Уже подключено к {}. Сначала: registr agent leave", self.s.address)) }
        let to = to.trim().trim_end_matches('/');
        address(to)?;
        if to.contains('?') { return Err("Адрес центра не может иметь «?»".into()) }
        for k in keys { let k = release::good_key(k)?; if !self.s.keys.contains(&k) { self.s.keys.push(k) } }
        self.s.address = to.into();
        self.s.user = std::env::var("REGISTR_AGENT_USER").unwrap_or_else(|_| "Агент".into());
        self.s.password = crate::host::secret("REGISTR_AGENT_PASSWORD")?.unwrap_or_default();
        if self.s.key.is_empty() { self.s.key = release::random_hex(32)? }
        self.save()?;
        let hash = { use sha2::Digest; crate::value::hex(&sha2::Sha256::digest(self.s.key.as_bytes())) };
        let j = self.ask("POST", "join", obj([("code", code.trim().into()), ("key", hash.into()), ("os", state::os().into()), ("build", release::build().into()), ("kind", self.s.kind().into()), ("region", self.s.region.clone().into())]).write())?;
        self.s.device = j.text_of("device").filter(|d| !d.is_empty()).unwrap_or("…").into();
        self.pace(&j);
        (self.s.centre, self.s.seen) = (true, crate::value::now());
        self.save()
    }
    /// Leaves the centre: it forgets the key, and here nothing of it stays. Gives what went wrong on the other side.
    pub fn leave(&mut self) -> R<Option<String>> {
        let said = if self.s.joined() { self.ask("POST", "leave", "{}".into()).err() } else { None };
        let s = &mut self.s;
        (s.centre, s.device, s.key, s.address, s.user, s.password, s.results, s.last) = (false, String::new(), String::new(), String::new(), String::new(), String::new(), vec![], 0);
        for f in ["queue.txt", "waiting.json"] { let _ = std::fs::remove_file(self.file(f)); }
        self.save().map(|_| said)
    }
    fn pace(&mut self, j: &J) { if let Some(J::Num(n)) = j.get("interval") { self.s.interval = i64::try_from(*n).unwrap_or(0).clamp(60, DAY) } }
    fn ready(&self) -> R<()> { if !self.s.centre { Err("Связь с центром выключена. Включить: registr agent set centre on".into()) } else if !self.s.joined() { Err("Центра нет: registr agent join <адрес> <код>".into()) } else { Ok(()) } }
    /// The count for the makers, once a day and only when a person has allowed it; whether it went out.
    pub fn tell_count(&mut self) -> R<bool> {
        let Some(address) = makers().filter(|_| self.s.owes_count()) else { return Ok(false) };
        let (code, _) = fetch("POST", &address, vec![("Content-Type".into(), "application/json; charset=utf-8".into())], self.develop_body().into_bytes())?;
        if !(200..300).contains(&code) { return Err(format!("Адрес разработчиков ответил кодом {code}")) }
        let _ = std::fs::remove_file(self.file("windows.txt"));
        self.s.told = crate::value::now();
        self.save().map(|()| true)
    }
    /// One talk with everybody who is allowed: state, events, results, updates, the count for the makers. `hour`: of this place; at night updates may go by themselves.
    pub fn once(&mut self, hour: i64) -> R<Vec<String>> {
        let mut said: Vec<String> = release::recover(&self.all).into_iter().map(|n| format!("{n}: проба новой версии прервалась, работает прежняя")).collect();
        self.adopt()?;
        self.collect()?;
        if self.s.centre && self.s.joined() {
            let j = self.ask("POST", "state", self.state_body())?;
            self.pace(&j);
            self.s.last = crate::value::now();
            self.save()?;
            loop {
                let q = self.queue();
                if q.is_empty() { break }
                self.ask("POST", "events", Self::events_body(&q))?;
                self.keep_queue(&q[q.len().min(TOGETHER)..])?;
                said.push(format!("Событий отправлено: {}", q.len().min(TOGETHER)));
            }
            self.tell_results()?;
            let offers = self.offers()?;
            let night = self.s.night && NIGHT.contains(&hour);
            for o in &offers { if night { said.push(self.install(o)?) } else { said.push(format!("Есть обновление: {} {} → {}. Поставить: registr agent install", o.manifest.name, o.now, o.manifest.version)) } }
            // the window reads what waits for a person
            let wait: Vec<J> = if night { vec![] } else { offers.iter().map(|o| obj([("name", o.manifest.name.clone().into()), ("now", o.now.clone().into()), ("version", o.manifest.version.clone().into())])).collect() };
            keep(&self.file("waiting.json"), J::Arr(wait).write().as_bytes())?;
        }
        if self.tell_count()? { said.push("Безымянный отчёт разработчикам отправлен".into()) }
        Ok(said)
    }
    /// A request of a person: his own words go as he wrote them.
    pub fn tell(&self, kind: &str, text: &str) -> R<()> {
        if !matches!(kind, "error" | "wish" | "thanks") { return Err("Вид обращения: error, wish или thanks".into()) }
        if text.trim().is_empty() { return Err(t!("Напишите, что случилось").into()) }
        self.ready()?;
        self.ask("POST", "feedback", obj([("id", release::random_hex(16)?.into()), ("kind", kind.into()), ("text", text.trim().chars().take(4000).collect::<String>().into()), ("journal", "".into())]).write()).map(|_| ())
    }
    /// Sends the fault with its journal. Only after a person has seen `body` and said yes: other bytes are not sent.
    pub fn send_fault(&self, body: &str) -> R<()> {
        if !self.s.journal { return Err("Отправка журнала выключена. Включить: registr agent set journal on".into()) }
        self.ready()?;
        if self.fault().as_deref() != Some(body) { return Err(t!("Журнал изменился, посмотрите его ещё раз").into()) }
        self.ask("POST", "feedback", body.into())?;
        self.drop_fault()
    }
    pub fn drop_fault(&self) -> R<()> { std::fs::remove_file(self.file("fault.json")).map_err(|x| x.to_string()) }

    // ---- updates

    fn tell_results(&mut self) -> R<()> {
        while let Some(r) = self.s.results.first().cloned() { self.ask("POST", "result", r.write())?; self.s.results.remove(0); self.save()? }
        Ok(())
    }
    /// A result is written down first: the centre hears of it later when the net is gone now.
    fn result(&mut self, id: &str, result: &str, version: &str, seconds: i64, error: &str) -> R<()> {
        self.s.results.push(obj([("id", id.into()), ("result", result.into()), ("version", version.into()), ("seconds", seconds.into()), ("error", state::clean(error).into())]));
        self.save()?;
        // a lost net is no fault of the install
        let _ = self.tell_results();
        Ok(())
    }
    /// The base of this configuration in the list: its place and its version. What a developer keeps as EDT or .cf is his own business.
    fn place(&self, name: &str) -> Option<(PathBuf, String)> {
        state::bases(&self.home).into_iter().filter(|b| b.path.is_dir()).find_map(|b| { let d = state::dump(&b).filter(|d| release::follow(&b.path).canonicalize().map(crate::source::plain).is_ok_and(|p| p == *d))?; let (n, _, v) = release::about(&d)?; (n == name).then_some((b.path, v)) })
    }
    /// What the centre offers, checked: signature, build, term, version. What is not good is refused here and the centre hears why.
    pub fn offers(&mut self) -> R<Vec<Offer>> {
        self.ready()?;
        let j = self.ask("GET", "updates", String::new())?;
        let Some(J::Arr(list)) = j.get("updates") else { return Ok(vec![]) };
        let mut out = vec![];
        for u in list.iter().take(50) {
            let w = |k: &str| u.text_of(k).unwrap_or("").to_string();
            let id = w("id");
            // it becomes a part of an address
            if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') { continue }
            let m = match release::verify(&w("manifest"), &w("signature"), &self.s.keys, crate::zones::now_universal()) { Ok(m) => m, Err(x) => { self.result(&id, "failed", "", 0, &x)?; continue } };
            let now = if m.platform { self.platform() } else { match self.place(&m.name) { Some(p) => p.1, None => continue } };
            // it is here already: the answer about it was lost, or a person has put it by hand
            if now == m.version { self.result(&id, "installed", &m.version, 0, "")?; continue }
            match release::allowed(&m, &now) { Ok(()) => out.push(Offer { id, manifest: m, now }), Err(x) => self.result(&id, "failed", &m.version, 0, &x)? }
        }
        Ok(out)
    }
    /// Takes the package and puts it in; whatever happens the version before still works. Gives a line for a person.
    pub fn install(&mut self, o: &Offer) -> R<String> {
        let (t, m) = (std::time::Instant::now(), &o.manifest);
        let file = self.file("package.part");
        let got = fetch_file(&self.url(&format!("file/{}", o.id)), self.fields(), &file, m.size);
        match got { Ok(200) => {} Ok(n) => return Err(format!("Центр не отдал файл обновления: код {n}")), Err(x) => { let _ = std::fs::remove_file(&file); return Err(x) } }
        let old = if m.platform { std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())).unwrap_or_default() } else { self.place(&m.name).map(|p| p.0).unwrap_or_default() };
        let check = Some(self.s.check.clone()).filter(|c| !c.is_empty());
        let end = release::install(m, &file, &old, &self.all, check.as_deref());
        let _ = std::fs::remove_file(&file);
        let spent = t.elapsed().as_secs() as i64;
        Ok(match end {
            End::Installed(d) => {
                if !m.platform { let f = self.file("adopted.txt"); let mut a = std::fs::read_to_string(&f).unwrap_or_default(); for b in state::bases(&self.home) { if b.path != self.all.join(&m.name) && state::dump(&b).and_then(|d| release::about(&d)).is_some_and(|x| x.0 == m.name) && b.path.is_dir() { let l = format!("{}\t{}\n", b.path.display(), m.name); if !a.contains(&l) { a += &l } } } keep(&f, a.as_bytes())?; self.adopt()? }
                self.result(&o.id, "installed", &m.version, spent, "")?;
                let more = if self.s.restart.is_empty() { String::new() } else { release::shell(&self.s.restart, &d).err().map(|x| format!("; перезапуск: {x}")).unwrap_or_default() };
                format!("{} {} → {}: установлено, работает из {}{more}", m.name, o.now, m.version, d.display())
            }
            End::Back(x) => { self.result(&o.id, "returned", &m.version, spent, &x)?; format!("{} {}: {x}. Работает прежняя версия {}", m.name, m.version, o.now) }
            End::Refused(x) => { self.result(&o.id, "failed", &m.version, spent, &x)?; format!("{} {}: не поставлено: {x}", m.name, m.version) }
        })
    }
    /// The list of bases opens a configuration that is updated through its pointer. The window may write its older list again, so this is looked after each time.
    fn adopt(&self) -> R<()> {
        let list = self.home.join("bases.txt");
        let (Ok(a), Ok(t)) = (std::fs::read_to_string(self.file("adopted.txt")), std::fs::read_to_string(&list)) else { return Ok(()) };
        let new: String = t.lines().map(|l| {
            let mut c: Vec<String> = l.split('\t').map(Into::into).collect();
            if c.len() >= 4 { if let Some((_, n)) = a.lines().filter_map(|x| x.split_once('\t')).find(|x| x.0 == c[1]) { c[1] = self.all.join(n).to_string_lossy().into_owned() } }
            c.join("\t") + "\n"
        }).collect();
        if new.lines().eq(t.lines()) { Ok(()) } else { keep(&list, new.as_bytes()) }
    }
}
/// What waits for a person, for the window: name, version now, new version.
pub fn waiting(home: &Path) -> Vec<(String, String, String)> {
    let Some(J::Arr(v)) = std::fs::read_to_string(home.join("agent/waiting.json")).ok().and_then(|t| J::read(&t).ok()) else { return vec![] };
    v.iter().map(|o| { let w = |k: &str| o.text_of(k).unwrap_or("").to_string(); (w("name"), w("now"), w("version")) }).collect()
}
/// Counts of windows by their kinds, never by their names.
pub fn windows(home: &Path) -> Vec<(String, i64)> { std::fs::read_to_string(home.join("agent/windows.txt")).unwrap_or_default().lines().filter_map(|l| { let (k, n) = l.split_once('\t')?; Some((k.to_string(), n.parse().ok()?)) }).collect() }
/// A window of this kind has been opened. Only with the second switch on; `kind`: a word of the platform (`Справочник`, `Документ`…).
pub fn opened(home: &Path, kind: &str) {
    if !look(home).develop { return }
    let k = match &*kind.to_lowercase() { "справочник" | "catalog" => "catalog", "документ" | "document" => "document", "журналдокументов" | "documentjournal" => "journal", "отчет" | "report" => "report", "обработка" | "dataprocessor" => "processor", k if k.starts_with("регистр") || k.ends_with("register") => "register", _ => "other" };
    let mut v = windows(home);
    match v.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += 1, None => v.push((k.into(), 1)) }
    v.sort();
    let _ = keep(&home.join("agent/windows.txt"), v.iter().map(|(k, n)| format!("{k}\t{n}\n")).collect::<String>().as_bytes());
}
/// `registr backup` has made a good copy. Remembered only where there is an agent.
pub fn backed_up() { let h = home(); if h.join("agent/agent.json").exists() { if let Ok(mut a) = Agent::open(&h) { a.s.backup = release::utc(crate::zones::now_universal()); let _ = a.save(); } } }
/// How long to wait after `n` failures one after another: twice as long each time, up to an hour, and never the same for everybody.
pub fn rest(n: u32, dice: u8) -> Duration { let s = (30u64 << n.min(7)).min(3600); Duration::from_millis(s * 500 + s * 500 * dice as u64 / 255) }

const HOW: &str = "registr agent join <адрес> <код> [--key открытый ключ]… [--region UZ-TK] [--kind computer]   подключить к центру своей компании
registr agent run | once                     работать постоянно | связаться один раз
registr agent status | show                  состояние | точно то, что уходит, байт в байт
registr agent set centre|develop|journal|night on|off
registr agent set region|kind|check|restart|key <значение>   check: команда, которая проверяет новую версию; restart: что запустить после неё; пусто: убрать
registr agent install [--yes] | back <имя>   поставить предложенное | вернуть прежнюю версию
registr agent tell error|wish|thanks <текст> | report   написать в центр | показать ошибку с журналом и отправить, если согласны
registr agent leave                          отключиться";
fn yes(ask: &str) -> bool { eprint!("{ask} [y/N] "); let mut t = String::new(); std::io::stdin().read_line(&mut t).is_ok() && matches!(&*t.trim().to_lowercase(), "y" | "yes" | "д" | "да" | "ha") }
fn hour() -> i64 { crate::value::now().rem_euclid(DAY) / 3600 }
/// `registr agent …`
pub fn command(a: &[&str]) -> R<()> {
    let h = home();
    let open = || Agent::open(&h);
    match a {
        ["join", to, code, more @ ..] => {
            let (mut g, mut keys) = (open()?, vec![]);
            for w in more.chunks(2) { match w { ["--key", k] => keys.push(k.to_string()), ["--region", r] => g.set("region", r)?, ["--kind", k] => g.set("kind", k)?, _ => return Err(HOW.into()) } }
            g.join(to, code, &keys)?;
            println!("Подключено: {}. Имя в центре: {}", g.s.address, g.s.device);
            if g.s.keys.is_empty() { println!("Обновления не ставятся, пока не назван открытый ключ: registr agent set key <ключ>") }
            println!("Что уходит: registr agent show. Работать постоянно: registr agent run");
        }
        ["once"] => for l in open()?.once(hour())? { println!("{l}") },
        ["run"] => {
            crate::host::listen();
            println!("Агент запущен");
            let mut bad = 0;
            loop {
                let mut d = [0];
                let _ = crate::db::random(&mut d);
                let wait = match open().and_then(|mut g| { let l = g.once(hour())?; Ok((l, g.s.interval)) }) {
                    Ok((l, n)) => { bad = 0; for l in l { println!("{l}") } let n = n.max(60) as u64 * 1000; Duration::from_millis(n * 9 / 10 + n * d[0] as u64 / 1275) }
                    Err(x) => { eprintln!("{x}"); bad += 1; rest(bad - 1, d[0]) }
                };
                if !crate::host::rest(wait) { println!("Агент остановлен"); return Ok(()) }
            }
        }
        ["status"] => {
            let s = look(&h);
            let on = |b| if b { "включено" } else { "выключено" };
            println!("Центр своей компании: {}{}", on(s.centre), if s.joined() { format!(", {} ({})", s.address, s.device) } else { ", не подключено".into() });
            if s.last > 0 { println!("Последняя связь: {}", crate::value::date_text(s.last, "dd.MM.yyyy HH:mm")) }
            println!("Помощь развитию Registr: {}{}\nЖурнал вместе с ошибкой: {}\nУстановка ночью без вопроса: {}\nВид устройства: {}, регион: {}\nОткрытых ключей для обновлений: {}", on(s.develop), if makers().is_none() { " (адреса пока нет, ничего не уходит)" } else { "" }, on(s.journal), on(s.night), s.kind(), if s.region.is_empty() { "не выбран" } else { &s.region }, s.keys.len());
            for (n, a, b) in waiting(&h) { println!("Ждёт решения: {n} {a} → {b}") }
        }
        ["show"] => for (to, body) in open()?.show()? { println!("{to}\n{body}") },
        ["set", what, value @ ..] => { let mut g = open()?; g.set(what, &value.join(" "))?; g.save()?; println!("Сохранено") }
        ["install", more @ ..] => {
            let mut g = open()?;
            let l = g.offers()?;
            if l.is_empty() { println!("Обновлений нет") }
            for o in &l { if *more == ["--yes"] || yes(&format!("Поставить {} {} → {}?", o.manifest.name, o.now, o.manifest.version)) { println!("{}", g.install(o)?) } }
        }
        ["back", name] => println!("Работает {}", release::back(&open()?.all, name)?.display()),
        ["tell", kind, text @ ..] => { open()?.tell(kind, &text.join(" "))?; println!("Отправлено") }
        ["report"] => {
            let mut g = open()?;
            g.collect()?;
            let Some(b) = g.fault() else { println!("Ошибок с журналом нет"); return Ok(()) };
            println!("{b}");
            if yes("Отправить это в центр?") { g.send_fault(&b)?; println!("Отправлено") } else { g.drop_fault()?; println!("Не отправлено и удалено") }
        }
        ["leave"] => { if let Some(x) = open()?.leave()? { println!("Центр не ответил, пусть его администратор отзовёт ключ устройства: {x}") } println!("Отключено") }
        _ => println!("{HOW}"),
    }
    Ok(())
}
impl Agent {
    /// A setting by its name, as a person types it.
    pub fn set(&mut self, what: &str, v: &str) -> R<()> {
        let v = v.trim();
        let flag = || match v { "on" => Ok(true), "off" => Ok(false), _ => Err(format!("{what}: on или off")) };
        match what {
            "centre" => self.s.centre = flag()?, "develop" => { self.s.develop = flag()?; if !self.s.develop { let _ = std::fs::remove_file(self.file("windows.txt")); } }
            "journal" => { self.s.journal = flag()?; if !self.s.journal { let _ = self.drop_fault(); } }
            "night" => self.s.night = flag()?,
            "region" => { if !v.is_empty() && !state::REGIONS.iter().any(|r| r.0 == v) { return Err(format!("Регион: {}", state::REGIONS.map(|r| format!("{} {}", r.0, r.1)).join(", "))) } self.s.region = v.into() }
            "kind" => { if !v.is_empty() && !state::KINDS.contains(&v) { return Err(format!("Вид: {}", state::KINDS.join(", "))) } self.s.kind = v.into() }
            "check" => self.s.check = v.into(), "restart" => self.s.restart = v.into(),
            "key" => if v.is_empty() { self.s.keys.clear() } else { let k = release::good_key(v)?; if !self.s.keys.contains(&k) { self.s.keys.push(k) } },
            _ => return Err(HOW.into()),
        }
        Ok(())
    }
}
