//! `ЗаписьXML` and `ЧтениеXML`, and the XML form of values and objects: `ЗаписатьXML`, `ПрочитатьXML`, `ВозможностьЧтенияXML`.
//! The form of an object follows the public one of the platform as remembered: `<CatalogObject.Товары xmlns="…/current-config">` with
//! standard fields in English (`Ref`, `Code`, `Description`), tabular sections as `<Row>`, record sets with `<Filter>` and `<Record>`,
//! `xsi:type` on a value of a field of several types, `xsi:nil` for Неопределено. It was not compared with a real dump.
use crate::db;
use crate::interp::{Exc, Interp, Res};
use crate::meta::{Kind, Ty};
use crate::objects::*;
use crate::value::{self, Value};
use std::cell::RefCell;
use std::rc::Rc;

pub const CFG: &str = "http://v8.1c.ru/8.1/data/enterprise/current-config";
pub const XS: &str = "http://www.w3.org/2001/XMLSchema";
pub const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
pub const CORE: &str = "http://v8.1c.ru/8.1/data/core";
pub const ENTERPRISE: &str = "http://v8.1c.ru/8.1/data/enterprise";
/// Standard fields as XML names them (`meta::STANDARD` has them in lower case).
const TAGS: &[(&str, &str)] = &[
    ("ссылка", "Ref"), ("код", "Code"), ("наименование", "Description"), ("номер", "Number"), ("дата", "Date"), ("проведен", "Posted"), ("пометкаудаления", "DeletionMark"), ("родитель", "Parent"), ("владелец", "Owner"),
    ("этогруппа", "IsFolder"), ("номерстроки", "LineNumber"), ("период", "Period"), ("регистратор", "Recorder"), ("активность", "Active"), ("виддвижения", "RecordType"), ("имяпредопределенныхданных", "PredefinedDataName"),
    ("типзначения", "ValueType"), ("порядок", "Order"), ("вид", "Type"), ("забалансовый", "OffBalance"), ("счет", "Account"), ("счетдт", "AccountDr"), ("счеткт", "AccountCr"), ("видрасчета", "CalculationType"), ("периодрегистрации", "RegistrationPeriod"),
    ("периоддействия", "ActionPeriod"), ("периоддействияначало", "BegOfActionPeriod"), ("периоддействияконец", "EndOfActionPeriod"), ("базовыйпериодначало", "BegOfBasePeriod"), ("базовыйпериодконец", "EndOfBasePeriod"), ("сторно", "ReversingEntry"), ("объектперерасчета", "RecalculationObject"),
    ("бизнеспроцесс", "BusinessProcess"), ("выполнена", "Executed"), ("точкамаршрута", "RoutePoint"), ("стартован", "Started"), ("завершен", "Completed"), ("ведущаязадача", "HeadTask"),
    ("этотузел", "ThisNode"), ("номеротправленного", "SentNo"), ("номерпринятого", "ReceivedNo"), ("значение", "Value"),
];

fn esc(s: &str, attr: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c { '<' => o += "&lt;", '>' => o += "&gt;", '&' => o += "&amp;", '"' if attr => o += "&quot;", '\r' if attr => o += "&#13;", '\n' if attr => o += "&#10;", '\t' if attr => o += "&#9;", c => o.push(c) }
    }
    o
}
/// `ЗаписьXML`: writes into a string or a file; no indentation.
#[derive(Default)]
pub struct Writer {
    out: String, file: Option<String>, pub ready: bool,
    /// Open elements: the name and the default namespace inside it.
    open: Vec<(String, String)>,
    /// The start tag is not finished yet.
    tag: bool,
}
impl Writer {
    fn default_ns(&self) -> &str { self.open.last().map_or("", |o| o.1.as_str()) }
    fn finish_tag(&mut self) { if self.tag { self.out.push('>'); self.tag = false; } }
    pub fn declaration(&mut self) { self.out += "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"; }
    pub fn start(&mut self, name: &str, ns: Option<&str>) {
        self.finish_tag();
        self.out += &format!("<{name}");
        let mut inside = self.default_ns().to_string();
        if let Some(u) = ns {
            match name.split_once(':') {
                Some((p, _)) => self.out += &format!(" xmlns:{p}=\"{}\"", esc(u, true)),
                None if u != inside => { self.out += &format!(" xmlns=\"{}\"", esc(u, true)); inside = u.to_string(); }
                None => {}
            }
        }
        self.open.push((name.to_string(), inside));
        self.tag = true;
    }
    pub fn attr(&mut self, name: &str, value: &str) -> Result<(), String> {
        if !self.tag { return Err("Атрибут можно записать только сразу после начала элемента".into()); }
        self.out += &format!(" {name}=\"{}\"", esc(value, true));
        Ok(())
    }
    pub fn text(&mut self, s: &str) { self.finish_tag(); self.out += &esc(s, false); }
    pub fn raw(&mut self, s: &str) { self.finish_tag(); self.out += s; }
    pub fn end(&mut self) -> Result<(), String> {
        let (name, _) = self.open.pop().ok_or("Нет открытого элемента")?;
        if self.tag { self.out += "/>"; self.tag = false; } else { self.out += &format!("</{name}>"); }
        Ok(())
    }
    /// A text element in one go.
    pub fn simple(&mut self, name: &str, text: &str) { self.start(name, None); self.text(text); let _ = self.end(); }
    pub fn close(&mut self) -> Result<Value, String> {
        self.finish_tag();
        if !self.ready { return Err("Запись XML не открыта".into()); }
        let r = match &self.file { Some(f) => { std::fs::write(f, &self.out).map_err(|e| format!("Не удалось записать файл «{f}»: {e}"))?; Value::Undefined } None => Value::str(&self.out) };
        *self = Writer::default();
        Ok(r)
    }
}

/// A node of a document as `ЧтениеXML` shows it.
pub enum Node { Nothing, Declaration, Start { name: String, local: String, ns: String, attrs: Vec<(String, String)>, empty: bool }, End { name: String, local: String }, Text(String), Space(String), Comment(String) }
impl Node {
    fn kind(&self) -> &'static str {
        match self { Node::Nothing => "Ничего", Node::Declaration => "ОбъявлениеXML", Node::Start { .. } => "НачалоЭлемента", Node::End { .. } => "КонецЭлемента", Node::Text(_) => "Текст", Node::Space(_) => "ПробельныеСимволы", Node::Comment(_) => "Комментарий" }
    }
}
/// `ЧтениеXML`: the whole document is parsed when it is opened, then given node by node.
#[derive(Default)]
pub struct Reader { nodes: Vec<Node>, at: Option<usize> }
fn flatten(n: roxmltree::Node, out: &mut Vec<Node>) {
    match n.node_type() {
        roxmltree::NodeType::Element => {
            let t = n.tag_name();
            let full = |ns: Option<&str>, local: &str| match ns.and_then(|u| n.lookup_prefix(u)).filter(|p| !p.is_empty()) { Some(p) => format!("{p}:{local}"), None => local.to_string() };
            let name = full(t.namespace(), t.name());
            let attrs = n.attributes().map(|a| (full(a.namespace(), a.name()), a.value().to_string())).collect();
            let empty = !n.has_children();
            out.push(Node::Start { name: name.clone(), local: t.name().to_string(), ns: t.namespace().unwrap_or("").to_string(), attrs, empty });
            for c in n.children() { flatten(c, out) }
            out.push(Node::End { name, local: t.name().to_string() });
        }
        roxmltree::NodeType::Text => { let t = n.text().unwrap_or(""); out.push(if t.trim().is_empty() { Node::Space(t.to_string()) } else { Node::Text(t.to_string()) }) }
        roxmltree::NodeType::Comment => out.push(Node::Comment(n.text().unwrap_or("").to_string())),
        _ => for c in n.children() { flatten(c, out) },
    }
}
impl Reader {
    pub fn open(text: &str) -> Result<Reader, String> {
        let text = text.trim_start_matches('\u{feff}');
        let d = roxmltree::Document::parse(text).map_err(|e| format!("Ошибка разбора XML: {e}"))?;
        let mut nodes = vec![];
        if text.trim_start().starts_with("<?xml") { nodes.push(Node::Declaration) }
        flatten(d.root(), &mut nodes);
        Ok(Reader { nodes, at: None })
    }
    pub fn node(&self) -> &Node { static NOTHING: Node = Node::Nothing; self.at.and_then(|i| self.nodes.get(i)).unwrap_or(&NOTHING) }
    /// `Прочитать`: to the next node.
    pub fn read(&mut self) -> bool { let i = self.at.map_or(0, |i| i + 1); self.at = Some(i); i < self.nodes.len() }
    /// Over whitespace, comments and the declaration, to a node that matters; the first node when nothing is read yet.
    pub fn skip_space(&mut self) { if self.at.is_none() { self.read(); } while matches!(self.node(), Node::Space(_) | Node::Comment(_) | Node::Declaration) { if !self.read() { break } } }
    fn start(&self) -> Result<(String, Vec<(String, String)>), String> {
        match self.node() { Node::Start { local, attrs, .. } => Ok((local.clone(), attrs.clone())), n => Err(format!("Ожидается начало элемента, а не {}", n.kind())) }
    }
    /// Takes the start of an element: its local name and attributes; the reader stands on the first node inside.
    pub fn enter(&mut self) -> Result<(String, Vec<(String, String)>), String> { self.skip_space(); let r = self.start()?; self.read(); Ok(r) }
    /// Inside an element: `true` at the start of the next child, `false` when its end is taken.
    pub fn more(&mut self) -> Result<bool, String> {
        self.skip_space();
        match self.node() { Node::Start { .. } => Ok(true), Node::End { .. } => { self.read(); Ok(false) } n => Err(format!("Ожидается элемент или его конец, а не {}", n.kind())) }
    }
    /// The text up to the end of the element, which is taken.
    pub fn text(&mut self) -> Result<String, String> {
        let mut t = String::new();
        loop {
            match self.node() { Node::Text(s) | Node::Space(s) => t += s, Node::Comment(_) => {} Node::End { .. } => { self.read(); return Ok(t) } n => return Err(format!("Внутри значения не ожидается {}", n.kind())) }
            if !self.read() { return Err("Неожиданный конец XML".into()); }
        }
    }
    /// The current element with all that is inside; the reader stands after its end.
    pub fn skip(&mut self) -> Result<(), String> {
        self.skip_space();
        if !matches!(self.node(), Node::Start { .. }) { self.read(); return Ok(()); }
        // an empty element has its end node, too
        let mut depth = 0;
        loop {
            match self.node() { Node::Start { .. } => depth += 1, Node::End { .. } => depth -= 1, _ => {} }
            let more = self.read();
            if depth == 0 { return Ok(()); }
            if !more { return Err("Неожиданный конец XML".into()); }
        }
    }
}
fn attr<'a>(attrs: &'a [(String, String)], local: &str) -> Option<&'a str> { attrs.iter().find(|a| a.0.rsplit(':').next() == Some(local)).map(|a| a.1.as_str()) }
fn local(s: &str) -> &str { s.rsplit(':').next().unwrap_or(s) }
pub fn uuid_text(id: &[u8; 16]) -> String { let h = value::hex(id); format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]) }
pub fn date_text(d: i64) -> String { let (y, m, d, h, mi, s) = value::split_date(d); format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}") }
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    let digits: String = s.chars().take(19).filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 8 { return value::parse_date(&digits) }
    if digits.len() != 14 || s.len() < 19 { return None; }
    let n = |a: usize, b: usize| digits[a..b].parse::<i64>().unwrap_or(0);
    if n(0, 4) == 1 && n(4, 6) == 1 && n(6, 8) == 1 { return Some(value::make_date(1, 1, 1, n(8, 10), n(10, 12), n(12, 14))) }
    value::parse_date(&digits)
}
fn num(s: &str) -> Result<Value, String> { s.trim().parse::<rust_decimal::Decimal>().map(|n| Value::Num(n.normalize())).map_err(|_| format!("Не число: «{s}»")) }
fn id_of(s: &str) -> Result<[u8; 16], String> { crate::meta::uuid(s.trim()).ok_or_else(|| format!("Не уникальный идентификатор: «{s}»")) }
fn reader(o: &Rc<Obj>) -> Res<&RefCell<Reader>> { if let Obj::XmlReader(r) = &**o { Ok(r) } else { Err("Нужно ЧтениеXML".into()) } }
fn writer(o: &Rc<Obj>) -> Res<&RefCell<Writer>> { if let Obj::XmlWriter(w) = &**o { Ok(w) } else { Err("Нужна ЗаписьXML".into()) } }

impl Interp {
    /// `CatalogRef.Товары`: the type of a reference in XML.
    pub(crate) fn xml_type(&self, m: usize, what: &str) -> String { let o = self.meta(m); format!("{}{what}.{}", o.kind.tag(), o.name) }
    /// The metadata object of `CatalogObject.Товары`, with the word after the kind.
    fn xml_object(&self, name: &str) -> Option<(usize, &'static str)> {
        let (head, n) = local(name).split_once('.')?;
        for w in ["Object", "Ref", "RecordSet", "ValueManager", "RecordManager"] {
            if let Some(k) = head.strip_suffix(w).and_then(Kind::by_tag) { return Some((self.cfg.find(k, &n.to_lowercase())?, w)); }
        }
        None
    }
    /// An element with a value: `xsi:type` when the field may hold several types or there is no field.
    fn write_value(&self, w: &mut Writer, name: &str, v: &Value, ty: Option<&Ty>) -> Res<()> {
        let typed = ty.is_none_or(|t| t.mixed() && !t.store);
        w.start(name, None);
        self.write_body(w, v, typed)?;
        Ok(w.end()?)
    }
    /// The attributes and the content of a value into the element that is open.
    fn write_body(&self, w: &mut Writer, v: &Value, typed: bool) -> Res<()> {
        let text = match v {
            Value::Undefined | Value::Null => { w.attr("xsi:nil", "true")?; return Ok(()) }
            Value::Bool(b) => { if typed { w.attr("xsi:type", "xs:boolean")? } if *b { "true" } else { "false" }.to_string() }
            Value::Num(n) => { if typed { w.attr("xsi:type", "xs:decimal")? } db::num_sql(*n) }
            Value::Str(s) => { if typed { w.attr("xsi:type", "xs:string")? } s.to_string() }
            Value::Date(d) => { if typed { w.attr("xsi:type", "xs:dateTime")? } date_text(*d) }
            Value::Ref(m, id) => { if typed { w.attr("xsi:type", &self.xml_type(*m, "Ref"))? } uuid_text(id) }
            Value::Sys(t, x) if &**t == "УникальныйИдентификатор" => { if typed { w.attr("xsi:type", "UUID")? } x.to_string() }
            Value::Sys(t, x) => { let (et, ev) = crate::builtins::enum_english(t, x).ok_or_else(|| format!("Значение «{t}.{x}» нельзя записать в XML"))?; if typed { w.attr("xsi:type", et)? } ev.to_string() }
            Value::Type(t) => { if typed { w.attr("xsi:type", "Type")? } t.to_string() }
            Value::Obj(o) => {
                match &**o {
                    Obj::Store(b) => { if typed { w.attr("xsi:type", "ValueStorage")? } w.text(&crate::picture::base64(b)); }
                    Obj::Bytes(b) => { if typed { w.attr("xsi:type", "xs:base64Binary")? } w.text(&crate::picture::base64(b)); }
                    Obj::Types(t) => { if typed { w.attr("xsi:type", "TypeDescription")? } self.write_types(w, t)?; }
                    Obj::Array(a) => { if typed { w.attr("xsi:type", "Array")? } for x in a.borrow().iter() { self.write_value(w, "Value", x, None)? } }
                    Obj::Struct(s) => { if typed { w.attr("xsi:type", "Structure")? } for n in s.borrow().iter() { w.start("Property", None); w.attr("name", &n.name)?; self.write_value(w, "Value", &n.value, None)?; w.end()?; } }
                    Obj::Map(m) => { if typed { w.attr("xsi:type", "Map")? } for (k, v) in m.borrow().items.iter().flatten() { w.start("pair", None); self.write_value(w, "Key", k, None)?; self.write_value(w, "Value", v, None)?; w.end()?; } }
                    o => return Err(format!("Значение типа «{}» нельзя записать в XML", o.type_name()).into()),
                }
                return Ok(());
            }
        };
        w.text(&text);
        Ok(())
    }
    fn write_types(&self, w: &mut Writer, t: &Ty) -> Res<()> {
        if let Some(n) = t.num { w.simple("Type", "xs:decimal"); w.start("NumberQualifiers", None); w.simple("FractionDigits", &n.to_string()); w.end()?; }
        if let Some(n) = t.str { w.simple("Type", "xs:string"); w.start("StringQualifiers", None); w.simple("Length", &n.to_string()); w.end()?; }
        if t.date { w.simple("Type", "xs:dateTime"); }
        if t.boolean { w.simple("Type", "xs:boolean"); }
        for r in &t.refs { w.simple("Type", &self.xml_type(*r, "Ref")); }
        Ok(())
    }
    /// A field of an object or a record: the English name of a standard one; an attribute keeps its own name.
    fn field_tag(f: &crate::meta::Field) -> String { if f.role != crate::meta::Role::Std { return f.name.clone() } TAGS.iter().find(|t| t.0 == f.low).map_or_else(|| f.name.clone(), |t| t.1.to_string()) }
    fn write_fields(&self, w: &mut Writer, f: &[crate::meta::Field], v: &[Value]) -> Res<()> {
        for (f, v) in f.iter().zip(v) { self.write_value(w, &Self::field_tag(f), v, Some(&f.ty))?; }
        Ok(())
    }
    /// `ЗаписатьXML(ЗаписьXML, Значение)`
    pub(crate) fn write_xml(&self, wo: &Rc<Obj>, v: &Value) -> Res<()> {
        let w = &mut *writer(wo)?.borrow_mut();
        if !w.ready { return Err("Запись XML не открыта".into()); }
        let root = |w: &mut Writer, name: &str, ns: &str| -> Res<()> { w.start(name, Some(ns)); w.attr("xmlns:xs", XS)?; w.attr("xmlns:xsi", XSI)?; Ok(()) };
        match v {
            Value::Obj(o) => match &**o {
                Obj::Data(d) if self.meta(d.meta).kind == Kind::Constant => { root(w, &self.xml_type(d.meta, "ValueManager"), CFG)?; self.write_value(w, "Value", &d.fields.borrow()[0], Some(&self.meta(d.meta).fields[0].ty))?; }
                Obj::Data(d) if self.meta(d.meta).kind.stored() => {
                    let m = self.meta(d.meta);
                    root(w, &self.xml_type(d.meta, "Object"), CFG)?;
                    let mut f = d.fields.borrow().clone();
                    f[0] = Value::Ref(d.meta, d.id.get());
                    self.write_fields(w, &m.fields, &f)?;
                    for (t, s) in m.tabs.iter().zip(&d.tabs) {
                        let Obj::RecordSet(s) = &**s else { continue };
                        w.start(&t.name, None);
                        for r in s.rows.borrow().iter() { if let Obj::Record(r) = &**r { w.start("Row", None); self.write_fields(w, &t.fields, &r.fields.borrow())?; w.end()?; } }
                        w.end()?;
                    }
                }
                Obj::RecordSet(s) if s.tab.is_none() => {
                    let m = self.meta(s.meta);
                    root(w, &self.xml_type(s.meta, "RecordSet"), CFG)?;
                    w.start("Filter", None);
                    for (i, v) in s.filter.borrow().iter() { self.write_value(w, &Self::field_tag(&m.fields[*i]), v, Some(&m.fields[*i].ty))?; }
                    w.end()?;
                    for r in s.rows.borrow().iter() { if let Obj::Record(r) = &**r { w.start("Record", None); self.write_fields(w, &m.fields, &r.fields.borrow())?; w.end()?; } }
                }
                Obj::Deletion(r) => { root(w, "ObjectDeletion", ENTERPRISE)?; self.write_value(w, "Ref", r, None)?; }
                Obj::Store(_) => { root(w, "ValueStorage", CORE)?; self.write_body(w, v, false)?; }
                Obj::Bytes(_) => { root(w, "base64Binary", XS)?; self.write_body(w, v, false)?; }
                Obj::Array(_) | Obj::Struct(_) | Obj::Map(_) | Obj::Types(_) => { let n = match &**o { Obj::Array(_) => "Array", Obj::Struct(_) => "Structure", Obj::Map(_) => "Map", _ => "TypeDescription" }; root(w, n, CORE)?; self.write_body(w, v, false)?; }
                o => return Err(format!("Значение типа «{}» нельзя записать в XML", o.type_name()).into()),
            },
            Value::Ref(m, id) => { root(w, &self.xml_type(*m, "Ref"), CFG)?; w.text(&uuid_text(id)); }
            Value::Undefined => root(w, "Undefined", CORE)?,
            Value::Bool(b) => { root(w, "boolean", XS)?; w.text(if *b { "true" } else { "false" }); }
            Value::Num(n) => { root(w, "decimal", XS)?; w.text(&db::num_sql(*n)); }
            Value::Str(s) => { root(w, "string", XS)?; w.text(s); }
            Value::Date(d) => { root(w, "dateTime", XS)?; w.text(&date_text(*d)); }
            Value::Sys(t, x) if &**t == "УникальныйИдентификатор" => { root(w, "UUID", CORE)?; w.text(x); }
            Value::Sys(t, x) => { let (et, ev) = crate::builtins::enum_english(t, x).ok_or_else(|| format!("Значение «{t}.{x}» нельзя записать в XML"))?; root(w, et, ENTERPRISE)?; w.text(ev); }
            v => return Err(format!("Значение «{}» нельзя записать в XML", v.text()).into()),
        }
        Ok(w.end()?)
    }
    /// `ВозможностьЧтенияXML`: the reader stands at the start of an element whose name is a type we know.
    pub(crate) fn can_read_xml(&self, ro: &Rc<Obj>) -> Res<bool> {
        let r = reader(ro)?.borrow();
        let Node::Start { local: l, .. } = r.node() else { return Ok(false) };
        Ok(self.xml_object(l).is_some() || matches!(l.as_str(), "ObjectDeletion" | "string" | "decimal" | "int" | "integer" | "long" | "double" | "dateTime" | "date" | "boolean" | "UUID" | "Undefined" | "ValueStorage" | "base64Binary" | "Array" | "Structure" | "Map" | "TypeDescription") || crate::builtins::enum_known(&l.to_lowercase()))
    }
    /// A value from its text and `xsi:type`, as a field of type `ty` keeps it; `None` for a value on its own.
    fn value_of(&self, text: &str, attrs: &[(String, String)], ty: Option<&Ty>) -> Res<Value> {
        if attr(attrs, "nil").is_some_and(|v| v == "true" || v == "1") { return Ok(ty.map_or(Value::Undefined, |t| if t.mixed() && !t.store { Value::Undefined } else { db::default(t) })); }
        let kind = match attr(attrs, "type").map(local) {
            Some(x) => x.to_string(),
            None => match ty {
                Some(t) if t.sys.is_some() => "enum".into(), Some(t) if t.store => "ValueStorage".into(),
                Some(t) if !t.mixed() && t.num.is_some() => "decimal".into(), Some(t) if !t.mixed() && t.str.is_some() => "string".into(),
                Some(t) if !t.mixed() && t.date => "dateTime".into(), Some(t) if !t.mixed() && t.boolean => "boolean".into(),
                Some(t) if !t.mixed() && t.refs.len() == 1 => self.xml_type(t.refs[0], "Ref"),
                _ => if text.is_empty() { return Ok(Value::Undefined) } else { "string".into() },
            },
        };
        let v = match kind.as_str() {
            "string" | "normalizedString" | "token" => Value::str(text),
            "decimal" | "int" | "integer" | "long" | "short" | "double" | "float" | "nonNegativeInteger" | "positiveInteger" | "unsignedInt" | "unsignedLong" => num(text)?,
            "dateTime" | "date" => Value::Date(parse_date(text).ok_or_else(|| format!("Не дата: «{text}»"))?),
            "boolean" => Value::Bool(matches!(text.trim(), "true" | "1")),
            "UUID" => value::uuid(&id_of(text)?),
            "ValueStorage" => Value::obj(Obj::Store(Rc::new(crate::picture::unbase64(text)?))), "base64Binary" => Value::obj(Obj::Bytes(Rc::new(crate::picture::unbase64(text)?))),
            "Undefined" => Value::Undefined, "Null" => Value::Null,
            "Type" => Value::Type(crate::metadata::type_name(text).into()),
            "enum" => { let t = ty.and_then(|t| t.sys).unwrap_or(""); Value::Sys(t.into(), crate::builtins::enum_value(t, &text.trim().to_lowercase()).ok_or_else(|| format!("Нет значения «{text}» в перечислении «{t}»"))?.into()) }
            x => match self.xml_object(x) {
                Some((m, "Ref")) => Value::Ref(m, id_of(text)?),
                _ => match crate::builtins::enum_en(x, &text.trim().to_lowercase()) { Some((t, v)) => Value::Sys(t.into(), v.into()), None => return Err(format!("Тип «{x}» в XML не поддерживается").into()) },
            },
        };
        Ok(match ty { Some(t) => db::fit(t, &v), None => v })
    }
    /// The fields of a record or an object from the children of the current element, whose end is taken.
    fn read_fields(&self, r: &mut Reader, f: &[crate::meta::Field], out: &mut [Value], mut other: impl FnMut(&Self, &mut Reader, &str) -> Res<bool>) -> Res<()> {
        while r.more()? {
            let (name, attrs) = r.enter()?;
            match crate::meta::place(f, &name.to_lowercase()) {
                Some(i) => { let t = r.text()?; out[i] = self.value_of(&t, &attrs, Some(&f[i].ty))?; }
                None => if !other(self, r, &name)? { return Err(format!("Поле «{name}» не найдено").into()) },
            }
        }
        Ok(())
    }
    fn read_typed(&self, r: &mut Reader, attrs: &[(String, String)], kind: &str) -> Res<Value> {
        Ok(match kind {
            "Array" => { let a = RefCell::new(vec![]); while r.more()? { let (_, at) = r.enter()?; a.borrow_mut().push(self.read_inner(r, &at)?); } Value::obj(Obj::Array(a)) }
            "Structure" => {
                let s = RefCell::new(vec![]);
                while r.more()? {
                    let (_, at) = r.enter()?;
                    let name = attr(&at, "name").unwrap_or("").to_string();
                    let mut v = Value::Undefined;
                    while r.more()? { let (_, at) = r.enter()?; v = self.read_inner(r, &at)?; }
                    crate::interp::struct_put(&s, &name, v)?;
                }
                Value::obj(Obj::Struct(s))
            }
            "Map" => {
                let m = Value::obj(Obj::Map(Default::default()));
                while r.more()? {
                    r.enter()?;
                    let (mut k, mut v) = (Value::Undefined, Value::Undefined);
                    while r.more()? { let (n, at) = r.enter()?; let x = self.read_inner(r, &at)?; if n == "Key" { k = x } else { v = x } }
                    self.call_method(&m, "Вставить", vec![k, v])?;
                }
                m
            }
            "TypeDescription" => {
                let mut t = Ty::default();
                while r.more()? {
                    let (n, _) = r.enter()?;
                    match n.as_str() {
                        "Type" => match local(&r.text()?) { "decimal" => t.num = Some(0), "string" => t.str = Some(0), "dateTime" => t.date = true, "boolean" => t.boolean = true, x => if let Some((m, "Ref")) = self.xml_object(x) { t.refs.push(m) } else { t.any = true } },
                        "NumberQualifiers" => while r.more()? { let (n, _) = r.enter()?; let v = r.text()?; if n == "FractionDigits" { t.num = v.trim().parse().ok() } },
                        "StringQualifiers" => while r.more()? { let (n, _) = r.enter()?; let v = r.text()?; if n == "Length" { t.str = v.trim().parse().ok() } },
                        _ => r.skip()?,
                    }
                }
                Value::obj(Obj::Types(t))
            }
            _ => { let t = r.text()?; self.value_of(&t, attrs, None)? }
        })
    }
    /// A value inside a collection: by `xsi:type`.
    fn read_inner(&self, r: &mut Reader, attrs: &[(String, String)]) -> Res<Value> {
        let kind = attr(attrs, "type").map(local).unwrap_or("string").to_string();
        self.read_typed(r, attrs, &kind)
    }
    /// `ПрочитатьXML(ЧтениеXML)`: the element the reader stands at; afterwards it stands at the next one.
    pub(crate) fn read_xml(&self, ro: &Rc<Obj>) -> Res<Value> {
        let r = &mut *reader(ro)?.borrow_mut();
        let (name, attrs) = r.enter()?;
        let v = match self.xml_object(&name) {
            Some((m, "Ref")) => { let t = r.text()?; Value::Ref(m, id_of(&t)?) }
            Some((m, "Object")) if self.meta(m).kind.stored() => {
                let d = self.new_data(m, None)?;
                let Obj::Data(x) = &*d else { return Err("Объект".into()) };
                let meta = self.meta(m);
                let mut f = x.fields.borrow().clone();
                self.read_fields(r, &meta.fields, &mut f, |s, r, n| {
                    let Some(t) = meta.tabs.iter().position(|t| t.low == n.to_lowercase()) else { return Ok(false) };
                    let Obj::RecordSet(set) = &*x.tabs[t] else { return Ok(false) };
                    while r.more()? {
                        r.enter()?;
                        let rec = s.new_record(m, Some(t));
                        let mut v = rec.fields.borrow().clone();
                        s.read_fields(r, &meta.tabs[t].fields, &mut v, |_, _, _| Ok(false))?;
                        *rec.fields.borrow_mut() = v;
                        set.rows.borrow_mut().push(Rc::new(Obj::Record(rec)));
                    }
                    Ok(true)
                })?;
                // the reference says whether it is a new one here
                if let Value::Ref(_, id) = f[0] { if id != [0; 16] { x.id.set(id); x.is_new.set(self.read(m, &id)?.is_none()); } }
                *x.fields.borrow_mut() = f;
                Value::Obj(d)
            }
            Some((m, "ValueManager")) => { let d = self.new_data(m, None)?; if let Obj::Data(x) = &*d { let mut f = x.fields.borrow().clone(); self.read_fields(r, &self.meta(m).fields, &mut f, |_, _, _| Ok(false))?; *x.fields.borrow_mut() = f; } Value::Obj(d) }
            Some((m, "RecordSet")) if self.meta(m).kind.register() => {
                let set = self.new_set(m, None);
                let Obj::RecordSet(s) = &*set else { return Err("Набор".into()) };
                let meta = self.meta(m);
                while r.more()? {
                    let (n, _) = r.enter()?;
                    match n.as_str() {
                        "Filter" => while r.more()? {
                            let (n, at) = r.enter()?;
                            let i = meta.field(&n.to_lowercase()).ok_or_else(|| format!("Поле отбора «{n}» не найдено"))?;
                            let t = r.text()?;
                            let v = self.value_of(&t, &at, Some(&meta.fields[i].ty))?;
                            self.filter(&set, i, Some(v))?;
                        },
                        "Record" => { let rec = self.new_record(m, None); let mut v = rec.fields.borrow().clone(); self.read_fields(r, &meta.fields, &mut v, |_, _, _| Ok(false))?; *rec.fields.borrow_mut() = v; s.rows.borrow_mut().push(Rc::new(Obj::Record(rec))); }
                        n => return Err(format!("В наборе записей не ожидается «{n}»").into()),
                    }
                }
                Value::Obj(set)
            }
            Some(_) => return Err(format!("Тип «{name}» в XML не поддерживается").into()),
            None => match name.as_str() {
                "ObjectDeletion" => { let mut v = Value::Undefined; while r.more()? { let (_, at) = r.enter()?; let t = r.text()?; v = self.value_of(&t, &at, None)?; } Value::obj(Obj::Deletion(v)) }
                "Array" | "Structure" | "Map" | "TypeDescription" => self.read_typed(r, &attrs, &name)?,
                "string" | "decimal" | "int" | "integer" | "long" | "double" | "dateTime" | "date" | "boolean" | "UUID" | "Undefined" | "Null" | "ValueStorage" | "base64Binary" => { let mut at = attrs.clone(); at.push(("xsi:type".into(), name.clone())); let t = r.text()?; self.value_of(&t, &at, None)? }
                n if crate::builtins::enum_known(&n.to_lowercase()) => { let t = r.text()?; let (e, v) = crate::builtins::enum_en(n, &t.trim().to_lowercase()).ok_or_else(|| format!("Нет значения «{t}» в перечислении «{n}»"))?; Value::Sys(e.into(), v.into()) }
                _ => return Err(format!("Тип «{name}» в XML не поддерживается").into()),
            },
        };
        r.skip_space();
        Ok(v)
    }
    /// Methods of `ЗаписьXML` and `ЧтениеXML`.
    pub(crate) fn xml_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let s = |i: usize| -> Res<String> { arg(i).map_or(Err(Exc::from("Недостаточно фактических параметров")), |v| self.text(v)) };
        Ok(Some(match &**o {
            Obj::XmlWriter(w) => {
                let mut w = w.borrow_mut();
                match low {
                    "установитьстроку" | "setstring" => { *w = Writer { ready: true, ..Default::default() }; Value::Undefined }
                    "открытьфайл" | "openfile" => { *w = Writer { ready: true, file: Some(s(0)?), ..Default::default() }; Value::Undefined }
                    "записатьобъявлениеxml" | "writexmldeclaration" => { w.declaration(); Value::Undefined }
                    "записатьначалоэлемента" | "writestartelement" => { let ns = arg(1).map(|v| self.text(v)).transpose()?; w.start(&s(0)?, ns.as_deref()); Value::Undefined }
                    "записатьконецэлемента" | "writeendelement" => { w.end()?; Value::Undefined }
                    "записатьатрибут" | "writeattribute" => { if a.len() >= 3 { let n = s(0)?; let ns = s(1)?; let name = if n.contains(':') || ns.is_empty() { n } else { format!("{}:{n}", if ns == XSI { "xsi" } else if ns == XS { "xs" } else { "p" }) }; w.attr(&name, &s(2)?)? } else { w.attr(&s(0)?, &s(1)?)? } Value::Undefined }
                    "записатьтекст" | "writetext" => { w.text(&s(0)?); Value::Undefined }
                    "записатьбезобработки" | "writeraw" => { w.raw(&s(0)?); Value::Undefined }
                    "записатьсоответствиепространстваимен" | "writenamespacemapping" => { let p = s(0)?; let name = if p.is_empty() { "xmlns".to_string() } else { format!("xmlns:{p}") }; w.attr(&name, &s(1)?)?; Value::Undefined }
                    "записатькомментарий" | "writecomment" => { let t = s(0)?; w.raw(&format!("<!--{t}-->")); Value::Undefined }
                    "закрыть" | "close" => w.close()?,
                    _ => return Ok(None),
                }
            }
            Obj::XmlReader(r) => {
                let mut r = r.borrow_mut();
                match low {
                    "установитьстроку" | "setstring" => { *r = Reader::open(&s(0)?)?; Value::Undefined }
                    "открытьфайл" | "openfile" => { let p = s(0)?; let t = std::fs::read_to_string(&p).map_err(|e| format!("Не удалось прочитать файл «{p}»: {e}"))?; *r = Reader::open(&t)?; Value::Undefined }
                    "прочитать" | "read" => Value::Bool(r.read()),
                    "закрыть" | "close" => { *r = Reader::default(); Value::Undefined }
                    "перейтиксодержимому" | "movetocontent" => { r.skip_space(); Value::Sys("ТипУзлаXML".into(), r.node().kind().into()) }
                    "пропустить" | "skip" => { r.skip()?; Value::Undefined }
                    "количествоатрибутов" | "attributecount" => Value::int(if let Node::Start { attrs, .. } = r.node() { attrs.len() as i64 } else { 0 }),
                    "получитьатрибут" | "getattribute" => {
                        let Node::Start { attrs, .. } = r.node() else { return Ok(Some(Value::Undefined)) };
                        match arg(0) { Some(Value::Num(n)) => attrs.get(crate::interp::idx(&Value::Num(*n))?).map_or(Value::Undefined, |a| Value::str(&a.1)), Some(v) => { let n = self.text(v)?; attrs.iter().find(|a| a.0 == n || local(&a.0) == n).map_or(Value::Undefined, |a| Value::str(&a.1)) } None => return Err("Недостаточно фактических параметров".into()) }
                    }
                    "имяатрибута" | "attributename" => { let i = crate::interp::idx(arg(0).ok_or("Недостаточно фактических параметров")?)?; if let Node::Start { attrs, .. } = r.node() { attrs.get(i).map_or(Value::Undefined, |a| Value::str(&a.0)) } else { Value::Undefined } }
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }
    /// Properties of `ЧтениеXML`.
    pub(crate) fn xml_get(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let Obj::XmlReader(r) = &**o else { return Ok(None) };
        let r = r.borrow();
        let n = r.node();
        Ok(Some(match low {
            "типузла" | "nodetype" => Value::Sys("ТипУзлаXML".into(), n.kind().into()),
            "имя" | "name" => Value::str(match n { Node::Start { name, .. } | Node::End { name, .. } => name, _ => "" }),
            "локальноеимя" | "localname" => Value::str(match n { Node::Start { local, .. } | Node::End { local, .. } => local, _ => "" }),
            "uriпространстваимен" | "namespaceuri" => Value::str(match n { Node::Start { ns, .. } => ns, _ => "" }),
            "значение" | "value" => Value::str(match n { Node::Text(t) | Node::Space(t) | Node::Comment(t) => t, _ => "" }),
            "пустойэлемент" | "isemptyelement" | "этопустойэлемент" => Value::Bool(matches!(n, Node::Start { empty: true, .. })),
            _ => return Ok(None),
        }))
    }
}
