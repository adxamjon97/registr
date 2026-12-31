//! The editor of a managed form: elements, data and commands at the left, the form itself with values of a sample in the middle, what is chosen at the right. The mockup is `docs/muharrir-2.html`.
//! The form is changed as a text, see `form_draft.rs` of the core; its procedures stand on the page of its module.
use crate::form_edit_side as side;
use crate::form_edit_tree as left;
use crate::forms::Managed;
use crate::icons;
use crate::list::bar::segment;
use crate::look::{self, Look, bold, icon_button, main_button, sans, text};
use crate::project::Project;
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Popup, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::form::{What, form};
use registr::form_design::Design;
use registr::form_draft::{self, Attribute, Command, Datum, Draft, Element, FORM, Look as Rule, New, Place, Section, holds};
use registr::form_words::{Event, Shape};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What the page asks of the studio.
pub enum Out { /** The module of the form, at this method. */ Code(Option<String>), /** A new procedure of an event. */ Handler(i64, &'static Event), /** The same of a command. */ Action(String), Run, Undo, Redo, Save, Say(String) }
/// What is chosen: an element by its number, or a part of the form by its name and column.
#[derive(Clone, PartialEq, Debug)]
pub enum Pick { Element(i64), Part(Section, String, Option<String>) }
/// What the pointer carries.
#[derive(Clone, Debug)]
pub enum Held { Element(i64, String), New(New, String) }
impl Held { fn name(&self) -> &str { match self { Held::Element(_, n) | Held::New(_, n) => n } } }

pub struct FormEdit {
    pub draft: Draft, design: Design,
    /// The picture; `Err`: why there is none.
    pub drawn: Result<Managed, String>,
    /// Elements by their place in the picture.
    ids: HashMap<usize, i64>,
    dir: PathBuf, meta: Option<usize>, name: String,
    pub tree: Vec<Element>, pub attrs: Vec<Attribute>, pub params: Vec<Attribute>, pub commands: Vec<Command>, pub data: Vec<Datum>, pub looks: Vec<Rule>,
    pub on: Pick, /** Chosen while a field is still open: it gives its text first. */ pub want: Option<Pick>,
    pub side: usize, pub closed: HashSet<String>, /** All properties are shown at the right. */ pub all: bool, pub sought: String,
    pub held: Option<Held>, /** Where it would stand. */ pub place: Option<Place>,
    /// Where rows of the tree of elements were in this frame.
    pub rows: Vec<(i64, Rect)>,
    /// A field whose text was refused: its name, why, what was typed.
    pub bad: Option<(String, String, String)>,
    /// The name of what is chosen is typed now.
    pub naming: bool, /** The tree of the configuration that has given its place to a narrow window. */ pub gave: Option<crate::app::Side>, /** Properties of the chosen element. */ pub props: Vec<(String, String, Shape)>, pub reveal: bool, version: usize,
}

/// `Документ.Реализация.Форма.ФормаДокумента` as the page is called: `Реализация: ФормаДокумента`.
pub fn title(p: &Project, file: usize) -> String { let f = &p.files[file]; let n = f.name.rsplit('.').next().unwrap_or(""); f.object.map_or(n.to_string(), |o| format!("{}: {n}", p.cfg.objects[o].name)) }
/// Whether a module is of a form that can be drawn and changed here.
pub fn drawable(p: &Project, file: usize) -> bool { let f = &p.files[file]; p.source.form == registr::source::Form::Xml && f.of_form() && xml(p, file).is_some_and(|x| x.is_file()) }
fn xml(p: &Project, file: usize) -> Option<PathBuf> { Some(p.files[file].path.parent()?.with_extension("xml")) }

impl FormEdit {
    pub fn open(p: &Project, file: usize) -> Result<Self, String> {
        let path = xml(p, file).ok_or("Form.xml")?;
        let draft = Draft::open(&path, &p.cfg.lang)?;
        let dir = path.parent().and_then(|d| d.parent()).ok_or("Form.xml")?.to_path_buf();
        let f = &p.files[file];
        let mut s = Self {
            draft, design: Design::new(p.cfg.clone())?, drawn: Err(String::new()), ids: HashMap::new(), dir, meta: f.object, name: f.name.clone(), tree: vec![], attrs: vec![], params: vec![], commands: vec![], data: vec![], looks: vec![],
            on: Pick::Element(FORM), want: None, side: 0, closed: HashSet::new(), all: false, sought: String::new(), held: None, place: None, rows: vec![], bad: None, naming: false, gave: None, props: vec![], reveal: false, version: 0,
        };
        s.read()?;
        Ok(s)
    }
    /// The page read anew: the same element, what can be undone.
    pub fn after(self, mut new: Self) -> Self {
        new.draft.keep_steps(&self.draft);
        (new.side, new.closed, new.all, new.sought, new.version) = (self.side, self.closed, self.all, self.sought, self.version);
        new.gave = self.gave;
        new.on = self.on;
        new.settle();
        new
    }
    pub fn dirty(&self) -> bool { self.draft.changed() }
    fn read(&mut self) -> Result<(), String> {
        self.tree = self.draft.tree()?;
        (self.attrs, self.params, self.commands) = (self.draft.attributes()?, self.draft.parameters()?, self.draft.commands()?);
        self.data = form_draft::data(&self.design.interp.cfg, &self.attrs);
        self.looks = self.draft.looks()?;
        self.drawn = self.design.form(&self.dir, self.meta, &self.name, self.draft.text()).map(|f| { let mut m = Managed::new(f); m.drawn = Some(vec![]); m });
        self.ids.clear();
        if let Ok(m) = &self.drawn {
            let by: HashMap<String, i64> = self.tree.iter().map(|e| (e.name.to_lowercase(), e.id)).collect();
            self.ids.extend(form(&m.f).items.borrow().iter().enumerate().skip(1).filter_map(|(k, x)| Some((k, *by.get(&x.low)?))));
        }
        self.version += 1;
        self.settle();
        Ok(())
    }
    /// What is chosen may be gone; its page is shown.
    fn settle(&mut self) {
        let there = match &self.on { Pick::Element(id) => self.tree.iter().any(|e| e.id == *id), Pick::Part(s, n, col) => self.part(*s, n, col.as_deref()).is_some() || *s == Section::Commands && self.commands.iter().any(|c| c.name == *n) };
        if !there { self.on = Pick::Element(FORM) }
        self.chosen();
    }
    fn chosen(&mut self) { self.turn_pages(); self.props = if let Pick::Element(id) = self.on { self.draft.properties(id).unwrap_or_default() } else { vec![] } }
    pub fn part(&self, s: Section, name: &str, col: Option<&str>) -> Option<&Attribute> {
        let a = match s { Section::Attributes => &self.attrs, Section::Parameters => &self.params, Section::Commands => return None }.iter().find(|a| a.name == name)?;
        match col { Some(c) => a.cols.iter().find(|x| x.name == c), None => Some(a) }
    }
    pub fn element(&self) -> Option<&Element> { if let Pick::Element(id) = self.on { self.tree.iter().find(|e| e.id == id) } else { None } }
    /// The chosen element is seen: pages above it are turned to it.
    fn turn_pages(&self) {
        let (Pick::Element(id), Ok(m)) = (&self.on, &self.drawn) else { return };
        let mut items = form(&m.f).items.borrow_mut();
        let Some(mut k) = self.ids.iter().find(|x| x.1 == id).map(|x| *x.0) else { return };
        while k != 0 { let up = items[k].parent; if items[k].what == What::Page { items[up].row = Some(k) } k = up }
    }
    #[cfg(test)]
    pub fn place_of(&self, id: i64) -> Option<usize> { self.ids.iter().find(|x| *x.1 == id).map(|x| *x.0) }
    pub fn choose(&mut self, x: Pick) {
        if let Pick::Element(id) = x { let mut up = Some(id); while let Some(e) = up.and_then(|i| self.tree.iter().find(|e| e.id == i)).filter(|e| e.id != FORM) { self.closed.remove(&e.up.to_string()); up = Some(e.up) } }
        if x != self.on { (self.on, self.bad, self.naming, self.reveal) = (x, None, false, true) }
        self.chosen();
    }
    /// A change of the form; false: it was refused, `at` says by which field.
    pub fn edit<T>(&mut self, at: &str, typed: &str, f: impl FnOnce(&mut Draft) -> Result<T, String>) -> Option<T> {
        let was = self.draft.text().to_string();
        match self.draft.step(f) {
            Ok(x) => { self.bad = None; if was != self.draft.text() { if let Err(x) = self.read() { self.bad = Some((String::new(), x, String::new())) } } Some(x) }
            Err(x) => { self.bad = Some((at.into(), x, typed.into())); None }
        }
    }
    pub fn back(&mut self, forward: bool) -> bool { let r = self.draft.back(forward); if r { self.bad = None; if let Err(x) = self.read() { self.bad = Some((String::new(), x, String::new())) } } r }
    /// Where something new goes when only the button was pressed: into what is chosen, after it, or to the end of the form.
    pub fn best(&self, new: &New) -> Place {
        let on = if let Pick::Element(id) = self.on { id } else { FORM };
        let mut tries = vec![Place::Into(on), Place::After(on)];
        let mut up = Some(on);
        while let Some(e) = up.and_then(|i| self.tree.iter().find(|e| e.id == i)).filter(|e| e.id != FORM) { tries.extend([Place::Into(e.up), Place::After(e.up)]); up = Some(e.up) }
        // data of a table and buttons know their own place
        tries.extend(self.tree.iter().filter(|e| e.tag == "Table").map(|e| Place::Into(e.id)));
        tries.extend([Place::Into(FORM), Place::Into(-1)]);
        tries.into_iter().find(|p| Draft::takes(&self.tree, new, *p).is_ok()).unwrap_or(Place::Into(FORM))
    }
    pub fn add(&mut self, new: &New, at: Place) { if let Some(id) = self.edit("", "", |d| d.add(new, at)) { self.side = 0; self.choose(Pick::Element(id)); self.reveal = true } }
    pub fn delete(&mut self) -> Option<String> {
        let on = self.on.clone();
        let left = match &on {
            Pick::Element(id) => {
                // the neighbour is chosen next
                let up = self.element().map_or(FORM, |e| e.up);
                let near: Vec<i64> = self.tree.iter().filter(|e| e.up == up && !e.inner && e.id != FORM).map(|e| e.id).collect();
                let next = near.iter().position(|i| i == id).and_then(|k| near.get(k + 1).or(k.checked_sub(1).and_then(|k| near.get(k)))).copied().unwrap_or(up);
                let v = self.edit("", "", |d| d.remove(*id))?;
                self.choose(Pick::Element(next));
                v
            }
            Pick::Part(s, n, c) => self.edit("", "", |d| d.remove_part(*s, n, c.as_deref()))?,
        };
        (!left.is_empty()).then(|| t!("На это ещё смотрят элементы: {names}", names = left.join(", ")))
    }
    pub fn nudge(&mut self, down: bool) { if let Pick::Element(id) = self.on { if let Some(p) = Draft::next_place(&self.tree, id, down) { self.edit("", "", |d| d.shift(id, p)); self.reveal = true } } }
    fn drop(&mut self) {
        let (Some(h), Some(at)) = (self.held.take(), self.place.take()) else { return };
        match h { Held::Element(id, _) => { self.edit("", "", |d| d.shift(id, at)); self.choose(Pick::Element(id)) } Held::New(n, _) => self.add(&n, at) }
    }
    fn fits(&self, h: &Held, at: Place) -> bool { match h { Held::Element(id, _) => Draft::fits(&self.tree, *id, at).is_ok(), Held::New(n, _) => Draft::takes(&self.tree, n, at).is_ok() } }
    /// The place for what is held: among rows of the tree (`flat`) or elements of the picture.
    fn seek(&self, h: &Held, at: egui::Pos2, all: &[(i64, Rect)], flat: bool) -> Option<Place> {
        let mut near: Vec<&(i64, Rect)> = all.iter().filter(|x| x.1.expand(5.0).contains(at)).collect();
        near.sort_by(|a, b| a.1.area().total_cmp(&b.1.area()));
        for (id, r) in near {
            let Some(e) = self.tree.iter().find(|e| e.id == *id) else { continue };
            let across = !flat && self.across(e);
            let k = if across { (at.x - r.left()) / r.width() } else { (at.y - r.top()) / r.height() };
            let edge = if flat { 0.3 } else { 0.25 };
            let beside = if k < 0.5 { Place::Before(e.id) } else { Place::After(e.id) };
            let tries = if holds(&e.tag) && (k > edge && k < 1.0 - edge || e.id == FORM) { [Place::Into(e.id), beside] } else { [beside, Place::Into(e.id)] };
            if let Some(p) = tries.into_iter().find(|p| self.fits(h, *p) && (holds(&e.tag) || !matches!(p, Place::Into(_)))) { return Some(p) }
        }
        None
    }
    /// Whether neighbours of an element stand beside it, not under it.
    fn across(&self, e: &Element) -> bool {
        let Ok(m) = &self.drawn else { return false };
        let Some(k) = self.ids.iter().find(|x| *x.1 == e.id).map(|x| *x.0) else { return false };
        let items = form(&m.f).items.borrow();
        let up = &items[items[k].parent];
        matches!(up.what, What::Bar | What::Buttons | What::Columns | What::Table | What::Pages) || !up.down && matches!(up.what, What::Group | What::Page | What::Form)
    }
    /// Elements of the picture and where they are, the form first.
    fn shapes(&self, card: Rect) -> Vec<(i64, Rect)> { std::iter::once((FORM, card)).chain(self.drawn.iter().flat_map(|m| m.drawn.iter().flatten()).filter_map(|(k, r)| Some((*self.ids.get(k)?, *r)))).collect() }
    pub fn id(&self, at: &str) -> Id { Id::unique((self.draft.path(), "form", self.version, format!("{:?}", self.on), at)) }
}

pub fn show(ui: &mut Ui, l: &Look, s: &mut FormEdit, p: &Project, file: usize) -> Vec<Out> {
    let mut out = vec![];
    Panel::top("form-bar").exact_size(52.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 10))).show(ui, |ui| bar(ui, l, s, &title(p, file), &mut out));
    look::rule(ui, ui.available_rect_before_wrap(), l);
    let wide = ui.available_width();
    s.rows.clear();
    if wide > 520.0 {
        Panel::left("form-left").exact_size(if wide > 900.0 { 284.0 } else { 220.0 }).resizable(false).show_separator_line(false).frame(Frame::NONE.fill(l.bg).inner_margin(Margin { left: 8, right: 8, top: 8, bottom: 0 })).show(ui, |ui| left::show(ui, l, s));
    }
    if wide > 760.0 {
        Panel::right("form-side").exact_size(if wide > 900.0 { 290.0 } else { 260.0 }).resizable(false).show_separator_line(false).frame(Frame::NONE.fill(l.bg).inner_margin(Margin { left: 14, right: 0, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().id_salt("form-side").auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            side::show(ui, l, s, p, &mut out);
        }));
    }
    egui::CentralPanel::default().frame(Frame::NONE.fill(l.side).inner_margin(Margin { left: 20, right: 6, top: 20, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().id_salt(("form-paper", s.draft.path())).auto_shrink(false).show(ui, |ui| { ui.set_width(ui.available_width() - 14.0); paper(ui, l, s) }));
    keys(ui, s, &mut out);
    if let Some(w) = s.want.take() { s.choose(w) }
    // a refusal without a field of its own is said below
    if let Some(b) = s.bad.take_if(|b| b.0.is_empty()) { out.push(Out::Say(b.1)) }
    out
}
fn bar(ui: &mut Ui, l: &Look, s: &mut FormEdit, title: &str, out: &mut Vec<Out>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let words = ui.available_width() > 720.0;
        if words { if main_button(ui, l, icons::PLAY, t!("Открыть как в работе"), "F5").clicked() { out.push(Out::Run) } } else if icon_button(ui, l, icons::PLAY, t!("Открыть как в работе"), false).clicked() { out.push(Out::Run) }
        ui.add_enabled_ui(s.dirty(), |ui| if icon_button(ui, l, icons::SAVE, t!("Сохранить Ctrl+S"), false).clicked() { out.push(Out::Save) });
        ui.add_enabled_ui(s.draft.can_back(true), |ui| if icon_button(ui, l, icons::REDO_2, t!("Повторить Ctrl+Y"), false).clicked() { out.push(Out::Redo) });
        ui.add_enabled_ui(s.draft.can_back(false), |ui| if icon_button(ui, l, icons::UNDO_2, t!("Отменить Ctrl+Z"), false).clicked() { out.push(Out::Undo) });
        if segment(ui, l, Id::unique("form-view"), "", &[("", t!("Вид")), ("", t!("Код"))], 0, false).is_some() { out.push(Out::Code(None)) }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 32.0), Sense::hover());
            look::icon(ui, r.center(), icons::APP_WINDOW, 17.0, l.text);
            ui.add(egui::Label::new(egui::RichText::new(title).font(bold(18.0))).truncate());
        });
    });
}
/// The form on its card, and what a person does over it.
fn paper(ui: &mut Ui, l: &Look, s: &mut FormEdit) {
    let card = Frame::NONE.fill(l.bg).stroke(Stroke::new(1.0, l.line)).corner_radius(10.0).inner_margin(18).show(ui, |ui| {
        ui.set_width(ui.available_width());
        match &mut s.drawn {
            Ok(m) => { ui.scope(|ui| { ui.visuals_mut().disabled_alpha = 1.0; ui.disable(); m.draw(ui, l, &s.design.interp, true, &mut look::Trail::default()) }); }
            Err(x) => { ui.label(egui::RichText::new(t!("Форма не нарисована: {x}", x)).color(l.err)); }
        }
    }).response.rect;
    ui.add_space(10.0);
    look::caption(ui, l, t!("Это настоящая форма с примером данных. Щелчок выбирает элемент, перетаскивание переставляет."));
    ui.add_space(20.0);
    let all = s.shapes(card);
    let e = ui.interact(card, Id::unique((s.draft.path(), "form-card")), Sense::click_and_drag());
    let under = |at: egui::Pos2| all.iter().filter(|x| x.1.contains(at)).min_by(|a, b| a.1.area().total_cmp(&b.1.area())).map_or(FORM, |x| x.0);
    if let (true, Some(at)) = (e.clicked(), e.interact_pointer_pos()) { s.want = Some(Pick::Element(under(at))); s.side = 0; free(ui) }
    if let (true, Some(at)) = (e.drag_started(), ui.input(|i| i.pointer.press_origin())) { let id = under(at); if let Some(x) = s.tree.iter().find(|x| x.id == id && !x.inner && id != FORM) { s.held = Some(Held::Element(id, x.name.clone())); s.want = Some(Pick::Element(id)) } }
    let shown = ui.clip_rect();
    // the chosen one has its frame, the one under the pointer a thin one
    let find = |id: i64| all.iter().find(|x| x.0 == id && id != FORM).map(|x| x.1);
    let ink = ui.painter();
    if let (Some(at), None) = (e.hover_pos(), &s.held) { if let Some(r) = find(under(at)) { ink.rect_stroke(r.expand(5.0), 8.0, Stroke::new(1.0, l.ctl), StrokeKind::Inside); } }
    if let Pick::Element(id) = s.on { if let Some(r) = find(id) { ink.rect_stroke(r.expand(6.0), 8.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); if std::mem::take(&mut s.reveal) && !shown.contains_rect(r) { ui.scroll_to_rect(r.expand(20.0), Some(Align::Center)) } } }
    // what is held stands where the line is
    let Some(h) = s.held.clone() else { s.place = None; return };
    let Some(at) = ui.input(|i| i.pointer.interact_pos()) else { return };
    s.place = if shown.contains(at) && card.expand(20.0).contains(at) { s.seek(&h, at, &all, false) } else { s.seek(&h, at, &s.rows, true) };
    if let Some(p) = s.place {
        let on_paper = shown.contains(at);
        let from: &[(i64, Rect)] = if on_paper { &all } else { &s.rows };
        mark(ui, l, s, p, from, on_paper, &h);
    }
    let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("form-held")));
    let g = top.layout_no_wrap(h.name().into(), sans(13.0), l.text);
    let r = Rect::from_min_size(at + vec2(14.0, 10.0), g.size() + vec2(16.0, 10.0));
    top.rect(r, CornerRadius::same(6), l.bg, Stroke::new(1.0, if s.place.is_some() { l.acc } else { l.line }), StrokeKind::Inside);
    top.galley(r.min + vec2(8.0, 5.0), g, l.text);
    ui.ctx().set_cursor_icon(if s.place.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::NoDrop });
    if ui.input(|i| i.key_pressed(Key::Escape)) { (s.held, s.place) = (None, None) } else if ui.input(|i| !i.pointer.any_down()) { s.drop(); ui.ctx().request_repaint() }
}
/// The line where the element will stand.
fn mark(ui: &Ui, l: &Look, s: &FormEdit, p: Place, all: &[(i64, Rect)], words: bool, h: &Held) {
    let rect = |id: i64| all.iter().find(|x| x.0 == id).map(|x| x.1);
    let ink = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("form-line")));
    let pen = Stroke::new(3.0, l.acc);
    let say = |at: egui::Pos2, room: f32| if words { let g = ink.layout_no_wrap(t!("сюда встанет «{name}»", name = h.name()), sans(12.0), l.muted); let r = Rect::from_min_size(at, g.size()); if room > 90.0 { ink.rect_filled(r.expand2(vec2(4.0, 1.0)), 4.0, l.bg); ink.galley(r.min, g, Color32::PLACEHOLDER); } };
    match p {
        Place::Into(id) => {
            let last = s.tree.iter().rev().find(|e| e.up == id && !e.inner && e.id != FORM && rect(e.id).is_some()).and_then(|e| rect(e.id)).filter(|_| words);
            let Some(r) = rect(id) else { return };
            if let (Some(b), true) = (last, words) { let y = b.bottom() + 5.0; ink.hline(b.x_range(), y, pen); say(pos2(b.left(), y + 7.0), b.width()) } else { ink.rect_stroke(r.expand(2.0), 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); if words { say(r.left_top() + vec2(8.0, 6.0), r.width()) } }
        }
        Place::Before(id) | Place::After(id) => {
            let (Some(r), Some(e)) = (rect(id), s.tree.iter().find(|e| e.id == id)) else { return };
            let after = matches!(p, Place::After(_));
            if words && s.across(e) { let x = if after { r.right() + 5.0 } else { r.left() - 5.0 }; ink.vline(x, r.y_range(), pen); say(pos2(x + 8.0, r.top()), 200.0) }
            else { let y = if !words { if after { r.bottom() } else { r.top() } } else if after { r.bottom() + 5.0 } else { r.top() - 5.0 }; ink.hline(r.x_range(), y, pen); if words { say(pos2(r.left(), y + 7.0), r.width()) } }
        }
    }
}
/// A field that is open gives its text.
pub fn free(ui: &Ui) { ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) }
fn keys(ui: &Ui, s: &mut FormEdit, out: &mut Vec<Out>) {
    if ui.ctx().text_edit_focused() || Popup::is_any_open(ui.ctx()) || ui.memory(|m| m.top_modal_layer().is_some()) { return }
    let hit = |m, k: Key| ui.input_mut(|i| i.consume_key(m, k));
    for (k, down) in [(Key::ArrowUp, false), (Key::ArrowDown, true)] {
        if hit(Modifiers::ALT, k) { s.nudge(down) }
        if hit(Modifiers::NONE, k) && s.side == 0 { s.step(down) }
    }
    if hit(Modifiers::NONE, Key::Delete) { out.extend(s.delete().map(Out::Say)) }
    if hit(Modifiers::NONE, Key::F2) && s.renames() { s.naming = true }
}
impl FormEdit {
    pub fn renames(&self) -> bool { !matches!(self.on, Pick::Element(FORM)) && self.element().is_none_or(|e| !e.inner) }
    /// The row above or below in the tree of elements.
    fn step(&mut self, down: bool) {
        let rows: Vec<i64> = left::rows(self).iter().map(|e| e.id).collect();
        let at = self.element().and_then(|e| rows.iter().position(|i| *i == e.id));
        let to = match at { Some(k) if down => rows.get(k + 1), Some(k) => k.checked_sub(1).and_then(|k| rows.get(k)), None => rows.first() };
        if let Some(id) = to.copied() { self.choose(Pick::Element(id)) }
    }
}
/// A short text cut to a width, for headings.
pub fn head(ui: &mut Ui, l: &Look, t: &str) { ui.add_space(12.0); let r = crate::object::area(ui, 24.0); text(ui, pos2(r.left(), r.center().y), t, bold(look::TEXT), l.text, r.width()); }
