//! BSL module text -> syntax tree. Russian and English keywords. Names of locals become slots here.
use crate::text::Text;
use crate::lexer::{lex, lex_from, Sym, Tok, Token};
use crate::outline::{Outline, Part};
use crate::fast::Map;
use crate::value::Value;
use std::cell::{Cell, OnceCell};
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op { Add, Sub, Mul, Div, Mod, Eq, Ne, Lt, Le, Gt, Ge, And, Or }

pub type Args = Vec<Option<Expr>>;
/// A name after a point or before brackets, and what it meant the last time: `quick.rs` tells what the numbers are.
#[derive(Debug)]
pub struct Spot { pub sym: Sym, pub at: Cell<(u32, u32)>, /** A parameter of the call is a property or an element: it may go back there. */ pub parts: bool }
impl Spot {
    pub const NEW: (u32, u32) = (u32::MAX, u32::MAX);
    pub fn new(sym: Sym, a: &Args) -> Spot { Spot { sym, at: Cell::new(Spot::NEW), parts: a.iter().flatten().any(|x| matches!(x, Expr::Prop(..) | Expr::Index(..))) } }
}
impl std::ops::Deref for Spot { type Target = Sym; #[inline] fn deref(&self) -> &Sym { &self.sym } }
#[derive(Debug)]
pub enum Expr {
    Const(Value),
    Local(usize),
    Name(Sym),
    Prop(Box<Expr>, Spot),
    Index(Box<Expr>, Box<Expr>),
    Call(Spot, Args),
    Method(Box<Expr>, Spot, Args),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    /// Arithmetic of variables and numbers alone: `quick::sum`.
    Sum(Box<Expr>),
    Tern(Box<(Expr, Expr, Expr)>),
    New(Sym, Args),
    NewDyn(Args),
}
#[derive(Debug)]
pub struct Stmt { pub line: u32, pub kind: St }
#[derive(Debug)]
pub enum St {
    Assign(Expr, Expr),
    Expr(Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    For(Expr, Expr, Expr, Vec<Stmt>),
    Each(Expr, Expr, Vec<Stmt>),
    Try(Vec<Stmt>, Vec<Stmt>),
    Raise(Args),
    Return(Option<Expr>),
    Break,
    Continue,
    Execute(Expr),
    /// Parsed, but running it is an error: `Перейти`, `ДобавитьОбработчик`.
    Unsupported(&'static str),
    Nop,
}
#[derive(Debug)]
pub struct Param { pub name: Sym, pub by_val: bool, pub default: Option<Expr> }
#[derive(Debug)]
pub struct Method {
    pub name: Sym,
    pub params: Vec<Param>,
    pub export: bool,
    pub func: bool,
    pub body: Vec<Stmt>,
    /// Slot names; parameters are first.
    pub locals: Vec<Sym>,
    /// `&НаСервереБезКонтекста`, `&НаКлиентеНаСервереБезКонтекста`: the names of the form are not seen here.
    pub bare: bool,
    /// `&НаКлиенте` and the like, see `sides.rs`.
    pub side: crate::sides::Side,
    /// `Асинх`: gives an `Обещание` and may be put aside at `Ждать`.
    pub later: bool,
}
#[derive(Debug, Default)]
pub struct Module {
    pub name: String,
    /// As it was read: an error shows its line.
    pub text: std::sync::Arc<str>,
    pub vars: Vec<Sym>,
    /// `Перем Имя Экспорт`: seen from outside.
    pub shown: Vec<Text>,
    /// Those nobody has asked for are not read yet when `outline` is known: `at`, `method`.
    pub methods: Vec<OnceCell<Rc<Method>>>,
    pub index: Map<Text, usize>,
    pub body: Vec<Stmt>,
    /// Names the module gets from outside: attributes of its object or form.
    pub context: HashSet<Text>,
    /// Where its methods stand in the text.
    pub(crate) outline: Option<std::sync::Arc<Outline>>,
    /// A privileged common module; known after its first call by one with limited rights.
    pub(crate) free: OnceCell<bool>,
    /// Lines that are code of extensions in the safe mode, see `ext_safe.rs`; known after the first call where there are such extensions.
    pub(crate) held: OnceCell<Box<[std::ops::Range<u32>]>>,
    /// Where its methods work when nothing before them says it.
    pub(crate) side: OnceCell<crate::sides::Side>,
    /// What it declares, when it is written in Uzbek.
    pub(crate) uzbek: Option<Rc<crate::tongue::Own>>,
    /// Where it was read from; empty: from no file.
    pub(crate) file: std::path::PathBuf,
    /// Its place among the counters of `profile.rs`: the mark of the table and the number there.
    pub(crate) counted: Cell<(u32, u32)>,
}
impl Module {
    /// The number of a method. A module in Uzbek may have one that is called as a word of the language: then its callers say that word in Russian.
    pub fn place(&self, low: &str) -> Option<usize> { self.index.get(low).copied().or_else(|| self.index.get(&*crate::tongue::uzbek_name(low)?).copied()) }
    pub fn method(&self, low: &str) -> Option<Rc<Method>> {
        self.place(low).map(|k| self.at(k).clone())
    }
    /// The method number `k`.
    #[inline]
    pub fn at(&self, k: usize) -> &Rc<Method> { self.methods[k].get_or_init(|| self.read(k)) }
    pub fn all(&self) -> impl Iterator<Item = &Rc<Method>> { (0..self.methods.len()).map(|k| self.at(k)) }
    /// What stands outside the methods, as a debugger names it.
    pub(crate) fn start(&self) -> Rc<Method> { Rc::new(Method { name: Sym::new("(модуль)"), params: vec![], export: false, func: false, body: vec![], locals: vec![], bare: false, side: Default::default(), later: false }) }
    fn outer(&self, low: &str) -> bool { self.context.contains(low) || self.vars.iter().any(|v| *v.low == *low) }
    /// Reads one method out of the text: the whole of it was read before without errors, so there is none here.
    #[cold]
    fn read(&self, k: usize) -> Rc<Method> {
        let one = || -> Option<Method> {
            let p = self.outline.as_ref()?.parts.get(k)?;
            let mut m = Parser::new(preprocess(lex_from(self.text.get(p.start as usize..p.end as usize)?, false, p.line, self.uzbek.as_deref()).ok()?, &mut vec![]).ok()?).module().ok()?.methods;
            if m.len() != 1 { return None }
            link(&mut m[0], &|n| self.outer(n));
            m.pop()
        };
        if let Some(m) = one() { return Rc::new(m) }
        // cannot be, unless what was kept is damaged
        parse_module(&self.name, &self.text, &self.context).ok().and_then(|m| m.methods.get(k)?.get().cloned()).unwrap_or_else(|| Rc::new(Method { name: Sym::new(""), params: vec![], export: false, func: false, body: vec![Stmt { line: 1, kind: St::Unsupported("Метод модуля, который не читается,") }], locals: vec![], bare: false, side: Default::default(), later: false }))
    }
}

const PAIRS: &[(&str, &str)] = &[
    ("if", "если"), ("then", "тогда"), ("elsif", "иначеесли"), ("else", "иначе"), ("endif", "конецесли"),
    ("for", "для"), ("each", "каждого"), ("in", "из"), ("to", "по"), ("while", "пока"), ("do", "цикл"),
    ("enddo", "конеццикла"), ("procedure", "процедура"), ("function", "функция"),
    ("endprocedure", "конецпроцедуры"), ("endfunction", "конецфункции"), ("var", "перем"),
    ("export", "экспорт"), ("val", "знач"), ("return", "возврат"), ("break", "прервать"),
    ("continue", "продолжить"), ("try", "попытка"), ("except", "исключение"), ("endtry", "конецпопытки"),
    ("raise", "вызватьисключение"), ("execute", "выполнить"), ("new", "новый"), ("and", "и"), ("or", "или"),
    ("not", "не"), ("true", "истина"), ("false", "ложь"), ("undefined", "неопределено"), ("null", "null"),
    ("goto", "перейти"), ("addhandler", "добавитьобработчик"), ("removehandler", "удалитьобработчик"),
    ("async", "асинх"), ("await", "ждать"),
];
fn kw(s: &str) -> Option<&'static str> {
    thread_local!(static K: crate::fast::Map<&'static str, &'static str> =
        PAIRS.iter().flat_map(|(e, r)| [(*e, *r), (*r, *r)]).collect());
    K.with(|k| k.get(s).copied())
}

/// Drops the branches of `#Если` that are not for the server, and regions.
/// `marks`: where the directives stand and what they do with the depth of `#Если`; 9: not to be cut.
pub(crate) fn preprocess(t: Vec<Token>, marks: &mut Vec<(u32, i8)>) -> Result<Vec<Token>, String> {
    // (this branch is on, some branch was on, the outside is on)
    let mut st: Vec<(bool, bool, bool)> = vec![];
    let mut deleted = false;
    let mut out = Vec::with_capacity(t.len());
    for k in t {
        let on = st.last().is_none_or(|s| s.0);
        let Tok::Pre(p) = &k.tok else {
            if (on && !deleted) || matches!(k.tok, Tok::Eof) {
                out.push(k);
            }
            continue;
        };
        let low = p.to_lowercase();
        let mut w = low.split_whitespace();
        match w.next().unwrap_or("") {
            "если" | "if" => {
                let v = on && cond(&low)?;
                st.push((v, v, on));
                marks.push((k.at, 1));
            }
            "иначеесли" | "elsif" => {
                let s = st.last_mut().ok_or(format!("строка {}: #ИначеЕсли без #Если", k.line))?;
                let v = s.2 && !s.1 && cond(&low)?;
                *s = (v, s.1 || v, s.2);
                marks.push((k.at, 0));
            }
            "иначе" | "else" => {
                let s = st.last_mut().ok_or(format!("строка {}: #Иначе без #Если", k.line))?;
                *s = (s.2 && !s.1, true, s.2);
                marks.push((k.at, 0));
            }
            "конецесли" | "endif" => {
                st.pop().ok_or(format!("строка {}: лишний #КонецЕсли", k.line))?;
                marks.push((k.at, -1));
            }
            "удаление" | "delete" => { deleted = true; marks.push((k.at, 9)) }
            "конецудаления" | "enddelete" => { deleted = false; marks.push((k.at, 9)) }
            _ => {}
        }
    }
    if !st.is_empty() {
        return Err("нет #КонецЕсли".into());
    }
    Ok(out)
}
fn cond(line: &str) -> Result<bool, String> {
    let s = line.replace('(', " ( ").replace(')', " ) ");
    let w: Vec<&str> = s.split_whitespace().skip(1).filter(|x| !matches!(*x, "тогда" | "then")).collect();
    fn or(w: &[&str], i: &mut usize) -> bool {
        let mut v = and(w, i);
        while matches!(w.get(*i), Some(&"или" | &"or")) {
            *i += 1;
            let r = and(w, i);
            v = v || r;
        }
        v
    }
    fn and(w: &[&str], i: &mut usize) -> bool {
        let mut v = un(w, i);
        while matches!(w.get(*i), Some(&"и" | &"and")) {
            *i += 1;
            let r = un(w, i);
            v = v && r;
        }
        v
    }
    fn un(w: &[&str], i: &mut usize) -> bool {
        let x = w.get(*i).copied().unwrap_or("");
        *i += 1;
        match x {
            "не" | "not" => !un(w, i),
            "(" => {
                let v = or(w, i);
                *i += 1;
                v
            }
            // one process is the server and the thin client; `Клиент` stays false: modules of objects mean the thick client by it
            x => matches!(x, "сервер" | "server" | "насервере" | "atserver" | "тонкийклиент" | "thinclient"),
        }
    }
    Ok(or(&w, &mut 0))
}

/// A token in an error message.
fn shown(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("«{}»", s.name),
        Tok::Num(n) => format!("число {n}"),
        Tok::Big(n) => format!("число {n}"),
        Tok::Str(_) => "строка в кавычках".into(),
        Tok::Date(_) => "дата".into(),
        Tok::P(p) => format!("«{p}»"),
        Tok::Pre(p) => format!("«#{p}»"),
        Tok::Eof => "конец текста".into(),
    }
}
/// `w`: which word of the grammar each token is.
pub struct Parser { t: Vec<Token>, w: Vec<Option<&'static str>>, i: usize, shown: Vec<Text>, /** Modules of extensions stand after the statements of the module they extend. */ woven: bool }
/// A text that was read, before its names are found. `parts`: places of the methods; `rest`: where the statements after them begin and on which line.
struct Whole { vars: Vec<Sym>, shown: Vec<Text>, methods: Vec<Method>, body: Vec<Stmt>, parts: Vec<Part>, rest: Option<(u32, u32)> }
type R<T> = Result<T, String>;

impl Parser {
    fn new(t: Vec<Token>) -> Parser { Parser { w: t.iter().map(|t| if let Tok::Ident(s) = &t.tok { kw(&s.low) } else { None }).collect(), t, i: 0, shown: vec![], woven: false } }
    fn peek(&self) -> &Tok { &self.t[self.i].tok }
    fn line(&self) -> u32 { self.t[self.i].line }
    fn next(&mut self) -> Tok {
        let t = self.t[self.i].tok.clone();
        if self.i + 1 < self.t.len() { self.i += 1; }
        t
    }
    fn err<T>(&self, what: &str) -> R<T> {
        Err(format!("строка {}: ожидается {what}, а здесь {}", self.line(), shown(self.peek())))
    }
    fn is_p(&self, p: &str) -> bool { matches!(self.peek(), Tok::P(x) if *x == p) }
    fn eat_p(&mut self, p: &str) -> bool {
        let y = self.is_p(p);
        if y { self.next(); }
        y
    }
    fn need_p(&mut self, p: &str) -> R<()> { if self.eat_p(p) { Ok(()) } else { self.err(p) } }
    fn k(&self) -> Option<&'static str> { self.w[self.i] }
    fn eat_k(&mut self, w: &str) -> bool {
        let y = self.k() == Some(w);
        if y { self.next(); }
        y
    }
    fn need_k(&mut self, w: &str) -> R<()> { if self.eat_k(w) { Ok(()) } else { self.err(w) } }
    fn ident(&mut self) -> R<Sym> {
        if let Tok::Ident(s) = self.peek() {
            let s = s.clone();
            self.next();
            Ok(s)
        } else { self.err("имя") }
    }

    fn module(&mut self) -> R<Whole> {
        let (mut vars, mut methods, mut parts) = (vec![], vec![], vec![]);
        loop {
            let first = self.i;
            let (mut bare, mut side) = (false, crate::sides::Side::default());
            while self.eat_p("&") {
                let w = self.ident()?;
                if let Some(s) = crate::sides::Side::of_word(&w.low) { side = s }
                bare |= w.low.ends_with("безконтекста") || w.low.ends_with("nocontext");
                if self.eat_p("(") {
                    while !self.eat_p(")") {
                        if matches!(self.peek(), Tok::Eof) { return self.err(")"); }
                        self.next();
                    }
                }
            }
            let later = self.eat_k("асинх");
            match self.k() {
                Some("перем") => {
                    self.next();
                    loop {
                        vars.push(self.ident()?);
                        if self.eat_k("экспорт") { self.shown.extend(vars.last().map(|v: &Sym| v.low.clone())) }
                        if !self.eat_p(",") { break; }
                    }
                    self.eat_p(";");
                }
                Some(w @ ("процедура" | "функция")) => {
                    self.next();
                    let name = self.t[self.i].at;
                    let mut m = self.method(w == "функция")?;
                    // the word that ends it, with or without `;` after it
                    let mut last = self.i.saturating_sub(1);
                    if self.w[last].is_none() { last = last.saturating_sub(1) }
                    let end = self.t[last].at + if let Tok::Ident(_) = &self.t[last].tok { self.t[last].long } else { 0 };
                    parts.push(Part { start: self.t[first].at, end, line: self.t[first].line, name, long: m.name.name.len() as u32 });
                    (m.bare, m.side) = (bare, side);
                    if later { m.later = true; m.body = crate::wait::Lower::default().block(m.body) }
                    methods.push(m);
                }
                _ => break,
            }
        }
        let rest = if matches!(self.peek(), Tok::Eof) { None } else { Some((self.t[self.i].at, self.line())) };
        let from = self.i;
        let mut body = self.block(if self.woven { &["процедура", "функция", "перем", "асинх"] } else { &[] })?;
        if self.woven && self.i > from && !matches!(self.peek(), Tok::Eof) {
            let next = self.module()?;
            vars.extend(next.vars); methods.extend(next.methods); parts.extend(next.parts); body.extend(next.body);
            return Ok(Whole { vars, shown: next.shown, methods, body, parts, rest });
        }
        if !matches!(self.peek(), Tok::Eof) { return self.err("конец модуля"); }
        Ok(Whole { vars, shown: std::mem::take(&mut self.shown), methods, body, parts, rest })
    }
    fn method(&mut self, func: bool) -> R<Method> {
        let name = self.ident()?;
        self.need_p("(")?;
        let mut params = vec![];
        while !self.eat_p(")") {
            while self.eat_p("&") { self.ident()?; }
            let by_val = self.eat_k("знач");
            let name = self.ident()?;
            let default = if self.eat_p("=") { Some(self.expr()?) } else { None };
            params.push(Param { name, by_val, default });
            if !self.eat_p(",") && !self.is_p(")") { return self.err(", или )"); }
        }
        let export = self.eat_k("экспорт");
        let mut declared = vec![];
        while self.eat_k("перем") {
            loop {
                declared.push(self.ident()?);
                if !self.eat_p(",") { break; }
            }
            self.eat_p(";");
        }
        let end = if func { "конецфункции" } else { "конецпроцедуры" };
        let body = self.block(&[end])?;
        self.need_k(end)?;
        self.eat_p(";");
        let mut locals: Vec<Sym> = params.iter().map(|p| p.name.clone()).collect();
        locals.extend(declared);
        Ok(Method { name, params, export, func, body, locals, bare: false, side: Default::default(), later: false })
    }
    fn block(&mut self, ends: &[&str]) -> R<Vec<Stmt>> {
        let mut out = vec![];
        loop {
            while self.eat_p(";") {}
            if matches!(self.peek(), Tok::Eof) || self.woven && self.is_p("&") { return Ok(out); }
            if let Some(k) = self.k() {
                if ends.contains(&k) { return Ok(out); }
            }
            let line = self.line();
            let kind = self.stmt()?;
            out.push(Stmt { line, kind });
            if !self.is_p(";") && !matches!(self.peek(), Tok::Eof) && !self.k().is_some_and(|k| ends.contains(&k)) {
                if matches!(out.last(), Some(Stmt { kind: St::Nop, .. })) { continue; }
                return self.err(";");
            }
        }
    }
    fn stmt(&mut self) -> R<St> {
        if self.eat_p("~") {
            self.ident()?;
            self.need_p(":")?;
            return Ok(St::Nop);
        }
        Ok(match self.k() {
            Some("если") => {
                self.next();
                let mut arms = vec![];
                let mut other = vec![];
                let c = self.expr()?;
                self.need_k("тогда")?;
                arms.push((c, self.block(&["иначеесли", "иначе", "конецесли"])?));
                loop {
                    if self.eat_k("иначеесли") {
                        let c = self.expr()?;
                        self.need_k("тогда")?;
                        arms.push((c, self.block(&["иначеесли", "иначе", "конецесли"])?));
                    } else if self.eat_k("иначе") {
                        other = self.block(&["конецесли"])?;
                    } else {
                        self.need_k("конецесли")?;
                        break;
                    }
                }
                St::If(arms, other)
            }
            Some("пока") => {
                self.next();
                let c = self.expr()?;
                self.need_k("цикл")?;
                let b = self.block(&["конеццикла"])?;
                self.need_k("конеццикла")?;
                St::While(c, b)
            }
            Some("для") => {
                self.next();
                let each = self.eat_k("каждого");
                let var = Expr::Name(self.ident()?);
                let (a, b);
                if each {
                    self.need_k("из")?;
                    a = self.expr()?;
                    b = None;
                } else {
                    self.need_p("=")?;
                    a = self.expr()?;
                    self.need_k("по")?;
                    b = Some(self.expr()?);
                }
                self.need_k("цикл")?;
                let body = self.block(&["конеццикла"])?;
                self.need_k("конеццикла")?;
                match b { Some(b) => St::For(var, a, b, body), None => St::Each(var, a, body) }
            }
            Some("попытка") => {
                self.next();
                let a = self.block(&["исключение"])?;
                self.need_k("исключение")?;
                let b = self.block(&["конецпопытки"])?;
                self.need_k("конецпопытки")?;
                St::Try(a, b)
            }
            Some("вызватьисключение") => {
                self.next();
                if self.is_p("(") {
                    // `ВызватьИсключение (а, б)` and `ВызватьИсключение (а) + б`
                    let at = self.i;
                    self.next();
                    let args = self.args()?;
                    if self.is_p(";") || self.k().is_some() || args.len() > 1 { return Ok(St::Raise(args)); }
                    self.i = at;
                }
                if self.is_p(";") || self.k().is_some_and(|k| k.starts_with("конец") || k.starts_with("иначе")) {
                    St::Raise(vec![])
                } else { St::Raise(vec![Some(self.expr()?)]) }
            }
            Some("возврат") => {
                self.next();
                let none = self.is_p(";") || self.k().is_some_and(|k| k.starts_with("конец") || k.starts_with("иначе") || k == "исключение");
                St::Return(if none { None } else { Some(self.expr()?) })
            }
            Some("прервать") => { self.next(); St::Break }
            Some("продолжить") => { self.next(); St::Continue }
            Some("выполнить") => { self.next(); St::Execute(self.expr()?) }
            Some("перейти") => {
                self.next();
                self.need_p("~")?;
                self.ident()?;
                St::Unsupported("Перейти")
            }
            Some("добавитьобработчик" | "удалитьобработчик") => {
                self.next();
                self.expr()?;
                self.need_p(",")?;
                self.expr()?;
                St::Unsupported("ДобавитьОбработчик")
            }
            _ => {
                if self.eat_k("ждать") { return Ok(St::Expr(crate::wait::wait_for(self.unary()?))) }
                let e = self.postfix()?;
                if self.eat_p("=") {
                    if !matches!(e, Expr::Name(_) | Expr::Prop(..) | Expr::Index(..)) { return self.err("переменная слева от ="); }
                    St::Assign(e, self.expr()?)
                } else { St::Expr(e) }
            }
        })
    }
    pub fn expr(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        while self.eat_k("или") { l = Expr::Bin(Op::Or, l.into(), self.and()?.into()); }
        Ok(l)
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        while self.eat_k("и") { l = Expr::Bin(Op::And, l.into(), self.not()?.into()); }
        Ok(l)
    }
    fn not(&mut self) -> R<Expr> {
        if self.eat_k("не") { Ok(Expr::Not(self.not()?.into())) } else { self.cmp() }
    }
    fn cmp(&mut self) -> R<Expr> {
        let mut l = self.sum()?;
        loop {
            let op = match self.peek() {
                Tok::P("=") => Op::Eq, Tok::P("<>") => Op::Ne, Tok::P("<") => Op::Lt,
                Tok::P("<=") => Op::Le, Tok::P(">") => Op::Gt, Tok::P(">=") => Op::Ge,
                _ => return Ok(l),
            };
            self.next();
            let r = if self.k() == Some("не") { self.not()? } else { self.sum()? };
            l = Expr::Bin(op, l.into(), r.into());
        }
    }
    fn sum(&mut self) -> R<Expr> {
        let mut l = self.mul()?;
        loop {
            let op = if self.eat_p("+") { Op::Add } else if self.eat_p("-") { Op::Sub } else { return Ok(l) };
            l = Expr::Bin(op, l.into(), self.mul()?.into());
        }
    }
    fn mul(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.eat_p("*") { Op::Mul } else if self.eat_p("/") { Op::Div }
                else if self.eat_p("%") { Op::Mod } else { return Ok(l) };
            l = Expr::Bin(op, l.into(), self.unary()?.into());
        }
    }
    fn unary(&mut self) -> R<Expr> {
        if self.eat_p("-") { return Ok(Expr::Neg(self.unary()?.into())); }
        if self.eat_p("+") { return self.unary(); }
        if self.k() == Some("ждать") {
            self.next();
            return Ok(crate::wait::wait_for(self.unary()?));
        }
        self.postfix()
    }
    /// After `(`: arguments up to `)`; an omitted one is None.
    fn args(&mut self) -> R<Args> {
        let mut out = vec![];
        if self.eat_p(")") { return Ok(out); }
        loop {
            if self.is_p(",") || self.is_p(")") { out.push(None) } else { out.push(Some(self.expr()?)) }
            if self.eat_p(")") { return Ok(out); }
            self.need_p(",")?;
        }
    }
    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.eat_p(".") {
                let n = self.ident()?;
                e = if self.eat_p("(") { let a = self.args()?; Expr::Method(e.into(), Spot::new(n, &a), a) } else { Expr::Prop(e.into(), Spot::new(n, &vec![])) };
            } else if self.eat_p("[") {
                let x = self.expr()?;
                self.need_p("]")?;
                e = Expr::Index(e.into(), x.into());
            } else { return Ok(e); }
        }
    }
    fn primary(&mut self) -> R<Expr> {
        if self.eat_p("(") {
            let e = self.expr()?;
            self.need_p(")")?;
            return Ok(e);
        }
        if self.eat_p("?") {
            self.need_p("(")?;
            let a = self.expr()?;
            self.need_p(",")?;
            let b = self.expr()?;
            self.need_p(",")?;
            let c = self.expr()?;
            self.need_p(")")?;
            return Ok(Expr::Tern(Box::new((a, b, c))));
        }
        match self.peek().clone() {
            Tok::Num(n) => { self.next(); Ok(Expr::Const(Value::Num(n))) }
            // `Число("…")` says what is wrong when the line is run
            Tok::Big(n) => { self.next(); Ok(Expr::Call(Spot::new(Sym::new("Число"), &vec![]), vec![Some(Expr::Const(Value::Str(n)))])) }
            Tok::Date(d) => { self.next(); Ok(Expr::Const(Value::Date(d))) }
            Tok::Str(s) => {
                self.next();
                let mut s = s.to_string();
                while let Tok::Str(m) = self.peek().clone() {
                    self.next();
                    s.push('\n');
                    s.push_str(&m);
                }
                Ok(Expr::Const(Value::str(&s)))
            }
            Tok::Ident(s) => match self.k() {
                Some("истина") => { self.next(); Ok(Expr::Const(Value::Bool(true))) }
                Some("ложь") => { self.next(); Ok(Expr::Const(Value::Bool(false))) }
                Some("неопределено") => { self.next(); Ok(Expr::Const(Value::Undefined)) }
                Some("null") => { self.next(); Ok(Expr::Const(Value::Null)) }
                Some("новый") => {
                    self.next();
                    if self.eat_p("(") { return Ok(Expr::NewDyn(self.args()?)); }
                    let n = self.ident()?;
                    let a = if self.eat_p("(") { self.args()? } else { vec![] };
                    Ok(Expr::New(n, a))
                }
                // `Асинх`, `Каждого`, `Из`, `По`... are allowed as names in places the grammar is clear
                Some(k) if !matches!(k, "асинх" | "каждого" | "выполнить" | "по" | "из") => self.err("выражение"),
                _ => {
                    self.next();
                    if self.eat_p("(") { let a = self.args()?; Ok(Expr::Call(Spot::new(s, &a), a)) } else { Ok(Expr::Name(s)) }
                }
            },
            _ => self.err("выражение"),
        }
    }
}

/// Makes slots of local names. `outer` = names of the module context (module variables, attributes of the object).
struct Link<'a> { outer: &'a dyn Fn(&str) -> bool, slots: Map<Text, usize>, locals: Vec<Sym>, grow: bool }
impl Link<'_> {
    fn target(&mut self, e: &mut Expr) {
        if let Expr::Name(s) = e {
            if self.grow && !self.slots.contains_key(&s.low) && !(self.outer)(&s.low) {
                self.slots.insert(s.low.clone(), self.locals.len());
                self.locals.push(s.clone());
            }
        }
    }
    /// First pass: every assigned name.
    fn collect(&mut self, b: &mut [Stmt]) {
        for s in b {
            match &mut s.kind {
                St::Assign(t, _) => self.target(t),
                St::If(a, o) => { for (_, b) in a { self.collect(b) } self.collect(o) }
                St::While(_, b) => self.collect(b),
                St::For(v, _, _, b) | St::Each(v, _, b) => { self.target(v); self.collect(b) }
                St::Try(a, b) => { self.collect(a); self.collect(b) }
                _ => {}
            }
        }
    }
    fn block(&self, b: &mut [Stmt]) {
        for s in b {
            match &mut s.kind {
                St::Assign(a, b) => { self.e(a); self.e(b) }
                St::Expr(a) | St::Execute(a) | St::Return(Some(a)) => self.e(a),
                St::If(a, o) => { for (c, b) in a { self.e(c); self.block(b) } self.block(o) }
                St::While(c, b) => { self.e(c); self.block(b) }
                St::For(v, x, y, b) => { self.e(v); self.e(x); self.e(y); self.block(b) }
                St::Each(v, x, b) => { self.e(v); self.e(x); self.block(b) }
                St::Try(a, b) => { self.block(a); self.block(b) }
                St::Raise(a) => self.args(a),
                _ => {}
            }
        }
    }
    fn args(&self, a: &mut Args) { for x in a.iter_mut().flatten() { self.e(x) } }
    fn e(&self, e: &mut Expr) { if self.part(e) { sum(e) } }
    /// Whether it is made of variables, numbers and arithmetic alone.
    fn part(&self, e: &mut Expr) -> bool {
        match e {
            Expr::Name(s) => if let Some(i) = self.slots.get(&s.low) { *e = Expr::Local(*i); return true },
            Expr::Neg(a) => return self.part(a),
            Expr::Bin(op, a, b) => {
                let (x, y) = (self.part(a), self.part(b));
                if x && y && matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod) { return true }
                if x { sum(a) }
                if y { sum(b) }
            }
            Expr::Prop(a, _) | Expr::Not(a) => self.e(a),
            Expr::Index(a, b) => { self.e(a); self.e(b) }
            Expr::Call(_, a) | Expr::New(_, a) | Expr::NewDyn(a) => self.args(a),
            Expr::Method(o, _, a) => { self.e(o); self.args(a) }
            Expr::Tern(t) => { self.e(&mut t.0); self.e(&mut t.1); self.e(&mut t.2) }
            Expr::Const(v) => return matches!(v, Value::Num(_)),
            Expr::Local(_) => return true,
            Expr::Sum(_) => {}
        }
        false
    }
}
fn sum(e: &mut Expr) { if matches!(e, Expr::Bin(..) | Expr::Neg(_)) { let x = std::mem::replace(e, Expr::Local(0)); *e = Expr::Sum(Box::new(x)) } }

/// Finds the variables of a method; `outer`: names that are known in its module.
fn link(f: &mut Method, outer: &dyn Fn(&str) -> bool) {
    let slots = f.locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect();
    let mut l = Link { outer: if f.bare { &|_| false } else { outer }, slots, locals: std::mem::take(&mut f.locals), grow: true };
    l.collect(&mut f.body);
    l.block(&mut f.body);
    f.locals = l.locals;
}
/// Names assigned in the module body are module variables.
fn body_vars(vars: &mut Vec<Sym>, body: &mut [Stmt], context: &HashSet<Text>) {
    let known: HashSet<Text> = vars.iter().map(|v| v.low.clone()).collect();
    let mut l = Link { outer: &|n| known.contains(n) || context.contains(n), slots: Map::default(), locals: vec![], grow: true };
    l.collect(body);
    vars.append(&mut l.locals);
}
pub fn parse_module(name: &str, text: &str, context: &HashSet<Text>) -> R<Module> { Ok(parse_whole(name, text.into(), context)?.0) }
/// The module, and where its parts stand in the text; `None`: they cannot be read one by one.
pub(crate) fn parse_whole(name: &str, text: std::sync::Arc<str>, context: &HashSet<Text>) -> R<(Module, Option<Outline>)> {
    let mut marks = vec![];
    let mut woven = false;
    let t = match Parser::new(preprocess(lex(&text, false)?, &mut marks)?).module() {
        Err(_) if text.contains(crate::ext_code::MARK) => {
            woven = true;
            let mut p = Parser::new(preprocess(lex(&text, false)?, &mut vec![])?);
            p.woven = true;
            p.module()?
        }
        t => t?,
    };
    // `#Если` and its `#КонецЕсли` are both inside of a part or both outside
    let whole = |a: u32, b: u32| { let mut d = 0; marks.iter().filter(|m| (a..b).contains(&m.0)).all(|m| { let was = d; d += m.1 as i32; m.1 != 9 && d >= 0 && (m.1 != 0 || was > 0) }) && d == 0 };
    let fits = !woven && text.len() < u32::MAX as usize && !marks.iter().any(|m| m.1 == 9) && t.parts.iter().all(|p| whole(p.start, p.end)) && t.rest.is_none_or(|r| whole(r.0, text.len() as u32));
    let outline = fits.then(|| Outline { vars: t.vars.iter().map(|v| (&*v.name).into()).collect(), shown: t.shown.iter().map(|v| (&**v).into()).collect(), parts: t.parts, rest: t.rest });
    let (mut vars, mut body) = (t.vars, t.body);
    body_vars(&mut vars, &mut body, context);
    let mut m = Module { name: name.into(), text, vars, shown: t.shown, body, context: context.clone(), ..Default::default() };
    let known: HashSet<Text> = m.vars.iter().map(|v| v.low.clone()).collect();
    for mut f in t.methods {
        link(&mut f, &|n| known.contains(n) || context.contains(n));
        m.index.insert(f.name.low.clone(), m.methods.len());
        m.methods.push(Rc::new(f).into());
    }
    Ok((m, outline))
}
/// The module by what is known of its text; its methods are read when they are called. `None`: it does not fit.
pub(crate) fn parse_known(name: &str, text: std::sync::Arc<str>, context: &HashSet<Text>, o: &std::sync::Arc<Outline>) -> Option<Module> {
    let mut vars: Vec<Sym> = o.vars.iter().map(|v| crate::fast::sym(v)).collect();
    let uzbek = crate::tongue::uzbek(&text).map(Rc::new);
    let mut body = match o.rest { Some((at, line)) => Parser::new(preprocess(lex_from(text.get(at as usize..)?, false, line, uzbek.as_deref()).ok()?, &mut vec![]).ok()?).module().ok()?.body, None => vec![] };
    body_vars(&mut vars, &mut body, context);
    let mut m = Module { name: name.into(), vars, shown: o.shown.iter().map(|v| Text::from(&**v)).collect(), body, context: context.clone(), outline: Some(o.clone()), uzbek, ..Default::default() };
    m.index.reserve(o.parts.len());
    for (k, p) in o.parts.iter().enumerate() {
        text.get(p.start as usize..p.end as usize)?;
        m.index.insert(crate::fast::sym(text.get(p.name as usize..p.name as usize + p.long as usize)?).low, k);
    }
    m.methods.resize_with(o.parts.len(), OnceCell::new);
    m.text = text;
    Some(m)
}

/// The text of `Выполнить`, read where the variables `locals` are seen. Gives the names of all variables, the new ones last.
pub fn parse_code(text: &str, locals: Vec<Sym>, m: &Module) -> R<(Vec<Stmt>, Vec<Sym>)> {
    let Whole { vars, methods, mut body, .. } = Parser::new(preprocess(lex(text, false)?, &mut vec![])?).module()?;
    if let Some(f) = methods.first() { return Err(format!("объявление «{}» здесь недопустимо", f.name.name)); }
    astray(&body, false)?;
    let mut l = Link { outer: &|n| m.outer(n), slots: locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect(), locals, grow: true };
    for v in vars { if !l.slots.contains_key(&v.low) { l.slots.insert(v.low.clone(), l.locals.len()); l.locals.push(v); } }
    l.collect(&mut body);
    l.block(&mut body);
    Ok((body, l.locals))
}
/// Jumps that lead out of the text of `Выполнить`.
fn astray(b: &[Stmt], cycle: bool) -> R<()> {
    for s in b {
        match &s.kind {
            St::Return(_) => return Err(format!("строка {}: «Возврат» может употребляться только внутри процедуры или функции", s.line)),
            St::Break | St::Continue if !cycle => return Err(format!("строка {}: «Прервать» и «Продолжить» могут употребляться только внутри цикла", s.line)),
            St::If(a, o) => { for (_, b) in a { astray(b, cycle)? } astray(o, cycle)? }
            St::While(_, b) | St::For(_, _, _, b) | St::Each(_, _, b) => astray(b, true)?,
            St::Try(a, b) => { astray(a, cycle)?; astray(b, cycle)? }
            _ => {}
        }
    }
    Ok(())
}

/// An expression on its own, read where the variables `locals` are seen.
pub fn parse_expr(text: &str, locals: &[Sym]) -> R<Expr> {
    let mut p = Parser::new(lex(text, false)?);
    let mut x = p.expr()?;
    if !matches!(p.peek(), Tok::Eof) { return p.err("конец выражения"); }
    Link { outer: &|_| false, slots: locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect(), locals: vec![], grow: false }.e(&mut x);
    Ok(x)
}
/// Lines where statements begin: the places a run can stop at.
pub fn stop_lines(m: &Module) -> std::collections::BTreeSet<u32> {
    fn go(b: &[Stmt], out: &mut std::collections::BTreeSet<u32>) {
        for s in b {
            out.insert(s.line);
            match &s.kind {
                St::If(a, o) => { for (_, b) in a { go(b, out) } go(o, out) }
                St::While(_, b) | St::For(_, _, _, b) | St::Each(_, _, b) => go(b, out),
                St::Try(a, b) => { go(a, out); go(b, out) }
                _ => {}
            }
        }
    }
    let mut out = Default::default();
    for f in m.all() { go(&f.body, &mut out) }
    out
}
