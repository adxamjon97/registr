//! «HTTP-сервисы»: all methods of all addresses in one table, asked of a server that works here. The mock-up is `docs/http-jadval.html`.
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, mono, plain_button, sans, text};
use crate::project::Project;
use eframe::egui::{self, Align, Color32, Frame, Key, Layout, Margin, Panel as Side, Rect, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::openapi::{self, Asker, Brings, Call, Place, Reply, Row, Said};
use registr::publish::{Publication, Through};
use registr::service::Server;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

type Wake = Arc<dyn Fn() + Send + Sync>;
/// How often files of the services are looked at: a module may be saved in another page or program.
const WATCH: Duration = Duration::from_secs(1);
const WIDE: f32 = 400.0;
const HIGH: f32 = 40.0;
/// More of an answer is not drawn.
const SHOWN: usize = 20_000;
/// The method and the codes have a width of their own; the address, the function, the parameters and the check share the rest.
const FIXED: [f32; 6] = [76.0, 0.0, 0.0, 0.0, 76.0, 0.0];
const SHARES: [f32; 6] = [0.0, 0.31, 0.27, 0.16, 0.0, 0.26];
/// A narrower table goes without the parameters: they stand beside it for the chosen row.
const NARROW: f32 = 700.0;

/// What the page asks the designer to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    /// The function stands at the line; 0: only the module.
    Open { service: String, line: usize },
    Make { service: String, handler: String },
}
enum News {
    Started(Result<Server, String>),
    Said { row: usize, said: Said, shape: Option<registr::jwt::J> },
    Checked,
    Called(Result<Reply, String>),
    Saved(Result<String, String>),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Work { Idle, Checks, Calls }

pub struct Panel {
    rows: Vec<Row>,
    /// Names of roles that may call a row.
    roles: Vec<Vec<String>>,
    /// Why the services could not be read.
    fault: String,
    said: BTreeMap<usize, Said>,
    learned: BTreeMap<usize, registr::jwt::J>,
    chosen: usize,
    find: String,
    call: Call,
    reply: Option<Result<Reply, String>>,
    /// The base has users: the server asks for a name.
    is_closed: bool,
    name: String,
    password: String,
    note: Option<Result<String, String>>,
    project: Option<Arc<Project>>,
    base: String,
    server: Option<Arc<Server>>,
    /// The number of the reading: answers to an older one are thrown away.
    turn: usize,
    stamp: Vec<Option<SystemTime>>,
    looked: Instant,
    work: Work,
    news: (Sender<(usize, News)>, Receiver<(usize, News)>),
    wake: Wake,
}

impl Panel {
    #[must_use]
    pub fn new(wake: Wake) -> Panel {
        Panel {
            rows: vec![], roles: vec![], fault: String::new(), said: BTreeMap::new(), learned: BTreeMap::new(), chosen: 0, find: String::new(), call: Call::default(), reply: None,
            is_closed: false, name: String::new(), password: String::new(), note: None, project: None, base: String::new(), server: None, turn: 0, stamp: vec![], looked: Instant::now(), work: Work::Idle, news: channel(), wake,
        }
    }

    /// The configuration and the base as they are now.
    pub fn take(&mut self, project: &Arc<Project>, base: &str) {
        let is_same = self.base == base && self.project.as_ref().is_some_and(|known| Arc::ptr_eq(known, project));
        if is_same && self.looked.elapsed() < WATCH { return }
        self.looked = Instant::now();
        let stamp = stamp(project);
        if is_same && self.stamp == stamp { return }
        if self.base != base { (self.is_closed, self.password) = (false, String::new()) }
        (self.project, self.base, self.stamp) = (Some(project.clone()), base.into(), stamp);
        self.read();
    }

    fn read(&mut self) {
        let Some(project) = &self.project else { return };
        let known = self.rows.get(self.chosen).map(key);
        (self.rows, self.fault) = openapi::rows(&project.cfg).map_or_else(|error| (vec![], error), |rows| (rows, String::new()));
        self.roles = self.rows.iter().map(|row| openapi::roles(&project.cfg.root, row)).collect();
        // sessions of the server have read the old modules
        self.server = None;
        self.turn += 1;
        (self.said, self.learned, self.work) = (BTreeMap::new(), BTreeMap::new(), Work::Idle);
        let at = known.as_ref().and_then(|known| self.rows.iter().position(|row| key(row) == *known));
        if at.is_none() || self.call.values.len() != at.map_or(0, |at| self.rows[at].params.len()) { self.choose(at.unwrap_or(0)) } else { self.chosen = at.unwrap_or(0) }
    }

    fn choose(&mut self, row: usize) {
        self.chosen = row;
        self.call = Call { values: vec![String::new(); self.rows.get(row).map_or(0, |row| row.params.len())], body: String::new() };
        self.reply = None;
    }

    fn hear(&mut self) {
        while let Ok((turn, news)) = self.news.1.try_recv() {
            if turn != self.turn && !matches!(news, News::Saved(_)) { continue }
            match news {
                News::Started(Ok(server)) => self.server = Some(Arc::new(server)),
                News::Started(Err(error)) => (self.note, self.work) = (Some(Err(error)), Work::Idle),
                News::Said { row, said, shape } => {
                    if said == Said::Bad(openapi::denied().into()) { self.ask_name(); continue }
                    self.said.insert(row, said);
                    if let Some(shape) = shape { self.learned.insert(row, shape); }
                }
                News::Checked => {
                    self.work = Work::Idle;
                    let bad = (0..self.rows.len()).filter(|at| self.is_bad(*at)).count();
                    if !self.said.is_empty() { self.note = Some(if bad == 0 { Ok(t!("Проверено, ошибок нет").into()) } else { Err(t!("С ошибкой: {count}", count = bad)) }) }
                }
                News::Called(result) => {
                    self.work = Work::Idle;
                    if result.as_ref().is_ok_and(|reply| reply.code == 401) { self.ask_name() } else { self.reply = Some(result.map(|reply| Reply { text: laid_out(&reply.text), ..reply })) }
                }
                News::Saved(result) => self.note = Some(result.map(|path| t!("Сохранено: {path}", path))),
            }
        }
    }

    fn ask_name(&mut self) {
        let words = if self.is_closed && !self.name.is_empty() { openapi::denied() } else { t!("В базе есть пользователи: впишите имя и пароль") };
        (self.is_closed, self.note) = (true, Some(Err(words.into())));
    }

    /// Runs `ask` in a thread of its own against a server on this computer only; the server starts with the first question.
    fn with_server(&mut self, work: Work, ask: impl FnOnce(&Asker, &dyn Fn(News)) + Send + 'static) {
        let Some(project) = self.project.clone().filter(|_| self.work == Work::Idle) else { return };
        if self.base.is_empty() { self.note = Some(Err(t!("Сначала выберите базу").into())); return }
        (self.work, self.note) = (work, None);
        let (turn, send, wake) = (self.turn, self.news.0.clone(), self.wake.clone());
        let (base, name, password, server) = (self.base.clone(), self.name.clone(), self.password.clone(), self.server.clone());
        std::thread::spawn(move || {
            let tell = |news: News| { let _ = send.send((turn, news)); wake() };
            let origin = match server {
                Some(server) => server.origin(),
                None => {
                    let own = Publication { through: Through::Own, address: "localhost".into(), port: 0, ..Publication::default() };
                    let started = crate::publication::open(&project.source.xml, &base, &own);
                    let origin = started.as_ref().map(Server::origin).unwrap_or_default();
                    let is_started = started.is_ok();
                    tell(News::Started(started));
                    if !is_started { return }
                    origin
                }
            };
            match Asker::new(&origin, &name, &password, vec![]) { Ok(asker) => ask(&asker, &tell), Err(error) => tell(News::Started(Err(error))) }
        });
    }

    fn check(&mut self) {
        let rows = self.rows.clone();
        (self.said, self.learned) = (BTreeMap::new(), BTreeMap::new());
        self.with_server(Work::Checks, move |asker, tell| {
            for (at, row) in rows.iter().enumerate().filter(|(_, row)| row.wrong.is_empty()) {
                let (said, shape) = openapi::one(&rows, row, asker).unwrap_or_else(|error| (Said::Bad(error), None));
                let is_denied = said == Said::Bad(openapi::denied().into());
                tell(News::Said { row: at, said, shape });
                // a wrong password is not tried again and again
                if is_denied { break }
            }
            tell(News::Checked);
        });
    }

    fn ask(&mut self) {
        let Some(row) = self.rows.get(self.chosen).cloned() else { return };
        let call = self.call.clone();
        self.reply = None;
        self.with_server(Work::Calls, move |asker, tell| tell(News::Called(openapi::call(&row, asker, &call))));
    }

    fn save(&mut self, server: &str) {
        let Some(project) = &self.project else { return };
        let body = match openapi::document(&project.cfg, &self.rows, server, &self.learned) { Ok(document) => document.text(), Err(error) => { self.note = Some(Err(error)); return } };
        let (turn, send, wake) = (self.turn, self.news.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let Some(path) = crate::saving::dialog().set_file_name("openapi.json").add_filter("OpenAPI", &["json"]).save_file() else { return };
            let _ = send.send((turn, News::Saved(std::fs::write(&path, body).map(|()| path.display().to_string()).map_err(|error| error.to_string()))));
            wake();
        });
    }

    /// `server`: the address others reach the base by, for the description.
    pub fn draw(&mut self, ui: &mut Ui, look: &Look, server: &str) -> Option<Out> {
        self.hear();
        ui.ctx().request_repaint_after(if self.work == Work::Idle { WATCH } else { Duration::from_millis(100) });
        ui.spacing_mut().item_spacing.y = 0.0;
        self.heading(ui, look, server);
        look::rule(ui, ui.available_rect_before_wrap(), look);
        if !self.fault.is_empty() || self.rows.is_empty() {
            let (words, ink) = if self.fault.is_empty() { (t!("В конфигурации нет HTTP-сервисов"), look.muted) } else { (self.fault.as_str(), look.err) };
            ui.centered_and_justified(|ui| ui.label(RichText::new(words).color(ink)));
            return None
        }
        Side::bottom("endpoints-foot").exact_size(40.0).show_separator_line(true).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 0))).show(ui, |ui| self.foot(ui, look));
        let mut out = None;
        let wide = WIDE.min(ui.available_width() * 0.36);
        Side::right("endpoints-one").exact_size(wide).resizable(false).frame(Frame::NONE.fill(look.side).inner_margin(Margin { left: 16, right: 4, top: 12, bottom: 12 })).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            out = self.one(ui, look);
        }));
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| self.table(ui, look));
        out
    }

    fn heading(&mut self, ui: &mut Ui, look: &Look, server: &str) {
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 6, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(t!("HTTP-сервисы")).font(bold(18.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let is_free = self.work == Work::Idle && !self.rows.is_empty();
                ui.add_enabled_ui(is_free, |ui| if main_button(ui, look, icons::PLAY, if self.work == Work::Checks { t!("Проверяется…") } else { t!("Проверить все") }, "").clicked() { self.check() });
                ui.add_enabled_ui(!self.rows.is_empty(), |ui| if plain_button(ui, look, icons::FILE_DOWN, t!("Сохранить OpenAPI"), t!("Файл для Swagger, Postman и других программ")).clicked() { self.save(server) });
                let width = (ui.available_width() - 16.0).min(260.0);
                if width > 100.0 { ui.allocate_ui(vec2(width, 32.0), |ui| field(ui, look, "endpoints-find", t!("Адрес или функция"), &mut self.find)); }
            });
        }));
    }

    fn foot(&self, ui: &mut Ui, look: &Look) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let bad = (0..self.rows.len()).filter(|at| self.is_bad(*at)).count();
            let usual = t!("Адресов: {count}, с ошибкой: {bad}. «Проверить все» вызывает только GET: остальные методы могут менять данные", count = self.rows.len(), bad);
            let (words, ink) = match &self.note { Some(Ok(words)) => (words, look.muted), Some(Err(words)) => (words, look.err), None => (&usual, look.muted) };
            ui.add(egui::Label::new(RichText::new(words).color(ink)).truncate()).on_hover_text(words);
        });
    }

    fn is_bad(&self, at: usize) -> bool { !self.rows[at].wrong.is_empty() || self.said.get(&at).is_some_and(Said::is_bad) }

    /// The icon, the words and the colour of the last column.
    fn state(&self, at: usize, look: &Look) -> (&'static str, String, Color32) {
        if let Some(wrong) = self.rows[at].wrong.first() { return (icons::CIRCLE_ALERT, wrong.clone(), look.err) }
        match self.said.get(&at) {
            None => (icons::CIRCLE_DASHED, t!("не проверялся").into(), look.muted),
            Some(said) if said.is_bad() => (icons::CIRCLE_ALERT, said.text(), look.err),
            Some(Said::Answer { code, ms }) => (icons::CIRCLE_CHECK, t!("{code}, {ms} мс", code, ms), look.acc),
            Some(said) => (icons::CIRCLE_DASHED, said.text(), look.muted),
        }
    }

    fn fits(&self, row: &Row) -> bool {
        let line = format!("{} {} {}.{}", row.http, row.path, row.service, row.handler).to_lowercase();
        self.find.to_lowercase().split_whitespace().all(|word| line.contains(word))
    }

    fn table(&mut self, ui: &mut Ui, look: &Look) {
        let seen: Vec<usize> = (0..self.rows.len()).filter(|at| self.fits(&self.rows[*at])).collect();
        let titles = [t!("Метод"), t!("Адрес"), t!("Функция"), t!("Параметры"), t!("Ответы"), t!("Проверка")];
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        cells(head, |at, cell| { text(ui, pos2(cell.left(), cell.center().y), titles[at], bold(SMALL), look.muted, cell.width()); });
        ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, look.line));
        if seen.is_empty() { ui.add_space(12.0); ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new(t!("Ничего не найдено")).color(look.muted)) }); return }
        self.step(ui, &seen);
        let mut chosen = None;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, HIGH, seen.len(), |ui, range| for at in range.filter_map(|place| seen.get(place).copied()) {
            let row = &self.rows[at];
            let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, at == self.chosen, format!("{} {}", row.http, row.path)));
            if at == self.chosen || pressed.hovered() { ui.painter().rect_filled(rect, 0.0, if at == self.chosen { look.sel } else { look.hover }); }
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look.line));
            let (mark, words, ink) = self.state(at, look);
            let params = names(row).join(", ");
            let codes = row.codes.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
            let function = format!("{}.{}", row.service, row.handler);
            cells(rect, |column, cell| {
                let place = pos2(cell.left(), cell.center().y);
                let (words, font, ink, shift) = match column {
                    0 => (row.http.as_str(), bold(TEXT), look.text, 0.0),
                    1 => (row.path.as_str(), mono(13.0), look.text, 0.0),
                    2 => (function.as_str(), sans(TEXT), look.text, 0.0),
                    3 => (params.as_str(), sans(TEXT), look.text, 0.0),
                    4 => (codes.as_str(), sans(TEXT), look.text, 0.0),
                    _ => { look::icon(ui, pos2(cell.left() + 9.0, cell.center().y), mark, 17.0, ink); (words.as_str(), sans(TEXT), if ink == look.acc { look.text } else { ink }, 26.0) }
                };
                text(ui, pos2(place.x + shift, place.y), words, font, ink, cell.width() - shift);
            });
            look::focus(ui, &pressed, look);
            let pressed = if self.said.contains_key(&at) || self.is_bad(at) { pressed.on_hover_text(words) } else { pressed };
            if pressed.clicked() { chosen = Some(at) }
        });
        if let Some(at) = chosen.filter(|at| *at != self.chosen) { self.choose(at) }
    }

    /// Arrows go over the rows when nothing is written.
    fn step(&mut self, ui: &Ui, seen: &[usize]) {
        if ui.ctx().text_edit_focused() { return }
        let by = ui.input(|input| i32::from(input.key_pressed(Key::ArrowDown)) - i32::from(input.key_pressed(Key::ArrowUp)));
        if by == 0 { return }
        let now = seen.iter().position(|at| *at == self.chosen).unwrap_or(0);
        let next = now.saturating_add_signed(by as isize).min(seen.len() - 1);
        if seen[next] != self.chosen { self.choose(seen[next]) }
    }

    /// The chosen row: what it is, and a call by hand.
    fn one(&mut self, ui: &mut Ui, look: &Look) -> Option<Out> {
        let row = self.rows.get(self.chosen)?.clone();
        let mut out = None;
        ui.add(egui::Label::new(RichText::new(format!("{} {}", row.http, row.path)).font(bold(16.0))).wrap());
        ui.add_space(4.0);
        let about = if row.text.is_empty() { t!("Описания нет: напишите комментарий над функцией") } else { &row.text };
        ui.add(egui::Label::new(RichText::new(about).color(look.muted)).wrap());
        ui.add_space(12.0);
        let place = if row.line > 0 { t!("{service}.{name}, строка {line}", service = row.service, name = row.handler, line = row.line) } else { format!("{}.{}", row.service, row.handler) };
        let roles = self.roles.get(self.chosen).map(|roles| roles.join(", ")).filter(|roles| !roles.is_empty()).unwrap_or_else(|| t!("ни у одной роли").into());
        for (caption, words) in [(t!("Функция"), &place), (t!("Право"), &roles)] {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(72.0, 20.0), Layout::left_to_right(Align::Min), |ui| { ui.set_min_width(72.0); ui.label(RichText::new(caption).color(look.muted)) });
                ui.add(egui::Label::new(words.as_str()).wrap());
            });
            ui.add_space(6.0);
        }
        ui.add_space(6.0);
        let is_missing = row.line == 0 && !row.handler.is_empty();
        if is_missing {
            if plain_button(ui, look, icons::PLUS, t!("Создать функцию"), "").clicked() { out = Some(Out::Make { service: row.service.clone(), handler: row.handler.clone() }) }
        } else if plain_button(ui, look, icons::BRACES, t!("Открыть функцию"), "").clicked() { out = Some(Out::Open { service: row.service.clone(), line: row.line as usize }) }
        ui.add_space(20.0);
        if !row.wrong.is_empty() {
            for wrong in &row.wrong { ui.add(egui::Label::new(RichText::new(wrong).font(bold(TEXT)).color(look.err)).wrap()); ui.add_space(4.0) }
            if is_missing { ui.add(egui::Label::new(t!("Адрес описан, а отвечать некому. Программа получит ошибку 500.")).wrap()); }
            return out
        }
        self.form(ui, look, &row);
        out
    }

    fn form(&mut self, ui: &mut Ui, look: &Look, row: &Row) {
        let caption = |ui: &mut Ui, words: &str| { look::caption(ui, look, words); ui.add_space(4.0) };
        if self.is_closed {
            ui.label(RichText::new(t!("Кто вызывает")).font(bold(TEXT)));
            ui.add_space(6.0);
            caption(ui, t!("Пользователь"));
            field(ui, look, "endpoints-name", "", &mut self.name);
            ui.add_space(8.0);
            caption(ui, t!("Пароль"));
            ui.add(egui::TextEdit::singleline(&mut self.password).id(egui::Id::unique("endpoints-password")).password(true).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
            ui.add_space(16.0);
        }
        ui.label(RichText::new(t!("Вызвать")).font(bold(TEXT)));
        ui.add_space(6.0);
        for (at, ((place, name), value)) in row.params.iter().zip(&mut self.call.values).enumerate() {
            let kind = match place { Place::Path => t!("в адресе"), Place::Query => t!("в адресе после ?"), Place::Header => t!("заголовок") };
            caption(ui, &format!("{name} ({kind})"));
            field(ui, look, &format!("endpoints-value-{at}"), "", value);
            ui.add_space(8.0);
        }
        if let Some(brings) = row.body {
            let kind = match brings { Brings::Json | Brings::Call => "JSON", Brings::Text => t!("текст"), Brings::Bytes => t!("данные") };
            caption(ui, &t!("Тело: {kind}", kind));
            ui.add(egui::TextEdit::multiline(&mut self.call.body).id(egui::Id::unique("endpoints-body")).font(mono(13.0)).desired_rows(5).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
            ui.add_space(8.0);
        }
        let words = if self.work == Work::Calls { t!("Вызывается…") } else if row.http == "GET" { t!("Вызвать") } else { t!("Вызвать, данные изменятся") };
        ui.add_enabled_ui(self.work == Work::Idle, |ui| if plain_button(ui, look, icons::PLAY, words, "").clicked() { self.ask() });
        let (words, ink) = match &self.reply {
            None => return,
            Some(Err(error)) => (error.clone(), look.err),
            Some(Ok(reply)) => (t!("{code}, {ms} мс", code = reply.code, ms = reply.millis), if reply.code >= 400 { look.err } else { look.acc }),
        };
        ui.add_space(12.0);
        ui.add(egui::Label::new(RichText::new(words).font(bold(TEXT)).color(ink)).wrap());
        let Some(Ok(reply)) = self.reply.as_ref().filter(|reply| reply.as_ref().is_ok_and(|reply| !reply.text.is_empty())) else { return };
        ui.add_space(8.0);
        let end = reply.text.char_indices().nth(SHOWN).map_or(reply.text.len(), |(at, _)| at);
        Frame::NONE.fill(look.bg).stroke(Stroke::new(1.0, look.line)).corner_radius(8.0).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(&reply.text[..end]).font(mono(13.0)).color(look.text)).selectable(true).wrap());
        });
        if end < reply.text.len() { ui.add_space(4.0); look::caption(ui, look, &t!("Показано начало ответа, всего знаков: {count}", count = reply.text.chars().count())) }
    }
}

/// JSON with every value on a line of its own. Another text stays as it is.
fn laid_out(text: &str) -> String {
    if !text.starts_with(['{', '[']) || registr::jwt::J::read(text).is_err() { return text.into() }
    let (mut out, mut depth, mut is_text, mut is_escaped) = (String::with_capacity(text.len() * 2), 0_usize, false, false);
    let mut signs = text.chars().peekable();
    let line = |out: &mut String, depth: usize| { out.push('\n'); out.extend(std::iter::repeat_n("  ", depth)) };
    while let Some(sign) = signs.next() {
        if is_text {
            out.push(sign);
            (is_text, is_escaped) = (is_escaped || sign != '"', !is_escaped && sign == '\\');
            continue
        }
        match sign {
            '{' | '[' => {
                out.push(sign);
                if signs.peek().is_some_and(|next| matches!(next, '}' | ']')) { out.extend(signs.next()) } else { depth += 1; line(&mut out, depth) }
            }
            '}' | ']' => { depth = depth.saturating_sub(1); line(&mut out, depth); out.push(sign) }
            ',' => { out.push(sign); line(&mut out, depth) }
            ':' => out.push_str(": "),
            '"' => { is_text = true; out.push(sign) }
            _ => out.push(sign),
        }
    }
    out
}

fn key(row: &Row) -> (String, String, String) { (row.service.clone(), row.template.clone(), row.name.clone()) }

/// The parameters as the table names them; the body stands among them.
fn names(row: &Row) -> Vec<String> { row.params.iter().map(|(_, name)| name.clone()).chain(row.body.map(|_| t!("тело").to_string())).collect() }

/// Places of the columns inside a line.
fn cells(line: Rect, mut each: impl FnMut(usize, Rect)) {
    let is_narrow = line.width() < NARROW;
    let (own, given) = if is_narrow { (1.0 - SHARES[3], (|at| at != 3) as fn(usize) -> bool) } else { (1.0, (|_| true) as fn(usize) -> bool) };
    let rest = line.width() - 24.0 - FIXED.iter().sum::<f32>();
    let mut left = line.left() + 16.0;
    for at in (0..SHARES.len()).filter(|at| given(*at)) {
        let right = left + FIXED[at] + rest * SHARES[at] / own;
        each(at, Rect::from_min_max(pos2(left, line.top()), pos2(right - 12.0, line.bottom())));
        left = right;
    }
}

/// When files of the services were written.
fn stamp(project: &Project) -> Vec<Option<SystemTime>> {
    let folder = project.cfg.root.join("HTTPServices");
    let time = |path: &std::path::Path| std::fs::metadata(path).and_then(|about| about.modified()).ok();
    registr::metadata::names(&folder).iter().flat_map(|service| [time(&folder.join(format!("{service}.xml"))), time(&folder.join(service).join("Ext/Module.bsl"))]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Pos2, RawInput};

    fn panel(base: &str) -> Panel {
        let mut panel = Panel::new(Arc::new(|| {}));
        let source = registr::source::Source::find(std::path::Path::new("../examples/savdo")).unwrap();
        panel.take(&Arc::new(Project::load(source).unwrap()), base);
        panel
    }
    fn wait(panel: &mut Panel) {
        for _ in 0..1000 {
            if panel.work == Work::Idle { return }
            std::thread::sleep(Duration::from_millis(20));
            panel.hear();
        }
    }
    fn draw(panel: &mut Panel, ctx: &Context) {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 640.0))), ..RawInput::default() };
        let _ = ctx.run_ui(input, |ui| { panel.draw(ui, look::of(true), "http://localhost:8080"); });
    }

    #[test]
    fn rows_are_asked_and_called() {
        let folder = std::env::temp_dir().join(format!("registr-endpoints-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut panel = panel(&folder.join("lavka.db").to_string_lossy());
        let ctx = Context::default();
        look::ready(&ctx, true);
        assert_eq!(panel.rows.iter().map(|row| row.path.as_str()).collect::<Vec<_>>(), ["/hs/stock/version", "/hs/stock/goods"], "both addresses stand in the table");
        assert!(!panel.roles[0].is_empty(), "some role may call it");
        for _ in 0..3 { draw(&mut panel, &ctx) }
        panel.check();
        wait(&mut panel);
        assert!(panel.said.len() == 2 && panel.said.values().all(|said| matches!(said, Said::Answer { code: 200, .. })), "{:?} {:?}", panel.said, panel.note);
        panel.choose(1);
        panel.ask();
        wait(&mut panel);
        assert_eq!(panel.reply.as_ref().and_then(|reply| reply.as_ref().ok()).map(|reply| (reply.code, reply.text.as_str())), Some((200, "[]")), "a new base has no goods");
        draw(&mut panel, &ctx);
        panel.find = "goods остатки".into();
        assert_eq!(panel.rows.iter().filter(|row| panel.fits(row)).count(), 1, "words may stand in any column");
        drop(panel);
        std::thread::sleep(Duration::from_millis(400));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn json_is_laid_out() {
        assert_eq!(laid_out(r#"{"a":[1,{}],"b":"x,\"{"}"#), "{\n  \"a\": [\n    1,\n    {}\n  ],\n  \"b\": \"x,\\\"{\"\n}", "signs inside a text stay where they are");
        assert_eq!(laid_out("{not json"), "{not json", "another text is not touched");
    }

    #[test]
    fn wrong_row_offers_its_function() {
        let mut panel = panel("lavka.db");
        let ctx = Context::default();
        look::ready(&ctx, true);
        (panel.rows[0].line, panel.rows[0].wrong) = (0, vec!["нет".into()]);
        assert!(panel.is_bad(0) && !panel.is_bad(1), "only the first row is wrong");
        for _ in 0..3 { draw(&mut panel, &ctx) }
        panel.find = "нет такого".into();
        for _ in 0..2 { draw(&mut panel, &ctx) }
    }
}
