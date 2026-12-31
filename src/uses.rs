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
/// One place where an object is used, for a window: what it is in, its own words, the object to open.
#[derive(Clone, Debug)]
pub struct Place { pub what: Id, pub meta: usize, pub open: Option<Id>, pub text: String }
/// Objects marked for deletion: those that may go, and those that something else still needs, each with its places.
#[derive(Default)]
pub struct Marked { pub free: Vec<(Id, String)>, pub held: Vec<(Id, String, Vec<Place>)> }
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
            "найтипомеченныенаудаление" | "findmarkedfordeletion" => self.all_marked().map(|v| Value::obj(Obj::Array(RefCell::new(v)))),
            "удалитьобъекты" | "deleteobjects" => (|| {
                let what = list(arg(0), "УдалитьОбъекты")?;
                let mut kept = vec![];
                if arg(1).map_or(Ok(true), truth)? {
                    // nothing may be hidden from the check, whoever deletes
                    let gone;
                    (gone, kept) = self.freely(|| self.stay(&what))?;
                    self.atomic(|| what.iter().filter(|x| gone.contains(x)).try_for_each(|x| self.delete_one(x)))?;
                } else { self.atomic(|| what.iter().try_for_each(|x| self.delete_one(x)))? }
                if let Some(Value::Obj(o)) = arg(2) {
                    let Obj::Table(t) = &**o else { return Err("УдалитьОбъекты: третий параметр должен быть таблицей значений".into()) };
                    let new = self.told(kept);
                    let cols = std::mem::take(&mut *new.cols.borrow_mut());
                    *t.cols.borrow_mut() = cols;
                    *t.rows.borrow_mut() = vec![];
                    for r in new.rows.borrow().iter() { if let Obj::Row(_, c) = &**r { t.push(c.borrow().clone()); } }
                }
                Ok(Value::Undefined)
            })(),
            _ => return None,
        })
    }
    fn all_marked(&self) -> Res<Vec<Value>> {
        let mut v = vec![];
        for (_, m) in self.cfg.objects.iter().enumerate().filter(|(n, m)| m.kind.stored() && m.field("пометкаудаления").is_some() && self.can("read", *n)) {
            v.extend(self.look(&format!("\"{}\" WHERE \"ПометкаУдаления\" = ?1", m.table()), &m.fields[..1], &[db::store(&self.cfg, &crate::meta::Ty::boolean(), &Value::Bool(true))?])?.into_iter().flatten());
        }
        Ok(v)
    }
    /// Which of these may go together, and what keeps the others.
    fn stay(&self, what: &[Id]) -> Res<(HashSet<Id>, Vec<Use>)> {
        let (mut all, mut kept) = (self.uses(what, &|_| true)?, vec![]);
        let mut gone: HashSet<Id> = what.iter().copied().collect();
        // one that stays holds what it refers to, and so on
        loop {
            let (hold, rest): (Vec<Use>, Vec<Use>) = all.into_iter().partition(|u| u.by.is_none_or(|b| !gone.contains(&b)));
            all = rest;
            if hold.is_empty() { return Ok((gone, kept)) }
            for u in &hold { gone.remove(&u.what); }
            kept.extend(hold);
        }
    }
    fn place(&self, u: Use) -> Res<Place> {
        let text = match (&u.by, &u.data) {
            (Some(b), _) => self.text(&Value::Ref(b.0, b.1))?,
            (None, Value::Obj(o)) => if let Obj::Struct(s) = &**o { s.borrow().iter().map(|n| crate::ui::show(self, &n.value)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ") } else { String::new() },
            _ => String::new(),
        };
        // a constant has nothing but its name
        Ok(Place { what: u.what, meta: u.meta, open: u.by, text: if text.is_empty() { crate::ui::title(self, u.meta) } else { text } })
    }
    /// For a window: everything that has this object, as far as the user may see it.
    pub fn places(&self, what: Id) -> Res<Vec<Place>> { self.uses(&[what], &|_| true)?.into_iter().map(|u| self.place(u)).collect() }
    /// For the window of an administrator: what is marked, and what of it may go.
    pub fn marked_objects(&self) -> Res<Marked> {
        self.admin()?;
        self.freely(|| {
            let what: Vec<Id> = self.all_marked()?.iter().filter_map(id).collect();
            let (gone, kept) = self.stay(&what)?;
            let mut places: std::collections::HashMap<Id, Vec<Place>> = Default::default();
            for u in kept { let p = self.place(u)?; places.entry(p.what).or_default().push(p) }
            let mut m = Marked::default();
            for x in what { let t = self.text(&Value::Ref(x.0, x.1))?; if gone.contains(&x) { m.free.push((x, t)) } else { m.held.push((x, t, places.remove(&x).unwrap_or_default())) } }
            Ok(m)
        })
    }
    /// Deletes those that nothing else needs at this moment; says how many went.
    pub fn delete_marked(&self, what: &[Id]) -> Res<usize> {
        self.admin()?;
        let mut n = 0;
        self.atomic(|| { let gone = self.freely(|| self.stay(what))?.0; n = gone.len(); what.iter().filter(|x| gone.contains(x)).try_for_each(|x| self.delete_one(x)) })?;
        Ok(n)
    }
    /// Marks an object for deletion, or takes the mark off; says which.
    pub fn turn_mark(&self, x: Id) -> Res<bool> {
        let o = self.call_method(&Value::Ref(x.0, x.1), "ПолучитьОбъект", vec![])?;
        if matches!(o, Value::Undefined) { return Err("Объект уже удалён".into()) }
        let on = !truth(&self.get(&o, "пометкаудаления")?)?;
        self.call_method(&o, "УстановитьПометкуУдаления", vec![Value::Bool(on)])?;
        Ok(on)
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
        let sought: HashSet<Id> = what.iter().copied().collect();
        let mut seen: HashSet<(Id, usize, Vec<Vec<u8>>)> = HashSet::new();
        for (n, m) in self.cfg.objects.iter().enumerate() {
            if matches!(m.kind, Kind::Enum | Kind::Points | Kind::Report | Kind::Processor | Kind::Journal) || !wanted(n) || !self.can("read", n) { continue }
            let recorder = m.fields.iter().find(|f| f.low == "регистратор");
            // what names a place: the object itself, the document that has written, or all dimensions
            let own: Vec<Field> = if m.kind.stored() { vec![m.fields[0].clone()] } else if let Some(r) = recorder { vec![r.clone()] } else { m.fields.iter().filter(|f| f.role == Role::Dim || f.low == "период").cloned().collect() };
            let tables = std::iter::once((m.table(), &m.fields)).chain(m.tabs.iter().map(|t| (format!("{}_{}", m.table(), t.name), &t.fields)));
            for (t, fields) in tables {
                // one pass over a table, however many of its fields may hold them: an index for each would make every write twice as slow
                let fit: Vec<(&Field, Vec<&Id>)> = fields.iter().filter(|f| !matches!(f.low.as_str(), "ссылка" | "регистратор")).map(|f| (f, what.iter().filter(|w| f.ty.any && !f.ty.store || f.ty.refs.contains(&w.0)).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect();
                for part in fit.chunks(16) {
                    for k in 0..part.iter().map(|x| x.1.len().div_ceil(200)).max().unwrap_or(0) {
                        let (mut p, mut w) = (vec![], vec![]);
                        for (f, ids) in part {
                            let from = p.len();
                            for x in ids.iter().skip(k * 200).take(200) { p.push(db::store(&self.cfg, &f.ty, &Value::Ref(x.0, x.1))?) }
                            if p.len() > from { w.push(format!("\"{}\" IN ({})", f.name, (from + 1..=p.len()).map(|k| format!("?{k}")).collect::<Vec<_>>().join(", "))) }
                        }
                        let mut cols = own.clone();
                        cols.extend(part.iter().map(|x| x.0.clone()));
                        for r in self.look(&format!("\"{t}\" WHERE {}", w.join(" OR ")), &cols, &p)? {
                            let (key, vals) = r.split_at(own.len());
                            let by = if m.kind.stored() || recorder.is_some() { id(&key[0]) } else { None };
                            // a document is told about once, however many of its rows have it
                            let place = own.iter().zip(key).map(|(f, v)| Ok(match db::store(&self.cfg, &f.ty, v)? { Sql::Blob(b) => b, x => format!("{x:?}").into_bytes() })).collect::<Res<Vec<_>>>()?;
                            for w in vals.iter().filter_map(id).filter(|w| sought.contains(w) && by != Some(*w)) {
                                if !seen.insert((w, n, place.clone())) { continue }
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
        }
        Ok(out)
    }
}
