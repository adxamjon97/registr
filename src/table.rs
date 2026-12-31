//! Methods of `ТаблицаЗначений` and `ЗаполнитьЗначенияСвойств`.
use crate::text::Text;
use crate::db;
use crate::interp::{idx, Exc, Interp, Res};
use crate::lexer::Sym;
use crate::meta::Ty;
use crate::objects::*;
use crate::value::Value;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;

/// Values of a row of a table or of a tree.
fn row(r: &Obj) -> Option<(&crate::look::Heads, &crate::look::Cells)> { match r { Obj::Row(h, v) => Some((h, v)), Obj::Leaf(l) => Some((&l.cols, &l.cells)), _ => None } }
pub(crate) fn cells(r: &Obj) -> std::cell::Ref<'_, Vec<Value>> {
    // rows of a table are made only by `Table::push` and `Вставить`, those of a tree in `tree.rs`
    row(r).map_or_else(|| unreachable!("row of a value table"), |v| v.1.borrow())
}
fn list(s: &str) -> impl Iterator<Item = &str> { s.split(',').map(str::trim).filter(|s| !s.is_empty()) }

/// `КолонкаТаблицыЗначений`: it knows the table it stands in; a column of the result of a query stands in none.
pub struct Column { t: Option<Table>, pub name: RefCell<String>, ty: Ty }
impl Column {
    pub fn of(t: &Table, c: &Col) -> Column { Column { t: Some(t.clone()), name: RefCell::new(c.name.to_string()), ty: c.ty.clone() } }
    pub fn free(name: &str, ty: &Ty) -> Column { Column { t: None, name: RefCell::new(name.into()), ty: ty.clone() } }
    fn low(&self) -> Text { self.name.borrow().to_lowercase().into() }
    pub(crate) fn get(&self, low: &str) -> Option<Value> {
        let said = || self.t.as_ref().and_then(|t| t.titles.borrow().get(&self.low()).cloned()).unwrap_or_default();
        Some(match low {
            "имя" | "name" => Value::str(&self.name.borrow()), "типзначения" | "valuetype" => Value::obj(Obj::Types(self.ty.clone())),
            "заголовок" | "title" => Value::str(&said().0.unwrap_or_else(|| self.name.borrow().clone())), "ширина" | "width" => Value::int(said().1),
            _ => return None,
        })
    }
    pub(crate) fn set(&self, low: &str, v: &Value) -> Res<()> {
        let Some(t) = &self.t else { return Err("Поле объекта недоступно для записи".into()) };
        let text = || if let Value::Str(s) = v { Ok(s.to_string()) } else { Err(Exc::from("Нужна строка")) };
        let me = self.low();
        match low {
            "имя" | "name" => {
                let s = Sym::new(&text()?);
                if !named_well(&s.name) { return Err(format!("Неправильное имя колонки: «{}»", s.name).into()) }
                if s.low != me && t.col(&s.low).is_some() { return Err(format!("Колонка «{}» уже есть", s.name).into()) }
                let i = t.col(&me).ok_or("Колонка не найдена")?;
                let old = t.titles.borrow_mut().remove(&me);
                if let Some(x) = old { t.titles.borrow_mut().insert(s.low.clone(), x); }
                *self.name.borrow_mut() = s.name.to_string();
                let c = &mut t.cols.borrow_mut()[i];
                (c.name, c.low) = (s.name, s.low);
            }
            "заголовок" | "title" => t.titles.borrow_mut().entry(me).or_default().0 = Some(text()?),
            "ширина" | "width" => t.titles.borrow_mut().entry(me).or_default().1 = idx(v)? as i64,
            _ => return Err("Поле объекта недоступно для записи".into()),
        }
        Ok(())
    }
}
fn named_well(n: &str) -> bool { n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && n.chars().all(|c| c.is_alphanumeric() || c == '_') }
/// A column goes to another place with its cells.
fn shift(t: &Table, from: usize, to: usize) {
    let c = t.cols.borrow_mut().remove(from);
    t.cols.borrow_mut().insert(to, c);
    for r in t.rows.borrow().iter() { if let Some((h, v)) = row(r) { let mut v = v.change(h); let x = v.remove(from); v.insert(to, x); } }
}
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
            "индекс" | "indexof" => Value::int(match need(0)? { Value::Obj(o) => match &**o { Obj::Column(n) => t.col(&n.name.borrow().to_lowercase()).map_or(-1, |i| i as i64), _ => -1 }, _ => -1 }),
            "получить" | "get" => { let i = idx(need(0)?)?; let c = t.cols.borrow(); let c = c.get(i).ok_or("Индекс за границами")?; Value::obj(Obj::Column(Box::new(Column::of(t, c)))) }
            "вставить" | "insert" => {
                let to = idx(need(0)?)?;
                let c = self.columns_method(t, "добавить", &a[1..])?;
                let last = t.cols.borrow().len() - 1;
                shift(t, last, to.min(last));
                c
            }
            "сдвинуть" | "move" => {
                let i = match need(0)? { v @ Value::Num(_) => idx(v)?, v => match self.columns_method(t, "индекс", &[v.clone()])? { Value::Num(n) => usize::try_from(n).unwrap_or(usize::MAX), _ => usize::MAX } };
                let to = i64::try_from(i).unwrap_or(i64::MAX).checked_add(crate::interp::secs(need(1)?)?).and_then(|x| usize::try_from(x).ok());
                let (Some(to), true) = (to.filter(|x| *x < t.cols.borrow().len()), i < t.cols.borrow().len()) else { return Err("Индекс за границами".into()) };
                shift(t, i, to);
                Value::Undefined
            }
            "очистить" | "clear" => { t.cols.borrow_mut().clear(); for r in t.rows.borrow().iter() { if let Some((h, v)) = row(r) { v.change(h).clear() } } Value::Undefined }
            "добавить" | "add" => {
                let s = crate::fast::sym(&self.text(need(0)?)?);
                if t.col(&s.low).is_some() { return Err(format!("Колонка «{}» уже есть", s.name).into()); }
                if !named_well(&s.name) { return Err(format!("Неправильное имя колонки: «{}»", s.name).into()); }
                let ty = match arg(1) {
                    None | Some(Value::Undefined) => Ty { any: true, ..Default::default() },
                    Some(Value::Obj(o)) => match &**o { Obj::Types(t) => t.clone(), _ => return Err("Нужно ОписаниеТипов".into()) },
                    _ => return Err("Нужно ОписаниеТипов".into()),
                };
                for r in t.rows.borrow().iter() { if let Some((h, v)) = row(r) { v.change(h).push(db::default(&ty)); } }
                let c = Col { name: s.name, low: s.low, ty };
                let v = Value::obj(Obj::Column(Box::new(Column::of(t, &c))));
                if let Some(x) = arg(2) { t.titles.borrow_mut().entry(c.low.clone()).or_default().0 = Some(self.text(x)?) }
                t.cols.borrow_mut().push(c);
                v
            }
            "количество" | "count" => Value::int(t.cols.borrow().len() as i64),
            "найти" | "find" => { let n = self.text(need(0)?)?.to_lowercase(); t.col(&n).map_or(Value::Undefined, |i| { let c = &t.cols.borrow()[i]; Value::obj(Obj::Column(Box::new(Column::of(t, c)))) }) }
            "удалить" | "delete" => {
                let i = match need(0)? { Value::Num(_) => idx(need(0)?)?, Value::Obj(o) => match &**o { Obj::Column(n) => t.col(&n.name.borrow().to_lowercase()).unwrap_or(usize::MAX), _ => usize::MAX }, v => t.col(&self.text(v)?.to_lowercase()).unwrap_or(usize::MAX) };
                if i >= t.cols.borrow().len() { return Err("Колонка не найдена".into()); }
                t.cols.borrow_mut().remove(i);
                for r in t.rows.borrow().iter() { if let Some((h, v)) = row(r) { v.change(h).remove(i); } }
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
                let r = Rc::new(Obj::Row(t.cols.clone(), crate::look::Cells::new(blank())));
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
                if let [i] = c[..] { if let Some(p) = crate::look::places(&t.cols, &t.rows, &[(i, v)]) { let rows = t.rows.borrow(); return Ok(p.into_iter().find(|k| cells(&rows[*k])[i].eq(v)).map_or(Value::Undefined, |k| Value::Obj(rows[k].clone()))) } }
                let r = t.rows.borrow().iter().find(|r| { let x = cells(r); c.iter().any(|i| x[*i].eq(v)) }).cloned();
                r.map_or(Value::Undefined, Value::Obj)
            }
            "найтистроки" | "findrows" => {
                let Value::Obj(o) = need(0)? else { return Err("Нужна структура".into()) };
                let Obj::Struct(s) = &**o else { return Err("Нужна структура".into()) };
                let want: Vec<(usize, Value)> = s.borrow().iter().map(|n| Ok((t.col(&n.low).ok_or_else(|| Exc::from(format!("Колонка «{}» не найдена", n.name)))?, n.value.clone()))).collect::<Res<_>>()?;
                let fits = |r: &&Rc<Obj>| { let x = cells(r); want.iter().all(|(i, v)| x[*i].eq(v)) };
                let at = crate::look::places(&t.cols, &t.rows, &want.iter().map(|w| (w.0, &w.1)).collect::<Vec<_>>());
                let rows = t.rows.borrow();
                array(match at { Some(p) => p.into_iter().map(|k| &rows[k]).filter(fits).cloned().map(Value::Obj).collect(), None => rows.iter().filter(fits).cloned().map(Value::Obj).collect() })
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
                // references go by their text, read once; texts by their keys of the dictionary, made once too
                let (all, wide) = (t.rows.borrow().iter().cloned().collect::<Vec<Rc<Obj>>>(), by.len());
                let mut keys: Vec<(Value, String)> = Vec::with_capacity(all.len() * wide);
                for r in &all {
                    for (i, _) in &by {
                        let v = cells(r)[*i].clone();
                        let s = match &v { Value::Ref(..) => crate::collate::key(&self.text(&v)?), Value::Str(s) => crate::collate::key(s), _ => String::new() };
                        keys.push((v, s));
                    }
                }
                let mut rows: Vec<(u64, u32)> = if wide == 0 { vec![] } else { crate::quick::heads(all.len(), |k| (&keys[k * wide].0, &keys[k * wide].1)) }.into_iter().zip(0..).collect();
                let down = by.first().is_some_and(|x| x.1);
                rows.sort_by(|a, b| {
                    if a.0 != b.0 { return if down { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) } }
                    for (n, (_, desc)) in by.iter().enumerate() {
                        let (x, y) = (&keys[a.1 as usize * wide + n], &keys[b.1 as usize * wide + n]);
                        let o = match (&x.0, &y.0) { (Value::Ref(..), Value::Ref(..)) => x.1.cmp(&y.1).then_with(|| x.0.order(&y.0)), (Value::Str(a), Value::Str(b)) => x.1.cmp(&y.1).then_with(|| a.cmp(b)), (Value::Num(a), Value::Num(b)) => crate::quick::compare(a, b), (a, b) => a.order(b) };
                        if o != Ordering::Equal { return if *desc { o.reverse() } else { o }; }
                    }
                    Ordering::Equal
                });
                *t.rows.borrow_mut() = rows.into_iter().map(|r| all[r.1 as usize].clone()).collect();
                Value::Undefined
            }
            "свернуть" | "groupby" => {
                let g = if self.text(need(0)?)?.trim().is_empty() { vec![] } else { self.cols(t, arg(0))? };
                let s = match arg(1) { Some(v) if !self.text(v)?.trim().is_empty() => self.cols(t, arg(1))?, _ => vec![] };
                // groups by the hash of their keys; `next`: another group with the same hash
                let (mut first, mut next, mut out) = (crate::fast::Map::<u64, usize>::default(), vec![], Vec::<Vec<Value>>::new());
                for r in t.rows.borrow().iter() {
                    let r = cells(r);
                    let mut h = crate::fast::Seed::default().build_hasher();
                    for i in &g { Key::of(&r[*i]).hash(&mut h) }
                    let start = first.entry(h.finish()).or_insert(out.len());
                    let mut k = *start;
                    while k < out.len() && !g.iter().enumerate().all(|(n, i)| Key::of(&out[k][n]) == Key::of(&r[*i])) { k = next[k] }
                    if k >= out.len() {
                        k = out.len();
                        // the new one stands before those with the same hash
                        next.push(if *start == k { usize::MAX } else { *start });
                        *start = k;
                        out.push(g.iter().map(|i| r[*i].clone()).chain(s.iter().map(|_| Value::int(0))).collect());
                    }
                    // like the platform: what is not a number does not add
                    for (n, i) in s.iter().enumerate() { if let (Value::Num(x), Value::Num(y)) = (&r[*i], &mut out[k][g.len() + n]) { *y = match crate::quick::numbers(crate::parser::Op::Add, x, y) { Some(z) => z, None => x.checked_add(*y).ok_or("Переполнение числа")? } } }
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
                for (r, v) in t.rows.borrow().iter().zip(x.borrow().iter()) { if let Some((h, w)) = row(r) { let v = fit(c, v); w.change(h)[c] = v; } }
                Value::Undefined
            }
            "заполнитьзначения" | "fillvalues" => {
                let (v, c) = (need(0)?, self.cols(t, arg(1))?);
                for r in t.rows.borrow().iter() { if let Some((h, w)) = row(r) { for i in &c { let v = fit(*i, v); w.change(h)[*i] = v; } } }
                Value::Undefined
            }
            "скопировать" | "copy" | "выгрузить" | "unload" | "скопироватьколонки" | "copycolumns" => {
                let only = low.contains("колонки") || low == "copycolumns";
                let c = self.cols(t, arg(if only { 0 } else { 1 }))?;
                let n = Table::default();
                n.cols.borrow_mut().extend(c.iter().map(|i| t.cols.borrow()[*i].clone()));
                *n.titles.borrow_mut() = t.titles.borrow().clone();
                if only { return Ok(Value::obj(Obj::Table(n))); }
                let rows = match arg(0) {
                    None | Some(Value::Undefined) => t.rows.borrow().clone(),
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
    /// `None`: they are not listed, one may only ask for each. Names of the properties of a value that `ЗаполнитьЗначенияСвойств` reads or writes.
    fn names(&self, v: &Value) -> Res<Option<Vec<String>>> {
        let fields = |m: usize, tab: Option<usize>| { let m = &self.cfg.objects[m]; match tab { Some(t) => &m.tabs[t].fields, None => &m.fields }.iter().map(|f| f.low.clone()).collect::<Vec<_>>() };
        Ok(Some(match v {
            Value::Ref(m, _) => fields(*m, None),
            Value::Obj(o) => match &**o {
                Obj::Struct(s) => s.borrow().iter().map(|n| n.low.to_string()).collect(),
                Obj::Leaf(Leaf { cols: c, .. }) | Obj::Row(c, _) => c.borrow().iter().map(|c| c.low.to_string()).collect(),
                Obj::Selection { rows, .. } => rows.cols.iter().map(|c| c.0.to_lowercase()).collect(),
                Obj::Data(d) => fields(d.meta, None),
                Obj::Record(r) | Obj::RecordManager(r) => { let mut v = fields(r.meta, r.tab); v.extend(r.more.borrow().iter().map(|c| c.0.low.to_string())); v }
                Obj::Part(p) => p.props.borrow().iter().map(|n| n.low.to_string()).collect(),
                Obj::Job(crate::jobs::Thing::Schedule(_)) => crate::schedule::fields(),
                Obj::Fixed(x) | Obj::Props(_, x) | Obj::Say(x) | Obj::Own(crate::own::Own::RecordKey(_, crate::own::Same(x))) => return self.names(&Value::Obj(x.clone())),
                _ => return Ok(None),
            },
            Value::Sys(..) => return Ok(None),
            _ => return Err("Значение не является значением объектного типа".into()),
        }))
    }
    pub(crate) fn fill(&self, dst: &Value, src: &Value, only: Option<String>, except: Option<String>) -> Res<()> {
        let set = |s: &Option<String>| s.as_ref().map(|s| list(s).map(str::to_lowercase).collect::<Vec<_>>());
        let (only, except) = (set(&only).filter(|v| !v.is_empty()), set(&except).unwrap_or_default());
        let (to, mut from) = (self.names(dst)?, self.names(src)?);
        // a structure takes the rows under a row of a tree, too
        if let (Value::Obj(d), Value::Obj(l), Some(from)) = (dst, src, &mut from) { if matches!((&**d, &**l), (Obj::Struct(_), Obj::Leaf(_))) { for n in ["строки", "родитель"] { if !from.iter().any(|f| f == n) { from.push(n.into()) } } } }
        // of the two sides at least one tells its properties, or the module does; the other is asked for each
        let all = from.clone().or_else(|| to.clone()).or_else(|| only.clone()).ok_or("Тип не поддерживается")?;
        let (sure_to, sure_from) = (to.is_some(), from.is_some());
        let (to, from) = (to.unwrap_or_else(|| all.clone()), from.unwrap_or_else(|| all.clone()));
        if let Some(n) = only.iter().flatten().find(|n| !to.contains(n) || !from.contains(n)) { return Err(format!("Поле объекта не обнаружено: «{n}»").into()); }
        for n in from.iter().filter(|n| to.contains(n) && !except.contains(n)) {
            if only.as_ref().is_some_and(|o| !o.contains(n)) { continue; }
            // the reference of an object is its own
            if n == "ссылка" && matches!(dst, Value::Obj(o) if matches!(**o, Obj::Data(_))) { continue; }
            let must = only.is_some();
            let v = match self.get(src, n) { Err(_) if !sure_from && !must => continue, v => v? };
            match self.set(dst, n, v) { Err(_) if !sure_to && !must => {} r => r? }
        }
        Ok(())
    }
}
