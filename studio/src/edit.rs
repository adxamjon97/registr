//! The editor of a module: draws only the lines that are seen, so the length of the text does not matter.
use crate::bsl::Problem;
use crate::look::{Look, mono};
use crate::text::{Do, Pos, TAB, Text, byte_at, column};
use eframe::egui::{self, Align2, Event, Key, Modifiers, PointerButton, Rect, Sense, Stroke, Ui, pos2, text::LayoutJob, vec2};
use std::collections::BTreeSet;

pub const SIZE: f32 = 14.0;
const ROW: f32 = 22.0;
const POINT: f32 = 20.0;

pub struct Show<'a> { pub marks: &'a [Problem], pub points: &'a BTreeSet<usize>, /** Where the program stands. */ pub stop: usize, /** The list of completion is open: it takes some keys. */ pub popup: bool, /** Bring the caret to the middle. */ pub reveal: bool }
#[derive(Default)]
pub struct Did { pub edited: bool, pub moved: bool, /** A click beside this line. */ pub gutter: Option<usize>, pub popup: Option<Key>, pub caret: Option<Rect>, pub focused: bool }

pub fn id() -> egui::Id { egui::Id::unique("code") }

fn command(key: Key, m: Modifiers, page: usize) -> Option<(Do, bool)> {
    // on a Mac words go by Alt, elsewhere by Ctrl
    let word = if cfg!(target_os = "macos") { m.alt } else { m.command };
    Some((match key {
        Key::ArrowUp if m.alt => Do::MoveUp,
        Key::ArrowDown if m.alt => Do::MoveDown,
        Key::ArrowLeft => if word { Do::WordLeft } else { Do::Left },
        Key::ArrowRight => if word { Do::WordRight } else { Do::Right },
        Key::ArrowUp => Do::Up(1),
        Key::ArrowDown => Do::Down(1),
        Key::PageUp => Do::Up(page),
        Key::PageDown => Do::Down(page),
        Key::Home => if m.command { Do::DocHome } else { Do::Home },
        Key::End => if m.command { Do::DocEnd } else { Do::End },
        Key::A if m.command => Do::All,
        Key::Z if m.command => if m.shift { Do::Redo } else { Do::Undo },
        Key::Y if m.command => Do::Redo,
        Key::D if m.command => Do::CopyLine,
        Key::Slash if m.command => Do::Comment,
        Key::Backspace => if word { Do::BackWord } else { Do::Back },
        Key::Delete => if word { Do::DeleteWord } else { Do::Delete },
        Key::Enter => Do::Enter,
        Key::Tab => if m.shift { Do::Unindent } else { Do::Indent },
        _ => return None,
    }, m.shift))
}

pub fn show(ui: &mut Ui, l: &Look, t: &mut Text, s: &Show) -> Did {
    let mut did = Did::default();
    let font = mono(SIZE);
    let cell = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж'));
    let gutter = POINT + (t.lines().len().max(100).to_string().len() as f32) * cell + 20.0;
    let area = ui.available_rect_before_wrap();
    let bar = ui.spacing().scroll.allocated_width();
    let resp = ui.interact(Rect::from_min_max(area.min, area.max - vec2(bar + 4.0, 0.0)), id(), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("Текст модуля")));
    ui.memory_mut(|m| m.set_focus_lock_filter(id(), egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: s.popup }));
    let before = (t.caret, t.edits);
    if resp.has_focus() {
        let page = ((area.height() / ROW) as usize).saturating_sub(2).max(1);
        let mut copied = None;
        for e in ui.input(|i| i.events.clone()) {
            match e {
                Event::Text(x) if !x.contains(['\n', '\r']) => t.insert(&x),
                Event::Ime(egui::ImeEvent::Commit(x)) => t.insert(&x),
                Event::Paste(x) => t.insert(&x.replace("\r\n", "\n")),
                Event::Copy => copied = Some(t.copy(false)),
                Event::Cut => copied = Some(t.copy(true)),
                Event::Key { key: key @ (Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Tab | Key::Escape), pressed: true, modifiers: Modifiers::NONE, .. } if s.popup => did.popup = Some(key),
                Event::Key { key, pressed: true, modifiers, .. } => if let Some((d, select)) = command(key, modifiers, page) { t.act(d, select); },
                _ => {}
            }
        }
        if let Some(x) = copied { ui.ctx().copy_text(x) }
    }
    let typed = before != (t.caret, t.edits);
    let height = t.lines().len() as f32 * ROW + area.height() * 0.6;
    let focused = resp.has_focus();
    egui::ScrollArea::both().id_salt("code-scroll").auto_shrink(false).show_viewport(ui, |ui, seen| {
        let first = (seen.min.y / ROW) as usize;
        let last = ((seen.max.y / ROW) as usize + 1).min(t.lines().len());
        // the widest line that has been seen
        let width = t.lines()[first.min(last)..last].iter().map(|x| column(x, x.len())).max().unwrap_or(0) as f32 * cell + gutter + 40.0;
        let wide = ui.data_mut(|d| { let w = d.get_temp_mut_or(id().with("width"), 0.0f32); if width > *w { *w = width } if seen.min.x == 0.0 { *w = width } *w });
        ui.set_min_size(vec2(wide, height));
        let origin = ui.min_rect().min;
        let clip = ui.clip_rect();
        let text_x = origin.x + gutter;
        let place = |p: egui::Pos2, t: &Text| -> Pos { let l = (((p.y - origin.y) / ROW).max(0.0) as usize).min(t.lines().len() - 1); (l, byte_at(&t.lines()[l], (p.x - text_x) / cell)) };
        // the pointer
        if let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            let beside = p.x < clip.left() + gutter;
            if resp.hovered() { ui.ctx().set_cursor_icon(if beside { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Text }) }
            let (pressed, shift) = ui.input(|i| (i.pointer.button_pressed(PointerButton::Primary), i.modifiers.shift));
            let start = ui.data(|d| d.get_temp::<bool>(id().with("select"))).unwrap_or(false);
            if pressed && resp.contains_pointer() {
                resp.request_focus();
                if beside { did.gutter = Some(place(p, t).0 + 1) } else { t.click(place(p, t), 1, shift) }
                ui.data_mut(|d| d.insert_temp(id().with("select"), !beside));
            } else if !beside && resp.triple_clicked() { t.click(place(p, t), 3, false)
            } else if !beside && resp.double_clicked() { t.click(place(p, t), 2, false)
            } else if start && resp.dragged_by(PointerButton::Primary) { t.click(place(p, t), 1, true); if t.anchor == Some(t.caret) { t.anchor = None } }
        }
        let caret_at = |t: &Text| Rect::from_min_size(pos2(text_x + column(&t.lines()[t.caret.0], t.caret.1) as f32 * cell, origin.y + t.caret.0 as f32 * ROW), vec2(2.0, ROW));
        let caret = caret_at(t);
        if s.reveal { ui.scroll_to_rect(caret.expand2(vec2(gutter + 40.0, 0.0)), Some(egui::Align::Center)) }
        else if typed || resp.dragged() && before.0 != t.caret { ui.scroll_to_rect(Rect::from_min_max(caret.min - vec2(gutter + 8.0, ROW), caret.max + vec2(40.0, ROW)), None) }
        // the lines
        let sel = t.selection();
        let p = ui.painter().clone();
        for i in first..last {
            let y = origin.y + i as f32 * ROW;
            let row = Rect::from_min_max(pos2(clip.left(), y), pos2(clip.right(), y + ROW));
            if s.stop == i + 1 { p.rect_filled(row, 0.0, l.stop); }
            if let Some((a, b)) = sel.filter(|(a, b)| a.0 <= i && i <= b.0) {
                let line = &t.lines()[i];
                let x0 = if a.0 == i { column(line, a.1) } else { 0 } as f32;
                let x1 = if b.0 == i { column(line, b.1) as f32 } else { column(line, line.len()) as f32 + 0.6 };
                p.rect_filled(Rect::from_min_max(pos2(text_x + x0 * cell, y), pos2(text_x + x1 * cell, y + ROW)), 0.0, l.acc.gamma_multiply(if focused { 0.3 } else { 0.15 }));
            }
            let spans = t.colours(i);
            let line = &t.lines()[i];
            let g = ui.painter().layout_job(job(line, &spans, l, &font));
            p.galley(pos2(text_x, y + (ROW - g.size().y) / 2.0), g, l.text);
            for m in s.marks.iter().filter(|m| m.line == i + 1) {
                let at = |n: usize| column(line, line.char_indices().nth(n).map_or(line.len(), |x| x.0)) as f32;
                let (a, b) = if m.to == 0 { (at(line.chars().take_while(|c| c.is_whitespace()).count()), at(usize::MAX - 1).max(3.0)) } else { (at(m.from - 1), at(m.to - 1)) };
                wave(&p, text_x + a * cell, text_x + b * cell, y + ROW - 3.0, if m.warn { l.warn } else { l.err });
            }
        }
        if focused && caret.top() < clip.bottom() { p.rect_filled(caret.shrink2(vec2(0.0, 2.0)), 0.0, l.text); }
        // numbers stay in place when the text goes to the side
        p.rect_filled(Rect::from_min_max(clip.min, pos2(clip.left() + gutter - 8.0, clip.bottom())), 0.0, l.bg);
        for i in first..last {
            let y = origin.y + (i as f32 + 0.5) * ROW;
            if s.stop == i + 1 { p.rect_filled(Rect::from_min_max(pos2(clip.left(), y - ROW / 2.0), pos2(clip.left() + gutter - 8.0, y + ROW / 2.0)), 0.0, l.stop); }
            if s.points.contains(&(i + 1)) { p.circle_filled(pos2(clip.left() + 12.0, y), 5.0, l.point); }
            let bad = s.marks.iter().filter(|m| m.line == i + 1).map(|m| if m.warn { l.warn } else { l.err }).next();
            p.text(pos2(clip.left() + gutter - 20.0, y), Align2::RIGHT_CENTER, i + 1, mono(12.0), bad.unwrap_or(if i == t.caret.0 { l.text } else { l.muted }));
        }
        if focused { ui.output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: Default::default(), rect: area, cursor_rect: caret, should_interrupt_composition: false })) }
        did.caret = Some(caret);
    });
    did.edited = t.edits != before.1;
    did.moved = t.caret != before.0;
    did.focused = focused;
    did
}
/// One line in colours; a tab goes to its next stop.
fn job(line: &str, spans: &[(usize, usize, u8)], l: &Look, font: &egui::FontId) -> LayoutJob {
    let mut j = LayoutJob { wrap: egui::text::TextWrapping::no_max_width(), ..Default::default() };
    let (mut at, mut col) = (0, 0);
    let mut put = |t: &str, c| {
        let mut s = String::with_capacity(t.len());
        for x in t.chars() { if x == '\t' { let n = TAB - col % TAB; s.extend(std::iter::repeat_n(' ', n)); col += n } else { s.push(x); col += 1 } }
        j.append(&s, 0.0, egui::TextFormat { font_id: font.clone(), color: c, ..Default::default() });
    };
    for &(a, b, k) in spans {
        if a > at { put(&line[at..a], l.text) }
        put(&line[a..b], l.code[k as usize]);
        at = b;
    }
    put(&line[at..], l.text);
    j
}
fn wave(p: &egui::Painter, a: f32, b: f32, y: f32, color: egui::Color32) {
    let pts: Vec<_> = (0..=((b - a) / 3.0).max(1.0) as usize).map(|i| pos2(a + i as f32 * 3.0, if i % 2 == 0 { y } else { y - 2.5 })).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.0, color)));
}
