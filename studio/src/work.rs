//! The window of a user. Nothing here knows the configuration: sections, lists and forms come from its metadata.
use crate::access::{Access, Said, Tab};
use crate::app::hide_password;
use crate::forms::{self, Managed};
use crate::icons;
use crate::look::{self, Line, Look, ROW, SMALL, TEXT, bold, caption, icon, icon_button, line, link, main_button, plain_button, sans, text};
use crate::order::{Answer, Merge, Obj, Uses, took};
use crate::preview::Preview;
use crate::project;
use crate::report::{Cook, Window};
use crate::view::sign;
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::form::{Ask, Found, form as inside};
use registr::interp::Interp;
use registr::meta::{Field, Kind};
use registr::ui::{Cell, Edit, Form, LIMIT, Table, balance, label, search, sections as kinds, title};
use registr::sections::{Section, interface};
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

enum Page { List(usize, Table), Balance(usize, Table), Form(Box<Form>), /** The configuration's own form of a list. */ Own(usize, Box<Managed>), Report(Box<Window>), /** Users and sessions. */ Access(Box<Access>) }
/// Where to go when the form is left.
#[derive(Clone, Copy, PartialEq)]
enum Leave { To(usize), Access(Tab), /** An object that was found elsewhere. */ Open(Obj), Quit, /** Another user comes. */ Out, /** Only the top form is closed. */ Top }
/// What is done again after a clash.
#[derive(Clone, Copy, PartialEq)]
enum Again { /** The plain form, and whether it closes. */ Plain(bool), Own(&'static str) }
/// A question or a warning of a module: title, text, answers, who waits.
type Question = (String, String, Vec<(Value, String)>, Value);
pub struct Work { /** Sections of the user, `section` is the one seen. */ parts: Vec<Section>, i: Interp, /** The text the rows of the list were found by, and what is being typed. */ sought: (String, (String, Instant)), name: String, base: String, page: Page, /** Forms of the configuration over the page, the last one is seen. */ over: Vec<Managed>, /** A spreadsheet document shown by itself. */ paper: Option<(Rc<registr::objects::Obj>, String)>, /** A document as it is printed. */ preview: Option<Preview>, cook: Cook, /** The report a thing was opened from. */ back: Option<Box<Window>>, /** Where choices of reports are kept. */ kept: PathBuf, asked: Vec<Question>, find: String, pub dark: bool, note: String, leave: Option<Leave>, pub quit: bool, /** Another user wants to enter. */ pub out: bool, /** His name and his roles, empty in a base without users. */ user: (String, String), /** The section whose list stands beside. */ section: usize, side: bool, /** All the fields of the form are shown. */ all: bool, focus: Option<Id>, reveal: bool, /** Others see this session. */ seated: bool, /** An administrator has ended it. */ ended: Option<Instant>, clash: Option<(Merge, Again)>, /** Where an object is used, over everything else. */ uses: Option<Uses> }

const WIDTH: f32 = 872.0;
/// Fields seen at once; the others are under «Ещё».
fn main_field(k: Kind, f: &Field) -> bool { f.required || !(matches!(f.low.as_str(), "номер" | "код" | "комментарий") || f.low == "дата" && k == Kind::Document) }
fn fields_word(n: usize) -> &'static str { match (n % 10, n % 100) { (1, x) if x != 11 => "поле", (2..=4, x) if !(12..=14).contains(&x) => "поля", _ => "полей" } }

/// Pictures of a configuration are not of our set: the title tells what a section is about.
fn section_icon(i: &Interp, s: &Section) -> &'static str {
    const WORDS: [(&str, &str); 26] = [("настрой", icons::SETTINGS), ("админ", icons::SETTINGS), ("нси", icons::SETTINGS), ("продаж", icons::SHOPPING_CART), ("маркет", icons::PERCENT), ("crm", icons::BRIEFCASE_BUSINESS), ("клиент", icons::BRIEFCASE_BUSINESS), ("закуп", icons::TRUCK), ("достав", icons::TRUCK), ("склад", icons::PACKAGE), ("запас", icons::PACKAGE), ("товар", icons::PACKAGE),
        ("произв", icons::FACTORY), ("казнач", icons::WALLET), ("деньг", icons::WALLET), ("денеж", icons::WALLET), ("банк", icons::LANDMARK), ("касс", icons::WALLET), ("бухг", icons::CALCULATOR), ("финанс", icons::CALCULATOR), ("налог", icons::CALCULATOR), ("кадр", icons::USERS), ("зарплат", icons::USERS), ("персонал", icons::USERS), ("отчет", icons::CHART_COLUMN), ("главное", icons::HOUSE)];
    let low = s.title.to_lowercase().replace('ё', "е");
    if s.own { return WORDS.iter().find(|w| low.contains(w.0)).map_or(icons::LAYERS, |w| w.1) }
    match &s.groups[..] { [(_, g)] => project::icon(i.cfg.objects[g[0]].kind), _ => icons::LIST_TREE }
}

fn roles(i: &Interp) -> String { i.user_roles().iter().map(|r| label(r)).collect::<Vec<_>>().join(", ") }

impl Work {
    pub fn open(xml: &Path, base: &str, name: &str, dark: bool, who: Login) -> Result<Work, String> {
        let i = Interp::open_as(xml, base, who)?;
        let (s, parts) = (kinds(&i), interface(&i));
        let first = s.first().and_then(|s| s.1.first()).map(|m| parts.first().map_or(*m, |p| p.groups[0].1[0])).ok_or_else(|| match &*i.user_name() { "" => "В конфигурации нет документов и справочников".to_string(), u => format!("Пользователю «{u}» не открыт ни один раздел. Права даёт администратор базы.") })?;
        let mut w = Work { parts, sought: (String::new(), (String::new(), Instant::now())), name: name.into(), base: hide_password(base), over: vec![], paper: None, preview: None, cook: Cook::new(xml, base, Login::Pass(i.pass())), back: None, kept: crate::bases::reports(), asked: vec![], page: Page::Balance(first, Table { title: String::new(), head: vec![], rows: vec![], ids: vec![], sel: 0, cut: false, marked: vec![] }), find: String::new(), dark, note: String::new(), leave: None, quit: false, out: false, user: (i.user_name(), roles(&i)), section: 0, side: s.iter().any(|s| s.1.len() > 1), all: false, focus: None, reveal: false, seated: false, ended: None, clash: None, uses: None, i };
        w.go(first);
        w.place();
        Ok(w)
    }
    pub fn user(&self) -> &str { &self.user.0 }
    fn here(&self) -> usize { match &self.page { Page::List(m, _) | Page::Balance(m, _) | Page::Own(m, _) => *m, Page::Form(f) => f.meta, Page::Report(w) => w.meta(), Page::Access(_) => usize::MAX } }
    /// Under this name choices of reports are kept: each user has his own.
    fn mine(&self) -> String { if self.user.0.is_empty() { self.cook.base().into() } else { format!("{}\n{}", self.cook.base(), self.user.0) } }
    fn go(&mut self, m: usize) {
        let o = &self.i.cfg.objects[m];
        let k = o.kind;
        self.leave = None;
        if matches!(&self.page, Page::Own(x, _) if *x == m) { self.i.refresh_lists(); return }
        // from a thing back to the report it was opened from
        if let (Page::Form(f), Some(w)) = (&self.page, &mut self.back) { if f.meta == m { w.again(); if let Some(w) = self.back.take() { self.page = Page::Report(w); self.note.clear(); return } } }
        self.back = None;
        if matches!(&self.page, Page::Report(w) if w.meta() == m) { return }
        self.cook.cancel();
        // the list of the configuration, or ours when there is none or it does not open
        let name = format!("{}.{}.{}", k.ru(), o.name, if matches!(k, Kind::Report | Kind::Processor) { "Форма" } else { "ФормаСписка" });
        let mut failed = String::new();
        if matches!(self.i.find_form(&name), Ok(Found::Form(..))) {
            match self.i.create_form(&name, &Value::Undefined).and_then(|f| match f { Some(f) => self.i.show_form(&f).map(|y| y.then_some(f)), None => Ok(None) }) {
                Ok(Some(f)) => { self.drop_own(); self.i.asks.borrow_mut().retain(|a| !matches!(a, Ask::Open(x) if Rc::ptr_eq(x, &f))); let mut w = Managed::new(f); w.say(&self.i, Ok(())); self.page = Page::Own(m, w.into()); self.note.clear(); return }
                Ok(None) => {}
                Err(x) => failed = format!("Форма списка: {x}"),
            }
        }
        if k == Kind::Constant { self.drop_own(); self.plain(m, None); self.back = None; return }
        if k == Kind::Report {
            match Window::open(&self.i, m, &self.kept, &self.mine()) { Ok(Some(w)) => { self.drop_own(); self.page = Page::Report(w.into()); self.note = failed } Ok(None) => self.note = if failed.is_empty() { format!("У отчёта «{}» нет ни формы, ни схемы компоновки", title(&self.i, m)) } else { failed }, Err(x) => self.note = x }
            return
        }
        self.drop_own();
        let sel = if let Page::List(x, t) = &self.page { if *x == m { t.sel } else { 0 } } else { 0 };
        let r = if matches!(k, Kind::Accum | Kind::Ledger) { balance(&self.i, m).map(|t| Page::Balance(m, t)) } else { { let f = if self.here() == m { self.find.trim().to_string() } else { String::new() }; self.sought.0 = f.clone(); search(&self.i, m, &f) }.map(|mut t| { t.sel = sel.min(t.rows.len().saturating_sub(1)); Page::List(m, t) }) };
        match r { Ok(p) => { self.page = p; self.note = failed } Err(x) => self.note = x }
        self.leave = None;
    }
    /// Asks first when the form was changed.
    fn try_go(&mut self, to: Leave) {
        if let Some(w) = self.over.last() {
            if w.dirty() { self.leave = Some(to) } else { self.left(to) }
            return
        }
        if matches!(&self.page, Page::Form(f) if f.changed) || matches!((&self.page, to), (Page::Access(a), x) if a.dirty() && x != Leave::Access(Tab::Users)) { self.leave = Some(to) } else { self.left(to) }
    }
    fn left(&mut self, to: Leave) {
        self.leave = None;
        if let Some(w) = self.over.last_mut() {
            let r = self.i.close_form(&w.f.clone(), Value::Undefined, false);
            if w.say(&self.i, r) != Some(true) { return }
            self.over.pop();
            self.asks();
            self.anew();
            if to != Leave::Top { self.try_go(to) }
            return
        }
        match to { Leave::Top => {} Leave::To(m) => { if m != self.here() { self.find.clear() } self.go(m); self.place() } Leave::Quit => self.quit = true, Leave::Out => self.out = true, Leave::Access(t) => self.access(t), Leave::Open((m, id)) => { self.find.clear(); self.open_object(m, Some(id)); self.place() } }
    }
    /// The pages of an administrator.
    fn access(&mut self, t: Tab) {
        if let Page::Access(a) = &mut self.page { if a.tab != t { self.find.clear(); a.turn(&self.i, t) } return }
        match Access::open(&self.i) { Ok(mut a) => { a.turn(&self.i, t); self.cook.cancel(); self.drop_own(); self.back = None; self.find.clear(); self.note.clear(); self.page = Page::Access(a.into()); self.section = self.parts.len(); self.side = true } Err(x) => self.note = x }
    }
    fn said(&mut self, s: Said) {
        if let Page::Access(a) = &mut self.page { if !a.note.is_empty() { self.note = std::mem::take(&mut a.note) } }
        let go = if let Page::Access(a) = &mut self.page { a.go.take() } else { None };
        if let Some(x) = go { return self.try_go(Leave::Open(x)) }
        if s == Said::No { return }
        // the base has its first user, and he works here: reports in their threads enter as he does
        let base = self.cook.base().to_string();
        self.cook = Cook::new(&self.i.cfg.root.clone(), &base, Login::Pass(self.i.pass()));
        self.user = (self.i.user_name(), roles(&self.i));
        self.seated = false;
    }
    fn drop_own(&mut self) { if let Page::Own(_, w) = &self.page { let _ = self.i.close_form(&w.f, Value::Undefined, true); } }
    /// A form over the list may have changed what the list shows.
    fn anew(&mut self) { if self.over.is_empty() && matches!(self.page, Page::List(..) | Page::Balance(..) | Page::Own(..)) { let note = std::mem::take(&mut self.note); self.go(self.here()); if self.note.is_empty() { self.note = note } } }
    /// Does what modules asked the window for.
    fn asks(&mut self) {
        let open = self.over.len();
        self.answer();
        if self.over.len() < open { self.anew() }
    }
    fn answer(&mut self) {
        loop {
            let a: Vec<Ask> = self.i.asks.borrow_mut().drain(..).collect();
            if a.is_empty() { break }
            for a in a {
                match a {
                    Ask::Open(f) => match self.over.iter().position(|w| Rc::ptr_eq(&w.f, &f)) { Some(k) => { let w = self.over.remove(k); self.over.push(w) } None => self.over.push(Managed::new(f)) },
                    // an open form that asks to close has changes nobody wrote
                    Ask::Close(f) if inside(&f).open.get() => self.leave = Some(Leave::Top),
                    Ask::Close(f) => self.over.retain(|w| !Rc::ptr_eq(&w.f, &f)),
                    Ask::Object(m, id) => self.plain(m, id),
                    Ask::Section(m) => if self.over.is_empty() { self.go(m); self.place() } else { self.note = format!("У «{}» нет своей формы", title(&self.i, m)) },
                    Ask::Question { text, title, buttons, notify } => self.asked.push((title, text, buttons, notify)),
                    Ask::Warning { text, title, notify } => self.asked.push((title, text, vec![(Value::Undefined, "ОК".into())], notify)),
                    Ask::Sheet { sheet, title, print } => if print { self.preview = Preview::of(sheet, &title) } else { self.paper = Some((sheet, title)) },
                    Ask::Link(t) => self.note = format!("Ссылка: {t}"),
                }
            }
        }
        if let Some(w) = self.over.last_mut() { if !self.i.messages.borrow().is_empty() { w.say(&self.i, Ok(())); } }
    }
    /// True: the window may close.
    pub fn may_close(&mut self) -> bool { if !self.quit { self.try_go(Leave::Quit) } self.quit }
    fn open_object(&mut self, m: usize, id: Option<[u8; 16]>) {
        match self.i.object_form(m, id) { Ok(true) => { self.asks(); return } Ok(false) => {} Err(x) => { self.plain(m, id); self.note = format!("Форма: {x}"); return } }
        self.plain(m, id)
    }
    /// The form made from the metadata.
    fn plain(&mut self, m: usize, id: Option<[u8; 16]>) {
        match Form::open(&self.i, m, id) {
            Ok(f) => {
                let k = self.i.cfg.objects[m].kind;
                if matches!(self.page, Page::Report(_)) { self.cook.cancel(); if let Page::Report(w) = std::mem::replace(&mut self.page, Page::Balance(m, Table::default())) { self.back = Some(w) } }
                self.focus = f.fields.iter().position(|x| main_field(k, x)).map(|k| Id::unique(("field", k)));
                self.all = false;
                self.page = Page::Form(f.into());
                self.note.clear();
            }
            Err(x) => self.note = x,
        }
    }
    fn write(&mut self, close: bool) {
        let Page::Form(f) = &mut self.page else { return };
        let m = f.meta;
        let doc = self.i.cfg.objects[m].kind == Kind::Document;
        let mode = if !doc { None } else if close || f.posted { Some("Проведение") } else { Some("Запись") };
        let name = title(&self.i, m);
        if f.write(&self.i, mode) {
            if close && f.error.is_none() { self.go(m) }
            self.note = format!("{name}: {}", if mode == Some("Проведение") { "проведено" } else { "записано" });
        } else {
            if let Ok(Some(c)) = self.i.clash(f.object()) { f.error = None; self.note.clear(); return self.clashed(c, Again::Plain(close)) }
            // a field with a mistake must be seen
            let k = self.i.cfg.objects[m].kind;
            self.all |= f.fields.iter().zip(&f.cells).any(|(x, c)| c.bad && !main_field(k, x));
            self.note.clear();
        }
    }
    /// Marks the chosen row of a list for deletion, or takes the mark off.
    fn mark(&mut self) {
        let Page::List(m, t) = &self.page else { return };
        let (m, Some(Some(id))) = (*m, t.ids.get(t.sel)) else { return };
        if !self.i.cfg.objects[m].kind.stored() { return }
        let (x, name) = ((m, *id), self.i.text(&Value::Ref(m, *id)).unwrap_or_default());
        let r = self.i.turn_mark(x);
        let said: Vec<String> = self.i.messages.borrow_mut().drain(..).collect();
        self.go(m);
        self.note = match r { Ok(true) => format!("Помечено на удаление: {name}"), Ok(false) => format!("Пометка снята: {name}"), Err(x) => said.into_iter().chain([x.to_string()]).collect::<Vec<_>>().join(" ") };
    }
    fn find_uses(&mut self, x: Obj) { match Uses::of(&self.i, x) { Ok(u) => self.uses = Some(u), Err(x) => self.note = x } }
    fn used(&mut self, l: &Look, ui: &mut Ui) {
        let Some(u) = &mut self.uses else { return };
        let (back, go) = u.draw(ui, l, &self.i);
        if back || go.is_some() { self.uses = None }
        let Some((m, id)) = go else { return };
        // over a form of the configuration another one opens; the page itself gives way and asks first
        if self.over.is_empty() { self.try_go(Leave::Open((m, id))) } else { if let Err(x) = self.i.show_ref(&Value::Ref(m, id)) { self.note = x.to_string() } self.asks() }
    }
    /// The object was changed by another: takes what does not cross at once, asks about the rest.
    fn clashed(&mut self, c: registr::clash::Clash, again: Again) {
        let name = match (again, &self.page) { (Again::Plain(_), Page::Form(f)) => self.i.get(f.object(), "ссылка").and_then(|v| self.i.text(&v)).unwrap_or_default(), _ => self.over.last().map(|w| w.name(&self.i)).unwrap_or_default() };
        let m = Merge::new(c, name);
        if m.clash.points.is_empty() { self.merge(m, again) } else { self.clash = Some((m, again)) }
    }
    fn merge(&mut self, m: Merge, again: Again) {
        match again {
            Again::Plain(close) => {
                let Page::Form(f) = &mut self.page else { return };
                self.i.settle(f.object(), &m.clash, &m.theirs);
                if let Err(x) = f.again(&self.i) { self.note = x; return }
                self.write(close);
            }
            Again::Own(c) => { let own = if let Page::Own(_, w) = &mut self.page { Some(&mut **w) } else { None }; let Some(w) = self.over.last_mut().or(own) else { return }; w.merged(&self.i, &m.clash, &m.theirs, c); w.run(&self.i); self.asks(); self.took_clash() }
        }
        let who = if m.clash.who.is_empty() { "В базе" } else { &m.clash.who };
        if let (None, Some(t)) = (&self.clash, took(&m.clash, who)) { if !self.note.is_empty() { self.note.push_str(". ") } self.note.push_str(&format!("Объединено с изменениями другого. {t}")) }
    }
    /// A form of the configuration has met a clash or asks where its object is used.
    fn took_clash(&mut self) {
        let own = if let Page::Own(_, w) = &mut self.page { Some(&mut **w) } else { None };
        let Some(w) = self.over.last_mut().or(own) else { return };
        let (c, u) = (w.clash.take(), w.uses.take());
        if let Some((c, n)) = c { self.clashed(c, Again::Own(n)) }
        if let Some(x) = u { self.find_uses(x) }
    }
    fn open_selected(&mut self) { if let Page::List(m, t) = &self.page { if let Some(Some(id)) = t.ids.get(t.sel) { self.open_object(*m, Some(*id)) } } }
    /// Looks for the text in the whole list when only its first rows are at hand.
    fn seek(&mut self, ctx: &Context) {
        let Page::List(m, t) = &self.page else { return };
        let f = self.find.trim();
        if f == self.sought.0 || self.sought.0.is_empty() && !t.cut { return }
        if self.sought.1.0 != f { self.sought.1 = (f.into(), Instant::now()) }
        if self.sought.1.1.elapsed() < PAUSE { ctx.request_repaint_after(PAUSE); return }
        let (m, f) = (*m, f.to_string());
        match search(&self.i, m, &f) { Ok(t) => { self.page = Page::List(m, t); self.reveal = true } Err(x) => self.note = x }
        self.sought.0 = f;
    }
    fn shown(&self, t: &Table) -> Vec<usize> { let f = self.find.trim().to_lowercase(); if f == self.sought.0.to_lowercase() { return (0..t.rows.len()).collect() } (0..t.rows.len()).filter(|k| f.is_empty() || t.rows[*k].iter().any(|x| x.to_lowercase().contains(&f))).collect() }
    fn step(&mut self, by: isize) {
        let Page::List(_, t) = &self.page else { return };
        let s = self.shown(t);
        let at = s.iter().position(|k| *k == t.sel).map_or(0, |a| (a as isize + by).clamp(0, s.len().max(1) as isize - 1) as usize);
        if let (Page::List(_, t), Some(k)) = (&mut self.page, s.get(at)) { t.sel = *k; self.reveal = true }
    }
    fn keys(&mut self, ctx: &Context) {
        if egui::Popup::is_any_open(ctx) { return }
        let form = matches!(self.page, Page::Form(_));
        if !self.asked.is_empty() { return }
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if self.leave.is_some() || self.clash.is_some() { return }
        if self.uses.is_some() { if hit(Modifiers::NONE, Key::Escape) { self.uses = None } return }
        if let Some(p) = &mut self.preview { if p.keys(ctx) { self.preview = None } return }
        if self.paper.is_some() { if hit(Modifiers::NONE, Key::Escape) { self.paper = None } return }
        let over = !self.over.is_empty();
        let own = match &mut self.page { _ if over => self.over.last_mut(), Page::Own(_, w) => Some(&mut **w), _ => None };
        if let Some(w) = own {
            let (i, list) = (&self.i, w.is_list(&self.i));
            if hit(Modifiers::COMMAND, Key::Enter) { w.main(i) }
            else if hit(Modifiers::COMMAND, Key::S) && !list { w.write() }
            else if hit(Modifiers::NONE, Key::Insert) { w.insert() }
            else if hit(Modifiers::NONE, Key::F5) { w.refresh(i) }
            else if list && ctx.memory(|m| m.focused().is_none()) {
                if hit(Modifiers::NONE, Key::ArrowDown) { w.step(i, 1) }
                if hit(Modifiers::NONE, Key::ArrowUp) { w.step(i, -1) }
                if hit(Modifiers::NONE, Key::Enter) { w.enter(i) }
                if hit(Modifiers::NONE, Key::Delete) { w.mark(i) }
            }
            if over && hit(Modifiers::NONE, Key::Escape) { self.try_go(Leave::Top) }
            return
        }
        if let Page::Access(a) = &mut self.page { if hit(Modifiers::COMMAND, Key::F) { self.focus = Some(Id::unique("find")) } let s = a.keys(ctx, &self.i); return self.said(s) }
        if let Page::Report(w) = &mut self.page { let a = w.keys(ctx, &self.i, &mut self.cook); self.report_asks(a); return }
        if form {
            if hit(Modifiers::COMMAND, Key::Enter) { self.write(true) }
            else if hit(Modifiers::COMMAND, Key::S) { self.write(false) }
            else if hit(Modifiers::NONE, Key::Insert) { if let Page::Form(f) = &mut self.page { if !f.tabs.is_empty() { f.add_row(0); f.changed = true } } }
            else if hit(Modifiers::NONE, Key::Escape) { let m = self.here(); self.try_go(Leave::To(m)) }
        } else {
            if hit(Modifiers::COMMAND, Key::F) { self.focus = Some(Id::unique("find")) }
            if hit(Modifiers::NONE, Key::F5) { let m = self.here(); self.go(m) }
            if hit(Modifiers::NONE, Key::Insert) { if let Page::List(m, _) = self.page { self.open_object(m, None); return } }
            if ctx.memory(|m| m.focused().is_none()) && hit(Modifiers::NONE, Key::Delete) { self.mark() }
            if hit(Modifiers::NONE, Key::ArrowDown) { self.step(1) }
            if hit(Modifiers::NONE, Key::ArrowUp) { self.step(-1) }
            if hit(Modifiers::NONE, Key::Escape) { self.find.clear() }
            if hit(Modifiers::NONE, Key::Enter) { self.open_selected() }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if !look::ready(&ctx, self.dark) { return }
        let l = look::of(self.dark);
        if !self.seated {
            self.seated = true;
            let c = ctx.clone();
            // without it the work goes on, only others do not see it
            if let Err(x) = self.i.sit(self.cook.base(), move || c.request_repaint()) { eprintln!("Сеанс не отмечен в базе: {x}") }
            if let Page::Access(a) = &mut self.page { a.again(&self.i) }
        }
        if self.i.act(ctx.input(|i| !i.events.is_empty())) && self.ended.is_none() { self.ended = Some(Instant::now()) }
        if let Some(t) = self.ended { return self.farewell(l, &ctx, ui, t) }
        self.keys(&ctx);
        // `ПодключитьОбработчикОжидания`: not while a question is open
        if self.asked.is_empty() && self.i.idle_at().is_some() {
            for (f, r) in self.i.idle(std::time::Instant::now()) {
                let own = if let Page::Own(_, w) = &mut self.page { Some(&mut **w) } else { None };
                match self.over.iter_mut().chain(own).find(|w| Rc::ptr_eq(&w.f, &f)) { Some(w) => { w.say(&self.i, r); } None => if let Err(x) = r { self.note = x.to_string() } }
            }
            self.asks();
            if let Some(t) = self.i.idle_at() { ctx.request_repaint_after(t.saturating_duration_since(std::time::Instant::now())) }
        }
        let plain = Frame::NONE.fill(l.side);
        Panel::top("top").exact_size(48.0).show_separator_line(false).frame(plain.inner_margin(Margin { right: 12, ..Margin::ZERO })).show(ui, |ui| self.top(l, ui));
        Panel::left("rail").exact_size(48.0).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| self.rail(l, ui));
        if self.side { Panel::left("sections").resizable(true).default_size(220.0).size_range(160.0..=400.0).show_separator_line(false).frame(plain.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 8 })).show(ui, |ui| self.sections(l, ui)); }
        egui::CentralPanel::default().frame(Frame::NONE.fill(l.bg).stroke(Stroke::new(1.0, l.line)).corner_radius(egui::CornerRadius { nw: 8, ..egui::CornerRadius::ZERO })).show(ui, |ui| {
            if let Some(p) = &mut self.preview { if p.draw(ui, l) { self.preview = None } return }
            if self.uses.is_some() { let side = ((ui.available_width() - WIDTH) / 2.0).clamp(16.0, 120.0); Frame::NONE.inner_margin(Margin { left: side as i8, right: side as i8, top: 16, bottom: 8 }).show(ui, |ui| self.used(l, ui)); return }
            if self.paper.is_none() && self.over.is_empty() { if let Page::Access(a) = &mut self.page { let s = a.draw(ui, l, &self.i, &self.find); self.said(s); return } }
            if self.paper.is_none() && self.over.is_empty() { if let Page::Report(w) = &mut self.page { w.tick(&ctx, &self.i, &mut self.cook); let a = w.draw(ui, l, &self.i, &mut self.cook); self.report_asks(a); return } }
            let side = ((ui.available_width() - WIDTH) / 2.0).clamp(16.0, 1000.0);
            Frame::NONE.inner_margin(Margin { left: side as i8, right: side as i8, top: 16, bottom: 8 }).show(ui, |ui| if self.paper.is_some() { self.paper(l, ui) } else if !self.over.is_empty() || matches!(self.page, Page::Own(..)) { self.managed(l, ui) } else if matches!(self.page, Page::Form(_)) { self.form(l, ui) } else { self.table(l, ui) });
        });
        if let Some((t, m, b, _)) = self.asked.first() {
            if let Some(v) = forms::dialog(&ctx, l, t, m, b) {
                let n = self.asked.remove(0).3;
                let r = self.i.notify(&n, v);
                let own = if let Page::Own(_, w) = &mut self.page { Some(&mut **w) } else { None };
                match self.over.last_mut().or(own) { Some(w) => { w.say(&self.i, r); } None => if let Err(x) = r { self.note = x.to_string() } }
                self.asks();
                ctx.request_repaint();
            }
            return
        }
        if let Some((m, again)) = &mut self.clash {
            let again = *again;
            if let Some(a) = m.draw(&ctx, l) { if let Some((m, _)) = self.clash.take() { if a == Answer::Write { self.merge(m, again) } } ctx.request_repaint() }
            return
        }
        if self.leave.is_some() { self.question(l, &ctx); if self.leave.is_none() { ctx.request_repaint() } return }
        if let Some(f) = self.focus.take() { ctx.memory_mut(|m| m.request_focus(f)); ctx.request_repaint() }
    }
    /// An administrator has ended the session: there is nothing more to do here.
    fn farewell(&mut self, l: &Look, ctx: &Context, ui: &mut Ui, since: Instant) {
        const WAIT: u64 = 20;
        let left = WAIT.saturating_sub(since.elapsed().as_secs());
        egui::CentralPanel::default().frame(Frame::NONE.fill(l.side)).show(ui, |ui| ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 80.0).max(16.0));
            ui.label(RichText::new("Администратор завершил ваш сеанс").font(bold(20.0)));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("Программа закроется через {left} с. Войти можно снова, когда он разрешит.")).color(l.muted));
            ui.add_space(16.0);
            if main_button(ui, l, icons::LOG_OUT, "Закрыть", "").clicked() { self.quit = true }
        }));
        if left == 0 { self.quit = true }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    fn paper(&mut self, l: &Look, ui: &mut Ui) {
        let Some((o, t)) = self.paper.clone() else { return };
        let mut done = crate::sheets::Done::default();
        ui.horizontal(|ui| {
            if icon_button(ui, l, icons::ARROW_LEFT, "Назад Esc", false).clicked() { self.paper = None }
            ui.label(RichText::new(&t).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| crate::sheets::buttons(ui, l, &|| Some(o.clone()), &t, &mut done));
        });
        ui.add_space(8.0);
        let bottom = ui.max_rect().bottom();
        crate::sheets::view(ui, l, &o, Id::unique("paper"), bottom, false, &mut done);
        if let Some((r, c)) = done.open { let d = registr::sheet::sheet(&o).and_then(|s| s.data.borrow().rows.get(r).and_then(|x| x.cells.get(&c)).and_then(|x| x.details.clone())); if let Some(d @ Value::Ref(..)) = d { self.paper = None; if let Err(x) = self.i.show_ref(&d) { self.note = x.to_string() } self.asks() } }
        if done.print { self.preview = Preview::of(o, &t) }
        if let Some(t) = done.said { self.note = t }
    }
    fn report_asks(&mut self, a: crate::report::Asks) {
        if let Some(t) = a.said { self.note = t }
        if a.print { if let Page::Report(w) = &self.page { self.preview = w.paper().and_then(|d| Preview::of(d, w.title())) } }
        if let Some(v) = a.open { if let Err(x) = self.i.show_ref(&v) { self.note = x.to_string() } self.asks() }
    }
    /// The top form of the configuration, or its list.
    fn managed(&mut self, l: &Look, ui: &mut Ui) {
        let own = if let Page::Own(_, w) = &mut self.page { Some(&mut **w) } else { None };
        let (w, root) = match self.over.last_mut() { Some(w) => (w, false), None => match own { Some(w) => (w, true), None => return } };
        let back = w.draw(ui, l, &self.i, root);
        w.run(&self.i);
        self.took_clash();
        self.asks();
        if back { self.try_go(Leave::Top) }
    }
    /// Whether the page is a list to look in.
    fn searches(&self) -> bool { !(!self.over.is_empty() || matches!(self.page, Page::Form(_) | Page::Own(..) | Page::Report(_)) || matches!(&self.page, Page::Access(a) if a.tab == Tab::Now) || self.preview.is_some() || self.uses.is_some()) }
    fn top(&mut self, l: &Look, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.horizontal_centered(|ui| {
            sign(ui, self.dark);
            ui.label(RichText::new(&self.name).font(bold(TEXT))).on_hover_text(format!("База: {}", self.base));
            ui.add_space(16.0);
            // what is said ends before the search, and is read whole under the pointer
            let room = if self.searches() { (full.center().x - 226.0 - ui.cursor().left()).max(40.0) } else { ui.available_width() - 96.0 };
            ui.allocate_ui_with_layout(vec2(room.max(40.0), 32.0), Layout::left_to_right(Align::Center), |ui| { ui.add(egui::Label::new(RichText::new(&self.note).size(SMALL).color(l.muted)).truncate()); });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.user.0.is_empty() { self.who(l, ui) }
                if icon_button(ui, l, icons::SUN_MOON, "Светлая или тёмная тема", false).clicked() { self.dark = !self.dark }
            });
        });
        if !self.searches() { return }
        let w = 420.0f32.min(full.width() - 400.0);
        if w < 120.0 { return }
        let r = egui::Rect::from_center_size(full.center(), vec2(w, 32.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| { let f = look::field(ui, l, "find", "Найти в списке, Ctrl+F", &mut self.find); if f.changed() { self.step(0); } });
        self.seek(ui.ctx());
    }
    /// Who works here, and the way for another one.
    fn who(&mut self, l: &Look, ui: &mut Ui) {
        let m = icon_button(ui, l, icons::USER, &self.user.0, false);
        m.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Пользователь: {}", self.user.0)));
        let id = egui::Popup::default_response_id(&m);
        if egui::Popup::is_id_open(ui.ctx(), id) && ui.input(|i| i.key_pressed(Key::Escape)) { m.request_focus() }
        let out = egui::Popup::menu(&m).width(230.0).show(|ui| {
            for (t, f, c, h) in [(&self.user.0, bold(TEXT), l.text, 28.0), (&self.user.1, sans(SMALL), l.muted, 22.0)] { if !t.is_empty() { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()); text(ui, r.left_center() + vec2(8.0, 0.0), t, f, c, r.width() - 16.0); resp.on_hover_text(t); } }
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
            look::rule(ui, r, l);
            // the studio listens to one connection: under a debugger the user stays
            let debug = std::env::var_os("REGISTR_DEBUG").is_some();
            let go = ui.add_enabled_ui(!debug, |ui| line(ui, l, Line { icon: icons::LOG_OUT, label: "Сменить пользователя", ..Default::default() }).on_disabled_hover_text("Под отладкой запустите программу заново").clicked()).inner;
            // the keyboard does not close a menu by itself
            if go { ui.close() }
            go
        });
        if out.is_some_and(|x| x.inner) { self.try_go(Leave::Out) }
    }
    /// The section stays while it has the thing, else the first one that has it.
    fn place(&mut self) { let m = self.here(); if !self.parts.get(self.section).is_some_and(|s| s.has(m)) { if let Some(n) = self.parts.iter().position(|s| s.has(m)) { self.section = n } } }
    fn rail(&mut self, l: &Look, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut to = None;
        // the last place is for the administrator
        let admin = self.i.is_admin();
        let h = ui.available_height() - if admin { 40.0 } else { 0.0 };
        ScrollArea::vertical().id_salt("rail").auto_shrink(false).max_height(h).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| for (n, s) in self.parts.iter().enumerate() {
            if icon_button(ui, l, section_icon(&self.i, s), &s.title, n == self.section).clicked() { to = Some(n) }
        });
        if admin && icon_button(ui, l, icons::DATABASE, "Настройки базы", self.section == self.parts.len()).clicked() { return self.try_go(Leave::Access(Tab::Users)) }
        let Some(n) = to else { return };
        // a section of one thing opens it, others open their list
        if let [(_, g)] = &self.parts[n].groups[..] { if let [m] = g[..] { self.section = n; return self.try_go(Leave::To(m)) } }
        self.side = !self.side || self.section != n;
        self.section = n
    }
    fn sections(&mut self, l: &Look, ui: &mut Ui) {
        if let (Page::Access(a), true) = (&mut self.page, self.section == self.parts.len()) { if let Some(t) = a.side(l, ui) { self.try_go(Leave::Access(t)) } return }
        let Some(s) = self.parts.get(self.section) else { return };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        text(ui, pos2(r.left() + 8.0, r.center().y), &s.title, bold(TEXT), l.text, r.width() - 16.0);
        let here = self.here();
        let rows: Vec<Result<usize, &str>> = s.groups.iter().flat_map(|(t, g)| std::iter::once(Err(t.as_str())).chain(g.iter().map(|m| Ok(*m)))).skip((s.groups.len() == 1 && s.groups[0].0 == s.title) as usize).collect();
        let mut go = None;
        ScrollArea::vertical().id_salt(("sections", self.section)).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, seen| for r in &rows[seen] {
            match r {
                Err(t) => { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover()); text(ui, pos2(r.left() + 8.0, r.bottom() - 11.0), t, sans(SMALL), l.muted, r.width() - 16.0); }
                Ok(m) => if line(ui, l, Line { icon: project::icon(self.i.cfg.objects[*m].kind), label: &title(&self.i, *m), on: *m == here, ..Default::default() }).clicked() { go = Some(*m) }
            }
        });
        if let Some(m) = go { self.try_go(Leave::To(m)) }
    }
    fn table(&mut self, l: &Look, ui: &mut Ui) {
        let (m, t, edit) = match &self.page { Page::List(m, t) => (*m, t, true), Page::Balance(m, t) => (*m, t, false), Page::Form(_) | Page::Own(..) | Page::Report(_) | Page::Access(_) => return };
        let (mut create, mut again, mut open, mut sel) = (false, false, false, None);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&t.title).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if edit { create = main_button(ui, l, icons::PLUS, "Создать", "Ins").clicked() }
                again = icon_button(ui, l, icons::REFRESH_CW, "Обновить F5", false).clicked();
            });
        });
        ui.add_space(8.0);
        // the state of a document is an icon before the row
        let doc = self.i.cfg.objects[m].kind == Kind::Document;
        let state = doc || t.marked.iter().any(|m| *m);
        let cols = t.head.len() - doc as usize;
        let shown = self.shown(t);
        let w = ui.available_width() - 40.0 * state as u8 as f32;
        // a column is as wide as its texts ask, but neither a short nor a long one takes too little or too much
        let need: Vec<f32> = (0..cols).map(|n| t.rows.iter().take(50).map(|r| r[n].chars().count()).chain([t.head[n].0.chars().count()]).max().unwrap_or(0).clamp(9, 36) as f32 + 3.0).collect();
        let share: Vec<f32> = need.iter().map(|x| x / need.iter().sum::<f32>()).collect();
        let cell = |ui: &Ui, r: egui::Rect, n: usize, s: &str, f, c| {
            let one = w * share[n];
            let x = r.left() + 40.0 * state as u8 as f32 + w * share[..n].iter().sum::<f32>();
            if t.head[n].1 { let g = ui.painter().layout_no_wrap(s.into(), f, c); ui.painter().galley(pos2(x + one - 10.0 - g.size().x, r.center().y - g.size().y / 2.0), g, c); } else { text(ui, pos2(x + 10.0, r.center().y), s, f, c, one - 20.0); }
        };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        for n in 0..cols { cell(ui, r, n, &t.head[n].0, sans(SMALL), l.muted) }
        if shown.is_empty() {
            let (a, b) = if self.find.trim().is_empty() { ("Пока ничего нет", if edit { "Нажмите «Создать»" } else { "Проведите документ, и остатки появятся здесь" }) } else { ("Ничего не найдено", "Измените текст поиска или нажмите Esc") };
            ui.add_space(16.0);
            ui.label(RichText::new(a).font(bold(TEXT)));
            ui.label(RichText::new(b).color(l.muted));
        }
        let foot = if t.cut { 24.0 } else { 0.0 };
        let area = ScrollArea::vertical().id_salt(("table", m)).auto_shrink(false).max_height(ui.available_height() - foot);
        let area = if self.reveal { shown.iter().position(|k| *k == t.sel).map_or(area.clone(), |at| { let h = ui.available_height(); let id = ui.make_persistent_id(Id::unique("seen")); let top = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0); let y = at as f32 * 36.0; if y < top { area.vertical_scroll_offset(y) } else if y + 36.0 > top + h - foot { area.vertical_scroll_offset(y + 36.0 - h + foot) } else { area } }) } else { area };
        let seen = ui.make_persistent_id(Id::unique("seen"));
        let out = area.show_rows(ui, 36.0, shown.len(), |ui, rows| for k in &shown[rows] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), if edit { Sense::click() } else { Sense::hover() });
            let on = edit && *k == t.sel;
            if on || resp.hovered() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); }
            look::rule(ui, r, l);
            let marked = t.marked.get(*k) == Some(&true);
            if marked {
                icon(ui, pos2(r.left() + 20.0, r.center().y), icons::TRASH_2, 17.0, l.muted);
                ui.interact(egui::Rect::from_min_size(r.min, vec2(40.0, 36.0)), resp.id.with("state"), Sense::hover()).on_hover_text("Помечен на удаление. Del снимет пометку");
            } else if doc {
                let posted = t.rows[*k].last().is_some_and(|s| s == "Проведён");
                icon(ui, pos2(r.left() + 20.0, r.center().y), if posted { icons::CIRCLE_CHECK } else { icons::CIRCLE_DASHED }, 17.0, l.muted);
                ui.interact(egui::Rect::from_min_size(r.min, vec2(40.0, 36.0)), resp.id.with("state"), Sense::hover()).on_hover_text(if posted { "Проведён" } else { "Записан, не проведён" });
            }
            for n in 0..cols { cell(ui, r, n, &t.rows[*k][n], sans(TEXT), if marked { l.muted } else { l.text }) }
            if resp.clicked() { sel = Some(*k) }
            if resp.double_clicked() { sel = Some(*k); open = true }
        });
        ui.data_mut(|d| d.insert_temp(seen, out.state.clamped_offset().y));
        if t.cut { caption(ui, l, &format!("Показаны первые {LIMIT} строк")) }
        self.reveal = false;
        if let (Some(k), Page::List(_, t)) = (sel, &mut self.page) { t.sel = k }
        if create { self.open_object(m, None) } else if open { self.open_selected() } else if again { self.go(m) }
    }
    fn form(&mut self, l: &Look, ui: &mut Ui) {
        let Page::Form(f) = &mut self.page else { return };
        let m = f.meta;
        let kind = self.i.cfg.objects[m].kind;
        let doc = kind == Kind::Document;
        let (mut back, mut write, mut all, mut uses) = (false, None, self.all, false);
        ui.horizontal(|ui| {
            if kind != Kind::Constant { back = icon_button(ui, l, icons::ARROW_LEFT, "К списку Esc", false).clicked() }
            let number = f.fields.iter().zip(&f.cells).find(|(x, _)| matches!(x.low.as_str(), "номер" | "код")).and_then(|(_, c)| if let Edit::Text(s) = &c.edit { Some(s.trim().to_string()) } else { None }).unwrap_or_default();
            ui.label(RichText::new(format!("{} {}", title(&self.i, m), if f.saved { number.as_str() } else { "(новый)" })).font(bold(20.0)));
            if f.saved && doc { let (r, h) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover()); icon(ui, r.center(), if f.posted { icons::CIRCLE_CHECK } else { icons::CIRCLE_DASHED }, 18.0, if f.posted { l.acc } else { l.muted }); h.on_hover_text(if f.posted { "Проведён" } else { "Записан, не проведён" }); }
            if f.changed { caption(ui, l, "изменён") }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if kind == Kind::Constant { if main_button(ui, l, icons::CHECK, "Записать", "Ctrl+S").clicked() { write = Some(false) } return }
                if main_button(ui, l, icons::CHECK, if doc { "Провести и закрыть" } else { "Записать и закрыть" }, "Ctrl+Enter").clicked() { write = Some(true) }
                if icon_button(ui, l, icons::SAVE, "Записать Ctrl+S", false).clicked() { write = Some(false) }
                if f.saved && icon_button(ui, l, icons::LINK, "Где используется", false).clicked() { uses = true }
            });
        });
        ui.add_space(12.0);
        ScrollArea::vertical().id_salt("form").auto_shrink(false).show(ui, |ui| {
            if let Some((t, m)) = &f.error {
                Frame::NONE.stroke(Stroke::new(1.0, l.err)).corner_radius(6.0).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(t).font(bold(TEXT)).color(l.err)); ui.label(m.join("\n")); });
                ui.add_space(12.0);
            }
            let (first, rest): (Vec<usize>, Vec<usize>) = (0..f.fields.len()).partition(|k| main_field(kind, &f.fields[*k]));
            let mut grid = |ui: &mut Ui, v: &[usize]| for three in v.chunks(3) {
                ui.columns(3, |c| for (ui, k) in c.iter_mut().zip(three) {
                    let x = f.fields[*k].clone();
                    let flag = matches!(f.cells[*k].edit, Edit::Flag(_));
                    if flag { ui.add_space(22.0) } else { caption(ui, l, &format!("{}{}", x.label(), if x.required { " *" } else { "" })); ui.add_space(2.0) }
                    let words = x.label();
                    let hint = if flag { &words } else if !f.saved && matches!(x.low.as_str(), "номер" | "код") { "Присвоится при записи" } else { "" };
                    if !f.choices.is_empty() || x.ty.refs.is_empty() { let o = if x.ty.refs.is_empty() { vec![] } else { f.options(&x) }; f.changed |= editor(ui, l, &self.i, Id::unique(("field", *k)), &x, &mut f.cells[*k], &o, hint) }
                });
                ui.add_space(10.0);
            };
            grid(ui, &first);
            if !rest.is_empty() {
                if link(ui, l, if all { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, &format!("Ещё {} {}", rest.len(), fields_word(rest.len()))).clicked() { all = !all }
                if all { grid(ui, &rest) }
            }
            for n in 0..f.tabs.len() {
                ui.add_space(8.0);
                if f.tabs.len() > 1 { ui.label(RichText::new(label(&self.i.cfg.objects[m].tabs[f.tabs[n].index].name)).font(bold(TEXT))); }
                let fields = f.tabs[n].fields.clone();
                let options: Vec<_> = fields.iter().map(|x| if x.ty.refs.is_empty() { vec![] } else { f.options(x) }).collect();
                let w = (ui.available_width() - 32.0) / fields.len().max(1) as f32;
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                for (k, x) in fields.iter().enumerate() {
                    let at = r.left() + w * k as f32;
                    if x.ty.num.is_some() { let g = ui.painter().layout_no_wrap(x.label(), sans(SMALL), l.muted); ui.painter().galley(pos2(at + w - 18.0 - g.size().x, r.center().y - g.size().y / 2.0), g, l.muted); } else { text(ui, pos2(at + 10.0, r.center().y), &x.label(), sans(SMALL), l.muted, w - 16.0); }
                }
                let mut gone = None;
                for row in 0..f.tabs[n].rows.len() {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    look::rule(ui, r, l);
                    for (k, x) in fields.iter().enumerate() {
                        let c = egui::Rect::from_min_size(pos2(r.left() + w * k as f32, r.top() + 4.0), vec2(w - 8.0, 32.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(c), |ui| f.changed |= editor(ui, l, &self.i, Id::unique(("cell", n, row, k)), x, &mut f.tabs[n].rows[row][k], &options[k], ""));
                    }
                    let c = egui::Rect::from_min_size(pos2(r.right() - 32.0, r.top() + 4.0), vec2(32.0, 32.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(c), |ui| if icon_button(ui, l, icons::X, "Удалить строку", false).clicked() { gone = Some(row) });
                }
                if let Some(r) = gone { f.tabs[n].rows.remove(r); f.changed = true }
                if link(ui, l, icons::PLUS, "Строка").on_hover_text("Ins").clicked() { f.add_row(n); f.changed = true; self.focus = Some(Id::unique(("cell", n, f.tabs[n].rows.len() - 1, 0usize))) }
            }
        });
        self.all = all;
        if uses { if let Ok(Value::Ref(m, id)) = self.i.get(f.object(), "ссылка") { return self.find_uses((m, id)) } }
        if back { self.try_go(Leave::To(m)) } else if let Some(c) = write { self.write(c) }
    }
    fn question(&mut self, l: &Look, ctx: &Context) {
        let (mut write, mut drop, mut stay) = (false, false, false);
        let m = egui::Modal::new(Id::unique("leave")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Записать изменения?").size(15.0));
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let y = main_button(ui, l, icons::SAVE, "Записать", "Enter");
                if ui.memory(|m| m.focused().is_none()) { y.request_focus() }
                write = y.clicked();
                drop = plain_button(ui, l, "", "Не записывать", "").clicked();
                stay = plain_button(ui, l, "", "Отмена", "Esc").clicked();
            });
        });
        let Some(to) = self.leave else { return };
        if let (true, Some(w)) = (write || drop, self.over.last_mut()) {
            self.leave = None;
            let ok = drop || w.settle(&self.i) && w.write_now(&self.i);
            if ok { self.left(to) } else { self.took_clash() }
            return
        }
        if let (Page::Access(a), true) = (&mut self.page, write) { self.leave = None; let s = a.save(&self.i); if let Some(s) = s { self.said(s); self.left(to) } return }
        if write { self.leave = None; self.write(false); if matches!(&self.page, Page::Form(f) if !f.changed) { self.left(to) } } else if drop { self.left(to) } else if stay || m.should_close() { self.leave = None }
    }
}
/// A text is looked for when typing has stopped for a moment.
pub const PAUSE: std::time::Duration = std::time::Duration::from_millis(250);
/// What was typed to find a value, since when, and what the base has found.
#[derive(Clone, Default)]
struct Sought { text: String, since: Option<Instant>, found: std::sync::Arc<Vec<registr::ui::Choice>> }
/// The control for a value; true: changed by the person.
#[allow(clippy::too_many_arguments)]
/// Enter leads to the next field: the one drawn after this in the same pass takes the focus.
fn pass_focus(ui: &Ui) { let n = ui.ctx().cumulative_pass_nr(); ui.data_mut(|d| d.insert_temp(Id::unique("next field"), n)); }
fn focus_next(ui: &Ui, r: &egui::Response) -> bool {
    let (at, n) = (Id::unique("next field"), ui.ctx().cumulative_pass_nr());
    let next = ui.data(|d| d.get_temp::<u64>(at)) == Some(n);
    if next { ui.data_mut(|d| d.remove_temp::<u64>(at)); r.request_focus() }
    next
}
pub fn editor(ui: &mut Ui, l: &Look, i: &Interp, id: Id, x: &Field, c: &mut Cell, options: &[registr::ui::Choice], hint: &str) -> bool {
    let mut changed = false;
    match &mut c.edit {
        Edit::Text(s) => {
            let e = egui::TextEdit::singleline(s).id(id).hint_text(RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)).align(if x.ty.num.is_some() { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER });
            let r = ui.add(e);
            // who comes by a key types over what is there, as in any table
            let came = focus_next(ui, &r) || r.gained_focus() && ui.input(|k| k.key_pressed(Key::Tab));
            // the module may put its value there a moment later: it is taken whole, too
            let (whole, was) = (id.with("whole"), ui.data(|d| d.get_temp::<String>(id.with("whole"))));
            if r.changed() || !came && !r.has_focus() { ui.data_mut(|d| d.remove_temp::<String>(whole)); }
            else if came || was.is_some_and(|t| t != *s) { ui.data_mut(|d| d.insert_temp(whole, s.clone())); if let Some(mut t) = egui::TextEdit::load_state(ui.ctx(), id) { t.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(s.chars().count())))); t.store(ui.ctx(), id) } }
            if r.lost_focus() && ui.input(|k| k.key_pressed(Key::Enter) && k.modifiers.is_none()) { pass_focus(ui) }
            changed = r.changed();
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, x.label()));
            if c.bad { ui.painter().rect_stroke(r.rect, 6.0, Stroke::new(2.0, l.err), egui::StrokeKind::Inside); }
        }
        Edit::Flag(b) => changed = ui.scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            (w.inactive.bg_stroke, w.hovered.bg_stroke) = (Stroke::new(1.0, l.muted), Stroke::new(1.0, l.text));
            // with words of its own it stands under its column, without them in the middle of a cell
            if hint.is_empty() { ui.add_sized([ui.available_width(), 32.0], egui::Checkbox::new(b, "")).changed() } else { ui.add(egui::Checkbox::new(b, hint)).changed() }
        }).inner,
        Edit::Pick(p) => {
            let find = id.with("find");
            let button = ui.make_persistent_id(egui::IdSalt::new(id));
            // things are looked for by typing, words of an enumeration are few
            let sought = options.len() > 10 || x.ty.refs.iter().any(|m| i.cfg.objects[*m].kind != Kind::Enum);
            let mut taken = false;
            let r = egui::ComboBox::from_id_salt(id).width(ui.available_width()).truncate().selected_text(p.as_ref().map_or(RichText::new(if hint.is_empty() { "Выберите" } else { hint }).color(l.muted), |c| RichText::new(&c.text))).show_ui(ui, |ui| {
                let mut t = ui.data(|d| d.get_temp::<String>(find)).unwrap_or_default();
                if sought { let r = ui.add(egui::TextEdit::singleline(&mut t).hint_text("Найти").desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7))); if !r.has_focus() && ui.memory(|m| m.focused().is_none_or(|f| f == button)) { r.request_focus() } }
                let low = t.trim().to_lowercase();
                ui.data_mut(|d| d.insert_temp(find, t));
                // only the first values are at hand: the others are asked from the base
                let mut far = None;
                if options.len() >= registr::ui::CHOICES && !low.is_empty() {
                    let at = id.with("sought");
                    let mut s = ui.data(|d| d.get_temp::<Sought>(at)).unwrap_or_default();
                    if s.text != low { s = Sought { text: low.clone(), since: Some(Instant::now()), found: s.found } }
                    if s.since.is_some_and(|x| x.elapsed() >= PAUSE) { s.since = None; s.found = std::sync::Arc::new(x.ty.refs.iter().flat_map(|m| registr::ui::choices_of(i, *m, &low).unwrap_or_default()).collect()) }
                    if s.since.is_some() { ui.ctx().request_repaint_after(PAUSE) }
                    ui.data_mut(|d| d.insert_temp(at, s.clone()));
                    far = Some(s);
                }
                let shown: Vec<_> = match &far { Some(s) => s.found.iter().collect(), None => options.iter().filter(|o| o.text.to_lowercase().contains(&low)).collect() };
                if shown.is_empty() && !options.is_empty() { ui.label(RichText::new(if far.as_ref().is_some_and(|s| s.since.is_some()) { "Поиск…" } else { "Ничего не найдено" }).color(l.muted)); }
                // Enter takes the first one
                let first = !low.is_empty() && far.as_ref().is_none_or(|s| s.since.is_none()) && ui.input(|k| k.key_pressed(Key::Enter));
                if options.is_empty() { ui.label(RichText::new("Список пуст").color(l.muted)); }
                for (n, o) in shown.into_iter().enumerate() { if ui.selectable_label(p.as_ref() == Some(o), &o.text).clicked() || first && n == 0 { *p = Some(o.clone()); changed = true; taken = first; ui.data_mut(|d| d.remove_temp::<String>(find)); ui.close() } }
            }).response;
            focus_next(ui, &r);
            if taken { pass_focus(ui) } else if changed { r.request_focus() }
            // what is typed on the closed field opens it
            if sought && r.has_focus() && !egui::ComboBox::is_open(ui.ctx(), button) {
                let t: String = ui.input(|k| k.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect());
                if !t.trim().is_empty() { ui.data_mut(|d| d.insert_temp(find, t)); egui::Popup::open_id(ui.ctx(), button.with("popup")) }
            }
        }
    }
    if changed { c.bad = false }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event as In, RawInput, Rect};
    fn frame(w: &mut Work, ctx: &Context, events: Vec<In>) { ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() }, |ui| w.draw(ui)).textures_delta.clear() }
    fn key(w: &mut Work, ctx: &Context, modifiers: Modifiers, key: Key) { frame(w, ctx, vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); for _ in 0..3 { frame(w, ctx, vec![In::ModifiersChanged(Modifiers::NONE)]) } }
    #[test]
    fn a_sale_is_written_by_the_keyboard() {
        let mut w = Work::open(Path::new("../tests/cfg"), ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Тест.Начать", vec![]).unwrap();
        let ctx = Context::default();
        let find = |w: &Work, n: &str| w.i.cfg.objects.iter().position(|o| o.name == n).unwrap();
        // every list and an empty form of every object are drawn, in both themes
        for (_, s) in kinds(&w.i) { for m in s { w.dark = !w.dark; w.go(m); for _ in 0..3 { frame(&mut w, &ctx, vec![]) } assert!(w.note.is_empty(), "{}", w.note); if !w.i.cfg.objects[m].kind.register() { w.open_object(m, None); w.all = true; for _ in 0..3 { frame(&mut w, &ctx, vec![]) } } } }
        let goods = find(&w, "Товары");
        w.left(Leave::To(goods));
        let Page::List(_, t) = &w.page else { panic!() };
        let before = t.rows.len();
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        frame(&mut w, &ctx, vec![In::Text("Брошь".into())]);
        assert!(matches!(&w.page, Page::Form(f) if f.changed));
        // the question about what was typed
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_some() && !w.may_close());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_none() && matches!(w.page, Page::Form(_)));
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        let Page::List(_, t) = &w.page else { panic!("не записано: {}", w.note) };
        assert_eq!(t.rows.len(), before + 1);
        assert!(t.rows.iter().any(|r| r.iter().any(|x| x == "Брошь")));
        w.find = "брош".into();
        w.step(0);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert!(matches!(&w.page, Page::Form(f) if f.saved));
        assert!(w.may_close());
    }
    #[test]
    fn an_administrator_keeps_users_and_sessions() {
        let base = std::env::temp_dir().join(format!("registr-access-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&base);
        let (xml, b) = (Path::new("../examples/savdo"), base.to_str().unwrap().to_string());
        let ctx = Context::default();
        let mut w = Work::open(xml, &b, "Проба", false, Login::Env).unwrap();
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        let typed = |w: &mut Work, t: &str| { frame(w, &ctx, vec![In::Text(t.into())]); frame(w, &ctx, vec![]) };
        w.try_go(Leave::Access(Tab::Users));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        // the first one gets the role of the administrator by himself
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::S);
        assert!(w.i.users().unwrap().is_empty());
        typed(&mut w, "Анвар");
        key(&mut w, &ctx, Modifiers::COMMAND, Key::S);
        assert_eq!((w.user.0.as_str(), w.i.users().unwrap().len(), w.i.sessions().unwrap().len()), ("Анвар", 1, 1));
        // what is typed is not lost by leaving
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        typed(&mut w, "Лола");
        assert!(!w.may_close());
        frame(&mut w, &ctx, vec![]);
        w.leave = None;
        key(&mut w, &ctx, Modifiers::COMMAND, Key::S);
        assert_eq!(w.i.users().unwrap().len(), 2);
        assert!(w.may_close());
        // a user without rights does not get here; the administrator ends the work of another
        let mut other = Work::open(xml, &b, "Проба", true, Login::Pass(w.i.pass())).unwrap();
        frame(&mut other, &ctx, vec![]);
        w.try_go(Leave::Access(Tab::Now));
        frame(&mut w, &ctx, vec![]);
        let s = w.i.sessions().unwrap().into_iter().find(|s| !s.mine).unwrap();
        w.i.end_session(s.id).unwrap();
        let t = Instant::now();
        while other.ended.is_none() { assert!(t.elapsed().as_secs() < 30); std::thread::sleep(std::time::Duration::from_millis(200)); frame(&mut other, &ctx, vec![]) }
        assert!(w.ended.is_none());
        drop((w, other));
        let _ = std::fs::remove_file(&base);
    }
    #[test]
    fn two_people_and_the_marked_ones() {
        let base = std::env::temp_dir().join(format!("registr-order-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&base);
        let (xml, b) = (Path::new("../tests/cfg"), base.to_str().unwrap().to_string());
        let ctx = Context::default();
        let open = || { let mut w = Work::open(xml, &b, "Проба", false, Login::Env).unwrap(); for _ in 0..2 { frame(&mut w, &ctx, vec![]) } w };
        let mut a = open();
        a.i.call_export("Тест.Начать", vec![]).unwrap();
        let goods = a.i.cfg.objects.iter().position(|o| o.name == "Товары" && o.kind == Kind::Catalog).unwrap();
        let mut z = open();
        let all = registr::ui::choices(&a.i, goods).unwrap();
        let id = all[0].id;
        let put = |w: &mut Work, n: &str, t: &str| { let Page::Form(f) = &mut w.page else { panic!() }; let k = f.fields.iter().position(|x| x.name == n).unwrap(); f.cells[k].edit = Edit::Text(t.into()); f.changed = true };
        a.open_object(goods, Some(id));
        z.open_object(goods, Some(id));
        put(&mut a, "Наименование", "Имя А");
        put(&mut a, "Код", "А1");
        a.write(false);
        put(&mut z, "Наименование", "Имя Б");
        z.write(true);
        // the question is there, keys below it do nothing, Esc goes back to the form with everything typed
        assert!(z.clash.is_some());
        for _ in 0..3 { frame(&mut z, &ctx, vec![]) }
        key(&mut z, &ctx, Modifiers::NONE, Key::Escape);
        assert!(z.clash.is_none() && matches!(&z.page, Page::Form(f) if f.changed && f.error.is_none()));
        z.write(true);
        let (m, again) = z.clash.take().unwrap();
        assert_eq!((m.clash.points.len(), m.theirs.len()), (1, 1));
        z.merge(m, again);
        assert!(matches!(z.page, Page::List(..)) && z.note.contains("Код"), "{}", z.note);
        assert_eq!(z.i.text(&Value::Ref(goods, id)).unwrap(), "Имя Б");
        // a change of another field goes in without a question
        a.open_object(goods, Some(id));
        z.open_object(goods, Some(id));
        put(&mut a, "Код", "А2");
        a.write(true);
        put(&mut z, "Наименование", "Имя В");
        z.write(true);
        assert!(z.clash.is_none() && matches!(z.page, Page::List(..)) && z.note.contains("Объединено"), "{}", z.note);
        // the mark, by the key and back
        for _ in 0..2 { frame(&mut z, &ctx, vec![]) }
        let marked = |w: &Work| if let Page::List(_, t) = &w.page { t.marked.iter().filter(|m| **m).count() } else { 0 };
        key(&mut z, &ctx, Modifiers::NONE, Key::Delete);
        assert_eq!(marked(&z), 1, "{}", z.note);
        key(&mut z, &ctx, Modifiers::NONE, Key::Delete);
        assert_eq!(marked(&z), 0);
        key(&mut z, &ctx, Modifiers::NONE, Key::Delete);
        // where it is used: over the form, Esc closes only it
        z.open_object(goods, Some(id));
        z.find_uses((goods, id));
        for _ in 0..2 { frame(&mut z, &ctx, vec![]) }
        assert!(z.uses.is_some(), "{}", z.note);
        key(&mut z, &ctx, Modifiers::NONE, Key::Escape);
        assert!(z.uses.is_none() && matches!(z.page, Page::Form(_)));
        z.left(Leave::Access(Tab::Bin));
        for _ in 0..3 { frame(&mut z, &ctx, vec![]) }
        z.dark = true;
        for _ in 0..2 { frame(&mut z, &ctx, vec![]) }
        assert!(matches!(&z.page, Page::Access(a) if a.tab == Tab::Bin));
        drop((a, z));
        let _ = std::fs::remove_file(&base);
    }
    #[test]
    fn a_form_of_the_configuration_is_drawn_and_asks() {
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap();
        w.go(m);
        assert!(matches!(w.page, Page::Own(..)), "{}", w.note);
        // fonts are ready from the second frame
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        // the first row is opened by the keyboard and closed without a question
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!(w.over.len(), 1);
        assert!(!w.over[0].dirty());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.over.is_empty() && w.leave.is_none());
        // a new one gets a row, then it asks
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        assert!(w.over.len() == 1 && w.over[0].dirty());
        // the client is not chosen: the document stays and says why
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        assert!(w.over[0].error.as_ref().is_some_and(|e| e.1.iter().any(|t| t.contains("Клиент"))));
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_some() && w.over.len() == 1);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_none() && w.over.len() == 1);
    }
    #[test]
    fn enter_goes_from_field_to_field() {
        let mut w = Work::open(Path::new("../examples/savdo"), ":memory:", "Проба", false, Login::Env).unwrap();
        let ctx = Context::default();
        let at = |w: &Work, n: &str| w.i.cfg.objects.iter().position(|o| o.name == n).unwrap();
        let m = at(&w, "Единицы");
        w.go(m);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        let write = |w: &mut Work, t: &str| { frame(w, &ctx, vec![In::Text(t.into())]); for _ in 0..3 { frame(w, &ctx, vec![]) } };
        for name in ["шт", "кг"] { key(&mut w, &ctx, Modifiers::NONE, Key::Insert); write(&mut w, name); key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter); }
        let m = at(&w, "Товары");
        w.go(m);
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        // the name, two empty fields, the unit is found by its letter, the price
        for t in ["Сахар", "", "", "к", "12"] { if !t.is_empty() { write(&mut w, t) } key(&mut w, &ctx, Modifiers::NONE, Key::Enter); }
        let Page::Form(f) = &w.page else { panic!("{}", w.note) };
        let seen: Vec<String> = f.fields.iter().zip(&f.cells).filter(|(x, _)| main_field(Kind::Catalog, x)).map(|(_, c)| match &c.edit { Edit::Text(s) => s.clone(), Edit::Pick(p) => p.as_ref().map(|p| p.text.clone()).unwrap_or_default(), Edit::Flag(_) => String::new() }).collect();
        assert_eq!(seen, ["Сахар", "", "", "кг", "12"]);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        // the first receipt: the module puts 1 into the number, what is typed takes its place
        for (n, name) in [("Склады", "Основной"), ("Контрагенты", "База")] { let m = at(&w, n); w.go(m); key(&mut w, &ctx, Modifiers::NONE, Key::Insert); write(&mut w, name); key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter); }
        let m = at(&w, "Поступление");
        w.go(m);
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        let f = w.over[0].f.clone();
        let item = |n: &str| inside(&f).items.borrow().iter().position(|x| x.name == n).unwrap();
        let first = |w: &Work, n: &str| { let m = at(w, n); Value::Ref(m, registr::ui::choices(&w.i, m).unwrap()[0].id) };
        for (n, row, v) in [("Контрагент", None, first(&w, "Контрагенты")), ("Склад", None, first(&w, "Склады"))] { w.i.enter(&f, item(n), row, v).unwrap(); }
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        for (n, v) in [("ТоварыТовар", first(&w, "Товары")), ("ТоварыКоличество", Value::int(10)), ("ТоварыЦена", Value::int(5))] { w.i.enter(&f, item(n), Some(0), v).unwrap(); }
        ctx.memory_mut(|m| m.request_focus(Id::unique((&inside(&f).id, item("ТоварыКоличество"), Some(0usize)))));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        write(&mut w, "7");
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        assert!(w.over.is_empty(), "{:?}", w.over[0].error);
        // the form is closed and the list behind it has the document; a value of the module comes when the field has the focus already
        let Page::List(_, t) = &w.page else { panic!() };
        assert!(t.rows.len() == 1 && t.rows[0].iter().any(|c| c == "70,00"), "{:?}", t.rows);
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        let f = w.over[0].f.clone();
        let place = |n: &str| Id::unique((&inside(&f).id, item(n), Some(0usize)));
        ctx.memory_mut(|m| m.request_focus(place("ТоварыКоличество")));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        w.i.enter(&f, item("ТоварыЦена"), Some(0), Value::int(1)).unwrap();
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        write(&mut w, "3");
        write(&mut w, "0");
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!(w.i.show_text(&f, item("ТоварыЦена"), Some(0)), "30,00");
    }
    #[test]
    fn a_report_is_drawn_and_shown_on_a_page_of_its_own() {
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "Продажи").unwrap();
        w.go(m);
        assert!(matches!(w.page, Page::Own(..)), "{}", w.note);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        // `Показать` of a module: Esc closes the page
        let s = w.i.call_export("Начало.СобратьТаблицу", vec![]).unwrap();
        w.i.call_method(&s, "Показать", vec![Value::str("Проба")]).unwrap();
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.paper.is_some());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.paper.is_none());
    }
    #[test]
    fn a_window_works_with_the_rights_of_its_user() {
        let dir = std::env::temp_dir().join(format!("registr-rights-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (cfg, base) = (Path::new("../tests/rights"), dir.join("б.db").to_string_lossy().into_owned());
        assert_eq!(Work::open(cfg, &base, "Проба", false, Login::Env).unwrap().user(), "");
        Interp::open_as(cfg, &base, Login::Env).unwrap().call_export("Тест.Начать", vec![]).unwrap();
        assert!(Work::open(cfg, &base, "Проба", false, Login::Env).is_err());
        let enter = |n: &str| Work::open(cfg, &base, "Проба", false, Login::Name { name: n.into(), password: String::new() });
        assert!(enter("Никто").err().unwrap().contains("не открыт ни один раздел"));
        let mut w = enter("Менеджер").unwrap();
        assert_eq!((w.user.0.as_str(), w.user.1.as_str()), ("Менеджер", "Менеджер"));
        let ctx = Context::default();
        let goods = w.i.cfg.objects.iter().position(|o| o.name == "Товары").unwrap();
        w.go(goods);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        assert!(matches!(&w.page, Page::List(_, t) if t.rows.len() == 1), "{}", w.note);
        // the menu under the sign of a person; what was typed is asked about first
        w.plain(goods, None);
        frame(&mut w, &ctx, vec![]);
        if let Page::Form(f) = &mut w.page { f.changed = true }
        w.try_go(Leave::Out);
        assert!(!w.out && w.leave.is_some());
        w.left(Leave::Out);
        assert!(w.out && !w.quit);
        // Windows does not delete a base that is open
        drop(w);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_report_composes_itself_and_keeps_what_was_chosen() {
        use registr::report::{Span, Unit};
        let dir = std::env::temp_dir().join(format!("registr-kept-{}", std::process::id()));
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", true, Login::Env).unwrap();
        w.kept = dir.clone();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "АнализПродаж").unwrap();
        fn win(w: &mut Work) -> &mut Window { match &mut w.page { Page::Report(x) => x, _ => panic!("no report: {}", w.note) } }
        fn rows(w: &mut Work) -> usize { registr::sheet::sheet(win(w).doc.as_ref().expect("composed")).unwrap().data.borrow().rows.len() }
        let click = |w: &mut Work, ctx: &Context, x: f32, y: f32, n: usize| {
            frame(w, ctx, vec![In::PointerMoved(pos2(x, y))]);
            for _ in 0..n { for pressed in [true, false] { frame(w, ctx, vec![In::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) } }
            for _ in 0..3 { frame(w, ctx, vec![]) }
        };
        w.go(m);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        // nobody pressed anything: title, period, empty line, two rows of the header, five of groups, the total
        assert_eq!(rows(&mut w), 11);
        // the sum of a chosen cell
        click(&mut w, &ctx, 735.0, 293.0, 1);
        assert_eq!(win(&mut w).numbers.iter().map(|n| n.normalize().to_string()).collect::<Vec<_>>(), ["6000"]);
        // a group is folded by the sign beside it
        click(&mut w, &ctx, 279.0, 293.0, 1);
        assert_eq!(registr::sheet::sheet(win(&mut w).doc.as_ref().unwrap()).unwrap().folded.borrow().len(), 1);
        click(&mut w, &ctx, 279.0, 293.0, 1);
        // later than a double click takes
        for _ in 0..60 { frame(&mut w, &ctx, vec![]) }
        // a thing behind a cell is opened, and Esc returns to the report
        click(&mut w, &ctx, 400.0, 315.0, 2);
        assert!(!matches!(w.page, Page::Report(_)) || !w.over.is_empty(), "nothing opened: {}", w.note);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert_eq!((rows(&mut w), w.over.len()), (11, 0));
        // the year after has no sales
        key(&mut w, &ctx, Modifiers::ALT, Key::ArrowRight);
        assert_eq!(win(&mut w).s.span.unwrap().text(), "2026 год");
        assert!(rows(&mut w) < 8);
        key(&mut w, &ctx, Modifiers::ALT, Key::ArrowLeft);
        // without «Авто» a change waits for F5
        win(&mut w).s.auto = false;
        key(&mut w, &ctx, Modifiers::ALT, Key::ArrowRight);
        assert_eq!(rows(&mut w), 11);
        key(&mut w, &ctx, Modifiers::NONE, Key::F5);
        assert!(rows(&mut w) < 8);
        key(&mut w, &ctx, Modifiers::ALT, Key::ArrowLeft);
        // the page for the printer, and back
        key(&mut w, &ctx, Modifiers::COMMAND, Key::P);
        assert!(w.preview.is_some());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.preview.is_none());
        // the next visit starts where this one ended, even though «Авто» is off
        w.go(0);
        assert!(!matches!(w.page, Page::Report(_)));
        w.go(m);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert_eq!((win(&mut w).s.auto, win(&mut w).s.span), (false, Some(Span::of(Unit::Year, registr::value::make_date(2025, 1, 1, 0, 0, 0)))));
        assert_eq!(rows(&mut w), 11);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_chart_and_its_table_are_one() {
        use crate::chart::Show;
        let dir = std::env::temp_dir().join(format!("registr-chart-{}", std::process::id()));
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", true, Login::Env).unwrap();
        w.kept = dir.clone();
        for p in ["Заполнить", "ЕщеЗаказы"] { w.i.call_export(&format!("Начало.{p}"), vec![]).unwrap(); }
        let ctx = Context::default();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "АнализПродаж").unwrap();
        fn win(w: &mut Work) -> &mut Window { match &mut w.page { Page::Report(x) => x, _ => panic!("no report: {}", w.note) } }
        fn still(w: &mut Work, ctx: &Context, n: usize) { for _ in 0..n { frame(w, ctx, vec![]) } }
        // a plain report begins as a table, its chart is at hand
        w.go(m);
        still(&mut w, &ctx, 3);
        assert_eq!(win(&mut w).sight(), Some(Show::Table));
        // the variant with a chart shows both
        { let Work { page: Page::Report(x), i, .. } = &mut w else { panic!() }; let mut s = x.r.setup(i, "ПоМесяцам").unwrap_or_else(|x| panic!("{}", x.text)); s.span = x.s.span; x.s = s; }
        win(&mut w).again();
        still(&mut w, &ctx, 3);
        assert_eq!(win(&mut w).sight(), Some(Show::Both), "{:?}", win(&mut w).error);
        // to the field by its name, then the keys: the first mark, its rows and the numbers of them
        let field = Id::unique("report chart");
        ctx.memory_mut(|m| m.request_focus(field));
        still(&mut w, &ctx, 2);
        key(&mut w, &ctx, Modifiers::NONE, Key::Space);
        let first: Vec<_> = win(&mut w).sel.iter().cloned().collect();
        assert_eq!((first.len(), win(&mut w).picked.len()), (1, 1));
        let part = win(&mut w).pane.as_ref().unwrap().totals(&[first[0].clone()].into());
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowUp);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Space);
        assert_eq!(win(&mut w).sel.len(), 2);
        // Enter: the documents make up the number
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        still(&mut w, &ctx, 2);
        let d = win(&mut w).dig.as_ref().unwrap();
        let x = d.found.as_ref().unwrap().as_ref().unwrap();
        assert_eq!((x.total, x.docs.iter().map(|d| d.sum).sum::<registr::Decimal>()), (part[0].1, part[0].1), "{} {}", d.title, d.sum);
        // Esc closes the panel, then lets the rows go
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(win(&mut w).dig.is_none() && !win(&mut w).sel.is_empty());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(win(&mut w).sel.is_empty() && win(&mut w).picked.is_empty());
        // paper has what is seen: the chart alone, the table alone
        let rows = |w: &mut Work| { let o = win(w).paper().unwrap(); let d = registr::sheet::sheet(&o).unwrap().data.borrow(); (d.rows.len(), d.rows.iter().filter(|r| r.chart.is_some()).count()) };
        let both = rows(&mut w);
        win(&mut w).pane.as_mut().unwrap().choice.show = Show::Chart;
        let alone = rows(&mut w);
        win(&mut w).pane.as_mut().unwrap().choice.show = Show::Table;
        assert!(both.1 == 1 && alone.1 == 1 && alone.0 < both.0 && rows(&mut w) == (both.0, 0));
        // kept for this variant only
        { let Work { page: Page::Report(x), i, .. } = &mut w else { panic!() }; x.pane.as_mut().unwrap().choice.view.hidden.insert("Кольцо".into()); assert_eq!(x.sighted(i), None); }
        w.go(0);
        w.go(m);
        still(&mut w, &ctx, 3);
        let p = win(&mut w).pane.as_ref().unwrap();
        assert_eq!((p.of.as_str(), p.choice.show, p.choice.view.hidden.len()), ("ПоМесяцам", Show::Table, 1));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
