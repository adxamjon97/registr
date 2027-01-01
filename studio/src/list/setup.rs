//! «Настроить список…»: the filter, the order, the groups and the colours of a list in one window, for lists of the window and for dynamic
//! lists of forms. Nothing is asked of the base until «Применить». The mockup is `docs/oynachalar.html`, the third state. Headings of groups
//! among the rows and the colours of rows are drawn from here, too.
use super::bar::{Go, period};
use crate::fields::{self, Around, Did, Stand};
use crate::look::{self, Look, SMALL, TEXT, bold, caption, icon, icon_button, main_button, named, plain_button, sans, text};
use crate::{icons, roll, signs};
use eframe::egui::{self, Align, Color32, Id, Key, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use registr::choice::{Folders, Wish};
use registr::feed::{Avail, Cond, Heads, IN_SPAN, Paint, Row, SAME, Settings, Setup, Sort, TONES, View, how_text, of_many, values};
use registr::interp::Interp;
use registr::meta::{Field, Role, Ty};
use registr::objects::Obj;
use registr::report::{Span, Unit, needs_value};
use registr::ui::{Cell, Edit};
use registr::value::Value;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const WIDE: f32 = 680.0;
const SIDE: i8 = 20;
const HIGH: f32 = 40.0;

/// A row of a section keeps its number when it is moved, and with it the focus and what is typed.
struct Line<T> { id: u64, x: T }
/// What the person has done with the window.
pub enum Out { Stay, Close, Take(Setup) }
#[derive(Clone, Copy, PartialEq)]
enum Part { Filter, Order, Group, Colour }
pub struct Dialog {
    s: Settings, last: u64,
    filter: Vec<Line<Cond>>, order: Vec<Line<Sort>>, groups: Vec<Line<String>>, paints: Vec<Line<Paint>>,
    /// What is typed as values, and dates of periods.
    cells: HashMap<u64, Cell>, dates: HashMap<u64, [String; 2]>,
    /// The colour whose condition is being changed.
    open: Option<u64>,
    menu: Menu, pub wrong: Option<String>,
}
/// The menu of fields: those of a reference are one step further.
#[derive(Default)]
struct Menu { way: Vec<Avail>, find: String }

fn put<T>(last: &mut u64, all: Vec<T>) -> Vec<Line<T>> { all.into_iter().map(|x| { *last += 1; Line { id: *last, x } }).collect() }
impl Dialog {
    pub fn new(s: Settings) -> Dialog {
        let mut d = Dialog { last: 0, filter: vec![], order: vec![], groups: vec![], paints: vec![], cells: HashMap::new(), dates: HashMap::new(), open: None, menu: Menu::default(), wrong: None, s };
        d.fill(d.s.now.clone());
        d
    }
    fn fill(&mut self, s: Setup) {
        let n = &mut self.last;
        (self.filter, self.order, self.groups, self.paints) = (put(n, s.filter), put(n, s.order), put(n, s.groups), put(n, s.paints));
        self.cells.clear();
        self.open = None;
    }
    /// What is set now.
    pub fn setup(&self) -> Setup { Setup { filter: self.filter.iter().map(|x| x.x.clone()).collect(), order: self.order.iter().map(|x| x.x.clone()).collect(), groups: self.groups.iter().map(|x| x.x.clone()).collect(), paints: self.paints.iter().map(|x| x.x.clone()).collect() } }
    fn id(&mut self) -> u64 { self.last += 1; self.last }

    pub fn draw(&mut self, ctx: &egui::Context, l: &Look, i: &Interp) -> Out {
        fields::occupy(ctx);
        let mut out = Out::Stay;
        // menus and lists of values are one floor higher: opened by a quick click, they would come up under the dialog
        let area = egui::Modal::default_area(Id::unique("list setup")).order(egui::Order::Middle);
        let m = egui::Modal::new(area.layer().id).area(area).frame(egui::Frame::popup(&ctx.global_style()).fill(l.bg).corner_radius(12.0).inner_margin(0)).show(ctx, |ui| {
            ui.set_width(WIDE.min(ctx.content_rect().width() - 32.0));
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let pad = |ui: &mut Ui, top, f: &mut dyn FnMut(&mut Ui)| { egui::Frame::NONE.inner_margin(Margin { left: SIDE, right: SIDE, top, bottom: top }).show(ui, |ui| { ui.set_width(ui.available_width()); f(ui) }); };
            pad(ui, 8, &mut |ui| { ui.horizontal(|ui| {
                ui.label(RichText::new(t!("Настройка списка")).font(bold(16.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::X, t!("Закрыть (Esc)"), false).clicked() { out = Out::Close });
            }); });
            let most = ctx.content_rect().height() - 160.0;
            egui::ScrollArea::vertical().id_salt("list setup").max_height(most).show(ui, |ui| pad(ui, 8, &mut |ui| self.parts(ui, l, i)));
            ui.add_space(8.0);
            let r = ui.available_rect_before_wrap();
            ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.line));
            pad(ui, 12, &mut |ui| {
                if let Some(t) = &self.wrong { ui.label(RichText::new(t).color(l.err)); ui.add_space(8.0) }
                ui.horizontal(|ui| {
                    if words(ui, l, t!("Начальное состояние"), t!("Как задано в конфигурации")).clicked() { let s = self.s.start.clone(); self.fill(s) }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if main_button(ui, l, icons::CHECK, t!("Применить"), "Ctrl+Enter").clicked() || ui.input_mut(|k| k.consume_key(Modifiers::COMMAND, Key::Enter)) { out = Out::Take(self.setup()) }
                        if plain_button(ui, l, "", t!("Отмена"), "Esc").clicked() { out = Out::Close }
                    });
                });
            });
        });
        if matches!(out, Out::Stay) && m.should_close() { return Out::Close }
        out
    }
    fn parts(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        self.head(ui, l, i, Part::Filter);
        for t in self.s.fixed.clone() { row(ui, l, |ui, r, _| { icon(ui, pos2(r.left() + 18.0, r.center().y), icons::LOCK, 15.0, l.muted); text(ui, pos2(r.left() + 44.0, r.center().y), &t, sans(TEXT), l.muted, r.width() - 44.0); ui.interact(r, ui.scope_id().with("fixed"), Sense::hover()).on_hover_text(t!("Задано в конфигурации, здесь не меняется")); }) }
        let mut gone = None;
        for k in 0..self.filter.len() {
            let id = self.filter[k].id;
            row(ui, l, |ui, _, hot| {
                switch(ui, l, id, &mut self.filter[k].x.on);
                let mut c = self.filter[k].x.clone();
                self.condition(ui, l, i, id, &mut c);
                self.filter[k].x = c;
                if bin(ui, l, hot) { gone = Some(k) }
            });
        }
        if let Some(k) = gone.take() { self.filter.remove(k); }

        self.head(ui, l, i, Part::Order);
        let mut rows = vec![];
        for k in 0..self.order.len() {
            let id = self.order[k].id;
            let name = self.title(i, &self.order[k].x.path);
            row(ui, l, |ui, r, hot| {
                rows.push((id, r, grip(ui, l, id, &name)));
                ui.allocate_ui_with_layout(vec2(180.0, 32.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(180.0); ui.add(egui::Label::new(&name).truncate()) });
                let s = &mut self.order[k].x;
                let words = [t!("по возрастанию"), t!("по убыванию")];
                let b = combo(ui, l, words[s.down as usize], &t!("Порядок: {name}", name), 170.0);
                egui::Popup::menu(&b).show(|ui| for (n, t) in words.iter().enumerate() { if look::line(ui, l, look::Line { icon: [icons::ARROW_UP_NARROW_WIDE, icons::ARROW_DOWN_WIDE_NARROW][n], label: t, on: s.down as usize == n, ..Default::default() }).clicked() { s.down = n == 1; ui.close() } });
                if bin(ui, l, hot) { gone = Some(k) }
            });
        }
        moved(ui, &mut self.order, &rows);
        if let Some(k) = gone.take() { self.order.remove(k); }

        self.head(ui, l, i, Part::Group);
        rows.clear();
        for k in 0..self.groups.len() {
            let id = self.groups[k].id;
            let name = self.title(i, &self.groups[k].x);
            row(ui, l, |ui, r, hot| { rows.push((id, r, grip(ui, l, id, &name))); ui.add(egui::Label::new(&name).truncate()); if bin(ui, l, hot) { gone = Some(k) } });
        }
        moved(ui, &mut self.groups, &rows);
        if let Some(k) = gone.take() { self.groups.remove(k); }

        self.head(ui, l, i, Part::Colour);
        for k in 0..self.paints.len() {
            let id = self.paints[k].id;
            row(ui, l, |ui, r, hot| {
                if self.open == Some(id) {
                    self.tone(ui, l, k);
                    let mut c = self.paints[k].x.cond.clone();
                    self.condition(ui, l, i, id, &mut c);
                    self.paints[k].x.cond = c;
                } else {
                    let (p, j) = (&self.paints[k].x, self.sentence(l, i, &self.paints[k].x));
                    let e = ui.interact(r.with_max_x(r.right() - 40.0), Id::unique(("colour", id)), Sense::click());
                    swatch(ui, l, pos2(r.left() + 7.0, r.center().y), p);
                    let mut j = j;
                    j.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 62.0);
                    let g = ui.painter().layout_job(j);
                    ui.painter().galley(pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g.clone(), l.text);
                    look::focus(ui, &e, l);
                    let e = named(e, egui::Role::Button, g.text());
                    if e.on_hover_text(t!("Изменить")).clicked() { self.open = Some(id) }
                }
                if bin(ui, l, hot) { gone = Some(k) }
            });
        }
        if let Some(k) = gone.take() { self.paints.remove(k); }
    }
    /// The name of a section and «Добавить» with the menu of fields.
    fn head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, part: Part) {
        let (pic, name) = match part { Part::Filter => (icons::FUNNEL, t!("Отбор")), Part::Order => (icons::ARROW_DOWN_WIDE_NARROW, t!("Порядок")), Part::Group => (icons::TEXT_ALIGN_END, t!("Группировка")), Part::Colour => (icons::PALETTE, t!("Цвет")) };
        if part != Part::Filter { ui.add_space(8.0) }
        let mut hit = None;
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 36.0), Sense::hover());
            icon(ui, r.center(), pic, 16.0, l.muted);
            ui.label(RichText::new(name).font(bold(TEXT)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let e = add(ui, l, &format!("{name}: {}", t!("Добавить")));
                hit = self.pick(l, i, &e, part);
            });
        });
        let Some(a) = hit else { return };
        let id = self.id();
        match part {
            Part::Filter => self.filter.push(Line { id, x: fresh(i, &a) }),
            Part::Order => if !self.order.iter().any(|x| x.x.path == a.path) { self.order.push(Line { id, x: Sort { down: a.ty.date, path: a.path } }) },
            Part::Group => if !self.groups.iter().any(|x| x.x == a.path) { self.groups.push(Line { id, x: a.path }) },
            Part::Colour => { self.paints.push(Line { id, x: Paint { back: false, tone: 0, cond: fresh(i, &a) } }); self.open = Some(id) }
        }
    }
    fn at(&self, i: &Interp, path: &str) -> Option<Avail> { i.field_at(&self.s.fields, path) }
    fn title(&self, i: &Interp, path: &str) -> String { self.at(i, path).map_or_else(|| path.into(), |a| a.title) }
    /// The menu of fields under a button.
    fn pick(&mut self, l: &Look, i: &Interp, b: &egui::Response, part: Part) -> Option<Avail> {
        if b.clicked() { self.menu = Menu::default() }
        let fits = |a: &Avail| match part { Part::Filter | Part::Colour => !a.no[0], Part::Order => !a.no[1], Part::Group => a.groups() };
        let mut hit = None;
        egui::Popup::menu(b).id(b.id.with("fields")).width(280.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let (all, before) = match self.menu.way.last() { Some(a) => (i.fields_into(a), a.title.len() + 1), None => (self.s.fields.clone(), 0) };
            if all.len() > 8 { let e = look::field(ui, l, "setup-field", t!("Найти поле"), &mut self.menu.find); if b.clicked() { e.request_focus() } ui.add_space(4.0) }
            if let Some(a) = self.menu.way.last() { if look::line(ui, l, look::Line { icon: icons::ARROW_LEFT, label: &a.title.clone(), ..Default::default() }).on_hover_text(t!("Назад")).clicked() { self.menu.way.pop(); self.menu.find.clear() } ui.separator(); }
            let q = self.menu.find.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| for a in all.iter().filter(|a| fits(a) && a.title.to_lowercase().contains(&q)) {
                let name = a.title.get(before..).unwrap_or(&a.title);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let deep = a.into().is_some_and(|m| i.cfg.objects[m].kind.stored());
                    let wide = ui.available_width() - if deep { 32.0 } else { 0.0 };
                    let e = ui.allocate_ui(vec2(wide, 32.0), |ui| { ui.set_max_width(wide); look::line(ui, l, look::Line { icon: signs::of(i, a.path.rsplit('.').next().unwrap_or(""), name, &a.ty), label: name, ..Default::default() }) }).inner;
                    if e.clicked() { hit = Some(a.clone()); ui.close() }
                    if deep && icon_button(ui, l, icons::CHEVRON_RIGHT, &t!("Поля: {name}", name), false).clicked() { self.menu.way.push(a.clone()); self.menu.find.clear() }
                });
            });
        });
        hit
    }
    /// A field, a kind of comparison and a value of its type.
    fn condition(&mut self, ui: &mut Ui, l: &Look, i: &Interp, id: u64, c: &mut Cond) {
        let a = self.at(i, &c.path).unwrap_or(Avail { path: c.path.clone(), title: c.path.clone(), ty: Ty::default(), no: [false; 3] });
        let b = combo(ui, l, &a.title, t!("Поле"), 190.0);
        if let Some(a) = self.pick(l, i, &b, Part::Filter) { if a.path != c.path { *c = Cond { on: c.on, ..fresh(i, &a) }; self.cells.remove(&id); return } }
        let b = combo(ui, l, how_text(&c.how), t!("Вид сравнения"), 150.0);
        egui::Popup::menu(&b).width(200.0).show(|ui| for h in i.hows(&a.ty) { if look::line(ui, l, look::Line { label: how_text(h), on: c.how == h, ..Default::default() }).clicked() {
            // one value and several are kept in their own way
            if of_many(h) != of_many(&c.how) { let v = values(&c.value); c.value = if of_many(h) { many(if matches!(c.value, Value::Undefined) { vec![] } else { vec![c.value.clone()] }) } else { v.and_then(|v| v.first().cloned()).unwrap_or(Value::Undefined) }; self.cells.remove(&id); }
            c.how = h.into();
            if h == IN_SPAN && c.span.is_none() { c.span = Some(Span::of(Unit::Month, registr::value::now())) }
            if h != IN_SPAN { c.span = None }
            ui.close()
        } });
        if !needs_value(&c.how) { return }
        if c.how == IN_SPAN {
            let dates = self.dates.entry(id).or_insert_with(|| roll::dates_of(c.span));
            match period(ui, l, Id::unique(("setup period", id)), c.span, dates) { Some(Go::To(s)) => c.span = s, Some(Go::By(n)) => c.span = Some(c.span.map_or_else(|| Span::of(Unit::Month, registr::value::now()), |s| s.step(n))), None => return }
            *dates = roll::dates_of(c.span);
            return
        }
        if a.ty.boolean && a.ty.count() == 1 {
            let on = matches!(c.value, Value::Bool(true));
            let words = [t!("Да"), t!("Нет")];
            let b = combo(ui, l, words[!on as usize], t!("Значение"), 90.0);
            egui::Popup::menu(&b).show(|ui| for (n, t) in words.iter().enumerate() { if look::line(ui, l, look::Line { label: t, on: on == (n == 0), ..Default::default() }).clicked() { c.value = Value::Bool(n == 0); ui.close() } });
            return
        }
        self.value(ui, l, i, id, &a, c)
    }
    fn value(&mut self, ui: &mut Ui, l: &Look, i: &Interp, id: u64, a: &Avail, c: &mut Cond) {
        let f = Field { title: a.title.clone(), name: a.path.clone(), low: a.path.to_lowercase(), ty: a.ty.clone(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None };
        let list = if of_many(&c.how) { Some(values(&c.value).unwrap_or_default()) } else { None };
        let room = (ui.available_width() - 40.0).clamp(80.0, 220.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // in the middle of a row that is `HIGH`
            ui.add_space(4.0);
            if let Some(all) = &list { for (n, v) in all.iter().enumerate() {
                let t = registr::ui::show_field(i, v, &a.ty);
                if small(ui, l, &t, room) { let mut all = all.clone(); all.remove(n); c.value = many(all) }
            } }
            let now = if list.is_some() { Value::Undefined } else { c.value.clone() };
            let mut cell = self.cells.remove(&id).unwrap_or_else(|| registr::ui::cell(i, &now, &f));
            let typed = matches!(cell.edit, Edit::Text(_));
            let around = Around { hint: if typed && f.ty.date { t!("дд.мм.гггг") } else if list.is_some() { t!("Добавить") } else { t!("Значение") }, note: None, wish: &|| Wish { metas: f.ty.refs.clone(), folders: Folders::Both, ..Wish::default() }, first: &|_| None, far: false, stand: Stand::Line, icon: "", looks: "" };
            let at = Id::unique(("setup value", id));
            let did = ui.allocate_ui(vec2(room, 32.0), |ui| { ui.set_width(room); fields::editor(ui, l, i, at, &f, &mut cell, &around) }).inner;
            let blank = matches!(&cell.edit, Edit::Text(t) if t.trim().is_empty()) || matches!(cell.edit, Edit::Pick(None));
            let v = if blank { Some(Value::Undefined) } else if matches!(cell.edit, Edit::Lost(_)) { None } else { registr::ui::value(&cell.edit, &f) };
            match (list, v) {
                (None, Some(v)) => if did == Did::Changed { cell.bad = false; c.value = v },
                // a text is one more value when it is finished
                (Some(mut all), Some(v)) => if !blank && if typed { !ui.memory(|m| m.has_focus(at)) } else { did == Did::Changed } { if !all.iter().any(|x| x.eq(&v)) { all.push(v) } c.value = many(all); return },
                (_, None) => if did == Did::Changed && typed { cell.bad = true },
            }
            self.cells.insert(id, cell);
        });
    }
    /// The colour of a row that is being changed.
    fn tone(&mut self, ui: &mut Ui, l: &Look, k: usize) {
        let p = &mut self.paints[k].x;
        let (r, e) = ui.allocate_exact_size(vec2(38.0, 32.0), Sense::click());
        ui.painter().rect(r, 6.0, if e.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, if e.has_focus() { l.acc } else { l.line }), egui::StrokeKind::Inside);
        swatch(ui, l, pos2(r.left() + 13.0, r.center().y), p);
        icon(ui, pos2(r.right() - 10.0, r.center().y), icons::CHEVRON_DOWN, 13.0, l.muted);
        let e = named(e, egui::Role::ComboBox, t!("Цвет")).on_hover_text(t!("Цвет"));
        egui::Popup::menu(&e).width(200.0).show(|ui| for back in [false, true] {
            if back { ui.separator(); }
            for tone in 0..TONES.len() {
                let e = look::line(ui, l, look::Line { icon: " ", label: &toned(back, tone), on: (p.back, p.tone) == (back, tone), ..Default::default() });
                swatch(ui, l, pos2(e.rect.left() + 18.0, e.rect.center().y), &Paint { back, tone, cond: Cond::new("") });
                if e.clicked() { (p.back, p.tone) = (back, tone); ui.close() }
            }
        });
    }
    /// `Красный текст, когда Долг больше 0`.
    fn sentence(&self, l: &Look, i: &Interp, p: &Paint) -> egui::text::LayoutJob {
        let a = self.at(i, &p.cond.path);
        let ty = a.as_ref().map(|a| a.ty.clone()).unwrap_or_default();
        let mut j = egui::text::LayoutJob::default();
        let mut add = |t: &str, strong: bool| j.append(t, 0.0, egui::TextFormat { font_id: if strong { bold(TEXT) } else { sans(TEXT) }, color: l.text, ..Default::default() });
        add(&format!("{}, {} ", toned(p.back, p.tone), t!("когда")), false);
        add(&a.map_or_else(|| p.cond.path.clone(), |a| a.title), true);
        add(&format!(" {} ", how_text(&p.cond.how)), false);
        // the word for the comparison is there already
        let t = if !needs_value(&p.cond.how) { String::new() } else if matches!(p.cond.value, Value::Undefined) && p.cond.span.is_none() { "…".into() } else { Cond { how: if p.cond.how == IN_SPAN { IN_SPAN } else { SAME }.into(), ..p.cond.clone() }.text(i, &ty) };
        add(&t, true);
        j
    }
}
/// `Красный текст`, `Жёлтый фон`.
fn toned(back: bool, tone: usize) -> String { let c = registr::tr::tr(TONES[tone.min(TONES.len() - 1)]); if back { t!("{c} фон", c) } else { t!("{c} текст", c) } }
fn many(v: Vec<Value>) -> Value { Value::obj(Obj::Array(std::cell::RefCell::new(v))) }
fn fresh(i: &Interp, a: &Avail) -> Cond {
    let how = i.hows(&a.ty).first().copied().unwrap_or(SAME);
    Cond { how: how.into(), span: (how == IN_SPAN).then(|| Span::of(Unit::Month, registr::value::now())), value: if a.ty.boolean && a.ty.count() == 1 { Value::Bool(true) } else { Value::Undefined }, ..Cond::new(&a.path) }
}

// ---- controls
/// A line of a section under a rule; `hot`: the pointer or the focus is there.
fn row(ui: &mut Ui, l: &Look, f: impl FnOnce(&mut Ui, Rect, bool)) {
    let top = ui.cursor().min;
    let r = Rect::from_min_size(top, vec2(ui.available_width(), HIGH));
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.line));
    let hot = ui.rect_contains_pointer(r);
    let e = ui.allocate_ui_with_layout(r.size(), Layout::left_to_right(Align::Center), |ui| { ui.set_min_size(r.size()); f(ui, r, hot) });
    // several values make it higher
    ui.add_space((r.bottom() - e.response.rect.bottom()).max(0.0));
}
fn switch(ui: &mut Ui, l: &Look, id: u64, on: &mut bool) {
    let (b, _) = ui.allocate_exact_size(vec2(36.0, 32.0), Sense::hover());
    let e = ui.interact(b, Id::unique(("setup switch", id)), Sense::click());
    if e.clicked() { *on = !*on }
    let k = ui.ctx().animate_bool_with_time(e.id, *on, 0.12);
    let b = Rect::from_center_size(b.center(), vec2(36.0, 20.0));
    ui.painter().rect_filled(b, 10.0, l.ctl.lerp_to_gamma(l.main, k));
    ui.painter().circle_filled(pos2(b.left() + 10.0 + 16.0 * k, b.center().y), 8.0, Color32::WHITE);
    if e.has_focus() { ui.painter().rect_stroke(b.expand(3.0), 13.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
    let y = *on;
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, y, t!("Использовать")));
    e.on_hover_text(if y { t!("Отбор включён") } else { t!("Отбор выключен") });
}
/// A field with a list under it, as wide as its words.
fn combo(ui: &mut Ui, l: &Look, t: &str, name: &str, most: f32) -> egui::Response {
    let g = { let mut j = egui::text::LayoutJob::single_section(t.into(), egui::TextFormat { font_id: sans(TEXT), color: l.text, ..Default::default() }); j.wrap = egui::text::TextWrapping::truncate_at_width(most - 40.0); ui.painter().layout_job(j) };
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if e.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
    ui.painter().hline(r.x_range().shrink(5.0), r.bottom() - 0.5, Stroke::new(1.0, l.ctl));
    ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, l.text);
    icon(ui, pos2(r.right() - 15.0, r.center().y), icons::CHEVRON_DOWN, 14.0, l.text);
    look::focus(ui, &e, l);
    let (n, t) = (name.to_string(), t.to_string());
    e.widget_info(move || { let mut w = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n); w.current_text_value = Some(t.clone()); w });
    e
}
/// A chosen value of several; true: it is taken away.
fn small(ui: &mut Ui, l: &Look, t: &str, most: f32) -> bool {
    let t = if t.trim().is_empty() { t!("пусто") } else { t };
    let (r, e) = ui.allocate_exact_size(vec2(most, 28.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, l.sel);
    text(ui, pos2(r.left() + 10.0, r.center().y), t, sans(TEXT), l.text, most - 36.0);
    icon(ui, pos2(r.right() - 14.0, r.center().y), icons::X, 13.0, if e.hovered() || e.has_focus() { l.text } else { l.muted });
    look::focus(ui, &e, l);
    named(e, egui::Role::Button, &t!("Убрать: {t}", t)).on_hover_text(t!("Убрать")).clicked()
}
fn add(ui: &mut Ui, l: &Look, name: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t!("Добавить").into(), bold(TEXT), l.acc);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 32.0), Sense::click());
    if e.hovered() || e.has_focus() { ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), 6.0, l.hover); }
    icon(ui, pos2(r.left() + 6.0, r.center().y), icons::PLUS, 15.0, l.acc);
    ui.painter().galley(pos2(r.right() - g.size().x, r.center().y - g.size().y / 2.0), g, l.acc);
    named(e, egui::Role::Button, name)
}
fn words(ui: &mut Ui, l: &Look, t: &str, tip: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.acc);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x, 32.0), Sense::click());
    if e.hovered() || e.has_focus() { ui.painter().hline(r.x_range(), r.center().y + g.size().y / 2.0, Stroke::new(1.0, l.acc)); }
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, l.acc);
    named(e, egui::Role::Button, t).on_hover_text(tip)
}
/// Takes the row away; it is seen when the row is looked at or the keys have come to it.
fn bin(ui: &mut Ui, l: &Look, hot: bool) -> bool {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let next = ui.next_auto_id();
        if !hot && !ui.memory(|m| m.has_focus(next)) { ui.set_opacity(0.0) }
        icon_button(ui, l, icons::TRASH_2, t!("Удалить строку"), false).clicked()
    }).inner
}
/// Six dots a row is moved by: with the mouse, or with the arrows when the keys are here.
fn grip(ui: &mut Ui, l: &Look, id: u64, name: &str) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 32.0), Sense::hover());
    let e = ui.interact(r, Id::unique(("setup grip", id)), Sense::click_and_drag());
    icon(ui, r.center(), icons::GRIP_VERTICAL, 16.0, if e.hovered() || e.dragged() || e.has_focus() { l.text } else { l.ctl });
    if e.has_focus() { ui.painter().rect_stroke(r, 4.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); ui.memory_mut(|m| m.set_focus_lock_filter(e.id, egui::EventFilter { vertical_arrows: true, ..Default::default() })) }
    let e = named(e, egui::Role::Button, &t!("Место: {name}", name)).on_hover_cursor(egui::CursorIcon::Grab);
    if e.dragged() { e } else { e.on_hover_text(t!("Перетащите или нажмите ↑ ↓")) }
}
/// Puts a row that is dragged or moved with the arrows to its new place.
fn moved<T>(ui: &Ui, all: &mut Vec<Line<T>>, rows: &[(u64, Rect, egui::Response)]) {
    for (id, _, e) in rows {
        let Some(k) = all.iter().position(|x| x.id == *id) else { continue };
        let mut to = k;
        if e.dragged() { if let Some(p) = e.interact_pointer_pos() { to = rows.iter().rposition(|r| p.y >= r.1.top()).unwrap_or(0) } }
        if e.has_focus() { ui.input_mut(|i| for m in [Modifiers::NONE, Modifiers::ALT, Modifiers::COMMAND] { if i.consume_key(m, Key::ArrowUp) { to = to.saturating_sub(1) } if i.consume_key(m, Key::ArrowDown) { to += 1 } }) }
        let to = to.min(all.len() - 1);
        if to != k { let x = all.remove(k); all.insert(to, x); return }
    }
}

// ---- colours of rows
/// A shade for this look of the window.
fn shade(l: &Look, p: &Paint) -> Color32 {
    if p.back { [l.gone, l.stop, l.come, l.bg.lerp_to_gamma(l.code[0], 0.16), l.bg.lerp_to_gamma(l.ctl, 0.22)][p.tone.min(4)] } else { [l.err, l.warn, l.code[2], l.code[0], l.muted][p.tone.min(4)] }
}
fn swatch(ui: &Ui, l: &Look, at: egui::Pos2, p: &Paint) { ui.painter().rect(Rect::from_center_size(at, vec2(14.0, 14.0)), 4.0, shade(l, p), if p.back { Stroke::new(1.0, l.ctl) } else { Stroke::NONE }, egui::StrokeKind::Inside); }
/// The ground and the ink of a row by the numbers of the colours it has; the last one is on top.
pub fn worn(l: &Look, all: &[Paint], has: &[usize]) -> (Option<Color32>, Option<Color32>) {
    let of = |back: bool| has.iter().filter_map(|k| all.get(*k)).rfind(|p| p.back == back).map(|p| shade(l, p));
    (of(true), of(false))
}

// ---- groups among rows
/// The groups of a list and which of them are folded; without groups lines are rows.
#[derive(Default)]
pub struct Folds { heads: Option<Rc<Heads>>, shut: HashSet<u64>, view: View }
impl Folds {
    /// The groups as they are now.
    pub fn set(&mut self, h: Option<Rc<Heads>>) {
        if match (&h, &self.heads) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } { return }
        if h.is_none() { self.shut.clear() }
        self.heads = h;
        self.again()
    }
    fn again(&mut self) { self.view = self.heads.as_ref().map(|h| View::new(h, &self.shut)).unwrap_or_default() }
    pub fn on(&self) -> bool { self.heads.is_some() }
    /// How many lines are seen for `n` rows.
    pub fn len(&self, n: usize) -> usize { if self.on() { self.view.len() } else { n } }
    pub fn at(&self, line: usize) -> Option<Row> { if self.on() { self.view.at(line) } else { Some(Row::Data(line)) } }
    /// The line of a row; a group that hides it is opened.
    pub fn place(&mut self, row: usize) -> usize {
        let Some(h) = self.heads.clone() else { return row };
        if let Some(n) = self.view.place(row) { return n }
        for x in h.over(row) { self.shut.remove(&x.key); }
        self.again();
        self.view.place(row).unwrap_or(0)
    }
    /// The row `by` rows further.
    pub fn step(&self, row: usize, by: isize, n: usize) -> usize { if self.on() { self.view.step(row, by) } else { (row as isize).saturating_add(by).clamp(0, n as isize - 1) as usize } }
    /// The key of the heading at a line.
    pub fn turn(&mut self, key: u64) { if !self.shut.remove(&key) { self.shut.insert(key); } self.again() }
    /// Draws a heading; its key, when it was pressed.
    pub fn draw(&self, ui: &mut Ui, l: &Look, r: Rect, k: usize) -> Option<u64> {
        let h = self.heads.as_ref()?.all.get(k)?;
        let e = ui.interact(r, Id::unique(("group", h.key)), Sense::click());
        ui.painter().rect_filled(r, 0.0, if e.hovered() { l.hover } else { l.side });
        look::rule(ui, r, l);
        let shut = self.shut.contains(&h.key);
        // a wide table is moved aside, the words stay
        let left = r.left().max(ui.clip_rect().left()) + 12.0 + h.level as f32 * 20.0;
        icon(ui, pos2(left + 8.0, r.center().y), if shut { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, 15.0, if e.hovered() { l.acc } else { l.muted });
        let a = text(ui, pos2(left + 24.0, r.center().y), &format!("{}: ", h.label), sans(TEXT), l.muted, 220.0);
        let b = text(ui, pos2(left + 24.0 + a, r.center().y), &h.text, bold(TEXT), l.text, (r.right() - left - a - 120.0).max(60.0));
        text(ui, pos2(left + 34.0 + a + b, r.center().y), &super::many(h.count), sans(SMALL), l.muted, 80.0);
        if e.has_focus() { ui.painter().rect_stroke(r, 4.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
        let name = format!("{}: {}, {}", h.label, h.text, h.count);
        e.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, true, !shut, &name));
        e.on_hover_text(if shut { t!("Развернуть") } else { t!("Свернуть") }).clicked().then_some(h.key)
    }
}
/// Said when there are too many groups to show.
pub fn crowd(ui: &mut Ui, l: &Look) { caption(ui, l, &t!("Групп больше {n}: строки идут по порядку без заголовков", n = super::many(registr::feed::MOST))); ui.add_space(4.0) }
