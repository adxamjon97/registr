//! `ЗначениеВСтрокуВнутр` and `ЗначениеИзСтрокиВнутр`: a value as a text in braces: `{"S","текст"}`, `{"N",5}`, `{"#",тип,…}`.
//! Plain values, arrays, structures and unique identifiers look as in 1C; what 1C writes in ways that are not described anywhere goes as bytes of `storage.rs` under a number of ours.
//! A reference that 1C wrote is read: its type stands in the XML of the object. `ЗначениеВФайл` and `ЗначениеИзФайла` keep the same text in a file.
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::value::{self, Value};
use std::cell::RefCell;

const ARRAY: &str = "51e7a0d2-530b-11d4-b98a-008048da3034";
const STRUCTURE: &str = "4238019d-7e49-4fc9-91db-b6b951d5cf8e";
const UUID: &str = "fc01b5df-97fe-449b-83d4-218a090e681e";
/// `ХранилищеЗначения` of Registr.
const OURS: &str = "7b1f0c52-9d3e-4c0a-8e61-5265676973e7";
/// `Роли` of a user; the number stands in the open text of 1С:БСП.
const ROLES: &str = "d6d05c81-8b72-4eef-96d3-f795c1424c29";
/// Of our own: nothing reads it back.
const USER: &str = "5f0b7a1c-6d2e-4c43-9b1a-0e7c5d8a2f64";
const BAD: &str = "Ошибка преобразования значения из строки";

/// The text in braces: words, texts in quotes and what is in braces inside.
#[derive(Debug)]
enum Part { Word(String), Text(String), List(Vec<Part>) }
struct Reader<'a> { s: std::iter::Peekable<std::str::Chars<'a>> }
impl Reader<'_> {
    fn blank(&mut self) { while self.s.next_if(|c| c.is_whitespace() || *c == '\u{feff}').is_some() {} }
    fn part(&mut self, deep: usize) -> Option<Part> {
        if deep > 200 { return None }
        self.blank();
        match self.s.peek()? {
            '{' => {
                self.s.next();
                let mut v = vec![];
                self.blank();
                if self.s.next_if_eq(&'}').is_some() { return Some(Part::List(v)) }
                loop { v.push(self.part(deep + 1)?); self.blank(); match self.s.next()? { ',' => {} '}' => return Some(Part::List(v)), _ => return None } }
            }
            '"' => { self.s.next(); let mut t = String::new(); loop { match self.s.next()? { '"' => if self.s.next_if_eq(&'"').is_none() { return Some(Part::Text(t)) } else { t.push('"') }, c => t.push(c) } } }
            _ => { let mut t = String::new(); while let Some(c) = self.s.next_if(|c| !matches!(c, ',' | '{' | '}')) { t.push(c) } Some(Part::Word(t.trim().into())) }
        }
    }
}
impl Interp {
    fn inner_text(&self, v: &Value, out: &mut String, deep: usize) -> Res<()> {
        if deep > 64 { return Err("Слишком глубокая вложенность значения".into()) }
        let quoted = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
        let other = |out: &mut String| -> Res<()> { *out += &format!("{{\"#\",{OURS},{{\"{}\"}}}}", self.store_new(v, true)?.iter().map(|b| format!("{b:02x}")).collect::<String>()); Ok(()) };
        match v {
            Value::Undefined => *out += "{\"U\"}", Value::Null => *out += "{\"L\"}", Value::Bool(b) => *out += if *b { "{\"B\",1}" } else { "{\"B\",0}" },
            Value::Num(n) => *out += &format!("{{\"N\",{}}}", n.normalize()), Value::Str(s) => *out += &format!("{{\"S\",{}}}", quoted(s)),
            Value::Date(d) => *out += &format!("{{\"D\",{}}}", value::date_text(*d, "yyyyMMddHHmmss")),
            Value::Sys(k, x) if &**k == "УникальныйИдентификатор" => *out += &format!("{{\"#\",{UUID},{x}}}"),
            Value::Obj(o) => match &**o {
                Obj::UserRoles(u) => {
                    let Obj::User(u) = &**u else { return other(out) };
                    let id = |n: &String| { let t = std::fs::read_to_string(self.cfg.root.join(format!("Roles/{n}.xml"))).unwrap_or_default(); let i = t.find("uuid=\"").map(|i| i + 6); i.and_then(|i| t.get(i..i + 36)).map_or_else(|| "00000000-0000-0000-0000-000000000000".to_string(), str::to_string) };
                    *out += &format!("{{\"#\",{ROLES},\n{{{}", u.rec.borrow().roles.len()); for n in &u.rec.borrow().roles { *out += &format!(",{}", id(n)) } *out += "}\n}";
                }
                Obj::User(u) => *out += &format!("{{\"#\",{USER},\n{{\"\"{}}}\n}}", self.user_line(u)),
                Obj::Array(l) => { *out += &format!("{{\"#\",{ARRAY},\n{{{}", l.borrow().len()); for v in l.borrow().iter() { *out += ",\n"; self.inner_text(v, out, deep + 1)? } *out += "\n}\n}" }
                Obj::Struct(s) => { *out += &format!("{{\"#\",{STRUCTURE},\n{{{}", s.borrow().len()); for n in s.borrow().iter() { *out += &format!(",\n{{\n{{\"S\",{}}},", quoted(&n.name)); self.inner_text(&n.value, out, deep + 1)?; *out += "}" } *out += "\n}\n}" }
                _ => other(out)?,
            },
            _ => other(out)?,
        }
        Ok(())
    }
    fn inner_value(&self, p: &Part) -> Option<Res> {
        let Part::List(l) = p else { return None };
        let [Part::Text(k), rest @ ..] = &l[..] else { return None };
        Some(Ok(match (k.as_str(), rest) {
            ("U", []) => Value::Undefined, ("L", []) => Value::Null, ("B", [Part::Word(w)]) => Value::Bool(w == "1"), ("N", [Part::Word(w)]) => Value::Num(w.parse().or_else(|_| rust_decimal::Decimal::from_scientific(w)).ok()?),
            ("S", [Part::Text(t)]) => Value::str(t), ("D", [Part::Word(w)]) => Value::Date(value::parse_date(w)?),
            ("#", [Part::Word(t), Part::Word(x)]) if t == UUID => value::uuid(&crate::meta::uuid(x)?),
            ("#", [Part::Word(t), Part::List(x)]) if t == ARRAY => { let mut v = vec![]; for p in x.get(1..)? { v.push(match self.inner_value(p)? { Ok(v) => v, e => return Some(e) }) } Value::obj(Obj::Array(RefCell::new(v))) }
            ("#", [Part::Word(t), Part::List(x)]) if t == STRUCTURE => {
                let s = RefCell::new(vec![]);
                for p in x.get(1..)? { let Part::List(p) = p else { return None }; let [n, v] = &p[..] else { return None }; let (n, v) = (match self.inner_value(n)? { Ok(n) => n, e => return Some(e) }, match self.inner_value(v)? { Ok(v) => v, e => return Some(e) }); if let Err(x) = crate::interp::struct_put(&s, &n.text(), v) { return Some(Err(x)) } }
                Value::obj(Obj::Struct(s))
            }
            ("#", [Part::Word(t), Part::List(x)]) if t == OURS => { let [Part::Text(h)] = &x[..] else { return None }; let b: Option<Vec<u8>> = h.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect(); return Some(self.store_value(&b?)) }
            ("#", [Part::Word(t), Part::Word(x)]) if crate::meta::uuid(t).is_some() && x.contains(':') => return Some(self.inner_ref(t, x)),
            ("#", [Part::Word(t), ..]) if ![UUID, ARRAY, STRUCTURE, OURS].contains(&&*t.to_lowercase()) && crate::meta::uuid(t).is_some() => return Some(Err(format!("{BAD}: вид значения {t} в открытом описании внутреннего текста 1С не раскрыт, он не поддерживается").into())),
            _ => return None,
        }))
    }
    /// `{"#",тип,59:b2d4…}`: the number of the table is of the base that wrote it, the rest is the identifier with its parts in the order of the base.
    fn inner_ref(&self, ty: &str, x: &str) -> Res {
        let h = x.split_once(':').map(|x| x.1).filter(|h| h.len() == 32 && h.is_ascii()).ok_or(BAD)?;
        let id = crate::meta::uuid(&[&h[24..], &h[20..24], &h[16..20], &h[..16]].concat()).ok_or(BAD)?;
        let tag = format!("<xr:TypeId>{}</xr:TypeId>", ty.to_lowercase());
        let of = |o: &crate::meta::MetaObj| {
            use std::io::Read;
            let mut t = vec![];
            std::fs::File::open(self.cfg.root.join(o.kind.folder()).join(format!("{}.xml", o.name))).ok()?.take(16 << 10).read_to_end(&mut t).ok()?;
            let t = String::from_utf8_lossy(&t);
            let r = t.split_once("category=\"Ref\">")?.1;
            r.split("</xr:GeneratedType>").next()?.to_lowercase().contains(&tag.to_lowercase()).then_some(())
        };
        let m = self.cfg.objects.iter().position(|o| of(o).is_some()).ok_or_else(|| format!("{BAD}: в конфигурации нет типа ссылки {ty}"))?;
        Ok(Value::Ref(m, id))
    }
    fn inner_read(&self, t: &str) -> Res {
        let mut r = Reader { s: t.chars().peekable() };
        let p = r.part(0).ok_or(BAD)?;
        r.blank();
        if r.s.peek().is_some() { return Err(BAD.into()) }
        self.inner_value(&p).ok_or(BAD)?
    }
    pub(crate) fn inner_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        (|| -> Res<Option<Value>> { Ok(Some(match low {
            "значениевстрокувнутр" | "valuetostringinternal" => { let mut t = String::new(); self.inner_text(crate::jobs::need(a, 0)?, &mut t, 0)?; Value::str(&t) }
            "значениеизстрокивнутр" | "valuefromstringinternal" => self.inner_read(&self.text(crate::jobs::need(a, 0)?)?)?,
            "значениевфайл" | "valuetofile" => {
                let p = self.text(crate::jobs::need(a, 0)?)?;
                let mut t = String::from('\u{feff}');
                self.inner_text(crate::jobs::need(a, 1)?, &mut t, 0)?;
                crate::allow::write(&p)?;
                std::fs::write(&p, t).map_err(|x| format!("{p}: {x}"))?;
                Value::Bool(true)
            }
            "значениеизфайла" | "valuefromfile" => {
                let p = self.text(crate::jobs::need(a, 0)?)?;
                crate::allow::read(&p)?;
                let t = std::fs::read(&p).map_err(|x| format!("{p}: {x}"))?;
                self.inner_read(std::str::from_utf8(&t).map_err(|_| format!("{p}: {BAD}"))?)?
            }
            _ => return Ok(None),
        })) })().transpose()
    }
}
