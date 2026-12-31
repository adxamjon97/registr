//! Names of objects that a text says: `Catalog.Склады` and `cfg:CatalogRef.Склады` in XML, `Справочники.Склады` and `Документ.Склады` in code and in queries, `Модуль.` of a common module.
use crate::compare::folders;
use crate::meta::Kind;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

/// The tag of an object and its name in lower case.
pub(crate) type Name = (&'static str, String);
/// Words before the point, in lower case, and what they are of.
static WORDS: LazyLock<HashMap<String, Vec<&'static str>>> = LazyLock::new(|| {
    let mut m: HashMap<String, Vec<&'static str>> = HashMap::new();
    let mut add = |word: String, tag| m.entry(word).or_default().push(tag);
    for (folder, ru, tag) in folders() {
        let (ru, en) = (ru.to_lowercase(), tag.to_lowercase());
        for (r, e) in [("", ""), ("ссылка", "ref"), ("объект", "object"), ("менеджер", "manager"), ("выборка", "selection"), ("список", "list"), ("наборзаписей", "recordset"), ("запись", "record"), ("менеджерзаписи", "recordmanager"), ("ключзаписи", "recordkey"), ("менеджерзначения", "valuemanager"), ("ключзначения", "valuekey"), ("табличнаячасть", "tabularsection"), ("табличнаячастьстрока", "tabularsectionrow")] { add(format!("{ru}{r}"), tag); add(format!("{en}{e}"), tag) }
        add(folder.to_lowercase(), tag);
    }
    for k in Kind::ALL {
        add(k.plural().into(), k.tag());
        if k.register() { ["движения", "registerrecords"].iter().for_each(|w| add(w.to_string(), k.tag())) }
    }
    crate::metadata::OTHERS.iter().for_each(|o| add(o.3.into(), o.2));
    m
});
fn letter(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn before(t: &str) -> &str { let n: usize = t.chars().rev().take_while(|c| letter(*c)).map(char::len_utf8).sum(); &t[t.len() - n..] }
fn after(t: &str) -> &str { let n: usize = t.chars().take_while(|c| letter(*c)).map(char::len_utf8).sum(); &t[..n] }

/// Those of `lost` that a text names. `code`: it is a module, remarks of it do not count.
pub(crate) fn said(t: &str, code: bool, lost: &HashSet<Name>) -> BTreeSet<Name> {
    let mut out = BTreeSet::new();
    if lost.is_empty() { return out }
    let names: HashSet<&str> = lost.iter().map(|x| x.1.as_str()).collect();
    for (at, _) in t.match_indices('.') {
        let (a, b) = (before(&t[..at]), after(&t[at + 1..]));
        if a.is_empty() || t[..at - a.len()].ends_with('.') { continue }
        let mut found = vec![];
        let low = b.to_lowercase();
        if names.contains(low.as_str()) { for tag in WORDS.get(&a.to_lowercase()).into_iter().flatten() { found.push((*tag, low.clone())) } }
        if code { let low = a.to_lowercase(); if names.contains(low.as_str()) { found.push(("CommonModule", low)) } }
        found.retain(|x| lost.contains(x));
        if found.is_empty() || code && t[..at].rsplit('\n').next().unwrap_or("").trim_start().starts_with("//") { continue }
        out.extend(found);
    }
    out
}
/// Whether a whole path of metadata, `Catalog.Товары.Attribute.Цена`, stands in a text.
pub(crate) fn path(t: &str, path: &str) -> bool { places(t, path).next().is_some() }
pub(crate) fn places<'a>(t: &'a str, path: &'a str) -> impl Iterator<Item = usize> + 'a { t.match_indices(path).map(|x| x.0).filter(move |i| !t[i + path.len()..].starts_with(letter) && !t[..*i].ends_with(|c| letter(c) || c == '.')) }

#[cfg(test)]
mod tests {
    use super::*;
    fn found(t: &str, code: bool) -> Vec<String> {
        let lost = [("Catalog", "склады"), ("CommonModule", "касса"), ("AccumulationRegister", "остатки"), ("SessionParameter", "дата")].map(|x| (x.0, x.1.to_string())).into();
        said(t, code, &lost).into_iter().map(|x| format!("{}.{}", x.0, x.1)).collect()
    }
    #[test]
    fn names_are_found_in_xml() { assert_eq!(found("<v8:Type>cfg:CatalogRef.Склады</v8:Type><Item>Document.Заказ.Form.Склады</Item><Handler>CommonModule.Касса.Закрыть</Handler>", false), ["Catalog.склады", "CommonModule.касса"]) }
    #[test]
    fn names_are_found_in_code() {
        let t = "// Справочники.Склады\nКасса.Закрыть(ПараметрыСеанса.Дата);\nДвижения.Остатки.Записывать = Истина;\nОбъект.Касса.Имя = 1;";
        assert_eq!(found(t, true), ["AccumulationRegister.остатки", "CommonModule.касса", "SessionParameter.дата"]);
    }
    #[test]
    fn a_part_of_a_word_is_not_the_name() { assert_eq!((found("Справочники.СкладыЯчейки", true).len(), path("Catalog.Товары.Attribute.ЦенаСтарая", "Catalog.Товары.Attribute.Цена")), (0, false)) }
}
