//! A list of a catalog or of documents: any length, folders, a period, filters by a value, several rows at once.
pub mod bar;
pub mod hint;
pub mod setup;
use std::rc::Rc;
use crate::{icons, signs};
use crate::look::{self, Look, SMALL, TEXT, bold, caption, icon, icon_button, main_button, plain_button, sans, text};
use crate::roll;
use eframe::egui::{self, Align, Id, Layout, RichText, Sense, Stroke, Ui, pos2, vec2};
use registr::choice::Folders;
use registr::feed::{Feed, Only, Pick, Row, Tally};
use registr::interp::Interp;
use registr::meta::Kind;
use registr::report::{Span, Unit};
use registr::usage::{Event, Part, Place};
use registr::value::Value;

type Ref = [u8; 16];
const HIGH: f32 = 32.0;
const FOOT: f32 = 44.0;
/// The least room of a column that needs it.
const WIDE: f32 = 150.0;
/// How many objects are posted or marked by one press, how many rows are copied and how many are printed.
const MANY: usize = 1000;
const COPY: usize = 20_000;
const PAPER: usize = 50_000;

/// What the window has to do for a list.
pub enum Act { No, Back, Print(Rc<registr::objects::Obj>), Create, Folder, Edit(Ref), /** Something new like this. */ Copy(Ref), Open(Ref), Refresh, /** Something new on the basis of a row. */ Make(usize, Ref), /** A command of the configuration for the chosen rows. */ Own(usize, Vec<Ref>), /** In a tab of its own. */ Beside(Ref), /** The process on its map. */ Map(Ref) }
pub struct List {
    pub feed: Feed, pub pick: Pick,
    /// The current row, and the one a range is counted from.
    pub at: usize, from: usize,
    span: Option<Span>, dates: [String; 2],
    /// Folders from the top to the open one.
    path: Vec<(Ref, String)>,
    /// Whether folders are left out by the person.
    flat: bool,
    sums: Vec<(String, String)>, pub note: Option<String>, reveal: bool, /** A thing is chosen here for a field, and what may be: folders, items. */ pub choosing: Option<Folders>,
    bar: bar::Bar, hint: hint::Hint,
    /// The window of the settings, and the groups among the rows.
    setup: Option<setup::Dialog>, folds: setup::Folds,
}
impl List {
    /// With the filters the user has left here; a search from another place is made in all rows.
    pub fn open(i: &Interp, m: usize, find: &str) -> Result<List, String> {
        let mut l = List::bare(i, m)?;
        let (known, span) = l.feed.recall(i);
        if !find.is_empty() { l.feed.ask.only.clear(); l.feed.ask.posted = None; l.feed.ask.span = None; l.feed.ask.more.iter_mut().for_each(|c| c.on = false); l.feed.ask.groups.clear(); l.feed.ask.find = find.into() } else { l.span = span }
        l.dates = roll::dates_of(l.span);
        if known || !find.is_empty() { l.feed.read(i)? }
        l.stand(i, 0);
        l.look(i);
        Ok(l)
    }
    fn bare(i: &Interp, m: usize) -> Result<List, String> {
        Ok( List { feed: Feed::open(i, m)?, pick: Pick::default(), at: 0, from: 0, span: None, dates: Default::default(), path: vec![], flat: false, sums: vec![], note: None, reveal: false, choosing: None, bar: bar::Bar::fresh(), hint: Default::default(), setup: None, folds: Default::default() })
    }
    /// The same list, where one thing is chosen for a field.
    pub fn choose(i: &Interp, m: usize, wish: &registr::choice::Wish, now: Option<Ref>) -> Result<List, String> {
        let mut l = List::bare(i, m)?;
        (l.feed.fixed, l.choosing) = (wish.filter.clone(), Some(wish.folders));
        // a thing is seen at once whatever folder it is in
        if l.feed.tree && now.is_some() { l.flat = true; l.feed.ask.folder = None }
        l.again(i, now);
        Ok(l)
    }
    fn doc(&self, i: &Interp) -> bool { i.cfg.objects[self.feed.meta].kind == Kind::Document }
    fn said<T>(&mut self, r: Result<T, String>) -> Option<T> { r.map_err(|x| self.note = Some(x)).ok() }
    pub fn id(&self, i: &Interp, k: usize) -> Option<Ref> { self.feed.line(i, k).ok().flatten().map(|(p, n)| p[n].id) }
    /// The row the person stands on.
    pub fn current(&self, i: &Interp) -> Option<Ref> { self.id(i, self.at) }
    /// The folder a new item goes to.
    pub fn folder(&self) -> Option<Ref> { self.path.last().map(|p| p.0) }
    fn stand(&mut self, i: &Interp, k: usize) {
        self.at = k.min(self.feed.count.saturating_sub(1));
        self.from = self.at;
        self.pick = Pick::default();
        if let Some(id) = self.id(i, self.at) { self.pick.ids.insert(id); }
        self.sums.clear();
        self.reveal = true;
    }
    /// Other rows are asked for: the person stays on the row if it is still here.
    fn ask(&mut self, i: &Interp) {
        let was = self.current(i);
        self.again(i, was);
    }
    pub fn again(&mut self, i: &Interp, stay: Option<Ref>) {
        let r = self.feed.read(i);
        self.said(r);
        self.bar.owed = true;
        let k = stay.and_then(|id| self.feed.place(i, id).ok().flatten());
        self.stand(i, k.unwrap_or(0));
    }
    /// After a change somewhere: the same rows are chosen, except those that are gone.
    pub fn refresh(&mut self, i: &Interp, stay: Option<Ref>) {
        let (at, was, pick) = (self.at, self.current(i), self.pick.clone());
        self.again(i, stay.or(was));
        if stay.is_some() { return }
        // a row that is gone leaves the person at its place, not at the beginning
        if self.current(i) != was { self.stand(i, at) } else if pick.all || pick.ids.len() > 1 { self.pick = pick; self.count(i) }
    }
    pub fn find(&mut self, i: &Interp, t: &str) {
        if self.feed.ask.find == t { return }
        self.feed.ask.find = t.into();
        self.ask(i);
    }
    fn count(&mut self, i: &Interp) {
        self.sums.clear();
        if self.pick.len(self.feed.count) > 1 { let r = self.feed.sums(i, &self.pick); if let Some(s) = self.said(r) { self.sums = s.into_iter().map(|(k, v)| (self.feed.fields[k].label(), self.feed.sum_text(i, k, v))).collect() } }
    }
    /// Arrows; `more`: the rows between are chosen, too.
    pub fn step(&mut self, i: &Interp, by: isize, more: bool) {
        if self.feed.count == 0 { return }
        let k = self.folds.step(self.at, by, self.feed.count);
        if more { self.reach(i, k) } else { self.stand(i, k) }
    }
    fn reach(&mut self, i: &Interp, k: usize) {
        let (a, b) = (self.from.min(k), self.from.max(k));
        let r = self.feed.ids(i, a, b - a + 1);
        if let Some(ids) = self.said(r) { self.pick = Pick { all: false, ids: ids.into_iter().collect() } }
        self.at = k;
        self.reveal = true;
        self.count(i);
    }
    fn turn(&mut self, i: &Interp, k: usize) {
        if let Some(id) = self.id(i, k) { self.pick.turn(id) }
        (self.at, self.from) = (k, k);
        self.count(i);
    }
    pub fn all(&mut self, i: &Interp) { self.pick = Pick { all: true, ..Pick::default() }; self.count(i) }
    /// Opens a folder or gives the object to open.
    pub fn enter(&mut self, i: &Interp) -> Act {
        let Some((p, n)) = self.feed.line(i, self.at).ok().flatten() else { return Act::No };
        if !p[n].folder { return if self.choosing == Some(Folders::Folders) { Act::No } else { Act::Open(p[n].id) } }
        self.path.push((p[n].id, p[n].cells.get(self.name()).cloned().unwrap_or_default()));
        self.into(i, None);
        Act::No
    }
    fn name(&self) -> usize { self.feed.fields.iter().position(|f| f.low == "наименование").unwrap_or(0) }
    fn into(&mut self, i: &Interp, stay: Option<Ref>) {
        self.feed.ask.folder = (!self.flat).then(|| self.path.last().map_or([0; 16], |p| p.0));
        self.again(i, stay);
    }
    /// One folder up; false: there is nowhere to go.
    pub fn up(&mut self, i: &Interp) -> bool { let Some(p) = self.path.pop() else { return false }; self.into(i, Some(p.0)); true }
    pub fn step_period(&mut self, i: &Interp, by: i64) {
        if !self.doc(i) { return }
        self.span = Some(self.span.map_or_else(|| Span::of(Unit::Month, registr::value::now()), |s| s.step(by)));
        self.period(i);
    }
    /// Another period is asked for.
    fn period(&mut self, i: &Interp) { if self.span.is_some() && self.choosing.is_none() { i.used(Place::List(self.feed.meta), Part::Field("дата"), Event::Filter) } self.feed.ask.span = self.span.map(|s| (s.from, s.to)); self.dates = roll::dates_of(self.span); self.ask(i); self.keep(i) }
    fn sort(&mut self, i: &Interp, n: usize) {
        if self.choosing.is_none() { i.used(Place::List(self.feed.meta), Part::Field(&self.feed.fields[n].name), Event::Sort) }
        let (was, desc) = self.feed.ask.sort;
        self.feed.ask.sort = (n, if was == n { !desc } else { self.feed.fields[n].low == "дата" });
        self.feed.ask.order.clear();
        let was = self.current(i);
        let r = self.feed.read(i).and_then(|()| self.feed.line(i, 0));
        self.said(r);
        // the place in an order without an index costs seconds in a long list, its beginning is at hand at once
        let k = was.filter(|_| !self.feed.slow()).and_then(|id| self.feed.place(i, id).ok().flatten());
        self.stand(i, k.unwrap_or(0));
        self.keep(i);
    }
    /// Leaves the rows with the value of the current one in the column of the order.
    pub fn only_this(&mut self, i: &Interp) { if self.feed.ask.sort.0 < self.feed.fields.len() { self.only(i, self.at, self.feed.ask.sort.0) } }
    /// Leaves the rows with the same value in a column.
    pub fn only(&mut self, i: &Interp, k: usize, n: usize) {
        let Some((p, r)) = self.feed.line(i, k).ok().flatten() else { return };
        let (value, text) = (p[r].values[n].clone(), p[r].cells[n].clone());
        self.feed.ask.only.retain(|o| o.field != n);
        if self.choosing.is_none() { i.used_filter(Place::List(self.feed.meta), Part::Field(&self.feed.fields[n].name), &value) }
        if self.choosing.is_none() { i.notice_filter(&self.feed.place_name(i), &self.feed.fields[n].low, &value) }
        self.feed.ask.only.push(Only { field: n, value, text });
        self.ask(i);
        self.keep(i);
        self.look(i);
    }
    fn chosen(&mut self, i: &Interp, most: usize) -> Option<Vec<Ref>> {
        let n = self.pick.len(self.feed.count);
        if n > most { self.note = Some(t!("Выбрано {n}. За один раз можно не больше {most}", n = many(n), most)); return None }
        let r = self.feed.chosen(i, &self.pick);
        self.said(r).filter(|v| !v.is_empty())
    }
    /// A command of the configuration for the chosen rows, or for the current one when it takes no more.
    fn own(&mut self, i: &Interp, k: usize) -> Option<Act> {
        let ids = if i.cfg.actions[k].many { self.chosen(i, MANY) } else { self.current(i).map(|x| vec![x]) };
        ids.map(|ids| Act::Own(k, ids))
    }
    /// Marks the chosen rows for deletion, or takes the marks off.
    pub fn mark(&mut self, i: &Interp) {
        let Some(ids) = self.chosen(i, MANY) else { return };
        let one = (ids.len() == 1).then(|| i.text(&Value::Ref(self.feed.meta, ids[0])).unwrap_or_default());
        let r = self.feed.mark(i, &ids);
        self.refresh(i, None);
        if let Some((n, on, said)) = self.said(r) { self.note = Some(match one { Some(t) if said.is_empty() => if on { t!("Помечено на удаление: {t}", t) } else { t!("Пометка снята: {t}", t) }, _ => told(if on { t!("Помечено") } else { t!("Снято пометок") }, n, said) }) }
    }
    pub fn post(&mut self, i: &Interp) {
        let Some(ids) = self.chosen(i, MANY) else { return };
        let (n, said) = self.feed.post(i, &ids);
        self.refresh(i, None);
        self.note = Some(told(t!("Проведено"), n, said));
    }
    /// The chosen rows on paper with totals; the whole list when only one is chosen. `base`: whose data it is.
    pub fn print(&mut self, i: &Interp, base: &str) -> Act {
        let some = self.pick.len(self.feed.count) > 1 && !self.pick.all;
        let r = if some {
            let n = self.pick.len(self.feed.count);
            if n > PAPER { self.note = Some(t!("Выбрано {n}. За один раз можно не больше {most}", n = many(n), most = many(PAPER))); return Act::No }
            self.feed.chosen(i, &self.pick).and_then(|ids| { let t = Tally { count: ids.len(), all: self.feed.count, marked: 0, sums: self.feed.sums(i, &self.pick)? }; self.feed.sheet(i, &ids, base, self.span, &t) })
        } else {
            // the totals are of all the rows, on paper there are the first ones
            let ready = self.bar.tally.clone().filter(|_| self.feed.narrowed() && !self.counting());
            self.feed.ids(i, 0, PAPER).and_then(|ids| { let t = match ready { Some(t) => t, None => self.feed.tally(i)? }; self.feed.sheet(i, &ids, base, self.span, &t) })
        };
        self.said(r).map_or(Act::No, Act::Print)
    }
    /// The chosen rows as a table for other programs.
    pub fn copy(&mut self, i: &Interp) -> Option<String> {
        let ids = self.chosen(i, COPY)?;
        let head = (ids.len() > 1).then(|| self.feed.fields.iter().map(|f| f.label()).collect::<Vec<_>>().join("\t"));
        let mut out: Vec<String> = head.into_iter().collect();
        for x in ids.chunks(500) { let r = self.feed.lines(i, x); out.extend(self.said(r)?.iter().map(|l| l.cells.iter().map(|c| c.replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t"))) }
        self.note = Some(t!("Скопировано строк: {n}", n = ids.len()));
        Some(out.join("\n"))
    }

    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, way: &mut look::Trail, find: &mut String, base: (&str, &str)) -> Act {
        let mut act = Act::No;
        self.count_all(ui, i, base.0);
        let mut print = false;
        self.head(ui, l, i, &mut act, &mut print, way, find);
        if print { act = self.print(i, base.1) }
        ui.add_space(8.0);
        if crate::phone::is_phone(ui.ctx()) { look::field(ui, l, "find", t!("Найти"), find); ui.add_space(8.0) }
        self.filters(ui, l, i);
        if self.choosing.is_none() { self.hint(ui, l, i) }
        let doc = self.doc(i);
        match self.feed.heads(i) { Ok(h) => { if h.is_none() && !self.feed.ask.groups.is_empty() && self.feed.count > 0 { setup::crowd(ui, l) } self.folds.set(h) } Err(x) => { self.folds.set(None); self.note = Some(x) } }
        let feed = &self.feed;
        let cols = feed.fields.len();
        let is_phone = crate::phone::is_phone(ui.ctx());
        let row_high = if is_phone { crate::phone::ROW } else { HIGH };
        // a column is as wide as its texts ask, but neither a short nor a long one takes too little or too much
        let first = feed.line(i, 0).map_err(|x| self.note = Some(x)).ok().flatten().map(|x| x.0);
        let measure = |t: &str| ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.text).size().x;
        let small = |t: &str| ui.painter().layout_no_wrap(t.into(), sans(SMALL), l.text).size().x;
        let need = (0..cols).map(|n| first.iter().flat_map(|p| p.iter().take(50)).map(|r| r.cells[n].as_str()).filter(|t| t.chars().count() < 60).map(measure).chain(self.bar.tally.iter().flat_map(|t| &t.sums).filter(|s| s.0 == n).map(|s| ui.painter().layout_no_wrap(feed.sum_text(i, n, s.1), bold(TEXT), l.text).size().x)).fold(small(&feed.fields[n].label()) + 20.0 + if feed.ask.sort.0 == n { 16.0 } else { 0.0 }, f32::max).clamp(64.0, 320.0) + 20.0).collect::<Vec<f32>>();
        // many columns are not pressed into the window: they go beyond its right edge
        let seen = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ui.available_height() - FOOT));
        let wide = if is_phone { seen.width() } else { seen.width().max(need.iter().map(|x| x.min(WIDE)).sum::<f32>() + 52.0) };
        if std::mem::take(&mut self.bar.end) { ui.data_mut(|d| d.insert_temp(Id::unique(("aside", feed.meta)), wide)); }
        let aside = Self::aside(ui, l, Id::unique(("aside", feed.meta)), seen, wide);
        let mut table = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(seen.min - vec2(aside, 0.0), vec2(wide, seen.height()))));
        table.set_clip_rect(seen.intersect(ui.clip_rect()));
        let outer = ui;
        let ui = &mut table;
        let mut edge = vec![40.0];
        for x in spread(need, ui.available_width() - 40.0 - 12.0) { edge.push(edge.last().unwrap_or(&0.0) + x) }
        let right = |n: usize| feed.fields[n].ty.num.is_some() && feed.fields[n].ty.count() == 1;
        let (mut sort, mut heads) = (None, vec![]);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if is_phone { 0.0 } else { 32.0 }), Sense::hover());
        for n in (0..cols).filter(|_| !is_phone) {
            let c = egui::Rect::from_min_max(pos2(r.left() + edge[n], r.top()), pos2(r.left() + edge[n + 1], r.bottom()));
            let e = ui.interact(c, Id::unique(("sort", feed.meta, n)), Sense::click());
            let (on, t) = (feed.ask.sort.0 == n, feed.fields[n].label());
            let color = if e.hovered() || on { l.text } else { l.muted };
            let room = c.width() - 40.0 - if on { 18.0 } else { 0.0 };
            let g = ui.painter().layout_no_wrap(t.clone(), sans(SMALL), color).size().x.min(room);
            let x = if right(n) { c.right() - 10.0 - g } else { c.left() + 28.0 };
            icon(ui, pos2(x - 12.0, c.center().y), if n + 1 == cols && feed.calc.is_some() { icons::CALCULATOR } else { signs::of(i, &feed.fields[n].name, &feed.fields[n].title, &feed.fields[n].ty) }, 14.0, color);
            text(ui, pos2(x, c.center().y), &t, sans(SMALL), color, room);
            if on { icon(ui, pos2(if right(n) { x - 29.0 } else { x + g + 11.0 }, c.center().y), if feed.ask.sort.1 { icons::ARROW_DOWN } else { icons::ARROW_UP }, 13.0, l.acc) }
            if e.has_focus() { ui.painter().rect_stroke(c, 4.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
            let name = t!("Упорядочить: {t}", t);
            e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if e.clicked() { sort = Some(n) }
            heads.push(e);
        }
        let clear = feed.count == 0 && self.empty(ui, l);
        // the totals stand right under a short list and at the bottom of a long one
        let total = feed.count > 0 && feed.narrowed();
        let room = (ui.available_height() - if total { bar::TOTAL } else { 0.0 }).max(row_high);
        let size = vec2(ui.available_width(), if total { room.min(self.folds.len(feed.count) as f32 * row_high) } else { room });
        let thing = signs::of(i, &i.cfg.objects[feed.meta].name, "", &registr::meta::Ty::refs(vec![feed.meta]));
        let (mut hit, mut open, mut only, mut menu, mut beside) = (None, false, None, None, None);
        let own = if self.choosing.is_none() { i.actions(feed.meta) } else { Default::default() };
        let mut run = None;
        let (mapped, mut map) = (self.choosing.is_none() && i.has_map(self.feed.meta), None);
        let (made, mut make) = (if self.choosing.is_none() { i.makes(feed.meta) } else { vec![] }, None);
        let reveal = std::mem::take(&mut self.reveal).then(|| self.folds.place(self.at));
        let (feed, pick, at, folds) = (&self.feed, &self.pick, self.at, &self.folds);
        let mut turned = None;
        let long = feed.count > 0;
        let mut failed = None;
        if long { roll::rows(ui, l, Id::unique(("list", feed.meta)), size, row_high, folds.len(feed.count), reveal, |ui, k| {
            let r = ui.max_rect();
            let k = match folds.at(k) { Some(Row::Data(k)) => k, Some(Row::Head(h)) => { if let Some(x) = folds.draw(ui, l, r, h) { turned = Some(x) } return } None => return };
            let e = ui.interact(r, ui.scope_id().with("row"), Sense::click());
            let (p, n) = match feed.line(i, k) { Ok(Some(x)) => x, Ok(None) => return, Err(x) => { failed = Some(x); return } };
            let x = &p[n];
            let on = pick.has(&x.id);
            let (ground, ink) = setup::worn(l, &feed.ask.paints, &x.paints);
            if is_phone {
                let cells: Vec<(&str, bool, bool, &str)> = feed.fields.iter().zip(&x.cells).enumerate().map(|(n, (f, words))| (f.low.as_str(), right(n), !f.ty.refs.is_empty(), words.as_str())).collect();
                let sign = if x.marked { (icons::TRASH_2, l.err) } else if x.folder { (icons::FOLDER_OPEN, l.acc) } else if doc { if x.posted { (icons::CIRCLE_CHECK, l.acc) } else { (icons::CIRCLE_DASHED, l.warn) } } else { (thing, l.muted) };
                crate::phone::draw_row(ui, l, r, &cells, on || e.hovered(), Some(sign));
                // one touch opens: there is no other way to go on with a row
                if e.clicked() { hit = Some((k, egui::Modifiers::NONE)); open = true }
                if e.secondary_clicked() && !on { hit = Some((k, egui::Modifiers::NONE)) }
                return
            }
            if on || e.hovered() || ground.is_some() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { ground.unwrap_or(l.hover) }); }
            look::rule(ui, r, l);
            // where the arrows go from, when several rows are chosen
            if k == at && pick.len(feed.count) > 1 { ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, l.acc); }
            let (pic, tip) = if x.marked { (icons::TRASH_2, t!("Помечен на удаление. Del снимет пометку")) } else if x.folder { (icons::FOLDER_OPEN, t!("Папка")) } else if doc { if x.posted { (icons::CIRCLE_CHECK, t!("Проведён")) } else { (icons::CIRCLE_DASHED, t!("Записан, не проведён")) } } else { (thing, "") };
            if !pic.is_empty() { icon(ui, pos2(r.left() + 20.0, r.center().y), pic, 17.0, if x.marked { l.err } else if x.folder || doc && x.posted { l.acc } else if doc { l.warn } else { l.muted }); if e.hovered() && !tip.is_empty() { e.clone().on_hover_ui_at_pointer(|ui| { if ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.x < r.left() + 40.0) { ui.label(tip); } }); } }
            let color = if x.marked { l.muted } else { ink.unwrap_or(l.text) };
            for c in 0..feed.fields.len() {
                let (a, wide) = (r.left() + edge[c] + 10.0, edge[c + 1] - edge[c] - 20.0);
                let t = &x.cells[c];
                // a folder has no price
                if x.folder && matches!(x.values[c], Value::Num(n) if n.is_zero()) { continue }
                if let Value::Bool(y) = x.values[c] { if y { icon(ui, pos2(a + 8.0, r.center().y), icons::CHECK, 16.0, if x.marked { l.muted } else { l.acc }) } continue }
                if right(c) { let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), color); ui.painter().galley(pos2(a + wide - g.size().x, r.center().y - g.size().y / 2.0), g, color); }
                else { let used = text(ui, pos2(a, r.center().y), t, if x.folder && feed.fields[c].low == "наименование" { bold(TEXT) } else { sans(TEXT) }, color, wide); if feed.fields[c].low == "наименование" && !x.path.is_empty() && wide - used > 60.0 { text(ui, pos2(a + used + 10.0, r.center().y), &x.path, sans(SMALL), l.muted, wide - used - 10.0); } }
            }
            let m = ui.input(|i| i.modifiers);
            if e.clicked() { hit = Some((k, m)) }
            if e.double_clicked() { hit = Some((k, egui::Modifiers::NONE)); open = true }
            if e.middle_clicked() && !x.folder { hit = Some((k, egui::Modifiers::NONE)); beside = Some(x.id) }
            let place = e.id.with("column");
            if e.secondary_clicked() { if !on { hit = Some((k, egui::Modifiers::NONE)) } if let Some(p) = e.interact_pointer_pos() { let c = (0..feed.fields.len()).find(|c| p.x < r.left() + edge[c + 1]).unwrap_or(0); ui.data_mut(|d| { d.insert_temp(place, c); }) } }
            e.context_menu(|ui| {
                ui.set_width(260.0);
                let c: usize = ui.data(|d| d.get_temp(place)).unwrap_or(0);
                let t = if x.cells[c].trim().is_empty() { t!("пусто").to_string() } else { x.cells[c].chars().take(40).collect() };
                if look::line(ui, l, look::Line { icon: icons::FUNNEL, label: &t!("Только: {t}", t), ..Default::default() }).clicked() { only = Some((k, c)); ui.close() }
                for (n, pic, t, key) in [(2, icons::PENCIL, t!("Изменить"), "F2"), (3, icons::COPY_PLUS, t!("Скопировать"), "F9"), (0, icons::COPY, t!("Копировать"), "Ctrl+C"), (1, icons::TRASH_2, if x.marked { t!("Снять пометку удаления") } else { t!("Пометить на удаление") }, "Del")] { if look::line(ui, l, look::Line { icon: pic, label: t, note: key, ..Default::default() }).clicked() { menu = Some(n); ui.close() } }
                if self.choosing.is_none() && !x.folder && look::line(ui, l, look::Line { icon: icons::PLUS, label: t!("Открыть в новой вкладке"), ..Default::default() }).clicked() { beside = Some(x.id); ui.close() }
                if mapped && look::line(ui, l, look::Line { icon: icons::WORKFLOW, label: t!("Карта"), ..Default::default() }).clicked() { map = Some(x.id); ui.close() }
                if !made.is_empty() && !x.folder { ui.separator(); ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, t!("Создать на основании")) }); if let Some(m) = crate::forms::makes_lines(ui, l, i, &made) { make = Some((m, x.id)) } }
                if !own.is_empty() && !x.folder { if let Some(k) = crate::forms::own_lines(ui, l, i, &own, "\0") { run = Some(k) } }
            });
        }) } else { ui.allocate_exact_size(vec2(size.x, ui.available_height().max(0.0)), Sense::hover()); }
        if total { self.total(ui, l, i, &edge) }
        for (n, e) in heads.iter().enumerate() { egui::Popup::context_menu(e).show(|ui| self.heading(ui, l, i, n)); }
        let end = ui.cursor().top();
        let ui = outer;
        ui.allocate_space(vec2(seen.width(), end - seen.top()));
        if failed.is_some() { self.note = failed }
        if self.foot(ui, l, i, doc) { act = self.print(i, base.1) }
        if let Some((k, m)) = hit { ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); if m.shift { self.reach(i, k) } else if m.command { self.turn(i, k) } else { self.stand(i, k) } self.reveal = false }
        self.dialog(ui.ctx(), l, i);
        if let Some(x) = turned { self.folds.turn(x) }
        self.settings(ui.ctx(), l, i);
        if clear { self.reset(i) }
        if open { act = self.enter(i) }
        if let Some((m, id)) = make { act = Act::Make(m, id) }
        // the row under the pointer is among the chosen ones already
        if let Some(x) = run.and_then(|k| self.own(i, k)) { act = x }
        if let (Some(id), None) = (beside, self.choosing) { act = Act::Beside(id) }
        if let Some(id) = map { act = Act::Map(id) }
        if let Some(n) = sort { self.sort(i, n) }
        if let Some((k, c)) = only { self.only(i, k, c) }
        match menu { Some(0) => if let Some(t) = self.copy(i) { ui.ctx().copy_text(t) }, Some(2) => if let Some(x) = self.current(i) { act = Act::Edit(x) }, Some(3) => if let Some(x) = self.current(i) { act = Act::Copy(x) }, Some(_) => self.mark(i), None => {} }
        act
    }
    /// How far a wide table is moved to the left: Shift with the wheel, a touchpad or the bar under the rows.
    fn aside(ui: &mut Ui, l: &Look, id: Id, seen: egui::Rect, wide: f32) -> f32 {
        let last = wide - seen.width();
        if last <= 0.5 { return 0.0 }
        let mut x: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if ui.rect_contains_pointer(seen) { x -= ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.x)) }
        let bar = egui::Rect::from_min_max(pos2(seen.left(), seen.bottom()), pos2(seen.right(), seen.bottom() + 8.0));
        let e = ui.interact(bar, id, Sense::click_and_drag());
        let long = (seen.width() / wide * bar.width()).max(32.0);
        let way = bar.width() - long;
        if e.dragged() { x += e.drag_delta().x / way.max(1.0) * last }
        x = x.clamp(0.0, last);
        ui.data_mut(|d| d.insert_temp(id, x));
        let on = e.hovered() || e.dragged();
        ui.painter().rect_filled(egui::Rect::from_min_size(pos2(bar.left() + x / last * way, bar.top() + 2.0), vec2(long, if on { 6.0 } else { 4.0 })), 4.0, if on { l.ctl } else { l.ctl.gamma_multiply(0.5) });
        x
    }
    fn head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, act: &mut Act, print: &mut bool, way: &mut look::Trail, find: &mut String) {
        ui.horizontal(|ui| {
            if self.choosing.is_some() && icon_button(ui, l, icons::ARROW_LEFT, t!("Не выбирать Esc"), false).clicked() { *act = Act::Back }
            look::trail(ui, l, way);
            let is_phone = crate::phone::is_phone(ui.ctx());
            let right = if is_phone { 88.0 } else { 370.0 } + if self.feed.tree { 80.0 } else { 0.0 } + if self.choosing.is_some() { 110.0 } else { 0.0 };
            let name = if self.choosing.is_some() { t!("Выбор: {title}", title = self.feed.title) } else { self.feed.title.clone() };
            if self.path.is_empty() || self.flat { look::title(ui, &name, right); } else {
                // folders are a part of the way
                let mut x = look::Trail { names: [name].into_iter().chain(self.path.iter().map(|p| p.1.clone())).collect(), to: None };
                let here = x.names.pop().unwrap_or_default();
                look::trail(ui, l, &mut x);
                look::title(ui, &here, right);
                if let Some(n) = x.to { let was = self.path[n].0; self.path.truncate(n); self.into(i, Some(was)) }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let own = if self.choosing.is_none() && self.feed.count > 0 { i.actions(self.feed.meta) } else { Default::default() };
                match crate::forms::others(ui, l, i, &[], &own, &[("ListSettings", t!("Настроить список…"))]) {
                    Some(crate::forms::Other::Command(_)) => self.set_up(i),
                    Some(crate::forms::Other::Own(k)) => if let Some(x) = self.own(i, k) { *act = x },
                    _ => {}
                }
                if let Some(f) = self.choosing {
                    if main_button(ui, l, icons::CHECK, t!("Выбрать"), "Enter").clicked() {
                        let x = self.feed.line(i, self.at).ok().flatten().map(|(p, n)| (p[n].id, p[n].folder));
                        match x { Some((id, folder)) if f == Folders::Both || folder == (f == Folders::Folders) => *act = Act::Open(id), Some(_) => self.note = Some(if f == Folders::Folders { t!("Здесь выбирают папку") } else { t!("Это папка, а нужен элемент") }.into()), None => {} }
                    }
                    if is_phone { if icon_button(ui, l, icons::PLUS, t!("Создать"), false).clicked() { *act = Act::Create } return }
                    if plain_button(ui, l, icons::PLUS, t!("Создать"), "Ins").clicked() { *act = Act::Create }
                } else if is_phone { if icon_button(ui, l, icons::PLUS, t!("Создать"), false).clicked() { *act = Act::Create } return } else if main_button(ui, l, icons::PLUS, t!("Создать"), "Ins").clicked() { *act = Act::Create }
                if icon_button(ui, l, icons::REFRESH_CW, t!("Обновить F5"), false).clicked() { *act = Act::Refresh }
                if self.choosing.is_none() && self.feed.count > 0 && icon_button(ui, l, icons::PRINTER, t!("Печать Ctrl+P"), false).clicked() { *print = true }
                if self.choosing.is_none() && self.feed.count > 0 && i.has_map(self.feed.meta) && plain_button(ui, l, icons::WORKFLOW, t!("Карта"), "").clicked() { if let Some(id) = self.current(i) { *act = Act::Map(id) } }
                self.calculator(ui, l);
                if self.feed.tree && !self.flat && icon_button(ui, l, icons::FOLDER_PLUS, t!("Новая папка Ctrl+F9"), false).clicked() { *act = Act::Folder }
                if self.feed.tree && icon_button(ui, l, icons::LIST, t!("Без папок"), self.flat).clicked() { self.flat = !self.flat; let was = self.current(i); self.into(i, was) }
                bar::search(ui, l, find);
            });
        });
    }
    /// Why nothing is seen; true: filters are to be taken off.
    fn empty(&self, ui: &mut Ui, l: &Look) -> bool {
        let narrowed = !self.feed.ask.only.is_empty() || self.span.is_some() || self.feed.ask.posted.is_some() || self.feed.ask.more.iter().any(|c| c.works());
        let (a, b) = if !self.feed.ask.find.trim().is_empty() { (t!("Ничего не найдено"), t!("Измените текст поиска или нажмите Esc")) } else if narrowed { (t!("Здесь пусто"), t!("За этот период и с этим отбором ничего нет")) } else if self.path.is_empty() { (t!("Пока ничего нет"), t!("Нажмите «Создать»")) } else { (t!("В этой папке пусто"), t!("Нажмите «Создать», и новое появится здесь")) };
        ui.add_space(16.0);
        ui.label(RichText::new(a).font(bold(TEXT)));
        ui.label(RichText::new(b).color(l.muted));
        if !narrowed { return false }
        ui.add_space(8.0);
        plain_button(ui, l, "", t!("Показать всё"), "").clicked()
    }
    fn foot(&mut self, ui: &mut Ui, l: &Look, i: &Interp, doc: bool) -> bool {
        let n = self.pick.len(self.feed.count);
        let (mut post, mut print, mut mark) = (false, false, false);
        let r = ui.available_rect_before_wrap();
        look::rule(ui, r, l);
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(vec2(r.width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
            if n < 2 {
                let all = many(self.feed.count);
                ui.label(RichText::new(self.out_of().unwrap_or_else(|| if doc { t!("{n} {n|документ|документа|документов}", n = all) } else { t!("{n} {n|строка|строки|строк}", n = all) })).size(13.0).color(l.muted));
                if !self.feed.summed().is_empty() { ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(self.about()).size(13.0).color(l.muted)).truncate())); }
                return
            }
            ui.label(RichText::new(t!("Выбрано {n}", n = many(n))).font(bold(13.0)));
            for (t, v) in self.sums.iter().take(3) { ui.label(RichText::new(format!("{t} {v}")).size(13.0).color(l.muted)); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                mark = plain_button(ui, l, icons::TRASH_2, t!("Пометить на удаление"), "Del").clicked();
                print = plain_button(ui, l, icons::PRINTER, t!("Печать"), "Ctrl+P").clicked();
                if doc { post = plain_button(ui, l, icons::CIRCLE_CHECK, t!("Провести"), "").clicked() }
            });
        });
        if post { self.post(i) }
        if mark { self.mark(i) }
        print
    }
}
/// `940 318`
pub fn many(n: usize) -> String { let s = n.to_string(); let mut o = String::new(); for (k, c) in s.chars().enumerate() { if k > 0 && (s.len() - k) % 3 == 0 { o.push('\u{a0}') } o.push(c) } o }
fn told(what: &str, n: usize, said: Vec<String>) -> String { let mut t = format!("{what}: {}", many(n)); if let Some(x) = said.first() { t += &t!(". Не получилось: {n}. {x}", n = many(said.len()), x) } t }
/// Widths of columns in a given room: what is left is divided among all, what lacks is taken from the widest.
fn spread(mut need: Vec<f32>, room: f32) -> Vec<f32> {
    let sum: f32 = need.iter().sum();
    if sum <= room { for x in &mut need { *x *= room / sum } return need }
    let mut order = need.clone();
    order.sort_by(f32::total_cmp);
    let mut left = room;
    let mut cap = 0.0;
    for (n, x) in order.iter().enumerate() {
        cap = left / (order.len() - n) as f32;
        if *x > cap { break }
        left -= x;
    }
    need.into_iter().map(|x| x.min(cap)).collect()
}
#[cfg(test)]
mod tests {
    #[test]
    fn columns_fill_the_room() {
        assert_eq!(super::spread(vec![100.0, 300.0], 800.0), [200.0, 600.0]);
        assert_eq!(super::spread(vec![100.0, 300.0, 500.0], 500.0), [100.0, 200.0, 200.0]);
        assert_eq!(super::spread(vec![100.0, 100.0], 100.0), [50.0, 50.0]);
    }
}
