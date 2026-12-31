//! `ОписаниеТипов` in full: digits, signs, parts of a date, fixed lengths and types that the base does not keep (`Массив`, `УникальныйИдентификатор`).
//! `Ty` has what the storage needs; the rest is here, beside it, and does not make two types different for the base.
use crate::interp::{secs, Exc, Interp, Res};
use crate::jobs::given;
use crate::meta::Ty;
use crate::objects::Obj;
use crate::value::Value;
use std::sync::Arc;

/// `digits`: of a number, 0 for any; `part`: 0 a date with a time, 1 a date, 2 a time; `others`: types by their names in lower case; `nothing`: `Неопределено` of a query may be here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fine { pub digits: u32, pub positive: bool, pub part: u8, pub fixed: bool, pub others: Vec<String>, pub nothing: bool }
/// Never makes types unequal: a base keeps values of both alike.
#[derive(Clone, Debug, Default)]
pub struct Exact(pub Option<Arc<Fine>>);
impl PartialEq for Exact { fn eq(&self, _: &Exact) -> bool { true } }
impl Exact {
    pub fn of(f: Fine) -> Exact { Exact((f != Fine::default()).then(|| Arc::new(f))) }
    pub fn get(&self) -> Fine { self.0.as_deref().cloned().unwrap_or_default() }
    pub fn others(&self) -> &[String] { self.0.as_ref().map_or(&[], |f| &f.others) }
}
/// Two descriptions in one; `had` and `has`: which of number, text, date each of them allows.
pub fn both(a: &Ty, b: &Ty) -> Exact {
    if a.fine.0.is_none() && b.fine.0.is_none() { return Exact(None) }
    let (x, y) = (a.fine.get(), b.fine.get());
    let mut others = x.others;
    for o in y.others { if !others.contains(&o) { others.push(o) } }
    let (num, date, text) = ((a.num.is_some(), b.num.is_some()), (a.date, b.date), (a.str.is_some(), b.str.is_some()));
    Exact::of(Fine {
        digits: match num { (true, true) => if x.digits == 0 || y.digits == 0 { 0 } else { x.digits.max(y.digits) }, (true, _) => x.digits, _ => y.digits },
        positive: match num { (true, true) => x.positive && y.positive, (true, _) => x.positive, _ => y.positive },
        part: match date { (true, true) => if x.part == y.part { x.part } else { 0 }, (true, _) => x.part, _ => y.part },
        fixed: match text { (true, true) => x.fixed && y.fixed, (true, _) => x.fixed, _ => y.fixed },
        others,
        nothing: x.nothing || y.nothing,
    })
}
/// A number, a text or a date cut to what the description allows.
pub fn cut(ty: &Ty, v: Value) -> Value {
    let Some(f) = &ty.fine.0 else { return v };
    match v {
        Value::Num(n) if f.positive && n.is_sign_negative() => Value::int(0),
        // too long: nines, as the platform does
        Value::Num(n) if f.digits > 0 && f.digits < 28 => {
            let frac = ty.num.unwrap_or(0).min(f.digits);
            let most = (rust_decimal::Decimal::from(10u128.pow(f.digits)) - rust_decimal::Decimal::ONE) / rust_decimal::Decimal::from(10u128.pow(frac));
            Value::Num(n.clamp(-most, most))
        }
        Value::Date(d) if f.part == 1 => Value::Date(d - d.rem_euclid(86400)),
        Value::Date(d) if f.part == 2 => Value::Date(d.rem_euclid(86400)),
        Value::Str(s) if f.fixed && ty.str.is_some_and(|l| l > 0 && s.chars().count() < l as usize) => { let l = ty.str.unwrap_or(0) as usize; Value::str(&format!("{s:<l$}")) }
        v => v,
    }
}
fn props(kind: &'static str, v: Vec<(&str, Value)>) -> Res { crate::builtins::props(kind, v) }
fn word(v: Option<&Value>) -> Option<&str> { if let Some(Value::Sys(_, x)) = v { Some(x) } else { None } }
/// `Новый КвалификаторыЧисла(10, 2, ДопустимыйЗнак.Неотрицательный)` and the like.
pub(crate) fn new_qualifiers(low: &str, a: &[Value]) -> Res<Option<Value>> {
    let n = |i: usize| given(a, i).map_or(Ok(0), secs);
    Ok(Some(match low {
        "квалификаторычисла" | "numberqualifiers" => number(n(0)?, n(1)?, word(given(a, 2)) == Some("Неотрицательный"))?,
        "квалификаторыстроки" | "stringqualifiers" => text(n(0)?, word(given(a, 1)) == Some("Фиксированная"))?,
        "квалификаторыдаты" | "datequalifiers" => date(match word(given(a, 0)) { Some("Дата") => 1, Some("Время") => 2, _ => 0 })?,
        "квалификаторыдвоичныхданных" | "binarydataqualifiers" => props("КвалификаторыДвоичныхДанных", vec![("Длина", Value::int(n(0)?)), ("ДопустимаяДлина", Value::Sys("ДопустимаяДлина".into(), "Переменная".into()))])?,
        _ => return Ok(None),
    }))
}
fn number(digits: i64, frac: i64, positive: bool) -> Res { props("КвалификаторыЧисла", vec![("Разрядность", Value::int(digits)), ("РазрядностьДробнойЧасти", Value::int(frac)), ("ДопустимыйЗнак", Value::Sys("ДопустимыйЗнак".into(), if positive { "Неотрицательный" } else { "Любой" }.into()))]) }
fn text(len: i64, fixed: bool) -> Res { props("КвалификаторыСтроки", vec![("Длина", Value::int(len)), ("ДопустимаяДлина", Value::Sys("ДопустимаяДлина".into(), if fixed { "Фиксированная" } else { "Переменная" }.into()))]) }
fn date(part: u8) -> Res { props("КвалификаторыДаты", vec![("ЧастиДаты", Value::Sys("ЧастиДаты".into(), ["ДатаВремя", "Дата", "Время"][part as usize].into()))]) }

impl Interp {
    /// `Новый ОписаниеТипов(Типы, …)` and `(ИсходноеОписание, ДобавляемыеТипы, ВычитаемыеТипы, …)`; qualifiers stand at any place.
    pub(crate) fn types(&self, a: &[Value]) -> Res<Ty> {
        let (mut t, mut off, mut names) = (Ty::default(), vec![], vec![]);
        let base = matches!(given(a, 0), Some(Value::Obj(o)) if matches!(&**o, Obj::Types(_)));
        let (mut digits, mut frac, mut positive, mut len, mut fixed, mut part) = (0, None, false, 0, false, 0);
        for (i, v) in a.iter().enumerate() {
            let v = match v { Value::Undefined => continue, Value::Sys(x, _) if &**x == "\0omitted" => continue, v => v };
            let to = if base && i == 2 { &mut off } else { &mut names };
            match v {
                Value::Str(s) => to.extend(s.split(',').map(|s| crate::metadata::type_name(s.trim())).filter(|s| !s.is_empty())),
                Value::Type(s) => to.push(s.to_string()),
                Value::Obj(o) => match match &**o { Obj::Fixed(x) => &**x, x => x } {
                    Obj::Array(x) => for v in x.borrow().iter() { match v { Value::Type(s) => to.push(s.to_string()), Value::Str(s) => to.push(crate::metadata::type_name(s.trim())), _ => return Err("ОписаниеТипов: нужен массив типов".into()) } },
                    Obj::Types(x) if i == 0 => t = x.clone(),
                    Obj::Props(k, p) => {
                        let g = |n: &str| self.get(&Value::Obj(p.clone()), n);
                        match *k {
                            "КвалификаторыЧисла" => { digits = secs(&g("разрядность")?)? as u32; let f = secs(&g("разрядностьдробнойчасти")?)? as u32; frac = Some(if digits == 0 && f == 0 { crate::meta::ANY_FRACTION } else { f }); positive = word(Some(&g("допустимыйзнак")?)) == Some("Неотрицательный") }
                            "КвалификаторыСтроки" => { len = secs(&g("длина")?)? as u32; fixed = word(Some(&g("допустимаядлина")?)) == Some("Фиксированная") }
                            "КвалификаторыДаты" => part = match word(Some(&g("частидаты")?)) { Some("Дата") => 1, Some("Время") => 2, _ => 0 },
                            _ => {}
                        }
                    }
                    _ => return Err("Неверный параметр (ОписаниеТипов)".into()),
                },
                _ => return Err("Неверный параметр (ОписаниеТипов)".into()),
            }
        }
        let mut f = t.fine.get();
        for n in names {
            match n.as_str() {
                "число" => { t.num = Some(frac.unwrap_or(crate::meta::ANY_FRACTION)); f.digits = digits; f.positive = positive }
                "строка" => { t.str = Some(len); f.fixed = fixed }
                "дата" => { t.date = true; f.part = part }
                "булево" => t.boolean = true,
                "хранилищезначения" => (t.any, t.store) = (true, true),
                n => match self.reference(n)? {
                    Some(m) => if !t.refs.contains(&m) { t.refs.push(m) },
                    None => { t.any = true; if !f.others.iter().any(|x| x == n) { f.others.push(n.into()) } }
                },
            }
        }
        for n in off {
            match n.as_str() {
                "число" => { t.num = None; f.digits = 0; f.positive = false } "строка" => { t.str = None; f.fixed = false } "дата" => { t.date = false; f.part = 0 } "булево" => t.boolean = false, "хранилищезначения" => t.store = false,
                n => match self.reference(n)? { Some(m) => t.refs.retain(|x| *x != m), None => f.others.retain(|x| x != n) },
            }
        }
        t.any = t.store || !f.others.is_empty() || t.count() == 0;
        t.fine = Exact::of(f);
        Ok(t)
    }
    /// The object whose references a type names; an error when the configuration has no such object.
    pub(crate) fn reference(&self, n: &str) -> Res<Option<usize>> {
        let Some((k, o)) = n.split_once('.') else { return Ok(None) };
        let Some(k) = k.strip_suffix("ссылка").and_then(crate::meta::Kind::by_word) else { return Ok(None) };
        self.cfg.find(k, o).map(Some).ok_or_else(|| Exc::from(format!("Тип не определен ({n})")))
    }
    pub(crate) fn types_get(&self, t: &Ty, low: &str) -> Res<Option<Value>> {
        let f = t.fine.get();
        let whole = |n: u32| if n == crate::meta::ANY_FRACTION { 0 } else { n as i64 };
        Ok(Some(match low {
            "квалификаторычисла" | "numberqualifiers" => number(f.digits as i64, whole(t.num.unwrap_or(0)), f.positive)?,
            "квалификаторыстроки" | "stringqualifiers" => text(t.str.unwrap_or(0) as i64, f.fixed)?,
            "квалификаторыдаты" | "datequalifiers" => date(f.part)?,
            "квалификаторыдвоичныхданных" | "binarydataqualifiers" => new_qualifiers("квалификаторыдвоичныхданных", &[])?.unwrap_or(Value::Undefined),
            _ => return Ok(None),
        }))
    }
    /// The first value of a description: that of the only type it has.
    pub(crate) fn first_value(&self, t: &Ty) -> Res {
        if let ([o], 0, false) = (t.fine.others(), t.count(), t.store) {
            return Ok(match o.as_str() { "уникальныйидентификатор" => crate::value::uuid(&[0; 16]), "массив" | "структура" | "соответствие" | "списокзначений" | "таблицазначений" | "деревозначений" | "описаниетипов" | "стандартныйпериод" => self.create(o, &[])?, _ => Value::Undefined });
        }
        Ok(crate::db::default(t))
    }
    /// `ПривестиЗначение`
    pub(crate) fn adjust(&self, t: &Ty, v: Option<&Value>) -> Res {
        let Some(v) = v else { return self.first_value(t) };
        if !t.any { return Ok(crate::db::fit(t, v)) }
        let Value::Type(own) = self.type_of(v) else { return self.first_value(t) };
        if t.fine.others().is_empty() && !t.store || t.fine.others().iter().any(|o| **o == *own) || t.store && &*own == "хранилищезначения" { return Ok(v.clone()) }
        let plain = Ty { any: false, store: false, ..t.clone() };
        if plain.count() == 0 { return self.first_value(t) }
        Ok(if self.type_names(&plain).iter().any(|n| **n == *own) { crate::db::fit(&plain, v) } else { crate::db::default(&plain) })
    }
}
/// How the base keeps the finer half: after the coarse one of `db::types_text`.
pub(crate) fn number_text(t: &Ty, n: u32) -> String { let f = t.fine.get(); if f.digits == 0 && !f.positive { format!("число:{n}") } else { format!("число:{n}:{}:{}", f.digits, f.positive as u8) } }
