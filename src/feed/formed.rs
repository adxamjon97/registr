//! Filters and totals of a dynamic list: the window puts them over the list of a form of the configuration. They are added to what
//! the form itself asks for, and the module of the form does not see them.
use super::shared::{Kept, around, said_value, words};
use super::tally::{Job, Tally, money};
use super::*;
use crate::form::{List, What, form};
use crate::interp::Res;
use crate::meta::Ty;
use crate::report::Span;
use crate::settings::Store;

/// The column of the person among names of columns: a space keeps it apart from the names of the configuration.
pub const CALC: &str = " ";
/// What a person has chosen above the list of a form.
#[derive(Clone, Default)]
pub struct Bar {
    pub posted: Option<bool>, pub span: Option<Span>, /** Columns with their values and what these are called. */ pub only: Vec<(String, Value, String)>,
    /** A column of two others. */ pub calc: Option<Calc>, /** The rows go by that column, the greatest first or last. */ pub by_calc: Option<bool>, /** Columns that have a total, or have not, because the person has said so. */ pub said: HashMap<String, bool>,
    /** Other conditions, those that are off among them. */ pub more: Vec<Cond>, /** Fields of the groups; `None`: as the configuration has them. */ pub groups: Option<Vec<String>>, pub paints: Vec<Paint>,
}
impl Bar {
    /// Whether some rows are left out.
    pub fn on(&self) -> bool { self.posted.is_some() || self.span.is_some() || !self.only.is_empty() || self.more.iter().any(Cond::works) }
    /// Any rows again; the columns stay as they are.
    pub fn reset(&mut self) { (self.posted, self.span) = (None, None); self.only.clear(); self.more.iter_mut().for_each(|c| c.on = false) }
    /// Leaves the rows with this value.
    pub fn narrow(&mut self, h: &Habit, may: &Bars) {
        let Some((name, _)) = may.column(&h.field, matches!(h.value, Value::Bool(_))) else { return };
        self.only.retain(|x| x.0 != name);
        self.only.push((name, h.value.clone(), h.text.clone()))
    }
    /// Whether a column has a total: as the person has said, else by its name.
    pub fn adds(&self, name: &str, title: &str) -> bool { self.said.get(&name.to_lowercase()).copied().unwrap_or_else(|| if name == CALC { self.calc.as_ref().is_some_and(|c| c.op != '÷' && money(&c.name)) } else { money(name) && money(title) }) }
}
/// What such a list may be narrowed by: its rows are documents with a date, they may be posted, columns with flags and with references.
/// `numbers`: columns that may be counted with.
#[derive(Clone, Default)]
pub struct Bars { pub dated: bool, pub posts: bool, pub flags: Vec<String>, pub refs: Vec<(String, Ty)>, pub numbers: Vec<(String, Ty)> }
impl Bars {
    /// The name and the type of a column by its name in lower case.
    pub(super) fn column(&self, low: &str, flag: bool) -> Option<(String, Ty)> { if flag { Some((self.flags.iter().find(|f| f.to_lowercase() == low)?.clone(), Ty::default())) } else { self.refs.iter().find(|r| r.0.to_lowercase() == low).cloned() } }
    pub fn type_of(&self, low: &str) -> Option<Ty> { self.column(low, false).or_else(|| self.column(low, true)).map(|x| x.1) }
}
/// A name of an attribute of a form without the words that say it is a filter: `ОтборОрганизация`, `КонтрагентОтбор`.
fn bare(low: &str) -> &str { let mut n = low; for w in ["только", "only", "отборпо", "отбор", "фильтрпо", "фильтр", "быстрый", "filterby", "filter"] { n = n.strip_prefix(w).unwrap_or(n); n = n.strip_suffix(w).unwrap_or(n) } n }
/// `ТолькоСрочные` is about `Срочный`: endings of long words do not matter.
fn stem(low: &str) -> &str { let n = low.chars().count(); if n < 6 { low } else { low.char_indices().nth(n - 2).map_or(low, |x| &low[..x.0]) } }
fn put(p: &mut Vec<Named>, n: &str, v: Value) { p.push(named(n, v)) }

impl Interp {
    fn with_list<T>(&self, o: &Rc<Obj>, t: usize, f: impl FnOnce(&List) -> T) -> Option<T> { match self.list_of(o, t) { Ok(Some(l)) => if let Obj::List(l) = &*l { Some(f(l)) } else { None }, _ => None } }
    /// Conditions of the bar for the query of the list.
    pub(crate) fn bar_conditions(&self, l: &List, params: &mut Vec<Named>) -> Vec<String> {
        let b = l.bar.borrow();
        let mut c = vec![];
        if let Some(s) = b.span { c.push("Т.Дата МЕЖДУ &ОкноС И &ОкноПо".into()); put(params, "ОкноС", Value::Date(s.from)); put(params, "ОкноПо", Value::Date(s.to)) }
        match b.posted { Some(true) => c.push("Т.Проведен".to_string()), Some(false) => c.push(if l.rows.borrow().cols.iter().any(|c| c.0.eq_ignore_ascii_case("ПометкаУдаления") || c.0 == "ПометкаУдаления") { "НЕ Т.Проведен И НЕ Т.ПометкаУдаления".into() } else { "НЕ Т.Проведен".into() }), None => {} }
        for (k, (n, v, _)) in b.only.iter().enumerate() { c.push(match v { Value::Bool(true) => format!("Т.{n}"), Value::Bool(false) => format!("НЕ Т.{n}"), v => { put(params, &format!("Окно{k}"), v.clone()); format!("Т.{n} = &Окно{k}") } }) }
        c
    }
    /// What the list of a table may be narrowed by; `None`: it is not the list of the form's own objects. `cols`: names of the columns that are seen.
    pub fn list_bars(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Option<Bars> {
        let f = form(o);
        let of = self.with_list(o, t, |l| (l.table.get(), l.rows.borrow().cols.clone()))?;
        let m = of.0.filter(|m| f.def.meta == Some(*m) && matches!(self.cfg.objects[*m].kind, Kind::Document | Kind::Catalog))?;
        let has = |n: &str| of.1.iter().any(|c| c.0.to_lowercase() == n);
        let doc = self.cfg.objects[m].kind == Kind::Document;
        let own = self.own_filters(o, t);
        let seen = |c: &&(String, Ty)| cols.contains(&c.0.to_lowercase());
        let free = |c: &&(String, Ty)| { let n = c.0.to_lowercase(); !own.iter().any(|x| *x == n || stem(x) == stem(&n)) };
        let flags = of.1.iter().filter(|c| c.1.boolean && c.1.count() == 1 && !matches!(c.0.to_lowercase().as_str(), "проведен" | "пометкаудаления" | "этогруппа" | "предопределенный")).filter(seen).filter(free).map(|c| c.0.clone()).collect();
        let refs = of.1.iter().filter(|c| !c.1.refs.is_empty() && !c.1.any && c.0.to_lowercase() != "ссылка").filter(seen).filter(free).cloned().collect();
        let numbers = of.1.iter().filter(|c| c.1.num.is_some() && c.1.count() == 1 && c.1.sys.is_none() && !matches!(c.0.to_lowercase().as_str(), "код" | "номер" | "номерстроки")).filter(seen).cloned().collect();
        Some(Bars { dated: doc && has("дата") && !own.contains("дата") && !own.contains("период"), posts: doc && has("проведен") && self.posts(m) && !own.contains("проведен"), flags, refs, numbers })
    }
    /// Columns the form narrows itself: it has a field for them outside the table, or its settings have a filter by them. A field of a period counts as the date.
    fn own_filters(&self, o: &Rc<Obj>, t: usize) -> HashSet<String> {
        let f = form(o);
        let mut all: HashSet<String> = HashSet::new();
        let items = f.items.borrow();
        let inside = |mut k: usize| loop { if k == t { break true } if k == 0 { break false } k = items[k].parent };
        for (k, x) in items.iter().enumerate() {
            if !matches!(x.what, What::Input | What::Check | What::Radio) || x.path.is_empty() || inside(k) { continue }
            let p = x.path.to_lowercase();
            let mut first = p.split('.');
            let root = first.next().unwrap_or("");
            // a period is shown by its presentation, its beginning or its end
            let period = root.contains("период") || root.contains("period") || f.attrs.borrow().iter().any(|a| a.low == root && a.ty.fine.others().iter().any(|t| t == "стандартныйпериод"));
            if period { all.insert("период".into()); }
            // `Отбор.Организация` is a filter, `Элементы.Список.ТекущиеДанные.Организация` only shows the row
            match first.next() { None => { all.insert(bare(root).into()); } Some(n) if ["отбор", "фильтр", "filter"].iter().any(|w| root.contains(w)) => { all.insert(bare(n).into()); } _ => {} }
        }
        drop(items);
        all.extend(self.with_list(o, t, |l| self.list_filtered(l)).unwrap_or_default());
        all
    }
    /// Whether the rows of a table are documents of a dynamic list.
    pub(crate) fn list_of_documents(&self, o: &Rc<Obj>, t: usize) -> bool { self.with_list(o, t, |l| l.table.get()).flatten().is_some_and(|m| self.cfg.objects[m].kind == Kind::Document) }
    /// Whether a document of the list is ever posted: a plan or a deal that is only kept has nothing to wait for.
    pub(crate) fn list_may_post(&self, o: &Rc<Obj>, t: usize) -> bool { self.with_list(o, t, |l| l.table.get()).flatten().is_none_or(|m| !self.cfg.objects[m].no_posting) }
    pub fn list_bar(&self, o: &Rc<Obj>, t: usize) -> Bar { self.with_list(o, t, |l| l.bar.borrow().clone()).unwrap_or_default() }
    /// How many times the rows were read: the totals are counted again after it.
    pub fn list_turn(&self, o: &Rc<Obj>, t: usize) -> u64 { self.with_list(o, t, |l| l.turn.get()).unwrap_or(0) }
    fn bar_under(&self, o: &Rc<Obj>) -> Option<(String, String)> { let f = form(o); let m = &self.cfg.objects[f.def.meta?]; Some((format!("{}.{}", m.kind.ru(), m.name), format!("ОтборСписка.{}", f.def.name))) }
    /// Puts filters over the list and keeps them for the user who works; a list where a thing is chosen keeps nothing.
    pub fn set_list_bar(&self, o: &Rc<Obj>, t: usize, b: Bar) -> Result<(), String> {
        self.with_list(o, t, |l| *l.bar.borrow_mut() = b.clone());
        let Some((under, key)) = self.set_under(o, t) else { return Ok(()) };
        let only = b.only.iter().map(|x| (x.0.to_lowercase(), x.1.clone())).collect();
        let v = Kept { span: b.span, posted: b.posted, only, calc: b.calc, said: b.said, more: b.more, order: self.order_kept(o, t), groups: b.groups, paints: b.paints }.pack()?;
        self.keep_settings(&[(Store::System, &under, &key, v)]).map_err(|x| x.to_string())
    }
    /// Takes the filters that were kept, once, when the form has just come into the window; those that do not suit any more are left out.
    pub fn recall_list_bar(&self, o: &Rc<Obj>, t: usize, may: &Bars) {
        if form(o).choosing.get() { return }
        let Some((under, key)) = self.bar_under(o) else { return };
        let kept = self.settings(Store::System, &under).unwrap_or_default().into_iter().find(|x| x.0 == key).map(|x| Kept::read(self, &x.1));
        let mut b = Bar::default();
        if let Some(k) = kept {
            self.recall_setup(o, t, &k, &mut b);
            let near = |n: &str| may.numbers.iter().any(|x| x.0.to_lowercase() == n);
            let only = k.only.into_iter().filter_map(|(n, v)| {
                let (name, ty) = may.column(&n, matches!(v, Value::Bool(_)))?;
                let t = said_value(self, &v, &ty)?;
                Some((name, v, t))
            }).collect();
            b = Bar { span: k.span.filter(|_| may.dated), posted: k.posted.filter(|_| may.posts), only, calc: k.calc.filter(|c| near(&c.a) && near(&c.b)), by_calc: None, said: k.said, ..b };
        }
        let pins = self.bar_place(o).map(|p| self.pinned_filters(&p, &|n| may.type_of(n))).unwrap_or_default();
        for h in &pins { b.narrow(h, may) }
        self.with_list(o, t, |l| *l.bar.borrow_mut() = b);
    }
    /// How the list of a form is called where habits are kept. `None`: things are chosen in it, or it is not of an object.
    pub fn bar_place(&self, o: &Rc<Obj>) -> Option<String> { if form(o).choosing.get() { return None } let (under, key) = self.bar_under(o)?; Some(format!("{under}.{key}")) }
    /// The type of a column of the list; of the one of the person, too.
    fn list_type(l: &List, n: &str) -> Option<Ty> {
        let ty = |n: &str| l.rows.borrow().cols.iter().find(|c| c.0.to_lowercase() == n.to_lowercase()).map(|c| c.1.clone());
        if n != CALC { return ty(n) }
        let c = l.bar.borrow().calc.clone()?;
        Some(Ty::num(c.digits(&ty(&c.a)?, &ty(&c.b)?)))
    }
    /// A column as the query of the list names it.
    pub(crate) fn list_by(l: &List, n: &str) -> String {
        match l.bar.borrow().calc.as_ref().filter(|_| n == CALC) { Some(c) => c.text(&format!("Т.{}", c.a), &format!("Т.{}", c.b), Self::list_type(l, CALC).and_then(|t| t.num).unwrap_or(2)), None => format!("Т.{n}") }
    }
    /// The value of the person's column in a row and its text.
    pub fn list_calc(&self, o: &Rc<Obj>, t: usize, row: usize) -> Option<(Decimal, String)> {
        self.with_list(o, t, |l| {
            let c = l.bar.borrow().calc.clone()?;
            let [a, b] = [&c.a, &c.b].map(|n| self.list_number(l, row, n));
            let ty = Self::list_type(l, CALC)?;
            let v = c.of(a?, b?, ty.num.unwrap_or(2))?;
            Some((v, show_field(self, &Value::Num(v), &ty)))
        }).flatten()
    }
    fn list_number(&self, l: &List, row: usize, n: &str) -> Option<Decimal> {
        let at = l.rows.borrow().cols.iter().position(|x| x.0.to_lowercase() == n.to_lowercase())?;
        match self.list_row(l, row).ok()??.get(at) { Some(Value::Num(n)) => Some(*n), _ => None }
    }
    /// Two numbers of the first row that has both, to show what a column would give.
    pub fn list_sample(&self, o: &Rc<Obj>, t: usize, a: &str, b: &str) -> Option<(Decimal, Decimal)> { self.with_list(o, t, |l| (0..l.rows.borrow().rows.len()).find_map(|r| Some((self.list_number(l, r, a)?, self.list_number(l, r, b)?)).filter(|x| !x.0.is_zero() && !x.1.is_zero()))).flatten() }
    /// Totals of the columns that are seen, by their numbers; the last one is the column of the person.
    pub fn list_sums(&self, o: &Rc<Obj>, t: usize, cols: &[(String, String)], may: &Bars) -> Vec<Option<(String, Ty)>> {
        self.with_list(o, t, |l| {
            let b = l.bar.borrow();
            cols.iter().map(|(n, title)| may.numbers.iter().find(|c| c.0.to_lowercase() == *n).filter(|c| b.adds(&c.0, title)).cloned())
                .chain(b.calc.iter().map(|c| Self::list_type(l, CALC).filter(|_| b.adds(CALC, &c.name)).map(|t| (CALC.to_string(), t)))).collect()
        }).unwrap_or_default()
    }
    /// The list on paper gets the filters in words, the column of the person and the totals; `rows`: only these ones are printed. `cols`: names and titles of the columns that are seen.
    pub(crate) fn list_around(&self, o: &Rc<Obj>, t: usize, cols: &[(String, String)], rows: &[usize], some: bool) -> Res<Option<(Around, Option<String>)>> {
        let names: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
        let Some(may) = self.list_bars(o, t, &names) else { return Ok(None) };
        let b = self.list_bar(o, t);
        let sums = self.list_sums(o, t, cols, &may);
        let (at, of): (Vec<usize>, Vec<(String, Ty)>) = sums.into_iter().enumerate().filter_map(|(k, s)| Some((k, s?))).unzip();
        let names: Vec<String> = of.iter().map(|x| x.0.clone()).collect();
        let count = if some {
            // the chosen rows: those marked for deletion are left out of the sums as everywhere
            let mut c = Tally { count: rows.len(), all: rows.len(), marked: 0, sums: names.iter().enumerate().map(|(k, _)| (k, Decimal::ZERO)).collect() };
            self.with_list(o, t, |l| for r in rows {
                let mark = { let k = l.rows.borrow().cols.iter().position(|c| c.0 == "ПометкаУдаления"); k.and_then(|k| self.list_row(l, *r).ok().flatten().map(|v| matches!(v[k], Value::Bool(true)))).unwrap_or(false) };
                if mark { c.marked += 1; continue }
                for (k, n) in names.iter().enumerate() { if let Some(v) = if n == CALC { self.list_calc(o, t, *r).map(|x| x.0) } else { self.list_number(l, *r, n) } { c.sums[k].1 += v } }
            });
            Some(c)
        } else { self.list_tally(o, t, &names).ok() };
        // a query that cannot be asked so has no totals
        let Some(count) = count else { return Ok(None) };
        let foot = count.sums.iter().map(|(k, v)| (at[*k], self.list_sum_text(&of[*k].1, *v))).collect();
        let label = |n: &str| cols.iter().find(|c| c.0 == n.to_lowercase()).map(|c| c.1.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::ui::label(n));
        let find = self.with_list(o, t, |l| l.find.borrow().clone()).unwrap_or_default();
        let w = words(b.span, b.posted, b.only.iter().map(|x| (label(&x.0), x.2.as_str())), &find).into_iter().chain(self.list_others(o, t).into_iter().map(|(_, n, t)| format!("{n}: {t}"))).collect::<Vec<_>>();
        Ok(Some((around(&w, "", rows.len(), &count, foot), b.calc.map(|c| c.name))))
    }
    /// A total as its column shows numbers.
    pub fn list_sum_text(&self, ty: &Ty, v: Decimal) -> String { show_field(self, &Value::Num(v), ty) }
    fn list_tally_texts(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Res<[(String, Vec<Named>); 2]> {
        let Some(l) = self.list_of(o, t)? else { return Err("Это не динамический список".into()) };
        let Obj::List(l) = &*l else { return Err("Это не динамический список".into()) };
        let mark = l.rows.borrow().cols.iter().any(|c| c.0 == "ПометкаУдаления");
        let sums: String = cols.iter().enumerate().map(|(k, n)| { let x = Self::list_by(l, n); if mark { format!(", СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 0 ИНАЧЕ {x} КОНЕЦ) КАК С{k}") } else { format!(", СУММА({x}) КАК С{k}") } }).collect();
        let what = format!("КОЛИЧЕСТВО(*) КАК К, {} КАК П{sums}", if mark { "СУММА(ВЫБОР КОГДА Т.ПометкаУдаления ТОГДА 1 ИНАЧЕ 0 КОНЕЦ)" } else { "0" });
        Ok([self.list_whole(l, &what, true)?, self.list_whole(l, "КОЛИЧЕСТВО(*) КАК К", false)?])
    }
    /// The question about all the rows of the list for a [`Counter`]. `None`: only this connection can answer it.
    pub fn list_job(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Option<Job> { let x = self.list_tally_texts(o, t, cols).ok()?; Job::of(self, x, (0..cols.len()).collect()) }
    /// The same at once.
    pub fn list_tally(&self, o: &Rc<Obj>, t: usize, cols: &[String]) -> Result<Tally, String> { let x = self.list_tally_texts(o, t, cols).map_err(|x| x.to_string())?; Tally::of(self, x, &(0..cols.len()).collect::<Vec<_>>()) }
}
