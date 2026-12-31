//! Modules in another language of the person who writes: words of the language, of queries and well-known functions are shown in Uzbek or English, the file keeps its own.
//! Names that a person gave are never translated. A name that looks like a word of the language shown has `@` in front there.
use crate::fast::{letter, letter_or_digit, low};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

/// A language that modules may be written or shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tongue { Russian, English, Uzbek }

impl Tongue {
    /// By its code: `ru`, `en`, `uz`.
    #[must_use]
    pub fn named(code: &str) -> Option<Tongue> {
        match code { "ru" => Some(Tongue::Russian), "en" => Some(Tongue::English), "uz" => Some(Tongue::Uzbek), _ => None }
    }

    /// Its code.
    #[must_use]
    pub fn code(self) -> &'static str { match self { Tongue::Russian => "ru", Tongue::English => "en", Tongue::Uzbek => "uz" } }

    /// The language most words of a module are in: Russian or English, for files know no other.
    #[must_use]
    pub fn of(text: &str) -> Tongue {
        let count = |tongue: Tongue| text.split(|sign: char| !letter_or_digit(sign)).filter(|word| BOOK.find('k', tongue, &low(word)).is_some()).count();
        if count(Tongue::English) > count(Tongue::Russian) { Tongue::English } else { Tongue::Russian }
    }

    fn column(self) -> usize { self as usize }
}

/// The mark of a name that must not be read as a word.
const MARK: char = '@';

type Row = [&'static str; 3];

/// The words by their kind, language and small letters.
struct Book(HashMap<(char, Tongue), HashMap<String, Row>>);

static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let mut book: HashMap<(char, Tongue), HashMap<String, Row>> = HashMap::new();
    let mut kind = ' ';

    for line in include_str!("tongue.txt").lines().filter(|line| !line.starts_with('#')) {
        if let Some(name) = line.strip_prefix('[') { kind = name.chars().next().unwrap_or(' '); continue }
        let mut cells = line.split('|');
        let (Some(russian), Some(english), Some(uzbek)) = (cells.next(), cells.next(), cells.next()) else { continue };
        for tongue in [Tongue::Russian, Tongue::English, Tongue::Uzbek] {
            let row = [russian, english, uzbek];
            book.entry((kind, tongue)).or_default().entry(low(row[tongue.column()])).or_insert(row);
        }
    }
    Book(book)
});

impl Book {
    fn find(&self, kind: char, tongue: Tongue, word: &str) -> Option<Row> { self.0.get(&(kind, tongue))?.get(word).copied() }
}

/// One change of a text: the place in the old text and what stands there now.
pub type Edit = (Range<usize>, String);

/// Names that are known to be a person's own.
#[derive(Clone, Debug, Default)]
pub struct Own { /** Methods the module declares, in small letters. */ pub methods: HashSet<String>, /** Common modules, in small letters: their methods are not those of the language. */ pub modules: HashSet<String> }

/// The module in another language.
#[must_use]
pub fn translate(text: &str, from: Tongue, to: Tongue, own: &Own) -> String { apply(text, &edits(text, from, to, own)) }

/// The text with these changes, which stand in their order.
#[must_use]
pub fn apply(text: &str, edits: &[Edit]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (place, word) in edits {
        out.push_str(&text[done..place.start]);
        out.push_str(word);
        done = place.end;
    }
    out.push_str(&text[done..]);
    out
}

/// The place in the old text of what stands at `at` in the new one. Inside a changed word: its beginning.
#[must_use]
pub fn place_before(edits: &[Edit], at: usize) -> usize {
    let mut moved = 0isize;
    for (place, word) in edits {
        let start = place.start.saturating_add_signed(moved);
        if at < start { break }
        if at < start + word.len() { return place.start }
        moved += word.len() as isize - place.len() as isize;
    }
    at.saturating_add_signed(-moved)
}

/// A piece of code that a program has written in Russian, in the language of the module it goes to.
#[must_use]
pub fn like(module: &str, piece: String) -> String {
    if uzbek(module).is_some() { translate(&piece, Tongue::Russian, Tongue::Uzbek, &Own::default()) } else { piece }
}

/// Words of a kind in a language, as they are written.
pub fn words(kind: char, tongue: Tongue) -> Vec<&'static str> {
    let mut words: Vec<_> = BOOK.0.get(&(kind, tongue)).into_iter().flat_map(HashMap::values).map(|row| row[tongue.column()]).collect();
    words.sort_unstable();
    words
}

/// A word of one of these kinds, in Uzbek, as it is in Russian; the first kind that has it.
#[must_use]
pub fn russian(kinds: &str, word: &str) -> Option<&'static str> { let word = low(word); kinds.chars().find_map(|kind| BOOK.find(kind, Tongue::Uzbek, &word)).map(|row| row[0]) }

/// A word of one of these kinds, in Russian, as it is in Uzbek.
#[must_use]
pub fn in_uzbek(kinds: &str, word: &str) -> Option<&'static str> { let word = low(word); kinds.chars().find_map(|kind| BOOK.find(kind, Tongue::Russian, &word)).map(|row| row[2]) }

/// Whether a word in small letters is one of this kind in Uzbek.
#[must_use]
pub fn is_word(kind: char, word: &str) -> bool { BOOK.find(kind, Tongue::Uzbek, word).is_some() }

/// What has to change for the module to be in another language.
#[must_use]
pub fn edits(text: &str, from: Tongue, to: Tongue, own: &Own) -> Vec<Edit> {
    if from == to { return vec![] }
    let mut reader = Reader { text, from, to, own, methods: methods(text, from), edits: vec![], is_loud: false };
    reader.methods.extend(own.methods.iter().cloned());
    reader.module();
    reader.edits
}

/// A module that is written in Uzbek, and the methods it declares; `None`: it is in another language. A text without key words is told by its functions.
#[must_use]
pub fn uzbek(text: &str) -> Option<Own> {
    let (mut keys, mut others, mut calls) = (0, 0, 0);
    for line in text.lines() {
        let line = line.trim_start_matches(|sign: char| sign.is_whitespace() || matches!(sign, '\u{feff}' | '&' | '#'));
        // Russian lines, most of them all, need no search
        if !line.starts_with(|sign: char| sign.is_ascii_alphabetic() || matches!(sign, 'Ö' | 'ö' | 'Ç' | 'ç' | 'Ş' | 'ş')) { others += usize::from(line.starts_with(letter)); continue }
        let word = low(line.split(|sign: char| !letter_or_digit(sign)).next().unwrap_or(""));
        let is = |kind: char, tongue: Tongue| BOOK.find(kind, tongue, &word).is_some();
        if is('k', Tongue::Uzbek) || is('d', Tongue::Uzbek) { keys += 1 } else if is('k', Tongue::English) || is('d', Tongue::English) { others += 1 } else { calls += usize::from(is('f', Tongue::Uzbek) && line[word.len()..].trim_start().starts_with('(')) }
    }
    // names of a Russian module may begin its lines, too: its key words are Russian
    let is_uzbek = keys > 0 && !has_foreign_keys(text) || keys + calls > 0 && others == 0;
    is_uzbek.then(|| Own { methods: methods(text, Tongue::Uzbek), modules: HashSet::new() })
}
/// Whether lines begin with key words of files of 1C more often than with those in Uzbek.
fn has_foreign_keys(text: &str) -> bool {
    let first = |line: &str| low(line.trim_start_matches(|sign: char| sign.is_whitespace() || matches!(sign, '\u{feff}' | '&' | '#')).split(|sign: char| !letter_or_digit(sign)).next().unwrap_or(""));
    let count = |tongue: Tongue| text.lines().map(first).filter(|word| BOOK.find('k', tongue, word).is_some()).count();
    count(Tongue::Uzbek) <= count(Tongue::Russian) + count(Tongue::English)
}

/// Whether the text of a query begins with an Uzbek word.
#[must_use]
pub fn is_uzbek_query(text: &str) -> bool {
    let first = text.lines().map(str::trim_start).find(|line| !line.is_empty() && !line.starts_with("//")).unwrap_or("");
    if !first.starts_with(['T', 't', 'Y', 'y']) { return false }
    let word = low(first.split(|sign: char| !letter_or_digit(sign)).next().unwrap_or(""));
    BOOK.find('q', Tongue::Uzbek, &word).is_some_and(|row| matches!(row[0], "Выбрать" | "Уничтожить"))
}

/// What has to change for the text of a query in Uzbek, one that stands in no module, to be in another language.
#[must_use]
pub fn query_edits(text: &str, to: Tongue) -> Vec<Edit> {
    let own = Own::default();
    let mut reader = Reader { text, from: Tongue::Uzbek, to, own: &own, methods: HashSet::new(), edits: vec![], is_loud: false };
    reader.query(0..text.len(), "\"");
    reader.edits
}

/// The text of a query in Uzbek in another language; `None`: it is not in Uzbek.
#[must_use]
pub fn translate_query(text: &str, to: Tongue) -> Option<String> { is_uzbek_query(text).then(|| apply(text, &query_edits(text, to))) }

/// Whether a word in small letters is one of queries in Uzbek.
#[must_use]
pub fn is_query_word(word: &str) -> bool { BOOK.find('q', Tongue::Uzbek, word).is_some() }

/// The Uzbek name of a method or a function of the language, in small letters: a person may have a method of the same name.
#[must_use]
pub fn uzbek_name(russian: &str) -> Option<String> { ['m', 'f'].into_iter().find_map(|kind| BOOK.find(kind, Tongue::Russian, russian)).map(|row| low(row[2])) }

/// Names of methods the module declares, in small letters.
fn methods(text: &str, from: Tongue) -> HashSet<String> {
    let begins = |word: &str| BOOK.find('k', from, &low(word)).is_some_and(|row| matches!(row[0], "Процедура" | "Функция"));
    text.lines().filter_map(|line| {
        let mut words = line.split(|sign: char| !letter_or_digit(sign)).filter(|word| !word.is_empty());
        words.find(|word| begins(word))?;
        words.next().map(low)
    }).collect()
}

struct Reader<'t> { text: &'t str, from: Tongue, to: Tongue, own: &'t Own, methods: HashSet<String>, edits: Vec<Edit>, /** Words of the query that is read are in capital letters. */ is_loud: bool }

/// What stood before a word.
#[derive(Clone, Copy, PartialEq)]
enum Before<'t> { Nothing, Sign(char), Word(&'t str) }

impl<'t> Reader<'t> {
    fn sign(&self, at: usize) -> Option<char> { self.text[at..].chars().next() }
    fn while_true(&self, at: usize, is_wanted: impl Fn(char) -> bool) -> usize { self.text[at..].char_indices().find(|(_, sign)| !is_wanted(*sign)).map_or(self.text.len(), |(index, _)| at + index) }
    fn line_end(&self, at: usize) -> usize { self.text[at..].find('\n').map_or(self.text.len(), |index| at + index) }
    /// The first sign after a word that is not a space.
    fn next_sign(&self, at: usize) -> Option<char> { self.text[at..].chars().find(|sign| !sign.is_whitespace()) }

    /// Where a string that begins at `at` ends: the place of its closing quote.
    fn string_end(&self, at: usize) -> usize {
        let mut place = at + 1;
        loop {
            let Some(index) = self.text[place..].find('"') else { return self.text.len() };
            if !self.text[place + index + 1..].starts_with('"') { return place + index }
            place += index + 2;
        }
    }

    fn module(&mut self) {
        let text = self.text;
        let mut at = 0;
        let (mut before, mut earlier) = (Before::Nothing, Before::Nothing);

        while let Some(sign) = self.sign(at) {
            let end = match sign {
                '/' if text[at..].starts_with("//") => { at = self.line_end(at); continue }
                '#' => { at = self.directive(at); continue }
                '&' => { let end = self.while_true(at + 1, letter_or_digit); self.word(at + 1..end, &['d']); end }
                '"' => { let end = self.string_end(at); if is_query(&text[at + 1..end], self.from) { self.query(at + 1..end, "\"\"") } (end + 1).min(text.len()) }
                '\'' => text[at + 1..].find('\'').map_or(text.len(), |index| at + index + 2),
                MARK => { self.unmark(at); self.marked(at) }
                _ if letter(sign) => {
                    let end = self.while_true(at, letter_or_digit);
                    self.name(at..end, before, earlier);
                    (earlier, before) = (before, Before::Word(&text[at..end]));
                    at = end;
                    continue
                }
                _ if sign.is_ascii_digit() => self.while_true(at, letter_or_digit),
                _ if sign.is_whitespace() => { at += sign.len_utf8(); continue }
                _ => at + sign.len_utf8(),
            };
            if sign == MARK { (earlier, before) = (before, Before::Word(text[at..end].trim_start_matches(MARK))) } else { (earlier, before) = (before, Before::Sign(sign)) }
            at = end;
        }
    }

    /// `#Если`, `#Область`: the name of a region is a person's own.
    fn directive(&mut self, at: usize) -> usize {
        let line = self.line_end(at);
        let mut place = self.while_true(at + 1, |sign| sign == ' ' || sign == '\t');
        let mut is_first = true;
        while place < line {
            let end = self.while_true(place, letter_or_digit).min(line);
            if end == place { place += self.sign(place).map_or(1, char::len_utf8); continue }
            let word = low(&self.text[place..end]);
            self.word(place..end, &['d']);
            if is_first && BOOK.find('d', self.from, &word).is_some_and(|row| row[0] == "Область") { return line }
            (is_first, place) = (false, end);
        }
        line
    }

    /// A word of a module outside strings.
    fn name(&mut self, place: Range<usize>, before: Before<'t>, earlier: Before<'t>) {
        let word = low(&self.text[place.clone()]);
        let next = self.next_sign(place.end);
        let is_key = |name: Before, wanted: &[&str]| matches!(name, Before::Word(name) if BOOK.find('k', self.from, &low(name)).is_some_and(|row| wanted.contains(&row[0])));

        if before == Before::Sign('.') {
            let is_foreign = matches!(earlier, Before::Word(module) if self.own.modules.contains(&low(module)));
            if next == Some('(') && !is_foreign { self.word(place, &['m']) }
            return
        }
        if before == Before::Sign('~') { return }
        if is_key(before, &["Новый"]) { return self.word(place, &['t']) }
        // a method of the module, where it is declared and where it is called
        if is_key(before, &["Процедура", "Функция"]) || next == Some('(') && self.methods.contains(&word) { return }
        match next {
            Some('(') => self.word(place, &['k', 'f']),
            Some('.') => self.word(place, &['k', 'g']),
            _ => self.word(place, &['k']),
        }
    }

    /// The text of a query inside a string.
    fn query(&mut self, all: Range<usize>, quote: &str) {
        let text = self.text;
        let aliases = aliases(&text[all.clone()], self.from);
        let begins = |line: &str| line.trim_start_matches(|sign: char| !letter(sign)).split(|sign: char| !letter(sign)).next().is_some_and(|word| !word.is_empty() && !word.chars().any(char::is_lowercase));
        self.is_loud = text[all.clone()].lines().find(|line| line.contains(letter) && !line.trim_start().starts_with("//")).is_some_and(begins);
        let mut at = all.start;
        let mut before = ' ';
        // whether a table is waited for; for each bracket: whether `ПО` tells how tables are joined
        let (mut is_source, mut joins) = (false, vec![false]);

        while at < all.end {
            let Some(sign) = self.sign(at) else { break };
            let end = match sign {
                '/' if text[at..].starts_with("//") => { at = self.line_end(at).min(all.end); continue }
                // in a module a string inside the query has its quotes twice
                '"' => { let from = (at + quote.len()).min(all.end); text[from..all.end].find(quote).map_or(all.end, |index| from + index + quote.len()) }
                '&' => self.while_true(at + 1, letter_or_digit),
                MARK => { self.unmark(at); self.marked(at) }
                _ if letter(sign) => {
                    let end = self.while_true(at, letter_or_digit);
                    let next = self.next_sign(end);
                    let word = low(&text[at..end]);
                    let is_alias = !is_source && aliases.contains(&word);
                    let meant = BOOK.find('q', self.from, &word).filter(|_| before != '.').map_or("", |row| row[0]);
                    is_source = matches!(meant, "Из" | "Соединение");
                    if let Some(join) = joins.last_mut() {
                        match meant { "Соединение" => *join = true, "Где" | "Сгруппировать" | "Упорядочить" | "Итоги" | "Индексировать" | "Объединить" => *join = false, _ => {} }
                    }
                    match (before, next) {
                        ('.', Some('(')) => self.word(at..end, &['m']),
                        ('.', _) => {}
                        _ if self.from == Tongue::Russian && meant == "По" => {
                            let row = if joins.last() == Some(&true) { ["По", "On", "Şartda"] } else { ["По", "By", "Böyiça"] };
                            self.edits.push((at..end, cased(row[self.to.column()], &text[at..end])));
                        }
                        (_, Some('(')) => self.word(at..end, &['q', 'a', 'f']),
                        (_, Some('.')) if is_alias => {}
                        (_, Some('.')) => self.word(at..end, &['q', 'o']),
                        _ => self.word(at..end, &['q']),
                    }
                    end
                }
                _ if sign.is_ascii_digit() => self.while_true(at, letter_or_digit),
                _ if sign.is_whitespace() || sign == '|' => { at += sign.len_utf8(); continue }
                '(' => { joins.push(false); at + 1 }
                ')' => { if joins.len() > 1 { joins.pop(); } at + 1 }
                _ => at + sign.len_utf8(),
            };
            (before, at) = (sign, end);
        }
    }

    /// Changes one word if it belongs to one of these kinds, or marks a name that would be read as a word.
    fn word(&mut self, place: Range<usize>, kinds: &[char]) {
        let was = &self.text[place.clone()];
        let word = low(was);
        if let Some(row) = kinds.iter().find_map(|kind| BOOK.find(*kind, self.from, &word)) {
            // of one letter it cannot be seen how it is written: `И` in a query in capital letters is `VA`
            let is_loud = self.is_loud && kinds.contains(&'q') && was.chars().count() == 1 && was.chars().all(char::is_uppercase);
            let now = cased(row[self.to.column()], if is_loud { "ВЫБРАТЬ" } else { was });
            if now != was { self.edits.push((place, now)) }
            return
        }
        if kinds.iter().any(|kind| BOOK.find(*kind, self.to, &word).is_some()) && self.to == Tongue::Uzbek { self.edits.push((place.start..place.start, MARK.into())) }
    }

    /// The mark goes away with Uzbek; one that the file had before comes there with a second one.
    fn unmark(&mut self, at: usize) {
        if self.from == Tongue::Uzbek { self.edits.push((at..at + 1, String::new())) } else if self.to == Tongue::Uzbek { self.edits.push((at..at, MARK.into())) }
    }
    /// The end of the marks that begin here and of the name after them.
    fn marked(&self, at: usize) -> usize { self.while_true(self.while_true(at, |sign| sign == MARK), letter_or_digit) }
}

/// The word the way the old one was written: `ВЫБРАТЬ` becomes `TANLA`, `Если` becomes `Agar`.
fn cased(word: &str, was: &str) -> String {
    let is_loud = !was.chars().any(char::is_lowercase) && (was.chars().count() > 1 || low(was) != "и" && low(was) != "в");
    if is_loud { word.to_uppercase() } else { word.to_string() }
}

/// Whether a string is a query: its first word, and a word that says where the data come from.
fn is_query(text: &str, tongue: Tongue) -> bool {
    let is = |word: &str, wanted: &[&str]| BOOK.find('q', tongue, &low(word)).is_some_and(|row| wanted.contains(&row[0]));
    let mut words = text.lines().map(|line| line.trim_start_matches(|sign: char| sign.is_whitespace() || sign == '|')).filter(|line| !line.starts_with("//")).flat_map(|line| line.split(|sign: char| !letter_or_digit(sign))).filter(|word| !word.is_empty());
    words.next().is_some_and(|word| is(word, &["Выбрать", "Уничтожить"])) && words.any(|word| is(word, &["Из", "Поместить"]))
}

/// Names that the query gives to its tables and fields, in small letters.
fn aliases(query: &str, tongue: Tongue) -> HashSet<String> {
    let words: Vec<String> = query.split(|sign: char| !letter_or_digit(sign)).filter(|word| !word.is_empty()).map(low).collect();
    words.windows(2).filter(|pair| BOOK.find('q', tongue, &pair[0]).is_some_and(|row| row[0] == "Как")).map(|pair| pair[1].clone()).collect()
}

/// A module of a file that is shown in another language. Lines nobody touched go back as they were, letter by letter.
#[derive(Clone, Debug)]
pub struct View { original: Vec<String>, shown: Vec<String>, /** The language of the file. */ pub file: Tongue, /** The language of the window. */ pub tongue: Tongue }

impl View {
    #[must_use]
    pub fn open(file_text: &str, tongue: Tongue, own: &Own) -> View {
        let file = if uzbek(file_text).is_some() { Tongue::Uzbek } else { Tongue::of(file_text) };
        let shown = translate(file_text, file, tongue, own);
        View { original: lines(file_text), shown: lines(&shown), file, tongue }
    }

    /// What is shown when nobody has changed it.
    #[must_use]
    pub fn text(&self) -> String { self.shown.concat() }

    /// The text for the file, from what stands in the window now.
    #[must_use]
    pub fn back(&self, now: &str, own: &Own) -> String {
        let written = lines(&translate(now, self.tongue, self.file, own));
        let now = lines(now);
        let start = now.iter().zip(&self.shown).take_while(|(one, two)| one == two).count();
        let rest = now.len().min(self.shown.len()) - start;
        let end = now.iter().rev().zip(self.shown.iter().rev()).take(rest).take_while(|(one, two)| one == two).count();

        let (middle, old) = (start..now.len() - end, start..self.shown.len() - end);
        let mut out: Vec<&str> = self.original[..start].iter().map(String::as_str).collect();
        // inside, a line that was there before keeps its letters, too: the nearest one after those that are taken
        let mut free = old.start;
        for index in middle {
            let same = (free..old.end).find(|line| self.shown[*line] == now[index]);
            out.push(same.map_or(&written[index], |line| &self.original[line]));
            free = same.map_or(free, |line| line + 1);
        }
        out.extend(self.original[self.original.len() - end..].iter().map(String::as_str));
        out.concat()
    }
}

/// Lines with their ends.
fn lines(text: &str) -> Vec<String> { text.split_inclusive('\n').map(str::to_string).collect() }
