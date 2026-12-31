//! Makes a report: reads the data sets of a schema, groups the rows by the settings and puts them into a spreadsheet document or a value table.
use crate::dcs::{part_of, sys, Part};
use crate::interp::{num, truth, Interp, Res};
use crate::lexer::Sym;
use crate::meta::Ty;
use crate::objects::{Col, Key, Named, Obj};
use crate::query::{self, Q};
use crate::report::{Key as Chain, Plain};
use crate::sheet::{Align, Cell, Data, Font, Row, Style};
use crate::value::{self, Value};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::cmp::Ordering;
use crate::fast::Map as HashMap;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
#[path = "drill.rs"]
pub(crate) mod drill;

/// The rows of a group and the fields it is made by. The first scope is the whole report.
#[derive(Clone, Default)]
struct Scope {
    fields: Rc<Vec<String>>, rows: Rc<Vec<usize>>, /** Its number among all and inside of its parent. */ at: (usize, usize),
    /// The value of a period that has no rows: it was put in by `ТипДополнения`.
    own: Option<Value>,
    /// Rows of all groups around it, and which of them is this one.
    near: Option<(Rc<Vec<Rc<Vec<usize>>>>, usize)>,
    /// The name of its group in the settings, in lower case.
    name: Rc<String>,
    /// A column of a cross table or a series of a chart: all its rows, not only those of the row it is in.
    over: Option<Rc<Vec<usize>>>,
    /// It is one record, not a group.
    record: bool,
    /// The fields and values of all groups down to this one; `None`: a value that cannot be kept, or nobody asks.
    key: Option<Rc<Chain>>,
}
/// The groups beside one, as `КлассификацияABC` and running totals see them: how to evaluate something for each.
struct Peers { base: Vec<Scope>, at: usize, all: Rc<Vec<Rc<Vec<usize>>>>, me: usize, /** Only these rows of each: of the column in a cross table. */ cut: Option<Rc<Vec<usize>>> }
impl Peers {
    fn rows(&self, k: usize) -> Rc<Vec<usize>> { match &self.cut { None => self.all[k].clone(), Some(c) => { let c: HashSet<usize> = c.iter().copied().collect(); Rc::new(self.all[k].iter().copied().filter(|r| c.contains(r)).collect()) } } }
    /// The scopes of the one with this number.
    fn scopes(&self, k: usize) -> Vec<Scope> { let mut s = self.base.clone(); s[self.at].rows = self.all[k].clone(); if let Some(x) = s.last_mut() { x.rows = self.rows(k) } s }
}
type Places = HashMap<(String, usize, usize), (Rc<Vec<Rc<Vec<usize>>>>, Option<Rc<Vec<usize>>>, Rc<Vec<i64>>)>;
/// A number and the rows it was counted of.
type Counted = (Rc<Vec<usize>>, Value);
/// What the schema says about a field.
struct Info { title: String, looks: Value, show: Option<Q>, sort: Option<(Q, bool)>, /** `dimension`, `period`, `opening`, `closing`. */ role: String }
#[derive(Default)]
struct Raw { cols: Vec<(String, Ty)>, rows: Vec<Vec<Value>> }
/// Column with the number of the data set a row came from, when some sets are not linked.
const FROM: &str = " набор";
struct Run<'a> {
    i: &'a Interp, cols: HashMap<String, usize>, raw: Raw, calc: HashMap<String, Q>, totals: HashMap<String, Vec<(Vec<String>, Q)>>,
    params: HashMap<String, Value>, info: HashMap<String, Info>, /** Titles of the parameters of the schema. */ named: HashMap<String, String>,
    /// Sets that are not linked to each other: the fields of each.
    parts: Vec<HashSet<String>>,
    /// Counted fields that are being evaluated.
    inside: RefCell<Vec<String>>, parsed: RefCell<HashMap<String, Rc<Q>>>, texts: RefCell<HashMap<Key, String>>,
    /// Conditional appearance: of the report, then of the groups around.
    looks: Vec<Value>,
    order: Vec<Value>, chosen: Value,
    /// Fields that are being counted now: one that needs itself is an error.
    busy: std::cell::Cell<usize>,
    /// Fields that settings add: variants of those that choose, and which ones have an expression for totals.
    cases: HashMap<String, Vec<Value>>, mine: HashSet<String>,
    /// Classes and places of groups that are already counted.
    places: RefCell<Places>,
    styles: RefCell<Vec<Rc<Style>>>, /** Rows of the columns of a cross table, to look into. */ members: RefCell<HashMap<usize, (Rc<Vec<usize>>, Rc<HashSet<usize>>)>>,
    /// Numbers of the whole report that its groups are compared with: each is counted once.
    whole: RefCell<HashMap<(String, usize), Counted>>,
    /// The chart of a plain report, made of its rows while they are put out.
    auto: RefCell<Option<Auto>>,
    /// Balances are given by documents: they are added up.
    flat: bool,
}
/// A report as a chart: the first groups with their numbers, the second ones as series.
#[derive(Default)]
struct Auto { points: Vec<(String, Rc<Chain>)>, values: Vec<Vec<Option<Decimal>>>, series: Vec<Line>, at: HashMap<Chain, usize>, res: Vec<String> }
struct Line { name: String, key: Chain, value: Value, rows: Vec<usize>, /** For a point, the numbers of all resources. */ values: BTreeMap<usize, Vec<Option<Decimal>>> }
const POINTS: usize = 400;
const SERIES: usize = 60;
#[derive(Clone)]
struct Pick { low: String, title: String, folder: String }
/// A group that is made of rows. `kids`: the ones under it in the hierarchy of a catalog.
struct Inst { rows: Rc<Vec<usize>>, value: Option<Value>, kids: Vec<Inst>, folder: bool }
struct Level { dims: Vec<Pick>, detail: bool }
#[derive(Clone, Default)]
struct Look { format: String, text: Option<String>, fore: Option<[u8; 3]>, back: Option<[u8; 3]>, font: Option<Font>, across: Option<Align>, min: f32, max: f32, red: bool }
/// A column of a cross table: its scope, `None` for the totals; what stands over it; a resource.
struct Across { scope: Option<Scope>, heads: Vec<String>, res: usize }

const MONTHS: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const HEAD: [u8; 3] = [0xDF, 0xF1, 0xEC];
const GROUP: [u8; 3] = [0xF3, 0xF3, 0xF3];

fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }
pub(crate) fn empty(v: &Value) -> bool { match v { Value::Undefined | Value::Null => true, Value::Str(s) => s.trim().is_empty(), Value::Num(n) => n.is_zero(), Value::Date(d) => *d == 0, Value::Ref(_, id) => *id == [0; 16], _ => false } }
/// The elements of an array or of a list of values.
pub(crate) fn elements(v: &Value) -> Option<Vec<Value>> {
    let Value::Obj(o) = v else { return None };
    match &**o { Obj::Array(a) => Some(a.borrow().clone()), Obj::Choice(t) => Some(t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, r) = &**r { r.borrow().first().cloned() } else { None }).collect()), _ => None }
}
/// The path of a field: the text of `ПолеКомпоновкиДанных`.
pub(crate) fn path_of(v: &Value) -> Option<String> { match v { Value::Sys(k, t) if &**k == "ПолеКомпоновкиДанных" => Some(t.to_string()), _ => None } }
/// A field of the settings, not of the schema: no query knows it.
fn is_user(low: &str) -> bool { low.starts_with("пользовательскиеполя.") || low.starts_with("userfields.") }
fn has_text(q: Option<&Q>) -> bool { !matches!(q, None | Some(Q::Const(Value::Undefined))) }
/// An expression. A name of a column in `ТаблицаЗначений(Товар КАК Т)` becomes a parameter of its own that begins with \u{1}.
fn expression(t: &str) -> Result<Q, String> {
    let low = t.to_lowercase();
    if !low.contains("таблицазначений") && !low.contains("valuetable") { return query::expression(t) }
    let (mut out, mut depth, mut last, c) = (String::new(), vec![], String::new(), t.chars().collect::<Vec<_>>());
    let mut i = 0;
    while i < c.len() {
        let s = i;
        if c[i] == '"' { i += 1; while i < c.len() && c[i] != '"' { i += 1 } i = (i + 1).min(c.len()); last.clear() } else if c[i].is_alphanumeric() || c[i] == '_' {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1 }
            last = c[s..i].iter().collect::<String>().to_lowercase();
            if matches!(last.as_str(), "как" | "as") && depth.last() == Some(&true) {
                while i < c.len() && c[i].is_whitespace() { i += 1 }
                let n = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1 }
                out.extend([',', '"', '\u{1}']);
                out.extend(&c[n..i]);
                out.push('"');
                continue;
            }
        } else {
            match c[i] { '(' => depth.push(matches!(last.as_str(), "таблицазначений" | "valuetable")), ')' => { depth.pop(); } _ => {} }
            if !c[i].is_whitespace() { last.clear() }
            i += 1;
        }
        out.extend(&c[s..i]);
    }
    query::expression(&out)
}
/// `Сумма(Сумма) Убыв, Товар`: expressions of an order, and whether each goes down. `Автоупорядочивание` is not one of them: references are always in the order of their texts.
fn order_of(t: &str) -> Vec<(String, bool)> {
    commas(t).into_iter().map(|t| match t.rsplit_once(char::is_whitespace) { Some((e, w)) if matches!(w.to_lowercase().as_str(), "убыв" | "desc") => (e.trim().to_string(), true), Some((e, w)) if matches!(w.to_lowercase().as_str(), "возр" | "asc") => (e.trim().to_string(), false), _ => (t.to_string(), false) }).filter(|x| !matches!(x.0.to_lowercase().as_str(), "автоупорядочивание" | "autoorder")).collect()
}
fn table(names: &[String], rows: Vec<Vec<Value>>) -> Value {
    let t = crate::objects::Table::default();
    for n in names { let s = Sym::new(n); t.cols.borrow_mut().push(Col { name: s.name, low: s.low, ty: Ty { any: true, ..Default::default() } }); }
    for r in rows { t.push(r); }
    Value::obj(Obj::Table(t))
}
/// Rows of an array, a list or a value table; an array has one column. The names are those of the table.
fn rows_of(v: &Value) -> Option<(Vec<String>, Vec<Vec<Value>>)> {
    if let Value::Obj(o) = v { if let Obj::Table(t) = &**o { return Some((t.cols.borrow().iter().map(|c| c.name.to_string()).collect(), t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, r) = &**r { Some(r.borrow().clone()) } else { None }).collect())) } }
    Some((vec![], elements(v)?.into_iter().map(|v| vec![v]).collect()))
}
/// Numbers of columns by their names or numbers from 1.
fn columns_of(names: &[String], t: &str) -> Res<Vec<usize>> { commas(t).into_iter().map(|n| n.parse::<usize>().ok().and_then(|k| k.checked_sub(1)).filter(|k| *k < names.len()).or_else(|| names.iter().position(|x| x.to_lowercase() == n.to_lowercase())).ok_or_else(|| format!("Колонка «{n}» не найдена").into())).collect() }
/// Functions whose parameter may be a collection made by another function.
fn gives_rows(f: &str) -> bool { f.starts_with("вычислитьвыражениесгруппировкой") || matches!(f, "массив" | "таблицазначений" | "свернуть" | "получитьчасть" | "упорядочить") }
/// Russian names of functions the language of queries has no names for.
fn ru(f: &str) -> &str {
    const NAMES: [(&str, &str); 58] = [("eval", "вычислить"), ("evalexpression", "вычислитьвыражение"), ("evalexpressionwithgrouparray", "вычислитьвыражениесгруппировкоймассив"), ("evalexpressionwithgroupvaluetable", "вычислитьвыражениесгруппировкойтаблицазначений"),
        ("array", "массив"), ("valuetable", "таблицазначений"), ("groupby", "свернуть"), ("getpart", "получитьчасть"), ("order", "упорядочить"), ("joinstrings", "соединитьстроки"), ("concatenatestrings", "соединитьстроки"), ("groupprocessing", "групповаяобработка"),
        ("every", "каждый"), ("any", "любой"), ("rank", "местовпорядке"), ("classificationabc", "классификацияabc"), ("level", "уровень"), ("serialnumber", "номерпопорядку"), ("groupserialnumber", "номерпопорядкувгруппировке"),
        ("stddev_pop", "стандартноеотклонениегенеральнойсовокупности"), ("stddev_samp", "стандартноеотклонениевыборки"), ("var_pop", "дисперсиягенеральнойсовокупности"), ("var_samp", "дисперсиявыборки"), ("covar_pop", "ковариациягенеральнойсовокупности"), ("covar_samp", "ковариациявыборки"), ("corr", "корреляция"),
        ("regr_slope", "регрессиянаклон"), ("regr_intercept", "регрессияотрезок"), ("regr_count", "регрессияколичество"), ("regr_r2", "регрессияr2"), ("regr_avgx", "регрессиясреднееx"), ("regr_avgy", "регрессиясреднееy"), ("regr_sxx", "регрессияsxx"), ("regr_syy", "регрессияsyy"), ("regr_sxy", "регрессияsxy"),
        ("quarter", "квартал"), ("week", "неделя"), ("dayofyear", "деньгода"), ("weekday", "деньнедели"), ("minute", "минута"), ("second", "секунда"), ("valuetype", "типзначения"), ("format", "формат"), ("string", "строка"), ("stringlength", "длинастроки"),
        // the same letters in the other alphabet
        ("классификацияавс", "классификацияabc"), ("регрессиясреднеех", "регрессиясреднееx"), ("регрессиясреднееу", "регрессиясреднееy"), ("arccos", "acos"), ("arcsin", "asin"), ("arctan", "atan"), ("universaltime", "универсальноевремя"), ("localtime", "местноевремя"), ("round", "окр"), ("int", "цел"), ("uuid", "уникальныйидентификатор"), ("currentdate", "текущаядата"), ("valueisfilled", "значениезаполнено")];
    NAMES.iter().find(|n| n.0 == f).map_or(f, |n| n.1)
}
/// `ПОДОБНО`: % is any text, _ is any character, [а-я] is one of these.
fn like(t: &[char], m: &[char]) -> bool {
    match m.first() {
        None => t.is_empty(),
        Some('%') => (0..=t.len()).any(|k| like(&t[k..], &m[1..])),
        Some('_') => !t.is_empty() && like(&t[1..], &m[1..]),
        Some('[') if m.contains(&']') => {
            let end = m.iter().position(|c| *c == ']').unwrap_or(0);
            let (not, set) = if m[1] == '^' { (true, &m[2..end]) } else { (false, &m[1..end]) };
            let has = |c: char| (0..set.len()).any(|k| if set.get(k + 1) == Some(&'-') && k + 2 < set.len() { (set[k]..=set[k + 2]).contains(&c) } else { set[k] == c });
            t.first().is_some_and(|c| has(*c) != not) && like(&t[1..], &m[end + 1..])
        }
        Some(c) => t.first() == Some(c) && like(&t[1..], &m[1..]),
    }
}
/// A number from statistics and trigonometry; what is not a number has no value.
fn real(x: f64) -> Value { use rust_decimal::prelude::FromPrimitive; Decimal::from_f64(x).map_or(Value::Null, |d| Value::Num(d.normalize())) }
fn float(v: &Value) -> Res<f64> { Ok(rust_decimal::prelude::ToPrimitive::to_f64(&num(v)?).unwrap_or(f64::NAN)) }
fn named(name: &str, v: Value) -> Named { let s = Sym::new(name); Named { name: s.name, low: s.low, value: v } }
/// The longest of the names that the path starts with, and the rest of it.
fn prefix<'a, T>(path: &'a str, get: impl Fn(&str) -> Option<T>) -> Option<(T, &'a str)> {
    let mut end = path.len();
    loop {
        if let Some(t) = get(&path[..end]) { return Some((t, path[end..].trim_start_matches('.'))) }
        end = path[..end].rfind('.')?;
    }
}
/// A condition of a filter as a text of the query language. `None`: the comparison needs no value. The name is that of the parameter.
pub(crate) fn condition(how: &str, field: &str, n: &str) -> Option<String> {
    Some(match how {
        "Равно" => format!("{field} = &{n}"), "НеРавно" => format!("{field} <> &{n}"), "Больше" => format!("{field} > &{n}"), "БольшеИлиРавно" => format!("{field} >= &{n}"), "Меньше" => format!("{field} < &{n}"), "МеньшеИлиРавно" => format!("{field} <= &{n}"),
        "ВСписке" => format!("{field} В (&{n})"), "НеВСписке" => format!("НЕ {field} В (&{n})"), "ВИерархии" | "ВСпискеПоИерархии" => format!("{field} В ИЕРАРХИИ (&{n})"), "НеВИерархии" | "НеВСпискеПоИерархии" => format!("НЕ {field} В ИЕРАРХИИ (&{n})"),
        "Содержит" | "НачинаетсяС" | "Подобно" => format!("{field} ПОДОБНО &{n}"), "НеСодержит" | "НеНачинаетсяС" | "НеПодобно" => format!("НЕ {field} ПОДОБНО &{n}"),
        _ => return None,
    })
}
/// The value for such a parameter.
pub(crate) fn operand(i: &Interp, how: &str, v: Value) -> Res {
    let v = match part_of(&v) { Some(p) if p.kind == "СтандартнаяДатаНачала" => i.get(&v, "дата")?, _ => v };
    Ok(match how { "Содержит" | "НеСодержит" => Value::str(&format!("%{}%", i.text(&v)?)), "НачинаетсяС" | "НеНачинаетсяС" => Value::str(&format!("{}%", i.text(&v)?)), _ => match elements(&v) { Some(v) => array(v), None if how.contains("Списке") => array(vec![v]), None => v } })
}

// ---- the text of a query with `{…}`

/// What the settings give to the extensions of a query.
struct Given<'a> { params: &'a HashSet<String>, need: &'a BTreeMap<String, String>, cond: &'a mut dyn FnMut(&str, &str) -> Res<Vec<String>> }
/// Splits by commas that are not inside of brackets or strings.
pub(crate) fn commas(t: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quoted) = (vec![], 0, 0, false);
    for (i, c) in t.char_indices() { match c { '"' => quoted = !quoted, _ if quoted => {} '(' | '{' => depth += 1, ')' | '}' => depth -= 1, ',' if depth == 0 => { out.push(&t[from..i]); from = i + 1 } _ => {} } }
    out.push(&t[from..]);
    out.into_iter().map(str::trim).filter(|t| !t.is_empty()).collect()
}
/// `Т.Склад КАК Склад`, `Т.Склад.*`: the expression and the name.
pub(crate) fn aliased(t: &str) -> (String, String) {
    let words: Vec<&str> = t.split_whitespace().collect();
    if let [.., k, name] = words[..] { if matches!(k.to_uppercase().as_str(), "КАК" | "AS") { let at = t.rfind(k).unwrap_or(t.len()); return (t[..at].trim().trim_end_matches(".*").into(), name.trim_end_matches(".*").into()) } }
    let e = t.trim().trim_end_matches(".*");
    (e.into(), e.rsplit('.').next().unwrap_or(e).trim_matches(['(', ')', ' ']).into())
}
/// A whole condition, not a field.
fn is_condition(t: &str) -> bool {
    let (mut quoted, mut word) = (false, String::new());
    for c in t.chars().chain([' ']) {
        if c == '"' { quoted = !quoted }
        if quoted { continue }
        if matches!(c, '=' | '<' | '>') { return true }
        if c.is_alphanumeric() || c == '_' || c == '.' { word.push(c) } else { if matches!(word.to_uppercase().as_str(), "В" | "IN" | "НЕ" | "NOT" | "ПОДОБНО" | "LIKE" | "МЕЖДУ" | "BETWEEN" | "ЕСТЬ" | "IS" | "ССЫЛКА" | "REFS" | "ИСТИНА" | "TRUE" | "ЛОЖЬ" | "FALSE") { return true } word.clear() }
    }
    false
}
/// Without comments, the number of lines stays.
fn bare(t: &str) -> String { t.lines().map(|l| { let mut quoted = false; let mut last = ' '; for (i, c) in l.char_indices() { if c == '"' { quoted = !quoted } if c == '/' && last == '/' && !quoted { return &l[..i - 1] } last = c } l }).collect::<Vec<_>>().join("\n") }
fn mentioned(t: &str) -> Vec<String> { t.split('&').skip(1).map(|t| t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>().to_lowercase()).collect() }
/// Conditions of one `{…}`: those with a parameter stay when it is given, the others come from the filter.
fn conditions(body: &str, g: &mut Given) -> Res<Vec<String>> {
    let mut out = vec![];
    for one in commas(body) {
        let (e, name) = aliased(one);
        let p = mentioned(&e);
        let whole = is_condition(&e);
        // `НЕ Т.Основание ЕСТЬ NULL КАК ТолькоСОснованием`: a field for the filter that is a condition itself
        let titled = e.len() < one.trim_end().trim_end_matches(".*").len();
        if p.is_empty() && !(whole && !titled) { out.extend((g.cond)(&name.to_lowercase(), &if whole { format!("({e})") } else { e })?) } else if p.iter().all(|p| g.params.contains(p)) { out.push(e) }
    }
    Ok(out)
}
/// The same for a query builder: parameters that are given, fields that are wanted, conditions by the name of a field and its expression.
pub(crate) fn expand_by(text: &str, params: &HashSet<String>, need: &BTreeMap<String, String>, cond: &mut dyn FnMut(&str, &str) -> Res<Vec<String>>) -> Res<Vec<String>> { expand(text, &mut Given { params, need, cond }) }
/// Marks of a join in braces.
const JOIN: (char, char) = ('\u{1}', '\u{2}');
/// Leaves out the joins in braces whose tables nobody asks for; the last is looked at first, because it may need the one before it.
fn joined(mut t: String) -> String {
    while let Some(a) = t.rfind(JOIN.0) {
        let Some(b) = t[a..].find(JOIN.1).map(|b| a + b) else { break };
        let (body, rest) = (t[a + 1..b].to_string(), format!("{} {}", &t[..a], &t[b + 1..]).to_lowercase());
        let words: Vec<&str> = body.split_whitespace().collect();
        let named: Vec<String> = words.windows(3).filter(|w| matches!(&*w[0].to_uppercase(), "КАК" | "AS") && matches!(&*w[2].to_uppercase(), "ПО" | "ON" | "ЛЕВОЕ" | "ПРАВОЕ" | "ПОЛНОЕ" | "ВНУТРЕННЕЕ" | "СОЕДИНЕНИЕ" | "LEFT" | "RIGHT" | "FULL" | "INNER" | "JOIN")).map(|w| format!("{}.", w[1].to_lowercase())).collect();
        let used = |n: &String| rest.match_indices(&**n).any(|(k, _)| !rest[..k].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '&')));
        // a table without a name, and `*`, may be used in a way not seen here
        let stays = named.is_empty() || rest.contains('*') || named.iter().any(used);
        t.replace_range(a..b + JOIN.1.len_utf8(), &if stays { format!(" {body} ") } else { " ".into() });
    }
    t
}
/// Gives the statements of the text, comments are dropped.
fn expand(text: &str, g: &mut Given) -> Res<Vec<String>> {
    // for each bracket: where its select list begins and where the text after ГДЕ does; where the part of ГДЕ is over; what `{ГДЕ …}` adds
    #[derive(Default)]
    struct At { list: usize, filter: Option<usize>, stop: Option<usize>, more: Vec<String>, /** Where the parameter of a virtual table begins. */ item: usize }
    /// Puts the conditions in at the end of the part of ГДЕ.
    fn close(out: &mut String, a: &mut At) {
        let end = *a.stop.get_or_insert(out.len());
        if a.more.is_empty() { return }
        let cond = std::mem::take(&mut a.more).join(" И ");
        let before = out.len();
        match a.filter { Some(p) => { out.insert_str(end, &format!(") И {cond} ")); out.insert_str(p, " (") } None => { out.insert_str(end, &format!(" ГДЕ {cond} ")); a.filter = Some(end + " ГДЕ ".len()) } }
        a.stop = Some(end + out.len() - before);
    }
    let (mut out, mut done, mut at) = (String::new(), vec![], vec![At::default()]);
    let c: Vec<char> = bare(text).chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '"' => { let s = i; i += 1; while i < c.len() && c[i] != '"' { i += 1 } i = (i + 1).min(c.len()); out.extend(&c[s..i]) }
            '(' => { at.push(At { item: out.len() + 1, ..Default::default() }); out.push('('); i += 1 }
            ',' => { out.push(','); if let Some(a) = at.last_mut() { a.item = out.len() } i += 1 }
            ')' => { if at.len() > 1 { if let Some(mut a) = at.pop() { close(&mut out, &mut a) } } out.push(')'); i += 1 }
            ';' => { if let Some(a) = at.last_mut() { close(&mut out, a) } done.push(joined(std::mem::take(&mut out))); at = vec![At::default()]; i += 1 }
            '{' => {
                let (s, mut depth, mut quoted) = (i + 1, 0, false);
                while i < c.len() { match c[i] { '"' => quoted = !quoted, '{' if !quoted => depth += 1, '}' if !quoted => { depth -= 1; if depth == 0 { break } } _ => {} } i += 1 }
                let body: String = c[s.min(i)..i].iter().collect();
                i += 1;
                let body = body.trim();
                let word: String = body.chars().take_while(|c| c.is_alphanumeric()).collect();
                let rest = &body[word.len()..];
                match word.to_uppercase().as_str() {
                    "ВЫБРАТЬ" | "SELECT" => {
                        let from = at.last().map_or(0, |a| a.list);
                        for one in commas(rest) {
                            let (e, name) = aliased(one);
                            let low = name.to_lowercase();
                            let there = out[from..].to_lowercase();
                            let has = ["как ", "as ", "."].iter().any(|w| there.match_indices(&format!("{w}{low}")).any(|(k, m)| !there[k + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')));
                            if !has && g.need.keys().any(|n| *n == low || n.starts_with(&format!("{low}."))) { out.push_str(&format!(", {e} КАК {name} ")) }
                        }
                    }
                    "ГДЕ" | "WHERE" => {
                        let cond = conditions(rest, g)?;
                        if cond.is_empty() { continue }
                        let a = at.last_mut().expect("a level");
                        a.more.extend(cond);
                        // it stands after the groups
                        if a.stop.is_some() { close(&mut out, a) }
                    }
                    // a join is there only for those who use its tables: marked here, looked at when the whole statement is known
                    "ЛЕВОЕ" | "ПРАВОЕ" | "ПОЛНОЕ" | "ВНУТРЕННЕЕ" | "СОЕДИНЕНИЕ" | "LEFT" | "RIGHT" | "FULL" | "INNER" | "JOIN" => { out.push(JOIN.0); out.push_str(&expand(body, g)?.join(";")); out.push(JOIN.1) }
                    "ХАРАКТЕРИСТИКИ" | "CHARACTERISTICS" => {}
                    _ => {
                        let cond = conditions(body, g)?.join(" И ");
                        let a = at.last().expect("a level");
                        // `Сценарий = &Сценарий {(Склад В (&Склады))}` in a virtual table
                        if !cond.is_empty() && a.list == 0 && !out[a.item.min(out.len())..].trim().is_empty() { out.insert_str(a.item, " ("); out.push_str(&format!(") И {cond}")) } else { out.push_str(&cond) }
                    }
                }
            }
            // a bracket that was never opened is passed over
            '}' => i += 1,
            x if x.is_alphabetic() || x == '_' => {
                let s = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1 }
                let w: String = c[s..i].iter().collect();
                if matches!(w.to_uppercase().as_str(), "СГРУППИРОВАТЬ" | "GROUP" | "ИМЕЮЩИЕ" | "HAVING" | "УПОРЯДОЧИТЬ" | "ORDER" | "ОБЪЕДИНИТЬ" | "UNION" | "ИНДЕКСИРОВАТЬ" | "INDEX" | "ИТОГИ" | "TOTALS" | "АВТОУПОРЯДОЧИВАНИЕ" | "AUTOORDER") && !out.ends_with('.') { if let Some(a) = at.last_mut().filter(|a| a.stop.is_none()) { close(&mut out, a) } }
                out.push_str(&w);
                if let Some(a) = at.last_mut() { match w.to_uppercase().as_str() { "ВЫБРАТЬ" | "SELECT" => *a = At { list: out.len(), item: out.len(), ..Default::default() }, "ГДЕ" | "WHERE" => a.filter = Some(out.len()), _ => {} } }
            }
            x => { out.push(x); i += 1 }
        }
    }
    if let Some(a) = at.last_mut() { close(&mut out, a) }
    done.push(joined(out));
    done.retain(|t| !t.trim().is_empty());
    Ok(done)
}

// ---- data

/// A filter in the query language, or `None` if it has a field the query does not know. The values go to `params`.
fn filter_text(i: &Interp, item: &Part, field: &dyn Fn(&str) -> Option<String>, params: &mut Vec<Named>) -> Res<Option<String>> {
    if item.kind == "ГруппаЭлементовОтбораКомпоновкиДанных" {
        let mut v = vec![];
        for x in item.list() { if let Some(x) = part_of(&x).filter(|x| x.used()) { match filter_text(i, x, field, params)? { Some(t) => v.push(t), None => return Ok(None) } } }
        if v.is_empty() { return Ok(Some("ИСТИНА".into())) }
        return Ok(Some(match item.str("типгруппы").as_str() { "ГруппаИли" => format!("({})", v.join(" ИЛИ ")), "ГруппаНе" => format!("НЕ ({})", v.join(" И ")), _ => format!("({})", v.join(" И ")) }));
    }
    let left = item.at("левоезначение");
    let field = &|f: &str| if is_user(f) { None } else { field(f) };
    let Some(f) = path_of(&left).and_then(|p| field(&p.to_lowercase())) else { return Ok(None) };
    let (how, right) = (item.str("видсравнения"), item.at("правоезначение"));
    if matches!(how.as_str(), "Заполнено" | "НеЗаполнено") { return Ok(None) }
    let n = format!("ОтборСКД{}", params.len());
    let Some(t) = condition(&how, &f, &n) else { return Err(format!("Отбор «{how}» пока не поддерживается").into()) };
    if let Some(p) = path_of(&right) { return Ok(field(&p.to_lowercase()).map(|r| t.replace(&format!("&{n}"), &r))) }
    if matches!(how.as_str(), "ВСписке" | "НеВСписке") && elements(&right).is_some_and(|l| l.iter().any(|x| path_of(x).is_some())) { return Ok(None) }
    params.push(named(&n, operand(i, &how, right)?));
    Ok(Some(t))
}
/// Names of the fields of a set: the path in the report and the field in the data.
fn fields_of(set: &Part) -> HashMap<String, String> { set.inside("поля").iter().filter_map(part_of).map(|f| { let (p, n) = (f.str("путькданным"), f.str("поле")); (if p.is_empty() { &n } else { &p }.to_lowercase(), n) }).collect() }

struct Loader<'a> { i: &'a Interp, params: &'a HashMap<String, Value>, used: HashSet<String>, need: BTreeMap<String, String>, filter: Vec<Value>, external: &'a Value, /** The filter goes into the query as a whole. */ alone: bool, /** Elements of the filter that some query has taken. */ taken: HashSet<usize>, /** The document of each row is wanted, too: the column `query::DOC`. */ trace: bool, /** Rows alike but for these numbers may come as one, already added up. */ fold: Option<Fold> }
/// Fields that are only ever added up. `pairs`: those added to each other in one row, where an empty one empties the other.
#[derive(Default, Clone)]
struct Fold { sums: HashSet<String>, pairs: HashSet<String> }
impl Loader<'_> {
    fn load(&mut self, set: &Part) -> Res<Raw> {
        let names = fields_of(set);
        let of = |p: &str| if names.is_empty() { Some(p.to_string()) } else { prefix(p, |p| names.get(p).cloned()).map(|(f, rest)| if rest.is_empty() { f } else { format!("{f}.{rest}") }) };
        let need: Vec<(String, String)> = self.need.keys().filter_map(|p| Some((p.clone(), of(p)?))).collect();
        match set.kind {
            "НаборДанныхОбъединениеСхемыКомпоновкиДанных" => {
                let need: Vec<(String, String)> = need.into_iter().chain(self.trace.then(|| (query::DOC.to_lowercase(), query::DOC.into()))).collect();
                let mut all = Raw { cols: need.iter().map(|n| (n.0.clone(), Ty::default())).collect(), rows: vec![] };
                for s in set.inside("элементы") {
                    let Some(s) = part_of(&s) else { continue };
                    let r = self.load(s)?;
                    let at: Vec<Option<usize>> = all.cols.iter().map(|c| r.cols.iter().position(|x| x.0 == c.0)).collect();
                    for (c, k) in all.cols.iter_mut().zip(&at) { if let Some(k) = k { c.1 = c.1.clone().merge(r.cols[*k].1.clone()) } }
                    all.rows.extend(r.rows.into_iter().map(|r| at.iter().map(|k| k.map_or(Value::Null, |k| r[k].clone())).collect()));
                }
                Ok(all)
            }
            "НаборДанныхОбъектСхемыКомпоновкиДанных" => {
                let name = set.str("имяобъекта");
                let v = self.i.get(self.external, &name.to_lowercase()).map_err(|_| format!("Не передан внешний набор данных «{name}»"))?;
                let mut out = Raw { cols: need.iter().map(|n| (n.0.clone(), Ty { any: true, ..Default::default() })).collect(), rows: vec![] };
                let v = match &v { Value::Obj(o) if matches!(&**o, Obj::Result(_)) => self.i.call_method(&v, "Выгрузить", vec![])?, _ => v };
                // a field that the collection does not have is empty
                let lacks: Vec<bool> = match self.i.nth(&v, 0)? { Some(r) => need.iter().map(|(_, f)| f.split('.').next().is_some_and(|p| self.i.get(&r, &p.to_lowercase()).is_err())).collect(), None => vec![] };
                let mut k = 0;
                while let Some(r) = self.i.nth(&v, k)? {
                    out.rows.push(need.iter().enumerate().map(|(n, (_, f))| if lacks[n] { Ok(Value::Null) } else { f.split('.').try_fold(r.clone(), |v, p| if matches!(v, Value::Null | Value::Undefined) { Ok(Value::Null) } else { self.i.get(&v, &p.to_lowercase()) }) }).collect::<Res<_>>()?);
                    k += 1;
                }
                Ok(out)
            }
            _ => self.query(set, need, &of),
        }
    }
    /// The statements of a set with the filter where `{ГДЕ …}` stands, and the values it asks for.
    fn opened(&mut self, set: &Part) -> Res<(Vec<String>, Vec<Named>)> {
        let mut values: Vec<Named> = vec![];
        let (filter, i) = (self.filter.clone(), self.i);
        let taken = &mut self.taken;
        let parts = expand(&set.str("запрос"), &mut Given { params: &self.used, need: &self.need, cond: &mut |name, e| {
            let mut out = vec![];
            for (k, x) in filter.iter().enumerate() {
                let Some(p) = part_of(x) else { continue };
                let field = |f: &str| if f == name { Some(e.to_string()) } else { f.strip_prefix(name).filter(|r| r.starts_with('.')).map(|r| format!("{e}{r}")) };
                if let Some(t) = filter_text(i, p, &field, &mut values)? { taken.insert(k); out.push(t) }
            }
            Ok(out)
        } })?;
        Ok((parts, values))
    }
    /// The text of a set as a layout gives it to a module: without braces, with the filter; and its parameters.
    fn plain(&mut self, set: &Part) -> Res<(String, Vec<Named>)> {
        let names = fields_of(set);
        let of = |p: &str| if names.is_empty() { Some(p.to_string()) } else { prefix(p, |p| names.get(p).cloned()).map(|(f, rest)| if rest.is_empty() { f } else { format!("{f}.{rest}") }) };
        let (mut parts, mut values) = self.opened(set)?;
        let i = self.i;
        let at = parts.iter().rposition(|p| !matches!(p.split_whitespace().next().unwrap_or("").to_uppercase().as_str(), "" | "УНИЧТОЖИТЬ" | "DROP")).ok_or("В наборе данных нет запроса")?;
        // what no brace has taken stands around the query
        if let Some(have) = query::columns(&parts[at])? {
            let known = |f: &str| have.iter().any(|h| *h == f.split('.').next().unwrap_or("").to_lowercase());
            let mut cond = vec![];
            let left: Vec<usize> = (0..self.filter.len()).filter(|k| !self.taken.contains(k)).collect();
            for (k, x) in left.into_iter().map(|k| (k, &self.filter[k])) {
                let Some(p) = part_of(x) else { continue };
                if let Some(t) = filter_text(i, p, &|f| of(f).filter(|f| known(f)).map(|f| format!("{}.{f}", query::COMPOSED)), &mut values)? { self.taken.insert(k); cond.push(t) }
            }
            if !cond.is_empty() {
                let own = |h: &String| names.values().find(|n| n.to_lowercase() == *h).cloned().unwrap_or_else(|| h.clone());
                parts[at] = format!("ВЫБРАТЬ {} ИЗ ({}) КАК {} ГДЕ {}", have.iter().map(|h| format!("{0}.{1} КАК {1}", query::COMPOSED, own(h))).collect::<Vec<_>>().join(", "), parts[at], query::COMPOSED, cond.join(" И "));
            }
        }
        let text = parts.join(";\n");
        for n in mentioned(&text) { if !values.iter().any(|v| *v.low == n) { if let Some(v) = self.params.get(&n).cloned() { values.push(named(&n, match elements(&v) { Some(v) => array(v), None => operand(i, "", v)? })) } } }
        // these names are not those that a report makes for itself
        for v in &mut values { if let Some(k) = v.name.strip_prefix("ОтборСКД") { let n = format!("ОтборМакета{k}"); *v = named(&n, v.value.clone()) } }
        Ok((text.replace("&ОтборСКД", "&ОтборМакета"), values))
    }
    fn query(&mut self, set: &Part, need: Vec<(String, String)>, of: &dyn Fn(&str) -> Option<String>) -> Res<Raw> {
        let (mut parts, mut values) = self.opened(set)?;
        let (filter, i) = (self.filter.clone(), self.i);
        while parts.last().is_some_and(|p| matches!(p.split_whitespace().next().unwrap_or("").to_uppercase().as_str(), "УНИЧТОЖИТЬ" | "DROP")) { parts.pop(); }
        let last = parts.pop().ok_or("В наборе данных нет запроса")?;
        let have = query::columns(&last).map_err(|x| if std::env::var_os("REGISTR_SQL").is_some() { format!("{x}\n{last}\n") } else { x }).map_err(|x| format!("Набор данных «{}»: {x}", set.str("имя")))?;
        let known = |f: &str| have.as_ref().is_none_or(|h| h.iter().any(|h| *h == f.split('.').next().unwrap_or("").to_lowercase()));
        let need: Vec<_> = need.into_iter().filter(|n| known(&n.1)).chain(self.trace.then(|| (query::DOC.to_lowercase(), query::DOC.into()))).collect();
        let mut cond = vec![];
        for (k, x) in filter.iter().enumerate().filter(|_| self.alone) {
            let Some(p) = part_of(x) else { continue };
            if let Some(t) = filter_text(i, p, &|f| of(f).filter(|f| known(f)).map(|f| format!("{}.{f}", query::COMPOSED)), &mut values)? { self.taken.insert(k); cond.push(t) }
        }
        let list: Vec<String> = need.iter().enumerate().map(|(k, n)| format!("{}.{} КАК П{k}", query::COMPOSED, n.1)).collect();
        let from = format!("ИЗ ({last}) КАК {}{}", query::COMPOSED, if cond.is_empty() { String::new() } else { format!(" ГДЕ {}", cond.join(" И ")) });
        let head = parts.iter().map(|p| format!("{p};\n")).collect::<String>();
        let text = format!("{head}ВЫБРАТЬ {} {from}", if list.is_empty() { "1 КАК П0".into() } else { list.join(", ") });
        for n in mentioned(&text) { if !values.iter().any(|v| *v.low == n) { let v = self.params.get(&n).cloned().unwrap_or(Value::Undefined); values.push(named(&n, match elements(&v) { Some(v) => array(v), None => operand(i, "", v)? })) } }
        if std::env::var_os("REGISTR_SQL").is_some() { eprintln!("{text}\n"); }
        // to a query with fields filled in by itself data composition adds `РАЗРЕШЕННЫЕ`
        let values = Rc::new(Obj::Struct(RefCell::new(values)));
        let lenient = !matches!(set.at("автозаполнениедоступныхполей"), Value::Bool(false));
        if let Some(f) = self.fold.as_ref().filter(|_| !i.db.dry.get()) {
            // the database adds up better than we do; when it may not, the rows are read as they are
            let field = |n: &str| format!("{}.{n}", query::COMPOSED);
            let mut list: Vec<String> = need.iter().enumerate().map(|(k, n)| if f.sums.contains(&n.0) { format!("СУММА({}) КАК П{k}", field(&n.1)) } else { format!("{} КАК П{k}", field(&n.1)) }).collect();
            // `КОЛИЧЕСТВО(*)` would read all the columns
            list.push("СУММА(1) КАК Строк".into());
            list.extend(need.iter().enumerate().filter(|(_, n)| f.pairs.contains(&n.0)).map(|(k, n)| format!("КОЛИЧЕСТВО({}) КАК К{k}", field(&n.1))));
            let by: Vec<String> = need.iter().filter(|n| !f.sums.contains(&n.0)).map(|n| field(&n.1)).collect();
            let text = format!("{head}ВЫБРАТЬ {} {from}{}", list.join(", "), if by.is_empty() { String::new() } else { format!(" СГРУППИРОВАТЬ ПО {}", by.join(", ")) });
            let read = || i.query(&text, &values);
            if let Some(mut r) = if lenient { i.leniently(read) } else { read() }.ok().and_then(|mut r| r.pop()) {
                let n = need.len();
                if r.rows.iter().all(|r| matches!(r[n], Value::Null) || r[n + 1..].iter().all(|v| v.eq(&r[n]))) {
                    // of nothing there is still one sum
                    r.rows.retain(|r| !matches!(r[n], Value::Null));
                    for x in &mut r.rows { x.truncate(n) }
                    return Ok(Raw { cols: need.into_iter().map(|n| n.0).zip(r.cols.into_iter().map(|c| c.1)).collect(), rows: r.rows })
                }
            }
            i.db.go_on()?;
        }
        let read = || i.query(&text, &values);
        let r = if lenient { i.leniently(read) } else { read() }.map_err(|x| { let mut x = x; x.text = format!("Набор данных «{}»: {}", set.str("имя"), x.text); x })?.pop().unwrap_or_default();
        Ok(Raw { cols: need.into_iter().map(|n| n.0).zip(r.cols.into_iter().map(|c| c.1)).collect(), rows: r.rows })
    }
}

/// All fields that settings name anywhere.
fn fields_in(v: &Value, out: &mut BTreeMap<String, String>) {
    if let Some(p) = path_of(v) { out.insert(p.to_lowercase(), p); return }
    let Some(p) = part_of(v).filter(|p| p.used()) else { return };
    for n in p.props.borrow().iter() { fields_in(&n.value, out) }
    for i in p.items.borrow().iter() { fields_in(i, out) }
}
fn fields_of_expr(q: &Q, out: &mut BTreeMap<String, String>) {
    query::walk(q, &mut |q| match q {
        Q::Path(p) => { let n: Vec<&str> = p.iter().map(|s| &*s.name).collect(); out.insert(n.join(".").to_lowercase(), n.join(".")); }
        // `ВычислитьВыражение("Сумма(Х)")`: an expression inside of a text
        Q::Const(Value::Str(s)) if s.contains('(') || s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) => if let Ok(q) = expression(s) { fields_of_expr(&q, out) },
        // a list of expressions, with names or orders
        Q::Func(f, a, _) if { let f = ru(f); f.starts_with("вычислить") || matches!(f, "классификацияabc" | "местовпорядке" | "групповаяобработка") } => for q in a {
            if let Q::Const(Value::Str(s)) = q { for (e, _) in order_of(s) { if let Ok(q) = expression(&aliased(&e).0) { fields_of_expr(&q, out) } } }
        },
        _ => {}
    });
}

/// The fields that settings need, and their filter.
fn asked(set: &Part) -> (BTreeMap<String, String>, Vec<Value>) {
    let mut need = BTreeMap::new();
    for n in set.props.borrow().iter() { fields_in(&n.value, &mut need) }
    (need, set.inside("отбор").into_iter().filter(|x| part_of(x).is_some_and(Part::used)).collect())
}
/// What a window wants of the next composing besides the document. `auto`: a chart for each document that is made; `ask`: only the documents behind a number.
#[derive(Default)]
pub(crate) struct Extra { pub auto: Option<Vec<Option<crate::chart::Chart>>>, pub ask: Option<(Vec<Chain>, String)>, pub drill: Option<Res<crate::report::Drill>>, /** Rows the data sets of the last composing gave. */ pub rows: usize }

impl Interp {
    /// The type a field has in the data set that gives it; nothing is read from the database.
    pub(crate) fn field_type(&self, schema: &Value, settings: &Value, path: &str) -> Option<Ty> {
        let (s, set) = (part_of(schema)?, part_of(settings)?);
        let mut run = self.run_of(set);
        let used = run.read_params(s, set).ok()?;
        let low = path.to_lowercase();
        for d in s.inside("наборыданных") {
            let Some(d) = part_of(&d) else { continue };
            let names = fields_of(d);
            if !names.is_empty() && prefix(&low, |p| names.contains_key(p).then_some(())).is_none() { continue }
            let mut l = Loader { i: self, params: &run.params, used: used.clone(), need: BTreeMap::from([(low.clone(), path.to_string())]), filter: vec![], external: &Value::Undefined, alone: true, taken: HashSet::new(), trace: false, fold: None };
            self.db.dry.set(true);
            let r = l.load(d);
            self.db.dry.set(false);
            if let Some(c) = r.ok().and_then(|r| r.cols.into_iter().next()) { return Some(c.1) }
        }
        None
    }
    /// The data sets of a layout for a module that runs their queries itself: copies with ready texts. The values go into `params`.
    pub(crate) fn ready_sets(&self, schema: &Value, settings: &Value, params: &Part) -> Res {
        let (Some(s), Some(set)) = (part_of(schema), part_of(settings)) else { return Err("Нужна СхемаКомпоновкиДанных".into()) };
        let mut run = self.run_of(set);
        let used = run.read_params(s, set)?;
        let (need, filter) = asked(set);
        let sets = crate::dcs::copy(&s.at("наборыданных"));
        let mut l = Loader { i: self, params: &run.params, used, need, filter, external: &Value::Undefined, alone: true, taken: HashSet::new(), trace: false, fold: None };
        let mut left: Vec<Value> = part_of(&sets).map(Part::list).unwrap_or_default();
        while let Some(d) = left.pop() {
            let Some(d) = part_of(&d) else { continue };
            left.extend(d.inside("элементы"));
            if d.kind != "НаборДанныхЗапросСхемыКомпоновкиДанных" { continue }
            l.taken.clear();
            let (text, values) = l.plain(d)?;
            d.put("запрос", Value::str(&text));
            for v in values { params.set_param(&v.name, v.value) }
        }
        Ok(sets)
    }
    /// A module may change the ready texts of a layout before it is composed: then the schema of the layout takes them.
    pub(crate) fn changed_sets(&self, sets: &Value, schema: &Value, settings: &Value) {
        let (Some(new), Some(s)) = (part_of(sets), part_of(schema)) else { return };
        let own = s.at("наборыданных");
        if let (Value::Obj(a), Value::Obj(b)) = (sets, &own) { if Rc::ptr_eq(a, b) { return } }
        // the values are in the settings already
        let spare = Part::new("ЗначенияПараметровДанныхКомпоновкиДанных");
        let Some(Ok(was)) = part_of(&spare).map(|p| self.ready_sets(schema, settings, p)) else { return };
        fn go(new: &Part, was: &Part, own: &Part) {
            for ((n, w), o) in new.list().iter().zip(was.list()).zip(own.list()) {
                let (Some(n), Some(w), Some(o)) = (part_of(n), part_of(&w), part_of(&o)) else { continue };
                if n.str("запрос") != w.str("запрос") { o.put("запрос", n.at("запрос")) }
                if let (Some(a), Some(b), Some(c)) = (part_of(&n.at("элементы")), part_of(&w.at("элементы")), part_of(&o.at("элементы"))) { go(a, b, c) }
            }
        }
        if let (Some(w), Some(o)) = (part_of(&was), part_of(&own)) { go(new, w, o) }
    }
    fn run_of(&self, set: &Part) -> Run<'_> { Run { i: self, cols: HashMap::default(), raw: Raw::default(), calc: HashMap::default(), totals: HashMap::default(), params: HashMap::default(), info: HashMap::default(), named: HashMap::default(), parts: vec![], inside: Default::default(), parsed: Default::default(), texts: Default::default(), looks: vec![set.at("условноеоформление")], order: set.inside("порядок"), chosen: set.at("выбор"), busy: Default::default(), cases: HashMap::default(), mine: HashSet::new(), places: Default::default(), styles: Default::default(), members: Default::default(), whole: Default::default(), auto: Default::default(), flat: false } }
    /// `to`: a spreadsheet document or a value table.
    pub(crate) fn compose(&self, schema: &Value, settings: &Value, external: &Value, to: &Value) -> Res<()> {
        let s = part_of(schema).ok_or("Нужна СхемаКомпоновкиДанных")?;
        let set = part_of(settings).ok_or("Нужны НастройкиКомпоновкиДанных")?;
        let mut run = self.run_of(set);
        let used = run.read_params(s, set)?;
        run.read_schema(s)?;
        run.read_user_fields(set)?;
        let Value::Obj(o) = to else { return Err("Нужен табличный документ или таблица значений".into()) };
        let ask = self.extra.borrow().ask.clone().filter(|_| matches!(**o, Obj::Sheet(_)));
        if let Some((keys, sum)) = ask {
            // the numbers of a report are asked about: nothing is put out
            if !matches!(self.extra.borrow().drill, Some(Ok(_))) { let r = run.drill(s, set, external, &used, &keys, &sum); self.extra.borrow_mut().drill = Some(r) }
            return Ok(())
        }
        let (need, filter) = asked(set);
        let fold = run.fold(set, &need);
        run.read_data(s, need, filter, external, used, false, fold)?;
        self.extra.borrow_mut().rows = run.raw.rows.len();
        match &**o {
            Obj::Sheet(x) => {
                let auto = self.extra.borrow().auto.is_some();
                if auto && run.plain(set).is_some() { run.auto = RefCell::new(Some(Auto::default())) }
                let d = run.report(s, set)?;
                x.append(d.0, d.1);
                if auto { let c = run.auto_chart(set); if let Some(v) = &mut self.extra.borrow_mut().auto { v.push(c) } }
                Ok(())
            }
            Obj::Table(t) => run.table_of_values(set, t, o),
            Obj::Tree(t) => run.table_of_values(set, &t.flat(), &t.rows),
            _ => Err("Вывод СКД возможен в табличный документ, в таблицу значений или в дерево значений".into()),
        }
    }
}
impl Run<'_> {
    fn parse(&self, t: &str) -> Res<Rc<Q>> {
        if let Some(q) = self.parsed.borrow().get(t) { return Ok(q.clone()) }
        let q = Rc::new(expression(t).map_err(|x| format!("Выражение «{t}»: {x}"))?);
        self.parsed.borrow_mut().insert(t.into(), q.clone());
        Ok(q)
    }
    /// The values of parameters. Gives the names of those that are switched on.
    fn read_params(&mut self, s: &Part, set: &Part) -> Res<HashSet<String>> {
        let given = set.at("параметрыданных");
        let given = part_of(&given);
        let (mut used, mut counted) = (HashSet::new(), vec![]);
        for p in s.inside("параметры") {
            let Some(p) = part_of(&p) else { continue };
            let low = p.str("имя").to_lowercase();
            let t = self.i.text(&p.at("заголовок"))?;
            self.named.insert(low.clone(), if t.is_empty() { crate::ui::label(&p.str("имя")) } else { t });
            let own = given.and_then(|g| g.param(&low));
            let own = own.as_ref().and_then(part_of);
            let always = p.str("использование") == "Всегда";
            let (v, on) = match own { Some(o) if o.used() || always => (o.at("значение"), true), Some(_) => (p.at("значение"), false), None => (p.at("значение"), always || !empty(&p.at("значение"))) };
            let e = p.str("выражение");
            if !e.is_empty() && !own.is_some_and(|o| o.used()) { counted.push((low.clone(), e, always)) }
            if on { used.insert(low.clone()); }
            self.params.insert(low, v);
        }
        for g in given.map(Part::list).unwrap_or_default() { if let Some(g) = part_of(&g).filter(|g| g.used()) { let low = g.str("параметр").to_lowercase(); if !self.params.contains_key(&low) { used.insert(low.clone()); self.params.insert(low, g.at("значение")); } } }
        // an expression may name a parameter that stands after it
        for _ in 0..3 { for (low, e, always) in &counted {
            let q = self.parse(e)?;
            let v = self.ev(&q, &[], None)?;
            if *always || !empty(&v) { used.insert(low.clone()); } else { used.remove(low); }
            self.params.insert(low.clone(), v);
        } }
        Ok(used)
    }
    fn read_schema(&mut self, s: &Part) -> Res<()> {
        let mut sets = s.inside("наборыданных");
        while let Some(d) = sets.pop() {
            let Some(d) = part_of(&d) else { continue };
            sets.extend(d.inside("элементы"));
            for f in d.inside("поля") {
                let Some(f) = part_of(&f) else { continue };
                let p = f.str("путькданным");
                self.tell(if p.is_empty() { f.str("поле") } else { p }, f)?;
            }
        }
        for c in s.inside("вычисляемыеполя") {
            let Some(c) = part_of(&c) else { continue };
            let (p, e) = (c.str("путькданным"), c.str("выражение"));
            let q = self.lazy(if e.is_empty() { "Null" } else { &e });
            self.calc.insert(p.to_lowercase(), q);
            self.tell(p, c)?;
        }
        for t in s.inside("поляитога") {
            let Some(t) = part_of(&t) else { continue };
            let groups = elements(&t.at("группировки")).unwrap_or_default().iter().map(|g| g.text().to_lowercase()).collect();
            let q = self.lazy(&t.str("выражение"));
            self.totals.entry(t.str("путькданным").to_lowercase()).or_default().push((groups, q));
        }
        Ok(())
    }
    /// Fields the settings add. One with an expression for totals is a resource; one that chooses by a resource is one, too, unless there are groups by it.
    fn read_user_fields(&mut self, set: &Part) -> Res<()> {
        fn groups(items: &[Value], out: &mut HashSet<String>) {
            for p in items.iter().filter_map(part_of) {
                out.extend(p.inside("полягруппировки").iter().filter_map(|f| path_of(&part_of(f)?.at("поле"))).map(|f| f.to_lowercase()));
                for low in ["структура", "строки", "колонки", "точки", "серии"] { groups(&p.inside(low), out) }
            }
        }
        let mut by = HashSet::new();
        groups(&set.inside("структура"), &mut by);
        for f in set.inside("пользовательскиеполя") {
            let Some(f) = part_of(&f).filter(|f| f.used()) else { continue };
            let path = f.str("путькданным");
            let low = path.to_lowercase();
            if f.kind == "ПользовательскоеПолеВыборКомпоновкиДанных" {
                let own = |w: &str| Q::Func(w.into(), vec![Q::Const(Value::str(&low))], false);
                let v: Vec<Value> = f.inside("варианты").into_iter().filter(|v| part_of(v).is_some_and(Part::used)).collect();
                let mut used = BTreeMap::new();
                for v in &v { fields_in(v, &mut used) }
                if !by.contains(&low) && used.keys().any(|f| self.is_sum(f)) { self.totals.insert(low.clone(), vec![(vec![], own("\u{1}выбор"))]); }
                self.calc.insert(low.clone(), own("\u{1}выбор"));
                if v.iter().filter_map(part_of).any(|v| !v.str("представлениезначения").is_empty()) { self.info.insert(low.clone(), Info { title: String::new(), looks: Value::Undefined, show: Some(own("\u{1}представление")), sort: None, role: String::new() }); }
                self.cases.insert(low.clone(), v);
            } else {
                let (one, all) = (f.str("выражениедетальныхзаписей"), f.str("выражениеитоговыхзаписей"));
                let q = self.lazy(if one.is_empty() { "Null" } else { &one });
                self.calc.insert(low.clone(), q);
                if !all.is_empty() { let q = self.lazy(&all); self.totals.insert(low.clone(), vec![(vec![], q)]); self.mine.insert(low.clone()); }
            }
            let t = f.str("заголовок");
            self.info.entry(low).or_insert(Info { title: String::new(), looks: Value::Undefined, show: None, sort: None, role: String::new() }).title = if t.is_empty() { path.rsplit('.').next().unwrap_or(&path).into() } else { t };
        }
        Ok(())
    }
    /// Which variant of a field that chooses is good for a row, or for a group.
    fn variant(&self, low: &str, sc: &[Scope], row: Option<usize>) -> Res<Option<Value>> {
        let row = row.or_else(|| if self.is_sum(low) { None } else { sc.last()?.rows.first().copied() });
        let one = row.map(|r| [Scope { rows: Rc::new(vec![r]), record: true, ..Default::default() }]);
        let sc = one.as_ref().map_or(sc, |s| &s[..]);
        for v in self.cases.get(low).into_iter().flatten() { if let Some(p) = part_of(v) { if self.passes(&p.at("отбор"), sc)? { return Ok(Some(v.clone())) } } }
        Ok(None)
    }
    /// The number of the scope a group is named by: `ОбщийИтог`, its name or its field.
    fn group_at(&self, g: &str, sc: &[Scope]) -> Option<usize> { if matches!(g, "общийитог" | "overall" | "overalltotal") { Some(0) } else { sc.iter().rposition(|s| s.fields.iter().any(|f| f == g) || *s.name == g) } }
    /// Groups beside one. Without a name it is the current one, in a cross table that of the rows.
    fn peers(&self, g: &str, sc: &[Scope]) -> Option<Peers> {
        let at = if g.is_empty() { (1..sc.len()).rev().find(|k| sc[*k].over.is_none())? } else { self.group_at(g, sc)? };
        let (all, me) = sc[at].near.clone()?;
        if sc[at].over.is_some() { return Some(Peers { base: sc.to_vec(), at, all, me, cut: sc[..at].last().filter(|s| !s.fields.is_empty()).map(|s| s.rows.clone()) }) }
        let mut base = sc[..=at].to_vec();
        let over = sc.last().filter(|s| s.over.is_some());
        base.extend(over.cloned());
        Some(Peers { base, at, all, me, cut: over.and_then(|s| s.over.clone()) })
    }
    /// Finds a number for each of the groups once.
    fn place(&self, what: String, p: Peers, count: impl FnOnce(&Peers) -> Res<Vec<i64>>) -> Res {
        let key = (what, Rc::as_ptr(&p.all) as *const u8 as usize, p.cut.as_ref().map_or(0, |c| Rc::as_ptr(c) as *const u8 as usize));
        if let Some(x) = self.places.borrow().get(&key) { return Ok(Value::int(x.2[p.me])) }
        let v = Rc::new(count(&p)?);
        let r = Value::int(v[p.me]);
        // the lists are kept, so that their addresses stay theirs
        self.places.borrow_mut().insert(key, (p.all, p.cut, v));
        Ok(r)
    }
    /// A number of the whole report: `what` tells it from the others.
    fn once(&self, what: &str, sc: &[Scope], count: impl FnOnce() -> Res) -> Res {
        let rows = &sc[0].rows;
        let key = (what.to_string(), Rc::as_ptr(rows) as usize);
        if let Some(x) = self.whole.borrow().get(&key) { return Ok(x.1.clone()) }
        let v = count()?;
        // the list is kept, so that its address stays its own
        self.whole.borrow_mut().insert(key, (rows.clone(), v.clone()));
        Ok(v)
    }
    /// The class of each: by its share in the whole and the shares of all that are greater. The class ends where they reach its limit.
    fn classes(&self, q: &Q, n: usize, ends: &[Decimal], p: &Peers) -> Res<Vec<i64>> {
        let mut v = vec![];
        for k in 0..p.all.len() { v.push((k, if p.rows(k).is_empty() { Decimal::ZERO } else { match self.ev(q, &p.scopes(k), None)? { Value::Null | Value::Undefined => Decimal::ZERO, x => num(&x)?.max(Decimal::ZERO) } })) }
        let whole = v.iter().try_fold(Decimal::ZERO, |s, x| s.checked_add(x.1)).ok_or("Слишком большое число")?;
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let (mut out, mut sum, mut last) = (vec![n as i64; v.len()], Decimal::ZERO, (Decimal::NEGATIVE_ONE, 0));
        if whole.is_zero() { return Ok(out) }
        for (k, x) in v {
            if x != last.0 { last = (x, if x.is_zero() { n as i64 } else { 1 + ends.iter().filter(|e| sum / whole * Decimal::ONE_HUNDRED >= **e).count() as i64 }) }
            out[k] = last.1;
            sum += x;
        }
        Ok(out)
    }
    /// The place of each by an order: the same values have the same place.
    fn ranks(&self, by: &[(Rc<Q>, bool)], p: &Peers) -> Res<Vec<i64>> {
        let mut v = vec![];
        for k in 0..p.all.len() { let s = p.scopes(k); v.push(by.iter().map(|b| if p.rows(k).is_empty() { Ok(Value::Null) } else { self.sortable(self.ev(&b.0, &s, None)?) }).collect::<Res<Vec<_>>>()?) }
        let less = |a: usize, b: usize| (0..by.len()).map(|c| { let o = v[a][c].order(&v[b][c]); if by[c].1 { o.reverse() } else { o } }).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal);
        let mut order: Vec<usize> = (0..v.len()).collect();
        order.sort_by(|a, b| less(*a, *b));
        let mut out = vec![0; v.len()];
        for (n, k) in order.iter().enumerate() { out[*k] = if n > 0 && less(order[n - 1], *k) == Ordering::Equal { out[order[n - 1]] } else { n as i64 + 1 } }
        Ok(out)
    }
    /// A value to sort by: a reference is its text, a value of an enumeration its number, a document its date.
    fn sortable(&self, v: Value) -> Res { Ok(if let Value::Ref(m, id) = &v { let o = self.i.meta(*m); if o.kind.listed() { Value::int(o.values.iter().position(|v| v.2 == *id).unwrap_or(0) as i64) } else if o.kind.numbered() && !empty(&v) { self.i.get(&v, "дата")? } else { Value::str(&self.show(&v)?) } } else { v }) }
    fn tell(&mut self, path: String, f: &Part) -> Res<()> {
        if self.info.contains_key(&path.to_lowercase()) { return Ok(()) }
        let mut n = Info { title: f.str("заголовок"), looks: f.at("оформление"), show: None, sort: None, role: crate::dcs::role_of(f).into() };
        let show = f.str("выражениепредставления");
        if !show.is_empty() { n.show = Some(self.lazy(&show)) }
        let sort = f.str("выраженияупорядочивания");
        if let Some((d, e)) = sort.split_once(' ').filter(|x| !x.1.is_empty()) { n.sort = Some((self.lazy(e), d == "Desc")) }
        self.info.entry(path.to_lowercase()).or_insert(n);
        Ok(())
    }
    /// Whether the report shows only sums of its numbers: then each of them may be read as a sum. `need`: the fields of the settings.
    fn fold(&self, set: &Part, need: &BTreeMap<String, String>) -> Option<Fold> {
        /// Every row is shown somewhere, or somebody asks about it.
        fn detailed(items: &[Value], hidden: &mut BTreeMap<String, String>) -> bool {
            items.iter().filter_map(part_of).filter(|p| p.used()).any(|p| {
                fields_in(&p.at("отбор"), hidden);
                fields_in(&p.at("условноеоформление"), hidden);
                fields_in(&p.at("полягруппировки"), hidden);
                p.kind.starts_with("Группировка") && p.inside("полягруппировки").is_empty() || ["структура", "строки", "колонки", "точки", "серии"].iter().any(|low| detailed(&p.inside(low), hidden))
            })
        }
        if !self.cases.is_empty() || !self.mine.is_empty() { return None }
        let mut other = BTreeMap::new();
        fields_in(&set.at("отбор"), &mut other);
        fields_in(&set.at("условноеоформление"), &mut other);
        if detailed(&set.inside("структура"), &mut other) { return None }
        for i in self.info.values() { for q in i.show.iter().chain(i.sort.iter().map(|s| &s.0)) { fields_of_expr(q, &mut other) } }
        // what is added and taken away inside of `Сумма()`: fields of the data
        fn terms(run: &Run, q: &Q, deep: u8, out: &mut Vec<String>) -> bool {
            match q {
                Q::Path(p) => {
                    let n = p.iter().map(|s| &*s.low).collect::<Vec<_>>().join(".");
                    if let Some(c) = run.calc.get(&n) { return deep < 5 && terms(run, c, deep + 1, out) }
                    out.push(n);
                    true
                }
                Q::Neg(a) => terms(run, a, deep, out),
                Q::Bin("+" | "-", a, b) => terms(run, a, deep, out) && terms(run, b, deep, out),
                _ => false,
            }
        }
        /// Nothing but sums, and what is counted of them.
        fn added(run: &Run, q: &Q, fold: &mut Fold) -> bool {
            match q {
                Q::Func(f, a, false) if ru(f) == "сумма" && a.len() == 1 => {
                    let mut v = vec![];
                    if !terms(run, &a[0], 0, &mut v) { return false }
                    if v.len() > 1 { fold.pairs.extend(v.iter().cloned()) }
                    fold.sums.extend(v);
                    true
                }
                Q::Const(Value::Num(_)) => true,
                Q::Neg(a) => added(run, a, fold),
                Q::Bin("+" | "-" | "*" | "/" | "=" | "<>" | ">" | "<" | ">=" | "<=", a, b) => added(run, a, fold) && added(run, b, fold),
                Q::Case(v, or) => v.iter().all(|(a, b)| added(run, a, fold) && added(run, b, fold)) && or.as_ref().is_none_or(|q| added(run, q, fold)),
                _ => false,
            }
        }
        let mut fold = Fold::default();
        for (name, t) in &self.totals {
            // the total of a field nobody asked for is not counted
            if !need.keys().any(|n| n == name || n.strip_prefix(name.as_str()).is_some_and(|r| r.starts_with('.'))) { continue }
            if self.info.get(name).is_some_and(|i| !i.role.is_empty()) { return None }
            for (_, q) in t {
                if !added(self, q, &mut fold) { return None }
            }
            if other.contains_key(name) { return None }
        }
        if fold.sums.is_empty() || fold.sums.iter().any(|f| other.contains_key(f) || self.info.get(f).is_some_and(|i| !i.role.is_empty())) { return None }
        // a number that is asked for by itself, or made into another field, must stay as it is
        let sum = |n: &str| self.totals.contains_key(n);
        if need.keys().any(|n| fold.sums.contains(n) && !sum(n)) { return None }
        for (n, q) in &self.calc { if !sum(n) && need.contains_key(n) { let mut f = BTreeMap::new(); fields_of_expr(q, &mut f); if f.keys().any(|f| fold.sums.contains(f)) { return None } } }
        Some(fold)
    }
    fn read_data(&mut self, s: &Part, mut need: BTreeMap<String, String>, filter: Vec<Value>, external: &Value, used: HashSet<String>, trace: bool, fold: Option<Fold>) -> Res<()> {
        (self.cols, self.parts, self.places, self.whole) = Default::default();
        if fold.is_none() { for q in self.calc.values().chain(self.totals.values().flatten().map(|t| &t.1)) { fields_of_expr(q, &mut need) } } else {
            // all that is shown is known: a number nobody asked for would only keep rows apart
            let mut done = HashSet::new();
            while let Some(n) = need.keys().find(|n| !done.contains(*n)).cloned() {
                let base = |k: &str| n == k || n.strip_prefix(k).is_some_and(|r| r.starts_with('.'));
                for q in self.calc.iter().filter(|c| base(c.0)).map(|c| c.1).chain(self.totals.iter().filter(|t| base(t.0)).flat_map(|t| t.1).map(|t| &t.1)) { fields_of_expr(q, &mut need) }
                done.insert(n);
            }
        }
        for q in self.info.values().flat_map(|i| i.show.iter().chain(i.sort.iter().map(|s| &s.0))) { fields_of_expr(q, &mut need) }
        let links = s.inside("связинаборовданных");
        let has = |d: &Part, p: &str| { let f = fields_of(d); f.is_empty() || prefix(p, |p| f.contains_key(p).then_some(())).is_some() };
        let mut sets = s.inside("наборыданных");
        // `Месяц.ЧастиДат.НазваниеМесяца` is made of `Месяц`
        for (p, n) in std::mem::take(&mut need) { if share(&p).is_some() { continue } let k = [".частидат.", ".dateparts.", ".началапериодов.", ".beginofperiods."].iter().find_map(|w| p.find(w)); let n: String = match k { Some(k) => n.chars().take(p[..k].chars().count()).collect(), None => n }; need.insert(n.to_lowercase(), n); }
        // a counted field may be made of a field with the same name
        need.retain(|p, _| self.calc.get(p).is_none_or(|q| { let mut f = BTreeMap::new(); fields_of_expr(q, &mut f); f.contains_key(p) && sets.iter().filter_map(part_of).any(|d| has(d, p)) }));
        if sets.len() > 1 {
            // only the sets whose fields are asked for, and those that link them
            let name = |v: &Value| part_of(v).map(|p| p.str("имя").to_lowercase()).unwrap_or_default();
            let (mut left, mut on) = (need.keys().cloned().collect::<Vec<_>>(), HashSet::new());
            for d in &sets { if let Some(p) = part_of(d) { let n = left.len(); left.retain(|f| !has(p, f)); if left.len() < n { on.insert(name(d)); } } }
            if on.len() > 1 {
                let to = |l: &Part| (l.str("наборданныхисточник").to_lowercase(), l.str("наборданныхприемник").to_lowercase());
                for _ in 0..sets.len() { for l in links.iter().filter_map(part_of) { let (a, b) = to(l); if on.contains(&b) { on.insert(a); } } }
                for l in links.iter().filter_map(part_of) { let (a, b) = to(l); if on.contains(&a) && on.contains(&b) { for low in ["выражениеисточник", "выражениеприемник"] { let e = l.str(low); need.insert(e.to_lowercase(), e); } } }
            }
            if on.is_empty() { sets.truncate(1) } else { sets.retain(|d| on.contains(&name(d))) }
        }
        let alone = sets.len() == 1;
        let mut l = Loader { i: self.i, params: &self.params, used, need, filter: filter.clone(), external, alone, taken: HashSet::new(), trace, fold: fold.filter(|_| alone && !trace) };
        let mut all: Option<(Raw, Vec<String>)> = None;
        let mut parts: Vec<Raw> = vec![];
        let mut rest: Vec<Value> = sets;
        while !rest.is_empty() {
            // the next set that is linked to the ones already read
            let linked = |have: &[String], to: &str| links.iter().filter_map(part_of).filter(|l| l.str("наборданныхприемник").to_lowercase() == to && have.contains(&l.str("наборданныхисточник").to_lowercase())).map(|l| (l.str("выражениеисточник").to_lowercase(), l.str("выражениеприемник").to_lowercase())).collect::<Vec<_>>();
            let name = |v: &Value| part_of(v).map(|p| p.str("имя").to_lowercase()).unwrap_or_default();
            let k = match &all { Some((_, have)) if rest.iter().any(|r| !linked(have, &name(r)).is_empty()) => rest.iter().position(|r| !linked(have, &name(r)).is_empty()).unwrap_or(0), _ => rest.iter().position(|r| !links.iter().filter_map(part_of).any(|l| l.str("наборданныхприемник").to_lowercase() == name(r))).unwrap_or(0) };
            let v = rest.remove(k);
            let Some(p) = part_of(&v) else { continue };
            let r = l.load(p)?;
            all = Some(match all {
                None => (r, vec![name(&v)]),
                Some((a, mut have)) => {
                    let mut on = linked(&have, &name(&v));
                    // a link by a field that a set does not have links nothing
                    let has = |r: &Raw, n: &str| r.cols.iter().any(|c| c.0 == n);
                    on.retain(|o| has(&a, &o.0) && has(&r, &o.1));
                    let more: Vec<usize> = (0..r.cols.len()).filter(|k| !a.cols.iter().any(|c| c.0 == r.cols[*k].0)).collect();
                    if on.is_empty() { parts.push(a); (r, vec![name(&v)]) } else { have.push(name(&v)); (join(a, r, &on, &more)?, have) }
                }
            });
        }
        let taken = l.taken;
        self.raw = all.map(|a| a.0).unwrap_or_default();
        if !parts.is_empty() { parts.push(std::mem::take(&mut self.raw)); self.parts = parts.iter().map(|p| p.cols.iter().map(|c| c.0.clone()).collect()).collect(); self.raw = under(parts) }
        self.cols = self.raw.cols.iter().enumerate().map(|(i, c)| (c.0.clone(), i)).collect();
        // what no query could check is checked here
        let left: Vec<Value> = filter.into_iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|x| x.1).collect();
        if !left.is_empty() {
            let mut keep = vec![];
            for r in 0..self.raw.rows.len() {
                let sc = [Scope { rows: Rc::new(vec![r]), record: true, ..Default::default() }];
                let mut y = true;
                for x in &left { if !self.test(x, &sc)? { y = false; break } }
                keep.push(y);
            }
            let mut k = keep.into_iter();
            self.raw.rows.retain(|_| k.next().unwrap_or(true));
        }
        Ok(())
    }

    // ---- expressions

    /// The value of a field for a scope, or for one row inside of an aggregate function.
    fn field(&self, low: &str, sc: &[Scope], row: Option<usize>) -> Res {
        self.i.db.go_on()?;
        if self.busy.get() > 60 { return Err(format!("Поле «{low}» вычисляется через само себя").into()) }
        self.busy.set(self.busy.get() + 1);
        let r = self.field_value(low, sc, row);
        self.busy.set(self.busy.get() - 1);
        r
    }
    /// A resource, or its share.
    fn is_sum(&self, low: &str) -> bool { self.totals.contains_key(share(low).map_or(low, |s| s.0)) }
    fn field_value(&self, low: &str, sc: &[Scope], row: Option<usize>) -> Res {
        let cur = sc.last();
        match low.split_once('.') {
            Some(("системныеполя" | "systemfields", n)) => return Ok(Value::int(cur.map_or(0, |c| if matches!(n, "номерпопорядкувгруппировке" | "groupserialnumber") { c.at.1 } else { c.at.0 }) as i64)),
            Some(("параметрыданных" | "dataparameters", n)) => return self.param(n),
            _ => {}
        }
        if row.is_none() && self.is_sum(low) {
            // `Сумма` as a total of `Сумма` is the field itself
            let me = format!("={low}");
            if !self.inside.borrow().contains(&me) {
                self.inside.borrow_mut().push(me);
                let r = self.total(low, sc);
                self.inside.borrow_mut().pop();
                return r
            }
        }
        if let Some(v) = cur.and_then(|c| c.own.as_ref()).filter(|_| row.is_none() && cur.is_some_and(|c| c.fields.first().is_some_and(|f| f == low))) { return Ok(v.clone()) }
        if self.calc.contains_key(low) && !self.inside.borrow().iter().any(|x| x == low) {
            self.inside.borrow_mut().push(low.into());
            let v = self.counted(low, sc, row);
            self.inside.borrow_mut().pop();
            return v;
        }
        if let Some(c) = self.cols.get(low) {
            if let Some(r) = row { return Ok(self.raw.rows[r][*c].clone()) }
            let Some(s) = cur else { return Ok(Value::Null) };
            let Some(first) = s.rows.first().map(|r| &self.raw.rows[*r][*c]) else { return Ok(Value::Null) };
            // a field that is not the same in the whole group has no value for it
            let own = grouped(low, sc);
            return Ok(if own || s.rows.iter().all(|r| self.raw.rows[*r][*c].eq(first)) { first.clone() } else { Value::Null });
        }
        if let Some((head, part)) = [".частидат.", ".dateparts.", ".началапериодов.", ".beginofperiods."].iter().find_map(|w| low.split_once(w)) {
            let Value::Date(d) = self.field(head, sc, row)? else { return Ok(Value::Null) };
            return Ok(match part {
                "названиемесяца" | "monthname" => Value::str(MONTHS[value::split_date(d).1 as usize - 1]),
                p => match p.strip_prefix("начало").and_then(|p| Some(match p { "дня" => "день", "недели" => "неделя", "декады" => "декада", "месяца" => "месяц", "квартала" => "квартал", "полугодия" => "полугодие", "года" => "год", _ => return None })) {
                    Some(p) => Value::Date(value::trunc(d, p).unwrap_or(d)),
                    None => match p.strip_prefix("номер").unwrap_or(p) { "месяца" | "месяц" | "monthnumber" => Value::int(value::date_part(d, "месяц")), "года" | "год" | "year" => Value::int(value::date_part(d, "год")), "квартала" | "квартал" => Value::int(value::date_part(d, "квартал")), "дня" | "день" | "day" => Value::int(value::date_part(d, "день")), "днянедели" | "деньнедели" => Value::int(value::date_part(d, "деньнедели")), "недели" | "неделя" => Value::int(value::date_part(d, "неделя")), "час" | "часа" => Value::int(value::date_part(d, "час")), _ => return Err(format!("Часть даты «{p}» пока не поддерживается").into()) },
                },
            });
        }
        // an attribute of a counted field
        if let Some((head, tail)) = prefix(low, |p| (p != low && (self.cols.contains_key(p) || self.calc.contains_key(p))).then(|| p.to_string())) {
            let v = self.field(&head, sc, row)?;
            return tail.split('.').try_fold(v, |v, p| if matches!(v, Value::Null | Value::Undefined) { Ok(Value::Null) } else { self.i.get(&v, p) });
        }
        Err(format!("Компоновка данных: поле «{low}» не найдено").into())
    }
    fn counted(&self, low: &str, sc: &[Scope], row: Option<usize>) -> Res {
        let q = &self.calc[low];
        let Some(rows) = sc.last().map(|c| &c.rows).filter(|r| row.is_none() && !r.is_empty()) else { return self.ev(q, sc, row) };
        let first = self.ev(q, sc, Some(rows[0]))?;
        if !grouped(low, sc) { for r in &rows[1..] { if !self.ev(q, sc, Some(*r))?.eq(&first) { return Ok(Value::Null) } } }
        Ok(first)
    }
    fn param(&self, low: &str) -> Res {
        let (n, rest) = low.split_once('.').unwrap_or((low, ""));
        let v = self.params.get(n).cloned().ok_or_else(|| format!("Не задан параметр «{n}»"))?;
        // the value may name another parameter
        if let Some(p) = path_of(&v) { if let Some(p) = p.to_lowercase().strip_prefix("параметрыданных.").filter(|p| *p != n) { return self.param(p) } }
        if rest.is_empty() { Ok(v) } else if matches!(v, Value::Undefined) { Ok(Value::Undefined) } else { self.i.get(&v, rest) }
    }
    fn total(&self, low: &str, sc: &[Scope]) -> Res {
        let Some(cur) = sc.last() else { return Ok(Value::Null) };
        // a field of the settings has an expression of its own for records
        if self.mine.contains(low) && sc.iter().any(|s| s.record) { return match cur.rows.first() { Some(r) => self.field(low, sc, Some(*r)), None => Ok(Value::Null) } }
        if let Some((f, whole)) = share(low) {
            let of = if whole { 1 } else { (sc.len() - 1).max(1) };
            return Ok(match (self.total(f, sc)?, if of == 1 { self.once(f, &sc[..1], || self.total(f, &sc[..1]))? } else { self.total(f, &sc[..of])? }) { (Value::Num(a), Value::Num(b)) if !b.is_zero() => Value::Num((a * Decimal::ONE_HUNDRED / b).round_dp(2).normalize()), _ => Value::Null });
        }
        let all = &self.totals[low];
        let mine = |g: &Vec<String>| if cur.fields.is_empty() { g.iter().any(|g| matches!(g.as_str(), "общийитог" | "overall" | "overalltotal")) } else { g.iter().any(|g| cur.fields.contains(g)) };
        match all.iter().find(|t| !t.0.is_empty() && mine(&t.0)).or_else(|| all.iter().find(|t| t.0.is_empty())) { Some(t) => self.ev(&t.1, sc, None), None => Ok(Value::Null) }
    }
    /// An expression that cannot be read is an error only where it is needed.
    fn lazy(&self, t: &str) -> Q { match self.parse(t) { Ok(q) => (*q).clone(), Err(x) => Q::Func("!".into(), vec![Q::Const(Value::str(&x.text))], false) } }
    /// The value of an expression. `row`: inside of an aggregate function.
    fn ev(&self, q: &Q, sc: &[Scope], row: Option<usize>) -> Res {
        let e = |q: &Q| self.ev(q, sc, row);
        let null = |v: &Value| matches!(v, Value::Null);
        Ok(match q {
            Q::Path(p) => self.field(&p.iter().map(|s| &*s.low).collect::<Vec<_>>().join("."), sc, row)?,
            Q::Param(n) => self.param(&n.low)?,
            Q::Const(v) => v.clone(),
            Q::Not(a) => { let v = e(a)?; if null(&v) { v } else { Value::Bool(!truth(&v)?) } }
            Q::Neg(a) => { let v = e(a)?; if null(&v) { v } else { Value::Num(-num(&v)?) } }
            Q::Bin("AND", a, b) => Value::Bool(self.yes(a, sc, row)? && self.yes(b, sc, row)?),
            Q::Bin("OR", a, b) => Value::Bool(self.yes(a, sc, row)? || self.yes(b, sc, row)?),
            Q::Bin(op, a, b) => {
                let (a, b) = (e(a)?, e(b)?);
                if null(&a) || null(&b) { return Ok(if matches!(*op, "+" | "-" | "*" | "/") { Value::Null } else { Value::Bool(false) }) }
                match *op {
                    "+" if matches!(a, Value::Str(_)) => Value::str(&format!("{}{}", self.i.text(&a)?, self.i.text(&b)?)),
                    "+" if matches!(a, Value::Date(_)) => Value::Date(crate::interp::secs(&b)? + if let Value::Date(d) = a { d } else { 0 }),
                    "-" if matches!((&a, &b), (Value::Date(_), Value::Date(_))) => if let (Value::Date(a), Value::Date(b)) = (a, b) { Value::int(a - b) } else { Value::Null },
                    "-" if matches!(a, Value::Date(_)) => Value::Date(if let Value::Date(d) = a { d } else { 0 } - crate::interp::secs(&b)?),
                    "+" => Value::Num(num(&a)? + num(&b)?), "-" => Value::Num(num(&a)? - num(&b)?), "*" => Value::Num(num(&a)?.checked_mul(num(&b)?).ok_or("Слишком большое число")?),
                    "/" => { let d = num(&b)?; if d.is_zero() { return Err("Деление на 0".into()) } Value::Num(num(&a)?.checked_div(d).ok_or("Слишком большое число")?) }
                    "=" => Value::Bool(a.eq(&b)), "<>" => Value::Bool(!a.eq(&b)),
                    "<" => Value::Bool(a.order(&b) == Ordering::Less), "<=" => Value::Bool(a.order(&b) != Ordering::Greater), ">" => Value::Bool(a.order(&b) == Ordering::Greater), ">=" => Value::Bool(a.order(&b) != Ordering::Less),
                    o => return Err(format!("Операция {o} в выражении СКД пока не поддерживается").into()),
                }
            }
            Q::Case(v, o) => { for (c, r) in v { if self.yes(c, sc, row)? { return e(r) } } match o { Some(o) => e(o)?, None => Value::Null } }
            Q::Like(a, m) => { let (a, m) = (e(a)?, e(m)?); if null(&a) || null(&m) { return Ok(Value::Bool(false)) } let c = |v: &Value| -> Res<Vec<char>> { Ok(self.i.text(v)?.to_lowercase().chars().collect()) }; Value::Bool(like(&c(&a)?, &c(&m)?)) }
            Q::IsNull(a, not) => Value::Bool(null(&e(a)?) != *not),
            Q::In(a, v, None) if a.len() == 1 => {
                let x = e(&a[0])?;
                for q in v { let y = e(q)?; if match elements(&y) { Some(l) => l.iter().any(|y| y.eq(&x)), None => y.eq(&x) } { return Ok(Value::Bool(true)) } }
                Value::Bool(false)
            }
            Q::Between(a, b, c) => { let (a, b, c) = (e(a)?, e(b)?, e(c)?); Value::Bool(a.order(&b) != Ordering::Less && a.order(&c) != Ordering::Greater) }
            Q::Val(p) => { let t = p.iter().map(|s| &*s.name).collect::<Vec<_>>().join("."); match crate::form::named_value(&self.i.cfg, &t) { Some(v) => v, None => match &p[..] { [k, v] => crate::builtins::enum_en(&k.low, &v.low).map(|(k, v)| sys(k, v)).ok_or_else(|| format!("Значение «{t}» не найдено"))?, _ => return Err(format!("Значение «{t}» не найдено").into()) } } }
            Q::RefIs(a, p) => { let v = e(a)?; Value::Bool(matches!(v, Value::Ref(m, _) if p.len() == 2 && { let o = self.i.meta(m); o.low == *p[1].low && (o.kind.ru().to_lowercase() == *p[0].low || o.kind.tag().to_lowercase() == *p[0].low) })) }
            Q::Cast(a, t, n) => {
                let v = e(a)?;
                match (&*t[0].low, &v) { (_, Value::Null) => v, ("число" | "number", _) => Value::Num(value::round(num(&v)?, n.get(1).copied().unwrap_or(0) as i32)), ("строка" | "string", _) => { let t = self.i.text(&v)?; Value::str(&match n.first() { Some(n) => t.chars().take(*n as usize).collect(), None => t }) } _ => v }
            }
            Q::Dot(a, p) => p.iter().try_fold(e(a)?, |v, p| if null(&v) { Ok(v) } else { self.i.get(&v, &p.low) })?,
            Q::Func(f, a, _) if f == "!" => return Err(a.first().map(|a| if let Q::Const(v) = a { v.text() } else { String::new() }).unwrap_or_default().into()),
            Q::Func(f, a, d) => self.func(f, a, *d, sc, row)?,
            _ => return Err("Такое выражение СКД пока не поддерживается".into()),
        })
    }
    /// A balance is not added over periods: of each set of dimensions only the first row counts for an opening one and the last row for a closing one.
    fn balance(&self, low: &str, s: &Scope) -> Res<Option<Vec<Value>>> {
        let role = |f: &str| self.info.get(f).map_or("", |i| i.role.as_str());
        let (Some(c), kind @ ("opening" | "closing"), false) = (self.cols.get(low), role(low), self.flat) else { return Ok(None) };
        let mut times: Vec<usize> = self.raw.cols.iter().enumerate().filter(|x| role(&x.1 .0) == "period").map(|x| x.0).collect();
        if times.is_empty() { return Ok(None) }
        // dates first: a document has no order of its own
        times.sort_by_key(|c| !self.raw.cols[*c].1.date);
        let dims: Vec<usize> = { let d: Vec<usize> = self.raw.cols.iter().enumerate().filter(|x| role(&x.1 .0) == "dimension").map(|x| x.0).collect(); if d.is_empty() { self.raw.cols.iter().enumerate().filter(|x| x.1 .1.num.is_none() && role(&x.1 .0).is_empty()).map(|x| x.0).collect() } else { d } };
        let mut best: HashMap<Vec<Key>, usize> = HashMap::default();
        let mut order = vec![];
        let rows = &self.raw.rows;
        for r in s.rows.iter() {
            let k: Vec<Key> = dims.iter().map(|d| Key::of(&rows[*r][*d])).collect();
            match best.entry(k.clone()) {
                std::collections::hash_map::Entry::Vacant(e) => { e.insert(*r); order.push(k) }
                std::collections::hash_map::Entry::Occupied(mut e) => {
                    let o = times.iter().map(|t| rows[*r][*t].order(&rows[*e.get()][*t])).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Greater);
                    if (kind == "opening") == (o == Ordering::Less) { e.insert(*r); }
                }
            }
        }
        Ok(Some(order.iter().map(|k| rows[best[k]][*c].clone()).filter(|v| !matches!(v, Value::Null)).collect()))
    }
    fn yes(&self, q: &Q, sc: &[Scope], row: Option<usize>) -> Res<bool> { match self.ev(q, sc, row)? { Value::Null | Value::Undefined => Ok(false), v => truth(&v) } }
    fn func(&self, f: &str, a: &[Q], distinct: bool, sc: &[Scope], row: Option<usize>) -> Res {
        let f = ru(f);
        let e = |k: usize| a.get(k).map_or(Ok(Value::Undefined), |q| self.ev(q, sc, row));
        // a text parameter: a string or a word
        let word = |k: usize| -> Res<String> { Ok(match a.get(k) { Some(Q::Path(p)) if p.len() == 1 => p[0].low.to_string(), Some(q) => self.i.text(&self.ev(q, sc, row)?)?.to_lowercase(), None => String::new() }) };
        let nested = |q: &Q| matches!(q, Q::Func(f, ..) if gives_rows(ru(f)));
        let records = || sc.last().map_or(&[][..], |s| &s.rows[..]);
        let text = |k: usize| -> Res<String> { self.i.text(&e(k)?) };
        // values of the first parameter in every row of the group
        let values = || -> Res<Vec<Value>> {
            let q = a.first().ok_or("Агрегатная функция без параметра")?;
            let v: Vec<Value> = if nested(q) { rows_of(&self.ev(q, sc, None)?).unwrap_or_default().1.into_iter().filter_map(|r| r.into_iter().next()).collect() } else if let Q::Star(_) = q { vec![Value::int(1); sc.last().map_or(0, |s| s.rows.len())] } else { sc.last().map_or(&[][..], |s| &s.rows[..]).iter().map(|r| self.ev(q, sc, Some(*r))).collect::<Res<_>>()? };
            let mut seen = HashSet::new();
            Ok(v.into_iter().filter(|v| !matches!(v, Value::Null) && (!distinct || seen.insert(Key::of(v)))).collect())
        };
        // pairs of numbers in all rows of the group: those that have both
        let pairs = |both: bool| -> Res<Vec<(f64, f64)>> {
            let mut v = vec![];
            for r in records() { let y = self.ev(a.first().ok_or("Агрегатная функция без параметра")?, sc, Some(*r))?; let x = if both { self.ev(a.get(1).ok_or("Недостаточно фактических параметров")?, sc, Some(*r))? } else { Value::int(0) }; if !matches!(x, Value::Null) && !matches!(y, Value::Null) { v.push((float(&x)?, float(&y)?)) } }
            Ok(v)
        };
        Ok(match f {
            "\u{1}выбор" => match self.variant(&text(0)?, sc, row)?.as_ref().and_then(part_of).map(|p| p.at("значение")) { Some(v) => match path_of(&v) { Some(p) => self.field(&p.to_lowercase(), sc, row)?, None => v }, None => Value::Null },
            "\u{1}представление" => { let low = text(0)?; match self.variant(&low, sc, row)?.as_ref().and_then(part_of).map(|p| p.str("представлениезначения")).filter(|t| !t.is_empty()) { Some(t) => Value::str(&t), None => self.field(&low, sc, row)? } }
            "сумма" => {
                let v = match (a.first(), sc.last()) { (Some(Q::Path(p)), Some(s)) if row.is_none() => { let low = p.iter().map(|s| &*s.low).collect::<Vec<_>>().join("."); match self.balance(&low, s)? { Some(v) => v, None => values()? } } _ => values()? }; if v.is_empty() { Value::Null } else { let mut s = Decimal::ZERO; for x in &v { s = s.checked_add(num(x)?).ok_or("Слишком большое число")? } Value::Num(s) } }
            "количество" => Value::int(values()?.len() as i64),
            "минимум" => values()?.into_iter().min_by(|a, b| a.order(b)).unwrap_or(Value::Null),
            "максимум" => values()?.into_iter().max_by(|a, b| a.order(b)).unwrap_or(Value::Null),
            "среднее" => { let v = values()?; if v.is_empty() { Value::Null } else { let mut s = Decimal::ZERO; for x in &v { s += num(x)? } Value::Num(s / Decimal::from(v.len())) } }
            "соединитьстроки" => {
                let or = |k: usize, t: &str| if has_text(a.get(k)) { text(k) } else { Ok(t.to_string()) };
                let (by, between) = (or(1, "\n")?, or(2, "; ")?);
                let rows = if a.first().is_some_and(nested) { rows_of(&self.ev(&a[0], sc, None)?).unwrap_or_default().1 } else { values()?.into_iter().map(|v| vec![v]).collect() };
                Value::str(&rows.iter().map(|r| Ok(r.iter().map(|v| self.show(v)).collect::<Res<Vec<_>>>()?.join(&between))).collect::<Res<Vec<_>>>()?.join(&by))
            }
            "массив" => array(values()?),
            "таблицазначений" => {
                let (mut names, mut cols): (Vec<String>, Vec<&Q>) = (vec![], vec![]);
                for q in a {
                    if let Q::Const(Value::Str(s)) = q { if let (Some(n), Some(last)) = (s.strip_prefix('\u{1}'), names.last_mut()) { *last = n.into(); continue } }
                    names.push(if let Q::Path(p) = q { p.iter().map(|s| &*s.name).collect() } else { format!("Колонка{}", names.len() + 1) });
                    cols.push(q);
                }
                let (mut seen, mut rows) = (HashSet::new(), vec![]);
                for r in records() { let v = cols.iter().map(|q| self.ev(q, sc, Some(*r))).collect::<Res<Vec<_>>>()?; if !distinct || seen.insert(v.iter().map(Key::of).collect::<Vec<_>>()) { rows.push(v) } }
                table(&names, rows)
            }
            "свернуть" | "получитьчасть" | "упорядочить" => {
                let v = self.ev(a.first().ok_or("Недостаточно фактических параметров")?, sc, None)?;
                let Some((names, mut rows)) = rows_of(&v) else { return Err(format!("«{f}»: нужен массив или таблица значений").into()) };
                let t = text(1)?;
                match f {
                    "получитьчасть" => { let c = columns_of(&names, &t)?; return Ok(table(&c.iter().map(|k| names[*k].clone()).collect::<Vec<_>>(), rows.into_iter().map(|r| c.iter().map(|k| r[*k].clone()).collect()).collect())) }
                    "свернуть" => { let c = if names.is_empty() || t.trim().is_empty() { (0..names.len().max(1)).collect() } else { columns_of(&names, &t)? }; let mut seen = HashSet::new(); rows.retain(|r| seen.insert(c.iter().map(|k| Key::of(&r[*k])).collect::<Vec<_>>())) }
                    _ => {
                        let by: Vec<(usize, bool)> = if names.is_empty() { vec![(0, matches!(t.trim().to_lowercase().as_str(), "убыв" | "desc"))] } else if t.trim().is_empty() { (0..names.len()).map(|k| (k, false)).collect() } else { order_of(&t).into_iter().map(|(n, down)| Ok((columns_of(&names, &n)?[0], down))).collect::<Res<_>>()? };
                        let mut keyed = rows.into_iter().map(|r| Ok((by.iter().map(|(c, _)| self.sortable(r[*c].clone())).collect::<Res<Vec<_>>>()?, r))).collect::<Res<Vec<_>>>()?;
                        keyed.sort_by(|a, b| by.iter().enumerate().map(|(k, (_, down))| { let o = a.0[k].order(&b.0[k]); if *down { o.reverse() } else { o } }).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal));
                        rows = keyed.into_iter().map(|x| x.1).collect();
                    }
                }
                if names.is_empty() { array(rows.into_iter().flatten().collect()) } else { table(&names, rows) }
            }
            "каждый" | "любой" => { let q = a.first().ok_or("Агрегатная функция без параметра")?; let mut y = f == "каждый"; for r in records() { if self.yes(q, sc, Some(*r))? == (f == "любой") { y = f == "любой"; break } } Value::Bool(y) }
            "дисперсиягенеральнойсовокупности" | "дисперсиявыборки" | "стандартноеотклонениегенеральнойсовокупности" | "стандартноеотклонениевыборки" => {
                let v: Vec<f64> = pairs(false)?.into_iter().map(|p| p.1).collect();
                let (n, less) = (v.len() as f64, if f.ends_with("выборки") { 1.0 } else { 0.0 });
                if n - less <= 0.0 { return Ok(Value::Null) }
                let mid = v.iter().sum::<f64>() / n;
                let d = v.iter().map(|x| (x - mid) * (x - mid)).sum::<f64>() / (n - less);
                real(if f.starts_with("дисперсия") { d } else { d.sqrt() })
            }
            "ковариациягенеральнойсовокупности" | "ковариациявыборки" | "корреляция" | "регрессиянаклон" | "регрессияотрезок" | "регрессияколичество" | "регрессияr2" | "регрессиясреднееx" | "регрессиясреднееy" | "регрессияsxx" | "регрессияsyy" | "регрессияsxy" => {
                // the first parameter is y, the second is x
                let v = pairs(true)?;
                let n = v.len() as f64;
                if f == "регрессияколичество" { return Ok(Value::int(v.len() as i64)) }
                if v.is_empty() || f == "ковариациявыборки" && v.len() < 2 { return Ok(Value::Null) }
                let (x, y) = (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n);
                let sum = |g: &dyn Fn(f64, f64) -> f64| v.iter().map(|p| g(p.0 - x, p.1 - y)).sum::<f64>();
                let (xx, yy, xy) = (sum(&|a, _| a * a), sum(&|_, b| b * b), sum(&|a, b| a * b));
                match f {
                    "ковариациягенеральнойсовокупности" => real(xy / n), "ковариациявыборки" => real(xy / (n - 1.0)),
                    "корреляция" => if xx * yy > 0.0 { real(xy / (xx * yy).sqrt()) } else { Value::Null },
                    "регрессиянаклон" => if xx > 0.0 { real(xy / xx) } else { Value::Null }, "регрессияотрезок" => if xx > 0.0 { real(y - xy / xx * x) } else { Value::Null },
                    "регрессияr2" => if xx <= 0.0 { Value::Null } else if yy <= 0.0 { Value::int(1) } else { real(xy * xy / (xx * yy)) },
                    "регрессиясреднееx" => real(x), "регрессиясреднееy" => real(y), "регрессияsxx" => real(xx), "регрессияsyy" => real(yy), _ => real(xy),
                }
            }
            "местовпорядке" => {
                if has_text(a.get(1)) && !text(1)?.trim().is_empty() { return Err("МестоВПорядке: порядок для иерархии пока не поддерживается".into()) }
                let Some(p) = self.peers(&word(2)?, sc) else { return Ok(Value::Null) };
                let t = text(0)?;
                let by = order_of(&t).into_iter().map(|(e, down)| Ok((self.parse(&e)?, down))).collect::<Res<Vec<_>>>()?;
                if by.is_empty() { return Ok(Value::int(p.me as i64 + 1)) }
                self.place(format!("место {t}"), p, |p| self.ranks(&by, p))?
            }
            "классификацияabc" => {
                let Some(p) = self.peers(&word(3)?, sc) else { return Ok(Value::Null) };
                let (t, n, by) = (text(0)?, crate::interp::idx(&e(1)?)?, text(2)?);
                let ends: Vec<Decimal> = if by.trim().is_empty() { (1..n).map(|k| Decimal::ONE_HUNDRED * Decimal::from(k) / Decimal::from(n)).collect() } else { by.split(',').map(|x| x.trim().trim_end_matches('%').parse().map_err(|_| format!("КлассификацияABC: «{x}» не число").into())).collect::<Res<_>>()? };
                if n == 0 || ends.len() != n - 1 { return Err(format!("КлассификацияABC: для {n} групп нужно на один процент меньше, а здесь их {}", ends.len()).into()) }
                let q = self.parse(&t)?;
                self.place(format!("abc {n} {by} {t}"), p, |p| self.classes(&q, n, &ends, p))?
            }
            "групповаяобработка" => {
                if has_text(a.get(1)) && !text(1)?.trim().is_empty() { return Err("ГрупповаяОбработка: выражения для иерархии пока не поддерживаются".into()) }
                let Some(p) = self.peers(&word(2)?, sc) else { return Ok(Value::Null) };
                let (names, by) = self.listed(&text(0)?)?;
                let mut rows = vec![];
                for k in 0..p.all.len() { let s = p.scopes(k); rows.push(by.iter().map(|q| self.ev(q, &s, None)).collect::<Res<Vec<_>>>()?) }
                let t = table(&names, rows);
                let cur = self.i.nth(&t, p.me)?.unwrap_or(Value::Undefined);
                Value::obj(Obj::Struct(RefCell::new(vec![named("Данные", t), named("ТекущийЭлемент", cur)])))
            }
            "уровень" => Value::int(sc.len() as i64 - 1),
            "номерпопорядку" => Value::int(sc.last().map_or(0, |c| c.at.0) as i64),
            "номерпопорядкувгруппировке" => Value::int(sc.last().map_or(0, |c| c.at.1) as i64),
            "acos" | "asin" | "atan" | "cos" | "exp" | "log" | "log10" | "sin" | "sqrt" | "tan" | "pow" => {
                let v = e(0)?;
                if matches!(v, Value::Null) { return Ok(v) }
                let x = float(&v)?;
                let r = match f { "acos" => x.acos(), "asin" => x.asin(), "atan" => x.atan(), "cos" => x.cos(), "exp" => x.exp(), "log" => x.ln(), "log10" => x.log10(), "sin" => x.sin(), "sqrt" => x.sqrt(), "tan" => x.tan(), _ => x.powf(float(&e(1)?)?) };
                match real(r) { Value::Null => return Err(format!("Функция {f}: недопустимое значение параметра").into()), v => v }
            }
            "длинастроки" => { let v = e(0)?; if matches!(v, Value::Null) { v } else { Value::int(self.i.text(&v)?.chars().count() as i64) } }
            "типзначения" => self.i.builtin("типзнч", &mut [e(0)?]).unwrap_or(Ok(Value::Undefined))?,
            "вычислитьвыражение" | "вычислить" => {
                let q = self.parse(&self.i.text(&e(0)?)?)?;
                let (g, t) = (word(1)?.split(',').next().unwrap_or("").trim().to_string(), word(2)?);
                let n = match t.as_str() {
                    "общийитог" | "overall" | "overalltotal" => 1,
                    "" | "группировка" | "group" | "grouping" | "группировканересурса" | "groupnonresource" | "groupingnonresource" => if g.is_empty() { sc.len() } else { self.group_at(&g, sc).map(|k| k + 1).ok_or_else(|| format!("ВычислитьВыражение: группировка «{g}» не найдена"))? },
                    t => return Err(format!("ВычислитьВыражение: тип расчёта «{t}» пока не поддерживается").into()),
                };
                let mut at = sc[..n.min(sc.len())].to_vec();
                // from one group to another: `"Первая", "Текущая"` adds up as it goes
                if has_text(a.get(3)) || has_text(a.get(4)) {
                    if let Some(p) = if n == 1 { None } else { self.peers(&g, sc) } {
                        // the groups go as they are shown, or in an order of their own
                        let by = if has_text(a.get(5)) { order_of(&text(5)?).into_iter().map(|(e, down)| Ok((self.parse(&e)?, down))).collect::<Res<Vec<_>>>()? } else { vec![] };
                        let mut turn: Vec<usize> = (0..p.all.len()).collect();
                        if !by.is_empty() { let r = self.ranks(&by, &p)?; turn.sort_by_key(|k| r[*k]) }
                        let (all, k) = (turn.iter().map(|k| p.rows(*k)).collect::<Vec<_>>(), turn.iter().position(|k| *k == p.me).unwrap_or(0));
                        at = p.base.clone();
                        let side = |i: usize, none: i64| -> Res<i64> {
                            let k = k as i64;
                            Ok(match word(i)?.as_str() { "" => none, "первая" | "first" => 0, "предыдущая" | "previous" => k - 1, "текущая" | "current" => k, "следующая" | "next" => k + 1, "последняя" | "last" => all.len() as i64 - 1, w => match w.replace(['(', ')', ' '], "").parse::<i64>() { Ok(n) => k + n, Err(_) => return Err(format!("ВычислитьВыражение: граница «{w}» пока не поддерживается").into()) } })
                        };
                        let (from, to) = (side(3, 0)?, side(4, all.len() as i64 - 1)?);
                        let rows = (from.max(0)..=to.min(all.len() as i64 - 1)).flat_map(|i| all[i as usize].iter().copied()).collect();
                        if let Some(s) = at.last_mut() { s.rows = Rc::new(rows) }
                    }
                }
                if at.len() == 1 { self.once(&format!("={}", self.i.text(&e(0)?)?), &at, || self.ev(&q, &at, None))? } else { self.ev(&q, &at, None)? }
            }
            f if f.starts_with("вычислитьвыражениесгруппировкой") => {
                let (names, list) = self.listed(&text(0)?)?;
                let as_table = f.ends_with("таблицазначений");
                // filters of the rows and of the groups
                let given = |k: usize| -> Res<Option<Rc<Q>>> { let t = text(k)?; if t.trim().is_empty() { Ok(None) } else { self.parse(&t).map(Some) } };
                let (of_rows, of_groups) = (given(2)?, given(3)?);
                let by = self.i.text(&e(1)?)?;
                let by: Vec<Rc<Q>> = commas(&by).iter().map(|t| self.parse(t)).collect::<Res<_>>()?;
                let (mut order, mut groups) = (vec![], HashMap::<Vec<Key>, Vec<usize>>::default());
                for r in records() { if let Some(q) = &of_rows { if !self.yes(q, sc, Some(*r))? { continue } } let k: Vec<Key> = by.iter().map(|q| self.ev(q, sc, Some(*r)).map(|v| Key::of(&v))).collect::<Res<_>>()?; groups.entry(k.clone()).or_insert_with(|| { order.push(k); vec![] }).push(*r) }
                let fields = Rc::new(by.iter().filter_map(|q| if let Q::Path(p) = &**q { Some(p.iter().map(|s| &*s.low).collect::<Vec<_>>().join(".")) } else { None }).collect::<Vec<_>>());
                let mut out = vec![];
                for k in order { let mut s = sc.to_vec(); s.push(Scope { fields: fields.clone(), rows: Rc::new(groups.remove(&k).unwrap_or_default()), at: (0, 0), ..Default::default() }); if let Some(q) = &of_groups { if !self.yes(q, &s, None)? { continue } } out.push(list.iter().map(|q| self.ev(q, &s, None)).collect::<Res<Vec<_>>>()?) }
                if as_table { table(&names, out) } else { array(out.into_iter().filter_map(|r| r.into_iter().next()).collect()) }
            }
            "естьnull" => { let v = e(0)?; if matches!(v, Value::Null) { e(1)? } else { v } }
            "началопериода" | "конецпериода" => { let Value::Date(d) = e(0)? else { return Ok(Value::Null) }; let p = word(1)?; Value::Date(if f == "началопериода" { value::trunc(d, &p) } else { value::next_period(d, &p).map(|d| d - 1) }.ok_or_else(|| format!("Неизвестный период «{p}»"))?) }
            "добавитькдате" => { let Value::Date(d) = e(0)? else { return Ok(Value::Null) }; let p = word(1)?; Value::Date(value::date_add(d, &p, crate::interp::secs(&e(2)?)?).ok_or_else(|| format!("Неизвестный период «{p}»"))?) }
            "разностьдат" => { let (Value::Date(x), Value::Date(y)) = (e(0)?, e(1)?) else { return Ok(Value::Null) }; let p = word(2)?; Value::int(value::date_diff(x, y, &p).ok_or_else(|| format!("РазностьДат: период «{p}» пока не поддерживается"))?) }
            "универсальноевремя" | "местноевремя" => { let Value::Date(d) = e(0)? else { return Ok(Value::Null) }; let z = self.i.session_zone()?; Value::Date(if d == 0 { 0 } else if f == "универсальноевремя" { crate::zones::universal(&z, d)? } else { crate::zones::local(&z, d)? }) }
            "год" | "месяц" | "день" | "час" | "минута" | "секунда" | "квартал" | "неделя" | "деньгода" | "деньнедели" => { let Value::Date(d) = e(0)? else { return Ok(Value::Null) }; Value::int(value::date_part(d, f)) }
            "представление" | "строка" => { let v = e(0)?; Value::str(&self.show(&v)?) }
            "датавремя" => { let n = (0..a.len()).map(|k| crate::interp::secs(&e(k)?)).collect::<Res<Vec<_>>>()?; let g = |k: usize| n.get(k).copied().unwrap_or(if k < 3 { 1 } else { 0 }); Value::Date(value::make_date(g(0), g(1), g(2), g(3), g(4), g(5))) }
            "подстрока" => { let t = self.i.text(&e(0)?)?; let (s, n) = (crate::interp::idx(&e(1)?)?.max(1) - 1, crate::interp::idx(&e(2)?)?); Value::str(&t.chars().skip(s).take(n).collect::<String>()) }
            _ => {
                let mut v = a.iter().map(|q| self.ev(q, sc, row)).collect::<Res<Vec<_>>>()?;
                if let Some((path, name)) = f.rsplit_once('.') {
                    // a method of a manager, or a function of a common module
                    let mut p = path.split('.');
                    return match p.next().and_then(|r| self.i.root(r)) { Some(r) => { let o = p.try_fold(r, |v, p| self.i.get(&v, p))?; self.i.call_method(&o, name, v) } None => self.i.call_handler(f, &mut v) };
                }
                self.i.builtin(f, &mut v).or_else(|| self.i.client(f, &mut v)).unwrap_or_else(|| Err(format!("Функция «{f}» в выражении СКД пока не поддерживается").into()))?
            }
        })
    }
    /// `Сумма(Сумма) КАК Итого, Город`: names and expressions.
    fn listed(&self, t: &str) -> Res<(Vec<String>, Vec<Rc<Q>>)> {
        let (mut names, mut list) = (vec![], vec![]);
        for (k, one) in commas(t).into_iter().enumerate() {
            let (e, n) = aliased(one);
            names.push(if n.chars().all(|c| c.is_alphanumeric() || c == '_') { n } else { format!("Колонка{}", k + 1) });
            list.push(self.parse(&e)?);
        }
        if list.is_empty() { return Err("Функция без выражения".into()) }
        Ok((names, list))
    }
    /// A filter on the values of a scope.
    fn test(&self, item: &Value, sc: &[Scope]) -> Res<bool> {
        let Some(p) = part_of(item).filter(|p| p.used()) else { return Ok(true) };
        if p.kind != "ЭлементОтбораКомпоновкиДанных" {
            let v = p.list().iter().filter(|x| part_of(x).is_some_and(Part::used)).map(|x| self.test(x, sc)).collect::<Res<Vec<_>>>()?;
            return Ok(match p.str("типгруппы").as_str() { "ГруппаИли" => v.is_empty() || v.contains(&true), "ГруппаНе" => !v.iter().all(|x| *x), _ => v.iter().all(|x| *x) });
        }
        let side = |v: Value| match path_of(&v) { Some(f) => self.field(&f.to_lowercase(), sc, None), None => operand(self.i, "", v) };
        let (l, r) = (side(p.at("левоезначение"))?, side(p.at("правоезначение"))?);
        let list = || elements(&r).unwrap_or_else(|| vec![r.clone()]);
        let under = |x: &Value| -> Res<bool> {
            let (mut v, of) = (x.clone(), list());
            for _ in 0..50 { if of.iter().any(|y| y.eq(&v)) { return Ok(true) } if empty(&v) { break } v = match self.i.get(&v, "родитель") { Ok(v) => v, Err(_) => break } }
            Ok(false)
        };
        let has = || -> Res<(String, String)> { Ok((self.show(&l)?.to_lowercase(), self.show(&r)?.to_lowercase())) };
        // a type that was never given is compared as empty
        let same = |a: &Value, b: &Value| a.eq(b) || matches!((a, b), (Value::Null | Value::Undefined, b) | (b, Value::Null | Value::Undefined) if matches!(b, Value::Null | Value::Undefined));
        Ok(match p.str("видсравнения").as_str() {
            "Равно" => same(&l, &r), "НеРавно" => !same(&l, &r), "Заполнено" => !empty(&l), "НеЗаполнено" => empty(&l),
            "Больше" => !matches!(l, Value::Null) && l.order(&r) == Ordering::Greater, "БольшеИлиРавно" => !matches!(l, Value::Null) && l.order(&r) != Ordering::Less, "Меньше" => !matches!(l, Value::Null) && l.order(&r) == Ordering::Less, "МеньшеИлиРавно" => !matches!(l, Value::Null) && l.order(&r) != Ordering::Greater,
            "ВСписке" => list().iter().any(|x| x.eq(&l)), "НеВСписке" => !list().iter().any(|x| x.eq(&l)), "ВИерархии" | "ВСпискеПоИерархии" => under(&l)?, "НеВИерархии" | "НеВСпискеПоИерархии" => !under(&l)?,
            "Содержит" => { let (a, b) = has()?; a.contains(&b) } "НеСодержит" => { let (a, b) = has()?; !a.contains(&b) } "НачинаетсяС" => { let (a, b) = has()?; a.starts_with(&b) } "НеНачинаетсяС" => { let (a, b) = has()?; !a.starts_with(&b) }
            "Подобно" | "НеПодобно" => { let (a, b) = has()?; like(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>()) == (p.str("видсравнения") == "Подобно") }
            k => return Err(format!("Отбор «{k}» пока не поддерживается").into()),
        })
    }
    fn passes(&self, filter: &Value, sc: &[Scope]) -> Res<bool> { for x in part_of(filter).map(Part::list).unwrap_or_default() { if !self.test(&x, sc)? { return Ok(false) } } Ok(true) }

    // ---- groups

    fn show(&self, v: &Value) -> Res<String> {
        Ok(match v {
            Value::Ref(..) => { let k = Key::of(v); if let Some(t) = self.texts.borrow().get(&k) { return Ok(t.clone()) } let t = self.i.text(v)?; self.texts.borrow_mut().insert(k, t.clone()); t }
            Value::Date(0) => String::new(),
            Value::Date(d) => value::date_text(*d, if d.rem_euclid(value::DAY) == 0 { "dd.MM.yyyy" } else { "dd.MM.yyyy HH:mm:ss" }),
            v => self.i.text(v)?,
        })
    }
    /// Reads the texts of many references at once.
    fn learn<'v>(&self, v: impl Iterator<Item = &'v Value>) -> Res<()> {
        let mut of: BTreeMap<usize, Vec<[u8; 16]>> = BTreeMap::new();
        { let have = self.texts.borrow(); for v in v { if let Value::Ref(m, id) = v { if *id != [0; 16] && (!self.i.meta(*m).kind.listed() || self.i.has_own_text(*m)) && !have.contains_key(&Key::of(v)) { of.entry(*m).or_default().push(*id) } } } }
        for (m, ids) in of.into_iter().filter(|x| x.1.len() > 1) { for (id, t) in self.i.texts(m, &ids)? { self.texts.borrow_mut().insert(Key::of(&Value::Ref(m, id)), t); } }
        Ok(())
    }
    /// Fields of a group with the kinds of grouping.
    fn group_fields(&self, g: &Part) -> Res<Vec<(String, String, String)>> {
        let mut out = vec![];
        for f in g.inside("полягруппировки") {
            let Some(f) = part_of(&f).filter(|f| f.used()) else { continue };
            if f.kind == "АвтоПолеГруппировкиКомпоновкиДанных" { continue }
            out.push((path_of(&f.at("поле")).unwrap_or_default().to_lowercase(), f.str("типгруппировки"), f.str("типдополнения").to_lowercase()));
        }
        Ok(out)
    }
    /// The groups that a part of the structure makes of the rows of the last scope, in order.
    fn split(&self, g: &Part, sc: &[Scope]) -> Res<(Rc<Vec<String>>, Vec<Inst>)> {
        let fields = self.group_fields(g)?;
        let names = Rc::new(fields.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
        let rows = sc.last().map(|s| s.rows.clone()).unwrap_or_default();
        let mut out: Vec<Inst> = vec![];
        if fields.is_empty() { out = rows.iter().map(|r| Inst { rows: Rc::new(vec![*r]), value: None, kids: vec![], folder: false }).collect() } else {
            let mut at = HashMap::default();
            let mut made: Vec<(Value, Vec<usize>)> = vec![];
            let from = self.cols.get(FROM);
            for r in rows.iter() {
                // rows of a set that has none of these fields are not in this group
                if let Some(c) = from { if let Value::Num(n) = &self.raw.rows[*r][*c] { let p = &self.parts[rust_decimal::prelude::ToPrimitive::to_usize(n).unwrap_or(0)]; let has = |f: &str, p: &dyn Fn(&str) -> bool| prefix(f, |x| p(x).then_some(())).is_some(); if names.iter().any(|f| has(f, &|x| self.cols.contains_key(x))) && !names.iter().any(|f| has(f, &|x| p.contains(x))) { continue } } }
                let v = names.iter().map(|f| self.field(f, sc, Some(*r))).collect::<Res<Vec<_>>>()?;
                let k: Vec<Key> = v.iter().map(Key::of).collect();
                let n = *at.entry(k).or_insert_with(|| { made.push((v[0].clone(), vec![])); made.len() - 1 });
                made[n].1.push(*r);
            }
            match fields[0].1.as_str() {
                h @ ("Иерархия" | "ТолькоИерархия") if fields.len() == 1 => {
                    for (v, r) in made {
                        let (mut up, mut p) = (vec![], v.clone());
                        while let (Value::Ref(..), true) = (&p, up.len() < 50) { p = match self.i.get(&p, "родитель") { Ok(x) if !empty(&x) => x, _ => break }; up.push(p.clone()) }
                        let mut level = &mut out;
                        for f in up.into_iter().rev() {
                            let n = match level.iter().position(|x| x.folder && x.value.as_ref().is_some_and(|v| v.eq(&f))) { Some(n) => n, None => { level.push(Inst { rows: Default::default(), value: Some(f), kids: vec![], folder: true }); level.len() - 1 } };
                            Rc::make_mut(&mut level[n].rows).extend(&r);
                            level = &mut level[n].kids;
                        }
                        if h == "Иерархия" { level.push(Inst { rows: Rc::new(r), value: Some(v), kids: vec![], folder: false }) }
                    }
                }
                _ => {
                    // periods without rows between the first one and the last one
                    if fields.len() == 1 && value::trunc(0, &fields[0].2).is_some() {
                        let dates: HashSet<i64> = made.iter().filter_map(|m| if let Value::Date(d) = m.0 { value::trunc(d, &fields[0].2) } else { None }).filter(|d| *d > 0).collect();
                        if let (Some(a), Some(b)) = (dates.iter().min(), dates.iter().max()) { let mut d = *a; for _ in 0..5000 { let Some(n) = value::next_period(d, &fields[0].2).filter(|n| n < b) else { break }; d = n; if !dates.contains(&d) { made.push((Value::Date(d), vec![])) } } }
                    }
                    out = made.into_iter().map(|(v, r)| Inst { rows: Rc::new(r), value: Some(v), kids: vec![], folder: false }).collect()
                }
            }
        }
        let by = self.order_by(g, &names);
        self.sort(&mut out, &by, &names, sc)?;
        // a filter of the group, and only the first ones
        let filter = g.at("отбор");
        if part_of(&filter).is_some_and(|f| !f.items.borrow().is_empty()) {
            let mut keep = vec![];
            for x in out { let mut s = sc.to_vec(); s.push(Scope { fields: names.clone(), rows: x.rows.clone(), record: names.is_empty(), ..Default::default() }); if self.passes(&filter, &s)? { keep.push(x) } }
            out = keep;
        }
        if let Some(Value::Num(n)) = self.output(g, "количествозаписей") { let n = rust_decimal::prelude::ToPrimitive::to_usize(&n).unwrap_or(0); if n > 0 { out.truncate(n) } }
        Ok((names, out))
    }
    /// The order of a group: its own, or that of the report for the fields this group has.
    fn order_by(&self, g: &Part, names: &[String]) -> Vec<(String, bool)> {
        let mut by: Vec<(String, bool)> = vec![];
        let mut own = g.inside("порядок");
        if own.is_empty() { own.push(Part::new("АвтоЭлементПорядкаКомпоновкиДанных")) }
        for o in own {
            let Some(o) = part_of(&o).filter(|o| o.used()) else { continue };
            let one = |o: &Part| path_of(&o.at("поле")).map(|p| (p.to_lowercase(), o.str("типупорядочивания") == "Убыв"));
            if o.kind == "ЭлементПорядкаКомпоновкиДанных" { by.extend(one(o)); continue }
            by.extend(self.order.iter().filter_map(|o| part_of(o).filter(|o| o.used() && o.kind == "ЭлементПорядкаКомпоновкиДанных").and_then(one)).filter(|(p, _)| names.is_empty() || self.is_sum(p) || names.iter().any(|n| p == n || p.starts_with(&format!("{n}.")))));
        }
        if by.is_empty() { by.extend(names.iter().map(|n| (n.clone(), false))) }
        by
    }
    fn sort(&self, v: &mut Vec<Inst>, by: &[(String, bool)], names: &Rc<Vec<String>>, sc: &[Scope]) -> Res<()> {
        if by.is_empty() || v.is_empty() { return Ok(()) }
        self.learn(v.iter().filter_map(|x| x.value.as_ref()))?;
        let mut keyed = Vec::with_capacity(v.len());
        let mut s = sc.to_vec();
        for mut x in std::mem::take(v) {
            self.sort(&mut x.kids, by, names, sc)?;
            s.truncate(sc.len());
            s.push(Scope { fields: names.clone(), rows: x.rows.clone(), own: x.value.clone().filter(|_| x.rows.is_empty()), record: names.is_empty(), ..Default::default() });
            let mut k = vec![];
            for (f, down) in by {
                let (val, d) = match (&x.value, self.info.get(f).and_then(|i| i.sort.as_ref())) { (Some(v), _) if x.folder && names.first() == Some(f) => (v.clone(), false), (_, Some((q, d))) => (self.ev(q, &s, None)?, *d), _ => (self.field(f, &s, None)?, false) };
                k.push((self.sortable(val)?, *down != d));
            }
            // letters are compared without their case: it is taken away once, not in every comparison
            keyed.push((k.into_iter().map(|(v, down)| (if let Value::Str(t) = &v { crate::fast::low(t) } else { String::new() }, v, down)).collect::<Vec<_>>(), x));
        }
        // folders go first
        keyed.sort_by(|a, b| b.1.folder.cmp(&a.1.folder).then_with(|| a.0.iter().zip(&b.0).map(|(x, y)| { let o = x.0.cmp(&y.0); let o = if o != Ordering::Equal && !x.0.is_empty() && !y.0.is_empty() { o } else { x.1.order(&y.1) }; if x.2 { o.reverse() } else { o } }).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)));
        *v = keyed.into_iter().map(|x| x.1).collect();
        Ok(())
    }
    /// An output parameter of a part that is switched on.
    fn output(&self, p: &Part, low: &str) -> Option<Value> { part_of(&p.at("параметрывывода"))?.param(low).as_ref().and_then(part_of).filter(|p| p.used()).map(|p| p.at("значение")) }

    // ---- fields to show

    fn title(&self, low: &str, name: &str) -> String {
        if let (Some((f, whole)), Some((n, _))) = (share(low), name.rsplit_once('.')) { return format!("{}, {}", self.title(f, n), if whole { "% от общего итога" } else { "% в группе" }) }
        if let Some(t) = self.info.get(low).map(|i| &i.title).filter(|t| !t.is_empty()) { return t.clone() }
        // fields that every report has
        match low.split_once('.') {
            Some(("системныеполя" | "systemfields", n)) => return match n { "номерпопорядку" | "serialnumber" => "№ п/п", "номерпопорядкувгруппировке" | "groupserialnumber" => "№ п/п в группировке", "уровень" | "level" => "Уровень", "уровеньвгруппировке" | "grouplevel" => "Уровень в группировке", _ => return crate::ui::label(name.rsplit('.').next().unwrap_or(name)) }.into(),
            Some(("параметрыданных" | "dataparameters", n)) => if let Some(t) = self.named.get(n) { return t.clone() },
            _ => {}
        }
        if let Some((h, t)) = name.rsplit_once('.') { return format!("{}.{}", self.title(&h.to_lowercase(), h), crate::ui::label(t)) }
        crate::ui::label(name)
    }
    /// The chosen fields of a part. `keep`: which fields `Авто` takes from the ones above.
    fn picks(&self, sel: &Value, above: &[&Value], keep: &dyn Fn(&str) -> bool, folder: &str) -> Vec<Pick> {
        let mut out: Vec<Pick> = vec![];
        for x in part_of(sel).map(Part::list).unwrap_or_default() {
            let Some(x) = part_of(&x).filter(|x| x.used()) else { continue };
            match x.kind {
                "АвтоВыбранноеПолеКомпоновкиДанных" => if let Some((next, more)) = above.split_first() { out.extend(self.picks(next, more, keep, folder).into_iter().filter(|p| keep(&p.low))) },
                "ГруппаВыбранныхПолейКомпоновкиДанных" => { let inner = Part::new("ВыбранныеПоляКомпоновкиДанных"); if let Some(i) = part_of(&inner) { *i.items.borrow_mut() = x.list() } out.extend(self.picks(&inner, above, keep, &x.str("заголовок"))) }
                _ => if let Some(p) = path_of(&x.at("поле")) { let low = p.to_lowercase(); let t = x.str("заголовок"); out.push(Pick { title: if t.is_empty() { self.title(&low, &p) } else { t }, low, folder: folder.into() }) },
            }
        }
        let mut seen = HashSet::new();
        out.retain(|p| seen.insert(p.low.clone()));
        out
    }
    /// Fields of a level and resources. `up`: fields of the groups around.
    fn level(&self, g: &Value, table: Option<&Value>, up: &[String]) -> Res<(Level, Vec<Pick>)> {
        let p = part_of(g).ok_or("Нужна группировка")?;
        let names: Vec<String> = self.group_fields(p)?.into_iter().map(|f| f.0).collect();
        let detail = names.is_empty();
        let mine = |list: &[String], f: &str| list.iter().any(|n| f == n || f.strip_prefix(&**n).is_some_and(|r| r.starts_with('.')));
        let keep = |f: &str| self.is_sum(f) || if detail { !mine(up, f) } else { mine(&names, f) };
        let mut sel = p.at("выбор");
        if part_of(&sel).is_none_or(|s| s.items.borrow().is_empty()) { sel = Part::new("ВыбранныеПоляКомпоновкиДанных"); if let Some(s) = part_of(&sel) { s.items.borrow_mut().push(Part::new("АвтоВыбранноеПолеКомпоновкиДанных")) } }
        let above: Vec<&Value> = table.into_iter().chain([&self.chosen]).collect();
        let (res, mut dims): (Vec<Pick>, Vec<Pick>) = self.picks(&sel, &above, &keep, "").into_iter().partition(|p| self.is_sum(&p.low));
        if dims.is_empty() { dims = names.iter().map(|n| Pick { title: self.title(n, &p.inside("полягруппировки").iter().filter_map(|f| path_of(&part_of(f)?.at("поле"))).find(|f| f.to_lowercase() == *n).unwrap_or_else(|| n.clone())), low: n.clone(), folder: String::new() }).collect() }
        Ok((Level { dims, detail }, res))
    }
    /// Levels of nested groups in the order they stand in the header.
    fn levels(&self, items: &[Value], table: Option<&Value>, up: &mut Vec<String>, out: &mut Vec<Level>, res: &mut Vec<Pick>) -> Res<()> {
        for g in items {
            let Some(p) = part_of(g).filter(|p| p.used()) else { continue };
            // a table inside of a group has columns of its own
            if !p.kind.starts_with("Группировка") { continue }
            let (l, r) = self.level(g, table, up)?;
            out.push(l);
            for r in r { if !res.iter().any(|x| x.low == r.low) { res.push(r) } }
            let n = up.len();
            up.extend(self.group_fields(p)?.into_iter().map(|f| f.0));
            self.levels(&p.inside("структура"), table, up, out, res)?;
            up.truncate(n);
        }
        Ok(())
    }

    // ---- cells

    /// How a field looks in a scope: from the schema, then by the conditions that hold.
    fn look(&self, low: &str, sc: &[Scope], looks: &[Value]) -> Res<Look> {
        let mut l = Look::default();
        if let Some(i) = self.info.get(low) { self.apply(&i.looks, sc, &mut l)? }
        for x in looks.iter().filter_map(part_of).flat_map(Part::list) {
            let Some(x) = part_of(&x).filter(|x| x.used()) else { continue };
            if match x.at(if sc.len() == 1 { "использоватьвобщемитоге" } else { "использоватьвгруппировке" }) { Value::Sys(_, n) => &*n == "НеИспользовать", v => matches!(v, Value::Bool(false)) } { continue }
            let f: Vec<String> = x.inside("поля").iter().filter_map(|f| path_of(&part_of(f).filter(|f| f.used())?.at("поле"))).map(|f| f.to_lowercase()).collect();
            if !f.is_empty() && !f.iter().any(|f| f == low) { continue }
            if self.passes(&x.at("отбор"), sc)? { self.apply(&x.at("оформление"), sc, &mut l)? }
        }
        Ok(l)
    }
    fn apply(&self, a: &Value, sc: &[Scope], l: &mut Look) -> Res<()> {
        for x in part_of(a).map(Part::list).unwrap_or_default() {
            let Some(x) = part_of(&x).filter(|x| x.used()) else { continue };
            let v = x.at("значение");
            let n = || num(&v).ok().and_then(|n| rust_decimal::prelude::ToPrimitive::to_f32(&n)).unwrap_or(0.0);
            let color = || if let Value::Sys(k, c) = &v { if &**k == "Цвет" { crate::sheet::color(&self.i.cfg, c) } else { None } } else { None };
            match x.str("параметр").to_lowercase().as_str() {
                "формат" | "format" => l.format = self.i.text(&v)?,
                "текст" | "text" => l.text = Some(match path_of(&v) { Some(p) => self.show(&self.field(&p.to_lowercase(), sc, None)?)?, None => self.i.text(&v)? }),
                "цветтекста" | "textcolor" => l.fore = color(), "цветфона" | "backcolor" => l.back = color(),
                "шрифт" | "font" => l.font = if let Value::Sys(_, f) = &v { crate::sheet::font_of(f) } else { None },
                "горизонтальноеположение" | "horizontalalign" => l.across = match v.text().as_str() { "Лево" => Some(Align::Left), "Центр" => Some(Align::Center), "Право" => Some(Align::Right), "ПоШирине" => Some(Align::Justify), _ => None },
                "минимальнаяширина" | "minimumwidth" => l.min = n(), "максимальнаяширина" | "maximumwidth" => l.max = n(),
                "выделятьотрицательные" | "marknegatives" => l.red = matches!(v, Value::Bool(true)),
                _ => {}
            }
        }
        Ok(())
    }
    /// A cell with a value of a field.
    fn cell(&self, low: &str, v: Value, sc: &[Scope], looks: &[Value], indent: u8, bold: bool, back: Option<[u8; 3]>) -> Res<(Cell, Look)> {
        let l = self.look(low, sc, looks)?;
        let text = match (&l.text, &v) {
            (Some(t), _) => t.clone(),
            (_, Value::Null | Value::Undefined) => String::new(),
            _ if self.info.get(low).is_some_and(|i| i.show.is_some()) => { let q = self.info[low].show.as_ref().ok_or("нет выражения")?; self.show(&self.ev(q, sc, None)?)? }
            _ if !l.format.is_empty() => self.i.text(&self.i.format(&v, &l.format)?)?,
            (_, Value::Num(n)) => value::num_text(if n.scale() > 2 && !self.cols.contains_key(low) { n.round_dp(2).normalize() } else { *n }, self.cols.get(low).and_then(|c| self.raw.cols[*c].1.num), "\u{a0}", ","),
            _ => self.show(&v)?,
        };
        let number = matches!(v, Value::Num(_));
        let mut font = l.font.clone().unwrap_or(Font { size: 9.0, ..Default::default() });
        font.bold |= bold;
        let fore = l.fore.or_else(|| (l.red && matches!(&v, Value::Num(n) if n.is_sign_negative() && !n.is_zero())).then_some([200, 0, 0]));
        let style = Style { font: Some(font), border: [Some(1); 4], across: Some(l.across.unwrap_or(if number { Align::Right } else { Align::Left })), down: Some(Align::Middle), back: l.back.or(back), fore, wrap: true, indent, ..Default::default() };
        let details = matches!(v, Value::Ref(..)).then(|| v.clone());
        Ok((Cell { text, style: self.styled(style), value: Some(v), details, ..Default::default() }, l))
    }

    // ---- output

    /// The cells of a report have a few looks between them: each is kept once.
    fn styled(&self, s: Style) -> Rc<Style> {
        let mut all = self.styles.borrow_mut();
        if let Some(k) = all.iter().position(|x| **x == s) { if k > 0 { all.swap(k, k - 1); return all[k - 1].clone() } return all[0].clone() }
        let s = Rc::new(s);
        if all.len() < 32 { all.push(s.clone()) }
        s
    }
    /// The document and how many rows stay at the top when it is scrolled.
    fn report(&self, s: &Part, set: &Part) -> Res<(Data, usize)> {
        let mut d = Data::default();
        let line = |d: &mut Data, t: String, size: f32, bold: bool| { let mut r = Row::default(); r.cells.insert(0, Cell { text: t, style: Rc::new(Style { font: Some(Font { size, bold, ..Default::default() }), ..Default::default() }), ..Default::default() }); d.rows.push(r) };
        let title = self.output(set, "заголовок").map_or(Ok(String::new()), |t| self.i.text(&t))?;
        let mode = |low: &str| self.output(set, low).map(|v| v.text()).unwrap_or_else(|| "Авто".into());
        if !title.is_empty() && mode("выводитьзаголовок") != "НеВыводить" { line(&mut d, title, 14.0, true) }
        if mode("выводитьпараметрыданных") != "НеВыводить" {
            for (k, t) in self.shown_params(s, set)?.into_iter().enumerate() { line(&mut d, if k == 0 { t!("Параметры: {t}", t) } else { format!("                    {t}") }, 9.0, false) }
        }
        if mode("выводитьотбор") != "НеВыводить" {
            let f: Vec<String> = set.inside("отбор").iter().filter_map(part_of).filter(|f| f.used()).map(|f| self.filter_words(f)).collect::<Res<_>>()?;
            if !f.is_empty() { line(&mut d, t!("Отбор: {t}", t = f.join(t!(" И "))), 9.0, false) }
        }
        if !d.rows.is_empty() { d.rows.push(Row::default()) }
        let all = [Scope { rows: Rc::new((0..self.raw.rows.len()).collect()), key: Some(Default::default()), ..Default::default() }];
        let items: Vec<Value> = set.inside("структура").into_iter().filter(|i| part_of(i).is_some_and(|p| p.used() && !(p.kind == "ГруппировкаКомпоновкиДанных" && part_of(&self.chosen).is_some_and(|c| !c.items.borrow().is_empty()) && ["полягруппировки", "выбор", "структура"].iter().all(|n| p.inside(n).is_empty())))).collect(); // rows with no field chosen show nothing
        let mut fixed = 0;
        for (k, i) in items.iter().enumerate() {
            if k > 0 { d.rows.push(Row::default()) }
            let heads = self.element(set, i, &all, &self.looks, &mut d)?;
            if items.len() == 1 { fixed = heads }
        }
        Ok((d, fixed))
    }
    /// A group, a table or a chart with a header of its own.
    fn element(&self, set: &Part, i: &Value, sc: &[Scope], looks: &[Value], d: &mut Data) -> Res<usize> {
        let p = part_of(i).ok_or("Нужен элемент структуры")?;
        let mut own = looks.to_vec();
        own.push(p.at("условноеоформление"));
        match p.kind {
            "ТаблицаКомпоновкиДанных" => self.cross(set, p, &p.inside("строки"), &p.inside("колонки"), sc, &own, d),
            "ДиаграммаКомпоновкиДанных" => {
                let (points, series) = (p.inside("точки"), p.inside("серии"));
                if let Some(c) = self.chart(p, &points, &series, sc, &own)? { d.rows.push(Row { chart: Some(Rc::new(c)), height: Some(0.0), ..Default::default() }) }
                // the same numbers follow as a table: a window shows either of them or both
                self.cross(set, p, &points, &series, sc, &own, d)
            }
            _ => self.cross(set, p, std::slice::from_ref(i), &[], sc, looks, d),
        }
    }
    /// The data of a chart: a point for each last group of its points, a series for each last group of its series and each resource.
    fn chart(&self, p: &Part, points: &[Value], series: &[Value], sc: &[Scope], looks: &[Value]) -> Res<Option<crate::chart::Chart>> {
        let (_, _, res) = self.resources(p, points, series)?;
        if res.is_empty() { return Ok(None) }
        let (mut across, mut lines) = (vec![], vec![]);
        self.ends(points, sc, "", looks, &mut across)?;
        self.ends(series, sc, "", looks, &mut lines)?;
        if across.is_empty() { across.push((sc.to_vec(), String::new())) }
        let none = lines.is_empty();
        if none { lines.push((vec![], String::new())) }
        // a series has only its own part of the key
        let base = sc.last().and_then(|s| s.key.as_ref()).map_or(0, |k| k.len());
        let of = |s: &[Scope]| s.last().and_then(|s| s.key.clone());
        let mut keys: Vec<Chain> = across.iter().map(|x| of(&x.0).map(|k| (*k).clone())).collect::<Option<_>>().unwrap_or_default();
        if !none && lines.iter().any(|l| of(&l.0).is_none()) { keys.clear() }
        let mut out = vec![];
        for (s, name) in &lines {
            let key: Chain = of(s).filter(|_| !keys.is_empty()).map_or(vec![], |k| k[base..].to_vec());
            let mine: HashSet<usize> = s.last().map(|s| s.rows.iter().copied().collect()).unwrap_or_default();
            for (k, r) in res.iter().enumerate() {
                let mut values = vec![];
                for (at, _) in &across {
                    let mut at = at.clone();
                    if let Some(s) = s.last() { let rows = at.last().map_or(vec![], |x| x.rows.iter().copied().filter(|r| mine.contains(r)).collect()); at.push(Scope { rows: Rc::new(rows), over: Some(s.rows.clone()), ..s.clone() }) }
                    values.push(if at.last().is_some_and(|s| s.rows.is_empty()) { None } else if let Value::Num(n) = self.total(&r.low, &at)? { Some(n) } else { None });
                }
                out.push(crate::chart::Series { name: if none { r.title.clone() } else if res.len() == 1 { name.clone() } else { format!("{name}, {}", r.title) }, values, sum: k, own: name.clone(), key: key.clone() });
            }
        }
        let title = if self.output(p, "выводитьзаголовок").is_some_and(|v| v.text() == "НеВыводить") { String::new() } else { match self.output(p, "заголовок") { Some(t) => self.i.text(&t)?, None => res.iter().map(|r| r.title.as_str()).collect::<Vec<_>>().join(", ") } };
        let kind = self.output(p, "типдиаграммы").or_else(|| self.output(p, "charttype")).map(|v| v.text()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Гистограмма".into());
        let mut c = crate::chart::Chart::new(&kind, title, across.into_iter().map(|x| x.1).collect(), out);
        (c.sums, c.time, c.keys) = (res.into_iter().map(|r| r.title).collect(), times(&keys, base), keys);
        Ok(Some(c))
    }
    /// The first groups of a report and the ones right under them, when it is only a chain of groups.
    fn plain(&self, set: &Part) -> Option<(Value, Option<Value>)> {
        let used = |v: Vec<Value>| v.into_iter().filter(|x| part_of(x).is_some_and(Part::used)).collect::<Vec<_>>();
        let (mut at, mut out) = (used(set.inside("структура")), vec![]);
        while !at.is_empty() {
            let [one] = &at[..] else { return None };
            let p = part_of(one).filter(|p| p.kind == "ГруппировкаКомпоновкиДанных")?;
            if !self.group_fields(p).ok()?.is_empty() { out.push(one.clone()) } else if out.is_empty() { return None }
            at = used(p.inside("структура"));
        }
        let mut v = out.into_iter();
        Some((v.next()?, v.next()))
    }
    /// Takes a row of the first or the second groups into the chart, as long as it does not grow too big.
    fn collect_auto(&self, b: &Body, l: &Level, s: &[Scope]) {
        let mut auto = self.auto.borrow_mut();
        let (Some(a), Some(r), Some(g)) = (&mut *auto, b.d.rows.last(), s.last()) else { return };
        let full = (|| {
            let Some(key) = &g.key else { return true };
            let name = (0..l.dims.len()).filter_map(|c| r.cells.get(&c)).map(|c| c.text.as_str()).collect::<Vec<_>>().join(", ");
            let values = (0..b.res.len()).map(|c| if let Some(Value::Num(n)) = r.cells.get(&(b.dims + c)).and_then(|c| c.value.as_ref()) { Some(*n) } else { None }).collect();
            if s.len() == 2 {
                a.points.push((name, key.clone()));
                a.values.push(values);
                return a.points.len() > POINTS
            }
            let Some(p) = a.points.len().checked_sub(1) else { return true };
            let own = key[a.points[p].1.len()..].to_vec();
            let k = match a.at.get(&own) { Some(k) => *k, None => {
                a.at.insert(own.clone(), a.series.len());
                a.series.push(Line { name, value: own[0].1.value(), key: own, rows: vec![], values: BTreeMap::new() });
                a.series.len() - 1
            } };
            a.series[k].rows.extend(g.rows.iter());
            a.series[k].values.insert(p, values);
            a.series.len() > SERIES
        })();
        if full { *auto = None }
    }
    fn auto_chart(&self, set: &Part) -> Option<crate::chart::Chart> {
        let mut a = self.auto.borrow_mut().take()?;
        let second = self.plain(set)?.1;
        if a.points.is_empty() || a.res.is_empty() { return None }
        if let Some(g) = second.as_ref().and_then(part_of) {
            // points have their series in an order of their own: here it is one for all of them
            let names = Rc::new(self.group_fields(g).ok()?.into_iter().map(|f| f.0).collect::<Vec<_>>());
            let mut v: Vec<Inst> = a.series.iter_mut().map(|l| Inst { rows: Rc::new(std::mem::take(&mut l.rows)), value: Some(l.value.clone()), kids: vec![], folder: false }).collect();
            let was: Vec<_> = v.iter().map(|x| x.rows.clone()).collect();
            let all = [Scope { rows: Rc::new((0..self.raw.rows.len()).collect()), ..Default::default() }];
            if self.sort(&mut v, &self.order_by(g, &names), &names, &all).is_ok() {
                let mut old: Vec<Option<Line>> = a.series.into_iter().map(Some).collect();
                a.series = v.iter().filter_map(|x| old[was.iter().position(|w| Rc::ptr_eq(w, &x.rows))?].take()).collect();
            }
        }
        let (n, many) = (a.points.len(), a.res.len() > 1);
        let mut out = vec![];
        for (k, t) in a.res.iter().enumerate().filter(|_| second.is_none()) { out.push(crate::chart::Series { name: t.clone(), values: a.values.iter().map(|v| v[k]).collect(), sum: k, own: String::new(), key: vec![] }) }
        for l in &a.series { for (k, t) in a.res.iter().enumerate() { out.push(crate::chart::Series { name: if many { format!("{}, {t}", l.name) } else { l.name.clone() }, values: (0..n).map(|p| l.values.get(&p).and_then(|v| v[k])).collect(), sum: k, own: l.name.clone(), key: l.key.clone() }) } }
        let (points, keys): (Vec<String>, Vec<Chain>) = a.points.into_iter().map(|p| (p.0, (*p.1).clone())).unzip();
        let time = times(&keys, 0);
        let less = out.iter().flat_map(|s| s.values.iter().flatten()).any(|v| v.is_sign_negative() && !v.is_zero());
        let kind = match time { true if less || a.series.len() > 4 => "ГистограммаСНакоплением", true if n > 6 => "График", true => "Гистограмма", false if a.series.len() > 1 => "ГистограммаСНакоплениемГоризонтальная", false => "ГистограммаГоризонтальная" };
        let mut c = crate::chart::Chart::new(kind, a.res.join(", "), points, out);
        (c.sums, c.keys, c.time) = (a.res, keys, time);
        Some(c)
    }
    /// The last groups of nested ones, with the texts of all that are around them.
    fn ends(&self, items: &[Value], sc: &[Scope], before: &str, looks: &[Value], out: &mut Vec<(Vec<Scope>, String)>) -> Res<()> {
        fn items_of(v: Vec<Inst>) -> Vec<Inst> { v.into_iter().flat_map(|mut x| if x.kids.is_empty() { vec![x] } else { items_of(std::mem::take(&mut x.kids)) }).collect() }
        for g in items {
            let Some(p) = part_of(g).filter(|p| p.used() && p.kind.starts_with("Группировка")) else { continue };
            let (l, _) = self.level(g, None, &[])?;
            let (names, inst) = self.split(p, sc)?;
            let inst = items_of(inst);
            let near = neighbours(&inst);
            let kids: Vec<Value> = p.inside("структура").into_iter().filter(|k| part_of(k).is_some_and(Part::used)).collect();
            for (k, x) in inst.iter().enumerate() {
                let mut s = sc.to_vec();
                s.push(self.scope(p, &names, x, (k + 1, k + 1), &near, k, sc));
                let mut t = vec![];
                if x.folder { t.push(self.show(x.value.as_ref().unwrap_or(&Value::Undefined))?) } else { for q in &l.dims { let v = self.field(&q.low, &s, None)?; t.push(self.cell(&q.low, v, &s, looks, 0, false, None)?.0.text) } }
                let t = if before.is_empty() { t.join(", ") } else { format!("{before}, {}", t.join(", ")) };
                if kids.is_empty() { out.push((s, t)) } else { self.ends(&kids, &s, &t, looks, out)? }
            }
        }
        Ok(())
    }
    /// The key of a group inside of others.
    fn chain(&self, names: &[String], x: &Inst, sc: &[Scope]) -> Option<Rc<Chain>> {
        let up = sc.last()?.key.as_deref().filter(|_| !names.is_empty())?;
        let mut out = Vec::with_capacity(up.len() + names.len());
        out.extend(up.iter().cloned());
        for (k, n) in names.iter().enumerate() {
            let v = if k == 0 { x.value.clone()? } else { self.field(n, sc, x.rows.first().copied()).ok()? };
            let p = Plain::of(&v);
            if p == Plain::None && !matches!(v, Value::Null | Value::Undefined) { return None }
            out.push((n.clone(), p));
        }
        Some(Rc::new(out))
    }
    /// The scope of one group among the others. `sc`: the ones around it.
    #[allow(clippy::too_many_arguments)]
    fn scope(&self, g: &Part, names: &Rc<Vec<String>>, x: &Inst, at: (usize, usize), near: &Rc<Vec<Rc<Vec<usize>>>>, k: usize, sc: &[Scope]) -> Scope {
        Scope { key: self.chain(names, x, sc), fields: names.clone(), rows: x.rows.clone(), at, own: x.value.clone().filter(|_| x.rows.is_empty()), near: Some((near.clone(), k)), name: Rc::new(g.str("имя").to_lowercase()), over: None, record: names.is_empty() }
    }
    fn shown_params(&self, s: &Part, set: &Part) -> Res<Vec<String>> {
        let mut out = vec![];
        let given = set.at("параметрыданных");
        for p in s.inside("параметры") {
            let Some(p) = part_of(&p).filter(|p| !p.on("ограничениеиспользования")) else { continue };
            let low = p.str("имя").to_lowercase();
            if part_of(&given).and_then(|g| g.param(&low)).as_ref().and_then(part_of).is_some_and(|g| !g.used()) { continue }
            let v = self.params.get(&low).cloned().unwrap_or(Value::Undefined);
            // a value of the list of the parameter is said by its words there
            let named = if let Value::Obj(o) = p.at("доступныезначения") { if let Obj::Array(a) = &*o { a.borrow().iter().find_map(|x| if let Value::Obj(x) = x { if let Obj::KeyValue(k, t) = &**x { return (k.eq(&v) && !t.text().is_empty()).then(|| t.text().to_string()) } None } else { None }) } else { None } } else { None };
            let t = match named { Some(t) => t, None => self.value_words(&v)? };
            if t.is_empty() || empty(&v) { continue }
            let title = p.str("заголовок");
            out.push(format!("{}: {t}", if title.is_empty() { crate::ui::label(&p.str("имя")) } else { title }));
        }
        Ok(out)
    }
    fn value_words(&self, v: &Value) -> Res<String> {
        if let Some(p) = part_of(v) {
            if p.kind == "СтандартныйПериод" { let (a, b) = (self.i.get(v, "датаначала")?, self.i.get(v, "датаокончания")?); let t = |v: &Value| match v { Value::Date(0) => "...".into(), Value::Date(d) => value::date_text(*d, "dd.MM.yyyy"), _ => String::new() }; return Ok(if empty(&a) && empty(&b) { String::new() } else { format!("{} - {}", t(&a), t(&b)) }) }
            if p.kind == "СтандартнаяДатаНачала" { return self.show(&self.i.get(v, "дата")?) }
        }
        if let Value::Obj(o) = v { match &**o { Obj::Moment(d, r) => return Ok(self.show(&Value::Date(*d))? + &if empty(r) { String::new() } else { format!("; {}", self.show(r)?) }), Obj::Bound(v, _) => return self.value_words(v), _ => {} } }
        match elements(v) { Some(l) => Ok(l.iter().map(|v| self.show(v)).collect::<Res<Vec<_>>>()?.join("; ")), None => self.show(v) }
    }
    fn filter_words(&self, f: &Part) -> Res<String> {
        let own = f.str("представление");
        if !own.is_empty() { return Ok(own) }
        if f.kind != "ЭлементОтбораКомпоновкиДанных" { let v: Vec<String> = f.list().iter().filter_map(part_of).filter(|f| f.used()).map(|f| self.filter_words(f)).collect::<Res<_>>()?; return Ok(format!("({})", v.join(match f.str("типгруппы").as_str() { "ГруппаИли" => " ИЛИ ", _ => " И " }))) }
        let side = |v: Value| match path_of(&v) { Some(p) => Ok(self.title(&p.to_lowercase(), &p)), None => self.value_words(&v).map(|t| format!("\"{t}\"")) };
        let how = f.str("видсравнения");
        Ok(format!("{} {}{}", side(f.at("левоезначение"))?, crate::ui::label(&how), if how.ends_with("аполнено") { String::new() } else { format!(" {}", side(f.at("правоезначение"))?) }))
    }
    /// Levels of groups, the chosen fields of a table or a chart itself, and the resources it shows.
    fn resources(&self, part: &Part, down: &[Value], over: &[Value]) -> Res<(Vec<Level>, Option<Value>, Vec<Pick>)> {
        let table = (part.kind != "ГруппировкаКомпоновкиДанных").then(|| part.at("выбор")).filter(|s| part_of(s).is_some_and(|s| !s.items.borrow().is_empty()));
        let (mut levels, mut res) = (vec![], vec![]);
        self.levels(down, table.as_ref(), &mut vec![], &mut levels, &mut res)?;
        self.levels(over, table.as_ref(), &mut vec![], &mut vec![], &mut res)?;
        if let Some(t) = &table { for p in self.picks(t, &[&self.chosen], &|f| self.is_sum(f), "") { if self.is_sum(&p.low) && !res.iter().any(|r| r.low == p.low) { res.push(p) } } }
        // the order of resources is that of the chosen fields
        let first = self.picks(table.as_ref().unwrap_or(&self.chosen), &[&self.chosen], &|_| true, "");
        res.sort_by_key(|r| first.iter().position(|p| p.low == r.low).unwrap_or(usize::MAX));
        for r in &mut res { if r.folder.is_empty() { if let Some(p) = first.iter().find(|p| p.low == r.low) { r.folder = p.folder.clone() } } }
        Ok((levels, table, res))
    }
    /// Groups down and, in a cross table, across. Gives the number of the last row of the header.
    #[allow(clippy::too_many_arguments)]
    fn cross(&self, set: &Part, part: &Part, down: &[Value], over: &[Value], sc: &[Scope], looks: &[Value], d: &mut Data) -> Res<usize> {
        let (levels, table, res) = self.resources(part, down, over)?;
        let place = |low: &str| self.output(part, low).or_else(|| self.output(set, low)).map(|v| v.text()).unwrap_or_else(|| "Авто".into());
        let mut cols: Vec<Across> = vec![];
        if over.is_empty() { cols.extend((0..res.len()).map(|res| Across { scope: None, heads: vec![], res })) } else {
            self.columns(over, sc, &[], res.len(), &mut cols)?;
            if place("горизонтальноерасположениеобщихитогов") != "Нет" { cols.extend((0..res.len()).map(|res| Across { scope: None, heads: vec![t!("Итого").into()], res })) }
        }
        let dims = levels.iter().map(|l| l.dims.len()).max().unwrap_or(0).max(!down.is_empty() as usize).max(1);
        // the header: names of fields at the left, groups across, names of resources
        let folders = over.is_empty() && res.iter().any(|r| !r.folder.is_empty());
        let deep = cols.iter().map(|c| c.heads.len()).max().unwrap_or(0) + (over.is_empty() || res.len() > 1) as usize + folders as usize;
        let high = levels.len().max(deep).max(1);
        let top = d.rows.len();
        let mut wide: Vec<f32> = vec![0.0; dims + cols.len()];
        for _ in 0..high { d.rows.push(Row::default()) }
        let head = |t: &str| Cell { text: t.into(), style: Rc::new(Style { font: Some(Font { size: 9.0, bold: true, ..Default::default() }), border: [Some(1); 4], across: Some(Align::Center), down: Some(Align::Middle), back: Some(HEAD), wrap: true, ..Default::default() }), ..Default::default() };
        let put = |d: &mut Data, r: usize, c: usize, w: usize, h: usize, t: &str| { for y in r..=r + h { for x in c..=c + w { d.rows[y].cells.insert(x, head("")); } } let mut x = head(t); x.span = (w, h); d.rows[r].cells.insert(c, x); };
        // under a joined cell there are none of its own
        fn joined(d: &mut Data, r: usize, c: usize, w: usize, h: usize) { for y in r..=r + h { for x in c..=c + w { if (y, x) != (r, c) { d.rows[y].cells.remove(&x); } } } }
        for (k, l) in levels.iter().enumerate() {
            let h = if k + 1 == levels.len() { high - levels.len() } else { 0 };
            for (c, p) in l.dims.iter().enumerate() { let w = if c + 1 == l.dims.len() { dims - 1 - c } else { 0 }; put(d, top + k, c, w, h, &p.title); joined(d, top + k, c, w, h); wide[c] = wide[c].max(words(&p.title)).max(unbroken(&p.title)) }
            if l.dims.is_empty() { put(d, top + k, 0, dims - 1, h, ""); joined(d, top + k, 0, dims - 1, h) }
        }
        if levels.is_empty() { put(d, top, 0, dims - 1, high - 1, ""); joined(d, top, 0, dims - 1, high - 1) }
        let named = over.is_empty() || res.len() > 1;
        for (c, x) in cols.iter().enumerate() {
            let n = x.heads.len();
            let last = high - named as usize;
            for (r, t) in x.heads.iter().enumerate() {
                // the same groups above are one cell
                let same = |o: &Across| o.heads.len() > r && o.heads[..=r] == x.heads[..=r] && match (&o.scope, &x.scope) { (None, None) => true, (Some(_), Some(_)) => true, _ => false };
                if c > 0 && same(&cols[c - 1]) { continue }
                let w = cols[c..].iter().take_while(|o| same(o)).count() - 1;
                let h = if r + 1 == n { last - 1 - r } else { 0 };
                put(d, top + r, dims + c, w, h, t);
                joined(d, top + r, dims + c, w, h);
            }
            let p = &res[x.res];
            if named {
                let from = if n > 0 { last } else if folders && !p.folder.is_empty() {
                    if c == 0 || res[cols[c - 1].res].folder != p.folder { let w = cols[c..].iter().take_while(|o| res[o.res].folder == p.folder).count() - 1; put(d, top, dims + c, w, 0, &p.folder); joined(d, top, dims + c, w, 0) }
                    1
                } else { 0 };
                put(d, top + from, dims + c, 0, high - 1 - from, &p.title);
                joined(d, top + from, dims + c, 0, high - 1 - from);
            }
            wide[dims + c] = if named { words(&p.title).min(16.0).max(unbroken(&p.title)) } else { 6.0 };
        }
        let base = sc.last().and_then(|s| s.key.as_ref()).map_or(0, |k| k.len());
        if let Some(a) = &mut *self.auto.borrow_mut() { a.res = res.iter().map(|r| r.title.clone()).collect() }
        let mut body = Body { set, d, base, dims, cols: &cols, res: &res, wide: &mut wide, no: 0, looks: looks.to_vec() };
        let totals = part.kind != "ГруппировкаКомпоновкиДанных" || !res.is_empty();
        let at = { let v = place("вертикальноерасположениеобщихитогов"); if v == "Авто" { place("расположениеобщихитогов") } else { v } };
        let total = totals && !res.is_empty() && at != "Нет";
        if total && matches!(at.as_str(), "Начало" | "НачалоИКонец") { self.line(&mut body, None, sc, 0, true, None)? }
        self.down(&mut body, down, table.as_ref(), sc, 0, &mut vec![])?;
        if total && at != "Начало" { self.line(&mut body, None, sc, 0, true, None)? }
        // the widths are of the text, from 6 to 45 characters
        let cols = Rc::new(wide.iter().map(|w| (w.clamp(6.0, 45.0) + 2.0) * 8.0).collect::<Vec<_>>());
        for r in &mut d.rows[top..] { if r.cols.is_empty() { r.cols = cols.clone() } }
        Ok(top + high)
    }
    /// Columns of a cross table: the groups with their nested ones, a total after them.
    fn columns(&self, items: &[Value], sc: &[Scope], heads: &[String], res: usize, out: &mut Vec<Across>) -> Res<()> {
        for g in items {
            let Some(p) = part_of(g).filter(|p| p.used()) else { continue };
            let (l, _) = self.level(g, None, &[])?;
            let (names, inst) = self.split(p, sc)?;
            let kids: Vec<Value> = p.inside("структура").into_iter().filter(|k| part_of(k).is_some_and(Part::used)).collect();
            let near = neighbours(&inst);
            for (k, x) in inst.iter().enumerate() {
                let mut s = sc.to_vec();
                s.push(self.scope(p, &names, x, (k + 1, k + 1), &near, k, sc));
                let mut t = vec![];
                for q in &l.dims { let v = self.field(&q.low, &s, None)?; t.push(self.cell(&q.low, v, &s, &self.looks, 0, false, None)?.0.text) }
                let mut h = heads.to_vec();
                h.push(t.join(", "));
                if !kids.is_empty() { self.columns(&kids, &s, &h, res, out)?; h.push(t!("Итого").into()) }
                out.extend((0..res).map(|res| Across { scope: s.last().cloned(), heads: h.clone(), res }));
            }
        }
        Ok(())
    }
    /// One row: of a group, or the total of the report when there is no level.
    fn line(&self, b: &mut Body, level: Option<&Level>, sc: &[Scope], depth: u8, strong: bool, key: Option<&Rc<Chain>>) -> Res<()> {
        let mut r = Row { level: level.is_some().then_some(depth), ..Default::default() };
        let back = strong.then_some(GROUP);
        let blank = |back| Cell { style: Rc::new(Style { font: Some(Font { size: 9.0, bold: strong, ..Default::default() }), border: [Some(1); 4], back, down: Some(Align::Middle), ..Default::default() }), ..Default::default() };
        let picks = level.map_or(&[][..], |l| &l.dims[..]);
        for (c, p) in picks.iter().enumerate() {
            let v = self.field(&p.low, sc, None)?;
            let (mut x, l) = self.cell(&p.low, v, sc, &b.looks, if c == 0 { depth } else { 0 }, strong, back)?;
            if c + 1 == picks.len() { x.span.0 = b.dims - 1 - c } else { b.wide[c] = b.wide[c].max(words(&x.text) + if c == 0 { depth as f32 * 1.5 } else { 0.0 }) }
            if x.span.0 == 0 { b.wide[c] = b.wide[c].max(words(&x.text) + if c == 0 { depth as f32 * 1.5 } else { 0.0 }) }
            fit(&mut b.wide[c], &l);
            x.key = key.cloned();
            r.cells.insert(c, x);
        }
        if picks.is_empty() { let mut x = blank(back); if level.is_none() { x.text = t!("Итого").into() } x.span.0 = b.dims - 1; x.key = key.cloned(); r.cells.insert(0, x); }
        // the resources of one column have one key
        let mut last: Option<(*const Chain, Rc<Chain>)> = None;
        for (c, a) in b.cols.iter().enumerate() {
            let low = &b.res[a.res].low;
            let own;
            let s = match &a.scope {
                None => sc,
                Some(over) => {
                    let mine = self.members.borrow_mut().entry(Rc::as_ptr(&over.rows) as usize).or_insert_with(|| (over.rows.clone(), Rc::new(over.rows.iter().copied().collect()))).1.clone();
                    let mut s = sc.to_vec();
                    s.push(Scope { rows: Rc::new(sc.last().map_or(vec![], |x| x.rows.iter().copied().filter(|r| mine.contains(r)).collect())), own: None, over: Some(over.rows.clone()), ..over.clone() });
                    own = s;
                    &own[..]
                }
            };
            let v = if s.last().is_some_and(|s| s.rows.is_empty()) { Value::Null } else { self.total(low, s)? };
            let none = s.last().is_none_or(|s| s.rows.is_empty());
            let (mut x, l) = self.cell(low, v, s, &b.looks, 0, strong, back)?;
            x.key = match (key, &a.scope) {
                (Some(k), Some(over)) => match &over.key {
                    // where there is no number, nothing is behind it
                    Some(o) if !none => { let at = Rc::as_ptr(o); if last.as_ref().is_none_or(|l| l.0 != at) { last = Some((at, Rc::new(k.iter().chain(&o[b.base.min(o.len())..]).cloned().collect()))) } last.as_ref().map(|l| l.1.clone()) }
                    _ => None,
                },
                (k, _) => k.cloned(),
            };
            let w = &mut b.wide[b.dims + c];
            *w = w.max(words(&x.text));
            fit(w, &l);
            r.cells.insert(b.dims + c, x);
        }
        b.d.rows.push(r);
        Ok(())
    }
    fn down(&self, b: &mut Body, items: &[Value], table: Option<&Value>, sc: &[Scope], depth: u8, up: &mut Vec<String>) -> Res<()> {
        for g in items {
            let Some(p) = part_of(g).filter(|p| p.used()) else { continue };
            if !p.kind.starts_with("Группировка") { let looks = b.looks.clone(); self.element(b.set, g, sc, &looks, b.d)?; continue }
            let (l, _) = self.level(g, table, up)?;
            let (names, inst) = self.split(p, sc)?;
            let n = b.looks.len();
            b.looks.push(p.at("условноеоформление"));
            up.extend(names.iter().cloned());
            self.instances(b, &l, p, &names, inst, table, sc, depth, up)?;
            up.truncate(up.len() - names.len());
            b.looks.truncate(n);
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn instances(&self, b: &mut Body, l: &Level, p: &Part, names: &Rc<Vec<String>>, inst: Vec<Inst>, table: Option<&Value>, sc: &[Scope], depth: u8, up: &mut Vec<String>) -> Res<()> {
        let kids = p.inside("структура");
        let near = neighbours(&inst);
        let mut s = sc.to_vec();
        for (k, x) in inst.into_iter().enumerate() {
            b.no += 1;
            s.truncate(sc.len());
            s.push(self.scope(p, names, &x, (b.no, k + 1), &near, k, sc));
            if x.folder {
                // a folder is not in the rows: its text stands in the first cell
                self.line(b, None, &s, depth, true, s.last().and_then(|s| s.key.as_ref()))?;
                if let (Some(r), Some(v)) = (b.d.rows.last_mut(), &x.value) { r.level = Some(depth); if let Some(c) = r.cells.get_mut(&0) { c.text = self.show(v)?; let mut st = (*c.style).clone(); st.indent = depth; c.style = Rc::new(st); c.details = Some(v.clone()); b.wide[0] = b.wide[0].max(words(&c.text) + depth as f32 * 1.5) } }
                self.instances(b, l, p, names, x.kids, table, sc, depth + 1, up)?;
                continue;
            }
            let strong = !l.detail && kids.iter().any(|k| part_of(k).is_some_and(Part::used));
            self.line(b, Some(l), &s, depth, strong, s.last().and_then(|s| s.key.as_ref()))?;
            if s.len() < 4 && !names.is_empty() { self.collect_auto(b, l, &s) }
            self.down(b, &kids, table, &s, depth + 1, up)?;
        }
        Ok(())
    }
    /// The rows of all groups in a value table: a column for each field.
    /// `t`: the columns and all the rows there are; `to`: the table, or `Строки` of a tree, where a group of settings is a row with its inner groups under it.
    fn table_of_values(&self, set: &Part, t: &crate::objects::Table, to: &Rc<Obj>) -> Res<()> {
        let items = set.inside("структура");
        let (mut levels, mut res) = (vec![], vec![]);
        self.levels(&items, None, &mut vec![], &mut levels, &mut res)?;
        let mut lows: Vec<String> = vec![];
        for p in levels.iter().flat_map(|l| &l.dims).chain(&res) { if !lows.contains(&p.low) { lows.push(p.low.clone()) } }
        let mut need = BTreeMap::new();
        for n in set.props.borrow().iter() { fields_in(&n.value, &mut need) }
        let column = |l: &str| need.get(l).map_or(l, |n| n.as_str()).replace('.', "");
        for l in &lows { let s = Sym::new(&column(l)); if t.col(&s.low).is_none() { t.cols.borrow_mut().push(Col { name: s.name, low: s.low, ty: Ty { any: true, ..Default::default() } }); for r in t.rows.borrow().iter() { match &**r { Obj::Row(h, r) => r.change(h).push(Value::Undefined), Obj::Leaf(l) => l.cells.change(&l.cols).push(Value::Undefined), _ => {} } } } }
        let all = Scope { fields: Default::default(), rows: Rc::new((0..self.raw.rows.len()).collect()), at: (0, 0), ..Default::default() };
        self.collect(&items, &[all], &lows, &column, to, &mut vec![])
    }
    fn collect(&self, items: &[Value], sc: &[Scope], lows: &[String], column: &dyn Fn(&str) -> String, to: &Rc<Obj>, up: &mut Vec<String>) -> Res<()> {
        let t = match &**to { Obj::Table(t) => t, Obj::Branch(b) => &b.rows, _ => return Ok(()) };
        for g in items {
            let Some(p) = part_of(g).filter(|p| p.used() && p.kind.starts_with("Группировка")) else { continue };
            let (l, _) = self.level(g, None, up)?;
            let (names, inst) = self.split(p, sc)?;
            up.extend(names.iter().cloned());
            let near = neighbours(&inst);
            for (k, x) in inst.iter().enumerate() {
                let mut s = sc.to_vec();
                s.push(self.scope(p, &names, x, (k + 1, k + 1), &near, k, sc));
                let mut row = vec![Value::Undefined; t.cols.borrow().len()];
                for low in lows { if self.is_sum(low) || l.dims.iter().any(|d| d.low == *low) || up.contains(low) { let v = self.field(low, &s, None)?; if let Some(c) = t.col(&column(low).to_lowercase()) { row[c] = v } } }
                let under = match &**to { Obj::Branch(b) => match &*b.add(row) { Obj::Leaf(l) => l.rows.clone(), _ => to.clone() }, _ => { t.push(row); to.clone() } };
                self.collect(&p.inside("структура"), &s, lows, column, &under, up)?;
            }
            up.truncate(up.len() - names.len());
        }
        Ok(())
    }
}
struct Body<'a> { set: &'a Part, d: &'a mut Data, /** How long the key of what is around is. */ base: usize, dims: usize, cols: &'a [Across], res: &'a [Pick], wide: &'a mut Vec<f32>, no: usize, looks: Vec<Value> }
/// Points of a chart are dates that go one after another.
fn times(keys: &[Chain], base: usize) -> bool { !keys.is_empty() && keys.iter().all(|k| k.len() == base + 1 && matches!(k[base].1, Plain::Date(_))) }
fn neighbours(v: &[Inst]) -> Rc<Vec<Rc<Vec<usize>>>> { Rc::new(v.iter().map(|x| x.rows.clone()).collect()) }
/// `Выручка.ПроцентВГруппе`: the resource, and whether its share is that in the whole report.
fn share(low: &str) -> Option<(&str, bool)> {
    let (f, w) = low.rsplit_once('.')?;
    match w { "процентвгруппе" | "percentingroup" => Some((f, false)), "процентобщий" | "percentoverall" => Some((f, true)), _ => None }
}
/// The groups are made by this field, or by the one it is an attribute of.
fn grouped(low: &str, sc: &[Scope]) -> bool { sc.iter().any(|s| s.fields.iter().any(|f| f == low || low.strip_prefix(&**f).is_some_and(|r| r.starts_with('.')))) }
/// The longest line of a text, in characters.
fn words(t: &str) -> f32 { t.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 }
/// How many characters wide a column is where the longest word of its heading is not broken.
fn unbroken(title: &str) -> f32 {
    let font = 9.0 * 4.0 / 3.0;
    let word = title.split_whitespace().map(|word| crate::face::face(true).width(word)).fold(0.0, f32::max);
    (word * font + 2.0 * crate::pages::PAD + 1.0) / (8.0 * crate::pages::X) - 2.0
}
fn fit(w: &mut f32, l: &Look) { if l.min > 0.0 { *w = w.max(l.min) } if l.max > 0.0 { *w = w.min(l.max) } }
/// Joins the rows of a second set to those of the first one, as a left join does.
/// Rows of sets that are not linked, one set after another.
fn under(parts: Vec<Raw>) -> Raw {
    let mut out = Raw { cols: vec![(FROM.into(), Ty::default())], rows: vec![] };
    for p in &parts { for c in &p.cols { if !out.cols.iter().any(|x| x.0 == c.0) { out.cols.push(c.clone()) } } }
    for (n, p) in parts.into_iter().enumerate() {
        let to: Vec<usize> = p.cols.iter().map(|c| out.cols.iter().position(|x| x.0 == c.0).unwrap_or(0)).collect();
        for r in p.rows { let mut x = vec![Value::Null; out.cols.len()]; x[0] = Value::int(n as i64); for (v, k) in r.into_iter().zip(&to) { x[*k] = v } out.rows.push(x) }
    }
    out
}
fn join(a: Raw, b: Raw, on: &[(String, String)], more: &[usize]) -> Res<Raw> {
    let place = |r: &Raw, n: &str| r.cols.iter().position(|c| c.0 == n).ok_or_else(|| format!("Связь наборов данных: поле «{n}» не найдено"));
    let left: Vec<usize> = on.iter().map(|o| place(&a, &o.0)).collect::<Result<_, _>>()?;
    let right: Vec<usize> = on.iter().map(|o| place(&b, &o.1)).collect::<Result<_, _>>()?;
    let mut at: HashMap<Vec<Key>, Vec<usize>> = HashMap::default();
    for (i, r) in b.rows.iter().enumerate() { at.entry(right.iter().map(|c| Key::of(&r[*c])).collect()).or_default().push(i) }
    let mut rows = vec![];
    for r in a.rows {
        let k: Vec<Key> = left.iter().map(|c| Key::of(&r[*c])).collect();
        match at.get(&k) {
            Some(v) => for i in v { let mut x = r.clone(); x.extend(more.iter().map(|c| b.rows[*i][*c].clone())); rows.push(x) },
            None => { let mut x = r; x.extend(more.iter().map(|_| Value::Null)); rows.push(x) }
        }
    }
    let mut cols = a.cols;
    cols.extend(more.iter().map(|c| b.cols[*c].clone()));
    Ok(Raw { cols, rows })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn text(t: &str, params: &[&str], need: &[&str], cond: &[(&str, &str)]) -> String {
        let p = params.iter().map(|s| s.to_string()).collect();
        let n = need.iter().map(|s| (s.to_string(), s.to_string())).collect();
        expand(t, &mut Given { params: &p, need: &n, cond: &mut |name, e| Ok(cond.iter().filter(|c| c.0 == name).map(|c| format!("{e} {}", c.1)).collect()) }).unwrap().join(";").split_whitespace().collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn extensions_of_a_query() {
        let q = "ВЫБРАТЬ О.Товар КАК Товар {ВЫБРАТЬ Товар.*, О.Склад.* КАК Склад} ИЗ РН.Остатки({(&Дата)}, {(Товар).* КАК Товар}) КАК О ГДЕ О.Х = 1 ИЛИ О.У = 2 {ГДЕ О.Склад.* КАК Склад}";
        assert_eq!(text(q, &[], &["товар"], &[]), "ВЫБРАТЬ О.Товар КАК Товар ИЗ РН.Остатки(, ) КАК О ГДЕ О.Х = 1 ИЛИ О.У = 2");
        assert_eq!(text(q, &["дата"], &["склад.код"], &[("склад", "= &С"), ("товар", "= &Т")]), "ВЫБРАТЬ О.Товар КАК Товар , О.Склад КАК Склад ИЗ РН.Остатки((&Дата), (Товар) = &Т) КАК О ГДЕ ( О.Х = 1 ИЛИ О.У = 2 ) И О.Склад = &С");
        assert_eq!(text("ВЫБРАТЬ Б.А ИЗ (ВЫБРАТЬ 1 ИЗ В {ГДЕ В.К} ГДЕ В.Х ИЛИ В.У) КАК Б ГДЕ Б.А = 1 СГРУППИРОВАТЬ ПО Б.А {ГДЕ Б.К, НЕ Б.Л ЕСТЬ NULL КАК Л}", &[], &[], &[("к", "> 0"), ("л", "= ИСТИНА")]), "ВЫБРАТЬ Б.А ИЗ (ВЫБРАТЬ 1 ИЗ В ГДЕ ( В.Х ИЛИ В.У) И В.К > 0 ) КАК Б ГДЕ ( Б.А = 1 ) И Б.К > 0 И (НЕ Б.Л ЕСТЬ NULL) = ИСТИНА СГРУППИРОВАТЬ ПО Б.А");
        assert_eq!(text("ВЫБРАТЬ 1 ИЗ Р.О(, С = &С {(Т, Х) В (ВЫБРАТЬ 1 ГДЕ &И)}) КАК О", &["и"], &[], &[]), "ВЫБРАТЬ 1 ИЗ Р.О(, ( С = &С ) И (Т, Х) В (ВЫБРАТЬ 1 ГДЕ &И)) КАК О");
        let q = "ВЫБРАТЬ 1 КАК А ИЗ Б КАК Б {ЛЕВОЕ СОЕДИНЕНИЕ В КАК В ПО ИСТИНА} {ГДЕ Б.К, В.Л}; // конец\nУНИЧТОЖИТЬ Б";
        assert_eq!(text(q, &[], &[], &[("к", "> 0")]), "ВЫБРАТЬ 1 КАК А ИЗ Б КАК Б ГДЕ Б.К > 0 ; УНИЧТОЖИТЬ Б");
        assert_eq!(text(q, &[], &[], &[("л", "> 0")]), "ВЫБРАТЬ 1 КАК А ИЗ Б КАК Б ЛЕВОЕ СОЕДИНЕНИЕ В КАК В ПО ИСТИНА ГДЕ В.Л > 0 ; УНИЧТОЖИТЬ Б");
    }
}
