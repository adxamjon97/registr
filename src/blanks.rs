//! Empty lines of a module: one after the text of a query, one after its parameters, and each inside a method keeps the step of the lines around it, so that the colours of levels go on.
const CLOSING: [&str; 17] = ["конецпроцедуры", "конецфункции", "конецесли", "конеццикла", "конецпопытки", "иначе", "иначеесли", "исключение", "endprocedure", "endfunction", "endif", "enddo", "endtry", "else", "elsif", "except", "#конецобласти"];
const QUERY: [&str; 4] = ["выбрать", "уничтожить", "select", "drop"];

fn first_word(line: &str) -> String { line.trim_start().split(|letter: char| !(letter.is_alphanumeric() || matches!(letter, '_' | '#'))).next().unwrap_or("").to_lowercase() }
fn is_empty(line: &str) -> bool { line.trim().is_empty() }
fn step(line: &str) -> &str { &line[..line.len() - line.trim_start().len()] }
/// Whether a statement ends on this line; a remark after it is no matter.
fn ends(line: &str) -> bool { line.split("//").next().unwrap_or("").trim_end().ends_with(';') }
fn sets_parameter(line: &str) -> bool { line.split('(').next().is_some_and(|head| { let low = head.trim().to_lowercase(); low.ends_with(".установитьпараметр") || low.ends_with(".setparameter") }) }

/// Adds the empty lines. `inside`: lines that begin inside a string.
pub(crate) fn add(lines: &mut Vec<String>, inside: &[bool]) {
    let is_inside = |index: usize| inside.get(index).copied().unwrap_or(false);
    let is_query = |last: usize| {
        let head = (0..last).rev().find(|index| !is_inside(*index)).unwrap_or(0);
        lines[head..=last].iter().any(|line| QUERY.contains(&first_word(line.trim_start().trim_start_matches('|')).as_str()) || line.split('"').nth(1).is_some_and(|text| QUERY.contains(&first_word(text).as_str())))
    };
    let (mut sets, mut is_whole) = (false, true);
    let mut before = vec![];
    for index in 0..lines.len().saturating_sub(1) {
        if !is_inside(index) && !is_empty(&lines[index]) { sets = sets_parameter(&lines[index]) || sets && !is_whole }
        if !is_empty(&lines[index]) { is_whole = ends(&lines[index]) }
        let next = &lines[index + 1];
        if is_inside(index + 1) || is_empty(next) || !ends(&lines[index]) || CLOSING.contains(&first_word(next).as_str()) { continue }

        let ends_query = is_inside(index) && lines[index].trim_start().starts_with('|') && is_query(index);
        if ends_query || sets && !sets_parameter(next) { before.push(index + 1) }
    }
    for index in before.into_iter().rev() { lines.insert(index, String::new()) }
}

/// Every empty line gets the smaller step of the lines above and below it.
pub(crate) fn fill(lines: &mut [String], inside: &[bool]) {
    let mut above = String::new();
    for index in 0..lines.len() {
        if inside.get(index).copied().unwrap_or(false) || !is_empty(&lines[index]) {
            if !is_empty(&lines[index]) { above = step(&lines[index]).into() }
            continue;
        }
        let below = lines[index + 1..].iter().find(|line| !is_empty(line)).map_or("", |line| step(line));
        lines[index] = if below.len() < above.len() { below.into() } else { above.clone() };
    }
}
