//! Types of `ФабрикаXDTO`: packages of a configuration, the types of XML itself, those of the platform and of objects of the configuration, and schemas in files (`СоздатьФабрикуXDTO`).
//! A package of a configuration is an XML text of its own kind and may be large, so it is read when somebody first asks for its namespace.
use crate::dom::{self, Kind, Tree};
use crate::meta::{Config, Field, Ty};
use crate::objects::Obj;
use crate::xml::{Reader, CFG, CORE, ENTERPRISE, XS};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

type R<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Element, Attribute, Text }
#[derive(Clone)]
pub enum TyRef { Named(String, String), Inline(Rc<Type>), /** The type of a property at the root of a package. */ Root(String, String) }
pub struct Prop { pub name: String, pub low: String, pub uri: String, pub ty: TyRef, pub lower: u32, /** -1: any number. */ pub upper: i32, pub nillable: bool, pub form: Form, pub fixed: bool, pub default: Option<String> }
impl Prop { pub fn many(&self) -> bool { self.upper != 1 } }
pub struct Object { pub open: bool, pub bare: bool, pub mixed: bool, pub ordered: bool, pub sequenced: bool, pub props: Vec<Rc<Prop>> }
#[derive(Default)]
pub struct Simple { pub union: Vec<TyRef>, pub item: Option<TyRef>, pub facets: Vec<(&'static str, String)> }
pub enum Def { Object(Object), Value(Simple) }
pub struct Type { pub uri: String, pub name: String, pub base: Option<(String, String)>, pub def: Def, all: OnceCell<Vec<Rc<Prop>>> }
impl Type {
    fn new(uri: &str, name: &str, base: Option<(String, String)>, def: Def) -> Type { Type { uri: uri.into(), name: name.into(), base, def, all: OnceCell::new() } }
    pub fn object(&self) -> Option<&Object> { if let Def::Object(o) = &self.def { Some(o) } else { None } }
    pub fn any(&self) -> bool { self.uri == XS && matches!(self.name.as_str(), "anyType" | "anySimpleType") }
    /// As errors name it.
    pub fn shown(&self) -> String { if self.name.is_empty() { "анонимный тип".into() } else { format!("{{{}}}{}", self.uri, self.name) } }
}
pub struct Pack { pub uri: String, pub types: Vec<Rc<Type>>, by: HashMap<String, usize>, pub props: Vec<Rc<Prop>>, pub needs: Vec<String> }
impl Pack { pub fn find(&self, name: &str) -> Option<Rc<Type>> { self.by.get(name).map(|k| self.types[*k].clone()) } }

/// Names of facets in a package; in XSD they are alike.
pub const FACETS: &[(&str, &str, &str)] = &[
    ("length", "Длина", "length"), ("minLength", "МинДлина", "minlength"), ("maxLength", "МаксДлина", "maxlength"), ("totalDigits", "РазрядовВсего", "totaldigits"), ("fractionDigits", "РазрядовДробнойЧасти", "fractiondigits"),
    ("minInclusive", "МинВключающее", "mininclusive"), ("maxInclusive", "МаксВключающее", "maxinclusive"), ("minExclusive", "МинИсключающее", "minexclusive"), ("maxExclusive", "МаксИсключающее", "maxexclusive"), ("whiteSpace", "ПробельныеСимволы", "whitespace"), ("enumeration", "Перечисление", "enumeration"), ("pattern", "Образец", "pattern"),
];
/// Simple types of XML and what each is made of.
const SIMPLE: &str = "anySimpleType: string:anySimpleType normalizedString:string token:normalizedString language:token Name:token NMTOKEN:token NCName:Name ID:NCName IDREF:NCName ENTITY:NCName IDREFS:anySimpleType NMTOKENS:anySimpleType ENTITIES:anySimpleType decimal:anySimpleType integer:decimal nonPositiveInteger:integer negativeInteger:nonPositiveInteger long:integer int:long short:int byte:short nonNegativeInteger:integer unsignedLong:nonNegativeInteger unsignedInt:unsignedLong unsignedShort:unsignedInt unsignedByte:unsignedShort positiveInteger:nonNegativeInteger float:anySimpleType double:anySimpleType boolean:anySimpleType dateTime:anySimpleType date:anySimpleType time:anySimpleType duration:anySimpleType gYear:anySimpleType gYearMonth:anySimpleType gMonth:anySimpleType gMonthDay:anySimpleType gDay:anySimpleType base64Binary:anySimpleType hexBinary:anySimpleType anyURI:anySimpleType QName:anySimpleType NOTATION:anySimpleType";
/// Limits of whole numbers.
const LIMITS: &str = "nonPositiveInteger::0 negativeInteger::-1 long:-9223372036854775808:9223372036854775807 int:-2147483648:2147483647 short:-32768:32767 byte:-128:127 nonNegativeInteger:0: unsignedLong:0:18446744073709551615 unsignedInt:0:4294967295 unsignedShort:0:65535 unsignedByte:0:255 positiveInteger:1:";
/// The collections of the platform in the language of its packages, as `xml.rs` writes them.
const CORE_PACK: &str = r#"<package xmlns="http://v8.1c.ru/8.1/xdto" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:c="http://v8.1c.ru/8.1/data/core" targetNamespace="http://v8.1c.ru/8.1/data/core">
<valueType name="UUID" base="xs:string"/><valueType name="Type" base="xs:string"/><valueType name="Null" base="xs:string"/><valueType name="Undefined" base="xs:string"/><valueType name="ValueStorage" base="xs:base64Binary"/>
<objectType name="Array"><property name="Value" type="xs:anyType" lowerBound="0" upperBound="-1" nillable="true"/></objectType><objectType name="FixedArray"><property name="Value" type="xs:anyType" lowerBound="0" upperBound="-1" nillable="true"/></objectType>
<objectType name="Structure"><property name="Property" type="c:KeyValue" lowerBound="0" upperBound="-1"/></objectType><objectType name="FixedStructure"><property name="Property" type="c:KeyValue" lowerBound="0" upperBound="-1"/></objectType>
<objectType name="KeyValue"><property name="name" type="xs:string" form="Attribute"/><property name="Value" type="xs:anyType" lowerBound="0" nillable="true"/></objectType>
<objectType name="Map"><property name="pair" type="c:MapPair" lowerBound="0" upperBound="-1"/></objectType><objectType name="FixedMap"><property name="pair" type="c:MapPair" lowerBound="0" upperBound="-1"/></objectType>
<objectType name="MapPair"><property name="Key" type="xs:anyType" lowerBound="0" nillable="true"/><property name="Value" type="xs:anyType" lowerBound="0" nillable="true"/></objectType>
<objectType name="TypeDescription" sequenced="true"><property name="Type" type="xs:string" lowerBound="0" upperBound="-1"/><property name="TypeSet" type="xs:string" lowerBound="0" upperBound="-1"/><property name="NumberQualifiers" type="c:NumberQualifiers" lowerBound="0"/><property name="StringQualifiers" type="c:StringQualifiers" lowerBound="0"/><property name="DateQualifiers" type="c:DateQualifiers" lowerBound="0"/><property name="BinaryDataQualifiers" type="c:BinaryDataQualifiers" lowerBound="0"/></objectType>
<objectType name="NumberQualifiers"><property name="Digits" type="xs:decimal" lowerBound="0"/><property name="FractionDigits" type="xs:decimal" lowerBound="0"/><property name="AllowedSign" type="xs:string" lowerBound="0"/></objectType>
<objectType name="StringQualifiers"><property name="Length" type="xs:decimal" lowerBound="0"/><property name="AllowedLength" type="xs:string" lowerBound="0"/></objectType><objectType name="DateQualifiers"><property name="DateFractions" type="xs:string" lowerBound="0"/></objectType>
<objectType name="BinaryDataQualifiers"><property name="Length" type="xs:decimal" lowerBound="0"/><property name="AllowedLength" type="xs:string" lowerBound="0"/></objectType>
<objectType name="ValueTable"><property name="column" type="c:ValueTableColumn" lowerBound="0" upperBound="-1"/><property name="index" type="c:ValueTableIndex" lowerBound="0" upperBound="-1"/><property name="row" type="c:ValueTableRow" lowerBound="0" upperBound="-1"/></objectType>
<objectType name="ValueTableColumn"><property name="Name" type="xs:string" lowerBound="0"/><property name="ValueType" type="c:TypeDescription" lowerBound="0"/><property name="Title" type="xs:string" lowerBound="0"/><property name="Width" type="xs:decimal" lowerBound="0"/></objectType>
<objectType name="ValueTableIndex"><property name="column" type="xs:string" lowerBound="0" upperBound="-1"/></objectType><objectType name="ValueTableRow"><property name="Value" type="xs:anyType" lowerBound="0" upperBound="-1" nillable="true"/></objectType>
<objectType name="ValueListType"><property name="valueType" type="c:TypeDescription" lowerBound="0"/><property name="item" type="c:ValueListItemType" lowerBound="0" upperBound="-1"/></objectType>
<objectType name="ValueListItemType"><property name="value" type="xs:anyType" lowerBound="0" nillable="true"/><property name="presentation" type="xs:string" lowerBound="0"/><property name="checkState" type="xs:decimal" lowerBound="0"/></objectType>
</package>"#;

pub struct Factory {
    cfg: Arc<Config>,
    /// Namespaces of packages of the configuration and where they lie; own ones are made from schemas.
    places: OnceCell<Vec<(String, PathBuf)>>, own: Vec<Rc<Pack>>,
    packs: RefCell<HashMap<String, Option<Rc<Pack>>>>, made: RefCell<HashMap<(String, String), Option<Rc<Type>>>>,
    /// Objects of the language for types: one for each, so that they are equal.
    pub(crate) shown: RefCell<HashMap<usize, Rc<Obj>>>,
}
fn named(uri: &str, name: &str) -> TyRef { TyRef::Named(uri.into(), name.into()) }
impl Factory {
    pub fn new(cfg: Arc<Config>, own: Vec<Pack>) -> Rc<Factory> { Rc::new(Factory { cfg, places: OnceCell::new(), own: own.into_iter().map(Rc::new).collect(), packs: Default::default(), made: Default::default(), shown: Default::default() }) }
    fn places(&self) -> &[(String, PathBuf)] {
        self.places.get_or_init(|| {
            let dir = self.cfg.root.join("XDTOPackages");
            let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).filter_map(|p| {
                let t = std::fs::read_to_string(&p).ok()?;
                let u = t.split_once("<Namespace>")?.1.split_once("</Namespace>")?.0;
                Some((crate::html::plain(u), p.with_extension("").join("Ext")))
            }).collect();
            v.sort();
            v
        })
    }
    /// Namespaces of all packages.
    pub fn uris(&self) -> Vec<String> { self.own.iter().map(|p| p.uri.clone()).chain(self.places().iter().map(|p| p.0.clone())).chain([XS.to_string(), CORE.into()]).collect() }
    pub fn pack(&self, uri: &str) -> R<Option<Rc<Pack>>> {
        if let Some(p) = self.own.iter().find(|p| p.uri == uri) { return Ok(Some(p.clone())) }
        if let Some(p) = self.packs.borrow().get(uri) { return Ok(p.clone()) }
        let p = match uri {
            XS => Some(simple()), CORE => Some(package(CORE_PACK)?),
            _ => match self.places().iter().find(|p| p.0 == uri) {
                None => None,
                Some((_, d)) => { let f = ["Package.bin", "Package.xdto"].iter().map(|n| d.join(n)).find(|p| p.exists()).ok_or_else(|| format!("Нет текста пакета XDTO «{uri}»"))?; Some(package(&read(&f)?).map_err(|x| format!("Пакет XDTO «{uri}»: {x}"))?) }
            },
        }.map(Rc::new);
        self.packs.borrow_mut().insert(uri.into(), p.clone());
        Ok(p)
    }
    pub fn find(&self, uri: &str, name: &str) -> R<Option<Rc<Type>>> {
        if let Some(p) = self.pack(uri)? { return Ok(p.find(name)) }
        let key = (uri.to_string(), name.to_string());
        if let Some(t) = self.made.borrow().get(&key) { return Ok(t.clone()) }
        let t = match uri { CFG => self.of_config(name), ENTERPRISE => self.of_platform(name), crate::xml::KEPT if name == "Kept" => Some(Type::new(uri, name, Some((XS.into(), "string".into())), Def::Value(Simple::default()))), _ => None }.map(Rc::new);
        self.made.borrow_mut().insert(key, t.clone());
        Ok(t)
    }
    pub fn must(&self, uri: &str, name: &str) -> R<Rc<Type>> { self.find(uri, name)?.ok_or_else(|| format!("Тип не найден: {{{uri}}}{name}")) }
    pub fn resolve(&self, t: &TyRef) -> R<Rc<Type>> { match t { TyRef::Inline(t) => Ok(t.clone()), TyRef::Named(u, n) => self.must(u, n), TyRef::Root(u, n) => { let p = self.root(u, n)?.ok_or_else(|| format!("Свойство не найдено: {{{u}}}{n}"))?; self.resolve(&p.ty) } } }
    /// A property at the root of a package: what a document may begin with.
    pub fn root(&self, uri: &str, name: &str) -> R<Option<Rc<Prop>>> { Ok(self.pack(uri)?.and_then(|p| p.props.iter().find(|p| p.name == name).cloned())) }
    pub fn base(&self, t: &Type) -> R<Option<Rc<Type>>> { t.base.as_ref().map(|(u, n)| self.must(u, n)).transpose() }
    /// `t` is `of` or is made of it.
    pub fn is(&self, t: &Rc<Type>, of: &Rc<Type>) -> R<bool> {
        if of.uri == XS && (of.name == "anyType" || of.name == "anySimpleType" && t.object().is_none()) { return Ok(true) }
        let mut t = t.clone();
        for _ in 0..100 { if Rc::ptr_eq(&t, of) { return Ok(true) } match self.base(&t)? { Some(b) => t = b, None => return Ok(false) } }
        Ok(false)
    }
    /// All properties of a type, those of its base first.
    pub fn props<'t>(&self, t: &'t Type) -> R<&'t [Rc<Prop>]> {
        if t.all.get().is_none() {
            let Some(o) = t.object() else { return Ok(&[]) };
            let mut v = vec![];
            let mut base = self.base(t)?;
            let mut deep = 0;
            let mut up = vec![];
            while let Some(b) = base { deep += 1; if deep > 100 { return Err(format!("Тип {} построен на самом себе", t.shown())) } base = self.base(&b)?; up.push(b) }
            for b in up.iter().rev() { if let Some(b) = b.object() { v.extend(b.props.iter().cloned()) } }
            for p in &o.props { match v.iter().position(|x: &Rc<Prop>| x.name == p.name && x.form == p.form) { Some(k) => v[k] = p.clone(), None => v.push(p.clone()) } }
            let _ = t.all.set(v);
        }
        Ok(t.all.get().map_or(&[], |v| v.as_slice()))
    }
    /// The simple type of XML that a value type stands on: `string`, `decimal`...
    pub fn ground(&self, t: &Rc<Type>) -> R<String> {
        let mut t = t.clone();
        for _ in 0..100 {
            if t.uri == XS && matches!(t.name.as_str(), "string" | "decimal" | "float" | "double" | "boolean" | "dateTime" | "date" | "time" | "base64Binary" | "hexBinary" | "anySimpleType" | "QName") { return Ok(t.name.clone()) }
            match self.base(&t)? { Some(b) if !b.any() => t = b, _ => return Ok("string".into()) }
        }
        Ok("string".into())
    }
    /// A reference or an object of the configuration as `xml.rs` writes it.
    fn of_config(&self, name: &str) -> Option<Type> {
        let (head, n) = name.split_once('.')?;
        let value = || Type::new(CFG, name, Some((CORE.into(), "UUID".into())), Def::Value(Simple::default()));
        let object = |p: Vec<Rc<Prop>>| Type::new(CFG, name, None, Def::Object(Object { open: false, bare: false, mixed: false, ordered: true, sequenced: false, props: p }));
        let kinds = [("Ref", 0), ("Object", 1), ("RecordSet", 2), ("ValueManager", 3), ("Record", 4), ("TabularSectionRow", 5)];
        let (kind, what) = kinds.iter().find_map(|(w, k)| Some((crate::meta::Kind::by_tag(head.strip_suffix(w)?)?, *k)))?;
        let (own, tab) = if what == 5 { n.split_once('.').map(|(a, b)| (a, Some(b)))? } else { (n, None) };
        let m = &self.cfg.objects[self.cfg.find(kind, &own.to_lowercase())?];
        let fields = |f: &[Field]| -> Vec<Rc<Prop>> { f.iter().map(|f| self.field(f)).collect() };
        let list = |n: &str, t: String| Rc::new(prop(n, CFG, named(CFG, &t), 0, -1, Form::Element));
        Some(match what {
            0 if kind.stored() || kind == crate::meta::Kind::Enum => value(),
            1 if kind.stored() => { let mut p = fields(&m.fields); p.extend(m.tabs.iter().map(|t| Rc::new(Prop { lower: 0, ..prop(&t.name, CFG, TyRef::Inline(Rc::new(object(vec![list("Row", format!("{}TabularSectionRow.{}.{}", kind.tag(), m.name, t.name))]))), 0, 1, Form::Element) }))); object(p) }
            2 if kind.register() => object(vec![Rc::new(prop("Filter", CFG, TyRef::Inline(Rc::new(Type::new(CFG, "", None, Def::Object(Object { open: true, bare: false, mixed: false, ordered: false, sequenced: true, props: vec![] })))), 0, 1, Form::Element)), list("Record", format!("{}Record.{}", kind.tag(), m.name))]),
            3 if kind == crate::meta::Kind::Constant => object(vec![Rc::new(Prop { name: "Value".into(), low: "value".into(), ..Rc::try_unwrap(self.field(m.fields.first()?)).ok()? })]),
            4 if kind.register() => object(fields(&m.fields)),
            5 => object(fields(&m.tabs.iter().find(|t| Some(t.name.as_str()) == tab)?.fields)),
            _ => return None,
        })
    }
    fn field(&self, f: &Field) -> Rc<Prop> {
        let t: &Ty = &f.ty;
        let ty = if t.sys.is_some() { named(XS, "string") } else if t.store { named(CORE, "ValueStorage") } else if t.mixed() || t.any { named(XS, "anyType") }
            else if t.num.is_some() { named(XS, "decimal") } else if t.date { named(XS, "dateTime") } else if t.boolean { named(XS, "boolean") }
            else if let [m] = t.refs[..] { let m = &self.cfg.objects[m]; named(CFG, &format!("{}Ref.{}", m.kind.tag(), m.name)) } else if t.str.is_some() { named(XS, "string") } else { named(XS, "anyType") };
        Rc::new(Prop { nillable: true, ..prop(&crate::xml::field_tag(f), CFG, ty, 0, 1, Form::Element) })
    }
    fn of_platform(&self, name: &str) -> Option<Type> {
        if name == "JobSchedule" { return Some(Type::new(ENTERPRISE, name, None, Def::Object(Object { open: true, bare: false, mixed: false, ordered: true, sequenced: true, props: vec![] }))) }
        if name == "ObjectDeletion" { return Some(Type::new(ENTERPRISE, name, None, Def::Object(Object { open: false, bare: false, mixed: false, ordered: true, sequenced: false, props: vec![Rc::new(prop("Ref", ENTERPRISE, named(XS, "anyType"), 0, 1, Form::Element))] }))) }
        (name == "AnyRef" || crate::builtins::enum_known(&name.to_lowercase())).then(|| Type::new(ENTERPRISE, name, Some((XS.into(), "string".into())), Def::Value(Simple::default())))
    }
}
pub(crate) fn prop(name: &str, uri: &str, ty: TyRef, lower: u32, upper: i32, form: Form) -> Prop { Prop { name: name.into(), low: name.to_lowercase(), uri: uri.into(), ty, lower, upper, nillable: false, form, fixed: false, default: None } }
fn read(p: &Path) -> R<String> { std::fs::read(p).map(|b| if b.starts_with(&[0xff, 0xfe]) { crate::files::decode(&b, crate::files::Code::Utf16) } else { String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string() }).map_err(|x| format!("{}: {x}", p.display())) }
fn packed(uri: String, types: Vec<Type>, props: Vec<Rc<Prop>>, needs: Vec<String>) -> Pack { let types: Vec<Rc<Type>> = types.into_iter().map(Rc::new).collect(); Pack { uri, by: types.iter().enumerate().map(|(k, t)| (t.name.clone(), k)).collect(), types, props, needs } }
fn simple() -> Pack {
    let mut v = vec![Type::new(XS, "anyType", None, Def::Object(Object { open: true, bare: false, mixed: true, ordered: false, sequenced: true, props: vec![] }))];
    for t in SIMPLE.split(' ') {
        let (n, b) = t.split_once(':').unwrap_or((t, ""));
        let mut s = Simple::default();
        if let Some((_, l)) = LIMITS.split(' ').filter_map(|l| l.split_once(':')).find(|l| l.0 == n) { let (a, b) = l.split_once(':').unwrap_or((l, "")); if !a.is_empty() { s.facets.push(("minInclusive", a.into())) } if !b.is_empty() { s.facets.push(("maxInclusive", b.into())) } }
        if n == "integer" { s.facets.push(("fractionDigits", "0".into())) }
        v.push(Type::new(XS, n, (!b.is_empty()).then(|| (XS.into(), b.into())), Def::Value(s)));
    }
    packed(XS.into(), v, vec![], vec![])
}
struct Doc { t: Rc<Tree>, uri: String, /** Whether elements and attributes have the namespace of the package. */ qualified: [bool; 2] }
impl Doc {
    fn new(text: &str) -> R<Doc> { let t = dom::build(&mut Reader::open(text))?; Ok(Doc { t, uri: String::new(), qualified: [true, false] }) }
    fn at(&self, k: usize, n: &str) -> Option<String> { self.t.attr_text(k, n) }
    fn yes(&self, k: usize, n: &str) -> Option<bool> { self.at(k, n).map(|v| v == "true" || v == "1") }
    fn kids(&self, k: usize) -> Vec<(usize, String)> { self.t.kids(k).into_iter().filter(|k| self.t.kind(*k) == Kind::Element).map(|k| (k, self.t.local(k))).collect() }
    /// «p:имя» or «{пространство}имя» at this place.
    fn name(&self, k: usize, v: &str) -> R<(String, String)> {
        let v = v.trim();
        if let Some((u, n)) = v.strip_prefix('{').and_then(|x| x.split_once('}')) { return Ok((u.into(), n.into())) }
        let (p, n) = v.split_once(':').unwrap_or(("", v));
        Ok((self.t.space(k, p).ok_or_else(|| format!("неизвестный префикс в имени «{v}»")).or_else(|x| if p.is_empty() { Ok(self.uri.clone()) } else { Err(x) })?, n.into()))
    }
    fn ty(&self, k: usize, v: &str) -> R<TyRef> { let (u, n) = self.name(k, v)?; Ok(TyRef::Named(u, n)) }
    fn space_of(&self, form: Form, said: Option<bool>) -> String { if said.unwrap_or(match form { Form::Element => self.qualified[0], Form::Attribute => self.qualified[1], Form::Text => false }) { self.uri.clone() } else { String::new() } }
    // ---- a package
    fn prop(&self, k: usize) -> R<Prop> {
        let form = match self.at(k, "form").as_deref() { Some("Attribute") => Form::Attribute, Some("Text") => Form::Text, _ => Form::Element };
        let number = |n: &str, d: i32| -> R<i32> { self.at(k, n).map_or(Ok(d), |v| v.parse().map_err(|_| format!("{n}: «{v}»"))) };
        let (lower, upper) = (number("lowerBound", 1)?.max(0) as u32, number("upperBound", 1)?);
        let common = |p: Prop| Prop { nillable: self.yes(k, "nillable").unwrap_or(false), fixed: self.yes(k, "fixed").unwrap_or(false) || self.at(k, "fixed").is_some_and(|v| !matches!(v.as_str(), "true" | "false")), default: self.at(k, "default").or_else(|| self.at(k, "fixed").filter(|v| !matches!(v.as_str(), "true" | "false"))), ..p };
        if let Some(r) = self.at(k, "ref") { let (u, n) = self.name(k, &r)?; return Ok(common(prop(&self.at(k, "name").unwrap_or_else(|| n.clone()), &u, TyRef::Root(u.clone(), n), lower, upper, form))) }
        let ty = match (self.at(k, "type"), self.kids(k).into_iter().find(|x| x.1 == "typeDef")) { (Some(t), _) => self.ty(k, &t)?, (None, Some((d, _))) => TyRef::Inline(Rc::new(self.type_of(d, self.at(d, "xsi:type").is_some_and(|t| t.ends_with("ValueType")))?)), _ => named(XS, "anyType") };
        Ok(common(prop(&self.at(k, "name").ok_or("у свойства нет имени")?, &self.space_of(form, self.yes(k, "qualified")), ty, lower, upper, form)))
    }
    fn type_of(&self, k: usize, value: bool) -> R<Type> {
        let base = self.at(k, "base").map(|b| self.name(k, &b)).transpose()?;
        let name = self.at(k, "name").unwrap_or_default();
        if value {
            let mut s = Simple::default();
            if let Some(m) = self.at(k, "memberTypes") { for m in m.split_whitespace() { s.union.push(self.ty(k, m)?) } }
            s.item = self.at(k, "itemType").map(|t| self.ty(k, &t)).transpose()?;
            for (n, _, _) in FACETS { if let Some(v) = self.at(k, n) { s.facets.push((n, v)) } }
            for (x, n) in self.kids(k) {
                match n.as_str() { "enumeration" | "pattern" => s.facets.push((if n == "pattern" { "pattern" } else { "enumeration" }, self.t.text(x))), "typeDef" => { let t = TyRef::Inline(Rc::new(self.type_of(x, true)?)); if self.at(k, "variety").as_deref() == Some("List") { s.item = Some(t) } else { s.union.push(t) } } _ => {} }
            }
            return Ok(Type::new(&self.uri, &name, base.or_else(|| Some((XS.into(), "anySimpleType".into()))), Def::Value(s)))
        }
        let yes = |n: &str, d: bool| self.yes(k, n).unwrap_or(d);
        let props = self.kids(k).into_iter().filter(|x| x.1 == "property").map(|x| self.prop(x.0).map(Rc::new)).collect::<R<_>>()?;
        Ok(Type::new(&self.uri, &name, base, Def::Object(Object { open: yes("open", false), bare: yes("abstract", false), mixed: yes("mixed", false), ordered: yes("ordered", true), sequenced: yes("sequenced", false), props })))
    }
}
fn package(text: &str) -> R<Pack> {
    let mut d = Doc::new(text)?;
    let r = d.t.root().ok_or("нет корневого элемента")?;
    d.uri = d.at(r, "targetNamespace").unwrap_or_default();
    d.qualified = [d.yes(r, "elementFormQualified").unwrap_or(true), d.yes(r, "attributeFormQualified").unwrap_or(false)];
    let (mut types, mut props, mut needs) = (vec![], vec![], vec![]);
    for (k, n) in d.kids(r) { match n.as_str() { "objectType" | "valueType" => types.push(d.type_of(k, n == "valueType")?), "property" => { let mut p = d.prop(k)?; p.uri = d.uri.clone(); props.push(Rc::new(p)) } "import" => needs.extend(d.at(k, "namespace")), _ => {} } }
    Ok(packed(d.uri.clone(), types, props, needs))
}

// ---- schemas of XML
type Sets = HashMap<(bool, String), usize>;
impl Doc {
    fn count(&self, k: usize, n: &str, d: i32) -> R<i32> { self.at(k, n).map_or(Ok(d), |v| if v == "unbounded" { Ok(-1) } else { v.parse().map_err(|_| format!("{n}: «{v}»")) }) }
    fn field(&self, k: usize, form: Form, sets: &Sets, deep: usize) -> R<Prop> {
        let (lower, upper) = if form == Form::Attribute { ((self.at(k, "use").as_deref() == Some("required")) as i32, 1) } else { (self.count(k, "minOccurs", 1)?, self.count(k, "maxOccurs", 1)?) };
        let given = |p: Prop| Prop { nillable: self.yes(k, "nillable").unwrap_or(false), fixed: self.at(k, "fixed").is_some(), default: self.at(k, "fixed").or_else(|| self.at(k, "default")), ..p };
        if let Some(r) = self.at(k, "ref") { let (u, n) = self.name(k, &r)?; return Ok(given(prop(&n, &u, TyRef::Root(u.clone(), n.clone()), lower.max(0) as u32, upper, form))) }
        let ty = match self.at(k, "type") {
            Some(t) => self.ty(k, &t)?,
            None => match self.kids(k).into_iter().find(|x| matches!(x.1.as_str(), "simpleType" | "complexType")) { Some((x, n)) => TyRef::Inline(Rc::new(if n == "simpleType" { self.plain(x, deep + 1)? } else { self.complex(x, sets, deep + 1)? })), None => named(XS, if form == Form::Attribute { "anySimpleType" } else { "anyType" }) },
        };
        Ok(given(prop(&self.at(k, "name").ok_or("у элемента нет имени")?, &self.space_of(form, self.at(k, "form").map(|f| f == "qualified")), ty, lower.max(0) as u32, upper, form)))
    }
    fn plain(&self, k: usize, deep: usize) -> R<Type> {
        if deep > 50 { return Err("слишком глубокая вложенность".into()) }
        let mut s = Simple::default();
        let mut base = Some((XS.to_string(), "anySimpleType".to_string()));
        for (x, n) in self.kids(k) {
            match n.as_str() {
                "restriction" => {
                    match self.at(x, "base") { Some(b) => base = Some(self.name(x, &b)?), None => if let Some((y, _)) = self.kids(x).into_iter().find(|y| y.1 == "simpleType") { s.union.push(TyRef::Inline(Rc::new(self.plain(y, deep + 1)?))) } }
                    for (y, n) in self.kids(x) { if let Some(f) = FACETS.iter().find(|f| f.0 == n) { s.facets.push((f.0, self.at(y, "value").unwrap_or_default())) } }
                }
                "list" => s.item = Some(match self.at(x, "itemType") { Some(t) => self.ty(x, &t)?, None => { let (y, _) = self.kids(x).into_iter().find(|y| y.1 == "simpleType").ok_or("список без типа")?; TyRef::Inline(Rc::new(self.plain(y, deep + 1)?)) } }),
                "union" => { for m in self.at(x, "memberTypes").unwrap_or_default().split_whitespace() { s.union.push(self.ty(x, m)?) } for (y, n) in self.kids(x) { if n == "simpleType" { s.union.push(TyRef::Inline(Rc::new(self.plain(y, deep + 1)?))) } } }
                _ => {}
            }
        }
        Ok(Type::new(&self.uri, &self.at(k, "name").unwrap_or_default(), base, Def::Value(s)))
    }
    fn complex(&self, k: usize, sets: &Sets, deep: usize) -> R<Type> {
        let mut o = Object { open: false, bare: self.yes(k, "abstract").unwrap_or(false), mixed: self.yes(k, "mixed").unwrap_or(false), ordered: true, sequenced: false, props: vec![] };
        let mut base = None;
        self.parts(k, sets, deep, (1, 1), &mut o, &mut base)?;
        Ok(Type::new(&self.uri, &self.at(k, "name").unwrap_or_default(), base, Def::Object(o)))
    }
    /// Collects what a complex type holds. `times`: how often the group around it may stand.
    fn parts(&self, k: usize, sets: &Sets, deep: usize, times: (i32, i32), o: &mut Object, base: &mut Option<(String, String)>) -> R<()> {
        if deep > 50 { return Err("слишком глубокая вложенность".into()) }
        for (x, n) in self.kids(k) {
            let put = |mut p: Prop, o: &mut Object| { if times.0 == 0 { p.lower = 0 } if times.1 != 1 { p.upper = -1 } if !o.props.iter().any(|q| q.name == p.name && q.form == p.form) { o.props.push(Rc::new(p)) } };
            match n.as_str() {
                "element" => put(self.field(x, Form::Element, sets, deep)?, o),
                "attribute" if self.at(x, "use").as_deref() != Some("prohibited") => { let p = self.field(x, Form::Attribute, sets, deep)?; o.props.push(Rc::new(p)) }
                "any" | "anyAttribute" => o.open = true,
                "sequence" | "all" | "choice" => {
                    let (a, b) = (self.count(x, "minOccurs", 1)?, self.count(x, "maxOccurs", 1)?);
                    if n != "sequence" { o.ordered = false }
                    if b != 1 || n == "choice" { o.sequenced = true }
                    self.parts(x, sets, deep + 1, (if n == "choice" { 0 } else { times.0 * a.min(1) }, if times.1 != 1 || b != 1 { -1 } else { 1 }), o, base)?
                }
                "group" | "attributeGroup" => { let r = self.at(x, "ref").ok_or("группа без ссылки")?; let (_, n2) = self.name(x, &r)?; let g = *sets.get(&(n == "group", n2.clone())).ok_or_else(|| format!("нет группы «{n2}»"))?; self.parts(g, sets, deep + 1, times, o, base)? }
                "complexContent" | "simpleContent" => { o.mixed |= self.yes(x, "mixed").unwrap_or(false); for (y, _) in self.kids(x) { let b = self.at(y, "base").map(|b| self.name(y, &b)).transpose()?; if n == "simpleContent" { if let Some((u, t)) = b { o.props.push(Rc::new(prop("__content", "", TyRef::Named(u, t), 1, 1, Form::Text))) } } else { *base = b.filter(|b| !(b.0 == XS && b.1 == "anyType")) } self.parts(y, sets, deep + 1, (1, 1), o, base)? } }
                _ => {}
            }
        }
        Ok(())
    }
}
/// The package of a schema.
pub fn of_schema(text: &str) -> R<Pack> {
    let mut d = Doc::new(text)?;
    let r = d.t.root().filter(|r| d.t.local(*r) == "schema" && d.t.ns(*r) == XS).ok_or("это не схема XML")?;
    d.uri = d.at(r, "targetNamespace").unwrap_or_default();
    d.qualified = ["elementFormDefault", "attributeFormDefault"].map(|n| d.at(r, n).as_deref() == Some("qualified"));
    let all = d.kids(r);
    let sets: Sets = all.iter().filter(|x| matches!(x.1.as_str(), "group" | "attributeGroup")).filter_map(|(k, n)| Some(((n == "group", d.at(*k, "name")?), *k))).collect();
    let (mut types, mut props, mut needs) = (vec![], vec![], vec![]);
    for (k, n) in &all { match n.as_str() { "simpleType" => types.push(d.plain(*k, 0)?), "complexType" => types.push(d.complex(*k, &sets, 0)?), "element" => { let mut p = d.field(*k, Form::Element, &sets, 0)?; p.uri = d.uri.clone(); props.push(Rc::new(p)) } "attribute" => { let p = d.field(*k, Form::Attribute, &sets, 0)?; props.push(Rc::new(p)) } "import" => needs.extend(d.at(*k, "namespace")), _ => {} } }
    Ok(packed(d.uri.clone(), types, props, needs))
}
/// Packages of one namespace are one package.
pub fn joined(all: Vec<Pack>) -> Vec<Pack> {
    let mut v: Vec<Pack> = vec![];
    for p in all {
        let Some(k) = v.iter().position(|x| x.uri == p.uri) else { v.push(p); continue };
        for t in p.types { if !v[k].by.contains_key(&t.name) { let n = v[k].types.len(); v[k].by.insert(t.name.clone(), n); v[k].types.push(t) } }
        v[k].props.extend(p.props);
        v[k].needs.extend(p.needs);
    }
    v
}
