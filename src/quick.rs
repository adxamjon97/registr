//! Short ways of the interpreter: numbers and texts without going round, names of the configuration found once, structures of a known shape.
//! Each of them gives what the long way gives.
use crate::text::Text;
use crate::fast::Map;
use crate::interp::{Frame, Interp, Res};
use crate::lexer::Sym;
use crate::objects::Obj;
use crate::parser::{Expr, Op, Spot};
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

/// What names mean while a session lasts: `ОбщегоНазначения`, `Справочники`, and parts of such things: `РежимЗаписиДокумента.Проведение`.
#[derive(Default)]
pub(crate) struct Known { pub roots: RefCell<Map<Text, Value>>, pub parts: RefCell<Map<Text, Map<Text, Value>>> }

/// A number that is not long: its digits and how many of them stand after the point. It lives in registers.
#[derive(Clone, Copy)]
pub(crate) struct Short { v: i64, scale: u32 }
/// It takes the long way.
const LONG: Short = Short { v: 0, scale: u32::MAX };
impl Short {
    #[inline]
    pub fn of(n: &Decimal) -> Short {
        let u = n.unpack();
        if u.hi != 0 || u.mid > 0x3FFF_FFFF { return LONG }
        let v = (u.mid as i64) << 32 | u.lo as i64;
        Short { v: if u.negative { -v } else { v }, scale: u.scale }
    }
    #[inline]
    fn value(v: &Value) -> Short { if let Value::Num(n) = v { Short::of(n) } else { LONG } }
    #[inline]
    pub fn decimal(self) -> Option<Decimal> { if self.scale == u32::MAX { return None } let u = self.v.unsigned_abs(); Some(Decimal::from_parts(u as u32, (u >> 32) as u32, 0, self.v < 0, self.scale)) }
    #[inline]
    fn whole(self) -> bool { self.scale == 0 }
    #[inline]
    fn new(v: Option<i64>, scale: u32) -> Short { match v { Some(v) if scale <= 28 => Short { v, scale }, _ => LONG } }
    #[inline]
    fn with(self, op: Op, b: Short) -> Short {
        let a = self;
        if a.scale != b.scale || a.scale != 0 { return a.parts(op, b) }
        match op {
            Op::Add => Short::new(a.v.checked_add(b.v), 0), Op::Sub => Short::new(a.v.checked_sub(b.v), 0), Op::Mul => Short::new(a.v.checked_mul(b.v), 0),
            Op::Div | Op::Mod if b.v != 0 && a.v != i64::MIN => {
                // a short division costs much less than a long one on many processors
                let (q, r) = if (a.v | b.v) as u64 >> 32 == 0 { ((a.v as u32 / b.v as u32) as i64, (a.v as u32 % b.v as u32) as i64) } else { (a.v / b.v, a.v % b.v) };
                if matches!(op, Op::Mod) { Short { v: r, scale: 0 } } else if r == 0 { Short { v: q, scale: 0 } } else { fraction(a.v, b.v) }
            }
            _ => LONG,
        }
    }
    /// Sums and products where some digits stand after the point.
    fn parts(self, op: Op, o: Short) -> Short {
        let ((mut a, i), (mut b, j)) = ((self.v, self.scale), (o.v, o.scale));
        if i > 28 || j > 28 { return LONG }
        match op {
            Op::Add | Op::Sub => {
                if i != j {
                    if i.abs_diff(j) > 9 || a == 0 || b == 0 { return LONG }
                    let (n, p) = if i < j { (&mut a, 10i64.pow(j - i)) } else { (&mut b, 10i64.pow(i - j)) };
                    match n.checked_mul(p) { Some(x) => *n = x, None => return LONG }
                }
                Short::new(if matches!(op, Op::Add) { a.checked_add(b) } else { a.checked_sub(b) }, i.max(j))
            }
            Op::Mul if a != 0 && b != 0 => Short::new(a.checked_mul(b), i + j),
            _ => LONG,
        }
    }
    #[inline]
    fn order(self, b: Short) -> Option<Ordering> { if self.scale == b.scale && self.scale != u32::MAX { Some(self.v.cmp(&b.v)) } else { None } }
}
/// A quotient of a few digits.
fn fraction(a: i64, b: i64) -> Short {
    let (n, d) = (a.unsigned_abs(), b.unsigned_abs());
    let (mut q, mut r) = (n / d, n % d);
    if q > 1 << 32 || d > 1 << 32 { return LONG }
    for scale in 1..=6 {
        r *= 10;
        q = q * 10 + r / d;
        r %= d;
        if r == 0 { return Short { v: if (a < 0) != (b < 0) { -(q as i64) } else { q as i64 }, scale } }
    }
    LONG
}
/// A whole number that is not big.
#[inline]
fn whole(n: &Decimal) -> Option<i64> { let n = Short::of(n); if n.whole() { Some(n.v) } else { None } }
/// A number as a key: `1` and `1.00` are one key.
#[derive(Clone, Copy, Debug)]
pub struct Number(pub Decimal);
impl PartialEq for Number { #[inline] fn eq(&self, o: &Number) -> bool { compare(&self.0, &o.0).is_eq() } }
impl Eq for Number {}
impl std::hash::Hash for Number {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) { match whole(&self.0).or_else(|| whole(&self.0.normalize())) { Some(n) => h.write_i64(n), None => self.0.hash(h) } }
}
/// A whole number as people read it: `-1 234 567`.
pub(crate) fn whole_text(n: &Decimal) -> Option<String> {
    let n = whole(n)?;
    let (mut u, mut b, mut k) = (n.unsigned_abs(), [0u8; 20], 20);
    loop { k -= 1; b[k] = b'0' + (u % 10) as u8; u /= 10; if u == 0 { break } }
    let mut out = String::with_capacity(28);
    if n < 0 { out.push('-') }
    for (i, d) in b[k..].iter().enumerate() { if i > 0 && (20 - k - i) % 3 == 0 { out.push('\u{a0}') } out.push(*d as char) }
    Some(out)
}
/// `None`: it takes the long way.
#[inline]
pub(crate) fn numbers(op: Op, x: &Decimal, y: &Decimal) -> Option<Decimal> { Short::of(x).with(op, Short::of(y)).decimal() }
/// An expression of variables, numbers and signs of arithmetic (`Expr::Sum`): nothing else can happen while it is computed, so it may be computed again the long way.
pub(crate) fn sum(locals: &[Value], x: &Expr) -> Short {
    match x {
        Expr::Local(i) => Short::value(&locals[*i]),
        Expr::Const(v) => Short::value(v),
        Expr::Bin(op, a, b) => { let a = sum(locals, a); if a.scale == u32::MAX { return LONG } let b = sum(locals, b); if b.scale == u32::MAX { return LONG } a.with(*op, b) }
        Expr::Neg(a) => { let a = sum(locals, a); if a.v == 0 { LONG } else { Short { v: -a.v, ..a } } }
        Expr::Sum(a) => sum(locals, a),
        _ => LONG,
    }
}
/// A comparison of such expressions.
#[inline]
pub(crate) fn sums(locals: &[Value], op: Op, a: &Expr, b: &Expr) -> Option<bool> { if !matches!((a, b), (Expr::Sum(_) | Expr::Local(_), Expr::Sum(_) | Expr::Local(_) | Expr::Const(_))) { return None } Some(said(op, sum(locals, a).order(sum(locals, b))?)) }
#[inline]
fn said(op: Op, o: Ordering) -> bool { match op { Op::Eq => o.is_eq(), Op::Ne => o.is_ne(), Op::Lt => o.is_lt(), Op::Le => o.is_le(), Op::Gt => o.is_gt(), _ => o.is_ge() } }
#[inline]
pub(crate) fn compare(x: &Decimal, y: &Decimal) -> Ordering { Short::of(x).order(Short::of(y)).unwrap_or_else(|| x.cmp(y)) }
/// A comparison of numbers and dates; `None`: it takes the long way.
#[inline]
pub(crate) fn holds(op: Op, a: &Value, b: &Value) -> Option<bool> {
    let o = match (a, b) { (Value::Num(x), Value::Num(y)) => compare(x, y), (Value::Date(x), Value::Date(y)) => x.cmp(y), _ => return match op { Op::Eq => Some(a.eq(b)), Op::Ne => Some(!a.eq(b)), _ => None } };
    if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) { return None }
    Some(said(op, o))
}
/// The value itself, where nothing has to be computed for it.
#[inline]
pub(crate) fn at<'a>(locals: &'a [Value], x: &'a Expr) -> Option<&'a Value> { match x { Expr::Local(i) => Some(&locals[*i]), Expr::Const(v) => Some(v), _ => None } }

/// Where the name stands in a list: at the same place as the last time, or it is looked for. Only whole names count here, the long way knows of the others.
#[inline]
fn stands<T>(list: &[T], n: &Spot, low: impl Fn(&T) -> &Text) -> Option<usize> {
    let k = n.at.get().0 as usize;
    if list.get(k).is_some_and(|x| *low(x) == n.low) { return Some(k) }
    let k = list.iter().position(|x| *low(x) == n.low)?;
    n.at.set((k as u32, 0));
    Some(k)
}
/// A column of a row, a property of a structure; `None`: it takes the long way.
#[inline]
pub(crate) fn part(o: &Value, n: &Spot) -> Option<Value> {
    let Value::Obj(o) = o else { return None };
    match &**o {
        Obj::Row(c, r) => { let k = stands(&c.borrow(), n, |c| &c.low)?; r.borrow().get(k).cloned() }
        Obj::Struct(s) => { let s = s.borrow(); Some(s[stands(&s, n, |x| &x.low)?].value.clone()) }
        _ => None,
    }
}
/// Puts a value there; gives it back when it takes the long way.
#[inline]
pub(crate) fn put(o: &Value, n: &Spot, v: Value) -> Option<Value> {
    let Value::Obj(o) = o else { return Some(v) };
    match &**o {
        Obj::Row(c, r) => {
            let k = {
                let c = c.borrow();
                let Some(k) = stands(&c, n, |c| &c.low) else { return Some(v) };
                // a column of any type takes anything but `Неопределено` as it is
                if !(c[k].ty.any && !c[k].ty.store && c[k].ty.fine.0.is_none() && !matches!(v, Value::Undefined)) { return Some(v) }
                k
            };
            r.put(c, o, k, v);
        }
        Obj::Struct(s) => {
            let mut s = s.borrow_mut();
            let Some(k) = stands(&s, n, |x| &x.low) else { return Some(v) };
            let old = std::mem::replace(&mut s[k].value, v);
            // what goes away may look at the structure again
            drop(s);
            drop(old);
        }
        _ => return Some(v),
    }
    None
}

/// The mark of a parameter that was not given.
pub(crate) fn omitted() -> Value { thread_local!(static NONE: Value = Value::Sys("\0omitted".into(), "".into())); NONE.with(Value::clone) }

/// Names of `Новый Структура("Товар, Количество")`: the same text comes again and again. `None`: a name is wrong.
pub(crate) fn shape(text: &Text) -> Option<Rc<Vec<Sym>>> {
    thread_local!(static ALL: RefCell<Map<Text, Rc<Vec<Sym>>>> = RefCell::default());
    ALL.with(|all| {
        if let Some(s) = all.borrow().get(text) { return Some(s.clone()) }
        let mut v: Vec<Sym> = vec![];
        for n in text.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            if !good(n) { return None }
            let s = crate::fast::sym(n);
            // a name twice: the long way knows what to do
            if v.iter().any(|x| x.low == s.low) { return None }
            v.push(s)
        }
        let v = Rc::new(v);
        if text.len() < 4096 { let mut all = all.borrow_mut(); if all.len() >= 10_000 { all.clear() } all.insert(text.clone(), v.clone()); }
        Some(v)
    })
}
/// Whether a structure may have a property with this name.
pub(crate) fn good(n: &str) -> bool { let mut c = n.chars(); c.next().is_some_and(crate::fast::letter) && c.all(crate::fast::letter_or_digit) }

/// Functions of the language that modules call most, with parameters of the right types; `None`: it takes the long way.
pub(crate) fn function(low: &str, a: &[Value]) -> Option<Value> {
    let small = |i: usize| match a.get(i) { Some(Value::Num(n)) => whole(n).filter(|n| *n >= 0).map(|n| n as usize), _ => None };
    let skip = |t: &str, n: usize| t.char_indices().nth(n).map_or(t.len(), |x| x.0);
    Some(match (low, a) {
        ("стрдлина" | "strlen", [Value::Str(t)]) => Value::int(t.chars().count() as i64),
        ("пустаястрока" | "isblankstring", [Value::Str(t)]) => Value::Bool(t.trim().is_empty()),
        ("строка" | "string", [v @ Value::Str(_)]) | ("число" | "number", [v @ Value::Num(_)]) => v.clone(),
        ("сокрлп" | "trimall", [v @ Value::Str(t)]) => { let s = t.trim(); if s.len() == t.len() { v.clone() } else { Value::str(s) } }
        ("сокрл" | "triml", [Value::Str(t)]) => Value::str(t.trim_start()),
        ("сокрп" | "trimr", [Value::Str(t)]) => Value::str(t.trim_end()),
        ("врег" | "upper", [Value::Str(t)]) => Value::str(&t.to_uppercase()),
        ("нрег" | "lower", [Value::Str(t)]) => Value::str(&crate::fast::low(t)),
        ("лев" | "left", [Value::Str(t), _]) => Value::str(&t[..skip(t, small(1)?)]),
        ("прав" | "right", [Value::Str(t), _]) => { let n = small(1)?; Value::str(if n == 0 { "" } else { &t[t.char_indices().rev().nth(n - 1).map_or(0, |x| x.0)..] }) }
        ("сред" | "mid", [Value::Str(t), ..]) if a.len() == 2 || a.len() == 3 => {
            let t = &t[skip(t, small(1)?.max(1) - 1)..];
            Value::str(if a.len() == 3 { &t[..skip(t, small(2)?)] } else { t })
        }
        ("стрнайти" | "strfind", [Value::Str(t), Value::Str(x)]) => Value::int(t.find(&**x).map_or(0, |b| t[..b].chars().count() as i64 + 1)),
        ("стрзаменить" | "strreplace", [v @ Value::Str(t), Value::Str(x), Value::Str(y)]) if !x.is_empty() => if t.contains(&**x) { Value::str(&t.replace(&**x, y)) } else { v.clone() },
        ("стрначинаетсяс" | "strstartswith", [Value::Str(t), Value::Str(x)]) => Value::Bool(t.starts_with(&**x)),
        ("стрзаканчиваетсяна" | "strendswith", [Value::Str(t), Value::Str(x)]) => Value::Bool(t.ends_with(&**x)),
        ("цел" | "int", [Value::Num(n)]) => Value::Num(if n.scale() == 0 { *n } else { n.trunc() }),
        ("окр" | "round", [Value::Num(n)]) => Value::Num(crate::value::round(*n, 0)),
        ("окр" | "round", [Value::Num(n), _]) => Value::Num(crate::value::round(*n, small(1).filter(|n| *n <= 28)? as i32)),
        ("макс" | "max", [Value::Num(x), Value::Num(y)]) => Value::Num(if compare(y, x).is_gt() { *y } else { *x }),
        ("мин" | "min", [Value::Num(x), Value::Num(y)]) => Value::Num(if compare(y, x).is_gt() { *x } else { *y }),
        ("значениезаполнено" | "valueisfilled", [v]) => Value::Bool(match v {
            Value::Undefined | Value::Null => false, Value::Str(s) => !s.trim().is_empty(), Value::Num(n) => !n.is_zero(), Value::Date(d) => *d != 0, Value::Ref(_, i) => *i != [0; 16], Value::Bool(_) => true, _ => return None,
        }),
        _ => return None,
    })
}
/// The first key of each of `n` rows as a number that goes in the same order, so that most rows are told apart without a look at their values; rows with one number have to be compared, and zeros say nothing. `key`: a value and, for a text, the bytes it is ordered by. What is empty goes before the rest.
pub(crate) fn heads<'a>(n: usize, key: impl Fn(usize) -> (&'a Value, &'a str)) -> Vec<u64> {
    let empty = |v: &Value| matches!(v, Value::Undefined | Value::Null);
    let up = |n: i64| n as u64 ^ (1 << 63);
    let nothing = || vec![0; n];
    let each = |f: &dyn Fn(&Value) -> Option<u64>| (0..n).map(|k| { let v = key(k).0; if empty(v) { Some(0) } else { f(v) } }).collect::<Option<Vec<u64>>>().unwrap_or_else(nothing);
    let Some(first) = (0..n).find(|k| !empty(key(*k).0)) else { return nothing() };
    match key(first) {
        (Value::Num(_), _) => each(&|v| if let Value::Num(n) = v { whole(n).map(up) } else { None }),
        (Value::Date(_), _) => each(&|v| if let Value::Date(d) = v { Some(up(*d)) } else { None }),
        (Value::Str(_), s) if (first..n).all(|k| { let v = key(k).0; empty(v) || matches!(v, Value::Str(_)) }) => {
            // what all the texts begin with is the same, the difference comes after it
            let same = (first..n).map(&key).filter(|k| !empty(k.0)).fold(s.len(), |n, k| s.as_bytes()[..n].iter().zip(k.1.as_bytes()).take_while(|(x, y)| x == y).count());
            (0..n).map(&key).map(|k| { if empty(k.0) { return 0 } let (mut b, t) = ([0; 8], &k.1.as_bytes()[same..]); let n = t.len().min(8); b[..n].copy_from_slice(&t[..n]); u64::from_be_bytes(b) }).collect()
        }
        _ => nothing(),
    }
}
/// Methods of simple collections that modules call most, with all that they need; `None`: it takes the long way.
pub(crate) fn method(o: &Obj, low: &str, a: &[Value]) -> Option<Value> {
    let given = |v: &Value| !matches!(v, Value::Sys(..));
    Some(match (o, low, a) {
        (Obj::Array(x), "добавить" | "add", [v]) if given(v) => { x.borrow_mut().push(v.clone()); Value::Undefined }
        (Obj::Array(x), "количество" | "count", _) => Value::int(x.borrow().len() as i64),
        (Obj::Array(x), "вграница" | "ubound", _) => Value::int(x.borrow().len() as i64 - 1),
        (Obj::Array(x), "получить" | "get", [Value::Num(n)]) => x.borrow().get(whole(n).and_then(|n| usize::try_from(n).ok())?)?.clone(),
        (Obj::Map(m), "вставить" | "insert", [k, v]) if given(k) && given(v) => { crate::interp::map_put(&mut m.borrow_mut(), k.clone(), v.clone()); Value::Undefined }
        (Obj::Map(m), "получить" | "get", [k]) if given(k) => { let m = m.borrow(); m.index.get(&crate::objects::Key::of(k)).and_then(|k| m.items[*k].as_ref()).map_or(Value::Undefined, |x| x.1.clone()) }
        (Obj::Map(m), "количество" | "count", _) => Value::int(m.borrow().index.len() as i64),
        (Obj::Struct(s), "количество" | "count", _) => Value::int(s.borrow().len() as i64),
        (Obj::Table(t), "количество" | "count", _) => Value::int(t.rows.borrow().len() as i64),
        (Obj::Table(t), "добавить" | "add", []) => Value::Obj(t.push(t.cols.borrow().iter().map(|c| crate::db::default(&c.ty)).collect())),
        _ => return None,
    })
}
/// Lists of values that are used again: a call needs one or two, and a new one costs as much as the call itself.
#[derive(Default)]
pub(crate) struct Spare(RefCell<Vec<Vec<Value>>>);
impl Spare {
    #[inline]
    pub fn take(&self) -> Vec<Value> { self.0.borrow_mut().pop().unwrap_or_default() }
    #[inline]
    pub fn give(&self, mut v: Vec<Value>) {
        // what was in it goes first: it may be big
        v.clear();
        if v.capacity() != 0 && v.capacity() <= 256 { let mut s = self.0.borrow_mut(); if s.len() < 64 { s.push(v) } }
    }
}

impl Interp {
    /// `a + b` where `a` is a text that is needed no more: one that nobody else holds grows in its place.
    #[inline]
    pub(crate) fn longer(&self, a: Value, b: &Value) -> Res {
        let Value::Str(mut t) = a else { return Ok(a) };
        match b { Value::Str(s) => t.push(s), b => t.push(&self.text(b)?) }
        Ok(Value::Str(t))
    }
    /// `Т = Т + "а" + Б`, where `a + b` begins with the variable `i` and it holds a text: the variable lets it go for the moment of the sum, so the text grows in its place. `false`: it is another sum, nothing was done.
    pub(crate) fn grows(&self, f: &mut Frame, i: usize, a: &Expr, b: &Expr) -> Res<bool> {
        // the parts from the last one to the first; the first may do anything, the others only stand there
        let (mut rest, mut n, mut first, mut left) = ([None; 8], 0, b, a);
        while let Expr::Bin(Op::Add, x, y) = left {
            if n == rest.len() || !matches!(first, Expr::Const(_)) && !matches!(first, Expr::Local(k) if *k != i) { return Ok(false) }
            rest[n] = Some(first);
            n += 1;
            (left, first) = (x, y);
        }
        if !matches!(left, Expr::Local(k) if *k == i) { return Ok(false) }
        let Value::Str(mut t) = f.locals[i].clone() else { return Ok(false) };
        let x = match at(&f.locals, first) { Some(x) => x.clone(), None => self.eval(f, first)? };
        // texts of these need nothing: no fault can come while the variable is empty
        let plain = |v: &Value| matches!(v, Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Date(_) | Value::Undefined | Value::Null);
        let same = matches!(&f.locals[i], Value::Str(s) if s.same(&t));
        let text = if let Value::Str(_) = &x { None } else { Some(self.text(&x)?) };
        if same && rest.iter().flatten().all(|x| at(&f.locals, x).is_some_and(plain)) { f.locals[i] = Value::Undefined }
        match (&x, &text) { (Value::Str(s), _) => t.push(s), (_, Some(s)) => t.push(s), _ => {} }
        for x in rest[..n].iter().rev().flatten() { match at(&f.locals, x) { Some(Value::Str(s)) => t.push(s), Some(v) => t.push(&self.text(v)?), None => {} } }
        f.locals[i] = Value::Str(t);
        Ok(true)
    }
    /// `ВидДвижения.Приход`, `Символы.ПС`, `Справочники.Товары`: a part of a thing known everywhere that no module can change.
    pub(crate) fn part_of_known(&self, s: &Sym, n: &Sym) -> Res<Option<Value>> {
        if let Some(v) = self.known.parts.borrow().get(&*s.low).and_then(|m| m.get(&*n.low)) { return Ok(Some(v.clone())) }
        let Some(o) = self.everywhere(s) else { return Ok(None) };
        let v = self.get(&o, &n.low)?;
        let lasting = match &o { Value::Obj(x) => match &**x { Obj::SysEnum(_) | Obj::Managers(_) => matches!(&v, Value::Sys(..)) || matches!(&v, Value::Obj(m) if matches!(**m, Obj::Manager(_))), Obj::Struct(_) => matches!(&*s.low, "символы" | "chars"), _ => false }, _ => false };
        if lasting { self.known.parts.borrow_mut().entry(s.low.clone()).or_default().insert(n.low.clone(), v.clone()); }
        Ok(Some(v))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Rows go by the first number as they go by their values, whatever these are; equal numbers are one key.
    #[test]
    fn heads_and_keys_agree_with_values() {
        let n = |s: &str| Value::Num(s.parse().unwrap());
        let sets = [
            vec![n("0"), n("-5"), n("7"), n("1.00"), n("1"), n("9000000000000"), n("-9000000000000")], vec![n("1.5"), n("1"), n("-2.25"), n("79228162514264337593543950335")],
            ["Товар 12", "товар 1", "ТОВАР 2", "Товар", "товар 120000000", "Товар 12000000а", ""].map(Value::str).to_vec(), ["Товар 12", "товар 1", "ТОВАР 2", "Товар ", "товар 120000000", "Товар 12000000а", "Товар Я"].map(Value::str).to_vec(),
            vec![Value::Date(5), Value::Date(-1), Value::Date(0)], vec![Value::Undefined, n("3"), Value::str("а")], vec![n("3"), Value::Undefined], vec![Value::str("б"), n("1"), Value::Null], vec![Value::Null, Value::str("б"), Value::Undefined, Value::str(""), Value::str("ба")], vec![Value::Undefined, n("-3"), n("2"), Value::Null], vec![Value::Null, Value::Date(-7)],
        ];
        for set in sets {
            let keys: Vec<(Value, String)> = set.into_iter().flat_map(|v| { let s = match &v { Value::Str(s) => crate::collate::key(s), _ => String::new() }; [(v, s), (Value::Null, String::new())] }).collect();
            let h = heads(keys.len() / 2, |k| (&keys[k * 2].0, &keys[k * 2].1));
            for a in 0..h.len() { for b in 0..h.len() { if h[a] != h[b] { assert_eq!(h[a].cmp(&h[b]), keys[a * 2].0.order(&keys[b * 2].0), "{:?} {:?}", keys[a * 2], keys[b * 2]) } } }
        }
        use std::hash::BuildHasher;
        let one = crate::fast::Seed::default();
        let all = ["1", "1.00", "0", "-0.0", "0.1", "0.10", "-7", "-7.000", "79228162514264337593543950335", "7922816251426433759354395033.5", "12345678901234567890.0", "12345678901234567890"].map(|s| Number(s.parse().unwrap()));
        for a in all { for b in all { assert_eq!(a == b, a.0 == b.0); if a == b { assert_eq!(one.hash_one(a), one.hash_one(b), "{a:?} {b:?}") } } }
    }
    /// The short way of a function or a method gives what the long one gives.
    #[test]
    fn functions_are_the_same() {
        let i = Interp::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
        let n = |s: &str| Value::Num(s.parse().unwrap());
        let some = [Value::str(""), Value::str("Привет, мир"), Value::str("  İßǅ x\u{a0}\n"), Value::str("и"), Value::str("ПРИ"), n("0"), n("1"), n("3"), n("-2"), n("2.5"), n("-7.345"), n("100"), n("99999999999999999999"), Value::Undefined, Value::Null, Value::Bool(true), Value::Bool(false), Value::Date(0), Value::Date(5), Value::Ref(0, [0; 16]), Value::Ref(0, [1; 16]), omitted()];
        let mut seen = 0;
        let mut look = |low: &str, a: &[Value]| {
            let Some(x) = function(low, a) else { return };
            let long = i.builtin(low, &mut a.to_vec()).unwrap_or_else(|| panic!("{low}")).unwrap_or_else(|x| panic!("{low} {a:?}: {x}"));
            assert!(x.eq(&long) && format!("{x:?}") == format!("{long:?}"), "{low} {a:?}: {x:?} {long:?}");
            seen += 1;
        };
        for low in ["стрдлина", "пустаястрока", "строка", "число", "сокрлп", "сокрл", "сокрп", "врег", "нрег", "лев", "прав", "сред", "стрнайти", "стрзаменить", "стрначинаетсяс", "стрзаканчиваетсяна", "цел", "окр", "макс", "мин", "значениезаполнено", "strlen", "mid", "left", "right", "round", "max", "min", "strreplace"] {
            look(low, &[]);
            for a in &some { look(low, &[a.clone()]); for b in &some { look(low, &[a.clone(), b.clone()]); for c in &some { look(low, &[a.clone(), b.clone(), c.clone()]) } } }
        }
        assert!(seen > 900, "{seen}");
    }
    #[test]
    fn numbers_are_the_same() {
        let all: Vec<Decimal> = ["0", "1", "-1", "7", "-7", "3", "2.5", "-0.1", "4611686018427387903", "4611686018427387904", "-4611686018427387903", "9223372036854775807", "79228162514264337593543950335", "10", "1.0", "4294967296", "0.25", "-3.75", "4", "-8", "100.500", "0.000001", "123456789.123456789", "0.0", "64", "1e-12".trim_end_matches("e-12"), "99999999999"].iter().map(|s| s.parse().unwrap()).collect();
        for x in &all { if let Some(t) = whole_text(x) { assert_eq!(t, crate::value::num_text(*x, None, "\u{a0}", ",")) } }
        for x in &all { for y in &all {
            assert_eq!(compare(x, y), x.cmp(y));
            for (op, long) in [(Op::Add, x.checked_add(*y)), (Op::Sub, x.checked_sub(*y)), (Op::Mul, x.checked_mul(*y)), (Op::Div, crate::value::quotient(*x, *y)), (Op::Mod, x.checked_rem(*y))] {
                if let Some(z) = numbers(op, x, y) { if matches!(op, Op::Div) { assert_eq!(Some(z), long, "{x} / {y}"); continue } assert_eq!((Some(z), Some(z.to_string())), (long, long.map(|l| if l.is_zero() { l.abs().to_string() } else { l.to_string() })), "{x} {op:?} {y}") }
            }
        } }
    }
}
