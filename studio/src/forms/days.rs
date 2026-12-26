//! The field of a calendar: months side by side, days in the colours the module gives, one day or several of them chosen.
use super::*;
use registr::calendar::Span;
use registr::shown::Dress;
use registr::value::{split_date, DAY};

/// `turn`: how many months a person went on or back; the looks are for this span and this number of `Обновить()`.
#[derive(Default)]
pub(super) struct Days { turn: i64, seen: Option<(Span, i64)>, dress: Vec<Dress> }
const CELL: egui::Vec2 = vec2(28.0, 24.0);

/// The width of a month with the space after it.
pub(super) const MONTH: f32 = CELL.x * 7.0 + 24.0;

impl Managed {
    pub(super) fn calendar(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        let mut d = self.days.remove(&k).unwrap_or_default();
        let s = i.span(&self.f, k, d.turn);
        let now = (s.clone(), i.days_asked(&self.f, k));
        if d.seen.as_ref() != Some(&now) {
            match i.days_dress(&self.f, k, &s) { Ok(x) => d.dress = x, Err(x) => { d.dress = vec![]; self.error = Some((x.to_string(), vec![])) } }
            d.seen = Some(now);
        }
        if self.items[k].title_at != TitleAt::None { caption(ui, l, &i.title_of(&self.f, k)); }
        // the ends are given by the module: there is nothing to turn
        if !self.items[k].look.iter().any(|x| x.0 == "конецпериодаотображения" && matches!(x.1, Value::Date(1..))) {
            ui.horizontal(|ui| {
                if icon_button(ui, l, icons::CHEVRON_LEFT, t!("Предыдущий месяц"), false).clicked() { d.turn -= 1 }
                if icon_button(ui, l, icons::CHEVRON_RIGHT, t!("Следующий месяц"), false).clicked() { d.turn += 1 }
            });
        }
        let chosen = i.chosen_days(&self.f, k);
        let chosen = if chosen.is_empty() { match i.path_value(&self.f, &self.items[k].path) { Ok(Value::Date(v)) if v != 0 => vec![v - v.rem_euclid(DAY)], _ => vec![] } } else { chosen };
        let mut months = vec![];
        let mut at = s.from;
        while at <= s.to && months.len() < 24 { let (y, m, ..) = split_date(at); months.push((y, m, at)); at += 32 * DAY; let (_, _, dd, ..) = split_date(at); at -= (dd as i64 - 1) * DAY + at.rem_euclid(DAY) }
        let one = vec2(MONTH, CELL.y * 7.0 + 30.0);
        let wide = ((ui.available_width() / one.x) as usize).clamp(1, s.wide.max(1));
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), one.y * months.len().div_ceil(wide) as f32), Sense::hover());
        let today = registr::value::now().div_euclid(DAY) * DAY;
        let marked = !self.items[k].look.iter().any(|x| x.0 == "отображатьтекущуюдату" && matches!(x.1, Value::Bool(false)));
        let write = |ui: &Ui, r: Rect, t: &str, f: egui::FontId, c: egui::Color32| { ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, t, f, c); };
        for (n, (y, m, first)) in months.iter().enumerate() {
            let o = area.min + vec2(one.x * (n % wide) as f32, one.y * (n / wide) as f32);
            ui.painter().text(o + vec2(6.0, 12.0), egui::Align2::LEFT_CENTER, registr::report::month(*y as _, *m as _), bold(SMALL), l.text);
            let cell = |col: i64, row: i64| Rect::from_min_size(o + vec2(CELL.x * col as f32, 26.0 + CELL.y * row as f32), CELL).shrink(1.0);
            for (c, w) in registr::tr::lang().short_days.iter().enumerate() { write(ui, cell(c as i64, 0), w, sans(SMALL), l.muted) }
            // the week begins on Monday
            let shift = first.div_euclid(DAY).rem_euclid(7);
            for x in 0..31 {
                let day = first + x * DAY;
                let (_, dm, dd, ..) = split_date(day);
                if dm != *m { break }
                let r = cell((shift + x) % 7, 1 + (shift + x) / 7);
                let e = ui.interact(r, Id::unique((&form(&self.f).id, k, day)), Sense::click());
                let look = usize::try_from((day - s.from) / DAY).ok().and_then(|n| d.dress.get(n)).cloned().unwrap_or_default();
                let on = chosen.contains(&day);
                if on { ui.painter().rect_filled(r, 5.0, l.main); } else if let Some(b) = Managed::back(l, &look) { ui.painter().rect_filled(r, 5.0, b); } else if e.hovered() { ui.painter().rect_filled(r, 5.0, l.hover); }
                if marked && day == today && !on { ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0, l.acc), egui::StrokeKind::Inside); }
                write(ui, r, &dd.to_string(), if on { bold(TEXT) } else { sans(TEXT) }, if on { egui::Color32::WHITE } else { place::ink(l, look.fore, l.text) });
                if e.double_clicked() { self.acts.push(Act::Day(k, day)) }
                else if e.clicked() {
                    let (many, range) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                    let last = chosen.last().copied().unwrap_or(day);
                    let mut c = if many { chosen.clone() } else { vec![] };
                    if range { c = if last <= day { (0..=(day - last) / DAY).map(|n| last + n * DAY).collect() } else { (0..=(last - day) / DAY).map(|n| last - n * DAY).collect() } }
                    else if many && on { c.retain(|x| *x != day) } else { c.push(day) }
                    self.acts.push(Act::Days(k, c));
                }
                self.context(ui, l, i, &e, k, None);
            }
        }
        self.days.insert(k, d);
    }
}
