//! Values of the language, their text forms and dates (seconds from 01.01.0001).
use crate::objects::Obj;
use rust_decimal::Decimal;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Num(Decimal),
    Str(Rc<str>),
    Date(i64),
    /// A reference: index of the metadata object and the id.
    Ref(usize, [u8; 16]),
    /// A value of a system enumeration: `ВидДвиженияНакопления.Приход`.
    Sys(Rc<str>, Rc<str>),
    /// A type: `Тип("Строка")`, by its name in lower case.
    Type(Rc<str>),
    Obj(Rc<Obj>),
}
impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Ref(m, id) => write!(f, "Ref({m}, {})", hex(id)),
            Value::Obj(_) => write!(f, "Obj"),
            v => write!(f, "{}", v.text()),
        }
    }
}
/// `УникальныйИдентификатор`
pub fn uuid(id: &[u8; 16]) -> Value { let h = hex(id); Value::Sys("УникальныйИдентификатор".into(), format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]).into()) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

impl Value {
    pub fn str(s: &str) -> Value { Value::Str(s.into()) }
    pub fn int(n: i64) -> Value { Value::Num(n.into()) }
    pub fn obj(o: Obj) -> Value { Value::Obj(Rc::new(o)) }
    pub fn eq(&self, o: &Value) -> bool {
        use Value::*;
        match (self, o) {
            (Undefined, Undefined) | (Null, Null) => true,
            (Bool(a), Bool(b)) => a == b,
            (Num(a), Num(b)) => a == b,
            (Str(a), Str(b)) | (Type(a), Type(b)) => a == b,
            (Date(a), Date(b)) => a == b,
            (Ref(a, x), Ref(b, y)) => a == b && x == y,
            (Sys(a, x), Sys(b, y)) => a == b && x == y,
            (Obj(a), Obj(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    /// An order for sorting: by kind of value, then by value.
    pub fn order(&self, o: &Value) -> std::cmp::Ordering {
        fn kind(v: &Value) -> u8 { match v { Value::Undefined => 0, Value::Null => 1, Value::Bool(_) => 2, Value::Num(_) => 3, Value::Date(_) => 4, Value::Str(_) => 5, Value::Ref(..) => 6, _ => 7 } }
        match (self, o) {
            (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
            (Value::Num(a), Value::Num(b)) => a.cmp(b),
            (Value::Date(a), Value::Date(b)) => a.cmp(b),
            (Value::Str(a), Value::Str(b)) => a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)),
            (Value::Ref(a, x), Value::Ref(b, y)) => (a, x).cmp(&(b, y)),
            _ => kind(self).cmp(&kind(o)),
        }
    }
    /// The text of a value that needs no database (references: see `Interp::text`).
    pub fn text(&self) -> String {
        match self {
            Value::Undefined | Value::Null => String::new(),
            Value::Bool(b) => if *b { "Да" } else { "Нет" }.into(),
            Value::Num(n) => num_text(*n, None, "\u{a0}", ","),
            Value::Str(s) => s.to_string(),
            Value::Date(d) => date_text(*d, "dd.MM.yyyy H:mm:ss"),
            Value::Ref(_, id) => hex(id),
            Value::Sys(_, v) => v.to_string(),
            Value::Type(t) => t.to_string(),
            Value::Obj(o) => o.type_name().to_string(),
        }
    }
}

pub fn num_text(n: Decimal, frac: Option<u32>, group: &str, point: &str) -> String {
    let n = match frac { Some(f) => round(n, f as i32), None => n.normalize() };
    let s = n.abs().to_string();
    let (i, f) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    for (k, c) in i.chars().enumerate() {
        if k > 0 && (i.len() - k) % 3 == 0 { out.push_str(group); }
        out.push(c);
    }
    let mut f = f.to_string();
    if let Some(w) = frac { while f.len() < w as usize { f.push('0') } }
    if !f.is_empty() { out.push_str(point); out.push_str(&f); }
    if n.is_sign_negative() && !n.is_zero() { out.insert(0, '-'); }
    out
}
/// `Окр`: halves away from zero; a negative number of digits rounds tens.
pub fn round(n: Decimal, digits: i32) -> Decimal {
    use rust_decimal::RoundingStrategy::MidpointAwayFromZero as M;
    if digits >= 0 { return n.round_dp_with_strategy(digits as u32, M); }
    let p = Decimal::from(10i64.pow((-digits).min(18) as u32));
    (n / p).round_dp_with_strategy(0, M) * p
}

pub const DAY: i64 = 86400;
/// Days from 01.01.0001 of a civil date.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    365 * y + y / 4 - y / 100 + y / 400 + (m * 306 + 5) / 10 + d - 1 - 306
}
pub fn make_date(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> i64 { days(y, mo, d) * DAY + h * 3600 + mi * 60 + s }
/// (year, month, day, hour, minute, second)
pub fn split_date(t: i64) -> (i64, i64, i64, i64, i64, i64) {
    let (dn, s) = (t.div_euclid(DAY), t.rem_euclid(DAY));
    let g = dn + 306;
    let mut y = (10000 * g + 14780) / 3652425;
    let mut dd = g - (365 * y + y / 4 - y / 100 + y / 400);
    if dd < 0 { y -= 1; dd = g - (365 * y + y / 4 - y / 100 + y / 400); }
    let mi = (100 * dd + 52) / 3060;
    (y + (mi + 2) / 12, (mi + 2) % 12 + 1, dd - (mi * 306 + 5) / 10 + 1, s / 3600, s / 60 % 60, s % 60)
}
pub fn days_in_month(y: i64, m: i64) -> i64 { if m == 12 { 31 } else { days(y, m + 1, 1) - days(y, m, 1) } }
pub fn add_month(t: i64, n: i64) -> i64 {
    let (y, m, d, h, mi, s) = split_date(t);
    let k = y * 12 + m - 1 + n;
    let (y, m) = (k.div_euclid(12), k.rem_euclid(12) + 1);
    make_date(y, m, d.min(days_in_month(y, m)), h, mi, s)
}
/// `ДОБАВИТЬКДАТЕ`.
pub fn date_add(d: i64, p: &str, n: i64) -> Option<i64> {
    Some(match p { "секунда" => d + n, "минута" => d + 60 * n, "час" => d + 3600 * n, "день" => d + DAY * n, "неделя" => d + 7 * DAY * n, "декада" => d + 10 * DAY * n, "месяц" => add_month(d, n), "квартал" => add_month(d, 3 * n), "полугодие" => add_month(d, 6 * n), "год" => add_month(d, 12 * n), _ => return None })
}
/// `РАЗНОСТЬДАТ`: how many borders of the period lie between.
pub fn date_diff(a: i64, b: i64, p: &str) -> Option<i64> {
    let months = |d: i64| { let s = split_date(d); s.0 * 12 + s.1 - 1 };
    let by = |n: i64| b.div_euclid(n) - a.div_euclid(n);
    Some(match p { "секунда" => b - a, "минута" => by(60), "час" => by(3600), "день" => by(DAY), "неделя" => by(7 * DAY), "месяц" => months(b) - months(a), "квартал" => months(b).div_euclid(3) - months(a).div_euclid(3), "год" => split_date(b).0 - split_date(a).0, _ => return None })
}
/// `ГОД`, `НЕДЕЛЯ`, `ДЕНЬНЕДЕЛИ` and the others.
pub fn date_part(d: i64, p: &str) -> i64 {
    let s = split_date(d);
    let start = make_date(s.0, 1, 1, 0, 0, 0);
    match p { "год" => s.0, "квартал" => (s.1 + 2) / 3, "месяц" => s.1, "день" => s.2, "час" => s.3, "минута" => s.4, "деньгода" => (d - start).div_euclid(DAY) + 1, "деньнедели" => d.div_euclid(DAY).rem_euclid(7) + 1, "неделя" => d.div_euclid(7 * DAY) - start.div_euclid(7 * DAY) + 1, _ => s.5 }
}
/// Start of the period with this Russian name.
pub fn trunc(t: i64, p: &str) -> Option<i64> {
    let (y, m, _, _, _, _) = split_date(t);
    Some(match p {
        "секунда" => t,
        "минута" => t - t.rem_euclid(60),
        "час" => t - t.rem_euclid(3600),
        "день" => t - t.rem_euclid(DAY),
        // 01.01.0001 was a Monday
        "неделя" => t - t.rem_euclid(7 * DAY),
        "декада" => { let (y, m, d, ..) = split_date(t); make_date(y, m, ((d - 1) / 10).min(2) * 10 + 1, 0, 0, 0) }
        "месяц" => days(y, m, 1) * DAY,
        "квартал" => days(y, (m - 1) / 3 * 3 + 1, 1) * DAY,
        "полугодие" => days(y, (m - 1) / 6 * 6 + 1, 1) * DAY,
        "год" => days(y, 1, 1) * DAY,
        _ => return None,
    })
}
pub fn next_period(t: i64, p: &str) -> Option<i64> {
    let s = trunc(t, p)?;
    Some(match p {
        "секунда" => s + 1, "минута" => s + 60, "час" => s + 3600, "день" => s + DAY, "неделя" => s + 7 * DAY, "декада" => if split_date(s).2 > 20 { add_month(s - 20 * DAY, 1) } else { s + 10 * DAY },
        "месяц" => add_month(s, 1), "квартал" => add_month(s, 3), "полугодие" => add_month(s, 6), _ => add_month(s, 12),
    })
}
pub fn parse_date(d: &str) -> Option<i64> {
    if !d.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let mut d = d.to_string();
    if d.is_empty() || d.bytes().all(|b| b == b'0') { return Some(0); }
    if d.len() < 8 || d.len() > 14 { return None; }
    while d.len() < 14 { d.push('0'); }
    let n = |a: usize, b: usize| d[a..b].parse::<i64>().unwrap_or(0);
    let (y, m, day, h, mi, s) = (n(0, 4), n(4, 6), n(6, 8), n(8, 10), n(10, 12), n(12, 14));
    if y < 1 || !(1..=12).contains(&m) || day < 1 || day > days_in_month(y, m) || h > 23 || mi > 59 || s > 59 { return None; }
    Some(make_date(y, m, day, h, mi, s))
}
pub fn date_text(t: i64, f: &str) -> String {
    let (y, m, d, h, mi, s) = split_date(t);
    let c: Vec<char> = f.chars().collect();
    let (mut i, mut o) = (0, String::new());
    while i < c.len() {
        let mut n = 1;
        while i + n < c.len() && c[i + n] == c[i] { n += 1; }
        // a text in quotes goes as it is
        if c[i] == '\'' { if let Some(e) = c[i + 1..].iter().position(|x| *x == '\'') { o.extend(&c[i + 1..i + 1 + e]); i += e + 2; continue; } }
        if n >= 3 && matches!(c[i], 'M' | 'М' | 'd' | 'д') {
            const MONTHS: [&str; 12] = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];
            const DAYS: [(&str, &str); 7] = [("Пн", "понедельник"), ("Вт", "вторник"), ("Ср", "среда"), ("Чт", "четверг"), ("Пт", "пятница"), ("Сб", "суббота"), ("Вс", "воскресенье")];
            if matches!(c[i], 'd' | 'д') {
                let w = DAYS[(t.div_euclid(DAY) - days(1, 1, 1)).rem_euclid(7) as usize];
                o.push_str(if n == 3 { w.0 } else { w.1 });
            } else {
                let w = MONTHS[m as usize - 1];
                // «24 декабря», but «декабрь 2026»
                if n == 3 { o.extend(w.chars().take(3)) } else if c[..i].iter().any(|x| matches!(x, 'd' | 'д')) {
                    o.push_str(w.trim_end_matches(['ь', 'й']));
                    o.push_str(match w { "март" | "август" => "а", _ => "я" });
                } else { o.push_str(w) }
            }
            i += n;
            continue;
        }
        let v = match c[i] {
            'd' | 'д' => Some(d), 'M' | 'М' => Some(m), 'H' | 'Ч' => Some(h), 'h' | 'ч' => Some((h + 11) % 12 + 1),
            'm' | 'м' => Some(mi), 's' | 'с' => Some(s), 'y' | 'г' => Some(if n <= 2 { y % 100 } else { y }), _ => None,
        };
        match v {
            Some(v) => o.push_str(&format!("{v:0n$}")),
            None => o.extend(std::iter::repeat_n(c[i], n)),
        }
        i += n;
    }
    o
}
/// By the clock of this computer: the time zone is asked once, SQLite knows it on every system.
pub fn now() -> i64 { zone() + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + days(1970, 1, 1) * DAY }
/// Seconds between the time here and the universal one, as it is now.
pub fn zone() -> i64 {
    static ZONE: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *ZONE.get_or_init(|| rusqlite::Connection::open_in_memory().and_then(|c| c.query_row("SELECT strftime('%s', 'now', 'localtime') - strftime('%s', 'now')", [], |r| r.get(0))).unwrap_or(0))
}
