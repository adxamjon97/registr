//! A form of the configuration on the screen: elements of `Form.xml` in the look of the program.
use crate::icons;
use crate::look::{self, Look, ROW, SMALL, TEXT, bold, caption, icon_button, link, main_button, plain_button, sans, text};
use crate::sheets;
use crate::work::{PAUSE, editor};
use eframe::egui::{self, Align, Frame, Id, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::form::{Item, TitleAt, What, form};
use registr::interp::Interp;
use registr::meta::Field;
use registr::objects::Obj;
use registr::ui::{self, Cell, Choice, Edit};
use registr::value::Value;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// What the person did; it runs after the drawing, because a module may change the form.
enum Act { Press(usize), Command(&'static str), Enter(usize, Option<usize>, Value), Stand(usize, usize), Open(usize, Option<usize>), Add(usize), Drop(usize), Page(usize, usize), Start(usize), Chosen(usize), Detail(usize, usize, usize) }
pub struct Managed {
    pub f: Rc<Obj>,
    /// What is typed and not accepted yet.
    typed: HashMap<(usize, Option<usize>), Cell>,
    choices: HashMap<usize, Vec<Choice>>,
    pub error: Option<(String, Vec<String>)>,
    /// A command that met the change of another, and the object whose uses are asked for: the window takes them.
    pub clash: Option<(registr::clash::Clash, &'static str)>, pub uses: Option<crate::order::Obj>,
    acts: Vec<Act>, items: Vec<Item>, find: String, reveal: bool,
    /// Elements some message is about, by row, and its text.
    marked: HashMap<(usize, Option<usize>), String>,
    /// The text the list was asked for, what is being typed and since when.
    sought: (String, Option<(String, Instant)>),
}
const LINE: f32 = 36.0;
/// The widest a field gets when nobody asked for more.
const FIELD: f32 = 420.0;

impl Managed {
    pub fn new(f: Rc<Obj>) -> Managed { Managed { f, typed: HashMap::new(), marked: HashMap::new(), sought: Default::default(), choices: HashMap::new(), error: None, acts: vec![], clash: None, uses: None, items: vec![], find: String::new(), reveal: false } }
    pub fn dirty(&self) -> bool { form(&self.f).dirty.get() || !self.typed.is_empty() }
    /// Keeps what a call said: an error, messages, or nothing.
    pub fn say<T>(&mut self, i: &Interp, r: Result<T, registr::interp::Exc>) -> Option<T> {
        let m: Vec<String> = i.messages.borrow_mut().drain(..).collect();
        for x in i.marks.borrow_mut().drain(..) { if let Some(at) = i.marked(&self.f, &x) { self.marked.entry(at).or_insert(x.text); } }
        match r {
            Ok(v) => { if !m.is_empty() { self.error = Some(("Сообщения".into(), m)) } Some(v) }
            Err(x) => { self.error = Some(("Ошибка".into(), m.into_iter().chain([x.to_string()]).collect())); None }
        }
    }
    /// The list a person moves in with the arrows.
    fn list(&self, i: &Interp) -> Option<usize> { (1..self.items.len()).find(|k| self.items[*k].what == What::Table && !self.items[*k].gone && i.is_list(&self.f, *k)) }
    pub fn is_list(&self, i: &Interp) -> bool { self.list(i).is_some() }
    pub fn step(&mut self, i: &Interp, by: isize) {
        let Some(t) = self.list(i) else { return };
        let n = i.count_rows(&self.f, t).unwrap_or(0);
        if n == 0 { return }
        let at = form(&self.f).items.borrow()[t].row.map_or(0, |r| (r as isize + by).clamp(0, n as isize - 1) as usize);
        self.reveal = true;
        self.acts.push(Act::Stand(t, at));
    }
    pub fn enter(&mut self, i: &Interp) { if let Some(t) = self.list(i) { self.acts.push(Act::Open(t, None)) } }
    pub fn insert(&mut self) { if let Some(t) = (1..self.items.len()).find(|k| self.items[*k].what == What::Table && !self.items[*k].gone) { self.acts.push(Act::Add(t)) } }
    pub fn refresh(&mut self, i: &Interp) { self.choices.clear(); i.refresh_lists() }
    pub fn main(&mut self, i: &Interp) { if let Some(c) = i.standard(&self.f).first() { self.acts.push(Act::Command(c.0)) } }
    /// Marks the row of a list for deletion, or takes the mark off.
    pub fn mark(&mut self, i: &Interp) { if let Some(t) = self.list(i) { self.acts.push(Act::Drop(t)) } }
    /// Writes the form for the window; what stands in the way is on it, or in `clash`.
    pub fn write_now(&mut self, i: &Interp) -> bool {
        let r = i.write_form(&self.f.clone(), None);
        if r.is_err() && self.clashed(i, "Write") { return false }
        self.say(i, r) == Some(true)
    }
    /// Whether a refused command met the change of another.
    fn clashed(&mut self, i: &Interp, command: &'static str) -> bool {
        let Ok(v) = i.main_value(&self.f) else { return false };
        match i.clash(&v) { Ok(Some(c)) => { i.messages.borrow_mut().clear(); i.marks.borrow_mut().clear(); self.clash = Some((c, command)); true } _ => false }
    }
    /// Takes both changes and does the command again.
    pub fn merged(&mut self, i: &Interp, c: &registr::clash::Clash, theirs: &[bool], command: &'static str) {
        if let Ok(v) = i.main_value(&self.f) { i.settle(&v, c, theirs) }
        form(&self.f).dirty.set(true);
        self.choices.clear();
        self.acts.push(Act::Command(command));
    }
    pub fn name(&self, i: &Interp) -> String { i.main_value(&self.f).and_then(|v| i.get(&v, "ссылка")).and_then(|v| i.text(&v)).unwrap_or_default() }
    pub fn write(&mut self) { self.acts.push(Act::Command("Write")) }

    /// Runs what the person asked for.
    pub fn run(&mut self, i: &Interp) {
        // a button takes what is typed in a field with it
        if self.acts.iter().any(|a| matches!(a, Act::Press(_) | Act::Command(_) | Act::Add(_) | Act::Drop(_))) && !self.settle(i) { self.acts.clear(); return }
        for a in std::mem::take(&mut self.acts) {
            let f = self.f.clone();
            if !matches!(a, Act::Stand(..) | Act::Chosen(_)) { self.error = None }
            // what a message said is about what was there before
            match &a { Act::Enter(k, row, _) => { self.marked.remove(&(*k, *row)); } Act::Press(_) | Act::Command(_) | Act::Add(_) | Act::Drop(_) => self.marked.clear(), _ => {} }
            let r = match a {
                Act::Press(k) => i.press(&f, k),
                Act::Command(c) => { let r = i.command(&f, &format!("Form.StandardCommand.{c}")); if r.is_err() && self.clashed(i, c) { break } r }
                Act::Enter(k, row, v) => i.enter(&f, k, row, v),
                Act::Stand(t, r) => i.stand(&f, t, Some(r)),
                Act::Open(t, c) => i.choose_row(&f, t, c),
                Act::Add(t) => i.add_row(&f, t, false).map(|_| ()),
                Act::Drop(t) => i.drop_row(&f, t),
                Act::Page(p, k) => i.turn_page(&f, p, k),
                Act::Start(k) => i.start_choice(&f, k),
                Act::Chosen(k) => i.fire(&f, k, "onactivate", vec![]).map(|_| ()),
                Act::Detail(k, r, c) => i.open_detail(&f, k, r, c),
            };
            self.choices.clear();
            if self.say(i, r).is_none() { break }
        }
        self.acts.clear();
    }
    /// Accepts all that was typed; false: something does not read as its type.
    pub fn settle(&mut self, i: &Interp) -> bool {
        let mut bad = vec![];
        for k in self.typed.keys().cloned().collect::<Vec<_>>() { if let Some(x) = self.accept(i, k) { bad.push(x) } }
        if !bad.is_empty() { self.error = Some(("Проверьте поля".into(), bad)); return false }
        true
    }
    fn accept(&mut self, i: &Interp, k: (usize, Option<usize>)) -> Option<String> {
        let c = self.typed.get_mut(&k)?;
        let (x, _) = i.path_field(&self.f, &self.items.get(k.0)?.path)?;
        let Some(v) = ui::value(&c.edit, &x) else { c.bad = true; return Some(format!("{}«{}»: {}", k.1.map_or(String::new(), |r| format!("Строка {}, ", r + 1)), i.title_of(&self.f, k.0), ui::hint(&x))) };
        self.typed.remove(&k);
        self.marked.remove(&k);
        let f = self.f.clone();
        let r = i.enter(&f, k.0, k.1, v);
        self.choices.clear();
        self.say(i, r);
        None
    }

    fn shown(&self, k: usize) -> bool { let i = &self.items[k]; i.visible && !i.gone }
    fn kids(&self, k: usize) -> Vec<usize> { self.items[k].kids.iter().copied().filter(|k| self.shown(*k) && !(matches!(self.items[*k].what, What::Group | What::Bar | What::Buttons | What::Popup) && self.kids(*k).is_empty())).collect() }

    /// `root`: the list of a section, there is nothing to go back to. True: the person wants to leave.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, root: bool) -> bool {
        self.items = form(&self.f).items.borrow().clone();
        let mut back = false;
        let bar = self.items[0].bar;
        let auto = bar.is_none_or(|b| self.items[b].autofill) && self.items[0].autofill;
        let std = if auto { i.standard(&self.f) } else { vec![] };
        let kept = i.main_value(&self.f).ok().and_then(|v| if let Value::Obj(o) = &v { if let Obj::Data(d) = &**o { (i.cfg.objects[d.meta].kind.stored() && !d.is_new.get()).then(|| (d.meta, d.id.get())) } else { None } } else { None });
        let doc = i.main_value(&self.f).ok().and_then(|v| if let Value::Obj(o) = &v { if let Obj::Data(d) = &**o { (i.cfg.objects[d.meta].kind == registr::meta::Kind::Document && !d.is_new.get()).then(|| matches!(i.get(&v, "проведен"), Ok(Value::Bool(true)))) } else { None } } else { None });
        ui.horizontal(|ui| {
            if !root { back = icon_button(ui, l, icons::ARROW_LEFT, "Назад Esc", false).clicked() }
            let right = std.iter().enumerate().map(|(n, s)| if n > 0 && s.0 == "Write" { 40.0 } else { ui.painter().layout_no_wrap(s.1.into(), bold(TEXT), l.text).size().x + if n == 0 { 56.0 } else { 36.0 } }).sum::<f32>();
            ui.allocate_ui_with_layout(vec2((ui.available_width() - right - if doc.is_some() { 40.0 } else { 0.0 } - if kept.is_some() { 40.0 } else { 0.0 } - if self.dirty() && !root { 80.0 } else { 16.0 }).max(120.0), 32.0), Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(i.form_title(&self.f)).font(bold(20.0))).truncate()));
            if let Some(p) = doc { let (r, h) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover()); look::icon(ui, r.center(), if p { icons::CIRCLE_CHECK } else { icons::CIRCLE_DASHED }, 18.0, if p { l.acc } else { l.muted }); h.on_hover_text(if p { "Проведён" } else { "Записан, не проведён" }); }
            if self.dirty() && !root { caption(ui, l, "изменён") }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| for (n, (c, t)) in std.iter().enumerate() {
                let r = if n == 0 { main_button(ui, l, if matches!(*c, "Create") { icons::PLUS } else { icons::CHECK }, t, if *c == "Create" { "Ins" } else { "Ctrl+Enter" }) } else if *c == "Write" { icon_button(ui, l, icons::SAVE, "Записать Ctrl+S", false) } else { plain_button(ui, l, "", t, "") };
                if r.clicked() { self.acts.push(Act::Command(c)) }
                if n + 1 == std.len() { if let Some(x) = kept { if icon_button(ui, l, icons::LINK, "Где используется", false).clicked() { self.uses = Some(x) } } }
            });
        });
        ui.add_space(8.0);
        if let Some((t, m)) = self.error.clone() {
            let c = if t == "Сообщения" { l.ctl } else { l.err };
            Frame::NONE.stroke(Stroke::new(1.0, c)).corner_radius(6.0).inner_margin(Margin { left: 12, right: 4, top: 4, bottom: 8 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| { ui.label(RichText::new(&t).font(bold(TEXT)).color(if c == l.err { l.err } else { l.text })); ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::X, "Закрыть сообщение", false).clicked() { self.error = None }); });
                ScrollArea::vertical().id_salt("error").max_height(160.0).show(ui, |ui| ui.add(egui::Label::new(m.join("\n")).selectable(true)));
            });
            ui.add_space(8.0);
        }
        if let Some(b) = bar { if !self.kids(b).is_empty() { self.item(ui, l, i, b); ui.add_space(8.0) } }
        ScrollArea::vertical().id_salt(("form", &form(&self.f).id)).auto_shrink(false).show(ui, |ui| {
            let bottom = ui.clip_rect().bottom();
            self.group(ui, l, i, 0, bottom);
            ui.add_space(8.0);
        });
        self.reveal = false;
        back
    }
    /// How wide an element wants to be: a fixed width, or `None` to share what is left.
    fn width(&self, ui: &Ui, l: &Look, i: &Interp, k: usize) -> Option<f32> {
        let x = &self.items[k];
        let long = |t: &str| ui.painter().layout_no_wrap(t.into(), bold(TEXT), l.text).size().x;
        match x.what {
            What::Button => Some(long(&i.title_of(&self.f, k)) + 40.0),
            What::Text if x.stretch != Some(true) => Some((long(&x.title) + 4.0).min(420.0)),
            What::Picture => Some(if x.link { long(&x.name) + 40.0 } else { 0.0 }),
            What::Check => Some(long(&i.title_of(&self.f, k)).max(60.0) + 40.0),
            What::Bar | What::Buttons | What::Popup => Some(self.kids(k).iter().filter_map(|k| self.width(ui, l, i, *k)).map(|w| w + 8.0).sum::<f32>().max(8.0)),
            What::Input | What::Label if x.stretch != Some(true) && x.width > 0.0 => Some((x.width * 9.0 + 20.0).clamp(80.0, 600.0).max(ui.painter().layout_no_wrap(i.title_of(&self.f, k), sans(SMALL), l.muted).size().x)),
            _ => None,
        }
    }
    fn group(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let kids = self.kids(k);
        if self.items[k].down || kids.len() < 2 {
            let last = kids.len();
            for (n, x) in kids.into_iter().enumerate() {
                if n > 0 { ui.add_space(10.0) }
                // a list at the end takes the rest of the window
                self.element(ui, l, i, x, if n + 1 == last { bottom } else { 0.0 });
            }
            return
        }
        let all = ui.available_width();
        let gap = 16.0;
        let w: Vec<Option<f32>> = kids.iter().map(|x| self.width(ui, l, i, *x)).collect();
        let fixed: f32 = w.iter().flatten().sum::<f32>() + gap * (kids.len() - 1) as f32;
        let free = w.iter().filter(|w| w.is_none()).count();
        let one = if free > 0 { (all - fixed) / free as f32 } else { 0.0 };
        // narrow: elements go on the next line
        let small = free > 0 && one < 130.0 || fixed > all;
        if small {
            let per = (((all + gap) / (180.0 + gap)) as usize).clamp(1, kids.len());
            for r in kids.chunks(per) {
                let w = (all - gap * (per - 1) as f32) / per as f32;
                ui.horizontal_top(|ui| { ui.spacing_mut().item_spacing.x = gap; for x in r { ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| { ui.set_width(w); self.element(ui, l, i, *x, 0.0) }); } });
                ui.add_space(10.0);
            }
            return
        }
        let fields = kids.iter().any(|x| self.tall(i, *x));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (x, w) in kids.iter().zip(&w) {
                let w = w.unwrap_or(one);
                ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // a button stands on the line of the fields beside it, not of their captions
                    if fields && !self.tall(i, *x) && !matches!(self.items[*x].what, What::Group | What::Pages | What::Table | What::Page) { ui.add_space(18.0) }
                    self.element(ui, l, i, *x, bottom)
                });
            }
        });
    }
    /// Has a caption above it.
    fn tall(&self, i: &Interp, k: usize) -> bool { let x = &self.items[k]; matches!(x.what, What::Input | What::Label | What::Radio) && x.title_at != TitleAt::None && !i.title_of(&self.f, k).is_empty() }
    fn element(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let x = &self.items[k];
        match x.what {
            What::Group | What::Page | What::Columns => {
                if x.what == What::Group && x.show_title && !x.title.is_empty() { let t = x.title.clone(); if x.link { if ui.add(egui::Label::new(RichText::new(t).font(bold(TEXT)).color(l.acc)).sense(Sense::click())).clicked() { self.acts.push(Act::Press(k)) } } else { ui.label(RichText::new(t).font(bold(TEXT))); } ui.add_space(6.0) }
                self.group(ui, l, i, k, bottom)
            }
            What::Pages => {
                let kids = self.kids(k);
                let Some(on) = x.row.filter(|r| kids.contains(r)).or(kids.first().copied()) else { return };
                if x.show_title && kids.len() > 1 || self.items[on].show_title && kids.len() > 1 && x.show_title {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for p in &kids {
                            let t = i.title_of(&self.f, *p);
                            let g = ui.painter().layout_no_wrap(if t.is_empty() { ui::label(&self.items[*p].name) } else { t }, bold(TEXT), if *p == on { l.text } else { l.muted });
                            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 32.0), Sense::click());
                            if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                            if *p == on { ui.painter().hline(r.x_range().shrink(10.0), r.bottom() - 1.0, Stroke::new(2.0, l.acc)); }
                            ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, l.text);
                            if resp.clicked() && *p != on { self.acts.push(Act::Page(k, *p)) }
                        }
                    });
                    ui.add_space(8.0);
                }
                self.group(ui, l, i, on, bottom)
            }
            What::Table => self.table(ui, l, i, k, bottom),
            What::Other if self.sheet(i, k).is_some() => self.paper(ui, l, i, k, bottom),
            _ => self.item(ui, l, i, k),
        }
    }
    fn item(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        let x = self.items[k].clone();
        match x.what {
            What::Bar | What::Buttons | What::Popup => { let kids = self.kids(k); ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(8.0, 6.0); for x in kids { self.item(ui, l, i, x) } }); }
            What::Button => {
                let t = i.title_of(&self.f, k);
                let r = ui.add_enabled_ui(x.enabled, |ui| if x.main { main_button(ui, l, icons::CHECK, &t, &x.tip) } else if x.link { ui.add(egui::Label::new(RichText::new(&t).color(l.acc)).sense(Sense::click())) } else { plain_button(ui, l, "", &t, &x.tip) }).inner;
                if r.clicked() { self.acts.push(Act::Press(k)) }
            }
            What::Text | What::Picture => {
                let t = if x.title.is_empty() && x.link { ui::label(&x.name) } else { x.title.clone() };
                if t.is_empty() { return }
                let r = ui.add(egui::Label::new(RichText::new(t).color(if x.link { l.acc } else { l.text })).wrap().sense(if x.link { Sense::click() } else { Sense::hover() }));
                if r.clicked() { self.acts.push(Act::Press(k)) }
            }
            What::Other => {
                let t = match x.tag.as_str() { "SpreadSheetDocumentField" | "ПолеТабличногоДокумента" => "Табличный документ", "HTMLDocumentField" | "ПолеHTMLДокумента" => "HTML-документ", "ChartField" => "Диаграмма", "PictureField" | "ПолеКартинки" => "Картинка", "TextDocumentField" | "ПолеТекстовогоДокумента" => "Текстовый документ", t => t };
                Frame::NONE.stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(12).show(ui, |ui| { ui.set_width(ui.available_width()); caption(ui, l, &format!("{t}: эта версия ещё не показывает такие поля")) });
            }
            _ => {
                let title = if x.title_at == TitleAt::None { String::new() } else { i.title_of(&self.f, k) };
                if x.what == What::Check { ui.horizontal(|ui| { ui.allocate_ui(vec2(18.0, 32.0), |ui| self.edit(ui, l, i, k, None)); ui.add(egui::Label::new(title).truncate()); }); return }
                if x.stretch != Some(true) && !x.multiline && ui.available_width() > FIELD { ui.set_max_width(FIELD) }
                if !title.is_empty() { let need = i.path_field(&self.f, &x.path).is_some_and(|f| f.0.required); caption(ui, l, &format!("{title}{}", if need { " *" } else { "" })); ui.add_space(2.0) }
                self.edit(ui, l, i, k, None)
            }
        }
    }
    /// The control of a field; `row`: in a table.
    fn edit(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, row: Option<usize>) {
        let x = self.items[k].clone();
        let Some((mut f, _)) = i.path_field(&self.f, &x.path) else { ui.add_sized([ui.available_width(), 32.0], egui::Label::new(RichText::new("—").color(l.muted))).on_hover_text("Нет таких данных в этой версии"); return };
        f.title = i.title_of(&self.f, k);
        let can = i.editable(&self.f, k);
        if x.what == What::Label || !can && x.what != What::Check {
            let t = i.show_text(&self.f, k, row);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), if x.link { Sense::click() } else { Sense::hover() });
            if x.what == What::Input && row.is_none() { ui.painter().rect_filled(r, 6.0, l.hover); }
            let c = if x.link { l.acc } else { l.text };
            let pad = if x.what == What::Label && row.is_none() { 0.0 } else { 10.0 };
            if f.ty.num.is_some() && row.is_some() { let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), c); ui.painter().galley(pos2(r.right() - pad - g.size().x, r.center().y - g.size().y / 2.0), g, c); } else { text(ui, pos2(r.left() + pad, r.center().y), &t, sans(TEXT), c, r.width() - pad); }
            if resp.on_hover_text(t).clicked() { self.acts.push(Act::Press(k)) }
            return
        }
        let v = i.show_value(&self.f, k, row).unwrap_or(Value::Undefined);
        let list = i.choice_list(&self.f, k);
        if !list.is_empty() {
            let at = list.iter().position(|c| c.0.eq(&v));
            if x.what == What::Radio { ui.horizontal_wrapped(|ui| for (n, c) in list.iter().enumerate() { if ui.radio(at == Some(n), &c.1).clicked() && at != Some(n) { self.acts.push(Act::Enter(k, row, c.0.clone())) } }); return }
            let shown = at.map_or_else(|| ui::show(i, &v), |n| list[n].1.clone());
            egui::ComboBox::from_id_salt((&form(&self.f).id, k, row)).width(ui.available_width()).truncate().selected_text(shown).show_ui(ui, |ui| for (n, c) in list.iter().enumerate() { if ui.selectable_label(at == Some(n), &c.1).clicked() { self.acts.push(Act::Enter(k, row, c.0.clone())) } });
            return
        }
        for m in &f.ty.refs { if !self.choices.contains_key(m) && f.ty.refs.len() < 20 { let c = ui::choices(i, *m).unwrap_or_default(); self.choices.insert(*m, c); } }
        let key = (k, row);
        let mut c = self.typed.get(&key).cloned().unwrap_or_else(|| ui::cell(i, &v, &f));
        let options: Vec<Choice> = f.ty.refs.iter().filter_map(|m| self.choices.get(m)).flatten().cloned().collect();
        let id = Id::unique((&form(&self.f).id, k, row));
        let picks = x.event("startchoice").is_some();
        let changed = ui.horizontal(|ui| {
            let w = ui.available_width() - if picks { 40.0 } else { 0.0 };
            let y = ui.allocate_ui(vec2(w, 32.0), |ui| {
                ui.set_width(w);
                if let (true, Edit::Text(s)) = (x.multiline || x.password, &mut c.edit) {
                    let e = if x.password { egui::TextEdit::singleline(s).password(true) } else { egui::TextEdit::multiline(s).desired_rows(x.height.clamp(3.0, 12.0) as usize) };
                    let r = ui.add(e.id(id).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
                    r.changed()
                } else { editor(ui, l, i, id, &f, &mut c, &options, "") }
            });
            if let Some(t) = self.marked.get(&key) {
                ui.painter().rect_stroke(y.response.rect, 6.0, Stroke::new(2.0, l.err), egui::StrokeKind::Inside);
                ui.interact(y.response.rect, id.with("marked"), Sense::hover()).on_hover_text(t);
            }
            let y = y.inner;
            if picks && icon_button(ui, l, icons::ELLIPSIS, "Выбрать", false).clicked() { self.acts.push(Act::Start(k)) }
            y
        }).inner;
        if matches!(c.edit, Edit::Text(_)) {
            if changed { self.typed.insert(key, c); }
            if self.typed.contains_key(&key) && !self.typed[&key].bad && !ui.memory(|m| m.has_focus(id)) { self.accept(i, key); }
        } else if changed { if let Some(v) = ui::value(&c.edit, &f) { self.acts.push(Act::Enter(k, row, v)) } }
    }
    fn sheet(&self, i: &Interp, k: usize) -> Option<Rc<Obj>> { match i.path_value(&self.f, &self.items[k].path) { Ok(Value::Obj(o)) if matches!(&*o, Obj::Sheet(_)) => Some(o), _ => None } }
    fn paper(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let Some(o) = self.sheet(i, k) else { return };
        let mut done = sheets::Done::default();
        let title = if self.items[k].title_at == TitleAt::None { String::new() } else { i.title_of(&self.f, k) };
        ui.horizontal(|ui| {
            caption(ui, l, &title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| sheets::buttons(ui, l, &|| Some(o.clone()), &i.form_title(&self.f), &mut done));
        });
        ui.add_space(4.0);
        sheets::view(ui, l, &o, Id::unique((&form(&self.f).id, k)), bottom, false, &mut done);
        if done.print { i.asks.borrow_mut().push(registr::form::Ask::Sheet { sheet: o.clone(), title: i.form_title(&self.f), print: true }) }
        if done.chosen { self.acts.push(Act::Chosen(k)) }
        if let Some((r, c)) = done.open { self.acts.push(Act::Detail(k, r, c)) }
        if let Some(t) = done.said { self.error = Some(("Сообщения".into(), vec![t])) }
    }
    fn columns(&self, k: usize) -> Vec<usize> { self.kids(k).into_iter().flat_map(|c| if matches!(self.items[c].what, What::Columns | What::Group) { self.columns(c) } else { vec![c] }).collect() }
    fn table(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let x = self.items[k].clone();
        let list = i.is_list(&self.f, k);
        if list && self.find.trim() != self.sought.0 && (!self.sought.0.is_empty() || i.list_cut(&self.f, k)) {
            let f = self.find.trim();
            if self.sought.1.as_ref().is_none_or(|x| x.0 != f) { self.sought.1 = Some((f.into(), Instant::now())) }
            if self.sought.1.as_ref().is_some_and(|x| x.1.elapsed() >= PAUSE) { i.find_in(&self.f, k, f); self.sought = (f.into(), None) } else { ui.ctx().request_repaint_after(PAUSE) }
        }
        let n = match i.count_rows(&self.f, k) { Ok(n) => n, Err(e) => { ui.label(RichText::new(format!("Список не прочитан: {e}")).color(l.err)); return } };
        let can = !list && i.editable(&self.f, k);
        if x.show_title && !x.title.is_empty() && !list { ui.label(RichText::new(&x.title).font(bold(TEXT))); ui.add_space(4.0) }
        if let Some(b) = x.bar { if !self.kids(b).is_empty() { self.item(ui, l, i, b); ui.add_space(6.0) } }
        if list && (n > 10 || !self.find.is_empty() || !self.sought.0.is_empty()) { let t = format!("find{k}"); ui.horizontal(|ui| { ui.set_max_width(320.0); look::field(ui, l, &t, "Найти в списке", &mut self.find) }); ui.add_space(6.0) }
        let cols = self.columns(k);
        if cols.is_empty() { return }
        let f: Vec<Option<Field>> = cols.iter().map(|c| i.path_field(&self.f, &self.items[*c].path).map(|f| f.0)).collect();
        // short things get a narrow column
        let part: Vec<f32> = f.iter().zip(&cols).map(|(f, c)| match f { _ if self.items[*c].width > 0.0 => (self.items[*c].width / 14.0).clamp(0.4, 4.0), Some(f) if f.low == "номерстроки" => 0.35, Some(f) if f.ty.boolean && f.ty.count() == 1 => 0.5, Some(f) if f.ty.num.is_some() || f.ty.date => 1.0, _ => 1.6 }).collect();
        let del = if can { 32.0 } else { 0.0 };
        let full = ui.available_width().max(cols.len() as f32 * 70.0 + del);
        let sum: f32 = part.iter().sum();
        let mut edge = vec![0.0];
        for p in &part { edge.push(edge.last().unwrap_or(&0.0) + (full - del) * p / sum) }
        let mut draw = |ui: &mut Ui| {
            ui.set_width(full);
            let (r, _) = ui.allocate_exact_size(vec2(full, ROW), Sense::hover());
            for (c, w) in cols.iter().enumerate().map(|(n, c)| (n, *c)).zip(edge.windows(2)) {
                let t = if self.items[c.1].title_at == TitleAt::None { String::new() } else if f[c.0].as_ref().is_some_and(|f| f.low == "номерстроки") { "№".into() } else { i.title_of(&self.f, c.1) };
                let right = f[c.0].as_ref().is_some_and(|f| f.ty.num.is_some());
                let wide = w[1] - w[0] - 18.0;
                let g = ui.painter().layout_no_wrap(t.clone(), sans(SMALL), l.muted).size().x;
                text(ui, pos2(r.left() + if right && g < wide { w[1] - 10.0 - g } else { w[0] + 10.0 }, r.center().y), &t, sans(SMALL), l.muted, wide);
            }
            let find = if self.find.trim() == self.sought.0 { String::new() } else { self.find.trim().to_lowercase() };
            let rows: Vec<usize> = if list && !find.is_empty() { (0..n).filter(|r| cols.iter().any(|c| i.show_text(&self.f, *c, Some(*r)).to_lowercase().contains(&find))).collect() } else { (0..n).collect() };
            if rows.is_empty() { ui.add_space(8.0); caption(ui, l, if n > 0 || !self.find.trim().is_empty() { "Ничего не найдено" } else if list { "Пока ничего нет" } else { "Нет строк" }); ui.add_space(8.0) }
            let high = if can { 40.0 } else { LINE };
            let foot = if can { 40.0 } else { 0.0 } + if list && i.list_cut(&self.f, k) { 24.0 } else { 0.0 };
            let rest = bottom - ui.cursor().top() - foot - 8.0;
            let max = if rest > 200.0 { rest } else if x.height > 0.0 { x.height * high } else { 10.0 * high };
            let mut area = ScrollArea::vertical().id_salt(("rows", &form(&self.f).id, k)).max_height(max).auto_shrink([false, !list]);
            if self.reveal && list { if let Some(at) = x.row.and_then(|r| rows.iter().position(|x| *x == r)) { area = area.vertical_scroll_offset((at as f32 * high - max / 2.0).max(0.0)) } }
            area.show_rows(ui, high, rows.len(), |ui, seen| for r in rows[seen].iter().copied() {
                let (rect, resp) = ui.allocate_exact_size(vec2(full, high), if can { Sense::hover() } else { Sense::click() });
                let on = x.row == Some(r);
                if (on || resp.hovered()) && !can { ui.painter().rect_filled(rect, 0.0, if on { l.sel } else { l.hover }); }
                look::rule(ui, rect, l);
                for (c, w) in cols.iter().zip(edge.windows(2)) {
                    let cell = Rect::from_min_max(pos2(rect.left() + w[0], rect.top() + (high - 32.0) / 2.0), pos2(rect.left() + w[1] - if can { 8.0 } else { 0.0 }, rect.bottom()));
                    if list { let t = i.show_text(&self.f, *c, Some(r)); let num = f[cols.iter().position(|x| x == c).unwrap_or(0)].as_ref().is_some_and(|f| f.ty.num.is_some()); let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), l.text).size().x; let wide = cell.width() - 20.0; text(ui, pos2(if num && g < wide { cell.right() - 10.0 - g } else { cell.left() + 10.0 }, rect.center().y), &t, sans(TEXT), l.text, wide); continue }
                    ui.scope_builder(egui::UiBuilder::new().max_rect(cell).id_salt((k, r, *c)), |ui| self.edit(ui, l, i, *c, Some(r)));
                }
                if can {
                    let c = Rect::from_min_size(pos2(rect.right() - 32.0, rect.top() + 4.0), vec2(32.0, 32.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(c).id_salt(("del", k, r)), |ui| if icon_button(ui, l, icons::X, "Удалить строку", false).clicked() { self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Drop(k)) });
                    // the row of a field a person is in is the current one
                    if !on && cols.iter().any(|c| ui.memory(|m| m.has_focus(Id::unique((&form(&self.f).id, *c, Some(r)))))) { self.acts.push(Act::Stand(k, r)) }
                } else {
                    if resp.clicked() && !on { self.acts.push(Act::Stand(k, r)) }
                    if resp.double_clicked() { let at = resp.interact_pointer_pos().map(|p| p.x - rect.left()); self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Open(k, at.and_then(|a| cols.iter().zip(edge.windows(2)).find(|(_, w)| a >= w[0] && a < w[1]).map(|c| *c.0)))) }
                }
            });
            if list && i.list_cut(&self.f, k) { caption(ui, l, &format!("Показаны первые {} строк", registr::form::LIMIT)) }
        };
        if full > ui.available_width() + 1.0 { ScrollArea::horizontal().id_salt(("wide", k)).show(ui, |ui| draw(ui)); } else { draw(ui) }
        if can && x.autofill && link(ui, l, icons::PLUS, "Строка").on_hover_text("Ins").clicked() { self.acts.push(Act::Add(k)) }
    }
}
/// A question or a warning of a module over the window. `Some(value)`: the answer.
pub fn dialog(ctx: &egui::Context, l: &Look, title: &str, message: &str, buttons: &[(Value, String)]) -> Option<Value> {
    let mut hit = None;
    let m = egui::Modal::new(Id::unique("ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
        ui.set_width(420.0);
        if !title.is_empty() { ui.label(RichText::new(title).font(bold(TEXT))); ui.add_space(8.0) }
        ui.label(RichText::new(message).size(15.0));
        ui.add_space(20.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| for (n, (v, t)) in buttons.iter().enumerate() {
            let r = if n == 0 { main_button(ui, l, icons::CHECK, t, "Enter") } else { plain_button(ui, l, "", t, "") };
            if n == 0 && ui.memory(|m| m.focused().is_none()) { r.request_focus() }
            if r.clicked() { hit = Some(v.clone()) }
        });
    });
    // Esc is the last answer, usually «Нет» or «Отмена»
    if hit.is_none() && m.should_close() { hit = buttons.last().map(|b| b.0.clone()) }
    hit
}
