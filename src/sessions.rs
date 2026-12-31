//! Who works in a base now. A window takes a seat: a row in the base that a thread of its own keeps alive. A seat that is silent for long is empty: the program was cut off.
use crate::db::{Db, R, Sql, new_id};
use crate::interp::{Interp, Res};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

pub(crate) const TABLE: &str = "_Сеансы";
/// When each user was here last; it stays when he has gone.
const SEEN: &str = "_Входы";
/// Seconds: how often a seat says that it is alive, and after how many of silence it is empty.
const BEAT: i64 = 20;
const SILENT: i64 = 90;
const LOOK: Duration = Duration::from_secs(3);

/// A seat as others see it. Times are those of this computer, as `value::now`.
#[derive(Clone, Debug, PartialEq)]
pub struct Session { pub id: [u8; 16], pub number: i64, pub user: String, pub computer: String, pub start: i64, /** When the person did something last. */ pub active: i64, pub mine: bool }
/// The row goes away with it.
pub struct Seat { id: [u8; 16], number: i64, acted: Arc<AtomicI64>, ended: Arc<AtomicBool>, stop: Option<Sender<()>>, thread: Option<std::thread::JoinHandle<()>> }

/// Seconds by the clock of the server: computers of one base may have different ones.
pub(crate) fn clock(c: &Db) -> R<i64> {
    if c.is_pg() { if let Some(Sql::Int(n)) = c.rows("SELECT extract(epoch FROM clock_timestamp())::bigint", &[])?.first().and_then(|r| r.first()) { return Ok(*n) } }
    Ok(here())
}
/// A seat that has not said anything since is empty.
pub(crate) fn alive_since(c: &Db) -> R<i64> { Ok(clock(c)? - SILENT) }
pub(crate) fn here() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// The name of this computer.
pub fn computer() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(asked).clone()
}
fn asked() -> String {
    std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok()).or_else(|| std::env::var("HOSTNAME").ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "?".into())
}
pub(crate) fn exists(c: &Db, t: &str) -> R<bool> {
    let q = if c.is_pg() { "SELECT 1 FROM pg_class WHERE oid = to_regclass(?1)" } else { "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1" };
    Ok(!c.rows(q, &[Sql::Text(if c.is_pg() { format!("\"{t}\"") } else { t.into() })])?.is_empty())
}
fn seen(c: &Db, user: [u8; 16], now: i64) -> R<()> { c.run(&format!("INSERT INTO \"{SEEN}\"(\"Ид\", \"Был\") VALUES(?1, ?2) ON CONFLICT(\"Ид\") DO UPDATE SET \"Был\" = excluded.\"Был\""), &[Sql::Blob(user.to_vec()), Sql::Int(now)]).map(|_| ()) }

impl Seat {
    /// `None`: a base in memory has nobody else. `wake`: called when an administrator ends the session.
    pub fn take(base: &str, user: Option<([u8; 16], String)>, wake: impl Fn() + Send + 'static) -> R<Option<Seat>> {
        if base == ":memory:" { return Ok(None) }
        let c = Db::open(&crate::keep::place(base))?;
        let id = new_id();
        let me = Sql::Blob(id.to_vec());
        let (who, name) = user.map_or((None, String::new()), |u| (Some(u.0), u.1));
        let number = c.atomic(|| -> R<i64> {
            c.lock(TABLE)?;
            let (blob, int) = if c.is_pg() { ("bytea", "bigint") } else { ("BLOB", "INTEGER") };
            if !exists(&c, SEEN)? { c.batch(&format!("CREATE TABLE \"{SEEN}\"(\"Ид\" {blob} PRIMARY KEY, \"Был\" {int})"))?; }
            if !exists(&c, TABLE)? {
                c.batch(&format!("CREATE TABLE \"{TABLE}\"(\"Ид\" {blob} PRIMARY KEY, \"Номер\" {int}, \"Пользователь\" text, \"Компьютер\" text, \"Начало\" {int}, \"Жив\" {int}, \"Действие\" {int}, \"Конец\" {int})"))?;
            }
            let now = clock(&c)?;
            c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Жив\" < ?1"), &[Sql::Int(now - SILENT)])?;
            let held = crate::holds::TABLE;
            if exists(&c, held)? { c.run(&format!("DELETE FROM \"{held}\" WHERE \"Сеанс\" NOT IN (SELECT \"Ид\" FROM \"{TABLE}\")"), &[])?; }
            else { c.batch(&format!("CREATE TABLE \"{held}\"(\"Ключ\" {blob} PRIMARY KEY, \"Сеанс\" {blob})"))?; }
            let taken: Vec<i64> = c.rows(&format!("SELECT \"Номер\" FROM \"{TABLE}\""), &[])?.iter().filter_map(|r| if let Sql::Int(n) = r[0] { Some(n) } else { None }).collect();
            let n = (1..).find(|n| !taken.contains(n)).unwrap_or(1);
            c.run(&format!("INSERT INTO \"{TABLE}\"(\"Ид\", \"Номер\", \"Пользователь\", \"Компьютер\", \"Начало\", \"Жив\", \"Действие\", \"Конец\") VALUES(?1, ?2, ?3, ?4, ?5, ?5, ?5, 0)"), &[me.clone(), Sql::Int(n), Sql::Text(name), Sql::Text(computer()), Sql::Int(now)])?;
            if let Some(u) = who { seen(&c, u, now)? }
            Ok(n)
        })?;
        let (acted, ended) = (Arc::new(AtomicI64::new(0)), Arc::new(AtomicBool::new(false)));
        let (stop, rest) = channel::<()>();
        let (a, e) = (acted.clone(), ended.clone());
        let thread = std::thread::spawn(move || {
            let (mut last, mut said) = (here(), 0);
            loop {
                match rest.recv_timeout(LOOK) { Err(RecvTimeoutError::Timeout) => {} _ => break }
                // a base that is busy or away for a moment is asked again later
                match c.rows(&format!("SELECT \"Конец\" FROM \"{TABLE}\" WHERE \"Ид\" = ?1"), std::slice::from_ref(&me)) { Ok(r) if r.first().is_none_or(|r| matches!(r[0], Sql::Int(1))) => { e.store(true, Relaxed); wake(); break } _ => {} }
                if here() - last < BEAT { continue }
                last = here();
                let did = a.load(Relaxed);
                let Ok(now) = clock(&c) else { continue };
                let _ = if did > said { c.run(&format!("UPDATE \"{TABLE}\" SET \"Жив\" = ?2, \"Действие\" = ?3 WHERE \"Ид\" = ?1"), &[me.clone(), Sql::Int(now), Sql::Int(now - (here() - did).max(0))]) } else { c.run(&format!("UPDATE \"{TABLE}\" SET \"Жив\" = ?2 WHERE \"Ид\" = ?1"), &[me.clone(), Sql::Int(now)]) };
                said = did;
            }
            if let (Some(u), Ok(now)) = (who, clock(&c)) { let _ = seen(&c, u, now); }
            let _ = c.run(&format!("DELETE FROM \"{}\" WHERE \"Сеанс\" = ?1", crate::holds::TABLE), std::slice::from_ref(&me));
            let _ = c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ид\" = ?1"), &[me]);
        });
        Ok(Some(Seat { id, number, acted, ended, stop: Some(stop), thread: Some(thread) }))
    }
    pub(crate) fn id(&self) -> [u8; 16] { self.id }
    pub fn number(&self) -> i64 { self.number }
    /// The person has just done something.
    pub fn act(&self) { self.acted.store(here(), Relaxed) }
    /// An administrator has asked this program to go.
    pub fn ended(&self) -> bool { self.ended.load(Relaxed) }
}
impl Drop for Seat { fn drop(&mut self) { self.stop.take(); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

/// Seats of others.
pub(crate) fn others(c: &Db, me: Option<[u8; 16]>) -> R<Vec<[u8; 16]>> {
    if !exists(c, TABLE)? { return Ok(vec![]) }
    Ok(c.rows(&format!("SELECT \"Ид\" FROM \"{TABLE}\" WHERE \"Жив\" >= ?1"), &[Sql::Int(alive_since(c)?)])?.iter().filter_map(|r| if let Sql::Blob(b) = &r[0] { b[..].try_into().ok() } else { None }).filter(|x| Some(*x) != me).collect())
}

impl Interp {
    /// From now on others see who works here.
    pub fn sit(&self, base: &str, wake: impl Fn() + Send + 'static) -> R<()> {
        // the old place is free before a new one is taken
        self.seat.borrow_mut().take();
        let user = self.access.user.borrow().as_ref().map(|u| (u.id, u.name.clone()));
        *self.seat.borrow_mut() = Seat::take(base, user, wake)?;
        self.journal_start();
        Ok(())
    }
    /// When users were here last, by their numbers.
    pub fn last_seen(&self) -> Res<std::collections::HashMap<[u8; 16], i64>> {
        self.admin()?;
        if !exists(&self.db, SEEN)? { return Ok(Default::default()) }
        let shift = crate::value::now() - clock(&self.db)?;
        Ok(self.db.rows(&format!("SELECT \"Ид\", \"Был\" FROM \"{SEEN}\""), &[])?.iter().filter_map(|r| if let (Sql::Blob(b), Sql::Int(t)) = (&r[0], &r[1]) { Some((b[..].try_into().ok()?, t + shift)) } else { None }).collect())
    }
    /// The person has done something. True: an administrator has ended this session.
    pub fn act(&self, did: bool) -> bool { let _ = self.let_go(); self.seat.borrow().as_ref().is_some_and(|s| { if did { s.act() } s.ended() }) }
    pub(crate) fn seat_number(&self) -> i64 { self.jobs.number().or_else(|| self.seat.borrow().as_ref().map(Seat::number)).unwrap_or(1) }
    /// Those who work now, by their numbers.
    pub fn sessions(&self) -> Res<Vec<Session>> {
        self.admin()?;
        if !exists(&self.db, TABLE)? { return Ok(vec![]) }
        let now = clock(&self.db)?;
        // as this computer shows time
        let shift = crate::value::now() - now;
        let me = self.seat.borrow().as_ref().map(|s| s.id);
        let mut v: Vec<Session> = self.db.rows(&format!("SELECT \"Ид\", \"Номер\", \"Пользователь\", \"Компьютер\", \"Начало\", \"Действие\" FROM \"{TABLE}\" WHERE \"Жив\" >= ?1"), &[Sql::Int(now - SILENT)])?.iter().filter_map(|r| {
            let (Sql::Blob(id), Sql::Int(number), Sql::Text(user), Sql::Text(computer), Sql::Int(start), Sql::Int(active)) = (&r[0], &r[1], &r[2], &r[3], &r[4], &r[5]) else { return None };
            let id = id[..].try_into().ok()?;
            Some(Session { id, number: *number, user: user.clone(), computer: computer.clone(), start: start + shift, active: if me == Some(id) { now } else { *active } + shift, mine: me == Some(id) })
        }).collect();
        v.sort_by_key(|s| s.number);
        Ok(v)
    }
    /// The program of that session closes in a few seconds. Its own session nobody ends this way.
    pub fn end_session(&self, id: [u8; 16]) -> Res<()> {
        self.admin()?;
        if self.seat.borrow().as_ref().is_some_and(|s| s.id == id) { return Err("Это ваш сеанс".into()) }
        let n = if exists(&self.db, TABLE)? { self.db.run(&format!("UPDATE \"{TABLE}\" SET \"Конец\" = 1 WHERE \"Ид\" = ?1"), &[Sql::Blob(id.to_vec())])? } else { 0 };
        if n == 0 { Err("Этот сеанс уже завершён".into()) } else { Ok(()) }
    }
}
