//! The window that builds a query: tables with their joins, a table of fields, the text that comes out, a run on the base, a map of the batch. The mockup is `docs/sorov.html`.
//! Nothing here draws. A text is taken from a module and given back as one; what a person has not changed stays as it was written.
use crate::look::Look;
use crate::project::icon;
use crate::text::Pos;
use eframe::egui::{Context, Vec2};
use registr::meta::{Config, Kind, Ty};
use registr::query_check::{Checker, Fault};
use registr::query_draft::{self as draft, Batch, Item, Part, Query, Sum, Table};
use registr::query_try::{self, Tried};
use registr::tr::tr;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

pub mod canvas;
pub mod package;
pub mod view;

/// A string of a module: where it stands and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub from: Pos, pub to: Pos, /** As it is written, with its quotes; empty: a new text comes here. */ pub raw: String, pub text: String, /** What stands before `|` in its lines. */ pub pad: String, /** Remarks between its lines go when it is written anew. */ pub remarks: bool, /** The line has nothing else: a whole statement comes, not a string alone. */ pub bare: bool }

impl Place {
    /// The string around the caret.
    pub fn at(lines: &[String], caret: Pos) -> Option<Place> {
        let more = |l: &str| l.trim_start().starts_with('|');
        let idle = |l: &str| { let t = l.trim_start(); t.is_empty() || t.starts_with("//") };
        let mut head = caret.0;
        while head > 0 && (more(&lines[head]) || idle(&lines[head])) { head -= 1 }

        let (mut l, mut i) = (head, 0);
        while l <= caret.0 {
            let line = &lines[l];
            let Some(n) = line[i..].find(['"', '/']) else { l += 1; i = 0; if l > head && l <= caret.0 { return None } continue };
            i += n;
            if line[i..].starts_with('/') { if line[i..].starts_with("//") { return None } i += 1; continue }
            let place = Self::read(lines, (l, i))?;
            if place.from <= caret && caret <= place.to { return Some(place) }
            if place.from > caret { return None }
            (l, i) = place.to;
        }
        None
    }
    /// The string that begins with the quote at `from`.
    fn read(lines: &[String], from: Pos) -> Option<Place> {
        let (mut text, mut pad, mut remarks) = (String::new(), None, false);
        let (mut l, mut i) = (from.0, from.1 + 1);
        loop {
            let line = &lines[l];
            match line[i..].find('"') {
                Some(n) if line[i + n + 1..].starts_with('"') => { text += &line[i..=i + n]; i += n + 2 }
                Some(n) => {
                    text += &line[i..i + n];
                    let to = (l, i + n + 1);
                    return Some(Place { from, to, raw: slice(lines, from, to), text, pad: pad.unwrap_or_else(|| indent(&lines[from.0]).to_string()), remarks, bare: false });
                }
                None => {
                    text += &line[i..];
                    text.push('\n');
                    loop {
                        l += 1;
                        let line = lines.get(l)?;
                        let body = line.trim_start();
                        if body.starts_with('|') { pad.get_or_insert_with(|| indent(line).to_string()); i = line.len() - body.len() + 1; break }
                        if !body.is_empty() && !body.starts_with("//") { return None }
                        remarks |= !body.is_empty();
                    }
                }
            }
        }
    }
    /// An empty place under the caret.
    pub fn new(lines: &[String], caret: Pos) -> Place {
        let line = &lines[caret.0];
        if !line.trim().is_empty() { return Place { from: caret, to: caret, raw: String::new(), text: String::new(), pad: indent(line).into(), remarks: false, bare: false } }
        // a line without its own edge takes that of the code above
        let above = lines[..caret.0].iter().rev().find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('|'));
        let first = |l: &str| l.trim_start().split(|c: char| !crate::bsl::is_word(c)).next().unwrap_or("").to_lowercase();
        let opens = |l: &str| matches!(first(l).as_str(), "процедура" | "функция" | "если" | "иначеесли" | "иначе" | "для" | "пока" | "попытка" | "исключение" | "procedure" | "function" | "if" | "elsif" | "else" | "for" | "while" | "try" | "except") && !l.trim_end().ends_with(';');
        let pad = match above { _ if !line.is_empty() => line.clone(), Some(l) => format!("{}{}", indent(l), if opens(l) { "  " } else { "" }), None => String::new() };
        Place { from: (caret.0, 0), to: (caret.0, line.len()), raw: String::new(), text: String::new(), pad, remarks: false, bare: true }
    }
    /// What the builder opens at the caret: a query, an empty string, an empty line, or a place in a statement where a text is waited for.
    pub fn here(lines: &[String], caret: Pos) -> Option<Place> {
        if let Some(p) = Self::at(lines, caret) { return (p.is_query() || p.text.trim().is_empty()).then_some(p) }
        let line = &lines[caret.0];
        let (head, tail) = line.split_at(caret.1);
        if line.trim().is_empty() { return Some(Self::new(lines, caret)) }
        let waits = !head.contains("//") && !head.trim_start().starts_with('|') && head.trim_end().ends_with(['=', '(', ',', '+']) && !tail.starts_with(crate::bsl::is_word);
        waits.then(|| Self::new(lines, caret))
    }
    /// The text as a string of the module, its lines under the same edge as before; those of a new one stand two spaces deeper than the statement.
    pub fn written(&self, text: &str) -> String {
        let new = self.text.trim().is_empty();
        // a new query is laid out as `style` does it: it begins and ends on lines of its own
        let text = if new { format!("\n{}\n", text.trim()) } else { text.to_string() };
        let string = format!("\"{}\"", text.replace('"', "\"\"").replace('\n', &format!("\n{}{}|", self.pad, if new { "  " } else { "" })));
        if self.bare { format!("{pad}Запрос = Новый Запрос();\n{pad}Запрос.Текст =\n{pad}{string};", pad = self.pad) } else { string }
    }
    /// The first words of the string say that it is a query.
    pub fn is_query(&self) -> bool {
        let first = self.text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//")).unwrap_or("");
        let word = first.split(|c: char| !crate::bsl::is_word(c)).next().unwrap_or("").to_lowercase();
        matches!(word.as_str(), "выбрать" | "уничтожить" | "select" | "drop" | "tanla" | "yöqot")
    }
    /// Its place in lines that have changed since; `None`: it is not there any more, or not alone.
    pub fn find(&self, lines: &[String]) -> Option<Place> {
        if self.raw.is_empty() {
            // the line must be as it was: nothing says where else a new text would go
            let line = lines.get(self.from.0)?;
            if self.bare { return line.trim().is_empty().then(|| Place { to: (self.from.0, line.len()), ..self.clone() }) }
            return (line.is_char_boundary(self.from.1) && self.from.1 <= line.len()).then(|| self.clone());
        }
        let here = |from: Pos| lines.get(from.0).is_some_and(|l| l.is_char_boundary(from.1) && l[from.1..].starts_with('"')).then(|| Self::read(lines, from)).flatten().filter(|p| p.raw == self.raw);
        if let Some(p) = here(self.from) { return Some(p) }
        let first = self.raw.lines().next()?;
        let mut all = lines.iter().enumerate().flat_map(|(l, x)| x.match_indices(first).map(move |m| (l, m.0))).filter_map(here);
        let one = all.next()?;
        all.next().is_none().then_some(one)
    }
}
fn indent(line: &str) -> &str { &line[..line.len() - line.trim_start_matches([' ', '\t']).len()] }
fn slice(lines: &[String], a: Pos, b: Pos) -> String {
    if a.0 == b.0 { return lines[a.0][a.1..b.1].into() }
    let mut s = lines[a.0][a.1..].to_string();
    for l in &lines[a.0 + 1..b.0] { s.push('\n'); s += l }
    s.push('\n');
    s + &lines[b.0][..b.1]
}

pub type Fields = Rc<Vec<(String, Ty)>>;
/// A line of the tree of tables.
#[derive(Clone, PartialEq, Debug)]
pub enum What { Folder, Table(String), Field(String, String) }
#[derive(Clone)]
pub struct Leaf { pub id: String, pub depth: usize, pub label: String, pub icon: &'static str, pub fold: Option<bool>, pub what: What }

/// A run on the base.
#[derive(Default)]
pub struct Trial { pub open: bool, pub values: HashMap<String, String>, pub done: Option<Result<Tried, String>>, /** The text it was run for. */ of: String, wait: Option<Receiver<Result<Tried, String>>>, stop: Arc<std::sync::Mutex<Option<registr::db::Stopper>>> }
impl Trial {
    pub fn runs(&self) -> bool { self.wait.is_some() }
    pub fn stop(&mut self) { if let Some(s) = self.stop.lock().ok().and_then(|mut s| s.take()) { s.stop() } self.wait = None }
}
impl Drop for Trial { fn drop(&mut self) { self.stop() } }

pub struct Builder {
    pub place: Place, cfg: Arc<Config>, was: Batch, pub now: Batch, undo: Vec<Batch>, redo: Vec<Batch>,
    /// The query of the batch, and the way into queries inside it: a part and a table there.
    pub cur: usize, pub part: usize, pub way: Vec<(usize, usize)>,
    pub map: bool, pub text: String, /** Lines of the text that each query takes. */ pub at: Vec<(usize, usize)>, /** Why there is no text. */ pub bad: String, pub faults: Vec<Fault>,
    tables: HashMap<String, Option<Fields>>,
    pub find: String, open: HashSet<String>, pub tree: Vec<Leaf>, pub leaf: Option<String>,
    /// Where cards were put by hand; the chosen one.
    pub spots: HashMap<String, Vec2>, pub on: Option<usize>, pub trial: Trial, /** The panel that made room for the page. */ pub side: Option<crate::app::Side>, say: Option<String>,
    /// What a run would take, or why it cannot be run; the text goes to the module after so many frames, when fields have given theirs; the page is closed.
    job: Result<String, String>, pub soon: u8, pub shut: bool, /** A new card is brought into sight. */ pub reveal: bool,
}

impl Builder {
    /// The text under the caret by its parts, or an empty query for an empty place.
    pub fn open(cfg: Arc<Config>, place: Place) -> Result<Builder, String> {
        let was = if place.text.trim().is_empty() { Batch::fresh() } else { Batch::read(&place.text)? };
        // the last query is what the batch is for
        let cur = was.items.iter().rposition(|x| x.query.drop.is_none()).unwrap_or(0);
        let mut b = Builder { place, cfg, now: was.clone(), was, undo: vec![], redo: vec![], cur, part: 0, way: vec![], map: false, text: String::new(), at: vec![], bad: String::new(), faults: vec![], tables: HashMap::new(), find: String::new(), open: HashSet::new(), tree: vec![], leaf: None, spots: HashMap::new(), on: None, trial: Trial::default(), side: None, say: None, job: Ok(String::new()), soon: 0, shut: false, reveal: false };
        b.refresh();
        b.on = b.shown().and_then(|p| (!p.sources.is_empty()).then_some(0));
        // the tree stands open where the query has its tables
        let named: Vec<String> = b.here().parts.iter().flat_map(|p| &p.sources).filter_map(|s| if let Table::Named { name, .. } = &s.table { Some(name.clone()) } else { None }).collect();
        for n in named { if let Some(k) = Self::kind(&n) { b.open.insert(k.title().into()); } }
        if let Some(Table::Named { name, .. }) = b.shown().and_then(|p| Some(p.sources.first()?.table.clone())) { b.open.insert(name.clone()); b.leaf = Some(name) }
        if b.open.is_empty() { b.open.insert(Kind::Catalog.title().into()); }
        b.grow();
        Ok(b)
    }
    /// The configuration was read again.
    pub fn renew(&mut self, cfg: Arc<Config>) { self.cfg = cfg; self.tables.clear(); self.refresh(); self.grow() }
    pub fn dirty(&self) -> bool { self.now != self.was }
    /// The text is in the module now, at this place.
    pub fn placed(&mut self, p: Place) { if let Ok(b) = Batch::read(&p.text) { (self.was, self.now) = (b.clone(), b); self.undo.clear(); self.redo.clear(); self.refresh() } self.place = p }
    pub fn said(&mut self) -> Option<String> { self.say.take() }
    pub fn tell(&mut self, t: &str) { self.say = Some(t.into()) }

    // ---- the query on the screen

    pub fn here(&self) -> &Query {
        let mut q = &self.now.items[self.cur].query;
        for (p, s) in &self.way { match q.parts.get(*p).and_then(|p| p.sources.get(*s)) { Some(draft::Source { table: Table::Inner { query }, .. }) => q = query, _ => break } }
        q
    }
    fn here_mut(&mut self) -> &mut Query {
        let mut q = &mut self.now.items[self.cur].query;
        for (p, s) in &self.way {
            if !matches!(q.parts.get(*p).and_then(|p| p.sources.get(*s)), Some(draft::Source { table: Table::Inner { .. }, .. })) { break }
            if let Table::Inner { query } = &mut q.parts[*p].sources[*s].table { q = query } else { unreachable!() }
        }
        q
    }
    /// The part of a union on the screen; a query that destroys a table has none.
    pub fn shown(&self) -> Option<&Part> { self.here().parts.get(self.part) }
    /// Changes the query on the screen as one step; a refused change leaves everything as it was and is told of.
    pub fn edit(&mut self, f: impl FnOnce(&mut Query, usize) -> Result<(), String>) -> bool {
        let p = self.part;
        self.whole(|b| f(b.here_mut(), p))
    }
    /// The same for the batch.
    pub fn whole(&mut self, f: impl FnOnce(&mut Self) -> Result<(), String>) -> bool {
        let old = self.now.clone();
        if let Err(x) = f(self) { (self.now, self.say, self.soon) = (old, Some(x), 0); return false }
        if self.now == old { return true }
        self.undo.push(old);
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
        self.refresh();
        true
    }
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(x) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let now = std::mem::replace(&mut self.now, x);
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        self.refresh();
        true
    }
    /// After each change: what is shown must be there, the text and its faults are new.
    fn refresh(&mut self) {
        self.cur = self.cur.min(self.now.items.len().saturating_sub(1));
        let deep = { let mut q = &self.now.items[self.cur].query; self.way.iter().take_while(|(p, s)| match q.parts.get(*p).and_then(|p| p.sources.get(*s)).map(|s| &s.table) { Some(Table::Inner { query }) => { q = query; true } _ => false }).count() };
        self.way.truncate(deep);
        self.part = self.part.min(self.here().parts.len().saturating_sub(1));
        if self.on.is_some_and(|k| self.shown().is_none_or(|p| k >= p.sources.len())) { self.on = None }
        // tables of the batch may have other columns now
        self.tables.retain(|n, _| n.contains('.'));

        (self.text, self.at, self.bad) = match self.now.texts() { Ok((t, at)) => (t, at, String::new()), Err(x) => (String::new(), vec![], x) };
        if self.now.items.iter().any(|x| x.query.drop.is_none() && x.query.names.is_empty()) { self.bad = t!("Выберите поля").into() }
        // what comes out can be opened again
        if self.bad.is_empty() && self.dirty() { if let Err(x) = Batch::read(&self.text) { self.bad = x } }
        self.faults = if self.bad.is_empty() { Checker::new(&self.cfg).text(&self.text) } else { vec![] };
        self.job = self.runs();
        self.grow();
    }
    pub fn go(&mut self, cur: usize) { (self.cur, self.part, self.on, self.map) = (cur.min(self.now.items.len() - 1), 0, None, false); self.way.clear(); self.tables.retain(|n, _| n.contains('.')); self.job = self.runs(); self.grow() }
    /// Into the query that stands in place of a table.
    pub fn enter(&mut self, s: usize) { self.way.push((self.part, s)); (self.part, self.on) = (0, None) }
    pub fn leave(&mut self) { if let Some((p, s)) = self.way.pop() { (self.part, self.on) = (p, Some(s)) } }
    pub fn title(&self, k: usize) -> String {
        let q = &self.now.items[k].query;
        if q.drop.is_some() { t!("Удаление").into() } else if q.into.is_empty() { t!("Результат").into() } else { q.into.clone() }
    }
    pub fn add_query(&mut self, drop: Option<String>) {
        let mut x = Item::fresh();
        if drop.is_some() { (x.query.drop, x.query.parts) = (drop, vec![]) }
        self.whole(|b| { b.now.items.push(x); Ok(()) });
        self.go(self.now.items.len() - 1);
    }
    pub fn remove_query(&mut self) { let k = self.cur; if self.now.items.len() > 1 { self.whole(|b| { b.now.items.remove(k); Ok(()) }); self.go(k.saturating_sub(1)) } }

    // ---- tables and fields

    fn kind(table: &str) -> Option<Kind> { let (k, n) = table.split_once('.')?; if n.is_empty() { None } else { Kind::by_word(&k.to_lowercase()) } }
    /// Fields of a table of the configuration; the answer is remembered.
    pub fn table(&mut self, name: &str) -> Option<Fields> {
        if let Some(f) = self.tables.get(name) { return f.clone() }
        let f = if name.contains('.') { Checker::new(&self.cfg).fields(name) } else { self.now.maker(self.cur, name).map(|k| { let q = &self.now.items[k].query; q.names.iter().filter(|n| *n != "*").enumerate().map(|(i, n)| (n.clone(), self.column(k, q, i, 0))).collect() }) };
        let f = f.map(Rc::new);
        self.tables.insert(name.into(), f.clone());
        f
    }
    /// The type of a column that a query of the batch gives, as far as it is a field of a table.
    fn column(&self, k: usize, q: &Query, i: usize, deep: usize) -> Ty {
        let nobody = || Ty { any: true, ..Ty::default() };
        let Some((p, x)) = q.parts.first().and_then(|p| Some((p, p.fields.get(i)?))) else { return nobody() };
        let bare = Sum::read(x).map_or_else(|| x.clone(), |s| if matches!(s.0, Sum::Count | Sum::Distinct) { String::new() } else { s.1 });
        let Some((alias, field)) = bare.split_once('.').filter(|_| deep < 8) else { return nobody() };
        let Some(s) = p.source(alias) else { return nobody() };
        let low = field.to_lowercase();
        match &p.sources[s].table {
            Table::Named { name, .. } => Checker::new(&self.cfg).fields(name).and_then(|f| f.into_iter().find(|f| f.0.to_lowercase() == low)).map_or_else(nobody, |f| f.1),
            Table::Temp { name } => self.now.maker(k, name).and_then(|m| { let q = &self.now.items[m].query; Some(self.column(m, q, q.names.iter().position(|n| n.to_lowercase() == low)?, deep + 1)) }).unwrap_or_else(nobody),
            Table::Inner { query } => query.names.iter().position(|n| n.to_lowercase() == low).map_or_else(nobody, |i| self.column(k, query, i, deep + 1)),
        }
    }
    /// Fields of a table of the query; `false`: only those that the query names, the rest nobody knows here.
    pub fn fields(&mut self, s: usize) -> (Fields, bool) {
        let Some(part) = self.shown() else { return Default::default() };
        let used = |part: &Part| Rc::new(part.used(s).into_iter().map(|n| (n, Ty::default())).collect::<Vec<_>>());
        match &part.sources[s].table {
            Table::Inner { query } => (Rc::new(query.names.iter().filter(|n| *n != "*").map(|n| (n.clone(), Ty { any: true, ..Ty::default() })).collect()), true),
            Table::Named { name, .. } | Table::Temp { name } => { let (name, used) = (name.clone(), used(part)); match self.table(&name) { Some(f) => (f, true), None => (used, false) } }
        }
    }
    /// Puts a table into the query and joins it by a reference to one that is there.
    pub fn add_table(&mut self, name: &str) -> Option<usize> {
        let table = if name.contains('.') { Table::Named { name: name.into(), params: vec![] } } else { Table::Temp { name: name.into() } };
        let mut at = None;
        self.shown()?;
        self.whole(|b| {
            let p = b.part;
            let s = b.here_mut().add_source(p, table);
            at = Some(s);
            if let Some((o, on)) = b.guess(s) { let _ = b.here_mut().parts[p].link(o, s, &on); }
            Ok(())
        });
        (self.on, self.reveal) = (at, true);
        at
    }
    /// The condition that joins a table to another by the types of their fields.
    fn guess(&mut self, s: usize) -> Option<(usize, String)> {
        (0..s).find_map(|o| Some((o, self.first_condition(o, s)?)))
    }
    pub fn first_condition(&mut self, o: usize, s: usize) -> Option<String> {
        let ((own, _), (other, _)) = (self.fields(s), self.fields(o));
        let part = self.shown()?;
        let (mine, theirs) = (&part.sources[s].alias, &part.sources[o].alias);
        let is_ref = |f: &(String, Ty)| f.0 == "Ссылка";
        let one = |t: &Ty| t.refs.len() == 1 && t.count() == 1;
        let pairs = || other.iter().filter(|a| one(&a.1)).flat_map(|a| own.iter().filter(move |b| b.1.refs == a.1.refs && b.1.count() == 1).map(move |b| (a, b)));
        // a reference to the table itself says more than the same field in both
        let (a, b) = pairs().find(|(a, b)| is_ref(a) != is_ref(b)).or_else(|| pairs().find(|(a, b)| a.0 == b.0 && !is_ref(a)))?;
        Some(format!("{theirs}.{} = {mine}.{}", a.0, b.0))
    }
    /// A field from the tree: its table comes with it when it is not in the query yet.
    pub fn add_field(&mut self, table: &str, field: &str) {
        let low = table.to_lowercase();
        let at = self.shown().and_then(|p| p.sources.iter().position(|s| matches!(&s.table, Table::Named { name, .. } | Table::Temp { name } if name.to_lowercase() == low)));
        let Some(s) = at.or_else(|| self.add_table(table)) else { return };
        self.edit(|q, p| { if q.taken(p, s, field).is_none() { q.toggle(p, s, field) } Ok(()) });
        self.on = Some(s);
    }

    // ---- the tree

    pub fn unfold(&mut self, id: &str) { if !self.open.remove(id) { self.open.insert(id.into()); } self.grow() }
    /// Tables of the configuration and of the batch; with something to find, only what has it.
    pub fn grow(&mut self) {
        const MOST: usize = 300;
        let cfg = self.cfg.clone();
        let want = self.find.trim().to_lowercase();
        let mut out: Vec<Leaf> = vec![];
        for kind in Kind::ALL.into_iter().filter(|k| k.stored() || k.register() || matches!(k, Kind::Enum | Kind::Constant | Kind::Journal | Kind::Sequence)) {
            let mut all: Vec<usize> = (0..cfg.objects.len()).filter(|o| cfg.objects[*o].kind == kind).collect();
            all.sort_by_key(|o| &cfg.objects[*o].low);
            if all.is_empty() { continue }
            let (at, open) = (out.len(), !want.is_empty() || self.open.contains(kind.title()));
            out.push(Leaf { id: kind.title().into(), depth: 0, label: tr(kind.title()).into(), icon: icon(kind), fold: Some(open), what: What::Folder });
            if !open { continue }
            for o in all {
                let m = &cfg.objects[o];
                if out.len() > MOST && !want.is_empty() { break }
                let hit = want.is_empty() || m.low.contains(&want) || m.synonym.to_lowercase().contains(&want);
                if !hit && !m.fields.iter().any(|f| f.low.contains(&want)) { continue }
                let whole = format!("{}.{}", kind.ru(), m.name);
                self.leaf(&mut out, &whole, icon(kind), &want, hit);
                for t in &m.tabs { self.leaf(&mut out, &format!("{whole}.{}", t.name), icon(kind), &want, hit) }
                for v in Self::other(kind) { let n = format!("{whole}.{v}"); if self.table(&n).is_some() { self.leaf(&mut out, &n, icon(kind), &want, hit) } }
            }
            if !want.is_empty() && out.len() == at + 1 { out.pop(); }
        }
        let mut temps: Vec<String> = vec![];
        for (k, x) in self.now.items.iter().enumerate().take(self.cur) { if !x.query.into.is_empty() && self.now.maker(self.cur, &x.query.into) == Some(k) { temps.push(x.query.into.clone()) } }
        temps.retain(|n| want.is_empty() || n.to_lowercase().contains(&want));
        if !temps.is_empty() {
            const TEMPS: &str = "temps";
            // they are few and near: open from the start
            let open = !want.is_empty() || !self.open.contains(TEMPS);
            out.push(Leaf { id: TEMPS.into(), depth: 0, label: t!("Временные таблицы").into(), icon: crate::icons::TABLE_2, fold: Some(open), what: What::Folder });
            if open { for n in temps { self.leaf(&mut out, &n, crate::icons::TABLE_2, &want, true) } }
        }
        self.tree = out;
    }
    /// A table and, when it is open, its fields. `hit`: its name is what is sought.
    fn leaf(&mut self, out: &mut Vec<Leaf>, name: &str, icon: &'static str, want: &str, hit: bool) {
        let found = |f: &str| !want.is_empty() && f.to_lowercase().contains(want);
        let fields = if hit && !self.open.contains(name) { None } else { self.table(name) };
        let near = !hit && fields.as_ref().is_some_and(|f| f.iter().any(|f| found(&f.0)));
        if !hit && !near { return }
        let open = near || self.open.contains(name);
        out.push(Leaf { id: name.into(), depth: 1, label: name.split_once('.').map_or(name, |x| x.1).into(), icon, fold: Some(open), what: What::Table(name.into()) });
        if open { for f in fields.iter().flat_map(|f| f.iter()).filter(|f| !near || found(&f.0)) { out.push(Leaf { id: format!("{name}/{}", f.0), depth: 2, label: f.0.clone(), icon: crate::icons::MINUS, fold: None, what: What::Field(name.into(), f.0.clone()) }) } }
    }
    /// Virtual tables that a kind may have.
    fn other(k: Kind) -> &'static [&'static str] {
        match k {
            Kind::Accum => &["Остатки", "Обороты", "ОстаткиИОбороты"],
            Kind::Info => &["СрезПоследних", "СрезПервых"],
            Kind::Ledger => &["Остатки", "Обороты", "ОстаткиИОбороты", "ОборотыДтКт", "ДвиженияССубконто"],
            Kind::Calc => &["ФактическийПериодДействия", "ДанныеГрафика"],
            Kind::Task => &["ЗадачиПоИсполнителю"],
            Kind::Sequence => &["Границы"],
            _ => &[],
        }
    }
    /// What the parameters of a virtual table are called, in their order.
    pub fn slots(table: &str) -> Vec<&'static str> {
        let (from, to, by, when) = (t!("Начало периода"), t!("Конец периода"), t!("Периодичность"), t!("Условие"));
        match table.split('.').nth(2).unwrap_or("").to_lowercase().as_str() {
            "остатки" if table.to_lowercase().starts_with("регистрбухгалтерии") => vec![t!("Период"), t!("Условие по счёту"), t!("Субконто"), when],
            "остатки" | "срезпоследних" | "срезпервых" | "границы" => vec![t!("Период"), when],
            "обороты" if table.to_lowercase().starts_with("регистрбухгалтерии") => vec![from, to, by, t!("Условие по счёту"), t!("Субконто"), when, t!("Условие по корр. счёту"), t!("Корр. субконто")],
            "обороты" => vec![from, to, by, when],
            "остаткииобороты" if table.to_lowercase().starts_with("регистрбухгалтерии") => vec![from, to, by, t!("Дополнение периодов"), t!("Условие по счёту"), t!("Субконто"), when],
            "остаткииобороты" => vec![from, to, by, t!("Дополнение периодов"), when],
            "оборотыдткт" => vec![from, to, by, t!("Условие по счёту Дт"), t!("Субконто Дт"), t!("Условие по счёту Кт"), t!("Субконто Кт"), when],
            "движенияссубконто" => vec![from, to, when, t!("Порядок"), t!("Первые")],
            "фактическийпериоддействия" | "данныеграфика" => vec![when],
            "задачипоисполнителю" => vec![t!("Исполнитель"), when],
            _ => vec![],
        }
    }
    pub fn icon_of(t: &Table) -> &'static str { match t { Table::Named { name, .. } => Self::kind(name).map_or(crate::icons::TABLE_2, icon), Table::Temp { .. } => crate::icons::TABLE_2, Table::Inner { .. } => crate::icons::BRACES } }

    // ---- a run on the base

    /// What is run: the batch up to the query on the screen, which gives its rows also when it makes a table.
    fn runs(&self) -> Result<String, String> {
        let mut b = self.now.clone();
        b.items.truncate(self.cur + 1);
        let q = &mut b.items[self.cur].query;
        if q.drop.is_some() { return Err(t!("Удаление таблицы строк не даёт").into()) }
        if q.names.is_empty() { return Err(t!("Выберите поля").into()) }
        if !q.into.is_empty() { q.into.clear(); q.set_index("")? }
        b.text()
    }
    pub fn params(&self) -> Vec<String> { self.job.as_deref().map(draft::params).unwrap_or_default() }
    pub fn run(&mut self, ctx: &Context, base: &str) {
        self.trial.open = true;
        self.trial.stop();
        let text = match self.job.clone() { Ok(t) => t, Err(x) => { self.trial.done = Some(Err(x)); return } };
        self.trial.of = text.clone();
        let values = draft::params(&text).into_iter().map(|n| { let v = self.trial.values.get(&n.to_lowercase()).cloned().unwrap_or_default(); (n, v) }).collect();
        let ask = query_try::Ask { cfg: self.cfg.clone(), base: base.trim().into(), text, values };
        let (tx, rx) = channel();
        self.trial.wait = Some(rx);
        // a run that was stopped keeps its own handle
        let stop: Arc<std::sync::Mutex<Option<registr::db::Stopper>>> = Default::default();
        self.trial.stop = stop.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| query_try::run(&ask, |s| if let Ok(mut x) = stop.lock() { *x = Some(s) }))).unwrap_or_else(|_| Err(t!("Внутренняя ошибка").into()));
            if let Ok(mut x) = stop.lock() { *x = None }
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }
    /// Called before each drawing.
    pub fn receive(&mut self) {
        let Some(r) = self.trial.wait.as_ref().and_then(|w| match w.try_recv() { Ok(r) => Some(r), Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(t!("Внутренняя ошибка").into())), _ => None }) else { return };
        (self.trial.wait, self.trial.done) = (None, Some(r));
    }
    /// The rows on the screen are of another text.
    pub fn stale(&self) -> bool { self.trial.done.is_some() && !self.trial.runs() && self.job.as_ref().is_ok_and(|t| *t != self.trial.of) }
    /// The query that has this line of the text.
    pub fn owner(&self, line: usize) -> Option<usize> { self.at.iter().position(|a| a.0 < line && line <= a.1) }
    /// The verdict beside the title of the text: a sign, words, colour.
    pub fn verdict(&self, l: &Look) -> (&'static str, String, eframe::egui::Color32) {
        if !self.bad.is_empty() { return (crate::icons::CIRCLE_DASHED, self.bad.clone(), l.muted) }
        match self.faults.len() {
            0 => (crate::icons::CIRCLE_CHECK, t!("Ошибок нет").into(), l.acc),
            n => (crate::icons::CIRCLE_ALERT, t!("{n} {n|замечание|замечания|замечаний}", n), if self.faults.iter().any(|f| !f.warn) { l.err } else { l.warn }),
        }
    }
}
