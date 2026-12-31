//! What a field takes and what it offers: its limits, its first value, and the things a person may choose from.
//! It is written in the configuration (`MinValue`, `FillValue`, `ChoiceParameters`, `ChoiceParameterLinks`) and may be written again in a form.
use crate::dcs_run::empty;
use crate::interp::{Exc, Interp, Res, struct_put, truth};
use crate::meta::{Config, Field, Kind, N, child, std_ru, txt};
use crate::objects::{Named, Obj};
use crate::ui::{asked, Choice};
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// A constant value in a file: its type and its text. It becomes a value when all objects are known.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit { pub ty: String, pub text: String }
impl Lit {
    fn of(n: N) -> Option<Lit> {
        let a = |t: &str| n.attribute(("http://www.w3.org/2001/XMLSchema-instance", t)).unwrap_or("");
        if a("nil") == "true" { return None }
        Some(Lit { ty: a("type").rsplit(':').next().unwrap_or("").into(), text: n.text().unwrap_or("").trim().into() })
    }
    pub fn value(&self, cfg: &Config) -> Value { crate::form::literal(cfg, &self.ty, &self.text) }
}
/// `Отбор.Владелец` is taken from another field of the same object. `path`: a field, or a table and its field.
#[derive(Clone, Debug, PartialEq)]
pub struct Link { pub name: String, pub path: Vec<String>, /** The value goes when the other field changes. */ pub clear: bool }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Folders { #[default] Items, Folders, Both }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub min: Option<Decimal>, pub max: Option<Decimal>, pub mask: String,
    pub fill: Option<Lit>,
    /// Parts of a date: `Date`, `Time`, empty for both.
    pub part: String,
    pub params: Vec<(String, Vec<Lit>)>, pub links: Vec<Link>, pub folders: Folders,
    /// Nothing new is made from the field.
    pub closed: bool,
    /// `Format` and `EditFormat`: how the value is shown and how it is written while it is typed.
    pub format: String, pub edit: String,
    /// `MultiLine`, `PasswordMode`; `None`: nobody has said.
    pub multi: Option<bool>, pub secret: Option<bool>,
}
/// The path of a link: `Document.X.Attribute.Y`, `Document.X.TabularSection.T.Attribute.Y`, `Объект.Y`, `Items.T.CurrentData.Y`.
fn path(t: &str) -> Vec<String> {
    let p: Vec<String> = t.split('.').map(|x| x.trim().to_lowercase()).collect();
    let ru = |x: &String| std_ru(x).map_or_else(|| x.clone(), String::from);
    match p.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [_, _, "attribute" | "standardattribute" | "dimension" | "resource", _] => vec![ru(&p[3])],
        [_, _, "tabularsection", _, _, _] => vec![p[3].clone(), ru(&p[5])],
        ["items" | "элементы", _, "currentdata" | "текущиеданные", _] => vec![p[1].clone(), ru(&p[3])],
        // the first word is the main attribute of a form
        [_, _] => vec![ru(&p[1])],
        [_, _, _] => vec![p[1].clone(), ru(&p[2])],
        _ => p,
    }
}
/// `InputByString`, or the usual fields when the file does not say.
pub(crate) fn by_text(pr: N, kind: Kind) -> Vec<String> {
    let own: Vec<String> = child(pr, "InputByString").iter().flat_map(|c| c.children()).filter_map(|c| path(c.text()?).pop()).filter(|x| !x.is_empty()).collect();
    if !own.is_empty() { return own }
    (if kind.numbered() { &["номер"][..] } else { &["наименование", "код"] }).iter().map(|x| x.to_string()).collect()
}
impl Rule {
    /// `None`: nothing but what every field has. `form`: an element of a form, its `false` goes before what the attribute says.
    pub(crate) fn read(p: N, cfg: &Config, form: bool) -> Option<Arc<Rule>> {
        let flag = |t: &str| match txt(p, t).as_str() { "true" => Some(true), "false" if form => Some(false), _ => None };
        let text = |t: &str| child(p, t).map(|c| cfg.say(c)).unwrap_or_default();
        let num = |t: &str| child(p, t).and_then(Lit::of).and_then(|x| x.text.parse().ok());
        let leaves = |n: N| n.descendants().filter(|d| d.is_element() && d.tag_name().name().eq_ignore_ascii_case("value") && !d.children().any(|c| c.is_element())).filter_map(Lit::of).collect::<Vec<_>>();
        let r = Rule {
            min: num("MinValue"), max: num("MaxValue"), mask: txt(p, "Mask"),
            fill: child(p, "FillValue").and_then(Lit::of).filter(|x| !x.text.is_empty()),
            part: child(p, "Type").and_then(|t| child(t, "DateQualifiers")).map(|q| txt(q, "DateFractions")).filter(|x| x != "DateTime").unwrap_or_default(),
            params: child(p, "ChoiceParameters").iter().flat_map(|c| c.children()).filter_map(|c| Some((c.attribute("name")?.to_lowercase(), leaves(c)))).collect(),
            links: child(p, "ChoiceParameterLinks").iter().flat_map(|c| c.children()).filter(|c| c.is_element()).map(|c| Link { name: txt(c, "Name").to_lowercase(), path: path(&txt(c, "DataPath")), clear: txt(c, "ValueChange") != "DontChange" }).collect(),
            folders: match txt(p, "ChoiceFoldersAndItems").as_str() { "Folders" => Folders::Folders, "FoldersAndItems" => Folders::Both, _ => Folders::Items },
            closed: txt(p, "CreateOnInput") == "DontUse",
            format: text("Format"), edit: text("EditFormat"), multi: flag("MultiLine"), secret: flag("PasswordMode"),
        };
        (r != Rule::default()).then(|| Arc::new(r))
    }
    /// What a form says goes before what the attribute says.
    pub fn over(&self, base: Option<&Rule>) -> Rule {
        let mut r = self.clone();
        let Some(b) = base else { return r };
        (r.min, r.max) = (r.min.or(b.min), r.max.or(b.max));
        if r.mask.is_empty() { r.mask = b.mask.clone() }
        if r.part.is_empty() { r.part = b.part.clone() }
        if r.fill.is_none() { r.fill = b.fill.clone() }
        // in a form links and parameters stand instead of those of the attribute
        if r.params.is_empty() && r.links.is_empty() { (r.params, r.links) = (b.params.clone(), b.links.clone()) }
        if r.folders == Folders::Items { r.folders = b.folders }
        r.closed |= b.closed;
        if r.format.is_empty() { r.format = b.format.clone() }
        if r.edit.is_empty() { r.edit = b.edit.clone() }
        (r.multi, r.secret) = (r.multi.or(b.multi), r.secret.or(b.secret));
        r
    }
}
/// Why a value may not stand in a field; what is not written is not a mistake here.
pub fn beyond(f: &Field, v: &Value) -> Option<String> {
    let (r, Value::Num(n)) = (f.rule.as_ref()?, v) else { return None };
    let t = |x: &Decimal| Value::Num(*x).text();
    match (&r.min, &r.max) {
        (Some(m), _) if n < m => Some(t!("не меньше {m}", m = t(m))),
        (_, Some(m)) if n > m => Some(t!("не больше {m}", m = t(m))),
        _ => None,
    }
}

/// What a field asks for: things of `metas` whose fields have these values.
#[derive(Clone, Default)]
pub struct Wish { pub metas: Vec<usize>, pub filter: Vec<(String, Vec<Value>)>, pub folders: Folders, pub closed: bool, /** The first field that must be filled before this one: nothing is found without it. */ pub first: Option<Vec<String>> }
/// How many things are offered at once.
pub const OFFER: usize = 20;

impl Interp {
    /// `get` gives a value of the same object by the path of a link.
    pub fn wish(&self, f: &Field, get: &dyn Fn(&[String]) -> Option<Value>) -> Wish {
        let mut w = Wish { metas: f.ty.refs.clone(), ..Wish::default() };
        // the parent of a thing is a folder
        let parent = f.role == crate::meta::Role::Std && matches!(&*f.low, "родитель" | "parent");
        if parent { w.folders = Folders::Folders }
        let Some(r) = &f.rule else { return w };
        w.closed = r.closed;
        if !parent { w.folders = r.folders }
        let name = |n: &str| n.strip_prefix("отбор.").or_else(|| n.strip_prefix("filter.")).map(|n| std_ru(n).unwrap_or(n).to_string());
        for (n, v) in &r.params { if let Some(n) = name(n) { w.filter.push((n, v.iter().map(|v| v.value(&self.cfg)).collect())) } }
        for l in &r.links {
            let (Some(n), Some(v)) = (name(&l.name), get(&l.path)) else { continue };
            if w.first.is_none() && empty(&v) { w.first = Some(l.path.clone()) }
            w.filter.retain(|x| x.0 != n);
            w.filter.push((n, vec![v]));
        }
        w
    }
    /// Things for a field whose name or code begins with the text, then those that have it inside.
    pub fn offer(&self, w: &Wish, find: &str, most: usize) -> Result<Vec<Choice>, String> {
        let mut all = vec![];
        for m in &w.metas { if all.len() < most { all.extend(self.offer_of(w, *m, find.trim(), most - all.len())?) } }
        Ok(all)
    }
    fn offer_of(&self, w: &Wish, m: usize, find: &str, most: usize) -> Result<Vec<Choice>, String> {
        let o = &self.cfg.objects[m];
        if let Some(own) = self.offered(w, m, find).map_err(|x| x.to_string())? { return Ok(own) }
        let low = find.to_lowercase();
        if o.kind.listed() {
            let may = |id: &[u8; 16]| w.filter.iter().filter(|f| f.0 == "ссылка").all(|f| f.1.iter().any(|v| matches!(v, Value::Ref(_, x) if x == id)));
            let mut v: Vec<Choice> = o.values.iter().filter(|v| may(&v.2)).map(|v| Choice { meta: m, id: v.2, text: if v.1.is_empty() { v.0.clone() } else { v.1.clone() } }).filter(|c| c.text.to_lowercase().contains(&low)).collect();
            v.sort_by_key(|c| !c.text.to_lowercase().starts_with(&low));
            return Ok(v)
        }
        let named = |n: String, value: Value| Named { low: n.to_lowercase().into(), name: n.into(), value };
        let (mut cond, mut p) = (vec![], vec![]);
        for (k, (n, v)) in w.filter.iter().enumerate() {
            // a parameter that is no field is for the module of the manager
            let Some(f) = o.fields.iter().find(|f| f.low == *n) else { continue };
            // the filter is of one of the types of the field
            if v.iter().all(|v| matches!(v, Value::Ref(x, _) if !f.ty.refs.contains(x))) { continue }
            cond.push(format!("Т.{} В (&Отбор{k})", f.name));
            p.push(named(format!("Отбор{k}"), Value::obj(Obj::Array(RefCell::new(v.clone())))));
        }
        if o.field("этогруппа").is_some() { match w.folders { Folders::Items => cond.push("НЕ Т.ЭтоГруппа".into()), Folders::Folders => cond.push("Т.ЭтоГруппа".into()), Folders::Both => {} } }
        if o.field("пометкаудаления").is_some() { cond.push("НЕ Т.ПометкаУдаления".into()) }
        let by: Vec<&Field> = o.by_text.iter().filter_map(|n| o.fields.iter().find(|f| f.low == *n)).filter(|f| f.ty.str.is_some()).collect();
        let order = ["наименование", "дата", "код"].iter().find_map(|n| o.fields.iter().find(|f| f.low == *n)).map(|f| format!("Т.{}{}", f.name, if f.ty.date { " УБЫВ" } else { "" }));
        let ask = |more: Option<String>, p: Vec<Named>, most: usize| -> Result<Vec<[u8; 16]>, String> {
            let c: Vec<String> = cond.iter().cloned().chain(more).collect();
            let r = asked(self, &format!("ВЫБРАТЬ ПЕРВЫЕ {most} Т.Ссылка КАК С ИЗ {}.{} КАК Т{}{}", o.kind.ru(), o.name, if c.is_empty() { String::new() } else { format!(" ГДЕ {}", c.join(" И ")) }, order.as_ref().map_or(String::new(), |o| format!(" УПОРЯДОЧИТЬ ПО {o}"))), p)?;
            Ok(r.rows.iter().filter_map(|r| if let Value::Ref(_, id) = &r[0] { Some(*id) } else { None }).collect())
        };
        let ids = if find.is_empty() { ask(None, p, most)? } else {
            let special = find.contains(['%', '_', '[', '^', '~']);
            let mut mask = String::new();
            for c in find.chars() { if matches!(c, '%' | '_' | '[' | '^' | '~') { mask.push('~') } mask.push(c) }
            let like = |by: &[&Field], a: &str| if by.is_empty() { None } else { Some(format!("({})", by.iter().map(|f| format!("Т.{} ПОДОБНО &{a}{}", f.name, if special { " СПЕЦСИМВОЛ \"~\"" } else { "" })).collect::<Vec<_>>().join(" ИЛИ "))) };
            let Some(first) = like(&by, "Начало") else { return Ok(vec![]) };
            let mut q = p.clone();
            q.push(named("Начало".into(), Value::str(&format!("{mask}%"))));
            let mut ids = ask(Some(first.clone()), q.clone(), most)?;
            if ids.len() < most {
                q.push(named("Внутри".into(), Value::str(&format!("%{mask}%"))));
                let more = ask(like(&by, "Внутри").map(|x| format!("{x} И НЕ {first}")), q, most - ids.len())?;
                ids.extend(more);
            }
            ids
        };
        let v: Vec<Value> = ids.iter().map(|id| Value::Ref(m, *id)).collect();
        let mut texts = self.texts_of(v.iter()).map_err(|x| x.to_string())?;
        Ok(ids.into_iter().map(|id| Choice { meta: m, id, text: texts.remove(&(m, id)).unwrap_or_default() }).collect())
    }
    /// The one thing a text means: the only one found, or the one called just so.
    pub fn meant(&self, w: &Wish, text: &str) -> Option<Choice> {
        let low = text.trim().to_lowercase();
        if low.is_empty() { return None }
        let mut v = self.offer(w, &low, OFFER).ok()?;
        if v.len() == 1 { return v.pop() }
        let mut same = v.into_iter().filter(|c| c.text.to_lowercase() == low);
        same.next().filter(|_| same.next().is_none())
    }
    /// `ОбработкаПолученияДанныхВыбора` of the manager; `None`: the platform looks itself.
    fn offered(&self, w: &Wish, m: usize, find: &str) -> Res<Option<Vec<Choice>>> {
        const NAME: &str = "обработкаполученияданныхвыбора";
        let Some(module) = self.meta_module(m, true)? else { return Ok(None) };
        let Some(f) = module.method(NAME).or_else(|| module.method("choicedatagetprocessing")).map(|f| f.name.low.clone()) else { return Ok(None) };
        let (p, filter) = (RefCell::new(vec![]), RefCell::new(vec![]));
        for (n, v) in &w.filter {
            let name = self.meta(m).fields.iter().find(|f| f.low == *n).map_or(n.as_str(), |f| &f.name);
            struct_put(&filter, name, match &v[..] { [v] => v.clone(), v => Value::obj(Obj::Array(RefCell::new(v.to_vec()))) })?;
        }
        struct_put(&p, "Отбор", Value::obj(Obj::Struct(filter)))?;
        struct_put(&p, "СтрокаПоиска", if find.is_empty() { Value::Undefined } else { Value::str(find) })?;
        let mut a = vec![Value::Undefined, Value::obj(Obj::Struct(p)), Value::Bool(true)];
        self.call_module(module.clone(), &f, &mut a, None)?;
        if truth(&a[2])? { return Ok(None) }
        let Value::Obj(l) = &a[0] else { return Ok(Some(vec![])) };
        let Obj::Choice(t) = &**l else { return Err(Exc::from("ДанныеВыбора: нужен СписокЗначений")) };
        let rows: Vec<(Value, String)> = t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, v) = &**r { let v = v.borrow(); Some((v[0].clone(), v[1].text())) } else { None }).collect();
        rows.into_iter().filter_map(|(v, t)| match v {
            Value::Ref(meta, id) => Some(if t.is_empty() { self.text(&Value::Ref(meta, id)).map(|text| Choice { meta, id, text }) } else { Ok(Choice { meta, id, text: t }) }),
            _ => None,
        }).collect::<Res<Vec<_>>>().map(Some)
    }
    /// Whether what is chosen still suits: the other field may have changed.
    pub fn suits(&self, w: &Wish, v: &Value) -> bool {
        let Value::Ref(m, id) = v else { return true };
        *id == [0; 16] || w.filter.iter().all(|(n, want)| {
            if !self.meta(*m).fields.iter().any(|f| f.low == *n) { return true }
            self.freely(|| self.get(v, n)).map_or(true, |x| want.iter().any(|y| y.eq(&x)))
        })
    }
    /// The first values: what is given to `Заполнить` for the fields that take it, what the module does, then what the configuration says for fields that are still empty.
    pub(crate) fn first_values(&self, o: &Rc<Obj>, m: usize, basis: Value, text: Value) -> Res<()> {
        let mut a = vec![basis.clone(), text.clone(), Value::Bool(true)];
        self.event(o, m, "обработказаполнения", &mut a)?;
        if !truth(&a[2])? { return Ok(()) }
        let v = Value::Obj(o.clone());
        if let Value::Obj(s) = &basis { if let Obj::Struct(s) = &**s { for n in s.borrow().iter().filter(|n| self.meta(m).manners.hears(&n.low)) { let _ = self.set(&v, &n.low, n.value.clone()); } } }
        // what the person has typed into a field that found nothing
        if let (Value::Str(t), Some(_)) = (&text, self.meta(m).field("наименование")) { if !t.is_empty() && empty(&self.get(&v, "наименование")?) { self.set(&v, "наименование", text.clone())? } }
        for f in &self.meta(m).fields {
            let Some(x) = f.rule.as_ref().and_then(|r| r.fill.as_ref()) else { continue };
            let now = self.get(&v, &f.low)?;
            if empty(&now) || matches!(now, Value::Bool(false)) { self.set(&v, &f.low, x.value(&self.cfg))? }
        }
        Ok(())
    }
    /// The first values of a new record: those of the filter it is made under, then those of the configuration.
    pub(crate) fn first_record(&self, r: &crate::objects::Record, m: usize, given: &Value) {
        let m = self.meta(m);
        if let Value::Obj(s) = given { if let Obj::Struct(s) = &**s { for n in s.borrow().iter().filter(|n| m.manners.hears(&n.low)) { let _ = self.row_set(r, &n.low, n.value.clone()); } } }
        for (k, f) in m.fields.iter().enumerate() {
            let Some(x) = f.rule.as_ref().and_then(|r| r.fill.as_ref()) else { continue };
            let bare = { let now = &r.fields.borrow()[k]; empty(now) || matches!(now, Value::Bool(false)) };
            if bare { let _ = self.row_set(r, &f.low, x.value(&self.cfg)); }
        }
    }
}

/// Fields of a form of the configuration.
impl Interp {
    /// Whether the user has this right to an object: `insert`, `view`.
    pub fn lets(&self, right: &str, m: usize) -> bool { self.can(right, m) }
    /// The configuration has its own form for choosing.
    pub fn own_choice(&self, m: usize) -> bool { !self.meta(m).forms[2].is_empty() || self.gives_choice(m) }
    /// What an element holds, with the rules of the form over those of the attribute.
    pub fn item_field(&self, o: &Rc<Obj>, item: usize) -> Option<(Field, bool)> {
        let (path, rule) = { let i = &crate::form::form(o).items.borrow()[item]; (i.path.clone(), i.rule.clone()) };
        let (mut f, edit) = self.path_field(o, &path)?;
        if let Some(r) = rule { f.rule = Some(Arc::new(r.over(f.rule.as_deref()))) }
        Some((f, edit))
    }
    /// The value a link leads to, from an element in a row of its table.
    fn linked(&self, o: &Rc<Obj>, item: usize, row: Option<usize>, p: &[String]) -> Option<Value> {
        let main = || self.main_value(o).ok();
        match p {
            [x] => main().and_then(|m| self.get(&m, x).ok()).or_else(|| self.path_value(o, x).ok()),
            [t, x] => {
                let table = row.and_then(|_| self.table_of(o, item)).map(|t| { let i = &crate::form::form(o).items.borrow()[t]; (i.low.clone(), i.path.clone()) });
                match (table, row) {
                    (Some((name, path)), Some(r)) if name == *t || path.rsplit('.').next() == Some(t) => { let c = self.path_value(o, &path).ok()?; let r = self.nth(&c, r).ok()??; self.get(&r, x).ok() }
                    _ => self.path_value(o, &format!("{t}.{x}")).ok(),
                }
            }
            _ => None,
        }
    }
    pub fn item_wish(&self, o: &Rc<Obj>, item: usize, row: Option<usize>, f: &Field) -> Wish { self.wish(f, &|p| self.linked(o, item, row, p)) }
    /// The heading of the element that must be filled first.
    pub fn item_first(&self, o: &Rc<Obj>, w: &Wish) -> Option<String> {
        let last = w.first.as_ref()?.last()?.clone();
        let k = crate::form::form(o).items.borrow().iter().position(|i| i.path.rsplit('.').next() == Some(&last));
        Some(k.map_or_else(|| crate::ui::label(&last), |k| self.title_of(o, k)))
    }
    /// After an element has changed: what depended on it and does not suit any more is taken away. Gives places and what was there.
    pub fn item_relink(&self, o: &Rc<Obj>, item: usize, row: Option<usize>) -> Vec<((usize, Option<usize>), String)> {
        let f = crate::form::form(o);
        let path = f.items.borrow()[item].path.clone();
        // without the main attribute, as links are kept
        let own: Vec<String> = path.split('.').map(String::from).collect();
        let ends = |p: &[String]| own.ends_with(p);
        let n = f.items.borrow().len();
        let mut gone = vec![];
        for k in (0..n).filter(|k| *k != item) {
            if f.items.borrow()[k].path.is_empty() || f.items.borrow()[k].gone { continue }
            let Some((x, true)) = self.item_field(o, k) else { continue };
            if x.ty.refs.is_empty() || !x.rule.as_ref().is_some_and(|r| r.links.iter().any(|l| l.clear && ends(&l.path))) { continue }
            let rows: Vec<Option<usize>> = match self.table_of(o, k) {
                None => vec![None],
                Some(t) if self.table_of(o, item) == Some(t) => vec![row],
                Some(t) => (0..self.count_rows(o, t).unwrap_or(0)).map(Some).collect(),
            };
            for r in rows {
                let Ok(v @ Value::Ref(m, id)) = self.show_value(o, k, r) else { continue };
                if id == [0; 16] || self.suits(&self.item_wish(o, k, r, &x), &v) { continue }
                let empty = if x.ty.refs.len() == 1 { Value::Ref(m, [0; 16]) } else { Value::Undefined };
                if self.put(o, k, r, empty).is_ok() { gone.push(((k, r), self.text(&v).unwrap_or_default())) }
            }
        }
        gone
    }
}
