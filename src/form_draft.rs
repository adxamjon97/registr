//! A managed form as it is drawn in the configurator: elements, attributes, commands and parameters of `Form.xml`, changed as a text.
//! What is not touched stays to the last byte. An element is known by its number, for a name may change.
use crate::change::{self, Part, esc, good_name, synonym, title_of};
use crate::form_words::{self as said, Event, Shape, order, shape};
use crate::meta::{Config, Field, Kind, N, child, parse, txt, words};
use std::collections::HashSet;
use std::ops::Range;
use std::path::Path;

type R<T> = Result<T, String>;
/// The number of the form itself.
pub const FORM: i64 = 0;
/// Lines of XML between which the indent of their place stands.
pub(crate) type Piece = Vec<String>;

/// An element of the tree. `inner`: a bar that its owner has by itself, it is neither moved nor removed.
#[derive(Clone, PartialEq, Debug)]
pub struct Element { pub id: i64, pub tag: String, pub name: String, pub title: String, pub path: String, pub command: String, pub up: i64, pub depth: usize, pub kids: bool, pub inner: bool, /** `Visible` */ pub seen: bool, pub events: Vec<(String, String)> }
/// An attribute, a column of it, or a parameter of the form.
#[derive(Clone, PartialEq, Debug)]
pub struct Attribute { pub name: String, pub title: String, pub types: Vec<Part>, pub main: bool, pub saved: bool, pub cols: Vec<Attribute>, /** A dynamic list: `Catalog.Товары`. */ pub table: String }
#[derive(Clone, PartialEq, Debug)]
pub struct Command { pub name: String, pub title: String, pub tip: String, pub action: String, pub keys: String }
/// A rule of the conditional appearance in words: what it makes, when, of which elements.
#[derive(Clone, PartialEq, Debug)]
pub struct Look { pub how: String, pub when: String, pub names: Vec<String> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { /** At the end inside of it. */ Into(i64), Before(i64), After(i64) }
/// What is added.
#[derive(Clone, PartialEq, Debug)]
pub enum New {
    /// Data of the form; the tag may be left empty for the usual one.
    Field { path: String, tag: String },
    /// A table with these columns: the path of each and its tag.
    Table { path: String, cols: Vec<(String, String)> },
    Button { command: String },
    /// `UsualGroup`, `Pages`, `Page`, `ColumnGroup`, `ButtonGroup`, `Popup`, `CommandBar`, `LabelDecoration`, `PictureDecoration`
    Plain { tag: String },
}
/// Sections of a form whose parts have names.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Section { Attributes, Commands, Parameters }
impl Section {
    fn tag(self) -> &'static str { match self { Self::Attributes => "Attribute", Self::Commands => "Command", Self::Parameters => "Parameter" } }
    fn all(self) -> &'static str { match self { Self::Attributes => "Attributes", Self::Commands => "Commands", Self::Parameters => "Parameters" } }
}
/// Data that a field may show: a row of the tree of data. `path` is as the file has it: `Объект.Number`.
#[derive(Clone, PartialEq, Debug)]
pub struct Datum { pub path: String, pub name: String, pub label: String, pub tag: String, /** `n`umber, `d`ate, `b`oolean, `t`able or a space. */ pub sort: char, pub depth: usize, pub kids: bool, /** Has rows: a table may show it. */ pub table: bool, /** The configuration wants it to be filled. */ pub must: bool, /** An attribute of the form itself. */ pub own: bool }

const BARS: &str = "AutoCommandBar CommandBar ContextMenu Popup ButtonGroup";
const COLUMNS: &str = "InputField LabelField CheckBoxField RadioButtonField PictureField ProgressBarField ColumnGroup";
/// Containers that are not written when they are empty.
const HOLDERS: &str = "ChildItems Events Attributes Commands Parameters Columns";
fn has(list: &str, x: &str) -> bool { list.split(' ').any(|y| y == x) }
fn bar(tag: &str) -> bool { has(BARS, tag) }
/// Whether an element of one kind may stand in another.
pub fn stands(tag: &str, up: &str) -> bool {
    match up {
        "Pages" => tag == "Page",
        "Table" | "ColumnGroup" => has(COLUMNS, tag),
        _ if bar(up) => matches!(tag, "Button" | "ButtonGroup" | "Popup" | "SearchStringAddition" | "ViewStatusAddition" | "SearchControlAddition"),
        "Form" | "UsualGroup" | "Page" => !matches!(tag, "Page" | "ColumnGroup" | "ButtonGroup" | "Popup" | "AutoCommandBar" | "ContextMenu" | "ExtendedTooltip"),
        _ => false,
    }
}
/// Shows data by a path.
pub fn field(tag: &str) -> bool { tag.ends_with("Field") }
pub fn holds(tag: &str) -> bool { matches!(tag, "Form" | "UsualGroup" | "Pages" | "Page" | "Table" | "ColumnGroup") || bar(tag) }

// ---- the text ----

/// Text without lines to lines: `<a><b>x</b></a>` becomes three of them.
pub(crate) fn pretty(x: &str, nl: &str) -> Piece {
    let (mut out, mut deep, mut at): (Piece, usize, usize) = (vec![], 0, 0);
    while let Some(i) = x[at..].find('<') {
        let from = at + i;
        let Some(end) = x[from..].find('>').map(|e| from + e + 1) else { break };
        let next = x[end..].find('<').map_or(x.len(), |n| end + n);
        if x[from..].starts_with("</") { deep = deep.saturating_sub(1); out.push(format!("{}{}", "\t".repeat(deep), &x[from..end])); at = end }
        else if x[..end].ends_with("/>") { out.push(format!("{}{}", "\t".repeat(deep), &x[from..end])); at = end }
        else if x[next..].starts_with("</") { let close = x[next..].find('>').map_or(x.len(), |e| next + e + 1); out.push(format!("{}{}", "\t".repeat(deep), &x[from..close])); at = close }
        else { out.push(format!("{}{}", "\t".repeat(deep), &x[from..end])); deep += 1; at = end }
    }
    let last = out.len().saturating_sub(1);
    out.iter_mut().take(last).for_each(|l| l.push_str(nl));
    out
}
/// A piece inside of a new container.
fn wrapped(mut p: Piece, tag: &str, nl: &str) -> Piece {
    p.iter_mut().for_each(|l| l.insert(0, '\t'));
    if let Some(l) = p.last_mut() { l.push_str(nl) }
    p.insert(0, format!("<{tag}>{nl}"));
    p.push(format!("</{tag}>"));
    p
}
/// Tabs before the line where something begins.
pub(crate) fn indent(body: &str, at: usize) -> &str { let line = body[..at].rfind('\n').map_or(0, |i| i + 1); let l = &body[line..]; &l[..l.len() - l.trim_start_matches(['\t', ' ']).len()] }
pub(crate) fn ends(body: &str) -> &'static str { if body.contains("\r\n") { "\r\n" } else { "\n" } }
/// The element as lines, to stand under another indent.
fn cut_out(body: &str, n: N) -> Piece {
    let (r, old) = (n.range(), indent(body, n.range().start));
    let (mut out, mut from): (Piece, usize) = (vec![], r.start);
    for t in n.descendants().filter(|t| t.is_text() && t.has_siblings() || t.is_text() && t.parent().is_some_and(|p| p.has_tag_name("ChildItems"))) {
        let (t, raw) = (t.range(), &body[t.range()]);
        if !raw.trim().is_empty() { continue }
        let Some(line) = raw.rfind('\n') else { continue };
        if !raw[line + 1..].starts_with(old) { continue }
        out.push(body[from..t.start + line + 1].into());
        from = t.start + line + 1 + old.len();
    }
    out.push(body[from..r.end].into());
    out
}
/// Where a new child goes and what is written there: after those that stand before it by the order of the platform.
pub(crate) fn child_at(body: &str, up: N, tag: &str, order: &str, p: Piece) -> (Range<usize>, String) {
    let nl = ends(body);
    let rank = |t: &str| order.split(' ').position(|x| x == t);
    let all: Vec<N> = up.children().filter(|c| c.is_element()).collect();
    let mine = rank(tag).unwrap_or(usize::MAX);
    let before = all.iter().rev().find(|c| c.tag_name().name() == tag || rank(c.tag_name().name()).map_or(mine == usize::MAX, |r| r <= mine));
    if let Some(b) = before { let tabs = indent(body, b.range().start); return (b.range().end..b.range().end, format!("{nl}{tabs}{}", p.join(tabs))) }
    if let Some(f) = all.first() { let tabs = indent(body, f.range().start); return (f.range().start..f.range().start, format!("{}{nl}{tabs}", p.join(tabs))) }
    let (r, tabs) = (up.range(), indent(body, up.range().start));
    let own = &body[r.clone()];
    let open = own.find('>').unwrap_or(0);
    let head = own[..open].trim_end_matches('/');
    let name = head[1..].split(|c: char| c.is_whitespace()).next().unwrap_or("");
    let deep = format!("{tabs}\t");
    let inner = format!("{nl}{deep}{}{nl}{tabs}", p.join(&deep));
    (r, format!("{head}>{inner}</{name}>"))
}
/// A node with its line; a container that is left empty goes with it.
pub(crate) fn away(body: &str, n: N) -> (Range<usize>, String) {
    let r = n.range();
    let Some(up) = n.parent().filter(|p| p.is_element()) else { return (r, String::new()) };
    if up.children().filter(|c| c.is_element()).count() == 1 && up.children().all(|c| !c.is_text() || c.text().is_none_or(|t| t.trim().is_empty())) {
        if has(HOLDERS, up.tag_name().name()) { return away(body, up) }
        let (u, first) = (up.range(), up.first_child().map_or(r.start, |c| c.range().start));
        let head = body[u.start..first].trim_end().trim_end_matches('>');
        return (u, format!("{head}/>"));
    }
    let from = body[..r.start].trim_end_matches(['\t', ' ']).len();
    let from = if body[..from].ends_with("\r\n") { from - 2 } else if body[..from].ends_with('\n') { from - 1 } else { r.start };
    (from..r.end, String::new())
}
fn number(n: N) -> Option<i64> { n.attribute("id")?.trim().parse().ok() }
fn parts<'a, 'b>(n: N<'a, 'b>) -> impl Iterator<Item = N<'a, 'b>> { n.children().filter(|c| c.is_element() && (has("ContextMenu AutoCommandBar ExtendedTooltip", c.tag_name().name()) || c.tag_name().name().ends_with("Addition"))).chain(child(n, "ChildItems").into_iter().flat_map(|c| c.children()).filter(|c| c.is_element())) }
/// An element by its number; `FORM`: the form.
fn seek<'a, 'b>(root: N<'a, 'b>, id: i64) -> Option<N<'a, 'b>> {
    if id == FORM { return Some(root) }
    fn deep<'a, 'b>(n: N<'a, 'b>, id: i64) -> Option<N<'a, 'b>> { parts(n).find_map(|c| if number(c) == Some(id) { Some(c) } else { deep(c, id) }) }
    deep(root, id)
}
fn every<'a, 'b>(n: N<'a, 'b>, out: &mut Vec<N<'a, 'b>>) { for c in parts(n) { out.push(c); every(c, out) } }
fn section<'a, 'b>(root: N<'a, 'b>, s: Section, name: &str) -> Option<N<'a, 'b>> { child(root, s.all())?.children().find(|c| c.tag_name().name() == s.tag() && c.attribute("name").is_some_and(|n| n.to_lowercase() == name.to_lowercase())) }
fn column<'a, 'b>(a: N<'a, 'b>, name: &str) -> Option<N<'a, 'b>> { child(a, "Columns")?.children().find(|c| c.tag_name().name() == "Column" && c.attribute("name").is_some_and(|n| n.to_lowercase() == name.to_lowercase())) }
fn events_of(n: N) -> Vec<(String, String)> { child(n, "Events").into_iter().flat_map(|e| e.children()).filter_map(|e| Some((e.attribute("name")?.to_string(), e.text().unwrap_or("").trim().to_string()))).collect() }
fn lower_last(p: &str) -> (&str, &str) { p.rsplit_once('.').unwrap_or(("", p)) }

/// `Form.xml`, read to be changed.
#[derive(Clone)]
pub struct Draft { file: change::Draft, /** The language of the headings. */ pub lang: String, undo: Vec<String>, redo: Vec<String>, deep: usize }

impl Draft {
    const STEPS: usize = 200;
    pub fn open(path: &Path, lang: &str) -> R<Self> {
        let d = Self { file: change::Draft::open(path)?, lang: lang.into(), undo: vec![], redo: vec![], deep: 0 };
        d.look(|n, _| n.tag_name().name() == "Form")?.then_some(()).ok_or_else(|| t!("{path}: это не управляемая форма", path = path.display()))?;
        Ok(d)
    }
    pub fn path(&self) -> &Path { &self.file.path }
    pub fn text(&self) -> &str { self.file.text() }
    pub fn changed(&self) -> bool { self.file.changed() }
    pub fn save(&mut self) -> R<()> { self.file.save() }
    pub fn can_back(&self, forward: bool) -> bool { if forward { !self.redo.is_empty() } else { !self.undo.is_empty() } }
    /// One step back, or forward again. False: there is none.
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(t) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let now = self.text().to_string();
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        self.file.put_back(t);
        true
    }
    /// What can be undone goes with the page when it is read anew.
    pub fn keep_steps(&mut self, old: &Self) { if old.text() == self.text() { (self.undo, self.redo) = (old.undo.clone(), old.redo.clone()) } }
    /// Several changes as one step; a refused one leaves the text as it was.
    pub fn step<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let was = (self.deep == 0).then(|| self.text().to_string());
        self.deep += 1;
        let r = f(self);
        self.deep -= 1;
        let Some(was) = was else { return r };
        if r.is_err() { self.file.put_back(was) } else if was != self.text() {
            self.undo.push(was);
            self.redo.clear();
            if self.undo.len() > Self::STEPS { self.undo.remove(0); }
        }
        r
    }
    fn body(&self) -> &str { self.text().trim_start_matches('\u{feff}') }
    fn look<T>(&self, f: impl FnOnce(N, &str) -> T) -> R<T> {
        let d = parse(self.path(), self.body())?;
        Ok(f(d.root_element(), self.body()))
    }
    fn put(&mut self, x: Option<(Range<usize>, String)>) -> R<()> { let (r, t) = x.ok_or_else(|| t!("Такого элемента в форме уже нет").to_string())?; self.file.put(r, &t) }
    fn nl(&self) -> &'static str { ends(self.body()) }

    // ---- what there is ----

    /// The form, its bar and all elements, each after the one it stands in.
    pub fn tree(&self) -> R<Vec<Element>> {
        self.look(|root, _| {
            let mut out = vec![];
            self.walk(root, FORM, 0, false, &mut out);
            out
        })
    }
    fn walk(&self, n: N, up: i64, depth: usize, inner: bool, out: &mut Vec<Element>) {
        let tag = n.tag_name().name();
        let id = if out.is_empty() { FORM } else { number(n).unwrap_or(i64::MIN) };
        let at = out.len();
        out.push(Element {
            id, tag: tag.into(), name: n.attribute("name").unwrap_or("").into(), title: child(n, "Title").map(|t| words(t, &self.lang)).unwrap_or_default(), path: txt(n, "DataPath"), command: txt(n, "CommandName"),
            up, depth, kids: false, inner, seen: txt(n, "Visible") != "false", events: events_of(n),
        });
        // an empty menu of an element says nothing
        let own = n.children().filter(|c| match c.tag_name().name() { "AutoCommandBar" => true, "ContextMenu" => child(*c, "ChildItems").is_some(), _ => false });
        for c in own { self.walk(c, id, depth + 1, true, out) }
        for c in child(n, "ChildItems").into_iter().flat_map(|c| c.children()).filter(|c| c.is_element()) { self.walk(c, id, depth + 1, false, out) }
        out[at].kids = out.len() > at + 1;
    }
    pub fn element(&self, id: i64) -> R<Element> { self.tree()?.into_iter().find(|e| e.id == id).ok_or_else(|| t!("Такого элемента в форме уже нет").into()) }
    pub fn attributes(&self) -> R<Vec<Attribute>> { self.look(|root, _| child(root, "Attributes").into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Attribute").map(|a| self.attribute(a)).collect()) }
    pub fn parameters(&self) -> R<Vec<Attribute>> { self.look(|root, _| child(root, "Parameters").into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Parameter").map(|a| self.attribute(a)).collect()) }
    fn attribute(&self, a: N) -> Attribute {
        Attribute {
            name: a.attribute("name").unwrap_or("").into(), title: child(a, "Title").map(|t| words(t, &self.lang)).unwrap_or_default(), types: child(a, "Type").map(Part::read).unwrap_or_default(), main: txt(a, "MainAttribute") == "true", saved: txt(a, "SavedData") == "true",
            cols: child(a, "Columns").into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Column").map(|c| self.attribute(c)).collect(), table: child(a, "Settings").map(|s| txt(s, "MainTable")).unwrap_or_default(),
        }
    }
    pub fn commands(&self) -> R<Vec<Command>> {
        self.look(|root, _| child(root, "Commands").into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Command").map(|c| {
            let said = |t: &str| child(c, t).map(|t| words(t, &self.lang)).unwrap_or_default();
            Command { name: c.attribute("name").unwrap_or("").into(), title: said("Title"), tip: said("ToolTip"), action: txt(c, "Action"), keys: txt(c, "Shortcut") }
        }).collect())
    }
    /// The conditional appearance of the form, as a person reads it.
    pub fn looks(&self) -> R<Vec<Look>> {
        fn sign(t: &str) -> &str { match t { "Equal" => "=", "NotEqual" => "<>", "Greater" => ">", "GreaterOrEqual" => ">=", "Less" => "<", "LessOrEqual" => "<=", "Filled" => t!("заполнено"), "NotFilled" => t!("не заполнено"), "InList" => t!("в списке"), "Contains" => t!("содержит"), t => t } }
        fn test(f: N) -> String {
            let one = |i: N| match txt(i, "comparisonType").as_str() {
                "" => { let any = txt(i, "groupType") == "OrGroup"; let v: Vec<String> = i.children().filter(|c| c.tag_name().name() == "item").map(test_one).collect(); if any { v.join(t!(" или ")) } else { v.join(t!(" и ")) } }
                "Equal" if txt(i, "right") == "true" => txt(i, "left"),
                "Equal" if txt(i, "right") == "false" => t!("не {x}", x = txt(i, "left")),
                c => format!("{} {} {}", txt(i, "left"), sign(c), txt(i, "right")).trim_end().into(),
            };
            fn test_one(i: N) -> String { if txt(i, "comparisonType").is_empty() && child(i, "item").is_some() { test(i) } else { match txt(i, "comparisonType").as_str() { "Equal" if txt(i, "right") == "true" => txt(i, "left"), c => format!("{} {} {}", txt(i, "left"), sign(c), txt(i, "right")).trim_end().into() } } }
            f.children().filter(|c| c.tag_name().name() == "item").map(one).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(t!(" и "))
        }
        self.look(|root, _| {
            let all = child(root, "ConditionalAppearance").or_else(|| child(child(root, "Attributes")?, "ConditionalAppearance"));
            all.into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "item" && txt(*c, "use") != "false").map(|x| Look {
                how: child(x, "appearance").into_iter().flat_map(|a| a.children()).filter(|c| c.tag_name().name() == "item").map(|p| format!("{} {}", title_of(&txt(p, "parameter")).to_lowercase(), child(p, "value").map(|v| { let w = words(v, &self.lang); if w.is_empty() { v.text().unwrap_or("").trim().trim_start_matches("style:").to_string() } else { w } }).unwrap_or_default())).collect::<Vec<_>>().join(", "),
                when: child(x, "filter").map(test).unwrap_or_default(),
                names: child(x, "selection").into_iter().flat_map(|s| s.children()).filter(|c| c.is_element()).map(|i| txt(i, "field")).collect(),
            }).collect()
        })
    }

    // ---- properties ----

    /// The text of a property as a person sees it; empty when the file does not have it.
    pub fn get(&self, id: i64, prop: &str) -> R<String> {
        self.look(|root, _| {
            let n = seek(root, id)?;
            let shape = shape(n.tag_name().name(), prop);
            let Some(p) = child(n, prop) else { return Some(String::new()) };
            Some(match shape { Shape::Words => words(p, &self.lang), Shape::Seen => txt(p, "Common"), Shape::Picture => txt(p, "Ref"), Shape::Whole => t!("задано").into(), _ => p.text().unwrap_or("").trim().into() })
        })?.ok_or_else(|| t!("Такого элемента в форме уже нет").into())
    }
    /// All properties of an element that the file has or may have: the name, the value, how it is kept.
    pub fn properties(&self, id: i64) -> R<Vec<(String, String, Shape)>> {
        self.look(|root, _| {
            let n = seek(root, id)?;
            let tag = n.tag_name().name();
            let mut names: Vec<String> = said::props(tag).map(String::from).collect();
            for c in n.children().filter(|c| c.is_element()) { let t = c.tag_name().name(); if !has(said::PARTS, t) && !names.iter().any(|x| x == t) { names.push(t.into()) } }
            Some(names.into_iter().map(|p| {
                let s = shape(tag, &p);
                let v = child(n, &p).map(|x| match s { Shape::Words => words(x, &self.lang), Shape::Seen => txt(x, "Common"), Shape::Picture => txt(x, "Ref"), Shape::Whole => t!("задано").into(), _ => x.text().unwrap_or("").trim().to_string() }).unwrap_or_default();
                (p, v, s)
            }).collect())
        })?.ok_or_else(|| t!("Такого элемента в форме уже нет").into())
    }
    /// A property; empty or the usual value: the file says nothing of it.
    pub fn set(&mut self, id: i64, prop: &str, value: &str) -> R<()> {
        let s = self.look(|root, _| seek(root, id).map(|n| shape(n.tag_name().name(), prop)))?.ok_or_else(|| t!("Такого элемента в форме уже нет").to_string())?;
        let usual = match s { Shape::Flag(d) => value == if d { "true" } else { "false" }, Shape::Seen => value == "true", Shape::Pick(v) => prop != "Type" && v.split(' ').next() == Some(value), _ => false };
        if s == Shape::Number && !value.is_empty() && value.replace(',', ".").parse::<f64>().is_err() { return Err(t!("Нужно число").into()) }
        if s == Shape::Whole { return Err(t!("Свойство «{prop}» меняется в файле формы", prop = said::ru(prop))) }
        let value = if s == Shape::Number { value.replace(',', ".") } else { value.to_string() };
        self.step(|d| {
            if s == Shape::Words { return d.set_words(|r| seek(r, id), prop, &value) }
            d.set_plain(|r| seek(r, id), prop, if usual { "" } else { &value }, s)
        })
    }
    fn set_plain(&mut self, at: impl for<'a, 'b> Fn(N<'a, 'b>) -> Option<N<'a, 'b>>, prop: &str, value: &str, s: Shape) -> R<()> {
        let to = self.look(|root, body| {
            let n = at(root)?;
            let old = child(n, prop);
            let v = esc(value);
            if let (Some(o), "") = (old, value) {
                // rights of single roles stay
                if let (Shape::Seen, Some(c), true) = (s, child(o, "Common"), o.children().filter(|c| c.is_element()).count() > 1) { return Some((c.first_child().map_or(c.range(), |t| t.range()), "true".into())) }
                return Some(away(body, o));
            }
            if value.is_empty() { return Some((0..0, String::new())) }
            let inner = match s { Shape::Seen => old.map(|o| child(o, "Common")), Shape::Picture => old.map(|o| child(o, "Ref")), _ => Some(old) }.flatten();
            if let Some(t) = inner.and_then(|o| o.first_child()).filter(|t| t.is_text()) { return Some((t.range(), v)) }
            let new = match s { Shape::Seen => format!("<{prop}><xr:Common>{v}</xr:Common></{prop}>"), Shape::Picture => format!("<{prop}><xr:Ref>{v}</xr:Ref><xr:LoadTransparent>true</xr:LoadTransparent></{prop}>"), _ => format!("<{prop}>{v}</{prop}>") };
            let p = pretty(&new, ends(body));
            Some(match old { Some(o) => { let tabs = indent(body, o.range().start); (o.range(), p.join(tabs)) } None => child_at(body, n, prop, order(n.tag_name().name()), p) })
        })?;
        self.put(to)
    }
    /// A text in the language of the form; others stay.
    fn set_words(&mut self, at: impl for<'a, 'b> Fn(N<'a, 'b>) -> Option<N<'a, 'b>>, prop: &str, value: &str) -> R<()> {
        let lang = self.lang.clone();
        let to = self.look(|root, body| {
            let n = at(root)?;
            let old = child(n, prop);
            let mine = old.and_then(|o| o.children().find(|i| i.tag_name().name() == "item" && txt(*i, "lang").eq_ignore_ascii_case(&lang)));
            if value.is_empty() { return Some(match (mine, old) { (Some(i), Some(o)) if o.children().filter(|c| c.is_element()).count() == 1 => { let _ = i; away(body, o) } (Some(i), _) => away(body, i), _ => (0..0, String::new()) }) }
            if let Some(c) = mine.and_then(|i| child(i, "content")) { return Some(match c.first_child() { Some(t) if t.is_text() => (t.range(), esc(value)), _ => (c.range(), format!("<v8:content>{}</v8:content>", esc(value))) }) }
            let item = synonym(&lang, value);
            if let Some(o) = old { return Some(child_at(body, o, "item", "item", pretty(&item, ends(body)))) }
            let more = if prop == "Title" && n.tag_name().name().ends_with("Decoration") { " formatted=\"false\"" } else { "" };
            Some(child_at(body, n, prop, order(n.tag_name().name()), pretty(&format!("<{prop}{more}>{item}</{prop}>"), ends(body))))
        })?;
        self.put(to)
    }
    /// Which method an event calls; `None` takes it away.
    pub fn set_event(&mut self, id: i64, event: &str, method: Option<&str>) -> R<()> {
        if let Some(m) = method { good_name(m)? }
        self.step(|d| {
            let to = d.look(|root, body| {
                let n = seek(root, id)?;
                let all = child(n, "Events");
                let old = all.and_then(|e| e.children().find(|c| c.attribute("name") == Some(event)));
                Some(match (old, method) {
                    (Some(o), Some(m)) => match o.first_child() { Some(t) => (t.range(), esc(m)), None => (o.range(), format!("<Event name=\"{event}\">{}</Event>", esc(m))) },
                    (Some(o), None) => away(body, o),
                    (None, None) => (0..0, String::new()),
                    (None, Some(m)) => {
                        let one = format!("<Event name=\"{event}\">{}</Event>", esc(m));
                        match all { Some(e) => child_at(body, e, "Event", "Event", vec![one]), None => { let tag = n.tag_name().name(); child_at(body, n, "Events", if tag == "Form" { said::TOP } else { order(tag) }, wrapped(vec![one], "Events", ends(body))) } }
                    }
                })
            })?;
            d.put(to)
        })
    }

    // ---- elements ----

    /// Why an element cannot stand there; nothing: it can. `what`: its tag and the path of its data.
    fn refused(all: &[Element], what: (&str, &str), at: Place) -> Option<String> {
        let find = |id: i64| all.iter().find(|e| e.id == id);
        let up = match at { Place::Into(i) => find(i), Place::Before(i) | Place::After(i) => find(i).filter(|e| !e.inner && e.id != FORM).and_then(|e| find(e.up)) };
        let Some(up) = up else { return Some(t!("Сюда нельзя поставить элемент").into()) };
        if !stands(what.0, &up.tag) { return Some(match up.tag.as_str() { "Pages" => t!("В страницах стоят только страницы").into(), "Table" | "ColumnGroup" => t!("В таблице стоят только поля и группы колонок").into(), t if bar(t) => t!("В командной панели стоят только кнопки").into(), _ if what.0 == "Page" => t!("Страница стоит только в страницах").into(), _ => t!("«{name}» не держит такие элементы", name = up.name) }) }
        if !field(what.0) || what.1.is_empty() { return None }
        // a column shows data of the rows of its table and of no other
        let table = std::iter::successors(Some(up), |e| find(e.up).filter(|x| x.id != e.id)).find(|e| e.tag == "Table" || e.id == FORM).filter(|e| e.tag == "Table");
        let of = |p: &str| p.trim_start_matches('~').to_lowercase();
        match table {
            Some(t) if !of(what.1).starts_with(&format!("{}.", of(&t.path))) => Some(t!("Колонка таблицы «{name}» показывает только её данные", name = t.name)),
            None => all.iter().find(|e| e.tag == "Table" && !e.path.is_empty() && of(what.1).starts_with(&format!("{}.", of(&e.path)))).map(|t| t!("Поле показывает строку таблицы «{name}» и стоит только в ней", name = t.name)),
            _ => None,
        }
    }
    /// Whether an element may be moved there.
    pub fn may(&self, id: i64, at: Place) -> R<()> { Self::fits(&self.tree()?, id, at) }
    /// The same for a tree that was read already.
    pub fn fits(all: &[Element], id: i64, at: Place) -> R<()> {
        let Some(e) = all.iter().find(|e| e.id == id).filter(|e| id != FORM && !e.inner) else { return Err(t!("Этот элемент стоит на своём месте").into()) };
        let to = match at { Place::Into(i) | Place::Before(i) | Place::After(i) => i };
        let mut up = Some(to);
        while let Some(i) = up.filter(|i| *i != FORM) { if i == id { return Err(t!("Элемент не встаёт внутрь себя").into()) } up = all.iter().find(|e| e.id == i).map(|e| e.up) }
        Self::refused(all, (&e.tag, &e.path), at).map_or(Ok(()), Err)
    }
    /// Whether something new may stand there.
    pub fn takes(all: &[Element], new: &New, at: Place) -> R<()> {
        let (tag, path) = match new { New::Field { path, tag } => (if tag.is_empty() { "InputField" } else { tag }, path.as_str()), New::Table { .. } => ("Table", ""), New::Button { .. } => ("Button", ""), New::Plain { tag } => (tag.as_str(), "") };
        Self::refused(all, (tag, path), at).map_or(Ok(()), Err)
    }
    fn insert(&mut self, at: Place, p: Piece) -> R<()> {
        let to = self.look(|root, body| {
            let nl = ends(body);
            Some(match at {
                Place::Into(i) => {
                    let n = seek(root, i)?;
                    match child(n, "ChildItems") { Some(c) => child_at(body, c, "", "", p), None => { let tag = n.tag_name().name(); child_at(body, n, "ChildItems", if tag == "Form" { said::TOP } else if bar(tag) { "Autofill ExtendedTooltip ChildItems" } else { order(tag) }, wrapped(p, "ChildItems", nl)) } }
                }
                Place::Before(i) => { let r = seek(root, i)?.range(); let tabs = indent(body, r.start); (r.start..r.start, format!("{}{nl}{tabs}", p.join(tabs))) }
                Place::After(i) => { let r = seek(root, i)?.range(); let tabs = indent(body, r.start); (r.end..r.end, format!("{nl}{tabs}{}", p.join(tabs))) }
            })
        })?;
        self.put(to)
    }
    /// The names all elements have, in lower case, and the last number.
    fn known(&self) -> R<(HashSet<String>, i64)> {
        self.look(|root, _| {
            let mut all = vec![];
            every(root, &mut all);
            (all.iter().filter_map(|n| n.attribute("name")).map(str::to_lowercase).collect(), all.iter().filter_map(|n| number(*n)).max().unwrap_or(0).max(0))
        })
    }
    /// How the platform has called what goes with elements of this form: some dumps are in English.
    fn english(&self) -> bool { self.look(|root, _| { let mut all = vec![]; every(root, &mut all); all.iter().find(|n| n.tag_name().name() == "ExtendedTooltip").and_then(|n| n.attribute("name")).is_some_and(|n| n.ends_with("ExtendedTooltip")) }).unwrap_or(false) }
    /// Adds an element with all that goes with it; its number comes back.
    pub fn add(&mut self, new: &New, at: Place) -> R<i64> {
        let all = self.tree()?;
        Self::takes(&all, new, at)?;
        let up = match at { Place::Into(i) => i, Place::Before(i) | Place::After(i) => all.iter().find(|e| e.id == i).map_or(FORM, |e| e.up) };
        let up = all.iter().find(|e| e.id == up).cloned().ok_or("up")?;
        let mut m = Maker { english: self.english(), lang: self.lang.clone(), ..Default::default() };
        (m.names, m.last) = self.known()?;
        let id = m.last + 1;
        // the name of a column begins with that of its table
        let table = std::iter::successors(Some(&up), |e| all.iter().find(|x| x.id == e.up && x.id != e.id)).find(|e| e.tag == "Table");
        let xml = match new {
            New::Field { path, tag } => m.field(path, tag, table.map_or("", |t| t.name.as_str())),
            New::Button { command } => m.button(command, bar(&up.tag)),
            New::Table { path, cols } => m.table(path, cols),
            New::Plain { tag } => m.plain(tag, &up.tag),
        };
        let p = pretty(&xml, self.nl());
        self.step(|d| d.insert(at, p))?;
        Ok(id)
    }
    /// Removes an element with all that stands in it. The names of elements that still speak of it come back.
    pub fn remove(&mut self, id: i64) -> R<Vec<String>> {
        let all = self.tree()?;
        let e = all.iter().find(|e| e.id == id).ok_or_else(|| t!("Такого элемента в форме уже нет").to_string())?;
        if e.id == FORM || e.inner { return Err(t!("Этот элемент стоит на своём месте").into()) }
        self.step(|d| { let to = d.look(|root, body| seek(root, id).map(|n| away(body, n)))?; d.put(to) })?;
        let low = e.name.to_lowercase();
        let speaks = |x: &&Element| x.command.to_lowercase().starts_with(&format!("form.item.{low}.")) || x.path.to_lowercase().starts_with(&format!("items.{low}."));
        Ok(self.tree()?.iter().filter(speaks).map(|x| x.name.clone()).collect())
    }
    pub fn shift(&mut self, id: i64, at: Place) -> R<()> {
        let all = self.tree()?;
        Self::fits(&all, id, at)?;
        if matches!(at, Place::Before(i) | Place::After(i) if i == id) { return Ok(()) }
        let up = match at { Place::Into(i) => i, Place::Before(i) | Place::After(i) => all.iter().find(|e| e.id == i).map_or(FORM, |e| e.up) };
        let in_bar = all.iter().find(|e| e.id == up).is_some_and(|e| bar(&e.tag));
        self.step(|d| {
            let p = d.look(|root, body| seek(root, id).map(|n| cut_out(body, n)))?.ok_or("id")?;
            let to = d.look(|root, body| seek(root, id).map(|n| away(body, n)))?;
            d.put(to)?;
            d.insert(at, p)?;
            // a button of a bar is another one than that among the fields
            if d.element(id)?.tag == "Button" {
                let other = match (in_bar, d.get(id, "Type")?.as_str()) { (true, "UsualButton") => "CommandBarButton", (true, "Hyperlink") => "CommandBarHyperlink", (false, "CommandBarButton") => "UsualButton", (false, "CommandBarHyperlink") => "Hyperlink", _ => "" };
                if !other.is_empty() { d.set(id, "Type", other)? }
            }
            Ok(())
        })
    }
    /// Where an element goes by one step up or down among its neighbours, out of its group at the edge, into a group beside it.
    pub fn next_place(all: &[Element], id: i64, down: bool) -> Option<Place> {
        let e = all.iter().find(|e| e.id == id).filter(|e| !e.inner && e.id != FORM)?;
        let near: Vec<&Element> = all.iter().filter(|x| x.up == e.up && !x.inner && x.id != FORM).collect();
        let k = near.iter().position(|x| x.id == id)?;
        let beside = if down { near.get(k + 1) } else { k.checked_sub(1).and_then(|k| near.get(k)) };
        let mut to = vec![];
        if let Some(b) = beside {
            // into a group from the side that is nearer
            if holds(&b.tag) { let first = all.iter().find(|x| x.up == b.id && !x.inner && x.id != FORM); to.push(match first { Some(f) if down => Place::Before(f.id), _ => Place::Into(b.id) }) }
            to.push(if down { Place::After(b.id) } else { Place::Before(b.id) });
        } else if e.up != FORM { to.push(if down { Place::After(e.up) } else { Place::Before(e.up) }) }
        to.into_iter().find(|p| Self::fits(all, id, *p).is_ok())
    }
    /// Another name; what goes with the element and what speaks of it follow.
    pub fn rename(&mut self, id: i64, name: &str) -> R<()> {
        good_name(name)?;
        let e = self.element(id)?;
        if id == FORM || e.inner { return Err(t!("Имя этого элемента даёт программа").into()) }
        if e.name == name { return Ok(()) }
        let (names, _) = self.known()?;
        if names.contains(&name.to_lowercase()) && name.to_lowercase() != e.name.to_lowercase() { return Err(t!("Имя «{name}» уже есть", name)) }
        let old = e.name;
        let edits = self.look(|root, _| {
            let n = seek(root, id)?;
            let mut v = vec![(n.attribute_node("name")?.range_value(), name.to_string())];
            fn with(n: N, old: &str, name: &str, v: &mut Vec<(Range<usize>, String)>) {
                for c in n.children().filter(|c| c.is_element() && (has("ContextMenu ExtendedTooltip AutoCommandBar", c.tag_name().name()) || c.tag_name().name().ends_with("Addition"))) {
                    if let Some(a) = c.attribute_node("name") { if let Some(end) = a.value().strip_prefix(old) { v.push((a.range_value(), format!("{name}{end}"))) } }
                    with(c, old, name, v)
                }
            }
            with(n, &old, name, &mut v);
            let low = old.to_lowercase();
            for t in root.descendants().filter(|t| t.is_text()) {
                let (Some(p), Some(x)) = (t.parent(), t.text()) else { continue };
                let after = |begin: &str| { let l = x.to_lowercase(); l.starts_with(&format!("{begin}{low}.")).then(|| x.chars().skip(begin.chars().count() + low.chars().count()).collect::<String>()) };
                let new = match p.tag_name().name() {
                    "CommandName" => after("form.item.").map(|r| format!("Form.Item.{name}{r}")),
                    "CommandSource" if x.to_lowercase() == format!("item.{low}") => Some(format!("Item.{name}")),
                    "UserSettingsGroup" | "CustomSettingsFolder" | "AssociatedTableElementId" if x.to_lowercase() == low => Some(name.into()),
                    "Item" if p.parent().is_some_and(|u| u.tag_name().name() == "AdditionSource") && x.to_lowercase() == low => Some(name.into()),
                    "field" if x.to_lowercase() == low && p.ancestors().any(|a| a.tag_name().name() == "ConditionalAppearance") => Some(name.into()),
                    w if w.ends_with("DataPath") => after("items.").map(|r| format!("{}{name}{r}", &x[..6])),
                    _ => None,
                };
                if let Some(n) = new { v.push((t.range(), esc(&n))) }
            }
            Some(v)
        })?.ok_or("id")?;
        self.step(|d| d.many(edits))
    }
    /// Changes of several places at once.
    fn many(&mut self, mut v: Vec<(Range<usize>, String)>) -> R<()> {
        v.sort_by_key(|x| x.0.start);
        let (Some(from), Some(to)) = (v.first().map(|x| x.0.start), v.last().map(|x| x.0.end)) else { return Ok(()) };
        let mut t = String::new();
        let mut at = from;
        for (r, new) in v { t += &self.body()[at..r.start]; t += &new; at = r.end }
        self.file.put(from..to, &t)
    }

    // ---- attributes, commands, parameters ----

    fn named(&self, s: Section) -> R<Vec<String>> { Ok(match s { Section::Attributes => self.attributes()?.into_iter().map(|a| a.name).collect(), Section::Commands => self.commands()?.into_iter().map(|a| a.name).collect(), Section::Parameters => self.parameters()?.into_iter().map(|a| a.name).collect() }) }
    /// A name nobody has: `Реквизит1`.
    pub fn free(&self, s: Section, base: &str) -> R<String> { let v: Vec<String> = self.named(s)?.iter().map(|n| n.to_lowercase()).collect(); let b = base.to_lowercase(); Ok((1..).map(|k| format!("{base}{k}")).find(|n| !v.contains(&n.to_lowercase()) && !b.is_empty()).unwrap_or_default()) }
    fn unique(&self, s: Section, name: &str, but: &str) -> R<()> {
        good_name(name)?;
        let low = name.to_lowercase();
        if low != but.to_lowercase() && self.named(s)?.iter().any(|n| n.to_lowercase() == low) { return Err(t!("Имя «{name}» уже есть", name)) }
        Ok(())
    }
    /// A new attribute, command or parameter at the end of its section. `action`: the procedure of a command.
    pub fn add_part(&mut self, s: Section, name: &str, types: &[Part], action: &str) -> R<()> {
        self.unique(s, name, "")?;
        let id = self.look(|root, _| child(root, s.all()).into_iter().flat_map(|c| c.children()).filter_map(number).max().unwrap_or(0) + 1)?;
        let (tag, ty) = (s.tag(), if types.is_empty() { "<Type/>".into() } else { format!("<Type>{}</Type>", change::kinds(types)) });
        let xml = match s {
            Section::Attributes => format!("<{tag} name=\"{name}\" id=\"{id}\"><Title>{}</Title>{ty}</{tag}>", synonym(&self.lang, &title_of(name))),
            Section::Parameters => format!("<{tag} name=\"{name}\">{ty}</{tag}>"),
            Section::Commands => format!("<{tag} name=\"{name}\" id=\"{id}\"><Title>{0}</Title><ToolTip>{0}</ToolTip>{1}</{tag}>", synonym(&self.lang, &title_of(name)), if action.is_empty() { String::new() } else { format!("<Action>{action}</Action>") }),
        };
        self.step(|d| {
            let to = d.look(|root, body| {
                let p = pretty(&xml, ends(body));
                Some(match child(root, s.all()) { Some(c) => child_at(body, c, tag, "Attribute ConditionalAppearance", p), None => child_at(body, root, s.all(), said::TOP, wrapped(p, s.all(), ends(body))) })
            })?;
            d.put(to)
        })
    }
    /// The column of an attribute that is a table of values.
    pub fn add_column(&mut self, attr: &str, name: &str, types: &[Part]) -> R<()> {
        good_name(name)?;
        let a = self.attributes()?.into_iter().find(|a| a.name == attr).ok_or("attribute")?;
        if a.cols.iter().any(|c| c.name.to_lowercase() == name.to_lowercase()) { return Err(t!("Имя «{name}» уже есть", name)) }
        self.step(|d| {
            let to = d.look(|root, body| {
                let n = section(root, Section::Attributes, attr)?;
                let all = child(n, "Columns");
                let id = all.into_iter().flat_map(|c| c.children()).filter_map(number).max().unwrap_or(0) + 1;
                let p = pretty(&format!("<Column name=\"{name}\" id=\"{id}\"><Title>{}</Title><Type>{}</Type></Column>", synonym(&d.lang, &title_of(name)), change::kinds(types)), ends(body));
                Some(match all { Some(c) => child_at(body, c, "Column", "Column AdditionalColumns", p), None => child_at(body, n, "Columns", order("Attribute"), wrapped(p, "Columns", ends(body))) })
            })?;
            d.put(to)
        })
    }
    /// Removes an attribute, a command, a parameter, or a column when `col` is given. Elements that show it come back by name: they stay.
    pub fn remove_part(&mut self, s: Section, name: &str, col: Option<&str>) -> R<Vec<String>> {
        let main = s == Section::Attributes && col.is_none() && self.attributes()?.iter().any(|a| a.name == name && a.main);
        if main { return Err(t!("Основной реквизит держит данные формы, его не удаляют").into()) }
        self.step(|d| { let to = d.look(|root, body| { let n = section(root, s, name)?; Some(away(body, match col { Some(c) => column(n, c)?, None => n })) })?; d.put(to) })?;
        let own = match (s, col) { (Section::Commands, _) => format!("form.command.{}", name.to_lowercase()), (_, Some(c)) => format!("{}.{}", name.to_lowercase(), c.to_lowercase()), _ => name.to_lowercase() };
        let speaks = |x: &&Element| { let t = if s == Section::Commands { &x.command } else { &x.path }.to_lowercase(); t == own || t.starts_with(&format!("{own}.")) };
        Ok(if s == Section::Parameters { vec![] } else { self.tree()?.iter().filter(speaks).map(|x| x.name.clone()).collect() })
    }
    /// Another name of an attribute, a command, a parameter or a column; paths of data and buttons follow, the module does not.
    pub fn rename_part(&mut self, s: Section, name: &str, col: Option<&str>, to: &str) -> R<()> {
        if col.is_some() { good_name(to)? } else { self.unique(s, to, name)? }
        let old = match col { Some(c) => format!("{name}.{c}"), None => name.to_string() };
        let new = match col { Some(_) => format!("{name}.{to}"), None => to.to_string() };
        let edits = self.look(|root, _| {
            let n = section(root, s, name)?;
            let n = match col { Some(c) => column(n, c)?, None => n };
            let mut v = vec![(n.attribute_node("name")?.range_value(), to.to_string())];
            if s == Section::Parameters { return Some(v) }
            let low = old.to_lowercase();
            // a path begins with the name; `~` stands before one that has no data
            let moved = |x: &str| { let (tilde, p) = x.strip_prefix('~').map_or(("", x), |p| ("~", p)); let l = p.to_lowercase(); (l == low || l.starts_with(&format!("{low}."))).then(|| format!("{tilde}{new}{}", p.chars().skip(low.chars().count()).collect::<String>())) };
            for t in root.descendants() {
                if t.is_element() && t.tag_name().name() == "AdditionalColumns" { if let Some(a) = t.attribute_node("table") { if let Some(x) = moved(a.value()) { v.push((a.range_value(), x)) } } }
                let (true, Some(p), Some(x)) = (t.is_text(), t.parent(), t.text()) else { continue };
                let tag = p.tag_name().name();
                let x = if s == Section::Commands { if tag == "CommandName" { x.strip_prefix("Form.Command.").filter(|c| c.to_lowercase() == low).map(|_| format!("Form.Command.{new}")) } else { None } }
                    else if tag.ends_with("DataPath") || matches!(tag, "Field" | "ReportResult" | "DetailsData" | "VariantAppearance" | "left") { moved(x) } else { None };
                if let Some(x) = x { v.push((t.range(), esc(&x))) }
            }
            Some(v)
        })?.ok_or_else(|| t!("Такого элемента в форме уже нет").to_string())?;
        self.step(|d| d.many(edits))
    }
    /// The heading, the tooltip, the action of a part, and its types.
    pub fn set_part(&mut self, s: Section, name: &str, col: Option<&str>, prop: &str, value: &str) -> R<()> {
        fn at<'a, 'b>(r: N<'a, 'b>, s: Section, name: &str, col: Option<&str>) -> Option<N<'a, 'b>> { let n = section(r, s, name)?; match col { Some(c) => column(n, c), None => Some(n) } }
        self.step(|d| if matches!(prop, "Title" | "ToolTip") { d.set_words(|r| at(r, s, name, col), prop, value) } else { d.set_plain(|r| at(r, s, name, col), prop, value, Shape::Text) })
    }
    pub fn set_types(&mut self, s: Section, name: &str, col: Option<&str>, types: &[Part]) -> R<()> {
        self.step(|d| {
            let to = d.look(|root, body| {
                let n = section(root, s, name)?;
                let n = match col { Some(c) => column(n, c)?, None => n };
                let p = pretty(&if types.is_empty() { "<Type/>".into() } else { format!("<Type>{}</Type>", change::kinds(types)) }, ends(body));
                Some(match child(n, "Type") { Some(t) => (t.range(), p.join(indent(body, t.range().start))), None => child_at(body, n, "Type", order("Attribute"), p) })
            })?;
            d.put(to)
        })
    }
}

/// Makes new elements: numbers and names go on from those there are.
#[derive(Default)]
struct Maker { names: HashSet<String>, last: i64, english: bool, lang: String }
impl Maker {
    fn id(&mut self) -> i64 { self.last += 1; self.last }
    fn name(&mut self, base: &str) -> String {
        let base: String = base.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
        let base = if base.starts_with(|c: char| c.is_ascii_digit()) || base.is_empty() { format!("Элемент{base}") } else { base };
        let n = std::iter::once(base.clone()).chain((1..).map(|k| format!("{base}{k}"))).find(|n| !self.names.contains(&n.to_lowercase())).unwrap_or(base);
        self.names.insert(n.to_lowercase());
        n
    }
    fn part(&mut self, tag: &str, owner: &str) -> String {
        let end = if self.english { match tag { "AutoCommandBar" => "CommandBar", "SearchStringAddition" => "SearchString", "ViewStatusAddition" => "ViewStatus", "SearchControlAddition" => "SearchControl", t => t } } else { match tag { "ContextMenu" => "КонтекстноеМеню", "ExtendedTooltip" => "РасширеннаяПодсказка", "AutoCommandBar" => "КоманднаяПанель", "SearchStringAddition" => "СтрокаПоиска", "ViewStatusAddition" => "СостояниеПросмотра", _ => "УправлениеПоиском" } };
        let (name, id) = (self.name(&format!("{owner}{end}")), self.id());
        let kind = match tag { "SearchStringAddition" => "SearchStringRepresentation", "ViewStatusAddition" => "ViewStatusRepresentation", "SearchControlAddition" => "SearchControl", _ => return format!("<{tag} name=\"{name}\" id=\"{id}\"/>") };
        format!("<{tag} name=\"{name}\" id=\"{id}\"><AdditionSource><Item>{owner}</Item><Type>{kind}</Type></AdditionSource>{}{}</{tag}>", self.part("ContextMenu", &name), self.part("ExtendedTooltip", &name))
    }
    /// The element with the menu and the tooltip that go with it.
    fn whole(&mut self, tag: &str, name: &str, id: i64, inner: &str) -> String {
        let menu = if field(tag) || tag.ends_with("Decoration") { self.part("ContextMenu", name) } else { String::new() };
        format!("<{tag} name=\"{name}\" id=\"{id}\">{inner}{menu}{}</{tag}>", self.part("ExtendedTooltip", name))
    }
    fn field(&mut self, path: &str, tag: &str, table: &str) -> String {
        let last = path.rsplit('.').next().unwrap_or(path);
        // standard data has English names in paths, a person reads Russian ones
        let ru = STANDARD.iter().find(|x| x.0 == last).map_or(last, |x| x.1);
        let (tag, id) = (if tag.is_empty() { "InputField" } else { tag }, self.id());
        let name = self.name(&format!("{table}{ru}"));
        let more = match tag { "CheckBoxField" => format!("{}<CheckBoxType>Auto</CheckBoxType>", if table.is_empty() { "<TitleLocation>Right</TitleLocation>" } else { "<EditMode>EnterOnInput</EditMode>" }), "InputField" if !table.is_empty() => "<EditMode>EnterOnInput</EditMode>".into(), _ => String::new() };
        self.whole(tag, &name, id, &format!("<DataPath>{}</DataPath>{more}", esc(path)))
    }
    fn button(&mut self, command: &str, bar: bool) -> String {
        let (id, last) = (self.id(), command.rsplit('.').next().unwrap_or(command));
        let name = self.name(last);
        self.whole("Button", &name, id, &format!("<Type>{}</Type><CommandName>{}</CommandName>", if bar { "CommandBarButton" } else { "UsualButton" }, esc(command)))
    }
    fn table(&mut self, path: &str, cols: &[(String, String)]) -> String {
        let id = self.id();
        let name = self.name(lower_last(path).1);
        let own: String = ["ContextMenu", "AutoCommandBar", "ExtendedTooltip", "SearchStringAddition", "ViewStatusAddition", "SearchControlAddition"].iter().map(|t| self.part(t, &name)).collect();
        let cols: String = cols.iter().map(|(p, t)| self.field(p, t, &name)).collect();
        let cols = if cols.is_empty() { cols } else { format!("<ChildItems>{cols}</ChildItems>") };
        format!("<Table name=\"{name}\" id=\"{id}\"><Representation>List</Representation><AutoInsertNewRow>true</AutoInsertNewRow><EnableStartDrag>true</EnableStartDrag><EnableDrag>true</EnableDrag><DataPath>{}</DataPath>{own}{cols}</Table>", esc(path))
    }
    fn plain(&mut self, tag: &str, up: &str) -> String {
        let id = self.id();
        let name = self.name(match tag { "Page" => "Страница", "Pages" => "Страницы", "ColumnGroup" => "ГруппаКолонок", "ButtonGroup" => "ГруппаКнопок", "Popup" => "Подменю", "CommandBar" => "КоманднаяПанель", "LabelDecoration" => "Надпись", "PictureDecoration" => "Картинка", _ => "Группа" });
        let title = synonym(&self.lang, &title_of(&name));
        let inner = match tag {
            "UsualGroup" => format!("<Title>{title}</Title><Group>{}</Group><Behavior>Usual</Behavior><Representation>None</Representation><ShowTitle>false</ShowTitle>", if up == "Form" { "AlwaysHorizontal" } else { "Vertical" }),
            "ColumnGroup" => format!("<Title>{title}</Title><Group>Horizontal</Group>"),
            "LabelDecoration" => format!("<Title formatted=\"false\">{title}</Title>"),
            "Pages" => "<PagesRepresentation>TabsOnTop</PagesRepresentation>".into(),
            "PictureDecoration" => String::new(),
            _ => format!("<Title>{title}</Title>"),
        };
        let all = self.whole(tag, &name, id, &inner);
        // pages without a page show nothing
        if tag == "Pages" { let page = self.plain("Page", "Pages"); return all.replace("</Pages>", &format!("<ChildItems>{page}</ChildItems></Pages>")) }
        all
    }
}

// ---- data ----

/// Standard data as paths name it.
const STANDARD: [(&str, &str); 19] = [("Ref", "Ссылка"), ("Number", "Номер"), ("Date", "Дата"), ("Posted", "Проведен"), ("DeletionMark", "ПометкаУдаления"), ("Code", "Код"), ("Description", "Наименование"), ("Parent", "Родитель"), ("Owner", "Владелец"), ("IsFolder", "ЭтоГруппа"), ("Predefined", "Предопределенный"), ("LineNumber", "НомерСтроки"), ("Period", "Период"), ("Recorder", "Регистратор"), ("Active", "Активность"), ("RecordType", "ВидДвижения"), ("Started", "Стартован"), ("Completed", "Завершен"), ("Executed", "Выполнена")];
fn written(f: &Field) -> String { if f.role == crate::meta::Role::Std { STANDARD.iter().find(|x| x.1.to_lowercase() == f.low).map_or(f.name.clone(), |x| x.0.into()) } else { f.name.clone() } }
/// The usual element for a type.
fn shown_by(f: &Field, list: bool) -> &'static str { if f.ty.boolean && f.ty.count() == 1 { "CheckBoxField" } else if list || f.low == "номерстроки" { "LabelField" } else { "InputField" } }
fn sort(f: &Field) -> char { if f.ty.count() != 1 { ' ' } else if f.ty.num.is_some() { 'n' } else if f.ty.date { 'd' } else if f.ty.boolean { 'b' } else { ' ' } }
fn sort_of(t: &[Part]) -> char { match t { [Part::Num { .. }] => 'n', [Part::Date(_)] => 'd', [Part::Bool] => 'b', _ => ' ' } }
/// What the attributes of a form give to its elements, with the fields of objects and columns of tables.
pub fn data(cfg: &Config, attrs: &[Attribute]) -> Vec<Datum> {
    let mut out: Vec<Datum> = vec![];
    let row = |path: String, name: &str, label: String, tag: &str, sort: char, depth: usize, kids: bool, table: bool| Datum { path, name: name.into(), label, tag: tag.into(), sort, depth, kids, table, must: false, own: depth == 0 };
    for a in attrs {
        let one = match &a.types[..] { [Part::Other(t, _)] => t.rsplit(':').next().unwrap_or(""), _ => "" };
        let (k, n) = one.split_once('.').unwrap_or((one, ""));
        let label = if a.title.is_empty() { crate::ui::label(&a.name) } else { a.title.clone() };
        let object = ["Object", "RecordManager", "RecordSet"].iter().find_map(|e| cfg.find(Kind::by_tag(k.strip_suffix(e)?)?, &n.to_lowercase()));
        let list = k == "DynamicList";
        let of = if list { a.table.split_once('.').and_then(|(k, n)| cfg.find(Kind::by_tag(k)?, &n.to_lowercase())) } else { object };
        let table = list || matches!(k, "ValueTable" | "ValueTree") || k.ends_with("RecordSet");
        let tag = match (&a.types[..], k) { ([Part::Bool], _) => "CheckBoxField", (_, "SpreadsheetDocument") => "SpreadSheetDocumentField", (_, "TextDocument") => "TextDocumentField", (_, "FormattedDocument") => "FormattedDocumentField", _ if table || object.is_some() => "", _ => "InputField" };
        out.push(row(a.name.clone(), &a.name, label, tag, if table { 't' } else { sort_of(&a.types) }, 0, of.is_some() || !a.cols.is_empty(), table));
        if let Some(o) = of.map(|m| &cfg.objects[m]) {
            for f in o.fields.iter().filter(|f| !f.ty.store) { out.push(Datum { must: f.required && !list, ..row(format!("{}.{}", a.name, written(f)), &f.name, f.label(), shown_by(f, list), sort(f), 1, false, false) }) }
            for t in o.tabs.iter().filter(|_| !table) {
                let path = format!("{}.{}", a.name, t.name);
                out.push(row(path.clone(), &t.name, t.label(), "", 't', 1, true, true));
                if !t.fields.iter().any(|f| f.low == "номерстроки") { out.push(row(format!("{path}.LineNumber"), "НомерСтроки", "№".into(), "LabelField", 'n', 2, false, false)) }
                for f in &t.fields { out.push(Datum { must: f.required, ..row(format!("{path}.{}", written(f)), &f.name, f.label(), shown_by(f, false), sort(f), 2, false, false) }) }
            }
        }
        for c in &a.cols { out.push(row(format!("{}.{}", a.name, c.name), &c.name, if c.title.is_empty() { crate::ui::label(&c.name) } else { c.title.clone() }, if c.types == [Part::Bool] { "CheckBoxField" } else { "InputField" }, sort_of(&c.types), 1, false, false)) }
    }
    out
}
impl Datum {
    /// The element that shows it; `None`: an object as a whole is not shown.
    pub fn element(&self, all: &[Datum]) -> Option<New> {
        if !self.table { return (!self.tag.is_empty()).then(|| New::Field { path: self.path.clone(), tag: self.tag.clone() }) }
        let begins = format!("{}.", self.path);
        Some(New::Table { path: self.path.clone(), cols: all.iter().filter(|d| d.path.strip_prefix(&begins).is_some_and(|r| !r.contains('.')) && !matches!(d.name.as_str(), "Ссылка" | "ПометкаУдаления" | "Предопределенный" | "ЭтоГруппа" | "ИмяПредопределенныхДанных")).map(|d| (d.path.clone(), d.tag.clone())).collect() })
    }
}

// ---- the module ----

/// The module with a new procedure and the line, from 1, where its body begins.
#[derive(Clone, PartialEq, Debug)]
pub struct Put { pub code: String, pub line: usize }
/// A name for the procedure of an event that the module does not have yet; `element` is empty for the form.
pub fn method_name(code: &str, element: &str, e: &Event) -> String { crate::route_code::free(code, element, e.ru) }
/// The region of the standards of development where such a procedure stands.
pub fn region(all: &[Element], id: i64) -> String {
    if id == FORM { return "ОбработчикиСобытийФормы".into() }
    let table = std::iter::successors(all.iter().find(|e| e.id == id), |e| all.iter().find(|x| x.id == e.up && x.id != e.id)).find(|e| e.tag == "Table");
    table.map_or("ОбработчикиСобытийЭлементовШапкиФормы".into(), |t| format!("ОбработчикиСобытийЭлементовТаблицыФормы{}", t.name))
}
/// A new procedure in its region; a module without regions gets it after the last one. `at` may be empty: a module of an object knows no client.
pub fn put_method(code: &str, name: &str, at: &str, params: &str, region: &str) -> Put {
    let whole = crate::regions::with_region(code, region);
    let code = whole.as_deref().unwrap_or(code);
    let directive = if at.is_empty() { String::new() } else { format!("&{at}\n") };
    let new = crate::tongue::like(code, format!("{directive}Процедура {name}({params})\n  \nКонецПроцедуры\n"));
    let first = |l: &str| l.trim_start().split(|c: char| c.is_whitespace()).next().unwrap_or("").to_lowercase();
    let (mut from, mut deep, mut end) = (0, None, None);
    for l in code.split_inclusive('\n') {
        let word = first(l);
        match deep {
            None if matches!(word.as_str(), "#область" | "#region" | "#soha") && l.trim_start().split_whitespace().nth(1).is_some_and(|n| n.to_lowercase() == region.to_lowercase()) => deep = Some(1),
            Some(d) if matches!(word.as_str(), "#область" | "#region" | "#soha") => deep = Some(d + 1),
            Some(d) if matches!(word.as_str(), "#конецобласти" | "#endregion" | "#sohatamom") => { if d == 1 { end = Some(from); break } deep = Some(d - 1) }
            _ => {}
        }
        from += l.len();
    }
    let mut last = 0;
    let mut to = 0;
    for l in code.split_inclusive('\n') { to += l.len(); if matches!(first(l).split(['/', ';']).next().unwrap_or(""), "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom") { last = to } }
    let cut = end.unwrap_or(if last > 0 { last } else { code.len() });
    let (a, b) = (code[..cut].trim_end(), &code[cut..]);
    let gap = if a.is_empty() { "" } else { "\n\n" };
    let after = if b.trim().is_empty() { "" } else if b.starts_with(['\n', '\r']) { "" } else { "\n" };
    let head = format!("{a}{gap}");
    Put { line: head.matches('\n').count() + if at.is_empty() { 2 } else { 3 }, code: format!("{head}{new}{after}{b}") }
}
