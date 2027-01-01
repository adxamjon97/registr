//! A document as it will be printed: white pages at the left, the same ones that go to the printer and into PDF, and at the right how to print them. The mockup is `docs/pechat.html`.
use crate::icons;
use crate::look::{Look, SMALL, TEXT, bold, caption, check, focus, icon, icon_button, named, sans, text};
use crate::sheets::Draw;
use eframe::egui::{self, Align, Align2, Color32, Context, CornerRadius, Id, Key, Layout, Modifiers, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::objects::Obj;
use registr::pages::{Paged, SIZES, Scale, Setup, picked, turned_on};
use crate::remote::files;
use registr::printer::{Job, Printer, Spool, key, stopped};
use registr::sheet::{Sheet, sheet};
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// The commands of the system have their own limits; these are for a service that hangs inside the system.
const LIST: Duration = Duration::from_secs(20);
const SEND: Duration = Duration::from_secs(150);
/// How wide the settings are, and the window that has no place for them beside the pages.
const SIDE: f32 = 320.0;
const NARROW: f32 = 640.0;

/// What a person has chosen; `None`: as the document says.
#[derive(Clone, Debug, Default, PartialEq)]
struct Choice { paper: Option<String>, wide: Option<bool>, scale: Option<Scale>, collate: Option<bool> }
impl Choice {
    fn or(self, b: Choice) -> Choice { Choice { paper: self.paper.or(b.paper), wide: self.wide.or(b.wide), scale: self.scale.or(b.scale), collate: self.collate.or(b.collate) } }
    /// `paper=A5 wide=1 scale=80 collate=0`
    fn write(&self) -> String {
        let mut v = vec![];
        if let Some(p) = &self.paper { v.push(format!("paper={p}")) }
        if let Some(w) = self.wide { v.push(format!("wide={}", w as u8)) }
        if let Some(s) = self.scale { v.push(match s { Scale::Fit => "scale=fit".into(), Scale::Percent(k) => format!("scale={k}") }) }
        if let Some(c) = self.collate { v.push(format!("collate={}", c as u8)) }
        v.join(" ")
    }
    fn read(t: &str) -> Choice {
        let get = |n: &str| t.split(' ').filter_map(|p| p.split_once('=')).find(|p| p.0 == n).map(|p| p.1);
        Choice { paper: get("paper").map(Into::into), wide: get("wide").map(|v| v == "1"), scale: get("scale").and_then(|v| if v == "fit" { Some(Scale::Fit) } else { v.parse().ok().filter(|k| (10..=400).contains(k)).map(Scale::Percent) }), collate: get("collate").map(|v| v == "1") }
    }
    /// What this printer was given for documents of this kind; for a new kind, only the paper that was in it the last time.
    fn last(file: &Path, kind: &str, printer: &str) -> Choice {
        let x = Choice::read(&crate::bases::last_printer(file, &format!("{kind}\u{1f}{printer}")));
        let paper = Some(crate::bases::last_printer(file, &format!("\u{1f}{printer}"))).filter(|p| !p.is_empty());
        x.or(Choice { paper, ..Default::default() })
    }
    fn keep(&self, file: &Path, kind: &str, printer: &str) -> std::io::Result<()> {
        if *self == Choice::default() { return Ok(()) }
        if let Some(p) = &self.paper { crate::bases::keep_printer(file, &format!("\u{1f}{printer}"), p)? }
        crate::bases::keep_printer(file, &format!("{kind}\u{1f}{printer}"), &self.write())
    }
}
/// The printers of the system are asked for in a thread of their own.
enum Found { No, Asked(Receiver<Result<Vec<Printer>, String>>, Instant), Got(Vec<Printer>, /** Why there are none. */ String) }
/// Where the pages were sent: the name for people, how many pages and copies, since when.
struct Sent { answer: Receiver<Result<String, String>>, title: String, pages: usize, copies: usize, at: Instant }

pub struct Preview { title: String, zoom: f32, pub error: String, /** The last thing that went well. */ saved: String, /** A file is being chosen: it waits for the person in its own thread. */ asked: Option<Receiver<Option<PathBuf>>>, paged: Paged, doc: Rc<Obj>,
    spool: Spool, /** Where the last choices are kept. */ kept: PathBuf, sent: Option<Sent>,
    found: Found, /** The name in the system; empty: none is chosen. */ printer: String, /** The person or the document has named it, not the system. */ own: bool, /** To be printed as soon as the printers are known. */ due: bool,
    copies: usize, /** What is typed in the fields. */ typed: String, only: String, /** Chosen now, and the last time. */ hand: Choice, past: Choice }

/// The name of the paper, or its sides in millimetres.
fn size_name(p: &Paged) -> String { if p.paper.name == "Custom" { t!("{wide} × {high} мм", wide = p.paper.mm.0, high = p.paper.mm.1) } else { p.paper.name.into() } }
fn text_of(s: &Sheet, n: &str) -> String { match s.props.borrow().get(n) { Some(Value::Str(t)) => t.trim().into(), _ => String::new() } }

impl Preview {
    pub fn of(doc: Rc<Obj>, title: &str) -> Option<Preview> {
        let s = sheet(&doc)?;
        let copies = s.number("количествоэкземпляров").clamp(1, 999);
        Some(Preview {
            title: title.into(), zoom: 0.8, error: String::new(), saved: String::new(), asked: None, paged: Paged::of(s, registr::pages::turned(s)), doc: doc.clone(), spool: Spool::default(), kept: crate::bases::printers(), sent: None,
            found: Found::No, printer: text_of(s, "имяпринтера"), own: false, due: false, copies, typed: copies.to_string(), only: String::new(), hand: Default::default(), past: Default::default(),
        })
    }
    /// What the pages are made with. What the document says is stronger than the last choices, unless it has a key to keep them by.
    fn choice(&self, s: &Sheet) -> Choice {
        let mut past = self.past.clone();
        if text_of(s, "ключпараметровпечати").is_empty() && text_of(s, "имяпараметровпечати").is_empty() {
            let p = s.props.borrow();
            let said = |n: &[&str]| n.iter().any(|n| p.contains_key(*n));
            if said(&["размерстраницы", "ширинастраницы"]) { past.paper = None }
            if said(&["ориентациястраницы"]) { past.wide = None }
            if said(&["масштабпечати", "автомасштаб"]) { past.scale = None }
            if said(&["разборпокопиям"]) { past.collate = None }
        }
        self.hand.clone().or(past)
    }
    /// Divides the document into pages again.
    fn lay(&mut self) {
        let doc = self.doc.clone();
        let Some(s) = sheet(&doc) else { return };
        let c = self.choice(s);
        let by = Setup { paper: c.paper, scale: c.scale };
        self.paged = Paged::set(s, c.wide.unwrap_or_else(|| turned_on(s, &by)), &by);
        self.pick();
    }
    /// Which pages are printed; false: there are no such pages.
    fn pick(&mut self) -> bool {
        let v = picked(&self.only, self.paged.pages.len());
        let some = !v.is_empty();
        self.paged.only = if v.len() == self.paged.pages.len() { vec![] } else { v };
        some
    }
    fn wrong(&self) -> bool { self.paged.only.is_empty() && picked(&self.only, self.paged.pages.len()).is_empty() }
    fn collate(&self) -> bool { sheet(&self.doc).is_none_or(|s| self.choice(s).collate.unwrap_or_else(|| s.flag("разборпокопиям"))) }
    /// The scale as the list names it. When nobody has said it, a table is made as narrow as the paper, or cut if it is too wide for that.
    fn scale(&self) -> Scale { self.paged.paper.scale().unwrap_or(if self.paged.across == 1 { Scale::Fit } else { Scale::Percent(100) }) }
    fn printers(&self) -> &[Printer] { if let Found::Got(p, _) = &self.found { p } else { &[] } }
    fn chosen(&self) -> Option<&Printer> { self.printers().iter().find(|p| p.name == self.printer) }
    fn none(&self) -> bool { matches!(&self.found, Found::Got(p, _) if p.is_empty()) }

    /// Asks the system which printers there are.
    fn look(&mut self, ctx: &Context) {
        if matches!(self.found, Found::Asked(..)) { return }
        let ((tx, rx), spool, ctx) = (channel(), self.spool.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = tx.send(files::with_own(spool.list())); ctx.request_repaint() });
        self.found = Found::Asked(rx, Instant::now());
    }
    /// The printers are known: the one of the document, else the one that took such a document the last time, else the usual one of the system.
    fn know(&mut self, r: Result<Vec<Printer>, String>) {
        let (p, why) = match r { Ok(p) => (p, String::new()), Err(e) => (vec![], e) };
        let is = |n: &str| p.iter().find(|p| p.name == n).or_else(|| p.iter().find(|p| p.name.to_lowercase() == n.to_lowercase())).map(|p| p.name.clone());
        let last = sheet(&self.doc).and_then(|s| is(&crate::bases::last_printer(&self.kept, &key(s, &self.title))));
        if self.printer.is_empty() {
            // one that is not there any more is forgotten
            self.own = last.is_some();
            self.printer = last.or_else(|| p.iter().find(|p| p.usual).map(|p| p.name.clone())).or_else(|| if let [one] = &p[..] { Some(one.name.clone()) } else { None }).unwrap_or_default();
        } else if let Some(n) = is(&self.printer) { self.printer = n; self.own = true }
        self.found = Found::Got(p, why);
        self.recall();
    }
    fn take(&mut self, name: String) { (self.printer, self.own) = (name, true); (self.saved, self.error) = Default::default(); self.recall() }
    /// The last choices for this printer.
    fn recall(&mut self) {
        let Some(k) = sheet(&self.doc).map(|s| key(s, &self.title)) else { return };
        let was = std::mem::replace(&mut self.past, Choice::last(&self.kept, &k, &self.printer));
        if was != self.past { self.lay() }
    }
    fn print(&mut self, ctx: &Context) {
        if self.sent.is_some() || self.wrong() { return }
        match self.found { Found::No => { self.look(ctx); self.due = true; return } Found::Asked(..) => { self.due = true; return } _ => {} }
        let Some(p) = self.chosen().map(|p| if p.title.is_empty() { p.name.clone() } else { p.title.clone() }) else { return };
        if files::is_printed(&self.printer, &self.title, || registr::pdf::write(&self.paged, &self.title)) { ctx.request_repaint(); return }
        let doc = self.doc.clone();
        let Some(s) = sheet(&doc) else { return };
        let mut job = Job::of(s, &self.paged, &self.title);
        (job.printer, job.copies, job.collate) = (self.printer.clone(), self.copies, self.collate());
        (self.saved, self.error) = Default::default();
        let ctx = ctx.clone();
        self.sent = Some(Sent { answer: job.start(&self.spool, move || ctx.request_repaint()), title: p, pages: self.paged.given().len(), copies: self.copies, at: Instant::now() });
    }
    fn receive(&mut self, ctx: &Context) {
        if let Some(x) = &self.asked { match x.try_recv() { Ok(p) => { self.asked = None; if let Some(p) = p { self.save(p) } } Err(TryRecvError::Disconnected) => self.asked = None, Err(TryRecvError::Empty) => {} } }
        if let Found::Asked(x, at) = &self.found {
            let r = match x.try_recv() { Ok(r) => Some(r), Err(TryRecvError::Empty) if at.elapsed() < LIST => None, Err(_) => Some(Err(t!("Служба печати не отвечает. Попробуйте ещё раз или сохраните документ в PDF").into())) };
            match r { Some(r) => { self.know(r); if std::mem::take(&mut self.due) { self.print(ctx) } } None => ctx.request_repaint_after(Duration::from_millis(500)) }
        }
        let Some(x) = &self.sent else { return };
        let to = &x.title;
        (self.saved, self.error) = match x.answer.try_recv() {
            Ok(Ok(n)) => {
                if let Some(k) = sheet(&self.doc).map(|s| key(s, &self.title)) {
                    // the usual printer of the system may become another one: it is not kept
                    if self.own { let _ = crate::bases::keep_printer(&self.kept, &k, &n); }
                    let _ = self.hand.clone().or(self.past.clone()).keep(&self.kept, &k, &n);
                }
                (format!("{}{}", t!("Отправлено на принтер «{to}»: {n} {n|страница|страницы|страниц}", to, n = x.pages), if x.copies > 1 { t!(", копий: {n}", n = x.copies) } else { String::new() }), String::new())
            }
            // the system calls it by another name
            Ok(Err(e)) => (String::new(), advice(&e.replace(&format!("«{}»", self.printer), &format!("«{to}»")))),
            Err(TryRecvError::Disconnected) => (String::new(), t!("Печать прервана внутренней ошибкой").into()),
            Err(TryRecvError::Empty) if x.at.elapsed() > SEND => (String::new(), t!("Принтер «{to}» долго не отвечает. Документ ещё может напечататься: проверьте принтер, прежде чем печатать снова", to)),
            Err(TryRecvError::Empty) => { ctx.request_repaint_after(Duration::from_millis(500)); return }
        };
        self.sent = None;
    }
    /// Asks where to save the pages as PDF.
    fn ask(&mut self, ctx: &Context) {
        if self.asked.is_some() || self.wrong() { return }
        let name = format!("{}.pdf", self.title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " "));
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(crate::saving::dialog().set_file_name(name).add_filter("PDF", &["pdf"]).save_file()); ctx.request_repaint() });
        self.asked = Some(rx);
    }
    fn save(&mut self, mut p: PathBuf) {
        if p.extension().is_none() { p.set_extension("pdf"); }
        (self.saved, self.error) = match std::fs::write(&p, registr::pdf::write(&self.paged, &self.title)) { Ok(()) => (t!("Сохранено: {file}", file = crate::saving::shown(&p)), String::new()), Err(e) => (String::new(), format!("{}: {e}", p.display())) };
    }
    /// True: the person goes back.
    pub fn keys(&mut self, ctx: &Context) -> bool {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND, Key::P) { self.print(ctx) }
        if hit(Modifiers::COMMAND, Key::Minus) { self.zoom = (self.zoom - 0.1).max(0.3) }
        if hit(Modifiers::COMMAND, Key::Plus) || hit(Modifiers::COMMAND, Key::Equals) { self.zoom = (self.zoom + 0.1).min(2.0) }
        // the first Esc leaves a field
        if ctx.memory(|m| m.focused()).is_some_and(|f| f == Id::unique("print copies") || f == Id::unique("print pages")) { return false }
        hit(Modifiers::NONE, Key::Escape)
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look) -> bool {
        let mut back = false;
        if matches!(self.found, Found::No) { self.look(ui.ctx()) }
        self.receive(ui.ctx());
        let n = self.paged.pages.len();
        egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 12, top: 8, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
            back = icon_button(ui, l, icons::ARROW_LEFT, t!("Назад Esc"), false).clicked();
            let about = format!("{}, {}{}", t!("{n} {n|страница|страницы|страниц}", n), size_name(&self.paged), if (self.paged.scale - 1.0).abs() > 0.005 { t!(", масштаб {n}%", n = format!("{:.0}", self.paged.scale * 100.0)) } else { String::new() });
            let most = (ui.available_width() - 150.0).max(60.0);
            ui.scope(|ui| { ui.set_max_width(most); ui.add(egui::Label::new(RichText::new(&self.title).font(bold(TEXT))).truncate()); if ui.available_width() > 60.0 { ui.add(egui::Label::new(RichText::new(about).color(l.muted)).truncate()); } });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, l, icons::ZOOM_IN, t!("Крупнее Ctrl++"), false).clicked() { self.zoom = (self.zoom + 0.1).min(2.0) }
                ui.add_sized([44.0, 32.0], egui::Label::new(RichText::new(format!("{:.0}%", self.zoom * 100.0)).color(l.muted)));
                if icon_button(ui, l, icons::ZOOM_OUT, t!("Мельче Ctrl+−"), false).clicked() { self.zoom = (self.zoom - 0.1).max(0.3) }
            });
        }));
        let all = ui.available_rect_before_wrap();
        let (desk, set) = if all.width() < NARROW { all.split_top_bottom_at_y(all.top() + (all.height() * 0.4).min(300.0)) } else { all.split_left_right_at_x(all.right() - SIDE) };
        ui.scope_builder(UiBuilder::new().max_rect(desk), |ui| { ui.set_clip_rect(desk.intersect(ui.clip_rect())); self.desk(ui, l) });
        if all.width() < NARROW { ui.painter().hline(set.x_range(), set.top(), Stroke::new(1.0, l.line)); } else { ui.painter().vline(set.left(), set.y_range(), Stroke::new(1.0, l.line)); }
        ui.scope_builder(UiBuilder::new().max_rect(set.shrink2(vec2(16.0, 0.0))), |ui| self.settings(ui, l));
        back
    }
    /// The pages, white in the dark window, too.
    fn desk(&self, ui: &mut Ui, l: &Look) {
        let n = self.paged.pages.len();
        let desk = if l.dark { Color32::from_rgb(0x14, 0x15, 0x16) } else { Color32::from_rgb(0xdf, 0xe1, 0xe3) };
        let (w, h) = self.paged.size();
        let (page, gap) = (vec2(w, h) * self.zoom, 24.0);
        let given = self.paged.given();
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, desk);
        ScrollArea::both().id_salt(Id::unique("preview")).auto_shrink(false).show_viewport(ui, |ui, view| {
            let (all, _) = ui.allocate_exact_size(vec2((page.x + 2.0 * gap).max(ui.available_width()), n as f32 * (page.y + gap) + gap), Sense::hover());
            let first = ((view.top() - gap) / (page.y + gap)).max(0.0) as usize;
            for (k, (d, lay)) in self.paged.pages.iter().enumerate().skip(first) {
                let r = Rect::from_min_size(pos2(all.center().x - page.x / 2.0, all.top() + gap + k as f32 * (page.y + gap)), page);
                if r.top() > ui.clip_rect().bottom() { break }
                ui.painter().rect_filled(r, 0.0, Color32::WHITE);
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                let e = self.paged.paper.edge.map(|e| e * self.zoom);
                let inside = Rect::from_min_max(r.min + vec2(e[0], e[1]), r.max - vec2(e[2], e[3]));
                lay.draw(&p.with_clip_rect(inside.expand(1.0).intersect(p.clip_rect())), d, 0, lay.rows(), inside.min, self.paged.scale * self.zoom, false);
                for m in self.paged.marks(k) {
                    let size = m.font.size * 4.0 / 3.0 * self.zoom;
                    p.text(r.min + vec2(m.x, m.y) * self.zoom, [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][m.side], &m.text, if m.font.bold { bold(size) } else { sans(size) }, Color32::BLACK);
                }
                // a page that is not printed is dim
                if !given.contains(&k) || self.wrong() { p.rect_filled(r, 0.0, desk.gamma_multiply(0.75)); }
            }
        });
    }
    fn settings(&mut self, ui: &mut Ui, l: &Look) {
        let all = ui.available_rect_before_wrap();
        let (top, end) = all.split_top_bottom_at_y((all.bottom() - 112.0).max(all.top()));
        ui.scope_builder(UiBuilder::new().max_rect(top), |ui| {
            ui.set_clip_rect(top.expand2(vec2(4.0, 0.0)).intersect(ui.clip_rect()));
            ScrollArea::vertical().id_salt(Id::unique("print setup")).auto_shrink(false).show(ui, |ui| { ui.spacing_mut().item_spacing = vec2(4.0, 0.0); self.fields(ui, l); ui.add_space(8.0) });
        });
        let (none, busy, wrong) = (self.none(), self.sent.is_some() || self.due, self.wrong());
        let live = !busy && !wrong && (matches!(self.found, Found::Asked(..)) || self.chosen().is_some());
        ui.scope_builder(UiBuilder::new().max_rect(end), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(8.0);
            // without a printer the file is the main thing
            for print in [!none, none] {
                if print { if wide_button(ui, l, icons::PRINTER, if busy { t!("Отправляю…") } else { t!("Печать") }, "Ctrl+P", !none, live).clicked() { self.print(ui.ctx()) } }
                else if wide_button(ui, l, icons::FILE_DOWN, t!("Сохранить в PDF"), t!("Сохранить в файл PDF"), none, !wrong).clicked() { self.ask(ui.ctx()) }
            }
        });
    }
    fn fields(&mut self, ui: &mut Ui, l: &Look) {
        ui.add_space(14.0);
        self.which(ui, l);
        self.told(ui, l);
        ui.add_space(14.0);
        let half = (ui.available_width() - 12.0) / 2.0;
        let pair = |ui: &mut Ui, a: &mut dyn FnMut(&mut Ui, bool)| ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for left in [true, false] { ui.vertical(|ui| { ui.set_width(half); ui.spacing_mut().item_spacing = vec2(4.0, 4.0); a(ui, left) }); }
        });
        let mut again = false;
        pair(ui, &mut |ui, left| if left {
            caption(ui, l, t!("Копий"));
            ui.horizontal(|ui| {
                let mut to = self.copies;
                if step(ui, l, icons::MINUS, t!("Меньше")).clicked() { to = self.copies.saturating_sub(1).max(1) }
                let id = Id::unique("print copies");
                let r = input(ui, l, id, (half - 72.0).max(30.0), &mut self.typed, "", true, false);
                named(r.clone(), egui::Role::SpinButton, t!("Копий"));
                if r.changed() { self.typed.retain(|c| c.is_ascii_digit()); self.typed.truncate(3); if let Ok(n) = self.typed.parse::<usize>() { self.copies = n.clamp(1, 999); } }
                if r.lost_focus() { self.typed = self.copies.to_string() }
                to = if step(ui, l, icons::PLUS, t!("Больше")).clicked() { (self.copies + 1).min(999) } else if to != self.copies { to } else { return };
                (self.copies, self.typed) = (to, to.to_string());
            });
        } else {
            caption(ui, l, t!("Страницы"));
            let bad = self.wrong();
            let r = input(ui, l, Id::unique("print pages"), half, &mut self.only, t!("Все"), false, bad);
            named(r.clone(), egui::Role::TextInput, t!("Страницы"));
            if r.changed() { self.only.retain(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | ' ' | '–' | ';')); self.pick(); }
            r.on_hover_text(t!("Например: 1-3, 5"));
        });
        if self.wrong() { say(ui, l, icons::TRIANGLE_ALERT, l.err, l.err, &t!("Таких страниц нет: в документе {n}", n = self.paged.pages.len())) }
        if self.copies > 1 {
            ui.add_space(6.0);
            let mut on = self.collate();
            if check(ui, l, &mut on, t!("Разобрать по копиям"), l.text).changed() { self.hand.collate = Some(on) }
        }
        ui.add_space(14.0);
        pair(ui, &mut |ui, left| if left {
            caption(ui, l, t!("Бумага"));
            let now = size_name(&self.paged);
            // the paper of a document may have no name
            let own = sheet(&self.doc).map(|s| Paged::of(s, false)).filter(|p| p.paper.name == "Custom").map(|p| size_name(&p));
            let r = select(ui, l, "", &now, false, true, t!("Бумага"));
            menu(ui, &r, |ui| {
                let sizes = own.iter().map(|n| (n.as_str(), "Custom")).chain(SIZES.iter().map(|s| (s.0, s.0)));
                for (n, name) in sizes { if row(ui, l, n, "", self.paged.paper.name == name).clicked() { self.hand.paper = Some(name.into()); again = true; ui.close() } }
            });
        } else {
            caption(ui, l, t!("Ориентация"));
            ui.horizontal(|ui| {
                ui.add_space(0.0);
                if icon_button(ui, l, icons::RECTANGLE_VERTICAL, t!("Книжная"), !self.paged.wide).clicked() { self.hand.wide = Some(false); again = true }
                if icon_button(ui, l, icons::RECTANGLE_HORIZONTAL, t!("Альбомная"), self.paged.wide).clicked() { self.hand.wide = Some(true); again = true }
            });
        });
        ui.add_space(14.0);
        caption(ui, l, t!("Масштаб"));
        ui.add_space(4.0);
        let now = self.scale();
        let name = |s: Scale| match s { Scale::Fit => t!("По ширине листа").to_string(), Scale::Percent(k) => format!("{k}%") };
        let r = select(ui, l, "", &name(now), false, true, t!("Масштаб"));
        menu(ui, &r, |ui| {
            let mut all = vec![Scale::Fit, Scale::Percent(100), Scale::Percent(80), Scale::Percent(60)];
            if !all.contains(&now) { all.push(now) }
            for s in all { if row(ui, l, &name(s), "", s == now).clicked() { self.hand.scale = Some(s); again = true; ui.close() } }
        });
        if again { self.lay() }
    }
    /// The printer and the list of them.
    fn which(&mut self, ui: &mut Ui, l: &Look) {
        caption(ui, l, t!("Принтер"));
        ui.add_space(4.0);
        let (none, asked) = (self.none(), matches!(self.found, Found::Asked(..)));
        let title = match self.chosen() { Some(p) => p.title.clone(), None if none => t!("Принтеров нет").into(), None if !self.printer.is_empty() => self.printer.clone(), None if asked => t!("Ищу принтеры…").into(), None => t!("Выберите принтер").into() };
        let bad = none || !self.error.is_empty() || !asked && self.chosen().is_none_or(|p| p.stopped.is_some());
        let r = select(ui, l, icons::PRINTER, &title, bad, !asked && self.sent.is_none(), t!("Принтер"));
        // somebody may have switched it on by now
        if none { if r.on_hover_text(t!("Искать снова")).clicked() { self.error.clear(); self.look(ui.ctx()) } return }
        let mut to = None;
        menu(ui, &r, |ui| for p in self.printers() {
            let about = if p.stopped.is_some() { t!("Остановлен") } else if p.usual { t!("По умолчанию в системе") } else if !p.place.is_empty() { &p.place } else if p.network { t!("Сетевой") } else { "" };
            if row(ui, l, &p.title, about, p.name == self.printer).clicked() { to = Some(p.name.clone()); ui.close() }
        });
        if let Some(n) = to { self.take(n) }
    }
    /// What has happened, under the printer.
    fn told(&self, ui: &mut Ui, l: &Look) {
        if self.sent.is_some() || self.due {
            ui.add_space(12.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, l.hover);
            // a part of the bar goes from one side to the other
            let at = (ui.input(|i| i.time) * 0.8).fract() as f32 * 1.4 - 0.4;
            let part = Rect::from_min_size(pos2(r.left() + r.width() * at, r.top()), vec2(r.width() * 0.4, 4.0)).intersect(r);
            if part.is_positive() { ui.painter().rect_filled(part, 2.0, l.acc); }
            ui.ctx().request_repaint_after(Duration::from_millis(33));
            return
        }
        let said = if !self.error.is_empty() { self.error.clone() } else if let Found::Got(p, why) = &self.found {
            match self.chosen() {
                _ if !why.is_empty() => why.clone(),
                _ if p.is_empty() => t!("В системе нет принтера. Добавьте его в настройках системы или сохраните документ в PDF").into(),
                Some(p) if self.saved.is_empty() => p.stopped.as_ref().map(|w| advice(&stopped(&p.title, w))).unwrap_or_default(),
                None if !self.printer.is_empty() => t!("Принтер «{to}» не найден. Выберите другой или сохраните в PDF", to = self.printer),
                _ => String::new(),
            }
        } else { String::new() };
        if !said.is_empty() { say(ui, l, icons::TRIANGLE_ALERT, l.err, l.err, &said) }
        // a file may be saved without any printer
        if !self.saved.is_empty() { say(ui, l, icons::CHECK, l.acc, l.muted, &self.saved) }
    }
}
/// What went wrong and what to do about it, if it does not say so itself.
fn advice(x: &str) -> String { if x.contains("PDF") { x.into() } else { t!("{x}. Выберите другой принтер или сохраните в PDF", x = x.trim_end_matches('.')) } }
/// A message with an icon at its first line.
fn say(ui: &mut Ui, l: &Look, i: &str, tint: Color32, ink: Color32, t: &str) {
    ui.add_space(10.0);
    let mut j = egui::text::LayoutJob::simple(t.into(), sans(13.0), ink, ui.available_width() - 24.0);
    // names of files have no spaces
    j.wrap.break_anywhere = false;
    let g = ui.painter().layout_job(j);
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    icon(ui, pos2(r.left() + 8.0, r.top() + 8.5), i, 16.0, tint);
    ui.painter().galley(pos2(r.left() + 24.0, r.top()), g, l.text);
    named(e, egui::Role::Label, t);
}
/// The frame of a field as in the mock-up: its lower side is darker.
fn frame(ui: &Ui, l: &Look, r: Rect, on: bool, bad: bool, hot: bool) {
    let tone = if bad { l.err } else if on { l.acc } else if hot { l.ctl } else { l.line };
    ui.painter().rect(r, 6.0, l.bg, Stroke::new(1.0, tone), StrokeKind::Inside);
    if tone == l.line { ui.painter().hline(r.left() + 5.0..=r.right() - 5.0, r.bottom() - 0.5, Stroke::new(1.0, l.ctl)); }
}
fn input(ui: &mut Ui, l: &Look, id: Id, width: f32, t: &mut String, hint: &str, middle: bool, bad: bool) -> Response {
    let (r, back) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    if back.clicked() { ui.memory_mut(|m| m.request_focus(id)) }
    frame(ui, l, r, ui.memory(|m| m.has_focus(id)), bad, back.hovered());
    let e = egui::TextEdit::singleline(t).id(id).frame(egui::Frame::NONE).align(if middle { Align2::CENTER_CENTER } else { Align2::LEFT_CENTER }).hint_text(RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY);
    ui.put(r.shrink2(vec2(if middle { 4.0 } else { 10.0 }, 2.0)), e)
}
/// A small button beside a number, as high as its field.
fn step(ui: &mut Ui, l: &Look, i: &str, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 36.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, r.center(), i, 18.0, if resp.hovered() { l.text } else { l.muted });
    focus(ui, &resp, l);
    named(resp, egui::Role::Button, name)
}
/// A field that opens a list.
fn select(ui: &mut Ui, l: &Look, i: &str, now: &str, bad: bool, live: bool, name: &str) -> Response {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), if live { Sense::click() } else { Sense::hover() });
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&e));
    // the keyboard comes back from the list
    if open && ui.input(|i| i.key_pressed(Key::Escape)) { e.request_focus() }
    frame(ui, l, r, open, bad, live && e.hovered());
    let left = if i.is_empty() { 12.0 } else { icon(ui, pos2(r.left() + 19.0, r.center().y), i, 16.0, l.muted); 35.0 };
    text(ui, pos2(r.left() + left, r.center().y), now, sans(TEXT), if live { l.text } else { l.muted }, r.width() - left - 34.0);
    icon(ui, pos2(r.right() - 18.0, r.center().y), icons::CHEVRON_DOWN, 16.0, l.muted);
    focus(ui, &e, l);
    let (n, v) = (name.to_string(), now.to_string());
    e.widget_info(move || { let mut w = egui::WidgetInfo::labeled(egui::Role::ComboBox, live, &n); w.current_text_value = Some(v.clone()); w });
    e
}
fn menu(ui: &Ui, r: &Response, add: impl FnOnce(&mut Ui)) {
    let id = egui::Popup::default_response_id(r);
    let was = egui::Popup::is_id_open(ui.ctx(), id);
    let shown = egui::Popup::menu(r).width(r.rect.width()).gap(4.0).show(|ui| { ui.spacing_mut().item_spacing.y = 0.0; ScrollArea::vertical().max_height(320.0).show(ui, add); });
    // the keyboard goes into a list that was opened by it
    if !was && shown.is_some() { ui.ctx().data_mut(|d| d.insert_temp(Id::unique("print list"), true)); }
}
/// A line of a list: a name, a remark under it, a mark at the one that is chosen.
pub(crate) fn row(ui: &mut Ui, l: &Look, t: &str, about: &str, on: bool) -> Response {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), if about.is_empty() { 36.0 } else { 44.0 }), Sense::click());
    let first = on && ui.ctx().data_mut(|d| d.remove_temp::<bool>(Id::unique("print list"))).unwrap_or(false);
    if first { e.request_focus(); e.scroll_to_me(None) }
    if on || e.hovered() { ui.painter().rect_filled(r, CornerRadius::same(6), l.sel); }
    let width = r.width() - 40.0;
    if about.is_empty() { text(ui, pos2(r.left() + 8.0, r.center().y), t, sans(TEXT), l.text, width); }
    else { text(ui, pos2(r.left() + 8.0, r.center().y - 8.0), t, sans(TEXT), l.text, width); text(ui, pos2(r.left() + 8.0, r.center().y + 10.0), about, sans(SMALL), l.muted, width); }
    if on { icon(ui, pos2(r.right() - 16.0, r.center().y), icons::CHECK, 16.0, l.acc) }
    focus(ui, &e, l);
    let n = if about.is_empty() { t.to_string() } else { format!("{t}, {about}") };
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, true, on, &n));
    e
}
/// A button over the whole width, its words in the middle.
fn wide_button(ui: &mut Ui, l: &Look, i: &str, label: &str, hint: &str, main: bool, live: bool) -> Response {
    let ink = match (main, live) { (true, true) => Color32::WHITE, (true, false) => Color32::WHITE.gamma_multiply(0.7), (_, true) => l.text, _ => l.muted };
    let g = ui.painter().layout_no_wrap(label.into(), bold(TEXT), ink);
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), if live { Sense::click() } else { Sense::hover() });
    let hot = live && e.hovered();
    if main { ui.painter().rect_filled(r, 6.0, if !live { l.main.gamma_multiply(0.55) } else if hot { l.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { l.main }); }
    else { ui.painter().rect(r, 6.0, if hot { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, if live { l.ctl } else { l.line }), StrokeKind::Inside); }
    let left = r.center().x - (g.size().x + 26.0) / 2.0;
    icon(ui, pos2(left + 9.0, r.center().y), i, 18.0, ink);
    ui.painter().galley(pos2(left + 26.0, r.center().y - g.size().y / 2.0), g, ink);
    if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, if main { l.text } else { l.acc }), StrokeKind::Inside); }
    let n = label.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, live, &n));
    e.on_hover_text(hint)
}
#[cfg(test)]
mod tests {
    use super::*;
    use registr::sheet::{Cell, Data, Row, Sheet, Style};
    use registr::sheet_out;
    fn doc(rows: usize) -> Sheet {
        let style = Rc::new(Style { border: [Some(1); 4], ..Default::default() });
        let row = |t: String, level| Row { cells: [(0, Cell { text: t, style: style.clone(), ..Default::default() })].into(), height: Some(60.0), level, ..Default::default() };
        let mut d = Data::default();
        d.rows.push(Row { cells: [(0, Cell { text: "Отчёт".into(), ..Default::default() })].into(), height: Some(60.0), ..Default::default() });
        d.rows.push(row("Шапка".into(), None));
        d.rows.extend((0..rows).map(|k| row(format!("{k}"), Some((k % 10 != 0) as u8))));
        let s = Sheet::new(d);
        s.props.borrow_mut().insert("фиксациясверху", registr::value::Value::int(2));
        s
    }
    #[test]
    fn every_page_has_the_header_and_no_row_is_lost() {
        let s = doc(120);
        let p = Paged::of(&s, false);
        // 20 pixels a row, 1033 a page
        assert_eq!(p.pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [51, 51, 22]);
        assert_eq!((p.pages[1].0.rows[0].cells[&0].text.as_str(), p.pages[1].0.rows[1].cells[&0].text.as_str()), ("Шапка", "49"));
        // what is folded is not printed
        s.folded.borrow_mut().extend((0..12).map(|k| 2 + k * 10));
        assert_eq!(Paged::of(&s, true).pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [14]);
        let h = sheet_out::paper(&[&p.pages[0].0, &p.pages[1].0], "Отчёт", true, 0.5);
        assert!(h.contains("size:A4 landscape") && h.contains("zoom:0.500") && h.contains("2 из 2") && h.matches("Шапка").count() == 2);
    }
    /// Commands that only write down what they were given.
    #[cfg(unix)]
    struct Fake(PathBuf);
    #[cfg(unix)]
    impl Fake {
        fn new(n: &str) -> Fake { let d = std::env::temp_dir().join(format!("registr-preview-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = Fake(d); f.put("lp", format!("#!/bin/sh\necho \"$*\" > '{0}/to'\ncat > '{0}/file'\n[ \"$2\" = bad ] && echo 'lp: нет бумаги' >&2 && exit 1\nexit 0\n", f.0.display())); f }
        fn put(&self, n: &str, t: String) { use std::os::unix::fs::PermissionsExt; std::fs::write(self.0.join(n), t).unwrap(); std::fs::set_permissions(self.0.join(n), std::fs::Permissions::from_mode(0o755)).unwrap() }
        fn list(&self, names: &str) { self.put("lpstat", format!("#!/bin/sh\ncase $1 in -e) printf '{names}';; -d) echo 'system default destination: Офис';; esac\n")) }
        fn open(&self, title: &str, set: &[(&'static str, Value)]) -> Preview {
            let s = doc(120);
            for (k, v) in set { s.props.borrow_mut().insert(k, v.clone()); }
            let mut p = Preview::of(Rc::new(Obj::Sheet(Box::new(s))), title).unwrap();
            (p.spool, p.kept) = (Spool { lp: self.0.join("lp"), lpstat: self.0.join("lpstat") }, self.0.join("printers.txt"));
            p.look(&Context::default());
            wait(&mut p);
            p
        }
        fn to(&self) -> String { std::fs::read_to_string(self.0.join("to")).unwrap().trim().into() }
    }
    #[cfg(unix)]
    impl Drop for Fake { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    #[cfg(unix)]
    fn wait(p: &mut Preview) { let c = Context::default(); while p.sent.is_some() || matches!(p.found, Found::Asked(..)) { p.receive(&c); std::thread::sleep(Duration::from_millis(5)) } }
    #[cfg(unix)]
    #[test]
    fn the_last_printer_of_such_a_document_is_used_again() {
        let f = Fake::new("last");
        f.list("Офис\\nКасса\\n");
        let own = |n: &str| vec![("имяпринтера", Value::str(n))];
        let print = |title: &str, set: &[(&'static str, Value)]| { let mut p = f.open(title, set); let _ = std::fs::remove_file(f.0.join("to")); p.print(&Context::default()); wait(&mut p); (p.printer.clone(), p.saved, p.error) };
        assert_eq!(print("Чек № 1", &[]), ("Офис".into(), "Отправлено на принтер «Офис»: 3 страницы".into(), String::new()));
        assert_eq!(print("Чек № 1", &own("касса")).0, "Касса");
        assert_eq!((print("Чек № 2", &[]).0, print("Отчёт", &[]).0), ("Касса".into(), "Офис".into()));
        // the very pages of the preview
        assert!(String::from_utf8_lossy(&std::fs::read(f.0.join("file")).unwrap()).contains("/Count 3/"));
        f.list("Офис\\n");
        assert_eq!(print("Чек № 3", &[]).0, "Офис");
        // nothing goes to another printer than the one that was named
        assert_eq!(print("Чек № 3", &own("Нет")), ("Нет".into(), String::new(), String::new()));
        assert!(!f.0.join("to").exists());
    }
    #[cfg(unix)]
    #[test]
    fn what_was_chosen_is_printed_and_remembered() {
        let f = Fake::new("choice");
        f.list("Офис\\nКасса\\nbad\\n");
        let c = Context::default();
        let mut p = f.open("Счёт № 1", &[("количествоэкземпляров", Value::int(2))]);
        assert_eq!((p.copies, p.collate(), p.scale(), p.paged.paper.name), (2, true, Scale::Fit, "A4"));
        p.take("Касса".into());
        p.hand = Choice { paper: Some("A5".into()), wide: Some(true), scale: Some(Scale::Percent(80)), collate: Some(false) };
        p.lay();
        p.only = "2-3".into();
        assert!(p.pick() && p.paged.size() == (794.0, 559.0));
        p.print(&c); p.print(&c); wait(&mut p);
        assert_eq!((f.to().as_str(), p.saved.as_str()), ("-d Касса -n 2 -o collate=false -o media=A5 -o print-scaling=none -t Счёт № 1", "Отправлено на принтер «Касса»: 2 страницы, копий: 2"));
        assert!(String::from_utf8_lossy(&std::fs::read(f.0.join("file")).unwrap()).contains("/Count 2/"));
        // the next one of this kind: all of it but copies and pages
        let mut p = f.open("Счёт № 2", &[]);
        assert_eq!((p.printer.as_str(), p.copies, p.paged.paper.name, p.paged.wide, p.scale(), p.collate(), p.paged.given().len() == p.paged.pages.len()), ("Касса", 1, "A5", true, Scale::Percent(80), false, true));
        // another printer has choices of its own; another kind of a document gets only the paper
        p.take("Офис".into());
        assert_eq!((p.paged.paper.name, p.paged.wide, p.scale()), ("A4", false, Scale::Fit));
        let mut p = f.open("Письмо", &[]);
        p.take("Касса".into());
        assert_eq!((p.paged.paper.name, p.paged.wide, p.scale()), ("A5", false, Scale::Fit));
        // the document knows better, unless it keeps the choices by a key
        let set = [("размерстраницы", Value::str("A3")), ("ориентациястраницы", Value::Sys("ОриентацияСтраницы".into(), "Портрет".into()))];
        let p = f.open("Счёт № 3", &set);
        assert_eq!((p.printer.as_str(), p.paged.paper.name, p.paged.wide), ("Касса", "A3", false));
        // no such pages: nothing to print
        let mut p = f.open("Счёт № 4", &[]);
        p.only = "99".into();
        assert!(!p.pick() && p.wrong());
        p.print(&c);
        assert!(p.sent.is_none());
        p.only.clear(); p.pick();
        p.take("bad".into());
        p.print(&c); wait(&mut p);
        assert_eq!((p.saved.as_str(), p.error.as_str()), ("", "Принтер «bad» не принял документ: нет бумаги. Выберите другой принтер или сохраните в PDF"));
    }
    #[cfg(unix)]
    #[test]
    fn a_window_without_a_printer_or_with_a_silent_service_is_alive() {
        let f = Fake::new("none");
        f.list("");
        f.put("lpstat", "#!/bin/sh\nexit 0\n".into());
        let p = f.open("Счёт", &[]);
        assert!(p.none() && p.printer.is_empty());
        f.put("lpstat", "#!/bin/sh\nsleep 1\necho Офис\n".into());
        let mut p = Preview::of(p.doc.clone(), "Счёт").unwrap();
        (p.spool, p.kept) = (Spool { lp: f.0.join("lp"), lpstat: f.0.join("lpstat") }, f.0.join("printers.txt"));
        let c = Context::default();
        crate::look::ready(&c, false);
        let frame = |p: &mut Preview, events: Vec<egui::Event>| { let at = Instant::now(); c.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))), events, focused: true, ..Default::default() }, |ui| { if crate::look::ready(ui.ctx(), false) { p.keys(ui.ctx()); p.draw(ui, crate::look::of(false)); } }).textures_delta.clear(); at.elapsed() };
        for _ in 0..3 { frame(&mut p, vec![]); }
        let press = egui::Event::Key { key: Key::P, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
        let took = frame(&mut p, vec![press]);
        // the order waits for the list, the window does not
        assert!(p.due && matches!(p.found, Found::Asked(..)) && took < Duration::from_secs(1));
        wait(&mut p);
        assert!(!p.due && p.saved.contains("«Офис»"), "{}{}", p.saved, p.error);
    }
    #[test]
    fn the_pages_are_saved_as_pdf() {
        let mut p = Preview::of(Rc::new(Obj::Sheet(Box::new(doc(120)))), "Отчёт").unwrap();
        let to = std::env::temp_dir().join(format!("registr-preview-{}", std::process::id()));
        p.save(to.clone());
        let to = to.with_extension("pdf");
        let f = std::fs::read(&to).unwrap();
        assert!(p.error.is_empty() && p.saved.ends_with(".pdf") && f.starts_with(b"%PDF") && String::from_utf8_lossy(&f).contains("/Count 3/"));
        std::fs::remove_file(to).unwrap();
        p.save("/no such folder/x.pdf".into());
        assert!(p.saved.is_empty() && !p.error.is_empty());
    }
}
