//! `ПоказатьВводЗначения`, `ПоказатьВводСтроки`, `ПоказатьВводЧисла`, `ПоказатьВводДаты`: what a window asks a person for. One dialog is enough for all of them.
use crate::choice::Rule;
use crate::interp::{idx, truth, Interp, Res};
use crate::meta::{std_field, Field, Ty};
use crate::objects::Obj;
use crate::report::Span;
use crate::schedule::{schedule_of, schedule_value, Schedule};
use crate::sheet::{font_of, font_value, Font};
use crate::ui::{title, trouble, value, Edit};
use crate::value::Value;
use rust_decimal::Decimal;
use std::sync::Arc;

pub struct Input {
    /// The question over the field.
    pub title: String,
    /// A field for every type the value may be of; usually one.
    pub kinds: Vec<(String, Field)>,
    /// Which of them is shown first, and with what.
    pub at: usize, pub value: Value,
    /// The text may be of several lines.
    pub lines: bool,
    /// A period is asked for instead of a value of a field: the one that is there now, `None`: all the time.
    pub period: Option<Option<Span>>,
    /// Another dialog of the platform stands here instead of a field.
    pub own: Option<Own>,
}
/// Dialogs with a look of their own and what they begin with; a font may be automatic.
#[derive(Clone)]
pub enum Own { Schedule(Schedule), Font(Option<Font>) }
/// The days of a standard period; one without both ends is all the time.
fn span(i: &Interp, v: &Value) -> Option<Span> {
    let end = |n: &str| match i.get(v, n) { Ok(Value::Date(d)) if d != 0 => Some(d), _ => None };
    Some(Span::dates(end("датаначала")?, end("датаокончания")?))
}
/// `СтандартныйПериод` with these days.
pub fn period_of(s: Option<Span>) -> Value { s.map_or_else(|| crate::dcs::new_period("Произвольный", 0, 0), |s| crate::dcs::new_period("Произвольный", s.from, s.to)) }
/// `Шрифт`; nothing is the automatic one, as the style has it.
pub fn font_answer(f: Option<Font>) -> Value { f.map_or_else(|| Value::Sys("Шрифт".into(), "".into()), |f| font_value(&f)) }
impl Input {
    /// What the field of a type begins with.
    pub fn first(&self, at: usize) -> Value { if at == self.at { self.value.clone() } else { crate::db::default(&self.kinds[at].1.ty) } }
    /// The value of what is typed, or why it is not taken.
    pub fn take(&self, at: usize, c: &Edit) -> Result<Value, String> {
        if self.own.is_some() { return Ok(self.value.clone()) }
        if let Some(p) = self.period { return Ok(period_of(p)) }
        let f = &self.kinds[at].1;
        match (trouble(c, f), value(c, f)) { (None, Some(v)) => Ok(crate::db::fit(&f.ty, &v)), (t, _) => Err(t.unwrap_or_default()) }
    }
}
/// Whether a value may stand in a field of this type.
fn suits(ty: &Ty, v: &Value) -> bool { match v { Value::Num(_) => ty.num.is_some(), Value::Str(_) => ty.str.is_some(), Value::Date(_) => ty.date, Value::Bool(_) => ty.boolean, Value::Ref(m, _) => ty.refs.contains(m), _ => false } }

impl Interp {
    /// The question about a period, with what it is now.
    pub(crate) fn input_period(&self, title: String, now: &Value) -> Input {
        Input { title, kinds: vec![(String::new(), std_field("Значение", Ty::date()))], at: 0, value: Value::Undefined, lines: false, period: Some(span(self, now)), own: None }
    }
    /// The dialogs of a schedule and of a font: what is asked and the property that keeps it.
    pub(crate) fn input_own(&self, kind: &str, dialog: &Value) -> Res<Option<(Input, &'static str)>> {
        let field = if kind == "ДиалогРасписанияРегламентногоЗадания" { "расписание" } else { "шрифт" };
        let now = self.get(dialog, field)?;
        let (own, value) = match kind {
            "ДиалогРасписанияРегламентногоЗадания" => { let s = schedule_of(&now).unwrap_or_default(); (Own::Schedule(s.clone()), schedule_value(s)) }
            "ДиалогВыбораШрифта" => { let f = match &now { Value::Sys(k, f) if &**k == "Шрифт" => font_of(f), _ => None }; (Own::Font(f.clone()), font_answer(f)) }
            _ => return Ok(None),
        };
        Ok(Some((Input { own: Some(own), value, period: None, ..self.input_period(String::new(), &Value::Undefined) }, field)))
    }
    /// The question of one of these functions; `None`: it is another one.
    pub(crate) fn input(&self, low: &str, a: &[Value]) -> Option<Res<Input>> {
        if !matches!(low, "показатьвводстроки" | "showinputstring" | "показатьвводчисла" | "showinputnumber" | "показатьвводдаты" | "showinputdate" | "показатьвводзначения" | "showinputvalue") { return None }
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let size = |i: usize| arg(i).map_or(Ok(0), idx);
        let field = |ty: Ty, rule: Rule| Field { rule: (rule != Rule::default()).then(|| Arc::new(rule)), ..std_field("Значение", ty) };
        let given = arg(1).cloned().unwrap_or(Value::Undefined);
        if matches!(low, "показатьвводзначения" | "showinputvalue") && crate::dcs::part_of(&given).is_some_and(|p| p.kind == "СтандартныйПериод") {
            return Some(arg(2).map_or(Ok(String::new()), |v| self.text(v)).map(|t| self.input_period(t, &given)))
        }
        let kinds = || -> Res<(Vec<(String, Field)>, bool)> {
            let plain = |ty: Ty, rule: Rule, lines: bool| Ok((vec![(String::new(), field(ty, rule))], lines));
            match low {
                "показатьвводстроки" | "showinputstring" => plain(Ty::text(size(3)? as u32), Rule::default(), arg(4).map_or(Ok(false), truth)?),
                "показатьвводчисла" | "showinputnumber" => {
                    let (len, frac) = (size(3)?, size(4)?);
                    // without a length nothing is limited
                    if len == 0 { return plain(Ty::num(if frac == 0 { 28 } else { frac as u32 }), Rule::default(), false) }
                    let most = (0..len.saturating_sub(frac).min(27)).fold(Decimal::ONE, |x, _| x * Decimal::TEN) - Decimal::new(1, frac.min(27) as u32);
                    plain(Ty::num(frac.min(27) as u32), Rule { min: Some(-most), max: Some(most), ..Rule::default() }, false)
                }
                "показатьвводдаты" | "showinputdate" => plain(Ty::date(), Rule { part: match arg(3) { Some(Value::Sys(_, p)) => match &**p { "Дата" => "Date", "Время" => "Time", _ => "" }, _ => "" }.into(), ..Rule::default() }, false),
                _ => {
                    let mut t = match arg(3) { Some(Value::Obj(o)) if matches!(&**o, Obj::Types(_)) => if let Obj::Types(t) = &**o { t.clone() } else { Ty::default() }, Some(v @ (Value::Type(_) | Value::Obj(_))) => self.types(std::slice::from_ref(v))?, Some(_) => return Err("Четвертый параметр: нужно ОписаниеТипов".into()), None => Ty::default() };
                    // no type is named: the value has its own, else a person says what it is
                    if t.count() == 0 { match &given { Value::Num(_) => t.num = Some(28), Value::Str(_) => t.str = Some(0), Value::Date(_) => t.date = true, Value::Bool(_) => t.boolean = true, Value::Ref(m, _) => t.refs = vec![*m], _ => (t.num, t.str, t.date, t.boolean) = (Some(28), Some(0), true, true) } }
                    let mut all = vec![];
                    if t.str.is_some() { all.push(("Строка".to_string(), Ty { str: t.str, ..Ty::default() })) }
                    if t.num.is_some() { all.push(("Число".into(), Ty { num: t.num, ..Ty::default() })) }
                    if t.date { all.push(("Дата".into(), Ty::date())) }
                    if t.boolean { all.push(("Булево".into(), Ty::boolean())) }
                    all.extend(t.refs.iter().map(|m| (title(self, *m), Ty::refs(vec![*m]))));
                    Ok((all.into_iter().map(|(n, t)| (n, field(t, Rule::default()))).collect(), false))
                }
            }
        };
        Some((|| {
            let (kinds, lines) = kinds()?;
            let at = kinds.iter().position(|k| suits(&k.1.ty, &given)).unwrap_or(0);
            let value = if suits(&kinds[at].1.ty, &given) { crate::db::fit(&kinds[at].1.ty, &given) } else { crate::db::default(&kinds[at].1.ty) };
            Ok(Input { title: arg(2).map_or(Ok(String::new()), |v| self.text(v))?, kinds, at, value, lines, period: None, own: None })
        })())
    }
}
