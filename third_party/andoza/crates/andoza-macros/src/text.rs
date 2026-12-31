use proc_macro::{Delimiter, Group, Literal, Span, TokenStream, TokenTree};

use crate::mistake::{Mistake, Result};

const NO_SOURCE: &str = "text!: matnning özini olib bölmadi, `text!(r#\"...\"#)` şaklida yozing";
const CHANGED: &str = "text!: boşqa makros (`repeat!`, `macro_rules!`) qiymati matn içiga tuşmaydi. \
                       Matnni jadvalga qöying yoki `text!(...).replace(...)` yozing";
const ESCAPED: &str = "text!: bu yerda `\\` belgisi matnning özi böladi, `r#\"...\"#` yozing";

const NO_BAR: &str = "bsl_text!: 1C kodining har qatori `|` dan boşlanadi";

/// Tirnoq içidagi matn, agar butun yozuv bitta satrdan iborat bölsa.
fn quoted(input: &TokenStream) -> Result<Option<String>> {
    let mut tokens = input.clone().into_iter();
    let (Some(TokenTree::Literal(literal)), None) = (tokens.next(), tokens.next()) else {
        return Ok(None);
    };
    let written = literal.to_string();

    if let Some(raw) = written.strip_prefix('r') {
        let body = raw.trim_matches('#');
        return Ok(Some(body[1..body.len() - 1].to_string()));
    }
    match written.strip_prefix('"').and_then(|text| text.strip_suffix('"')) {
        Some(text) if text.contains('\\') => Err(Mistake::new(ESCAPED, literal.span())),
        text => Ok(text.map(str::to_string)),
    }
}

/// Muharrirning yordamçi dasturi makrosga matnning özini bermaydi, natija u yerda faqat tur uçun kerak.
fn in_editor() -> bool {
    let program = std::env::current_exe().unwrap_or_default();
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    name.contains("analyzer") || name.contains("native-helper")
}

/// Qavslar orasida yozilgan matnning özi, izoh va böş joylari bilan.
fn as_written(input: &TokenStream) -> Result<String> {
    let mistake = |text| Mistake::new(text, Span::call_site());
    let Some(call) = Span::call_site().source_text() else {
        return if in_editor() {
            Ok(input.to_string().replace("{ ", "{").replace(" }", "}"))
        } else {
            Err(mistake(NO_SOURCE))
        };
    };
    let start = call.find('!').and_then(|bang| Some(bang + call[bang..].find(['{', '(', '['])? + 1));
    let body = start.and_then(|start| call.get(start..call.len() - 1)).ok_or_else(|| mistake(NO_SOURCE))?;

    // Faylda `$nom` turibdi-yu, makrosga boşqa söz kelgan: uni taşqi makros almaştirgan.
    let changed = body.contains('$') && !input.to_string().contains('$');
    if changed { Err(mistake(CHANGED)) } else { Ok(body.to_string()) }
}

/// Qatorlarning boşidagi hammasiga umumiy böş joy.
fn common_indent<'text>(lines: &[&'text str]) -> &'text str {
    let mut written = lines.iter().filter(|line| !line.trim().is_empty());
    let Some(first) = written.next() else { return "" };
    let mut indent = &first[..first.len() - first.trim_start().len()];

    for line in written {
        let same =
            indent.char_indices().zip(line.chars()).take_while(|((_, known), other)| known == other).last();
        indent = &indent[..same.map_or(0, |((start, symbol), _)| start + symbol.len_utf8())];
    }
    indent
}

/// Matn nima: boşqa til yozuvi aynan saqlanadi, 1C kodida esa suriliş tabga aylanadi.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Exact,
    Bsl,
}

/// 1C kodi ikkita böş joy bilan suriladi, matnda har daraja bitta tab. Haqiqiy tab ham bitta daraja.
fn with_tabs(line: &str) -> std::result::Result<String, String> {
    let code = line.trim_start();
    if code.is_empty() {
        return Ok(String::new());
    }
    let indent = &line[..line.len() - code.len()];
    let tabs = indent.matches('\t').count();
    let spaces = indent.chars().count() - tabs;
    if !spaces.is_multiple_of(2) {
        return Err(format!(
            "bsl_text!: `|` dan keyin {spaces} ta böş joy bor, har daraja 2 ta bölişi kerak: `{code}`"
        ));
    }
    Ok("\t".repeat(tabs + spaces / 2) + code)
}

/// `|` gaça bölgan joy Rust faylining surilişi, matn undan keyin boşlanadi.
fn after_bar(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if line.is_empty() { Some(line) } else { line.strip_prefix('|') }
}

/// Rust faylining surilişini olib taşlaydi. Hamma qator `|` bilan boşlansa, matn öşa çiziqdan boşlanadi.
fn without_margin(text: &str, kind: Kind) -> std::result::Result<String, String> {
    let text = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > 1 && lines[0].trim().is_empty() {
        lines.remove(0);
    }
    if lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }

    let marked: Option<Vec<&str>> = lines.iter().map(|line| after_bar(line)).collect();
    let lines: Vec<String> = match (kind, marked) {
        (Kind::Exact, Some(marked)) => marked.into_iter().map(str::to_string).collect(),
        (Kind::Exact, None) => {
            let indent = common_indent(&lines);
            lines.iter().map(|line| line.strip_prefix(indent).unwrap_or_default().to_string()).collect()
        }
        (Kind::Bsl, Some(marked)) => {
            marked.into_iter().map(with_tabs).collect::<std::result::Result<_, _>>()?
        }
        (Kind::Bsl, None) => return Err(NO_BAR.to_string()),
    };
    Ok(lines.join("\n"))
}

fn read_text(input: &TokenStream, kind: Kind) -> Result<Literal> {
    let text = match quoted(input)? {
        Some(text) => text,
        None => as_written(input)?,
    };
    // Muharrir qatorlarni bermaydi, u yerda `|` ni tekşirib bölmaydi.
    let kind = if in_editor() { Kind::Exact } else { kind };
    let text = without_margin(&text, kind).map_err(|mistake| Mistake::new(mistake, Span::call_site()))?;
    let mut literal = Literal::string(&text);
    literal.set_span(Span::call_site());
    Ok(literal)
}

pub fn expand(input: TokenStream, kind: Kind) -> Result<TokenStream> {
    Ok(TokenTree::from(read_text(&input, kind)?).into())
}

/// `format!("matn")`: `{nom}` örniga şu yerdagi özgaruvçi tuşadi.
pub fn expand_format(input: TokenStream, kind: Kind) -> Result<TokenStream> {
    let mut code: TokenStream = "::std::format!".parse().expect("makrosning özidagi yozuv töğri");
    let text = TokenTree::from(read_text(&input, kind)?);
    code.extend([TokenTree::from(Group::new(Delimiter::Parenthesis, text.into()))]);
    Ok(code)
}
