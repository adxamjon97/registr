//! What lists of the window and lists of forms of the configuration have in common: what is remembered of a list between visits,
//! the text of a calculated column, and what stands around the rows on paper.
use super::tally::{has, pack_span, span_of};
use super::*;
use crate::interp::struct_put;
use crate::meta::Ty;
use crate::report::Span;

/// The filters, the column of the person and the choice of totals as they are kept. Fields are named in lower case.
#[derive(Clone, Default)]
pub(super) struct Kept { pub span: Option<Span>, pub posted: Option<bool>, pub only: Vec<(String, Value)>, pub calc: Option<Calc>, pub said: HashMap<String, bool>, pub more: Vec<Cond>, pub order: Option<Vec<Sort>>, pub groups: Option<Vec<String>>, pub paints: Vec<Paint> }
impl Kept {
    /// `None`: there is nothing to keep.
    pub fn pack(&self) -> Result<Option<Value>, String> {
        let make = |all: Vec<(&str, Value)>| -> Result<Value, String> { let s = RefCell::new(vec![]); for (n, v) in all { struct_put(&s, n, v).map_err(|x| x.to_string())? } Ok(Value::obj(Obj::Struct(s))) };
        let array = |v: Vec<Value>| Value::obj(Obj::Array(RefCell::new(v)));
        let mut all = vec![];
        if let Some(s) = self.span { all.push(("Период", pack_span(s)?)) }
        if let Some(y) = self.posted { all.push(("Проведен", Value::Bool(y))) }
        let only = self.only.iter().map(|(n, v)| make(vec![("Поле", Value::str(n)), ("Значение", v.clone())])).collect::<Result<Vec<_>, _>>()?;
        if !only.is_empty() { all.push(("Отбор", array(only))) }
        if let Some(c) = &self.calc { all.push(("Расчет", make(vec![("Имя", Value::str(&c.name)), ("А", Value::str(&c.a)), ("Действие", Value::str(&c.op.to_string())), ("Б", Value::str(&c.b))])?)) }
        let mut said: Vec<_> = self.said.iter().collect();
        said.sort();
        if !said.is_empty() { all.push(("Итоги", array(said.into_iter().map(|(n, y)| make(vec![("Поле", Value::str(n)), ("Да", Value::Bool(*y))])).collect::<Result<Vec<_>, _>>()?))) }
        let cond = |c: &Cond| -> Result<Vec<(&str, Value)>, String> { Ok(vec![("Поле", Value::str(&c.path)), ("Вид", Value::str(&c.how)), ("Включено", Value::Bool(c.on)), match c.span { Some(s) => ("Период", pack_span(s)?), None => ("Значение", values(&c.value).map_or_else(|| c.value.clone(), array)) }]) };
        if !self.more.is_empty() { all.push(("Условия", array(self.more.iter().map(|c| make(cond(c)?)).collect::<Result<_, _>>()?))) }
        if let Some(o) = &self.order { all.push(("Порядок", array(o.iter().map(|s| make(vec![("Поле", Value::str(&s.path)), ("Убывание", Value::Bool(s.down))])).collect::<Result<_, _>>()?))) }
        if let Some(g) = &self.groups { all.push(("Группировка", array(g.iter().map(|g| Value::str(g)).collect()))) }
        if !self.paints.is_empty() { all.push(("Цвета", array(self.paints.iter().map(|p| make([("Фон", Value::Bool(p.back)), ("Цвет", Value::int(p.tone as i64))].into_iter().chain(cond(&p.cond)?).collect())).collect::<Result<_, _>>()?))) }
        if all.is_empty() { Ok(None) } else { make(all).map(Some) }
    }
    pub fn read(i: &Interp, v: &Value) -> Kept {
        let get = |v: &Value, n: &str| if has(v, n) { i.get(v, n).ok() } else { None };
        let text = |v: &Value, n: &str| match get(v, n) { Some(Value::Str(t)) => t.to_string(), _ => String::new() };
        let list = |n: &str| match get(v, n) { Some(Value::Obj(o)) => if let Obj::Array(a) = &*o { a.borrow().clone() } else { vec![] }, _ => vec![] };
        let on = |v: &Value, n: &str| matches!(get(v, n), Some(Value::Bool(true)));
        let cond = |x: &Value| Cond { on: on(x, "включено"), path: text(x, "поле"), how: text(x, "вид"), value: get(x, "значение").unwrap_or(Value::Undefined), span: get(x, "период").and_then(|p| span_of(i, &p)) };
        let number = |v: &Value, n: &str| match get(v, n) { Some(Value::Num(n)) => usize::try_from(n).unwrap_or(usize::MAX), _ => usize::MAX };
        Kept {
            more: list("условия").iter().map(cond).collect(),
            order: has(v, "порядок").then(|| list("порядок").iter().map(|x| Sort { path: text(x, "поле"), down: on(x, "убывание") }).collect()),
            groups: has(v, "группировка").then(|| list("группировка").iter().filter_map(|g| if let Value::Str(g) = g { Some(g.to_string()) } else { None }).collect()),
            paints: list("цвета").iter().map(|x| Paint { back: on(x, "фон"), tone: number(x, "цвет"), cond: cond(x) }).collect(),
            span: get(v, "период").and_then(|p| span_of(i, &p)),
            posted: match get(v, "проведен") { Some(Value::Bool(y)) => Some(y), _ => None },
            only: list("отбор").iter().filter_map(|x| Some((text(x, "поле"), get(x, "значение")?))).collect(),
            calc: get(v, "расчет").map(|c| Calc { name: text(&c, "имя"), a: text(&c, "а"), op: text(&c, "действие").chars().next().unwrap_or(' '), b: text(&c, "б") }),
            said: list("итоги").iter().map(|x| (text(x, "поле"), matches!(get(x, "да"), Some(Value::Bool(true))))).collect(),
        }
    }
}
/// A kept value of a filter in words. `None`: the thing is gone and has no name.
pub(super) fn said_value(i: &Interp, v: &Value, ty: &Ty) -> Option<String> {
    let t = if matches!(v, Value::Bool(_)) { show(i, v) } else { show_field(i, v, ty) };
    if matches!(v, Value::Ref(_, id) if *id != ROOT) && (t.is_empty() || t.starts_with('<')) { None } else { Some(t) }
}
impl Calc {
    /// The column for a query: `a` and `b` are its terms there.
    pub(super) fn text(&self, a: &str, b: &str, digits: u32) -> String {
        let x = match self.op { '×' => format!("{a} * {b}"), '÷' => format!("ВЫБОР КОГДА {b} = 0 ТОГДА 0 ИНАЧЕ {a} / {b} КОНЕЦ"), '+' => format!("{a} + {b}"), _ => format!("{a} - {b}") };
        format!("ВЫРАЗИТЬ({x} КАК ЧИСЛО(31, {digits}))")
    }
}
/// What the rows are chosen by, in words.
pub(super) fn words<'a>(span: Option<Span>, posted: Option<bool>, only: impl Iterator<Item = (String, &'a str)>, find: &str) -> Vec<String> {
    let mut w = vec![];
    if let Some(s) = span { w.push(t!("Период: {t}", t = s.text())) }
    if let Some(y) = posted { w.push(if y { t!("Проведён") } else { t!("Не проведён") }.to_string()) }
    w.extend(only.map(|(n, t)| format!("{n}: {}", if t.trim().is_empty() { t!("пусто") } else { t })));
    if !find.trim().is_empty() { w.push(t!("Найти: {t}", t = find.trim())) }
    w
}
/// What stands around `shown` rows on paper. `foot`: the totals by the numbers of columns, `t`: all the rows they are of.
pub(super) fn around(words: &[String], base: &str, shown: usize, t: &Tally, mut foot: Vec<(usize, String)>) -> Around {
    let n = t.count.to_string();
    let word = t!("Итого: {n}", n);
    if foot.iter().all(|f| f.0 != 0) { foot.push((0, word)) }
    let mut after = vec![];
    if shown < t.count { after.push(t!("Напечатаны первые {n} {n|строка|строки|строк} из {all}. Итоги посчитаны по всем", n = shown, all = t.count)) }
    if t.marked > 0 { after.push(t!("Помеченные на удаление не входят в итоги: {n}", n = t.marked)) }
    let under = vec![if words.is_empty() { t!("Без отборов").to_string() } else { words.join(" · ") }, format!("{}{}", if base.is_empty() { String::new() } else { format!("{base}, ") }, crate::value::date_text(crate::value::now(), "dd.MM.yyyy HH:mm"))];
    Around { under, foot, after: after.join(". ") }
}
