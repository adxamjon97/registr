//! `ПостроительОтчета` and `ПостроительЗапроса`: a query with `{…}` whose fields, filter, order and totals a person or a module changes. The marks of the text are worked out by `dcs_run.rs`,
//! a document is laid out by the composition of data, in its usual look.
use crate::dcs::{part_of, sys, Part};
use crate::dcs_run::{aliased, commas, condition, expand_by, operand};
use crate::extra::{of, of_list, value, Extra};
use crate::interp::{struct_put, truth, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// The lists of settings: names in both languages, the type, the type of an element.
const LISTS: [(&str, &str, &str, &str); 6] = [
    ("выбранныеполя", "selectedfields", "ВыбранныеПоля", "ВыбранноеПоле"), ("отбор", "filter", "Отбор", "ЭлементОтбора"), ("порядок", "order", "Порядок", "ЭлементПорядка"),
    ("измерениястроки", "rowdimensions", "ИзмеренияПостроителяОтчета", "ИзмерениеПостроителяОтчета"), ("измеренияколонки", "columndimensions", "ИзмеренияПостроителяОтчета", "ИзмерениеПостроителяОтчета"), ("доступныеполя", "availablefields", "ПоляПостроителя", "ПолеПостроителя"),
];
const FIELDS: usize = 0;
const FILTER: usize = 1;
const ORDER: usize = 2;
const ROWS: usize = 3;
const COLS: usize = 4;
const KNOWN: usize = 5;
/// Properties of an element and of a builder that are only kept: both names, what is there before anything is said.
const ITEM: &[(&str, &str, &str)] = &[("Имя", "Name", "\""), ("ПутьКДанным", "DataPath", "\""), ("Представление", "Presentation", "\""), ("Использование", "Use", "нет"), ("Значение", "Value", "-"), ("ЗначениеС", "ValueFrom", "-"), ("ЗначениеПо", "ValueTo", "-"), ("ВидСравнения", "ComparisonType", "ВидСравнения.Равно"),
    ("Направление", "Direction", "НаправлениеСортировки.Возр"), ("ТипИзмерения", "DimensionType", "ТипИзмеренияПостроителяОтчета.Элементы"), ("Формат", "Format", "\""), ("ТипЗначения", "ValueType", "-"), ("Поле", "Field", "-"), ("Измерение", "Dimension", "-"), ("Тип", "Type", "-")];
const OWN: &[(&str, &str, &str)] = &[("ТекстЗаголовка", "HeaderText", "\""), ("ТекстПодвала", "FooterText", "\""), ("ВыводитьЗаголовокОтчета", "PutReportHeader", "да"), ("ВыводитьПодвалОтчета", "PutReportFooter", "да"), ("ВыводитьЗаголовокТаблицы", "PutTableHeader", "да"), ("ВыводитьПодвалТаблицы", "PutTableFooter", "да"),
    ("ВыводитьОбщиеИтоги", "PutOveralls", "да"), ("ВыводитьДетальныеЗаписи", "PutDetailRecords", "да"), ("АвтоДетальныеЗаписи", "AutoDetailRecords", "да"), ("ЗаполнениеРасшифровки", "DetailFillType", "-"), ("МакетОформления", "AppearanceTemplate", "-"), ("Макет", "Template", "-"),
    ("РазмещениеИзмеренийВСтроках", "DimensionPlacementInRows", "-"), ("РазмещениеРеквизитовИзмеренийВСтроках", "DimensionAttributePlacementInRows", "-"), ("РазмещениеИтогов", "TotalPlacement", "-"), ("РазмещениеРеквизитовИзмеренийВКолонках", "DimensionAttributePlacementInColumns", "-")];
type Props = RefCell<Vec<(usize, Value)>>;
fn first(d: &str) -> Value { match d { "\"" => Value::str(""), "-" => Value::Undefined, "да" => Value::Bool(true), "нет" => Value::Bool(false), e => { let (k, v) = e.split_once('.').unwrap_or((e, "")); sys(k, v) } } }
fn slot(all: &[(&str, &str, &str)], low: &str) -> Option<usize> { all.iter().position(|x| crate::fast::is(x.0, low) || crate::fast::is(x.1, low)) }
fn at(p: &Props, all: &[(&str, &str, &str)], k: usize) -> Value { p.borrow().iter().find(|x| x.0 == k).map_or_else(|| first(all[k].2), |x| x.1.clone()) }
fn put(p: &Props, k: usize, v: Value) { let mut p = p.borrow_mut(); p.retain(|x| x.0 != k); p.push((k, v)) }

/// An element of a list.
struct Item { kind: &'static str, props: Props }
impl Item {
    fn of(&self, n: &str) -> Value { slot(ITEM, n).map_or(Value::Undefined, |k| at(&self.props, ITEM, k)) }
    fn text(&self, n: &str) -> String { match self.of(n) { Value::Str(s) => s.to_string(), Value::Sys(_, s) => s.to_string(), _ => String::new() } }
    fn put(&self, n: &str, v: Value) { if let Some(k) = slot(ITEM, n) { put(&self.props, k, v) } }
    fn used(&self) -> bool { !matches!(self.of("использование"), Value::Bool(false)) }
}
impl Extra for Item {
    fn kind(&self) -> &'static str { self.kind }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(slot(ITEM, low).map(|k| at(&self.props, ITEM, k))) }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { let Some(k) = slot(ITEM, low) else { return Ok(false) }; put(&self.props, k, v.clone()); Ok(true) }
    fn call(&self, _: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "установить" | "set") || self.kind != "ЭлементОтбора" { return Ok(None) }
        self.put("значение", need(a, 0)?.clone());
        self.put("использование", Value::Bool(given(a, 1).map_or(Ok(true), truth)?));
        Ok(Some(Value::Undefined))
    }
}
/// A list of elements, found by a number or by a name.
struct Set { which: usize, items: RefCell<Vec<Value>>, /** Someone has worked with it: the text does not decide any more. */ said: Cell<bool>, known: RefCell<Value> }
impl Set {
    fn list(&self) -> Vec<Value> { self.items.borrow().clone() }
    fn each(&self, mut f: impl FnMut(&Item)) { for x in self.list() { if let Some(x) = of::<Item>(&x) { f(x) } } }
    fn find(&self, low: &str) -> Option<Value> { let l = self.items.borrow(); ["имя", "путькданным"].iter().find_map(|n| l.iter().find(|x| of::<Item>(x).is_some_and(|x| x.text(n).to_lowercase() == low)).cloned()) }
    /// `ПутьКДанным`, `Имя`, `Представление` and what goes with this list.
    fn add(&self, path: &str, name: &str, title: &str, last: Option<Value>) -> Value {
        let low: String = path.replace('.', "");
        let x = Item { kind: LISTS[self.which].3, props: Default::default() };
        x.put("путькданным", Value::str(path));
        x.put("имя", Value::str(if name.is_empty() { &low } else { name }));
        x.put("представление", Value::str(&if title.is_empty() { crate::ui::label(path.rsplit('.').next().unwrap_or(path)) } else { title.into() }));
        if self.which != FILTER { x.put("использование", Value::Bool(true)) }
        if let Some(v) = last { x.put(match self.which { ORDER => "направление", ROWS | COLS => "типизмерения", _ => "формат" }, v) }
        let v = value(x);
        self.items.borrow_mut().push(v.clone());
        v
    }
}
impl Extra for Set {
    fn kind(&self) -> &'static str { LISTS[self.which].2 }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(self.find(low)) }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.items.borrow().get(n).cloned()) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let text = |k: usize| given(a, k).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| i.text(v));
        let place = |v: &Value| -> Res<usize> { let n = match v { Value::Num(_) => crate::interp::idx(v)?, Value::Str(s) => { let f = self.find(&s.to_lowercase()); self.items.borrow().iter().position(|x| f.as_ref().is_some_and(|f| f.eq(x))).unwrap_or(usize::MAX) } v => self.items.borrow().iter().position(|x| x.eq(v)).unwrap_or(usize::MAX) }; if n < self.items.borrow().len() { Ok(n) } else { Err("Элемент не найден".into()) } };
        Ok(Some(match low {
            "добавить" | "add" => {
                self.said.set(true);
                let rest = |k: usize| given(a, k).filter(|v| !matches!(v, Value::Undefined)).cloned();
                // a dimension: `ПутьКДанным`, `Имя`, `ТипИзмерения`; the others have a presentation before the last one
                if matches!(self.which, ROWS | COLS) { self.add(&text(0)?, &text(1)?, "", rest(2)) } else { self.add(&text(0)?, &text(1)?, &text(2)?, rest(3)) }
            }
            "удалить" | "delete" => { let k = place(need(a, 0)?)?; self.said.set(true); self.items.borrow_mut().remove(k); Value::Undefined }
            "очистить" | "clear" => { self.said.set(true); self.items.borrow_mut().clear(); Value::Undefined }
            "сбросить" | "reset" => { self.each(|x| x.put("использование", Value::Bool(false))); Value::Undefined }
            "найти" | "find" => self.find(&text(0)?.to_lowercase()).unwrap_or(Value::Undefined),
            "сдвинуть" | "move" => { let k = place(need(a, 0)?)?; let by = crate::interp::secs(need(a, 1)?)?; let to = (k as i64 + by).clamp(0, self.items.borrow().len() as i64 - 1) as usize; self.said.set(true); let mut l = self.items.borrow_mut(); let x = l.remove(k); l.insert(to, x); Value::Undefined }
            "получитьдоступныеполя" | "getavailablefields" => self.known.borrow().clone(),
            _ => return of_list(i, self, self.items.borrow().len(), low, a),
        }))
    }
}
/// `ОписаниеИсточникаДанных`: a table instead of a query. `НастройкиПостроителяОтчета`: elements of the lists by their places.
struct Source(RefCell<Value>);
impl Extra for Source {
    fn kind(&self) -> &'static str { "ОписаниеИсточникаДанных" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(matches!(low, "источникданных" | "datasource").then(|| self.0.borrow().clone())) }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { let y = matches!(low, "источникданных" | "datasource"); if y { *self.0.borrow_mut() = v.clone() } Ok(y) }
}
/// Copies of the lists of a builder.
struct Kept(Vec<Vec<Vec<(usize, Value)>>>);
impl Extra for Kept { fn kind(&self) -> &'static str { "НастройкиПостроителяОтчета" } fn any(&self) -> &dyn Any { self } }

struct Builder { report: bool, text: RefCell<String>, params: Value, lists: Vec<Value>, source: RefCell<Value>, result: RefCell<Value>, props: Props }
fn list(b: &Builder, k: usize) -> &Set { of::<Set>(&b.lists[k]).unwrap_or_else(|| unreachable!("a list")) }

/// The last query of a text in its parts; braces are left where they are, those of the order and of the totals are taken out.
#[derive(Default)]
struct Cut { before: String, head: String, order: String, sums: String, by: String, auto: bool, /** `{УПОРЯДОЧИТЬ ПО …}`, `{ИТОГИ ПО …}`: what is offered. */ offered: String, fields: Vec<(String, String)>, filtered: bool, united: bool }
fn cut(t: &str) -> Cut {
    let c: Vec<char> = t.chars().collect();
    let part = |a: usize, b: usize| c[a.min(b)..b].iter().collect::<String>();
    let mut r = Cut::default();
    let (mut i, mut depth, mut start, mut stops, mut list) = (0, 0usize, 0, vec![], None);
    let mut holes: Vec<(usize, usize)> = vec![];
    let mut end = None;
    while i < c.len() {
        match c[i] {
            '"' => { i += 1; while i < c.len() && c[i] != '"' { i += 1 } i += 1 }
            '/' if c.get(i + 1) == Some(&'/') => while i < c.len() && c[i] != '\n' { i += 1 },
            '(' => { depth += 1; i += 1 }
            ')' => { depth = depth.saturating_sub(1); i += 1 }
            '{' => {
                let s = i;
                while i < c.len() && c[i] != '}' { i += 1 }
                i = (i + 1).min(c.len());
                let body = part(s + 1, i.saturating_sub(1));
                let w: String = body.trim().chars().take_while(|c| c.is_alphanumeric()).collect::<String>().to_uppercase();
                if depth == 0 && matches!(w.as_str(), "УПОРЯДОЧИТЬ" | "ORDER" | "ИТОГИ" | "TOTALS") { holes.push((s, i)); if let Some(p) = after(&body) { if !r.offered.is_empty() { r.offered.push(',') } r.offered += p } }
                if depth == 0 && matches!(w.as_str(), "ГДЕ" | "WHERE") { r.filtered = true }
            }
            ';' if depth == 0 => { if !part(i + 1, c.len()).trim().is_empty() { r = Cut::default(); stops.clear(); holes.clear(); (start, list) = (i + 1, None) } else { end = Some(i) } i += 1 }
            x if x.is_alphabetic() || x == '_' => {
                let s = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1 }
                if depth > 0 || s > 0 && matches!(c[s - 1], '.' | '&') { continue }
                match part(s, i).to_uppercase().as_str() {
                    "ВЫБРАТЬ" | "SELECT" if list.is_none() => list = Some((i, 0)),
                    "ИЗ" | "FROM" => if let Some((a, 0)) = list { list = Some((a, s)) },
                    "ОБЪЕДИНИТЬ" | "UNION" => r.united = true,
                    "УПОРЯДОЧИТЬ" | "ORDER" => stops.push(('о', s, i)), "ИТОГИ" | "TOTALS" => stops.push(('и', s, i)), "АВТОУПОРЯДОЧИВАНИЕ" | "AUTOORDER" => stops.push(('а', s, i)),
                    _ => {}
                }
            }
            _ => i += 1,
        }
    }
    let end = end.unwrap_or(c.len());
    r.before = part(0, start);
    // without the braces that were taken out
    let clean = |a: usize, b: usize| { let (mut o, mut at) = (String::new(), a); for (x, y) in holes.iter().filter(|h| h.0 >= a && h.1 <= b) { o += &part(at, *x); at = *y } o + &part(at, b) };
    let last = stops.first().map_or(end, |s| s.1);
    let (a, b) = list.map_or((start, last), |(a, b)| (a, if b == 0 { last } else { b }));
    let select = part(a, b);
    let mut plain = String::new();
    let mut deep = 0;
    for x in select.chars() { match x { '{' => deep += 1, '}' => deep -= 1, x if deep == 0 => plain.push(x), _ => {} } }
    // `РАЗРЕШЕННЫЕ РАЗЛИЧНЫЕ ПЕРВЫЕ 10` stand before the first field
    let mut words = plain.trim_start();
    loop { let w = words.split_whitespace().next().unwrap_or(""); if matches!(w.to_uppercase().as_str(), "РАЗРЕШЕННЫЕ" | "РАЗРЕШЁННЫЕ" | "ALLOWED" | "РАЗЛИЧНЫЕ" | "DISTINCT" | "ПЕРВЫЕ" | "TOP") { words = words[w.len()..].trim_start(); if matches!(w.to_uppercase().as_str(), "ПЕРВЫЕ" | "TOP") { words = words.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start() } } else { break } }
    r.fields = commas(words).into_iter().map(aliased).collect();
    r.head = clean(start, b) + "\u{1}" + &clean(b, last);
    for (k, s) in stops.iter().enumerate() {
        let body = clean(s.2, stops.get(k + 1).map_or(end, |n| n.1));
        match s.0 { 'о' => r.order = after(&format!("О {body}")).unwrap_or(&body).trim().into(), 'а' => r.auto = true, _ => { let p = by_at(&body); match p { Some((a, b)) => { r.sums = body[..a].trim().into(); r.by = body[b..].trim().into() } None => r.sums = body.trim().into() } } }
    }
    r
}
/// The word `ПО` that is not inside of brackets: where it is and where it ends.
fn by_at(t: &str) -> Option<(usize, usize)> {
    let (mut depth, mut word) = (0, None);
    for (i, x) in t.char_indices().chain([(t.len(), ' ')]) {
        if x.is_alphanumeric() || x == '_' { if word.is_none() { word = Some(i) } continue }
        if let Some(s) = word.take() { if depth == 0 && matches!(t[s..i].to_uppercase().as_str(), "ПО" | "BY") { return Some((s, i)) } }
        match x { '(' => depth += 1, ')' => depth -= 1, _ => {} }
    }
    None
}
/// What stands after `ПО`.
fn after(t: &str) -> Option<&str> { by_at(t).map(|p| &t[p.1..]) }
/// `Клиент УБЫВ`, `Склад ИЕРАРХИЯ`: the name and the words after it.
fn worded(t: &str) -> (String, String) { let (e, _) = aliased(t); let t = e.trim(); let (a, b) = t.split_once(char::is_whitespace).unwrap_or((t, "")); (a.into(), b.trim().to_uppercase()) }
const ALL: &[&str] = &["ОБЩИЕ", "OVERALL"];

impl Builder {
    fn new(report: bool) -> Builder {
        let known = value(Set { which: KNOWN, items: Default::default(), said: Cell::new(false), known: RefCell::new(Value::Undefined) });
        let mut lists: Vec<Value> = (0..KNOWN).map(|k| value(Set { which: k, items: Default::default(), said: Cell::new(false), known: RefCell::new(known.clone()) })).collect();
        lists.push(known);
        Builder { report, text: Default::default(), params: Value::obj(Obj::Struct(Default::default())), lists, source: RefCell::new(Value::Undefined), result: RefCell::new(Value::Undefined), props: Default::default() }
    }
    /// The fields the text offers.
    fn offer(&self) {
        let (c, k) = (cut(&self.text.borrow()), list(self, KNOWN));
        k.items.borrow_mut().clear();
        let t = self.text.borrow();
        let mut more = vec![];
        for b in t.split('{').skip(1).filter_map(|b| b.split('}').next()) { let b = b.trim(); let w: String = b.chars().take_while(|c| c.is_alphanumeric()).collect(); let u = w.to_uppercase(); if matches!(u.as_str(), "ВЫБРАТЬ" | "SELECT" | "ГДЕ" | "WHERE") { more.extend(commas(&b[w.len()..]).into_iter().map(aliased)) } }
        more.extend(commas(&c.offered).into_iter().map(aliased));
        for (_, n) in c.fields.iter().chain(&more) { if !n.is_empty() && *n != "*" && k.find(&n.to_lowercase()).is_none() { k.add(n, "", "", None); } }
    }
    /// `ЗаполнитьНастройки`: the lists say what the text says.
    fn fill(&self, i: &Interp) -> Res<()> {
        for k in FIELDS..KNOWN { let l = list(self, k); if k != FILTER { l.items.borrow_mut().clear() } l.said.set(k != FILTER) }
        if let Some(t) = self.table(i)? { for n in names(&t)? { list(self, FIELDS).add(&n, "", "", None); } return Ok(()) }
        self.offer();
        let c = cut(&self.text.borrow());
        for (_, n) in &c.fields { if !n.is_empty() { list(self, FIELDS).add(n, "", "", None); } }
        for o in commas(&c.order) { let (n, w) = worded(o); let w = if matches!(w.as_str(), "УБЫВ" | "DESC") { "Убыв" } else { "Возр" }; list(self, ORDER).add(&n, "", "", Some(sys("НаправлениеСортировки", w))); }
        for d in commas(&c.by) { let (n, w) = worded(d); if ALL.contains(&n.to_uppercase().as_str()) { continue } let w = match w.as_str() { "ИЕРАРХИЯ" | "HIERARCHY" => "Иерархия", "ТОЛЬКО ИЕРАРХИЯ" | "ONLY HIERARCHY" => "ТолькоИерархия", _ => "Элементы" }; list(self, ROWS).add(&n, "", "", Some(sys("ТипИзмеренияПостроителяОтчета", w))); }
        Ok(())
    }
    /// The query as the settings want it, with its parameters. `totals`: with `ИТОГИ`.
    fn made(&self, i: &Interp, totals: bool) -> Res<(String, Value)> {
        let c = cut(&self.text.borrow());
        let params = RefCell::new(vec![]);
        let mut names = HashSet::new();
        if let Value::Obj(p) = &self.params { if let Obj::Struct(p) = &**p { for n in p.borrow().iter() { names.insert(n.low.to_string()); struct_put(&params, &n.name, n.value.clone())? } } }
        // conditions by the names of fields
        let mut conds: Vec<(String, String, Cell<bool>)> = vec![];
        for x in list(self, FILTER).list() {
            let Some(x) = of::<Item>(&x).filter(|x| x.used()) else { continue };
            let (how, n) = (x.text("видсравнения"), format!("ОтборПостроителя{}", conds.len()));
            let set = |n: &str, v: Value| struct_put(&params, n, v);
            let t = match how.as_str() {
                h if h.starts_with("Интервал") => {
                    set(&format!("{n}С"), x.of("значениес"))?; set(&format!("{n}По"), x.of("значениепо"))?;
                    let (a, b) = match h { "ИнтервалВключаяНачало" => (">=", "<"), "ИнтервалВключаяОкончание" => (">", "<="), "ИнтервалВключаяГраницы" => (">=", "<="), _ => (">", "<") };
                    format!("(\u{2} {a} &{n}С И \u{2} {b} &{n}По)")
                }
                h => { let t = condition(h, "\u{2}", &n).ok_or_else(|| format!("Отбор: вид сравнения «{h}» не поддерживается"))?; set(&n, operand(i, h, x.of("значение"))?)?; t }
            };
            conds.push((x.text("путькданным").to_lowercase(), t, Cell::new(false)));
        }
        // fields that the list of the query lacks
        let mut wanted: BTreeMap<String, String> = BTreeMap::new();
        let mut extra = String::new();
        for k in [FIELDS, ROWS, COLS, ORDER] { list(self, k).each(|x| if x.used() { let p = x.text("путькданным"); wanted.insert(p.to_lowercase(), p); }) }
        for (low, path) in &wanted {
            if c.fields.iter().any(|f| f.1.to_lowercase() == *low) { continue }
            let Some((a, rest)) = low.split_once('.') else { continue };
            if let Some(f) = c.fields.iter().find(|f| f.1.to_lowercase() == a) { let rest = &path[path.len() - rest.len()..]; extra += &format!(", {}.{rest} КАК {}", f.0, path.replace('.', "")) }
        }
        let mut body = c.head.replace('\u{1}', &format!("{extra} "));
        let find = |name: &str, e: &str| -> Vec<String> { conds.iter().filter_map(|(p, t, used)| { let rest = if p == name { "" } else { p.strip_prefix(name).filter(|r| r.starts_with('.'))? }; used.set(true); Some(t.replace('\u{2}', &format!("{e}{rest}"))) }).collect() };
        let run = |t: &str| expand_by(t, &names, &wanted, &mut |n, e| Ok(find(n, e)));
        let mut parts = run(&body)?;
        // a filter by a field that the text has no `{ГДЕ …}` for: by the expression of the field
        let left: Vec<&(String, String, Cell<bool>)> = conds.iter().filter(|c| !c.2.get()).collect();
        if !left.is_empty() {
            for (p, ..) in left {
                let a = p.split('.').next().unwrap_or("");
                let Some(f) = c.fields.iter().find(|f| f.1.to_lowercase() == a).filter(|_| !c.united) else { return Err(format!("Отбор построителя: поле «{p}» не найдено в запросе").into()) };
                body += &format!(" {{ГДЕ {}.* КАК {}}}", f.0, f.1);
            }
            parts = run(&body)?;
        }
        let mut out = parts.pop().ok_or("Построитель: не задан текст запроса")?;
        let mut before = if c.before.trim().is_empty() { vec![] } else { run(&c.before)? };
        let flat = |p: String| p.replace('.', "");
        let say = |k: usize, old: &str, f: &dyn Fn(&Item) -> String| { let l = list(self, k); if !l.said.get() { return old.to_string() } let mut v = vec![]; l.each(|x| if x.used() { v.push(f(x)) }); v.join(", ") };
        // a field of the text that is not among the chosen ones may still be named in the order: it is there as before
        let order = say(ORDER, &c.order, &|x| { let p = x.text("путькданным"); format!("{}{}", if c.fields.iter().any(|f| f.1.eq_ignore_ascii_case(p.split('.').next().unwrap_or(""))) { flat(p) } else { p }, if x.text("направление") == "Убыв" { " УБЫВ" } else { "" }) });
        if !order.is_empty() { out += &format!(" УПОРЯДОЧИТЬ ПО {order}") }
        if totals {
            let dim = |x: &Item| format!("{}{}", flat(x.text("путькданным")), match x.text("типизмерения").as_str() { "Иерархия" => " ИЕРАРХИЯ", "ТолькоИерархия" => " ТОЛЬКО ИЕРАРХИЯ", _ => "" });
            let own: Vec<&str> = commas(&c.by).into_iter().filter(|d| !ALL.contains(&d.to_uppercase().as_str())).collect();
            let mut by: Vec<String> = commas(&c.by).into_iter().filter(|d| ALL.contains(&d.to_uppercase().as_str())).map(String::from).collect();
            by.extend([say(ROWS, &own.join(", "), &dim), say(COLS, "", &dim)].into_iter().filter(|t| !t.is_empty()));
            if !by.is_empty() { out += &format!(" ИТОГИ {} ПО {}", c.sums, by.join(", ")) }
        }
        if c.auto { out += " АВТОУПОРЯДОЧИВАНИЕ" }
        before.push(out);
        Ok((before.join(";\n"), Value::obj(Obj::Struct(params))))
    }
    /// The table that is given instead of a query.
    fn table(&self, i: &Interp) -> Res<Option<Value>> {
        let v = self.source.borrow().clone();
        let v = match of::<Source>(&v) { Some(s) => s.0.borrow().clone(), None => v };
        Ok(match &v { Value::Undefined => None, Value::Obj(o) if matches!(&**o, Obj::Result(_)) => Some(i.call_method(&v, "Выгрузить", vec![])?), Value::Obj(o) if matches!(&**o, Obj::Table(_)) => Some(v.clone()), _ => return Err("ИсточникДанных: нужна таблица значений или результат запроса".into()) })
    }
    fn run(&self, i: &Interp) -> Res<()> {
        let r = match self.table(i)? {
            Some(t) => t,
            None => { let (t, p) = self.made(i, true)?; i.call_method(&asked(i, &t, &p)?, "Выполнить", vec![])? }
        };
        *self.result.borrow_mut() = r;
        Ok(())
    }
    /// `Вывести`: three rows and two columns are for the heading and the marks of levels, as the usual look of the builder has them; then the table.
    fn output(&self, i: &Interp, to: &Value) -> Res<()> {
        let table = match self.table(i)? { Some(t) => t, None => { let (t, p) = self.made(i, false)?; let r = i.call_method(&asked(i, &t, &p)?, "Выполнить", vec![])?; i.call_method(&r, "Выгрузить", vec![])? } };
        let c = cut(&self.text.borrow());
        let own = names(&table)?;
        let title = |n: &str| { let mut t = String::new(); for k in [FIELDS, ROWS, COLS] { list(self, k).each(|x| if t.is_empty() && x.text("путькданным").replace('.', "").eq_ignore_ascii_case(n) { t = x.text("представление") }) } if t.is_empty() { t = i.get(&table, "колонки").and_then(|c| i.get(&c, &n.to_lowercase())).and_then(|c| i.get(&c, "заголовок")).and_then(|t| i.text(&t)).unwrap_or_default(); if t == n { t.clear() } } if t.is_empty() { crate::ui::label(n) } else { t } };
        let new = Part::new;
        let schema = new("СхемаКомпоновкиДанных");
        let under = |v: &Value, k: &str, x: Value| { if let Some(l) = part_of(v).map(|p| p.at(k)) { if let Some(l) = part_of(&l) { l.items.borrow_mut().push(x) } } };
        let set = new("НаборДанныхОбъектСхемыКомпоновкиДанных");
        if let Some(p) = part_of(&set) { p.put("имя", Value::str("Данные")); p.put("имяобъекта", Value::str("Данные")) }
        for n in &own { let f = new("ПолеНабораДанныхСхемыКомпоновкиДанных"); if let Some(p) = part_of(&f) { for k in ["поле", "путькданным"] { p.put(k, Value::str(n)) } p.put("заголовок", Value::str(&title(n))) } under(&set, "поля", f) }
        under(&schema, "наборыданных", set);
        let sums: Vec<(String, String)> = commas(&c.sums).into_iter().map(|s| { let (e, _) = aliased(s); let n = s.rsplit(char::is_whitespace).next().unwrap_or("").to_string(); let inner = e.split_once('(').map_or("", |x| x.1).trim_end_matches(')').trim().to_string(); (if e.len() < s.trim().len() { n } else { inner }, e) }).collect();
        for (n, e) in &sums { let t = new("ПолеИтогаСхемыКомпоновкиДанных"); if let Some(p) = part_of(&t) { p.put("путькданным", Value::str(n)); p.put("выражение", Value::str(e)) } under(&schema, "поляитога", t) }
        let dims = |k: usize| -> Vec<String> { let l = list(self, k); let mut v = vec![]; if l.said.get() { l.each(|x| if x.used() { v.push(x.text("путькданным").replace('.', "")) }) } else if k == ROWS { v = commas(&c.by).into_iter().map(|d| worded(d).0).filter(|d| !ALL.contains(&d.to_uppercase().as_str())).collect() } v };
        let (rows, cols) = (dims(ROWS), dims(COLS));
        let chosen: Vec<String> = { let l = list(self, FIELDS); let mut v = vec![]; if l.said.get() { l.each(|x| if x.used() { v.push(x.text("путькданным").replace('.', "")) }) } else { v = own.clone() } v.retain(|n| own.iter().any(|o| o.eq_ignore_ascii_case(n))); v };
        let details = matches!(at(&self.props, OWN, 7), Value::Bool(true)) && (cols.is_empty() && chosen.iter().any(|n| !rows.contains(n) && !sums.iter().any(|s| s.0.eq_ignore_ascii_case(n))) || rows.is_empty() && cols.is_empty());
        let settings = new("НастройкиКомпоновкиДанных");
        for n in chosen.iter().filter(|n| cols.is_empty() || !rows.contains(n) && !cols.contains(n)) { let f = new("ВыбранноеПолеКомпоновкиДанных"); if let Some(p) = part_of(&f) { p.put("поле", sys("ПолеКомпоновкиДанных", n)) } under(&settings, "выбор", f) }
        let one = |kind: &str, by: Option<&String>| {
            let g = new(kind);
            if let Some(n) = by { let f = new("ПолеГруппировкиКомпоновкиДанных"); if let Some(p) = part_of(&f) { p.put("поле", sys("ПолеКомпоновкиДанных", n)) } under(&g, "полягруппировки", f) }
            under(&g, "выбор", new("АвтоВыбранноеПолеКомпоновкиДанных"));
            under(&g, "порядок", new("АвтоЭлементПорядкаКомпоновкиДанных"));
            g
        };
        // groups one inside of another, details at the bottom
        let nested = |kind: &str, by: &[String], bottom: bool| { let mut v: Option<Value> = bottom.then(|| one(kind, None)); for n in by.iter().rev() { let g = one(kind, Some(n)); if let Some(x) = v.take() { under(&g, "структура", x) } v = Some(g) } v };
        if cols.is_empty() { if let Some(g) = nested("ГруппировкаКомпоновкиДанных", &rows, details) { under(&settings, "структура", g) } }
        else {
            let t = new("ТаблицаКомпоновкиДанных");
            for (k, by) in [("строки", &rows), ("колонки", &cols)] { if let Some(g) = nested("ГруппировкаТаблицыКомпоновкиДанных", by, false) { under(&t, k, g) } }
            under(&t, "выбор", new("АвтоВыбранноеПолеКомпоновкиДанных"));
            under(&settings, "структура", t);
        }
        let sheet = || i.create("табличныйдокумент", &[]);
        let inner = sheet()?;
        let data = RefCell::new(vec![]);
        struct_put(&data, "Данные", table)?;
        i.compose(&schema, &settings, &Value::obj(Obj::Struct(data)), &inner)?;
        let area = |d: &Value, a: [i64; 4]| i.call_method(d, "Область", a.iter().map(|n| Value::int(*n)).collect());
        let top = sheet()?;
        let head = area(&top, [2, 3, 2, 3])?;
        let show = |k: usize| matches!(at(&self.props, OWN, k), Value::Bool(true));
        let said = |k: usize| i.text(&at(&self.props, OWN, k));
        i.set(&head, "текст", if show(2) { Value::str(&said(0)?) } else { Value::str("") })?;
        i.set(&head, "размещениетекста", sys("ТипРазмещенияТекстаТабличногоДокумента", "Авто"))?;
        i.set(&area(&top, [3, 3, 3, 3])?, "текст", Value::str(""))?;
        i.call_method(to, "Вывести", vec![top])?;
        let side = sheet()?;
        i.set(&area(&side, [1, 1, 1, 2])?, "ширинаколонки", Value::int(2))?;
        i.call_method(to, "Вывести", vec![side])?;
        i.call_method(to, "Присоединить", vec![inner])?;
        if show(3) && !said(1)?.is_empty() { let foot = sheet()?; i.set(&area(&foot, [2, 3, 2, 3])?, "текст", Value::str(&said(1)?))?; i.call_method(to, "Вывести", vec![foot])?; }
        Ok(())
    }
}
fn asked(i: &Interp, text: &str, params: &Value) -> Res {
    let q = i.create("запрос", &[Value::str(text)])?;
    if let Value::Obj(p) = params { if let Obj::Struct(p) = &**p { for n in p.borrow().iter() { i.call_method(&q, "УстановитьПараметр", vec![Value::str(&n.name), n.value.clone()])?; } } }
    Ok(q)
}
fn names(t: &Value) -> Res<Vec<String>> { Ok(match t { Value::Obj(o) => match &**o { Obj::Table(t) => t.cols.borrow().iter().map(|c| c.name.to_string()).collect(), _ => vec![] }, _ => vec![] }) }
impl Extra for Builder {
    fn kind(&self) -> &'static str { if self.report { "ПостроительОтчета" } else { "ПостроительЗапроса" } }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        if let Some(k) = LISTS.iter().position(|l| l.0 == low || l.1 == low) { return Ok(Some(self.lists[k].clone())) }
        Ok(Some(match low {
            "текст" | "text" => Value::str(&self.text.borrow()), "параметры" | "parameters" => self.params.clone(), "результат" | "result" => self.result.borrow().clone(), "источникданных" | "datasource" => self.source.borrow().clone(),
            low => return Ok(slot(OWN, low).filter(|_| self.report).map(|k| at(&self.props, OWN, k))),
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        match low {
            "текст" | "text" => { *self.text.borrow_mut() = i.text(v)?; *self.source.borrow_mut() = Value::Undefined; for k in [FIELDS, ORDER, ROWS, COLS] { let l = list(self, k); l.items.borrow_mut().clear(); l.said.set(false) } self.offer() }
            "источникданных" | "datasource" => *self.source.borrow_mut() = v.clone(),
            low => { let Some(k) = slot(OWN, low).filter(|_| self.report) else { return Ok(false) }; put(&self.props, k, v.clone()) }
        }
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "заполнитьнастройки" | "fillsettings" => { self.fill(i)?; Value::Undefined }
            "выполнить" | "execute" => { self.run(i)?; Value::Undefined }
            "получитьзапрос" | "getquery" => { let (t, p) = self.made(i, true)?; asked(i, &t, &p)? }
            "вывести" | "put" if self.report => { let to = match given(a, 0) { Some(v) => v.clone(), None => i.create("табличныйдокумент", &[])? }; self.output(i, &to)?; to }
            "получитьнастройки" | "getsettings" => value(Kept((FIELDS..KNOWN).map(|k| list(self, k).list().iter().filter_map(of::<Item>).map(|x| x.props.borrow().clone()).collect()).collect())),
            "установитьнастройки" | "setsettings" => {
                let v = need(a, 0)?;
                let kept = of::<Kept>(v).ok_or("Нужны НастройкиПостроителяОтчета")?;
                for (k, items) in kept.0.iter().enumerate() { let l = list(self, k); if items.is_empty() && !l.said.get() { continue } l.said.set(true); *l.items.borrow_mut() = items.iter().map(|p| value(Item { kind: LISTS[k].3, props: RefCell::new(p.clone()) })).collect() }
                Value::Undefined
            }
            "оформитьмакет" | "applyappearance" if self.report => Value::Undefined,
            _ => return Ok(None),
        }))
    }
}
pub(crate) fn new(_: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "построительотчета" | "reportbuilder" => value(Builder::new(true)), "построительзапроса" | "querybuilder" => value(Builder::new(false)),
        "описаниеисточникаданных" | "datasourcedescription" => value(Source(RefCell::new(given(a, 0).cloned().unwrap_or(Value::Undefined)))),
        _ => return Ok(None),
    }))
}
