//! `СервисыИнтеграции`: messages between bases and other systems over HTTP, none lost and none twice. There is no bus of ours: a base sends straight to the address of the other side.
//! A message is a row of `_Исходящие`, written in the transaction of the document, so a rollback takes it away too. A sender (`registr queue`, `registr http`, `registr jobs`) gives the rows of a channel
//! to its address one after another: the next one goes only after an answer 2xx to the one before. After a fault it waits, longer each time; after the last try the channel stands until `registr queue retry` or `drop`: else the order would be lost.
//! An answer may be lost, so a message may be sent again; the side that receives (`POST /queue/<service>/<channel>` of `registr http`) keeps its id in the transaction of the handler and runs no handler for an id that it has.
//! A message may have `ДатаУстаревания`: past it the message is not sent any more, nor does it hold those behind it; the date goes along, and a receiver that gets the message too late answers 410 and runs no handler.
//! Addresses and secrets belong to the base: `registr queue set`. They are never in texts of errors, in the journal, or in `status`.
use crate::db::{Db, Sql};
use crate::extra::{value as made, Extra};
use crate::http::{percent, unpercent};
use crate::http_client::whole;
use crate::interp::{map_put, truth, Interp, Res};
use crate::jobs::need;
use crate::journal::{Journal, Level, Said, Who};
use crate::jwt::J;
use crate::meta::Config;
use crate::objects::{MapObj, Obj};
use crate::value::{self, Value};
use crate::wire::{as_bag, bag, Body};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
const NOTE: &str = "СервисыИнтеграции";
const OUT: &str = "_Исходящие";
const IN: &str = "_Принятые";
/// What is sent is remembered without its body for a month.
const KEPT: i64 = 30 * 24 * 3600 * 1000;
/// Texts that go in the head of a request, all together.
const HEAD: usize = 16 << 10;
/// `Состояние` of a row. The index has only those that are not over.
const WAITS: i64 = 0;
const FAILED: i64 = 1;
const SENT: i64 = 2;
const DROPPED: i64 = 3;
/// `ДатаУстаревания` has come before the message was given over.
const LATE: i64 = 4;

/// `sends`: `НаправлениеСообщения`; `handler`: the procedure of the module of the service.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Channel { name: String, outer: String, sends: bool, handler: String }
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Service { pub(crate) name: String, channels: Vec<Channel> }
fn alike(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }
/// Services of a configuration.
pub(crate) fn read(cfg: &Config) -> R<Vec<Service>> {
    use crate::meta::{child, parse, txt};
    let dir = cfg.root.join("IntegrationServices");
    crate::metadata::names(&dir).into_iter().map(|name| {
        let p = dir.join(format!("{name}.xml"));
        let t = crate::meta::read(&p)?;
        let d = parse(&p, &t)?;
        let channels = d.descendants().filter(|n| n.tag_name().name() == "IntegrationServiceChannel").filter_map(|n| child(n, "Properties")).map(|p| {
            let name = txt(p, "Name");
            let outer = Some(txt(p, "ExternalIntegrationServiceChannelName")).filter(|t| !t.is_empty()).unwrap_or_else(|| name.clone());
            Channel { outer, sends: txt(p, "MessageDirection") != "Receive", handler: txt(p, "ReceiveMessageProcessing").to_lowercase(), name }
        }).collect();
        Ok(Service { name, channels })
    }).collect()
}
/// The tables, when the configuration has such services.
pub(crate) fn tables(c: &Db, cfg: &Config, columns: &dyn Fn(&str) -> R<Vec<String>>) -> R<String> {
    if crate::metadata::names(&cfg.root.join("IntegrationServices")).is_empty() { return Ok(String::new()) }
    let (text, blob, count) = if c.is_pg() { ("text COLLATE \"C\"", "bytea", "BIGSERIAL PRIMARY KEY") } else { ("TEXT", "BLOB", "INTEGER PRIMARY KEY AUTOINCREMENT") };
    // tables of the first version had no `Срок`
    let have = columns(OUT)?;
    let old = if have.is_empty() || have.iter().any(|n| *n == c.name("Срок")) { String::new() } else { format!("ALTER TABLE \"{OUT}\" ADD COLUMN \"Срок\" BIGINT;") };
    Ok(format!("CREATE TABLE IF NOT EXISTS \"{OUT}\"(\"Номер\" {count}, \"Ид\" {text}, \"Сервис\" {text}, \"Канал\" {text}, \"Отправитель\" {text}, \"Получатель\" {text}, \"Параметры\" {text}, \"Тело\" {blob}, \"Создано\" BIGINT, \"Состояние\" BIGINT, \"Попыток\" BIGINT, \"Следующая\" BIGINT, \"Ошибка\" {text}, \"Конец\" BIGINT, \"Срок\" BIGINT);{old}\
        CREATE UNIQUE INDEX IF NOT EXISTS \"{OUT}_u\" ON \"{OUT}\"(\"Ид\", \"Сервис\", \"Канал\");CREATE INDEX IF NOT EXISTS \"{OUT}_o\" ON \"{OUT}\"(\"Сервис\", \"Канал\", \"Номер\") WHERE \"Состояние\" < 2;CREATE INDEX IF NOT EXISTS \"{OUT}_l\" ON \"{OUT}\"(\"Срок\") WHERE \"Состояние\" < 2 AND \"Срок\" IS NOT NULL;\
        CREATE TABLE IF NOT EXISTS \"{IN}\"(\"Ид\" {text}, \"Сервис\" {text}, \"Канал\" {text}, \"Когда\" BIGINT, PRIMARY KEY(\"Ид\", \"Сервис\", \"Канал\"));"))
}

// ---- settings of the base

/// Of a service, or of one of its channels: `Обмен.Заказы`. `user` empty: the secret is a token (Bearer).
#[derive(Clone, Default, PartialEq)]
struct Set { name: String, url: String, user: String, secret: String, inner: String, on: Option<bool> }
impl Set {
    fn active(&self) -> bool { self.on.unwrap_or(!self.url.is_empty()) }
    fn field(&self) -> Option<String> { if !self.user.is_empty() { Some(crate::http_client::basic(&self.user, &self.secret)) } else { (!self.secret.is_empty()).then(|| format!("Bearer {}", self.secret)) } }
    /// For people: a path of an address may be a secret itself, so only the server is shown.
    fn shown(&self) -> String {
        if self.url.is_empty() { return "адрес не задан".into() }
        let at = crate::http_client::address(&self.url).map(|a| format!("{}:{}", a.1, a.2)).unwrap_or_else(|_| "адрес неверен".into());
        format!("{at}, {}", if !self.user.is_empty() { "вход по паролю" } else if !self.secret.is_empty() { "вход по токену" } else { "без входа" })
    }
}
fn sets(c: &Db) -> R<Vec<Set>> {
    let Some(t) = crate::settings::note(c, NOTE)? else { return Ok(vec![]) };
    let J::List(l) = J::read(&t).map_err(|_| "Настройки сервисов интеграции не прочитаны")? else { return Ok(vec![]) };
    Ok(l.iter().map(|j| { let t = |n: &str| j.str(n).unwrap_or("").to_string(); Set { name: t("name"), url: t("url"), user: t("user"), secret: t("secret"), inner: t("inner"), on: if let Some(J::Bool(b)) = j.get("on") { Some(*b) } else { None } } }).collect())
}
fn put_sets(c: &Db, all: &[Set]) -> R<()> {
    let one = |s: &Set| J::Map([("name", &s.name), ("url", &s.url), ("user", &s.user), ("secret", &s.secret), ("inner", &s.inner)].into_iter().filter(|x| !x.1.is_empty()).map(|(n, v)| (n.to_string(), J::Str(v.clone()))).chain(s.on.map(|b| ("on".into(), J::Bool(b)))).collect());
    crate::settings::put_note(c, NOTE, &J::List(all.iter().map(one).collect()).text())
}
fn set_of(all: &[Set], name: &str) -> Set { all.iter().find(|s| alike(&s.name, name)).cloned().unwrap_or_else(|| Set { name: name.into(), ..Default::default() }) }
/// Where a channel sends; `None`: the service is off, or nobody has said where.
fn way(all: &[Set], s: &Service, c: &Channel) -> Option<Set> {
    let whole = set_of(all, &s.name);
    if whole.on == Some(false) { return None }
    let own = set_of(all, &format!("{}.{}", s.name, c.name));
    if !own.url.is_empty() { return Some(own) }
    (!whole.url.is_empty()).then(|| Set { url: format!("{}/{}", whole.url.trim_end_matches('/'), percent(&c.outer, "-_.~")), ..whole })
}

// ---- the sender

/// `tries`: after so many a message is failed; `first`, `most`: the pause after the first fault, doubled after each next one up to the longest.
#[derive(Clone, Debug)]
pub struct Rules { pub tries: i64, pub first: Duration, pub most: Duration }
impl Default for Rules {
    fn default() -> Rules { Rules { tries: std::env::var("REGISTR_QUEUE_TRIES").ok().and_then(|v| v.trim().parse().ok()).filter(|n| *n > 0).unwrap_or(50), first: Duration::from_secs(5), most: Duration::from_secs(3600) } }
}
impl Rules { fn pause(&self, tries: i64) -> i64 { (self.first.as_millis() as i64).saturating_mul(1 << (tries - 1).clamp(0, 30)).min(self.most.as_millis() as i64) } }
fn clock() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
fn int(v: &Sql) -> i64 { match v { Sql::Int(n) => *n, Sql::Num(n) => (*n).try_into().unwrap_or(0), _ => 0 } }
fn txt(v: &Sql) -> String { if let Sql::Text(t) = v { t.clone() } else { String::new() } }
fn text(t: &str) -> Sql { Sql::Text(t.into()) }
/// Who sends now is alone, in whatever program; when he dies the system lets the next one in. Else two of them could change the order.
enum Turn<'a> { File(#[allow(dead_code)] std::fs::File), Pg(&'a Db) }
impl Drop for Turn<'_> { fn drop(&mut self) { if let Turn::Pg(c) = self { let _ = c.rows("SELECT pg_advisory_unlock(hashtextextended('registr.queue:' || current_schema(), 0))", &[]); } } }
fn turn<'a>(c: &'a Db, base: &str) -> R<Option<Turn<'a>>> {
    if c.is_pg() { return Ok(matches!(c.rows("SELECT pg_try_advisory_lock(hashtextextended('registr.queue:' || current_schema(), 0))", &[])?.first().map(|r| &r[0]), Some(Sql::Bool(true))).then_some(Turn::Pg(c))) }
    let p = format!("{base}-queue.lock");
    let f = std::fs::File::options().create(true).truncate(false).write(true).open(&p).map_err(|x| format!("{p}: {x}"))?;
    match f.try_lock() { Ok(()) => Ok(Some(Turn::File(f))), Err(std::fs::TryLockError::WouldBlock) => Ok(None), Err(x) => Err(format!("{p}: {x}")) }
}
/// What a pass has done. `late`: so many are out of date and will not be sent; `busy`: somebody else sends now.
#[derive(Default, Debug)]
pub struct Done { pub sent: usize, pub late: usize, pub faults: Vec<String>, pub busy: bool }
/// Sends all that is due. Nothing of it is in a transaction: a slow receiver holds nobody.
fn pass(c: &Db, base: &str, all: &[Service], rules: &Rules, go: &dyn Fn() -> bool) -> R<Done> {
    let mut done = Done::default();
    let some = |w: &str| c.rows(&format!("SELECT 1 FROM \"{OUT}\" WHERE \"Состояние\" < 2 AND {w} <= ?1 LIMIT 1"), &[Sql::Int(clock())]).map(|r| !r.is_empty());
    let late = some("\"Срок\" IS NOT NULL AND \"Срок\"")?;
    if !late && !some("\"Состояние\" = 0 AND \"Следующая\"")? { return Ok(done) }
    let Some(_turn) = turn(c, base)? else { done.busy = true; return Ok(done) };
    // whatever is out of date goes away, also what a channel stands for or nobody sends
    if late { done.late += c.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = {LATE}, \"Конец\" = ?1, \"Тело\" = NULL WHERE \"Состояние\" < 2 AND \"Срок\" IS NOT NULL AND \"Срок\" <= ?1"), &[Sql::Int(clock())])? as usize }
    let sets = sets(c)?;
    for s in all { for ch in s.channels.iter().filter(|c| c.sends) {
        let Some(to) = way(&sets, s, ch) else { continue };
        // one connection for all that goes now
        let line = RefCell::new(None);
        while go() {
            let Some(r) = c.rows(&format!("SELECT \"Номер\", \"Состояние\", \"Следующая\", \"Попыток\", \"Срок\" FROM \"{OUT}\" WHERE \"Состояние\" < 2 AND \"Сервис\" = ?1 AND \"Канал\" = ?2 ORDER BY \"Номер\" LIMIT 1"), &[text(&s.name), text(&ch.name)])?.pop() else { break };
            let (number, now) = (int(&r[0]), clock());
            let due = if let Sql::Null = r[4] { None } else { Some(int(&r[4])) };
            let out_of_date = || c.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = {LATE}, \"Конец\" = ?2, \"Тело\" = NULL WHERE \"Номер\" = ?1"), &[Sql::Int(number), Sql::Int(clock())]);
            if due.is_some_and(|t| t <= now) { out_of_date()?; done.late += 1; continue }
            // the first one holds the others: they go in their order
            if int(&r[1]) != WAITS || int(&r[2]) > now { break }
            let Some(m) = c.rows(&format!("SELECT \"Ид\", \"Отправитель\", \"Получатель\", \"Параметры\", \"Создано\", \"Тело\" FROM \"{OUT}\" WHERE \"Номер\" = ?1"), &[Sql::Int(number)])?.pop() else { break };
            let mut fields = vec![("Content-Type".into(), "application/octet-stream".into()), ("X-Message-Id".into(), txt(&m[0])), ("X-Message-Date".into(), int(&m[4]).to_string())];
            for (n, k) in [("X-Message-Sender", 1), ("X-Message-Recipient", 2), ("X-Message-Parameters", 3)] { let v = txt(&m[k]); if !v.is_empty() { fields.push((n.into(), v)) } }
            if let Some(t) = due { fields.push(("X-Message-Expires".into(), t.to_string())) }
            if let Some(f) = to.field() { fields.push(("Authorization".into(), f)) }
            let body = if let Sql::Blob(b) = &m[5] { b.clone() } else { vec![] };
            let bad = match crate::http_client::deliver(&line, &to.url, fields, body) {
                // his clock is ahead of ours, or the message was long on its way
                Ok(410) if due.is_some() => { out_of_date()?; done.late += 1; continue }
                Ok(200..=299) => None, Ok(n) => Some(format!("ответ {n}")), Err(x) => Some(if to.secret.is_empty() { x } else { x.replace(&to.secret, "…") }) };
            let now = clock();
            let Some(why) = bad else {
                c.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = {SENT}, \"Попыток\" = \"Попыток\" + 1, \"Конец\" = ?2, \"Тело\" = NULL, \"Параметры\" = '', \"Ошибка\" = '' WHERE \"Номер\" = ?1"), &[Sql::Int(number), Sql::Int(now)])?;
                done.sent += 1;
                continue
            };
            let tries = int(&r[3]) + 1;
            let last = tries >= rules.tries;
            c.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = ?2, \"Попыток\" = ?3, \"Следующая\" = ?4, \"Ошибка\" = ?5 WHERE \"Номер\" = ?1 AND \"Состояние\" = 0"), &[Sql::Int(number), Sql::Int(if last { FAILED } else { WAITS }), Sql::Int(tries), Sql::Int(now + rules.pause(tries)), text(&why)])?;
            let why = format!("{}.{}, сообщение {}, попытка {tries}: {why}{}", s.name, ch.name, txt(&m[0]), if last { "; канал остановлен" } else { "" });
            if last {
                let who = Arc::new(Who { user: [0; 16], name: String::new(), computer: crate::sessions::computer(), app: "BackgroundJob", session: 0 });
                Journal::beside(base).say(Level::Error, who, Said { event: "СервисИнтеграции.Отправка".into(), text: format!("СервисИнтеграции.{}", s.name), comment: why.clone(), ..Default::default() }, None);
            }
            done.faults.push(why);
            break
        }
    } }
    Ok(done)
}
fn late_text(d: &Done) -> Option<String> { (d.late > 0).then(|| format!("Устарело и не отправлено: {}", d.late)) }
fn forget_old(c: &Db) -> R<()> { c.run(&format!("DELETE FROM \"{OUT}\" WHERE \"Состояние\" >= 2 AND \"Конец\" < ?1"), &[Sql::Int(clock() - KEPT)]).map(|_| ()) }
fn open(base: &str) -> R<Db> { let c = Db::open(base)?; c.wait(20_000)?; Ok(c) }
/// A thread that sends while the server or the scheduler works.
pub(crate) struct Sender(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Sender {
    /// `None`: the configuration has nothing to send.
    pub(crate) fn start(cfg: &Config, base: &str, rules: Rules) -> R<Option<Sender>> {
        let all = read(cfg)?;
        if !all.iter().any(|s| s.channels.iter().any(|c| c.sends)) { return Ok(None) }
        let stop = Arc::new(AtomicBool::new(false));
        let (s, base) = (stop.clone(), base.to_string());
        let t = std::thread::Builder::new().name("queue".into()).spawn(move || {
            let (mut c, mut old): (Option<Db>, Option<Instant>) = (None, None);
            while !s.load(SeqCst) {
                if c.is_none() { c = open(&base).ok() }
                if let Some(x) = &c {
                    if old.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) { let _ = forget_old(x); old = Some(Instant::now()) }
                    // the base has been away: the next time by a new connection
                    if pass(x, &base, &all, &rules, &|| !s.load(SeqCst)).is_err() { c = None }
                }
                for _ in 0..10 { if s.load(SeqCst) { return } std::thread::sleep(Duration::from_millis(100)) }
            }
        }).map_err(|x| x.to_string())?;
        Ok(Some(Sender(stop, Some(t))))
    }
}
impl Drop for Sender {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
        // a receiver that is slow is not waited for: what he has not confirmed will be sent again
        let t = Instant::now();
        while self.1.as_ref().is_some_and(|t| !t.is_finished()) && t.elapsed() < Duration::from_secs(3) { std::thread::sleep(Duration::from_millis(10)) }
        if self.1.as_ref().is_some_and(|t| t.is_finished()) { if let Some(t) = self.1.take() { let _ = t.join(); } }
    }
}

// ---- the receiver

/// A place of a message among services; `None`: the address is not of this kind. `Some(None)`: there is no such channel.
pub(crate) fn aim(all: &[Service], target: &str) -> Option<Option<(usize, usize)>> {
    let p: Vec<String> = target.split('?').next().unwrap_or("").split('/').filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(&unpercent(p, false)).into_owned()).collect();
    let at = p.iter().take(2).position(|p| p.eq_ignore_ascii_case("queue"))?;
    let [s, c] = &p[at + 1..] else { return Some(None) };
    Some(all.iter().position(|x| alike(&x.name, s)).and_then(|k| Some((k, all[k].channels.iter().position(|x| !x.sends && (alike(&x.name, c) || alike(&x.outer, c)))?))))
}
/// Where messages are taken, for the person who starts the server.
pub(crate) fn places(all: &[Service]) -> Vec<String> { all.iter().flat_map(|s| s.channels.iter().filter(|c| !c.sends).map(move |c| format!("/queue/{}/{}", s.name, c.outer))).collect() }
pub(crate) fn title(all: &[Service], at: (usize, usize)) -> String { format!("СервисИнтеграции.{}.{}", all[at.0].name, all[at.0].channels[at.1].name) }
/// One message that has come: the code of the answer and its text. An error: nothing of it stays, and he may send it again.
pub(crate) fn receive(i: &Interp, all: &[Service], at: (usize, usize), fields: &[(String, String)], body: &[u8]) -> Res<(u16, &'static str)> {
    let (s, c) = (&all[at.0], &all[at.0].channels[at.1]);
    if !i.can_named("use", &format!("integrationservice.{}.integrationservicechannel.{}", s.name, c.name).to_lowercase()) {
        i.journal_say(Level::Error, Said { event: "_$Access$_.AccessDenied".into(), text: format!("Использование: {}", title(all, at)), ..Default::default() }, false);
        return Ok((403, "Access denied"))
    }
    if set_of(&sets(&i.db)?, &s.name).on == Some(false) { return Ok((503, "The service is off")) }
    let field = |n: &str| fields.iter().find(|f| f.0.eq_ignore_ascii_case(n)).map_or("", |f| f.1.trim());
    let plain = |t: &str| String::from_utf8_lossy(&unpercent(t, false)).into_owned();
    // ids of two systems that count from one would meet, and a message would be lost
    let Some(id) = crate::meta::uuid(field("X-Message-Id")) else { return Ok((400, "X-Message-Id: a UUID is expected")) };
    let id = value::uuid(&id).text();
    if c.handler.is_empty() { return Err(format!("{}: не указан обработчик", title(all, at)).into()) }
    let m = i.integration_module(&s.name)?;
    let mut p = MapObj::default();
    for (k, v) in field("X-Message-Parameters").split('&').filter_map(|x| x.split_once('=')) { map_put(&mut p, Value::str(&plain(k)), Value::str(&plain(v))) }
    let date = field("X-Message-Date").parse::<i64>().map_or(Value::Undefined, |ms| Value::Date(local(ms)));
    let due = field("X-Message-Expires").parse::<i64>().ok();
    let msg = bag(MESSAGE, vec![("Идентификатор", Value::str(&id)), ("КодОтправителя", Value::str(&plain(field("X-Message-Sender")))), ("КодПолучателя", Value::str(&plain(field("X-Message-Recipient")))), ("Параметры", Value::obj(Obj::Map(RefCell::new(p)))), ("ДатаОтправки", date), ("ДатаУстаревания", Value::Date(due.map_or(0, local)))]);
    if let Some(b) = as_bag(&msg, MESSAGE) { *b.body.borrow_mut() = Body::Bytes(Rc::new(body.to_vec())) }
    let (again, refused, late) = (Cell::new(false), Cell::new(false), Cell::new(false));
    let key = [text(&id), text(&s.name), text(&c.name)];
    let r = i.atomic(|| {
        // whoever brings the same message at the same moment waits here for the end of this transaction
        if i.db.run(&format!("INSERT INTO \"{IN}\"(\"Ид\", \"Сервис\", \"Канал\", \"Когда\") VALUES(?1, ?2, ?3, ?4) ON CONFLICT(\"Ид\", \"Сервис\", \"Канал\") DO NOTHING"), &[&key[..], &[Sql::Int(clock())]].concat())? == 0 { again.set(true); return Ok(()) }
        // one that has been here in time is a repeat, whatever hour it is now
        if due.is_some_and(|t| t <= clock()) { late.set(true); return Err("устарело".into()) }
        let mut a = vec![msg, Value::Bool(false)];
        a.truncate(m.method(&c.handler).map_or(2, |f| f.params.len()));
        i.call_module(m, &c.handler, &mut a, None)?;
        if a.get(1).map_or(Ok(false), truth)? { refused.set(true); return Err("отказ".into()) }
        // a handler that has ended the transaction itself would leave its work without the id
        if !i.db.in_tx() || i.db.rows(&format!("SELECT 1 FROM \"{IN}\" WHERE \"Ид\" = ?1 AND \"Сервис\" = ?2 AND \"Канал\" = ?3"), &key)?.is_empty() { return Err("Обработчик сообщения завершил транзакцию, в которой его вызвали".into()) }
        Ok(())
    });
    if late.get() { return Ok((410, "The message is out of date")) }
    if refused.get() { return Ok((409, "The message is refused")) }
    r?;
    Ok((200, if again.get() { "repeat" } else { "ok" }))
}
fn local(ms: i64) -> i64 { value::days(1970, 1, 1) * 86_400 + ms.div_euclid(1000) + value::now() - crate::zones::now_universal() }

/// The same moment by the clock of the world.
fn universal(date: i64) -> R<i64> { Ok((crate::zones::universal(&jiff::tz::TimeZone::system(), date)? - value::days(1970, 1, 1) * 86_400) * 1000) }

// ---- the language

const MESSAGE: &str = "СообщениеСервисаИнтеграции";
const SETTINGS: &str = "НастройкиСервисаИнтеграции";
/// `СервисыИнтеграции.Обмен`
struct Manager(Rc<Service>);
/// `СервисыИнтеграции.Обмен.Заказы`
struct Line(Rc<Service>, usize);
pub(crate) fn new(_: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> {
    let none = || Value::str("");
    Ok((low == "настройкисервисаинтеграции").then(|| bag(SETTINGS, vec![("АдресВнешнегоСервисаИнтеграции", none()), ("ИмяПользователяВнешнегоСервисаИнтеграции", none()), ("ПарольПользователяВнешнегоСервисаИнтеграции", none()), ("ИмяПользователя", none())])))
}
impl Extra for Manager {
    fn kind(&self) -> &'static str { "СервисИнтеграцииМенеджер" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(self.0.channels.iter().position(|c| c.name.to_lowercase() == low).map(|k| made(Line(self.0.clone(), k)))) }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok((n < self.0.channels.len()).then(|| made(Line(self.0.clone(), n)))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let name = &self.0.name;
        let change = |f: &dyn Fn(&mut Set) -> Res<()>| -> Res<Option<Value>> { i.admin()?; i.change_set(name, f)?; Ok(Some(Value::Undefined)) };
        Ok(Some(match low {
            "создатьсообщение" | "createmessage" => bag(MESSAGE, vec![("Идентификатор", Value::str(&value::uuid(&crate::db::new_id()).text())), ("КодОтправителя", Value::str("")), ("КодПолучателя", Value::str("")), ("Параметры", crate::http_client::new_map()), ("ДатаУстаревания", Value::Date(0))]),
            "получитьактивность" | "getactive" => Value::Bool(set_of(&sets(&i.db)?, name).active()),
            "установитьактивность" | "setactive" => { let y = truth(need(a, 0)?)?; return change(&|s| { s.on = Some(y); Ok(()) }) }
            "получитьнастройки" | "getsettings" => {
                i.admin()?;
                let s = set_of(&sets(&i.db)?, name);
                // the password stays in the base: an empty one that comes back changes nothing
                bag(SETTINGS, vec![("АдресВнешнегоСервисаИнтеграции", Value::str(&s.url)), ("ИмяПользователяВнешнегоСервисаИнтеграции", Value::str(&s.user)), ("ПарольПользователяВнешнегоСервисаИнтеграции", Value::str("")), ("ИмяПользователя", Value::str(&s.inner))])
            }
            "установитьнастройки" | "setsettings" => {
                let b = as_bag(need(a, 0)?, SETTINGS).ok_or("Нужны НастройкиСервисаИнтеграции")?;
                let t = |n: &str| i.text(&b.at(n)).map(|t| t.trim().to_string());
                let (url, user, inner) = (t("АдресВнешнегоСервисаИнтеграции")?, t("ИмяПользователяВнешнегоСервисаИнтеграции")?, t("ИмяПользователя")?);
                let secret = i.text(&b.at("ПарольПользователяВнешнегоСервисаИнтеграции"))?;
                return change(&|s| { s.point(&url, &user, &secret)?; s.inner = inner.clone(); Ok(()) })
            }
            _ => { let m = i.integration_module(name)?; if !m.method(low).is_some_and(|f| f.export) { return Ok(None) } return i.call_module(m, low, &mut a.to_vec(), None).map(Some) }
        }))
    }
}
impl Set {
    /// An empty secret leaves the old one, but only for the same server and the same name.
    fn point(&mut self, url: &str, user: &str, secret: &str) -> R<()> {
        // people write names of services as they are
        let url = &*url.chars().map(|c| if c.is_ascii() { c.to_string() } else { percent(&c.to_string(), "") }).collect::<String>();
        let server = |u: &str| crate::http_client::address(u).map(|a| (a.0, a.1, a.2));
        if !url.is_empty() { server(url).map_err(|x| if x.contains("http") && !url.contains("://") { x } else { "Неверный адрес: нужен https://узел/путь без имени и пароля; http:// можно только к этому компьютеру".into() })?; }
        if user.contains(':') || user.contains(char::is_control) || secret.contains(char::is_control) || user.is_empty() && !secret.is_ascii() { return Err("Недопустимый знак в имени или пароле".into()) }
        let same = !self.url.is_empty() && self.user == user && server(&self.url).ok() == server(url).ok();
        if !secret.is_empty() { self.secret = secret.into() } else if !same { self.secret.clear() }
        (self.url, self.user) = (url.into(), user.into());
        Ok(())
    }
}
impl Extra for Line {
    fn kind(&self) -> &'static str { "КаналСервисаИнтеграцииМенеджер" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "отправитьсообщение" | "sendmessage") { return Ok(None) }
        let (s, c) = (&self.0.name, &self.0.channels[self.1]);
        if !c.sends { return Err(format!("Канал «{s}.{}» только получает сообщения", c.name).into()) }
        let v = need(a, 0)?;
        let b = as_bag(v, MESSAGE).ok_or("ОтправитьСообщение: нужно СообщениеСервисаИнтеграции")?;
        let code = |n: &str| -> Res<String> { Ok(percent(&i.text(&b.at(n))?, "-_.~")) };
        let mut p = vec![];
        for k in 0.. { let Some(x) = i.nth(&b.at("Параметры"), k)? else { break }; p.push(format!("{}={}", percent(&i.text(&i.get(&x, "ключ")?)?, "-_.~"), percent(&i.xml_text(&i.get(&x, "значение")?)?, "-_.~"))) }
        let (id, from, to, p) = (b.at("Идентификатор").text(), code("КодОтправителя")?, code("КодПолучателя")?, p.join("&"));
        if from.len() + to.len() + p.len() > HEAD { return Err(format!("ОтправитьСообщение: параметры сообщения длиннее {} КБ, такие данные кладут в тело", HEAD >> 10).into()) }
        let due = match b.at("ДатаУстаревания") { Value::Date(0) | Value::Undefined => Sql::Null, Value::Date(d) => Sql::Int(universal(d)?), _ => return Err("ОтправитьСообщение: ДатаУстаревания должна быть датой".into()) };
        let key = [text(&id), text(s), text(&c.name)];
        if !i.db.rows(&format!("SELECT 1 FROM \"{OUT}\" WHERE \"Ид\" = ?1 AND \"Сервис\" = ?2 AND \"Канал\" = ?3"), &key)?.is_empty() { return Err("Это сообщение в канал уже отправлено: создайте новое".into()) }
        let body = whole(&b.body.borrow())?.to_vec();
        i.db.run(&format!("INSERT INTO \"{OUT}\"(\"Ид\", \"Сервис\", \"Канал\", \"Отправитель\", \"Получатель\", \"Параметры\", \"Тело\", \"Создано\", \"Состояние\", \"Попыток\", \"Следующая\", \"Ошибка\", \"Срок\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0, 0, '', ?9)"),
            &[&key[..], &[Sql::Text(from), Sql::Text(to), Sql::Text(p), Sql::Blob(body), Sql::Int(clock()), due]].concat())?;
        Ok(Some(Value::Undefined))
    }
}
impl Interp {
    pub(crate) fn integrations(&self) -> Vec<Value> { read(&self.cfg).unwrap_or_default().into_iter().map(|s| made(Manager(Rc::new(s)))).collect() }
    pub(crate) fn integration(&self, low: &str) -> Option<Value> { read(&self.cfg).ok()?.into_iter().find(|s| s.name.to_lowercase() == low).map(|s| made(Manager(Rc::new(s)))) }
    /// `СервисыИнтеграции.ВыполнитьОбработку()`: what is due goes now, for half a minute at most. Inside a transaction nothing is sent: its messages are not there yet.
    pub(crate) fn integrations_call(&self, low: &str) -> Res<Option<Value>> {
        if !matches!(low, "выполнитьобработку" | "executeprocessing") { return Ok(None) }
        if !self.db.alone() { let till = Instant::now() + Duration::from_secs(30); self.pass_messages(&Rules::default(), &move || Instant::now() < till)?; }
        Ok(Some(Value::Undefined))
    }
    fn integration_module(&self, name: &str) -> Res<Rc<crate::parser::Module>> {
        let title = format!("СервисИнтеграции.{name}.Модуль");
        if let Some(m) = self.modes.storages.borrow().get(&*title) { return Ok(m.clone()) }
        let m = Rc::new(crate::outline::module(&title, &self.cfg.root.join(format!("IntegrationServices/{name}/Ext/Module.bsl")), &Default::default()).map_err(|x| format!("{title}: {x}"))?);
        self.modes.storages.borrow_mut().insert(title.into(), m.clone());
        Ok(m)
    }
    fn change_set(&self, name: &str, f: &dyn Fn(&mut Set) -> Res<()>) -> Res<()> {
        if self.safe() { return Err(crate::allow::UNSAFE.into()) }
        self.db.atomic(|| -> Res<()> {
            self.db.lock(NOTE)?;
            let mut all = sets(&self.db)?;
            let mut s = set_of(&all, name);
            f(&mut s)?;
            all.retain(|x| !alike(&x.name, name));
            all.push(s);
            Ok(put_sets(&self.db, &all)?)
        })?;
        self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), format!("Сервис интеграции {name}"));
        Ok(())
    }
    /// One pass of the sender in a thread and with a connection of its own: neither the transaction nor the limits of the module that asks for it are his.
    fn pass_messages(&self, rules: &Rules, go: &(dyn Fn() -> bool + Sync)) -> R<Done> {
        let base = self.jobs.file().ok_or("Очередь сообщений: нужна база в файле или PostgreSQL")?;
        let all = read(&self.cfg)?;
        if all.is_empty() { return Ok(Done::default()) }
        std::thread::scope(|s| s.spawn(|| pass(&open(base)?, base, &all, rules, go)).join().map_err(|_| "Внутренняя ошибка отправителя сообщений".to_string())?)
    }
    /// Sends all that is due now.
    pub fn send_messages(&self, rules: &Rules) -> R<Done> { self.pass_messages(rules, &|| !crate::host::asked()) }
    /// `registr queue`. `secret`: of `set`, asked for only then; it is never shown.
    pub fn queue_by_words(&self, verb: &str, words: &[&str], secret: &dyn Fn() -> R<String>) -> R<String> {
        self.admin().map_err(|x| x.to_string())?;
        let all = read(&self.cfg)?;
        if all.is_empty() { return Err("В конфигурации нет сервисов интеграции".into()) }
        // the name as the configuration writes it
        let known = |n: &str, whole: bool| -> R<String> {
            let (s, c) = n.split_once('.').map_or((n, None), |x| (x.0, Some(x.1)));
            let s = all.iter().find(|x| alike(&x.name, s)).ok_or_else(|| format!("Сервиса интеграции «{s}» нет"))?;
            match c { None => Ok(s.name.clone()), Some(_) if whole => Err("Включают и выключают сервис целиком".into()), Some(c) => s.channels.iter().find(|x| x.sends && alike(&x.name, c)).map(|c| format!("{}.{}", s.name, c.name)).ok_or_else(|| format!("Канала отправки «{c}» в сервисе «{}» нет", s.name)) }
        };
        let change = |name: &str, f: &dyn Fn(&mut Set) -> Res<()>| self.change_set(name, f).map_err(|x| x.to_string());
        match (verb, words) {
            ("status", []) => self.queue_status(&all),
            ("once", []) => { let d = self.send_messages(&Rules::default())?; if d.busy { return Ok("Сообщения уже отправляет другая программа".into()) } Ok([vec![format!("Отправлено: {}", d.sent)], late_text(&d).into_iter().collect(), d.faults].concat().join("\n")) }
            ("set", [name, url]) | ("set", [name, url, _]) => { let (name, user, secret) = (known(name, false)?, words.get(2).unwrap_or(&""), secret()?); change(&name, &|s| Ok(s.point(url, user, &secret)?))?; Ok(format!("{name}: {}", set_of(&sets(&self.db)?, &name).shown())) }
            ("on" | "off", [name]) => { let name = known(name, true)?; change(&name, &|s| { s.on = Some(verb == "on"); Ok(()) })?; Ok(format!("{name}: {}", if verb == "on" { "включен" } else { "выключен" })) }
            // the pauses of those that wait are over, too
            ("retry", [] | [_]) => {
                let (mut w, mut p) = (String::new(), vec![]);
                if let [id] = words { w = " AND \"Ид\" = ?1".into(); p.push(text(&id.to_lowercase())) }
                let n = self.db.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = 0, \"Попыток\" = 0, \"Следующая\" = 0 WHERE \"Состояние\" < 2{w}"), &p)?;
                if n == 0 && !words.is_empty() { return Err("Такого неотправленного сообщения нет".into()) }
                Ok(format!("Будет отправлено снова: {n}"))
            }
            ("drop", [id]) => {
                if self.db.run(&format!("UPDATE \"{OUT}\" SET \"Состояние\" = {DROPPED}, \"Конец\" = ?2, \"Тело\" = NULL WHERE \"Состояние\" = {FAILED} AND \"Ид\" = ?1"), &[text(&id.to_lowercase()), Sql::Int(clock())])? == 0 { return Err("Такого остановившегося сообщения нет".into()) }
                self.journal_note("СервисИнтеграции.Отправка", String::new(), format!("Сообщение {id} снято с отправки"));
                Ok("Сообщение снято с отправки, канал пойдет дальше".into())
            }
            _ => Err("registr queue run|once|status|retry [ид]|drop <ид>|set <сервис[.канал]> <адрес> [пользователь]|on <сервис>|off <сервис>: слова после конфигурации и базы".into()),
        }
    }
    fn queue_status(&self, all: &[Service]) -> R<String> {
        let sets = sets(&self.db)?;
        let mut out = vec![];
        let when = |ms: i64| value::date_text(local(ms), "dd.MM.yyyy HH:mm:ss");
        for r in self.db.rows(&format!("SELECT \"Сервис\", \"Канал\", COUNT(*) FROM \"{OUT}\" WHERE \"Состояние\" < 2 GROUP BY \"Сервис\", \"Канал\""), &[])? {
            if !all.iter().any(|s| s.name == txt(&r[0]) && s.channels.iter().any(|c| c.sends && c.name == txt(&r[1]))) { out.push(format!("{}.{}\tканала в конфигурации больше нет, ждет {}", txt(&r[0]), txt(&r[1]), int(&r[2]))) }
        }
        for s in all { for c in &s.channels {
            let off = set_of(&sets, &s.name).on == Some(false);
            if !c.sends { out.push(format!("{}.{}\tполучение{}", s.name, c.name, if off { ", выключен" } else { "" })); continue }
            let key = [text(&s.name), text(&c.name)];
            let n = self.db.rows(&format!("SELECT COALESCE(SUM(CASE WHEN \"Состояние\" = 0 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN \"Состояние\" = 1 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN \"Состояние\" = 2 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN \"Состояние\" = {LATE} THEN 1 ELSE 0 END), 0) FROM \"{OUT}\" WHERE \"Сервис\" = ?1 AND \"Канал\" = ?2"), &key)?.pop().unwrap_or_default();
            let n: Vec<i64> = n.iter().map(int).collect();
            out.push(format!("{}.{}\t{}\tждет {}, не отправлено {}, отправлено {}{}", s.name, c.name, if off { "выключен".into() } else { way(&sets, s, c).map_or("адрес не задан".into(), |w| w.shown()) }, n[0], n[1], n[2], if n[3] > 0 { format!(", устарело {}", n[3]) } else { String::new() }));
            // the one that all the others wait for
            if let Some(r) = self.db.rows(&format!("SELECT \"Ид\", \"Создано\", \"Состояние\", \"Попыток\", \"Следующая\", \"Ошибка\" FROM \"{OUT}\" WHERE \"Состояние\" < 2 AND \"Сервис\" = ?1 AND \"Канал\" = ?2 ORDER BY \"Номер\" LIMIT 1"), &key)?.pop().filter(|r| int(&r[3]) > 0) {
                out.push(format!("  {} от {}, попыток {}: {}; {}", txt(&r[0]), when(int(&r[1])), int(&r[3]), txt(&r[5]), if int(&r[2]) == FAILED { "остановлено: registr queue retry или drop".into() } else { format!("следующая {}", when(int(&r[4]))) }));
            }
        } }
        Ok(out.join("\n"))
    }
    /// `registr queue run`: sends until somebody asks to stop.
    pub fn run_queue(&self, say: &dyn Fn(String)) -> R<()> {
        self.admin().map_err(|x| x.to_string())?;
        let base = self.jobs.file().ok_or("Очередь сообщений: нужна база в файле или PostgreSQL")?;
        let all = read(&self.cfg)?;
        if all.is_empty() { return Err("В конфигурации нет сервисов интеграции".into()) }
        let (mut c, rules) = (open(base)?, Rules::default());
        forget_old(&c)?;
        loop {
            match pass(&c, base, &all, &rules, &|| !crate::host::asked()) {
                Ok(d) => { if d.sent > 0 { say(format!("Отправлено: {}", d.sent)) } if let Some(t) = late_text(&d) { say(t) } for x in d.faults { say(x) } }
                Err(x) => { say(x); if let Ok(n) = open(base) { c = n } }
            }
            if !crate::host::rest(Duration::from_secs(1)) { return Ok(()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pauses_grow_to_the_longest() {
        let r = Rules { tries: 5, first: Duration::from_secs(5), most: Duration::from_secs(60) };
        assert_eq!([1, 2, 3, 4, 5, 50, 5000].map(|n| r.pause(n)), [5000, 10_000, 20_000, 40_000, 60_000, 60_000, 60_000]);
    }
    #[test]
    fn a_secret_goes_to_no_other_server() {
        let mut s = Set::default();
        s.point("https://a.example.ru/queue/Об", "", "").unwrap();
        assert_eq!(s.url, "https://a.example.ru/queue/%D0%9E%D0%B1");
        s.point("https://a.example.ru/queue/x", "u", "тайна").unwrap();
        s.point("https://a.example.ru/queue/y", "u", "").unwrap();
        assert_eq!((&*s.secret, s.shown()), ("тайна", "a.example.ru:443, вход по паролю".to_string()));
        s.point("https://b.example.ru/queue/y", "u", "").unwrap();
        assert_eq!(s.secret, "");
        assert!(!s.point("https://u:секрет@b.example.ru/", "", "").unwrap_err().contains("секрет"));
        assert!(s.point("http://b.example.ru/", "", "").is_err());
    }
    #[test]
    fn addresses_of_channels() {
        let c = |n: &str, sends| Channel { name: n.into(), outer: format!("ext.{n}"), sends, handler: String::new() };
        let all = [Service { name: "Обмен".into(), channels: vec![c("Туда", true), c("Сюда", false)] }];
        assert_eq!(aim(&all, "/queue/%D0%9E%D0%B1%D0%BC%D0%B5%D0%BD/ext.%D1%81%D1%8E%D0%B4%D0%B0"), Some(Some((0, 1))));
        assert_eq!(aim(&all, "/base/queue/обмен/Сюда?x=1"), Some(Some((0, 1))));
        assert_eq!((aim(&all, "/queue/обмен/Туда"), aim(&all, "/queue/"), aim(&all, "/hs/обмен/Сюда")), (Some(None), Some(None), None));
    }
}
