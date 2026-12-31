//! Two versions of a module made into one. With their common ancestor it is done line by line, without it method by method.
//! What both sides have changed is a dispute: a person settles it, nothing is guessed.
use crate::lines::{changes, Part};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Whose text is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick { Own, Other }
/// A place that both have changed. `title`: the method it is in, empty outside of methods.
#[derive(Clone, Debug, PartialEq)]
pub struct Dispute { pub title: String, pub own: Vec<String>, pub other: Vec<String> }
#[derive(Clone, Debug, PartialEq)]
pub enum Piece { Ready { lines: Vec<String> }, Open { dispute: Dispute } }
/// The common text, piece by piece.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joined { pub pieces: Vec<Piece> }

impl Joined {
    pub fn disputes(&self) -> impl Iterator<Item = &Dispute> { self.pieces.iter().filter_map(|p| match p { Piece::Open { dispute } => Some(dispute), _ => None }) }
    /// The whole text; `None`: a dispute is not settled.
    pub fn text(&self, settled: impl Fn(usize) -> Option<Pick>) -> Option<String> {
        let (mut out, mut n): (Vec<&str>, _) = (vec![], 0);
        for p in &self.pieces {
            let lines = match p {
                Piece::Ready { lines } => lines,
                Piece::Open { dispute } => { n += 1; match settled(n - 1)? { Pick::Own => &dispute.own, Pick::Other => &dispute.other } }
            };
            out.extend(lines.iter().map(String::as_str));
        }
        Some(out.join("\n"))
    }
    fn say(&mut self, more: &[&str]) {
        let more = more.iter().map(|x| x.to_string());
        match self.pieces.last_mut() { Some(Piece::Ready { lines }) => lines.extend(more), _ => { let lines: Vec<String> = more.collect(); if !lines.is_empty() { self.pieces.push(Piece::Ready { lines }) } } }
    }
    fn ask(&mut self, title: String, own: &[&str], other: &[&str]) {
        let all = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
        self.pieces.push(Piece::Open { dispute: Dispute { title, own: all(own), other: all(other) } });
    }
    fn last(&self) -> Option<&str> { match self.pieces.last()? { Piece::Ready { lines } => lines.last(), Piece::Open { dispute } => dispute.own.last() }.map(String::as_str) }
}

/// Joins by the common ancestor of both.
pub fn three(base: &str, own: &str, other: &str) -> Joined {
    fn split(t: &str) -> Vec<&str> { t.split('\n').collect() }
    /// The lines that stand in one version for the lines `at` of the ancestor. `shift`: how far this version has gone ahead of it before.
    fn version(parts: &[Part], at: &Range<usize>, shift: isize) -> Range<usize> {
        let (Some(first), Some(last)) = (parts.first(), parts.last()) else { return (at.start as isize + shift) as usize..(at.end as isize + shift) as usize };
        first.new.start - (first.old.start - at.start)..last.new.end + (at.end - last.old.end)
    }
    let (base, own, other) = (split(base), split(own), split(other));
    let (a, b) = (changes(&base, &own), changes(&base, &other));

    let (mut out, mut at, mut i, mut k) = (Joined::default(), 0, 0, 0);
    let (mut ahead_a, mut ahead_b) = (0isize, 0isize);
    while i < a.len() || k < b.len() {
        let start = a.get(i).map_or(usize::MAX, |p| p.old.start).min(b.get(k).map_or(usize::MAX, |p| p.old.start));
        let (mut end, i0, k0) = (start, i, k);
        // parts of both that touch each other are one place
        loop {
            if let Some(p) = a.get(i).filter(|p| p.old.start <= end) { end = end.max(p.old.end); i += 1; continue }
            if let Some(p) = b.get(k).filter(|p| p.old.start <= end) { end = end.max(p.old.end); k += 1; continue }
            break
        }
        out.say(&base[at..start]);
        let (mine, theirs) = (version(&a[i0..i], &(start..end), ahead_a), version(&b[k0..k], &(start..end), ahead_b));
        let (x, y) = (&own[mine.clone()], &other[theirs.clone()]);
        match () {
            _ if k0 == k || x == y => out.say(x),
            _ if i0 == i => out.say(y),
            _ if start == end && apart(x, y) => {
                out.say(x);
                if x.last().is_some_and(|l| ends(l)) && y.first().is_some_and(|l| !l.trim().is_empty()) { out.say(&[""]) }
                out.say(y);
            }
            _ => out.ask(method_at(&own, mine.start), x, y),
        }
        (ahead_a, ahead_b) = (mine.end as isize - end as isize, theirs.end as isize - end as isize);
        at = end;
    }
    out.say(&base[at..]);
    out
}
/// Whether both have only added whole methods here, each its own: then there is room for all of them.
fn apart(own: &[&str], other: &[&str]) -> bool {
    let (own, other) = (own.join("\n"), other.join("\n"));
    let (a, b) = (units(&own), units(&other));
    // the last lines may be the directive of the method that follows, the same in both
    let cut = |v: &[Unit]| v.iter().rposition(Unit::method).filter(|n| v[*n].lines.last().is_some_and(|l| ends(l))).map(|n| n + 1);
    let (Some(x), Some(y)) = (cut(&a), cut(&b)) else { return false };
    let tail = |v: &[Unit]| -> Vec<String> { v.iter().filter(|u| !u.blank()).map(|u| u.key.clone()).collect() };
    let whole = |v: &[Unit]| v.iter().all(|u| u.method() || u.blank());
    let names: HashSet<&str> = a[..x].iter().filter(|u| u.method()).map(|u| u.key.as_str()).collect();
    whole(&a[..x]) && whole(&b[..y]) && tail(&a[x..]) == tail(&b[y..]) && !b[..y].iter().any(|u| names.contains(u.key.as_str()))
}
/// The name of the method a line is in.
pub fn method_at(lines: &[&str], line: usize) -> String {
    for l in lines[..(line + 1).min(lines.len())].iter().rev() {
        if let Some(n) = header(l) { return n }
        if ends(l) && !std::ptr::eq(*l, lines[line.min(lines.len() - 1)]) { break }
    }
    String::new()
}

/// `Функция Сумма(Строка) Экспорт` gives `Сумма`.
fn header(line: &str) -> Option<String> {
    let mut t = line.trim_start();
    // a directive may stand on the same line
    while t.starts_with('&') { t = t[t.find([' ', '\t'])?..].trim_start() }
    let mut words = t.splitn(2, [' ', '\t']);
    let mut word = words.next()?.to_lowercase();
    let mut rest = words.next()?.trim_start();
    if word == "асинх" || word == "async" { let (w, r) = rest.split_once([' ', '\t'])?; (word, rest) = (w.to_lowercase(), r.trim_start()) }
    if !matches!(word.as_str(), "процедура" | "функция" | "procedure" | "function" | "amal" | "funksiya") { return None }
    let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    Some(name).filter(|n| !n.is_empty())
}
fn ends(line: &str) -> bool {
    let word: String = line.trim_start().chars().take_while(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
    matches!(word.as_str(), "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom")
}
/// A method with what is said above it, or a line outside of methods: then the name is empty.
struct Unit<'a> { name: String, key: String, lines: Vec<&'a str> }
impl Unit<'_> {
    fn method(&self) -> bool { !self.name.is_empty() }
    fn blank(&self) -> bool { !self.method() && self.key.is_empty() }
    fn like(&self, other: &Unit) -> bool { self.lines.iter().map(|x| x.trim_end()).eq(other.lines.iter().map(|x| x.trim_end())) }
}
fn units(t: &str) -> Vec<Unit<'_>> {
    let mut out: Vec<Unit> = vec![];
    let mut inside = false;
    for l in t.split('\n') {
        if inside { if let Some(u) = out.last_mut() { u.lines.push(l) } inside = !ends(l); continue }
        let Some(name) = header(l) else { out.push(Unit { name: String::new(), key: l.trim_end().into(), lines: vec![l] }); continue };
        // remarks and directives above a method belong to it
        let above = out.iter().rev().take_while(|u| !u.method() && (u.key.trim_start().starts_with("//") || u.key.trim_start().starts_with('&'))).count();
        let from = out.len() - above;
        let lines = out.drain(from..).flat_map(|u| u.lines).chain([l]).collect();
        out.push(Unit { key: format!("\u{1}{}", name.to_lowercase()), name, lines });
        inside = true;
    }
    out
}
/// Joins without an ancestor: a method that only one side has is kept or added, one that differs is a dispute.
pub fn methods(own: &str, other: &str) -> Joined {
    let (a, b) = (units(own), units(other));
    let mut out = Joined::default();
    // the same name twice, under `#Если` or by mistake: methods cannot be told apart
    let twice = |v: &[Unit]| { let mut seen = HashSet::new(); v.iter().any(|u| u.method() && !seen.insert(u.key.clone())) };
    if twice(&a) || twice(&b) {
        let (x, y): (Vec<&str>, Vec<&str>) = (own.split('\n').collect(), other.split('\n').collect());
        if x == y { out.say(&x) } else { out.ask(String::new(), &x, &y) }
        return out
    }
    let (in_a, in_b): (HashSet<&str>, HashMap<&str, usize>) = (a.iter().filter(|u| u.method()).map(|u| u.key.as_str()).collect(), b.iter().enumerate().filter(|u| u.1.method()).map(|(n, u)| (u.key.as_str(), n)).collect());
    let one = |out: &mut Joined, u: &Unit| match in_b.get(u.key.as_str()).map(|n| &b[*n]).filter(|_| u.method()) { Some(o) if !u.like(o) => out.ask(u.name.clone(), &u.lines, &o.lines), _ => out.say(&u.lines) };
    let keys = |v: &[Unit]| -> Vec<String> { v.iter().map(|u| u.key.clone()).collect() };
    let (keys_a, keys_b) = (keys(&a), keys(&b));
    let (keys_a, keys_b): (Vec<&str>, Vec<&str>) = (keys_a.iter().map(String::as_str).collect(), keys_b.iter().map(String::as_str).collect());

    let mut at = 0;
    for p in changes(&keys_a, &keys_b).into_iter().chain([Part { old: a.len()..a.len(), new: b.len()..b.len() }]) {
        a[at..p.old.start].iter().for_each(|u| one(&mut out, u));
        at = p.old.end;
        let olds = &a[p.old.clone()];
        // a method that stands at another place of our module is met there
        let news: Vec<&Unit> = b[p.new.clone()].iter().filter(|u| !in_a.contains(u.key.as_str())).collect();
        let said = |u: &Unit| !u.method() && !u.blank();
        if olds.iter().any(said) && news.iter().any(|u| said(u)) {
            let lines = |v: Vec<&Unit>| -> Vec<String> { v.into_iter().filter(|u| said(u)).flat_map(|u| u.lines.iter().map(|x| x.to_string())).collect() };
            let (x, y) = (lines(olds.iter().collect()), lines(news.clone()));
            out.ask(String::new(), &x.iter().map(String::as_str).collect::<Vec<_>>(), &y.iter().map(String::as_str).collect::<Vec<_>>());
            olds.iter().filter(|u| !said(u)).for_each(|u| one(&mut out, u));
            news.iter().filter(|u| u.method()).for_each(|u| { out.say(&[""]); out.say(&u.lines) });
            continue
        }
        olds.iter().for_each(|u| one(&mut out, u));
        if news.iter().all(|u| u.blank()) { continue }
        for u in news {
            if u.method() && out.last().is_some_and(|l| !l.trim().is_empty()) { out.say(&[""]) }
            out.say(&u.lines)
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(_: usize) -> Option<Pick> { Some(Pick::Own) }
    fn other(_: usize) -> Option<Pick> { Some(Pick::Other) }

    #[test]
    fn changes_of_both_come_together() {
        let j = three("а\nб\nв\nг\nд", "а\nБ\nв\nг\nд\nе", "а\nб\nв\nд");
        assert_eq!(j.text(|_| None).unwrap(), "а\nБ\nв\nд\nе");
    }
    #[test]
    fn one_line_changed_by_both_is_a_dispute() {
        let j = three("Процедура А()\n\tх = 1;\nКонецПроцедуры", "Процедура А()\n\tх = 2;\nКонецПроцедуры", "Процедура А()\n\tх = 3;\nКонецПроцедуры");
        assert_eq!(j.disputes().cloned().collect::<Vec<_>>(), [Dispute { title: "А".into(), own: vec!["\tх = 2;".into()], other: vec!["\tх = 3;".into()] }]);
        assert_eq!(j.text(|_| None), None);
        assert_eq!((j.text(own).unwrap().contains("х = 2;"), j.text(other).unwrap().contains("х = 3;")), (true, true));
    }
    #[test]
    fn new_methods_of_both_at_one_place_are_all_taken() {
        let of = |name: &str| format!("&НаСервере\nПроцедура {name}()\n\tх = 1;\nКонецПроцедуры\n");
        let base = [of("А"), of("Я")].join("\n");
        let with = |name: &str| [of("А"), of(name), of("Я")].join("\n");
        assert_eq!(three(&base, &with("Б"), &with("В")).text(|_| None).unwrap(), [of("А"), of("Б"), of("В"), of("Я")].join("\n"));
        let end = |name: &str| [of("А"), of("Я"), of(name)].join("\n");
        assert_eq!(three(&base, &end("Б"), &end("В")).text(|_| None).unwrap(), [of("А"), of("Я"), of("Б"), of("В")].join("\n"));
        // one name with two bodies is for a person
        assert_eq!(three(&base, &with("Б"), &with("Б").replace("Б()\n\tх = 1", "Б()\n\tх = 2")).disputes().count(), 1);
        assert_eq!(three(&base, &format!("{base}А();"), &format!("{base}Я();")).disputes().count(), 1);
    }
    #[test]
    fn the_same_change_of_both_is_no_dispute() { assert_eq!(three("а\nб", "а\nв", "а\nв").text(|_| None).unwrap(), "а\nв") }
    /// The choice of one side everywhere and no change of the other gives that side.
    #[test]
    fn a_side_alone_comes_out_whole() {
        let mut seed = 11u32;
        let mut next = |n: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) % n };
        for _ in 0..500 {
            let mut some = || (0..1 + next(12)).map(|_| ["а", "б", "в", "г"][next(4) as usize]).collect::<Vec<_>>().join("\n");
            let (base, x) = (some(), some());
            assert_eq!([three(&base, &x, &base).text(|_| None), three(&base, &base, &x).text(|_| None), three(&base, &x, &x).text(|_| None)], [Some(x.clone()), Some(x.clone()), Some(x.clone())], "{base:?}");
        }
    }
    #[test]
    fn methods_of_one_side_are_kept_and_added() {
        let a = "Процедура А()\nКонецПроцедуры\n\nПроцедура Своя()\nКонецПроцедуры\n";
        let b = "Процедура А()\nКонецПроцедуры\n\n// Новая\n&НаСервере\nФункция Новая()\nКонецФункции\n";
        let t = methods(a, b).text(|_| None).unwrap();
        assert_eq!(t, "Процедура А()\nКонецПроцедуры\n\nПроцедура Своя()\nКонецПроцедуры\n\n// Новая\n&НаСервере\nФункция Новая()\nКонецФункции\n");
    }
    #[test]
    fn a_moved_method_does_not_come_twice() {
        let (a, b) = ("Процедура А()\nКонецПроцедуры\nПроцедура Б()\nКонецПроцедуры", "Процедура Б()\n\tх = 1;\nКонецПроцедуры\nПроцедура А()\nКонецПроцедуры");
        let j = methods(a, b);
        assert_eq!(j.disputes().map(|d| d.title.as_str()).collect::<Vec<_>>(), ["Б"]);
        assert_eq!(j.text(other).unwrap().matches("Процедура ").count(), 2);
    }
    #[test]
    fn lines_outside_of_methods_are_asked_about() {
        let j = methods("Перем А;\nПроцедура Х()\nКонецПроцедуры", "Перем Б;\nПроцедура Х()\nКонецПроцедуры");
        assert_eq!(j.disputes().next().unwrap(), &Dispute { title: String::new(), own: vec!["Перем А;".into()], other: vec!["Перем Б;".into()] });
    }
    #[test]
    fn a_name_that_stands_twice_is_not_guessed() {
        let twice = "#Если Сервер Тогда\nПроцедура А()\nКонецПроцедуры\n#Иначе\nПроцедура А()\nКонецПроцедуры\n#КонецЕсли";
        assert_eq!(methods(twice, "Процедура А()\nКонецПроцедуры").disputes().count(), 1);
    }
}
