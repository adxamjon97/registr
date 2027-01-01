//! «Обратная связь и центр»: three switches of the person, the company's centre and the very bytes that would go out.
//! The net is asked in a thread of its own: the window never waits for it.
use crate::icons;
use crate::look::{self, Look, TEXT, bold, caption, field, link, main_button, plain_button};
use eframe::egui::{self, Frame, Label, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::agent::{self, Agent, Settings};
use registr::agent_state::REGIONS;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

type Done = Result<String, String>;
pub struct Contact { home: PathBuf, s: Settings, address: String, code: String, key: String, /** The centre is ticked and there is none yet. */ wants: bool, shown: Vec<(String, String)>, waiting: Vec<(String, String, String)>, fault: Option<String>, /** What was said last, and whether it is a fault. */ note: Option<(String, bool)>, busy: Option<Receiver<Done>> }
impl Contact {
    pub fn open() -> Contact { Contact::of(agent::home()) }
    pub fn of(home: PathBuf) -> Contact {
        let mut c = Contact { home, s: Settings::default(), address: String::new(), code: String::new(), key: String::new(), wants: false, shown: vec![], waiting: vec![], fault: None, note: None, busy: None };
        c.again();
        c
    }
    /// Reads anew what a running agent may have changed.
    fn again(&mut self) {
        let r = Agent::open_in(&self.home, &registr::release::versions(), Duration::from_millis(300)).and_then(|mut a| { let v = a.show()?; Ok((v, a.fault(), a.s.clone())) });
        match r { Ok((v, f, s)) => (self.shown, self.fault, self.s) = (v, f, s), Err(x) => { self.s = agent::look(&self.home); self.note = Some((x, true)) } }
        self.waiting = agent::waiting(&self.home);
    }
    fn set(&mut self, what: &str, v: &str) {
        self.note = Agent::open_in(&self.home, &registr::release::versions(), Duration::from_millis(500)).and_then(|mut a| { a.set(what, v)?; a.save() }).err().map(|x| (x, true));
        let kept = self.note.take();
        self.again();
        if kept.is_some() { self.note = kept }
    }
    fn go(&mut self, ui: &Ui, f: impl FnOnce(&mut Agent) -> Done + Send + 'static) {
        if self.busy.is_some() { return }
        let (tx, rx) = channel();
        let (home, ctx) = (self.home.clone(), ui.ctx().clone());
        self.note = None;
        // an update loads a whole configuration: the stack is as in the program itself
        let t = std::thread::Builder::new().name("agent".into()).stack_size(256 << 20).spawn(move || { let _ = tx.send(Agent::open(&home).and_then(|mut a| f(&mut a))); ctx.request_repaint() });
        match t { Ok(_) => self.busy = Some(rx), Err(x) => self.note = Some((x.to_string(), true)) }
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look) {
        if let Some(r) = self.busy.as_ref().map(|b| b.try_recv()) { match r { Ok(x) => { self.busy = None; self.again(); self.wants = false; self.note = Some(match x { Ok(t) => (t, false), Err(x) => (x, true) }) } Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.busy = None; self.again() } Err(_) => {} } }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| Frame::NONE.inner_margin(Margin { left: 24, right: 24, top: 16, bottom: 24 }).show(ui, |ui| {
            ui.set_max_width(680.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(RichText::new(t!("Обратная связь и центр")).font(bold(20.0)));
            ui.add(Label::new(RichText::new(t!("Пока вы сами не включите, ничего никуда не уходит. Выключить можно в любой момент.")).color(l.muted)).wrap());
            if let Some((t, bad)) = &self.note { ui.add(Label::new(RichText::new(t).color(if *bad { l.err } else { l.acc })).wrap()); }
            self.centre(ui, l);
            let (region, to) = (self.s.region.clone(), if agent::makers().is_none() { t!(" Адреса у разработчиков пока нет: счёт только показывается.") } else { "" });
            let mut new = None;
            if option(ui, l, self.s.develop, t!("Помогать развитию Registr"), &format!("{}{to}", t!("Безымянный счёт для тех, кто делает платформу: версии программы и готовых конфигураций Registr, вид системы, область, тексты ошибок, сколько раз открывались окна каждого вида.")), |ui| {
                ui.horizontal(|ui| {
                    caption(ui, l, t!("Регион"));
                    let now = REGIONS.iter().find(|r| r.0 == region).map_or(t!("Не указан"), |r| if r.0 == "XX" { t!("Другой") } else { r.1 });
                    egui::ComboBox::from_id_salt("region").selected_text(now).width(220.0).show_ui(ui, |ui| { for (c, n) in std::iter::once(("", t!("Не указан"))).chain(REGIONS) { let n = if c == "XX" { t!("Другой") } else { n }; if ui.selectable_label(c == region, n).clicked() { new = Some(c) } } });
                });
            }) { let v = if self.s.develop { "off" } else { "on" }; self.set("develop", v) }
            if let Some(c) = new { self.set("region", c) }
            if option(ui, l, self.s.journal, t!("При ошибке отправлять и журнал"), t!("Каждый раз сначала показывается, что уйдёт. Имена, числа и пути из него вычищены."), |_| {}) { let v = if self.s.journal { "off" } else { "on" }; self.set("journal", v) }
            self.what_goes(ui, l);
        }));
    }
    fn centre(&mut self, ui: &mut Ui, l: &Look) {
        #[derive(PartialEq)]
        enum Act { No, Join, Now, Leave, Night, Install }
        let (joined, busy, mut act) = (self.s.joined(), self.busy.is_some(), Act::No);
        let on = if joined { self.s.centre } else { self.wants };
        let said = if joined { t!("Подключено: {address}. Имя этого устройства: {name}.", address = self.s.address, name = self.s.device) } else { t!("Свой центр: устройства, версии, обновления и ошибки.").into() };
        let (mut address, mut code, mut key) = (std::mem::take(&mut self.address), std::mem::take(&mut self.code), std::mem::take(&mut self.key));
        let (night, last, wait, keys) = (self.s.night, self.s.last, self.waiting.clone(), self.s.keys.len());
        let hit = option(ui, l, on, t!("Подключить к центру моей компании"), &said, |ui| {
            if busy { ui.horizontal(|ui| { ui.spinner(); caption(ui, l, t!("Связываемся с центром…")) }); return }
            if !on { return }
            if !joined {
                field(ui, l, "contact-address", t!("Адрес центра: https://…"), &mut address);
                field(ui, l, "contact-code", t!("Код подключения, его даёт администратор центра"), &mut code);
                field(ui, l, "contact-key", t!("Открытый ключ для обновлений, если дали"), &mut key);
                if main_button(ui, l, icons::LINK, t!("Подключить"), "").clicked() { act = Act::Join }
                return
            }
            if last > 0 { caption(ui, l, &t!("Последняя связь: {time}", time = format!("{} {}", look::day(last), registr::value::date_text(last, "HH:mm")))) }
            for (n, a, b) in &wait { ui.horizontal(|ui| { look::text(ui, ui.cursor().min + vec2(0.0, 16.0), &format!("{n} {a} → {b}"), bold(TEXT), l.text, 380.0); ui.add_space(400.0); if main_button(ui, l, icons::FILE_DOWN, t!("Поставить"), "").clicked() { act = Act::Install } }); }
            let mut n = night;
            if look::switch(ui, l, &mut n, icons::CLOCK, t!("Ставить обновления ночью без вопроса")).changed() { act = Act::Night }
            if keys == 0 { ui.add(Label::new(RichText::new(t!("Обновления не ставятся, пока администратор не назвал открытый ключ.")).color(l.muted)).wrap()); }
            ui.horizontal(|ui| { if plain_button(ui, l, icons::REFRESH_CW, t!("Связаться сейчас"), "").clicked() { act = Act::Now } if link(ui, l, icons::X, t!("Отключиться")).clicked() { act = Act::Leave } });
        });
        (self.address, self.code, self.key) = (address, code, key);
        if hit && !busy { if joined { let v = if on { "off" } else { "on" }; self.set("centre", v) } else { self.wants = !on } }
        match act {
            Act::Join => { let (a, c, k) = (self.address.clone(), self.code.clone(), Some(self.key.trim().to_string()).filter(|k| !k.is_empty())); self.go(ui, move |g| { g.join(&a, &c, &k.into_iter().collect::<Vec<_>>())?; let _ = g.once(12); Ok(t!("Подключено").into()) }) }
            Act::Now => self.go(ui, |g| { g.once(12)?; Ok(t!("Связь есть, всё отправлено").into()) }),
            Act::Leave => self.go(ui, |g| Ok(g.leave()?.unwrap_or_else(|| t!("Отключено").into()))),
            Act::Install => self.go(ui, |g| { let mut said = vec![]; for o in g.offers()? { said.push(g.install(&o)?) } g.once(12)?; Ok(said.join("\n")) }),
            Act::Night => self.set("night", if night { "off" } else { "on" }),
            Act::No => {}
        }
    }
    /// The bytes themselves, as `registr agent show` prints them.
    fn what_goes(&mut self, ui: &mut Ui, l: &Look) {
        let (mut send, mut lose) = (false, false);
        Frame::NONE.fill(l.side).corner_radius(8.0).inner_margin(14.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t!("Что уходит")).font(bold(TEXT)));
            for (to, body) in &self.shown {
                ui.add(Label::new(RichText::new(to).size(look::SMALL).color(l.muted)).wrap());
                ui.add(Label::new(RichText::new(body).monospace().size(12.5).color(l.text)).wrap().selectable(true));
            }
            ui.add(Label::new(RichText::new(t!("Имена клиентов, товары, суммы и документы не отправляются никогда.")).color(l.muted)).wrap());
            if self.fault.is_some() && self.s.journal && self.s.centre && self.busy.is_none() {
                ui.horizontal(|ui| { send = main_button(ui, l, icons::SHARE_2, t!("Отправить ошибку с журналом"), "").clicked(); lose = plain_button(ui, l, "", t!("Не отправлять"), "").clicked() });
            }
        });
        // these very bytes, the ones that are seen above
        if send { if let Some(f) = self.fault.clone() { self.go(ui, move |g| { g.send_fault(&f)?; Ok(t!("Отправлено").into()) }) } }
        if lose { self.go(ui, |g| { g.drop_fault()?; Ok(String::new()) }) }
    }
}
/// A choice in a frame: a flag, its name, what it means, and more under them. True: the person has pressed it.
fn option(ui: &mut Ui, l: &Look, on: bool, title: &str, about: &str, more: impl FnOnce(&mut Ui)) -> bool {
    let mut hit = false;
    Frame::NONE.stroke(Stroke::new(1.0, if on { l.acc } else { l.line })).corner_radius(8.0).inner_margin(14.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (r, e) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
            look::flag(ui, l, pos2(r.left() + 9.0, r.center().y), on, e.hovered(), true);
            if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Outside); }
            hit = e.clicked();
            let n = title.to_string();
            e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &n));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                hit |= ui.add(Label::new(RichText::new(title).font(bold(TEXT)).color(l.text)).selectable(false).sense(Sense::click())).clicked();
                hit |= ui.add(Label::new(RichText::new(about).color(l.muted)).wrap().selectable(false).sense(Sense::click())).clicked();
                more(ui);
            });
        });
    });
    hit
}
