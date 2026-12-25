//! Trial window on iced. Nothing here knows the configuration: sections, lists and forms come from its metadata.
use iced::border::{rounded, Border};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::{button, checkbox, column, container, mouse_area, operation, pick_list, row, scrollable, space, text, text_input};
use iced::{font, Alignment, Color, Element, Font, Length, Subscription, Task, Theme};
use registr::interp::Interp;
use registr::login::{SignIn, Start};
use registr::meta::{Field, Kind};
use registr::ui::{balance, label, list, sections, title, Cell, Choice, Edit, Form, Table, LIMIT};

const FONT: Font = Font::with_name("Inter");
const BOLD: Font = Font { weight: font::Weight::Semibold, ..FONT };

/// The name of a base for the screen: the password of an address must not get there.
fn shown(base: &str) -> String { if base.contains("://") { "PostgreSQL".into() } else { base.rsplit('/').next().unwrap_or(base).to_string() } }

/// The screen of entry, then the window of work.
enum Root { Gate(Gate), App(App) }
/// A base with users asks who works. The state is `registr::login::SignIn`; this only draws it.
struct Gate { sign: Box<SignIn>, base: String, dark: bool, /** The password is seen as letters. */ shown: bool }
enum Page { List(usize, Table), Balance(usize, Table), Form(Box<Form>) }
struct App { i: Interp, base: String, page: Page, find: String, dark: bool, note: String, leave: bool }

#[derive(Clone, Debug)]
enum Msg {
    Go(usize), Refresh, Find(String), Select(usize), Open, Create, Theme,
    Field(usize, Edit), Cell(usize, usize, usize, Edit), AddRow(usize), DelRow(usize, usize),
    Write(bool), Close, Leave(bool), Key(Key, keyboard::Modifiers),
    /// The screen of entry: the fields, a name from the list, the try, the letters of the password.
    Name(String), Password(String), Pick(String), Enter, Reveal,
}

impl Root {
    fn new(cfg: &str, base: &str) -> Result<Root, String> {
        match SignIn::start(std::path::Path::new(cfg), base)? {
            Start::Open(i) => App::with(i, base).map(Root::App),
            Start::Ask(sign) => Ok(Root::Gate(Gate { sign, base: base.into(), dark: false, shown: false })),
        }
    }
    fn update(&mut self, m: Msg) -> Task<Msg> {
        let Root::Gate(g) = self else { if let Root::App(a) = self { return a.update(m) } return Task::none() };
        match m {
            Msg::Name(s) => g.sign.name = s,
            Msg::Password(s) => g.sign.password = s,
            Msg::Pick(n) => { g.sign.name = n; return operation::focus("password") }
            Msg::Reveal => g.shown = !g.shown,
            Msg::Theme => g.dark = !g.dark,
            Msg::Key(Key::Named(Named::Tab), m) => return if m.shift() { operation::focus_previous() } else { operation::focus_next() },
            Msg::Key(Key::Named(Named::Escape), _) => return iced::exit(),
            Msg::Enter if g.sign.ready() => {
                // the password goes to the base and is gone; a wrong one is told under the field and the cursor is back in it
                let Some(i) = g.sign.enter() else { return operation::focus("password") };
                match App::with(i, &g.base) { Ok(mut a) => { a.dark = g.dark; *self = Root::App(a) } Err(x) => g.sign.error = x }
            }
            _ => {}
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Msg> { match self { Root::Gate(g) => g.view(), Root::App(a) => a.view() } }
    fn theme(&self) -> Theme {
        let c = Pal::of(match self { Root::Gate(g) => g.dark, Root::App(a) => a.dark });
        Theme::custom("Registr", iced::theme::Palette { background: c.bg, text: c.text, primary: c.pri, success: c.ok, warning: c.accent, danger: c.bad })
    }
    fn keys(&self) -> Subscription<Msg> {
        keyboard::listen().filter_map(|e| if let keyboard::Event::KeyPressed { key, modifiers, .. } = e { Some(Msg::Key(key, modifiers)) } else { None })
    }
}
impl Gate {
    fn view(&self) -> Element<'_, Msg> {
        let c = Pal::of(self.dark);
        let s = &self.sign;
        let mut col = column![
            text(shown(&self.base)).size(20).font(BOLD),
            text("В базе есть пользователи. Кто работает?").size(14).color(c.muted),
            space().height(8),
            text("Имя пользователя").size(12).color(c.muted),
            text_input("Как записано в базе", &s.name).id("name").on_input(Msg::Name).on_submit(Msg::Enter).size(14).padding([6, 8]).style(move |_, st| input(c, st, false)),
        ].spacing(6);
        let offered = s.offered();
        if !offered.is_empty() {
            let mut names = column![].spacing(0);
            for n in offered {
                names = names.push(button(text(n).size(14)).padding([6, 8]).width(Length::Fill).on_press(Msg::Pick(n.into())).style(move |_, st| button::Style {
                    background: if st == button::Status::Hovered { Some(c.sel.into()) } else { None }, text_color: c.text, border: rounded(4), ..Default::default() }));
            }
            col = col.push(scrollable(names).height(Length::Fixed(132.0)));
        }
        col = col.push(space().height(8)).push(text("Пароль").size(12).color(c.muted)).push(row![
            text_input("Пусто, если пароля нет", &s.password).id("password").secure(!self.shown).on_input(Msg::Password).on_submit(Msg::Enter).size(14).padding([6, 8]).style(move |_, st| input(c, st, false)),
            btn(c, if self.shown { "Скрыть" } else { "Показать" }, "", Msg::Reveal, false),
        ].spacing(8).align_y(Alignment::Center));
        if !s.error.is_empty() { col = col.push(space().height(4)).push(text(&s.error).size(14).color(c.bad)); }
        if s.failed >= 3 { col = col.push(text("Имя и пароль проверяет администратор базы").size(12).color(c.muted)); }
        let go = button(text("Войти").size(14).font(BOLD)).padding([5, 12]).on_press_maybe(s.ready().then_some(Msg::Enter)).style(move |_, st| {
            let on = !matches!(st, button::Status::Disabled);
            button::Style { background: Some(if on { c.pri } else { c.s2 }.into()), text_color: if on { c.on } else { c.muted }, border: Border { color: if on { c.pri } else { c.ctl }, width: 1.0, radius: 4.into() }, ..Default::default() }
        });
        col = col.push(space().height(12)).push(row![go, btn(c, "Выйти", "Esc", Msg::Key(Key::Named(Named::Escape), keyboard::Modifiers::empty()), false), space::horizontal(), btn(c, if self.dark { "Светлая тема" } else { "Тёмная тема" }, "", Msg::Theme, false)].spacing(8));
        container(container(col).width(400).padding(24).style(move |_| container::Style { background: Some(c.surface.into()), border: Border { color: c.border, width: 1.0, radius: 8.into() }, ..Default::default() }))
            .width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::Center).style(move |_| fill(c.bg)).into()
    }
}

impl App {
    /// `i`: the base, open for the user who works.
    fn with(i: Interp, base: &str) -> Result<App, String> {
        let first = i.cfg.objects.iter().position(|o| o.kind == Kind::Document).or(i.cfg.objects.iter().position(|o| o.kind == Kind::Catalog)).ok_or("В конфигурации нет документов и справочников")?;
        let t = list(&i, first)?;
        let user = i.user_name();
        let base = if user.is_empty() { shown(base) } else { format!("{}, {user}", shown(base)) };
        Ok(App { i, base, page: Page::List(first, t), find: String::new(), dark: false, note: String::new(), leave: false })
    }
    fn go(&mut self, m: usize) {
        let k = self.i.cfg.objects[m].kind;
        let r = if matches!(k, Kind::Accum | Kind::Ledger) { balance(&self.i, m).map(|t| Page::Balance(m, t)) } else { list(&self.i, m).map(|t| Page::List(m, t)) };
        match r { Ok(p) => { self.page = p; self.note.clear() } Err(x) => self.note = x }
        self.leave = false;
    }
    fn open(&mut self, m: usize, id: Option<[u8; 16]>) -> Task<Msg> {
        match Form::open(&self.i, m, id) { Ok(f) => { self.page = Page::Form(f.into()); self.note.clear(); return operation::focus("0") } Err(x) => self.note = x }
        Task::none()
    }
    fn update(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::Go(m) => {
                if let Page::Form(f) = &self.page { if f.changed { self.leave = true; return Task::none(); } }
                self.find.clear();
                self.go(m);
            }
            Msg::Refresh => if let Page::List(m, _) | Page::Balance(m, _) = self.page { self.go(m) },
            Msg::Find(s) => self.find = s,
            Msg::Select(k) => if let Page::List(_, t) = &mut self.page { t.sel = k },
            Msg::Open => if let Page::List(m, t) = &self.page { if let Some(Some(id)) = t.ids.get(t.sel) { return self.open(*m, Some(*id)); } },
            Msg::Create => if let Page::List(m, _) = self.page { return self.open(m, None); },
            Msg::Theme => self.dark = !self.dark,
            Msg::Field(k, e) => if let Page::Form(f) = &mut self.page { f.cells[k] = Cell { edit: e, bad: false }; f.changed = true },
            Msg::Cell(t, r, k, e) => if let Page::Form(f) = &mut self.page { f.tabs[t].rows[r][k] = Cell { edit: e, bad: false }; f.changed = true },
            Msg::AddRow(t) => if let Page::Form(f) = &mut self.page { f.add_row(t); f.changed = true },
            Msg::DelRow(t, r) => if let Page::Form(f) = &mut self.page { f.tabs[t].rows.remove(r); f.changed = true },
            Msg::Write(post) => if let Page::Form(f) = &mut self.page {
                let doc = self.i.cfg.objects[f.meta].kind == Kind::Document;
                let mode = if !doc { None } else if post || f.posted { Some("Проведение") } else { Some("Запись") };
                if f.write(&self.i, mode) {
                    let name = title(&self.i, f.meta);
                    let m = f.meta;
                    if post && f.error.is_none() { self.go(m); }
                    self.note = format!("{name}: {}", if mode == Some("Проведение") { "проведено" } else { "записано" });
                } else { self.note.clear() }
            },
            Msg::Close => match &self.page {
                Page::Form(f) if f.changed => self.leave = true,
                Page::Form(f) => { let m = f.meta; self.go(m) }
                _ => self.find.clear(),
            },
            Msg::Leave(yes) => { self.leave = false; if yes { if let Page::Form(f) = &self.page { let m = f.meta; self.go(m) } } }
            Msg::Key(k, m) => return self.key(k, m),
            Msg::Name(_) | Msg::Password(_) | Msg::Pick(_) | Msg::Enter | Msg::Reveal => {}
        }
        Task::none()
    }
    fn key(&mut self, k: Key, m: keyboard::Modifiers) -> Task<Msg> {
        let form = matches!(self.page, Page::Form(_));
        // by the Russian layout too: Ctrl+S is Ctrl+Ы there
        let c = if let Key::Character(c) = &k { c.to_lowercase() } else { String::new() };
        match (&k, m.command()) {
            (Key::Named(Named::Tab), _) => if m.shift() { operation::focus_previous() } else { operation::focus_next() },
            (Key::Named(Named::Enter), true) if form => self.update(Msg::Write(true)),
            (_, true) if form && matches!(c.as_str(), "s" | "ы") => self.update(Msg::Write(false)),
            (_, true) if matches!(c.as_str(), "f" | "а") => operation::focus("find"),
            (Key::Named(Named::Insert), _) => self.update(if form { Msg::AddRow(0) } else { Msg::Create }),
            (Key::Named(Named::F5), _) => self.update(Msg::Refresh),
            (Key::Named(Named::Escape), _) => self.update(if self.leave { Msg::Leave(false) } else { Msg::Close }),
            (Key::Named(Named::Enter), false) if !form => self.update(Msg::Open),
            (Key::Named(n @ (Named::ArrowDown | Named::ArrowUp)), _) => { if let Page::List(_, t) = &mut self.page { t.sel = if *n == Named::ArrowUp { t.sel.saturating_sub(1) } else { (t.sel + 1).min(t.rows.len().saturating_sub(1)) }; } Task::none() }
            _ => Task::none(),
        }
    }

    // ---- view
    fn view(&self) -> Element<'_, Msg> {
        let c = Pal::of(self.dark);
        let head = container(row![
            text("Registr").size(16).font(BOLD).width(176),
            text_input("Поиск в списке, Ctrl+F", &self.find).id("find").on_input(Msg::Find).size(14).padding([6, 8]).width(400).style(move |_, s| input(c, s, false)),
            space::horizontal(),
            btn(c, if self.dark { "Светлая тема" } else { "Тёмная тема" }, "", Msg::Theme, false),
        ].spacing(16).align_y(Alignment::Center)).padding([0, 16]).height(48).align_y(Alignment::Center).width(Length::Fill).style(move |_| fill(c.surface));
        let here = match &self.page { Page::List(m, _) | Page::Balance(m, _) => *m, Page::Form(f) => f.meta };
        let mut nav = column![].spacing(0);
        for (name, items) in sections(&self.i) {
            nav = nav.push(container(text(name).size(12).font(BOLD).color(c.muted)).padding(iced::Padding { top: 12.0, right: 8.0, bottom: 4.0, left: 8.0 }));
            for m in items {
                let on = m == here;
                nav = nav.push(button(text(title(&self.i, m)).size(14).font(if on { BOLD } else { FONT })).padding([6, 8]).width(Length::Fill).on_press(Msg::Go(m)).style(move |_, s| button::Style {
                    background: if on || s == button::Status::Hovered { Some(c.sel.into()) } else { None }, text_color: c.text, border: rounded(4), ..Default::default() }));
            }
        }
        let nav = container(scrollable(nav)).padding([0, 8]).width(208).height(Length::Fill).style(move |_| fill(c.s2));
        let body = match &self.page {
            Page::List(_, t) => self.table(c, t, true),
            Page::Balance(_, t) => self.table(c, t, false),
            Page::Form(f) => self.form(c, f),
        };
        let foot = container(row![text(format!("База: {}", self.base)).size(12).color(c.ok), text(&self.note).size(12).color(c.muted)].spacing(24)).padding([0, 16]).height(32).align_y(Alignment::Center).width(Length::Fill).style(move |_| fill(c.surface));
        column![head, line(c), row![nav, container(body).padding([16, 24]).width(Length::Fill).height(Length::Fill)].height(Length::Fill), line(c), foot].into()
    }
    fn table<'a>(&'a self, c: Pal, t: &'a Table, edit: bool) -> Element<'a, Msg> {
        let mut bar = row![].spacing(8);
        if edit { bar = bar.push(btn(c, "Создать", "Ins", Msg::Create, true)).push(btn(c, "Открыть", "Enter", Msg::Open, false)); }
        bar = bar.push(btn(c, "Обновить", "F5", Msg::Refresh, false));
        let need = self.find.trim().to_lowercase();
        let shown: Vec<usize> = (0..t.rows.len()).filter(|k| need.is_empty() || t.rows[*k].iter().any(|x| x.to_lowercase().contains(&need))).collect();
        let head = strip(c, t.head.iter().map(|(h, n)| cell(text(h).size(14).font(BOLD).into(), *n)).collect(), c.s2);
        let mut rows = column![];
        for k in &shown {
            let r = strip(c, t.rows[*k].iter().zip(&t.head).map(|(x, h)| cell(text(x).size(14).wrapping(text::Wrapping::None).into(), h.1)).collect(), if edit && *k == t.sel { c.sel } else { c.surface });
            rows = rows.push(if edit { Element::from(mouse_area(r).on_press(Msg::Select(*k)).on_double_click(Msg::Open)) } else { r });
        }
        if shown.is_empty() {
            let (a, b) = if need.is_empty() { ("Пока ничего нет", if edit { "Нажмите «Создать»" } else { "Проведите документ, и остатки появятся здесь" }) } else { ("Ничего не найдено", "Измените текст поиска или нажмите Esc") };
            rows = rows.push(container(column![text(a).size(14).font(BOLD), text(b).size(14).color(c.muted)].spacing(4)).padding(24));
        }
        let mut col = column![text(&t.title).size(20).font(BOLD), bar.wrap(), column![head, scrollable(rows).height(Length::Fill)].height(Length::Fill)].spacing(12);
        if t.cut { col = col.push(text(format!("Показаны первые {LIMIT} строк")).size(12).color(c.muted)); }
        col.into()
    }
    fn form<'a>(&'a self, c: Pal, f: &'a Form) -> Element<'a, Msg> {
        let doc = self.i.cfg.objects[f.meta].kind == Kind::Document;
        let state = if !f.saved { "новый" } else if f.posted { "проведён" } else { "записан" };
        let mut bar = row![].spacing(8);
        bar = if doc { bar.push(btn(c, "Провести и закрыть", "Ctrl+Enter", Msg::Write(true), true)).push(btn(c, "Записать", "Ctrl+S", Msg::Write(false), false)) }
            else { bar.push(btn(c, "Записать и закрыть", "Ctrl+Enter", Msg::Write(true), true)).push(btn(c, "Записать", "Ctrl+S", Msg::Write(false), false)) };
        bar = bar.push(btn(c, "Закрыть", "Esc", Msg::Close, false));
        let mut col = column![text(format!("{} ({state}{})", title(&self.i, f.meta), if f.changed { ", изменён" } else { "" })).size(20).font(BOLD), bar.wrap()].spacing(16);
        if self.leave {
            col = col.push(banner(c, row![text("Изменения не записаны. Закрыть форму без них?").size(14).width(Length::Fill), btn(c, "Закрыть без записи", "", Msg::Leave(true), false), btn(c, "Продолжить", "Esc", Msg::Leave(false), false)].spacing(8).align_y(Alignment::Center).into()));
        }
        if let Some((t, m)) = &f.error {
            col = col.push(banner(c, column![text(t).size(14).font(BOLD).color(c.bad), text(m.join("\n")).size(14)].spacing(4).into()));
        }
        // fields by two in a row, as in the approved mockup
        let mut grid = column![].spacing(8);
        for pair in (0..f.fields.len()).collect::<Vec<_>>().chunks(2) {
            let mut r = row![].spacing(12).align_y(Alignment::Center);
            for k in pair {
                let x = &f.fields[*k];
                let empty = if !f.saved && matches!(x.low.as_str(), "номер" | "код") { "Присвоится при записи" } else { "" };
                r = r.push(text(label(&x.name)).size(14).color(c.muted).width(104)).push(container(editor(c, f, x, &f.cells[*k], empty, k.to_string(), { let k = *k; move |e| Msg::Field(k, e) })).width(280));
            }
            grid = grid.push(r);
        }
        col = col.push(grid);
        for (n, t) in f.tabs.iter().enumerate() {
            let name = label(&self.i.cfg.objects[f.meta].tabs[t.index].name);
            let mut head = vec![number(text("№").size(14).font(BOLD).into())];
            head.extend(t.fields.iter().map(|x| cell(text(label(&x.name)).size(14).font(BOLD).into(), x.ty.num.is_some())));
            head.push(space().width(Length::Fill).into());
            let mut rows = column![strip(c, head, c.s2)];
            for (r, cells) in t.rows.iter().enumerate() {
                let mut line = vec![number(text(r + 1).size(14).into())];
                for (k, (x, y)) in t.fields.iter().zip(cells).enumerate() { line.push(editor(c, f, x, y, "", format!("{n}.{r}.{k}"), move |e| Msg::Cell(n, r, k, e))); }
                line.push(container(btn(c, "Удалить", "", Msg::DelRow(n, r), false)).width(Length::Fill).align_x(Alignment::End).into());
                rows = rows.push(strip(c, line, c.surface));
            }
            col = col.push(row![text(name).size(16).font(BOLD), btn(c, "Добавить строку", "Ins", Msg::AddRow(n), false)].spacing(16).align_y(Alignment::Center)).push(rows);
        }
        scrollable(col).into()
    }
}

// ---- looks: the colours of the mockup
#[derive(Clone, Copy)]
struct Pal { bg: Color, surface: Color, s2: Color, text: Color, muted: Color, border: Color, ctl: Color, pri: Color, on: Color, sel: Color, bad: Color, badbg: Color, ok: Color, accent: Color }
impl Pal {
    fn of(dark: bool) -> Pal {
        let h = |x: u32| Color::from_rgb8((x >> 16) as u8, (x >> 8) as u8, x as u8);
        if dark { Pal { bg: h(0x161a19), surface: h(0x1e2322), s2: h(0x252b2a), text: h(0xe3e8e6), muted: h(0xa2afaa), border: h(0x37403d), ctl: h(0x7c8a85), pri: h(0x6cc7b6), on: h(0x0d2320), sel: h(0x24403b), bad: h(0xff9a90), badbg: h(0x3b2220), ok: h(0x7fd19c), accent: h(0xe39a1f) } }
        else { Pal { bg: h(0xeef1f0), surface: h(0xffffff), s2: h(0xf5f7f6), text: h(0x1b2422), muted: h(0x55625e), border: h(0xcfd7d4), ctl: h(0x7d8b86), pri: h(0x0b6b5d), on: h(0xffffff), sel: h(0xdcebe7), bad: h(0xb3261e), badbg: h(0xfcebe9), ok: h(0x1c6b3a), accent: h(0xe39a1f) } }
    }
}
fn fill(c: Color) -> container::Style { container::Style { background: Some(c.into()), ..Default::default() } }
fn line<'a>(c: Pal) -> Element<'a, Msg> { container(space()).height(1).width(Length::Fill).style(move |_| fill(c.border)).into() }
fn strip<'a>(c: Pal, cells: Vec<Element<'a, Msg>>, bg: Color) -> Element<'a, Msg> {
    column![container(row(cells).spacing(24).align_y(Alignment::Center)).padding([0, 12]).height(36).align_y(Alignment::Center).width(Length::Fill).style(move |_| fill(bg)), line(c)].into()
}
fn cell<'a>(e: Element<'a, Msg>, right: bool) -> Element<'a, Msg> { container(e).width(Length::Fill).align_x(if right { Alignment::End } else { Alignment::Start }).clip(true).into() }
fn number<'a>(e: Element<'a, Msg>) -> Element<'a, Msg> { container(e).width(32).align_x(Alignment::End).into() }
fn banner<'a>(c: Pal, e: Element<'a, Msg>) -> Element<'a, Msg> {
    container(e).padding([12, 16]).width(Length::Fill).style(move |_| container::Style { background: Some(c.badbg.into()), border: Border { color: c.bad, width: 1.0, radius: 4.into() }, ..Default::default() }).into()
}
fn btn<'a>(c: Pal, t: &'a str, key: &'a str, m: Msg, primary: bool) -> Element<'a, Msg> {
    let mut r = row![text(t).size(14).font(if primary { BOLD } else { FONT })].spacing(6).align_y(Alignment::Center);
    if !key.is_empty() { r = r.push(text(key).size(12)); }
    button(r).padding([5, 12]).on_press(m).style(move |_, s| {
        let (bg, fg, b) = if primary { (c.pri, c.on, c.pri) } else { (c.surface, c.text, c.ctl) };
        let bg = match s { button::Status::Hovered if primary => Color { a: 0.9, ..bg }, button::Status::Hovered => c.s2, button::Status::Pressed if !primary => c.sel, _ => bg };
        button::Style { background: Some(bg.into()), text_color: fg, border: Border { color: b, width: 1.0, radius: 4.into() }, ..Default::default() }
    }).into()
}
fn input(c: Pal, s: text_input::Status, bad: bool) -> text_input::Style {
    let focus = matches!(s, text_input::Status::Focused { .. });
    text_input::Style { background: c.surface.into(), border: Border { color: if bad { c.bad } else if focus { c.pri } else { c.ctl }, width: if bad || focus { 2.0 } else { 1.0 }, radius: 4.into() }, icon: c.muted, placeholder: c.muted, value: c.text, selection: c.sel }
}
fn editor<'a>(c: Pal, f: &'a Form, x: &'a Field, v: &'a Cell, empty: &'a str, id: String, m: impl Fn(Edit) -> Msg + 'a) -> Element<'a, Msg> {
    match &v.edit {
        Edit::Text(s) => {
            let bad = v.bad;
            let e = text_input(empty, s).id(iced::widget::Id::from(id)).on_input(move |s| m(Edit::Text(s))).size(14).padding([4, 8]).style(move |_, s| input(c, s, bad));
            if x.ty.num.is_some() { e.align_x(Alignment::End) } else { e }.into()
        }
        Edit::Flag(b) => checkbox(*b).on_toggle(move |b| m(Edit::Flag(b))).into(),
        Edit::Pick(s) => pick_list(f.options(x), s.clone(), move |s: Choice| m(Edit::Pick(Some(s)))).placeholder("Выберите").text_size(14).padding([4, 8]).width(Length::Fill)
            .style(move |_, _| pick_list::Style { text_color: c.text, placeholder_color: c.muted, handle_color: c.muted, background: c.surface.into(), border: Border { color: c.ctl, width: 1.0, radius: 4.into() } }).into(),
    }
}

fn main() -> iced::Result {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [cfg, base] = &a[..] else { eprintln!("registr-iced <конфигурация> <база>"); std::process::exit(2) };
    // opened once: a second one would knock at the debugger again
    let root = Root::new(cfg, base).unwrap_or_else(|x| { eprintln!("{x}"); std::process::exit(1) });
    let gate = matches!(root, Root::Gate(_));
    let root = std::cell::RefCell::new(Some(root));
    iced::application(move || (root.take().expect("the window starts once"), if gate { operation::focus("name") } else { Task::none() }), Root::update, Root::view)
        .title("Registr").theme(Root::theme).subscription(Root::keys).default_font(FONT)
        .window(iced::window::Settings { size: (1280.0, 720.0).into(), min_size: Some((800.0, 480.0).into()), ..Default::default() }).run()
}
