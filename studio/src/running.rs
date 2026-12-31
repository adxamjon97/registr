//! A running business process as its people see it: the map with what is passed, the story beside it, the task that is to be done here. The mockup is `docs/sxema.html`, its second tab.
use crate::flow::{self, Canvas, Did, Marks};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon, line, main_button, plain_button, sans};
use crate::order::Obj;
use eframe::egui::{self, Align, Color32, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::interp::Interp;
use registr::meta::Kind;
use registr::route::Step;
use registr::route_story::{Row, State, Story, Teller};
use registr::value::{DAY, date_text, now};
use std::time::{Duration, Instant};

/// Others work on the process too: it is asked again after this time.
const AGAIN: Duration = Duration::from_secs(4);
pub struct Running {
    teller: Teller, name: String, story: Story, canvas: Canvas,
    /// The chosen block, and its line in the story.
    on: Option<usize>, row: Option<usize>, reveal: bool,
    /// Whom the map names, by the numbers of points.
    subs: Vec<String>, steps: Vec<Step>, read: Option<Instant>, choose: bool,
    /// A thing to open; what to say; a task was executed, and modules may have asked for something.
    pub go: Option<Obj>, pub note: Option<String>, pub done: bool,
}
/// The process to show for a card: that of a process or of a task. A task is asked for once.
pub fn way(ui: &Ui, i: &Interp, (m, id): Obj) -> Option<Obj> {
    match i.cfg.objects[m].kind {
        Kind::Process => i.has_map(m).then_some((m, id)),
        Kind::Task => {
            let key = Id::unique(("way of a task", m, id));
            if let Some(x) = ui.data(|d| d.get_temp::<Option<Obj>>(key)) { return x }
            let x = i.process_of(m, &id);
            ui.data_mut(|d| d.insert_temp(key, x));
            x
        }
        _ => None,
    }
}
/// How long something lasts, in words.
fn long(s: i64) -> String {
    match s.max(0) { s if s < 60 => t!("меньше минуты").into(), s if s < 3600 => t!("{n} {n|минута|минуты|минут}", n = s / 60), s if s < 2 * DAY => t!("{n} {n|час|часа|часов}", n = s / 3600), s => t!("{n} {n|день|дня|дней}", n = s / DAY) }
}
/// A time of today, or a day with a time.
fn when(t: i64, now: i64) -> String { if t.div_euclid(DAY) == now.div_euclid(DAY) { date_text(t, "HH:mm") } else { format!("{} {}", look::day(t), date_text(t, "HH:mm")) } }
/// The second line of the story; true: the term is over.
fn detail(r: &Row, now: i64) -> (String, bool) {
    let late = r.state == State::Now && r.term != 0 && r.term < now;
    let time = match r.state {
        State::Next => return (t!("в очереди").into(), false),
        State::Now if late => t!("просрочено, срок {t}", t = when(r.term, now)),
        State::Now if r.term != 0 => t!("срок {t}", t = when(r.term, now)),
        State::Now if r.at != 0 => long(now - r.at),
        _ if r.at != 0 => when(r.at, now),
        _ => String::new(),
    };
    ([r.who.as_str(), &time].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "), late)
}
fn title(r: &Row) -> String { format!("{}{}{}", r.title, r.answer.as_ref().map(|a| format!(" {a}")).unwrap_or_default(), if r.times > 1 { format!(" ×{}", r.times) } else { String::new() }) }

impl Running {
    pub fn open(i: &Interp, (m, id): Obj) -> Result<Running, String> {
        let teller = i.teller(m, id).map_err(|x| x.to_string())?;
        let story = i.story(&teller).map_err(|x| x.to_string())?;
        let subs = i.route(m).map(|r| r.0.points.iter().map(|p| match p.step { Step::Action => t!("Выполняет Registr").into(), Step::Condition | Step::Switch => p.hint.clone(), Step::Task | Step::Nested => i.addressed(p), _ => String::new() }).collect()).unwrap_or_default();
        Ok(Running { teller, name: registr::ui::title(i, m), story, canvas: Canvas::default(), on: None, row: None, reveal: false, subs, steps: i.route(m).map(|r| r.0.points.iter().map(|p| p.step).collect()).unwrap_or_default(), read: Some(Instant::now()), choose: false, go: None, note: None, done: false })
    }
    pub fn process(&self) -> Obj { (self.teller.process, self.teller.id) }
    #[cfg(test)]
    pub fn chosen(&self) -> (Option<usize>, Option<usize>) { (self.on, self.row) }
    #[cfg(test)]
    pub fn states(&self) -> Vec<State> { self.story.rows.iter().map(|r| r.state).collect() }
    pub fn title(&self) -> &str { &self.story.title }
    /// Something may have changed: it is read before it is drawn.
    pub fn again(&mut self) { self.read = None }
    fn look(&mut self, i: &Interp) {
        if self.read.is_some_and(|t| t.elapsed() < AGAIN) { return }
        self.read = Some(Instant::now());
        match i.story(&self.teller) {
            Ok(s) => if s != self.story {
                // lines may move: the block keeps its choice
                self.story = s;
                self.row = self.on.and_then(|p| self.of_point(p));
            },
            Err(x) => self.note = Some(x.to_string()),
        }
    }
    /// The last line of a point: a way may lead to it again.
    fn of_point(&self, p: usize) -> Option<usize> { self.story.rows.iter().rposition(|r| r.point == p) }
    fn stand(&mut self, n: usize) { if let Some(r) = self.story.rows.get(n) { (self.on, self.row, self.reveal) = (Some(r.point), Some(n), true) } }
    fn step(&mut self, by: isize) {
        let last = self.story.rows.len().saturating_sub(1);
        // the first press goes to what is done now
        let n = match self.row { Some(n) => n.saturating_add_signed(by).min(last), None => self.story.rows.iter().position(|r| r.state == State::Now).unwrap_or(0) };
        self.stand(n)
    }
    fn execute(&mut self, i: &Interp, (m, id): Obj) {
        self.note = Some(match i.do_task(m, id) { Ok(()) => t!("Задача выполнена").into(), Err(x) => x.to_string() });
        self.done = true;
        self.again()
    }
    fn mine(&mut self, i: &Interp) { match &self.story.mine[..] { [] => self.note = Some(t!("В этом процессе нет вашей открытой задачи").into()), [x] => { let x = x.0; self.execute(i, x) } _ => self.choose = true } }
    pub fn keys(&mut self, ctx: &Context, i: &Interp) {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::NONE, Key::F5) { self.again() }
        if hit(Modifiers::COMMAND, Key::Enter) { self.mine(i) }
        for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1)] { if hit(Modifiers::NONE, k) { self.step(by) } }
        // a button that has the focus is pressed by Enter itself
        if ctx.memory(|m| m.focused().is_none()) && hit(Modifiers::NONE, Key::Enter) { self.go = self.row.and_then(|n| self.story.rows.get(n)?.task) }
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        self.look(i);
        ui.ctx().request_repaint_after(AGAIN);
        let id = Id::unique(("running", self.teller.process, self.teller.id));
        let plain = Frame::NONE.fill(l.bg);
        Panel::top(id.with("head")).exact_size(48.0).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(12, 8))).show(ui, |ui| self.head(ui, l, i));
        Panel::bottom(id.with("foot")).exact_size(28.0).show_separator_line(false).frame(Frame::NONE.fill(l.side).inner_margin(Margin::symmetric(12, 0))).show(ui, |ui| self.foot(ui, l));
        let wide = (ui.available_width() * 0.45).min(320.0);
        Panel::right(id.with("story")).exact_size(wide).resizable(false).show_separator_line(false).frame(plain).show(ui, |ui| self.tell(ui, l));
        egui::CentralPanel::default().frame(plain).show(ui, |ui| {
            let Some((r, _)) = i.route(self.teller.process) else { return };
            let around = ui.max_rect();
            let who = |k: usize| if self.subs[k].is_empty() { self.story.rows.iter().rfind(|x| x.point == k && !matches!(r.points[k].step, Step::Condition | Step::Switch)).map(|x| x.who.clone()).unwrap_or_default() } else { self.subs[k].clone() };
            let did = self.canvas.show(ui, l, id, r, &Marks { on: self.on, line: None, bad: &[], stand: Some(&self.story.stand), sub: &who, edit: false });
            ui.painter().hline(around.x_range(), around.top(), Stroke::new(1.0, l.line));
            for d in did { match d { Did::Point(k) => { (self.on, self.row, self.reveal) = (Some(k), self.of_point(k), true) } Did::Free => (self.on, self.row) = (None, None), _ => {} } }
        });
    }
    fn head(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        ui.horizontal(|ui| {
            let (mine, open) = (t!("Моя задача выполнена"), self.story.subject.map(|s| if i.cfg.objects[s.0].kind == Kind::Document { t!("Открыть документ") } else { t!("Открыть предмет") }));
            let right = look::button_width(ui, mine) + 40.0 + open.map_or(0.0, |t| look::button_width(ui, t) + 40.0);
            look::title(ui, &self.name, right);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let live = !self.story.mine.is_empty();
                let mut e = ui.add_enabled_ui(live, |ui| main_button(ui, l, icons::CHECK, mine, "")).inner;
                e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, live, mine));
                e = if live { e.on_hover_text("Ctrl+Enter") } else { e.on_disabled_hover_text(t!("В этом процессе нет вашей открытой задачи")) };
                let menu = egui::Popup::default_response_id(&e);
                if e.clicked() { self.mine(i) }
                if std::mem::take(&mut self.choose) { egui::Popup::open_id(ui.ctx(), menu) }
                let mut hit = None;
                egui::Popup::from_response(&e).id(menu).open_memory(None).width(260.0).show(|ui| for (x, t) in &self.story.mine { if line(ui, l, Line { icon: icons::CHECK, label: t, ..Default::default() }).clicked() { hit = Some(*x); ui.close() } });
                if let Some(x) = hit { self.execute(i, x) }
                if let (Some(t), Some(x)) = (open, self.story.subject) { if plain_button(ui, l, icons::FILE_TEXT, t, "").clicked() { self.go = Some(x) } }
            });
        });
    }
    /// Where the process is now, in one line.
    fn now(&self) -> String {
        if self.story.over { return t!("Завершён").into() }
        let v: Vec<&Row> = self.story.rows.iter().filter(|r| r.state == State::Now).collect();
        let Some(r) = v.first() else { return t!("Не начат").into() };
        let mut t = [title(r), r.who.clone(), if r.at == 0 { String::new() } else { long(now() - r.at) }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        if v.len() > 1 { t = t!("{t} и ещё {n}", t, n = v.len() - 1) }
        t!("Сейчас: {t}", t)
    }
    fn foot(&self, ui: &mut Ui, l: &Look) {
        let r = ui.max_rect();
        ui.painter().hline(r.expand(12.0).x_range(), r.top(), Stroke::new(1.0, l.line));
        let begun = if self.story.started == 0 { String::new() } else { t!("Начат: {t}", t = format!("{} {}", look::day(self.story.started), date_text(self.story.started, "HH:mm"))) };
        let g = ui.painter().layout_no_wrap(begun.clone(), sans(SMALL), l.muted);
        let w = g.size().x;
        ui.painter().galley(pos2(r.right() - w, r.center().y - g.size().y / 2.0), g, l.muted);
        let now = self.now();
        icon(ui, pos2(r.left() + 7.0, r.center().y), if self.story.over { icons::CIRCLE_CHECK } else { icons::CLOCK }, 14.0, l.muted);
        look::text(ui, pos2(r.left() + 20.0, r.center().y), &now, sans(SMALL), l.muted, r.width() - w - 40.0);
        look::named(ui.allocate_rect(r, Sense::hover()), egui::Role::Status, &format!("{now}. {begun}"));
    }
    fn tell(&mut self, ui: &mut Ui, l: &Look) {
        ui.painter().hline(ui.max_rect().x_range(), ui.max_rect().top(), Stroke::new(1.0, l.line));
        ui.painter().vline(ui.max_rect().left() + 0.5, ui.max_rect().y_range(), Stroke::new(1.0, l.line));
        let (mut hit, mut open) = (None, None);
        ScrollArea::vertical().id_salt("story").auto_shrink(false).show(ui, |ui| Frame::NONE.inner_margin(Margin { left: 16, right: 12, top: 12, bottom: 16 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
                icon(ui, r.center(), if self.story.subject.is_some() { icons::FILE_TEXT } else { icons::WORKFLOW }, 18.0, l.acc);
                ui.add(egui::Label::new(RichText::new(&self.story.title).font(bold(15.0))).truncate());
            });
            if !self.story.about.is_empty() { ui.add(egui::Label::new(RichText::new(&self.story.about).size(13.0).color(l.muted)).truncate()); }
            ui.add_space(12.0);
            let now = now();
            for (n, r) in self.story.rows.iter().enumerate() {
                let (sub, late) = detail(r, now);
                let ink = if r.state == State::Next { l.muted } else { l.text };
                let wide = ui.available_width() - 26.0;
                let head = title(r);
                let lay = |t: &str, f, c: Color32, rows| { let mut j = egui::text::LayoutJob::simple(t.into(), f, c, wide - 6.0); j.wrap.max_rows = rows; ui.painter().layout_job(j) };
                let (a, b) = (lay(&head, bold(TEXT), ink, 2), lay(&sub, sans(13.0), if late { l.err } else { ink }, 2));
                let (ah, bh) = (a.size().y, b.size().y);
                let (rect, e) = ui.allocate_exact_size(vec2(ui.available_width(), ah + bh + 18.0), Sense::click());
                let at = egui::Rect::from_min_max(rect.min + vec2(-6.0, 0.0), rect.max - vec2(0.0, 2.0));
                let on = self.row == Some(n);
                if on || e.hovered() { ui.painter().rect_filled(at, 6.0, if on { l.sel } else { l.hover }); }
                let top = rect.top() + 6.0;
                let x = rect.left() + 8.0;
                if n + 1 < self.story.rows.len() { ui.painter().vline(x, top + ah / 2.0 + 11.0..=rect.bottom() + 3.0, Stroke::new(1.5, l.line)); }
                let (pic, c) = match r.state { State::Done if r.answer.is_some() => (icons::GIT_BRANCH, l.acc), State::Done => (icons::CIRCLE_CHECK, l.acc), State::Now => (icons::CLOCK, l.warn), State::Next => (self.sign(r), l.muted) };
                icon(ui, pos2(x, top + ah / 2.0), pic, 17.0, c);
                ui.painter().galley(pos2(rect.left() + 26.0, top), a, ink);
                ui.painter().galley(pos2(rect.left() + 26.0, top + ah), b, ink);
                look::focus(ui, &e, l);
                if on && self.reveal { e.scroll_to_me(None) }
                if e.clicked() || e.gained_focus() { hit = Some(n) }
                if e.double_clicked() || on && e.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { open = r.task }
                let word = match r.state { State::Done => t!("Готово"), State::Now => t!("Сейчас"), State::Next => "" };
                look::named(e, egui::Role::Button, &[word, &head, &sub].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "));
            }
        }));
        self.reveal = false;
        if let Some(n) = hit { self.stand(n); self.reveal = false }
        if open.is_some() { self.go = open }
    }
    fn sign(&self, r: &Row) -> &'static str { flow::sign(self.steps.get(r.point).copied().unwrap_or(Step::Task)) }
}
