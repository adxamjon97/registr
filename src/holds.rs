//! `Заблокировать` of an object and `ЗаблокироватьДанныеДляРедактирования`: one works with it, others are told who.
//! A hold is a row in the base; it counts while the session that made it is alive, so nothing stays held after a program was cut off.
use crate::db::{self, Sql};
use crate::interp::{Interp, Res};
use crate::sessions::{self, Seat};
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// The table; `Seat::take` makes it.
pub(crate) const TABLE: &str = "_Захваты";
type Id = (usize, [u8; 16]);
/// What this session holds, and for whom: a form, an object, or the session itself.
#[derive(Default)]
pub struct Holds { list: RefCell<HashMap<Id, String>>, freed: RefCell<Vec<(Id, String)>>, count: Cell<u64>, there: Cell<bool> }
/// An object that holds itself. It lets go when nobody has it any more; the row goes a little later, with the next step of the program.
pub struct Held { what: Id, by: String, all: Rc<Holds> }
impl Drop for Held { fn drop(&mut self) { self.all.freed.borrow_mut().push((self.what, std::mem::take(&mut self.by))) } }

impl Interp {
    fn key(&self, x: Id) -> Sql { Sql::Blob(db::ref_blob(&self.cfg, x.0, &x.1)) }
    /// Whoever else holds it now.
    fn holder(&self, x: Id) -> Res<Option<String>> {
        if !self.holds.there.get() { if !sessions::exists(&self.db, TABLE)? { return Ok(None) } self.holds.there.set(true) }
        let me = self.seat.borrow().as_ref().map_or(vec![], |s| s.id().to_vec());
        let r = self.db.rows(&format!("SELECT S.\"Пользователь\", S.\"Компьютер\", S.\"Жив\" FROM \"{TABLE}\" AS H JOIN \"{0}\" AS S ON S.\"Ид\" = H.\"Сеанс\" WHERE H.\"Ключ\" = ?1 AND H.\"Сеанс\" <> ?2", sessions::TABLE), &[self.key(x), Sql::Blob(me)])?;
        let Some(r) = r.first() else { return Ok(None) };
        if !matches!(r[2], Sql::Int(n) if n >= sessions::alive_since(&self.db)?) { return Ok(None) }
        let text = |v: &Sql| if let Sql::Text(s) = v { s.clone() } else { String::new() };
        let (who, at) = (text(&r[0]), text(&r[1]));
        Ok(Some(if who.is_empty() { t!("компьютер {at}", at) } else { t!("{who}, компьютер {at}", who, at) }))
    }
    /// Before a change: an object that somebody else holds is not written.
    pub(crate) fn not_held(&self, x: Id) -> Res<()> {
        match self.holder(x)? { Some(who) => Err(t!("{name}: объект заблокирован, с ним работает {who}", name = self.text(&Value::Ref(x.0, x.1))?, who).into()), None => Ok(()) }
    }
    fn hold(&self, x: Id, by: &str) -> Res<()> {
        self.let_go()?;
        match self.holds.list.borrow().get(&x) {
            Some(b) if b == by => return Ok(()),
            Some(_) => return Err(t!("{name}: объект уже заблокирован в этом сеансе", name = self.text(&Value::Ref(x.0, x.1))?).into()),
            None => {}
        }
        // a job or a command has no seat until it needs one. Inside a transaction it cannot take it, and does not have to: the transaction keeps others away
        if self.seat.borrow().is_none() && !self.db.alone() { if let Some(b) = self.jobs.file().map(str::to_string) { self.sit(&b, || {})? } }
        self.not_held(x)?;
        if let Some(me) = self.seat.borrow().as_ref().map(Seat::id) {
            let (key, me) = (self.key(x), Sql::Blob(me.to_vec()));
            // left by one that was cut off, or by a transaction of ours that was rolled back
            self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ключ\" = ?1 AND (\"Сеанс\" = ?2 OR \"Сеанс\" NOT IN (SELECT \"Ид\" FROM \"{}\" WHERE \"Жив\" >= ?3))", sessions::TABLE), &[key.clone(), me.clone(), Sql::Int(sessions::alive_since(&self.db)?)])?;
            if self.db.run(&format!("INSERT INTO \"{TABLE}\"(\"Ключ\", \"Сеанс\") VALUES(?1, ?2) ON CONFLICT(\"Ключ\") DO NOTHING"), &[key, me])? == 0 {
                self.not_held(x)?;
                return Err(t!("Объект только что заблокировали").into())
            }
        }
        self.holds.list.borrow_mut().insert(x, by.into());
        Ok(())
    }
    fn free(&self, x: Id, by: &str) -> Res<()> {
        if self.holds.list.borrow().get(&x).is_none_or(|b| b != by) { return Ok(()) }
        self.holds.list.borrow_mut().remove(&x);
        if let Some(me) = self.seat.borrow().as_ref().map(Seat::id) { self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Ключ\" = ?1 AND \"Сеанс\" = ?2"), &[self.key(x), Sql::Blob(me.to_vec())])?; }
        Ok(())
    }
    /// Lets go of what objects that are no more have held.
    pub(crate) fn let_go(&self) -> Res<()> {
        if self.holds.freed.borrow().is_empty() { return Ok(()) }
        let v = self.holds.freed.take();
        v.iter().try_for_each(|(x, by)| self.free(*x, by))
    }
    /// A form that is closed holds nothing.
    pub(crate) fn free_all(&self, by: &str) -> Res<()> {
        let v: Vec<Id> = self.holds.list.borrow().iter().filter(|x| x.1 == by).map(|x| *x.0).collect();
        v.into_iter().try_for_each(|x| self.free(x, by))
    }
    /// `Объект.Заблокировать()`.
    pub(crate) fn hold_object(&self, d: &crate::objects::Data) -> Res<()> {
        if d.is_new.get() || d.held.borrow().is_some() { return Ok(()) }
        let (what, n) = ((d.meta, d.id.get()), self.holds.count.get() + 1);
        self.holds.count.set(n);
        let by = format!("\0{n}");
        self.hold(what, &by)?;
        *d.held.borrow_mut() = Some(Held { what, by, all: self.holds.clone() });
        Ok(())
    }
    pub(crate) fn free_object(&self, d: &crate::objects::Data) -> Res<()> { d.held.borrow_mut().take(); self.let_go() }
    /// The object of a form as if its person had begun to change it, or lets it go; a new object nobody else sees.
    pub(crate) fn hold_form(&self, o: &std::rc::Rc<crate::objects::Obj>, on: bool) -> Res<()> {
        let Ok(Value::Ref(m, id)) = self.main_value(o).and_then(|v| self.get(&v, "ссылка")) else { return Ok(()) };
        if id == [0; 16] { return Ok(()) }
        let by = &crate::form::form(o).id;
        if !on { return self.free((m, id), by) }
        self.let_go()?;
        self.hold((m, id), by)
    }
    pub(crate) fn holds_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted") && !matches!(v, Value::Undefined));
        let by = |i: usize| arg(i).map_or(Ok(String::new()), |v| self.text(v).map(|s| s.to_string()));
        Some(match low {
            "заблокироватьданныедляредактирования" | "lockdataforedit" => (|| {
                let Some(Value::Ref(m, id)) = arg(0) else { return Err("ЗаблокироватьДанныеДляРедактирования: пока поддерживаются только ссылки".into()) };
                if *id == [0; 16] { return Ok(Value::Undefined) }
                let by = by(2)?;
                self.let_go()?;
                let had = self.holds.list.borrow().contains_key(&(*m, *id));
                self.hold((*m, *id), &by)?;
                // checked after the hold: from now on nobody changes it
                if let Some(v) = arg(1) {
                    let v = self.text(v)?;
                    if !v.is_empty() && self.version(*m, id)?.is_none_or(|n| format!("{n:016x}") != *v) {
                        if !had { self.free((*m, *id), &by)? }
                        return Err(t!("Данные были изменены или удалены другим пользователем").into())
                    }
                }
                Ok(Value::Undefined)
            })(),
            "разблокироватьданныедляредактирования" | "unlockdataforedit" => (|| {
                let by = by(1)?;
                match arg(0) { None => self.free_all(&by)?, Some(Value::Ref(m, id)) => self.free((*m, *id), &by)?, _ => return Err("РазблокироватьДанныеДляРедактирования: пока поддерживаются только ссылки".into()) }
                Ok(Value::Undefined)
            })(),
            _ => return None,
        })
    }
}
