//! The window of a report: what it is about at the top, the document, and the settings at the side. The mockup is `docs/hisobot.html`.
//! Over the document is its chart (`chart.rs`): what is chosen in one of them is seen in the other, a double click shows the documents behind a number.
//! A report is composed as soon as it is opened, with what the person chose the last time.
use crate::chart::{self, Sight, Did, Pane, Show, covers};
use crate::fields::{self, Around};
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, link, main_button, plain_button, sans};
use crate::sheets;
use eframe::egui::{self, Align, Color32, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::Decimal;
use registr::choice::{Folders, Wish};
use registr::interp::Interp;
use registr::meta::{Field, Role, Ty};
use registr::objects::Obj;
use registr::report::Key as Of;
use registr::settings::Store;
use registr::report::{Cond, Drill, HOW, Item, Made, Maker, Page, Plain, Report, Setup, Sort, Span, Unit, how_text, needs_value};
use registr::sheet::{Row, Sheet, sheet};
use registr::ui::{Cell, Edit};
use registr::users::Login;
use registr::value::{self, Value, date_text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Who composes: a thread, or this one when the base lives in memory or a debugger waits for the only connection.
pub struct Cook { root: PathBuf, base: String, /** Whose work the window is: a report shows no more. */ who: Login, maker: Option<Maker> }
impl Cook {
    pub fn new(root: &Path, base: &str, who: Login) -> Cook { Cook { root: root.into(), base: base.into(), who, maker: None } }
    pub fn base(&self) -> &str { &self.base }
    pub fn alone(&self) -> bool { self.base == ":memory:" || std::env::var_os("REGISTR_DEBUG").is_some() }
    pub fn busy(&self) -> bool { self.maker.as_ref().is_some_and(Maker::busy) }
    pub fn cancel(&mut self) { if let Some(m) = &mut self.maker { m.cancel() } }
}

// ---- what is kept between visits

/// The last choice and the variants of the person: they are in the base, so any computer has them.
struct Book { of: String, last: String, own: Vec<(String, String)>, /** What the base has: only what is new goes there. */ was: (String, Vec<(String, String)>) }
/// The last choice has this key; texts begin with a mark, modules may keep here something of theirs.
const LAST: &str = "Последний";
const MARK: &str = "registr\n";
impl Book {
    /// `dir`: where the program kept all this in files, before bases had a place for it. `base` with its user: a part of the name of a file.
    fn open(i: &Interp, meta: usize, dir: &Path, base: &str) -> Book {
        let of = format!("Отчет.{}", i.cfg.objects[meta].name);
        let texts = |s: Store| i.settings(s, &of).unwrap_or_default().into_iter().filter_map(|(k, v)| if let Value::Str(t) = v { Some((k, t.strip_prefix(MARK)?.to_string())) } else { None }).collect::<Vec<_>>();
        let mut b = Book { last: texts(Store::Reports).into_iter().find(|x| x.0 == LAST).map(|x| x.1).unwrap_or_default(), own: texts(Store::Variants), of, was: Default::default() };
        b.was = (b.last.clone(), b.own.clone());
        // the same on every computer and with every version
        let key = format!("{base}\n{}", i.cfg.objects[meta].name).bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        b.take(i, &dir.join(format!("{key:016x}.txt")), !base.starts_with(":memory:"));
        b
    }
    /// What a file of an earlier version has goes to the base once; what the base has already is newer. The file stays under another name.
    fn take(&mut self, i: &Interp, file: &Path, keep: bool) {
        let Ok(t) = std::fs::read_to_string(file) else { return };
        let (mut last, mut own) = (String::new(), vec![]);
        for l in t.lines() {
            if let Some(n) = l.strip_prefix("save\t") { own.push((n.to_string(), String::new())); continue }
            let to = own.last_mut().map_or(&mut last, |o: &mut (String, String)| &mut o.1);
            to.push_str(l);
            to.push('\n');
        }
        if self.last.is_empty() { self.last = last }
        for o in own { if self.own.iter().all(|x| x.0 != o.0) { self.own.push(o) } }
        if keep && self.write(i).is_ok() { let _ = std::fs::rename(file, file.with_extension("old")); }
    }
    /// The charts of the variants: name and choice.
    fn charts(&self) -> BTreeMap<String, Sight> { self.last.lines().filter_map(|l| { let (n, c) = l.strip_prefix("chart\t")?.split_once('\t')?; Some((n.to_string(), Sight::read(c)?)) }).collect() }
    fn write(&mut self, i: &Interp) -> Result<(), String> {
        let text = |t: &str| Some(Value::str(&format!("{MARK}{t}")));
        let mut all = vec![];
        if self.last != self.was.0 { all.push((Store::Reports, self.of.as_str(), LAST, text(&self.last))) }
        for o in self.own.iter().filter(|o| !self.was.1.contains(o)) { all.push((Store::Variants, &self.of, &o.0, text(&o.1))) }
        for o in self.was.1.iter().filter(|o| self.own.iter().all(|x| x.0 != o.0)) { all.push((Store::Variants, &self.of, &o.0, None)) }
        i.keep_settings(&all).map_err(|x| t!("Настройки отчёта не сохранены: {x}", x = x.text))?;
        self.was = (self.last.clone(), self.own.clone());
        Ok(())
    }
    /// The value of a line of the last choice.
    fn word(&self, k: &str) -> Option<&str> { self.last.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('\t')) }
}

/// What the person asks the window around for.
#[derive(Default)]
pub struct Asks { /** A thing behind a cell. */ pub open: Option<Value>, pub print: bool, pub said: Option<String> }
pub struct Window {
    pub r: Report, pub s: Setup, /** The variant of the person that is chosen. */ own: Option<String>, book: Book,
    /// What the document was made of.
    shown: Option<Setup>, pub doc: Option<Rc<Obj>>, said: Vec<String>, pub error: Option<String>, made: (i64, u128), count: u64,
    pub numbers: Vec<Decimal>, panel: bool, /** When to compose after a change. */ due: Option<Instant>, since: Option<Instant>,
    /// The chart of the document, its view for each variant, and what is chosen by both.
    pub pane: Option<Pane>, views: BTreeMap<String, Sight>, pub sel: HashSet<Of>, /** Chosen on the chart: the table marks it. */ pub picked: Vec<[usize; 4]>, show: Option<usize>, /** Rows of the document over its table. */ top: usize,
    pub dig: Option<Dig>,
    cells: HashMap<String, Cell>, name: String, dates: [String; 2], find: String,
}
/// The documents behind a number: `found` is nothing while they are looked for.
pub struct Dig { pub title: String, pub found: Option<Result<Drill, String>>, since: Instant, keys: Vec<Of>, pub sum: String, /** Just opened by the keyboard: the focus goes there. */ fresh: bool, /** Where it returns. */ back: Option<Id> }
/// Where the value of a condition is.
#[derive(Clone, Copy, PartialEq)]
enum At { Param(usize), Filter(usize) }
/// What a click in the side panel does with an item of a list.
enum Move { Up, Down, Off }

fn same(a: &Setup, b: &Setup) -> bool { let mut a = a.clone(); a.auto = b.auto; a == *b }
fn kind(title: String, ty: Ty) -> Field { Field { low: title.to_lowercase(), name: title.clone(), title, ty, rule: None, role: Role::Attr, required: false, side: "", flag: String::new(), index: false } }
/// A number as people read it: groups of three, no zeros at the end.
fn number(n: Decimal) -> String {
    let t = n.round_dp(2).normalize().abs().to_string();
    let (a, b) = t.split_once('.').map_or((t.as_str(), String::new()), |(a, b)| (a, format!(",{b:0<2}")));
    let mut o = String::new();
    for (k, c) in a.chars().enumerate() { if k > 0 && (a.len() - k) % 3 == 0 { o.push('\u{a0}') } o.push(c) }
    format!("{}{o}{b}", if n.is_sign_negative() && !n.is_zero() { "-" } else { "" })
}
/// A name and its number in the line at the bottom; a click copies the number.
fn figure(ui: &mut Ui, l: &Look, t: &str, x: &str) {
    let mut j = egui::text::LayoutJob::default();
    j.append(&format!("{t}: "), 0.0, egui::TextFormat { font_id: sans(13.0), color: l.muted, ..Default::default() });
    j.append(x, 0.0, egui::TextFormat { font_id: bold(13.0), color: l.text, ..Default::default() });
    if ui.add(egui::Label::new(j).sense(Sense::click())).on_hover_text(t!("Копировать")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { ui.copy_text(x.replace('\u{a0}', "")) }
}

impl Window {
    /// `dir`: where an earlier version kept choices.
    pub fn open(i: &Interp, meta: usize, dir: &Path, base: &str) -> Result<Option<Window>, String> {
        let e = |x: registr::interp::Exc| x.to_string();
        let Some(r) = Report::open(i, meta).map_err(e)? else { return Ok(None) };
        let book = Book::open(i, meta, dir, base);
        let now = value::now();
        let (s, own) = if book.last.is_empty() {
            let mut s = r.setup(i, "").map_err(e)?;
            // filters by references are what people ask for first: two of them wait at hand
            if s.filter.is_empty() {
                let refs: Vec<String> = r.fields.iter().filter(|f| !f.sum).take(12).filter(|f| !r.type_of(i, &f.path).refs.is_empty()).map(|f| f.path.clone()).take(2).collect();
                s.filter = refs.into_iter().map(|path| Cond { path, on: false, how: "Равно".into(), value: Plain::None }).collect();
            }
            (s, None)
        } else {
            let was = book.word("at").and_then(|t| t.parse().ok()).unwrap_or(0);
            (r.read(i, &book.last, now, was).map_err(e)?, book.word("own").map(String::from).filter(|n| book.own.iter().any(|o| o.0 == *n)))
        };
        let (panel, views) = (book.word("panel") == Some("1"), book.charts());
        Ok(Some(Window { r, s, own, book, shown: None, doc: None, said: vec![], error: None, made: (0, 0), count: 0, numbers: vec![], panel, due: Some(Instant::now()), since: None, pane: None, views, sel: HashSet::new(), picked: vec![], show: None, top: 0, dig: None, cells: HashMap::new(), name: String::new(), dates: Default::default(), find: String::new() }))
    }
    pub fn meta(&self) -> usize { self.r.meta }
    pub fn title(&self) -> &str { &self.r.title }
    pub fn again(&mut self) { self.due = Some(Instant::now()) }
    /// As a page asks for it: this variant for this period.
    pub fn show(&mut self, i: &Interp, variant: &str, span: Span) { if !variant.is_empty() && self.variant() != variant { if let Ok(s) = self.r.setup(i, variant) { (self.s, self.own) = (s, None) } } if self.s.span.is_some() { self.s.span = Some(span) } self.again() }
    fn keep(&mut self, i: &Interp) -> Option<String> {
        self.book.last = format!("at\t{}\npanel\t{}\n{}{}", value::now(), self.panel as u8, self.own.as_ref().map(|n| format!("own\t{n}\n")).unwrap_or_default(), self.views.iter().map(|(n, c)| format!("chart\t{n}\t{}\n", c.write())).collect::<String>() + &self.s.write(&i.cfg));
        self.book.write(i).err()
    }
    /// After a change of the person: kept, and composed when it goes by itself. `typed`: more letters may come.
    fn changed(&mut self, i: &Interp, typed: bool) -> Option<String> {
        if self.s.auto { self.due = Some(Instant::now() + if typed { Duration::from_millis(500) } else { Duration::ZERO }) }
        self.keep(i)
    }
    /// The variant as the file has it: those of the person have a star.
    fn variant(&self) -> String { self.own.as_ref().map_or_else(|| self.s.variant.clone(), |n| format!("*{n}")) }
    fn put(&mut self, m: Made) {
        self.since = None;
        self.made = (value::now(), m.took);
        self.shown = Some(m.setup);
        self.numbers.clear();
        self.sel.clear();
        self.picked.clear();
        let tints = self.pane.take().map(|p| p.choice.view.tints);
        (self.dig, self.show, self.top) = (None, None, 0);
        match m.page {
            Ok((mut p, said)) => {
                let (fixed, auto) = (p.fixed, p.auto.take());
                let d = p.data();
                let own: Vec<usize> = (0..d.rows.len()).filter(|r| d.rows[*r].chart.is_some()).collect();
                let first = match (&own[..], &auto) {
                    ([one], _) => d.rows[*one].chart.as_ref().map(|c| ((**c).clone(), *one + 1)),
                    ([], Some(c)) => Some((c.clone(), d.rows.iter().position(|r| r.cells.values().any(|c| c.style.border.iter().any(|b| b.is_some_and(|w| w > 0)))).unwrap_or(0))),
                    _ => None,
                };
                if let Some((c, top)) = first {
                    let mut choice = self.views.get(&self.variant()).cloned().unwrap_or_else(|| Sight { show: if own.is_empty() { Show::Table } else { Show::Both }, view: Default::default() });
                    if let Some(t) = tints { choice.view.tints = t }
                    (self.pane, self.top) = (Some(Pane::new(self.variant(), c, choice)), top);
                }
                let x = Sheet::new(d);
                x.props.borrow_mut().insert("фиксациясверху", Value::int(fixed as i64));
                (self.doc, self.said, self.error) = (Some(Rc::new(Obj::Sheet(Box::new(x)))), said, None);
                self.count += 1;
            }
            Err(x) => { self.error = Some(x); self.doc = None }
        }
    }
    #[cfg(test)]
    pub fn sight(&self) -> Option<Show> { self.pane.as_ref().map(|p| p.choice.show) }
    /// The chart is seen in another way: kept for the next visit.
    pub fn sighted(&mut self, i: &Interp) -> Option<String> { let p = self.pane.as_ref()?; self.views.insert(p.of.clone(), p.choice.clone()); self.keep(i) }
    /// The document as it is printed and saved: with the chart as it is seen now.
    pub fn paper(&self) -> Option<Rc<Obj>> {
        let (o, Some(p)) = (self.doc.as_ref()?, &self.pane) else { return self.doc.clone() };
        let s = sheet(o)?;
        let (show, mut d, mut folded) = (p.choice.show, s.data.borrow().clone(), s.folded.borrow().clone());
        let own = d.rows.iter().position(|r| r.chart.is_some());
        if show == Show::Table && own.is_none() { return Some(o.clone()) }
        let c = Rc::new(p.chart.with(&p.choice.view));
        let mut fixed = s.number("фиксациясверху");
        match (own, show) {
            (Some(k), Show::Table) => d.rows[k].chart = None,
            (Some(k), _) => d.rows[k].chart = Some(c),
            (None, _) => {
                let cols = d.rows.first().map(|r| r.cols.clone()).unwrap_or_default();
                d.rows.insert(self.top, Row { chart: Some(c), height: Some(0.0), cols, ..Default::default() });
                folded = folded.into_iter().map(|r| if r >= self.top { r + 1 } else { r }).collect();
                if fixed >= self.top { fixed += 1 }
            }
        }
        if show == Show::Chart { d.rows.truncate(own.unwrap_or(self.top) + 1); fixed = 0; folded.clear() }
        let x = Sheet::new(d);
        *x.props.borrow_mut() = s.props.borrow().clone();
        x.props.borrow_mut().insert("фиксациясверху", Value::int(fixed as i64));
        *x.folded.borrow_mut() = folded;
        Some(Rc::new(Obj::Sheet(Box::new(x))))
    }

    // ---- what is chosen

    /// The period in words, for what has none of its own.
    fn when(&self) -> String { self.shown.as_ref().and_then(|s| s.span).map(|s| s.text().to_lowercase()).unwrap_or_default() }
    /// Chosen on the chart: again takes it away, `add` keeps the others.
    fn pick(&mut self, keys: Vec<Of>, add: bool) {
        let was = keys.iter().all(|k| self.sel.contains(k));
        if !add && was && self.sel.len() == keys.len() { self.sel.clear() } else if add && was { for k in &keys { self.sel.remove(k); } } else { if !add { self.sel.clear() } self.sel.extend(keys) }
        if let Some(s) = self.doc.as_ref().and_then(sheet) { s.chosen.borrow_mut().clear() }
        self.numbers.clear();
        self.seek();
    }
    fn clear_picked(&mut self) { self.sel.clear(); self.picked.clear(); if let Some(p) = &mut self.pane { p.choose(&self.sel) } }
    /// Marks the cells of what is chosen on the chart, opens their groups and shows the first of them.
    fn seek(&mut self) {
        self.picked.clear();
        if let Some(p) = &mut self.pane { p.choose(&self.sel) }
        let Some(s) = self.doc.as_ref().and_then(sheet) else { return };
        if self.sel.is_empty() { return }
        let d = s.data.borrow();
        // a group is marked when all that is in it is
        let mut up: HashSet<&[(String, Plain)]> = self.sel.iter().flat_map(|k| (1..k.len()).map(|n| &k[..n])).collect();
        for k in d.rows.iter().flat_map(|r| r.cells.values()).filter_map(|c| c.key.as_deref()) { if !up.is_empty() && k.len() > 1 && !covers(&self.sel, k) { for n in 1..k.len() { up.remove(&k[..n]); } } }
        for (y, r) in d.rows.iter().enumerate() { for (x, c) in &r.cells {
            if !c.key.as_deref().is_some_and(|k| covers(&self.sel, k) || up.contains(&k[..])) { continue }
            let to = x + c.span.0;
            match self.picked.last_mut() { Some(m) if m[0] == y && m[3] + 1 == *x => m[3] = to, _ => self.picked.push([y, *x, y + c.span.1, to]) }
        } }
        let mut f = s.folded.borrow_mut();
        if !f.is_empty() { for m in &self.picked {
            let mut level = d.rows[m[0]].level;
            for q in (0..m[0]).rev() { match (d.rows[q].level, level) { (Some(a), Some(b)) if a < b => { f.remove(&q); level = Some(a); if a == 0 { break } } (None, _) | (_, None) => break, _ => {} } }
        } }
        self.show = self.picked.first().map(|m| m[0]);
    }
    /// The cells chosen in the table mark the chart.
    fn follow(&mut self) {
        self.picked.clear();
        self.sel.clear();
        let Some(s) = self.doc.as_ref().and_then(sheet) else { return };
        self.numbers = sheets::numbers(s);
        let Some(p) = self.pane.as_mut().filter(|p| p.choice.show == Show::Both) else { return };
        let d = s.data.borrow();
        for [t, a, b, r] in s.chosen.borrow().iter() { for y in d.rows.iter().skip(*t).take(b - t + 1) { for (_, c) in y.cells.range(a..=r) { if let Some(k) = &c.key { if !self.sel.contains(&**k) { self.sel.insert((**k).clone()); } } } } }
        p.choose(&self.sel);
    }
    /// The resource of a column: as the chart has them, or by the header over it.
    fn sum_of(&self, r: usize, c: usize) -> String {
        let Some(s) = self.doc.as_ref().and_then(sheet) else { return String::new() };
        let d = s.data.borrow();
        let sums: Vec<&str> = self.r.fields.iter().filter(|f| f.sum).map(|f| f.title.as_str()).collect();
        for y in (0..r.min(s.number("фиксациясверху"))).rev() { let (y, x) = d.owner(y, c); if let Some(t) = d.rows[y].cells.get(&x).map(|x| x.text.as_str()).filter(|t| sums.contains(t) || self.pane.as_ref().is_some_and(|p| p.chart.sums.iter().any(|s| s == t))) { return t.into() } }
        // one resource has no name in the header of a cross table
        self.pane.as_ref().map(Pane::sum).filter(|t| !t.is_empty()).or_else(|| self.s.fields.iter().filter(|f| f.on).find_map(|f| self.r.fields.iter().find(|x| x.sum && x.path == f.path)).map(|f| f.title.clone())).unwrap_or_default()
    }
    /// What a row is of: `Кольцо, май 2026`.
    fn name_of(&self, key: &Of) -> String {
        let when = self.when();
        if let Some(t) = self.pane.as_ref().and_then(|p| p.name_of(key, &when)) { return t }
        let Some(s) = self.doc.as_ref().and_then(sheet) else { return String::new() };
        let d = s.data.borrow();
        let mut out: Vec<String> = vec![];
        let mut dated = false;
        for n in (1..=key.len()).rev() {
            let date = matches!(key[n - 1].1, Plain::Date(_));
            dated |= date;
            if let Some(t) = d.rows.iter().flat_map(|r| r.cells.values()).find(|c| !matches!(c.value, Some(Value::Num(_))) && !c.text.is_empty() && c.key.as_deref().is_some_and(|k| k[..] == key[..n])).map(|c| c.text.clone()) { out.push(if date && !out.is_empty() { t.to_lowercase() } else { t }) }
        }
        if !dated && !when.is_empty() { out.push(when) }
        out.join(", ")
    }
    /// Asks for the documents behind a number.
    fn dig(&mut self, ctx: &Context, i: &Interp, cook: &mut Cook, keys: Vec<Of>, title: String, sum: String) {
        let Some(setup) = self.shown.clone() else { return };
        let found = if cook.alone() { Some(self.r.drill(i, &setup, &keys, &sum).map_err(|x| x.text.clone())) } else { cook.maker.as_mut().map_or(Some(Err(t!("Отчёт ещё не сформирован").into())), |m| { m.drill(self.r.meta, setup, keys.clone(), &sum); None }) };
        self.dig = Some(Dig { title, found, since: Instant::now(), keys, sum, fresh: !ctx.input(|i| i.pointer.any_released()), back: ctx.memory(|m| m.focused()) });
    }
    fn shut(&mut self, ctx: &Context, cook: &mut Cook) { if let Some(b) = self.dig.take().and_then(|d| d.back) { ctx.memory_mut(|m| m.request_focus(b)) } if let Some(m) = &mut cook.maker { m.stop_drill() } }
    /// Orders what is due and takes what is ready.
    pub fn tick(&mut self, ctx: &Context, i: &Interp, cook: &mut Cook) {
        if let Some(d) = self.due {
            let now = Instant::now();
            if d > now { ctx.request_repaint_after(d - now) } else {
                self.due = None;
                if cook.alone() {
                    i.messages.borrow_mut().clear();
                    let page: Result<Page, String> = self.r.compose(i, &self.s).map_err(|x| x.text.clone());
                    let said = i.messages.borrow_mut().drain(..).collect();
                    self.put(Made { meta: self.r.meta, setup: self.s.clone(), page: page.map(|p| (p, said)), took: now.elapsed().as_millis() });
                } else {
                    let (root, base, who) = (&cook.root, &cook.base, &cook.who);
                    let m = cook.maker.get_or_insert_with(|| { let c = ctx.clone(); Maker::start_as(root, base, who.clone(), move || c.request_repaint()) });
                    m.knows(i, self.r.meta);
                    m.order(self.r.meta, self.s.clone());
                    self.since = Some(now);
                }
            }
        }
        if let Some(m) = cook.maker.as_mut().and_then(Maker::take) { if m.meta == self.r.meta { self.put(m) } }
        if let Some(x) = cook.maker.as_mut().and_then(Maker::take_drill) { if let Some(d) = self.dig.as_mut().filter(|d| x.meta == self.r.meta && d.keys == x.keys && d.sum == x.sum) { d.found = Some(x.drill) } }
        if self.dig.as_ref().is_some_and(|d| d.found.is_none()) { ctx.request_repaint_after(Duration::from_millis(200)) }
        if cook.busy() { ctx.request_repaint_after(Duration::from_millis(200)) } else { self.since = None }
    }
    fn step(&mut self, i: &Interp, by: i64) -> Option<String> { let s = self.s.span?; self.s.span = Some(s.step(by)); self.changed(i, false) }
    pub fn keys(&mut self, ctx: &Context, i: &Interp, cook: &mut Cook) -> Asks {
        let mut a = Asks::default();
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::NONE, Key::F5) { self.again() }
        if hit(Modifiers::ALT, Key::ArrowLeft) { a.said = self.step(i, -1) }
        if hit(Modifiers::ALT, Key::ArrowRight) { a.said = self.step(i, 1) }
        if hit(Modifiers::COMMAND, Key::P) { a.print = self.doc.is_some() }
        if cook.busy() && hit(Modifiers::NONE, Key::Escape) { cook.cancel(); a.said = Some(t!("Формирование прервано").into()) }
        if !egui::Popup::is_any_open(ctx) && (self.dig.is_some() || !self.sel.is_empty()) && hit(Modifiers::NONE, Key::Escape) {
            if self.dig.is_some() { self.shut(ctx, cook) } else { self.clear_picked(); self.numbers.clear(); if let Some(s) = self.doc.as_ref().and_then(sheet) { s.chosen.borrow_mut().clear() } }
        }
        a
    }

    // ---- drawing

    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, cook: &mut Cook) -> Asks {
        let mut a = Asks::default();
        Panel::top("report head").show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 24, right: 16, top: 12, bottom: 12 })).show(ui, |ui| {
            self.head(ui, l, i, &mut a);
            ui.add_space(8.0);
            self.quick(ui, l, i, &mut a);
        });
        Panel::bottom("report status").exact_size(32.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 24, right: 16, top: 0, bottom: 0 })).show(ui, |ui| self.status(ui, l, cook));
        if self.dig.is_some() { Panel::right("report documents").resizable(true).default_size(344.0).size_range(280.0..=520.0).show_separator_line(false).frame(Frame::NONE.fill(l.side).inner_margin(Margin { left: 16, right: 8, top: 12, bottom: 8 })).show(ui, |ui| self.documents(ui, l, cook, &mut a)); }
        else if self.panel { Panel::right("report set").resizable(true).default_size(304.0).size_range(260.0..=480.0).show_separator_line(false).frame(Frame::NONE.fill(l.side).inner_margin(Margin { left: 12, right: 12, top: 4, bottom: 8 })).show(ui, |ui| self.side(ui, l, i, &mut a)); }
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let all = ui.max_rect();
            if self.doc.is_some() && self.shown.as_ref().is_some_and(|s| !same(s, &self.s)) && !self.s.auto { self.warn(ui, l, t!("Настройки изменены, отчёт ещё старый. Нажмите «Сформировать».")) }
            if self.shown.as_ref().is_some_and(|s| s.groups.is_some()) && self.doc.as_ref().and_then(sheet).is_some_and(|s| s.data.borrow().rows.iter().all(|r| r.level.is_none())) { self.line(ui, l, icons::SEARCH, l.muted, t!("По этим условиям данных нет. Выберите другой период или уберите отбор.")) }
            for t in self.said.iter().take(3) { self.warn(ui, l, t) }
            if let Some(t) = &self.error { middle(ui, l, icons::CIRCLE_X, l.err, t!("Отчёт не сформирован"), t) }
            else if let Some(o) = &self.doc {
                let o = o.clone();
                ui.spacing_mut().item_spacing.y = 0.0;
                let table = self.over(ui, l, i, cook, all, &mut a);
                if table {
                    let both = self.pane.as_ref().is_some_and(|p| p.choice.show == Show::Both);
                    let mut done = sheets::Done { skip: if both { self.top } else { 0 }, charts: self.pane.is_none(), marks: self.picked.clone(), show: self.show.take(), ..Default::default() };
                    sheets::view(ui, l, &o, Id::unique(("report", self.r.meta, self.count)), all.bottom() + 3.0, true, &mut done);
                    if done.said.is_some() { a.said = done.said.take() }
                    if done.chosen { self.follow() }
                    if let Some((r, c)) = done.open {
                        let (link, key, number) = sheet(&o).and_then(|s| s.data.borrow().rows.get(r)?.cells.get(&c).map(|c| (c.details.clone().filter(|v| matches!(v, Value::Ref(_, id) if *id != [0; 16])), c.key.clone(), matches!(c.value, Some(Value::Num(_)))))).unwrap_or_default();
                        match (link, key) { (Some(v), _) => a.open = Some(v), (None, Some(k)) => { let sum = if number { self.sum_of(r, c) } else { self.pane.as_ref().map(Pane::sum).unwrap_or_else(|| self.sum_of(r, c)) }; self.dig(ui.ctx(), i, cook, vec![(*k).clone()], self.name_of(&k), sum) } _ => {} }
                    }
                }
            }
            else if !cook.busy() { middle(ui, l, icons::CHART_COLUMN, l.muted, t!("Отчёт не сформирован"), if self.s.auto { t!("Выберите период или нажмите F5") } else { t!("Нажмите «Сформировать»") }) }
            ui.painter().hline(all.x_range(), all.top(), Stroke::new(1.0, l.line));
            ui.painter().hline(all.x_range(), all.bottom(), Stroke::new(1.0, l.line));
            if self.panel || self.dig.is_some() { ui.painter().vline(all.right(), all.y_range(), Stroke::new(1.0, l.line)); }
        });
        a
    }
    /// The chart over the table; false: there is no table under it.
    fn over(&mut self, ui: &mut Ui, l: &Look, i: &Interp, cook: &mut Cook, all: Rect, a: &mut Asks) -> bool {
        if self.pane.as_ref().is_none_or(|p| p.choice.show == Show::Table) { return true }
        let l = if sheets::as_paper(ui) { &look::LIGHT } else { l };
        let paper = sheets::paint(if l.dark { registr::chart::NIGHT.paper } else { [255; 3] });
        ui.painter().rect_filled(Rect::from_min_max(ui.cursor().min, all.max), 0.0, paper);
        // the lines over the table are the title of the chart
        let mut lines: Vec<(f32, String)> = self.doc.as_ref().and_then(sheet).map(|s| s.data.borrow().rows.iter().take(self.top).filter_map(|r| r.cells.values().next().filter(|c| !c.text.trim().is_empty()).map(|c| (c.style.font.as_ref().map_or(8.0, |f| f.size), c.text.trim().trim_start_matches(t!("Параметры: {t}", t = "").trim_end()).trim_start().to_string()))).collect()).unwrap_or_default();
        let title = if lines.first().is_some_and(|x| x.0 >= 12.0) { lines.remove(0).1 } else { self.r.title.clone() };
        let note = lines.into_iter().map(|x| x.1).collect::<Vec<_>>().join(". ");
        let when = self.when();
        if self.bare() { self.nothing(ui, l, i, (&title, &note), a); return false }
        let Some(p) = &mut self.pane else { return true };
        let (made, both) = (p.draw(ui, l, Id::unique("report chart"), all.bottom(), (&title, &note), &when, &self.sel), p.choice.show == Show::Both);
        for d in made { match d {
            Did::View => { a.said = self.sighted(i) }
            Did::Pick(k, add) => self.pick(k, add),
            Did::Open(k, t) => { self.sel.clear(); self.pick(k.clone(), false); let sum = self.pane.as_ref().map(Pane::sum).unwrap_or_default(); self.dig(ui.ctx(), i, cook, k, t, sum) }
            Did::Clear => if !self.sel.is_empty() { self.clear_picked() },
            Did::Say(t) => a.said = Some(t),
        } }
        both
    }
    /// The chart of the variant has nothing to show.
    fn bare(&self) -> bool { self.pane.as_ref().is_some_and(|p| p.choice.show != Show::Table && p.chart.series.iter().all(|s| s.values.iter().all(Option::is_none))) }
    /// Instead of an empty chart: what was asked for and the nearest way out.
    fn nothing(&mut self, ui: &mut Ui, l: &Look, i: &Interp, (title, note): (&str, &str), a: &mut Asks) {
        let r = ui.available_rect_before_wrap();
        let mut y = r.top() + 25.0;
        for (t, f) in [(title, bold(19.0)), (note, sans(SMALL))] { look::text(ui, pos2(r.left() + 28.0, y), t, f, l.text, r.width() - 44.0); y += 23.0 }
        let on: Vec<usize> = (0..self.s.filter.len()).filter(|k| self.s.filter[*k].on).collect();
        middle(ui, l, icons::CHART_COLUMN, l.muted, t!("Данных нет"), &if on.is_empty() { self.when() } else { t!("{when}, с отбором", when = self.when()) });
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), r.top() + r.height() * 0.4 + 44.0), r.max)).layout(Layout::top_down(Align::Center)));
        if !on.is_empty() { if link(&mut u, l, icons::X, t!("Снять отбор")).clicked() { for k in on { self.clear(At::Filter(k)) } a.said = self.changed(i, false) } }
        else if let Some(s) = self.s.span { if link(&mut u, l, icons::CHEVRON_LEFT, t!("Предыдущий период")).clicked() { self.s.span = Some(s.step(-1)); a.said = self.changed(i, false) } }
    }
    /// The panel with the documents behind a number.
    fn documents(&mut self, ui: &mut Ui, l: &Look, cook: &mut Cook, a: &mut Asks) {
        let Some(d) = &mut self.dig else { return };
        let mut shut = false;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal_top(|ui| {
            let w = ui.available_width() - 40.0;
            ui.allocate_ui(vec2(w, 40.0), |ui| ui.vertical(|ui| {
                look::caption(ui, l, t!("Расшифровка"));
                ui.add(egui::Label::new(RichText::new(&d.title).font(bold(15.0))).truncate()).on_hover_text(&d.title);
                ui.set_min_width(w);
            }));
            let b = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false);
            if std::mem::take(&mut d.fresh) { b.request_focus() }
            shut = b.clicked();
        });
        match &d.found {
            None => if d.since.elapsed() > Duration::from_millis(200) { ui.add_space(12.0); ui.horizontal(|ui| { ui.add(egui::Spinner::new().size(14.0).color(l.acc)); ui.label(RichText::new(t!("Ищу документы")).color(l.muted)) }); },
            Some(Err(t)) => { ui.add_space(12.0); ui.add(egui::Label::new(RichText::new(t).color(l.err)).wrap()); }
            Some(Ok(x)) => {
                                // detail records are not documents
                let n = number(x.count.into());
                let count = if x.docs.iter().any(|d| d.link != Plain::None) || x.docs.is_empty() { t!("{n} {n|документ|документа|документов}", n) } else { t!("{n} {n|запись|записи|записей}", n) };
                ui.add_space(6.0);
                let more = if x.docs.len() < x.count { t!(", показано {n}", n = number(x.docs.len().into())) } else { String::new() };
                let mut j = egui::text::LayoutJob::default();
                j.append(&number(x.total), 0.0, egui::TextFormat { font_id: bold(20.0), color: l.text, ..Default::default() });
                j.append(&format!("{}, {count}{more}", d.sum), 8.0, egui::TextFormat { font_id: sans(SMALL), color: l.muted, valign: Align::Center, ..Default::default() });
                ui.label(j);
                ui.add_space(8.0);
                ScrollArea::vertical().id_salt("report documents").auto_shrink(false).show_rows(ui, 46.0, x.docs.len(), |ui, seen| for k in seen {
                    let x = &x.docs[k];
                    let link = x.link != Plain::None;
                    let (r, b) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), if link { Sense::click() } else { Sense::hover() });
                    if link && b.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                    if b.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
                    let r = r.shrink2(vec2(8.0, 0.0));
                    let right = |t: &str, y: f32, f, c| { let g = ui.painter().layout_no_wrap(t.into(), f, c); let w = g.size().x; ui.painter().galley(pos2(r.right() - w, y - g.size().y / 2.0), g, c); w };
                    let (one, two) = (r.top() + 14.0, r.top() + 33.0);
                    let w = right(&number(x.sum), one, sans(TEXT), l.text);
                    look::text(ui, pos2(r.left(), one), &x.title, sans(TEXT), l.text, r.width() - w - 8.0);
                    let note = [x.date.map(look::day).unwrap_or_default(), x.note.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
                    let g = ui.painter().layout_no_wrap(x.detail.clone(), sans(SMALL), l.muted);
                    let w = g.size().x.min(r.width() * 0.5);
                    look::text(ui, pos2(r.right() - w, two), &x.detail, sans(SMALL), l.muted, w + 1.0);
                    look::text(ui, pos2(r.left(), two), &note, sans(SMALL), l.muted, r.width() - w - 8.0);
                    let t = format!("{}, {}", x.title, number(x.sum));
                    b.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, link, &t));
                    if link && b.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { a.open = Some(x.link.value()) }
                });
            }
        }
        if shut { self.shut(ui.ctx(), cook) }
    }
    fn warn(&self, ui: &mut Ui, l: &Look, t: &str) { self.line(ui, l, icons::TRIANGLE_ALERT, l.warn, t) }
    fn line(&self, ui: &mut Ui, l: &Look, i: &str, ink: Color32, t: &str) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        icon(ui, pos2(r.left() + 32.0, r.center().y), i, 16.0, ink);
        look::text(ui, pos2(r.left() + 48.0, r.center().y), t, sans(TEXT), ink, r.width() - 64.0);
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, l.line));
        resp.on_hover_text(t);
    }
    fn head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, a: &mut Asks) {
        let narrow = crate::phone::is_phone(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.r.title).font(bold(20.0)));
            let name = self.own.clone().unwrap_or_else(|| self.r.variants.iter().find(|v| v.0 == self.s.variant).map(|v| v.1.clone()).unwrap_or_default());
            let b = drop(ui, l, &name, t!("Вариант отчёта"), if narrow { ui.available_width() } else { ui.available_width() - if self.pane.is_some() { 396.0 } else { 284.0 } - if l.dark { 40.0 } else { 0.0 } });
            let (mut to, mut mine, mut gone) = (None, None, None);
            egui::Popup::menu(&b).show(|ui| {
                ui.set_min_width(260.0);
                for (n, t) in &self.r.variants { if ui.selectable_label(self.own.is_none() && *n == self.s.variant, t).clicked() { to = Some(n.clone()) } }
                if !self.book.own.is_empty() {
                    ui.separator();
                    look::caption(ui, l, t!("Мои варианты"));
                    for (n, _) in &self.book.own {
                        ui.horizontal(|ui| {
                            let w = ui.available_width() - 40.0;
                            if ui.add_sized([w.max(180.0), 32.0], egui::Button::selectable(self.own.as_ref() == Some(n), n).truncate()).clicked() { mine = Some(n.clone()) }
                            if icon_button(ui, l, icons::TRASH_2, t!("Удалить вариант"), false).clicked() { gone = Some(n.clone()) }
                        });
                    }
                }
            });
            // the period, conditions and the way of composing stay when the variant is changed
            if let Some(n) = to { match self.r.setup(i, &n) { Ok(mut s) => { s.auto = self.s.auto; s.span = self.s.span; s.params = self.s.params.clone(); for c in &self.s.filter { match s.filter.iter_mut().find(|x| x.path == c.path) { Some(x) => *x = c.clone(), None => s.filter.push(c.clone()) } } self.own = None; self.take(s); a.said = self.changed(i, false) } Err(x) => a.said = Some(x.text.clone()) } }
            if let Some(n) = mine {
                let (t, now) = (self.book.own.iter().find(|o| o.0 == n).map(|o| o.1.clone()).unwrap_or_default(), value::now());
                match self.r.read(i, &t, now, 0) { Ok(mut s) => { s.auto = self.s.auto; s.span = self.s.span.map(|x| s.span.map_or(x, |own| if own.unit == Unit::Free { x } else { x.turn(own.unit, now) })); self.own = Some(n); self.take(s); a.said = self.changed(i, false) } Err(x) => a.said = Some(x.text.clone()) }
            }
            if let Some(n) = gone { self.book.own.retain(|o| o.0 != n); if self.own.as_ref() == Some(&n) { self.own = None } a.said = self.keep(i) }
            if !narrow { ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.tools(ui, l, i, narrow, a)); }
        });
        if narrow { ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), Layout::right_to_left(Align::Center), |ui| self.tools(ui, l, i, narrow, a)); }
    }
    /// What is done with the report, from the right; `narrow`: in a line of its own, without words.
    fn tools(&mut self, ui: &mut Ui, l: &Look, i: &Interp, narrow: bool, a: &mut Asks) {
        if self.s.auto { if icon_button(ui, l, icons::REFRESH_CW, t!("Обновить F5"), false).clicked() { self.again() } } else if main_button(ui, l, icons::PLAY, t!("Сформировать"), "F5").clicked() { self.again() }
        let auto_hint = if self.s.auto { t!("Отчёт обновляется сам при каждом изменении") } else { t!("Отчёт обновляется по кнопке «Сформировать»") };
        let auto = if narrow { icon_button(ui, l, icons::ZAP, auto_hint, self.s.auto) } else { toggle(ui, l, icons::ZAP, t!("Авто"), auto_hint, self.s.auto) };
        if auto.clicked() { self.s.auto = !self.s.auto; if self.s.auto && self.shown.as_ref().is_none_or(|s| !same(s, &self.s)) { self.again() } a.said = self.keep(i) }
        if icon_button(ui, l, icons::SLIDERS_HORIZONTAL, t!("Настройки отчёта"), self.panel).clicked() { self.panel = !self.panel; a.said = self.keep(i) }
        if self.doc.is_some() { let mut d = sheets::Done::default(); sheets::buttons(ui, l, &|| self.paper(), &self.r.title, true, &mut d); if d.print && self.bare() { a.said = Some(t!("Печатать нечего: данных нет").into()) } else { a.print |= d.print } if d.said.is_some() { a.said = d.said } }
        if let Some(now) = self.pane.as_ref().map(|p| p.choice.show) {
            if !narrow {
                ui.add_space(4.0);
                let (r, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
                ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, l.line));
                ui.add_space(4.0);
            }
            if let Some(s) = chart::switch(ui, l, now) {
                if let Some(p) = &mut self.pane { p.choice.show = s }
                self.seek();
                a.said = self.sighted(i);
            }
        }
    }
    /// Another choice as a whole.
    fn take(&mut self, s: Setup) { self.s = s; self.cells.clear() }
    fn cond(&mut self, at: At) -> &mut Cond { match at { At::Param(k) => &mut self.s.params[k], At::Filter(k) => &mut self.s.filter[k] } }
    /// The control for the value of a condition; true: changed, and whether by typing.
    fn value(&mut self, ui: &mut Ui, l: &Look, i: &Interp, at: At, place: &str) -> Option<bool> {
        let c = self.cond(at).clone();
        let ty = self.r.type_of(i, &c.path);
        let f = kind(self.r.title_of(&c.path), ty);
        let key = format!("{}{}", if matches!(at, At::Param(_)) { "&" } else { "" }, c.path);
        let shown = if c.on || matches!(at, At::Param(_)) { c.value.value() } else { Value::Undefined };
        let mut cell = self.cells.remove(&key).unwrap_or_else(|| if f.ty.boolean && matches!(shown, Value::Undefined) { Cell { edit: Edit::Flag(false), bad: false } } else { registr::ui::cell(i, &shown, &f) });
        let typed = matches!(cell.edit, Edit::Text(_));
        let mut out = None;
        let around = Around { hint: if typed && f.ty.date { t!("дд.мм.гггг") } else { t!("Все") }, note: None, wish: &|| Wish { metas: f.ty.refs.clone(), folders: Folders::Both, ..Wish::default() }, first: &|_| None, far: false, stand: crate::fields::Stand::Line, icon: "", looks: "" };
        if fields::editor(ui, l, i, Id::unique(("condition", place, &key)), &f, &mut cell, &around) == fields::Did::Changed && !matches!(cell.edit, Edit::Lost(_)) {
            match registr::ui::value(&cell.edit, &f) {
                Some(v) => { let c = self.cond(at); c.value = Plain::of(&v); c.on = !c.value.empty() && !(typed && matches!(&cell.edit, Edit::Text(t) if t.trim().is_empty())); out = Some(typed) }
                None => cell.bad = true,
            }
        }
        self.cells.insert(key, cell);
        out
    }
    fn clear(&mut self, at: At) { let c = self.cond(at); c.on = false; c.value = Plain::None; self.cells.clear() }
    /// The period and the conditions people change every time.
    fn quick(&mut self, ui: &mut Ui, l: &Look, i: &Interp, a: &mut Asks) {
        const USUAL: f32 = 176.0;
        let mut at: Vec<At> = (0..self.s.params.len()).map(At::Param).collect();
        at.extend((0..self.s.filter.len()).filter(|k| self.s.filter[*k].how == "Равно").map(At::Filter));
        let width = ui.available_width();
        // two in a line of a phone
        let one = if crate::phone::is_phone(ui.ctx()) { ((width - 12.0) / 2.0).floor() } else { USUAL };
        let first = if self.s.span.is_some() { 266.0 } else { 0.0 };
        let fit = |used: f32| (((width - used + 12.0) / (one + 12.0)) as usize).max(usize::from(used == 0.0));
        let mut rows: Vec<Vec<At>> = vec![];
        let n = fit(first).min(at.len());
        rows.push(at.drain(..n).collect());
        // the others are in the panel at the side
        for _ in 0..2 { if !at.is_empty() { let n = fit(0.0).min(at.len()); rows.push(at.drain(..n).collect()) } }
        ui.spacing_mut().item_spacing.x = 12.0;
        for (n, row) in rows.into_iter().enumerate() {
            if n > 0 { ui.add_space(6.0) }
            ui.horizontal(|ui| {
                if n == 0 { if let Some(s) = self.s.span { self.period(ui, l, i, s, a) } }
                for at in row {
                    ui.allocate_ui(vec2(one, 52.0), |ui| ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                        let c = self.cond(at).clone();
                        let t = self.r.title_of(&c.path);
                        ui.add(egui::Label::new(RichText::new(&t).size(SMALL).color(l.muted)).truncate());
                        ui.horizontal(|ui| {
                            let on = c.on && !c.value.empty();
                            ui.allocate_ui(vec2(if on { one - 26.0 } else { one }, 32.0), |ui| if let Some(typed) = self.value(ui, l, i, at, "quick") { a.said = self.changed(i, typed) });
                            if on && small(ui, l, icons::X, &t!("Очистить: {t}", t)).clicked() { self.clear(at); a.said = self.changed(i, false) }
                        });
                    }));
                }
            });
        }
    }
    fn period(&mut self, ui: &mut Ui, l: &Look, i: &Interp, s: Span, a: &mut Asks) {
        let mut new = None;
        ui.allocate_ui(vec2(254.0, 52.0), |ui| ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            look::caption(ui, l, t!("Период"));
            ui.horizontal(|ui| {
                if icon_button(ui, l, icons::CHEVRON_LEFT, t!("Предыдущий период Alt+←"), false).clicked() { new = Some(s.step(-1)) }
                let b = frame(ui, l, 186.0, &s.text(), icons::CALENDAR);
                if b.clicked() { self.dates = [date_text(s.from, "dd.MM.yyyy"), date_text(s.to, "dd.MM.yyyy")] }
                egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    if let Some(Some(s)) = crate::roll::periods(ui, l, Some(s), &mut self.dates, false) { new = Some(s); ui.close() }
                });
                if icon_button(ui, l, icons::CHEVRON_RIGHT, t!("Следующий период Alt+→"), false).clicked() { new = Some(s.step(1)) }
            });
        }));
        if let Some(s) = new { self.s.span = Some(s); a.said = self.changed(i, false) }
    }
    fn status(&mut self, ui: &mut Ui, l: &Look, cook: &mut Cook) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if let Some(t) = self.since.filter(|t| t.elapsed() > Duration::from_millis(400)) {
                ui.add(egui::Spinner::new().size(14.0).color(l.acc));
                ui.label(RichText::new(t!("Формируется {n} с", n = t.elapsed().as_secs())).size(13.0).color(l.muted));
                if link(ui, l, icons::X, t!("Прервать")).on_hover_text("Esc").clicked() { cook.cancel() }
                return
            }
            if !self.picked.is_empty() || self.numbers.is_empty() && !self.sel.is_empty() {
                let rows = self.picked.iter().map(|m| m[0]).collect::<HashSet<_>>().len();
                let all = self.pane.as_ref().map(|p| p.totals(&self.sel)).unwrap_or_default();
                for (t, x) in (rows > 0).then(|| (t!("Строк").to_string(), Decimal::from(rows))).into_iter().chain(all) { figure(ui, l, &t, &number(x)) }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.available_width() > 240.0 { ui.label(RichText::new(t!("Enter: расшифровка, Esc: снять")).size(13.0).color(l.muted)); });
                return
            }
            if !self.numbers.is_empty() {
                let n = Decimal::from(self.numbers.len());
                let sum: Decimal = self.numbers.iter().sum();
                let (min, max) = (self.numbers.iter().min().copied().unwrap_or_default(), self.numbers.iter().max().copied().unwrap_or_default());
                for (t, x) in [(t!("Сумма"), sum), (t!("Среднее"), sum / n), (t!("Мин."), min), (t!("Макс."), max), (t!("Количество"), n)] {
                    figure(ui, l, t, &number(x))
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.available_width() > 260.0 { ui.label(RichText::new(if self.numbers.len() > 1 { t!("Клик по числу копирует его") } else { t!("Shift: диапазон, Ctrl: по одной") }).size(13.0).color(l.muted)); });
                return
            }
            if self.doc.is_some() {
                ui.label(RichText::new(t!("Сформирован {when} за {n} с", when = format!("{} {}", look::day(self.made.0), date_text(self.made.0, "HH:mm")), n = number(Decimal::new(self.made.1.max(10) as i64, 3)))).size(13.0).color(l.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.available_width() > 420.0 { ui.label(RichText::new(if self.pane.as_ref().is_some_and(|p| p.choice.show != Show::Table) { t!("Щелчок по диаграмме выделяет строки, двойной открывает расшифровку") } else { t!("Выделите ячейки, чтобы посчитать сумму") }).size(13.0).color(l.muted)); });
            }
        });
    }

    // ---- the panel at the side

    fn side(&mut self, ui: &mut Ui, l: &Look, i: &Interp, a: &mut Asks) {
        ScrollArea::vertical().id_salt("report set").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut typed = None;
            // the fields a group, a column, a condition may be made of
            let add = |ui: &mut Ui, w: &mut Window, title: &str, hint: &str, used: &[String], sums: bool, details: bool| -> Option<String> {
                let mut got = None;
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).font(bold(13.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if hint.is_empty() { return }
                        let b = icon_button(ui, l, icons::PLUS, hint, false);
                        if b.clicked() { w.find.clear() }
                        egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                            ui.set_width(260.0);
                            let free: Vec<(String, String)> = w.r.fields.iter().filter(|f| (sums || !f.sum) && !used.iter().any(|u| u.to_lowercase() == f.path.to_lowercase())).map(|f| (f.path.clone(), f.title.clone())).chain((details && !used.iter().any(String::is_empty)).then(|| (String::new(), w.r.title_of("")))).collect();
                            if free.len() > 8 { let r = look::field(ui, l, "report find", t!("Найти поле"), &mut w.find); if ui.memory(|m| m.focused().is_none()) { r.request_focus() } ui.add_space(4.0) }
                            if free.is_empty() { ui.label(RichText::new(t!("Все поля уже добавлены")).color(l.muted)); }
                            let low = w.find.trim().to_lowercase();
                            ScrollArea::vertical().max_height(320.0).show(ui, |ui| for (p, t) in free.iter().filter(|f| f.1.to_lowercase().contains(&low)) { if ui.selectable_label(false, t).clicked() { got = Some(p.clone()); ui.close() } });
                        });
                    });
                });
                got
            };
            // groups
            match self.s.groups.clone() {
                Some(g) => {
                    let used: Vec<String> = g.iter().map(|g| g.path.clone()).collect();
                    // the detail records may only be the last
                    if let (Some(p), Some(v)) = (add(ui, self, t!("Группировки"), t!("Добавить группировку"), &used, false, true), &mut self.s.groups) { let at = if p.is_empty() { v.len() } else { v.iter().position(|x| x.path.is_empty()).unwrap_or(v.len()) }; v.insert(at, Item { path: p, on: true }); typed = Some(false) }
                    let names: Vec<(String, bool)> = g.iter().map(|g| (self.r.title_of(&g.path), g.on)).collect();
                    if let Some(v) = &mut self.s.groups { if list(ui, l, "g", &names, true, v, |x| &mut x.on) { v.sort_by_key(|x| x.path.is_empty()); typed = Some(false) } }
                }
                None => { add(ui, self, t!("Группировки"), "", &[], false, false); look::caption(ui, l, t!("Строки и колонки этого варианта заданы в конфигурации")) }
            }
            // columns
            let used: Vec<String> = self.s.fields.iter().map(|g| g.path.clone()).collect();
            if let Some(p) = add(ui, self, t!("Поля"), t!("Добавить поле"), &used, true, false) { self.s.fields.push(Item { path: p, on: true }); typed = Some(false) }
            let names: Vec<(String, bool)> = self.s.fields.iter().map(|g| (self.r.title_of(&g.path), g.on)).collect();
            if list(ui, l, "f", &names, true, &mut self.s.fields, |x| &mut x.on) { typed = Some(false) }
            // conditions
            if let Some(p) = add(ui, self, t!("Отбор"), t!("Добавить условие"), &[], true, false) {
                let ty = self.r.type_of(i, &p);
                let how = if ty.refs.is_empty() && !ty.date && !ty.boolean && ty.num.is_none() { "Содержит" } else { "Равно" };
                self.s.filter.push(Cond { path: p, on: false, how: how.into(), value: Plain::None });
            }
            let mut gone = None;
            for k in 0..self.s.filter.len() {
                let c = self.s.filter[k].clone();
                let t = self.r.title_of(&c.path);
                ui.push_id(("filter", k), |ui| {
                    let mut on = c.on;
                    let (y, m) = row(ui, l, &mut on, &t, None, &[(icons::X, t!("Убрать условие"), Move::Off)]);
                    if y { self.s.filter[k].on = on; self.cells.clear(); typed = Some(false) }
                    if m.is_some() { gone = Some(k) }
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        egui::ComboBox::from_id_salt("how").width(104.0).truncate().selected_text(how_text(&c.how)).show_ui(ui, |ui| for (n, t) in HOW { if ui.selectable_label(c.how == n, t).clicked() { let x = &mut self.s.filter[k]; x.how = n.into(); if !needs_value(n) { x.on = true } typed = Some(false) } });
                        if needs_value(&c.how) { if let Some(t) = self.value(ui, l, i, At::Filter(k), "side") { typed = Some(t) } }
                    });
                    ui.add_space(4.0);
                });
            }
            if let Some(k) = gone { self.s.filter.remove(k); self.cells.clear(); typed = Some(false) }
            // the order
            let used: Vec<String> = self.s.order.iter().map(|g| g.path.clone()).collect();
            if let Some(p) = add(ui, self, t!("Сортировка"), t!("Добавить сортировку"), &used, true, false) { let down = self.r.fields.iter().any(|f| f.path == p && f.sum); self.s.order.push(Sort { path: p, on: true, down }); typed = Some(false) }
            let names: Vec<(String, bool)> = self.s.order.iter().map(|g| (self.r.title_of(&g.path), g.on)).collect();
            let mut act = None;
            for (k, (t, on)) in names.iter().enumerate() {
                let (mut y, down) = (*on, self.s.order[k].down);
                let (c, m) = ui.push_id(("order", k), |ui| row(ui, l, &mut y, t, Some(if down { (icons::ARROW_DOWN_WIDE_NARROW, t!("По убыванию")) } else { (icons::ARROW_UP_NARROW_WIDE, t!("По возрастанию")) }), &[(icons::ARROW_UP, t!("Выше"), Move::Up), (icons::X, t!("Убрать"), Move::Off)])).inner;
                if c { self.s.order[k].on = y; typed = Some(false) }
                match m { Some(None) => { self.s.order[k].down = !down; typed = Some(false) } Some(Some(m)) => act = Some((k, m)), None => {} }
            }
            if let Some((k, m)) = act { shift(&mut self.s.order, k, m); typed = Some(false) }
            if self.s.order.is_empty() { look::caption(ui, l, t!("Как в конфигурации")) }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let b = link(ui, l, icons::SAVE, t!("Сохранить вариант"));
                if b.clicked() { self.name = self.own.clone().unwrap_or_default() }
                egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_width(260.0);
                    look::caption(ui, l, t!("Название варианта"));
                    ui.add_space(4.0);
                    let r = look::field(ui, l, "variant name", t!("Например: мои продажи за месяц"), &mut self.name);
                    if ui.memory(|m| m.focused().is_none()) { r.request_focus() }
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(8.0);
                    let n = self.name.replace(['\t', '\n', '\r'], " ").trim().to_string();
                    if (plain_button(ui, l, icons::SAVE, t!("Сохранить"), "Enter").clicked() || enter) && !n.is_empty() {
                        let t = self.s.write(&i.cfg);
                        match self.book.own.iter_mut().find(|o| o.0 == n) { Some(o) => o.1 = t, None => self.book.own.push((n.clone(), t)) }
                        self.own = Some(n.clone());
                        a.said = self.keep(i).or(Some(t!("Вариант «{n}» сохранён", n)));
                        ui.close()
                    }
                    ui.add_space(4.0);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if link(ui, l, icons::ROTATE_CCW, t!("Сбросить")).on_hover_text(t!("Вернуть вариант, каким он задан в конфигурации. Период останется")).clicked() {
                    match self.r.setup(i, &self.s.variant) { Ok(mut s) => { s.auto = self.s.auto; s.span = self.s.span; self.own = None; self.take(s); typed = Some(false) } Err(x) => a.said = Some(x.text.clone()) }
                });
            });
            if let Some(t) = typed { a.said = self.changed(i, t).or(a.said.take()) }
        });
    }
}

// ---- small parts

/// A message in the middle of an empty place.
fn middle(ui: &mut Ui, l: &Look, i: &str, ink: Color32, title: &str, t: &str) {
    let r = ui.available_rect_before_wrap();
    let c = pos2(r.center().x, r.top() + r.height() * 0.4);
    icon(ui, c - vec2(0.0, 40.0), i, 32.0, ink);
    let g = ui.painter().layout_no_wrap(title.into(), bold(16.0), l.text);
    ui.painter().galley(c - vec2(g.size().x / 2.0, 10.0), g, l.text);
    let mut j = egui::text::LayoutJob::simple(t.into(), sans(TEXT), l.muted, (r.width() - 64.0).clamp(120.0, 640.0));
    j.halign = Align::Center;
    let g = ui.painter().layout_job(j);
    ui.painter().galley(c + vec2(0.0, 18.0), g, l.muted);
}
fn press(ui: &Ui, l: &Look, r: &Response) { if r.has_focus() { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); } }
fn named(r: Response, name: &str) -> Response { let n = name.to_string(); r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &n)); r }
/// A word that opens a list.
fn drop(ui: &mut Ui, l: &Look, t: &str, hint: &str, most: f32) -> Response {
    let mut j = egui::text::LayoutJob::simple_singleline(if most < 72.0 { String::new() } else { t.into() }, sans(TEXT), l.muted);
    j.wrap = egui::text::TextWrapping::truncate_at_width((most - 40.0).max(0.0));
    let g = ui.painter().layout_job(j);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    let ink = if resp.hovered() { l.text } else { l.muted };
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    ui.painter().galley_with_override_text_color(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, ink);
    icon(ui, pos2(r.right() - 16.0, r.center().y), icons::CHEVRON_DOWN, 16.0, ink);
    press(ui, l, &resp);
    named(resp, &format!("{hint}: {t}")).on_hover_text(format!("{hint}: {t}"))
}
/// A field that opens a list: a frame, a text and an icon at the right.
fn frame(ui: &mut Ui, l: &Look, w: f32, t: &str, i: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, l.bg, Stroke::new(1.0, if resp.hovered() { l.ctl } else { l.line }), egui::StrokeKind::Inside);
    look::text(ui, pos2(r.left() + 10.0, r.center().y), t, sans(TEXT), l.text, w - 44.0);
    icon(ui, pos2(r.right() - 18.0, r.center().y), i, 16.0, l.muted);
    press(ui, l, &resp);
    named(resp, &t!("Период: {t}", t))
}
fn toggle(ui: &mut Ui, l: &Look, i: &str, t: &str, hint: &str, on: bool) -> Response {
    let ink = if on { l.acc } else { l.muted };
    let g = ui.painter().layout_no_wrap(t.into(), sans(TEXT), ink);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 42.0, 32.0), Sense::click());
    if on || resp.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    icon(ui, pos2(r.left() + 18.0, r.center().y), i, 16.0, ink);
    ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, ink);
    press(ui, l, &resp);
    let n = t.to_string();
    resp.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &n));
    resp.on_hover_text(hint)
}
/// A button of 24 pixels.
fn small(ui: &mut Ui, l: &Look, i: &str, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::click());
    let q = Rect::from_center_size(r.center(), vec2(24.0, 24.0));
    if resp.hovered() { ui.painter().rect_filled(q, 4.0, l.hover); }
    icon(ui, q.center(), i, 14.0, if resp.hovered() { l.text } else { l.muted });
    press(ui, l, &resp);
    named(resp, name).on_hover_text(name)
}
fn shift<T>(v: &mut Vec<T>, k: usize, m: Move) { match m { Move::Up if k > 0 => v.swap(k, k - 1), Move::Down if k + 1 < v.len() => v.swap(k, k + 1), Move::Off => { v.remove(k); } _ => {} } }
/// A line of the panel: a box, a name, a switch that is always seen, and buttons when the pointer is over. The second result: `None` inside for the switch.
fn row(ui: &mut Ui, l: &Look, on: &mut bool, t: &str, switch: Option<(&str, &str)>, acts: &[(&str, &str, Move)]) -> (bool, Option<Option<Move>>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let over = ui.rect_contains_pointer(r);
    if over { ui.painter().rect_filled(r, 6.0, l.hover); }
    let mut act = None;
    let mut right = r.right() - 4.0;
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)));
    let at = |x: f32| Rect::from_min_size(Pos2::new(x - 24.0, r.top()), vec2(24.0, 32.0));
    if let Some((i, n)) = switch { if ui.scope_builder(egui::UiBuilder::new().max_rect(at(right)), |ui| small(ui, l, i, n)).inner.clicked() { act = Some(None) } right -= 26.0 }
    let focused = acts.iter().enumerate().any(|(k, _)| ui.memory(|m| m.has_focus(ui.scope_id().with(("act", k)))));
    for (k, (i, n, m)) in acts.iter().enumerate().rev() {
        let q = at(right);
        let resp = ui.interact(q, ui.scope_id().with(("act", k)), Sense::click());
        if over || focused { if resp.hovered() { ui.painter().rect_filled(q.shrink2(vec2(0.0, 4.0)), 4.0, l.line); } icon(&ui, q.center(), i, 14.0, if resp.hovered() { l.text } else { l.muted }); }
        press(&ui, l, &resp);
        if named(resp, n).on_hover_text(*n).clicked() { act = Some(Some(match m { Move::Up => Move::Up, Move::Down => Move::Down, Move::Off => Move::Off })) }
        right -= 24.0;
    }
    let q = Rect::from_min_max(pos2(r.left() + 6.0, r.top()), pos2(if over { right } else { r.right() - if switch.is_some() { 30.0 } else { 4.0 } }, r.bottom()));
    let c = ui.scope_builder(egui::UiBuilder::new().max_rect(q).layout(Layout::left_to_right(Align::Center)), |ui| {
        let ink = if *on { l.text } else { l.muted };
        crate::look::check(ui, l, on, t, ink).changed()
    }).inner;
    (c, act)
}
/// Lines that may be switched, moved and taken away; true: changed.
fn list<T>(ui: &mut Ui, l: &Look, id: &str, names: &[(String, bool)], moves: bool, v: &mut Vec<T>, on: impl Fn(&mut T) -> &mut bool) -> bool {
    let (mut act, mut changed) = (None, false);
    for (k, (t, was)) in names.iter().enumerate() {
        let mut y = *was;
        let acts = [(icons::ARROW_UP, t!("Выше"), Move::Up), (icons::ARROW_DOWN, t!("Ниже"), Move::Down), (icons::X, t!("Убрать"), Move::Off)];
        let (c, m) = ui.push_id((id, k), |ui| row(ui, l, &mut y, t, None, if moves { &acts } else { &[] })).inner;
        if c { *on(&mut v[k]) = y; changed = true }
        if let Some(Some(m)) = m { act = Some((k, m)) }
    }
    if let Some((k, m)) = act { shift(v, k, m); changed = true }
    changed
}
