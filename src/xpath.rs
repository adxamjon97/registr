//! `XPath` 1.0 over the tree of `dom.rs`: `ВычислитьВыражениеXPath` and its `РезультатXPath`; variables and more functions are there for `xslt.rs`.
use crate::dom::{fixed, node, Kind, Spaces, Tree};
use crate::extra::{value, Extra};
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

type R<T> = Result<T, String>;
/// How many nodes one expression may look at.
const WORK: usize = 50_000_000;
#[derive(Clone, PartialEq, Debug)]
enum Tok { Name(String), Num(f64), Text(String), Op(&'static str), Var(String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Axis { Child, Descendant, DescendantSelf, Parent, Ancestor, AncestorSelf, Following, FollowingBeside, Preceding, PrecedingBeside, Attribute, Same, Space }
#[derive(Debug)]
pub(crate) enum Test { Any, /** The space and the local name; `None`: any. */ Name(Option<String>, Option<String>), Text, Comment, Order(Option<String>) }
#[derive(Debug)]
pub(crate) struct Step { pub axis: Axis, pub test: Test, pub only: Vec<Ex> }
#[derive(Debug)]
pub(crate) enum Ex { Var(String), Num(f64), Text(String), Bin(&'static str, Box<Ex>, Box<Ex>), Neg(Box<Ex>), Call(String, Vec<Ex>), /** From the root, or from where it stands, or from what the first gives. */ Path(Option<Box<Ex>>, bool, Vec<Step>), Only(Box<Ex>, Vec<Ex>) }

fn tokens(s: &str) -> R<Vec<Tok>> {
    let c: Vec<char> = s.chars().collect();
    let (mut i, mut out) = (0, vec![]);
    let letter = |x: char| x.is_alphanumeric() || matches!(x, '_' | '-' | '.' | '\u{b7}');
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() { i += 1; continue }
        if x.is_ascii_digit() || x == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit) {
            let b = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1 }
            let t: String = c[b..i].iter().collect();
            out.push(Tok::Num(t.parse().map_err(|_| format!("Выражение XPath: неверное число «{t}»"))?));
            continue
        }
        if matches!(x, '"' | '\'') {
            let e = c[i + 1..].iter().position(|y| *y == x).ok_or("Выражение XPath: не закрыта строка")?;
            out.push(Tok::Text(c[i + 1..i + 1 + e].iter().collect()));
            i += e + 2;
            continue
        }
        if x == '$' || x.is_alphabetic() || x == '_' {
            let b = if x == '$' { i += 1; i } else { i };
            while i < c.len() && (letter(c[i]) || c[i] == ':' && c.get(i + 1) != Some(&':') && c.get(i.wrapping_sub(1)) != Some(&':') && c.get(i + 1).is_some_and(|y| letter(*y) || *y == '*')) { i += 1 }
            let mut t: String = c[b..i].iter().collect();
            if t.ends_with(':') && c.get(i) == Some(&'*') { t.push('*'); i += 1 }
            // a name after an operand is an operator
            let after = !matches!(out.last(), None | Some(Tok::Op("@" | "::" | "(" | "[" | "," | "and" | "or" | "mod" | "div" | "*" | "/" | "//" | "|" | "+" | "-" | "=" | "!=" | "<" | "<=" | ">" | ">=")));
            out.push(if x == '$' { Tok::Var(t) } else { match (after, t.as_str()) { (true, "and") => Tok::Op("and"), (true, "or") => Tok::Op("or"), (true, "div") => Tok::Op("div"), (true, "mod") => Tok::Op("mod"), _ => Tok::Name(t) } });
            continue
        }
        const OPS: [&str; 22] = ["::", "//", "..", "!=", "<=", ">=", "/", ".", "@", "(", ")", "[", "]", ",", "|", "+", "-", "=", "<", ">", "*", ":"];
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        let op = OPS.iter().find(|o| two.starts_with(**o)).ok_or_else(|| format!("Выражение XPath: лишний знак «{x}»"))?;
        i += op.len();
        // a star after an operand multiplies
        if *op == "*" && matches!(out.last(), None | Some(Tok::Op("@" | "::" | "(" | "[" | "," | "and" | "or" | "mod" | "div" | "*" | "/" | "//" | "|" | "+" | "-" | "=" | "!=" | "<" | "<=" | ">" | ">="))) { out.push(Tok::Name("*".into())) } else { out.push(Tok::Op(op)) }
    }
    Ok(out)
}
struct Parse<'a> { t: Vec<Tok>, at: usize, spaces: &'a Spaces, deep: usize }
impl Parse<'_> {
    fn op(&self, o: &str) -> bool { matches!(self.t.get(self.at), Some(Tok::Op(x)) if *x == o) }
    fn take(&mut self, o: &str) -> bool { let y = self.op(o); self.at += y as usize; y }
    fn must(&mut self, o: &str) -> R<()> { if self.take(o) { Ok(()) } else { Err(format!("Выражение XPath: ожидается «{o}»")) } }
    fn expr(&mut self) -> R<Ex> {
        self.deep += 1;
        if self.deep > 100 { return Err("Выражение XPath: слишком глубокая вложенность".into()) }
        let r = self.level(0);
        self.deep -= 1;
        r
    }
    fn level(&mut self, l: usize) -> R<Ex> {
        const LEVELS: [&[&str]; 6] = [&["or"], &["and"], &["=", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "div", "mod"]];
        if l == LEVELS.len() { return if self.take("-") { self.deep += 1; if self.deep > 100 { return Err("Выражение XPath: слишком глубокая вложенность".into()) } let x = self.level(l); self.deep -= 1; Ok(Ex::Neg(Box::new(x?))) } else { self.union() } }
        let mut a = self.level(l + 1)?;
        while let Some(o) = LEVELS[l].iter().find(|o| self.op(o)) { self.at += 1; let b = self.level(l + 1)?; a = Ex::Bin(o, Box::new(a), Box::new(b)) }
        Ok(a)
    }
    fn union(&mut self) -> R<Ex> { let mut a = self.path()?; while self.take("|") { let b = self.path()?; a = Ex::Bin("|", Box::new(a), Box::new(b)) } Ok(a) }
    fn path(&mut self) -> R<Ex> {
        let first = self.t.get(self.at).cloned();
        let call = matches!((&first, self.t.get(self.at + 1)), (Some(Tok::Name(n)), Some(Tok::Op("("))) if !matches!(n.as_str(), "node" | "text" | "comment" | "processing-instruction"));
        let start = match first {
            Some(Tok::Var(v)) => { self.at += 1; Some(Ex::Var(v)) }
            Some(Tok::Num(n)) => { self.at += 1; Some(Ex::Num(n)) }
            Some(Tok::Text(t)) => { self.at += 1; Some(Ex::Text(t)) }
            Some(Tok::Op("(")) => { self.at += 1; let x = self.expr()?; self.must(")")?; Some(x) }
            Some(Tok::Name(n)) if call => {
                self.at += 2;
                let mut a = vec![];
                if !self.op(")") { loop { a.push(self.expr()?); if !self.take(",") { break } } }
                self.must(")")?;
                Some(Ex::Call(n, a))
            }
            _ => None,
        };
        if let Some(mut x) = start {
            let only = self.only()?;
            if !only.is_empty() { x = Ex::Only(Box::new(x), only) }
            if !self.op("/") && !self.op("//") { return Ok(x) }
            let mut steps = vec![];
            self.steps(&mut steps)?;
            return Ok(Ex::Path(Some(Box::new(x)), false, steps))
        }
        let mut steps = vec![];
        let root = self.op("/") || self.op("//");
        if root {
            if self.op("/") && !matches!(self.t.get(self.at + 1), Some(Tok::Name(_) | Tok::Op("." | ".." | "@"))) { self.at += 1; return Ok(Ex::Path(None, true, vec![])) }
            self.steps(&mut steps)?
        } else { steps.push(self.step()?); self.steps(&mut steps)? }
        Ok(Ex::Path(None, root, steps))
    }
    fn steps(&mut self, out: &mut Vec<Step>) -> R<()> {
        loop {
            if self.take("//") { out.push(Step { axis: Axis::DescendantSelf, test: Test::Any, only: vec![] }) } else if !self.take("/") { return Ok(()) }
            out.push(self.step()?);
        }
    }
    fn only(&mut self) -> R<Vec<Ex>> { let mut v = vec![]; while self.take("[") { v.push(self.expr()?); self.must("]")? } Ok(v) }
    fn step(&mut self) -> R<Step> {
        if self.take(".") { return Ok(Step { axis: Axis::Same, test: Test::Any, only: vec![] }) }
        if self.take("..") { return Ok(Step { axis: Axis::Parent, test: Test::Any, only: vec![] }) }
        let mut axis = if self.take("@") { Axis::Attribute } else { Axis::Child };
        let mut name = self.name()?;
        if self.take("::") {
            axis = match name.as_str() {
                "child" => Axis::Child, "descendant" => Axis::Descendant, "descendant-or-self" => Axis::DescendantSelf, "parent" => Axis::Parent, "ancestor" => Axis::Ancestor, "ancestor-or-self" => Axis::AncestorSelf, "following" => Axis::Following, "following-sibling" => Axis::FollowingBeside,
                "preceding" => Axis::Preceding, "preceding-sibling" => Axis::PrecedingBeside, "attribute" => Axis::Attribute, "self" => Axis::Same, "namespace" => Axis::Space, n => return Err(format!("Выражение XPath: нет оси «{n}»")),
            };
            name = self.name()?;
        }
        let test = if self.take("(") {
            let t = match name.as_str() { "node" => Test::Any, "text" => Test::Text, "comment" => Test::Comment, "processing-instruction" => Test::Order(match self.t.get(self.at) { Some(Tok::Text(t)) => { let t = t.clone(); self.at += 1; Some(t) } _ => None }), n => return Err(format!("Выражение XPath: здесь не ожидается «{n}()»")) };
            self.must(")")?;
            t
        } else {
            match name.split_once(':') {
                None if name == "*" => Test::Name(None, None),
                None => Test::Name(Some(String::new()), Some(name)),
                Some((p, n)) => Test::Name(Some(self.spaces.uri(p).ok_or_else(|| format!("Выражение XPath: неизвестен префикс «{p}»"))?), (n != "*").then(|| n.to_string())),
            }
        };
        Ok(Step { axis, test, only: self.only()? })
    }
    fn name(&mut self) -> R<String> { match self.t.get(self.at) { Some(Tok::Name(n)) => { let n = n.clone(); self.at += 1; Ok(n) } Some(t) => Err(format!("Выражение XPath: здесь не ожидается {t:?}")), None => Err("Выражение XPath: неожиданный конец".into()) } }
}
#[derive(Clone)]
pub(crate) enum Got { Set(Vec<usize>), Num(f64), Text(String), Bool(bool) }
/// Who knows variables and functions of his own.
pub(crate) trait Env { fn var(&self, name: &str) -> Option<Got>; fn call(&self, r: &Run, name: &str, a: &[Got]) -> Option<R<Got>>; }
pub(crate) struct Run<'a> { pub t: &'a Tree, order: OnceCell<Vec<u32>>, work: Cell<usize>, env: Option<&'a dyn Env> }
#[derive(Clone, Copy)]
pub(crate) struct At { pub node: usize, pub pos: usize, pub size: usize }
/// A number as XPath writes it.
pub(crate) fn number(n: f64) -> String { if n.is_nan() { "NaN".into() } else if n.is_infinite() { if n > 0.0 { "Infinity" } else { "-Infinity" }.into() } else if n == 0.0 { "0".into() } else { format!("{n}") } }
fn parsed(t: &str) -> f64 { let t = t.trim_matches([' ', '\t', '\r', '\n']); if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-')) { f64::NAN } else { t.parse().unwrap_or(f64::NAN) } }
pub(crate) fn parse(x: &str, spaces: &Spaces) -> R<Ex> {
    let mut p = Parse { t: tokens(x)?, at: 0, spaces, deep: 0 };
    let ex = p.expr()?;
    if p.at < p.t.len() { return Err(format!("Выражение XPath: лишнее в конце «{x}»")) }
    Ok(ex)
}
impl<'a> Run<'a> {
    pub fn new(t: &'a Tree, env: Option<&'a dyn Env>) -> Run<'a> { Run { t, order: Default::default(), work: Cell::new(0), env } }
    pub fn text(&self, g: &Got) -> String { match g { Got::Set(v) => v.first().map(|k| self.t.text(*k)).unwrap_or_default(), Got::Num(n) => number(*n), Got::Text(t) => t.clone(), Got::Bool(b) => b.to_string() } }
    pub fn num(&self, g: &Got) -> f64 { match g { Got::Num(n) => *n, Got::Bool(b) => *b as u8 as f64, g => parsed(&self.text(g)) } }
    pub fn yes(&self, g: &Got) -> bool { match g { Got::Set(v) => !v.is_empty(), Got::Num(n) => *n != 0.0 && !n.is_nan(), Got::Text(t) => !t.is_empty(), Got::Bool(b) => *b } }
    /// In the order of the document, each once.
    fn sorted(&self, mut v: Vec<usize>) -> Vec<usize> {
        if v.len() < 2 { return v }
        let o = self.order.get_or_init(|| {
            let mut o = vec![u32::MAX; self.t.nodes.borrow().len()];
            let mut n = 0;
            for k in self.t.all(0) { o[k] = n; n += 1; for a in self.t.attrs(k) { o[a] = n; n += 1 } }
            o
        });
        v.sort_by_key(|k| (o.get(*k).copied().unwrap_or(u32::MAX), *k));
        v.dedup();
        v
    }
    /// Nodes of an axis, the nearest first.
    pub fn axis(&self, k: usize, a: Axis) -> Vec<usize> {
        let t = self.t;
        let kind = t.kind(k);
        let ups = |k: usize| { let (mut v, mut k) = (vec![], k); while let Some(u) = t.up(k) { v.push(u); k = u } v };
        let beside = |k: usize, on: bool| -> Vec<usize> { let Some(u) = t.up(k).filter(|_| t.kind(k) != Kind::Attr) else { return vec![] }; let l = t.kids(u); let p = l.iter().position(|x| *x == k).unwrap_or(0); if on { l[p + 1..].to_vec() } else { l[..p].iter().rev().copied().collect() } };
        match a {
            Axis::Same => vec![k], Axis::Child => t.kids(k), Axis::Parent => t.up(k).into_iter().collect(),
            Axis::Descendant => t.all(k)[1..].to_vec(), Axis::DescendantSelf => t.all(k),
            Axis::Ancestor => ups(k), Axis::AncestorSelf => std::iter::once(k).chain(ups(k)).collect(),
            Axis::Attribute => if kind == Kind::Element { let n = t.nodes.borrow(); n[k].attrs.iter().copied().filter(|a| n[*a].name != "xmlns" && !n[*a].name.starts_with("xmlns:")).collect() } else { vec![] },
            Axis::FollowingBeside => beside(k, true), Axis::PrecedingBeside => beside(k, false),
            Axis::Following => { let mut v: Vec<usize> = if kind == Kind::Attr { t.up(k).map(|u| t.all(u)[1..].to_vec()).unwrap_or_default() } else { vec![] }; for u in std::iter::once(k).chain(ups(k)) { for s in beside(u, true) { v.extend(t.all(s)) } } v }
            Axis::Preceding => { let mut v = vec![]; for u in std::iter::once(k).chain(ups(k)) { for s in beside(u, false) { v.extend(t.all(s).into_iter().rev()) } } v }
            Axis::Space => vec![],
        }
    }
    pub fn fits(&self, k: usize, s: &Step) -> bool {
        let n = &self.t.nodes.borrow()[k];
        match &s.test {
            Test::Any => true, Test::Text => matches!(n.kind, Kind::Text | Kind::Data), Test::Comment => n.kind == Kind::Comment, Test::Order(x) => n.kind == Kind::Order && x.as_ref().is_none_or(|x| *x == n.name),
            Test::Name(ns, name) => {
                n.kind == if s.axis == Axis::Attribute { Kind::Attr } else { Kind::Element }
                    && ns.as_ref().is_none_or(|u| n.ns.as_deref().unwrap_or("") == u) && name.as_ref().is_none_or(|x| { let l = n.name.rsplit(':').next().unwrap_or(""); l == x || self.t.html && l.eq_ignore_ascii_case(x) })
            }
        }
    }
    pub fn narrowed(&self, mut v: Vec<usize>, only: &[Ex]) -> R<Vec<usize>> {
        for x in only {
            let size = v.len();
            let mut out = vec![];
            for (p, k) in v.into_iter().enumerate() { let g = self.eval(x, At { node: k, pos: p + 1, size })?; if match g { Got::Num(n) => n == (p + 1) as f64, g => self.yes(&g) } { out.push(k) } }
            v = out;
        }
        Ok(v)
    }
    fn walk(&self, mut from: Vec<usize>, steps: &[Step]) -> R<Vec<usize>> {
        for s in steps {
            let mut out = vec![];
            for k in from {
                let v = self.axis(k, s.axis);
                self.work.set(self.work.get() + v.len() + 1);
                if self.work.get() > WORK { return Err("Выражение XPath: слишком много работы".into()) }
                out.extend(self.narrowed(v.into_iter().filter(|k| self.fits(*k, s)).collect(), &s.only)?);
            }
            from = self.sorted(out);
        }
        Ok(from)
    }
    pub fn eval(&self, x: &Ex, at: At) -> R<Got> {
        Ok(match x {
            Ex::Var(v) => self.env.and_then(|e| e.var(v)).ok_or_else(|| format!("Выражение XPath: нет переменной «{v}»"))?,
            Ex::Num(n) => Got::Num(*n), Ex::Text(t) => Got::Text(t.clone()),
            Ex::Neg(x) => Got::Num(-self.num(&self.eval(x, at)?)),
            Ex::Path(None, root, s) => Got::Set(self.walk(vec![if *root { 0 } else { at.node }], s)?),
            Ex::Path(Some(x), _, s) => match self.eval(x, at)? { Got::Set(v) => Got::Set(self.walk(v, s)?), _ => return Err("Выражение XPath: шаг возможен только от узлов".into()) },
            Ex::Only(x, only) => match self.eval(x, at)? { Got::Set(v) => Got::Set(self.narrowed(v, only)?), _ => return Err("Выражение XPath: отбор возможен только у узлов".into()) },
            Ex::Bin("or", a, b) => Got::Bool(self.yes(&self.eval(a, at)?) || self.yes(&self.eval(b, at)?)),
            Ex::Bin("and", a, b) => Got::Bool(self.yes(&self.eval(a, at)?) && self.yes(&self.eval(b, at)?)),
            Ex::Bin(o, a, b) => {
                let (a, b) = (self.eval(a, at)?, self.eval(b, at)?);
                match *o {
                    "|" => match (a, b) { (Got::Set(mut a), Got::Set(b)) => { a.extend(b); Got::Set(self.sorted(a)) } _ => return Err("Выражение XPath: «|» соединяет только узлы".into()) },
                    "+" => Got::Num(self.num(&a) + self.num(&b)), "-" => Got::Num(self.num(&a) - self.num(&b)), "*" => Got::Num(self.num(&a) * self.num(&b)), "div" => Got::Num(self.num(&a) / self.num(&b)), "mod" => Got::Num(self.num(&a) % self.num(&b)),
                    o => Got::Bool(self.compare(o, &a, &b)),
                }
            }
            Ex::Call(n, a) => return self.function(n, a, at),
        })
    }
    /// Sets of nodes: whether there is one that fits.
    fn compare(&self, o: &str, a: &Got, b: &Got) -> bool {
        let one = |a: &Got, b: &Got| match o {
            "=" | "!=" => {
                let same = match (a, b) { (Got::Bool(_), _) | (_, Got::Bool(_)) => self.yes(a) == self.yes(b), (Got::Num(_), _) | (_, Got::Num(_)) => self.num(a) == self.num(b), _ => self.text(a) == self.text(b) };
                same == (o == "=")
            }
            "<" => self.num(a) < self.num(b), "<=" => self.num(a) <= self.num(b), ">" => self.num(a) > self.num(b), _ => self.num(a) >= self.num(b),
        };
        match (a, b) {
            (Got::Set(_), Got::Bool(_)) | (Got::Bool(_), Got::Set(_)) => one(&Got::Bool(self.yes(a)), &Got::Bool(self.yes(b))),
            (Got::Set(x), Got::Set(y)) => { let y: Vec<Got> = y.iter().map(|k| Got::Text(self.t.text(*k))).collect(); x.iter().any(|k| { let k = Got::Text(self.t.text(*k)); y.iter().any(|y| one(&k, y)) }) }
            (Got::Set(x), b) => x.iter().any(|k| one(&Got::Text(self.t.text(*k)), b)),
            (a, Got::Set(y)) => y.iter().any(|k| one(a, &Got::Text(self.t.text(*k)))),
            (a, b) => one(a, b),
        }
    }
    fn function(&self, n: &str, a: &[Ex], at: At) -> R<Got> {
        let v: Vec<Got> = a.iter().map(|x| self.eval(x, at)).collect::<R<_>>()?;
        let count = |from: usize, to: usize| if (from..=to).contains(&v.len()) { Ok(()) } else { Err(format!("Выражение XPath: неверное число параметров функции «{n}»")) };
        // without a parameter: of the node itself
        let own = || v.first().cloned().unwrap_or(Got::Set(vec![at.node]));
        let set = |g: &Got| if let Got::Set(v) = g { Ok(v.clone()) } else { Err(format!("Выражение XPath: параметр функции «{n}» должен быть набором узлов")) };
        let txt = |k: usize| self.text(&v[k]);
        Ok(match n {
            "last" => { count(0, 0)?; Got::Num(at.size as f64) } "position" => { count(0, 0)?; Got::Num(at.pos as f64) }
            "count" => { count(1, 1)?; Got::Num(set(&v[0])?.len() as f64) }
            "id" => { count(1, 1)?; let ids: Vec<String> = match &v[0] { Got::Set(s) => s.iter().flat_map(|k| self.t.text(*k).split_whitespace().map(String::from).collect::<Vec<_>>()).collect(), g => self.text(g).split_whitespace().map(String::from).collect() }; Got::Set(self.t.all(0).into_iter().filter(|k| self.t.kind(*k) == Kind::Element && self.t.attr_text(*k, "id").is_some_and(|i| ids.contains(&i))).collect()) }
            "local-name" | "name" | "namespace-uri" => {
                count(0, 1)?;
                let k = set(&own())?.first().copied().filter(|k| matches!(self.t.kind(*k), Kind::Element | Kind::Attr | Kind::Order));
                Got::Text(k.map(|k| match n { "local-name" => self.t.local(k), "name" => self.t.name(k), _ => self.t.ns(k) }).unwrap_or_default())
            }
            "string" => { count(0, 1)?; Got::Text(self.text(&own())) }
            "concat" => { count(2, usize::MAX)?; Got::Text(v.iter().map(|g| self.text(g)).collect()) }
            "starts-with" => { count(2, 2)?; Got::Bool(txt(0).starts_with(&txt(1))) } "contains" => { count(2, 2)?; Got::Bool(txt(0).contains(&txt(1))) }
            "substring-before" => { count(2, 2)?; Got::Text(txt(0).split_once(&txt(1)).map(|x| x.0.to_string()).unwrap_or_default()) }
            "substring-after" => { count(2, 2)?; Got::Text(txt(0).split_once(&txt(1)).map(|x| x.1.to_string()).unwrap_or_default()) }
            "substring" => {
                count(2, 3)?;
                let round = |x: f64| (x + 0.5).floor();
                let from = round(self.num(&v[1]));
                let to = v.get(2).map_or(f64::INFINITY, |l| from + round(self.num(l)));
                Got::Text(txt(0).chars().enumerate().filter(|(i, _)| { let p = (*i + 1) as f64; p >= from && p < to }).map(|x| x.1).collect())
            }
            "string-length" => { count(0, 1)?; Got::Num(self.text(&own()).chars().count() as f64) }
            "normalize-space" => { count(0, 1)?; Got::Text(self.text(&own()).split([' ', '\t', '\r', '\n']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")) }
            "translate" => { count(3, 3)?; let (f, t): (Vec<char>, Vec<char>) = (txt(1).chars().collect(), txt(2).chars().collect()); Got::Text(txt(0).chars().filter_map(|c| match f.iter().position(|x| *x == c) { None => Some(c), Some(p) => t.get(p).copied() }).collect()) }
            "boolean" => { count(1, 1)?; Got::Bool(self.yes(&v[0])) } "not" => { count(1, 1)?; Got::Bool(!self.yes(&v[0])) } "true" => Got::Bool(true), "false" => Got::Bool(false),
            "lang" => { count(1, 1)?; let want = txt(0).to_lowercase(); let mut k = Some(at.node); loop { let Some(x) = k else { break Got::Bool(false) }; if let Some(l) = self.t.attr_text(x, "xml:lang") { let l = l.to_lowercase(); break Got::Bool(l == want || l.starts_with(&format!("{want}-"))) } k = self.t.up(x) } }
            "number" => { count(0, 1)?; Got::Num(self.num(&own())) }
            "sum" => { count(1, 1)?; Got::Num(set(&v[0])?.iter().map(|k| parsed(&self.t.text(*k))).sum()) }
            "floor" => { count(1, 1)?; Got::Num(self.num(&v[0]).floor()) } "ceiling" => { count(1, 1)?; Got::Num(self.num(&v[0]).ceil()) } "round" => { count(1, 1)?; Got::Num((self.num(&v[0]) + 0.5).floor()) }
            n => return self.env.and_then(|e| e.call(self, n, &v)).unwrap_or_else(|| Err(format!("Выражение XPath: нет функции «{n}»"))),
        })
    }
}
/// `РезультатXPath`
struct Found { tree: Rc<Tree>, got: Got, kind: &'static str, at: Cell<usize> }
pub(crate) fn evaluate(t: &Rc<Tree>, k: usize, x: &str, spaces: &Spaces, how: &str) -> Res<Value> {
    let ex = parse(x, spaces)?;
    let r = Run::new(t, None);
    let got = r.eval(&ex, At { node: k, pos: 1, size: 1 })?;
    let (got, kind) = match how {
        "Число" => (Got::Num(r.num(&got)), "Число"), "Строка" => (Got::Text(r.text(&got)), "Строка"), "Булево" => (Got::Bool(r.yes(&got)), "Булево"),
        "" | "Любой" => { let k = match &got { Got::Set(_) => "НеупорядоченныйИтераторУзлов", Got::Num(_) => "Число", Got::Text(_) => "Строка", Got::Bool(_) => "Булево" }; (got, k) }
        _ if !matches!(got, Got::Set(_)) => return Err("Выражение XPath: результат не является набором узлов".into()),
        h => (got, crate::builtins::enum_value("ТипРезультатаDOMXPath", &h.to_lowercase()).unwrap_or("НеупорядоченныйИтераторУзлов")),
    };
    Ok(value(Found { tree: t.clone(), got, kind, at: Cell::new(0) }))
}
impl Extra for Found {
    fn kind(&self) -> &'static str { "РезультатXPath" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let set = if let Got::Set(v) = &self.got { v.as_slice() } else { &[] };
        let not = || crate::interp::Exc::from("РезультатXPath: результат другого типа");
        Ok(Some(match low {
            "типрезультата" | "resulttype" => Value::Sys("ТипРезультатаDOMXPath".into(), self.kind.into()),
            "неверноесостояниеитератора" | "invaliditeratorstate" => Value::Bool(false),
            "числовоезначение" | "numbervalue" => if let Got::Num(n) = self.got { rust_decimal::Decimal::from_f64_retain(n).map_or(Value::Undefined, |n| Value::Num(n.round_dp(15).normalize())) } else { return Err(not()) },
            "строковоезначение" | "stringvalue" => if let Got::Text(t) = &self.got { Value::str(t) } else { return Err(not()) },
            "булевозначение" | "booleanvalue" => if let Got::Bool(b) = self.got { Value::Bool(b) } else { return Err(not()) },
            "значениеодногоузла" | "singlenodevalue" => set.first().map_or(Value::Undefined, |k| node(&self.tree, *k)),
            "размерснимка" | "snapshotlength" => Value::int(set.len() as i64),
            _ => return Ok(None),
        }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let Got::Set(v) = &self.got else { return if matches!(low, "получитьследующий" | "iteratenext") { Err("РезультатXPath: результат не является набором узлов".into()) } else { Ok(None) } };
        Ok(Some(match low {
            "получитьследующий" | "iteratenext" => { let k = self.at.get(); self.at.set(k + 1); v.get(k).map_or(Value::Undefined, |k| node(&self.tree, *k)) }
            "элементснимка" | "snapshotitem" | "получитьэлемент" => v.get(crate::interp::idx(crate::jobs::need(a, 0)?)?).map_or(Value::Undefined, |k| node(&self.tree, *k)),
            "узлы" | "nodes" => fixed(&self.tree, v.clone()),
            _ => { let _ = i; return Ok(None) }
        }))
    }
}
