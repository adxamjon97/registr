//! What is around the page: tabs and the buttons of the window above, the way to a page in its heading, settings below on the left. The mockup is `docs/oyna.html`.
use registr::tr::{self, tr};
use super::*;
use crate::bases::Bases;
use crate::chrome;
use eframe::egui::{Popup, PointerButton, Rect, Response};
use std::time::Duration;

/// Everything of one tab. The one that is seen lies in `Work` itself, its place in `tabs` is empty.
#[derive(Default)]
pub(super) struct Place {
    pub page: Page, pub over: Vec<Managed>, pub under: Vec<Waits>, pub find: String, pub back: Option<Box<Window>>, pub all: bool, pub section: usize,
    pub preview: Option<Preview>, pub pdf: Option<PaperView>, pub paper: Option<(Rc<registr::objects::Obj>, String)>, pub uses: Option<Uses>,
    /// What the bar shows of it while it is not seen.
    pub face: Face,
}
impl Place {
    pub fn is_empty(&self) -> bool { matches!(self.page, Page::Start) && self.over.is_empty() && self.under.is_empty() && self.paper.is_none() && self.pdf.is_none() && self.preview.is_none() }
}
#[derive(Default, Clone)]
pub(super) struct Face { pub icon: &'static str, /** The way to what is open, from the list on. */ pub names: Vec<String>, pub dirty: bool, /** The section it belongs to. */ root: usize }
/// A thing that was opened: what it is, its name, when. A report has no number, only zeros.
pub(super) type Recent = (Obj, String, i64);
/// Menus below on the left that a key opens.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu { Recent, Settings }
const RECENT: usize = 20;
/// Nothing is open.
const NOWHERE: usize = usize::MAX;

/// What a person chose for the window itself.
#[derive(Clone, Copy, PartialEq)]
pub struct Taste { /** The program does not start anew when a module is saved. */ pub stale: bool, /** Things open in windows of their own. */ pub apart: bool, /** As the system says. */ pub auto: bool, pub zoom: f32, /** Sections have names, not only pictures. */ pub names: bool, /** Signs of ours instead of pictures of the configuration. */ pub signs: bool, /** The code of the language of the window; empty: that of the user, else of the system. */ pub lang: &'static str, /** The configurator says nothing of the style of code. */ pub unstyled: bool, /** What its editor shows. */ pub sight: crate::sight::Sight }
impl Default for Taste { fn default() -> Taste { Taste { stale: false, apart: false, auto: false, zoom: 1.0, names: false, signs: false, lang: "", unstyled: false, sight: Default::default() } } }

const KEYS: [(&str, &[(&str, &str)]); 6] = words!([
    ("Список", &[("Ctrl+F, Alt+F", "Найти"), ("Ctrl+Alt+F", "Найти по этому значению"), ("Ctrl+Q", "Отменить поиск"), ("Enter", "Открыть"), ("F2", "Изменить"), ("Ins", "Создать"), ("F9", "Скопировать"), ("Ctrl+F9", "Создать папку"), ("Del", "Пометить на удаление"), ("F5", "Обновить"), ("Ctrl+A", "Выделить всё"), ("Ctrl+C", "Копировать строки"), ("Ctrl+P", "Печать списка")]),
    ("Строки таблицы", &[("Ins", "Добавить"), ("F9", "Скопировать"), ("F2, Enter", "В ячейку"), ("Esc", "Из ячейки к строке"), ("Del", "Удалить"), ("Ctrl+Shift+↑ ↓", "Передвинуть строку"), ("Ctrl+щелчок", "Выделить ещё строку"), ("Shift+щелчок", "Выделить до строки"), ("Ctrl+A", "Выделить всё"), ("Ctrl+C", "Копировать строки"), ("Ctrl+V, Shift+Ins", "Вставить, и из Excel"), ("Ctrl+Z", "Отменить вставку")]),
    ("Форма", &[("Ctrl+Enter", "Записать (провести) и закрыть"), ("Ctrl+S", "Записать"), ("Esc", "На шаг назад")]),
    ("Поле", &[("F4", "Выбрать"), ("Shift+F4", "Очистить"), ("Ctrl+Shift+F4", "Открыть значение"), ("F8", "Создать новое"), ("Shift+F10", "Меню")]),
    ("Вкладки", &[("Ctrl+T", "Новая вкладка"), ("Ctrl+W, Ctrl+F4", "Закрыть вкладку"), ("Ctrl+Tab", "Следующая вкладка"), ("Ctrl+Shift+Tab", "Предыдущая вкладка"), ("Ctrl+1 … 9", "Вкладка по номеру"), ("Ctrl+щелчок", "Раздел в новой вкладке"), ("Колесо мыши", "Строка в новой вкладке")]),
    ("Окно", &[("Shift+F11", "Перейти по ссылке"), ("Ctrl+E", "Недавно открытое"), ("Ctrl+I", "Помощник"), ("Ctrl+,", "Настройки"), ("F1", "Клавиши")]),
]);

impl Work {
    // ---- what is open
    fn page_name(&self, p: &Page) -> String {
        match p {
            Page::Start => match &self.paper { Some((_, t)) if !t.is_empty() => t.clone(), _ => t!("Новая вкладка").into() },
            Page::List(x) => if x.choosing.is_some() { t!("Выбор: {title}", title = x.feed.title) } else { x.feed.title.clone() },
            Page::Balance(_, t) => t.title.clone(),
            Page::Own(_, w) => self.i.form_title(&w.f),
            Page::Report(w) => w.title().into(),
            Page::Access(_) => t!("Настройки базы").into(),
            Page::Home(_) => t!("Начальная страница").into(),
            Page::Log(_) => t!("Журнал").into(),
            Page::Contact(_) => t!("Обратная связь и центр").into(),
            Page::Devices(_) => t!("Устройства").into(),
            Page::Running(x) => x.title().into(),
            Page::Form(f) => form_name(&self.i, f),
        }
    }
    /// The names of everything that is open one over another, the last one is seen.
    pub(super) fn names(&self) -> Vec<String> {
        let mut v = vec![];
        let mut put = |p: &Page, over: &[Managed], first: bool| {
            // a thing was opened from its list or from a report, the other one is not kept
            if let (Page::Form(f), true) = (p, first) { if self.i.cfg.objects[f.meta].kind != Kind::Constant { v.push(match &self.back { Some(w) => w.title().to_string(), None => title(&self.i, f.meta) }) } }
            // a form of the configuration opened from a field has nothing under it
            if !matches!(p, Page::Start) || over.is_empty() { v.push(self.page_name(p)) }
            v.extend(over.iter().map(|w| self.i.form_title(&w.f)));
        };
        for (n, w) in self.under.iter().enumerate() { put(&w.page, &w.over, n == 0) }
        put(&self.page, &self.over, self.under.is_empty());
        v
    }
    /// The names before the last one: the way back.
    pub(super) fn trail(&self) -> look::Trail { let mut names = self.names(); names.pop(); look::Trail { names, to: None } }
    fn root(&self) -> usize {
        let p = self.under.first().map_or(&self.page, |w| &w.page);
        match (p, &self.back) { (Page::Form(_), Some(w)) => w.meta(), (Page::Start, _) => match self.over.first().and_then(|w| self.i.main_value(&w.f).ok()).and_then(|v| if let Value::Obj(o) = &v { if let registr::objects::Obj::Data(d) = &**o { Some(d.meta) } else { None } } else { None }) { Some(m) => m, None => NOWHERE }, _ => meta_of(p) }
    }
    /// Nothing is being typed or asked: the program may be started anew at night.
    pub fn may_start_anew(&self) -> bool { self.free() && self.over.is_empty() && self.under.is_empty() && self.tabs.iter().all(|tab| !tab.face.dirty && tab.over.is_empty()) && !self.dirty() && self.are_windows_clean() }
    pub(super) fn dirty(&self) -> bool { let page = |p: &Page| match p { Page::Form(f) => f.changed, Page::Access(a) => a.dirty(), Page::Home(h) => h.board.as_ref().is_some_and(|b| b.unsaved()), _ => false }; page(&self.page) || self.over.iter().any(Managed::dirty) || self.under.iter().any(|w| page(&w.page) || w.over.iter().any(Managed::dirty)) }
    pub(super) fn face(&self) -> Face {
        let root = self.root();
        let p = self.under.first().map_or(&self.page, |w| &w.page);
        let icon = match p { Page::Access(_) => icons::DATABASE, Page::Home(_) => icons::HOUSE, Page::Log(_) => icons::SCROLL_TEXT, Page::Contact(_) => icons::MESSAGE_SQUARE, Page::Devices(_) => icons::PRINTER, Page::Running(_) => icons::WORKFLOW, Page::Start if root == NOWHERE => if self.over.is_empty() { icons::PLUS } else { icons::FILE_TEXT }, _ => project::icon(self.i.cfg.objects[root].kind) };
        Face { icon, names: self.names(), dirty: self.dirty(), root }
    }
    /// Nothing asks for an answer: a person may go to another place.
    pub(super) fn free(&self) -> bool { self.leave.is_none() && self.clash.is_none() && self.asked.is_empty() && self.jump.is_none() && !self.help && self.extends.is_none() && !self.held() && !self.helper.asking() }
    /// The form that is seen lets nothing else be touched: `БлокироватьВесьИнтерфейс`.
    pub(super) fn held(&self) -> bool { self.over.last().is_some_and(|w| self.i.blocks_all(&w.f)) }

    // ---- tabs
    pub(super) fn store(&mut self) {
        // a report is made only while it is seen, it begins again when it is back
        if self.cook.busy() { self.cook.cancel(); if let Page::Report(w) = &mut self.page { w.again() } }
        let face = self.face();
        self.goal = None;
        self.tabs[self.at] = Place { page: std::mem::take(&mut self.page), over: std::mem::take(&mut self.over), under: std::mem::take(&mut self.under), find: std::mem::take(&mut self.find), back: self.back.take(), all: std::mem::take(&mut self.all), section: self.section, preview: self.preview.take(), pdf: self.pdf.take(), paper: self.paper.take(), uses: self.uses.take(), face };
    }
    /// A tab comes only to be closed: nothing in it is made fresh.
    pub(super) fn load_for_closing(&mut self, n: usize) { let p = std::mem::take(&mut self.tabs[n]); (self.page, self.over, self.under) = (p.page, p.over, p.under) }
    pub(super) fn load(&mut self, n: usize) {
        self.at = n;
        let p = std::mem::take(&mut self.tabs[n]);
        (self.page, self.over, self.under, self.find, self.back, self.all, self.section, self.preview, self.pdf, self.paper, self.uses) = (p.page, p.over, p.under, p.find, p.back, p.all, p.section, p.preview, p.pdf, p.paper, p.uses);
        self.focus = None;
        self.reach = true;
        // others may have changed what the list shows
        if self.over.is_empty() { match &mut self.page { Page::List(x) => x.refresh(&self.i, None), Page::Own(..) | Page::Home(_) => self.i.refresh_lists(), Page::Log(x) => x.again(), Page::Running(x) => x.again(), Page::Balance(m, t) => if let Ok(x) = balance(&self.i, *m) { *t = x }, _ => {} } }
    }
    pub(super) fn turn(&mut self, n: usize) {
        if n == self.at || n >= self.tabs.len() || !self.free() { return }
        self.store();
        self.note.clear();
        self.load(n);
    }
    pub(super) fn new_tab(&mut self) { if self.free() { self.beside_tab(); self.focus = Some(Id::unique("find")) } }
    /// An empty tab after the one that is seen; nobody is asked.
    pub(super) fn beside_tab(&mut self) {
        self.store();
        self.note.clear();
        let section = self.section;
        self.at += 1;
        self.tabs.insert(self.at, Place::default());
        self.section = section;
        self.focus = None;
        self.reach = true;
    }
    /// A command of a section: its form gets a tab of its own, as a list does. Where nothing opens, nothing changes.
    pub(super) fn act(&mut self, k: usize) {
        if !self.free() { return }
        self.count(home::Often::Act(k));
        let fresh = self.bare();
        if !fresh { self.new_tab(); self.focus = None } else { self.find.clear() }
        let mine = self.at;
        self.order(k, &[]);
        if fresh { return }
        if self.at == mine { if self.bare() && self.preview.is_none() && self.pdf.is_none() && self.paper.is_none() { self.gone() } return }
        // the form was open in another tab
        let empty = matches!(self.tabs[mine].page, Page::Start) && self.tabs[mine].over.is_empty();
        if empty && self.tabs.len() > 1 { self.tabs.remove(mine); if self.at > mine { self.at -= 1 } }
    }
    /// Nothing is open in the tab.
    pub(super) fn bare(&self) -> bool { self.over.is_empty() && self.under.is_empty() && matches!(self.page, Page::Start) }
    /// A tab with nothing in it any more: the one before it is seen again.
    pub(super) fn gone(&mut self) {
        if self.tabs.len() == 1 { return }
        let (note, k) = (std::mem::take(&mut self.note), self.at);
        self.empty();
        self.tabs.remove(k);
        self.load(k.saturating_sub(1));
        self.note = note
    }
    /// Asks about changes, then the tab is gone.
    pub(super) fn close_tab(&mut self, n: usize) { if self.free() && !self.pinned(n) { self.turn(n); self.try_go(Leave::Shut) } }
    /// The first page is always there.
    pub(super) fn pinned(&self, n: usize) -> bool { self.homed && n == 0 }
    /// Nothing is left in the tab that would ask.
    pub(super) fn shut(&mut self) {
        self.empty();
        if self.tabs.len() == 1 { return }
        let gone = self.at;
        self.tabs.remove(gone);
        let last = self.tabs.len() - 1;
        let Some(k) = self.rest.take() else { return self.load(gone.min(last)) };
        // the others go one after another, the one that was chosen stays
        let k = if gone < k { k - 1 } else { k };
        self.load(k);
        self.others(k)
    }
    /// Closes one more of the tabs that are not this one.
    pub(super) fn others(&mut self, k: usize) {
        let Some(n) = (1..self.tabs.len()).map(|x| (k + x) % self.tabs.len()).find(|n| !self.pinned(*n)) else { return };
        self.rest = Some(k);
        self.turn(n);
        self.try_go(Leave::Shut)
    }
    fn empty(&mut self) {
        self.cook.cancel();
        self.drop_own();
        (self.back, self.preview, self.pdf, self.paper, self.uses) = (None, None, None, None, None);
        self.find.clear();
        self.turn_to(Page::Start);
    }
    /// The whole program is left: every tab with something to lose is seen and asked about. True: there is none.
    pub(super) fn all_left(&mut self, to: Leave) -> bool {
        self.gather();
        // what is not written here was answered for
        if self.dirty() { self.empty() }
        let Some(n) = (0..self.tabs.len()).find(|n| *n != self.at && (self.tabs[*n].face.dirty || !self.tabs[*n].over.is_empty())) else { return true };
        self.turn(n);
        self.try_go(to);
        false
    }
    /// A form that waits in another tab: that tab is seen, the form is over the others.
    pub(super) fn elsewhere(&mut self, f: &Rc<registr::objects::Obj>) -> bool {
        // it stands on the first page, which is seen or waits in its tab
        let has = |p: &mut Page| if let Page::Home(h) = p { h.all().any(|w| Rc::ptr_eq(&w.f, f)) } else { false };
        if has(&mut self.page) { return true }
        let Some(n) = self.tabs.iter_mut().position(|t| has(&mut t.page) || t.over.iter().any(|w| Rc::ptr_eq(&w.f, f))) else { return false };
        self.turn(n);
        true
    }
    pub(super) fn closed_elsewhere(&mut self, f: &Rc<registr::objects::Obj>) {
        for n in 0..self.tabs.len() { if self.tabs[n].over.iter().any(|w| Rc::ptr_eq(&w.f, f)) { let t = &mut self.tabs[n]; t.over.retain(|w| !Rc::ptr_eq(&w.f, f)); t.face.names.truncate(1); t.face.dirty = t.over.iter().any(Managed::dirty) } }
    }
    /// A section is chosen: what is open is found, a page that is only looked at gives way, anything else stays in its tab.
    pub(super) fn visit(&mut self, m: usize, new: bool) {
        if !self.free() { return }
        if !new {
            if self.root() == m { (self.preview, self.pdf, self.paper, self.uses) = (None, None, None, None); if self.names().len() > 1 { self.goal = Some((0, usize::MAX)) } else { self.go(m) } return self.place() }
            if let Some(n) = (0..self.tabs.len()).find(|n| *n != self.at && self.tabs[*n].face.root == m) { return self.turn(n) }
        }
        let looked = self.names().len() == 1 && !self.dirty() && matches!(self.page, Page::Start | Page::List(_) | Page::Balance(..) | Page::Own(..) | Page::Report(_) | Page::Access(_)) && self.over.is_empty() && self.preview.is_none() && self.pdf.is_none();
        if new || !looked { self.new_tab(); self.focus = None } else { (self.paper, self.uses) = (None, None) }
        self.find.clear();
        self.go(m);
        self.place()
    }
    /// A thing in a tab of its own.
    pub(super) fn aside(&mut self, (m, id): Obj) {
        if !self.free() { return }
        self.new_tab();
        self.focus = None;
        self.go(m);
        self.open_object(m, Some(id));
        self.place()
    }
    /// Goes up the way one page after another: each may ask about its changes.
    pub(super) fn climb(&mut self) {
        let Some((to, was)) = self.goal else { return };
        if !self.free() { return }
        let now = self.names().len();
        // nothing was left: a person has said no, or the page did not let go
        if now <= to + 1 || now >= was { self.goal = None; return }
        self.goal = Some((to, now));
        if !self.over.is_empty() { self.try_go(Leave::Top) } else if matches!(self.page, Page::Form(_)) { self.try_go(Leave::Back) } else { self.up(None) }
    }

    // ---- what was opened
    fn recent_file(&self) -> PathBuf { self.kept.with_file_name("recent").join(format!("{:016x}.open.txt", super::mark(&self.mine()))) }
    pub(super) fn read_recent(&mut self) {
        let t = std::fs::read_to_string(self.recent_file()).unwrap_or_default();
        self.recent = t.lines().filter_map(|l| { let mut c = l.splitn(4, '\t'); let (o, id, t, at) = (c.next()?, c.next()?, c.next()?, c.next().and_then(|x| x.parse().ok()).unwrap_or(0)); let m = self.i.cfg.objects.iter().position(|x| format!("{}.{}", x.kind.ru(), x.name) == o)?; let id = u128::from_str_radix(id, 16).ok()?.to_be_bytes(); Some(((m, id), t.to_string(), at)) }).take(RECENT).collect();
    }
    pub(super) fn opened(&mut self, x: Obj) {
        let Ok(t) = (if x.1 == [0; 16] { Ok(title(&self.i, x.0)) } else { self.i.text(&Value::Ref(x.0, x.1)) }) else { return };
        let t = t.replace(['\n', '\r', '\t'], " ");
        if t.trim().is_empty() { return }
        self.recent.retain(|r| r.0 != x);
        self.recent.insert(0, (x, t, registr::value::now()));
        self.recent.truncate(RECENT);
        if cfg!(test) { return }
        let s: String = self.recent.iter().map(|((m, id), t, at)| { let o = &self.i.cfg.objects[*m]; format!("{}.{}\t{:032x}\t{t}\t{at}\n", o.kind.ru(), o.name, u128::from_be_bytes(*id)) }).collect();
        let f = self.recent_file();
        // it is only a help: without the file the work goes on
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(f, s);
    }
    fn recents(&self, l: &Look, ui: &mut Ui) -> Option<(Obj, bool)> {
        let mut to = None;
        for (x, t, _) in &self.recent {
            let r = line(ui, l, Line { icon: project::icon(self.i.cfg.objects[x.0].kind), label: t, note: &title(&self.i, x.0), ..Default::default() });
            if r.clicked() || r.middle_clicked() { to = Some((*x, r.middle_clicked() || ui.input(|i| i.modifiers.command))) }
        }
        to
    }
    pub(super) fn to_recent(&mut self, x: Obj, new: bool) {
        if x.1 == [0; 16] { return self.visit(x.0, new) }
        if !new && matches!(self.page, Page::Start) && self.over.is_empty() { self.go(x.0); self.open_object(x.0, Some(x.1)); return self.place() }
        self.aside(x)
    }

    // ---- drawing
    /// Keys of the window itself.
    pub(super) fn window_keys(&mut self, ctx: &Context) {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if self.help { if hit(Modifiers::NONE, Key::Escape) || hit(Modifiers::NONE, Key::F1) || hit(Modifiers::NONE, Key::Enter) { self.help = false } return }
        if !self.free() || Popup::is_any_open(ctx) { return }
        if self.mode().is_bare() {
            if hit(Modifiers::COMMAND, Key::W) && self.at > 0 { self.close_tab(self.at) }
            if hit(Modifiers::NONE, Key::F1) { self.help = true }
            return
        }
        // what is typed goes to its field first, as when a mouse takes the focus away
        match self.then.take() { Some((0, to)) => { match to { Some(n) => self.turn(n), None => self.new_tab() } fields::forget(ctx) } Some((k, to)) => { self.then = Some((k - 1, to)); ctx.request_repaint(); return } None => {} }
        let mut then = None;
        let (n, at) = (self.tabs.len(), self.at);
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab) { then = Some(Some((at + n - 1) % n)) }
        if hit(Modifiers::COMMAND, Key::Tab) { then = Some(Some((at + 1) % n)) }
        if hit(Modifiers::COMMAND, Key::T) { then = Some(None) }
        // with Shift it opens what a field shows
        if hit(Modifiers::COMMAND, Key::W) || crate::menu::struck(ctx, Modifiers::COMMAND, Key::F4) { self.close_tab(self.at) }
        for (k, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() { if hit(Modifiers::COMMAND, key) { then = Some(Some(k)) } }
        if hit(Modifiers::COMMAND, Key::E) { self.menu = Some(Menu::Recent) }
        if hit(Modifiers::COMMAND, Key::Comma) { self.menu = Some(Menu::Settings) }
        if hit(Modifiers::COMMAND, Key::I) { self.to_helper(true) }
        if hit(Modifiers::NONE, Key::F1) { self.help = true }
        if crate::menu::struck(ctx, Modifiers::SHIFT, Key::F11) { self.ask_link(ctx, "") }
        if let Some(to) = then { ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); self.then = Some((1, to)); ctx.request_repaint() }
    }
    pub(super) fn bar(&mut self, l: &Look, ui: &mut Ui) {
        let full = ui.max_rect();
        chrome::bar(ui, full);
        let faces: Vec<Face> = (0..self.tabs.len()).map(|n| if n == self.at { self.face() } else { self.tabs[n].face.clone() }).collect();
        let (mut to, mut shut, mut rest, mut apart, mut new) = (None, None, None, None, false);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            sign(ui, self.dark).on_hover_text(t!("{name}\nБаза: {base}", name = self.name, base = self.base));
            let room = full.right() - chrome::width() - ui.cursor().left() - 60.0;
            let w = (room / faces.len() as f32 - 4.0).clamp(96.0, 220.0);
            ScrollArea::horizontal().id_salt("tabs").max_width(room).auto_shrink(true).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (n, f) in faces.iter().enumerate() {
                    let root = f.names.first().map_or("", String::as_str);
                    // two tabs of one list differ by what is open in them
                    let twin = faces.iter().enumerate().any(|(k, x)| k != n && x.names.first() == f.names.first());
                    let name = if twin { f.names.last().map_or(root, String::as_str) } else { root };
                    let (e, x) = tab(ui, l, f, name, w, n == self.at, self.pinned(n));
                    if n == self.at && self.reach { e.scroll_to_me(None) }
                    if x || e.middle_clicked() && !self.pinned(n) { shut = Some(n) } else if e.clicked() { to = Some(n) }
                    e.context_menu(|ui| {
                        ui.set_width(240.0);
                        if !self.pinned(n) && line(ui, l, Line { icon: icons::X, label: t!("Закрыть"), note: "Ctrl+W", ..Default::default() }).clicked() { shut = Some(n); ui.close() }
                        if faces.len() > 1 && line(ui, l, Line { label: t!("Закрыть остальные"), icon: icons::X, ..Default::default() }).clicked() { rest = Some(n); ui.close() }
                        if self.may_part(n) && line(ui, l, Line { label: t!("В отдельное окно"), icon: icons::APP_WINDOW, ..Default::default() }).clicked() { apart = Some(n); ui.close() }
                    });
                }
            }));
            new = icon_button(ui, l, icons::PLUS, t!("Новая вкладка Ctrl+T"), false).clicked();
        });
        self.reach = false;
        if new { self.new_tab() }
        if let Some(n) = to { self.turn(n) }
        if let Some(n) = shut { self.close_tab(n) }
        if let Some(n) = apart { self.part(n) }
        if let Some(n) = rest { if self.free() { self.turn(n); self.others(n) } }
        if self.reach { fields::forget(ui.ctx()) }
    }
    /// Below on the left: what was opened, who works here, settings.
    pub(super) fn low(&mut self, l: &Look, ui: &mut Ui) {
        let menu = self.menu.take();
        let side = |r: &Response, ui: &Ui| { let id = Popup::default_response_id(r); if Popup::is_id_open(ui.ctx(), id) && ui.input(|i| i.key_pressed(Key::Escape)) { r.request_focus() } id };
        if self.i.may_see_events() && rail_button(ui, l, icons::SCROLL_TEXT, t!("Журнал"), "", matches!(self.page, Page::Log(_)), self.has_names(ui)).clicked() { self.to_journal() }
        if self.aids() && rail_button(ui, l, icons::SPARKLES, t!("Помощник"), "Ctrl+I", self.helper.open, self.has_names(ui)).clicked() { self.to_helper(false) }
        let r = self.place_button(ui, l, icons::HISTORY, t!("Недавно открытое"), "Ctrl+E");
        let id = side(&r, ui);
        if menu == Some(Menu::Recent) { Popup::open_id(ui.ctx(), id) }
        let to = Popup::menu(&r).align(egui::RectAlign::RIGHT_END).width(360.0).show(|ui| {
            if self.recent.is_empty() { ui.add_space(6.0); ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(t!("Здесь появится то, что вы открывали")).color(l.muted)) }); ui.add_space(6.0); return None }
            let x = ScrollArea::vertical().max_height(420.0).show(ui, |ui| self.recents(l, ui)).inner;
            if x.is_some() { ui.close() }
            x
        }).and_then(|x| x.inner);
        if let Some((x, new)) = to { self.to_recent(x, new) }
        if !self.user.0.is_empty() { self.who(l, ui) }
        let r = self.place_button(ui, l, icons::SETTINGS, t!("Настройки"), "Ctrl+,");
        let id = side(&r, ui);
        if menu == Some(Menu::Settings) { Popup::open_id(ui.ctx(), id) }
        let (was, dark) = (self.taste, self.dark);
        let mut act = None;
        // a choice is seen at once and may be changed again: the menu stays
        Popup::menu(&r).align(egui::RectAlign::RIGHT_END).width(330.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.add_space(4.0);
            let now = if self.taste.auto { 0 } else if self.dark { 2 } else { 1 };
            if let Some(n) = choice(ui, l, t!("Тема"), &[t!("Как в системе"), t!("Светлая"), t!("Тёмная")], now) { self.taste.auto = n == 0; if n > 0 { self.dark = n == 2 } }
            let now = if self.taste.zoom < 0.95 { 0 } else if self.taste.zoom > 1.05 { 2 } else { 1 };
            if let Some(n) = choice(ui, l, t!("Размер"), &[t!("Плотный"), t!("Обычный"), t!("Крупный")], now) { self.taste.zoom = [0.9, 1.0, 1.15][n] }
            if let Some(n) = choice(ui, l, t!("Разделы"), &[t!("Значки"), t!("С названиями")], self.taste.names as usize) { self.taste.names = n == 1 }
            if self.parts.iter().any(|s| s.picture.starts_with("CommonPicture.")) {
                let mut on = !self.taste.signs;
                if ui.horizontal(|ui| { ui.add_space(8.0); look::switch(ui, l, &mut on, "", t!("Картинки разделов из конфигурации")) }).inner.changed() { self.taste.signs = !on }
            }
            if !self.mode().is_bare() { ui.horizontal(|ui| { ui.add_space(8.0); look::switch(ui, l, &mut self.taste.apart, "", t!("Открывать в отдельном окне")) }); }
            let own: Vec<&str> = std::iter::once(t!("Авто")).chain(tr::LANGS.iter().map(|x| x.1)).collect();
            if let Some(n) = choice(ui, l, t!("Язык окна"), &own, tr::LANGS.iter().position(|x| x.0 == self.taste.lang).map_or(0, |n| n + 1)) { self.taste.lang = n.checked_sub(1).map_or("", |n| tr::LANGS[n].0) }
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
            look::rule(ui, r, l);
            // an administrator turns it on for the base, anybody else only refuses for himself
            let (admin, count) = (self.i.is_admin(), self.i.usage_on().unwrap_or(false));
            if admin || count {
                let mut on = count && (admin || !self.i.usage_refused().unwrap_or(false));
                let e = ui.horizontal(|ui| { ui.add_space(8.0); look::switch(ui, l, &mut on, icons::LIGHTBULB, t!("Подсказки по привычкам")) }).inner;
                if e.on_hover_text(t!("Registr замечает, какие отборы вы ставите постоянно, и предлагает их оставить. Всё остаётся в этой базе.")).changed() { if let Err(x) = if admin { self.i.set_usage(on) } else { self.i.refuse_usage(!on) } { self.note = x.to_string() } }
            }
            if admin && line(ui, l, Line { icon: icons::DATABASE, label: t!("Настройки базы и пользователи"), ..Default::default() }).clicked() { act = Some(0) }
            if self.i.extends() && line(ui, l, Line { icon: icons::PUZZLE, label: t!("Расширения"), ..Default::default() }).clicked() { act = Some(4) }
            if line(ui, l, Line { icon: icons::PRINTER, label: t!("Устройства"), ..Default::default() }).clicked() { act = Some(5) }
            if line(ui, l, Line { icon: icons::FILE_TEXT, label: t!("Открыть внешний отчет или обработку"), ..Default::default() }).clicked() { act = Some(2) }
            if line(ui, l, Line { icon: icons::MESSAGE_SQUARE, label: t!("Обратная связь и центр"), ..Default::default() }).clicked() { act = Some(3) }
            if line(ui, l, Line { icon: icons::CIRCLE_HELP, label: t!("Клавиши"), note: "F1", ..Default::default() }).clicked() { act = Some(1) }
            if act.is_some() { ui.close() }
        });
        if was.lang != self.taste.lang { self.speak() }
        if (was, dark) != (self.taste, self.dark) { self.keep_taste() }
        match act { Some(0) => self.to_access(), Some(1) => self.help = true, Some(3) => self.to_contact(), Some(4) => self.to_extensions(), Some(5) => self.to_devices(), Some(_) => { let r = self.i.ask_outer(); self.heard(r); self.asks() } None => {} }
    }
    pub fn chosen(&self) -> &'static str { self.taste.lang }
    /// The window says everything in the language that was chosen, at once.
    pub(super) fn speak(&mut self) {
        crate::bases::speak(self.taste.lang, &self.i.user_lang());
        if let Err(error) = self.i.speak_again() { self.note = error.to_string() }
        let ruling = self.section == self.parts.len();
        self.parts = registr::sections::interface(&self.i);
        self.section = if ruling { self.parts.len() } else { self.section.min(self.parts.len().saturating_sub(1)) };
    }
    fn keep_taste(&mut self) {
        if cfg!(test) { return }
        let mut b = Bases::load();
        (b.taste, b.light) = (self.taste, !self.dark);
        if let Err(x) = b.save() { self.note = x }
    }
    pub(super) fn to_journal(&mut self) {
        if !self.free() || matches!(self.page, Page::Log(_)) { return }
        if let Some(n) = (0..self.tabs.len()).find(|n| matches!(self.tabs[*n].page, Page::Log(_))) { return self.turn(n) }
        if !self.bare() { self.beside_tab() }
        self.note.clear();
        let x = Log::open(&self.i);
        self.turn_to(Page::Log(x.into()))
    }
    /// A business process on its map, in a tab of its own.
    pub(super) fn to_map(&mut self, x: Obj) {
        if !self.free() { return }
        if let Some(n) = (0..self.tabs.len()).find(|n| matches!(&self.tabs[*n].page, Page::Running(r) if r.process() == x)) { return self.turn(n) }
        match crate::running::Running::open(&self.i, x) { Err(x) => self.note = x, Ok(r) => { if !self.bare() { self.beside_tab() } self.note.clear(); self.turn_to(Page::Running(r.into())) } }
    }
    /// The page itself, and what a person wants there.
    pub(super) fn running(&mut self, l: &Look, ui: &mut Ui) {
        let Page::Running(x) = &mut self.page else { return };
        x.draw(ui, l, &self.i);
        let (go, note, done) = (x.go.take(), x.note.take(), std::mem::take(&mut x.done));
        if let Some(t) = note { self.note = t }
        if done {
            self.asks();
            // what the modules have said is told together with it
            if self.over.is_empty() { self.i.marks.borrow_mut().clear(); let said: Vec<String> = self.i.messages.borrow_mut().drain(..).collect(); if !said.is_empty() { self.note = [std::mem::take(&mut self.note), said.join("\n")].join("\n") } }
        }
        if let Some(x) = go { self.aside(x) }
    }
    /// The extensions of the base, for those who may change them.
    pub(super) fn to_extensions(&mut self) {
        if !self.free() || !self.i.extends() { return }
        match crate::extends::Extends::open(&self.i) { Ok(x) => self.extends = Some(x), Err(x) => self.note = x }
    }
    pub(super) fn to_contact(&mut self) {
        if !self.free() || matches!(self.page, Page::Contact(_)) { return }
        if let Some(n) = (0..self.tabs.len()).find(|n| matches!(self.tabs[*n].page, Page::Contact(_))) { return self.turn(n) }
        if !self.bare() { self.beside_tab() }
        self.note.clear();
        self.turn_to(Page::Contact(crate::contact::Contact::open().into()))
    }
    pub(super) fn to_devices(&mut self) {
        if !self.free() || matches!(self.page, Page::Devices(_)) { return }
        if let Some(at) = (0..self.tabs.len()).find(|at| matches!(self.tabs[*at].page, Page::Devices(_))) { return self.turn(at) }
        if !self.bare() { self.beside_tab() }
        self.note.clear();
        self.turn_to(Page::Devices(crate::devices::Panel::open(registr::agent::home()).into()));
    }
    pub(super) fn to_access(&mut self) {
        if let Some(n) = (0..self.tabs.len()).find(|n| *n != self.at && matches!(self.tabs[*n].page, Page::Access(_))) { return self.turn(n) }
        if matches!(self.page, Page::Access(_)) { return }
        if self.names().len() > 1 || self.dirty() { self.new_tab(); self.focus = None }
        self.try_go(Leave::Access(Tab::Users))
    }
    /// A place of the rail: a picture, with its name when a person wants names.
    pub(super) fn place_button(&self, ui: &mut Ui, l: &Look, i: &str, name: &str, key: &str) -> Response { rail_button(ui, l, i, name, key, false, self.has_names(ui)) }
    /// A phone shows these places in a list, where signs alone would say too little.
    fn has_names(&self, ui: &Ui) -> bool { self.taste.names || self.is_phone(ui.ctx()) }
    /// The page of a new tab: what was opened, and everything there is by its name.
    pub(super) fn start(&mut self, l: &Look, ui: &mut Ui) {
        let mut go = None;
        ui.vertical_centered(|ui| {
            ui.set_max_width(560.0);
            ui.add_space(24.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let e = look::field(ui, l, "find", t!("Найти раздел, справочник, документ или отчёт"), &mut self.find);
                ui.add_space(12.0);
                let f = self.find.trim().to_lowercase();
                if f.is_empty() {
                    if self.recent.is_empty() { ui.label(RichText::new(t!("Выберите раздел слева или начните вводить название")).color(l.muted)); return }
                    look::heading(ui, l, t!("Недавно открытое"));
                    let x = ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.recents(l, ui)).inner;
                    if let Some((x, new)) = x { go = Some((Err(x), new)) }
                    return
                }
                let mut seen = std::collections::HashSet::new();
                // things, and commands of sections
                let mut v: Vec<(Result<usize, usize>, String, &str)> = self.parts.iter().flat_map(|s| s.groups.iter().flat_map(|g| g.1.iter().map(|m| Ok(*m))).chain(s.actions.iter().flat_map(|a| a.1.iter().map(|k| Err(*k)))).map(move |x| (x, s.title.as_str()))).filter(|x| seen.insert(x.0)).map(|(x, s)| (x, match x { Ok(m) => title(&self.i, m), Err(k) => self.i.cfg.actions[k].title.clone() }, s)).filter(|x| x.1.to_lowercase().contains(&f)).collect();
                v.sort_by_key(|x| (!x.1.to_lowercase().starts_with(&f), x.1.to_lowercase() != f, x.1.to_lowercase()));
                if v.is_empty() { ui.label(RichText::new(t!("Ничего не найдено")).color(l.muted)); return }
                if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { go = Some((Ok(v[0].0), false)) }
                ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, v.len(), |ui, rows| for (m, t, s) in &v[rows] {
                    let r = line(ui, l, Line { icon: match m { Ok(m) => project::icon(self.i.cfg.objects[*m].kind), Err(k) => forms::own_sign(&self.i, *k, icons::PLAY) }, label: t, note: s, ..Default::default() });
                    if r.clicked() || r.middle_clicked() { go = Some((Ok(*m), r.middle_clicked())) }
                });
            });
        });
        match go { Some((Ok(Ok(m)), new)) => self.visit(m, new), Some((Ok(Err(k)), _)) => self.act(k), Some((Err(x), new)) => self.to_recent(x, new), None => {} }
    }
    /// What is said stands below for a while, and goes away by itself.
    pub(super) fn toast(&mut self, l: &Look, ctx: &Context) {
        let notices = self.i.notices.take();
        // the same words again are news again
        if !notices.is_empty() { self.note = notices.join("\n"); self.told.0.clear() }
        if self.told.0 != self.note { self.told = (self.note.clone(), Instant::now()) }
        if self.note.is_empty() { return }
        // a long text takes longer to read
        let left = Duration::from_secs(8 + self.note.chars().count() as u64 / 12).saturating_sub(self.told.1.elapsed());
        if left.is_zero() && !cfg!(test) { self.note.clear(); return }
        ctx.request_repaint_after(left);
        let mut shut = false;
        egui::Area::new(Id::unique("toast")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, vec2(24.0, -16.0)).show(ctx, |ui| {
            Frame::NONE.fill(l.side).stroke(Stroke::new(1.0, l.ctl)).corner_radius(8.0).inner_margin(Margin { left: 14, right: 4, top: 4, bottom: 4 }).show(ui, |ui| ui.horizontal(|ui| {
                let most = (ctx.content_rect().width() - 200.0).clamp(200.0, 560.0);
                let g = ui.painter().layout(self.note.clone(), sans(TEXT), l.text, most);
                let (r, e) = ui.allocate_exact_size(vec2(g.size().x, g.size().y.max(32.0)), Sense::hover());
                ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, l.text);
                let t = self.note.clone();
                e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &t));
                // it waits while it is read
                if e.hovered() { self.told.1 = Instant::now() }
                shut = icon_button(ui, l, icons::X, t!("Убрать"), false).clicked();
            }));
        });
        if shut { self.note.clear() }
    }
    /// `Состояние`: the words of a module that works, with how much is done. It stands where messages do, above them, and goes away by itself.
    pub(super) fn state(&mut self, l: &Look, ctx: &Context) {
        let Some(s) = self.i.state_now() else { return };
        ctx.request_repaint_after(registr::programs::State::LIFE.saturating_sub(s.since.elapsed()));
        let up = if self.note.is_empty() { -16.0 } else { -72.0 };
        egui::Area::new(Id::unique("state")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, vec2(24.0, up)).show(ctx, |ui| {
            Frame::NONE.fill(l.side).stroke(Stroke::new(1.0, l.ctl)).corner_radius(8.0).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_max_width(400.0);
                let e = ui.label(RichText::new(&s.text));
                e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &s.text));
                if !s.more.is_empty() { ui.label(RichText::new(&s.more).size(SMALL).color(l.muted)); }
                let Some(part) = s.part else { return };
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(vec2(260.0, 4.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, l.hover);
                ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * f32::from(part.min(100)) / 100.0, r.height())), 2.0, l.acc);
            });
        });
    }
    pub(super) fn keys_window(&mut self, l: &Look, ctx: &Context) {
        let mut done = false;
        let m = egui::Modal::new(Id::unique("keys")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(720.0f32.min(ctx.content_rect().width() - 80.0));
            ui.horizontal(|ui| { ui.label(RichText::new(t!("Клавиши")).font(bold(20.0))); ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false).clicked()); });
            ui.add_space(8.0);
            ScrollArea::vertical().max_height(ctx.content_rect().height() - 180.0).min_scrolled_height(ctx.content_rect().height() - 180.0).show(ui, |ui| ui.columns(2, |c| for (n, (t, v)) in KEYS.iter().enumerate() {
                let ui = &mut c[n % 2];
                ui.add_space(8.0);
                ui.label(RichText::new(tr(t)).font(bold(TEXT)));
                ui.add_space(4.0);
                for (k, t) in *v { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover()); text(ui, r.left_center(), tr(k), sans(SMALL), l.muted, 124.0); text(ui, r.left_center() + vec2(128.0, 0.0), tr(t), sans(TEXT), l.text, r.width() - 128.0); }
            }));
        });
        if done || m.should_close() { self.help = false }
    }
}

impl Work {
    /// Counts the page that comes, when the base counts: see `registr::usage`. The way back from a thing to its list is not another visit.
    pub(super) fn counts(&self, p: &Page) {
        use registr::usage::{Event, Part, Place};
        let m = meta_of(p);
        let back = matches!(&self.page, Page::Form(f) if f.meta == m);
        self.i.used_card(if let Page::Form(f) = p { Some(f.meta) } else { None });
        if let Page::Own(_, w) = p { self.i.used_form(&w.f, true) }
        match p {
            Page::List(x) if x.choosing.is_some() || back => {}
            Page::List(_) | Page::Balance(..) | Page::Own(..) | Page::Report(_) => match self.i.cfg.objects[m].kind { Kind::Report => self.i.used(Place::Report(m), Part::None, Event::Open), Kind::Processor => {} _ => self.i.used(Place::List(m), Part::None, Event::Open) },
            _ => {}
        }
    }
}
pub(super) fn meta_of(p: &Page) -> usize { match p { Page::Running(_) => NOWHERE, Page::List(x) => x.feed.meta, Page::Balance(m, _) | Page::Own(m, _) => *m, Page::Form(f) => f.meta, Page::Report(w) => w.meta(), Page::Access(_) | Page::Start | Page::Home(_) | Page::Log(_) | Page::Contact(_) | Page::Devices(_) => NOWHERE } }
/// A document by its number, a thing by its name.
pub(super) fn form_name(i: &Interp, f: &Form) -> String {
    let m = f.meta;
    let of = |names: &[&str]| f.fields.iter().zip(&f.cells).find(|(x, _)| names.contains(&x.low.as_str())).and_then(|(_, c)| if let Edit::Text(s) = &c.edit { Some(s.trim().to_string()) } else { None }).filter(|s| !s.is_empty());
    if i.cfg.objects[m].kind == Kind::Constant { return title(i, m) }
    if !f.saved { return format!("{} {}", title(i, m), if f.folder { t!("(новая папка)") } else { t!("(создание)") }) }
    if i.cfg.objects[m].kind != Kind::Document { if let Some(n) = of(&["наименование"]) { return n } }
    format!("{} {}", title(i, m), of(&["номер", "код"]).unwrap_or_default()).trim().into()
}
/// A place of the rail; `names`: with the word beside.
pub(super) fn rail_button(ui: &mut Ui, l: &Look, i: &str, name: &str, key: &str, on: bool, names: bool) -> Response {
    if names { return line(ui, l, Line { icon: i, label: name, on, ..Default::default() }) }
    let r = icon_button(ui, l, i, name, on);
    if key.is_empty() { r } else { r.on_hover_text(RichText::new(key).size(SMALL).color(l.muted)) }
}
/// The title of a group of a section: a press folds it.
pub(super) fn group(ui: &mut Ui, l: &Look, name: &str, open: bool) -> Response {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    text(ui, pos2(r.left() + 8.0, r.center().y), name, sans(SMALL), l.muted, r.width() - 36.0);
    if e.hovered() || e.has_focus() || !open { icon(ui, pos2(r.right() - 14.0, r.center().y), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 13.0, l.muted) }
    look::focus(ui, &e, l);
    look::named(e, egui::Role::Button, name)
}
/// «Создать» at the end of a line, seen while the mouse is over it.
pub(super) fn plus(ui: &mut Ui, l: &Look, at: egui::Rect, name: &str) -> Response {
    let r = egui::Rect::from_center_size(pos2(at.right() - 14.0, at.center().y), vec2(24.0, 24.0));
    let e = ui.interact(r, ui.scope_id().with(("plus", at.top() as i32)), Sense::click());
    ui.painter().rect_filled(r, 6.0, l.hover);
    icon(ui, r.center(), icons::PLUS, 15.0, if e.hovered() { l.acc } else { l.muted });
    look::named(e, egui::Role::Button, name).on_hover_text(name)
}
/// The picture of a section stands where its sign would, its sides keep their shares.
pub(super) fn picture(ui: &Ui, t: &egui::TextureHandle, r: egui::Rect) {
    let size = t.resolution_vec2();
    let size = size * (20.0 / size.max_elem());
    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().image(t.id(), egui::Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), size), whole, egui::Color32::WHITE);
}
/// One of a few: the words stand side by side, the chosen one is marked.
fn choice(ui: &mut Ui, l: &Look, name: &str, words: &[&str], now: usize) -> Option<usize> {
    let mut to = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(8.0);
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(4.0);
            for (n, t) in words.iter().enumerate().rev() {
                let on = n == now;
                let g = ui.painter().layout_no_wrap(t.to_string(), sans(SMALL), if on { l.text } else { l.muted });
                let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 28.0), Sense::click());
                if on || e.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
                if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
                ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
                e.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{name}: {t}")));
                if e.clicked() { to = Some(n) }
            }
        });
    });
    to
}
/// A tab, and whether its cross was pressed.
fn tab(ui: &mut Ui, l: &Look, f: &Face, name: &str, most: f32, on: bool, pinned: bool) -> (Response, bool) {
    let cross = if pinned { 10.0 } else { 30.0 };
    let g = ui.painter().layout_no_wrap(name.into(), sans(TEXT), l.text);
    let w = (g.size().x + 38.0 + cross + if f.dirty { 12.0 } else { 0.0 }).clamp(80.0, most.max(80.0));
    let (r, e) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let over = ui.rect_contains_pointer(r);
    if on || over { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    icon(ui, pos2(r.left() + 16.0, r.center().y), f.icon, 15.0, if on { l.acc } else { l.muted });
    let end = r.right() - cross - if f.dirty { 12.0 } else { 0.0 };
    text(ui, pos2(r.left() + 30.0, r.center().y), name, sans(TEXT), if on { l.text } else { l.muted }, end - r.left() - 30.0);
    if f.dirty { ui.painter().circle_filled(pos2(end + 6.0, r.center().y), 3.5, l.acc); }
    let zone = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(24.0, 24.0));
    let mut shut = false;
    if (on || over) && !pinned {
        let c = ui.interact(zone, e.id.with("cross"), Sense::CLICK);
        if c.hovered() { ui.painter().rect_filled(zone, 4.0, l.line); }
        icon(ui, zone.center(), icons::X, 13.0, if c.hovered() { l.text } else { l.muted });
        c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Закрыть «{name}»", name)));
        shut = c.clicked_by(PointerButton::Primary);
    }
    if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
    e.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("{name}{}", if f.dirty { t!(", изменён") } else { "" })));
    (e.on_hover_text(f.names.join("  ›  ")), shut)
}
