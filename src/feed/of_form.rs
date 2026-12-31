//! «Настроить список…» for dynamic lists of forms. The order stands in the composer of the list, where a module and a press on a heading
//! put it, too; what a person adds to the filter, the groups and the colours are in [`Bar`]. Settings of the configuration are never touched.
use super::heads::{self, Heads, Level, MOST};
use super::shared::{Kept, said_value};
use super::*;
use crate::dcs::part_of;
use crate::form::{List, form};
use crate::interp::Res;
use crate::settings::Store;

/// What is known of the settings of one list; most of it is counted again when its rows are read.
#[derive(Default)]
pub struct Set {
    /** The order before the person has changed it. */ pub(crate) first: RefCell<Option<Vec<(String, bool)>>>, /** What was kept has been looked for. */ known: Cell<bool>,
    levels: RefCell<Option<(Vec<String>, u64, Vec<Level>)>>, heads: RefCell<Option<(u64, Option<Rc<Heads>>)>>, paints: RefCell<(u64, HashMap<usize, Vec<usize>>)>,
}
/// Fields that say nothing to a person.
const INNER: [&str; 4] = ["ссылка", "версияданных", "имяпредопределенныхданных", "предопределенный"];

impl Interp {
    fn the_list<T>(&self, o: &Rc<Obj>, t: usize, f: impl FnOnce(&List) -> T) -> Option<T> { match self.list_of(o, t) { Ok(Some(l)) => if let Obj::List(l) = &*l { Some(f(l)) } else { None }, _ => None } }
    /// Fields a person may choose from in the settings of the list.
    fn list_fields(&self, l: &List) -> Vec<Avail> {
        let schema = self.list_schema(l);
        let all = part_of(&schema).map(|s| s.inside("наборыданных")).unwrap_or_default().iter().filter_map(part_of).flat_map(|s| s.inside("поля")).collect::<Vec<_>>();
        let (main, offers) = (l.table.get(), crate::list_text::offered(&l.text.borrow()));
        let bans = ["отбор", "порядк", "группировк"].map(|k| self.banned(l, k));
        let cols: Vec<String> = l.rows.borrow().cols.iter().map(|c| c.0.to_lowercase()).collect();
        all.iter().filter_map(part_of).filter_map(|p| {
            let name = p.str("поле");
            let low = name.to_lowercase();
            let of = main.and_then(|m| self.cfg.objects[m].field(&low).map(|k| (m, &self.cfg.objects[m].fields[k])));
            let ty = match p.at("типзначения") { Value::Obj(o) => match &*o { Obj::Types(t) => t.clone(), _ => return None }, _ => of?.1.ty.clone() };
            if ty.any || ty.store || ty.count() == 0 || INNER.contains(&&*low) || of.is_some_and(|(m, f)| !self.may(false, m, None, Some(f))) { return None }
            let title = of.map_or_else(|| crate::ui::label(&name), |f| f.1.label());
            // a field in braces is not among the columns: only the filter knows what to do with it
            let braces = offers.iter().any(|x| x.0 == low) && !cols.contains(&low);
            let no = [bans[0].contains(&low), braces || bans[1].contains(&low), braces || bans[2].contains(&low)];
            Some(Avail { path: name, title, ty, no })
        }).collect()
    }
    /// `УстановитьОграниченияИспользованияВОтборе` and the like.
    fn banned(&self, l: &List, what: &str) -> Vec<String> {
        let v = l.parts.borrow().iter().find(|x| x.0 == format!("ограничения{what}")).map(|x| x.1.clone());
        v.and_then(|v| values(&v)).unwrap_or_default().iter().filter_map(|v| self.text(v).ok()).map(|t| t.to_lowercase()).collect()
    }
    /// The conditions of the person that work, for the query of the list.
    pub(crate) fn set_parts(&self, l: &List) -> Vec<Value> { l.bar.borrow().more.iter().filter(|c| c.works()).map(Cond::part).collect() }
    /// Groups the configuration gives.
    fn groups_first(l: &List) -> Vec<String> { Interp::list_part(l, "группировка").as_ref().and_then(part_of).map(|p| p.list().iter().filter_map(part_of).filter(|x| x.used()).map(|x| x.str("поле")).filter(|f| !f.is_empty()).collect()).unwrap_or_default() }
    /// Groups of the rows now: what they go by before anything else.
    pub(crate) fn list_levels(&self, l: &List) -> Vec<Level> {
        let groups = l.bar.borrow().groups.clone().unwrap_or_else(|| Interp::groups_first(l));
        if groups.is_empty() || l.unordered.get() > 1 { return vec![] }
        let turn = l.turn.get();
        let order = Interp::list_order(l);
        let turned = |g: &str| { let g = g.to_lowercase(); order.iter().find(|o| { let o = o.0.to_lowercase(); o == g || o.strip_prefix(&*g).is_some_and(|r| BY.iter().any(|b| r.strip_prefix('.') == Some(b))) }).is_some_and(|o| o.1) };
        let known = l.set.levels.borrow().as_ref().filter(|x| x.0 == groups && x.1 == turn).map(|x| x.2.clone());
        let mut all = known.unwrap_or_else(|| {
            let (fields, at) = (self.list_fields(l), self.order_of_list(l));
            let v: Vec<Level> = groups.iter().filter_map(|g| { let a = self.field_at(&fields, g).filter(Avail::groups)?; Some(Level { label: a.title, terms: terms(self, at.path(&a.path)?, &a.ty, true), ty: heads::day(a.ty), down: false }) }).collect();
            *l.set.levels.borrow_mut() = Some((groups.clone(), turn, v.clone()));
            v
        });
        if all.len() == groups.len() { for (x, g) in all.iter_mut().zip(&groups) { x.down = turned(g) } }
        all
    }
    /// The groups of a list. `None`: there are none, or too many to show.
    pub fn list_heads(&self, o: &Rc<Obj>, t: usize) -> Result<Option<Rc<Heads>>, String> {
        self.the_list(o, t, |l| {
            if let Some((_, h)) = l.set.heads.borrow().as_ref().filter(|x| x.0 == l.turn.get()) { return Ok(h.clone()) }
            let all = self.list_levels(l);
            let ask = || -> Res<Option<Rc<Heads>>> {
                if all.is_empty() || l.count.get() == 0 { return Ok(None) }
                let (what, rest) = heads::question(&all);
                let (text, p) = self.list_whole(l, &format!("ПЕРВЫЕ {} {what}", MOST + 1), true)?;
                let r = self.leniently(|| self.query(&(text + &rest), &Rc::new(Obj::Struct(RefCell::new(p)))))?.into_iter().next_back().unwrap_or_default().rows;
                if r.len() > MOST { return Ok(None) }
                Ok(Some(Rc::new(heads::heads(self, &all, &r)?)))
            };
            let h = ask();
            // what failed once is not asked at every frame
            *l.set.heads.borrow_mut() = Some((l.turn.get(), h.as_ref().ok().cloned().flatten()));
            h.map_err(|x| x.to_string())
        }).unwrap_or(Ok(None))
    }
    /// Whether the rows are to be in groups, however many there are.
    pub fn list_grouped(&self, o: &Rc<Obj>, t: usize) -> bool { self.the_list(o, t, |l| !self.list_levels(l).is_empty()).unwrap_or(false) }
    /// Numbers of the colours whose conditions a row fits.
    pub fn list_paints(&self, o: &Rc<Obj>, t: usize, row: usize) -> Vec<usize> {
        self.the_list(o, t, |l| {
            let bar = l.bar.borrow();
            if bar.paints.iter().all(|p| !p.cond.works()) { return vec![] }
            { let mut c = l.set.paints.borrow_mut(); if c.0 != l.turn.get() { *c = (l.turn.get(), HashMap::new()) } if let Some(v) = c.1.get(&row) { return v.clone() } }
            let tp = form(o).items.borrow()[t].path.clone();
            let at = |p: &str| self.value_at(o, &format!("{tp}.{}", p.to_lowercase()), Some(t), Some(row)).unwrap_or(Value::Undefined);
            let v: Vec<usize> = bar.paints.iter().enumerate().filter(|(_, p)| p.cond.works() && self.holds_one(&p.cond.part(), &at)).map(|x| x.0).collect();
            l.set.paints.borrow_mut().1.insert(row, v.clone());
            v
        }).unwrap_or_default()
    }
    /// The column the rows go by, in lower case, when the person has chosen one, and whether the greatest is first.
    pub fn list_sorted(&self, o: &Rc<Obj>, t: usize) -> Option<(String, bool)> {
        self.the_list(o, t, |l| {
            l.set.first.borrow().as_ref()?;
            let (path, down) = Interp::list_order(l).into_iter().next()?;
            let low = path.to_lowercase();
            Some((low.rsplit_once('.').filter(|x| BY.contains(&x.1)).map_or(low.clone(), |x| x.0.into()), down))
        }).flatten()
    }
    /// The order as the dialog has it: a reference stands for its name.
    fn sorts(&self, fields: &[Avail], by: &[(String, bool)]) -> Vec<Sort> {
        by.iter().filter_map(|(p, down)| {
            let head = p.rsplit_once('.').and_then(|(h, _)| self.field_at(fields, h)).filter(|a| self.sort_path(a).to_lowercase() == p.to_lowercase());
            Some(Sort { path: head.or_else(|| self.field_at(fields, p))?.path, down: *down })
        }).collect()
    }
    fn sort_path(&self, a: &Avail) -> String { a.into().and_then(|m| BY.iter().find_map(|n| self.cfg.objects[m].field(n).map(|k| &self.cfg.objects[m].fields[k].name))).map_or(a.path.clone(), |n| format!("{}.{n}", a.path)) }
    /// All the dialog needs. `may`: what the strip above the rows has controls for.
    pub fn list_settings(&self, o: &Rc<Obj>, t: usize) -> Option<Settings> {
        let _ = self.count_rows(o, t);
        self.the_list(o, t, |l| {
            let fields = self.list_fields(l);
            let b = l.bar.borrow();
            let is = |path: &str, value: Value| Cond { value, ..Cond::new(path) };
            let filter = b.span.map(|s| Cond { how: IN_SPAN.into(), span: Some(s), ..Cond::new("Дата") }).into_iter().chain(b.posted.map(|y| is("Проведен", Value::Bool(y)))).chain(b.only.iter().map(|x| is(&x.0, x.1.clone()))).chain(b.more.iter().cloned()).collect();
            let start = Setup { order: self.sorts(&fields, &l.set.first.borrow().clone().unwrap_or_else(|| Interp::list_order(l))), groups: Interp::groups_first(l), ..Setup::default() };
            let now = Setup { filter, order: self.sorts(&fields, &Interp::list_order(l)), groups: b.groups.clone().unwrap_or_else(|| start.groups.clone()), paints: b.paints.clone() };
            let fixed = self.list_filters(l).iter().filter_map(|x| self.condition_words(&fields, x)).collect();
            Settings { now, start, fields, fixed }
        })
    }
    /// A condition of the configuration in words.
    fn condition_words(&self, fields: &[Avail], x: &Value) -> Option<String> {
        let p = part_of(x).filter(|p| p.used())?;
        if p.kind.starts_with("Группа") {
            let all: Vec<String> = p.list().iter().filter_map(|x| self.condition_words(fields, x)).collect();
            let by = if p.str("типгруппы") == "ГруппаИли" { t!("или") } else { t!("и") };
            return (!all.is_empty()).then(|| format!("{}{}", if p.str("типгруппы") == "ГруппаНе" { format!("{} ", t!("не")) } else { String::new() }, all.join(&format!(" {by} "))))
        }
        let path = self.text(&p.at("левоезначение")).ok()?;
        let a = self.field_at(fields, &path);
        let c = Cond { on: true, how: p.str("видсравнения"), value: p.at("правоезначение"), span: None, path };
        let ty = a.as_ref().map(|a| a.ty.clone()).unwrap_or_default();
        Some(format!("{}{} {}", a.map_or_else(|| crate::ui::label(&c.path), |a| a.title), if c.how == "Равно" { ":" } else { "" }, c.text(self, &ty)))
    }
    /// The person has set the list: its rows are read again. An error leaves everything as it was.
    pub fn settle_list(&self, o: &Rc<Obj>, t: usize, mut s: Setup, may: &Bars) -> Result<(), String> {
        let was = self.the_list(o, t, |l| {
            let fields = self.list_fields(l);
            self.suited(&fields, &mut s);
            let was = (l.bar.borrow().clone(), Interp::list_order(l));
            let mut b = Bar { posted: None, span: None, only: vec![], more: vec![], paints: std::mem::take(&mut s.paints), groups: Some(std::mem::take(&mut s.groups)).filter(|g| *g != Interp::groups_first(l)), ..was.0.clone() };
            for c in std::mem::take(&mut s.filter) {
                let low = c.path.to_lowercase();
                if !c.works() { b.more.push(c); continue }
                match (&*c.how, &c.value) {
                    (IN_SPAN, _) if low == "дата" && may.dated && b.span.is_none() => { b.span = c.span; continue }
                    ("Равно", Value::Bool(y)) if low == "проведен" && may.posts && b.posted.is_none() => { b.posted = Some(*y); continue }
                    ("Равно", v) => if let Some((name, ty)) = may.column(&low, matches!(v, Value::Bool(_))).filter(|x| b.only.iter().all(|y| y.0 != x.0)) { if let Some(text) = said_value(self, v, &ty) { b.only.push((name, v.clone(), text)); continue } }
                    _ => {}
                }
                b.more.push(c)
            }
            let first = crate::aspects::list_order_first(l);
            let order: Vec<(String, bool)> = s.order.iter().filter_map(|x| Some((self.sort_path(&self.field_at(&fields, &x.path)?), x.down))).collect();
            // an order that was not changed stays as the module has written it
            if self.sorts(&fields, &was.1) != s.order { b.by_calc = None; if self.sorts(&fields, &first) == s.order { crate::aspects::list_order_set(l, &first) } else { crate::aspects::list_order_set(l, &order) } }
            *l.bar.borrow_mut() = b;
            l.unordered.set(0);
            l.stale.set(true);
            was
        });
        let Some((bar, order)) = was else { return Err("Это не динамический список".into()) };
        if let Err(x) = self.count_rows(o, t) {
            self.the_list(o, t, |l| { *l.bar.borrow_mut() = bar; crate::aspects::list_order_set(l, &order); l.unordered.set(0); l.stale.set(true) });
            return Err(x.to_string())
        }
        { let i = &mut form(o).items.borrow_mut()[t]; i.picks.clear(); i.row = i.row.map(|_| 0); }
        self.set_list_bar(o, t, self.list_bar(o, t))
    }
    /// Conditions without a control of their own above the rows: their numbers, what they are about and what they say.
    pub fn list_others(&self, o: &Rc<Obj>, t: usize) -> Vec<(usize, String, String)> {
        self.the_list(o, t, |l| {
            let b = l.bar.borrow();
            if b.more.iter().all(|c| !c.works()) { return vec![] }
            let fields = self.list_fields(l);
            b.more.iter().enumerate().filter(|c| c.1.works()).filter_map(|(k, c)| { let a = self.field_at(&fields, &c.path)?; Some((k, a.title, c.text(self, &a.ty))) }).collect()
        }).unwrap_or_default()
    }
    /// Where the settings of a list are kept: a list of the form's own objects by the form, another one by its table, too.
    pub(super) fn set_under(&self, o: &Rc<Obj>, t: usize) -> Option<(String, String)> {
        let f = form(o);
        if f.choosing.get() { return None }
        let m = self.the_list(o, t, |l| l.table.get())?;
        let path = |m: usize| { let m = &self.cfg.objects[m]; format!("{}.{}", m.kind.ru(), m.name) };
        if m.is_some() && m == f.def.meta { return Some((path(m?), format!("ОтборСписка.{}", f.def.name))) }
        Some((f.def.meta.map_or_else(|| "ОбщаяФорма".into(), path), format!("ОтборСписка.{}.{}", f.def.name, f.items.borrow()[t].name)))
    }
    /// The order that differs from the one of the configuration, to be kept.
    pub(super) fn order_kept(&self, o: &Rc<Obj>, t: usize) -> Option<Vec<Sort>> {
        self.the_list(o, t, |l| { let now = Interp::list_order(l); let first = l.set.first.borrow().clone()?; (now != first).then(|| now.into_iter().map(|(path, down)| Sort { path, down }).collect()) }).flatten()
    }
    /// A press on a heading is remembered as the rest of the settings.
    pub(crate) fn keep_order(&self, o: &Rc<Obj>, t: usize) { if self.the_list(o, t, |l| l.set.known.get()) == Some(true) { let _ = self.set_list_bar(o, t, self.list_bar(o, t)); } }
    /// The settings that were kept come back, those of them that still suit the list; the strip above the rows takes its own part.
    pub(super) fn recall_setup(&self, o: &Rc<Obj>, t: usize, k: &Kept, b: &mut Bar) {
        self.the_list(o, t, |l| {
            l.set.known.set(true);
            if k.more.is_empty() && k.order.is_none() && k.groups.is_none() && k.paints.is_empty() { return }
            let mut s = Setup { filter: k.more.clone(), order: k.order.clone().unwrap_or_default(), groups: k.groups.clone().unwrap_or_default(), paints: k.paints.clone() };
            self.suited(&self.list_fields(l), &mut s);
            if !s.order.is_empty() { crate::aspects::list_order_set(l, &s.order.iter().map(|s| (s.path.clone(), s.down)).collect::<Vec<_>>()); l.unordered.set(0); l.stale.set(true) }
            (b.more, b.paints, b.groups) = (s.filter, s.paints, k.groups.as_ref().map(|_| s.groups));
        });
    }
    /// The same for a list without a strip above it, once. True: something came back.
    pub fn recall_list(&self, o: &Rc<Obj>, t: usize) -> bool {
        if self.the_list(o, t, |l| l.set.known.replace(true)) != Some(false) { return false }
        let Some((under, key)) = self.set_under(o, t) else { return false };
        let Some(v) = self.settings(Store::System, &under).unwrap_or_default().into_iter().find(|x| x.0 == key).map(|x| x.1) else { return false };
        let mut b = self.list_bar(o, t);
        self.recall_setup(o, t, &Kept::read(self, &v), &mut b);
        self.the_list(o, t, |l| *l.bar.borrow_mut() = b);
        true
    }
}
/// Things go by the first of these in lists of forms.
const BY: [&str; 2] = ["наименование", "дата"];
