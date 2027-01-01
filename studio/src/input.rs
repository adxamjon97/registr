//! The dialog of `ПоказатьВводЗначения`, `ПоказатьВводСтроки`, `ПоказатьВводЧисла` and `ПоказатьВводДаты`: a question and one field.
use crate::fields::{self, Around};
use crate::icons;
use crate::look::{Look, main_button, plain_button};
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, RichText};
use registr::input::{Input, Own};
use registr::interp::Interp;
use registr::report::Span;
use registr::ui::{self, Cell, Edit};
use registr::value::Value;

pub struct Dialog { ask: Input, /** The type that is chosen. */ at: usize, cell: Cell, /** The field has had the focus. */ begun: bool, /** The two dates of a period as they are typed. */ dates: [String; 2], /** Another dialog stands here instead of a field. */ own: Option<Special> }
enum Special { Plan(crate::plan::Plan), Font(crate::typeface::Choice) }
const FIELD: &str = "input dialog";

impl Dialog {
    pub fn new(i: &Interp, ask: Input) -> Dialog { let at = ask.at; let cell = Self::cell(i, &ask, at); Dialog { own: ask.own.clone().map(|o| match o { Own::Schedule(s) => Special::Plan(crate::plan::Plan::new(s)), Own::Font(f) => Special::Font(crate::typeface::Choice::new(f)) }), at, cell, begun: false, dates: crate::roll::dates_of(ask.period.flatten()), ask } }
    fn cell(i: &Interp, ask: &Input, at: usize) -> Cell { ui::cell(i, &ask.first(at), &ask.kinds[at].1) }
    pub fn empty(&self) -> bool { matches!(&self.cell.edit, Edit::Text(t) if t.is_empty()) }
    /// `Some(value)`: the answer; `Неопределено` when the person does not want to give one.
    pub fn draw(&mut self, ctx: &Context, l: &Look, i: &Interp) -> Option<Value> {
        match &mut self.own { Some(Special::Plan(p)) => return p.draw(ctx, l), Some(Special::Font(f)) => return f.draw(ctx, l), None => {} }
        if let Some(s) = self.ask.period { return self.period(ctx, l, s) }
        let id = Id::unique((FIELD, self.at));
        let f = self.ask.kinds[self.at].1.clone();
        let (lines, flag) = (self.ask.lines && matches!(self.cell.edit, Edit::Text(_)), matches!(self.cell.edit, Edit::Flag(_)));
        let mut ok = ctx.input_mut(|k| k.consume_key(Modifiers::COMMAND, Key::Enter));
        let (mut no, mut kind) = (false, self.at);
        let under = fields::busy(ctx);
        let m = egui::Modal::new(Id::unique("input")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(420.0);
            if !self.ask.title.is_empty() { ui.label(RichText::new(&self.ask.title).size(15.0)); ui.add_space(12.0) }
            if self.ask.kinds.len() > 1 {
                egui::ComboBox::from_id_salt("input kind").width(ui.available_width()).selected_text(&self.ask.kinds[self.at].0).show_ui(ui, |ui| for (n, k) in self.ask.kinds.iter().enumerate() { if ui.selectable_label(n == kind, &k.0).clicked() { kind = n } });
                ui.add_space(8.0);
            }
            if let (true, Edit::Text(s)) = (lines, &mut self.cell.edit) {
                let r = ui.add(egui::TextEdit::multiline(s).id(id).desired_rows(5).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
                if !self.begun { r.request_focus() }
            } else {
                let around = Around { hint: if flag { t!("Да") } else { "" }, note: None, wish: &|| i.wish(&f, &|_| None), first: &|_| None, far: false, stand: crate::fields::Stand::Form, icon: "", looks: "" };
                if !self.begun && !flag { fields::pass_focus(ui) }
                fields::editor(ui, l, i, id, &f, &mut self.cell, &around);
            }
            // no more is taken than the length allows
            if let (Some(n @ 1..), Edit::Text(s)) = (f.ty.str, &mut self.cell.edit) { if s.chars().count() > n as usize { *s = s.chars().take(n as usize).collect() } }
            // Enter in the field is the answer; one that takes a thing from the list below is not
            ok |= !lines && ui.ctx().read_response(id).is_some_and(|r| r.lost_focus()) && ui.input(|k| k.key_pressed(Key::Enter) && k.modifiers.is_none());
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let y = main_button(ui, l, icons::CHECK, t!("ОК"), if lines { "Ctrl+Enter" } else { "Enter" });
                if self.begun && ui.memory(|m| m.focused().is_none()) { y.request_focus() }
                ok |= y.clicked();
                no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
            });
            // the first pass only measures, and the click that opened the dialog takes the focus away again
            self.begun |= !ui.is_sizing_pass() && ui.is_enabled() && (flag || ui.memory(|m| m.has_focus(id)));
            if !self.begun { ui.ctx().request_repaint() }
        });
        // Esc closes what hangs under the field, and the typing goes on
        if under && ctx.input_mut(|k| k.consume_key(Modifiers::NONE, Key::Escape)) { self.begun = false; ctx.request_repaint(); return None }
        if kind != self.at { self.at = kind; self.cell = Self::cell(i, &self.ask, kind); self.begun = false; ctx.request_repaint(); return None }
        if ok {
            // a button is pressed before the field has found what is meant
            if let Edit::Lost(t) = &self.cell.edit { if let Some(c) = i.meant(&i.wish(&f, &|_| None), t) { self.cell.edit = Edit::Pick(Some(c)) } }
            match self.ask.take(self.at, &self.cell.edit) {
                Ok(v) => return Some(v),
                Err(_) => { self.cell.bad = true; self.begun = false; ctx.request_repaint(); return None }
            }
        }
        (no || m.should_close()).then_some(Value::Undefined)
    }
    /// The same choice as over a report or a list, in a dialog: what is chosen is the answer.
    fn period(&mut self, ctx: &Context, l: &Look, now: Option<Span>) -> Option<Value> {
        let (mut new, mut no) = (None, false);
        let m = egui::Modal::new(Id::unique("input")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(270.0);
            ui.label(RichText::new(if self.ask.title.is_empty() { t!("Период") } else { &self.ask.title }).size(15.0));
            ui.add_space(12.0);
            new = crate::roll::periods(ui, l, now, &mut self.dates, true);
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked());
        });
        match new { Some(s) => Some(registr::input::period_of(s)), None => (no || m.should_close()).then_some(Value::Undefined) }
    }
}
