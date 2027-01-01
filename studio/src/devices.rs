//! «Устройства»: what is connected to this computer, how it is set up, and a try of each one. The mock-up is `docs/qurilmalar.html`.
use crate::card::choice;
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, field, main_button, plain_button, sans, text};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Label, Layout, Margin, Panel as Bar, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::devices::{self, Devices, End, Found, LabelPrinter, Language, Letters, Link, Place, ReceiptPrinter, Scales, Scanner, Talk};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

const LIST: f32 = 272.0;
const HIGH: f32 = 56.0;
const NARROW: f32 = 640.0;
const SPEEDS: [u32; 6] = [2400, 4800, 9600, 19_200, 38_400, 115_200];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which { Receipt, Kitchen, Bar, Scanner, Label, Scales, Screen }
impl Which {
    const ALL: [Which; 7] = [Which::Receipt, Which::Kitchen, Which::Bar, Which::Scanner, Which::Label, Which::Scales, Which::Screen];
    /// It prints on a strip: receipts or orders.
    fn is_strip(self) -> bool { matches!(self, Which::Receipt | Which::Kitchen | Which::Bar) }
    fn icon(self) -> &'static str { match self { Which::Receipt | Which::Kitchen | Which::Bar => icons::PRINTER, Which::Scanner => icons::SCAN_BARCODE, Which::Label => icons::TAG, Which::Scales => icons::SCALE, Which::Screen => icons::MONITOR } }
    fn title(self) -> &'static str {
        match self { Which::Receipt => t!("Принтер чеков"), Which::Kitchen => t!("Принтер кухни"), Which::Bar => t!("Принтер бара"), Which::Scanner => t!("Сканер штрихкодов и QR"), Which::Label => t!("Принтер этикеток"), Which::Scales => t!("Весы"), Which::Screen => t!("Экран покупателя") }
    }
    fn try_words(self, is_shown: bool) -> &'static str {
        match self { Which::Receipt | Which::Kitchen | Which::Bar => t!("Пробный чек"), Which::Scanner => "", Which::Label => t!("Пробная этикетка"), Which::Scales => t!("Прочитать вес"), Which::Screen => if is_shown { t!("Убрать") } else { t!("Показать") } }
    }
}

enum News { Tried(Which, Result<String, String>), Connected(Vec<Found>), Network(Vec<Found>) }

pub struct Panel {
    folder: PathBuf,
    set: Devices,
    /// Why the settings could not be read or written.
    fault: String,
    chosen: Option<Which>,
    is_adding: bool,
    /// What the last try of each device has said.
    said: Vec<(Which, Result<String, String>)>,
    busy: Option<Which>,
    connected: Option<Vec<Found>>,
    network: Option<Vec<Found>>,
    is_searching: bool,
    news: (Sender<News>, Receiver<News>),
    is_changed: bool,
    /// The sample is on the screen of the customer.
    pub is_shown: bool,
    /// This computer has a second screen now.
    pub is_second: bool,
}

impl Panel {
    #[must_use]
    pub fn open(folder: PathBuf) -> Panel {
        let (set, fault) = Devices::load(&folder).map_or_else(|error| (Devices::default(), error), |set| (set, String::new()));
        let mut panel = Panel { folder, set, fault, chosen: None, is_adding: false, said: vec![], busy: None, connected: None, network: None, is_searching: false, news: channel(), is_changed: false, is_shown: false, is_second: false };
        panel.chosen = panel.own().first().copied();
        panel.is_adding = panel.chosen.is_none();
        panel
    }

    /// The settings once after they were changed.
    pub fn changed(&mut self) -> Option<Devices> { std::mem::take(&mut self.is_changed).then(|| self.set.clone()) }

    /// A code that was read while the page is open.
    pub fn heard(&mut self, code: &str) {
        let shown: String = code.chars().map(|sign| if sign.is_control() { '·' } else { sign }).collect();
        self.tell(Which::Scanner, Ok(shown));
    }
    /// How the scanner on a port is doing.
    pub fn listens(&mut self, state: Result<bool, String>) {
        match state {
            Err(error) => self.tell(Which::Scanner, Err(error)),
            // the cable is in again
            Ok(true) if self.last(Which::Scanner).is_some_and(Result::is_err) => self.said.retain(|one| one.0 != Which::Scanner),
            Ok(_) => {}
        }
    }

    fn own(&self) -> Vec<Which> { Which::ALL.into_iter().filter(|which| self.has(*which)).collect() }
    fn strip(&mut self, which: Which) -> &mut Option<ReceiptPrinter> { match which { Which::Kitchen => &mut self.set.kitchen, Which::Bar => &mut self.set.bar, _ => &mut self.set.receipt } }
    fn has(&self, which: Which) -> bool {
        match which { Which::Receipt => self.set.receipt.is_some(), Which::Kitchen => self.set.kitchen.is_some(), Which::Bar => self.set.bar.is_some(), Which::Scanner => self.set.scanner.is_some(), Which::Label => self.set.label.is_some(), Which::Scales => self.set.scales.is_some(), Which::Screen => self.set.is_screen }
    }
    fn place(&self, which: Which) -> Option<&Place> {
        match which {
            Which::Receipt => self.set.receipt.as_ref().map(|one| &one.place),
            Which::Kitchen => self.set.kitchen.as_ref().map(|one| &one.place),
            Which::Bar => self.set.bar.as_ref().map(|one| &one.place),
            Which::Scanner => self.set.scanner.as_ref().map(|one| &one.place),
            Which::Label => self.set.label.as_ref().map(|one| &one.place),
            Which::Scales => self.set.scales.as_ref().map(|one| &one.place),
            Which::Screen => None,
        }
    }
    fn is_ready(&self, which: Which) -> bool {
        match which { Which::Screen => self.is_second, Which::Scanner => self.place(which).is_some_and(|place| place.link == Link::Usb || !place.address.trim().is_empty()), _ => self.place(which).is_some_and(|place| !place.address.trim().is_empty()) }
    }
    fn last(&self, which: Which) -> Option<&Result<String, String>> { self.said.iter().find(|one| one.0 == which).map(|one| &one.1) }
    fn tell(&mut self, which: Which, result: Result<String, String>) { self.said.retain(|one| one.0 != which); self.said.push((which, result)) }

    fn add(&mut self, which: Which, place: Option<Place>) {
        let given = |usual: Place| place.clone().unwrap_or(usual);
        match which {
            Which::Receipt | Which::Kitchen | Which::Bar => {
                // a cook has no drawer with money
                let usual = self.strip(which).take().unwrap_or_else(|| ReceiptPrinter { is_drawer: which == Which::Receipt, ..ReceiptPrinter::default() });
                *self.strip(which) = Some(ReceiptPrinter { place: given(usual.place.clone()), ..usual });
            }
            Which::Scanner => { let usual = self.set.scanner.take().unwrap_or_default(); self.set.scanner = Some(Scanner { place: given(usual.place.clone()), ..usual }) }
            Which::Label => { let usual = self.set.label.take().unwrap_or_default(); self.set.label = Some(LabelPrinter { place: given(usual.place.clone()), ..usual }) }
            Which::Scales => { let usual = self.set.scales.take().unwrap_or_default(); self.set.scales = Some(Scales { place: given(usual.place.clone()), ..usual }) }
            Which::Screen => self.set.is_screen = true,
        }
        (self.chosen, self.is_adding) = (Some(which), false);
        self.said.retain(|one| one.0 != which);
        self.save();
    }
    fn remove(&mut self, which: Which) {
        match which { Which::Receipt | Which::Kitchen | Which::Bar => *self.strip(which) = None, Which::Scanner => self.set.scanner = None, Which::Label => self.set.label = None, Which::Scales => self.set.scales = None, Which::Screen => (self.set.is_screen, self.is_shown) = (false, false) }
        self.said.retain(|one| one.0 != which);
        self.chosen = self.own().first().copied();
        self.is_adding = self.chosen.is_none();
        self.save();
    }
    fn save(&mut self) {
        self.is_changed = true;
        self.fault = self.set.save(&self.folder).err().unwrap_or_default();
    }

    fn ask(&self, ui: &Ui, work: impl FnOnce() -> News + Send + 'static) {
        let (send, ctx) = (self.news.0.clone(), ui.ctx().clone());
        std::thread::spawn(move || { let _ = send.send(work()); ctx.request_repaint() });
    }
    fn hear(&mut self) {
        while let Ok(news) = self.news.1.try_recv() {
            match news {
                News::Tried(which, result) => { self.busy = None; self.tell(which, result) }
                News::Connected(found) => self.connected = Some(found),
                News::Network(found) => (self.network, self.is_searching) = (Some(found), false),
            }
        }
    }

    fn try_out(&mut self, ui: &Ui, which: Which) {
        let set = self.set.clone();
        match which {
            Which::Screen => self.is_shown = !self.is_shown,
            Which::Scanner => {}
            _ => {
                self.busy = Some(which);
                self.ask(ui, move || News::Tried(which, match which {
                    Which::Receipt | Which::Kitchen | Which::Bar => (match which { Which::Kitchen => set.kitchen, Which::Bar => set.bar, _ => set.receipt }).map_or(Ok(()), |one| one.try_out()).map(|()| t!("Чек отправлен. Проверьте буквы, ширину и отрез бумаги").into()),
                    Which::Label => set.label.map_or(Ok(()), |one| one.try_out()).map(|()| t!("Этикетка отправлена. Проверьте, что она одна и текст посередине").into()),
                    _ => set.scales.map_or_else(|| Err(String::new()), |one| one.weigh()).map(|found| t!("{weight} кг", weight = found.kilograms.to_string().replace('.', ","))),
                }));
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, look: &Look) {
        self.hear();
        ui.spacing_mut().item_spacing.y = 0.0;
        self.heading(ui, look);
        look::rule(ui, ui.available_rect_before_wrap(), look);
        if !self.fault.is_empty() {
            Frame::NONE.inner_margin(Margin::symmetric(24, 12)).show(ui, |ui| ui.add(Label::new(RichText::new(&self.fault).color(look.err)).wrap()));
        }
        if !self.own().is_empty() {
            let wide = if ui.available_width() < NARROW { 56.0 } else { LIST };
            Bar::left("devices-list").exact_size(wide).resizable(false).frame(Frame::NONE.inner_margin(Margin::same(8))).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list(ui, look)));
        }
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| Frame::NONE.inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
            ui.set_max_width(640.0);
            if self.is_adding { self.adding(ui, look) } else if let Some(which) = self.chosen { self.one(ui, look, which) }
        })));
    }

    fn heading(&mut self, ui: &mut Ui, look: &Look) {
        Frame::NONE.inner_margin(Margin { left: 24, right: 16, top: 6, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(t!("Устройства")).font(bold(18.0)));
            ui.add_space(8.0);
            ui.label(RichText::new(t!("этого компьютера")).color(look.muted));
            if self.own().is_empty() { return }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if main_button(ui, look, icons::PLUS, t!("Добавить устройство"), "").clicked() { self.is_adding = true });
        }));
    }

    fn state(&self, which: Which, look: &Look) -> (&'static str, &'static str, Color32) {
        if which == Which::Screen { return if !self.is_second { (icons::CIRCLE_ALERT, t!("Второй экран не найден"), look.err) } else { (icons::CIRCLE_CHECK, t!("Работает"), look.acc) } }
        if !self.is_ready(which) { return (icons::CIRCLE_DASHED, t!("Не настроено"), look.muted) }
        match self.last(which) {
            None => (icons::CIRCLE_DASHED, t!("Не проверялось"), look.muted),
            // whether it came out on paper only a person sees
            Some(Ok(_)) if which.is_strip() || which == Which::Label => (icons::CIRCLE_CHECK, t!("Отправлено"), look.acc),
            Some(Ok(_)) => (icons::CIRCLE_CHECK, t!("Работает"), look.acc),
            Some(Err(_)) => (icons::CIRCLE_ALERT, t!("Ошибка"), look.err),
        }
    }

    /// How it is connected, in a line under the name.
    fn about(&self, which: Which) -> String {
        let Some(place) = self.place(which) else { return if self.is_second { t!("Второй экран") } else { t!("Второй экран не найден") }.into() };
        if which == Which::Scanner && place.link == Link::Usb { return t!("USB, как клавиатура").into() }
        if place.address.trim().is_empty() { return t!("Не настроено").into() }
        devices::queue(&place.address).map_or_else(|| place.target(), String::from)
    }

    fn list(&mut self, ui: &mut Ui, look: &Look) {
        let is_short = ui.available_width() < 100.0;
        for which in self.own() {
            let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
            let is_chosen = self.chosen == Some(which) && !self.is_adding;
            if is_chosen || pressed.hovered() { ui.painter().rect_filled(rect, 8.0, if is_chosen { look.sel } else { look.hover }); }
            let (mark, state, ink) = self.state(which, look);
            let (left, middle) = (rect.left() + 20.0, rect.center().y);
            look::icon(ui, pos2(left, middle), which.icon(), 18.0, look.text);
            if !is_short {
                let room = rect.width() - 40.0 - 34.0;
                text(ui, pos2(rect.left() + 40.0, middle - 10.0), which.title(), bold(TEXT), look.text, room);
                text(ui, pos2(rect.left() + 40.0, middle + 10.0), &self.about(which), sans(SMALL), look.muted, room);
                look::icon(ui, pos2(rect.right() - 18.0, middle), mark, 17.0, ink);
            }
            look::focus(ui, &pressed, look);
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, is_chosen, format!("{}, {state}", which.title())));
            if pressed.on_hover_text(if is_short { which.title() } else { state }).clicked() { (self.chosen, self.is_adding) = (Some(which), false) }
            ui.add_space(2.0);
        }
    }

    fn one(&mut self, ui: &mut Ui, look: &Look, which: Which) {
        let (mark, state, ink) = self.state(which, look);
        let mut is_removed = false;
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(which.title()).font(bold(18.0)));
            ui.add_space(8.0);
            ui.label(RichText::new(mark).font(look::icons(17.0)).color(ink));
            ui.label(RichText::new(state).color(ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| is_removed = look::icon_button(ui, look, icons::TRASH_2, t!("Убрать устройство"), false).clicked());
        });
        if is_removed { return self.remove(which) }
        ui.add_space(12.0);
        if self.connected.is_none() { self.connected = Some(vec![]); self.ask(ui, || News::Connected(devices::connected())) }
        let before = self.set.clone();
        self.settings(ui, look, which);
        if self.set != before { self.save(); if which != Which::Scanner { self.said.retain(|one| one.0 != which) } }
        ui.add_space(20.0);
        self.trying(ui, look, which);
    }

    fn settings(&mut self, ui: &mut Ui, look: &Look, which: Which) {
        let found = self.connected.clone().unwrap_or_default();
        match which {
            Which::Receipt | Which::Kitchen | Which::Bar => if let Some(one) = self.strip(which) {
                place(ui, look, &mut one.place, &found, true);
                row(ui, look, t!("Ширина бумаги"), "", |ui| { if let Some(at) = choice(ui, look, &[t!("58 мм"), t!("80 мм")], usize::from(one.paper == 80)) { one.paper = [58, 80][at] } });
                row(ui, look, t!("Печать букв"), t!("Рисунком печатаются любые буквы, кодировкой быстрее"), |ui| pick(ui, look, &mut one.letters, Letters::ALL, &[t!("Рисунком"), "CP866", "Windows-1251"]));
                flag(ui, look, t!("Отрезать бумагу"), t!("Если у принтера есть нож"), &mut one.is_cut);
                if which == Which::Receipt { flag(ui, look, t!("Открывать денежный ящик"), t!("Ящик включён в принтер, открывает его программа"), &mut one.is_drawer) }
            },
            Which::Scanner => if let Some(one) = &mut self.set.scanner {
                let mut at = Link::ALL.iter().position(|link| *link == one.place.link).unwrap_or(0);
                row(ui, look, t!("Подключение"), t!("Обычный сканер USB печатает код, как клавиатура"), |ui| if let Some(to) = choice(ui, look, &["USB", t!("Сеть"), "COM"], at) { at = to; one.place = Place { link: Link::ALL[to], address: String::new(), ..one.place.clone() } });
                if one.place.link == Link::Usb {
                    row(ui, look, t!("Знак после кода"), t!("Клавиша, которую сканер нажимает последней"), |ui| pick(ui, look, &mut one.end, End::ALL, &["Enter", "Tab", t!("Нет")]));
                } else { address(ui, look, &mut one.place, &found) }
            },
            Which::Label => if let Some(one) = &mut self.set.label {
                place(ui, look, &mut one.place, &found, true);
                row(ui, look, t!("Язык"), t!("Команды, которые понимает принтер"), |ui| pick(ui, look, &mut one.language, Language::ALL, &["TSPL", "ZPL", "EPL"]));
                row(ui, look, t!("Этикетка, мм"), t!("Ширина, высота и промежуток между этикетками"), |ui| {
                    number(ui, "devices-gap", &mut one.gap, 0..=30, t!("Промежуток"));
                    ui.add_space(8.0);
                    number(ui, "devices-height", &mut one.height, 5..=400, t!("Высота"));
                    ui.label(RichText::new("×").color(look.muted));
                    number(ui, "devices-width", &mut one.width, 10..=200, t!("Ширина"));
                });
                row(ui, look, t!("Точек на дюйм"), "", |ui| if let Some(at) = choice(ui, look, &["203", "300"], usize::from(one.dots == 300)) { one.dots = [203, 300][at] });
            },
            Which::Scales => if let Some(one) = &mut self.set.scales {
                place(ui, look, &mut one.place, &found, false);
                row(ui, look, t!("Обмен"), t!("Большинство весов сами шлют строку с весом"), |ui| pick(ui, look, &mut one.talk, Talk::ALL, &[t!("Строка"), "CAS"]));
                if one.talk == Talk::Line { row(ui, look, t!("Запрос"), t!("Команда, после которой весы отвечают. Обычно пусто"), |ui| { ui.allocate_ui(vec2(120.0, 32.0), |ui| field(ui, look, "devices-ask", "W", &mut one.ask)); }) }
                flag(ui, look, t!("Штрихкод с весом"), t!("Код этикетки весов содержит товар и граммы"), &mut one.is_marked);
                if one.is_marked { row(ui, look, t!("Начало такого кода"), t!("Две цифры, от 20 до 29"), |ui| number(ui, "devices-prefix", &mut one.prefix, 20..=29, t!("Начало такого кода"))) }
            },
            Which::Screen => { ui.add(Label::new(RichText::new(t!("Покупатель видит товары, сумму и QR для оплаты. Экран занимает тот монитор, где нет этого окна.")).color(look.muted)).wrap()); }
        }
    }

    fn trying(&mut self, ui: &mut Ui, look: &Look, which: Which) {
        Frame::NONE.fill(look.side).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if which == Which::Scanner {
                ui.label(RichText::new(t!("Отсканируйте любой код")).font(bold(TEXT)));
            } else {
                let is_free = self.busy.is_none() && self.is_ready(which);
                let words = if self.busy == Some(which) { t!("Проверяется…") } else { which.try_words(self.is_shown) };
                ui.add_enabled_ui(is_free, |ui| if main_button(ui, look, icons::PLAY, words, "").clicked() { self.try_out(ui, which) });
            }
            ui.add_space(10.0);
            let is_big = matches!(which, Which::Scanner | Which::Scales);
            let (words, ink, font) = match self.last(which) {
                Some(Ok(words)) => (words.as_str(), look.text, if is_big { bold(22.0) } else { sans(TEXT) }),
                Some(Err(words)) => (words.as_str(), look.err, sans(TEXT)),
                None if which == Which::Screen && !self.is_second => (t!("Подключите второй монитор и выберите в системе «Расширить», а не «Дублировать»"), look.muted, sans(TEXT)),
                None if which == Which::Screen => (t!("На втором экране появится пробный счёт"), look.muted, sans(TEXT)),
                None if !self.is_ready(which) => (t!("Сначала выберите устройство"), look.muted, sans(TEXT)),
                None => (t!("Результат появится здесь"), look.muted, sans(TEXT)),
            };
            ui.add(Label::new(RichText::new(words).font(font).color(ink)).wrap());
        });
        if which == Which::Receipt { ui.add_space(12.0); ui.add(Label::new(RichText::new(t!("Чек не фискальный")).color(look.muted)).wrap()); }
    }

    fn adding(&mut self, ui: &mut Ui, look: &Look) {
        if self.connected.is_none() { self.connected = Some(vec![]); self.ask(ui, || News::Connected(devices::connected())) }
        ui.label(RichText::new(t!("Добавить устройство")).font(bold(18.0)));
        ui.add_space(16.0);
        let mut to = None;
        ui.label(RichText::new(t!("Что подключаете")).font(bold(TEXT)));
        ui.add_space(6.0);
        for which in Which::ALL.into_iter().filter(|which| !self.has(*which)) {
            if offer(ui, look, which.icon(), which.title(), "", true) { to = Some((which, None)) }
        }
        offer(ui, look, icons::CREDIT_CARD, t!("Платёжный терминал"), t!("Скоро: нужен протокол банка"), false);
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(RichText::new(t!("Найдено")).font(bold(TEXT)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let words = if self.is_searching { t!("Поиск…") } else { t!("Искать принтеры в сети") };
                ui.add_enabled_ui(!self.is_searching, |ui| if plain_button(ui, look, icons::SEARCH, words, "").clicked() { self.is_searching = true; self.ask(ui, || News::Network(devices::in_network())) });
            });
        });
        ui.add_space(6.0);
        let found: Vec<Found> = self.connected.iter().chain(&self.network).flatten().cloned().collect();
        if found.is_empty() { ui.label(RichText::new(if self.network.is_some() { t!("Ничего не найдено. Проверьте кабель и питание") } else { t!("На этом компьютере пока ничего не найдено") }).color(look.muted)); }
        for one in &found {
            let (icon, kinds): (_, &[Which]) = match one.link { Link::Usb => (icons::USB, &[Which::Receipt, Which::Label]), Link::Net => (icons::ETHERNET_PORT, &[Which::Receipt, Which::Label]), Link::Com => (icons::CABLE, &[Which::Scales, Which::Scanner, Which::Receipt, Which::Label]) };
            let name = devices::queue(&one.address).unwrap_or(&one.address);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look.line));
            look::icon(ui, pos2(rect.left() + 12.0, rect.center().y), icon, 18.0, look.text);
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
            side.push_id(&one.address, |ui| egui::ComboBox::from_id_salt("kind").selected_text(t!("Это…")).width(110.0).show_ui(ui, |ui| for which in kinds {
                if ui.selectable_label(false, which.title()).clicked() { to = Some((*which, Some(Place { link: one.link, address: one.address.clone(), ..Place::default() }))) }
            }));
            let room = side.available_width() - 44.0;
            let is_named = !one.about.is_empty() && one.about != name;
            text(ui, pos2(rect.left() + 34.0, rect.center().y - if is_named { 9.0 } else { 0.0 }), name, sans(TEXT), look.text, room);
            if is_named { text(ui, pos2(rect.left() + 34.0, rect.center().y + 10.0), &one.about, sans(SMALL), look.muted, room); }
        }
        let is_net_empty = self.network.as_ref().is_some_and(Vec::is_empty);
        if is_net_empty && !found.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(t!("В сети принтеров не найдено")).color(look.muted));
        }
        if let Some((which, place)) = to { self.add(which, place) }
    }
}

/// A line to press: the icon, the words and a note under them.
fn offer(ui: &mut Ui, look: &Look, icon: &str, words: &str, note: &str, is_live: bool) -> bool {
    let (rect, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), if is_live { Sense::click() } else { Sense::hover() });
    if is_live && pressed.hovered() { ui.painter().rect_filled(rect, 8.0, look.hover); }
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look.line));
    let ink = if is_live { look.text } else { look.muted };
    look::icon(ui, pos2(rect.left() + 12.0, rect.center().y), icon, 18.0, ink);
    let used = text(ui, pos2(rect.left() + 34.0, rect.center().y), words, sans(TEXT), ink, rect.width() - 60.0);
    if !note.is_empty() { text(ui, pos2(rect.left() + 34.0 + used + 12.0, rect.center().y), note, sans(SMALL), look.muted, (rect.width() - used - 60.0).max(20.0)); }
    if is_live { look::icon(ui, pos2(rect.right() - 14.0, rect.center().y), icons::PLUS, 16.0, look.muted) }
    look::focus(ui, &pressed, look);
    look::named(pressed, egui::Role::Button, words).clicked()
}

/// A setting: its name with a hint on the left, the control on the right. A narrow window has them one under another.
fn row(ui: &mut Ui, look: &Look, name: &str, hint: &str, control: impl FnOnce(&mut Ui)) {
    let words = |ui: &mut Ui| {
        ui.vertical(|ui| {
            ui.add_space(if hint.is_empty() { 15.0 } else { 6.0 });
            ui.add(Label::new(name).wrap());
            if !hint.is_empty() { ui.add_space(2.0); ui.add(Label::new(RichText::new(hint).size(SMALL).color(look.muted)).wrap()); }
            ui.add_space(6.0);
        });
    };
    let wide = ui.available_width();
    if wide < 480.0 { words(ui); control(ui); ui.add_space(8.0) } else {
        ui.horizontal(|ui| {
            ui.set_min_height(50.0);
            ui.allocate_ui_with_layout(vec2(wide * 0.44, 50.0), Layout::top_down(Align::Min), |ui| { ui.set_width(wide * 0.44); words(ui) });
            ui.with_layout(Layout::right_to_left(Align::Center), control);
        });
    }
    look::rule(ui, ui.available_rect_before_wrap(), look);
    ui.add_space(1.0);
}
fn flag(ui: &mut Ui, look: &Look, name: &str, hint: &str, is_on: &mut bool) {
    row(ui, look, name, hint, |ui| {
        let (rect, mut pressed) = ui.allocate_exact_size(vec2(40.0, 32.0), Sense::click());
        if pressed.clicked() { *is_on = !*is_on; pressed.mark_changed() }
        let track = egui::Rect::from_center_size(rect.center(), vec2(36.0, 20.0));
        let part = ui.ctx().animate_bool_with_time(pressed.id, *is_on, 0.12);
        ui.painter().rect_filled(track, 10.0, look.ctl.lerp_to_gamma(look.main, part));
        ui.painter().circle_filled(pos2(track.left() + 10.0 + 16.0 * part, track.center().y), 8.0, Color32::WHITE);
        if pressed.has_focus() { ui.painter().rect_stroke(track.expand(3.0), 13.0, Stroke::new(2.0, look.acc), StrokeKind::Inside); }
        let is_on = *is_on;
        pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, is_on, name));
    });
}
fn pick<Value: Copy + PartialEq>(ui: &mut Ui, look: &Look, value: &mut Value, all: &[Value], names: &[&str]) {
    let now = all.iter().position(|one| one == value).unwrap_or(0);
    if let Some(at) = choice(ui, look, names, now) { *value = all[at] }
}
fn number(ui: &mut Ui, id: &str, value: &mut u32, range: std::ops::RangeInclusive<u32>, name: &str) {
    let changed = ui.push_id(id, |ui| ui.add_sized(vec2(56.0, 32.0), egui::DragValue::new(value).range(range).speed(0.2))).inner;
    changed.on_hover_text(name);
}

fn place(ui: &mut Ui, look: &Look, place: &mut Place, found: &[Found], has_usb: bool) {
    let links: &[Link] = if has_usb { &[Link::Usb, Link::Net, Link::Com] } else { &[Link::Com, Link::Net] };
    let names: Vec<&str> = links.iter().map(|link| match link { Link::Usb => "USB", Link::Net => t!("Сеть"), Link::Com => "COM" }).collect();
    row(ui, look, t!("Подключение"), "", |ui| {
        let now = links.iter().position(|link| *link == place.link).unwrap_or(0);
        if let Some(at) = choice(ui, look, &names, now).filter(|at| *at != now) { *place = Place { link: links[at], address: String::new(), ..place.clone() } }
    });
    address(ui, look, place, found);
}
fn address(ui: &mut Ui, look: &Look, place: &mut Place, found: &[Found]) {
    if place.link == Link::Net {
        row(ui, look, t!("Адрес"), t!("Порт 9100 подставится сам, другой напишите через двоеточие"), |ui| { ui.allocate_ui(vec2(220.0, 32.0), |ui| field(ui, look, "devices-address", "192.168.1.40", &mut place.address)); });
        return
    }
    let seen: Vec<&Found> = found.iter().filter(|one| one.link == place.link).collect();
    let name = |address: &str| devices::queue(address).unwrap_or(address).to_string();
    row(ui, look, if place.link == Link::Com { t!("Порт") } else { t!("Принтер") }, if seen.is_empty() { t!("Ничего не найдено. Проверьте кабель и питание") } else { "" }, |ui| {
        let now = if place.address.is_empty() { t!("Выберите").to_string() } else { name(&place.address) };
        egui::ComboBox::from_id_salt("devices-place").selected_text(now).width(220.0).show_ui(ui, |ui| for one in &seen {
            let words = if one.about.is_empty() || one.about == name(&one.address) { name(&one.address) } else { format!("{}, {}", name(&one.address), one.about) };
            if ui.selectable_label(place.address == one.address, words).clicked() { place.address.clone_from(&one.address) }
        });
    });
    if place.link == Link::Com {
        row(ui, look, t!("Скорость"), "", |ui| {
            egui::ComboBox::from_id_salt("devices-speed").selected_text(place.speed.to_string()).width(110.0).show_ui(ui, |ui| for speed in SPEEDS { ui.selectable_value(&mut place.speed, speed, speed.to_string()); });
        });
    }
}

#[cfg(test)]
#[path = "devices_tests.rs"]
mod tests;
