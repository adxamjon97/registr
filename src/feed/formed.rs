//! Filters and totals of a dynamic list: the window puts them over the list of a form of the configuration. They are added to what
//! the form itself asks for, and the module of the form does not see them.
use super::tally::{Job, Tally, money, pack_span, span_of};
use super::*;
use crate::form::{List, form};
use crate::interp::{Res, struct_put};
use crate::report::Span;
use crate::settings::Store;

/// What a person has chosen above the list of a form.
#[derive(Clone, Default)]
pub struct Bar { pub posted: Option<bool>, pub span: Option<Span>, /** A column and its value. */ pub only: Vec<(String, bool)> }
impl Bar {
    pub fn on(&self) -> bool { self.posted.is_some() || self.span.is_some() || !self.only.is_empty() }
}
/// What such a list may be narrowed by: its rows are documents with a date, they may be posted, columns with flags.
#[derive(Clone, Default)]
pub struct Bars { pub dated: bool, pub posts: bool, pub flags: Vec<String> }
fn put(p: &mut Vec<Named>, n: &str, v: Value) { p.push(named(n, v)) }

impl Interp {
    fn with_list<T>(&self, o: &Rc<Obj>, t: usize, f: impl FnOnce(&List) -> T) -> Option<T> { match self.list_of(o, t) { Ok(Some(l)) => if let Obj::List(l) = &*l { Some(f(l)) } else { None }, _ => None } }
    /// Conditions of the bar for the query of the list.
    pub(crate) fn bar_conditions(&self, l: &List, params: &mut Vec<Named>) -> Vec<String> {
        let b = l.bar.borrow();
        let mut c = vec![];
        if let Some(s) = b.span { c.push("Т.Дата МЕЖДУ &ОкноС И &ОкноПо".into()); put(params, "ОкноС", Value::Date(s.from)); put(params, "ОкноПо", Value::Date(s.to)) }
        match b.posted { Some(true) => c.push("Т.Проведен".to_string()), Some(false) => c.push(if l.rows.borrow().cols.iter().any(|c| c.0.eq_ignore_ascii_case("ПометкаУдаления") || c.0 == "ПометкаУдаления") { "НЕ Т.Проведен И НЕ Т.ПометкаУдаления".into() } else { "НЕ Т.Проведен".into() }), None => {} }
        for (n, y) in &b.only { c.push(if *y { format!("Т.{n}") } else { format!("НЕ Т.{n}") }) }
        c
    }
    /// What the list of a table may be narrowed by; `None`: it is not the list of the form's own objects. `cols`: names of the columns that are seen.
    pub fn list_bars(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Option<Bars> {
        let f = form(o);
        let of = self.with_list(o, t, |l| (l.table.get(), l.rows.borrow().cols.clone()))?;
        let m = of.0.filter(|m| f.def.meta == Some(*m) && matches!(self.cfg.objects[*m].kind, Kind::Document | Kind::Catalog))?;
        let has = |n: &str| of.1.iter().any(|c| c.0.to_lowercase() == n);
        let doc = self.cfg.objects[m].kind == Kind::Document;
        let flags = of.1.iter().filter(|c| c.1.boolean && c.1.count() == 1 && !matches!(c.0.to_lowercase().as_str(), "проведен" | "пометкаудаления" | "этогруппа" | "предопределенный") && cols.contains(&c.0.to_lowercase())).map(|c| c.0.clone()).collect();
        Some(Bars { dated: doc && has("дата"), posts: doc && has("проведен") && self.posts(m), flags })
    }
    /// Whether the rows of a table are documents of a dynamic list.
    pub(crate) fn list_of_documents(&self, o: &Rc<Obj>, t: usize) -> bool { self.with_list(o, t, |l| l.table.get()).flatten().is_some_and(|m| self.cfg.objects[m].kind == Kind::Document) }
    pub fn list_bar(&self, o: &Rc<Obj>, t: usize) -> Bar { self.with_list(o, t, |l| l.bar.borrow().clone()).unwrap_or_default() }
    /// How many times the rows were read: the totals are counted again after it.
    pub fn list_turn(&self, o: &Rc<Obj>, t: usize) -> u64 { self.with_list(o, t, |l| l.turn.get()).unwrap_or(0) }
    fn bar_under(&self, o: &Rc<Obj>) -> Option<(String, String)> { let f = form(o); let m = &self.cfg.objects[f.def.meta?]; Some((format!("{}.{}", m.kind.ru(), m.name), format!("ОтборСписка.{}", f.def.name))) }
    /// Puts filters over the list and keeps them for the user who works; a list where a thing is chosen keeps nothing.
    pub fn set_list_bar(&self, o: &Rc<Obj>, t: usize, b: Bar) -> Result<(), String> {
        self.with_list(o, t, |l| *l.bar.borrow_mut() = b.clone());
        if form(o).choosing.get() { return Ok(()) }
        let Some((under, key)) = self.bar_under(o) else { return Ok(()) };
        let s = RefCell::new(vec![]);
        let add = |n: &str, v: Value| struct_put(&s, n, v).map_err(|x| x.to_string());
        if let Some(x) = b.span { add("Период", pack_span(x)?)? }
        if let Some(y) = b.posted { add("Проведен", Value::Bool(y))? }
        let words: Vec<String> = b.only.iter().map(|(n, y)| format!("{n}={}", *y as u8)).collect();
        if !words.is_empty() { add("Отбор", Value::str(&words.join(" ")))? }
        let v = b.on().then(|| Value::obj(Obj::Struct(s)));
        self.keep_settings(&[(Store::System, &under, &key, v)]).map_err(|x| x.to_string())
    }
    /// Takes the filters that were kept, once, when the form has just come into the window; those that do not suit any more are left out.
    pub fn recall_list_bar(&self, o: &Rc<Obj>, t: usize, may: &Bars) {
        if form(o).choosing.get() { return }
        let Some((under, key)) = self.bar_under(o) else { return };
        let Some(v) = self.settings(Store::System, &under).unwrap_or_default().into_iter().find(|x| x.0 == key).map(|x| x.1) else { return };
        let get = |n: &str| if super::tally::has(&v, n) { self.get(&v, n).ok() } else { None };
        let mut b = Bar { span: get("период").filter(|_| may.dated).and_then(|p| span_of(self, &p)), ..Default::default() };
        if let (true, Some(Value::Bool(y))) = (may.posts, get("проведен")) { b.posted = Some(y) }
        if let Some(Value::Str(t)) = get("отбор") { b.only = t.split(' ').filter_map(|x| x.split_once('=')).filter(|x| may.flags.iter().any(|f| f == x.0)).map(|x| (x.0.to_string(), x.1 == "1")).collect() }
        self.with_list(o, t, |l| *l.bar.borrow_mut() = b);
    }
    /// The columns of a list that have a total: numbers of its rows whose names are not of prices and rates.
    pub fn list_sums(&self, o: &Rc<Obj>, t: usize, cols: &[(String, String)]) -> Vec<Option<(String, crate::meta::Ty)>> {
        self.with_list(o, t, |l| { let r = l.rows.borrow(); cols.iter().map(|(n, title)| r.cols.iter().find(|c| c.0.to_lowercase() == *n && c.1.num.is_some() && c.1.count() == 1 && c.1.sys.is_none()).filter(|c| !matches!(n.as_str(), "код" | "номер" | "номерстроки") && money(&c.0) && money(title)).cloned()).collect() }).unwrap_or_default()
    }
    /// A total as its column shows numbers.
    pub fn list_sum_text(&self, ty: &crate::meta::Ty, v: Decimal) -> String { show_field(self, &Value::Num(v), ty) }
    fn list_tally_texts(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Res<[(String, Vec<Named>); 2]> {
        let Some(l) = self.list_of(o, t)? else { return Err("Это не динамический список".into()) };
        let Obj::List(l) = &*l else { return Err("Это не динамический список".into()) };
        let mark = l.rows.borrow().cols.iter().any(|c| c.0 == "ПометкаУдаления");
        let sums: String = cols.iter().enumerate().map(|(k, n)| if mark { format!(", СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 0 ИНАЧЕ Т.{n} КОНЕЦ) КАК С{k}") } else { format!(", СУММА(Т.{n}) КАК С{k}") }).collect();
        let what = format!("КОЛИЧЕСТВО(*) КАК К, {} КАК П{sums}", if mark { "СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 1 ИНАЧЕ 0 КОНЕЦ)" } else { "0" });
        Ok([self.list_whole(l, &what, true)?, self.list_whole(l, "КОЛИЧЕСТВО(*) КАК К", false)?])
    }
    /// The question about all the rows of the list for a [`Counter`]. `None`: only this connection can answer it.
    pub fn list_job(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Option<Job> { let x = self.list_tally_texts(o, t, cols).ok()?; Job::of(self, x, (0..cols.len()).collect()) }
    /// The same at once.
    pub fn list_tally(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Result<Tally, String> { let x = self.list_tally_texts(o, t, cols).map_err(|x| x.to_string())?; Tally::of(self, x, &(0..cols.len()).collect::<Vec<_>>()) }
}
