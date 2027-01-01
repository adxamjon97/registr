//! «Сборка для телефона»: the address of the server as a QR code for the common program, or an Android program of one's own.
//! The mock-up is `docs/telefon.html`, its last window.
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, plain_button, sans, text};
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, Panel as Side, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use registr::apk::{App, Owner};
use registr::barcode::{Level, qr};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

type Wake = Arc<dyn Fn() + Send + Sync>;
const PORT: u16 = 8088;
const WIDE: f32 = 360.0;
const CODE: f32 = 214.0;
/// The common program lies beside Registr Studio, or where packages of Linux and macOS keep what is not a program.
const COMMON: [&str; 3] = ["registr-android.apk", "../share/registr/registr-android.apk", "../Resources/registr-android.apk"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind { Common, Own }
enum News { Serves(Result<(), String>), Picture(PathBuf, Result<Vec<u8>, String>), Made(Result<PathBuf, String>), Installed(Result<(), String>), Nothing }
#[derive(Debug, Clone, PartialEq, Eq)]
enum Note { Good(String), Bad(String) }

/// The server of windows as a process beside the designer; it ends with the page.
struct Serving(Child);
impl Drop for Serving {
    fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); }
}

pub struct Panel {
    kind: Kind,
    app: App,
    picture: String,
    root: PathBuf,
    configuration: PathBuf,
    /// Keys of programs and what was written for each configuration.
    folder: PathBuf,
    serving: Option<Serving>,
    made: Option<PathBuf>,
    is_busy: bool,
    note: Option<Note>,
    news: (Sender<News>, Receiver<News>),
    wake: Wake,
}

/// The address of this computer in its net. Nothing is sent: a datagram socket only chooses the way.
fn own_address() -> String {
    let found = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|socket| { socket.connect("192.0.2.1:9")?; socket.local_addr() });
    found.map_or_else(|_| "127.0.0.1".into(), |at| at.ip().to_string())
}
/// Where the server listens for such an address: behind HTTPS there is a web server on this computer.
fn listens(server: &str) -> String {
    match server.strip_prefix("http://") {
        Some(host) => { let port = host.rsplit_once(':').and_then(|(_, port)| port.parse().ok()).unwrap_or(80); format!("0.0.0.0:{port}") }
        None => format!("127.0.0.1:{PORT}"),
    }
}
/// `Anvar Savdo` is `anvar-savdo.apk`.
fn file_name(app: &App) -> String {
    let last = app.package.rsplit('.').next().unwrap_or_default();
    format!("{last}.apk")
}
fn common() -> Result<Vec<u8>, String> {
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    let folder = own.parent().unwrap_or(Path::new("."));
    let chosen = std::env::var_os("REGISTR_ANDROID").map(PathBuf::from);
    let file = chosen.or_else(|| COMMON.iter().map(|name| folder.join(name)).find(|file| file.exists())).unwrap_or_else(|| folder.join(COMMON[0]));
    std::fs::read(&file).map_err(|_| t!("Нет файла {file}: он входит в пакет Registr", file = file.display()))
}
fn make(app: &App, folder: &Path, to: &Path) -> Result<PathBuf, String> {
    let owner = Owner::of_file(&folder.join(format!("{}.pem", app.package)), &app.name)?;
    std::fs::write(to, app.make(&common()?, &owner)?).map_err(|error| format!("{}: {error}", to.display()))?;
    Ok(to.into())
}
fn install(file: &Path) -> Result<(), String> {
    let answer = Command::new("adb").args(["install", "-r"]).arg(file).stdin(Stdio::null()).output()
        .map_err(|_| t!("Нет программы adb. Скопируйте файл на телефон и откройте его там").to_string())?;
    if answer.status.success() { return Ok(()) }
    let said = [answer.stderr, answer.stdout].concat();
    let said = String::from_utf8_lossy(&said).lines().rfind(|line| !line.trim().is_empty()).unwrap_or_default().to_string();
    Err(t!("Телефон не принял приложение: {said}", said))
}

impl Panel {
    #[must_use]
    pub fn new(wake: Wake) -> Panel { Panel::at(crate::bases::crash().with_file_name("android"), wake) }
    fn at(folder: PathBuf, wake: Wake) -> Panel {
        Panel { kind: Kind::Common, app: App::default(), picture: String::new(), root: PathBuf::new(), configuration: PathBuf::new(), folder, serving: None, made: None, is_busy: false, note: None, news: channel(), wake }
    }

    /// The configuration that is open; what was written for it the last time comes back.
    pub fn take(&mut self, root: &Path, configuration: &Path, name: &str) {
        self.configuration = configuration.into();
        if self.root == root { return }
        (self.root, self.serving, self.made, self.note) = (root.into(), None, None, None);
        let kept = std::fs::read_to_string(self.file()).unwrap_or_default();
        let key = self.key();
        let mut parts = kept.lines().find_map(|line| line.strip_prefix(&key)?.strip_prefix('\t')).unwrap_or_default().split('\t').map(String::from);
        let mut next = |other: &str| parts.next().filter(|part| !part.is_empty()).unwrap_or_else(|| other.into());
        self.app = App { name: next(name), package: next(""), server: next(&format!("http://{}:{PORT}", own_address())), picture: vec![] };
        self.picture = next("");
        if !self.picture.is_empty() { match std::fs::read(&self.picture) { Ok(bytes) => self.app.picture = bytes, Err(_) => self.picture.clear() } }
    }
    fn file(&self) -> PathBuf { self.folder.join("apps.txt") }
    fn key(&self) -> String { self.root.to_string_lossy().replace(['\t', '\n', '\r'], " ") }
    fn keep(&self) {
        let key = self.key();
        let line = [&key, &self.app.name, &self.app.package, &self.app.server, &self.picture].map(|part| part.replace(['\t', '\n', '\r'], " ")).join("\t");
        let old = std::fs::read_to_string(self.file()).unwrap_or_default();
        let rest = old.lines().filter(|line| line.split('\t').next() != Some(&key)).take(100).map(|line| format!("{line}\n"));
        let _ = crate::bases::keep(&self.file(), &std::iter::once(format!("{line}\n")).chain(rest).collect::<String>());
    }

    fn work(&mut self, job: impl FnOnce() -> News + Send + 'static) {
        let (send, wake) = (self.news.0.clone(), self.wake.clone());
        (self.is_busy, self.note) = (true, None);
        std::thread::spawn(move || { let _ = send.send(job()); wake() });
    }
    fn hear(&mut self) {
        while let Ok(news) = self.news.1.try_recv() {
            self.is_busy = false;
            match news {
                News::Serves(Ok(())) => self.note = Some(Note::Good(t!("Сервер работает, пока открыт конфигуратор").into())),
                News::Serves(Err(error)) => { self.serving = None; self.note = Some(Note::Bad(error)) }
                News::Picture(path, Ok(bytes)) => (self.picture, self.app.picture) = (path.to_string_lossy().into_owned(), bytes),
                News::Made(Ok(path)) => { self.note = Some(Note::Good(t!("Готово: {path}", path = path.display()))); self.made = Some(path) }
                News::Installed(Ok(())) => self.note = Some(Note::Good(t!("Приложение установлено на телефон").into())),
                News::Picture(_, Err(error)) | News::Made(Err(error)) | News::Installed(Err(error)) => self.note = Some(Note::Bad(error)),
                News::Nothing => {}
            }
        }
    }

    fn start(&mut self, base: &str) {
        self.keep();
        let begun = std::env::current_exe().and_then(|own| {
            Command::new(own).arg("--serve").arg(&self.configuration).arg(base).arg(listens(&self.app.server)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        });
        let mut child = match begun { Ok(child) => child, Err(error) => { self.note = Some(Note::Bad(error.to_string())); return } };
        let (said, fault) = (child.stdout.take(), child.stderr.take());
        self.serving = Some(Serving(child));
        let at = listens(&self.app.server);
        self.work(move || {
            let mut line = String::new();
            if said.is_some_and(|said| BufReader::new(said).read_line(&mut line).is_ok_and(|size| size > 0)) {
                // nobody reads what it says later, and a full pipe would stop it
                if let Some(mut fault) = fault { std::thread::spawn(move || std::io::copy(&mut fault, &mut std::io::sink())); }
                return News::Serves(Ok(()))
            }
            let mut text = String::new();
            let _ = fault.map(|mut fault| fault.read_to_string(&mut text));
            // Linux, macOS, Windows
            let is_taken = ["(os error 98)", "(os error 48)", "(os error 10048)"].iter().any(|code| text.contains(code));
            News::Serves(Err(if is_taken { t!("{at} занят другой программой. Измените порт в адресе", at) } else { text.trim().trim_start_matches("registr-studio: ").into() }))
        });
    }
    fn build(&mut self) {
        if let Err(error) = self.app.check() { self.note = Some(Note::Bad(error)); return }
        self.keep();
        let (app, folder) = (self.app.clone(), self.folder.clone());
        self.work(move || match crate::saving::dialog().set_file_name(file_name(&app)).add_filter("APK", &["apk"]).save_file() {
            Some(to) => News::Made(make(&app, &folder, &to)),
            None => News::Nothing,
        });
    }
    fn pick(&mut self) {
        self.work(|| match crate::saving::opening().add_filter("PNG", &["png"]).pick_file() {
            Some(path) => { let bytes = std::fs::read(&path).map_err(|error| error.to_string()); News::Picture(path, bytes) }
            None => News::Nothing,
        });
    }

    pub fn draw(&mut self, ui: &mut Ui, look: &Look, base: &str) {
        self.hear();
        ui.spacing_mut().item_spacing.y = 0.0;
        Frame::NONE.inner_margin(Margin::symmetric(16, 6)).show(ui, |ui| ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(t!("Сборка для телефона")).font(bold(18.0)));
        }));
        look::rule(ui, ui.available_rect_before_wrap(), look);
        Side::bottom("pocket-foot").exact_size(56.0).show_separator_line(true).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| self.foot(ui, look, base));
        let wide = WIDE.min(ui.available_width() * 0.4);
        Side::left("pocket-kinds").exact_size(wide).resizable(false).frame(Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.kinds(ui, look)));
        egui::CentralPanel::default().frame(Frame::NONE.inner_margin(Margin { left: 20, right: 16, top: 16, bottom: 12 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width().min(680.0));
            ui.add_enabled_ui(!self.is_busy, |ui| match self.kind { Kind::Common => self.common(ui, look), Kind::Own => self.own(ui, look) });
        }));
    }
    fn kinds(&mut self, ui: &mut Ui, look: &Look) {
        for (kind, icon, name, about) in [
            (Kind::Common, icons::QR_CODE, t!("Общее приложение"), t!("Одно приложение Registr. Конфигурацию берёт с сервера, пересобирать не нужно.")),
            (Kind::Own, icons::HAMMER, t!("Своё приложение"), t!("Отдельный APK со своим названием и значком.")),
        ] {
            let is_on = self.kind == kind;
            let words = ui.painter().layout(about.into(), sans(SMALL), look.muted, (ui.available_width() - 60.0).max(80.0));
            let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), words.size().y + 44.0), Sense::click());
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, is_on, name));
            let fill = if is_on { look.sel } else if pressed.hovered() { look.hover } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(rect, 8.0, fill);
            look::icon(ui, pos2(rect.left() + 24.0, rect.center().y), icon, 20.0, if is_on { look.acc } else { look.muted });
            text(ui, pos2(rect.left() + 48.0, rect.top() + 20.0), name, bold(TEXT), look.text, rect.width() - 60.0);
            ui.painter().galley(pos2(rect.left() + 48.0, rect.top() + 32.0), words, look.muted);
            look::focus(ui, &pressed, look);
            if pressed.clicked() { (self.kind, self.note) = (kind, None) }
            ui.add_space(8.0);
        }
        ui.add_space(8.0);
        ui.label(RichText::new(t!("На iPhone откройте этот же адрес в Safari и добавьте его на экран «Домой».")).size(SMALL).color(look.muted));
    }

    fn address(&mut self, ui: &mut Ui, look: &Look) {
        look::caption(ui, look, t!("Адрес сервера"));
        ui.add_space(4.0);
        ui.add_enabled_ui(self.serving.is_none(), |ui| field(ui, look, "pocket-server", "https://app.example.ru", &mut self.app.server));
    }
    fn common(&mut self, ui: &mut Ui, look: &Look) {
        self.address(ui, look);
        ui.add_space(16.0);
        let server = self.app.server.trim().to_string();
        let Ok(grid) = qr(&server, Level::M) else { return };
        ui.horizontal_top(|ui| {
            let (rect, shown) = ui.allocate_exact_size(vec2(CODE, CODE), Sense::hover());
            look::named(shown, egui::Role::Image, t!("QR-код адреса"));
            // a code is read only when it is black on white, and the white edge belongs to it
            ui.painter().rect_filled(rect, 10.0, Color32::WHITE);
            let inner = rect.shrink(16.0);
            let size = inner.width() / grid.side as f32;
            for (number, _) in grid.on.iter().enumerate().filter(|(_, is_black)| **is_black) {
                let at = inner.min + vec2((number % grid.side) as f32, (number / grid.side) as f32) * size;
                ui.painter().rect_filled(Rect::from_min_size(at, vec2(size + 0.3, size + 0.3)), 0.0, Color32::BLACK);
            }
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(t!("Отсканируйте телефоном")).font(bold(TEXT)));
                ui.add_space(6.0);
                ui.label(RichText::new(t!("В приложении Registr или обычной камерой: окно откроется и в браузере. В коде только адрес, пароля в нём нет.")).color(look.muted));
                if server.starts_with("http://") {
                    ui.add_space(12.0);
                    ui.label(RichText::new(t!("Без HTTPS пароли идут открыто: так можно только в своей сети")).color(look.warn));
                }
            });
        });
    }
    fn own(&mut self, ui: &mut Ui, look: &Look) {
        ui.columns_const(|[left, right]| {
            look::caption(left, look, t!("Название приложения"));
            left.add_space(4.0);
            field(left, look, "pocket-name", "", &mut self.app.name);
            look::caption(right, look, t!("Имя пакета"));
            right.add_space(4.0);
            field(right, look, "pocket-package", "ru.example.sklad", &mut self.app.package);
        });
        ui.add_space(12.0);
        self.address(ui, look);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let name = Path::new(&self.picture).file_name().map_or_else(|| t!("Значок Registr").into(), |name| name.to_string_lossy().into_owned());
            line(ui, look, icons::IMAGE, &name);
            if plain_button(ui, look, icons::FOLDER_OPEN, t!("Выбрать PNG"), "").clicked() { self.pick() }
        });
        line(ui, look, icons::SERVER, t!("База на сервере, телефону нужен интернет"));
        line(ui, look, icons::KEY, &t!("Ключ подписи остаётся здесь: {folder}. Сохраните копию, без него приложение не обновить", folder = self.folder.display()));
        line(ui, look, icons::SCAN_LINE, t!("Разрешения: камера, интернет"));
    }

    fn foot(&mut self, ui: &mut Ui, look: &Look, base: &str) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(!self.is_busy, |ui| match self.kind {
                Kind::Common if self.serving.is_some() => if plain_button(ui, look, icons::SQUARE, t!("Остановить"), "").clicked() { (self.serving, self.note) = (None, None) },
                Kind::Common => if main_button(ui, look, icons::PLAY, t!("Запустить сервер"), "").clicked() {
                    if base.is_empty() { self.note = Some(Note::Bad(t!("Сначала выберите базу").into())) } else { self.start(base) }
                },
                Kind::Own => if main_button(ui, look, icons::HAMMER, t!("Собрать APK"), "").clicked() { self.build() },
            });
            if let (Kind::Own, Some(made)) = (self.kind, self.made.clone()) {
                ui.add_enabled_ui(!self.is_busy, |ui| if plain_button(ui, look, icons::SMARTPHONE, t!("Установить на подключённый телефон"), "").clicked() { self.work(move || News::Installed(install(&made))) });
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (words, ink) = match &self.note { Some(Note::Good(words)) => (words.as_str(), look.muted), Some(Note::Bad(words)) => (words.as_str(), look.err), None => return };
                ui.add(egui::Label::new(RichText::new(words).color(ink)).truncate()).on_hover_text(words);
            });
        });
    }
}
fn line(ui: &mut Ui, look: &Look, icon: &str, words: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        look::icon(ui, rect.center(), icon, 18.0, look.muted);
        ui.add(egui::Label::new(words).wrap());
    });
}

#[cfg(test)]
#[path = "pocket_tests.rs"]
mod tests;
