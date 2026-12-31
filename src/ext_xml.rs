//! An extension of a configuration, file by file: the text of the configuration and the text of the extension become one. What the extension says nothing of stays as it is to the last byte.
use crate::change::{esc, OBJECTS, PARTS};
use crate::meta::{child, parse, txt, N};
use crate::metadata::PARTS as PARTS_RU;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

type R<T> = Result<T, String>;
type Node<'a> = N<'a, 'a>;

/// What came out of two texts.
#[derive(Debug, Default)]
pub struct Merged {
    pub text: String,
    /// What could not be joined, for a person to read.
    pub notes: Vec<String>,
    pub glue: Vec<Glue>,
    /// New parts of the object: `Реквизит.Скидка`, `ТабличнаяЧасть.Товары.Реквизит.Скидка`.
    pub added: Vec<String>,
}

/// A procedure the module of the form needs: `name` calls the handler of the configuration and that of the extension.
#[derive(Clone, Debug, PartialEq)]
pub struct Glue {
    pub name: String,
    pub base: String,
    pub ext: String,
    pub call: Call,
}

/// When the handler of an extension runs. `Override` never comes as a [`Glue`]: the handler is simply another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Before,
    After,
    Override,
}

impl Call {
    fn of(node: N) -> Option<Self> {
        match node.attribute("callType")? {
            "Before" => Some(Self::Before),
            "After" => Some(Self::After),
            "Override" => Some(Self::Override),
            _ => None,
        }
    }
}

/// Joins the text of a file of the configuration with that of an extension. `rel`: the path from the root of the dump, `who`: the name of the extension.
pub fn merge(rel: &Path, base: &str, ext: &str, who: &str) -> R<Merged> {
    let body = base.trim_start_matches('\u{feff}');
    let mark = &base[..base.len() - body.len()];
    let ext_body = same_lines(ext.trim_start_matches('\u{feff}'), body);
    let (base_doc, ext_doc) = (parse(rel, body)?, parse(rel, &ext_body).map_err(|e| format!("{who}: {e}"))?);
    let (b, e) = (base_doc.root_element(), ext_doc.root_element());

    if tag(b) != tag(e) {
        return Ok(Merged { text: ext.into(), ..Merged::default() });
    }
    let mut work = Work::new(body, &ext_body, who);
    match tag(b) {
        "MetaDataObject" => work.object(b, e),
        "Form" => work.form(b, e),
        "Rights" => work.rights(b, e),
        "CommandInterface" => work.interface(b, e),
        "PredefinedData" => work.predefined(b, e),
        "ExchangePlanContent" => work.keyed(b, e, |n| txt(n, "Metadata"), |_, _, _| ()),
        // numbers of versions of the files: nothing to join
        "ConfigDumpInfo" => {}
        _ => return Ok(Merged { text: ext.into(), ..Merged::default() }),
    }
    Ok(work.finish(mark))
}

fn tag<'a>(n: N<'a, '_>) -> &'a str { n.tag_name().name() }
fn elements<'a>(n: Node<'a>) -> impl DoubleEndedIterator<Item = Node<'a>> + Clone { n.children().filter(|c| c.is_element()) }
fn low(n: N, attr: &str) -> String { n.attribute(attr).unwrap_or("").to_lowercase() }

/// Ends of lines of the extension as the configuration has them.
fn same_lines(ext: &str, base: &str) -> String {
    let plain = ext.replace("\r\n", "\n");
    if base.contains("\r\n") { plain.replace('\n', "\r\n") } else { plain }
}

/// Whether two elements say the same. Numbers of elements are not looked at: the designer gives new ones now and then.
fn same<'a>(a: Node<'a>, b: Node<'a>) -> bool {
    let attrs = |n: Node<'a>| n.attributes().filter(|x| x.name() != "id").map(|x| (x.name(), x.value()));
    if a.tag_name() != b.tag_name() || !attrs(a).eq(attrs(b)) {
        return false;
    }
    let mut kids = (elements(a).peekable(), elements(b).peekable());
    if kids.0.peek().is_none() && kids.1.peek().is_none() {
        return a.text().unwrap_or("") == b.text().unwrap_or("");
    }
    all_same(kids.0, kids.1)
}
fn all_same<'a>(a: impl Iterator<Item = Node<'a>>, mut b: impl Iterator<Item = Node<'a>>) -> bool {
    let mut a = a;
    a.all(|x| b.next().is_some_and(|y| same(x, y))) && b.next().is_none()
}

/// A name with a prefix as the address of its space and the name: prefixes of two files need not be the same.
fn full_name(n: Node) -> String {
    let text = n.text().unwrap_or("").trim();
    text.split_once(':')
        .and_then(|(prefix, name)| Some(format!("{{{}}}{name}", n.lookup_namespace_uri(Some(prefix))?)))
        .unwrap_or_else(|| text.into())
}
/// What tells one line of a list from another.
fn line_key(n: Node) -> String {
    n.descendants()
        .filter(|x| x.is_element() && !elements(*x).any(|_| true))
        .map(full_name)
        .collect::<Vec<_>>()
        .join("\n")
}
fn is_empty(n: Node) -> bool { !elements(n).any(|_| true) && n.text().unwrap_or("").trim().is_empty() }

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Base,
    Ext,
}
/// What stands in the new text: words, or a part of one of the two files with its own changes.
enum Piece {
    Words(String),
    Part(Side, Range<usize>),
}
struct Edit {
    at: Range<usize>,
    put: Vec<Piece>,
}
/// A text and what is to be changed in it.
struct Sheet<'a> {
    text: &'a str,
    edits: Vec<Edit>,
}

impl Sheet<'_> {
    fn edit(&mut self, at: Range<usize>, put: Vec<Piece>) { self.edits.push(Edit { at, put }) }
    /// The spaces before an element, when it begins a line.
    fn indent(&self, n: Node) -> &str {
        let before = &self.text[..n.range().start];
        let spaces = &before[before.trim_end_matches([' ', '\t']).len()..];
        if before[..before.len() - spaces.len()].ends_with('\n') { spaces } else { "" }
    }
    fn drop(&mut self, n: Node) {
        let mut at = n.range();
        at.start = self.text[..at.start].trim_end().len();
        self.edit(at, vec![]);
    }
    /// Where the name in the opening tag ends.
    fn name_end(&self, n: Node) -> usize {
        let at = n.range().start;
        at + self.text[at..].find(|c: char| c.is_whitespace() || matches!(c, '/' | '>')).unwrap_or(1)
    }
    fn closed(&self, n: Node) -> bool { !n.has_children() && self.text[n.range()].ends_with("/>") }
    fn inside(&self, n: Node) -> usize {
        n.first_child().map_or_else(|| n.range().start + self.text[n.range()].rfind("</").unwrap_or(0), |c| c.range().start)
    }
}

/// New children of an element that has no place for them yet.
type Waiting<'a> = BTreeMap<usize, (Node<'a>, Vec<Piece>)>;

struct Work<'a> {
    base: Sheet<'a>,
    ext: Sheet<'a>,
    line: &'static str,
    who: &'a str,
    /// Elements like `<X/>`, which have to be opened.
    shut: Waiting<'a>,
    /// Elements of a form without `ChildItems`.
    childless: Waiting<'a>,
    /// Names of handlers that are taken, in lower case.
    taken: HashSet<String>,
    notes: Vec<String>,
    glue: Vec<Glue>,
    added: Vec<String>,
}

impl<'a> Work<'a> {
    fn new(base: &'a str, ext: &'a str, who: &'a str) -> Self {
        Self {
            base: Sheet { text: base, edits: vec![] },
            ext: Sheet { text: ext, edits: vec![] },
            line: if base.contains("\r\n") { "\r\n" } else { "\n" },
            who,
            shut: BTreeMap::new(),
            childless: BTreeMap::new(),
            taken: HashSet::new(),
            notes: vec![],
            glue: vec![],
            added: vec![],
        }
    }

    fn finish(mut self, mark: &str) -> Merged {
        for (_, (node, pieces)) in std::mem::take(&mut self.childless) {
            let whole = self.wrapped("ChildItems", node, pieces);
            self.add(node, elements(node).last(), whole);
        }
        for (_, (node, pieces)) in std::mem::take(&mut self.shut) {
            let at = node.range();
            let name = &self.base.text[at.start + 1..self.base.name_end(node)];
            let mut put = vec![Piece::Words(">".into())];
            put.extend(pieces);
            put.push(Piece::Words(format!("{}{}</{name}>", self.line, self.base.indent(node))));
            self.base.edit(at.end - 2..at.end, put);
        }
        // the order of what is put at one place stays
        [&mut self.base, &mut self.ext].into_iter().for_each(|s| s.edits.sort_by_key(|e| (e.at.start, e.at.end)));
        let mut text = String::with_capacity(mark.len() + self.base.text.len() + 1024);
        text.push_str(mark);
        self.render(Side::Base, 0..self.base.text.len(), &mut text);
        Merged { text, notes: self.notes, glue: self.glue, added: self.added }
    }

    fn render(&self, side: Side, part: Range<usize>, out: &mut String) {
        let sheet = if side == Side::Base { &self.base } else { &self.ext };
        let mut pos = part.start;
        let first = sheet.edits.partition_point(|e| e.at.start < part.start);
        for edit in sheet.edits[first..].iter().take_while(|e| e.at.start < part.end) {
            // of a moved element: its removal from the old place and what stands before it there
            let outer = edit.at == part || edit.at == (part.start..part.start);
            if outer || edit.at.start < pos {
                continue;
            }
            out.push_str(&sheet.text[pos..edit.at.start]);
            for piece in &edit.put {
                match piece {
                    Piece::Words(t) => out.push_str(t),
                    Piece::Part(side, at) => self.render(*side, at.clone(), out),
                }
            }
            pos = edit.at.end;
        }
        out.push_str(&sheet.text[pos..part.end]);
    }

    fn note(&mut self, text: String) { self.notes.push(format!("{}: {text}", self.who)) }

    // ---- putting

    /// Puts a new child into an element of the configuration; without `after` it is the first.
    fn add(&mut self, into: Node<'a>, after: Option<Node<'a>>, mut what: Vec<Piece>) {
        let near = after.or_else(|| elements(into).next());
        let indent = near.map_or_else(|| format!("{}\t", self.base.indent(into)), |n| self.base.indent(n).into());
        what.insert(0, Piece::Words(format!("{}{indent}", self.line)));
        if self.base.closed(into) {
            self.shut.entry(into.range().start).or_insert_with(|| (into, vec![])).1.extend(what);
            return;
        }
        let at = after.map_or_else(|| self.base.inside(into), |n| n.range().end);
        self.base.edit(at..at, what);
    }

    /// An element of the extension with the spaces of names it needs at a place in the configuration.
    fn part(&mut self, e: Node<'a>, into: Node<'a>) -> Vec<Piece> {
        let whole = &self.ext.text[e.range()];
        let head = &whole[..whole.find('>').unwrap_or(0)];
        let need: String = e
            .namespaces()
            .filter(|ns| ns.name() != Some("xml") && into.lookup_namespace_uri(ns.name()) != Some(ns.uri()))
            .filter_map(|ns| {
                let (decl, used) = match ns.name() {
                    Some(p) => (format!(" xmlns:{p}="), whole.contains(&format!("{p}:"))),
                    None => (" xmlns=".to_string(), true),
                };
                (used && !head.contains(&decl)).then(|| format!("{decl}\"{}\"", esc(ns.uri())))
            })
            .collect();
        if !need.is_empty() {
            let at = self.ext.name_end(e);
            self.ext.edit(at..at, vec![Piece::Words(need)]);
        }
        vec![Piece::Part(Side::Ext, e.range())]
    }

    fn add_ext(&mut self, into: Node<'a>, after: Option<Node<'a>>, e: Node<'a>) {
        let part = self.part(e, into);
        self.add(into, after, part);
    }

    fn replace(&mut self, b: Node<'a>, e: Node<'a>) {
        let part = self.part(e, b.parent().unwrap_or(b));
        self.base.edit(b.range(), part);
    }

    /// Children that already begin their lines, inside a new element.
    fn wrapped(&self, name: &str, into: Node<'a>, pieces: Vec<Piece>) -> Vec<Piece> {
        let indent = elements(into).next().map_or_else(|| format!("{}\t", self.base.indent(into)), |n| self.base.indent(n).into());
        let mut all = vec![Piece::Words(format!("<{name}>"))];
        all.extend(pieces);
        all.push(Piece::Words(format!("{}{indent}</{name}>", self.line)));
        all
    }

    /// Entries of the extension by a key: a new one goes to the end, `both` says what to do with a pair.
    fn keyed(&mut self, b: Node<'a>, e: Node<'a>, key: impl Fn(Node<'a>) -> String, both: impl Fn(&mut Self, Node<'a>, Node<'a>)) {
        let have: HashMap<(&str, String), Node> = elements(b).map(|n| ((tag(n), key(n)), n)).collect();
        let mut last: HashMap<&str, Node> = elements(b).map(|n| (tag(n), n)).collect();
        for n in elements(e) {
            match have.get(&(tag(n), key(n))) {
                Some(old) => both(self, *old, n),
                None => {
                    let after = *last.entry(tag(n)).or_insert_with(|| elements(b).last().unwrap_or(b));
                    self.add_ext(b, Some(after).filter(|a| *a != b), n);
                }
            }
        }
    }
}

// ---- objects

/// What says of an adopted object that it is adopted.
const OWN: [&str; 4] = ["Name", "Comment", "ObjectBelonging", "ExtendedConfigurationObject"];
/// The extension only checks these.
const FIXED: [&str; 2] = ["RegisterType", "FormType"];
/// Properties that are lists: an extension adds to them.
const LISTS: [&str; 11] = ["RegisterRecords", "BasedOn", "Owners", "Content", "Source", "Type", "CommandParameterType", "RegisteredDocuments", "Documents", "References", "InputByString"];

/// The name of an object in `ChildObjects`: of a whole one or of a reference.
fn name_of(n: Node) -> String { child(n, "Properties").map_or_else(|| n.text().unwrap_or("").trim().into(), |p| txt(p, "Name")) }
fn adopted(n: Node) -> bool { child(n, "Properties").is_some_and(|p| txt(p, "ObjectBelonging") == "Adopted") }
fn kind_ru(tag: &str) -> &str {
    match tag {
        "Attribute" => "Реквизит",
        "TabularSection" => "Табличная часть",
        "EnumValue" => "Значение",
        "Dimension" => "Измерение",
        "Resource" => "Ресурс",
        "Command" => "Команда",
        "Form" => "Форма",
        "Template" => "Макет",
        "StandardAttribute" => "Стандартный реквизит",
        "AccountingFlag" => "Признак учёта",
        "ExtDimensionAccountingFlag" => "Признак учёта субконто",
        "Column" => "Графа",
        "Parameter" => "Параметр",
        _ => "Объект",
    }
}
/// The last child that stands before a new one of this kind.
fn seat<'a>(into: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let order = if tag(into.parent()?) == "Configuration" { OBJECTS } else { PARTS };
    let rank = |t: &str| order.split(' ').position(|x| x == t).unwrap_or(usize::MAX);
    elements(into).filter(|n| rank(tag(*n)) <= rank(kind)).last()
}

impl<'a> Work<'a> {
    fn object(&mut self, b: Node<'a>, e: Node<'a>) {
        let (Some(b), Some(e)) = (elements(b).next(), elements(e).next()) else { return };
        if tag(b) == "Configuration" {
            return self.children(b, e, "");
        }
        let name = name_of(b);
        if tag(b) != tag(e) || !adopted(e) {
            return self.note(format!("Объект {name}: свой объект расширения с тем же именем, оставлен исходный"));
        }
        self.thing(b, e, &format!("Объект {name}"), "");
    }

    /// An adopted object or a part of it. `label` is for notes, `path`: names of the parts above.
    fn thing(&mut self, b: Node<'a>, e: Node<'a>, label: &str, path: &str) {
        if let (Some(bp), Some(ep)) = (child(b, "Properties"), child(e, "Properties")) {
            // which properties the extension changes and which it only checks
            let states: HashMap<String, String> = child(e, "InternalInfo")
                .into_iter()
                .flat_map(elements)
                .filter(|n| tag(*n) == "PropertyState")
                .map(|n| (txt(n, "Property"), txt(n, "State")))
                .collect();
            let kept = |t: &str| FIXED.contains(&t) || tag(b) == "CommonModule" || states.get(t).is_some_and(|s| s != "Extended");
            self.stated(bp, ep, &kept, label);
        }
        self.children(b, e, path);
    }

    fn stated(&mut self, b: Node<'a>, e: Node<'a>, kept: &dyn Fn(&str) -> bool, label: &str) {
        for prop in elements(e).filter(|p| !OWN.contains(&tag(*p)) && !is_empty(*p)) {
            let t = tag(prop);
            let Some(old) = child(b, t) else {
                if !kept(t) {
                    self.add_ext(b, neighbour(b, prop), prop);
                }
                continue;
            };
            let listed = LISTS.contains(&t) && elements(prop).any(|_| true);
            if same(old, prop) || (listed && line_key(old) == line_key(prop)) {
                continue;
            }
            match t {
                "Type" if kept(t) => self.note(format!("{label}: тип отличается, оставлен исходный")),
                _ if kept(t) => self.note(format!("{label}: свойство {t} отличается, оставлено исходное")),
                "StandardAttributes" | "StandardTabularSections" => self.keyed(old, prop, |n| low(n, "name"), |w, b, e| w.stated(b, e, &|_| false, "")),
                _ if listed => self.unite(old, prop),
                _ => self.replace(old, prop),
            }
        }
    }

    /// Lines of a list or types that the configuration does not have.
    fn unite(&mut self, b: Node<'a>, e: Node<'a>) {
        let is_type = |n: &Node| matches!(tag(*n), "Type" | "TypeSet");
        let have: HashSet<String> = elements(b).map(line_key).collect();
        let last = elements(b).last();
        let last_type = elements(b).filter(is_type).last().or(last);
        for n in elements(e) {
            if tag(n).ends_with("Qualifiers") {
                match child(b, tag(n)) {
                    Some(old) if wider(old, n) => self.replace(old, n),
                    Some(_) => {}
                    None => self.add_ext(b, last, n),
                }
            } else if !have.contains(&line_key(n)) {
                self.add_ext(b, if is_type(&n) { last_type } else { last }, n);
            }
        }
    }

    fn children(&mut self, b: Node<'a>, e: Node<'a>, path: &str) {
        let Some(new) = child(e, "ChildObjects") else { return };
        let Some(old) = child(b, "ChildObjects") else {
            // an adopted object that cannot have parts
            if elements(new).any(|n| !adopted(n)) {
                self.add_ext(b, elements(b).last(), new);
            }
            return;
        };
        let have: HashMap<(&str, String), Node> = elements(old).map(|n| ((tag(n), name_of(n).to_lowercase()), n)).collect();
        let mut last: HashMap<&str, Option<Node>> = elements(old).map(|n| (tag(n), Some(n))).collect();
        for n in elements(new) {
            let (kind, name) = (tag(n), name_of(n));
            let full = format!("{path}{name}");
            let label = format!("{} {full}", kind_ru(kind));
            match have.get(&(kind, name.to_lowercase())) {
                Some(was) if adopted(n) => self.thing(*was, n, &label, &format!("{full}.")),
                Some(_) if child(n, "Properties").is_some() => self.note(format!("{label}: уже есть в конфигурации, оставлен исходный")),
                Some(_) => {}
                None if adopted(n) => self.note(format!("{label}: в конфигурации нет, пропущено")),
                None => {
                    let word = |tag: &'a str| if tag == "TabularSection" { "ТабличнаяЧасть" } else { PARTS_RU.iter().find(|p| p.1 == tag).map_or(tag, |p| p.0) };
                    let above = if path.is_empty() { String::new() } else { format!("{}.{path}", word(tag(b))) };
                    self.added.push(format!("{above}{}.{name}", word(kind)));
                    let after = *last.entry(kind).or_insert_with(|| seat(old, kind));
                    self.add_ext(old, after, n);
                }
            }
        }
    }

    // ---- other files

    fn rights(&mut self, b: Node<'a>, e: Node<'a>) {
        let name = |n: Node| txt(n, "name").to_lowercase();
        // three flags of the role itself are the configuration's
        self.keyed(b, e, name, |w, b, e| match tag(b) {
            "object" => w.keyed(b, e, name, |w, b, e| if tag(b) == "right" && !same(b, e) { w.replace(b, e) }),
            "restrictionTemplate" if !same(b, e) => w.note(format!("Шаблон ограничения {}: отличается, оставлен исходный", txt(b, "name"))),
            _ => {}
        });
    }

    fn interface(&mut self, b: Node<'a>, e: Node<'a>) {
        let key = |n: Node<'a>| n.attribute("name").map_or_else(|| line_key(n), |t| t.to_lowercase());
        self.keyed(b, e, |_| String::new(), |w, b, e| w.keyed(b, e, key, |w, b, e| if !same(b, e) { w.replace(b, e) }));
    }

    fn predefined(&mut self, b: Node<'a>, e: Node<'a>) {
        self.keyed(b, e, |n| txt(n, "Name").to_lowercase(), |w, b, e| {
            let Some(new) = child(e, "ChildItems") else { return };
            match child(b, "ChildItems") {
                Some(old) => w.predefined(old, new),
                None => w.add_ext(b, elements(b).last(), new),
            }
        });
    }
}

/// Whether the qualifiers of the extension let in longer values.
fn wider(b: Node, e: Node) -> bool {
    let size = |n: Node| match tag(n) {
        "NumberQualifiers" => txt(n, "Digits").parse().unwrap_or(0),
        // 0: without a limit
        "StringQualifiers" | "BinaryDataQualifiers" => txt(n, "Length").parse().ok().filter(|l| *l > 0).unwrap_or(u32::MAX),
        _ => 0,
    };
    size(e) > size(b)
}
/// The property of the configuration after which a property of the extension stands.
fn neighbour<'a>(b: Node<'a>, e: Node<'a>) -> Option<Node<'a>> {
    e.prev_siblings().skip(1).filter(|n| n.is_element()).find_map(|n| elements(b).filter(|x| tag(*x) == tag(n)).last())
}

// ---- forms

/// Children that are not simple properties.
const PARTED: [&str; 9] = ["ChildItems", "Events", "Attributes", "Commands", "Parameters", "CommandInterface", "BaseForm", "Columns", "Action"];

/// An element of a form at its place.
struct Spot<'a> {
    node: Node<'a>,
    /// The key of the element above.
    up: String,
    /// `ContextMenu`, `AutoCommandBar` and the like: one of a kind, it does not move.
    fixed: bool,
}
/// Elements of a form by their keys: a name in lower case; `` is the form itself.
#[derive(Default)]
struct Tree<'a> {
    order: Vec<String>,
    spots: HashMap<String, Spot<'a>>,
}

impl<'a> Tree<'a> {
    fn new(root: Node<'a>) -> Self {
        let mut tree = Self::default();
        tree.put(String::new(), Spot { node: root, up: String::new(), fixed: true });
        tree.grow(root, "");
        tree
    }
    fn put(&mut self, key: String, spot: Spot<'a>) {
        self.order.push(key.clone());
        self.spots.insert(key, spot);
    }
    fn grow(&mut self, node: Node<'a>, up: &str) {
        for c in elements(node) {
            if tag(c) == "ChildItems" {
                for item in elements(c) {
                    let key = low(item, "name");
                    if key.is_empty() || self.spots.contains_key(&key) {
                        continue;
                    }
                    self.put(key.clone(), Spot { node: item, up: up.into(), fixed: false });
                    self.grow(item, &key);
                }
            } else if c.has_attribute("name") && !PARTED.contains(&tag(c)) {
                let key = format!("{up}/{}", tag(c));
                self.put(key.clone(), Spot { node: c, up: up.into(), fixed: true });
                self.grow(c, &key);
            }
        }
    }
    fn node(&self, key: &str) -> Option<Node<'a>> { self.spots.get(key).map(|s| s.node) }
}

/// Where an element of the extended form is in the result.
#[derive(Clone, Copy)]
enum Fate<'a> {
    Base(Node<'a>),
    New,
    Gone,
}

/// Elements that the extension has put in another order among their neighbours: all but the longest run that kept its order.
fn reordered<'t>(old: &'t Tree, new: &'t Tree) -> HashSet<&'t str> {
    let place: HashMap<&str, usize> = old.order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    let mut groups: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    for key in &new.order {
        let spot = &new.spots[key];
        if !spot.fixed && old.spots.get(key).is_some_and(|o| o.up == spot.up) {
            groups.entry(&spot.up).or_default().push((key, place[key.as_str()]));
        }
    }

    let mut moved = HashSet::new();
    for kids in groups.values().filter(|kids| !kids.is_sorted_by_key(|k| k.1)) {
        let mut ends: Vec<usize> = vec![];
        let mut before = vec![None; kids.len()];
        for (i, kid) in kids.iter().enumerate() {
            let at = ends.partition_point(|&j| kids[j].1 < kid.1);
            before[i] = at.checked_sub(1).map(|p| ends[p]);
            ends.truncate(ends.len().max(at));
            if at == ends.len() { ends.push(i) } else { ends[at] = i }
        }
        let stay: HashSet<usize> = std::iter::successors(ends.last().copied(), |&i| before[i]).collect();
        moved.extend(kids.iter().enumerate().filter(|(i, _)| !stay.contains(i)).map(|(_, k)| k.0));
    }
    moved
}

/// Handlers an extension states for one event.
type Stated<'a> = Vec<(Option<Call>, &'a str)>;

impl<'a> Work<'a> {
    /// The form of today with what the extension has changed since it was adopted (`BaseForm`).
    fn form(&mut self, b: Node<'a>, e: Node<'a>) {
        let o = child(e, "BaseForm");
        self.taken = b
            .descendants()
            .chain(e.descendants())
            .filter(|n| matches!(tag(*n), "Event" | "Action"))
            .filter_map(|n| Some(n.text()?.trim().to_lowercase()))
            .collect();

        self.items(&Tree::new(b), o.map(Tree::new), &Tree::new(e));

        for list in ["Attributes", "Commands", "Parameters"] {
            self.list(b, o, e, list);
        }
        self.panels(b, o, e);
        self.looks(b, o, e);
    }

    fn items(&mut self, b: &Tree<'a>, o: Option<Tree<'a>>, e: &Tree<'a>) {
        let moved = o.as_ref().map(|o| reordered(o, e)).unwrap_or_default();
        let mut fates: HashMap<&str, Fate<'a>> = HashMap::new();
        // the elements above, as they become
        let mut above: HashMap<&str, &str> = b.spots.iter().map(|(k, s)| (k.as_str(), s.up.as_str())).collect();
        // the last neighbour that stays at its place
        let mut last: HashMap<&str, Node<'a>> = HashMap::new();

        for key in &e.order {
            let spot = &e.spots[key];
            let was = o.as_ref().and_then(|o| o.spots.get(key));
            let mut goal = spot.up.as_str();
            while let (Some(Fate::Gone), true) = (fates.get(goal), !goal.is_empty()) {
                goal = e.spots[goal].up.as_str();
            }
            let into = fates.get(goal).copied().unwrap_or(Fate::Gone);
            let lost = goal != spot.up;

            let Some(old) = b.node(key) else {
                // a menu or a bar does not outlive its element, its new buttons go up
                let kept = spot.fixed && lost || was.is_some_and(|w| !spot.fixed || same(w.node, spot.node));
                if kept {
                    fates.insert(key, Fate::Gone);
                    if !spot.fixed && was.is_some_and(|w| !same(w.node, spot.node)) {
                        self.note(format!("Элемент {}: в форме его больше нет, пропущен", spot.node.attribute("name").unwrap_or("")));
                    }
                    if matches!(into, Fate::New) && !lost {
                        self.ext.drop(spot.node);
                    }
                    continue;
                }
                fates.insert(key, Fate::New);
                above.insert(key, goal);
                self.plain(spot.node);
                match into {
                    Fate::Base(p) if spot.fixed => self.add_ext(p, neighbour(p, spot.node), spot.node),
                    Fate::Base(p) => {
                        let part = self.part(spot.node, p);
                        self.seat_item(p, last.get(goal).copied(), part);
                    }
                    _ if lost => self.note(format!("Элемент {}: группы, в которой он стоял, больше нет, пропущен", spot.node.attribute("name").unwrap_or(""))),
                    _ => {}
                }
                continue;
            };

            fates.insert(key, Fate::Base(old));
            match was {
                Some(w) => self.props(old, w.node, spot.node),
                None if o.is_some() && !spot.fixed => self.note(format!("Элемент {}: такой уже есть в форме, оставлен исходный", spot.node.attribute("name").unwrap_or(""))),
                None => {}
            }
            self.events(old, was.map(|w| w.node), spot.node);
            if spot.fixed {
                continue;
            }

            let now = above.get(key.as_str()).copied().unwrap_or("");
            let shifted = was.is_some_and(|w| w.up != spot.up) && now != goal;
            if !shifted && !(moved.contains(key.as_str()) && now == goal) {
                if now == goal {
                    last.insert(goal, old);
                }
                if matches!(into, Fate::New) {
                    self.ext.drop(spot.node);
                }
                continue;
            }
            let ring = std::iter::successors(Some(goal), |k| above.get(k).copied().filter(|_| !k.is_empty())).any(|k| k == key);
            if ring {
                self.note(format!("Элемент {}: не перенесён, новое место теперь внутри него", spot.node.attribute("name").unwrap_or("")));
                continue;
            }
            self.base.drop(old);
            above.insert(key, goal);
            let part = vec![Piece::Part(Side::Base, old.range())];
            match into {
                Fate::Base(p) => self.seat_item(p, last.get(goal).copied(), part),
                _ => {
                    self.keep_spaces(old, spot.node);
                    self.ext.edit(spot.node.range(), part);
                }
            }
        }
    }

    /// An element of the configuration goes inside a new one of the extension, where a prefix may mean another space.
    fn keep_spaces(&mut self, old: Node<'a>, place: Node<'a>) {
        let need: String = old
            .namespaces()
            .filter(|ns| place.lookup_namespace_uri(ns.name()).is_some_and(|u| u != ns.uri()))
            .map(|ns| format!(" xmlns{}=\"{}\"", ns.name().map(|n| format!(":{n}")).unwrap_or_default(), esc(ns.uri())))
            .collect();
        if !need.is_empty() {
            let at = self.base.name_end(old);
            self.base.edit(at..at, vec![Piece::Words(need)]);
        }
    }

    fn seat_item(&mut self, into: Node<'a>, after: Option<Node<'a>>, mut part: Vec<Piece>) {
        if let Some(kids) = child(into, "ChildItems") {
            return self.add(kids, after, part);
        }
        part.insert(0, Piece::Words(format!("{}{}\t\t", self.line, self.base.indent(into))));
        self.childless.entry(into.range().start).or_insert_with(|| (into, vec![])).1.extend(part);
    }

    /// Properties that differ from those of the adopted form.
    fn props(&mut self, b: Node<'a>, o: Node<'a>, e: Node<'a>) {
        let simple = |n: &Node| !PARTED.contains(&tag(*n)) && tag(*n) != "ConditionalAppearance" && !n.has_attribute("name");
        let of = |n: Node<'a>, t: &'a str| elements(n).filter(simple).filter(move |c| tag(*c) == t);
        let mut seen: Vec<&str> = vec![];
        for prop in elements(e).filter(simple) {
            let t = tag(prop);
            if seen.contains(&t) {
                continue;
            }
            seen.push(t);
            if all_same(of(o, t), of(e, t)) || all_same(of(b, t), of(e, t)) {
                continue;
            }
            // a dynamic list: a query, a table, settings
            if let ("Settings", Some(b), Some(o)) = (t, child(b, t), child(o, t)) {
                self.props(b, o, prop);
                continue;
            }
            let parts: Vec<Piece> = of(e, t).flat_map(|n| self.part(n, b)).collect();
            let mut old = of(b, t);
            match old.next() {
                Some(first) => self.base.edit(first.range(), parts),
                None => self.add(b, neighbour(b, prop), parts),
            }
            old.for_each(|n| self.base.drop(n));
        }
        // a property that is not written has its usual value
        elements(o)
            .filter(simple)
            .filter(|p| !seen.contains(&tag(*p)))
            .map(tag)
            .collect::<HashSet<_>>()
            .into_iter()
            .flat_map(|t| of(b, t))
            .for_each(|n| self.base.drop(n));
    }

    // ---- handlers

    /// The handler of an event when the extension has said its word; `old`: what the adopted form had.
    fn chain(&mut self, have: Option<&str>, old: Option<&str>, stated: &Stated) -> Option<String> {
        let mut now = have.map(String::from);
        for (call, own) in stated {
            match call {
                Some(Call::Override) => now = Some(own.to_string()),
                None if old != Some(own) => now = Some(own.to_string()),
                _ => {}
            }
        }
        for call in [Call::Before, Call::After] {
            for (_, own) in stated.iter().filter(|s| s.0 == Some(call)) {
                now = Some(match now {
                    Some(base) => self.glued(base, own, call),
                    None => own.to_string(),
                });
            }
        }
        now
    }

    fn glued(&mut self, base: String, ext: &str, call: Call) -> String {
        if let Some(g) = self.glue.iter().find(|g| g.base == base && g.ext == ext && g.call == call) {
            return g.name.clone();
        }
        let who: String = self.who.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        let first = format!("{base}_{who}");
        let name = std::iter::once(first.clone())
            .chain((2..).map(|n| format!("{first}_{n}")))
            .find(|n| !self.taken.contains(&n.to_lowercase()))
            .unwrap_or(first);
        self.taken.insert(name.to_lowercase());
        self.glue.push(Glue { name: name.clone(), base, ext: ext.into(), call });
        name
    }

    fn handler(&mut self, node: Node<'a>, new: &str) {
        match node.first_child() {
            Some(text) => self.base.edit(text.range(), vec![Piece::Words(esc(new))]),
            None => self.base.edit(node.range(), vec![Piece::Words(event_xml(node, new))]),
        }
    }

    fn events(&mut self, b: Node<'a>, o: Option<Node<'a>>, e: Node<'a>) {
        let Some(events) = child(e, "Events") else { return };
        let have = child(b, "Events");
        let find = |list: Option<Node<'a>>, name: &str| list.into_iter().flat_map(elements).find(|x| x.attribute("name") == Some(name));
        let mut fresh = vec![];
        for (node, stated) in stated(events) {
            let name = node.attribute("name").unwrap_or("");
            let (now, old) = (find(have, name), find(o.and_then(|o| child(o, "Events")), name));
            let now_text = now.and_then(|n| n.text()).map(str::trim);
            let new = self.chain(now_text, old.and_then(|n| n.text()).map(str::trim), &stated);
            match (now, new) {
                (_, Some(new)) if now_text == Some(&new) => {}
                (Some(n), Some(new)) => self.handler(n, &new),
                (None, Some(new)) => fresh.push(event_xml(node, &new)),
                _ => {}
            }
        }
        if fresh.is_empty() {
            return;
        }
        if let Some(list) = have {
            let after = elements(list).last();
            return fresh.into_iter().for_each(|x| self.add(list, after, vec![Piece::Words(x)]));
        }
        let start = format!("{}{}\t\t", self.line, self.base.indent(b));
        let lines = fresh.into_iter().map(|x| Piece::Words(format!("{start}{x}"))).collect();
        let whole = self.wrapped("Events", b, lines);
        self.add(b, neighbour(b, events), whole);
    }

    fn action(&mut self, b: Node<'a>, o: Option<Node<'a>>, e: Node<'a>) {
        let Some((node, stated)) = stated(e).into_iter().next() else { return };
        let now = child(b, "Action");
        let now_text = now.and_then(|n| n.text()).map(str::trim);
        let old = o.and_then(|o| child(o, "Action")).and_then(|n| n.text()).map(str::trim);
        let Some(new) = self.chain(now_text, old, &stated).filter(|new| now_text != Some(new)) else { return };
        match now {
            Some(n) => self.handler(n, &new),
            None => self.add(b, neighbour(b, node), vec![Piece::Words(event_xml(node, &new))]),
        }
    }

    /// Handlers of a new element or command: the configuration has none, so nothing calls anything around them.
    fn plain(&mut self, e: Node<'a>) {
        let list = if tag(e) == "Command" { Some(e) } else { child(e, "Events") };
        let Some(list) = list.filter(|l| elements(*l).any(|n| n.has_attribute("callType"))) else { return };
        for (first, stated) in stated(list) {
            let Some(new) = self.chain(None, None, &stated) else { continue };
            let twins = elements(list).filter(|n| *n != first && tag(*n) == tag(first) && n.attribute("name") == first.attribute("name"));
            twins.for_each(|n| self.ext.drop(n));
            self.ext.edit(first.range(), vec![Piece::Words(event_xml(first, &new))]);
        }
    }

    // ---- attributes, commands, parameters, columns

    fn list(&mut self, b: Node<'a>, o: Option<Node<'a>>, e: Node<'a>, name: &str) {
        let Some(new) = child(e, name) else { return };
        let old = o.and_then(|o| child(o, name));
        if let Some(have) = child(b, name) {
            return self.entries(have, o.map(|_| old), new);
        }
        let known: HashSet<String> = old.into_iter().flat_map(elements).map(entry_key).collect();
        let start = format!("{}{}\t\t", self.line, self.base.indent(b));
        let mut parts = vec![];
        for n in elements(new).filter(|n| !known.contains(&entry_key(*n))) {
            self.plain(n);
            parts.push(Piece::Words(start.clone()));
            parts.extend(self.part(n, b));
        }
        if !parts.is_empty() {
            let whole = self.wrapped(name, b, parts);
            self.add(b, neighbour(b, new), whole);
        }
    }

    /// `o`: `None` when the adopted form is not known, `Some(None)` when it had no such list.
    fn entries(&mut self, b: Node<'a>, o: Option<Option<Node<'a>>>, e: Node<'a>) {
        let index = |n: Node<'a>| elements(n).map(|c| (entry_key(c), c)).collect::<HashMap<_, _>>();
        let have = index(b);
        let old = o.flatten().map(index).unwrap_or_default();
        let end = elements(b).filter(|n| tag(*n) != "ConditionalAppearance").last();
        let mut last = None;
        for n in elements(e).filter(|n| tag(*n) != "ConditionalAppearance") {
            let key = entry_key(n);
            let label = || format!("{} формы {}", kind_ru(tag(n)), n.attribute("name").unwrap_or(""));
            match (have.get(&key), old.get(&key)) {
                (Some(now), was) => {
                    last = Some(*now);
                    let was = was.copied();
                    if let Some(w) = was {
                        self.props(*now, w, n);
                    }
                    if was.is_none() && o.is_some() && n.has_attribute("name") && !elements(n).any(|c| Call::of(c).is_some()) {
                        self.note(format!("{}: уже есть, оставлен исходный", label()));
                    }
                    match tag(n) {
                        "Command" => self.action(*now, was, n),
                        "AdditionalColumns" => self.entries(*now, o.map(|_| was), n),
                        _ => self.list(*now, was, n, "Columns"),
                    }
                }
                (None, Some(w)) if !same(*w, n) => self.note(format!("{}: в форме больше нет, пропущено", label())),
                (None, Some(_)) => {}
                (None, None) => {
                    self.plain(n);
                    self.add_ext(b, last.or(end), n);
                }
            }
        }
    }

    /// `CommandInterface`: commands of the configuration on the bar and in the panel of the form.
    fn panels(&mut self, b: Node<'a>, o: Option<Node<'a>>, e: Node<'a>) {
        let Some(new) = child(e, "CommandInterface") else { return };
        let old = o.and_then(|o| child(o, "CommandInterface"));
        if old.is_some_and(|o| same(o, new)) {
            return;
        }
        let Some(have) = child(b, "CommandInterface") else { return self.add_ext(b, neighbour(b, new), new) };
        let known: Vec<Node> = old.into_iter().flat_map(elements).flat_map(elements).collect();
        let key = |n: Node<'a>| txt(n, "Command").to_lowercase();
        self.keyed(have, new, |_| String::new(), |w, b, e| {
            w.keyed(b, e, key, |w, b, e| if o.is_some() && !same(b, e) && !known.iter().any(|k| same(*k, e)) { w.replace(b, e) })
        });
    }

    /// Lines of the conditional appearance that the adopted form did not have.
    fn looks(&mut self, b: Node<'a>, o: Option<Node<'a>>, e: Node<'a>) {
        let find = |n: Node<'a>| child(n, "ConditionalAppearance").or_else(|| child(child(n, "Attributes")?, "ConditionalAppearance"));
        let Some(new) = find(e) else { return };
        let old = o.and_then(find);
        if old.is_some_and(|o| same(o, new)) {
            return;
        }
        let Some(have) = find(b) else {
            let into = child(b, "Attributes").filter(|_| new.parent() != Some(e)).unwrap_or(b);
            return self.add_ext(into, elements(into).last(), new);
        };
        let known: Vec<Node> = elements(have).chain(old.into_iter().flat_map(elements)).collect();
        let after = elements(have).last();
        elements(new)
            .filter(|n| !known.iter().any(|k| same(*k, *n)))
            .for_each(|n| self.add_ext(have, after, n));
    }
}

fn entry_key(n: Node) -> String { format!("{} {}", tag(n), low(n, if tag(n) == "AdditionalColumns" { "table" } else { "name" })) }
/// `<Event name="OnOpen">` or `<Action>` with a handler, without `callType`.
fn event_xml(like: N, handler: &str) -> String {
    let name = like.attribute("name").map(|n| format!(" name=\"{}\"", esc(n).replace('"', "&quot;"))).unwrap_or_default();
    format!("<{0}{name}>{1}</{0}>", tag(like), esc(handler))
}
/// Handlers by events, in the order of the file; the element is the first of its event.
fn stated<'a>(list: Node<'a>) -> Vec<(Node<'a>, Stated<'a>)> {
    let mut all: Vec<(Node, Stated)> = vec![];
    for n in elements(list).filter(|n| matches!(tag(*n), "Event" | "Action")) {
        let Some(own) = n.text().map(str::trim).filter(|t| !t.is_empty()) else { continue };
        match all.iter_mut().find(|(first, _)| first.attribute("name") == n.attribute("name")) {
            Some((_, list)) => list.push((Call::of(n), own)),
            None => all.push((n, vec![(Call::of(n), own)])),
        }
    }
    all
}

/// What an adopted object has got, by its description alone.
pub(crate) enum PartNews { /** `Реквизит`, `Товары.Скидка`. */ Part { kind: String, name: String }, Content, Properties }
pub(crate) fn parts_news(rel: &Path, text: &str) -> R<Vec<PartNews>> {
    fn walk(n: N, path: &str, out: &mut Vec<PartNews>) {
        let Some(list) = child(n, "ChildObjects") else { return };
        for c in elements(list).filter(|c| child(*c, "Properties").is_some()) {
            let name = format!("{path}{}", name_of(c));
            if adopted(c) { walk(c, &format!("{name}."), out); continue }
            let kind = if tag(c) == "TabularSection" { "ТабличнаяЧасть" } else { PARTS_RU.iter().find(|p| p.1 == tag(c)).map_or(tag(c), |p| p.0) };
            out.push(PartNews::Part { kind: kind.into(), name });
        }
    }
    let doc = parse(rel, text)?;
    let Some(object) = elements(doc.root_element()).next() else { return Ok(vec![]) };
    let mut out = vec![];
    walk(object, "", &mut out);

    let content = child(object, "Properties").and_then(|p| child(p, "Content")).is_some_and(|c| elements(c).next().is_some());
    let state = |n: N| tag(n) == "PropertyState" && txt(n, "State") == "Extended" && txt(n, "Property") != "Content";
    if content { out.push(PartNews::Content) }
    if child(object, "InternalInfo").is_some_and(|i| elements(i).any(state)) { out.push(PartNews::Properties) }
    Ok(out)
}

/// Events of forms by the names that modules know.
const EVENTS: [(&str, &str); 14] = [
    ("OnCreateAtServer", "ПриСозданииНаСервере"), ("OnOpen", "ПриОткрытии"), ("BeforeClose", "ПередЗакрытием"), ("OnClose", "ПриЗакрытии"), ("OnReadAtServer", "ПриЧтенииНаСервере"), ("BeforeWrite", "ПередЗаписью"), ("BeforeWriteAtServer", "ПередЗаписьюНаСервере"),
    ("OnWriteAtServer", "ПриЗаписиНаСервере"), ("AfterWriteAtServer", "ПослеЗаписиНаСервере"), ("AfterWrite", "ПослеЗаписи"), ("NotificationProcessing", "ОбработкаОповещения"), ("FillCheckProcessingAtServer", "ОбработкаПроверкиЗаполненияНаСервере"), ("OnChange", "ПриИзменении"), ("Click", "Нажатие"),
];
/// What an adopted form has got since it was adopted: a call of a handler with its event, or a new element with its kind. Without a call and a kind: something else is other.
pub(crate) fn form_news(rel: &Path, text: &str) -> R<Vec<(Option<Call>, String, String)>> {
    let doc = parse(rel, text.trim_start_matches('\u{feff}'))?;
    let form = doc.root_element();
    let Some(old) = child(form, "BaseForm") else { return Ok(vec![]) };
    let inside = |n: N| n.ancestors().any(|a| tag(a) == "BaseForm");
    let is_new = |list: &str, name: &str| !old.descendants().any(|o| o.parent().is_some_and(|p| tag(p) == list) && o.attribute("name").is_some_and(|x| x.eq_ignore_ascii_case(name) || x.to_lowercase() == name.to_lowercase()));
    let mut out = vec![];

    for n in form.descendants().filter(|n| n.is_element() && !inside(*n)) {
        if let Some(call) = Call::of(n) {
            let event = n.attribute("name").map(|e| EVENTS.iter().find(|x| x.0 == e).map_or(e, |x| x.1));
            let above = || n.ancestors().skip(1).find_map(|a| a.attribute("name").filter(|_| tag(a) != "Form")).unwrap_or("");
            let name = match (event, above()) { (Some(e), "") => e.to_string(), (Some(e), of) => format!("{of}.{e}"), (None, of) => of.into() };
            out.push((Some(call), String::new(), name));
            continue;
        }
        let list = n.parent().map_or("", |p| tag(p));
        let Some(name) = n.attribute("name").filter(|name| matches!(list, "ChildItems" | "Attributes" | "Commands") && is_new(list, name)) else { continue };
        let kind = match (list, tag(n)) {
            ("Attributes", _) => "Реквизит",
            ("Commands", _) => "Команда",
            (_, "Button" | "CommandBarHyperlink") => "Кнопка",
            (_, "Table") => "Таблица",
            (_, "UsualGroup" | "Pages" | "Page" | "ColumnGroup" | "ButtonGroup" | "CommandBar" | "Popup") => "Группа",
            (_, t) if t.ends_with("Field") => "Поле",
            _ => "Элемент",
        };
        out.push((None, kind.into(), name.into()));
    }

    let other = !all_same(elements(form).filter(|n| tag(*n) != "BaseForm"), elements(old));
    if out.is_empty() && other { out.push((None, String::new(), String::new())) }
    Ok(out)
}
