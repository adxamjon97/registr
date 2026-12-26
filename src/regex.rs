//! `СтрНайтиПоРегулярномуВыражению` and the functions beside it. Patterns with look-around and references back work too; a pattern that takes too long ends with an error, not with a program that hangs.
use crate::interp::{num, secs, truth, Exc, Interp, Res};
use crate::objects::Obj;
use crate::value::Value;
use fancy_regex::{Captures, Regex, RegexBuilder};
use std::cell::RefCell;
use std::rc::Rc;

/// What was found; `at` is the number of the first character from 1, 0: nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub at: i64, pub len: i64, pub text: String, pub groups: Vec<Found> }

/// Patterns are compiled once: they usually stand in a loop.
fn compiled(pattern: &str, no_case: bool, lines: bool) -> Result<Rc<Regex>, String> {
    type Kept = Vec<((String, bool, bool), Rc<Regex>)>;
    thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new(vec![]) });
    KEPT.with_borrow_mut(|k| {
        let key = (pattern.to_string(), no_case, lines);
        if let Some(n) = k.iter().position(|x| x.0 == key) { let x = k.remove(n); k.push(x) } else {
            let r = RegexBuilder::new(pattern).case_insensitive(no_case).multi_line(lines).build().map_err(|x| format!("Неверное регулярное выражение «{pattern}»: {x}"))?;
            if k.len() == 64 { k.remove(0); }
            k.push((key, Rc::new(r)));
        }
        Ok(k.last().expect("just put").1.clone())
    })
}
/// A facet of a schema: the whole text; a pattern we cannot read forbids nothing.
pub(crate) fn whole(pattern: &str, text: &str) -> bool { compiled(&format!("^(?:{pattern})$"), false, false).map_or(true, |r| r.is_match(text).unwrap_or(true)) }
fn slow(x: fancy_regex::Error) -> String { format!("Регулярное выражение не выполнено: {x}") }
/// Counts characters up to a place, going only forward from the last one.
struct Places<'a> { text: &'a str, byte: usize, char: i64 }
impl Places<'_> {
    fn at(&mut self, byte: usize) -> i64 { if byte < self.byte { (self.byte, self.char) = (0, 0) } self.char += self.text[self.byte..byte].chars().count() as i64; self.byte = byte; self.char + 1 }
}
fn found(c: &Captures<str>, p: &mut Places) -> Found {
    let mut one = |i: usize| c.get(i).map_or(Found::default(), |m| Found { at: p.at(m.start()), len: m.as_str().chars().count() as i64, text: m.as_str().into(), groups: vec![] });
    let mut f = one(0);
    f.groups = (1..c.len()).map(one).collect();
    f
}
fn all(r: &Regex, text: &str) -> Result<Vec<Found>, String> {
    let mut p = Places { text, byte: 0, char: 0 };
    r.captures_iter(text).map(|c| Ok(found(&c.map_err(slow)?, &mut p))).collect()
}
/// `$1`: a group; `$12` is the group 1 and the digit 2 when there are fewer than 12. `\$` is the sign itself.
fn replaced(r: &Regex, text: &str, by: &str) -> Result<String, String> {
    let (mut out, mut last) = (String::new(), 0);
    for c in r.captures_iter(text) {
        let c = c.map_err(slow)?;
        let whole = c.get(0).expect("the whole match");
        out.push_str(&text[last..whole.start()]);
        last = whole.end();
        let mut rest = by.chars().peekable();
        while let Some(x) = rest.next() {
            match x {
                '\\' if rest.peek().is_some() => out.extend(rest.next()),
                '$' => {
                    let digit = |x: Option<&char>| x.and_then(|x| x.to_digit(10)).map(|d| d as usize);
                    let Some(mut n) = digit(rest.peek()) else { return Err("СтрЗаменитьПоРегулярномуВыражению: после «$» нужен номер группы, сам знак пишется «\\$»".into()) };
                    rest.next();
                    while let Some(d) = digit(rest.peek()).filter(|d| n * 10 + d < c.len()) { n = n * 10 + d; rest.next(); }
                    if n >= c.len() { return Err(format!("СтрЗаменитьПоРегулярномуВыражению: в выражении нет группы {n}")) }
                    out.push_str(c.get(n).map_or("", |m| m.as_str()));
                }
                x => out.push(x),
            }
        }
    }
    out.push_str(&text[last..]);
    Ok(out)
}
fn value(f: Found) -> Value { Value::obj(Obj::Match(f)) }
fn list(v: Vec<Found>) -> Value { Value::obj(Obj::Array(RefCell::new(v.into_iter().map(value).collect()))) }

impl Interp {
    pub(crate) fn regex_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let s = |i: usize| arg(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров")).and_then(|v| self.text(v));
        let on = |i: usize| arg(i).map_or(Ok(false), truth);
        let re = |i: usize| -> Result<Rc<Regex>, Exc> { Ok(compiled(&s(1)?, on(i)?, on(i + 1)?)?) };
        Some((|| Ok(match low {
            "стрнайтипорегулярномувыражению" | "strfindbyregularexpression" => {
                let (t, r) = (s(0)?, re(5)?);
                let back = matches!(arg(2), Some(Value::Sys(_, v)) if &**v == "СКонца");
                let size = t.chars().count() as i64;
                let start = arg(3).map(secs).transpose()?.unwrap_or(if back { size.max(1) } else { 1 });
                if start < 1 || start > size.max(1) { return Err("СтрНайтиПоРегулярномуВыражению: начальная позиция за границами строки".into()) }
                let time = arg(4).map(num).transpose()?.map_or(1, |n| n.try_into().unwrap_or(1)).max(1usize) - 1;
                value(if back { all(&r, &t)?.into_iter().rev().filter(|f| f.at <= start).nth(time) } else {
                    let from = t.char_indices().nth(start as usize - 1).map_or(t.len(), |x| x.0);
                    let (mut p, mut at, mut left, mut hit) = (Places { text: &t, byte: 0, char: 0 }, from, time, None);
                    // from a place in the text itself, so that «^» and what stands before are still seen
                    while let Some(c) = if at <= t.len() { r.captures_from_pos(t.as_str(), at).map_err(slow)? } else { None } {
                        if left == 0 { hit = Some(found(&c, &mut p)); break }
                        left -= 1;
                        let m = c.get(0).expect("the whole match");
                        at = if m.end() > m.start() { m.end() } else { m.end() + t[m.end()..].chars().next().map_or(1, char::len_utf8) };
                    }
                    hit
                }.unwrap_or_default())
            }
            "стрнайтивсепорегулярномувыражению" | "strfindallbyregularexpression" => list(all(&*re(2)?, &s(0)?)?),
            "стрзаменитьпорегулярномувыражению" | "strreplacebyregularexpression" => Value::str(&replaced(&*re(3)?, &s(0)?, &s(2)?)?),
            "стрподобнапорегулярномувыражению" | "strlikebyregularexpression" => Value::Bool(re(2)?.is_match(&s(0)?).map_err(slow)?),
            _ => return Err("\0".into()),
        }))()).filter(|r: &Res| !matches!(r, Err(x) if x.text == "\0"))
    }
}
pub(crate) fn get(f: &Found, low: &str) -> Option<Value> {
    Some(match low { "значение" | "value" => Value::str(&f.text), "начальнаяпозиция" | "startindex" => Value::int(f.at), "длина" | "length" => Value::int(f.len), _ => return None })
}
pub(crate) fn groups(f: &Found, low: &str) -> Option<Value> { matches!(low, "получитьгруппы" | "getgroups").then(|| list(f.groups.clone())) }
