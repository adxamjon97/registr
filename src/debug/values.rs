//! What the debugger shows of a value: its type and text, and its parts, asked for by portions.
use super::Frame;
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::parser::Expr;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// So many parts go at a time.
pub(super) const PORTION: usize = 100;

pub(super) fn cut(s: &str, most: usize) -> String { match s.char_indices().nth(most) { Some((at, _)) => format!("{}…", &s[..at]), None => s.into() } }

/// The type and the text of a value.
pub(super) fn show(i: &Interp, v: &Value) -> (String, String) {
    let cut = |s: String| cut(&s, 300);
    match v {
        Value::Obj(o) => {
            let ty = match &**o { Obj::Data(d) => { let m = &i.cfg.objects[d.meta]; format!("{}.{}", m.kind.ru(), m.name) } x => x.type_name().to_string() };
            (ty, count(o).map_or(String::new(), |n| format!("({n})")))
        }
        Value::Str(s) => ("Строка".into(), cut(format!("\"{}\"", s.replace('"', "\"\"")))),
        Value::Ref(m, _) => { let m = &i.cfg.objects[*m]; (format!("{}Ссылка.{}", m.kind.ru(), m.name), cut(i.text(v).unwrap_or_else(|x| x.to_string()))) }
        v => (match v { Value::Num(_) => "Число", Value::Bool(_) => "Булево", Value::Date(_) => "Дата", Value::Undefined => "Неопределено", Value::Null => "NULL", _ => "Значение" }.into(), match v { Value::Undefined => "Неопределено".into(), Value::Bool(b) => if *b { "Истина" } else { "Ложь" }.into(), v => cut(v.text()) }),
    }
}

/// How many elements a collection has.
fn count(o: &Obj) -> Option<usize> {
    Some(match o {
        Obj::Array(a) => a.borrow().len(), Obj::Struct(s) => s.borrow().len(), Obj::Map(m) => m.borrow().index.len(), Obj::Fixed(x) => return count(x),
        Obj::RecordSet(s) => s.rows.borrow().len(), Obj::Table(t) | Obj::Choice(t) => t.rows.borrow().len(), Obj::Branch(b) => b.rows.rows.borrow().len(),
        Obj::Result(r) => r.rows.len(), Obj::Selection { list, .. } => list.len(),
        _ => return None,
    })
}

/// Whether a value has parts to be shown.
pub(super) fn opens(i: &Interp, v: &Value) -> bool {
    match v {
        Value::Ref(m, id) => !i.cfg.objects[*m].kind.listed() && *id != [0; 16],
        Value::Obj(o) => count(o).map_or(matches!(&**o, Obj::KeyValue(..) | Obj::Record(_) | Obj::RecordManager(_) | Obj::Data(_) | Obj::Tree(_) | Obj::Leaf(_) | Obj::Row(..)), |n| n > 0),
        _ => false,
    }
}

/// A value that was shown and may be opened. `still`: a copy.
#[derive(Clone)]
pub(super) struct Held { v: Value, still: bool }
impl Held {
    pub(super) fn new(v: Value, still: bool) -> Self { Self { v, still } }

    /// How many parts there are, those from the number `from`, and whether what they hold are copies.
    pub(super) fn parts(&self, i: &Interp, from: usize, most: usize) -> (usize, Vec<(String, Value)>, bool) {
        let o = match &self.v {
            Value::Obj(o) => o,
            // a reference is read from the base when somebody wants to see it
            Value::Ref(m, _) => {
                let f = &i.cfg.objects[*m].fields;
                let list = f.iter().skip(from).take(most).map(|x| (x.name.clone(), i.get(&self.v, &x.low).unwrap_or_else(|x| Value::str(&x.text)))).collect();
                return (f.len(), list, false)
            }
            _ => return (0, vec![], false),
        };
        if let Some(all) = fields(i, o) { let n = all.len(); return (n, all.into_iter().skip(from).take(most).collect(), false) }

        let still = matches!(&**o, Obj::Result(_));
        let one = |k: usize| match &**o {
            Obj::Result(r) => r.rows.get(k).map(|c| (format!("[{k}]"), row(&r.cols, c))),
            Obj::Map(_) => match i.nth(&self.v, k).ok()?? { Value::Obj(x) => match &*x { Obj::KeyValue(key, v) => Some((show(i, key).1, v.clone())), _ => None }, _ => None },
            _ => i.nth(&self.v, k).ok().flatten().map(|x| (format!("[{k}]"), x)),
        };
        (count(o).unwrap_or(0), (from..from.saturating_add(most)).map_while(one).collect(), still)
    }

    /// Another value for the part number `at`.
    pub(super) fn put(&self, i: &Interp, f: &mut Frame, at: usize, v: Value) -> Res<()> {
        let Value::Obj(o) = &self.v else { return Err("Реквизит по ссылке только читается".into()) };
        if self.still || matches!(&**o, Obj::Result(_) | Obj::Selection { .. } | Obj::KeyValue(..) | Obj::Fixed(_)) { return Err("Это значение только читается".into()) }
        if let Some(all) = fields(i, o) {
            let (name, _) = all.get(at).ok_or("Нет такого значения")?;
            return i.set(&self.v, &name.to_lowercase(), v)
        }

        let key = match &**o {
            Obj::Map(_) => match i.nth(&self.v, at)? { Some(Value::Obj(x)) => match &*x { Obj::KeyValue(key, _) => key.clone(), _ => Value::Undefined }, _ => return Err("Нет такого значения".into()) },
            _ => Value::int(at as i64),
        };
        i.assign(f, &Expr::Index(Box::new(Expr::Const(self.v.clone())), Box::new(Expr::Const(key))), v)
    }
}

/// A row of a result of a query, as a structure.
fn row(cols: &[(String, crate::meta::Ty)], cells: &[Value]) -> Value {
    let s = RefCell::new(vec![]);
    cols.iter().zip(cells).for_each(|(c, v)| { let _ = crate::interp::struct_put(&s, &c.0, v.clone()); });
    Value::obj(Obj::Struct(s))
}

/// What a value with named parts is made of; `None`: its parts have numbers or keys.
fn fields(i: &Interp, o: &Rc<Obj>) -> Option<Vec<(String, Value)>> {
    let own = |m: usize, t: Option<usize>, f: &RefCell<Vec<Value>>| -> Vec<(String, Value)> { let m = &i.cfg.objects[m]; t.map_or(&m.fields, |t| &m.tabs[t].fields).iter().map(|x| x.name.clone()).zip(f.borrow().iter().cloned()).collect() };
    Some(match &**o {
        Obj::Struct(s) => s.borrow().iter().map(|n| (n.name.to_string(), n.value.clone())).collect(),
        Obj::Fixed(x) => return fields(i, x),
        Obj::KeyValue(k, v) => vec![("Ключ".into(), k.clone()), ("Значение".into(), v.clone())],
        Obj::Record(r) | Obj::RecordManager(r) => own(r.meta, r.tab, &r.fields),
        Obj::Data(d) => { let mut f = own(d.meta, None, &d.fields); f.extend(i.cfg.objects[d.meta].tabs.iter().map(|t| t.name.clone()).zip(d.tabs.iter().map(|t| Value::Obj(t.clone())))); f }
        Obj::Tree(t) => vec![("Строки".into(), Value::Obj(t.rows.clone()))],
        Obj::Leaf(l) => l.cols.borrow().iter().map(|c| c.name.to_string()).zip(l.cells.borrow().iter().cloned()).chain([("Строки".into(), Value::Obj(l.rows.clone()))]).collect(),
        Obj::Row(c, v) => c.borrow().iter().map(|c| c.name.to_string()).zip(v.borrow().iter().cloned()).collect(),
        Obj::Selection { rows, list, at } => match at.get().checked_sub(1).and_then(|k| list.get(k)) { Some(k) => rows.cols.iter().map(|c| c.0.clone()).zip(rows.rows[*k].iter().cloned()).collect(), None => vec![] },
        _ => return None,
    })
}
