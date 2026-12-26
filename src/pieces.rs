//! Small functions of the global context: names of types in XML (`XMLТип`), files cut into pieces and put together, a choice from a list of values.
use crate::form::Ask;
use crate::interp::{idx, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::xml::CFG;
use std::io::{Read, Write};

const XS: &str = "http://www.w3.org/2001/XMLSchema";
const CORE: &str = "http://v8.1c.ru/8.1/data/core";
/// Types that have the same name everywhere.
const PLAIN: &[(&str, &str, &str)] = &[
    ("строка", "string", XS), ("число", "decimal", XS), ("булево", "boolean", XS), ("дата", "dateTime", XS), ("двоичныеданные", "base64Binary", XS), ("null", "Null", CORE), ("неопределено", "Undefined", CORE), ("уникальныйидентификатор", "UUID", CORE),
    ("тип", "Type", CORE), ("описаниетипов", "TypeDescription", CORE), ("хранилищезначения", "ValueStorage", CORE), ("массив", "Array", CORE), ("структура", "Structure", CORE), ("соответствие", "Map", CORE), ("фиксированныймассив", "FixedArray", CORE),
    ("фиксированнаяструктура", "FixedStructure", CORE), ("фиксированноесоответствие", "FixedMap", CORE), ("списокзначений", "ValueListType", CORE), ("таблицазначений", "ValueTable", CORE), ("деревозначений", "ValueTree", CORE), ("стандартныйпериод", "StandardPeriod", CORE),
];
const KIND: &str = "ТипДанныхXML";
fn made(name: &str, uri: &str) -> Value { Value::Sys(KIND.into(), format!("{name} {uri}").into()) }
/// `Новый ТипДанныхXML(Имя, Пространство)`
pub(crate) fn new_type(name: &str, uri: &str) -> Res { Ok(made(name, uri)) }
/// `ИмяТипа`, `URIПространстваИмен` of a `ТипДанныхXML`.
pub(crate) fn type_part(kind: &str, both: &str, low: &str) -> Option<Value> {
    let (name, uri) = both.split_once(' ').filter(|_| kind == KIND)?;
    Some(Value::str(match low { "имятипа" | "typename" => name, "uriпространстваимен" | "namespaceuri" => uri, _ => return None }))
}
impl Interp {
    fn xml_name(&self, t: &str) -> Res<Value> {
        if let Some(x) = PLAIN.iter().find(|x| x.0 == t) { return Ok(made(x.1, x.2)) }
        Ok(self.reference(t)?.map_or(Value::Undefined, |m| made(&self.xml_type(m, "Ref"), CFG)))
    }
    pub(crate) fn pieces(&self, low: &str, a: &[Value]) -> Res {
        let s = |i: usize| self.text(need(a, i)?);
        // the file must be one the module may touch
        let open = |p: &str| -> Res<()> { Ok(crate::allow::read(p)?) };
        let fail = |p: &str, x: std::io::Error| crate::interp::Exc::from(format!("{p}: {x}"));
        Ok(match low {
            "xmlтип" | "xmltype" => { let Value::Type(t) = need(a, 0)? else { return Err("XMLТип: нужен тип".into()) }; self.xml_name(t)? }
            "xmlтипзнч" | "xmltypeof" => { let Value::Type(t) = self.type_of(need(a, 0)?) else { return Ok(Value::Undefined) }; self.xml_name(&t)? }
            // of the type itself, or of its name and its space
            "изxmlтипа" | "fromxmltype" => {
                let (name, uri) = match need(a, 0)? { Value::Sys(k, x) if &**k == KIND => x.split_once(' ').map(|(n, u)| (n.to_string(), u.to_string())).unwrap_or_default(), _ => (s(0)?, given(a, 1).map_or(Ok(String::new()), |v| self.text(v))?) };
                let name = name.rsplit(':').next().unwrap_or("");
                if let Some(x) = PLAIN.iter().find(|x| x.1 == name && (uri.is_empty() || uri == x.2)) { return Ok(Value::Type(x.0.into())) }
                match self.xml_object(name) { Some((m, "Ref")) if uri.is_empty() || uri == CFG => self.type_of(&Value::Ref(m, [0; 16])), _ => Value::Undefined }
            }
            "разделитьфайл" | "splitfile" => {
                let (from, size) = (s(0)?, idx(need(a, 1)?)?);
                if size == 0 { return Err("РазделитьФайл: размер части должен быть больше нуля".into()) }
                open(&from)?;
                let name = std::path::Path::new(&from).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let to = match given(a, 2) { Some(d) => std::path::Path::new(&self.text(d)?).join(name).to_string_lossy().to_string(), None => from.clone() };
                let mut f = std::fs::File::open(&from).map_err(|x| fail(&from, x))?;
                let mut out = vec![];
                loop {
                    let p = format!("{to}.{:03}", out.len() + 1);
                    let mut part = (&mut f).take(size as u64);
                    let mut head = [0u8; 1];
                    if part.read(&mut head).map_err(|x| fail(&from, x))? == 0 { break }
                    crate::allow::write(&p)?;
                    let mut w = std::fs::File::create(&p).map_err(|x| fail(&p, x))?;
                    w.write_all(&head).and_then(|_| std::io::copy(&mut part, &mut w)).map_err(|x| fail(&p, x))?;
                    out.push(Value::str(&p));
                }
                Value::obj(Obj::Array(out.into()))
            }
            // the names one by one, or a mask of them: then they go in the order of the names
            "объединитьфайлы" | "mergefiles" => {
                let to = s(1)?;
                let mut names = vec![];
                match need(a, 0)? {
                    Value::Str(m) => { let found = self.file_function("найтифайлы", &[Value::Str(m.clone())]).unwrap_or(Ok(Value::Undefined))?; for i in 0.. { let Some(f) = self.nth(&found, i)? else { break }; names.push(self.text(&self.get(&f, "полноеимя")?)?) } names.sort() }
                    v => for i in 0.. { let Some(f) = self.nth(v, i)? else { break }; names.push(self.text(&f)?) }
                }
                crate::allow::write(&to)?;
                let mut w = std::fs::File::create(&to).map_err(|x| fail(&to, x))?;
                for n in names { open(&n)?; let mut f = std::fs::File::open(&n).map_err(|x| fail(&n, x))?; std::io::copy(&mut f, &mut w).map_err(|x| fail(&n, x))?; }
                Value::Undefined
            }
            // a person takes one item of the list; `Неопределено`: none
            "показатьвыборизменю" | "showchoosefrommenu" | "показатьвыборизсписка" | "showchoosefromlist" => { self.ask_item(need(a, 1)?, String::new(), need(a, 0)?)?; Value::Undefined }
            _ => return Err("Процедура или функция с указанным именем не определена".into()),
        })
    }
    /// Asks which item of a `СписокЗначений` a person wants; the handler gets the item itself.
    pub(crate) fn ask_item(&self, list: &Value, title: String, notify: &Value) -> Res<()> {
        let Value::Obj(l) = list else { return Err("Нужен список значений".into()) };
        if let Obj::Choice(t) = &**l { self.ask_choice(t, title, notify) } else { Err("Нужен список значений".into()) }
    }
    pub(crate) fn ask_choice(&self, t: &crate::objects::Table, title: String, notify: &Value) -> Res<()> {
        let mut buttons = vec![];
        for r in t.rows.borrow().iter() { if let Obj::Row(_, v) = &**r { let v = v.borrow(); let p = self.text(&v[1])?; buttons.push((Value::Obj(r.clone()), if p.is_empty() { self.text(&v[0])? } else { p })) } }
        buttons.push((Value::Undefined, "Отмена".into()));
        self.asks.borrow_mut().push(Ask::Question { text: String::new(), title, buttons, notify: notify.clone() });
        Ok(())
    }
}
