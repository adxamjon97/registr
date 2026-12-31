//! What a person says of a condition or of an action without writing code: fields, signs, values. Registr writes it into the module of the process and reads its own simple form back; anything else is code of a programmer and stays as it is.
use crate::lexer::{Tok, lex};
use crate::value::split_date;
use std::ops::Range;

/// A value beside a field.
#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Num(String), Text(String), Bool(bool), Date(i64),
    /// `Перечисления.Виды.Покупка`; an empty item: the empty reference.
    Item(String, String, String),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Term { /** Of the process or through a reference: `Контрагент.Долг`. */ pub field: String, pub sign: &'static str, pub value: Val }
/// All of these, or any of them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Test { pub terms: Vec<Term>, pub any: bool }
#[derive(Clone, PartialEq, Debug)]
pub enum Act { /** A field of the process with the document to post. */ Post(String), Set(String, Val), /** A procedure of the module. */ Call(String) }
pub const SIGNS: [&str; 6] = ["=", "<>", ">", "<", ">=", "<="];
/// Parameters of the procedures.
pub const TEST: &str = "ТочкаМаршрутаБизнесПроцесса, Результат";
pub const ACT: &str = "ТочкаМаршрутаБизнесПроцесса";

impl Val {
    pub fn code(&self) -> String {
        match self {
            Val::Num(n) => n.clone(),
            Val::Text(t) => format!("\"{}\"", t.replace('"', "\"\"")),
            Val::Bool(b) => if *b { "Истина" } else { "Ложь" }.into(),
            Val::Date(t) => { let (y, m, d, h, i, s) = split_date(*t); if (h, i, s) == (0, 0, 0) { format!("'{y:04}{m:02}{d:02}'") } else { format!("'{y:04}{m:02}{d:02}{h:02}{i:02}{s:02}'") } }
            Val::Item(k, o, v) => if v.is_empty() { format!("{k}.{o}.ПустаяСсылка()") } else { format!("{k}.{o}.{v}") },
        }
    }
}
impl Test {
    pub fn code(&self) -> String { format!("  Результат = {};", self.terms.iter().map(|t| format!("{} {} {}", t.field, t.sign, t.value.code())).collect::<Vec<_>>().join(if self.any { " ИЛИ " } else { " И " })) }
    /// The body of a procedure, if it is as simple as that. A remark in it is not lost: such a body is code.
    pub fn read(body: &str) -> Option<Test> {
        let mut c = Cursor::new(body)?;
        c.word(&["результат", "result"])?;
        c.p("=")?;
        let (mut terms, mut any) = (vec![], None);
        loop {
            let not = c.word(&["не", "not"]).is_some();
            let field = c.field()?;
            // a flag stands alone
            let sign = if not { None } else { SIGNS.into_iter().find(|s| c.p(s).is_some()) };
            terms.push(match sign { Some(sign) => Term { field, sign, value: c.value()? }, None => Term { field, sign: "=", value: Val::Bool(!not) } });
            let or = if c.word(&["и", "and"]).is_some() { false } else if c.word(&["или", "or"]).is_some() { true } else { break };
            if any.is_some_and(|a| a != or) { return None }
            any = Some(or);
        }
        let _ = c.p(";");
        c.over().then_some(Test { terms, any: any.unwrap_or(false) })
    }
}
/// Its own name: a local variable named as a field would be the field.
const DOC: &str = "ПроводимыйДокумент";
impl Act {
    pub fn code(&self) -> String {
        match self {
            Act::Post(f) => format!("  {DOC} = {f}.ПолучитьОбъект();\n  {DOC}.Записать(РежимЗаписиДокумента.Проведение);"),
            Act::Set(f, v) => format!("  {f} = {};\n  Записать();", v.code()),
            Act::Call(m) => format!("  {m}();"),
        }
    }
    pub fn read(body: &str) -> Option<Act> {
        let mut c = Cursor::new(body)?;
        let name = c.field()?;
        if c.p("(").is_some() { c.p(")")?; let _ = c.p(";"); return (c.over() && !name.contains('.')).then_some(Act::Call(name)) }
        c.p("=")?;
        if name == DOC {
            let field = c.field()?.strip_suffix(".ПолучитьОбъект")?.to_string();
            return (Act::Post(field.clone()).code().split_whitespace().eq(body.split_whitespace())).then_some(Act::Post(field));
        }
        let v = c.value()?;
        c.p(";")?;
        c.word(&["записать", "write"])?;
        c.p("(")?; c.p(")")?;
        let _ = c.p(";");
        (c.over() && !name.contains('.')).then_some(Act::Set(name, v))
    }
}
struct Cursor { toks: Vec<Tok>, at: usize }
impl Cursor {
    fn new(t: &str) -> Option<Cursor> { if t.contains("//") { return None } Some(Cursor { toks: lex(t, false).ok()?.into_iter().map(|t| t.tok).collect(), at: 0 }) }
    fn over(&self) -> bool { matches!(self.toks.get(self.at), None | Some(Tok::Eof)) }
    fn word(&mut self, w: &[&str]) -> Option<()> { if let Tok::Ident(s) = self.toks.get(self.at)? { if w.contains(&&*s.low) { self.at += 1; return Some(()) } } None }
    fn p(&mut self, w: &str) -> Option<()> { if matches!(self.toks.get(self.at)?, Tok::P(x) if *x == w) { self.at += 1; Some(()) } else { None } }
    fn name(&mut self) -> Option<String> { if let Tok::Ident(s) = self.toks.get(self.at)? { self.at += 1; Some(s.name.to_string()) } else { None } }
    fn field(&mut self) -> Option<String> { let mut f = self.name()?; while self.p(".").is_some() { f += "."; f += &self.name()? } Some(f) }
    fn value(&mut self) -> Option<Val> {
        let minus = self.p("-").is_some();
        let v = match self.toks.get(self.at)? {
            Tok::Num(n) => Val::Num(format!("{}{n}", if minus { "-" } else { "" })),
            _ if minus => return None,
            Tok::Str(s) => Val::Text(s.to_string()),
            Tok::Date(d) => Val::Date(*d),
            Tok::Ident(s) if matches!(&*s.low, "истина" | "true") => Val::Bool(true),
            Tok::Ident(s) if matches!(&*s.low, "ложь" | "false") => Val::Bool(false),
            _ => {
                let f = self.field()?;
                let [k, o, v] = f.split('.').collect::<Vec<_>>()[..] else { return None };
                let kind = crate::meta::Kind::ALL.iter().any(|x| x.plural() == k.to_lowercase());
                let empty = matches!(v.to_lowercase().as_str(), "пустаяссылка" | "emptyref");
                if empty { self.p("(")?; self.p(")")? }
                return kind.then(|| Val::Item(k.into(), o.into(), if empty { String::new() } else { v.into() }));
            }
        };
        self.at += 1;
        Some(v)
    }
}

/// A method in the text of a module: its first line, from 1, and the place of its body.
pub struct Method { pub line: usize, pub body: Range<usize> }
fn starts(line: &str, words: &[&str]) -> bool { let l = line.trim_start().to_lowercase(); words.iter().any(|w| l.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))) }
const BEGIN: [&str; 6] = ["процедура", "функция", "procedure", "function", "amal", "funksiya"];
const END: [&str; 6] = ["конецпроцедуры", "конецфункции", "endprocedure", "endfunction", "amaltamom", "funksiyatamom"];
pub fn find(text: &str, name: &str) -> Option<Method> {
    let (mut at, mut open) = (0, None);
    for (n, l) in text.split_inclusive('\n').enumerate() {
        match open {
            None if starts(l, &BEGIN) => {
                let own = l.trim_start().split_once(|c: char| c.is_whitespace()).and_then(|x| x.1.split('(').next()).unwrap_or("").trim();
                if own.to_lowercase() == name.to_lowercase() {
                    let close = at + text[at..].find(')')? + 1;
                    let rest = text[close..].trim_start_matches([' ', '\t']);
                    let word = ["Экспорт", "Export", "Eksport"].iter().find(|w| rest.starts_with(**w)).map_or(0, |w| text[close..].len() - rest.len() + w.len());
                    open = Some((n + 1, close + word));
                }
            }
            Some((line, from)) if starts(l, &END) && at >= from => return Some(Method { line, body: from..at }),
            _ => {}
        }
        at += l.len();
    }
    None
}
/// The body as it is shown: without empty lines around it.
pub fn body<'a>(text: &'a str, m: &Method) -> &'a str { text[m.body.clone()].trim_end().trim_start_matches(['\r', '\n']) }
/// The module with this body of a procedure; a new procedure comes after the last one.
pub fn put(text: &str, name: &str, params: &str, body: &str) -> String {
    if let Some(m) = find(text, name) { return format!("{}\n{body}\n{}", &text[..m.body.start], &text[m.body.end..]) }
    let new = crate::tongue::like(text, format!("Процедура {name}({params})\n{body}\nКонецПроцедуры\n"));
    let (mut at, mut last, mut close) = (0, None, None);
    for l in text.split_inclusive('\n') {
        if starts(l, &END) { last = Some(at + l.len()) }
        let low = l.trim_start().to_lowercase();
        if low.starts_with("#иначе") || low.starts_with("#конецесли") || low.starts_with("#else") || low.starts_with("#endif") { close = close.or(Some(at)) } else if !low.trim().is_empty() { close = None }
        at += l.len();
    }
    // the statements of a module stand after its methods, all of it may stand in `#Если Сервер`
    let at = last.or(close).unwrap_or(text.len());
    let (a, b) = (text[..at].trim_end(), &text[at..]);
    format!("{a}{}{new}{}{b}", if a.is_empty() { "" } else { "\n\n" }, if b.trim().is_empty() || b.starts_with(['\n', '\r']) { "" } else { "\n" })
}
/// A name for the procedure of a block that no other method has.
pub fn free(text: &str, block: &str, what: &str) -> String { let n = format!("{block}{what}"); if find(text, &n).is_none() { return n } (1..).map(|k| format!("{n}{k}")).find(|n| find(text, n).is_none()).unwrap_or_default() }
