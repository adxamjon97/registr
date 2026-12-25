//! Methods of `ТаблицаЗначений` and `ЗаполнитьЗначенияСвойств`.
use crate::db;
use crate::interp::{idx, Exc, Interp, Res};
use crate::lexer::Sym;
use crate::meta::Ty;
use crate::objects::*;
use crate::value::Value;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

/// Values of a row of a table or of a tree.
fn row(r: &Obj) -> Option<&RefCell<Vec<Value>>> { match r { Obj::Row(_, v) => Some(v), Obj::Leaf(l) => Some(&l.cells), _ => None } }
fn cells(r: &Obj) -> std::cell::Ref<'_, Vec<Value>> {
    // rows of a table are made only by `Table::push` and `Вставить`, those of a tree in `tree.rs`
    row(r).map_or_else(|| unreachable!("row of a value table"), |v| v.borrow())
}
fn list(s: &str) -> impl Iterator<Item = &str> { s.split(',').map(str::trim).filter(|s| !s.is_empty()) }

impl Interp {
    pub(crate) fn cols(&self, t: &Table, names: Option<&Value>) -> Res<Vec<usize>> {
        let s = match names { Some(v) => self.text(v)?, None => String::new() };
        if s.trim().is_empty() { return Ok((0..t.cols.borrow().len()).collect()); }
        list(&s).map(|n| t.col(&n.to_lowercase()).ok_or_else(|| format!("Колонка «{n}» не найдена").into())).collect()
    }
    /// A row given as a row or as a number.
    pub(crate) fn row_at(&self, t: &Table, v: &Value) -> Res<usize> {
        let i = match v { Value::Obj(o) => t.rows.borrow().iter().position(|r| Rc::ptr_eq(r, o)), v => Some(idx(v)?) };
        i.filter(|i| *i < t.rows.borrow().len()).ok_or_else(|| "Строка не принадлежит таблице значений".into())
    }
    pub(crate) fn columns_method(&self, t: &Table, low: &str, a: &[Value]) -> Res {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Ok(match low {
            "добавить" | "add" => {
                let s = Sym::new(&self.text(need(0)?)?);
                if t.col(&s.low).is_some() { return Err(format!("Колонка «{}» уже есть", s.name).into()); }
                if !s.name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') || !s.name.chars().all(|c| c.is_alphanumeric() || c == '_') { return Err(format!("Неправильное имя колонки: «{}»", s.name).into()); }
                let ty = match arg(1) {
                    None => Ty { any: true, ..Default::default() },
                    Some(Value::Obj(o)) => match &**o { Obj::Types(t) => t.clone(), _ => return Err("Нужно ОписаниеТипов".into()) },
                    _ => return Err("Нужно ОписаниеТипов".into()),
                };
                let c = Value::obj(Obj::Column(s.name.to_string()));
                for r in t.rows.borrow().iter() { if let Some(v) = row(r) { v.borrow_mut().push(db::default(&ty)); } }
                t.cols.borrow_mut().push(Col { name: s.name, low: s.low, ty });
                c
            }
            "количество" | "count" => Value::int(t.cols.borrow().len() as i64),
            "найти" | "find" => { let n = self.text(need(0)?)?.to_lowercase(); t.col(&n).map_or(Value::Undefined, |i| Value::obj(Obj::Column(t.cols.borrow()[i].name.to_string()))) }
            "удалить" | "delete" => {
                let i = match need(0)? { Value::Num(_) => idx(need(0)?)?, Value::Obj(o) => match &**o { Obj::Column(n) => t.col(&n.to_lowercase()).unwrap_or(usize::MAX), _ => usize::MAX }, v => t.col(&self.text(v)?.to_lowercase()).unwrap_or(usize::MAX) };
                if i >= t.cols.borrow().len() { return Err("Колонка не найдена".into()); }
                t.cols.borrow_mut().remove(i);
                for r in t.rows.borrow().iter() { if let Some(v) = row(r) { v.borrow_mut().remove(i); } }
                Value::Undefined
            }
            _ => return Err("Метод объекта не обнаружен".into()),
        })
    }
    pub(crate) fn table_method(&self, t: &Table, low: &str, a: &[Value]) -> Res {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let blank = || t.cols.borrow().iter().map(|c| db::default(&c.ty)).collect::<Vec<_>>();
        let fit = |c: usize, v: &Value| db::fit(&t.cols.borrow()[c].ty, v);
        let array = |v: Vec<Value>| Value::obj(Obj::Array(RefCell::new(v)));
        Ok(match low {
            "добавить" | "add" => Value::Obj(t.push(blank())),
            "вставить" | "insert" => {
                let i = idx(need(0)?)?;
                if i > t.rows.borrow().len() { return Err("Индекс за границами таблицы".into()); }
                let r = Rc::new(Obj::Row(t.cols.clone(), RefCell::new(blank())));
                t.rows.borrow_mut().insert(i, r.clone());
                Value::Obj(r)
            }
            // a table of a form (ДанныеФормыКоллекция) takes the columns that it has
            "загрузить" | "load" => {
                let Value::Obj(x) = need(0)? else { return Err("Нужна таблица значений".into()) };
                let Obj::Table(from) = &**x else { return Err("Нужна таблица значений".into()) };
                let at: Vec<Option<usize>> = t.cols.borrow().iter().map(|c| from.col(&c.low)).collect();
                let mut rows = vec![];
                for r in from.rows.borrow().iter() {
                    let Obj::Row(_, r) = &**r else { continue };
                    let r = r.borrow();
                    rows.push(at.iter().enumerate().zip(blank()).map(|((c, at), b)| at.map_or(b, |k| fit(c, &r[k]))).collect::<Vec<_>>());
                }
                t.rows.borrow_mut().clear();
                for r in rows { t.push(r); }
                Value::Undefined
            }
            "количество" | "count" => Value::int(t.rows.borrow().len() as i64),
            "очистить" | "clear" => { t.rows.borrow_mut().clear(); Value::Undefined }
            "удалить" | "delete" => { let i = self.row_at(t, need(0)?)?; t.rows.borrow_mut().remove(i); Value::Undefined }
            "получить" | "get" => { let i = self.row_at(t, need(0)?)?; let r = t.rows.borrow()[i].clone(); Value::Obj(r) }
            "индекс" | "indexof" => self.row_at(t, need(0)?).map_or(Value::int(-1), |i| Value::int(i as i64)),
            "сдвинуть" | "move" => {
                let (from, len) = (self.row_at(t, need(0)?)?, t.rows.borrow().len());
                let to = crate::interp::secs(need(1)?)? + from as i64;
                if to < 0 || to >= len as i64 { return Err("Индекс за границами таблицы".into()); }
                let r = t.rows.borrow_mut().remove(from);
                t.rows.borrow_mut().insert(to as usize, r);
                Value::Undefined
            }
            "найти" | "find" => {
                let (v, c) = (need(0)?, self.cols(t, arg(1))?);
                let r = t.rows.borrow().iter().find(|r| { let x = cells(r); c.iter().any(|i| x[*i].eq(v)) }).cloned();
                r.map_or(Value::Undefined, Value::Obj)
            }
            "найтистроки" | "findrows" => {
                let Value::Obj(o) = need(0)? else { return Err("Нужна структура".into()) };
                let Obj::Struct(s) = &**o else { return Err("Нужна структура".into()) };
                let want: Vec<(usize, Value)> = s.borrow().iter().map(|n| Ok((t.col(&n.low).ok_or_else(|| Exc::from(format!("Колонка «{}» не найдена", n.name)))?, n.value.clone()))).collect::<Res<_>>()?;
                let v = t.rows.borrow().iter().filter(|r| { let x = cells(r); want.iter().all(|(i, v)| x[*i].eq(v)) }).cloned().map(Value::Obj).collect();
                array(v)
            }
            "сортировать" | "sort" => {
                let s = self.text(need(0)?)?;
                let mut by = vec![];
                for p in list(&s) {
                    let mut w = p.split_whitespace();
                    let n = w.next().unwrap_or("");
                    let desc = match w.next().map(str::to_lowercase).as_deref() { None | Some("возр" | "asc") => false, Some("убыв" | "desc") => true, _ => return Err("Неверный порядок сортировки".into()) };
                    by.push((t.col(&n.to_lowercase()).ok_or_else(|| Exc::from(format!("Колонка «{n}» не найдена")))?, desc));
                }
                // references go by their text, read once
                let mut rows: Vec<(Vec<(Value, String)>, Rc<Obj>)> = vec![];
                for r in t.rows.borrow().iter() {
                    let k: Vec<Value> = by.iter().map(|(i, _)| cells(r)[*i].clone()).collect();
                    let k = k.into_iter().map(|v| { let s = if matches!(v, Value::Ref(..)) { self.text(&v)?.to_lowercase() } else { String::new() }; Ok((v, s)) }).collect::<Res<_>>()?;
                    rows.push((k, r.clone()));
                }
                rows.sort_by(|a, b| {
                    for (n, (_, desc)) in by.iter().enumerate() {
                        let (x, y) = (&a.0[n], &b.0[n]);
                        let o = if matches!((&x.0, &y.0), (Value::Ref(..), Value::Ref(..))) { x.1.cmp(&y.1).then_with(|| x.0.order(&y.0)) } else { x.0.order(&y.0) };
                        if o != Ordering::Equal { return if *desc { o.reverse() } else { o }; }
                    }
                    Ordering::Equal
                });
                *t.rows.borrow_mut() = rows.into_iter().map(|r| r.1).collect();
                Value::Undefined
            }
            "свернуть" | "groupby" => {
                let g = if self.text(need(0)?)?.trim().is_empty() { vec![] } else { self.cols(t, arg(0))? };
                let s = match arg(1) { Some(v) if !self.text(v)?.trim().is_empty() => self.cols(t, arg(1))?, _ => vec![] };
                let (mut index, mut out) = (HashMap::new(), Vec::<Vec<Value>>::new());
                for r in t.rows.borrow().iter() {
                    let r = cells(r);
                    let key: Vec<Key> = g.iter().map(|i| Key::of(&r[*i])).collect();
                    let k = *index.entry(key).or_insert_with(|| { out.push(g.iter().map(|i| r[*i].clone()).chain(s.iter().map(|_| Value::int(0))).collect()); out.len() - 1 });
                    // like the platform: what is not a number does not add
                    for (n, i) in s.iter().enumerate() { if let (Value::Num(x), Value::Num(y)) = (&r[*i], &out[k][g.len() + n]) { out[k][g.len() + n] = Value::Num(x.checked_add(*y).ok_or("Переполнение числа")?); } }
                }
                let cols: Vec<_> = { let c = t.cols.borrow(); g.iter().chain(&s).map(|i| c[*i].clone()).collect() };
                *t.cols.borrow_mut() = cols;
                t.rows.borrow_mut().clear();
                for r in out { t.push(r); }
                Value::Undefined
            }
            "итог" | "total" => {
                let c = self.cols(t, Some(need(0)?))?[0];
                let mut s = rust_decimal::Decimal::ZERO;
                for r in t.rows.borrow().iter() { if let Value::Num(n) = &cells(r)[c] { s = s.checked_add(*n).ok_or("Переполнение числа")?; } }
                Value::Num(s)
            }
            "выгрузитьколонку" | "unloadcolumn" => {
                let c = match need(0)? { Value::Num(_) => idx(need(0)?)?, v => self.cols(t, Some(v))?[0] };
                if c >= t.cols.borrow().len() { return Err("Колонка не найдена".into()); }
                array(t.rows.borrow().iter().map(|r| cells(r)[c].clone()).collect())
            }
            "загрузитьколонку" | "loadcolumn" => {
                let (Value::Obj(o), c) = (need(0)?, self.cols(t, Some(need(1)?))?[0]) else { return Err("Нужен массив".into()) };
                let Obj::Array(x) = &**o else { return Err("Нужен массив".into()) };
                for (r, v) in t.rows.borrow().iter().zip(x.borrow().iter()) { if let Some(w) = row(r) { w.borrow_mut()[c] = fit(c, v); } }
                Value::Undefined
            }
            "заполнитьзначения" | "fillvalues" => {
                let (v, c) = (need(0)?, self.cols(t, arg(1))?);
                for r in t.rows.borrow().iter() { if let Some(w) = row(r) { for i in &c { w.borrow_mut()[*i] = fit(*i, v); } } }
                Value::Undefined
            }
            "скопировать" | "copy" | "скопироватьколонки" | "copycolumns" => {
                let only = low.contains("колонки") || low == "copycolumns";
                let c = self.cols(t, arg(if only { 0 } else { 1 }))?;
                let n = Table::default();
                n.cols.borrow_mut().extend(c.iter().map(|i| t.cols.borrow()[*i].clone()));
                if only { return Ok(Value::obj(Obj::Table(n))); }
                let rows = match arg(0) {
                    None => t.rows.borrow().clone(),
                    Some(Value::Obj(o)) => match &**o {
                        Obj::Array(x) => x.borrow().iter().map(|v| Ok(t.rows.borrow()[self.row_at(t, v)?].clone())).collect::<Res<_>>()?,
                        Obj::Struct(_) => match self.table_method(t, "найтистроки", a)? { Value::Obj(o) => match &*o { Obj::Array(x) => x.borrow().iter().filter_map(|v| if let Value::Obj(r) = v { Some(r.clone()) } else { None }).collect(), _ => vec![] }, _ => vec![] },
                        _ => return Err("Нужен массив строк или структура отбора".into()),
                    },
                    _ => return Err("Нужен массив строк или структура отбора".into()),
                };
                for r in &rows { n.push({ let r = cells(r); c.iter().map(|i| r[*i].clone()).collect() }); }
                Value::obj(Obj::Table(n))
            }
            _ => return Err("Метод объекта не обнаружен".into()),
        })
    }
    /// Names of the properties of a value that `ЗаполнитьЗначенияСвойств` reads or writes.
    fn names(&self, v: &Value) -> Res<Vec<String>> {
        let fields = |m: usize, tab: Option<usize>| { let m = &self.cfg.objects[m]; match tab { Some(t) => &m.tabs[t].fields, None => &m.fields }.iter().map(|f| f.low.clone()).collect::<Vec<_>>() };
        Ok(match v {
            Value::Ref(m, _) => fields(*m, None),
            Value::Obj(o) => match &**o {
                Obj::Struct(s) => s.borrow().iter().map(|n| n.low.to_string()).collect(),
                Obj::Leaf(Leaf { cols: c, .. }) | Obj::Row(c, _) => c.borrow().iter().map(|c| c.low.to_string()).collect(),
                Obj::Selection { rows, .. } => rows.cols.iter().map(|c| c.0.to_lowercase()).collect(),
                Obj::Data(d) => fields(d.meta, None),
                Obj::Record(r) | Obj::RecordManager(r) => fields(r.meta, r.tab),
                _ => return Err("Тип не поддерживается".into()),
            },
            _ => return Err("Значение не является значением объектного типа".into()),
        })
    }
    pub(crate) fn fill(&self, dst: &Value, src: &Value, only: Option<String>, except: Option<String>) -> Res<()> {
        let (to, from) = (self.names(dst)?, self.names(src)?);
        let set = |s: &Option<String>| s.as_ref().map(|s| list(s).map(str::to_lowercase).collect::<Vec<_>>());
        let (only, except) = (set(&only).filter(|v| !v.is_empty()), set(&except).unwrap_or_default());
        if let Some(n) = only.iter().flatten().find(|n| !to.contains(n) || !from.contains(n)) { return Err(format!("Поле объекта не обнаружено: «{n}»").into()); }
        for n in from.iter().filter(|n| to.contains(n) && !except.contains(n)) {
            if only.as_ref().is_some_and(|o| !o.contains(n)) { continue; }
            // the reference of an object is its own
            if n == "ссылка" && matches!(dst, Value::Obj(o) if matches!(**o, Obj::Data(_))) { continue; }
            self.set(dst, n, self.get(src, n)?)?;
        }
        Ok(())
    }
}
