//! Cells copied from a spreadsheet: a text with tabs and lines becomes values of a tabular section. Nothing is guessed: what does not read or means several things stays marked.
use crate::choice::{beyond, Folders, Wish};
use crate::form::{form, What};
use crate::interp::{Interp, Res};
use crate::meta::Field;
use crate::objects::{Named, Obj};
use crate::ui::{asked, masked};
use crate::value::{parse_date, Value};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

type Ref = [u8; 16];

/// Rows and cells of a text from the clipboard. A cell with a line or a tab inside is in quotes there, the quotes of any other are its own.
pub fn grid(t: &str) -> Vec<Vec<String>> {
    let t = t.replace("\r\n", "\n").replace('\r', "\n");
    let (mut rows, mut row, mut rest) = (vec![], vec![], t.as_str());
    loop {
        let (cell, n) = quoted(rest).unwrap_or_else(|| { let n = rest.find(['\t', '\n']).unwrap_or(rest.len()); (rest[..n].to_string(), n) });
        row.push(cell);
        let end = rest[n..].chars().next();
        if end != Some('\t') { rows.push(std::mem::take(&mut row)) }
        if end.is_none() { break }
        rest = &rest[n + 1..];
    }
    // the last line of a copied block ends, too
    while rows.last().is_some_and(|r| r.iter().all(|c| c.trim().is_empty())) { rows.pop(); }
    rows
}
fn quoted(t: &str) -> Option<(String, usize)> {
    let mut c = t.strip_prefix('"')?.char_indices().peekable();
    let (mut out, mut own) = (String::new(), false);
    while let Some((k, x)) = c.next() {
        if x != '"' { own |= matches!(x, '\n' | '\t'); out.push(x); continue }
        if c.peek().is_some_and(|n| n.1 == '"') { c.next(); own = true; out.push('"'); continue }
        let n = k + 2;
        return (own && matches!(t[n..].chars().next(), None | Some('\t' | '\n'))).then_some((out, n))
    }
    None
}
/// Cells as a spreadsheet takes them.
pub fn ungrid(rows: &[Vec<String>]) -> String {
    let cell = |c: &String| if c.contains(['\t', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
    rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
}

/// What is known about a column before its cells are read.
#[derive(Default)]
pub struct Column { /** Things by a text in small letters. */ found: HashMap<String, Vec<(usize, Ref)>>, /** The sign between thousands, when some number of the column shows it. */ group: Option<char>, /** The month is first: some date can not be read otherwise. */ month: bool }

/// `1 234,56`, `1,234.56`, `(12)`, `12 %`, `1 200 ₽`. `group`: the sign that is known to stand between thousands.
fn number(t: &str, group: Option<char>) -> Option<Decimal> {
    const MONEY: [&str; 11] = ["руб.", "руб", "р.", "сум", "so'm", "soʻm", "uzs", "rub", "usd", "eur", "тг"];
    let mut t = t.trim().to_lowercase();
    let less = t.starts_with('(') && t.ends_with(')');
    if less { t = t[1..t.len() - 1].trim().into() }
    let ends = |c: char| matches!(c, '₽' | '$' | '€' | '£' | '₸' | '₴' | '%') || c.is_whitespace();
    t = t.trim_matches(ends).to_string();
    if let Some(x) = MONEY.iter().find_map(|m| t.strip_suffix(m)) { t = x.trim_matches(ends).to_string() }
    let mut t: String = t.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '’')).map(|c| if matches!(c, '−' | '–') { '-' } else { c }).collect();
    let minus = t.starts_with('-');
    if minus || t.starts_with('+') { t.remove(0); }
    if t.is_empty() || !t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',')) || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) { return None }
    let (dots, commas) = (t.matches('.').count(), t.matches(',').count());
    let between = match (dots, commas) {
        (0, 0) => None,
        (1.., 1..) => Some(if t.rfind('.') > t.rfind(',') { ',' } else { '.' }),
        (2.., 0) => Some('.'), (0, 2..) => Some(','),
        (1, 0) => group.filter(|c| *c == '.'), _ => group.filter(|c| *c == ','),
    };
    if let Some(g) = between {
        let whole = t.split(['.', ',']).count() - 1;
        let p: Vec<&str> = t.split(g).collect();
        // `1,23,4` is not a number
        if p[0].is_empty() || p[0].len() > 3 || p[1..].iter().any(|x| x.split(['.', ',']).next().map_or(0, str::len) != 3) || whole < p.len() - 1 { return None }
        t = t.replace(g, "");
    }
    let n: Decimal = t.replace(',', ".").parse().ok()?;
    Some(if less || minus { -n } else { n })
}
/// `25.12.2026`, `25.12.26 9:30`, `2026-12-25T10:00:00`, `12/25/2026` with `month`. A part of a date is not a date here.
fn date(t: &str, month: bool, part: &str) -> Option<i64> {
    let t = t.trim().to_lowercase();
    let t = t.trim_end_matches("г.").trim();
    let clock = |t: &str| -> Option<i64> {
        let (t, noon) = match (t.strip_suffix("am"), t.strip_suffix("pm")) { (Some(x), _) => (x, Some(0)), (_, Some(x)) => (x, Some(12)), _ => (t, None) };
        let p: Vec<i64> = t.trim().split(':').map(|x| x.trim().split('.').next().and_then(|x| x.parse().ok())).collect::<Option<_>>()?;
        let (h, m, s) = match p[..] { [h, m] => (h, m, 0), [h, m, s] => (h, m, s), _ => return None };
        let h = match noon { Some(n) if (1..=12).contains(&h) => h % 12 + n, Some(_) => return None, None => h };
        ((0..24).contains(&h) && (0..60).contains(&m) && (0..60).contains(&s)).then_some(h * 3600 + m * 60 + s)
    };
    if part == "Time" { if let Some(s) = clock(t) { return Some(parse_date("00010101")? + s) } }
    let (day, time) = t.split_once([' ', 't', '\u{a0}']).map_or((t, 0), |(a, b)| (a, if b.trim().is_empty() { 0 } else { clock(b).unwrap_or(-1) }));
    if time < 0 { return None }
    let sign = day.chars().find(|c| matches!(c, '.' | '/' | '-'))?;
    let p: Vec<&str> = day.split(sign).collect();
    let [a, b, c] = p[..] else { return None };
    if !p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) { return None }
    let (y, m, d) = if a.len() == 4 { (a, b, c) } else if month && sign == '/' { (c, a, b) } else { (c, b, a) };
    if !matches!(y.len(), 2 | 4) || m.len() > 2 || d.len() > 2 { return None }
    let d = parse_date(&format!("{}{m:0>2}{d:0>2}", if y.len() == 2 { format!("20{y}") } else { y.into() }))?;
    Some(match part { "Date" => d, "Time" => parse_date("00010101")? + time, _ => d + time })
}

impl Interp {
    /// Looks through the whole column at once: things are asked of the base by hundreds, and one cell may show how the others are written.
    pub fn paste_column(&self, f: &Field, texts: &[&str]) -> Result<Column, String> {
        let mut c = Column::default();
        if f.ty.num.is_some() { c.group = [',', '.'].into_iter().find(|g| { let other = if *g == ',' { '.' } else { ',' }; texts.iter().any(|t| t.matches(*g).count() > 1 || t.find(*g).zip(t.find(other)).is_some_and(|(a, b)| a < b)) }) }
        if f.ty.date { c.month = texts.iter().any(|t| date(t, false, "").is_none() && date(t, true, "").is_some()) }
        let mut low: Vec<String> = texts.iter().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        low.sort();
        low.dedup();
        for m in &f.ty.refs { self.known(*m, &low, texts, &mut c.found)? }
        Ok(c)
    }
    /// Things whose name, code, number or article is just one of these texts.
    fn known(&self, m: usize, low: &[String], texts: &[&str], found: &mut HashMap<String, Vec<(usize, Ref)>>) -> Result<(), String> {
        let o = &self.cfg.objects[m];
        let put = |found: &mut HashMap<String, Vec<(usize, Ref)>>, t: &str, id: Ref| { let v = found.entry(t.to_string()).or_default(); if !v.contains(&(m, id)) { v.push((m, id)) } };
        if o.kind.listed() {
            for t in low { for v in o.values.iter().filter(|v| v.0.to_lowercase() == *t || v.1.to_lowercase() == *t) { put(found, t, v.2) } }
            return Ok(())
        }
        if !o.kind.stored() { return Ok(()) }
        let by: Vec<&Field> = o.fields.iter().filter(|f| f.ty.str.is_some() && !f.ty.store && (matches!(f.low.as_str(), "наименование" | "код" | "номер") || f.low.starts_with("артикул") || f.low.starts_with("article") || o.by_text.contains(&f.low)) && self.may(false, m, None, Some(f))).collect();
        if by.is_empty() { return Ok(()) }
        // «Заказ 000012 от 01.12.2026» is found by its number, then compared as a whole
        let mut whole: HashMap<String, Vec<String>> = HashMap::new();
        if o.kind.numbered() { for t in low { if let Some(n) = Some(crate::langs::undated(t)).filter(|name| name.len() < t.len()).and_then(|name| name.split_whitespace().last()) { whole.entry(n.into()).or_default().push(t.clone()) } } }
        // as they are typed: the base may tell capitals from small letters
        let first = |t: &String| { let mut c = t.chars(); c.next().map(|x| x.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() };
        let mut ask: Vec<String> = texts.iter().map(|t| t.trim().to_string()).chain(low.iter().cloned()).chain(low.iter().map(first)).chain(low.iter().map(|t| t.to_uppercase())).chain(whole.keys().map(|n| n.to_uppercase())).filter(|t| !t.is_empty()).collect();
        ask.sort();
        ask.dedup();
        let has = |n: &str| o.fields.iter().any(|f| f.low == n);
        let cols: String = by.iter().map(|f| format!(", Т.{}", f.name)).collect();
        let cond: Vec<String> = by.iter().map(|f| format!("Т.{} В (&Тексты)", f.name)).collect();
        let mark = if has("пометкаудаления") { " И НЕ Т.ПометкаУдаления" } else { "" };
        let want: std::collections::HashSet<&str> = low.iter().map(String::as_str).collect();
        for part in ask.chunks(400) {
            let list = Value::obj(Obj::Array(RefCell::new(part.iter().map(|t| Value::str(t)).collect())));
            let r = asked(self, &format!("ВЫБРАТЬ Т.Ссылка{cols} ИЗ {}.{} КАК Т ГДЕ ({}){mark}", o.kind.ru(), o.name, cond.join(" ИЛИ ")), vec![Named { name: "Тексты".into(), low: "тексты".into(), value: list }])?;
            for x in &r.rows {
                let Value::Ref(_, id) = &x[0] else { continue };
                for v in &x[1..] {
                    let t = v.text().trim().to_lowercase();
                    if want.contains(t.as_str()) { put(found, &t, *id) }
                    for full in whole.get(&t).into_iter().flatten() { if self.text(&x[0]).is_ok_and(|s| s.to_lowercase() == *full) { put(found, full, *id) } }
                }
            }
        }
        Ok(())
    }
    /// The value of a cell for a field, or why there is none.
    pub fn paste_cell(&self, c: &Column, f: &Field, text: &str, wish: &dyn Fn() -> Wish) -> Result<Value, String> {
        let t = text.trim();
        if t.is_empty() { return Ok(crate::db::default(&f.ty)) }
        let mut why = String::new();
        if !f.ty.refs.is_empty() {
            let all = c.found.get(&t.to_lowercase()).cloned().unwrap_or_default();
            let w = wish();
            let suits = |x: &&(usize, Ref)| {
                let v = Value::Ref(x.0, x.1);
                let folder = w.folders != Folders::Both && self.cfg.objects[x.0].field("этогруппа").is_some() && matches!(self.freely(|| self.get(&v, "этогруппа")), Ok(Value::Bool(b)) if b != (w.folders == Folders::Folders));
                !folder && self.suits(&w, &v)
            };
            match all.iter().filter(suits).collect::<Vec<_>>()[..] {
                [x] => return Ok(Value::Ref(x.0, x.1)),
                [] => why = if all.is_empty() { t!("«{t}» не найдено", t) } else { t!("«{t}» здесь не подходит", t) },
                ref many => return Err(t!("«{t}»: найдено {x}, выберите одно", t, x = many.len())),
            }
        }
        if f.ty.boolean { match t.to_lowercase().as_str() { "да" | "истина" | "true" | "yes" | "ha" | "1" | "+" | "v" | "x" | "х" | "✓" => return Ok(Value::Bool(true)), "нет" | "ложь" | "false" | "no" | "yo'q" | "yöq" | "0" | "-" => return Ok(Value::Bool(false)), _ => why = t!("нужно Да или Нет").into() } }
        if f.ty.num.is_some() { match number(t, c.group) { Some(n) => { let v = Value::Num(n); return match beyond(f, &v) { Some(x) => Err(x), None => Ok(v) } } None => why = t!("«{t}» не число", t) } }
        if f.ty.date { match date(t, c.month, f.rule.as_ref().map_or("", |r| &r.part)) { Some(d) => return Ok(Value::Date(d)), None => why = t!("«{t}» не дата", t) } }
        if let Some(n) = f.ty.str {
            let mask = f.rule.as_ref().map_or("", |r| &r.mask);
            let mut s = if f.rule.as_ref().is_some_and(|r| r.multi == Some(true)) { t.to_string() } else { t.replace(['\n', '\t'], " ") };
            if !mask.is_empty() { let count = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count(); let m = masked(mask, &s); if count(&m) < count(&s) { return Err(t!("«{t}» не подходит под вид {mask}", t, mask)) } s = m }
            if n > 0 && s.chars().count() > n as usize { return Err(t!("длиннее {n} знаков", n)) }
            return Ok(Value::str(&s))
        }
        Err(if why.is_empty() { t!("«{t}» сюда не вставить", t) } else { why })
    }
}

/// A table as it was: a way back after a paste.
pub struct Before { table: Rc<Obj>, rows: Vec<(Rc<Obj>, Vec<Value>)>, head: Option<(Rc<Obj>, Vec<Value>)>, dirty: bool, row: Option<usize> }
/// A cell that was not taken: the element, the row, its text and the reason.
pub struct Bad { pub item: usize, pub row: usize, pub text: String, pub why: String }
/// Cells that go into a table little by little: the window stays alive.
pub struct Job {
    form: Rc<Obj>, pub table: usize, cols: Vec<(usize, Field, Column)>, rows: Vec<Vec<String>>, from: usize,
    /// How many rows are done; `added`: how many of them are new.
    pub at: usize, pub added: usize, pub bad: Vec<Bad>, before: Before,
    /// Columns that have found no place on the right, and rows that may not be added.
    pub spare: usize, pub left: usize,
}
impl Job {
    pub fn len(&self) -> usize { self.rows.len() }
    pub fn is_empty(&self) -> bool { self.rows.is_empty() }
    pub fn first(&self) -> usize { self.from }
    pub fn into_before(self) -> Before { self.before }
}
impl Interp {
    fn cells_of(r: &Rc<Obj>) -> Option<Vec<Value>> { match &**r { Obj::Record(x) => Some(x.fields.borrow().clone()), Obj::Row(_, x) => Some(x.borrow().clone()), _ => None } }
    pub fn before(&self, o: &Rc<Obj>, t: usize) -> Res<Before> {
        let p = form(o).items.borrow()[t].path.clone();
        let Value::Obj(table) = self.path_value(o, &p)? else { return Err(t!("Сюда вставить нельзя").into()) };
        let mut rows = vec![];
        while let Some(Value::Obj(r)) = self.nth(&Value::Obj(table.clone()), rows.len())? { let Some(c) = Self::cells_of(&r) else { break }; rows.push((r, c)) }
        let head = match self.main_value(o) { Ok(Value::Obj(x)) => { let v = if let Obj::Data(d) = &*x { Some(d.fields.borrow().clone()) } else { None }; v.map(|v| (x, v)) } _ => None };
        Ok(Before { table, rows, head, dirty: form(o).dirty.get(), row: form(o).items.borrow()[t].row })
    }
    /// Puts everything back as it was.
    pub fn put_back(&self, o: &Rc<Obj>, t: usize, b: Before) -> Res<()> {
        for (r, v) in &b.rows { match &**r { Obj::Record(x) => *x.fields.borrow_mut() = v.clone(), Obj::Row(h, x) => *x.change(h) = v.clone(), _ => {} } }
        self.rows_as(&b.table, |rows| *rows = b.rows.iter().map(|r| r.0.clone()).collect())?;
        if let Some((x, v)) = b.head { if let Obj::Data(d) = &*x { *d.fields.borrow_mut() = v } }
        { let i = &mut form(o).items.borrow_mut()[t]; i.row = b.row; i.picks.clear(); }
        // totals of the module are counted again
        self.fire(o, t, "onchange", vec![Self::item_value(o, t)])?;
        form(o).dirty.set(b.dirty);
        Ok(())
    }
    /// Begins to put cells into a table from this element to the right and from this row down. Columns nobody can change are passed over. `None`: there is nothing to put or no place for it.
    pub fn paste(&self, o: &Rc<Obj>, t: usize, item: Option<usize>, row: usize, mut rows: Vec<Vec<String>>) -> Res<Option<Job>> {
        let all: Vec<usize> = self.columns_of(o, t).into_iter().filter(|k| self.editable(o, *k) && matches!(form(o).items.borrow()[*k].what, What::Input | What::Check | What::Radio)).collect();
        let from = item.and_then(|k| all.iter().position(|x| *x == k)).unwrap_or(0);
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
        let to: Vec<usize> = all.into_iter().skip(from).take(wide).collect();
        if to.is_empty() || rows.is_empty() || self.is_list(o, t) { return Ok(None) }
        // the headings of the columns may have been copied with them
        let same = |r: &Vec<String>| r.len() >= to.len() && to.iter().zip(r).all(|(k, c)| c.trim().to_lowercase() == self.title_of(o, *k).to_lowercase());
        if rows.len() > 1 && same(&rows[0]) { rows.remove(0); }
        let before = self.before(o, t)?;
        let mut cols = vec![];
        for (n, k) in to.iter().enumerate() {
            let Some((f, _)) = self.item_field(o, *k) else { return Ok(None) };
            let mut texts: Vec<&str> = rows.iter().filter_map(|r| r.get(n)).map(String::as_str).collect();
            texts.sort_unstable();
            texts.dedup();
            let c = self.paste_column(&f, &texts)?;
            cols.push((*k, f, c));
        }
        let have = self.count_rows(o, t)?;
        let from = row.min(have);
        let mut left = 0;
        if !self.allows(o, t, "add") { left = rows.len().saturating_sub(have - from); rows.truncate(have - from) }
        Ok(Some(Job { form: o.clone(), table: t, spare: wide - to.len(), cols, rows, from, at: 0, added: 0, bad: vec![], before, left }))
    }
    /// Puts more rows, no longer than this; true: all are there. Events run as when a person types.
    pub fn paste_more(&self, j: &mut Job, most: Duration) -> Res<bool> {
        let (since, o, t) = (Instant::now(), j.form.clone(), j.table);
        while j.at < j.rows.len() {
            if since.elapsed() >= most { return Ok(false) }
            let row = j.from + j.at;
            if row >= self.count_rows(&o, t)? { if !self.add_row(&o, t, false)? { j.left = j.rows.len() - j.at; j.rows.truncate(j.at); return Ok(true) } j.added += 1 }
            for (n, (k, f, c)) in j.cols.iter().enumerate() {
                let Some(text) = j.rows[j.at].get(n) else { break };
                match self.paste_cell(c, f, text, &|| self.item_wish(&o, *k, Some(row), f)) {
                    Ok(v) => if !self.show_value(&o, *k, Some(row))?.eq(&v) { self.enter(&o, *k, Some(row), v)?; self.item_relink(&o, *k, Some(row)); },
                    Err(why) => j.bad.push(Bad { item: *k, row, text: text.trim().into(), why }),
                }
            }
            self.end_row(&o, t)?;
            j.at += 1;
        }
        Ok(true)
    }
}
/// What has come of a paste, in one message.
pub fn told(rows: usize, bad: &[(String, String)], spare: usize, left: usize) -> String {
    let mut t = t!("Вставлено строк: {n}", n = rows);
    if left > 0 { t += &t!(". Не вошло строк: {n}, добавлять их здесь нельзя", n = left) }
    if spare > 0 { t += &t!(". Лишних колонок справа: {n}", n = spare) }
    if !bad.is_empty() {
        const SEEN: usize = 5;
        t += &t!(". Не принято ячеек: {n}, они отмечены", n = bad.len());
        for (at, why) in bad.iter().take(SEEN) { t += &format!("\n{at}: {why}") }
        if bad.len() > SEEN { t += &(String::from("\n") + &t!("и ещё {n}", n = bad.len() - SEEN)) }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_of_a_spreadsheet_is_cells() {
        let g = |t: &str| grid(t).iter().map(|r| r.join("|")).collect::<Vec<_>>();
        assert_eq!(g("a\tb\r\nc\td\r\n"), ["a|b", "c|d"]);
        assert_eq!(g("ООО \"Сад\"\t\"Сад\"\n\"две\nстроки\"\t\"с \"\"кавычками\"\"\""), ["ООО \"Сад\"|\"Сад\"", "две\nстроки|с \"кавычками\""]);
        assert_eq!(g("a\t\t\n\n\tb"), ["a||", "", "|b"]);
        assert!(g("").is_empty() && g("\r\n").is_empty());
        let rows = vec![vec!["а\nб".to_string(), "\"в\"".into()], vec!["г".into(), String::new()]];
        assert_eq!(grid(&ungrid(&rows)), rows);
    }
    #[test]
    fn numbers_and_dates_of_other_countries() {
        let n = |t: &str, g| number(t, g).map(|n| n.normalize().to_string());
        for (t, r) in [("1 234,56", "1234.56"), ("1\u{a0}234,5", "1234.5"), ("1,234.56", "1234.56"), ("1.234,56", "1234.56"), ("1,234,567", "1234567"), ("(12)", "-12"), ("−3", "-3"), ("12 %", "12"), ("1 200 ₽", "1200"), ("$1,200.50", "1200.5"), ("15 000 сум", "15000"), ("1.500", "1.5"), (".5", "0.5")] { assert_eq!(n(t, None).as_deref(), Some(r), "{t}") }
        assert_eq!(n("1,234", Some(',')).as_deref(), Some("1234"));
        for t in ["", "abc", "1,23,4", "1.2.3", "1,2E+05", "12 шт", "1-2", "-"] { assert_eq!(n(t, None), None, "{t}") }
        let d = |t: &str, m, p| date(t, m, p).map(|d| crate::value::date_text(d, "yyyy-MM-dd HH:mm:ss"));
        for (t, r) in [("25.12.2026", "2026-12-25 00:00:00"), ("1.2.26 9:30", "2026-02-01 09:30:00"), ("2026-12-25T10:20:30", "2026-12-25 10:20:30"), ("25/12/2026 1:05:00 PM", "2026-12-25 13:05:00"), ("25.12.2026 г.", "2026-12-25 00:00:00")] { assert_eq!(d(t, false, "").as_deref(), Some(r), "{t}") }
        assert_eq!(d("12/25/2026", true, "").as_deref(), Some("2026-12-25 00:00:00"));
        assert_eq!(d("25.12.2026 9:30", false, "Date").as_deref(), Some("2026-12-25 00:00:00"));
        assert_eq!(d("9:30", false, "Time").as_deref(), Some("0001-01-01 09:30:00"));
        for t in ["25", "25.12", "31.02.2026", "12/25/2026", "45000", "сегодня", "25.12.2026 25:00"] { assert_eq!(d(t, false, ""), None, "{t}") }
    }
}
