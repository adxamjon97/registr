//! A long method is read by its parts: what gets data, what goes through them, what gives the answer. An empty line stands between them.
//! Lines are only parted, never moved, and an empty line or a remark that a person has put there stays.
use crate::lexer::{lex, Tok, Token};

/// Methods shorter than this are one part.
const LONG: u32 = 8;

/// A statement of the method itself, not of a block inside it.
#[derive(Clone, Debug, Default)]
struct Statement { first: u32, last: u32, is_block: bool, has_query: bool, /** Names in its head: all of it when it is not a block. */ names: Vec<String>, /** The variable it gives a value to. */ gives: Option<String> }

impl Statement {
    fn is_long(&self) -> bool { self.is_block && self.last > self.first }
    fn uses(&self, name: &str) -> bool { self.names.iter().any(|own| own == name) }

    /// Whether `next` begins another part.
    fn is_apart_from(&self, next: &Statement) -> bool {
        let prepares = self.gives.as_deref().is_some_and(|name| next.uses(name));
        self.is_long() || (next.is_long() || next.has_query) && !prepares
    }
}

struct Method<'a> { words: &'a [Token] }

impl Method<'_> {
    fn low(&self, index: usize) -> &str { match self.words.get(index).map(|word| &word.tok) { Some(Tok::Ident(name)) => &name.low, Some(Tok::P(sign)) => sign, _ => "" } }

    /// Statements between the heading and the end of the method; nothing when something is not closed.
    fn statements(&self, text: &str) -> Vec<Statement> {
        let (mut found, mut depth, mut now) = (vec![], 0_usize, None::<Statement>);
        let mut is_head = true;

        for (index, word) in self.words.iter().enumerate() {
            if matches!(word.tok, Tok::Pre(_)) { return vec![] }
            let is_key = index == 0 || self.low(index - 1) != ".";
            let statement = now.get_or_insert_with(|| { is_head = true; Statement { first: word.line, ..Statement::default() } });
            match self.low(index) {
                "если" | "if" | "для" | "for" | "пока" | "while" | "попытка" | "try" if is_key => { depth += 1; statement.is_block = true }
                "тогда" | "then" | "цикл" | "do" if is_key => is_head = false,
                "конецесли" | "endif" | "конеццикла" | "enddo" | "конецпопытки" | "endtry" if is_key => { let Some(less) = depth.checked_sub(1) else { return vec![] }; depth = less }
                "=" if !statement.is_block && statement.gives.is_none() && !statement.names.is_empty() => statement.gives = statement.names.first().cloned(),
                _ => {}
            }
            if is_head { if let Tok::Ident(name) = &word.tok { if is_key { statement.names.push(name.low.to_string()) } } }
            let raw = &text[word.at as usize..(word.at + word.long) as usize];
            statement.last = word.line + u32::try_from(raw.trim_end().matches('\n').count()).unwrap_or(0);
            statement.has_query |= matches!(&word.tok, Tok::Str(_)) && raw.trim_end().contains('\n');
            if depth == 0 && self.low(index) == ";" { found.extend(now.take()) }
        }

        if depth == 0 { found.extend(now) } else { found.clear() }
        found
    }
}

/// The text with an empty line between parts of each long method.
#[must_use]
pub fn apart(text: &str) -> String {
    let Ok(words) = lex(text, false) else { return text.into() };
    let low = |index: usize| match &words[index].tok { Tok::Ident(name) if index == 0 || !matches!(words[index - 1].tok, Tok::P(".")) => &*name.low, _ => "" };
    let lines: Vec<&str> = text.split('\n').collect();
    let mut before = vec![];
    let mut index = 0;

    while index < words.len() {
        if !matches!(low(index), "процедура" | "функция" | "procedure" | "function") { index += 1; continue }
        let Some(end) = (index..words.len()).find(|place| matches!(low(*place), "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction")) else { break };
        let from = body(&words, index, end);
        if from < end && words[end].line.saturating_sub(words[from].line) >= LONG {
            let statements = Method { words: &words[from..end] }.statements(text);
            before.extend(statements.windows(2).filter(|pair| pair[0].is_apart_from(&pair[1])).filter_map(|pair| place(&lines, pair[0].last, pair[1].first)));
        }
        index = end + 1;
    }

    if before.is_empty() { return text.into() }
    let mut out = Vec::with_capacity(lines.len() + before.len());
    for (number, line) in lines.iter().enumerate() {
        if before.binary_search(&number).is_ok() { out.push("") }
        out.push(line);
    }
    out.join("\n")
}

/// The first word after the heading: its brackets, `Экспорт` and variables are passed.
fn body(words: &[Token], from: usize, end: usize) -> usize {
    let is_sign = |index: usize, sign: &str| matches!(&words[index].tok, Tok::P(own) if *own == sign);
    let is_word = |index: usize, names: &[&str]| matches!(&words[index].tok, Tok::Ident(name) if names.contains(&&*name.low));
    let (mut depth, mut index) = (0, from);

    while index < end {
        if is_sign(index, "(") { depth += 1 }
        if is_sign(index, ")") { depth -= 1; if depth == 0 { index += 1; break } }
        index += 1;
    }
    if index < end && is_word(index, &["экспорт", "export"]) { index += 1 }
    while index < end && is_word(index, &["перем", "var"]) {
        while index < end && !is_sign(index, ";") { index += 1 }
        index += 1;
    }
    index.min(end)
}

/// The line, from 0, that an empty one goes before: a remark stays with what it speaks of. Lines come from 1.
fn place(lines: &[&str], last: u32, next: u32) -> Option<usize> {
    let (last, next) = (last as usize, next as usize);
    let between = lines.get(last..next.checked_sub(1)?)?;
    (next > last && !between.iter().any(|line| line.trim().is_empty())).then_some(last)
}
