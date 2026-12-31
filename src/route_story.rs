//! The story of one business process for the window that shows it: what is done, by whom and when, what goes on now, what certainly comes next.
//! It knows no more than its reader: tasks and fields he may not see are left out, and only the map itself is told.
use crate::interp::{Interp, Res};
use crate::meta::{child, Field, Kind};
use crate::objects::{Named, Obj, Rows};
use crate::route::{Point, Stand, Step};
use crate::ui::{asked, label, show_field, visible};
use crate::value::Value;
use std::collections::{HashSet, VecDeque};

pub type Id = [u8; 16];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Done, Now, Next }
/// A line of the story. `at`: when it was done, or since when it waits for a person; 0 is not known, and so is it with `term`. `times`: how many times the process went by. `task`: what may be opened.
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub point: usize, pub state: State, pub title: String, pub who: String, pub at: i64, pub term: i64, pub answer: Option<String>, pub times: u32, pub task: Option<(usize, Id)> }
/// `subject`: the document or another thing the process is about, with its name. `about`: its main fields in one line. `mine`: open tasks of the user who may execute them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Story { pub title: String, pub about: String, pub subject: Option<(usize, Id)>, pub started: i64, pub over: bool, pub rows: Vec<Row>, pub mine: Vec<((usize, Id), String)>, pub stand: Stand }
/// What is asked again and again of one process: it is found out once.
pub struct Teller { pub process: usize, pub id: Id, task: usize, who: Vec<Field>, term: bool, done: bool, performer: bool }

struct Task { id: Id, point: usize, done: bool, name: String, at: i64, term: i64, ended: i64, who: String, whose: Vec<(Value, String)> }

fn date(v: Option<&Value>) -> i64 { if let Some(Value::Date(d)) = v { *d } else { 0 } }
fn answer(p: &Point, port: i32) -> Option<String> {
    let k = p.ports.iter().position(|x| x.1 == port)?;
    Some(if p.step == Step::Condition { if k == 0 { t!("Да") } else { t!("Нет") }.into() } else { label(&p.ports[k].0) })
}
fn name(p: &Point) -> String { if p.title.is_empty() { label(&p.name) } else { p.title.clone() } }

impl Interp {
    /// Whether this user may see processes of the kind on their map.
    pub fn has_map(&self, process: usize) -> bool { self.route(process).is_some_and(|r| !r.0.points.is_empty()) && self.can("read", process) && self.can("view", process) }
    pub fn teller(&self, process: usize, id: Id) -> Res<Teller> {
        self.need("read", process)?;
        self.need("view", process)?;
        let m = self.meta(process);
        if self.route(process).is_none() { return Err(t!("У бизнес-процесса «{name}» нет карты маршрута", name = crate::write::show(m)).into()) }
        let task = m.chart.ok_or_else(|| t!("У бизнес-процесса «{name}» не указана задача", name = crate::write::show(m)))?;
        let o = self.meta(task);
        let t = crate::meta::read(&o.dir.with_extension("xml"))?;
        let d = roxmltree::Document::parse(&t).map_err(|x| format!("{}: {x}", o.name))?;
        let of = |n: roxmltree::Node, name: &str| child(n, "Properties").and_then(|p| child(p, name)).and_then(|c| c.text()).unwrap_or("").trim().to_string();
        let root = d.root_element().children().find(|n| n.is_element());
        let names: Vec<String> = root.and_then(|n| child(n, "ChildObjects")).iter().flat_map(|c| c.children()).filter(|n| n.tag_name().name() == "AddressingAttribute").map(|n| of(n, "Name").to_lowercase()).collect();
        let day = |n: &str| o.fields.iter().any(|f| f.low == n && f.ty.date && f.ty.count() == 1 && self.may(false, task, None, Some(f)));
        Ok(Teller { process, id, task, term: day("срокисполнения"), done: day("датаисполнения"), performer: root.is_some_and(|n| !of(n, "CurrentPerformer").is_empty()),
            who: names.iter().filter_map(|n| o.fields.iter().find(|f| f.low == *n)).filter(|f| self.may(false, task, None, Some(f))).cloned().collect() })
    }
    /// The process a task belongs to, when it has a map that may be shown.
    pub fn process_of(&self, task: usize, id: &Id) -> Option<(usize, Id)> {
        if self.meta(task).kind != Kind::Task { return None }
        let r = asked(self, &format!("ВЫБРАТЬ Т.БизнесПроцесс ИЗ Задача.{} КАК Т ГДЕ Т.Ссылка = &Это", self.meta(task).name), vec![this(task, id)]).ok()?;
        match r.rows.first()?.first()? { Value::Ref(m, id) if *id != [0; 16] && self.has_map(*m) => Some((*m, *id)), _ => None }
    }
    fn tasks_of(&self, t: &Teller) -> Res<Vec<Task>> {
        let o = self.meta(t.task);
        if !self.can("read", t.task) || !self.can("view", t.task) { return Ok(vec![]) }
        let Some((r, points)) = self.route(t.process) else { return Ok(vec![]) };
        let mut q = "ВЫБРАТЬ Т.Ссылка, Т.ТочкаМаршрута, Т.Выполнена, Т.Наименование, Т.Дата".to_string();
        q += if t.term { ", Т.СрокИсполнения" } else { ", НЕОПРЕДЕЛЕНО" };
        q += if t.done { ", Т.ДатаИсполнения" } else { ", НЕОПРЕДЕЛЕНО" };
        for (n, f) in t.who.iter().enumerate() { q += &format!(", Т.{} КАК Кто{n}, ПРЕДСТАВЛЕНИЕ(Т.{}) КАК Имя{n}", f.name, f.name) }
        q += &format!(" ИЗ Задача.{} КАК Т ГДЕ Т.БизнесПроцесс = &Это УПОРЯДОЧИТЬ ПО Т.Дата{}", o.name, if o.field("номер").is_some() { ", Т.Номер" } else { "" });
        let rows = asked(self, &q, vec![this(t.process, &t.id)])?;
        Ok(rows.rows.iter().filter_map(|x| {
            let (Value::Ref(_, id), Value::Ref(m, at)) = (&x[0], &x[1]) else { return None };
            let point = r.points.iter().position(|p| *m == points && p.id == *at)?;
            let whose: Vec<(Value, String)> = x[7..].chunks(2).filter(|c| !matches!(&c[0], Value::Ref(_, id) if *id == [0; 16]) && !matches!(c[0], Value::Undefined | Value::Null)).map(|c| (c[0].clone(), c[1].text().trim().to_string())).filter(|c| !c.1.is_empty()).collect();
            Some(Task { id: *id, point, done: matches!(x[2], Value::Bool(true)), name: x[3].text(), at: date(x.get(4)), term: date(x.get(5)), ended: date(x.get(6)), who: whose.first().map(|w| w.1.clone()).unwrap_or_default(), whose })
        }).collect())
    }
    /// Open tasks of the process that the user of this session is to do; without users all of them are his.
    fn mine(&self, t: &Teller, all: &[Task]) -> Vec<((usize, Id), String)> {
        if !self.can("execute", t.task) || !self.can("interactiveexecute", t.task) { return vec![] }
        let me: Vec<String> = self.access.user.borrow().as_ref().map(|u| [&u.name, &u.full].into_iter().filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_lowercase()).collect()).unwrap_or_default();
        // what the configuration itself says of its performers: groups and roles
        let told: HashSet<Id> = if me.is_empty() || !t.performer { HashSet::new() } else {
            let q = format!("ВЫБРАТЬ Т.Ссылка ИЗ Задача.{}.ЗадачиПоИсполнителю(, БизнесПроцесс = &Это И НЕ Выполнена) КАК Т", self.meta(t.task).name);
            asked(self, &q, vec![this(t.process, &t.id)]).map(|r| r.rows.iter().filter_map(|x| if let Value::Ref(_, id) = x[0] { Some(id) } else { None }).collect()).unwrap_or_default()
        };
        let named = |w: &(Value, String)| me.contains(&w.1.to_lowercase()) && match &w.0 { Value::Str(_) => true, Value::Ref(m, _) => matches!(self.meta(*m).low.as_str(), "пользователи" | "users") && self.meta(*m).kind == Kind::Catalog, _ => false };
        all.iter().filter(|x| !x.done && (me.is_empty() || told.contains(&x.id) || x.whose.iter().any(named))).map(|x| ((t.task, x.id), x.name.clone())).collect()
    }
    pub fn story(&self, t: &Teller) -> Res<Story> {
        let Some((r, _)) = self.route(t.process) else { return Ok(Story::default()) };
        let stand = self.way_of(t.process, &t.id)?;
        let (own, fields) = self.shown_fields(t.process, &t.id, &["Дата", "Завершен"])?.ok_or(t!("Бизнес-процесс не найден или недоступен"))?;
        let tasks = self.tasks_of(t)?;
        let mut rows: Vec<Row> = vec![];
        let row = |k: usize, state: State| Row { point: k, state, title: name(&r.points[k]), who: String::new(), at: 0, term: 0, answer: None, times: 1, task: None };
        let of_tasks = |v: &[&Task], state: State, times: u32, at: i64| -> Vec<Row> { v.iter().map(|x| Row { title: if v.len() > 1 && !x.name.is_empty() { x.name.clone() } else { name(&r.points[x.point]) }, who: x.who.clone(), at: if state == State::Now { x.at } else if x.ended != 0 { x.ended } else { at }, term: x.term, times, task: Some((t.task, x.id)), ..row(x.point, state) }).collect() };
        let done = |k: usize| tasks.iter().filter(|x| x.point == k && x.done).collect::<Vec<_>>();
        for (k, times, at) in &stand.passed {
            let p = &r.points[*k];
            match p.step {
                Step::Start | Step::Split | Step::Join => {}
                Step::Task | Step::Nested if !done(*k).is_empty() => {
                    // of a point that was passed several times the last tasks are told
                    let v = done(*k);
                    let last = v.len().div_ceil((*times).max(1) as usize);
                    rows.extend(of_tasks(&v[v.len() - last..], State::Done, *times, *at));
                }
                Step::Condition | Step::Switch => {
                    // when the way went to both sides at different times, the last answer is not known
                    let v: Vec<i32> = stand.lines.iter().map(|l| &r.lines[*l]).filter(|l| l.from == *k).map(|l| l.port).collect::<HashSet<_>>().into_iter().collect();
                    rows.push(Row { who: p.hint.clone(), at: *at, times: *times, answer: if let [port] = v[..] { answer(p, port) } else { None }, ..row(*k, State::Done) })
                }
                _ => rows.push(Row { at: *at, times: *times, ..row(*k, State::Done) }),
            }
        }
        rows.sort_by_key(|x| x.at);
        // some of the tasks of a point are done, others are not
        for k in stand.open.iter().collect::<HashSet<_>>() { if !stand.passed.iter().any(|p| p.0 == *k) { rows.extend(of_tasks(&done(*k), State::Done, 1, 0)) } }
        let mut seen = HashSet::new();
        for k in &stand.open {
            if !seen.insert(*k) { continue }
            let v: Vec<&Task> = tasks.iter().filter(|x| x.point == *k && !x.done).collect();
            if v.is_empty() { rows.push(row(*k, State::Now)) } else { rows.extend(of_tasks(&v, State::Now, 1, 0)) }
        }
        let over = matches!(own[1], Value::Bool(true));
        if !over { rows.extend(ahead(r, &stand).into_iter().map(|k| row(k, State::Next))) }
        let subject = self.subject(t.process, &fields);
        let (title, about) = match &subject { Some((v, f)) => (self.short_name(v)?, self.main_line(f)), None => (self.short_name(&Value::Ref(t.process, t.id))?, self.main_line(&fields)) };
        let started = stand.passed.iter().find(|p| r.points[p.0].step == Step::Start).map_or(0, |p| p.2);
        Ok(Story { title, about, subject: subject.and_then(|s| if let Value::Ref(m, id) = s.0 { Some((m, id)) } else { None }), started: if started == 0 { date(own.first()) } else { started }, over, rows, mine: self.mine(t, &tasks), stand })
    }
    /// «Продажа №125» for what is known by a number, unless the configuration says how it is called.
    fn short_name(&self, v: &Value) -> Res<String> {
        let Value::Ref(m, id) = v else { return self.text(v) };
        let o = self.meta(*m);
        if !matches!(o.kind, Kind::Document | Kind::Process) || o.field("номер").is_none() || self.has_own_text(*m) { return self.text(v) }
        let n = self.shown_fields(*m, id, &["Номер"])?.and_then(|x| Some(x.0.first()?.text())).unwrap_or_default();
        let n = n.trim().trim_start_matches('0');
        if n.is_empty() { self.text(v) } else { Ok(format!("{} №{n}", crate::ui::title(self, *m))) }
    }
    /// These standard fields of a thing and the attributes that the user may see; nothing when he may not see the thing itself.
    #[allow(clippy::type_complexity)]
    fn shown_fields(&self, m: usize, id: &Id, first: &[&str]) -> Res<Option<(Vec<Value>, Vec<(Field, Value)>)>> {
        let o = self.meta(m);
        if !o.kind.stored() || !self.can("read", m) || !self.can("view", m) { return Ok(None) }
        let own: Vec<&Field> = o.fields.iter().filter(|f| f.role != crate::meta::Role::Std && visible(f) && self.may(false, m, None, Some(f))).collect();
        let q: Vec<String> = std::iter::once("Т.Ссылка".to_string()).chain(first.iter().map(|n| format!("Т.{n}"))).chain(own.iter().map(|f| format!("Т.{}", f.name))).collect();
        let r: Rows = asked(self, &format!("ВЫБРАТЬ {} ИЗ {}.{} КАК Т ГДЕ Т.Ссылка = &Это", q.join(", "), o.kind.ru(), o.name), vec![this(m, id)])?;
        Ok(r.rows.into_iter().next().map(|mut x| { let rest = x.split_off(1 + first.len()); x.remove(0); (x, own.into_iter().cloned().zip(rest).collect()) }))
    }
    /// The thing the process is about: what is called so, else the first document; with its own fields.
    #[allow(clippy::type_complexity)]
    fn subject(&self, process: usize, f: &[(Field, Value)]) -> Option<(Value, Vec<(Field, Value)>)> {
        let doc = |m: usize| self.meta(m).kind == Kind::Document;
        let called = ["предмет", "основание"].iter().filter_map(|n| f.iter().find(|x| x.0.low == *n));
        called.chain(f.iter().filter(|x| x.0.ty.refs.iter().any(|m| doc(*m)) && matches!(x.1, Value::Ref(m, _) if doc(m)))).find_map(|(_, v)| match v {
            Value::Ref(m, id) if *id != [0; 16] && *m != process => Some((v.clone(), self.shown_fields(*m, id, &[]).ok()??.1)),
            _ => None,
        })
    }
    /// With whom and for how much; of a thing without them, its first fields.
    fn main_line(&self, f: &[(Field, Value)]) -> String {
        let full = |v: &Value| match v { Value::Ref(_, id) => *id != [0; 16], Value::Num(n) => !n.is_zero(), Value::Date(d) => *d != 0, Value::Str(s) => !s.trim().is_empty() && s.chars().count() <= 60, _ => false };
        let f: Vec<&(Field, Value)> = f.iter().filter(|x| full(&x.1)).collect();
        let num = |x: &&&(Field, Value)| matches!(x.1, Value::Num(_));
        let mut v: Vec<&(Field, Value)> = f.iter().find(|x| matches!(x.1, Value::Ref(m, _) if self.meta(m).kind == Kind::Catalog)).into_iter().chain(f.iter().filter(num).find(|x| x.0.low.contains("сумма")).or(f.iter().find(num))).copied().collect();
        if v.is_empty() { v = f.into_iter().take(2).collect() }
        v.iter().map(|(f, v)| show_field(self, v, &f.ty)).map(|t| t.strip_suffix(",00").map_or(t.clone(), String::from)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
    }
    /// Whom the map itself names for the tasks of a point.
    pub fn addressed(&self, p: &Point) -> String { p.address.iter().filter_map(|(_, (ty, v))| self.text(&crate::form::literal(&self.cfg, ty, v)).ok()).find(|t| !t.trim().is_empty() && !t.starts_with('<')).unwrap_or_default() }
    /// `ВыполнитьЗадачу` for a task that a person has pressed in a window.
    pub fn do_task(&self, task: usize, id: Id) -> Res<()> {
        if self.meta(task).kind != Kind::Task { return Err(t!("Это не задача").into()) }
        self.need("interactiveexecute", task)?;
        let o = self.new_data(task, Some(id))?;
        let Obj::Data(d) = &*o else { return Ok(()) };
        self.execute_task(&o, d).map_err(|x| t!("Задача не выполнена. {x}", x).into())
    }
}
fn this(m: usize, id: &Id) -> Named { Named { name: "Это".into(), low: "это".into(), value: Value::Ref(m, *id) } }
/// Points that will be reached whatever is answered: up to the first condition on each way, and that one too. Before the start it is counted from there.
fn ahead(r: &crate::route::Route, s: &Stand) -> Vec<usize> {
    let mut queue: VecDeque<usize> = s.open.iter().chain(&s.waits).copied().collect();
    if queue.is_empty() && s.passed.is_empty() { queue.extend((0..r.points.len()).filter(|k| r.points[*k].step == Step::Start)) }
    let (mut seen, mut out): (HashSet<usize>, Vec<usize>) = (queue.iter().copied().collect(), vec![]);
    while let Some(k) = queue.pop_front() {
        for l in r.lines.iter().filter(|l| l.from == k) {
            if !seen.insert(l.to) { continue }
            match r.points[l.to].step { Step::Split | Step::Join => queue.push_back(l.to), Step::End | Step::Start => {} Step::Condition | Step::Switch => out.push(l.to), _ => { out.push(l.to); queue.push_back(l.to) } }
        }
    }
    out
}
