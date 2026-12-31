//! The dialog of `ДиалогВыбораШрифта`: fonts of the computer, each in its own letters, a size, styles and a sample.
use crate::card::{card, mark, short};
use crate::look::{self, Look, main_button, plain_button};
use crate::typefaces::{self, Face, Family};
use crate::icons;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Context, FontData, FontFamily, FontId, Id, Key, Margin, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::input::font_answer;
use registr::sheet::Font;
use registr::value::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

const ROW: f32 = 36.0;
/// So many fonts are held at once: the rest is read again when it is seen again.
const HELD: usize = 48;
/// A larger file would stop the window for too long.
const GREAT: u64 = 64 << 20;
/// Points of a font are of 1/72 of an inch, those of the screen of 1/96.
const POINT: f32 = 96.0 / 72.0;

pub struct Choice {
    font: Font, query: String, size: String, families: Option<Arc<Vec<Family>>>, begun: bool, /** The chosen row is brought into sight. */ reveal: bool,
    list: Receiver<Vec<Family>>, order: Sender<(String, PathBuf, u32)>, come: Receiver<(String, Option<FontData>)>,
    asked: HashSet<String>, held: HashMap<String, Arc<FontData>>,
}
fn number(t: &str) -> Option<f32> { t.trim().replace(',', ".").parse().ok().filter(|n| (1.0..=999.0).contains(n)) }
fn load(path: &PathBuf, index: u32) -> Option<FontData> {
    if std::fs::metadata(path).ok()?.len() > GREAT { return None }
    let mut d = FontData::from_blob(Arc::new(std::fs::read(path).ok()?), index);
    // hints would make it look through every letter of the font first
    d.tweak.hinting = Some(false);
    Some(d)
}
impl Choice {
    pub fn new(font: Option<Font>) -> Choice {
        let ((tell, list), (order, orders), (give, come)) = (channel(), channel::<(String, PathBuf, u32)>(), channel());
        std::thread::spawn(move || {
            if tell.send(typefaces::all()).is_err() { return }
            for (key, path, index) in orders { if give.send((key, load(&path, index))).is_err() { return } }
        });
        let font = font.unwrap_or_default();
        Choice { size: font.size.to_string().replace('.', ","), font, query: String::new(), families: None, begun: false, reveal: true, list, order, come, asked: HashSet::new(), held: HashMap::new() }
    }
    /// The letters of a face when they are here already; else they are asked for.
    fn letters(&mut self, ctx: &Context, f: &Face) -> FontFamily {
        let family = FontFamily::Name(f.key().into());
        if ctx.fonts(|x| x.definitions().families.contains_key(&family)) { return family }
        if self.asked.insert(f.key()) { let _ = self.order.send((f.key(), f.path.clone(), f.index)); }
        FontFamily::Proportional
    }
    /// Takes what the thread has read.
    fn take(&mut self, ctx: &Context) {
        if self.families.is_none() {
            if let Ok(mut v) = self.list.try_recv() {
                // the font that was given is not lost when this computer has none
                if !v.iter().any(|f| f.name.eq_ignore_ascii_case(&self.font.name)) { let at = v.partition_point(|f| f.name.to_lowercase() < self.font.name.to_lowercase()); v.insert(at, Family { name: self.font.name.clone(), faces: vec![] }) }
                self.families = Some(Arc::new(v));
            }
        }
        let new: Vec<_> = self.come.try_iter().filter_map(|(k, d)| Some((k, Arc::new(d?)))).collect();
        if new.is_empty() { return }
        if self.held.len() > HELD { self.held.clear(); self.asked = new.iter().map(|x| x.0.clone()).collect() }
        self.held.extend(new);
        let mut all = look::fonts();
        for (k, d) in &self.held {
            all.font_data.insert(k.clone(), d.clone());
            // letters that it has not are of the window
            all.families.insert(FontFamily::Name(k.as_str().into()), [k.as_str(), "inter", "mono"].map(String::from).into());
        }
        ctx.set_fonts(all);
    }
    /// `Some(value)`: the answer; `Неопределено` when the person does not want to give one.
    pub fn draw(&mut self, ctx: &Context, l: &Look) -> Option<Value> {
        self.take(ctx);
        if self.families.is_none() || self.asked.iter().any(|k| !self.held.contains_key(k)) { ctx.request_repaint_after(std::time::Duration::from_millis(30)) }
        let (mut ok, mut enter, mut no, mut auto) = (ctx.input_mut(|k| k.consume_key(Modifiers::COMMAND, Key::Enter)), false, false, false);
        let good = number(&self.size);

        let shut = card(ctx, l, "font", t!("Шрифт"), 460.0, |ui| enter = self.body(ui, l, good), |ui| {
            ui.add_enabled_ui(good.is_some(), |ui| ok |= main_button(ui, l, "", t!("Выбрать"), "Enter").clicked());
            no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| auto = look::link(ui, l, "", t!("Как в стиле")).clicked());
        });
        let answer = match good {
            _ if auto => font_answer(None),
            Some(size) if ok || enter => font_answer(Some(Font { size, ..self.font.clone() })),
            _ if no || shut => Value::Undefined,
            _ => return None,
        };
        if !self.held.is_empty() { ctx.set_fonts(look::fonts()) }
        Some(answer)
    }
    /// Everything between the heading and the buttons; true: Enter was pressed in a field.
    fn body(&mut self, ui: &mut Ui, l: &Look, good: Option<f32>) -> bool {
        let mut enter = false;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let id = Id::unique("font query");
            // the arrows go over the list while a name is typed
            let step = if ui.memory(|m| m.has_focus(id)) { ui.input_mut(|k| k.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize - k.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize) } else { 0 };
            let r = ui.add(egui::TextEdit::singleline(&mut self.query).id(id).desired_width(ui.available_width() - 64.0).margin(Margin { left: 34, right: 10, top: 7, bottom: 7 }).hint_text(RichText::new(t!("Название шрифта")).color(l.muted)));
            look::icon(ui, pos2(r.rect.left() + 19.0, r.rect.center().y), icons::SEARCH, 16.0, l.muted);
            if !self.begun { r.request_focus(); self.begun = !ui.is_sizing_pass() && ui.is_enabled() && r.has_focus(); ui.ctx().request_repaint() }
            enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if step != 0 { self.step(step) }
            enter |= short(ui, l, "font size", t!("Размер"), "", 56.0, good.is_some(), &mut self.size);
        });
        ui.add_space(8.0);

        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 216.0), Sense::hover());
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, l.line), StrokeKind::Inside);
        ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink(1.0)), |ui| self.list(ui, l));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let t = |t: &str| RichText::new(t);
            mark(ui, l, t("B").font(look::bold(look::TEXT)), t!("Полужирный"), &mut self.font.bold).on_hover_text(t!("Полужирный"));
            mark(ui, l, t("I").italics(), t!("Наклонный"), &mut self.font.italic).on_hover_text(t!("Наклонный"));
            mark(ui, l, t("U").underline(), t!("Подчёркнутый"), &mut self.font.under).on_hover_text(t!("Подчёркнутый"));
            mark(ui, l, t("S").strikethrough(), t!("Зачёркнутый"), &mut self.font.strike).on_hover_text(t!("Зачёркнутый"));
        });
        ui.add_space(16.0);
        self.sample(ui, l, good.unwrap_or(14.0));
        enter
    }
    fn all(&self) -> &[Family] { self.families.as_ref().map_or(&[], |v| v.as_slice()) }
    fn found(&self) -> Vec<usize> { let q = self.query.trim().to_lowercase(); self.all().iter().enumerate().filter(|f| f.1.name.to_lowercase().contains(&q)).map(|f| f.0).collect() }
    fn chosen(&self) -> Option<&Family> { self.all().iter().find(|f| f.name.eq_ignore_ascii_case(&self.font.name)) }
    fn step(&mut self, by: isize) {
        let Some(all) = &self.families else { return };
        let found = self.found();
        let Some(last) = found.len().checked_sub(1) else { return };
        let to = found.iter().position(|k| all[*k].name.eq_ignore_ascii_case(&self.font.name)).map_or(0, |k| k.saturating_add_signed(by).min(last));
        self.font.name = all[found[to]].name.clone();
        self.reveal = true;
    }
    fn list(&mut self, ui: &mut Ui, l: &Look) {
        let Some(all) = self.families.clone() else { return };
        let found = self.found();
        if found.is_empty() { ui.centered_and_justified(|ui| ui.label(RichText::new(t!("Ничего не найдено")).color(l.muted))); return }
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if std::mem::take(&mut self.reveal) { if let Some(k) = found.iter().position(|k| all[*k].name.eq_ignore_ascii_case(&self.font.name)) { area = area.vertical_scroll_offset((k as f32 - 2.0).max(0.0) * ROW) } }
        area.show_rows(ui, ROW, found.len(), |ui, rows| for k in rows {
            let f = &all[found[k]];
            let on = f.name.eq_ignore_ascii_case(&self.font.name);
            let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
            if on || e.hovered() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); }
            let family = f.face(false, false).map_or(FontFamily::Proportional, |x| self.letters(ui.ctx(), x));
            look::text(&ui.new_child(egui::UiBuilder::new().max_rect(r)), pos2(r.left() + 12.0, r.center().y), &f.name, FontId::new(16.0, family), l.text, r.width() - 24.0);
            look::focus(ui, &e, l);
            if look::named(e, egui::Role::Button, &f.name).clicked() { self.font.name = f.name.clone() }
        });
    }
    /// A line in the chosen font as large as it will be.
    fn sample(&mut self, ui: &mut Ui, l: &Look, size: f32) {
        let (bold, italic) = (self.font.bold, self.font.italic);
        let face = self.chosen().and_then(|f| f.face(bold, italic)).cloned();
        let family = face.as_ref().map_or(if bold { look::bold(1.0).family } else { FontFamily::Proportional }, |f| self.letters(ui.ctx(), f));
        // a font without such a style: the letters are leaned, or drawn twice
        let (lean, twice) = (italic && face.as_ref().is_none_or(|f| !f.italic), bold && face.as_ref().is_some_and(|f| f.weight < 600));
        let line = |on| if on { Stroke::new((size * POINT / 14.0).max(1.0), l.text) } else { Stroke::NONE };
        let format = TextFormat { font_id: FontId::new(size * POINT, family), color: l.text, italics: lean, underline: line(self.font.under), strikethrough: line(self.font.strike), ..Default::default() };
        let mut job = LayoutJob::single_section(t!("Отчёт о продажах: 1 250 000,00 сум").into(), format);
        job.wrap.max_width = ui.available_width() - 24.0;
        job.halign = egui::Align::Center;
        let g = ui.painter().layout_job(job);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 24.0).clamp(92.0, 180.0)), Sense::hover());
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, l.line), StrokeKind::Inside);
        let at = pos2(r.center().x, (r.center().y - g.size().y / 2.0).max(r.top() + 12.0));
        let p = ui.painter().with_clip_rect(Rect::from_min_max(r.min, r.max).shrink(1.0).intersect(ui.clip_rect()));
        if twice { p.galley(at + vec2((size / 24.0).max(0.5), 0.0), g.clone(), l.text); }
        p.galley(at, g, l.text);
    }
}
