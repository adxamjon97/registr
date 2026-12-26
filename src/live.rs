//! Operative posting: a document of today is posted as something that happens now. It gets the next moment of the base, one that no other document has,
//! so documents stand in the order they were posted in; a document of a day that has not come cannot be posted so.
use crate::db::{Db, Sql, R};
use crate::interp::{Interp, Res};
use crate::meta::MetaObj;
use crate::objects::Data;
use crate::value::Value;
use crate::zones;

const TABLE: &str = "_Отметка";
const MODE: &str = "РежимПроведенияДокумента";
/// The mode is told by the date of the document, as when a person presses «Провести». A module has no such value.
const BY_DATE: &str = "Авто";
pub fn by_date() -> Value { Value::Sys(MODE.into(), BY_DATE.into()) }
fn mode(live: bool) -> Value { Value::Sys(MODE.into(), if live { "Оперативный" } else { "Неоперативный" }.into()) }
/// Clocks that ran ahead for longer than this are not followed.
const AHEAD: i64 = 3600;

/// Where the last moment is kept. In PostgreSQL a sequence: nobody waits for the end of a transaction that has taken one.
pub(crate) fn state(c: &Db) -> String { if c.is_pg() { format!("CREATE SEQUENCE IF NOT EXISTS \"{TABLE}\";") } else { format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"Ид\" INTEGER PRIMARY KEY, \"Когда\" INTEGER);") } }
/// The moment `now`, or the next second after the last one that was given.
fn next(c: &Db, now: i64) -> R<i64> {
    let rows = if c.is_pg() {
        c.rows(&format!("SELECT live_take('\"{TABLE}\"', ?1, {AHEAD})"), &[Sql::Int(now)])
    } else { c.rows(&format!("INSERT INTO \"{TABLE}\"(\"Ид\", \"Когда\") VALUES(1, ?1) ON CONFLICT(\"Ид\") DO UPDATE SET \"Когда\" = CASE WHEN \"Когда\" > ?1 + {AHEAD} THEN ?1 ELSE MAX(?1, \"Когда\" + 1) END RETURNING \"Когда\""), &[Sql::Int(now)]) }?;
    if let Some([Sql::Int(n)]) = rows.first().map(|r| &r[..]) { Ok(*n) } else { Err("Оперативная отметка времени не получена".into()) }
}
impl Interp {
    /// `ПолучитьОперативнуюОтметкуВремени`, by the clock of the session.
    pub(crate) fn live_moment(&self) -> Res<i64> {
        let u = zones::now_universal();
        // sessions of other zones count the same moments
        Ok(zones::local(&self.session_zone()?, next(&self.db, u)?)?)
    }
    /// How a document is posted with such a date when a person asks for it.
    pub(crate) fn mode_by_date(&self, m: &MetaObj, date: i64) -> Res {
        let day = |d: i64| d.div_euclid(86_400);
        let today = day(zones::local(&self.session_zone()?, zones::now_universal())?);
        if m.live && day(date) > today { return Err(future()) }
        Ok(mode(m.live && (date == 0 || day(date) == today)))
    }
    /// The mode as a word of the language; a document that is posted by its date gets the moment.
    pub(crate) fn how_to_post(&self, d: &Data, m: &MetaObj, post: Option<Value>) -> Res {
        let Some(Value::Sys(k, v)) = &post else { return match post { None | Some(Value::Undefined) => Ok(mode(false)), _ => Err("Неверный режим проведения".into()) } };
        if &**k != MODE { return Err("Неверный режим проведения".into()) }
        if &**v == "Оперативный" && !m.live { return Err(format!("Документ «{}»: оперативное проведение запрещено", if m.synonym.is_empty() { &m.name } else { &m.synonym }).into()) }
        if &**v != BY_DATE { return Ok(mode(&**v == "Оперативный")) }
        let Some(i) = m.field("дата") else { return Ok(mode(false)) };
        let date = if let Value::Date(x) = d.fields.borrow()[i] { x } else { 0 };
        let r = self.mode_by_date(m, date)?;
        if is_live(&r) { let now = self.live_moment()?; d.fields.borrow_mut()[i] = Value::Date(now); }
        Ok(r)
    }
    /// Whether the day of a document that is posted operatively has come: its module may have changed the date.
    pub(crate) fn may_live(&self, d: &Data, m: &MetaObj, post: &Value) -> Res<()> {
        if !is_live(post) { return Ok(()) }
        if let Some(Value::Date(x)) = m.field("дата").map(|i| d.fields.borrow()[i].clone()) { self.mode_by_date(m, x)?; }
        Ok(())
    }
}
fn is_live(v: &Value) -> bool { matches!(v, Value::Sys(_, v) if &**v == "Оперативный") }
fn future() -> crate::interp::Exc { t!("Дата документа больше текущей: оперативно провести его нельзя. Поставьте сегодняшнюю дату").into() }
