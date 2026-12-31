use std::collections::HashSet;
use std::iter::Peekable;

use proc_macro::{Delimiter, Group, Ident, Spacing, Span, TokenStream, TokenTree, token_stream};

use crate::mistake::{Mistake, Result};

type Tokens = Peekable<token_stream::IntoIter>;

const SHAPE: &str =
    "repeat!: şakli `for ($Nom, $matn) in [(Birinçi, \"bir\"), (Ikkinçi, \"ikki\")] { qolip }`";

/// Bitta `for ... in [...] { ... }`.
struct Loop {
    names: Vec<Ident>,
    rows: Vec<Vec<TokenStream>>,
    template: TokenStream,
}

fn next_group(tokens: &mut Tokens, delimiter: Delimiter, before: Span) -> Result<Group> {
    match tokens.next() {
        Some(TokenTree::Group(group)) if group.delimiter() == delimiter => Ok(group),
        Some(other) => Err(Mistake::new(SHAPE, other.span())),
        None => Err(Mistake::new(SHAPE, before)),
    }
}

fn next_word(tokens: &mut Tokens, word: &str, before: Span) -> Result<Span> {
    match tokens.next() {
        Some(TokenTree::Ident(ident)) if ident.to_string() == word => Ok(ident.span()),
        Some(other) => Err(Mistake::new(SHAPE, other.span())),
        None => Err(Mistake::new(SHAPE, before)),
    }
}

/// `$Nom` ni öqiydi.
fn read_name(tokens: &mut Tokens, before: Span) -> Result<Ident> {
    match (tokens.next(), tokens.next()) {
        (Some(TokenTree::Punct(dollar)), Some(TokenTree::Ident(name))) if dollar.as_char() == '$' => Ok(name),
        (Some(other), _) => {
            Err(Mistake::new("repeat!: nom `$` bilan boşlanadi, masalan `$Name`", other.span()))
        }
        (None, _) => Err(Mistake::new(SHAPE, before)),
    }
}

/// Nomlar: `$Name` yoki `($Name, $title)`.
fn read_names(tokens: &mut Tokens, before: Span) -> Result<Vec<Ident>> {
    let Some(TokenTree::Group(group)) = tokens.peek().cloned() else {
        return Ok(vec![read_name(tokens, before)?]);
    };
    tokens.next();

    let mut names: Vec<Ident> = Vec::new();
    for part in split_by_comma(group.stream()) {
        let name = read_name(&mut part.into_iter().peekable(), group.span())?;
        if names.iter().any(|known| known.to_string() == name.to_string()) {
            return Err(Mistake::new(format!("repeat!: `${name}` ikki marta yozilgan"), name.span()));
        }
        names.push(name);
    }
    Ok(names)
}

/// Vergul böyiça böladi; `HashMap<Key, Value>` içidagi vergul ajratgiç emas.
fn split_by_comma(stream: TokenStream) -> Vec<TokenStream> {
    let mut parts = vec![Vec::new()];
    let mut depth = 0_u32;
    let mut arrow = false;

    for token in stream {
        if let TokenTree::Punct(punct) = &token {
            match punct.as_char() {
                ',' if depth == 0 => {
                    parts.push(Vec::new());
                    continue;
                }
                '<' => depth += 1,
                '>' if !arrow => depth = depth.saturating_sub(1),
                _ => {}
            }
            arrow = matches!(punct.as_char(), '-' | '=') && punct.spacing() == Spacing::Joint;
        }
        parts.last_mut().expect("bitta bölak doim bor").push(token);
    }

    parts.into_iter().filter(|part| !part.is_empty()).map(TokenStream::from_iter).collect()
}

fn span_of(stream: &TokenStream) -> Span {
    stream.clone().into_iter().next().map_or_else(Span::call_site, |token| token.span())
}

fn read_row(row: TokenStream, names: &[Ident]) -> Result<Vec<TokenStream>> {
    let mut tokens = row.clone().into_iter();
    let cells = match (tokens.next(), tokens.next()) {
        (Some(TokenTree::Group(group)), None) if group.delimiter() == Delimiter::Parenthesis => {
            split_by_comma(group.stream())
        }
        _ => vec![row.clone()],
    };
    if cells.len() != names.len() {
        let text =
            format!("repeat!: bu qatorda {} ta qiymat bor, {} ta bölişi kerak", cells.len(), names.len());
        return Err(Mistake::new(text, span_of(&row)));
    }
    Ok(cells)
}

fn read_loop(tokens: &mut Tokens) -> Result<Loop> {
    let start = next_word(tokens, "for", Span::call_site())?;
    let names = read_names(tokens, start)?;
    let start = next_word(tokens, "in", start)?;
    let table = next_group(tokens, Delimiter::Bracket, start)?;
    let template = next_group(tokens, Delimiter::Brace, table.span())?.stream();
    let rows = split_by_comma(table.stream())
        .into_iter()
        .map(|row| read_row(row, &names))
        .collect::<Result<Vec<_>>>()?;
    if rows.is_empty() {
        return Err(Mistake::new("repeat!: jadval böş, kamida bitta qator kerak", table.span()));
    }
    Ok(Loop { names, rows, template })
}

/// Qiymat ikki tomonli amalmi (`price + tax`, `count as u8`). Tur içidagi `<Send + Sync>` va boşdagi `-1`, `&name` hisob emas.
fn is_operation(cell: &TokenStream) -> bool {
    let mut depth = 0_i32;
    let mut arrow = false;

    cell.clone().into_iter().enumerate().any(|(index, token)| match token {
        TokenTree::Ident(word) => depth == 0 && word.to_string() == "as",
        TokenTree::Punct(punct) => {
            let symbol = punct.as_char();
            let closes_arrow =
                std::mem::replace(&mut arrow, symbol == '-' && punct.spacing() == Spacing::Joint);
            match symbol {
                '<' => depth += 1,
                '>' if !closes_arrow => depth -= 1,
                _ => {}
            }
            index > 0 && depth == 0 && !arrow && "+-*/%^|&".contains(symbol)
        }
        _ => false,
    })
}

/// Amal qavsga olinadi, yoniga tuşgan boşqa amal uni bölib yubormaydi. Qolgani özgarmaydi.
fn as_one(cell: &TokenStream) -> TokenStream {
    if is_operation(cell) {
        return TokenTree::from(Group::new(Delimiter::Parenthesis, cell.clone())).into();
    }
    cell.clone()
}

impl Loop {
    fn fill(
        &self,
        template: TokenStream,
        row: &[TokenStream],
        used: &mut HashSet<usize>,
    ) -> Result<TokenStream> {
        let mut filled = TokenStream::new();
        let mut tokens = template.into_iter().peekable();

        while let Some(token) = tokens.next() {
            match token {
                TokenTree::Group(group) => {
                    let mut copy = Group::new(group.delimiter(), self.fill(group.stream(), row, used)?);
                    copy.set_span(group.span());
                    filled.extend([TokenTree::from(copy)]);
                }
                TokenTree::Punct(dollar) if dollar.as_char() == '$' => {
                    let name = match tokens.next() {
                        Some(TokenTree::Ident(name)) => name,
                        _ => return Err(Mistake::new("repeat!: `$` dan keyin nom kerak", dollar.span())),
                    };
                    let word = name.to_string();
                    let Some(index) = self.names.iter().position(|known| known.to_string() == word) else {
                        return Err(Mistake::new(format!("repeat!: `${word}` jadvalda yöq"), name.span()));
                    };
                    used.insert(index);
                    filled.extend(as_one(&row[index]));
                }
                other => filled.extend([other]),
            }
        }
        Ok(filled)
    }

    fn write(&self) -> Result<TokenStream> {
        let mut used = HashSet::new();
        let code = self
            .rows
            .iter()
            .map(|row| self.fill(self.template.clone(), row, &mut used))
            .collect::<Result<TokenStream>>()?;

        match self.names.iter().enumerate().find(|(index, _)| !used.contains(index)) {
            Some((_, name)) => {
                Err(Mistake::new(format!("repeat!: `${name}` qolipda işlatilmagan"), name.span()))
            }
            None => Ok(code),
        }
    }
}

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let mut tokens = input.into_iter().peekable();
    let mut code = TokenStream::new();

    loop {
        code.extend(read_loop(&mut tokens)?.write()?);
        if tokens.peek().is_none() {
            return Ok(code);
        }
    }
}
