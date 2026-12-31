//! The reference of the language as data: `ref.txt` beside it. The site shows it; an editor may take hints from it. The format is described at the head of the file.
use std::collections::HashMap;
use std::sync::LazyLock;

pub const TEXT: &str = include_str!("ref.txt");
/// A text in Russian, Uzbek and English.
pub type Three = [&'static str; 3];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Function, Object, /** A part of a language: a word of queries. */ Topic }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Like { Same, Differs, Ours }
#[derive(Clone, Debug)]
pub struct Param { pub name: &'static str, pub ty: &'static str, pub text: Three, pub free: bool }
/// A method of an object, or a property when `args` is `None`.
#[derive(Clone, Debug)]
pub struct Member { pub name: &'static str, pub args: Option<&'static str>, pub en: &'static str, pub ty: &'static str, pub text: Three }
#[derive(Clone, Default, Debug)]
pub struct Example { pub note: Three, pub code: String, pub says: Vec<&'static str>, /** The line of the file where its answer stands or should stand. */ pub line: usize }
#[derive(Clone, Debug)]
pub struct Entry {
    pub what: What, pub ru: &'static str, pub en: &'static str, pub like: Like, /** It asks a person: a window is needed. */ pub window: bool, pub text: Three,
    pub params: Vec<Param>, pub result: Option<(&'static str, Three)>, pub members: Vec<Member>, pub tips: Vec<Three>, pub diffs: Vec<Three>, pub near: Vec<&'static str>, /** An expression that makes such an object, for the test. */ pub made: String, pub examples: Vec<Example>,
}
#[derive(Clone, Debug)]
pub struct Group { pub id: &'static str, pub icon: &'static str, pub title: Three, pub entries: Vec<Entry> }

/// Read once; the file is a part of the program and a test keeps it right.
pub static ALL: LazyLock<Vec<Group>> = LazyLock::new(|| read(TEXT).expect("ref.txt"));
pub fn entries() -> impl Iterator<Item = (&'static Group, &'static Entry)> { ALL.iter().flat_map(|g| g.entries.iter().map(move |e| (g, e))) }
/// By either of its names in any case: for a hint beside the caret.
pub fn find(name: &str) -> Option<&'static Entry> { let low = name.to_lowercase(); entries().map(|x| x.1).find(|e| e.ru.to_lowercase() == low || e.en.to_lowercase() == low) }

pub fn read(text: &'static str) -> Result<Vec<Group>, String> {
    let mut all: Vec<Group> = vec![];
    let mut usual: HashMap<&str, Param> = HashMap::new();
    let mut code = false;
    for (k, l) in text.lines().enumerate() {
        let bad = |t: &str| format!("ref.txt:{}: {t}: {l}", k + 1);
        // inside of an example a line is code until its answer begins
        if code && !l.starts_with('>') && !l.is_empty() && !l.starts_with("s ") && !l.starts_with(['@', '%', '*', '$']) && !["e ", "n ", "d "].iter().any(|p| l.starts_with(p) && l.matches('|').count() == 2) {
            let x = all.last_mut().and_then(|g| g.entries.last_mut()).and_then(|e| e.examples.last_mut()).ok_or_else(|| bad("нет примера"))?;
            if !x.says.is_empty() { return Err(bad("код после ответа")) }
            if !x.code.is_empty() { x.code.push('\n') }
            x.code += l;
            x.line = k + 1;
            continue;
        }
        if l.is_empty() || l.starts_with('#') { continue }
        if let Some(t) = l.strip_prefix('>') { all.last_mut().and_then(|g| g.entries.last_mut()).and_then(|e| e.examples.last_mut()).ok_or_else(|| bad("нет примера"))?.says.push(t); continue }
        code = false;
        let (mark, rest) = if l.starts_with(['*', '~', '@', '%', '$']) { l.split_at(1) } else { l.split_once(' ').ok_or_else(|| bad("непонятная строка"))? };
        let c: Vec<&str> = rest.split('|').collect();
        let three = |n: usize| -> Result<Three, String> { if c.len() != n + 3 || c[n..].iter().any(|x| x.trim().is_empty()) { return Err(bad("нужны три языка")) } Ok([c[n], c[n + 1], c[n + 2]]) };
        match mark {
            "*" => { all.push(Group { id: c[0], icon: c.get(1).ok_or_else(|| bad("нет значка"))?, title: three(2)?, entries: vec![] }); continue }
            "~" => { usual.insert(c[0], Param { name: c[0], ty: c.get(1).ok_or_else(|| bad("нет типа"))?, text: three(2)?, free: false }); continue }
            "@" | "%" | "$" => {
                let what = match mark { "@" => What::Function, "%" => What::Object, _ => What::Topic };
                let how = *c.get(2).ok_or_else(|| bad("нет отметки"))?;
                let like = match how.trim_end_matches('c') { "=" => Like::Same, "~" => Like::Differs, "+" => Like::Ours, _ => return Err(bad("отметка: = ~ +")) };
                let text = three(3)?;
                all.last_mut().ok_or_else(|| bad("нет группы"))?.entries.push(Entry { what, ru: c[0], en: c[1], like, window: how.ends_with('c'), text, params: vec![], result: None, members: vec![], tips: vec![], diffs: vec![], near: vec![], made: String::new(), examples: vec![] });
                continue;
            }
            _ => {}
        }
        let e = all.last_mut().and_then(|g| g.entries.last_mut()).ok_or_else(|| bad("нет описания"))?;
        match mark {
            "p" | "q" => {
                let p = if c.len() == 1 { usual.get(c[0]).cloned().ok_or_else(|| bad("такого общего параметра нет"))? } else { Param { name: c[0], ty: c[1], text: three(2)?, free: false } };
                e.params.push(Param { free: mark == "q", ..p });
            }
            "r" => e.result = Some((c[0], three(1)?)),
            "m" => {
                let (name, args) = match c[0].split_once('(') { Some((n, a)) => (n, Some(a.trim_end_matches(')'))), None => (c[0], None) };
                e.members.push(Member { name, args, en: c.get(1).ok_or_else(|| bad("нет имени"))?, ty: c.get(2).ok_or_else(|| bad("нет типа"))?, text: three(3)? });
            }
            "n" => e.tips.push(three(0)?),
            "d" => e.diffs.push(three(0)?),
            "o" => e.made = rest.into(),
            "s" => e.near.extend(rest.split(',').map(str::trim)),
            "e" => { e.examples.push(Example { note: three(0)?, ..Default::default() }); code = true }
            _ => return Err(bad("непонятная строка")),
        }
    }
    Ok(all)
}
