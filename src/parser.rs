//! BSL module text -> syntax tree. Russian and English keywords. Names of locals become slots here.
use crate::lexer::{lex, Sym, Tok, Token};
use crate::value::Value;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op { Add, Sub, Mul, Div, Mod, Eq, Ne, Lt, Le, Gt, Ge, And, Or }

pub type Args = Vec<Option<Expr>>;
#[derive(Debug)]
pub enum Expr {
    Const(Value),
    Local(usize),
    Name(Sym),
    Prop(Box<Expr>, Sym),
    Index(Box<Expr>, Box<Expr>),
    Call(Sym, Args),
    Method(Box<Expr>, Sym, Args),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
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
}
#[derive(Debug, Default)]
pub struct Module {
    pub name: String,
    pub vars: Vec<Sym>,
    pub methods: Vec<Rc<Method>>,
    pub index: HashMap<Rc<str>, usize>,
    pub body: Vec<Stmt>,
    /// Names the module gets from outside: attributes of its object or form.
    pub context: HashSet<Rc<str>>,
}
impl Module {
    pub fn method(&self, low: &str) -> Option<Rc<Method>> {
        self.index.get(low).map(|i| self.methods[*i].clone())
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
    thread_local!(static K: HashMap<&'static str, &'static str> =
        PAIRS.iter().flat_map(|(e, r)| [(*e, *r), (*r, *r)]).collect());
    K.with(|k| k.get(s).copied())
}

/// Drops the branches of `#Если` that are not for the server, and regions.
fn preprocess(t: Vec<Token>) -> Result<Vec<Token>, String> {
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
            }
            "иначеесли" | "elsif" => {
                let s = st.last_mut().ok_or(format!("строка {}: #ИначеЕсли без #Если", k.line))?;
                let v = s.2 && !s.1 && cond(&low)?;
                *s = (v, s.1 || v, s.2);
            }
            "иначе" | "else" => {
                let s = st.last_mut().ok_or(format!("строка {}: #Иначе без #Если", k.line))?;
                *s = (s.2 && !s.1, true, s.2);
            }
            "конецесли" | "endif" => {
                st.pop().ok_or(format!("строка {}: лишний #КонецЕсли", k.line))?;
            }
            "удаление" | "delete" => deleted = true,
            "конецудаления" | "enddelete" => deleted = false,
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
            x => matches!(x, "сервер" | "server" | "насервере" | "atserver"),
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
pub struct Parser { t: Vec<Token>, i: usize }
type R<T> = Result<T, String>;

impl Parser {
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
    fn k(&self) -> Option<&'static str> { if let Tok::Ident(s) = self.peek() { kw(&s.low) } else { None } }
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

    fn module(&mut self) -> R<(Vec<Sym>, Vec<Method>, Vec<Stmt>)> {
        let (mut vars, mut methods) = (vec![], vec![]);
        loop {
            while self.eat_p("&") {
                self.ident()?;
                if self.eat_p("(") {
                    while !self.eat_p(")") {
                        if matches!(self.peek(), Tok::Eof) { return self.err(")"); }
                        self.next();
                    }
                }
            }
            if self.eat_k("асинх") {}
            match self.k() {
                Some("перем") => {
                    self.next();
                    loop {
                        vars.push(self.ident()?);
                        self.eat_k("экспорт");
                        if !self.eat_p(",") { break; }
                    }
                    self.eat_p(";");
                }
                Some(w @ ("процедура" | "функция")) => {
                    self.next();
                    methods.push(self.method(w == "функция")?);
                }
                _ => break,
            }
        }
        let body = self.block(&[])?;
        if !matches!(self.peek(), Tok::Eof) { return self.err("конец модуля"); }
        Ok((vars, methods, body))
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
        Ok(Method { name, params, export, func, body, locals })
    }
    fn block(&mut self, ends: &[&str]) -> R<Vec<Stmt>> {
        let mut out = vec![];
        loop {
            while self.eat_p(";") {}
            if matches!(self.peek(), Tok::Eof) { return Ok(out); }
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
                // there is nothing to wait for: calls end before they return
                self.eat_k("ждать");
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
            return self.unary();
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
                e = if self.eat_p("(") { Expr::Method(e.into(), n, self.args()?) } else { Expr::Prop(e.into(), n) };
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
            Tok::Big(n) => { self.next(); Ok(Expr::Call(Sym::new("Число"), vec![Some(Expr::Const(Value::Str(n)))])) }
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
            Tok::Ident(s) => match kw(&s.low) {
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
                    if self.eat_p("(") { Ok(Expr::Call(s, self.args()?)) } else { Ok(Expr::Name(s)) }
                }
            },
            _ => self.err("выражение"),
        }
    }
}

/// Makes slots of local names. `outer` = names of the module context (module variables, attributes of the object).
struct Link<'a> { outer: &'a HashSet<Rc<str>>, slots: HashMap<Rc<str>, usize>, locals: Vec<Sym>, grow: bool }
impl Link<'_> {
    fn target(&mut self, e: &mut Expr) {
        if let Expr::Name(s) = e {
            if self.grow && !self.slots.contains_key(&s.low) && !self.outer.contains(&s.low) {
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
    fn e(&self, e: &mut Expr) {
        match e {
            Expr::Name(s) => if let Some(i) = self.slots.get(&s.low) { *e = Expr::Local(*i) },
            Expr::Prop(a, _) | Expr::Not(a) | Expr::Neg(a) => self.e(a),
            Expr::Index(a, b) | Expr::Bin(_, a, b) => { self.e(a); self.e(b) }
            Expr::Call(_, a) | Expr::New(_, a) | Expr::NewDyn(a) => self.args(a),
            Expr::Method(o, _, a) => { self.e(o); self.args(a) }
            Expr::Tern(t) => { self.e(&mut t.0); self.e(&mut t.1); self.e(&mut t.2) }
            Expr::Const(_) | Expr::Local(_) => {}
        }
    }
}

pub fn parse_module(name: &str, text: &str, context: &HashSet<Rc<str>>) -> R<Module> {
    let toks = preprocess(lex(text, false)?)?;
    let (mut vars, methods, mut body) = Parser { t: toks, i: 0 }.module()?;
    // names assigned in the module body are module variables
    let known: HashSet<Rc<str>> = vars.iter().map(|v| v.low.clone()).chain(context.iter().cloned()).collect();
    let mut l = Link { outer: &known, slots: HashMap::new(), locals: vec![], grow: true };
    l.collect(&mut body);
    vars.append(&mut l.locals);
    let outer: HashSet<Rc<str>> = vars.iter().map(|v| v.low.clone()).chain(context.iter().cloned()).collect();
    let mut m = Module { name: name.into(), vars, body, context: context.clone(), ..Default::default() };
    for mut f in methods {
        let slots = f.locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect();
        let mut l = Link { outer: &outer, slots, locals: std::mem::take(&mut f.locals), grow: true };
        l.collect(&mut f.body);
        l.block(&mut f.body);
        f.locals = l.locals;
        m.index.insert(f.name.low.clone(), m.methods.len());
        m.methods.push(Rc::new(f));
    }
    Ok(m)
}

/// The text of `Выполнить`, read where the variables `locals` are seen. Gives the names of all variables, the new ones last.
pub fn parse_code(text: &str, locals: Vec<Sym>, m: &Module) -> R<(Vec<Stmt>, Vec<Sym>)> {
    let (vars, methods, mut body) = Parser { t: preprocess(lex(text, false)?)?, i: 0 }.module()?;
    if let Some(f) = methods.first() { return Err(format!("объявление «{}» здесь недопустимо", f.name.name)); }
    astray(&body, false)?;
    let outer: HashSet<Rc<str>> = m.vars.iter().map(|v| v.low.clone()).chain(m.context.iter().cloned()).collect();
    let mut l = Link { outer: &outer, slots: locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect(), locals, grow: true };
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
    let mut p = Parser { t: lex(text, false)?, i: 0 };
    let mut x = p.expr()?;
    if !matches!(p.peek(), Tok::Eof) { return p.err("конец выражения"); }
    let none = HashSet::new();
    Link { outer: &none, slots: locals.iter().enumerate().map(|(i, s)| (s.low.clone(), i)).collect(), locals: vec![], grow: false }.e(&mut x);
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
    for f in &m.methods { go(&f.body, &mut out) }
    out
}
