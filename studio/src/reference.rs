//! The reference of the language beside the code: contents, search, cards. The mockup is `docs/spravochnik.html`, the texts are in `src/docs/ref.txt`.
//! Here is only what is seen; `app/book.rs` does what `Act` says.
pub mod find;
pub mod own;

use crate::bsl::{self, Method};
use crate::call::{self, BOOK};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon, icon_button, line, mono, sans, text};
use crate::project::Project;
use eframe::egui::{self, Color32, Context, Frame, Id, Key, Margin, Modifiers, Panel as Place, Rect, Response, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, text::LayoutJob, vec2};
use find::{Item, Spot};
use own::Told;
use registr::docs::refs::{self, Entry, Like, Three, What};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};

const WIDE: f32 = 412.0;
/// Text of a card and code in it.
const FINE: f32 = 13.0;
/// So many things are found at most.
const MOST: usize = 60;

/// The text of the reference in the language of the window.
pub fn say(t: &Three) -> &'static str { t[registr::tr::LANGS.iter().position(|l| l.0 == registr::tr::code()).unwrap_or(0)] }

/// A description for one line of a list: without marks of code and the last dot.
pub fn plain(t: &str) -> String { t.trim_end_matches('.').replace('`', "") }

/// What the panel sees of the configuration.
pub struct World<'a> { pub project: &'a Project, pub methods: &'a [Vec<Method>], /** The text of a module, typed or on the disk. */ pub text: &'a dyn Fn(usize) -> String }
/// A method of the configuration with what its remark says.
pub struct Own { pub file: usize, pub name: String, /** Empty for a method of a module that nobody calls from outside. */ pub module: String, pub func: bool, pub told: Told }
impl Own {
    /// Reads the remark of one method; the module is read now, not when the configuration opens.
    pub fn read(w: &World, file: usize, name: &str) -> Option<Self> {
        let low = name.to_lowercase();
        let text = (w.text)(file);
        let method = bsl::methods(&text).into_iter().find(|m| m.name.to_lowercase() == low)?;
        let told = own::told(&text.lines().collect::<Vec<_>>(), &method);
        let f = w.project.files.get(file)?;
        Some(Self { file, module: if f.common() { f.title.clone() } else { String::new() }, func: method.func, told, name: method.name })
    }
}

/// A call to be put into a module. `free`: there are parameters that may be left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Call { pub owner: String, pub name: String, pub new: bool, pub args: Vec<String>, pub free: bool }
/// What is left for the window to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { Insert { call: Call }, Example { code: String }, /** A question for the helper about this name. */ Ask { name: String }, Code { file: usize, name: String }, /** The panel is closed: the keyboard goes back. */ Closed }

#[derive(Clone, Default)]
enum Page { #[default] Contents, /** An entry and the member that is unfolded. */ Entry { n: usize, member: Option<usize> }, Own { card: Rc<Own> } }
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Fold { Group { n: usize }, Modules, Module { file: usize } }
/// A row of the contents.
enum Row<'a> { Title { text: &'static str }, Fold { fold: Fold, depth: usize, icon: &'static str, label: &'a str, count: usize }, Leaf { spot: Spot, icon: &'static str, label: &'a str } }

#[derive(Default)]
pub struct Panel {
    pub open: bool, /** The keyboard was in the panel at the end of the last frame. */ pub inside: bool, /** The helper is switched on: it may be asked. */ pub helped: bool, focus: bool,
    page: Page, back: Vec<(Page, String)>, unfolded: HashSet<Fold>,
    query: String, /** The query that `hits` are of. */ sought: Option<String>, hits: Vec<Spot>, /** The chosen row of what is seen. */ at: Option<usize>, /** It must come into sight. */ reach: bool, /** Another card is shown from its top. */ top: bool,
    /** Methods of common modules with their words. */ own: Vec<Item>, way: Option<Receiver<Vec<Item>>>, /** They were read. */ read: bool,
}

impl Panel {
    pub fn close(&mut self) { (self.open, self.inside) = (false, false) }
    /// Called before other keys of the window: true, the panel was closed.
    pub fn escape(&mut self, ctx: &Context) -> bool {
        let hit = self.open && self.inside && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if hit { self.close() }
        hit
    }
    pub fn show(&mut self) { (self.open, self.focus) = (true, true) }
    /// Another page; the one that is seen waits behind «back».
    fn turn(&mut self, page: Page) {
        let was = (std::mem::replace(&mut self.page, page), std::mem::take(&mut self.query));
        self.back.push(was);
        if self.back.len() > 50 { self.back.remove(0); }
        (self.at, self.top, self.focus) = (None, true, true);
    }
    fn step_back(&mut self) {
        let Some((page, query)) = self.back.pop() else { return };
        (self.page, self.query, self.at, self.top, self.focus) = (page, query, None, true, true);
    }
    pub fn contents(&mut self) { if !matches!(self.page, Page::Contents) || !self.query.is_empty() { self.turn(Page::Contents) } }
    pub fn seek(&mut self, query: &str) { self.turn(Page::Contents); self.query = query.into() }
    /// The contents with the methods of one module.
    pub fn module(&mut self, file: usize) { self.contents(); self.unfolded.extend([Fold::Modules, Fold::Module { file }]) }
    pub fn go(&mut self, spot: &Spot, w: &World) {
        let page = match spot {
            Spot::Entry { n, member } => Page::Entry { n: *n, member: *member },
            Spot::Own { file, name } => match Own::read(w, *file, name) { Some(card) => Page::Own { card: Rc::new(card) }, None => return },
        };
        self.turn(page);
        self.reach = true;
    }
    /// Numbers of modules are other ones after the configuration was read again.
    pub fn renew(&mut self) {
        if matches!(self.page, Page::Own { .. }) { (self.page, self.query) = Default::default() }
        self.back.retain(|(p, _)| !matches!(p, Page::Own { .. }));
        self.unfolded.retain(|f| !matches!(f, Fold::Module { .. }));
        (self.own, self.way, self.sought) = (vec![], None, None);
        self.stale();
    }
    /// Remarks of modules have changed: they are read again when the panel is seen.
    pub fn stale(&mut self) { self.read = false }

    /// Reads remarks of all common modules in another thread, when the panel is seen for the first time.
    fn learn(&mut self, ctx: &Context, project: &std::sync::Arc<Project>, w: &World, typed: impl FnOnce() -> std::collections::HashMap<usize, String>) {
        if let Some(own) = self.way.as_ref().and_then(|w| w.try_recv().ok()) { (self.own, self.way, self.sought) = (own, None, None) }
        if self.read || self.way.is_some() || w.methods.iter().all(Vec::is_empty) { return }
        self.read = true;
        let (tx, rx) = channel();
        self.way = Some(rx);
        let (project, typed, ctx) = (project.clone(), typed(), ctx.clone());
        std::thread::spawn(move || {
            let mut out = vec![];
            for (n, f) in project.files.iter().enumerate().filter(|(_, f)| f.common()) {
                let text = typed.get(&n).cloned().unwrap_or_else(|| crate::project::Text::read(&f.path).map(|t| t.text).unwrap_or_default());
                let lines: Vec<&str> = text.lines().collect();
                out.extend(bsl::methods(&text).iter().filter(|m| m.export).map(|m| Item::own(n, &f.title, &m.name, &own::told(&lines, m))));
            }
            let _ = tx.send(out);
            ctx.request_repaint();
        });
    }

    // ---- what is seen
    /// The whole panel at the right side of the window.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, project: &std::sync::Arc<Project>, w: &World, typed: impl FnOnce() -> std::collections::HashMap<usize, String>) -> Vec<Act> {
        let mut out = vec![];
        if !self.open { return out }
        self.learn(ui.ctx(), project, w, typed);
        if self.sought.as_ref() != Some(&self.query) { self.hits = find::find(&self.query, &self.own, MOST); self.sought = Some(self.query.clone()) }

        let most = (ui.available_width() - 260.0).clamp(300.0, 900.0);
        let panel = Place::right("reference").resizable(true).default_size(WIDE.min(most)).size_range(300.0..=most).show_separator_line(false).frame(Frame::NONE.fill(l.bg)).show(ui, |ui| self.body(ui, l, w, &mut out));
        let r = panel.response.rect;
        look::rule(ui, r, l);

        let ctx = ui.ctx();
        self.inside = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).is_some_and(|x| r.contains(x.rect.center()));
        if out.iter().any(|a| matches!(a, Act::Closed | Act::Code { .. })) { self.inside = false }
        if out.contains(&Act::Closed) { self.close() }
        out
    }
    fn body(&mut self, ui: &mut Ui, l: &Look, w: &World, out: &mut Vec<Act>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        text(ui, pos2(r.left() + 16.0, r.center().y), t!("Справочник языка"), bold(15.0), l.text, r.width() - 130.0);
        let mut side = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        side.spacing_mut().item_spacing.x = 4.0;
        if icon_button(&mut side, l, icons::X, t!("Закрыть Esc"), false).clicked() { out.push(Act::Closed) }
        if icon_button(&mut side, l, icons::LIST, t!("Содержание"), false).clicked() { self.contents() }
        let back = side.add_enabled_ui(!self.back.is_empty(), |ui| icon_button(ui, l, icons::ARROW_LEFT, t!("Назад Alt+←"), false).clicked()).inner;
        if back || self.inside && ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) { self.step_back() }

        let keys = Keys::take(ui, self.inside, self.query.is_empty());
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 8 }).show(ui, |ui| self.field(ui, l));

        if !self.query.trim().is_empty() { self.found(ui, l, w, &keys); return }
        match self.page.clone() {
            Page::Contents => self.list(ui, l, w, &keys),
            Page::Entry { n, member } => self.card(ui, l, n, member, &keys, out),
            Page::Own { card } => self.own_card(ui, l, &card, &keys, out),
        }
    }
    fn field(&mut self, ui: &mut Ui, l: &Look) {
        let edit = egui::TextEdit::singleline(&mut self.query).id(Id::unique("reference find")).hint_text(egui::RichText::new(t!("Имя или что делает: разделить строку")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin { left: 34, right: 10, top: 7, bottom: 7 });
        // a field of the mock-up has a darker edge than others
        let e = ui.scope(|ui| { ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, l.ctl); ui.add(edit) }).inner;
        icon(ui, pos2(e.rect.left() + 19.0, e.rect.center().y), icons::SEARCH, 16.0, l.muted);
        if e.changed() { self.at = Some(0); self.reach = true }
        if std::mem::take(&mut self.focus) {
            e.request_focus();
            // a word that came from the code gives way to what is typed
            let mut state = egui::TextEdit::load_state(ui.ctx(), e.id).unwrap_or_default();
            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.query.chars().count()));
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), e.id);
        }
    }

    fn found(&mut self, ui: &mut Ui, l: &Look, w: &World, keys: &Keys) {
        const HIGH: f32 = 44.0;
        let at = self.at.unwrap_or(0).min(self.hits.len().saturating_sub(1));
        let moved = keys.moved(at, self.hits.len());
        self.at = Some(moved.unwrap_or(at));
        self.reach |= moved.is_some();
        let mut go = keys.enter.then(|| self.hits.get(at).cloned()).flatten();

        Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 4 }).show(ui, |ui| {
            if self.hits.is_empty() {
                let said = if self.way.is_some() { t!("Читаю модули…") } else { t!("Ничего не найдено") };
                ui.horizontal(|ui| { ui.add_space(8.0); ui.label(egui::RichText::new(said).color(l.muted)) });
                return
            }
            ScrollArea::vertical().id_salt("reference found").auto_shrink(false).show(ui, |ui| for (k, spot) in self.hits.iter().enumerate() {
                let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
                let on = Some(k) == self.at;
                if on && self.reach { ui.scroll_to_rect(r, None) }
                if e.clicked() { go = Some(spot.clone()) }
                if !ui.is_rect_visible(r) { continue }
                if on || e.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }

                let name = find::name(spot, |f| w.project.files.get(f).map_or(String::new(), |f| f.title.clone()));
                let brief = match spot {
                    Spot::Entry { n, member } => { let e = BOOK[*n].1; say(member.map_or(&e.text, |m| &e.members[m].text)).to_string() }
                    Spot::Own { .. } => self.own.iter().find(|i| i.spot == *spot).map(|i| i.brief.clone()).filter(|b| !b.is_empty()).unwrap_or_else(|| t!("Метод этой конфигурации").into()),
                };
                icon(ui, pos2(r.left() + 16.0, r.center().y), sign(spot), 16.0, if on { l.acc } else { l.muted });
                text(ui, pos2(r.left() + 32.0, r.top() + 13.0), &name, sans(TEXT), l.text, r.width() - 40.0);
                text(ui, pos2(r.left() + 32.0, r.top() + 31.0), &plain(&brief), sans(SMALL), l.muted, r.width() - 40.0);
                look::focus(ui, &e, l);
                look::named(e, Role::Button, &name);
            });
        });
        self.reach = false;
        if let Some(spot) = go { self.go(&spot, w) }
    }

    /// The contents; only the rows that are seen are drawn.
    fn list(&mut self, ui: &mut Ui, l: &Look, w: &World, keys: &Keys) {
        let mut rows = vec![Row::Title { text: t!("Сам язык") }];
        let mut first = 0;
        for (n, g) in refs::ALL.iter().enumerate() {
            let fold = Fold::Group { n };
            rows.push(Row::Fold { fold, depth: 0, icon: picture(g.icon), label: say(&g.title), count: g.entries.len() });
            if self.unfolded.contains(&fold) { rows.extend(g.entries.iter().enumerate().map(|(k, e)| { let spot = Spot::Entry { n: first + k, member: None }; Row::Leaf { icon: sign(&spot), spot, label: e.ru } })) }
            first += g.entries.len();
        }
        let exports = |f: usize| w.methods.get(f).into_iter().flatten().filter(|m| m.export);
        let modules: Vec<_> = w.project.files.iter().enumerate().filter(|(_, f)| f.common()).map(|(f, x)| (f, x, exports(f).count())).filter(|x| x.2 > 0).collect();
        if !modules.is_empty() {
            rows.push(Row::Title { text: t!("Эта конфигурация") });
            rows.push(Row::Fold { fold: Fold::Modules, depth: 0, icon: icons::PACKAGE, label: t!("Методы общих модулей"), count: modules.iter().map(|x| x.2).sum() });
            if self.unfolded.contains(&Fold::Modules) {
                for (file, x, count) in modules {
                    let fold = Fold::Module { file };
                    rows.push(Row::Fold { fold, depth: 1, icon: icons::BRACES, label: &x.title, count });
                    if self.unfolded.contains(&fold) { rows.extend(exports(file).map(|m| Row::Leaf { spot: Spot::Own { file, name: m.name.clone() }, icon: icons::SQUARE_FUNCTION, label: &m.name })) }
                }
            }
        }

        // arrows walk over the rows, headings do not count
        let live = |k: usize| !matches!(rows[k], Row::Title { .. });
        let at = self.at.filter(|k| *k < rows.len());
        let mut goal = match at { Some(at) => keys.moved(at, rows.len()), None => (keys.down || keys.enter).then_some(1) };
        if let Some(k) = goal.filter(|k| !live(*k)) { goal = Some(if keys.up { k.saturating_sub(1) } else { k + 1 }).filter(|k| *k > 0) }
        if let Some(k) = goal { (self.at, self.reach) = (Some(k), true) }
        let mut pressed = at.filter(|_| keys.enter);
        if let Some(Row::Fold { fold, .. }) = at.map(|k| &rows[k]) { if keys.right && !self.unfolded.contains(fold) || keys.left && self.unfolded.contains(fold) { pressed = at } }

        Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 4 }).show(ui, |ui| {
            let mut area = ScrollArea::vertical().id_salt("reference contents").auto_shrink(false);
            if std::mem::take(&mut self.reach) { if let Some(k) = self.at { let high = ui.available_height(); let y = ui.data(|d| d.get_temp::<f32>(Id::unique("reference offset"))).unwrap_or(0.0); let top = k as f32 * look::ROW; if top < y || top + look::ROW > y + high { area = area.vertical_scroll_offset((top - high / 2.0).max(0.0)) } } }
            let seen = area.show_rows(ui, look::ROW, rows.len(), |ui, range| for k in range {
                let on = self.at == Some(k);
                let r = match &rows[k] {
                    Row::Title { text } => { ui.add_space(look::ROW - 24.0); look::heading(ui, l, text); continue }
                    Row::Fold { fold, depth, icon, label, count } => line(ui, l, Line { leaf: false, depth: *depth, fold: Some(self.unfolded.contains(fold)), icon, label, note: &count.to_string(), on, tint: None }),
                    Row::Leaf { spot, icon, label } => line(ui, l, Line { depth: if matches!(spot, Spot::Own { .. }) { 4 } else { 3 }, icon, label, on, ..Line::default() }),
                };
                if r.clicked() { pressed = Some(k) }
            });
            ui.data_mut(|d| d.insert_temp(Id::unique("reference offset"), seen.state.clamped_offset().y));
        });
        match pressed.map(|k| &rows[k]) {
            Some(Row::Fold { fold, .. }) => { let f = *fold; if !self.unfolded.remove(&f) { self.unfolded.insert(f); } self.focus = true }
            Some(Row::Leaf { spot, .. }) => { let s = spot.clone(); self.go(&s, w); self.at = None }
            _ => {}
        }
    }

    /// The part of a card that is scrolled, over its buttons.
    fn sheet(&mut self, ui: &mut Ui, keys: &Keys, draw: impl FnOnce(&mut Self, &mut Ui)) {
        let mut area = ScrollArea::vertical().id_salt("reference card").auto_shrink(false);
        if std::mem::take(&mut self.top) { area = area.vertical_scroll_offset(0.0) }
        area.show(ui, |ui| {
            let step = 60.0 * (keys.up as i32 - keys.down as i32) as f32 + 300.0 * (keys.page_up as i32 - keys.page_down as i32) as f32;
            if step != 0.0 { ui.scroll_with_delta(vec2(0.0, step)) }
            Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 4, bottom: 16 }).show(ui, |ui| { ui.set_width(ui.available_width()); draw(self, ui) });
        });
    }
    /// Buttons under a card; `code`: the way to the text of the method.
    fn foot(&self, ui: &mut Ui, l: &Look, call: Option<Call>, about: &str, code: Option<(usize, &str)>, out: &mut Vec<Act>) {
        let hot = self.inside && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        Place::bottom("reference foot").exact_size(49.0).resizable(false).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 8 })).show(ui, |ui| {
            look::rule(ui, ui.max_rect().expand2(vec2(12.0, 8.0)), l);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(call) = call { if flat(ui, l, icons::CORNER_DOWN_LEFT, t!("Вставить в код")).on_hover_text(t!("Туда, где стоит курсор: Ctrl+Enter")).clicked() || hot { out.push(Act::Insert { call }) } }
                if let Some((file, name)) = code { if flat(ui, l, icons::CODE, t!("Перейти к коду")).clicked() { out.push(Act::Code { file, name: name.into() }) } }
                if self.helped && flat(ui, l, icons::SPARKLES, t!("Спросить ИИ")).clicked() { out.push(Act::Ask { name: about.into() }) }
            });
        });
    }

    fn card(&mut self, ui: &mut Ui, l: &Look, n: usize, member: Option<usize>, keys: &Keys, out: &mut Vec<Act>) {
        let e = BOOK[n].1;
        let about = member.map_or(e.ru.to_string(), |m| format!("{}.{}", e.ru, e.members[m].name));
        self.foot(ui, l, call_of(e, member), &about, None, out);
        self.sheet(ui, keys, |me, ui| {
            title(ui, l, e.ru);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.label(egui::RichText::new(e.en).size(FINE).color(l.muted));
                match e.like {
                    Like::Same => tag(ui, icons::CIRCLE_CHECK, t!("Работает как в 1С"), l.acc),
                    Like::Differs => tag(ui, icons::TRIANGLE_ALERT, t!("Отличается от 1С"), l.warn),
                    Like::Ours => tag(ui, icons::PLUS, t!("Есть только в Registr"), l.acc),
                }
                if e.window { tag(ui, icons::MONITOR, t!("Нужно окно"), l.muted) }
            });
            prose(ui, l, say(&e.text), TEXT, l.text, 10.0);
            for d in &e.diffs { note(ui, l, icons::TRIANGLE_ALERT, say(d), l.warn) }

            if e.what != What::Topic && (e.what == What::Function || !e.params.is_empty()) {
                let args: Vec<_> = e.params.iter().map(|p| (p.name, p.free)).collect();
                code(ui, l, &signature(if e.what == What::Object { "Новый " } else { "" }, e.ru, &args), false);
            }
            if !e.params.is_empty() {
                heading(ui, l, t!("Параметры"));
                params(ui, l, e.params.iter().map(|p| (p.name, if p.free { t!("{ty}, необязательный", ty = p.ty) } else { p.ty.into() }, say(&p.text).to_string())));
            }
            if let Some((ty, t)) = &e.result { heading(ui, l, t!("Возвращает")); prose(ui, l, &format!("**{ty}**: {}", say(t)), FINE, l.text, 0.0) }
            me.members(ui, l, n, member);
            for t in &e.tips { note(ui, l, icons::LIGHTBULB, say(t), l.muted) }

            for x in &e.examples {
                example(ui, l, &t!("Пример: {note}", note = say(&x.note)), &x.code, out);
                if !x.says.is_empty() { Frame::NONE.inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(x.says.join("\n")).font(mono(FINE)).color(l.muted)).wrap())); }
            }
            let near: Vec<_> = e.near.iter().filter_map(|x| call::entry(x)).collect();
            if near.is_empty() { return }
            heading(ui, l, t!("Рядом"));
            let mut go = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
                for n in near { if near_one(ui, l, BOOK[n].1.ru).clicked() { go = Some(n) } }
            });
            if let Some(n) = go { me.turn(Page::Entry { n, member: None }) }
        });
    }
    /// Properties and methods of an object; one of them is unfolded in its place.
    fn members(&mut self, ui: &mut Ui, l: &Look, n: usize, open: Option<usize>) {
        let e = BOOK[n].1;
        for (head, methods) in [(t!("Свойства"), false), (t!("Методы"), true)] {
            let mut all = e.members.iter().enumerate().filter(|(_, m)| m.args.is_some() == methods).peekable();
            if all.peek().is_none() { continue }
            heading(ui, l, head);
            for (k, m) in all {
                let on = open == Some(k);
                let label = if methods { format!("{}({})", m.name, m.args.unwrap_or("")) } else { m.name.into() };
                let r = line(ui, l, Line { fold: Some(on), label: &label, on, ..Line::default() });
                if on && self.reach { r.scroll_to_me(Some(egui::Align::Center)); self.reach = false }
                if r.clicked() { self.page = Page::Entry { n, member: if on { None } else { Some(k) } }; self.focus = true }
                if !on { continue }
                Frame::NONE.inner_margin(Margin { left: 20, right: 0, top: 4, bottom: 8 }).show(ui, |ui| {
                    ui.label(egui::RichText::new(m.en).size(SMALL).color(l.muted));
                    prose(ui, l, say(&m.text), FINE, l.text, 2.0);
                    if !m.ty.is_empty() { prose(ui, l, &if methods { t!("Возвращает: **{ty}**", ty = m.ty) } else { t!("Тип: **{ty}**", ty = m.ty) }, FINE, l.text, 2.0) }
                });
            }
        }
    }
    fn own_card(&mut self, ui: &mut Ui, l: &Look, x: &Own, keys: &Keys, out: &mut Vec<Act>) {
        let call = Call { owner: x.module.clone(), name: x.name.clone(), new: false, args: x.told.args.iter().filter(|a| a.default.is_none()).map(|a| a.name.clone()).collect(), free: !x.told.args.is_empty() };
        let full = if x.module.is_empty() { x.name.clone() } else { format!("{}.{}", x.module, x.name) };
        self.foot(ui, l, Some(call), &full, Some((x.file, &x.name)), out);
        self.sheet(ui, keys, |_, ui| {
            title(ui, l, &full);
            ui.horizontal(|ui| tag(ui, icons::PACKAGE, if x.func { t!("Функция этой конфигурации") } else { t!("Процедура этой конфигурации") }, l.acc));
            for t in x.told.text.lines() { prose(ui, l, t, TEXT, l.text, 8.0) }
            if x.told.text.is_empty() { prose(ui, l, t!("Над методом нет описания"), TEXT, l.muted, 8.0) }
            ui.add_space(4.0);
            let args: Vec<_> = x.told.args.iter().map(|a| (a.name.as_str(), a.default.is_some())).collect();
            code(ui, l, &signature("", &full, &args), false);
            if !args.is_empty() {
                heading(ui, l, t!("Параметры"));
                params(ui, l, x.told.args.iter().map(|a| {
                    let ty = match (&a.default, a.ty.is_empty()) { (None, _) => a.ty.clone(), (Some(d), true) => t!("иначе {d}", d), (Some(d), false) => t!("{ty}, иначе {d}", ty = a.ty, d) };
                    (a.name.as_str(), ty, a.text.clone())
                }));
            }
            if let Some((ty, t)) = &x.told.result {
                heading(ui, l, t!("Возвращает"));
                let said = match (ty.is_empty(), t.is_empty()) { (false, false) => format!("**{ty}**: {t}"), (false, true) => format!("**{ty}**"), _ => t.clone() };
                for t in said.lines() { prose(ui, l, t, FINE, l.text, 2.0) }
            }
            if !x.told.example.is_empty() { example(ui, l, t!("Пример"), &x.told.example, out) }
        });
    }
}

/// Keys of a list or a card, taken before the field of the search sees them.
#[derive(Default)]
struct Keys { up: bool, down: bool, left: bool, right: bool, page_up: bool, page_down: bool, enter: bool }
impl Keys {
    fn take(ui: &Ui, inside: bool, empty: bool) -> Self {
        // with Tab a person goes to buttons, there keys are of the button
        let field = inside && ui.memory(|m| m.focused()) == Some(Id::unique("reference find"));
        if !field { return Self::default() }
        ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            Self { up: key(Key::ArrowUp), down: key(Key::ArrowDown), page_up: key(Key::PageUp), page_down: key(Key::PageDown), enter: key(Key::Enter), left: empty && key(Key::ArrowLeft), right: empty && key(Key::ArrowRight) }
        })
    }
    /// Another row, when a key goes there.
    fn moved(&self, at: usize, all: usize) -> Option<usize> {
        let last = all.saturating_sub(1);
        let to = match (self.up, self.down, self.page_up, self.page_down) {
            (true, ..) => at.saturating_sub(1),
            (_, true, ..) => at + 1,
            (_, _, true, _) => at.saturating_sub(10),
            (.., true) => at + 10,
            _ => return None,
        };
        Some(to.min(last))
    }
}

/// The call that is put into a module: only parameters that are needed.
fn call_of(e: &Entry, member: Option<usize>) -> Option<Call> {
    let word = |p: &str| p.split('–').next().unwrap_or(p).to_string();
    if let Some(m) = member.map(|m| &e.members[m]) {
        let args: Vec<String> = call::args(m).into_iter().map(word).collect();
        return Some(Call { owner: e.ru.into(), name: m.name.into(), new: m.args.is_none(), free: !args.is_empty(), args })
    }
    if e.what == What::Topic { return None }
    let args = e.params.iter().filter(|p| !p.free).map(|p| word(p.name)).collect();
    Some(Call { owner: String::new(), name: e.ru.into(), new: e.what == What::Object, args, free: !e.params.is_empty() })
}
fn signature(before: &str, name: &str, args: &[(&str, bool)]) -> String {
    let args: Vec<_> = args.iter().map(|(n, free)| if *free { format!("[{n}]") } else { n.to_string() }).collect();
    format!("{before}{name}({})", args.join(", "))
}
/// The icon of a thing in a list.
fn sign(s: &Spot) -> &'static str {
    match s {
        Spot::Own { .. } => icons::PACKAGE,
        Spot::Entry { n, .. } => match BOOK[*n] { (_, e) if e.what == What::Function => icons::SQUARE_FUNCTION, (_, e) if e.what == What::Topic => icons::DATABASE, (g, _) => picture(g.icon) },
    }
}
/// Names of icons in `ref.txt`.
fn picture(name: &str) -> &'static str {
    match name {
        "text" => icons::TEXT, "calculator" => icons::CALCULATOR, "calendar" => icons::CALENDAR, "table" => icons::TABLE, "braces" => icons::BRACES, "triangle-alert" => icons::TRIANGLE_ALERT,
        "code" => icons::CODE, "database" => icons::DATABASE, "layers" => icons::LAYERS, "folder" => icons::FOLDER, "binary" => icons::BINARY, "globe" => icons::GLOBE, "scan-barcode" => icons::SCAN_BARCODE,
        "printer" => icons::PRINTER, "app-window" => icons::APP_WINDOW, "monitor" => icons::MONITOR, "history" => icons::HISTORY, _ => icons::BOOK_OPEN,
    }
}

// ---- small parts of a card

fn title(ui: &mut Ui, l: &Look, t: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(t).font(bold(18.0)).color(l.text)).wrap());
    ui.add_space(2.0);
}
fn heading(ui: &mut Ui, l: &Look, t: &str) {
    ui.add_space(16.0);
    ui.add(egui::Label::new(egui::RichText::new(t).font(bold(FINE)).color(l.text)).wrap());
    ui.add_space(6.0);
}
fn tag(ui: &mut Ui, pic: &str, t: &str, ink: Color32) {
    let g = ui.painter().layout_no_wrap(t.into(), sans(SMALL), ink);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 22.0), Sense::hover());
    icon(ui, pos2(r.left() + 7.0, r.center().y), pic, 14.0, ink);
    ui.painter().galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, ink);
}
/// Text with `code` and **bold** words in it.
fn job(l: &Look, t: &str, size: f32, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (n, part) in t.split('`').enumerate() {
        for (k, p) in part.split("**").enumerate() {
            let (font, color) = if n % 2 == 1 { (mono(size - 0.5), l.acc) } else if k % 2 == 1 { (bold(size), ink) } else { (sans(size), ink) };
            job.append(p, 0.0, egui::TextFormat { font_id: font, color, line_height: Some((size * 1.45).round()), ..Default::default() });
        }
    }
    job
}
fn prose(ui: &mut Ui, l: &Look, t: &str, size: f32, ink: Color32, above: f32) {
    ui.add_space(above);
    ui.add(egui::Label::new(job(l, t, size, ink)).wrap());
    if above >= 8.0 { ui.add_space(6.0) }
}
/// A tip or a difference: an icon and words.
fn note(ui: &mut Ui, l: &Look, pic: &str, t: &str, ink: Color32) {
    ui.add_space(8.0);
    let mut words = job(l, t, FINE, l.text);
    words.wrap.max_width = ui.available_width() - 24.0;
    let g = ui.painter().layout_job(words);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    icon(ui, pos2(r.left() + 8.0, r.top() + 9.0), pic, 15.0, ink);
    ui.painter().galley(pos2(r.left() + 24.0, r.top()), g, l.text);
}
/// Names with their types at the left, words about them at the right.
fn params<'a>(ui: &mut Ui, l: &Look, rows: impl Iterator<Item = (&'a str, String, String)>) {
    let wide = ui.available_width();
    let lay = |ui: &Ui, t: &str, font, ink, w: f32| ui.painter().layout(t.into(), font, ink, w);
    let rows: Vec<_> = rows.map(|(name, ty, t)| (lay(ui, name, bold(FINE), l.text, wide * 0.42), lay(ui, &ty, sans(SMALL), l.muted, wide * 0.42), t)).collect();
    let left = rows.iter().map(|(a, b, _)| a.size().x.max(b.size().x)).fold(0.0, f32::max) + 14.0;
    for (name, ty, t) in rows {
        let mut words = job(l, &t, FINE, l.text);
        words.wrap.max_width = wide - left;
        let words = ui.painter().layout_job(words);
        let small = if ty.is_empty() { 0.0 } else { ty.size().y };
        let (r, _) = ui.allocate_exact_size(vec2(wide, (name.size().y + small).max(words.size().y) + 6.0), Sense::hover());
        let below = pos2(r.left(), r.top() + name.size().y);
        ui.painter().galley(r.min, name, l.text);
        if small > 0.0 { ui.painter().galley(below, ty, l.muted); }
        ui.painter().galley(pos2(r.left() + left, r.top()), words, l.text);
    }
}
/// An example with its buttons: into the module and into the clipboard.
fn example(ui: &mut Ui, l: &Look, head: &str, t: &str, out: &mut Vec<Act>) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    text(ui, pos2(r.left(), r.center().y), head, bold(FINE), l.text, r.width() - 40.0);
    let button = |ui: &mut Ui, right: f32, top: f32, pic: &str, name: &str| ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(right - 34.0, top), vec2(32.0, 32.0))), |ui| icon_button(ui, l, pic, name, false).clicked()).inner;
    if button(ui, r.right(), r.top(), icons::CORNER_DOWN_LEFT, t!("Вставить в код")) { out.push(Act::Example { code: t.into() }) }

    let frame = code(ui, l, t, true);
    let mut over = ui.new_child(UiBuilder::new().max_rect(frame));
    if button(&mut over, frame.right(), frame.top() + 2.0, icons::COPY, t!("Скопировать")) { ui.ctx().copy_text(t.into()) }
}
/// Code in a frame; `colours`: as the editor shows it, with a place for a button.
pub fn code(ui: &mut Ui, l: &Look, t: &str, colours: bool) -> Rect {
    Frame::NONE.fill(l.side).stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(Margin { left: 10, right: if colours { 36 } else { 10 }, top: 8, bottom: 8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(coloured(l, t, colours)).wrap());
    }).response.rect
}
fn coloured(l: &Look, t: &str, colours: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut put = |t: &str, color| job.append(t, 0.0, egui::TextFormat { font_id: mono(FINE), color, line_height: Some(20.0), ..Default::default() });
    if !colours { put(t, l.text); return job }
    let (mut state, mut spans) = (0, vec![]);
    for (n, line) in t.split('\n').enumerate() {
        if n > 0 { put("\n", l.text) }
        spans.clear();
        state = bsl::paint(line, state, &mut spans);
        let mut at = 0;
        for &(a, b, k) in &spans { put(&line[at..a], l.text); put(&line[a..b], l.code[k as usize]); at = b }
        put(&line[at..], l.text);
    }
    job
}
/// A name that leads to another card.
fn near_one(ui: &mut Ui, l: &Look, t: &str) -> Response {
    let g = ui.painter().layout_no_wrap(t.into(), sans(FINE), l.acc);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 26.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, l.acc);
    look::focus(ui, &e, l);
    look::named(e, Role::Link, t)
}
/// A button without a frame: an icon and words.
fn flat(ui: &mut Ui, l: &Look, pic: &str, t: &str) -> Response {
    let g = ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, pos2(r.left() + 14.0, r.center().y), pic, 18.0, l.acc);
    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, l.text);
    look::focus(ui, &e, l);
    look::named(e, Role::Button, t)
}

// ---- the parameters of a call under the line that is written

/// A call as its hint shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign { pub name: String, pub args: Vec<SignArg>, /** What is said when the parameter has no words of its own. */ pub text: String }
#[derive(Clone, Debug, PartialEq)]
pub struct SignArg { pub name: String, pub free: bool, pub text: String }
impl Sign {
    pub fn of_entry(n: usize) -> Self {
        let e = BOOK[n].1;
        let name = if e.what == What::Object { format!("Новый {}", e.ru) } else { e.ru.into() };
        Self { name, args: e.params.iter().map(|p| SignArg { name: p.name.into(), free: p.free, text: say(&p.text).into() }).collect(), text: say(&e.text).into() }
    }
    pub fn of_member(n: usize, member: usize) -> Self {
        let m = &BOOK[n].1.members[member];
        Self { name: m.name.into(), args: call::args(m).into_iter().map(|a| SignArg { name: a.into(), free: false, text: String::new() }).collect(), text: say(&m.text).into() }
    }
    pub fn of_own(x: &Own) -> Self {
        Self { name: x.name.clone(), args: x.told.args.iter().map(|a| SignArg { name: a.name.clone(), free: a.default.is_some(), text: a.text.clone() }).collect(), text: x.told.text.lines().next().unwrap_or_default().into() }
    }
    /// The parameter with this number; the last one may stand for many: `Значение1–Значение10`.
    pub fn at(&self, arg: usize) -> Option<usize> {
        let last = self.args.len().checked_sub(1)?;
        if arg <= last { Some(arg) } else { self.args[last].name.contains('–').then_some(last) }
    }
    /// Draws the box at a place; `above`: the place is its lower corner.
    pub fn draw(&self, ctx: &Context, l: &Look, arg: usize, at: egui::Pos2, above: bool) {
        let now = self.at(arg);
        // the font of code has no bold letters: the current name is painted twice, a hair apart
        let lay = |hot: Color32, rest: Color32| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = 440.0;
            let mut put = |t: &str, color| job.append(t, 0.0, egui::TextFormat { font_id: mono(FINE), color, line_height: Some(19.0), ..Default::default() });
            put(&format!("{}(", self.name), rest);
            for (n, a) in self.args.iter().enumerate() {
                if n > 0 { put(", ", rest) }
                put(&if a.free { format!("[{}]", a.name) } else { a.name.clone() }, if Some(n) == now { hot } else { rest });
            }
            put(")", rest);
            job
        };
        let words = now.map(|n| &self.args[n].text).filter(|t| !t.is_empty()).unwrap_or(&self.text);
        let shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if l.dark { 90 } else { 34 }) };
        let pivot = if above { egui::Align2::LEFT_BOTTOM } else { egui::Align2::LEFT_TOP };
        egui::Area::new(Id::unique("call hint")).order(egui::Order::Middle).interactable(false).pivot(pivot).fixed_pos(at).show(ctx, |ui| {
            Frame::NONE.fill(l.bg).stroke(Stroke::new(1.0, l.line)).corner_radius(8.0).shadow(shadow).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_max_width(440.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let r = ui.add(egui::Label::new(lay(l.acc, l.text))).rect;
                let g = ui.painter().layout_job(lay(l.acc, Color32::TRANSPARENT));
                ui.painter().galley(r.min + vec2(0.6, 0.0), g, l.text);
                if !words.is_empty() { ui.add(egui::Label::new(job(l, words.lines().next().unwrap_or_default(), FINE, l.text)).wrap()); }
            });
        });
    }
}
