//! `ИТОГИ`: what stands in a row of totals. An expression is made of functions of the group, fields the group is by and values.
use super::*;
use rust_decimal::Decimal;

#[derive(Clone, Copy, Debug)]
pub(super) enum Agg { Sum, Min, Max, Avg, Count, CountDistinct }
#[derive(Clone, Debug)]
pub(super) enum E { Col(usize), Const(Value), Agg(Agg, Box<E>), Not(Box<E>), Neg(Box<E>), Bin(&'static str, Box<E>, Box<E>), Case(Vec<(E, E)>, Option<Box<E>>), IsNull(Box<E>, bool), In(Vec<E>), Period(Box<E>, String, bool), Call(String, Vec<E>) }

/// The meaning of an expression: `col` finds a column of the result, `param` a parameter.
pub(super) fn make(q: &Q, col: &dyn Fn(&Q) -> R<usize>, param: &dyn Fn(&Sym) -> R<Value>, inside: bool) -> R<E> {
    if let Ok(c) = col(q) { return Ok(E::Col(c)) }
    let e = |q: &Q| make(q, col, param, inside).map(Box::new);
    Ok(match q {
        Q::Path(_) => E::Col(col(q)?),
        Q::Param(p) => E::Const(param(p)?),
        Q::Const(v) => E::Const(v.clone()),
        Q::Not(a) => E::Not(e(a)?),
        Q::Neg(a) => E::Neg(e(a)?),
        Q::Bin(o, a, b) => E::Bin(o, e(a)?, e(b)?),
        Q::Between(a, b, c) => E::Bin("AND", E::Bin(">=", e(a)?, e(b)?).into(), E::Bin("<=", e(a)?, e(c)?).into()),
        Q::Case(v, o) => E::Case(v.iter().map(|(a, b)| Ok((*e(a)?, *e(b)?))).collect::<R<_>>()?, o.as_ref().map(|o| e(o)).transpose()?),
        Q::IsNull(a, y) => E::IsNull(e(a)?, *y),
        Q::In(a, v, None) if a.len() == 1 => E::In(a.iter().chain(v).map(|q| Ok(*e(q)?)).collect::<R<_>>()?),
        Q::Func(f, a, d) if grouping::SUMS.contains(&f.as_str()) => {
            if inside { return Err(format!("Запрос: функция «{f}» внутри другой функции в ИТОГАХ")) }
            let g = match (f.as_str(), d) { ("сумма", false) => Agg::Sum, ("минимум", _) => Agg::Min, ("максимум", _) => Agg::Max, ("среднее", false) => Agg::Avg, ("количество", false) => Agg::Count, ("количество", true) => Agg::CountDistinct, _ => return Err(format!("Запрос: функция «{f}» с РАЗЛИЧНЫЕ в ИТОГАХ пока не поддерживается")) };
            match &a[..] {
                [Q::Star(_)] if matches!(g, Agg::Count) => E::Agg(g, E::Const(Value::int(1)).into()),
                [x] => E::Agg(g, make(x, col, param, true)?.into()),
                _ => return Err(format!("Запрос: функция «{f}» в ИТОГАХ с одним полем")),
            }
        }
        Q::Func(f, a, _) => match (f.as_str(), &a[..]) {
            ("началопериода" | "конецпериода", [d, Q::Path(p)]) if p.len() == 1 && crate::value::trunc(0, ru(&p[0].low)).is_some() => E::Period(e(d)?, ru(&p[0].low).into(), f == "конецпериода"),
            ("естьnull", [_, _]) | ("окр" | "round", [_] | [_, _]) | ("год" | "квартал" | "месяц" | "неделя" | "деньгода" | "деньнедели" | "день" | "час" | "минута" | "секунда", [_]) => E::Call(f.clone(), a.iter().map(|q| Ok(*e(q)?)).collect::<R<_>>()?),
            (n, a) if scalar::count(n, &vec![Decimal::ONE; a.len()]).is_some() => E::Call(f.clone(), a.iter().map(|q| Ok(*e(q)?)).collect::<R<_>>()?),
            _ => return Err(format!("Запрос: функция «{f}» в ИТОГАХ пока не поддерживается")),
        },
        _ => return Err("Запрос: такое выражение в ИТОГАХ пока не поддерживается".into()),
    })
}
/// Where the values come from: rows of the group, or one row inside a function.
#[derive(Clone, Copy)]
struct At<'a> { rows: &'a [Vec<Value>], part: &'a [usize], by: &'a [(usize, Value)], row: Option<&'a [Value]> }
impl E {
    /// The type of a new column.
    pub(super) fn ty(&self, cols: &[(String, Ty)]) -> Ty {
        match self {
            E::Col(c) => cols[*c].1.clone(),
            E::Const(v) => ty_of(v),
            E::Agg(Agg::Min | Agg::Max | Agg::Sum, e) => e.ty(cols),
            E::Agg(Agg::Count | Agg::CountDistinct, _) => Ty::num(0),
            E::Case(v, o) => v.iter().map(|x| &x.1).chain(o.iter().map(|o| &**o)).fold(null_ty(), |t, e| t.merge(e.ty(cols))),
            E::Not(_) | E::IsNull(..) | E::In(_) | E::Bin("AND" | "OR" | "=" | "<>" | "<" | ">" | "<=" | ">=", ..) => Ty::boolean(),
            E::Period(..) => Ty::date(),
            E::Call(f, a) if f == "естьnull" => a.iter().fold(null_ty(), |t, e| t.merge(e.ty(cols))),
            E::Bin("+", a, _) if a.ty(cols).str.is_some() => Ty::text(0),
            _ => Ty::num(10),
        }
    }
    fn of(&self, at: At) -> R<Value> {
        let num = |v: Value| match v { Value::Null => Ok(None), Value::Num(n) => Ok(Some(n)), v => Err(format!("Запрос: в ИТОГАХ нужно число, а здесь «{}»", v.text())) };
        let yes = |v: Value| matches!(v, Value::Bool(true));
        Ok(match self {
            E::Const(v) => v.clone(),
            E::Col(c) => match at.row { Some(r) => r[*c].clone(), None => at.by.iter().find(|b| b.0 == *c).map_or(Value::Null, |b| b.1.clone()) },
            E::Agg(g, e) => gather(*g, e, at)?,
            E::Not(e) => match e.of(at)? { Value::Null => Value::Null, v => Value::Bool(!yes(v)) },
            E::Neg(e) => num(e.of(at)?)?.map_or(Value::Null, |n| Value::Num(-n)),
            E::IsNull(e, y) => Value::Bool(matches!(e.of(at)?, Value::Null) == *y),
            E::Bin("AND", a, b) => Value::Bool(yes(a.of(at)?) && yes(b.of(at)?)),
            E::Bin("OR", a, b) => Value::Bool(yes(a.of(at)?) || yes(b.of(at)?)),
            E::Bin(o, a, b) => {
                let (a, b) = (a.of(at)?, b.of(at)?);
                if matches!(a, Value::Null) || matches!(b, Value::Null) { return Ok(Value::Null) }
                if let ("+", Value::Str(x), Value::Str(y)) = (*o, &a, &b) { return Ok(Value::str(&format!("{x}{y}"))) }
                if matches!(*o, "+" | "-" | "*" | "/") {
                    let (Some(x), Some(y)) = (num(a)?, num(b)?) else { return Ok(Value::Null) };
                    return match *o { "+" => x.checked_add(y), "-" => x.checked_sub(y), "*" => x.checked_mul(y), _ => x.checked_div(y) }.map(Value::Num).ok_or_else(|| "Запрос: в ИТОГАХ деление на ноль или переполнение".into())
                }
                let k = a.order(&b);
                Value::Bool(match *o { "=" => a.eq(&b), "<>" => !a.eq(&b), "<" => k.is_lt(), "<=" => k.is_le(), ">" => k.is_gt(), _ => k.is_ge() })
            }
            E::In(v) => { let x = v[0].of(at)?; let mut y = false; for e in &v[1..] { y |= e.of(at)?.eq(&x) } Value::Bool(y) }
            E::Case(v, o) => { for (c, r) in v { if yes(c.of(at)?) { return r.of(at) } } match o { Some(o) => o.of(at)?, None => Value::Null } }
            E::Period(e, p, end) => match e.of(at)? {
                Value::Date(d) => { let x = if *end { crate::value::next_period(d, p).map(|d| d - 1) } else { crate::value::trunc(d, p) }; Value::Date(x.ok_or("Запрос: вид периода")?) }
                Value::Null => Value::Null,
                _ => return Err("Запрос: в ИТОГАХ нужна дата".into()),
            },
            E::Call(f, a) => {
                let mut v = a.iter().map(|e| e.of(at)).collect::<R<Vec<_>>>()?;
                if f == "естьnull" { return Ok(if matches!(v[0], Value::Null) { v.remove(1) } else { v.remove(0) }) }
                if v.iter().any(|v| matches!(v, Value::Null)) { return Ok(Value::Null) }
                if let Value::Date(d) = v[0] { return Ok(Value::int(crate::value::date_part(d, f))) }
                let n = v.into_iter().map(|v| num(v).map(|n| n.unwrap_or_default())).collect::<R<Vec<_>>>()?;
                if matches!(f.as_str(), "окр" | "round") { return Ok(Value::Num(crate::value::round(n[0], n.get(1).and_then(|d| d.to_string().parse().ok()).unwrap_or(0)))) }
                Value::Num(scalar::count(f, &n).flatten().ok_or_else(|| format!("Запрос: функция «{f}» в ИТОГАХ не определена для этого числа"))?)
            }
        })
    }
}
fn gather(g: Agg, e: &E, at: At) -> R<Value> {
    let mut vals = vec![];
    for i in at.part { let v = e.of(At { row: Some(&at.rows[*i]), ..at })?; if !matches!(v, Value::Null) { vals.push(v) } }
    Ok(match g {
        Agg::Count => Value::int(vals.len() as i64),
        Agg::CountDistinct => Value::int(vals.iter().map(Key::of).collect::<std::collections::HashSet<_>>().len() as i64),
        _ if vals.is_empty() => Value::Null,
        Agg::Sum | Agg::Avg => {
            let mut s = Decimal::ZERO;
            for x in &vals { let Value::Num(x) = x else { return Err("Запрос: СУММА в ИТОГАХ не от числа".into()) }; s = s.checked_add(*x).ok_or("Запрос: переполнение суммы")?; }
            Value::Num(if matches!(g, Agg::Avg) { s / Decimal::from(vals.len()) } else { s })
        }
        Agg::Min | Agg::Max => {
            let want = if matches!(g, Agg::Min) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
            vals.into_iter().reduce(|a, b| if b.order(&a) == want { b } else { a }).unwrap_or(Value::Null)
        }
    })
}
pub(super) fn summary(rows: &[Vec<Value>], part: &[usize], sums: &[(usize, E)], by: &[(usize, Value)]) -> R<Vec<Value>> {
    let mut v = vec![Value::Null; rows[part[0]].len()];
    for (c, e) in sums { v[*c] = e.of(At { rows, part, by, row: None })?; }
    for (c, x) in by { v[*c] = x.clone(); }
    Ok(v)
}
