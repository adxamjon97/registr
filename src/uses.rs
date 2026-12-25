//! Where an object is used: `НайтиПоСсылкам`, and `УдалитьОбъекты`, which leaves what others still refer to.
use crate::db::{self, Sql};
use crate::interp::{truth, Interp, Res};
use crate::meta::{Field, Kind, Role};
use crate::objects::{Col, Obj, Table};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashSet;

type Id = (usize, [u8; 16]);
/// One place: what is used, the object it is used in (`None`: a register nothing writes to, or a constant), a value for the module, the metadata.
struct Use { what: Id, by: Option<Id>, data: Value, meta: usize }
fn id(v: &Value) -> Option<Id> { if let Value::Ref(m, i) = v { Some((*m, *i)) } else { None } }
fn list(a: Option<&Value>, what: &str) -> Res<Vec<Id>> {
    let Some(Value::Obj(o)) = a else { return Err(format!("{what}: нужен массив ссылок").into()) };
    let o = if let Obj::Fixed(x) = &**o { x } else { o };
    let Obj::Array(v) = &**o else { return Err(format!("{what}: нужен массив ссылок").into()) };
    let mut seen = HashSet::new();
    v.borrow().iter().map(|v| id(v).ok_or_else(|| format!("{what}: в массиве не только ссылки").into())).filter(|x: &Res<Id>| x.as_ref().map_or(true, |x| x.1 != [0; 16] && seen.insert(*x))).collect()
}
fn table(cols: &[&str], rows: Vec<Vec<Value>>) -> Table {
    let t = Table::default();
    t.cols.borrow_mut().extend(cols.iter().map(|n| { let s = crate::lexer::Sym::new(n); Col { name: s.name, low: s.low, ty: Default::default() } }));
    for r in rows { t.push(r); }
    t
}

impl Interp {
    pub(crate) fn uses_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted") && !matches!(v, Value::Undefined));
        Some(match low {
            "найтипоссылкам" | "findbyref" => (|| {
                let what = list(arg(0), "НайтиПоСсылкам")?;
                if arg(2).is_some() { return Err("НайтиПоСсылкам: параметр «ВключитьОбъекты» пока не поддерживается".into()) }
                let only = arg(1).map(|v| self.meta_arg(v)).transpose()?;
                let not = arg(3).map(|v| self.meta_arg(v)).transpose()?.unwrap_or_default();
                let found = self.uses(&what, &|m| only.as_ref().is_none_or(|o| o.contains(&m)) && !not.contains(&m))?;
                Ok(Value::obj(Obj::Table(self.told(found))))
            })(),
            "найтипомеченныенаудаление" | "findmarkedfordeletion" => (|| {
                let mut v = vec![];
                for (_, m) in self.cfg.objects.iter().enumerate().filter(|(n, m)| m.kind.stored() && m.field("пометкаудаления").is_some() && self.can("read", *n)) {
                    v.extend(self.look(&format!("\"{}\" WHERE \"ПометкаУдаления\" = ?1", m.table()), &m.fields[..1], &[db::store(&self.cfg, &crate::meta::Ty::boolean(), &Value::Bool(true))?])?.into_iter().flatten());
                }
                Ok(Value::obj(Obj::Array(RefCell::new(v))))
            })(),
            "удалитьобъекты" | "deleteobjects" => (|| {
                let what = list(arg(0), "УдалитьОбъекты")?;
                let mut kept = vec![];
                if arg(1).map_or(Ok(true), truth)? {
                    // nothing may be hidden from the check, whoever deletes
                    let mut all = self.freely(|| self.uses(&what, &|_| true))?;
                    let mut gone: HashSet<Id> = what.iter().copied().collect();
                    // one that stays holds what it refers to, and so on
                    loop {
                        let (hold, rest): (Vec<Use>, Vec<Use>) = all.into_iter().partition(|u| u.by.is_none_or(|b| !gone.contains(&b)));
                        all = rest;
                        if hold.is_empty() { break }
                        for u in &hold { gone.remove(&u.what); }
                        kept.extend(hold);
                    }
                    self.atomic(|| what.iter().filter(|x| gone.contains(x)).try_for_each(|x| self.delete_one(x)))?;
                } else { self.atomic(|| what.iter().try_for_each(|x| self.delete_one(x)))? }
                if let Some(Value::Obj(o)) = arg(2) {
                    let Obj::Table(t) = &**o else { return Err("УдалитьОбъекты: третий параметр должен быть таблицей значений".into()) };
                    let new = self.told(kept);
                    *t.cols.borrow_mut() = new.cols.take();
                    *t.rows.borrow_mut() = vec![];
                    for r in new.rows.borrow().iter() { if let Obj::Row(_, c) = &**r { t.push(c.borrow().clone()); } }
                }
                Ok(Value::Undefined)
            })(),
            _ => return None,
        })
    }
    fn delete_one(&self, x: &Id) -> Res<()> {
        let o = self.call_method(&Value::Ref(x.0, x.1), "ПолучитьОбъект", vec![])?;
        if !matches!(o, Value::Undefined) { self.call_method(&o, "Удалить", vec![])?; }
        Ok(())
    }
    fn told(&self, v: Vec<Use>) -> Table { table(&["Ссылка", "Данные", "Метаданные"], v.into_iter().map(|u| vec![Value::Ref(u.what.0, u.what.1), u.data, self.meta_value(u.meta)]).collect()) }
    /// Every place where these are used, in the order of the configuration. An object that refers to itself does not count.
    fn uses(&self, what: &[Id], wanted: &dyn Fn(usize) -> bool) -> Res<Vec<Use>> {
        let mut out: Vec<Use> = vec![];
        let mut seen: HashSet<(Id, usize, Vec<Vec<u8>>)> = HashSet::new();
        for (n, m) in self.cfg.objects.iter().enumerate() {
            if matches!(m.kind, Kind::Enum | Kind::Report | Kind::Processor | Kind::Journal) || !wanted(n) || !self.can("read", n) { continue }
            let recorder = m.fields.iter().find(|f| f.low == "регистратор");
            // what names a place: the object itself, the document that has written, or all dimensions
            let own: Vec<Field> = if m.kind.stored() { vec![m.fields[0].clone()] } else if let Some(r) = recorder { vec![r.clone()] } else { m.fields.iter().filter(|f| f.role == Role::Dim || f.low == "период").cloned().collect() };
            let tables = std::iter::once((m.table(), &m.fields)).chain(m.tabs.iter().map(|t| (format!("{}_{}", m.table(), t.name), &t.fields)));
            for (t, fields) in tables {
                for f in fields.iter().filter(|f| !matches!(f.low.as_str(), "ссылка" | "регистратор")) {
                    let fit: Vec<&Id> = what.iter().filter(|w| f.ty.any && !f.ty.store || f.ty.refs.contains(&w.0)).collect();
                    for part in fit.chunks(500) {
                        let p = part.iter().map(|w| Ok(db::store(&self.cfg, &f.ty, &Value::Ref(w.0, w.1))?)).collect::<Res<Vec<Sql>>>()?;
                        let marks: Vec<String> = (1..=p.len()).map(|k| format!("?{k}")).collect();
                        let mut cols = own.clone();
                        cols.push(f.clone());
                        for r in self.look(&format!("\"{t}\" WHERE \"{}\" IN ({})", f.name, marks.join(", ")), &cols, &p)? {
                            let (Some(w), Some(key)) = (r.last().and_then(id), r.get(..own.len())) else { continue };
                            let by = if m.kind.stored() || recorder.is_some() { id(&key[0]) } else { None };
                            if by == Some(w) { continue }
                            // a document is told about once, however many of its rows have it
                            let place = own.iter().zip(key).map(|(f, v)| Ok(match db::store(&self.cfg, &f.ty, v)? { Sql::Blob(b) => b, x => format!("{x:?}").into_bytes() })).collect::<Res<Vec<_>>>()?;
                            if !seen.insert((w, n, place)) { continue }
                            let data = match (by, m.kind) {
                                (Some(b), _) => Value::Ref(b.0, b.1),
                                (None, Kind::Constant) => Value::Undefined,
                                _ => { let s = RefCell::new(vec![]); for (f, v) in own.iter().zip(key) { crate::interp::struct_put(&s, &f.name, v.clone())? } Value::obj(Obj::Struct(s)) }
                            };
                            out.push(Use { what: w, by, data, meta: n });
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}
