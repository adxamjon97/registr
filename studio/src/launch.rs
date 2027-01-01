//! The first window: which base to open and how. The mockup is `docs/launcher.html`.
use crate::app::{default_base, hide_password};
use crate::bases::{Base, Bases};
use crate::icons;
use crate::opening::{Answer, Opening};
use crate::renewal::{Page, Renewal};
use crate::shelf::{self, Shelf};
use crate::look::{self, Look, ROW, SMALL, TEXT, bold, caption, field, icon_button, main_button, plain_button, sans, text};
use crate::view::sign;
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2, ViewportCommand, pos2, vec2};
use registr::source::{Form, Source};
use registr::value::{DAY, date_text, now};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Studio, Work }
/// A new base, or the one with this number under change.
struct Edit { of: Option<usize>, form: Form, base: Base, server: bool, error: String, /** A new configuration is made in the folder. */ blank: bool }
enum Done { Ready(Source, Option<String>), Saved(PathBuf), Took(Duration) }
struct Job { title: String, start: Instant, about: Option<Duration>, cancel: Arc<AtomicBool>, news: Receiver<Result<Done, String>>, then: Option<Mode> }
enum Screen { List, /** How the current base opens. */ Opening(Box<Opening>), Edit(Box<Edit>), Job(Job), /** Ready, but the converter has left something out. */ Note(Box<Source>, String, Mode), /** Updates of the program. */ Renewal(Page), /** Ready configurations for a new base or for the current one. */ Shelf(Box<Shelf>) }

pub struct Launch {
    pub bases: Bases, pub cur: usize, find: String, screen: Screen, said: String,
    /// What the person chose: the window becomes this.
    pub chosen: Option<(Mode, Source, String)>,
    picked: Option<Receiver<Option<PathBuf>>>,
    /// Newer configurations for bases, by their folders. `None`: it is to be found out.
    newer: Option<HashMap<String, String>>,
    /// The list of configurations is asked once, quietly.
    asked: Option<Receiver<()>>,
}
fn form(p: &str) -> Form { if p.to_lowercase().ends_with(".cf") { Form::Cf } else if Path::new(p).join("src/Configuration").is_dir() { Form::Edt } else { Form::Xml } }
pub(crate) fn when(t: i64) -> String { if t == 0 { return String::new() } match now() / DAY - t / DAY { 0 => t!("сегодня, {time}", time = date_text(t, "HH:mm")), 1 => t!("вчера").into(), _ => crate::look::day(t) } }
/// The home folder is «~» for people.
fn near(p: &str) -> String { std::env::var("HOME").ok().filter(|h| !h.is_empty()).and_then(|h| p.strip_prefix(&h).map(|r| format!("~{r}"))).unwrap_or_else(|| p.into()) }
fn far(p: &str) -> String { let p = p.trim(); match (p.strip_prefix("~/"), std::env::var("HOME")) { (Some(r), Ok(h)) => format!("{h}/{r}"), _ => p.into() } }

impl Launch {
    pub fn new(bases: Bases) -> Launch { Launch { bases, cur: 0, find: String::new(), screen: Screen::List, said: String::new(), chosen: None, picked: None, newer: None, asked: None } }
    pub fn tell(&mut self, t: String) { self.said = t }
    fn shown(&self) -> Vec<usize> { let f = self.find.to_lowercase(); (0..self.bases.list.len()).filter(|i| self.bases.list[*i].name.to_lowercase().contains(f.trim())).collect() }
    fn save(&mut self) { self.newer = None; if let Err(x) = self.bases.save() { self.said = x } }
    fn edit(&mut self, of: Option<usize>) {
        let base = of.map(|i| self.bases.list[i].clone()).unwrap_or_default();
        self.screen = Screen::Edit(Box::new(Edit { of, form: form(&base.path), server: base.server(), base, error: String::new(), blank: false }));
    }
    /// The window of a new base: ready configurations, and the form of one's own when there is nowhere to take them from.
    fn add(&mut self, ctx: &Context, renewal: &Renewal) {
        if renewal.settings.has_source() && !cfg!(test) { self.screen = Screen::Shelf(Shelf::open(ctx, &renewal.settings, None).into()) } else { self.edit(None) }
    }
    fn shelf(&mut self, look: &Look, ui: &mut Ui) {
        let Screen::Shelf(shelf) = &mut self.screen else { return };
        let Some(answer) = shelf.draw(ui, look) else { return };
        (self.screen, self.newer) = (Screen::List, None);
        ui.ctx().request_repaint();
        match answer {
            shelf::Answer::Back => {}
            shelf::Answer::Own => self.edit(None),
            shelf::Answer::Blank => { self.edit(None); if let Screen::Edit(edit) = &mut self.screen { edit.blank = true } }
            shelf::Answer::Made(base) => {
                self.said = t!("Сохранено: база «{name}» создана в {folder}", name = base.name, folder = near(&Path::new(&base.path).parent().unwrap_or(Path::new("")).to_string_lossy()));
                self.bases.list.insert(0, base);
                self.cur = 0;
                self.find.clear();
                self.save();
            }
            shelf::Answer::Renewed(said) => self.said = said,
        }
    }
    /// Which bases have a newer configuration. The net is asked once, in a thread of its own; the list shows what is known already.
    fn learn_newer(&mut self, ctx: &Context, renewal: &Renewal) {
        let settings = &renewal.settings;
        if cfg!(test) || !settings.has_source() { return }
        match &self.asked {
            None => {
                let (sender, news) = channel();
                self.asked = Some(news);
                if settings.is_automatic {
                    let (settings, ctx) = (settings.clone(), ctx.clone());
                    std::thread::spawn(move || if registr::catalogue::load(&settings, &crate::bases::catalogue()).is_ok() { let _ = sender.send(()); ctx.request_repaint() });
                }
            }
            Some(news) => if news.try_recv().is_ok() { self.newer = None },
        }
        if self.newer.is_none() { self.newer = Some(self.bases.list.iter().filter_map(|base| Some((base.path.clone(), shelf::waiting(settings, base)?))).collect()) }
    }
    /// Puts a base into the list: a dropped folder, a chosen file.
    pub fn take(&mut self, p: &Path) {
        match Source::find(p) {
            Ok(s) => { self.edit(None); if let Screen::Edit(e) = &mut self.screen { (e.form, e.base) = (s.form, Base::of(&s)) } }
            Err(x) => self.said = x,
        }
    }
    fn accept(&mut self) {
        let Screen::Edit(e) = &mut self.screen else { return };
        if e.blank {
            let p = far(&e.base.path);
            if p.trim().is_empty() { e.error = t!("Выберите пустую папку для новой конфигурации").into(); return }
            let title = Some(e.base.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| Path::new(&p).file_name().unwrap_or_default().to_string_lossy().into_owned());
            if let Err(x) = registr::change::empty(Path::new(&p), &title) { e.error = x; return }
            (e.blank, e.form) = (false, Form::Xml);
        }
        let s = match Source::find(Path::new(&far(&e.base.path))) { Ok(s) => s, Err(x) => { e.error = x; return } };
        if e.server && !e.base.server() { e.error = t!("Адрес сервера начинается с postgres://").into(); return }
        e.base.path = s.path.to_string_lossy().into_owned();
        if !e.server && (e.base.data.trim().is_empty() || e.base.server()) { e.base.data = default_base(&s) }
        e.base.data = far(&e.base.data);
        if let (false, Some(folder)) = (e.server, Path::new(&e.base.data).parent().filter(|folder| !folder.as_os_str().is_empty() && !folder.is_dir())) { e.error = t!("Файл данных: папки {folder} нет", folder = folder.display()); return }
        if !e.server && Path::new(&e.base.data).is_dir() { e.error = t!("Файл данных: {name} это папка, допишите имя файла", name = e.base.data); return }
        if e.base.name.trim().is_empty() { e.base.name = Base::of(&s).name }
        match e.of { Some(i) => { self.bases.list[i] = e.base.clone(); self.cur = i } None => { self.bases.list.insert(0, e.base.clone()); self.cur = 0 } }
        (self.screen, self.said) = (Screen::List, String::new());
        self.find.clear();
        self.save();
    }
    /// Opens the current base; what is not XML is converted on the way.
    pub fn open(&mut self, ctx: &Context, mode: Mode) {
        let Some(b) = self.bases.list.get(self.cur) else { return };
        let (title, path) = (t!("Читаю конфигурацию «{name}»", name = b.name), b.path.clone());
        self.job(ctx, title, Some(mode), move |cancel, say| {
            let s = Source::find(Path::new(&path))?;
            if let Some(d) = s.estimate()? { say(Done::Took(d)) }
            s.prepare(cancel).map(|n| Done::Ready(s, n))
        });
    }
    /// A configuration given to the program: it comes into the list if it is not there.
    pub fn open_other(&mut self, ctx: &Context, s: Source, data: String, mode: Mode) {
        let mut b = Base::of(&s);
        if !data.is_empty() { b.data = data }
        self.cur = self.bases.list.iter().position(|x| (&x.path, &x.data) == (&b.path, &b.data)).unwrap_or_else(|| { self.bases.list.insert(0, b); 0 });
        self.open(ctx, mode);
    }
    fn save_cf(&mut self, ctx: &Context) {
        let Some(b) = self.bases.list.get(self.cur) else { return };
        let (title, path) = (t!("Сохраняю «{name}» в .cf", name = b.name), b.path.clone());
        self.job(ctx, title, None, move |cancel, _| {
            let s = Source::find(Path::new(&path))?;
            s.prepare(cancel)?;
            // the first name that is free: other files are not touched
            let stem = s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let to = (0..).map(|n| s.path.with_file_name(if n == 0 { format!("{stem}.cf") } else { format!("{stem}-{n}.cf") })).find(|p| !p.exists()).unwrap_or_default();
            s.save_cf(&to, cancel).map(|_| Done::Saved(to))
        });
    }
    fn job(&mut self, ctx: &Context, title: String, then: Option<Mode>, work: impl FnOnce(&AtomicBool, &dyn Fn(Done)) -> Result<Done, String> + Send + 'static) {
        let (tx, news) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (c, ctx) = (cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = work(&c, &|d| { let _ = tx.send(Ok(d)); ctx.request_repaint() });
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.said.clear();
        self.screen = Screen::Job(Job { title, start: Instant::now(), about: None, cancel, news, then });
    }
    fn receive(&mut self) {
        if let Some(p) = self.picked.as_ref().and_then(|r| r.try_recv().ok()) { self.picked = None; if let (Some(p), Screen::Edit(e)) = (p, &mut self.screen) { let of = e.of; self.take(&p); if let Screen::Edit(e) = &mut self.screen { e.of = of } } }
        while let Screen::Job(j) = &mut self.screen {
            let Ok(n) = j.news.try_recv() else { break };
            let then = j.then;
            match n {
                Ok(Done::Took(d)) => j.about = Some(d),
                Ok(Done::Saved(p)) => { self.said = t!("Сохранено: {file}", file = near(&p.to_string_lossy())); self.screen = Screen::List }
                Ok(Done::Ready(s, None)) => self.choose(s, then),
                Ok(Done::Ready(s, Some(note))) => self.screen = Screen::Note(Box::new(s), note, then.unwrap_or(Mode::Studio)),
                Err(x) => { self.said = x; self.screen = Screen::List }
            }
        }
    }
    fn choose(&mut self, s: Source, mode: Option<Mode>) {
        self.screen = Screen::List;
        let (Some(b), Some(m)) = (self.bases.list.get_mut(self.cur), mode) else { return };
        b.used = now();
        self.chosen = Some((m, s, b.data.clone()));
        // the last used goes first
        self.bases.list[..=self.cur].rotate_right(1);
        self.cur = 0;
        self.save();
    }

    // ---- drawing ----

    pub fn draw(&mut self, ui: &mut Ui, renewal: &mut Renewal) {
        let ctx = ui.ctx().clone();
        let dark = self.bases.dark(&ctx);
        if !look::ready(&ctx, dark) { return }
        let l = look::of(dark);
        self.receive();
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| Some(f.path().to_path_buf()))) { self.take(&p) }
        ui.painter().rect_filled(ui.max_rect(), 0.0, l.bg);
        let top = ui.max_rect();
        crate::chrome::bar(ui, egui::Rect::from_min_size(top.min, vec2(top.width(), crate::chrome::HEIGHT)));
        if matches!(self.screen, Screen::List) && renewal.has_news() { self.screen = Screen::Renewal(Page::News) }
        if let Screen::Renewal(page) = self.screen {
            let room = Rect::from_min_max(pos2(top.left(), top.top() + crate::chrome::HEIGHT), top.max);
            let is_seen = ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| renewal.draw(ui, l, page)).inner;
            if is_seen { self.screen = Screen::List; ctx.request_repaint() }
            return
        }
        match &self.screen { Screen::List if self.bases.list.is_empty() => self.empty(l, ui, renewal), Screen::List => self.list(l, ui, &ctx, renewal), Screen::Edit(_) => self.form(l, ui, &ctx), Screen::Opening(_) => self.opening(l, ui), Screen::Job(_) | Screen::Note(..) => self.wait(l, ui), Screen::Shelf(_) => self.shelf(l, ui), Screen::Renewal(_) => {} }
    }
    fn opening(&mut self, look: &Look, ui: &mut Ui) {
        let Screen::Opening(opening) = &mut self.screen else { return };
        let Some(answer) = opening.draw(ui, look) else { return };
        if let (Answer::Save, Some(base)) = (answer, self.bases.list.get_mut(self.cur)) { base.manner = opening.manner.clone(); self.save() }
        self.screen = Screen::List;
        ui.ctx().request_repaint();
    }
    fn middle(ui: &mut Ui, h: f32, f: impl FnOnce(&mut Ui)) { ui.vertical_centered(|ui| { ui.add_space(((ui.available_height() - h) / 2.0).max(16.0)); f(ui) }); }
    fn empty(&mut self, l: &Look, ui: &mut Ui, renewal: &Renewal) {
        let mut add = false;
        Self::middle(ui, 150.0, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(32.0, 40.0), Sense::hover());
            look::icon(ui, r.center(), icons::DATABASE, 32.0, l.muted);
            ui.label(RichText::new(t!("Баз пока нет")).font(bold(TEXT)));
            ui.add_space(4.0);
            let hint = if renewal.settings.has_source() && !cfg!(test) { t!("Возьмите готовую конфигурацию или добавьте свою") } else { t!("Добавьте папку XML, проект EDT или файл .cf") };
            ui.label(RichText::new(hint).color(l.muted));
            ui.add_space(12.0);
            add = main_button(ui, l, icons::PLUS, t!("Добавить базу"), "Ins").clicked();
            if !self.said.is_empty() { ui.add_space(12.0); ui.label(RichText::new(&self.said).color(l.err)); }
        });
        if add || ui.input(|i| i.key_pressed(Key::Insert)) { self.add(&ui.ctx().clone(), renewal) }
    }
    fn list(&mut self, l: &Look, ui: &mut Ui, ctx: &Context, renewal: &mut Renewal) {
        let shown = self.shown();
        if !shown.contains(&self.cur) { self.cur = shown.first().copied().unwrap_or(self.cur) }
        let popup = egui::Popup::is_any_open(ctx);
        self.learn_newer(ctx, renewal);
        let (mut mode, mut new, mut renew) = (None, false, None);
        if !popup {
            let at = shown.iter().position(|i| *i == self.cur).unwrap_or(0);
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) { self.cur = shown.get(at + 1).copied().unwrap_or(self.cur) }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) { self.cur = at.checked_sub(1).map_or(self.cur, |a| shown[a]) }
                if i.consume_key(Modifiers::COMMAND, Key::Enter) { mode = Some(Mode::Studio) } else if i.consume_key(Modifiers::NONE, Key::Enter) { mode = Some(Mode::Work) }
                new = i.consume_key(Modifiers::NONE, Key::Insert);
            });
            if shown.is_empty() { mode = None }
        }
        Panel::top("launch-top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 0 })).show(ui, |ui| ui.horizontal_centered(|ui| {
            sign(ui, l.dark);
            ui.label(RichText::new("Registr").font(bold(TEXT)));
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(crate::chrome::width());
                let m = icon_button(ui, l, icons::ELLIPSIS, t!("Ещё"), false);
                self.menu(l, &m, ctx, renewal);
                new |= icon_button(ui, l, icons::PLUS, t!("Добавить базу Ins"), false).clicked();
                let f = field(ui, l, "launch-find", t!("Найти базу"), &mut self.find);
                // the keyboard belongs to the search: letters find, arrows and Enter choose
                if ctx.memory(|m| m.focused().is_none()) && !popup { f.request_focus() }
            });
        }));
        Panel::bottom("launch-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add_enabled_ui(!shown.is_empty(), |ui| {
            if main_button(ui, l, icons::PLAY, t!("Предприятие"), t!("Работать с данными, Enter")).clicked() { mode = Some(Mode::Work) }
            if plain_button(ui, l, icons::BRACES, t!("Конфигуратор"), t!("Менять конфигурацию, Ctrl+Enter")).clicked() { mode = Some(Mode::Studio) }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&self.said).size(SMALL).color(if self.said.starts_with(t!("Сохранено")) { l.muted } else { l.err })).truncate()).on_hover_text(&self.said));
        })));
        if let Some(page) = renewal.line(ui, l) { self.screen = Screen::Renewal(page) }
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| {
            if shown.is_empty() { ui.label(RichText::new(t!("Нет базы с таким именем")).color(l.muted)); }
            ScrollArea::vertical().auto_shrink(false).show_rows(ui, 2.0 * ROW, shown.len(), |ui, rows| for i in &shown[rows] {
                let b = &self.bases.list[*i];
                let on = *i == self.cur;
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * ROW), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &b.name));
                if on || resp.hovered() { ui.painter().rect_filled(r, 8.0, if on { l.sel } else { l.hover }); }
                look::icon(ui, pos2(r.left() + 22.0, r.center().y), if b.server() { icons::SERVER } else { icons::DATABASE }, 20.0, if on { l.acc } else { l.muted });
                let right = |x: f32, t: &str| { let g = ui.painter().layout_no_wrap(t.into(), sans(SMALL), l.muted); ui.painter().galley(pos2(x - g.size().x, r.center().y - g.size().y / 2.0), g, l.muted); };
                let waits = self.newer.as_ref().and_then(|all| all.get(&b.path));
                if waits.is_none() { right(r.right() - 12.0, &when(b.used)) }
                right(r.right() - 120.0, if b.server() { "PostgreSQL" } else { form(&b.path).ru() });
                let w = r.width() - 270.0;
                text(ui, pos2(r.left() + 44.0, r.center().y - 9.0), &b.name, bold(TEXT), l.text, w);
                text(ui, pos2(r.left() + 44.0, r.center().y + 10.0), &if b.server() { hide_password(&b.data) } else { near(&b.path) }, sans(SMALL), l.muted, w);
                if let Some(version) = waits {
                    let room = Rect::from_center_size(pos2(r.right() - 62.0, r.center().y), vec2(108.0, 32.0));
                    let button = ui.scope_builder(egui::UiBuilder::new().max_rect(room).layout(Layout::right_to_left(Align::Center)), |ui| look::link(ui, l, icons::REFRESH_CW, version)).inner;
                    if button.on_hover_text(t!("Обновить конфигурацию до {version}", version)).clicked() { renew = Some(*i) }
                }
                if on && resp.has_focus() { ui.painter().rect_stroke(r, 8.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
                if resp.clicked() { self.cur = *i }
                if resp.double_clicked() { self.cur = *i; mode = Some(Mode::Work) }
            });
        });
        if let Some(number) = renew { self.cur = number; self.screen = Screen::Shelf(Shelf::open(ctx, &renewal.settings, Some(self.bases.list[number].clone())).into()); return }
        if new { self.add(ctx, renewal); return }
        if let Some(m) = mode { self.open(ctx, m) }
    }
    fn menu(&mut self, l: &Look, m: &egui::Response, ctx: &Context, renewal: &mut Renewal) {
        let has = !self.shown().is_empty();
        egui::Popup::menu(m).width(240.0).show(|ui| {
            let mut one = |icon, label, on: bool| ui.add_enabled_ui(on, |ui| look::line(ui, l, look::Line { icon, label, ..Default::default() }).clicked()).inner;
            if one(icons::PENCIL, t!("Изменить"), has) { self.edit(Some(self.cur)) }
            if one(icons::MONITOR, t!("Как открывать"), has) { let base = &self.bases.list[self.cur]; self.screen = Screen::Opening(Opening::new(&base.name, &base.path, base.manner.clone()).into()) }
            if one(icons::FOLDER_OPEN, t!("Показать в папке"), has) { let p = PathBuf::from(&self.bases.list[self.cur].path); if let Err(x) = reveal(&p) { self.said = x } }
            if one(icons::FILE_TEXT, t!("Сохранить как .cf"), has) { self.save_cf(ctx) }
            if one(icons::X, t!("Убрать из списка"), has) { let b = self.bases.list.remove(self.cur); self.save(); self.said = t!("Сохранено: «{name}» убрана из списка, файлы на месте", name = b.name) }
            if one(icons::DOWNLOAD, t!("Обновление программы"), true) { renewal.ask_previous(); self.screen = Screen::Renewal(Page::Settings) }
            if one(icons::SUN_MOON, t!("Светлая или тёмная тема"), true) { self.bases.light = !self.bases.light; self.save() }
            if let Some(c) = crate::bases::languages(ui, l, self.bases.taste.lang) { self.bases.taste.lang = c; crate::bases::speak(c, ""); self.save() }
        });
    }
    fn form(&mut self, l: &Look, ui: &mut Ui, ctx: &Context) {
        let Screen::Edit(e) = &mut self.screen else { return };
        let (mut ok, mut back, mut pick) = (ctx.input(|i| i.key_pressed(Key::Enter)) && !egui::Popup::is_any_open(ctx), ctx.input(|i| i.key_pressed(Key::Escape)), false);
        Panel::bottom("launch-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ok |= main_button(ui, l, icons::CHECK, if e.of.is_some() { t!("Готово") } else { t!("Добавить") }, "Enter").clicked();
            back |= plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
        }));
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(16)).show(ui, |ui| {
            ui.label(RichText::new(if e.of.is_some() { t!("База") } else { t!("Новая база") }).font(bold(18.0)));
            ui.add_space(14.0);
            let new = e.of.is_none();
            ui.columns(3 + new as usize, |c| for (ui, (f, i, t)) in c.iter_mut().zip([(Some(Form::Xml), icons::FOLDER_OPEN, t!("Папка XML")), (Some(Form::Edt), icons::FOLDER_TREE, t!("Проект EDT")), (Some(Form::Cf), icons::FILE_TEXT, t!("Файл .cf")), (None, icons::PLUS, t!("С нуля"))]) {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                let on = f.map_or(e.blank, |f| !e.blank && e.form == f);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, t));
                ui.painter().rect(r, 6.0, if on { l.sel } else if resp.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, if on || resp.has_focus() { l.acc } else { l.line }), egui::StrokeKind::Inside);
                look::icon(ui, pos2(r.left() + 22.0, r.center().y), i, 18.0, if on { l.acc } else { l.muted });
                text(ui, pos2(r.left() + 40.0, r.center().y), t, sans(TEXT), l.text, r.width() - 48.0);
                if resp.clicked() { e.blank = f.is_none(); e.form = f.unwrap_or(Form::Xml); e.error.clear() }
            });
            ui.add_space(16.0);
            caption(ui, l, if e.blank { t!("Пустая папка для новой конфигурации") } else { t!("Где конфигурация") });
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                pick = icon_button(ui, l, icons::FOLDER_OPEN, t!("Выбрать"), false).clicked();
                field(ui, l, "launch-path", if e.form == Form::Cf { t!("Путь к файлу .cf") } else { t!("Путь к папке") }, &mut e.base.path);
            });
            ui.add_space(16.0);
            caption(ui, l, t!("Название"));
            ui.add_space(4.0);
            field(ui, l, "launch-name", t!("По имени папки"), &mut e.base.name);
            ui.add_space(16.0);
            caption(ui, l, t!("Данные"));
            ui.add_space(4.0);
            let names = [t!("Файл на этом компьютере"), t!("Сервер PostgreSQL")];
            egui::ComboBox::from_id_salt("launch-data").width(ui.available_width()).selected_text(names[e.server as usize]).show_ui(ui, |ui| for (v, n) in [(false, names[0]), (true, names[1])] { ui.selectable_value(&mut e.server, v, n); });
            ui.add_space(8.0);
            let mut data = if e.server == e.base.server() { e.base.data.clone() } else { String::new() };
            let secret = data.rsplit_once('@').is_some();
            if e.server { if ui.add(egui::TextEdit::singleline(&mut data).id(Id::unique("launch-server")).password(secret).hint_text(RichText::new(t!("postgres://имя:пароль@сервер/база")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7))).changed() { e.base.data = data } }
            else if field(ui, l, "launch-file", t!("Файл .db рядом с конфигурацией"), &mut data).changed() { e.base.data = data }
            if !e.error.is_empty() { ui.add_space(12.0); ui.label(RichText::new(&e.error).color(l.err)); }
        });
        if pick && self.picked.is_none() {
            let (tx, rx) = channel();
            let (cf, ctx) = (e.form == Form::Cf, ctx.clone());
            self.picked = Some(rx);
            // the dialog of the system does not stop the window; macOS lets only the main thread show it
            let ask = move || { let d = rfd::FileDialog::new(); let _ = tx.send(if cf { d.add_filter(t!("Конфигурация 1С"), &["cf"]).pick_file() } else { d.pick_folder() }); ctx.request_repaint() };
            if cfg!(target_os = "macos") { ask() } else { std::thread::spawn(ask); }
        }
        if back { self.screen = Screen::List } else if ok { self.accept() }
    }
    fn wait(&mut self, l: &Look, ui: &mut Ui) {
        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        let mut go = false;
        match &mut self.screen {
            Screen::Job(j) => {
                let past = j.start.elapsed();
                ui.ctx().request_repaint_after(Duration::from_millis(200));
                // most bases open at once: nothing flashes
                if past < Duration::from_millis(250) { return }
                Self::middle(ui, 150.0, |ui| {
                    ui.label(RichText::new(&j.title).font(bold(TEXT)));
                    ui.add_space(14.0);
                    let (r, _) = ui.allocate_exact_size(vec2(360.0f32.min(ui.available_width()), 6.0), Sense::hover());
                    // the time is only a guess, so the end is never shown before it comes
                    let part = j.about.filter(|a| !a.is_zero()).map_or(0.05, |a| (past.as_secs_f32() / a.as_secs_f32()).min(0.95));
                    ui.painter().rect_filled(r, 3.0, l.sel);
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * part, r.height())), 3.0, l.acc);
                    ui.add_space(14.0);
                    let t = |d: Duration| format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60);
                    let left = j.about.map(|a| if a > past { t!(", осталось около {time}. В следующий раз откроется сразу", time = t(a - past)) } else { t!(", ещё немного").into() }).unwrap_or_default();
                    ui.label(RichText::new(t!("Прошло {time}{left}", time = t(past), left)).color(l.muted));
                    ui.add_space(16.0);
                    if plain_button(ui, l, "", t!("Отмена"), "Esc").clicked() || esc { j.cancel.store(true, Ordering::Relaxed) }
                });
            }
            Screen::Note(_, note, _) => Self::middle(ui, 150.0, |ui| {
                ui.set_max_width(480.0);
                ui.label(RichText::new(t!("Конфигурация прочитана не полностью")).font(bold(TEXT)));
                ui.add_space(8.0);
                ui.label(RichText::new(&*note).color(l.muted));
                ui.add_space(16.0);
                go = main_button(ui, l, icons::CHECK, t!("Всё равно открыть"), "Enter").clicked() || enter;
                ui.add_space(8.0);
                if plain_button(ui, l, "", t!("Отмена"), "Esc").clicked() || esc { self.said = std::mem::take(note) }
            }),
            _ => {}
        }
        if go { if let Screen::Note(s, _, m) = std::mem::replace(&mut self.screen, Screen::List) { self.choose(*s, Some(m)) } } else if matches!(&self.screen, Screen::Note(_, n, _) if n.is_empty()) { self.screen = Screen::List }
    }
}
fn reveal(p: &Path) -> Result<(), String> { open(if p.is_dir() { p } else { p.parent().unwrap_or(p) }) }
/// Opens a file or a folder with the program the system has for it.
pub fn open(p: &Path) -> Result<(), String> {
    if crate::remote::here() { return crate::remote::files::show(p) }
    let c = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(c).arg(p).spawn().map(|_| ()).map_err(|e| format!("{c}: {e}"))
}
/// The window of the list of bases: its sides are in the golden ratio.
pub const LIST: [f32; 2] = [874.0, 540.0];
pub const LIST_LEAST: [f32; 2] = [560.0, 420.0];
/// The window for work when it does not fill the screen.
pub const PLACE: [f32; 2] = [1280.0, 760.0];
const PLACE_LEAST: [f32; 2] = [720.0, 420.0];
/// What the bars of the system take of the screen, about.
const BARS: f32 = 48.0;

/// A window of this size for this screen: not greater than it, in its middle.
fn middle(screen: Vec2, size: [f32; 2]) -> Rect {
    let size = vec2(size[0].min(screen.x), size[1].min(screen.y - BARS));
    let place = ((screen - size) / 2.0).max(Vec2::ZERO);
    Rect::from_min_size(pos2(place.x, place.y.min((screen.y - BARS - size.y).max(0.0))), size)
}
fn place(ctx: &Context, size: [f32; 2]) {
    let screen = ctx.input(|input| input.viewport().monitor_size).filter(|screen| screen.x > 1.0 && screen.y > 1.0);
    let Some(rect) = screen.map(|screen| middle(screen, size)) else { return ctx.send_viewport_cmd(ViewportCommand::InnerSize(size.into())) };
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(rect.size()));
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(rect.min));
}
/// The designer and the work of a user fill the screen.
pub fn to_work(ctx: &Context, title: &str) {
    ctx.send_viewport_cmd(ViewportCommand::Title(title.into()));
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(PLACE_LEAST.into()));
    place(ctx, PLACE);
    spread(ctx, false);
}
/// Over the whole screen, or over all of it but the bar of the system. Windows keeps the room of its bar in a window that was
/// maximized before it took the whole screen, and a black line stays there: such a window is not maximized. Its shadow takes one
/// row of points above the picture, a white line: a window learns whether it has a shadow when it is told about its frame.
pub fn spread(ctx: &Context, is_whole_screen: bool) {
    let commands = [ViewportCommand::Fullscreen(is_whole_screen), ViewportCommand::Maximized(!is_whole_screen)];
    let in_order: Vec<ViewportCommand> = if is_whole_screen { commands.into_iter().rev().collect() } else { commands.into() };
    in_order.into_iter().for_each(|command| ctx.send_viewport_cmd(command));
    ctx.send_viewport_cmd(ViewportCommand::Decorations(!crate::chrome::own()));
}
/// Back to the list of bases.
pub fn to_list(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Title("Registr".into()));
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(LIST_LEAST.into()));
    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
    ctx.send_viewport_cmd(ViewportCommand::Decorations(!crate::chrome::own()));
    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    place(ctx, LIST);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_stands_in_the_middle() {
        assert_eq!(middle(vec2(1920.0, 1080.0), LIST), Rect::from_min_size(pos2(523.0, 270.0), LIST.into()), "a great screen");
    }
    #[test]
    fn window_is_not_greater_than_the_screen() {
        assert_eq!(middle(vec2(1024.0, 600.0), PLACE), Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 552.0)), "a small screen");
    }
    use eframe::egui::{Event as In, RawInput};
    fn frame(w: &mut Launch, ctx: &Context, events: Vec<In>) { ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(760.0, 540.0))), events, focused: true, ..Default::default() }, |ui| w.draw(ui, &mut Renewal::none())).textures_delta.clear() }
    fn key(w: &mut Launch, ctx: &Context, modifiers: Modifiers, key: Key) { frame(w, ctx, vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); for _ in 0..3 { frame(w, ctx, vec![In::ModifiersChanged(Modifiers::NONE)]) } }
    fn until(w: &mut Launch, ctx: &Context, f: impl Fn(&Launch) -> bool) { let t = Instant::now(); while !f(w) { frame(w, ctx, vec![]); assert!(t.elapsed() < Duration::from_secs(20), "не дождались: {}", w.said); std::thread::sleep(Duration::from_millis(5)) } }
    #[test]
    fn a_base_is_added_and_opened() {
        let dir = std::env::temp_dir().join(format!("registr-launch-{}", std::process::id()));
        let ctx = Context::default();
        let mut w = Launch::new(Bases::read(&dir.join("bases.txt")));
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        assert!(matches!(w.screen, Screen::Edit(_)));
        // nothing is given: the person is told, the form stays
        if let Screen::Edit(e) = &mut w.screen { e.base.path = "/нет/такой".into() }
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert!(matches!(&w.screen, Screen::Edit(e) if e.error.contains("/нет/такой")));
        for p in ["../tests/cfg", "../tests/kinds"] { w.take(Path::new(p)); key(&mut w, &ctx, Modifiers::NONE, Key::Enter) }
        assert_eq!(w.bases.list.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["kinds", "cfg"]);
        assert!(Path::new(&w.bases.list[1].data).ends_with("tests/cfg.db"));
        // the search leaves one, Ctrl+Enter opens the studio
        frame(&mut w, &ctx, vec![In::Text("cf".into())]);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        until(&mut w, &ctx, |w| w.chosen.is_some());
        let (mode, s, data) = w.chosen.take().unwrap();
        assert!(mode == Mode::Studio && s.xml.ends_with("tests/cfg") && data.ends_with("cfg.db"));
        // the last used is the first now, also on the disk
        assert_eq!(Bases::read(&dir.join("bases.txt")).list[0].name, "cfg");
        w.find.clear();
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        until(&mut w, &ctx, |w| w.chosen.is_some());
        assert!(matches!(w.chosen.take(), Some((Mode::Work, s, _)) if s.xml.ends_with("tests/kinds")));
        w.bases.light = true;
        w.screen = Screen::Note(Box::new(Source::find(Path::new("../tests/cfg")).unwrap()), "потеряно".into(), Mode::Work);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(matches!(w.screen, Screen::List) && w.chosen.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
