//! What the text of a module tells about its own methods: the remark above a head, laid out the usual way of 1C.
use crate::bsl::{Method, is_word};

/// A parameter. `default`: it may be left out, and what it is then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arg { pub name: String, pub ty: String, pub text: String, pub default: Option<String> }
/// A method with its remark. `result`: the type and the words about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told { pub text: String, pub args: Vec<Arg>, pub result: Option<(String, String)>, pub example: String }

/// Parameters of a head: `(А, Знач Б = ",")`.
pub fn args(head: &str) -> Vec<Arg> {
    let inside = head.trim().strip_prefix('(').unwrap_or(head);
    let inside = inside.strip_suffix(')').unwrap_or(inside);
    let (mut parts, mut quote) = (vec![String::new()], false);
    for c in inside.chars() {
        if c == '"' { quote = !quote }
        if c == ',' && !quote { parts.push(String::new()) } else if let Some(p) = parts.last_mut() { p.push(c) }
    }
    parts.iter().filter(|p| !p.trim().is_empty()).map(|p| {
        let (name, default) = p.split_once('=').map_or((p.as_str(), None), |(n, d)| (n, Some(d.trim().to_string())));
        Arg { name: name.split_whitespace().last().unwrap_or_default().into(), default, ..Arg::default() }
    }).collect()
}

/// Is it a name of a type or several, not a phrase?
fn is_type(t: &str) -> bool {
    let t = t.trim().trim_end_matches([':', '.']);
    !t.is_empty() && t.split(',').all(|x| x.trim().chars().next().is_some_and(char::is_uppercase) && (!x.trim().contains(' ') || x.to_lowercase().contains(" из ")))
}
/// `Тип - слова` in two parts; either may be empty.
fn type_and_text(t: &str) -> (String, String) {
    let clean = |t: &str| t.trim().trim_end_matches(':').to_string();
    if let Some((ty, text)) = t.split_once(" - ").filter(|x| is_type(x.0)) { return (clean(ty), text.trim().into()) }
    if is_type(t) { (clean(t), String::new()) } else { (String::new(), t.trim().into()) }
}
fn add(to: &mut String, by: &str, more: &str) {
    if more.is_empty() { return }
    if !to.is_empty() { *to += by }
    *to += more;
}
/// One more line about a value: another type of it, a field of a structure, or the same phrase going on.
fn go_on(ty: &mut String, text: &mut String, line: &str) {
    let Some(more) = line.strip_prefix("- ") else { return add(text, if line.starts_with('*') { "\n" } else { " " }, line) };
    let (t, words) = type_and_text(more);
    add(ty, ", ", &t);
    add(text, " ", &words);
}

/// Reads the remark right above the head of a method.
pub fn told(lines: &[&str], method: &Method) -> Told {
    #[derive(PartialEq)]
    enum Part { Text, Args, Result, Example }
    let mut told = Told { args: args(&method.params), ..Told::default() };

    let above = lines[..(method.line - 1).min(lines.len())].iter().rev().map(|l| l.trim()).skip_while(|l| l.starts_with('&'));
    // a line of slashes is the frame of a section, not of a method
    let mut remark: Vec<&str> = above.take_while(|l| l.starts_with("//") && !l.starts_with("////")).map(|l| &l[2..]).collect();
    remark.reverse();

    let (mut part, mut now) = (Part::Text, None);
    for l in remark {
        let line = l.trim();
        match line.to_lowercase().trim_end() {
            "параметры:" | "parameters:" => { part = Part::Args; continue }
            "возвращаемое значение:" | "returns:" | "return value:" => { part = Part::Result; continue }
            "пример:" | "примеры:" | "example:" | "examples:" => { part = Part::Example; continue }
            _ => {}
        }
        match part {
            Part::Example => { told.example += l.strip_prefix(' ').unwrap_or(l).trim_end(); told.example.push('\n') }
            Part::Text if line.is_empty() => if !told.text.is_empty() && !told.text.ends_with('\n') { told.text.push('\n') },
            Part::Text => { let by = if told.text.ends_with('\n') { "" } else { " " }; add(&mut told.text, by, line) }
            _ if line.is_empty() => {}
            Part::Args => {
                let name = &line[..line.find(|c| !is_word(c)).unwrap_or(line.len())];
                let new = told.args.iter().position(|a| a.name.to_lowercase() == name.to_lowercase()).filter(|_| line[name.len()..].trim_start().starts_with('-'));
                match new {
                    Some(n) => { let a = &mut told.args[n]; (a.ty, a.text) = type_and_text(line[name.len()..].trim_start()[1..].trim_start()); now = Some(n) }
                    None => if let Some(n) = now { let a = &mut told.args[n]; go_on(&mut a.ty, &mut a.text, line) },
                }
            }
            Part::Result => match &mut told.result {
                None => told.result = Some(type_and_text(line.strip_prefix("- ").unwrap_or(line))),
                Some((ty, text)) => go_on(ty, text, line),
            },
        }
    }

    told.text = told.text.trim().into();
    told.example = told.example.trim_end().into();
    // lines of an example begin where the first of them does
    let margin = told.example.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    told.example = told.example.lines().map(|l| l.get(margin..).unwrap_or("")).collect::<Vec<_>>().join("\n");
    told
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(text: &str) -> Told { let m = crate::bsl::methods(text); told(&text.lines().collect::<Vec<_>>(), &m[0]) }
    #[test]
    fn a_remark_of_the_usual_layout() {
        let t = read("// Чужое.\n\n////////////\n// Делит строку на части.\n// Пустые пропускает.\n//\n// Параметры:\n//  Текст - Строка - что делить,\n//          по словам.\n//  Знак  - Строка\n//        - Массив - чем делить:\n//    * Код - Число\n//\n// Возвращаемое значение:\n//  Массив - части.\n//\n// Пример:\n//  А = Части(\"а\");\n//    Б();\n//\n&НаСервере\nФункция Части(Знач Текст, Знак = \",\") Экспорт\nКонецФункции");
        assert_eq!(t.text, "Делит строку на части. Пустые пропускает.");
        assert_eq!(t.args, [Arg { name: "Текст".into(), ty: "Строка".into(), text: "что делить, по словам.".into(), default: None }, Arg { name: "Знак".into(), ty: "Строка, Массив".into(), text: "чем делить:\n* Код - Число".into(), default: Some("\",\"".into()) }]);
        assert_eq!(t.result, Some(("Массив".into(), "части.".into())));
        assert_eq!(t.example, "А = Части(\"а\");\n  Б();");
    }
    #[test]
    fn without_a_remark() {
        let t = read("// Чужое\n\nПроцедура А(Б, В) Экспорт\nКонецПроцедуры");
        assert!(t.text.is_empty() && t.args.len() == 2 && t.result.is_none());
    }
}
