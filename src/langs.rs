//! What languages say in their own way: numbers in words, months, days, periods, dates, yes and no. A new language is one more table here, no code.
use crate::value::{self, split_date};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;

/// `[one, few, many]`: which of the forms of a word goes with a number; a language with fewer of them takes the first ones.
type Form = fn(u128) -> usize;
pub struct Lang {
    pub code: &'static str,
    // ---- numbers
    zero: &'static str, minus: &'static str,
    ones: [&'static str; 20], tens: [&'static str; 10], /** Between tens and ones: twenty-one. */ link: &'static str, hundreds: [&'static str; 10], powers: [[&'static str; 3]; 10],
    /// 1 and 2 of a feminine word, 1 of a neuter one; thousands are feminine themselves.
    she: Option<[&'static str; 2]>, it: &'static str,
    form: Form, /** How many forms of a word the parameters of `ЧислоПрописью` have. */ forms: usize,
    // ---- dates
    pub months: [&'static str; 12], /** With a day before it. */ pub of_month: [&'static str; 12], pub days: [&'static str; 7], pub short_days: [&'static str; 7],
    /// `ДЛФ`: a short date, a long one, a time.
    pub date: &'static str, pub long: &'static str, pub time: &'static str,
    pub yes: &'static str, pub no: &'static str,
    /// Thousands and the sign before a part.
    pub group: &'static str, pub point: &'static str,
    // ---- periods: `{y}` a year, `{n}` a number of a quarter or a half, `{m}` a month, `{M}` it begins the text; `{Y}`, `{m2}` are of the end
    since: &'static str, until: &'static str, year: &'static str, quarter: &'static str, half: &'static str, nine: &'static str, month: &'static str, several: &'static str, across: &'static str,
}
fn slavic(n: u128) -> usize { match (n % 100, n % 10) { (11..=14, _) => 2, (_, 1) => 0, (_, 2..=4) => 1, _ => 2 } }
fn two(n: u128) -> usize { (n != 1) as usize }
fn same(_: u128) -> usize { 0 }

static LANGS: [Lang; 3] = [
    Lang {
        code: "ru", zero: "ноль", minus: "минус",
        ones: ["", "один", "два", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять", "десять", "одиннадцать", "двенадцать", "тринадцать", "четырнадцать", "пятнадцать", "шестнадцать", "семнадцать", "восемнадцать", "девятнадцать"],
        tens: ["", "", "двадцать", "тридцать", "сорок", "пятьдесят", "шестьдесят", "семьдесят", "восемьдесят", "девяносто"], link: " ",
        hundreds: ["", "сто", "двести", "триста", "четыреста", "пятьсот", "шестьсот", "семьсот", "восемьсот", "девятьсот"],
        powers: [["", "", ""], ["тысяча", "тысячи", "тысяч"], ["миллион", "миллиона", "миллионов"], ["миллиард", "миллиарда", "миллиардов"], ["триллион", "триллиона", "триллионов"], ["квадриллион", "квадриллиона", "квадриллионов"],
            ["квинтиллион", "квинтиллиона", "квинтиллионов"], ["секстиллион", "секстиллиона", "секстиллионов"], ["септиллион", "септиллиона", "септиллионов"], ["октиллион", "октиллиона", "октиллионов"]],
        she: Some(["одна", "две"]), it: "одно", form: slavic, forms: 3,
        months: ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"],
        of_month: ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"],
        days: ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"], short_days: ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
        date: "dd.MM.yyyy", long: "d MMMM yyyy 'г.'", time: "HH:mm:ss", yes: "Да", no: "Нет", group: "\u{a0}", point: ",",
        since: "с {}", until: "по {}", year: "{y} г.", quarter: "{n} квартал {y} г.", half: "{n} полугодие {y} г.", nine: "9 месяцев {y} г.", month: "{M} {y} г.", several: "{M} - {M2} {y} г.", across: "{M} {y} г. - {M2} {Y} г.",
    },
    Lang {
        code: "uz", zero: "nol", minus: "minus",
        ones: ["", "bir", "ikki", "uç", "tört", "beş", "olti", "yetti", "sakkiz", "töqqiz", "ön", "ön bir", "ön ikki", "ön uç", "ön tört", "ön beş", "ön olti", "ön yetti", "ön sakkiz", "ön töqqiz"],
        tens: ["", "", "yigirma", "öttiz", "qirq", "ellik", "oltmiş", "yetmiş", "sakson", "töqson"], link: " ",
        hundreds: ["", "bir yuz", "ikki yuz", "uç yuz", "tört yuz", "beş yuz", "olti yuz", "yetti yuz", "sakkiz yuz", "töqqiz yuz"],
        powers: [[""; 3], ["ming"; 3], ["million"; 3], ["milliard"; 3], ["trillion"; 3], ["kvadrillion"; 3], ["kvintillion"; 3], ["sekstillion"; 3], ["septillion"; 3], ["oktillion"; 3]],
        she: None, it: "", form: same, forms: 1,
        months: ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"],
        of_month: ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"],
        days: ["duşanba", "seşanba", "çorşanba", "payşanba", "juma", "şanba", "yakşanba"], short_days: ["Du", "Se", "Ço", "Pa", "Ju", "Şa", "Ya"],
        date: "dd.MM.yyyy", long: "yyyy-'yil' d-MMMM", time: "HH:mm:ss", yes: "Ha", no: "Yöq", group: "\u{a0}", point: ",",
        since: "{} dan", until: "{} gaça", year: "{y}-yil", quarter: "{y}-yil {n}-çorak", half: "{y}-yil {n}-yarim yillik", nine: "{y}-yil 9 oyi", month: "{y}-yil {m}", several: "{y}-yil {m} - {m2}", across: "{y}-yil {m} - {Y}-yil {m2}",
    },
    Lang {
        code: "en", zero: "zero", minus: "minus",
        ones: ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"],
        tens: ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"], link: "-",
        hundreds: ["", "one hundred", "two hundred", "three hundred", "four hundred", "five hundred", "six hundred", "seven hundred", "eight hundred", "nine hundred"],
        powers: [[""; 3], ["thousand"; 3], ["million"; 3], ["billion"; 3], ["trillion"; 3], ["quadrillion"; 3], ["quintillion"; 3], ["sextillion"; 3], ["septillion"; 3], ["octillion"; 3]],
        she: None, it: "", form: two, forms: 2,
        months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        of_month: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        days: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"], short_days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        date: "M/d/yyyy", long: "MMMM d, yyyy", time: "h:mm:ss tt", yes: "Yes", no: "No", group: ",", point: ".",
        since: "from {}", until: "until {}", year: "{y}", quarter: "Q{n} {y}", half: "H{n} {y}", nine: "9 months of {y}", month: "{M} {y}", several: "{M} - {M2} {y}", across: "{M} {y} - {M2} {Y}",
    },
];
/// By a code such as `ru`, `ru_RU`, `uz-Latn`.
pub fn find(code: &str) -> Option<&'static Lang> { let c = code.trim().split(['_', '-']).next().unwrap_or("").to_lowercase(); LANGS.iter().find(|l| l.code == c) }
/// One of a language that has no table is shown in Russian, the language of the program itself.
pub fn of(code: &str) -> &'static Lang { find(code).unwrap_or(&LANGS[0]) }
/// The words between a number of a document and its date, in the order of `LANGS`.
pub const DATED: [&str; 3] = [" от ", ", ", " dated "];
/// How a document is called: `Заказ 000012 от 01.12.2026`.
pub fn document(code: &str, kind: &str, number: &str, date: &str) -> String {
    let between = DATED[LANGS.iter().position(|lang| lang.code == of(code).code).unwrap_or(0)];
    format!("{kind} {number}{between}{date}")
}
/// The same text without its date; one that is not a document stays as it is.
pub fn undated(text: &str) -> &str {
    let starts_date = |at: usize| text[at..].starts_with(|sign: char| sign.is_ascii_digit());
    DATED.iter().filter_map(|between| text.rfind(between).filter(|at| starts_date(at + between.len()))).max().map_or(text, |at| &text[..at])
}
pub fn russian() -> &'static Lang { &LANGS[0] }
/// `Л=ru_RU; ДП=Истина`: names in lower case and values without quotes.
fn options(format: &str) -> Vec<(String, String)> { format.split([';', ',']).filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_matches(['"', '\'']).to_lowercase())).collect() }
fn option<'a>(o: &'a [(String, String)], ru: &str, en: &str) -> Option<&'a str> { o.iter().find(|x| x.0 == ru || x.0 == en).map(|x| x.1.as_str()) }
fn yes(v: &str) -> bool { matches!(v, "истина" | "true" | "да" | "1") }
fn capital(t: &str) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

impl Lang {
    /// Which of the forms of a word goes with this number.
    pub fn form_of(&self, n: u128) -> usize { (self.form)(n) }
    /// A day in the window. In English its month is a word: beside dates of the base, `dd.MM.yyyy`, numbers would be read the other way round.
    pub fn day(&self, t: i64) -> String { value::date_text_in(t, if self.code == "en" { "MMM d, yyyy" } else { self.date }, self) }
    fn say(&self, mut n: u128, she: bool, it: bool) -> String {
        if n == 0 { return self.zero.into() }
        let (mut parts, mut p) = (vec![], 0);
        while n > 0 {
            let k = n % 1000;
            if k > 0 {
                let t = (k % 100) as usize;
                let (ten, one) = if t < 20 { (0, t) } else { (t / 10, t % 10) };
                let word = match (one, self.she) { (1 | 2, Some(w)) if p == 1 || p == 0 && she => w[one - 1], (1, _) if p == 0 && it => self.it, _ => self.ones[one] };
                let small = [self.tens[ten], word].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(self.link);
                let words = [self.hundreds[(k / 100) as usize].to_string(), small, self.powers[p][(self.form)(k)].to_string()];
                parts.push(words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
            }
            n /= 1000;
            p += 1;
        }
        parts.reverse();
        parts.join(" ")
    }
}
/// `ЧислоПрописью(Число, Формат, ПараметрыПредмета)`: options of the second parameter and the words of the third.
/// The words: the forms of the thing, its gender where the language has genders, the same of its part, and how many digits the part has.
pub fn in_words(n: Decimal, format: &str, of: &str, lang: &str) -> Result<String, String> {
    let opts = options(format);
    let on = |ru: &str, en: &str, d: bool| option(&opts, ru, en).map_or(d, yes);
    let lang = option(&opts, "л", "l").unwrap_or(lang);
    let (named, cents_named, cents_words) = (on("нп", "sn", true), on("нд", "fn", true), on("дп", "fs", false));
    let l = find(lang).ok_or_else(|| format!("ЧислоПрописью: язык «{lang}» пока не поддерживается, есть {}", LANGS.iter().map(|l| l.code).collect::<Vec<_>>().join(", ")))?;
    let of: Vec<&str> = of.split(',').map(str::trim).collect();
    let at = |i: usize| of.get(i).copied().unwrap_or("");
    let half = l.forms + l.she.is_some() as usize;
    let digits: u32 = match at(2 * half) { "" => 2, d => d.parse().ok().filter(|d| *d <= 4).ok_or("ЧислоПрописью: неверное число знаков дробной части")? };
    let r = value::round(n.abs(), digits as i32);
    let whole = r.trunc().to_u128().ok_or("ЧислоПрописью: слишком большое число")?;
    let part = ((r - r.trunc()) * Decimal::from(10u32.pow(digits))).to_u128().unwrap_or(0);
    let gender = |t: &str| (t.eq_ignore_ascii_case("f") || t == "ж", t.eq_ignore_ascii_case("n") || t == "с");
    let one = |n: u128, from: usize| { let g = if l.she.is_some() { gender(at(from + l.forms)) } else { (false, false) }; (l.say(n, g.0, g.1), at(from + (l.form)(n))) };
    let mut out: Vec<String> = vec![];
    if n.is_sign_negative() && !r.is_zero() { out.push(l.minus.into()) }
    let (words, name) = one(whole, 0);
    out.push(words);
    if named { out.push(name.into()) }
    if digits > 0 {
        let (words, name) = one(part, half);
        out.push(if cents_words { words } else { format!("{part:0w$}", w = digits as usize) });
        if cents_named { out.push(name.into()) }
    }
    out.retain(|w| !w.is_empty());
    Ok(capital(&out.join(" ")))
}
/// `ПредставлениеПериода(Начало, Конец, Формат)`: a whole period by its name, another one by its dates. `Л` is the language; with `ФП=Истина` the last day belongs to the period whole.
pub fn period(from: i64, to: i64, format: &str, lang: &str) -> String {
    let opts = options(format);
    let l = of(option(&opts, "л", "l").unwrap_or(lang));
    let to = if to != 0 && option(&opts, "фп", "fp").is_some_and(yes) { value::next_period(to, "день").map_or(to, |x| x - 1) } else { to };
    let day = |d: i64| value::date_text_in(d, l.date, l);
    if from == 0 && to == 0 { return String::new() }
    if from == 0 { return l.until.replace("{}", &day(to)) }
    if to == 0 { return l.since.replace("{}", &day(from)) }
    let is = |p: &str| value::trunc(from, p) == Some(from) && value::next_period(from, p).is_some_and(|x| x - 1 == to);
    let (y, m, ..) = split_date(from);
    let (y2, m2, d2, ..) = split_date(to);
    let put = |t: &str, n: i64| {
        let (a, b) = (l.months[m as usize - 1], l.months[m2 as usize - 1]);
        t.replace("{y}", &y.to_string()).replace("{Y}", &y2.to_string()).replace("{n}", &n.to_string()).replace("{m}", a).replace("{m2}", b).replace("{M}", &capital(a)).replace("{M2}", &capital(b))
    };
    let months = value::trunc(from, "месяц") == Some(from) && to.rem_euclid(86400) == 86399 && d2 == value::days_in_month(y2, m2);
    if is("год") { put(l.year, 0) }
    else if is("квартал") { put(l.quarter, (m + 2) / 3) }
    else if is("месяц") { put(l.month, 0) }
    else if is("день") { value::date_text_in(from, l.long, l) }
    else if months && y == y2 && m2 - m == 5 && (m == 1 || m == 7) { put(l.half, if m == 1 { 1 } else { 2 }) }
    else if months && y == y2 && (m, m2) == (1, 9) { put(l.nine, 0) }
    else if months && from < to { put(if y == y2 { l.several } else { l.across }, 0) }
    else { format!("{} - {}", day(from), day(to)) }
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
        assert_eq!(w("1", "", "яблоко, яблока, яблок, с,,,,,0"), "Одно яблоко");
        // ours: the thing, its part, digits
        assert_eq!(w("129001.50", "Л=uz_UZ", "söm, tiyin, 2"), "Bir yuz yigirma töqqiz ming bir söm 50 tiyin");
        assert_eq!(w("315.03", "Л=uz; ДП=Истина", "söm, tiyin, 2"), "Uç yuz ön beş söm uç tiyin");
        assert_eq!(w("80", "Л=uz; НД=Ложь", "söm,,0"), "Sakson söm");
        const USD: &str = "dollar, dollars, cent, cents, 2";
        assert_eq!(w("1457.25", "Л=en_US; ДП=Истина", USD), "One thousand four hundred fifty-seven dollars twenty-five cents");
        assert_eq!(w("1.01", "L=en", USD), "One dollar 01 cent");
        assert_eq!(w("-2000013", "Л=en; ДП=True", USD), "Minus two million thirteen dollars zero cents");
        assert!(in_words(Decimal::ONE, "Л=fr_FR", "", "ru").unwrap_err().contains("ru, uz, en"));
        assert!(in_words(Decimal::ONE, "", "а,,,,,,,,9", "ru").is_err());
        assert_eq!(w("79228162514264337593543950335", "НД=Ложь;НП=Ложь", ",,,,,,,,0").split(' ').next(), Some("Семьдесят"));
    }
    #[test]
    fn periods_by_name() {
        let p = |a: (i64, i64, i64), b: (i64, i64, i64), l: &str| period(value::make_date(a.0, a.1, a.2, 0, 0, 0), value::make_date(b.0, b.1, b.2, 23, 59, 59), "", l);
        for (a, b, ru, uz, en) in [
            ((2025, 1, 1), (2025, 12, 31), "2025 г.", "2025-yil", "2025"), ((2025, 4, 1), (2025, 6, 30), "2 квартал 2025 г.", "2025-yil 2-çorak", "Q2 2025"),
            ((2025, 7, 1), (2025, 12, 31), "2 полугодие 2025 г.", "2025-yil 2-yarim yillik", "H2 2025"), ((2024, 2, 1), (2024, 2, 29), "Февраль 2024 г.", "2024-yil fevral", "February 2024"),
            ((2025, 1, 1), (2025, 9, 30), "9 месяцев 2025 г.", "2025-yil 9 oyi", "9 months of 2025"), ((2025, 2, 1), (2025, 3, 31), "Февраль - Март 2025 г.", "2025-yil fevral - mart", "February - March 2025"),
            ((2025, 12, 1), (2026, 1, 31), "Декабрь 2025 г. - Январь 2026 г.", "2025-yil dekabr - 2026-yil yanvar", "December 2025 - January 2026"),
            ((2025, 5, 9), (2025, 5, 9), "9 мая 2025 г.", "2025-yil 9-may", "May 9, 2025"), ((2025, 5, 9), (2025, 6, 1), "09.05.2025 - 01.06.2025", "09.05.2025 - 01.06.2025", "5/9/2025 - 6/1/2025"),
        ] { assert_eq!([p(a, b, "ru"), p(a, b, "uz"), p(a, b, "en")], [ru, uz, en]) }
        let (a, b) = (value::make_date(2025, 1, 1, 0, 0, 0), value::make_date(2025, 1, 31, 0, 0, 0));
        assert_eq!([period(a, b, "", "ru"), period(a, b, "ФП = Истина", "ru"), period(a, b, "Л=uz; ФП=Истина", "ru")], ["01.01.2025 - 31.01.2025", "Январь 2025 г.", "2025-yil yanvar"]);
        assert_eq!([period(0, b, "", "uz"), period(a, 0, "", "ru"), period(0, 0, "", "ru")], ["31.01.2025 gaça", "с 01.01.2025", ""]);
        // the end before the beginning is still shown
        assert_eq!(period(b, a, "", "ru"), "31.01.2025 - 01.01.2025");
    }
}
