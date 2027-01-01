//! Ready configurations for a new base: the list, the versions of each, what is new in them, and the way from a download to a base.
//! The same window renews a base. The mock-up is `docs/katalog.html`; the work itself is in `registr::catalogue`.
use crate::bases::Base;
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, caption, icon, main_button, plain_button, sans, text};
use eframe::egui::{self, Align, Context, CornerRadius, Frame, Key, Label, Layout, Margin, Panel, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use registr::catalogue::{self, Catalogue, Configuration, Version};
use registr::upgrade::Settings;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// The list of configurations at the left.
const SIDE: f32 = 300.0;
const LINE: f32 = 52.0;

/// What a person has decided here.
pub enum Answer { Back, /** A folder, a project or a file of the person. */ Own, Blank, /** A base is made. */ Made(Base), /** The configuration of the base is newer now. */ Renewed(String) }
enum News { List(Result<Catalogue, String>), Taken(Result<PathBuf, String>), Renewed(Result<PathBuf, String>) }
/// The base that is renewed here instead of making a new one.
struct Renewed { base: Base, /** The version it has. */ version: String }

pub struct Shelf {
    settings: Settings,
    /// Where the list and the taken versions lie.
    all: PathBuf,
    /// Where folders of new bases appear.
    homes: PathBuf,
    catalogue: Catalogue,
    open: usize,
    version: usize,
    renewed: Option<Renewed>,
    work: Option<Receiver<News>>,
    /// A file that grows now, and how long it will be.
    part: Option<(PathBuf, u64)>,
    said: Option<(String, bool)>,
}

/// A folder for bases that a person finds again.
fn homes() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    home.join("Registr")
}
fn sign(name: &str) -> &'static str { match name { "factory" => icons::FACTORY, "store" => icons::STORE, "users" => icons::USERS, "calculator" => icons::CALCULATOR, _ => icons::PACKAGE } }
fn megabytes(size: u64) -> String {
    let number = format!("{:.1}", (size as f64 / 1_048_576.0).max(0.1));
    t!("{size} МБ", size = if registr::tr::code() == "en" { number } else { number.replace('.', ",") })
}
/// `2027-01-20` as the language of the window writes it.
fn day(date: &str) -> String { let part: Vec<&str> = date.split('-').collect(); if let [year, month, day] = part[..] { format!("{day}.{month}.{year}") } else { date.into() } }

/// A newer version for the configuration of this base in a list: numbers of the configuration and of the version, and the version of the base.
fn newer(catalogue: &Catalogue, base: &Base) -> Option<(usize, usize, String)> {
    let (name, _, version) = registr::release::about(Path::new(&base.path))?;
    let at = catalogue.configurations.iter().position(|one| one.name == name)?;
    let versions = &catalogue.configurations[at].versions;
    let is_ours = versions.iter().any(|own| own.version == version);
    let fits = |own: &Version| registr::release::order(&own.version, &version).is_gt() && registr::release::order(&own.platform, env!("CARGO_PKG_VERSION")).is_le();
    versions.iter().position(fits).filter(|_| is_ours).map(|newest| (at, newest, version))
}
/// The version a base may be renewed to, by the list that is on the disk already: nothing is asked from the net.
pub fn waiting(settings: &Settings, base: &Base) -> Option<String> {
    let line = std::fs::read_to_string(crate::bases::catalogue().join("katalog.json")).ok()?;
    let catalogue = catalogue::read(&line, &settings.key).ok()?;
    newer(&catalogue, base).map(|(at, version, _)| catalogue.configurations[at].versions[version].version.clone())
}

impl Shelf {
    pub fn open(ctx: &Context, settings: &Settings, base: Option<Base>) -> Shelf { Shelf::at(ctx, settings, base, crate::bases::catalogue(), homes()) }
    fn at(ctx: &Context, settings: &Settings, base: Option<Base>, all: PathBuf, homes: PathBuf) -> Shelf {
        let renewed = base.map(|base| Renewed { version: registr::release::about(Path::new(&base.path)).map(|about| about.2).unwrap_or_default(), base });
        let mut shelf = Shelf { settings: settings.clone(), all, homes, catalogue: Catalogue::default(), open: 0, version: 0, renewed, work: None, part: None, said: None };
        shelf.ask(ctx);
        shelf
    }
    fn work(&mut self, ctx: &Context, work: impl FnOnce() -> News + Send + 'static) {
        let (sender, news) = channel();
        let ctx = ctx.clone();
        self.said = None;
        self.work = Some(news);
        std::thread::spawn(move || { let _ = sender.send(work()); ctx.request_repaint(); });
    }
    fn ask(&mut self, ctx: &Context) {
        let (settings, all) = (self.settings.clone(), self.all.clone());
        self.work(ctx, move || News::List(catalogue::load(&settings, &all)));
    }
    fn now(&self) -> Option<(&Configuration, &Version)> { let one = self.catalogue.configurations.get(self.open)?; Some((one, one.versions.get(self.version)?)) }
    fn take(&mut self, ctx: &Context) {
        let Some((one, version)) = self.now().map(|(one, version)| (one.clone(), version.clone())) else { return };
        let (settings, all) = (self.settings.clone(), self.all.clone());
        self.part = Some((catalogue::part(&all, &one, &version.version), version.size));
        self.work(ctx, move || News::Taken(catalogue::take(&settings, &all, &one, &version)));
    }
    /// A folder with the title of the configuration, a number is added until it is free. The configuration and its data lie in it side by side.
    fn make(&self, one: &Configuration, from: &Path) -> Result<Base, String> {
        let clean: String = one.title.chars().map(|sign| if sign.is_control() || "\\/:*?\"<>|".contains(sign) { ' ' } else { sign }).collect();
        let named = |number: usize| if number == 1 { clean.trim().to_string() } else { format!("{} {number}", clean.trim()) };
        let name = (1..).map(named).find(|name| !self.homes.join(name).exists()).unwrap_or_default();
        let (folder, path) = (self.homes.join(&name), self.homes.join(&name).join("configuration"));
        if let Err(error) = catalogue::make(from, &path) { let _ = std::fs::remove_dir_all(&folder); return Err(error) }
        Ok(Base { name, path: path.to_string_lossy().into_owned(), data: folder.join("data.db").to_string_lossy().into_owned(), ..Base::default() })
    }
    /// The version before is taken too when it is not here: changes of the owner are found by it.
    fn renew(&mut self, ctx: &Context) {
        let Some((one, new)) = self.now().map(|(one, version)| (one.clone(), version.clone())) else { return };
        let Some(renewed) = &self.renewed else { return };
        let Some(old) = one.versions.iter().find(|own| own.version == renewed.version).cloned() else { return };
        let (settings, all, base) = (self.settings.clone(), self.all.clone(), renewed.base.clone());
        self.work(ctx, move || News::Renewed((|| {
            let old = catalogue::take(&settings, &all, &one, &old)?;
            let new = catalogue::take(&settings, &all, &one, &new)?;
            catalogue::renew(Path::new(&base.path), &base.data, &old, &new)
        })()));
    }
    fn receive(&mut self) -> Option<Answer> {
        let news = self.work.as_ref()?.try_recv().ok()?;
        (self.work, self.part) = (None, None);
        match news {
            News::List(Ok(list)) => {
                self.catalogue = list;
                let place = self.renewed.as_ref().and_then(|renewed| newer(&self.catalogue, &renewed.base));
                if let Some((at, version, _)) = place { (self.open, self.version) = (at, version) }
                if self.catalogue.is_kept { self.said = Some((t!("Связи нет: показан список прошлого раза").into(), false)) }
            }
            News::Taken(Ok(_)) => {}
            News::Renewed(Ok(_)) => return self.now().map(|(one, version)| Answer::Renewed(t!("Сохранено: «{name}» обновлена до {version}", name = one.title, version = version.version))),
            News::List(Err(error)) | News::Taken(Err(error)) | News::Renewed(Err(error)) => self.said = Some((error, true)),
        }
        None
    }

    // ---- drawing

    pub fn draw(&mut self, ui: &mut Ui, look: &Look) -> Option<Answer> {
        let ctx = ui.ctx().clone();
        let mut answer = self.receive();
        if self.part.is_some() { ctx.request_repaint_after(Duration::from_millis(200)) }
        if ui.input(|input| input.key_pressed(Key::Escape)) { answer = Some(Answer::Back) }
        let narrow = ui.available_width() < 640.0;
        Panel::top("shelf-top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.horizontal_centered(|ui| {
            if look::icon_button(ui, look, icons::ARROW_LEFT, t!("Назад"), false).clicked() { answer = Some(Answer::Back) }
            ui.label(RichText::new(if self.renewed.is_some() { t!("Обновление базы") } else { t!("Новая база") }).font(bold(18.0)));
            if self.renewed.is_some() { return }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(crate::chrome::width());
                if plain_button(ui, look, icons::PLUS, t!("С нуля"), "").clicked() { answer = Some(Answer::Blank) }
                if plain_button(ui, look, icons::FOLDER_OPEN, t!("Своя конфигурация"), t!("Папка XML, проект EDT или файл .cf")).clicked() { answer = Some(Answer::Own) }
            });
        }));
        if self.catalogue.configurations.is_empty() { self.nothing(ui, look); return answer }
        Panel::bottom("shelf-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| if let Some(given) = self.foot(ui, look) { answer = Some(given) });
        if narrow {
            egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { self.list(ui, look); ui.add_space(12.0); self.about(ui, look) }));
        } else {
            Panel::left("shelf-side").exact_size(SIDE).resizable(false).frame(Frame::NONE.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list(ui, look)));
            egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 16, right: 8, top: 4, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().id_salt("shelf-about").auto_shrink(false).show(ui, |ui| self.about(ui, look)));
        }
        answer
    }
    /// The list has not come: why, and what may be done without it.
    fn nothing(&mut self, ui: &mut Ui, look: &Look) {
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 70.0).max(16.0));
            if self.work.is_some() { ui.label(RichText::new(t!("Читаю каталог конфигураций…")).color(look.muted)); return }
            ui.label(RichText::new(t!("Каталог конфигураций не открылся")).font(bold(TEXT)));
            ui.add_space(4.0);
            if let Some((why, _)) = &self.said { ui.add(Label::new(RichText::new(why).color(look.muted)).wrap()); }
            ui.add_space(12.0);
            if plain_button(ui, look, icons::REFRESH_CW, t!("Попробовать снова"), "").clicked() { self.ask(&ctx) }
        });
    }
    fn list(&mut self, ui: &mut Ui, look: &Look) {
        let mut chosen = None;
        for (at, one) in self.catalogue.configurations.iter().enumerate() {
            // a base is renewed by its own configuration only
            if self.renewed.is_some() && at != self.open { continue }
            let is_open = at == self.open;
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_open, &one.title));
            if response.hovered() { ui.painter().rect_filled(rect, 8.0, look.hover); }
            look::focus(ui, &response, look);
            icon(ui, pos2(rect.left() + 20.0, rect.center().y), sign(&one.icon), 20.0, if is_open { look.acc } else { look.muted });
            let room = rect.width() - 72.0;
            text(ui, pos2(rect.left() + 40.0, rect.center().y - 9.0), &one.title, bold(TEXT), look.text, room);
            let seen = text(ui, pos2(rect.left() + 40.0, rect.center().y + 10.0), &one.about, sans(SMALL), look.muted, room);
            icon(ui, pos2(rect.right() - 16.0, rect.center().y), if is_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 16.0, look.muted);
            if response.clicked() { chosen = Some((at, 0)) }
            if seen >= room - 4.0 { response.on_hover_text(&one.about); }
            if !is_open { continue }
            for (number, version) in one.versions.iter().enumerate() {
                let is_on = number == self.version;
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                let words = if number == 0 { t!("{version}, последняя", version = version.version) } else { version.version.clone() };
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_on, &words));
                let body = Rect::from_min_max(pos2(rect.left() + 32.0, rect.top()), rect.max);
                if is_on || response.hovered() { ui.painter().rect_filled(body, CornerRadius::same(8), if is_on { look.sel } else { look.hover }); }
                look::focus(ui, &response, look);
                text(ui, pos2(body.left() + 8.0, body.center().y), &words, sans(TEXT), look.text, body.width() - 130.0);
                let date = ui.painter().layout_no_wrap(day(&version.date), sans(SMALL), look.muted);
                ui.painter().galley(pos2(body.right() - 34.0 - date.size().x, body.center().y - date.size().y / 2.0), date, look.muted);
                if catalogue::here(&self.all, one, &version.version).is_some() { icon(ui, pos2(body.right() - 16.0, body.center().y), icons::CIRCLE_CHECK, 16.0, look.acc) }
                if response.clicked() { chosen = Some((at, number)) }
            }
        }
        // while something is taken, the details stay those of what is taken
        if let (Some(place), None) = (chosen, &self.work) { ((self.open, self.version), self.said) = (place, None) }
    }
    fn about(&self, ui: &mut Ui, look: &Look) {
        let Some((one, version)) = self.now() else { ui.label(RichText::new(t!("Версий пока нет")).color(look.muted)); return };
        ui.set_width((ui.available_width() - 12.0).min(640.0));
        ui.label(RichText::new(format!("{} {}", one.title, version.version)).font(bold(20.0)));
        ui.add(Label::new(RichText::new(&one.about).color(look.muted)).wrap());
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(28.0, 12.0);
            for (name, value) in [(t!("Дата выпуска"), day(&version.date)), (t!("Размер файла"), megabytes(version.size)), (t!("Нужна платформа"), t!("Registr {version} и новее", version = version.platform))] {
                ui.allocate_ui(vec2(150.0, 38.0), |ui| ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 2.0; caption(ui, look, name); ui.label(value); }));
            }
        });
        ui.add_space(16.0);
        ui.label(RichText::new(t!("В этой версии")).font(bold(TEXT)));
        ui.add_space(6.0);
        for change in &version.changes {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
                icon(ui, rect.center(), icons::CHECK, 14.0, look.acc);
                ui.add(Label::new(change).wrap());
            });
            ui.add_space(4.0);
        }
        if self.renewed.is_some() {
            ui.add_space(12.0);
            ui.add(Label::new(RichText::new(t!("Сначала закройте базу. Перед обновлением с неё снимается копия, прежняя конфигурация остаётся рядом")).color(look.muted)).wrap());
        }
    }
    fn foot(&mut self, ui: &mut Ui, look: &Look) -> Option<Answer> {
        let ctx = ui.ctx().clone();
        let mut answer = None;
        let here = self.now().and_then(|(one, version)| catalogue::here(&self.all, one, &version.version));
        let (is_busy, has) = (self.work.is_some(), self.now().is_some());
        let enter = !is_busy && ui.input(|input| input.key_pressed(Key::Enter));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (sign, label) = if self.renewed.is_some() { (icons::REFRESH_CW, t!("Обновить базу")) } else if here.is_some() { (icons::PLUS, t!("Создать базу")) } else { (icons::DOWNLOAD, t!("Скачать")) };
            let is_pressed = ui.add_enabled_ui(!is_busy && has, |ui| main_button(ui, look, sign, label, "Enter").clicked()).inner || enter && has;
            if is_pressed {
                if self.renewed.is_some() { self.renew(&ctx) } else if let Some(from) = &here {
                    let made = self.now().map(|(one, _)| self.make(one, from));
                    match made { Some(Ok(base)) => answer = Some(Answer::Made(base)), Some(Err(error)) => self.said = Some((error, true)), None => {} }
                } else { self.take(&ctx) }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.state(ui, look, here.is_some()));
        });
        answer
    }
    /// How far a download is, or what has come of it.
    fn state(&self, ui: &mut Ui, look: &Look, is_here: bool) {
        if let Some((file, size)) = &self.part {
            let come = std::fs::metadata(file).map_or(0, |about| about.len());
            let share = (come as f32 / (*size).max(1) as f32).clamp(0.02, 1.0);
            let (rect, _) = ui.allocate_exact_size(vec2(160.0f32.min(ui.available_width() * 0.5), 6.0), Sense::hover());
            ui.painter().rect_filled(rect, 3.0, look.sel);
            ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * share, rect.height())), 3.0, look.acc);
            caption(ui, look, &t!("Скачивается, {part} %", part = (share * 100.0).round()));
            return
        }
        if self.work.is_some() { caption(ui, look, t!("Обновляю…")); return }
        if let Some((said, is_bad)) = &self.said { ui.add(Label::new(RichText::new(said).size(SMALL).color(if *is_bad { look.err } else { look.muted })).wrap()).on_hover_text(said); return }
        if is_here && self.renewed.is_none() {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            icon(ui, rect.center(), icons::CIRCLE_CHECK, 16.0, look.acc);
            caption(ui, look, t!("Скачана, подпись верна"));
        }
    }
}

#[cfg(test)]
#[path = "shelf_tests.rs"]
mod tests;
