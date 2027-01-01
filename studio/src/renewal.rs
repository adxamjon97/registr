//! Quiet updates in the window: a line under the list of bases, what is new, the settings and the way back. The mock-up is `docs/yangilanish.html`.
//! The work itself is in `registr::upgrade`; the net and the disk are asked in a thread of their own.
use crate::card::choice;
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, plain_button, sans, text};
use crate::opening::{row, title};
use eframe::egui::{self, Align, Context, Frame, Key, Label, Layout, Margin, Panel, RichText, ScrollArea, Sense, Ui, ViewportCommand, pos2, vec2};
use registr::upgrade::{self, Moment, Presence, Settings, Switch};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NEWS: &str = include_str!("news.txt");
const CHANGES: &str = "https://github.com/adxamjon97/registr/blob/main/CHANGELOG.md";
/// More news than this nobody reads.
const MOST_NEWS: usize = 7;
/// The start of the program is not disturbed by the net.
const FIRST_LOOK: Duration = Duration::from_secs(20);
const AFTER_FAULT: Duration = Duration::from_secs(3600);
/// Hours of the night, and how long nobody has touched the window, for a restart by itself.
const NIGHT: std::ops::Range<u32> = 2..5;
const QUIET: Duration = Duration::from_secs(30 * 60);

/// What happens after the window is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    /// The program ends; a version that waits takes over.
    #[default]
    End,
    /// It takes over at once and is started.
    Renew,
    /// The version before is started.
    Return,
}

/// Shared with `main`, which goes on when there is no window any more.
#[derive(Default)]
pub struct Farewell { pub after: Cell<After>, pub arguments: RefCell<Vec<OsString>>, /** An address with a password is not put into a command line. */ pub base: RefCell<String> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { News, /** Of the version that waits. */ Coming, Settings }

type Outcome = Result<bool, String>;

pub struct Renewal {
    pub settings: Settings,
    all: PathBuf,
    /// Empty in tests: nothing is looked for.
    own_folder: PathBuf,
    pub farewell: Rc<Farewell>,
    presence: Rc<RefCell<Option<Presence>>>,
    ready: Option<String>,
    fault: Option<(String, String)>,
    previous: Option<(String, i64)>,
    work: Option<Receiver<Outcome>>,
    said: Option<(String, bool)>,
    /// It is not asked earlier than this.
    next: Instant,
    touched: Instant,
    is_confirmed: bool,
}

/// One new thing: its icon and its words.
#[derive(Debug, PartialEq, Eq)]
struct News { icon: &'static str, words: String }

/// News of the versions after `seen` and up to `last` in this language.
fn news(source: &str, seen: &str, last: &str, language: &str) -> Vec<News> {
    use registr::release::order;
    let column = registr::tr::LANGS.iter().position(|known| known.0 == language).unwrap_or(0) + 1;
    let mut is_wanted = false;
    source.lines().filter(|line| !line.starts_with("# ")).filter_map(|line| {
        if let Some(version) = line.strip_prefix("## ") { is_wanted = order(version, seen).is_gt() && order(version, last).is_le(); return None }
        let cells: Vec<&str> = line.split('\t').collect();
        let icon = match *cells.first()? { "search" => icons::SEARCH, "sort" => icons::ARROW_DOWN_WIDE_NARROW, "zap" => icons::ZAP, "archive" => icons::ARCHIVE, "download" => icons::DOWNLOAD, "code" => icons::CODE, "globe" => icons::GLOBE, "mail" => icons::MAIL, "store" => icons::STORE, "receipt" => icons::RECEIPT_TEXT, "briefcase" => icons::BRIEFCASE_BUSINESS, "smartphone" => icons::SMARTPHONE, _ => icons::CHECK };
        (is_wanted && cells.len() > 1).then(|| News { icon, words: (*cells.get(column).unwrap_or(&cells[1])).to_string() })
    }).take(MOST_NEWS).collect()
}

/// `known`: a person has worked with the program before there were updates.
fn first_seen(seen: &str, known: bool) -> String {
    if !seen.is_empty() { return seen.into() }
    if known { "0".into() } else { VERSION.into() }
}

impl Renewal {
    pub fn open(presence: Rc<RefCell<Option<Presence>>>, farewell: Rc<Farewell>, known: bool) -> Renewal {
        let own_folder = std::env::current_exe().ok().and_then(|own| own.parent().map(Into::into)).unwrap_or_default();
        let mut renewal = Renewal::of(Settings::read(&crate::bases::update()), registr::release::versions(), own_folder);
        (renewal.presence, renewal.farewell) = (presence, farewell);
        renewal.settings.seen = first_seen(&renewal.settings.seen, known);
        renewal.learn_fault();
        renewal.ready = upgrade::prepared(&renewal.all, VERSION);
        renewal
    }

    fn of(settings: Settings, all: PathBuf, own_folder: PathBuf) -> Renewal {
        let now = Instant::now();
        Renewal { settings, all, own_folder, farewell: Rc::default(), presence: Rc::default(), ready: None, fault: None, previous: None, work: None, said: None, next: now + FIRST_LOOK, touched: now, is_confirmed: false }
    }

    /// Nothing is known and nothing is asked: for a window in a browser, and for tests.
    pub fn none() -> Renewal {
        let mut settings = Settings::read(&std::env::temp_dir().join("registr-no-such-file"));
        settings.seen = VERSION.into();
        Renewal::of(settings, std::env::temp_dir().join("registr-no-such-folder"), PathBuf::new())
    }

    fn save(&mut self) { if let Err(error) = self.settings.save() { self.said = Some((error, true)) } }

    /// The window stands: this version is good.
    pub fn confirm(&mut self) { if !std::mem::replace(&mut self.is_confirmed, true) { upgrade::confirm(&self.all) } }

    /// A version that has failed is told about and is not taken again by itself.
    fn learn_fault(&mut self) {
        self.fault = upgrade::fault(&self.all);
        let Some((version, _)) = &self.fault else { return };
        if self.settings.skipped != *version { self.settings.skipped.clone_from(version); self.save() }
    }

    /// Once in every frame, whatever the window shows. `is_idle`: nothing would be lost when the program started anew.
    pub fn watch(&mut self, ctx: &Context, is_idle: impl FnOnce() -> bool) {
        if ctx.input(|input| !input.events.is_empty()) { self.touched = Instant::now() }
        if let Some(outcome) = self.work.as_ref().and_then(|work| work.try_recv().ok()) {
            self.work = None;
            // after a fault it is tried again in an hour, not in a day
            if outcome.is_ok() { self.settings.checked = registr::value::now(); self.save() } else { self.next = Instant::now() + AFTER_FAULT }
            self.said = match outcome {
                Ok(true) => { self.ready = upgrade::prepared(&self.all, VERSION); None }
                Ok(false) => Some((t!("Новее этой версии нет").into(), false)),
                Err(error) => { self.learn_fault(); Some((error, true)) }
            };
        }
        if self.work.is_none() && self.ready.is_none() && self.settings.is_due(registr::value::now()) {
            let left = self.next.saturating_duration_since(Instant::now());
            if left.is_zero() { self.look_for(ctx, false) } else { ctx.request_repaint_after(left) }
        }
        if self.ready.is_none() || self.settings.moment != Moment::Night { return }
        ctx.request_repaint_after(Duration::from_secs(600));
        let hour = registr::value::date_text(registr::value::now(), "HH").parse().unwrap_or(12);
        if NIGHT.contains(&hour) && self.touched.elapsed() > QUIET && self.is_alone() && is_idle() { self.leave(ctx, After::Renew) }
    }

    /// A version that was turned back is taken again only when a person asks.
    fn look_for(&mut self, ctx: &Context, is_asked: bool) {
        if self.work.is_some() || self.own_folder.as_os_str().is_empty() { return }
        let (sender, receiver) = channel();
        let (settings, all, own_folder, ctx) = (self.settings.clone(), self.all.clone(), self.own_folder.clone(), ctx.clone());
        let started = std::thread::Builder::new().name("update".into()).spawn(move || {
            let outcome = upgrade::find(&settings, VERSION).and_then(|found| match found {
                Some(manifest) if is_asked || manifest.version != settings.skipped => upgrade::prepare(&settings, &manifest, &own_folder, &all).map(|()| true),
                _ => Ok(false),
            });
            let _ = sender.send(outcome);
            ctx.request_repaint();
        });
        match started { Ok(_) => (self.work, self.said) = (Some(receiver), None), Err(error) => self.said = Some((error.to_string(), true)) }
    }

    fn is_alone(&self) -> bool { self.presence.borrow_mut().as_mut().is_some_and(Presence::is_alone) }

    fn leave(&mut self, ctx: &Context, after: After) {
        if !self.is_alone() { self.said = Some((t!("Сначала закройте другие окна Registr").into(), true)); return }
        self.farewell.after.set(after);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// There is something to tell about this version.
    pub fn has_news(&self) -> bool { self.settings.seen != VERSION && !news(NEWS, &self.settings.seen, VERSION, "").is_empty() }

    pub fn ask_previous(&mut self) { self.previous = upgrade::previous(&self.all) }

    /// The line under the list of bases; a page when one was asked for.
    pub fn line(&mut self, ui: &mut Ui, look: &Look) -> Option<Page> {
        let mut page = None;
        if self.ready.is_none() && self.fault.is_none() { return None }
        Panel::bottom("renewal").exact_size(52.0).frame(Frame::NONE.inner_margin(Margin { left: 24, right: 16, top: 0, bottom: 0 })).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let said = self.said.as_ref().filter(|said| said.1).map(|said| said.0.clone());
            if let Some((version, why)) = self.fault.clone() {
                if look::icon_button(ui, look, icons::X, t!("Скрыть"), false).clicked() { upgrade::forget_fault(&self.all); self.fault = None }
                let report = t!("Registr {VERSION}: версия {version} не открылась ({system}): {why}", VERSION, version, system = registr::release::build(), why);
                if plain_button(ui, look, icons::COPY, t!("Скопировать отчёт"), t!("Для того, кто обслуживает программу")).clicked() { ui.ctx().copy_text(report) }
                left(ui, |ui| { picture(ui, icons::TRIANGLE_ALERT, look.warn); words(ui, look, &t!("{version} не открылась, работает прежняя {VERSION}. Базы не менялись.", version, VERSION)).on_hover_text(why) });
            } else if let Some(version) = self.ready.clone() {
                if plain_button(ui, look, icons::REFRESH_CW, t!("Установить сейчас"), t!("Программа закроется и откроется снова")).clicked() { self.leave(&ui.ctx().clone(), After::Renew) }
                if look::link(ui, look, "", t!("Что нового")).clicked() { page = Some(Page::Coming) }
                let when = if self.settings.moment == Moment::Asked { t!("Готова версия {version}", version) } else { t!("Готова версия {version}, установится при закрытии", version) };
                left(ui, |ui| { picture(ui, icons::DOWNLOAD, look.acc); words(ui, look, said.as_deref().unwrap_or(&when)) });
            }
        }));
        page
    }

    /// Draws a page; `true`: the person has seen it.
    pub fn draw(&mut self, ui: &mut Ui, look: &Look, page: Page) -> bool {
        match page { Page::Settings => self.draw_settings(ui, look), Page::News | Page::Coming => self.draw_news(ui, look, page) }
    }

    fn draw_news(&mut self, ui: &mut Ui, look: &Look, page: Page) -> bool {
        let coming = self.ready.clone().filter(|_| page == Page::Coming);
        let language = registr::tr::code();
        let (heading, list) = match &coming {
            Some(version) => {
                let text = std::fs::read_to_string(upgrade::place(&self.all).join(version).join("NEWS.txt")).unwrap_or_default();
                (t!("Что нового в Registr {version}", version), news(&text, VERSION, version, language))
            }
            None => (t!("Registr обновлён до {VERSION}", VERSION), news(NEWS, &self.settings.seen, VERSION, language)),
        };
        let mut is_seen = ui.input(|input| input.key_pressed(Key::Enter) || input.key_pressed(Key::Escape));
        Panel::bottom("news-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            is_seen |= if coming.is_some() { plain_button(ui, look, icons::ARROW_LEFT, t!("Назад"), "Esc").clicked() } else { main_button(ui, look, icons::CHECK, t!("Продолжить"), "Enter").clicked() };
            left(ui, |ui| if look::link(ui, look, "", t!("Все изменения")).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(CHANGES)) });
        }));
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 32, right: 16, top: 20, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width((ui.available_width() - 16.0).min(640.0));
            ui.label(RichText::new(heading).font(bold(20.0)));
            ui.add_space(16.0);
            if list.is_empty() { ui.label(RichText::new(t!("Список изменений не приложен")).color(look.muted)); }
            for (number, item) in list.iter().enumerate() {
                if number > 0 { look::rule(ui, ui.available_rect_before_wrap(), look) }
                ui.add_space(12.0);
                ui.horizontal_top(|ui| {
                    picture(ui, item.icon, look.acc);
                    ui.add_space(4.0);
                    ui.add(Label::new(RichText::new(&item.words).size(TEXT)).wrap());
                });
                ui.add_space(12.0);
            }
        }));
        if is_seen && coming.is_none() { self.settings.seen = VERSION.into(); self.save() }
        is_seen
    }

    fn draw_settings(&mut self, ui: &mut Ui, look: &Look) -> bool {
        let before = self.settings.clone();
        let mut is_seen = ui.input(|input| input.key_pressed(Key::Escape));
        let mut goes_back = false;
        Panel::bottom("renewal-foot").exact_size(56.0).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            is_seen |= main_button(ui, look, icons::CHECK, t!("Готово"), "Esc").clicked();
            let can_ask = self.work.is_none() && self.settings.has_source();
            if ui.add_enabled_ui(can_ask, |ui| plain_button(ui, look, icons::REFRESH_CW, t!("Проверить сейчас"), "").clicked()).inner { self.look_for(&ui.ctx().clone(), true) }
            let (said, is_bad) = match (&self.work, &self.said, &self.ready) {
                (Some(_), ..) => (t!("Проверяю и скачиваю…").to_string(), false),
                (_, Some(said), _) => said.clone(),
                (_, _, Some(version)) => (t!("Готова версия {version}", version), false),
                _ => Default::default(),
            };
            left(ui, |ui| ui.add(Label::new(RichText::new(&said).size(SMALL).color(if is_bad { look.err } else { look.muted })).truncate()).on_hover_text(&said));
        }));
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 24, right: 4, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 20.0);
            ui.label(RichText::new(t!("Обновление программы")).font(bold(20.0)));
            let checked = if self.settings.checked == 0 { t!("новые версии ещё не искали").to_string() } else { t!("искали новую {day}", day = crate::launch::when(self.settings.checked)) };
            row(ui, look, &t!("Сейчас {VERSION}", VERSION), &checked, |_| {});
            row(ui, look, t!("Скачивать новые версии"), t!("Работе это не мешает"), |ui| { look::switch(ui, look, &mut self.settings.is_automatic, "", ""); });
            row(ui, look, t!("Когда устанавливать"), moment_about(self.settings.moment), |ui| {
                let now = Moment::ALL.iter().position(|moment| *moment == self.settings.moment).unwrap_or(0);
                if let Some(number) = choice(ui, look, &[t!("При закрытии"), t!("Ночью"), t!("По кнопке")], now) { self.settings.moment = Moment::ALL[number] }
            });
            row(ui, look, t!("Копия базы"), t!("Когда новая версия открывает базу в файле первый раз; хранятся три последние"), |ui| { ui.label(RichText::new(t!("Всегда")).color(look.muted)); picture(ui, icons::CHECK, look.acc); });
            if let Some((version, until)) = self.previous.clone() {
                row(ui, look, t!("Прежняя версия"), &t!("{version}, работала до {day}", version, day = look::day(until)), |ui| goes_back = plain_button(ui, look, icons::UNDO_2, t!("Вернуться"), t!("Программа закроется и откроется снова")).clicked());
            }
            title(ui, look, t!("Откуда"));
            row(ui, look, t!("Адрес или папка"), t!("https://… или общая папка вашей компании"), |ui| { field(ui, look, "renewal-address", "https://", &mut self.settings.address); });
            row(ui, look, t!("Открытый ключ"), t!("Версии с другой подписью не ставятся"), |ui| { field(ui, look, "renewal-key", t!("44 знака"), &mut self.settings.key); });
            ui.add_space(12.0);
        }));
        if self.settings != before { self.save() }
        if goes_back && self.is_alone() {
            match upgrade::go_back(&self.all) { Ok(()) => { self.settings.skipped = VERSION.into(); self.save(); self.leave(&ui.ctx().clone(), After::Return) } Err(error) => self.said = Some((error, true)) }
        } else if goes_back { self.said = Some((t!("Сначала закройте другие окна Registr").into(), true)) }
        is_seen
    }
}

fn moment_about(moment: Moment) -> &'static str {
    match moment {
        Moment::Closing => t!("Когда закрыто последнее окно"),
        Moment::Night => t!("С 2 до 5 часов, если окно открыто и ничего не вводят; иначе при закрытии"),
        Moment::Asked => t!("Только кнопкой под списком баз"),
    }
}

fn left<Answer>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> Answer) { ui.with_layout(Layout::left_to_right(Align::Center), content); }

fn picture(ui: &mut Ui, icon: &str, ink: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    look::icon(ui, rect.center(), icon, 18.0, ink);
}

fn words(ui: &mut Ui, look: &Look, line: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    text(ui, pos2(rect.left() + 4.0, rect.center().y), line, sans(TEXT), look.text, rect.width() - 8.0);
    look::named(response, egui::Role::Label, line)
}

/// The window is gone: a version that waits takes over, and the program is started anew when that was asked for.
pub fn finish(presence: Option<Presence>, farewell: &Farewell) {
    let all = registr::release::versions();
    let after = farewell.after.get();
    let settings = Settings::read(&crate::bases::update());
    if let (true, Some(presence)) = (after == After::Renew || after == After::End && settings.moment != Moment::Asked, presence) {
        let own_folder = std::env::current_exe().ok().and_then(|own| own.parent().map(PathBuf::from)).unwrap_or_default();
        if let Switch::Bad(error) = upgrade::switch(&all, VERSION, &own_folder, presence) { eprintln!("{error}") }
    }
    if after == After::End { return }
    let base = farewell.base.borrow();
    // SAFETY: the window has ended and the threads that are left do not read the environment
    if !base.is_empty() { unsafe { std::env::set_var(crate::app::BASE, &*base) } }
    upgrade::start_again(&all, VERSION, &farewell.arguments.borrow());
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "# about\n## 0.4.0\nzap\tБыстрее\tTezroq\tFaster\n## 0.3.2\nsearch\tПоиск\tQidiruv\tSearch\n## 0.3.1\nzap\tСтарое\tEski\tOld\n";

    fn told(seen: &str, last: &str, language: &str) -> Vec<String> { news(SOURCE, seen, last, language).into_iter().map(|item| item.words).collect() }

    #[test]
    fn news_are_those_after_the_version_seen() {
        assert_eq!(told("0.3.1", "0.3.2", "uz"), ["Qidiruv"], "one version");
        assert_eq!(told("0.3.1", "0.4.0", "en"), ["Faster", "Search"], "a version was left out");
        assert!(told("0.4.0", "0.4.0", "ru").is_empty(), "nothing new");
    }

    #[test]
    fn every_news_is_told_in_every_language() {
        NEWS.lines().filter(|line| !line.starts_with('#')).for_each(|line| assert_eq!(line.split('\t').filter(|cell| !cell.trim().is_empty()).count(), registr::tr::LANGS.len() + 1, "{line}"));
    }

    #[test]
    fn a_new_person_is_not_told_what_has_changed() {
        assert_eq!(first_seen("", false), VERSION, "the first start");
        assert_eq!(first_seen("", true), "0", "bases are there already");
        assert_eq!(first_seen("0.3.1", true), "0.3.1", "what was seen is kept");
    }
}
