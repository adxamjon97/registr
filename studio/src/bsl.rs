//! What the studio knows about the text of a module, also when it has errors: colours, methods, completion, checks.
use registr::text::Text;
use std::collections::{HashMap, HashSet};

/// Numbers of colours, in the order of `colors` in the window.
pub const KW: u8 = 0;
pub const STR: u8 = 1;
pub const NUM: u8 = 2;
pub const COM: u8 = 3;
pub const FN: u8 = 4;
pub const PRE: u8 = 5;
pub const TYP: u8 = 6;

pub const KEYWORDS: &[&str] = &[
    "Процедура", "КонецПроцедуры", "Функция", "КонецФункции", "Если", "Тогда", "ИначеЕсли", "Иначе", "КонецЕсли",
    "Для", "Каждого", "Из", "По", "Пока", "Цикл", "КонецЦикла", "Продолжить", "Прервать", "Возврат", "Попытка",
    "Исключение", "КонецПопытки", "ВызватьИсключение", "Перем", "Экспорт", "Знач", "Новый", "Истина", "Ложь",
    "Неопределено", "NULL", "И", "Или", "Не", "Перейти", "Выполнить", "Асинх", "Ждать",
];
const KEYWORDS_EN: &[&str] = &[
    "procedure", "endprocedure", "function", "endfunction", "if", "then", "elsif", "else", "endif", "for", "each",
    "in", "to", "while", "do", "enddo", "continue", "break", "return", "try", "except", "endtry", "raise", "var",
    "export", "val", "new", "true", "false", "undefined", "null", "and", "or", "not", "goto", "execute", "async", "await",
];
/// Functions of the platform that the runtime has (see `builtins.rs`).
pub const FUNCTIONS: &[&str] = &[
    "Сообщить", "Строка", "Число", "Булево", "Дата", "Тип", "ТипЗнч", "ЗначениеЗаполнено", "Окр", "Цел", "Макс", "Мин",
    "СтрДлина", "СокрЛП", "СокрЛ", "СокрП", "ВРег", "НРег", "Лев", "Прав", "Сред", "СтрНайти", "СтрЗаменить",
    "СтрНачинаетсяС", "СтрЗаканчиваетсяНа", "ПустаяСтрока", "Символ", "КодСимвола", "СтрРазделить", "СтрСоединить",
    "СтрШаблон", "ТекущаяДата", "Год", "Месяц", "День", "Час", "Минута", "Секунда", "ДеньНедели", "ДобавитьМесяц",
    "НачалоДня", "НачалоМесяца", "НачалоКвартала", "НачалоГода", "НачалоНедели", "КонецДня", "КонецМесяца",
    "КонецКвартала", "КонецГода", "КонецНедели", "Формат", "НачатьТранзакцию", "ЗафиксироватьТранзакцию",
    "ОтменитьТранзакцию", "ТранзакцияАктивна", "ЗаполнитьЗначенияСвойств", "ИнформацияОбОшибке",
    "ПодробноеПредставлениеОшибки", "КраткоеПредставлениеОшибки",
];
pub const TYPES: &[&str] =
    &["Массив", "Структура", "Соответствие", "ТаблицаЗначений", "Запрос", "ОписаниеТипов", "КвалификаторыЧисла", "КвалификаторыСтроки", "ГенераторСлучайныхЧисел"];

pub fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

thread_local! {
    static WORDS: HashSet<String> = KEYWORDS.iter().map(|w| w.to_lowercase()).chain(KEYWORDS_EN.iter().map(|w| w.to_string())).chain(registr::tongue::words('k', registr::tongue::Tongue::Uzbek).into_iter().map(str::to_lowercase)).collect();
}
pub fn is_keyword(w: &str) -> bool { let w = w.to_lowercase(); WORDS.with(|k| k.contains(&w)) }

/// The highlighter for `CodeEditor`; state 1: the line begins inside a string.
pub fn highlight(line: &str, state: u32, out: &mut Vec<(usize, usize, u8)>) -> u32 {
    let mut i = 0;
    if state == 1 {
        let t = line.trim_start();
        let at = line.len() - t.len();
        if t.starts_with("//") { out.push((at, line.len(), COM)); return 1; }
        match string_end(line, at) {
            Some(e) => { out.push((at, e, STR)); i = e; }
            None => { out.push((at, line.len(), STR)); return 1; }
        }
    }
    let mut new = false;
    while let Some(c) = line[i..].chars().next() {
        let rest = &line[i..];
        if rest.starts_with("//") { out.push((i, line.len(), COM)); return 0; }
        if c == '"' {
            match string_end(line, i + 1) {
                Some(e) => { out.push((i, e, STR)); i = e; }
                None => { out.push((i, line.len(), STR)); return 1; }
            }
        } else if c == '\'' {
            let e = line[i + 1..].find('\'').map_or(line.len(), |x| i + 1 + x + 1);
            out.push((i, e, NUM));
            i = e;
        } else if (c == '#' || c == '&') && line[..i].trim().is_empty() {
            out.push((i, line.len(), PRE));
            return 0;
        } else if c.is_ascii_digit() {
            let n = rest.find(|x: char| !x.is_ascii_digit() && x != '.').unwrap_or(rest.len());
            out.push((i, i + n, NUM));
            i += n;
        } else if is_word(c) {
            let n = rest.find(|x| !is_word(x)).unwrap_or(rest.len());
            let w = &rest[..n];
            let after_dot = line[..i].trim_end().ends_with('.');
            let kind = if !after_dot && is_keyword(w) { Some(KW) }
                else if new { Some(TYP) }
                else if rest[n..].trim_start().starts_with('(') { Some(FN) }
                else { None };
            new = kind == Some(KW) && matches!(w.to_lowercase().as_str(), "новый" | "new" | "yangi");
            if let Some(k) = kind { out.push((i, i + n, k)) }
            i += n;
        } else { i += c.len_utf8() }
    }
    0
}
/// How a line begins for `paint`: outside a string, inside of a plain one, inside of a query, inside of one that has said nothing yet.
const OUTSIDE: u32 = 0;
const PLAIN: u32 = 1;
const IN_QUERY: u32 = 2;
const UNTOLD: u32 = 3;

/// `highlight` for the eye alone: a query that stands in a string has the colours of a query, its names those of ordinary text.
pub fn paint(line: &str, state: u32, out: &mut Vec<(usize, usize, u8)>) -> u32 {
    let mut spans = vec![];
    let is_open = highlight(line, u32::from(state != OUTSIDE), &mut spans) != 0;
    let mut now = state;
    for (index, (from, to, kind)) in spans.into_iter().enumerate() {
        if kind != STR { out.push((from, to, kind)); continue }
        let goes_on = index == 0 && state != OUTSIDE;
        if !goes_on { now = UNTOLD }
        // the quote or the `|` that a piece begins with, and the quote it ends with
        let begin = from + usize::from(line[from..to].starts_with(['"', '|']));
        let is_closed = !is_open || line[to..].chars().next().is_some();
        let end = if is_closed && to > begin && line[begin..to].ends_with('"') { to - 1 } else { to };
        let text = line[begin..end].trim_start();
        if now == UNTOLD && !text.is_empty() {
            let word = text.split(|letter| !is_word(letter)).next().unwrap_or("").to_lowercase();
            now = if matches!(word.as_str(), "выбрать" | "уничтожить" | "select" | "drop" | "tanla" | "yöqot") { IN_QUERY } else { PLAIN };
        }
        if now != IN_QUERY { out.push((from, to, STR)); continue }
        if begin > from { out.push((from, begin, STR)) }
        let mut inside = vec![];
        query(&line[begin..end], &mut inside);
        out.extend(inside.into_iter().map(|(from, to, kind)| (begin + from, begin + to, kind)));
        if end < to { out.push((end, to, STR)) }
    }
    if is_open { now } else { OUTSIDE }
}
/// Words of a query, as a person sees one in the talk with the helper.
const QUERY: &[&str] = &[
    "выбрать", "разрешенные", "разрешённые", "различные", "первые", "как", "из", "где", "сгруппировать", "упорядочить", "по", "имеющие", "итоги", "общие", "возр", "убыв", "иерархии", "иерархия",
    "внутреннее", "левое", "правое", "полное", "внешнее", "соединение", "объединить", "все", "поместить", "индексировать", "уничтожить", "автоупорядочивание", "и", "или", "не", "в", "между", "подобно", "есть", "null", "истина", "ложь", "неопределено",
    "выбор", "когда", "тогда", "иначе", "конец", "ссылка", "выразить", "значение",
    "select", "allowed", "distinct", "top", "as", "from", "where", "group", "order", "by", "having", "totals", "overall", "asc", "desc", "inner", "left", "right", "full", "outer", "join", "on", "union", "all", "into", "and", "or", "not", "in", "between", "like", "is", "true", "false", "case", "when", "then", "else", "end", "refs", "cast", "value",
];
/// Colours of one line of a query.
pub fn query(line: &str, out: &mut Vec<(usize, usize, u8)>) {
    let mut i = 0;
    while let Some(c) = line[i..].chars().next() {
        let rest = &line[i..];
        if rest.starts_with("//") { out.push((i, line.len(), COM)); return }
        let from = i;
        if c == '"' { i = string_end(line, i + 1).unwrap_or(line.len()); out.push((from, i, STR)) }
        else if c == '&' { i += 1 + rest[1..].find(|x| !is_word(x)).unwrap_or(rest.len() - 1); out.push((from, i, PRE)) }
        else if c.is_ascii_digit() { i += rest.find(|x: char| !x.is_ascii_digit() && x != '.').unwrap_or(rest.len()); out.push((from, i, NUM)) }
        else if is_word(c) {
            i += rest.find(|x| !is_word(x)).unwrap_or(rest.len());
            let after_dot = line[..from].ends_with('.');
            let low = line[from..i].to_lowercase();
            if !after_dot && (QUERY.contains(&low.as_str()) || registr::tongue::is_word('q', &low)) { out.push((from, i, KW)) } else if !after_dot && line[i..].starts_with('(') { out.push((from, i, FN)) }
        } else { i += c.len_utf8() }
    }
}
/// The byte after the closing quote; `""` is a quote in the text.
fn string_end(line: &str, from: usize) -> Option<usize> {
    let mut i = from;
    loop {
        i += line[i..].find('"')? + 1;
        if !line[i..].starts_with('"') { return Some(i); }
        i += 1;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Method { pub name: String, pub params: String, pub func: bool, pub export: bool, pub line: usize, pub end: usize }

/// Methods of a module by its lines: works for a text with errors too.
pub fn methods(text: &str) -> Vec<Method> {
    let mut out: Vec<Method> = vec![];
    let mut open = false;
    let mut head = false;
    for (n, l) in text.split('\n').enumerate() {
        let mut t = l.trim_start();
        // most lines are of no interest: a cheap look at the first letter
        if !head && !t.starts_with(['П', 'п', 'Ф', 'ф', 'К', 'к', 'А', 'а', 'P', 'p', 'F', 'f', 'E', 'e', 'A', 'a']) { continue; }
        if head {
            if let Some(m) = out.last_mut() {
                m.params = format!("{} {}", m.params, cut_comment(l).trim());
                head = finish(m);
            }
            continue;
        }
        let word = |t: &str| { let n = t.find(|c| !is_word(c)).unwrap_or(t.len()); (t[..n].to_lowercase(), n) };
        let (mut w, mut k) = word(t);
        if matches!(w.as_str(), "асинх" | "async") { t = t[k..].trim_start(); (w, k) = word(t); }
        match w.as_str() {
            "процедура" | "функция" | "procedure" | "function" | "amal" | "funksiya" => {
                let r = t[k..].trim_start();
                let e = r.find(|c| !is_word(c)).unwrap_or(r.len());
                if e == 0 { continue; }
                let mut m = Method { name: r[..e].into(), params: cut_comment(&r[e..]).trim().into(), func: w.starts_with(['ф', 'f']), export: false, line: n + 1, end: n + 1 };
                head = finish(&mut m);
                out.push(m);
                open = true;
            }
            "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom" if open => { if let Some(m) = out.last_mut() { m.end = n + 1 } open = false; }
            _ => {}
        }
    }
    out
}
/// Leaves only what is in the brackets; true: the closing one is on a line below.
fn finish(m: &mut Method) -> bool {
    let (mut depth, mut quote) = (0, false);
    for (i, c) in m.params.char_indices() {
        match c {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => {
                depth -= 1;
                if depth == 0 {
                    let tail = m.params[i + 1..].to_lowercase();
                    m.export = tail.split(|c| !is_word(c)).any(|w| w == "экспорт" || w == "export" || w == "eksport");
                    m.params.truncate(i + 1);
                    return false;
                }
            }
            _ => {}
        }
    }
    depth > 0
}
/// The line without its `//` comment.
pub fn cut_comment(l: &str) -> &str {
    let mut quote = false;
    for (i, c) in l.char_indices() {
        if c == '"' { quote = !quote }
        if !quote && l[i..].starts_with("//") { return &l[..i]; }
    }
    l
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem { pub line: usize, /** Letters from 1; 0, 0: the whole line. */ pub from: usize, pub to: usize, pub warn: bool, pub text: String }
/// What is wrong in a query of a module: a warning, for the text may still be changed before it runs.
impl From<registr::query_check::Fault> for Problem { fn from(f: registr::query_check::Fault) -> Self { Self { line: f.line, from: f.from, to: f.to, warn: true, text: f.text } } }
/// A standard that is not kept: its number and its title, the page of the standard says the rest.
impl From<registr::standards::Finding> for Problem {
    fn from(finding: registr::standards::Finding) -> Self {
        let title = registr::docs::rules::find(finding.rule).map_or("", |rule| crate::reference::say(&rule.title));
        Self { line: finding.line as usize, from: 0, to: 0, warn: true, text: format!("{}: {title}", finding.rule) }
    }
}

/// Exported methods of the common modules, by lower-case names.
pub type Exports = HashMap<String, HashSet<String>>;

/// Errors of a module. `context`: names that the module of an object sees.
pub fn check(text: &str, context: &HashSet<Text>, exports: &Exports) -> Vec<Problem> {
    let mut out = vec![];
    if let Err(x) = registr::parser::parse_module("", text, context) {
        let (line, t) = x.strip_prefix("строка ").and_then(|r| r.split_once(": ")).and_then(|(n, t)| Some((n.parse().ok()?, t.to_string()))).unwrap_or((1, x));
        let mut c = t.chars();
        let t = c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        out.push(Problem { line, from: 0, to: 0, warn: false, text: t });
    }
    let mut seen = HashMap::new();
    for m in methods(text) {
        if let Some(first) = seen.insert(m.name.to_lowercase(), m.line) {
            out.push(Problem { line: m.line, from: 0, to: 0, warn: false, text: format!("Метод «{}» уже есть в строке {first}", m.name) });
        }
    }
    for (line, at, module, method) in module_calls(text) {
        let Some(e) = exports.get(&module.to_lowercase()) else { continue };
        if e.contains(&method.to_lowercase()) { continue; }
        out.push(Problem { line, from: at, to: at + method.chars().count(), warn: false, text: format!("В общем модуле «{module}» нет экспортного метода «{method}»") });
    }
    out.sort_by_key(|p| p.line);
    out
}
/// Places like `Имя.Метод(`: line, letter of the method, both names. Not inside strings and comments.
fn module_calls(text: &str) -> Vec<(usize, usize, &str, &str)> {
    let mut out = vec![];
    let (mut state, mut spans) = (0, vec![]);
    for (n, l) in text.split('\n').enumerate() {
        spans.clear();
        state = highlight(l, state, &mut spans);
        for &(a, b, k) in &spans {
            if k != FN || !l[..a].ends_with('.') { continue; }
            let left = &l[..a - 1];
            let name = &left[left.rfind(|c| !is_word(c)).map_or(0, |i| i + left[i..].chars().next().map_or(1, char::len_utf8))..];
            let before = left[..left.len() - name.len()].trim_end();
            if !name.is_empty() && !before.ends_with('.') { out.push((n + 1, l[..a].chars().count() + 1, name, &l[a..b])) }
        }
    }
    out
}

/// The word at a place (letters from 1), what stands before its dot, and whether it is called.
pub fn word_at(line: &str, col: usize) -> (String, Option<String>) {
    let c: Vec<char> = line.chars().collect();
    let mut a = (col.max(1) - 1).min(c.len());
    let mut b = a;
    while a > 0 && is_word(c[a - 1]) { a -= 1 }
    while b < c.len() && is_word(c[b]) { b += 1 }
    let word = c[a..b].iter().collect();
    let owner = (a > 0 && c[a - 1] == '.').then(|| { let e = a - 1; let mut s = e; while s > 0 && is_word(c[s - 1]) { s -= 1 } c[s..e].iter().collect() });
    (word, owner)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn colours(l: &str, s: u32) -> (Vec<(&str, u8)>, u32) {
        let mut v = vec![];
        let e = highlight(l, s, &mut v);
        (v.into_iter().map(|(a, b, k)| (&l[a..b], k)).collect(), e)
    }
    #[test]
    fn colours_of_lines() {
        assert_eq!(colours("Если А.Если > 10.5 Тогда // да", 0).0, [("Если", KW), ("10.5", NUM), ("Тогда", KW), ("// да", COM)]);
        assert_eq!(colours("З = Новый Запрос(\"а\"\"б\");", 0).0, [("Новый", KW), ("Запрос", TYP), ("\"а\"\"б\"", STR)]);
        assert_eq!(colours("Т = \"ВЫБРАТЬ // не комментарий", 0), (vec![("\"ВЫБРАТЬ // не комментарий", STR)], 1));
        assert_eq!(colours("\t// комментарий внутри", 1), (vec![("// комментарий внутри", COM)], 1));
        assert_eq!(colours("\t|ИЗ А\"; Б(1);", 1), (vec![("|ИЗ А\"", STR), ("Б", FN), ("1", NUM)], 0));
        assert_eq!(colours("&НаСервере", 0).0, [("&НаСервере", PRE)]);
        assert_eq!(colours("Х = '20260101';", 0).0, [("'20260101'", NUM)]);
    }
    #[test]
    fn a_query_in_a_string_has_its_colours() {
        let lines = ["Запрос = Новый Запрос(\"", "  |ВЫБРАТЬ", "  |  Товары.Код КАК Код", "  // пояснение", "  |ИЗ", "  |  Справочник.Товары КАК Товары", "  |ГДЕ Товары.Код = &Код\");", "Текст = \"из жизни\";"];
        let mut state = 0;
        let seen: Vec<Vec<(&str, u8)>> = lines.iter().map(|line| { let mut spans = vec![]; state = paint(line, state, &mut spans); spans.into_iter().map(|(from, to, kind)| (&line[from..to], kind)).collect() }).collect();
        assert_eq!(seen[0], [("Новый", KW), ("Запрос", TYP), ("\"", STR)], "the string begins");
        assert_eq!(seen[1], [("|", STR), ("ВЫБРАТЬ", KW)], "the first word tells that it is a query");
        assert_eq!(seen[2], [("|", STR), ("КАК", KW)], "names are ordinary text");
        assert_eq!(seen[3], [("// пояснение", COM)], "a remark between");
        assert_eq!(seen[6], [("|", STR), ("ГДЕ", KW), ("&Код", PRE), ("\"", STR)], "a parameter and the end of the string");
        assert_eq!(seen[7], [("\"из жизни\"", STR)], "an ordinary string stays one");
        let mut spans = vec![];
        assert_eq!(paint("Т = \"ВЫБРАТЬ 1 КАК А\"; Б = \"или\"", 0, &mut spans), 0, "both strings are closed");
        assert_eq!(spans.iter().map(|span| span.2).collect::<Vec<_>>(), [STR, KW, NUM, KW, STR, STR], "a query in one line, then a plain string");
    }
    #[test]
    fn methods_of_a_broken_module() {
        let t = "Процедура А(Б = \")\", В) Экспорт // Экспорт\n\tЕсли\nКонецПроцедуры\nАсинх Функция Г(\n\tЗнач Д, // первый\n\tЕ)\nКонецФункции\nФункция Ж() // Экспорт\n";
        let m = methods(t);
        assert_eq!(m.iter().map(|m| (m.name.as_str(), m.params.as_str(), m.func, m.export, m.line, m.end)).collect::<Vec<_>>(),
            [("А", "(Б = \")\", В)", false, true, 1, 3), ("Г", "( Знач Д, Е)", true, false, 4, 7), ("Ж", "()", true, false, 8, 8)]);
    }
    #[test]
    fn problems() {
        let e: Exports = [("тест".to_string(), HashSet::from(["продать".to_string()]))].into();
        let c = HashSet::new();
        assert_eq!(check("Процедура А()\n\tТест.Продать(1);\n\tБ.Тест.Нет();\n\t// Тест.Нет();\n\tС = \"Тест.Нет()\";\nКонецПроцедуры", &c, &e), []);
        let p = check("Процедура А()\n\tТест.Нет();\nКонецПроцедуры\nПроцедура а()\nКонецПроцедуры", &c, &e);
        assert_eq!(p.iter().map(|p| (p.line, p.from, p.to)).collect::<Vec<_>>(), [(2, 7, 10), (4, 0, 0)]);
        let p = check("Процедура А()\n\tЕсли Б Тогда\nКонецПроцедуры", &c, &e);
        assert_eq!((p.len(), p[0].line), (1, 3), "{p:?}");
        assert!(!p[0].text.contains("Sym"), "{}", p[0].text);
    }
    #[test]
    fn words() {
        assert_eq!(word_at("\tТест.Продать(1)", 9), ("Продать".into(), Some("Тест".into())));
        assert_eq!(word_at("\tТест.Продать(1)", 3), ("Тест".into(), None));
        assert_eq!(word_at("", 1), ("".into(), None));
    }
    #[test]
    fn uzbek_words_have_their_colours() {
        assert_eq!(colours("Agar Цена > 1 Unda", 0).0.iter().filter(|x| x.1 == KW).map(|x| x.0).collect::<Vec<_>>(), ["Agar", "Unda"]);
        let (line, mut spans) = ("А = Yangi Sörov(\"TANLA Т.Имя MANBA Hujjat.Т\");", vec![]);
        paint(line, 0, &mut spans);
        assert_eq!(spans.iter().filter(|span| span.2 == KW).map(|span| &line[span.0..span.1]).collect::<Vec<_>>(), ["Yangi", "TANLA", "MANBA"]);
        let found = methods("Amal А()\nAmalTamom\nFunksiya Б(В) Eksport\nFunksiyaTamom");
        assert_eq!(found.iter().map(|m| (m.name.as_str(), m.func, m.export, m.end)).collect::<Vec<_>>(), [("А", false, false, 2), ("Б", true, true, 4)]);
    }
}
