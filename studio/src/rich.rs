//! The field of a `ФорматированныйДокумент`: it is shown with its looks; a text without any may be typed over.
use crate::look::Look;
use eframe::egui::{self, Color32, CursorIcon, FontFamily, FontId, Frame, Id, Label, Margin, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
use registr::rich::{lines, typed, Line, Part};
use registr::value::Value;

pub enum Did { No, /** A link was pressed. */ Link(String), /** Another text was typed. */ Text(String) }
/// `max`: how high it may be.
pub fn draw(ui: &mut Ui, l: &Look, id: Id, v: &Value, can: bool, max: f32) -> Did {
    let mut did = Did::No;
    if let (true, Some(now)) = (can, typed(v)) {
        let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.clone());
        let r = ScrollArea::vertical().id_salt(id).max_height(max).show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).id(id.with("text")).desired_rows(8).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)))).inner;
        if r.has_focus() { ui.data_mut(|d| { d.insert_temp(id, t); }) } else if r.lost_focus() { ui.data_mut(|d| d.remove::<String>(id)); if t != now { did = Did::Text(t) } }
        return did
    }
    let all = lines(v).unwrap_or_default();
    Frame::NONE.stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ScrollArea::vertical().id_salt(id).max_height(max).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            for x in &all { if let Some(u) = line(ui, l, x) { did = Did::Link(u) } }
        });
    });
    did
}
fn line(ui: &mut Ui, l: &Look, x: &Line) -> Option<String> {
    let mut link = None;
    let lay = match x.side { 1 => egui::Layout::left_to_right(egui::Align::BOTTOM).with_main_wrap(true).with_main_align(egui::Align::Center), 2 => egui::Layout::left_to_right(egui::Align::BOTTOM).with_main_wrap(true).with_main_align(egui::Align::Max), _ => egui::Layout::left_to_right(egui::Align::BOTTOM).with_main_wrap(true) };
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 18.0), lay, |ui| {
        if x.deep > 0 { ui.add_space(16.0 * f32::from(x.deep.min(8))); ui.label(format!("{} ", x.mark)); }
        if x.parts.is_empty() { ui.label(" "); }
        for p in &x.parts { if let Some(u) = part(ui, l, p) { link = Some(u) } }
    });
    link
}
fn part(ui: &mut Ui, l: &Look, p: &Part) -> Option<String> {
    if let Some(i) = &p.image {
        if let Some(t) = crate::sheets::texture(ui.painter(), i) { let k = (ui.available_width() / i.width as f32).min(1.0); ui.image((t.id(), vec2(i.width as f32 * k, i.height as f32 * k))); }
        return None
    }
    if p.text == "\n" { ui.end_row(); return None }
    let k = &p.look;
    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    // black and dark letters are not seen on a dark page
    let fore = k.fore.map(rgb).filter(|c| !l.dark || c.r().max(c.g()).max(c.b()) > 110);
    let mut t = RichText::new(&p.text).color(if k.link.is_empty() { fore.unwrap_or(l.text) } else { l.acc }).font(FontId::new(if k.size > 0.0 { (k.size * 4.0 / 3.0).clamp(8.0, 48.0) } else { 14.0 }, FontFamily::Proportional));
    if k.bold { t = t.strong() }
    if k.italic { t = t.italics() }
    if k.under { t = t.underline() }
    if k.strike { t = t.strikethrough() }
    if let Some(b) = k.back.filter(|_| !l.dark) { t = t.background_color(rgb(b)) }
    if k.link.is_empty() { ui.add(Label::new(t).wrap()); return None }
    ui.add(Label::new(t).wrap().sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked().then(|| k.link.clone())
}
