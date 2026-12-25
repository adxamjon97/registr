//! Time zones: the base of the system, on Windows the one inside the program. `GMT+3` is three hours to the east.
use crate::value::{days, DAY};
use jiff::tz::{db, Offset, TimeZone};
use jiff::Timestamp;

fn epoch() -> i64 { days(1970, 1, 1) * DAY }
fn stamp(universal: i64) -> Result<Timestamp, String> { Timestamp::from_second(universal - epoch()).map_err(|_| "Дата вне допустимых границ".into()) }
/// A zone by its name; nothing: the zone of this computer.
pub fn named(name: &str) -> Result<TimeZone, String> {
    let t = name.trim();
    if t.is_empty() { return Ok(TimeZone::system()) }
    let up = t.to_uppercase();
    if let Some(x) = up.strip_prefix("GMT").or(up.strip_prefix("UTC")).filter(|x| x.starts_with(['+', '-'])) {
        let (h, m) = x[1..].split_once(':').unwrap_or((&x[1..], "0"));
        if let (Ok(h @ 0..=14), Ok(m @ 0..=59)) = (h.parse::<i32>(), m.parse::<i32>()) {
            let s = (h * 60 + m) * 60;
            return Offset::from_seconds(if x.starts_with('-') { -s } else { s }).map(TimeZone::fixed).map_err(|x| x.to_string())
        }
    }
    db().get(t).map_err(|_| format!("Неизвестный часовой пояс «{t}»"))
}
fn sign(s: i32) -> String { format!("GMT{}{:02}:{:02}", if s < 0 { '-' } else { '+' }, s.abs() / 3600, s.abs() / 60 % 60) }
/// The name of the zone of this computer.
pub fn here() -> String { let z = TimeZone::system(); z.iana_name().map_or_else(|| sign(z.to_offset(Timestamp::now()).seconds()), String::from) }
pub fn now_universal() -> i64 { epoch() + Timestamp::now().as_second() }
/// Seconds to add to a universal time.
pub fn offset(z: &TimeZone, universal: i64) -> Result<i64, String> { Ok(z.to_offset(stamp(universal)?).seconds() as i64) }
pub fn local(z: &TimeZone, universal: i64) -> Result<i64, String> { Ok((universal + offset(z, universal)?).max(0)) }
/// An hour that comes twice is taken as the first one; an hour that is not there goes on by the old offset.
pub fn universal(z: &TimeZone, local: i64) -> Result<i64, String> {
    let d = Offset::UTC.to_datetime(stamp(local)?);
    Ok((epoch() + z.to_timestamp(d).map_err(|_| "Дата вне допустимых границ")?.as_second()).max(0))
}
/// Seconds of the standard time and what summer adds to it.
pub fn parts(z: &TimeZone, universal: i64) -> Result<(i64, i64), String> {
    let t = stamp(universal)?;
    let o = z.to_offset_info(t);
    let all = o.offset().seconds() as i64;
    if !o.dst().is_dst() { return Ok((all, 0)) }
    // the last standard time before this summer
    let std = z.preceding(t).find(|x| !x.dst().is_dst()).map_or(all - 3600, |x| x.offset().seconds() as i64);
    Ok((std, all - std))
}
pub fn names() -> Vec<String> { let mut v: Vec<String> = db().available().map(|n| n.to_string()).filter(|n| n.contains('/') || n == "UTC" || n == "GMT").collect(); v.sort(); v }
pub fn title(name: &str) -> Result<String, String> {
    let s = parts(&named(name)?, now_universal())?.0 as i32;
    let t = if name.trim().is_empty() { here() } else { name.trim().to_string() };
    Ok(if t.to_uppercase().starts_with("GMT") || t.to_uppercase().starts_with("UTC") { sign(s) } else { format!("({}) {t}", sign(s)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::make_date;
    #[test]
    fn times_go_there_and_back() {
        let z = |n: &str| named(n).unwrap();
        let noon = make_date(2026, 7, 1, 12, 0, 0);
        assert_eq!(local(&z("GMT+3"), noon).unwrap(), noon + 3 * 3600);
        assert_eq!(local(&z("GMT-3:30"), noon).unwrap(), noon - 12600);
        assert_eq!(local(&z("Asia/Tashkent"), noon).unwrap(), noon + 5 * 3600);
        assert_eq!(universal(&z("Asia/Tashkent"), noon).unwrap(), noon - 5 * 3600);
        assert_eq!(parts(&z("Europe/Berlin"), noon).unwrap(), (3600, 3600));
        assert_eq!(parts(&z("Europe/Berlin"), make_date(2026, 1, 1, 0, 0, 0)).unwrap(), (3600, 0));
        // Moscow had four hours in the summer of 2010, and four of the standard time in 2012
        assert_eq!(parts(&z("Europe/Moscow"), make_date(2010, 7, 1, 0, 0, 0)).unwrap(), (10800, 3600));
        assert_eq!(offset(&z("Europe/Moscow"), make_date(2012, 1, 1, 0, 0, 0)).unwrap(), 14400);
        assert!(named("Марс/База").is_err() && named("GMT+99").is_err());
        assert_eq!(title("Asia/Tashkent").unwrap(), "(GMT+05:00) Asia/Tashkent");
        assert_eq!(title("GMT+3").unwrap(), "GMT+03:00");
        assert!(names().iter().any(|n| n == "Asia/Tashkent"));
        // an empty date does not go below the first day
        assert_eq!(universal(&z("Asia/Tashkent"), 0).unwrap(), 0);
    }
}
