//! How hard a method is to follow: its cognitive complexity.
//! Each break of the straight way counts one, and one more for every block it stands in; a chain of the same `И` or `ИЛИ` counts once.
//! It is read from words, so a module that is being written has its numbers, too.
use crate::lexer::{lex, Tok, Token};

/// More than this is hard to follow.
pub const HARD: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { Branch, Loop, Error, Choice, Logic, Jump, Itself }

/// One reason; `line` from 1. `cost` has what the depth adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reason { pub line: usize, pub why: Why, pub cost: u32, pub depth: u32 }

/// `head`: the line of the name, `after`: the line where the heading ends, `end`: the last one; all from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burden { pub name: String, pub head: usize, pub after: usize, pub end: usize, pub reasons: Vec<Reason> }

impl Burden {
    #[must_use]
    pub fn sum(&self) -> u32 { self.reasons.iter().map(|reason| reason.cost).sum() }
    #[must_use]
    pub fn is_hard(&self) -> bool { self.sum() > HARD }
}

struct Words<'a>(&'a [Token]);

impl Words<'_> {
    fn low(&self, index: usize) -> &str {
        match self.0.get(index).map(|word| &word.tok) {
            Some(Tok::Ident(name)) if index == 0 || !matches!(self.0[index - 1].tok, Tok::P(".")) => &name.low,
            Some(Tok::P(sign)) => sign,
            _ => "",
        }
    }

    fn line(&self, index: usize) -> usize { self.0[index.min(self.0.len() - 1)].line as usize }

    /// Where the heading that begins at `from` ends.
    fn heading(&self, from: usize) -> usize {
        let mut depth = 0;
        for index in from..self.0.len() {
            match self.low(index) {
                "(" => depth += 1,
                ")" => { depth -= 1; if depth == 0 { return if matches!(self.low(index + 1), "экспорт" | "export") { index + 1 } else { index } } }
                _ => {}
            }
        }
        from
    }

    fn method(&self, from: usize) -> Option<(Burden, usize)> {
        let Some(Tok::Ident(name)) = self.0.get(from + 1).map(|word| &word.tok) else { return None };
        let after = self.heading(from);
        let mut burden = Burden { name: name.name.to_string(), head: self.line(from + 1), after: self.line(after), end: 0, reasons: vec![] };
        // for each open bracket: whether it is that of `?(`
        let (mut depth, mut open, mut chain) = (0_u32, vec![], vec![""]);

        let mut index = after + 1;
        while index < self.0.len() {
            let choices = u32::try_from(open.iter().filter(|is_choice| **is_choice).count()).unwrap_or(0);
            let mut tell = |why: Why, deep: u32| burden.reasons.push(Reason { line: self.line(index), why, cost: 1 + deep, depth: deep });
            match self.low(index) {
                "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" => { burden.end = self.line(index); return Some((burden, index)) }
                // the next method has begun: this one is not finished yet
                "процедура" | "функция" | "procedure" | "function" => { burden.end = self.line(index - 1); return Some((burden, index - 1)) }
                "если" | "if" => { tell(Why::Branch, depth); depth += 1; chain = vec![""] }
                "иначеесли" | "elsif" => { tell(Why::Branch, 0); chain = vec![""] }
                "иначе" | "else" => tell(Why::Branch, 0),
                "для" | "for" | "пока" | "while" => { tell(Why::Loop, depth); depth += 1; chain = vec![""] }
                "попытка" | "try" => depth += 1,
                "исключение" | "except" => tell(Why::Error, depth.saturating_sub(1)),
                "конецесли" | "endif" | "конеццикла" | "enddo" | "конецпопытки" | "endtry" => depth = depth.saturating_sub(1),
                "перейти" | "goto" => tell(Why::Jump, 0),
                "?" => tell(Why::Choice, depth + choices),
                word @ ("и" | "and" | "или" | "or") => {
                    let kind = if matches!(word, "и" | "and") { "и" } else { "или" };
                    if let Some(last) = chain.last_mut() { if *last != kind { *last = kind; tell(Why::Logic, 0) } }
                }
                "(" => { open.push(index > 0 && self.low(index - 1) == "?"); chain.push("") }
                ")" => { open.pop(); if chain.len() > 1 { chain.pop(); } }
                "," => if let Some(last) = chain.last_mut() { *last = "" },
                ";" => { open.clear(); chain = vec![""] }
                word if word == &*name.low && self.low(index + 1) == "(" => tell(Why::Itself, 0),
                _ => {}
            }
            index += 1;
        }

        burden.end = self.line(self.0.len() - 1);
        Some((burden, self.0.len()))
    }
}

/// Methods of a module in their order; nothing for a text that cannot be split into words.
#[must_use]
pub fn of(text: &str) -> Vec<Burden> {
    let Ok(tokens) = lex(text, false) else { return vec![] };
    let words = Words(&tokens);
    let (mut found, mut index) = (vec![], 0);

    while index < tokens.len() {
        if matches!(words.low(index), "процедура" | "функция" | "procedure" | "function") {
            if let Some((burden, end)) = words.method(index) { found.push(burden); index = end }
        }
        index += 1;
    }
    found
}
