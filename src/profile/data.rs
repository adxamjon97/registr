//! What a measurement has found: sums, a tree for a flame graph, repeated queries, lines; the file of it, a comparison of two, `lcov`.
//!
//! The file is JSON: `{"format": "registr-profile", "version": 1, "made": date, "wall": time, "names": [text…], "tree": [[kind, name, parent, times, own]…], "repeats": [{…}…], "modules": [{"module", "file", "lines": [[line, times, own, all, db]…]}…]}`.
//! A kind is 0 for a method, 1 for a query, 2 for a command of the database; a name is its number in `names`, a parent is its number in `tree` and stands before its children, -1 for none. All times are in nanoseconds.
use crate::mcp::{obj, J};
use rust_decimal::prelude::ToPrimitive;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;

/// Grows when an older program cannot read the file.
pub const VERSION: u64 = 1;
const FORMAT: &str = "registr-profile";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Kind { #[default] Method, Query, Sql }
/// A branch of the tree of calls: all calls that came the same way. `own`: without its branches.
#[derive(Debug, Clone, PartialEq)]
pub struct Node { pub kind: Kind, pub name: Arc<str>, pub parent: Option<usize>, pub times: u64, pub own: u64 }
/// The whole of a branch, and how much of it the database took.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Branch { pub all: u64, pub db: u64 }
/// One query that was run many times within one call of a method, from one line. `text` is empty when the texts differ. `calls`: calls of the method where it was so, `times`: runs in all of them, `most`: in one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Repeat { pub module: String, pub method: String, pub line: u32, pub text: String, pub calls: u64, pub times: u64, pub most: u64, pub time: u64 }
/// A line that can run. `own`: the line itself with its queries, `all`: with the methods it calls, but without the lines inside of a loop or a condition; `db`: how much of `all` the database took.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Line { pub line: u32, pub times: u64, pub own: u64, pub all: u64, pub db: u64 }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lines { pub module: String, pub file: String, pub lines: Vec<Line> }
/// A method, a query or a command from everywhere it was called. `own`: without methods it calls, with its queries; `all`: with them; `db`: how much of `all` the database took.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row { pub kind: Kind, pub name: Arc<str>, pub times: u64, pub own: u64, pub all: u64, pub db: u64 }
/// Lines that can run, and those that did.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Share { pub lines: usize, pub run: usize }
impl Share { /** Of a hundred. */ pub fn percent(&self) -> f64 { if self.lines == 0 { 0.0 } else { self.run as f64 * 100.0 / self.lines as f64 } } }
/// The same in two measurements; what one of them has not is empty there.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change { pub kind: Kind, pub name: Arc<str>, pub before: Row, pub after: Row }
impl Change { /** How much longer it takes itself now, in nanoseconds. */ pub fn longer(&self) -> i64 { self.after.own as i64 - self.before.own as i64 } }

/// A measurement. `wall`: from its start to its end; `nodes`: a parent stands before its children; `modules`: those whose code was called.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Data { pub made: String, pub wall: u64, pub nodes: Vec<Node>, pub repeats: Vec<Repeat>, pub modules: Vec<Lines> }

fn ms(ns: u64) -> String { format!("{:.3}", ns as f64 / 1e6) }

impl Data {
    /// For each node its whole branch: the width in a flame graph.
    pub fn branches(&self) -> Vec<Branch> {
        let mut all: Vec<_> = self.nodes.iter().map(|n| Branch { all: n.own, db: if n.kind == Kind::Sql { n.own } else { 0 } }).collect();
        for k in (0..all.len()).rev() { if let Some(p) = self.nodes[k].parent { let b = all[k]; (all[p].all, all[p].db) = (all[p].all.saturating_add(b.all), all[p].db.saturating_add(b.db)) } }
        all
    }
    /// All that was measured, all threads together.
    pub fn total(&self) -> Branch {
        self.nodes.iter().fold(Branch::default(), |s, n| Branch { all: s.all.saturating_add(n.own), db: s.db.saturating_add(if n.kind == Kind::Sql { n.own } else { 0 }) })
    }
    /// Sums by names, the longest first.
    pub fn rows(&self, kind: Kind) -> Vec<Row> {
        let branches = self.branches();
        let mut at: HashMap<&str, usize> = HashMap::new();
        let mut out: Vec<Row> = vec![];
        let place: Vec<Option<usize>> = self.nodes.iter().map(|n| (n.kind == kind).then(|| *at.entry(&n.name).or_insert_with(|| { out.push(Row { kind, name: n.name.clone(), ..Row::default() }); out.len() - 1 }))).collect();
        for (k, n) in self.nodes.iter().enumerate() {
            if let Some(r) = place[k] {
                out[r].times = out[r].times.saturating_add(n.times);
                // in a recursion the outer call has the time of the inner ones
                if !self.above(k).any(|p| place[p] == Some(r)) { (out[r].all, out[r].db) = (out[r].all.saturating_add(branches[k].all), out[r].db.saturating_add(branches[k].db)) }
            }
            // the time of a query belongs to the method that has asked it, too
            let method = |k: &usize| self.nodes[*k].kind == Kind::Method;
            let mut to = std::iter::once(k).chain(self.above(k));
            let mut last = None;
            while let Some(p) = to.next() {
                if let Some(r) = place[p].filter(|r| last != Some(*r)) { out[r].own = out[r].own.saturating_add(n.own); last = Some(r) }
                if method(&p) { break }
            }
        }
        out.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.name.cmp(&b.name)));
        out
    }
    /// The way up from a node.
    fn above(&self, k: usize) -> impl Iterator<Item = usize> + '_ { std::iter::successors(self.nodes[k].parent, |p| self.nodes[*p].parent) }
    /// How much of the modules that were called did run.
    pub fn coverage(&self) -> Share { self.modules.iter().map(Lines::coverage).fold(Share::default(), |a, b| Share { lines: a.lines + b.lines, run: a.run + b.run }) }
    /// The lines of a module by its name.
    pub fn module(&self, name: &str) -> Option<&Lines> { self.modules.iter().find(|m| m.module == name) }

    /// The text for a person.
    pub fn report(&self) -> String {
        let mut out = String::new();
        for (kind, title) in [(Kind::Method, "Процедуры и функции"), (Kind::Query, "Запросы"), (Kind::Sql, "Команды СУБД")] {
            let v = self.rows(kind);
            let _ = writeln!(out, "{title}: {}, вызовов {}, {} мс\nчистое, мс\tполное, мс\tвызовов\tчто", v.len(), v.iter().map(|x| x.times).sum::<u64>(), ms(v.iter().map(|x| x.own).sum()));
            for r in v { let _ = writeln!(out, "{}\t{}\t{}\t{}", ms(r.own), ms(r.all), r.times, r.name); }
            out.push('\n');
        }

        let t = self.total();
        let _ = writeln!(out, "Всего: {} мс, из них СУБД {} мс\n", ms(t.all), ms(t.db));
        if !self.repeats.is_empty() {
            let _ = writeln!(out, "Повторы запросов в одном вызове метода: {}\nвсего, мс\tраз\tнаибольшее за вызов\tвызовов\tгде\tчто", self.repeats.len());
            for r in &self.repeats { let _ = writeln!(out, "{}\t{}\t{}\t{}\t{}:{}\t{}", ms(r.time), r.times, r.most, r.calls, r.method, r.line, if r.text.is_empty() { "(тексты разные)" } else { &r.text }); }
            out.push('\n');
        }
        let mut lines: Vec<_> = self.modules.iter().flat_map(|m| m.lines.iter().filter(|l| l.times > 0).map(move |l| (m, l))).collect();
        if lines.is_empty() { return out }
        lines.sort_by(|a, b| b.1.all.cmp(&a.1.all).then_with(|| (&a.0.module, a.1.line).cmp(&(&b.0.module, b.1.line))));
        let _ = writeln!(out, "Строки, самые долгие\nчистое, мс\tполное, мс\tСУБД, мс\tраз\tгде");
        for (m, l) in lines.iter().take(50) { let _ = writeln!(out, "{}\t{}\t{}\t{}\t{}:{}", ms(l.own), ms(l.all), ms(l.db), l.times, m.module, l.line); }
        let c = self.coverage();
        let _ = writeln!(out, "\nВыполнено строк в вызванных модулях: {} из {}, {:.1} %", c.run, c.lines, c.percent());
        for m in &self.modules { let c = m.coverage(); let _ = writeln!(out, "{:.1} %\t{} из {}\t{}", c.percent(), c.run, c.lines, m.module); }
        out
    }
    /// The coverage as `lcov` and `genhtml` read it.
    pub fn lcov(&self) -> String {
        let mut out = String::new();
        for m in self.modules.iter().filter(|m| !m.lines.is_empty()) {
            // readers of this format know only one kind of slash
            let _ = writeln!(out, "TN:\nSF:{}", if m.file.is_empty() { m.module.clone() } else { m.file.replace('\\', "/") });
            for l in &m.lines { let _ = writeln!(out, "DA:{},{}", l.line, l.times); }
            let c = m.coverage();
            let _ = writeln!(out, "LF:{}\nLH:{}\nend_of_record", c.lines, c.run);
        }
        out
    }
    /// What has changed since `self`, the greatest difference first.
    pub fn compare(&self, after: &Data, kind: Kind) -> Vec<Change> {
        let mut out: Vec<_> = self.rows(kind).into_iter().map(|r| Change { kind, name: r.name.clone(), before: r, after: Row::default() }).collect();
        let at: HashMap<_, _> = out.iter().enumerate().map(|(k, c)| (c.name.clone(), k)).collect();
        for r in after.rows(kind) { match at.get(&r.name) { Some(k) => out[*k].after = r, None => out.push(Change { kind, name: r.name.clone(), before: Row::default(), after: r }) } }
        out.sort_by(|a, b| b.longer().abs().cmp(&a.longer().abs()).then_with(|| a.name.cmp(&b.name)));
        out
    }

    // ---- the file
    pub fn to_json(&self) -> String {
        let num = |n: u64| J::Num(n.into());
        let (mut names, mut at): (Vec<J>, HashMap<&str, usize>) = Default::default();
        let tree = self.nodes.iter().map(|n| {
            let name = *at.entry(&n.name).or_insert_with(|| { names.push((&*n.name).into()); names.len() - 1 });
            J::Arr(vec![num(n.kind as u64), name.into(), n.parent.map_or(J::Num((-1).into()), J::from), num(n.times), num(n.own)])
        }).collect::<Vec<_>>();
        let repeats = self.repeats.iter().map(|r| obj([("module", (&*r.module).into()), ("method", (&*r.method).into()), ("line", num(r.line.into())), ("text", (&*r.text).into()), ("calls", num(r.calls)), ("times", num(r.times)), ("most", num(r.most)), ("time", num(r.time))])).collect::<Vec<_>>();
        let modules = self.modules.iter().map(|m| {
            let lines = m.lines.iter().map(|l| J::Arr([l.line.into(), l.times, l.own, l.all, l.db].map(num).into())).collect::<Vec<_>>();
            obj([("module", (&*m.module).into()), ("file", (&*m.file).into()), ("lines", lines.into())])
        }).collect::<Vec<_>>();
        obj([("format", FORMAT.into()), ("version", num(VERSION)), ("made", (&*self.made).into()), ("wall", num(self.wall)), ("names", names.into()), ("tree", tree.into()), ("repeats", repeats.into()), ("modules", modules.into())]).write()
    }
    pub fn from_json(t: &str) -> Result<Data, String> {
        let j = J::read(t)?;
        if j.get("format").and_then(J::str) != Some(FORMAT) { return Err("это не файл замера Registr".into()) }
        let version = number(j.get("version"))?;
        if version > VERSION { return Err(format!("версия файла замера {version}, а эта программа читает до {VERSION}")) }
        let names = list(&j, "names")?.iter().map(|n| n.str().map(Arc::from).ok_or_else(broken)).collect::<Result<Vec<Arc<str>>, _>>()?;
        let mut nodes: Vec<Node> = vec![];
        for n in list(&j, "tree")? {
            let J::Arr(n) = n else { return Err(broken()) };
            let kind = match number(n.first())? { 0 => Kind::Method, 1 => Kind::Query, 2 => Kind::Sql, _ => return Err(broken()) };
            let parent = match n.get(2) { Some(J::Num(p)) if p.is_sign_negative() => None, p => Some(number(p)? as usize).filter(|p| *p < nodes.len()).ok_or_else(broken)?.into() };
            nodes.push(Node { kind, name: names.get(number(n.get(1))? as usize).cloned().ok_or_else(broken)?, parent, times: number(n.get(3))?, own: number(n.get(4))? });
        }
        let line = |n: Option<&J>| number(n).and_then(|n| u32::try_from(n).map_err(|_| broken()));
        let repeats = list(&j, "repeats")?.iter().map(|r| Ok(Repeat { module: text(r, "module")?, method: text(r, "method")?, line: line(r.get("line"))?, text: text(r, "text")?, calls: number(r.get("calls"))?, times: number(r.get("times"))?, most: number(r.get("most"))?, time: number(r.get("time"))? })).collect::<Result<_, String>>()?;
        let one = |l: &J| if let J::Arr(l) = l { Ok(Line { line: line(l.first())?, times: number(l.get(1))?, own: number(l.get(2))?, all: number(l.get(3))?, db: number(l.get(4))? }) } else { Err(broken()) };
        let modules = list(&j, "modules")?.iter().map(|m| Ok(Lines { module: text(m, "module")?, file: text(m, "file")?, lines: list(m, "lines")?.iter().map(one).collect::<Result<_, String>>()? })).collect::<Result<_, String>>()?;
        Ok(Data { made: text(&j, "made")?, wall: number(j.get("wall"))?, nodes, repeats, modules })
    }
    pub fn load(file: &Path) -> Result<Data, String> { std::fs::read_to_string(file).map_err(|x| x.to_string()).and_then(|t| Data::from_json(&t)).map_err(|x| format!("{}: {x}", file.display())) }
    /// `.json`: the file that `load` reads, another name: the report.
    pub fn save(&self, file: &Path) -> Result<(), String> {
        let json = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
        std::fs::write(file, if json { self.to_json() } else { self.report() }).map_err(|x| format!("{}: {x}", file.display()))
    }
}
impl Lines { pub fn coverage(&self) -> Share { Share { lines: self.lines.len(), run: self.lines.iter().filter(|l| l.times > 0).count() } } }
fn broken() -> String { "файл замера поврежден".into() }
fn number(j: Option<&J>) -> Result<u64, String> { if let Some(J::Num(n)) = j { n.to_u64().ok_or_else(broken) } else { Err(broken()) } }
fn list<'a>(j: &'a J, name: &str) -> Result<&'a [J], String> { if let Some(J::Arr(v)) = j.get(name) { Ok(v) } else { Err(broken()) } }
fn text(j: &J, name: &str) -> Result<String, String> { j.get(name).and_then(J::str).map(Into::into).ok_or_else(broken) }

/// Two measurements side by side, a text for a person.
pub fn comparison(a: &Data, b: &Data) -> String {
    fn signed(ns: i64) -> String { format!("{}{}", match ns { 0 => "", 1.. => "+", _ => "-" }, ms(ns.unsigned_abs())) }
    let (x, y) = (a.total(), b.total());
    let part = if x.all == 0 { String::new() } else { format!(", {:+.0} %", (y.all as f64 / x.all as f64 - 1.0) * 100.0) };
    let mut out = format!("Всего: {} мс, стало {} мс{part}\nСУБД: {} мс, стало {} мс\n", ms(x.all), ms(y.all), ms(x.db), ms(y.db));
    for (kind, title) in [(Kind::Method, "Процедуры и функции"), (Kind::Query, "Запросы"), (Kind::Sql, "Команды СУБД")] {
        let v = a.compare(b, kind);
        if v.is_empty() { continue }
        let _ = writeln!(out, "\n{title}\nвызовов было\tстало\tчистое было, мс\tстало, мс\tразница, мс\tполное было, мс\tстало, мс\tчто");
        for c in v { let _ = writeln!(out, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", c.before.times, c.after.times, ms(c.before.own), ms(c.after.own), signed(c.longer()), ms(c.before.all), ms(c.after.all), c.name); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(kind: Kind, name: &str, parent: Option<usize>, times: u64, own: u64) -> Node { Node { kind, name: name.into(), parent, times, own: own * 1_000_000 } }
    #[test]
    fn a_report_says_what_was_long() {
        let d = Data { nodes: vec![node(Kind::Method, "М.А", None, 2, 5), node(Kind::Method, "М.Б", Some(0), 1, 4), node(Kind::Query, "ВЫБРАТЬ 1", Some(1), 1, 1), node(Kind::Sql, "SELECT 1", Some(2), 1, 2)], ..Data::default() };
        let t = d.report();
        assert!(t.contains("Процедуры и функции: 2, вызовов 3, 12.000 мс\n") && t.find("7.000\t7.000\t1\tМ.Б") < t.find("5.000\t12.000\t2\tМ.А"), "{t}");
        assert!(t.contains("3.000\t3.000\t1\tВЫБРАТЬ 1") && t.contains("Всего: 12.000 мс, из них СУБД 2.000 мс"), "{t}");
    }
    #[test]
    fn a_recursion_is_not_counted_twice() {
        let d = Data { nodes: vec![node(Kind::Method, "М.Ф", None, 1, 1), node(Kind::Method, "М.Ф", Some(0), 2, 3)], ..Data::default() };
        let r = &d.rows(Kind::Method)[0];
        assert_eq!((r.times, r.own, r.all), (3, 4_000_000, 4_000_000));
    }
    #[test]
    fn a_damaged_file_is_an_error() {
        for t in ["", "{}", "[1]", r#"{"format":"registr-profile","version":2}"#, r#"{"format":"registr-profile","version":1,"made":"","wall":0,"names":["a"],"tree":[[0,0,0,1,1]],"repeats":[],"modules":[]}"#, r#"{"format":"registr-profile","version":1,"made":"","wall":0,"names":[],"tree":[[0,0,-1,1,1]],"repeats":[],"modules":[]}"#] { assert!(Data::from_json(t).is_err(), "{t}") }
    }
}
