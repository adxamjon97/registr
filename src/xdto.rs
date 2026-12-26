//! `ФабрикаXDTO`: objects whose properties a schema describes, read from XML and written back. The types themselves are in `schema.rs`.
use crate::extra::{made, of, of_list, value, Extra, List};
use crate::interp::{idx, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::schema::{self, Def, Factory, Form, Prop, TyRef, Type, FACETS};
use crate::value::Value;
use crate::xml::{date_text, parse_date, Node, Reader, Writer, CFG, CORE, ENTERPRISE, XS, XSI};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

/// Objects inside objects: an object that holds itself ends here.
const DEEP: usize = 200;
const NAME: &str = "РасширенноеИмяXML";
/// What a property holds: another object, a simple value with its type, or `xsi:nil`.
#[derive(Clone)]
pub(crate) enum Held { Object(Rc<Obj>), Simple(Value, Rc<Type>), Nil }
/// The values of one property with their numbers in the order of the whole object; `None`: pieces of a mixed text.
struct Slot { prop: Option<Rc<Prop>>, items: Vec<(u32, Held)> }
pub(crate) struct Data { f: Rc<Factory>, t: Rc<Type>, slots: RefCell<Vec<Slot>> }
struct Single { f: Rc<Factory>, t: Rc<Type>, v: Value }
struct Many { owner: Rc<Obj>, prop: Rc<Prop> }
struct Order { owner: Rc<Obj> }
struct Maker(Rc<Factory>);
struct Kind_ { f: Rc<Factory>, t: Rc<Type> }
struct Property { f: Rc<Factory>, p: Rc<Prop>, of: Option<Rc<Type>> }
struct Properties { f: Rc<Factory>, all: Vec<Rc<Prop>>, of: Option<Rc<Type>> }
struct Facet(&'static str, String);
struct Package { f: Rc<Factory>, uri: String }
struct Packages(Rc<Factory>);
struct Serial(Rc<Factory>);

fn bad(t: &Type, x: impl std::fmt::Display) -> Exc { format!("Ошибка проверки данных XDTO: структура объекта не соответствует типу {}: {x}", t.shown()).into() }
fn same(a: &Prop, b: &Prop) -> bool { a.name == b.name && a.uri == b.uri && a.form == b.form }
fn split_name(v: &str) -> (String, String) { v.strip_prefix('{').and_then(|x| x.split_once('}')).map_or_else(|| (String::new(), v.to_string()), |(u, n)| (u.into(), n.into())) }
fn unhex(t: &str) -> Option<Vec<u8>> { (t.is_ascii() && t.len() % 2 == 0).then(|| (0..t.len() / 2).map(|k| u8::from_str_radix(&t[k * 2..k * 2 + 2], 16).ok()).collect())? }

impl Factory {
    /// The object of the language for a type: always the same one.
    fn show(self: &Rc<Self>, t: &Rc<Type>) -> Value { Value::Obj(self.shown.borrow_mut().entry(Rc::as_ptr(t) as usize).or_insert_with(|| made(Kind_ { f: self.clone(), t: t.clone() })).clone()) }
    /// Whether the type is `CORE` `UUID` or is made of it.
    fn is_id(&self, t: &Rc<Type>) -> Res<bool> { Ok(t.uri == CORE && t.name == "UUID" || t.uri == CFG && t.object().is_none()) }
    /// The value of a text of a simple type.
    fn native(&self, t: &Rc<Type>, text: &str) -> Res<Value> {
        let Def::Value(s) = &t.def else { return Err(bad(t, "ожидается объект")) };
        if s.item.is_some() { return Ok(Value::str(text)) }
        if !s.union.is_empty() { for m in &s.union { let m = self.resolve(m)?; if self.check(&m, text).is_ok() { return self.native(&m, text) } } return Err(bad(t, format!("«{text}»"))) }
        if self.is_id(t)? { return Ok(match crate::meta::uuid(text.trim()) { Some(id) => Value::Sys("УникальныйИдентификатор".into(), crate::xml::uuid_text(&id).into()), None => return Err(bad(t, format!("«{text}»"))) }) }
        if let Some(b) = self.base(t)?.filter(|b| !b.any()) { if !(t.uri == XS && b.uri == XS && matches!(b.name.as_str(), "anySimpleType")) { return self.native(&b, text) } }
        let wrong = || bad(t, format!("«{}» не подходит", text.chars().take(100).collect::<String>()));
        let x = text.trim();
        Ok(match t.name.as_str() {
            "decimal" | "float" | "double" => match x.parse::<rust_decimal::Decimal>().or_else(|_| rust_decimal::Decimal::from_scientific(&x.to_lowercase())) { Ok(n) if t.name != "decimal" || !x.contains(['e', 'E']) => Value::Num(n.normalize()), _ => return Err(wrong()) },
            "boolean" => match x { "true" | "1" => Value::Bool(true), "false" | "0" => Value::Bool(false), _ => return Err(wrong()) },
            "dateTime" => Value::Date(parse_date(x).ok_or_else(wrong)?),
            "date" => Value::Date(x.get(..10).and_then(|d| parse_date(&format!("{d}T00:00:00"))).ok_or_else(wrong)?),
            "time" => Value::Date(x.get(..8).and_then(|d| parse_date(&format!("0001-01-01T{d}"))).ok_or_else(wrong)?),
            "base64Binary" => Value::obj(Obj::Bytes(Rc::new(crate::picture::unbase64(x).map_err(|_| wrong())?))),
            "hexBinary" => Value::obj(Obj::Bytes(Rc::new(unhex(x).ok_or_else(wrong)?))),
            "QName" => Value::Sys(NAME.into(), if x.starts_with('{') { x.into() } else { format!("{{}}{x}").into() }),
            _ => Value::str(text),
        })
    }
    /// The text of a simple value; a text is taken as it is.
    fn lexical(&self, i: &Interp, t: &Rc<Type>, v: &Value) -> Res<String> {
        let ground = || self.ground(t);
        Ok(match v {
            Value::Str(s) => s.to_string(),
            Value::Date(d) => { let x = date_text(*d); match ground()?.as_str() { "date" => x[..10].to_string(), "time" => x[11..].to_string(), _ => x } }
            Value::Obj(o) => match &**o { Obj::Bytes(b) if ground()? == "hexBinary" => crate::value::hex(b).to_uppercase(), _ => i.xml_text(v)? },
            Value::Sys(k, x) if &**k == NAME => x.to_string(),
            v => i.xml_text(v)?,
        })
    }
    /// Whether a text is a value of the type, with all its facets.
    fn check(&self, t: &Rc<Type>, text: &str) -> Res<()> {
        let Def::Value(s) = &t.def else { return Err(bad(t, "ожидается объект")) };
        if t.uri == XS && s.facets.is_empty() && t.base.as_ref().is_none_or(|b| b.1 == "anySimpleType") { return self.native(t, text).map(drop) }
        if let Some(b) = self.base(t)? { self.check(&b, text)? }
        if !s.union.is_empty() && !s.union.iter().any(|m| self.resolve(m).is_ok_and(|m| self.check(&m, text).is_ok())) { return Err(bad(t, format!("«{text}» не подходит ни одному из типов объединения"))) }
        if let Some(i) = &s.item { let i = self.resolve(i)?; for x in text.split_whitespace() { self.check(&i, x)? } }
        if s.facets.is_empty() { return Ok(()) }
        let ground = self.ground(t)?;
        let text = if ground == "string" { text } else { text.trim() };
        let size = || match ground.as_str() { "base64Binary" => crate::picture::unbase64(text).map_or(0, |b| b.len()), "hexBinary" => text.len() / 2, _ if s.item.is_some() => text.split_whitespace().count(), _ => text.chars().count() };
        let order = |f: &str| -> Option<std::cmp::Ordering> { match ground.as_str() { "decimal" | "float" | "double" => text.parse::<rust_decimal::Decimal>().ok()?.partial_cmp(&f.trim().parse().ok()?), _ => Some(text.cmp(f.trim())) } };
        let digits = |whole: bool| { let d = text.trim_start_matches(['-', '+']); let (a, b) = d.split_once('.').unwrap_or((d, "")); let b = b.trim_end_matches('0').len(); if whole { a.trim_start_matches('0').len() + b } else { b } };
        let mut some = [None::<bool>; 2];
        for (n, f) in &s.facets {
            use std::cmp::Ordering::*;
            let number = || f.trim().parse::<usize>().unwrap_or(usize::MAX);
            let ok = match *n {
                "length" => size() == number(), "minLength" => size() >= f.trim().parse().unwrap_or(0), "maxLength" => size() <= number(), "totalDigits" => digits(true) <= number(), "fractionDigits" => digits(false) <= number(),
                "minInclusive" => order(f) != Some(Less), "maxInclusive" => order(f) != Some(Greater), "minExclusive" => order(f) == Some(Greater), "maxExclusive" => order(f) == Some(Less),
                "enumeration" => { some[0] = Some(some[0] == Some(true) || f == text || ground != "string" && order(f) == Some(Equal)); true }
                "pattern" => { some[1] = Some(some[1] == Some(true) || crate::regex::whole(&pattern(f), text)); true }
                _ => true,
            };
            if !ok { return Err(bad(t, format!("«{text}» нарушает {n} = {f}"))) }
        }
        for (y, n) in some.iter().zip(["перечисление", "образец"]) { if *y == Some(false) { return Err(bad(t, format!("«{text}» нарушает {n}"))) } }
        Ok(())
    }
    /// The type of a value that has none of its own.
    fn guess(&self, v: &Value) -> Res<Rc<Type>> {
        let (u, n) = match v { Value::Str(_) => (XS, "string"), Value::Num(_) => (XS, "decimal"), Value::Bool(_) => (XS, "boolean"), Value::Date(_) => (XS, "dateTime"), Value::Sys(k, _) if &**k == "УникальныйИдентификатор" => (CORE, "UUID"), Value::Sys(k, _) if &**k == NAME => (XS, "QName"), Value::Obj(o) if matches!(**o, Obj::Bytes(_)) => (XS, "base64Binary"), _ => return Err(format!("Значение «{}» нельзя записать в свойство объекта XDTO: сначала СериализаторXDTO.ЗаписатьXDTO", v.text()).into()) };
        Ok(self.must(u, n)?)
    }
    /// A value for a property of the type.
    fn hold(self: &Rc<Self>, i: &Interp, t: &Rc<Type>, v: &Value) -> Res<Held> {
        let wrong = |x: &Type| Exc::from(format!("Несоответствие типов XDTO: ожидается {}, передано {}", t.shown(), x.shown()));
        if let Some(d) = of::<Data>(v) { let Value::Obj(o) = v else { unreachable!() }; return if self.is(&d.t, t)? { Ok(Held::Object(o.clone())) } else { Err(wrong(&d.t)) } }
        if let Some(s) = of::<Single>(v) { return if self.is(&s.t, t)? { Ok(Held::Simple(s.v.clone(), s.t.clone())) } else { self.hold(i, t, &s.v) } }
        if t.any() { let t = self.guess(v)?; return Ok(Held::Simple(v.clone(), t)) }
        if t.object().is_some() { return Err(format!("Несоответствие типов XDTO: ожидается объект типа {}, а не «{}»", t.shown(), v.text()).into()) }
        let text = self.lexical(i, t, v)?;
        Ok(Held::Simple(self.native(t, &text)?, t.clone()))
    }
    fn free(h: &Held) -> Value { match h { Held::Object(o) => Value::Obj(o.clone()), Held::Simple(v, _) => v.clone(), Held::Nil => Value::Undefined } }
    fn whole(self: &Rc<Self>, h: &Held) -> Value { match h { Held::Simple(v, t) => value(Single { f: self.clone(), t: t.clone(), v: v.clone() }), h => Self::free(h) } }
    fn create(self: &Rc<Self>, t: &Rc<Type>) -> Res<Data> {
        let Some(o) = t.object() else { return Err(format!("{}: для типа значения нужно значение", t.shown()).into()) };
        if o.bare { return Err(format!("Нельзя создать объект абстрактного типа {}", t.shown()).into()) }
        Ok(Data { f: self.clone(), t: t.clone(), slots: Default::default() })
    }

    // ---- reading
    fn read(self: &Rc<Self>, r: &mut Reader, declared: Option<&Rc<Type>>, deep: usize) -> Res<Held> {
        if deep > DEEP { return Err("Чтение XDTO: слишком глубокая вложенность".into()) }
        r.skip_space()?;
        let Node::Start { local, ns, attrs, .. } = r.node() else { return Err("Чтение XDTO: ожидается начало элемента".into()) };
        let mut own: Vec<(String, String, String)> = vec![];
        let (mut said, mut nil) = (None, false);
        for (n, v) in attrs {
            let (p, l) = n.split_once(':').unwrap_or(("", n));
            if n == "xmlns" || p == "xmlns" { continue }
            let u = if p.is_empty() { "" } else { r.space(p).ok_or_else(|| format!("Неизвестный префикс «{p}»"))? };
            match (u, l) { (XSI, "type") => said = Some(v.clone()), (XSI, "nil") => nil = v == "true" || v == "1", (XSI, _) => {} _ => own.push((u.into(), l.into(), v.clone())) }
        }
        let t = match (&said, declared) {
            (Some(s), _) => {
                let (p, l) = s.trim().split_once(':').unwrap_or(("", s.trim()));
                let u = r.space(p).unwrap_or("").to_string();
                let mut t = self.find(&u, l)?;
                if p.is_empty() { for u in [CFG, ENTERPRISE, CORE, crate::xml::KEPT] { if t.is_none() { t = self.find(u, l)? } } }
                let t = t.ok_or_else(|| format!("Тип не найден: {{{u}}}{l}"))?;
                if let Some(d) = declared { if !self.is(&t, d)? { return Err(format!("Несоответствие типов XDTO: ожидается {}, в документе {}", d.shown(), t.shown()).into()) } }
                t
            }
            (None, Some(t)) if !t.any() => t.clone(),
            _ => match self.root(ns, local)? { Some(p) => self.resolve(&p.ty)?, None => match if declared.is_none() { self.find(ns, local)? } else { None } { Some(t) => t, None => self.must(XS, "anyType")? } },
        };
        if nil { r.skip()?; return Ok(Held::Nil) }
        if t.object().is_none() {
            r.read()?;
            // a name keeps its prefix only inside the document
            let mut text = String::new();
            let named = self.ground(&t)? == "QName";
            if named { loop { match r.node() { Node::Text(s) | Node::Space(s) | Node::Data(s) => text += s, Node::End { .. } => break, _ => {} } if let Some((p, n)) = text.trim().split_once(':') { let u = r.space(p).unwrap_or("").to_string(); text = format!("{{{u}}}{n}"); } r.read()?; } r.read()?; } else { text = r.text()? }
            let text = if text.trim().is_empty() && self.ground(&t)? != "string" { return if declared.is_some() && !t.any() { Err(bad(&t, "нет значения")) } else { Ok(Held::Simple(Value::str(&text), t)) } } else { text };
            self.check(&t, &text)?;
            return Ok(Held::Simple(self.native(&t, &text)?, t))
        }
        let o = t.object().expect("checked above");
        if o.bare { return Err(format!("Тип {} абстрактный, в документе нет xsi:type", t.shown()).into()) }
        let d = Data { f: self.clone(), t: t.clone(), slots: Default::default() };
        let string = self.must(XS, "string")?;
        for (u, n, v) in own {
            match d.find(&u, &n, Form::Attribute)? {
                Some(p) => { let at = self.resolve(&p.ty)?; if at.any() { d.add(&p, Held::Simple(Value::str(&v), string.clone())) } else { let named; let v = if self.ground(&at)? == "QName" { let (p, n) = v.trim().split_once(':').unwrap_or(("", &v)); named = format!("{{{}}}{n}", r.space(p).unwrap_or("")); &named } else { &v }; self.check(&at, v)?; d.add(&p, Held::Simple(self.native(&at, v)?, at)) } }
                None if o.open => d.add(&Rc::new(schema::prop(&n, &u, TyRef::Named(XS.into(), "string".into()), 0, 1, Form::Attribute)), Held::Simple(Value::str(&v), string.clone())),
                None => return Err(bad(&t, format!("неизвестный атрибут «{n}»"))),
            }
        }
        r.read()?;
        let (mut text, mut kids) = (String::new(), false);
        loop {
            match r.node() {
                Node::Text(s) | Node::Data(s) => text += s,
                Node::Space(s) => if !text.is_empty() { text += s },
                Node::End { .. } => { r.read()?; break }
                Node::Start { local, ns, .. } => {
                    kids = true;
                    if o.mixed && !text.trim().is_empty() { d.piece(&std::mem::take(&mut text), &string) }
                    let p = match d.find(ns, local, Form::Element)? {
                        Some(p) => p,
                        None if o.open => Rc::new(schema::prop(local, ns, TyRef::Named(XS.into(), "anyType".into()), 0, 1, Form::Element)),
                        None => return Err(bad(&t, format!("неизвестное свойство «{local}»"))),
                    };
                    let pt = self.resolve(&p.ty)?;
                    let h = self.read(r, Some(&pt), deep + 1).map_err(|mut x| { if deep < 5 { x.text = format!("{}\n{}", x.text, p.name) } x })?;
                    if matches!(h, Held::Nil) && !p.nillable && !pt.any() { return Err(bad(&t, format!("свойство «{}» не может быть пустым", p.name))) }
                    if !p.many() && d.count(&p) > 0 { if o.props.iter().any(|x| same(x, &p)) || self.props(&t)?.iter().any(|x| same(x, &p)) { return Err(bad(&t, format!("свойство «{}» повторяется", p.name))) } d.spread(&p) }
                    d.add(&p, h);
                    continue
                }
                Node::Nothing => return Err("Неожиданный конец XML".into()),
                _ => {}
            }
            if !r.read()? { return Err("Неожиданный конец XML".into()) }
        }
        if t.any() && !kids && d.slots.borrow().is_empty() { return Ok(Held::Simple(Value::str(&text), string)) }
        if let Some(p) = self.props(&t)?.iter().find(|p| p.form == Form::Text) { let pt = self.resolve(&p.ty)?; if !text.is_empty() || p.lower > 0 { if pt.any() { d.add(p, Held::Simple(Value::str(&text), string)) } else { self.check(&pt, &text)?; d.add(p, Held::Simple(self.native(&pt, &text)?, pt)) } } }
        else if !text.trim().is_empty() {
            if t.any() && !kids { d.add(&Rc::new(schema::prop("__content", "", TyRef::Named(XS.into(), "string".into()), 0, 1, Form::Text)), Held::Simple(Value::str(&text), string)) }
            else if o.mixed { d.piece(&text, &string) } else { return Err(bad(&t, format!("лишний текст «{}»", text.trim().chars().take(100).collect::<String>()))) }
        }
        d.complete()?;
        Ok(Held::Object(made(d)))
    }

    // ---- writing
    /// Attributes of the element that say its type and the text of a simple value.
    fn write(self: &Rc<Self>, i: &Interp, w: &mut Writer, h: &Held, declared: Option<&Rc<Type>>, name: &str, uri: &str, root: bool, deep: usize) -> Res<()> {
        if deep > DEEP { return Err("Запись XDTO: слишком глубокая вложенность, возможно, объект содержит сам себя".into()) }
        w.start(name, Some(uri));
        if root { w.attr("xmlns:xs", XS)?; w.attr("xmlns:xsi", XSI)?; }
        let mut made = 0;
        let mut prefix = |w: &mut Writer, u: &str| -> Res<String> { made += 1; let p = format!("d{}p{made}", deep + 1); w.attr(&format!("xmlns:{p}"), u)?; Ok(p) };
        let t = match h { Held::Nil => { w.attr("xsi:nil", "true")?; return Ok(w.end()?) } Held::Simple(_, t) => t.clone(), Held::Object(o) => data(o)?.t.clone() };
        if !t.name.is_empty() && t.name != "anyType" && declared.is_none_or(|d| !Rc::ptr_eq(d, &t)) {
            let q = if t.uri == XS { format!("xs:{}", t.name) } else if t.uri == w.default_ns() { t.name.clone() } else { format!("{}:{}", prefix(w, &t.uri)?, t.name) };
            w.attr("xsi:type", &q)?;
        }
        let mut told = |w: &mut Writer, t: &Rc<Type>, v: &Value| -> Res<String> {
            let x = self.lexical(i, t, v)?;
            if self.ground(t)? == "QName" { let (u, n) = split_name(&x); return Ok(if u.is_empty() { n } else if u == XS { format!("xs:{n}") } else { format!("{}:{n}", prefix(w, &u)?) }) }
            Ok(x)
        };
        let o = match h { Held::Simple(v, _) => { let x = told(w, &t, v)?; w.text(&x); return Ok(w.end()?) } Held::Object(o) => data(o)?, Held::Nil => unreachable!() };
        let slots = o.slots.borrow();
        for s in slots.iter() { if let Some(p) = s.prop.as_ref().filter(|p| p.form == Form::Attribute) { if let Some((_, Held::Simple(v, t))) = s.items.first() { let x = told(w, t, v)?; if p.uri.is_empty() { w.attr(&p.name, &x)? } else { made_attr(w, &p.uri, &p.name, &x, deep)? } } } }
        let one = |w: &mut Writer, p: Option<&Rc<Prop>>, h: &Held| -> Res<()> {
            match (p, h) {
                (None, Held::Simple(v, t)) => w.text(&self.lexical(i, t, v)?),
                (Some(p), Held::Simple(v, t)) if p.form == Form::Text => w.text(&self.lexical(i, t, v)?),
                (Some(p), h) => { let t = self.resolve(&p.ty)?; self.write(i, w, h, Some(&t), &p.name, &p.uri, false, deep + 1)? }
                _ => {}
            }
            Ok(())
        };
        let rest = slots.iter().filter(|s| s.prop.as_ref().is_none_or(|p| p.form != Form::Attribute));
        if t.object().is_some_and(|o| o.sequenced || o.mixed || !o.ordered) {
            let mut all: Vec<_> = rest.flat_map(|s| s.items.iter().map(move |x| (x.0, s.prop.as_ref(), &x.1))).collect();
            all.sort_by_key(|x| x.0);
            for (_, p, h) in all { one(w, p, h)? }
        } else {
            let props = self.props(&t)?;
            let mut all: Vec<_> = rest.map(|s| (s.prop.as_ref().and_then(|p| props.iter().position(|x| same(x, p))).unwrap_or(usize::MAX), s)).collect();
            all.sort_by_key(|x| x.0);
            for (_, s) in all { for (_, h) in &s.items { one(w, s.prop.as_ref(), h)? } }
        }
        Ok(w.end()?)
    }
    /// `ЗаписатьXML` of the factory and `ПрочитатьXDTO` of the serializer. `given`: the name and the space of the element.
    fn write_root(self: &Rc<Self>, i: &Interp, w: &mut Writer, v: &Value, given: Option<(&str, Option<String>)>, plain: bool) -> Res<()> {
        let h = if of::<Data>(v).is_some() || of::<Single>(v).is_some() { let any = self.must(XS, "anyType")?; self.hold(i, &any, v)? } else { let t = self.guess(v)?; Held::Simple(v.clone(), t) };
        let t = match &h { Held::Object(o) => { let d = data(o)?; d.check(0)?; d.t.clone() } Held::Simple(_, t) => t.clone(), Held::Nil => return Ok(()) };
        let of_type = |p: &&Rc<Prop>| self.resolve(&p.ty).is_ok_and(|x| Rc::ptr_eq(&x, &t));
        let roots = |u: &str| -> Res<Vec<Rc<Prop>>> { Ok(self.pack(u)?.map(|p| p.props.iter().filter(of_type).cloned().collect()).unwrap_or_default()) };
        let (name, uri, mut known) = match given {
            Some((n, u)) => { let u = u.unwrap_or_else(|| t.uri.clone()); let k = roots(&u)?.iter().any(|p| p.name == n); (n.to_string(), u, k) }
            None => match roots(&t.uri)?.first() { Some(p) => (p.name.clone(), p.uri.clone(), true), None if t.name.is_empty() => (self.pack_of(&t)?.ok_or("Запись XDTO: у анонимного типа нет имени, его нужно указать")?, t.uri.clone(), true), None => (t.name.clone(), t.uri.clone(), false) },
        };
        known |= plain;
        self.write(i, w, &h, known.then_some(&t), &name, &uri, true, 0)
    }
    /// The root property whose type has no name.
    fn pack_of(&self, t: &Rc<Type>) -> Res<Option<String>> { Ok(self.pack(&t.uri)?.and_then(|p| p.props.iter().find(|p| matches!(&p.ty, TyRef::Inline(x) if Rc::ptr_eq(x, t))).map(|p| p.name.clone()))) }
}
fn made_attr(w: &mut Writer, uri: &str, name: &str, x: &str, deep: usize) -> Res<()> { if uri == "http://www.w3.org/XML/1998/namespace" { return Ok(w.attr(&format!("xml:{name}"), x)?) } let p = format!("a{}{}", deep + 1, name.chars().filter(|c| c.is_alphanumeric()).collect::<String>()); w.attr(&format!("xmlns:{p}"), uri)?; Ok(w.attr(&format!("{p}:{name}"), x)?) }
/// `\i` and `\c` of schemas, and `^`, `$` that mean themselves there.
fn pattern(p: &str) -> String {
    let mut o = String::with_capacity(p.len() + 8);
    let (mut c, mut set) = (p.chars().peekable(), false);
    while let Some(x) = c.next() {
        match x {
            '\\' => match c.next() { Some('i') => o += if set { "\\p{L}_:" } else { "[\\p{L}_:]" }, Some('c') => o += if set { "\\p{L}\\p{N}_:.\\-" } else { "[\\p{L}\\p{N}_:.\\-]" }, Some(y) => { o.push('\\'); o.push(y) } None => o += "\\\\" },
            '[' if set => o += "\\[", '[' => { set = true; o.push('['); if c.peek() == Some(&'^') { o.push('^'); c.next(); } }
            ']' => { set = false; o.push(']') }
            '^' | '$' if !set => { o.push('\\'); o.push(x) }
            x => o.push(x),
        }
    }
    o
}

fn data(o: &Rc<Obj>) -> Res<&Data> { crate::extra::of_obj(o).ok_or_else(|| "Нужен ОбъектXDTO".into()) }
impl Data {
    fn find(&self, uri: &str, name: &str, form: Form) -> Res<Option<Rc<Prop>>> {
        let all = self.f.props(&self.t)?;
        let fit = |p: &&Rc<Prop>| p.name == name && p.form == form;
        if let Some(p) = all.iter().find(|p| fit(p) && p.uri == uri) { return Ok(Some(p.clone())) }
        if let Some(p) = self.slots.borrow().iter().filter_map(|s| s.prop.as_ref()).find(|p| fit(p) && p.uri == uri) { return Ok(Some(p.clone())) }
        Ok(all.iter().find(fit).filter(|p| !self.t.object().is_some_and(|o| o.open) || p.uri.is_empty() || uri.is_empty()).cloned())
    }
    /// A property by the name modules use, in lower case.
    fn by(&self, low: &str) -> Res<Option<Rc<Prop>>> {
        if let Some(p) = self.f.props(&self.t)?.iter().find(|p| p.low == low) { return Ok(Some(p.clone())) }
        Ok(self.slots.borrow().iter().filter_map(|s| s.prop.as_ref()).find(|p| p.low == low).cloned())
    }
    fn all(&self) -> Res<Vec<Rc<Prop>>> { let mut v = self.f.props(&self.t)?.to_vec(); for s in self.slots.borrow().iter() { if let Some(p) = &s.prop { if !v.iter().any(|x| same(x, p)) { v.push(p.clone()) } } } Ok(v) }
    fn count(&self, p: &Prop) -> usize { self.slots.borrow().iter().find(|s| s.prop.as_ref().is_some_and(|x| same(x, p))).map_or(0, |s| s.items.len()) }
    fn at(&self, p: &Prop, n: usize) -> Option<Held> { self.slots.borrow().iter().find(|s| s.prop.as_ref().is_some_and(|x| same(x, p))).and_then(|s| s.items.get(n)).map(|x| x.1.clone()) }
    fn items<T>(&self, p: Option<&Rc<Prop>>, f: impl FnOnce(&mut Vec<(u32, Held)>, u32) -> T) -> T {
        let mut s = self.slots.borrow_mut();
        let next = s.iter().flat_map(|s| s.items.last()).map(|x| x.0 + 1).max().unwrap_or(0);
        let k = s.iter().position(|s| match (&s.prop, p) { (None, None) => true, (Some(a), Some(b)) => same(a, b), _ => false }).unwrap_or_else(|| { s.push(Slot { prop: p.cloned(), items: vec![] }); s.len() - 1 });
        f(&mut s[k].items, next)
    }
    fn add(&self, p: &Rc<Prop>, h: Held) { self.items(Some(p), |v, n| v.push((n, h))) }
    fn piece(&self, t: &str, string: &Rc<Type>) { self.items(None, |v, n| v.push((n, Held::Simple(Value::str(t), string.clone())))) }
    /// A property nobody described comes the second time: now it is a list.
    fn spread(&self, p: &Rc<Prop>) { for s in self.slots.borrow_mut().iter_mut() { if let Some(x) = s.prop.as_mut().filter(|x| same(x, p)) { *x = Rc::new(schema::prop(&p.name, &p.uri, p.ty.clone(), 0, -1, p.form)) } } }
    fn put(&self, i: &Interp, p: &Rc<Prop>, v: &Value) -> Res<()> {
        let t = self.f.resolve(&p.ty)?;
        if p.many() {
            let new: Vec<Held> = if let Some(l) = of::<Many>(v) { data(&l.owner)?.held(&l.prop) } else if let Value::Obj(o) = v { if let Obj::Array(a) = &**o { a.borrow().iter().map(|v| self.f.hold(i, &t, v)).collect::<Res<_>>()? } else { return Err(format!("Свойство «{}» — список: значения в него добавляют", p.name).into()) } } else { return Err(format!("Свойство «{}» — список: значения в него добавляют", p.name).into()) };
            self.items(Some(p), |s, n| { s.clear(); s.extend(new.into_iter().enumerate().map(|(k, h)| (n + k as u32, h))) });
            return Ok(())
        }
        if matches!(v, Value::Undefined | Value::Null) { if p.nillable { self.items(Some(p), |s, n| match s.first_mut() { Some(x) => x.1 = Held::Nil, None => s.push((n, Held::Nil)) }) } else { self.items(Some(p), |s, _| s.clear()) } return Ok(()) }
        let h = self.f.hold(i, &t, v).map_err(|mut x| { x.text = format!("Свойство «{}»: {}", p.name, x.text); x })?;
        self.items(Some(p), |s, n| match s.first_mut() { Some(x) => x.1 = h, None => s.push((n, h)) });
        Ok(())
    }
    fn held(&self, p: &Prop) -> Vec<Held> { self.slots.borrow().iter().find(|s| s.prop.as_ref().is_some_and(|x| same(x, p))).map_or(vec![], |s| s.items.iter().map(|x| x.1.clone()).collect()) }
    fn take(&self, me: &Rc<Obj>, p: &Rc<Prop>, whole: bool) -> Res<Value> {
        if p.many() { return Ok(value(Many { owner: me.clone(), prop: p.clone() })) }
        Ok(match self.at(p, 0) { Some(h) => if whole { self.f.whole(&h) } else { Factory::free(&h) }, None => match &p.default { Some(d) => { let t = self.f.resolve(&p.ty)?; if t.any() { Value::str(d) } else { let h = Held::Simple(self.f.native(&t, d)?, t); if whole { self.f.whole(&h) } else { Factory::free(&h) } } } None => Value::Undefined } })
    }
    /// All that must be there is there.
    fn complete(&self) -> Res<()> {
        for p in self.f.props(&self.t)? {
            let n = self.count(p);
            if n < p.lower as usize && p.default.is_none() && p.form != Form::Text { return Err(bad(&self.t, format!("свойство «{}» не установлено (нужно не меньше {}, есть {n})", p.name, p.lower))) }
            if p.upper >= 0 && n > p.upper as usize { return Err(bad(&self.t, format!("свойство «{}»: значений {n}, а можно {}", p.name, p.upper))) }
        }
        Ok(())
    }
    /// `Проверить`: the object with all that is in it.
    fn check(&self, deep: usize) -> Res<()> {
        if deep > DEEP { return Err("Проверка XDTO: слишком глубокая вложенность, возможно, объект содержит сам себя".into()) }
        self.complete()?;
        for s in self.slots.borrow().iter() { for (_, h) in &s.items { match h {
            Held::Object(o) => data(o)?.check(deep + 1)?,
            Held::Simple(v, t) if t.uri != XS => { let x = match v { Value::Str(s) => s.to_string(), Value::Num(n) => crate::db::num_sql(*n), _ => continue }; self.f.check(t, &x).map_err(|mut e| { if let Some(p) = &s.prop { e.text = format!("{}\n{}", e.text, p.name) } e })? }
            _ => {}
        } } }
        Ok(())
    }
    fn wanted(&self, i: &Interp, v: &Value) -> Res<Rc<Prop>> {
        if let Some(p) = of::<Property>(v) { return Ok(p.p.clone()) }
        if let Value::Num(_) = v { return self.all()?.get(idx(v)?).cloned().ok_or_else(|| "Индекс находится за границами массива".into()) }
        let n = i.text(v)?;
        let n = n.trim_start_matches('@');
        self.all()?.iter().find(|p| p.name == n).cloned().map_or_else(|| self.by(&n.to_lowercase()), |p| Ok(Some(p)))?.ok_or_else(|| format!("Свойство «{n}» не найдено в типе {}", self.t.shown()).into())
    }
    /// `a/b[c='v']/d[2]`: the simple part of XPath.
    fn path(&self, i: &Interp, me: &Rc<Obj>, path: &str, whole: bool) -> Res<Value> {
        let mut at = Value::Obj(me.clone());
        let steps: Vec<&str> = { let (mut v, mut from, mut open) = (vec![], 0, false); for (k, c) in path.char_indices() { match c { '[' => open = true, ']' => open = false, '/' if !open => { v.push(&path[from..k]); from = k + 1 } _ => {} } } v.push(&path[from..]); v };
        for (k, s) in steps.iter().enumerate() {
            if s.is_empty() || *s == "." { continue }
            let last = k + 1 == steps.len();
            let first = |v: Value| -> Res<Value> { Ok(match of::<Many>(&v) { Some(l) => l.get(0)?.map_or(Value::Undefined, |h| data(&l.owner).map(|d| d.f.whole(&h)).unwrap_or(Value::Undefined)), None => v }) };
            at = first(at)?;
            let (Some(d), Value::Obj(o)) = (of::<Data>(&at), &at) else { return Ok(Value::Undefined) };
            let (n, tests) = s.split_once('[').map_or((*s, None), |(n, t)| (n, Some(t)));
            let n = n.rsplit(':').next().unwrap_or(n);
            let mut v = d.take(o, &d.wanted(i, &Value::str(n))?, whole)?;
            for t in tests.into_iter().flat_map(|t| t.split('[')) {
                let t = t.trim_end_matches(']').trim();
                let Some(l) = of::<Many>(&v) else { continue };
                let all = data(&l.owner)?.held(&l.prop);
                let f = &data(&l.owner)?.f;
                let one = if let Ok(n) = t.parse::<usize>() { all.get(n.wrapping_sub(1)).cloned() } else {
                    let (a, b) = t.split_once('=').ok_or_else(|| format!("Путь XDTO: условие «{t}» не поддерживается"))?;
                    let b = b.trim().trim_matches(['\'', '"']);
                    let mut one = None;
                    for h in all { let Held::Object(x) = &h else { continue }; let y = data(x)?.path(i, x, a.trim(), false)?; if !matches!(y, Value::Undefined) && (i.text(&y)? == b || i.xml_text(&y).is_ok_and(|y| y == b)) { one = Some(h); break } }
                    one
                };
                v = one.map_or(Value::Undefined, |h| if whole { f.whole(&h) } else { Factory::free(&h) });
            }
            if last { return Ok(v) }
            at = v;
        }
        Ok(at)
    }
}
fn props(f: &Rc<Factory>, all: Vec<Rc<Prop>>, of: Option<Rc<Type>>) -> Value { value(Properties { f: f.clone(), all, of }) }
impl Extra for Data {
    fn kind(&self) -> &'static str { "ОбъектXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, me: &Rc<Obj>, low: &str) -> Res<Option<Value>> { self.by(low)?.map(|p| self.take(me, &p, false)).transpose() }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { let Some(p) = self.by(low)? else { return Ok(false) }; self.put(i, &p, v)?; Ok(true) }
    fn nth(&self, _: &Interp, _: usize) -> Res<Option<Value>> { Err("Итератор для значения не определен".into()) }
    fn call(&self, i: &Interp, me: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "тип" | "type" => self.f.show(&self.t),
            "свойства" | "properties" => props(&self.f, self.all()?, Some(self.t.clone())),
            "получить" | "get" | "получитьxdto" | "getxdto" => { let whole = low.ends_with("xdto"); match need(a, 0)? { Value::Str(s) if s.contains(['/', '[']) => self.path(i, me, s, whole)?, v => self.take(me, &self.wanted(i, v)?, whole)? } }
            "получитьсписок" | "getlist" => value(Many { owner: me.clone(), prop: self.wanted(i, need(a, 0)?)? }),
            "установить" | "set" => { let p = self.wanted(i, need(a, 0)?)?; self.put(i, &p, a.get(1).unwrap_or(&Value::Undefined))?; Value::Undefined }
            "установлено" | "isset" => { let p = self.wanted(i, need(a, 0)?)?; Value::Bool(self.count(&p) > 0) }
            "сбросить" | "unset" => { let p = self.wanted(i, need(a, 0)?)?; self.items(Some(&p), |v, _| v.clear()); Value::Undefined }
            "проверить" | "validate" => { self.check(0)?; Value::Undefined }
            "последовательность" | "sequence" => if self.t.object().is_some_and(|o| o.sequenced || o.mixed) { value(Order { owner: me.clone() }) } else { Value::Undefined },
            "владелец" | "owner" => Value::Undefined,
            // of an open type: the form, the space, the name, the value
            "добавить" | "add" => {
                if !self.t.object().is_some_and(|o| o.open) { return Err(format!("Тип {} закрыт: свойства добавить нельзя", self.t.shown()).into()) }
                let form = match need(a, 0)? { Value::Sys(_, x) if &**x == "Атрибут" => Form::Attribute, Value::Sys(_, x) if &**x == "Текст" => Form::Text, _ => Form::Element };
                let (u, n) = (match given(a, 1) { Some(v) => i.text(v)?, None => String::new() }, i.text(need(a, 2)?)?);
                let p = self.find(&u, &n, form)?.unwrap_or_else(|| Rc::new(schema::prop(&n, &u, TyRef::Named(XS.into(), if form == Form::Element { "anyType" } else { "string" }.into()), 0, 1, form)));
                let h = self.f.hold(i, &self.f.resolve(&p.ty)?, need(a, 3)?)?;
                if !p.many() && self.count(&p) > 0 { self.spread(&p) }
                self.add(&p, h);
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
}
impl Many { fn get(&self, n: usize) -> Res<Option<Held>> { Ok(data(&self.owner)?.at(&self.prop, n)) } }
impl Extra for Many {
    fn kind(&self) -> &'static str { "СписокXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.get(n)?.map(|h| Factory::free(&h))) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let d = data(&self.owner)?;
        Ok(Some(match low { "владеющееобъект" | "владеющийобъект" | "owningobject" => Value::Obj(self.owner.clone()), "владеющеесвойство" | "owningproperty" => value(Property { f: d.f.clone(), p: self.prop.clone(), of: Some(d.t.clone()) }), _ => return Ok(None) }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let d = data(&self.owner)?;
        let hold = |v: &Value| -> Res<Held> { let t = d.f.resolve(&self.prop.ty)?; if matches!(v, Value::Undefined) && self.prop.nillable { return Ok(Held::Nil) } d.f.hold(i, &t, v) };
        let far = || Exc::from("Индекс находится за границами массива");
        let size = d.count(&self.prop);
        let at = |v: &Value| -> Res<usize> { Some(idx(v)?).filter(|k| *k < size).ok_or_else(far) };
        Ok(Some(match low {
            "добавить" | "add" => { let v = need(a, 0)?; d.add(&self.prop, hold(v)?); v.clone() }
            "вставить" | "insert" => { let (k, h) = (idx(need(a, 0)?)?, hold(need(a, 1)?)?); if k > size { return Err(far()) } d.items(Some(&self.prop), |v, n| { let n = v.get(k).map_or(n, |x| x.0); v.insert(k, (n, h)) }); Value::Undefined }
            "удалить" | "delete" => { let k = at(need(a, 0)?)?; d.items(Some(&self.prop), |v, _| v.remove(k)); Value::Undefined }
            "очистить" | "clear" => { d.items(Some(&self.prop), |v, _| v.clear()); Value::Undefined }
            "установить" | "set" => { let (k, h) = (at(need(a, 0)?)?, hold(need(a, 1)?)?); d.items(Some(&self.prop), |v, _| v[k].1 = h); Value::Undefined }
            "получитьxdto" | "getxdto" => { let k = at(need(a, 0)?)?; d.f.whole(&self.get(k)?.ok_or_else(far)?) }
            _ => return of_list(i, self, size, low, a),
        }))
    }
}
impl Order { fn all(&self) -> Res<Vec<(u32, Option<Rc<Prop>>, Held)>> { let d = data(&self.owner)?; let mut v: Vec<_> = d.slots.borrow().iter().filter(|s| s.prop.as_ref().is_none_or(|p| p.form != Form::Attribute)).flat_map(|s| s.items.iter().map(|x| (x.0, s.prop.clone(), x.1.clone())).collect::<Vec<_>>()).collect(); v.sort_by_key(|x| x.0); Ok(v) } }
impl Extra for Order {
    fn kind(&self) -> &'static str { "ПоследовательностьXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let d = data(&self.owner)?;
        let v = self.all()?;
        let at = |k: usize| -> Res<&(u32, Option<Rc<Prop>>, Held)> { v.get(idx(need(a, k)?)?).ok_or_else(|| "Индекс находится за границами массива".into()) };
        Ok(Some(match low {
            "количество" | "count" => Value::int(v.len() as i64),
            "получитьзначение" | "getvalue" => Factory::free(&at(0)?.2), "получитьзначениеxdto" | "getxdtovalue" => d.f.whole(&at(0)?.2),
            "получитьсвойство" | "getproperty" => at(0)?.1.as_ref().map_or(Value::Undefined, |p| value(Property { f: d.f.clone(), p: p.clone(), of: Some(d.t.clone()) })),
            "получитьтекст" | "gettext" => { let x = at(0)?; if x.1.is_none() { Factory::free(&x.2) } else { Value::Undefined } }
            "добавить" | "add" => {
                match a { [t] => { let t = i.text(t)?; d.piece(&t, &d.f.must(XS, "string")?) } _ => { let p = d.wanted(i, need(a, 0)?)?; let h = d.f.hold(i, &d.f.resolve(&p.ty)?, need(a, 1)?)?; d.add(&p, h) } }
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
}
impl Extra for Single {
    fn kind(&self) -> &'static str { "ЗначениеXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, i: &Interp) -> Res<Option<String>> { self.f.lexical(i, &self.t, &self.v).map(Some) }
    fn get(&self, i: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(Some(match low { "значение" | "value" => self.v.clone(), "лексическоезначение" | "lexicalvalue" => Value::str(&self.f.lexical(i, &self.t, &self.v)?), "список" | "list" => Value::Undefined, _ => return Ok(None) })) }
    fn call(&self, _: &Interp, _: &Rc<Obj>, low: &str, _: &mut [Value]) -> Res<Option<Value>> { Ok(match low { "тип" | "type" => Some(self.f.show(&self.t)), _ => None }) }
}
impl Kind_ {
    fn facets(&self) -> Vec<Value> { let mut v = vec![]; if let Def::Value(s) = &self.t.def { for (n, x) in &s.facets { v.push(value(Facet(n, x.clone()))) } } v }
}
impl Extra for Kind_ {
    fn kind(&self) -> &'static str { if self.t.object().is_some() { "ТипОбъектаXDTO" } else { "ТипЗначенияXDTO" } }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(format!("{{{}}}{}", self.t.uri, self.t.name))) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let yes = |f: fn(&schema::Object) -> bool| self.t.object().map(|o| Value::Bool(f(o)));
        Ok(Some(match low {
            "имя" | "name" => Value::str(&self.t.name), "uriпространстваимен" | "namespaceuri" => Value::str(&self.t.uri),
            "базовыйтип" | "basetype" => match self.f.base(&self.t)? { Some(b) => self.f.show(&b), None if self.t.any() && self.t.object().is_some() => Value::Undefined, None => self.f.show(&self.f.must(XS, "anyType")?) },
            "свойства" | "properties" if self.t.object().is_some() => props(&self.f, self.f.props(&self.t)?.to_vec(), Some(self.t.clone())),
            "абстрактный" | "abstract" => return Ok(yes(|o| o.bare)), "открытый" | "open" => return Ok(yes(|o| o.open)), "упорядоченный" | "ordered" => return Ok(yes(|o| o.ordered)), "последовательный" | "sequenced" => return Ok(yes(|o| o.sequenced)), "смешанный" | "mixed" => return Ok(yes(|o| o.mixed)),
            low => {
                let Def::Value(s) = &self.t.def else { return Ok(None) };
                match low {
                    "фасеты" | "facets" => { let v = self.facets(); if v.is_empty() { Value::Undefined } else { value(Facets(v)) } }
                    "вариант" | "variety" => Value::Sys("ВариантПростогоТипаXS".into(), if s.item.is_some() { "Список" } else if s.union.is_empty() { "Атомарная" } else { "Объединение" }.into()),
                    "типыобъединения" | "membertypes" | "типычленовобъединения" => value(List("КоллекцияТиповЗначенийXDTO", s.union.iter().map(|t| Ok(self.f.show(&self.f.resolve(t)?))).collect::<Res<_>>()?)),
                    "типэлементасписка" | "listitemtype" => match &s.item { Some(t) => self.f.show(&self.f.resolve(t)?), None => Value::Undefined },
                    _ => return Ok(None),
                }
            }
        }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            // whether the argument is made of this type
            "этопотомок" | "isdescendant" => { let t = of::<Kind_>(need(a, 0)?).ok_or("ЭтоПотомок: нужен тип XDTO")?; Value::Bool(!Rc::ptr_eq(&t.t, &self.t) && self.f.is(&t.t, &self.t)?) }
            "проверить" | "validate" => {
                let v = need(a, 0)?;
                if let Some(d) = of::<Data>(v) { if !self.f.is(&d.t, &self.t)? { return Err(format!("Несоответствие типов XDTO: ожидается {}, передано {}", self.t.shown(), d.t.shown()).into()) } d.check(0)? }
                else if self.t.object().is_some() { return Err(bad(&self.t, "ожидается объект")) }
                else { let v = of::<Single>(v).map_or(v, |s| &s.v); self.f.check(&self.t, &self.f.lexical(i, &self.t, v)?)? }
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
}
/// Facets of a type: all of them, or those of one kind by its name.
struct Facets(Vec<Value>);
impl Extra for Facets {
    fn kind(&self) -> &'static str { "КоллекцияФасетовXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.0.get(n).cloned()) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let many = match low { "перечисления" | "enumerations" => "enumeration", "образцы" | "patterns" => "pattern", _ => "" };
        if !many.is_empty() { return Ok(Some(value(Facets(self.0.iter().filter(|x| of::<Facet>(x).is_some_and(|f| f.0 == many)).cloned().collect())))) }
        let Some(k) = FACETS.iter().find(|f| f.1.to_lowercase() == low || f.2 == low) else { return Ok(None) };
        Ok(Some(self.0.iter().find(|x| of::<Facet>(x).is_some_and(|f| f.0 == k.0)).cloned().unwrap_or(Value::Undefined)))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { of_list(i, self, self.0.len(), low, a) }
}
impl Extra for Facet {
    fn kind(&self) -> &'static str { "ФасетXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "вид" | "type" => FACETS.iter().find(|f| f.0 == self.0).map(|f| Value::Sys("ВидФасетаXDTO".into(), f.1.into())), "значение" | "value" => Some(Value::str(&self.1)), _ => None }) }
}
impl Extra for Property {
    fn kind(&self) -> &'static str { "СвойствоXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(format!("{{{}}}{}", self.p.uri, self.p.name))) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let p = &self.p;
        Ok(Some(match low {
            "имя" | "name" | "локальноеимя" | "localname" => Value::str(&p.name), "uriпространстваимен" | "namespaceuri" => Value::str(&p.uri),
            "тип" | "type" => self.f.show(&self.f.resolve(&p.ty)?), "типвладелец" | "ownertype" => self.of.as_ref().map_or(Value::Undefined, |t| self.f.show(t)),
            "нижняяграница" | "lowerbound" => Value::int(p.lower as i64), "верхняяграница" | "upperbound" => Value::int(p.upper as i64), "возможнопустое" | "nillable" => Value::Bool(p.nillable), "фиксированное" | "fixed" => Value::Bool(p.fixed),
            "форма" | "form" => Value::Sys("ФормаXML".into(), match p.form { Form::Element => "Элемент", Form::Attribute => "Атрибут", Form::Text => "Текст" }.into()),
            "значениепоумолчанию" | "defaultvalue" | "поумолчанию" | "default" => match &p.default { Some(d) => { let t = self.f.resolve(&p.ty)?; let v = self.f.native(&t, d)?; value(Single { f: self.f.clone(), t, v }) } None => Value::Undefined },
            _ => return Ok(None),
        }))
    }
}
impl Properties { fn one(&self, p: &Rc<Prop>) -> Value { value(Property { f: self.f.clone(), p: p.clone(), of: self.of.clone() }) } }
impl Extra for Properties {
    fn kind(&self) -> &'static str { "КоллекцияСвойствXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.all.get(n).map(|p| self.one(p))) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(self.all.iter().find(|p| p.low == low).map(|p| self.one(p))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if matches!(low, "получить" | "get") { if let Value::Str(n) = need(a, 0)? { return Ok(Some(self.all.iter().find(|p| p.name == **n).map_or(Value::Undefined, |p| self.one(p)))) } }
        of_list(i, self, self.all.len(), low, a)
    }
}
impl Extra for Package {
    fn kind(&self) -> &'static str { "ПакетXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.f.pack(&self.uri)?.and_then(|p| p.types.get(n).cloned()).map(|t| self.f.show(&t))) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let p = self.f.pack(&self.uri)?;
        Ok(Some(match low {
            "uriпространстваимен" | "namespaceuri" => Value::str(&self.uri), "корневыесвойства" | "rootproperties" => props(&self.f, p.map(|p| p.props.clone()).unwrap_or_default(), None),
            "зависимости" | "dependencies" => value(List("КоллекцияПакетовXDTO", p.map(|p| p.needs.iter().map(|u| value(Package { f: self.f.clone(), uri: u.clone() })).collect()).unwrap_or_default())),
            _ => return Ok(None),
        }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let p = self.f.pack(&self.uri)?;
        if matches!(low, "получить" | "get") { if let Value::Str(n) = need(a, 0)? { return Ok(Some(p.and_then(|p| p.find(n)).map_or(Value::Undefined, |t| self.f.show(&t)))) } }
        of_list(i, self, p.map_or(0, |p| p.types.len()), low, a)
    }
}
impl Extra for Packages {
    fn kind(&self) -> &'static str { "КоллекцияПакетовXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.0.uris().get(n).map(|u| value(Package { f: self.0.clone(), uri: u.clone() }))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if matches!(low, "получить" | "get") { if let Value::Str(u) = need(a, 0)? { return Ok(Some(if self.0.pack(u)?.is_some() { value(Package { f: self.0.clone(), uri: u.to_string() }) } else { Value::Undefined })) } }
        of_list(i, self, self.0.uris().len(), low, a)
    }
}
impl Maker {
    /// A type by its space and its name, by `ТипДанныхXML` or by `РасширенноеИмяXML`.
    fn ty(&self, i: &Interp, a: &[Value]) -> Res<Option<Rc<Type>>> {
        let (u, n) = match need(a, 0)? {
            Value::Sys(k, x) if &**k == "ТипДанныхXML" => x.split_once(' ').map(|(n, u)| (u.to_string(), n.to_string())).unwrap_or_default(), Value::Sys(k, x) if &**k == NAME => split_name(x),
            u => (i.text(u)?, i.text(need(a, 1)?)?),
        };
        Ok(self.0.find(&u, &n)?)
    }
}
fn is_type(v: Option<&Value>) -> Option<Rc<Type>> { v.and_then(of::<Kind_>).map(|k| k.t.clone()) }
impl Extra for Maker {
    fn kind(&self) -> &'static str { "ФабрикаXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(matches!(low, "пакеты" | "packages").then(|| value(Packages(self.0.clone())))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let f = &self.0;
        Ok(Some(match low {
            "тип" | "type" => self.ty(i, a)?.map_or(Value::Undefined, |t| f.show(&t)),
            "создать" | "create" => {
                let t = is_type(a.first()).ok_or("ФабрикаXDTO.Создать: первый параметр должен быть типом XDTO; возможно, тип не найден")?;
                match given(a, 1) { None => value(f.create(&t)?), Some(v) if t.object().is_none() => { let x = f.lexical(i, &t, of::<Single>(v).map_or(v, |s| &s.v))?; f.check(&t, &x)?; value(Single { f: f.clone(), v: f.native(&t, &x)?, t }) } Some(_) => return Err("ФабрикаXDTO.Создать: значение можно указать только для типа значения".into()) }
            }
            "привести" | "cast" => { let t = is_type(a.get(1)).ok_or("ФабрикаXDTO.Привести: нужен тип XDTO")?; f.whole(&f.hold(i, &t, need(a, 0)?)?) }
            "прочитатьxml" | "readxml" => {
                let Value::Obj(r) = need(a, 0)? else { return Err("ФабрикаXDTO.ПрочитатьXML: нужно ЧтениеXML".into()) };
                let t = match given(a, 1) { None => None, Some(v) if of::<Kind_>(v).is_some() => is_type(Some(v)), Some(_) => self.ty(i, &a[1..])? };
                let mut r = crate::xml::reader(r)?.borrow_mut();
                f.whole(&f.read(&mut r, t.as_ref(), 0)?)
            }
            "записатьxml" | "writexml" => {
                let Value::Obj(w) = need(a, 0)? else { return Err("ФабрикаXDTO.ЗаписатьXML: нужна ЗаписьXML".into()) };
                let name = match given(a, 2) { Some(Value::Str(n)) if !n.is_empty() => Some(n.to_string()), _ => None };
                let uri = given(a, 3).filter(|v| matches!(v, Value::Str(_))).map(|v| i.text(v)).transpose()?;
                let mut w = crate::xml::writer(w)?.borrow_mut();
                if !w.ready { return Err("Запись XML не открыта".into()) }
                f.write_root(i, &mut w, need(a, 1)?, name.as_deref().map(|n| (n, uri)), a.iter().any(|v| matches!(v, Value::Sys(t, x) if &**t == "НазначениеТипаXML" && &**x == "Неявное")))?;
                Value::Undefined
            }
            "экспортсхемыxml" | "exportxmlschema" | "экспортмоделиxdto" | "exportxdtomodel" => return Err("Экспорт схемы и модели XDTO не поддерживается".into()),
            _ => return Ok(None),
        }))
    }
}
impl Extra for Serial {
    fn kind(&self) -> &'static str { "СериализаторXDTO" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(matches!(low, "фабрика" | "factory").then(|| value(Maker(self.0.clone())))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { match i.xdto_serial(&self.0, low, a)? { None => i.xdto_call(low, a), v => Ok(v) } }
}
fn factory(v: &Value) -> Option<Rc<Factory>> { of::<Maker>(v).map(|m| m.0.clone()) }

/// `Новый СериализаторXDTO(Фабрика)`, `Новый РасширенноеИмяXML(Пространство, Имя)`
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "сериализаторxdto" | "xdtoserializer" => value(Serial(match given(a, 0) { Some(v) => factory(v).ok_or("Новый СериализаторXDTO: нужна ФабрикаXDTO")?, None => i.xdto_factory() })),
        "расширенноеимяxml" | "xmlexpandedname" => Value::Sys(NAME.into(), format!("{{{}}}{}", i.text(need(a, 0)?)?, i.text(need(a, 1)?)?).into()),
        "фабрикаxdto" | "xdtofactory" if a.is_empty() => value(Maker(Factory::new(i.cfg.clone(), vec![]))),
        _ => return Ok(None),
    }))
}
/// `ЛокальноеИмя`, `URIПространстваИмен` of a `РасширенноеИмяXML`.
pub(crate) fn name_part(both: &str, low: &str) -> Option<Value> { let (u, n) = split_name(both); Some(Value::str(match low { "локальноеимя" | "localname" => &n, "uriпространстваимен" | "namespaceuri" => &u, _ => return None })) }
impl Interp {
    fn xdto_factory(&self) -> Rc<Factory> { self.xdto.borrow_mut().get_or_insert_with(|| Factory::new(self.cfg.clone(), vec![])).clone() }
    /// `ФабрикаXDTO` of the configuration.
    pub(crate) fn xdto_root(&self) -> Value { value(Maker(self.xdto_factory())) }
    /// `СоздатьФабрикуXDTO`: schemas in files; parts of one namespace come together.
    pub(crate) fn xdto_made(&self, a: &[Value]) -> Res {
        let mut files = vec![];
        match need(a, 0)? { Value::Obj(o) if matches!(**o, Obj::Array(_)) => { let Obj::Array(v) = &**o else { unreachable!() }; for v in v.borrow().iter() { files.push(self.text(v)?) } } v => files.push(self.text(v)?) }
        let mut packs = vec![];
        for p in files { crate::allow::read(&p)?; let b = std::fs::read(&p).map_err(|x| format!("{p}: {x}"))?; packs.push(schema::of_schema(crate::files::decode(&b, crate::files::Code::Utf8).trim_start_matches('\u{feff}')).map_err(|x| format!("{p}: {x}"))?) }
        Ok(value(Maker(Factory::new(self.cfg.clone(), schema::joined(packs)))))
    }
    /// `ЗаписатьXDTO` and `ПрочитатьXDTO`: through the XML of the value.
    pub(crate) fn xdto_serial(&self, f: &Rc<Factory>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let w = Rc::new(Obj::XmlWriter(Box::new(RefCell::new(Writer::of_text()))));
        let text = || -> Res<String> { let v = crate::xml::writer(&w)?.borrow_mut().close()?; self.text(&v) };
        Ok(Some(match low {
            "записатьxdto" | "writexdto" => {
                let v = need(a, 0)?;
                if matches!(v, Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Date(_)) || matches!(v, Value::Sys(k, _) if &**k == NAME || &**k == "УникальныйИдентификатор") || matches!(v, Value::Obj(o) if matches!(**o, Obj::Bytes(_))) { let t = f.guess(v)?; return Ok(Some(f.whole(&Held::Simple(v.clone(), t)))) }
                if of::<Data>(v).is_some() || of::<Single>(v).is_some() { return Ok(Some(v.clone())) }
                self.write_xml(&w, v)?;
                f.whole(&f.read(&mut Reader::open(&text()?), None, 0)?)
            }
            "прочитатьxdto" | "readxdto" => {
                let v = need(a, 0)?;
                if let Some(s) = of::<Single>(v) { if s.t.uri != CFG && s.t.uri != ENTERPRISE && !(s.t.uri == CORE && s.t.name != "UUID") { return Ok(Some(s.v.clone())) } }
                if of::<Data>(v).is_none() && of::<Single>(v).is_none() { return Ok(Some(v.clone())) }
                let t = of::<Data>(v).map_or_else(|| of::<Single>(v).map(|s| s.t.clone()), |d| Some(d.t.clone())).ok_or("Нужен ОбъектXDTO")?;
                f.write_root(self, &mut crate::xml::writer(&w)?.borrow_mut(), v, Some((&t.name, Some(t.uri.clone()))), true)?;
                self.read_xml(&Rc::new(Obj::XmlReader(Box::new(RefCell::new(Reader::open(&text()?))))))?
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn xdto_ours(&self, low: &str, a: &[Value]) -> Res<Option<Value>> { if !low.ends_with("xdto") { return Ok(if matches!(low, "фабрика" | "factory") { Some(self.xdto_root()) } else { None }) } self.xdto_serial(&self.xdto_factory(), low, a) }
}
/// `ЧтениеXML.КонтекстПространствИмен`: prefixes known where the reader stood.
struct Around(Vec<(String, String)>);
pub(crate) fn around(r: &Reader) -> Value { value(Around(r.known())) }
impl Extra for Around {
    fn kind(&self) -> &'static str { "КонтекстПространствИменXML" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(Some(match low { "пространствоименпоумолчанию" | "defaultnamespace" => Value::str(self.0.iter().find(|x| x.0.is_empty()).map_or("", |x| &x.1)), "глубина" | "depth" => Value::int(0), _ => return Ok(None) })) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let list = |v: Vec<&str>| Value::obj(Obj::Array(RefCell::new(v.into_iter().map(Value::str).collect())));
        Ok(Some(match low {
            "uriпространствимен" | "namespaceuris" => { let mut v: Vec<&str> = self.0.iter().map(|x| x.1.as_str()).collect(); v.sort(); v.dedup(); list(v) }
            "префиксы" | "prefixes" => { let u = i.text(need(a, 0)?)?; list(self.0.iter().filter(|x| x.1 == u).map(|x| x.0.as_str()).collect()) }
            "найтиuriпространстваимен" | "lookupnamespaceuri" => { let p = i.text(need(a, 0)?)?; self.0.iter().find(|x| x.0 == p).map_or(Value::Undefined, |x| Value::str(&x.1)) }
            "найтипрефикс" | "lookupprefix" => { let u = i.text(need(a, 0)?)?; self.0.iter().find(|x| x.1 == u).map_or(Value::Undefined, |x| Value::str(&x.0)) }
            "соответствияпространствимен" | "namespacemappings" => { let mut m = crate::objects::MapObj::default(); for (p, u) in &self.0 { crate::interp::map_put(&mut m, Value::str(p), Value::str(u)) } Value::obj(Obj::Map(RefCell::new(m))) }
            _ => return Ok(None),
        }))
    }
}
