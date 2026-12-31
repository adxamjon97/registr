//! The helper at the right side of the window: a talk about the data or about a module, and the page of its settings. The mockup is `docs/yordamchi.html`.
//! Here is only what is seen: the questions go to `registr::ai`, whoever draws the panel does what `Act` says.
use crate::chart::{Pane, Show, Sight};
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, link, main_button, named, plain_button, sans, text};
use eframe::egui::{self, Color32, Context, Frame, Id, Key, Margin, Modifiers, Panel as Place_, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::Decimal;
use registr::ai::{Answer, Change, Job, Place, Setup, State, Turn};
use registr::chart::{Chart, Series, View};
use registr::objects::Obj;
use registr::sheet::{Align, Cell, Data, Font, Row, Sheet, Style};
use registr::tr::tr;
use registr::value::Value;
use std::rc::Rc;
use std::time::Duration;

/// How long an answer is waited for before the window looks again.
const LOOK: Duration = Duration::from_millis(120);
const WIDE: f32 = 380.0;
const CELL: f32 = 40.0;

/// What is asked about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum About { /** The data of a base. */ Data, /** The open module. */ Code }
/// What became of a change of a module.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate { Open, Taken, Dropped, /** The module was edited meanwhile. */ Stale }
#[derive(Debug)]
pub enum Got { Wait(&'static str), Data(Box<Answer>), Code(Box<Change>, Fate), Words(String), Fault(String), Stopped }
/// A question and what came. `about`: the module it was asked in. `why`: it was a wish to explain these rows.
pub struct Entry { pub ask: String, pub about: String, pub got: Got, why: Option<Box<Answer>>, /** The query is seen. */ open: bool, chart: Option<Box<Pane>> }
/// What is left for the window to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { /** The last question goes on its way. */ Ask, /** Explain the rows of the last entry. */ Why, /** The table of this entry becomes a document. */ Keep(usize), /** The change goes into the module. */ Take, Drop, /** The change is in another module: show it. */ Go, Settings, /** The panel is closed: the keyboard goes back. */ Closed }
/// What waits for a yes.
enum Wish { Ask(String), Why(Box<Answer>) }
/// A question on its way; a test answers itself.
enum Way { Job(Job), #[cfg(test)] Test(State) }
impl Way {
    fn state(&self) -> State { match self { Way::Job(j) => j.state(), #[cfg(test)] Way::Test(s) => s.clone() } }
    fn stop(&self) { match self { Way::Job(j) => j.stop(), #[cfg(test)] Way::Test(_) => {} } }
}

/// Where words go; `None`: they stay on this computer.
pub fn abroad(s: &Setup) -> Option<String> {
    let rest = s.url.trim().split_once("://").map_or(s.url.trim(), |x| x.1);
    let host = rest.split(['/', '?']).next().unwrap_or("").rsplit('@').next().unwrap_or("");
    let host = if host.starts_with('[') { host.split(']').next().unwrap_or("").trim_start_matches('[') } else { host.split(':').next().unwrap_or("") };
    match s.place {
        Place::Here if host.is_empty() || host.eq_ignore_ascii_case("localhost") || host == "::1" || host.starts_with("127.") => None,
        Place::Claude if host.is_empty() => Some("api.anthropic.com".into()),
        _ => Some(if host.is_empty() { t!("адрес не указан").into() } else { host.into() }),
    }
}

pub struct Panel {
    pub open: bool, pub setup: Setup, /** The person may change them. */ pub settings: bool, about: About, /** Who has agreed: each user of each base for himself. */ who: String, pub talk: Vec<Entry>, pub text: String, way: Option<Way>, wish: Option<Wish>,
    /** The keyboard was in the panel at the end of the last frame. */ pub inside: bool, focus: bool, width: f32, agreed: Vec<String>,
    /** The module that is seen; a change of another one is not taken blindly. */ pub module: String,
    /** A test says what comes instead of the model. */ #[cfg(test)] pub test: Option<Box<dyn Fn(&[Turn]) -> State>>,
}
impl Panel {
    pub fn new(about: About, who: String) -> Panel {
        let t = if cfg!(test) { String::new() } else { std::fs::read_to_string(crate::bases::helper()).unwrap_or_default() };
        let of = |n: &str| t.lines().filter_map(|l| l.strip_prefix(n)?.strip_prefix('\t')).map(String::from).collect::<Vec<_>>();
        let width = of("width").first().and_then(|w| w.parse().ok()).filter(|w| (300.0..=900.0).contains(w)).unwrap_or(WIDE);
        Panel { open: false, setup: Setup::default(), settings: true, about, who, talk: vec![], text: String::new(), way: None, wish: None, inside: false, focus: false, width, agreed: of("agreed"), module: String::new(), #[cfg(test)] test: None }
    }
    /// What a person has chosen for the panel stays on this computer; without the file the work goes on.
    fn keep(&self) {
        if cfg!(test) { return }
        let t = self.agreed.iter().rev().take(200).rev().fold(format!("width\t{}\n", self.width.round()), |t, a| t + "agreed\t" + a + "\n");
        if let Err(x) = crate::bases::keep(&crate::bases::helper(), &t) { eprintln!("helper.txt: {x}") }
    }
    pub fn show(&mut self) { (self.open, self.focus) = (true, true) }
    /// The key: shows the panel, takes the keyboard to it, closes it. True: it is closed now.
    pub fn toggle(&mut self) -> bool { if self.open && self.inside { self.close(); true } else { self.show(); false } }
    pub fn close(&mut self) { (self.open, self.inside) = (false, false) }
    /// A question is on the screen: nothing under it takes keys.
    pub fn asking(&self) -> bool { self.open && self.wish.is_some() }
    pub fn busy(&self) -> bool { self.way.is_some() }
    /// Called before other keys of the window: true, the panel was closed.
    pub fn escape(&mut self, ctx: &Context) -> bool { let hit = self.open && self.inside && !self.asking() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)); if hit { self.close() } hit }

    // ---- the talk
    /// The talk as the model gets it: only what is about the same module; explanations of rows are left out, for they may repeat the rows.
    pub fn turns(&self) -> Vec<Turn> {
        let Some((last, old)) = self.talk.split_last() else { return vec![] };
        let mut v = vec![];
        for e in old.iter().filter(|e| e.about == last.about && e.why.is_none()) {
            let (text, query) = match &e.got { Got::Data(a) => (a.text.clone(), a.query.clone()), Got::Code(c, _) => (c.words.clone(), String::new()), Got::Words(t) => (t.clone(), String::new()), _ => continue };
            v.push(Turn { mine: true, text: e.ask.clone(), query: String::new() });
            v.push(Turn { mine: false, text, query });
        }
        v.push(Turn { mine: true, text: last.ask.clone(), query: String::new() });
        v
    }
    fn key(&self) -> Option<String> { abroad(&self.setup).map(|h| format!("{} {h} {}", self.setup.place as u8, self.who).replace(['\t', '\n', '\r'], " ")) }
    fn send(&mut self, t: String) -> Option<Act> {
        if t.trim().is_empty() || self.busy() { return None }
        if self.key().is_some_and(|k| !self.agreed.contains(&k)) { self.wish = Some(Wish::Ask(t)); return None }
        if self.text.trim() == t.trim() { self.text.clear() }
        // a change that was not taken gives way to the next question
        self.settle(Fate::Dropped);
        self.talk.push(Entry { ask: t.trim().into(), about: self.module.clone(), got: Got::Wait(""), why: None, open: false, chart: None });
        self.focus = true;
        Some(Act::Ask)
    }
    /// The rows a person has let go.
    pub fn rows(&self) -> Option<&Answer> { self.talk.last()?.why.as_deref() }
    /// The question is on its way, or why it is not.
    pub fn sent(&mut self, r: Result<Job, String>) {
        #[cfg(test)]
        if let Some(f) = &self.test { self.way = Some(Way::Test(f(&self.turns()))); return }
        match r { Ok(j) => self.way = Some(Way::Job(j)), Err(x) => if let Some(e) = self.talk.last_mut() { e.got = Got::Fault(x) } }
    }
    pub fn stop(&mut self) { if let Some(w) = self.way.take() { w.stop(); if let Some(e) = self.talk.last_mut() { e.got = Got::Stopped } self.focus = true } }
    /// Looks at the model; true: an answer has just come.
    pub fn tick(&mut self, ctx: &Context) -> bool {
        let (Some(w), Some(e)) = (&self.way, self.talk.last_mut()) else { return false };
        let got = match w.state() { State::Busy(t) => { e.got = Got::Wait(t); ctx.request_repaint_after(LOOK); return false } State::Data(a) => Got::Data(a), State::Code(c) => Got::Code(c, Fate::Open), State::Words(t) => Got::Words(t), State::Fault(t) => Got::Fault(t) };
        // only words: there is nothing to put into the module
        e.got = match got { Got::Code(c, _) if c.from == c.to && c.text.is_empty() => Got::Words(c.words), x => x };
        self.way = None;
        ctx.request_repaint();
        true
    }
    /// The change that waits for a yes.
    pub fn change(&self) -> Option<(usize, &Change)> { self.talk.iter().enumerate().rev().find_map(|(n, e)| if let Got::Code(c, Fate::Open) = &e.got { Some((n, &**c)) } else { None }) }
    /// The settings are read again before anything leaves. False: words would go to another place than the person has let them; he is asked anew.
    pub fn renew(&mut self, s: Setup) -> bool {
        let (was, why) = (self.key(), self.rows().is_some());
        self.setup = s;
        let now = self.key();
        if now == was || !why && now.is_none_or(|k| self.agreed.contains(&k)) { return true }
        if let Some(e) = self.talk.pop() { self.wish = Some(match e.why { Some(a) => Wish::Why(a), None => Wish::Ask(e.ask) }) }
        false
    }
    pub fn settle(&mut self, f: Fate) { for e in &mut self.talk { if let Got::Code(_, x @ Fate::Open) = &mut e.got { *x = f } } }

    // ---- drawing
    /// The whole panel at the right side of the window.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, held: bool) -> Vec<Act> {
        let mut out = vec![];
        if !self.open { return out }
        self.tick(ui.ctx());
        let most = (ui.available_width() - 260.0).clamp(300.0, 900.0);
        let p = Place_::right("helper").resizable(true).default_size(self.width.min(most)).size_range(300.0..=most).show_separator_line(false).frame(Frame::NONE.fill(l.side).inner_margin(Margin { left: 16, right: 16, top: 2, bottom: 12 })).show(ui, |ui| { if held { ui.disable() } self.body(ui, l, &mut out) });
        let ctx = ui.ctx();
        let w = p.response.rect.width();
        // a narrow window makes it narrower only for a while
        if (w - self.width).abs() > 1.0 && w < most - 1.0 && !ctx.input(|i| i.pointer.any_down()) { self.width = w; self.keep() }
        self.inside = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).is_some_and(|r| p.response.rect.contains(r.rect.center()));
        if out.contains(&Act::Closed) { self.close() }
        out
    }
    fn body(&mut self, ui: &mut Ui, l: &Look, out: &mut Vec<Act>) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        icon(ui, pos2(r.left() + 9.0, r.center().y), icons::SPARKLES, 18.0, l.acc);
        text(ui, pos2(r.left() + 26.0, r.center().y), t!("Помощник"), bold(TEXT), l.text, r.width() - 100.0);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
        side.spacing_mut().item_spacing.x = 0.0;
        if icon_button(&mut side, l, icons::X, t!("Закрыть Esc"), false).clicked() { out.push(Act::Closed) }
        if self.settings && icon_button(&mut side, l, icons::SETTINGS, t!("Настройки помощника"), false).clicked() { out.push(Act::Settings) }
        Place_::bottom("helper ask").resizable(false).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { top: 8, ..Margin::ZERO })).show(ui, |ui| self.input(ui, l, out));
        ScrollArea::vertical().id_salt("helper talk").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            // the bar of the scroll stands beside, not over
            ui.set_max_width(ui.available_width());
            if self.talk.is_empty() { self.begin(ui, l, out) }
            for n in 0..self.talk.len() { ui.push_id(("talk", n), |ui| self.entry(ui, l, n, out)); }
        });
    }
    /// Nothing is asked yet.
    fn begin(&mut self, ui: &mut Ui, l: &Look, out: &mut Vec<Act>) {
        ui.add_space(8.0);
        let muted = |ui: &mut Ui, t: &str| { ui.add(egui::Label::new(RichText::new(t).color(l.muted)).wrap()); };
        if self.about == About::Data { return muted(ui, t!("Спросите о данных обычными словами. Например: какие товары хуже всего продавались в этом месяце?")) }
        if self.module.is_empty() { return muted(ui, t!("Откройте модуль, о котором хотите спросить")) }
        muted(ui, t!("Вопрос об открытом модуле. Правка сначала показывается, в текст она попадёт после вашего согласия."));
        ui.add_space(8.0);
        for (i, t) in [(icons::BOOK_OPEN, t!("Объясни этот метод")), (icons::CIRCLE_ALERT, t!("Исправь ошибку")), (icons::ZAP, t!("Сделай быстрее"))] {
            if look::chip(ui, l, i, t, false).clicked() { out.extend(self.send(t.into())) }
            ui.add_space(6.0);
        }
    }
    fn entry(&mut self, ui: &mut Ui, l: &Look, n: usize, out: &mut Vec<Act>) {
        let (last, about, explain, seen) = (n + 1 == self.talk.len(), self.about, self.setup.explain, self.talk[n].about == self.module);
        let busy = self.busy();
        let e = &mut self.talk[n];
        let wide = ui.available_width();
        ui.add_space(if n == 0 { 6.0 } else { 16.0 });
        let g = ui.painter().layout(e.ask.clone(), sans(TEXT), l.text, wide * 0.88 - 24.0);
        let (r, _) = ui.allocate_exact_size(vec2(wide, g.size().y.max(20.0) + 16.0), Sense::hover());
        let b = Rect::from_min_max(pos2(r.right() - g.size().x - 24.0, r.top()), r.max);
        ui.painter().rect_filled(b, 8.0, l.sel);
        ui.painter().galley(pos2(b.left() + 12.0, b.center().y - g.size().y / 2.0), g, l.text);
        named(ui.interact(b, ui.scope_id().with("ask"), Sense::hover()), Role::Label, &e.ask);
        ui.add_space(12.0);
        let (mut stop, mut again, mut why) = (false, false, false);
        let words = |ui: &mut Ui, t: &str| if !t.trim().is_empty() { ui.add(egui::Label::new(RichText::new(t.trim())).wrap().selectable(true)); ui.add_space(8.0) };
        match &mut e.got {
            Got::Wait(t) => { ui.horizontal(|ui| {
                let t = if t.is_empty() { t!("Думает") } else { tr(t) };
                let g = ui.painter().layout_no_wrap(format!("{t}…"), sans(TEXT), l.muted);
                let (r, e) = ui.allocate_exact_size(vec2(g.size().x, 32.0), Sense::hover());
                ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, l.muted);
                named(e, Role::Status, t);
                stop = flat(ui, l, icons::SQUARE, t!("Остановить")).clicked();
            }); }
            Got::Fault(x) => {
                crate::object::error(ui, l, x);
                ui.add_space(4.0);
                if last { again = flat(ui, l, icons::ROTATE_CCW, t!("Попробовать ещё раз")).clicked() }
            }
            Got::Stopped => { ui.label(RichText::new(t!("Остановлено")).color(l.muted)); if last { again = flat(ui, l, icons::ROTATE_CCW, t!("Попробовать ещё раз")).clicked() } }
            Got::Words(t) => words(ui, t),
            Got::Data(a) => {
                words(ui, &a.text);
                table(ui, l, a, &mut e.open);
                if a.rows.is_empty() { return }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                    if flat(ui, l, icons::BOOKMARK, t!("Сохранить отчётом")).on_hover_text(t!("Таблица откроется в новой вкладке, там её можно сохранить в файл или напечатать")).clicked() { out.push(Act::Keep(n)) }
                    if let Some(c) = e.chart.is_none().then(|| chart(a)).flatten() { if flat(ui, l, icons::CHART_COLUMN, t!("Диаграмма")).clicked() { e.chart = Some(Pane::new(String::new(), c, Sight { show: Show::Chart, view: View::default() }).into()) } }
                    else if e.chart.is_some() && flat(ui, l, icons::X, t!("Убрать диаграмму")).clicked() { e.chart = None }
                    if explain && !busy { why = flat(ui, l, icons::MESSAGE_SQUARE, t!("Объяснить")).clicked() }
                });
                if let Some(c) = &mut e.chart { ui.add_space(4.0); let id = ui.scope_id().with("chart"); let many = c.chart.series.len() > 1; c.small(ui, l, id, 260.0, t!("Диаграмма"), many); }
            }
            Got::Code(c, fate) => {
                words(ui, &c.words);
                let bad = !c.checked.is_empty();
                framed(ui, l, |ui| {
                    if !bad { note(ui, l, icons::CHECK, t!("Проверено: синтаксис верный"), l.muted) }
                    for t in &c.checked { note(ui, l, icons::TRIANGLE_ALERT, t, l.warn) }
                });
                ui.add_space(8.0);
                match fate {
                    Fate::Open => { ui.horizontal(|ui| {
                        if seen { if main_button(ui, l, icons::CHECK, t!("Принять"), "").clicked() { out.push(Act::Take) } }
                        else if plain_button(ui, l, icons::EYE, t!("Показать правку"), "").clicked() { out.push(Act::Go) }
                        if flat(ui, l, icons::UNDO_2, t!("Отклонить")).clicked() { out.push(Act::Drop) }
                    }); }
                    f => { ui.add(egui::Label::new(RichText::new(match f { Fate::Taken => t!("Правка в модуле. Вернуть как было: Ctrl+Z"), Fate::Dropped => t!("Правка отклонена"), _ => t!("Модуль уже изменился, правка снята. Спросите ещё раз") }).color(l.muted)).wrap()); }
                }
            }
        }
        debug_assert!(about == About::Code || !matches!(self.talk[n].got, Got::Code(..)));
        if stop { self.stop() }
        if why { if let Got::Data(a) = &self.talk[n].got { self.wish = Some(Wish::Why(a.clone())) } }
        if again && !busy { if let Some(e) = self.talk.pop() { match e.why { Some(a) => self.wish = Some(Wish::Why(a)), None => out.extend(self.send(e.ask)) } } }
    }
    fn input(&mut self, ui: &mut Ui, l: &Look, out: &mut Vec<Act>) {
        let id = Id::unique("helper text");
        let live = self.about == About::Data || !self.module.is_empty();
        let mine = ui.memory(|m| m.has_focus(id));
        // Enter sends; with Shift it is a new line
        let enter = mine && ui.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, Key::Enter));
        let mut send = enter;
        // as high as the text, up to seven lines
        let g = ui.painter().layout(self.text.clone(), sans(TEXT), l.text, ui.available_width() - 56.0);
        let high = (g.size().y + 14.0).clamp(32.0, 140.0);
        Frame::NONE.fill(l.bg).stroke(Stroke::new(1.0, if mine { l.acc } else { l.ctl })).corner_radius(8.0).inner_margin(Margin { left: 4, right: 4, top: 4, bottom: 4 }).show(ui, |ui| {
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
            let r = Rect::from_min_max(all.max - vec2(32.0, 32.0), all.max);
            let hint = if self.about == About::Data { t!("Напишите вопрос") } else { t!("Спросите о модуле") };
            let place = Rect::from_min_max(all.min, pos2(r.left() - 4.0, all.bottom()));
            ScrollArea::vertical().id_salt("helper text scroll").max_height(high).min_scrolled_height(high).auto_shrink(false).show(&mut ui.new_child(egui::UiBuilder::new().max_rect(place)), |ui| {
                let e = ui.add_enabled(live, egui::TextEdit::multiline(&mut self.text).id(id).desired_rows(1).desired_width(f32::INFINITY).frame(Frame::NONE.inner_margin(Margin { left: 8, right: 4, top: 7, bottom: 7 })).hint_text(RichText::new(hint).color(l.muted)));
                e.widget_info(|| { let mut w = egui::WidgetInfo::text_edit(live, "", &self.text, hint); w.label = Some(hint.into()); w });
            });
            // the keyboard comes to the button after the text
            let e = ui.interact(r, id.with("send"), Sense::click());
            let ready = live && !self.busy() && !self.text.trim().is_empty();
            ui.painter().rect_filled(r, 6.0, if e.hovered() && ready { l.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { l.main });
            icon(ui, r.center(), icons::ARROW_UP, 18.0, Color32::WHITE);
            if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.text), StrokeKind::Inside); }
            send |= named(e, Role::Button, t!("Отправить")).on_hover_text(t!("Отправить Enter, новая строка Shift+Enter")).clicked();
        });
        ui.add_space(8.0);
        let (pic, t) = match (abroad(&self.setup), self.about) {
            (None, _) => (icons::MONITOR, t!("Модель на этом компьютере, наружу ничего не уходит").to_string()),
            (Some(host), About::Data) => (icons::LOCK, t!("На {host} уходят только вопрос и имена объектов", host)),
            (Some(host), About::Code) => (icons::LOCK, t!("На {host} уходят вопрос и текст модуля", host)),
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
            icon(ui, r.center(), pic, 14.0, l.muted);
            ui.add(egui::Label::new(RichText::new(t).size(SMALL).color(l.muted)).wrap());
        });
        if send && live { let t = self.text.clone(); out.extend(self.send(t)) }
        if std::mem::take(&mut self.focus) { ui.memory_mut(|m| m.request_focus(id)); ui.ctx().request_repaint() }
    }
    /// Questions before words or rows leave; drawn over the window.
    pub fn questions(&mut self, ctx: &Context, l: &Look) -> Vec<Act> {
        let Some(w) = self.wish.as_ref().filter(|_| self.open) else { return vec![] };
        let host = abroad(&self.setup);
        let (title, body, yes) = match (w, &host) {
            (Wish::Why(_), Some(host)) => (t!("Отправить строки таблицы?"), t!("Чтобы объяснить результат, модели нужны сами строки. Они уйдут на {host}.", host), t!("Отправить")),
            (Wish::Why(_), None) => (t!("Отправить строки таблицы?"), t!("Чтобы объяснить результат, модели нужны сами строки. Модель работает на этом компьютере, наружу они не уйдут.").into(), t!("Отправить")),
            (Wish::Ask(_), h) => { let host = h.as_deref().unwrap_or(""); (t!("Помощник работает не на этом компьютере"), if self.about == About::Data { t!("На {host} уйдут ваш вопрос и имена объектов конфигурации: документов, полей, регистров. Данные базы не отправляются.", host) } else { t!("На {host} уйдут ваш вопрос и текст открытого модуля. Данные базы не отправляются.", host) }, t!("Согласиться")) }
        };
        let Some(v) = crate::forms::dialog(ctx, l, title, &body, &[(Value::Bool(true), yes.into()), (Value::Bool(false), t!("Отмена").into())]) else { return vec![] };
        self.focus = true;
        ctx.request_repaint();
        match (self.wish.take(), v) {
            (Some(Wish::Ask(t)), Value::Bool(true)) => { self.agreed.extend(self.key()); self.keep(); self.send(t).into_iter().collect() }
            (Some(Wish::Ask(t)), _) => { if self.text.trim().is_empty() { self.text = t } vec![] }
            (Some(Wish::Why(a)), Value::Bool(true)) if !self.busy() => { self.talk.push(Entry { ask: t!("Объяснить").into(), about: self.module.clone(), got: Got::Wait(""), why: Some(a), open: false, chart: None }); vec![Act::Why] }
            _ => vec![],
        }
    }
}

/// A button without a frame: an action under an answer.
fn flat(ui: &mut Ui, l: &Look, i: &str, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(13.0), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 42.0, 32.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, pos2(r.left() + 18.0, r.center().y), i, 16.0, l.muted);
    ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, l.text);
    look::focus(ui, &e, l);
    named(e, Role::Button, label)
}
fn framed(ui: &mut Ui, l: &Look, f: impl FnOnce(&mut Ui)) { Frame::NONE.stroke(Stroke::new(1.0, l.line)).corner_radius(8.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.spacing_mut().item_spacing.y = 0.0; f(ui) }); }
fn note(ui: &mut Ui, l: &Look, pic: &str, t: &str, ink: Color32) {
    let g = ui.painter().layout(t.into(), sans(13.0), l.muted, (ui.available_width() - 48.0).max(40.0));
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 18.0), Sense::hover());
    icon(ui, pos2(r.left() + 20.0, r.center().y), pic, 16.0, ink);
    ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, l.muted);
    named(e, Role::Label, t);
}
/// The rows of an answer in a frame, under them the period and the query.
fn table(ui: &mut Ui, l: &Look, a: &Answer, open: &mut bool) {
    framed(ui, l, |ui| {
        let room = ui.available_width();
        if a.rows.is_empty() { note(ui, l, icons::SEARCH, t!("Ничего не найдено"), l.muted) } else {
            let right = |c: usize| a.right.get(c).copied().unwrap_or(false);
            let size = |ui: &Ui, t: &str, s: f32| ui.painter().layout_no_wrap(t.lines().next().unwrap_or("").into(), sans(s), l.text).size().x + 24.0;
            let need: Vec<f32> = (0..a.columns.len()).map(|c| a.rows.iter().filter_map(|r| r.get(c)).map(|t| size(ui, t, TEXT)).fold(size(ui, &a.columns[c], 13.0), f32::max)).collect();
            let w = widths(&need, &(0..need.len()).map(right).collect::<Vec<_>>(), room);
            let all: f32 = w.iter().sum();
            ScrollArea::horizontal().id_salt("table").auto_shrink([false, true]).show(ui, |ui| {
                let row = |ui: &mut Ui, t: &[String], high: f32, head: bool| {
                    let (r, e) = ui.allocate_exact_size(vec2(all.max(room), high), Sense::hover());
                    if !head { look::rule(ui, r, l) }
                    let (font, ink) = if head { (sans(13.0), l.muted) } else { (sans(TEXT), l.text) };
                    let (mut x, mut cut) = (r.left(), false);
                    for (c, w) in w.iter().enumerate() {
                        let t = t.get(c).map_or("", |t| t.lines().next().unwrap_or(""));
                        let wide = ui.painter().layout_no_wrap(t.into(), font.clone(), ink).size().x;
                        cut |= wide > w - 23.0;
                        text(ui, pos2(if right(c) { x + (w - 12.0 - wide).max(12.0) } else { x + 12.0 }, r.center().y), t, font.clone(), ink, w - 23.0);
                        x += w;
                    }
                    let n = t.join(", ");
                    let e = named(e, Role::Label, &n);
                    if cut { e.on_hover_text(t.join("\n")); }
                };
                row(ui, &a.columns, 30.0, true);
                for r in &a.rows { row(ui, r, CELL, false) }
            });
            if a.more { let (r, _) = ui.allocate_exact_size(vec2(room, 28.0), Sense::hover()); look::rule(ui, r, l); text(ui, pos2(r.left() + 12.0, r.center().y), &t!("Показаны первые {n} {n|строка|строки|строк}", n = a.rows.len()), sans(13.0), l.muted, room - 24.0); }
        }
        if a.query.is_empty() { return }
        let (r, e) = ui.allocate_exact_size(vec2(room, 36.0), Sense::click());
        if e.hovered() { ui.painter().rect_filled(r.shrink(1.0), 7.0, l.hover); }
        look::rule(ui, r, l);
        icon(ui, pos2(r.left() + 20.0, r.center().y), icons::CODE, 16.0, l.muted);
        let t = match &a.period { Some((from, to)) => t!("Запрос, с {from} по {to}", from, to), None => t!("Запрос").into() };
        text(ui, pos2(r.left() + 36.0, r.center().y), &t, sans(13.0), l.muted, room - 72.0);
        icon(ui, pos2(r.right() - 20.0, r.center().y), if *open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, 16.0, l.muted);
        look::focus(ui, &e, l);
        if e.clicked() { *open = !*open }
        let on = *open;
        e.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, &t));
        if on { Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 4, bottom: 10 }).show(ui, |ui| {
            let mut j = egui::text::LayoutJob::default();
            for (n, line) in a.query.lines().enumerate() {
                if n > 0 { j.append("\n", 0.0, egui::TextFormat::simple(look::mono(12.5), l.text)) }
                let mut spans = vec![];
                crate::bsl::query(line, &mut spans);
                let one = crate::edit::job(line, &spans, l, &look::mono(12.5));
                for s in one.sections { j.append(&one.text[s.byte_range.start.0..s.byte_range.end.0], 0.0, s.format) }
            }
            ui.add(egui::Label::new(j).wrap().selectable(true));
            if link(ui, l, icons::COPY, t!("Скопировать")).clicked() { ui.ctx().copy_text(a.query.clone()) }
        }); }
    });
}
/// Widths of columns for this room: what is left goes to the first column of words, what is missing is taken from the widest ones of words.
fn widths(need: &[f32], right: &[bool], room: f32) -> Vec<f32> {
    let mut w: Vec<f32> = need.to_vec();
    let all: f32 = w.iter().sum();
    let words: Vec<usize> = (0..w.len()).filter(|c| !right[*c]).collect();
    if all <= room { if let Some(c) = words.first().copied().or((!w.is_empty()).then_some(0)) { w[c] += room - all } return w }
    let mut over = all - room;
    while over > 0.5 {
        let Some(c) = words.iter().copied().filter(|c| w[*c] > 90.0).max_by(|a, b| w[*a].total_cmp(&w[*b])) else { break };
        let by = (w[c] - 90.0).min(over).min(8.0);
        w[c] -= by;
        over -= by;
    }
    w
}
/// The number a cell shows: `1 234,56` or `1,234.56`.
pub fn number(t: &str) -> Option<Decimal> {
    let mut s: String = t.chars().filter(|c| !c.is_whitespace() && *c != '\'').map(|c| if c == '−' { '-' } else { c }).collect();
    let (dot, comma) = (s.rfind('.'), s.rfind(','));
    match (dot, comma) {
        (Some(d), Some(c)) if d > c => s = s.replace(',', ""),
        (Some(_), Some(_)) => s = s.replace('.', "").replace(',', "."),
        (None, Some(_)) => s = if s.matches(',').count() > 1 { s.replace(',', "") } else { s.replace(',', ".") },
        _ => if s.matches('.').count() > 1 { s = s.replace('.', "") },
    }
    s.parse().ok()
}
/// The rows as a chart: words of a row are its point, each column of numbers a series.
pub fn chart(a: &Answer) -> Option<Chart> {
    let right = |c: usize| a.right.get(c).copied().unwrap_or(false);
    let (nums, words): (Vec<usize>, Vec<usize>) = (0..a.columns.len()).partition(|c| right(*c) && a.rows.iter().any(|r| r.get(*c).and_then(|t| number(t)).is_some()));
    if nums.is_empty() || a.rows.is_empty() { return None }
    let points = a.rows.iter().enumerate().map(|(n, r)| if words.is_empty() { (n + 1).to_string() } else { words.iter().filter_map(|c| r.get(*c)).filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(", ") }).collect();
    let series = nums.iter().enumerate().map(|(n, c)| Series { name: a.columns[*c].clone(), values: a.rows.iter().map(|r| r.get(*c).and_then(|t| number(t))).collect(), sum: n, own: String::new(), key: Default::default() }).collect();
    let mut c = Chart::new("", String::new(), points, series);
    c.sums = nums.iter().map(|c| a.columns[*c].clone()).collect();
    c.still = true;
    Some(c)
}
/// The rows as a document that is saved to a file or printed.
pub fn paper(a: &Answer, title: &str) -> Rc<Obj> {
    let right = |c: usize| a.right.get(c).copied().unwrap_or(false);
    let long = |t: &str| t.chars().count() as f32 * 9.0 + 24.0;
    let cols = Rc::new((0..a.columns.len()).map(|c| a.rows.iter().filter_map(|r| r.get(c)).map(|t| long(t)).fold(long(&a.columns[c]), f32::max).clamp(72.0, 420.0)).collect::<Vec<_>>());
    let font = |size: f32, bold: bool| Some(Font { size, bold, ..Default::default() });
    let one = |t: String, style: Style| Row { cells: [(0, Cell { text: t, style: Rc::new(style), span: (a.columns.len().max(1) - 1, 0), ..Default::default() })].into(), cols: cols.clone(), ..Default::default() };
    let mut rows = vec![one(title.into(), Style { font: font(13.0, true), wrap: true, ..Default::default() })];
    if let Some((from, to)) = &a.period { rows.push(one(t!("Период: с {from} по {to}", from, to), Style { font: font(9.0, false), ..Default::default() })) }
    rows.push(Row { cols: cols.clone(), ..Default::default() });
    let line = |t: &[String], head: bool| Row { cells: (0..a.columns.len()).map(|c| {
        let t = t.get(c).cloned().unwrap_or_default();
        let style = Style { font: font(9.0, head), border: [Some(1); 4], across: right(c).then_some(Align::Right), wrap: true, back: head.then_some([0xf0, 0xf2, 0xf2]), ..Default::default() };
        (c, Cell { value: (right(c) && !head).then(|| number(&t)).flatten().map(Value::Num), text: t, style: Rc::new(style), ..Default::default() })
    }).collect(), cols: cols.clone(), ..Default::default() };
    rows.push(line(&a.columns, true));
    rows.extend(a.rows.iter().map(|r| line(r, false)));
    if a.more { rows.push(one(t!("Показаны первые {n} {n|строка|строки|строк}", n = a.rows.len()), Style { font: font(8.0, false), ..Default::default() })) }
    Rc::new(Obj::Sheet(Sheet::new(Data { rows, ..Default::default() }).into()))
}

// ---- the settings

/// What the page asks its window for.
pub enum Do { Save, Try(Setup) }
/// The page of the settings: of a base for an administrator, or of the configurator on this computer.
pub struct Page { about: About, was: Setup, pub now: Setup, /** What is typed for each place, so that nothing is lost while a person looks around. */ typed: [(String, String); 3], eye: bool, way: Option<Way>, said: Option<Result<String, String>>, pub bad: String }
impl Page {
    pub fn new(about: About, s: Setup) -> Page {
        let mut typed: [(String, String); 3] = Default::default();
        typed[s.place as usize] = (s.url.clone(), s.model.clone());
        Page { about, now: s.clone(), was: s, typed, eye: false, way: None, said: None, bad: String::new() }
    }
    pub fn dirty(&self) -> bool { self.now != self.was }
    pub fn saved(&mut self, r: Result<Setup, String>) { match r { Ok(s) => *self = Page { way: self.way.take(), said: self.said.take(), eye: self.eye, ..Page::new(self.about, s) }, Err(x) => self.bad = x } }
    pub fn trying(&mut self, r: Result<Job, String>) { self.said = None; match r { Ok(j) => self.way = Some(Way::Job(j)), Err(x) => self.said = Some(Err(x)) } }
    fn turn(&mut self, p: Place) {
        if self.now.place == p { return }
        self.typed[self.now.place as usize] = (std::mem::take(&mut self.now.url), std::mem::take(&mut self.now.model));
        self.now.place = p;
        (self.now.url, self.now.model) = self.typed[p as usize].clone();
        // a key is of one server only
        self.now.key.clear();
        self.now.has_key = self.was.has_key && self.was.place == p;
        self.said = None;
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look) -> Option<Do> {
        let mut out = None;
        if let Some(w) = &self.way {
            match w.state() { State::Busy(_) => ui.ctx().request_repaint_after(LOOK), State::Fault(x) => (self.way, self.said) = (None, Some(Err(x))), State::Words(t) => (self.way, self.said) = (None, Some(Ok(t))), _ => (self.way, self.said) = (None, Some(Ok(String::new()))) }
        }
        ui.label(RichText::new(t!("ИИ-помощник")).font(bold(20.0)));
        ui.add_space(12.0);
        ScrollArea::vertical().id_salt("helper settings").auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(640.0f32.min(ui.available_width() - 12.0));
            let base = self.about == About::Data;
            toggle(ui, l, &mut self.now.on, t!("Включить помощника"), if base { t!("Сначала он выключен. Включает только администратор") } else { t!("Сначала он выключен. Настройка действует на этом компьютере") });
            line(ui, l);
            ui.add_space(14.0);
            ui.label(t!("Где работает модель"));
            ui.add_space(8.0);
            for (p, i, t, n) in [
                (Place::Here, icons::MONITOR, t!("На этом компьютере"), t!("Ollama, llama.cpp или другая местная модель. Наружу ничего не уходит")),
                (Place::Claude, icons::CLOUD, "Claude", if base { t!("Ключ вводите вы сами, он хранится в базе") } else { t!("Ключ вводите вы сами, он хранится на этом компьютере") }),
                (Place::Other, icons::SERVER, t!("Другой сервер"), t!("Адрес, совместимый с OpenAI, и название модели")),
            ] { if card(ui, l, i, t, n, self.now.place == p).clicked() { self.turn(p) } ui.add_space(8.0) }
            self.server(ui, l);
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                if self.dirty() {
                    if main_button(ui, l, icons::CHECK, t!("Сохранить"), "Ctrl+S").clicked() || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) { self.bad.clear(); out = Some(Do::Save) }
                }
                if self.way.is_some() { if plain_button(ui, l, icons::SQUARE, t!("Остановить"), "").clicked() { if let Some(w) = self.way.take() { w.stop() } } }
                else if plain_button(ui, l, icons::PLAY, t!("Проверить связь"), t!("Модели уйдёт короткий вопрос без ваших данных")).clicked() { out = Some(Do::Try(self.now.clone())) }
                if self.dirty() && flat(ui, l, icons::UNDO_2, t!("Не сохранять")).clicked() { let was = self.was.clone(); *self = Page::new(self.about, was) }
            });
            if !self.bad.is_empty() { ui.add_space(6.0); crate::object::error(ui, l, &self.bad) }
            match &self.said {
                Some(Err(x)) => { ui.add_space(6.0); crate::object::error(ui, l, x) }
                Some(Ok(t)) => { ui.add_space(6.0); ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(20.0, 24.0), Sense::hover()); icon(ui, r.center(), icons::CIRCLE_CHECK, 16.0, l.acc); ui.add(egui::Label::new(if t.is_empty() { t!("Модель отвечает").to_string() } else { t!("Модель отвечает: {t}", t) }).wrap()); }); }
                None => if self.way.is_some() { ui.add_space(6.0); ui.label(RichText::new(t!("Жду ответа…")).color(l.muted)); }
            }
            ui.add_space(14.0);
            line(ui, l);
            // the configurator sends no rows at all
            if base { toggle(ui, l, &mut self.now.explain, t!("Разрешить объяснять результат"), t!("Тогда модели уходят и строки таблицы. Каждый раз спрашивает согласия")); line(ui, l) }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                icon(ui, r.center(), icons::LOCK, 14.0, l.muted);
                ui.add(egui::Label::new(RichText::new(if base { t!("Помощник только читает с правами пользователя и ничего не пишет в базу") } else { t!("Помощник только предлагает правку. В модуль она попадёт, когда вы её примете") }).size(13.0).color(l.muted)).wrap());
            });
            ui.add_space(24.0);
        });
        out
    }
    fn server(&mut self, ui: &mut Ui, l: &Look) {
        let p = self.now.place;
        ui.add_space(4.0);
        if p != Place::Claude { field(ui, l, "helper-url", t!("Адрес"), if p == Place::Here { "http://localhost:11434" } else { "https://ai.example.ru" }, &mut self.now.url, None) }
        field(ui, l, "helper-model", t!("Модель"), t!("Название модели, как его знает сервер"), &mut self.now.model, None);
        if p != Place::Here { field(ui, l, "helper-key", t!("Ключ"), if self.now.has_key { t!("сохранён") } else { t!("Ключ доступа к серверу") }, &mut self.now.key, Some(&mut self.eye)) }
    }
}
fn line(ui: &mut Ui, l: &Look) { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover()); look::rule(ui, r, l) }
fn field(ui: &mut Ui, l: &Look, id: &str, label: &str, hint: &str, t: &mut String, eye: Option<&mut bool>) {
    look::caption(ui, l, label);
    ui.add_space(2.0);
    let shut = eye.as_ref().is_some_and(|e| !**e);
    let e = ui.add(egui::TextEdit::singleline(t).id(Id::unique(id)).password(shut).hint_text(RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY).margin(Margin { left: 10, right: if eye.is_some() { 40 } else { 10 }, top: 7, bottom: 7 }));
    e.widget_info(|| { let mut w = egui::WidgetInfo::text_edit(true, "", if shut { "" } else { t.as_str() }, hint); w.label = Some(label.into()); w });
    if let Some(eye) = eye {
        let at = Rect::from_center_size(pos2(e.rect.right() - 18.0, e.rect.center().y), vec2(32.0, 32.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| if icon_button(ui, l, if *eye { icons::EYE_OFF } else { icons::EYE }, if *eye { t!("Скрыть ключ") } else { t!("Показать ключ") }, false).clicked() { *eye = !*eye });
    }
    ui.add_space(8.0);
}
/// A switch at the right of its words and what they mean.
fn toggle(ui: &mut Ui, l: &Look, on: &mut bool, label: &str, more: &str) {
    let g = ui.painter().layout(more.into(), sans(13.0), l.muted, (ui.available_width() - 60.0).max(80.0));
    let (r, mut e) = ui.allocate_exact_size(vec2(ui.available_width(), 45.0 + g.size().y), Sense::click());
    if e.clicked() { *on = !*on; e.mark_changed() }
    text(ui, pos2(r.left(), r.top() + 22.0), label, sans(TEXT), l.text, r.width() - 60.0);
    ui.painter().galley(pos2(r.left(), r.top() + 34.0), g, l.muted);
    let b = Rect::from_min_size(pos2(r.right() - 40.0, r.top() + 14.0), vec2(40.0, 22.0));
    let k = ui.ctx().animate_bool_with_time(e.id, *on, 0.12);
    ui.painter().rect(b, 11.0, l.bg.lerp_to_gamma(l.main, k), Stroke::new(1.0, l.ctl.lerp_to_gamma(l.main, k)), StrokeKind::Inside);
    ui.painter().circle_filled(pos2(b.left() + 11.0 + 18.0 * k, b.center().y), 7.0 + k, l.ctl.lerp_to_gamma(Color32::WHITE, k));
    if e.has_focus() { ui.painter().rect_stroke(b.expand(3.0), 14.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let y = *on;
    e.widget_info(|| egui::WidgetInfo::selected(Role::CheckBox, true, y, label));
}
/// One of the places, as a card.
fn card(ui: &mut Ui, l: &Look, i: &str, label: &str, more: &str, on: bool) -> Response {
    let g = ui.painter().layout(more.into(), sans(13.0), l.muted, (ui.available_width() - 56.0).max(80.0));
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0 + g.size().y), Sense::click());
    ui.painter().rect(r, 8.0, if on { l.sel } else if e.hovered() { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, if on { l.acc } else { l.line }), StrokeKind::Inside);
    icon(ui, pos2(r.left() + 22.0, r.center().y), i, 18.0, l.muted);
    text(ui, pos2(r.left() + 41.0, r.top() + 21.0), label, sans(TEXT), l.text, r.width() - 56.0);
    ui.painter().galley(pos2(r.left() + 41.0, r.top() + 32.0), g, l.muted);
    look::focus(ui, &e, l);
    e.widget_info(|| egui::WidgetInfo::selected(Role::RadioButton, true, on, label));
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_and_numbers() {
        let at = |place, url: &str| abroad(&Setup { place, url: url.into(), ..Default::default() });
        for (u, h) in [("", None), ("http://localhost:11434", None), ("http://127.0.0.1:1/v1", None), ("http://[::1]:80", None), ("http://ai.example.ru:80/v1", Some("ai.example.ru"))] { assert_eq!(at(Place::Here, u).as_deref(), h, "{u}") }
        assert_eq!(at(Place::Claude, "").as_deref(), Some("api.anthropic.com"));
        assert_eq!(at(Place::Other, "https://u:p@ai.example.ru/v1").as_deref(), Some("ai.example.ru"));
        for (t, n) in [("1\u{a0}234,5", "1234.5"), ("-12", "-12"), ("1,234.56", "1234.56"), ("1.234,56", "1234.56"), ("1,234,567", "1234567")] { assert_eq!(number(t).unwrap().to_string(), n) }
        assert_eq!(number("Кольцо"), None);
        assert_eq!(widths(&[100.0, 50.0], &[false, true], 200.0), [150.0, 50.0]);
        assert!((widths(&[300.0, 100.0], &[false, true], 250.0)[0] - 150.0).abs() < 1.0);
    }
}
