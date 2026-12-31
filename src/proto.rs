//! `ПакетProtobuf`: messages of .proto texts (proto3) as structures, arrays and maps of the language, in bytes of Protocol Buffers and in the JSON that belongs to them.
//! 1C has announced a type with this name and has not described its methods: these are ours. Numbers of 64 bits stay exact, for a Число has 28 digits.
//! Bytes from outside are not trusted: lengths that lie, depth and the number of values have limits; fields that nobody knows are passed over.
use crate::extra::{value, Extra};
use crate::interp::{map_put, Exc, Interp, Res};
use crate::json::EPOCH;
use crate::jwt::J;
use crate::lexer::Sym;
use crate::objects::{MapObj, Named, Obj};
use crate::value::Value;
use crate::wire::{bytes, list};
use crate::zones;
use jiff::tz::TimeZone;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type R<T> = Result<T, String>;
/// How deep messages may lie in each other, as other readers have it.
const DEEP: usize = 100;
/// Values of one message with all that is in it; an empty field that is shown counts, too.
const MOST: usize = 5_000_000;
/// Bytes of one message, of all texts together; how many texts.
const LONG: usize = 512 << 20;
const TEXTS: usize = 16 << 20;
const FILES: usize = 1000;
/// Messages of Google that every package knows; all but `Empty` are plain values in the language.
const OWN: &str = "syntax = \"proto3\"; package google.protobuf; message Timestamp { int64 seconds = 1; int32 nanos = 2; } message Duration { int64 seconds = 1; int32 nanos = 2; } message Empty {}
message DoubleValue { double value = 1; } message FloatValue { float value = 1; } message Int64Value { int64 value = 1; } message UInt64Value { uint64 value = 1; } message Int32Value { int32 value = 1; } message UInt32Value { uint32 value = 1; } message BoolValue { bool value = 1; } message StringValue { string value = 1; } message BytesValue { bytes value = 1; }";
const OWN_FILES: [&str; 4] = ["google/protobuf/timestamp.proto", "google/protobuf/duration.proto", "google/protobuf/wrappers.proto", "google/protobuf/empty.proto"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Double, Float, Int32, Int64, Uint32, Uint64, Sint32, Sint64, Fixed32, Fixed64, Sfixed32, Sfixed64, Bool, Str, Bytes, Enum(usize), Msg(usize) }
use Kind::*;
const SCALARS: [(&str, Kind); 15] = [("double", Double), ("float", Float), ("int32", Int32), ("int64", Int64), ("uint32", Uint32), ("uint64", Uint64), ("sint32", Sint32), ("sint64", Sint64), ("fixed32", Fixed32), ("fixed64", Fixed64), ("sfixed32", Sfixed32), ("sfixed64", Sfixed64), ("bool", Bool), ("string", Str), ("bytes", Bytes)];
impl Kind {
    /// The type on the wire.
    fn wire(self) -> u8 { match self { Double | Fixed64 | Sfixed64 => 1, Str | Bytes | Msg(_) => 2, Float | Fixed32 | Sfixed32 => 5, _ => 0 } }
    fn name(self) -> &'static str { SCALARS.iter().find(|s| s.1 == self).map_or("перечисление", |s| s.0) }
    fn long(self) -> bool { matches!(self, Int64 | Uint64 | Sint64 | Fixed64 | Sfixed64) }
    /// A whole number of this type.
    fn fits(self, n: Decimal) -> bool {
        n.fract().is_zero() && match self { Int32 | Sint32 | Sfixed32 | Enum(_) => n.to_i64().is_some_and(|n| i32::try_from(n).is_ok()), Uint32 | Fixed32 => n.to_i64().is_some_and(|n| u32::try_from(n).is_ok()), Int64 | Sint64 | Sfixed64 => n.to_i64().is_some(), Uint64 | Fixed64 => n.to_u64().is_some(), _ => false }
    }
    fn zero(self) -> P { match self { Bool => P::Bool(false), Str => P::Str(String::new()), Kind::Bytes => P::Bytes(vec![]), Msg(_) => P::Msg(vec![]), _ => P::Num(Decimal::ZERO) } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum How { One, Many, Map(Kind) }
/// `shown`: whether it is seen that nobody has set it. `group`: the `oneof` it belongs to.
#[derive(Debug)]
struct Field { name: String, json: String, num: u32, kind: Kind, how: How, packed: bool, group: Option<usize>, shown: bool, sym: (crate::text::Text, crate::text::Text) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Special { None, Time, Span, Box_ }
/// Fields stand by their numbers. `by_name`: names as the language sees them, without regard to capitals.
#[derive(Debug)]
struct Message { name: String, fields: Vec<Field>, by_num: HashMap<u32, usize>, by_name: HashMap<String, usize>, by_json: HashMap<String, usize>, special: Special }
#[derive(Debug)]
struct Choice { name: String, by_name: HashMap<String, i32>, names: HashMap<i32, String> }
/// A method of a service: numbers of its messages.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Method { pub input: usize, pub output: usize, /** The client sends many messages. */ pub many_in: bool, /** The server does. */ pub many_out: bool }
#[derive(Debug)]
pub(crate) struct Package { messages: Vec<Message>, choices: Vec<Choice>, types: HashMap<String, Kind>, methods: HashMap<String, Method> }
/// A value of a message between the three forms it has. Special numbers (`NaN`, `Infinity`) are texts, as in JSON. Fields go by their places in the message.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum P { Num(Decimal), Str(String), Bool(bool), Bytes(Vec<u8>), Msg(Fields), List(Vec<P>), Map(Vec<(P, P)>) }
type Fields = Vec<(usize, P)>;
impl P { fn empty(&self) -> bool { match self { P::Num(n) => n.is_zero(), P::Str(s) => s.is_empty(), P::Bool(b) => !b, P::Bytes(b) => b.is_empty(), P::List(l) => l.is_empty(), P::Map(m) => m.is_empty(), P::Msg(_) => false } } }

// ---- the text of a schema
#[derive(Clone, PartialEq, Debug)]
enum T { Id(String), Int(u64), Real, Str(String), Sign(char), End }
struct Lines { all: Vec<(T, u32)>, at: usize, file: String }
fn words(t: &str) -> Result<Vec<(T, u32)>, (u32, String)> {
    let c: Vec<char> = t.trim_start_matches('\u{feff}').chars().collect();
    let (mut i, mut line, mut out) = (0, 1, vec![]);
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    while i < c.len() {
        match c[i] {
            '\n' => { line += 1; i += 1 }
            x if x.is_whitespace() => i += 1,
            '/' if at(i + 1) == '/' => while i < c.len() && c[i] != '\n' { i += 1 },
            '/' if at(i + 1) == '*' => { let from = line; i += 2; while i < c.len() && !(c[i] == '*' && at(i + 1) == '/') { line += (c[i] == '\n') as u32; i += 1 } if i >= c.len() { return Err((from, "не закрыт комментарий".into())) } i += 2 }
            x if x.is_ascii_alphabetic() || x == '_' => { let from = i; while at(i).is_ascii_alphanumeric() || at(i) == '_' { i += 1 } out.push((T::Id(c[from..i].iter().collect()), line)) }
            x if x.is_ascii_digit() => {
                let from = i;
                while at(i).is_ascii_alphanumeric() || at(i) == '.' || matches!(at(i), '+' | '-') && matches!(at(i - 1), 'e' | 'E') { i += 1 }
                let w: String = c[from..i].iter().collect();
                let n = if let Some(h) = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")) { u64::from_str_radix(h, 16).ok() } else if w.len() > 1 && w.starts_with('0') { u64::from_str_radix(&w, 8).ok() } else { w.parse().ok() };
                out.push((n.map_or(T::Real, T::Int), line))
            }
            q @ ('"' | '\'') => {
                let mut s = String::new();
                i += 1;
                while at(i) != q { if i >= c.len() || c[i] == '\n' { return Err((line, "не закрыта строка".into())) } if c[i] == '\\' { i += 1 } s.push(at(i)); i += 1 }
                i += 1;
                out.push((T::Str(s), line))
            }
            x => { out.push((T::Sign(x), line)); i += 1 }
        }
    }
    out.push((T::End, line));
    Ok(out)
}
struct RawField { ty: String, name: String, num: u32, how: u8, key: String, json: Option<String>, packed: bool, group: Option<usize>, optional: bool }
struct RawMessage { name: String, fields: Vec<RawField>, file: String }
/// All that the texts say, before the names of types are looked for. `taken`: names that are there already.
#[derive(Default)]
struct Raw { messages: Vec<RawMessage>, choices: Vec<Choice>, methods: Vec<(String, String, String, (bool, bool), String, String)>, taken: HashSet<String>, imports: Vec<String> }
impl Lines {
    fn look(&self) -> &T { &self.all[self.at].0 }
    fn next(&mut self) -> T { let t = self.all[self.at].0.clone(); if self.at + 1 < self.all.len() { self.at += 1 } t }
    fn bad<X>(&self, what: impl std::fmt::Display) -> R<X> { Err(format!("{}, строка {}: {what}", self.file, self.all[self.at].1)) }
    fn seen(&self) -> String { match self.look() { T::Id(s) => format!("«{s}»"), T::Int(n) => format!("«{n}»"), T::Real => "число".into(), T::Str(s) => format!("\"{s}\""), T::Sign(c) => format!("«{c}»"), T::End => "конец текста".into() } }
    fn is(&mut self, c: char) -> bool { let y = *self.look() == T::Sign(c); if y { self.next(); } y }
    fn need(&mut self, c: char) -> R<()> { if self.is(c) { Ok(()) } else { self.bad(format!("ожидается «{c}», а не {}", self.seen())) } }
    fn word(&mut self, w: &str) -> bool { let y = matches!(self.look(), T::Id(x) if x == w); if y { self.next(); } y }
    fn id(&mut self) -> R<String> { if let T::Id(s) = self.look() { let s = s.clone(); self.next(); Ok(s) } else { self.bad(format!("ожидается имя, а не {}", self.seen())) } }
    /// `a.b.C`, `.a.b.C`
    fn path(&mut self) -> R<String> { let mut s = if self.is('.') { ".".to_string() } else { String::new() }; s += &self.id()?; while self.is('.') { s.push('.'); s += &self.id()? } Ok(s) }
    fn text(&mut self) -> R<String> { let T::Str(mut s) = self.look().clone() else { return self.bad(format!("ожидается строка в кавычках, а не {}", self.seen())) }; self.next(); while let T::Str(x) = self.look().clone() { s += &x; self.next(); } Ok(s) }
    /// Over what is not needed, to the end of the statement.
    fn over(&mut self) -> R<()> { let mut deep = 0; loop { match self.next() { T::Sign('{' | '[') => deep += 1, T::Sign('}' | ']') => { deep -= 1; if deep < 0 { return self.bad("лишняя скобка") } } T::Sign(';') if deep == 0 => return Ok(()), T::End => return self.bad("не хватает «;»"), _ => {} } } }
    fn block(&mut self) -> R<()> { self.need('{')?; let mut deep = 1; while deep > 0 { match self.next() { T::Sign('{') => deep += 1, T::Sign('}') => deep -= 1, T::End => return self.bad("не хватает «}»"), _ => {} } } Ok(()) }
    /// `[json_name = "x", packed = false]`: the two that matter.
    fn marks(&mut self) -> R<(Option<String>, bool)> {
        let (mut json, mut packed) = (None, true);
        if !self.is('[') { return Ok((json, packed)) }
        loop {
            if self.word("json_name") { self.need('=')?; json = Some(self.text()?) } else if self.word("packed") { self.need('=')?; packed = self.id()? != "false" } else {
                let mut deep = 0;
                loop { match self.look() { T::Sign('{' | '[' | '(') => deep += 1, T::Sign(',' | ']') if deep == 0 => break, T::Sign('}' | ']' | ')') => deep -= 1, T::End => return self.bad("не хватает «]»"), _ => {} } self.next(); }
            }
            if self.is(']') { return Ok((json, packed)) }
            self.need(',')?;
        }
    }
    fn file(&mut self, raw: &mut Raw) -> R<()> {
        if self.word("edition") { return self.bad("edition пока не поддерживается, нужен proto3") }
        if !self.word("syntax") { return self.bad("нет строки syntax = \"proto3\"; proto2 не поддерживается") }
        self.need('=')?;
        if self.text()? != "proto3" { return self.bad("поддерживается только proto3") }
        self.need(';')?;
        let mut scope = String::new();
        loop {
            if self.is(';') { continue }
            if *self.look() == T::End { return Ok(()) }
            match &*self.id()? {
                "import" => { let _ = self.word("public") || self.word("weak"); let f = self.text()?; self.need(';')?; raw.imports.push(f) }
                "package" => { if !scope.is_empty() { return self.bad("package указан дважды") } scope = self.path()?; self.need(';')? }
                "option" => self.over()?,
                "extend" => { self.path()?; self.block()? }
                "message" => self.message(raw, &scope, 0)?,
                "enum" => self.choice(raw, &scope)?,
                "service" => self.service(raw, &scope)?,
                w => return self.bad(format!("неизвестное слово «{w}»")),
            }
        }
    }
    fn named(&mut self, raw: &mut Raw, scope: &str) -> R<String> {
        let n = self.id()?;
        let n = if scope.is_empty() { n } else { format!("{scope}.{n}") };
        if !raw.taken.insert(n.clone()) { return self.bad(format!("«{n}» описан дважды")) }
        Ok(n)
    }
    fn number(&mut self) -> R<u32> {
        self.need('=')?;
        let T::Int(n) = *self.look() else { return self.bad(format!("ожидается номер поля, а не {}", self.seen())) };
        if n == 0 || n > 536_870_911 || (19_000..20_000).contains(&n) { return self.bad(format!("недопустимый номер поля {n}")) }
        self.next();
        Ok(n as u32)
    }
    fn message(&mut self, raw: &mut Raw, scope: &str, deep: usize) -> R<()> {
        if deep > 32 { return self.bad("слишком глубокая вложенность") }
        let name = self.named(raw, scope)?;
        let (mut fields, mut groups): (Vec<RawField>, usize) = (vec![], 0);
        self.need('{')?;
        // inside of `oneof`: its number
        let mut group = None;
        loop {
            if self.is(';') { continue }
            if self.is('}') { if group.take().is_some() { continue } break }
            if *self.look() == T::End { return self.bad("не хватает «}»") }
            if self.word("option") { self.over()?; continue }
            if group.is_none() {
                if self.word("message") { self.message(raw, &name, deep + 1)?; continue }
                if self.word("enum") { self.choice(raw, &name)?; continue }
                if self.word("reserved") { self.over()?; continue }
                if self.word("extend") { self.path()?; self.block()?; continue }
                if self.word("oneof") { self.id()?; self.need('{')?; group = Some(groups); groups += 1; continue }
            }
            if let Some(w) = ["required", "group", "extensions"].into_iter().find(|w| *self.look() == T::Id(w.to_string())) { return self.bad(format!("«{w}» из proto2 не поддерживается")) }
            let (many, optional) = (self.word("repeated"), self.word("optional"));
            if group.is_some() && (many || optional) { return self.bad("в oneof нельзя repeated и optional") }
            let from = self.at;
            let mut key = String::new();
            let mut ty = self.path()?;
            if ty == "map" && self.is('<') { key = self.path()?; self.need(',')?; ty = self.path()?; self.need('>')?; if many || optional || group.is_some() { self.at = from; return self.bad("map нельзя в oneof и с repeated или optional") } }
            let field = self.id()?;
            let num = self.number()?;
            let (json, packed) = self.marks()?;
            self.need(';')?;
            if fields.iter().any(|f: &RawField| f.num == num) { return self.bad(format!("{name}: номер {num} занят дважды")) }
            fields.push(RawField { ty, name: field, num, how: if !key.is_empty() { 2 } else { many as u8 }, key, json, packed, group, optional });
        }
        raw.messages.push(RawMessage { name, fields, file: self.file.clone() });
        Ok(())
    }
    fn choice(&mut self, raw: &mut Raw, scope: &str) -> R<()> {
        let name = self.named(raw, scope)?;
        let mut c = Choice { name, by_name: HashMap::new(), names: HashMap::new() };
        self.need('{')?;
        loop {
            if self.is(';') { continue }
            if self.is('}') { break }
            if self.word("option") || self.word("reserved") { self.over()?; continue }
            let n = self.id()?;
            self.need('=')?;
            let minus = self.is('-');
            let T::Int(x) = *self.look() else { return self.bad(format!("ожидается число, а не {}", self.seen())) };
            let Some(x) = i64::try_from(x).ok().map(|x| if minus { -x } else { x }).and_then(|x| i32::try_from(x).ok()) else { return self.bad("значение перечисления не помещается в 32 бита") };
            self.next();
            self.marks()?;
            self.need(';')?;
            if c.names.is_empty() && x != 0 { return self.bad(format!("{}: первое значение должно быть 0", c.name)) }
            if c.by_name.insert(n.clone(), x).is_some() { return self.bad(format!("{}: «{n}» описан дважды", c.name)) }
            c.names.entry(x).or_insert(n);
        }
        if c.names.is_empty() { return self.bad(format!("{}: нет ни одного значения", c.name)) }
        raw.choices.push(c);
        Ok(())
    }
    fn service(&mut self, raw: &mut Raw, scope: &str) -> R<()> {
        let name = self.named(raw, scope)?;
        self.need('{')?;
        loop {
            if self.is(';') { continue }
            if self.is('}') { return Ok(()) }
            if self.word("option") { self.over()?; continue }
            if !self.word("rpc") { return self.bad(format!("ожидается rpc, а не {}", self.seen())) }
            let m = format!("{name}/{}", self.id()?);
            let side = |l: &mut Lines| -> R<(String, bool)> {
                let mut stream = false;
                l.need('(')?;
                // a message may be called `stream`, too
                if l.word("stream") { if *l.look() == T::Sign(')') { l.next(); return Ok(("stream".into(), false)) } stream = true }
                let t = l.path()?;
                l.need(')')?;
                Ok((t, stream))
            };
            let input = side(self)?;
            if !self.word("returns") { return self.bad(format!("ожидается returns, а не {}", self.seen())) }
            let output = side(self)?;
            if *self.look() == T::Sign('{') { self.block()? } else { self.need(';')? }
            if raw.methods.iter().any(|x| x.0 == m) { return self.bad(format!("{m} описан дважды")) }
            raw.methods.push((m, input.0, output.0, (input.1, output.1), name.clone(), self.file.clone()));
        }
    }
}
/// `foo_bar` as JSON names it: `fooBar`.
fn camel(n: &str) -> String { let mut up = false; let mut o = String::new(); for c in n.chars() { if c == '_' { up = true } else { o.push(if up { c.to_ascii_uppercase() } else { c }); up = false } } o }
/// One text with its name, and the folder where files that it imports are looked for.
pub(crate) struct Source { name: String, text: String, dir: Option<PathBuf> }
impl Package {
    fn read(mut all: Vec<Source>) -> R<Package> {
        let mut raw = Raw::default();
        let mut l = Lines { all: words(OWN).map_err(|x| x.1)?, at: 0, file: "google.protobuf".into() };
        l.file(&mut raw)?;
        let (mut k, mut size, mut lost) = (0, 0, vec![]);
        let same = |have: &str, want: &str| { let h = have.replace('\\', "/"); h == want || h.ends_with(&format!("/{want}")) };
        while k < all.len() {
            let (name, dir) = (all[k].name.clone(), all[k].dir.clone());
            size += all[k].text.len();
            if size > TEXTS || k >= FILES { return Err("ПакетProtobuf: слишком большое описание".into()) }
            if !OWN_FILES.iter().any(|f| same(&name, f)) {
                let mut l = Lines { all: words(&all[k].text).map_err(|x| format!("{name}, строка {}: {}", x.0, x.1))?, at: 0, file: name };
                l.file(&mut raw)?;
                for f in std::mem::take(&mut raw.imports) {
                    if OWN_FILES.contains(&&*f) || all.iter().any(|a| same(&a.name, &f)) { continue }
                    // files lie beside the first one, and nowhere else
                    let inside = Path::new(&f).components().all(|c| matches!(c, std::path::Component::Normal(_)));
                    match dir.as_ref().filter(|_| inside).map(|d| d.join(&f)).filter(|p| p.is_file()) { Some(p) => all.push(Source::file(&p, dir.clone())?), None => lost.push(f) }
                }
            }
            k += 1;
        }
        Package::link(raw, &lost)
    }
    fn link(raw: Raw, lost: &[String]) -> R<Package> {
        let mut types: HashMap<String, Kind> = raw.messages.iter().enumerate().map(|(k, m)| (m.name.clone(), Msg(k))).collect();
        types.extend(raw.choices.iter().enumerate().map(|(k, c)| (c.name.clone(), Enum(k))));
        // from the inside out, as the language of .proto has it
        let find = |ty: &str, scope: &str, file: &str| -> R<Kind> {
            if let Some(t) = ty.strip_prefix('.') { if let Some(k) = types.get(t) { return Ok(*k) } }
            let mut s = Some(scope);
            while let Some(x) = s.filter(|_| !ty.starts_with('.')) { if let Some(k) = types.get(&if x.is_empty() { ty.to_string() } else { format!("{x}.{ty}") }) { return Ok(*k) } s = if x.is_empty() { None } else { Some(x.rsplit_once('.').map_or("", |x| x.0)) } }
            if ty.trim_start_matches('.').starts_with("google.protobuf.") { return Err(format!("{file}: тип «{ty}» пока не поддерживается")) }
            Err(format!("{file}: тип «{ty}» не найден{}", if lost.is_empty() { String::new() } else { format!(". Нет импортируемых файлов: {}", lost.join(", ")) }))
        };
        let mut messages = vec![];
        for m in &raw.messages {
            let at = |x: String| format!("{}, {}: {x}", m.file, m.name);
            let mut fields = vec![];
            for f in &m.fields {
                let of = |t: &str| SCALARS.iter().find(|s| s.0 == t).map_or_else(|| find(t, &m.name, &m.file), |s| Ok(s.1));
                let kind = of(&f.ty)?;
                let how = match f.how { 0 => How::One, 1 => How::Many, _ => match of(&f.key)? { Double | Float | Kind::Bytes | Enum(_) | Msg(_) => return Err(at(format!("ключ map не может быть {}", f.key))), k => How::Map(k) } };
                let s = Sym::new(&f.name);
                fields.push(Field { json: f.json.clone().unwrap_or_else(|| camel(&f.name)), name: f.name.clone(), num: f.num, kind, how, packed: f.packed, group: f.group, shown: f.optional || f.group.is_some() || matches!(kind, Msg(_)), sym: (s.name, s.low) });
            }
            fields.sort_by_key(|f| f.num);
            let (mut by_name, mut by_json) = (HashMap::new(), HashMap::new());
            for (k, f) in fields.iter().enumerate() {
                for n in [&f.name, &f.json] {
                    let other = by_name.insert(n.to_lowercase(), k).filter(|x| *x != k).or_else(|| by_json.insert(n.clone(), k).filter(|x| *x != k));
                    if let Some(x) = other { return Err(at(format!("имена полей «{}» и «{}» не различаются", fields[x].name, f.name))) }
                }
            }
            let special = match m.name.strip_prefix("google.protobuf.") { Some("Timestamp") => Special::Time, Some("Duration") => Special::Span, Some(n) if n.ends_with("Value") && fields.len() == 1 && fields[0].name == "value" && how_one(&fields[0]) => Special::Box_, _ => Special::None };
            messages.push(Message { name: m.name.clone(), by_num: fields.iter().enumerate().map(|(k, f)| (f.num, k)).collect(), fields, by_name, by_json, special });
        }
        let mut methods = HashMap::new();
        for (name, input, output, stream, scope, file) in &raw.methods {
            let of = |t: &str| match find(t, scope, file)? { Msg(k) => Ok(k), _ => Err(format!("{file}: {name}: «{t}» не сообщение")) };
            methods.insert(name.clone(), Method { input: of(input)?, output: of(output)?, many_in: stream.0, many_out: stream.1 });
        }
        Ok(Package { messages, choices: raw.choices, types, methods })
    }
    fn message(&self, name: &str) -> R<usize> { match self.types.get(name.trim().trim_start_matches('.')) { Some(Msg(k)) => Ok(*k), _ => Err(format!("ПакетProtobuf: сообщения «{}» нет в описании", cut(name))) } }
    /// `пакет.Сервис/Метод`; capitals matter.
    pub(crate) fn method(&self, path: &str) -> Option<Method> { self.methods.get(path).copied() }
}
fn how_one(f: &Field) -> bool { f.how == How::One && !matches!(f.kind, Msg(_) | Enum(_)) }
/// A name from outside, for the text of an error.
fn cut(t: &str) -> String { t.chars().filter(|c| !c.is_control()).take(100).collect() }

// ---- bytes
struct In<'a> { b: &'a [u8], at: usize }
fn short() -> String { "данные кончились раньше времени".into() }
impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> { let s = self.b[self.at..].get(..n).ok_or_else(short)?; self.at += n; Ok(s) }
    fn varint(&mut self) -> R<u64> {
        let mut n = 0u64;
        for k in 0..10 {
            let b = *self.b.get(self.at).ok_or_else(short)?;
            self.at += 1;
            if k == 9 && b > 1 { break }
            n |= ((b & 127) as u64) << (7 * k);
            if b < 128 { return Ok(n) }
        }
        Err("число длиннее 64 битов".into())
    }
    fn piece(&mut self) -> R<&'a [u8]> { let n = self.varint()?; self.take(usize::try_from(n).map_err(|_| short())?) }
    fn tag(&mut self) -> R<(u32, u8)> {
        let t = self.varint()?;
        let n = u32::try_from(t >> 3).ok().filter(|n| (1..=536_870_911).contains(n)).ok_or("недопустимый номер поля")?;
        Ok((n, (t & 7) as u8))
    }
    /// Over a field that is not known; groups of old programs may lie in each other.
    fn skip(&mut self, num: u32, wire: u8) -> R<()> {
        let mut open: Vec<u32> = vec![];
        let (mut n, mut w) = (num, wire);
        loop {
            match w {
                0 => { self.varint()?; } 1 => { self.take(8)?; } 2 => { self.piece()?; } 5 => { self.take(4)?; }
                3 => { if open.len() >= DEEP { return Err(deep()) } open.push(n) }
                4 => if open.pop() != Some(n) { return Err("конец группы без её начала".into()) },
                _ => return Err(format!("недопустимый вид поля {w}")),
            }
            if open.is_empty() { return Ok(()) }
            (n, w) = self.tag()?;
        }
    }
}
fn deep() -> String { format!("вложенность больше {DEEP}") }
/// Counts values of one message and how deep they are.
struct Count(usize);
impl Count { fn more(&mut self, n: usize, at: usize) -> R<()> { self.0 += n; if self.0 > MOST { return Err("слишком много значений".into()) } if at > DEEP { return Err(deep()) } Ok(()) } }
fn inside(f: &Field) -> impl Fn(String) -> String + '_ { move |x| format!("поле «{}»: {x}", f.name) }
/// The shortest decimal number that this binary one is.
fn real(shown: String) -> R<P> {
    Ok(match &*shown { "NaN" => P::Str("NaN".into()), "inf" => P::Str("Infinity".into()), "-inf" => P::Str("-Infinity".into()), t => P::Num(t.parse::<Decimal>().map_err(|_| "число с плавающей точкой вне границ типа Число")?.normalize()) })
}
/// A field's place in a message: made when it is not there.
fn place(out: &mut Fields, k: usize, make: impl FnOnce() -> P) -> &mut P { let i = match out.binary_search_by_key(&k, |x| x.0) { Ok(i) => i, Err(i) => { out.insert(i, (k, make())); i } }; &mut out[i].1 }
impl Package {
    fn scalar(&self, kind: Kind, r: &mut In) -> R<P> {
        let four = |r: &mut In| -> R<[u8; 4]> { r.take(4)?.try_into().map_err(|_| short()) };
        let eight = |r: &mut In| -> R<[u8; 8]> { r.take(8)?.try_into().map_err(|_| short()) };
        Ok(match kind {
            Double => real(f64::from_le_bytes(eight(r)?).to_string())?, Float => real(f32::from_le_bytes(four(r)?).to_string())?,
            Int32 | Enum(_) => P::Num((r.varint()? as i32).into()), Int64 => P::Num((r.varint()? as i64).into()), Uint32 => P::Num((r.varint()? as u32).into()), Uint64 => P::Num(r.varint()?.into()),
            Sint32 => { let n = r.varint()? as u32; P::Num(((n >> 1) as i32 ^ -((n & 1) as i32)).into()) } Sint64 => { let n = r.varint()?; P::Num(((n >> 1) as i64 ^ -((n & 1) as i64)).into()) }
            Fixed32 => P::Num(u32::from_le_bytes(four(r)?).into()), Fixed64 => P::Num(u64::from_le_bytes(eight(r)?).into()), Sfixed32 => P::Num(i32::from_le_bytes(four(r)?).into()), Sfixed64 => P::Num(i64::from_le_bytes(eight(r)?).into()),
            Bool => P::Bool(r.varint()? != 0), Str => P::Str(std::str::from_utf8(r.piece()?).map_err(|_| "строка не в UTF-8")?.into()), Kind::Bytes => P::Bytes(r.piece()?.to_vec()), Msg(_) => return Err(short()),
        })
    }
    pub(crate) fn decode(&self, b: &[u8], m: usize) -> R<P> {
        if b.len() > LONG { return Err("Protobuf: слишком длинное сообщение".into()) }
        let mut out = vec![];
        self.fill(b, m, &mut out, 0, &mut Count(0)).map_err(|x| format!("Protobuf, {}: {x}", self.messages[m].name))?;
        Ok(P::Msg(out))
    }
    /// What comes twice: the last one counts, and messages are joined.
    fn fill(&self, b: &[u8], m: usize, out: &mut Fields, at: usize, c: &mut Count) -> R<()> {
        c.more(0, at)?;
        let mut r = In { b, at: 0 };
        while r.at < b.len() {
            let (num, wire) = r.tag()?;
            let Some(&k) = self.messages[m].by_num.get(&num) else { r.skip(num, wire)?; continue };
            let f = &self.messages[m].fields[k];
            let bad = inside(f);
            let packed = f.how == How::Many && wire == 2 && f.kind.wire() != 2;
            if !packed && wire != if matches!(f.how, How::Map(_)) { 2 } else { f.kind.wire() } { r.skip(num, wire).map_err(bad)?; continue }
            c.more(1, at)?;
            (|| -> R<()> {
                if packed {
                    let mut p = In { b: r.piece()?, at: 0 };
                    let P::List(l) = place(out, k, || P::List(vec![])) else { return Err(short()) };
                    while p.at < p.b.len() { c.more(1, at)?; l.push(self.scalar(f.kind, &mut p)?) }
                    return Ok(())
                }
                if let Some(g) = f.group { let all = &self.messages[m].fields; out.retain(|x| x.0 == k || all[x.0].group != Some(g)) }
                match (f.how, f.kind) {
                    (How::Map(key), _) => {
                        let mut p = In { b: r.piece()?, at: 0 };
                        let (mut a, mut v) = (key.zero(), f.kind.zero());
                        while p.at < p.b.len() {
                            let (n, w) = p.tag()?;
                            if n == 1 && w == key.wire() { a = self.scalar(key, &mut p)? } else if n == 2 && w == f.kind.wire() {
                                match (f.kind, &mut v) { (Msg(x), P::Msg(v)) => self.fill(p.piece()?, x, v, at + 1, c)?, (kind, v) => *v = self.scalar(kind, &mut p)? }
                            } else { p.skip(n, w)? }
                        }
                        if let P::Map(all) = place(out, k, || P::Map(vec![])) { all.push((a, v)) }
                    }
                    (How::One, Msg(x)) => { let b = r.piece()?; if let P::Msg(v) = place(out, k, || P::Msg(vec![])) { self.fill(b, x, v, at + 1, c)? } }
                    (How::One, kind) => { let v = self.scalar(kind, &mut r)?; *place(out, k, || P::Bool(false)) = v }
                    (How::Many, kind) => {
                        let v = if let Msg(x) = kind { let mut v = vec![]; self.fill(r.piece()?, x, &mut v, at + 1, c)?; P::Msg(v) } else { self.scalar(kind, &mut r)? };
                        if let P::List(l) = place(out, k, || P::List(vec![])) { l.push(v) }
                    }
                }
                Ok(())
            })().map_err(bad)?;
        }
        Ok(())
    }
    pub(crate) fn encode(&self, m: usize, v: &P) -> R<Vec<u8>> { let mut o = vec![]; if let P::Msg(f) = v { self.put_all(&mut o, m, f)? } if o.len() > LONG { return Err("Protobuf: слишком длинное сообщение".into()) } Ok(o) }
    fn put_all(&self, o: &mut Vec<u8>, m: usize, all: &Fields) -> R<()> {
        for (k, v) in all {
            let f = &self.messages[m].fields[*k];
            match (f.how, v) {
                (How::Map(key), P::Map(l)) => for (a, x) in l { let mut e = vec![]; self.put_one(&mut e, 1, key, a)?; self.put_one(&mut e, 2, f.kind, x)?; head(o, f.num, 2); varint(o, e.len() as u64); o.extend(e) },
                (How::Many, P::List(l)) if f.packed && f.kind.wire() != 2 => { let mut e = vec![]; for x in l { put(&mut e, f.kind, x)? } head(o, f.num, 2); varint(o, e.len() as u64); o.extend(e) }
                (How::Many, P::List(l)) => for x in l { self.put_one(o, f.num, f.kind, x)? },
                (_, v) => self.put_one(o, f.num, f.kind, v)?,
            }
            if o.len() > LONG { return Err("Protobuf: слишком длинное сообщение".into()) }
        }
        Ok(())
    }
    fn put_one(&self, o: &mut Vec<u8>, num: u32, kind: Kind, v: &P) -> R<()> {
        head(o, num, kind.wire());
        if let (Msg(m), P::Msg(f)) = (kind, v) { let mut e = vec![]; self.put_all(&mut e, m, f)?; varint(o, e.len() as u64); o.extend(e); return Ok(()) }
        put(o, kind, v)
    }
}
fn varint(o: &mut Vec<u8>, mut n: u64) { while n > 127 { o.push(n as u8 | 128); n >>= 7 } o.push(n as u8) }
fn head(o: &mut Vec<u8>, num: u32, wire: u8) { varint(o, (num as u64) << 3 | wire as u64) }
fn put(o: &mut Vec<u8>, kind: Kind, v: &P) -> R<()> {
    let odd = || format!("значение не подходит к {}", kind.name());
    let text = match v { P::Num(n) => n.to_string(), P::Str(s) => s.clone(), _ => String::new() };
    let whole = || -> R<i64> { if let P::Num(n) = v { n.to_i64().ok_or_else(odd) } else { Err(odd()) } };
    let big = || -> R<u64> { if let P::Num(n) = v { n.to_u64().ok_or_else(odd) } else { Err(odd()) } };
    match kind {
        Double => o.extend(text.parse::<f64>().map_err(|_| odd())?.to_le_bytes()), Float => o.extend(text.parse::<f32>().map_err(|_| odd())?.to_le_bytes()),
        // a negative one takes ten bytes, as if it were longer
        Int32 | Int64 | Enum(_) => varint(o, whole()? as u64), Uint32 | Uint64 => varint(o, big()?),
        Sint32 | Sint64 => { let n = whole()?; varint(o, ((n << 1) ^ (n >> 63)) as u64) }
        Fixed32 => o.extend((big()? as u32).to_le_bytes()), Fixed64 => o.extend(big()?.to_le_bytes()), Sfixed32 => o.extend((whole()? as i32).to_le_bytes()), Sfixed64 => o.extend(whole()?.to_le_bytes()),
        Bool => o.push((*v == P::Bool(true)) as u8), Str => { varint(o, text.len() as u64); o.extend(text.as_bytes()) }
        Kind::Bytes => { let P::Bytes(b) = v else { return Err(odd()) }; varint(o, b.len() as u64); o.extend(b) }
        Msg(_) => return Err(odd()),
    }
    Ok(())
}

// ---- JSON
/// From year 1 to year 9999, and as long as that.
const FIRST: i64 = -EPOCH;
const LAST: i64 = 253_402_300_799;
const SPAN: i64 = 315_576_000_000;
fn two(f: &Fields) -> (i64, i64) { let n = |k: usize| f.iter().find(|x| x.0 == k).map_or(0, |x| if let P::Num(n) = &x.1 { n.to_i64().unwrap_or(0) } else { 0 }); (n(0), n(1)) }
fn pair(s: i64, n: i64) -> P { P::Msg([s, n].into_iter().enumerate().filter(|x| x.1 != 0).map(|(k, x)| (k, P::Num(x.into()))).collect()) }
fn moment(f: &Fields) -> R<(i64, i64)> { let (s, n) = two(f); if (FIRST..=LAST).contains(&s) && (0..1_000_000_000).contains(&n) { Ok((s, n)) } else { Err("дата вне допустимых границ".into()) } }
fn span(f: &Fields) -> R<(i64, i64)> { let (s, n) = two(f); if s.abs() <= SPAN && n.abs() < 1_000_000_000 && (s == 0 || n == 0 || (s < 0) == (n < 0)) { Ok((s, n)) } else { Err("продолжительность вне допустимых границ".into()) } }
/// A length of time from a number of seconds.
fn long(d: Decimal) -> R<P> {
    let odd = || "продолжительность: до 315576000000 секунд, не точнее наносекунды".to_string();
    let n = d.fract() * Decimal::from(1_000_000_000);
    let s = d.trunc().to_i64().filter(|s| s.abs() <= SPAN).ok_or_else(odd)?;
    if !n.fract().is_zero() { return Err(odd()) }
    Ok(pair(s, n.to_i64().ok_or_else(odd)?))
}
fn nanos(n: i64) -> String { let t = format!("{:09}", n.abs()); if n == 0 { String::new() } else if t.ends_with("000000") { format!(".{}", &t[..3]) } else if t.ends_with("000") { format!(".{}", &t[..6]) } else { format!(".{t}") } }
/// `2026-12-26T10:00:00.5+05:00`: seconds from 1970 and parts of a second.
fn stamp(t: &str) -> Option<(i64, i64)> {
    let b = t.as_bytes();
    if !t.is_ascii() || b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't') || b[13] != b':' || b[16] != b':' { return None }
    let n = |a: usize, z: usize| t.get(a..z).filter(|x| x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse::<i64>().ok());
    let (y, mo, d, h, mi, s) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?.min(59));
    if y < 1 || !(1..=12).contains(&mo) || d < 1 || d > crate::value::days_in_month(y, mo) || h > 23 || mi > 59 { return None }
    let mut rest = &t[19..];
    let mut part = 0;
    if let Some(r) = rest.strip_prefix('.') { let k = r.bytes().take_while(u8::is_ascii_digit).count(); if !(1..=9).contains(&k) { return None } part = r[..k].parse::<i64>().ok()? * 10i64.pow(9 - k as u32); rest = &r[k..] }
    let off = if rest.eq_ignore_ascii_case("z") { 0 } else { let x = rest.as_bytes(); if x.len() != 6 || x[3] != b':' { return None } let k = t.len() - 6; (match x[0] { b'+' => 1, b'-' => -1, _ => return None }) * (n(k + 1, k + 3)? * 3600 + n(k + 4, k + 6)? * 60) };
    Some((crate::value::make_date(y, mo, d, h, mi, s) - off - EPOCH, part))
}
fn decimal(t: &str) -> Option<Decimal> { if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) { return None } t.parse().ok().or_else(|| Decimal::from_scientific(t).ok()) }
const NOT: [&str; 3] = ["NaN", "Infinity", "-Infinity"];
impl Package {
    pub(crate) fn json(&self, m: usize, v: &P) -> R<String> { self.to_json(Msg(m), v).map(|j| j.text()).map_err(|x| format!("{}: {x}", self.messages[m].name)) }
    fn to_json(&self, kind: Kind, v: &P) -> R<J> {
        Ok(match (kind, v) {
            (Msg(m), P::Msg(f)) => {
                let m = &self.messages[m];
                match m.special {
                    Special::Time => { let (s, n) = moment(f)?; J::Str(format!("{}{}Z", crate::xml::date_text(s + EPOCH), nanos(n))) }
                    Special::Span => { let (s, n) = span(f)?; J::Str(format!("{}{}{}s", if s < 0 || n < 0 { "-" } else { "" }, s.abs(), nanos(n))) }
                    Special::Box_ => { let k = m.fields[0].kind; return self.to_json(k, f.first().map_or(&k.zero(), |x| &x.1)) }
                    Special::None => J::Map(f.iter().map(|(k, v)| { let f = &m.fields[*k]; let j = match (f.how, v) {
                        (How::Map(_), P::Map(l)) => l.iter().map(|(a, x)| Ok((match a { P::Num(n) => n.to_string(), P::Bool(b) => b.to_string(), P::Str(s) => s.clone(), _ => String::new() }, self.to_json(f.kind, x)?))).collect::<R<_>>().map(J::Map),
                        (How::Many, P::List(l)) => l.iter().map(|x| self.to_json(f.kind, x)).collect::<R<_>>().map(J::List), (_, v) => self.to_json(f.kind, v) }; j.map(|j| (f.json.clone(), j)).map_err(inside(f)) }).collect::<R<_>>()?),
                }
            }
            (Enum(e), P::Num(n)) => n.to_i32().and_then(|n| self.choices[e].names.get(&n)).map_or(J::Num(*n), |s| J::Str(s.clone())),
            (k, P::Num(n)) => if k.long() { J::Str(n.normalize().to_string()) } else { J::Num(*n) },
            (_, P::Bool(b)) => J::Bool(*b), (_, P::Str(s)) => J::Str(s.clone()), (_, P::Bytes(b)) => J::Str(crate::picture::base64(b)), _ => return Err("значение не подходит".into()),
        })
    }
    pub(crate) fn from_json(&self, t: &str, m: usize) -> R<P> {
        let bad = |x: String| format!("{}: {x}", self.messages[m].name);
        // a message in a list in a map: two steps for each of ours
        let j = J::read_within(t, DEEP * 2 + 2, MOST).map_err(bad)?;
        self.of_json(Msg(m), &j, 0).map_err(bad)
    }
    fn of_json(&self, kind: Kind, j: &J, at: usize) -> R<P> {
        if at > DEEP { return Err(deep()) }
        let odd = || format!("значение не подходит к {}", if let Msg(m) = kind { &self.messages[m].name } else { kind.name() });
        Ok(match (kind, j) {
            (Msg(m), j) => {
                let m = &self.messages[m];
                match (m.special, j) {
                    (Special::Time, J::Str(t)) => { let (s, n) = stamp(t).ok_or_else(odd)?; let v = pair(s, n); if let P::Msg(f) = &v { moment(f)?; } v }
                    (Special::Span, J::Str(t)) => long(t.strip_suffix('s').and_then(decimal).ok_or_else(odd)?)?,
                    (Special::Box_, j) => { let v = self.of_json(m.fields[0].kind, j, at)?; P::Msg(if v.empty() { vec![] } else { vec![(0, v)] }) }
                    (Special::None, J::Map(all)) => {
                        let mut out = vec![];
                        for (n, j) in all {
                            // others may know more than we do; `null` is as if nothing were there
                            let Some(&k) = m.by_json.get(n) else { continue };
                            if *j == J::Null { continue }
                            let f = &m.fields[k];
                            let v = match (f.how, j) {
                                (How::One, j) => self.of_json(f.kind, j, at + 1),
                                (How::Many, J::List(l)) => l.iter().map(|x| self.of_json(f.kind, x, at + 1)).collect::<R<_>>().map(P::List),
                                (How::Map(key), J::Map(l)) => l.iter().map(|(a, x)| Ok((match key { Bool => match &**a { "true" => P::Bool(true), "false" => P::Bool(false), _ => return Err("ключ не true и не false".into()) }, Str => P::Str(a.clone()), k => self.of_json(k, &J::Str(a.clone()), at)? }, self.of_json(f.kind, x, at + 1)?))).collect::<R<_>>().map(P::Map),
                                (How::Many, _) => Err("нужен массив".into()), _ => Err("нужен объект".into()),
                            }.map_err(inside(f))?;
                            self.keep(m, &mut out, k, v)?;
                        }
                        P::Msg(out)
                    }
                    _ => return Err(odd()),
                }
            }
            (Enum(e), J::Str(s)) => P::Num((*self.choices[e].by_name.get(s).ok_or_else(|| format!("в {} нет значения «{}»", self.choices[e].name, cut(s)))?).into()),
            (Bool, J::Bool(b)) => P::Bool(*b), (Str, J::Str(s)) => P::Str(s.clone()), (Kind::Bytes, J::Str(s)) => P::Bytes(crate::picture::unbase64(s)?),
            (Double | Float, J::Str(s)) if NOT.contains(&&**s) => P::Str(s.clone()),
            (Bool | Str | Kind::Bytes, _) => return Err(odd()),
            (k, J::Num(_) | J::Str(_)) => { let n = match j { J::Num(n) => *n, J::Str(s) => decimal(s).ok_or_else(odd)?, _ => return Err(odd()) }; self.number(k, n)? }
            _ => return Err(odd()),
        })
    }
    fn number(&self, kind: Kind, n: Decimal) -> R<P> { let n = n.normalize(); if matches!(kind, Double | Float) || kind.fits(n) { Ok(P::Num(n)) } else { Err(format!("число {n} не подходит к {}", kind.name())) } }
    /// Puts a field that has been given; an empty one that nobody would see is left out.
    fn keep(&self, m: &Message, out: &mut Fields, k: usize, v: P) -> R<()> {
        let f = &m.fields[k];
        if out.binary_search_by_key(&k, |x| x.0).is_ok() { return Err(format!("поле «{}» указано дважды", f.name)) }
        if let Some((o, _)) = out.iter().find(|x| f.group.is_some() && m.fields[x.0].group == f.group) { return Err(format!("поля «{}» и «{}» из одного oneof, нужно только одно", m.fields[*o].name, f.name)) }
        if !(v.empty() && (!f.shown || f.how != How::One)) { place(out, k, || v); }
        Ok(())
    }
}

// ---- values of the language
impl Package {
    pub(crate) fn from_value(&self, i: &Interp, m: usize, v: &Value) -> Res<P> {
        // a message without fields needs no structure
        if matches!(v, Value::Undefined) && self.messages[m].fields.is_empty() { return Ok(P::Msg(vec![])) }
        self.of_value(&i.session_zone()?, Msg(m), v, 0, &mut Count(0)).map_err(|x| format!("{}: {x}", self.messages[m].name).into())
    }
    fn of_value(&self, z: &TimeZone, kind: Kind, v: &Value, at: usize, c: &mut Count) -> R<P> {
        c.more(1, at).map_err(|x| if at > DEEP { format!("{x}, возможно, значение содержит само себя") } else { x })?;
        let what = |v: &Value| match v { Value::Obj(o) => o.type_name().to_string(), Value::Str(_) => "Строка".into(), Value::Num(_) => "Число".into(), Value::Bool(_) => "Булево".into(), Value::Date(_) => "Дата".into(), Value::Undefined => "Неопределено".into(), v => cut(&v.text()) };
        let need = |w: &str| Err(format!("нужно значение типа {w}, а не {}", what(v)));
        let o = if let Value::Obj(o) = v { Some(if let Obj::Fixed(x) = &**o { &**x } else { &**o }) } else { None };
        Ok(match kind {
            Msg(m) => {
                let m = &self.messages[m];
                match m.special {
                    Special::Time => { let Value::Date(d) = v else { return need("Дата") }; if *d == 0 { pair(FIRST, 0) } else { pair((zones::universal(z, *d)? - EPOCH).clamp(FIRST, LAST), 0) } }
                    Special::Span => { let Value::Num(n) = v else { return need("Число (секунды)") }; long(*n)? }
                    Special::Box_ => { let v = self.of_value(z, m.fields[0].kind, v, at, c)?; P::Msg(if v.empty() { vec![] } else { vec![(0, v)] }) }
                    Special::None => {
                        let all: Vec<(String, Value)> = match o {
                            Some(Obj::Struct(s)) => s.borrow().iter().map(|n| (n.low.to_string(), n.value.clone())).collect(),
                            Some(Obj::Map(m)) => m.borrow().items.iter().flatten().map(|(k, v)| if let Value::Str(k) = k { Ok((k.to_lowercase(), v.clone())) } else { Err(format!("ключ соответствия «{}» не строка", cut(&k.text()))) }).collect::<R<_>>()?,
                            _ => return need("Структура или Соответствие"),
                        };
                        let mut out = vec![];
                        for (n, v) in all {
                            let Some(&k) = m.by_name.get(&n) else { return Err(format!("нет поля «{}»", cut(&n))) };
                            if matches!(v, Value::Undefined | Value::Null) { continue }
                            let f = &m.fields[k];
                            let v = self.field(z, f, &v, at, c).map_err(inside(f))?;
                            self.keep(m, &mut out, k, v)?;
                        }
                        P::Msg(out)
                    }
                }
            }
            Bool => if let Value::Bool(b) = v { P::Bool(*b) } else { return need("Булево") },
            Str => match v { Value::Str(s) => P::Str(s.to_string()), Value::Sys(k, x) if &**k == "УникальныйИдентификатор" => P::Str(x.to_string()), _ => return need("Строка") },
            Kind::Bytes => if let Some(Obj::Bytes(b)) = o { P::Bytes(b.to_vec()) } else { return need("ДвоичныеДанные") },
            Enum(e) if matches!(v, Value::Str(_)) => { let n = v.text(); P::Num((*self.choices[e].by_name.get(&n).ok_or_else(|| format!("в {} нет значения «{}»", self.choices[e].name, cut(&n)))?).into()) }
            Double | Float if matches!(v, Value::Str(s) if NOT.contains(&&**s)) => P::Str(v.text()),
            k => if let Value::Num(n) = v { self.number(k, *n)? } else { return need(if matches!(k, Enum(_)) { "Строка или Число" } else { "Число" }) },
        })
    }
    fn field(&self, z: &TimeZone, f: &Field, v: &Value, at: usize, c: &mut Count) -> R<P> {
        let o = if let Value::Obj(o) = v { Some(if let Obj::Fixed(x) = &**o { &**x } else { &**o }) } else { None };
        Ok(match (f.how, o) {
            (How::One, _) => self.of_value(z, f.kind, v, at + 1, c)?,
            (How::Many, Some(Obj::Array(a))) => { let all = a.borrow(); let mut l = vec![]; for (n, x) in all.iter().enumerate() { l.push(self.of_value(z, f.kind, x, at + 1, c).map_err(|x| format!("[{n}] {x}"))?) } P::List(l) }
            (How::Many, _) => return Err("нужен Массив".into()),
            (How::Map(key), Some(Obj::Map(m))) => { let m = m.borrow(); let mut l = vec![]; for (a, x) in m.items.iter().flatten() { l.push((self.of_value(z, key, a, at + 1, c).map_err(|x| format!("ключ: {x}"))?, self.of_value(z, f.kind, x, at + 1, c).map_err(|x| format!("[{}] {x}", cut(&a.text())))?)) } P::Map(l) }
            (How::Map(Str), Some(Obj::Struct(s))) => { let mut l = vec![]; for n in s.borrow().iter() { l.push((P::Str(n.name.to_string()), self.of_value(z, f.kind, &n.value, at + 1, c).map_err(|x| format!("[{}] {x}", n.name))?)) } P::Map(l) }
            (How::Map(_), _) => return Err("нужно Соответствие".into()),
        })
    }
    pub(crate) fn to_value(&self, i: &Interp, m: usize, v: P) -> Res<Value> { self.shown(&i.session_zone()?, Msg(m), v, 0, &mut Count(0)).map_err(|x| format!("{}: {x}", self.messages[m].name).into()) }
    fn shown(&self, z: &TimeZone, kind: Kind, v: P, at: usize, c: &mut Count) -> R<Value> {
        Ok(match (kind, v) {
            (Msg(m), P::Msg(mut all)) => {
                let m = &self.messages[m];
                c.more(m.fields.len(), at)?;
                match m.special {
                    // parts of a second have no place in a date
                    Special::Time => { let s = moment(&all)?.0; Value::Date(if s == FIRST { 0 } else { zones::local(z, s + EPOCH)? }) }
                    Special::Span => { let (s, n) = span(&all)?; Value::Num((Decimal::from(s) + Decimal::new(n, 9)).normalize()) }
                    Special::Box_ => { let k = m.fields[0].kind; self.shown(z, k, all.pop().map_or_else(|| k.zero(), |x| x.1), at, c)? }
                    Special::None => {
                        let mut all = all.into_iter().peekable();
                        let mut s = Vec::with_capacity(m.fields.len());
                        for (k, f) in m.fields.iter().enumerate() {
                            let given = if all.peek().is_some_and(|x| x.0 == k) { all.next().map(|x| x.1) } else { None };
                            let value = match (f.how, given) {
                                (How::One, None) if f.shown => Ok(Value::Undefined),
                                (How::One, v) => self.shown(z, f.kind, v.unwrap_or_else(|| f.kind.zero()), at + 1, c),
                                (How::Many, v) => if let Some(P::List(l)) = v { l.into_iter().map(|x| self.shown(z, f.kind, x, at + 1, c)).collect::<R<_>>() } else { Ok(vec![]) }.map(list),
                                (How::Map(key), v) => { let mut o = MapObj::default(); if let Some(P::Map(l)) = v { for (a, x) in l { map_put(&mut o, self.shown(z, key, a, at + 1, c)?, self.shown(z, f.kind, x, at + 1, c).map_err(inside(f))?) } } Ok(Value::obj(Obj::Map(RefCell::new(o)))) }
                            }.map_err(inside(f))?;
                            s.push(Named { name: f.sym.0.clone(), low: f.sym.1.clone(), value });
                        }
                        Value::obj(Obj::Struct(RefCell::new(s)))
                    }
                }
            }
            // a value of a newer schema has no name here
            (Enum(e), P::Num(n)) => n.to_i32().and_then(|n| self.choices[e].names.get(&n)).map_or(Value::Num(n), |s| Value::str(s)),
            (_, P::Num(n)) => Value::Num(n), (_, P::Str(s)) => Value::str(&s), (_, P::Bool(b)) => Value::Bool(b), (_, P::Bytes(b)) => bytes(b), _ => return Err("значение не подходит".into()),
        })
    }
}
impl Source {
    fn file(p: &Path, dir: Option<PathBuf>) -> R<Source> {
        crate::allow::read(p)?;
        let name = p.to_string_lossy().into_owned();
        let size = std::fs::metadata(p).map_err(|x| format!("{name}: {x}"))?.len();
        if size > TEXTS as u64 { return Err(format!("{name}: слишком большое описание")) }
        Ok(Source { text: String::from_utf8(std::fs::read(p).map_err(|x| format!("{name}: {x}"))?).map_err(|_| format!("{name}: текст не в UTF-8"))?, name, dir })
    }
}

/// `ПакетProtobuf`
struct Pack(Rc<Package>);
pub(crate) fn package(v: &Value) -> Res<Rc<Package>> { crate::extra::of::<Pack>(v).map(|p| p.0.clone()).ok_or_else(|| Exc::from("Нужен ПакетProtobuf")) }
/// Texts that are given: one, many, or many with names by which they import each other. `name`: how it is called.
fn sources(v: &Value, name: &str, out: &mut Vec<Source>) -> R<()> {
    let text = |name: &str, text: String| Source { name: if name.is_empty() { "proto".into() } else { name.into() }, text, dir: None };
    match v {
        Value::Str(s) if s.contains(['{', ';', '\n']) || !name.is_empty() => out.push(text(name, s.to_string())),
        Value::Str(s) => { let p = Path::new(&**s); out.push(Source::file(p, p.parent().map(Path::to_path_buf))?) }
        Value::Obj(o) => match &**(if let Obj::Fixed(x) = &**o { x } else { o }) {
            Obj::Bytes(b) => out.push(text(name, String::from_utf8(b.to_vec()).map_err(|_| "ПакетProtobuf: текст не в UTF-8")?)),
            Obj::Text(t) => out.push(text(name, t.borrow().clone())),
            Obj::Array(a) if name.is_empty() => for x in a.borrow().iter() { if matches!(x, Value::Obj(o) if !matches!(&**o, Obj::Bytes(_) | Obj::Text(_))) { return Err("ПакетProtobuf: в массиве нужны тексты или имена файлов".into()) } sources(x, "", out)? },
            Obj::Map(m) if name.is_empty() => for (k, x) in m.borrow().items.iter().flatten() { let k = k.text(); if k.is_empty() { return Err("ПакетProtobuf: пустое имя файла".into()) } sources(x, &k, out)? },
            _ => return Err("ПакетProtobuf: нужен текст .proto, имя файла, Массив или Соответствие имён и текстов".into()),
        },
        _ => return Err("ПакетProtobuf: нужен текст .proto, имя файла, Массив или Соответствие имён и текстов".into()),
    }
    Ok(())
}
pub(crate) fn new(_: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    if low != "пакетprotobuf" { return Ok(None) }
    let mut all = vec![];
    sources(crate::jobs::need(a, 0)?, "", &mut all)?;
    Ok(Some(value(Pack(Rc::new(Package::read(all)?)))))
}
impl Extra for Pack {
    fn kind(&self) -> &'static str { "ПакетProtobuf" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let which = |a: &[Value]| -> Res<usize> { Ok(self.0.message(&i.text(crate::jobs::need(a, 0)?)?)?) };
        Ok(Some(match low {
            "записать" | "write" => { let m = which(a)?; bytes(self.0.encode(m, &self.0.from_value(i, m, crate::jobs::need(a, 1)?)?)?) }
            "прочитать" | "read" => { let m = which(a)?; self.0.to_value(i, m, self.0.decode(&i.bytes_of(crate::jobs::need(a, 1)?)?, m)?)? }
            _ => return Ok(None),
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const TEXT: &str = "syntax = \"proto3\"; message A { int32 a = 1; string s = 2; A in = 3; repeated A many = 4; repeated sint64 z = 5; map<string, A> m = 6; map<int32, double> d = 7; bytes b = 8; oneof o { float f = 9; bool t = 10; A x = 11; } E e = 12; optional fixed64 q = 13; } enum E { NO = 0; YES = 1; }";
    fn pack() -> Package { Package::read(vec![Source { name: "a".into(), text: TEXT.into(), dir: None }]).unwrap() }
    #[test]
    fn random_bytes_break_nothing() {
        let p = pack();
        let m = p.message("A").unwrap();
        let good = p.encode(m, &p.from_json(r#"{"a":-5,"s":"ёж","in":{"a":1,"many":[{},{"a":2}]},"z":["-1","9223372036854775807"],"m":{"k":{"s":"x"}},"d":{"-1":0.1},"b":"AAEC","x":{"t":true},"e":"YES","q":"0"}"#, m).unwrap()).unwrap();
        // what is read and written again is the same
        assert_eq!(p.encode(m, &p.decode(&good, m).unwrap()).unwrap(), good);
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
        let mut fine = 0;
        for k in 0..300_000 {
            let mut b: Vec<u8> = if k % 2 == 0 { (0..next() % 64).map(|_| next() as u8).collect() } else { good.clone() };
            if k % 2 == 1 { for _ in 0..1 + next() % 3 { let n = b.len() as u64; b[(next() % n) as usize] = next() as u8 } }
            if let Ok(v) = p.decode(&b, m) { fine += 1; let b = p.encode(m, &v).unwrap(); let _ = p.json(m, &v); assert_eq!(p.encode(m, &p.decode(&b, m).unwrap()).unwrap(), b) }
        }
        assert!(fine > 1000, "{fine}");
    }
    #[test]
    fn depth_and_size_have_limits() {
        let p = pack();
        let m = p.message("A").unwrap();
        let nest = |n: usize| { let mut b = vec![]; for _ in 0..n { let mut o = vec![]; head(&mut o, 3, 2); varint(&mut o, b.len() as u64); o.extend(b); b = o } b };
        assert!(p.decode(&nest(DEEP), m).is_ok() && p.decode(&nest(DEEP + 1), m).unwrap_err().contains("вложенность"));
        // groups that nobody closes, and one that is closed
        assert!(p.decode(&vec![0xA3, 6].repeat(1_000_000), m).unwrap_err().contains("вложенность"));
        assert!(p.decode(&[0xA3, 6, 8, 1, 0xA4, 6, 8, 7], m) == Ok(P::Msg(vec![(0, P::Num(7.into()))])));
        // three million empty messages of two bytes are six million bytes, and fields nobody has set are counted later
        assert!(p.decode(&[0x22, 0].repeat(MOST + 1), m).unwrap_err().contains("слишком много"));
        assert!(p.from_json(&format!("{}{}", "{\"in\":".repeat(5000), "}".repeat(5000)), m).is_err());
        assert!(Package::read(vec![Source { name: "a".into(), text: format!("syntax = \"proto3\"; {}", "message A {".repeat(100_000)), dir: None }]).is_err());
    }
    #[test]
    fn broken_texts_break_nothing() {
        let c: Vec<char> = TEXT.chars().collect();
        for k in 0..c.len() { for t in [c[..k].iter().collect::<String>(), c[..k].iter().chain(&c[k + 1..]).collect(), c[..k].iter().chain(&['{']).chain(&c[k..]).collect()] { let _ = Package::read(vec![Source { name: "a".into(), text: t, dir: None }]); } }
    }
}
