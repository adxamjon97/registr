//! The page «Плагины»: those that are installed and those that come with the editor; under them the code of the chosen one.
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, main_button, plain_button, sans, text};
use crate::plugins::{self, BUNDLED, Installed, Store};
use crate::text::Text;
use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use registr::plugin::{self, About, Rights};
use registr::t;

const HIGH: f32 = 56.0;
/// The part of the page the list may take while a code is open.
const SHARE: f32 = 0.42;

pub enum Asks { /** From a file of the disk. */ File, New, /** One that comes with the editor. */ Install(String), /** To what it asks for now. */ Agree(String), Switch(String, bool), Fill(String, Vec<(String, String)>), Remove(String), Save }

struct Open { file: String, text: Text, was: String, /** It is in the folder and may be changed. */ is_own: bool, settings: Vec<(String, String)>, is_going: bool }
#[derive(Default)]
pub struct PluginsPage { open: Option<Open> }

/// What a plugin asks for, in the words of a person.
#[must_use]
pub fn wishes(rights: &Rights) -> Vec<(&'static str, String)> {
    let mut all = vec![];
    if rights.changes { all.push((icons::PENCIL, t!("Читает и меняет открытый модуль").to_string())) } else if rights.reads { all.push((icons::EYE, t!("Читает открытый модуль и ошибки проверки").to_string())) }
    if rights.config { all.push((icons::FILES, t!("Читает все модули конфигурации").to_string())) }
    if !rights.hosts.is_empty() { all.push((icons::GLOBE, t!("Обращается к сайту: {hosts}", hosts = rights.hosts.join(", ")))) }
    all
}
/// The same in a word or two, for the list.
fn brief(rights: &Rights) -> (&'static str, String) {
    if !rights.hosts.is_empty() { return (icons::GLOBE, t!("Интернет: {hosts}", hosts = rights.hosts.join(", "))) }
    if rights.config { return (icons::FILES, t!("Вся конфигурация").into()) }
    if rights.changes { return (icons::PENCIL, t!("Только открытый модуль").into()) }
    if rights.reads { return (icons::EYE, t!("Только читает").into()) }
    (icons::LOCK, t!("Разрешения не нужны").into())
}

impl PluginsPage {
    pub fn open(&mut self, file: &str, code: &str, is_own: bool) { self.open = Some(Open { file: file.into(), text: Text::new(code), was: code.into(), is_own, settings: vec![], is_going: false }) }
    pub fn close(&mut self) { self.open = None }
    #[must_use]
    pub fn dirty(&self) -> bool { self.open.as_ref().is_some_and(|open| open.is_own && open.text.text() != open.was) }
    #[must_use]
    pub fn unsaved(&self) -> Option<(String, String)> { self.open.as_ref().filter(|_| self.dirty()).map(|open| (open.file.clone(), open.text.text())) }
    pub fn kept(&mut self) { if let Some(open) = &mut self.open { open.was = open.text.text() } }
    #[cfg(test)]
    pub fn text(&mut self) -> Option<&mut Text> { self.open.as_mut().map(|open| &mut open.text) }

    pub fn show(&mut self, ui: &mut Ui, look: &Look, store: &Store) -> Vec<Asks> {
        let mut out = vec![];
        egui::Frame::NONE.inner_margin(Margin::symmetric(20, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(32.0);
                ui.label(RichText::new(t!("Плагины")).font(bold(16.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if main_button(ui, look, icons::PLUS, t!("Новый плагин"), "").clicked() { out.push(Asks::New) }
                    if plain_button(ui, look, icons::FOLDER_OPEN, t!("Установить из файла"), "").clicked() { out.push(Asks::File) }
                });
            });
            ui.add_space(12.0);
            let most = if self.open.is_some() { ui.available_height() * SHARE } else { f32::INFINITY };
            ScrollArea::vertical().id_salt("plugins").max_height(most).auto_shrink([false, true]).show(ui, |ui| {
                self.list(ui, look, store, &mut out);
                if self.open.is_none() { sample(ui, look) }
            });
            ui.add_space(12.0);
            self.code(ui, look, store, &mut out);
        });
        out
    }

    fn list(&mut self, ui: &mut Ui, look: &Look, store: &Store, out: &mut Vec<Asks>) {
        for own in &store.all {
            let (note, rights) = match &own.about { Ok(about) => (about.note.as_str(), brief(&about.rights)), Err(why) => (why.as_str(), (icons::CIRCLE_X, t!("С ошибкой").to_string())) };
            let named = own.about.as_ref().map_or("", |about| about.icon.as_str());
            let row = Row { icon: plugins::icon(named), name: own.name(), note, rights, is_open: self.is_open(&own.file) };
            let is_pressed = line(ui, look, &row, |ui| {
                if own.wants_more() { if main_button(ui, look, "", t!("Разрешить"), "").clicked() { out.push(Asks::Agree(own.file.clone())) } return }
                let mut is_on = own.is_on;
                ui.add_enabled_ui(own.about.is_ok(), |ui| if toggle(ui, look, &mut is_on, own.name()) { out.push(Asks::Switch(own.file.clone(), is_on)) });
            });
            if is_pressed && !self.dirty() { self.open(&own.file, &own.code, true) }
        }
        for (file, code) in BUNDLED.iter().filter(|(file, _)| store.at(file).is_none()) {
            let Ok(about) = plugin::about(code) else { continue };
            let row = Row { icon: plugins::icon(&about.icon), name: &about.name, note: &about.note, rights: brief(&about.rights), is_open: self.is_open(file) };
            let is_pressed = line(ui, look, &row, |ui| if plain_button(ui, look, icons::DOWNLOAD, t!("Установить"), "").clicked() { out.push(Asks::Install((*file).into())) });
            if is_pressed && !self.dirty() { self.open(file, code, false) }
        }
    }
    fn is_open(&self, file: &str) -> bool { self.open.as_ref().is_some_and(|open| open.file == file) }

    /// The code of the chosen one, with its settings over it.
    fn code(&mut self, ui: &mut Ui, look: &Look, store: &Store, out: &mut Vec<Asks>) {
        let is_dirty = self.dirty();
        let Some(open) = &mut self.open else { return };
        let own = store.at(&open.file);
        let mut is_closed = false;
        ui.horizontal(|ui| {
            ui.set_height(32.0);
            ui.label(RichText::new(open.file.as_str()).font(bold(TEXT)));
            if !open.is_own { look::caption(ui, look, t!("только чтение")) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !is_dirty && icon_button(ui, look, icons::X, t!("Закрыть"), false).clicked() { is_closed = true }
                if !open.is_own { return }
                if open.is_going {
                    if plain_button(ui, look, "", t!("Отмена"), "").clicked() { open.is_going = false }
                    if plain_button(ui, look, icons::TRASH_2, t!("Удалить вместе с файлом"), "").clicked() { out.push(Asks::Remove(open.file.clone())) }
                } else if icon_button(ui, look, icons::TRASH_2, t!("Удалить плагин"), false).clicked() { open.is_going = true }
                if is_dirty && main_button(ui, look, icons::SAVE, t!("Сохранить"), "Ctrl+S").clicked() { out.push(Asks::Save) }
            });
        });
        if let Some((own, about)) = own.and_then(|own| Some((own, own.about.as_ref().ok()?))).filter(|(_, about)| !about.settings.is_empty()) { settings(ui, look, own, about, &mut open.settings, out) }
        ui.add_space(6.0);

        let place = ui.available_rect_before_wrap();
        let none = Default::default();
        let show = crate::edit::Show {
            id: egui::Id::unique("plugin-code"), still: !open.is_own, differs: None, first: None, marks: &[], points: &none, stop: 0, popup: false, reveal: false, change: None, times: None,
            sight: crate::sight::Sight { burden: false, author: false, authors: false, ..Default::default() }, who: None, burdens: &[], explained: None,
        };
        ui.scope_builder(UiBuilder::new().max_rect(place).id_salt("plugin-code"), |ui| crate::edit::show(ui, look, &mut open.text, &show));
        ui.painter().rect_stroke(place, 0.0, Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
        if is_closed { self.open = None }
    }
}

/// Fields a person fills in; a secret is typed as points.
fn settings(ui: &mut Ui, look: &Look, own: &Installed, about: &About, typed: &mut Vec<(String, String)>, out: &mut Vec<Asks>) {
    if typed.len() != about.settings.len() || typed.iter().zip(&about.settings).any(|(field, name)| field.0 != *name) {
        *typed = about.settings.iter().map(|name| (name.clone(), own.settings.iter().find(|kept| kept.0 == *name).map(|kept| kept.1.clone()).unwrap_or_default())).collect();
    }
    ui.horizontal(|ui| {
        for (name, value) in typed.iter_mut() {
            let field = egui::TextEdit::singleline(value).id(egui::Id::unique(("plugin-setting", &own.file, &*name))).hint_text(RichText::new(name.as_str()).color(look.muted)).password(about.secrets.contains(name)).desired_width(240.0).margin(Margin::symmetric(10, 7));
            ui.add(field).on_hover_text(name.as_str());
        }
        let is_new = typed.iter().any(|(name, value)| own.settings.iter().find(|kept| kept.0 == *name).map_or("", |kept| kept.1.as_str()) != value);
        if is_new && plain_button(ui, look, icons::CHECK, t!("Запомнить"), "").clicked() { out.push(Asks::Fill(own.file.clone(), typed.clone())) }
    });
}

/// The simplest plugin, for those who come here the first time.
fn sample(ui: &mut Ui, look: &Look) {
    ui.add_space(24.0);
    ui.label(RichText::new(t!("Так выглядит код плагина")).font(bold(TEXT)));
    ui.add_space(8.0);
    ui.set_max_width(900.0);
    crate::reference::code(ui, look, BUNDLED[0].1.split_once("\n\n").map_or("", |(_, code)| code).trim_end().replace('\t', "  ").as_str(), true);
}

struct Row<'a> { icon: &'static str, name: &'a str, note: &'a str, rights: (&'static str, String), is_open: bool }
/// A line of the list; true: it is pressed outside of its button.
fn line(ui: &mut Ui, look: &Look, row: &Row, end: impl FnOnce(&mut Ui)) -> bool {
    let (place, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
    if row.is_open || pressed.hovered() { ui.painter().rect_filled(place, 6.0, if row.is_open { look.sel } else { look.hover }); }
    ui.painter().hline(place.x_range(), place.bottom(), Stroke::new(1.0, look.line));
    icon(ui, pos2(place.left() + 20.0, place.center().y), row.icon, 20.0, look.acc);

    let mut last = ui.new_child(UiBuilder::new().id_salt(row.name).max_rect(Rect::from_min_max(place.min, pos2(place.right() - 8.0, place.bottom()))).layout(Layout::right_to_left(Align::Center)));
    end(&mut last);
    let right = last.min_rect().left().min(place.right() - 140.0) - 16.0;
    let galley = ui.painter().layout_no_wrap(row.rights.1.clone(), sans(SMALL), look.muted);
    let wide = place.width() > 620.0;
    let from = if wide { right - galley.size().x } else { right };
    if wide {
        ui.painter().galley(pos2(from, place.center().y - galley.size().y / 2.0), galley, look.muted);
        icon(ui, pos2(from - 14.0, place.center().y), row.rights.0, 15.0, look.muted);
    }
    let left = place.left() + 44.0;
    let room = (from - 32.0 - left).max(40.0);
    text(ui, pos2(left, place.center().y - 10.0), row.name, bold(TEXT), look.text, room);
    text(ui, pos2(left, place.center().y + 10.0), row.note, sans(SMALL), look.muted, room);
    look::focus(ui, &pressed, look);
    look::named(pressed, egui::Role::Button, row.name).clicked()
}
/// A switch without words beside it: the line says them.
fn toggle(ui: &mut Ui, look: &Look, is_on: &mut bool, name: &str) -> bool {
    let (place, pressed) = ui.allocate_exact_size(vec2(40.0, 32.0), Sense::click());
    if pressed.clicked() { *is_on = !*is_on }
    let track = Rect::from_center_size(place.center(), vec2(36.0, 20.0));
    let share = ui.ctx().animate_bool_with_time(pressed.id, *is_on, 0.12);
    ui.painter().rect_filled(track, 10.0, look.ctl.lerp_to_gamma(look.main, share));
    ui.painter().circle_filled(pos2(track.left() + 10.0 + 16.0 * share, track.center().y), 8.0, Color32::WHITE);
    look::focus(ui, &pressed, look);
    let (is_live, state, words) = (ui.is_enabled(), *is_on, name.to_string());
    pressed.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, is_live, state, &words));
    pressed.clicked()
}
