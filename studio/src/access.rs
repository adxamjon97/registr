//! Who may enter the base and who works in it now: the pages of an administrator.
use registr::tr::tr;
use crate::icons;
use crate::look::{self, Line, Look, ROW, SMALL, TEXT, bold, caption, icon_button, line, link, main_button, plain_button, sans, text};
use crate::object::{error, tick};
use crate::order::{Bin, red};
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::interp::Interp;
use registr::sessions::Session;
use registr::users::User;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Users, Now, Bin, Helper }
/// Headings and the pages under them.
const TABS: [(&str, &[(Tab, &str, &str)]); 2] = words!([("Доступ", &[(Tab::Users, "Пользователи", icons::USERS), (Tab::Now, "Сейчас работают", icons::MONITOR)]), ("База", &[(Tab::Bin, "Удаление помеченных", icons::TRASH_2), (Tab::Helper, "ИИ-помощник", icons::SPARKLES)])]);
#[derive(Clone, PartialEq, Default)]
struct Data { name: String, full: String, /** The code, empty: as the configuration has it. */ lang: String, roles: Vec<String>, enters: bool, shown: bool }
/// The user on the card. `password`: `None` leaves the one he has.
struct Card { id: Option<[u8; 16]>, now: Data, was: Data, password: Option<String>, eye: bool, /** Where a mistake is, and what it is. */ bad: Option<(&'static str, String)>, sees: String }
/// What waits for an answer.
#[derive(Clone, PartialEq)]
enum Ask { /** The card has changes: the row to show then, or none. */ Leave(Option<usize>), Delete, End(Session) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Said { No, /** The rights of the program itself are others now. */ Me }

pub struct Access { pub tab: Tab, users: Vec<User>, seen: HashMap<[u8; 16], i64>, now: Vec<Session>, roles: Vec<(String, String, String)>, /** Languages of the configuration: codes and names. */ langs: Vec<(String, String)>, card: Option<Card>, ask: Option<Ask>, read: Instant, focus: Option<&'static str>, pub note: String, bin: Option<Bin>, helper: Option<crate::helper::Page>, /** New settings of the helper. */ pub helped: Option<registr::ai::Setup>, /** An object to open. */ pub go: Option<crate::order::Obj> }

/// A time as people say it.
pub(crate) fn ago(t: i64, now: i64) -> String {
    let (d, m) = ((now.div_euclid(86400) - t.div_euclid(86400)), (now - t) / 60);
    let hour = || format!("{:02}:{:02}", t.rem_euclid(86400) / 3600, t.rem_euclid(3600) / 60);
    match (d, m) { (_, ..1) => t!("сейчас").into(), (_, 1..60) => t!("{m} {m|минуту|минуты|минут} назад", m), (0, _) => t!("сегодня, {time}", time = hour()), (1, _) => t!("вчера, {time}", time = hour()), _ => look::day(t) }
}

impl Access {
    pub fn open(i: &Interp) -> Result<Access, String> {
        let mut a = Access { tab: Tab::Users, users: vec![], seen: HashMap::new(), now: vec![], roles: i.roles(), langs: registr::metadata::languages(&i.cfg), card: None, ask: None, read: Instant::now(), focus: None, note: String::new(), bin: None, helper: None, helped: None, go: None };
        a.read(i)?;
        Ok(a)
    }
    fn read(&mut self, i: &Interp) -> Result<(), String> {
        let e = |x: registr::interp::Exc| x.to_string();
        (self.users, self.seen, self.now, self.read) = (i.users().map_err(e)?, i.last_seen().map_err(e)?, i.sessions().map_err(e)?, Instant::now());
        Ok(())
    }
    /// Comes to a page.
    pub fn turn(&mut self, i: &Interp, t: Tab) {
        self.tab = t;
        self.again(i);
        self.helper = None;
        if t == Tab::Helper { match i.helper() { Ok(s) => self.helper = Some(crate::helper::Page::new(crate::helper::About::Data, s)), Err(x) => self.note = x } }
        if t == Tab::Bin { match &mut self.bin { Some(b) => b.visit(i), None => self.bin = Some(Bin::read(i)) } }
    }
    /// The settings of the helper are changed and not saved.
    pub fn helper_dirty(&self) -> bool { self.helper.as_ref().is_some_and(|h| h.dirty()) }
    pub fn again(&mut self, i: &Interp) { if let Err(x) = self.read(i) { self.note = x } }
    pub fn dirty(&self) -> bool { self.helper_dirty() || self.card.as_ref().is_some_and(|c| c.now != c.was || c.password.as_ref().is_some_and(|p| !p.is_empty())) }
    fn title(&self, role: &str) -> String { self.roles.iter().find(|r| r.0.to_lowercase() == role.to_lowercase()).map_or(role.into(), |r| r.1.clone()) }
    fn sees(&mut self, i: &Interp) {
        let Some(c) = &mut self.card else { return };
        c.sees = if c.now.roles.is_empty() { t!("Без роли ничего не увидит").into() } else { match i.would_see(&c.now.roles) { Ok(v) if v.is_empty() => t!("Разделов не увидит").into(), Ok(v) => t!("Увидит разделы: {v}", v = v.join(", ")), Err(x) => x } };
    }
    /// The card of a user; past the end: of a new one.
    fn show(&mut self, i: &Interp, k: Option<usize>) {
        self.ask = None;
        self.card = k.map(|k| {
            let (id, now) = match self.users.get(k) { Some(u) => (Some(u.id), Data { name: u.name.clone(), full: u.full.clone(), lang: u.lang.to_lowercase(), roles: u.roles.clone(), enters: u.enters, shown: u.shown }), None => (None, Data { enters: true, shown: true, ..Default::default() }) };
            Card { id, was: now.clone(), now, password: id.is_none().then(String::new), eye: false, bad: None, sees: String::new() }
        });
        if self.card.as_ref().is_some_and(|c| c.id.is_none()) { self.focus = Some("access-name") }
        self.sees(i);
    }
    fn add(&mut self, i: &Interp) {
        if self.dirty() { self.ask = Some(Ask::Leave(Some(usize::MAX))); return }
        self.show(i, Some(usize::MAX));
        // somebody has to be able to add the others
        if self.users.is_empty() { if let Some(c) = &mut self.card { c.now.roles = self.roles.iter().filter(|r| r.1.to_lowercase().contains("админ")).map(|r| r.0.clone()).take(1).collect(); c.was.roles = c.now.roles.clone() } self.sees(i) }
    }
    /// None: something is wrong, the card says what.
    pub fn save(&mut self, i: &Interp) -> Option<Said> {
        if let Some(h) = &mut self.helper {
            if !h.dirty() { return Some(Said::No) }
            h.saved(i.set_helper(&h.now).and_then(|_| i.helper()));
            if !h.bad.is_empty() { return None }
            self.helped = Some(h.now.clone());
            self.note = t!("Настройки помощника сохранены").into();
            return Some(Said::No)
        }
        let c = self.card.as_mut()?;
        c.bad = None;
        if c.now.name.trim().is_empty() { c.bad = Some(("name", t!("Введите имя для входа").into())); self.focus = Some("access-name"); return None }
        let me = i.user_name();
        let first = me.is_empty();
        let password = c.password.as_deref().filter(|p| c.id.is_none() || !p.is_empty());
        match i.save_user_in(c.id, c.now.name.trim(), c.now.full.trim(), password, &c.now.roles, c.now.enters, c.now.shown, (c.now.lang != c.was.lang).then_some(&*c.now.lang)) {
            Ok(id) => {
                self.note = if first { t!("Готово. Теперь база спрашивает имя и пароль").into() } else if c.was.name == me && c.id.is_some() { t!("Сохранено: {name}. Новые права появятся при следующем входе", name = c.now.name.trim()) } else { t!("Сохранено: {name}", name = c.now.name.trim()) };
                self.again(i);
                let k = self.users.iter().position(|u| u.id == id);
                self.show(i, k);
                Some(if first { Said::Me } else { Said::No })
            }
            Err(x) => { let x = x.to_string(); let at = if x == t!("Пользователь «{name}» уже есть", name = c.now.name.trim()) { "name" } else { "roles" }; if at == "name" { self.focus = Some("access-name") } c.bad = Some((at, x)); None }
        }
    }
    /// True: the key was for this page.
    pub fn keys(&mut self, ctx: &Context, i: &Interp) -> Said {
        if self.ask.is_some() || self.tab == Tab::Bin && self.bin.as_ref().is_some_and(Bin::asking) { return Said::No }
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND, Key::S) || hit(Modifiers::COMMAND, Key::Enter) { return self.save(i).unwrap_or(Said::No) }
        if hit(Modifiers::NONE, Key::F5) { self.again(i); if let (Tab::Bin, Some(b)) = (self.tab, &mut self.bin) { b.visit(i) } }
        if self.tab == Tab::Users {
            if hit(Modifiers::NONE, Key::Insert) { self.add(i) }
            if self.card.is_some() && hit(Modifiers::NONE, Key::Escape) { if self.dirty() { self.ask = Some(Ask::Leave(None)) } else { self.show(i, None) } }
        }
        Said::No
    }
    pub fn side(&mut self, l: &Look, ui: &mut Ui) -> Option<Tab> {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        text(ui, pos2(r.left() + 8.0, r.center().y), t!("Настройки базы"), bold(TEXT), l.text, r.width() - 16.0);
        let mut to = None;
        for (t, tabs) in TABS {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
            text(ui, pos2(r.left() + 8.0, r.bottom() - 11.0), tr(t), sans(SMALL), l.muted, r.width() - 16.0);
            for t in tabs { if line(ui, l, Line { icon: t.2, label: tr(t.1), on: self.tab == t.0, ..Default::default() }).clicked() { to = Some(t.0) } }
        }
        to
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, find: &mut String) -> Said {
        // others come and go
        if self.read.elapsed() > Duration::from_secs(5) && self.ask.is_none() { self.again(i) }
        ui.ctx().request_repaint_after(Duration::from_secs(5));
        let mut said = Said::No;
        let page = Frame::NONE.inner_margin(Margin { left: 24, right: 24, top: 16, bottom: 8 });
        if self.tab == Tab::Users && self.card.is_some() {
            let w = 340.0f32.min(ui.available_width() * 0.6);
            let frame = Frame::NONE.inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 16 });
            Panel::right("access-card").exact_size(w).resizable(false).show_separator_line(true).frame(frame).show(ui, |ui| said = self.card(l, ui, i));
        }
        let mut act = None;
        page.show(ui, |ui| match self.tab { Tab::Helper => if let Some(h) = &mut self.helper { act = h.draw(ui, l) }, Tab::Bin => if let Some(b) = &mut self.bin { self.go = b.draw(ui, l, i, find) }, Tab::Now => self.working(l, ui, i), Tab::Users if self.users.is_empty() => self.nobody(l, ui, i), Tab::Users => self.list(l, ui, i, find) });
        match act { Some(crate::helper::Do::Save) => said = self.save(i).unwrap_or(Said::No), Some(crate::helper::Do::Try(s)) => if let Some(h) = &mut self.helper { h.trying(i.try_helper(&s)) }, None => {} }
        if self.ask.is_some() { if let Some(s) = self.question(l, ui.ctx(), i) { said = s } }
        if let Some(f) = self.focus.take() { ui.memory_mut(|m| m.request_focus(Id::unique(f))); ui.ctx().request_repaint() }
        said
    }
    fn nobody(&mut self, l: &Look, ui: &mut Ui, i: &Interp) {
        ui.add_space(64.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(520.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(RichText::new(t!("Пользователей пока нет")).font(bold(20.0)));
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(t!("Базу сейчас открывает любой, у кого есть файл или адрес. Добавьте первого пользователя: он станет администратором и добавит остальных.")).color(l.muted)).wrap());
                ui.add_space(12.0);
                if self.roles.is_empty() { ui.add(egui::Label::new(t!("В конфигурации нет ролей. Сначала их добавляет разработчик.")).wrap()); }
                else if self.card.is_none() && main_button(ui, l, icons::PLUS, t!("Добавить администратора"), "Ins").clicked() { self.add(i) }
            });
        });
    }
    /// Widths of columns by shares, a line of text in each.
    #[allow(clippy::too_many_arguments)]
    fn row(ui: &mut Ui, l: &Look, w: &[f32], t: &[&str], h: f32, on: bool, faint: bool, sense: Sense) -> egui::Response {
        let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), h), sense);
        let head = h == ROW;
        if !head { if on || (e.hovered() && sense.interactive()) { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); } look::rule(ui, r, l); }
        if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
        let mut x = r.left();
        for (w, t) in w.iter().zip(t) { let w = w * r.width(); text(ui, pos2(x + 10.0, r.center().y), t, sans(if head { SMALL } else { TEXT }), if head || faint { l.muted } else { l.text }, w - 20.0); x += w }
        let n = t.join(", ");
        e.widget_info(move || egui::WidgetInfo::labeled(if sense.interactive() { egui::Role::Button } else { egui::Role::Label }, true, &n));
        e
    }
    fn list(&mut self, l: &Look, ui: &mut Ui, i: &Interp, find: &mut String) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Пользователи")).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if main_button(ui, l, icons::PLUS, t!("Добавить"), "Ins").clicked() { self.add(i) } look::search(ui, l, find) });
        });
        ui.add_space(8.0);
        const W: [f32; 4] = [0.22, 0.28, 0.3, 0.2];
        Self::row(ui, l, &W, &[t!("Имя"), t!("Полное имя"), t!("Роли"), t!("Был")], ROW, false, false, Sense::hover());
        let (now, f) = (registr::value::now(), find.trim().to_lowercase());
        let mut go = None;
        ScrollArea::vertical().id_salt("access-users").auto_shrink(false).show(ui, |ui| {
            let mut any = false;
            for (k, u) in self.users.iter().enumerate() {
                let roles = u.roles.iter().map(|r| self.title(r)).collect::<Vec<_>>().join(", ");
                if !f.is_empty() && ![&u.name, &u.full, &roles].iter().any(|t| t.to_lowercase().contains(&f)) { continue }
                any = true;
                let here = self.now.iter().any(|s| s.user == u.name);
                let was = if !u.enters { t!("вход закрыт").into() } else if here { t!("сейчас").into() } else { self.seen.get(&u.id).map_or(t!("ещё не входил").into(), |t| ago(*t, now)) };
                let on = self.card.as_ref().is_some_and(|c| c.id == Some(u.id));
                if Self::row(ui, l, &W, &[&u.name, &u.full, &roles, &was], 40.0, on, !u.enters, Sense::click()).clicked() && !on { go = Some(k) }
            }
            if !any { ui.add_space(16.0); ui.label(RichText::new(t!("Ничего не найдено")).font(bold(TEXT))); }
        });
        if let Some(k) = go { if self.dirty() { self.ask = Some(Ask::Leave(Some(k))) } else { self.show(i, Some(k)) } }
    }
    fn working(&mut self, l: &Look, ui: &mut Ui, i: &Interp) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Сейчас работают")).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::REFRESH_CW, t!("Обновить F5"), false).clicked() { self.again(i) });
        });
        ui.add_space(8.0);
        const W: [f32; 5] = [0.24, 0.22, 0.17, 0.21, 0.16];
        Self::row(ui, l, &W, &[t!("Пользователь"), t!("Компьютер"), t!("Начало"), t!("Последнее действие"), ""], ROW, false, false, Sense::hover());
        let now = registr::value::now();
        let mut end = None;
        ScrollArea::vertical().id_salt("access-now").auto_shrink(false).show(ui, |ui| for s in &self.now {
            let r = Self::row(ui, l, &W, &[if s.user.is_empty() { t!("Без имени") } else { &s.user }, &s.computer, &ago(s.start, now), &ago(s.active, now), if s.mine { t!("это вы") } else { "" }], 40.0, false, false, Sense::hover()).rect;
            if s.mine { continue }
            let at = egui::Rect::from_min_max(pos2(r.right() - r.width() * W[4] + 4.0, r.top() + 4.0), r.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| if link(ui, l, icons::LOG_OUT, t!("Завершить")).clicked() { end = Some(s.clone()) });
        });
        if let Some(s) = end { self.ask = Some(Ask::End(s)) }
    }
    fn card(&mut self, l: &Look, ui: &mut Ui, i: &Interp) -> Said {
        let me = i.user_name();
        let Some(c) = &mut self.card else { return Said::No };
        let (mut close, mut save, mut delete, mut again) = (false, false, false, false);
        ui.horizontal(|ui| {
            let t = if c.id.is_none() { t!("Новый пользователь") } else { &c.was.name };
            let w = ui.available_width() - 80.0;
            let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
            text(ui, r.left_center(), t, bold(16.0), l.text, w);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false).clicked();
                if c.id.is_some() && c.was.name != me { delete = icon_button(ui, l, icons::TRASH_2, t!("Удалить пользователя"), false).clicked() }
            });
        });
        let foot = 48.0;
        ScrollArea::vertical().id_salt("access-card-body").auto_shrink(false).max_height(ui.available_height() - foot).show(ui, |ui| {
            let wrong = |ui: &mut Ui, at: &str| if let Some(b) = c.bad.as_ref().filter(|b| b.0 == at) { error(ui, l, &b.1) };
            ui.add_space(8.0);
            caption(ui, l, t!("Имя для входа"));
            look::field(ui, l, "access-name", t!("Например: Лола"), &mut c.now.name);
            wrong(ui, "name");
            ui.add_space(8.0);
            caption(ui, l, t!("Полное имя"));
            look::field(ui, l, "access-full", "", &mut c.now.full);
            ui.add_space(8.0);
            // one language is not a choice
            if self.langs.len() > 1 {
                caption(ui, l, t!("Язык"));
                let own = t!("Как в конфигурации: {name}", name = self.langs[0].1);
                let shown = |c: &str| self.langs.iter().find(|x| x.0 == c).map_or(if c.is_empty() { own.clone() } else { c.to_string() }, |x| x.1.clone());
                let r = egui::ComboBox::from_id_salt("access-lang").width(ui.available_width()).truncate().selected_text(shown(&c.now.lang)).show_ui(ui, |ui| for k in std::iter::once("").chain(self.langs.iter().map(|x| &*x.0)) { if ui.selectable_label(c.now.lang == k, shown(k)).clicked() { c.now.lang = k.into() } });
                r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t!("Язык")));
                ui.add_space(8.0);
            }
            caption(ui, l, t!("Роли"));
            ui.scope(|ui| for (name, title, note) in &self.roles {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().interact_size.y = 0.0;
                let on = c.now.roles.iter().any(|r| r.to_lowercase() == name.to_lowercase());
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                if tick(ui, l, r, Id::unique(("access-role", name)), on, title, title) { if on { c.now.roles.retain(|r| r.to_lowercase() != name.to_lowercase()) } else { c.now.roles.push(name.clone()) } again = true }
                if !note.is_empty() { ui.horizontal(|ui| { ui.add_space(26.0); ui.add(egui::Label::new(RichText::new(note).size(SMALL).color(l.muted)).wrap()); }); ui.add_space(4.0) }
            });
            wrong(ui, "roles");
            ui.add_space(8.0);
            Frame::NONE.fill(l.hover).corner_radius(6).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(&c.sees).size(13.0)).wrap()); });
            ui.add_space(8.0);
            match &mut c.password {
                None => if link(ui, l, icons::KEY, t!("Сменить пароль")).clicked() { c.password = Some(String::new()); self.focus = Some("access-password") },
                Some(p) => {
                    caption(ui, l, if c.id.is_none() { t!("Пароль") } else { t!("Новый пароль") });
                    let e = ui.add(egui::TextEdit::singleline(p).id(Id::unique("access-password")).password(!c.eye).desired_width(f32::INFINITY).margin(Margin { left: 10, right: 40, top: 7, bottom: 7 }));
                    let at = egui::Rect::from_min_max(pos2(e.rect.right() - 34.0, e.rect.top()), e.rect.right_bottom());
                    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| if icon_button(ui, l, if c.eye { icons::EYE_OFF } else { icons::EYE }, if c.eye { t!("Скрыть пароль") } else { t!("Показать пароль") }, false).clicked() { c.eye = !c.eye });
                    if p.is_empty() { caption(ui, l, if c.id.is_none() { t!("Пустой: войдёт без пароля") } else { t!("Пустой: останется прежний") }) }
                }
            }
            ui.add_space(8.0);
            for (on, t) in [(&mut c.now.enters, t!("Может входить")), (&mut c.now.shown, t!("Показывать в списке при входе"))] {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                if tick(ui, l, r, Id::unique(("access-tick", t)), *on, t, t) { *on = !*on }
            }
        });
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            save = main_button(ui, l, icons::CHECK, if c.id.is_none() { t!("Добавить") } else { t!("Сохранить") }, "Ctrl+S").clicked();
            close |= plain_button(ui, l, "", t!("Отмена"), "").clicked();
        })));
        if again { c.bad = None; self.sees(i) }
        if delete { self.ask = Some(Ask::Delete) }
        if save { return self.save(i).unwrap_or(Said::No) }
        // what was typed is dropped on purpose by «Отмена»; the cross asks the same way
        if close { self.show(i, None) }
        Said::No
    }
    fn question(&mut self, l: &Look, ctx: &Context, i: &Interp) -> Option<Said> {
        let q = self.ask.clone()?;
        let name = self.card.as_ref().map(|c| c.was.name.clone()).unwrap_or_default();
        let (title, note, yes, icon, risky) = match &q {
            Ask::Leave(_) => (t!("Сохранить изменения?").to_string(), String::new(), t!("Сохранить"), icons::SAVE, false),
            Ask::Delete => (t!("Удалить «{name}»?", name), t!("Его документы останутся. Если человек просто не должен входить, снимите отметку «Может входить».").into(), t!("Удалить"), icons::TRASH_2, true),
            Ask::End(s) => (t!("Завершить работу «{user}»?", user = if s.user.is_empty() { t!("Без имени") } else { &s.user }), t!("Компьютер {computer}. Программа там закроется. Что не записано, пропадёт.", computer = s.computer), t!("Завершить"), icons::LOG_OUT, true),
        };
        let (mut ok, mut no, mut drop) = (false, false, false);
        let m = egui::Modal::new(Id::unique("access-ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(title).font(bold(18.0)));
            if !note.is_empty() { ui.add_space(8.0); ui.add(egui::Label::new(RichText::new(note).color(l.muted)).wrap()); }
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let look = if risky { red(l) } else { *l };
                let y = main_button(ui, &look, icon, yes, "");
                // Enter must not do what cannot be undone
                if !risky && ui.memory(|m| m.focused().is_none()) { y.request_focus() }
                ok = y.clicked();
                if matches!(q, Ask::Leave(_)) { drop = plain_button(ui, l, "", t!("Не сохранять"), "").clicked() }
                no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
            });
        });
        if no || m.should_close() { self.ask = None; return None }
        if !ok && !drop { return None }
        self.ask = None;
        ctx.request_repaint();
        match q {
            Ask::Leave(to) => { let mut said = Said::No; if ok { said = self.save(i)?; } self.show(i, to); Some(said) }
            Ask::Delete => {
                let id = self.card.as_ref()?.id?;
                match i.delete_user(id) { Ok(()) => { self.note = t!("Удалён: {name}", name); self.again(i); self.show(i, None) } Err(x) => if let Some(c) = &mut self.card { c.bad = Some(("roles", x.to_string())) } }
                None
            }
            Ask::End(s) => { match i.end_session(s.id) { Ok(()) => { self.note = t!("Программа закроется через несколько секунд").into(); self.now.retain(|x| x.id != s.id) } Err(x) => { self.note = x.to_string(); self.again(i) } } None }
        }
    }
}
