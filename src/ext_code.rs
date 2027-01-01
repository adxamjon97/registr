//! Modules of extensions woven into the modules they extend, before anything is run: `&Перед`, `&После`, `&Вместо`, `&ИзменениеИКонтроль`.
//!
//! The text of the configuration stays in its lines: only the names in the declarations of extended methods change, `Имя` to `Имя__1`.
//! After it come methods with the old names, which call the others in the right order, and the texts of the extensions, each after a line that tells whose it is.
use crate::ext_xml::{Call, Glue};
use crate::lexer::{lex, Tok, Token};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// The beginning of a line that says where the next one comes from: its number in the module of the extension and the name of that. `=`: all lines up to the next mark are of that line.
pub(crate) const MARK: &str = "//#расширение ";
/// The last line of a woven module: errors of all the others are not searched for marks.
const END: &str = "//#расширения\n";
/// What both of them begin with.
const SIGN: &str = "//#расширени";
/// A text of an extension without lines that look like marks: it does not say itself whose code comes next.
fn unmarked(text: &str) -> String { text.split_inclusive('\n').map(|l| l.strip_prefix(SIGN).map_or(l.into(), |r| format!("// #расширени{r}"))).collect() }

/// Lines of a woven module that are texts of extensions, but of those that `free` names. What the weaving itself has written between them is of nobody.
pub(crate) fn lines_of(text: &str, free: impl Fn(&str) -> bool) -> Vec<Range<u32>> {
    if !text.ends_with(END) { return vec![] }
    let (mut out, mut from) = (vec![], None);
    for (n, l) in (1..).zip(text.lines()) {
        if !l.starts_with(SIGN) { continue }
        if let Some(from) = from.take() { out.push(from..n) }
        let who = l.strip_prefix(MARK).and_then(|m| m.split_once(' '));
        if who.is_some_and(|(number, who)| !number.starts_with('=') && !free(who)) { from = Some(n) }
    }
    out
}

/// The module of one extension, and what its forms want to be called together.
pub struct Part<'a> { pub who: &'a str, pub text: &'a str, pub glue: &'a [Glue] }

/// What is not as the extension wanted it, and which one that is.
#[derive(Clone, Debug, PartialEq)]
pub struct Note { pub who: String, pub text: String }

#[derive(Debug, Default)]
pub struct Woven { pub text: String, pub notes: Vec<Note> }

/// When the code of an extension runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hook { Before, After, Around, Change }

impl Hook {
    fn by_name(low: &str) -> Option<Self> {
        Some(match low {
            "перед" | "before" => Self::Before,
            "после" | "after" => Self::After,
            "вместо" | "around" => Self::Around,
            "изменениеиконтроль" | "changeandvalidate" => Self::Change,
            _ => return None,
        })
    }
    /// The word before a method: `&Вместо`.
    #[must_use]
    pub fn ru(self) -> &'static str { match self { Self::Before => "&Перед", Self::After => "&После", Self::Around => "&Вместо", Self::Change => "&ИзменениеИКонтроль" } }
}

/// A method in a text: its places and what stands around its name.
#[derive(Clone, Debug, Default)]
struct Method {
    name: String, low: String, line: u32,
    func: bool, later: bool, export: bool,
    /// Names of parameters, and all that stands between the brackets.
    params: Vec<String>, brackets: Range<usize>,
    /// `НаСервере` and the like.
    directives: Vec<String>, hooks: Vec<(Hook, String)>,
    at: Range<usize>, /** From the bracket to the last word. */ rest: Range<usize>,
}

impl Method {
    /// The beginning of a method with another name and the same parameters.
    fn head(&self, text: &str, name: &str, export: bool) -> String {
        let directives: String = self.directives.iter().map(|d| format!("&{d}\n")).collect();
        let later = if self.later { "Асинх " } else { "" };
        let export = if export && self.export { " Экспорт" } else { "" };
        format!("{directives}{later}{} {name}({}){export}\n", if self.func { "Функция" } else { "Процедура" }, &text[self.brackets.clone()])
    }
    fn end(&self) -> &'static str { if self.func { "КонецФункции\n" } else { "КонецПроцедуры\n" } }
    /// A call with the parameters of this one.
    fn call(&self, name: &str, later: bool) -> String {
        let wait = if self.later && later { "Ждать " } else { "" };
        format!("\t{}{wait}{name}({});\n", if self.func { "Возврат " } else { "" }, self.params.join(", "))
    }
}

#[derive(Debug, Default)]
struct Layout { methods: Vec<Method>, /** There are statements after the methods. */ body: bool }

impl Layout {
    fn find(&self, low: &str) -> Option<&Method> { self.methods.iter().find(|m| m.low == low) }
}

fn low(t: &Token) -> &str { if let Tok::Ident(s) = &t.tok { &s.low } else { "" } }
fn is(t: &Token, p: &str) -> bool { matches!(t.tok, Tok::P(x) if x == p) }
fn end_of(t: &Token) -> usize { t.at as usize + if let Tok::Ident(_) = &t.tok { t.long as usize } else { 1 } }

/// Where the methods stand in a text; branches of `#Если` that never work are not looked at.
fn layout(text: &str) -> Result<Layout, String> {
    let t = crate::parser::preprocess(lex(text, false)?, &mut vec![])?;
    let get = |i: usize| &t[i.min(t.len() - 1)];
    let starts = |i: usize| matches!(low(get(i)), "процедура" | "procedure" | "функция" | "function");
    let mut out = Layout::default();
    let (mut i, mut m) = (0, Method::default());

    loop {
        let now = get(i);
        if is(now, "&") {
            let Tok::Ident(name) = &get(i + 1).tok else { return Err(format!("строка {}: ожидается имя после &", now.line)) };
            i += 2;
            let mut target = None;
            if is(get(i), "(") {
                while !is(get(i), ")") {
                    match &get(i).tok { Tok::Str(s) => target = Some(s.trim().to_string()), Tok::Eof => return Err(format!("строка {}: ожидается )", now.line)), _ => {} }
                    i += 1;
                }
                i += 1;
            }
            match Hook::by_name(&name.low) { Some(h) => m.hooks.push((h, target.unwrap_or_default())), None => m.directives.push(name.name.to_string()) }
            continue;
        }
        if matches!(low(now), "асинх" | "async") && starts(i + 1) {
            m.later = true;
            i += 1;
            continue;
        }
        if matches!(low(now), "перем" | "var") {
            i += 1;
            loop {
                i += 1;
                if matches!(low(get(i)), "экспорт" | "export") { i += 1 }
                if !is(get(i), ",") { break }
                i += 1;
            }
            if is(get(i), ";") { i += 1 }
            m = Method::default();
            continue;
        }
        if !starts(i) {
            out.body = (i..t.len()).any(|i| !is(get(i), ";") && !matches!(get(i).tok, Tok::Eof));
            return Ok(out);
        }

        m.func = matches!(low(now), "функция" | "function");
        let name = get(i + 1);
        let Tok::Ident(s) = &name.tok else { return Err(format!("строка {}: ожидается имя метода", name.line)) };
        (m.name, m.low, m.line, m.at) = (s.name.to_string(), s.low.to_string(), name.line, name.at as usize..end_of(name));
        i += 2;
        if !is(get(i), "(") { return Err(format!("строка {}: ожидается (", get(i).line)) }
        let open = get(i).at as usize;
        let (mut deep, mut fresh) = (0, true);
        loop {
            let k = get(i);
            if matches!(k.tok, Tok::Eof) { return Err(format!("строка {}: ожидается )", name.line)) }
            if is(k, "(") { deep += 1 } else if is(k, ")") { deep -= 1 } else if is(k, ",") && deep == 1 { fresh = true }
            else if let Tok::Ident(s) = &k.tok { if fresh && !matches!(&*s.low, "знач" | "val") { m.params.push(s.name.to_string()); fresh = false } }
            if deep == 0 { break }
            i += 1;
        }
        m.brackets = open + 1..get(i).at as usize;
        i += 1;
        m.export = matches!(low(get(i)), "экспорт" | "export");
        let ends = if m.func { ["конецфункции", "endfunction"] } else { ["конецпроцедуры", "endprocedure"] };
        while !ends.contains(&low(get(i))) || is(get(i - 1), ".") {
            if matches!(get(i).tok, Tok::Eof) { return Err(format!("строка {}: у метода «{}» нет конца", m.line, m.name)) }
            i += 1;
        }
        m.rest = open..end_of(get(i));
        i += 1;
        if is(get(i), ";") { i += 1 }
        out.methods.push(std::mem::take(&mut m));
    }
}

/// A method of a module and what it is hooked on.
pub(crate) struct Told { pub name: String, pub line: u32, pub hooks: Vec<(Hook, String)> }
/// Methods of a module of an extension; none of one that cannot be read: a note says so.
pub(crate) fn methods(text: &str) -> Vec<Told> { layout(text).map(|l| l.methods.into_iter().map(|m| Told { name: m.name, line: m.line, hooks: m.hooks }).collect()).unwrap_or_default() }

/// Whether a module of an extension has something for a module of the configuration; one that cannot be read may have.
pub(crate) fn hooked(text: &str) -> bool { layout(text).is_ok_and(|l| l.methods.iter().any(|m| !m.hooks.is_empty())) }

/// The text without what stands between `#Вставка` or `#Удаление` and its end; the lines keep their numbers.
fn without(text: &str, gone: Hidden) -> String {
    let mut inside = false;
    text.split_inclusive('\n').map(|l| {
        let word = l.trim().trim_start_matches('\u{feff}').strip_prefix('#').map(|w| w.split("//").next().unwrap_or("").trim().to_lowercase()).unwrap_or_default();
        let mark = match (&*word, gone) {
            ("вставка" | "insert", Hidden::Insertions) | ("удаление" | "delete", Hidden::Deletions) => { inside = true; true }
            ("конецвставки" | "endinsert", Hidden::Insertions) | ("конецудаления" | "enddelete", Hidden::Deletions) => { inside = false; true }
            ("вставка" | "insert" | "удаление" | "delete" | "конецвставки" | "endinsert" | "конецудаления" | "enddelete", _) => true,
            _ => false,
        };
        if !mark && !inside { return l }
        &l[l.trim_end_matches(['\r', '\n']).len()..]
    }).collect()
}
#[derive(Clone, Copy, PartialEq)]
enum Hidden { Insertions, Deletions }

/// Whether two pieces of code say the same: spaces, ends of lines and remarks do not matter.
fn same(a: &str, b: &str) -> bool {
    fn one(a: &Tok, b: &Tok) -> bool {
        match (a, b) {
            (Tok::Ident(a), Tok::Ident(b)) => a.low == b.low,
            (Tok::Num(a), Tok::Num(b)) => a == b,
            (Tok::Str(a), Tok::Str(b)) | (Tok::Big(a), Tok::Big(b)) => a == b,
            (Tok::Pre(a), Tok::Pre(b)) => a.to_lowercase() == b.to_lowercase(),
            (Tok::Date(a), Tok::Date(b)) => a == b,
            (Tok::P(a), Tok::P(b)) => a == b,
            (Tok::Eof, Tok::Eof) => true,
            _ => false,
        }
    }
    let (Ok(a), Ok(b)) = (lex(a, false), lex(b, false)) else { return false };
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| one(&a.tok, &b.tok))
}

fn replaced(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|e| e.0.start);
    let (mut out, mut at) = (String::with_capacity(text.len() + 64 * edits.len()), 0);
    for (r, new) in edits {
        out += &text[at..r.start];
        out += &new;
        at = r.end;
    }
    out + &text[at..]
}
/// Places in a part of a text where one of these names is called.
fn calls(text: &str, part: Range<usize>, names: &[&str]) -> Vec<Range<usize>> {
    let Ok(t) = lex(&text[part.clone()], false) else { return vec![] };
    (0..t.len())
        .filter(|&i| names.contains(&low(&t[i])) && t.get(i + 1).is_some_and(|n| is(n, "(")) && !i.checked_sub(1).is_some_and(|p| is(&t[p], ".")))
        .map(|i| part.start + t[i].at as usize..part.start + end_of(&t[i]))
        .collect()
}
/// Names that nothing in the module has yet.
#[derive(Default)]
struct Names(HashSet<String>);
impl Names {
    fn free(&mut self, name: &str) -> String {
        let new = (1..).map(|n| format!("{name}__{n}")).find(|n| !self.0.contains(&n.to_lowercase())).unwrap_or_default();
        self.0.insert(new.to_lowercase());
        new
    }
}

/// An extension while it is woven: `text` has its deletions gone, `names` are those its methods get.
struct Own<'a> { who: &'a str, text: String, origin: String, layout: Layout, names: Vec<String>, edits: Vec<(Range<usize>, String)>, glue: &'a [Glue] }
/// A method of an extension that is to be called with another one.
#[derive(Clone, Copy)]
struct Tie { part: usize, method: usize, hook: Hook }

/// The module of the configuration with the modules of the extensions, in the order in which they are applied. A part that cannot be read is left out with a note.
pub fn weave(base: &str, parts: &[Part]) -> Woven {
    let mut notes = vec![];
    let plain = match layout(base) {
        Ok(l) => l,
        Err(x) => return Woven { text: base.into(), notes: parts.iter().map(|p| Note { who: p.who.into(), text: format!("модуль конфигурации не читается, расширение к нему не применено: {x}") }).collect() },
    };
    let mut names = Names(plain.methods.iter().map(|m| m.low.clone()).collect());

    let mut own: Vec<Own> = vec![];
    for p in parts {
        let text = unmarked(p.text.trim_start_matches('\u{feff}'));
        let (text, origin) = (without(&text, Hidden::Deletions), without(&text, Hidden::Insertions));
        // a fault of one extension must not break the module for all
        match layout(&text).and_then(|l| crate::parser::parse_module("", &text, &HashSet::new()).map(|_| l)) {
            Ok(layout) => own.push(Own { who: p.who, text, origin, layout, names: vec![], edits: vec![], glue: p.glue }),
            Err(x) => notes.push(Note { who: p.who.into(), text: format!("модуль расширения не читается: {x}") }),
        }
    }
    for p in &mut own { rename(p, &mut names, &mut notes) }

    // who has to do with which method of the configuration
    let mut order: Vec<String> = vec![];
    let mut ties: HashMap<String, Vec<Tie>> = HashMap::new();
    for (part, p) in own.iter().enumerate() {
        for (method, m) in p.layout.methods.iter().enumerate() {
            for (hook, target) in &m.hooks {
                let mut say = |text: String| notes.push(Note { who: p.who.into(), text });
                let key = target.to_lowercase();
                let Some(t) = plain.find(&key) else { say(format!("метод «{target}» не найден, {} метода «{}» не действует", hook.ru(), m.name)); continue };
                if matches!(hook, Hook::Before | Hook::After) && t.func { say(format!("{}(\"{target}\"): только для процедур, а это функция", hook.ru())); continue }
                if m.func != t.func { say(format!("{}(\"{target}\"): процедура и функция не заменяют друг друга", hook.ru())); continue }
                if m.params.len() != t.params.len() { say(format!("{}(\"{target}\"): у метода «{}» другое число параметров", hook.ru(), m.name)); continue }
                let here = ties.entry(key.clone()).or_default();
                if here.iter().any(|x| x.part == part && x.hook == *hook) { say(format!("{}(\"{target}\"): в расширении уже есть такой метод", hook.ru())); continue }
                if *hook == Hook::Change {
                    let origin = layout(&p.origin).ok().and_then(|l| Some(p.origin[l.find(&m.low)?.rest.clone()].to_string()));
                    if !origin.is_some_and(|o| same(&o, &base[t.rest.clone()])) { say(format!("Текст модуля для метода \"{}\" изменился", t.name)); continue }
                    if here.iter().any(|x| x.hook == Hook::Change) { say(format!("Метод \"{}\" уже изменен другим расширением", t.name)); continue }
                }
                if here.is_empty() { order.push(key) }
                here.push(Tie { part, method, hook: *hook });
            }
        }
    }
    order.retain(|k| !ties[k].is_empty());

    let mut made = String::new();
    let mut edits = vec![];
    for key in &order {
        let Some(t) = plain.find(key) else { continue };
        let ties = &ties[key];
        let old = names.free(&t.name);
        edits.push((t.at.clone(), old.clone()));
        // what is called now in place of the method
        let mut inner = (old, t.later);
        let named = |own: &[Own], x: &Tie| (own[x.part].names[x.method].clone(), own[x.part].layout.methods[x.method].later);
        if let Some(x) = ties.iter().find(|x| x.hook == Hook::Change) { inner = named(&own, x) }

        let mut steps: Vec<(usize, u32, String)> = vec![];
        for part in 0..own.len() {
            let of = |hook: Hook| ties.iter().find(|x| x.part == part && x.hook == hook);
            if let Some(x) = of(Hook::Around) {
                let p = &mut own[part];
                let places = calls(&p.text, p.layout.methods[x.method].rest.clone(), &["продолжитьвызов", "proceedwithcall"]);
                p.edits.extend(places.into_iter().map(|r| (r, inner.0.clone())));
                inner = named(&own, x);
            }
            if of(Hook::Before).is_none() && of(Hook::After).is_none() { continue }
            let line = of(Hook::Before).or(of(Hook::After)).map_or(1, |x| own[part].layout.methods[x.method].line);
            let call = |x: Option<&Tie>| x.map(|x| named(&own, x)).map_or(String::new(), |(n, later)| t.call(&n, later));
            let body = format!("{}{}{}", call(of(Hook::Before)), t.call(&inner.0, inner.1), call(of(Hook::After)));
            let name = names.free(&t.name);
            steps.push((part, line, format!("{}{body}{}", t.head(base, &name, false), t.end())));
            inner = (name, t.later);
        }
        let last = ties.iter().max_by_key(|x| x.part).copied();
        let (part, line) = last.map_or((0, 1), |x| (x.part, own[x.part].layout.methods[x.method].line));
        steps.push((part, line, format!("{}{}{}", t.head(base, &t.name, true), t.call(&inner.0, inner.1), t.end())));
        for (part, line, text) in steps { made += &format!("{MARK}={line} {}\n{text}", own[part].who) }
    }

    for p in &own {
        for g in p.glue {
            let Some(k) = p.layout.methods.iter().position(|m| m.low == g.ext.to_lowercase()) else { notes.push(Note { who: p.who.into(), text: format!("в модуле формы нет обработчика «{}»", g.ext) }); continue };
            let m = &p.layout.methods[k];
            let there = plain.find(&g.base.to_lowercase()).map(|b| (b.params.len(), b.later)).or_else(|| own.iter().flat_map(|p| p.glue).any(|x| x.name.eq_ignore_ascii_case(&g.base) || x.name.to_lowercase() == g.base.to_lowercase()).then_some((m.params.len(), m.later)));
            // the configuration calls its own handler with all that the event gives; one with fewer parameters gets fewer
            let to_base = there.filter(|_| g.call != Call::Override).map_or(String::new(), |(n, later)| Method { params: m.params.iter().take(n).cloned().collect(), ..m.clone() }.call(&g.base, later));
            let to_own = m.call(&p.names[k], m.later);
            let (one, two) = if g.call == Call::Before { (to_own, to_base) } else { (to_base, to_own) };
            made += &format!("{MARK}={} {}\n{}{one}{two}{}", m.line, p.who, m.head(&p.text, &g.name, false), m.end());
        }
    }

    let mut text = replaced(base, edits);
    if !text.is_empty() && !text.ends_with('\n') { text.push('\n') }
    if plain.body { text += ";\n" }
    text += &made;
    for p in own {
        let body = p.layout.body;
        text += &format!("{MARK}1 {}\n{}\n", p.who, replaced(&p.text, p.edits));
        if body { text += ";\n" }
    }
    text += END;
    if let Err(x) = crate::parser::parse_module("", &text, &HashSet::new()) {
        // nobody is left without the module of the configuration
        if crate::parser::parse_module("", base, &HashSet::new()).is_ok() {
            notes.extend(parts.iter().map(|p| Note { who: p.who.into(), text: format!("расширение модуля не применено: {x}") }));
            text = base.into();
        }
    }
    Woven { text, notes }
}
/// Gives the methods of an extension names that the module does not have yet.
fn rename(p: &mut Own, names: &mut Names, notes: &mut Vec<Note>) {
    let whole = 0..p.text.len();
    for m in &p.layout.methods {
        if names.0.insert(m.low.clone()) { p.names.push(m.name.clone()); continue }
        let new = names.free(&m.name);
        p.edits.push((m.at.clone(), new.clone()));
        if m.hooks.is_empty() {
            p.edits.extend(calls(&p.text, whole.clone(), &[&m.low]).into_iter().filter(|r| *r != m.at).map(|r| (r, new.clone())));
            notes.push(Note { who: p.who.into(), text: format!("метод «{}» уже есть в модуле: у расширения он работает только для своего кода, дайте ему имя с префиксом", m.name) });
        }
        p.names.push(new);
    }
}

/// The extension a line of a woven module comes from, and the number of the line in its own module.
pub fn place(text: &str, line: u32) -> Option<(String, u32)> {
    if !text.ends_with(END) { return None }
    let end = text.split_inclusive('\n').take(line as usize).map(str::len).sum();
    let at = text[..end].rfind(&format!("\n{MARK}")).map(|n| n + 1).or(text.starts_with(MARK).then_some(0))?;
    let mark = text[at..].lines().next()?;
    let (number, who) = mark.strip_prefix(MARK)?.split_once(' ')?;
    if let Some(n) = number.strip_prefix('=') { return Some((who.into(), n.parse().ok()?)) }
    let past = text[at..end].matches('\n').count() as u32;
    Some((who.into(), number.parse::<u32>().ok()? + past.checked_sub(2)?))
}
/// Lines that are of extensions: whose, the number in its own module, the number in the woven one. Headings made here are not among them.
#[must_use]
pub(crate) fn spread(text: &str) -> Vec<(&str, u32, u32)> {
    if !text.ends_with(END) { return vec![] }
    let mut out = vec![];
    let mut now: Option<(&str, u32)> = None;
    for (line, number) in text.lines().zip(1u32..) {
        if let Some(mark) = line.strip_prefix(MARK) { now = mark.split_once(' ').and_then(|(first, who)| Some((who, first.parse().ok()?))); continue }
        let Some((who, own)) = &mut now else { continue };
        out.push((*who, *own, number));
        *own += 1;
    }
    out
}
/// `ОбщийМодуль.Код(57)` as people know it: `Расширение ОбщийМодуль.Код(3)`.
pub(crate) fn told(shown: String, text: &str, line: u32) -> String {
    match place(text, line) {
        Some((who, own)) => format!("{who} {}", shown.replacen(&format!("({line})"), &format!("({own})"), 1)),
        None => shown,
    }
}

/// Where an extension already stands on a method: the line of its own one, counted from 1.
pub(crate) fn standing(extension: &str, method: &str) -> Option<u32> {
    let low = method.to_lowercase();
    layout(extension).ok()?.methods.into_iter().find(|own| own.hooks.iter().any(|(_, target)| target.to_lowercase() == low)).map(|own| own.line)
}
/// The text of a method for an extension that stands on `method` of the module `text`.
pub(crate) fn stub(text: &str, method: &str, name: &str, hook: Hook) -> Result<String, String> {
    let all = layout(text)?;
    let own = all.find(&method.to_lowercase()).ok_or_else(|| t!("В модуле нет метода «{name}»", name = method))?;
    if own.func && matches!(hook, Hook::Before | Hook::After) { return Err(t!("У функции бывает только «Вместо» и «Изменение и контроль»").into()) }
    // the platform wants the word of the hook next to the heading
    let head = own.head(text, name, false);
    let at = own.directives.iter().map(|directive| directive.len() + 2).sum::<usize>();
    let (directives, heading) = head.split_at(at);
    let begin = format!("{directives}{}(\"{}\")\n{heading}", hook.ru(), own.name);
    Ok(match hook {
        Hook::Change => {
            // from the bracket on the text is the same, or the platform refuses the extension
            let kind = if own.func { "Функция" } else { "Процедура" };
            let later = if own.later { "Асинх " } else { "" };
            format!("{directives}{}(\"{}\")\n{later}{kind} {name}{}\n", hook.ru(), own.name, &text[own.rest.clone()])
        }
        Hook::Around => format!("{begin}{}{}", own.call("ПродолжитьВызов", true), own.end()),
        Hook::Before | Hook::After => format!("{begin}\t\n{}", own.end()),
    })
}
