//! How a base opens on this computer: the mode of the window, things for a finger, the kiosk. The mock-up is the page «Rejimni tanlaş» of `docs/rejim.html`.
use crate::card::choice;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, plain_button, sans, text};
use crate::manner::{Manner, Pointing, is_code};
use crate::icons;
use eframe::egui::{self, Align, Color32, ComboBox, Frame, Id, Key, Layout, Margin, Panel, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use registr::window_mode::WindowMode;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer { Save, Back }

/// A picture of a mode is drawn: what is in the window and what is not.
const MODES: [Option<WindowMode>; 5] = [None, Some(WindowMode::Normal), Some(WindowMode::Workplace), Some(WindowMode::FullscreenWorkplace), Some(WindowMode::Kiosk)];
const IDLE_SECONDS: [u32; 5] = [0, 30, 60, 120, 300];

pub struct Opening {
    pub manner: Manner,
    name: String,
    /// A new code as it is typed; empty: the old one stays.
    code: String,
    /// Common forms of the configuration; empty when its folder cannot be read yet.
    forms: Vec<String>,
    error: String,
}

/// Names of the common forms in a folder of XML.
fn forms_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder.join("CommonForms")).into_iter().flatten().flatten()
        .filter_map(|entry| entry.file_name().to_string_lossy().strip_suffix(".xml").map(String::from))
        .collect();
    names.sort();
    names
}

impl Opening {
    #[must_use]
    pub fn new(name: &str, folder: &str, manner: Manner) -> Opening {
        Opening { manner, name: name.into(), code: String::new(), forms: forms_in(Path::new(folder)), error: String::new() }
    }

    /// Checks what was chosen and puts the code into its place.
    fn accept(&mut self) -> Option<Answer> {
        if self.code.is_empty() { return Some(Answer::Save) }
        if !is_code(&self.code) { self.error = t!("Код киоска: четыре цифры").into(); return None }
        match registr::users::sealed_code(&self.code) {
            Ok(sealed) => { self.manner.code = sealed; self.code.clear(); Some(Answer::Save) }
            Err(error) => { self.error = error; None }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, look: &Look) -> Option<Answer> {
        let is_free = !egui::Popup::is_any_open(ui.ctx());
        let (mut is_done, mut is_back) = ui.input(|input| (is_free && input.key_pressed(Key::Enter), is_free && input.key_pressed(Key::Escape)));
        Panel::bottom("opening-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            is_done |= main_button(ui, look, icons::CHECK, t!("Готово"), "Enter").clicked();
            is_back |= plain_button(ui, look, "", t!("Отмена"), "Esc").clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(RichText::new(&self.error).color(look.err)));
        }));
        Panel::top("opening-top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
            text(ui, rect.left_center(), &t!("«{name}»: как открывать", name = self.name), bold(18.0), look.text, rect.width() - crate::chrome::width());
        });
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 16, right: 4, top: 4, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            self.modes(ui, look);
            ui.add_space(8.0);
            title(ui, look, t!("Управление"));
            row(ui, look, t!("Размер кнопок и строк"), t!("Авто: станет крупнее после касания пальцем"), |ui| {
                let now = match self.manner.pointing { Pointing::Auto => 0, Pointing::Mouse => 1, Pointing::Finger => 2 };
                if let Some(number) = choice(ui, look, &[t!("Авто"), t!("Мышь"), t!("Палец")], now) { self.manner.pointing = [Pointing::Auto, Pointing::Mouse, Pointing::Finger][number] }
            });
            row(ui, look, t!("Клавиатура на экране"), t!("Появляется, когда касаются поля"), |ui| { look::switch(ui, look, &mut self.manner.keyboard, "", ""); });
            row(ui, look, t!("Пользователь"), t!("Войдёт сам, если у него нет пароля"), |ui| { field(ui, look, "opening-user", t!("Спросить при входе"), &mut self.manner.user); });
            if self.manner.window == Some(WindowMode::Kiosk) { self.kiosk(ui, look) }
            ui.add_space(12.0);
        }));
        if is_back { return Some(Answer::Back) }
        if is_done { return self.accept() }
        None
    }

    fn modes(&mut self, ui: &mut Ui, look: &Look) {
        ui.columns(MODES.len(), |columns| for (ui, mode) in columns.iter_mut().zip(MODES) {
            let (name, about) = match mode {
                None => (t!("Из конфигурации"), t!("Как она говорит")),
                Some(WindowMode::Normal) => (t!("Обычный"), t!("Все возможности")),
                Some(WindowMode::Workplace | WindowMode::EmbeddedWorkplace) => (t!("Рабочее место"), t!("Без разделов")),
                Some(WindowMode::FullscreenWorkplace) => (t!("Полный экран"), t!("Без рамки окна")),
                Some(WindowMode::Kiosk) => (t!("Киоск"), t!("Закрыть нельзя")),
            };
            let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), 116.0), Sense::click());
            let is_on = self.manner.window == mode;
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, is_on, name));
            let edge = if is_on || pressed.has_focus() { look.acc } else { look.line };
            ui.painter().rect(rect, 8.0, if is_on { look.sel } else if pressed.hovered() { look.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, edge), StrokeKind::Inside);
            draw_mode(ui, look, Rect::from_center_size(pos2(rect.center().x, rect.top() + 38.0), vec2(80.0, 48.0)), mode);
            text(ui, pos2(rect.left() + 10.0, rect.top() + 78.0), name, bold(TEXT), look.text, rect.width() - 16.0);
            text(ui, pos2(rect.left() + 10.0, rect.top() + 97.0), about, sans(SMALL), look.muted, rect.width() - 16.0);
            if pressed.clicked() { self.manner.window = mode }
        });
    }

    fn kiosk(&mut self, ui: &mut Ui, look: &Look) {
        title(ui, look, t!("Киоск"));
        row(ui, look, t!("Что открыто"), t!("Одна форма на весь экран"), |ui| {
            let first_page = t!("Начальная страница");
            let shown = self.manner.form.strip_prefix("CommonForm.").unwrap_or(&self.manner.form);
            let shown = if shown.is_empty() { first_page } else { shown }.to_string();
            ComboBox::from_id_salt("opening-form").width(240.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.manner.form, String::new(), first_page);
                for name in &self.forms { ui.selectable_value(&mut self.manner.form, format!("CommonForm.{name}"), name); }
            });
        });
        let has_code = !self.manner.code.is_empty();
        row(ui, look, t!("Код для выхода"), t!("Правый верхний угол держат три секунды"), |ui| {
            let hint = if has_code { t!("Код есть, можно сменить") } else { t!("Четыре цифры") };
            let typed = ui.add(TextEdit::singleline(&mut self.code).id(Id::unique("opening-code")).password(true).char_limit(4).hint_text(RichText::new(hint).color(look.muted)).desired_width(240.0).margin(Margin::symmetric(8, 7)));
            if typed.changed() { self.code.retain(|sign| sign.is_ascii_digit()); self.error.clear() }
        });
        row(ui, look, t!("Начать заново"), t!("Если экрана никто не касается"), |ui| {
            let word = |seconds: u32| if seconds == 0 { t!("Никогда").to_string() } else { t!("{seconds} с", seconds) };
            ComboBox::from_id_salt("opening-idle").width(240.0).selected_text(word(self.manner.idle_seconds)).show_ui(ui, |ui| for seconds in IDLE_SECONDS { ui.selectable_value(&mut self.manner.idle_seconds, seconds, word(seconds)); });
        });
        if !has_code && self.code.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(t!("Без кода киоск сможет закрыть любой")).color(look.warn));
        }
    }
}

pub(crate) fn title(ui: &mut Ui, look: &Look, words: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(words).font(bold(TEXT)).color(look.text));
    ui.add_space(4.0);
}

/// A name with an explanation on the left, the control on the right.
pub(crate) fn row(ui: &mut Ui, look: &Look, name: &str, about: &str, control: impl FnOnce(&mut Ui)) {
    const CONTROL: f32 = 240.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    text(ui, pos2(rect.left(), rect.center().y - 9.0), name, sans(TEXT), look.text, rect.width() - CONTROL);
    text(ui, pos2(rect.left(), rect.center().y + 9.0), about, sans(SMALL), look.muted, rect.width() - CONTROL);
    let place = Rect::from_min_max(pos2(rect.right() - CONTROL, rect.top() + 6.0), pos2(rect.right(), rect.bottom() - 6.0));
    control(&mut ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(place).layout(Layout::right_to_left(Align::Center))));
}

/// A little window: the frame, the sections, the forms.
fn draw_mode(ui: &Ui, look: &Look, rect: Rect, mode: Option<WindowMode>) {
    let line = Stroke::new(1.0, look.ctl);
    let painter = ui.painter();
    painter.rect_stroke(rect, 3.0, line, StrokeKind::Inside);
    let has_bar = matches!(mode, Some(WindowMode::Normal | WindowMode::Workplace));
    if has_bar { painter.hline(rect.x_range(), rect.top() + 9.0, line); }
    if mode == Some(WindowMode::Normal) { painter.vline(rect.left() + 12.0, rect.top() + 9.0..=rect.bottom(), line); }
    if mode.is_none() { look::icon(ui, rect.center(), icons::SETTINGS, 20.0, look.muted) }
    if mode == Some(WindowMode::Kiosk) { for side in [-1.0, 1.0] { painter.rect_stroke(Rect::from_center_size(rect.center() + vec2(side * 14.0, 0.0), vec2(20.0, 20.0)), 3.0, line, StrokeKind::Inside); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Pos2, RawInput};

    #[test]
    fn code_is_sealed_when_the_page_is_done() {
        let mut opening = Opening::new("Лавка", "", Manner::default());
        opening.code = "25".into();
        assert_eq!(opening.accept(), None, "two digits are no code");
        opening.code = "2580".into();
        assert_eq!(opening.accept(), Some(Answer::Save), "four digits are");
        assert!(registr::users::is_sealed_code("2580", &opening.manner.code), "the code is kept sealed");
    }

    #[test]
    fn page_is_drawn_for_every_mode() {
        let ctx = Context::default();
        for mode in MODES {
            let mut opening = Opening::new("Лавка", "../examples/savdo", Manner { window: mode, ..Manner::default() });
            for _ in 0..3 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(874.0, 540.0))), ..RawInput::default() };
                let _ = ctx.run_ui(input, |ui| { assert_eq!(opening.draw(ui, crate::look::of(true)), None, "nothing was pressed") });
            }
        }
    }
}
