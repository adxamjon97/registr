//! A report as a person works with it: a variant, a period, a few filters, groups and fields that are switched on and off.
//! `Setup` holds only what the person chose. It goes to the thread that composes reports and to a file; the settings of the schema are made of it.
use crate::builtins::enum_value;
use crate::db;
use crate::dcs::{Part, copy, new_period, part_of, sys};
use crate::interp::{Interp, Res};
use crate::meta::{Config, Ty};
use crate::objects::Obj;
use crate::sheet::{Cell, Data, Row, Style, sheet};
use crate::ui::label;
use crate::tr;
use crate::value::{self, DAY, Value};
use rust_decimal::Decimal;
use std::collections::HashMap;
use std::rc::Rc;
use crate::users::Login;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// A value that may go to another thread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Plain { #[default] None, Text(String), Num(Decimal), Date(i64), Flag(bool), Ref(usize, [u8; 16]), Sys(String, String) }
impl Plain {
    /// `None` for objects: they are not kept.
    pub fn of(v: &Value) -> Plain {
        match v {
            Value::Str(s) => Plain::Text(s.to_string()), Value::Num(n) => Plain::Num(*n), Value::Date(d) => Plain::Date(*d), Value::Bool(b) => Plain::Flag(*b),
            Value::Ref(m, id) => Plain::Ref(*m, *id), Value::Sys(e, v) => Plain::Sys(e.to_string(), v.to_string()), _ => Plain::None,
        }
    }
    pub fn value(&self) -> Value {
        match self {
            Plain::None => Value::Undefined, Plain::Text(s) => Value::str(s), Plain::Num(n) => Value::Num(*n), Plain::Date(d) => Value::Date(*d), Plain::Flag(b) => Value::Bool(*b),
            Plain::Ref(m, id) => Value::Ref(*m, *id), Plain::Sys(e, v) => Value::Sys(e.as_str().into(), v.as_str().into()),
        }
    }
    pub fn empty(&self) -> bool { match self { Plain::None | Plain::Date(0) => true, Plain::Text(s) => s.trim().is_empty(), Plain::Ref(_, id) => *id == [0; 16], _ => false } }
    pub(crate) fn word(&self, cfg: &Config) -> String {
        match self {
            Plain::None => String::new(), Plain::Text(s) => format!("s{s}"), Plain::Num(n) => format!("n{n}"), Plain::Date(d) => format!("d{d}"), Plain::Flag(b) => format!("b{}", *b as u8),
            Plain::Ref(m, id) => format!("r{}.{}.{}", cfg.objects[*m].kind.ru(), cfg.objects[*m].name, id.iter().map(|b| format!("{b:02x}")).collect::<String>()), Plain::Sys(e, v) => format!("e{e}.{v}"),
        }
    }
    pub(crate) fn read(t: &str, cfg: &Config) -> Option<Plain> {
        let Some(k) = t.chars().next() else { return Some(Plain::None) };
        let t = &t[k.len_utf8()..];
        Some(match k {
            's' => Plain::Text(t.into()), 'n' => Plain::Num(t.parse().ok()?), 'd' => Plain::Date(t.parse().ok()?), 'b' => Plain::Flag(t == "1"),
            'e' => { let (e, v) = t.split_once('.')?; Plain::Sys(e.into(), v.into()) }
            'r' => {
                let mut p = t.split('.');
                let (k, n, x) = (p.next()?, p.next()?, p.next()?);
                let m = cfg.objects.iter().position(|o| o.kind.ru() == k && o.name == n)?;
                let mut id = [0; 16];
                if x.len() != 32 || !x.is_ascii() { return None }
                for (i, b) in id.iter_mut().enumerate() { *b = u8::from_str_radix(&x[i * 2..i * 2 + 2], 16).ok()? }
                Plain::Ref(m, id)
            }
            _ => return None,
        })
    }
}

// ---- the period

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit { Day, Week, Month, Quarter, Year, /** Two dates of the person. */ Free }
impl Unit {
    pub const ALL: [Unit; 6] = [Unit::Day, Unit::Week, Unit::Month, Unit::Quarter, Unit::Year, Unit::Free];
    pub fn name(self) -> &'static str { [t!("День"), t!("Неделя"), t!("Месяц"), t!("Квартал"), t!("Год"), t!("Другие даты")][self as usize] }
    fn word(self) -> &'static str { ["день", "неделя", "месяц", "квартал", "год", ""][self as usize] }
}
/// Both ends belong to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span { pub unit: Unit, pub from: i64, pub to: i64 }
/// `Декабрь 2026`; months from 1.
pub fn month(y: i64, m: i64) -> String { let (l, t) = (tr::lang(), tr::lang().months[(m as usize).clamp(1, 12) - 1]); let mut c = t.chars(); let t: String = c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect(); if l.code == "uz" { format!("{y}-yil, {}", t.to_lowercase()) } else { format!("{t} {y}") } }
impl Span {
    /// The unit that has this day.
    pub fn of(unit: Unit, day: i64) -> Span {
        let Some(from) = value::trunc(day, unit.word()) else { let d = value::trunc(day, "день").unwrap_or(day); return Span { unit, from: d, to: d + DAY - 1 } };
        Span { unit, from, to: value::next_period(from, unit.word()).unwrap_or(from + DAY) - 1 }
    }
    /// Dates that are a whole unit are shown as one.
    pub fn dates(from: i64, to: i64) -> Span { Unit::ALL[..5].iter().map(|u| Span::of(*u, from)).find(|s| (s.from, s.to) == (from, to)).unwrap_or(Span { unit: Unit::Free, from, to }) }
    /// The one before or after; other dates move by their length.
    pub fn step(self, by: i64) -> Span {
        if self.unit == Unit::Free { let d = (self.to - self.from + 1) * by; return Span { unit: Unit::Free, from: self.from + d, to: self.to + d } }
        Span::of(self.unit, if by < 0 { self.from - 1 } else { self.to + 1 })
    }
    /// Another unit: that of today when today is within the period.
    pub fn turn(self, unit: Unit, today: i64) -> Span { if unit == Unit::Free { return Span { unit, ..self } } Span::of(unit, if (self.from..=self.to).contains(&today) { today } else { self.from }) }
    pub fn text(&self) -> String {
        let (y, m, ..) = value::split_date(self.from);
        match self.unit {
            Unit::Day => format!("{}, {}", tr::lang().day(self.from), tr::lang().short_days[(value::date_part(self.from, "деньнедели") - 1).clamp(0, 6) as usize].to_lowercase()),
            Unit::Month => month(y, m),
            Unit::Quarter => t!("{q} квартал {y}", q = (m + 2) / 3, y),
            Unit::Year => t!("{y} год", y),
            _ => format!("{} – {}", tr::lang().day(self.from), tr::lang().day(self.to)),
        }
    }
}

// ---- what is chosen

/// A group or a field: its path (`#…` for a folder of fields, nothing for the detail records) and whether it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub path: String, pub on: bool }
/// A filter, or a parameter of the report when `how` is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond { pub path: String, pub on: bool, pub how: String, pub value: Plain }
#[derive(Clone, Debug, PartialEq)]
pub struct Sort { pub path: String, pub on: bool, pub down: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub variant: String, /** Composed after every change. */ pub auto: bool, pub span: Option<Span>, pub params: Vec<Cond>,
    /// `None`: the structure is a table, a chart or several parts, it stays as it is.
    pub groups: Option<Vec<Item>>, pub fields: Vec<Item>, pub filter: Vec<Cond>, pub order: Vec<Sort>,
}
/// Comparisons with a value a person may choose, and those without one.
pub const HOW: [(&str, &str); 10] = [("Равно", words!("равно")), ("НеРавно", words!("не равно")), ("Больше", words!("больше")), ("БольшеИлиРавно", words!("не меньше")), ("Меньше", words!("меньше")), ("МеньшеИлиРавно", words!("не больше")), ("ВИерархии", words!("в группе")), ("Содержит", words!("содержит")), ("Заполнено", words!("заполнено")), ("НеЗаполнено", words!("не заполнено"))];
pub fn how_text(how: &str) -> &str { HOW.iter().find(|h| h.0 == how).map_or(how, |h| tr::tr(h.1)) }
pub fn needs_value(how: &str) -> bool { !matches!(how, "Заполнено" | "НеЗаполнено") }
impl Cond { fn ready(&self) -> bool { self.on && (!needs_value(&self.how) || !self.value.empty()) } }

/// A field that groups, filters and columns are made of.
#[derive(Clone, Debug)]
pub struct Avail { pub path: String, pub title: String, /** A resource: it is added up, there are no groups by it. */ pub sum: bool }
enum Dates { None, /** A parameter that is a standard period. */ One(String), /** The first and the last day. */ Two(String, String) }
pub struct Report { pub meta: usize, pub title: String, /** Name, title. */ pub variants: Vec<(String, String)>, pub fields: Vec<Avail>, sets: Vec<Value>, schema: Value, dates: Dates, params: Vec<(String, String, Value)>, types: std::cell::RefCell<HashMap<String, Ty>> }

fn path_of(v: &Value) -> String { match v { Value::Sys(k, t) if &**k == "ПолеКомпоновкиДанных" => t.to_string(), _ => String::new() } }
fn list(p: &Part, low: &str, v: Vec<Value>) { if let Some(x) = part_of(&p.at(low)) { *x.items.borrow_mut() = v } }
fn field(kind: &str, path: &str) -> Value { let v = Part::new(kind); if let Some(p) = part_of(&v) { p.put("поле", sys("ПолеКомпоновкиДанных", path)) } v }
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }
/// The groups under each other when there is just one on every level: path and element.
fn chain(set: &Part) -> Option<Vec<(String, Value)>> {
    let (mut out, mut at) = (vec![], set.inside("структура"));
    loop {
        at.retain(|x| part_of(x).is_some_and(Part::used));
        let [one] = &at[..] else { return at.is_empty().then_some(out) };
        let p = part_of(one).filter(|p| p.kind == "ГруппировкаКомпоновкиДанных")?;
        let f = p.inside("полягруппировки");
        let path = match &f[..] { [] => String::new(), [x] if part_of(x)?.kind == "ПолеГруппировкиКомпоновкиДанных" => path_of(&part_of(x)?.at("поле")), _ => return None };
        let next = p.inside("структура");
        out.push((path, one.clone()));
        at = next;
    }
}
fn key(p: &Part) -> Option<String> { match p.kind { "ВыбранноеПолеКомпоновкиДанных" | "ЭлементПорядкаКомпоновкиДанных" => Some(path_of(&p.at("поле"))), "ГруппаВыбранныхПолейКомпоновкиДанных" => Some(format!("#{}", p.str("заголовок"))), _ => None } }
fn simple(p: &Part) -> bool { p.kind == "ЭлементОтбораКомпоновкиДанных" && !path_of(&p.at("левоезначение")).is_empty() }

impl Report {
    /// `None`: the report has no schema.
    pub fn open(i: &Interp, meta: usize) -> Res<Option<Report>> {
        let Some(schema) = i.report_schema(meta)? else { return Ok(None) };
        let s = part_of(&schema).ok_or("Нужна СхемаКомпоновкиДанных")?;
        let (mut variants, mut sets) = (vec![], vec![]);
        for v in s.inside("вариантынастроек") { if let Some(v) = part_of(&v) { let (n, t) = (v.str("имя"), v.str("представление")); variants.push((n.clone(), if t.is_empty() { label(&n) } else { t })); sets.push(v.at("настройки")) } }
        if sets.is_empty() { variants.push(("Основной".into(), "Основной".into())); sets.push(s.at("настройкипоумолчанию")) }
        // the fields, by the order of the schema
        let sums: Vec<String> = s.inside("поляитога").iter().filter_map(part_of).map(|t| t.str("путькданным").to_lowercase()).collect();
        // `made`: resources among the fields that settings add
        let (mut fields, mut made): (Vec<Avail>, Vec<String>) = (vec![], vec![]);
        let mut add = |p: &Part| {
            let path = { let x = p.str("путькданным"); if x.is_empty() { p.str("поле") } else { x } };
            if path.is_empty() || fields.iter().any(|f| same(&f.path, &path)) { return }
            let t = p.str("заголовок");
            fields.push(Avail { sum: sums.contains(&path.to_lowercase()), title: if t.is_empty() { label(path.rsplit('.').next().unwrap_or(&path)) } else { t }, path });
        };
        for d in s.inside("наборыданных") { for f in part_of(&d).map(|d| d.inside("поля")).unwrap_or_default() { if let Some(f) = part_of(&f) { add(f) } } }
        for f in s.inside("вычисляемыеполя") { if let Some(f) = part_of(&f) { add(f) } }
        for f in sets.iter().filter_map(part_of).flat_map(|s| s.inside("пользовательскиеполя")) { if let Some(f) = part_of(&f) { add(f); if !f.str("выражениеитоговыхзаписей").is_empty() { made.push(f.str("путькданным").to_lowercase()) } } }
        for f in fields.iter_mut().filter(|f| made.contains(&f.path.to_lowercase())) { f.sum = true }
        // parameters a person may set
        let (mut dates, mut params) = (Dates::None, vec![]);
        for p in s.inside("параметры") {
            let Some(p) = part_of(&p).filter(|p| !p.on("ограничениеиспользования")) else { continue };
            let (n, t) = (p.str("имя"), p.str("заголовок"));
            if part_of(&p.at("значение")).is_some_and(|x| x.kind == "СтандартныйПериод") && matches!(dates, Dates::None) { dates = Dates::One(n) } else { params.push((n.clone(), if t.is_empty() { label(&n) } else { t }, p.at("типзначения"))) }
        }
        if matches!(dates, Dates::None) {
            let find = |v: &[&str]| params.iter().map(|p: &(String, String, Value)| p.0.clone()).find(|n| v.contains(&n.to_lowercase().as_str()));
            if let (Some(a), Some(b)) = (find(&["началопериода", "датаначала", "периодначало"]), find(&["конецпериода", "датаокончания", "датаконца", "периодконец"])) { params.retain(|p| p.0 != a && p.0 != b); dates = Dates::Two(a, b) }
        }
        Ok(Some(Report { meta, title: crate::ui::title(i, meta), variants, fields, sets, schema: schema.clone(), dates, params, types: Default::default() }))
    }
    pub fn title_of(&self, path: &str) -> String {
        if path.is_empty() { return t!("Подробные записи").into() }
        if let Some(t) = path.strip_prefix('#') { return t.into() }
        if let Some(p) = self.params.iter().find(|p| same(&p.0, path)) { return p.1.clone() }
        self.fields.iter().find(|f| same(&f.path, path)).map_or_else(|| path.split('.').map(label).collect::<Vec<_>>().join(", "), |f| f.title.clone())
    }
    fn set(&self, variant: &str) -> &Value { &self.sets[self.variants.iter().position(|v| v.0 == variant).unwrap_or(0)] }
    /// What a variant has from the start.
    pub fn setup(&self, i: &Interp, variant: &str) -> Res<Setup> {
        let k = self.variants.iter().position(|v| v.0 == variant).unwrap_or(0);
        let set = part_of(&self.sets[k]).ok_or("Нужны НастройкиКомпоновкиДанных")?;
        let given = set.at("параметрыданных");
        let schema = part_of(&self.schema).ok_or("Нужна СхемаКомпоновкиДанных")?;
        // the value of the variant, or the one of the schema
        let param = |n: &str| -> (Value, bool) {
            let low = n.to_lowercase();
            if let Some(p) = part_of(&given).and_then(|g| g.param(&low)) { if let Some(p) = part_of(&p) { return (p.at("значение"), p.used()) } }
            schema.inside("параметры").iter().filter_map(part_of).find(|p| same(&p.str("имя"), n)).map_or((Value::Undefined, false), |p| { let v = p.at("значение"); let on = !Plain::of(&v).empty(); (v, on) })
        };
        let date = |v: Value| if let Value::Date(d) = v { d } else { 0 };
        let now = value::now();
        let span = match &self.dates {
            Dates::None => None,
            Dates::One(n) => { let v = param(n).0; Some((date(i.get(&v, "датаначала").unwrap_or(Value::Undefined)), date(i.get(&v, "датаокончания").unwrap_or(Value::Undefined)))) }
            Dates::Two(a, b) => Some((date(param(a).0), date(param(b).0))),
        }.map(|(a, b)| if a <= 0 || b < a { Span::of(Unit::Month, now) } else { Span::dates(a, b) });
        let own: Vec<Value> = set.inside("порядок");
        Ok(Setup {
            variant: self.variants[k].0.clone(), auto: true, span,
            params: self.params.iter().map(|p| { let (v, on) = param(&p.0); Cond { path: p.0.clone(), on, how: String::new(), value: Plain::of(&v) } }).collect(),
            groups: chain(set).map(|c| c.into_iter().map(|c| Item { path: c.0, on: true }).collect()),
            fields: set.inside("выбор").iter().filter_map(part_of).filter_map(|p| Some(Item { path: key(p)?, on: p.used() })).collect(),
            filter: set.inside("отбор").iter().filter_map(part_of).filter(|p| simple(p)).map(|p| Cond { path: path_of(&p.at("левоезначение")), on: p.used(), how: p.str("видсравнения"), value: Plain::of(&p.at("правоезначение")) }).collect(),
            order: own.iter().filter_map(part_of).filter_map(|p| Some(Sort { path: key(p)?, on: p.used(), down: p.str("типупорядочивания") == "Убыв" })).collect(),
        })
    }
    /// The settings of the schema for what is chosen.
    pub fn settings(&self, s: &Setup) -> Res {
        let v = copy(self.set(&s.variant));
        let set = part_of(&v).ok_or("Нужны НастройкиКомпоновкиДанных")?;
        let given = set.at("параметрыданных");
        let given = part_of(&given).ok_or("Нужны параметры данных")?;
        if let Some(t) = s.span {
            match &self.dates {
                Dates::One(n) => given.set_param(n, new_period("Произвольный", t.from, t.to)),
                Dates::Two(a, b) => { given.set_param(a, Value::Date(t.from)); given.set_param(b, Value::Date(t.to)) }
                Dates::None => {}
            }
        }
        for p in &s.params {
            // a list or a period of the schema that is not shown stays
            if p.value == Plain::None { continue }
            given.set_param(&p.path, p.value.value());
            if let Some(x) = given.param(&p.path.to_lowercase()) { if let Some(x) = part_of(&x) { x.put("использование", Value::Bool(p.on)) } }
        }
        let on = |p: &Part, y: bool| p.put("использование", Value::Bool(y));
        // elements the schema has keep all they have; others are made
        let take = |old: &mut Vec<Value>, path: &str, make: &dyn Fn() -> Value| match old.iter().position(|x| part_of(x).and_then(key).is_some_and(|k| same(&k, path))) { Some(k) => old.remove(k), None => make() };
        let mut names: Vec<Item> = s.fields.clone();
        if let Some(g) = &s.groups {
            let mut old = chain(set).unwrap_or_default();
            // a group is seen only when its field is chosen, too
            for x in g.iter().rev().filter(|x| x.on && !x.path.is_empty()) { match names.iter_mut().find(|n| same(&n.path, &x.path)) { Some(n) => n.on = true, None => names.insert(0, x.clone()) } }
            let mut under: Vec<Value> = vec![];
            for x in g.iter().rev().filter(|x| x.on) {
                let e = match old.iter().position(|o| same(&o.0, &x.path)) {
                    Some(k) => old.remove(k).1,
                    None => {
                        let e = Part::new("ГруппировкаКомпоновкиДанных");
                        if let Some(p) = part_of(&e) {
                            if !x.path.is_empty() { list(p, "полягруппировки", vec![field("ПолеГруппировкиКомпоновкиДанных", &x.path)]) }
                            list(p, "выбор", vec![Part::new("АвтоВыбранноеПолеКомпоновкиДанных")]);
                            list(p, "порядок", vec![Part::new("АвтоЭлементПорядкаКомпоновкиДанных")]);
                        }
                        e
                    }
                };
                if let Some(p) = part_of(&e) { list(p, "структура", std::mem::take(&mut under)) }
                under = vec![e];
            }
            list(set, "структура", under);
        }
        let mut old = set.inside("выбор");
        let mut new: Vec<Value> = names.iter().map(|x| { let v = take(&mut old, &x.path, &|| field("ВыбранноеПолеКомпоновкиДанных", &x.path)); if let Some(p) = part_of(&v) { on(p, x.on) } v }).collect();
        new.extend(old.into_iter().filter(|x| part_of(x).is_some_and(|p| key(p).is_none())));
        list(set, "выбор", new);
        let mut old = set.inside("порядок");
        let mut new: Vec<Value> = s.order.iter().map(|x| { let v = take(&mut old, &x.path, &|| field("ЭлементПорядкаКомпоновкиДанных", &x.path)); if let Some(p) = part_of(&v) { on(p, x.on); p.put("типупорядочивания", sys("НаправлениеСортировкиКомпоновкиДанных", if x.down { "Убыв" } else { "Возр" })) } v }).collect();
        new.extend(old.into_iter().filter(|x| part_of(x).is_some_and(|p| key(p).is_none())));
        list(set, "порядок", new);
        let (mut old, rest): (Vec<Value>, Vec<Value>) = set.inside("отбор").into_iter().partition(|x| part_of(x).is_some_and(simple));
        let mut new = vec![];
        for c in &s.filter {
            let e = match old.iter().position(|x| part_of(x).is_some_and(|p| same(&path_of(&p.at("левоезначение")), &c.path))) { Some(k) => old.remove(k), None => Part::new("ЭлементОтбораКомпоновкиДанных") };
            if let Some(p) = part_of(&e) {
                p.put("левоезначение", sys("ПолеКомпоновкиДанных", &c.path));
                // a list of values is not shown here: it stays while the comparison does
                let listed = c.value == Plain::None && p.str("видсравнения") == c.how && !matches!(p.at("правоезначение"), Value::Undefined);
                if let Some(h) = enum_value("видсравнениякомпоновкиданных", &c.how.to_lowercase()) { p.put("видсравнения", sys("ВидСравненияКомпоновкиДанных", h)) }
                if !listed { p.put("правоезначение", c.value.value()) }
                on(p, c.ready() || c.on && listed);
            }
            new.push(e);
        }
        new.extend(rest);
        list(set, "отбор", new);
        Ok(v)
    }
    /// The type of a parameter or a field, for the control that takes its value. The fields are asked of the database once.
    pub fn type_of(&self, i: &Interp, path: &str) -> Ty {
        if let Some(p) = self.params.iter().find(|p| same(&p.0, path)) { if let Value::Obj(o) = &p.2 { if let Obj::Types(t) = &**o { return t.clone() } } return Ty::default() }
        let low = path.to_lowercase();
        if let Some(t) = self.types.borrow().get(&low) { return t.clone() }
        let t = i.field_type(&self.schema, &self.sets[0], path).unwrap_or_default();
        self.types.borrow_mut().insert(low, t.clone());
        t
    }
    /// The composer of a report gets these settings, with every parameter of the schema: its module looks also for those that the variant does not name.
    fn fill(&self, c: &Value, s: &Setup) -> Res<()> { let c = part_of(c).ok_or("Нужен компоновщик настроек")?; c.put("настройки", self.settings(s)?); crate::dcs::all_params(c); Ok(()) }
    /// Makes the document: the handler of the report's module goes first.
    pub fn compose(&self, i: &Interp, s: &Setup) -> Res<Page> {
        let o = i.new_report(self.meta)?;
        let c = i.get(&Value::Obj(o.clone()), "компоновщикнастроек")?;
        self.fill(&c, s)?;
        let to = i.create("табличныйдокумент", &[])?;
        *i.extra.borrow_mut() = crate::dcs_run::Extra { auto: Some(vec![]), ..Default::default() };
        let r = i.compose_report(&o, &to);
        let mut auto = std::mem::take(&mut *i.extra.borrow_mut()).auto.unwrap_or_default();
        r?;
        let Value::Obj(o) = &to else { return Err("Нужен табличный документ".into()) };
        let x = sheet(o).ok_or("Нужен табличный документ")?;
        let mut p = Page::of(x.data.take(), x.number("фиксациясверху"));
        // a module may make several documents: which one is this is not known then
        if auto.len() == 1 && !p.rows.iter().any(|r| r.chart.is_some()) { p.auto = auto.pop().flatten() }
        Ok(p)
    }
    /// The documents that make up a number: `keys` of its cells or marks (several are added up, none is the whole report), `sum`: the title or the path of its resource. The module and the rights are those of the report.
    pub fn drill(&self, i: &Interp, s: &Setup, keys: &[Key], sum: &str) -> Res<Drill> {
        let o = i.new_report(self.meta)?;
        let c = i.get(&Value::Obj(o.clone()), "компоновщикнастроек")?;
        self.fill(&c, s)?;
        let to = i.create("табличныйдокумент", &[])?;
        *i.extra.borrow_mut() = crate::dcs_run::Extra { ask: Some((keys.to_vec(), sum.into())), ..Default::default() };
        let r = i.compose_report(&o, &to);
        // the module goes on with an empty document: what it says after that means nothing
        match std::mem::take(&mut *i.extra.borrow_mut()).drill { Some(d) => d, None => { r?; Err(t!("Модуль отчёта собирает документ сам: расшифровки нет").into()) } }
    }
}

// ---- a file

impl Setup {
    /// A line for each thing that is chosen.
    pub fn write(&self, cfg: &Config) -> String {
        let clean = |s: &str| s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "");
        let mut o = format!("variant\t{}\nauto\t{}\n", clean(&self.variant), self.auto as u8);
        if let Some(s) = self.span { o += &format!("span\t{}\t{}\t{}\n", s.unit as u8, s.from, s.to) }
        let mut line = |k: &str, path: &str, on: bool, rest: &[String]| { o += &format!("{k}\t{}\t{}", clean(path), on as u8); for r in rest { o.push('\t'); o += &clean(r) } o.push('\n') };
        for p in &self.params { line("param", &p.path, p.on, &[p.value.word(cfg)]) }
        for g in self.groups.iter().flatten() { line("group", &g.path, g.on, &[]) }
        for f in &self.fields { line("field", &f.path, f.on, &[]) }
        for c in &self.filter { line("filter", &c.path, c.on, &[c.how.clone(), c.value.word(cfg)]) }
        for x in &self.order { line("order", &x.path, x.on, &[(x.down as u8).to_string()]) }
        o
    }
}
impl Report {
    /// What was chosen before, over what the variant has now: fields the report has lost are left out. A period that had today in it is moved to today.
    pub fn read(&self, i: &Interp, t: &str, today: i64, was: i64) -> Res<Setup> {
        let back = |s: &str| { let mut o = String::new(); let mut c = s.chars(); while let Some(x) = c.next() { if x == '\\' { match c.next() { Some('t') => o.push('\t'), Some('n') => o.push('\n'), Some(x) => o.push(x), None => {} } } else { o.push(x) } } o };
        let lines: Vec<Vec<String>> = t.lines().map(|l| l.split('\t').map(back).collect()).collect();
        let first = |k: &str| lines.iter().find(|l| l[0] == k).and_then(|l| l.get(1)).cloned().unwrap_or_default();
        let mut s = self.setup(i, &first("variant"))?;
        s.auto = first("auto") != "0";
        let known = |p: &str| p.is_empty() || p.starts_with('#') || self.fields.iter().any(|f| same(&f.path, p) || p.to_lowercase().starts_with(&format!("{}.", f.path.to_lowercase())));
        let of = |k: &'static str| lines.iter().filter(move |l| l[0] == k && l.len() > 2);
        if let (Some(l), Some(_)) = (of("span").next(), s.span) {
            if let (Some(u), Some(a), Some(b)) = (l[1].parse::<usize>().ok().and_then(|u| Unit::ALL.get(u)), l[2].parse::<i64>().ok(), l.get(3).and_then(|x| x.parse::<i64>().ok())) { if a <= b { let x = Span { unit: *u, from: a, to: b }; s.span = Some(if *u != Unit::Free && (a..=b).contains(&was) { Span::of(*u, today) } else { x }) } }
        }
        for l in of("param") { if let (Some(p), Some(v)) = (s.params.iter_mut().find(|p| same(&p.path, &l[1])), l.get(3).and_then(|t| Plain::read(t, &i.cfg))) { p.on = l[2] == "1"; p.value = v } }
        let items = |k: &'static str, was: Vec<Item>| { let mut v: Vec<Item> = of(k).filter(|l| known(&l[1])).map(|l| Item { path: l[1].clone(), on: l[2] == "1" }).collect(); for w in was { if w.path.starts_with('#') && !v.iter().any(|x| same(&x.path, &w.path)) { v.push(w) } } v };
        if let Some(g) = &mut s.groups { if of("group").next().is_some() { *g = items("group", vec![]) } }
        // a folder that has another name now is not a field
        let folders: Vec<String> = s.fields.iter().filter(|f| f.path.starts_with('#')).map(|f| f.path.clone()).collect();
        if of("field").next().is_some() { s.fields = items("field", std::mem::take(&mut s.fields)); s.fields.retain(|f| !f.path.starts_with('#') || folders.contains(&f.path)) }
        s.filter = of("filter").filter(|l| known(&l[1])).filter_map(|l| Some(Cond { path: l[1].clone(), on: l[2] == "1", how: l.get(3)?.clone(), value: Plain::read(l.get(4)?, &i.cfg)? })).collect();
        s.order = of("order").filter(|l| known(&l[1])).map(|l| Sort { path: l[1].clone(), on: l[2] == "1", down: l.get(3).is_some_and(|d| d == "1") }).collect();
        Ok(s)
    }
}

// ---- a document that may go to another thread

/// The groups a number of a report is of: the path of each field in small letters and its value.
pub type Key = Vec<(String, Plain)>;
/// What is behind a number. The total and the count are of all documents, `docs` has not more than 1000 of them, by their dates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drill { pub total: Decimal, pub count: usize, pub docs: Vec<Doc> }
/// `link`: the document, nothing when it is not known or may not be seen; `title`: `Реализация 000123`; `note`: other references, like the client; `detail`: products and their quantity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc { pub link: Plain, pub title: String, pub date: Option<i64>, pub note: String, pub detail: String, pub sum: Decimal }
/// `key`: a number in `Page::keys`, or `NONE`.
struct Spot { col: usize, text: String, style: usize, span: (usize, usize), value: Plain, details: Plain, key: u32 }
const NONE: u32 = u32::MAX;
struct Lane { cells: Vec<Spot>, height: Option<f32>, cols: usize, page: bool, level: Option<u8>, chart: Option<crate::chart::Chart> }
pub struct Page { rows: Vec<Lane>, cols: Vec<Vec<f32>>, styles: Vec<Style>, keys: Vec<Key>, width: f32, pub fixed: usize, pictures: Vec<crate::picture::Pack>, /** A report without a chart as one: its first groups are the points, the second ones the series. */ pub auto: Option<crate::chart::Chart> }
impl Page {
    /// Takes a document apart: its rows go away one by one as the page grows, so there are never two whole ones.
    pub fn of(document: Data, fixed: usize) -> Page {
        // what was met first and its number; the owners stay here, so no address is given to another
        fn number<T>(all: &mut Vec<Rc<T>>, known: &mut HashMap<*const T, usize>, one: Rc<T>) -> usize {
            *known.entry(Rc::as_ptr(&one)).or_insert_with(|| { all.push(one); all.len() - 1 })
        }
        fn own<T: Clone>(all: Vec<Rc<T>>) -> Vec<T> { all.into_iter().map(Rc::unwrap_or_clone).collect() }
        let (mut cols, mut styles, mut keys) = (vec![], vec![], vec![]);
        let (mut known_cols, mut known_styles, mut known_keys) = (HashMap::new(), HashMap::new(), HashMap::new());
        let plain = |value: Option<Value>| value.as_ref().map_or(Plain::None, Plain::of);
        let tight = |mut cells: Vec<Spot>| { cells.shrink_to_fit(); cells };
        let rows = document.rows.into_iter().map(|row| Lane {
            height: row.height, page: row.page, level: row.level, chart: row.chart.map(Rc::unwrap_or_clone), cols: number(&mut cols, &mut known_cols, row.cols),
            cells: tight(row.cells.into_iter().map(|(col, cell)| Spot {
                col, text: cell.text, span: cell.span, value: plain(cell.value), details: plain(cell.details), style: number(&mut styles, &mut known_styles, cell.style),
                key: cell.key.map_or(NONE, |key| number(&mut keys, &mut known_keys, key) as u32),
            }).collect()),
        }).collect();
        Page { rows, cols: own(cols), styles: own(styles), keys: own(keys), width: document.width, fixed, auto: None, pictures: document.pictures.iter().map(|picture| picture.pack()).collect() }
    }
    pub fn data(self) -> Data {
        let cols: Vec<Rc<Vec<f32>>> = self.cols.into_iter().map(Rc::new).collect();
        let styles: Vec<Rc<Style>> = self.styles.into_iter().map(Rc::new).collect();
        let keys: Vec<Rc<Key>> = self.keys.into_iter().map(Rc::new).collect();
        let some = |p: Plain| if p == Plain::None { None } else { Some(p.value()) };
        let rows = self.rows.into_iter().map(|r| Row { height: r.height, page: r.page, level: r.level, chart: r.chart.map(Rc::new), cols: cols[r.cols].clone(), cells: r.cells.into_iter().map(|x| (x.col, Cell { text: x.text, style: styles[x.style].clone(), span: x.span, value: some(x.value), details: some(x.details), key: keys.get(x.key as usize).cloned(), ..Default::default() })).collect() }).collect();
        Data { rows, width: self.width, pictures: self.pictures.iter().map(|p| p.picture()).collect(), ..Default::default() }
    }
}

// ---- the thread

pub struct Made { pub meta: usize, pub setup: Setup, /** The document, messages of modules, or what went wrong. */ pub page: Result<(Page, Vec<String>), String>, /** How long it took, in milliseconds. */ pub took: u128 }
/// What `Maker::drill` found.
pub struct Dug { pub meta: usize, pub keys: Vec<Key>, pub sum: String, pub drill: Result<Drill, String>, /** How long it took, in milliseconds. */ pub took: u128 }
enum Order { Make(u64, usize, Setup), Drill(u64, usize, Setup, Vec<Key>, String) }
/// Composes reports beside the window, with a connection of its own. A new order stops the one before.
/// `waits`, `digs`: a report and a breakdown that are not taken yet; `last` and `dug` are the numbers of their last orders.
pub struct Maker { orders: Sender<Order>, made: Receiver<(u64, Made)>, found: Receiver<(u64, Dug)>, last: Arc<AtomicU64>, dug: Arc<AtomicU64>, stop: Arc<Mutex<Option<db::Stopper>>>, waits: bool, digs: bool, outer: Outer }
/// External reports by their numbers in the window: the session here connects them for itself.
type Outer = Arc<Mutex<HashMap<usize, (std::path::PathBuf, Option<String>)>>>;
impl Maker {
    /// `ready` is called when something is made.
    pub fn start(root: &std::path::Path, base: &str, ready: impl Fn() + Send + 'static) -> Maker { Self::start_as(root, base, Login::Env, ready) }
    /// `who`: usually `Login::Pass` of the base in the window, so that a report shows no more than the window.
    pub fn start_as(root: &std::path::Path, base: &str, who: Login, ready: impl Fn() + Send + 'static) -> Maker {
        let (orders, inbox) = channel::<Order>();
        let ((out, made), (tell, found)) = (channel(), channel());
        let (last, dug, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(Mutex::new(None)));
        let (root, base, l, d, s) = (root.to_path_buf(), base.to_string(), last.clone(), dug.clone(), stop.clone());
        let outer = Outer::default();
        let known = outer.clone();
        // modules may go deep
        let _ = std::thread::Builder::new().name("reports".into()).stack_size(64 << 20).spawn(move || {
            let (mut i, mut open) = (None::<Interp>, HashMap::<usize, Report>::new());
            fn work<T>(known: &Outer, i: &mut Option<Interp>, make: impl FnOnce() -> Result<Interp, String>, open: &mut HashMap<usize, Report>, meta: usize, order: (&Arc<AtomicU64>, u64), f: impl Fn(&Interp, &Report) -> Res<T>) -> Result<T, String> {
                if i.is_none() { *i = Some(make()?) }
                let i = i.as_ref().ok_or("нет базы")?;
                i.db.until(Some((order.0.clone(), order.1)));
                let mut go = || {
                    i.messages.borrow_mut().clear();
                    if let std::collections::hash_map::Entry::Vacant(e) = open.entry(meta) { let own = match known.lock().ok().and_then(|k| k.get(&meta).cloned()) { Some((p, safe)) => i.connect(true, &p, None, safe.map(Into::into)).map_err(|x| x.to_string())?, None => meta }; e.insert(Report::open(i, own).map_err(|x| x.to_string())?.ok_or(t!("У отчёта нет схемы компоновки данных"))?); }
                    f(i, &open[&meta]).map_err(|x| x.text.clone())
                };
                match go() {
                    // the order to stop was for the one before
                    Err(_) if i.db.interrupted() && order.0.load(Ordering::SeqCst) == order.1 => go(),
                    r => r,
                }
            }
            while let Ok(x) = inbox.recv() {
                let (mut report, mut dig) = (None, None);
                for x in std::iter::once(x).chain(std::iter::from_fn(|| inbox.try_recv().ok())) { match x { Order::Make(n, m, s) => report = Some((n, m, s)), Order::Drill(n, m, s, k, t) => dig = Some((n, m, s, k, t)) } }
                let begin = || { let x = Interp::open_as(&root, &base, who.clone())?; x.journal_hush(); if let Ok(mut s) = s.lock() { *s = Some(x.db.stopper()) } Ok(x) };
                if let Some((n, meta, setup)) = report {
                    let start = std::time::Instant::now();
                    let mut fell = true;
                    let page = crate::jobs::unbroken(|| { let p = work(&known, &mut i, begin, &mut open, meta, (&l, n), |i, r| r.compose(i, &setup).map(|p| (p, i.messages.borrow_mut().drain(..).collect()))); fell = false; p });
                    // what a fault has left half done is not used again
                    if fell { open.clear(); i = None }
                    if l.load(Ordering::SeqCst) == n { if out.send((n, Made { meta, setup, page, took: start.elapsed().as_millis() })).is_err() { return } ready() }
                }
                if let Some((n, meta, setup, keys, sum)) = dig.filter(|x| x.0 == d.load(Ordering::SeqCst)) {
                    let start = std::time::Instant::now();
                    let mut fell = true;
                    let drill = crate::jobs::unbroken(|| { let x = work(&known, &mut i, begin, &mut open, meta, (&d, n), |i, r| r.drill(i, &setup, &keys, &sum)); fell = false; x });
                    if fell { open.clear(); i = None }
                    if d.load(Ordering::SeqCst) == n { if tell.send((n, Dug { meta, keys, sum, drill, took: start.elapsed().as_millis() })).is_err() { return } ready() }
                }
            }
        });
        Maker { orders, made, found, last, dug, stop, waits: false, digs: false, outer }
    }
    /// An external report is told about before it is ordered.
    pub fn knows(&self, i: &Interp, meta: usize) { if let (Some(x), Ok(mut k)) = (i.outer_at(meta), self.outer.lock()) { k.insert(meta, x); } }
    pub fn order(&mut self, meta: usize, setup: Setup) {
        let n = self.last.fetch_add(1, Ordering::SeqCst) + 1;
        // a breakdown was of the numbers before
        self.dug.fetch_add(1, Ordering::SeqCst);
        if self.waits || self.digs { self.halt() }
        self.digs = false;
        self.waits = self.orders.send(Order::Make(n, meta, setup)).is_ok();
    }
    /// Asks for the documents behind a number, see `Report::drill`; `setup` is that of the document on the screen. The question before is given up, a report that is being made goes on.
    pub fn drill(&mut self, meta: usize, setup: Setup, keys: Vec<Key>, sum: &str) {
        self.stop_drill();
        self.digs = self.orders.send(Order::Drill(self.dug.load(Ordering::SeqCst), meta, setup, keys, sum.into())).is_ok();
    }
    fn halt(&self) { if let Ok(s) = self.stop.lock() { if let Some(s) = &*s { s.stop() } } }
    /// Nothing is wanted any more.
    pub fn cancel(&mut self) { self.last.fetch_add(1, Ordering::SeqCst); self.dug.fetch_add(1, Ordering::SeqCst); if self.waits || self.digs { self.halt() } (self.waits, self.digs) = (false, false) }
    /// The panel of the breakdown is closed.
    pub fn stop_drill(&mut self) { self.dug.fetch_add(1, Ordering::SeqCst); if self.digs && !self.waits { self.halt() } self.digs = false }
    pub fn busy(&self) -> bool { self.waits }
    pub fn drilling(&self) -> bool { self.digs }
    pub fn take(&mut self) -> Option<Made> {
        while let Ok((n, m)) = self.made.try_recv() { if n == self.last.load(Ordering::SeqCst) { self.waits = false; return Some(m) } }
        None
    }
    pub fn take_drill(&mut self) -> Option<Dug> {
        while let Ok((n, m)) = self.found.try_recv() { if n == self.dug.load(Ordering::SeqCst) { self.digs = false; return Some(m) } }
        None
    }
}
impl Drop for Maker { fn drop(&mut self) { self.cancel() } }
