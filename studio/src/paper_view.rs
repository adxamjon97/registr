//! A file of PDF as a person looks at it: pages one under another, small ones at the side, in a window of its own or in a field of a form. The mockup is `docs/pdf.html`.
//! Pages are drawn in a thread of their own, only those that are seen; until a page is ready its place is white.
use crate::icons;
use crate::look::{Look, SMALL, TEXT, bold, icon, icon_button, main_button, named, plain_button, sans};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, Context, Id, Key, Layout, Mesh, Modifiers, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use registr::pdf_doc::{Dots, Fault, Paper};
use crate::remote::files;
use registr::printer::{Job, Printer, Spool};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

/// Pixels of a point of PDF at 100 %.
const PIXELS: f32 = 96.0 / 72.0;
const GAP: f32 = 24.0;
const SIDE: f32 = 128.0;
const SMALL_PAGE: f32 = 80.0;
const ZOOMS: std::ops::RangeInclusive<f32> = 0.25..=4.0;
const STEP: f32 = 0.25;
/// Pages that are kept beside the seen ones, and how many may be drawn at a time.
const NEAR: usize = 3;
const TOGETHER: usize = 4;

/// What has come out of a file.
type Opened = Result<Arc<Paper>, Fault>;
/// A page to be drawn: its number and pixels of a point; `None`: a small one for the side.
type Wish = (usize, Option<f32>);
type Drawn = (Wish, Result<Dots, String>);

enum State {
    /// It is read in another thread: LibreOffice takes seconds.
    Opening(Receiver<Opened>),
    /// It waits for a password; `true`: the last one was wrong.
    Locked(String, bool),
    Office,
    Broken(String),
    Ready(Arc<Paper>),
}
/// The thread that draws.
struct Painter { wishes: Sender<Wish>, drawn: Receiver<Drawn>, waiting: HashSet<(usize, bool)> }
struct Leaf { scale: f32, picture: TextureHandle }

pub struct PaperView {
    title: String,
    /// The name to save by.
    file: String,
    /// Where it was read from, if it was a file.
    from: Option<PathBuf>,
    state: State,
    painter: Option<Painter>,
    leaves: HashMap<usize, Leaf>,
    small: HashMap<usize, TextureHandle>,
    bad: HashMap<usize, String>,
    zoom: Option<f32>,
    /// Quarters of a circle, as the person has turned the pages.
    turn: usize,
    side: bool,
    page: usize,
    goal: Option<usize>,
    /// The list of printers is open: it opens by itself for `Напечатать`.
    due: bool,
    printers: Option<Receiver<Result<Vec<Printer>, String>>>,
    found: Option<Result<Vec<Printer>, String>>,
    sent: Option<Receiver<Result<String, String>>>,
    asked: Option<Receiver<Option<PathBuf>>>,
    /// The last thing that went well or wrong.
    said: Option<Result<String, String>>,
}

/// What the person has asked the window for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asked { No, Back, /** The field wants a window of its own. */ Wide }

impl PaperView {
    #[must_use]
    pub fn of(paper: Arc<Paper>, title: &str, file: &str) -> Self {
        let title = if title.is_empty() { if file.is_empty() { t!("Документ PDF") } else { file } } else { title };
        let file = if file.is_empty() { format!("{title}.pdf") } else { file.to_string() };
        Self::new(title.into(), file, None, State::Ready(paper))
    }
    /// A file from the disk; it is read in a thread of its own.
    #[must_use]
    pub fn open(ctx: &Context, path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Self::new(name.clone(), name, Some(path.into()), State::Opening(read(ctx, path.into(), String::new())))
    }
    fn new(title: String, file: String, from: Option<PathBuf>, state: State) -> Self {
        Self {
            title, file, from, state, painter: None, leaves: HashMap::new(), small: HashMap::new(), bad: HashMap::new(), zoom: None, turn: 0, side: true, page: 0, goal: Some(0), due: false,
            printers: None, found: None, sent: None, asked: None, said: None,
        }
    }
    /// To be printed at once.
    #[must_use]
    pub fn printed(mut self) -> Self { self.due = true; self }
    #[must_use]
    pub fn paper(&self) -> Option<&Arc<Paper>> { if let State::Ready(paper) = &self.state { Some(paper) } else { None } }
    /// Files this window reads.
    #[must_use]
    pub fn reads(path: &Path) -> bool {
        const ENDS: [&str; 12] = ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "xlsm"];
        path.extension().is_some_and(|end| ENDS.contains(&end.to_string_lossy().to_lowercase().as_str()))
    }

    fn receive(&mut self, ctx: &Context) {
        if let State::Opening(answer) = &self.state {
            let opened = match answer.try_recv() {
                Ok(opened) => opened,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err(Fault::Other(t!("Документ PDF повреждён").into())),
            };
            self.state = match opened {
                Ok(paper) => State::Ready(paper),
                Err(Fault::Locked) => State::Locked(String::new(), false),
                Err(Fault::Denied) => State::Locked(String::new(), true),
                Err(Fault::Office) => State::Office,
                Err(Fault::Other(why)) => State::Broken(why),
            };
        }
        if let Some(painter) = &mut self.painter {
            for ((page, scale), dots) in painter.drawn.try_iter() {
                painter.waiting.remove(&(page, scale.is_none()));
                let dots = match dots { Ok(dots) => dots, Err(why) => { self.bad.insert(page, why); continue } };
                let picture = ctx.load_texture(format!("pdf {page}"), ColorImage::from_rgb([dots.width, dots.height], &dots.colours), TextureOptions::LINEAR);
                match scale { Some(scale) => { self.leaves.insert(page, Leaf { scale, picture }); } None => { self.small.insert(page, picture); } }
            }
        }
        if let Some(answer) = self.asked.as_ref().and_then(|asked| asked.try_recv().ok()) {
            self.asked = None;
            if let Some(path) = answer { self.save(path) }
        }
        if let Some(answer) = self.printers.as_ref().and_then(|printers| printers.try_recv().ok()) { (self.printers, self.found) = (None, Some(answer)) }
        if let Some(answer) = self.sent.as_ref().and_then(|sent| sent.try_recv().ok()) {
            self.sent = None;
            self.said = Some(answer.map(|to| t!("Отправлено на принтер «{to}»", to)));
        }
        if self.printers.is_some() || self.sent.is_some() { ctx.request_repaint_after(Duration::from_millis(300)) }
    }
    /// Asks for a page, unless it is asked for already.
    fn wish(&mut self, ctx: &Context, paper: &Arc<Paper>, wish: Wish) {
        let painter = self.painter.get_or_insert_with(|| painter(ctx, paper.clone()));
        let key = (wish.0, wish.1.is_none());
        if self.bad.contains_key(&wish.0) || painter.waiting.len() >= TOGETHER || !painter.waiting.insert(key) { return }
        let _ = painter.wishes.send(wish);
    }

    fn save(&mut self, mut path: PathBuf) {
        let own = self.from.as_ref().filter(|_| self.paper().is_none());
        if path.extension().is_none() { path.set_extension(own.and_then(|from| from.extension()).unwrap_or("pdf".as_ref())); }
        let done = match (own, self.paper()) {
            (Some(from), _) => std::fs::copy(from, &path).map(|_| ()),
            (_, Some(paper)) => std::fs::write(&path, paper.bytes()),
            _ => return,
        };
        self.said = Some(done.map(|()| t!("Сохранено: {file}", file = crate::saving::shown(&path))).map_err(|why| format!("{}: {why}", path.display())));
    }
    fn ask_save(&mut self, ctx: &Context) {
        if self.asked.is_some() { return }
        let mut name = self.file.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " ");
        // a document of an office is saved as the PDF that is seen
        if self.paper().is_some() && !name.to_lowercase().ends_with(".pdf") { name = format!("{}.pdf", Path::new(&name).with_extension("").display()) }
        let ((sender, answer), ctx) = (channel(), ctx.clone());
        std::thread::spawn(move || { let _ = sender.send(crate::saving::dialog().set_file_name(name).save_file()); ctx.request_repaint() });
        self.asked = Some(answer);
    }
    /// The printers of the system, asked for in a thread of their own.
    fn ask_printers(&mut self, ctx: &Context) {
        if self.printers.is_some() { return }
        let ((sender, answer), ctx) = (channel(), ctx.clone());
        std::thread::spawn(move || { let _ = sender.send(files::with_own(Spool::default().list())); ctx.request_repaint() });
        (self.printers, self.found) = (Some(answer), None);
    }
    fn print(&mut self, ctx: &Context, printer: &str) {
        let Some(paper) = self.paper() else { return };
        if files::is_printed(printer, &self.title, || paper.bytes().to_vec()) { ctx.request_repaint(); return }
        let ctx = ctx.clone();
        match Job::of_file(paper, &self.title) {
            Ok(mut job) => { job.printer = printer.into(); self.sent = Some(job.start(&Spool::default(), move || ctx.request_repaint())); self.said = None }
            Err(why) => self.said = Some(Err(why)),
        }
    }

    fn go(&mut self, page: usize) {
        let last = self.paper().map_or(0, |paper| paper.count().saturating_sub(1));
        self.page = page.min(last);
        self.goal = Some(self.page);
    }
    fn closer(&mut self, by: f32) { let zoom = self.zoom.unwrap_or(1.0) + by; self.zoom = Some(((zoom / STEP).round() * STEP).clamp(*ZOOMS.start(), *ZOOMS.end())) }
    /// True: the person goes back.
    pub fn keys(&mut self, ctx: &Context) -> bool {
        let hit = |held, key| ctx.input_mut(|input| input.consume_key(held, key));
        if self.paper().is_some() {
            if hit(Modifiers::COMMAND, Key::P) { self.due = true }
            if hit(Modifiers::COMMAND, Key::S) { self.ask_save(ctx) }
            if hit(Modifiers::COMMAND, Key::Minus) { self.closer(-STEP) }
            if hit(Modifiers::COMMAND, Key::Plus) || hit(Modifiers::COMMAND, Key::Equals) { self.closer(STEP) }
            if hit(Modifiers::NONE, Key::PageDown) { self.go(self.page + 1) }
            if hit(Modifiers::NONE, Key::PageUp) { self.go(self.page.saturating_sub(1)) }
            if hit(Modifiers::NONE, Key::Home) { self.go(0) }
            if hit(Modifiers::NONE, Key::End) { self.go(usize::MAX) }
        }
        // the list of printers is closed first
        !egui::Popup::is_any_open(ctx) && hit(Modifiers::NONE, Key::Escape)
    }

    /// The whole window.
    pub fn draw(&mut self, ui: &mut Ui, look: &Look) -> Asked {
        self.receive(ui.ctx());
        let mut asked = Asked::No;
        egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 12, top: 8, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
            if icon_button(ui, look, icons::ARROW_LEFT, t!("Назад Esc"), false).clicked() { asked = Asked::Back }
            let ready = self.paper().cloned();
            let tight = ui.available_width() < 760.0;
            let tools = if ready.is_none() { 0.0 } else if tight { 330.0 } else { 520.0 };
            let most = (ui.available_width() - tools).max(60.0);
            ui.scope(|ui| {
                ui.set_max_width(most);
                ui.add(egui::Label::new(RichText::new(&self.title).font(bold(TEXT))).truncate());
                let about = ready.as_ref().map(|paper| t!("{n} {n|страница|страницы|страниц}", n = paper.count()));
                if let Some(about) = about.filter(|_| ui.available_width() > 80.0) { ui.add(egui::Label::new(RichText::new(about).color(look.muted)).truncate()); }
            });
            if ready.is_none() { return }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.printing(ui, look, tight);
                let save = if tight { icon_button(ui, look, icons::DOWNLOAD, t!("Сохранить Ctrl+S"), false) } else { plain_button(ui, look, icons::DOWNLOAD, t!("Сохранить"), "Ctrl+S") };
                if save.clicked() { self.ask_save(ui.ctx()) }
                bar(ui, look);
                if icon_button(ui, look, icons::PANEL_LEFT, t!("Страницы сбоку"), self.side).clicked() { self.side = !self.side }
                if icon_button(ui, look, icons::ROTATE_CW, t!("Повернуть"), false).clicked() { self.turn = (self.turn + 1) % 4; self.goal = Some(self.page) }
                self.zooms(ui, look);
                bar(ui, look);
                self.pager(ui, look);
            });
        }));
        self.told(ui, look);
        match self.paper().cloned() {
            Some(paper) => {
                let all = ui.available_rect_before_wrap();
                // small pages are of no use for one page or in a narrow window
                let side = self.side && paper.count() > 1 && all.width() > 560.0;
                let (left, desk) = all.split_left_right_at_x(if side { all.left() + SIDE } else { all.left() });
                if side {
                    ui.scope_builder(UiBuilder::new().max_rect(left), |ui| { ui.set_clip_rect(left.intersect(ui.clip_rect())); self.sides(ui, look, &paper) });
                    ui.painter().vline(left.right(), left.y_range(), Stroke::new(1.0, look.line));
                }
                ui.scope_builder(UiBuilder::new().max_rect(desk), |ui| { ui.set_clip_rect(desk.intersect(ui.clip_rect())); self.desk(ui, look, &paper, Id::unique("pdf window")) });
            }
            None => self.other(ui, look),
        }
        asked
    }
    /// A field of a form: `size` is all it has.
    pub fn field(&mut self, ui: &mut Ui, look: &Look, id: Id, size: egui::Vec2) -> Asked {
        self.receive(ui.ctx());
        let mut asked = Asked::No;
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        let (top, rest) = all.split_top_bottom_at_y(all.top() + 40.0);
        let paper = self.paper().cloned();
        ui.scope_builder(UiBuilder::new().max_rect(top.shrink2(vec2(8.0, 4.0))).layout(Layout::left_to_right(Align::Center)), |ui| {
            let (place, _) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover());
            icon(ui, place.center(), icons::FILE_TEXT, 18.0, look.muted);
            let most = (ui.available_width() - 270.0).max(40.0);
            ui.scope(|ui| { ui.set_max_width(most); ui.add(egui::Label::new(&self.title).truncate()) });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, look, icons::MAXIMIZE_2, t!("Открыть в окне"), false).clicked() { asked = Asked::Wide }
                self.zooms(ui, look);
                bar(ui, look);
                self.pager(ui, look);
            });
        });
        ui.painter().hline(all.x_range(), top.bottom(), Stroke::new(1.0, look.line));
        if let Some(paper) = paper { ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| { ui.set_clip_rect(rest.intersect(ui.clip_rect())); self.desk(ui, look, &paper, id) }); }
        ui.painter().rect_stroke(all, 8.0, Stroke::new(1.0, look.line), StrokeKind::Inside);
        asked
    }

    fn pager(&mut self, ui: &mut Ui, look: &Look) {
        let count = self.paper().map_or(0, |paper| paper.count());
        // from the right to the left
        if icon_button(ui, look, icons::CHEVRON_RIGHT, t!("Следующая страница PgDn"), false).clicked() { self.go(self.page + 1) }
        let text = RichText::new(format!("{} / {count}", (self.page + 1).min(count))).color(look.muted);
        ui.add_sized([56.0, 32.0], egui::Label::new(text));
        if icon_button(ui, look, icons::CHEVRON_LEFT, t!("Предыдущая страница PgUp"), false).clicked() { self.go(self.page.saturating_sub(1)) }
    }
    fn zooms(&mut self, ui: &mut Ui, look: &Look) {
        if icon_button(ui, look, icons::PLUS, t!("Крупнее Ctrl++"), false).clicked() { self.closer(STEP) }
        ui.add_sized([44.0, 32.0], egui::Label::new(RichText::new(format!("{:.0}%", self.zoom.unwrap_or(1.0) * 100.0)).color(look.muted)));
        if icon_button(ui, look, icons::MINUS, t!("Мельче Ctrl+−"), false).clicked() { self.closer(-STEP) }
    }
    /// The button and the printers under it: nothing goes to paper by one press.
    fn printing(&mut self, ui: &mut Ui, look: &Look, tight: bool) {
        let busy = self.sent.is_some();
        let label = if busy { t!("Отправляю…") } else { t!("Печать") };
        let press = if tight { icon_button(ui, look, icons::PRINTER, t!("Печать Ctrl+P"), false) } else { main_button(ui, look, icons::PRINTER, label, "Ctrl+P") };
        if std::mem::take(&mut self.due) && !busy { egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&press)) }
        let mut chosen = None;
        let shown = egui::Popup::menu(&press).width(260.0).gap(4.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(244.0);
            let plain = |ui: &mut Ui, text: &str, tint| { ui.add_space(6.0); ui.allocate_ui_with_layout(vec2(244.0, 0.0), Layout::top_down(Align::LEFT), |ui| ui.label(RichText::new(text).color(tint))); ui.add_space(6.0) };
            if self.found.is_none() { self.ask_printers(ui.ctx()) }
            match &self.found {
                None => plain(ui, t!("Ищу принтеры…"), look.muted),
                Some(Err(why)) => plain(ui, why, look.err),
                Some(Ok(printers)) if printers.is_empty() => plain(ui, t!("В системе нет принтера. Добавьте его в настройках системы или сохраните документ в PDF"), look.err),
                Some(Ok(printers)) => ScrollArea::vertical().max_height(320.0).show(ui, |ui| for printer in printers {
                    let about = if printer.stopped.is_some() { t!("Остановлен") } else if printer.usual { t!("По умолчанию в системе") } else { &printer.place };
                    if crate::preview::row(ui, look, &printer.title, about, false).clicked() { chosen = Some(printer.name.clone()); ui.close() }
                }).inner,
            }
        });
        // the next time they are looked for again: somebody may have switched one on
        if shown.is_none() { self.found = None }
        if let Some(printer) = chosen.filter(|_| !busy) { self.print(ui.ctx(), &printer) }
    }
    fn told(&mut self, ui: &mut Ui, look: &Look) {
        let Some(said) = &self.said else { return };
        let (sign, tint, text) = match said { Ok(text) => (icons::CHECK, look.acc, text.clone()), Err(text) => (icons::TRIANGLE_ALERT, look.err, text.clone()) };
        let mut gone = false;
        egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
            let (place, _) = ui.allocate_exact_size(vec2(18.0, 32.0), Sense::hover());
            icon(ui, place.center(), sign, 16.0, tint);
            ui.scope(|ui| { ui.set_max_width((ui.available_width() - 44.0).max(60.0)); ui.add(egui::Label::new(&text).truncate()).on_hover_text(&text) });
            gone = icon_button(ui, look, icons::X, t!("Закрыть"), false).clicked();
        }));
        if gone { self.said = None }
    }

    /// The pages in full size.
    fn desk(&mut self, ui: &mut Ui, look: &Look, paper: &Arc<Paper>, id: Id) {
        let desk = if look.dark { Color32::from_rgb(0x14, 0x15, 0x16) } else { Color32::from_rgb(0xdf, 0xe1, 0xe3) };
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, 0.0, desk);
        let sizes: Vec<egui::Vec2> = (0..paper.count()).map(|page| turned(paper, page, self.turn) * PIXELS).collect();
        let widest = sizes.iter().map(|size| size.x).fold(1.0, f32::max);
        // the first time a wide page is made to fit
        let zoom = *self.zoom.get_or_insert_with(|| ((room.width() - 2.0 * GAP - 12.0) / widest).clamp(*ZOOMS.start(), 1.0));
        let tops: Vec<f32> = sizes.iter().scan(GAP, |top, size| { let here = *top; *top += size.y * zoom + GAP; Some(here) }).collect();
        let high = tops.last().zip(sizes.last()).map_or(0.0, |(top, size)| top + size.y * zoom + GAP);

        let mut area = ScrollArea::both().id_salt(id).auto_shrink(false);
        if let Some(goal) = self.goal.take() { if let Some(top) = tops.get(goal) { area = area.vertical_scroll_offset((top - GAP / 2.0).max(0.0)) } }
        let point = ui.ctx().pixels_per_point();
        let most = ui.input(|input| input.max_texture_side) as f32;
        let seen = area.show_viewport(ui, |ui, view| {
            let (all, _) = ui.allocate_exact_size(vec2((widest * zoom + 2.0 * GAP).max(ui.available_width()), high.max(ui.available_height())), Sense::hover());
            let first = tops.partition_point(|top| *top <= view.top()).saturating_sub(1);
            let seen: Vec<usize> = (first..sizes.len()).take_while(|page| tops[*page] < view.bottom()).collect();
            for page in seen.iter().copied() {
                let size = sizes[page] * zoom;
                let place = Rect::from_min_size(pos2(all.center().x - size.x / 2.0, all.top() + tops[page]), size);
                ui.painter().rect_filled(place, 0.0, Color32::WHITE);
                let long = sizes[page].max_elem() / PIXELS;
                let scale = (zoom * PIXELS * point).min(most / long).min(8000.0 / long);
                if let Some(leaf) = self.leaves.get(&page) { picture(ui, &leaf.picture, place, self.turn) }
                if self.leaves.get(&page).is_none_or(|leaf| (leaf.scale - scale).abs() > 0.01) { self.wish(ui.ctx(), paper, (page, Some(scale))) }
                if let Some(why) = self.bad.get(&page) { ui.painter().text(place.center(), Align2::CENTER_CENTER, why, sans(TEXT), Color32::DARK_RED); }
                let name = t!("Страница {n}", n = page + 1);
                named(ui.interact(place.intersect(ui.clip_rect()), id.with(page), Sense::hover()), egui::Role::Image, &name);
            }
            // the page that stands in the middle is the one a person reads
            let middle = view.center().y;
            (seen.iter().copied().rfind(|page| tops[*page] <= middle).unwrap_or(first), seen)
        });
        let (page, seen) = seen.inner;
        self.page = page;
        let (first, last) = (seen.first().copied().unwrap_or(0), seen.last().copied().unwrap_or(0));
        self.leaves.retain(|page, _| (first.saturating_sub(NEAR)..=last + NEAR).contains(page));
    }
    /// Small pages at the left.
    fn sides(&mut self, ui: &mut Ui, look: &Look, paper: &Arc<Paper>) {
        let sizes: Vec<egui::Vec2> = (0..paper.count()).map(|page| { let size = turned(paper, page, self.turn); size * (SMALL_PAGE / size.x).min(2.0 * SMALL_PAGE / size.y) }).collect();
        let tops: Vec<f32> = sizes.iter().scan(8.0, |top, size| { let here = *top; *top += size.y + 40.0; Some(here) }).collect();
        let high = tops.last().zip(sizes.last()).map_or(0.0, |(top, size)| top + size.y + 40.0);
        let mut chosen = None;
        ScrollArea::vertical().id_salt(Id::unique("pdf sides")).auto_shrink(false).show_viewport(ui, |ui, view| {
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
            // the page that is read stays in sight
            let last = before(ui, Id::unique("pdf side page"), self.page);
            if last != Some(self.page) { if let Some(top) = tops.get(self.page) { ui.scroll_to_rect(Rect::from_min_size(all.min + vec2(0.0, *top), vec2(1.0, sizes[self.page].y + 32.0)), None) } }
            let first = tops.partition_point(|top| *top <= view.top()).saturating_sub(1);
            for page in (first..sizes.len()).take_while(|page| tops[*page] < view.bottom()) {
                let size = sizes[page];
                let place = Rect::from_min_size(pos2(all.center().x - size.x / 2.0, all.top() + tops[page] + 4.0), size);
                let whole = Rect::from_min_max(place.min - vec2(4.0, 4.0), place.max + vec2(4.0, 24.0));
                let press = ui.interact(whole, Id::unique("pdf side").with(page), Sense::click());
                let on = page == self.page;
                if on || press.hovered() { ui.painter().rect_filled(whole, 6.0, if on { look.sel } else { look.hover }); }
                crate::look::focus(ui, &press, look);
                ui.painter().rect_filled(place, 0.0, Color32::WHITE);
                match self.small.get(&page) { Some(small) => picture(ui, small, place, self.turn), None => self.wish(ui.ctx(), paper, (page, None)) }
                ui.painter().rect_stroke(place, 0.0, Stroke::new(1.0, look.line), StrokeKind::Outside);
                ui.painter().text(pos2(whole.center().x, place.bottom() + 13.0), Align2::CENTER_CENTER, page + 1, sans(SMALL), if on { look.text } else { look.muted });
                let name = t!("Страница {n}", n = page + 1);
                if named(press, egui::Role::Button, &name).clicked() { chosen = Some(page) }
            }
        });
        if let Some(page) = chosen { self.go(page) }
    }
    /// There are no pages: it is being read, waits for a password or cannot be read.
    fn other(&mut self, ui: &mut Ui, look: &Look) {
        let room = ui.available_rect_before_wrap();
        let place = Rect::from_center_size(room.center(), vec2(400.0_f32.min(room.width() - 32.0), 180.0));
        let (mut open, mut again) = (false, None);
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            let sign = |ui: &mut Ui, sign: &str, tint: Color32| { let (place, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover()); icon(ui, place.center(), sign, 20.0, tint) };
            match &mut self.state {
                State::Ready(_) => {}
                State::Opening(_) => { ui.horizontal(|ui| { ui.spinner(); ui.label(t!("Открываю документ…")) }); ui.ctx().request_repaint_after(Duration::from_millis(200)); }
                State::Broken(why) => { sign(ui, icons::TRIANGLE_ALERT, look.err); ui.add(egui::Label::new(why.as_str()).wrap()); }
                State::Locked(password, wrong) => {
                    sign(ui, icons::LOCK, look.muted);
                    ui.label(RichText::new(t!("Документ защищён паролем")).font(bold(TEXT)));
                    let id = Id::unique("pdf password");
                    let field = ui.add(egui::TextEdit::singleline(password).id(id).password(true).hint_text(t!("Пароль")).desired_width(320.0).margin(vec2(10.0, 9.0)));
                    if field.changed() { *wrong = false }
                    named(field.clone(), egui::Role::PasswordInput, t!("Пароль"));
                    if before(ui, id, true).is_none() { field.request_focus() }
                    if *wrong { ui.label(RichText::new(t!("Неверный пароль")).color(look.err)); }
                    let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                    if (main_button(ui, look, icons::CHECK, t!("Открыть"), "Enter").clicked() || enter) && !password.is_empty() { again = Some(password.clone()) }
                }
                State::Office => {
                    sign(ui, icons::TRIANGLE_ALERT, look.warn);
                    ui.add(egui::Label::new(RichText::new(t!("Чтобы посмотреть этот документ здесь, нужен LibreOffice")).font(bold(TEXT))).wrap());
                    ui.add(egui::Label::new(RichText::new(t!("Он бесплатный. После установки откройте документ ещё раз.")).color(look.muted)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        open = main_button(ui, look, icons::EXTERNAL_LINK, t!("Открыть в другой программе"), "").clicked();
                        if plain_button(ui, look, icons::DOWNLOAD, t!("Сохранить"), "").clicked() { again = Some(String::new()) }
                    });
                }
            }
        });
        match (again, self.from.clone()) {
            (Some(_), _) if matches!(self.state, State::Office) => self.ask_save(ui.ctx()),
            (Some(password), Some(from)) => self.state = State::Opening(read(ui.ctx(), from, password)),
            _ => {}
        }
        if open { if let Some(Err(why)) = self.from.as_ref().map(|from| crate::launch::open(from)) { self.said = Some(Err(why)) } }
    }
}

/// Keeps a value and gives the one that was kept before.
fn before<Kept: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, now: Kept) -> Option<Kept> {
    ui.data_mut(|data| { let was = data.get_temp(id); data.insert_temp(id, now); was })
}
/// A thin line between groups of buttons.
fn bar(ui: &mut Ui, look: &Look) {
    let (place, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    ui.painter().vline(place.center().x, place.y_range(), Stroke::new(1.0, look.line));
}
/// The size of a page in points after the person has turned it.
fn turned(paper: &Paper, page: usize, turn: usize) -> egui::Vec2 {
    let (width, height) = paper.size(page);
    let (width, height) = (width.max(1.0) as f32, height.max(1.0) as f32);
    if turn % 2 == 0 { vec2(width, height) } else { vec2(height, width) }
}
/// A picture turned by quarters of a circle: the page is not drawn again for it.
fn picture(ui: &Ui, picture: &TextureHandle, place: Rect, turn: usize) {
    const CORNERS: [egui::Pos2; 4] = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)];
    let mut mesh = Mesh::with_texture(picture.id());
    let places = [place.left_top(), place.right_top(), place.right_bottom(), place.left_bottom()];
    for (corner, at) in places.into_iter().enumerate() { mesh.vertices.push(egui::epaint::Vertex { pos: at, uv: CORNERS[(corner + 4 - turn) % 4], color: Color32::WHITE }) }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    ui.painter().add(Shape::mesh(mesh));
}
fn painter(ctx: &Context, paper: Arc<Paper>) -> Painter {
    let ((wishes, asked), (sender, drawn), ctx) = (channel::<Wish>(), channel(), ctx.clone());
    std::thread::spawn(move || for (page, scale) in asked {
        let (width, height) = paper.size(page);
        // a small page is drawn twice as fine as it is shown, for screens with small dots
        let points = scale.map_or(f64::from(SMALL_PAGE) * 2.0 / width.max(height / 2.0).max(1.0), f64::from);
        if sender.send(((page, scale), paper.dots(page, points * 72.0))).is_err() { return }
        ctx.request_repaint();
    });
    Painter { wishes, drawn, waiting: HashSet::new() }
}
fn read(ctx: &Context, path: PathBuf, password: String) -> Receiver<Opened> {
    let ((sender, answer), ctx) = (channel(), ctx.clone());
    std::thread::spawn(move || {
        let opened = std::fs::read(&path).map_err(|why| Fault::Other(format!("{}: {why}", path.display()))).and_then(|bytes| Paper::open(bytes, &password)).map(Arc::new);
        let _ = sender.send(opened);
        ctx.request_repaint();
    });
    answer
}

#[cfg(test)]
#[path = "paper_view_tests.rs"]
mod tests;
