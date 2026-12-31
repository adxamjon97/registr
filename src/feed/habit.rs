//! A filter a person sets again and again: the window offers to open the list with it always. A filter that was agreed to is put back at every opening.
//! What is noticed lies among the settings of this very user, as his last filters do, and only while his work is counted (`usage.rs`); the counts themselves have no values.
use super::shared::said_value;
use super::*;
use crate::interp::{struct_put, Res};
use crate::meta::Ty;
use crate::settings::Store;
use crate::usage::Answer;

const NOTICED: &str = "ПривычныеОтборы";
const PINNED: &str = "ПостоянныеОтборы";
/// So many times in a row the same value, and no longer than so many days between two of them.
const TIMES: i64 = 5;
const DAYS: i64 = 14;

/// A column of a list and the value it is narrowed to. `place`: whose list it is, see [`Feed::place_name`] and [`Interp::bar_place`]; `field`: in lower case.
#[derive(Clone, Debug)]
pub struct Habit { pub place: String, pub field: String, pub value: Value, pub text: String }
impl Habit { fn key(&self) -> String { key(&self.place, &self.field) } fn asked(&self) -> String { format!("Filter|{}", self.key()) } }
fn key(place: &str, field: &str) -> String { format!("{place}|{field}") }

impl Interp {
    fn of_place(&self, what: &str, place: &str) -> Vec<(String, Value)> { self.settings(Store::System, what).unwrap_or_default().into_iter().filter_map(|(k, v)| { let (p, f) = k.rsplit_once('|')?; (p == place).then(|| (f.to_string(), v)) }).collect() }
    /// A filter was set by the person. A fault here is nobody's fault: the list is narrowed all the same.
    pub fn notice_filter(&self, place: &str, field: &str, v: &Value) {
        if !self.counted() { return }
        let (field, today) = (field.to_lowercase(), crate::value::now().div_euclid(86400));
        let whole = |v: Res| if let Ok(Value::Num(n)) = v { rust_decimal::prelude::ToPrimitive::to_i64(&n).unwrap_or(0) } else { 0 };
        let was = self.of_place(NOTICED, place).into_iter().find(|x| x.0 == field).map(|x| x.1);
        let times = was.filter(|w| today - whole(self.get(w, "день")) <= DAYS && self.get(w, "значение").is_ok_and(|w| w.eq(v))).map_or(0, |w| whole(self.get(&w, "раз")));
        let s = RefCell::new(vec![]);
        for (n, v) in [("Значение", v.clone()), ("Раз", Value::int(times.min(TIMES) + 1)), ("День", Value::int(today))] { if struct_put(&s, n, v).is_err() { return } }
        let _ = self.keep_settings(&[(Store::System, NOTICED, &key(place, &field), Some(Value::obj(Obj::Struct(s))))]);
    }
    /// What may be offered about this list: one thing a day in the whole base, and nothing that is there already or was declined. `ty`: the type of a column, `None` when the list has it no more.
    pub fn habit(&self, place: &str, ty: &dyn Fn(&str) -> Option<Ty>) -> Option<Habit> {
        if !self.counted() || self.db.alone() { return None }
        let pins = self.of_place(PINNED, place);
        for (field, v) in self.of_place(NOTICED, place) {
            let (Ok(value), Ok(n)) = (self.get(&v, "значение"), self.get(&v, "раз")) else { continue };
            if !matches!(n, Value::Num(n) if n >= TIMES.into()) || pins.iter().any(|p| p.0 == field && p.1.eq(&value)) { continue }
            let Some(text) = ty(&field).and_then(|ty| said_value(self, &value, &ty)) else { continue };
            let h = Habit { place: place.into(), field, value, text };
            if self.may_offer(&h.asked()) { return Some(h) }
        }
        None
    }
    /// `Yes`: from now on the list opens with it; the caller narrows the open one.
    pub fn answer_habit(&self, h: &Habit, a: Answer) -> Result<(), String> {
        if a == Answer::Yes { self.pin_filter(h, true)? }
        self.answer_offer(&h.asked(), a).map_err(|x| x.to_string())
    }
    /// Puts the filter among those the list opens with, or takes it away.
    pub fn pin_filter(&self, h: &Habit, on: bool) -> Result<(), String> { self.keep_settings(&[(Store::System, PINNED, &h.key(), on.then(|| h.value.clone()))]).map_err(|x| x.to_string()) }
    /// Filters this list opens with. Those that do not suit any more are left out.
    pub fn pinned_filters(&self, place: &str, ty: &dyn Fn(&str) -> Option<Ty>) -> Vec<Habit> {
        self.of_place(PINNED, place).into_iter().filter_map(|(field, value)| { let text = said_value(self, &value, &ty(&field)?)?; Some(Habit { place: place.into(), field, value, text }) }).collect()
    }
    /// Nothing noticed stays; filters the person has agreed to do.
    pub(crate) fn forget_habits(&self) -> Res<()> { let all = self.settings(Store::System, NOTICED)?; self.keep_settings(&all.iter().map(|x| (Store::System, NOTICED, &*x.0, None)).collect::<Vec<_>>()) }
}
