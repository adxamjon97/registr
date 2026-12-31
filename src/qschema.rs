//! `СхемаЗапроса`: a query as objects that a module looks at and changes. A text is cut into its parts and put together again; expressions stay as they were written, so a query keeps its meaning.
use crate::extra::{of, of_list, value, Extra, List};
use crate::interp::{idx, truth, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::meta::Ty;
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

#[path = "query_draft.rs"]
pub mod draft;

type R<T> = Result<T, String>;
/// Queries inside queries.
const DEEP: usize = 100;

// ---- words of a text
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Word, Param, Sign, Rest }
#[derive(Clone, Debug)]
struct Bit { what: What, low: String, from: usize, to: usize }
/// Words in English and what stands for both, only those that part a query.
const WORDS: &[(&str, &str)] = &[("select", "выбрать"), ("allowed", "разрешенные"), ("разрешённые", "разрешенные"), ("distinct", "различные"), ("top", "первые"), ("as", "как"), ("into", "поместить"), ("from", "из"), ("where", "где"), ("group", "сгруппировать"), ("by", "по"), ("on", "по"), ("having", "имеющие"), ("order", "упорядочить"), ("union", "объединить"), ("all", "все"), ("totals", "итоги"), ("left", "левое"), ("right", "правое"), ("full", "полное"), ("inner", "внутреннее"), ("outer", "внешнее"), ("join", "соединение"), ("and", "и"), ("or", "или"), ("not", "не"), ("in", "в"), ("between", "между"), ("like", "подобно"), ("is", "есть"), ("refs", "ссылка"), ("case", "выбор"), ("when", "когда"), ("then", "тогда"), ("else", "иначе"), ("end", "конец"), ("desc", "убыв"), ("asc", "возр"), ("drop", "уничтожить"), ("true", "истина"), ("false", "ложь"), ("undefined", "неопределено"), ("index", "индексировать"), ("for", "для"), ("update", "изменения"), ("overall", "общие"), ("autoorder", "автоупорядочивание"), ("grouping", "группирующим"), ("sets", "наборам"), ("sum", "сумма"), ("count", "количество"), ("min", "минимум"), ("max", "максимум"), ("avg", "среднее")];
fn words(c: &[char]) -> R<Vec<Bit>> {
    let (mut i, mut out) = (0, vec![]);
    let letter = |x: char| x.is_alphanumeric() || x == '_';
    while i < c.len() {
        let from = i;
        let what = match c[i] {
            x if x.is_whitespace() || matches!(x, '\u{feff}' | '\u{200b}') => { i += 1; continue }
            '/' if c.get(i + 1) == Some(&'/') => { while i < c.len() && c[i] != '\n' { i += 1 } continue }
            '"' => { i += 1; loop { match c.get(i) { None => return Err("СхемаЗапроса: не закрыта строка".into()), Some('"') if c.get(i + 1) == Some(&'"') => i += 2, Some('"') => { i += 1; break } _ => i += 1 } } What::Rest }
            '&' => { i += 1; while i < c.len() && letter(c[i]) { i += 1 } What::Param }
            x if x.is_ascii_digit() => { while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) { i += 1 } What::Rest }
            x if letter(x) => { while i < c.len() && letter(c[i]) { i += 1 } What::Word }
            _ => { i += 1; What::Sign }
        };
        let mut low: String = c[from..i].iter().collect::<String>().to_lowercase();
        // a name after a dot is never a word of the language
        if what == What::Word && !out.last().is_some_and(|b: &Bit| b.low == ".") { if let Some(w) = WORDS.iter().find(|w| w.0 == low) { low = w.1.into() } }
        out.push(Bit { what, low, from, to: i });
    }
    Ok(out)
}

// ---- the parts of a query
#[derive(Default)]
pub(crate) struct Schema { batch: RefCell<Vec<Rc<Query>>> }
struct Query {
    home: Weak<Schema>, drop: RefCell<Option<String>>, allowed: Cell<bool>, into: RefCell<String>, ops: RefCell<Vec<Rc<Op>>>, cols: RefCell<Vec<Rc<RefCell<String>>>>,
    order: RefCell<Vec<Rc<Sort>>>, auto: Cell<bool>, sums: RefCell<Vec<String>>, overall: Cell<bool>, by: RefCell<Vec<String>>, index: RefCell<Vec<String>>, /** `УНИКАЛЬНО` and sets of indexes are kept as they are written. */ index_text: RefCell<String>, update: RefCell<Option<Vec<String>>>,
}
struct Sort { on: RefCell<String>, way: RefCell<&'static str> }
struct Op { distinct: Cell<bool>, top: Cell<Option<u64>>, all: Cell<bool>, fields: RefCell<Vec<String>>, sources: RefCell<Vec<Rc<Source>>>, filter: RefCell<Vec<String>>, group: RefCell<Vec<String>>, /** `ГРУППИРУЮЩИМ НАБОРАМ (…)` */ sets: RefCell<String> }
enum Table { Named(String, Vec<String>), Temp(String), Inner(Rc<Query>) }
struct Source { table: RefCell<Table>, alias: RefCell<String>, joins: RefCell<Vec<Rc<Join>>> }
struct Join { to: Rc<Source>, kind: RefCell<&'static str>, on: RefCell<String> }
const JOINS: &[(&str, &str, &str)] = &[("левое", "ЛевоеВнешнее", "ЛЕВОЕ СОЕДИНЕНИЕ"), ("правое", "ПравоеВнешнее", "ПРАВОЕ СОЕДИНЕНИЕ"), ("полное", "ПолноеВнешнее", "ПОЛНОЕ СОЕДИНЕНИЕ"), ("внутреннее", "Внутреннее", "ВНУТРЕННЕЕ СОЕДИНЕНИЕ")];
const WAYS: &[(&str, &str)] = &[("ПоВозрастанию", ""), ("ПоУбыванию", " УБЫВ"), ("ПоИерархии", " ИЕРАРХИЯ"), ("ПоУбываниюИерархии", " ИЕРАРХИЯ УБЫВ")];
const TOTALS: &[&str] = &["сумма", "количество", "минимум", "максимум", "среднее"];
impl Op { fn new() -> Rc<Op> { Rc::new(Op { distinct: Cell::new(false), top: Cell::new(None), all: Cell::new(true), fields: Default::default(), sources: Default::default(), filter: Default::default(), group: Default::default(), sets: Default::default() }) } }
impl Query {
    fn new(home: Weak<Schema>) -> Query { Query { home, drop: Default::default(), allowed: Cell::new(false), into: Default::default(), ops: Default::default(), cols: Default::default(), order: Default::default(), auto: Cell::new(false), sums: Default::default(), overall: Cell::new(false), by: Default::default(), index: Default::default(), index_text: Default::default(), update: Default::default() } }
    fn fresh(home: Weak<Schema>) -> Rc<Query> { let q = Query::new(home); q.ops.borrow_mut().push(Op::new()); Rc::new(q) }
    fn empty(&self) -> bool { self.drop.borrow().is_none() && self.cols.borrow().is_empty() && self.ops.borrow().iter().all(|o| o.sources.borrow().is_empty() && o.fields.borrow().is_empty()) }
}

// ---- from a text
struct Cut<'a> { c: &'a [char], t: Vec<Bit>, i: usize, home: Weak<Schema>, /** Knows the fields behind `*`. */ who: Option<&'a Interp>, deep: usize }
impl Cut<'_> {
    /// A word of the language at this place; names after a dot and after `КАК` are not.
    fn at(&self, n: usize) -> &str { self.t.get(self.i + n).filter(|b| b.what != What::Rest && !(b.what == What::Word && self.i + n > 0 && matches!(self.t[self.i + n - 1].low.as_str(), "." | "как"))).map_or("", |b| &b.low) }
    fn end(&self) -> bool { self.i >= self.t.len() }
    fn eat(&mut self, w: &str) -> bool { let y = self.at(0) == w; self.i += y as usize; y }
    fn need(&mut self, w: &str) -> R<()> { if self.eat(w) { return Ok(()) } let line = self.t.get(self.i).map_or(self.c.len(), |b| b.from); Err(format!("СхемаЗапроса, строка {}: ожидается {}", self.c[..line].iter().filter(|c| **c == '\n').count() + 1, w.to_uppercase())) }
    fn raw(&self, a: usize, b: usize) -> String { if a >= b { return String::new() } text(self.c, &self.t[a..b]) }
    fn name(&mut self) -> R<String> { match self.t.get(self.i) { Some(b) if b.what == What::Word => { self.i += 1; Ok(self.c[b.from..b.to].iter().collect()) } _ => { self.need("имя")?; Ok(String::new()) } } }
    /// Goes to the first word outside parentheses that `stop` knows; gives where it began.
    fn skip(&mut self, stop: impl Fn(&Self) -> bool) -> R<usize> {
        let from = self.i;
        let (mut deep, mut cases) = (0i32, 0i32);
        while !self.end() {
            let w = self.at(0).to_string();
            if deep == 0 && cases == 0 && (matches!(w.as_str(), ")" | ";") || stop(self)) { break }
            match w.as_str() { "(" => deep += 1, ")" => deep -= 1, "выбор" => cases += 1, "конец" => cases -= 1, _ => {} }
            self.i += 1;
        }
        if deep != 0 || cases > 0 { return Err("СхемаЗапроса: не закрыта скобка или ВЫБОР".into()) }
        Ok(from)
    }
    fn clause(&self) -> bool {
        match self.at(0) { "из" | "где" | "сгруппировать" | "имеющие" | "объединить" | "упорядочить" | "индексировать" | "автоупорядочивание" | "поместить" => true, "итоги" => true, "для" => self.at(1) == "изменения", _ => false }
    }
    /// Expressions with commas between them.
    fn list(&mut self) -> R<Vec<String>> { let mut v = vec![]; loop { let from = self.skip(|s| s.at(0) == "," || s.clause())?; if from == self.i { self.need("выражение")? } v.push(self.raw(from, self.i)); if !self.eat(",") { return Ok(v) } } }
    /// Conditions with `И` between them; a condition with `ИЛИ` outside parentheses is one.
    fn all_of(&mut self, stop: impl Fn(&Self) -> bool) -> R<Vec<String>> {
        let (begin, mut v) = (self.i, vec![]);
        let mut or = false;
        loop {
            let between = Cell::new(false);
            let from = self.i;
            loop {
                self.skip(|s| s.clause() || matches!(s.at(0), "и" | "или" | "между") || stop(s))?;
                match self.at(0) { "между" => { between.set(true); self.i += 1 } "и" if between.get() => { between.set(false); self.i += 1 } "или" => { or = true; self.i += 1 } _ => break }
            }
            if from == self.i { self.need("условие")? }
            v.push(self.raw(from, self.i));
            if !self.eat("и") { break }
        }
        Ok(if or { vec![self.raw(begin, self.i)] } else { v })
    }
    fn batch(&mut self) -> R<Vec<Rc<Query>>> {
        let mut v = vec![];
        loop {
            while self.eat(";") {}
            if self.end() { return if v.is_empty() { self.need("выбрать").map(|_| v) } else { Ok(v) } }
            if self.eat("уничтожить") { let q = Query::new(self.home.clone()); *q.drop.borrow_mut() = Some(self.name()?); v.push(Rc::new(q)) } else { let q = self.query()?; v.push(q) }
            if !self.end() && self.at(0) != ";" { self.need(";")? }
        }
    }
    fn query(&mut self) -> R<Rc<Query>> {
        self.deep += 1;
        if self.deep > DEEP { return Err("СхемаЗапроса: слишком глубокая вложенность".into()) }
        let q = Query::new(self.home.clone());
        let mut all = true;
        loop {
            let o = self.select(&q)?;
            o.all.set(all);
            q.ops.borrow_mut().push(o);
            self.update(&q)?;
            if !self.eat("объединить") { break }
            all = self.eat("все");
        }
        loop {
            if self.eat("упорядочить") {
                self.need("по")?;
                for x in self.list()? {
                    // the words of the way stand at the end
                    let c: Vec<char> = x.chars().collect();
                    let mut t = words(&c)?;
                    let (mut desc, mut tree) = (false, false);
                    while t.len() > 1 { match t.last().map(|b| b.low.as_str()) { Some("убыв") => desc = true, Some("возр") => {} Some("иерархия" | "иерархии" | "hierarchy") => tree = true, _ => break } t.pop(); }
                    q.order.borrow_mut().push(Rc::new(Sort { on: RefCell::new(text(&c, &t)), way: RefCell::new(WAYS[desc as usize + 2 * tree as usize].0) }));
                }
            } else if self.eat("автоупорядочивание") { q.auto.set(true)
            } else if self.eat("индексировать") {
                self.need("по")?;
                let from = self.i;
                let v = self.list()?;
                let last = |x: &String| x.to_lowercase().split_whitespace().last().is_some_and(|w| matches!(w, "уникально" | "unique")) && x.contains(char::is_whitespace);
                if matches!(self.t[from].low.as_str(), "наборам") || v.last().is_some_and(last) { *q.index_text.borrow_mut() = self.raw(from, self.i) } else { *q.index.borrow_mut() = v }
            } else if self.eat("итоги") {
                let from = self.skip(|s| s.at(0) == "по")?;
                if from != self.i { let to = self.i; self.i = from; let mut v = vec![]; while self.i < to { let from = self.skip(|s| matches!(s.at(0), "," | "по"))?; v.push(self.raw(from, self.i)); self.eat(","); } *q.sums.borrow_mut() = v }
                self.need("по")?;
                for x in self.list()? { if matches!(x.to_lowercase().as_str(), "общие" | "overall") { q.overall.set(true) } else { q.by.borrow_mut().push(x) } }
            } else if self.at(0) == "для" { self.update(&q)?
            } else { self.deep -= 1; return Ok(Rc::new(q)) }
        }
    }
    fn update(&mut self, q: &Query) -> R<()> {
        if !(self.at(0) == "для" && self.at(1) == "изменения") { return Ok(()) }
        self.i += 2;
        self.eat("of");
        let named = !self.end() && !self.clause() && !matches!(self.at(0), ")" | ";");
        *q.update.borrow_mut() = Some(if named { self.list()? } else { vec![] });
        Ok(())
    }
    fn select(&mut self, q: &Query) -> R<Rc<Op>> {
        self.need("выбрать")?;
        let o = Op::new();
        loop {
            if self.eat("разрешенные") { q.allowed.set(true) } else if self.eat("различные") { o.distinct.set(true) }
            else if self.at(0) == "первые" && self.t.get(self.i + 1).is_some_and(|b| self.c[b.from].is_ascii_digit()) { self.i += 1; o.top.set(self.raw(self.i, self.i + 1).parse().ok()); self.i += 1 } else { break }
        }
        let first = q.ops.borrow().is_empty();
        let mut fields = vec![];
        loop {
            let from = self.skip(|s| s.at(0) == "," || s.clause())?;
            if from == self.i { self.need("поле")? }
            let (e, n) = parted(&self.t[from..self.i]);
            fields.push((self.raw(from, from + e), n.map(|n| self.raw(from + n, from + n + 1))));
            if !self.eat(",") { break }
        }
        if self.eat("поместить") { let n = self.name()?; *q.into.borrow_mut() = n }
        if self.eat("из") { loop { self.source(&o)?; if !self.eat(",") { break } } }
        if self.eat("где") { *o.filter.borrow_mut() = self.all_of(|_| false)? }
        if self.eat("сгруппировать") {
            self.need("по")?;
            if self.at(0) == "группирующим" { let from = self.i; self.i += 1; self.skip(|s| s.clause())?; *o.sets.borrow_mut() = self.raw(from, self.i) } else { *o.group.borrow_mut() = self.list()? }
        }
        if self.eat("имеющие") { let v = self.all_of(|_| false)?; o.filter.borrow_mut().extend(v) }
        // `*` is all fields of the sources, when they are known
        let mut n = 0;
        for (e, name) in fields {
            let star = if e == "*" { Some(None) } else { e.strip_suffix('*').and_then(|x| x.trim_end().strip_suffix('.')).filter(|x| !x.contains('(')).map(|x| Some(x.trim().to_lowercase())) };
            if let Some(of) = star {
                let mut v = vec![];
                let mut known = true;
                for s in o.sources.borrow().iter().filter(|s| of.as_ref().is_none_or(|x| s.alias.borrow().to_lowercase() == *x)) { match self.who.and_then(|w| fields_of(w, s)) { Some(f) => v.extend(f.into_iter().filter(|f| f.2.is_none()).map(|f| (format!("{}.{}", s.alias.borrow(), f.0), f.0))), None => known = false } }
                if known && !v.is_empty() { for (e, f) in v { n += 1; o.fields.borrow_mut().push(e); if first { column(q, &f) } } continue }
                n += 1;
                o.fields.borrow_mut().push(e.clone());
                if first { q.cols.borrow_mut().push(Rc::new(RefCell::new("*".into()))) }
                continue
            }
            n += 1;
            if first { match name { Some(name) => q.cols.borrow_mut().push(Rc::new(RefCell::new(name))), None => column(q, &own_name(&e, n, &o)) } }
            o.fields.borrow_mut().push(e);
        }
        Ok(o)
    }
    /// A table, or a chain of joins in parentheses, with all that is joined to it.
    fn source(&mut self, o: &Op) -> R<Rc<Source>> {
        let s = if self.at(0) == "(" && self.at(1) != "выбрать" { self.i += 1; let s = self.source(o)?; self.need(")")?; s } else { let s = self.table()?; o.sources.borrow_mut().push(s.clone()); s };
        loop {
            let w = self.at(0).to_string();
            let kind = if w == "соединение" { "Внутреннее" } else { match JOINS.iter().find(|j| j.0 == w && matches!(self.at(1), "внешнее" | "соединение")) { Some(j) => { self.i += 1; self.eat("внешнее"); j.1 } None => return Ok(s) } };
            self.need("соединение")?;
            let to = self.source(o)?;
            self.need("по")?;
            let from = self.skip(|s| s.clause() || matches!(s.at(0), "," | "по" | "соединение") || JOINS.iter().any(|j| j.0 == s.at(0)) && matches!(s.at(1), "внешнее" | "соединение"))?;
            if from == self.i { self.need("условие")? }
            let on = unwrapped(&self.raw(from, self.i));
            s.joins.borrow_mut().push(Rc::new(Join { to, kind: RefCell::new(kind), on: RefCell::new(on) }));
        }
    }
    fn table(&mut self) -> R<Rc<Source>> {
        let (table, own) = if self.eat("(") { let q = self.query()?; self.need(")")?; (Table::Inner(q), String::new()) } else {
            let from = self.i;
            if self.t.get(from).is_some_and(|b| b.what == What::Param) { self.i += 1 } else { self.name()?; while self.t.get(self.i).is_some_and(|b| b.low == ".") { self.i += 1; self.name()?; } }
            let name = self.raw(from, self.i);
            let mut params = vec![];
            if self.eat("(") { while self.at(0) != ")" { let from = self.skip(|s| s.at(0) == ",")?; params.push(self.raw(from, self.i)); if !self.eat(",") { break } if self.at(0) == ")" { params.push(String::new()) } } self.need(")")? }
            let own = alias_of(&name);
            (if name.contains('.') { Table::Named(name, params) } else { Table::Temp(name) }, own)
        };
        let named = self.eat("как") || self.t.get(self.i).is_some_and(|b| b.what == What::Word) && !self.clause() && !matches!(self.at(0), "соединение" | "по") && !(JOINS.iter().any(|j| j.0 == self.at(0)) && matches!(self.at(1), "внешнее" | "соединение"));
        let alias = if named { self.name()? } else { own };
        Ok(Rc::new(Source { table: RefCell::new(table), alias: RefCell::new(alias), joins: Default::default() }))
    }
}
/// Words from the first to the last as they are written, without comments and with whole lines less indented.
fn text(c: &[char], t: &[Bit]) -> String {
    let (Some(a), Some(b)) = (t.first(), t.last()) else { return String::new() };
    if !t.windows(2).any(|w| c[w[0].to..w[1].from].contains(&'/')) { return c[a.from..b.to].iter().filter(|x| **x != '\r').collect() }
    let mut o: String = c[a.from..a.to].iter().collect();
    for w in t.windows(2) { let gap = &c[w[0].to..w[1].from]; if gap.contains(&'\n') { o.push('\n'); o.extend(gap.iter().rev().take_while(|x| **x != '\n').filter(|x| x.is_whitespace())) } else { o.extend(gap.iter().filter(|x| x.is_whitespace())) } o.extend(&c[w[1].from..w[1].to]) }
    o
}
/// How many words the expression has, and where the name of the field is.
fn parted(t: &[Bit]) -> (usize, Option<usize>) {
    let n = t.len();
    if n < 2 || t[n - 1].what != What::Word { return (n, None) }
    let before = &t[n - 2];
    if before.low == "как" { return (n - 2, Some(n - 1)) }
    let operand = match before.what { What::Param | What::Rest => true, What::Sign => before.low == ")", What::Word => !matches!(before.low.as_str(), "и" | "или" | "не" | "в" | "между" | "подобно" | "есть" | "ссылка" | "когда" | "тогда" | "иначе" | "выбор" | "спецсимвол" | "escape") || n > 2 && t[n - 3].low == "." };
    let word = matches!(t[n - 1].low.as_str(), "конец" | "null" | "иерархии" | "hierarchy");
    if operand && !word { (n - 1, Some(n - 1)) } else { (n, None) }
}
/// `Т.Контрагент.ИНН` and `Контрагент.ИНН` → `КонтрагентИНН`; others have a number.
fn own_name(e: &str, n: usize, o: &Op) -> String {
    let c: Vec<char> = e.chars().collect();
    let t = words(&c).unwrap_or_default();
    // of a tabular section with its fields: the name of the section
    let end = t.windows(2).position(|w| w[0].low == "." && w[1].low == "(").unwrap_or(t.len());
    let p: Vec<String> = t[..end].iter().step_by(2).map(|b| c[b.from..b.to].iter().collect()).collect();
    let good = !t.is_empty() && t[..end].iter().enumerate().all(|(k, b)| if k % 2 == 0 { b.what == What::Word } else { b.low == "." }) && (p.len() > 1 || !matches!(t[0].low.as_str(), "истина" | "ложь" | "неопределено" | "null"));
    if !good { format!("Поле{n}") } else if end < t.len() { p[p.len() - 1].clone() } else { let table = |k: usize| p.len() > k + 1 && o.sources.borrow().iter().any(|s| s.alias.borrow().to_lowercase() == p[k].to_lowercase()); p[if table(0) { 1 } else if table(1) { 2 } else { 0 }..].concat() }
}
fn alias_of(name: &str) -> String { let p: Vec<&str> = name.split('.').collect(); if p.len() > 2 { p[1..].concat() } else { p.last().unwrap_or(&"").trim_start_matches('&').to_string() } }
/// A new column with a name nobody has.
fn column(q: &Query, name: &str) { let mut n = name.to_string(); let mut k = 0; while q.cols.borrow().iter().any(|c| c.borrow().to_lowercase() == n.to_lowercase()) { k += 1; n = format!("{name}{k}") } q.cols.borrow_mut().push(Rc::new(RefCell::new(n))) }
/// `(условие)` → `условие`, when the parentheses hold all of it.
fn unwrapped(x: &str) -> String {
    let c: Vec<char> = x.chars().collect();
    let Ok(t) = words(&c) else { return x.into() };
    if t.len() < 3 || t[0].low != "(" || t[t.len() - 1].low != ")" { return x.into() }
    let mut deep = 0;
    for (k, b) in t.iter().enumerate() { if b.what == What::Sign { match b.low.as_str() { "(" => deep += 1, ")" => deep -= 1, _ => {} } } if deep == 0 && k + 1 < t.len() { return x.into() } }
    text(&c, &t[1..t.len() - 1])
}
/// Whether an expression has a word outside of queries inside it.
fn has(x: &str, top: bool, f: impl Fn(&[Bit], usize) -> bool) -> bool {
    let c: Vec<char> = x.chars().collect();
    let Ok(t) = words(&c) else { return false };
    let (mut deep, mut cases, mut inner) = (0, 0, None);
    for k in 0..t.len() {
        if t[k].what == What::Sign { match t[k].low.as_str() { "(" => { deep += 1; if inner.is_none() && t.get(k + 1).is_some_and(|b| b.low == "выбрать") { inner = Some(deep) } } ")" => { if inner == Some(deep) { inner = None } deep -= 1 } _ => {} } continue }
        if t[k].what != What::Word || k > 0 && t[k - 1].low == "." { continue }
        match t[k].low.as_str() { "выбор" => cases += 1, "конец" => cases -= 1, _ => {} }
        if inner.is_none() && (!top || deep == 0 && cases == 0) && f(&t, k) { return true }
    }
    false
}
fn summed(x: &str) -> bool { has(x, false, |t, k| TOTALS.contains(&t[k].low.as_str()) && t.get(k + 1).is_some_and(|b| b.low == "(")) }
/// Another name of a source in an expression.
fn renamed(x: &str, was: &str, now: &str) -> String {
    let c: Vec<char> = x.chars().collect();
    let Ok(t) = words(&c) else { return x.into() };
    let (mut o, mut at) = (String::new(), 0);
    for k in 0..t.len() { if t[k].what == What::Word && c[t[k].from..t[k].to].iter().collect::<String>().to_lowercase() == was && t.get(k + 1).is_some_and(|b| b.low == ".") && !(k > 0 && t[k - 1].low == ".") { o.extend(&c[at..t[k].from]); o += now; at = t[k].to } }
    o.extend(&c[at..]);
    o
}
fn uses(x: &str, alias: &str) -> bool { renamed(x, &alias.to_lowercase(), "\u{1}").contains('\u{1}') }

// ---- to a text
fn block(x: &str, tabs: usize) -> String { x.replace('\n', &format!("\n{}", "\t".repeat(tabs))) }
/// Lines that began under other lines keep their distance.
fn even(x: &str) -> String {
    if !x.contains('\n') { return x.into() }
    let least = x.lines().skip(1).filter(|l| !l.trim().is_empty()).map(|l| l.chars().take_while(|c| matches!(c, ' ' | '\t')).count()).min().unwrap_or(0);
    x.lines().enumerate().map(|(k, l)| if k == 0 { l.trim_end().to_string() } else { l.chars().skip(least.min(l.chars().take_while(|c| matches!(c, ' ' | '\t')).count())).collect::<String>().trim_end().to_string() }).collect::<Vec<_>>().join("\n")
}
impl Schema {
    fn text(&self) -> R<String> {
        let mut v = vec![];
        for q in self.batch.borrow().iter().filter(|q| !q.empty()) { v.push(match &*q.drop.borrow() { Some(n) => format!("УНИЧТОЖИТЬ {n}"), None => q.text(0)? }) }
        Ok(v.join(&format!("\n;\n\n{}\n", "/".repeat(80))))
    }
}
fn joined(v: &[String], tabs: usize) -> String { v.iter().map(|x| format!("\t{}", block(&even(x), tabs))).collect::<Vec<_>>().join(",\n") }
fn conditions(v: &[&String]) -> String { v.iter().map(|x| { let x = even(x); block(&if v.len() > 1 && has(&x, true, |t, k| t[k].low == "или") { format!("({x})") } else { x }, 2) }).collect::<Vec<_>>().join("\n\tИ ") }
impl Query {
    fn text(&self, deep: usize) -> R<String> {
        if deep > DEEP { return Err("СхемаЗапроса: слишком глубокая вложенность".into()) }
        let cols: Vec<String> = self.cols.borrow().iter().map(|c| c.borrow().clone()).collect();
        let mut o = String::new();
        for (n, p) in self.ops.borrow().iter().enumerate() {
            if n > 0 { o += &format!("\n\nОБЪЕДИНИТЬ{}\n\n", if p.all.get() { " ВСЕ" } else { "" }) }
            o += "ВЫБРАТЬ";
            if n == 0 && self.allowed.get() { o += " РАЗРЕШЕННЫЕ" }
            if p.distinct.get() { o += " РАЗЛИЧНЫЕ" }
            if let Some(t) = p.top.get() { o += &format!(" ПЕРВЫЕ {t}") }
            let f = p.fields.borrow();
            let mut lines = vec![];
            for k in 0..f.len().max(cols.len()) { let e = f.get(k).filter(|e| !e.is_empty()).map_or("NULL".to_string(), |e| block(&even(e), 1)); lines.push(match cols.get(k).filter(|c| n == 0 && *c != "*") { Some(c) => format!("\t{e} КАК {c}"), None => format!("\t{e}") }) }
            if lines.is_empty() { return Err("СхемаЗапроса: в запросе нет выбираемых полей".into()) }
            o += "\n";
            o += &lines.join(",\n");
            if n == 0 && !self.into.borrow().is_empty() { o += &format!("\nПОМЕСТИТЬ {}", self.into.borrow()) }
            let s = p.sources.borrow();
            let below = |x: &Rc<Source>| s.iter().any(|y| y.joins.borrow().iter().any(|j| Rc::ptr_eq(&j.to, x)));
            let roots: Vec<_> = s.iter().filter(|x| !below(x)).collect();
            if !s.is_empty() {
                if roots.is_empty() { return Err("СхемаЗапроса: источники соединены по кругу".into()) }
                let mut v = vec![];
                for x in roots { v.push(format!("\t{}", x.text(1, deep, &mut vec![])?)) }
                o += "\nИЗ\n";
                o += &v.join(",\n");
            }
            let (sums, plain): (Vec<_>, Vec<_>) = { let f = p.filter.borrow(); let (a, b): (Vec<String>, Vec<String>) = f.iter().filter(|x| !x.trim().is_empty()).cloned().partition(|x| summed(x)); (a, b) };
            // a condition of `ИМЕЮЩИЕ` that sums nothing is about a field of the group: it may stand here as well
            if !plain.is_empty() { o += &format!("\nГДЕ\n\t{}", conditions(&plain.iter().collect::<Vec<_>>())) }
            if !p.sets.borrow().is_empty() { o += &format!("\n\nСГРУППИРОВАТЬ ПО\n\t{}", p.sets.borrow()) } else if !p.group.borrow().is_empty() { o += &format!("\n\nСГРУППИРОВАТЬ ПО\n{}", joined(&p.group.borrow(), 1)) }
            if !sums.is_empty() { o += &format!("\n\nИМЕЮЩИЕ\n\t{}", conditions(&sums.iter().collect::<Vec<_>>())) }
        }
        if let Some(u) = &*self.update.borrow() { o += "\n\nДЛЯ ИЗМЕНЕНИЯ"; if !u.is_empty() { o += &format!("\n{}", joined(u, 1)) } }
        if !self.index_text.borrow().is_empty() { o += &format!("\n\nИНДЕКСИРОВАТЬ ПО\n\t{}", self.index_text.borrow()) } else if !self.index.borrow().is_empty() { o += &format!("\n\nИНДЕКСИРОВАТЬ ПО\n{}", joined(&self.index.borrow(), 1)) }
        if !self.order.borrow().is_empty() { o += &format!("\n\nУПОРЯДОЧИТЬ ПО\n{}", joined(&self.order.borrow().iter().map(|s| format!("{}{}", s.on.borrow(), WAYS.iter().find(|w| w.0 == *s.way.borrow()).map_or("", |w| w.1))).collect::<Vec<_>>(), 1)) }
        if self.auto.get() { o += "\n\nАВТОУПОРЯДОЧИВАНИЕ" }
        if self.overall.get() || !self.by.borrow().is_empty() { let by: Vec<String> = self.overall.get().then(|| "ОБЩИЕ".to_string()).into_iter().chain(self.by.borrow().iter().cloned()).collect(); o += "\nИТОГИ"; if !self.sums.borrow().is_empty() { o += &format!("\n{}", joined(&self.sums.borrow(), 1)) } o += &format!("\nПО\n{}", joined(&by, 1)) }
        Ok(o)
    }
}
impl Source {
    fn text(self: &Rc<Self>, tabs: usize, deep: usize, seen: &mut Vec<*const Source>) -> R<String> {
        if seen.contains(&Rc::as_ptr(self)) { return Err("СхемаЗапроса: источники соединены по кругу".into()) }
        seen.push(Rc::as_ptr(self));
        let mut o = match &*self.table.borrow() {
            Table::Named(n, p) if p.iter().all(|x| x.trim().is_empty()) => n.clone(), Table::Named(n, p) => format!("{n}({})", p.iter().map(|x| block(&even(x), tabs)).collect::<Vec<_>>().join(", ")),
            Table::Temp(n) => n.clone(), Table::Inner(q) => format!("({})", block(&q.text(deep + 1)?, tabs)),
        };
        if !self.alias.borrow().is_empty() { o += &format!(" КАК {}", self.alias.borrow()) }
        let t = "\t".repeat(tabs + 1);
        for j in self.joins.borrow().iter() { o += &format!("\n{t}{} {}\n{t}ПО ({})", JOINS.iter().find(|k| k.1 == *j.kind.borrow()).map_or("", |k| k.2), j.to.text(tabs + 1, deep, seen)?, block(&even(&j.on.borrow()), tabs + 1)) }
        Ok(o)
    }
}

// ---- tables and their fields
/// The name, the type and the table a tabular section stands for.
type Field = (String, Ty, Option<String>);
/// What a query of all its fields gives, and its tabular sections.
fn table_fields(i: &Interp, name: &str) -> Option<Vec<Field>> {
    if !name.contains('.') || name.contains('&') { return None }
    let r = crate::query::run(i, &format!("ВЫБРАТЬ ПЕРВЫЕ 1 * ИЗ {name} КАК Т ГДЕ ЛОЖЬ"), &Default::default(), &Default::default(), false, None).ok()?;
    let mut v: Vec<Field> = r.last()?.cols.iter().map(|c| (c.0.clone(), c.1.clone(), None)).collect();
    let p: Vec<&str> = name.split('.').collect();
    if let [k, n] = p[..] { if let Some(m) = crate::meta::Kind::by_word(&k.to_lowercase()).and_then(|k| i.cfg.find(k, &n.to_lowercase())) { for t in &i.cfg.objects[m].tabs { if !v.iter().any(|f| f.0 == t.name) { v.push((t.name.clone(), Ty::default(), Some(format!("{name}.{}", t.name)))) } } } }
    Some(v)
}
fn fields_of(i: &Interp, s: &Source) -> Option<Vec<Field>> {
    match &*s.table.borrow() {
        Table::Named(n, _) => table_fields(i, n),
        Table::Inner(q) => q.names(),
        Table::Temp(_) => None,
    }
}
impl Query { fn names(&self) -> Option<Vec<Field>> { let v: Vec<Field> = self.cols.borrow().iter().map(|c| (c.borrow().clone(), Ty { any: true, ..Default::default() }, None)).collect(); (!v.iter().any(|f| f.0 == "*")).then_some(v) } }
/// `ДоступноеПолеСхемыЗапроса`
struct Known { f: Field }
struct Fields_(Vec<Field>);
fn under(i: &Interp, f: &Field) -> Vec<Field> {
    if let Some(t) = &f.2 { return table_fields(i, t).unwrap_or_default() }
    let mut v: Vec<Field> = vec![];
    for m in &f.1.refs { let o = i.meta(*m); for x in table_fields(i, &format!("{}.{}", o.kind.ru(), o.name)).unwrap_or_default() { if !v.iter().any(|y| y.0 == x.0) { v.push(x) } } }
    v
}
impl Extra for Known {
    fn kind(&self) -> &'static str { if self.f.2.is_some() { "ДоступнаяВложеннаяТаблицаСхемыЗапроса" } else { "ДоступноеПолеСхемыЗапроса" } }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(self.f.0.clone())) }
    fn get(&self, i: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "имя" | "name" | "псевдоним" | "alias" => Some(Value::str(&self.f.0)), "типзначения" | "valuetype" => Some(Value::obj(Obj::Types(self.f.1.clone()))), "поля" | "fields" => Some(value(Fields_(under(i, &self.f)))), _ => None }) }
}
impl Extra for Fields_ {
    fn kind(&self) -> &'static str { "ДоступныеПоляСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.0.get(n).map(|f| value(Known { f: f.clone() }))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if matches!(low, "найти" | "find") {
            let n = i.text(need(a, 0)?)?;
            let mut at: Vec<Field> = self.0.clone();
            let mut found = None;
            for p in n.split('.') { let p = p.trim().to_lowercase(); found = at.iter().find(|f| f.0.to_lowercase() == p || crate::meta::std_ru(&p).is_some_and(|r| r == f.0.to_lowercase())).cloned(); match &found { Some(f) => at = under(i, f), None => break } }
            return Ok(Some(found.map_or(Value::Undefined, |f| value(Known { f }))))
        }
        of_list(i, self, self.0.len(), low, a)
    }
}
/// `ДоступныеТаблицы`: groups with their tables; `Найти` knows virtual ones, too.
struct Tables(Weak<Schema>);
struct Group(&'static str, Vec<String>);
struct Offered(String);
fn groups(i: &Interp) -> Vec<(&'static str, Vec<String>)> {
    crate::meta::Kind::ALL.iter().filter(|k| k.stored() || k.register() || **k == crate::meta::Kind::Enum || **k == crate::meta::Kind::Constant || **k == crate::meta::Kind::Journal).map(|k| (k.ru(), i.cfg.objects.iter().filter(|o| o.kind == *k).map(|o| format!("{}.{}", k.ru(), o.name)).collect::<Vec<_>>())).filter(|g| !g.1.is_empty()).collect()
}
impl Extra for Tables {
    fn kind(&self) -> &'static str { "ДоступныеТаблицыСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, i: &Interp, n: usize) -> Res<Option<Value>> { Ok(groups(i).into_iter().nth(n).map(|g| value(Group(g.0, g.1)))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if matches!(low, "найти" | "find") {
            let n = i.text(need(a, 0)?)?;
            let temp = self.0.upgrade().is_some_and(|s| s.batch.borrow().iter().any(|q| q.into.borrow().to_lowercase() == n.to_lowercase()));
            return Ok(Some(if temp || table_fields(i, &n).is_some() { value(Offered(n)) } else { Value::Undefined }))
        }
        of_list(i, self, groups(i).len(), low, a)
    }
}
impl Extra for Group {
    fn kind(&self) -> &'static str { "ГруппаДоступныхТаблицСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "представление" | "presentation" | "имя" | "name" => Some(Value::str(self.0)), "состав" | "content" => Some(value(List("ДоступныеТаблицыСхемыЗапроса", self.1.iter().map(|t| value(Offered(t.clone()))).collect()))), _ => None }) }
}
impl Extra for Offered {
    fn kind(&self) -> &'static str { "ДоступнаяТаблицаСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(self.0.clone())) }
    fn get(&self, i: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "имя" | "name" => Some(Value::str(&self.0)), "поля" | "fields" => Some(value(Fields_(table_fields(i, &self.0).unwrap_or_default()))), _ => None }) }
}

// ---- objects of the language
/// `ВыражениеСхемыЗапроса`
struct Expr(String);
struct SchemaObj(Rc<Schema>);
struct QueryObj(Rc<Query>);
struct OpObj(Rc<Query>, Rc<Op>);
struct ColObj(Rc<Query>, Rc<RefCell<String>>);
struct SourceObj(Rc<Query>, Rc<Op>, Rc<Source>);
struct TableObj(Rc<Query>, Rc<Op>, Rc<Source>);
struct JoinObj(Rc<Query>, Rc<Op>, Rc<Join>);
struct SortObj(Rc<Query>, Rc<Sort>);
#[derive(Clone, Copy, PartialEq)]
enum Part { Ops, Cols, Order, Sums, By, Index, Update, Fields, Sources, Filter, Group, Joins, Params }
struct Items { part: Part, q: Rc<Query>, op: Option<Rc<Op>>, s: Option<Rc<Source>> }
struct Batch(Rc<Schema>);
fn words_of(i: &Interp, v: &Value) -> Res<String> { if let Some(c) = of::<ColObj>(v) { return Ok(c.1.borrow().clone()) } i.text(v) }
fn checked(x: String) -> Res<String> { let c: Vec<char> = x.chars().collect(); let mut deep = 0i32; for b in words(&c)? { if b.what == What::Sign { match b.low.as_str() { "(" => deep += 1, ")" => deep -= 1, _ => {} } } if deep < 0 { break } } if deep != 0 || x.trim().is_empty() { return Err(format!("СхемаЗапроса: неверное выражение «{x}»").into()) } Ok(x) }
fn far() -> Exc { "Индекс находится за границами массива".into() }
/// All expressions of a query that may name one of its sources.
fn each(op: &Op, f: &mut dyn FnMut(&str) -> String) {
    for l in [&op.fields, &op.filter, &op.group] { for x in l.borrow_mut().iter_mut() { *x = f(x) } }
    let s = f(&op.sets.borrow());
    *op.sets.borrow_mut() = s;
    for s in op.sources.borrow().iter() { for j in s.joins.borrow().iter() { let x = f(&j.on.borrow()); *j.on.borrow_mut() = x } }
}
fn rename(q: &Query, op: &Op, s: &Source, now: &str) {
    let was = s.alias.replace(now.to_string()).to_lowercase();
    if was == now.to_lowercase() || was.is_empty() { return }
    each(op, &mut |x| renamed(x, &was, now));
    if q.ops.borrow().len() == 1 { for x in q.order.borrow().iter() { let n = renamed(&x.on.borrow(), &was, now); *x.on.borrow_mut() = n } }
}
/// Without a source go all expressions that name it.
fn forget(q: &Query, op: &Op, k: usize) {
    let s = op.sources.borrow_mut().remove(k);
    for x in op.sources.borrow().iter() { x.joins.borrow_mut().retain(|j| !Rc::ptr_eq(&j.to, &s)) }
    let a = s.alias.borrow().clone();
    if a.is_empty() { return }
    op.filter.borrow_mut().retain(|x| !uses(x, &a));
    op.group.borrow_mut().retain(|x| !uses(x, &a));
    for x in op.sources.borrow().iter() { x.joins.borrow_mut().retain(|j| !uses(&j.on.borrow(), &a)) }
    let gone: Vec<usize> = op.fields.borrow().iter().enumerate().filter(|x| uses(x.1, &a)).map(|x| x.0).collect();
    for k in gone.into_iter().rev() { drop_field(q, op, k) }
}
fn drop_field(q: &Query, op: &Op, k: usize) {
    if q.ops.borrow().len() > 1 { if let Some(f) = op.fields.borrow_mut().get_mut(k) { *f = String::new() } return }
    if k < op.fields.borrow().len() { op.fields.borrow_mut().remove(k); }
    if k < q.cols.borrow().len() { let c = q.cols.borrow_mut().remove(k).borrow().to_lowercase(); q.order.borrow_mut().retain(|o| o.on.borrow().to_lowercase() != c) }
}
impl Items {
    fn new(part: Part, q: &Rc<Query>, op: Option<&Rc<Op>>, s: Option<&Rc<Source>>) -> Value { value(Items { part, q: q.clone(), op: op.cloned(), s: s.cloned() }) }
    fn op(&self) -> &Op { self.op.as_ref().expect("a part of an operator") }
    /// Parts that are only texts.
    fn texts<T>(&self, f: impl FnOnce(&mut Vec<String>) -> T) -> Option<T> {
        let q = &self.q;
        Some(match self.part {
            Part::Sums => f(&mut q.sums.borrow_mut()), Part::By => f(&mut q.by.borrow_mut()), Part::Index => f(&mut q.index.borrow_mut()), Part::Update => f(q.update.borrow_mut().get_or_insert_with(Vec::new)),
            Part::Fields => f(&mut self.op().fields.borrow_mut()), Part::Filter => f(&mut self.op().filter.borrow_mut()), Part::Group => f(&mut self.op().group.borrow_mut()),
            Part::Params => match &mut *self.s.as_ref()?.table.borrow_mut() { Table::Named(_, p) => f(p), _ => return None },
            _ => return None,
        })
    }
    fn size(&self) -> usize { match self.part { Part::Ops => self.q.ops.borrow().len(), Part::Cols => self.q.cols.borrow().len(), Part::Order => self.q.order.borrow().len(), Part::Sources => self.op().sources.borrow().len(), Part::Joins => self.s.as_ref().map_or(0, |s| s.joins.borrow().len()), Part::Update => self.q.update.borrow().as_ref().map_or(0, Vec::len), _ => self.texts(|v| v.len()).unwrap_or(0) } }
    fn source(&self, i: &Interp, v: &Value, alias: Option<String>) -> Res<Rc<Source>> {
        let table = if let Some(t) = of::<TableObj>(v) { match &*t.2.table.borrow() { Table::Named(n, p) => Table::Named(n.clone(), p.clone()), Table::Temp(n) => Table::Temp(n.clone()), Table::Inner(q) => Table::Inner(q.clone()) } }
            else if matches!(v, Value::Type(t) if t.contains("вложенныйзапрос")) { Table::Inner(Query::fresh(self.q.home.clone())) }
            else { let n = i.text(v)?; let n = n.trim(); if n.is_empty() { return Err("СхемаЗапроса: не указана таблица".into()) } if !n.contains('.') { Table::Temp(n.into()) } else if table_fields(i, n).is_some() { Table::Named(n.into(), vec![]) } else { return Err(format!("СхемаЗапроса: таблица «{n}» не найдена").into()) } };
        let own = match &table { Table::Named(n, _) | Table::Temp(n) => alias_of(n), Table::Inner(_) => "ВложенныйЗапрос".into() };
        let base = alias.filter(|a| !a.is_empty()).unwrap_or(own);
        let (mut n, mut k) = (base.clone(), 0);
        while self.op().sources.borrow().iter().any(|s| s.alias.borrow().to_lowercase() == n.to_lowercase()) { k += 1; n = format!("{base}{k}") }
        Ok(Rc::new(Source { table: RefCell::new(table), alias: RefCell::new(n), joins: Default::default() }))
    }
    fn show(&self, s: &Rc<Source>) -> Value { value(SourceObj(self.q.clone(), self.op.clone().expect("a part of an operator"), s.clone())) }
    fn find(&self, i: &Interp, v: &Value) -> Res<Option<usize>> {
        if let Some(s) = of::<SourceObj>(v) { return Ok(self.op().sources.borrow().iter().position(|x| Rc::ptr_eq(x, &s.2))) }
        if let Some(c) = of::<ColObj>(v) { if self.part == Part::Cols { return Ok(self.q.cols.borrow().iter().position(|x| Rc::ptr_eq(x, &c.1))) } }
        let n = i.text(v)?.trim().to_lowercase();
        Ok(match self.part {
            Part::Cols => self.q.cols.borrow().iter().position(|c| c.borrow().to_lowercase() == n), Part::Sources => self.op().sources.borrow().iter().position(|s| s.alias.borrow().to_lowercase() == n || matches!(&*s.table.borrow(), Table::Named(t, _) | Table::Temp(t) if t.to_lowercase() == n)),
            Part::Order => self.q.order.borrow().iter().position(|s| s.on.borrow().to_lowercase() == n), _ => self.texts(|v| v.iter().position(|x| x.trim().to_lowercase() == n)).flatten(),
        })
    }
}
impl Extra for Items {
    fn kind(&self) -> &'static str {
        match self.part { Part::Ops => "ОператорыСхемыЗапроса", Part::Cols => "КолонкиСхемыЗапроса", Part::Order => "ПорядокСхемыЗапроса", Part::Sums => "ВыраженияИтоговСхемыЗапроса", Part::By => "КонтрольныеТочкиИтоговСхемыЗапроса", Part::Index => "ИндексСхемыЗапроса", Part::Update => "ТаблицыДляИзмененияСхемыЗапроса", Part::Fields => "ВыбираемыеПоляСхемыЗапроса", Part::Sources => "ИсточникиСхемыЗапроса", Part::Filter => "ВыраженияСхемыЗапроса", Part::Group => "ГруппировкаСхемыЗапроса", Part::Joins => "СоединенияСхемыЗапроса", Part::Params => "ПараметрыТаблицыСхемыЗапроса" }
    }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> {
        let q = &self.q;
        Ok(match self.part {
            Part::Ops => q.ops.borrow().get(n).map(|o| value(OpObj(q.clone(), o.clone()))), Part::Cols => q.cols.borrow().get(n).map(|c| value(ColObj(q.clone(), c.clone()))), Part::Order => q.order.borrow().get(n).map(|s| value(SortObj(q.clone(), s.clone()))),
            Part::Sources => self.op().sources.borrow().get(n).map(|s| self.show(s)), Part::Joins => self.s.as_ref().and_then(|s| s.joins.borrow().get(n).cloned()).map(|j| value(JoinObj(q.clone(), self.op.clone().expect("a part of an operator"), j))),
            Part::Update if q.update.borrow().is_none() => None,
            _ => self.texts(|v| v.get(n).map(|x| value(Expr(x.clone())))).flatten(),
        })
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let q = &self.q;
        let size = self.size();
        let at = |k: usize| -> Res<usize> { let v = need(a, k)?; let n = if let Value::Num(_) = v { idx(v)? } else { self.find(i, v)?.ok_or("СхемаЗапроса: такого элемента нет")? }; if n < size { Ok(n) } else { Err(far()) } };
        Ok(Some(match low {
            "найти" | "find" => { let n = self.find(i, need(a, 0)?)?; match n { Some(n) => return self.nth(i, n), None => Value::Undefined } }
            "найтипопсевдониму" | "findbyalias" | "найтипоимени" | "findbyname" => { let n = self.find(i, need(a, 0)?)?; match n { Some(n) => return self.nth(i, n), None => Value::Undefined } }
            "индекс" | "indexof" => Value::int(self.find(i, need(a, 0)?)?.map_or(-1, |n| n as i64)),
            "добавить" | "add" | "вставить" | "insert" => match self.part {
                Part::Ops => { let o = Op::new(); if size > 0 { let n = q.cols.borrow().len(); *o.fields.borrow_mut() = vec![String::new(); n] } q.ops.borrow_mut().push(o.clone()); value(OpObj(q.clone(), o)) }
                Part::Cols => return Err("Колонки запроса добавляют вместе с выбираемыми полями".into()),
                Part::Order => { let s = Rc::new(Sort { on: RefCell::new(checked(words_of(i, need(a, 0)?)?)?), way: RefCell::new(WAYS[0].0) }); if let Some(v) = given(a, 1) { *s.way.borrow_mut() = way(v)? } q.order.borrow_mut().push(s.clone()); value(SortObj(q.clone(), s)) }
                Part::Sources => { let alias = given(a, 1).map(|v| i.text(v)).transpose()?; let s = self.source(i, need(a, 0)?, alias)?; self.op().sources.borrow_mut().push(s.clone()); self.show(&s) }
                Part::Joins => {
                    let from = self.s.as_ref().expect("joins of a source");
                    let to = match of::<SourceObj>(need(a, 0)?) { Some(s) => s.2.clone(), None => { let n = i.text(need(a, 0)?)?.to_lowercase(); self.op().sources.borrow().iter().find(|s| s.alias.borrow().to_lowercase() == n).cloned().ok_or("СхемаЗапроса: источник для соединения не найден")? } };
                    if Rc::ptr_eq(&to, from) { return Err("СхемаЗапроса: источник нельзя соединить с самим собой".into()) }
                    let on = given(a, 1).map(|v| words_of(i, v).and_then(checked)).transpose()?;
                    let kind = given(a, 2).map(join).transpose()?;
                    // one more condition of the same join
                    let was = from.joins.borrow().iter().find(|j| Rc::ptr_eq(&j.to, &to)).cloned();
                    let j = match was {
                        Some(j) => { if let Some(on) = on { let x = j.on.borrow().clone(); *j.on.borrow_mut() = format!("{} И {}", if has(&x, true, |t, k| t[k].low == "или") { format!("({x})") } else { x }, if has(&on, true, |t, k| t[k].low == "или") { format!("({on})") } else { on }) } if let Some(k) = kind { *j.kind.borrow_mut() = k } j }
                        None => { if self.op().sources.borrow().iter().any(|s| s.joins.borrow().iter().any(|j| Rc::ptr_eq(&j.to, &to))) { return Err("СхемаЗапроса: источник уже соединен с другим".into()) } let j = Rc::new(Join { to, kind: RefCell::new(kind.unwrap_or("ЛевоеВнешнее")), on: RefCell::new(on.unwrap_or_else(|| "ИСТИНА".into())) }); from.joins.borrow_mut().push(j.clone()); j }
                    };
                    value(JoinObj(q.clone(), self.op.clone().expect("a part of an operator"), j))
                }
                Part::Fields => {
                    let x = checked(words_of(i, need(a, 0)?)?)?;
                    let n = given(a, 1).map(idx).transpose()?.unwrap_or(size).min(size);
                    self.op().fields.borrow_mut().insert(n, x.clone());
                    let only = q.ops.borrow().len() == 1;
                    if only || self.op().fields.borrow().len() > q.cols.borrow().len() { column(q, &own_name(&x, n + 1, &self.op())); if only { let c = q.cols.borrow_mut().pop().expect("just put"); q.cols.borrow_mut().insert(n, c) } }
                    value(Expr(x))
                }
                _ => { let x = checked(words_of(i, need(a, 0)?)?)?; let n = given(a, 1).filter(|v| matches!(v, Value::Num(_))).map(idx).transpose()?.unwrap_or(size).min(size); self.texts(|v| v.insert(n, x.clone())); value(Expr(x)) }
            },
            "установить" | "set" => { let (n, v) = (idx(need(a, 0)?)?, need(a, 1)?); if self.part == Part::Params { let x = words_of(i, v)?; self.texts(|p| { if p.len() <= n { p.resize(n + 1, String::new()) } p[n] = x }); return Ok(Some(Value::Undefined)) } let x = checked(words_of(i, v)?)?; if n >= size { return Err(far()) } if self.texts(|p| p[n] = x.clone()).is_none() { match self.part { Part::Order => *q.order.borrow()[n].on.borrow_mut() = x, _ => return Ok(None) } } Value::Undefined }
            "заменить" | "replace" if self.part == Part::Sources => {
                let n = at(0)?;
                let old = self.op().sources.borrow()[n].clone();
                let new = self.source(i, need(a, 1)?, given(a, 2).map(|v| i.text(v)).transpose()?)?;
                *old.table.borrow_mut() = new.table.replace(Table::Temp(String::new()));
                if let Some(x) = given(a, 2) { rename(q, self.op(), &old, &i.text(x)?) }
                self.show(&old)
            }
            "удалить" | "delete" => {
                let n = at(0)?;
                match self.part {
                    Part::Ops => { if size == 1 { return Err("СхемаЗапроса: в запросе должен остаться хотя бы один оператор".into()) } q.ops.borrow_mut().remove(n); }
                    Part::Cols | Part::Fields if self.part == Part::Cols || q.ops.borrow().len() == 1 => { for o in q.ops.borrow().iter() { if n < o.fields.borrow().len() { o.fields.borrow_mut().remove(n); } } let c = q.cols.borrow_mut().remove(n).borrow().to_lowercase(); q.order.borrow_mut().retain(|o| o.on.borrow().to_lowercase() != c) }
                    Part::Fields => drop_field(q, self.op(), n),
                    Part::Order => { q.order.borrow_mut().remove(n); }
                    Part::Sources => forget(q, self.op(), n), Part::Joins => { if let Some(s) = &self.s { s.joins.borrow_mut().remove(n); } }
                    _ => { self.texts(|v| v.remove(n)); }
                }
                Value::Undefined
            }
            "очистить" | "clear" => { match self.part { Part::Order => q.order.borrow_mut().clear(), Part::Joins => if let Some(s) = &self.s { s.joins.borrow_mut().clear() }, Part::Sources => for k in (0..size).rev() { forget(q, self.op(), k) }, Part::Fields => for k in (0..size).rev() { drop_field(q, self.op(), k) }, _ => if self.texts(Vec::clear).is_none() { return Ok(None) } } Value::Undefined }
            "сдвинуть" | "move" => {
                let (n, by) = (at(0)?, crate::interp::secs(need(a, 1)?)?);
                let to = n as i64 + by;
                if to < 0 || to >= size as i64 { return Err(far()) }
                fn go<T>(v: &mut Vec<T>, n: usize, to: usize) { let x = v.remove(n); v.insert(to, x) }
                let to = to as usize;
                match self.part { Part::Ops => go(&mut q.ops.borrow_mut(), n, to), Part::Order => go(&mut q.order.borrow_mut(), n, to), Part::Sources => go(&mut self.op().sources.borrow_mut(), n, to), Part::Cols => { go(&mut q.cols.borrow_mut(), n, to); for o in q.ops.borrow().iter() { let l = o.fields.borrow().len(); if n < l && to < l { go(&mut o.fields.borrow_mut(), n, to) } } } Part::Joins => if let Some(s) = &self.s { go(&mut s.joins.borrow_mut(), n, to) }, _ => { self.texts(|v| go(v, n, to)); } }
                Value::Undefined
            }
            _ => return of_list(i, self, size, low, a),
        }))
    }
}
fn way(v: &Value) -> Res<&'static str> { match v { Value::Sys(t, x) if &**t == "НаправлениеПорядкаСхемыЗапроса" => WAYS.iter().find(|w| w.0 == &**x).map(|w| w.0), _ => None }.ok_or_else(|| "СхемаЗапроса: нужно НаправлениеПорядкаСхемыЗапроса".into()) }
fn join(v: &Value) -> Res<&'static str> { match v { Value::Sys(t, x) if &**t == "ТипСоединенияСхемыЗапроса" => JOINS.iter().find(|j| j.1 == &**x).map(|j| j.1), _ => None }.ok_or_else(|| "СхемаЗапроса: нужен ТипСоединенияСхемыЗапроса".into()) }
fn sys(t: &str, v: &str) -> Value { Value::Sys(t.into(), v.into()) }
impl Extra for Batch {
    fn kind(&self) -> &'static str { "ПакетЗапросовСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.0.batch.borrow().get(n).map(|q| value(QueryObj(q.clone())))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let size = self.0.batch.borrow().len();
        Ok(Some(match low {
            "добавить" | "add" => {
                let drop = matches!(given(a, 0), Some(Value::Type(t)) if t.contains("уничтожения"));
                let q = if drop { let q = Query::new(Rc::downgrade(&self.0)); *q.drop.borrow_mut() = Some(String::new()); Rc::new(q) } else { Query::fresh(Rc::downgrade(&self.0)) };
                let n = given(a, 1).map(idx).transpose()?.unwrap_or(size).min(size);
                self.0.batch.borrow_mut().insert(n, q.clone());
                value(QueryObj(q))
            }
            "удалить" | "delete" => { let v = need(a, 0)?; let n = match of::<QueryObj>(v) { Some(q) => self.0.batch.borrow().iter().position(|x| Rc::ptr_eq(x, &q.0)), None => Some(idx(v)?) }.filter(|n| *n < size).ok_or_else(far)?; self.0.batch.borrow_mut().remove(n); Value::Undefined }
            "индекс" | "indexof" => Value::int(of::<QueryObj>(need(a, 0)?).and_then(|q| self.0.batch.borrow().iter().position(|x| Rc::ptr_eq(x, &q.0))).map_or(-1, |n| n as i64)),
            _ => return of_list(i, self, size, low, a),
        }))
    }
}
impl Extra for Expr {
    fn kind(&self) -> &'static str { "ВыражениеСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(self.0.clone())) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { let _ = (i, a); Ok(matches!(low, "содержитагрегатнуюфункцию" | "containsaggregatefunction").then(|| Value::Bool(summed(&self.0)))) }
}
impl Extra for SchemaObj {
    fn kind(&self) -> &'static str { "СхемаЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(Some(match low { "пакетзапросов" | "querybatch" => value(Batch(self.0.clone())), "доступныетаблицы" | "availabletables" => value(Tables(Rc::downgrade(&self.0))), "режимкомпоновкиданных" | "datacompositionmode" => Value::Bool(false), _ => return Ok(None) })) }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { if !matches!(low, "режимкомпоновкиданных" | "datacompositionmode") { return Ok(false) } if truth(v)? { return Err("СхемаЗапроса: режим компоновки данных не поддерживается".into()) } Ok(true) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "получитьтекстзапроса" | "getquerytext" => Value::str(&self.0.text()?),
            "установитьтекстзапроса" | "setquerytext" => {
                let t = i.text(need(a, 0)?)?;
                // the language itself says what is wrong with a text
                crate::query::batch_ok(&t)?;
                let c: Vec<char> = t.chars().collect();
                let v = Cut { c: &c, t: words(&c)?, i: 0, home: Rc::downgrade(&self.0), who: Some(i), deep: 0 }.batch()?;
                *self.0.batch.borrow_mut() = v;
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
}
impl Extra for QueryObj {
    fn kind(&self) -> &'static str { if self.0.drop.borrow().is_some() { "ЗапросУничтоженияТаблицыСхемыЗапроса" } else { "ЗапросВыбораСхемыЗапроса" } }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let q = &self.0;
        if let Some(n) = &*q.drop.borrow() { return Ok(matches!(low, "имятаблицы" | "tablename").then(|| Value::str(n))) }
        Ok(Some(match low {
            "операторы" | "operators" => Items::new(Part::Ops, q, None, None), "колонки" | "columns" => Items::new(Part::Cols, q, None, None), "порядок" | "order" => Items::new(Part::Order, q, None, None),
            "выраженияитогов" | "totalsexpressions" => Items::new(Part::Sums, q, None, None), "контрольныеточкиитогов" | "totalscontrolpoints" => Items::new(Part::By, q, None, None), "индекс" | "index" => Items::new(Part::Index, q, None, None), "таблицыдляизменения" | "tablesforupdate" => Items::new(Part::Update, q, None, None),
            "выбиратьразрешенные" | "selectallowed" => Value::Bool(q.allowed.get()), "автопорядок" | "autoorder" => Value::Bool(q.auto.get()), "общиеитоги" | "overalltotals" | "grandtotals" => Value::Bool(q.overall.get()), "выбиратьдляизменения" | "selectforupdate" => Value::Bool(q.update.borrow().is_some()),
            "таблицадляпомещения" | "placementtable" => Value::str(&q.into.borrow()), "доступныетаблицы" | "availabletables" => value(Tables(q.home.clone())),
            _ => return Ok(None),
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let q = &self.0;
        if q.drop.borrow().is_some() { if !matches!(low, "имятаблицы" | "tablename") { return Ok(false) } *q.drop.borrow_mut() = Some(i.text(v)?); return Ok(true) }
        match low {
            "выбиратьразрешенные" | "selectallowed" => q.allowed.set(truth(v)?), "автопорядок" | "autoorder" => q.auto.set(truth(v)?), "общиеитоги" | "overalltotals" | "grandtotals" => q.overall.set(truth(v)?),
            "выбиратьдляизменения" | "selectforupdate" => { let y = truth(v)?; let mut u = q.update.borrow_mut(); if !y { *u = None } else if u.is_none() { *u = Some(vec![]) } }
            "таблицадляпомещения" | "placementtable" => *q.into.borrow_mut() = if matches!(v, Value::Undefined) { String::new() } else { i.text(v)? },
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, _: &mut [Value]) -> Res<Option<Value>> { let _ = i; Ok(if matches!(low, "получитьтекстзапроса" | "getquerytext") { Some(Value::str(&self.0.text(0)?)) } else { None }) }
}
impl Extra for OpObj {
    fn kind(&self) -> &'static str { "ОператорВыбратьСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let part = |p: Part| Items::new(p, &self.0, Some(&self.1), None);
        Ok(Some(match low {
            "выбираемыеполя" | "selectedfields" => part(Part::Fields), "источники" | "sources" => part(Part::Sources), "отбор" | "filter" => part(Part::Filter), "группировка" | "group" => part(Part::Group),
            "выбиратьразличные" | "selectdistinct" => Value::Bool(self.1.distinct.get()), "количествополучаемыхзаписей" | "retrievedrecordscount" => self.1.top.get().map_or(Value::Undefined, |n| Value::int(n as i64)),
            "типобъединения" | "uniontype" => sys("ТипОбъединенияСхемыЗапроса", if self.1.all.get() { "ОбъединитьВсе" } else { "Объединить" }),
            _ => return Ok(None),
        }))
    }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        match low {
            "выбиратьразличные" | "selectdistinct" => self.1.distinct.set(truth(v)?), "количествополучаемыхзаписей" | "retrievedrecordscount" => self.1.top.set(if matches!(v, Value::Undefined) { None } else { Some(idx(v)? as u64).filter(|n| *n > 0) }),
            "типобъединения" | "uniontype" => match v { Value::Sys(t, x) if &**t == "ТипОбъединенияСхемыЗапроса" => self.1.all.set(&**x == "ОбъединитьВсе"), _ => return Err("СхемаЗапроса: нужен ТипОбъединенияСхемыЗапроса".into()) },
            _ => return Ok(false),
        }
        Ok(true)
    }
}
impl Extra for ColObj {
    fn kind(&self) -> &'static str { "КолонкаСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(self.1.borrow().clone())) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let at = self.0.cols.borrow().iter().position(|c| Rc::ptr_eq(c, &self.1));
        Ok(match low {
            "псевдоним" | "alias" => Some(Value::str(&self.1.borrow())),
            "поля" | "fields" => Some(value(List("ПоляКолонкиСхемыЗапроса", self.0.ops.borrow().iter().map(|o| at.and_then(|k| o.fields.borrow().get(k).filter(|x| !x.is_empty()).cloned()).map_or(Value::Undefined, |x| value(Expr(x)))).collect()))),
            _ => None,
        })
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        if !matches!(low, "псевдоним" | "alias") { return Ok(false) }
        let n = i.text(v)?;
        if !n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') || !n.chars().all(|c| c.is_alphanumeric() || c == '_') { return Err(format!("СхемаЗапроса: неверный псевдоним «{n}»").into()) }
        if self.0.cols.borrow().iter().any(|c| !Rc::ptr_eq(c, &self.1) && c.borrow().to_lowercase() == n.to_lowercase()) { return Err(format!("СхемаЗапроса: псевдоним «{n}» уже есть").into()) }
        let was = self.1.replace(n.clone()).to_lowercase();
        // what is said by the name of the column goes with it
        for s in self.0.order.borrow().iter() { if s.on.borrow().to_lowercase() == was { *s.on.borrow_mut() = n.clone() } }
        for l in [&self.0.index, &self.0.by] { for x in l.borrow_mut().iter_mut() { if x.to_lowercase() == was { *x = n.clone() } } }
        Ok(true)
    }
}
impl Extra for SourceObj {
    fn kind(&self) -> &'static str { "ИсточникСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "источник" | "source" => Some(value(TableObj(self.0.clone(), self.1.clone(), self.2.clone()))), "соединения" | "joins" => Some(Items::new(Part::Joins, &self.0, Some(&self.1), Some(&self.2))), _ => None }) }
}
impl Extra for TableObj {
    fn kind(&self) -> &'static str { match &*self.2.table.borrow() { Table::Named(..) => "ТаблицаСхемыЗапроса", Table::Temp(_) => "ОписаниеВременнойТаблицыСхемыЗапроса", Table::Inner(_) => "ВложенныйЗапросСхемыЗапроса" } }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, i: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let t = self.2.table.borrow();
        Ok(Some(match (low, &*t) {
            ("псевдоним" | "alias", _) => Value::str(&self.2.alias.borrow()),
            ("имятаблицы" | "tablename", Table::Named(n, _) | Table::Temp(n)) => Value::str(n),
            ("параметры" | "parameters", Table::Named(..)) => Items::new(Part::Params, &self.0, Some(&self.1), Some(&self.2)),
            ("запрос" | "query", Table::Inner(q)) => value(QueryObj(q.clone())),
            ("доступныеполя" | "availablefields", Table::Temp(n)) => { let low = n.to_lowercase(); let v = self.0.home.upgrade().and_then(|s| s.batch.borrow().iter().find(|q| q.into.borrow().to_lowercase() == low).and_then(|q| q.names())); value(Fields_(v.unwrap_or_default())) }
            ("доступныеполя" | "availablefields", _) => value(Fields_(fields_of(i, &self.2).unwrap_or_default())),
            _ => return Ok(None),
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        if !matches!(low, "псевдоним" | "alias") { return Ok(false) }
        let n = i.text(v)?;
        if self.1.sources.borrow().iter().any(|s| !Rc::ptr_eq(s, &self.2) && s.alias.borrow().to_lowercase() == n.to_lowercase()) { return Err(format!("СхемаЗапроса: псевдоним «{n}» уже есть").into()) }
        rename(&self.0, &self.1, &self.2, &n);
        Ok(true)
    }
}
impl Extra for JoinObj {
    fn kind(&self) -> &'static str { "СоединениеСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "источник" | "source" => Some(value(SourceObj(self.0.clone(), self.1.clone(), self.2.to.clone()))), "типсоединения" | "jointype" => Some(sys("ТипСоединенияСхемыЗапроса", *self.2.kind.borrow())), "условие" | "condition" => Some(value(Expr(self.2.on.borrow().clone()))), _ => None }) }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { match low { "типсоединения" | "jointype" => *self.2.kind.borrow_mut() = join(v)?, "условие" | "condition" => *self.2.on.borrow_mut() = checked(words_of(i, v)?)?, _ => return Ok(false) } Ok(true) }
}
impl Extra for SortObj {
    fn kind(&self) -> &'static str { "ВыражениеПорядкаСхемыЗапроса" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(match low { "элемент" | "item" => { let n = self.1.on.borrow().clone(); let c = self.0.cols.borrow().iter().find(|c| c.borrow().to_lowercase() == n.to_lowercase()).cloned(); Some(c.map_or_else(|| value(Expr(n)), |c| value(ColObj(self.0.clone(), c)))) } "направление" | "direction" => Some(sys("НаправлениеПорядкаСхемыЗапроса", *self.1.way.borrow())), _ => None })
    }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { if !matches!(low, "направление" | "direction") { return Ok(false) } *self.1.way.borrow_mut() = way(v)?; Ok(true) }
}
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(match low {
        "схемазапроса" | "queryschema" => { let s = Rc::new(Schema::default()); let q = Query::fresh(Rc::downgrade(&s)); s.batch.borrow_mut().push(q); Some(value(SchemaObj(s))) }
        "выражениесхемызапроса" | "queryschemaexpression" => Some(value(Expr(checked(i.text(need(a, 0)?)?)?))),
        _ => None,
    })
}
