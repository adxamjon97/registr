//! A spreadsheet document on the screen: paper with cells, its header stays in place. In a dark window the paper is dark, too; printing and files keep its own colours.
use crate::icons;
use crate::look::{Look, TEXT, bold, icon, icon_button};
use eframe::egui::{self, Color32, FontId, Key, Painter, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, epaint, pos2, vec2};
use registr::Decimal;
use registr::sheet::{Align, Cell, Data, Sheet, sheet};
use registr::objects::Obj;
use registr::pages::{Lay, PAD, points};
use registr::value::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

/// How much bigger than on paper: small print is hard to read on a screen.
const ZOOM: f32 = 1.15;
fn font(c: &Cell, z: f32) -> FontId { let size = points(c) * z; if c.style.font.as_ref().is_some_and(|f| f.bold) { bold(size) } else { FontId::proportional(size) } }
pub fn paint(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
/// A colour of the paper for a dark window: light becomes dark and the other way round, the hue stays.
fn night(c: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let (top, low) = (r.max(g).max(b), r.min(g).min(b));
    let light = (top + low) / 2.0;
    let sat = if top == low { 0.0 } else { (top - low) / (1.0 - (2.0 * light - 1.0).abs()) };
    // white is the colour of the window, black that of its text; strong colours are softer for the eyes
    let (l, s) = (0.86 - light * (0.86 - 0.12), sat * 0.75);
    let wide = (1.0 - (2.0 * l - 1.0f32).abs()) * s;
    let at = |x: f32| ((l + if top == low { 0.0 } else { ((x - low) / (top - low) - 0.5) * wide }).clamp(0.0, 1.0) * 255.0).round() as u8;
    [at(r), at(g), at(b)]
}
/// How bright a colour is for the eye, from 0 to 1.
fn bright(c: [u8; 3]) -> f32 { let f = |x: u8| { let x = x as f32 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]) }
fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 { let (a, b) = (bright(a), bright(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
/// The colour under a text in a dark window: never so bright that a light text is lost on it.
fn shade(c: [u8; 3]) -> [u8; 3] { let mut c = night(c); while bright(c) > 0.11 { c = c.map(|x| (x as f32 * 0.92) as u8) } c }
/// The colour of a text. In a dark window it is made lighter until it can be read; one that is hidden on the paper stays hidden.
fn inks(fore: [u8; 3], back: [u8; 3], dark: bool) -> [u8; 3] {
    if !dark { return fore }
    let (mut f, b) = (night(fore), shade(back));
    if contrast(fore, back) < 1.3 { return b }
    for _ in 0..20 { if contrast(f, b) >= 4.5 { break } f = f.map(|x| x + ((255 - x) as f32 * 0.15).ceil() as u8) }
    f
}
/// Whether documents are shown as on paper in a dark window, too.
pub fn as_paper(ui: &Ui) -> bool { ui.data(|d| d.get_temp(egui::Id::unique("as paper")).unwrap_or(false)) }
/// A joined cell when its top left corner is at `at`.
fn place(l: &Lay, at: Pos2, z: f32, r: usize, c: usize, span: (usize, usize)) -> Rect { let [a, b, c, d] = l.place(r, c, span); Rect::from_min_max(at + vec2(a, b) * z, at + vec2(c, d) * z) }
pub trait Draw { fn draw(&self, p: &Painter, d: &Data, from: usize, to: usize, at: Pos2, z: f32, dark: bool); }
impl Draw for Lay {
    /// Draws rows; the first row of the document is at `at`. `z`: how much bigger than on paper.
    fn draw(&self, p: &Painter, d: &Data, from: usize, to: usize, at: Pos2, z: f32, dark: bool) {
        let white = [255; 3];
        let line = if dark { Color32::from_gray(0x5a) } else { Color32::from_gray(0x40) };
        let seen = |r: &usize| self.high(*r) > 0.0;
        // paper and lines first, then texts: a text may go over the next empty cells
        for r in (from..to).filter(seen) { for (c, x) in d.rows[r].cells.iter().filter(|c| !self.covered(r, *c.0)) { if let Some(b) = x.style.back { p.rect_filled(place(self, at, z, r, *c, x.span), 0.0, paint(if dark { shade(b) } else { b })); } } }
        for r in (from..to).filter(seen) { for (c, x) in d.rows[r].cells.iter().filter(|c| !self.covered(r, *c.0)) {
            let q = place(self, at, z, r, *c, x.span);
            let w = |k: usize| x.style.border[k].filter(|w| *w > 0).map(|w| Stroke::new(w as f32 * z.min(1.0), line));
            if let Some(w) = w(0) { p.vline(q.left(), q.y_range(), w); }
            if let Some(w) = w(1) { p.hline(q.x_range(), q.top(), w); }
            if let Some(w) = w(2) { p.vline(q.right(), q.y_range(), w); }
            if let Some(w) = w(3) { p.hline(q.x_range(), q.bottom(), w); }
            if x.text.is_empty() { continue }
            let ink = paint(inks(x.style.fore.unwrap_or([0; 3]), x.style.back.unwrap_or(white), dark));
            let inner = q.shrink2(vec2(PAD * z, 1.0));
            let pad = x.style.indent as f32 * 8.0 * z;
            let f = font(x, z);
            let g = if x.style.wrap && !x.style.turned { p.layout(x.text.clone(), f, ink, (inner.width() - pad).max(8.0)) } else { p.layout_no_wrap(x.text.clone(), f, ink) };
            let size = if x.style.turned { vec2(g.size().y, g.size().x) } else { g.size() };
            let left = match x.style.across { Some(Align::Center) => inner.center().x - size.x / 2.0, Some(Align::Right) => inner.right() - size.x - pad, None if matches!(x.value, Some(Value::Num(_))) => inner.right() - size.x, _ => inner.left() + pad };
            let top = match x.style.down { Some(Align::Top) => inner.top(), Some(Align::Middle) => inner.center().y - size.y / 2.0, _ => inner.bottom() - size.y };
            // where the text must end: at its border, or before the next cell with something in it
            let mut room = q;
            if !x.style.wrap && !x.style.cut {
                if let Some((n, _)) = d.rows[r].cells.range(c + x.span.0 + 1..).find(|(_, k)| !k.text.is_empty()) { room.max.x = place(self, at, z, r, *n, (0, 0)).left() } else { room.max.x = f32::INFINITY }
                if left < q.left() { room.min.x = d.rows[r].cells.range(..c).rev().find(|(_, k)| !k.text.is_empty()).map_or(f32::NEG_INFINITY, |(n, k)| place(self, at, z, r, *n, (k.span.0, 0)).right()) }
            }
            let p = p.with_clip_rect(room.intersect(p.clip_rect()));
            if x.style.turned { p.add(epaint::TextShape::new(pos2(left, top + size.y), g, ink).with_angle(-std::f32::consts::FRAC_PI_2)); } else { p.galley(pos2(left, top), g, ink); }
        } }
        for (q, shapes) in self.drawings(d, from..to) {
            if dark { p.rect_filled(Rect::from_min_max(at + vec2(q[0], q[1]) * z, at + vec2(q[2], q[3]) * z), 6.0, Color32::WHITE); }
            crate::plot::shapes(p, &shapes, at + vec2(q[0], q[1]) * z, z * self.near);
        }
        // pictures lie over the cells of these rows
        let (top, bottom) = (self.tops[from.min(self.rows())], self.tops[to.min(self.rows())]);
        for x in &d.pictures {
            let f = self.frame(x);
            if f[3] < top || f[1] > bottom { continue }
            if let Some(g) = &x.gantt {
                // on a page its upper part may be on the page before
                let r = Rect::from_min_max(at + vec2(f[0], f[1]) * z, at + vec2(f[2], f[3]) * z);
                let p = p.with_clip_rect(Rect::from_min_max(pos2(r.left(), r.top().max(at.y + self.top(x) * z)), r.max).intersect(p.clip_rect()));
                crate::plot::shapes(&p, &g.draw(f[2] - f[0], f[3] - f[1]), r.min, z);
                continue
            }
            let Some(q) = x.frame(f) else { continue };
            let r = Rect::from_min_max(at + vec2(q[0], q[1]) * z, at + vec2(q[2], q[3]) * z);
            if r.width() < 1.0 || r.height() < 1.0 { continue }
            if let Some(b) = x.image.as_ref().and_then(|i| i.bars()) { bars(p, r, b); continue }
            match x.image.as_ref().and_then(|i| texture(p, i)) {
                Some(t) => { p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE); }
                // a picture that cannot be drawn: its frame and its name
                None => { p.rect_stroke(r, 0.0, Stroke::new(1.0, line), StrokeKind::Inside); p.text(r.center(), egui::Align2::CENTER_CENTER, &x.name, FontId::proportional(10.0 * z), line); }
            }
        }
    }
}
/// A bar code: its boxes stand on whole dots of the screen, so they are sharp at any size.
fn bars(p: &Painter, r: Rect, d: &registr::barcode::Drawing) {
    let (kx, ky) = (r.width() / d.wide, r.height() / d.high);
    let dot = p.ctx().pixels_per_point();
    let at = |x: f32, y: f32| pos2(((r.left() + x * kx) * dot).round() / dot, ((r.top() + y * ky) * dot).round() / dot);
    let mut m = egui::Mesh::default();
    m.add_colored_rect(r, Color32::WHITE);
    for b in &d.boxes { m.add_colored_rect(Rect::from_min_max(at(b[0], b[1]), at(b[0] + b[2], b[1] + b[3])), Color32::BLACK) }
    p.add(m);
    for (x, y, size, t) in &d.texts {
        let f = registr::face::face(false);
        let size = size * kx.min(ky);
        let g = p.layout_no_wrap(t.clone(), FontId::proportional(size), Color32::BLACK);
        p.galley(r.min + vec2(x * kx - g.size().x / 2.0, y * ky - g.size().y / 2.0 - f.cap * size / 2.0), g, Color32::BLACK);
    }
}
/// The pixels of a picture on the video card, made once. `None`: the file cannot be read.
pub fn texture(p: &Painter, i: &Rc<registr::picture::Image>) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("picture", Rc::as_ptr(i) as *const u8 as usize, i.bytes.len()));
    if let Some(t) = p.ctx().data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) { return t }
    let t = i.rgba().ok().map(|rgba| p.ctx().load_texture("picture", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], rgba), egui::TextureOptions::LINEAR));
    p.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    t
}
/// What the person did with a document.
#[derive(Default)]
pub struct Done {
    pub chosen: bool, pub open: Option<(usize, usize)>, /** `Расшифровка` of a part of a drawing. */ pub part: Option<Value>, pub said: Option<String>, /** The document is to be seen as it is printed. */ pub print: bool,
    // ---- what a window wants of the drawing
    /// Rows at the top that are shown elsewhere.
    pub skip: usize, /** Charts of a report stand in their places. */ pub charts: bool,
    /// Cells that belong to what is chosen on a chart, and the row to bring into sight.
    pub marks: Vec<[usize; 4]>, pub show: Option<usize>,
}

/// Buttons over a document: print, save. `make`: the document for a file; `counted`: it is a report.
pub fn buttons(ui: &mut Ui, l: &Look, make: &dyn Fn() -> Option<Rc<Obj>>, title: &str, counted: bool, done: &mut Done) {
    done.print |= icon_button(ui, l, icons::PRINTER, t!("Просмотр и печать"), false).clicked();
    // the choice of a file waits for the person, so it has its own thread
    type Asked = Arc<Mutex<Receiver<Option<PathBuf>>>>;
    let id = egui::Id::unique(("save", title));
    let asked: Option<Asked> = ui.data(|d| d.get_temp(id));
    if icon_button(ui, l, icons::FILE_DOWN, t!("Сохранить в файл: Excel, PDF, картинка, HTML, текст"), false).clicked() && asked.is_none() {
        let mut kinds = vec![("Excel", "xlsx"), ("PDF", "pdf"), (t!("Картинка PNG"), "png"), ("HTML", "html"), (t!("Текст"), "txt")];
        // a printed form goes to people as PDF, figures of a report are counted further
        if !counted { kinds.swap(0, 1) }
        let name = format!("{}.{}", title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " "), kinds[0].1);
        let (tx, rx) = channel();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || { let _ = tx.send(kinds.into_iter().fold(crate::saving::dialog().set_file_name(name), |dialog, (kind, extension)| dialog.add_filter(kind, &[extension])).save_file()); ctx.request_repaint() });
        ui.data_mut(|d| d.insert_temp::<Asked>(id, Arc::new(Mutex::new(rx))));
    }
    if l.dark {
        let on = as_paper(ui);
        if icon_button(ui, l, icons::SUN, if on { t!("Тёмный вид документа") } else { t!("Показать как на бумаге") }, on).clicked() { ui.data_mut(|d| { d.insert_temp(egui::Id::unique("as paper"), !on); }) }
    }
    let got = asked.and_then(|a| match a.lock().ok()?.try_recv() { Ok(p) => Some(p), Err(TryRecvError::Disconnected) => Some(None), Err(TryRecvError::Empty) => None });
    if let Some(p) = got {
        ui.data_mut(|d| d.remove::<Asked>(id));
        let Some(mut p) = p else { return };
        if p.extension().is_none() { p.set_extension(if counted { "xlsx" } else { "pdf" }); }
        let kind = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
        let Some(o) = make() else { return };
        let Some(s) = sheet(&o) else { return };
        let r = registr::sheet_out::save_sheet(s, &kind, title).and_then(|b| std::fs::write(&p, b).map_err(|e| format!("{}: {e}", p.display())));
        done.said = Some(match r { Ok(()) => t!("Сохранено: {file}", file = crate::saving::shown(&p)), Err(x) => x });
    }
}
/// Cells as a table: other programs put it into cells.
fn table(d: &Data, lay: &Lay, [t, a, b, r]: [usize; 4]) -> String {
    (t..=b).filter(|y| *y < d.rows.len() && lay.high(*y) > 0.0 && lay.plot(*y).is_none()).map(|y| (a..=r).map(|x| d.rows[y].cells.get(&x).map_or("", |c| &c.text)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
}
/// Some cells or the whole document as a picture for a letter or a chat.
fn copy_picture(ui: &Ui, s: &Sheet, only: Option<[usize; 4]>, done: &mut Done) {
    done.said = Some(match registr::pdf::canvas(s, only) {
        Ok(c) => { ui.ctx().copy_image(egui::ColorImage::from_rgb([c.width, c.height], &c.pixels)); t!("Картинка скопирована").into() }
        Err(x) => x,
    });
}
/// The numbers in the chosen cells, each cell once.
pub fn numbers(s: &Sheet) -> Vec<Decimal> {
    let d = s.data.borrow();
    let lay = Lay::of(&d, &s.folded.borrow());
    let mut at = BTreeSet::new();
    for [t, a, b, r] in s.chosen.borrow().iter() { for y in *t..=(*b).min(d.rows.len().max(1) - 1) { if d.rows.get(y).is_some() && lay.high(y) > 0.0 { for (c, x) in d.rows[y].cells.range(a..=r) { if matches!(x.value, Some(Value::Num(_))) { at.insert((y, *c)); } } } } }
    at.iter().filter_map(|(y, c)| if let Some(Value::Num(n)) = d.rows[*y].cells[c].value { Some(n) } else { None }).collect()
}

/// Draws a document in what is left of `bottom`. `still`: the window of a report: a document with this `id` never changes, its places are counted once, and its charts are shown beside it.
pub fn view(ui: &mut Ui, l: &Look, o: &Rc<Obj>, id: egui::Id, bottom: f32, still: bool, done: &mut Done) {
    let Some(s) = sheet(o) else { return };
    let d = s.data.borrow();
    let (rows, cols) = d.size();
    let high = (bottom - ui.cursor().top() - 4.0).max(if still { 80.0 } else { 240.0 });
    if rows == 0 {
        egui::Frame::NONE.stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(12).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(t!("Документ пуст")).size(TEXT).color(l.muted)) });
        return
    }
    let lay = if still {
        type Kept = (egui::Id, BTreeSet<usize>, (usize, bool), Arc<Lay>);
        let slot = egui::Id::unique("lay");
        let kept: Option<Kept> = ui.data(|d| d.get_temp(slot));
        let how = (done.skip.min(rows - 1), done.charts);
        match kept.filter(|k| k.0 == id && k.1 == *s.folded.borrow() && k.2 == how) { Some(k) => k.3, None => {
            let mut x = if how.1 { Lay::with_charts(&d, &s.folded.borrow()) } else { Lay::of(&d, &s.folded.borrow()) };
            let up = x.tops[how.0];
            for t in &mut x.tops { *t = (*t - up).max(0.0) }
            let x = Arc::new(x);
            ui.data_mut(|m| { m.insert_temp::<Kept>(slot, (id, s.folded.borrow().clone(), how, x.clone())); });
            x
        } }
    } else { Arc::new(Lay::with_charts(&d, &s.folded.borrow())) };
    let gutter = if lay.folds.is_empty() { 8.0 } else { 26.0 };
    let fixed = s.number("фиксациясверху").min(rows);
    // a chart goes away with the rows above it, only what is under it stays
    let free = (0..fixed).rev().find(|r| lay.plot(*r).is_some()).map_or(0, |r| r + 1);
    // columns at the left that stay in place when the document is scrolled to the right
    let edges = lay.main();
    let side_w = edges[s.number("фиксацияслева").min(edges.len() - 1)] * ZOOM;
    // only the look on the screen: what is printed and saved keeps the colours of the document
    let dark = l.dark && !as_paper(ui);
    let paper = if dark { paint(night([255; 3])) } else { Color32::WHITE };
    egui::Frame::NONE.stroke(if still { Stroke::NONE } else { Stroke::new(1.0, l.line) }).corner_radius(if still { 0.0 } else { 4.0 }).fill(paper).inner_margin(if still { 0 } else { 1 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ScrollArea::both().id_salt(id).max_height(high).auto_shrink([false, !still]).show_viewport(ui, |ui, view| {
            let (_, resp) = ui.allocate_exact_size(vec2((lay.wide * ZOOM + gutter + 8.0).max(ui.available_width()), lay.deep(&d) * ZOOM + 16.0), Sense::click_and_drag());
            let at = resp.rect.min + vec2(gutter, 8.0);
            let clip = ui.clip_rect();
            let y_of = |r: usize| lay.tops[r] * ZOOM;
            let mark = |ui: &Ui, to: usize, from: usize, down: f32| for [t, a, b, r] in s.chosen.borrow().iter().copied() { if t < to && b >= from && t < rows { let q = place(&lay, at, ZOOM, t, a, (r - a, b - t)).translate(vec2(0.0, down)); if q.height() > 0.0 { ui.painter().rect_filled(q, 0.0, l.main.gamma_multiply(if dark { 0.25 } else { 0.12 })); ui.painter().rect_stroke(q, 0.0, Stroke::new(1.0, if dark { l.acc } else { l.main }), StrokeKind::Inside); } } };
            let picked = |ui: &Ui, to: usize, from: usize, down: f32| for [t, a, b, r] in done.marks.iter().copied().filter(|m| m[0] < to && m[2] >= from && m[2] < rows) {
                let q = place(&lay, at, ZOOM, t, a, (r - a, b - t)).translate(vec2(0.0, down));
                if q.height() <= 0.0 { continue }
                ui.painter().rect_filled(q, 0.0, l.acc.gamma_multiply(if dark { 0.24 } else { 0.18 }));
                if a == 0 { ui.painter().rect_filled(Rect::from_min_size(q.min, vec2(3.0, q.height())), 0.0, if dark { l.acc } else { l.main }); }
            };
            // a joined cell may begin above what is seen
            let row_at = |y: f32| lay.tops.partition_point(|t| *t * ZOOM <= y).saturating_sub(1).min(rows - 1);
            let first = row_at(view.top() - 8.0);
            let from = (first.saturating_sub(40)..=first).find(|r| d.rows[*r].cells.values().any(|c| r + c.span.1 >= first)).unwrap_or(first);
            let to = lay.tops.partition_point(|t| *t * ZOOM < view.bottom()).min(rows);
            lay.draw(ui.painter(), &d, from, to, at, ZOOM, dark);
            picked(ui, to, from, 0.0);
            mark(ui, to, from, 0.0);
            let chevron = |r: usize| Rect::from_min_size(pos2(at.x - 25.0, at.y + y_of(r) + (lay.high(r) * ZOOM - 24.0) / 2.0), vec2(24.0, 24.0));
            let over = resp.hover_pos();
            // what a window asks for goes to the middle, the keyboard moves no more than it must
            let asked = done.show.is_some();
            for (r, shut) in lay.folds.range(from..to) {
                if lay.high(*r) <= 0.0 { continue }
                let q = chevron(*r);
                let hot = over.is_some_and(|p| q.contains(p));
                if hot { ui.painter().rect_filled(q, 4.0, if dark { l.hover } else { Color32::from_gray(0xEE) }); }
                icon(ui, q.center(), if *shut { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, 14.0, if dark { if hot { l.text } else { l.muted } } else { Color32::from_gray(if hot { 0x20 } else { 0x60 }) });
            }
            let shift = (view.top() - 8.0).max(0.0);
            let strip = y_of(fixed) - y_of(free);
            let stuck = strip > 0.0 && shift > y_of(free) && strip < view.height() / 2.0;
            if stuck {
                let r = Rect::from_min_size(clip.min, vec2(clip.width(), strip));
                ui.painter().rect_filled(r, 0.0, paper);
                let mut top = ui.new_child(egui::UiBuilder::new().max_rect(r));
                top.set_clip_rect(r.expand2(vec2(0.0, 1.0)).intersect(clip));
                lay.draw(top.painter(), &d, free, fixed, pos2(at.x, clip.top() - y_of(free)), ZOOM, dark);
                picked(&top, fixed, free, clip.top() - at.y - y_of(free));
                mark(&top, fixed, free, clip.top() - at.y - y_of(free));
                ui.painter().hline(clip.x_range(), r.bottom(), Stroke::new(1.0, if dark { l.line } else { Color32::from_gray(0xB0) }));
            }
            let side = side_w > 0.0 && view.left() > 0.0 && side_w < view.width() / 2.0;
            let side_x = clip.left() + gutter;
            if side {
                let r = Rect::from_min_size(pos2(side_x, clip.top()), vec2(side_w, clip.height()));
                ui.painter().rect_filled(r, 0.0, paper);
                let p = ui.painter().with_clip_rect(r.intersect(clip));
                lay.draw(&p, &d, from, to, pos2(side_x, at.y), ZOOM, dark);
                if stuck {
                    // the corner: the header over the columns that stay
                    let c = Rect::from_min_size(r.min, vec2(side_w, strip));
                    let p = ui.painter().with_clip_rect(c.intersect(clip));
                    p.rect_filled(c, 0.0, paper);
                    lay.draw(&p, &d, free, fixed, pos2(side_x, clip.top() - y_of(free)), ZOOM, dark);
                }
                ui.painter().vline(r.right(), clip.y_range(), Stroke::new(1.0, if dark { l.line } else { Color32::from_gray(0xB0) }));
            }
            let head = |p: Pos2| stuck && p.y - clip.top() < strip;
            let under = |p: Pos2| {
                let r = row_at(if head(p) { p.y - clip.top() + y_of(free) } else { p.y - at.y });
                let x = if side && p.x - side_x < side_w { p.x - side_x } else { p.x - at.x };
                let c = lay.lefts[r].partition_point(|t| *t * ZOOM <= x).saturating_sub(1).min(cols.max(1) - 1);
                d.owner(r, c)
            };
            let turn = |r: usize| { let mut f = s.folded.borrow_mut(); if !f.remove(&r) { f.insert(r); } };
            let fold = |p: Pos2| if head(p) || p.x >= at.x { None } else { let r = row_at(p.y - at.y); (lay.folds.contains_key(&r) && p.x < at.x).then_some(r) };
            let drawn = over.filter(|p| !head(*p)).and_then(|p| d.pictures.iter().rev().filter_map(|x| x.gantt.as_ref().map(|g| (g, lay.frame(x)))).find_map(|(g, f)| { let q = (p - at) / ZOOM; (q.x >= f[0] && q.x < f[2] && q.y >= f[1] && q.y < f[3]).then(|| (g, g.at(f[2] - f[0], f[3] - f[1], q.x - f[0], q.y - f[1]))) }));
            if let Some((g, hit)) = drawn {
                if hit.fold.is_some() || hit.details.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand) }
                if let Some(id) = hit.fold.filter(|_| resp.clicked()) { g.fold(id) }
                if resp.double_clicked() { done.part = hit.details }
                if !hit.tip.is_empty() { resp.clone().on_hover_text_at_pointer(hit.tip); }
            } else if let Some(r) = over.and_then(fold) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if resp.clicked() { turn(r); done.chosen = true }
            } else if let Some(p) = resp.interact_pointer_pos() {
                // a drag begins where the button went down
                let p = if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).unwrap_or(p) } else { p };
                let (r, c) = under(p);
                let from = id.with("from");
                let more = ui.input(|i| i.modifiers);
                let start: Option<(usize, usize)> = ui.data(|d| d.get_temp(from));
                let mut v = s.chosen.borrow_mut();
                let begins = resp.drag_started() || resp.clicked() && !resp.double_clicked();
                if begins && lay.plot(r).is_some() {
                    // a chart has no cells: nothing begins on it
                    ui.data_mut(|d| d.remove::<(usize, usize)>(from));
                } else if begins {
                    let span = d.rows[r].cells.get(&c).map_or((0, 0), |x| x.span);
                    let one = [r, c, (r + span.1).min(rows - 1), c + span.0];
                    match (start, v.last_mut()) {
                        (Some((a, b)), Some(x)) if more.shift => *x = [a.min(r), b.min(c), a.max(r), b.max(c)],
                        _ => {
                            // chosen a second time with Ctrl: taken away
                            let was = more.command && resp.clicked() && v.contains(&one);
                            if more.command { v.retain(|x| *x != one) } else { v.clear() }
                            if !was { v.push(one) }
                            ui.data_mut(|d| d.insert_temp(from, (r, c)));
                        }
                    }
                    done.chosen = true;
                    resp.request_focus();
                } else if resp.dragged() && let Some((a, b)) = start {
                    let now = [a.min(r), b.min(c), a.max(r), b.max(c)];
                    if let Some(x) = v.last_mut() { if *x != now { *x = now; done.chosen = true } }
                }
                if resp.double_clicked() { done.open = Some((r, c)) }
            }
            // the other button: what it is pressed on is chosen, unless it is already
            if resp.secondary_clicked() && let Some(p) = resp.interact_pointer_pos() && fold(p).is_none() {
                let (r, c) = under(p);
                let mut v = s.chosen.borrow_mut();
                if lay.plot(r).is_none() && !v.iter().any(|[t, a, b, e]| (*t..=*b).contains(&r) && (*a..=*e).contains(&c)) {
                    let span = d.rows[r].cells.get(&c).map_or((0, 0), |x| x.span);
                    *v = vec![[r, c, (r + span.1).min(rows - 1), c + span.0]];
                    ui.data_mut(|d| d.insert_temp(id.with("from"), (r, c)));
                    done.chosen = true;
                }
            }
            resp.context_menu(|ui| {
                let last = s.chosen.borrow().last().copied();
                if ui.add_enabled(last.is_some(), egui::Button::new(t!("Копировать")).shortcut_text("Ctrl+C")).clicked() && let Some(q) = last { ui.copy_text(table(&d, &lay, q)) }
                if ui.add_enabled(last.is_some(), egui::Button::new(t!("Копировать как картинку")).shortcut_text("Ctrl+Shift+C")).clicked() { copy_picture(ui, s, last, done) }
                if ui.button(t!("Весь документ как картинку")).clicked() { copy_picture(ui, s, None, done) }
            });
            if let Some(r) = done.show.take().filter(|r| *r < rows) {
                let q = Rect::from_min_size(pos2(clip.left(), at.y + y_of(r) - if r >= fixed && strip > 0.0 { strip } else { 0.0 }), vec2(1.0, y_of(r + 1) - y_of(r) + if r >= fixed && strip > 0.0 { strip } else { 0.0 }));
                if !clip.shrink2(vec2(0.0, 6.0)).contains_rect(q) { if asked { ui.scroll_to_rect(q, Some(egui::Align::Center)) } else { ui.scroll_to_rect(q.expand2(vec2(0.0, 8.0)), None) } }
            }
            if let Some(p) = over { if fold(p).is_none() { let (r, c) = under(p); if let Some(t) = d.rows[r].cells.get(&c).and_then(|x| x.note.as_deref()) { resp.clone().on_hover_text_at_pointer(t); } } }
            if let Some(p) = over { if fold(p).is_none() { let (r, c) = under(p); if d.rows[r].cells.get(&c).is_some_and(|x| matches!(x.details, Some(Value::Ref(_, id)) if id != [0; 16])) { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand) } } }
            if resp.has_focus() {
                // arrows go from cell to cell, not from button to button
                ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
                let step = |k: Key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
                let (down, side) = (step(Key::ArrowDown) as i64 - step(Key::ArrowUp) as i64, step(Key::ArrowRight) as i64 - step(Key::ArrowLeft) as i64);
                let was = s.chosen.borrow().last().copied();
                if let (Some([t, a, b, r]), true) = (was, down != 0 || side != 0) {
                    let mut y = if down > 0 { b } else { t } as i64;
                    if down != 0 { loop { y += down; if y < 0 || y >= rows as i64 || lay.high(y as usize) > 0.0 && lay.plot(y as usize).is_none() { break } } }
                    let x = if side > 0 { r as i64 + 1 } else { a as i64 + side };
                    if (0..rows as i64).contains(&y) && (0..cols as i64).contains(&x) {
                        let (y, x) = d.owner(y as usize, x as usize);
                        let span = d.rows[y].cells.get(&x).map_or((0, 0), |c| c.span);
                        *s.chosen.borrow_mut() = vec![[y, x, (y + span.1).min(rows - 1), x + span.0]];
                        ui.data_mut(|d| d.insert_temp(id.with("from"), (y, x)));
                        (done.chosen, done.show) = (true, Some(y));
                    }
                }
                if let (Some([t, a, ..]), true) = (was, step(Key::Enter)) { done.open = Some((t, a)) }
                let last = s.chosen.borrow().last().copied();
                if let Some([t, ..]) = last { if let Some(shut) = lay.folds.get(&t) { if ui.input(|i| i.key_pressed(if *shut { Key::Plus } else { Key::Minus })) { turn(t); done.chosen = true } } }
                if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)) || i.modifiers.command && i.key_pressed(Key::C)) {
                    if ui.input(|i| i.modifiers.shift) { copy_picture(ui, s, last, done) } else if let Some(q) = last { ui.copy_text(table(&d, &lay, q)) }
                }
            }
        });
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dark_document_can_be_read() {
        assert_eq!((night([255; 3]), night([0; 3])), ([31; 3], [219; 3]));
        for back in [[255, 255, 255], [0xDF, 0xF1, 0xEC], [0xF3, 0xF3, 0xF3], [255, 255, 0], [255, 200, 200], [0, 0x80, 0x5A]] {
            for fore in [[0, 0, 0], [0, 0, 255], [200, 0, 0], [0, 0x80, 0x5A], [255, 255, 255]] {
                let c = contrast(inks(fore, back, true), shade(back));
                assert!(if contrast(fore, back) < 1.3 { c < 1.5 } else { c >= 4.5 }, "{fore:?} on {back:?}: {c}");
            }
        }
        // light paper is as it was
        assert_eq!(inks([1, 2, 3], [255; 3], false), [1, 2, 3]);
    }
    /// A name, a chart, a header and 60 numbers.
    fn doc(kind: &str) -> Rc<Obj> {
        use registr::chart::{Chart, Series};
        use registr::sheet::{Row, Style};
        let style = Rc::new(Style { border: [Some(1); 4], ..Default::default() });
        let row = |t: String, n: Option<i64>| Row { cells: [(0, Cell { text: t, style: style.clone(), value: n.map(Value::int), ..Default::default() })].into(), height: Some(60.0), ..Default::default() };
        let one = |k: i64| Series { name: format!("Товар {k}"), values: [40, 90, -20, 60].map(|x: i64| Some((x + k * 20).into())).into(), sum: 0, own: String::new(), key: vec![] };
        let chart = Chart::new(kind, "Продажи".into(), ["Январь", "Февраль", "Март", "Апрель"].map(String::from).into(), vec![one(0), one(1)]);
        let mut rows = vec![row("Отчёт".into(), None), Row { chart: Some(Rc::new(chart)), height: Some(0.0), ..Default::default() }, row("Шапка".into(), None)];
        rows.extend((0..60).map(|k| row(k.to_string(), Some(k))));
        let s = Sheet::new(Data { rows, ..Default::default() });
        s.props.borrow_mut().insert("фиксациясверху", Value::int(3));
        Rc::new(Obj::Sheet(Box::new(s)))
    }
    /// A frame of a window with a document in it.
    fn frame(c: &egui::Context, o: &Rc<Obj>, dark: bool, still: bool, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))), events, ..Default::default() };
        let mut out = c.run_ui(input, |ui| { if crate::look::ready(ui.ctx(), dark) { view(ui, crate::look::of(dark), o, egui::Id::unique("doc"), 700.0, still, &mut Done::default()) } });
        // nobody shows them
        out.textures_delta.clear();
    }
    #[test]
    fn a_bar_code_is_drawn_of_boxes_on_whole_dots() {
        let i = registr::picture::Image::new(registr::barcode::Code::new(registr::barcode::Kind::Ean8, "9638507").png().unwrap()).unwrap();
        let c = egui::Context::default();
        c.set_pixels_per_point(1.5);
        let mut out = c.run_ui(egui::RawInput::default(), |ui| bars(ui.painter(), Rect::from_min_size(pos2(3.3, 5.1), vec2(131.0, 70.0)), i.bars().unwrap()));
        out.textures_delta.clear();
        let mesh = out.shapes.iter().find_map(|s| if let egui::Shape::Mesh(m) = &s.shape { Some(m.clone()) } else { None }).unwrap();
        // paper, then 22 bars of 4 corners
        assert_eq!((mesh.vertices.len(), mesh.vertices[4..].iter().filter(|v| v.color == Color32::BLACK).count()), (23 * 4, 22 * 4));
        assert!(mesh.vertices[4..].iter().all(|v| { let x = v.pos.x * 1.5; (x - x.round()).abs() < 0.001 }));
        assert_eq!(out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::Text(_))).count(), 8);
    }
    #[test]
    fn cells_under_a_chart_are_chosen_where_they_are_seen() {
        let c = egui::Context::default();
        let o = doc("Гистограмма");
        let s = sheet(&o).unwrap();
        for _ in 0..3 { frame(&c, &o, false, false, vec![]); }
        let hit = |x: f32, y: f32, still: bool| {
            let at = pos2(x, y);
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(&c, &o, false, still, vec![egui::Event::PointerMoved(at)]);
            frame(&c, &o, false, still, vec![button(true)]);
            frame(&c, &o, false, still, vec![button(false)]);
            s.chosen.borrow().clone()
        };
        // the fifth number: 20 pixels for the name, 274 for the chart, then the header and four numbers
        let y = |rows: f32, chart: f32| 9.0 + (20.0 * rows + chart + 10.0) * ZOOM;
        assert_eq!(hit(30.0, y(6.0, 274.0), false), [[7, 0, 7, 0]]);
        assert_eq!(numbers(s), [4.into()]);
        // the window of a report shows the chart elsewhere: its row takes no place
        assert_eq!(hit(30.0, y(7.0, 0.0), true), [[8, 0, 8, 0]]);
        assert_eq!(hit(30.0, y(6.0, 274.0), false), [[7, 0, 7, 0]]);
        // nothing is chosen on the chart itself
        assert_eq!(hit(30.0, y(3.0, 0.0), false), [[7, 0, 7, 0]]);
        // below the chart only the header stays at the top
        let far = vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -600.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() }];
        frame(&c, &o, false, false, far);
        for _ in 0..60 { frame(&c, &o, false, false, vec![]); }
        assert_eq!(hit(30.0, 12.0, false), [[2, 0, 2, 0]]);
        assert!(hit(30.0, 60.0, false)[0][0] > 12);
    }
}
