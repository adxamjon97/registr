//! Tokens of BSL modules and of query texts (`query = true`: strings keep line ends without `|`).
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Sym {
    pub name: Rc<str>,
    pub low: Rc<str>,
}
impl Sym {
    pub fn new(s: &str) -> Sym {
        Sym { name: s.into(), low: s.to_lowercase().into() }
    }
}

#[derive(Clone, Debug)]
pub enum Tok {
    Ident(Sym),
    Num(rust_decimal::Decimal),
    /// A number longer than we can hold: the module is read, the line with it fails.
    Big(Rc<str>),
    Str(Rc<str>),
    Date(i64),
    /// Operators and punctuation: `<=`, `<>`, `(`...
    P(&'static str),
    /// A preprocessor line without `#`.
    Pre(Rc<str>),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

const P2: [&str; 3] = ["<=", ">=", "<>"];
const P1: [&str; 21] = [
    "(", ")", "[", "]", ",", ";", ".", "+", "-", "*", "/", "%", "=", "<", ">", "?", ":", "&", "~", "{", "}",
];

pub fn lex(text: &str, query: bool) -> Result<Vec<Token>, String> {
    let c: Vec<char> = text.chars().collect();
    let (mut i, mut line) = (0usize, 1u32);
    let mut out = Vec::with_capacity(c.len() / 5);
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() || ch == '\u{feff}' || ch == '\u{200b}' {
            i += 1;
        } else if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '#' && !query {
            let s = i + 1;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let t: String = c[s..i].iter().collect();
            let t = t.split("//").next().unwrap_or("").trim().to_string();
            out.push(Token { tok: Tok::Pre(t.into()), line });
        } else if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let t: String = c[s..i].iter().collect();
            out.push(Token { tok: Tok::Ident(Sym::new(&t)), line });
        } else if ch.is_ascii_digit() {
            let s = i;
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            if c.get(i) == Some(&'.') {
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let t: String = c[s..i].iter().collect();
            let t = t.trim_end_matches('.');
            out.push(Token { tok: t.parse().map_or_else(|_| Tok::Big(t.into()), Tok::Num), line });
        } else if ch == '"' {
            let start = line;
            let mut s = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None => return Err(format!("строка {start}: не закрыта кавычка")),
                    Some('"') if c.get(i + 1) == Some(&'"') => {
                        s.push('"');
                        i += 2;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some('\n') => {
                        line += 1;
                        i += 1;
                        if s.ends_with('\r') {
                            s.pop();
                        }
                        if !query {
                            // continuation: blank and comment lines are skipped up to `|`
                            loop {
                                while i < c.len() && c[i].is_whitespace() {
                                    if c[i] == '\n' {
                                        line += 1;
                                    }
                                    i += 1;
                                }
                                if c.get(i) == Some(&'/') && c.get(i + 1) == Some(&'/') {
                                    while i < c.len() && c[i] != '\n' {
                                        i += 1;
                                    }
                                } else if c.get(i) == Some(&'#') {
                                    // #Удаление / #Вставка inside a text of an extension module
                                    while i < c.len() && c[i] != '\n' {
                                        i += 1;
                                    }
                                } else {
                                    break;
                                }
                            }
                            if c.get(i) != Some(&'|') {
                                return Err(format!("строка {line}: нет | в продолжении строки"));
                            }
                            i += 1;
                        }
                        s.push('\n');
                    }
                    Some(x) => {
                        s.push(*x);
                        i += 1;
                    }
                }
            }
            out.push(Token { tok: Tok::Str(s.into()), line: start });
        } else if ch == '\'' {
            i += 1;
            let mut d = String::new();
            while i < c.len() && c[i] != '\'' && c[i] != '\n' {
                if c[i].is_ascii_digit() {
                    d.push(c[i]);
                }
                i += 1;
            }
            i += 1;
            let v = crate::value::parse_date(&d).ok_or(format!("строка {line}: дата '{d}'"))?;
            out.push(Token { tok: Tok::Date(v), line });
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            if let Some(p) = P2.iter().find(|p| **p == two) {
                out.push(Token { tok: Tok::P(p), line });
                i += 2;
            } else if let Some(p) = P1.iter().find(|p| p.starts_with(ch)) {
                out.push(Token { tok: Tok::P(p), line });
                i += 1;
            } else {
                return Err(format!("строка {line}: лишний символ {ch:?}"));
            }
        }
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}
