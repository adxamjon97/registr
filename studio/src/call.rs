//! What stands around the caret of a module: the call that is being written, its parameter, the type of what is before a dot. No window here.
use crate::bsl::{self, is_word};
use registr::docs::refs::{self, Entry, Group, Member, What};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Line and byte in it.
pub type Pos = (usize, usize);
/// So many lines of a statement are looked at.
const LONG: usize = 60;
/// Words that stand inside of an expression; any other keyword begins or ends a statement.
const INNER: [&str; 20] = ["новый", "истина", "ложь", "неопределено", "null", "и", "или", "не", "ждать", "знач", "экспорт", "new", "true", "false", "undefined", "and", "or", "not", "await", "val"];

/// All entries of the reference in their order: a number here is the name of a card.
pub static BOOK: LazyLock<Vec<(&'static Group, &'static Entry)>> = LazyLock::new(|| refs::entries().collect());
static NAMES: LazyLock<HashMap<String, usize>> = LazyLock::new(|| {
    let mut names = HashMap::new();
    for (n, (_, e)) in BOOK.iter().enumerate() { for name in [e.ru, e.en] { names.entry(name.to_lowercase()).or_insert(n); } }
    names
});

/// The number of an entry by either of its names.
pub fn entry(name: &str) -> Option<usize> { NAMES.get(&name.to_lowercase()).or_else(|| NAMES.get(&registr::tongue::russian("ftga", name)?.to_lowercase())).copied() }

/// The number of a member of an entry by either of its names.
pub fn member(n: usize, name: &str) -> Option<usize> {
    let low = registr::tongue::russian("m", name).unwrap_or(name).to_lowercase();
    BOOK[n].1.members.iter().position(|m| m.name.to_lowercase() == low || m.en.to_lowercase() == low)
}

/// A name of a module and how it is said.
#[derive(Clone, Debug, PartialEq)]
pub enum Name { /** `Имя` */ Plain { name: String }, /** `Новый Имя` */ New { name: String }, /** `хозяин.Имя` */ Of { owner: String, name: String } }
/// A call around the caret. `open`: its bracket, `start`: where its name begins, `arg`: the number of the parameter from zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Call { pub name: Name, pub open: Pos, pub start: Pos, pub arg: usize }

/// The first line of the method that this line is in.
fn head(lines: &[String], line: usize) -> usize {
    let first = |l: &str| { let t = l.trim_start(); t[..t.find(|c| !is_word(c)).unwrap_or(t.len())].to_lowercase() };
    for n in (0..=line.min(lines.len().saturating_sub(1))).rev() {
        match first(&lines[n]).as_str() {
            "процедура" | "функция" | "асинх" | "procedure" | "function" | "async" | "amal" | "funksiya" => return n,
            "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom" if n < line => return n + 1,
            _ => {}
        }
    }
    0
}

/// How the name at the end of `before` + `name` is said.
fn said(before: &str, name: &str) -> Name {
    let (before, name) = (before.trim_end(), name.to_string());
    if let Some(left) = before.strip_suffix('.') { return Name::Of { owner: chain(left).to_string(), name } }
    let last = before[before.trim_end_matches(is_word).len()..].to_lowercase();
    if matches!(last.as_str(), "новый" | "new" | "yangi") { Name::New { name } } else { Name::Plain { name } }
}

/// The call the caret stands in: the innermost bracket that has a name before it.
pub fn call(lines: &[String], caret: Pos) -> Option<Call> {
    struct Bracket { at: Pos, arg: usize, round: bool }
    let mut open: Vec<Bracket> = vec![];
    let (mut state, mut spans) = (0, vec![]);

    for n in head(lines, caret.0)..=caret.0 {
        let line = if n == caret.0 { &lines[n][..caret.1] } else { &lines[n][..] };
        spans.clear();
        state = bsl::highlight(line, state, &mut spans);
        if n == caret.0 && spans.last().is_some_and(|s| s.2 == bsl::COM && s.1 == line.len()) { return None }

        let mut at = 0;
        for &(a, b, kind) in spans.iter().chain([&(line.len(), line.len(), bsl::COM)]) {
            for (i, c) in line[at..a].char_indices() {
                match c {
                    '(' | '[' => open.push(Bracket { at: (n, at + i), arg: 0, round: c == '(' }),
                    ')' | ']' => { open.pop(); }
                    ',' => if let Some(x) = open.last_mut() { x.arg += 1 },
                    ';' => open.clear(),
                    _ => {}
                }
            }
            if kind == bsl::KW && !INNER.contains(&line[a..b].to_lowercase().as_str()) { open.clear() }
            at = b;
        }
    }

    open.iter().rev().filter(|b| b.round).find_map(|b| {
        let text = lines[b.at.0][..b.at.1].trim_end();
        let start = text.trim_end_matches(is_word).len();
        let name = &text[start..];
        let before = text[..start].trim_end();
        let of_head = ["процедура", "функция", "procedure", "function", "amal", "funksiya"].contains(&before[before.trim_end_matches(is_word).len()..].to_lowercase().as_str());
        if name.is_empty() || of_head || !before.ends_with('.') && bsl::is_keyword(name) { return None }
        Some(Call { name: said(before, name), open: b.at, start: (b.at.0, start), arg: b.arg })
    })
}

/// What the caret stands on; between words it is the call around it.
pub fn target(lines: &[String], caret: Pos) -> Option<Name> {
    let line = lines.get(caret.0)?;
    let (start, end) = word(line, caret.1);
    if start == end { return call(lines, caret).map(|c| c.name) }
    Some(said(&line[..start], &line[start..end]))
}

/// The word around a byte of a line.
pub fn word(line: &str, at: usize) -> (usize, usize) { (line[..at].trim_end_matches(is_word).len(), line.len() - line[at..].trim_start_matches(is_word).len()) }

/// `А.Б(1).В` at the end of a text: names, calls and dots without spaces.
fn chain(text: &str) -> &str {
    let mut at = text.len();
    loop {
        while text[..at].ends_with([')', ']']) {
            let (mut depth, mut quote, mut found) = (0, false, None);
            for (i, c) in text[..at].char_indices().rev() {
                match c {
                    '"' => quote = !quote,
                    ')' | ']' if !quote => depth += 1,
                    '(' | '[' if !quote => { depth -= 1; if depth == 0 { found = Some(i); break } }
                    _ => {}
                }
            }
            let Some(i) = found else { return "" };
            at = i;
        }
        at = text[..at].trim_end_matches(is_word).len();
        if !text[..at].ends_with('.') { break }
        at -= 1;
    }
    let before = text[..at].trim_end();
    let new = before.trim_end_matches(is_word).len();
    if matches!(before[new..].to_lowercase().as_str(), "новый" | "new" | "yangi") { &text[new..] } else { &text[at..] }
}

/// The text after a closed bracket that `text` begins with.
fn after(text: &str) -> Option<&str> {
    let (mut depth, mut quote) = (0, false);
    for (i, c) in text.char_indices() {
        match c {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => { depth -= 1; if depth == 0 { return Some(&text[i + 1..]) } }
            _ => {}
        }
    }
    None
}

/// The object of the reference that a type of it names, when there is only one.
fn object(ty: &str) -> Option<usize> {
    let mut names = ty.split(", ").filter(|t| *t != "Неопределено");
    let n = names.next().and_then(entry).filter(|n| BOOK[*n].1.what == What::Object)?;
    names.next().is_none().then_some(n)
}

/// The type of an expression where the text itself tells it: `Новый Массив`, `Запрос.Выполнить()`, a variable that has got such a thing above.
pub fn type_of(lines: &[String], line: usize, text: &str) -> Option<usize> { typed(lines, line, text, 0) }
/// The same for what stands right before a dot.
pub fn type_before(lines: &[String], line: usize, before: &str) -> Option<usize> { type_of(lines, line, chain(before)) }
fn typed(lines: &[String], line: usize, text: &str, depth: usize) -> Option<usize> {
    if depth > 6 { return None }
    let split = |t: &str| t.find(|c| !is_word(c)).unwrap_or(t.len());
    let text = text.trim();
    let (first, rest) = text.split_at(split(text));
    if first.is_empty() { return None }

    let (mut now, mut rest) = if matches!(first.to_lowercase().as_str(), "новый" | "new" | "yangi") {
        let rest = rest.trim_start();
        let (name, rest) = rest.split_at(split(rest));
        (object(name)?, if rest.trim_start().starts_with('(') { after(rest)? } else { rest })
    } else if rest.trim_start().starts_with('(') {
        let made = BOOK[entry(first)?].1.result.as_ref()?;
        (object(made.0)?, after(rest)?)
    } else { (variable(lines, line, first, depth)?, rest) };

    while let Some(r) = rest.trim_start().strip_prefix('.') {
        let (name, r) = r.split_at(split(r));
        now = object(BOOK[now].1.members[member(now, name)?].ty)?;
        rest = if r.trim_start().starts_with('(') { after(r)? } else { r };
    }
    let rest = rest.trim_start();
    (rest.is_empty() || rest.starts_with(';')).then_some(now)
}

/// What the last assignment above a line gives to a variable.
fn variable(lines: &[String], line: usize, name: &str, depth: usize) -> Option<usize> {
    let low = name.to_lowercase();
    for n in (head(lines, line)..line).rev() {
        let text = bsl::cut_comment(&lines[n]).trim_start();
        // a variable of a loop is of any type
        let words: Vec<String> = text.split(|c| !is_word(c)).filter(|w| !w.is_empty()).take(3).map(str::to_lowercase).collect();
        if words.first().is_some_and(|w| w == "для" || w == "for") && words[1..].contains(&low) { return None }

        let (first, rest) = text.split_at(text.find(|c| !is_word(c)).unwrap_or(text.len()));
        let Some(value) = rest.trim_start().strip_prefix('=').filter(|_| first.to_lowercase() == low) else { continue };
        let mut all = value.to_string();
        for l in lines[n + 1..line].iter().take(LONG) {
            // a query in quotes has such marks of its own
            if all.trim_end().ends_with(';') && all.matches('"').count() % 2 == 0 { break }
            all += "\n";
            all += bsl::cut_comment(l);
        }
        return typed(lines, n, &all, depth + 1)
    }
    None
}

/// Parameters of a member as they are written in the reference.
pub fn args(m: &Member) -> Vec<&'static str> { m.args.unwrap_or("").split(',').map(str::trim).filter(|a| !a.is_empty()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    /// The text with `|` where the caret stands.
    fn at(text: &str) -> (Vec<String>, Pos) {
        let mut caret = (0, 0);
        let lines = text.split('\n').enumerate().map(|(n, l)| match l.find('‸') { Some(i) => { caret = (n, i); l.replace('‸', "") } None => l.to_string() }).collect();
        (lines, caret)
    }
    fn called(text: &str) -> Option<(String, usize)> {
        let (lines, caret) = at(text);
        call(&lines, caret).map(|c| (match c.name { Name::Plain { name } => name, Name::New { name } => format!("Новый {name}"), Name::Of { owner, name } => format!("{owner}.{name}") }, c.arg))
    }
    fn of(name: &str, arg: usize) -> Option<(String, usize)> { Some((name.into(), arg)) }

    #[test]
    fn the_parameter_of_a_call() {
        assert_eq!(called("А = СтрРазделить(Адрес, ‸"), of("СтрРазделить", 1));
        assert_eq!(called("А = СтрРазделить(‸"), of("СтрРазделить", 0));
        assert_eq!(called("А = СтрРазделить(Адрес, \",\")‸"), None);
        assert_eq!(called("Запрос = Новый Запрос(‸)"), of("Новый Запрос", 0));
    }
    #[test]
    fn nested_calls() {
        assert_eq!(called("А = СтрНайти(СтрЗаменить(Б, ‸"), of("СтрЗаменить", 1));
        assert_eq!(called("А = СтрНайти(СтрЗаменить(Б, В, Г), ‸"), of("СтрНайти", 1));
        assert_eq!(called("А = СтрНайти(Б, (1 + ‸"), of("СтрНайти", 1));
        assert_eq!(called("А = СтрНайти(М[Ф(1, 2)], ‸"), of("СтрНайти", 1));
    }
    #[test]
    fn commas_and_brackets_in_strings_and_remarks() {
        assert_eq!(called("А = СтрНайти(\"а, (б\"\", в\", ‸"), of("СтрНайти", 1));
        assert_eq!(called("А = СтрНайти(\"а, ‸"), of("СтрНайти", 0));
        assert_eq!(called("А = СтрНайти(Б, // раз, два (\n\t‸"), of("СтрНайти", 1));
        assert_eq!(called("А = СтрНайти(Б, // раз‸"), None);
    }
    #[test]
    fn a_call_on_several_lines() {
        assert_eq!(called("Функция Ф(А, Б)\n\tЗапрос = Новый Запрос(\n\t\"ВЫБРАТЬ 1, 2;\n\t|ВЫБРАТЬ (3, 4)\",\n\t‸"), of("Новый Запрос", 1));
        assert_eq!(called("Таблица.Свернуть(\n\t\"А, Б\",\n\t‸"), of("Таблица.Свернуть", 1));
        // a bracket that somebody has forgotten above
        assert_eq!(called("Сообщить(А\nЕсли Б > ‸"), None);
        assert_eq!(called("Сообщить(А;\nБ = ‸"), None);
    }
    #[test]
    fn heads_and_keywords_are_no_calls() {
        assert_eq!(called("Функция Ф(А, ‸"), None);
        assert_eq!(called("Если (А, ‸"), None);
        assert_eq!(called("КонецЕсли;\nА = (1 + ‸"), None);
    }
    #[test]
    fn what_the_caret_stands_on() {
        let on = |t: &str| { let (lines, caret) = at(t); target(&lines, caret) };
        let name = String::from;
        assert_eq!(on("Части = СтрРаз‸делить(Адрес, \",\");"), Some(Name::Plain { name: name("СтрРазделить") }));
        assert_eq!(on("Р = Новый Структура‸;"), Some(Name::New { name: name("Структура") }));
        assert_eq!(on("А = Б.В(\"(\", 1).Доба‸вить(1)"), Some(Name::Of { owner: name("Б.В(\"(\", 1)"), name: name("Добавить") }));
        assert_eq!(on("А = Новый Запрос(\"А\").Выполн‸ить()"), Some(Name::Of { owner: name("Новый Запрос(\"А\")"), name: name("Выполнить") }));
        assert_eq!(on("А = Окр(Б, ‸ 2);"), Some(Name::Plain { name: name("Окр") }));
        assert_eq!(on("Если‸ А Тогда"), Some(Name::Plain { name: name("Если") }));
        assert_eq!(on("‸"), None);
    }
    #[test]
    fn types_that_the_text_tells() {
        let ty = |t: &str, expr: &str| { let (lines, caret) = at(t); type_of(&lines, caret.0, expr).map(|n| BOOK[n].1.ru) };
        assert_eq!(ty("Х = Новый Массив;\n‸", "х"), Some("Массив"));
        assert_eq!(ty("Х = Новый Массив;\nХ = 1;\n‸", "Х"), None);
        assert_eq!(ty("Х = СтрРазделить(А, \";\"); // части\n‸", "Х"), Some("Массив"));
        assert_eq!(ty("Х = СтрРазделить(А, \",\")[0];\n‸", "Х"), None);
        assert_eq!(ty("З = Новый Запрос(\n\"ВЫБРАТЬ 1;\n|ВЫБРАТЬ (2)\");\nР = З.Выполнить();\n‸", "Р"), Some("РезультатЗапроса"));
        assert_eq!(ty("‸", "Новый Запрос(\"А\").Выполнить()"), Some("РезультатЗапроса"));
        assert_eq!(ty("Х = Новый Массив;\nДля Каждого Х Из А Цикл\n‸", "Х"), None);
        // another method knows nothing of this one
        assert_eq!(ty("Процедура А()\nХ = Новый Массив;\nКонецПроцедуры\nПроцедура Б()\n‸", "Х"), None);
        assert_eq!(ty("Х = Х;\n‸", "Х"), None);
    }
}
