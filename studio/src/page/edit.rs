//! The constructor of a page: the palette on the left, the page with its grid in the middle, properties on the right. Only an administrator comes here.
use super::*;
use crate::look::{check, field, main_button};
use egui::{Modal, PopupCloseBehavior, TextEdit, Vec2};
use registr::meta::Kind;
use registr::pageboard::{Button, PICTURE, WIDTHS};
use registr::report::Report;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, PartialEq)]
enum Drag { New(What), Old(usize) }
/// What a chosen file is for.
enum File { Out(PathBuf), In(PathBuf), Picture(PathBuf) }
#[derive(Clone, Copy, PartialEq)]
enum Pick { Out, In, Picture }
pub struct Edit {
    pub was: Page, on: Option<usize>, cols: Cols, /** Pages before each change, with the chosen block. */ back: Vec<(Page, Option<usize>)>, /** The field that is being typed into: its letters are one change. */ typed: Option<Id>,
    drag: Option<Drag>, query: Option<String>, find: String, /** Variants of the report that is chosen. */ variants: (String, Vec<(String, String)>), file: Option<Receiver<Option<File>>>, dropping: bool, closing: bool,
}
/// The most steps back.
const BACK: usize = 100;
const LOOKS: [&str; 7] = ["", "Гистограмма", "ГистограммаСНакоплением", "ГистограммаГоризонтальная", "График", "ГрафикСОбластями", "Круговая"];
fn look_name(k: &str, report: bool) -> &'static str { match k { "" if report => t!("Как в отчёте"), "" | "Гистограмма" => t!("Столбцы"), "ГистограммаСНакоплением" => t!("Столбцы с накоплением"), "ГистограммаГоризонтальная" => t!("Полосы"), "График" => t!("Линия"), "ГрафикСОбластями" => t!("Область"), "Круговая" => t!("Круговая"), _ => t!("Другой вид") } }
fn full(i: &Interp, m: usize) -> String { let o = &i.cfg.objects[m]; format!("{}.{}", o.kind.ru(), o.name) }
/// Names of common pictures of the configuration.
fn common_pictures(root: &Path) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(root.join("CommonPictures")).map(|d| d.flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".xml").map(String::from)).collect()).unwrap_or_default(); v.sort(); v }
/// Two blocks have the same data.
fn alike(a: &Block, b: &Block) -> bool { (a.what, &a.from, a.compare, &a.look, &a.picture) == (b.what, &b.from, b.compare, &b.look, &b.picture) }

/// A field that opens a list of choices.
fn select(ui: &mut Ui, l: &Look, name: &str, t: &str) -> egui::Response {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if e.hovered() { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, l.ctl), StrokeKind::Inside);
    text(ui, pos2(r.left() + 10.0, r.center().y), t, sans(TEXT), l.text, r.width() - 36.0);
    icon(ui, pos2(r.right() - 14.0, r.center().y), icons::CHEVRON_DOWN, 14.0, l.muted);
    look::focus(ui, &e, l);
    look::named(e, egui::Role::ComboBox, &format!("{name}: {t}"))
}
/// Choices one beside another in one frame; `w`: 0 for the width of the words.
fn segment(ui: &mut Ui, l: &Look, x: &[(&str, String, bool)], words: bool, w: f32) -> Option<usize> {
    let font = |on| if on { bold(TEXT) } else { sans(TEXT) };
    let wide: Vec<f32> = x.iter().map(|(i, t, _)| if w > 0.0 { w / x.len() as f32 } else { let g = if words { ui.painter().layout_no_wrap(t.clone(), bold(TEXT), l.text).size().x + 8.0 } else { 0.0 }; g + if i.is_empty() { 20.0 } else { 38.0 } }).collect();
    let (r, _) = ui.allocate_exact_size(vec2(wide.iter().sum(), 32.0), Sense::hover());
    let (mut hit, mut at) = (None, r.left());
    for (n, (pic, t, on)) in x.iter().enumerate() {
        let q = Rect::from_min_size(pos2(at, r.top()), vec2(wide[n], 32.0));
        at += wide[n];
        let e = ui.interact(q, ui.scope_id().with(("segment", n, t)), Sense::click());
        if *on || e.hovered() { ui.painter().rect_filled(q, if n == 0 { egui::CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 } } else if n + 1 == x.len() { egui::CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 } } else { 0.into() }, if *on { l.sel } else { l.hover }); }
        let ink = if *on { l.acc } else { l.text };
        let mut c = q.center();
        if !pic.is_empty() { icon(ui, pos2(if words { q.left() + 19.0 } else { c.x }, c.y), pic, 17.0, ink); c.x += 13.0 }
        if words || pic.is_empty() { let g = ui.painter().layout_no_wrap(t.clone(), font(*on), ink); ui.painter().galley(c - g.size() / 2.0, g, ink); }
        look::focus(ui, &e, l);
        let e = look::named(e, egui::Role::RadioButton, t);
        if (if words { e } else { e.on_hover_text(t) }).clicked() { hit = Some(n) }
    }
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, l.ctl), StrokeKind::Inside);
    hit
}
/// A text that may be in several languages: that of the window is seen and changed.
fn own_field(ui: &mut Ui, l: &Look, i: &Interp, id: &str, hint: &str, t: &mut String) -> egui::Response { let mut s = i.said(t); let r = field(ui, l, id, hint, &mut s); if r.changed() { *t = i.say_so(t, &s) } r }
fn label(ui: &mut Ui, l: &Look, t: &str) { ui.add_space(8.0); ui.label(RichText::new(t).size(13.0).color(l.muted)); }
/// A list with a search: what each line gives, its icon and words.
fn choose<T: Clone>(e: &egui::Response, l: &Look, find: &mut String, all: impl FnOnce() -> Vec<(T, &'static str, String)>) -> Option<T> {
    let mut hit = None;
    if e.clicked() { find.clear() }
    Popup::menu(e).width(300.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let all = all();
        if all.len() > 8 { let r = field(ui, l, "page-find", t!("Найти"), find); if e.clicked() { r.request_focus() } ui.add_space(4.0); }
        let low = find.to_lowercase();
        ScrollArea::vertical().max_height(320.0).show(ui, |ui| for (x, i, t) in all.iter().filter(|x| low.is_empty() || x.2.to_lowercase().contains(&low)) { if line(ui, l, Line { icon: i, label: t, ..Default::default() }).clicked() { hit = Some(x.clone()); ui.close() } });
    });
    hit
}

impl Board {
    /// An empty page that is not kept yet.
    pub fn fresh() -> Board {
        let mut b = Board::open(Kept { key: String::new(), origin: Origin::Base, page: Ok(Page { name: t!("Новая страница").into(), ..Default::default() }) });
        b.edit = Some(b.editor());
        b
    }
    fn editor(&self) -> Box<Edit> { Edit { was: self.page.clone(), on: None, cols: Cols::Wide, back: vec![], typed: None, drag: None, query: None, find: String::new(), variants: Default::default(), file: None, dropping: false, closing: false }.into() }
    pub fn begin(&mut self, i: &Interp) { if i.is_admin() && self.fault.is_none() { self.edit = Some(self.editor()) } }
    /// Keeps the page in the base; true: it is there.
    pub fn save(&mut self, i: &Interp) -> bool {
        match i.keep_board(&self.key, &self.page) {
            Ok(k) => { self.edit = None; self.go = Some(Go::Again(k)); true }
            Err(x) => { self.note = Some(x.to_string()); false }
        }
    }
    /// The page is again as it was kept.
    pub fn forget(&mut self) {
        let Some(e) = self.edit.take() else { return };
        if self.key.is_empty() { self.go = Some(Go::Turn(None)) }
        self.change(|p, _| *p = e.was);
    }
    pub(super) fn remove(&mut self, i: &Interp) {
        match i.drop_board(&self.key) { Ok(()) => { self.edit = None; self.go = Some(if self.origin == Origin::Changed { Go::Again(self.key.clone()) } else { Go::Turn(None) }) } Err(x) => self.note = Some(x.to_string()) }
    }
    /// Changes the page; blocks keep the data they have, others are asked for theirs.
    fn change(&mut self, f: impl FnOnce(&mut Page, &mut Option<usize>)) {
        let before = self.page.clone();
        let mut on = self.edit.as_ref().and_then(|e| e.on);
        let was = on;
        f(&mut self.page, &mut on);
        self.settle(before, was, None);
        if let Some(e) = &mut self.edit { e.on = on }
    }
    /// `before`: the page before a change, it becomes a step back.
    fn settle(&mut self, before: Page, on: Option<usize>, typed: Option<Id>) {
        if before == self.page { return }
        if before.unit != self.page.unit { self.span = Span::of(self.page.unit, now()); self.again() }
        let mut old: Vec<Option<See>> = std::mem::take(&mut self.seen).into_iter().map(Some).collect();
        // blocks that stay where they are take theirs first
        let mut new: Vec<Option<See>> = self.page.blocks.iter().enumerate().map(|(n, b)| if before.blocks.get(n).is_some_and(|o| alike(o, b)) { old.get_mut(n)?.take() } else { None }).collect();
        for (n, b) in self.page.blocks.iter().enumerate() { if new[n].is_none() { new[n] = (0..before.blocks.len()).find(|j| old.get(*j).is_some_and(Option::is_some) && alike(&before.blocks[*j], b)).and_then(|j| old[j].take()) } }
        self.seen = new.into_iter().map(|s| s.unwrap_or(See { due: true, ..Default::default() })).collect();
        let Some(e) = &mut self.edit else { return };
        if typed.is_none() || typed != e.typed { e.back.push((before, on)); if e.back.len() > BACK { e.back.remove(0); } }
        e.typed = typed
    }
    pub fn undo(&mut self) {
        let Some((p, on)) = self.edit.as_mut().and_then(|e| e.back.pop()) else { return };
        let before = std::mem::replace(&mut self.page, p);
        self.settle(before, None, None);
        if let Some(e) = &mut self.edit { e.back.pop(); e.on = on.filter(|n| *n < self.page.blocks.len()) }
    }
    /// A new block goes to its place; without one after the chosen block or to the end.
    pub fn add(&mut self, w: What, to: Option<usize>) {
        self.change(|p, on| { let n = to.or(on.map(|n| n + 1)).unwrap_or(p.blocks.len()).min(p.blocks.len()); p.blocks.insert(n, Block::new(w)); *on = Some(n) })
    }
    /// `to`: a place among the blocks as they stand now.
    pub fn shift(&mut self, n: usize, to: usize) {
        if n >= self.page.blocks.len() || to == n || to == n + 1 { return }
        self.change(|p, on| { let b = p.blocks.remove(n); let to = (if to > n { to - 1 } else { to }).min(p.blocks.len()); p.blocks.insert(to, b); *on = Some(to) })
    }
    fn cut(&mut self, n: usize) { self.change(|p, on| { p.blocks.remove(n); *on = None }) }
    pub fn export(&mut self, to: &Path) { self.note = Some(match std::fs::write(to, self.page.write()) { Ok(()) => t!("Страница сохранена в файл"), Err(_) => t!("Файл не записывается") }.into()) }
    pub fn import(&mut self, from: &Path) {
        let r = std::fs::metadata(from).map_err(|_| t!("Файл не читается").to_string()).and_then(|m| if m.len() > 8 << 20 { Err(t!("Файл слишком большой").to_string()) } else { std::fs::read_to_string(from).map_err(|_| t!("Это не страница: файл не текстовый").to_string()) }).and_then(|t| Page::read(t.trim_start_matches('\u{feff}')));
        match r { Ok(p) => self.change(|x, on| { *x = p; *on = None }), Err(x) => self.note = Some(x) }
    }
    fn picture_file(&mut self, from: &Path) {
        let r = std::fs::metadata(from).map_err(|_| t!("Файл не читается").to_string()).and_then(|m| if m.len() > PICTURE as u64 { Err(t!("Картинка больше {n} КБ", n = PICTURE >> 10)) } else { std::fs::read(from).map_err(|_| t!("Файл не читается").to_string()) }).and_then(|b| Image::new(b).map(|p| p.data_url()));
        match r { Ok(t) => self.change(|p, on| if let Some(b) = on.and_then(|n| p.blocks.get_mut(n)) { b.picture = t }), Err(x) => self.note = Some(x) }
    }
    fn ask_file(&mut self, ctx: &Context, k: Pick) {
        let (tx, rx) = channel();
        let (ctx, name) = (ctx.clone(), format!("{}.json", self.page.plain_name()));
        let (page, pic) = (t!("Страница").to_string(), t!("Картинка").to_string());
        std::thread::spawn(move || {
            let d = crate::saving::opening();
            let _ = tx.send(match k { Pick::Out => d.set_file_name(name).add_filter(page, &["json"]).save_file().map(File::Out), Pick::In => d.add_filter(page, &["json"]).pick_file().map(File::In), Pick::Picture => d.add_filter(pic, &["png", "jpg", "jpeg", "gif", "bmp", "svg"]).pick_file().map(File::Picture) });
            ctx.request_repaint()
        });
        if let Some(e) = &mut self.edit { e.file = Some(rx) }
    }

    // ---- the window

    pub(super) fn construct(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let ctx = ui.ctx().clone();
        let got = self.edit.as_ref().and_then(|e| e.file.as_ref()).map(|r| r.try_recv());
        if let Some(Ok(f)) = got { if let Some(e) = &mut self.edit { e.file = None } match f { Some(File::Out(p)) => self.export(&p), Some(File::In(p)) => self.import(&p), Some(File::Picture(p)) => self.picture_file(&p), None => {} } }
        let typing = ctx.memory(|m| m.focused().is_some()) && ctx.egui_wants_keyboard_input();
        let (mut undo, mut save, mut close) = (false, false, false);
        if !typing && self.edit.as_ref().is_some_and(|e| e.query.is_none()) { undo = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) }
        if let (false, Some(n)) = (typing, self.edit.as_ref().and_then(|e| e.on)) { if ui.input(|i| i.key_pressed(egui::Key::Delete)) { self.cut(n) } }
        save |= ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        Frame::NONE.inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 0 }).show(ui, |ui| {
            let whole = ui.available_width();
            let Some(e) = &mut self.edit else { return };
            ui.horizontal(|ui| {
                let words = whole > 860.0;
                let name = i.said(&self.page.name);
                let side = if words { 560.0 } else { 330.0 };
                look::title(ui, if name.trim().is_empty() { t!("Без названия") } else { &name }, side);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, l, icons::X, t!("Закрыть конструктор"), false).clicked() { close = true }
                    save |= main_button(ui, l, icons::SAVE, t!("Сохранить"), "Ctrl+S").clicked();
                    let v = [(icons::MONITOR, t!("Компьютер").into(), e.cols == Cols::Wide), (icons::TABLET, t!("Планшет").into(), e.cols == Cols::Two), (icons::SMARTPHONE, t!("Телефон").into(), e.cols == Cols::One)];
                    if let Some(n) = segment(ui, l, &v, words, 0.0) { e.cols = [Cols::Wide, Cols::Two, Cols::One][n] }
                    if !e.back.is_empty() && icon_button(ui, l, icons::UNDO_2, t!("Отменить последнее действие, Ctrl+Z"), false).clicked() { undo = true }
                });
            });
            ui.add_space(8.0);
            let all = Rect::from_min_max(ui.cursor().min, pos2(ui.cursor().min.x + whole, ui.max_rect().bottom()));
            if whole > 860.0 {
                const SIDES: (f32, f32) = (168.0, 220.0);
                let part = |ui: &mut Ui, a: f32, b: f32, id: &str| ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(a, all.top()), pos2(b, all.bottom()))).id_salt(id).layout(Layout::top_down(Align::Min)));
                let mut c = part(ui, all.left(), all.left() + SIDES.0, "palette");
                self.palette(&mut c, l, false);
                let mut c = part(ui, all.right() - SIDES.1 - 8.0, all.right() + 8.0, "properties");
                ScrollArea::vertical().id_salt("page-properties").auto_shrink(false).show(&mut c, |ui| { ui.set_width(SIDES.1); self.properties(ui, l, i); ui.add_space(20.0); });
                let mut c = part(ui, all.left() + SIDES.0 + 16.0, all.right() - SIDES.1 - 16.0, "stage");
                ScrollArea::vertical().id_salt("page-stage").auto_shrink(false).show(&mut c, |ui| { self.board(ui, l, i); ui.add_space(20.0); });
            } else {
                self.palette(ui, l, true);
                ScrollArea::vertical().id_salt("page-stage").auto_shrink(false).show(ui, |ui| { self.board(ui, l, i); ui.add_space(8.0); self.properties(ui, l, i); ui.add_space(20.0); });
            }
        });
        self.dragged(ui, l);
        self.query(&ctx, l);
        let Some(e) = &mut self.edit else { return };
        if e.dropping {
            let back = self.origin == Origin::Changed;
            let q = if back { t!("Вернуть страницу, которая пришла с конфигурацией? Изменения в базе пропадут.") } else { t!("Удалить страницу? Её не увидит никто.") };
            match crate::forms::dialog(&ctx, l, if back { t!("Вернуть страницу конфигурации") } else { t!("Удалить страницу") }, q, &[(Value::Bool(true), if back { t!("Вернуть") } else { t!("Удалить") }.into()), (Value::Bool(false), t!("Отмена").into())]) { Some(Value::Bool(true)) => return self.remove(i), Some(_) => e.dropping = false, None => {} }
        }
        if close { if self.unsaved() { if let Some(e) = &mut self.edit { e.closing = true } } else { return self.forget() } }
        if self.edit.as_ref().is_some_and(|e| e.closing) {
            match crate::forms::dialog(&ctx, l, t!("Страница изменена"), t!("Сохранить изменения?"), &[(Value::Bool(true), t!("Сохранить").into()), (Value::Bool(false), t!("Не сохранять").into()), (Value::Undefined, t!("Отмена").into())]) { Some(Value::Bool(true)) => save = true, Some(Value::Bool(false)) => return self.forget(), Some(_) => {} None => return }
            if let Some(e) = &mut self.edit { e.closing = false }
        }
        if undo { self.undo() }
        if save { self.save(i); }
    }
    fn palette(&mut self, ui: &mut Ui, l: &Look, flat: bool) {
        let (mut add, mut drag) = (None, None);
        let mut one = |ui: &mut Ui, w: What, high: Option<f32>| {
            let r = if let Some(h) = high { look::tile(ui, l, sign(w), w.name(), false, h) } else { line(ui, l, Line { icon: sign(w), label: w.name(), ..Default::default() }) };
            let r = ui.interact(r.rect, r.id, Sense::click_and_drag());
            if r.clicked() { add = Some(w) }
            if r.drag_started() { drag = Some(Drag::New(w)) }
        };
        if flat { ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(6.0, 6.0); for w in What::ALL { one(ui, w, Some(32.0)) } }); ui.add_space(8.0) }
        else { caption(ui, l, t!("Нажмите или перетащите")); ui.add_space(4.0); for w in What::ALL { one(ui, w, None) } }
        if let (Some(d), Some(e)) = (drag, &mut self.edit) { e.drag = Some(d) }
        if let Some(w) = add { self.add(w, None) }
    }
    /// The page itself with its grid.
    fn board(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let Some(cols) = self.edit.as_ref().map(|e| e.cols) else { return };
        const PAD: f32 = 12.0;
        let room = ui.available_width() - 8.0;
        let w = match cols { Cols::Wide => room, Cols::Two => room.min(620.0), Cols::One => room.min(340.0) };
        let from = ui.cursor().min + vec2(((room - w) / 2.0).max(0.0) + 2.0, 2.0);
        // lines of the grid are under the blocks
        let under: Vec<_> = (0..13).map(|_| ui.painter().add(egui::Shape::Noop)).collect();
        let blocks: Vec<usize> = (0..self.page.blocks.len()).collect();
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(from + Vec2::splat(PAD), vec2(w - 2.0 * PAD, 1e5))).id_salt("page-blocks").layout(Layout::top_down(Align::Min)));
        let places = self.stage(&mut c, l, i, w - 2.0 * PAD, cols, &blocks);
        let high = places.iter().map(|p| p.1.bottom()).fold(from.y + 200.0, f32::max) + PAD - from.y;
        let r = Rect::from_min_size(from, vec2(w, high));
        ui.allocate_rect(Rect::from_min_size(ui.cursor().min, vec2(room, high + 4.0)), Sense::hover());
        let one = (w - 2.0 * PAD - GAP * 11.0) / 12.0;
        let n = match cols { Cols::Wide => 12, Cols::Two => 2, Cols::One => 1 };
        for k in 1..n { let x = from.x + PAD + (12 / n * k) as f32 * (one + GAP) - GAP / 2.0; ui.painter().set(under[k as usize], egui::Shape::line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.0, l.line))); }
        let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        ui.painter().set(under[0], egui::Shape::Vec(egui::Shape::dashed_line(&c, Stroke::new(1.0, l.ctl), 4.0, 3.0)));
        if blocks.is_empty() { let g = ui.painter().layout(t!("Нажмите блок слева или перетащите его сюда").into(), sans(TEXT), l.muted, w - 40.0); ui.painter().galley(r.center() - g.size() / 2.0, g, l.muted); }
        let (mut on, mut drag) = (None, None);
        for (n, q) in &places {
            let b = &self.page.blocks[*n];
            let e = ui.interact(*q, Id::unique(("page-edit", n)), Sense::click_and_drag());
            if e.clicked() { on = Some(*n) }
            if e.drag_started() { drag = Some(Drag::Old(*n)); on = Some(*n) }
            let chosen = self.edit.as_ref().is_some_and(|e| e.on == Some(*n));
            if chosen { ui.painter().rect_stroke(*q, 8.0, Stroke::new(2.0, l.acc), StrokeKind::Outside); } else if e.hovered() { ui.painter().rect_stroke(*q, 8.0, Stroke::new(1.0, l.ctl), StrokeKind::Inside); ui.ctx().set_cursor_icon(CursorIcon::Grab) }
            let name = if b.title.is_empty() { b.what.name().to_string() } else { i.said(&b.title) };
            look::focus(ui, &e, l);
            look::named(e, egui::Role::Button, &t!("Блок: {name}", name));
        }
        // a press beside the blocks shows the page itself
        if on.is_none() && ui.input(|i| i.pointer.primary_clicked()) && ui.ui_contains_pointer() && !Popup::is_any_open(ui.ctx()) && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| r.contains(p) && !places.iter().any(|x| x.1.contains(p))) { if let Some(e) = &mut self.edit { e.on = None } }
        let Some(e) = &mut self.edit else { return };
        if on.is_some() { e.on = on }
        if drag.is_some() { e.drag = drag }
        let Some(d) = e.drag else { return };
        let Some(p) = ui.input(|i| i.pointer.interact_pos()).filter(|p| r.expand(8.0).contains(*p) && ui.clip_rect().contains(*p)) else { return };
        // near an edge the page moves by itself
        let clip = ui.clip_rect();
        if p.y > clip.bottom() - 30.0 { ui.scroll_with_delta(vec2(0.0, -8.0)); ui.ctx().request_repaint() } else if p.y < clip.top() + 30.0 { ui.scroll_with_delta(vec2(0.0, 8.0)); ui.ctx().request_repaint() }
        let to = places.iter().position(|(_, q)| p.y < q.bottom() + GAP / 2.0 && (p.y < q.top() - GAP / 2.0 || p.x < q.center().x)).unwrap_or(places.len());
        let mark = if let Some((_, q)) = places.get(to) { Some((q.left() - GAP / 2.0, *q)) } else { places.last().map(|(_, q)| (q.right() + GAP / 2.0, *q)) };
        if let Some((x, q)) = mark { ui.painter().rect_filled(Rect::from_min_max(pos2(x - 1.5, q.top()), pos2(x + 1.5, q.bottom())), 1.5, l.acc); }
        if ui.input(|i| i.pointer.any_released()) { e.drag = None; match d { Drag::New(w) => self.add(w, Some(to)), Drag::Old(n) => self.shift(n, to) } }
    }
    /// What is in the hand goes with the pointer.
    fn dragged(&mut self, ui: &Ui, l: &Look) {
        let Some(e) = &mut self.edit else { return };
        let Some(d) = e.drag else { return };
        if !ui.input(|i| i.pointer.any_down()) { e.drag = None; return }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let w = match d { Drag::New(w) => w, Drag::Old(n) => match self.page.blocks.get(n) { Some(b) => b.what, None => return } };
        let Some(p) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("page-drag")));
        let g = q.layout_no_wrap(w.name().into(), sans(TEXT), l.text);
        let r = Rect::from_min_size(p + vec2(10.0, 6.0), vec2(g.size().x + 44.0, 32.0));
        q.rect(r, 6.0, l.bg, Stroke::new(1.0, l.acc), StrokeKind::Inside);
        q.text(pos2(r.left() + 18.0, r.center().y + 1.0), egui::Align2::CENTER_CENTER, sign(w), look::icons(16.0), l.acc);
        q.galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, l.text);
    }

    // ---- properties

    fn properties(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let Some(mut e) = self.edit.take() else { return };
        let before = self.page.clone();
        let (on, ctx) = (e.on.filter(|n| *n < self.page.blocks.len()), ui.ctx().clone());
        ui.spacing_mut().item_spacing.y = 5.0;
        let (mut typed, mut file, mut act, mut moved) = (None, None, None, None);
        if let Some(n) = on { self.block_properties(ui, l, i, &mut e, n, &mut typed, &mut file, &mut act) } else { self.page_properties(ui, l, i, &mut e, &mut typed, &mut file, &mut moved) }
        self.edit = Some(e);
        self.settle(before, on, typed);
        // the configuration has it now: one of the base would only hide it
        if let Some(k) = moved { if !self.key.is_empty() { if let Err(x) = i.drop_board(&self.key) { self.note = Some(x.to_string()) } } self.edit = None; self.go = Some(Go::Again(k)); return }
        if let Some(k) = file { self.ask_file(&ctx, k) }
        if let Some((n, by)) = act { match by { 0 => self.cut(n), -1 => self.shift(n, n - 1), _ => self.shift(n, n + 2) } }
    }
    fn who(ui: &mut Ui, l: &Look, i: &Interp, roles: &mut Vec<String>) {
        label(ui, l, t!("Кто видит"));
        let all = i.roles();
        let name = |r: &str| all.iter().find(|x| x.0.eq_ignore_ascii_case(r) || x.0.to_lowercase() == r.to_lowercase()).map_or(r.to_string(), |x| if x.1.is_empty() { x.0.clone() } else { x.1.clone() });
        let t = if roles.is_empty() { t!("Все").into() } else { roles.iter().map(|r| name(r)).collect::<Vec<_>>().join(", ") };
        let e = select(ui, l, t!("Кто видит"), &t);
        Popup::menu(&e).width(260.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let mut every = roles.is_empty();
            if check(ui, l, &mut every, t!("Все"), l.text).clicked() { roles.clear() }
            ScrollArea::vertical().max_height(300.0).show(ui, |ui| for (n, t, _) in &all {
                let mut on = roles.iter().any(|r| r.to_lowercase() == n.to_lowercase());
                if check(ui, l, &mut on, if t.is_empty() { n } else { t }, l.text).clicked() { let had = roles.len(); roles.retain(|r| r.to_lowercase() != n.to_lowercase()); if roles.len() == had { roles.push(n.clone()) } }
            });
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn page_properties(&mut self, ui: &mut Ui, l: &Look, i: &Interp, e: &mut Edit, typed: &mut Option<Id>, file: &mut Option<Pick>, moved: &mut Option<String>) {
        caption(ui, l, t!("Страница"));
        label(ui, l, t!("Название"));
        let r = own_field(ui, l, i, "page-name", "", &mut self.page.name);
        if r.changed() { *typed = Some(r.id) }
        label(ui, l, t!("Период"));
        let r = select(ui, l, t!("Период"), self.page.unit.name());
        Popup::menu(&r).width(220.0).show(|ui| for u in &Unit::ALL[..5] { if line(ui, l, Line { label: u.name(), on: *u == self.page.unit, ..Default::default() }).clicked() { self.page.unit = *u; ui.close() } });
        Self::who(ui, l, i, &mut self.page.roles);
        ui.add_space(12.0);
        caption(ui, l, t!("Перенос"));
        if link(ui, l, icons::FILE_DOWN, t!("Сохранить в файл")).clicked() { *file = Some(Pick::Out) }
        if link(ui, l, icons::FOLDER_OPEN, t!("Загрузить из файла")).clicked() { *file = Some(Pick::In) }
        if link(ui, l, icons::DATABASE, t!("Записать в конфигурацию")).on_hover_text(t!("Страница станет общим макетом: её получат все базы этой конфигурации")).clicked() {
            match i.board_to_config(&self.key, &self.page) { Ok(name) => { self.note = Some(t!("Страница записана в конфигурацию: общий макет {name}", name)); *moved = Some(name) } Err(x) => self.note = Some(x.to_string()) }
        }
        if !self.key.is_empty() && self.origin != Origin::Config { ui.add_space(8.0); if link(ui, l, icons::TRASH_2, if self.origin == Origin::Changed { t!("Вернуть страницу конфигурации") } else { t!("Удалить страницу") }).clicked() { e.dropping = true } }
    }
    #[allow(clippy::too_many_arguments)]
    fn block_properties(&mut self, ui: &mut Ui, l: &Look, i: &Interp, e: &mut Edit, n: usize, typed: &mut Option<Id>, file: &mut Option<Pick>, act: &mut Option<(usize, i8)>) {
        let count = self.page.blocks.len();
        let b = &mut self.page.blocks[n];
        caption(ui, l, b.what.name());
        ui.label(RichText::new(t!("Заголовок")).size(13.0).color(l.muted));
        let r = own_field(ui, l, i, &format!("page-title-{n}"), "", &mut b.title);
        if r.changed() { *typed = Some(r.id) }
        label(ui, l, t!("Ширина"));
        let w = ui.available_width();
        if let Some(k) = segment(ui, l, &WIDTHS.map(|w| ("", w.to_string(), w == b.width)), true, w) { b.width = WIDTHS[k] }
        if b.what.asks() { Self::source(ui, l, i, e, b) }
        if b.what == What::Chart {
            label(ui, l, t!("Вид диаграммы"));
            let report = matches!(b.from, From::Report(..));
            let r = select(ui, l, t!("Вид диаграммы"), look_name(&b.look, report));
            Popup::menu(&r).width(240.0).show(|ui| for k in LOOKS.iter().skip(if report { 0 } else { 1 }) { if line(ui, l, Line { label: look_name(k, report), on: *k == b.look, ..Default::default() }).clicked() { b.look = k.to_string(); ui.close() } });
        }
        if b.what == What::Number { ui.add_space(8.0); check(ui, l, &mut b.compare, t!("Сравнивать с прошлым"), l.text).on_hover_text(t!("Рядом с числом будет видно, на сколько оно больше или меньше, чем за период раньше")); }
        if b.what == What::Text { label(ui, l, t!("Текст")); let mut t = i.said(&b.text); let r = ui.add(TextEdit::multiline(&mut t).id(Id::unique(("page-text", n))).desired_rows(6).desired_width(f32::INFINITY).hint_text(RichText::new(t!("Строка с «# » в начале станет заголовком")).color(l.muted)).margin(Margin::symmetric(10, 7))); if r.changed() { b.text = i.say_so(&b.text, &t); *typed = Some(r.id) } }
        if b.what == What::Picture {
            label(ui, l, t!("Картинка"));
            let r = select(ui, l, t!("Картинка"), if b.picture.is_empty() { t!("Не выбрана") } else if b.picture.starts_with("data:") { t!("Из файла") } else { &b.picture });
            if let Some(p) = choose(&r, l, &mut e.find, || std::iter::once((None, icons::FOLDER_OPEN, t!("Выбрать файл…").to_string())).chain(common_pictures(&i.cfg.root).into_iter().map(|n| (Some(n.clone()), icons::IMAGE, n))).collect()) { match p { Some(p) => b.picture = p, None => *file = Some(Pick::Picture) } }
        }
        if b.what == What::Buttons {
            let mut gone = None;
            for (k, x) in b.buttons.iter_mut().enumerate() {
                ui.push_id(("page-button", k), |ui| {
                    ui.horizontal(|ui| { ui.add_space(0.0); ui.label(RichText::new(t!("Кнопка {n}", n = k + 1)).size(13.0).color(l.muted)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::X, t!("Убрать кнопку"), false).clicked() { gone = Some(k) }); });
                    let r = own_field(ui, l, i, &format!("page-button-{n}-{k}"), t!("Название"), &mut x.title);
                    if r.changed() { *typed = Some(r.id) }
                    Self::press_of(ui, l, i, &mut e.find, &mut x.press, None, false);
                });
            }
            if let Some(k) = gone { b.buttons.remove(k); }
            if b.buttons.len() < 12 && link(ui, l, icons::PLUS, t!("Добавить кнопку")).clicked() { b.buttons.push(Button::default()) }
        } else if b.what.asks() && b.what != What::Map {
            label(ui, l, t!("При нажатии"));
            let from = if let From::Report(r, v) = &b.from { Some((r.clone(), v.clone())) } else { None };
            Self::press_of(ui, l, i, &mut e.find, &mut b.press, from, b.what != What::Number);
        }
        Self::who(ui, l, i, &mut b.roles);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if n > 0 && icon_button(ui, l, icons::ARROW_UP, t!("Выше"), false).clicked() { *act = Some((n, -1)) }
            if n + 1 < count && icon_button(ui, l, icons::ARROW_DOWN, t!("Ниже"), false).clicked() { *act = Some((n, 1)) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::TRASH_2, t!("Удалить блок"), false).clicked() { *act = Some((n, 0)) });
        });
    }
    fn source(ui: &mut Ui, l: &Look, i: &Interp, e: &mut Edit, b: &mut Block) {
        let name = |r: &str| i.thing(&if r.contains('.') { r.to_string() } else { format!("Отчет.{r}") });
        label(ui, l, t!("Источник данных"));
        let t = match &b.from { From::None => t!("Не выбран").into(), From::Query(_) => t!("Запрос").into(), From::Report(r, _) => t!("Отчёт: {name}", name = name(r).map_or(r.clone(), |m| registr::ui::title(i, m))) };
        let r = select(ui, l, t!("Источник данных"), &t);
        let all = || std::iter::once((None, icons::MESSAGE_SQUARE_CODE, t!("Запрос…").to_string())).chain(i.cfg.objects.iter().enumerate().filter(|(m, o)| o.kind == Kind::Report && i.is_seen(*m)).map(|(m, o)| (Some(o.name.to_string()), project::icon(Kind::Report), registr::ui::title(i, m)))).collect();
        if let Some(x) = choose(&r, l, &mut e.find, all) { match x { Some(r) => { if b.press == Press::None { b.press = Press::Report(r.clone(), String::new()) } b.from = From::Report(r, String::new()) } None => e.query = Some(if let From::Query(q) = &b.from { q.clone() } else { String::new() }) } }
        match &mut b.from {
            From::Query(q) => if link(ui, l, icons::PENCIL, t!("Изменить запрос")).clicked() { e.query = Some(q.clone()) },
            From::Report(r, v) => {
                if e.variants.0 != *r { e.variants = (r.clone(), name(r).and_then(|m| Report::open(i, m).ok().flatten()).map_or(vec![], |r| r.variants)) }
                let all = &e.variants.1;
                if all.len() > 1 {
                    label(ui, l, t!("Вариант отчёта"));
                    let of = |v: &str| all.iter().find(|x| x.0 == v).or(all.first()).map_or("", |x| if x.1.is_empty() { &x.0 } else { &x.1 });
                    let e = select(ui, l, t!("Вариант отчёта"), of(v));
                    let mut new = None;
                    Popup::menu(&e).width(280.0).show(|ui| for x in all { if line(ui, l, Line { label: of(&x.0), on: x.0 == *v, ..Default::default() }).clicked() { new = Some(x.0.clone()); ui.close() } });
                    if let Some(x) = new { if let Press::Report(p, w) = &mut b.press { if p == r && w == v { *w = x.clone() } } *v = x }
                }
            }
            From::None => {}
        }
    }
    /// `from`: the report the data are of, it stands first. `row`: there are rows to be opened.
    fn press_of(ui: &mut Ui, l: &Look, i: &Interp, find: &mut String, p: &mut Press, from: Option<(String, String)>, row: bool) {
        let title = |n: &str| i.thing(n).map_or(n.to_string(), |m| registr::ui::title(i, m));
        let say = |p: &Press| match p { Press::None => t!("Ничего").to_string(), Press::Row => t!("Открыть объект строки").into(), Press::Report(n, _) => t!("Отчёт: {name}", name = title(&if n.contains('.') { n.clone() } else { format!("Отчет.{n}") })), Press::List(n) => t!("Список: {name}", name = title(n)), Press::New(n) => t!("Создать: {name}", name = title(n)) };
        let r = select(ui, l, t!("При нажатии"), &say(p));
        let all = || {
            let mut v = vec![(Press::None, icons::X)];
            if row { v.push((Press::Row, icons::FILE_TEXT)) }
            if let Some((r, w)) = from { v.push((Press::Report(r, w), project::icon(Kind::Report))) }
            let see = |k: &[Kind]| i.cfg.objects.iter().enumerate().filter(|(m, o)| k.contains(&o.kind) && i.is_seen(*m)).map(|x| x.0).collect::<Vec<_>>();
            for m in see(&[Kind::Report]) { let p = Press::Report(i.cfg.objects[m].name.to_string(), String::new()); if !v.iter().any(|x| x.0 == p) { v.push((p, project::icon(Kind::Report))) } }
            for m in see(&[Kind::Document, Kind::Catalog]) { v.push((Press::New(full(i, m)), icons::PLUS)) }
            for m in see(&[Kind::Document, Kind::Catalog]) { v.push((Press::List(full(i, m)), project::icon(i.cfg.objects[m].kind))) }
            v.into_iter().map(|(p, i)| { let t = say(&p); (p, i, t) }).collect()
        };
        if let Some(x) = choose(&r, l, find, all) { *p = x }
    }
    /// The text of a query in a window of its own.
    fn query(&mut self, ctx: &Context, l: &Look) {
        let Some(e) = &mut self.edit else { return };
        let (Some(q), Some(n)) = (&mut e.query, e.on) else { return };
        let (mut yes, mut no) = (false, false);
        let m = Modal::new(Id::unique("page-query")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 80.0).min(720.0));
            ui.label(RichText::new(t!("Запрос")).font(bold(16.0)));
            ui.add_space(4.0);
            ui.label(RichText::new(t!("Сначала колонки с названиями, после них колонки с числами. Начало и конец периода страницы это параметры {from} и {to}. Чужих данных пользователь не увидит.", from = "&НачалоПериода", to = "&КонецПериода")).size(SMALL).color(l.muted));
            ui.add_space(8.0);
            ScrollArea::vertical().id_salt("page-query-text").max_height((ctx.content_rect().height() - 260.0).max(120.0)).show(ui, |ui| { let r = ui.add(TextEdit::multiline(q).id(Id::unique("page-query-text")).font(look::mono(13.0)).desired_rows(12).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7))); if ui.memory(|m| m.focused().is_none()) { r.request_focus() } });
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { yes = main_button(ui, l, icons::CHECK, t!("Готово"), "").clicked(); no = look::plain_button(ui, l, "", t!("Отмена"), "Esc").clicked(); });
        });
        if yes { let q = std::mem::take(q); e.query = None; self.change(|p, _| p.blocks[n].from = if q.trim().is_empty() { From::None } else { From::Query(q.trim().into()) }) } else if no || m.should_close() { e.query = None }
    }
}
