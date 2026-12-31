//! Our standards, read from `standards.txt`: what each says, why, and how it looks in code.
use super::refs::Three;
use std::sync::LazyLock;

/// How much it matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight { Important, Speed, Reading }

impl Weight {
    /// The key of its word in `words.txt`.
    #[must_use]
    pub fn key(self) -> &'static str { match self { Weight::Important => "important", Weight::Speed => "speed", Weight::Reading => "reading" } }
}

/// What was measured: said in three languages, then the wrong way and the right one.
#[derive(Clone, Debug)]
pub struct Measured { pub what: Three, pub wrong: &'static str, pub right: &'static str }

#[derive(Clone, Debug)]
pub struct Rule { pub number: &'static str, pub weight: Weight, pub title: Three, pub lead: Three, pub why: Vec<Three>, pub measured: Vec<Measured>, pub wrong: String, pub right: String, /** When it may be otherwise. */ pub unless: Option<Three>, pub near: Vec<&'static str> }

impl Rule {
    /// `registr check --standards` sees it by itself.
    #[must_use]
    pub fn is_checked(&self) -> bool { crate::standards::CHECKED.contains(&self.number) }
}

#[derive(Clone, Debug)]
pub struct Chapter { pub id: &'static str, pub icon: &'static str, pub title: Three, pub rules: Vec<Rule> }

/// Read once; the file is a part of the program and a test keeps it right.
pub static ALL: LazyLock<Vec<Chapter>> = LazyLock::new(|| read(include_str!("standards.txt")).expect("standards.txt"));

pub fn rules() -> impl Iterator<Item = &'static Rule> { ALL.iter().flat_map(|chapter| &chapter.rules) }

#[must_use]
pub fn find(number: &str) -> Option<&'static Rule> { rules().find(|rule| rule.number.eq_ignore_ascii_case(number)) }

/// # Errors
/// Says the line that cannot be read.
pub fn read(text: &'static str) -> Result<Vec<Chapter>, String> {
    let mut all: Vec<Chapter> = vec![];
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if line.is_empty() || line.starts_with('#') { continue }
        let bad = |what: &str| format!("standards.txt:{}: {what}: {line}", index + 1);
        let (mark, rest) = if line.starts_with(['*', '@']) { line.split_at(1) } else { line.split_once(' ').unwrap_or((line, "")) };
        let parts: Vec<&'static str> = rest.split('|').collect();
        let three = |from: usize| -> Result<Three, String> { parts.get(from..from + 3).and_then(|three| <Three>::try_from(three).ok()).filter(|three| three.iter().all(|text| !text.trim().is_empty())).ok_or_else(|| bad("нужны три языка")) };
        if mark == "*" { all.push(Chapter { id: parts[0], icon: parts.get(1).ok_or_else(|| bad("нет значка"))?, title: three(2)?, rules: vec![] }); continue }
        let chapter = all.last_mut().ok_or_else(|| bad("нет раздела"))?;
        if mark == "@" {
            let weight = match parts.get(1) { Some(&"important") => Weight::Important, Some(&"speed") => Weight::Speed, Some(&"reading") => Weight::Reading, _ => return Err(bad("вес: important, speed, reading")) };
            chapter.rules.push(Rule { number: parts[0], weight, title: three(2)?, lead: [""; 3], why: vec![], measured: vec![], wrong: String::new(), right: String::new(), unless: None, near: vec![] });
            continue;
        }
        let rule = chapter.rules.last_mut().ok_or_else(|| bad("нет правила"))?;
        match mark {
            "l" => rule.lead = three(0)?,
            "w" => rule.why.push(three(0)?),
            "m" => rule.measured.push(Measured { what: three(0)?, wrong: parts.get(3).ok_or_else(|| bad("нет числа"))?, right: parts.get(4).ok_or_else(|| bad("нет числа"))? }),
            "x" => rule.unless = Some(three(0)?),
            "s" => rule.near = rest.split(',').map(str::trim).collect(),
            "b" | "g" => {
                let code = lines.by_ref().map(|(_, line)| line).take_while(|line| *line != ".").collect::<Vec<_>>().join("\n");
                if mark == "b" { rule.wrong = code } else { rule.right = code }
            }
            _ => return Err(bad("непонятная строка")),
        }
    }
    Ok(all)
}
