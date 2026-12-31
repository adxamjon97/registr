//! One line above the rows: the filter that is set again and again may stay for good, and may be let go. The mockup is `docs/taklif.html`.
use super::*;
use registr::feed::Habit;
use registr::meta::Ty;
use registr::usage::Answer;

#[derive(Default)]
enum Say { #[default] No, /** Shall it stay? */ Ask(Habit), /** It stays; whether the list was narrowed to it before. */ Stays(Habit, bool), /** The person has taken off what the list opens with. */ Off(Habit) }
/// What the list has to do after a press.
pub enum Turn { /** Only the rows with it. */ On(Habit), /** Any rows again. */ Off(Habit) }
#[derive(Default)]
pub struct Hint { say: Say, /** Filters that are let alone until the list is opened anew. */ left: Vec<String> }
impl Hint {
    /// The list was opened or narrowed in another way. `now`: its filters, by names in lower case.
    pub fn look(&mut self, i: &Interp, place: &str, ty: &dyn Fn(&str) -> Option<Ty>, now: &[(String, Value)]) {
        if let Say::Stays(h, _) = &self.say { if now.iter().any(|x| x.0 == h.field && x.1.eq(&h.value)) { return } }
        let on = |h: &Habit| now.iter().any(|x| x.0 == h.field && x.1.eq(&h.value));
        let off = i.pinned_filters(place, ty).into_iter().find(|h| !on(h) && !self.left.contains(&h.field));
        self.say = match off { Some(h) => Say::Off(h), None => i.habit(place, ty).map_or(Say::No, Say::Ask) };
    }
    /// `label`: how a column is called. `Err`: what went wrong.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, label: &dyn Fn(&str) -> String, narrowed: &dyn Fn(&Habit) -> bool) -> Result<Option<Turn>, String> {
        let what = |h: &Habit| format!("{}: {}", label(&h.field), h.text);
        let (pic, t, acts) = match &self.say {
            Say::No => return Ok(None),
            Say::Ask(h) => (icons::LIGHTBULB, t!("Вы часто выбираете здесь «{what}». Всегда открывать так?", what = what(h)), vec![("", t!("Да")), ("", t!("Не сейчас")), ("", t!("Больше не спрашивать"))]),
            Say::Stays(h, _) => (icons::CIRCLE_CHECK, t!("Теперь список открывается с отбором «{what}».", what = what(h)), vec![(icons::UNDO_2, t!("Вернуть"))]),
            Say::Off(h) => (icons::LIGHTBULB, t!("Этот список открывается с отбором «{what}».", what = what(h)), vec![("", t!("Оставить")), ("", t!("Больше не нужно"))]),
        };
        let hit = bar(ui, l, pic, &t, &acts);
        let Some(n) = hit else { return Ok(None) };
        match std::mem::take(&mut self.say) {
            Say::Ask(h) => {
                i.answer_habit(&h, [Answer::Yes, Answer::No, Answer::Never][n])?;
                if n > 0 { return Ok(None) }
                self.say = Say::Stays(h.clone(), narrowed(&h));
                Ok(Some(Turn::On(h)))
            }
            // taken back: it may be asked again in a month
            Say::Stays(h, was) => { i.pin_filter(&h, false)?; i.answer_habit(&h, Answer::No)?; Ok((!was).then_some(Turn::Off(h))) }
            Say::Off(h) => { if n == 1 { i.pin_filter(&h, false)? } self.left.push(h.field); Ok(None) }
            Say::No => Ok(None),
        }
    }
}
/// An icon, a text and what may be answered; the first answer stands out. In a narrow window the answers go under the text.
fn bar(ui: &mut Ui, l: &Look, pic: &str, t: &str, acts: &[(&str, &str)]) -> Option<usize> {
    let wide: Vec<f32> = acts.iter().enumerate().map(|(n, (p, t))| ui.painter().layout_no_wrap(t.to_string(), if n == 0 { bold(TEXT) } else { sans(TEXT) }, l.text).size().x + 20.0 + if p.is_empty() { 0.0 } else { 22.0 }).collect();
    let (room, all) = (ui.available_width(), wide.iter().sum::<f32>());
    let said = ui.painter().layout_no_wrap(t.into(), sans(TEXT), l.text);
    let below = said.size().x + all + 60.0 > room;
    let g = if below { ui.painter().layout(t.into(), sans(TEXT), l.text, room - 52.0) } else { said };
    let head = g.size().y.max(20.0) + 20.0;
    let (r, e) = ui.allocate_exact_size(vec2(room, if below { head + 32.0 } else { head }), Sense::hover());
    let n = t.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &n));
    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
    icon(ui, pos2(r.left() + 21.0, r.top() + head / 2.0), pic, 17.0, l.acc);
    ui.painter().galley(pos2(r.left() + 38.0, r.top() + (head - g.size().y) / 2.0), g, l.text);
    let mut x = if below { r.left() + 28.0 } else { r.right() - 4.0 - all };
    let mut hit = None;
    for (n, ((p, t), w)) in acts.iter().zip(&wide).enumerate() {
        let b = egui::Rect::from_min_size(pos2(x, if below { r.bottom() - 36.0 } else { r.center().y - 16.0 }), vec2(*w, 32.0));
        x += w;
        let e = ui.interact(b, Id::unique(("hint", *t)), Sense::click());
        if e.hovered() { ui.painter().rect_filled(b, 6.0, l.sel); }
        if e.has_focus() { ui.painter().rect_stroke(b, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
        let c = if n == 0 { l.acc } else { l.text };
        if !p.is_empty() { icon(ui, pos2(b.left() + 18.0, b.center().y), p, 16.0, c) }
        text(ui, pos2(b.left() + if p.is_empty() { 10.0 } else { 32.0 }, b.center().y), t, if n == 0 { bold(TEXT) } else { sans(TEXT) }, c, *w);
        let name = t.to_string();
        e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if e.clicked() { hit = Some(n) }
    }
    ui.add_space(8.0);
    hit
}
