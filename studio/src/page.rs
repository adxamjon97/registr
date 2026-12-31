//! A page of blocks as a user sees it: a grid of 12 columns, two in a row or one, by the width of the window. The mockup is `docs/sahifa.html`, what a page is made of is `registr::pageboard`.
//! Blocks find their data in a thread, each one is shown as soon as it is ready. The constructor is `page/edit.rs`.
use crate::chart::{Did as On, Pane, Show, Sight};
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, caption, icon, icon_button, line, link, sans, text};
use crate::map::Map;
use crate::project;
use crate::report::Cook;
use eframe::egui::{self, Align, Color32, Context, CursorIcon, Frame, Id, Layout, Margin, Popup, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::chart::{Chart, View, exact};
use registr::interp::Interp;
use registr::map_field::Shown;
use registr::pageboard::{Block, Data, From, Kept, Loader, Origin, Page, Press, TIME, What, areas};
use registr::picture::Image;
use registr::report::{Plain, Span, Unit};
use registr::users::Login;
use registr::value::{date_text, now};
use std::rc::Rc;
use std::time::{Duration, Instant};
mod edit;
use edit::Edit;

/// What the window around has to do.
#[derive(Clone, PartialEq, Debug)]
pub enum Go { Thing(usize, [u8; 16]), Report(usize, String, Span), List(usize), New(usize), /** Another page by its number among those of the user, `None`: the usual first page. */ Turn(Option<usize>), /** An empty page to be made. */ Fresh, /** Pages were changed: the one with this key is to be seen. */ Again(String) }
/// How blocks stand: 12 columns, two in a row, one under another.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cols { Wide, Two, One }
impl Cols {
    pub fn by(w: f32) -> Cols { if w < 560.0 { Cols::One } else if w < 860.0 { Cols::Two } else { Cols::Wide } }
    fn of(self, w: u8) -> u8 { match (self, w) { (Cols::Wide, w) => w, (Cols::Two, 3 | 6) => 6, _ => 12 } }
}
const GAP: f32 = 12.0;
/// Lines of a list that are seen on the page.
const LINES: usize = 10;

/// What is seen of a block now. `data` stay while newer ones are looked for.
#[derive(Default)]
struct See { data: Option<Data>, fault: Option<String>, waits: Option<u64>, since: Option<Instant>, due: bool, pane: Option<Pane>, map: Map, shown: Shown, picture: Option<Result<Rc<Image>, String>> }
pub struct Board { /** A kiosk: nobody turns or changes pages. */ pub fixed: bool, pub key: String, pub origin: Origin, pub page: Page, /** Why the page is not seen. */ fault: Option<String>, span: Span, seen: Vec<See>, loader: Option<Loader>, at: i64, lang: &'static str, edit: Option<Box<Edit>>, pub go: Option<Go>, pub note: Option<String>, count: u64, /** The pass it was drawn in the last time. */ drawn: u64 }

/// The title of the first tab: with other pages or the right to make them it is a menu.
pub fn heading(ui: &mut Ui, l: &Look, i: &Interp, title: &str, pages: &[Kept], at: Option<&str>, room: f32) -> Option<Go> {
    let make = i.is_admin();
    if pages.is_empty() && !make { ui.label(RichText::new(title).font(bold(20.0))); return None }
    let g = { let mut j = egui::text::LayoutJob::simple_singleline(title.into(), bold(20.0), l.text); j.wrap = egui::text::TextWrapping::truncate_at_width((room - 28.0).max(60.0)); ui.painter().layout_job(j) };
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 32.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    let side = g.size().x;
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, l.text);
    icon(ui, pos2(r.left() + side + 14.0, r.center().y + 1.0), icons::CHEVRON_DOWN, 16.0, l.muted);
    look::focus(ui, &e, l);
    let name = title.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Страница: {name}", name)));
    let mut go = None;
    Popup::menu(&e).width(300.0).show(|ui| {
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            if line(ui, l, Line { icon: icons::HOUSE, label: t!("Начальная страница"), on: at.is_none(), ..Default::default() }).clicked() { go = Some(Go::Turn(None)) }
            for (n, k) in pages.iter().enumerate() { if line(ui, l, Line { icon: if k.page.is_ok() { icons::LAYOUT_DASHBOARD } else { icons::TRIANGLE_ALERT }, label: &title_of(i, k), on: at == Some(&*k.key), ..Default::default() }).clicked() { go = Some(Go::Turn(Some(n))) } }
        });
        if make {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
            look::rule(ui, r.translate(vec2(0.0, 2.0)), l);
            if line(ui, l, Line { icon: icons::PLUS, label: t!("Создать страницу"), ..Default::default() }).clicked() { go = Some(Go::Fresh) }
        }
        if go.is_some() { ui.close() }
    });
    go
}
pub fn title_of(i: &Interp, k: &Kept) -> String { match &k.page { Ok(p) if !p.name.trim().is_empty() => i.said(&p.name), _ => k.key.trim_start_matches(registr::pageboard::PREFIX).replace('_', " ") } }
/// The unit a comparison is with.
fn before(u: Unit) -> &'static str { match u { Unit::Day => t!("днём раньше"), Unit::Week => t!("неделей раньше"), Unit::Month => t!("месяцем раньше"), Unit::Quarter => t!("кварталом раньше"), Unit::Year => t!("годом раньше"), Unit::Free => t!("прежде") } }
/// How a number has changed: the sign, the words.
fn change(now: Option<registr::Decimal>, was: Option<registr::Decimal>, u: Unit) -> Option<(i8, String)> {
    let (now, was, when) = (now.unwrap_or_default(), was.unwrap_or_default(), before(u));
    if now == was { return Some((0, t!("как {when}", when))) }
    if was.is_zero() { return Some((0, t!("раньше не было").into())) }
    let part = ((now - was) / was.abs() * registr::Decimal::ONE_HUNDRED).round_dp(1);
    let p = format!("{}\u{a0}%", exact(if part.abs() >= 10.into() { part.abs().round() } else { part.abs() }));
    Some(if now > was { (1, t!("на {p} больше, чем {when}", p, when)) } else { (-1, t!("на {p} меньше, чем {when}", p, when)) })
}
/// What a block of this kind looks like in the palette.
pub fn sign(w: What) -> &'static str { match w { What::Number => icons::HASH, What::Chart => icons::CHART_COLUMN, What::Rank => icons::CHART_BAR, What::List => icons::LIST, What::Buttons => icons::MOUSE_POINTER_CLICK, What::Map => icons::MAP, What::Text => icons::TYPE, What::Picture => icons::IMAGE } }

impl Board {
    pub fn open(k: Kept) -> Board {
        let (page, fault) = match k.page { Ok(p) => (p, None), Err(x) => (Page::default(), Some(x)) };
        let mut b = Board { fixed: false, key: k.key, origin: k.origin, span: Span::of(page.unit, now()), page, fault, seen: vec![], loader: None, at: 0, lang: registr::tr::code(), edit: None, go: None, note: None, count: 0, drawn: 0 };
        b.again();
        b
    }
    /// All data anew; what is seen stays until then.
    pub fn again(&mut self) {
        if let Some(x) = &mut self.loader { x.forget() }
        self.seen.resize_with(self.page.blocks.len(), See::default);
        for s in &mut self.seen { (s.due, s.waits, s.since) = (true, None, None) }
        (self.at, self.lang) = (now(), registr::tr::code());
    }
    /// Something is still looked for.
    pub fn busy(&self) -> bool { self.seen.iter().any(|s| s.due || s.waits.is_some()) }
    pub fn unsaved(&self) -> bool { self.edit.as_ref().is_some_and(|e| e.was != self.page) }
    fn put(&mut self, n: usize, r: Result<Data, String>) {
        let (b, s) = (&self.page.blocks[n], &mut self.seen[n]);
        (s.waits, s.since) = (None, None);
        match r {
            Err(x) => { s.fault = Some(x); s.data = None; s.pane = None }
            Ok(d) => {
                s.fault = None;
                match &d {
                    Data::Chart(c) => {
                        let view = View { form: Some(c.form), stacked: c.stacked, share: c.share, ..Default::default() };
                        self.count += 1;
                        let c: Chart = Chart { title: String::new(), ..(**c).clone() };
                        s.pane = Some(Pane::new(format!("{}", self.count), c, Sight { show: Show::Chart, view: view.clone() }));
                        if let Some(p) = &mut s.pane { (p.asked, p.sign) = (Some(view), sign(b.what)) }
                    }
                    Data::Map(v) => s.shown = Shown { values: areas(v), labels: true, ..Default::default() },
                    _ => {}
                }
                s.data = Some(d)
            }
        }
    }
    /// Orders what is due, takes what is ready.
    fn tick(&mut self, ctx: &Context, i: &Interp, cook: &Cook) {
        if self.lang != registr::tr::code() { self.again() }
        for n in 0..self.seen.len() {
            if !self.seen[n].due { continue }
            let b = self.page.blocks[n].clone();
            if !b.what.asks() || b.from == From::None { self.seen[n].due = false; self.put(n, Ok(Data::None)); continue }
            self.seen[n].since.get_or_insert_with(Instant::now);
            if cook.alone() {
                // one of them in a frame: the window is drawn between them
                self.seen[n].due = false;
                let r = i.block_data(&b, self.span, TIME).map_err(|x| x.text.to_string());
                self.put(n, r);
                ctx.request_repaint();
                break
            }
            let x = self.loader.get_or_insert_with(|| { let c = ctx.clone(); Loader::start(&i.cfg.root, cook.base(), Login::Pass(i.pass()), move || c.request_repaint()) });
            self.seen[n].due = false;
            self.seen[n].waits = Some(x.ask(b, self.span));
        }
        while let Some((k, r)) = self.loader.as_mut().and_then(Loader::take) { if let Some(n) = self.seen.iter().position(|s| s.waits == Some(k)) { self.put(n, r) } }
        if self.busy() { ctx.request_repaint_after(Duration::from_millis(300)) }
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, cook: &Cook, pages: &[Kept]) {
        // a person comes back from a document: the numbers may be others
        let pass = ui.ctx().cumulative_pass_nr();
        if self.drawn > 0 && pass > self.drawn + 1 && self.edit.is_none() { self.again() }
        self.drawn = pass;
        self.tick(&ui.ctx().clone(), i, cook);
        if self.edit.is_some() { return self.construct(ui, l, i) }
        Frame::NONE.inner_margin(Margin { left: 20, right: 0, top: 12, bottom: 0 }).show(ui, |ui| {
            self.head(ui, l, i, pages);
            ui.add_space(8.0);
            if let Some(x) = &self.fault {
                ui.add_space(8.0);
                ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover()); icon(ui, r.center(), icons::TRIANGLE_ALERT, 16.0, l.err); ui.add(egui::Label::new(RichText::new(x).color(l.err)).wrap()); });
                if self.origin != Origin::Config && i.is_admin() && link(ui, l, icons::TRASH_2, if self.origin == Origin::Changed { t!("Вернуть страницу конфигурации") } else { t!("Удалить страницу") }).clicked() { self.remove(i) }
                return
            }
            ScrollArea::vertical().id_salt(("page", &self.key)).auto_shrink(false).show(ui, |ui| {
                let w = ui.available_width() - 20.0;
                let blocks: Vec<usize> = (0..self.page.blocks.len()).filter(|n| i.is_for(&self.page.blocks[*n].roles)).collect();
                if blocks.is_empty() { ui.add_space(24.0); ui.label(RichText::new(t!("На странице пока нет блоков")).color(l.muted)); return }
                self.stage(ui, l, i, w, Cols::by(w), &blocks);
                ui.add_space(20.0);
            });
        });
    }
    fn head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, pages: &[Kept]) {
        let whole = ui.available_width() - 20.0;
        let title = if self.fault.is_some() { t!("Страница").to_string() } else { i.said(&self.page.name) };
        let today = Span::of(self.span.unit, now()) == self.span && self.span.unit == Unit::Day;
        let when = if today { t!("Сегодня").to_string() } else { self.span.text() };
        let small = whole < 440.0;
        let wide = if small { 32.0 } else { look::button_width(ui, &when) + 24.0 };
        let admin = i.is_admin() && !self.fixed;
        let told = t!("Обновлено {time}", time = date_text(self.at, "HH:mm"));
        let side = ui.painter().layout_no_wrap(told.clone(), sans(SMALL), l.muted).size().x + 8.0;
        let need = wide + 48.0 + if admin { 40.0 } else { 0.0 };
        ui.horizontal(|ui| {
            // the time gives way first, then the words are only at the pointer
            let words = whole - need - side > 260.0;
            if self.fixed { ui.add(egui::Label::new(RichText::new(&title).font(bold(20.0))).truncate()); }
            else if let Some(g) = heading(ui, l, i, &title, pages, Some(&self.key), whole - need - if words { side } else { 0.0 }) { self.go = Some(g) }
            if self.fault.is_some() { return }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(20.0);
                if admin && icon_button(ui, l, icons::PENCIL, t!("Настроить страницу"), false).clicked() { self.begin(i) }
                self.period(ui, l, &when, small);
                let busy = self.busy();
                let r = icon_button(ui, l, icons::REFRESH_CW, t!("Обновить F5"), busy);
                if (if words { r } else { r.on_hover_text(&told) }).clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F5)) { self.again() }
                if words { caption(ui, l, &told) }
            });
        });
    }
    fn period(&mut self, ui: &mut Ui, l: &Look, when: &str, small: bool) {
        let r = if small { icon_button(ui, l, icons::CALENDAR, &format!("{}: {when}", t!("Период страницы")), false) } else { look::plain_button(ui, l, icons::CALENDAR, when, "").on_hover_text(t!("Период страницы")) };
        let (mut unit, mut by) = (None, 0);
        Popup::menu(&r).width(220.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.horizontal(|ui| {
                if icon_button(ui, l, icons::CHEVRON_LEFT, t!("Раньше"), false).clicked() { by = -1 }
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 40.0, 32.0), Sense::hover());
                let g = ui.painter().layout_no_wrap(self.span.text(), sans(TEXT), l.text);
                ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
                if icon_button(ui, l, icons::CHEVRON_RIGHT, t!("Позже"), false).clicked() { by = 1 }
            });
            for u in &Unit::ALL[..5] { if line(ui, l, Line { label: u.name(), on: *u == self.span.unit, ..Default::default() }).clicked() { unit = Some(*u) } }
            if line(ui, l, Line { icon: icons::CALENDAR, label: t!("Сегодня"), ..Default::default() }).clicked() { unit = Some(Unit::Day); self.span = Span::of(Unit::Day, now()) }
        });
        if by != 0 { self.span = self.span.step(by); self.again() }
        if let Some(u) = unit { self.span = self.span.turn(u, now()); self.again() }
    }

    // ---- blocks on the grid

    /// Where blocks stand from a corner on, and how high all of them are. A row is as high as the highest of its blocks.
    fn places(&self, ui: &Ui, i: &Interp, at: egui::Pos2, w: f32, cols: Cols, blocks: &[usize]) -> (Vec<(usize, Rect)>, f32) {
        let one = (w - GAP * 11.0) / 12.0;
        let (mut out, mut y): (Vec<(usize, Rect)>, f32) = (vec![], at.y);
        let (mut row, mut x): (Vec<(usize, f32, f32)>, u8) = (vec![], 0);
        let mut close = |row: &mut Vec<(usize, f32, f32)>, y: &mut f32| {
            let high = row.iter().map(|(n, _, w)| self.high(ui, i, *n, *w)).fold(0.0, f32::max);
            for (n, x, w) in row.drain(..) { out.push((n, Rect::from_min_size(pos2(x, *y), vec2(w, high)))) }
            *y += high + GAP
        };
        for n in blocks {
            let c = cols.of(self.page.blocks[*n].width);
            if x + c > 12 { close(&mut row, &mut y); x = 0 }
            row.push((*n, at.x + x as f32 * (one + GAP), c as f32 * (one + GAP) - GAP));
            x += c;
        }
        if !row.is_empty() { close(&mut row, &mut y) }
        (out, (y - at.y - GAP).max(0.0))
    }
    fn high(&self, ui: &Ui, i: &Interp, n: usize, w: f32) -> f32 {
        let (b, s) = (&self.page.blocks[n], &self.seen[n]);
        let head = if b.title.is_empty() { 24.0 } else { 52.0 };
        match b.what {
            What::Number => 88.0,
            What::Chart => 222.0,
            What::Map => 320.0,
            What::Rank => { let k = if let Some(Data::Lines(x)) = &s.data { x.rows.len().clamp(1, LINES) } else { 5 }; 56.0 + k as f32 * 28.0 }
            What::List => { let (k, m) = if let Some(Data::Lines(x)) = &s.data { (x.rows.len().clamp(1, LINES), x.heads.len() > 3) } else { (3, false) }; 50.0 + k as f32 * 37.0 + if m { 20.0 } else { 0.0 } }
            What::Buttons => { let k = self.buttons(i, n).len().max(1); let per = (((w - if self.edit.is_some() { 28.0 } else { 0.0 } + 8.0) / 158.0).floor() as usize).clamp(1, k); (k.div_ceil(per) as f32) * 48.0 - 8.0 + if self.edit.is_some() { 26.0 } else { 0.0 } + if b.title.is_empty() { 0.0 } else { 28.0 } }
            What::Text => head + if b.text.trim().is_empty() { 20.0 } else { self.words(ui, i, b, w - 28.0, Color32::WHITE).size().y },
            What::Picture => head + match &s.picture { Some(Ok(p)) if p.width > 0 => ((w - 28.0).min(p.width as f32) * p.height as f32 / p.width as f32).min(320.0), _ => 72.0 },
        }
    }
    /// The text of a block: a line that begins with `# ` is a heading.
    fn words(&self, ui: &Ui, i: &Interp, b: &Block, w: f32, ink: Color32) -> std::sync::Arc<egui::Galley> {
        let mut j = egui::text::LayoutJob::default();
        let t = i.said(&b.text);
        for (n, s) in t.trim_end().lines().enumerate() { let (s, f) = s.strip_prefix("# ").map_or((s, sans(TEXT)), |s| (s, bold(16.0))); j.append(&format!("{}{s}", if n > 0 { "\n" } else { "" }), 0.0, egui::TextFormat { font_id: f, color: ink, line_height: Some(20.0), ..Default::default() }) }
        j.wrap.max_width = w.max(40.0);
        ui.painter().layout_job(j)
    }
    /// Buttons that lead somewhere for this user; in the constructor all of them.
    fn buttons(&self, i: &Interp, n: usize) -> Vec<(&'static str, String, Press)> {
        self.page.blocks[n].buttons.iter().filter_map(|b| {
            let m = i.goes(&b.press);
            if m.is_none() && self.edit.is_none() { return None }
            let t = i.said(&b.title);
            Some((m.map_or(icons::MOUSE_POINTER_CLICK, |m| project::icon(i.cfg.objects[m].kind)), if t.trim().is_empty() { m.map_or(t!("Новая кнопка").into(), |m| registr::ui::title(i, m)) } else { t }, b.press.clone()))
        }).collect()
    }
    /// Draws the blocks and takes their place; in the constructor it only draws.
    fn stage(&mut self, ui: &mut Ui, l: &Look, i: &Interp, w: f32, cols: Cols, blocks: &[usize]) -> Vec<(usize, Rect)> {
        for n in blocks { self.see_picture(i, *n) }
        let (all, high) = self.places(ui, i, ui.cursor().min, w, cols, blocks);
        for (n, r) in &all { if ui.is_rect_visible(*r) { self.block(ui, l, i, *n, *r) } }
        ui.allocate_exact_size(vec2(w, high), Sense::hover());
        all
    }
    fn see_picture(&mut self, i: &Interp, n: usize) {
        let b = &self.page.blocks[n];
        if b.what == What::Picture && self.seen[n].picture.is_none() && !b.picture.is_empty() { self.seen[n].picture = Some(i.board_picture(&b.picture)) }
    }
    /// `None`: nothing happens there. A user who may not go there has nothing to press.
    fn way(&self, i: &Interp, p: &Press) -> Option<Go> { let m = i.goes(p)?; Some(match p { Press::Report(_, v) => Go::Report(m, v.clone(), self.span), Press::New(_) => Go::New(m), _ => Go::List(m) }) }
    fn block(&mut self, ui: &mut Ui, l: &Look, i: &Interp, n: usize, r: Rect) {
        let b = self.page.blocks[n].clone();
        let editing = self.edit.is_some();
        let id = Id::unique(("page block", &self.key, n));
        let title = i.said(&b.title);
        let title = if title.trim().is_empty() && b.what.asks() { b.what.name().to_string() } else { title };
        let bare = b.what == What::Buttons && !editing;
        let way = if editing { None } else { self.way(i, &b.press) };
        let e = ui.interact(r, id, if way.is_some() { Sense::click() } else { Sense::hover() });
        if !bare { ui.painter().rect(r, 8.0, l.bg, Stroke::new(1.0, if way.is_some() && e.hovered() { l.ctl } else { l.line }), StrokeKind::Inside); }
        look::focus(ui, &e, l);
        if way.is_some() && e.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand) }
        let mut go = if e.clicked() { way } else { None };
        let q = if bare { r } else { r.shrink2(vec2(14.0, 12.0)) };
        let told;
        let wait = self.seen[n].data.is_none() && self.seen[n].fault.is_none();
        let head = |ui: &Ui, right: f32| if !title.is_empty() { icon(ui, pos2(q.left() + 8.0, q.top() + 11.0), sign(b.what), 16.0, l.muted); text(ui, pos2(q.left() + 24.0, q.top() + 11.0), &title, bold(TEXT), l.text, q.width() - 24.0 - right); };
        let low = Rect::from_min_max(pos2(q.left(), q.top() + 30.0), q.max);
        if let (Some(x), true) = (&self.seen[n].fault, b.what.asks()) {
            head(ui, 0.0);
            icon(ui, pos2(low.left() + 8.0, low.top() + 9.0), icons::TRIANGLE_ALERT, 14.0, l.err);
            let mut j = egui::text::LayoutJob::simple(x.clone(), sans(SMALL), l.err, low.width() - 24.0);
            j.wrap.max_rows = ((low.height() / 16.0) as usize).max(1);
            let g = ui.painter().layout_job(j);
            ui.painter().galley(low.min + vec2(24.0, 2.0), g, l.err);
            told = format!("{title}: {x}");
            e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
            e.on_hover_text(x);
            return
        }
        if wait && b.what.asks() {
            head(ui, 0.0);
            // a place holder: lines where the data will be
            let k = ((low.height() / 28.0) as usize).clamp(1, 6);
            for y in 0..k { ui.painter().rect_filled(Rect::from_min_size(low.min + vec2(0.0, 4.0 + y as f32 * 28.0), vec2(low.width() * [0.9, 0.7, 0.8, 0.55, 0.75, 0.6][y], 10.0)), 4.0, l.hover); }
            // it is said only when it takes time
            if self.seen[n].since.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) { text(ui, low.min + vec2(0.0, low.height() - 8.0), t!("Загружается…"), sans(SMALL), l.muted, low.width()); }
            told = t!("{title}: загружается", title);
            e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
            return
        }
        let empty = b.what.asks() && self.seen[n].data.as_ref().is_none_or(Data::is_empty);
        if empty {
            head(ui, 0.0);
            let t = if b.from == From::None { t!("Выберите источник данных") } else { t!("Нет данных") };
            text(ui, low.min + vec2(0.0, 10.0), t, sans(TEXT), l.muted, low.width());
            told = format!("{title}: {t}");
            e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
        } else { match b.what {
            What::Number => {
                let Some(Data::Number(now, was)) = &self.seen[n].data else { return };
                let t = now.map_or("0".into(), exact);
                text(ui, pos2(q.left(), q.top() + 8.0), &title, sans(13.0), l.muted, q.width());
                let mut size = 20.0;
                // a long number is smaller, not cut
                while size > 13.0 && ui.painter().layout_no_wrap(t.clone(), bold(size), l.text).size().x > q.width() { size -= 1.0 }
                text(ui, pos2(q.left(), q.top() + 31.0), &t, bold(size), l.text, q.width() + 1.0);
                let mut say = String::new();
                if let Some((d, w)) = change(*now, *was, self.span.unit).filter(|_| b.compare) {
                    let x = if d == 0 { 0.0 } else { icon(ui, pos2(q.left() + 7.0, q.top() + 54.0), if d > 0 { icons::TRENDING_UP } else { icons::TRENDING_DOWN }, 14.0, l.muted); 18.0 };
                    text(ui, pos2(q.left() + x, q.top() + 54.0), &w, sans(SMALL), l.muted, q.width() - x);
                    say = w
                }
                told = format!("{title}: {t}. {say}");
                e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &told));
            }
            What::Chart => {
                let keep = l;
                if let Some(p) = &mut self.seen[n].pane {
                    let many = p.chart.series.len() > 1;
                    let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(q.min - vec2(0.0, 6.0), q.max)).id_salt(id));
                    for d in p.small(&mut c, keep, id.with("chart"), q.height() + 4.0, &title, many) { match d {
                        On::Say(t) => self.note = Some(t),
                        On::Open(keys, _) | On::Pick(keys, _) if !editing => {
                            let row = keys.first().and_then(|k| k.iter().rev().find_map(|x| if let Plain::Ref(m, id) = x.1 { Some((m, id)) } else { None }));
                            go = if b.press == Press::Row { row.filter(|x| i.cfg.objects[x.0].kind.stored()).map(|(m, id)| Go::Thing(m, id)) } else { self.way(i, &b.press) }
                        }
                        _ => {}
                    } }
                }
                told = title.clone();
                e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
            }
            What::Map => {
                head(ui, 0.0);
                let s = &mut self.seen[n];
                let mut c = ui.new_child(UiBuilder::new().max_rect(low).id_salt(id));
                s.map.show(&mut c, l, id.with("map"), &title, low.size(), &s.shown, None);
            }
            What::Rank | What::List => {
                let Some(Data::Lines(x)) = &self.seen[n].data else { return };
                let count = if x.more { format!("{}+", x.rows.len()) } else { x.rows.len().to_string() };
                let mut right = 0.0;
                if b.what == What::List { let g = ui.painter().layout_no_wrap(t!("Всего: {count}", count), sans(SMALL), l.muted); right = g.size().x + 8.0; ui.painter().galley(pos2(q.right() - g.size().x, q.top() + 11.0 - g.size().y / 2.0), g, l.muted); }
                head(ui, right);
                let mut hit = None;
                if b.what == What::Rank { Self::rank(ui, l, id, low, x, b.press == Press::Row && !editing, &mut hit) } else { Self::list(ui, l, id, low, x, b.press == Press::Row && !editing, &mut hit) }
                if let Some((m, id)) = hit { go = Some(Go::Thing(m, id)) }
                told = title.clone();
                e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
            }
            What::Buttons => {
                let mut at = q;
                if !b.title.is_empty() { text(ui, pos2(q.left(), q.top() + 10.0), &title, bold(TEXT), l.text, q.width()); at.min.y += 28.0 }
                let v = self.buttons(i, n);
                if v.is_empty() && editing { text(ui, at.min + vec2(0.0, 12.0), t!("Добавьте кнопки в свойствах"), sans(TEXT), l.muted, at.width()); }
                let per = (((at.width() + 8.0) / 158.0).floor() as usize).clamp(1, v.len().max(1));
                let w = (at.width() - 8.0 * (per as f32 - 1.0)) / per as f32;
                for (k, (pic, t, press)) in v.iter().enumerate() {
                    let r = Rect::from_min_size(at.min + vec2((k % per) as f32 * (w + 8.0), (k / per) as f32 * 48.0), vec2(w, 40.0));
                    let e = ui.interact(r, id.with(("button", k)), if editing { Sense::hover() } else { Sense::click() });
                    ui.painter().rect(r, 8.0, if e.hovered() && !editing { l.hover } else { l.bg }, Stroke::new(1.0, l.line), StrokeKind::Inside);
                    icon(ui, pos2(r.left() + 24.0, r.center().y), pic, 18.0, l.acc);
                    text(ui, pos2(r.left() + 42.0, r.center().y), t, sans(TEXT), l.text, r.width() - 52.0);
                    look::focus(ui, &e, l);
                    let e = look::named(e, egui::Role::Button, t);
                    if e.clicked() { go = self.way(i, press) }
                }
            }
            What::Text => {
                if !b.title.is_empty() { text(ui, pos2(q.left(), q.top() + 10.0), &title, bold(TEXT), l.text, q.width()); }
                let at = if b.title.is_empty() { q.min } else { q.min + vec2(0.0, 28.0) };
                if b.text.trim().is_empty() { text(ui, at + vec2(0.0, 10.0), t!("Введите текст в свойствах"), sans(TEXT), l.muted, q.width()); }
                let g = self.words(ui, i, &b, q.width(), l.text);
                ui.painter().galley(at, g, l.text);
                told = i.said(&b.text);
                e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
            }
            What::Picture => {
                if !b.title.is_empty() { text(ui, pos2(q.left(), q.top() + 10.0), &title, bold(TEXT), l.text, q.width()); }
                let at = Rect::from_min_max(if b.title.is_empty() { q.min } else { q.min + vec2(0.0, 28.0) }, q.max);
                match &self.seen[n].picture {
                    None => { text(ui, at.min + vec2(0.0, 10.0), t!("Выберите картинку в свойствах"), sans(TEXT), l.muted, at.width()); }
                    Some(Err(x)) => { text(ui, at.min + vec2(0.0, 10.0), x, sans(SMALL), l.err, at.width()); }
                    Some(Ok(p)) => if let Some(t) = crate::sheets::texture(ui.painter(), p) {
                        let k = (at.width() / p.width as f32).min(at.height() / p.height as f32).min(1.0);
                        ui.painter().image(t.id(), Rect::from_min_size(at.min, vec2(p.width as f32, p.height as f32) * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    },
                }
                told = title.clone();
                e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Image, true, &told));
            }
        } }
        if go.is_some() { self.go = go }
    }
    /// Names with their bars and numbers; a narrow block has no place for the bars.
    fn rank(ui: &Ui, l: &Look, id: Id, r: Rect, x: &registr::pageboard::Lines, open: bool, hit: &mut Option<(usize, [u8; 16])>) {
        use registr::pageboard::Line as One;
        let most = x.rows.iter().filter_map(|r| r.value).max().filter(|m| *m > registr::Decimal::ZERO);
        let wide = |t: &str| ui.painter().layout_no_wrap(t.into(), bold(13.0), l.text).size().x;
        let num = |o: &One| o.value.map_or(String::new(), exact);
        let side = x.rows.iter().map(|o| wide(&num(o))).fold(0.0, f32::max);
        let name = |o: &One| (0..o.cells.len()).find(|k| !x.right[*k]).map_or(String::new(), |k| o.cells[k].clone());
        let bars = r.width() > 300.0;
        let left = if bars { (r.width() * 0.4).min(220.0) } else { r.width() - side - 10.0 };
        for (k, o) in x.rows.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), r.top() + k as f32 * 28.0), vec2(r.width(), 28.0));
            if q.bottom() > r.bottom() + 6.0 { break }
            Self::press(ui, l, id.with(("row", k)), q, &format!("{} {}", name(o), num(o)), o.link.filter(|_| open), hit);
            let y = q.center().y;
            text(ui, pos2(q.left(), y), &name(o), sans(13.0), l.text, left);
            if let (true, Some(m), Some(v)) = (bars, most, o.value) {
                let room = q.width() - left - side - 24.0;
                let w = room * (v / m).to_string().parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                ui.painter().rect_filled(Rect::from_min_size(pos2(q.left() + left + 10.0, y - 6.0), vec2(w.max(2.0), 12.0)), egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, l.main);
            }
            let t = num(o);
            text(ui, pos2(q.right() - wide(&t), y), &t, bold(13.0), l.text, side + 2.0);
        }
    }
    fn list(ui: &Ui, l: &Look, id: Id, r: Rect, x: &registr::pageboard::Lines, open: bool, hit: &mut Option<(usize, [u8; 16])>) {
        let n = x.heads.len();
        if n == 0 { return }
        // a narrow block shows the first and the last of the columns
        let cols: Vec<usize> = if r.width() < 360.0 && n > 2 { vec![0, n - 1] } else { (0..n.min(6)).collect() };
        let shown = &x.rows[..x.rows.len().min(LINES)];
        let wide = |t: &str| ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.text).size().x;
        let head = n > 3;
        let need: Vec<f32> = cols.iter().map(|c| shown.iter().map(|o| wide(&o.cells[*c])).chain([if head { wide(&x.heads[*c]) } else { 0.0 }]).fold(24.0, f32::max) + 16.0).collect();
        // the first column takes what the others leave, but not less than 190 where the mockup has them
        let rest: f32 = need[1..].iter().sum();
        let free = (r.width() - rest).max(r.width() * 0.3);
        let first = if cols.len() > 2 { free.min(need[0].max(190.0)) } else { free };
        let k = ((r.width() - first) / rest.max(1.0)).min(1.0);
        let spare = (r.width() - first - rest).max(0.0);
        let mut at = vec![(r.left(), first)];
        for (c, w) in need.iter().enumerate().skip(1) { let x0 = at[c - 1].0 + at[c - 1].1; at.push((x0, w * k + if c + 1 == need.len() { spare } else { 0.0 })) }
        let cell = |x0: f32, w: f32, y: f32, t: &str, right: bool, size: f32, ink: Color32| { let g = ui.painter().layout_no_wrap(t.into(), sans(size), ink).size().x; if right && g <= w { text(ui, pos2(x0 + w - g, y), t, sans(size), ink, w); } else { text(ui, pos2(x0, y), t, sans(size), ink, w - 8.0); } };
        let mut y = r.top();
        if head { for (c, (x0, w)) in cols.iter().zip(&at) { cell(*x0, *w, y + 8.0, &x.heads[*c], x.right[*c], SMALL, l.muted) } y += 20.0 }
        for (k, o) in shown.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), y + k as f32 * 37.0), vec2(r.width(), 37.0));
            if q.bottom() > r.bottom() + 8.0 { break }
            Self::press(ui, l, id.with(("row", k)), q, &o.cells.join(" "), o.link.filter(|_| open), hit);
            if k > 0 { look::rule(ui, q, l) }
            for (p, (c, (x0, w))) in cols.iter().zip(&at).enumerate() { cell(*x0, *w, q.center().y, &o.cells[*c], x.right[*c], TEXT, if p == 0 || x.right[*c] { l.text } else { l.muted }) }
        }
    }
    fn press(ui: &Ui, l: &Look, id: Id, q: Rect, name: &str, link: Option<(usize, [u8; 16])>, hit: &mut Option<(usize, [u8; 16])>) {
        let e = ui.interact(q, id, if link.is_some() { Sense::click() } else { Sense::hover() });
        if link.is_some() && e.hovered() { ui.painter().rect_filled(q.expand2(vec2(6.0, 0.0)), 6.0, l.hover); ui.ctx().set_cursor_icon(CursorIcon::PointingHand) }
        look::focus(ui, &e, l);
        let on = link.is_some();
        let e = look::named(e, if on { egui::Role::Button } else { egui::Role::Label }, name);
        if e.clicked() { *hit = link }
    }
}
