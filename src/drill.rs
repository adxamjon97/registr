//! `Расшифровка`: the documents that make up a number of a report. The data of the report are read again with the groups of the number as filters; the query is changed to give the document of each row.
use super::*;
use crate::report::{Doc, Drill};

/// How many documents go to the window; the count and the total are of all of them.
const DOCS: usize = 1000;
/// More groups than this are not put into the query: the rows are chosen here.
const PUSH: usize = 200;
type Ref = (usize, [u8; 16]);
/// Fields that tell more about a document: references, a quantity, dates.
#[derive(Default)]
struct Rich { refs: Vec<String>, count: Option<String>, dates: Vec<String> }

fn none(k: Key) -> Key { if matches!(k, Key::Null) { Key::None } else { k } }
/// A part of a date or a counted field: no query has it as it is.
fn dated(p: &str) -> bool { [".частидат.", ".dateparts.", ".началапериодов.", ".beginofperiods."].iter().any(|w| p.contains(w)) }
fn close(a: Option<Decimal>, b: Option<Decimal>) -> bool { match (a, b) { (Some(a), Some(b)) => (a - b).abs() < Decimal::new(1, 5), (a, b) => a.is_none() && b.is_none() } }
/// Fields that are grouped by their hierarchy: a group has all that is under its value.
fn trees(items: &[Value], out: &mut HashSet<String>) {
    for p in items.iter().filter_map(part_of).filter(|p| p.used()) {
        for f in p.inside("полягруппировки").iter().filter_map(part_of) { if matches!(f.str("типгруппировки").as_str(), "Иерархия" | "ТолькоИерархия") { out.extend(path_of(&f.at("поле")).map(|p| p.to_lowercase())) } }
        for low in ["структура", "строки", "колонки", "точки", "серии"] { trees(&p.inside(low), out) }
    }
}
/// Fields that settings choose under a title of their own.
fn titled(v: &Value, title: &str) -> Option<String> {
    let p = part_of(v).filter(|p| p.used())?;
    if p.kind == "ВыбранноеПолеКомпоновкиДанных" && p.str("заголовок") == title { return path_of(&p.at("поле")) }
    let props: Vec<Value> = p.props.borrow().iter().map(|n| n.value.clone()).collect();
    props.iter().chain(&p.list()).find_map(|x| titled(x, title))
}

impl Run<'_> {
    /// A resource by its title or its path.
    fn resource(&self, s: &Part, set: &Part, whole: &BTreeMap<String, String>, sum: &str) -> Res<String> {
        let low = sum.to_lowercase();
        if self.is_sum(&low) { return Ok(low) }
        let own = set.props.borrow().iter().find_map(|n| titled(&n.value, sum)).map(|p| p.to_lowercase()).filter(|p| self.is_sum(p));
        let mut names = s.inside("поляитога").iter().filter_map(part_of).map(|t| t.str("путькданным")).collect::<Vec<_>>();
        names.extend(whole.values().cloned());
        own.or_else(|| names.into_iter().find(|n| self.is_sum(&n.to_lowercase()) && self.title(&n.to_lowercase(), n) == sum).map(|n| n.to_lowercase())).ok_or_else(|| format!("Расшифровка: в отчёте нет показателя «{sum}»").into())
    }
    /// The number needs rows that are not in its own group: a share of the whole report.
    fn wide(&self, low: &str, deep: u8) -> bool {
        if share(low).is_some() || deep > 5 { return true }
        let mut y = false;
        for (_, q) in self.totals.get(low).into_iter().flatten() {
            query::walk(q, &mut |q| match q {
                Q::Func(f, ..) => { let f = ru(f); y |= f.starts_with("вычислить") || matches!(f, "групповаяобработка" | "местовпорядке" | "классификацияabc") }
                Q::Path(p) => { let f = p.iter().map(|s| &*s.low).collect::<Vec<_>>().join("."); if f != low && self.is_sum(&f) { y |= self.wide(&f, deep + 1) } }
                _ => {}
            });
        }
        y
    }
    /// The keys as elements of a filter. It may let more through than it should: the rows are checked again.
    fn pushed(&self, keys: &[Chain], tree: &HashSet<String>) -> Vec<Value> {
        let one = |p: &str, v: &Plain| {
            if *v == Plain::None || dated(p) || is_user(p) || prefix(p, |x| self.calc.contains_key(x).then_some(())).is_some() { return None }
            let e = Part::new("ЭлементОтбораКомпоновкиДанных");
            let x = part_of(&e)?;
            x.put("левоезначение", sys("ПолеКомпоновкиДанных", p));
            x.put("видсравнения", sys("ВидСравненияКомпоновкиДанных", if tree.contains(p) && matches!(v, Plain::Ref(..)) { "ВИерархии" } else { "Равно" }));
            x.put("правоезначение", v.value());
            Some(e)
        };
        let group = |kind: &str, v: Vec<Value>| { let g = Part::new("ГруппаЭлементовОтбораКомпоновкиДанных"); if let Some(p) = part_of(&g) { p.put("типгруппы", sys("ТипГруппыЭлементовОтбораКомпоновкиДанных", kind)); *p.items.borrow_mut() = v } g };
        let mut all: Vec<Vec<Value>> = keys.iter().map(|k| k.iter().filter_map(|(p, v)| one(p, v)).collect()).collect();
        // one that filters nothing lets everything through
        if keys.len() > PUSH || all.iter().any(Vec::is_empty) { return vec![] }
        if all.len() == 1 { return all.remove(0) }
        vec![group("ГруппаИли", all.into_iter().map(|v| group("ГруппаИ", v)).collect())]
    }
    /// Which rows belong to any of the keys, just as the groups of the report take them.
    fn belong(&self, keys: &[&[(String, Plain)]], tree: &HashSet<String>, rows: &[usize]) -> Res<Vec<usize>> {
        let mut kinds: Vec<(Vec<&str>, HashSet<Vec<Key>>)> = vec![];
        for k in keys {
            let (paths, v): (Vec<&str>, Vec<Key>) = k.iter().map(|(p, v)| (p.as_str(), none(Key::of(&v.value())))).unzip();
            match kinds.iter_mut().find(|x| x.0 == paths) { Some(x) => { x.1.insert(v); } None => kinds.push((paths, HashSet::from([v]))) }
        }
        let mut above: HashMap<Key, Rc<Vec<Key>>> = HashMap::default();
        let mut out = vec![];
        for r in rows {
            let mut yes = false;
            for (paths, want) in &kinds {
                let v = paths.iter().map(|p| self.field(p, &[], Some(*r))).collect::<Res<Vec<_>>>()?;
                if !paths.iter().any(|p| tree.contains(*p)) { yes = want.contains(&v.iter().map(|v| none(Key::of(v))).collect::<Vec<_>>()) } else {
                    let mut near = vec![];
                    for (p, v) in paths.iter().zip(&v) {
                        let k = none(Key::of(v));
                        if !tree.contains(*p) { near.push(Rc::new(vec![k])); continue }
                        if let Some(x) = above.get(&k) { near.push(x.clone()); continue }
                        let (mut up, mut at) = (vec![k.clone()], v.clone());
                        while let (Value::Ref(..), true) = (&at, up.len() < 50) { at = match self.i.get(&at, "родитель") { Ok(x) if !empty(&x) => x, _ => break }; up.push(Key::of(&at)) }
                        let up = Rc::new(up);
                        above.insert(k, up.clone());
                        near.push(up);
                    }
                    yes = want.iter().any(|w| w.iter().zip(&near).all(|(k, n)| n.contains(k)));
                }
                if yes { break }
            }
            if yes { out.push(*r) }
        }
        Ok(out)
    }
    /// The scopes the number is counted in: the report, then the groups of its key.
    fn around(&self, keys: &[Chain], tree: &HashSet<String>) -> Res<Vec<Scope>> {
        let mut out = vec![Scope { rows: Rc::new((0..self.raw.rows.len()).collect()), ..Default::default() }];
        let mut add = |keys: &[&[(String, Plain)]], fields: Vec<String>| -> Res<()> { let rows = self.belong(keys, tree, &out[out.len() - 1].rows)?; out.push(Scope { fields: Rc::new(fields), rows: Rc::new(rows), ..Default::default() }); Ok(()) };
        match keys {
            [] => {}
            [k] => for n in 0..k.len() { add(&[&k[..=n]], vec![k[n].0.clone()])? },
            _ if keys.iter().any(Vec::is_empty) => {}
            _ => add(&keys.iter().map(|k| &k[..]).collect::<Vec<_>>(), keys[0].iter().map(|k| k.0.clone()).collect())?,
        }
        Ok(out)
    }
    fn amount(&self, low: &str, sc: &[Scope]) -> Res<Option<Decimal>> { Ok(if let Value::Num(n) = self.total(low, sc)? { Some(n) } else { None }) }
    /// What else the data sets have to tell. The types are asked of the database, no rows are read.
    fn rich(&mut self, s: &Part, external: &Value, used: &HashSet<String>) -> Rich {
        let (mut need, mut order) = (BTreeMap::new(), vec![]);
        let mut sets = s.inside("наборыданных");
        while let Some(d) = sets.pop() {
            let Some(d) = part_of(&d) else { continue };
            sets.extend(d.inside("элементы"));
            for f in d.inside("поля").iter().filter_map(part_of) { let p = { let p = f.str("путькданным"); if p.is_empty() { f.str("поле") } else { p } }; if !p.is_empty() && !p.contains('.') { let low = p.to_lowercase(); if !order.contains(&low) { order.push(low.clone()) } need.insert(low, p); } }
        }
        self.i.db.dry.set(true);
        let r = self.read_data(s, need, vec![], external, used.clone(), false, None);
        self.i.db.dry.set(false);
        let mut out = Rich::default();
        if r.is_err() { return out }
        for low in order {
            let Some(t) = self.cols.get(&low).map(|c| &self.raw.cols[*c].1) else { continue };
            if !t.refs.is_empty() { if out.refs.len() < 6 && t.refs.iter().all(|m| self.i.cfg.objects[*m].kind.stored()) { out.refs.push(low) } } else if t.date { out.dates.push(low) } else if t.num.is_some() && out.count.is_none() && (low.contains("колич") || low.contains("quantity")) { out.count = Some(low) }
        }
        out
    }
    pub(super) fn drill(&mut self, s: &Part, set: &Part, external: &Value, used: &HashSet<String>, keys: &[Chain], sum: &str) -> Res<Drill> {
        let (whole, filter) = asked(set);
        let low = self.resource(s, set, &whole, sum)?;
        let mut tree = HashSet::new();
        trees(&set.inside("структура"), &mut tree);
        let mut few = BTreeMap::new();
        for f in &filter { fields_in(f, &mut few) }
        for (p, _) in keys.iter().flatten() { few.entry(p.clone()).or_insert_with(|| whole.get(p).cloned().unwrap_or_else(|| p.clone())); }
        let mut whole = whole;
        for (p, n) in &few { whole.entry(p.clone()).or_insert_with(|| n.clone()); }
        let mut all = filter.clone();
        if !self.wide(&low, 0) { all.extend(self.pushed(keys, &tree)) }
        let rich = self.rich(s, external, used);
        // the number as the report has it: what is found must give the same
        self.read_data(s, whole.clone(), all.clone(), external, used.clone(), false, None)?;
        let sc = self.around(keys, &tree)?;
        if sc.last().is_none_or(|s| s.rows.is_empty()) { return Ok(Drill::default()) }
        let number = self.amount(&low, &sc)?;
        let with = |need: &BTreeMap<String, String>, more: &[&[String]]| { let mut n = need.clone(); for f in more.iter().copied().flatten() { n.entry(f.clone()).or_insert_with(|| f.clone()); } n };
        let count = rich.count.clone().into_iter().collect::<Vec<_>>();
        let full = with(&whole, &[&rich.refs, &count]);
        for (need, trace) in [(full.clone(), true), (with(&few, &[&rich.refs, &count]), true), (few, true), (with(&full, &[&rich.dates]), false), (whole, false)] {
            // an error here only means that the number cannot be found in this way
            let r = (|| {
                self.read_data(s, need, all.clone(), external, used.clone(), trace, None)?;
                self.flat = trace;
                let sc = self.around(keys, &tree)?;
                if !close(self.amount(&low, &sc)?, number) { return Ok(None) }
                let doc = if trace { Some(query::DOC.to_lowercase()) } else { self.document() };
                let some = |c: &String| self.cols.get(c).is_some_and(|c| sc.last().is_some_and(|s| s.rows.iter().any(|r| matches!(self.raw.rows[*r][*c], Value::Ref(..)) && !empty(&self.raw.rows[*r][*c]))));
                let doc = doc.filter(some);
                if trace && doc.is_none() { return Ok(None) }
                self.documents(&low, &sc, doc.as_deref(), &rich).map(Some)
            })();
            self.flat = false;
            match r { Ok(Some(d)) => return Ok(d), Ok(None) => {} Err(x) if crate::db::stopped(&x.text) => return Err(x), Err(_) => self.i.db.go_on()? }
        }
        Err(t!("Расшифровка: не удалось найти записи этого числа").into())
    }
    /// A field of the data that is a document.
    fn document(&self) -> Option<String> {
        let mut v: Vec<&String> = self.raw.cols.iter().filter(|c| !c.1.refs.is_empty() && c.1.refs.iter().all(|m| self.i.meta(*m).kind.numbered())).map(|c| &c.0).collect();
        v.sort_by_key(|n| !matches!(n.as_str(), "регистратор" | "recorder" | "ссылка" | "документ"));
        v.first().map(|n| n.to_string())
    }
    /// Dates and numbers of documents: a query for many of them. Those the user may not see are not there.
    fn heads(&self, ids: &[Ref]) -> Res<HashMap<Ref, (i64, String)>> {
        let (mut kinds, mut out) = (BTreeMap::<usize, Vec<Value>>::new(), HashMap::default());
        for (m, id) in ids { kinds.entry(*m).or_default().push(Value::Ref(*m, *id)) }
        for (m, v) in kinds {
            let o = self.i.meta(m);
            if !o.kind.numbered() { continue }
            for part in v.chunks(500) {
                let p = Rc::new(Obj::Struct(RefCell::new(vec![named("Список", array(part.to_vec()))])));
                match self.i.leniently(|| self.i.query(&format!("ВЫБРАТЬ Д.Ссылка, Д.Дата, Д.Номер ИЗ {}.{} КАК Д ГДЕ Д.Ссылка В (&Список)", o.kind.ru(), o.name), &p)) {
                    Ok(mut r) => for r in r.pop().unwrap_or_default().rows { if let [Value::Ref(m, id), Value::Date(d), n] = &r[..] { out.insert((*m, *id), (*d, self.i.text(n)?.trim().to_string())); } },
                    Err(x) if crate::db::stopped(&x.text) => return Err(x),
                    Err(_) => break,
                }
            }
        }
        Ok(out)
    }
    /// Puts the rows of the number together by documents; without them each row is one of its own.
    fn documents(&self, low: &str, sc: &[Scope], doc: Option<&str>, rich: &Rich) -> Res<Drill> {
        struct Found { of: Option<Ref>, rows: Rc<Vec<usize>>, sum: Decimal, date: Option<i64>, title: String }
        let cur = sc.last().ok_or("нет данных")?;
        let raw = |r: usize, c: &str| self.cols.get(c).map_or(&Value::Null, |c| &self.raw.rows[r][*c]);
        let mut groups: Vec<(Option<Ref>, Vec<usize>)> = vec![];
        let mut at = HashMap::default();
        for r in cur.rows.iter() {
            let Some(c) = doc else { groups.push((None, vec![*r])); continue };
            let of = match raw(*r, c) { v @ Value::Ref(m, id) if !empty(v) => Some((*m, *id)), _ => None };
            let k = *at.entry(of).or_insert_with(|| { groups.push((of, vec![])); groups.len() - 1 });
            groups[k].1.push(*r);
        }
        let mut v = vec![];
        let mut s = sc.to_vec();
        s.push(Scope::default());
        for (of, rows) in groups {
            let rows = Rc::new(rows);
            if let Some(x) = s.last_mut() { *x = Scope { fields: cur.fields.clone(), rows: rows.clone(), ..Default::default() } }
            v.push(Found { of, rows, sum: self.amount(low, &s)?.unwrap_or_default(), date: None, title: String::new() });
        }
        // what brought nothing is not shown, unless nothing did
        if v.iter().any(|x| !x.sum.is_zero()) { v.retain(|x| !x.sum.is_zero()) }
        let heads = self.heads(&v.iter().filter_map(|x| x.of).collect::<Vec<_>>())?;
        for x in &mut v {
            match x.of {
                Some(of) => {
                    let o = self.i.meta(of.0);
                    x.title = if o.synonym.is_empty() { o.name.clone() } else { o.synonym.clone() };
                    // one that is hidden from the user cannot be opened
                    match heads.get(&of) { Some((d, n)) => { x.date = Some(*d); if !n.is_empty() { x.title = format!("{} {n}", x.title) } } None => x.of = None }
                }
                None => x.date = rich.dates.iter().find_map(|c| if let Value::Date(d) = raw(x.rows[0], c) { Some(*d).filter(|d| *d != 0) } else { None }),
            }
        }
        v.sort_by(|a, b| (a.date.is_none(), a.date, &a.title).cmp(&(b.date.is_none(), b.date, &b.title)));
        let (total, count) = (self.amount(low, sc)?.unwrap_or_default(), v.len());
        v.truncate(DOCS);
        // a field that differs within a document is told with its rows, like a product is; the others are told once
        let goods: Vec<&String> = rich.refs.iter().filter(|c| ["товар", "номенклатур", "продукц", "материал", "услуг", "product", "goods", "item"].iter().any(|w| c.contains(w)) || doc.is_some() && v.iter().any(|x| x.rows.iter().any(|r| !raw(*r, c).eq(raw(x.rows[0], c))))).collect();
        let mut docs = vec![];
        for x in v {
            let told = |r: usize, list: &[&String]| -> Res<Vec<String>> { let mut out = vec![]; for c in list { let v = raw(r, c); if !empty(v) && !matches!((v, x.of), (Value::Ref(m, id), Some(of)) if (*m, *id) == of) { out.push(self.show(v)?) } } Ok(out) };
            let rest: Vec<&String> = rich.refs.iter().filter(|c| !goods.contains(c)).collect();
            let mut note = told(x.rows[0], &rest)?;
            let mut names = HashMap::default();
            let mut parts: Vec<(String, Vec<usize>)> = vec![];
            for r in x.rows.iter() { let t = told(*r, &goods)?.join(", "); let k = *names.entry(t.clone()).or_insert_with(|| { parts.push((t, vec![])); parts.len() - 1 }); parts[k].1.push(*r) }
            let mut detail = vec![];
            for (t, rows) in parts.iter().take(2) {
                let n = match &rich.count { Some(c) => { let mut n = Decimal::ZERO; for r in rows { if let Value::Num(x) = raw(*r, c) { n += x } } value::num_text(n.normalize(), None, "\u{a0}", ",") } None => String::new() };
                // no product to name: what the quantity is of says its title
                detail.push(match (t.is_empty(), n.is_empty()) { (false, false) => format!("{t}, {n}"), (true, false) => format!("{}: {n}", self.title(rich.count.as_deref().unwrap_or(""), t!("Количество"))), _ => t.clone() });
            }
            if parts.len() > 2 { detail.push(t!("ещё {n}", n = parts.len() - 2)) }
            let title = if !x.title.is_empty() { x.title } else if doc.is_some() { t!("Без документа").into() } else if note.is_empty() { t!("Запись").into() } else { note.remove(0) };
            docs.push(Doc { link: x.of.map_or(Plain::None, |(m, id)| Plain::Ref(m, id)), title, date: x.date, note: note.join(", "), detail: detail.join("; "), sum: x.sum });
        }
        Ok(Drill { total, count, docs })
    }
}
