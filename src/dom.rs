//! A tree of a document: `ПостроительDOM`, `ДокументDOM` with its nodes, `ЗаписьDOM`; `ДокументHTML` is the same tree read by `html.rs`. `XPath` over it: `xpath.rs`.
//! Nodes stay in one vector and are named by their numbers; a node a module holds is one and the same object while somebody holds it.
use crate::extra::{made, of, of_list, value, Extra};
use crate::interp::{idx, truth, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::xml::{self, Reader, Writer};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
/// Elements inside of elements, and nodes in one tree: no more than the stack and the memory hold.
pub const DEEP: usize = 1000;
const MANY: usize = 10_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Document, Element, Attr, Text, Data, Comment, Order, Piece }
impl Kind {
    /// The value of `ТипУзлаDOM`.
    fn named(self) -> &'static str { match self { Kind::Document => "Документ", Kind::Element => "Элемент", Kind::Attr => "Атрибут", Kind::Text => "Текст", Kind::Data => "СекцияCDATA", Kind::Comment => "Комментарий", Kind::Order => "ИнструкцияОбработки", Kind::Piece => "ФрагментДокумента" } }
}
#[derive(Clone)]
pub struct Node { pub kind: Kind, pub name: String, /** `None`: nobody has said it. */ pub ns: Option<String>, pub value: String, pub up: Option<usize>, pub kids: Vec<usize>, pub attrs: Vec<usize> }
pub struct Tree {
    pub nodes: RefCell<Vec<Node>>, pub html: bool,
    /// The objects of nodes that a module holds.
    held: RefCell<HashMap<usize, Weak<Obj>>>,
    /// How many changes there were: lists by a name look again after one.
    turn: Cell<u64>, uri: RefCell<String>, version: RefCell<String>, encoding: RefCell<String>,
}
impl Tree {
    pub fn new(html: bool) -> Rc<Tree> {
        let root = Node { kind: Kind::Document, name: "#document".into(), ns: None, value: String::new(), up: None, kids: vec![], attrs: vec![] };
        Rc::new(Tree { nodes: RefCell::new(vec![root]), html, held: Default::default(), turn: Cell::new(0), uri: Default::default(), version: RefCell::new("1.0".into()), encoding: RefCell::new("UTF-8".into()) })
    }
    pub fn make(&self, kind: Kind, name: &str, ns: Option<&str>, value: &str) -> Result<usize, String> {
        let mut n = self.nodes.borrow_mut();
        if n.len() >= MANY { return Err(format!("Документ слишком большой: больше {MANY} узлов")) }
        n.push(Node { kind, name: name.into(), ns: ns.map(Into::into), value: value.into(), up: None, kids: vec![], attrs: vec![] });
        Ok(n.len() - 1)
    }
    pub fn kind(&self, k: usize) -> Kind { self.nodes.borrow()[k].kind }
    pub fn name(&self, k: usize) -> String { self.nodes.borrow()[k].name.clone() }
    pub fn local(&self, k: usize) -> String { let n = self.nodes.borrow(); n[k].name.rsplit(':').next().unwrap_or("").into() }
    pub fn up(&self, k: usize) -> Option<usize> { self.nodes.borrow()[k].up }
    pub fn kids(&self, k: usize) -> Vec<usize> { self.nodes.borrow()[k].kids.clone() }
    pub fn attrs(&self, k: usize) -> Vec<usize> { self.nodes.borrow()[k].attrs.clone() }
    pub fn ns(&self, k: usize) -> String { self.nodes.borrow()[k].ns.clone().unwrap_or_default() }
    fn changed(&self) { self.turn.set(self.turn.get() + 1) }
    /// The node and all under it in the order of the document, without attributes.
    pub fn all(&self, k: usize) -> Vec<usize> {
        let n = self.nodes.borrow();
        let (mut out, mut wait) = (vec![], vec![k]);
        while let Some(k) = wait.pop() { out.push(k); wait.extend(n[k].kids.iter().rev()); }
        out
    }
    /// The text of a node with all that is inside.
    pub fn text(&self, k: usize) -> String {
        match self.kind(k) {
            Kind::Document | Kind::Element | Kind::Piece => { let all = self.all(k); let n = self.nodes.borrow(); all.into_iter().filter(|k| matches!(n[*k].kind, Kind::Text | Kind::Data)).map(|k| n[k].value.as_str()).collect() }
            _ => self.nodes.borrow()[k].value.clone(),
        }
    }
    fn depth(&self, mut k: usize) -> usize { let n = self.nodes.borrow(); let mut d = 0; while let Some(u) = n[k].up { k = u; d += 1 } d }
    fn height(&self, k: usize) -> usize { let n = self.nodes.borrow(); let (mut most, mut wait) = (0, vec![(k, 0)]); while let Some((k, d)) = wait.pop() { most = most.max(d); wait.extend(n[k].kids.iter().map(|x| (*x, d + 1))) } most }
    /// Out of its parent.
    pub fn cut(&self, k: usize) {
        let mut n = self.nodes.borrow_mut();
        if let Some(u) = n[k].up.take() { n[u].kids.retain(|x| *x != k); n[u].attrs.retain(|x| *x != k); }
        drop(n);
        self.changed();
    }
    /// Without the checks of `put`: a reader knows that all is well.
    pub fn add(&self, up: usize, k: usize) { let mut n = self.nodes.borrow_mut(); n[k].up = Some(up); n[up].kids.push(k); }
    /// `before`: a child of `up`.
    pub fn put(&self, up: usize, k: usize, before: Option<usize>) -> Result<(), String> {
        if !matches!(self.kind(up), Kind::Element | Kind::Document | Kind::Piece) { return Err("Этот узел не может иметь дочерних узлов".into()) }
        if matches!(self.kind(k), Kind::Attr | Kind::Document) { return Err("Такой узел не может быть дочерним".into()) }
        let mut u = Some(up);
        while let Some(x) = u { if x == k { return Err("Узел нельзя вставить внутрь самого себя".into()) } u = self.up(x) }
        if let Some(b) = before { if self.up(b) != Some(up) { return Err("Узел, перед которым вставляют, не является дочерним".into()) } }
        if before == Some(k) { return Ok(()) }
        // a piece gives what it holds
        if self.kind(k) == Kind::Piece { for x in self.kids(k) { self.put(up, x, before)? } return Ok(()) }
        if self.kind(up) == Kind::Document && self.kind(k) == Kind::Element && self.root().is_some_and(|r| r != k) { return Err("У документа уже есть корневой элемент".into()) }
        if self.kind(up) == Kind::Document && matches!(self.kind(k), Kind::Text | Kind::Data) { return Err("Текст не может стоять вне корневого элемента".into()) }
        if self.depth(up) + self.height(k) >= DEEP { return Err(format!("Вложенность документа больше {DEEP}")) }
        self.cut(k);
        let mut n = self.nodes.borrow_mut();
        n[k].up = Some(up);
        let at = before.and_then(|b| n[up].kids.iter().position(|x| *x == b)).unwrap_or(n[up].kids.len());
        n[up].kids.insert(at, k);
        Ok(())
    }
    /// The element of the document.
    pub fn root(&self) -> Option<usize> { let n = self.nodes.borrow(); n[0].kids.iter().copied().find(|k| n[*k].kind == Kind::Element) }
    pub fn attr(&self, k: usize, name: &str, ns: Option<&str>) -> Option<usize> {
        let n = self.nodes.borrow();
        n[k].attrs.iter().copied().find(|a| { let a = &n[*a]; match ns { Some(u) if !u.is_empty() => a.ns.as_deref().unwrap_or("") == u && a.name.rsplit(':').next() == Some(name), _ => a.name == name || self.html && a.name.eq_ignore_ascii_case(name) } })
    }
    pub fn attr_text(&self, k: usize, name: &str) -> Option<String> { self.attr(k, name, None).map(|a| self.nodes.borrow()[a].value.clone()) }
    pub fn set_attr(&self, k: usize, name: &str, ns: Option<&str>, value: &str) -> Result<usize, String> {
        if self.kind(k) != Kind::Element { return Err("Атрибуты есть только у элемента".into()) }
        let short = if ns.is_some_and(|u| !u.is_empty()) { name.rsplit(':').next().unwrap_or(name) } else { name };
        let a = match self.attr(k, short, ns) { Some(a) => a, None => { let a = self.make(Kind::Attr, &self.cased(name), ns, "")?; let mut n = self.nodes.borrow_mut(); n[a].up = Some(k); n[k].attrs.push(a); a } };
        self.nodes.borrow_mut()[a].value = value.into();
        self.changed();
        Ok(a)
    }
    fn cased(&self, name: &str) -> String { if self.html { name.to_lowercase() } else { name.into() } }
    pub fn set_text(&self, k: usize, t: &str) -> Result<(), String> {
        if matches!(self.kind(k), Kind::Document | Kind::Element | Kind::Piece) {
            for x in self.kids(k) { self.cut(x) }
            if !t.is_empty() { let x = self.make(Kind::Text, "#text", None, t)?; self.put(k, x, None)? }
        } else { self.nodes.borrow_mut()[k].value = t.into(); }
        self.changed();
        Ok(())
    }
    /// Copies a node of any tree into this one.
    pub fn copy(&self, from: &Tree, k: usize, deep: bool) -> Result<usize, String> {
        let one = |k: usize| -> Result<usize, String> {
            let x = from.nodes.borrow()[k].clone();
            let made = self.make(x.kind, &if self.html != from.html { self.cased(&x.name) } else { x.name }, x.ns.as_deref(), &x.value)?;
            for a in x.attrs { let y = from.nodes.borrow()[a].clone(); let b = self.make(Kind::Attr, &y.name, y.ns.as_deref(), &y.value)?; let mut n = self.nodes.borrow_mut(); n[b].up = Some(made); n[made].attrs.push(b); }
            Ok(made)
        };
        let top = one(k)?;
        let mut wait = if deep { vec![(k, top)] } else { vec![] };
        while let Some((a, b)) = wait.pop() { for x in from.kids(a) { let y = one(x)?; self.add(b, y); wait.push((x, y)) } }
        Ok(top)
    }
    /// The namespace a prefix has at this node; an empty one: the usual space.
    pub fn space(&self, k: usize, prefix: &str) -> Option<String> {
        let name = if prefix.is_empty() { "xmlns".to_string() } else { format!("xmlns:{prefix}") };
        let mut at = Some(k);
        while let Some(k) = at {
            if self.kind(k) == Kind::Element {
                if let Some(v) = self.attr_text(k, &name) { return Some(v) }
                let n = self.nodes.borrow();
                if n[k].name.split_once(':').map_or("", |x| x.0) == prefix { if let Some(u) = n[k].ns.as_ref().filter(|u| !u.is_empty()) { return Some(u.clone()) } }
            }
            at = self.up(k);
        }
        (prefix == "xml").then(|| "http://www.w3.org/XML/1998/namespace".into())
    }
    /// Elements with this name under a node, in order; `*` is any.
    fn named(&self, k: usize, ns: Option<&str>, name: &str) -> Vec<usize> {
        let all = self.all(k);
        let n = self.nodes.borrow();
        all.into_iter().skip(1).filter(|x| { let e = &n[*x]; e.kind == Kind::Element && match ns {
            None => name == "*" || e.name == name || self.html && e.name.eq_ignore_ascii_case(name),
            Some(u) => (u == "*" || e.ns.as_deref().unwrap_or("") == u) && (name == "*" || e.name.rsplit(':').next() == Some(name)),
        } }).collect()
    }
    fn of(&self, k: usize, l: &Which) -> Vec<usize> {
        match l {
            Which::Kids => self.kids(k), Which::Fixed(v) => v.clone(), Which::Named(ns, n) => self.named(k, ns.as_deref(), n),
            Which::Links => self.named(k, None, "a").into_iter().filter(|x| self.attr(*x, "href", None).is_some()).collect(),
        }
    }
}
/// The object of a node.
pub fn node(t: &Rc<Tree>, k: usize) -> Value {
    let mut h = t.held.borrow_mut();
    if let Some(o) = h.get(&k).and_then(Weak::upgrade) { return Value::Obj(o) }
    if h.len() > 1000 && h.len().is_power_of_two() { h.retain(|_, w| w.strong_count() > 0) }
    let o = made(Dom { tree: t.clone(), at: k });
    h.insert(k, Rc::downgrade(&o));
    Value::Obj(o)
}
fn maybe(t: &Rc<Tree>, k: Option<usize>) -> Value { k.map_or(Value::Undefined, |k| node(t, k)) }
pub struct Dom { pub tree: Rc<Tree>, pub at: usize }
/// Which nodes a list has; it looks again when the tree has changed.
enum Which { Kids, Fixed(Vec<usize>), Named(Option<String>, String), Links }
struct Nodes { tree: Rc<Tree>, at: usize, which: Which, seen: RefCell<(u64, Rc<Vec<usize>>)> }
fn nodes(t: &Rc<Tree>, at: usize, which: Which) -> Value { value(Nodes { tree: t.clone(), at, which, seen: RefCell::new((u64::MAX, Default::default())) }) }
pub(crate) fn fixed(t: &Rc<Tree>, v: Vec<usize>) -> Value { nodes(t, 0, Which::Fixed(v)) }
impl Nodes {
    fn list(&self) -> Rc<Vec<usize>> {
        let now = self.tree.turn.get();
        if self.seen.borrow().0 != now { *self.seen.borrow_mut() = (now, Rc::new(self.tree.of(self.at, &self.which))) }
        self.seen.borrow().1.clone()
    }
}
impl Extra for Nodes {
    fn kind(&self) -> &'static str { match self.which { Which::Links | Which::Named(..) if self.tree.html => "КоллекцияHTML", _ => "СписокУзловDOM" } }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { of_list(i, self, self.list().len(), low, a) }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.list().get(n).map(|k| node(&self.tree, *k))) }
}
/// `Атрибуты` of an element.
struct Attrs { tree: Rc<Tree>, at: usize }
impl Extra for Attrs {
    fn kind(&self) -> &'static str { "КоллекцияИменованныхУзловDOM" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.tree.attrs(self.at).get(n).map(|k| node(&self.tree, *k))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let t = &self.tree;
        // a name, or a namespace and a name
        let find = || -> Res<Option<usize>> { let x = i.text(need(a, 0)?)?; Ok(match given(a, 1) { Some(n) => t.attr(self.at, &i.text(n)?, Some(&x)), None => t.attr(self.at, &x, None) }) };
        Ok(Some(match low {
            "получитьименованныйэлемент" | "getnameditem" => maybe(t, find()?),
            "удалитьименованныйэлемент" | "removenameditem" => { let k = find()?.ok_or("Атрибут не найден")?; t.cut(k); node(t, k) }
            "установитьименованныйэлемент" | "setnameditem" => set_node(t, self.at, need(a, 0)?)?,
            _ => return of_list(i, self, t.attrs(self.at).len(), low, a),
        }))
    }
}
/// Gives an element an attribute that is a node; the one it takes the place of comes back.
fn set_node(t: &Rc<Tree>, e: usize, v: &Value) -> Res {
    let a = mine(t, v)?;
    if t.kind(a) != Kind::Attr { return Err("Нужен АтрибутDOM".into()) }
    if t.up(a).is_some_and(|u| u != e) { return Err("Атрибут уже принадлежит другому элементу".into()) }
    if t.kind(e) != Kind::Element { return Err("Атрибуты есть только у элемента".into()) }
    let was = t.attr(e, &t.name(a), None).filter(|w| *w != a);
    if let Some(w) = was { t.cut(w) }
    t.cut(a);
    let mut n = t.nodes.borrow_mut();
    n[a].up = Some(e);
    n[e].attrs.push(a);
    drop(n);
    Ok(maybe(t, was))
}
/// The number of a node of this very tree.
fn mine(t: &Rc<Tree>, v: &Value) -> Res<usize> {
    let d = of::<Dom>(v).ok_or("Нужен УзелDOM")?;
    if !Rc::ptr_eq(&d.tree, t) { return Err("Узел принадлежит другому документу: сначала ИмпортироватьУзел".into()) }
    Ok(d.at)
}
/// The names elements of HTML have in the language, and the attribute behind.
const LOOKS: &[(&str, &str, &str)] = &[
    ("ид", "id", "id"), ("идентификатор", "id", "id"), ("имякласса", "classname", "class"), ("язык", "lang", "lang"), ("направлениетекста", "dir", "dir"), ("источник", "src", "src"), ("альтернативныйтекст", "alt", "alt"), ("гиперссылка", "href", "href"), ("цель", "target", "target"),
    ("ширина", "width", "width"), ("высота", "height", "height"), ("выравнивание", "align", "align"), ("цвет", "color", "color"), ("начертание", "face", "face"), ("размер", "size", "size"), ("цветфона", "bgcolor", "bgcolor"), ("граница", "border", "border"), ("заголовок", "title", "title"), ("действие", "action", "action"), ("метод", "method", "method"), ("имя", "name", "name"), ("значение", "value", "value"), ("содержимое", "content", "content"),
];
fn look(low: &str) -> Option<&'static str> { LOOKS.iter().find(|x| x.0 == low || x.1 == low).map(|x| x.2) }
impl Dom {
    fn body(&self) -> Option<usize> { let t = &self.tree; let r = t.root()?; t.kids(r).into_iter().find(|k| t.name(*k).eq_ignore_ascii_case("body")) }
    /// The next or the last one beside.
    fn beside(&self, by: isize) -> Option<usize> { let t = &self.tree; let u = t.up(self.at)?; if t.kind(self.at) == Kind::Attr { return None } let l = t.kids(u); let k = l.iter().position(|x| *x == self.at)?; k.checked_add_signed(by).and_then(|k| l.get(k).copied()) }
}
impl Extra for Dom {
    fn kind(&self) -> &'static str {
        let t = &self.tree;
        match t.kind(self.at) {
            Kind::Document => if t.html { "ДокументHTML" } else { "ДокументDOM" }, Kind::Attr => "АтрибутDOM", Kind::Text => "ТекстDOM", Kind::Data => "СекцияCDATADOM", Kind::Comment => "КомментарийDOM", Kind::Order => "ИнструкцияОбработкиDOM", Kind::Piece => "ФрагментДокументаDOM",
            Kind::Element if !t.html => "ЭлементDOM",
            Kind::Element => match t.name(self.at).as_str() {
                "body" => "ЭлементТелоHTML", "div" => "ЭлементБлокHTML", "table" => "ЭлементТаблицаHTML", "tr" => "ЭлементСтрокаТаблицыHTML", "td" | "th" => "ЭлементЯчейкаТаблицыHTML", "img" => "ЭлементКартинкаHTML", "a" => "ЭлементЯкорьHTML", "p" => "ЭлементПараграфHTML", "font" => "ЭлементШрифтHTML", "br" => "ЭлементПереводСтрокиHTML",
                "b" | "i" | "u" | "s" | "em" | "strong" | "small" | "big" | "sub" | "sup" | "tt" | "code" | "span" => "ЭлементФорматированногоТекстаHTML", _ => "ЭлементHTML",
            },
        }
    }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let (t, k) = (&self.tree, self.at);
        let n = t.nodes.borrow()[k].clone();
        let doc = n.kind == Kind::Document;
        let plain = |s: &str| Value::str(s);
        Ok(Some(match low {
            "типузла" | "nodetype" => Value::Sys("ТипУзлаDOM".into(), n.kind.named().into()),
            "имяузла" | "nodename" => plain(match n.kind { Kind::Data => "#cdata-section", _ => &n.name }),
            "локальноеимя" | "localname" => if matches!(n.kind, Kind::Element | Kind::Attr) { plain(n.name.rsplit(':').next().unwrap_or("")) } else { Value::Undefined },
            "префикс" | "prefix" => plain(if matches!(n.kind, Kind::Element | Kind::Attr) { n.name.split_once(':').map_or("", |x| x.0) } else { "" }),
            "uriпространстваимен" | "namespaceuri" => plain(n.ns.as_deref().unwrap_or("")),
            "значениеузла" | "nodevalue" => if matches!(n.kind, Kind::Document | Kind::Element | Kind::Piece) { Value::Undefined } else { plain(&n.value) },
            "текстовоесодержимое" | "textcontent" => plain(&t.text(k)),
            "дочерниеузлы" | "childnodes" => nodes(t, k, Which::Kids),
            "первыйдочерний" | "firstchild" => maybe(t, n.kids.first().copied()), "последнийдочерний" | "lastchild" => maybe(t, n.kids.last().copied()),
            "следующийсоседний" | "nextsibling" => maybe(t, self.beside(1)), "предыдущийсоседний" | "previoussibling" => maybe(t, self.beside(-1)),
            "родительскийузел" | "parentnode" => maybe(t, n.up.filter(|_| n.kind != Kind::Attr)),
            "документвладелец" | "ownerdocument" => if doc { Value::Undefined } else { node(t, 0) },
            "атрибуты" | "attributes" => if n.kind == Kind::Element { value(Attrs { tree: t.clone(), at: k }) } else { Value::Undefined },
            "базовыйuri" | "baseuri" => plain(&t.uri.borrow()),
            // of an element, an attribute, a text
            "имятега" | "tagname" if n.kind == Kind::Element => plain(&n.name),
            "имя" | "name" if n.kind == Kind::Attr => plain(&n.name),
            "значение" | "value" if n.kind == Kind::Attr => plain(&n.value),
            "элементвладелец" | "ownerelement" if n.kind == Kind::Attr => maybe(t, n.up),
            "указан" | "specified" if n.kind == Kind::Attr => Value::Bool(true),
            "данные" | "data" if matches!(n.kind, Kind::Text | Kind::Data | Kind::Comment | Kind::Order) => plain(&n.value),
            "длина" | "length" if matches!(n.kind, Kind::Text | Kind::Data | Kind::Comment) => Value::int(n.value.chars().count() as i64),
            "цель" | "target" if n.kind == Kind::Order => plain(&n.name),
            "элементдокумента" | "documentelement" if doc => maybe(t, t.root()),
            "версияxml" | "xmlversion" if doc => plain(&t.version.borrow()),
            "кодировкаxml" | "xmlencoding" | "кодировка" | "inputencoding" if doc => plain(&t.encoding.borrow()),
            "uriдокумента" | "documenturi" | "url" if doc => plain(&t.uri.borrow()),
            "типдокумента" | "doctype" if doc => Value::Undefined,
            "тело" | "body" if doc && t.html => maybe(t, self.body()),
            "заголовок" | "title" if doc && t.html => plain(&t.named(0, None, "title").first().map(|k| t.text(*k)).unwrap_or_default()),
            "картинки" | "images" if doc && t.html => nodes(t, 0, Which::Named(None, "img".into())), "ссылки" | "links" if doc && t.html => nodes(t, 0, Which::Links), "формы" | "forms" if doc && t.html => nodes(t, 0, Which::Named(None, "form".into())), "якоря" | "anchors" if doc && t.html => nodes(t, 0, Which::Named(None, "a".into())),
            low => match look(low).filter(|_| t.html && n.kind == Kind::Element) { Some(a) => plain(&t.attr_text(k, a).unwrap_or_default()), None => return Ok(None) },
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let (t, k) = (&self.tree, self.at);
        let kind = t.kind(k);
        match low {
            "тело" | "body" if kind == Kind::Document && t.html => {
                let b = mine(t, v)?;
                if t.name(b) != "body" { return Err("Тело: нужен элемент body".into()) }
                let r = match t.root() { Some(r) => r, None => { let r = t.make(Kind::Element, "html", None, "")?; t.put(0, r, None)?; r } };
                let was = self.body().filter(|w| *w != b);
                t.put(r, b, was)?;
                if let Some(w) = was { t.cut(w) }
            }
            "заголовок" | "title" if kind == Kind::Document && t.html => {
                let k = match t.named(0, None, "title").first() { Some(k) => *k, None => { let h = *t.named(0, None, "head").first().ok_or("В документе нет элемента head")?; let k = t.make(Kind::Element, "title", None, "")?; t.put(h, k, None)?; k } };
                t.set_text(k, &i.text(v)?)?
            }
            "текстовоесодержимое" | "textcontent" => t.set_text(k, &i.text(v)?)?,
            "значениеузла" | "nodevalue" if !matches!(kind, Kind::Document | Kind::Element | Kind::Piece) => t.set_text(k, &i.text(v)?)?,
            "значение" | "value" if kind == Kind::Attr => t.set_text(k, &i.text(v)?)?,
            "данные" | "data" if matches!(kind, Kind::Text | Kind::Data | Kind::Comment | Kind::Order) => t.set_text(k, &i.text(v)?)?,
            "uriдокумента" | "documenturi" | "url" if kind == Kind::Document => *t.uri.borrow_mut() = i.text(v)?,
            "версияxml" | "xmlversion" if kind == Kind::Document => *t.version.borrow_mut() = i.text(v)?,
            "префикс" | "prefix" if matches!(kind, Kind::Element | Kind::Attr) => { let p = i.text(v)?; let l = t.local(k); if !p.is_empty() { check(&p)? } t.nodes.borrow_mut()[k].name = if p.is_empty() { l } else { format!("{p}:{l}") }; t.changed() }
            low => match look(low).filter(|_| t.html && kind == Kind::Element) { Some(a) => { t.set_attr(k, a, None, &i.text(v)?)?; } None => return Ok(false) },
        }
        Ok(true)
    }
    fn call(&self, i: &Interp, me: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let (t, k) = (&self.tree, self.at);
        let kind = t.kind(k);
        let doc = kind == Kind::Document;
        let s = |n: usize| -> Res<String> { i.text(need(a, n)?) };
        // «имя» or «пространство, имя»
        let two = || -> Res<(Option<String>, String)> { Ok(match given(a, 1) { Some(n) => (Some(s(0)?), i.text(n)?), None => (None, s(0)?) }) };
        let at = || -> Res<Option<usize>> { let (u, n) = two()?; Ok(t.attr(k, &n, u.as_deref())) };
        let el = |name: &str| if kind == Kind::Element { Ok(()) } else { Err(crate::interp::Exc::from(format!("{name}: нужен элемент"))) };
        Ok(Some(match low {
            "добавитьдочерний" | "appendchild" => { let x = mine(t, need(a, 0)?)?; t.put(k, x, None)?; a[0].clone() }
            "вставитьперед" | "insertbefore" => { let x = mine(t, need(a, 0)?)?; let b = given(a, 1).filter(|v| !matches!(v, Value::Undefined)).map(|v| mine(t, v)).transpose()?; t.put(k, x, b)?; a[0].clone() }
            "удалитьдочерний" | "removechild" => { let x = mine(t, need(a, 0)?)?; if t.up(x) != Some(k) || t.kind(x) == Kind::Attr { return Err("УдалитьДочерний: узел не является дочерним".into()) } t.cut(x); a[0].clone() }
            "заменитьдочерний" | "replacechild" => {
                let (x, old) = (mine(t, need(a, 0)?)?, mine(t, need(a, 1)?)?);
                if x != old {
                    let l = t.kids(k);
                    let next = l.iter().position(|n| *n == old).map(|p| l.get(p + 1).copied().filter(|n| *n != x).or_else(|| l.get(p + 2).copied().filter(|_| l.get(p + 1) == Some(&x)))).ok_or("ЗаменитьДочерний: узел не является дочерним")?;
                    t.cut(old);
                    if let Err(x) = t.put(k, x, next) { t.put(k, old, next)?; return Err(x.into()) }
                }
                a[1].clone()
            }
            "естьдочерниеузлы" | "haschildnodes" => Value::Bool(!t.kids(k).is_empty()),
            "естьатрибуты" | "hasattributes" => Value::Bool(!t.attrs(k).is_empty()),
            "клонироватьузел" | "clonenode" => { let c = t.copy(t, k, given(a, 0).map_or(Ok(true), truth)?)?; node(t, c) }
            "этототжеузел" | "issamenode" => Value::Bool(matches!(need(a, 0)?, Value::Obj(o) if Rc::ptr_eq(o, me))),
            "эквивалентенузлу" | "этоэквивалентныйузел" | "isequalnode" => { let d = of::<Dom>(need(a, 0)?).ok_or("Нужен УзелDOM")?; Value::Bool(same(t, k, &d.tree, d.at)) }
            // texts that stand together become one, empty ones go
            "нормализовать" | "normalize" => {
                for e in t.all(k) {
                    let mut last: Option<usize> = None;
                    for x in t.kids(e) {
                        if t.kind(x) != Kind::Text { last = None; continue }
                        let v = t.nodes.borrow()[x].value.clone();
                        if v.is_empty() { t.cut(x) } else if let Some(l) = last { t.nodes.borrow_mut()[l].value += &v; t.cut(x) } else { last = Some(x) }
                    }
                }
                Value::Undefined
            }
            "найтиuriпространстваимен" | "lookupnamespaceuri" => t.space(k, &s(0)?).map_or(Value::Undefined, |u| Value::str(&u)),
            "найтипрефикс" | "lookupprefix" => {
                let u = s(0)?;
                let (mut at, mut out) = (Some(k), Value::Undefined);
                'up: while let Some(x) = at { for y in t.attrs(x) { let n = t.nodes.borrow()[y].clone(); if n.value == u { if let Some(p) = n.name.strip_prefix("xmlns:") { out = Value::str(p); break 'up } } } at = t.up(x) }
                out
            }
            "получитьэлементыпоимени" | "getelementbytagname" | "getelementsbytagname" if doc || kind == Kind::Element => { let (u, n) = two()?; nodes(t, k, Which::Named(u, n)) }
            // of an element
            "получитьатрибут" | "getattribute" => { el("ПолучитьАтрибут")?; at()?.map_or(Value::Undefined, |a| Value::str(&t.text(a))) }
            "получитьузелатрибута" | "getattributenode" => { el("ПолучитьУзелАтрибута")?; maybe(t, at()?) }
            "естьатрибут" | "hasattribute" => Value::Bool(at()?.is_some()),
            "установитьатрибут" | "setattribute" => { el("УстановитьАтрибут")?; let (u, n, v) = if given(a, 2).is_some() { (Some(s(0)?), s(1)?, s(2)?) } else { (None, s(0)?, s(1)?) }; check(&n)?; t.set_attr(k, &n, u.as_deref(), &v)?; Value::Undefined }
            "удалитьатрибут" | "removeattribute" => { if let Some(a) = at()? { t.cut(a) } Value::Undefined }
            "установитьузелатрибута" | "setattributenode" => set_node(t, k, need(a, 0)?)?,
            "удалитьузелатрибута" | "removeattributenode" => { let x = mine(t, need(a, 0)?)?; if t.up(x) != Some(k) { return Err("Атрибут не найден".into()) } t.cut(x); a[0].clone() }
            // of a text
            "подстрокаданных" | "substringdata" if kind != Kind::Element => { let (f, n) = (idx(need(a, 0)?)?, idx(need(a, 1)?)?); Value::str(&t.text(k).chars().skip(f).take(n).collect::<String>()) }
            "добавитьданные" | "appenddata" if matches!(kind, Kind::Text | Kind::Data | Kind::Comment) => { let v = t.text(k) + &s(0)?; t.set_text(k, &v)?; Value::Undefined }
            // of a document
            "создатьэлемент" | "createelement" if doc => { let (u, n) = two()?; check(&n)?; let x = t.make(Kind::Element, &t.cased(&n), u.as_deref(), "")?; node(t, x) }
            "создатьатрибут" | "createattribute" if doc => { let (u, n) = two()?; check(&n)?; let x = t.make(Kind::Attr, &t.cased(&n), u.as_deref(), "")?; node(t, x) }
            "создатьтекстовыйузел" | "createtextnode" if doc => { let x = t.make(Kind::Text, "#text", None, &s(0)?)?; node(t, x) }
            "создатьсекциюcdata" | "createcdatasection" if doc => { let x = t.make(Kind::Data, "#cdata-section", None, &s(0)?)?; node(t, x) }
            "создатькомментарий" | "createcomment" if doc => { let x = t.make(Kind::Comment, "#comment", None, &s(0)?)?; node(t, x) }
            "создатьинструкциюобработки" | "createprocessinginstruction" if doc => { let n = s(0)?; check(&n)?; let x = t.make(Kind::Order, &n, None, &s(1)?)?; node(t, x) }
            "создатьфрагментдокумента" | "createdocumentfragment" if doc => { let x = t.make(Kind::Piece, "#document-fragment", None, "")?; node(t, x) }
            "импортироватьузел" | "importnode" if doc => { let d = of::<Dom>(need(a, 0)?).ok_or("ИмпортироватьУзел: нужен УзелDOM")?; if t2(d) == Kind::Document { return Err("ИмпортироватьУзел: документ нельзя импортировать".into()) } let x = t.copy(&d.tree, d.at, given(a, 1).map_or(Ok(true), truth)?)?; node(t, x) }
            "получитьэлементпоидентификатору" | "getelementbyid" if doc => { let id = s(0)?; maybe(t, t.all(0).into_iter().find(|x| t.kind(*x) == Kind::Element && t.attr_text(*x, "id").is_some_and(|v| v == id))) }
            "создатьразыменовательпи" | "создатьразыменовательпространствимен" | "creatensresolver" => value(Spaces { near: Some((t.clone(), match given(a, 0) { Some(v) => mine(t, v)?, None => k })), own: vec![] }),
            "вычислитьвыражениеxpath" | "evaluatexpathexpression" | "evaluate" if doc => {
                let of_ = match given(a, 1) { Some(Value::Undefined) | None => 0, Some(v) => mine(t, v)? };
                let spaces = given(a, 2).filter(|v| !matches!(v, Value::Undefined));
                let own = Spaces { near: Some((t.clone(), 0)), own: vec![] };
                let r = match spaces { Some(v) => of::<Spaces>(v).ok_or("ВычислитьВыражениеXPath: нужен РазыменовательПространствИменDOM")?, None => &own };
                let how = given(a, 3).map(|v| i.text(v)).transpose()?.unwrap_or_default();
                crate::xpath::evaluate(t, of_, &s(0)?, r, &how)?
            }
            "найтипофильтру" | "findbyfilter" if doc && t.html => fixed(t, crate::html::filtered(i, t, &s(0)?)?),
            "удалитьпофильтру" | "removebyfilter" | "deletebyfilter" if doc && t.html => { for x in crate::html::filtered(i, t, &s(0)?)? { t.cut(x) } Value::Undefined }
            _ => return Ok(None),
        }))
    }
}
fn t2(d: &Dom) -> Kind { d.tree.kind(d.at) }
/// A name of an element or an attribute.
fn check(n: &str) -> Res<()> {
    let good = n.chars().next().is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | ':')) && n.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.' | '\u{b7}'));
    if good { Ok(()) } else { Err(format!("Недопустимое имя «{n}»").into()) }
}
fn same(a: &Tree, x: usize, b: &Tree, y: usize) -> bool {
    let (l, m) = (a.all(x), b.all(y));
    let (p, q) = (a.nodes.borrow(), b.nodes.borrow());
    l.len() == m.len() && l.iter().zip(&m).all(|(x, y)| {
        let (x, y) = (&p[*x], &q[*y]);
        x.kind == y.kind && x.name == y.name && x.value == y.value && x.ns.as_deref().unwrap_or("") == y.ns.as_deref().unwrap_or("") && x.kids.len() == y.kids.len() && x.attrs.len() == y.attrs.len()
            && x.attrs.iter().all(|k| y.attrs.iter().any(|j| p[*k].name == q[*j].name && p[*k].value == q[*j].value))
    })
}
/// `РазыменовательПространствИменDOM`: of a node, or of pairs that are given.
pub struct Spaces { near: Option<(Rc<Tree>, usize)>, own: Vec<(String, String)> }
impl Spaces {
    pub fn at(t: &Rc<Tree>, k: usize) -> Spaces { Spaces { near: Some((t.clone(), k)), own: vec![] } }
    pub fn uri(&self, prefix: &str) -> Option<String> {
        if let Some(x) = self.own.iter().find(|x| x.0 == prefix) { return Some(x.1.clone()) }
        let (t, k) = self.near.as_ref()?;
        // a document answers for its element
        let k = if t.kind(*k) == Kind::Document { t.root()? } else { *k };
        // «xmlns» in an expression stands for the space without a prefix
        t.space(k, prefix).or_else(|| if prefix == "xmlns" { t.space(k, "") } else { None }).or_else(|| {
            // a prefix that is declared deeper is still known when nobody else has it
            let all = t.all(0);
            let n = t.nodes.borrow();
            let name = format!("xmlns:{prefix}");
            all.into_iter().flat_map(|k| n[k].attrs.iter()).find(|a| n[**a].name == name).map(|a| n[*a].value.clone())
        })
    }
}
impl Extra for Spaces {
    fn kind(&self) -> &'static str { "РазыменовательПространствИменDOM" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(match low { "найтиuriпространстваимен" | "lookupnamespaceuri" => Some(self.uri(&i.text(need(a, 0)?)?).map_or(Value::Undefined, |u| Value::str(&u))), _ => None })
    }
}
/// Reads a document, or the element a reader stands at. What is outside the text, such as external entities, is never read.
pub(crate) fn build(r: &mut Reader) -> Result<Rc<Tree>, String> {
    let t = Tree::new(false);
    let (mut at, mut deep) = (0, 0);
    if matches!(r.node(), xml::Node::Nothing) && !r.read()? { return Err("Нет данных XML для построения документа".into()) }
    loop {
        match r.node() {
            xml::Node::Start { name, ns, attrs, .. } => {
                deep += 1;
                if deep > DEEP { return Err(format!("Вложенность документа больше {DEEP}")) }
                let e = t.make(Kind::Element, name, Some(ns), "")?;
                let own = r.declared().iter().map(|(p, u)| (if p.is_empty() { "xmlns".to_string() } else { format!("xmlns:{p}") }, u.clone(), XMLNS.to_string()));
                let rest = attrs.iter().map(|(n, v)| (n.clone(), v.clone(), n.split_once(':').and_then(|p| r.space(p.0)).unwrap_or("").to_string()));
                for (n, v, u) in own.chain(rest).collect::<Vec<_>>() { let a = t.make(Kind::Attr, &n, Some(&u), &v)?; let mut l = t.nodes.borrow_mut(); l[a].up = Some(e); l[e].attrs.push(a); }
                t.add(at, e);
                at = e;
            }
            xml::Node::End { .. } => { deep = deep.saturating_sub(1); at = t.up(at).unwrap_or(0); if at == 0 && r.nested() { r.read()?; break } }
            xml::Node::Text(s) | xml::Node::Space(s) => if at != 0 { let x = t.make(Kind::Text, "#text", None, s)?; t.add(at, x) },
            xml::Node::Data(s) => { let x = t.make(Kind::Data, "#cdata-section", None, s)?; t.add(at, x) }
            xml::Node::Comment(s) => { let x = t.make(Kind::Comment, "#comment", None, s)?; t.add(at, x) }
            xml::Node::Order(n, s) => { let x = t.make(Kind::Order, n, None, s)?; t.add(at, x) }
            xml::Node::Declaration | xml::Node::Nothing => {}
        }
        if !r.read()? { break }
    }
    if at != 0 { return Err("Неожиданный конец XML".into()) }
    Ok(t)
}
/// Writes a node with all that is inside.
pub(crate) fn write(t: &Tree, top: usize, w: &mut Writer) -> Result<(), String> {
    if !w.ready { return Err("Запись XML не открыта".into()) }
    // prefixes known here: how deep they were said
    let mut known: Vec<(usize, String, String)> = vec![(0, String::new(), w.default_ns().to_string())];
    let mut wait = vec![(top, false)];
    let mut deep = 0;
    while let Some((k, end)) = wait.pop() {
        if end { w.end()?; known.retain(|x| x.0 < deep); deep -= 1; continue }
        let n = t.nodes.borrow()[k].clone();
        match n.kind {
            Kind::Document => { if !t.html && !w.begun() { w.set_head(&t.version.borrow()); w.declaration() } wait.extend(n.kids.iter().rev().map(|k| (*k, false))) }
            Kind::Piece => wait.extend(n.kids.iter().rev().map(|k| (*k, false))),
            Kind::Element => {
                deep += 1;
                w.start(&n.name, None);
                let attrs: Vec<Node> = { let l = t.nodes.borrow(); n.attrs.iter().map(|a| l[*a].clone()).collect() };
                for a in &attrs { if let Some(p) = a.name.strip_prefix("xmlns").filter(|p| p.is_empty() || p.starts_with(':')) { known.push((deep, p.trim_start_matches(':').into(), a.value.clone())) } }
                // a space nobody has declared yet
                let mut more: Vec<(String, String)> = vec![];
                if !w.html {
                    for x in std::iter::once(&n).chain(&attrs) {
                        let p = x.name.split_once(':').map_or("", |p| p.0);
                        let Some(u) = x.ns.as_deref().filter(|_| p != "xml" && p != "xmlns" && x.name != "xmlns") else { continue };
                        if x.kind == Kind::Attr && (p.is_empty() || u.is_empty()) { continue }
                        if known.iter().rev().find(|k| k.1 == p).map_or("", |k| k.2.as_str()) == u { continue }
                        known.push((deep, p.into(), u.into()));
                        more.push((if p.is_empty() { "xmlns".into() } else { format!("xmlns:{p}") }, u.into()));
                    }
                }
                for (n, v) in more.iter().map(|x| (&x.0, &x.1)).chain(attrs.iter().map(|a| (&a.name, &a.value))) { w.attr(n, v)? }
                wait.push((k, true));
                wait.extend(n.kids.iter().rev().map(|k| (*k, false)));
            }
            Kind::Attr => {}
            Kind::Text => if w.html && n.up.is_some_and(|u| crate::html::raw(&t.name(u))) { w.raw(&n.value) } else if !(w.pretty && n.value.trim().is_empty()) { w.text(&n.value) },
            Kind::Data => if w.html { w.text(&n.value) } else { w.raw(&format!("<![CDATA[{}]]>", n.value.replace("]]>", "]]]]><![CDATA[>"))) },
            Kind::Comment => w.aside(&format!("<!--{}-->", n.value.replace("--", "- -"))),
            Kind::Order => w.aside(&format!("<?{} {}?>", n.name, n.value.replace("?>", "? >"))),
        }
    }
    Ok(())
}
/// `ПостроительDOM`, `ЗаписьDOM`
struct Builder;
struct Printer;
impl Extra for Builder {
    fn kind(&self) -> &'static str { "ПостроительDOM" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, _: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "прочитать" | "read") { return Ok(None) }
        let v = need(a, 0)?;
        if let Some(h) = of::<crate::html::Reading>(v) { return Ok(Some(node(&h.take()?, 0))) }
        match v { Value::Obj(o) => if let Obj::XmlReader(r) = &**o { return Ok(Some(node(&build(&mut r.borrow_mut())?, 0))) }, _ => {} }
        Err("ПостроительDOM.Прочитать: нужно ЧтениеXML или ЧтениеHTML".into())
    }
}
impl Extra for Printer {
    fn kind(&self) -> &'static str { "ЗаписьDOM" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, _: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "записать" | "write") { return Ok(None) }
        let d = of::<Dom>(need(a, 0)?).ok_or("ЗаписьDOM.Записать: нужен узел документа")?;
        if let Value::Obj(o) = need(a, 1)? { if let Obj::XmlWriter(w) = &**o { write(&d.tree, d.at, &mut w.borrow_mut())?; return Ok(Some(Value::Undefined)) } }
        Err("ЗаписьDOM.Записать: нужна ЗаписьXML или ЗаписьHTML".into())
    }
}
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "построительdom" => value(Builder), "записьdom" => value(Printer),
        // a document that is empty; the usual space and the name of its element may be given
        "документdom" => { let t = Tree::new(false); if let Some(n) = given(a, 1) { let e = t.make(Kind::Element, &i.text(n)?, Some(&i.text(&a[0])?), "")?; t.put(0, e, None)? } node(&t, 0) }
        "документhtml" => node(&crate::html::blank()?, 0),
        "разыменовательпространствименdom" => match need(a, 0)? {
            v if of::<Dom>(v).is_some() => { let d = of::<Dom>(v).ok_or("Нужен УзелDOM")?; value(Spaces { near: Some((d.tree.clone(), d.at)), own: vec![] }) }
            v @ Value::Obj(o) if matches!(&**o, Obj::Map(_) | Obj::Struct(_)) => { let (mut own, mut n) = (vec![], 0); while let Some(x) = i.nth(v, n)? { own.push((i.text(&i.get(&x, "ключ")?)?, i.text(&i.get(&x, "значение")?)?)); n += 1 } value(Spaces { near: None, own }) }
            v => value(Spaces { near: None, own: vec![(i.text(v)?, i.text(need(a, 1)?)?)] }),
        },
        "чтениеhtml" => value(crate::html::Reading::default()),
        "записьhtml" => Value::obj(Obj::XmlWriter(Box::new(RefCell::new(Writer::of_html())))),
        _ => return Ok(None),
    }))
}
