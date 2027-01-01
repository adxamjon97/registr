//! Full names for tables of a query: `Справочник.Товары КАК Т` becomes `Справочник.Товары КАК Товары`, and `Т.Код` becomes `Товары.Код`.
//! Only names of one or two letters are changed. What a query gives stays the same: its fields keep their names.
use crate::lexer::{lex, Tok, Token};

/// A name of one or two letters.
#[must_use]
pub fn is_short(low: &str) -> bool { low.chars().count() < 3 && !matches!(low, "ид" | "id") }

/// The text with full names and the short ones that were there.
#[derive(Clone, Debug, PartialEq)]
pub struct Named { pub text: String, pub short: Vec<String> }

/// One `ВЫБРАТЬ` with its sources; a query in brackets sees names of the one round it.
#[derive(Debug)]
struct Scope { parent: Option<usize>, depth: usize, is_from: bool }

/// `place`: the word after `КАК`.
#[derive(Debug)]
struct Table { scope: usize, place: usize, short: String, name: String }

struct Reader<'a> { words: &'a [Token], scopes: Vec<Scope>, /** The scope of each word. */ own: Vec<Option<usize>>, tables: Vec<Table> }

impl<'a> Reader<'a> {
    fn new(words: &'a [Token]) -> Self {
        let mut reader = Self { words, scopes: vec![], own: vec![], tables: vec![] };
        reader.read();
        reader
    }

    fn low(&self, index: usize) -> &str { match self.words.get(index).map(|word| &word.tok) { Some(Tok::Ident(name)) => &name.low, Some(Tok::P(sign)) => sign, _ => "" } }

    fn is_name(&self, index: usize) -> bool { matches!(self.words.get(index).map(|word| &word.tok), Some(Tok::Ident(_))) }

    /// The word before is a dot or `&`, so this one is a part of a longer name.
    fn is_part(&self, index: usize) -> bool { index > 0 && matches!(self.low(index - 1), "." | "&") }

    fn read(&mut self) {
        let (mut open, mut depth): (Vec<usize>, usize) = (vec![], 0);

        for index in 0..self.words.len() {
            let is_key = !self.is_part(index) && self.low(index + 1) != ".";
            match self.low(index) {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    while open.last().is_some_and(|scope| self.scopes[*scope].depth > depth) { open.pop(); }
                }
                ";" => { open.clear(); depth = 0 }
                // in braces fields are only named once more
                "выбрать" | "select" if is_key && (index == 0 || self.low(index - 1) != "{") => {
                    while open.last().is_some_and(|scope| self.scopes[*scope].depth >= depth) { open.pop(); }
                    self.scopes.push(Scope { parent: open.last().copied(), depth, is_from: false });
                    open.push(self.scopes.len() - 1);
                }
                word => if let Some(scope) = open.last().copied().filter(|scope| is_key && self.scopes[*scope].depth == depth) {
                    match word {
                        "из" | "from" => self.scopes[scope].is_from = true,
                        "где" | "where" | "сгруппировать" | "group" | "упорядочить" | "order" | "имеющие" | "having" | "объединить" | "union" | "итоги" | "totals" | "индексировать" | "index" | "автоупорядочивание" | "autoorder" => self.scopes[scope].is_from = false,
                        "как" | "as" if self.scopes[scope].is_from && self.is_name(index + 1) => self.table(scope, index),
                        _ => {}
                    }
                }
            }
            self.own.push(open.last().copied());
        }
    }

    /// `at`: the word `КАК` after a table.
    fn table(&mut self, scope: usize, at: usize) {
        let short = self.low(at + 1).to_string();
        let name = self.name_before(at).filter(|_| is_short(&short)).unwrap_or_else(|| short.clone());
        self.tables.push(Table { scope, place: at + 1, short, name });
    }

    /// What the table that ends before `at` may be called.
    fn name_before(&self, at: usize) -> Option<String> {
        let mut index = at.checked_sub(1)?;
        if self.low(index) == ")" {
            let mut depth = 0;
            loop {
                match self.low(index) { ")" => depth += 1, "(" => depth -= 1, _ => {} }
                if depth == 0 { break }
                index = index.checked_sub(1)?;
            }
            if matches!(self.low(index + 1), "выбрать" | "select") { return Some(if self.low(index + 1) == "select" { "NestedQuery" } else { "ВложенныйЗапрос" }.into()) }
            index = index.checked_sub(1)?;
        }

        let mut parts = vec![];
        loop {
            let Some(Tok::Ident(name)) = self.words.get(index).map(|word| &word.tok) else { return None };
            parts.push(name.name.to_string());
            if index < 2 || self.low(index - 1) != "." { break }
            index -= 2;
        }
        parts.reverse();
        // the kind of an object says nothing about what is in it
        if parts.len() > 1 { parts.remove(0); }
        // `ОстаткиТоваров.Остатки` is called `ОстаткиТоваров`
        if let [first, .., last] = parts.as_slice() { if first.to_lowercase().contains(&last.to_lowercase()) { parts.pop(); } }

        Some(parts.concat()).filter(|name| !is_short(&name.to_lowercase()))
    }

    fn is_inside(&self, inner: usize, outer: usize) -> bool {
        std::iter::successors(Some(inner), |scope| self.scopes[*scope].parent).any(|scope| scope == outer)
    }

    /// Two tables that are seen at one place cannot have one name, and a field without a table would be taken for it.
    fn settle(&mut self) {
        let fields: Vec<String> = (0..self.words.len())
            .filter(|index| self.is_name(*index) && !self.is_part(*index) && self.low(index + 1) != "." && (*index == 0 || !matches!(self.low(index - 1), "как" | "as")))
            .filter(|index| self.own[*index].is_some_and(|scope| !self.tables.iter().any(|table| table.scope == scope && table.place == index + 2)))
            .map(|index| self.low(index).to_string())
            .collect();

        for index in 0..self.tables.len() {
            let Table { scope, short, name, .. } = &self.tables[index];
            if short == &name.to_lowercase() { continue }
            let is_taken = |name: &str| {
                let low = name.to_lowercase();
                // those that come later have no names of their own yet
                let is_other = |(other, table): (usize, &Table)| other != index && (if other < index { table.name.to_lowercase() } else { table.short.clone() }) == low && (self.is_inside(*scope, table.scope) || self.is_inside(table.scope, *scope));
                fields.contains(&low) || self.tables.iter().enumerate().any(is_other)
            };
            let own = std::iter::once(name.clone()).chain((2..).map(|number| format!("{name}{number}"))).find(|name| !is_taken(name));
            if let Some(own) = own { self.tables[index].name = own }
        }
    }

    /// The table a name before a dot means.
    fn meant(&self, index: usize) -> Option<&Table> {
        std::iter::successors(self.own[index], |scope| self.scopes[*scope].parent)
            .find_map(|scope| self.tables.iter().find(|table| table.scope == scope && table.short == self.low(index)))
    }
}

/// Tables of a query with full names; nothing when all of them have such names or a name cannot be followed.
#[must_use]
pub fn full(text: &str) -> Option<Named> {
    let words = lex(text, true).ok()?;
    let mut reader = Reader::new(&words);
    reader.settle();

    let is_changed = |table: &&Table| table.short != table.name.to_lowercase();
    let mut short: Vec<String> = reader.tables.iter().filter(is_changed).map(|table| table.short.clone()).collect();
    short.sort_unstable();
    short.dedup();
    if short.is_empty() { return None }

    let mut places: Vec<(usize, &str)> = reader.tables.iter().filter(is_changed).map(|table| (table.place, table.name.as_str())).collect();
    for index in (0..words.len()).filter(|index| reader.is_name(*index) && !reader.is_part(*index) && reader.low(index + 1) == ".") {
        if !short.iter().any(|name| name == reader.low(index)) { continue }
        let table = reader.meant(index)?;
        if is_changed(&table) { places.push((index, &table.name)) }
    }
    places.sort_unstable();

    let (mut out, mut from) = (String::with_capacity(text.len() * 2), 0);
    for (index, name) in places {
        let word = &words[index];
        out.push_str(&text[from..word.at as usize]);
        out.push_str(name);
        from = (word.at + word.long) as usize;
    }
    out.push_str(&text[from..]);

    Some(Named { text: out, short })
}

/// Places of names of one or two letters that a query gives to its tables and fields.
#[must_use]
pub(crate) fn short_names(words: &[Token]) -> Vec<usize> {
    let low = |index: usize| match words.get(index).map(|word| &word.tok) { Some(Tok::Ident(name)) => &*name.low, Some(Tok::P(sign)) => sign, _ => "" };
    // `Устройства.ОС КАК ОС`: the field is called so where it is kept
    let is_own = |index: usize| index > 2 && low(index - 3) == "." && low(index - 2) == low(index);
    (1..words.len()).filter(|index| matches!(words[*index].tok, Tok::Ident(_)) && matches!(low(index - 1), "как" | "as") && is_short(low(*index)) && !is_own(*index)).collect()
}
