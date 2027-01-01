//! The question of the very first start: may faults be told to those who make Registr. The mockup is `docs/taklif.html`; the same switch stands in «Обратная связь и центр».
use crate::icons;
use crate::look::{self, TEXT, bold, main_button};
use eframe::egui::{self, Frame, Id, Label, Layout, Margin, RichText, ScrollArea, Sense, Ui, vec2};
use registr::agent::{self, Agent};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct First { pub dark: bool, home: PathBuf, yes: bool, /** The answer is kept, or could not be: the window goes on. */ pub done: bool }
fn mark(home: &Path) -> PathBuf { home.join("asked.txt") }
impl First {
    /// `None`: the person was asked already, or has been in the settings himself.
    pub fn ask(dark: bool) -> Option<First> { First::of(agent::home(), dark) }
    fn of(home: PathBuf, dark: bool) -> Option<First> {
        let must_ask = match std::fs::read_to_string(mark(&home)) {
            // a yes of 0.4 was for less than what is counted now
            Ok(answer) => answer.trim() == "yes",
            Err(_) => !home.join("agent/agent.json").exists(),
        };
        must_ask.then_some(First { dark, home, yes: false, done: false })
    }
    fn answer(&mut self) {
        self.done = true;
        // without «yes» nothing is made, so nothing can be sent
        let r = if self.yes { Agent::open_in(&self.home, &registr::release::versions(), Duration::from_millis(500)).and_then(|mut a| { a.set("develop", "on")?; a.save() }) } else { Ok(()) };
        if let Err(x) = r.and_then(|()| crate::bases::keep(&mark(&self.home), if self.yes { "yes 2\n" } else { "no\n" }).map_err(|x| x.to_string())) { eprintln!("{x}") }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        if !look::ready(ui.ctx(), self.dark) { return }
        let l = look::of(self.dark);
        ui.painter().rect_filled(ui.max_rect(), 0.0, l.bg);
        egui::Panel::top("first-top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(Frame::NONE).show(ui, |ui| crate::chrome::bar(ui, ui.max_rect()));
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let (room, wide) = (ui.available_size(), 460.0f32.min(ui.available_width() - 32.0));
            ui.add_space(((room.y - 330.0) / 2.0).clamp(8.0, 72.0));
            ui.horizontal(|ui| {
                ui.add_space(((room.x - wide) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(wide);
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.add(Label::new(RichText::new(t!("Поможете сделать Registr лучше?")).font(bold(20.0))).wrap());
                    ui.add(Label::new(t!("Отправляется только с вашего согласия. Потом это можно изменить в настройках.")).wrap());
                    let inside = Frame::NONE.stroke(egui::Stroke::new(1.0, if self.yes { l.acc } else { l.line })).fill(if self.yes { l.sel } else { l.bg }).corner_radius(8.0).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| ui.horizontal(|ui| {
                        ui.set_width(ui.available_width());
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        look::flag(ui, l, r.center(), self.yes, false, true);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(Label::new(RichText::new(t!("Сообщать об ошибках")).size(TEXT)).selectable(false));
                            ui.add(Label::new(RichText::new(t!("Версия программы и готовых конфигураций Registr, вид системы, область, тексты ошибок и сколько раз открывались окна каждого вида")).size(13.0).color(l.muted)).wrap().selectable(false));
                        });
                    })).response.rect;
                    let e = ui.interact(inside, Id::unique("first-yes"), Sense::click());
                    if e.has_focus() { ui.painter().rect_stroke(inside, 8.0, egui::Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
                    if e.clicked() { self.yes = !self.yes }
                    let yes = self.yes;
                    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, yes, t!("Сообщать об ошибках")));
                    ui.add(Label::new(RichText::new(t!("Документы, суммы, имена и пароли не отправляются. Всё, что уходит, видно заранее в «Обратная связь и центр».")).color(l.muted)).wrap());
                    if agent::makers().is_none() { ui.add(Label::new(RichText::new(t!("Адреса у разработчиков пока нет, поэтому сейчас никуда ничего не уходит.")).color(l.muted)).wrap()); }
                    ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| if main_button(ui, l, icons::CHECK, t!("Продолжить"), "").clicked() { self.answer() });
                });
            });
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn home(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("registr-first-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    #[test]
    fn it_is_asked_once_and_nothing_is_on_without_a_yes() {
        for yes in [false, true] {
            let d = home(if yes { "yes" } else { "no" });
            let mut f = First::of(d.clone(), false).unwrap();
            assert!(!f.yes);
            f.yes = yes;
            f.answer();
            assert!(f.done && First::of(d.clone(), false).is_none());
            assert_eq!((agent::look(&d).develop, agent::look(&d).journal, agent::look(&d).centre), (yes, false, false));
            std::fs::remove_dir_all(d).unwrap();
        }
    }
    #[test]
    fn a_yes_for_less_is_asked_again() {
        let folder = home("again");
        for (answer, is_asked) in [("yes\n", true), ("yes 2\n", false), ("no\n", false)] {
            crate::bases::keep(&mark(&folder), answer).unwrap();
            assert_eq!(First::of(folder.clone(), false).is_some(), is_asked, "after {answer}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
