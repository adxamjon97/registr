//! Files that a person drops onto an element of a form: `ПроверкаПеретаскивания`, `Перетаскивание`, `ПараметрыПеретаскивания`, `СпособПеретаскиванияФайлов`.
use crate::builtins::props;
use crate::form::{form, What};
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::wait::{then, Promise};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }
fn action(n: &str) -> Value { Value::Sys("ДействиеПеретаскивания".into(), n.into()) }
/// `СсылкаНаФайл` and the description of a file that has been put onto the server.
pub(crate) fn file_ref(i: &Interp, path: &str) -> Res {
    let f = i.create("файл", &[Value::str(path)])?;
    props("СсылкаНаФайл", vec![("Имя", i.get(&f, "имя")?), ("Расширение", i.get(&f, "расширение")?), ("Файл", f)])
}
pub(crate) fn put_note(address: Value, link: Value, cancelled: bool) -> Res { props("ОписаниеПомещенногоФайла", vec![("Адрес", address), ("СсылкаНаФайл", link), ("ПомещениеФайлаОтменено", Value::Bool(cancelled))]) }

impl Interp {
    /// The element that takes files dropped at `item`: itself or the nearest one around it with a handler of `Перетаскивание`.
    pub fn takes_files(&self, o: &Rc<Obj>, item: usize) -> Option<usize> {
        let f = form(o);
        let (l, mut k) = (f.items.borrow(), item);
        loop {
            let x = &l[k];
            if x.gone || !x.visible || !x.enabled { return None }
            // `РазрешитьПеретаскивание` is a property of tables; other elements are asked by having the handler
            let shut = x.what == What::Table && x.look.iter().rev().find(|a| a.0 == "разрешитьперетаскивание").is_none_or(|a| !matches!(a.1, Value::Bool(true)));
            if !shut && x.event("drag").is_some_and(|h| f.def.module.as_ref().is_some_and(|m| m.method(h).is_some())) { return Some(k) }
            if k == 0 { return None }
            k = x.parent;
        }
    }
    /// Files are dropped onto an element; `row` and `field` are for a table. False: the module does not want them.
    pub fn drop_files(&self, o: &Rc<Obj>, item: usize, row: Option<usize>, field: Option<usize>, files: &[impl AsRef<Path>]) -> Res<bool> {
        let (table, link) = { let x = &form(o).items.borrow()[item]; (x.what == What::Table, !x.look.iter().rev().any(|a| a.0 == "способперетаскиванияфайлов" && matches!(&a.1, Value::Sys(_, n) if &**n == "КакФайл"))) };
        let mut l = files.iter().map(|p| { let p = p.as_ref().to_string_lossy(); if link { file_ref(self, &p) } else { self.create("файл", &[Value::str(&p)]) } }).collect::<Res<Vec<_>>>()?;
        if l.is_empty() { return Ok(false) }
        let v = if l.len() == 1 { l.remove(0) } else { array(l) };
        let what = props("ПараметрыПеретаскивания", vec![("Действие", action("Копирование")), ("ДопустимыеДействия", Value::Sys("ДопустимыеДействияПеретаскивания".into(), "Копирование".into())), ("Значение", v)])?;
        let args = || -> Res<Vec<Value>> {
            let mut a = vec![Interp::item_value(o, item), what.clone(), Value::Bool(true)];
            if table { a.push(self.row_id(o, item, row)?); a.push(field.map_or(Value::Undefined, |k| Interp::item_value(o, k))) }
            Ok(a)
        };
        self.fire(o, item, "dragcheck", args()?)?;
        if matches!(self.get(&what, "действие")?, Value::Sys(_, n) if &*n == "Отмена") { return Ok(false) }
        self.fire(o, item, "drag", args()?)?;
        Ok(true)
    }
    /// `НачатьПомещениеФайлаНаСервер`, `ПоместитьФайлНаСерверАсинх` and those of several files: a handler sees what goes and may refuse, another one how far it is.
    /// `a`: (ХодВыполнения, ПередНачалом, …); the addresses come from `put`.
    pub(crate) fn put_refs(&self, a: &[Value], files: &Value, many: bool, put: impl Fn(&str) -> Res) -> Res {
        if let Value::Undefined = files { return Ok(Value::Undefined) }
        let mut links = vec![];
        while let Some(x) = self.nth(files, links.len())? { links.push((self.text(&x)?, file_ref(self, &self.text(&x)?)?)) }
        let all = if many { array(links.iter().map(|l| l.1.clone()).collect()) } else { links.first().map_or(Value::Undefined, |l| l.1.clone()) };
        // (file, … , Отказ, ДополнительныеПараметры); true: it is refused
        let ask = |n: usize, mut v: Vec<Value>| -> Res<bool> {
            let Some(Value::Obj(h)) = given(a, n) else { return Ok(false) };
            let Obj::Notify { method, target, extra, .. } = &**h else { return Ok(false) };
            if method.is_empty() { return Ok(false) }
            let at = v.len();
            v.extend([Value::Bool(false), extra.clone()]);
            Ok(matches!(self.notify_call(target, method, v)?.get(at), Some(Value::Bool(true))))
        };
        let mut no = ask(1, vec![all.clone()])?;
        let (mut out, n) = (vec![], links.len());
        for (k, (path, link)) in links.into_iter().enumerate() {
            let to = if no { Value::Undefined } else { put(&path)? };
            out.push(put_note(to, link.clone(), no)?);
            let mut v = vec![if many { all.clone() } else { link }, Value::int(100)];
            // of several files both numbers: of this one and of all
            if many { v.push(Value::int(((k + 1) * 100 / n) as i64)); }
            if !no { no = ask(0, v)? }
        }
        Ok(if many { array(out) } else { out.pop().unwrap_or(Value::Undefined) })
    }
    /// (Завершение, ХодВыполнения, ПередНачалом, Адрес, Файл или диалог, Форма); of several files there is no address.
    pub(crate) fn begin_put(&self, a: &[Value], many: bool) -> Res {
        let p = self.later_function(if many { "поместитьфайлынасерверасинх" } else { "поместитьфайлнасерверасинх" }, &mut a.get(1..).unwrap_or_default().to_vec()).unwrap_or(Ok(Value::Undefined))?;
        let to = need(a, 0)?.clone();
        then(self, &p, move |i, r| i.notify_all(&to, vec![r?]))?;
        Ok(Value::Undefined)
    }
}
/// A promise that is settled later by what `f` makes of another one.
pub(crate) fn made_of(i: &Interp, p: &Value, f: impl FnOnce(&Interp, Value) -> Res + 'static) -> Res {
    let out = Promise::open();
    let to = out.clone();
    then(i, p, move |i, r| { let r = r.and_then(|v| f(i, v)); match crate::extra::of::<Promise>(&to) { Some(p) => p.settle(i, r), None => Ok(()) } })?;
    Ok(out)
}
