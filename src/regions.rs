//! Regions of a module by the development standards: which region a method belongs to, and methods laid into their regions.
//! A text is only cut between methods: what stands above a method (its comments, `&НаСервере`) goes with it.
use crate::form_draft::{self, Command, Element};
use std::collections::HashMap;

pub const PUBLIC: &str = "ПрограммныйИнтерфейс";
pub const EVENTS: &str = "ОбработчикиСобытий";
pub const COMMANDS: &str = "ОбработчикиКомандФормы";
pub const OWN: &str = "СлужебныеПроцедурыИФункции";
const TABLE: &str = "ОбработчикиСобытийЭлементовТаблицыФормы";
/// The order the standards give to regions of any module.
const ORDER: [&str; 10] = ["ОписаниеПеременных", PUBLIC, "ОбработчикиСобытийФормы", "ОбработчикиСобытийЭлементовШапкиФормы", TABLE, COMMANDS, EVENTS, "СлужебныйПрограммныйИнтерфейс", OWN, "Инициализация"];

const OPEN: [&str; 3] = ["#область", "#region", "#soha"];
const CLOSE: [&str; 3] = ["#конецобласти", "#endregion", "#sohatamom"];
const CONDITION: [&str; 7] = ["#если", "#if", "#agar", "#иначе", "#else", "#конецесли", "#endif"];
const BEGIN: [&str; 6] = ["процедура", "функция", "procedure", "function", "amal", "funksiya"];
const END: [&str; 6] = ["конецпроцедуры", "конецфункции", "endprocedure", "endfunction", "amaltamom", "funksiyatamom"];
const EXPORT: [&str; 3] = ["экспорт", "export", "eksport"];

/// Why methods were not laid into regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal { /** A condition of the preprocessor stands between methods. */ Condition, /** A method or a region has no end. */ Unfinished }

/// The first word of a line in lower case.
fn first_word(line: &str) -> String { line.trim_start().split(|letter: char| !(letter.is_alphanumeric() || matches!(letter, '_' | '#' | '&'))).next().unwrap_or("").to_lowercase() }
fn is_one_of(words: &[&str], word: &str) -> bool { words.contains(&word) }
/// The place of a region among others.
fn rank(region: &str) -> usize {
    let low = region.to_lowercase();
    ORDER.iter().position(|name| low == name.to_lowercase() || *name == TABLE && low.starts_with(&TABLE.to_lowercase())).unwrap_or(ORDER.len())
}

/// The heading of a method: its name and whether others may call it.
fn heading(text: &str) -> Option<(String, bool)> {
    let text = text.trim_start();
    let text = if matches!(first_word(text).as_str(), "асинх" | "async") { text.split_once(char::is_whitespace)?.1.trim_start() } else { text };
    if !is_one_of(&BEGIN, &first_word(text)) { return None }

    let rest = text.split_once(char::is_whitespace)?.1.trim_start();
    let name: String = rest.chars().take_while(|letter| letter.is_alphanumeric() || *letter == '_').collect();
    let (mut depth, mut in_text) = (0, false);
    let close = rest.char_indices().find(|(_, letter)| {
        match letter { '"' => in_text = !in_text, '(' if !in_text => depth += 1, ')' if !in_text => { depth -= 1; return depth == 0 } _ => {} }
        false
    })?.0;

    Some((name, is_one_of(&EXPORT, &first_word(&rest[close + 1..]))))
}

/// Whether a method begins on this line.
#[must_use]
pub fn is_heading(line: &str) -> bool { is_one_of(&BEGIN, &first_word(line)) || matches!(first_word(line).as_str(), "асинх" | "async") }
/// The name of a procedure of the platform as the language of the module has it.
#[must_use]
pub fn own_name(code: &str, name: &str) -> String {
    let text = crate::tongue::like(code, format!("Процедура {name}()\nКонецПроцедуры\n"));
    heading(&text).map_or_else(|| name.into(), |(own, _)| own)
}

/// A part of a module at its top level.
enum Part { Region { name: String, text: String }, Method { name: String, is_export: bool, text: String } }

/// What stands before the first method, the parts, what stands after the last one.
fn parts(code: &str) -> Result<(String, Vec<Part>, String), Refusal> {
    let lines: Vec<&str> = code.split_inclusive('\n').collect();
    let (mut parts, mut head, mut from, mut at) = (vec![], None, 0, 0);
    while at < lines.len() {
        let word = first_word(lines[at]);
        let is_region = is_one_of(&OPEN, &word);
        let method = if is_region { None } else { heading(&lines[at..].concat_until_heading_ends()) };
        if !is_region && method.is_none() { at += 1; continue }

        // comments and directives right above belong to it
        let above = lines[from..at].iter().rev().take_while(|line| matches!(line.trim_start().chars().next(), Some('&')) || line.trim_start().starts_with("//")).count();
        let start = if head.is_none() { at - if is_region { 0 } else { above } } else { from };
        if head.is_none() { head = Some(lines[..start].concat()) }
        else if lines[start..at].iter().any(|line| is_one_of(&CONDITION, &first_word(line))) { return Err(Refusal::Condition) }

        let mut depth = 0;
        let last = (at..lines.len()).find(|index| {
            let word = first_word(lines[*index]);
            if !is_region { return is_one_of(&END, &word) }
            if is_one_of(&OPEN, &word) { depth += 1 }
            if is_one_of(&CLOSE, &word) { depth -= 1 }
            depth == 0
        }).ok_or(Refusal::Unfinished)?;
        let text = lines[start..=last].concat().trim_start_matches(['\n', '\r']).trim_end().to_string();
        parts.push(match method {
            Some((name, is_export)) => Part::Method { name, is_export, text },
            None => Part::Region { name: lines[at].split_whitespace().nth(1).unwrap_or("").into(), text },
        });
        (at, from) = (last + 1, last + 1);
    }
    Ok((head.unwrap_or_default(), parts, lines[from.min(lines.len())..].concat()))
}

trait Lines { fn concat_until_heading_ends(&self) -> String; }
impl Lines for [&str] {
    /// A heading may take several lines; other lines are not looked at.
    fn concat_until_heading_ends(&self) -> String {
        let word = self.first().map_or(String::new(), |line| first_word(line));
        if !is_one_of(&BEGIN, &word) && !matches!(word.as_str(), "асинх" | "async") { return String::new() }
        let end = self.iter().skip(1).position(|line| is_one_of(&END, &first_word(line))).map_or(self.len(), |index| index + 1);
        self[..end].concat()
    }
}

/// Methods that stand outside of regions go into theirs, a missing region is made; regions that are there stay as they are.
/// `place`: the region of a method by its name and whether others may call it. `None`: every method has its region already.
pub fn lay(code: &str, place: impl Fn(&str, bool) -> String) -> Result<Option<String>, Refusal> {
    let (head, parts, tail) = parts(code)?;
    if !parts.iter().any(|part| matches!(part, Part::Method { .. })) { return Ok(None) }

    let mut regions: Vec<(String, String)> = parts.iter().filter_map(|part| if let Part::Region { name, text } = part { Some((name.clone(), text.clone())) } else { None }).collect();
    for part in parts {
        let Part::Method { name, is_export, text } = part else { continue };
        let region = place(&name, is_export);
        match regions.iter_mut().find(|(own, _)| own.to_lowercase() == region.to_lowercase()) {
            Some((_, whole)) => {
                let end = whole.rfind('\n').ok_or(Refusal::Unfinished)?;
                *whole = format!("{}\n\n{text}\n\n{}", whole[..end].trim_end(), &whole[end + 1..]);
            }
            None => insert(&mut regions, &region, crate::tongue::like(code, format!("#Область {region}\n\n%\n\n#КонецОбласти")).replace('%', &text)),
        }
    }
    let whole: Vec<&str> = [head.trim_end()].into_iter().chain(regions.iter().map(|(_, text)| text.as_str())).chain([tail.trim()]).filter(|text| !text.is_empty()).collect();
    Ok(Some(whole.join("\n\n") + "\n"))
}
/// Before the first region that the standards put later.
fn insert(regions: &mut Vec<(String, String)>, name: &str, text: String) {
    let at = regions.iter().position(|(other, _)| rank(other) > rank(name)).unwrap_or(regions.len());
    regions.insert(at, (name.into(), text));
}

/// A module that has regions gets this one, still empty, when it has none of the name.
#[must_use]
pub fn with_region(code: &str, region: &str) -> Option<String> {
    let (head, parts, tail) = parts(code).ok()?;
    if !parts.iter().any(|part| matches!(part, Part::Region { .. })) || parts.iter().any(|part| matches!(part, Part::Region { name, .. } if name.to_lowercase() == region.to_lowercase())) { return None }

    let at = parts.iter().position(|part| matches!(part, Part::Region { name, .. } if rank(name) > rank(region))).unwrap_or(parts.len());
    let mut whole: Vec<String> = parts.into_iter().map(|part| match part { Part::Region { text, .. } | Part::Method { text, .. } => text }).collect();
    whole.insert(at, crate::tongue::like(code, format!("#Область {region}\n\n#КонецОбласти")));
    Some([head.trim_end().to_string()].into_iter().chain(whole).chain([tail.trim().to_string()]).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("\n\n") + "\n")
}

/// Regions of the handlers a form has, by names of methods in lower case.
#[must_use]
pub fn of_form(tree: &[Element], commands: &[Command]) -> HashMap<String, String> {
    let events = tree.iter().flat_map(|element| element.events.iter().map(|(_, method)| (method.to_lowercase(), form_draft::region(tree, element.id))));
    let actions = commands.iter().filter(|command| !command.action.is_empty()).map(|command| (command.action.to_lowercase(), COMMANDS.to_string()));
    events.chain(actions).collect()
}

/// A region or a method as the structure of a module shows it. `end`: its last line; lines count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot { pub depth: usize, pub name: String, pub line: usize, pub end: usize, pub is_region: bool, pub is_export: bool }

/// Regions one in another with their methods; a text with errors is shown as far as it can be read.
#[must_use]
pub fn structure(code: &str) -> Vec<Spot> {
    let lines: Vec<&str> = code.split_inclusive('\n').collect();
    let (mut spots, mut open): (Vec<Spot>, Vec<usize>) = (vec![], vec![]);
    let mut at = 0;
    while at < lines.len() {
        let word = first_word(lines[at]);
        let spot = |name: String, end, is_region, is_export| Spot { depth: open.len(), name, line: at + 1, end, is_region, is_export };
        if is_one_of(&OPEN, &word) {
            let name = lines[at].split_whitespace().nth(1).unwrap_or("").to_string();
            spots.push(spot(name, lines.len(), true, false));
            open.push(spots.len() - 1);
        } else if is_one_of(&CLOSE, &word) {
            if let Some(index) = open.pop() { spots[index].end = at + 1 }
        } else if let Some((name, is_export)) = heading(&lines[at..].concat_until_heading_ends()) {
            let end = (at + 1..lines.len()).find(|index| { let word = first_word(lines[*index]); is_one_of(&END, &word) || is_one_of(&BEGIN, &word) || is_one_of(&CLOSE, &word) }).unwrap_or(lines.len());
            let is_closed = lines.get(end).is_some_and(|line| is_one_of(&END, &first_word(line)));
            spots.push(spot(name, if is_closed { end + 1 } else { end }, false, is_export));
            at = if is_closed { end + 1 } else { end };
            continue;
        }
        at += 1;
    }
    spots
}
