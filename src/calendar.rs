//! The field of a calendar (`ПолеКалендаря`): the days it shows, those a person has chosen (`ВыделенныеДаты`), the colours that `ПриВыводеПериода` gives, `Выбор`.
use crate::builtins::props;
use crate::form::form;
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::shown::Dress;
use crate::value::{make_date, split_date, Value, DAY};
use std::cell::RefCell;
use std::rc::Rc;

const AGAIN: &str = "\0again";
const CHOSEN: &str = "\0dates";
fn month(d: i64, by: i64) -> i64 { let (y, m, ..) = split_date(d); let n = y as i64 * 12 + m as i64 - 1 + by; make_date(n.div_euclid(12) as _, (n.rem_euclid(12) + 1) as _, 1, 0, 0, 0) }
/// The days of a field from the first to the last, and how many months stand in a row.
#[derive(Clone, Debug, PartialEq)]
pub struct Span { pub from: i64, pub to: i64, pub wide: usize }

impl Interp {
    pub fn is_calendar(&self, o: &Rc<Obj>, item: usize) -> bool { matches!(form(o).items.borrow()[item].tag.as_str(), "CalendarField" | "ПолеКалендаря") }
    /// `НачалоПериодаОтображения`, `КонецПериодаОтображения`; without them as many months as the form says, from that of the value. `by`: months a person has turned.
    pub fn span(&self, o: &Rc<Obj>, item: usize, by: i64) -> Span {
        let i = form(o).items.borrow()[item].clone();
        let look = |n: &str| i.look.iter().rev().find(|x| x.0 == n).map(|x| x.1.clone());
        let date = |n: &str| match look(n) { Some(Value::Date(d)) if d != 0 => Some(d), _ => None };
        let num = |n: &str| match look(n) { Some(Value::Num(n)) => usize::try_from(n).unwrap_or(0), _ => 0 };
        let (wide, high) = (num("ширинавмесяцах"), num("высотавмесяцах"));
        let (from, to) = (date("началопериодаотображения"), date("конецпериодаотображения"));
        let at = match self.path_value(o, &i.path) { Ok(Value::Date(d)) if d != 0 => d, _ => crate::value::now() };
        // a year needs no turning, all of it is on the page
        let months = (wide.max(1) * high.max(1)).min(24) as i64;
        let first = month(from.unwrap_or(at), if to.is_some() { 0 } else { by });
        let last = to.map(|t| t.min(month(first, 24) - 1)).unwrap_or_else(|| month(first, months) - 1);
        Span { from: first, to: last.max(first), wide: wide.max(1) }
    }
    /// `Обновить()`: the days are asked for their colours again. The window knows it by this number.
    pub(crate) fn days_again(&self, o: &Rc<Obj>, item: usize) {
        let n = self.days_asked(o, item) + 1;
        let look = &mut form(o).items.borrow_mut()[item].look;
        look.retain(|x| x.0 != AGAIN);
        look.push((AGAIN.into(), Value::int(n)));
    }
    pub fn days_asked(&self, o: &Rc<Obj>, item: usize) -> i64 { form(o).items.borrow()[item].look.iter().find(|x| x.0 == AGAIN).and_then(|x| crate::interp::secs(&x.1).ok()).unwrap_or(0) }
    /// How the days look: `ПриВыводеПериода(Элемент, ОформлениеПериода)`.
    pub fn days_dress(&self, o: &Rc<Obj>, item: usize, s: &Span) -> Res<Vec<Dress>> {
        let n = ((s.to - s.from).div_euclid(DAY) + 1).max(0) as usize;
        if !form(o).items.borrow()[item].events.iter().any(|e| e.0 == "onperiodoutput") { return Ok(vec![Dress::default(); n]) }
        let days = (0..n as i64).map(|k| props("ОформлениеДаты", vec![("Дата", Value::Date(s.from + k * DAY)), ("ЦветТекста", Value::Undefined), ("ЦветФона", Value::Undefined), ("Шрифт", Value::Undefined), ("Текст", Value::str(""))])).collect::<Res<Vec<_>>>()?;
        let all = Value::obj(Obj::Array(RefCell::new(days.clone())));
        let p = props("ОформлениеПериода", vec![("НачалоПериода", Value::Date(s.from)), ("КонецПериода", Value::Date(s.to)), ("Даты", all)])?;
        self.fire(o, item, "onperiodoutput", vec![Interp::item_value(o, item), p])?;
        days.iter().map(|d| Ok(Dress { fore: crate::shown::color(&self.cfg, &self.get(d, "цветтекста")?), back: crate::shown::color(&self.cfg, &self.get(d, "цветфона")?), ..Default::default() })).collect()
    }
    /// `ВыделенныеДаты`: an array that a module may change, too.
    pub(crate) fn chosen_dates(&self, o: &Rc<Obj>, item: usize) -> Value {
        if let Some(v) = form(o).items.borrow()[item].look.iter().find(|x| x.0 == CHOSEN) { return v.1.clone() }
        let v = Value::obj(Obj::Array(RefCell::new(vec![])));
        form(o).items.borrow_mut()[item].look.push((CHOSEN.into(), v.clone()));
        v
    }
    pub fn chosen_days(&self, o: &Rc<Obj>, item: usize) -> Vec<i64> { match self.chosen_dates(o, item) { Value::Obj(a) => match &*a { Obj::Array(a) => a.borrow().iter().filter_map(|v| if let Value::Date(d) = v { Some(d - d.rem_euclid(DAY)) } else { None }).collect(), _ => vec![] }, _ => vec![] } }
    /// A person has taken these days; the last of them is the value of the field.
    pub fn choose_days(&self, o: &Rc<Obj>, item: usize, days: &[i64]) -> Res<()> {
        if let Value::Obj(a) = self.chosen_dates(o, item) { if let Obj::Array(a) = &*a { *a.borrow_mut() = days.iter().map(|d| Value::Date(*d)).collect() } }
        match days.last() { Some(d) if self.editable(o, item) => self.enter(o, item, None, Value::Date(*d)), _ => Ok(()) }
    }
    /// Two clicks on a day: `Выбор(Элемент, ВыбраннаяДата)`.
    pub fn take_day(&self, o: &Rc<Obj>, item: usize, day: i64) -> Res<()> { self.fire(o, item, "selection", vec![Interp::item_value(o, item), Value::Date(day)]).map(|_| ()) }
}
