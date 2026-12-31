//! A batch of queries as plain data, for the window that builds a query. `СхемаЗапроса` cuts a text into parts and prints them; here the parts can be copied, compared and changed by one hand.
//! What a person has not changed stays as it was written, letter by letter. A text that would lose something on its way through the parts is refused.
use super::{self as full, Cut, Schema, What, block, has, renamed, uses, words};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

type R<T> = Result<T, String>;

/// A batch: its queries in order, and the text after the last one.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Batch { pub items: Vec<Item>, tail: String }
/// A query with the text it came from.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Item { pub query: Query, was: Option<Box<Was>> }
#[derive(PartialEq, Debug, Clone)]
struct Was { query: Query, text: String, /** What stands between it and the query before. */ lead: String, first: bool }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Query {
    /// `УНИЧТОЖИТЬ`: the name of a table, and nothing else matters.
    pub drop: Option<String>, pub allowed: bool, pub into: String, pub parts: Vec<Part>, /** Names of the columns; `*` where nobody knows them. */ pub names: Vec<String>,
    pub order: Vec<Sort>, pub auto: bool, pub sums: Vec<String>, pub overall: bool, pub by: Vec<String>, pub index: Vec<String>, index_text: String, update: Option<Vec<String>>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Sort { pub on: String, pub way: Way }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way { Up, Down, Tree, TreeDown }
/// One `ВЫБРАТЬ` of a union.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Part { pub distinct: bool, pub top: Option<u64>, /** `ВСЕ` before it. */ pub all: bool, pub fields: Vec<String>, pub sources: Vec<Source>, pub links: Vec<Link>, pub filter: Vec<String>, pub group: Vec<String>, sets: String }
#[derive(Clone, PartialEq, Debug)]
pub struct Source { pub table: Table, pub alias: String }
#[derive(Clone, PartialEq, Debug)]
pub enum Table { Named { name: String, params: Vec<String> }, Temp { name: String }, Inner { query: Box<Query> } }
/// The source `to` is joined to `from`.
#[derive(Clone, PartialEq, Debug)]
pub struct Link { pub from: usize, pub to: usize, pub kind: Join, pub on: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Join { Left, Right, Full, Inner }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sum { Sum, Count, Distinct, Min, Max, Avg }

/// A line of the table of fields: a column of the result, or an expression that only filters, groups or orders.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Row { pub field: Option<usize>, pub filter: Option<usize>, pub group: Option<usize>, pub order: Option<usize>, /** Without the sum around it. */ pub expr: String, pub sum: Option<Sum>, pub name: String, /** `> 0`; empty when the whole condition is in `expr`. */ pub test: String }

impl Way {
    pub const ALL: [Way; 4] = [Way::Up, Way::Down, Way::Tree, Way::TreeDown];
    fn word(self) -> &'static str { full::WAYS[self as usize].0 }
    fn of(w: &str) -> Self { Self::ALL.into_iter().find(|x| x.word() == w).unwrap_or(Way::Up) }
}
impl Join {
    pub const ALL: [Join; 4] = [Join::Left, Join::Right, Join::Full, Join::Inner];
    fn word(self) -> &'static str { full::JOINS[self as usize].1 }
    fn of(w: &str) -> Self { Self::ALL.into_iter().find(|x| x.word() == w).unwrap_or(Join::Inner) }
    /// The same join seen from its other side.
    fn turned(self) -> Self { match self { Join::Left => Join::Right, Join::Right => Join::Left, x => x } }
}
impl Sum {
    pub const ALL: [Sum; 6] = [Sum::Sum, Sum::Count, Sum::Distinct, Sum::Min, Sum::Max, Sum::Avg];
    /// `О.Остаток` → `СУММА(О.Остаток)`
    pub fn around(self, x: &str) -> String {
        let (word, more) = match self { Sum::Sum => ("СУММА", ""), Sum::Count => ("КОЛИЧЕСТВО", ""), Sum::Distinct => ("КОЛИЧЕСТВО", "РАЗЛИЧНЫЕ "), Sum::Min => ("МИНИМУМ", ""), Sum::Max => ("МАКСИМУМ", ""), Sum::Avg => ("СРЕДНЕЕ", "") };
        format!("{word}({more}{x})")
    }
    /// The way back; `None`: the expression is not one sum of something.
    pub fn read(x: &str) -> Option<(Sum, String)> {
        let c: Vec<char> = x.chars().collect();
        let t = words(&c).ok()?;
        let last = t.len().checked_sub(1).filter(|n| *n > 2)?;
        let sum = match t[0].low.as_str() { "сумма" => Sum::Sum, "количество" => if t[2].low == "различные" { Sum::Distinct } else { Sum::Count }, "минимум" => Sum::Min, "максимум" => Sum::Max, "среднее" => Sum::Avg, _ => return None };
        if t[1].low != "(" || t[last].low != ")" { return None }
        let mut deep = 0;
        for (k, b) in t.iter().enumerate().skip(1).filter(|b| b.1.what == What::Sign) {
            match b.low.as_str() { "(" => deep += 1, ")" => deep -= 1, _ => {} }
            if deep == 0 && k < last { return None }
        }
        let from = if sum == Sum::Distinct { 3 } else { 2 };
        (from < last).then(|| (sum, full::text(&c, &t[from..last])))
    }
}

// ---- texts

fn same(a: &str, b: &str) -> bool { let f = |x: &str| x.split_whitespace().collect::<String>().to_lowercase(); f(a) == f(b) }
fn wrapped(sum: Option<Sum>, x: &str) -> String { sum.map_or_else(|| x.to_string(), |s| s.around(x)) }
/// A field of a table stands in it: such an expression is grouped by, a number or a parameter is not.
fn plain(x: &str) -> bool { !full::summed(x) && has(x, false, |t, k| !(t[k].what != What::Word || t.get(k + 1).is_some_and(|b| b.low == "(") || matches!(t[k].low.as_str(), "null" | "истина" | "ложь" | "неопределено") || t.len() == 1 && t[k].what != What::Word)) }
/// `СУММА(О.Остаток) > 0` → what is compared, and the rest. A condition that is not a comparison of one thing gives nothing.
pub fn parted(x: &str) -> Option<(String, String)> {
    let c: Vec<char> = x.chars().collect();
    let t = words(&c).ok()?;
    let (mut deep, mut cases, mut at, mut between) = (0, 0, None, false);
    for (k, b) in t.iter().enumerate() {
        let after_dot = k > 0 && t[k - 1].low == ".";
        match b.low.as_str() {
            "(" => deep += 1,
            ")" => deep -= 1,
            _ if deep > 0 || after_dot || b.what == What::Rest => {}
            "выбор" => cases += 1,
            "конец" => cases -= 1,
            _ if cases > 0 => {}
            "или" => return None,
            "и" => if !std::mem::take(&mut between) { return None },
            "не" if at.is_none() && !t.get(k + 1).is_some_and(|b| matches!(b.low.as_str(), "в" | "между" | "подобно" | "есть")) => return None,
            "=" | "<" | ">" | "в" | "подобно" | "между" | "есть" | "ссылка" | "не" => { between |= b.low == "между"; at = at.or(Some(k)) }
            _ => {}
        }
    }
    let at = at.filter(|k| *k > 0)?;
    // `В ИЕРАРХИИ` and the second sign of `>=` go with the rest
    Some((full::text(&c, &t[..at]), full::text(&c, &t[at..])))
}
/// What a person writes in the place of a condition: `5` means `= 5`.
pub fn test_of(typed: &str) -> String {
    let typed = typed.trim();
    let c: Vec<char> = typed.chars().collect();
    let first = words(&c).ok().and_then(|t| t.first().map(|b| b.low.clone())).unwrap_or_default();
    if typed.is_empty() || matches!(first.as_str(), "=" | "<" | ">" | "в" | "не" | "подобно" | "между" | "есть" | "ссылка") { typed.into() } else { format!("= {typed}") }
}
fn cut<T>(x: &str, f: impl FnOnce(&mut Cut) -> R<T>) -> R<T> {
    let c: Vec<char> = x.chars().collect();
    let mut cut = Cut { c: &c, t: words(&c)?, i: 0, home: Weak::new(), who: None, deep: 0 };
    let r = f(&mut cut)?;
    if cut.end() { Ok(r) } else { Err(t!("Не понято: «{x}»", x)) }
}
/// Expressions with commas between them; an empty text has none.
pub fn list(x: &str) -> R<Vec<String>> { if x.trim().is_empty() { Ok(vec![]) } else { cut(x, |c| c.list()) } }
/// Whether a text may stand where one expression does: it does not break the query around it.
pub fn whole(x: &str) -> R<String> {
    let one = list(x).map_err(|_| t!("Не понято: «{x}»", x))?;
    // the language itself says whether it is a value or a condition: `Т.Цена +` is neither
    let good = |e: &str| [format!("ВЫБРАТЬ {e} ИЗ Справочник.А КАК А"), format!("ВЫБРАТЬ 1 ИЗ Справочник.А КАК А ГДЕ {e}")].iter().any(|t| crate::query::batch_ok(t).is_ok());
    match &one[..] { [e] if !x.contains(['{', '}', ';']) && good(e) => Ok(e.clone()), _ => Err(t!("Не понято: «{x}»", x)) }
}
/// A name for an alias or a table.
pub fn name(x: &str) -> R<String> {
    let x = x.trim();
    let good = x.starts_with(|c: char| c.is_alphabetic() || c == '_') && x.chars().all(|c| c.is_alphanumeric() || c == '_');
    if good { Ok(x.into()) } else { Err(t!("Имя «{n}»: нужны буквы, цифры и «_», без пробелов, первой не цифра", n = x)) }
}
/// Parameters of a text in the order they come, each one once.
pub fn params(x: &str) -> Vec<String> {
    let c: Vec<char> = x.chars().collect();
    let mut v: Vec<String> = vec![];
    for b in words(&c).unwrap_or_default().iter().filter(|b| b.what == What::Param && b.to > b.from + 1) {
        let n: String = c[b.from + 1..b.to].iter().collect();
        if !v.iter().any(|x| x.to_lowercase() == n.to_lowercase()) { v.push(n) }
    }
    v
}

// ---- a text to a batch and back

impl Batch {
    /// Cuts a text; an error says why it cannot be shown by parts.
    pub fn read(x: &str) -> R<Batch> {
        // the language itself says what is wrong with a text
        crate::query::batch_ok(x).map_err(|e| e.to_string())?;
        let c: Vec<char> = x.chars().collect();
        let t = words(&c)?;
        if t.iter().any(|b| matches!(b.low.as_str(), "{" | "}")) { return Err(t!("в тексте есть расширения компоновки данных в фигурных скобках").into()) }
        let mut cut = Cut { c: &c, t, i: 0, home: Weak::new(), who: None, deep: 0 };
        let (mut items, mut end) = (vec![], 0);

        loop {
            while cut.eat(";") {}
            if cut.end() { break }
            let from = cut.i;
            let query = if cut.eat("уничтожить") { Query { drop: Some(cut.name()?), ..Query::default() } } else { Query::of(&*cut.query()?) };
            if !cut.end() && cut.at(0) != ";" { cut.need(";")? }
            let (a, b) = (cut.t[from].from, cut.t[cut.i - 1].to);
            kept(&cut.t[from..cut.i], &query)?;
            let was = Was { query: query.clone(), text: c[a..b].iter().collect(), lead: c[end..a].iter().collect(), first: items.is_empty() };
            items.push(Item { query, was: Some(Box::new(was)) });
            end = b;
        }

        if items.is_empty() { return Err(t!("в тексте нет запроса").into()) }
        Ok(Batch { items, tail: c[end..].iter().collect() })
    }
    /// A batch with one empty query.
    pub fn fresh() -> Batch { Batch { items: vec![Item::fresh()], tail: String::new() } }
    /// The whole text. Queries that were not changed keep theirs.
    pub fn text(&self) -> R<String> { self.texts().map(|t| t.0) }
    /// The whole text and the lines that each query takes in it: the first one and the one after the last.
    pub fn texts(&self) -> R<(String, Vec<(usize, usize)>)> {
        let (mut out, mut at) = (String::new(), vec![]);
        let line = |x: &str| x.matches('\n').count();
        for (k, x) in self.items.iter().enumerate() {
            match &x.was { Some(w) if w.first == (k == 0) => out += &w.lead, _ if k > 0 => out += &format!("\n;\n{}\n", "/".repeat(40)), _ => {} }
            let from = line(&out);
            out += &x.text()?;
            at.push((from, line(&out) + 1));
        }
        Ok((out + &self.tail, at))
    }
    /// The query before `k` that makes this temporary table, unless it is destroyed on the way.
    pub fn maker(&self, k: usize, table: &str) -> Option<usize> {
        let low = table.to_lowercase();
        let near = (0..k.min(self.items.len())).rev().find(|i| { let q = &self.items[*i].query; q.drop.as_ref().is_some_and(|d| d.to_lowercase() == low) || q.into.to_lowercase() == low })?;
        self.items[near].query.drop.is_none().then_some(near)
    }
}
impl Item {
    pub fn fresh() -> Item { Item { query: Query { parts: vec![Part { all: true, ..Part::default() }], ..Query::default() }, was: None } }
    pub fn changed(&self) -> bool { self.was.as_ref().is_none_or(|w| w.query != self.query) }
    /// As it was written, or laid out by the rules of `style` when it was changed.
    pub fn text(&self) -> R<String> { match &self.was { Some(w) if w.query == self.query => Ok(w.text.clone()), _ => self.query.text().map(|t| crate::style::query(&t).unwrap_or_else(|| crate::style::spaces(&t))) } }
    /// The query was changed, and remarks inside its old text have no place in the new one.
    pub fn loses(&self) -> bool { self.changed() && self.was.as_ref().is_some_and(|w| remarks(&w.text)) }
}
/// Whether there are remarks outside of strings.
fn remarks(x: &str) -> bool {
    let c: Vec<char> = x.chars().collect();
    let mut at = 0;
    for b in words(&c).unwrap_or_default() { if c[at..b.from].contains(&'/') { return true } at = b.to }
    false
}
/// The parts must print into a text that says the same: every word of the old one, and the same parts when it is read again.
fn kept(old: &[full::Bit], q: &Query) -> R<()> {
    if q.drop.is_some() { return Ok(()) }
    // `named`: names after `КАК` count, too: parts after the first in a union do not need them, a new text has them where the old one left the word out
    fn count(t: &[full::Bit], named: bool) -> HashMap<&str, (i64, usize)> {
        const IDLE: &[&str] = &["как", "внешнее", "внутреннее", "возр", "(", ")", ",", ";"];
        let mut n: HashMap<&str, (i64, usize)> = HashMap::new();
        for (k, b) in t.iter().enumerate().filter(|(k, b)| !IDLE.contains(&b.low.as_str()) && (named || *k == 0 || t[k - 1].low != "как")) { n.entry(if matches!(b.low.as_str(), "иерархии" | "hierarchy") { "иерархия" } else { &b.low }).or_insert((0, k)).0 += 1 }
        n
    }
    let text = q.text()?;
    let c: Vec<char> = text.chars().collect();
    let new = words(&c)?;
    let (was, now) = (count(old, false), count(&new, true));
    if let Some((w, _)) = was.iter().filter(|(w, n)| now.get(*w).is_none_or(|m| m.0 < n.0)).min_by_key(|x| x.1.1) { return Err(t!("конструктор потерял бы «{w}»", w = w.to_uppercase())) }
    // blanks inside an expression follow the place it is printed at
    let bare = |q: &Query| format!("{q:?}").replace("\\n", "").replace("\\t", "").replace(' ', "");
    if bare(&Query::of(&*cut(&text, |c| c.query())?)) != bare(q) { return Err(t!("конструктор прочитал бы его иначе, чем написано").into()) }
    Ok(())
}

impl Query {
    /// Temporary tables that it reads, each one once: in its tables, in queries inside it, in its expressions.
    pub fn temps(&self) -> Vec<String> {
        fn add(v: &mut Vec<String>, n: &str) { if !v.iter().any(|x| x.to_lowercase() == n.to_lowercase()) { v.push(n.into()) } }
        fn expr(v: &mut Vec<String>, x: &str) {
            let c: Vec<char> = x.chars().collect();
            let t = words(&c).unwrap_or_default();
            for (k, b) in t.iter().enumerate().skip(1).filter(|(k, b)| b.what == What::Word && matches!(t[k - 1].low.as_str(), "из" | "соединение" | "from" | "join")) { if t.get(k + 1).is_none_or(|n| n.low != ".") { add(v, &c[b.from..b.to].iter().collect::<String>()) } }
        }
        fn walk(v: &mut Vec<String>, q: &Query) {
            for p in &q.parts {
                for s in &p.sources { match &s.table { Table::Temp { name } if !name.starts_with('&') => add(v, name), Table::Inner { query } => walk(v, query), Table::Named { params, .. } => params.iter().for_each(|x| expr(v, x)), _ => {} } }
                p.fields.iter().chain(&p.filter).chain(p.links.iter().map(|l| &l.on)).for_each(|x| expr(v, x));
            }
        }
        let mut v = vec![];
        walk(&mut v, self);
        v
    }
    fn of(q: &full::Query) -> Query {
        Query {
            drop: q.drop.borrow().clone(), allowed: q.allowed.get(), into: q.into.borrow().clone(), parts: q.ops.borrow().iter().map(|o| Part::of(o)).collect(), names: q.cols.borrow().iter().map(|c| c.borrow().clone()).collect(),
            order: q.order.borrow().iter().map(|s| Sort { on: s.on.borrow().clone(), way: Way::of(&s.way.borrow()) }).collect(), auto: q.auto.get(), sums: q.sums.borrow().clone(), overall: q.overall.get(), by: q.by.borrow().clone(),
            index: q.index.borrow().clone(), index_text: q.index_text.borrow().clone(), update: q.update.borrow().clone(),
        }
    }
    fn full(&self) -> full::Query {
        let q = full::Query::new(Weak::<Schema>::new());
        *q.drop.borrow_mut() = self.drop.clone();
        (q.allowed.set(self.allowed), q.auto.set(self.auto), q.overall.set(self.overall));
        *q.into.borrow_mut() = self.into.clone();
        *q.ops.borrow_mut() = self.parts.iter().map(|p| Rc::new(p.full())).collect();
        *q.cols.borrow_mut() = self.names.iter().map(|n| Rc::new(n.clone().into())).collect();
        *q.order.borrow_mut() = self.order.iter().map(|s| Rc::new(full::Sort { on: s.on.clone().into(), way: s.way.word().into() })).collect();
        (*q.sums.borrow_mut(), *q.by.borrow_mut(), *q.index.borrow_mut()) = (self.sums.clone(), self.by.clone(), self.index.clone());
        (*q.index_text.borrow_mut(), *q.update.borrow_mut()) = (self.index_text.clone(), self.update.clone());
        q
    }
    pub fn text(&self) -> R<String> {
        if let Some(n) = &self.drop { return Ok(format!("УНИЧТОЖИТЬ {n}")) }
        if self.parts.iter().all(|p| p.fields.is_empty()) { return Ok(String::new()) }
        self.full().text(0).map(|text| crate::style::spaces(&text))
    }
    /// An index as it is written, also one of sets.
    pub fn index_shown(&self) -> String { if self.index_text.is_empty() { self.index.join(", ") } else { self.index_text.clone() } }
    pub fn set_index(&mut self, x: &str) -> R<()> { if x.trim() != self.index_shown() { (self.index, self.index_text) = (list(x)?, String::new()) } Ok(()) }
    /// Sums and points of `ИТОГИ`.
    pub fn set_totals(&mut self, sums: &str, by: &str) -> R<()> {
        let (sums, by) = (list(sums)?, list(by)?);
        let overall = by.iter().any(|x| same(x, "общие"));
        (self.sums, self.by, self.overall) = (sums, by.into_iter().filter(|x| !same(x, "общие")).collect(), overall);
        Ok(())
    }
    pub fn by_shown(&self) -> String { self.overall.then_some("ОБЩИЕ").into_iter().chain(self.by.iter().map(String::as_str)).collect::<Vec<_>>().join(", ") }

    // ---- columns

    fn free(&self, want: &str) -> String { (0..).map(|n| if n == 0 { want.to_string() } else { format!("{want}{n}") }).find(|n| !self.names.iter().any(|x| x.to_lowercase() == n.to_lowercase())).unwrap_or_default() }
    /// A new column; other parts of a union get `NULL` there.
    pub fn add_field(&mut self, p: usize, x: &str) -> R<usize> {
        let x = whole(x)?;
        let own = full::own_name(&x, self.names.len() + 1, &self.parts[p].full());
        let name = self.free(&own);
        let k = self.names.len();
        self.grouped(p, |q| {
            for (i, s) in q.parts.iter_mut().enumerate() { s.fields.resize(k, "NULL".into()); s.fields.push(if i == p { x.clone() } else { "NULL".into() }) }
            q.names.push(name);
        });
        Ok(k)
    }
    /// The column goes from all parts, with its condition and its place in the order.
    pub fn remove_field(&mut self, k: usize) {
        for p in 0..self.parts.len() {
            if let Some(f) = self.rows(p).into_iter().find(|r| r.field == Some(k)).and_then(|r| r.filter) { self.parts[p].filter.remove(f); }
            self.grouped(p, |q| if k < q.parts[p].fields.len() { q.parts[p].fields.remove(k); });
        }
        if k < self.names.len() { let n = self.names.remove(k); self.order.retain(|o| !same(&o.on, &n)); self.by.retain(|o| !same(o, &n)); self.index.retain(|o| !same(o, &n)) }
    }
    pub fn move_field(&mut self, from: usize, to: usize) {
        let most = self.names.len().saturating_sub(1);
        if from > most || from == to { return }
        let to = to.min(most);
        for p in &mut self.parts { if p.fields.len() > most { let x = p.fields.remove(from); p.fields.insert(to, x) } }
        let n = self.names.remove(from);
        self.names.insert(to, n);
    }
    pub fn rename_field(&mut self, k: usize, x: &str) -> R<()> {
        let new = name(x)?;
        if self.names.iter().enumerate().any(|(i, n)| i != k && n.to_lowercase() == new.to_lowercase()) { return Err(t!("Имя «{name}» уже есть", name = new)) }
        let Some(old) = self.names.get_mut(k) else { return Ok(()) };
        let was = std::mem::replace(old, new.clone());
        self.order.iter_mut().map(|s| &mut s.on).chain(&mut self.by).chain(&mut self.index).filter(|x| same(x, &was)).for_each(|x| *x = new.clone());
        Ok(())
    }
    /// The field of a table is among the columns, bare or summed.
    pub fn taken(&self, p: usize, s: usize, field: &str) -> Option<usize> {
        let x = format!("{}.{field}", self.parts[p].sources[s].alias);
        self.parts[p].fields.iter().position(|f| same(f, &x) || Sum::read(f).is_some_and(|r| same(&r.1, &x)))
    }
    /// The mark beside a field of a table.
    pub fn toggle(&mut self, p: usize, s: usize, field: &str) {
        let Some(k) = self.taken(p, s, field) else { let x = format!("{}.{field}", self.parts[p].sources[s].alias); let _ = self.add_field(p, &x); return };
        // in a union the column stays for the other parts
        if self.parts.iter().enumerate().any(|(i, x)| i != p && x.fields.get(k).is_some_and(|f| !same(f, "null"))) { self.grouped(p, |q| q.parts[p].fields[k] = "NULL".into()) } else { self.remove_field(k) }
    }

    // ---- lines of the table of fields

    pub fn rows(&self, p: usize) -> Vec<Row> {
        let Some(part) = self.parts.get(p) else { return vec![] };
        fn read(x: &str) -> (Option<Sum>, String) { Sum::read(x).map_or_else(|| (None, x.to_string()), |(s, x)| (Some(s), x)) }
        let mut rows: Vec<Row> = (0..self.names.len().max(part.fields.len())).map(|k| { let (sum, expr) = read(part.fields.get(k).map_or("NULL", |x| x)); Row { field: Some(k), expr, sum, name: self.names.get(k).cloned().unwrap_or_default(), ..Row::default() } }).collect();
        let at = |rows: &[Row], x: &str, free: fn(&Row) -> bool| rows.iter().position(|r| free(r) && same(&wrapped(r.sum, &r.expr), x));

        for (k, x) in part.filter.iter().enumerate() {
            let Some((left, test)) = parted(x) else { rows.push(Row { filter: Some(k), expr: x.clone(), ..Row::default() }); continue };
            if let Some(r) = at(&rows, &left, |r| r.filter.is_none()) { (rows[r].filter, rows[r].test) = (Some(k), test); continue }
            let (sum, expr) = read(&left);
            rows.push(Row { filter: Some(k), expr, sum, test, ..Row::default() });
        }
        for (k, x) in part.group.iter().enumerate() {
            match at(&rows, x, |r| r.group.is_none()) { Some(r) => rows[r].group = Some(k), None => rows.push(Row { group: Some(k), expr: x.clone(), ..Row::default() }) }
        }
        // the order is one for the whole union, its first part shows it
        for (k, x) in self.order.iter().enumerate() {
            let named = rows.iter().position(|r| r.field.is_some() && r.order.is_none() && same(&r.name, &x.on));
            match named.or_else(|| at(&rows, &x.on, |r| r.order.is_none())) { Some(r) => rows[r].order = Some(k), None => { let (sum, expr) = read(&x.on); rows.push(Row { order: Some(k), expr, sum, ..Row::default() }) } }
        }
        rows
    }
    /// Another expression or another sum in a line: everything that spoke of the old one speaks of the new one.
    pub fn set_row(&mut self, p: usize, r: &Row, expr: &str, sum: Option<Sum>) -> R<()> {
        let expr = whole(expr)?;
        let bare = r.filter.is_some() && r.test.is_empty() && r.field.is_none();
        if bare { if let Some(f) = r.filter { self.parts[p].filter[f] = expr } return Ok(()) }
        let (old, new) = (wrapped(r.sum, &r.expr), wrapped(sum, &expr));
        self.grouped(p, |q| {
            let part = &mut q.parts[p];
            if let Some(k) = r.field { if part.fields.len() <= k { part.fields.resize(k + 1, "NULL".into()) } part.fields[k] = new.clone() }
            if let Some(k) = r.filter { part.filter[k] = format!("{new} {}", r.test) }
            if let (Some(k), None) = (r.group, r.field) { if sum.is_none() { part.group[k] = new.clone() } else { part.group.remove(k); } }
            if let Some(o) = r.order.and_then(|k| q.order.get_mut(k)) { if same(&o.on, &old) { o.on = new } }
        });
        Ok(())
    }
    /// The condition of a line; an empty one goes.
    pub fn set_test(&mut self, p: usize, r: &Row, typed: &str) -> R<()> {
        let test = test_of(typed);
        let left = wrapped(r.sum, &r.expr);
        let filter = &mut self.parts[p].filter;
        if test.is_empty() { if let Some(k) = r.filter { filter.remove(k); } return Ok(()) }
        let new = whole(&format!("{left} {test}"))?;
        if parted(&new).is_none() { return Err(t!("Не понято: «{x}»", x = typed)) }
        match r.filter { Some(k) => filter[k] = new, None => filter.push(new) }
        Ok(())
    }
    /// A condition that belongs to no column.
    pub fn add_test(&mut self, p: usize, x: &str) -> R<()> { let x = whole(x)?; self.parts[p].filter.push(x); Ok(()) }
    pub fn set_way(&mut self, r: &Row, way: Option<Way>) {
        match (r.order, way) {
            (Some(k), Some(w)) => self.order[k].way = w,
            (Some(k), None) => { self.order.remove(k); }
            (None, Some(way)) => self.order.push(Sort { on: if r.name.is_empty() || r.name == "*" { wrapped(r.sum, &r.expr) } else { r.name.clone() }, way }),
            (None, None) => {}
        }
    }
    /// The line goes with all it says.
    pub fn remove_row(&mut self, p: usize, r: &Row) {
        if let Some(k) = r.field { return self.remove_field(k) }
        if let Some(k) = r.filter { self.parts[p].filter.remove(k); }
        if let Some(k) = r.group { self.parts[p].group.remove(k); }
        if let Some(k) = r.order { self.order.remove(k); }
    }
    /// Changes columns of a part and keeps `СГРУППИРОВАТЬ ПО` true: beside a sum every other field is grouped by.
    fn grouped(&mut self, p: usize, f: impl FnOnce(&mut Query)) {
        fn look(q: &Query, p: usize) -> (Vec<String>, bool) { let v = &q.parts[p].fields; (v.iter().filter(|x| plain(x)).cloned().collect(), v.iter().any(|x| full::summed(x))) }
        let (old, summed) = look(self, p);
        f(self);
        let (new, sums) = look(self, p);
        let part = &mut self.parts[p];
        if !part.sets.is_empty() || part.group.is_empty() && !sums { return }

        if sums && !summed { new.iter().for_each(|x| if !part.group.iter().any(|g| same(g, x)) { part.group.push(x.clone()) }); return }
        let gone: Vec<&String> = old.iter().filter(|x| !new.iter().any(|y| same(x, y))).collect();
        let come: Vec<&String> = new.iter().filter(|x| !old.iter().any(|y| same(x, y))).collect();
        let place = gone.first().and_then(|x| part.group.iter().position(|g| same(g, x))).unwrap_or(part.group.len());
        part.group.retain(|g| !gone.iter().any(|x| same(g, x)));
        let place = if come.len() == 1 { place.min(part.group.len()) } else { part.group.len() };
        for (k, x) in come.into_iter().filter(|x| !part.group.iter().any(|g| same(g, x))).cloned().collect::<Vec<_>>().into_iter().enumerate() { part.group.insert(place + k, x) }
        // the last sum has gone: what was grouped for it alone is not grouped any more
        if summed && !sums && part.group.iter().all(|g| new.iter().any(|x| same(g, x))) { part.group.clear() }
    }

    // ---- tables

    /// Every text of the part and, where there is one part, those of the whole query.
    fn each(&mut self, p: usize, f: &mut dyn FnMut(&mut String)) {
        let one = self.parts.len() == 1;
        let part = &mut self.parts[p];
        part.fields.iter_mut().chain(&mut part.filter).chain(&mut part.group).chain(std::iter::once(&mut part.sets)).chain(part.links.iter_mut().map(|l| &mut l.on)).for_each(&mut *f);
        if one { self.order.iter_mut().map(|s| &mut s.on).chain(&mut self.sums).chain(&mut self.by).chain(&mut self.index).for_each(f) }
    }
    /// A table with a free alias.
    pub fn add_source(&mut self, p: usize, table: Table) -> usize {
        let want = match &table { Table::Named { name, .. } => full::alias_of(name), Table::Temp { name } => name.clone(), Table::Inner { .. } => "ВложенныйЗапрос".into() };
        let part = &mut self.parts[p];
        let alias = (0..).map(|n| if n == 0 { want.clone() } else { format!("{want}{n}") }).find(|n| part.source(n).is_none()).unwrap_or(want);
        part.sources.push(Source { table, alias });
        part.sources.len() - 1
    }
    pub fn rename_source(&mut self, p: usize, s: usize, x: &str) -> R<()> {
        let new = name(x)?;
        if self.parts[p].source(&new).is_some_and(|k| k != s) { return Err(t!("Имя «{name}» уже есть", name = new)) }
        let was = std::mem::replace(&mut self.parts[p].sources[s].alias, new.clone()).to_lowercase();
        if !was.is_empty() { self.each(p, &mut |x| *x = renamed(x, &was, &new)) }
        Ok(())
    }
    /// Without a table go all expressions that name it.
    pub fn remove_source(&mut self, p: usize, s: usize) {
        let a = self.parts[p].sources[s].alias.clone();
        if !a.is_empty() { while let Some(k) = self.parts[p].fields.iter().position(|x| uses(x, &a)) { if self.parts.len() == 1 { self.remove_field(k) } else { self.grouped(p, |q| q.parts[p].fields[k] = "NULL".into()) } } }
        if !a.is_empty() && self.parts.len() == 1 { self.order.retain(|o| !uses(&o.on, &a)) }
        let part = &mut self.parts[p];
        if !a.is_empty() { part.filter.retain(|x| !uses(x, &a)); part.group.retain(|x| !uses(x, &a)); part.links.retain(|l| !uses(&l.on, &a)) }
        part.links.retain(|l| l.from != s && l.to != s);
        part.links.iter_mut().for_each(|l| { l.from -= (l.from > s) as usize; l.to -= (l.to > s) as usize });
        part.sources.remove(s);
    }
    /// One more `ВЫБРАТЬ` under `ОБЪЕДИНИТЬ ВСЕ`.
    pub fn add_part(&mut self) -> usize { let fields = vec!["NULL".to_string(); self.names.len()]; self.parts.push(Part { all: true, fields, ..Part::default() }); self.parts.len() - 1 }
    pub fn remove_part(&mut self, p: usize) {
        if self.parts.len() < 2 { return }
        self.parts.remove(p);
        self.parts[0].all = true;
    }
}

impl Part {
    fn of(o: &full::Op) -> Part {
        let s = o.sources.borrow();
        let place = |x: &Rc<full::Source>| s.iter().position(|y| Rc::ptr_eq(x, y)).unwrap_or(0);
        let links = s.iter().enumerate().flat_map(|(from, x)| x.joins.borrow().iter().map(|j| Link { from, to: place(&j.to), kind: Join::of(&j.kind.borrow()), on: j.on.borrow().clone() }).collect::<Vec<_>>()).collect();
        let sources = s.iter().map(|x| Source { alias: x.alias.borrow().clone(), table: match &*x.table.borrow() { full::Table::Named(n, p) => Table::Named { name: n.clone(), params: p.clone() }, full::Table::Temp(n) => Table::Temp { name: n.clone() }, full::Table::Inner(q) => Table::Inner { query: Box::new(Query::of(q)) } } }).collect();
        Part { distinct: o.distinct.get(), top: o.top.get(), all: o.all.get(), fields: o.fields.borrow().clone(), sources, links, filter: o.filter.borrow().clone(), group: o.group.borrow().clone(), sets: o.sets.borrow().clone() }
    }
    fn full(&self) -> full::Op {
        let table = |t: &Table| match t { Table::Named { name, params } => full::Table::Named(name.clone(), params.clone()), Table::Temp { name } => full::Table::Temp(name.clone()), Table::Inner { query } => full::Table::Inner(Rc::new(query.full())) };
        let sources: Vec<Rc<full::Source>> = self.sources.iter().map(|s| Rc::new(full::Source { table: table(&s.table).into(), alias: s.alias.clone().into(), joins: Default::default() })).collect();
        for l in &self.links { sources[l.from].joins.borrow_mut().push(Rc::new(full::Join { to: sources[l.to].clone(), kind: l.kind.word().into(), on: l.on.clone().into() })) }
        full::Op { distinct: self.distinct.into(), top: self.top.into(), all: self.all.into(), fields: self.fields.clone().into(), sources: sources.into(), filter: self.filter.clone().into(), group: self.group.clone().into(), sets: self.sets.clone().into() }
    }
    pub fn source(&self, alias: &str) -> Option<usize> { self.sources.iter().position(|s| s.alias.to_lowercase() == alias.to_lowercase()) }
    fn parent(&self, s: usize) -> Option<usize> { self.links.iter().find(|l| l.to == s).map(|l| l.from) }
    /// The first table of the chain of joins that this one stands in.
    fn root(&self, mut s: usize) -> usize { for _ in 0..self.sources.len() { match self.parent(s) { Some(p) => s = p, None => break } } s }
    /// Joins two tables; a condition between tables that are joined already is added to the one they have.
    pub fn link(&mut self, from: usize, to: usize, on: &str) -> R<usize> {
        let on = whole(on)?;
        if from == to { return Err(t!("Таблицу нельзя соединить с самой собой").into()) }
        if let Some(k) = self.links.iter().position(|l| (l.from, l.to) == (from, to) || (l.to, l.from) == (from, to)) { let l = &mut self.links[k]; l.on = format!("{}\nИ {}", joined(&l.on), joined(&on)); return Ok(k) }
        if self.root(from) == self.root(to) { return Err(t!("Эти таблицы уже соединены через другие").into()) }
        // one that already hangs on another table becomes the left side
        let (from, to, kind) = if self.parent(to).is_none() { (from, to, Join::Left) } else if self.parent(from).is_none() { (to, from, Join::Left.turned()) } else { return Err(t!("Обе таблицы уже присоединены к другим").into()) };
        self.links.push(Link { from, to, kind, on });
        Ok(self.links.len() - 1)
    }
    /// Fields that expressions of the part take from a table: all that is known of a temporary one from another place.
    pub fn used(&self, s: usize) -> Vec<String> {
        let alias = self.sources[s].alias.to_lowercase();
        let mut v: Vec<String> = vec![];
        for x in self.fields.iter().chain(&self.filter).chain(&self.group).chain(self.links.iter().map(|l| &l.on)) {
            let c: Vec<char> = x.chars().collect();
            let t = words(&c).unwrap_or_default();
            for w in t.windows(3).filter(|w| w[1].low == "." && w[2].what == What::Word && c[w[0].from..w[0].to].iter().collect::<String>().to_lowercase() == alias) {
                let n: String = c[w[2].from..w[2].to].iter().collect();
                if !v.iter().any(|x| x.to_lowercase() == n.to_lowercase()) { v.push(n) }
            }
        }
        v
    }
}
/// A condition with `ИЛИ` stands in parentheses beside another one.
fn joined(x: &str) -> String { if has(x, true, |t, k| t[k].low == "или") { format!("({})", block(x, 0)) } else { x.into() } }
