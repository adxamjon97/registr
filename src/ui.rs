//! What every window needs whatever draws it: sections, lists, and the state of a form apart from its object.
use crate::interp::{Exc, Interp};
use crate::meta::{Config, Field, Kind, Role};
use crate::objects::{Named, Obj, Rows};
use crate::value::{date_text, parse_date, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How many rows a list shows.
pub const LIMIT: usize = 200;

pub fn query(i: &Interp, t: &str) -> Result<Rows, String> { asked(i, t, vec![]) }
fn asked(i: &Interp, t: &str, p: Vec<Named>) -> Result<Rows, String> {
    // a list shows what may be seen, and does not refuse because of the rest
    let mut r = i.leniently(|| i.query(t, &Rc::new(Obj::Struct(RefCell::new(p))))).map_err(|x| x.to_string())?;
    r.pop().ok_or_else(|| "пустой запрос".into())
}
/// A list or a balance as text. `head`: a title and whether the column is of numbers. `cut`: there are more rows.
#[derive(Default)]
pub struct Table { pub title: String, pub head: Vec<(String, bool)>, pub rows: Vec<Vec<String>>, pub ids: Vec<Option<[u8; 16]>>, pub sel: usize, pub cut: bool, /** Marked for deletion. */ pub marked: Vec<bool> }
pub fn title(i: &Interp, m: usize) -> String { let o = &i.cfg.objects[m]; if o.synonym.is_empty() { label(&o.name) } else { o.synonym.clone() } }
pub fn show(i: &Interp, v: &Value) -> String { match v { Value::Date(0) => String::new(), Value::Date(d) => date_text(*d, "dd.MM.yyyy HH:mm"), v => i.text(v).unwrap_or_default() } }
/// The same for a value of a field: money is aligned by its hundredths. More digits after the comma are shown only when they
/// are there: `10,000` pieces are read as ten thousand.
pub fn show_field(i: &Interp, v: &Value, ty: &crate::meta::Ty) -> String { match v { Value::Num(_) => hundredths(v.text(), ty), v => show(i, v) } }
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
            if o.kind == Kind::Enum { any.extend(o.values.iter().filter(|v| (if v.1.is_empty() { &v.0 } else { &v.1 }).to_lowercase().contains(&low)).map(|v| format!("{x} = ЗНАЧЕНИЕ(Перечисление.{}.{})", o.name, v.0))) }
            else if let Some(f) = ["наименование", "номер", "код"].iter().find_map(|n| o.fields.iter().find(|f| f.low == **n)).filter(|f| f.ty.str.is_some()) { any.push(like(&format!("{x}.{}", f.name))) }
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
    if doc { head.push(("Состояние".into(), false)); }
    let cut = r.rows.len() > LIMIT;
    let rows = r.rows.iter().take(LIMIT);
    Ok(Table {
        title: title(i, m), head, sel: 0, cut,
        marked: rows.clone().map(|r| mark && matches!(r.last(), Some(Value::Bool(true)))).collect(),
        ids: rows.clone().map(|r| if let Value::Ref(_, id) = &r[0] { Some(*id) } else { None }).collect(),
        rows: rows.map(|r| r[1..r.len() - mark as usize].iter().enumerate().map(|(k, v)| match v { Value::Bool(b) if doc && k == f.len() => if *b { "Проведён" } else { "Записан" }.into(), v => f.get(k).map_or_else(|| show(i, v), |f| show_field(i, v, &f.ty)) }).collect()).collect(),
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
    let mut rows: Vec<Vec<String>> = r.rows.iter().map(|x| x.iter().zip(&r.cols).map(|(v, t)| show_field(i, v, &t.1)).collect()).collect();
    rows.sort();
    Ok(Table { title: format!("{}: остатки", title(i, m)), head: f.iter().map(|f| (label(&f.1), f.2)).collect(), ids: vec![None; rows.len()], marked: vec![false; rows.len()], rows, sel: usize::MAX, cut: false })
}

/// Sections of the program: a heading and its metadata objects, those that the user may see.
pub fn sections(i: &Interp) -> Vec<(&'static str, Vec<usize>)> {
    let of = |k: Kind| i.cfg.objects.iter().enumerate().filter(move |(n, o)| o.kind == k && (k != Kind::Accum || o.balance) && i.can("view", *n) && i.can(if matches!(k, Kind::Report | Kind::Processor) { "use" } else { "read" }, *n)).map(|x| x.0);
    [("Документы", of(Kind::Document).collect()), ("Справочники", of(Kind::Catalog).collect()), ("Остатки", of(Kind::Accum).chain(of(Kind::Ledger)).collect::<Vec<_>>()),
        // these have nothing to show without a form of the configuration
        ("Журналы", of(Kind::Journal).filter(|m| !i.cfg.objects[*m].forms[1].is_empty()).collect()), ("Отчёты", of(Kind::Report).filter(|m| i.cfg.objects[*m].schema || !i.cfg.objects[*m].forms[0].is_empty()).collect()), ("Обработки", of(Kind::Processor).filter(|m| !i.cfg.objects[*m].forms[0].is_empty()).collect()), ("Константы", of(Kind::Constant).collect())].into_iter().filter(|s| !s.1.is_empty()).collect()
}

/// One item of a drop-down list: a catalog item or a value of an enumeration.
#[derive(Clone, Debug)]
pub struct Choice { pub meta: usize, pub id: [u8; 16], pub text: String }
impl PartialEq for Choice { fn eq(&self, o: &Self) -> bool { (self.meta, self.id) == (o.meta, o.id) } }
impl std::fmt::Display for Choice { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.text) } }

#[derive(Clone, Debug)]
pub enum Edit { Text(String), Flag(bool), Pick(Option<Choice>) }
#[derive(Clone)]
pub struct Cell { pub edit: Edit, pub bad: bool }
pub struct Tab { pub index: usize, pub fields: Vec<Field>, pub rows: Vec<Vec<Cell>> }
pub struct Form {
    obj: Value,
    pub meta: usize, pub saved: bool, pub posted: bool, pub changed: bool,
    pub fields: Vec<Field>, pub cells: Vec<Cell>, pub tabs: Vec<Tab>,
    /// What went wrong: a title and the messages.
    pub error: Option<(String, Vec<String>)>,
    pub choices: HashMap<usize, Vec<Choice>>,
}

/// Fields a person fills in.
pub fn visible(f: &Field) -> bool { !f.ty.store && (f.role != Role::Std || matches!(f.low.as_str(), "номер" | "дата" | "код" | "наименование")) }
/// `КоличествоТовара` as a label: «Количество товара».
pub fn label(name: &str) -> String {
    let mut o = String::new();
    let c: Vec<char> = name.chars().collect();
    for (i, x) in c.iter().enumerate() {
        let next = c.get(i + 1).is_some_and(|n| n.is_lowercase());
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
    if o.kind == Kind::Enum { return Ok(o.values.iter().map(|v| Choice { meta: m, id: v.2, text: if v.1.is_empty() { v.0.clone() } else { v.1.clone() } }).collect()); }
    let (cond, p) = if find.trim().is_empty() { (String::new(), vec![]) } else {
        let (c, p) = sought(&i.cfg, o.fields.iter().filter(|f| matches!(f.low.as_str(), "наименование" | "код" | "номер") && f.ty.str.is_some()).map(|f| (format!("Т.{}", f.name), &f.ty)), find);
        (format!(" ГДЕ {c}"), p)
    };
    let r = asked(i, &format!("ВЫБРАТЬ ПЕРВЫЕ {CHOICES} Т.Ссылка КАК С ИЗ {}.{} КАК Т{cond} УПОРЯДОЧИТЬ ПО {}", o.kind.ru(), o.name, if o.kind == Kind::Catalog { "Т.Наименование" } else { "Т.Дата УБЫВ" }), p)?;
    r.rows.iter().filter_map(|r| if let Value::Ref(m, id) = &r[0] { Some((*m, *id)) } else { None })
        .map(|(meta, id)| Ok(Choice { meta, id, text: i.text(&Value::Ref(meta, id)).map_err(|x| x.to_string())? })).collect()
}
pub fn cell(i: &Interp, v: &Value, f: &Field) -> Cell {
    let edit = match v {
        Value::Bool(b) => Edit::Flag(*b),
        Value::Date(0) => Edit::Text(String::new()),
        Value::Date(d) => Edit::Text(date_text(*d, "dd.MM.yyyy HH:mm")),
        Value::Ref(_, id) if *id == [0; 16] => Edit::Pick(None),
        Value::Ref(m, id) => Edit::Pick(Some(Choice { meta: *m, id: *id, text: i.text(v).unwrap_or_default() })),
        _ if !f.ty.refs.is_empty() => Edit::Pick(None),
        Value::Num(n) if n.is_zero() => Edit::Text(String::new()),
        v => Edit::Text(show_field(i, v, &f.ty)),
    };
    Cell { edit, bad: false }
}
/// `24.12.2026 11:30` as a person types it.
fn typed_date(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.split(['.', ' ', ':']).filter(|s| !s.is_empty()).collect();
    if !(3..=6).contains(&p.len()) || p[2].len() != 4 { return None; }
    let g = |i: usize| p.get(i).map_or("00".into(), |s| format!("{s:0>2}"));
    parse_date(&format!("{}{}{}{}{}{}", p[2], g(1), g(0), g(3), g(4), g(5)))
}
/// What was typed as a value; `None`: it does not read as this type.
pub fn value(c: &Edit, f: &Field) -> Option<Value> {
    Some(match c {
        Edit::Flag(b) => Value::Bool(*b),
        Edit::Pick(Some(c)) => Value::Ref(c.meta, c.id),
        Edit::Pick(None) => match f.ty.refs[..] { [m] => Value::Ref(m, [0; 16]), _ => Value::Undefined },
        Edit::Text(s) if f.ty.num.is_some() => {
            let s: String = s.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect();
            if s.is_empty() { Value::int(0) } else { Value::Num(s.parse().ok()?) }
        }
        Edit::Text(s) if f.ty.date => {
            if s.trim().is_empty() { return Some(Value::Date(0)); }
            Value::Date(typed_date(s)?)
        }
        Edit::Text(s) => Value::str(s),
    })
}

impl Form {
    pub fn open(i: &Interp, meta: usize, id: Option<[u8; 16]>) -> Result<Form, String> {
        let m = &i.cfg.objects[meta];
        let e = |x: Exc| x.to_string();
        let obj = match id { Some(id) => i.call_method(&Value::Ref(meta, id), "ПолучитьОбъект", vec![]).map_err(e)?, None => i.create_object(meta).map_err(e)? };
        if matches!(obj, Value::Undefined) { return Err("Объект удалён другим пользователем".into()); }
        if id.is_none() && m.kind == Kind::Document { i.set(&obj, "дата", Value::Date(crate::value::now())).map_err(e)?; }
        let read = |v: &Value, f: &[Field]| f.iter().map(|f| Ok(cell(i, &i.get(v, &f.low).map_err(e)?, f))).collect::<Result<Vec<_>, String>>();
        let mut fields: Vec<Field> = m.fields.iter().filter(|f| visible(f) && i.may(false, meta, None, Some(f))).cloned().collect();
        // a constant is one value, there is always one
        let one = m.kind == Kind::Constant;
        if one { for f in &mut fields { f.title = title(i, meta) } }
        let mut lists = HashMap::new();
        let mut tabs = vec![];
        for (index, t) in m.tabs.iter().enumerate().filter(|t| i.may(false, meta, Some(&t.1.name), None)) {
            let f: Vec<Field> = t.fields.iter().filter(|f| f.role != Role::Std && !f.ty.store && i.may(false, meta, Some(&t.name), Some(f))).cloned().collect();
            let set = i.get(&obj, &t.low).map_err(e)?;
            let n = match i.call_method(&set, "Количество", vec![]).map_err(e)? { Value::Num(n) => u32::try_from(n).unwrap_or(0), _ => 0 };
            let rows = (0..n).map(|k| read(&i.call_method(&set, "Получить", vec![Value::int(k.into())]).map_err(e)?, &f)).collect::<Result<Vec<_>, String>>()?;
            tabs.push(Tab { index, fields: f, rows });
        }
        for m in fields.iter().chain(tabs.iter().flat_map(|t| &t.fields)).flat_map(|f| &f.ty.refs) { if !lists.contains_key(m) { lists.insert(*m, choices(i, *m)?); } }
        let posted = m.kind == Kind::Document && matches!(i.get(&obj, "проведен").map_err(e)?, Value::Bool(true));
        let mut f = Form { meta, saved: id.is_some() || one, posted, changed: false, cells: read(&obj, &fields)?, fields, tabs, error: None, choices: lists, obj };
        i.remember(&f.obj);
        if id.is_none() { for t in 0..f.tabs.len() { f.add_row(t); } }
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
    pub fn add_row(&mut self, t: usize) {
        let t = &mut self.tabs[t];
        t.rows.push(t.fields.iter().map(|f| Cell { edit: if f.ty.boolean { Edit::Flag(false) } else if !f.ty.refs.is_empty() { Edit::Pick(None) } else { Edit::Text(String::new()) }, bad: false }).collect());
    }
    pub fn options(&self, f: &Field) -> Vec<Choice> { f.ty.refs.iter().filter_map(|m| self.choices.get(m)).flatten().cloned().collect() }
    /// Writes the form into the object and the object into the database. `mode`: of a document.
    pub fn write(&mut self, i: &Interp, mode: Option<&str>) -> bool {
        let r = self.try_write(i, mode);
        let m: Vec<String> = i.messages.borrow_mut().drain(..).collect();
        let ok = r.is_ok();
        self.error = match r { Ok(()) if m.is_empty() => None, Ok(()) => Some(("Записано, есть сообщения".into(), m)), Err((t, x)) => Some((t, if m.is_empty() { vec![x] } else { m })) };
        ok
    }
    fn try_write(&mut self, i: &Interp, mode: Option<&str>) -> Result<(), (String, String)> {
        let title = if mode == Some("Проведение") { "Документ не проведён" } else { "Не записано" };
        let e = |x: String| (title.to_string(), x);
        let x = |x: Exc| (title.to_string(), x.to_string());
        let mut bad = vec![];
        let mut head = vec![];
        for (c, f) in self.cells.iter_mut().zip(&self.fields) {
            let v = value(&c.edit, f);
            c.bad = v.is_none();
            match v { Some(v) => head.push(v), None => bad.push(format!("«{}»: {}", f.label(), hint(f))) }
        }
        let mut tabs = vec![];
        for t in &mut self.tabs {
            let mut rows = vec![];
            for (n, r) in t.rows.iter_mut().enumerate() {
                // a row where nothing was entered is not a row
                if blank(r) { continue; }
                let mut v = vec![];
                for (c, f) in r.iter_mut().zip(&t.fields) {
                    let x = value(&c.edit, f);
                    c.bad = x.is_none();
                    match x { Some(x) => v.push(x), None => bad.push(format!("Строка {}, «{}»: {}", n + 1, f.label(), hint(f))) }
                }
                rows.push(v);
            }
            tabs.push(rows);
        }
        if !bad.is_empty() { return Err(e(bad.join("\n"))); }
        let m = &i.cfg.objects[self.meta];
        let refuse = |n: String| Err(e(format!("Нет права изменять «{n}»")));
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
        i.call_method(&self.obj, "Записать", mode.map(|m| Value::Sys("РежимЗаписиДокумента".into(), m.into())).into_iter().collect()).map_err(x)?;
        (self.saved, self.changed, self.posted) = (true, false, self.posted || mode == Some("Проведение"));
        for k in 0..self.fields.len() { self.cells[k] = cell(i, &i.get(&self.obj, &self.fields[k].low).map_err(x)?, &self.fields[k]); }
        Ok(())
    }
}
fn blank(r: &[Cell]) -> bool { r.iter().all(|c| matches!(&c.edit, Edit::Text(s) if s.trim().is_empty()) || matches!(c.edit, Edit::Pick(None) | Edit::Flag(false))) }
pub fn hint(f: &Field) -> &'static str { if f.ty.date { "нужна дата, например 24.12.2026 11:30" } else { "нужно число, например 12,5" } }

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Interp {
        let i = Interp::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
        i.call_export("Тест.Начать", vec![]).unwrap();
        i
    }
    fn sale(i: &Interp) -> Form { Form::open(i, i.cfg.objects.iter().position(|o| o.name == "Продажа").unwrap(), None).unwrap() }
    fn fill(f: &mut Form, n: &str) {
        let k = f.fields.iter().position(|f| f.low == "склад").unwrap();
        f.cells[k].edit = Edit::Pick(f.options(&f.fields[k]).first().cloned());
        let t = f.tabs[0].fields.iter().position(|f| f.low == "товар").unwrap();
        let q = f.tabs[0].fields.iter().position(|f| f.low == "количество").unwrap();
        let c = f.options(&f.tabs[0].fields[t]).into_iter().find(|c| c.text == "Кольцо");
        f.tabs[0].rows[0][t].edit = Edit::Pick(c);
        f.tabs[0].rows[0][q].edit = Edit::Text(n.into());
    }
    #[test]
    fn a_refused_sale_is_corrected_in_the_same_form() {
        let i = base();
        let mut f = sale(&i);
        fill(&mut f, "11");
        assert!(!f.write(&i, Some("Проведение")));
        assert_eq!(f.error, Some(("Документ не проведён".into(), vec!["Не хватает: Кольцо, 0,5".into()])));
        assert!(!f.saved);
        fill(&mut f, "2,5");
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
        fill(&mut f, "два");
        assert!(!f.write(&i, None));
        assert_eq!(f.error.clone().unwrap().1, ["Строка 1, «Количество»: нужно число, например 12,5"]);
        assert!(matches!(&f.tabs[0].rows[0].iter().find(|c| c.bad).unwrap().edit, Edit::Text(s) if s == "два"));
    }
    #[test]
    fn labels() { assert_eq!([label("КоличествоТовара"), label("НДС"), label("СуммаНДС")], ["Количество товара", "НДС", "Сумма НДС"]); }
}
