//! What a person sets in «Настроить список…»: the filter, the order, the groups and the colours of a list. Lists of the window and
//! dynamic lists of forms have the same words for it; each keeps its part of the filter where the strip above the rows has it, so
//! that a condition lives in one place only.
use super::shared::said_value;
use super::*;
use crate::dcs::{Part, part_of, sys};
use crate::meta::Ty;
use crate::report::Span;

/// «в периоде»: a kind of comparison of our own, its value is a [`Span`].
pub const IN_SPAN: &str = "ВПериоде";
pub const SAME: &str = "Равно";
/// Kinds of comparison in the order of the menu. Their words are here, too: the first ten are those of reports.
const MORE: [(&str, &str); 5] = [("ВСписке", words!("в списке")), ("НеВСписке", words!("не в списке")), ("НеСодержит", words!("не содержит")), ("НачинаетсяС", words!("начинается с")), (IN_SPAN, words!("в периоде"))];
pub fn how_text(how: &str) -> &str { MORE.iter().find(|h| h.0 == how).map_or_else(|| crate::report::how_text(how), |h| crate::tr::tr(h.1)) }
/// Whether a comparison is with several values.
pub fn of_many(how: &str) -> bool { matches!(how, "ВСписке" | "НеВСписке") }

/// One condition. A path goes through references: `Контрагент.Регион`.
#[derive(Clone, Debug)]
pub struct Cond { pub on: bool, pub path: String, pub how: String, pub value: Value, pub span: Option<Span> }
impl PartialEq for Cond { fn eq(&self, b: &Cond) -> bool { (self.on, &self.how, self.span) == (b.on, &b.how, b.span) && self.path.to_lowercase() == b.path.to_lowercase() && alike(&self.value, &b.value) } }
fn alike(a: &Value, b: &Value) -> bool { match (values(a), values(b)) { (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.eq(b)), (None, None) => a.eq(b), _ => false } }
/// The values of a list; `None`: it is one value.
pub fn values(v: &Value) -> Option<Vec<Value>> { crate::dcs_run::elements(v) }
impl Cond {
    pub fn new(path: &str) -> Cond { Cond { on: true, path: path.into(), how: SAME.into(), value: Value::Undefined, span: None } }
    /// Whether it leaves rows out: it is on and there is something to compare with.
    pub fn works(&self) -> bool {
        self.on && match (&*self.how, &self.value) {
            (h, _) if !crate::report::needs_value(h) => true, (IN_SPAN, _) => self.span.is_some(), (_, Value::Undefined) => false, ("Равно" | "НеРавно", _) => true,
            (h, v) if of_many(h) => values(v).is_some_and(|v| !v.is_empty()), (_, Value::Str(s)) => !s.is_empty(), (_, Value::Date(d)) => *d != 0, _ => true,
        }
    }
    /// The same as an element of the filter of a composer. A day without a time means the whole day.
    pub(crate) fn part(&self) -> Value {
        let item = |how: &str, v: Value| { let x = Part::new("ЭлементОтбораКомпоновкиДанных"); if let Some(p) = part_of(&x) { p.put("левоезначение", sys("ПолеКомпоновкиДанных", &self.path)); p.put("видсравнения", sys("ВидСравненияКомпоновкиДанных", how)); p.put("правоезначение", v) } x };
        let group = |kind: &str, all: Vec<Value>| { let x = Part::new("ГруппаЭлементовОтбораКомпоновкиДанных"); if let Some(p) = part_of(&x) { p.put("типгруппы", sys("ТипГруппыЭлементовОтбораКомпоновкиДанных", kind)); *p.items.borrow_mut() = all } x };
        let between = |a: i64, b: i64| vec![item("БольшеИлиРавно", Value::Date(a)), item("МеньшеИлиРавно", Value::Date(b))];
        if let (IN_SPAN, Some(s)) = (&*self.how, self.span) { return group("ГруппаИ", between(s.from, s.to)) }
        if let Value::Date(d) = self.value {
            let end = d + crate::value::DAY - 1;
            if d != 0 && d.rem_euclid(crate::value::DAY) == 0 { match &*self.how { "Равно" => return group("ГруппаИ", between(d, end)), "НеРавно" => return group("ГруппаНе", between(d, end)), "Больше" | "МеньшеИлиРавно" => return item(&self.how, Value::Date(end)), _ => {} } }
        }
        item(&self.how, self.value.clone())
    }
    /// What it compares with, in words: `не меньше 100`.
    pub fn text(&self, i: &Interp, ty: &Ty) -> String {
        let one = |v: &Value| { let t = said_value(i, v, ty).unwrap_or_default(); let t = t.strip_suffix(" 00:00").map_or(t.clone(), Into::into); if t.trim().is_empty() { t!("пусто").into() } else { t } };
        let how = how_text(&self.how);
        match (&*self.how, self.span) {
            (h, _) if !crate::report::needs_value(h) => how.into(), (IN_SPAN, Some(s)) => s.text(), ("Равно", _) => one(&self.value),
            _ => format!("{how} {}", values(&self.value).map_or_else(|| one(&self.value), |v| v.iter().map(one).collect::<Vec<_>>().join(", "))),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sort { pub path: String, pub down: bool }
/// Colours of the text of a row, then those behind it; the window has a shade of each for its light and dark looks.
pub const TONES: [&str; 5] = [words!("Красный"), words!("Жёлтый"), words!("Зелёный"), words!("Синий"), words!("Серый")];
/// Rows that fit the condition are painted. `tone`: a number in [`TONES`].
#[derive(Clone, Debug, PartialEq)]
pub struct Paint { pub back: bool, pub tone: usize, pub cond: Cond }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Setup { pub filter: Vec<Cond>, pub order: Vec<Sort>, pub groups: Vec<String>, pub paints: Vec<Paint> }
/// A field to choose from; `no`: it is not for conditions, for the order, for groups.
#[derive(Clone, Debug)]
pub struct Avail { pub path: String, pub title: String, pub ty: Ty, pub no: [bool; 3] }
impl Avail {
    /// Whether rows may be put into groups by it.
    pub fn groups(&self) -> bool { !self.no[2] && self.ty.str != Some(0) }
    /// The one thing it refers to.
    pub fn into(&self) -> Option<usize> { match self.ty.refs[..] { [m] if self.ty.count() == 1 => Some(m), _ => None } }
}
/// All the dialog needs. `start`: what the configuration gives; `fixed`: conditions the person cannot change, in words.
#[derive(Clone, Default, Debug)]
pub struct Settings { pub now: Setup, pub start: Setup, pub fields: Vec<Avail>, pub fixed: Vec<String> }

/// The field of a thing by which people order and find it.
pub(super) fn called(i: &Interp, m: usize) -> Option<&str> { let o = &i.cfg.objects[m]; ["наименование", "номер", "код"].iter().find_map(|n| o.fields.iter().find(|f| f.low == *n)).map(|x| &*x.name) }
/// Expressions that rows go by for a field; for a group the last one is its value.
pub(super) fn terms(i: &Interp, by: String, ty: &Ty, group: bool) -> Vec<String> {
    match ty.refs[..] {
        [m] if ty.count() == 1 => { let first = called(i, m).map(|n| format!("{by}.{n}")); if group { first.into_iter().chain([by]).collect() } else { vec![first.unwrap_or(by)] } }
        _ if group && ty.date && ty.count() == 1 => vec![format!("НАЧАЛОПЕРИОДА({by}, ДЕНЬ)")],
        _ => vec![by],
    }
}
/// The condition of a colour as a column of a query: whether the row has it.
pub(super) fn as_column(c: Option<String>) -> String { c.map_or("ЛОЖЬ".into(), |c| format!("ВЫБОР КОГДА {c} ТОГДА ИСТИНА ИНАЧЕ ЛОЖЬ КОНЕЦ")) }

impl Interp {
    /// Kinds of comparison that suit a type.
    pub fn hows(&self, ty: &Ty) -> Vec<&'static str> {
        let mut v = vec!["Равно", "НеРавно"];
        if ty.date { v.insert(0, IN_SPAN) }
        if ty.num.is_some() && ty.sys.is_none() || ty.date { v.extend(["Больше", "БольшеИлиРавно", "Меньше", "МеньшеИлиРавно"]) }
        if !ty.boolean && !ty.date { v.extend(["ВСписке", "НеВСписке"]) }
        if ty.str.is_some() { v.splice(0..0, ["Содержит", "НачинаетсяС", "НеСодержит"]); }
        if ty.refs.iter().any(|m| self.cfg.objects[*m].field("родитель").is_some()) { v.push("ВИерархии") }
        if !ty.boolean { v.extend(["Заполнено", "НеЗаполнено"]) }
        v
    }
    /// Fields of the thing a field refers to, to go through it: `Контрагент.Регион`.
    pub fn fields_into(&self, a: &Avail) -> Vec<Avail> {
        let Some(m) = a.into() else { return vec![] };
        self.cfg.objects[m].fields.iter().filter(|f| crate::ui::visible(f) && !f.ty.any && self.may(false, m, None, Some(f))).map(|f| Avail { path: format!("{}.{}", a.path, f.name), title: format!("{}.{}", a.title, f.label()), ty: f.ty.clone(), no: a.no }).collect()
    }
    /// The field with this path. `None`: there is none, or it may not be seen.
    pub fn field_at(&self, root: &[Avail], path: &str) -> Option<Avail> {
        let low = path.to_lowercase();
        let mut now = root.iter().filter(|a| { let p = a.path.to_lowercase(); low == p || low.strip_prefix(&*p).is_some_and(|r| r.starts_with('.')) }).max_by_key(|a| a.path.len())?.clone();
        while now.path.to_lowercase() != low { now = self.fields_into(&now).into_iter().find(|a| { let p = a.path.to_lowercase(); low == p || low.strip_prefix(&*p).is_some_and(|r| r.starts_with('.')) })? }
        Some(now)
    }
    /// The type a path has in a table of the base, whatever the rights are.
    pub(crate) fn path_type(&self, m: usize, path: &str) -> Option<Ty> {
        let mut m = m;
        let mut names = path.split('.').peekable();
        loop {
            let o = &self.cfg.objects[m];
            let ty = o.fields[o.field(&names.next()?.to_lowercase())?].ty.clone();
            if names.peek().is_none() { return Some(ty) }
            m = *ty.refs.first().filter(|_| ty.refs.len() == 1)?;
        }
    }
    /// Leaves what still has its fields and comparisons that suit them.
    pub(super) fn suited(&self, root: &[Avail], s: &mut Setup) {
        let fits = |c: &Cond| self.field_at(root, &c.path).is_some_and(|a| !a.no[0] && self.hows(&a.ty).contains(&&*c.how));
        s.filter.retain(fits);
        s.paints.retain(|p| fits(&p.cond) && p.tone < TONES.len());
        s.order.retain(|x| self.field_at(root, &x.path).is_some_and(|a| !a.no[1]));
        s.groups.retain(|x| self.field_at(root, x).is_some_and(|a| a.groups()));
    }
}

impl Feed {
    /// Fields a person may choose from in the settings of the list.
    pub fn avail(&self, i: &Interp) -> Vec<Avail> {
        let o = &i.cfg.objects[self.meta];
        let own = self.fields[..self.own()].iter().map(|f| Avail { path: f.name.clone(), title: f.label(), ty: f.ty.clone(), no: [false; 3] });
        let flags = o.fields.iter().filter(|f| self.posts && f.low == "проведен" || self.mark && f.low == "пометкаудаления").map(|f| Avail { path: f.name.clone(), title: f.label(), ty: Ty::boolean(), no: [false; 3] });
        own.chain(flags).filter(|a| !a.ty.any).collect()
    }
    /// The order nobody has changed.
    fn first_order(&self) -> (usize, bool) { (self.fields.iter().position(|f| f.low == if self.doc { "дата" } else { "наименование" }).unwrap_or(0), self.doc) }
    fn order_now(&self) -> Vec<Sort> { if self.ask.order.is_empty() { self.ask.sort.of(&self.fields).into_iter().collect() } else { self.ask.order.clone() } }
    /// The order as it is kept; nothing when nobody has changed it.
    pub(super) fn order_kept(&self) -> Option<Vec<Sort>> { (!self.ask.order.is_empty() || self.ask.sort != self.first_order() && self.ask.sort.0 < self.own()).then(|| self.order_now()) }
    /// `span`: the period that is seen above the rows.
    pub fn settings(&self, i: &Interp, span: Option<Span>) -> Settings {
        let fields = self.avail(i);
        let name = |low: &str| fields.iter().find(|a| a.path.to_lowercase() == low).map(|a| a.path.clone()).unwrap_or_default();
        let is = |path: String, value: Value| Cond { value, ..Cond::new(&path) };
        let filter = span.map(|s| Cond { how: IN_SPAN.into(), span: Some(s), ..Cond::new(&name("дата")) }).into_iter()
            .chain(self.ask.posted.map(|y| is(name("проведен"), Value::Bool(y))))
            .chain(self.ask.only.iter().filter(|o| o.field < self.own()).map(|o| is(self.fields[o.field].name.clone(), o.value.clone())))
            .chain(self.ask.more.iter().cloned()).collect();
        let start = Setup { order: self.first_order().of(&self.fields).into_iter().collect(), ..Setup::default() };
        let fixed = self.fixed.iter().filter_map(|(n, v)| { let f = i.cfg.objects[self.meta].fields.iter().find(|f| f.low == *n)?; Some(format!("{}: {}", f.label(), v.iter().map(|v| show_field(i, v, &f.ty)).collect::<Vec<_>>().join(", "))) }).collect();
        // the column of the person is not one of the base: it orders the rows from its heading only
        let order = self.order_now().into_iter().filter(|s| i.field_at(&fields, &s.path).is_some()).collect();
        Settings { now: Setup { filter, order, groups: self.ask.groups.clone(), paints: self.ask.paints.clone() }, start, fields, fixed }
    }
    /// Takes the settings without reading the rows; gives the period for the strip. What the strip above the rows can say stands there.
    pub(super) fn take(&mut self, i: &Interp, mut s: Setup) -> Option<Span> {
        i.suited(&self.avail(i), &mut s);
        let (mut span, mut posted, mut only, mut more) = (None, None, Vec::<Only>::new(), vec![]);
        for c in s.filter {
            let low = c.path.to_lowercase();
            if !c.works() { more.push(c); continue }
            match (&*c.how, &c.value) {
                (IN_SPAN, _) if low == "дата" && self.doc && span.is_none() => { span = c.span; continue }
                ("Равно", Value::Bool(y)) if low == "проведен" && self.posts && posted.is_none() => { posted = Some(*y); continue }
                ("Равно", v) => if let Some(field) = self.fields[..self.own()].iter().position(|f| f.low == low).filter(|f| only.iter().all(|o| o.field != *f)) { if let Some(text) = said_value(i, v, &self.fields[field].ty) { only.push(Only { field, value: v.clone(), text }); continue } }
                _ => {}
            }
            more.push(c)
        }
        if !s.order.is_empty() { self.set_order(s.order) } else if self.ask.sort.0 != self.own() || self.calc.is_none() { (self.ask.sort, self.ask.order) = (self.first_order(), vec![]) }
        (self.ask.posted, self.ask.only, self.ask.more, self.ask.groups, self.ask.paints) = (posted, only, more, s.groups, s.paints);
        self.ask.span = span.map(|s| (s.from, s.to));
        span
    }
    /// What was kept between visits comes back; what the configuration has no fields for any more is left out.
    pub(super) fn recall_setup(&mut self, i: &Interp, more: Vec<Cond>, order: Option<Vec<Sort>>, groups: Vec<String>, paints: Vec<Paint>) {
        let mut s = Setup { filter: more, order: order.unwrap_or_default(), groups, paints };
        i.suited(&self.avail(i), &mut s);
        (self.ask.more, self.ask.groups, self.ask.paints) = (s.filter, s.groups, s.paints);
        if !s.order.is_empty() { self.set_order(s.order) }
    }
    /// One column of the list is the order its heading shows; the rest is an order of its own.
    fn set_order(&mut self, order: Vec<Sort>) {
        let first = order.first().and_then(|x| { let low = x.path.to_lowercase(); self.fields.iter().position(|f| f.low == low).map(|n| (n, x.down)) });
        self.ask.sort = first.unwrap_or((usize::MAX, false));
        self.ask.order = if first.is_some() && order.len() == 1 { vec![] } else { order };
    }
    /// The person has set the list: the rows are read again. An error leaves everything as it was.
    pub fn settle(&mut self, i: &Interp, s: Setup) -> Result<Option<Span>, String> {
        let was = self.ask.clone();
        let span = self.take(i, s);
        if let Err(x) = self.read(i).and_then(|()| self.line(i, 0).map(|_| ())) { self.ask = was; self.read(i)?; return Err(x) }
        Ok(span)
    }
    /// Conditions without a control of their own above the rows: which of them work, what they are about and what they say.
    pub fn others(&self, i: &Interp) -> Vec<(usize, String, String)> {
        if self.ask.more.iter().all(|c| !c.works()) { return vec![] }
        let fields = self.avail(i);
        self.ask.more.iter().enumerate().filter(|c| c.1.works()).filter_map(|(k, c)| { let a = i.field_at(&fields, &c.path)?; Some((k, a.title, c.text(i, &a.ty))) }).collect()
    }
    /// Conditions of the filter for a query over `Т`; numbers of the parameters go on from `k`.
    pub(super) fn part_of(&self, i: &Interp, c: &Cond, k: &mut usize, p: &mut Vec<Named>) -> Option<String> {
        // what cannot be asked lets nothing through
        i.list_condition(&|n| i.path_type(self.meta, n), &c.part(), k, p, &|n| format!("Т.{n}")).unwrap_or_else(|_| Some("ЛОЖЬ".into()))
    }
    /// Expressions of a field of the order or of a group.
    pub(super) fn terms_of(&self, i: &Interp, path: &str, group: bool) -> Vec<String> {
        let low = path.to_lowercase();
        if let Some(k) = self.fields.iter().position(|f| f.low == low) { return terms(i, self.by(k), &self.fields[k].ty, group) }
        i.path_type(self.meta, path).map_or_else(Vec::new, |ty| terms(i, format!("Т.{path}"), &ty, group))
    }
}
/// A column of the order by its number.
trait Of { fn of(&self, f: &[Field]) -> Option<Sort>; }
impl Of for (usize, bool) { fn of(&self, f: &[Field]) -> Option<Sort> { f.get(self.0).map(|f| Sort { path: f.name.clone(), down: self.1 }) } }
