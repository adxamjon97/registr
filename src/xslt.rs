//! `ПреобразованиеXSL`: XSLT 1.0 over the trees of `dom.rs`. The source, pieces kept in variables and the result live in one tree. Nothing outside the sheet is ever read: `import`, `include` and `document()` are errors.
use crate::dom::{self, Dom, Kind, Spaces, Tree};
use crate::extra::{of, value, Extra};
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::xml::{Reader, Writer};
use crate::xpath::{number, parse, At, Axis, Env, Ex, Got, Run, Step, Test};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

type R<T> = Result<T, String>;
const XSL: &str = "http://www.w3.org/1999/XSL/Transform";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
/// Templates inside templates, and instructions of one transformation.
const DEEP: usize = 1000;
const WORK: usize = 50_000_000;

struct Rule { path: Rc<Ex>, mode: String, weight: f64, at: usize }
struct Key { name: String, path: Rc<Ex>, of: Rc<Ex> }
struct Sheet { t: Rc<Tree>, rules: Vec<Rule>, named: HashMap<String, usize>, globals: Vec<usize>, keys: Vec<Key>, method: String, indent: bool, bare: bool, strip: bool, known: RefCell<HashMap<(usize, String), Rc<Ex>>> }
fn blank(s: &str) -> bool { s.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n')) }
fn split(x: Ex, out: &mut Vec<Ex>) { match x { Ex::Bin("|", a, b) => { split(*a, out); split(*b, out) } x => out.push(x) } }
/// How exact a pattern is when nobody has said it.
fn weight(x: &Ex) -> f64 {
    match x { Ex::Path(None, false, s) if s.len() == 1 && s[0].only.is_empty() => match &s[0].test { Test::Name(_, Some(_)) => 0.0, Test::Order(Some(_)) => 0.0, Test::Name(Some(_), None) => -0.25, _ => -0.5 }, Ex::Path(None, true, s) if s.is_empty() => -0.5, _ => 0.5 }
}
impl Sheet {
    fn new(t: Rc<Tree>) -> R<Sheet> {
        let top = t.root().filter(|r| t.ns(*r) == XSL && matches!(t.local(*r).as_str(), "stylesheet" | "transform")).ok_or("Таблица стилей XSL: корневой элемент должен быть xsl:stylesheet")?;
        let mut s = Sheet { t: t.clone(), rules: vec![], named: HashMap::new(), globals: vec![], keys: vec![], method: String::new(), indent: false, bare: false, strip: false, known: Default::default() };
        let must = |k: usize, n: &str| t.attr_text(k, n).ok_or_else(|| format!("Таблица стилей XSL: у xsl:{} нет «{n}»", t.local(k)));
        for k in t.kids(top) {
            if t.kind(k) != Kind::Element || t.ns(k) != XSL { continue }
            match t.local(k).as_str() {
                "template" => {
                    if let Some(m) = t.attr_text(k, "match") {
                        let own = t.attr_text(k, "priority").and_then(|p| p.trim().parse().ok());
                        let mut v = vec![];
                        split(parse(&m, &Spaces::at(&t, k))?, &mut v);
                        for x in v { let weight = own.unwrap_or_else(|| weight(&x)); s.rules.push(Rule { path: Rc::new(x), mode: t.attr_text(k, "mode").unwrap_or_default(), weight, at: k }) }
                    }
                    if let Some(n) = t.attr_text(k, "name") { s.named.insert(n, k); }
                }
                "variable" | "param" => s.globals.push(k),
                "output" => { if let Some(m) = t.attr_text(k, "method") { s.method = m } let yes = |n: &str| t.attr_text(k, n).as_deref() == Some("yes"); s.indent |= yes("indent"); s.bare |= yes("omit-xml-declaration") }
                "key" => { let (m, u) = (must(k, "match")?, must(k, "use")?); let sp = Spaces::at(&t, k); let of = Rc::new(parse(&u, &sp)?); let mut v = vec![]; split(parse(&m, &sp)?, &mut v); for x in v { s.keys.push(Key { name: must(k, "name")?, path: Rc::new(x), of: of.clone() }) } }
                "strip-space" => s.strip = true,
                "import" | "include" => return Err("Таблица стилей XSL: xsl:import и xsl:include не поддерживаются".into()),
                _ => {}
            }
        }
        // the best comes first, of equal ones the last
        let mut n: Vec<(usize, Rule)> = std::mem::take(&mut s.rules).into_iter().enumerate().collect();
        n.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight).then(b.0.cmp(&a.0)));
        s.rules = n.into_iter().map(|x| x.1).collect();
        Ok(s)
    }
    fn expr(&self, k: usize, x: &str) -> R<Rc<Ex>> {
        if let Some(x) = self.known.borrow().get(&(k, x.to_string())) { return Ok(x.clone()) }
        let e = Rc::new(parse(x, &Spaces::at(&self.t, k))?);
        self.known.borrow_mut().insert((k, x.to_string()), e.clone());
        Ok(e)
    }
}
/// Variables: those of the running template lie above `base`.
#[derive(Default)]
struct Vars { stack: RefCell<Vec<(String, Got)>>, base: Cell<usize>, globals: RefCell<HashMap<String, Got>>, current: Cell<usize>, keys: RefCell<HashMap<(String, String), Vec<usize>>> }
impl Env for Vars {
    fn var(&self, n: &str) -> Option<Got> { let s = self.stack.borrow(); s[self.base.get().min(s.len())..].iter().rev().find(|x| x.0 == n).map(|x| x.1.clone()).or_else(|| self.globals.borrow().get(n).cloned()) }
    fn call(&self, r: &Run, n: &str, a: &[Got]) -> Option<R<Got>> {
        let text = |k: usize| a.get(k).map(|g| r.text(g)).unwrap_or_default();
        Some(Ok(match n {
            "current" => Got::Set(vec![self.current.get()]),
            "key" => { let of: Vec<String> = match a.get(1) { Some(Got::Set(v)) => v.iter().map(|k| r.t.text(*k)).collect(), _ => vec![text(1)] }; let k = self.keys.borrow(); let mut v: Vec<usize> = of.into_iter().flat_map(|t| k.get(&(text(0), t)).cloned().unwrap_or_default()).collect(); v.sort(); v.dedup(); Got::Set(v) }
            "generate-id" => Got::Text(match a.first() { Some(Got::Set(v)) => v.first().map(|k| format!("id{k}")).unwrap_or_default(), _ => format!("id{}", self.current.get()) }),
            "format-number" => Got::Text(formatted(a.first().map_or(f64::NAN, |g| r.num(g)), &text(1))),
            "system-property" => Got::Text(match text(0).as_str() { "xsl:version" => "1.0", "xsl:vendor" => "Registr", _ => "" }.into()),
            "element-available" | "function-available" => Got::Bool(false),
            n if n.ends_with(":node-set") => a.first().cloned()?,
            // of EXSLT: parts of a text as elements `token`; without signs of its own the text is cut by spaces
            "str:tokenize" | "str:split" => {
                let (t, by) = (text(0), a.get(1).map(|_| text(1)));
                let whole = n == "str:split";
                let v: Vec<&str> = match &by { Some(b) if b.is_empty() => t.char_indices().map(|(k, c)| &t[k..k + c.len_utf8()]).collect(), Some(b) if whole => t.split(b.as_str()).collect(), Some(b) => t.split(|c| b.contains(c)).collect(), None if whole => t.split(' ').collect(), None => t.split(['\t', '\r', '\n', ' ']).collect() };
                let mut s = vec![];
                for x in v.into_iter().filter(|x| !x.is_empty()) {
                    match r.t.make(crate::dom::Kind::Element, "token", None, "").and_then(|e| r.t.make(crate::dom::Kind::Text, "#text", None, x).map(|k| { r.t.add(e, k); e })) { Ok(e) => s.push(e), Err(e) => return Some(Err(e)) }
                }
                Got::Set(s)
            }
            "document" => return Some(Err("XSL: document() не поддерживается".into())),
            _ => return None,
        }))
    }
}
/// `#,##0.00`
fn formatted(n: f64, how: &str) -> String {
    if n.is_nan() { return "NaN".into() }
    let (plus, minus) = how.split_once(';').map_or((how, None), |(a, b)| (a, Some(b)));
    let p = if n < 0.0 { minus.unwrap_or(plus) } else { plus };
    let sign = |c: char| matches!(c, '#' | '0' | ',' | '.');
    let (b, e) = (p.find(sign).unwrap_or(p.len()), p.rfind(sign).map_or(p.len(), |k| k + 1));
    let (whole, part) = p[b..e.max(b)].split_once('.').unwrap_or((&p[b..e.max(b)], ""));
    let below = n < 0.0;
    let n = n.abs() * if p.contains('%') { 100.0 } else { 1.0 };
    let t = format!("{:.*}", part.len(), n);
    let (a, f) = t.split_once('.').unwrap_or((&t, ""));
    let least = whole.chars().filter(|c| *c == '0').count();
    let mut a = if a == "0" && least == 0 { String::new() } else { format!("{:0>1$}", a, least) };
    if let Some((_, g)) = whole.rsplit_once(',') { let g = g.len().max(1); let c: Vec<char> = a.chars().collect(); a = c.iter().enumerate().flat_map(|(k, x)| [(k > 0 && (c.len() - k) % g == 0).then_some(','), Some(*x)]).flatten().collect() }
    let mut f = f.to_string();
    while f.len() > part.chars().filter(|c| *c == '0').count() && f.ends_with('0') { f.pop(); }
    format!("{}{}{a}{}{f}{}", if below && minus.is_none() { "-" } else { "" }, &p[..b], if f.is_empty() { "" } else { "." }, &p[e.max(b)..])
}
struct Work<'a> { s: &'a Sheet, r: Run<'a>, v: &'a Vars, deep: Cell<usize>, done: Cell<usize> }
impl Work<'_> {
    fn t(&self) -> &Tree { self.r.t }
    fn eval(&self, k: usize, x: &str, at: At) -> R<Got> { let e = self.s.expr(k, x)?; self.v.current.set(at.node); self.r.eval(&e, at).map_err(|x| format!("xsl:{}: {x}", self.s.t.local(k))) }
    fn said(&self, k: usize, n: &str) -> Option<String> { self.s.t.attr_text(k, n) }
    fn must(&self, k: usize, n: &str) -> R<String> { self.said(k, n).ok_or_else(|| format!("Таблица стилей XSL: у xsl:{} нет «{n}»", self.s.t.local(k))) }
    /// `текст{выражение}текст`
    fn filled(&self, k: usize, x: &str, at: At) -> R<String> {
        let mut o = String::new();
        let mut c = x.char_indices().peekable();
        while let Some((i, x1)) = c.next() {
            match x1 {
                '{' if c.peek().is_some_and(|n| n.1 == '{') => { c.next(); o.push('{') }
                '}' => { if c.peek().is_some_and(|n| n.1 == '}') { c.next(); } o.push('}') }
                '{' => { let mut q = None; let mut e = None; for (j, y) in c.by_ref() { match (q, y) { (None, '}') => { e = Some(j); break } (None, '"' | '\'') => q = Some(y), (Some(z), y) if z == y => q = None, _ => {} } } let e = e.ok_or_else(|| format!("Таблица стилей XSL: не закрыто «{x}»"))?; o += &self.r.text(&self.eval(k, &x[i + 1..e], at)?) }
                y => o.push(y),
            }
        }
        Ok(o)
    }
    // ---- which template
    fn fits(&self, x: &Ex, k: usize) -> R<bool> {
        match x { Ex::Path(None, root, s) => self.led(s, s.len(), *root, k), x => Ok(matches!(self.r.eval(x, At { node: 0, pos: 1, size: 1 })?, Got::Set(v) if v.contains(&k))) }
    }
    fn led(&self, s: &[Step], n: usize, root: bool, k: usize) -> R<bool> {
        let t = self.t();
        if n == 0 { return Ok(!root || matches!(t.kind(k), Kind::Document | Kind::Piece)) }
        let x = &s[n - 1];
        if x.axis == Axis::DescendantSelf { let mut u = Some(k); while let Some(k) = u { if self.led(s, n - 1, root, k)? { return Ok(true) } u = t.up(k) } return Ok(false) }
        let Some(p) = t.up(k) else { return Ok(false) };
        if (t.kind(k) == Kind::Attr) != (x.axis == Axis::Attribute) || !self.r.fits(k, x) { return Ok(false) }
        if !x.only.is_empty() { let all = self.r.axis(p, x.axis).into_iter().filter(|k| self.r.fits(*k, x)).collect(); if !self.r.narrowed(all, &x.only)?.contains(&k) { return Ok(false) } }
        self.led(s, n - 1, root, p)
    }
    fn apply(&self, nodes: Vec<usize>, mode: &str, given: &[(String, Got)], out: usize) -> R<()> {
        let size = nodes.len();
        for (n, k) in nodes.into_iter().enumerate() {
            let at = At { node: k, pos: n + 1, size };
            let mut rule = None;
            for r in self.s.rules.iter().filter(|r| r.mode == mode) { if self.fits(&r.path, k)? { rule = Some(r.at); break } }
            match rule {
                Some(r) => self.call(r, at, given, out)?,
                None => match self.t().kind(k) {
                    Kind::Document | Kind::Element | Kind::Piece => { self.down()?; self.apply(self.kids(k), mode, &[], out)?; self.deep.set(self.deep.get() - 1) }
                    Kind::Text | Kind::Data | Kind::Attr => self.text(out, &self.t().text(k))?,
                    _ => {}
                },
            }
        }
        Ok(())
    }
    fn kids(&self, k: usize) -> Vec<usize> { let mut v = self.t().kids(k); if self.s.strip { v.retain(|k| self.t().kind(*k) != Kind::Text || !blank(&self.t().text(*k))) } v }
    fn down(&self) -> R<()> { self.deep.set(self.deep.get() + 1); if self.deep.get() > DEEP { return Err("Преобразование XSL: слишком глубокая вложенность шаблонов".into()) } Ok(()) }
    fn call(&self, tpl: usize, at: At, given: &[(String, Got)], out: usize) -> R<()> {
        self.down()?;
        let (base, top) = (self.v.base.get(), self.v.stack.borrow().len());
        self.v.base.set(top);
        let r = self.body(tpl, at, given, out);
        self.v.stack.borrow_mut().truncate(top);
        self.v.base.set(base);
        self.deep.set(self.deep.get() - 1);
        r
    }
    // ---- the result
    fn text(&self, out: usize, s: &str) -> R<()> {
        if s.is_empty() { return Ok(()) }
        let t = self.t();
        let last = t.nodes.borrow()[out].kids.last().copied();
        if let Some(l) = last.filter(|l| t.kind(*l) == Kind::Text) { t.nodes.borrow_mut()[l].value += s; return Ok(()) }
        let x = t.make(Kind::Text, "#text", None, s)?;
        t.add(out, x);
        Ok(())
    }
    fn attr(&self, out: usize, name: &str, ns: &str, v: &str) -> R<()> { if self.t().kind(out) == Kind::Element { self.t().set_attr(out, name, Some(ns), v)?; } Ok(()) }
    /// Spaces that are known where a node stands go with it, because texts may name them.
    fn spaces(&self, from: &Tree, k: usize, to: usize) -> R<()> {
        let (mut seen, mut at) = (vec![], Some(k));
        while let Some(k) = at {
            for a in from.attrs(k) { let n = from.name(a); if n != "xmlns" && !n.starts_with("xmlns:") || seen.contains(&n) { continue } let u = from.text(a); if u != XSL && (n != "xmlns" || !self.t().ns(to).is_empty() || self.t().name(to).contains(':')) && self.t().space(to, n.strip_prefix("xmlns:").unwrap_or("")).as_deref() != Some(&u) { self.attr(to, &n, XMLNS, &u)? } seen.push(n) }
            at = from.up(k);
        }
        Ok(())
    }
    fn copied(&self, k: usize, out: usize) -> R<()> {
        let t = self.t();
        match t.kind(k) {
            Kind::Document | Kind::Piece => { for x in t.kids(k) { self.copied(x, out)? } }
            Kind::Attr => self.attr(out, &t.name(k), &t.ns(k), &t.text(k))?,
            Kind::Text | Kind::Data => self.text(out, &t.text(k))?,
            kind => { let x = t.copy(t, k, true)?; t.add(out, x); if kind == Kind::Element { self.spaces(t, k, x)? } }
        }
        Ok(())
    }
    /// What a variable, a parameter or an attribute holds.
    fn held(&self, k: usize, at: At) -> R<Got> {
        if let Some(x) = self.said(k, "select") { return self.eval(k, &x, at) }
        if self.s.t.kids(k).is_empty() { return Ok(Got::Text(String::new())) }
        let p = self.t().make(Kind::Piece, "#document-fragment", None, "")?;
        self.body(k, at, &[], p)?;
        Ok(Got::Set(vec![p]))
    }
    fn inside(&self, k: usize, at: At) -> R<String> { let g = self.held(k, at)?; Ok(self.r.text(&g)) }
    fn given(&self, k: usize, at: At) -> R<Vec<(String, Got)>> { self.s.t.kids(k).into_iter().filter(|x| self.s.t.ns(*x) == XSL && self.s.t.local(*x) == "with-param").map(|x| Ok((self.must(x, "name")?, self.held(x, at)?))).collect() }
    fn sorted(&self, k: usize, v: Vec<usize>) -> R<Vec<usize>> {
        let by: Vec<usize> = self.s.t.kids(k).into_iter().filter(|x| self.s.t.ns(*x) == XSL && self.s.t.local(*x) == "sort").collect();
        if by.is_empty() { return Ok(v) }
        let size = v.len();
        let mut all = vec![];
        for (n, k) in v.into_iter().enumerate() { let mut w = vec![]; for b in &by { let at = At { node: k, pos: n + 1, size }; let g = self.eval(*b, &self.said(*b, "select").unwrap_or_else(|| ".".into()), at)?; w.push((self.r.num(&g), self.r.text(&g))) } all.push((w, k)) }
        let how: Vec<(bool, bool)> = by.iter().map(|b| (self.said(*b, "data-type").as_deref() == Some("number"), self.said(*b, "order").as_deref() == Some("descending"))).collect();
        all.sort_by(|a, b| { for (k, (num, back)) in how.iter().enumerate() { let o = if *num { let f = |x: f64| if x.is_nan() { f64::NEG_INFINITY } else { x }; f(a.0[k].0).total_cmp(&f(b.0[k].0)) } else { a.0[k].1.to_lowercase().cmp(&b.0[k].1.to_lowercase()) }; if o.is_ne() { return if *back { o.reverse() } else { o } } } std::cmp::Ordering::Equal });
        Ok(all.into_iter().map(|x| x.1).collect())
    }
    fn body(&self, k: usize, at: At, given: &[(String, Got)], out: usize) -> R<()> {
        let top = self.v.stack.borrow().len();
        for x in self.s.t.kids(k) { self.step(x, at, given, out)? }
        // variables end with the body where they are
        self.v.stack.borrow_mut().truncate(top);
        Ok(())
    }
    fn step(&self, k: usize, at: At, given: &[(String, Got)], out: usize) -> R<()> {
        self.done.set(self.done.get() + 1);
        if self.done.get() > WORK { return Err("Преобразование XSL: слишком много работы".into()) }
        let (s, t) = (&self.s.t, self.t());
        match s.kind(k) { Kind::Text | Kind::Data => { let x = s.text(k); return if blank(&x) { Ok(()) } else { self.text(out, &x) } } Kind::Element => {} _ => return Ok(()) }
        if s.ns(k) != XSL {
            let e = t.make(Kind::Element, &s.name(k), Some(&s.ns(k)), "")?;
            t.add(out, e);
            self.spaces(s, k, e)?;
            for a in s.attrs(k) { let n = s.name(a); if n == "xmlns" || n.starts_with("xmlns:") || s.ns(a) == XSL { continue } let v = self.filled(k, &s.text(a), at)?; self.attr(e, &n, &s.ns(a), &v)? }
            return self.body(k, at, &[], e)
        }
        // the name and the space of what is made
        let named = |attr: bool| -> R<(String, String)> {
            let n = self.filled(k, &self.must(k, "name")?, at)?;
            if n.is_empty() || n.contains(|c: char| c.is_whitespace() || "<>&\"'/=".contains(c)) { return Err(format!("Преобразование XSL: неверное имя «{n}»")) }
            let p = n.split_once(':').map_or("", |x| x.0).to_string();
            let u = match self.said(k, "namespace") { Some(u) => self.filled(k, &u, at)?, None if p.is_empty() && attr => String::new(), None => s.space(k, &p).or_else(|| p.is_empty().then(String::new)).ok_or_else(|| format!("Преобразование XSL: неизвестный префикс «{p}»"))? };
            Ok((if attr && p.is_empty() && !u.is_empty() { format!("ns0:{n}") } else { n }, u))
        };
        match s.local(k).as_str() {
            "value-of" => { let g = self.eval(k, &self.must(k, "select")?, at)?; self.text(out, &self.r.text(&g))? }
            "text" => self.text(out, &s.text(k))?,
            "variable" => { let g = self.held(k, at)?; self.v.stack.borrow_mut().push((self.must(k, "name")?, g)) }
            "param" => { let n = self.must(k, "name")?; let g = match given.iter().find(|x| x.0 == n) { Some(x) => x.1.clone(), None => self.held(k, at)? }; self.v.stack.borrow_mut().push((n, g)) }
            "apply-templates" => {
                let v = match self.said(k, "select") { Some(x) => match self.eval(k, &x, at)? { Got::Set(v) => v, _ => return Err("xsl:apply-templates: «select» не является набором узлов".into()) }, None => self.kids(at.node) };
                let p = self.given(k, at)?;
                self.apply(self.sorted(k, v)?, &self.said(k, "mode").unwrap_or_default(), &p, out)?
            }
            "call-template" => { let n = self.must(k, "name")?; let r = *self.s.named.get(&n).ok_or_else(|| format!("Преобразование XSL: нет шаблона «{n}»"))?; let p = self.given(k, at)?; self.call(r, at, &p, out)? }
            "for-each" => {
                let Got::Set(v) = self.eval(k, &self.must(k, "select")?, at)? else { return Err("xsl:for-each: «select» не является набором узлов".into()) };
                let v = self.sorted(k, v)?;
                let size = v.len();
                for (n, x) in v.into_iter().enumerate() { self.body(k, At { node: x, pos: n + 1, size }, &[], out)? }
            }
            "if" => if self.r.yes(&self.eval(k, &self.must(k, "test")?, at)?) { self.body(k, at, &[], out)? },
            "choose" => for x in s.kids(k) { if s.kind(x) == Kind::Element && match s.local(x).as_str() { "when" => self.r.yes(&self.eval(x, &self.must(x, "test")?, at)?), l => l == "otherwise" } { self.body(x, at, &[], out)?; break } },
            "element" => { let (n, u) = named(false)?; let e = t.make(Kind::Element, &n, Some(&u), "")?; t.add(out, e); self.spaces(s, k, e)?; self.body(k, at, &[], e)? }
            "attribute" => { let (n, u) = named(true)?; if n == "xmlns" { return Err("xsl:attribute: имя «xmlns» недопустимо".into()) } let v = self.inside(k, at)?; self.attr(out, &n, &u, &v)? }
            "comment" => { let v = self.inside(k, at)?; let x = t.make(Kind::Comment, "#comment", None, &v)?; t.add(out, x) }
            "processing-instruction" => { let (n, _) = named(true)?; let v = self.inside(k, at)?; let x = t.make(Kind::Order, &n, None, &v)?; t.add(out, x) }
            "copy-of" => match self.eval(k, &self.must(k, "select")?, at)? { Got::Set(v) => for x in v { self.copied(x, out)? }, g => self.text(out, &self.r.text(&g))? },
            "copy" => match t.kind(at.node) {
                Kind::Element => { let e = t.make(Kind::Element, &t.name(at.node), Some(&t.ns(at.node)), "")?; t.add(out, e); self.spaces(t, at.node, e)?; self.body(k, at, &[], e)? }
                Kind::Document | Kind::Piece => self.body(k, at, &[], out)?,
                _ => self.copied(at.node, out)?,
            },
            "number" => {
                let n = match self.said(k, "value") { Some(x) => self.r.num(&self.eval(k, &x, at)?).round(), None => { let me = t.name(at.node); let up = t.up(at.node).map(|u| t.kids(u)).unwrap_or_default(); 1.0 + up.iter().take_while(|x| **x != at.node).filter(|x| t.name(**x) == me).count() as f64 } };
                let how = self.said(k, "format").unwrap_or_else(|| "1".into());
                let c = how.trim_matches(|c: char| !c.is_alphanumeric());
                let x = if matches!(c, "a" | "A") && n >= 1.0 { let (mut n, mut x) = (n as usize, String::new()); while n > 0 { x.insert(0, (b'a' + ((n - 1) % 26) as u8) as char); n = (n - 1) / 26 } if c == "A" { x.to_uppercase() } else { x } } else { format!("{:0>1$}", number(n), c.len()) };
                self.text(out, &how.replacen(c, &x, 1))?
            }
            "message" => if self.said(k, "terminate").as_deref() == Some("yes") { return Err(format!("Преобразование XSL прервано: {}", self.inside(k, at)?)) },
            "sort" | "with-param" | "fallback" => {}
            n => return Err(format!("Преобразование XSL: xsl:{n} не поддерживается")),
        }
        Ok(())
    }
}
/// Makes the result of a sheet from a document.
fn transform(s: &Sheet, t: &Rc<Tree>, given: &[(String, String)], to: Option<&mut Writer>) -> R<String> {
    let v = Vars::default();
    let w = Work { s, r: Run::new(t, Some(&v)), v: &v, deep: Cell::new(0), done: Cell::new(0) };
    let at = At { node: 0, pos: 1, size: 1 };
    for g in &s.keys { for k in t.all(0).into_iter().flat_map(|k| std::iter::once(k).chain(t.attrs(k))) { if w.fits(&g.path, k)? { let of = w.r.eval(&g.of, At { node: k, pos: 1, size: 1 })?; let all: Vec<String> = match &of { Got::Set(x) => x.iter().map(|k| t.text(*k)).collect(), g => vec![w.r.text(g)] }; for x in all { v.keys.borrow_mut().entry((g.name.clone(), x)).or_default().push(k) } } } }
    // a variable may stand before the one it needs
    let mut wait: Vec<usize> = s.globals.clone();
    while !wait.is_empty() {
        let (mut left, mut why) = (vec![], String::new());
        for k in &wait {
            let n = w.must(*k, "name")?;
            let g = match given.iter().find(|x| x.0 == n && s.t.local(*k) == "param") { Some(x) => Ok(Got::Text(x.1.clone())), None => w.held(*k, at) };
            match g { Ok(g) => { v.globals.borrow_mut().insert(n, g); } Err(x) => { why = x; left.push(*k) } }
        }
        if left.len() == wait.len() { return Err(why) }
        wait = left;
    }
    let out = t.make(Kind::Piece, "#document-fragment", None, "")?;
    w.apply(vec![0], "", &[], out)?;
    if let Some(to) = to { dom::write(t, out, to)?; return Ok(String::new()) }
    let html = s.method == "html" || s.method.is_empty() && t.kids(out).iter().find(|k| t.kind(**k) == Kind::Element).is_some_and(|k| t.name(*k).eq_ignore_ascii_case("html"));
    if s.method == "text" { return Ok(t.text(out)) }
    let mut x = if html { Writer::of_html() } else { Writer::of_text() };
    x.ready = true;
    x.pretty = s.indent && !html;
    if !html && !s.bare { x.declaration() }
    dom::write(t, out, &mut x)?;
    Ok(x.close()?.text())
}
#[derive(Default)]
struct Turner { sheet: RefCell<Option<Rc<Sheet>>>, given: RefCell<Vec<(String, String)>> }
fn read(i: &Interp, v: &Value, how: &str) -> Res<Rc<Tree>> {
    if how.ends_with("изузла") || how.ends_with("node") { let d = of::<Dom>(v).ok_or("ПреобразованиеXSL: нужен узел документа")?; let t = Tree::new(false); for k in if d.tree.kind(d.at) == Kind::Document { d.tree.kids(d.at) } else { vec![d.at] } { let x = t.copy(&d.tree, k, true)?; t.add(0, x) } return Ok(t) }
    let s = i.text(v)?;
    if how.ends_with("изфайла") || how.ends_with("file") { i.guard("открытьфайл", &[v.clone()])?; return Ok(dom::build(&mut Reader::file(&s)?)?) }
    Ok(dom::build(&mut Reader::open(s.trim_start_matches('\u{feff}').trim_start()))?)
}
impl Extra for Turner {
    fn kind(&self) -> &'static str { "ПреобразованиеXSL" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "загрузитьтаблицустилейxslизстроки" | "loadxslstylesheetfromstring" | "загрузитьизстроки" | "loadfromstring" | "загрузитьтаблицустилейxslизфайла" | "loadxslstylesheetfromfile" | "загрузитьизфайла" | "loadfromfile" | "загрузитьтаблицустилейxslизузла" | "loadxslstylesheetfromnode" | "загрузитьизузла" | "loadfromnode" => { *self.sheet.borrow_mut() = Some(Rc::new(Sheet::new(read(i, need(a, 0)?, low)?)?)); Value::Undefined }
            "преобразоватьизстроки" | "transformfromstring" | "преобразоватьизфайла" | "transformfromfile" | "преобразоватьизузла" | "transformfromnode" => {
                let s = self.sheet.borrow().clone().ok_or("ПреобразованиеXSL: таблица стилей не загружена")?;
                let t = read(i, need(a, 0)?, low)?;
                let g = self.given.borrow().clone();
                match given(a, 1) { Some(Value::Obj(o)) if matches!(**o, Obj::XmlWriter(_)) => { transform(&s, &t, &g, Some(&mut crate::xml::writer(o)?.borrow_mut()))?; Value::Undefined } _ => Value::str(&transform(&s, &t, &g, None)?) }
            }
            "добавитьпараметр" | "addparameter" => { let (n, v) = (i.text(need(a, 0)?)?, i.xml_text(need(a, 1)?)?); let mut g = self.given.borrow_mut(); g.retain(|x| x.0 != n); g.push((n, v)); Value::Undefined }
            "удалитьпараметр" | "removeparameter" => { let n = i.text(need(a, 0)?)?; self.given.borrow_mut().retain(|x| x.0 != n); Value::Undefined }
            "очистить" | "clear" => { *self.sheet.borrow_mut() = None; self.given.borrow_mut().clear(); Value::Undefined }
            _ => return Ok(None),
        }))
    }
}
pub(crate) fn new(_: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> { Ok(matches!(low, "преобразованиеxsl" | "xsltransform").then(|| value(Turner::default()))) }
