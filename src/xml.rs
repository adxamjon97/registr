//! `ЗаписьXML` and `ЧтениеXML`, and the XML form of values and objects: `ЗаписатьXML`, `ПрочитатьXML`, `ВозможностьЧтенияXML`.
//! The form of an object follows the public one of the platform as remembered: `<CatalogObject.Товары xmlns="…/current-config">` with
//! standard fields in English (`Ref`, `Code`, `Description`), tabular sections as `<Row>`, record sets with `<Filter>` and `<Record>`,
//! `xsi:type` on a value of a field of several types, `xsi:nil` for Неопределено. It was not compared with a real dump.
use crate::db;
use crate::interp::{Exc, Interp, Res};
use crate::meta::{Kind, Ty};
use crate::files::Code;
use crate::jobs::given;
use crate::objects::*;
use crate::stream::{Out, Src};
use crate::value::{self, Value};
use std::cell::RefCell;
use std::rc::Rc;

pub const CFG: &str = "http://v8.1c.ru/8.1/data/enterprise/current-config";
pub const XS: &str = "http://www.w3.org/2001/XMLSchema";
pub const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
pub const CORE: &str = "http://v8.1c.ru/8.1/data/core";
/// Values only Registr reads.
pub(crate) const KEPT: &str = "urn:registr:value";
pub const ENTERPRISE: &str = "http://v8.1c.ru/8.1/data/enterprise";
/// Values inside of values: no more than the stack holds.
const DEEP: usize = 100;
/// Standard fields as XML names them (`meta::STANDARD` has them in lower case).
const TAGS: &[(&str, &str)] = &[
    ("ссылка", "Ref"), ("код", "Code"), ("наименование", "Description"), ("номер", "Number"), ("дата", "Date"), ("проведен", "Posted"), ("пометкаудаления", "DeletionMark"), ("родитель", "Parent"), ("владелец", "Owner"),
    ("этогруппа", "IsFolder"), ("номерстроки", "LineNumber"), ("период", "Period"), ("регистратор", "Recorder"), ("активность", "Active"), ("виддвижения", "RecordType"), ("имяпредопределенныхданных", "PredefinedDataName"),
    ("типзначения", "ValueType"), ("порядок", "Order"), ("вид", "Type"), ("забалансовый", "OffBalance"), ("счет", "Account"), ("счетдт", "AccountDr"), ("счеткт", "AccountCr"), ("видрасчета", "CalculationType"), ("периодрегистрации", "RegistrationPeriod"),
    ("периоддействия", "ActionPeriod"), ("периоддействияначало", "BegOfActionPeriod"), ("периоддействияконец", "EndOfActionPeriod"), ("базовыйпериодначало", "BegOfBasePeriod"), ("базовыйпериодконец", "EndOfBasePeriod"), ("сторно", "ReversingEntry"), ("объектперерасчета", "RecalculationObject"),
    ("бизнеспроцесс", "BusinessProcess"), ("выполнена", "Executed"), ("точкамаршрута", "RoutePoint"), ("стартован", "Started"), ("завершен", "Completed"), ("ведущаязадача", "HeadTask"),
    ("этотузел", "ThisNode"), ("номеротправленного", "SentNo"), ("номерпринятого", "ReceivedNo"), ("значение", "Value"),
];

pub(crate) fn esc(s: &str, attr: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c { '<' => o += "&lt;", '>' => o += "&gt;", '&' => o += "&amp;", '"' if attr => o += "&quot;", '\r' if attr => o += "&#13;", '\n' if attr => o += "&#10;", '\t' if attr => o += "&#9;", c => o.push(c) }
    }
    o
}
/// `ЗаписьXML`: writes into a string or a file; with `pretty` each element stands on a line of its own.
#[derive(Default)]
pub struct Writer {
    out: Out, pub ready: bool, pub pretty: bool, version: String, encoding: String,
    /// Open elements: the name, the default namespace inside it, whether it has a text and whether it has elements.
    open: Vec<(String, String, bool, bool)>,
    /// The start tag is not finished yet; an attribute is written in parts.
    tag: bool, part: bool,
    begun: bool,
    /// `ЗаписьHTML`: elements that hold nothing are not closed, others always are.
    pub html: bool,
    /// `ЗаписьFastInfoset`: the text becomes bytes at the end.
    pub dense: Option<Dense>,
}
/// Where the bytes of `ЗаписьFastInfoset` go.
#[derive(Clone, Default)]
pub enum Dense { #[default] Bytes, File(String), Stream(Rc<crate::raw::Stream>) }
impl Writer {
    pub fn of_text() -> Writer { Writer { ready: true, ..Default::default() } }
    pub fn of_html() -> Writer { Writer { html: true, ..Default::default() } }
    pub fn of_dense() -> Writer { Writer { dense: Some(Dense::Bytes), ..Default::default() } }
    pub fn begun(&self) -> bool { self.begun }
    pub fn set_head(&mut self, version: &str) { if self.version.is_empty() { self.version = version.into() } }
    /// A comment or an instruction as it is written.
    pub fn aside(&mut self, t: &str) { self.place(); self.put(t) }
    pub fn default_ns(&self) -> &str { self.open.last().map_or("", |o| o.1.as_str()) }
    fn finish_tag(&mut self) { if self.tag { self.out.text.push('>'); self.tag = false; } }
    fn put(&mut self, s: &str) { self.out.text += s; self.begun = true }
    fn line(&mut self, deep: usize) { if self.pretty && self.begun { self.out.text.push('\n'); for _ in 0..deep { self.out.text.push('\t') } } }
    /// Before an element, a comment or an instruction.
    fn place(&mut self) {
        self.finish_tag();
        let deep = self.open.len();
        if self.open.last_mut().is_none_or(|o| { o.3 = true; !o.2 }) { self.line(deep) }
        // a file that cannot be written says it at the end
        if deep > 0 { let _ = self.out.flush(false); }
    }
    pub fn declaration(&mut self) { let or = |s: &str, d: &str| if s.is_empty() { d.to_string() } else { s.to_string() }; let t = format!("<?xml version=\"{}\" encoding=\"{}\"?>", or(&self.version, "1.0"), or(&self.encoding, "UTF-8")); self.put(&t) }
    pub fn start(&mut self, name: &str, ns: Option<&str>) {
        self.place();
        self.put("<");
        self.out.text += name;
        let mut inside = self.default_ns().to_string();
        if let Some(u) = ns {
            match name.split_once(':') {
                Some((p, _)) => self.out.text += &format!(" xmlns:{p}=\"{}\"", esc(u, true)),
                None if u != inside => { self.out.text += &format!(" xmlns=\"{}\"", esc(u, true)); inside = u.to_string(); }
                None => {}
            }
        }
        self.open.push((name.to_string(), inside, false, false));
        self.tag = true;
    }
    pub fn attr(&mut self, name: &str, value: &str) -> Result<(), String> {
        if !self.tag || self.part { return Err("Атрибут можно записать только сразу после начала элемента".into()); }
        self.out.text += &format!(" {name}=\"{}\"", esc(value, true));
        Ok(())
    }
    pub fn text(&mut self, s: &str) { if self.part { self.out.text += &esc(s, true); return } self.finish_tag(); if let Some(o) = self.open.last_mut() { o.2 |= !s.is_empty() } self.out.text += &esc(s, false); }
    pub fn raw(&mut self, s: &str) { self.finish_tag(); if let Some(o) = self.open.last_mut() { o.2 = true } self.put(s); }
    pub fn end(&mut self) -> Result<(), String> {
        let (name, _, text, kids) = self.open.pop().ok_or("Нет открытого элемента")?;
        if self.tag { self.out.text += &if !self.html { "/>".to_string() } else if crate::html::void(&name) { ">".into() } else { format!("></{name}>") }; self.tag = false; } else { if kids && !text { self.line(self.open.len()) } self.out.text += &format!("</{name}>"); }
        Ok(())
    }
    /// A text element in one go.
    pub fn simple(&mut self, name: &str, text: &str) { self.start(name, None); self.text(text); let _ = self.end(); }
    pub fn close(&mut self) -> Result<Value, String> {
        self.finish_tag();
        if !self.ready { return Err("Запись XML не открыта".into()); }
        if let Some(to) = self.dense.take() {
            let b = crate::fast_infoset::encode(&std::mem::replace(self, Writer::of_dense()).out.text)?;
            return Ok(match to { Dense::Bytes => Value::obj(Obj::Bytes(Rc::new(b))), Dense::File(f) => { std::fs::write(&f, b).map_err(|e| format!("Не удалось записать файл «{f}»: {}", crate::files::why(std::path::Path::new(&f), e)))?; Value::Undefined } Dense::Stream(s) => { s.write(&b)?; Value::Undefined } })
        }
        Ok(std::mem::take(self).out.close()?.map_or(Value::Undefined, |t| Value::str(&t)))
    }
}

/// A node of a document as `ЧтениеXML` shows it.
pub enum Node { Nothing, Declaration, Start { name: String, local: String, ns: String, attrs: Vec<(String, String)>, empty: bool }, End { name: String, local: String }, Text(String), Space(String), Data(String), Comment(String), Order(String, String) }
impl Node {
    fn kind(&self) -> &'static str {
        match self { Node::Nothing => "Ничего", Node::Declaration => "ОбъявлениеXML", Node::Start { .. } => "НачалоЭлемента", Node::End { .. } => "КонецЭлемента", Node::Text(_) => "Текст", Node::Space(_) => "ПробельныеСимволы", Node::Data(_) => "СекцияCDATA", Node::Comment(_) => "Комментарий", Node::Order(..) => "ИнструкцияОбработки" }
    }
}
/// `ЧтениеXML`: node by node, only the open elements are kept. References to entities other than the five of XML are errors, external ones are never opened.
pub struct Reader {
    src: Src, ready: bool, node: Node,
    /// Open elements: the name and how many namespaces were known outside.
    open: Vec<(String, usize)>,
    /// Prefixes and their namespaces, the nearest last.
    spaces: Vec<(String, String)>,
    /// The end of an empty element comes next. The root is over.
    empty: bool, over: bool, any: bool,
    /// `ПрочитатьАтрибут` stands at this one.
    attr: Option<usize>,
    /// `ЧтениеFastInfoset`.
    pub dense: bool,
}
impl Default for Reader { fn default() -> Reader { Reader { src: Src::default(), ready: false, node: Node::Nothing, open: vec![], spaces: vec![], empty: false, over: false, any: false, attr: None, dense: false } } }
fn letters(s: &str) -> bool { s.chars().next().is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | ':')) && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.' | '\u{b7}')) }
/// The encoding that the declaration of a document names.
fn encoding(b: &[u8]) -> Result<Code, String> {
    let head: String = b.iter().take(200).take_while(|b| **b != b'>').map(|b| *b as char).collect();
    let Some(n) = head.strip_prefix("<?xml").and_then(|h| h.split_once("encoding")).and_then(|h| h.1.trim_start_matches([' ', '=']).split(['"', '\'']).nth(1)) else { return Ok(Code::Utf8) };
    crate::files::code_named(n).ok_or_else(|| format!("Кодировка «{n}» документа XML не поддерживается"))
}
impl Reader {
    pub fn of_dense() -> Reader { Reader { dense: true, ..Default::default() } }
    pub fn open(text: &str) -> Reader { Reader { src: Src::text(text), ready: true, ..Default::default() } }
    pub fn file(path: &str) -> Result<Reader, String> { Ok(Reader { src: Src::file(path, encoding)?, ready: true, ..Default::default() }) }
    /// Prefixes the current element declares.
    pub fn declared(&self) -> &[(String, String)] { self.open.last().map_or(&[], |o| &self.spaces[o.1.min(self.spaces.len())..]) }
    /// Inside an element.
    pub fn depth(&self) -> usize { self.open.len() }
    pub fn nested(&self) -> bool { !self.open.is_empty() }
    pub fn node(&self) -> &Node { &self.node }
    fn bad(&self, what: &str) -> String { format!("Ошибка разбора XML, строка {}: {what}", self.src.line()) }
    /// `Прочитать`: to the next node.
    pub fn read(&mut self) -> Result<bool, String> {
        if !self.ready { return Err("Чтение XML не открыто: сначала УстановитьСтроку или ОткрытьФайл".into()) }
        self.attr = None;
        let was = std::mem::replace(&mut self.node, Node::Nothing);
        if std::mem::take(&mut self.empty) { if let Node::Start { name, local, .. } = was { self.leave(); self.node = Node::End { name, local }; return Ok(true) } }
        self.node = self.next()?;
        Ok(!matches!(self.node, Node::Nothing))
    }
    fn leave(&mut self) { if let Some((_, n)) = self.open.pop() { self.spaces.truncate(n) } self.over = self.open.is_empty(); }
    fn next(&mut self) -> Result<Node, String> {
        loop {
            if self.src.peek()?.is_none() {
                if let Some(o) = self.open.last() { return Err(self.bad(&format!("не закрыт элемент «{}»", o.0))) }
                if !self.over { return Err(self.bad("нет корневого элемента")) }
                return Ok(Node::Nothing);
            }
            if self.src.peek()? != Some(b'<') {
                let (n, _) = self.src.until(|b| b == b'<')?;
                let t = &self.src.rest()[..n];
                let blank = t.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'));
                if self.open.is_empty() { if blank { self.src.skip(n); continue } return Err(self.bad("текст вне корневого элемента")) }
                let t = plain(t, false).map_err(|x| self.bad(&x))?;
                self.src.skip(n);
                return Ok(if blank { Node::Space(t) } else { Node::Text(t) });
            }
            if self.src.starts("<!--")? { let t = self.upto("-->", "комментарий")?; return Ok(Node::Comment(t[4..].to_string())) }
            if self.src.starts("<![CDATA[")? { if self.open.is_empty() { return Err(self.bad("текст вне корневого элемента")) } let t = self.upto("]]>", "CDATA")?; return Ok(Node::Data(t[9..].replace("\r\n", "\n"))) }
            if self.src.starts("<?")? {
                let first = !std::mem::replace(&mut self.any, true);
                let t = self.upto("?>", "инструкция")?;
                let (n, v) = t[2..].split_once([' ', '\t', '\r', '\n']).unwrap_or((&t[2..], ""));
                if n == "xml" { if first { return Ok(Node::Declaration) } return Err(self.bad("объявление XML должно стоять в самом начале")) }
                return Ok(Node::Order(n.into(), v.trim().into()));
            }
            self.any = true;
            if self.src.starts("<!DOCTYPE")? {
                // to its end over what is in square brackets
                let (n, _) = self.src.until(|b| matches!(b, b'[' | b'>'))?;
                self.src.skip(n);
                if self.src.peek()? == Some(b'[') { self.upto("]", "DOCTYPE")?; }
                self.upto(">", "DOCTYPE")?;
                continue;
            }
            return if self.src.starts("</")? { self.end() } else { self.start() };
        }
    }
    /// What goes before a mark; the mark is taken, too.
    fn upto(&mut self, mark: &str, what: &str) -> Result<String, String> {
        let n = self.src.find(mark)?.ok_or_else(|| self.bad(&format!("не закончено: {what}")))?;
        let t = self.src.take(n).to_string();
        self.src.skip(mark.len());
        Ok(t)
    }
    fn end(&mut self) -> Result<Node, String> {
        let t = self.upto(">", "конец элемента")?;
        let name = t[2..].trim_end().to_string();
        match self.open.last() { Some(o) if o.0 == name => {} Some(o) => return Err(self.bad(&format!("закрыт «{name}», а открыт «{}»", o.0))), None => return Err(self.bad(&format!("закрыт «{name}», который не открывали"))) }
        self.leave();
        Ok(Node::End { local: local(&name).to_string(), name })
    }
    fn start(&mut self) -> Result<Node, String> {
        if self.over { return Err(self.bad("второй корневой элемент")) }
        self.src.skip(1);
        let (n, _) = self.src.until(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>'))?;
        let name = self.src.take(n).to_string();
        if !letters(&name) { return Err(self.bad(&format!("неверное имя элемента «{name}»"))) }
        let known = self.spaces.len();
        let mut attrs: Vec<(String, String)> = vec![];
        let empty = loop {
            self.src.space()?;
            match self.src.peek()? {
                None => return Err(self.bad(&format!("не закончен элемент «{name}»"))),
                Some(b'>') => { self.src.skip(1); break false }
                Some(b'/') if self.src.starts("/>")? => { self.src.skip(2); break true }
                _ => {}
            }
            let (n, _) = self.src.until(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'=' | b'>' | b'/' | b'<'))?;
            let a = self.src.take(n).to_string();
            if !letters(&a) { return Err(self.bad(&format!("неверное имя атрибута «{a}» в элементе «{name}»"))) }
            self.src.space()?;
            if self.src.peek()? != Some(b'=') { return Err(self.bad(&format!("у атрибута «{a}» нет значения"))) }
            self.src.skip(1);
            self.src.space()?;
            let Some(q @ (b'"' | b'\'')) = self.src.peek()? else { return Err(self.bad(&format!("значение атрибута «{a}» должно быть в кавычках"))) };
            self.src.skip(1);
            let (n, found) = self.src.until(|b| b == q || b == b'<')?;
            if !found || self.src.rest().as_bytes()[n] != q { return Err(self.bad(&format!("не закрыто значение атрибута «{a}»"))) }
            let v = plain(self.src.take(n), true).map_err(|x| self.bad(&x))?;
            self.src.skip(1);
            if attrs.iter().any(|x| x.0 == a) { return Err(self.bad(&format!("атрибут «{a}» повторяется"))) }
            if a == "xmlns" { self.spaces.push((String::new(), v)) } else if let Some(p) = a.strip_prefix("xmlns:") { self.spaces.push((p.into(), v)) } else { attrs.push((a, v)) }
        };
        let ns = match name.split_once(':') { None => self.space("").unwrap_or("").to_string(), Some((p, _)) => self.space(p).ok_or_else(|| self.bad(&format!("неизвестный префикс «{p}» элемента «{name}»")))?.to_string() };
        if let Some(p) = attrs.iter().filter_map(|a| a.0.split_once(':')).map(|a| a.0).find(|p| self.space(p).is_none()) { return Err(self.bad(&format!("неизвестный префикс «{p}» атрибута"))) }
        self.open.push((name.clone(), known));
        self.empty = empty;
        Ok(Node::Start { local: local(&name).to_string(), name, ns, attrs, empty })
    }
    /// Prefixes known here with their namespaces, each once.
    pub fn known(&self) -> Vec<(String, String)> { let mut v: Vec<(String, String)> = vec![]; for s in self.spaces.iter().rev() { if !v.iter().any(|x| x.0 == s.0) { v.push(s.clone()) } } v.reverse(); v }
    /// The namespace of a prefix.
    pub fn space(&self, prefix: &str) -> Option<&str> { if prefix == "xml" { return Some("http://www.w3.org/XML/1998/namespace") } self.spaces.iter().rev().find(|s| s.0 == prefix).map(|s| s.1.as_str()) }
    /// Over whitespace, comments and the declaration, to a node that matters; the first node when nothing is read yet.
    pub fn skip_space(&mut self) -> Result<(), String> {
        if !self.ready { return Err("Чтение XML не открыто: сначала УстановитьСтроку или ОткрытьФайл".into()) }
        if matches!(self.node, Node::Nothing) && !self.over { self.read()?; }
        while matches!(self.node(), Node::Space(_) | Node::Comment(_) | Node::Declaration | Node::Order(..)) { if !self.read()? { break } }
        Ok(())
    }
    fn first(&self) -> Result<(String, Vec<(String, String)>), String> {
        match self.node() { Node::Start { local, attrs, .. } => Ok((local.clone(), attrs.clone())), n => Err(format!("Ожидается начало элемента, а не {}", n.kind())) }
    }
    /// Takes the start of an element: its local name and attributes; the reader stands on the first node inside.
    pub fn enter(&mut self) -> Result<(String, Vec<(String, String)>), String> { self.skip_space()?; let r = self.first()?; self.read()?; Ok(r) }
    /// Inside an element: `true` at the start of the next child, `false` when its end is taken.
    pub fn more(&mut self) -> Result<bool, String> {
        self.skip_space()?;
        match self.node() { Node::Start { .. } => Ok(true), Node::End { .. } => { self.read()?; Ok(false) } n => Err(format!("Ожидается элемент или его конец, а не {}", n.kind())) }
    }
    /// The text up to the end of the element, which is taken.
    pub fn text(&mut self) -> Result<String, String> {
        let mut t = String::new();
        loop {
            match self.node() { Node::Text(s) | Node::Space(s) | Node::Data(s) => t += s, Node::Comment(_) | Node::Order(..) => {} Node::End { .. } => { self.read()?; return Ok(t) } n => return Err(format!("Внутри значения не ожидается {}", n.kind())) }
            if !self.read()? { return Err("Неожиданный конец XML".into()); }
        }
    }
    /// The current element with all that is inside; the reader stands after its end.
    pub fn skip(&mut self) -> Result<(), String> {
        self.skip_space()?;
        if !matches!(self.node(), Node::Start { .. }) { self.read()?; return Ok(()); }
        // an empty element has its end node, too
        let mut depth = 0;
        loop {
            match self.node() { Node::Start { .. } => depth += 1, Node::End { .. } => depth -= 1, _ => {} }
            let more = self.read()?;
            if depth == 0 { return Ok(()); }
            if !more { return Err("Неожиданный конец XML".into()); }
        }
    }
    fn attrs(&self) -> &[(String, String)] { if let Node::Start { attrs, .. } = &self.node { attrs } else { &[] } }
}
/// A text without references: `&amp;`, `&#10;`; ends of lines are one sign.
fn plain(t: &str, attr: bool) -> Result<String, String> {
    let mut o = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find(|c| matches!(c, '&' | '\r') || attr && matches!(c, '\n' | '\t')) {
        o.push_str(&rest[..i]);
        let b = rest.as_bytes()[i];
        rest = &rest[i + 1..];
        match b {
            b'\r' => { rest = rest.strip_prefix('\n').unwrap_or(rest); o.push(if attr { ' ' } else { '\n' }) }
            b'\n' | b'\t' => o.push(' '),
            _ => {
                let (n, r) = rest.split_once(';').ok_or("знак «&» пишут как «&amp;»")?;
                o.push(match n {
                    "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'',
                    n => n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(str::parse)).and_then(Result::ok).and_then(char::from_u32).ok_or_else(|| format!("неизвестная ссылка «&{};»", n.chars().take(30).collect::<String>()))?,
                });
                rest = r;
            }
        }
    }
    o.push_str(rest);
    Ok(o)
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
pub(crate) fn reader(o: &Rc<Obj>) -> Res<&RefCell<Reader>> { if let Obj::XmlReader(r) = &**o { Ok(r) } else { Err("Нужно ЧтениеXML".into()) } }
pub(crate) fn writer(o: &Rc<Obj>) -> Res<&RefCell<Writer>> { if let Obj::XmlWriter(w) = &**o { Ok(w) } else { Err("Нужна ЗаписьXML".into()) } }

pub(crate) fn field_tag(f: &crate::meta::Field) -> String { if f.role != crate::meta::Role::Std { return f.name.clone() } TAGS.iter().find(|t| t.0 == f.low).map_or_else(|| f.name.clone(), |t| t.1.to_string()) }
impl Interp {
    /// The text of a reference: a value of an enumeration goes by its name.
    fn ref_text(&self, m: usize, id: &[u8; 16]) -> String { let o = self.meta(m); if !o.kind.listed() { return uuid_text(id) } if *id == [0; 16] { return String::new() } o.values.iter().find(|v| v.2 == *id).map_or_else(|| uuid_text(id), |v| v.0.clone()) }
    fn ref_of(&self, m: usize, t: &str) -> Result<Value, String> { let (o, t) = (self.meta(m), t.trim()); if o.kind.listed() { if t.is_empty() { return Ok(Value::Ref(m, [0; 16])) } if let Some(v) = o.values.iter().find(|v| v.0 == t) { return Ok(Value::Ref(m, v.2)) } if crate::meta::uuid(t).is_none() { return Err(format!("Нет значения «{t}» в перечислении «{}»", o.name)) } } Ok(Value::Ref(m, id_of(t)?)) }
    /// `CatalogRef.Товары`: the type of a reference in XML.
    pub(crate) fn xml_type(&self, m: usize, what: &str) -> String { let o = self.meta(m); format!("{}{what}.{}", o.kind.tag(), o.name) }
    /// The metadata object of `CatalogObject.Товары`, with the word after the kind.
    pub(crate) fn xml_object(&self, name: &str) -> Option<(usize, &'static str)> {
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
        if w.open.len() > DEEP { return Err("Запись XML: слишком глубокая вложенность, возможно, значение содержит само себя".into()) }
        let text = match v {
            Value::Undefined | Value::Null => { w.attr("xsi:nil", "true")?; return Ok(()) }
            Value::Bool(b) => { if typed { w.attr("xsi:type", "xs:boolean")? } if *b { "true" } else { "false" }.to_string() }
            Value::Num(n) => { if typed { w.attr("xsi:type", "xs:decimal")? } db::num_sql(*n) }
            Value::Str(s) => { if typed { w.attr("xsi:type", "xs:string")? } s.to_string() }
            Value::Date(d) => { if typed { w.attr("xsi:type", "xs:dateTime")? } date_text(*d) }
            Value::Ref(m, id) => { if typed { w.attr("xsi:type", &self.xml_type(*m, "Ref"))? } self.ref_text(*m, id) }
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
                    Obj::Fixed(x) => { if typed { w.attr("xsi:type", match &**x { Obj::Array(_) => "FixedArray", Obj::Struct(_) => "FixedStructure", _ => "FixedMap" })? } self.write_body(w, &Value::Obj(x.clone()), false)? }
                    Obj::Table(t) => {
                        if typed { w.attr("xsi:type", "ValueTable")? }
                        for c in t.cols.borrow().iter() { w.start("column", None); w.simple("Name", &c.name); w.start("ValueType", None); if !c.ty.any { self.write_types(w, &c.ty)? } w.end()?; w.simple("Title", ""); w.simple("Width", "0"); w.end()?; }
                        for x in t.indexes.borrow().iter() { w.start("index", None); for n in x.split(',') { w.simple("column", n.trim()) } w.end()?; }
                        for r in t.rows.borrow().iter() { if let Obj::Row(_, v) = &**r { w.start("row", None); for v in v.borrow().iter() { self.write_value(w, "Value", v, None)? } w.end()?; } }
                    }
                    Obj::Choice(t) => {
                        if typed { w.attr("xsi:type", "ValueListType")? }
                        w.start("valueType", None); w.end()?;
                        for r in t.rows.borrow().iter() { if let Obj::Row(_, v) = &**r { let v = v.borrow(); w.start("item", None); self.write_value(w, "value", &v[0], None)?; w.simple("presentation", &self.text(&v[1])?); w.simple("checkState", if matches!(v[2], Value::Bool(true)) { "1" } else { "0" }); w.end()?; } }
                    }
                    Obj::Map(m) => { if typed { w.attr("xsi:type", "Map")? } for (k, v) in m.borrow().items.iter().flatten() { w.start("pair", None); self.write_value(w, "Key", k, None)?; self.write_value(w, "Value", v, None)?; w.end()?; } }
                    Obj::Job(crate::jobs::Thing::Schedule(s)) => { if typed { w.attr("xmlns:ent", ENTERPRISE)?; w.attr("xsi:type", "ent:JobSchedule")? } s.borrow().to_xml(w)? }
                    _ => { let b = self.kept_text(v)?; if typed { w.attr("xsi:type", "Kept")? } w.text(&b) }
                }
                return Ok(());
            }
        };
        w.text(&text);
        Ok(())
    }
    /// A value whose XML form in 1C is another matter, such as a spreadsheet: the bytes `ХранилищеЗначения` of Registr has for it, so that it can at least be read back here.
    fn kept_text(&self, v: &Value) -> Res<String> { self.store_new(v, true).map(|b| crate::picture::base64(&b)).map_err(|x| format!("Запись XML: {}", x.text).into()) }
    fn write_types(&self, w: &mut Writer, t: &Ty) -> Res<()> {
        if let Some(n) = t.num { w.simple("Type", "xs:decimal"); w.start("NumberQualifiers", None); w.simple("FractionDigits", &n.to_string()); w.end()?; }
        if let Some(n) = t.str { w.simple("Type", "xs:string"); w.start("StringQualifiers", None); w.simple("Length", &n.to_string()); w.end()?; }
        if t.date { w.simple("Type", "xs:dateTime"); }
        if t.boolean { w.simple("Type", "xs:boolean"); }
        for r in &t.refs { w.simple("Type", &self.xml_type(*r, "Ref")); }
        Ok(())
    }
    /// A field of an object or a record: the English name of a standard one; an attribute keeps its own name.
    fn field_tag(f: &crate::meta::Field) -> String { field_tag(f) }
    fn write_fields(&self, w: &mut Writer, f: &[crate::meta::Field], v: &[Value]) -> Res<()> {
        for (f, v) in f.iter().zip(v) { self.write_value(w, &Self::field_tag(f), v, Some(&f.ty))?; }
        Ok(())
    }
    /// `ЗаписатьXML(ЗаписьXML, Значение)`
    pub(crate) fn write_xml(&self, wo: &Rc<Obj>, v: &Value) -> Res<()> { self.write_root(wo, v, None) }
    /// An element with another name says its type beside.
    fn write_xml_as(&self, wo: &Rc<Obj>, v: &Value, name: &str) -> Res<()> { self.write_root(wo, v, Some(name)) }
    fn write_root(&self, wo: &Rc<Obj>, v: &Value, own: Option<&str>) -> Res<()> {
        let w = &mut *writer(wo)?.borrow_mut();
        if !w.ready { return Err("Запись XML не открыта".into()); }
        let root = |w: &mut Writer, name: &str, ns: &str| -> Res<()> {
            // «xs:string» in the space of what is around, «string» in its own
            let xs = ns == XS && own.is_some();
            w.start(own.unwrap_or(name), if xs { None } else { Some(ns) }); w.attr("xmlns:xs", XS)?; w.attr("xmlns:xsi", XSI)?;
            if own.is_some() { w.attr("xsi:type", &if xs { format!("xs:{name}") } else { name.into() })? }
            Ok(())
        };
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
                Obj::Array(_) | Obj::Struct(_) | Obj::Map(_) | Obj::Types(_) | Obj::Fixed(_) | Obj::Table(_) | Obj::Choice(_) => { let n = match &**o { Obj::Array(_) => "Array", Obj::Struct(_) => "Structure", Obj::Map(_) => "Map", Obj::Table(_) => "ValueTable", Obj::Choice(_) => "ValueListType", Obj::Fixed(x) => match &**x { Obj::Array(_) => "FixedArray", Obj::Struct(_) => "FixedStructure", _ => "FixedMap" }, _ => "TypeDescription" }; root(w, n, CORE)?; self.write_body(w, v, false)?; }
                Obj::Job(crate::jobs::Thing::Schedule(_)) => { root(w, "JobSchedule", ENTERPRISE)?; self.write_body(w, v, false)?; }
                _ => { let b = self.kept_text(v)?; root(w, "Kept", KEPT)?; w.text(&b) }
            },
            Value::Ref(m, id) => { root(w, &self.xml_type(*m, "Ref"), CFG)?; w.text(&self.ref_text(*m, id)); }
            Value::Undefined => root(w, "Undefined", CORE)?,
            Value::Bool(b) => { root(w, "boolean", XS)?; w.text(if *b { "true" } else { "false" }); }
            Value::Num(n) => { root(w, "decimal", XS)?; w.text(&db::num_sql(*n)); }
            Value::Str(s) => { root(w, "string", XS)?; w.text(s); }
            Value::Date(d) => { root(w, "dateTime", XS)?; w.text(&date_text(*d)); }
            Value::Sys(t, x) if &**t == "УникальныйИдентификатор" => { root(w, "UUID", CORE)?; w.text(x); }
            Value::Sys(t, x) => { let (et, ev) = crate::builtins::enum_english(t, x).ok_or_else(|| format!("Значение «{t}.{x}» нельзя записать в XML"))?; root(w, et, ENTERPRISE)?; w.text(ev); }
            Value::Type(t) => { root(w, "Type", CORE)?; w.text(t); }
            v => return Err(format!("Значение «{}» нельзя записать в XML", v.text()).into()),
        }
        Ok(w.end()?)
    }
    /// `ВозможностьЧтенияXML`: the reader stands at the start of an element whose name is a type we know.
    pub(crate) fn can_read_xml(&self, ro: &Rc<Obj>) -> Res<bool> {
        let r = reader(ro)?.borrow();
        let Node::Start { local: l, .. } = r.node() else { return Ok(false) };
        Ok(self.xml_known(l))
    }
    fn xml_known(&self, l: &str) -> bool {
        self.xml_object(l).is_some() || matches!(l, "ObjectDeletion" | "JobSchedule" | "Type" | "Kept" | "string" | "decimal" | "int" | "integer" | "long" | "double" | "dateTime" | "date" | "boolean" | "UUID" | "Undefined" | "ValueStorage" | "base64Binary" | "Array" | "Structure" | "Map" | "TypeDescription" | "FixedArray" | "FixedStructure" | "FixedMap" | "ValueTable" | "ValueListType" | "Null") || crate::builtins::enum_known(&l.to_lowercase())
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
            "Kept" => self.store_value(&crate::picture::unbase64(text)?)?,
            "Undefined" => Value::Undefined, "Null" => Value::Null,
            "Type" => Value::Type(crate::metadata::type_name(text).into()),
            "enum" => { let t = ty.and_then(|t| t.sys).unwrap_or(""); Value::Sys(t.into(), crate::builtins::enum_value(t, &text.trim().to_lowercase()).ok_or_else(|| format!("Нет значения «{text}» в перечислении «{t}»"))?.into()) }
            x => match self.xml_object(x) {
                Some((m, "Ref")) => self.ref_of(m, text)?,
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
        if r.open.len() > DEEP { return Err(r.bad(&format!("вложенность больше {DEEP}")).into()) }
        Ok(match kind {
            "JobSchedule" => crate::schedule::schedule_value(crate::schedule::Schedule::from_xml(r, attrs)?),
            "FixedArray" | "FixedStructure" | "FixedMap" => match self.read_typed(r, attrs, &kind[5..])? { Value::Obj(o) => Value::obj(Obj::Fixed(o)), v => v },
            // columns with their names and types, then rows with a value for each
            "ValueTable" => {
                let t = Table::default();
                while r.more()? {
                    let (n, _) = r.enter()?;
                    if n == "column" {
                        let (mut name, mut ty) = (String::new(), Ty { any: true, ..Default::default() });
                        while r.more()? {
                            let (n, at) = r.enter()?;
                            match n.as_str() { "Name" => name = r.text()?, "ValueType" => if let Value::Obj(o) = self.read_typed(r, &at, "TypeDescription")? { if let Obj::Types(x) = &*o { if x.count() > 0 || x.any { ty = x.clone() } } }, _ => { r.text()?; } }
                        }
                        let s = crate::lexer::Sym::new(&name);
                        t.cols.borrow_mut().push(Col { name: s.name, low: s.low, ty });
                    } else if n == "row" {
                        let mut v = vec![];
                        while r.more()? {
                            let (_, at) = r.enter()?;
                            // a value that does not say its type has that of its column
                            let own = t.cols.borrow().get(v.len()).filter(|c| !c.ty.any && !c.ty.mixed()).map_or("string", |c| if c.ty.num.is_some() { "decimal" } else if c.ty.boolean { "boolean" } else if c.ty.date { "dateTime" } else { "string" });
                            v.push(if attr(&at, "type").is_some() || attr(&at, "nil").is_some() { self.read_inner(r, &at)? } else { self.read_typed(r, &at, own)? })
                        }
                        v.resize(t.cols.borrow().len(), Value::Undefined);
                        t.push(v);
                    } else if n == "index" {
                        let mut names = vec![];
                        while r.more()? { r.enter()?; names.push(r.text()?.trim().to_string()) }
                        t.indexes.borrow_mut().push(names.join(", "));
                    } else { return Err(format!("В таблице значений не ожидается «{n}»").into()) }
                }
                Value::obj(Obj::Table(t))
            }
            "ValueListType" => {
                let t = crate::form::choice_table();
                while r.more()? {
                    if !matches!(r.node(), Node::Start { local, .. } if local == "item") { r.skip()?; continue }
                    r.enter()?;
                    let mut v = vec![Value::Undefined, Value::str(""), Value::Bool(false), Value::Undefined];
                    while r.more()? {
                        let (n, at) = r.enter()?;
                        match n.as_str() { "value" => v[0] = self.read_inner(r, &at)?, "presentation" => v[1] = Value::str(&r.text()?), "checkState" => v[2] = Value::Bool(matches!(r.text()?.trim(), "1" | "true")), _ => { r.text()?; } }
                    }
                    t.push(v);
                }
                Value::obj(Obj::Choice(t))
            }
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
        self.read_open(&mut *reader(ro)?.borrow_mut())
    }
    fn read_open(&self, r: &mut Reader) -> Res<Value> {
        let (mut name, attrs) = r.enter()?;
        // an element with a name of its own says the type beside
        if let Some(t) = attr(&attrs, "type").map(local).filter(|_| !self.xml_known(&name)) { name = t.to_string() }
        let v = match self.xml_object(&name) {
            Some((m, "Ref")) => { let t = r.text()?; self.ref_of(m, &t)? }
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
                "JobSchedule" | "Array" | "Structure" | "Map" | "TypeDescription" | "FixedArray" | "FixedStructure" | "FixedMap" | "ValueTable" | "ValueListType" => self.read_typed(r, &attrs, &name)?,
                "string" | "decimal" | "int" | "integer" | "long" | "double" | "dateTime" | "date" | "boolean" | "UUID" | "Undefined" | "Null" | "ValueStorage" | "base64Binary" | "Type" | "Kept" => { let mut at = attrs.clone(); at.push(("xsi:type".into(), name.clone())); let t = r.text()?; self.value_of(&t, &at, None)? }
                n if crate::builtins::enum_known(&n.to_lowercase()) => { let t = r.text()?; let (e, v) = crate::builtins::enum_en(n, &t.trim().to_lowercase()).ok_or_else(|| format!("Нет значения «{t}» в перечислении «{n}»"))?; Value::Sys(e.into(), v.into()) }
                _ => return Err(format!("Тип «{name}» в XML не поддерживается").into()),
            },
        };
        r.skip_space()?;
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
                    "установитьдвоичныеданные" | "setbinarydata" | "открытьфайл" | "openfile" | "открытьпоток" | "openstream" if w.dense.is_some() => {
                        let to = match low {
                            "открытьфайл" | "openfile" => { let f = s(0)?; crate::allow::write(&f)?; Dense::File(f) }
                            "открытьпоток" | "openstream" => Dense::Stream(self.source(arg(0).ok_or("Недостаточно фактических параметров")?)?.0),
                            _ => Dense::Bytes,
                        };
                        *w = Writer { ready: true, dense: Some(to), ..Default::default() };
                        Value::Undefined
                    }
                    "установитьстроку" | "setstring" if w.dense.is_some() => return Ok(None),
                    "установитьстроку" | "setstring" | "открытьфайл" | "openfile" | "открытьпоток" | "openstream" => {
                        let file = if matches!(low, "открытьфайл" | "openfile") { Some(s(0)?) } else { None };
                        let stream = if matches!(low, "открытьпоток" | "openstream") { Some(self.source(arg(0).ok_or("Недостаточно фактических параметров")?)?.0) } else { None };
                        let mut n = Writer { ready: true, pretty: w.pretty, html: w.html, ..Default::default() };
                        let mut code = Code::Utf8Bare;
                        // the name of an encoding or ПараметрыЗаписиXML
                        if let Some(v) = arg((file.is_some() || stream.is_some()) as usize).filter(|v| !matches!(v, Value::Undefined)) {
                            let c = if matches!(v, Value::Obj(o) if matches!(&**o, Obj::Props("ПараметрыЗаписиXML", _))) { n.version = self.text(&self.get(v, "версия")?)?; n.pretty = crate::interp::truth(&self.get(v, "отступ")?)?; self.get(v, "кодировка")? } else { v.clone() };
                            code = self.code(Some(&c))?;
                            n.encoding = match code { Code::Utf8 | Code::Utf8Bare => "UTF-8", Code::Utf16 => "UTF-16", Code::Ansi => "windows-1251", Code::Oem => "cp866" }.into();
                            if code == Code::Utf8 { code = Code::Utf8Bare }
                        }
                        if let Some(f) = file { n.out = Out::file(&f, code, false)? }
                        if let Some(f) = stream { let mark = arg(2).map_or(Ok(false), crate::interp::truth)?; n.out = Out::stream(f, code, mark)? }
                        *w = n;
                        Value::Undefined
                    }
                    "записатьначалоатрибута" | "writestartattribute" => { let n = s(0)?; w.attr(&n, "")?; w.out.text.pop(); w.part = true; Value::Undefined }
                    "записатьконецатрибута" | "writeendattribute" => { if !std::mem::take(&mut w.part) { return Err("Атрибут не начат".into()) } w.out.text.push('"'); Value::Undefined }
                    "записатьсекциюcdata" | "writecdatasection" => { let t = s(0)?; w.raw(&format!("<![CDATA[{}]]>", t.replace("]]>", "]]]]><![CDATA[>"))); Value::Undefined }
                    "записатьинструкциюобработки" | "writeprocessinginstruction" => { let t = format!("<?{} {}?>", s(0)?, s(1)?); w.place(); w.put(&t); Value::Undefined }
                    "записатьтекущий" | "writecurrent" => {
                        let Some(Value::Obj(r)) = arg(0) else { return Err("ЗаписатьТекущий: нужно ЧтениеXML".into()) };
                        let Obj::XmlReader(r) = &**r else { return Err("ЗаписатьТекущий: нужно ЧтениеXML".into()) };
                        let r = r.borrow();
                        match r.node() {
                            Node::Start { name, attrs, .. } => { w.start(name, None); let from = r.open.last().map_or(0, |o| o.1); for (p, u) in &r.spaces[from..] { w.attr(&if p.is_empty() { "xmlns".to_string() } else { format!("xmlns:{p}") }, u)? } for (n, v) in attrs { w.attr(n, v)? } }
                            Node::End { .. } => w.end()?, Node::Text(t) => w.text(t), Node::Space(t) => if !w.pretty { w.text(t) }, Node::Data(t) => w.raw(&format!("<![CDATA[{t}]]>")), Node::Comment(t) => { w.place(); w.put(&format!("<!--{t}-->")) } Node::Order(n, t) => { w.place(); w.put(&format!("<?{n} {t}?>")) }
                            Node::Declaration => w.declaration(), Node::Nothing => return Err("ЗаписатьТекущий: чтение не стоит на узле".into()),
                        }
                        Value::Undefined
                    }
                    "записатьобъявлениеxml" | "writexmldeclaration" => { w.declaration(); Value::Undefined }
                    "записатьначалоэлемента" | "writestartelement" => { let ns = arg(1).map(|v| self.text(v)).transpose()?; w.start(&s(0)?, ns.as_deref()); Value::Undefined }
                    "записатьконецэлемента" | "writeendelement" => { w.end()?; Value::Undefined }
                    "записатьатрибут" | "writeattribute" => { if a.len() >= 3 { let n = s(0)?; let ns = s(1)?; let name = if n.contains(':') || ns.is_empty() { n } else { format!("{}:{n}", if ns == XSI { "xsi" } else if ns == XS { "xs" } else { "p" }) }; w.attr(&name, &s(2)?)? } else { w.attr(&s(0)?, &s(1)?)? } Value::Undefined }
                    "записатьтекст" | "writetext" => { w.text(&s(0)?); Value::Undefined }
                    "записатьбезобработки" | "writeraw" => { w.raw(&s(0)?); Value::Undefined }
                    "записатьсоответствиепространстваимен" | "writenamespacemapping" => { let p = s(0)?; let name = if p.is_empty() { "xmlns".to_string() } else { format!("xmlns:{p}") }; w.attr(&name, &s(1)?)?; Value::Undefined }
                    "записатькомментарий" | "writecomment" => { let t = s(0)?; if t.contains("--") { return Err("Комментарий XML не может содержать «--»".into()) } w.place(); w.put(&format!("<!--{t}-->")); Value::Undefined }
                    "закрыть" | "close" => w.close()?,
                    _ => return Ok(None),
                }
            }
            Obj::XmlReader(r) => {
                let mut r = r.borrow_mut();
                match low {
                    "установитьдвоичныеданные" | "setbinarydata" | "открытьфайл" | "openfile" | "открытьпоток" | "openstream" if r.dense => {
                        let b = if matches!(low, "открытьфайл" | "openfile") { let f = s(0)?; crate::allow::read(&f)?; Rc::new(std::fs::read(&f).map_err(|e| format!("Не удалось прочитать файл «{f}»: {e}"))?) } else { self.bytes_of(arg(0).ok_or("Недостаточно фактических параметров")?)? };
                        *r = Reader { dense: true, ..Reader::open(&crate::fast_infoset::decode(&b)?) };
                        Value::Undefined
                    }
                    "установитьстроку" | "setstring" if r.dense => return Ok(None),
                    "установитьстроку" | "setstring" => { *r = Reader::open(&s(0)?); Value::Undefined }
                    "открытьфайл" | "openfile" => { *r = Reader::file(&s(0)?)?; Value::Undefined }
                    "открытьпоток" | "openstream" => { let b = self.bytes_of(arg(0).ok_or("Недостаточно фактических параметров")?)?; *r = Reader { src: Src::text(&crate::files::decode(&b, encoding(&b[..b.len().min(1024)])?)), ready: true, ..Default::default() }; Value::Undefined }
                    "прочитать" | "read" => Value::Bool(r.read()?),
                    "закрыть" | "close" => { *r = Reader { dense: r.dense, ..Default::default() }; Value::Undefined }
                    "перейтиксодержимому" | "movetocontent" => { r.skip_space()?; Value::Sys("ТипУзлаXML".into(), r.node().kind().into()) }
                    // over the element; the next Прочитать goes to what follows it
                    "пропустить" | "skip" => {
                        if matches!(r.node, Node::Nothing) { r.read()?; }
                        if matches!(r.node, Node::Start { .. }) { let deep = r.open.len(); while !(matches!(r.node, Node::End { .. }) && r.open.len() < deep) { if !r.read()? { break } } }
                        Value::Undefined
                    }
                    "количествоатрибутов" | "attributecount" => Value::int(r.attrs().len() as i64),
                    // by a number, or by a name with its namespace
                    "получитьатрибут" | "getattribute" | "значениеатрибута" | "attributevalue" => match arg(0).ok_or("Недостаточно фактических параметров")? {
                        Value::Num(n) => r.attrs().get(crate::interp::idx(&Value::Num(*n))?).map_or(Value::Undefined, |a| Value::str(&a.1)),
                        v => {
                            let (n, uri) = (self.text(v)?, arg(1).map(|v| self.text(v)).transpose()?);
                            r.attrs().iter().find(|a| match &uri { Some(u) => local(&a.0) == n && a.0.split_once(':').map_or("", |p| r.space(p.0).unwrap_or("")) == u, None => a.0 == n || local(&a.0) == n }).map_or(Value::Undefined, |a| Value::str(&a.1))
                        }
                    },
                    "имяатрибута" | "attributename" => { let i = crate::interp::idx(arg(0).ok_or("Недостаточно фактических параметров")?)?; r.attrs().get(i).map_or(Value::Undefined, |a| Value::str(&a.0)) }
                    "прочитатьатрибут" | "readattribute" | "следующийатрибут" | "nextattribute" | "первыйатрибут" | "firstattribute" => {
                        let at = if low.starts_with("перв") || low.starts_with("first") { 0 } else { r.attr.map_or(0, |i| i + 1) };
                        let y = at < r.attrs().len();
                        r.attr = if y { Some(at) } else { None };
                        Value::Bool(y)
                    }
                    "найтиuriпространстваимен" | "lookupnamespaceuri" => { let p = s(0)?; r.space(&p).map_or(Value::Undefined, Value::str) }
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }
    /// Properties of `ЧтениеXML` and `ЗаписьXML`.
    pub(crate) fn xml_get(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let r = match &**o { Obj::XmlReader(r) => r, Obj::XmlWriter(w) if matches!(low, "отступ" | "indent") => return Ok(Some(Value::Bool(w.borrow().pretty))), _ => return Ok(None) };
        let r = r.borrow();
        let n = r.node();
        // an attribute instead of the element, after `ПрочитатьАтрибут`
        let a = r.attr.and_then(|i| r.attrs().get(i));
        let name = match (a, n) { (Some(a), _) => a.0.as_str(), (None, Node::Start { name, .. } | Node::End { name, .. } | Node::Order(name, _)) => name, _ => "" };
        let value = match (a, n) { (Some(a), _) => Some(a.1.as_str()), (None, Node::Text(t) | Node::Space(t) | Node::Data(t) | Node::Comment(t) | Node::Order(_, t)) => Some(t.as_str()), _ => None };
        Ok(Some(match low {
            "типузла" | "nodetype" => Value::Sys("ТипУзлаXML".into(), if a.is_some() { "Атрибут" } else { n.kind() }.into()),
            "имя" | "name" => Value::str(name), "локальноеимя" | "localname" => Value::str(local(name)),
            "префикс" | "prefix" => Value::str(name.split_once(':').map_or("", |p| p.0)),
            "uriпространстваимен" | "namespaceuri" => Value::str(match (a, n) { (Some(a), _) => a.0.split_once(':').and_then(|p| r.space(p.0)).unwrap_or(""), (None, Node::Start { ns, .. }) => ns, _ => "" }),
            "значение" | "value" => Value::str(value.unwrap_or("")),
            "имеетимя" | "hasname" => Value::Bool(!name.is_empty()), "имеетзначение" | "hasvalue" => Value::Bool(value.is_some()), "имеетатрибуты" | "hasattributes" => Value::Bool(!r.attrs().is_empty()),
            "контекстпространствимен" | "namespacecontext" => crate::xdto::around(&r),
            "пустойэлемент" | "isemptyelement" | "этопустойэлемент" => Value::Bool(matches!(n, Node::Start { empty: true, .. })),
            _ => return Ok(None),
        }))
    }
    /// `СериализаторXDTO` and `XMLСтрока`, `XMLЗначение` of the global context.
    pub(crate) fn xdto_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let need = |i: usize| given(a, i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Ok(Some(match low {
            "записатьxml" | "writexml" => {
                let Value::Obj(w) = need(0)? else { return Err("ЗаписатьXML: нужна ЗаписьXML".into()) };
                // a name of its own instead of the one of the type
                match given(a, 2) { Some(Value::Str(n)) if !n.is_empty() => self.write_xml_as(w, need(1)?, n)?, _ => self.write_xml(w, need(1)?)? }
                Value::Undefined
            }
            "прочитатьxml" | "readxml" => {
                let Value::Obj(r) = need(0)? else { return Err("ПрочитатьXML: нужно ЧтениеXML".into()) };
                match given(a, 1) { Some(t @ Value::Type(_)) => self.read_xml_as(r, t)?, _ => self.read_xml(r)? }
            }
            "возможностьчтенияxml" | "canreadxml" => { let Value::Obj(r) = need(0)? else { return Err("ВозможностьЧтенияXML: нужно ЧтениеXML".into()) }; Value::Bool(self.can_read_xml(r)?) }
            "xmlстрока" | "xmlstring" => Value::str(&self.xml_text(need(0)?)?),
            "xmlзначение" | "xmlvalue" => { let Value::Type(t) = need(0)? else { return Err("XMLЗначение: первый параметр должен быть типом".into()) }; self.xml_value(t, &self.text(need(1)?)?)? }
            low => return self.xdto_ours(low, a),
        }))
    }
    /// The text of a simple value as XML has it.
    pub(crate) fn xml_text(&self, v: &Value) -> Res<String> {
        Ok(match v {
            Value::Undefined | Value::Null => String::new(), Value::Bool(b) => if *b { "true" } else { "false" }.into(), Value::Num(n) => db::num_sql(*n), Value::Str(s) => s.to_string(), Value::Date(d) => date_text(*d), Value::Ref(m, id) => self.ref_text(*m, id),
            Value::Sys(t, x) if matches!(&**t, "УникальныйИдентификатор" | "РасширенноеИмяXML") => x.to_string(),
            Value::Sys(t, x) => crate::builtins::enum_english(t, x).ok_or_else(|| format!("XMLСтрока: значение «{t}.{x}» не имеет текста XML"))?.1.to_string(),
            Value::Obj(o) => match &**o { Obj::Store(b) | Obj::Bytes(b) => crate::picture::base64(b), o => return Err(format!("XMLСтрока: значение типа «{}» не имеет текста XML", o.type_name()).into()) },
            v => return Err(format!("XMLСтрока: значение «{}» не имеет текста XML", v.text()).into()),
        })
    }
    /// The value of a type (its name in lower case) from such a text.
    fn xml_value(&self, t: &str, text: &str) -> Res<Value> {
        let as_ = |kind: &str| self.value_of(text, &[("xsi:type".into(), kind.into())], None);
        Ok(match t {
            "строка" => Value::str(text), "число" => as_("decimal")?, "дата" => as_("dateTime")?, "уникальныйидентификатор" => as_("UUID")?, "двоичныеданные" => as_("base64Binary")?, "хранилищезначения" => as_("ValueStorage")?,
            "булево" => match text.trim() { "true" | "1" => Value::Bool(true), "false" | "0" => Value::Bool(false), x => return Err(format!("XMLЗначение: не булево: «{x}»").into()) },
            "неопределено" => Value::Undefined,
            t => {
                let m = self.cfg.objects.iter().position(|o| t.split_once('.').is_some_and(|(k, n)| o.low == n && k.strip_suffix("ссылка") == Some(&o.kind.ru().to_lowercase())));
                match m { Some(m) => self.ref_of(m, text)?, None => crate::builtins::enum_en(t, &text.trim().to_lowercase()).map(|(t, v)| Value::Sys(t.into(), v.into())).ok_or_else(|| format!("XMLЗначение: тип «{t}» или значение «{text}» не поддерживается"))? }
            }
        })
    }
    /// `ПрочитатьXML(Чтение, Тип)`: an element of any name that holds a value of this type.
    fn read_xml_as(&self, ro: &Rc<Obj>, t: &Value) -> Res<Value> {
        let Value::Type(n) = t else { return self.read_xml(ro) };
        let kind = match &**n { "массив" => "Array", "структура" => "Structure", "соответствие" => "Map", "таблицазначений" => "ValueTable", "списокзначений" => "ValueListType", "описаниетипов" => "TypeDescription", "фиксированныймассив" => "FixedArray", "фиксированнаяструктура" => "FixedStructure", "фиксированноесоответствие" => "FixedMap", _ => "" };
        let r = &mut *reader(ro)?.borrow_mut();
        r.skip_space()?;
        let v = if !kind.is_empty() { let (_, at) = r.enter()?; self.read_typed(r, &at, kind)? }
            else if matches!(&**n, "строка" | "число" | "дата" | "булево" | "уникальныйидентификатор" | "двоичныеданные" | "хранилищезначения" | "неопределено") || n.contains("ссылка.") { let (_, at) = r.enter()?; let t = r.text()?; if attr(&at, "nil").is_some_and(|v| v == "true" || v == "1") { Value::Undefined } else { self.xml_value(n, &t)? } }
            else { return self.read_open(r) };
        r.skip_space()?;
        Ok(v)
    }
}
