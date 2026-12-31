//! The search of the reference: by a name or a part of it, then by the meaning in any of the three languages.
use super::own::Told;
use crate::call::{self, BOOK};
use registr::docs::refs::Three;
use std::sync::LazyLock;

/// A card, or a place of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot { /** An entry of the reference and its member. */ Entry { n: usize, member: Option<usize> }, /** A method of the configuration. */ Own { file: usize, name: String } }
/// A thing that may be found. `names`: Russian, English, with the object before a dot.
pub struct Item { pub spot: Spot, /** What is written under a method of the configuration. */ pub brief: String, names: Vec<String>, words: Vec<Word> }
/// A word of a description; the first `stem` bytes of it do not change, `heavy`: of the short description.
struct Word { text: String, stem: usize, heavy: bool }

/// Small letters; both spellings of Uzbek become one: `ş` and `sh`, `ö` and `o'`.
pub fn fold(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        match c {
            'ş' => out += "sh",
            'ç' => out += "ch",
            'ö' => out.push('o'),
            'ğ' => out.push('g'),
            'ё' => out.push('е'),
            '\'' | '’' | '‘' | 'ʻ' | 'ʼ' | '`' => {}
            _ => out.push(c),
        }
    }
    out
}

const ENDS: [&str; 82] = [
    "larining", "larini", "larning", "lardagi", "uvchi", "iladi", "larga", "larni", "lardan", "larda", "ydigan", "adigan", "lari", "ning", "dagi", "digan", "moq", "dan", "lar", "ish", "adi", "ydi", "gan", "ni", "ga", "da", "si",
    "ывает", "ивает", "ывать", "ивать", "ться", "ется", "ится", "ить", "ать", "ять", "еть", "уть", "ает", "яет", "ует", "ами", "ями", "ого", "его", "ому", "ему", "ыми", "ими", "ит", "ет", "ют", "ых", "их", "ов", "ев", "ей", "ой", "ый", "ий", "ая", "ое", "ые", "ам", "ям", "ах", "ях", "ом", "ем", "ы", "и", "а", "я", "о", "е", "у", "ю", "ь",
    "ing", "es", "s",
];
/// How many bytes of a word stay when its ending is taken away.
fn stem(w: &str) -> usize { ENDS.iter().filter(|e| **e != "s" || !w.ends_with("ss")).filter_map(|e| w.strip_suffix(e)).filter(|s| s.chars().count() >= 3).map(str::len).min().unwrap_or(w.len()) }
fn words(t: &str, heavy: bool, out: &mut Vec<Word>) {
    for w in fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1) { out.push(Word { text: w.into(), stem: stem(w), heavy }) }
}

impl Item {
    /// A method of a common module.
    pub fn own(file: usize, module: &str, name: &str, told: &Told) -> Self {
        let mut all = vec![];
        words(&told.text, true, &mut all);
        for a in &told.args { words(&a.text, false, &mut all) }
        if let Some((_, t)) = &told.result { words(t, false, &mut all) }
        let brief = told.text.split(['\n']).next().unwrap_or_default().chars().take(160).collect();
        Self { spot: Spot::Own { file, name: name.into() }, brief, names: vec![fold(name), fold(&format!("{module}.{name}"))], words: all }
    }
}

/// Everything of the reference itself.
pub static PLATFORM: LazyLock<Vec<Item>> = LazyLock::new(|| {
    let mut out = vec![];
    let say = |t: &Three, heavy, all: &mut Vec<Word>| t.iter().for_each(|t| words(t, heavy, all));
    for (n, (_, e)) in BOOK.iter().enumerate() {
        let mut all = vec![];
        say(&e.text, true, &mut all);
        for p in &e.params { say(&p.text, false, &mut all) }
        for t in e.tips.iter().chain(&e.diffs) { say(t, false, &mut all) }
        out.push(Item { spot: Spot::Entry { n, member: None }, brief: String::new(), names: vec![fold(e.ru), fold(e.en)], words: all });

        for (k, m) in e.members.iter().enumerate() {
            let mut all = vec![];
            say(&m.text, true, &mut all);
            let names = vec![fold(m.name), fold(m.en), fold(&format!("{}.{}", e.ru, m.name)), fold(&format!("{}.{}", e.en, m.en))];
            out.push(Item { spot: Spot::Entry { n, member: Some(k) }, brief: String::new(), names, words: all });
        }
    }
    out
});

/// How well a thing fits, the smaller the better; a name goes before the meaning.
fn rank(i: &Item, whole: &str, parts: &[(String, usize)]) -> Option<(usize, usize, usize)> {
    let size = i.names[0].chars().count();
    if i.names.iter().any(|n| n == whole) { return Some((0, 0, size)) }
    if i.names.iter().any(|n| n.starts_with(whole)) { return Some((1, 0, size)) }
    if i.names.iter().any(|n| n.contains(whole)) { return Some((2, 0, size)) }

    let mut good = 0;
    for (text, stem) in parts {
        let by_name = if i.names[..2.min(i.names.len())].iter().any(|n| n.contains(&text[..*stem])) { 5 } else { 0 };
        let by_words = i.words.iter().filter(|w| w.text.starts_with(&text[..*stem])).map(|w| 1 + 2 * usize::from(w.heavy) + usize::from(w.stem == *stem || w.text == *text)).max().unwrap_or(0);
        if by_name + by_words == 0 { return None }
        good += by_name + by_words;
    }
    Some((3, 100 - good.min(100), i.words.len()))
}

/// The best things for a query. A dot before a name asks for methods with this very name: `.Добавить`.
pub fn find(query: &str, own: &[Item], most: usize) -> Vec<Spot> {
    let whole = fold(query.trim());
    let all = || PLATFORM.iter().chain(own);
    if let Some(name) = whole.strip_prefix('.') {
        let methods = || all().filter(|i| !matches!(i.spot, Spot::Entry { member: None, .. }));
        let exact: Vec<_> = methods().filter(|i| i.names.iter().any(|n| n == name)).take(most).map(|i| i.spot.clone()).collect();
        if !exact.is_empty() || name.is_empty() { return exact }
        return methods().filter(|i| i.names.iter().any(|n| n.starts_with(name))).take(most).map(|i| i.spot.clone()).collect()
    }
    let parts: Vec<(String, usize)> = whole.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).map(|w| (w.to_string(), stem(w))).collect();
    if whole.is_empty() { return vec![] }

    let mut hits: Vec<_> = all().filter_map(|i| Some((rank(i, &whole, &parts).filter(|r| r.0 < 3 || !parts.is_empty())?, i))).collect();
    // a function before a method, the platform before the configuration
    hits.sort_by_key(|(r, i)| (r.0, r.1, match i.spot { Spot::Entry { member: None, .. } => 0, Spot::Entry { .. } => 1, Spot::Own { .. } => 2 }, r.2));
    hits.into_iter().take(most).map(|(_, i)| i.spot.clone()).collect()
}

/// The name of a thing as a person writes it.
pub fn name(spot: &Spot, module: impl Fn(usize) -> String) -> String {
    match spot {
        Spot::Entry { n, member: None } => call::BOOK[*n].1.ru.into(),
        Spot::Entry { n, member: Some(m) } => { let e = call::BOOK[*n].1; format!("{}.{}", e.ru, e.members[*m].name) }
        Spot::Own { file, name } => format!("{}.{name}", module(*file)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn found(q: &str) -> Vec<String> { find(q, &[], 8).iter().map(|s| name(s, |_| String::new())).collect() }
    #[test]
    fn a_name_goes_first() {
        assert_eq!(found("стрразделить")[0], "СтрРазделить");
        assert_eq!(found("STRSPL")[0], "СтрРазделить");
        assert_eq!(found("Массив")[0], "Массив");
        assert!(found("разделить")[..3].contains(&"СтрРазделить".to_string()), "{:?}", found("разделить"));
        assert_eq!(found("таблицазначений.свер")[0], "ТаблицаЗначений.Свернуть");
    }
    #[test]
    fn the_meaning_in_three_languages() {
        for q in ["satrni böliş", "satrni bo'lish", "satrni bo‘lish", "делить строку на части", "cut a string into parts"] { assert_eq!(found(q)[0], "СтрРазделить", "{q}: {:?}", found(q)) }
        for q in ["özgartirib bölmaydigan massiv", "o'zgartirib bo'lmaydigan massiv", "массив нельзя изменить"] { assert_eq!(found(q)[0], "ФиксированныйМассив", "{q}: {:?}", found(q)) }
        assert!(found("жвачка для кота").is_empty());
    }
    #[test]
    fn a_word_that_is_not_finished_yet() {
        let v = found("mass");
        assert!(v[..3].iter().all(|x| !x.contains("Маск")), "{v:?}");
    }
    #[test]
    fn methods_by_a_dot() {
        let v = found(".Свернуть");
        assert!(v.contains(&"ТаблицаЗначений.Свернуть".to_string()) && v.iter().all(|x| x.ends_with(".Свернуть")), "{v:?}");
    }
    #[test]
    fn methods_of_the_configuration_come_too() {
        let told = Told { text: "Собирает адрес склада".into(), ..Told::default() };
        let own = [Item::own(3, "Склад", "АдресСклада", &told)];
        let spot = Spot::Own { file: 3, name: "АдресСклада".into() };
        assert_eq!(find("собирает адреса складов", &own, 5)[0], spot);
        assert_eq!(find("склад.адрес", &own, 5), [spot]);
    }
}
