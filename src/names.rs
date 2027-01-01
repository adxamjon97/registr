//! Another name for a field, a table or a value: every place of a configuration that uses the old one. Modules, forms and queries are read with the types of the metadata, so `Строка.Цена` of another table is not among them.
use crate::change::{each, letter, read_raw};
use crate::meta::{Config, Kind, N, Ty, child, txt};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
type R<T> = Result<T, String>;

/// A part of an object that has another name now. `table`: the name of its table, for a field in one.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved { pub kind: Kind, pub object: String, pub table: Option<String>, pub old: String, pub new: String }
/// A place with the old name. `sure`: it is this part and no other; else only the name is the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub path: PathBuf, pub line: usize, pub text: String, pub sure: bool, was: String, edits: Vec<(Range<usize>, String)> }

/// What a value is, as far as it can be told.
#[derive(Clone, Copy, PartialEq, Debug)]
enum T { Unknown, /** Something with fields of its own: a result of a query, a structure. */ Other, One(usize, Option<usize>), Many(usize, Option<usize>), Manager(usize), Kinds(Kind), Moves, /** An element of a lock of a register. */ Lock(usize), Form, Items, Item(usize) }
struct Goal { o: usize, tab: Option<String>, old: String, new: String }

#[derive(Clone, Copy, PartialEq, Debug)]
enum K { Word, Num, /** Without its quotes. */ Str, P(char) }
#[derive(Clone, Copy, Debug)]
struct Tok { k: K, a: usize, b: usize }

/// Tokens with their places. In a query lines may start with `|`.
fn tokens(t: &str, at: usize, query: bool) -> Vec<Tok> {
    let mut out = vec![];
    let mut c = t.char_indices().peekable();
    while let Some((a, ch)) = c.next() {
        let mut take = |f: &dyn Fn(char) -> bool| { let mut e = a + ch.len_utf8(); while let Some(&(i, x)) = c.peek() { if !f(x) { break } e = i + x.len_utf8(); c.next(); } e };
        if ch.is_whitespace() || ch == '\u{feff}' || ch == '|' { continue }
        if ch == '/' && t[a + 1..].starts_with('/') || ch == '#' && !query { take(&|x| x != '\n'); continue }
        let (k, a, b) = if ch.is_alphabetic() || ch == '_' { (K::Word, a, take(&letter)) } else if ch.is_ascii_digit() { (K::Num, a, take(&|x| x.is_ascii_digit())) }
        else if ch == '"' {
            let mut e = t.len();
            while let Some((i, x)) = c.next() { if x == '"' { if c.peek().is_some_and(|p| p.1 == '"') { c.next(); } else { e = i; break } } }
            (K::Str, a + 1, e)
        } else { (K::P(ch), a, a + ch.len_utf8()) };
        out.push(Tok { k, a: a + at, b: b + at });
    }
    out
}

/// What a form has: its attributes and what its tables show.
#[derive(Default)]
struct FormOf { attrs: HashMap<String, T>, items: Vec<(String, T)> }

struct Scan<'a> { cfg: &'a Config, goals: &'a [Goal], text: &'a str, form: Option<&'a FormOf>, own: Option<(usize, bool)>, out: Vec<Found> }
struct Found { sure: bool, edits: Vec<(Range<usize>, String)> }

const QUERY: [&str; 3] = ["выбрать", "select", "tanla"];
/// Words of a query that are never names of tables.
const STOP: [&str; 34] = ["из", "from", "где", "where", "сгруппировать", "group", "упорядочить", "order", "имеющие", "having", "итоги", "totals", "объединить", "union", "левое", "left", "правое", "right", "полное", "full", "внутреннее", "inner", "соединение", "join", "по", "on", "by", "для", "for", "индексировать", "index", "поместить", "into", "автоупорядочивание"];
const LATE: [&str; 22] = ["Остаток", "Оборот", "Приход", "Расход", "НачальныйОстаток", "КонечныйОстаток", "ОстатокДт", "ОстатокКт", "ОборотДт", "ОборотКт", "РазвернутыйОстатокДт", "РазвернутыйОстатокКт", "НачальныйОстатокДт", "НачальныйОстатокКт", "КонечныйОстатокДт", "КонечныйОстатокКт", "Balance", "Turnover", "Receipt", "Expense", "OpeningBalance", "ClosingBalance"];

impl Scan<'_> {
    fn low(&self, t: Tok) -> String { self.text[t.a..t.b].to_lowercase() }
    /// The new spelling, when this word is a part that has moved. `КоличествоОстаток` follows `Количество`.
    fn goal(&self, o: usize, tab: Option<usize>, w: Tok) -> Option<String> {
        let m = &self.cfg.objects[o];
        let (word, low) = (&self.text[w.a..w.b], self.low(w));
        let tab = tab.map(|t| m.tabs[t].low.as_str());
        self.goals.iter().filter(|g| g.o == o && g.tab.as_deref() == tab).find_map(|g| {
            if g.old == low { return Some(g.new.clone()) }
            let rest = low.strip_prefix(&g.old)?;
            let late = m.kind.register() && (LATE.iter().any(|l| l.to_lowercase() == rest) || matches!(rest, "дт" | "кт" | "dr" | "cr"));
            // a field with a longer name of its own is another one
            (late && (m.field(&low).is_none() || matches!(rest, "дт" | "кт"))).then(|| format!("{}{}", g.new, word.chars().skip(g.old.chars().count()).collect::<String>()))
        })
    }
    fn ty(&self, t: &Ty) -> T {
        match t.refs.as_slice() {
            _ if t.any => T::Unknown,
            [] => T::Other,
            [o] => T::One(*o, None),
            v => if v.iter().any(|o| self.goals.iter().any(|g| g.o == *o)) { T::Unknown } else { T::Other },
        }
    }
    /// After a dot. The second: the new name, when the word itself is a part that has moved.
    fn step(&self, t: T, w: Tok, called: bool, query: bool) -> (T, Option<String>) {
        let low = self.low(w);
        let l = low.as_str();
        let t = match t { T::Manager(o) if query => { if let Some(n) = self.goal(o, None, w).filter(|_| self.cfg.objects[o].kind == Kind::Enum) { return (T::One(o, None), Some(n)) } T::One(o, None) } T::Many(o, x) if query => T::One(o, x), t => t };
        match t {
            T::One(o, tab) => {
                let m = &self.cfg.objects[o];
                if called { return (if matches!(l, "получитьобъект" | "getobject" | "скопировать" | "copy") { T::One(o, None) } else { T::Unknown }, None) }
                if matches!(l, "ссылка" | "ref") { return (T::One(o, None), None) }
                let new = self.goal(o, tab, w);
                let fields = match tab { Some(t) => &m.tabs[t].fields, None => &m.fields };
                if let Some(f) = crate::meta::place(fields, l) { return (self.ty(&fields[f].ty), new) }
                if tab.is_none() { if let Some(t) = m.tabs.iter().position(|t| t.low == l) { return (T::Many(o, Some(t)), new) } }
                if matches!(l, "движения" | "registerrecords") { return (T::Moves, None) }
                // КоличествоОстаток, a field of a turnover table
                (if new.is_some() { T::Other } else { T::Unknown }, new)
            }
            T::Many(o, tab) => (match (called, l) {
                (true, "добавить" | "вставить" | "найти" | "получить" | "добавитьприход" | "добавитьрасход" | "add" | "insert" | "find" | "get" | "addreceipt" | "addexpense") => T::One(o, tab),
                (true, "выгрузить" | "скопировать" | "найтистроки" | "unload" | "copy" | "findrows") => T::Many(o, tab),
                (false, "отбор" | "filter") => T::One(o, None),
                _ => T::Unknown,
            }, None),
            T::Manager(o) => {
                if !called { return if self.cfg.objects[o].values.iter().any(|v| v.0.to_lowercase() == l) { (T::One(o, None), self.goal(o, None, w)) } else { (T::Unknown, None) } }
                (if matches!(l, "создатьнаборзаписей" | "createrecordset") { T::Many(o, None) }
                else if ["создать", "найтипо", "пустаяссылка", "выбрать", "получитьссылку", "create", "findby", "emptyref", "select", "getref"].iter().any(|p| l.starts_with(p)) { T::One(o, None) } else { T::Unknown }, None)
            }
            T::Kinds(k) => (self.cfg.find(k, l).map_or(T::Unknown, T::Manager), None),
            T::Moves => ([Kind::Accum, Kind::Info, Kind::Ledger, Kind::Calc].iter().find_map(|k| self.cfg.find(*k, l)).map_or(T::Unknown, |o| T::Many(o, None)), None),
            T::Form => (self.form.and_then(|f| f.attrs.get(l).copied()).unwrap_or(if matches!(l, "элементы" | "items") { T::Items } else { T::Unknown }), None),
            T::Items => (self.form.and_then(|f| f.items.iter().position(|i| i.0 == l)).map_or(T::Unknown, T::Item), None),
            T::Item(i) => (match self.form.map(|f| f.items[i].1) { Some(T::Many(o, t)) if matches!(l, "текущиеданные" | "currentdata") => T::One(o, t), Some(T::One(o, t)) if matches!(l, "текущаястрока" | "currentrow") => T::One(o, t), _ => T::Unknown }, None),
            T::Other | T::Unknown | T::Lock(_) => (T::Unknown, None),
        }
    }
    fn put(&mut self, sure: bool, w: Tok, new: String) { self.out.push(Found { sure, edits: vec![(w.a..w.b, new)] }) }
    /// A name that may be ours: nothing says whose it is.
    fn doubt(&mut self, w: Tok) { let low = self.low(w); if let Some(n) = self.goals.iter().find(|g| g.old == low).map(|g| g.new.clone()) { self.put(false, w, n) } }

    /// `Объект.Товары.Цена` in a form.
    fn path(&mut self, t: &[Tok], mut at: T) {
        for (i, w) in t.iter().enumerate() {
            if w.k != K::Word { continue }
            if matches!(at, T::Unknown | T::Other) && i > 0 { if at == T::Unknown { self.doubt(*w) } at = T::Unknown; continue }
            let (n, new) = self.step(at, *w, false, at != T::Form);
            if let Some(x) = new { self.put(true, *w, x) }
            at = n;
        }
    }

    // ---- queries ----

    fn query(&mut self, t: &[Tok]) {
        let is = |s: &Self, i: usize, v: &[&str]| t.get(i).is_some_and(|x| x.k == K::Word && v.contains(&s.low(*x).as_str()));
        let p = |i: usize, c: char| t.get(i).is_some_and(|x| x.k == K::P(c));
        let word = |i: usize| t.get(i).is_some_and(|x| x.k == K::Word);
        const AS: [&str; 2] = ["как", "as"];
        // tables and their short names
        let mut names: HashMap<String, T> = HashMap::new();
        let mut from: Vec<T> = vec![];
        let mut inside: HashMap<usize, usize> = HashMap::new();
        for i in 0..t.len() {
            let mut add = |s: &Self, x: T, at: usize, own: Option<String>| {
                from.push(x);
                let a = if is(s, at, &AS) { at + 1 } else { at };
                let n = if word(a) && (a > at || !STOP.contains(&s.low(t[a]).as_str())) { Some(s.low(t[a])) } else { own };
                if let Some(n) = n { names.entry(n).and_modify(|o| if *o != x { *o = T::Unknown }).or_insert(x); }
            };
            if p(i, ')') && is(self, i + 1, &AS) && word(i + 2) {
                // a subquery; the end of a function has a name, too, but nothing is taken from it by a dot
                let mut d = 0;
                let open = (0..=i).rev().find(|j| { if p(*j, ')') { d += 1 } else if p(*j, '(') { d -= 1 } d == 0 });
                if open.is_some_and(|o| is(self, o + 1, &QUERY)) { add(self, T::Other, i + 1, None) }
                continue;
            }
            if i == 0 || !word(i) || !(is(self, i - 1, &["из", "from", "соединение", "join"]) || p(i - 1, ',')) { continue }
            if let (Some(k), true, true) = (Kind::by_word(&self.low(t[i])).or_else(|| Kind::by_tag(&self.text[t[i].a..t[i].b])), p(i + 1, '.'), word(i + 2)) {
                let Some(o) = self.cfg.find(k, &self.low(t[i + 2])) else { continue };
                let (mut x, mut end) = (T::One(o, None), i + 3);
                if p(end, '.') && word(end + 1) {
                    let l = self.low(t[end + 1]);
                    if let Some(n) = self.cfg.objects[o].tabs.iter().position(|t| t.low == l) { x = T::One(o, Some(n)) }
                    end += 2;
                    if p(end, '(') {
                        inside.insert(end, o);
                        let mut d = 0;
                        while end < t.len() { if p(end, '(') { d += 1 } else if p(end, ')') { d -= 1 } end += 1; if d == 0 { break } }
                    }
                }
                let own = (i + 1..end).filter(|j| word(*j)).map(|j| self.low(t[j])).collect::<String>();
                add(self, x, end, Some(own));
            } else if !p(i - 1, ',') && !p(i + 1, '.') { let l = self.low(t[i]); add(self, T::Other, i + 1, Some(l)) }
        }
        let alone = if let [x] = from.as_slice() { Some(*x) } else { None };
        let ours = from.iter().any(|x| matches!(x, T::One(o, _) if self.goals.iter().any(|g| g.o == *o)));
        // brackets: whether fields are chosen there, and the register whose conditions they are
        let mut deep: Vec<(bool, Option<usize>)> = vec![(false, None)];
        let (mut i, mut after) = (0, false);
        while i < t.len() {
            if p(i, ';') { after = false }
            let top = deep.len() - 1;
            if p(i, '(') { deep.push((false, inside.get(&i).copied().or(deep[top].1))) } else if p(i, ')') { if top > 0 { deep.pop(); } }
            if !word(i) { i += 1; continue }
            let l = self.low(t[i]);
            if QUERY.contains(&l.as_str()) { (deep[top], after) = ((true, None), false); i += 1; continue }
            if STOP.contains(&l.as_str()) { deep[top].0 = false; after |= matches!(l.as_str(), "упорядочить" | "order" | "индексировать" | "index" | "итоги" | "totals"); i += 1; continue }
            if i > 0 && (p(i - 1, '&') || is(self, i - 1, &AS) && !p(i + 1, '.')) { i += 1; continue }
            let start = i;
            let mut found: Vec<(bool, Tok, String)> = vec![];
            let mut at;
            if i > 0 && p(i - 1, '.') {
                // ВЫРАЗИТЬ(… КАК Справочник.Товары).Цена
                at = if i > 6 && p(i - 2, ')') && word(i - 3) && p(i - 4, '.') && word(i - 5) && is(self, i - 6, &AS) { Kind::by_word(&self.low(t[i - 5])).and_then(|k| self.cfg.find(k, &self.low(t[i - 3]))).map_or(T::Unknown, |o| T::One(o, None)) } else { T::Unknown };
                let (n, new) = self.step(at, t[i], false, true);
                match new { Some(x) => found.push((true, t[i], x)), None if at == T::Unknown => self.doubt(t[i]), _ => {} }
                at = n;
            } else if let Some(k) = Kind::by_word(&l).filter(|_| p(i + 1, '.')) { at = T::Kinds(k) }
            else if let (Some(x), true) = (names.get(&l), p(i + 1, '.')) { at = *x }
            else {
                let field = |s: &Self, x: T| s.step(x, t[i], false, true);
                let out = (1..t.len()).any(|j| is(self, j - 1, &AS) && word(j) && self.low(t[j]) == l);
                // СУММА(…) is not a field
                if p(i + 1, '(') { i += 1; continue }
                // the name the result has, and it stays
                if out && after { i += 1; continue }
                if let Some(o) = deep.last().and_then(|d| d.1) { let (n, new) = field(self, T::One(o, None)); if let Some(x) = new { found.push((true, t[i], x)) } at = n }
                else if let Some(x) = alone { let (n, new) = field(self, x); if let Some(x) = new { found.push((!out, t[i], x)) } at = n }
                else { if ours { self.doubt(t[i]) } at = T::Unknown }
            }
            while p(i + 1, '.') && word(i + 2) {
                i += 2;
                let (n, new) = self.step(at, t[i], false, true);
                match new { Some(x) => found.push((true, t[i], x)), None if at == T::Unknown => self.doubt(t[i]), _ => {} }
                at = n;
            }
            // the result keeps the names it had, so the code that reads it does not change
            let end = i + 1;
            let first = start == 0 || p(start - 1, ',') || is(self, start - 1, &["выбрать", "select", "различные", "distinct", "разрешенные", "allowed"]) || t[start - 1].k == K::Num;
            let last = end == t.len() || p(end, ',') || p(end, ';') || p(end, ')') || word(end) && !is(self, end, &AS);
            let own: String = (if names.contains_key(&l) { start + 1 } else { start }..end).filter(|j| word(*j)).map(|j| &self.text[t[j].a..t[j].b]).collect();
            let keep = (deep.last().is_some_and(|d| d.0) && first && last && !p(start.wrapping_sub(1), '.')).then(|| (t[i].b..t[i].b, format!(" КАК {own}")));
            for (sure, w, new) in found { let mut edits = vec![(w.a..w.b, new)]; edits.extend(keep.clone()); self.out.push(Found { sure, edits }) }
            i = end;
        }
    }

    // ---- modules ----

    /// A text in quotes. `of`: whose method takes it.
    fn string(&mut self, t: Tok, of: T) {
        let s = &self.text[t.a..t.b];
        let low = s.to_lowercase();
        if QUERY.iter().any(|q| low.contains(q)) { let v = tokens(s, t.a, true); if v.iter().any(|x| x.k == K::Word && QUERY.contains(&self.low(*x).as_str())) { return self.query(&v) } }
        let v = tokens(s, t.a, true);
        let list = !v.is_empty() && s.trim() == s && v.iter().enumerate().all(|(i, x)| if i % 2 == 0 { x.k == K::Word } else { x.k == K::P(',') });
        for (i, w) in v.iter().enumerate() {
            if w.k != K::Word { continue }
            if list {
                match of {
                    T::Many(o, tab) | T::One(o, tab) => if let Some(n) = self.goal(o, tab, *w) { self.put(true, *w, n) },
                    T::Manager(o) => if let Some(n) = self.goal(o, None, *w) { self.put(true, *w, n) },
                    T::Other => {}
                    _ => self.doubt(*w),
                }
            } else if i > 0 && v[i - 1].k == K::P('.') && v[i - 1].b == w.a { self.doubt(*w) }
        }
    }
    fn module(&mut self) {
        let t = tokens(self.text, 0, false);
        let low: Vec<String> = t.iter().map(|x| if x.k == K::Word { self.low(*x) } else { String::new() }).collect();
        let mut m = Module { t: &t, low: &low, methods: vec![], vars: vec![], next: vec![], hidden: HashSet::new(), now: Known::new(), source: T::Unknown, ways: vec![], back: HashMap::new() };
        // methods: name, parameters, whether others may call it, its tokens
        let mut i = 0;
        while i < t.len() {
            if matches!(low[i].as_str(), "процедура" | "функция" | "procedure" | "function" | "amal" | "funksiya") && i + 2 < t.len() && t[i + 2].k == K::P('(') {
                let (mut j, mut args) = (i + 3, vec![]);
                let mut start = true;
                while j < t.len() && t[j].k != K::P(')') { if t[j].k == K::P(',') { start = true } else if start && t[j].k == K::Word && !matches!(low[j].as_str(), "знач" | "val") { args.push(low[j].clone()); start = false } j += 1 }
                let end = (j..t.len()).find(|e| matches!(low[*e].as_str(), "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom")).unwrap_or(t.len());
                m.methods.push((low[i + 1].clone(), args, low.get(j + 1).is_some_and(|x| x == "экспорт" || x == "export"), j + 1..end));
                i = end;
            } else {
                if matches!(low[i].as_str(), "перем" | "var") { let mut j = i + 1; while j < t.len() && t[j].k != K::P(';') { if t[j].k == K::Word { m.hidden.insert(low[j].clone()); } j += 1 } }
                i += 1;
            }
        }
        let rest = m.methods.last().map_or(0, |x| (x.3.end + 1).min(t.len()));
        m.methods.push((String::new(), vec![], true, rest..t.len()));
        m.vars = vec![HashMap::new(); m.methods.len()];
        // types go from one variable to another; a few rounds are enough for real code
        for round in 0..5 {
            m.next = m.methods.iter().map(|method| self.given(&method.0, &method.1)).collect();
            for n in 0..m.methods.len() { let r = m.methods[n].3.clone(); (m.now, m.ways) = (m.vars[n].clone(), vec![]); self.block(&mut m, n, r, T::Unknown, round == 4) }
            m.vars = std::mem::take(&mut m.next);
        }
    }
    fn block(&mut self, m: &mut Module, n: usize, r: Range<usize>, of: T, write: bool) {
        let mut i = r.start;
        while i < r.end {
            match m.t[i].k {
                K::Str => {
                    // ИспользоватьИзИсточникаДанных("Склад", "МойСклад"): a field of the register, a column of the source
                    let of = match of { T::Lock(o) if i > 0 && m.t[i - 1].k == K::P('(') => T::One(o, None), T::Lock(_) => m.source, x => x };
                    if write { self.string(m.t[i], of) }
                    i += 1
                }
                K::Word if i == 0 || m.t[i - 1].k != K::P('.') => {
                    let l = m.low[i].as_str();
                    if matches!(l, "каждого" | "each") && i + 3 < r.end {
                        let (x, e) = self.chain(m, n, i + 3, r.end, write);
                        m.now.insert(m.low[i + 1].clone(), match x { T::Many(o, t) => T::One(o, t), T::Other => T::Other, _ => T::Unknown });
                        i = e;
                        continue;
                    }
                    if self.way(m, i) { i += 1; continue }
                    let begins = i == r.start || matches!(m.t[i - 1].k, K::P(';' | ')')) || matches!(m.low[i - 1].as_str(), "тогда" | "then" | "цикл" | "do" | "иначе" | "else" | "попытка" | "try" | "исключение" | "except" | "экспорт" | "export");
                    if begins && i + 4 < r.end && matches!(m.low[i + 2].as_str(), "источникданных" | "datasource") && m.t[i + 3].k == K::P('=') {
                        let (x, e) = self.chain(m, n, i + 4, r.end, write);
                        m.now.insert(format!("{l}."), x);
                        i = e;
                        continue;
                    }
                    if begins && i + 2 < r.end && m.t[i + 1].k == K::P('=') {
                        let local = self.root(m, n, i).is_none() || m.arg(n, l);
                        if local {
                            let (x, e) = self.chain(m, n, i + 2, r.end, write);
                            let whole = m.t.get(e).is_none_or(|t| t.k == K::P(';')) || m.low[e].starts_with("конец") || m.low[e].starts_with("end");
                            // nothing in it yet: what comes later says what it is
                            if matches!(m.low[i + 2].as_str(), "неопределено" | "undefined" | "null") { m.now.remove(l); } else { m.now.insert(l.into(), if whole { x } else { T::Unknown }); }
                            i = e;
                            continue;
                        }
                    }
                    let (_, e) = self.chain(m, n, i, r.end, write);
                    i = e;
                }
                _ => i += 1,
            }
        }
    }
    /// Conditions and loops: a variable may be one thing here and another one there. True: the word is such a word.
    fn way(&self, m: &mut Module, i: usize) -> bool {
        match m.low[i].as_str() {
            "если" | "if" => m.ways.push(Way { start: i, was: m.now.clone(), over: vec![], all: false }),
            "попытка" | "try" => m.ways.push(Way { start: i, was: m.now.clone(), over: vec![], all: true }),
            "цикл" | "do" => { m.ways.push(Way { start: i, was: m.now.clone(), over: vec![], all: false }); if let Some(b) = m.back.get(&i) { let b = b.clone(); meet(&mut m.now, &b) } }
            "иначеесли" | "elsif" | "иначе" | "else" | "исключение" | "except" => if let Some(w) = m.ways.last_mut() { w.over.push(std::mem::replace(&mut m.now, w.was.clone())); w.start = i; if matches!(m.low[i].as_str(), "иначе" | "else") { w.all = true } },
            "тогда" | "then" => if let Some((x, o)) = m.ways.last().and_then(|w| self.typed(m, w.start + 1..i)) { m.now.insert(x, T::One(o, None)); },
            "конецесли" | "endif" | "agartamom" | "конецпопытки" | "endtry" | "urintamom" | "конеццикла" | "enddo" | "sikltamom" => if let Some(w) = m.ways.pop() {
                if m.low[i].starts_with("конеццикла") || m.low[i] == "enddo" { m.back.insert(w.start, m.now.clone()); }
                for o in &w.over { meet(&mut m.now, o) }
                if !w.all { meet(&mut m.now, &w.was) }
            },
            _ => return false,
        }
        true
    }
    /// `ТипЗнч(А) = Тип("ДокументСсылка.Реализация")` and nothing that turns it over.
    fn typed(&self, m: &Module, r: Range<usize>) -> Option<(String, usize)> {
        if m.low[r.clone()].iter().any(|l| matches!(l.as_str(), "или" | "or" | "не" | "not")) { return None }
        r.clone().find_map(|i| {
            let w = |k: usize, v: [&str; 2]| m.low.get(i + k).is_some_and(|l| v.contains(&l.as_str()));
            if !w(0, ["типзнч", "typeof"]) || i + 7 >= r.end || m.t[i + 4].k != K::P('=') || !w(5, ["тип", "type"]) || m.t[i + 7].k != K::Str { return None }
            let t = self.low(m.t[i + 7]);
            let (k, name) = t.split_once('.')?;
            let k = Kind::by_word(["ссылка", "объект"].iter().find_map(|x| k.strip_suffix(x))?)?;
            Some((m.low[i + 2].clone(), self.cfg.find(k, name)?))
        })
    }
    /// What the platform gives to a handler of a form: the object that is read or written.
    fn given(&self, method: &str, parameters: &[String]) -> HashMap<String, T> {
        let place = match method {
            "причтениинасервере" | "послезаписинасервере" | "onreadatserver" | "afterwriteatserver" => 0,
            // `Отказ` stands before it
            "передзаписьюнасервере" | "призаписинасервере" | "beforewriteatserver" | "onwriteatserver" => 1,
            _ => return HashMap::new(),
        };
        let object = self.form.and_then(|form| ["объект", "object"].iter().find_map(|name| form.attrs.get(*name)));
        object.zip(parameters.get(place)).map(|(kind, name)| (name.clone(), *kind)).into_iter().collect()
    }
    /// What a name without a dot is, when the module itself does not say: a field of its object, an attribute of its form.
    fn root(&self, m: &Module, n: usize, i: usize) -> Option<(T, Option<String>)> {
        let (l, w) = (m.low[i].as_str(), m.t[i]);
        if m.arg(n, l) || m.hidden.contains(l) { return None }
        if let Some((o, set)) = self.own {
            if matches!(l, "этотобъект" | "thisobject") { return Some((if set { T::Many(o, None) } else { T::One(o, None) }, None)) }
            let x = &self.cfg.objects[o];
            if !set && (x.field(l).is_some() || x.tabs.iter().any(|t| t.low == l) || matches!(l, "движения" | "registerrecords")) { return Some(self.step(T::One(o, None), w, false, false)) }
        }
        if let Some(f) = self.form {
            if let Some(x) = f.attrs.get(l) { return Some((*x, None)) }
            match l { "элементы" | "items" => return Some((T::Items, None)), "этаформа" | "этотобъект" | "thisform" | "thisobject" => return Some((T::Form, None)), _ => {} }
        }
        if m.t.get(i + 1).is_none_or(|t| t.k != K::P('.')) { return None }
        Kind::ALL.iter().find(|k| k.plural() == l || k.folder().to_lowercase() == l).map(|k| (T::Kinds(*k), None))
    }
    /// `А.Б(…).В[…]` from its first word: its type and the token after it.
    fn chain(&mut self, m: &mut Module, n: usize, i: usize, end: usize, write: bool) -> (T, usize) {
        if i >= end { return (T::Unknown, i) }
        if m.t[i].k != K::Word { return (T::Unknown, i) }
        let p = |m: &Module, i: usize, c: char| i < end && m.t[i].k == K::P(c);
        let close = |m: &Module, i: usize| { let mut d = 0; let mut j = i; while j < end { match m.t[j].k { K::P('(' | '[') => d += 1, K::P(')' | ']') => d -= 1, _ => {} } if d == 0 { break } j += 1 } j.min(end) };
        let l = m.low[i].clone();
        let mut at;
        let mut i = i;
        if matches!(l.as_str(), "новый" | "new" | "yangi") {
            let made = m.low.get(i + 1).cloned().unwrap_or_default();
            at = if matches!(made.as_str(), "запрос" | "query" | "структура" | "structure" | "таблицазначений" | "valuetable" | "деревозначений" | "valuetree" | "фиксированнаяструктура" | "fixedstructure") { T::Other } else { T::Unknown };
            if m.t.get(i + 1).is_some_and(|t| t.k == K::Word) { i += 1 }
            if p(m, i + 1, '(') { let e = close(m, i + 1); self.block(m, n, i + 2..e, T::Unknown, write); i = e }
        } else if let Some((x, new)) = self.root(m, n, i) {
            at = x;
            if let (true, Some(w)) = (write, new) { self.put(true, m.t[i], w) }
        } else {
            at = m.now.get(&l).copied().unwrap_or(T::Unknown);
            if p(m, i + 1, '(') {
                let e = close(m, i + 1);
                m.call(self, n, &l, i + 2..e, end);
                self.block(m, n, i + 2..e, T::Unknown, write);
                (at, i) = (T::Unknown, e);
            }
        }
        i += 1;
        while i < end {
            if p(m, i, '[') { let e = close(m, i); self.block(m, n, i + 1..e, T::Unknown, write); at = match at { T::Many(o, t) => T::One(o, t), T::Other => T::Other, _ => T::Unknown }; i = e + 1; continue }
            if !p(m, i, '.') || i + 1 >= end || m.t[i + 1].k != K::Word { break }
            let w = m.t[i + 1];
            let called = p(m, i + 2, '(');
            let (x, new) = self.step(at, w, called, false);
            if write { match new { Some(x) => self.put(true, w, x), None if at == T::Unknown && !called => self.doubt(w), _ => {} } }
            i += 2;
            if called {
                let e = close(m, i);
                m.source = m.now.get(&format!("{l}.")).copied().unwrap_or(T::Unknown);
                self.block(m, n, i + 1..e, at, write);
                // Блокировка.Добавить("РегистрНакопления.Остатки")
                let lock = (e == i + 2 && m.t[i + 1].k == K::Str && matches!(m.low[i - 1].as_str(), "добавить" | "add")).then(|| self.low(m.t[i + 1])).and_then(|t| { let (k, n) = t.split_once('.')?; self.cfg.find(Kind::by_word(k)?, n) });
                if let Some(o) = lock { (at, i) = (T::Lock(o), e + 1); continue }
                // what a query gives has names of its own
                at = if at == T::Other { T::Other } else { x };
                i = e + 1;
            } else { at = x }
        }
        (at, i.min(end))
    }
}
type Known = HashMap<String, T>;
/// Where the ways of a program part: what was known there, what the ways that are over know, whether one of them is always taken.
struct Way { start: usize, was: Known, over: Vec<Known>, all: bool }
fn meet(a: &mut Known, b: &Known) { for (k, x) in b { a.entry(k.clone()).and_modify(|o| if o != x { *o = T::Unknown }).or_insert(*x); } }
struct Module<'a> { t: &'a [Tok], low: &'a [String], methods: Vec<(String, Vec<String>, bool, Range<usize>)>, vars: Vec<HashMap<String, T>>, next: Vec<HashMap<String, T>>, hidden: HashSet<String>, /** What variables are at this place. */ now: Known, source: T, ways: Vec<Way>, /** What loops know at their ends, by their starts. */ back: HashMap<usize, Known> }
impl Module<'_> {
    fn arg(&self, n: usize, l: &str) -> bool { self.methods[n].1.iter().any(|a| a == l) }
    fn learn(&mut self, n: usize, l: &str, x: T) { self.next[n].entry(l.into()).and_modify(|o| if *o != x { *o = T::Unknown }).or_insert(x); }
    /// A method of the same module takes the types of what it is given.
    fn call(&mut self, s: &mut Scan, from: usize, name: &str, r: Range<usize>, end: usize) {
        let Some(n) = self.methods.iter().position(|m| m.0 == name && !m.2) else { return };
        let (mut d, mut a, mut k) = (0, r.start, 0);
        for i in r.start..=r.end.min(end.saturating_sub(1)) {
            match self.t[i].k { K::P('(' | '[') => { d += 1; continue } K::P(')' | ']') if d > 0 => { d -= 1; continue } K::P(',') if d == 0 => {} _ if i == r.end => {} _ => continue }
            if let Some(l) = self.methods[n].1.get(k).cloned() { if a < i { let (x, e) = s.chain(self, from, a, i, false); self.learn(n, &l, if e == i { x } else { T::Unknown }) } }
            (a, k) = (i + 1, k + 1);
        }
    }
}

/// `cfg:CatalogObject.Товары` in a form.
fn form_type(cfg: &Config, t: &str) -> T {
    let t = t.trim().rsplit(':').next().unwrap_or("");
    let Some((w, name)) = t.split_once('.') else { return if matches!(t, "ValueTable" | "ValueTree" | "string" | "decimal" | "boolean" | "dateTime") { T::Other } else { T::Unknown } };
    Kind::ALL.iter().find_map(|k| { let r = w.strip_prefix(k.tag())?; let o = cfg.find(*k, &name.to_lowercase())?; Some(match r { "" | "Object" | "Ref" | "RecordManager" | "Record" => T::One(o, None), "RecordSet" => T::Many(o, None), _ => return None }) }).unwrap_or(T::Unknown)
}
/// The table of a dynamic list; None: its query is written by hand and has names of its own.
fn list_of(cfg: &Config, a: N) -> T {
    let Some(s) = child(a, "Settings") else { return T::Unknown };
    if txt(s, "ManualQuery") == "true" { return T::Other }
    let m = txt(s, "MainTable");
    let mut p = m.split('.');
    p.next().and_then(Kind::by_tag).zip(p.next()).and_then(|(k, n)| cfg.find(k, &n.to_lowercase())).map_or(T::Unknown, |o| T::Many(o, None))
}
fn form_of(cfg: &Config, d: &roxmltree::Document) -> FormOf {
    let mut f = FormOf::default();
    for a in child(d.root_element(), "Attributes").into_iter().flat_map(|a| a.children()).filter(|a| a.tag_name().name() == "Attribute") {
        let t: Vec<&str> = child(a, "Type").into_iter().flat_map(|t| t.children()).filter(|x| x.is_element()).filter_map(|x| x.text()).collect();
        let x = match t.as_slice() { [x] if x.ends_with(":DynamicList") || *x == "DynamicList" => list_of(cfg, a), [x] => form_type(cfg, x), _ => T::Unknown };
        f.attrs.insert(a.attribute("name").unwrap_or("").to_lowercase(), x);
    }
    for n in d.descendants().filter(|n| n.tag_name().name() == "Table") {
        let p = txt(n, "DataPath");
        let mut at = T::Form;
        for w in p.split('.') { at = Scan { cfg, goals: &[], text: w, form: Some(&f), own: None, out: vec![] }.step(at, Tok { k: K::Word, a: 0, b: w.len() }, false, at != T::Form).0 }
        f.items.push((n.attribute("name").unwrap_or("").to_lowercase(), at));
    }
    f
}

/// The same length without marks of XML, so that places stay.
fn plain(t: &str) -> String { t.replace("&amp;", "    &").replace("&lt;", "   <").replace("&gt;", "   >").replace("&quot;", "     \"").replace("&apos;", "     '") }

/// Parts of an object that have another name in the second text: `(table, old, new)`. They are the same by their numbers.
pub fn moved(kind: Kind, object: &str, was: &str, now: &str) -> R<Vec<Moved>> {
    type Part = (String, Option<String>, String);
    fn parts(t: &str) -> R<Vec<Part>> {
        let d = roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let mut out = vec![];
        fn go(n: N, table: Option<&str>, out: &mut Vec<Part>) {
            for c in child(n, "ChildObjects").into_iter().flat_map(|c| c.children()) {
                let (Some(p), Some(u)) = (child(c, "Properties"), c.attribute("uuid")) else { continue };
                let name = txt(p, "Name");
                if c.tag_name().name() == "TabularSection" { go(c, Some(&name), out) }
                if !matches!(c.tag_name().name(), "Form" | "Template" | "Command") { out.push((u.to_lowercase(), table.map(String::from), name)) }
            }
        }
        if let Some(o) = d.root_element().children().find(|c| c.is_element()) { go(o, None, &mut out) }
        Ok(out)
    }
    let (a, b) = (parts(was)?, parts(now)?);
    // the same number twice says nothing
    let one = |v: &[Part], u: &str| v.iter().filter(|x| x.0 == u).count() == 1;
    Ok(a.iter().filter(|x| one(&a, &x.0) && one(&b, &x.0)).filter_map(|x| { let y = b.iter().find(|y| y.0 == x.0)?; (x.2 != y.2).then(|| Moved { kind, object: object.into(), table: x.1.clone(), old: x.2.clone(), new: y.2.clone() }) }).collect())
}

/// Places that use the old names. `cfg`: the configuration as it was before.
pub fn places(root: &Path, cfg: &Config, moved: &[Moved]) -> R<Vec<Place>> {
    let goals: Vec<Goal> = moved.iter().filter_map(|m| Some(Goal { o: cfg.find(m.kind, &m.object.to_lowercase())?, tab: m.table.as_ref().map(|t| t.to_lowercase()), old: m.old.to_lowercase(), new: m.new.clone() })).collect();
    let mut out = vec![];
    each(root, &mut |p| {
        let t = read_raw(p)?;
        if !moved.iter().any(|m| t.contains(&m.old)) { let l = t.to_lowercase(); if !goals.iter().any(|g| l.contains(&g.old)) { return Ok(()) } }
        let mut found = if p.extension().is_some_and(|e| e == "bsl") {
            let form = p.ends_with("Ext/Form/Module.bsl").then(|| p.parent().and_then(|d| d.parent()).map(|d| d.join("Form.xml"))).flatten().and_then(|f| read_raw(&f).ok()).and_then(|t| Some(form_of(cfg, &roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).ok()?)));
            let own = p.parent().and_then(|e| e.parent()).and_then(|d| cfg.objects.iter().position(|o| o.dir == d)).filter(|_| p.ends_with("Ext/ObjectModule.bsl") || p.ends_with("Ext/RecordSetModule.bsl")).map(|o| (o, p.ends_with("Ext/RecordSetModule.bsl")));
            // a module in Uzbek is looked through in Russian: names stand there as they are, only their places move
            let edits = crate::tongue::uzbek(&t).map(|own| crate::tongue::edits(&t, crate::tongue::Tongue::Uzbek, crate::tongue::Tongue::Russian, &own)).unwrap_or_default();
            let read = crate::tongue::apply(&t, &edits);
            let mut s = Scan { cfg, goals: &goals, text: &read, form: form.as_ref(), own, out: vec![] };
            s.module();
            let place = |at| crate::tongue::place_before(&edits, at);
            s.out.iter_mut().flat_map(|found| &mut found.edits).for_each(|(range, name)| {
                *range = place(range.start)..place(range.start) + range.len();
                if !edits.is_empty() { *name = name.replace(" КАК ", " DEB ") }
            });
            s.out
        } else { xml(p, cfg, &goals, moved, &t)? };
        found.sort_by_key(|f| (f.edits[0].0.start, !f.sure));
        found.dedup_by(|b, a| a.edits[0].0 == b.edits[0].0);
        for f in found {
            let at = f.edits[0].0.start;
            let (a, b) = (t[..at].rfind('\n').map_or(0, |i| i + 1), t[at..].find('\n').map_or(t.len(), |i| at + i));
            out.push(Place { path: p.into(), line: t[..at].matches('\n').count() + 1, text: t[a..b].trim().trim_start_matches('|').trim().into(), sure: f.sure, was: t[f.edits[0].0.clone()].into(), edits: f.edits });
        }
        Ok(())
    })?;
    Ok(out)
}
fn xml(p: &Path, cfg: &Config, goals: &[Goal], moved: &[Moved], t: &str) -> R<Vec<Found>> {
    let shift = t.len() - t.trim_start_matches('\u{feff}').len();
    let d = roxmltree::Document::parse(&t[shift..]).map_err(|e| format!("{}: {e}", p.display()))?;
    let form = p.ends_with("Ext/Form.xml").then(|| form_of(cfg, &d));
    let mut out = vec![];
    // Catalog.Товары.Attribute.Цена
    for m in moved {
        let head = format!("{}.{}.{}", m.kind.tag(), m.object, m.table.as_ref().map(|t| format!("TabularSection.{t}.")).unwrap_or_default());
        for (i, _) in t.match_indices(&m.old) {
            if t[i + m.old.len()..].chars().next().is_some_and(letter) { continue }
            let Some(b) = t[..i].strip_suffix('.') else { continue };
            let part = b.rsplit('.').next().unwrap_or("");
            if !matches!(part, "Attribute" | "Dimension" | "Resource" | "TabularSection" | "EnumValue" | "AccountingFlag" | "ExtDimensionAccountingFlag" | "AddressingAttribute" | "Column") { continue }
            if b[..b.len() - part.len()].strip_suffix(&head).is_some_and(|r| !r.chars().last().is_some_and(|c| letter(c) || c == '.')) { out.push(Found { sure: true, edits: vec![(i..i + m.old.len(), m.new.clone())] }) }
        }
    }
    let roles = p.ends_with("Ext/Rights.xml");
    for n in d.descendants().filter(|n| n.is_text()) {
        let (r, Some(e)) = (n.range(), n.parent()) else { continue };
        let raw = plain(&t[r.start + shift..r.end + shift]);
        let low = raw.to_lowercase();
        if !goals.iter().any(|g| low.contains(&g.old)) { continue }
        let mut s = Scan { cfg, goals, text: &raw, form: form.as_ref(), own: None, out: vec![] };
        let v = tokens(&raw, 0, true);
        if v.iter().any(|x| x.k == K::Word && QUERY.contains(&s.low(*x).as_str())) { s.query(&v) }
        else if roles { for i in 1..v.len() { if v[i].k == K::Word && v[i - 1].k == K::P('.') && s.low(v[0]) != "catalog" && raw.contains(' ') { s.doubt(v[i]) } } }
        else if let Some(f) = &form {
            if v.is_empty() || raw.trim().contains(char::is_whitespace) || v.iter().any(|x| !matches!(x.k, K::Word | K::P('.'))) { continue }
            let first = s.low(v[0]);
            let list = e.ancestors().find(|a| a.tag_name().name() == "Attribute").and_then(|a| f.attrs.get(&a.attribute("name").unwrap_or("").to_lowercase())).copied();
            match list {
                // settings of a dynamic list name its fields alone
                Some(T::Many(o, _)) if e.tag_name().name() == "field" => s.path(&v, T::One(o, None)),
                Some(_) => {}
                None if v.len() > 1 && (f.attrs.contains_key(&first) || first == "items") => s.path(&v, T::Form),
                None => {}
            }
        }
        for mut f in s.out { for x in &mut f.edits { x.0 = x.0.start + r.start + shift..x.0.end + r.start + shift } out.push(f) }
    }
    Ok(out)
}

/// Writes the new names into the places. All texts are made ready first; a file that has changed since is not written over.
pub fn put(places: &[&Place]) -> R<usize> {
    let mut files: BTreeMap<&Path, Vec<(Range<usize>, &str)>> = BTreeMap::new();
    for p in places { if read_raw(&p.path)?.get(p.edits[0].0.clone()) != Some(&p.was) { return Err(format!("{}: файл изменился, найдите места заново", p.path.display())) } }
    for p in places { let v = files.entry(&p.path).or_default(); for (r, n) in &p.edits { if !v.iter().any(|x| x.0 == *r) { v.push((r.clone(), n)) } } }
    let mut ready = vec![];
    for (p, mut v) in files {
        let mut t = read_raw(p)?;
        // of two at one place the one that replaces goes first
        v.sort_by_key(|x| std::cmp::Reverse((x.0.start, x.0.end)));
        for (r, n) in v { t.replace_range(r, n) }
        if p.extension().is_some_and(|e| e == "xml") { roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", p.display()))?; }
        ready.push((p, t));
    }
    let n = ready.len();
    for (p, t) in ready { let new = p.with_extension("new"); std::fs::write(&new, t).and_then(|_| std::fs::rename(&new, p)).map_err(|e| format!("{}: {e}", p.display()))? }
    Ok(n)
}
