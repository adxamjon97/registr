//! «Публикация»: how others reach the base. The way on the left, the ready file or command on the right. The mock-up is `docs/nashr.html`.
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, mono, plain_button, sans, text};
use crate::project::Project;
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, Panel as Side, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::publish::{Publication, Service, Through, probe, services};
use registr::service::{Limits, Server};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

type Wake = Arc<dyn Fn() + Send + Sync>;
/// How long answers that are on their way are waited for when the server stops.
const FAREWELL: Duration = Duration::from_secs(5);
const WIDE: f32 = 400.0;

enum News {
    Started(Result<Server, String>),
    Probed { at: String, result: Result<(), String> },
    Picked { is_key: bool, path: String },
    Saved(Result<String, String>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work { Idle, Starts, Asks }
#[derive(Debug, Clone, PartialEq, Eq)]
enum Note { Good(String), Bad(String) }

pub struct Panel {
    publication: Publication,
    port: String,
    services: Vec<(Service, bool)>,
    /// Why the services could not be read.
    fault: String,
    project: Option<Arc<Project>>,
    server: Option<Server>,
    /// The configuration was changed after the server had started.
    is_old: bool,
    work: Work,
    note: Option<Note>,
    news: (Sender<News>, Receiver<News>),
    wake: Wake,
}

fn title(through: Through) -> (&'static str, &'static str) {
    match through {
        Through::Own => (t!("Сам Registr"), t!("Без другого веб-сервера")),
        Through::Caddy => ("Caddy", t!("Сертификат получает сам")),
        Through::Nginx => ("nginx", t!("Чаще всего на Linux")),
        Through::Apache => ("Apache", t!("Для gRPC нужен модуль proxy_http2")),
        Through::Iis => ("IIS", t!("Windows Server с URL Rewrite и ARR")),
        Through::Container => (t!("Контейнер"), t!("Docker или Podman")),
    }
}

/// What a person has to know before this way works.
fn advice(publication: &Publication, has_calls: bool) -> &'static str {
    match publication.through {
        Through::Own if publication.listens().starts_with("127.") => t!("Виден только на этом компьютере. Чтобы заходили другие, впишите имя или адрес этого компьютера"),
        Through::Own if publication.certificate.is_empty() => t!("Без сертификата пароли идут открыто: так можно только в своей сети"),
        Through::Nginx | Through::Apache => t!("Сертификат нужен заранее, его бесплатно выдаёт certbot"),
        Through::Iis if has_calls => t!("Обычный gRPC через IIS не пройдёт, программы вызывают ту же службу по протоколу Connect. Настройка для IIS ещё не проверена"),
        Through::Iis => t!("Настройка для IIS ещё не проверена"),
        Through::Container => t!("Базу в томе registr создаёт первый запуск. Шифрование даёт Caddy или nginx перед контейнером"),
        Through::Own | Through::Caddy => "",
    }
}

impl Panel {
    #[must_use]
    pub fn new(wake: Wake) -> Panel {
        let publication = Publication { address: "localhost".into(), port: 8080, ..Publication::default() };
        Panel { publication, port: "8080".into(), services: vec![], fault: String::new(), project: None, server: None, is_old: false, work: Work::Idle, note: None, news: channel(), wake }
    }

    /// The configuration and the base as they are now. What was unticked stays so.
    pub fn take(&mut self, project: &Arc<Project>, base: &str) {
        self.publication.base = crate::app::hide_password(base);
        if self.project.as_ref().is_some_and(|known| Arc::ptr_eq(known, project)) { return }
        let unticked: Vec<String> = self.services.iter().filter(|(_, is_open)| !is_open).map(|(service, _)| service.root.clone()).collect();
        (self.services, self.fault) = match services(&project.cfg) {
            Ok(all) => (all.into_iter().map(|service| { let is_open = !unticked.contains(&service.root); (service, is_open) }).collect(), String::new()),
            Err(error) => (vec![], error),
        };
        self.publication.configuration = project.source.xml.to_string_lossy().into_owned();
        self.is_old = self.server.is_some();
        self.project = Some(project.clone());
        self.choose();
    }

    /// The address for others, as it stands in the fields.
    #[must_use]
    pub fn outside(&self) -> String { self.publication.outside() }

    fn choose(&mut self) {
        let is_all = self.services.iter().all(|(_, is_open)| *is_open);
        self.publication.only = if is_all { vec![] } else { self.services.iter().filter(|(_, is_open)| *is_open).map(|(service, _)| service.root.clone()).collect() };
    }

    fn hear(&mut self) {
        while let Ok(news) = self.news.1.try_recv() {
            match news {
                News::Started(result) => {
                    self.work = Work::Idle;
                    match result {
                        Ok(server) => { self.is_old = false; self.server = Some(server); 
                            let is_proxy = self.publication.through.is_proxy();
                            self.note = Some(Note::Good(if is_proxy { t!("Registr работает. Положите файл в веб-сервер и проверьте адрес") } else { t!("Работает, пока открыт конфигуратор. Чтобы работало всегда, запустите команду службой") }.into()));
                        }
                        Err(error) => self.note = Some(Note::Bad(error)),
                    }
                }
                News::Probed { at, result } => {
                    self.work = Work::Idle;
                    self.note = Some(match result { Ok(()) => Note::Good(t!("{at}: Registr отвечает", at)), Err(error) => Note::Bad(error) });
                }
                News::Picked { is_key, path } => if is_key { self.publication.key = path } else { self.publication.certificate = path },
                News::Saved(result) => self.note = Some(match result { Ok(path) => Note::Good(t!("Сохранено: {path}", path)), Err(error) => Note::Bad(error) }),
            }
        }
    }

    /// The name and the port are fit for use; else the note says what is wrong.
    fn is_right(&mut self) -> bool {
        self.publication.port = self.port.trim().parse().unwrap_or(0);
        let wrong = self.publication.check().err()
            .or_else(|| self.services.iter().all(|(_, is_open)| !is_open).then(|| t!("Отметьте хотя бы один сервис").into()));
        let is_right = wrong.is_none();
        if let Some(wrong) = wrong { self.note = Some(Note::Bad(wrong)) }
        is_right
    }

    /// The server works inside the designer: a base is shown at once, without a service of the system.
    fn start(&mut self, base: String) {
        let Some(project) = self.project.clone().filter(|_| self.work == Work::Idle) else { return };
        if !self.is_right() { return }
        let publication = self.publication.clone();
        let (send, wake) = (self.news.0.clone(), self.wake.clone());
        (self.work, self.note) = (Work::Starts, None);
        std::thread::spawn(move || {
            let _ = send.send(News::Started(open(&project.source.xml, &base, &publication)));
            wake();
        });
    }

    fn stop(&mut self) {
        let Some(server) = self.server.take() else { return };
        std::thread::spawn(move || server.finish(FAREWELL));
        self.note = None;
    }

    fn ask(&mut self) {
        if self.work != Work::Idle || !self.is_right() { return }
        let Some(root) = self.services.iter().find(|(_, is_open)| *is_open).map(|(service, _)| service.root.clone()) else { return };
        let (at, send, wake) = (self.publication.outside(), self.news.0.clone(), self.wake.clone());
        (self.work, self.note) = (Work::Asks, None);
        std::thread::spawn(move || {
            let _ = send.send(News::Probed { result: probe(&at, &root), at });
            wake();
        });
    }

    fn pick(&self, is_key: bool) {
        let (send, wake) = (self.news.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new().add_filter("PEM", &["pem", "crt", "cer", "key"]).pick_file() else { return };
            let _ = send.send(News::Picked { is_key, path: path.to_string_lossy().into_owned() });
            wake();
        });
    }

    fn save(&mut self) {
        if !self.is_right() { return }
        let place = Path::new(self.publication.through.place()).file_name().map_or("registr.txt".into(), |name| name.to_string_lossy().into_owned());
        let (body, send, wake) = (self.publication.text(), self.news.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let Some(path) = crate::saving::dialog().set_file_name(place).save_file() else { return };
            let _ = send.send(News::Saved(std::fs::write(&path, body).map(|()| path.display().to_string()).map_err(|error| error.to_string())));
            wake();
        });
    }

    pub fn draw(&mut self, ui: &mut Ui, look: &Look, base: &str) {
        self.hear();
        if self.work != Work::Idle { ui.ctx().request_repaint_after(Duration::from_millis(100)) }
        ui.spacing_mut().item_spacing.y = 0.0;
        self.heading(ui, look);
        look::rule(ui, ui.available_rect_before_wrap(), look);
        Side::bottom("publish-foot").exact_size(56.0).show_separator_line(true).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| self.foot(ui, look, base));
        let wide = WIDE.min(ui.available_width() * 0.5);
        Side::left("publish-ways").exact_size(wide).resizable(false).frame(Frame::NONE.inner_margin(Margin { left: 16, right: 4, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            // a working server keeps what it was started with
            ui.add_enabled_ui(self.server.is_none() && self.work != Work::Starts, |ui| { self.ways(ui, look); self.places(ui, look); self.opened(ui, look) });
            ui.add_space(16.0);
        }));
        egui::CentralPanel::default().frame(Frame::NONE.fill(look.side).inner_margin(Margin { left: 16, right: 4, top: 12, bottom: 12 })).show(ui, |ui| self.ready(ui, look));
    }

    fn heading(&self, ui: &mut Ui, look: &Look) {
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 6, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(t!("Публикация")).font(bold(18.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (words, ink) = match &self.server {
                    Some(server) => (t!("Работает: {at}", at = server.origin()), look.acc),
                    None if self.work == Work::Starts => (t!("Запускается…").into(), look.muted),
                    None => (t!("Не опубликована").into(), look.muted),
                };
                ui.label(RichText::new(words).color(ink));
            });
        }));
    }

    fn ways(&mut self, ui: &mut Ui, look: &Look) {
        look::heading(ui, look, t!("Через что"));
        for through in Through::ALL {
            let (name, about) = title(through);
            let is_on = self.publication.through == through;
            let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, is_on, name));
            let fill = if is_on { look.sel } else if pressed.hovered() { look.hover } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(rect, 8.0, fill);
            let ring = pos2(rect.left() + 20.0, rect.center().y);
            ui.painter().circle_stroke(ring, 8.0, Stroke::new(if is_on { 5.0 } else { 1.5 }, if is_on { look.acc } else { look.ctl }));
            text(ui, pos2(rect.left() + 40.0, rect.center().y - 9.0), name, bold(TEXT), look.text, rect.width() - 48.0);
            text(ui, pos2(rect.left() + 40.0, rect.center().y + 9.0), about, sans(SMALL), look.muted, rect.width() - 48.0);
            look::focus(ui, &pressed, look);
            if pressed.clicked() { (self.publication.through, self.note) = (through, None) }
        }
    }

    fn places(&mut self, ui: &mut Ui, look: &Look) {
        let caption = |ui: &mut Ui, words: &str| { ui.add_space(12.0); look::caption(ui, look, words); ui.add_space(4.0) };
        caption(ui, t!("Адрес для людей и программ"));
        field(ui, look, "publish-address", "lavka.example.ru", &mut self.publication.address);
        caption(ui, t!("Порт Registr на этом компьютере"));
        if field(ui, look, "publish-port", "8080", &mut self.port).changed() {
            self.port.retain(|sign| sign.is_ascii_digit());
            self.publication.port = self.port.parse().unwrap_or(0);
        }
        if self.publication.through != Through::Own { return }
        for (is_key, words) in [(false, t!("Сертификат для HTTPS, файл PEM")), (true, t!("Ключ сертификата, если он в другом файле"))] {
            caption(ui, words);
            ui.horizontal(|ui| {
                let path = if is_key { &mut self.publication.key } else { &mut self.publication.certificate };
                let width = ui.available_width() - 40.0;
                ui.allocate_ui(vec2(width, 32.0), |ui| field(ui, look, if is_key { "publish-key" } else { "publish-certificate" }, t!("Не выбран"), path));
                if look::icon_button(ui, look, icons::FOLDER_OPEN, t!("Выбрать файл"), false).clicked() { self.pick(is_key) }
            });
        }
    }

    fn opened(&mut self, ui: &mut Ui, look: &Look) {
        ui.add_space(12.0);
        look::heading(ui, look, t!("Что открыть"));
        if !self.fault.is_empty() { ui.label(RichText::new(&self.fault).color(look.err)); return }
        if self.services.is_empty() { ui.label(RichText::new(t!("В конфигурации нет HTTP-сервисов")).color(look.muted)); return }
        let mut is_changed = false;
        for (service, is_open) in &mut self.services {
            let kinds = if service.has_calls { "HTTP, gRPC" } else { "HTTP" };
            is_changed |= look::check(ui, look, is_open, &service.name, look.text).on_hover_text(format!("{kinds}, /hs/{}", service.root)).changed();
        }
        if is_changed { self.choose() }
    }

    /// The text to take away, and the command that must work beside it.
    fn ready(&mut self, ui: &mut Ui, look: &Look) {
        let publication = &self.publication;
        let has_calls = self.services.iter().any(|(service, is_open)| *is_open && service.has_calls);
        let place = publication.through.place();
        let words = advice(publication, has_calls);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            if !words.is_empty() { ui.label(RichText::new(words).color(look.warn)); ui.add_space(12.0) }
            if publication.through.is_proxy() {
                block(ui, look, t!("Команда Registr на этом компьютере"), &publication.command());
                block(ui, look, place, &publication.text());
            } else { block(ui, look, t!("Команда"), &publication.text()) }
        });
    }

    fn foot(&mut self, ui: &mut Ui, look: &Look, base: &str) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_free = self.work == Work::Idle;
            if self.server.is_some() {
                if plain_button(ui, look, icons::SQUARE, t!("Остановить"), "").clicked() { self.stop() }
            } else if self.publication.through != Through::Container {
                ui.add_enabled_ui(is_free && !self.services.is_empty(), |ui| if main_button(ui, look, icons::PLAY, t!("Опубликовать"), "").clicked() { self.start(base.into()) });
            }
            ui.add_enabled_ui(is_free && !self.services.is_empty(), |ui| if plain_button(ui, look, "", t!("Проверить адрес"), "").clicked() { self.ask() });
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if look::icon_button(ui, look, icons::COPY, t!("Скопировать"), false).clicked() { ui.ctx().copy_text(self.publication.text()); self.note = Some(Note::Good(t!("Скопировано").into())) }
                if look::icon_button(ui, look, icons::FILE_DOWN, t!("Сохранить в файл"), false).clicked() { self.save() }
                let old = t!("Конфигурация изменилась: остановите и опубликуйте снова");
                let shown = match &self.note { _ if self.is_old && self.server.is_some() => Some((old, look.warn)), Some(Note::Good(words)) => Some((words.as_str(), look.muted)), Some(Note::Bad(words)) => Some((words.as_str(), look.err)), None => None };
                if let Some((words, ink)) = shown { ui.add(egui::Label::new(RichText::new(words).color(ink)).truncate()).on_hover_text(words); }
            });
        });
    }
}

fn block(ui: &mut Ui, look: &Look, name: &str, body: &str) {
    look::caption(ui, look, name);
    ui.add_space(4.0);
    Frame::NONE.fill(look.bg).stroke(Stroke::new(1.0, look.line)).corner_radius(8.0).inner_margin(Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(body).font(mono(13.0)).color(look.text)).selectable(true).wrap());
    });
    ui.add_space(16.0);
}

/// Starts the server when the base needs no serious change: such a change is asked about when the program itself starts.
pub(crate) fn open(xml: &Path, base: &str, publication: &Publication) -> Result<Server, String> {
    let is_far = base.contains("://");
    if is_far || Path::new(base).exists() {
        let cfg = registr::meta::load(xml)?;
        let data = if is_far { registr::db::Db::open(base)? } else { registr::db::Db::look(base)? };
        let plan = registr::shape::plan(&data, &cfg)?;
        if registr::shape::changes(&data, &cfg, &plan)?.iter().any(registr::shape::Change::serious) {
            return Err(t!("Конфигурация меняет данные базы. Сначала запустите программу и примите изменения").into())
        }
    }
    let mut limits = Limits { only: publication.only.clone(), ..Limits::default() };
    if publication.through.is_proxy() { limits.proxies = registr::host::Nets::read("127.0.0.1,::1")? }
    if publication.through == Through::Own && !publication.certificate.is_empty() { limits.seal = Some(Arc::new(registr::seal::Seal::read(&publication.certificate, &publication.key)?)) }
    Server::open(xml, base, &publication.listens(), limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Pos2, RawInput, Rect};

    fn panel(base: &str) -> Panel {
        let mut panel = Panel::new(Arc::new(|| {}));
        let source = registr::source::Source::find(Path::new("../examples/savdo")).unwrap();
        panel.take(&Arc::new(Project::load(source).unwrap()), base);
        panel
    }

    #[test]
    fn page_is_drawn_for_every_way() {
        let mut panel = panel("lavka.db");
        let ctx = Context::default();
        crate::look::ready(&ctx, true);
        for through in Through::ALL {
            panel.publication.through = through;
            for _ in 0..3 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 640.0))), ..RawInput::default() };
                let _ = ctx.run_ui(input, |ui| panel.draw(ui, crate::look::of(true), "lavka.db"));
            }
        }
    }

    #[test]
    fn server_starts_answers_and_stops() {
        let folder = std::env::temp_dir().join(format!("registr-publication-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let base = folder.join("lavka.db").to_string_lossy().into_owned();
        let mut panel = panel(&base);
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        panel.port = free.to_string();
        let wait = |panel: &mut Panel| for _ in 0..600 { if panel.work == Work::Idle { return } std::thread::sleep(Duration::from_millis(20)); panel.hear() };
        panel.start(base);
        wait(&mut panel);
        assert!(panel.server.is_some(), "it works: {:?}", panel.note);
        panel.ask();
        wait(&mut panel);
        assert_eq!(panel.note, Some(Note::Good(t!("{at}: Registr отвечает", at = format!("http://localhost:{free}")))), "the address answers");
        panel.stop();
        for (_, is_open) in &mut panel.services { *is_open = false }
        panel.ask();
        assert!(matches!(panel.note, Some(Note::Bad(_))), "nothing is chosen");
        // Windows does not remove files that the server still holds
        let is_free = (0..250).any(|_| std::fs::remove_dir_all(&folder).is_ok() || { std::thread::sleep(Duration::from_millis(40)); false });
        assert!(is_free, "the server let the base go");
    }
}
