//! Two dumps of a configuration side by side: a tree of what differs, from objects down to properties, modules and rights.
//! Objects are matched by their uuid, then by kind and name, so a renamed object is one change. `merge.rs` puts the chosen changes into the first dump.
use crate::compare_side::{self, Opened, Other, Progress};
use crate::fast::together;
use crate::join::{methods, three, Joined};
use crate::meta::{child, parse, txt, Kind, N};
use crate::tr::tr;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::SystemTime;

type R<T> = Result<T, String>;

/// `Added`: only the other side has it. `Removed`: only ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark { Added, Removed, Changed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What { Object, Property, /** An attribute, a table, a command. */ Part, Form, Template, Module, Right, Predefined, File }
/// Who has made the change since the common ancestor; `Nobody`: there is no ancestor to tell it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who { Nobody, Own, Other, Both }

/// What taking a node does to our dump. Paths are from its top with `/`, ranges are in the text of the file without its mark.
#[derive(Clone, Debug)]
pub(crate) enum At {
    /// Nodes under it do the work.
    Up,
    /// `wrap`: the element these children need around them, because our file has none.
    Xml { file: String, range: Range<usize>, text: String, wrap: Option<&'static str> },
    /// A file comes, goes or is written over.
    File,
    /// An object, a form or a template with its line in `list`.
    Listed { list: String, tag: String, name: String },
    Rename { list: String, tag: String, path: String, old: String, new: String },
}
/// A file in both dumps.
#[derive(Clone, Debug)]
pub(crate) struct Pair { pub own: String, pub other: Option<String>, /** Ours is there. */ pub here: bool }

/// A line of the tree. `up`: the number of the node it stands under.
#[derive(Clone, Debug)]
pub struct Node {
    pub up: Option<usize>, pub depth: usize, pub mark: Mark, pub what: What, pub who: Who, pub title: String,
    /// The tag of an object or of its part: `Catalog`, `Attribute`.
    pub tag: String,
    /// It has nodes under it and no change of its own.
    pub group: bool,
    /// What a property is on both sides, for people.
    said: Option<[String; 2]>,
    pub(crate) at: At, pub(crate) files: Vec<Pair>, base: Option<String>,
}
/// How many objects of a kind of change there are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts { pub changed: usize, pub added: usize, pub removed: usize, pub same: usize }

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stamp { size: u64, time: SystemTime }
/// An object of a dump; `dir` ends with `/`, `files` are under it. A form is one, too.
#[derive(Clone, Debug)]
pub(crate) struct Unit { pub tag: &'static str, pub ru: &'static str, pub name: String, id: String, pub file: String, dir: String, files: Vec<String> }
pub(crate) struct Side { pub root: PathBuf, pub files: BTreeMap<String, Stamp>, pub units: Vec<Unit> }

pub struct Comparison {
    /// Names of both sides.
    pub names: [String; 2],
    pub nodes: Vec<Node>, pub counts: Counts,
    pub(crate) own: Side, pub(crate) other: Side, base: Option<Side>,
    #[allow(dead_code)] opened: Opened,
}

/// Folders of a dump: the folder, the word of the language, the tag.
pub(crate) fn folders() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    Kind::ALL.into_iter().map(|k| (k.folder(), k.ru(), k.tag())).chain(crate::metadata::OTHERS.iter().map(|o| (o.0, o.1, o.2)))
}
/// Parts of an object with files of their own: the folder, the tag, the word.
const INNER: [(&str, &str, &str); 3] = [("Forms/", "Form", "Форма"), ("Templates/", "Template", "Макет"), ("Recalculations/", "Recalculation", "Перерасчет")];

impl Side {
    pub(crate) fn scan(root: &Path) -> R<Self> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Stamp>) -> R<()> {
            let bad = |e: std::io::Error| format!("{}: {e}", dir.display());
            for e in std::fs::read_dir(dir).map_err(bad)? {
                let e = e.map_err(bad)?;
                let (p, name) = (e.path(), e.file_name());
                if name.to_string_lossy().starts_with('.') { continue }
                let m = e.metadata().map_err(bad)?;
                if m.is_dir() { walk(root, &p, out)?; continue }
                // numbers of versions of files, they mean nothing in another dump
                if !m.is_file() || name == "ConfigDumpInfo.xml" { continue }
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.insert(rel, Stamp { size: m.len(), time: m.modified().unwrap_or(SystemTime::UNIX_EPOCH) });
            }
            Ok(())
        }
        let mut files = BTreeMap::new();
        walk(root, root, &mut files)?;
        let mut s = Self { root: root.into(), files, units: vec![] };
        s.units = s.objects();
        Ok(s)
    }
    fn objects(&self) -> Vec<Unit> {
        let known: HashMap<&str, (&'static str, &'static str)> = folders().map(|f| (f.0, (f.1, f.2))).collect();
        let mut found: Vec<(&str, String, &'static str, &'static str)> = vec![];
        for f in self.files.keys() {
            let Some(stem) = f.strip_suffix(".xml") else { continue };
            let p: Vec<&str> = stem.split('/').collect();
            let Some((ru, tag)) = known.get(p[0]) else { continue };
            // subsystems stand under each other: `Subsystems/А/Subsystems/Б.xml`
            let deep = p.len() % 2 == 0 && p[0] == "Subsystems" && p.iter().step_by(2).all(|x| *x == "Subsystems");
            if p.len() == 2 || deep { found.push((f, p.iter().skip(1).step_by(2).copied().collect::<Vec<_>>().join("."), ru, tag)) }
        }
        together(&found, |(f, name, ru, tag)| self.unit(f, name.clone(), ru, tag))
    }
    fn unit(&self, file: &str, name: String, ru: &'static str, tag: &'static str) -> Unit {
        let dir = format!("{}/", file.trim_end_matches(".xml"));
        let own = |f: &str| !(tag == "Subsystem" && f.starts_with("Subsystems/"));
        let files = self.under(&dir).filter(|f| own(f)).map(Into::into).collect();
        Unit { tag, ru, name, id: self.id(file), file: file.into(), dir, files }
    }
    /// Files of a folder by their names in it.
    fn under<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a str> { self.files.range::<str, _>((std::ops::Bound::Included(dir), std::ops::Bound::Unbounded)).map_while(move |(f, _)| f.strip_prefix(dir)) }
    /// The uuid stands in the first lines.
    fn id(&self, file: &str) -> String {
        use std::io::Read;
        let mut b = vec![];
        let Ok(f) = std::fs::File::open(self.root.join(file)) else { return String::new() };
        let _ = f.take(8192).read_to_end(&mut b);
        let t = String::from_utf8_lossy(&b);
        t.split_once(" uuid=\"").and_then(|x| x.1.get(..36)).unwrap_or("").to_lowercase()
    }
    pub(crate) fn bytes(&self, file: &str) -> R<Vec<u8>> { let p = self.root.join(file); std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display())) }
    /// Without its mark; `None`: it is not a text.
    pub(crate) fn text(&self, file: &str) -> R<Option<String>> { Ok(String::from_utf8(self.bytes(file)?).ok().filter(|t| !t.contains('\0')).map(|t| t.strip_prefix('\u{feff}').map(Into::into).unwrap_or(t))) }
    /// With lines of one kind, as they are compared.
    fn plain(&self, file: &str) -> R<String> { Ok(self.text(file)?.unwrap_or_default().replace("\r\n", "\n")) }
    fn xml(&self, file: &str) -> R<String> { self.text(file)?.ok_or_else(|| t!("{file}: это не текст", file)) }
}
/// The same bytes; sizes are known already.
fn equal(a: &Side, file: &str, b: &Side, with: &str) -> R<bool> {
    if a.files.get(file).map(|s| s.size) != b.files.get(with).map(|s| s.size) { return Ok(false) }
    Ok(a.bytes(file)? == b.bytes(with)?)
}
/// The same object to the last byte.
fn alike(a: &Side, x: &Unit, b: &Side, y: &Unit) -> R<bool> {
    if x.files != y.files || !equal(a, &x.file, b, &y.file)? { return Ok(false) }
    for f in &x.files { if !equal(a, &format!("{}{f}", x.dir), b, &format!("{}{f}", y.dir))? { return Ok(false) } }
    Ok(true)
}
/// Pairs by uuid, then by name. What stays alone has `None` on the other side.
fn match_units(a: &[Unit], b: &[Unit]) -> Vec<(Option<usize>, Option<usize>)> {
    let ids: HashMap<(&str, &str), usize> = b.iter().enumerate().filter(|x| !x.1.id.is_empty()).map(|(n, u)| ((u.tag, u.id.as_str()), n)).collect();
    let names: HashMap<(&str, String), usize> = b.iter().enumerate().map(|(n, u)| ((u.tag, u.name.to_lowercase()), n)).collect();
    let mut taken = HashSet::new();
    let mut with: Vec<Option<usize>> = a.iter().map(|u| ids.get(&(u.tag, u.id.as_str())).copied().filter(|n| taken.insert(*n))).collect();
    for (u, w) in a.iter().zip(&mut with) { if w.is_none() { *w = names.get(&(u.tag, u.name.to_lowercase())).copied().filter(|n| taken.insert(*n)) } }
    let mut all: Vec<_> = with.into_iter().enumerate().map(|(n, w)| (Some(n), w)).collect();
    all.extend((0..b.len()).filter(|n| !taken.contains(n)).map(|n| (None, Some(n))));
    all
}

/// A node with those under it.
struct Grown { node: Node, kids: Vec<Grown> }
impl Grown {
    fn of(mark: Mark, what: What, who: Who, title: String, at: At) -> Self { Self { node: Node { up: None, depth: 0, mark, what, who, title, tag: String::new(), group: false, said: None, at, files: vec![], base: None }, kids: vec![] } }
    fn tag(mut self, tag: &str) -> Self { self.node.tag = tag.into(); self }
    fn files(mut self, files: Vec<Pair>) -> Self { self.node.files = files; self }
    fn said(mut self, own: String, other: String) -> Self { self.node.said = Some([own, other]); self }
    fn group(what: What, title: String, tag: &str, files: Vec<Pair>, kids: Vec<Grown>) -> Self {
        let mut g = Self::of(Mark::Changed, what, Who::Nobody, title, At::Up).tag(tag).files(files);
        (g.node.group, g.kids) = (true, kids);
        g
    }
    fn put(self, up: Option<usize>, depth: usize, out: &mut Vec<Node>) {
        let n = out.len();
        out.push(Node { up, depth, ..self.node });
        self.kids.into_iter().for_each(|k| k.put(Some(n), depth + 1, out));
    }
}

/// The element as it means, whatever its indents and prefixes are.
fn canon(n: N, out: &mut String) {
    out.push('<');
    out.push_str(n.tag_name().name());
    let mut a: Vec<_> = n.attributes().map(|a| (a.name(), a.value())).collect();
    a.sort_unstable();
    for (k, v) in a { out.push(' '); out.push_str(k); out.push('='); out.push_str(&whole(n, v)) }
    out.push('>');
    let simple = !n.children().any(|c| c.is_element());
    for c in n.children() {
        if c.is_element() { canon(c, out) } else if c.is_text() { let t = c.text().unwrap_or(""); if simple { out.push_str(&whole(n, t)) } else { out.push_str(t.trim()) } }
    }
    out.push_str("</>");
}
/// `d5p1:CatalogRef.Товары` with the address of the prefix in its place.
fn whole(n: N, t: &str) -> String {
    let Some((prefix, rest)) = t.split_once(':') else { return t.into() };
    match n.lookup_namespace_uri(Some(prefix)) { Some(uri) if !prefix.is_empty() => format!("{{{uri}}}{rest}"), _ => t.into() }
}
fn meaning(n: N) -> String { let mut t = String::new(); canon(n, &mut t); t }
/// What a person reads: the value itself, the text in each language, else the XML without its indent.
fn shown(n: N, text: &str) -> String {
    if !n.children().any(|c| c.is_element()) { return n.text().unwrap_or("").into() }
    let items: Vec<N> = n.children().filter(|c| c.is_element()).collect();
    if items.iter().all(|i| i.tag_name().name() == "item" && child(*i, "content").is_some()) { return items.iter().map(|i| if items.len() == 1 { txt(*i, "content") } else { format!("{}: {}", txt(*i, "lang"), txt(*i, "content")) }).collect::<Vec<_>>().join("\n") }
    let own = &text[n.range()];
    let deep = own.lines().last().map_or(0, |l| l.len() - l.trim_start_matches('\t').len());
    own.lines().map(|l| l.trim_end().strip_prefix(&"\t".repeat(deep)).unwrap_or(l.trim_end())).collect::<Vec<_>>().join("\n")
}
/// The element for our file: with prefixes that ours does not know, and with its ends of lines.
fn carried(n: N, text: &str, into: N, crlf: bool) -> String {
    let mut t = text[n.range()].replace("\r\n", "\n");
    let head = t.find('>').unwrap_or(0);
    let mut lost = String::new();
    for x in n.namespaces() {
        let Some(p) = x.name() else { continue };
        if p == "xml" || t[..head].contains(&format!("xmlns:{p}=")) || !t.contains(&format!("{p}:")) || into.lookup_namespace_uri(Some(p)) == Some(x.uri()) { continue }
        lost += &format!(" xmlns:{p}=\"{}\"", x.uri());
    }
    let end = 1 + t[1..].find(|c: char| c.is_whitespace() || matches!(c, '>' | '/')).unwrap_or(0);
    t.insert_str(end, &lost);
    if crlf { t.replace('\n', "\r\n") } else { t }
}
/// `Catalog.Товары.Form.Список` → `Справочник.Товары.Форма.Список`
pub(crate) fn in_words(path: &str) -> String {
    let mut p: Vec<String> = path.split('.').map(Into::into).collect();
    if let Some(f) = folders().find(|f| f.2 == p[0]) { p[0] = f.1.into() }
    for x in p.iter_mut().skip(2).step_by(2) { if let Some(w) = crate::metadata::PARTS.iter().find(|w| w.1 == x) { *x = w.0.into() } }
    p.join(".")
}
fn property(tag: &str) -> String { crate::meta_xml::told(tag).map_or_else(|| tag.into(), |t| crate::change::title_of(t)) }
fn module(file: &str) -> Option<&'static str> {
    let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
    Some(match name {
        "ObjectModule.bsl" => t!("Модуль объекта"), "ManagerModule.bsl" => t!("Модуль менеджера"), "RecordSetModule.bsl" => t!("Модуль набора записей"), "ValueManagerModule.bsl" => t!("Модуль менеджера значения"),
        "CommandModule.bsl" => t!("Модуль команды"), "ManagedApplicationModule.bsl" => t!("Модуль приложения"), "OrdinaryApplicationModule.bsl" => t!("Модуль обычного приложения"), "SessionModule.bsl" => t!("Модуль сеанса"),
        "ExternalConnectionModule.bsl" => t!("Модуль внешнего соединения"), "Module.bsl" if dir.ends_with("Form") => t!("Модуль формы"), x if x.ends_with(".bsl") => t!("Модуль"),
        _ => return None,
    })
}
/// The title of a file of an object.
fn file_title(file: &str) -> String {
    if let Some(m) = module(file) { return match file.strip_prefix("Commands/").and_then(|f| f.split_once('/')) { Some((c, _)) => format!("{m} «{c}»"), None => m.into() } }
    let name = file.strip_prefix("Ext/").unwrap_or(file);
    match name {
        "Form.xml" => t!("Элементы формы").into(), "Rights.xml" => t!("Права").into(), "Predefined.xml" => t!("Предопределённые").into(), "Schedule.xml" => t!("Расписание").into(), "Flowchart.xml" => t!("Карта маршрута").into(),
        "CommandInterface.xml" => t!("Командный интерфейс").into(), "Content.xml" => t!("Состав").into(),
        _ if name.starts_with("Template.") => t!("Содержимое макета").into(),
        _ if name.starts_with("Help") => t!("Справка, {name}", name = name.rsplit('/').next().unwrap_or(name)),
        _ => name.into(),
    }
}
/// Since the ancestor. `None`: this side does not have it.
fn who(base: Option<Option<&str>>, own: Option<&str>, other: Option<&str>) -> Who {
    match base { None => Who::Nobody, Some(b) if b == own => Who::Other, Some(b) if b == other => Who::Own, _ => Who::Both }
}

struct Sides<'a> { own: &'a Side, other: &'a Side, base: Option<&'a Side> }
/// One XML file in both dumps, and in the ancestor when it is there.
struct Files<'a, 'b> { file: &'a str, own: &'a str, other: &'a str, crlf: bool, root: N<'a, 'b> }
type Key = (String, String);
impl Files<'_, '_> {
    /// Children of two elements that stand for the same: they are paired by `key`, and `same` tells the pairs apart.
    /// `wrap`: our element for them; it is made after `after` when we have none.
    #[allow(clippy::too_many_arguments)]
    fn children(&self, own: Option<N>, other: Option<N>, base: Option<Option<N>>, wrap: Option<(&'static str, Range<usize>)>, keys: &dyn Fn(N) -> Option<Vec<Key>>, make: &mut dyn FnMut(Mark, Who, N, Option<N>, Option<N>, At) -> Option<Grown>) -> Vec<Grown> {
        let list = |n: Option<N<'_, '_>>| -> Vec<Vec<Key>> { n.map_or(vec![], |n| n.children().filter(|c| c.is_element()).filter_map(keys).collect()) };
        fn nodes<'x, 'y>(n: Option<N<'x, 'y>>, keys: &dyn Fn(N) -> Option<Vec<Key>>) -> Vec<N<'x, 'y>> { n.map_or(vec![], |n| n.children().filter(|c| c.is_element() && keys(*c).is_some()).collect()) }
        /// The first by which a pair is found: its number, then its name.
        fn find(k: &[Key], all: &HashMap<&Key, usize>) -> Option<usize> { k.iter().find_map(|k| all.get(k).copied()) }
        fn index(v: &[Vec<Key>]) -> HashMap<&Key, usize> { let mut m = HashMap::new(); v.iter().enumerate().for_each(|(n, k)| k.iter().for_each(|k| { m.entry(k).or_insert(n); })); m }
        let (a, b) = (nodes(own, keys), nodes(other, keys));
        let (ka, kb, kz) = (list(own), list(other), base.map(list));
        let (ia, ib, iz) = (index(&ka), index(&kb), kz.as_ref().map(|k| index(k)));
        let z = base.map(|n| nodes(n, keys));
        let old = |k: &[Key]| -> Option<Option<N>> { let i = iz.as_ref()?; Some(find(k, i).map(|n| z.as_ref().unwrap()[n])) };
        let said = |n: Option<Option<N>>| n.map(|n| n.map(meaning));

        let mut out = vec![];
        for (n, k) in a.iter().zip(&ka) {
            let pair = find(k, &ib).map(|m| b[m]);
            let was = said(old(k));
            let was = was.as_ref().map(Option::as_deref);
            let mine = meaning(*n);
            let (mark, new) = match pair {
                Some(m) => { let theirs = meaning(m); if theirs == mine { continue } (Mark::Changed, Some((m, theirs))) }
                None => (Mark::Removed, None),
            };
            let w = who(was, Some(&mine), new.as_ref().map(|x| x.1.as_str()));
            let at = match &new {
                Some((m, _)) => At::Xml { file: self.file.into(), range: n.range(), text: carried(*m, self.other, *n, self.crlf), wrap: None },
                None => At::Xml { file: self.file.into(), range: line(self.own, n.range()), text: String::new(), wrap: None },
            };
            out.extend(make(mark, w, *n, Some(*n), new.map(|x| x.0), at));
        }
        for (i, (n, k)) in b.iter().zip(&kb).enumerate() {
            if find(k, &ia).is_some() { continue }
            let was = said(old(k));
            let theirs = meaning(*n);
            let w = who(was.as_ref().map(Option::as_deref), None, Some(&theirs));
            // after the nearest one before it that we have, too
            let before = kb[..i].iter().rev().find_map(|k| find(k, &ia)).map(|m| a[m]);
            let text = carried(*n, self.other, own.unwrap_or(self.root), self.crlf);
            let nl = if self.crlf { "\r\n" } else { "\n" };
            let at = match (before, own.filter(|o| o.children().any(|c| c.is_element())), &wrap) {
                (Some(p), ..) => At::Xml { file: self.file.into(), range: p.range().end..p.range().end, text: format!("{nl}{}{text}", indent(self.own, p.range().start)), wrap: None },
                (None, Some(o), _) => { let first = o.children().find(|c| c.is_element()).map_or(o.range().end, |c| c.range().start); At::Xml { file: self.file.into(), range: first..first, text: format!("{text}{nl}{}", indent(self.own, first)), wrap: None } }
                (None, None, Some((tag, range))) => At::Xml { file: self.file.into(), range: own.map_or(range.clone(), |o| o.range()), text, wrap: Some(tag) },
                (None, None, None) => match own { Some(o) => At::Xml { file: self.file.into(), range: o.range(), text, wrap: Some("") }, None => continue },
            };
            out.extend(make(Mark::Added, w, *n, None, Some(*n), at));
        }
        out
    }
}
/// Tabs before the line where something begins.
pub(crate) fn indent(t: &str, at: usize) -> String { t[..at].rsplit('\n').next().unwrap_or("").chars().take_while(|c| *c == '\t').collect() }
/// An element goes with its line.
fn line(t: &str, r: Range<usize>) -> Range<usize> {
    let from = t[..r.start].trim_end_matches(['\t', ' ']).len();
    match t[..from].strip_suffix('\n') { Some(b) => b.strip_suffix('\r').unwrap_or(b).len()..r.end, None => r }
}
/// The object a file is about.
fn body<'a, 'b>(d: &'a roxmltree::Document<'b>) -> Option<N<'a, 'b>> { d.root_element().children().find(|c| c.is_element()) }
fn named(n: N) -> String { child(n, "Properties").map(|p| txt(p, "Name")).unwrap_or_default() }

impl Sides<'_> {
    /// Changes of an object both sides have.
    fn object(&self, a: &Unit, b: &Unit, base: Option<&Unit>, list: &str) -> R<Vec<Grown>> {
        if alike(self.own, a, self.other, b)? { return Ok(vec![]) }
        let mut out = vec![];
        // files of commands that come or go do it with their command
        let mut gone: Vec<String> = vec![];
        if !equal(self.own, &a.file, self.other, &b.file)? { out = self.head(a, b, base, list, &mut gone)? }
        let (mut other_files, mut own_files): (Vec<&str>, Vec<&str>) = (b.files.iter().map(String::as_str).collect(), a.files.iter().map(String::as_str).collect());

        for (folder, tag, ru) in INNER {
            let inside = |s: &Side, u: &Unit| -> Vec<Unit> { u.files.iter().filter_map(|f| f.strip_prefix(folder)?.strip_suffix(".xml").filter(|n| !n.contains('/'))).map(|n| s.unit(&format!("{}{folder}{n}.xml", u.dir), n.into(), ru, tag)).collect() };
            let (x, y) = (inside(self.own, a), inside(self.other, b));
            let z = base.zip(self.base).map(|(u, s)| inside(s, u));
            for (i, k) in match_units(&x, &y) {
                let made = self.pair(i.map(|i| &x[i]), k.map(|k| &y[k]), z.as_deref(), &a.file, &format!("{}{folder}", a.dir))?;
                out.extend(made);
            }
            other_files.retain(|f| !f.starts_with(folder));
            own_files.retain(|f| !f.starts_with(folder));
        }
        let free = |f: &&str| !gone.iter().any(|g| f.starts_with(g.as_str()));
        let mut all: Vec<&str> = own_files.into_iter().filter(free).chain(other_files.into_iter().filter(free)).collect();
        all.sort_unstable();
        all.dedup();
        for f in all {
            let pair = |u: &Unit, s: &Side| Some(format!("{}{f}", u.dir)).filter(|p| s.files.contains_key(p));
            let old = base.zip(self.base).map(|(u, s)| pair(u, s));
            out.extend(self.file(f, &format!("{}{f}", a.dir), pair(a, self.own).is_some(), pair(b, self.other), old)?);
        }
        Ok(out)
    }
    /// An object, or a form of one, on one side or on both.
    fn pair(&self, a: Option<&Unit>, b: Option<&Unit>, bases: Option<&[Unit]>, list: &str, dir: &str) -> R<Option<Grown>> {
        let Some(u) = a.or(b) else { return Ok(None) };
        let old = bases.map(|all| all.iter().find(|x| x.tag == u.tag && !x.id.is_empty() && x.id == u.id).or_else(|| all.iter().find(|x| x.tag == u.tag && x.name.eq_ignore_ascii_case(&u.name))));
        let what = match u.tag { "Form" => What::Form, "Template" => What::Template, _ => What::Object };
        let title = |u: &Unit| if INNER.iter().any(|i| i.1 == u.tag) { format!("{} «{}»", tr(u.ru), u.name) } else { format!("{}.{}", u.ru, u.name) };
        let short = |u: &Unit| u.name.rsplit('.').next().unwrap_or("").to_string();
        let (Some(a), Some(b)) = (a, b) else {
            let (mark, s) = if a.is_some() { (Mark::Removed, self.own) } else { (Mark::Added, self.other) };
            // the side that has it: as it was in the ancestor, or changed
            let w = match old { None => Who::Nobody, Some(None) => if mark == Mark::Added { Who::Other } else { Who::Own }, Some(Some(z)) => match (alike(s, u, self.base.unwrap_or(s), z)?, mark) { (false, _) => Who::Both, (true, Mark::Added) => Who::Own, (true, _) => Who::Other } };
            // nested subsystems keep their places
            let (list, dir) = match u.file.rsplit_once("/Subsystems/") { Some((up, _)) if u.tag == "Subsystem" => (format!("{up}.xml"), format!("{up}/Subsystems/")), _ => (list.into(), if dir.is_empty() { format!("{}/", u.file.split('/').next().unwrap_or("")) } else { dir.into() }) };
            let to = |f: &str| if a.is_some() { f.to_string() } else { format!("{dir}{}", &f[u.file.len() - short(u).len() - 4..]) };
            let files = std::iter::once(u.file.clone()).chain(u.files.iter().map(|f| format!("{}{f}", u.dir))).map(|f| Pair { own: to(&f), other: a.is_none().then_some(f), here: a.is_some() }).collect();
            return Ok(Some(Grown::of(mark, what, w, title(u), At::Listed { list, tag: u.tag.into(), name: short(u) }).tag(u.tag).files(files)));
        };
        let kids = self.object(a, b, old.flatten(), list)?;
        if kids.is_empty() { return Ok(None) }
        let title = if a.name == b.name { title(a) } else { format!("{} → {}", title(a), b.name) };
        Ok(Some(Grown::group(what, title, a.tag, vec![Pair { own: a.file.clone(), other: Some(b.file.clone()), here: true }], kids)))
    }
    /// Properties and parts in the file of an object.
    fn head(&self, a: &Unit, b: &Unit, base: Option<&Unit>, list: &str, gone: &mut Vec<String>) -> R<Vec<Grown>> {
        let (own, other) = (self.own.xml(&a.file)?, self.other.xml(&b.file)?);
        let old = match base.zip(self.base) { Some((u, s)) => Some(s.xml(&u.file)?), None => None };
        let (x, y) = (parse(&self.own.root.join(&a.file), &own)?, parse(&self.other.root.join(&b.file), &other)?);
        let z = old.as_ref().map(|t| parse(Path::new(&a.file), t)).transpose()?;
        let (Some(x), Some(y)) = (body(&x), body(&y)) else { return Err(t!("{path}: нет объекта", path = a.file)) };
        let f = Files { file: &a.file, own: &own, other: &other, crlf: own.contains("\r\n"), root: x };
        let mut out = self.properties(&f, x, y, z.as_ref().map(body));
        // the name of an object is the name of its files, too
        for g in &mut out {
            if let (true, At::Xml { .. }) = (g.node.tag == "Name", &g.node.at) {
                let path = match list { "Configuration.xml" => format!("{}.{}", a.tag, if a.tag == "Subsystem" { a.name.replace('.', ".Subsystem.") } else { a.name.clone() }), _ => { let up = list.trim_end_matches(".xml").split('/').next_back().unwrap_or(""); let kind = folders().find(|k| list.starts_with(&format!("{}/", k.0))).map_or("", |k| k.2); format!("{kind}.{up}.{}.{}", a.tag, a.name) } };
                let short = |u: &Unit| u.name.rsplit('.').next().unwrap_or("").to_string();
                let list = match a.file.rsplit_once("/Subsystems/") { Some((up, _)) => format!("{up}.xml"), None => list.into() };
                if a.tag != "Configuration" { g.node.at = At::Rename { list, tag: a.tag.into(), path, old: short(a), new: short(b) } }
            }
        }
        if a.tag != "Configuration" { out.extend(self.parts(&f, x, y, z.as_ref().map(body), &[a, b], gone)) }
        Ok(out)
    }
    fn properties(&self, f: &Files, x: N, y: N, z: Option<Option<N>>) -> Vec<Grown> {
        let of = |n: N| Some(vec![(n.tag_name().name().to_string(), String::new())]);
        let (own, other) = (child(x, "Properties"), child(y, "Properties"));
        f.children(own, other, z.map(|z| z.and_then(|z| child(z, "Properties"))), None, &of, &mut |mark, who, n, a, b, at| {
            let tag = n.tag_name().name();
            Some(Grown::of(mark, What::Property, who, property(tag), at).tag(tag).said(a.map(|n| shown(n, f.own)).unwrap_or_default(), b.map(|n| shown(n, f.other)).unwrap_or_default()))
        })
    }
    fn parts(&self, f: &Files, x: N, y: N, z: Option<Option<N>>, units: &[&Unit; 2], gone: &mut Vec<String>) -> Vec<Grown> {
        let of = |n: N| {
            // names without properties are lines of a list: their objects have files
            child(n, "Properties")?;
            let tag = n.tag_name().name().to_string();
            Some(n.attribute("uuid").map(|u| (tag.clone(), u.to_lowercase())).into_iter().chain([(tag, format!(" {}", named(n).to_lowercase()))]).collect())
        };
        let inside = |n: N| -> usize { child(n, "Properties").map_or(n.range().end, |p| p.range().end) };
        let wrap = Some(("ChildObjects", inside(x)..inside(x)));
        let mut lost = vec![];
        let made = f.children(child(x, "ChildObjects"), child(y, "ChildObjects"), z.map(|z| z.and_then(|z| child(z, "ChildObjects"))), wrap, &of, &mut |mark, who, n, a, b, at| {
            let (tag, name) = (n.tag_name().name().to_string(), named(n));
            let word = crate::metadata::PARTS.iter().find(|p| p.1 == tag).map_or(tag.as_str(), |p| p.0);
            let title = format!("{} «{name}»", crate::change::title_of(tr(word)));
            if let (Some(a), Some(b)) = (a, b) {
                let old = z.map(|z| z.and_then(|z| child(z, "ChildObjects")).and_then(|c| { let k = of(a)?; c.children().find(|x| of(*x).is_some_and(|m| m.iter().any(|m| k.contains(m)))) }));
                let mut kids = self.properties(f, a, b, old);
                kids.extend(self.parts(f, a, b, old, units, &mut vec![]));
                // numbers of types are all that differs
                if kids.is_empty() { return None }
                let (x, y) = (named(a), named(b));
                return Some(Grown::group(What::Part, if x == y { title } else { format!("{title} → {y}") }, &tag, vec![], kids).said(shown(a, f.own), shown(b, f.other)))
            }
            let mut g = Grown::of(mark, What::Part, who, title, at).tag(&tag).said(a.map(|n| shown(n, f.own)).unwrap_or_default(), b.map(|n| shown(n, f.other)).unwrap_or_default());
            if tag == "Command" {
                let dir = format!("Commands/{name}/");
                let u = units[b.is_some() as usize];
                g.node.files = u.files.iter().filter(|f| f.starts_with(&dir)).map(|f| Pair { own: format!("{}{f}", units[0].dir), other: b.is_some().then(|| format!("{}{f}", u.dir)), here: a.is_some() }).collect();
                lost.push(dir);
            }
            Some(g)
        });
        gone.extend(lost);
        made
    }
    /// A file of an object that is not described in its XML. `old`: the place in the ancestor.
    fn file(&self, name: &str, own: &str, here: bool, other: Option<String>, old: Option<Option<String>>) -> R<Option<Grown>> {
        let mark = match (here, &other) { (true, Some(_)) => Mark::Changed, (true, None) => Mark::Removed, _ => Mark::Added };
        if let (Mark::Changed, Some(o)) = (mark, &other) { if equal(self.own, own, self.other, o)? { return Ok(None) } }
        let texts = |s: &Side, f: &str| -> R<Vec<u8>> { let b = s.bytes(f)?; Ok(match String::from_utf8(b) { Ok(t) => t.trim_start_matches('\u{feff}').replace("\r\n", "\n").into_bytes(), Err(x) => x.into_bytes() }) };
        let (a, b) = (if here { Some(texts(self.own, own)?) } else { None }, other.as_ref().map(|o| texts(self.other, o)).transpose()?);
        if a == b { return Ok(None) }
        let z = match (&old, self.base) { (Some(f), Some(s)) => Some(f.as_ref().map(|f| texts(s, f)).transpose()?), _ => None };
        let w = match &z { None => Who::Nobody, Some(z) if *z == a => Who::Other, Some(z) if *z == b => Who::Own, _ => Who::Both };
        let what = if name.ends_with(".bsl") { What::Module } else { What::File };
        let pair = Pair { own: own.into(), other: other.clone(), here };

        // lists of rights and of predefined items are compared line by line
        let entries = match name { "Ext/Rights.xml" => Some(What::Right), "Ext/Predefined.xml" => Some(What::Predefined), _ => None };
        if let (Some(entry), Some(o), true) = (entries, &other, here) {
            let (x, y) = (self.own.xml(own)?, self.other.xml(o)?);
            let z = match (&old, self.base) { (Some(Some(f)), Some(s)) => Some(s.xml(f)?), _ => None };
            let kids = entries_of(own, &x, &y, z.as_deref(), entry)?;
            return Ok((!kids.is_empty()).then(|| Grown::group(What::File, file_title(name), "", vec![pair], kids)))
        }
        let mut g = Grown::of(mark, what, w, file_title(name), At::File).files(vec![pair]);
        g.node.base = old.flatten();
        Ok(Some(g))
    }
}
/// Lines of `Rights.xml` or `Predefined.xml`: an object with its rights, an item with those under it.
fn entries_of(file: &str, own: &str, other: &str, base: Option<&str>, what: What) -> R<Vec<Grown>> {
    let (x, y) = (parse(Path::new(file), own)?, parse(Path::new(file), other)?);
    let z = base.map(|t| parse(Path::new(file), t)).transpose()?;
    let of = |n: N| { let tag = n.tag_name().name().to_string(); Some(n.attribute("id").map(|i| (tag.clone(), i.to_lowercase())).into_iter().chain([(tag, format!(" {}", txt(n, "name") + &txt(n, "Name")))]).collect()) };
    let f = Files { file, own, other, crlf: own.contains("\r\n"), root: x.root_element() };
    let bases = z.as_ref().map(|z| Some(z.root_element()));
    Ok(f.children(Some(x.root_element()), Some(y.root_element()), bases, None, &of, &mut |mark, who, n, a, b, at| {
        let name = if what == What::Right { in_words(&txt(n, "name")) } else { txt(n, "Name") };
        let title = if name.is_empty() { n.tag_name().name().into() } else { name };
        Some(Grown::of(mark, what, who, title, at).said(a.map(|n| shown(n, own)).unwrap_or_default(), b.map(|n| shown(n, other)).unwrap_or_default()))
    }))
}

impl Comparison {
    /// Compares the dump in the folder `own` with another one.
    pub fn run(own: &Path, other: &Other, p: &Progress) -> R<Self> {
        if !own.join("Configuration.xml").is_file() { return Err(t!("{path}: здесь нет конфигурации, файла Configuration.xml", path = own.display())) }
        let opened = compare_side::open(own, other, p)?;
        p.begin(t!("Читаю списки файлов"), 0)?;
        let (a, b, z) = std::thread::scope(|s| {
            let (b, z) = (s.spawn(|| Side::scan(&opened.root)), opened.base.as_ref().map(|r| s.spawn(|| Side::scan(r))));
            fn end(t: std::thread::ScopedJoinHandle<R<Side>>) -> R<Side> { t.join().unwrap_or_else(|x| std::panic::resume_unwind(x)) }
            (Side::scan(own), end(b), z.map(end))
        });
        let (a, b, z) = (a?, b?, z.transpose()?);
        let sides = Sides { own: &a, other: &b, base: z.as_ref() };
        let bases = z.as_ref().map(|s| s.units.as_slice());

        let mut pairs = match_units(&a.units, &b.units);
        let order: HashMap<&str, usize> = crate::change::OBJECTS.split(' ').enumerate().map(|(n, t)| (t, n)).collect();
        pairs.sort_by_cached_key(|(i, k)| { let u = i.map(|i| &a.units[i]).or(k.map(|k| &b.units[k])); u.map(|u| (order.get(u.tag).copied().unwrap_or(usize::MAX), u.name.to_lowercase())) });
        p.begin(t!("Сравниваю объекты"), pairs.len())?;
        let made = together(&pairs, |(i, k)| {
            p.go_on()?;
            let r = sides.pair(i.map(|i| &a.units[i]), k.map(|k| &b.units[k]), bases, "Configuration.xml", "");
            p.done.fetch_add(1, Relaxed);
            r
        });

        let mut nodes = vec![];
        let mut counts = Counts::default();
        // what belongs to no object is of the configuration itself
        let whole = |s: &Side| { let mine: HashSet<&str> = folders().map(|f| f.0).collect(); let own = s.files.keys().filter(|f| *f != "Configuration.xml" && !f.split_once('/').is_some_and(|x| mine.contains(x.0))); let files = own.cloned().collect(); Unit { tag: "Configuration", ru: "Конфигурация", name: String::new(), id: String::new(), file: "Configuration.xml".into(), dir: String::new(), files } };
        let kids = sides.object(&whole(&a), &whole(&b), z.as_ref().map(whole).as_ref(), "")?;
        if !kids.is_empty() { counts.changed += 1; Grown::group(What::Object, t!("Конфигурация").into(), "Configuration", vec![Pair { own: "Configuration.xml".into(), other: Some("Configuration.xml".into()), here: true }], kids).put(None, 0, &mut nodes) } else { counts.same += 1 }
        for g in made {
            let Some(g) = g? else { counts.same += 1; continue };
            match g.node.mark { Mark::Added => counts.added += 1, Mark::Removed => counts.removed += 1, Mark::Changed => counts.changed += 1 }
            g.put(None, 0, &mut nodes);
        }
        Ok(Self { names: [t!("Эта конфигурация").into(), other.title()], nodes, counts, own: a, other: b, base: z, opened })
    }
    /// Our files were written anew with what they had: takes their new time. False: they are not the same files, compare again.
    pub(crate) fn renewed(&mut self) -> R<bool> {
        let now = Side::scan(&self.own.root)?;
        let sizes = |s: &Side| s.files.iter().map(|(f, x)| (f.clone(), x.size)).collect::<Vec<_>>();
        if sizes(&now) != sizes(&self.own) { return Ok(false) }
        self.own.files = now.files;
        Ok(true)
    }
    /// Whether the common ancestor is known.
    pub fn traced(&self) -> bool { self.base.is_some() }
    /// Numbers of the nodes right under a node.
    pub fn under(&self, n: usize) -> impl Iterator<Item = usize> + '_ { (n + 1..self.nodes.len()).take_while(move |k| self.nodes[*k].depth > self.nodes[n].depth).filter(move |k| self.nodes[*k].up == Some(n)) }
    /// Numbers of the changes in a node, itself if it is one.
    pub fn leaves(&self, n: usize) -> impl Iterator<Item = usize> + '_ { (n..self.nodes.len()).enumerate().take_while(move |(i, k)| *i == 0 || self.nodes[*k].depth > self.nodes[n].depth).map(|x| x.1).filter(|k| !self.nodes[*k].group) }
    /// The object a node is in.
    pub fn top(&self, n: usize) -> usize { let mut n = n; while let Some(u) = self.nodes[n].up { n = u } n }
    /// Both texts of a node, for eyes. What is not a text is told by its size.
    pub fn texts(&self, n: usize) -> R<[String; 2]> {
        let x = &self.nodes[n];
        if let Some(s) = &x.said { return Ok(s.clone()) }
        // the module says more of an object than its description
        let Some(f) = x.files.iter().find(|f| f.own.ends_with(".bsl")).or(x.files.first()) else { return Ok(Default::default()) };
        let show = |s: &Side, f: &str| -> R<String> { Ok(match s.text(f)? { Some(t) => t.replace("\r\n", "\n"), None => t!("Двоичный файл, {n} КБ", n = s.files.get(f).map_or(0, |x| x.size.div_ceil(1024))) }) };
        Ok([if f.here { show(&self.own, &f.own)? } else { String::new() }, f.other.as_ref().map_or(Ok(String::new()), |f| show(&self.other, f))?])
    }
    /// Our module and the other one as one text; `None`: it is not a module of both sides.
    pub fn joined(&self, n: usize) -> R<Option<Joined>> {
        let x = &self.nodes[n];
        let (What::Module, Mark::Changed, Some(Pair { own, other: Some(other), .. })) = (x.what, x.mark, x.files.first()) else { return Ok(None) };
        let (own, other) = (self.own.plain(own)?, self.other.plain(other)?);
        Ok(Some(match (&x.base, &self.base) { (Some(f), Some(s)) => three(&s.plain(f)?, &own, &other), _ => methods(&own, &other) }))
    }
}
