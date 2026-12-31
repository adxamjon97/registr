//! Points where a program stops: what one asks for, how it looks beside its line, and the small window that changes it.
use crate::icons;
use crate::look::{self, line, Line, Look};
use eframe::egui::{self, vec2, Color32, Frame, Key, Modifiers, Painter, Pos2, Shape, Stroke};
use std::collections::BTreeMap;

/// Points of one module by their lines.
pub type Marks = BTreeMap<usize, Mark>;

/// `when`: a condition; `nth`: only this pass, 0 for all; `say`: an expression to be written instead of a stop; `off`: it stays but does nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark { pub when: String, pub nth: u32, pub say: String, pub off: bool }

impl Mark {
    /// A red disc; with a condition two strokes lie on it, a message is a rhombus, and what is off is empty inside.
    pub fn draw(&self, p: &Painter, at: Pos2, l: &Look) {
        let (fill, edge) = if self.off { (Color32::TRANSPARENT, Stroke::new(1.5, l.point)) } else { (l.point, Stroke::NONE) };
        let ink = if self.off { l.point } else { l.bg };

        if self.say.is_empty() { p.circle(at, 5.0, fill, edge); }
        else { let r = 6.0; p.add(Shape::convex_polygon(vec![at - vec2(0.0, r), at + vec2(r, 0.0), at + vec2(0.0, r), at - vec2(r, 0.0)], fill, edge)); }

        if self.when.is_empty() && self.nth == 0 { return }
        for y in [-1.5, 1.5] { p.hline(at.x - 2.5..=at.x + 2.5, at.y + y, Stroke::new(1.0, ink)); }
    }

    /// What it asks for, line by line.
    pub fn told(&self) -> String {
        let mut v = vec![];
        if self.off { v.push(t!("Выключена").to_string()) }
        if !self.when.is_empty() { v.push(t!("Условие: {when}", when = self.when)) }
        if self.nth > 0 { v.push(t!("На проходе {n}", n = self.nth)) }
        if !self.say.is_empty() { v.push(t!("Пишет: {say}", say = self.say)) }
        v.join("\n")
    }
}

/// The window of a point. `set`: the line has one, so its fields are seen; `at`: where it stands, `None` until the place of the caret is known.
pub struct Marking { pub module: String, pub line: usize, pub at: Option<Pos2>, pub set: bool, pub mark: Mark, nth: String, bad: String, fresh: bool }

/// What a person wants from it.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { Close, Save(Mark), Point, When, Off, RunTo }

impl Marking {
    pub fn new(module: String, line: usize, at: Option<Pos2>, mark: Option<Mark>) -> Self {
        let set = mark.is_some();
        let mark = mark.unwrap_or_default();
        let nth = if mark.nth > 0 { mark.nth.to_string() } else { String::new() };
        Self { module, line, at, set, mark, nth, bad: String::new(), fresh: true }
    }

    /// The point as the fields say it, or the field that is wrong and why.
    fn read(&self) -> Result<Mark, (&'static str, String)> {
        let nth = match self.nth.trim() { "" => 0, n => n.parse().map_err(|_| ("point-nth", t!("Номер прохода: нужно целое число").to_string()))? };
        for (field, x) in [("point-when", &self.mark.when), ("point-say", &self.mark.say)] {
            if x.trim().is_empty() { continue }
            registr::parser::parse_expr(x, &[]).map_err(|e| (field, format!("«{}»: {e}", x.trim())))?;
        }
        Ok(Mark { when: self.mark.when.trim().into(), nth, say: self.mark.say.trim().into(), off: self.mark.off })
    }

    /// A click beside and Enter keep what is written, Esc leaves the point as it was.
    pub fn draw(&mut self, l: &Look, ctx: &egui::Context) -> Option<Act> {
        let at = self.at?;
        let mut act = None;
        let area = egui::Area::new(egui::Id::unique("point")).order(egui::Order::Foreground).fixed_pos(at + vec2(0.0, 2.0)).show(ctx, |ui| {
            Frame::popup(ui.style()).inner_margin(8).show(ui, |ui| {
                ui.set_width(340.0);
                if self.set { self.fields(l, ui) }
                act = self.lines(l, ui);
            })
        });

        if std::mem::take(&mut self.fresh) { return act }
        if act.is_some() { return act }
        let (esc, enter) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Escape), i.key_pressed(Key::Enter)));
        if esc { return Some(Act::Close) }
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
        if !(outside || enter && self.set) { return None }
        if !self.set { return Some(Act::Close) }

        match self.read() {
            Ok(m) => Some(Act::Save(m)),
            Err((field, x)) => { self.bad = x; ctx.memory_mut(|m| m.request_focus(egui::Id::unique(field))); None }
        }
    }

    fn fields(&mut self, l: &Look, ui: &mut egui::Ui) {
        look::caption(ui, l, t!("Остановиться, если"));
        ui.add_space(2.0);
        look::field(ui, l, "point-when", t!("Условие на языке модуля"), &mut self.mark.when);
        ui.add_space(8.0);
        look::caption(ui, l, t!("Только на проходе с номером"));
        ui.add_space(2.0);
        look::field(ui, l, "point-nth", t!("Пусто: на каждом"), &mut self.nth);
        ui.add_space(8.0);
        look::caption(ui, l, t!("Не останавливаться, а написать"));
        ui.add_space(2.0);
        look::field(ui, l, "point-say", t!("Выражение на языке модуля"), &mut self.mark.say);
        ui.add_space(8.0);
        if !self.bad.is_empty() { ui.label(egui::RichText::new(&self.bad).color(l.err)); ui.add_space(8.0) }
    }

    fn lines(&self, l: &Look, ui: &mut egui::Ui) -> Option<Act> {
        use crate::app::{keys, row, Cmd};
        let (point, when, to) = (keys(row(Cmd::Point)), keys(row(Cmd::When)), keys(row(Cmd::Until)));
        let off = if self.mark.off { (icons::EYE, t!("Включить точку")) } else { (icons::EYE_OFF, t!("Выключить точку")) };
        let rows: &[(&str, &str, &str, Act)] = if self.set {
            &[(off.0, off.1, "", Act::Off), (icons::TRASH_2, t!("Удалить точку"), &point, Act::Point), (icons::ARROW_RIGHT_TO_LINE, t!("Выполнить до этой строки"), &to, Act::RunTo)]
        } else {
            &[(icons::CROSSHAIR, t!("Точка останова"), &point, Act::Point), (icons::FUNNEL, t!("Точка с условием"), &when, Act::When), (icons::ARROW_RIGHT_TO_LINE, t!("Выполнить до этой строки"), &to, Act::RunTo)]
        };

        rows.iter().filter(|(icon, label, note, _)| line(ui, l, Line { icon, label, note, ..Default::default() }).clicked()).last().map(|x| x.3.clone())
    }
}
