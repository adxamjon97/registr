//! A small reader of Markdown for the site: headings, lists, steps, tables, code, notes, links, pictures. Everything else is text, and all text is escaped: HTML inside of a file stays letters.
use super::icon;

pub fn esc(t: &str) -> String {
    let mut o = String::with_capacity(t.len() + 8);
    for c in t.chars() { match c { '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '"' => o += "&quot;", _ => o.push(c) } }
    o
}
/// Where a link leads; `None`: it is only text.
pub type Links<'a> = &'a dyn Fn(&str) -> Option<String>;
/// Words of the page the reader needs.
pub struct Labels<'a> { pub copy: &'a str, pub result: &'a str }
#[derive(Default, Debug)]
pub struct Page { /** `key: value` lines before the heading. */ pub keys: Vec<(String, String)>, pub title: String, /** The first paragraph. */ pub lead: String, pub html: String, /** Headings of the second level: id and text. */ pub heads: Vec<(String, String)>, pub pictures: Vec<String> }
impl Page { pub fn key(&self, k: &str) -> Option<&str> { self.keys.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) } }

/// Code, bold, links and pictures inside of a line.
pub fn inline(t: &str, links: Links) -> String {
    let mut o = String::new();
    let mut rest = t;
    let mut plain = String::new();
    while let Some(c) = rest.chars().next() {
        let found = match c {
            '`' => rest[1..].find('`').map(|e| (format!("<code>{}</code>", esc(&rest[1..1 + e])), e + 2)),
            '*' if rest.starts_with("**") => rest[2..].find("**").filter(|e| *e > 0).map(|e| (format!("<b>{}</b>", inline(&rest[2..2 + e], links)), e + 4)),
            '[' => rest.find("](").and_then(|m| { let e = rest[m..].find(')')? + m; (!rest[1..m].contains('[')).then(|| (link(&rest[1..m], &rest[m + 2..e], links), e + 1)) }),
            '\\' if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) => Some((esc(&rest[1..2]), 2)),
            _ => None,
        };
        match found {
            Some((h, n)) => { o += &esc(&std::mem::take(&mut plain)); o += &h; rest = &rest[n..] }
            None => { plain.push(c); rest = &rest[c.len_utf8()..] }
        }
    }
    o + &esc(&plain)
}
fn link(text: &str, to: &str, links: Links) -> String { match links(to) { Some(h) => format!("<a href=\"{}\"{}>{}</a>", esc(&h), if h.starts_with("https://") { " rel=\"noopener\"" } else { "" }, inline(text, links)), None => inline(text, links) } }
/// The text without marks: for a title and for the search.
pub fn plain(t: &str) -> String {
    let mut o = String::new();
    let mut rest = t;
    while let Some(k) = rest.find(['`', '*', '[']) {
        o += &rest[..k];
        rest = &rest[k..];
        if rest.starts_with('[') { if let (Some(m), Some(e)) = (rest.find("]("), rest.find(')')) { if m < e { o += &plain(&rest[1..m]); rest = &rest[e + 1..]; continue } } o.push('['); }
        rest = &rest[1..];
    }
    o + rest
}

const WORDS: &str = " если тогда иначе иначеесли конецесли для каждого из по цикл конеццикла пока процедура конецпроцедуры функция конецфункции возврат прервать продолжить попытка исключение конецпопытки вызватьисключение новый и или не истина ложь неопределено null перем экспорт знач асинх ждать выполнить добавитьобработчик удалитьобработчик if then else elsif endif for each in to do enddo while procedure endprocedure function endfunction return break continue try except endtry raise new and or not true false undefined var export val async await ";
/// Colours of code: `bsl` or a shell.
pub fn paint(code: &str, lang: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let (mut o, mut k) = (String::new(), 0);
    let mut put = |class: &str, t: String| if class.is_empty() { o += &esc(&t) } else { o += &format!("<span class=\"{class}\">{}</span>", esc(&t)) };
    // `bsl!`: how a function is called, its name in colour
    let bsl = lang.starts_with("bsl");
    let is_uzbek = bsl && crate::tongue::uzbek(code).is_some();
    while k < c.len() {
        let from = k;
        if (bsl && c[k] == '/' && c.get(k + 1) == Some(&'/')) || (!bsl && c[k] == '#' && (k == 0 || c[k - 1].is_whitespace())) {
            while k < c.len() && c[k] != '\n' { k += 1 }
            put("c", c[from..k].iter().collect());
        } else if bsl && (c[k] == '"' || c[k] == '\'') {
            k += 1;
            while k < c.len() && c[k] != c[from] { k += 1 }
            k = (k + 1).min(c.len());
            let text: String = c[from..k].iter().collect();
            if c[from] == '"' && crate::query_check::is_query(text.trim_matches(|letter: char| letter == '"' || letter == '|' || letter.is_whitespace())) { paint_query(&text, &mut put) } else { put("s", text) }
        } else if c[k].is_alphanumeric() || c[k] == '_' {
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') { k += 1 }
            let w: String = c[from..k].iter().collect();
            // a property may be called as a word of the language
            let key = (lang == "bsl!" && from == 0) || bsl && !(from > 0 && c[from - 1] == '.') && (WORDS.contains(&format!(" {} ", w.to_lowercase())) || is_uzbek && crate::tongue::is_word('k', &w));
            put(if key { "k" } else { "" }, w);
        } else { k += 1; put("", c[from].to_string()) }
    }
    o
}
const QUERY_WORDS: &str = " выбрать разрешенные различные первые как из где сгруппировать упорядочить по имеющие итоги общие возр убыв иерархия внутреннее левое правое полное внешнее соединение объединить все поместить индексировать уничтожить автоупорядочивание и или не в между подобно есть null истина ложь неопределено выбор когда тогда иначе конец ссылка выразить значение select allowed distinct top as from where group order by having totals overall asc desc inner left right full outer join on union all into and or not in between like is true false case when then else end refs cast value ";
/// A query that stands in a string: its words have the colour of words, the quotes and the `|` that of a string.
fn paint_query(text: &str, put: &mut dyn FnMut(&str, String)) {
    let letters: Vec<char> = text.chars().collect();
    let (mut at, mut is_line_start) = (0, false);
    let is_uzbek = crate::tongue::is_uzbek_query(text.trim_matches(|letter: char| letter == '"' || letter == '|' || letter.is_whitespace()));
    while at < letters.len() {
        let from = at;
        let letter = letters[at];
        let takes = |until: &dyn Fn(char) -> bool| letters[from + 1..].iter().position(|letter| until(*letter)).map_or(letters.len(), |length| from + 1 + length);
        at = if letter == '/' && letters.get(at + 1) == Some(&'/') { takes(&|letter| letter == '\n') } else if letter.is_alphanumeric() || matches!(letter, '_' | '&') { takes(&|letter| !letter.is_alphanumeric() && letter != '_') } else { at + 1 };
        let piece: String = letters[from..at].iter().collect();
        let is_word = !(from > 0 && letters[from - 1] == '.') && (QUERY_WORDS.contains(&format!(" {} ", piece.to_lowercase())) || is_uzbek && crate::tongue::is_query_word(&piece));
        put(if letter == '"' || is_line_start && letter == '|' { "s" } else if piece.starts_with("//") { "c" } else if is_word { "k" } else { "" }, piece);
        is_line_start = letter == '\n' || is_line_start && letter.is_whitespace();
    }
}
/// A box of code with its buttons; `says`: what it answered.
pub fn code(text: &str, lang: &str, says: Option<&str>, w: &Labels) -> String {
    let name = match lang.trim_end_matches('!') { "" => "", "bsl" => "BSL", x => x };
    let run = if says.is_some() { format!("<button data-r aria-expanded=\"false\">{}{}</button>", icon("play"), w.result) } else { String::new() };
    let out = says.map(|s| format!("<div class=\"out\">{}<b>{}</b></div>", icon("terminal"), esc(s))).unwrap_or_default();
    format!("<div class=\"cd\"><div class=\"hd\">{}<span class=\"sp\"></span><button data-c>{}<span>{}</span></button>{run}</div><pre tabindex=\"0\">{}</pre>{out}</div>\n", esc(name), icon("copy"), w.copy, paint(text, lang))
}
fn item(l: &str) -> Option<(bool, &str)> {
    let t = l.trim_start();
    if let Some(r) = t.strip_prefix("- ") { return Some((false, r)) }
    let n = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if n > 0 { t[n..].strip_prefix(". ").map(|r| (true, r)) } else { None }
}
fn indent(l: &str) -> usize { l.len() - l.trim_start().len() }
/// A list with what is inside of its items; gives the number of lines taken.
fn list(l: &[&str], links: Links, o: &mut String) -> usize {
    let (at, ordered) = (indent(l[0]), item(l[0]).is_some_and(|x| x.0));
    *o += if ordered { "<ol class=\"st\">" } else { "<ul>" };
    let mut k = 0;
    while k < l.len() {
        let Some((_, t)) = item(l[k]).filter(|_| indent(l[k]) == at) else { break };
        k += 1;
        let mut text = t.to_string();
        let mut inside = String::new();
        while k < l.len() && indent(l[k]) > at && !l[k].trim().is_empty() {
            if item(l[k]).is_some() { k += list(&l[k..], links, &mut inside) } else { text.push(' '); text += l[k].trim(); k += 1 }
        }
        *o += &format!("<li>{}{inside}</li>", inline(&text, links));
        // an empty line between items does not end a list
        if k + 1 < l.len() && l[k].trim().is_empty() && item(l[k + 1]).is_some_and(|x| x.0 == ordered) && indent(l[k + 1]) == at { k += 1 }
    }
    *o += if ordered { "</ol>\n" } else { "</ul>\n" };
    k
}
fn cells(l: &str) -> Vec<String> {
    let t = l.trim().trim_start_matches('|');
    let t = t.strip_suffix('|').unwrap_or(t);
    let (mut v, mut code) = (vec![String::new()], false);
    for c in t.chars() { match c { '`' => { code = !code; v.last_mut().unwrap().push(c) } '|' if !code => v.push(String::new()), _ => v.last_mut().unwrap().push(c) } }
    v.iter().map(|x| x.trim().to_string()).collect()
}
/// `first`: the number of the first heading, for ids that are the same in every language.
pub fn read(text: &str, first: usize, links: Links, w: &Labels) -> Page {
    let text = text.trim_start_matches('\u{feff}').replace('\r', "");
    let l: Vec<&str> = text.lines().collect();
    let mut p = Page::default();
    let mut k = 0;
    while k < l.len() && !l[k].starts_with('#') {
        match l[k].split_once(": ") { Some((a, b)) if l[..k].iter().all(|x| x.contains(": ") || x.is_empty()) && (a.starts_with("field ") || a.starts_with("move ") || !a.contains(['.', '`', '(', '['])) => p.keys.push((a.trim().into(), b.trim().into())), _ if l[k].is_empty() => {} _ => break }
        k += 1;
    }
    if !l.get(k).is_some_and(|x| x.starts_with("# ")) && !p.keys.is_empty() { p.keys.clear(); k = 0 }
    while k < l.len() {
        let t = l[k];
        if t.trim().is_empty() { k += 1; continue }
        if let Some(lang) = t.trim_start().strip_prefix("```") {
            let from = k + 1;
            k = from;
            while k < l.len() && !l[k].trim_start().starts_with("```") { k += 1 }
            let body = l[from..k].join("\n");
            p.html += &code(&body, lang.trim(), None, w);
            k += 1;
        } else if t.starts_with('#') {
            let n = t.chars().take_while(|c| *c == '#').count();
            let h = t[n..].trim();
            match n {
                1 if p.title.is_empty() => p.title = plain(h),
                1 | 2 => { let id = format!("s{}", first + p.heads.len()); p.html += &format!("<h2 id=\"{id}\">{}</h2>\n", inline(h, links)); p.heads.push((id, plain(h))) }
                _ => p.html += &format!("<h3>{}</h3>\n", inline(h, links)),
            }
            k += 1;
        } else if t.starts_with('>') {
            let from = k;
            while k < l.len() && l[k].starts_with('>') { k += 1 }
            let body = l[from..k].iter().map(|x| x[1..].trim()).collect::<Vec<_>>().join(" ");
            let (class, pic, body) = match body.strip_prefix('!') { Some(b) => ("nt", "triangle-alert", b.trim()), None => ("nt g", "lightbulb", body.as_str()) };
            p.html += &format!("<div class=\"{class}\">{}<div>{}</div></div>\n", icon(pic), inline(body, links));
        } else if item(t).is_some() { k += list(&l[k..], links, &mut p.html) }
        else if t.starts_with('|') && l.get(k + 1).is_some_and(|x| x.starts_with('|') && x.chars().all(|c| "|-: ".contains(c))) {
            p.html += "<table><thead><tr>";
            for c in cells(t) { p.html += &format!("<th scope=\"col\">{}</th>", inline(&c, links)) }
            p.html += "</tr></thead><tbody>";
            k += 2;
            while k < l.len() && l[k].starts_with('|') { p.html += "<tr>"; for c in cells(l[k]) { p.html += &format!("<td>{}</td>", inline(&c, links)) } p.html += "</tr>"; k += 1 }
            p.html += "</tbody></table>\n";
        } else if let Some((alt, file)) = t.trim().strip_prefix("![").and_then(|x| x.strip_suffix(')')).and_then(|x| x.split_once("](")) {
            // only a file beside the text
            if !file.contains(['/', '\\', ':']) { p.html += &format!("<div class=\"sh\"><img src=\"{}\" alt=\"{}\" loading=\"lazy\"></div>\n", esc(file), esc(alt)); p.pictures.push(file.into()) }
            k += 1;
        } else {
            let from = k;
            k += 1;
            while k < l.len() && !l[k].trim().is_empty() && !l[k].starts_with(['#', '>', '|']) && !l[k].starts_with("```") && item(l[k]).is_none() { k += 1 }
            let body = l[from..k].iter().map(|x| x.trim()).collect::<Vec<_>>().join(" ");
            if p.lead.is_empty() && p.html.is_empty() { p.lead = body } else { p.html += &format!("<p>{}</p>\n", inline(&body, links)) }
        }
    }
    p
}
