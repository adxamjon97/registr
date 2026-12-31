//! The map of a business process as it is drawn in the configurator: blocks above, the canvas, what the chosen block is at the right. The mockup is `docs/sxema.html`.
//! The map lives in `Flowchart.xml`, conditions and actions in the module of the process: both are changed as texts, undone together and written by one saving.
use crate::flow::{self, Canvas, Did, Marks};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon_button, line, link, main_button, mono, sans, text};
use crate::object::{area, cell, drop, error, forget, sought};
use crate::project::{Project, Text as Disk};
use eframe::egui::{self, Align, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Popup, PopupCloseBehavior, Rect, ScrollArea, Sense, Ui, Vec2, pos2, vec2};
use registr::change;
use registr::meta::{Field, Kind, Role, Ty};
use registr::route::{Literal, Point, Route, Step};
use registr::route_code::{self as code, ACT, Act, SIGNS, TEST, Term, Test, Val};
use registr::route_draft::{Draft, GRID, main_event, troubles};
use registr::value::{date_text, num_text, parse_date};

/// What the page asks of the studio.
pub enum Out { /** The module of the process at this line. */ Module(usize), Say(String) }
struct Past { map: String, /** The module before and after, when the step has changed it. */ code: Option<(String, String)>, tag: String }
/// What is chosen: a block by its id, for numbers and names change; a line by its ends.
#[derive(Clone, PartialEq, Debug)]
pub enum Pick { Block([u8; 16]), Line(String, i32, String) }
pub struct Scheme {
    pub draft: Draft, /** Otherwise it can only be looked at. */ own: bool, pub route: Route,
    /// The module of the process as it is now, and as the disk has it.
    pub code: Disk, pub code_was: Disk, /** The module is open on a page of its own: its text is taken from there. */ pub linked: Option<u64>, /** The number of the module among the files. */ pub file: usize,
    pub canvas: Canvas, pub on: Option<Pick>,
    /// Chosen by the pointer: the field that is still open gives its text first.
    want: Option<Option<Pick>>,
    drag: Option<(usize, [f32; 2], [i32; 4])>,
    undo: Vec<Past>, redo: Vec<Past>,
    pub faults: Vec<(Option<usize>, String)>,
    pub bad: Option<(String, String, String)>,
    /// Attributes of addressing of the task, by their names.
    address: Vec<String>, task: Option<usize>,
    focus: bool,
}
/// A field a condition may ask: how the code calls it, how a person does, its type.
struct Known<'a> { path: String, label: String, ty: &'a Ty }

/// Fields of the process and, through a reference to one kind of object, those of that object.
fn known(p: &Project, o: usize) -> Vec<Known<'_>> {
    let fits = |f: &&Field| f.role != Role::Std || matches!(f.low.as_str(), "номер" | "дата" | "наименование" | "код");
    let usual = |t: &Ty| !t.any && t.count() == 1;
    let mut v = vec![];
    let all = &p.cfg.objects[o].fields;
    // own ones first, then the usual ones of the platform
    for f in all.iter().filter(fits).filter(|f| f.role != Role::Std).chain(all.iter().filter(fits).filter(|f| f.role == Role::Std)) {
        if usual(&f.ty) { v.push(Known { path: f.name.clone(), label: f.label(), ty: &f.ty }) }
        if let ([r], true) = (&f.ty.refs[..], f.role != Role::Std) { for x in p.cfg.objects[*r].fields.iter().filter(fits).filter(|x| usual(&x.ty)) { v.push(Known { path: format!("{}.{}", f.name, x.name), label: format!("{}: {}", f.label(), x.label()), ty: &x.ty }) } }
    }
    v
}
/// `Справочники`, `ПланыСчетов`: how the code calls all objects of a kind.
fn plural(k: Kind) -> String { k.title().split(' ').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() }).collect() }
/// Values of a reference that are known before there is a base, the empty one last.
fn values(p: &Project, ty: &Ty) -> Vec<(Val, String)> {
    let of = |r: &usize| { let o = &p.cfg.objects[*r]; (plural(o.kind), o) };
    let mut v: Vec<(Val, String)> = ty.refs.iter().flat_map(|r| { let (k, o) = of(r); o.values.iter().map(move |x| (Val::Item(k.clone(), o.name.clone(), x.0.clone()), if x.1.is_empty() { x.0.clone() } else { x.1.clone() })).collect::<Vec<_>>() }).collect();
    v.extend(ty.refs.iter().take(1).map(|r| { let (k, o) = of(r); (Val::Item(k, o.name.clone(), String::new()), t!("Пусто").to_string()) }));
    v
}
/// What a value is before a person has given one.
fn first(p: &Project, ty: &Ty) -> Val {
    if ty.boolean { Val::Bool(true) } else if ty.num.is_some() { Val::Num("0".into()) } else if ty.date { Val::Date(registr::value::trunc(registr::value::now(), "день").unwrap_or(0)) }
    else if !ty.refs.is_empty() { values(p, ty).swap_remove(0).0 } else { Val::Text(String::new()) }
}
/// As a person reads it.
fn said(p: &Project, v: &Val) -> String {
    match v {
        Val::Num(n) => n.parse().map_or_else(|_| n.clone(), |d| num_text(d, None, "\u{a0}", ",")),
        Val::Text(t) => format!("«{t}»"), Val::Bool(b) => (if *b { t!("Да") } else { t!("Нет") }).into(), Val::Date(d) => day(*d),
        Val::Item(_, _, x) if x.is_empty() => t!("Пусто").into(),
        Val::Item(k, o, x) => p.cfg.objects.iter().filter(|y| y.low == o.to_lowercase() && plural(y.kind).to_lowercase() == k.to_lowercase()).flat_map(|y| &y.values).find(|y| y.0.to_lowercase() == x.to_lowercase()).map(|y| y.1.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| x.clone()),
    }
}
fn day(d: i64) -> String { date_text(d, if d % registr::value::DAY == 0 { "dd.MM.yyyy" } else { "dd.MM.yyyy HH:mm" }) }
fn typed_day(t: &str) -> Option<i64> {
    let n: Vec<&str> = t.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    let [d, m, y, rest @ ..] = &n[..] else { return None };
    if y.len() != 4 || d.len() > 2 || m.len() > 2 { return None }
    let time: String = rest.iter().map(|x| format!("{x:0>2}")).collect();
    parse_date(&format!("{y}{m:0>2}{d:0>2}{}", if time.is_empty() { String::new() } else { format!("{time:0<6}") }))
}
/// A value of the map to one of the code and back: `Catalog.X.Y`, `Enum.X.EnumValue.Y`, `Catalog.X.EmptyRef`.
fn of_literal((ty, t): &Literal) -> Option<Val> {
    Some(match ty.as_str() {
        "decimal" => Val::Num(t.clone()), "boolean" => Val::Bool(t == "true"), "string" => Val::Text(t.clone()),
        "dateTime" => Val::Date(parse_date(&t.chars().filter(char::is_ascii_digit).collect::<String>())?),
        _ => { let w: Vec<&str> = t.split('.').collect(); let k = Kind::by_tag(w.first()?)?; let x = w.last()?; Val::Item(plural(k), w.get(1)?.to_string(), if *x == "EmptyRef" { String::new() } else { x.to_string() }) }
    })
}
fn to_literal(v: &Val) -> Literal {
    match v {
        Val::Num(n) => ("decimal".into(), n.clone()), Val::Bool(b) => ("boolean".into(), b.to_string()), Val::Text(t) => ("string".into(), t.clone()), Val::Date(d) => ("dateTime".into(), date_text(*d, "yyyy-MM-ddTHH:mm:ss")),
        Val::Item(k, o, x) => { let kind = Kind::ALL.into_iter().find(|y| plural(*y) == *k).unwrap_or(Kind::Catalog); ("DesignTimeRef".into(), if x.is_empty() { format!("{}.{o}.EmptyRef", kind.tag()) } else if kind == Kind::Enum { format!("Enum.{o}.EnumValue.{x}") } else { format!("{}.{o}.{x}", kind.tag()) }) }
    }
}
fn pretty(s: &str) -> &str { match s { ">=" => "≥", "<=" => "≤", "<>" => "≠", x => x } }
/// The end of the name of a procedure, as the platform calls the event.
fn suffix(s: Step) -> &'static str { match s { Step::Condition => "ПроверкаУсловия", Step::Switch => "ОбработкаВыбораВарианта", Step::Task => "ПриСозданииЗадач", _ => "Обработка" } }
/// The event a person writes code for, the parameters of its procedure and what stands in a new one.
fn coded(x: &Point) -> Option<(&'static str, &'static str, String)> {
    Some(match x.step {
        Step::Condition => (main_event(x.step)?, TEST, "  Результат = Истина;".into()),
        Step::Switch => (main_event(x.step)?, TEST, format!("  Результат = \"{}\";", x.ports.first().map_or("", |p| &p.0))),
        Step::Action => (main_event(x.step)?, ACT, "  ".into()),
        Step::Task => ("OnCreateTask", "ТочкаМаршрутаБизнесПроцесса, ФормируемыеЗадачи, Отказ", "  Для Каждого Задача Из ФормируемыеЗадачи Цикл\n    \n  КонецЦикла;".into()),
        _ => return None,
    })
}
/// Names the block in the module and the map: its procedure has this body from now on.
fn write(d: &mut Draft, m: &mut String, x: &Point, body: &str) -> Result<usize, String> {
    let (event, params, _) = coded(x).ok_or("event")?;
    let plain = format!("{}{}", x.name, suffix(x.step));
    let name = match x.events.iter().find(|e| e.0 == event) {
        // the map keeps names in small letters for the engine: the module says how it is written
        Some((_, n)) => match code::find(m, n) { Some(f) => m.split('\n').nth(f.line - 1).and_then(|l| l.trim().split_once(' ')?.1.split('(').next().map(|n| n.trim().to_string())).unwrap_or(plain), None if *n == plain.to_lowercase() => plain, None => n.clone() },
        None => { let name = code::free(m, &x.name, suffix(x.step)); d.set_event(&x.name, event, &name)?; name }
    };
    *m = code::put(m, &name, params, body);
    code::find(m, &name).map(|f| f.line).ok_or_else(|| t!("В модуле процесса нет места для процедуры").to_string())
}

impl Scheme {
    pub fn open(p: &Project, o: usize) -> Result<Scheme, String> {
        let m = &p.cfg.objects[o];
        let own = p.source.form == registr::source::Form::Xml;
        let draft = Draft::open(&change::file(&p.source.xml, m.kind, &m.name).with_extension("").join("Ext/Flowchart.xml"), &p.cfg.lang)?;
        let file = p.modules(o).next().ok_or("ObjectModule")?;
        let disk = Disk::read(&p.files[file].path)?;
        let task = m.chart;
        let address = task.and_then(|t| { let t = &p.cfg.objects[t]; change::Draft::open(&change::file(&p.source.xml, t.kind, &t.name)).ok()?.items(&[], &p.cfg.lang).ok() }).into_iter().flatten().filter(|i| i.tag == "AddressingAttribute").map(|i| i.name).collect();
        let mut s = Scheme { draft, own, route: Route::default(), code: disk.clone(), code_was: disk, linked: None, file, canvas: Canvas::default(), on: None, want: None, drag: None, undo: vec![], redo: vec![], faults: vec![], bad: None, address, task, focus: false };
        s.read()?;
        Ok(s)
    }
    /// The page read anew: the same place of the map, the same block, what can be undone.
    pub fn after(self, mut new: Scheme) -> Scheme { (new.canvas, new.on) = (self.canvas, self.on); if self.draft.text() == new.draft.text() { (new.undo, new.redo, new.bad) = (self.undo, self.redo, self.bad) } new }
    pub fn code_dirty(&self) -> bool { self.linked.is_none() && self.code.text != self.code_was.text }
    pub fn dirty(&self) -> bool { self.draft.changed() || self.code_dirty() }
    pub fn read(&mut self) -> Result<(), String> { self.route = self.draft.route()?; self.drag = None; self.check(); Ok(()) }
    pub fn check(&mut self) {
        self.faults = troubles(&self.route, &self.code.text);
        if !self.address.is_empty() { for (k, x) in self.route.points.iter().enumerate() { if x.step == Step::Task && x.address.iter().all(|a| a.1.1.is_empty()) && !x.events.iter().any(|e| e.0.contains("CreateTask")) { self.faults.push((Some(k), t!("Точка «{name}»: не выбрано, кто выполняет", name = x.shown()))) } } }
        self.faults.sort_by_key(|f| f.0);
    }
    /// How many blocks are not finished.
    pub fn unfinished(&self) -> usize { let mut v: Vec<_> = self.faults.iter().map(|f| f.0).collect(); v.dedup(); v.len() }
    pub fn chosen(&self) -> Option<usize> { if let Some(Pick::Block(id)) = &self.on { self.route.points.iter().position(|p| p.id == *id) } else { None } }
    fn chosen_line(&self) -> Option<usize> { if let Some(Pick::Line(a, port, b)) = &self.on { self.route.lines.iter().position(|l| l.port == *port && self.route.points[l.from].name == *a && self.route.points[l.to].name == *b) } else { None } }
    pub fn choose(&mut self, k: usize) { self.on = self.route.points.get(k).map(|p| Pick::Block(p.id)) }
    /// A refused change leaves both texts as they were. Steps with the same tag that follow each other are undone as one.
    fn edit(&mut self, at: &str, typed: &str, tag: &str, f: impl FnOnce(&mut Draft, &mut String) -> Result<(), String>) -> bool {
        if !self.own { return false }
        let (map, old) = (self.draft.text().to_string(), self.code.text.clone());
        self.bad = None;
        let r = f(&mut self.draft, &mut self.code.text).and_then(|_| self.read());
        if let Err(x) = r { self.draft.put_back(map); self.code.text = old; let _ = self.read(); self.bad = Some((at.into(), x, typed.into())); return false }
        let code = (self.code.text != old).then(|| (old, self.code.text.clone()));
        if code.is_none() && self.draft.text() == map { return true }
        self.redo.clear();
        if tag.is_empty() || self.undo.last().is_none_or(|u| u.tag != tag) { self.undo.push(Past { map, code, tag: tag.into() }); if self.undo.len() > 200 { self.undo.remove(0); } }
        true
    }
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(x) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let map = self.draft.text().to_string();
        self.draft.put_back(x.map);
        // what was typed in the module meanwhile stays
        let code = x.code.map(|(a, b)| { let (from, to) = if forward { (&a, &b) } else { (&b, &a) }; if self.code.text == *from { self.code.text = to.clone() } (a, b) });
        let now = Past { map, code, tag: String::new() };
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        self.bad = None;
        let _ = self.read();
        true
    }
    /// A new block after the chosen one.
    pub fn add(&mut self, s: Step) {
        let from = self.chosen().map(|k| self.route.points[k].name.clone());
        let mut name = String::new();
        if self.edit("add", "", "", |d, _| { name = d.add_after(from.as_deref(), s)?; Ok(()) }) { if let Some(k) = self.route.points.iter().position(|p| p.name == name) { self.choose(k); self.focus = true } }
    }
    pub fn delete(&mut self) {
        if let Some(k) = self.chosen() { let n = self.route.points[k].name.clone(); if self.edit("delete", "", "", |d, _| d.remove(&n)) { self.on = None } }
        else if let Some(Pick::Line(a, port, b)) = self.on.clone() { if self.edit("delete", "", "", |d, _| d.unjoin(&a, port, &b)) { self.on = None } }
    }
    /// By the grid; steps that follow each other are one.
    pub fn nudge(&mut self, dx: i32, dy: i32) { if let Some(k) = self.chosen() { let n = self.route.points[k].name.clone(); self.edit("move", "", &format!("move {n}"), |d, _| d.shift(&[&n], [dx * GRID, dy * GRID])); } }
    fn pull(&mut self, k: usize, by: [f32; 2]) {
        let at = self.route.points[k].at;
        let (_, sum, home) = self.drag.get_or_insert((k, [0.0; 2], at));
        (sum[0], sum[1]) = (sum[0] + by[0], sum[1] + by[1]);
        let (x, y) = (sum[0].round() as i32, sum[1].round() as i32);
        self.route.points[k].at = [home[0] + x, home[1] + y, home[2] + x, home[3] + y];
        for l in &mut self.route.lines { if l.from == k || l.to == k { l.way.clear() } }
    }
    fn let_go(&mut self, k: usize) {
        let Some((n, sum, home)) = self.drag.take() else { return };
        if n != k { return }
        let snap = |v: f32, home: i32| ((home as f32 + v) / GRID as f32).round() as i32 * GRID - home;
        let by = [snap(sum[0], home[0]), snap(sum[1], home[1])];
        // a hand that only trembled moves nothing
        if sum.iter().all(|v| v.abs() < GRID as f32 / 2.0) { let _ = self.read(); return }
        let name = self.route.points[k].name.clone();
        if !self.edit("move", "", "", |d, _| d.shift(&[&name], by)) { let _ = self.read(); }
    }
    /// The body of the procedure a block has.
    fn body(&self, x: &Point) -> Option<(usize, &str)> {
        let event = coded(x)?.0;
        let name = &x.events.iter().find(|e| e.0 == event)?.1;
        let m = code::find(&self.code.text, name)?;
        Some((m.line, code::body(&self.code.text, &m)))
    }
    #[cfg(test)]
    pub fn test_condition(&mut self, body: &str) { let x = self.route.points[self.chosen().unwrap()].clone(); assert!(self.edit("test", "", "", |d, m| write(d, m, &x, &format!("\t{body}")).map(|_| ()))) }
    /// The second line of a block.
    fn under(&self, p: &Project, o: usize, x: &Point) -> String {
        let label = |f: &str| known(p, o).into_iter().find(|k| k.path.to_lowercase() == f.to_lowercase()).map_or_else(|| f.to_string(), |k| k.label);
        match x.step {
            Step::Task => {
                let who: Vec<String> = x.address.iter().filter(|a| !a.1.1.is_empty()).filter_map(|a| of_literal(&a.1)).filter(|v| !matches!(v, Val::Item(_, _, x) if x.is_empty())).map(|v| if let Val::Text(t) = v { t } else { said(p, &v) }).collect();
                if !who.is_empty() { who.join(", ") } else if !x.hint.is_empty() { x.hint.clone() } else if x.events.iter().any(|e| e.0.contains("CreateTask")) { t!("Назначает код").into() } else if self.address.is_empty() { String::new() } else { t!("Кому? Не выбрано").into() }
            }
            Step::Condition => match self.body(x).map(|b| Test::read(b.1)) {
                None => t!("Условие не задано").into(), Some(None) => t!("Проверяет код").into(),
                Some(Some(t)) => t.terms.iter().map(|t| format!("{} {} {}", label(&t.field), pretty(t.sign), said(p, &t.value))).collect::<Vec<_>>().join(if t.any { t!(" или ") } else { t!(" и ") }),
            },
            Step::Action => match self.body(x).map(|b| Act::read(b.1)) {
                None => t!("Действие не выбрано").into(), Some(None) => t!("Выполняет код").into(), Some(Some(Act::Post(_))) => t!("Registr проводит сам").into(),
                Some(Some(Act::Set(f, v))) => format!("{} = {}", label(&f), said(p, &v)), Some(Some(Act::Call(m))) => m,
            },
            Step::Nested => p.cfg.find(Kind::Process, &x.nested.to_lowercase()).map_or_else(|| x.nested.clone(), |n| { let o = &p.cfg.objects[n]; if o.synonym.is_empty() { o.name.clone() } else { o.synonym.clone() } }),
            Step::Switch => match self.body(x) { None => t!("Условие не задано"), Some(_) => t!("Проверяет код") }.into(),
            _ => String::new(),
        }
    }
    pub fn id(&self, at: &str) -> Id { Id::unique((&self.draft.path, "scheme", &self.on.as_ref().map(|p| format!("{p:?}")), at)) }
    pub fn paper(&self) -> Id { Id::unique((&self.draft.path, "paper")) }
}

// ---- the page ----

const BLOCKS: [Step; 7] = [Step::Task, Step::Condition, Step::Split, Step::Join, Step::Action, Step::Nested, Step::End];
/// Changes that the panel asks for: they are made when it is drawn.
type Turn = Box<dyn FnOnce(&mut Scheme, &mut Vec<Out>)>;

/// Draws the page; what it cannot do itself comes back.
pub fn show(ui: &mut Ui, l: &Look, s: &mut Scheme, p: &Project, o: usize) -> Vec<Out> {
    let mut out = vec![];
    if s.own { Panel::top("scheme-bar").exact_size(44.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(12, 6))).show(ui, |ui| bar(ui, l, s)); }
    let r = ui.available_rect_before_wrap();
    look::rule(ui, r, l);
    let mut turns: Vec<Turn> = vec![];
    if ui.available_width() > 560.0 {
        Panel::right("scheme-side").exact_size(320.0).resizable(false).show_separator_line(true).frame(Frame::NONE.fill(l.bg).inner_margin(Margin { left: 16, right: 0, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().id_salt("scheme-side").auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 16.0);
            ui.add_enabled_ui(s.own, |ui| side(ui, l, s, p, o, &mut turns));
        }));
    }
    for t in turns { t(s, &mut out) }
    // a field has given what was typed: now another block may be shown
    if let Some(w) = s.want.take() { s.on = w }
    egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        let sub: Vec<String> = s.route.points.iter().map(|x| s.under(p, o, x)).collect();
        let bad: Vec<usize> = s.faults.iter().filter_map(|f| f.0).collect();
        let (on, chosen, id) = (s.chosen(), s.chosen_line(), s.paper());
        if std::mem::take(&mut s.focus) { if let Some(k) = on { ui.memory_mut(|m| m.request_focus(flow::block_id(id, &s.route.points[k]))) } }
        let did = s.canvas.show(ui, l, id, &s.route, &Marks { on, line: chosen, bad: &bad, stand: None, sub: &|k| sub[k].clone(), edit: s.own });
        for d in did {
            let mut pick = |x: Option<Pick>| { if x != s.on { s.want = Some(x); ui.ctx().request_repaint() } };
            match d {
                Did::Point(k) => pick(s.route.points.get(k).map(|p| Pick::Block(p.id))),
                Did::Line(k) => { let l = &s.route.lines[k]; pick(Some(Pick::Line(s.route.points[l.from].name.clone(), l.port, s.route.points[l.to].name.clone()))); ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) }
                Did::Free => { pick(None); ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) }
                Did::Pull(k, by) => s.pull(k, by),
                Did::Drop(k) => s.let_go(k),
                Did::Join(a, port, b) => { let (a, b) = (s.route.points[a].name.clone(), s.route.points[b].name.clone()); s.edit("join", "", "", |d, _| d.join(&a, port, &b)); }
                // the key is listened to below: it is for lines, too
                Did::Delete => {}
            }
        }
        let free = !ui.ctx().text_edit_focused() && !Popup::is_any_open(ui.ctx()) && ui.memory(|m| m.top_modal_layer().is_none());
        if s.own && free && s.on.is_some() {
            let hit = |k: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            for (k, x, y) in [(Key::ArrowLeft, -1, 0), (Key::ArrowRight, 1, 0), (Key::ArrowUp, 0, -1), (Key::ArrowDown, 0, 1)] { if hit(k) { s.nudge(x, y) } }
            if hit(Key::Delete) { s.delete() }
        }
    });
    // a refusal without a place of its own is said below
    if let Some(b) = s.bad.take_if(|b| matches!(b.0.as_str(), "add" | "delete" | "move" | "join" | "code")) { out.push(Out::Say(b.1)) }
    out
}
fn bar(ui: &mut Ui, l: &Look, s: &mut Scheme) {
    let wide = |ui: &Ui, t: &str| ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.text).size().x + 42.0;
    let right = look::button_width(ui, t!("Проверить")) + 32.0 * 3.0 + 12.0;
    // in a narrow window blocks are signs alone
    let words = BLOCKS.iter().map(|b| wide(ui, flow::word(*b))).sum::<f32>() + right < ui.available_width();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for b in BLOCKS {
            let (t, i) = (flow::word(b), flow::sign(b));
            let e = if words {
                let (r, e) = ui.allocate_exact_size(vec2(wide(ui, t), 32.0), Sense::click());
                if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                look::icon(ui, pos2(r.left() + 17.0, r.center().y), i, 18.0, l.acc);
                text(ui, pos2(r.left() + 32.0, r.center().y), t, sans(TEXT), l.text, r.width() - 32.0);
                look::focus(ui, &e, l);
                look::named(e, egui::Role::Button, t)
            } else { icon_button(ui, l, i, t, false) };
            if e.clicked() { s.add(b) }
        }
        let more = icon_button(ui, l, icons::ELLIPSIS, t!("Ещё блоки"), false);
        Popup::menu(&more).width(220.0).show(|ui| for b in [Step::Switch, Step::Start] { if line(ui, l, Line { icon: flow::sign(b), label: flow::word(b), ..Default::default() }).clicked() { s.add(b) } });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if main_button(ui, l, icons::PLAY, t!("Проверить"), t!("Пройти по схеме и показать, что не закончено")).clicked() { s.check(); s.want = Some(None); ui.ctx().request_repaint() }
            if ui.add_enabled_ui(!s.redo.is_empty(), |ui| icon_button(ui, l, icons::REDO_2, t!("Повторить Ctrl+Y"), false)).inner.clicked() { s.back(true); }
            if ui.add_enabled_ui(!s.undo.is_empty(), |ui| icon_button(ui, l, icons::UNDO_2, t!("Отменить Ctrl+Z"), false)).inner.clicked() { s.back(false); }
        });
    });
}
/// What the map says of itself, in the line of the window: the verdict, how big it is, how near it is seen.
pub fn status(ui: &mut Ui, l: &Look, s: &mut Scheme) {
    let n = s.unfinished();
    let t = if n == 0 { t!("Схема верна: все пути ведут к завершению").to_string() } else { t!("Не закончено блоков: {n}", n) };
    if small(ui, l, if n == 0 { icons::CIRCLE_CHECK } else { icons::CIRCLE_ALERT }, &t, if n == 0 { l.acc } else { l.err }).clicked() {
        s.want = Some(s.faults.iter().find_map(|f| f.0).map(|k| Pick::Block(s.route.points[k].id)));
        ui.ctx().request_repaint();
    }
}
pub fn zoom(ui: &mut Ui, l: &Look, s: &mut Scheme) {
    ui.spacing_mut().item_spacing.x = 4.0;
    if small(ui, l, icons::MAXIMIZE, t!("Уместить"), l.muted).clicked() { s.canvas.fit() }
    let one = |ui: &mut Ui, i: &str, t: &str| { let (r, e) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click()); if e.hovered() { ui.painter().rect_filled(r, 4.0, l.hover); } look::icon(ui, r.center(), i, 14.0, l.muted); look::focus(ui, &e, l); look::named(e, egui::Role::Button, t).on_hover_text(t).clicked() };
    if one(ui, icons::ZOOM_IN, t!("Крупнее")) { s.canvas.nearer(1.25) }
    ui.label(egui::RichText::new(format!("{}\u{a0}%", (s.canvas.scale() * 100.0).round())).size(SMALL).color(l.muted));
    if one(ui, icons::ZOOM_OUT, t!("Мельче")) { s.canvas.nearer(0.8) }
    ui.add_space(8.0);
    ui.label(egui::RichText::new(t!("{n} {n|блок|блока|блоков}", n = s.route.points.len())).size(SMALL).color(l.muted));
}
fn small(ui: &mut Ui, l: &Look, i: &str, t: &str, ink: egui::Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t.into(), sans(SMALL), l.muted);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 24.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 4.0, l.hover); }
    look::icon(ui, pos2(r.left() + 14.0, r.center().y), i, 14.0, ink);
    ui.painter().galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, l.muted);
    look::focus(ui, &e, l);
    look::named(e, egui::Role::Button, t)
}

// ---- the panel ----

fn head(ui: &mut Ui, l: &Look, i: &str, t: &str) {
    let r = area(ui, 24.0);
    look::icon(ui, pos2(r.left() + 9.0, r.center().y), i, 18.0, l.acc);
    text(ui, pos2(r.left() + 26.0, r.center().y), t, bold(15.0), l.text, r.width() - 26.0);
    ui.add_space(12.0);
}
fn part(ui: &mut Ui, t: &str) { ui.add_space(8.0); ui.label(egui::RichText::new(t).font(bold(13.0))); ui.add_space(6.0) }
fn note(ui: &mut Ui, l: &Look, t: &str) { ui.add(egui::Label::new(egui::RichText::new(t).size(13.0).color(l.muted)).wrap()); ui.add_space(8.0) }
/// The place of a field under its name.
fn named(ui: &mut Ui, l: &Look, r: Rect, t: &str) -> Rect { text(ui, pos2(r.left(), r.top() + 8.0), t, sans(13.0), l.muted, r.width()); Rect::from_min_size(pos2(r.left(), r.top() + 20.0), vec2(r.width(), 32.0)) }
fn why(ui: &mut Ui, l: &Look, s: &Scheme, at: &str) { if let Some(b) = s.bad.as_ref().filter(|b| b.0 == at) { error(ui, l, &b.1) } }
fn typed<'a>(s: &'a Scheme, at: &str) -> Option<&'a str> { s.bad.as_ref().filter(|b| b.0 == at).map(|b| b.2.as_str()) }
/// A list under a button; the number of the line that was pressed.
#[allow(clippy::too_many_arguments)]
fn list(ui: &mut Ui, l: &Look, r: Rect, id: Id, name: &str, now: &str, rows: &[(&str, String)], long: bool) -> Option<usize> {
    let b = drop(ui, l, r, id, "", now, name, true);
    let mut out = None;
    let mut one = |ui: &mut Ui, q: &str| for (k, (i, t)) in rows.iter().enumerate().filter(|x| x.1.1.to_lowercase().contains(q)) { if line(ui, l, Line { icon: i, label: t, on: t == now, ..Default::default() }).clicked() { out = Some(k); ui.close() } };
    if !long { Popup::menu(&b).width(r.width().max(72.0)).gap(4.0).show(|ui| ScrollArea::vertical().max_height(300.0).show(ui, |ui| one(ui, ""))); return out }
    let shown = Popup::menu(&b).width(r.width().max(260.0)).gap(4.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| { let q = sought(ui, l, b.id, t!("Найти")); ScrollArea::vertical().max_height(300.0).show(ui, |ui| one(ui, &q)) });
    if shown.is_none() { forget(ui, b.id) }
    out
}
/// A value of a type: a list where all values are known, otherwise a field.
#[allow(clippy::too_many_arguments)]
fn value(ui: &mut Ui, l: &Look, s: &Scheme, p: &Project, r: Rect, at: &str, name: &str, ty: &Ty, now: Option<&Val>) -> Option<Result<Val, (String, String)>> {
    let choice = |ui: &mut Ui, v: Vec<(Val, String)>| { let rows: Vec<(&str, String)> = v.iter().map(|x| ("", x.1.clone())).collect(); let t = now.map_or(t!("Не выбрано").to_string(), |n| said(p, n)); let long = rows.len() > 12; list(ui, l, r, s.id(at), name, &t, &rows, long).map(|k| Ok(v[k].0.clone())) };
    if ty.boolean { return choice(ui, vec![(Val::Bool(true), t!("Да").into()), (Val::Bool(false), t!("Нет").into())]) }
    if !ty.refs.is_empty() { return choice(ui, values(p, ty)) }
    let (shown, hint) = match now { Some(Val::Text(t)) => (t.clone(), ""), Some(v) => (said(p, v), ""), None => (String::new(), t!("Не выбрано")) };
    let t = cell(ui, l, r, s.id(at), &shown, hint, typed(s, at), true).0?;
    let wrong = |w: &str| Some(Err((w.to_string(), t.clone())));
    if ty.num.is_some() { let n: String = t.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect(); return match n.parse::<registr::Decimal>() { Ok(d) => Some(Ok(Val::Num(d.to_string()))), Err(_) => wrong(t!("Нужно число")) } }
    if ty.date { return match typed_day(&t) { Some(d) => Some(Ok(Val::Date(d))), None => wrong(t!("Нужна дата: день.месяц.год")) } }
    Some(Ok(Val::Text(t)))
}
/// The code of a block as Registr or a person has written it, and the way to it.
fn written(ui: &mut Ui, l: &Look, s: &Scheme, x: &Point, title: &str, turns: &mut Vec<Turn>) {
    let body = s.body(x).map(|b| b.1.to_string());
    if let Some(b) = &body {
        part(ui, title);
        Frame::NONE.fill(l.side).stroke(egui::Stroke::new(1.0, l.line)).corner_radius(6).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (mut state, lines) = (0, b.split('\n').collect::<Vec<_>>());
            let tab = lines.iter().filter(|x| !x.trim().is_empty()).map(|x| x.len() - x.trim_start_matches(['\t', ' ']).len()).min().unwrap_or(0);
            for t in lines.iter().take(14) {
                let mut spans = vec![];
                let t = t.get(tab.min(t.len())..).unwrap_or("").replace('\t', "  ");
                state = crate::bsl::paint(&t, state, &mut spans);
                let mut j = crate::edit::job(&t, &spans, l, &mono(13.0));
                j.wrap = egui::text::TextWrapping { max_width: ui.available_width(), break_anywhere: false, ..Default::default() };
                ui.add(egui::Label::new(j));
            }
            if lines.len() > 14 { ui.label(egui::RichText::new("…").color(l.muted)); }
        });
    }
    if link(ui, l, icons::CODE, if body.is_some() { t!("Написать код самому") } else { t!("Написать обработчик") }).clicked() {
        let x = x.clone();
        turns.push(Box::new(move |s, out| {
            let mut at = s.body(&x).map(|b| b.0);
            if at.is_none() { let body = coded(&x).map(|c| c.2).unwrap_or_default(); s.edit("code", "", "", |d, m| { at = Some(write(d, m, &x, &body)?); Ok(()) }); }
            if let Some(n) = at { out.push(Out::Module(n + 1)) }
        }));
    }
}
fn put(turns: &mut Vec<Turn>, at: &str, x: &Point, body: String) { let (at, x) = (at.to_string(), x.clone()); turns.push(Box::new(move |s, _| { s.edit(&at, "", "", |d, m| write(d, m, &x, &body).map(|_| ())); })) }
fn refuse(turns: &mut Vec<Turn>, at: &str, (why, typed): (String, String)) { let at = at.to_string(); turns.push(Box::new(move |s, _| s.bad = Some((at, why, typed)))) }

fn side(ui: &mut Ui, l: &Look, s: &Scheme, p: &Project, o: usize, turns: &mut Vec<Turn>) {
    let Some(k) = s.chosen() else { return if let Some(k) = s.chosen_line() { one_line(ui, l, s, k, turns) } else { verdict(ui, l, s, turns) } };
    let x = &s.route.points[k];
    head(ui, l, flow::sign(x.step), flow::word(x.step));
    if !x.bar() {
        let r = area(ui, 64.0);
        let r = named(ui, l, r, t!("Название"));
        if let Some(t) = cell(ui, l, r, s.id("title"), &x.title, &change::title_of(&x.name), typed(s, "title"), true).0 { let n = x.name.clone(); turns.push(Box::new(move |s, _| { s.edit("title", &t, "", |d, _| d.set_title(&n, &t)); })) }
        ui.advance_cursor_after_rect(r.expand2(vec2(0.0, 12.0)));
        why(ui, l, s, "title");
        let r = area(ui, 64.0);
        let r = named(ui, l, r, t!("Имя в коде"));
        if let Some(t) = cell(ui, l, r, s.id("name"), &x.name, "", typed(s, "name"), true).0 { let n = x.name.clone(); turns.push(Box::new(move |s, _| { s.edit("name", &t, "", |d, _| d.rename(&n, &t)); })) }
        ui.advance_cursor_after_rect(r.expand2(vec2(0.0, 12.0)));
        why(ui, l, s, "name");
    }
    match x.step {
        Step::Task => who(ui, l, s, p, x, turns),
        Step::Condition => asks(ui, l, s, p, o, x, turns),
        Step::Action => acts(ui, l, s, p, o, x, turns),
        Step::Switch => ways(ui, l, s, x, turns),
        Step::Nested => {
            let all: Vec<&registr::meta::MetaObj> = p.cfg.objects.iter().filter(|m| m.kind == Kind::Process).collect();
            let title = |m: &registr::meta::MetaObj| if m.synonym.is_empty() { m.name.clone() } else { m.synonym.clone() };
            let now = all.iter().find(|m| m.low == x.nested.to_lowercase()).map_or_else(|| if x.nested.is_empty() { t!("Не выбран").into() } else { x.nested.clone() }, |m| title(m));
            let r = area(ui, 64.0);
            let r = named(ui, l, r, t!("Какой процесс запустить"));
            let rows: Vec<(&str, String)> = all.iter().map(|m| (icons::WORKFLOW, title(m))).collect();
            if let Some(n) = list(ui, l, r, s.id("nested"), t!("Какой процесс запустить"), &now, &rows, rows.len() > 12) { let (n, x) = (all[n].name.clone(), x.name.clone()); turns.push(Box::new(move |s, _| { s.edit("nested", "", "", |d, _| d.set_nested(&x, &n)); })) }
            note(ui, l, t!("Дальше процесс пойдёт, когда этот завершится."));
        }
        Step::Split => note(ui, l, t!("Все пути отсюда начинаются одновременно.")),
        Step::Join => note(ui, l, t!("Ждёт, пока закончатся все пути.")),
        Step::Start => note(ui, l, t!("Отсюда процесс начинается.")),
        Step::End => note(ui, l, t!("Когда процесс приходит сюда и открытых задач нет, он завершён.")),
    }
    for f in s.faults.iter().filter(|f| f.0 == Some(k)) { error(ui, l, &f.1) }
    if x.step != Step::Start || s.route.points.iter().filter(|p| p.step == Step::Start).count() > 1 { ui.add_space(12.0); if red(ui, l, t!("Удалить блок")) { turns.push(Box::new(|s, _| s.delete())) } }
    ui.add_space(24.0);
}
fn red(ui: &mut Ui, l: &Look, t: &str) -> bool { let mut c = *l; c.acc = l.err; link(ui, &c, icons::TRASH_2, t).clicked() }
fn one_line(ui: &mut Ui, l: &Look, s: &Scheme, k: usize, turns: &mut Vec<Turn>) {
    let x = &s.route.lines[k];
    let (a, b) = (&s.route.points[x.from], &s.route.points[x.to]);
    head(ui, l, icons::ARROW_DOWN, t!("Линия"));
    let name = |p: &Point| if p.bar() { flow::word(p.step).to_string() } else { p.shown().to_string() };
    note(ui, l, &match flow::answer(a, x.port) { Some(w) => t!("От «{a}», ответ «{w}», к «{b}»", a = name(a), w, b = name(b)), None => t!("От «{a}» к «{b}»", a = name(a), b = name(b)) });
    note(ui, l, t!("Чтобы повести её к другому блоку, выберите первый блок и потяните за точку на его краю."));
    if red(ui, l, t!("Удалить линию")) { turns.push(Box::new(|s, _| s.delete())) }
}
/// Nothing is chosen: whether the map is finished, and what is not.
fn verdict(ui: &mut Ui, l: &Look, s: &Scheme, turns: &mut Vec<Turn>) {
    if s.faults.is_empty() { head(ui, l, icons::CIRCLE_CHECK, t!("Схема верна")); note(ui, l, t!("Все пути ведут к завершению, у каждого условия и действия есть обработчик.")) }
    else {
        let mut c = *l; c.acc = l.err;
        head(ui, &c, icons::CIRCLE_ALERT, t!("Что не закончено"));
        for (k, t) in &s.faults {
            let g = ui.painter().layout(t.clone(), sans(TEXT), l.text, ui.available_width() - 24.0);
            let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 12.0), if k.is_some() { Sense::click() } else { Sense::hover() });
            if k.is_some() && e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
            look::icon(ui, pos2(r.left() + 9.0, r.top() + 15.0), k.map_or(icons::CIRCLE_ALERT, |k| flow::sign(s.route.points[k].step)), 16.0, l.err);
            ui.painter().galley(pos2(r.left() + 24.0, r.top() + 6.0), g, l.text);
            look::focus(ui, &e, l);
            if let (Some(k), true) = (*k, look::named(e, egui::Role::Button, t).clicked()) { turns.push(Box::new(move |s, _| { s.choose(k); s.focus = true })) }
        }
        ui.add_space(8.0);
    }
    if s.own { note(ui, l, t!("Новый блок встаёт после выбранного. Выберите блок на схеме, чтобы изменить его.")) }
}
fn who(ui: &mut Ui, l: &Look, s: &Scheme, p: &Project, x: &Point, turns: &mut Vec<Turn>) {
    let Some(t) = s.task.map(|t| &p.cfg.objects[t]) else { return note(ui, l, t!("У процесса не указан вид задач: выберите его на странице процесса.")) };
    let fields: Vec<&Field> = s.address.iter().filter_map(|a| t.fields.iter().find(|f| f.name == *a)).collect();
    let many = fields.len() > 1;
    if many { part(ui, t!("Кто выполняет")) }
    let mut none = false;
    for f in fields {
        let now = x.address.iter().find(|a| a.0.to_lowercase() == f.low && !a.1.1.is_empty()).and_then(|a| of_literal(&a.1));
        // no value of it is known before there is a base
        if !f.ty.refs.is_empty() && values(p, &f.ty).len() < 2 && now.is_none() { none = true; if !many { part(ui, t!("Кто выполняет")) } note(ui, l, &t!("«{name}»: в конфигурации нет готовых значений, их назначает код.", name = f.label())); continue }
        let name = if many { f.label() } else { t!("Кто выполняет").to_string() };
        let at = format!("who {}", f.name);
        let r = area(ui, 64.0);
        let r = named(ui, l, r, &name);
        match value(ui, l, s, p, r, &at, &name, &f.ty, now.as_ref()) {
            Some(Ok(v)) => {
                // an empty value is nobody
                let v = Some(v).filter(|v| !matches!(v, Val::Item(_, _, x) if x.is_empty()) && *v != Val::Text(String::new()));
                let (n, task, field, at) = (x.name.clone(), t.name.clone(), f.name.clone(), at.clone());
                turns.push(Box::new(move |s, _| { s.edit(&at, "", "", |d, _| d.set_address(&n, &task, &field, v.as_ref().map(to_literal).as_ref())); }));
            }
            Some(Err(e)) => refuse(turns, &at, e),
            None => {}
        }
        why(ui, l, s, &at);
    }
    if none || s.body(x).is_some() { written(ui, l, s, x, t!("Код при создании задач"), turns) }
}
fn asks(ui: &mut Ui, l: &Look, s: &Scheme, p: &Project, o: usize, x: &Point, turns: &mut Vec<Turn>) {
    let test = match s.body(x) { None => Test::default(), Some((_, b)) => match Test::read(b) { Some(t) => t, None => return written(ui, l, s, x, t!("Код условия"), turns) } };
    part(ui, t!("Условие"));
    let all = known(p, o);
    let rows: Vec<(&str, String)> = all.iter().map(|k| (crate::project::type_icon(k.ty), k.label.clone())).collect();
    let n = test.terms.len();
    if n > 1 {
        let r = area(ui, 40.0);
        let (a, b) = (t!("Верны все"), t!("Верно хотя бы одно"));
        if let Some(k) = list(ui, l, Rect::from_min_size(r.min, vec2(r.width(), 32.0)), s.id("any"), t!("Сколько условий должно быть верно"), if test.any { b } else { a }, &[("", a.into()), ("", b.into())], false) { let mut t = test.clone(); t.any = k == 1; put(turns, "any", x, t.code()) }
    }
    for i in 0..n.max(1) {
        let term = test.terms.get(i);
        let field = term.and_then(|t| all.iter().find(|k| k.path.to_lowercase() == t.field.to_lowercase()));
        let r = area(ui, 64.0);
        let mut r = named(ui, l, r, t!("Поле"));
        if n > 1 {
            r.max.x -= 36.0;
            let b = Rect::from_min_size(pos2(r.right() + 4.0, r.top()), Vec2::splat(32.0));
            if ui.scope_builder(egui::UiBuilder::new().max_rect(b), |ui| icon_button(ui, l, icons::X, t!("Убрать условие"), false)).inner.clicked() { let mut t = test.clone(); t.terms.remove(i); put(turns, "test", x, t.code()) }
        }
        let now = field.map(|f| f.label.clone()).or_else(|| term.map(|t| t.field.clone())).unwrap_or_else(|| t!("Выберите поле").into());
        if let Some(k) = list(ui, l, r, s.id(&format!("field {i}")), t!("Поле"), &now, &rows, rows.len() > 12) {
            let mut t = test.clone();
            let same = field.is_some_and(|f| f.ty.refs == all[k].ty.refs && f.ty.num.is_some() == all[k].ty.num.is_some() && f.ty.boolean == all[k].ty.boolean && f.ty.date == all[k].ty.date);
            let new = Term { field: all[k].path.clone(), sign: term.filter(|_| same).map_or("=", |t| t.sign), value: term.filter(|_| same).map_or_else(|| first(p, all[k].ty), |t| t.value.clone()) };
            if i < n { t.terms[i] = new } else { t.terms.push(new) }
            put(turns, "test", x, t.code());
        }
        let Some(term) = term else { continue };
        let Some(f) = field else { note(ui, l, t!("Такого поля у процесса нет.")); continue };
        let at = format!("value {i}");
        let r = area(ui, 64.0);
        let a = named(ui, l, Rect::from_min_size(r.min, vec2(72.0, r.height())), t!("Знак"));
        let signs = if f.ty.num.is_some() || f.ty.date { &SIGNS[..] } else { &SIGNS[..2] };
        let set = |g: &dyn Fn(&mut Term)| { let mut t = test.clone(); g(&mut t.terms[i]); t.code() };
        if let Some(k) = list(ui, l, a, s.id(&format!("sign {i}")), t!("Знак"), pretty(term.sign), &signs.iter().map(|s| ("", pretty(s).to_string())).collect::<Vec<_>>(), false) { put(turns, "test", x, set(&|t| t.sign = signs[k])) }
        let b = named(ui, l, Rect::from_min_max(pos2(r.left() + 80.0, r.top()), r.max), t!("Значение"));
        match value(ui, l, s, p, b, &at, t!("Значение"), f.ty, Some(&term.value)) { Some(Ok(v)) => put(turns, &at, x, set(&|t| t.value = v.clone())), Some(Err(e)) => refuse(turns, &at, e), None => {} }
        why(ui, l, s, &at);
        if i + 1 < n { ui.add_space(4.0); let r = area(ui, 8.0); look::rule(ui, r, l) }
    }
    if n > 0 && link(ui, l, icons::PLUS, t!("Добавить условие")).clicked() { let mut t = test.clone(); if let Some(k) = all.first() { t.terms.push(Term { field: k.path.clone(), sign: "=", value: first(p, k.ty) }); put(turns, "test", x, t.code()) } }
    written(ui, l, s, x, t!("Код, который написал Registr"), turns);
}
fn acts(ui: &mut Ui, l: &Look, s: &Scheme, p: &Project, o: usize, x: &Point, turns: &mut Vec<Turn>) {
    let now = match s.body(x) { None => None, Some((_, b)) => match Act::read(b) { Some(a) => Some(a), None => return written(ui, l, s, x, t!("Код действия"), turns) } };
    let fields: Vec<&Field> = p.cfg.objects[o].fields.iter().filter(|f| f.role != Role::Std && !f.ty.any).collect();
    let docs: Vec<&&Field> = fields.iter().filter(|f| !f.ty.refs.is_empty() && f.ty.refs.iter().all(|r| p.cfg.objects[*r].kind == Kind::Document)).collect();
    let plain: Vec<&&Field> = fields.iter().filter(|f| f.ty.count() == 1).collect();
    let methods: Vec<String> = crate::bsl::methods(&s.code.text).into_iter().filter(|m| !m.func && m.params.trim().is_empty()).map(|m| m.name).collect();
    let words = [t!("Провести документ"), t!("Записать значение в поле"), t!("Вызвать процедуру модуля")];
    let at = match &now { None => None, Some(Act::Post(_)) => Some(0), Some(Act::Set(..)) => Some(1), Some(Act::Call(_)) => Some(2) };
    let can: Vec<(usize, Act)> = [docs.first().map(|f| Act::Post(f.name.clone())), plain.first().map(|f| Act::Set(f.name.clone(), first(p, &f.ty))), methods.first().map(|m| Act::Call(m.clone()))].into_iter().enumerate().filter_map(|(k, a)| Some((k, a?))).collect();
    let r = area(ui, 64.0);
    let r = named(ui, l, r, t!("Действие"));
    if let Some(k) = list(ui, l, r, s.id("act"), t!("Действие"), at.map_or(t!("Не выбрано"), |k| words[k]), &can.iter().map(|a| ("", words[a.0].to_string())).collect::<Vec<_>>(), false) { if Some(can[k].0) != at { put(turns, "act", x, can[k].1.code()) } }
    let label = |v: &[&&Field], n: &str| v.iter().find(|f| f.low == n.to_lowercase()).map_or_else(|| n.to_string(), |f| f.label());
    let pick = |ui: &mut Ui, name: &str, now: String, rows: Vec<String>| { let r = area(ui, 64.0); let r = named(ui, l, r, name); list(ui, l, r, s.id("what"), name, &now, &rows.into_iter().map(|t| ("", t)).collect::<Vec<_>>(), false) };
    match &now {
        None => if docs.is_empty() { note(ui, l, t!("Чтобы проводить документ, дайте процессу реквизит с типом этого документа.")) },
        Some(Act::Post(f)) => if let Some(k) = pick(ui, t!("Документ"), label(&docs, f), docs.iter().map(|f| f.label()).collect()) { put(turns, "act", x, Act::Post(docs[k].name.clone()).code()) },
        Some(Act::Set(f, v)) => {
            if let Some(k) = pick(ui, t!("Поле"), label(&plain, f), plain.iter().map(|f| f.label()).collect()) { put(turns, "act", x, Act::Set(plain[k].name.clone(), first(p, &plain[k].ty)).code()) }
            if let Some(y) = plain.iter().find(|y| y.low == f.to_lowercase()) {
                let r = area(ui, 64.0);
                let r = named(ui, l, r, t!("Значение"));
                match value(ui, l, s, p, r, "set", t!("Значение"), &y.ty, Some(v)) { Some(Ok(v)) => put(turns, "set", x, Act::Set(f.clone(), v).code()), Some(Err(e)) => refuse(turns, "set", e), None => {} }
                why(ui, l, s, "set");
            }
        }
        Some(Act::Call(m)) => if let Some(k) = pick(ui, t!("Процедура"), m.clone(), methods.clone()) { put(turns, "act", x, Act::Call(methods[k].clone()).code()) },
    }
    written(ui, l, s, x, t!("Код, который написал Registr"), turns);
}
fn ways(ui: &mut Ui, l: &Look, s: &Scheme, x: &Point, turns: &mut Vec<Turn>) {
    part(ui, t!("Варианты"));
    let mut set = |at: String, typed: String, v: Vec<(String, i32)>| { let n = x.name.clone(); turns.push(Box::new(move |s: &mut Scheme, _: &mut Vec<Out>| { s.edit(&at, &typed, "", |d, _| d.set_ways(&n, &v)); })) };
    for (k, w) in x.ports.iter().enumerate() {
        let r = area(ui, 38.0);
        let at = format!("way {}", w.1);
        if let Some(t) = cell(ui, l, Rect::from_min_size(r.min, vec2(r.width() - 36.0, 32.0)), s.id(&at), &w.0, "", typed(s, &at), true).0 { let mut v = x.ports.clone(); v[k].0 = t.clone(); set(at.clone(), t, v) }
        let b = Rect::from_min_size(pos2(r.right() - 32.0, r.top()), Vec2::splat(32.0));
        if x.ports.len() > 1 && ui.scope_builder(egui::UiBuilder::new().max_rect(b), |ui| icon_button(ui, l, icons::X, t!("Убрать вариант"), false)).inner.clicked() { let mut v = x.ports.clone(); v.remove(k); set("ways".into(), String::new(), v) }
        why(ui, l, s, &at);
    }
    if link(ui, l, icons::PLUS, t!("Добавить вариант")).clicked() {
        let mut v = x.ports.clone();
        let name = (1..).map(|n| format!("Вариант{n}")).find(|n| !v.iter().any(|w| w.0 == *n)).unwrap_or_default();
        v.push((name, v.iter().map(|w| w.1).max().unwrap_or(4).max(4) + 1));
        set("ways".into(), String::new(), v);
    }
    written(ui, l, s, x, t!("Код выбора"), turns);
}
