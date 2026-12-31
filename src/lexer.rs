//! Tokens of BSL modules and of query texts (`query = true`: strings keep line ends without `|`).
use crate::text::Text;
use crate::fast::{letter, letter_or_digit, sym};

#[derive(Clone, Debug)]
pub struct Sym {
    pub name: Text,
    pub low: Text,
}
impl Sym {
    pub fn new(s: &str) -> Sym {
        Sym { name: s.into(), low: crate::fast::low(s).into() }
    }
}

#[derive(Clone, Debug)]
pub enum Tok {
    Ident(Sym),
    Num(rust_decimal::Decimal),
    /// A number longer than we can hold: the module is read, the line with it fails.
    Big(Text),
    Str(Text),
    Date(i64),
    /// Operators and punctuation: `<=`, `<>`, `(`...
    P(&'static str),
    /// A preprocessor line without `#`.
    Pre(Text),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    /// Where it begins in the text.
    pub at: u32,
    /// How long it is there: a word in Uzbek is read as another one.
    pub long: u32,
}

const P2: [&str; 3] = ["<=", ">=", "<>"];
const P1: [&str; 21] = [
    "(", ")", "[", "]", ",", ";", ".", "+", "-", "*", "/", "%", "=", "<", ">", "?", ":", "&", "~", "{", "}",
];

pub fn lex(text: &str, query: bool) -> Result<Vec<Token>, String> { if query { lex_from(text, true, 1, None) } else { lex_from(text, false, 1, crate::tongue::uzbek(text).as_ref()) } }
/// Words of a text in Uzbek become those the parsers know; places stay those of the text.
fn in_russian(edits: &[crate::tongue::Edit], tokens: &mut [Token], text: &str) {
    for token in tokens {
        let at = token.at as usize;
        let from = edits.partition_point(|edit| edit.0.start < at);
        match &mut token.tok {
            Tok::Ident(name) => if let Some((_, word)) = edits.get(from).filter(|edit| edit.0.start == at) { *name = Sym::new(word) },
            Tok::Pre(line) => {
                let end = text[at..].find('\n').map_or(text.len(), |index| at + index);
                let inside: Vec<_> = edits[from..].iter().take_while(|edit| edit.0.end <= end).map(|(place, word)| (place.start - at..place.end - at, word.clone())).collect();
                if !inside.is_empty() { *line = crate::tongue::apply(&text[at..end], &inside)[1..].split("//").next().unwrap_or("").trim().into() }
            }
            _ => {}
        }
    }
}
/// `line`: the number of the first line, when the text is a part of a longer one. `own`: the module is in Uzbek and has these methods.
pub(crate) fn lex_from(text: &str, query: bool, mut line: u32, own: Option<&crate::tongue::Own>) -> Result<Vec<Token>, String> {
    let b = text.as_bytes();
    // the letter at a place, and where the next one begins
    let at = |i: usize| -> Option<(char, usize)> { let x = *b.get(i)?; if x < 128 { return Some((x as char, i + 1)) } let c = text[i..].chars().next()?; Some((c, i + c.len_utf8())) };
    let blank = |c: char| if c.is_ascii() { matches!(c, ' ' | '\t'..='\r') } else { c.is_whitespace() };
    let to_end = |i: usize| b[i..].iter().position(|x| *x == b'\n').map_or(b.len(), |n| i + n);
    let digits = |i: usize| b[i..].iter().position(|x| !x.is_ascii_digit()).map_or(b.len(), |n| i + n);
    let mut i = 0usize;
    let mut out = Vec::with_capacity(b.len() / 12);
    while let Some((ch, after)) = at(i) {
        let begin = i as u32;
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if blank(ch) || ch == '\u{feff}' || ch == '\u{200b}' {
            i = after;
        } else if ch == '@' && (own.is_some() || query) {
            // the mark of a name that looks like a word of the language
            i += 1;
        } else if ch == '/' && b.get(i + 1) == Some(&b'/') {
            i = to_end(i);
        } else if ch == '#' && !query {
            let s = i + 1;
            i = to_end(i);
            let t = text[s..i].split("//").next().unwrap_or("").trim();
            out.push(Token { tok: Tok::Pre(t.into()), line, at: begin, long: i as u32 - begin });
        } else if letter(ch) {
            let s = i;
            i = after;
            while let Some((_, next)) = at(i).filter(|c| letter_or_digit(c.0)) { i = next }
            out.push(Token { tok: Tok::Ident(sym(&text[s..i])), line, at: begin, long: i as u32 - begin });
        } else if ch.is_ascii_digit() {
            let s = i;
            i = digits(i);
            if b.get(i) == Some(&b'.') { i = digits(i + 1); }
            let t = text[s..i].trim_end_matches('.');
            out.push(Token { tok: t.parse().map_or_else(|_| Tok::Big(t.into()), Tok::Num), line, at: begin, long: i as u32 - begin });
        } else if ch == '"' {
            let start = line;
            let mut s = String::new();
            i += 1;
            loop {
                let Some(n) = b[i..].iter().position(|x| matches!(x, b'"' | b'\n')) else { return Err(format!("строка {start}: не закрыта кавычка")) };
                s.push_str(&text[i..i + n]);
                i += n + 1;
                if b[i - 1] == b'"' {
                    if b.get(i) != Some(&b'"') { break; }
                    s.push('"');
                    i += 1;
                    continue;
                }
                line += 1;
                if s.ends_with('\r') { s.pop(); }
                if !query {
                    // continuation: blank and comment lines are skipped up to `|`
                    loop {
                        while let Some((c, next)) = at(i).filter(|c| blank(c.0)) {
                            if c == '\n' { line += 1; }
                            i = next;
                        }
                        // #Удаление / #Вставка inside a text of an extension module
                        if b.get(i) == Some(&b'#') || b.get(i) == Some(&b'/') && b.get(i + 1) == Some(&b'/') { i = to_end(i) } else { break }
                    }
                    if b.get(i) != Some(&b'|') { return Err(format!("строка {line}: нет | в продолжении строки")); }
                    i += 1;
                }
                s.push('\n');
            }
            out.push(Token { tok: Tok::Str(s.into()), line: start, at: begin, long: i as u32 - begin });
        } else if ch == '\'' {
            let s = i + 1;
            i = b[s..].iter().position(|x| matches!(x, b'\'' | b'\n')).map_or(b.len(), |n| s + n);
            let d: String = text[s..i].chars().filter(char::is_ascii_digit).collect();
            i += 1;
            let v = crate::value::parse_date(&d).ok_or(format!("строка {line}: дата '{d}'"))?;
            out.push(Token { tok: Tok::Date(v), line, at: begin, long: i as u32 - begin });
        } else if let Some(p) = P2.iter().find(|p| b[i..].starts_with(p.as_bytes())) {
            out.push(Token { tok: Tok::P(p), line, at: begin, long: p.len() as u32 });
            i += 2;
        } else if let Some(p) = P1.iter().find(|p| p.as_bytes()[0] == b[i]) {
            out.push(Token { tok: Tok::P(p), line, at: begin, long: p.len() as u32 });
            i += 1;
        } else {
            return Err(format!("строка {line}: лишний символ {ch:?}"));
        }
    }
    out.push(Token { tok: Tok::Eof, line, at: b.len() as u32, long: 0 });
    if let Some(own) = own { in_russian(&crate::tongue::edits(text, crate::tongue::Tongue::Uzbek, crate::tongue::Tongue::Russian, own), &mut out, text) }
    if query && crate::tongue::is_uzbek_query(text) { in_russian(&crate::tongue::query_edits(text, crate::tongue::Tongue::Russian), &mut out, text) }
    Ok(out)
}
