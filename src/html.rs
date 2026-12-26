//! `ЧтениеHTML` and what of `ДокументHTML` is about HTML itself: a tolerant reader into the tree of `dom.rs`, names of signs, the search by a filter.
//! The reader takes any text: tags that are not closed are closed where the language closes them, `html`, `head` and `body` are always there. Nothing outside the text is read.
use crate::dom::{node, Kind, Tree, DEEP};
use crate::extra::Extra;
use crate::files::{code_named, decode, Code};
use crate::interp::{idx, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

/// Elements that hold nothing and are not closed.
pub fn void(n: &str) -> bool { matches!(n.to_ascii_lowercase().as_str(), "area" | "base" | "basefont" | "bgsound" | "br" | "col" | "embed" | "frame" | "hr" | "img" | "input" | "keygen" | "link" | "meta" | "param" | "source" | "track" | "wbr") }
/// Elements whose text is taken as it stands.
pub fn raw(n: &str) -> bool { matches!(n, "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes") }
/// Elements that end a paragraph.
fn block(n: &str) -> bool { matches!(n, "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "header" | "hr" | "li" | "dt" | "dd" | "main" | "menu" | "nav" | "ol" | "p" | "pre" | "section" | "table" | "ul") }

/// Letters of Latin-1 from 160 on, then others with their codes.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
const MORE: &str = "quot:22 amp:26 lt:3c gt:3e apos:27 OElig:152 oelig:153 Scaron:160 scaron:161 Yuml:178 fnof:192 circ:2c6 tilde:2dc Alpha:391 Beta:392 Gamma:393 Delta:394 Epsilon:395 Zeta:396 Eta:397 Theta:398 Iota:399 Kappa:39a Lambda:39b Mu:39c Nu:39d Xi:39e Omicron:39f Pi:3a0 Rho:3a1 Sigma:3a3 Tau:3a4 Upsilon:3a5 Phi:3a6 Chi:3a7 Psi:3a8 Omega:3a9 alpha:3b1 beta:3b2 gamma:3b3 delta:3b4 epsilon:3b5 zeta:3b6 eta:3b7 theta:3b8 iota:3b9 kappa:3ba lambda:3bb mu:3bc nu:3bd xi:3be omicron:3bf pi:3c0 rho:3c1 sigmaf:3c2 sigma:3c3 tau:3c4 upsilon:3c5 phi:3c6 chi:3c7 psi:3c8 omega:3c9 ensp:2002 emsp:2003 thinsp:2009 zwnj:200c zwj:200d lrm:200e rlm:200f ndash:2013 mdash:2014 lsquo:2018 rsquo:2019 sbquo:201a ldquo:201c rdquo:201d bdquo:201e dagger:2020 Dagger:2021 bull:2022 hellip:2026 permil:2030 prime:2032 Prime:2033 lsaquo:2039 rsaquo:203a oline:203e frasl:2044 euro:20ac numero:2116 trade:2122 larr:2190 uarr:2191 rarr:2192 darr:2193 harr:2194 crarr:21b5 lArr:21d0 rArr:21d2 hArr:21d4 forall:2200 part:2202 exist:2203 empty:2205 nabla:2207 isin:2208 notin:2209 ni:220b prod:220f sum:2211 minus:2212 lowast:2217 radic:221a prop:221d infin:221e ang:2220 and:2227 or:2228 cap:2229 cup:222a int:222b there4:2234 sim:223c cong:2245 asymp:2248 ne:2260 equiv:2261 le:2264 ge:2265 sub:2282 sup:2283 nsub:2284 sube:2286 supe:2287 oplus:2295 otimes:2297 perp:22a5 sdot:22c5 loz:25ca spades:2660 clubs:2663 hearts:2665 diams:2666";
fn sign(n: &str) -> Option<char> {
    if let Some(d) = n.strip_prefix('#') {
        let c = match d.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => d.parse().ok()? };
        // the codes of the old page of Windows are still met
        if (0x80..0xa0).contains(&c) { const OLD: [u32; 32] = [0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178]; return char::from_u32(OLD[c as usize - 0x80]) }
        return Some(char::from_u32(c).filter(|c| *c != '\0').unwrap_or('\u{fffd}'))
    }
    if let Some(k) = LATIN.split(' ').position(|x| x == n) { return char::from_u32(160 + k as u32) }
    MORE.split(' ').filter_map(|x| x.split_once(':')).find(|x| x.0 == n).and_then(|x| char::from_u32(u32::from_str_radix(x.1, 16).ok()?))
}
/// `&nbsp;` and the like become signs; what is not known stays as it is.
pub fn plain(t: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(t.len()), t);
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i + 1..];
        let n = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).unwrap_or(rest.len()).min(32);
        let closed = rest[n..].starts_with(';');
        // without a semicolon only the oldest ones are read
        let old = closed || rest.starts_with('#') || matches!(&rest[..n], "amp" | "lt" | "gt" | "quot" | "nbsp" | "copy" | "reg") && !rest[n..].starts_with('=');
        match sign(&rest[..n]).filter(|_| old) { Some(c) => { out.push(c); rest = &rest[n + closed as usize..] } None => out.push('&') }
    }
    out + rest
}

struct Build { t: Rc<Tree>, html: usize, head: usize, body: usize, open: Vec<(usize, String)>, begun: bool }
type R<T> = Result<T, String>;
impl Build {
    fn here(&self) -> usize { self.open.last().map_or(self.body, |o| o.0) }
    /// Closes the nearest of these, unless one of `stop` is nearer.
    fn close(&mut self, names: &[&str], stop: &[&str]) { if let Some(k) = self.open.iter().rposition(|o| names.contains(&o.1.as_str()) || stop.contains(&o.1.as_str())) { if names.contains(&self.open[k].1.as_str()) { self.open.truncate(k) } } }
    fn text(&mut self, s: &str) -> R<()> {
        if s.is_empty() { return Ok(()) }
        if self.open.is_empty() && !self.begun { if s.trim().is_empty() { return Ok(()) } self.begun = true }
        let up = self.here();
        // texts beside are one
        { let mut n = self.t.nodes.borrow_mut(); if let Some(l) = n[up].kids.last().copied().filter(|l| n[*l].kind == Kind::Text) { n[l].value += s; return Ok(()) } }
        let k = self.t.make(Kind::Text, "#text", None, s)?;
        self.t.add(up, k);
        Ok(())
    }
    fn give(&self, k: usize, a: Vec<(String, String)>) -> R<()> { for (n, v) in a { if self.t.attr(k, &n, None).is_none() { self.t.set_attr(k, &n, None, &v)?; } } Ok(()) }
    fn start(&mut self, name: &str, attrs: Vec<(String, String)>, inner: Option<String>) -> R<()> {
        match name { "html" => return self.give(self.html, attrs), "head" => return Ok(()), "body" => { self.begun = true; return self.give(self.body, attrs) } _ => {} }
        const CELLS: &[&str] = &["td", "th", "caption", "table"];
        match name {
            "li" => self.close(&["li"], &["ul", "ol", "menu", "dir", "table"]), "dt" | "dd" => self.close(&["dt", "dd"], &["dl", "table"]),
            "tr" => self.close(&["tr"], &["table"]), "td" | "th" => self.close(&["td", "th"], &["tr", "table"]), "thead" | "tbody" | "tfoot" => self.close(&["thead", "tbody", "tfoot", "colgroup", "caption"], &["table"]),
            "option" => self.close(&["option"], &["select"]), "optgroup" => self.close(&["optgroup", "option"], &["select"]), _ => {}
        }
        if block(name) { self.close(&["p"], CELLS) }
        if name.starts_with('h') && name.len() == 2 && name != "hr" { self.close(&["h1", "h2", "h3", "h4", "h5", "h6"], &["div", "td", "th", "table", "li", "section", "article", "blockquote"]) }
        let ahead = !self.begun && self.open.is_empty() && matches!(name, "title" | "meta" | "link" | "style" | "script" | "base" | "noscript");
        if !ahead { self.begun = true }
        let up = if ahead { self.head } else { self.here() };
        let k = self.t.make(Kind::Element, name, None, "")?;
        self.t.add(up, k);
        self.give(k, attrs)?;
        if let Some(s) = inner { if !s.is_empty() { let x = self.t.make(Kind::Text, "#text", None, &s)?; self.t.add(k, x) } return Ok(()) }
        if !void(name) && self.open.len() < DEEP - 10 { self.open.push((k, name.into())) }
        Ok(())
    }
    fn end(&mut self, name: &str) -> R<()> {
        match name { "html" | "body" => { self.open.clear(); return Ok(()) } "head" => return Ok(()), "br" => return self.start("br", vec![], None), _ => {} }
        let wide = matches!(name, "table" | "tr" | "td" | "th" | "thead" | "tbody" | "tfoot" | "caption" | "div" | "form");
        let Some(k) = self.open.iter().rposition(|o| o.1 == name || !wide && matches!(o.1.as_str(), "td" | "th" | "table" | "caption")).filter(|k| self.open[*k].1 == name) else { if name == "p" { self.start("p", vec![], None)?; self.open.pop(); } return Ok(()) };
        self.open.truncate(k);
        Ok(())
    }
}
fn skeleton() -> R<(Rc<Tree>, usize, usize, usize)> {
    let t = Tree::new(true);
    let [html, head, body] = ["html", "head", "body"].map(|n| t.make(Kind::Element, n, None, ""));
    let (html, head, body) = (html?, head?, body?);
    t.add(0, html);
    t.add(html, head);
    t.add(html, body);
    Ok((t, html, head, body))
}
/// `Новый ДокументHTML`
pub(crate) fn blank() -> R<Rc<Tree>> { Ok(skeleton()?.0) }
pub(crate) fn parse(text: &str) -> R<Rc<Tree>> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (t, html, head, body) = skeleton()?;
    let mut b = Build { t, html, head, body, open: vec![], begun: false };
    let s = text.as_str();
    let mut at = 0;
    while at < s.len() {
        let rest = &s[at..];
        let Some(lt) = rest.find('<') else { b.text(&plain(rest))?; break };
        let next = rest[lt + 1..].chars().next().unwrap_or(' ');
        // a sign that begins no tag is a sign
        if !(next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?')) { b.text(&plain(&rest[..lt + 1]))?; at += lt + 1; continue }
        b.text(&plain(&rest[..lt]))?;
        let tag = &rest[lt..];
        if let Some(c) = tag.strip_prefix("<!--") {
            let e = c.find("-->");
            let k = b.t.make(Kind::Comment, "#comment", None, &c[..e.unwrap_or(c.len())])?;
            let up = if !b.begun && b.open.is_empty() { b.head } else { b.here() };
            b.t.add(up, k);
            at += lt + e.map_or(tag.len(), |e| e + 7);
            continue
        }
        if matches!(next, '!' | '?') || next == '/' && !tag[2..].starts_with(|c: char| c.is_ascii_alphabetic()) { at += lt + tag.find('>').map_or(tag.len(), |e| e + 1); continue }
        if next == '/' {
            let e = tag.find('>').unwrap_or(tag.len());
            let name = tag[2..e].split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_lowercase();
            b.end(&name)?;
            at += lt + (e + 1).min(tag.len());
            continue
        }
        let (name, attrs, size) = opened(tag);
        at += lt + size;
        let whole = raw(&name) || matches!(name.as_str(), "title" | "textarea");
        let inner = if whole {
            let rest = &s[at..];
            let e = rest.match_indices("</").map(|x| x.0).find(|x| rest.get(x + 2..x + 2 + name.len()).is_some_and(|n| n.eq_ignore_ascii_case(&name))).unwrap_or(rest.len());
            at += e;
            at += s[at..].find('>').map_or(s.len() - at, |x| x + 1);
            Some(if raw(&name) { rest[..e].to_string() } else { plain(&rest[..e]) })
        } else { None };
        b.start(&name, attrs, inner)?;
    }
    Ok(b.t)
}
/// The name of a tag, its attributes and how many bytes it takes.
fn opened(tag: &str) -> (String, Vec<(String, String)>, usize) {
    let c = tag.as_bytes();
    let blank = |b: u8| b.is_ascii_whitespace();
    let mut i = 1;
    while i < c.len() && !blank(c[i]) && !matches!(c[i], b'>' | b'/') { i += 1 }
    let name = tag[1..i].to_lowercase();
    let mut attrs: Vec<(String, String)> = vec![];
    loop {
        while i < c.len() && (blank(c[i]) || c[i] == b'/') { i += 1 }
        if i >= c.len() { break }
        if c[i] == b'>' { i += 1; break }
        let from = i;
        i += 1;
        while i < c.len() && !blank(c[i]) && !matches!(c[i], b'=' | b'>' | b'/') { i += 1 }
        let n = tag[from..i].to_lowercase();
        let mut j = i;
        while j < c.len() && blank(c[j]) { j += 1 }
        let mut v = String::new();
        if c.get(j) == Some(&b'=') {
            i = j + 1;
            while i < c.len() && blank(c[i]) { i += 1 }
            match c.get(i) {
                Some(q @ (b'"' | b'\'')) => { let e = c[i + 1..].iter().position(|x| x == q).map_or(c.len(), |e| i + 1 + e); v = plain(&tag[i + 1..e]); i = (e + 1).min(c.len()) }
                Some(_) => { let from = i; while i < c.len() && !blank(c[i]) && c[i] != b'>' { i += 1 } v = plain(&tag[from..i]) }
                None => {}
            }
        }
        if !attrs.iter().any(|a| a.0 == n) { attrs.push((n, v)) }
    }
    (name, attrs, i)
}

/// `ЧтениеHTML`: the text is read at once, `Прочитать` goes over the tree.
#[derive(Default)]
pub struct Reading { tree: RefCell<Option<Rc<Tree>>>, /** Nodes still to come, the last first; `true`: the end of an element. */ wait: RefCell<Vec<(usize, bool)>>, now: RefCell<Option<(usize, bool)>> }
impl Reading {
    /// The document; it is given once.
    pub(crate) fn take(&self) -> R<Rc<Tree>> { self.now.take(); self.wait.take(); self.tree.take().ok_or_else(|| "Чтение HTML не открыто: сначала УстановитьСтроку или ОткрытьФайл".into()) }
    fn put(&self, t: Rc<Tree>) { *self.wait.borrow_mut() = t.kids(0).into_iter().rev().map(|k| (k, false)).collect(); *self.tree.borrow_mut() = Some(t); *self.now.borrow_mut() = None }
}
impl Extra for Reading {
    fn kind(&self) -> &'static str { "ЧтениеHTML" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let (t, now) = (self.tree.borrow(), *self.now.borrow());
        let at = t.as_ref().zip(now);
        let kind = at.map(|(t, n)| (t.kind(n.0), n.1));
        Ok(Some(match low {
            "типузла" | "nodetype" => Value::Sys("ТипУзлаXML".into(), match kind { None => "Ничего", Some((_, true)) => "КонецЭлемента", Some((Kind::Element, _)) => "НачалоЭлемента", Some((Kind::Comment, _)) => "Комментарий", _ => "Текст" }.into()),
            "имя" | "name" | "локальноеимя" | "localname" => at.map_or(Value::str(""), |(t, n)| Value::str(&t.name(n.0))),
            "имеетимя" | "hasname" => Value::Bool(kind.is_some_and(|k| k.0 == Kind::Element)),
            "имеетзначение" | "hasvalue" => Value::Bool(kind.is_some_and(|k| k.0 != Kind::Element)),
            "значение" | "value" => at.filter(|_| kind.is_some_and(|k| k.0 != Kind::Element)).map_or(Value::str(""), |(t, n)| Value::str(&t.text(n.0))),
            _ => return Ok(None),
        }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "установитьстроку" | "setstring" => { self.put(parse(&i.text(need(a, 0)?)?)?); Value::Undefined }
            "открытьфайл" | "openfile" => {
                i.guard("чтениетекста", a)?;
                let p = i.text(need(a, 0)?)?;
                crate::allow::read(&p)?;
                let b = std::fs::read(&p).map_err(|x| format!("{p}: {x}"))?;
                // the encoding that is given, or the one the document itself names
                let head: String = b.iter().take(2048).map(|b| b.to_ascii_lowercase() as char).collect();
                let code = match given(a, 1).filter(|v| !matches!(v, Value::Undefined)) { Some(v) => i.code(Some(v))?, None => head.split_once("charset=").and_then(|x| code_named(x.1.trim_start_matches(['"', '\'']).split(['"', '\'', ' ', ';', '>', '/']).next()?)).unwrap_or(Code::Utf8) };
                self.put(parse(&decode(&b, code))?);
                Value::Undefined
            }
            "закрыть" | "close" => { self.tree.take(); self.now.take(); self.wait.take(); Value::Undefined }
            "прочитать" | "read" => {
                let t = self.tree.borrow().clone().ok_or("Чтение HTML не открыто: сначала УстановитьСтроку или ОткрытьФайл")?;
                let next = self.wait.borrow_mut().pop();
                if let Some((k, false)) = next { if t.kind(k) == Kind::Element { let mut w = self.wait.borrow_mut(); w.push((k, true)); w.extend(t.kids(k).into_iter().rev().map(|k| (k, false))) } }
                *self.now.borrow_mut() = next;
                Value::Bool(next.is_some())
            }
            "количествоатрибутов" | "attributecount" | "имяатрибута" | "attributename" | "значениеатрибута" | "attributevalue" | "получитьатрибут" | "getattribute" => {
                let (t, now) = (self.tree.borrow(), *self.now.borrow());
                let Some((t, (k, false))) = t.as_ref().zip(now) else { return Ok(Some(if low.starts_with('к') || low == "attributecount" { Value::int(0) } else { Value::Undefined })) };
                let l = t.attrs(k);
                match low {
                    "количествоатрибутов" | "attributecount" => Value::int(l.len() as i64),
                    "имяатрибута" | "attributename" => l.get(idx(need(a, 0)?)?).map_or(Value::Undefined, |x| Value::str(&t.name(*x))),
                    _ => match need(a, 0)? { v @ Value::Num(_) => l.get(idx(v)?).map_or(Value::Undefined, |x| Value::str(&t.text(*x))), v => t.attr_text(k, &i.text(v)?).map_or(Value::Undefined, |x| Value::str(&x)) },
                }
            }
            _ => return Ok(None),
        }))
    }
}

/// `НайтиПоФильтру`: a filter in JSON, elements by a name and attributes by a name or a value.
enum Sift { All(Vec<Sift>), Any(Vec<Sift>), Element(String), /** `true`: by the value. */ Attr(bool, String, bool) }
fn sift(i: &Interp, v: &Value, deep: usize) -> Res<Sift> {
    if deep > 50 { return Err("Фильтр HTML: слишком глубокая вложенность".into()) }
    let kind = i.text(&i.get(v, "type")?)?.to_lowercase();
    let inner = i.get(v, "value")?;
    if matches!(kind.as_str(), "union" | "intersection") {
        let (mut all, mut n) = (vec![], 0);
        while let Some(x) = i.nth(&inner, n)? { all.push(sift(i, &x, deep + 1)?); n += 1 }
        return Ok(if kind == "union" { Sift::Any(all) } else { Sift::All(all) })
    }
    let (op, x) = (i.text(&i.get(&inner, "operation")?)?.to_lowercase(), i.text(&i.get(&inner, "value")?)?);
    Ok(match (kind.as_str(), op.as_str()) {
        ("elementname", "equals" | "nameequals") => Sift::Element(x.to_lowercase()),
        ("attribute", "nameequals") => Sift::Attr(false, x.to_lowercase(), false), ("attribute", "namematchesregex") => Sift::Attr(false, x, true),
        ("attribute", "valueequals") => Sift::Attr(true, x, false), ("attribute", "valuematchesregex") => Sift::Attr(true, x, true),
        _ => return Err(format!("Фильтр HTML: «{kind}» с операцией «{op}» не поддерживается").into()),
    })
}
fn passes(i: &Interp, t: &Tree, k: usize, s: &Sift, inside: bool) -> Res<bool> {
    let n = { let l = t.nodes.borrow(); let n = &l[k]; (n.kind, n.name.clone(), n.value.clone(), n.up) };
    Ok(match s {
        Sift::Any(l) => { for x in l { if passes(i, t, k, x, inside)? { return Ok(true) } } false }
        Sift::All(l) => { for x in l { if !passes(i, t, k, x, true)? { return Ok(false) } } !l.is_empty() }
        // an attribute of an element with this name, when both are asked for
        Sift::Element(x) => if n.0 == Kind::Attr { inside && n.3.is_some_and(|u| t.name(u) == *x) } else { n.0 == Kind::Element && n.1 == *x },
        Sift::Attr(value, x, exp) => {
            let own = if *value { &n.2 } else { &n.1 };
            n.0 == Kind::Attr && if *exp { let r = i.regex_call("стрнайтипорегулярномувыражению", &[Value::str(own), Value::str(x)]).ok_or("Регулярное выражение")??; matches!(i.get(&r, "начальнаяпозиция")?, Value::Num(p) if !p.is_zero()) } else { own == x }
        }
    })
}
pub(crate) fn filtered(i: &Interp, t: &Rc<Tree>, json: &str) -> Res<Vec<usize>> {
    let r = Value::obj(Obj::JsonReader(Box::new(RefCell::new(crate::json::Reader::new(crate::stream::Src::text(json))))));
    let s = sift(i, &i.json_call("прочитатьjson", &[r]).ok_or("ПрочитатьJSON")??, 0)?;
    let mut out = vec![];
    for k in t.all(0) { for x in std::iter::once(k).chain(t.attrs(k)) { if passes(i, t, x, &s, false)? { out.push(x) } } }
    Ok(out)
}
/// For others that show a document: its body.
pub(crate) fn body(t: &Rc<Tree>) -> Option<usize> { let r = t.root()?; t.kids(r).into_iter().find(|k| t.name(*k) == "body") }
#[allow(dead_code)]
pub(crate) fn document(text: &str) -> R<Value> { Ok(node(&parse(text)?, 0)) }
