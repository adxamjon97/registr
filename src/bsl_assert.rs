//! `Проверить`, in English `Assert`: what a test of a configuration expects. `Проверить.Равно(Факт, Ожидание, Пояснение)` raises an exception with both values.
//! The name is the last to be looked for: a variable, an attribute or a common module of the configuration with the same name wins.
//! Names that are words of the language in 1C have a second, plain name: `ЭтоИстина`, `ЭтоЛожь`, `ВызываетИсключение`.
use crate::extra::{value, Extra};
use crate::interp::{Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::lexer::Sym;
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::rc::Rc;

struct Assert;
pub(crate) fn root(low: &str) -> Option<Value> { matches!(low, "проверить" | "assert").then(|| value(Assert)) }

/// Two values that are not equal, and where they stand inside of what was compared.
struct Differ { path: String, fact: String, want: String }
/// Things inside of things are compared so deep.
const DEEP: usize = 30;
/// Longer texts are cut in a message.
const LONG: usize = 300;

/// A value for a message: a text stands in quotes, a collection shows what it holds.
fn show(i: &Interp, v: &Value, deep: usize) -> Res<String> {
    let list = |v: &[Value]| -> Res<String> { Ok(v.iter().take(20).map(|x| show(i, x, deep + 1)).collect::<Res<Vec<_>>>()?.join(", ") + if v.len() > 20 { ", …" } else { "" }) };
    let t = match v {
        Value::Undefined => "Неопределено".into(),
        Value::Null => "Null".into(),
        Value::Str(t) => format!("«{t}»"),
        Value::Ref(_, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]) => format!("пустая ссылка ({})", i.text(&i.type_of(v))?),
        Value::Obj(o) if deep < 3 => match &**o {
            Obj::Fixed(o) => show(i, &Value::Obj(o.clone()), deep)?,
            Obj::Array(a) => format!("[{}]", list(&a.borrow().clone())?),
            Obj::Struct(s) => { let s: Vec<_> = s.borrow().iter().map(|n| (n.name.clone(), n.value.clone())).collect(); format!("{{{}}}", s.iter().take(20).map(|(n, v)| Ok(format!("{n}: {}", show(i, v, deep + 1)?))).collect::<Res<Vec<_>>>()?.join(", ")) }
            _ => i.text(v)?,
        },
        _ => i.text(v)?,
    };
    Ok(if t.chars().count() > LONG { t.chars().take(LONG).chain(['…']).collect() } else { t })
}
/// The first place where two values differ. Collections are compared by what they hold, everything else as `=` does it.
fn differ(i: &Interp, fact: &Value, want: &Value, path: &str, deep: usize) -> Res<Option<Differ>> {
    if fact.eq(want) { return Ok(None) }
    let count = |a: usize, b: usize| (a != b).then(|| Differ { path: format!("{path}.Количество()"), fact: a.to_string(), want: b.to_string() });
    let inner = |v: &Value| match v { Value::Obj(o) => Some(match &**o { Obj::Fixed(o) => o.clone(), _ => o.clone() }), _ => None };

    if let (Some(a), Some(b), true) = (inner(fact), inner(want), deep < DEEP) {
        if Rc::ptr_eq(&a, &b) { return Ok(None) }
        match (&*a, &*b) {
            (Obj::Array(a), Obj::Array(b)) => {
                let (a, b) = (a.borrow().clone(), b.borrow().clone());
                for (n, (a, b)) in a.iter().zip(&b).enumerate() { if let Some(d) = differ(i, a, b, &format!("{path}[{n}]"), deep + 1)? { return Ok(Some(d)) } }
                return Ok(count(a.len(), b.len()))
            }
            (Obj::Struct(a), Obj::Struct(b)) => {
                let fields = |s: &std::cell::RefCell<Vec<crate::objects::Named>>| s.borrow().iter().map(|n| (n.low.clone(), n.name.clone(), n.value.clone())).collect::<Vec<_>>();
                let (a, b) = (fields(a), fields(b));
                for (low, name, v) in &b {
                    let at = format!("{path}.{name}");
                    let Some(x) = a.iter().find(|x| x.0 == *low) else { return Ok(Some(Differ { path: at, fact: "нет такого свойства".into(), want: show(i, v, 0)? })) };
                    if let Some(d) = differ(i, &x.2, v, &at, deep + 1)? { return Ok(Some(d)) }
                }
                return Ok(match a.iter().find(|x| !b.iter().any(|y| y.0 == x.0)) { Some(x) => Some(Differ { path: format!("{path}.{}", x.1), fact: show(i, &x.2, 0)?, want: "нет такого свойства".into() }), None => None })
            }
            (Obj::Map(a), Obj::Map(b)) => {
                let pairs = |m: &std::cell::RefCell<crate::objects::MapObj>| m.borrow().items.iter().flatten().cloned().collect::<Vec<_>>();
                let (a, b) = (pairs(a), pairs(b));
                for (k, v) in &b {
                    let at = format!("{path}[{}]", show(i, k, 1)?);
                    let Some(x) = a.iter().find(|x| x.0.eq(k)) else { return Ok(Some(Differ { path: at, fact: "нет такого ключа".into(), want: show(i, v, 0)? })) };
                    if let Some(d) = differ(i, &x.1, v, &at, deep + 1)? { return Ok(Some(d)) }
                }
                return Ok(count(a.len(), b.len()))
            }
            (Obj::Table(a), Obj::Table(b)) => {
                let heads = |t: &crate::objects::Table| t.cols.borrow().iter().map(|c| c.name.to_string()).collect::<Vec<_>>();
                let (x, y) = (heads(a), heads(b));
                if x.len() != y.len() || x.iter().zip(&y).any(|(x, y)| x.to_lowercase() != y.to_lowercase()) { return Ok(Some(Differ { path: format!("{path}.Колонки"), fact: x.join(", "), want: y.join(", ") })) }
                let rows = |t: &crate::objects::Table| t.rows.borrow().iter().map(|r| if let Obj::Row(_, c) = &**r { c.borrow().clone() } else { vec![] }).collect::<Vec<_>>();
                let (a, b) = (rows(a), rows(b));
                for (n, (a, b)) in a.iter().zip(&b).enumerate() {
                    for ((a, b), name) in a.iter().zip(b).zip(&x) { if let Some(d) = differ(i, a, b, &format!("{path}[{n}].{name}"), deep + 1)? { return Ok(Some(d)) } }
                }
                return Ok(count(a.len(), b.len()))
            }
            _ => {}
        }
    }

    let (mut a, mut b) = (show(i, fact, 0)?, show(i, want, 0)?);
    // 1 and "1", two things of one name
    if a == b || std::mem::discriminant(fact) != std::mem::discriminant(want) { for (t, v) in [(&mut a, fact), (&mut b, want)] { if !matches!(v, Value::Undefined | Value::Null) { *t += &format!(" ({})", i.text(&i.type_of(v))?) } } }
    if a == b { b += ", но другое значение" }
    Ok(Some(Differ { path: path.into(), fact: a, want: b }))
}

/// The exception of an expectation that is not met; the words of the test go first.
fn unmet(i: &Interp, name: &str, note: Option<&Value>, text: String) -> Res<Exc> {
    let note = note.map(|n| i.text(n)).transpose()?.filter(|n| !n.trim().is_empty());
    Ok(Exc::unmet(format!("{}: {text}", note.unwrap_or_else(|| format!("Проверить.{name}")))))
}
/// `Исключение("Модуль.Метод", Параметры, Текст, Пояснение)` or `Исключение(Объект, "Метод", Параметры, Текст, Пояснение)`: the call has to fail, and its error to have the text inside. Gives the text of the error.
fn throws(i: &Interp, a: &[Value]) -> Res {
    let (target, rest) = match need(a, 0)? { v @ Value::Str(_) => (v, &a[1..]), v => (v, a.get(2..).unwrap_or(&[])) };
    let mut args = match given(rest, 0) {
        None | Some(Value::Undefined) => vec![],
        Some(Value::Obj(o)) => match &**o { Obj::Array(v) => v.borrow().clone(), Obj::Fixed(v) => if let Obj::Array(v) = &**v { v.borrow().clone() } else { return Err("Проверить.Исключение: параметры нужны массивом".into()) }, _ => return Err("Проверить.Исключение: параметры нужны массивом".into()) },
        _ => return Err("Проверить.Исключение: параметры нужны массивом".into()),
    };
    let r = match target {
        Value::Str(path) => { i.exported(path)?; i.call_handler(path, &mut args) }
        o => { let name = i.text(need(a, 1)?)?; i.method(o, &Sym::new(&name), &mut args) }
    };

    let want = given(rest, 1).map(|t| i.text(t)).transpose()?.unwrap_or_default();
    let note = given(rest, 2);
    match r {
        Ok(_) => Err(unmet(i, "Исключение", note, if want.is_empty() { "ожидалось исключение, но его не было".into() } else { format!("ожидалось исключение «{want}», но его не было") })?),
        // an expectation inside of the call, or a person who has stopped the work
        Err(x) if x.is_unmet() || i.broken() || crate::db::stopped(&x.text) => Err(x),
        Err(x) if !x.to_string().to_lowercase().contains(&want.to_lowercase()) => Err(unmet(i, "Исключение", note, format!("ожидалось исключение «{want}», получено «{x}»"))?),
        Err(x) => Ok(Value::str(&x.text)),
    }
}

impl Extra for Assert {
    fn kind(&self) -> &'static str { "ПроверкиТеста" }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let bad = match low {
            "равно" | "equal" => differ(i, need(a, 0)?, need(a, 1)?, "", 0)?.map(|d| {
                let at = if d.path.is_empty() { String::new() } else { format!("{}: ", d.path.trim_start_matches('.')) };
                ("Равно", 2, format!("{at}ожидалось {}, получено {}", d.want, d.fact))
            }),
            "неравно" | "notequal" => if differ(i, need(a, 0)?, need(a, 1)?, "", 0)?.is_none() { Some(("НеРавно", 2, format!("ожидалось другое значение, получено {}", show(i, &a[0], 0)?))) } else { None },
            "истина" | "этоистина" | "true" | "istrue" => differ(i, need(a, 0)?, &Value::Bool(true), "", 0)?.map(|d| ("Истина", 1, format!("ожидалось Истина, получено {}", if matches!(a[0], Value::Bool(_)) { "Ложь".into() } else { d.fact }))),
            "ложь" | "этоложь" | "false" | "isfalse" => differ(i, need(a, 0)?, &Value::Bool(false), "", 0)?.map(|d| ("Ложь", 1, format!("ожидалось Ложь, получено {}", if matches!(a[0], Value::Bool(_)) { "Истина".into() } else { d.fact }))),
            "заполнено" | "filled" => {
                let mut v = vec![need(a, 0)?.clone()];
                let full = i.builtin("значениезаполнено", &mut v).transpose()?.is_some_and(|v| v.eq(&Value::Bool(true)));
                if full { None } else { Some(("Заполнено", 1, format!("ожидалось заполненное значение, получено {}", show(i, &a[0], 0)?))) }
            }
            "исключение" | "вызываетисключение" | "exception" | "throws" => return throws(i, a).map(Some),
            _ => return Ok(None),
        };
        match bad { Some((name, at, text)) => Err(unmet(i, name, given(a, at), text)?), None => Ok(Some(Value::Undefined)) }
    }
}
