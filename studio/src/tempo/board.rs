//! A measurement made ready for the eye: rows of its tables, bars of the flame, what stands beside the lines of code. It is counted in a thread of its own.
use crate::crash::sum;
use crate::project::Text;
use crate::shape::Shape;
use registr::parser::{parse_module, stop_lines};
use registr::profile::{Branch, Data, Kind, Line, Lines, Repeat, Share};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;

/// Where a row leads: a method, or a line when it is not 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place { pub module: String, pub method: String, pub line: u32 }

/// A row of a table. `name`: a word of the window or a name of the code; `more`: the code of a line; `full`: what a hint says. `db`: how much of the time is the database.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item { pub name: String, pub more: String, pub full: String, pub times: u64, pub own: u64, pub all: u64, pub db: u64, pub base: bool, pub place: Option<Place> }

/// A bar of the flame. The first one is everything, its item is nobody's.
#[derive(Clone, Debug, Default)]
pub struct Bar { pub item: usize, pub up: usize, pub kids: Vec<usize>, pub times: u64, pub own: u64, pub all: u64 }

/// What stands beside a line. `run`: `None` where nothing can run; `hot`: much of the whole time is here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side { pub run: Option<bool>, pub times: u64, pub all: u64, pub hot: bool }
/// Lines of one module from the first; `text`: the mark of the text they are of.
pub struct Beside { pub module: String, /** Bytes of the text. */ pub long: usize, text: u64, pub sides: Vec<Side> }
impl Beside { pub fn fits(&self, text: &str) -> bool { sum(text) == self.text } }

/// The same method in two measurements.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Both { pub name: String, pub full: String, pub times: (u64, u64), pub own: (u64, u64) }

pub struct Board { pub data: Data, pub total: Branch, pub commands: u64, pub share: Share, pub methods: Vec<Item>, pub lines: Vec<Item>, pub queries: Vec<Item>, pub bars: Vec<Bar>, /** Items of the bars, the methods in the order they came. */ pub parts: Vec<Item>, pub beside: Vec<Beside>, /** The longest that was called from outside. */ pub name: String }

/// `Документ.Продажа.ObjectModule` is «Продажа», a form adds its own name.
pub fn short(module: &str) -> String {
    let parts: Vec<&str> = module.split('.').collect();
    match parts[..] { [_, own, "Форма" | "Command", x, ..] => format!("{own}.{x}"), [_, own, "ManagerModule"] => format!("{own}.Менеджер"), [_, own, ..] => own.into(), _ => module.into() }
}
fn short_method(full: &str) -> String { full.rsplit_once('.').map_or_else(|| full.into(), |(m, f)| format!("{}.{f}", short(m))) }

/// What the platform does in the base by itself, by the command and its table.
fn work(sql: &str) -> &'static str {
    let word = sql.split_whitespace().next().unwrap_or("").to_uppercase();
    if matches!(&*word, "BEGIN" | "COMMIT" | "ROLLBACK" | "SAVEPOINT" | "RELEASE") { return words!("Транзакции") }
    let reads = word == "SELECT";
    if !reads && !matches!(&*word, "INSERT" | "UPDATE" | "DELETE") { return words!("Служебные команды") }

    let from = if reads { sql.find(" FROM ").unwrap_or(sql.len()) } else { 0 };
    let table = sql[from..].split('"').nth(1).unwrap_or("");
    let register = ["Регистр", "Последовательность"].iter().any(|w| table.starts_with(w));
    match (register, reads) {
        _ if table.is_empty() || table.starts_with('_') => words!("Служебные команды"),
        (true, true) => words!("Движения: чтение"),
        (true, false) => words!("Движения: запись"),
        (false, true) => words!("Объекты: чтение"),
        (false, false) => words!("Объекты: запись"),
    }
}

impl Board {
    /// A line with so much of the whole time is marked.
    const HOT: u64 = 10;
    /// So long are texts in a row: nobody sees more, and to lay them out takes time.
    const LONG: usize = 300;

    pub fn new(data: Data) -> Self {
        let mut b = Self { total: data.total(), commands: data.nodes.iter().filter(|n| n.kind == Kind::Sql).map(|n| n.times).sum(), share: data.coverage(), methods: vec![], lines: vec![], queries: vec![], bars: vec![Bar { item: usize::MAX, ..Bar::default() }], parts: vec![], beside: vec![], name: String::new(), data };
        b.grow();
        b.asked();
        b.read();

        b.methods = b.parts.clone();
        for v in [&mut b.methods, &mut b.lines, &mut b.queries] { v.sort_by(|a, b| (Reverse(a.own), &a.name).cmp(&(Reverse(b.own), &b.name))) }
        let first = b.bars[0].kids.iter().filter(|k| b.parts[b.bars[**k].item].place.is_some()).max_by_key(|k| b.bars[**k].all);
        b.name = first.map(|k| b.parts[b.bars[*k].item].name.clone()).unwrap_or_default();
        b
    }

    /// Bars and their items. A query is a part of the method that asks it; what the platform asks by itself stands apart.
    fn grow(&mut self) {
        let (mut items, mut places): (HashMap<String, usize>, HashMap<(usize, usize), usize>) = Default::default();
        // the bar of a node, and whether it is inside of a query
        let mut at: Vec<(usize, bool)> = Vec::with_capacity(self.data.nodes.len());
        for n in &self.data.nodes {
            let (up, asked) = n.parent.map_or((0, false), |p| at[p]);
            let own = match n.kind {
                Kind::Method => Some((n.name.to_string(), true)),
                Kind::Query if up == 0 => Some((words!("Запросы платформы").to_string(), false)),
                Kind::Sql if !asked => Some((work(&n.name).to_string(), false)),
                _ => None,
            };
            let bar = own.as_ref().map_or(up, |(name, code)| {
                let item = *items.entry(name.clone()).or_insert_with(|| {
                    let place = name.rsplit_once('.').filter(|_| *code).map(|(m, f)| Place { module: m.into(), method: f.into(), line: 0 });
                    self.parts.push(Item { name: if *code { short_method(name) } else { name.clone() }, full: name.clone(), base: !code, place, ..Item::default() });
                    self.parts.len() - 1
                });
                let bars = &mut self.bars;
                *places.entry((up, item)).or_insert_with(|| { let k = bars.len(); bars.push(Bar { item, up, ..Bar::default() }); bars[up].kids.push(k); k })
            });
            at.push((bar, asked || n.kind == Kind::Query));
            self.bars[bar].own += n.own;
            if own.is_some() { self.bars[bar].times += n.times }
            if let Some(i) = self.parts.get_mut(self.bars[bar].item) { if own.is_some() { i.times += n.times } i.own += n.own; if n.kind == Kind::Sql { i.db += n.own } }
        }

        for k in (0..self.bars.len()).rev() {
            self.bars[k].all += self.bars[k].own;
            if k > 0 { let (up, all) = (self.bars[k].up, self.bars[k].all); self.bars[up].all += all }
        }
        for k in 1..self.bars.len() {
            // in a recursion the outer call has the time of the inner ones
            let (item, mut up) = (self.bars[k].item, self.bars[k].up);
            while up > 0 && self.bars[up].item != item { up = self.bars[up].up }
            if up == 0 { self.parts[item].all += self.bars[k].all }
        }
    }

    /// Queries of the code; it is known in which method the most of each was asked.
    fn asked(&mut self) {
        let mut most: HashMap<&str, (u64, &str)> = HashMap::new();
        for n in self.data.nodes.iter().filter(|n| n.kind == Kind::Query) {
            let Some(p) = n.parent.map(|p| &self.data.nodes[p]).filter(|p| p.kind == Kind::Method) else { continue };
            let m = most.entry(&n.name).or_default();
            if m.1.is_empty() || m.0 < n.own { *m = (n.own, &p.name) }
        }
        self.queries = self.data.rows(Kind::Query).into_iter().map(|r| Item {
            name: r.name.chars().take(Self::LONG).collect(), full: r.name.to_string(), times: r.times, own: r.all, all: r.db, db: r.db,
            place: most.get(&*r.name).and_then(|m| m.1.rsplit_once('.')).map(|(m, f)| Place { module: m.into(), method: f.into(), line: 0 }), ..Item::default()
        }).collect();
    }

    /// Lines with their code, when the text on the disk is the one that was measured.
    fn read(&mut self) {
        for m in &self.data.modules {
            let text = Text::read(Path::new(&m.file)).map(|t| t.text).unwrap_or_default();
            let known = parse_module("", &text, &Default::default()).map(|p| stop_lines(&p)).unwrap_or_default();
            let same = m.lines.iter().all(|l| known.contains(&l.line));
            let code: Vec<&str> = if same { text.split('\n').collect() } else { vec![] };
            let line = |l: &Line| {
                let own = code.get(l.line as usize - 1).map_or("", |t| t.trim());
                Item { name: format!("{}, {}", short(&m.module), l.line), more: own.chars().take(Self::LONG).collect(), full: format!("{}, {}\n{own}", m.module, l.line), times: l.times, own: l.own, all: l.all, db: if l.db * 2 > l.all { l.own } else { 0 }, place: Some(Place { module: m.module.clone(), method: String::new(), line: l.line }), ..Item::default() }
            };
            self.lines.extend(m.lines.iter().filter(|l| l.times > 0 && l.line > 0).map(line));
            if same { self.beside.push(Beside { module: m.module.clone(), long: text.len(), text: sum(&text), sides: sides(m, &code, self.total.all / Self::HOT) }) }
        }
    }

    /// The day and the minute it was made: `27.12.2026` and `23:41`.
    pub fn made(&self) -> (String, String) {
        let t = &self.data.made;
        let day = t.get(..10).map(|d| d.split('-').rev().collect::<Vec<_>>().join(".")).unwrap_or_default();
        (day, t.get(11..16).unwrap_or("").into())
    }

    /// How much is saved about, when the same is asked by one query. Two digits are enough for a guess.
    pub fn saved(r: &Repeat) -> u64 {
        let ns = (r.time as u128 * r.times.saturating_sub(r.calls) as u128 / r.times.max(1) as u128) as u64;
        let step = 10u64.pow(ns.max(1).ilog10().saturating_sub(1));
        ns / step * step
    }

    /// Rows for a comparison, the longest first.
    pub fn against(&self, after: &Self) -> Vec<Both> {
        let mut v: Vec<Both> = self.parts.iter().map(|x| Both { name: x.name.clone(), full: x.full.clone(), times: (x.times, 0), own: (x.own, 0) }).collect();
        let at: HashMap<String, usize> = v.iter().enumerate().map(|(k, b)| (b.full.clone(), k)).collect();
        for x in &after.parts {
            match at.get(&x.full) { Some(k) => (v[*k].times.1, v[*k].own.1) = (x.times, x.own), None => v.push(Both { name: x.name.clone(), full: x.full.clone(), times: (0, x.times), own: (0, x.own) }) }
        }
        v.sort_by(|a, b| (Reverse(a.own.0.max(a.own.1)), &a.name).cmp(&(Reverse(b.own.0.max(b.own.1)), &b.name)));
        v
    }
}

/// Every line of a module: the end of a block is as its head, a line without a statement as the one above it.
fn sides(m: &Lines, code: &[&str], hot: u64) -> Vec<Side> {
    let mut out = vec![Side::default(); code.len()];
    for l in &m.lines { if let Some(s) = (l.line as usize).checked_sub(1).and_then(|n| out.get_mut(n)) { *s = Side { run: Some(l.times > 0), times: l.times, all: l.all, hot: l.times > 0 && l.all >= hot.max(1) } } }

    let shape = Shape::of(code);
    let mut ends = vec![];
    for b in shape.blocks().iter().filter(|b| b.end < code.len() && !code[b.head].trim_start().starts_with('#')) {
        if out[b.head].run.is_none() {
            let inside = &out[b.head + 1..=b.end];
            if inside.iter().all(|s| s.run.is_none()) { continue }
            // the head of a method
            if shape.around(b.head).all(|o| o.head == b.head || code[o.head].trim_start().starts_with('#')) { ends.push(b.end) }
            out[b.head].run = Some(inside.iter().any(|s| s.run == Some(true)));
        }
        out[b.end].run = out[b.end].run.or(out[b.head].run);
    }

    let mut above = None;
    for (n, s) in out.iter_mut().enumerate() {
        if s.run.is_none() { s.run = above }
        above = if ends.contains(&n) { None } else { s.run };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use registr::profile::Node;

    fn node(kind: Kind, name: &str, parent: Option<usize>, times: u64, own: u64) -> Node { Node { kind, name: name.into(), parent, times, own: own * 1_000_000 } }
    pub fn sample() -> Data {
        let (sale, goods) = ("Документ.Реализация.ObjectModule", "ОбщийМодуль.Торговля");
        Data {
            made: "2026-12-27T23:41:05".into(),
            nodes: vec![
                node(Kind::Method, &format!("{sale}.ПередЗаписью"), None, 1, 96),
                node(Kind::Method, &format!("{goods}.Остаток"), Some(0), 312, 0),
                node(Kind::Query, "ВЫБРАТЬ 1", Some(1), 312, 0),
                node(Kind::Sql, "SELECT 1", Some(2), 312, 1240),
                node(Kind::Method, &format!("{sale}.ОбработкаПроведения"), None, 1, 410),
                node(Kind::Sql, "INSERT INTO \"РегистрНакопления_Остатки\"(\"Период\") VALUES(?1)", Some(4), 6, 91),
            ],
            repeats: vec![Repeat { module: sale.into(), method: format!("{sale}.ПередЗаписью"), line: 45, text: "ВЫБРАТЬ 1".into(), calls: 1, times: 312, most: 312, time: 1_240_000_000 }],
            ..Data::default()
        }
    }

    #[test]
    fn rows_are_as_in_the_mockup() {
        let b = Board::new(sample());
        let seen: Vec<_> = b.methods.iter().map(|i| (&*i.name, i.times, i.own / 1_000_000, i.all / 1_000_000, i.db * 2 > i.own)).collect();
        assert_eq!(seen, [("Торговля.Остаток", 312, 1240, 1240, true), ("Реализация.ОбработкаПроведения", 1, 410, 501, false), ("Реализация.ПередЗаписью", 1, 96, 1336, false), ("Движения: запись", 6, 91, 91, true)]);
        assert_eq!((b.commands, b.total.all, b.bars[0].all, &*b.name), (318, 1_837_000_000, 1_837_000_000, "Реализация.ПередЗаписью"));
        assert_eq!(b.queries[0].place, Some(Place { module: "ОбщийМодуль.Торговля".into(), method: "Остаток".into(), line: 0 }));
        assert_eq!(b.made(), ("27.12.2026".into(), "23:41".into()));
        assert_eq!(Board::saved(&b.data.repeats[0]), 1_200_000_000);
    }
    #[test]
    fn a_recursion_is_counted_once() {
        let b = Board::new(Data { nodes: vec![node(Kind::Method, "М.Ф", None, 1, 1), node(Kind::Method, "М.Ф", Some(0), 2, 3)], ..Data::default() });
        assert_eq!((b.methods[0].times, b.methods[0].own, b.methods[0].all, b.bars.len()), (3, 4_000_000, 4_000_000, 3));
    }
    #[test]
    fn a_line_without_a_statement_is_as_its_block() {
        let code = ["#Область А", "Процедура П()", "\t// слово", "\tЕсли А Тогда", "\t\tБ();", "\tКонецЕсли;", "КонецПроцедуры", "", "Процедура Р()", "\tВ();", "КонецПроцедуры", "#КонецОбласти"];
        let line = |line, times| Line { line, times, own: times, all: times, db: 0 };
        let s = sides(&Lines { lines: vec![line(4, 2), line(5, 0), line(10, 0)], ..Lines::default() }, &code, 1);
        let run: Vec<_> = s.iter().map(|s| s.run).collect();
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(run, [None, yes, yes, yes, no, yes, yes, None, no, no, no, None]);
    }
    #[test]
    fn a_comparison_has_what_only_one_of_them_has() {
        let (a, b) = (Board::new(sample()), Board::new(Data { nodes: vec![node(Kind::Method, "ОбщийМодуль.Торговля.Остатки", None, 1, 6)], ..Data::default() }));
        let v = a.against(&b);
        assert_eq!((v.len(), v[0].own, v[4].own), (5, (1_240_000_000, 0), (0, 6_000_000)));
    }
    #[test]
    fn work_of_the_platform_has_names() {
        assert_eq!(["COMMIT", "SELECT \"Код\" FROM \"Справочник_Склады\" WHERE 1", "UPDATE \"Документ_А\" SET \"Б\" = 1", "INSERT INTO \"_Журнал\"(\"Дата\") VALUES(1)", "PRAGMA user_version"].map(work), ["Транзакции", "Объекты: чтение", "Объекты: запись", "Служебные команды", "Служебные команды"]);
    }
}
