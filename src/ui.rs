//! What every window needs whatever draws it: sections, lists, and the state of a form apart from its object.
use crate::choice::Wish;
use crate::interp::{Exc, Interp};
use crate::meta::{Config, Field, Kind, Role};
use crate::objects::{Named, Obj, Rows};
use crate::value::{date_text, parse_date, Value};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How many rows a list shows.
pub const LIMIT: usize = 200;

pub fn query(i: &Interp, t: &str) -> Result<Rows, String> { asked(i, t, vec![]) }
pub(crate) fn asked(i: &Interp, t: &str, p: Vec<Named>) -> Result<Rows, String> {
    // a list shows what may be seen, and does not refuse because of the rest
    let mut r = i.leniently(|| i.query(t, &Rc::new(Obj::Struct(RefCell::new(p))))).map_err(|x| x.to_string())?;
    r.pop().ok_or_else(|| "пустой запрос".into())
}
/// A list or a balance as text. `head`: a title and whether the column is of numbers. `cut`: there are more rows.
#[derive(Default)]
pub struct Table { pub title: String, pub head: Vec<(String, bool)>, pub rows: Vec<Vec<String>>, pub ids: Vec<Option<[u8; 16]>>, pub sel: usize, pub cut: bool, /** Marked for deletion. */ pub marked: Vec<bool> }
pub fn title(i: &Interp, m: usize) -> String { let o = &i.cfg.objects[m]; if o.synonym.is_empty() { label(&o.name) } else { o.synonym.clone() } }
pub fn show(i: &Interp, v: &Value) -> String { match v { Value::Date(0) => String::new(), Value::Date(d) => date_text(*d, "dd.MM.yyyy HH:mm"), Value::Bool(b) => if *b { t!("Да") } else { t!("Нет") }.into(), v => i.text(v).unwrap_or_default() } }
/// The same for a value of a field: money is aligned by its hundredths. More digits after the comma are shown only when they
/// are there: `10,000` pieces are read as ten thousand.
pub fn show_field(i: &Interp, v: &Value, ty: &crate::meta::Ty) -> String { match v { Value::Num(_) => hundredths(v.text(), ty),
    // a field that keeps only a day or only a time shows no more
    Value::Date(d) if *d != 0 && ty.fine.0.as_ref().is_some_and(|f| f.part > 0) => date_text(*d, if ty.fine.0.as_ref().is_some_and(|f| f.part == 1) { "dd.MM.yyyy" } else { "HH:mm" }),
    v => show(i, v) } }
/// The same when the texts of references are already known.
pub(crate) fn show_among(i: &Interp, v: &Value, ty: &crate::meta::Ty, t: &crate::called::Texts) -> String { if let Value::Ref(m, id) = v { if let Some(t) = t.get(&(*m, *id)) { return t.clone() } } show_field(i, v, ty) }
fn hundredths(mut t: String, ty: &crate::meta::Ty) -> String {
    let Some(want @ 1..=2) = ty.num else { return t };
    let have = t.split_once(',').map_or(0, |x| x.1.len());
    if have == 0 { t.push(',') }
    t.extend(std::iter::repeat_n('0', (want as usize).saturating_sub(have)));
    t
}
/// The condition of a query for rows where some column has the text a person looks for. `cols`: what is asked and its type.
pub(crate) fn sought<'a>(cfg: &Config, cols: impl Iterator<Item = (String, &'a crate::meta::Ty)>, find: &str) -> (String, Vec<Named>) {
    let find = find.trim().replace('\u{a0}', " ");
    let bare: String = find.chars().filter(|c| !c.is_whitespace()).collect();
    let (num, day) = (bare.replace(',', ".").parse::<rust_decimal::Decimal>().ok(), typed_date(&find));
    let named = |n: &str, v: Value| Named { name: n.into(), low: n.to_lowercase().into(), value: v };
    let special = find.contains(['%', '_', '[', '^', '~']);
    let mut mask = String::from("%");
    for c in find.chars() { if matches!(c, '%' | '_' | '[' | '^' | '~') { mask.push('~') } mask.push(c) }
    mask.push('%');
    let like = |x: &str| format!("{x} ПОДОБНО &ИскомыйТекст{}", if special { " СПЕЦСИМВОЛ \"~\"" } else { "" });
    let low = find.to_lowercase();
    let mut any = vec![];
    for (x, ty) in cols {
        if ty.refs.len() > 1 || ty.count() > 1 { continue }
        if let Some(m) = ty.refs.first() {
            let o = &cfg.objects[*m];
            if o.kind.listed() { any.extend(o.values.iter().filter(|v| (if v.1.is_empty() { &v.0 } else { &v.1 }).to_lowercase().contains(&low)).map(|v| format!("{x} = ЗНАЧЕНИЕ(Перечисление.{}.{})", o.name, v.0))) }
            else if let Some(f) = ["наименование", "номер", "код"].iter().find_map(|n| o.fields.iter().find(|f| f.low == **n)).filter(|f| f.ty.str.is_some()) { any.push(format!("{x} В (ВЫБРАТЬ К.Ссылка ИЗ {}.{} КАК К ГДЕ {})", o.kind.ru(), o.name, like(&format!("К.{}", f.name)))) }
        }
        else if ty.str.is_some() { any.push(like(&x)) }
        else if ty.num.is_some() { if num.is_some() { any.push(format!("{x} = &ИскомоеЧисло")) } }
        else if ty.date && day.is_some() { any.push(format!("{x} МЕЖДУ &ИскомыйДень И &КонецИскомогоДня")) }
    }
    let mut p = vec![named("ИскомыйТекст", Value::str(&mask))];
    if let Some(n) = num { p.push(named("ИскомоеЧисло", Value::Num(n))) }
    // a time given to the minute is that minute
    if let Some(d) = day { p.push(named("ИскомыйДень", Value::Date(d))); p.push(named("КонецИскомогоДня", Value::Date(d + if d % 86_400 == 0 { 86_399 } else { 59 }))) }
    (if any.is_empty() { "ЛОЖЬ".into() } else { format!("({})", any.join(" ИЛИ ")) }, p)
}
pub fn list(i: &Interp, m: usize) -> Result<Table, String> { search(i, m, "") }
/// The first rows of a list that have a text; all of them when it is empty.
pub fn search(i: &Interp, m: usize, find: &str) -> Result<Table, String> {
    let o = &i.cfg.objects[m];
    let doc = o.kind == Kind::Document;
    let mut f: Vec<&Field> = o.fields.iter().filter(|f| visible(f) && i.may(false, m, None, Some(f))).collect();
    // the date first, as people look for a document
    if doc { f.sort_by_key(|f| f.low != "дата"); }
    let cols: String = f.iter().map(|f| format!(", Т.{}", f.name)).collect();
    let (cond, p) = if find.trim().is_empty() { (String::new(), vec![]) } else { let (c, p) = sought(&i.cfg, f.iter().map(|f| (format!("Т.{}", f.name), &f.ty)), find); (format!(" ГДЕ {c}"), p) };
    let mark = o.field("пометкаудаления").is_some() && i.may(false, m, None, o.fields.iter().find(|f| f.low == "пометкаудаления"));
    let r = asked(i, &format!("ВЫБРАТЬ ПЕРВЫЕ {} Т.Ссылка{cols}{}{} ИЗ {}.{} КАК Т{cond} УПОРЯДОЧИТЬ ПО {}", LIMIT + 1, if doc { ", Т.Проведен" } else { "" }, if mark { ", Т.ПометкаУдаления" } else { "" }, o.kind.ru(), o.name, if doc { "Т.Дата УБЫВ, Т.Номер УБЫВ" } else { "Т.Наименование" }), p)?;
    let mut head: Vec<(String, bool)> = f.iter().map(|f| (f.label(), f.ty.num.is_some())).collect();
    if doc { head.push((t!("Состояние").into(), false)); }
    let cut = r.rows.len() > LIMIT;
    let rows = r.rows.iter().take(LIMIT);
    let texts = i.texts_of(rows.clone().flat_map(|r| &r[1..])).map_err(|x| x.to_string())?;
    Ok(Table {
        title: title(i, m), head, sel: 0, cut,
        marked: rows.clone().map(|r| mark && matches!(r.last(), Some(Value::Bool(true)))).collect(),
        ids: rows.clone().map(|r| if let Value::Ref(_, id) = &r[0] { Some(*id) } else { None }).collect(),
        rows: rows.map(|r| r[1..r.len() - mark as usize].iter().enumerate().map(|(k, v)| match v { Value::Bool(b) if doc && k == f.len() => if *b { t!("Проведён") } else { t!("Записан") }.into(), v => f.get(k).map_or_else(|| show(i, v), |f| show_among(i, v, &f.ty, &texts)) }).collect()).collect(),
    })
}
pub fn balance(i: &Interp, m: usize) -> Result<Table, String> {
    let o = &i.cfg.objects[m];
    let ledger = o.kind == Kind::Ledger;
    // columns: the field of the query, the heading, a number
    let mut f: Vec<(String, String, bool)> = if ledger { vec![("Счет".into(), "Счет".into(), false)] } else { vec![] };
    for role in [Role::Dim, Role::Res] {
        for x in o.fields.iter().filter(|x| x.role == role && x.side != "Кт" && i.may(false, m, None, Some(x))) {
            let n = x.base();
            if role == Role::Dim { f.push((n.into(), n.into(), false)) } else if ledger { f.extend(["Дт", "Кт"].map(|s| (format!("{n}Остаток{s}"), format!("{n} {s}"), true))) } else { f.push((format!("{n}Остаток"), n.into(), true)) }
        }
    }
    let cols: Vec<String> = f.iter().map(|f| format!("О.{}", f.0)).collect();
    let r = query(i, &format!("ВЫБРАТЬ {} ИЗ {}.{}.Остатки КАК О", cols.join(", "), o.kind.ru(), o.name))?;
    let texts = i.texts_of(r.rows.iter().flatten()).map_err(|x| x.to_string())?;
    let mut rows: Vec<Vec<String>> = r.rows.iter().map(|x| x.iter().zip(&r.cols).map(|(v, t)| show_among(i, v, &t.1, &texts)).collect()).collect();
    rows.sort();
    Ok(Table { title: t!("{name}: остатки", name = title(i, m)), head: f.iter().map(|f| (label(&f.1), f.2)).collect(), ids: vec![None; rows.len()], marked: vec![false; rows.len()], rows, sel: usize::MAX, cut: false })
}

/// Sections of the program: a heading and its metadata objects, those that the user may see.
pub fn sections(i: &Interp) -> Vec<(&'static str, Vec<usize>)> {
    let of = |k: Kind| i.cfg.objects.iter().enumerate().filter(move |(n, o)| o.kind == k && (k != Kind::Accum || o.balance) && i.can("view", *n) && i.can(if matches!(k, Kind::Report | Kind::Processor) { "use" } else { "read" }, *n)).map(|x| x.0);
    [(t!("Документы"), of(Kind::Document).collect()), (t!("Справочники"), of(Kind::Catalog).collect()), (t!("Планы счетов"), of(Kind::Accounts).collect()), (t!("Планы видов характеристик"), of(Kind::Chart).collect()), (t!("Процессы"), of(Kind::Task).chain(of(Kind::Process)).collect()), (t!("Остатки"), of(Kind::Accum).chain(of(Kind::Ledger)).collect::<Vec<_>>()), (t!("Регистры сведений"), of(Kind::Info).filter(|m| !i.cfg.objects[*m].subordinate).collect()),
        // these have nothing to show without a form of the configuration
        (t!("Журналы"), of(Kind::Journal).filter(|m| !i.cfg.objects[*m].forms[1].is_empty()).collect()), (t!("Отчёты"), of(Kind::Report).filter(|m| i.cfg.objects[*m].schema || !i.cfg.objects[*m].forms[0].is_empty()).collect()), (t!("Обработки"), of(Kind::Processor).filter(|m| !i.cfg.objects[*m].forms[0].is_empty()).collect()), (t!("Константы"), of(Kind::Constant).collect())].into_iter().filter(|s| !s.1.is_empty()).collect()
}

/// One item of a drop-down list: a catalog item or a value of an enumeration.
#[derive(Clone, Debug)]
pub struct Choice { pub meta: usize, pub id: [u8; 16], pub text: String }
impl PartialEq for Choice { fn eq(&self, o: &Self) -> bool { (self.meta, self.id) == (o.meta, o.id) } }
impl std::fmt::Display for Choice { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.text) } }

#[derive(Clone, Debug)]
pub enum Edit { Text(String), Flag(bool), Pick(Option<Choice>), /** Typed instead of a choice, and there is no such thing. */ Lost(String) }
#[derive(Clone)]
pub struct Cell { pub edit: Edit, pub bad: bool }
pub struct Tab { pub index: usize, pub fields: Vec<Field>, pub rows: Vec<Vec<Cell>> }
pub struct Form {
    obj: Value,
    pub meta: usize, pub saved: bool, pub posted: bool, pub changed: bool,
    pub fields: Vec<Field>, pub cells: Vec<Cell>, pub tabs: Vec<Tab>, pub folder: bool,
    /// What went wrong: a title and the messages.
    pub error: Option<(String, Vec<String>)>,
    /// What a person should know about a field whose value was taken away: a table with its row, and the field.
    pub notes: HashMap<(At, usize), String>,
}
/// A table and its row; `None`: the head of the object.
pub type At = Option<(usize, usize)>;

/// Fields a person fills in.
pub fn visible(f: &Field) -> bool { !f.ty.store && (f.role != Role::Std || matches!(f.low.as_str(), "номер" | "дата" | "код" | "наименование")) }
/// `КоличествоТовара` as a label: «Количество товара».
pub fn label(name: &str) -> String {
    let mut o = String::new();
    let c: Vec<char> = name.chars().collect();
    for (i, x) in c.iter().enumerate() {
        let next = c.get(i + 1).is_some_and(|n| n.is_lowercase());
        // `РегламентныеИФоновые`, `РаботаСФайлами`: a word of one letter
        let one = i > 0 && x.is_uppercase() && c[i - 1].is_lowercase() && "ИОВКСУАЯ".contains(*x) && c.get(i + 1).is_some_and(|n| n.is_uppercase()) && c.get(i + 2).is_some_and(|n| n.is_lowercase());
        // `ВСписке`, `ОЗаписи`: one letter at the start
        if i == 1 && x.is_uppercase() && next && "ИОВКСУЯ".contains(c[0]) { o.push(' '); o.extend(x.to_lowercase()); continue }
        if i > 1 && x.is_uppercase() && next && "ИОВКСУАЯ".contains(c[i - 1]) && c[i - 2].is_lowercase() { o.push(' '); o.extend(x.to_lowercase()); continue }
        if one { o.push(' '); o.extend(x.to_lowercase()); continue }
        if i > 0 && x.is_uppercase() && c[i - 1].is_lowercase() { o.push(' '); if next { o.extend(x.to_lowercase()); continue; } }
        o.push(*x);
    }
    o
}
/// How many values a field offers at once; the others are found by typing.
pub const CHOICES: usize = 500;
pub fn choices(i: &Interp, m: usize) -> Result<Vec<Choice>, String> { choices_of(i, m, "") }
/// Values whose name, code or number has a text.
pub fn choices_of(i: &Interp, m: usize, find: &str) -> Result<Vec<Choice>, String> {
    let o = &i.cfg.objects[m];
    if o.kind.listed() { return Ok(o.values.iter().map(|v| Choice { meta: m, id: v.2, text: if v.1.is_empty() { v.0.clone() } else { v.1.clone() } }).collect()); }
    let (cond, p) = if find.trim().is_empty() { (String::new(), vec![]) } else {
        let (c, p) = sought(&i.cfg, o.fields.iter().filter(|f| matches!(f.low.as_str(), "наименование" | "код" | "номер") && f.ty.str.is_some()).map(|f| (format!("Т.{}", f.name), &f.ty)), find);
        (format!(" ГДЕ {c}"), p)
    };
    let r = asked(i, &format!("ВЫБРАТЬ ПЕРВЫЕ {CHOICES} Т.Ссылка КАК С ИЗ {}.{} КАК Т{cond} УПОРЯДОЧИТЬ ПО {}", o.kind.ru(), o.name, if o.kind == Kind::Catalog { "Т.Наименование" } else { "Т.Дата УБЫВ" }), p)?;
    let mut texts = i.texts_of(r.rows.iter().map(|r| &r[0])).map_err(|x| x.to_string())?;
    Ok(r.rows.iter().filter_map(|r| if let Value::Ref(m, id) = &r[0] { Some(Choice { meta: *m, id: *id, text: texts.remove(&(*m, *id)).unwrap_or_default() }) } else { None }).collect())
}
pub fn cell(i: &Interp, v: &Value, f: &Field) -> Cell {
    // `EditFormat` is used when nothing of the value is lost in it
    if let Some(r) = f.rule.as_ref().filter(|r| !r.edit.is_empty() && matches!(v, Value::Num(_) | Value::Date(1..))) {
        if let Ok(t) = i.format(v, &r.edit) { let e = Edit::Text(t.text()); if value(&e, f).is_some_and(|x| x.eq(v)) { return Cell { edit: e, bad: false } } }
    }
    let edit = match v {
        Value::Bool(b) => Edit::Flag(*b),
        Value::Date(0) => Edit::Text(String::new()),
        Value::Date(d) => Edit::Text(date_text(*d, parts(f, *d))),
        Value::Ref(_, id) if *id == [0; 16] => Edit::Pick(None),
        Value::Ref(m, id) => Edit::Pick(Some(Choice { meta: *m, id: *id, text: i.text(v).unwrap_or_default() })),
        _ if !f.ty.refs.is_empty() => Edit::Pick(None),
        Value::Num(n) if n.is_zero() => Edit::Text(String::new()),
        v => Edit::Text(show_field(i, v, &f.ty)),
    };
    Cell { edit, bad: false }
}
/// `24.12.2026 11:30` as a person types it.
pub(crate) fn typed_date(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.split(['.', ' ', ':']).filter(|s| !s.is_empty()).collect();
    if !(3..=6).contains(&p.len()) || p[2].len() != 4 { return None; }
    let g = |i: usize| p.get(i).map_or("00".into(), |s| format!("{s:0>2}"));
    parse_date(&format!("{}{}{}{}{}{}", p[2], g(1), g(0), g(3), g(4), g(5)))
}
/// `Date` or `Time` when a field keeps only that part: by its rule, else by the type itself (an attribute of a form).
pub fn part(f: &Field) -> &str { match f.rule.as_ref().map_or("", |r| &r.part) { "" => ["", "Date", "Time"].get(f.ty.fine.0.as_ref().map_or(0, |x| x.part) as usize).copied().unwrap_or(""), p => p } }
/// How a date is written in a field: without the time when the field has none.
fn parts(f: &Field, d: i64) -> &'static str { match part(f) { "Date" => "dd.MM.yyyy", "Time" => "HH:mm", _ if d.rem_euclid(60) != 0 => "dd.MM.yyyy HH:mm:ss", _ => "dd.MM.yyyy HH:mm" } }
/// A date as a person says it: `сегодня`, `завтра`, `25`, `25.12`, `+3`, `251226`, with a time after it or not. `now`: what is today.
pub fn spoken_date(s: &str, now: i64) -> Option<i64> {
    let s = s.trim().to_lowercase();
    if let Some(d) = typed_date(&s) { return Some(d) }
    let today = now - now.rem_euclid(86_400);
    let (day, time) = s.split_once(' ').map_or((s.as_str(), ""), |(a, b)| (a, b.trim()));
    let time = if time.is_empty() { 0 } else {
        let p: Vec<i64> = time.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let [h, m, rest @ ..] = &p[..] else { return None };
        if !(0..24).contains(h) || !(0..60).contains(m) || rest.len() > 1 || rest.first().is_some_and(|s| !(0..60).contains(s)) { return None }
        h * 3600 + m * 60 + rest.first().unwrap_or(&0)
    };
    let (y, m, ..) = crate::value::split_date(today);
    let of = |y: i64, m: i64, d: i64| parse_date(&format!("{:04}{m:02}{d:02}", if y < 100 { y + 2000 } else { y }));
    let digits = day.chars().all(|c| c.is_ascii_digit());
    let day = match day {
        "сегодня" | "сейчас" | "today" | "bugun" => today,
        "завтра" | "tomorrow" | "ertaga" => today + 86_400,
        "вчера" | "yesterday" | "kecha" => today - 86_400,
        _ if day.starts_with(['+', '-']) => today + day.parse::<i64>().ok().filter(|n| n.abs() < 100_000)? * 86_400,
        _ if digits && matches!(day.len(), 6 | 8) => of(day[4..].parse().ok()?, day[2..4].parse().ok()?, day[..2].parse().ok()?)?,
        _ => {
            let p: Vec<i64> = day.split(['.', '/', '-']).filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect::<Option<_>>()?;
            match p[..] { [d] => of(y as i64, m as i64, d)?, [d, m] => of(y as i64, m, d)?, [d, m, y] => of(y, m, d)?, _ => return None }
        }
    };
    Some(day + time)
}
/// `12*5`, `1000+10%`, `(3+4)/2`: what is typed in a field of a number. A plain number is a number, too.
pub fn reckon(s: &str) -> Option<Decimal> {
    struct At<'a>(&'a [char]);
    impl At<'_> {
        fn take(&mut self, c: char) -> bool { if self.0.first() == Some(&c) { self.0 = &self.0[1..]; true } else { false } }
        fn sum(&mut self) -> Option<Decimal> {
            let mut a = self.product()?;
            loop {
                let less = if self.take('+') { false } else if self.take('-') { true } else { return Some(a) };
                let mut b = self.product()?;
                // a hundredth of what is on the left, as on a calculator
                if self.take('%') { b = a.checked_mul(b)?.checked_div(Decimal::ONE_HUNDRED)? }
                a = if less { a.checked_sub(b)? } else { a.checked_add(b)? };
            }
        }
        fn product(&mut self) -> Option<Decimal> {
            let mut a = self.one()?;
            loop {
                if self.take('*') || self.take('×') { a = a.checked_mul(self.share()?)? } else if self.take('/') || self.take('÷') { a = a.checked_div(self.share()?)? } else { return Some(a) }
            }
        }
        fn share(&mut self) -> Option<Decimal> { let x = self.one()?; if self.take('%') { x.checked_div(Decimal::ONE_HUNDRED) } else { Some(x) } }
        fn one(&mut self) -> Option<Decimal> {
            if self.take('-') { return Some(-self.one()?) }
            if self.take('+') { return self.one() }
            if self.take('(') { let x = self.sum()?; return self.take(')').then_some(x) }
            let n = self.0.iter().position(|c| !c.is_ascii_digit() && *c != '.').unwrap_or(self.0.len());
            let (a, b) = self.0.split_at(n);
            self.0 = b;
            a.iter().collect::<String>().parse().ok()
        }
    }
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect();
    if c.len() > 200 { return None }
    let mut at = At(&c);
    let x = at.sum()?;
    at.0.is_empty().then_some(x)
}
/// `99-99` of `Mask`: what is typed takes the places of the marks, the rest of the mask is put by itself.
/// `9`: a digit; `#`: a digit, a sign or a space; `N`: a letter or a digit; `U`: the same, a capital; `@`: the same or a space; `X`, `^`: anything; `!`: anything, a capital; `h`: a digit of 16. After `\` a mark is only a sign.
pub fn masked(mask: &str, typed: &str) -> String {
    let (mut out, mut wait) = (String::new(), String::new());
    let mut t = typed.chars().peekable();
    let mut m = mask.chars();
    // the person may type the signs of the mask, too: all of them from the first one, or the 7 of `705…` would be taken for that of `+7(`
    let mut along = true;
    while let Some(c) = m.next() {
        if c == '\\' || !matches!(c, '9' | '#' | 'N' | '@' | 'U' | '!' | 'X' | '^' | 'h') {
            let c = if c == '\\' { m.next().unwrap_or(c) } else { c };
            along &= t.peek() == Some(&c);
            if along { t.next(); }
            wait.push(c);
            continue
        }
        along = true;
        let fits = |x: char| match c { '9' => x.is_ascii_digit(), '#' => x.is_ascii_digit() || matches!(x, '+' | '-' | ' '), 'N' | 'U' => x.is_alphanumeric(), '@' => x.is_alphanumeric() || x == ' ', 'h' => x.is_ascii_hexdigit(), _ => !x.is_control() };
        while t.peek().is_some_and(|x| !fits(*x)) { t.next(); }
        let Some(x) = t.next() else { break };
        out.push_str(&std::mem::take(&mut wait));
        if matches!(c, 'U' | '!' | '@') { out.extend(x.to_uppercase()) } else { out.push(x) }
    }
    out
}
/// The result of an expression, when it is one: it is shown before it is taken.
pub fn reckoned(s: &str, f: &Field) -> Option<String> {
    let bare: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if f.ty.num.is_none() || !bare.trim_start_matches(['-', '+']).contains(['+', '-', '*', '/', '×', '÷', '%']) { return None }
    let Value::Num(n) = value(&Edit::Text(s.into()), f)? else { return None };
    Some(hundredths(Value::Num(n).text(), &f.ty))
}
/// Why what is entered is not taken; `None`: it is.
pub fn trouble(c: &Edit, f: &Field) -> Option<String> {
    match (c, value(c, f)) { (Edit::Lost(t), _) => Some(t!("«{t}» не найдено", t)), (_, None) => Some(hint(f).into()), (_, Some(v)) => crate::choice::beyond(f, &v) }
}
/// What was typed as a value; `None`: it does not read as this type.
pub fn value(c: &Edit, f: &Field) -> Option<Value> {
    Some(match c {
        Edit::Flag(b) => Value::Bool(*b),
        Edit::Pick(Some(c)) => Value::Ref(c.meta, c.id),
        Edit::Pick(None) => match f.ty.refs[..] { [m] => Value::Ref(m, [0; 16]), _ => Value::Undefined },
        Edit::Text(s) if f.ty.num.is_some() => {
            if s.trim().is_empty() { return Some(Value::int(0)) }
            let n = reckon(s)?;
            let plain = s.trim().trim_start_matches(['-', '+']).chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ','));
            // a share may have no end: it is as exact as the field
            Value::Num(if plain { n } else { n.round_dp_with_strategy(f.ty.num.unwrap_or(0), rust_decimal::RoundingStrategy::MidpointAwayFromZero).normalize() })
        }
        Edit::Text(s) if f.ty.date => {
            if s.trim().is_empty() { return Some(Value::Date(0)); }
            let part = part(f);
            let now = crate::value::now();
            if part == "Time" { if let Some(d) = spoken_date(&format!("сегодня {}", s.trim()), now) { return Some(Value::Date(parse_date("00010101")? + d.rem_euclid(86_400))) } }
            let d = spoken_date(s, now)?;
            Value::Date(if part == "Date" { d - d.rem_euclid(86_400) } else { d })
        }
        Edit::Text(s) => Value::str(s),
        Edit::Lost(_) => return None,
    })
}

impl Form {
    /// The form of a new folder of a catalog.
    pub fn folder(i: &Interp, meta: usize) -> Result<Form, String> {
        let e = |x: Exc| x.to_string();
        let o = i.create_object(meta).map_err(e)?;
        i.set(&o, "этогруппа", Value::Bool(true)).map_err(e)?;
        Form::of(i, meta, None, o)
    }
    pub fn open(i: &Interp, meta: usize, id: Option<[u8; 16]>) -> Result<Form, String> {
        let e = |x: Exc| x.to_string();
        let obj = match id { Some(id) => i.call_method(&Value::Ref(meta, id), "ПолучитьОбъект", vec![]).map_err(e)?, None => { let o = i.create_object(meta).map_err(e)?; if let (Value::Obj(x), true) = (&o, i.cfg.objects[meta].kind.stored()) { i.first_values(x, meta, Value::Undefined, Value::Undefined).map_err(e)? } o } };
        Form::of(i, meta, id, obj)
    }
    /// The form of a new thing filled as `Ask::New` says: a copy, or on the basis of another one.
    pub fn begun(i: &Interp, meta: usize, params: &Value) -> Result<Form, String> { Form::of(i, meta, None, i.begun(meta, params).map_err(|x| x.to_string())?) }
    fn of(i: &Interp, meta: usize, id: Option<[u8; 16]>, obj: Value) -> Result<Form, String> {
        let m = &i.cfg.objects[meta];
        let e = |x: Exc| x.to_string();
        if matches!(obj, Value::Undefined) { return Err(t!("Объект удалён другим пользователем").into()); }
        if id.is_none() && m.kind == Kind::Document && matches!(i.get(&obj, "дата"), Ok(Value::Date(0))) { i.set(&obj, "дата", Value::Date(crate::value::now())).map_err(e)?; }
        let read = |v: &Value, f: &[Field]| f.iter().map(|f| Ok(cell(i, &i.get(v, &f.low).map_err(e)?, f))).collect::<Result<Vec<_>, String>>();
        let mut fields: Vec<Field> = m.fields.iter().filter(|f| visible(f) && i.may(false, meta, None, Some(f))).cloned().collect();
        // a folder has a name and a code, the rest is of the things in it
        let folder = m.field("этогруппа").is_some() && matches!(i.get(&obj, "этогруппа").map_err(e)?, Value::Bool(true));
        if folder { fields.retain(|f| f.role == Role::Std) }
        // a constant is one value, there is always one
        let one = m.kind == Kind::Constant;
        if one { for f in &mut fields { f.title = title(i, meta) } }
        let mut tabs = vec![];
        for (index, t) in m.tabs.iter().enumerate().filter(|t| !folder && i.may(false, meta, Some(&t.1.name), None)) {
            let f: Vec<Field> = t.fields.iter().filter(|f| f.role != Role::Std && !f.ty.store && i.may(false, meta, Some(&t.name), Some(f))).cloned().collect();
            let set = i.get(&obj, &t.low).map_err(e)?;
            let n = match i.call_method(&set, "Количество", vec![]).map_err(e)? { Value::Num(n) => u32::try_from(n).unwrap_or(0), _ => 0 };
            let rows = (0..n).map(|k| read(&i.call_method(&set, "Получить", vec![Value::int(k.into())]).map_err(e)?, &f)).collect::<Result<Vec<_>, String>>()?;
            tabs.push(Tab { index, fields: f, rows });
        }
        let posted = m.kind == Kind::Document && matches!(i.get(&obj, "проведен").map_err(e)?, Value::Bool(true));
        let mut f = Form { meta, saved: id.is_some() || one, posted, folder, changed: false, cells: read(&obj, &fields)?, fields, tabs, error: None, notes: HashMap::new(), obj };
        i.remember(&f.obj);
        if id.is_none() { for t in 0..f.tabs.len() { if f.tabs[t].rows.is_empty() { f.add_row(t) } } }
        Ok(f)
    }
    pub fn object(&self) -> &Value { &self.obj }
    /// Shows the object as it is now: after `Interp::settle`.
    pub fn again(&mut self, i: &Interp) -> Result<(), String> {
        let e = |x: Exc| x.to_string();
        let read = |v: &Value, f: &[Field]| f.iter().map(|f| Ok(cell(i, &i.get(v, &f.low).map_err(e)?, f))).collect::<Result<Vec<_>, String>>();
        self.cells = read(&self.obj, &self.fields)?;
        for t in &mut self.tabs {
            let set = i.get(&self.obj, &i.cfg.objects[self.meta].tabs[t.index].low).map_err(e)?;
            let (mut rows, mut n) = (vec![], 0);
            while let Some(r) = i.nth(&set, n).map_err(e)? { rows.push(read(&r, &t.fields)?); n += 1 }
            t.rows = rows;
        }
        if i.cfg.objects[self.meta].kind == Kind::Document { self.posted = matches!(i.get(&self.obj, "проведен").map_err(e)?, Value::Bool(true)) }
        (self.changed, self.error) = (true, None);
        Ok(())
    }
    pub fn cell_mut(&mut self, at: At, k: usize) -> Option<&mut Cell> { match at { None => self.cells.get_mut(k), Some((t, r)) => self.tabs.get_mut(t)?.rows.get_mut(r)?.get_mut(k) } }
    /// A new thing has this value from the beginning.
    pub fn begin(&mut self, i: &Interp, low: &str, v: &Value) {
        if i.set(&self.obj, low, v.clone()).is_err() { return }
        if let Some(k) = self.fields.iter().position(|f| f.low == low) { self.cells[k] = cell(i, v, &self.fields[k]) }
        self.changed = true;
    }
    pub fn add_row(&mut self, t: usize) {
        let t = &mut self.tabs[t];
        t.rows.push(t.fields.iter().map(|f| Cell { edit: if f.ty.boolean { Edit::Flag(false) } else if !f.ty.refs.is_empty() { Edit::Pick(None) } else { Edit::Text(String::new()) }, bad: false }).collect());
    }
    fn cell_of(&self, i: &Interp, at: At, p: &[String]) -> Option<Value> {
        let of = |f: &[Field], c: &[Cell], n: &str| f.iter().zip(c).find(|x| x.0.low == n).and_then(|(f, c)| value(&c.edit, f));
        match p {
            [n] => of(&self.fields, &self.cells, n).or_else(|| i.get(&self.obj, n).ok()),
            [t, n] => { let tab = self.tabs.get(at?.0).filter(|x| i.cfg.objects[self.meta].tabs[x.index].low == *t)?; of(&tab.fields, tab.rows.get(at?.1)?, n) }
            _ => None,
        }
    }
    /// What a field offers now: by the fields it depends on.
    pub fn wish(&self, i: &Interp, at: At, f: &Field) -> Wish { i.wish(f, &|p| self.cell_of(i, at, p)) }
    /// How the field that must be filled first is called.
    pub fn first(&self, i: &Interp, w: &Wish) -> Option<String> {
        let m = &i.cfg.objects[self.meta];
        let of = |f: &[Field], n: &str| f.iter().find(|f| f.low == n).map(|f| f.label());
        match &w.first.as_ref()?[..] { [n] => of(&m.fields, n), [t, n] => of(&m.tabs.iter().find(|x| x.low == *t)?.fields, n), _ => None }
    }
    /// After a field has changed: values that depended on it and do not suit any more are taken away, and it is said what was there.
    pub fn relink(&mut self, i: &Interp, at: At, k: usize) {
        let m = &i.cfg.objects[self.meta];
        self.notes.remove(&(at, k));
        let own = |f: &[Field]| f.get(k).map(|f| f.low.clone());
        let Some(path) = (match at { None => own(&self.fields).map(|n| vec![n]), Some((t, _)) => self.tabs.get(t).and_then(|t| Some(vec![m.tabs[t.index].low.clone(), own(&t.fields)?])) }) else { return };
        let hangs = |f: &Field| f.rule.as_ref().is_some_and(|r| r.links.iter().any(|l| l.clear && l.path == path));
        let mut gone = vec![];
        let check = |at: At, n: usize, f: &Field, c: &Cell| {
            let Edit::Pick(Some(c)) = &c.edit else { return None };
            (hangs(f) && !i.suits(&self.wish(i, at, f), &Value::Ref(c.meta, c.id))).then(|| ((at, n), c.text.clone()))
        };
        if at.is_none() { gone.extend(self.fields.iter().zip(&self.cells).enumerate().filter_map(|(n, (f, c))| check(None, n, f, c))) }
        for (t, tab) in self.tabs.iter().enumerate() {
            if !tab.fields.iter().any(hangs) { continue }
            for (r, row) in tab.rows.iter().enumerate().filter(|(r, _)| at.is_none_or(|x| x == (t, *r))) { gone.extend(tab.fields.iter().zip(row).enumerate().filter_map(|(n, (f, c))| check(Some((t, r)), n, f, c))) }
        }
        for (key, was) in gone {
            let c = match key.0 { None => &mut self.cells[key.1], Some((t, r)) => &mut self.tabs[t].rows[r][key.1] };
            c.edit = Edit::Pick(None);
            self.notes.insert(key, t!("Было «{was}», не подходит", was));
        }
    }
    /// The place of `Контрагент` or `Товары[2].Цена`.
    fn spot(&self, i: &Interp, field: &str) -> Option<(At, usize)> {
        let low = field.to_lowercase();
        let of = |f: &[Field], n: &str| f.iter().position(|f| f.low == n);
        let Some((t, n)) = low.split_once('.') else { return Some((None, of(&self.fields, &low)?)) };
        let (t, r) = t.split_once('[').map_or((t, 0), |(a, b)| (a, b.trim_end_matches(']').parse().unwrap_or(0)));
        let k = self.tabs.iter().position(|x| i.cfg.objects[self.meta].tabs[x.index].low == t)?;
        (r < self.tabs[k].rows.len()).then_some((Some((k, r)), of(&self.tabs[k].fields, n)?))
    }
    /// The first field with a mistake.
    pub fn first_bad(&self) -> Option<(At, usize)> {
        let bad = |c: &[Cell]| c.iter().position(|c| c.bad);
        bad(&self.cells).map(|n| (None, n)).or_else(|| self.tabs.iter().enumerate().find_map(|(t, x)| x.rows.iter().enumerate().find_map(|(r, c)| bad(c).map(|n| (Some((t, r)), n)))))
    }
    /// Writes the form into the object and the object into the database. `mode`: of a document.
    pub fn write(&mut self, i: &Interp, mode: Option<&str>) -> bool {
        let r = self.try_write(i, mode);
        let m: Vec<String> = i.messages.borrow_mut().drain(..).collect();
        let ok = r.is_ok();
        self.error = match r { Ok(()) if m.is_empty() => None, Ok(()) => Some((t!("Записано, есть сообщения").into(), m)), Err((t, x)) => Some((t, if m.is_empty() { vec![x] } else { m })) };
        ok
    }
    fn try_write(&mut self, i: &Interp, mode: Option<&str>) -> Result<(), (String, String)> {
        let title = if mode == Some("Проведение") { t!("Документ не проведён") } else { t!("Не записано") };
        let e = |x: String| (title.to_string(), x);
        let x = |x: Exc| (title.to_string(), x.to_string());
        // a text that means one thing is that thing
        let lost = |c: &[Cell]| c.iter().enumerate().filter_map(|(n, c)| if let Edit::Lost(t) = &c.edit { Some((n, t.clone())) } else { None }).collect::<Vec<_>>();
        let mut all: Vec<(At, usize, String)> = lost(&self.cells).into_iter().map(|(n, t)| (None, n, t)).collect();
        for (t, x) in self.tabs.iter().enumerate() { for (r, c) in x.rows.iter().enumerate() { all.extend(lost(c).into_iter().map(|(n, s)| (Some((t, r)), n, s))) } }
        for (at, n, t) in all {
            let f = match at { None => &self.fields[n], Some((k, _)) => &self.tabs[k].fields[n] };
            let Some(x) = i.meant(&self.wish(i, at, f), &t) else { continue };
            match at { None => &mut self.cells[n], Some((k, r)) => &mut self.tabs[k].rows[r][n] }.edit = Edit::Pick(Some(x));
        }
        let mut bad = vec![];
        let mut head = vec![];
        for (c, f) in self.cells.iter_mut().zip(&self.fields) {
            let no = trouble(&c.edit, f);
            c.bad = no.is_some();
            match (no, value(&c.edit, f)) { (None, Some(v)) => head.push(v), (no, _) => bad.push(format!("«{}»: {}", f.label(), no.unwrap_or_default())) }
        }
        let mut tabs = vec![];
        for t in &mut self.tabs {
            let mut rows = vec![];
            for (n, r) in t.rows.iter_mut().enumerate() {
                // a row where nothing was entered is not a row
                if blank(r) { continue; }
                let mut v = vec![];
                for (c, f) in r.iter_mut().zip(&t.fields) {
                    let no = trouble(&c.edit, f);
                    c.bad = no.is_some();
                    match (no, value(&c.edit, f)) { (None, Some(x)) => v.push(x), (no, _) => bad.push(t!("Строка {n}, «{label}»: {no}", n = n + 1, label = f.label(), no = no.unwrap_or_default())) }
                }
                rows.push(v);
            }
            tabs.push(rows);
        }
        if !bad.is_empty() { return Err(e(bad.join("\n"))); }
        let m = &i.cfg.objects[self.meta];
        let refuse = |n: String| Err(e(t!("Нет права изменять «{n}»", n)));
        // what the form shows for a value as it is now
        let now = |v: &Value, f: &Field| i.get(v, &f.low).map(|v| cell(i, &v, f)).map_err(x);
        for (v, f) in head.into_iter().zip(&self.fields) {
            if i.may(true, self.meta, None, Some(f)) { i.set(&self.obj, &f.low, v).map_err(x)?; } else if !value(&now(&self.obj, f)?.edit, f).is_some_and(|w| w.eq(&v)) { return refuse(f.label()); }
        }
        for (rows, t) in tabs.into_iter().zip(&self.tabs) {
            let set = i.get(&self.obj, &m.tabs[t.index].low).map_err(x)?;
            let tab = &m.tabs[t.index];
            // rows are written anew: with a column that is hidden or not to be changed the section stays as it is
            if tab.fields.iter().filter(|f| f.role != Role::Std).any(|f| f.ty.store || !i.may(false, self.meta, Some(&tab.name), Some(f)) || !i.may(true, self.meta, Some(&tab.name), Some(f))) {
                let mut old = vec![];
                let mut n = 0;
                while let Some(r) = i.nth(&set, n).map_err(x)? { n += 1; let c = t.fields.iter().map(|f| now(&r, f)).collect::<Result<Vec<_>, _>>()?; if !blank(&c) { old.push(c) } }
                let same = old.len() == rows.len() && old.iter().zip(&rows).all(|(o, r)| o.iter().zip(&t.fields).zip(r).all(|((c, f), v)| value(&c.edit, f).is_some_and(|w| w.eq(v))));
                if !same { return refuse(label(&tab.name)); }
                continue;
            }
            i.call_method(&set, "Очистить", vec![]).map_err(x)?;
            for r in rows {
                let n = i.call_method(&set, "Добавить", vec![]).map_err(x)?;
                for (v, f) in r.into_iter().zip(&t.fields) { i.set(&n, &f.low, v).map_err(x)?; }
            }
        }
        // what must be filled is asked for before the thing is written, a document before it is posted
        let doc = m.kind == Kind::Document;
        if !self.folder && m.kind.stored() && (!doc || mode == Some("Проведение")) {
            i.marks.borrow_mut().clear();
            let ok = matches!(i.call_method(&self.obj, "ПроверитьЗаполнение", vec![]).map_err(x)?, Value::Bool(true));
            let said = std::mem::take(&mut *i.messages.borrow_mut());
            let marks = std::mem::take(&mut *i.marks.borrow_mut());
            if !ok {
                for k in marks { if let Some((at, n)) = self.spot(i, &k.field) { let c = match at { None => &mut self.cells[n], Some((t, r)) => &mut self.tabs[t].rows[r][n] }; c.bad = true; self.notes.insert((at, n), k.text); } }
                return Err((title.into(), if said.is_empty() { t!("Проверьте, всё ли заполнено").into() } else { said.join("\n") }))
            }
            // what was said is not lost when nothing stands in the way
            i.messages.borrow_mut().extend(said);
        }
        i.call_method(&self.obj, "Записать", mode.map(|m| Value::Sys("РежимЗаписиДокумента".into(), m.into())).into_iter().chain((mode == Some("Проведение")).then(crate::live::by_date)).collect()).map_err(x)?;
        (self.saved, self.changed, self.posted) = (true, false, match mode { Some("Проведение") => true, Some("ОтменаПроведения") => false, _ => self.posted });
        for k in 0..self.fields.len() { self.cells[k] = cell(i, &i.get(&self.obj, &self.fields[k].low).map_err(x)?, &self.fields[k]); }
        Ok(())
    }
}
fn blank(r: &[Cell]) -> bool { r.iter().all(|c| matches!(&c.edit, Edit::Text(s) if s.trim().is_empty()) || matches!(c.edit, Edit::Pick(None) | Edit::Flag(false))) }
pub fn hint(f: &Field) -> &'static str { if f.ty.date { t!("нужна дата, например 24.12.2026 11:30") } else { t!("нужно число, например 12,5") } }

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Interp {
        let i = Interp::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
        i.call_export("Тест.Начать", vec![]).unwrap();
        i
    }
    fn sale(i: &Interp) -> Form { Form::open(i, i.cfg.objects.iter().position(|o| o.name == "Продажа").unwrap(), None).unwrap() }
    fn fill(i: &Interp, f: &mut Form, n: &str) {
        let k = f.fields.iter().position(|f| f.low == "склад").unwrap();
        f.cells[k].edit = Edit::Pick(choices(i, f.fields[k].ty.refs[0]).unwrap().first().cloned());
        let t = f.tabs[0].fields.iter().position(|f| f.low == "товар").unwrap();
        let q = f.tabs[0].fields.iter().position(|f| f.low == "количество").unwrap();
        let c = choices(i, f.tabs[0].fields[t].ty.refs[0]).unwrap().into_iter().find(|c| c.text == "Кольцо");
        f.tabs[0].rows[0][t].edit = Edit::Pick(c);
        f.tabs[0].rows[0][q].edit = Edit::Text(n.into());
    }
    #[test]
    fn a_refused_sale_is_corrected_in_the_same_form() {
        let i = base();
        let mut f = sale(&i);
        fill(&i, &mut f, "11");
        assert!(!f.write(&i, Some("Проведение")));
        assert_eq!(f.error, Some(("Документ не проведён".into(), vec!["Не хватает: Кольцо, 0,5".into()])));
        assert!(!f.saved);
        fill(&i, &mut f, "2,5");
        assert!(f.write(&i, Some("Проведение")), "{:?}", f.error);
        assert!(f.saved && f.posted);
        let r = query(&i, "ВЫБРАТЬ О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О ГДЕ О.Товар.Наименование = \"Кольцо\"").unwrap();
        assert_eq!(r.rows[0][0].text(), "8");
        assert_eq!(query(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Продажа.Товары КАК П").unwrap().rows[0][0].text(), "1");
    }
    #[test]
    fn a_saved_document_opens_with_its_rows() {
        let i = base();
        let m = i.cfg.objects.iter().position(|o| o.name == "Приход").unwrap();
        let id = list(&i, m).unwrap().ids[0];
        let mut f = Form::open(&i, m, id).unwrap();
        let q = f.tabs[0].fields.iter().position(|f| f.low == "количество").unwrap();
        let shown = |f: &Form| f.tabs[0].rows.iter().map(|r| match &r[q].edit { Edit::Text(t) => t.clone(), x => panic!("{x:?}") }).collect::<Vec<_>>();
        assert_eq!(shown(&f), ["10,5", "0,1", "0,2"]);
        assert!(f.saved && f.posted);
        f.tabs[0].rows[0][q].edit = Edit::Text("12".into());
        assert!(f.write(&i, Some("Проведение")), "{:?}", f.error);
        assert_eq!(shown(&Form::open(&i, m, id).unwrap()), ["12", "0,1", "0,2"]);
    }
    #[test]
    fn wrong_input_is_named_and_kept() {
        let i = base();
        let mut f = sale(&i);
        fill(&i, &mut f, "два");
        assert!(!f.write(&i, None));
        assert_eq!(f.error.clone().unwrap().1, ["Строка 1, «Количество»: нужно число, например 12,5"]);
        assert!(matches!(&f.tabs[0].rows[0].iter().find(|c| c.bad).unwrap().edit, Edit::Text(s) if s == "два"));
    }
    #[test]
    fn labels() { assert_eq!([label("КоличествоТовара"), label("НДС"), label("СуммаНДС")], ["Количество товара", "НДС", "Сумма НДС"]); }
}
