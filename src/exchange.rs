//! Exchange plans: registration of changes (`ЗарегистрироватьИзменения`, `ВыбратьИзменения`, `УдалитьРегистрациюИзменений`,
//! registration by the content of a plan when an object is written), `ЗаписьСообщенияОбмена` and `ЧтениеСообщенияОбмена`.
//! Each object of the content of a plan has a table `<таблица>_Изменения`: the node, the number of the message it went with
//! (NULL until it is selected), and the key: the reference, the recorder, or the fields of the main filter of an independent
//! information register (none: the whole register is one change). Written from the public description of the language,
//! not compared with a real base.
use crate::db::{self, Sql};
use crate::interp::{Interp, Res};
use crate::meta::{std_field, Config, Field, Kind, MetaObj, Ty};
use crate::objects::*;
use crate::value::Value;
use crate::xml::{Node, CORE, XS, XSI};
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The namespace of a message of exchange, as remembered.
pub const NS: &str = "http://www.1c.ru/e1c/exchange";

pub(crate) fn changes_table(m: &MetaObj) -> String { format!("{}_Изменения", m.table()) }
/// The fields that name what changed. `None`: changes of such objects are not registered.
fn key_fields(m: &MetaObj) -> Option<Vec<Field>> {
    Some(match m.kind {
        k if k.stored() => vec![m.fields[0].clone()],
        Kind::Constant => vec![],
        Kind::Accum | Kind::Info | Kind::Ledger | Kind::Calc => match m.field("регистратор") {
            Some(i) => vec![m.fields[i].clone()],
            None if m.kind == Kind::Info => m.main_filter.iter().filter_map(|n| m.field(n).map(|i| m.fields[i].clone())).collect(),
            None => return None,
        },
        _ => return None,
    })
}
/// The table of changes of an object: the node, the number of the message, the key. `None`: no exchange plan has the object.
pub fn changes_fields(cfg: &Config, i: usize) -> Option<Vec<Field>> {
    let plans: Vec<usize> = cfg.objects.iter().enumerate().filter(|(_, p)| p.kind == Kind::Exchange && p.content.iter().any(|c| c.0 == i)).map(|(p, _)| p).collect();
    if plans.is_empty() { return None; }
    let mut f = vec![std_field("Узел", Ty::refs(plans)), std_field("НомерСообщения", Ty::num(0))];
    f.extend(key_fields(&cfg.objects[i])?);
    Some(f)
}
fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
fn need(a: &[Value], i: usize) -> Res<&Value> { given(a, i).ok_or_else(|| "Недостаточно фактических параметров".into()) }
fn number(v: &Value) -> Res<Decimal> { match v { Value::Num(n) => Ok(*n), _ => Err("Нужен номер сообщения".into()) } }
fn int(v: &Value) -> i64 { match v { Value::Num(n) => rust_decimal::prelude::ToPrimitive::to_i64(n).unwrap_or(0), _ => 0 } }
/// `Отправитель` and `Получатели` of `ОбменДанными`.
fn parts(ex: &Rc<Obj>) -> (Value, Vec<Value>, bool) {
    let Obj::Struct(s) = &**ex else { return (Value::Undefined, vec![], true) };
    let s = s.borrow();
    let sender = s.iter().find(|n| &*n.low == "отправитель").map_or(Value::Undefined, |n| n.value.clone());
    let (listed, auto) = match s.iter().find(|n| &*n.low == "получатели").map(|n| &n.value) { Some(Value::Obj(o)) => match &**o { Obj::Recipients(n, a) => (n.borrow().clone(), a.get()), _ => (vec![], true) }, _ => (vec![], true) };
    (sender, listed, auto)
}

/// `ЗаписьСообщенияОбмена`
pub struct MsgWriter { writer: Option<Rc<Obj>>, plan: usize, node: Value, number: i64 }
impl MsgWriter { pub fn new() -> MsgWriter { MsgWriter { writer: None, plan: 0, node: Value::Undefined, number: 0 } } }
/// `ЧтениеСообщенияОбмена`
pub struct MsgReader { reader: Option<Rc<Obj>>, plan: usize, sender: Value, number: i64, received: i64 }
impl MsgReader { pub fn new() -> MsgReader { MsgReader { reader: None, plan: 0, sender: Value::Undefined, number: 0, received: 0 } } }

impl Interp {
    /// Plans that have the object in their content, with the flag of registration by itself.
    fn plans_of(&self, meta: usize) -> Vec<(usize, bool)> { self.cfg.objects.iter().enumerate().filter(|(_, p)| p.kind == Kind::Exchange).filter_map(|(p, o)| o.content.iter().find(|c| c.0 == meta).map(|c| (p, c.1))).collect() }
    /// All nodes of a plan but this one.
    fn other_nodes(&self, plan: usize) -> Res<Vec<Value>> { let m = self.meta(plan); Ok(self.select(&format!("\"{}\" WHERE \"ЭтотУзел\" = FALSE", m.table()), &m.fields[..1], &[])?.into_iter().map(|mut r| r.remove(0)).collect()) }
    fn node_field(&self, plan: usize, node: &Value, low: &str) -> Res<Value> {
        let (Value::Ref(_, id), Some(i)) = (node, self.meta(plan).field(low)) else { return Ok(Value::Undefined) };
        Ok(self.read(plan, id)?.map_or(Value::Undefined, |mut r| r.swap_remove(i)))
    }
    /// A node by its code.
    fn node_by_code(&self, plan: usize, code: &str) -> Res<Option<Value>> {
        let m = self.meta(plan);
        let f = &m.fields[m.field("код").ok_or("У плана обмена нет кода")?];
        Ok(self.select(&format!("\"{}\" WHERE \"Код\" = ?1", m.table()), &m.fields[..1], &[db::store(&self.cfg, &f.ty, &db::fit(&f.ty, &Value::str(code)))?])?.pop().map(|mut r| r.remove(0)))
    }

    /// Registration by the content of the plans when an object is written or deleted: for every node but this one and
    /// `ОбменДанными.Отправитель`, or for `Получатели` only when `АвтоЗаполнение` is off.
    pub(crate) fn auto_register(&self, meta: usize, keys: &[Vec<Value>], ex: &Rc<Obj>) -> Res<()> {
        let plans = self.plans_of(meta);
        if plans.is_empty() || keys.is_empty() { return Ok(()); }
        let (sender, listed, fill) = parts(ex);
        for (plan, auto) in plans {
            let mut nodes: Vec<Value> = listed.iter().filter(|n| matches!(n, Value::Ref(p, _) if *p == plan)).cloned().collect();
            if auto && fill { for n in self.other_nodes(plan)? { if !nodes.iter().any(|x| x.eq(&n)) { nodes.push(n) } } }
            for n in nodes {
                if n.eq(&sender) { continue; }
                for k in keys { self.register(plan, &n, meta, k, true)?; }
            }
        }
        Ok(())
    }
    /// Puts a change of an object for a node, or takes it off. A change that is put again waits for the next message.
    fn register(&self, plan: usize, node: &Value, meta: usize, key: &[Value], on: bool) -> Res<()> {
        let (m, p) = (self.meta(meta), self.meta(plan));
        if !p.content.iter().any(|c| c.0 == meta) { return Err(format!("Объект «{}» не входит в состав плана обмена «{}»", m.name, p.name).into()); }
        let fields = changes_fields(&self.cfg, meta).ok_or_else(|| format!("Регистрация изменений для «{}» не поддерживается", m.name))?;
        let t = changes_table(m);
        let keyf = &fields[2..];
        if key.len() != keyf.len() { return Err(format!("Ключ изменения «{}»: нужно значений: {}", m.name, keyf.len()).into()); }
        let mut v = vec![db::to_sql(&self.cfg, node)?];
        let mut w = vec!["\"Узел\" = ?1".to_string()];
        for (f, x) in keyf.iter().zip(key) { v.push(db::store(&self.cfg, &f.ty, &db::fit(&f.ty, x))?); w.push(format!("\"{}\" = ?{}", f.name, v.len())); }
        let w = w.join(" AND ");
        self.db.lock(&t)?;
        let there = !self.db.rows(&format!("SELECT 1 FROM \"{t}\" WHERE {w}"), &v)?.is_empty();
        match (on, there) {
            (true, true) => { self.db.run(&format!("UPDATE \"{t}\" SET \"НомерСообщения\" = NULL WHERE {w}"), &v)?; }
            (true, false) => {
                let names: Vec<String> = fields.iter().filter(|f| f.name != "НомерСообщения").map(|f| format!("\"{}\"", f.name)).collect();
                let q: Vec<String> = (1..=v.len()).map(|i| format!("?{i}")).collect();
                self.db.run(&format!("INSERT INTO \"{t}\"({}) VALUES({})", names.join(","), q.join(",")), &v)?;
            }
            (false, true) => { self.db.run(&format!("DELETE FROM \"{t}\" WHERE {w}"), &v)?; }
            _ => {}
        }
        Ok(())
    }
    /// The keys of a record set: the recorder, or the fields of the main filter from the filter; one that the filter
    /// does not fix is taken from the records (assumption).
    pub(crate) fn set_keys(&self, s: &RecordSet) -> Res<Vec<Vec<Value>>> {
        let m = self.meta(s.meta);
        let Some(f) = key_fields(m) else { return Ok(vec![]) };
        let filter = s.filter.borrow();
        let fixed: Vec<Option<Value>> = f.iter().map(|k| m.field(&k.low).and_then(|i| filter.iter().find(|x| x.0 == i).map(|x| x.1.clone()))).collect();
        if fixed.iter().all(Option::is_some) { return Ok(vec![fixed.into_iter().flatten().collect()]); }
        let mut out: Vec<Vec<Value>> = vec![];
        for r in s.rows.borrow().iter() {
            let Obj::Record(r) = &**r else { continue };
            let k: Vec<Value> = f.iter().zip(&fixed).map(|(f, x)| x.clone().unwrap_or_else(|| self.row_get(r, &f.low).unwrap_or(Value::Undefined))).collect();
            if !out.iter().any(|o| o.iter().zip(&k).all(|(a, b)| a.eq(b))) { out.push(k) }
        }
        Ok(out)
    }
    /// What `Данные` of a registration names: metadata objects with the keys of their changes.
    fn change_keys(&self, data: &Value) -> Res<Vec<(usize, Vec<Value>)>> {
        Ok(match data {
            Value::Ref(m, id) => { if *id == [0; 16] { return Err("Пустая ссылка: регистрировать нечего".into()); } vec![(*m, vec![data.clone()])] }
            Value::Sys(k, path) if &**k == crate::metadata::META => { let m = self.meta_by_path(path).ok_or_else(|| format!("Объект метаданных «{path}» не найден"))?; self.all_keys(m)?.into_iter().map(|k| (m, k)).collect() }
            Value::Obj(o) => match &**o {
                Obj::Data(d) if self.meta(d.meta).kind == Kind::Constant => vec![(d.meta, vec![])],
                Obj::Data(d) if self.meta(d.meta).kind.stored() => { if d.is_new.get() { return Err("Объект ещё не записан: регистрировать нечего".into()); } vec![(d.meta, vec![Value::Ref(d.meta, d.id.get())])] }
                Obj::RecordSet(s) if s.tab.is_none() => self.set_keys(s)?.into_iter().map(|k| (s.meta, k)).collect(),
                Obj::RecordManager(r) => { let f = key_fields(self.meta(r.meta)).unwrap_or_default(); vec![(r.meta, f.iter().map(|f| self.row_get(r, &f.low).unwrap_or(Value::Undefined)).collect())] }
                Obj::Deletion(r) => self.change_keys(r)?,
                Obj::Array(a) => { let mut out = vec![]; for v in a.borrow().iter() { out.extend(self.change_keys(v)?) } out }
                Obj::MetaList(l) => { let mut out = vec![]; for p in l { out.extend(self.change_keys(&crate::metadata::value(p))?) } out }
                o => return Err(format!("Нельзя зарегистрировать изменения для «{}»", o.type_name()).into()),
            },
            _ => return Err("Данные регистрации: нужен объект, набор записей, ссылка, удаление объекта, объект метаданных или массив".into()),
        })
    }
    /// The keys of everything of an object that is in the base.
    fn all_keys(&self, meta: usize) -> Res<Vec<Vec<Value>>> {
        let m = self.meta(meta);
        let f = key_fields(m).ok_or_else(|| format!("Регистрация изменений для «{}» не поддерживается", m.name))?;
        if f.is_empty() { return Ok(vec![vec![]]); }
        let cols: Vec<String> = f.iter().map(|f| format!("\"{}\"", f.name)).collect();
        self.select(&format!("(SELECT DISTINCT {} FROM \"{}\") AS q", cols.join(", "), m.table()), &f, &[])
    }
    /// Nodes of an argument: one or an array; each is checked to be of the plan, saved, and not this node.
    fn nodes_arg(&self, plan: Option<usize>, v: &Value) -> Res<Vec<(usize, Value)>> {
        match v {
            Value::Ref(p, id) if self.meta(*p).kind == Kind::Exchange => {
                if *id == [0; 16] { return Err("Пустая ссылка на узел плана обмена".into()); }
                if plan.is_some_and(|x| x != *p) { return Err(format!("Узел другого плана обмена: «{}»", self.meta(*p).name).into()); }
                if self.read(*p, id)?.is_none() { return Err("Узел плана обмена не найден".into()); }
                if self.this_node(*p)?.is_some_and(|t| t.eq(v)) { return Err("Для этого узла (ЭтотУзел) изменения не регистрируются".into()); }
                Ok(vec![(*p, v.clone())])
            }
            Value::Obj(o) => match &**o { Obj::Array(a) => { let mut out = vec![]; for x in a.borrow().iter() { out.extend(self.nodes_arg(plan, x)?) } Ok(out) } _ => Err("Нужен узел плана обмена или массив узлов".into()) },
            _ => Err("Нужен узел плана обмена или массив узлов".into()),
        }
    }
    /// Metadata objects of an argument: one, an array or a collection.
    pub(crate) fn meta_arg(&self, v: &Value) -> Res<Vec<usize>> {
        match v {
            Value::Sys(k, path) if &**k == crate::metadata::META => Ok(vec![self.meta_by_path(path).ok_or_else(|| format!("Объект метаданных «{path}» не найден"))?]),
            Value::Obj(o) => match &**o {
                Obj::Array(a) => { let mut out = vec![]; for x in a.borrow().iter() { out.extend(self.meta_arg(x)?) } Ok(out) }
                Obj::MetaList(l) => Ok(l.iter().filter_map(|p| self.meta_by_path(p)).collect()),
                _ => Err("Отбор выборки изменений: нужен объект метаданных или массив".into()),
            },
            _ => Err("Отбор выборки изменений: нужен объект метаданных или массив".into()),
        }
    }
    /// Takes the changes of a node with the number of the message: all that are registered, sent before or not.
    fn select_changes(&self, plan: usize, node: &Value, n: Decimal, only: Option<Vec<usize>>) -> Res<Vec<(usize, Vec<Value>)>> {
        let mut out = vec![];
        let nb = db::to_sql(&self.cfg, node)?;
        for (m, _) in self.meta(plan).content.iter() {
            if only.as_ref().is_some_and(|o| !o.contains(m)) { continue; }
            let Some(f) = changes_fields(&self.cfg, *m) else { continue };
            let t = changes_table(self.meta(*m));
            self.db.run(&format!("UPDATE \"{t}\" SET \"НомерСообщения\" = ?2 WHERE \"Узел\" = ?1"), &[nb.clone(), Sql::Num(n)])?;
            if f.len() == 2 { for _ in self.db.rows(&format!("SELECT 1 FROM \"{t}\" WHERE \"Узел\" = ?1"), &[nb.clone()])? { out.push((*m, vec![])) } continue; }
            // the same order every time: the platform promises none
            let order: Vec<String> = f[2..].iter().map(|x| format!("\"{}\"", x.name)).collect();
            for k in self.select(&format!("\"{t}\" WHERE \"Узел\" = ?1 ORDER BY {}", order.join(", ")), &f[2..], &[nb.clone()])? { out.push((*m, k)) }
        }
        Ok(out)
    }
    /// Methods of `ПланыОбмена` (`plan` is None) and of the manager of a plan.
    pub(crate) fn exchange_call(&self, plan: Option<usize>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "зарегистрироватьизменения" | "recordchanges" => {
                let nodes = self.nodes_arg(plan, need(a, 0)?)?;
                let keys = self.change_keys(need(a, 1)?)?;
                self.atomic(|| { for (p, n) in &nodes { for (m, k) in &keys { self.register(*p, n, *m, k, true)? } } Ok(()) })?;
                Value::Undefined
            }
            "изменениезарегистрировано" | "ischangerecorded" => {
                let nodes = self.nodes_arg(plan, need(a, 0)?)?;
                let [(p, node)] = &nodes[..] else { return Err("ИзменениеЗарегистрировано: нужен один узел".into()) };
                let mut yes = false;
                for (m, k) in self.change_keys(need(a, 1)?)? {
                    let Some(f) = changes_fields(&self.cfg, m).filter(|_| self.meta(*p).content.iter().any(|c| c.0 == m)) else { continue };
                    let mut v = vec![db::to_sql(&self.cfg, node)?];
                    let mut w = String::from("\"Узел\" = ?1");
                    for (f, x) in f[2..].iter().zip(&k) { v.push(db::store(&self.cfg, &f.ty, &db::fit(&f.ty, x))?); w += &format!(" AND \"{}\" = ?{}", f.name, v.len()) }
                    yes |= !self.db.rows(&format!("SELECT 1 FROM \"{}\" WHERE {w} LIMIT 1", changes_table(self.meta(m))), &v)?.is_empty();
                }
                Value::Bool(yes)
            }
            "удалитьрегистрациюизменений" | "deletechangerecords" => {
                let nodes = self.nodes_arg(plan, need(a, 0)?)?;
                let tables = |p: usize, only: Option<&[usize]>| -> Vec<String> { self.meta(p).content.iter().filter(|c| only.is_none_or(|o| o.contains(&c.0))).filter(|c| changes_fields(&self.cfg, c.0).is_some()).map(|c| changes_table(self.meta(c.0))).collect() };
                self.atomic(|| {
                    for (p, node) in &nodes {
                        let nb = db::to_sql(&self.cfg, node)?;
                        match given(a, 1) {
                            Some(Value::Num(n)) => for t in tables(*p, None) { self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Узел\" = ?1 AND \"НомерСообщения\" IS NOT NULL AND \"НомерСообщения\" <= ?2"), &[nb.clone(), Sql::Num(*n)])?; },
                            None | Some(Value::Undefined) => for t in tables(*p, None) { self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Узел\" = ?1"), &[nb.clone()])?; },
                            Some(v @ Value::Sys(k, _)) if &**k == crate::metadata::META => for t in tables(*p, Some(&self.meta_arg(v)?)) { self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Узел\" = ?1"), &[nb.clone()])?; },
                            Some(v) => for (m, k) in self.change_keys(v)? { self.register(*p, node, m, &k, false)? },
                        }
                    }
                    Ok(())
                })?;
                Value::Undefined
            }
            "выбратьизменения" | "selectchanges" => {
                let nodes = self.nodes_arg(plan, need(a, 0)?)?;
                let [(p, node)] = &nodes[..] else { return Err("ВыбратьИзменения: нужен один узел".into()) };
                let n = number(need(a, 1)?)?;
                let only = match given(a, 2) { None | Some(Value::Undefined) => None, Some(v) => Some(self.meta_arg(v)?) };
                let items = self.db.atomic(|| self.select_changes(*p, node, n, only))?;
                Value::obj(Obj::Changes { items, at: Cell::new(0) })
            }
            "главныйузел" | "masternode" if plan.is_none() => Value::Undefined,
            _ => return Ok(None),
        }))
    }
    /// `ВыборкаИзменений`
    pub(crate) fn changes_call(&self, items: &[(usize, Vec<Value>)], at: &Cell<usize>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "следующий" | "next" => { let y = at.get() < items.len(); at.set(if y { at.get() + 1 } else { items.len() + 1 }); Value::Bool(y) }
            "получить" | "get" => { let (m, k) = items.get(at.get().wrapping_sub(1)).ok_or("Выборка изменений: нет текущего элемента")?; self.change_data(*m, k)? }
            "количество" | "count" => Value::int(items.len() as i64),
            _ => return Ok(None),
        }))
    }
    /// The data of a change: the object, `УдалениеОбъекта` for one that is gone, a record set read by its key, a value manager.
    fn change_data(&self, meta: usize, key: &[Value]) -> Res<Value> {
        let m = self.meta(meta);
        Ok(match m.kind {
            k if k.stored() => { let Some(Value::Ref(_, id)) = key.first() else { return Err("Ключ изменения без ссылки".into()) }; if self.read(meta, id)?.is_some() { Value::Obj(self.new_data(meta, Some(*id))?) } else { Value::obj(Obj::Deletion(key[0].clone())) } }
            Kind::Constant => Value::Obj(self.new_data(meta, None)?),
            _ => {
                let set = self.new_set(meta, None);
                for (f, v) in key_fields(m).unwrap_or_default().iter().zip(key) { if let Some(i) = m.field(&f.low) { self.filter(&set, i, Some(v.clone()))?; } }
                if let Obj::RecordSet(s) = &*set { let rows = self.stored_rows(s)?; *s.rows.borrow_mut() = rows; }
                Value::Obj(set)
            }
        })
    }
    /// `Получатели` of `ОбменДанными`.
    pub(crate) fn recipients_call(&self, nodes: &RefCell<Vec<Value>>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = |v: &Value| -> Res<usize> { match v { Value::Num(_) => crate::interp::idx(v), v => nodes.borrow().iter().position(|x| x.eq(v)).ok_or_else(|| "Узла нет среди получателей".into()) } };
        Ok(Some(match low {
            "добавить" | "add" => { let v = need(a, 0)?; if !matches!(v, Value::Ref(p, _) if self.meta(*p).kind == Kind::Exchange) { return Err("Получатель должен быть узлом плана обмена".into()); } if !nodes.borrow().iter().any(|x| x.eq(v)) { nodes.borrow_mut().push(v.clone()) } Value::Undefined }
            "удалить" | "delete" => { let i = at(need(a, 0)?)?; if i >= nodes.borrow().len() { return Err("Индекс за границами".into()); } nodes.borrow_mut().remove(i); Value::Undefined }
            "очистить" | "clear" => { nodes.borrow_mut().clear(); Value::Undefined }
            "количество" | "count" => Value::int(nodes.borrow().len() as i64),
            "найти" | "find" => { let v = need(a, 0)?; nodes.borrow().iter().position(|x| x.eq(v)).map_or(Value::Undefined, |i| Value::int(i as i64)) }
            "получить" | "get" => nodes.borrow().get(crate::interp::idx(need(a, 0)?)?).cloned().ok_or("Индекс за границами")?,
            _ => return Ok(None),
        }))
    }

    // ---- messages
    pub(crate) fn msg_writer_call(&self, w: &RefCell<MsgWriter>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "начатьзапись" | "beginwrite" => {
                let Value::Obj(xw) = need(a, 0)? else { return Err("НачатьЗапись: нужна ЗаписьXML".into()) };
                let Obj::XmlWriter(x) = &**xw else { return Err("НачатьЗапись: нужна ЗаписьXML".into()) };
                let [(plan, node)] = &self.nodes_arg(None, need(a, 1)?)?[..] else { return Err("НачатьЗапись: нужен один узел".into()) };
                let (plan, node) = (*plan, node.clone());
                let this = self.this_node(plan)?.ok_or("У плана обмена нет этого узла")?;
                let text = |v: Value| -> Res<String> { self.text(&v) };
                let (to, from) = (text(self.node_field(plan, &node, "код")?)?, text(self.node_field(plan, &this, "код")?)?);
                let sent = int(&self.node_field(plan, &node, "номеротправленного")?) + 1;
                let received = int(&self.node_field(plan, &node, "номерпринятого")?);
                let m = self.meta(plan);
                let id = db::to_sql(&self.cfg, &node)?;
                self.atomic(|| { self.db.run(&format!("UPDATE \"{}\" SET \"НомерОтправленного\" = ?1 WHERE \"Ссылка\" = ?2", m.table()), &[Sql::Num(sent.into()), id])?; Ok(()) })?;
                {
                    let mut x = x.borrow_mut();
                    if !x.ready { return Err("Запись XML не открыта".into()); }
                    x.start("Message", Some(NS));
                    x.attr("xmlns:xs", XS)?; x.attr("xmlns:xsi", XSI)?; x.attr("xmlns:v8", CORE)?;
                    x.start("Header", None);
                    x.simple("ExchangePlan", &m.name); x.simple("To", &to); x.simple("From", &from); x.simple("MessageNo", &sent.to_string()); x.simple("ReceivedNo", &received.to_string());
                    x.end()?;
                    x.start("Body", None);
                }
                *w.borrow_mut() = MsgWriter { writer: Some(xw.clone()), plan, node, number: sent };
                Value::Undefined
            }
            "закончитьзапись" | "endwrite" => {
                let mut w = w.borrow_mut();
                let xw = w.writer.take().ok_or("Запись сообщения не начата")?;
                if let Obj::XmlWriter(x) = &*xw { let mut x = x.borrow_mut(); x.end()?; x.end()?; }
                Value::Undefined
            }
            "отменитьзапись" | "cancelwrite" => {
                let mut w = w.borrow_mut();
                if w.writer.take().is_some() {
                    let m = self.meta(w.plan);
                    let id = db::to_sql(&self.cfg, &w.node)?;
                    let n = w.number;
                    self.atomic(|| { self.db.run(&format!("UPDATE \"{}\" SET \"НомерОтправленного\" = ?1 WHERE \"Ссылка\" = ?2 AND \"НомерОтправленного\" = ?3", m.table()), &[Sql::Num((n - 1).into()), id, Sql::Num(n.into())])?; Ok(()) })?;
                }
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn msg_reader_call(&self, r: &RefCell<MsgReader>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "начатьчтение" | "beginread" => {
                let Value::Obj(xr) = need(a, 0)? else { return Err("НачатьЧтение: нужно ЧтениеXML".into()) };
                let Obj::XmlReader(x) = &**xr else { return Err("НачатьЧтение: нужно ЧтениеXML".into()) };
                let (plan_name, to, from, n, received) = {
                    let mut x = x.borrow_mut();
                    let (name, _) = x.enter()?;
                    if name != "Message" { return Err(format!("Это не сообщение обмена: элемент «{name}»").into()); }
                    let (name, _) = x.enter()?;
                    if name != "Header" { return Err(format!("В сообщении обмена нет заголовка: элемент «{name}»").into()); }
                    let mut h = [String::new(), String::new(), String::new(), String::new(), String::new()];
                    while x.more()? {
                        let (name, _) = x.enter()?;
                        let t = x.text()?;
                        if let Some(i) = ["ExchangePlan", "To", "From", "MessageNo", "ReceivedNo"].iter().position(|k| *k == name) { h[i] = t.trim().to_string() }
                    }
                    let (name, _) = x.enter()?;
                    if name != "Body" { return Err(format!("В сообщении обмена нет тела: элемент «{name}»").into()); }
                    x.skip_space()?;
                    let [p, to, from, n, rec] = h;
                    (p, to, from, n.parse::<i64>().map_err(|_| "Номер сообщения не число")?, rec.parse::<i64>().unwrap_or(0))
                };
                let plan = self.cfg.find(Kind::Exchange, &plan_name.to_lowercase()).ok_or_else(|| format!("План обмена «{plan_name}» не найден"))?;
                let this = self.this_node(plan)?.ok_or("У плана обмена нет этого узла")?;
                let me = self.text(&self.node_field(plan, &this, "код")?)?;
                if me != to { return Err(format!("Сообщение адресовано узлу «{to}», а это узел «{me}»").into()); }
                let sender = self.node_by_code(plan, &from)?.ok_or_else(|| format!("Узел «{from}» не найден в плане обмена «{plan_name}»"))?;
                if n <= int(&self.node_field(plan, &sender, "номерпринятого")?) { return Err(format!("Сообщение № {n} от узла «{from}» уже принималось").into()); }
                *r.borrow_mut() = MsgReader { reader: Some(xr.clone()), plan, sender, number: n, received };
                Value::Undefined
            }
            "закончитьчтение" | "endread" => {
                let mut r = r.borrow_mut();
                let xr = r.reader.take().ok_or("Чтение сообщения не начато")?;
                if let Obj::XmlReader(x) = &*xr {
                    let mut x = x.borrow_mut();
                    // what is left in the body, then `</Body>` and `</Message>`
                    while x.more()? { x.skip()?; }
                    x.skip_space()?;
                    if matches!(x.node(), Node::End { .. }) { x.read()?; }
                }
                let m = self.meta(r.plan);
                let (id, n) = (db::to_sql(&self.cfg, &r.sender)?, r.number);
                self.atomic(|| { self.db.run(&format!("UPDATE \"{}\" SET \"НомерПринятого\" = ?1 WHERE \"Ссылка\" = ?2", m.table()), &[Sql::Num(n.into()), id])?; Ok(()) })?;
                Value::Undefined
            }
            "отменитьчтение" | "cancelread" => { r.borrow_mut().reader = None; Value::Undefined }
            _ => return Ok(None),
        }))
    }
    /// Properties of the objects of exchange.
    pub(crate) fn exchange_get(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(match (&**o, low) {
            (Obj::Deletion(r), "ссылка" | "ref") => Some(r.clone()),
            (Obj::Recipients(_, auto), "автозаполнение" | "autofill") => Some(Value::Bool(auto.get())),
            (Obj::MsgWriter(w), "номерсообщения" | "messageno") => Some(Value::int(w.borrow().number)),
            (Obj::MsgWriter(w), "получатель" | "recipient") => Some(w.borrow().node.clone()),
            (Obj::MsgReader(r), "отправитель" | "sender") => Some(r.borrow().sender.clone()),
            (Obj::MsgReader(r), "номерсообщения" | "messageno") => Some(Value::int(r.borrow().number)),
            (Obj::MsgReader(r), "номерпринятого" | "receivedno") => Some(Value::int(r.borrow().received)),
            (Obj::XmlReader(_), _) => self.xml_get(o, low)?,
            _ => None,
        })
    }
    pub(crate) fn exchange_set(&self, o: &Rc<Obj>, low: &str, x: Value) -> Res<bool> {
        match (&**o, low) {
            (Obj::Recipients(_, auto), "автозаполнение" | "autofill") => { auto.set(crate::interp::truth(&x)?); Ok(true) }
            _ => Ok(false),
        }
    }
    /// Methods of the objects of exchange and of XML.
    pub(crate) fn exchange_method(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        match &**o {
            Obj::Changes { items, at } => self.changes_call(items, at, low),
            Obj::Recipients(n, _) => self.recipients_call(n, low, a),
            Obj::MsgWriter(w) => self.msg_writer_call(w, low, a),
            Obj::MsgReader(r) => self.msg_reader_call(r, low, a),
            Obj::XmlWriter(_) | Obj::XmlReader(_) => self.xml_call(o, low, a),
            _ => Ok(None),
        }
    }
}
/// `ОбменДанными` of a new object or record set.
pub(crate) fn exchange() -> Rc<Obj> {
    let s = RefCell::new(vec![]);
    let _ = crate::interp::struct_put(&s, "Загрузка", Value::Bool(false));
    let _ = crate::interp::struct_put(&s, "Отправитель", Value::Undefined);
    let _ = crate::interp::struct_put(&s, "Получатели", Value::obj(Obj::Recipients(RefCell::new(vec![]), Cell::new(true))));
    Rc::new(Obj::Struct(s))
}
