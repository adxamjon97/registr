//! Who enters a base: a name from the list or a typed one, and a password. The mockup is `docs/kirish.html`.
//! The base is asked and the password is checked in a thread; a password lives no longer than its check and is written nowhere.
use registr::tr::tr;
use crate::app::hide_password;
use crate::{bases, icons};
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, plain_button, sans, text};
use eframe::egui::{self, Color32, Context, Event, Frame, Id, Key, Label, Layout, Margin, Modifiers, Panel, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, text_edit::TextEditState, vec2};
use registr::provider::{self, Signing, Step};
use registr::users::{self, Login, Pass};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

const WRONG: &str = words!("Неверное имя или пароль. Проверьте раскладку клавиатуры.");
const SHUT: &str = words!("База не открылась");
/// A server that is silent longer does not answer; the system itself may wait for minutes.
const SILENCE: Duration = Duration::from_secs(15);

/// The window is for somebody at another computer: a base without users does not let him in.
pub const FAR: &str = "REGISTR_FAR";
#[derive(Debug)]
pub enum Out { /** To the list of bases. */ Back, Enter(Login) }
enum News { /** Who may be offered, `None` in a base without users; then what came of the user of the environment. */ Users(Option<Vec<String>>, Option<Option<Pass>>, /** The provider of accounts, as he is called. */ Option<String>), Checked(Option<Pass>) }
enum State { /** The base is asked who its users are. */ Look, /** Modules of the configuration start their work, nobody was asked for a name. */ Work, Form, /** A password of so many letters is checked. */ Check(usize), /** The person is in the browser, at this address. */ Browser(Option<String>), /** What went wrong: title and text. */ Off(String, String) }
/// The list under the name.
#[derive(Default)]
struct Drop { open: bool, /** The row the keyboard is at. */ at: Option<usize>, /** All the names, not only those like the typed one. */ all: bool, reveal: bool, top: f32 }

pub struct Door {
    pub xml: PathBuf, pub base: String, pub name: String, pub dark: bool, /** The colours follow the system. */ pub is_auto: bool, pub out: Option<Out>,
    /** Where the last users are kept. */ file: PathBuf, /** The computer of the server. */ server: Option<String>,
    state: State, news: Option<Receiver<Result<News, String>>>, since: Instant, users: Vec<String>,
    /** Modules run when the base opens; how many times that was painted. */ begins: bool, painted: u8,
    user: String, password: String, /** The password is seen. */ seen: bool, error: String, /** Known after the first letter. */ caps: Option<bool>, list: Drop, focus: Option<Id>,
    /** Accounts of an organisation let in, too. */ offer: Option<String>, signing: Option<Signing>,
}
fn user_id() -> Id { Id::unique("login-user") }
fn password_id() -> Id { Id::unique("login-password") }
/// The text is written over before its memory is given back.
fn wipe(s: &mut String) { let mut b = std::mem::take(s).into_bytes(); b.fill(0); std::hint::black_box(&b); }
fn host(base: &str) -> Option<String> { let r = base.split_once("://")?.1; Some(r.rsplit_once('@').map_or(r, |x| x.1).split(['/', '?', ':']).next().unwrap_or("").into()) }

impl Door {
    /// `env`: the user of `REGISTR_USER` and `REGISTR_PASSWORD` is tried first.
    pub fn new(ctx: &Context, xml: PathBuf, base: &str, name: &str, dark: bool, env: bool) -> Door {
        let var = |n| std::env::var(n).unwrap_or_default();
        let known = || (var("REGISTR_USER"), var("REGISTR_PASSWORD"));
        let chosen = || (bases::manner(base).user, String::new());
        let has_name = |who: &(String, String)| !who.0.trim().is_empty();
        Door::at(ctx, bases::users(), xml, base, name, dark, env.then(|| Some(known()).filter(has_name).or_else(|| Some(chosen()).filter(has_name))).flatten())
    }
    fn at(ctx: &Context, file: PathBuf, xml: PathBuf, base: &str, name: &str, dark: bool, me: Option<(String, String)>) -> Door {
        let user = me.as_ref().map_or_else(|| bases::last_user(&file, &hide_password(base)), |m| m.0.trim().into());
        let mut d = Door { begins: registr::launch::begins(&xml), painted: 0, xml, base: base.into(), name: name.into(), dark, is_auto: false, out: None, file, server: host(base), state: State::Look, news: None, since: Instant::now(), users: vec![], user, password: String::new(), seen: false, error: String::new(), caps: None, list: Drop::default(), focus: None, offer: None, signing: None };
        d.look(ctx, me);
        d
    }
    fn look(&mut self, ctx: &Context, me: Option<(String, String)>) {
        self.state = State::Look;
        self.thread(ctx, move |base| {
            let all = users::offered(base)?;
            let me = match (me, &all) { (Some((n, p)), Some(_)) if p.is_empty() => users::check_open(base, &n)?.map(Some), (Some((n, mut p)), Some(_)) => { let r = users::check(base, &n, &p); wipe(&mut p); Some(r?) } _ => None };
            // a provider that cannot be read leaves the passwords
            let offer = all.as_ref().and_then(|_| provider::offer(base).ok().flatten());
            Ok(News::Users(all, me, offer))
        });
    }
    fn thread(&mut self, ctx: &Context, work: impl FnOnce(&str) -> Result<News, String> + Send + 'static) {
        let (tx, rx) = channel();
        let (ctx, base) = (ctx.clone(), self.base.clone());
        (self.news, self.since) = (Some(rx), Instant::now());
        // who has gone away in the meantime does not hear the answer
        std::thread::spawn(move || { let _ = tx.send(work(&base)); ctx.request_repaint() });
    }
    /// A base that answers at once does not flash a window. True: it is known who enters.
    pub fn wait(&mut self, time: Duration) -> bool {
        if let Some(r) = self.news.as_ref().and_then(|n| n.recv_timeout(time).ok()) { self.take(r) }
        self.out.is_some()
    }
    fn receive(&mut self) {
        match self.news.as_ref().map(|n| n.try_recv()) {
            Some(Ok(r)) => self.take(r),
            Some(Err(TryRecvError::Disconnected)) => self.take(Err(t!("Проверка прервана").into())),
            Some(Err(TryRecvError::Empty)) if self.server.is_some() && self.since.elapsed() > SILENCE => self.silent(),
            _ => {}
        }
    }
    /// The entry through the browser goes on by itself.
    fn sign(&mut self) {
        let Some(s) = &self.signing else { return };
        match s.step() {
            Step::Busy => {}
            Step::Browser(url) => self.browse(url),
            Step::Done(r) => { self.signing = None; match r { Ok(p) => self.out = Some(Out::Enter(Login::Provider(p))), Err(x) => self.form(&x) } }
        }
    }
    fn browse(&mut self, url: String) {
        let web = ["https://", "http://"].iter().any(|p| url.starts_with(p));
        match if web { crate::work::links::browse(&url) } else { Err(std::io::ErrorKind::InvalidInput.into()) } { Ok(()) => self.state = State::Browser(Some(url)), Err(x) => { self.signing = None; self.form(&t!("Браузер не открылся: {x}", x)) } }
    }
    fn by_provider(&mut self, ctx: &Context) {
        wipe(&mut self.password);
        self.error.clear();
        let c = ctx.clone();
        match Signing::start(&self.base, move || c.request_repaint()) { Ok(s) => (self.signing, self.state, self.list) = (Some(s), State::Browser(None), Drop::default()), Err(x) => self.form(&x) }
    }
    fn take(&mut self, r: Result<News, String>) {
        self.news = None;
        match r {
            Ok(News::Users(None, ..)) if std::env::var_os(FAR).is_some() => self.off(t!("Вход только с компьютера сервера").into(), t!("В ней нет пользователей, поэтому войти мог бы кто угодно. Добавьте первого пользователя на компьютере, где работает сервер.").into()),
            Ok(News::Users(None, ..)) => self.out = Some(Out::Enter(Login::Env)),
            Ok(News::Users(Some(u), me, offer)) => {
                (self.users, self.offer) = (u, offer);
                match me { Some(r) => self.checked(r), None => { if let ("", [one]) = (&*self.user, &self.users[..]) { self.user = one.clone() } self.form("") } }
            }
            Ok(News::Checked(r)) => self.checked(r),
            Err(x) if self.server.is_some() && x.contains("connecting to server") => self.silent(),
            Err(x) => self.off(tr(SHUT).into(), x),
        }
    }
    fn checked(&mut self, r: Option<Pass>) { match r { Some(p) => self.out = Some(Out::Enter(Login::Pass(p))), None => self.form(tr(WRONG)) } }
    fn form(&mut self, error: &str) {
        (self.state, self.error, self.list) = (State::Form, error.into(), Drop::default());
        self.focus = Some(if self.user.trim().is_empty() { user_id() } else { password_id() });
    }
    fn off(&mut self, title: String, x: String) { eprintln!("{title}: {x}"); (self.news, self.state) = (None, State::Off(title, x)) }
    fn silent(&mut self) { self.off(t!("Сервер {server} не отвечает", server = self.server.as_deref().filter(|s| !s.is_empty()).unwrap_or(t!("базы"))), t!("Проверьте, что компьютер в сети предприятия, и повторите.").into()) }
    /// The start of the work holds this thread: `None` until the person was shown that it goes on, then the one who enters.
    pub fn hold(&mut self, ctx: &Context, who: Login) -> Option<Login> {
        if !self.begins || self.painted > 1 { self.painted = 0; return Some(who) }
        if matches!(self.state, State::Look | State::Browser(_)) { self.state = State::Work }
        self.out = Some(Out::Enter(who));
        ctx.request_repaint();
        None
    }
    /// The user is known but his work did not open.
    pub fn fail(&mut self, x: String) { if self.users.is_empty() && self.offer.is_none() { self.off(tr(SHUT).into(), x) } else { eprintln!("{SHUT}: {x}"); self.form(&x) } }
    /// Another try would end the same.
    pub fn broken(&self) -> bool { matches!(&self.state, State::Off(t, _) if t == tr(SHUT)) }
    /// The name comes first the next time.
    pub fn entered(&self, user: &str) { if !user.is_empty() { if let Err(x) = bases::keep_user(&self.file, &hide_password(&self.base), user) { eprintln!("Имя пользователя не сохранено: {x}") } } }

    fn found(&self) -> Vec<usize> { let f = self.user.trim().to_lowercase(); (0..self.users.len()).filter(|k| self.list.all || self.users[*k].to_lowercase().contains(&f)).collect() }
    fn choose(&mut self, k: usize) { self.user = self.users[k].clone(); self.form("") }
    fn unfold(&mut self) { self.list = Drop { open: true, all: true, at: self.users.iter().position(|u| *u == self.user), reveal: true, top: 0.0 } }
    fn step(&mut self, down: bool) {
        if !self.list.open { self.unfold(); self.list.at = self.list.at.or((!self.users.is_empty()).then_some(0)); return }
        let n = self.found().len();
        if n > 0 { self.list.at = Some(match self.list.at { Some(k) if down => (k + 1) % n, Some(k) => (k + n - 1) % n, None => if down { 0 } else { n - 1 } }) }
        self.list.reveal = true;
    }
    fn submit(&mut self, ctx: &Context) {
        if !matches!(self.state, State::Form) { return }
        self.list.open = false;
        if self.user.trim().is_empty() { self.focus = Some(user_id()); return }
        let (name, mut p) = (self.user.clone(), std::mem::take(&mut self.password));
        // the field remembers what was typed, to undo it
        TextEditState::default().store(ctx, password_id());
        (self.state, self.seen) = (State::Check(p.chars().count()), false);
        self.error.clear();
        self.thread(ctx, move |base| { let r = users::check(base, &name, &p); wipe(&mut p); r.map(News::Checked) });
    }
    fn keys(&mut self, ctx: &Context) {
        let hit = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if hit(Key::Escape) { if self.signing.take().is_some() { self.form("") } else if self.list.open { self.list.open = false; self.focus = Some(user_id()) } else if !crate::remote::here() { self.out = Some(Out::Back) } return }
        if !matches!(self.state, State::Form) { return }
        let at = ctx.memory(|m| m.focused());
        if at == Some(user_id()) {
            if hit(Key::ArrowDown) { self.step(true) }
            if hit(Key::ArrowUp) { self.step(false) }
        }
        if at == Some(password_id()) { ctx.input(|i| for e in &i.events { self.caps = caps(self.caps, e, i.modifiers.shift) }) }
        if at.is_none_or(|f| f == user_id() || f == password_id()) {
            // the key that opened the base may still be held
            let new = ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, repeat: false, .. })));
            if hit(Key::Enter) && new { match self.list.at.filter(|_| self.list.open).and_then(|k| self.found().get(k).copied()) { Some(k) => self.choose(k), None => self.submit(ctx) } }
        }
    }

    // ---- drawing ----

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let (true, Some(theme)) = (self.is_auto, ctx.system_theme()) { self.dark = theme == egui::Theme::Dark }
        if !look::ready(&ctx, self.dark) { return }
        let l = look::of(self.dark);
        self.receive();
        self.sign();
        if self.out.is_some() { self.painted += 1 } else { self.keys(&ctx) }
        ui.painter().rect_filled(ui.max_rect(), 0.0, l.bg);
        Panel::top("login-top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin { left: 12, right: 16, top: 0, bottom: 0 })).show(ui, |ui| ui.horizontal_centered(|ui| {
            crate::chrome::bar(ui, ui.max_rect());
            if !crate::remote::here() && icon_button(ui, l, icons::ARROW_LEFT, t!("К списку баз Esc"), false).clicked() { self.out = Some(Out::Back) }
            let r = ui.available_rect_before_wrap();
            let w = text(ui, r.left_center(), &self.name, bold(TEXT), l.text, r.width() - 100.0 - crate::chrome::width());
            text(ui, r.left_center() + vec2(w + 8.0, 0.0), t!("Предприятие"), sans(TEXT), l.muted, 100.0);
        }));
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| match &self.state {
            State::Look | State::Work => {
                // most bases answer at once: nothing flashes
                ctx.request_repaint_after(Duration::from_millis(250));
                if matches!(self.state, State::Look) && self.since.elapsed() < Duration::from_millis(250) { return }
                let t = match self.server.as_deref() { Some("") => t!("Подключаюсь к серверу").into(), Some(s) => t!("Подключаюсь к серверу {s}", s), None => t!("Открываю базу").into() };
                middle(ui, 56.0, |ui| { let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover()); spin(ui, r.center(), 32.0, l.muted); ui.add_space(12.0); ui.label(RichText::new(t).font(bold(TEXT))); });
            }
            State::Browser(url) => {
                let (mut stop, mut again) = (false, false);
                middle(ui, 150.0, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                    spin(ui, r.center(), 32.0, l.muted);
                    ui.add_space(12.0);
                    ui.label(RichText::new(if url.is_some() { t!("Войдите в открывшемся браузере") } else { t!("Связываюсь с сервером учётных записей") }).font(bold(TEXT)));
                    ui.add_space(12.0);
                    stop = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
                    if url.is_some() { ui.add_space(4.0); again = look::link(ui, l, icons::REFRESH_CW, t!("Открыть браузер ещё раз")).clicked() }
                });
                let u = url.clone().filter(|_| again);
                if let Some(u) = u { self.browse(u) }
                if stop { self.signing = None; self.form("") }
            }
            State::Off(title, x) => {
                let mut again = false;
                middle(ui, 160.0, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                    icon(ui, r.center(), if self.server.is_some() { icons::SERVER } else { icons::DATABASE }, 32.0, l.muted);
                    ui.add_space(12.0);
                    ui.label(RichText::new(title).font(bold(TEXT)));
                    ui.add_space(12.0);
                    ui.scope(|ui| { ui.set_max_width(480.0f32.min(ui.available_width() - 48.0)); ui.label(RichText::new(x).color(l.muted)) });
                    ui.add_space(12.0);
                    let b = plain_button(ui, l, "", t!("Повторить"), "Enter");
                    if ui.memory(|m| m.focused().is_none()) { b.request_focus() }
                    again = b.clicked();
                });
                if again { self.look(&ctx, None) }
            }
            State::Form | State::Check(_) => self.card(l, ui),
        });
        if let Some(f) = self.focus.take() {
            let n = if f == user_id() { self.user.chars().count() } else { self.password.chars().count() };
            let mut s = TextEditState::load(&ctx, f).unwrap_or_default();
            s.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(n))));
            s.store(&ctx, f);
            ctx.memory_mut(|m| m.request_focus(f));
            ctx.request_repaint();
        }
    }
    fn card(&mut self, l: &Look, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let wait = if let State::Check(n) = self.state { Some(n) } else { None };
        let w = 320.0f32.min(ui.available_width() - 32.0);
        let mut said = vec![];
        if !self.error.is_empty() { said.push((self.error.clone(), l.err)) }
        if self.caps == Some(true) && wait.is_none() { said.push((t!("Включён Caps Lock").into(), l.warn)) }
        let said: Vec<_> = said.into_iter().map(|(t, c)| { let h = ui.painter().layout(t.clone(), sans(13.0), c, w - 22.0).rows.len() as f32 * 19.0; (t, c, h) }).collect();
        let tall = 268.0 + if self.offer.is_some() { 79.0 } else { 0.0 } + said.iter().map(|s| s.2 + 6.0).sum::<f32>();
        let (mut go, mut provider) = (false, false);
        ScrollArea::vertical().id_salt("login").auto_shrink(false).show(ui, |ui| {
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall.max(ui.available_height())), Sense::hover());
            // a little above the middle, as in the mockup, while there is room
            let mut y = all.top() + ((all.height() - 56.0 - tall) / 2.0).max(0.0);
            let x = all.center().x - w / 2.0;
            let mut part = |gap: f32, h: f32| { let r = Rect::from_min_size(pos2(x, y + gap), vec2(w, h)); y += gap + h; r };
            let r = part(0.0, 29.0);
            text(ui, r.left_center(), t!("Вход в базу"), bold(20.0), l.text, w);
            let r = part(2.0, 19.0);
            let place = match self.server.as_deref() { Some("") => t!("сервер PostgreSQL").to_string(), Some(s) => t!("сервер {s}", s), None if std::env::var_os(FAR).is_some() => String::new(), None => t!("на этом компьютере").into() };
            text(ui, r.left_center(), &[self.name.as_str(), &place].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", "), sans(13.0), l.muted, w);

            text(ui, part(34.0, 17.0).left_center(), t!("Пользователь"), sans(SMALL), l.muted, w);
            let field = part(4.0, 36.0);
            frame(ui, l, field, user_id(), false);
            icon(ui, pos2(field.left() + 19.0, field.center().y), icons::USER, 16.0, l.muted);
            let e = ui.put(inner(field, 35.0), edit(&mut self.user, user_id()).interactive(wait.is_none()));
            e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t!("Пользователь")));
            if e.changed() { self.list = Drop { open: true, ..Default::default() } }
            // Tab goes from the name to the password: the list is opened by an arrow
            if mini(ui, l, field, icons::CHEVRON_DOWN, t!("Показать список"), Sense::CLICK).clicked() && wait.is_none() { if self.list.open { self.list.open = false } else { self.unfold() } self.focus = Some(user_id()) }

            text(ui, part(14.0, 17.0).left_center(), t!("Пароль"), sans(SMALL), l.muted, w);
            let secret = part(4.0, 36.0);
            frame(ui, l, secret, password_id(), !self.error.is_empty());
            match wait {
                Some(n) => { let r = inner(secret, 11.0); let g = ui.painter().layout_no_wrap("•".repeat(n.min(64)), sans(TEXT), l.text); ui.painter().with_clip_rect(r).galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, l.text); }
                None => { ui.put(inner(secret, 11.0), edit(&mut self.password, password_id()).password(!self.seen)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, t!("Пароль"))); }
            }
            if mini(ui, l, secret, if self.seen { icons::EYE_OFF } else { icons::EYE }, if self.seen { t!("Скрыть пароль") } else { t!("Показать пароль") }, Sense::click()).clicked() && wait.is_none() { self.seen = !self.seen; self.focus = Some(password_id()) }
            for (t, c, h) in &said {
                let r = part(6.0, *h);
                icon(ui, pos2(r.left() + 8.0, r.top() + 9.0), icons::TRIANGLE_ALERT, 16.0, *c);
                ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 22.0, r.top()), r.max)).layout(Layout::top_down(egui::Align::Min)), |ui| ui.add(Label::new(RichText::new(t).font(sans(13.0)).line_height(Some(19.0)).color(*c)).wrap()));
            }
            go = enter(ui, l, part(20.0, 36.0), wait.is_some());
            if let Some(n) = &self.offer {
                let r = part(12.0, 19.0);
                let g = ui.painter().layout_no_wrap(t!("или").into(), sans(13.0), l.muted);
                let half = (w - g.size().x) / 2.0 - 8.0;
                for x in [r.left()..=r.left() + half, r.right() - half..=r.right()] { ui.painter().hline(x, r.center().y, Stroke::new(1.0, l.line)); }
                ui.painter().galley(r.center() - g.size() / 2.0, g, l.muted);
                provider = organisation(ui, l, part(12.0, 36.0), n, wait.is_none());
            }
            if self.list.open { self.names(l, &ctx, field) }
        });
        if go { self.submit(&ctx) }
        if provider { self.by_provider(&ctx) }
    }
    /// The list under the field; it goes when the person looks elsewhere.
    fn names(&mut self, l: &Look, ctx: &Context, field: Rect) {
        let found = self.found();
        let room = (ctx.content_rect().bottom() - field.bottom() - 12.0).max(76.0);
        // a row cut by the edge says that there are more
        let full = found.len().max(1) as f32 * 32.0;
        let high = full.min(212.0f32.min(room) - 6.0);
        let at = field.left_bottom() + vec2(0.0, 4.0);
        let mut chosen = None;
        let a = egui::Area::new(Id::unique("login-names")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| Frame::NONE.fill(l.side).stroke(Stroke::new(1.0, l.ctl)).corner_radius(8.0).inner_margin(Margin { bottom: if full > high { 0 } else { 4 }, ..Margin::same(4) }).show(ui, |ui| {
            ui.set_width(field.width() - 10.0);
            if found.is_empty() { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover()); text(ui, r.left_center() + vec2(8.0, 0.0), t!("В списке нет. Можно войти по имени."), sans(SMALL), l.muted, r.width() - 16.0); return }
            let mut area = ScrollArea::vertical().id_salt("login-names").max_height(high).min_scrolled_height(high).auto_shrink([false, true]);
            if let (true, Some(k)) = (std::mem::take(&mut self.list.reveal), self.list.at) { let y = k as f32 * 32.0; if y < self.list.top { area = area.vertical_scroll_offset(y) } else if y + 32.0 > self.list.top + high { area = area.vertical_scroll_offset(y + 32.0 - high) } }
            let out = area.show_rows(ui, 32.0, found.len(), |ui, rows| for k in rows {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::CLICK);
                let (u, on) = (&self.users[found[k]], self.list.at == Some(k));
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, u));
                if on || resp.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
                text(ui, pos2(r.left() + 8.0, r.center().y), u, sans(TEXT), l.text, r.width() - 40.0);
                if *u == self.user { icon(ui, pos2(r.right() - 16.0, r.center().y), icons::CHECK, 16.0, l.acc) }
                if resp.clicked() { chosen = Some(found[k]) }
            });
            self.list.top = out.state.clamped_offset().y;
        })).response.rect;
        if let Some(k) = chosen { self.choose(k); ctx.request_repaint(); return }
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
        match pressed {
            // the list scrolls under the pointer, the keyboard stays with the name
            Some(p) if a.contains(p) || field.contains(p) => self.focus = Some(user_id()),
            Some(_) => self.list.open = false,
            None => if self.focus.is_none() && !ctx.input(|i| i.pointer.any_down()) && ctx.memory(|m| m.focused().is_some_and(|f| f != user_id())) { self.list.open = false },
        }
    }
}
/// What a key says about Caps Lock: a letter shows it, the key itself turns what is known.
fn caps(was: Option<bool>, e: &Event, shift: bool) -> Option<bool> {
    match e {
        Event::Text(t) => match t.chars().next_back() { Some(c) if c.is_uppercase() != c.is_lowercase() => Some(c.is_uppercase() != shift), _ => was },
        Event::Key { key: Key::CapsLock, pressed: true, repeat: false, .. } => was.map(|c| !c),
        _ => was,
    }
}
fn middle(ui: &mut Ui, h: f32, f: impl FnOnce(&mut Ui)) { ui.vertical_centered(|ui| { ui.add_space(((ui.available_height() - 80.0 - h) / 2.0).max(8.0)); f(ui) }); }
fn inner(r: Rect, left: f32) -> Rect { Rect::from_min_max(pos2(r.left() + left, r.top() + 2.0), pos2(r.right() - 41.0, r.bottom() - 2.0)) }
fn edit(t: &mut String, id: Id) -> egui::TextEdit<'_> { egui::TextEdit::singleline(t).id(id).frame(Frame::NONE).align(egui::Align2::LEFT_CENTER).desired_width(f32::INFINITY) }
/// The frame of a field; a press anywhere in it puts the keyboard there.
fn frame(ui: &Ui, l: &Look, r: Rect, id: Id, bad: bool) {
    let on = ui.memory(|m| m.has_focus(id));
    if ui.interact(r, id.with("frame"), Sense::CLICK).clicked() { ui.memory_mut(|m| m.request_focus(id)) }
    ui.painter().rect(r, 6.0, l.bg, Stroke::new(1.0, if bad { l.err } else if on { l.acc } else { l.ctl }), StrokeKind::Inside);
}
/// The small button inside a field, at its right.
fn mini(ui: &Ui, l: &Look, field: Rect, i: &str, name: &'static str, sense: Sense) -> Response {
    let r = Rect::from_center_size(pos2(field.right() - 18.0, field.center().y), vec2(30.0, 30.0));
    let resp = ui.interact(r, Id::unique(("login", field.top() as i32, "mini")), sense);
    if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, r.center(), i, 16.0, if resp.hovered() { l.text } else { l.muted });
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.on_hover_text(name)
}
fn enter(ui: &Ui, l: &Look, r: Rect, busy: bool) -> bool {
    let resp = ui.interact(r, Id::unique("login-enter"), if busy { Sense::hover() } else { Sense::click() });
    let white = Color32::WHITE.gamma_multiply(if busy { 0.75 } else { 1.0 });
    ui.painter().rect_filled(r, 6.0, if busy { l.main.gamma_multiply(0.75) } else if resp.hovered() { l.main.lerp_to_gamma(Color32::WHITE, 0.1) } else { l.main });
    let label = if busy { t!("Проверяю пароль") } else { t!("Войти") };
    let g = ui.painter().layout_no_wrap(label.into(), bold(TEXT), white);
    let left = r.center().x - (g.size().x + if busy { 26.0 } else { 0.0 }) / 2.0;
    if busy { spin(ui, pos2(left + 9.0, r.center().y), 18.0, white) }
    ui.painter().galley(pos2(left + if busy { 26.0 } else { 0.0 }, r.center().y - g.size().y / 2.0), g, white);
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.text), StrokeKind::Inside); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, label));
    resp.clicked()
}
/// The second way in. `n`: how the administrator has called the provider.
fn organisation(ui: &Ui, l: &Look, r: Rect, n: &str, free: bool) -> bool {
    let resp = ui.interact(r, Id::unique("login-provider"), if free { Sense::click() } else { Sense::hover() });
    let label = t!("Войти через учётную запись организации");
    ui.painter().rect(r, 6.0, if free && resp.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, l.ctl), StrokeKind::Inside);
    let c = if free { l.text } else { l.muted };
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), c);
    let left = r.center().x - (g.size().x + 26.0) / 2.0;
    icon(ui, pos2(left + 9.0, r.center().y), icons::KEY, 17.0, c);
    ui.painter().galley(pos2(left + 26.0, r.center().y - g.size().y / 2.0), g, c);
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, free, label));
    let resp = if n.is_empty() { resp } else { resp.on_hover_text(n) };
    resp.clicked()
}
/// An icon that turns once in a second.
fn spin(ui: &Ui, at: egui::Pos2, size: f32, color: Color32) {
    let g = ui.painter().layout_no_wrap(icons::REFRESH_CW.into(), egui::FontId::new(size, egui::FontFamily::Name("icons".into())), color);
    let turn = (ui.input(|i| i.time).fract() * std::f64::consts::TAU) as f32;
    let from = egui::emath::Rot2::from_angle(turn) * g.mesh_bounds.center().to_vec2();
    ui.painter().add(egui::epaint::TextShape::new(at - from, g, color).with_angle(turn));
    ui.ctx().request_repaint_after(Duration::from_millis(30));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;
    use registr::interp::Interp;
    use registr::value::Value;
    fn root() -> PathBuf { "../tests/rights".into() }
    /// A base with an administrator who has a password, a manager without one, one who is not in the list and one who is turned off.
    struct Base(PathBuf);
    impl std::ops::Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    impl Base {
        fn new(n: &str) -> Base { let d = std::env::temp_dir().join(format!("registr-login-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Base(d) }
        fn full(n: &str) -> Base {
            let b = Base::new(n);
            Interp::open_as(&root(), &b.data(), Login::Env).unwrap().call_export("Тест.Начать", vec![]).unwrap();
            let Ok(Some(p)) = users::check(&b.data(), "Администратор", "Пароль1") else { panic!() };
            Interp::open_as(&root(), &b.data(), Login::Pass(p)).unwrap().call_export("Код.Пуск", vec![Value::str("П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Поля\"); П.ПоказыватьВСпискеВыбора = Ложь; П.Записать(); П = ПользователиИнформационнойБазы.НайтиПоИмени(\"Кладовщик\"); П.АутентификацияСтандартная = Ложь; П.Записать()")]).unwrap();
            b
        }
        fn data(&self) -> String { self.0.join("б.db").to_string_lossy().into() }
        fn kept(&self) -> PathBuf { self.0.join("users.txt") }
        fn door(&self, me: Option<(&str, &str)>) -> Door { let mut d = Door::at(&Context::default(), self.kept(), root(), &self.data(), "Проба", true, me.map(|m| (m.0.into(), m.1.into()))); d.wait(Duration::from_secs(60)); d }
    }
    fn frame(d: &mut Door, ctx: &Context, events: Vec<Event>) { ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 420.0))), events, focused: true, ..Default::default() }, |ui| d.draw(ui)).textures_delta.clear() }
    fn key(d: &mut Door, ctx: &Context, key: Key) { for pressed in [true, false] { frame(d, ctx, vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]) } for _ in 0..3 { frame(d, ctx, vec![]) } }
    fn text(d: &mut Door, ctx: &Context, t: &str) { frame(d, ctx, vec![Event::Text(t.into())]); frame(d, ctx, vec![]) }
    fn focused(ctx: &Context) -> Option<Id> { ctx.memory(|m| m.focused()) }
    #[test]
    fn a_base_without_users_asks_nothing() {
        let b = Base::new("open");
        assert!(matches!(b.door(None).out, Some(Out::Enter(Login::Env))));
        assert!(!std::path::Path::new(&b.data()).exists());
        // the environment may name someone, there is nobody to compare him with
        assert!(matches!(b.door(Some(("Анна", "x"))).out, Some(Out::Enter(Login::Env))));
        std::fs::write(b.data(), "это не база, а текст, и он длиннее ста байт, чтобы никто не принял его за пустой файл новой базы").unwrap();
        let d = b.door(None);
        assert!(d.out.is_none() && d.broken());
    }
    /// Modules that run at the start may take seconds: one frame says so before them. A configuration without them opens at once.
    #[test]
    fn the_start_of_modules_is_shown() {
        let (b, ctx) = (Base::new("begin"), Context::default());
        let mut d = b.door(None);
        assert!(!d.begins && matches!(d.hold(&ctx, Login::Env), Some(Login::Env)));
        std::fs::create_dir_all(b.0.join("Ext")).unwrap();
        std::fs::write(b.0.join("Ext/ManagedApplicationModule.bsl"), "Процедура ПриНачалеРаботыСистемы()\nКонецПроцедуры").unwrap();
        d.begins = registr::launch::begins(&b.0);
        let mut turns = 0;
        // the first frame has no fonts yet; what the last one painted is on the screen before the work begins
        while { frame(&mut d, &ctx, vec![]); let Some(Out::Enter(who)) = d.out.take() else { panic!() }; d.hold(&ctx, who).is_none() } { turns += 1; assert!(matches!(d.state, State::Work) && turns < 9) }
        assert!(turns >= 2 && d.painted == 0, "{turns}");
        d.fail("нет".into());
        assert!(d.broken());
    }
    #[test]
    fn the_environment_signs_in_without_the_window() {
        let b = Base::full("env");
        assert!(matches!(b.door(Some(("Администратор", "Пароль1"))).out, Some(Out::Enter(Login::Pass(_)))));
        // a wrong one is told as in the window, with the name in the field
        let d = b.door(Some(("Администратор", "нет")));
        assert!(d.out.is_none() && matches!(d.state, State::Form) && d.error == WRONG && d.user == "Администратор" && d.focus == Some(password_id()));
    }
    #[test]
    fn a_user_enters_by_the_keyboard() {
        let b = Base::full("keys");
        let ctx = Context::default();
        let mut d = b.door(None);
        // nobody was here: the name comes first; the list has neither the hidden nor the one turned off
        for _ in 0..4 { frame(&mut d, &ctx, vec![]) }
        assert_eq!((d.users.join(","), focused(&ctx)), ("Администратор,Менеджер,Никто,Сломанный".into(), Some(user_id())));
        key(&mut d, &ctx, Key::Enter);
        assert!(matches!(d.state, State::Form) && focused(&ctx) == Some(user_id()));
        text(&mut d, &ctx, "мен");
        assert!(d.list.open && d.found() == [1]);
        // Esc closes the list and not the window
        key(&mut d, &ctx, Key::Escape);
        assert!(!d.list.open && d.out.is_none() && focused(&ctx) == Some(user_id()));
        key(&mut d, &ctx, Key::ArrowDown);
        assert_eq!((d.list.at, d.found().len()), (Some(0), 4));
        key(&mut d, &ctx, Key::Enter);
        assert_eq!((d.user.as_str(), d.list.open, focused(&ctx)), ("Администратор", false, Some(password_id())));
        text(&mut d, &ctx, "ПАРОЛЬ");
        assert_eq!((d.password.as_str(), d.caps), ("ПАРОЛЬ", Some(true)));
        key(&mut d, &ctx, Key::Enter);
        // the window lives while the password is checked, and the text is gone from the field and from its history
        assert!(matches!(d.state, State::Check(6)) && d.password.is_empty() && !format!("{:?}", TextEditState::load(&ctx, password_id()).unwrap_or_default().undoer()).contains("ПАРОЛЬ"));
        d.wait(Duration::from_secs(60));
        for _ in 0..3 { frame(&mut d, &ctx, vec![]) }
        assert!(d.out.is_none() && d.error == WRONG && focused(&ctx) == Some(password_id()));
        text(&mut d, &ctx, "Пароль1");
        key(&mut d, &ctx, Key::Enter);
        assert!(d.wait(Duration::from_secs(60)));
        let Some(Out::Enter(Login::Pass(p))) = d.out.take() else { panic!() };
        let i = Interp::open_as(&root(), &b.data(), Login::Pass(p)).unwrap();
        d.entered(&i.user_name());
        // the next time only the password is asked for; the file has the name and nothing else
        let mut d = b.door(None);
        assert_eq!((d.user.as_str(), d.focus), ("Администратор", Some(password_id())));
        assert!(!std::fs::read_to_string(b.kept()).unwrap().contains("Пароль"));
        for _ in 0..3 { frame(&mut d, &ctx, vec![]) }
        key(&mut d, &ctx, Key::Escape);
        assert!(matches!(d.out, Some(Out::Back)));
    }
    #[test]
    fn who_is_turned_off_is_not_told_apart() {
        let b = Base::full("off");
        for (n, ok) in [("Кладовщик", false), ("Незнакомец", false), ("поля", true)] {
            let mut d = b.door(None);
            d.user = n.into();
            d.submit(&Context::default());
            d.wait(Duration::from_secs(60));
            assert_eq!((d.out.is_some(), d.error.as_str()), (ok, if ok { "" } else { WRONG }), "{n}");
        }
    }
    #[test]
    fn the_account_of_an_organisation_is_the_second_way_in() {
        let (b, ctx) = (Base::full("idp"), Context::default());
        assert!(b.door(None).offer.is_none());
        let Ok(Some(p)) = users::check(&b.data(), "Администратор", "Пароль1") else { panic!() };
        let i = Interp::open_as(&root(), &b.data(), Login::Pass(p)).unwrap();
        // one that takes a call and never answers, until it goes
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        i.set_provider(Some(&provider::Provider { issuer: format!("http://{}", silent.local_addr().unwrap()), client: "registr".into(), name: "Почта".into(), mail: true, secret: false }), None).unwrap();
        drop(i);
        let mut d = b.door(None);
        assert_eq!(d.offer.as_deref(), Some("Почта"));
        d.password = "начато".into();
        for _ in 0..3 { frame(&mut d, &ctx, vec![]) }
        d.by_provider(&ctx);
        assert!(matches!(d.state, State::Browser(None)) && d.password.is_empty());
        // Esc goes back to the names, not to the list of bases
        key(&mut d, &ctx, Key::Escape);
        assert!(d.out.is_none() && d.signing.is_none() && matches!(d.state, State::Form));
        drop(silent);
        d.by_provider(&ctx);
        for _ in 0..600 { if d.signing.is_none() { break } frame(&mut d, &ctx, vec![]); std::thread::sleep(Duration::from_millis(20)) }
        assert!(d.out.is_none() && matches!(d.state, State::Form) && !d.error.is_empty());
    }
    #[test]
    fn a_silent_server_is_named_and_asked_again() {
        assert_eq!([host("/а/б.db"), host("postgres://u:p@office:5432/x"), host("postgres://office/x"), host("postgres:///x")], [None, Some("office".into()), Some("office".into()), Some("".into())]);
        let ctx = Context::default();
        // nobody listens at this port
        let mut d = Door::at(&ctx, "/нет/users.txt".into(), root(), "postgres://u:тайна@127.0.0.1:1/x", "Проба", true, None);
        d.wait(Duration::from_secs(60));
        let State::Off(t, x) = &d.state else { panic!() };
        assert!(t == "Сервер 127.0.0.1 не отвечает" && !x.contains("тайна") && !d.broken());
        for _ in 0..4 { frame(&mut d, &ctx, vec![]) }
        key(&mut d, &ctx, Key::Enter);
        assert!(matches!(d.state, State::Look) || d.news.is_none());
        key(&mut d, &ctx, Key::Escape);
        assert!(matches!(d.out, Some(Out::Back)));
    }
    #[test]
    fn letters_tell_about_caps_lock() {
        let t = |s: &str| Event::Text(s.into());
        let k = Event::Key { key: Key::CapsLock, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        assert_eq!([caps(None, &t("а"), false), caps(None, &t("А"), false), caps(None, &t("А"), true), caps(None, &t("а"), true), caps(None, &t("1"), false), caps(None, &k, false), caps(Some(true), &k, false)], [Some(false), Some(true), Some(false), Some(true), None, None, Some(false)]);
    }
}
