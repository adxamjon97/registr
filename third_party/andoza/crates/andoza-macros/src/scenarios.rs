use std::collections::HashSet;

use proc_macro::{Delimiter, Group, Ident, Literal, Spacing, Span, TokenStream, TokenTree};

use crate::mistake::{Mistake, Result};

const SHAPE: &str = "scenarios!: şakli `\"nima böliş kerakligi\" { amal => natija; }`";
/// `;` bilan tugamaydigan buyruqlar: gavdasidan keyin yangi qator boşlanadi.
const BLOCKS: [&str; 5] = ["for", "while", "loop", "if", "match"];

/// Bitta gap va uni tekşiradigan qatorlar.
struct Scenario {
    attributes: TokenStream,
    sentence: Literal,
    steps: Group,
}

fn is_punct(token: Option<&TokenTree>, symbol: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == symbol)
}

fn is_word(token: Option<&TokenTree>, words: &[&str]) -> bool {
    matches!(token, Some(TokenTree::Ident(ident)) if words.contains(&ident.to_string().as_str()))
}

fn is_group(token: Option<&TokenTree>, delimiter: Delimiter) -> bool {
    matches!(token, Some(TokenTree::Group(group)) if group.delimiter() == delimiter)
}

/// Birinçi buyruq neçta belgidan iborat.
fn statement_len(tokens: &[TokenTree]) -> usize {
    let is_block = is_word(tokens.first(), &BLOCKS);

    for index in 0..tokens.len() {
        let next = tokens.get(index + 1);
        let ends_block = is_block
            && is_group(tokens.get(index), Delimiter::Brace)
            && !is_word(next, &["else"])
            && !is_punct(next, ';')
            && !is_punct(next, '=');
        if ends_block || is_punct(tokens.get(index), ';') {
            return index + 1;
        }
    }
    tokens.len()
}

/// `=>` turgan joy.
fn arrow_at(tokens: &[TokenTree]) -> Option<usize> {
    tokens.windows(2).position(|pair| match pair {
        [TokenTree::Punct(equal), next] => {
            equal.as_char() == '=' && equal.spacing() == Spacing::Joint && is_punct(Some(next), '>')
        }
        _ => false,
    })
}

/// Rust yozuvi, xatolar `span` ga köçiriladi.
fn code_at(code: &str, span: Span) -> TokenStream {
    let tokens: TokenStream = code.parse().expect("makrosning özidagi yozuv töğri");
    tokens
        .into_iter()
        .map(|mut token| {
            token.set_span(span);
            token
        })
        .collect()
}

fn group(delimiter: Delimiter, stream: TokenStream) -> TokenStream {
    TokenTree::from(Group::new(delimiter, stream)).into()
}

/// `amal => natija` ni tekşiruvga aylantiradi, boşqa buyruqni özidek qoldiradi.
fn write_step(tokens: &[TokenTree], sentence: &Literal) -> Result<TokenStream> {
    let Some(arrow) = arrow_at(tokens) else {
        return Ok(tokens.iter().cloned().collect());
    };
    let (action, result) = (&tokens[..arrow], &tokens[arrow + 2..]);
    let result = if is_punct(result.last(), ';') { &result[..result.len() - 1] } else { result };
    let (Some(first), Some(expected)) = (action.first(), result.first()) else {
        return Err(Mistake::new(
            "scenarios!: `=>` ning ikki tomoni ham kerak: `amal => natija;`",
            tokens[arrow].span(),
        ));
    };

    let action: TokenStream = action.iter().cloned().collect();
    let span = first.span();
    let named_check = result.len() > 1
        && is_word(Some(expected), &["contains", "fails"])
        && !is_group(result.get(1), Delimiter::Parenthesis)
        && !matches!(result.get(1), Some(TokenTree::Punct(punct)) if ".:?+-*/".contains(punct.as_char()));

    let borrows = named_check && expected.to_string() == "contains";

    let mut code = TokenStream::new();
    let mut args = match borrows {
        true => code_at("&", span).into_iter().chain(group(Delimiter::Parenthesis, action)).collect(),
        false => action,
    };
    args.extend(code_at(",", span));
    if named_check {
        code.extend(code_at("::andoza::scenario::", span));
        code.extend([expected.clone()]);
        args.extend(result[1..].iter().cloned());
        args.extend(code_at(",", span));
    } else {
        code.extend(code_at("::core::assert_eq!", span));
        args.extend(result.iter().cloned());
        args.extend(code_at(", \"ssenariy: {}\",", span));
    }
    args.extend([TokenTree::from(sentence.clone())]);

    code.extend(group(Delimiter::Parenthesis, args));
    code.extend(code_at(";", span));
    Ok(code)
}

/// Gapdan funksiya nomi: "Böş savat sotilmaydi" → `böş_savat_sotilmaydi`.
fn function_name(sentence: &Literal) -> Result<Ident> {
    let text = sentence.to_string().to_lowercase();
    let words: Vec<&str> =
        text.split(|symbol: char| !symbol.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let name = words.join("_");
    if name.is_empty() {
        return Err(Mistake::new("scenarios!: gap böş, nima tekşirilişini yozing", sentence.span()));
    }
    let starts_with_letter = name.starts_with(char::is_alphabetic);
    let name = if starts_with_letter && words.len() > 1 { name } else { format!("scenario_{name}") };
    Ok(Ident::new(&name, sentence.span()))
}

impl Scenario {
    fn write(self, preparation: &TokenStream) -> Result<TokenStream> {
        let span = self.sentence.span();
        let mut body = preparation.clone();
        let steps: Vec<TokenTree> = self.steps.stream().into_iter().collect();
        let mut rest = steps.as_slice();
        while !rest.is_empty() {
            let (step, others) = rest.split_at(statement_len(rest));
            body.extend(write_step(step, &self.sentence)?);
            rest = others;
        }

        let mut code = self.attributes;
        code.extend(code_at("#[test]", span));
        code.extend(code_at("fn", span));
        code.extend([TokenTree::from(function_name(&self.sentence)?)]);
        code.extend(code_at("()", span));
        code.extend(group(Delimiter::Brace, body));
        Ok(code)
    }
}

/// Umumiy tayyorgarlik har ssenariyda qaytadan bajariladi; uni işlatmagan ssenariy ogohlantiriş olmaydi.
fn write_preparation(statement: &[TokenTree]) -> TokenStream {
    let mut code = match is_word(statement.first(), &["let"]) {
        true => code_at("#[allow(unused_variables, unused_mut)]", Span::call_site()),
        false => TokenStream::new(),
    };
    code.extend(statement.iter().cloned());
    code
}

fn is_string(token: Option<&TokenTree>) -> bool {
    matches!(token, Some(TokenTree::Literal(literal)) if literal.to_string().starts_with('"'))
}

/// `#[ignore]` yoki `///` kabi belgilar neçta belgidan iborat.
fn attributes_len(tokens: &[TokenTree]) -> usize {
    let (pairs, _) = tokens.as_chunks::<2>();
    let is_attribute = |[hash, body]: &&[TokenTree; 2]| {
        is_punct(Some(hash), '#') && is_group(Some(body), Delimiter::Bracket)
    };
    2 * pairs.iter().take_while(is_attribute).count()
}

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let mut rest = tokens.as_slice();
    let mut preparation = TokenStream::new();
    let mut code = TokenStream::new();
    let mut names = HashSet::new();

    while let Some(first) = rest.first() {
        let (attributes, after) = rest.split_at(attributes_len(rest));
        if !is_string(after.first()) {
            if !code.is_empty() {
                return Err(Mistake::new(
                    "scenarios!: umumiy tayyorgarlik birinçi ssenariydan oldin yoziladi",
                    first.span(),
                ));
            }
            let (statement, others) = rest.split_at(statement_len(rest));
            preparation.extend(write_preparation(statement));
            rest = others;
            continue;
        }

        let [TokenTree::Literal(sentence), TokenTree::Group(steps), others @ ..] = after else {
            return Err(Mistake::new(SHAPE, after[0].span()));
        };
        let scenario = Scenario {
            attributes: attributes.iter().cloned().collect(),
            sentence: sentence.clone(),
            steps: steps.clone(),
        };
        if !names.insert(function_name(sentence)?.to_string()) {
            return Err(Mistake::new("scenarios!: bunday gap bor, boşqaça yozing", sentence.span()));
        }
        code.extend(scenario.write(&preparation)?);
        rest = others;
    }

    if code.is_empty() {
        return Err(Mistake::new(SHAPE, Span::call_site()));
    }
    Ok(code)
}
