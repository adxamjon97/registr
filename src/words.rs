//! The rarer functions of the language on texts, numbers and dates.
use crate::interp::{num, secs, Exc, Interp, Res};
use crate::objects::Obj;
use crate::langs;
use crate::value::{self, split_date, Value};
use crate::zones;
use std::cell::RefCell;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;

/// `ТРег`: the first letter of each word is a capital.
fn title(t: &str) -> String {
    let mut word = false;
    t.chars().flat_map(|c| { let first = !word; word = c.is_alphanumeric(); if first { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() } }).collect()
}
/// `СтрНайти` with all its parameters: numbers of characters from 1, 0 when there is none.
fn find(t: &str, what: &str, back: bool, start: Option<i64>, time: i64) -> Result<i64, String> {
    let (t, w): (Vec<char>, Vec<char>) = (t.chars().collect(), what.chars().collect());
    if w.is_empty() { return Ok(0) }
    // in an empty text there is nothing to find
    if t.is_empty() && start.is_none() { return Ok(0) }
    let start = start.unwrap_or(if back { t.len() as i64 } else { 1 });
    if start < 1 || start > t.len().max(1) as i64 { return Err("СтрНайти: начальная позиция за границами строки".into()) }
    let mut at = start - 1;
    let mut left = time;
    while at >= 0 && at < t.len() as i64 {
        if t[at as usize..].starts_with(&w) {
            left -= 1;
            if left <= 0 { return Ok(at + 1) }
            at += if back { -(w.len() as i64) } else { w.len() as i64 };
        } else { at += if back { -1 } else { 1 } }
    }
    Ok(0)
}

/// The note of a base with its time zone.
const ZONE: &str = "ЧасовойПояс";
/// The time zone the base gives to its sessions; empty: that of the computer.
pub(crate) fn zone_of(c: &crate::db::Db) -> String { crate::settings::note(c, ZONE).ok().flatten().unwrap_or_default() }
impl Interp {
    pub(crate) fn session_zone(&self) -> Res<jiff::tz::TimeZone> { Ok(zones::named(&self.zone.borrow())?) }
    /// `None`: there is no such function here.
    pub(crate) fn word_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let s = |i: usize| need(i).and_then(|v| self.text(v));
        let or = |i: usize, d: &str| arg(i).map_or(Ok(d.to_string()), |v| self.text(v));
        let d = |i: usize| match need(i)? { Value::Date(d) => Ok(*d), _ => Err(Exc::from("Неверный тип параметра: нужна дата")) };
        let int = |i: usize, z: i64| arg(i).map_or(Ok(z), secs);
        let zone = |i: usize| -> Res<jiff::tz::TimeZone> { match arg(i) { None | Some(Value::Undefined) => self.session_zone(), Some(v) => Ok(zones::named(&self.text(v)?)?) } };
        let moment = |i: usize| if arg(i).is_some() { d(i) } else { Ok(zones::now_universal()) };
        // there is no exact answer to these: as many digits as a computer number holds
        let real = |f: &dyn Fn(f64) -> f64| -> Res { Decimal::from_f64(f(num(need(0)?)?.to_f64().unwrap_or(f64::NAN))).map(|d| Value::Num(d.normalize())).ok_or_else(|| "Функция не определена для этого числа".into()) };
        Some((|| Ok(match low {
            "числопрописью" | "numberinwords" => Value::str(&langs::in_words(num(need(0)?)?, &or(1, "")?, &or(2, "")?, &self.lang())?),
            "представлениепериода" | "periodpresentation" => Value::str(&langs::period(d(0)?, d(1)?, &or(2, "")?, &self.lang())),
            "трег" | "title" => Value::str(&title(&s(0)?)),
            "стрнайти" | "strfind" => Value::int(find(&s(0)?, &s(1)?, matches!(arg(2), Some(Value::Sys(_, v)) if &**v == "СКонца"), arg(3).map(secs).transpose()?, int(4, 1)?)?),
            "найти" | "find" => Value::int(find(&s(0)?, &s(1)?, false, None, 1)?),
            "стрчисловхождений" | "stroccurrencecount" => { let w = s(1)?; Value::int(if w.is_empty() { 0 } else { s(0)?.matches(&w).count() as i64 }) }
            "стрчислострок" | "strlinecount" => Value::int(s(0)?.matches('\n').count() as i64 + 1),
            "стрполучитьстроку" | "strgetline" => Value::str(usize::try_from(int(1, 1)? - 1).ok().and_then(|n| s(0).ok()?.split('\n').nth(n).map(String::from)).unwrap_or_default().as_str()),
            "стрсравнить" | "strcompare" => { let (x, y) = (s(0)?, s(1)?); Value::int(crate::collate::order(&x, &y) as i64) }
            "log" => real(&f64::ln)?, "log10" => real(&f64::log10)?, "exp" => real(&f64::exp)?,
            "sin" => real(&f64::sin)?, "cos" => real(&f64::cos)?, "tan" => real(&f64::tan)?, "asin" => real(&f64::asin)?, "acos" => real(&f64::acos)?, "atan" => real(&f64::atan)?,
            "sqrt" => { let n = num(need(0)?)?; Value::Num(rust_decimal::MathematicalOps::sqrt(&n).ok_or("Корень из отрицательного числа")?.normalize()) }
            "pow" => {
                let (x, y) = (num(need(0)?)?, num(need(1)?)?);
                // a whole power is counted exactly while it fits
                match y.to_i64().filter(|n| y.is_integer() && (0..=1000).contains(n)).and_then(|n| rust_decimal::MathematicalOps::checked_powi(&x, n)) {
                    Some(r) => Value::Num(r.normalize()),
                    None => { let p = y.to_f64().unwrap_or(f64::NAN); real(&|x| x.powf(p))? }
                }
            }
            // the found words are not marked: a formatted string keeps only its links here
            "стрнайтиивыделитьоформлением" | "strfindandhighlightbyappearance" => { let (t, low) = (s(0)?, s(0)?.to_lowercase()); if s(1)?.split_whitespace().any(|w| low.contains(&w.to_lowercase())) { Value::str(&t) } else { Value::Undefined } }
            "основнойсервердоступен" | "mainserveravailable" => Value::Bool(true),
            "деньгода" | "dayofyear" => { let d = d(0)?; let (y, ..) = split_date(d); Value::int(d.div_euclid(86400) - value::days(y, 1, 1) + 1) }
            // weeks go from Monday, the first one has the first of January in it
            "неделягода" | "weekofyear" => { let d = d(0)?.div_euclid(86400); let (y, ..) = split_date(d * 86400); let first = value::days(y, 1, 1); Value::int((d - first + first.rem_euclid(7)) / 7 + 1) }
            "началоминуты" | "begofminute" => Value::Date(d(0)?.div_euclid(60) * 60),
            "конецминуты" | "endofminute" => Value::Date(d(0)?.div_euclid(60) * 60 + 59),
            "конецчаса" | "endofhour" => Value::Date(d(0)?.div_euclid(3600) * 3600 + 3599),
            // without a name of a zone: the one of the session
            "часовойпояс" | "timezone" => Value::str(&zones::here()),
            "часовойпояссеанса" | "sessiontimezone" => { let z = self.zone.borrow().clone(); Value::str(&if z.is_empty() { zones::here() } else { z }) }
            "установитьчасовойпояссеанса" | "setsessiontimezone" => { let z = or(0, "")?; zones::named(&z)?; *self.zone.borrow_mut() = z; Value::Undefined }
            // `Неопределено`: nobody has set it for the base, the zone of the computer goes on
            "получитьчасовойпоясинформационнойбазы" | "getinfobasetimezone" => match zone_of(&self.db) { z if z.is_empty() => Value::Undefined, z => Value::str(&z) },
            // for sessions that begin after it
            "установитьчасовойпоясинформационнойбазы" | "setinfobasetimezone" => {
                self.admin()?;
                let z = arg(0).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| self.text(v))?;
                zones::named(&z)?;
                if z.is_empty() { crate::settings::drop_note(&self.db, ZONE)? } else { crate::settings::put_note(&self.db, ZONE, &z)? }
                Value::Undefined
            }
            "инициализироватьпредопределенныеданные" | "initializepredefineddata" => { self.admin()?; self.atomic(|| self.first_rows(true))?; Value::Undefined }
            "текущаядатасеанса" | "currentsessiondate" => Value::Date(zones::local(&self.session_zone()?, zones::now_universal())?),
            "получитьоперативнуюотметкувремени" | "getrealtimetimestamp" => Value::Date(self.live_moment()?),
            "универсальноевремя" | "touniversaltime" | "universaltime" => Value::Date(zones::universal(&zone(1)?, d(0)?)?),
            "местноевремя" | "tolocaltime" | "localtime" => Value::Date(zones::local(&zone(1)?, d(0)?)?),
            "смещениестандартноговремени" | "standardtimeoffset" => Value::int(zones::parts(&zone(0)?, moment(1)?)?.0),
            "смещениелетнеговремени" | "daylighttimeoffset" => Value::int(zones::parts(&zone(0)?, moment(1)?)?.1),
            "получитьдопустимыечасовыепояса" | "getavailabletimezones" => Value::obj(Obj::Array(RefCell::new(zones::names().iter().map(|n| Value::str(n)).collect()))),
            "представлениечасовогопояса" | "timezonepresentation" => Value::str(&zones::title(&s(0)?)?),
            "найтинедопустимыесимволыxml" | "finddisallowedxmlcharacters" => Value::int(s(0)?.chars().position(|c| !matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)).map_or(0, |i| i as i64 + 1)),
            _ => return Err("\0".into()),
        }))()).filter(|r: &Res| !matches!(r, Err(x) if x.text == "\0"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_is_found_from_both_ends() {
        assert_eq!(find("абвабваб", "аб", false, None, 1), Ok(1));
        assert_eq!(find("абвабваб", "аб", false, Some(2), 2), Ok(7));
        assert_eq!(find("абвабваб", "аб", true, None, 1), Ok(7));
        assert_eq!(find("абвабваб", "аб", true, None, 3), Ok(1));
        assert_eq!(find("абв", "г", true, None, 1), Ok(0));
        assert!(find("абв", "а", false, Some(4), 1).is_err());
        assert_eq!(title("ооо «чистый дом»-плюс"), "Ооо «Чистый Дом»-Плюс");
    }
}
