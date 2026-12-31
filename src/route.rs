//! The map of a business process: `BusinessProcesses/X/Ext/Flowchart.xml` is read as it is, `Старт` and `ВыполнитьЗадачу` lead the process along it.
//! Where a process stands is said by its tasks that are not executed yet; only joins that wait are kept apart, in a note of the base together with the lines that were passed.
//! A join waits for as long as anything that still goes may come to it: so a branch that a condition has led aside does not hold it for ever.
//! The points are values of a hidden object `ТочкаМаршрутаБизнесПроцесса.X`, much like those of an enumeration.
use crate::interp::{Exc, Interp, Res};
use crate::meta::{child, txt, uuid, Config, Kind};
use crate::objects::{Data, Named, Obj};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

type N<'a, 'b> = roxmltree::Node<'a, 'b>;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step { Start, Task, Condition, Switch, Split, Join, Action, Nested, End }
/// `ports`: for a condition those of yes and no, for a choice the names of its ways with their ports. `address`: what the tasks of the point get, `Исполнитель` and its value. `at`: left, top, right, bottom.
#[derive(Clone, Debug)]
pub struct Point { pub step: Step, pub name: String, pub title: String, pub id: [u8; 16], pub text: String, pub hint: String, pub nested: String, pub ports: Vec<(String, i32)>, pub address: Vec<(String, Literal)>, pub events: Vec<(String, String)>, pub at: [i32; 4] }
/// A value of the map as it is written: its type and its text. It is made a value when it is asked for, for the configuration is shared by threads.
pub type Literal = (String, String);
/// A line between two points, by their numbers.
#[derive(Clone, Debug)]
pub struct Line { pub from: usize, pub port: i32, pub to: usize, pub into: i32, pub title: String, pub way: Vec<[i32; 2]> }
#[derive(Clone, Debug, Default)]
pub struct Route { pub points: Vec<Point>, pub lines: Vec<Line> }
/// Where a process stands: how many times each point was passed and when it was the last time, tasks that wait, joins that wait, lines that were passed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand { pub passed: Vec<(usize, u32, i64)>, pub open: Vec<usize>, pub waits: Vec<usize>, pub lines: Vec<usize> }

const STEPS: [(&str, Step); 11] = [("Start", Step::Start), ("Activity", Step::Task), ("Condition", Step::Condition), ("Switch", Step::Switch), ("Split", Step::Split), ("Join", Step::Join), ("Processing", Step::Action), ("SubBusinessProcess", Step::Nested), ("NestedBusinessProcess", Step::Nested), ("BusinessProcess", Step::Nested), ("Completion", Step::End)];
/// A map that has no point to go to and no task to wait for goes round without end.
const MOST: usize = 10_000;

impl Route {
    pub(crate) fn read(cfg: &Config, root: N) -> Route { Route::read_in(&|n| cfg.say(n), root) }
    /// `say`: a text in several languages as it is shown.
    pub(crate) fn read_in(say: &dyn Fn(N) -> String, root: N) -> Route {
        let mut r = Route::default();
        let of = |x: N, t: &str| child(x, t).map(say).unwrap_or_default();
        let items: Vec<N> = child(root, "Items").iter().flat_map(|c| c.children()).filter(|c| c.is_element()).collect();
        for x in &items {
            let (Some(step), Some(p)) = (STEPS.iter().find(|s| s.0 == x.tag_name().name()).map(|s| s.1), child(*x, "Properties")) else { continue };
            let port = |t: &str| txt(p, t).parse().unwrap_or(0);
            let ports = match step {
                Step::Condition => vec![(String::new(), port("TruePortIndex")), (String::new(), port("FalsePortIndex"))],
                // the ways of a choice: any element that has a name and a port, for no dump with one was at hand
                Step::Switch => p.descendants().filter(|c| *c != p).filter_map(|c| Some((txt(c, "Name"), txt(c, "PortIndex").parse().ok()?))).collect(),
                _ => vec![],
            };
            let address = child(p, "AddressingAttributes").iter().flat_map(|a| a.children()).filter_map(|a| {
                let v = child(a, "Value")?;
                let ty = v.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type"))?.rsplit(':').next()?.to_string();
                Some((a.attribute("ref")?.rsplit('.').next()?.to_string(), (ty, v.text().unwrap_or("").trim().to_string())))
            }).collect();
            let events = child(*x, "Events").iter().flat_map(|e| e.children()).filter_map(|e| Some((e.attribute("name")?.to_string(), e.text()?.trim().to_lowercase()))).filter(|e| !e.1.is_empty()).collect();
            let nested = p.children().filter_map(|c| c.text()).find_map(|t| t.trim().strip_prefix("BusinessProcess.")).unwrap_or("").to_string();
            let at = child(p, "Location").map(|l| ["left", "top", "right", "bottom"].map(|a| l.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) as i32)).unwrap_or_default();
            r.points.push(Point { step, name: txt(p, "Name"), title: of(p, "Title"), id: x.attribute("uuid").and_then(uuid).unwrap_or_default(), text: or_words(say, p, "TaskDescription"), hint: or_words(say, p, "Explanation"), nested, ports, address, events, at });
        }
        for x in items.iter().filter(|x| x.tag_name().name() == "ConnectionLine") {
            let Some(p) = child(*x, "Properties") else { continue };
            let end = |t: &str| child(p, "Connect").and_then(|c| child(c, t)).and_then(|e| Some((r.points.iter().position(|p| p.name == txt(e, "Item"))?, txt(e, "PortIndex").parse().unwrap_or(0))));
            // a line to a decoration leads nowhere
            let (Some(a), Some(b)) = (end("From"), end("To")) else { continue };
            let way = child(p, "PivotPoints").iter().flat_map(|c| c.children()).filter_map(|c| Some(["x", "y"].map(|a| c.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) as i32)).filter(|_| c.is_element())).collect();
            r.lines.push(Line { from: a.0, port: a.1, to: b.0, into: b.1, title: of(p, "Title"), way });
        }
        r
    }
    /// The points a line goes through, bent by a person or by itself.
    pub fn way(&self, l: usize) -> Vec<[i32; 2]> {
        if self.lines[l].way.len() > 1 { self.lines[l].way.clone() } else { self.own_way(l) }
    }
    /// The way a line takes by itself.
    pub(crate) fn own_way(&self, l: usize) -> Vec<[i32; 2]> {
        let l = &self.lines[l];
        let (a, b) = (&self.points[l.from], &self.points[l.to]);
        bend(if b.at[1] > a.at[3] { a.part(l.port) } else { a.at }, l.port, b.at, l.into, (a.bar(), b.bar()))
    }
    /// The lines that leave a point, all of them or those of a port.
    fn out(&self, p: usize, port: Option<i32>) -> Vec<usize> { (0..self.lines.len()).filter(|l| self.lines[*l].from == p && port.is_none_or(|n| self.lines[*l].port == n)).collect() }
    /// Whether something that stands at `from` may still come to `to`; what goes through `to` itself is not looked at.
    fn leads(&self, from: usize, to: usize) -> bool {
        let (mut seen, mut next) = (HashSet::from([from]), vec![from]);
        while let Some(p) = next.pop() { for l in self.lines.iter().filter(|l| l.from == p) { if l.to == to { return true } if seen.insert(l.to) { next.push(l.to) } } }
        false
    }
    /// What is wrong with the map, in words for a person who draws it: the point, if it is one, and the fault.
    pub fn faults(&self) -> Vec<(Option<usize>, String)> {
        let mut v = vec![];
        if !self.points.iter().any(|p| p.step == Step::Start) { v.push((None, t!("В схеме нет точки старта").to_string())) }
        if !self.points.iter().any(|p| p.step == Step::End) { v.push((None, t!("В схеме нет точки завершения").to_string())) }
        for (k, p) in self.points.iter().enumerate() {
            let out = self.out(k, None).len();
            if p.step != Step::Start && !self.lines.iter().any(|l| l.to == k) { v.push((Some(k), t!("К точке «{name}» не ведёт ни одна линия", name = p.shown()))) }
            if p.step != Step::End && out == 0 { v.push((Some(k), t!("Из точки «{name}» нет выхода", name = p.shown()))) }
            else if matches!(p.step, Step::Condition | Step::Switch) && p.ports.iter().any(|x| self.out(k, Some(x.1)).is_empty()) { v.push((Some(k), t!("В точке «{name}» не у каждого ответа есть линия", name = p.shown()))) }
            if matches!(p.step, Step::Condition | Step::Switch | Step::Action) && p.events.is_empty() { v.push((Some(k), t!("У точки «{name}» нет обработчика", name = p.shown()))) }
        }
        v
    }
}
/// How a line goes from a port of one block to a port of another when nobody has bent it: sides are 1 left, 2 top, 3 right, 4 bottom; at a bar (`slide`) it slides to stand over the other end.
pub fn bend(a: [i32; 4], port: i32, b: [i32; 4], into: i32, slide: (bool, bool)) -> Vec<[i32; 2]> {
    const STEP: i32 = 20;
    let mid = |r: [i32; 4]| [(r[0] + r[2]) / 2, (r[1] + r[3]) / 2];
    let along = |r: [i32; 4], x: i32| x.clamp((r[0] + 12).min(r[2] - 12), (r[2] - 12).max(r[0] + 12));
    let port = if (1..=4).contains(&port) { port } else { 4 };
    let into = if (1..=4).contains(&into) { into } else { 2 };
    let at = |r: [i32; 4], side: i32, x: Option<i32>| { let c = mid(r); match side { 1 => [r[0], c[1]], 2 => [x.map_or(c[0], |x| along(r, x)), r[1]], 3 => [r[2], c[1]], _ => [x.map_or(c[0], |x| along(r, x)), r[3]] } };
    let off = |p: [i32; 2], side: i32| match side { 1 => [p[0] - STEP, p[1]], 2 => [p[0], p[1] - STEP], 3 => [p[0] + STEP, p[1]], _ => [p[0], p[1] + STEP] };
    let (p, q) = (at(a, port, slide.0.then(|| mid(b)[0])), at(b, into, slide.1.then(|| mid(a)[0])));
    let (s, e) = (off(p, port), off(q, into));
    let mut v = vec![p];
    match (port, into) {
        (4, 2) if q[1] > p[1] => { let y = (p[1] + q[1]) / 2; v.extend([[p[0], y], [q[0], y]]) }
        (1, 3) | (3, 1) if (q[0] > p[0]) == (port == 3) => { let x = (p[0] + q[0]) / 2; v.extend([[x, p[1]], [x, q[1]]]) }
        (1 | 3, 2) if q[1] > p[1] && (q[0] > p[0]) == (port == 3) => v.push([q[0], p[1]]),
        (4, 1 | 3) if q[1] > p[1] && (q[0] > p[0]) == (into == 1) => v.push([p[0], q[1]]),
        // round the side of both blocks
        (_, 2 | 4) => { let x = if port == 1 { a[0].min(b[0]) - STEP } else { a[2].max(b[2]) + STEP }; v.extend([s, [x, s[1]], [x, e[1]], e]) }
        _ => v.extend([s, [s[0], e[1]], e]),
    }
    v.push(q);
    // points that lie on a straight line are not needed
    let mut out: Vec<[i32; 2]> = vec![];
    for p in v {
        if out.last() == Some(&p) { continue }
        while let [.., x, y] = out[..] { if (x[0] == y[0] && y[0] == p[0]) || (x[1] == y[1] && y[1] == p[1]) { out.pop(); } else { break } }
        out.push(p);
    }
    out
}
/// A text that may be a plain one or in several languages.
fn or_words(say: &dyn Fn(N) -> String, p: N, t: &str) -> String { let Some(n) = child(p, t) else { return String::new() }; if n.children().any(|c| c.is_element()) { say(n) } else { n.text().unwrap_or("").trim().into() } }
impl Point {
    pub fn bar(&self) -> bool { matches!(self.step, Step::Split | Step::Join) }
    /// The place of the block a port belongs to: ways of a choice stand side by side at its bottom.
    pub fn part(&self, port: i32) -> [i32; 4] {
        let [l, t, r, b] = self.at;
        match self.ports.iter().position(|p| p.1 == port).filter(|_| self.step == Step::Switch && !(1..=3).contains(&port)) {
            Some(k) => { let (n, w) = (self.ports.len() as i32, (r - l) * 3 / 4); let x = l + (r - l) / 8; [x + w * k as i32 / n, t, x + w * (k as i32 + 1) / n, b] }
            None => self.at,
        }
    }
    pub fn shown(&self) -> &str { if self.title.is_empty() { &self.name } else { &self.title } }
    /// The method of the module of the process that answers an event, by the beginning of its name; a point with one event needs none.
    fn handler(&self, event: &str) -> Option<&str> { self.events.iter().find(|e| event.is_empty() || e.0.starts_with(event)).map(|e| e.1.as_str()) }
}
/// The id of the hidden object of points: made of that of the process, so it is the same in every base.
pub(crate) fn points_id(process: &[u8; 16]) -> [u8; 16] { let mut id = *process; for (k, b) in id.iter_mut().enumerate() { *b ^= 0x5a_u8.wrapping_add(k as u8 * 7) } id }

fn note(id: &[u8; 16]) -> String { format!("Маршрут.{}", crate::value::hex(id)) }
/// What is kept of a process: `ж` a join that waits, `т` a point with a count and a time, `л` a line. Points are kept by their ids, for a map may change.
#[derive(Default)]
struct Trail { waits: Vec<[u8; 16]>, points: Vec<([u8; 16], u32, i64)>, lines: Vec<[[u8; 16]; 2]> }
impl Trail {
    fn read(t: &str) -> Trail {
        let mut r = Trail::default();
        for l in t.lines() {
            let w: Vec<&str> = l.split(' ').collect();
            let id = |k: usize| w.get(k).and_then(|t| uuid(t));
            match (w[0], id(1)) {
                ("ж", Some(p)) => r.waits.push(p),
                ("т", Some(p)) => r.points.push((p, w.get(2).and_then(|n| n.parse().ok()).unwrap_or(1), w.get(3).and_then(|n| n.parse().ok()).unwrap_or(0))),
                ("л", Some(p)) => if let Some(q) = id(2) { r.lines.push([p, q]) },
                _ => {}
            }
        }
        r
    }
    fn write(&self) -> String {
        let t = |id: &[u8; 16]| crate::xml::uuid_text(id);
        self.waits.iter().map(|p| format!("ж {}\n", t(p))).chain(self.points.iter().map(|p| format!("т {} {} {}\n", t(&p.0), p.1, p.2))).chain(self.lines.iter().map(|l| format!("л {} {}\n", t(&l[0]), t(&l[1])))).collect()
    }
}
fn yes(v: &Value) -> bool { matches!(v, Value::Bool(true)) }
fn list(v: &Value) -> Vec<Value> { if let Value::Obj(o) = v { if let Obj::Array(a) = &**o { return a.borrow().clone() } } vec![] }
fn array() -> Value { Value::obj(Obj::Array(Default::default())) }

impl Interp {
    /// The map of a process and the hidden object of its points.
    pub fn route(&self, process: usize) -> Option<(&Route, usize)> {
        let o = self.meta(process);
        Some((self.cfg.routes.get(&process)?, self.cfg.find(Kind::Points, &o.low)?))
    }
    fn mapped(&self, process: usize) -> Res<(&Route, usize)> { self.route(process).ok_or_else(|| t!("У бизнес-процесса «{name}» нет карты маршрута", name = crate::write::show(self.meta(process))).into()) }
    /// A handler of a point in the module of the process; `args` come back changed. False: the point has none.
    fn at_point(&self, o: &Rc<Obj>, process: usize, p: &Point, event: &str, args: &mut Vec<Value>) -> Res<bool> {
        let Some(h) = p.handler(event) else { return Ok(false) };
        let m = self.meta_module(process, false)?.filter(|m| m.method(h).is_some()).ok_or_else(|| t!("Точка «{name}»: в модуле процесса нет процедуры «{method}»", name = p.shown(), method = h))?;
        self.born(o, process)?;
        // a handler may take fewer parameters than there are
        let n = m.method(h).map_or(0, |f| f.params.len()).min(args.len());
        let mut a = args[..n].to_vec();
        self.call_module(m, h, &mut a, Some(o.clone()))?;
        args.splice(..n, a);
        Ok(true)
    }
    /// Points where tasks of the process are not executed yet, seen past the rights of the user.
    fn open_points(&self, process: usize, id: &[u8; 16], task: usize) -> Res<Vec<usize>> {
        let (r, points) = self.mapped(process)?;
        let p = Named { name: "Процесс".into(), low: "процесс".into(), value: Value::Ref(process, *id) };
        let t = format!("ВЫБРАТЬ Т.ТочкаМаршрута ИЗ Задача.{} КАК Т ГДЕ Т.БизнесПроцесс = &Процесс И НЕ Т.Выполнена", self.meta(task).name);
        let rows = self.freely(|| self.query(&t, &Rc::new(Obj::Struct(RefCell::new(vec![p])))))?;
        let mut v: Vec<usize> = rows.last().iter().flat_map(|x| &x.rows).filter_map(|x| if let Value::Ref(m, id) = &x[0] { r.points.iter().position(|p| *m == points && p.id == *id) } else { None }).collect();
        // the base gives rows in any order
        v.sort_unstable();
        Ok(v)
    }
    /// Where a process stands, for a window that shows its map.
    pub fn way_of(&self, process: usize, id: &[u8; 16]) -> Res<Stand> {
        let (r, _) = self.mapped(process)?;
        self.need("read", process)?;
        let t = Trail::read(&crate::settings::note(&self.db, &note(id))?.unwrap_or_default());
        let at = |id: &[u8; 16]| r.points.iter().position(|p| p.id == *id);
        Ok(Stand { passed: t.points.iter().filter_map(|p| Some((at(&p.0)?, p.1, p.2))).collect(), open: self.open_points(process, id, self.task_of(process)?)?, waits: t.waits.iter().filter_map(at).collect(),
            lines: t.lines.iter().filter_map(|l| { let (a, b) = (at(&l[0])?, at(&l[1])?); r.lines.iter().position(|x| x.from == a && x.to == b) }).collect() })
    }
    fn task_of(&self, process: usize) -> Res<usize> { self.meta(process).chart.ok_or_else(|| t!("У бизнес-процесса «{name}» не указана задача", name = crate::write::show(self.meta(process))).into()) }

    /// `Старт(ТочкаСтарта)`
    pub(crate) fn start_process(&self, o: &Rc<Obj>, d: &Data, from: Option<&Value>) -> Res<()> {
        let (r, points) = self.mapped(d.meta)?;
        let me = Value::Obj(o.clone());
        if yes(&self.get(&me, "стартован")?) { return Err(t!("Бизнес-процесс уже стартован").into()) }
        self.need("start", d.meta)?;
        let first = match from {
            Some(Value::Ref(m, id)) if *m == points => r.points.iter().position(|p| p.id == *id && p.step == Step::Start).ok_or(t!("Это не точка старта"))?,
            None | Some(Value::Undefined) => { let v: Vec<usize> = (0..r.points.len()).filter(|p| r.points[*p].step == Step::Start).collect(); match v[..] { [p] => p, [] => return Err(t!("В схеме нет точки старта").into()), _ => return Err(t!("Точек старта несколько: укажите, с какой начать").into()) } }
            _ => return Err(t!("Это не точка старта").into()),
        };
        let was = self.get(&me, "стартован")?;
        self.atomic(|| {
            let p = &r.points[first];
            let mut a = vec![Value::Ref(points, p.id), Value::Bool(false)];
            self.at_point(o, d.meta, p, "BeforeStart", &mut a)?;
            if yes(&a[1]) { return Err(t!("Старт отменён точкой «{name}»", name = p.shown()).into()) }
            if matches!(self.get(&me, "дата")?, Value::Date(0)) { self.set(&me, "дата", Value::Date(crate::value::now()))? }
            self.set(&me, "стартован", Value::Bool(true))?;
            self.write_data(o, None, None)?;
            self.lead(o, d, [first].into())
        }).inspect_err(|_| { let _ = self.set(&me, "стартован", was.clone()); })
    }
    /// Leads a process on from these points until every way waits for a person or is over.
    fn lead(&self, o: &Rc<Obj>, d: &Data, mut queue: VecDeque<usize>) -> Res<()> {
        let (r, points) = self.mapped(d.meta)?;
        let (id, task) = (d.id.get(), self.task_of(d.meta)?);
        self.db.lock(&note(&id))?;
        let mut trail = Trail::read(&crate::settings::note(&self.db, &note(&id))?.unwrap_or_default());
        // a task that is executed while the process goes only leaves its point here
        self.leading.borrow_mut().push((id, vec![]));
        let done = (|| {
            let (mut steps, mut ended) = (0, None);
            loop {
                while let Some(k) = queue.pop_front() {
                    steps += 1;
                    if steps > MOST { return Err(Exc::from(t!("Маршрут ходит по кругу без задач: точка «{name}»", name = r.points[k].shown()))) }
                    let p = &r.points[k];
                    let me = Value::Ref(points, p.id);
                    let go = match p.step {
                        Step::Start | Step::Split => Some(None),
                        Step::Task => if self.make_tasks(o, d, p, &me, task)? { None } else { Some(None) },
                        Step::Nested => if self.make_nested(o, d, p, &me, task)? { None } else { Some(None) },
                        Step::Condition => {
                            let mut a = vec![me, Value::Undefined];
                            if !self.at_point(o, d.meta, p, "", &mut a)? { return Err(t!("У точки «{name}» нет обработчика", name = p.shown()).into()) }
                            let Value::Bool(b) = a[1] else { return Err(t!("Условие «{name}» не ответило: да или нет", name = p.shown()).into()) };
                            Some(Some(p.ports[usize::from(!b)].1))
                        }
                        Step::Switch => {
                            let mut a = vec![me, Value::Undefined];
                            if !self.at_point(o, d.meta, p, "", &mut a)? { return Err(t!("У точки «{name}» нет обработчика", name = p.shown()).into()) }
                            let low = self.text(&a[1])?.to_lowercase();
                            let of = low.rsplit('.').next().unwrap_or("");
                            Some(Some(p.ports.iter().find(|x| x.0.to_lowercase() == of).ok_or_else(|| t!("Точка «{name}»: нет варианта «{way}»", name = p.shown(), way = low))?.1))
                        }
                        Step::Action => { if !self.at_point(o, d.meta, p, "", &mut vec![me])? { return Err(t!("У точки «{name}» нет обработчика", name = p.shown()).into()) } Some(None) }
                        Step::Join => { if !trail.waits.contains(&p.id) { trail.waits.push(p.id) } continue }
                        Step::End => { ended = Some(k); None }
                    };
                    if let Some(port) = go { self.onward(r, k, port, &mut trail, &mut queue)? }
                    if p.step == Step::End { mark(&mut trail, p.id) }
                }
                let late = self.leading.borrow_mut().last_mut().map(|l| std::mem::take(&mut l.1)).unwrap_or_default();
                if !late.is_empty() { for k in late { self.onward(r, k, None, &mut trail, &mut queue)? } continue }
                // a join that nothing else can come to goes on; when joins only wait for each other, the first of them does
                let waits: Vec<usize> = trail.waits.iter().filter_map(|w| r.points.iter().position(|p| p.id == *w)).collect();
                let open = self.open_points(d.meta, &id, task)?;
                if !waits.is_empty() {
                    let free = waits.iter().copied().find(|j| !open.iter().chain(waits.iter().filter(|w| *w != j)).any(|p| r.leads(*p, *j))).or(waits.first().copied().filter(|_| open.is_empty()));
                    let Some(j) = free else { return Ok(()) };
                    trail.waits.retain(|w| *w != r.points[j].id);
                    self.onward(r, j, None, &mut trail, &mut queue)?;
                    continue;
                }
                let (Some(k), true) = (ended, open.is_empty()) else { return Ok(()) };
                return self.end_process(o, d, &r.points[k], Value::Ref(points, r.points[k].id));
            }
        })();
        self.leading.borrow_mut().pop();
        done?;
        crate::settings::put_note(&self.db, &note(&id), &trail.write())?;
        Ok(())
    }
    /// Everything that leaves a point, or what leaves it by one port.
    fn onward(&self, r: &Route, k: usize, port: Option<i32>, trail: &mut Trail, queue: &mut VecDeque<usize>) -> Res<()> {
        mark(trail, r.points[k].id);
        let out = r.out(k, port);
        if out.is_empty() { return Err(t!("Из точки «{name}» нет выхода", name = r.points[k].shown()).into()) }
        for l in out {
            let l = &r.lines[l];
            let ends = [r.points[l.from].id, r.points[l.to].id];
            if !trail.lines.contains(&ends) { trail.lines.push(ends) }
            queue.push_back(l.to);
        }
        Ok(())
    }
    /// A task of the point with what the map says of it, not written.
    fn task_for(&self, d: &Data, p: &Point, me: &Value, task: usize) -> Res<Value> {
        let t = Value::Obj(self.new_data(task, None)?);
        self.complete_task(&t, d, p, me)?;
        for (f, (ty, v)) in &p.address { let low = f.to_lowercase(); if self.meta(task).field(&low).is_some() { self.set(&t, &low, crate::form::literal(&self.cfg, ty, v))? } }
        Ok(t)
    }
    /// The process, the point, a name and a date, where a module has not given them.
    fn complete_task(&self, t: &Value, d: &Data, p: &Point, me: &Value) -> Res<()> {
        self.set(t, "бизнеспроцесс", Value::Ref(d.meta, d.id.get()))?;
        self.set(t, "точкамаршрута", me.clone())?;
        if self.text(&self.get(t, "наименование")?)?.is_empty() { self.set(t, "наименование", Value::str(if p.text.is_empty() { p.shown() } else { &p.text }))? }
        if matches!(self.get(t, "дата")?, Value::Date(0)) { self.set(t, "дата", Value::Date(crate::value::now()))? }
        Ok(())
    }
    fn save(&self, v: &Value) -> Res<()> { if let Value::Obj(o) = v { self.write_data(o, None, None) } else { Err(t!("В списке должны быть объекты").into()) } }
    /// Tasks of a point; false: there is nothing to wait for, and the process goes on.
    fn make_tasks(&self, o: &Rc<Obj>, d: &Data, p: &Point, me: &Value, task: usize) -> Res<bool> {
        let mut a = vec![me.clone(), array(), Value::Bool(true)];
        self.at_point(o, d.meta, p, "BeforeCreateTask", &mut a)?;
        let mut tasks = list(&a[1]);
        if tasks.is_empty() && yes(&a[2]) { tasks.push(self.task_for(d, p, me, task)?) }
        let mut a = vec![me.clone(), Value::obj(Obj::Array(RefCell::new(tasks))), Value::Bool(false)];
        self.at_point(o, d.meta, p, "OnCreateTask", &mut a)?;
        if yes(&a[2]) { return Ok(false) }
        let tasks = list(&a[1]);
        for t in &tasks { self.complete_task(t, d, p, me)?; self.save(t)? }
        Ok(!tasks.is_empty())
    }
    /// Processes inside of a process: each has a task that leads it and is executed when it is over.
    fn make_nested(&self, o: &Rc<Obj>, d: &Data, p: &Point, me: &Value, task: usize) -> Res<bool> {
        let mut a = vec![me.clone(), array(), Value::Bool(false)];
        self.at_point(o, d.meta, p, "Before", &mut a)?;
        if yes(&a[2]) { return Ok(false) }
        let mut all = list(&a[1]);
        if all.is_empty() {
            let m = self.cfg.find(Kind::Process, &p.nested.to_lowercase()).ok_or_else(|| t!("Точка «{name}»: не указан вложенный процесс", name = p.shown()))?;
            all.push(Value::Obj(self.new_data(m, None)?));
        }
        let mut a = vec![me.clone(), Value::obj(Obj::Array(RefCell::new(all))), Value::Bool(false)];
        self.at_point(o, d.meta, p, "On", &mut a)?;
        if yes(&a[2]) { return Ok(false) }
        let all = list(&a[1]);
        // every task is there before the first process starts: it may be over at once
        for n in &all {
            let t = self.task_for(d, p, me, task)?;
            self.save(&t)?;
            self.set(n, "ведущаязадача", self.get(&t, "ссылка")?)?;
            if matches!(self.get(n, "дата")?, Value::Date(0)) { self.set(n, "дата", Value::Date(crate::value::now()))? }
            self.save(n)?;
        }
        for n in &all { if let Value::Obj(x) = n { if let Obj::Data(y) = &**x { if !yes(&self.get(n, "стартован")?) { self.start_process(x, y, None)? } } } }
        Ok(!all.is_empty())
    }
    fn end_process(&self, o: &Rc<Obj>, d: &Data, p: &Point, me: Value) -> Res<()> {
        let v = Value::Obj(o.clone());
        let mut a = vec![me, Value::Bool(false)];
        self.at_point(o, d.meta, p, "", &mut a)?;
        if yes(&a[1]) { return Err(t!("Завершение отменено точкой «{name}»", name = p.shown()).into()) }
        self.set(&v, "завершен", Value::Bool(true))?;
        self.write_data(o, None, None)?;
        // it was a part of another one
        if let Value::Ref(m, id) = self.get(&v, "ведущаязадача")? { if id != [0; 16] {
            let t = self.new_data(m, Some(id))?;
            if let Obj::Data(x) = &*t { if !yes(&self.get(&Value::Obj(t.clone()), "выполнена")?) { self.execute_task(&t, x)? } }
        } }
        Ok(())
    }
    /// The process of a task and its point, when the task stands on a map.
    fn point_of(&self, o: &Rc<Obj>) -> Res<Option<(usize, [u8; 16], usize)>> {
        let t = Value::Obj(o.clone());
        let (Value::Ref(m, id), Value::Ref(points, at)) = (self.get(&t, "бизнеспроцесс")?, self.get(&t, "точкамаршрута")?) else { return Ok(None) };
        let Some((r, own)) = self.route(m) else { return Ok(None) };
        Ok(r.points.iter().position(|p| own == points && p.id == at).filter(|_| id != [0; 16]).map(|k| (m, id, k)))
    }
    /// `ВыполнитьЗадачу`: the events of the task and of its point, then the process goes on if nothing else holds the point.
    pub(crate) fn execute_task(&self, o: &Rc<Obj>, d: &Data) -> Res<()> {
        let v = Value::Obj(o.clone());
        self.need("execute", d.meta)?;
        if yes(&self.get(&v, "выполнена")?) { return Err(t!("Задача уже выполнена").into()) }
        let refused = |a: &Value| if yes(a) { Err(Exc::from(format!("Не удалось выполнить: «{}»", crate::write::show(self.meta(d.meta))))) } else { Ok(()) };
        self.atomic(|| {
            let place = self.point_of(o)?;
            let on = match place { Some((m, id, k)) => {
                self.db.lock(&note(&id))?;
                // two windows with one task: the second one comes too late
                if !d.is_new.get() { if let Obj::Data(n) = &*self.bare_data(d.meta, Some(d.id.get()))? { if self.meta(d.meta).field("выполнена").is_some_and(|f| yes(&n.fields.borrow()[f])) { return Err(t!("Задача уже выполнена").into()) } } }
                Some((self.new_data(m, Some(id))?, m, id, k))
            } None => None };
            let tell = |event: &str| -> Res<()> {
                let Some((p, m, _, k)) = &on else { return Ok(()) };
                let (r, points) = self.mapped(*m)?;
                let mut a = vec![Value::Ref(points, r.points[*k].id), v.clone(), Value::Bool(false)];
                self.at_point(p, *m, &r.points[*k], event, &mut a)?;
                refused(&a[2])
            };
            let mut a = vec![Value::Bool(false)];
            self.event(o, d.meta, "передвыполнением", &mut a)?;
            refused(&a[0])?;
            if on.as_ref().is_some_and(|x| self.cfg.routes[&x.1].points[x.3].events.iter().any(|e| e.0 == "BeforeExecute")) { tell("BeforeExecute")? }
            self.set(&v, "выполнена", Value::Bool(true))?;
            let mut a = vec![Value::Bool(false)];
            self.event(o, d.meta, "привыполнении", &mut a)?;
            refused(&a[0])?;
            tell("OnExecute")?;
            self.write_data(o, None, None)?;
            let Some((p, m, id, k)) = &on else { return Ok(()) };
            if self.open_points(*m, id, d.meta)?.contains(k) { return Ok(()) }
            if let Some(l) = self.leading.borrow_mut().iter_mut().rev().find(|l| l.0 == *id) { l.1.push(*k); return Ok(()) }
            let Obj::Data(x) = &**p else { return Ok(()) };
            self.lead_from(p, x, *k)
        }).inspect_err(|_| { let _ = self.set(&v, "выполнена", Value::Bool(false)); })
    }
    /// The process goes on from a point whose tasks are all executed.
    fn lead_from(&self, o: &Rc<Obj>, d: &Data, k: usize) -> Res<()> {
        let (r, _) = self.mapped(d.meta)?;
        let id = d.id.get();
        let mut trail = Trail::read(&crate::settings::note(&self.db, &note(&id))?.unwrap_or_default());
        let mut queue = VecDeque::new();
        self.onward(r, k, None, &mut trail, &mut queue)?;
        crate::settings::put_note(&self.db, &note(&id), &trail.write())?;
        self.lead(o, d, queue)
    }
    /// `ПроверитьВыполнение`: the module of the task answers, then the point; nobody says yes by himself.
    pub(crate) fn task_done(&self, o: &Rc<Obj>, d: &Data) -> Res<bool> {
        let mut a = vec![Value::Bool(false)];
        self.event(o, d.meta, "обработкапроверкивыполнения", &mut a)?;
        if let Some((m, id, k)) = self.point_of(o)? {
            let (r, points) = self.mapped(m)?;
            let p = self.new_data(m, Some(id))?;
            let mut b = vec![Value::Ref(points, r.points[k].id), Value::Obj(o.clone()), a[0].clone()];
            self.at_point(&p, m, &r.points[k], "CheckExecution", &mut b)?;
            a[0] = b[2].clone();
        }
        Ok(yes(&a[0]))
    }
    /// A property of a point of a route.
    pub(crate) fn point_get(&self, m: usize, id: &[u8; 16], low: &str) -> Option<Value> {
        let process = self.cfg.find(Kind::Process, &self.meta(m).low)?;
        let p = self.cfg.routes.get(&process)?.points.iter().find(|p| p.id == *id)?;
        Some(match low {
            "имя" | "name" => Value::str(&p.name),
            "наименованиезадачи" | "taskdescription" => Value::str(if p.text.is_empty() { p.shown() } else { &p.text }),
            "пояснение" | "explanation" => Value::str(&p.hint),
            "бизнеспроцесс" | "businessprocess" => Value::obj(Obj::Manager(process)),
            _ => return None,
        })
    }
    /// A process that is deleted takes with it what was kept of its way.
    pub(crate) fn forget_way(&self, id: &[u8; 16]) -> Res<()> { crate::settings::drop_note(&self.db, &note(id)).map_err(Into::into) }
}
fn mark(t: &mut Trail, id: [u8; 16]) { let now = crate::value::now(); match t.points.iter_mut().find(|p| p.0 == id) { Some(p) => { p.1 += 1; p.2 = now } None => t.points.push((id, 1, now)) } }
