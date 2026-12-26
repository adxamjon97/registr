//! `СтрокаСЧислом`: a text with a number in it, in the form the language wants: «1 день», «2 дня», «5 дней». Categories are those of Unicode CLDR.
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;

/// Places of the forms in the text: `;один;два;мало;много;прочее` after the one of zero.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Zero, One, Two, Few, Many, Other }
use Form::*;

/// `ordinal`: `Порядковое`, «1-й».
pub fn form(lang: &str, n: Decimal, ordinal: bool) -> Form {
    let whole = n.is_integer();
    let n = n.abs();
    let i = n.trunc().to_u128().unwrap_or(0);
    let (d, c) = (i % 10, i % 100);
    let code = lang.split(['_', '-']).next().unwrap_or("").to_lowercase();
    if ordinal {
        return match code.as_str() {
            "en" if whole => match (d, c) { (1, c) if c != 11 => One, (2, c) if c != 12 => Two, (3, c) if c != 13 => Few, _ => Other },
            "uk" if whole && d == 3 && c != 13 => Few,
            "fr" | "hy" | "ro" | "vi" if i == 1 && whole => One,
            "it" if whole && matches!(i, 8 | 11 | 80 | 800) => Many,
            "kk" if whole && (matches!(d, 6 | 9) || d == 0 && i != 0) => Many,
            _ => Other,
        };
    }
    match code.as_str() {
        "ru" | "uk" | "be" => if !whole { Other } else { match (d, c) { (1, c) if c != 11 => One, (2..=4, c) if !(12..=14).contains(&c) => Few, _ => Many } },
        "pl" => if !whole { Other } else { match (d, c) { _ if i == 1 => One, (2..=4, c) if !(12..=14).contains(&c) => Few, _ => Many } },
        "cs" | "sk" => if !whole { Many } else { match i { 1 => One, 2..=4 => Few, _ => Other } },
        "lt" => if !whole { Many } else { match (d, c) { (1, c) if !(11..=19).contains(&c) => One, (2..=9, c) if !(11..=19).contains(&c) => Few, _ => Other } },
        "lv" => if !whole { Other } else { match (d, c) { (0, _) | (_, 11..=19) => Zero, (1, _) => One, _ => Other } },
        "ar" => if !whole { Other } else { match (i, c) { (0, _) => Zero, (1, _) => One, (2, _) => Two, (_, 3..=10) => Few, (_, 11..=99) => Many, _ => Other } },
        "ro" => if !whole || i == 0 || i != 1 && (1..=19).contains(&c) { Few } else if i == 1 { One } else { Other },
        "fr" | "hy" => if i < 2 { One } else { Other },
        "zh" | "ja" | "ko" | "vi" | "th" | "id" => Other,
        "en" | "de" | "it" | "et" | "fi" | "nl" | "sv" => if whole && i == 1 { One } else { Other },
        // Turkic languages and others: one thing and the rest, if the text has two forms
        _ => if whole && i == 1 { One } else { Other },
    }
}
/// `template`: six forms with `;` between them; `shown`: the number as it will stand in place of `%1`.
pub fn text(template: &str, lang: &str, n: Decimal, ordinal: bool, shown: &str) -> String {
    let forms: Vec<&str> = template.split(';').collect();
    let at = |f: Form| forms.get(f as usize).copied().filter(|t| !t.is_empty());
    let f = form(lang, n, ordinal);
    // a form that is not given: the common one, else whatever there is
    let t = (if n.is_zero() { at(Zero) } else { None }).or_else(|| at(f)).or_else(|| at(Other)).or_else(|| forms.iter().copied().rfind(|t| !t.is_empty())).unwrap_or("");
    t.replace("%1", shown)
}
#[test]
fn forms_of_numbers() {
    let f = |l: &str, n: &str| form(l, n.parse().unwrap(), false);
    assert_eq!(["1", "2", "5", "11", "12", "21", "104", "111", "0", "0.5"].map(|n| f("ru", n)), [One, Few, Many, Many, Many, One, Few, Many, Many, Other]);
    assert_eq!(["1", "2", "0", "21", "1.5"].map(|n| f("en_US", n)), [One, Other, Other, Other, Other]);
    assert_eq!(["1", "2", "3", "11", "22", "103", "4"].map(|n| form("en", n.parse().unwrap(), true)), [One, Two, Few, Other, Two, Few, Other]);
    let t = ";остался %1 день;;осталось %1 дня;осталось %1 дней;осталось %1 дня";
    assert_eq!(text(t, "ru", 21.into(), false, "21"), "остался 21 день");
    assert_eq!(text(t, "ru", "0.5".parse().unwrap(), false, "0,5"), "осталось 0,5 дня");
    assert_eq!(text(";%1 day;;;;%1 days", "en", 0.into(), false, "0"), "0 days");
}

impl crate::interp::Interp {
    pub(crate) fn plural_call(&self, low: &str, a: &[crate::value::Value]) -> Option<crate::interp::Res> {
        use crate::jobs::{given, need};
        use crate::value::Value;
        if !matches!(low, "строкасчислом" | "stringwithnumber") { return None }
        Some((|| {
            let Value::Num(n) = need(a, 1)? else { return Err("Неверный тип параметра: нужно число".into()) };
            let ordinal = matches!(given(a, 2), Some(Value::Sys(k, v)) if &**k == "ВидЧисловогоЗначения" && &**v == "Порядковое");
            let how = given(a, 3).map_or(Ok(String::new()), |v| self.text(v))?;
            let lang = how.split(';').find_map(|p| { let (k, v) = p.split_once('=')?; matches!(&*k.trim().to_lowercase(), "l" | "л").then(|| v.trim().trim_matches(['"', '\'']).to_string()) }).unwrap_or_else(|| self.lang());
            // a zero is shown, unless the format says something else
            let shown = if n.is_zero() && !how.contains('=') { "0".into() } else { match self.format(need(a, 1)?, &how)?.text() { t if t.is_empty() && n.is_zero() => "0".into(), t => t } };
            Ok(Value::str(&text(&self.text(need(a, 0)?)?, &lang, *n, ordinal, &shown)))
        })())
    }
}
