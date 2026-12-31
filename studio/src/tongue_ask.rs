//! Two questions about the language of code: when a configuration of 1C is opened for the first time and when one is given to 1C. The mock-up is `docs/kod-tili.html`.
use crate::app::{App, Page};
use crate::card::card;
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, plain_button, sans};
use eframe::egui::{Align, Context, CornerRadius, Key, Layout, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use registr::source::Form;
use registr::tongue::Tongue;
use registr::tongue_files::{self, Done};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

const WIDTH: f32 = 520.0;
const OPTION_HEIGHT: f32 = 60.0;

/// What another thread has found or done.
enum News { Counted(std::io::Result<(usize, usize)>), Written(std::io::Result<Done>), Folder(Option<PathBuf>) }

/// How code of a configuration of 1C is seen and kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First { Keep, Screen, Files }

#[derive(Debug, Default)]
enum Stage { #[default] Counts, Asks, Works, Done(Done) }

struct FirstQuestion { modules: usize, choice: First, is_working: bool, error: String }
struct Export { stage: Stage, uzbek: usize, modules: usize, to: Option<Tongue>, folder: String, error: String }

#[derive(Default)]
pub struct TongueAsk { first: Option<FirstQuestion>, export: Option<Export>, news: Option<Receiver<News>> }
impl TongueAsk { pub fn is_open(&self) -> bool { self.first.is_some() || self.export.is_some() } }

/// Whether a person who sees windows in Uzbek is asked about a configuration: it has modules and none of them is in Uzbek.
fn is_worth_asking(counted: (usize, usize)) -> bool { counted.0 == 0 && counted.1 > 0 }

/// The folder beside the configuration that a copy for 1C goes to.
fn beside(configuration: &Path) -> PathBuf {
    let name = configuration.file_stem().unwrap_or_default().to_string_lossy();
    let folder = crate::saving::beside(configuration.parent().unwrap_or(configuration));
    let first = folder.join(format!("{name}-1c"));
    (2..100).map(|number| folder.join(format!("{name}-1c-{number}"))).fold(first, |free, next| if free.exists() { next } else { free })
}

impl App {
    fn tongue_work(&mut self, work: impl FnOnce() -> News + Send + 'static) {
        let (send, receive) = channel();
        let wake = self.ctx.clone();
        self.tongue_ask.news = Some(receive);
        std::thread::spawn(move || { let _ = send.send(work()); wake.request_repaint(); });
    }

    /// Counts the modules of a configuration that is opened for the first time: the question comes when there is something to ask.
    pub fn look_at_tongue(&mut self) {
        if registr::tr::code() != "uz" || self.sight.tongue.is_some() { return }
        let Some(project) = &self.project else { return };
        if crate::bases::Bases::load().asked.contains(&project.source.path.to_string_lossy().into_owned()) { return }
        self.count_modules();
    }
    fn count_modules(&mut self) {
        let Some(folder) = self.project.as_ref().map(|project| project.source.xml.clone()) else { return };
        self.tongue_work(move || News::Counted(tongue_files::count(&folder)));
    }

    /// Opens the window that gives a configuration to 1C.
    pub fn ask_export(&mut self) {
        let Some(project) = &self.project else { return };
        let folder = beside(&project.source.path).to_string_lossy().into_owned();
        self.tongue_ask = TongueAsk { export: Some(Export { stage: Stage::Counts, uzbek: 0, modules: 0, to: Some(Tongue::Russian), folder, error: String::new() }), ..TongueAsk::default() };
        self.count_modules();
    }

    fn hear_tongue(&mut self) {
        let Some(news) = self.tongue_ask.news.as_ref().and_then(|news| news.try_recv().ok()) else { return };
        self.tongue_ask.news = None;
        match (news, &mut self.tongue_ask.export) {
            (News::Counted(Ok(counted)), None) => if is_worth_asking(counted) { self.tongue_ask.first = Some(FirstQuestion { modules: counted.1, choice: First::Keep, is_working: false, error: String::new() }) },
            (News::Counted(counted), Some(export)) => {
                export.stage = Stage::Asks;
                match counted { Ok((uzbek, modules)) => (export.uzbek, export.modules) = (uzbek, modules), Err(error) => export.error = error.to_string() }
                if export.uzbek == 0 { export.to = None }
            }
            (News::Written(Ok(done)), Some(export)) => export.stage = Stage::Done(done),
            (News::Written(Err(error)), Some(export)) => (export.stage, export.error) = (Stage::Asks, error.to_string()),
            (News::Folder(Some(folder)), Some(export)) => export.folder = folder.to_string_lossy().into_owned(),
            (News::Written(Ok(done)), None) => {
                self.tongue_ask.first = None;
                self.files_changed();
                self.status = t!("Переведено модулей: {count}", count = done.changed);
            }
            (News::Written(Err(error)), None) => if let Some(first) = &mut self.tongue_ask.first { (first.is_working, first.error) = (false, error.to_string()) },
            (News::Counted(Err(_)) | News::Folder(_), _) => {}
        }
    }

    /// All open modules are read from the disk again.
    fn files_changed(&mut self) {
        let (own, wanted) = (self.own_names(), self.sight.tongue);
        let Some(project) = self.project.clone() else { return };
        for page in &mut self.pages {
            let Page::Module(file, doc) = page else { continue };
            if let Ok(disk) = crate::project::Text::read(&project.files[*file].path) { **doc = crate::app::Doc::open(disk, wanted, &own) }
        }
        self.command(crate::app::Cmd::Reload);
    }

    /// A person has chosen how code of this configuration is seen; the question does not come again.
    fn answer_first(&mut self, choice: First) {
        let Some(project) = self.project.clone() else { return };
        if !cfg!(test) {
            let mut bases = crate::bases::Bases::load();
            bases.asked.push(project.source.path.to_string_lossy().into_owned());
            if let Err(error) = bases.save() { self.status = error }
        }
        match choice {
            First::Keep => self.tongue_ask.first = None,
            First::Screen => { self.tongue_ask.first = None; self.set_tongue(Tongue::Uzbek) }
            First::Files => {
                if !self.save_all() { return }
                if let Some(first) = &mut self.tongue_ask.first { (first.is_working, first.error) = (true, String::new()) }
                let folder = project.source.xml.clone();
                self.tongue_work(move || News::Written(tongue_files::translate(&folder, Tongue::Uzbek, None)));
            }
        }
    }

    fn write_export(&mut self) {
        let Some(folder) = self.project.as_ref().map(|project| project.source.xml.clone()) else { return };
        let is_saved = self.save_all();
        let Some(export) = &mut self.tongue_ask.export else { return };
        if !is_saved { export.error = self.status.clone(); return }
        let target = PathBuf::from(export.folder.trim());
        if !target.is_absolute() { export.error = t!("Укажите папку целиком").into(); return }
        export.error.clear();
        export.stage = Stage::Works;
        let to = export.to;
        self.tongue_work(move || News::Written(match to { Some(to) => tongue_files::translate(&folder, to, Some(&target)), None => tongue_files::copy(&folder, &target) }));
    }

    fn pick_folder(&mut self) {
        // macOS lets only the main thread show the dialog of the system
        let ask = || News::Folder(rfd::FileDialog::new().pick_folder());
        if cfg!(target_os = "macos") { let (send, receive) = channel(); let _ = send.send(ask()); self.tongue_ask.news = Some(receive) } else { self.tongue_work(ask) }
    }

    /// Shows the question that is open; true: it is on the screen.
    pub fn tongue_window(&mut self, look: &Look, ctx: &Context) -> bool {
        self.hear_tongue();
        if self.tongue_ask.first.is_some() { self.first_window(look, ctx); return true }
        if self.tongue_ask.export.is_some() { self.export_window(look, ctx); return true }
        false
    }

    fn first_window(&mut self, look: &Look, ctx: &Context) {
        let has_own_files = self.project.as_ref().is_some_and(|project| project.source.form != Form::Edt);
        let Some(first) = &mut self.tongue_ask.first else { return };
        let (mut is_chosen, is_working, error) = (false, first.is_working, first.error.clone());
        let modules = first.modules;
        let choice = &mut first.choice;
        let is_closed = card(ctx, look, "tongue-first", t!("Перевести слова кода?"), WIDTH, |ui| {
            words(ui, look, &t!("Модули написаны на русском или английском: {count}. Имена, строки и пояснения не меняются.", count = modules));
            option(ui, look, t!("Нет, оставить как есть"), t!("Код показывается и хранится на своём языке"), choice, First::Keep);
            option(ui, look, t!("По-узбекски только на экране"), t!("Файл остаётся прежним, 1С его читает"), choice, First::Screen);
            if has_own_files { option(ui, look, t!("По-узбекски и в файлах"), t!("Перед передачей в 1С понадобится перевод"), choice, First::Files); }
            fault(ui, look, &error);
        }, |ui| {
            if is_working { waiting(ui, look, t!("Перевожу модули…")); return }
            is_chosen = main_button(ui, look, icons::CHECK, t!("Выбрать"), "Enter").clicked();
        });
        if is_working { return }
        let choice = *choice;
        if is_chosen || ctx.input(|input| input.key_pressed(Key::Enter)) { self.answer_first(choice) } else if is_closed { self.answer_first(First::Keep) }
    }

    fn export_window(&mut self, look: &Look, ctx: &Context) {
        #[derive(Clone, Copy, PartialEq)]
        enum Act { None, Pick, Write, Show, Close }
        let is_free = self.tongue_ask.news.is_none();
        let Some(export) = &mut self.tongue_ask.export else { return };
        let (mut act, mut is_picked) = (Act::None, false);
        let is_done = matches!(export.stage, Stage::Done(_));
        let (is_busy, note) = match export.stage { Stage::Counts => (true, t!("Считаю модули…")), Stage::Works => (true, t!("Записываю копию…")), _ => (false, "") };
        let is_closed = card(ctx, look, "tongue-export", t!("Выгрузка для 1С"), WIDTH, |ui| {
            if let Stage::Done(done) = &export.stage { return told(ui, look, done, &export.folder) }
            if matches!(export.stage, Stage::Counts) { words(ui, look, note); return }
            if export.uzbek == 0 { words(ui, look, &t!("1С прочтёт все модули ({count}): переводить нечего.", count = export.modules)); } else {
                words(ui, look, &t!("Модулей на узбекском: {count}. 1С их не читает, перевести?", count = export.uzbek));
                option(ui, look, t!("Да, на русский"), "Agar … Unda → Если … Тогда", &mut export.to, Some(Tongue::Russian));
                option(ui, look, t!("Да, на английский"), "Agar … Unda → If … Then", &mut export.to, Some(Tongue::English));
                option(ui, look, t!("Нет, как есть"), t!("1С покажет ошибки в модулях на узбекском"), &mut export.to, None);
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t!("В какую папку")).font(sans(SMALL)).color(look.muted));
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
                if plain_button(ui, look, icons::FOLDER_OPEN, t!("Выбрать…"), "").clicked() && is_free { is_picked = true }
                field(ui, look, "tongue-folder", "", &mut export.folder);
            });
            ui.add_space(8.0);
            ui.label(RichText::new(t!("Ваши файлы не меняются: для 1С пишется отдельная копия.")).font(sans(SMALL)).color(look.muted));
            fault(ui, look, &export.error);
        }, |ui| {
            if is_busy { waiting(ui, look, note); return }
            if is_done {
                if main_button(ui, look, icons::FOLDER_OPEN, t!("Открыть папку"), "").clicked() { act = Act::Show }
                if plain_button(ui, look, "", t!("Закрыть"), "Esc").clicked() { act = Act::Close }
                return
            }
            if main_button(ui, look, icons::UPLOAD, t!("Выгрузить"), "Enter").clicked() || ui.input(|input| input.key_pressed(Key::Enter)) { act = Act::Write }
            if plain_button(ui, look, "", t!("Отмена"), "Esc").clicked() { act = Act::Close }
        });
        if is_picked { act = Act::Pick }
        let folder = PathBuf::from(export.folder.trim());
        match act {
            // a copy that is being written is not left half way
            _ if is_closed && !matches!(export.stage, Stage::Works) => self.tongue_ask = TongueAsk::default(),
            Act::Pick => self.pick_folder(),
            Act::Write => self.write_export(),
            Act::Show => if let Err(error) = crate::launch::open(&folder) { self.status = error },
            Act::Close => self.tongue_ask = TongueAsk::default(),
            Act::None => {}
        }
    }
}

fn words(ui: &mut Ui, look: &Look, text: &str) { ui.label(RichText::new(text).font(sans(TEXT)).color(look.muted)); ui.add_space(12.0); }
fn fault(ui: &mut Ui, look: &Look, text: &str) { if !text.is_empty() { ui.add_space(8.0); ui.label(RichText::new(text).font(sans(TEXT)).color(look.err)); } }
fn waiting(ui: &mut Ui, look: &Look, text: &str) { ui.label(RichText::new(text).font(sans(TEXT)).color(look.muted)); ui.spinner(); }

/// What has been written and the places that a person has to look at.
fn told(ui: &mut Ui, look: &Look, done: &Done, folder: &str) {
    ui.label(RichText::new(t!("Готово: модулей {all}, переведено файлов {changed}", all = done.modules, changed = done.changed)).font(bold(TEXT)).color(look.text));
    ui.label(RichText::new(folder).font(sans(TEXT)).color(look.muted));
    if done.doubts.is_empty() { return }
    ui.add_space(12.0);
    ui.label(RichText::new(t!("Проверьте сами: {count}", count = done.doubts.len())).font(bold(TEXT)).color(look.warn));
    ScrollArea::vertical().max_height(200.0).auto_shrink([false, true]).show(ui, |ui| for doubt in &done.doubts {
        ui.label(RichText::new(format!("{}:{}", doubt.file.display(), doubt.line)).font(sans(SMALL)).color(look.muted));
        ui.label(RichText::new(&doubt.text).font(sans(TEXT)).color(look.text));
        ui.add_space(4.0);
    });
}

/// One answer: a circle, its name and what follows from it.
fn option<T: PartialEq>(ui: &mut Ui, look: &Look, name: &str, about: &str, now: &mut T, value: T) -> Response {
    let (rect, answer) = ui.allocate_exact_size(vec2(ui.available_width(), OPTION_HEIGHT), Sense::click());
    ui.add_space(8.0);
    if answer.clicked() { *now = value } else if *now != value { return shown(ui, look, rect, answer, name, about, false) }
    shown(ui, look, rect, answer, name, about, true)
}
fn shown(ui: &mut Ui, look: &Look, rect: Rect, answer: Response, name: &str, about: &str, is_on: bool) -> Response {
    let ground = if is_on { look.sel } else if answer.hovered() { look.hover } else { look.bg };
    ui.painter().rect(rect, CornerRadius::same(8), ground, Stroke::new(1.0, if is_on { look.acc } else { look.line }), StrokeKind::Inside);
    let center = pos2(rect.left() + 21.0, rect.top() + 21.0);
    ui.painter().circle_stroke(center, if is_on { 6.5 } else { 8.0 }, Stroke::new(if is_on { 5.0 } else { 2.0 }, if is_on { look.acc } else { look.muted }));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 42.0, rect.top()), rect.max)));
    look::text(&mut inside, pos2(rect.left() + 42.0, rect.top() + 21.0), name, bold(TEXT), look.text, rect.width() - 54.0);
    look::text(&mut inside, pos2(rect.left() + 42.0, rect.top() + 41.0), about, sans(SMALL), look.muted, rect.width() - 54.0);
    look::focus(ui, &answer, look);
    let name = name.to_string();
    answer.widget_info(move || WidgetInfo::selected(Role::RadioButton, true, is_on, &name));
    answer
}

#[cfg(test)]
#[path = "tongue_ask_tests.rs"]
mod tests;
