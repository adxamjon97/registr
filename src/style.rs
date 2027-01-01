//! The way code is written: a query is laid out clause by clause, a module gets even assignments, and small things are told of. The rules were chosen one by one by a person who writes 1C every day.
//! Nothing here changes what the code does: a query that is laid out has the same words in the same order, besides those that may be left out (`КАК`, `ВНЕШНЕЕ`, `ВОЗР`).
use crate::lexer::{lex, Tok};

/// A word, a number or a sign as it is written.
#[derive(Clone, Debug, PartialEq)]
struct Word { text: String, low: String, name: bool }
type W<'a> = &'a [Word];

const KEYS: &[&str] = &["выбрать", "разрешенные", "различные", "первые", "поместить", "из", "где", "сгруппировать", "по", "имеющие", "упорядочить", "итоги", "общие", "объединить", "все", "левое", "правое", "полное", "внутреннее", "внешнее", "соединение", "как", "и", "или", "не", "в", "между", "подобно", "спецсимвол", "есть", "null",
    "ссылка", "выбор", "когда", "тогда", "иначе", "конец", "убыв", "возр", "уничтожить", "истина", "ложь", "неопределено", "индексировать", "автоупорядочивание", "для", "изменения", "иерархии", "иерархия", "только", "периодами"];
/// Those that are followed by a bracket.
const CALLS: &[&str] = &["сумма", "количество", "минимум", "максимум", "среднее", "естьnull", "выразить", "значение", "тип", "типзначения", "датавремя", "год", "квартал", "месяц", "деньгода", "день", "неделя", "деньнедели", "час", "минута", "секунда", "началопериода", "конецпериода", "добавитькдате", "разностьдат", "подстрока", "представление", "представлениессылки", "окр", "цел", "длинастроки", "нрег", "врег", "лев", "прав", "сокрл", "сокрп", "сокрлп", "стрнайти", "стрзаменить", "детальныезаписи", "сгруппировано", "различные"];
const UNITS: &[&str] = &["секунда", "минута", "час", "день", "неделя", "декада", "месяц", "квартал", "полугодие", "год"];

fn words(text: &str) -> Option<Vec<Word>> {
    let t = lex(text, true).ok()?;
    let mut v = vec![];
    for (k, x) in t.iter().enumerate() {
        if matches!(x.tok, Tok::Eof) { break }
        let end = t.get(k + 1).filter(|n| !matches!(n.tok, Tok::Eof)).map_or(text.len(), |n| n.at as usize);
        let raw = &text[x.at as usize..end];
        // a line of slashes between queries is not a word
        let raw = if matches!(x.tok, Tok::Str(_)) { raw } else { raw.split("//").next().unwrap_or("") }.trim().trim_end_matches(['\u{feff}', '\u{200b}']).to_string();
        // `&Конец` and `Смена.Конец` are names, not keywords
        let name = matches!(x.tok, Tok::Ident(_));
        let mark = v.last().map_or("", |w: &Word| if name && matches!(w.text.as_str(), "&" | ".") { &w.text } else { "" });
        v.push(Word { low: format!("{mark}{}", raw.to_lowercase()), name, text: raw });
    }
    Some(v)
}
fn word(t: &str) -> Word { Word { text: t.into(), low: t.to_lowercase(), name: t.starts_with(char::is_alphabetic) } }

/// Words that may be left out are written, keywords are in capitals.
fn full(v: &mut Vec<Word>) {
    for k in 0..v.len() {
        // a name after a dot, after `КАК` or before a dot is not a keyword
        if !v[k].name || (k > 0 && matches!(v[k - 1].low.as_str(), "." | "&" | "как")) || v.get(k + 1).is_some_and(|n| n.text == ".") { continue }
        let (low, call) = (v[k].low.as_str(), v.get(k + 1).is_some_and(|n| n.text == "("));
        let unit = UNITS.contains(&low) && k > 0 && v[k - 1].text == "," && v.get(k + 1).is_some_and(|n| matches!(n.text.as_str(), ")" | ","));
        if KEYS.contains(&low) || (call && CALLS.contains(&low)) || unit { v[k].text = v[k].text.to_uppercase() }
    }
    let mut k = 0;
    while k < v.len() {
        if matches!(v[k].low.as_str(), "левое" | "правое" | "полное") && v.get(k + 1).is_some_and(|n| n.low == "соединение") { v.insert(k + 1, word("ВНЕШНЕЕ")) }
        // a name that follows a value or a table is its name
        let own = |n: usize| v[n].name && (!KEYS.contains(&v[n].low.as_str()) || (n > 0 && v[n - 1].text == "."));
        if k > 0 && own(k) && v[k - 1].text != "." && (own(k - 1) || matches!(v[k - 1].low.as_str(), ")" | "конец")) { v.insert(k, word("КАК")); k += 1 }
        k += 1;
    }
}

/// Parts between signs that stand outside brackets and outside `ВЫБОР … КОНЕЦ`.
fn split<'a>(v: W<'a>, at: &dyn Fn(&str) -> bool) -> Vec<W<'a>> {
    let (mut out, mut deep, mut from) = (vec![], 0i32, 0);
    let mut between = false;
    for (k, x) in v.iter().enumerate() {
        match x.low.as_str() { "(" | "выбор" => deep += 1, ")" => deep -= 1, "конец" if deep > 0 => deep -= 1, _ => {} }
        if deep > 0 { continue }
        if x.low == "между" { between = true; continue }
        // the second word of `МЕЖДУ … И …`
        if x.low == "и" && between { between = false; continue }
        if at(&x.low) && k >= from { out.push(&v[from..k]); from = if x.low == "," || x.low == ";" { k + 1 } else { k } }
    }
    out.push(&v[from..]);
    out.retain(|p| !p.is_empty());
    out
}
/// The place of the bracket that closes the one at `k`.
fn closes(v: W, k: usize) -> usize { let mut d = 0; for (n, x) in v.iter().enumerate().skip(k) { match x.text.as_str() { "(" => d += 1, ")" => { d -= 1; if d == 0 { return n } } _ => {} } } v.len().saturating_sub(1) }

struct Out { lines: Vec<String> }
impl Out {
    fn line(&mut self, deep: usize, t: &str) { self.lines.push("  ".repeat(deep) + t) }
    fn add(&mut self, t: &str) { if let Some(l) = self.lines.last_mut() { l.push_str(t) } }
    /// Words one after another; `ВЫБОР` and a query in brackets take lines of their own.
    fn flat(&mut self, deep: usize, v: W) {
        let mut k = 0;
        let mut was: Option<&Word> = None;
        let mut unary = false;
        while k < v.len() {
            let x = &v[k];
            let fresh = self.lines.last().is_none_or(|l| l.trim_start().is_empty()) || (k == 0 && self.lines.last().is_some_and(|l| l.ends_with(['(', ' '])));
            let tight = fresh || match (was.map(|w| w.text.as_str()), x.text.as_str()) {
                (_, "," | ")" | "." | ";") | (Some("(" | "." | "&"), _) => true,
                (Some(p), "(") => was.is_some_and(|w| w.name) && !(KEYS.contains(&p.to_lowercase().as_str()) && !CALLS.contains(&p.to_lowercase().as_str())),
                (Some("-" | "+"), _) => unary,
                _ => false,
            };
            if x.low == "выбор" && v.get(k + 1).is_some_and(|n| n.low == "когда" || n.name || n.text == "&") {
                let mut d = 0;
                let end = (k..v.len()).find(|n| { match v[*n].low.as_str() { "выбор" => d += 1, "конец" => d -= 1, _ => {} } d == 0 }).unwrap_or(v.len() - 1);
                if !tight { self.add(" ") }
                self.choice(deep, &v[k..=end]);
                (k, was, unary) = (end + 1, v.get(end), false);
                continue;
            }
            if x.text == "(" && v.get(k + 1).is_some_and(|n| n.low == "выбрать") {
                let end = closes(v, k);
                let start = self.lines.last().is_none_or(|l| l.trim_start().is_empty());
                let d = if start { deep } else { deep + 1 };
                if !start { self.line(d, "") }
                self.add("(");
                self.select(d, &v[k + 1..end]);
                self.add(")");
                (k, was, unary) = (end + 1, v.get(end), false);
                continue;
            }
            if !tight { self.add(" ") }
            unary = matches!(x.text.as_str(), "-" | "+") && was.is_none_or(|w| matches!(w.text.as_str(), "(" | "," | "=" | "<" | ">" | "<=" | ">=" | "<>" | "*" | "/" | "+" | "-") || KEYS.contains(&w.low.as_str()));
            self.add(&x.text);
            was = Some(x);
            k += 1;
        }
    }
    /// `ВЫБОР`, under it `КОГДА`, under that `ТОГДА`.
    fn choice(&mut self, deep: usize, v: W) {
        self.add("ВЫБОР");
        let body = &v[1..v.len() - 1];
        for p in split(body, &|w| matches!(w, "когда" | "тогда" | "иначе")) {
            match p[0].low.as_str() {
                "когда" | "иначе" => { self.line(deep + 1, ""); self.cond(deep + 2, p) }
                "тогда" => { self.line(deep + 2, ""); self.flat(deep + 2, p) }
                _ => { self.add(" "); self.flat(deep, p) }
            }
        }
        self.line(deep, "КОНЕЦ");
    }
    /// Conditions: each `И` begins a line, `ИЛИ` in brackets too.
    fn cond(&mut self, deep: usize, v: W) {
        for (k, p) in split(v, &|w| w == "и" || w == "или").into_iter().enumerate() {
            if k > 0 { self.line(deep, "") }
            // brackets round several conditions
            let open = p.iter().take_while(|w| matches!(w.low.as_str(), "и" | "или" | "не")).count();
            let group = p.get(open).is_some_and(|w| w.text == "(") && closes(p, open) == p.len() - 1 && p.get(open + 1).is_some_and(|w| w.low != "выбрать");
            let inner = if group { split(&p[open + 1..p.len() - 1], &|w| w == "и" || w == "или").len() } else { 0 };
            if inner > 1 {
                for w in &p[..open] { self.add(&w.text); self.add(" ") }
                self.add("(");
                self.cond(deep + 1, &p[open + 1..p.len() - 1]);
                self.add(")");
            } else { self.flat(deep, p) }
        }
    }
    /// A table with its name; what a virtual table is given stands line by line.
    fn table(&mut self, deep: usize, v: W) {
        let call = v.iter().position(|w| w.text == "(").filter(|k| *k > 0);
        let Some(a) = call else { return self.flat(deep, v) };
        let b = closes(v, a);
        self.flat(deep, &v[..=a]);
        let args = &v[a + 1..b];
        if args.iter().any(|w| w.text != ",") {
            let mut parts: Vec<W> = vec![];
            let (mut d, mut from) = (0, 0);
            for (k, w) in args.iter().enumerate() { match w.text.as_str() { "(" => d += 1, ")" => d -= 1, "," if d == 0 => { parts.push(&args[from..k]); from = k + 1 } _ => {} } }
            parts.push(&args[from..]);
            let n = parts.len();
            for (k, p) in parts.into_iter().enumerate() { self.line(deep + 1, ""); if !p.is_empty() { self.cond(deep + 2, p) } if k + 1 < n { self.add(",") } }
        } else { for (k, w) in args.iter().enumerate() { self.add(if k > 0 { " " } else { "" }); self.add(&w.text) } }
        self.add(")");
        if b + 1 < v.len() { self.add(" "); self.flat(deep, &v[b + 1..]) }
    }
    fn list(&mut self, deep: usize, v: W, one: &dyn Fn(&mut Out, W)) {
        let p = split(v, &|w| w == ",");
        let n = p.len();
        for (k, x) in p.into_iter().enumerate() { self.line(deep, ""); one(self, x); if k + 1 < n { self.add(",") } }
    }
    /// A whole query from `ВЫБРАТЬ` on, its first line goes on the last one.
    fn select(&mut self, deep: usize, v: W) {
        let mut first = true;
        // the beginnings of clauses, outside brackets
        let mut cuts = vec![];
        let mut d = 0;
        for (k, w) in v.iter().enumerate() {
            match w.low.as_str() { "(" | "выбор" => d += 1, ")" => d -= 1, "конец" if d > 0 => d -= 1, _ => {} }
            let after = v.get(k + 1).map_or("", |n| n.low.as_str());
            let named = k > 0 && matches!(v[k - 1].text.as_str(), "." | "&" | "КАК") || after == ".";
            if d == 0 && !named && (matches!(w.low.as_str(), "выбрать" | "поместить" | "из" | "где" | "имеющие" | "итоги" | "автоупорядочивание" | "объединить") || matches!((w.low.as_str(), after), ("сгруппировать" | "упорядочить" | "индексировать", "по") | ("для", "изменения"))) { cuts.push(k) }
        }
        cuts.push(v.len());
        for c in cuts.windows(2) {
            let p = &v[c[0]..c[1]];
            if !first { self.line(deep, "") }
            first = false;
            let head = match p[0].low.as_str() {
                "выбрать" => { let mut n = 1; while p.get(n).is_some_and(|w| matches!(w.low.as_str(), "разрешенные" | "различные")) { n += 1 } if p.get(n).is_some_and(|w| w.low == "первые") { n += 2 } n }
                "сгруппировать" | "упорядочить" | "индексировать" | "для" => 2,
                "объединить" => p.len(),
                _ => 1,
            }.min(p.len());
            self.flat(deep, &p[..head]);
            let rest = &p[head..];
            if rest.is_empty() { continue }
            match p[0].low.as_str() {
                "где" | "имеющие" => { self.line(deep + 1, ""); self.cond(deep + 1, rest) }
                "из" => self.from(deep + 1, rest),
                "итоги" => {
                    let by = split(rest, &|w| w == "по");
                    let (sums, by) = if by.len() == 2 { (by[0], by[1]) } else { (&rest[..0], by[0]) };
                    if by.first().is_none_or(|w| w.low != "по") { self.list(deep + 1, by, &|o, x| o.flat(deep + 1, x)); continue }
                    if !sums.is_empty() { self.list(deep + 1, sums, &|o, x| o.flat(deep + 1, x)) }
                    self.line(deep, "ПО");
                    self.list(deep + 1, &by[1..], &|o, x| o.flat(deep + 1, x));
                }
                _ => self.list(deep + 1, rest, &|o, x| o.item(deep + 1, x)),
            }
        }
    }
    /// A field; a long one is broken before `+`, `-` and its name.
    fn item(&mut self, deep: usize, v: W) {
        let mut probe = Out { lines: vec![String::new()] };
        probe.flat(0, v);
        if probe.lines.len() > 1 || probe.lines[0].chars().count() <= 90 { return self.flat(deep, v) }
        for (k, p) in split(v, &|w| matches!(w, "+" | "-" | "как")).into_iter().enumerate() { if k > 0 { self.line(deep + 1, "") } self.flat(deep + 1, p) }
    }
    fn from(&mut self, deep: usize, v: W) {
        let join = |k: usize| matches!(v[k].low.as_str(), "левое" | "правое" | "полное" | "внутреннее") || v[k].low == "соединение" && !matches!(v[k - 1].low.as_str(), "левое" | "правое" | "полное" | "внутреннее" | "внешнее");
        let (mut d, mut cuts) = (0, vec![(0, ' ')]);
        for (k, w) in v.iter().enumerate() {
            match w.text.as_str() { "(" => d += 1, ")" => d -= 1, _ => {} }
            if d != 0 || k == 0 || matches!(v[k - 1].text.as_str(), "." | "КАК") { continue }
            if w.text == "," { cuts.push((k, ',')) } else if join(k) { cuts.push((k, 'j')) } else if w.low == "по" { cuts.push((k, 'p')) }
        }
        for (n, (k, what)) in cuts.iter().enumerate() {
            let p = &v[*k..cuts.get(n + 1).map_or(v.len(), |c| c.0)];
            match what {
                'j' => {
                    let h = p.iter().position(|w| w.low == "соединение").map_or(p.len(), |x| x + 1);
                    self.line(deep + 1, ""); self.flat(deep + 1, &p[..h]);
                    self.line(deep + 1, ""); self.table(deep + 1, &p[h..]);
                }
                'p' => { self.line(deep + 1, ""); self.cond(deep + 2, p) }
                ',' => { self.add(","); self.line(deep, ""); self.table(deep, &p[1..]) }
                _ => { self.line(deep, ""); self.table(deep, p) }
            }
        }
    }
}

/// The names that fields and an order are given when they have none: of whole queries, not of those in brackets.
fn name_fields(q: Vec<Word>) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let (mut d, mut clause, mut from, mut branch) = (0i32, String::new(), 0, 0);
    let close = |out: &mut Vec<Word>, clause: &str, from: usize, branch: usize| {
        let p = &out[from.min(out.len())..];
        let Some(last) = p.last() else { return };
        match clause {
            // `Т.Товар` is called so by itself; a longer way would get a name that is not seen here
            "выбрать" if branch == 0 && p.len() == 3 && p[1].text == "." && p[0].name && p[2].name && p[2].low != "*" => { let n = p[2].text.clone(); out.extend([word("КАК"), word(&n)]) }
            "упорядочить" if !matches!(last.low.as_str(), "убыв" | "возр" | "иерархия" | "иерархии") => out.push(word("ВОЗР")),
            _ => {}
        }
    };
    let n = q.len();
    for (k, w) in q.iter().enumerate() {
        let dotted = k > 0 && matches!(q[k - 1].text.as_str(), "." | "&" | "КАК") || q.get(k + 1).is_some_and(|x| x.text == ".");
        let head = d == 0 && !dotted && matches!(w.low.as_str(), "поместить" | "из" | "где" | "имеющие" | "итоги" | "автоупорядочивание" | "объединить" | "сгруппировать" | "упорядочить" | "индексировать" | "выбрать" | "для");
        if d == 0 && (head || w.text == ",") { close(&mut out, &clause, from, branch) }
        match w.low.as_str() { "(" | "выбор" => d += 1, ")" => d -= 1, "конец" if d > 0 => d -= 1, _ => {} }
        if head { clause = w.low.clone(); if w.low == "объединить" { branch += 1 } }
        out.push(w.clone());
        if d == 0 && (head || matches!(w.text.as_str(), "," | "РАЗРЕШЕННЫЕ" | "РАЗЛИЧНЫЕ") || (w.low == "по" && clause == "упорядочить") || (k > 0 && q[k - 1].low == "первые")) { from = out.len() }
        if k + 1 == n { close(&mut out, &clause, from, branch) }
    }
    out
}

/// A query laid out; nothing when it is not a whole query in Russian words, has comments, or cannot be read.
pub fn query(text: &str) -> Option<String> {
    if text.lines().any(|l| l.contains("//") && !l.trim().chars().all(|c| c == '/')) || !crate::query::batch_ok(text).is_ok() { return None }
    let mut v = words(text)?;
    if !matches!(v.first()?.low.as_str(), "выбрать" | "уничтожить") { return None }
    full(&mut v);
    let mut o = Out { lines: vec![] };
    let mut all = vec![];
    let mut parts: Vec<Vec<Word>> = v.split(|w| w.text == ";").map(<[Word]>::to_vec).collect();
    if parts.last().is_some_and(Vec::is_empty) { parts.pop(); }
    for (k, p) in parts.into_iter().enumerate() {
        if k > 0 { o.line(0, ";"); o.line(0, "////////////////////////////////////////"); all.push(word(";")) }
        let p = name_fields(p);
        o.line(0, "");
        if p.first().is_some_and(|w| w.low == "уничтожить") { o.flat(0, &p) } else { o.select(0, &p) }
        all.extend(p);
    }
    for l in &mut o.lines { *l = l.trim_end().into() }
    let t = o.lines.join("\n");
    // the layout has lost and has invented nothing, and it is read
    (words(&t)? == all && crate::query::batch_ok(&t).is_ok()).then_some(t)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hint { pub line: usize, /** Letters from 1; 0, 0: the whole line. */ pub from: usize, pub to: usize, pub text: String }

/// A module written by the rules: two spaces for a step, queries laid out with full names of their tables, parts of a long method apart, `=` of neighbours one under another, an empty line after a query and after its parameters, no empty lines at the edges of a method, brackets after `Новый`. What cannot be read stays as it is.
pub fn module(text: &str) -> String {
    use crate::tongue::{Tongue::{Russian, Uzbek}, translate, uzbek};
    if let Some(own) = uzbek(text) { return translate(&module(&translate(text, Uzbek, Russian, &own)), Russian, Uzbek, &own) }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let was = text.replace("\r\n", "\n");
    let Some(t) = queries(&spaces(&was)).and_then(|t| brackets(&t)) else { return text.into() };
    let t = crate::paragraphs::apart(&t);
    let mut lines: Vec<String> = t.split('\n').map(String::from).collect();
    let inside = strings(&lines);
    edges(&mut lines, &inside);
    let inside = strings(&lines);
    crate::blanks::add(&mut lines, &inside);
    let inside = strings(&lines);
    align(&mut lines, &inside);
    crate::blanks::fill(&mut lines, &inside);
    let t = lines.join("\n");
    if t == was { return text.into() }
    t.replace('\n', eol)
}
/// The first line, from 1, that `module` would write in another way.
/// Tabs alone are no reason: modules of 1C have them.
pub fn differs(text: &str) -> Option<usize> { let (text, now) = (&spaces(text), module(text)); (now != *text).then(|| text.lines().zip(now.lines()).position(|(a, b)| a != b).map_or(1, |k| k + 1)) }
/// Edges of lines in spaces: two for a tab.
pub(crate) fn spaces(text: &str) -> String {
    let line = |line: &str| {
        let body = line.trim_start_matches([' ', '\t']);
        line[..line.len() - body.len()].replace('\t', "  ") + body
    };
    text.split_inclusive('\n').map(line).collect()
}
/// Lines that begin inside a string.
fn strings(l: &[String]) -> Vec<bool> {
    let mut open = false;
    l.iter().map(|l| {
        let was = open;
        if open && l.trim_start().starts_with("//") { return was }
        let (mut c, mut prev) = (l.chars().peekable(), ' ');
        while let Some(x) = c.next() { if x == '"' { open = !open } if !open && x == '/' && c.peek() == Some(&'/') && prev != '"' { break } prev = x }
        was
    }).collect()
}
fn queries(text: &str) -> Option<String> {
    let t = lex(text, false).ok()?;
    let mut out = String::new();
    let mut from = 0;
    for (k, x) in t.iter().enumerate() {
        let Tok::Str(s) = &x.tok else { continue };
        let head = s.trim_start().to_lowercase();
        if !head.starts_with("выбрать") && !head.starts_with("уничтожить") { continue }
        // a part of a longer text
        if [k.checked_sub(1), Some(k + 1)].into_iter().flatten().any(|n| t.get(n).is_some_and(|x| matches!(x.tok, Tok::P("+") | Tok::Str(_)))) { continue }
        let at = x.at as usize;
        let end = at + literal(&text[at..])?;
        let Some(q) = query(s) else { continue };
        let q = crate::aliases::full(&q).filter(|named| !is_named_elsewhere(&t, k, &named.short)).map_or(q, |named| named.text);
        let line = &text[text[..at].rfind('\n').map_or(0, |n| n + 1)..];
        let pad: String = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        // the text of a query stands two spaces deeper than its statement, in modules with tabs, too
        let pad = format!("{pad}  ");
        out.push_str(&text[from..at]);
        out.push('"');
        for l in q.split('\n') { out.push_str(&format!("\n{pad}|{}", l.replace('"', "\"\""))) }
        out.push_str(&format!("\n{pad}|\""));
        from = end;
    }
    out.push_str(&text[from..]);
    Some(out)
}
/// Another text of the module speaks of these names, `СтрЗаменить(Запрос.Текст, "Т.Код", …)`: they have to stay.
fn is_named_elsewhere(tokens: &[crate::lexer::Token], own: usize, short: &[String]) -> bool {
    let speaks = |text: &str| {
        let low = text.to_lowercase();
        short.iter().any(|name| low.match_indices(&format!("{name}.")).any(|(at, _)| !low[..at].ends_with(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '.' | '&'))))
    };
    let is_whole = |text: &str| query(text).is_some();
    tokens.iter().enumerate().any(|(index, token)| matches!(&token.tok, Tok::Str(text) if index != own && speaks(text) && !is_whole(text)))
}
/// The length of the string a text begins with.
fn literal(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    let mut k = 1;
    while k < b.len() {
        if b[k] == b'"' { if b.get(k + 1) == Some(&b'"') { k += 2; continue } return Some(k + 1) }
        k += 1;
    }
    None
}
fn brackets(text: &str) -> Option<String> {
    let t = lex(text, false).ok()?;
    let mut out = text.to_string();
    let low = |k: usize| match t.get(k).map(|x| &x.tok) { Some(Tok::Ident(s)) => s.low.to_string(), Some(Tok::P(p)) => p.to_string(), _ => String::new() };
    for k in (0..t.len()).rev() {
        if low(k) != "новый" || (k > 0 && low(k - 1) == ".") || !matches!(t.get(k + 1).map(|x| &x.tok), Some(Tok::Ident(_))) || !matches!(low(k + 2).as_str(), ";" | ")" | ",") { continue }
        if let Some(name) = t.get(k + 1).filter(|x| matches!(x.tok, Tok::Ident(_))) { out.insert_str((name.at + name.long) as usize, "()") }
    }
    Some(out)
}
fn begins(l: &str, w: &[&str]) -> bool { let l = l.trim_start().to_lowercase(); w.iter().any(|w| l.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))) }
fn edges(l: &mut Vec<String>, inside: &[bool]) {
    let mut gone = vec![];
    let mut k = 0;
    while k < l.len() {
        if !inside[k] && begins(&l[k], &["процедура", "функция", "асинх"]) {
            // the end of the heading: its brackets are closed
            let (mut d, mut n, mut seen) = (0i32, k, false);
            while n < l.len() { let code = l[n].split("//").next().unwrap_or(""); for c in code.chars() { match c { '(' => { d += 1; seen = true } ')' => d -= 1, _ => {} } } if seen && d <= 0 { break } n += 1 }
            let mut m = n + 1;
            while m < l.len() && l[m].trim().is_empty() { gone.push(m); m += 1 }
            k = m; continue;
        }
        if !inside[k] && begins(&l[k], &["конецпроцедуры", "конецфункции"]) { let mut m = k; while m > 0 && l[m - 1].trim().is_empty() && !inside[m - 1] { m -= 1; gone.push(m) } }
        k += 1;
    }
    gone.sort_unstable(); gone.dedup();
    for k in gone.into_iter().rev() { l.remove(k); }
}
/// `А.Б = …;` that is whole on its line: how wide its left part is.
fn assigns(l: &str) -> Option<(String, String, String)> {
    let pad: String = l.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
    let rest = &l[pad.len()..];
    let k = rest.find('=')?;
    let left = rest[..k].trim_end();
    if left.is_empty() || !left.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) { return None }
    let right = rest[k + 1..].trim();
    let code = lex(right, false).ok()?;
    matches!(code.iter().rev().nth(1).map(|t| &t.tok), Some(Tok::P(";"))).then(|| (pad, left.to_string(), right.to_string()))
}
fn align(l: &mut [String], inside: &[bool]) {
    let mut k = 0;
    while k < l.len() {
        let mut v = vec![];
        while let Some(x) = l.get(k + v.len()).filter(|_| !inside[k + v.len()]).and_then(|l| assigns(l)).filter(|x| v.first().is_none_or(|f: &(String, String, String)| f.0 == x.0)) { v.push(x) }
        if v.len() > 1 {
            let wide = v.iter().map(|x| x.1.chars().count()).max().unwrap_or(0);
            for (n, (pad, a, b)) in v.iter().enumerate() { l[k + n] = format!("{pad}{a}{} = {b}", " ".repeat(wide - a.chars().count())) }
        }
        k += v.len().max(1);
    }
}

/// How long a line may be, in columns.
pub const WIDE: usize = 120;
/// Lines that go past this column; the remark is on what is past it. A tab goes to its next stop of two.
pub fn long(text: &str, wide: usize) -> Vec<Hint> {
    let mut out = vec![];
    for (n, l) in text.lines().enumerate().filter(|(_, l)| l.len() > wide || l.contains('\t')) {
        let (mut col, mut past, mut letters) = (0, None, 0);
        for c in l.trim_end().chars() {
            letters += 1;
            col = if c == '\t' { (col / 2 + 1) * 2 } else { col + 1 };
            if col > wide { past.get_or_insert(letters); }
        }
        if let Some(from) = past { out.push(Hint { line: n + 1, from, to: letters + 1, text: t!("Строка длиннее {n} знаков", n = wide) }) }
    }
    out
}

/// What a person may write better himself: only told of, never changed.
pub fn hints(text: &str) -> Vec<Hint> {
    let Ok(t) = lex(text, false) else { return vec![] };
    let mut out = vec![];
    let lines: Vec<&str> = text.split('\n').collect();
    let low = |k: usize| match t.get(k).map(|x| &x.tok) { Some(Tok::Ident(s)) => s.low.to_string(), Some(Tok::P(p)) => p.to_string(), Some(Tok::Str(_)) => "\"".into(), _ => String::new() };
    let mut told = |k: usize, long: usize, text: String| {
        let at = t[k].at as usize;
        let from = text_col(lines.get(t[k].line as usize - 1).copied().unwrap_or(""), at, &lines, t[k].line as usize);
        out.push(Hint { line: t[k].line as usize, from, to: from + long, text });
    };
    let (mut plus, mut plus_line) = (0, 0);
    let mut catch: Option<(usize, bool)> = None;
    for k in 0..t.len() {
        let (w, next, after) = (low(k), low(k + 1), low(k + 2));
        let dotted = k > 0 && low(k - 1) == ".";
        if w == "=" && matches!(next.as_str(), "истина" | "ложь") && matches!(after.as_str(), "тогда" | "и" | "или" | ")" | ",") && (0..k).rev().take(12).any(|n| matches!(low(n).as_str(), "если" | "иначеесли" | "пока" | "и" | "или" | "не")) {
            told(k, 1, if next == "истина" { t!("Булево значение пишите без сравнения: «{code}»", code = "Если Значение Тогда").into() } else { t!("Булево значение пишите без сравнения: «{code}»", code = "Если Не Значение Тогда").into() });
        }
        if w == "функция" && !dotted {
            if let Some(Tok::Ident(s)) = t.get(k + 1).map(|x| &x.tok) { if s.low.starts_with("получить") && s.low.chars().count() > 8 { told(k + 1, s.name.chars().count(), t!("Функцию называют по тому, что она возвращает: без «{word}»", word = "Получить").into()) } }
        }
        if w == "окр" && next == "(" && !dotted {
            let (mut d, mut commas) = (0, 0);
            for n in k + 1..t.len() { match low(n).as_str() { "(" => d += 1, ")" => { d -= 1; if d == 0 { break } } "," if d == 1 => commas += 1, _ => {} } }
            if commas == 1 { told(k, 3, t!("Укажите режим округления: {word}", word = "РежимОкругления.Окр15как20").into()) }
        }
        if w == ";" { plus = 0 }
        if w == "+" && (next == "\"" || (k > 0 && low(k - 1) == "\"")) { if plus == 0 { plus_line = k } plus += 1; if plus == 3 { told(plus_line, 1, t!("Текст из нескольких частей проще собрать через {word}", word = "СтрШаблон").into()) } }
        if w == "исключение" && !dotted { catch = Some((k, false)) }
        if w == "вызватьисключение" { if let Some(c) = &mut catch { c.1 = true } }
        if w == "конецпопытки" { if let Some((n, false)) = catch.take() { if k == n + 1 { told(n, 10, t!("Ошибка здесь теряется: запишите её в журнал и вызовите исключение дальше").into()) } } catch = None }
        if matches!(w.as_str(), "процедура" | "функция") && !dotted && matches!(t.get(k + 1).map(|x| &x.tok), Some(Tok::Ident(_))) {
            let mut n = k + 1; let mut d = 0;
            while n < t.len() { match low(n).as_str() { "(" => d += 1, ")" => { d -= 1; if d == 0 { break } } _ => {} } n += 1 }
            if low(n + 1) == "экспорт" {
                let mut l = t[k].line as usize - 1;
                while l > 0 && lines[l - 1].trim_start().starts_with('&') { l -= 1 }
                if l == 0 || !lines[l - 1].trim_start().starts_with("//") { let Some(Tok::Ident(s)) = t.get(k + 1).map(|x| &x.tok) else { continue }; told(k + 1, s.name.chars().count(), t!("У экспортного метода нет описания: назначение, параметры, что возвращает").into()) }
            }
        }
    }
    out.sort_by_key(|h| (h.line, h.from));
    out
}
/// The letter of its line a byte of the text stands at, from 1.
fn text_col(line: &str, at: usize, lines: &[&str], n: usize) -> usize {
    let start: usize = lines[..n - 1].iter().map(|l| l.len() + 1).sum();
    line.get(..at.saturating_sub(start)).map_or(1, |s| s.chars().count() + 1)
}
