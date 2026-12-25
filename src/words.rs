//! Numbers in words, names of periods, and the rarer functions of the language on texts, numbers and dates.
use crate::interp::{num, secs, Exc, Interp, Res};
use crate::objects::Obj;
use crate::value::{self, split_date, Value};
use crate::zones;
use std::cell::RefCell;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;

/// `ЧислоПрописью(Число, Формат, ПараметрыПредмета)`: options of the second parameter and the words of the third.
pub fn in_words(n: Decimal, format: &str, of: &str, lang: &str) -> Result<String, String> {
    let opts: Vec<(String, String)> = format.split([';', ',']).filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_matches(['"', '\'']).to_lowercase())).collect();
    let get = |ru: &str, en: &str| opts.iter().find(|x| x.0 == ru || x.0 == en).map(|x| x.1.as_str());
    let on = |ru: &str, en: &str, d: bool| get(ru, en).map_or(d, |v| matches!(v, "истина" | "true" | "1"));
    let lang = get("л", "l").unwrap_or(lang);
    let (named, cents_named, cents_words) = (on("нп", "sn", true), on("нд", "fn", true), on("дп", "fs", false));
    let of: Vec<&str> = of.split(',').map(str::trim).collect();
    let at = |i: usize| of.get(i).copied().unwrap_or("");
    let ru = match lang.get(..2) { Some("ru") => true, Some("uz") => false, _ => return Err(format!("ЧислоПрописью: язык «{lang}» пока не поддерживается, есть ru и uz")) };
    // the number of digits after the point is the last of the words
    let digits = if ru { at(8) } else { at(2) };
    let digits: u32 = if digits.is_empty() { 2 } else { digits.parse().ok().filter(|d| *d <= 4).ok_or("ЧислоПрописью: неверное число знаков дробной части")? };
    let r = value::round(n.abs(), digits as i32);
    let whole = r.trunc().to_u128().ok_or("ЧислоПрописью: слишком большое число")?;
    let part = ((r - r.trunc()) * Decimal::from(10u32.pow(digits))).to_u128().unwrap_or(0);
    let (say, name): (fn(u128, bool, bool) -> String, _) = if ru { (russian, [[at(0), at(1), at(2)], [at(4), at(5), at(6)]]) } else { (|n, _, _| uzbek(n), [[at(0); 3], [at(1); 3]]) };
    let gender = |t: &str| (t.eq_ignore_ascii_case("f") || t == "ж", t.eq_ignore_ascii_case("n") || t == "с");
    let mut out: Vec<String> = vec![];
    if n.is_sign_negative() && !r.is_zero() { out.push(if ru { "минус" } else { "minus" }.into()) }
    let g = gender(at(3));
    out.push(say(whole, g.0, g.1));
    if named { out.push(name[0][form(whole)].into()) }
    if digits > 0 {
        let g = gender(at(7));
        out.push(if cents_words { say(part, g.0, g.1) } else { format!("{part:0w$}", w = digits as usize) });
        if cents_named { out.push(name[1][form(part)].into()) }
    }
    out.retain(|w| !w.is_empty());
    let t = out.join(" ");
    let mut c = t.chars();
    Ok(c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()))
}
/// Which of the three words goes with a number: 1 рубль, 2 рубля, 5 рублей.
fn form(n: u128) -> usize { match (n % 100, n % 10) { (11..=14, _) => 2, (_, 1) => 0, (_, 2..=4) => 1, _ => 2 } }
fn russian(n: u128, she: bool, it: bool) -> String {
    const ONES: [&str; 20] = ["", "один", "два", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять", "десять", "одиннадцать", "двенадцать", "тринадцать", "четырнадцать", "пятнадцать", "шестнадцать", "семнадцать", "восемнадцать", "девятнадцать"];
    const TENS: [&str; 10] = ["", "", "двадцать", "тридцать", "сорок", "пятьдесят", "шестьдесят", "семьдесят", "восемьдесят", "девяносто"];
    const HUNDREDS: [&str; 10] = ["", "сто", "двести", "триста", "четыреста", "пятьсот", "шестьсот", "семьсот", "восемьсот", "девятьсот"];
    const POWERS: [[&str; 3]; 10] = [["", "", ""], ["тысяча", "тысячи", "тысяч"], ["миллион", "миллиона", "миллионов"], ["миллиард", "миллиарда", "миллиардов"], ["триллион", "триллиона", "триллионов"], ["квадриллион", "квадриллиона", "квадриллионов"],
        ["квинтиллион", "квинтиллиона", "квинтиллионов"], ["секстиллион", "секстиллиона", "секстиллионов"], ["септиллион", "септиллиона", "септиллионов"], ["октиллион", "октиллиона", "октиллионов"]];
    by_thousands(n, "ноль", |k, p| {
        let (h, t) = ((k / 100) as usize, (k % 100) as usize);
        let (ten, one) = if t < 20 { (0, t) } else { (t / 10, t % 10) };
        let one = match (one, p) { (1, 1) => "одна", (2, 1) => "две", (1, 0) if she => "одна", (2, 0) if she => "две", (1, 0) if it => "одно", _ => ONES[one] };
        vec![HUNDREDS[h], TENS[ten], one, POWERS[p][form(k)]]
    })
}
fn uzbek(n: u128) -> String {
    const ONES: [&str; 10] = ["", "bir", "ikki", "uch", "toʻrt", "besh", "olti", "yetti", "sakkiz", "toʻqqiz"];
    const TENS: [&str; 10] = ["", "oʻn", "yigirma", "oʻttiz", "qirq", "ellik", "oltmish", "yetmish", "sakson", "toʻqson"];
    const POWERS: [&str; 10] = ["", "ming", "million", "milliard", "trillion", "kvadrillion", "kvintillion", "sekstillion", "septillion", "oktillion"];
    by_thousands(n, "nol", |k, p| { let k = k as usize; vec![ONES[k / 100], if k >= 100 { "yuz" } else { "" }, TENS[k / 10 % 10], ONES[k % 10], POWERS[p]] })
}
fn by_thousands(mut n: u128, zero: &str, say: impl Fn(u128, usize) -> Vec<&'static str>) -> String {
    if n == 0 { return zero.into(); }
    let (mut parts, mut p) = (vec![], 0);
    while n > 0 { if n % 1000 > 0 { parts.push(say(n % 1000, p)) } n /= 1000; p += 1; }
    parts.into_iter().rev().flatten().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
const MONTHS: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
/// `ПредставлениеПериода`: a whole period by its name, another one by its dates.
pub fn period(from: i64, to: i64) -> String {
    let day = |d: i64| value::date_text(d, "dd.MM.yyyy");
    if from == 0 && to == 0 { return String::new() }
    if from == 0 { return format!("по {}", day(to)) }
    if to == 0 { return format!("с {}", day(from)) }
    let is = |p: &str| value::trunc(from, p) == Some(from) && value::next_period(from, p).is_some_and(|x| x - 1 == to);
    let (y, m, ..) = split_date(from);
    let (y2, m2, d2, ..) = split_date(to);
    let months = value::trunc(from, "месяц") == Some(from) && to.rem_euclid(86400) == 86399 && d2 == value::days_in_month(y2, m2);
    if is("год") { format!("{y} г.") }
    else if is("квартал") { format!("{} квартал {y} г.", (m + 2) / 3) }
    else if is("месяц") { format!("{} {y} г.", MONTHS[m as usize - 1]) }
    else if is("день") { value::date_text(from, "d MMMM yyyy 'г.'") }
    else if months && y == y2 && m2 - m == 5 && (m == 1 || m == 7) { format!("{} полугодие {y} г.", if m == 1 { 1 } else { 2 }) }
    else if months && y == y2 && (m, m2) == (1, 9) { format!("9 месяцев {y} г.") }
    else if months && y == y2 { format!("{} - {} {y} г.", MONTHS[m as usize - 1], MONTHS[m2 as usize - 1]) }
    else if months { format!("{} {y} г. - {} {y2} г.", MONTHS[m as usize - 1], MONTHS[m2 as usize - 1]) }
    else { format!("{} - {}", day(from), day(to)) }
}
/// `ТРег`: the first letter of each word is a capital.
fn title(t: &str) -> String {
    let mut word = false;
    t.chars().flat_map(|c| { let first = !word; word = c.is_alphanumeric(); if first { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() } }).collect()
}
/// `СтрНайти` with all its parameters: numbers of characters from 1, 0 when there is none.
fn find(t: &str, what: &str, back: bool, start: Option<i64>, time: i64) -> Result<i64, String> {
    let (t, w): (Vec<char>, Vec<char>) = (t.chars().collect(), what.chars().collect());
    if w.is_empty() { return Ok(0) }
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
            "числопрописью" | "numberinwords" => Value::str(&in_words(num(need(0)?)?, &or(1, "")?, &or(2, "")?, &self.cfg.lang)?),
            "представлениепериода" | "periodpresentation" => Value::str(&period(d(0)?, d(1)?)),
            "трег" | "title" => Value::str(&title(&s(0)?)),
            "стрнайти" | "strfind" => Value::int(find(&s(0)?, &s(1)?, matches!(arg(2), Some(Value::Sys(_, v)) if &**v == "СКонца"), arg(3).map(secs).transpose()?, int(4, 1)?)?),
            "найти" | "find" => Value::int(find(&s(0)?, &s(1)?, false, None, 1)?),
            "стрчисловхождений" | "stroccurrencecount" => { let w = s(1)?; Value::int(if w.is_empty() { 0 } else { s(0)?.matches(&w).count() as i64 }) }
            "стрчислострок" | "strlinecount" => Value::int(s(0)?.matches('\n').count() as i64 + 1),
            "стрполучитьстроку" | "strgetline" => Value::str(usize::try_from(int(1, 1)? - 1).ok().and_then(|n| s(0).ok()?.split('\n').nth(n).map(String::from)).unwrap_or_default().as_str()),
            "стрсравнить" | "strcompare" => { let (x, y) = (s(0)?, s(1)?); Value::int(x.to_lowercase().cmp(&y.to_lowercase()).then_with(|| x.cmp(&y)) as i64) }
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
            // nobody has set it for the base: the zone of the computer goes on
            "получитьчасовойпоясинформационнойбазы" | "getinfobasetimezone" => Value::Undefined,
            "текущаядатасеанса" | "currentsessiondate" => Value::Date(zones::local(&self.session_zone()?, zones::now_universal())?),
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
    fn w(n: &str, f: &str, of: &str) -> String { in_words(n.parse().unwrap(), f, of, "ru").unwrap() }
    #[test]
    fn numbers_in_words() {
        const RUB: &str = "рубль, рубля, рублей, м, копейка, копейки, копеек, ж, 2";
        assert_eq!(w("2341.56", "Л=ru_RU; ДП=Истина", RUB), "Две тысячи триста сорок один рубль пятьдесят шесть копеек");
        assert_eq!(w("1002.01", "Л=ru_RU", RUB), "Одна тысяча два рубля 01 копейка");
        assert_eq!(w("11", "", RUB), "Одиннадцать рублей 00 копеек");
        assert_eq!(w("0", "ДП=Истина", RUB), "Ноль рублей ноль копеек");
        assert_eq!(w("-21000000", "НД=Ложь", "штука, штуки, штук, ж, , , , , 0"), "Минус двадцать один миллион штук");
        assert_eq!(w("1.999", "", RUB), "Два рубля 00 копеек");
        assert_eq!(w("1000000022", "НП=Ложь; НД=Ложь", "штука, штуки, штук, ж,,,,,0"), "Один миллиард двадцать две");
        assert_eq!(w("129001.50", "Л=uz_UZ", "soʻm, tiyin, 2"), "Bir yuz yigirma toʻqqiz ming bir soʻm 50 tiyin");
        assert!(in_words(Decimal::ONE, "Л=fr_FR", "", "ru").is_err());
    }
    #[test]
    fn periods_by_name() {
        let p = |a: (i64, i64, i64), b: (i64, i64, i64)| period(value::make_date(a.0, a.1, a.2, 0, 0, 0), value::make_date(b.0, b.1, b.2, 23, 59, 59));
        assert_eq!(p((2025, 1, 1), (2025, 12, 31)), "2025 г.");
        assert_eq!(p((2025, 4, 1), (2025, 6, 30)), "2 квартал 2025 г.");
        assert_eq!(p((2025, 7, 1), (2025, 12, 31)), "2 полугодие 2025 г.");
        assert_eq!(p((2024, 2, 1), (2024, 2, 29)), "Февраль 2024 г.");
        assert_eq!(p((2025, 2, 1), (2025, 3, 31)), "Февраль - Март 2025 г.");
        assert_eq!(p((2025, 5, 9), (2025, 5, 9)), "9 мая 2025 г.");
        assert_eq!(p((2025, 5, 9), (2025, 6, 1)), "09.05.2025 - 01.06.2025");
    }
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
