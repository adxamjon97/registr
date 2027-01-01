//! The window of a user. Nothing here knows the configuration: sections, lists and forms come from its metadata.
use crate::access::{Access, Said, Tab};
use crate::app::hide_password;
use crate::fields::{self, Around, Did};
use crate::forms::{self, Managed};
use crate::icons;
use crate::journal::Log;
use crate::list::{self, List};
use crate::look::{self, Line, Look, ROW, SMALL, TEXT, bold, caption, icon, icon_button, line, link, main_button, plain_button, sans, text};
use crate::order::{Answer, Merge, Obj, Uses, took};
use crate::paper_view::{Asked, PaperView};
use crate::preview::Preview;
use crate::project;
use crate::report::{Cook, Window};
use crate::view::sign;
pub mod drops;
mod aid;
pub mod anew;
mod apart;
mod home;
mod modes;
mod phone;
pub(crate) mod links;
mod devices;
mod rows;
mod tabs;
pub use tabs::Taste;
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::form::{Ask, form as inside};
use registr::interp::Interp;
use registr::meta::{Field, Kind};
use registr::choice::Folders;
use registr::ui::{Cell, Choice, Edit, Form, Table, balance, label, sections as kinds, title};
use registr::usage::Place;
use registr::sections::{Section, interface};
use registr::users::Login;
use registr::value::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

#[derive(Default)]
enum Page { /** A tab with nothing in it yet. */ #[default] Start, List(Box<List>), Balance(usize, Table), Form(Box<Form>), /** The configuration's own form of a list. */ Own(usize, Box<Managed>), Report(Box<Window>), /** Users and sessions. */ Access(Box<Access>), /** The first page, in the first tab. */ Home(Box<home::Home>), /** The event journal. */ Log(Box<Log>), /** A business process on its map. */ Running(Box<crate::running::Running>), /** What goes out of this computer. */ Contact(Box<crate::contact::Contact>), /** What is connected to this computer. */ Devices(Box<crate::devices::Panel>) }
impl Page {
    /// The form of the configuration that the page is, or the one a person works in on the first page.
    fn own(&self) -> Option<&Managed> { match self { Page::Own(_, w) => Some(w), Page::Home(h) => h.active(), _ => None } }
    fn own_mut(&mut self) -> Option<&mut Managed> { match self { Page::Own(_, w) => Some(w), Page::Home(h) => h.active_mut(), _ => None } }
    /// All forms of the configuration on it.
    fn form_of(&mut self, f: &Rc<registr::objects::Obj>) -> Option<&mut Managed> { match self { Page::Own(_, w) => Some(&mut **w).filter(|w| Rc::ptr_eq(&w.f, f)), Page::Home(h) => h.all().find(|w| Rc::ptr_eq(&w.f, f)), _ => None } }
}
/// Where to go when the form is left.
#[derive(Clone, Copy, PartialEq)]
enum Leave { /** From a thing to its list, or to the field it was opened from. */ Back, Access(Tab), /** An object that was found elsewhere. */ Open(Obj), Quit, /** Another user comes. */ Out, /** Only the top form is closed. */ Top, /** The tab is closed. */ Shut }
/// What waits for the thing that is chosen or made on another page.
#[derive(Clone, Copy)]
enum Target { /** A field of the form made from the metadata. */ Plain(registr::ui::At, usize), /** An element of a form of the configuration. */ Own(usize, Option<usize>), /** The list to choose from. */ Row }
/// A page that waits. `form`: the form of the configuration whose object it waits for.
struct Waits { page: Page, over: Vec<Managed>, find: String, target: Target, form: Option<Rc<registr::objects::Obj>> }
/// What is done again after a clash.
#[derive(Clone, Copy, PartialEq)]
enum Again { /** The plain form, and whether it closes. */ Plain(bool), Own(&'static str) }
/// A question or a warning of a module: title, text, answers, who waits, what is typed.
type Question = (String, String, Vec<(Value, String)>, Value, Option<Box<crate::input::Dialog>>);
pub struct Work { /** Another thread wakes the window when texts of modules are new. */ hears_new_texts: bool,
    own: devices::Own, /** Pages under this one: they wait for a value. */ under: Vec<Waits>, /** Sections of the user, `section` is the one seen. */ parts: Vec<Section>, i: Interp, /** Lists that were left: their place, filters and period wait. */ lists: HashMap<usize, List>, /** What is being typed in the search and since when. */ sought: (String, Instant), name: String, /** The title that a module has set. */ caption: Option<String>, base: String, page: Page, /** Forms of the configuration over the page, the last one is seen. */ over: Vec<Managed>, /** A spreadsheet document shown by itself. */ paper: Option<(Rc<registr::objects::Obj>, String)>, /** A document as it is printed. */ preview: Option<Preview>, /** A file of PDF that is looked at. */ pdf: Option<PaperView>, /** Pages a module has sent to a printer that is slow to answer. */ prints: Vec<std::sync::mpsc::Receiver<Result<String, String>>>, cook: Cook, /** The report a thing was opened from. */ back: Option<Box<Window>>, /** Where choices of reports are kept. */ kept: PathBuf, asked: Vec<Question>, /** Dialogs of files. */ files: crate::picker::Picker, /** The window of extensions. */ extends: Option<crate::extends::Extends>, find: String, pub dark: bool, note: String, leave: Option<Leave>, pub quit: bool, /** The configuration is not asked before the end. */ sure: bool, /** Another user wants to enter. */ pub out: bool, /** His name and his roles, empty in a base without users. */ user: (String, String), /** The section whose list stands beside. */ section: usize, side: bool, /** All the fields of the form are shown. */ all: bool, focus: Option<Id>, /** Others see this session. */ seated: bool, /** An administrator has ended it. */ ended: Option<Instant>, clash: Option<(Merge, Again)>, /** Where an object is used, over everything else. */ uses: Option<Uses>,
    /** Pages in windows of their own. */ apart: Vec<apart::Apart>, /** How many there have been. */ parted: u64, /** One of them is being drawn, its state is here. */ is_apart: bool, /** This one has to come forward. */ forward: Option<u64>,
    tabs: Vec<tabs::Place>, /** The tab that is seen. */ at: usize, /** Its tab must come into sight. */ reach: bool, /** All tabs but this one are being closed. */ rest: Option<usize>, /** How far up the way to go, and how long it was at the last step. */ goal: Option<(usize, usize)>,
    /** What was opened, the last first. */ recent: Vec<tabs::Recent>, menu: Option<tabs::Menu>, /** The keys are shown. */ help: bool, /** Where to go when what is typed is taken: in how many frames, which tab. */ then: Option<(u8, Option<usize>)>, /** What was said and when. */ told: (String, Instant), taste: Taste, scan: crate::scan::Scan, /** Rows of the form made from the metadata. */ rows: rows::Rows, /** A link is asked for. */ jump: Option<Box<crate::input::Dialog>>, /** Files dropped onto the window. */ fallen: Option<drops::Fallen>,
    /** The first tab is the first page, it stays. */ homed: bool, /** What a person goes to by himself, and how many times. */ used: Vec<(home::Often, u32)>, /** The section beside a page that needs none. */ peek: bool, /** Groups of sections that are folded: `section\tgroup`. */ folded: std::collections::HashSet<String>, /** Pictures of sections by their names; what cannot be read is not tried again. */ signs: HashMap<String, Option<Rc<registr::picture::Image>>>,
    /** The mode of the window. */ view: modes::View,
    helper: crate::helper::Panel, /** When its settings were read. */ helped: Instant }

/// Around a page: things are close to the edge, a list takes the whole width.
const EDGE: Margin = Margin { left: 16, right: 16, top: 8, bottom: 8 };
/// So many fields are all seen at once.
const FEW: usize = 15;
/// Fields that a person fills in first; of a long card the others are under «Ещё».
fn main_field(k: Kind, f: &Field) -> bool { f.required || !(matches!(f.low.as_str(), "номер" | "код" | "комментарий") || f.low == "дата" && k == Kind::Document) }

/// Pictures of a configuration are not of our set: the title tells what a section is about.
/// A line of a section.
enum Row<'a> { Title(&'a str), Thing(home::Often) }

/// The picture the configuration gives to a section. Those of the standard library have signs of ours.
fn section_picture(i: &Interp, seen: &mut HashMap<String, Option<Rc<registr::picture::Image>>>, name: &str) -> Option<Rc<registr::picture::Image>> {
    let common = name.strip_prefix("CommonPicture.")?;
    if let Some(p) = seen.get(name) { return p.clone() }

    let p = registr::sheet::common_picture(i, common, &["200.png", "300.png", "picture.png", "100.png", ".png"]).ok().filter(|p| p.rgba().is_ok());
    seen.insert(name.into(), p.clone());
    p
}
fn section_icon(i: &Interp, s: &Section) -> &'static str {
    const WORDS: [(&str, &str); 29] = [("настрой", icons::SETTINGS), ("админ", icons::SETTINGS), ("нси", icons::SETTINGS), ("продаж", icons::SHOPPING_CART), ("маркет", icons::PERCENT), ("crm", icons::BRIEFCASE_BUSINESS), ("клиент", icons::BRIEFCASE_BUSINESS), ("закуп", icons::TRUCK), ("достав", icons::TRUCK), ("склад", icons::PACKAGE), ("запас", icons::PACKAGE), ("товар", icons::PACKAGE),
        ("произв", icons::FACTORY), ("казнач", icons::WALLET), ("деньг", icons::WALLET), ("денеж", icons::WALLET), ("банк", icons::LANDMARK), ("касс", icons::WALLET), ("магаз", icons::STORE), ("бухг", icons::CALCULATOR), ("финанс", icons::CALCULATOR), ("налог", icons::RECEIPT_TEXT), ("кадр", icons::USERS), ("зарплат", icons::USERS), ("персонал", icons::USERS), ("отчет", icons::CHART_COLUMN), ("главное", icons::HOUSE), ("планир", icons::CALENDAR), ("бюджет", icons::CALENDAR)];
    // the title is in the language of the window, the name is not
    let low = format!("{} {}", s.title, s.name).to_lowercase().replace('ё', "е");
    if s.own { return WORDS.iter().find(|w| low.contains(w.0)).map_or(icons::LAYERS, |w| w.1) }
    match &s.groups[..] { [(_, g)] => project::icon(i.cfg.objects[g[0]].kind), _ => icons::LIST_TREE }
}

fn roles(i: &Interp) -> String { i.user_roles().iter().map(|r| label(r)).collect::<Vec<_>>().join(", ") }

/// Each user of each base has files of his own; their names are only marks.
fn mark(t: &str) -> u64 { t.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

impl Work {
    pub fn tell(&mut self, t: String) { self.note = t }
    /// The window as a person gets it: with the first page.
    pub fn begin(xml: &Path, base: &str, name: &str, dark: bool, who: Login) -> Result<Work, String> { Work::made(xml, base, name, dark, who, true) }
    /// The window with the first list, for tests of everything else.
    #[cfg(test)]
    pub fn open(xml: &Path, base: &str, name: &str, dark: bool, who: Login) -> Result<Work, String> { Work::made(xml, base, name, dark, who, false) }
    fn made(xml: &Path, base: &str, name: &str, dark: bool, who: Login, home: bool) -> Result<Work, String> {
        if let Ok(asked) = std::env::var(registr::ext_own::ASKED) { registr::ext_own::settle(xml, base, who.clone(), &asked)? }
        let i = Interp::open_as(xml, base, who)?;
        i.picks.set(Some(crate::picker::wait));
        i.in_window();
        i.break_by(crate::held::held);
        let taste = if cfg!(test) { Taste::default() } else { crate::bases::Bases::load().taste };
        let manner = crate::bases::manner(base);
        i.set_local_window_mode(manner.window);
        crate::bases::speak(taste.lang, &i.user_lang());
        let (s, parts) = (kinds(&i), interface(&i));
        let first = s.first().and_then(|s| s.1.first()).map(|m| parts.iter().find_map(|p| p.groups.first()).map_or(*m, |g| g.1[0])).ok_or_else(|| match &*i.user_name() { "" => t!("В конфигурации нет документов и справочников").to_string(), u => t!("Пользователю «{u}» не открыт ни один раздел. Права даёт администратор базы.", u) })?;
        let mut w = Work { hears_new_texts: false, apart: vec![], parted: 0, is_apart: false, forward: None, own: Default::default(), under: vec![], pdf: None, fallen: None, parts, lists: HashMap::new(), sought: (String::new(), Instant::now()), name: name.into(), base: hide_password(base), over: vec![], paper: None, preview: None, prints: vec![], caption: None, cook: Cook::new(xml, base, Login::Pass(i.pass())), back: None, kept: crate::bases::reports(), asked: vec![], extends: None, files: Default::default(), page: Page::Start, find: String::new(), dark, note: String::new(), leave: None, sure: false, quit: false, out: false, user: (i.user_name(), roles(&i)), section: 0, side: s.iter().any(|s| s.1.len() > 1), all: false, focus: None, seated: false, ended: None, clash: None, uses: None, tabs: vec![Default::default()], at: 0, reach: true, rest: None, goal: None, then: None, recent: vec![], menu: None, help: false, told: (String::new(), Instant::now()), scan: Default::default(), rows: Default::default(), jump: None, homed: false, used: vec![], folded: Default::default(), signs: HashMap::new(), peek: false, helped: Instant::now(), helper: crate::helper::Panel::new(crate::helper::About::Data, String::new()), taste, view: modes::View::new(manner), i };
        w.helper = crate::helper::Panel::new(crate::helper::About::Data, format!("{:016x}", mark(&w.mine())));
        w.helper.setup = w.renewed();
        if !cfg!(test) { w.read_recent(); w.read_often(); w.read_folded() }
        // the modules prepare their session before anything opens
        let begun = w.i.begin_work();
        if let Ok(false) = begun {
            let mut v: Vec<String> = w.i.messages.borrow_mut().drain(..).map(|m| m.to_string()).collect();
            v.extend(w.i.asks.borrow_mut().drain(..).filter_map(|a| if let Ask::Warning { text, .. } | Ask::Question { text, .. } = a { Some(text) } else { None }));
            return Err(if v.is_empty() { t!("Конфигурация не разрешила начать работу").into() } else { v.join("\n") })
        }
        w.find_devices();
        w.view.settle(w.i.window_mode());
        if home { w.begin_home() } else { w.go(first); w.place() }
        if let (true, Ok(links)) = (home, std::env::var(anew::RETURN)) { w.open_again(&links) }
        w.asks();
        if let Err(x) = begun { w.note = t!("Начало работы: {x}", x) }
        Ok(w)
    }
    pub fn user(&self) -> &str { &self.user.0 }
    fn here(&self) -> usize { match &self.page { Page::Running(_) => usize::MAX, Page::List(x) => x.feed.meta, Page::Balance(m, _) | Page::Own(m, _) => *m, Page::Form(f) => f.meta, Page::Report(w) => w.meta(), Page::Access(_) | Page::Start | Page::Home(_) | Page::Log(_) | Page::Contact(_) | Page::Devices(_) => usize::MAX } }
    /// Under this name choices of reports are kept: each user has his own.
    fn mine(&self) -> String { if self.user.0.is_empty() { self.cook.base().into() } else { format!("{}\n{}", self.cook.base(), self.user.0) } }
    fn turn_to(&mut self, p: Page) {
        self.step_aside();
        // counted only when the person has let it, and only the kind
        if !cfg!(test) { if let Some(o) = self.i.cfg.objects.get(tabs::meta_of(&p)) { registr::agent::opened(&registr::agent::home(), o.kind.ru()) } }
        self.counts(&p);
        if let Page::List(x) = std::mem::replace(&mut self.page, p) { if x.choosing.is_none() { self.lists.insert(x.feed.meta, *x); } }
    }
    fn go(&mut self, m: usize) {
        if !self.under.is_empty() {
            if let Page::List(x) = &mut self.page { if x.feed.meta == m { x.refresh(&self.i, None); return } }
            while !self.under.is_empty() { self.up(None) }
        }
        let o = &self.i.cfg.objects[m];
        let k = o.kind;
        self.leave = None;
        if matches!(&self.page, Page::Own(x, _) if *x == m) { self.i.refresh_lists(); return }
        // from a thing back to the report it was opened from
        if let (Page::Form(f), Some(w)) = (&self.page, &mut self.back) { if f.meta == m { w.again(); if let Some(w) = self.back.take() { self.turn_to(Page::Report(w)); self.note.clear(); return } } }
        self.back = None;
        if matches!(&self.page, Page::Report(w) if w.meta() == m) { return }
        self.cook.cancel();
        // the list of the configuration, or ours when there is none or it does not open
        let name = format!("{}.{}.{}", o.word(), o.name, if matches!(k, Kind::Report | Kind::Processor) { "Форма" } else { "ФормаСписка" });
        let mut failed = String::new();
        if k.listed_by_form() || self.i.has_form(&name) {
            match self.i.open_named(&name, &Value::Undefined).and_then(|f| match f { Some(f) => self.i.show_form(&f).map(|y| y.then_some(f)), None => Ok(None) }) {
                Ok(Some(f)) => { self.drop_own(); self.i.asks.borrow_mut().retain(|a| !matches!(a, Ask::Open(x) if Rc::ptr_eq(x, &f))); let mut w = Managed::new(f); w.say(&self.i, Ok(())); self.turn_to(Page::Own(m, w.into())); self.note.clear(); return }
                // it has refused to open and says why itself
                Ok(None) => { self.note = self.i.messages.borrow_mut().drain(..).collect::<Vec<_>>().join("\n"); self.i.marks.borrow_mut().clear(); return }
                Err(x) if k == Kind::Processor => { self.note = x.to_string(); return }
                Err(x) => { failed = t!("Форма списка: {x}", x); self.fault(m, failed.clone()) }
            }
        }
        if k == Kind::Constant { self.drop_own(); self.plain(m, None); self.back = None; return }
        if k == Kind::Report {
            match Window::open(&self.i, m, &self.kept, &self.mine()) { Ok(Some(w)) => { self.drop_own(); self.opened((m, [0; 16])); self.turn_to(Page::Report(w.into())); self.note = failed } Ok(None) => self.note = if failed.is_empty() { t!("У отчёта «{name}» нет ни формы, ни схемы компоновки", name = title(&self.i, m)) } else { failed }, Err(x) => self.note = x }
            return
        }
        self.drop_own();
        if let Page::List(x) = &mut self.page { if x.feed.meta == m { x.refresh(&self.i, None); self.note = x.note.take().unwrap_or(failed); return } }
        let find = if self.here() == m { self.find.trim().to_string() } else { String::new() };
        let r = if matches!(k, Kind::Accum | Kind::Ledger) { balance(&self.i, m).map(|t| Page::Balance(m, t)) } else {
            // the thing that was open is the current row of its list
            let stay = if let Page::Form(f) = &self.page { if f.meta == m && f.saved { self.i.get(f.object(), "ссылка").ok().and_then(|v| if let Value::Ref(_, id) = v { Some(id) } else { None }) } else { None } } else { None };
            match self.lists.remove(&m) { Some(mut x) => { x.feed.ask.find = find; x.refresh(&self.i, stay); Ok(x) } None => List::open(&self.i, m, &find).map(|mut x| { if stay.is_some() { x.refresh(&self.i, stay) } x }) }.map(|x| Page::List(x.into()))
        };
        match r { Ok(p) => { self.turn_to(p); self.note = failed } Err(x) => self.note = x }
        self.leave = None;
    }
    /// Asks first when the form was changed.
    fn try_go(&mut self, to: Leave) {
        if let Some(w) = self.over.last() {
            if w.dirty() { self.leave = Some(to) } else { self.left(to) }
            return
        }
        if matches!(&self.page, Page::Form(f) if f.changed) || matches!((&self.page, to), (Page::Access(a), x) if a.dirty() && (x != Leave::Access(Tab::Users) || a.helper_dirty())) || self.page_changed() { self.leave = Some(to) } else { self.left(to) }
    }
    fn left(&mut self, to: Leave) {
        self.leave = None;
        if let Some(w) = self.over.last_mut() {
            let r = self.i.close_form(&w.f.clone(), Value::Undefined, false);
            if w.say(&self.i, r) != Some(true) { return }
            self.over.pop();
            self.asks();
            // the last form of a tab takes the tab with it; the way to another place does what it needs itself
            if to == Leave::Top || !self.bare() { self.anew() }
            if to == Leave::Top { self.climb() } else { self.try_go(to) }
            return
        }
        // pages that wait are left one after another, each may have changes
        if !self.under.is_empty() && !matches!(to, Leave::Top | Leave::Back) { self.up(None); return self.try_go(to) }
        match to { Leave::Top => {} Leave::Back => self.done(), Leave::Quit => if self.all_left(to) && self.ends() { self.quit = true }, Leave::Out => if self.all_left(to) && self.ends() { self.out = true }, Leave::Shut => self.shut(), Leave::Access(t) => self.access(t), Leave::Open((m, id)) => { self.find.clear(); self.open_object(m, Some(id)); self.place() } }
    }
    /// The pages of an administrator.
    fn access(&mut self, t: Tab) {
        if let Page::Access(a) = &mut self.page { if a.tab != t { self.find.clear(); a.turn(&self.i, t) } return }
        match Access::open(&self.i) { Ok(mut a) => { a.turn(&self.i, t); self.cook.cancel(); self.drop_own(); self.back = None; self.find.clear(); self.note.clear(); self.turn_to(Page::Access(a.into())); self.section = self.parts.len(); self.side = true } Err(x) => self.note = x }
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
    fn anew(&mut self) { if self.returned() { return } if self.bare() { return self.gone() } if let Page::Running(x) = &mut self.page { return x.again() } if self.over.is_empty() && matches!(self.page, Page::List(..) | Page::Balance(..) | Page::Own(..)) { let note = std::mem::take(&mut self.note); self.go(self.here()); if self.note.is_empty() { self.note = note } } }
    /// The title and the sections as modules have made them.
    fn captioned(&mut self, ctx: &Context) {
        let t = self.i.caption().filter(|t| !t.trim().is_empty());
        if t != self.caption { ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Title(t.clone().unwrap_or_else(|| self.name.clone()))); self.caption = t }
        if self.i.interface_stale() { let ruling = self.section == self.parts.len(); self.parts = interface(&self.i); self.section = if ruling { self.parts.len() } else { self.section.min(self.parts.len().saturating_sub(1)) }; if !ruling { self.place() } }
    }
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
                    Ask::Open(f) => match self.over.iter().position(|w| Rc::ptr_eq(&w.f, &f)) { Some(k) => { let w = self.over.remove(k); self.over.push(w) } None => if !self.elsewhere(&f) && !self.in_window(&f) { if self.over.is_empty() { self.step_aside() } self.i.used_form(&f, true); self.over.push(Managed::new(f)); if self.here() == usize::MAX { self.place() } } },
                    // an open form that asks to close has changes nobody wrote
                    Ask::Close(f) if inside(&f).open.get() => self.leave = Some(Leave::Top),
                    Ask::Close(f) => { self.i.used_form(&f, false); self.over.retain(|w| !Rc::ptr_eq(&w.f, &f)); if let Page::Home(h) = &mut self.page { h.closed(&f) } self.closed_elsewhere(&f); self.close_in_windows(&f) }
                    Ask::Object(m, id) => self.beside(m, Form::open(&self.i, m, id)),
                    Ask::New(m, params) => self.beside(m, Form::begun(&self.i, m, &params)),
                    Ask::Section(m) => if self.over.is_empty() { self.go(m); self.place() } else { self.note = t!("У «{name}» нет своей формы", name = title(&self.i, m)) },
                    Ask::Question { text, title, buttons, notify } => self.asked.push((title, text, buttons, notify, None)),
                    Ask::Warning { text, title, notify } => self.asked.push((title, text, vec![(Value::Undefined, t!("ОК").into())], notify, None)),
                    Ask::Input(x, notify) => self.asked.push((String::new(), String::new(), vec![], notify, Some(crate::input::Dialog::new(&self.i, x).into()))),
                    Ask::Sheet { sheet, title, print } => if print { self.preview = Preview::of(sheet, &title) } else { self.paper = Some((sheet, title)) },
                    Ask::Paper { paper, title, file, print } => { let view = PaperView::of(paper, &title, &file); self.pdf = Some(if print { view.printed() } else { view }) }
                    Ask::Printing(x) => self.prints.push(x),
                    Ask::Link(t) => self.follow(&t),
                    Ask::Seen(t) => if let Ok(registr::links::Goal::Thing(m, id)) = self.i.goal(&t) { self.opened((m, id)) },
                    Ask::Files(f, to) => self.files.ask(f, to),
                    Ask::Done(d) => { let r = self.i.ended(d); self.heard(r) }
                }
            }
        }
        if let Some(w) = self.over.last_mut() { if !self.i.messages.borrow().is_empty() { w.say(&self.i, Ok(())); } }
    }
    /// What came of a handler goes to the form that is seen.
    fn heard(&mut self, r: registr::interp::Res<()>) {
        let own = self.page.own_mut();
        match self.over.last_mut().or(own) { Some(w) => { w.say(&self.i, r); } None => if let Err(x) = r { self.note = x.to_string() } }
    }
    /// True: the window may close.
    /// Whether the configuration lets the program end. Its refusal holds once: a window that cannot be closed is worse.
    fn ends(&mut self) -> bool {
        if !std::mem::take(&mut self.sure) {
            if let Ok(Some(why)) = self.i.may_end() {
                self.asks();
                self.sure = self.asked.is_empty();
                self.note = if why.is_empty() && self.sure { t!("Конфигурация просит не закрывать программу. Закройте ещё раз, если это нужно").into() } else { why };
                return false
            }
        }
        // what goes wrong here changes nothing any more
        let _ = self.i.end_work();
        true
    }
    pub fn may_close(&mut self) -> bool { if !self.quit && self.is_kept_open() { return false } if !self.quit { self.try_go(Leave::Quit) } self.quit }
    fn open_object(&mut self, m: usize, id: Option<[u8; 16]>) {
        if let Some(id) = id { self.opened((m, id)) }
        match self.i.object_form(m, id) { Ok(true) => { self.asks(); return } Ok(false) => {} Err(x) => { self.plain(m, id); self.fault(m, t!("Форма: {x}", x)); return } }
        self.plain(m, id)
    }
    /// A form of the configuration has not opened: a window says why, whatever has been opened in its place.
    fn fault(&mut self, m: usize, text: String) { self.asked.push((title(&self.i, m), text, vec![(Value::Undefined, t!("ОК").into())], Value::Undefined, None)) }
    /// The form made from the metadata.
    fn plain(&mut self, m: usize, id: Option<[u8; 16]>) { let f = Form::open(&self.i, m, id); self.shown(m, f) }
    /// The same for the sake of a form of the configuration: it waits under this one.
    fn beside(&mut self, m: usize, f: Result<Form, String>) { let wait = !self.over.is_empty() && f.is_ok(); if wait { self.wait(Target::Row) } self.shown(m, f); if wait { self.settled() } }
    /// Something new on the basis of a thing that is written.
    fn make(&mut self, to: usize, from: Obj) { if let Err(x) = self.i.make(to, &Value::Ref(from.0, from.1)) { self.note = x.to_string() } self.asks() }
    /// A command of the configuration, for these things or for none.
    fn order(&mut self, k: usize, things: &[Value]) {
        self.note.clear();
        if let Err(x) = self.i.act_on(k, things, None) { self.note = x.to_string() }
        self.asks();
        let said: Vec<String> = if self.over.is_empty() { self.i.marks.borrow_mut().clear(); self.i.messages.borrow_mut().drain(..).collect() } else { vec![] };
        if self.note.is_empty() { self.note = said.join("\n") }
        if let Page::List(x) = &mut self.page { x.refresh(&self.i, None) }
    }
    fn shown(&mut self, m: usize, f: Result<Form, String>) {
        match f {
            Ok(f) => {
                let k = self.i.cfg.objects[m].kind;
                if matches!(self.page, Page::Report(_)) { self.cook.cancel(); if let Page::Report(w) = std::mem::replace(&mut self.page, Page::Start) { self.back = Some(w) } }
                self.focus = f.fields.iter().position(|x| main_field(k, x)).map(|k| Id::unique(("field", k)));
                self.all = false;
                self.turn_to(Page::Form(f.into()));
                self.note.clear();
            }
            Err(x) => self.note = x,
        }
    }
    fn write(&mut self, close: bool) {
        let Page::Form(f) = &mut self.page else { return };
        let m = f.meta;
        let doc = self.i.cfg.objects[m].kind == Kind::Document;
        let mode = if !doc { None } else if close && self.i.posts(m) || f.posted { Some("Проведение") } else { Some("Запись") };
        self.write_as(close, mode)
    }
    fn write_as(&mut self, close: bool, mode: Option<&str>) {
        let Page::Form(f) = &mut self.page else { return };
        let m = f.meta;
        let name = title(&self.i, m);
        if f.write(&self.i, mode) {
            if close && f.error.is_none() { self.done() }
            self.note = format!("{name}: {}", match mode { Some("Проведение") => t!("проведено"), Some("ОтменаПроведения") => t!("проведение отменено"), _ => t!("записано") });
        } else {
            if let Ok(Some(c)) = self.i.clash(f.object()) { f.error = None; self.note.clear(); return self.clashed(c, Again::Plain(close)) }
            // a field with a mistake must be seen
            let k = self.i.cfg.objects[m].kind;
            self.all |= f.fields.iter().zip(&f.cells).any(|(x, c)| c.bad && !main_field(k, x));
            self.note.clear();
            // and the first of them is typed in again
            if let Some((at, k)) = f.first_bad() { self.focus = Some(plain_id(at, k)) }
        }
    }
    /// Marks the chosen row of a list for deletion, or takes the mark off.
    fn mark(&mut self) { if let Page::List(x) = &mut self.page { x.mark(&self.i); if let Some(t) = x.note.take() { self.note = t } } }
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
            Again::Own(c) => { let own = self.page.own_mut(); let Some(w) = self.over.last_mut().or(own) else { return }; w.merged(&self.i, &m.clash, &m.theirs, c); w.run(&self.i); self.asks(); self.took_clash() }
        }
        let who = if m.clash.who.is_empty() { t!("В базе") } else { &m.clash.who };
        if let (None, Some(t)) = (&self.clash, took(&m.clash, who)) { if !self.note.is_empty() { self.note.push_str(". ") } self.note.push_str(&t!("Объединено с изменениями другого. {t}", t)) }
    }
    /// A form of the configuration has met a clash or asks where its object is used.
    fn took_clash(&mut self) {
        let own = self.page.own_mut();
        let Some(w) = self.over.last_mut().or(own) else { return };
        let (c, u) = (w.clash.take(), w.uses.take());
        if let Some((c, n)) = c { self.clashed(c, Again::Own(n)) }
        if let Some(x) = u { self.find_uses(x) }
    }
    fn open_selected(&mut self) { if let Page::List(x) = &mut self.page { let a = x.enter(&self.i); self.list_asks(a) } }
    fn list_asks(&mut self, a: list::Act) {
        let Page::List(x) = &mut self.page else { return };
        if let Some(t) = x.note.take() { self.note = t }
        let (m, folder) = (x.feed.meta, x.folder());
        if x.choosing.is_some() {
            match a {
                list::Act::Open(id) => return self.up(Some((m, id))),
                list::Act::Back => return self.up(None),
                list::Act::Edit(id) => { self.wait(Target::Row); self.open_object(m, Some(id)); return self.settled() }
                list::Act::Create => { self.wait(Target::Row); self.create(m, folder, false); return self.settled() }
                list::Act::Folder => { self.wait(Target::Row); self.create(m, folder, true); return self.settled() }
                _ => {}
            }
        }
        match a { list::Act::No | list::Act::Back => {} list::Act::Copy(id) => { if let Err(x) = self.i.copy_of(m, id) { self.note = x.to_string() } self.asks() } list::Act::Open(id) | list::Act::Edit(id) => self.show_object(m, id), list::Act::Folder => self.create(m, folder, true), list::Act::Print(s) => self.preview = Preview::of(s, &title(&self.i, m)), list::Act::Make(to, id) => self.make(to, (m, id)), list::Act::Own(k, ids) => { let v: Vec<Value> = ids.into_iter().map(|id| Value::Ref(m, id)).collect(); self.order(k, &v) } list::Act::Beside(id) => self.aside((m, id)), list::Act::Map(id) => self.to_map((m, id)), list::Act::Refresh => self.go(m), list::Act::Create => { self.count(home::Often::New(m)); self.create(m, folder, false) } }
    }
    // ---- a page for the sake of a field
    /// This page waits, with what is typed on it.
    fn wait(&mut self, target: Target) {
        let page = std::mem::replace(&mut self.page, Page::Start);
        self.under.push(Waits { page, over: std::mem::take(&mut self.over), find: std::mem::take(&mut self.find), target, form: None });
        self.note.clear();
    }
    /// The other page is there, or it did not open and the first one is back.
    fn settled(&mut self) {
        let Some(w) = self.under.last_mut() else { return };
        if let Some(f) = self.over.last() { if w.form.is_none() { w.form = Some(f.f.clone()) } }
        else if matches!(self.page, Page::Start) { let note = std::mem::take(&mut self.note); self.up(None); self.note = note }
    }
    /// What a field asks for.
    fn away(&mut self, target: Target, did: Did) {
        let own = self.page.own();
        let wish = match (target, &self.page) {
            (Target::Plain(at, k), Page::Form(f)) => { let x = match at { None => f.fields.get(k), Some((t, _)) => f.tabs[t].fields.get(k) }; x.map(|x| f.wish(&self.i, at, x)) }
            (Target::Own(k, row), _) => self.over.last().or(own).and_then(|w| Some(self.i.item_wish(&w.f, k, row, &self.i.item_field(&w.f, k)?.0))),
            _ => None,
        }.unwrap_or_default();
        match did {
            Did::No | Did::Changed => {}
            Did::Open(m, id) => { self.wait(target); self.open_object(m, Some(id)); self.settled() }
            Did::All(m) => match List::choose(&self.i, m, &wish, None) { Ok(x) => { self.wait(target); self.page = Page::List(x.into()) } Err(x) => self.note = x },
            Did::New(m, name) => {
                self.wait(target);
                // what the field asks for is there from the beginning
                let known: Vec<(String, Value)> = wish.filter.iter().filter_map(|(n, v)| if let [v] = &v[..] { Some((n.clone(), v.clone())) } else { None }).collect();
                let folder = wish.folders == Folders::Folders;
                let mut first: Vec<(&str, Value)> = known.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                let own = if folder { Ok(false) } else { self.i.new_with(m, &first, &name) };
                if !name.is_empty() { first.push(("Наименование", Value::str(&name))) }
                match own {
                    Ok(true) => self.asks(),
                    r => {
                        self.shown(m, if folder { Form::folder(&self.i, m) } else { Form::open(&self.i, m, None) });
                        if let Err(x) = r { self.note = t!("Форма: {x}", x) }
                        if let Page::Form(f) = &mut self.page { for (n, v) in &first { f.begin(&self.i, &n.to_lowercase(), v) } }
                    }
                }
                self.settled()
            }
        }
    }
    /// Back to the page that waits; `v`: with this thing.
    fn up(&mut self, v: Option<Obj>) {
        let Some(w) = self.under.pop() else { return };
        for x in self.over.drain(..) { let _ = self.i.close_form(&x.f, Value::Undefined, true); }
        (self.page, self.over, self.find) = (w.page, w.over, w.find);
        self.note.clear();
        self.leave = None;
        let own = self.page.own_mut();
        match w.target {
            Target::Row => if let Page::List(x) = &mut self.page { x.refresh(&self.i, v.map(|v| v.1)) },
            Target::Own(k, row) => if let Some(w) = self.over.last_mut().or(own) {
                self.focus = Some(w.place(k, row));
                if let Some((m, id)) = v { w.put(&self.i, k, row, Value::Ref(m, id)); self.asks() }
            },
            Target::Plain(at, k) => if let Page::Form(f) = &mut self.page {
                self.focus = Some(plain_id(at, k));
                let (Some((meta, id)), Some(c)) = (v, f.cell_mut(at, k)) else { return };
                let text = self.i.text(&Value::Ref(meta, id)).unwrap_or_default();
                let same = matches!(&c.edit, Edit::Pick(Some(c)) if (c.meta, c.id) == (meta, id));
                *c = Cell { edit: Edit::Pick(Some(Choice { meta, id, text })), bad: false };
                if !same { f.changed = true; f.relink(&self.i, at, k) }
            },
        }
    }
    /// The form of a thing is left: to its list, or to the field that waits for it.
    fn done(&mut self) {
        if self.under.is_empty() { let m = self.here(); self.go(m); return self.place() }
        let v = if let Page::Form(f) = &self.page { if f.saved { self.i.get(f.object(), "ссылка").ok().and_then(|v| if let Value::Ref(m, id) = v { Some((m, id)) } else { None }) } else { None } } else { None };
        self.up(v)
    }
    /// The form of the configuration that was waited for is closed: its thing goes to the field.
    fn returned(&mut self) -> bool {
        let Some(f) = self.under.last().and_then(|w| w.form.clone()) else { return false };
        if inside(&f).open.get() { return false }
        let v = self.i.main_value(&f).ok().and_then(|v| if let Value::Obj(o) = &v { if let registr::objects::Obj::Data(d) = &**o { (!d.is_new.get()).then(|| (d.meta, d.id.get())) } else { None } } else { None });
        self.up(v);
        true
    }
    /// A new thing goes to the folder that is open.
    fn create(&mut self, m: usize, folder: Option<[u8; 16]>, group: bool) {
        if !group { match self.i.new_in(m, folder) { Ok(true) => { self.asks(); return } Ok(false) => {} Err(x) => self.fault(m, t!("Форма: {x}", x)) } }
        self.shown(m, if group { Form::folder(&self.i, m) } else { Form::open(&self.i, m, None) });
        if let (Page::Form(f), Some(id)) = (&self.page, folder) { if let Err(x) = self.i.set(f.object(), "родитель", Value::Ref(m, id)) { self.note = x.to_string() } }
    }
    /// Looks for the text in the whole list when only its first rows are at hand.
    fn seek(&mut self, ctx: &Context) {
        let Page::List(x) = &self.page else { return };
        let f = self.find.trim();
        if f == x.feed.ask.find { return }
        if self.sought.0 != f { self.sought = (f.into(), Instant::now()) }
        if self.sought.1.elapsed() < PAUSE { ctx.request_repaint_after(PAUSE); return }
        self.found();
    }
    /// The list is of what is typed now.
    fn found(&mut self) { if let Page::List(x) = &mut self.page { x.find(&self.i, self.find.trim()); if let Some(t) = x.note.take() { self.note = t } } }
    fn step(&mut self, by: isize, more: bool) { self.found(); if let Page::List(x) = &mut self.page { x.step(&self.i, by, more) } }
    fn keys(&mut self, ctx: &Context) {
        if egui::Popup::is_any_open(ctx) { return }
        let form = matches!(self.page, Page::Form(_));
        if !self.asked.is_empty() || self.jump.is_some() || self.help { return }
        // what hangs under a field takes plain keys
        if fields::busy(ctx) && ctx.input(|i| i.modifiers.is_none()) { return }
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if self.leave.is_some() || self.clash.is_some() || self.extends.is_some() { return }
        if self.uses.is_some() { if hit(Modifiers::NONE, Key::Escape) { self.uses = None } return }
        if let Some(p) = &mut self.preview { if p.keys(ctx) { self.preview = None } return }
        if let Some(view) = &mut self.pdf { if view.keys(ctx) { self.pdf = None } return }
        if self.paper.is_some() { if hit(Modifiers::NONE, Key::Escape) { self.paper = None; self.gone_paper() } return }
        let over = !self.over.is_empty();
        let own = if over { self.over.last_mut() } else { self.page.own_mut() };
        if let Some(w) = own {
            w.keys(ctx, &self.i);
            if w.pasting() { return }
            if over && hit(Modifiers::NONE, Key::Escape) { self.try_go(Leave::Top) }
            return
        }
        if matches!(self.page, Page::Start) { if hit(Modifiers::COMMAND, Key::F) { self.focus = Some(Id::unique("find")) } if hit(Modifiers::NONE, Key::Escape) { self.find.clear() } return }
        if let Page::Log(x) = &mut self.page { x.keys(ctx, &self.i); return }
        if matches!(self.page, Page::Home(_)) { return }
        if let Page::Running(x) = &mut self.page { x.keys(ctx, &self.i); return }
        if let Page::Access(a) = &mut self.page { if hit(Modifiers::COMMAND, Key::F) { self.focus = Some(Id::unique("find")) } let s = a.keys(ctx, &self.i); return self.said(s) }
        if let Page::Report(w) = &mut self.page { let a = w.keys(ctx, &self.i, &mut self.cook); self.report_asks(a); return }
        if form {
            if self.row_keys(ctx) { return }
            if hit(Modifiers::COMMAND, Key::Enter) { self.write(true) }
            else if hit(Modifiers::COMMAND, Key::S) { self.write(false) }
            else if hit(Modifiers::NONE, Key::Escape) { self.try_go(Leave::Back) }
        } else {
            use crate::menu::{struck, CTRL_ALT};
            if struck(ctx, CTRL_ALT, Key::F) { if let Page::List(x) = &mut self.page { x.only_this(&self.i) } }
            if struck(ctx, Modifiers::ALT, Key::F) { self.focus = Some(Id::unique("find")) }
            if struck(ctx, Modifiers::COMMAND, Key::Q) { self.find.clear() }
            if struck(ctx, Modifiers::NONE, Key::F9) { if let Page::List(x) = &self.page { if let Some(id) = x.current(&self.i).filter(|_| x.choosing.is_none()) { return self.list_asks(list::Act::Copy(id)) } } }
            if hit(Modifiers::COMMAND, Key::F) { self.focus = Some(Id::unique("find")) }
            if hit(Modifiers::NONE, Key::F5) { let m = self.here(); self.go(m) }
            if hit(Modifiers::NONE, Key::Insert) { if matches!(self.page, Page::List(_)) { self.list_asks(list::Act::Create); return } }
            if ctx.memory(|m| m.focused().is_none()) && hit(Modifiers::NONE, Key::Delete) { self.mark() }
            if hit(Modifiers::NONE, Key::F2) { if let Page::List(x) = &self.page { if let Some(id) = x.current(&self.i) { return self.list_asks(list::Act::Edit(id)) } } }
            if hit(Modifiers::COMMAND, Key::F9) { if matches!(&self.page, Page::List(x) if x.feed.tree) { return self.list_asks(list::Act::Folder) } }
            if hit(Modifiers::COMMAND, Key::P) { if let Page::List(x) = &mut self.page { let a = x.print(&self.i, &self.name); return self.list_asks(a) } }
            const FAR: isize = isize::MAX / 2;
            // these belong to the search while it is typed in
            if ctx.memory(|m| m.focused().is_none()) {
                for (k, by) in [(Key::Home, -FAR), (Key::End, FAR)] { if hit(Modifiers::SHIFT, k) { self.step(by, true) } if hit(Modifiers::NONE, k) { self.step(by, false) } }
                if hit(Modifiers::COMMAND, Key::A) { if let Page::List(x) = &mut self.page { x.all(&self.i) } }
                if hit(Modifiers::NONE, Key::Backspace) { if let Page::List(x) = &mut self.page { x.up(&self.i); } }
                if ctx.input(|i| i.events.contains(&egui::Event::Copy)) { if let Page::List(x) = &mut self.page { if let Some(t) = x.copy(&self.i) { ctx.copy_text(t) } self.list_asks(list::Act::No) } }
            }
            for (k, by) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] { if hit(Modifiers::ALT, k) { if let Page::List(x) = &mut self.page { x.step_period(&self.i, by) } } }
            for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 15), (Key::PageUp, -15)] { if hit(Modifiers::SHIFT, k) { self.step(by, true) } if hit(Modifiers::NONE, k) { self.step(by, false) } }
            if hit(Modifiers::NONE, Key::Escape) { if self.find.is_empty() && matches!(&self.page, Page::List(x) if x.choosing.is_some()) { return self.up(None) } self.find.clear() }
            if hit(Modifiers::NONE, Key::Enter) { self.found(); self.open_selected() }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        crate::held::swallow(&ctx);
        if let (true, Some(t)) = (self.taste.auto, ctx.system_theme()) { self.dark = t == egui::Theme::Dark }
        let is_phone = self.is_phone(&ctx);
        if !is_phone { self.view.sheet = None }
        let zoom = self.taste.zoom * if is_phone { crate::phone::SCALE } else { self.view.scale() };
        if !cfg!(test) && (ctx.zoom_factor() - zoom).abs() > 0.001 { ctx.set_zoom_factor(zoom) }
        if !look::ready(&ctx, self.dark) { return }
        let l = look::of(self.dark);
        if !self.seated {
            self.seated = true;
            // each user of each base has his own; the name of a file is only a mark
            if !cfg!(test) { fields::remember_in(&ctx, self.kept.with_file_name("recent").join(format!("{:016x}.txt", mark(&self.mine())))); }
            let c = ctx.clone();
            // without it the work goes on, only others do not see it
            if let Err(x) = self.i.sit(self.cook.base(), move || c.request_repaint()) { eprintln!("Сеанс не отмечен в базе: {x}") }
            if let Page::Access(a) = &mut self.page { a.again(&self.i) }
            // modules may ask how big the screen is
            let (size, dpi) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().native_pixels_per_point.unwrap_or(1.0)));
            if let Some(s) = size { self.i.set_screens(vec![[(s.x * dpi) as i64, (s.y * dpi) as i64, (dpi * 96.0) as i64]]) }
        }
        self.captioned(&ctx);
        if self.i.act(ctx.input(|i| !i.events.is_empty())) && self.ended.is_none() { self.ended = Some(Instant::now()) }
        if let Some(t) = self.ended { return self.farewell(l, &ctx, ui, t) }
        self.begin_with_new_texts(&ctx);
        if self.reach { fields::forget(&ctx) }
        self.climb();
        // a scanner: the active form gets `ВнешнееСобытие`, but not under a question
        let free = self.asked.is_empty() && self.jump.is_none() && self.leave.is_none() && self.clash.is_none() && self.preview.is_none() && self.pdf.is_none() && self.paper.is_none() && !self.help && self.extends.is_none();
        let is_tried = matches!(self.page, Page::Devices(_)) && self.over.is_empty() && free;
        if let (Page::Devices(panel), true) = (&mut self.page, is_tried) { self.scan.look(&ctx, &self.i, None, Some(panel)); }
        let own = self.page.own_mut();
        let mut top = self.over.last_mut().or(own).filter(|_| free);
        if is_tried {} else if let (Some(r), Some(w)) = (self.scan.look(&ctx, &self.i, top.as_ref().map(|w| &w.f), None), &mut top) { w.say(&self.i, r); self.asks() }
        self.fell(&ctx, free);
        self.jump_paste(&ctx);
        self.helper.escape(&ctx);
        self.window_keys(&ctx);
        // what is typed to the helper is not for the page
        if !self.helper.inside && !self.helper.asking() { self.keys(&ctx) }
        if let Some((to, v)) = self.files.look(&ctx) { let r = self.i.notify(&to, v); self.heard(r); self.asks() }
        // `ПодключитьОбработчикОжидания`: not while a question is open
        if self.asked.is_empty() && self.i.idle_at().is_some() {
            for (f, r) in self.i.idle(std::time::Instant::now()) {
                match self.over.iter_mut().find(|w| Rc::ptr_eq(&w.f, &f)).or_else(|| self.page.form_of(&f)).or_else(|| self.apart.iter_mut().find_map(|own| own.form_of(&f))) { Some(w) => { w.say(&self.i, r); } None => if let Err(x) = r { self.note = x.to_string() } }
            }
            for x in self.i.app_idle(std::time::Instant::now()) { self.heard(x) }
            self.asks();
            if let Some(t) = self.i.idle_at() { ctx.request_repaint_after(t.saturating_duration_since(std::time::Instant::now())) }
        }
        if !self.prints.is_empty() {
            let mut bad = None;
            self.prints.retain(|x| match x.try_recv() { Err(std::sync::mpsc::TryRecvError::Empty) => true, r => { if let Ok(Err(e)) = r { bad = Some(e) } false } });
            if let Some(e) = bad { self.note = e }
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // `ЗавершитьРаботуСистемы`
        if let Some(x) = self.i.leaving() { self.sure = !x.ask; self.try_go(if x.again { Leave::Out } else { Leave::Quit }) }
        let (plain, held) = (Frame::NONE.fill(l.side), self.held());
        let bare = self.view.mode.is_bare();
        if bare {
            // there are no tabs to scroll to
            self.reach = false;
            if self.view.kiosk.is_none() || self.at > 0 { Panel::top("top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(plain).show(ui, |ui| self.bare_bar(l, ui)); }
        } else if is_phone {
            self.reach = false;
            self.places(l, ui);
        } else {
            Panel::top("top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(plain).show(ui, |ui| self.bar(l, ui));
            Panel::left("rail").exact_size(if self.taste.names { 200.0 } else { 48.0 }).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| { if held { ui.disable() } self.rail(l, ui) });
        }
        // the first page and the journal take the whole width until a section is asked for
        let alone = matches!(self.page, Page::Home(_) | Page::Log(_) | Page::Contact(_) | Page::Devices(_)) && self.over.is_empty();
        if !alone || bare { self.peek = false }
        if !bare { self.aid(l, ui, held) }
        let tight = self.helper.open && ctx.content_rect().width() < 1000.0;
        if (self.side && !alone || self.peek) && !tight && !bare && !is_phone { Panel::left("sections").resizable(true).default_size(220.0).size_range(160.0..=400.0).show_separator_line(false).frame(plain.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 8 })).show(ui, |ui| { if held { ui.disable() } self.sections(l, ui) }); }
        egui::CentralPanel::default().frame(Frame::NONE.fill(l.bg).stroke(Stroke::new(if self.view.mode.is_whole_screen() { 0.0 } else { 1.0 }, l.line)).corner_radius(egui::CornerRadius { nw: if bare || is_phone { 0 } else { 8 }, ..egui::CornerRadius::ZERO })).show(ui, |ui| self.body(l, ui));
        self.draw_apart(l, &ctx);
        self.devices(&ctx, l);
        self.toast(l, &ctx);
        self.state(l, &ctx);
        if self.watch_kiosk(l, &ctx) { return }
        if self.help { return self.keys_window(l, &ctx) }
        if let Some(x) = &mut self.extends { if x.draw(l, &ctx, &self.i) { self.extends = None } return }
        if self.questions(l, &ctx) { return }
        if self.helper.asking() { let v = self.helper.questions(&ctx, l); self.aided(v); return }
        if let Some(f) = self.focus.take() { ctx.memory_mut(|m| m.request_focus(f)); ctx.request_repaint() }
    }
    /// What is open in this window.
    fn body(&mut self, l: &Look, ui: &mut Ui) {
        if self.sheet(l, ui) { return }
        if let Some(p) = &mut self.preview { if p.draw(ui, l) { self.preview = None } return }
        if let Some(view) = &mut self.pdf { if view.draw(ui, l) == Asked::Back { self.pdf = None } return }
        if self.uses.is_some() { Frame::NONE.inner_margin(EDGE).show(ui, |ui| self.used(l, ui)); return }
        if self.paper.is_none() && self.over.is_empty() { if let Page::Access(a) = &mut self.page { let s = a.draw(ui, l, &self.i, &mut self.find); if let Some(x) = a.helped.take() { self.helper.setup = x } self.said(s); return } }
        if self.paper.is_none() && self.over.is_empty() { if let Page::Report(w) = &mut self.page { w.tick(ui.ctx(), &self.i, &mut self.cook); let a = w.draw(ui, l, &self.i, &mut self.cook); self.report_asks(a); return } }
        if self.paper.is_none() && self.over.is_empty() && matches!(self.page, Page::Home(_)) { return self.home(l, ui) }
        if self.paper.is_none() && self.over.is_empty() { if let Page::Log(x) = &mut self.page { x.draw(ui, l, &self.i); let go = x.go.take(); if let Some(t) = x.note.take() { self.note = t } if let Some(x) = go { self.aside(x) } return } }
        if self.paper.is_none() && self.over.is_empty() { if let Page::Contact(c) = &mut self.page { return c.draw(ui, l) } }
        if self.paper.is_none() && self.over.is_empty() { if let Page::Devices(panel) = &mut self.page { return panel.draw(ui, l) } }
        if self.paper.is_none() && self.over.is_empty() && matches!(self.page, Page::Running(_)) { return self.running(l, ui) }
        if self.paper.is_none() && self.over.is_empty() && matches!(self.page, Page::Start) { return self.start(l, ui) }
        Frame::NONE.inner_margin(EDGE).show(ui, |ui| if self.paper.is_some() { self.paper(l, ui) } else if !self.over.is_empty() || matches!(self.page, Page::Own(..)) { self.managed(l, ui) } else if matches!(self.page, Page::Form(_)) { self.form(l, ui) } else { self.table(l, ui) });
    }
    /// What this window asks before anything else is done in it; true: something is asked.
    fn questions(&mut self, l: &Look, ctx: &Context) -> bool {
        if self.jumping(l, ctx) { return true }
        if let Some((t, m, b, _, x)) = self.asked.first_mut() {
            if let Some(v) = match x { Some(x) => x.draw(ctx, l, &self.i), None => forms::dialog(ctx, l, t, m, b) } {
                let n = self.asked.remove(0).3;
                let r = self.i.notify(&n, v);
                self.heard(r);
                self.asks();
                ctx.request_repaint();
            }
            return true
        }
        if let Some((m, again)) = &mut self.clash {
            let again = *again;
            if let Some(a) = m.draw(ctx, l) { if let Some((m, _)) = self.clash.take() { if a == Answer::Write { self.merge(m, again) } } ctx.request_repaint() }
            return true
        }
        if self.leave.is_some() { self.question(l, ctx); if self.leave.is_none() { ctx.request_repaint() } return true }
        false
    }
    /// An administrator has ended the session: there is nothing more to do here.
    fn farewell(&mut self, l: &Look, ctx: &Context, ui: &mut Ui, since: Instant) {
        const WAIT: u64 = 20;
        let left = WAIT.saturating_sub(since.elapsed().as_secs());
        egui::CentralPanel::default().frame(Frame::NONE.fill(l.side)).show(ui, |ui| ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 80.0).max(16.0));
            ui.label(RichText::new(t!("Администратор завершил ваш сеанс")).font(bold(20.0)));
            ui.add_space(8.0);
            ui.label(RichText::new(t!("Программа закроется через {left} с. Войти можно снова, когда он разрешит.", left)).color(l.muted));
            ui.add_space(16.0);
            if main_button(ui, l, icons::LOG_OUT, t!("Закрыть"), "").clicked() { self.quit = true }
        }));
        if left == 0 { self.quit = true }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    fn paper(&mut self, l: &Look, ui: &mut Ui) {
        let Some((o, t)) = self.paper.clone() else { return };
        let mut done = crate::sheets::Done::default();
        ui.horizontal(|ui| {
            if icon_button(ui, l, icons::ARROW_LEFT, t!("Назад Esc"), false).clicked() { self.paper = None; self.gone_paper() }
            ui.label(RichText::new(&t).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| crate::sheets::buttons(ui, l, &|| Some(o.clone()), &t, false, &mut done));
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
        let mut way = self.trail();
        let own = self.page.own_mut();
        let (w, root) = match self.over.last_mut() { Some(w) => (w, false), None => match own { Some(w) => (w, true), None => return } };
        let base = Id::unique("base path");
        if ui.data(|d| d.get_temp::<String>(base)).is_none_or(|b| b != self.cook.base()) { ui.data_mut(|d| d.insert_temp(base, self.cook.base().to_string())); }
        let back = w.draw(ui, l, &self.i, root, &mut way);
        w.run(&self.i);
        let far = w.far.take();
        let map = w.map.take();
        if let Some(f) = w.go.take() { self.focus = Some(f) }
        let url = w.link.take();
        if let Some(t) = w.note.take() { self.note = t }
        if let Some(t) = url { self.copy_link(&ui.ctx().clone(), &t) }
        self.took_clash();
        self.asks();
        if let Some(x) = map { return self.to_map(x) }
        if let Some((k, row, did)) = far { return self.away(Target::Own(k, row), did) }
        if back { self.try_go(Leave::Top) }
        self.walk(way)
    }
    /// A name of the way was pressed.
    fn walk(&mut self, way: look::Trail) { if let Some(n) = way.to { self.goal = Some((n, usize::MAX)); self.climb() } }
    /// Who works here, and the way for another one.
    fn who(&mut self, l: &Look, ui: &mut Ui) {
        let m = self.place_button(ui, l, icons::USER, &self.user.0, "");
        m.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Пользователь: {user}", user = self.user.0)));
        let id = egui::Popup::default_response_id(&m);
        if egui::Popup::is_id_open(ui.ctx(), id) && ui.input(|i| i.key_pressed(Key::Escape)) { m.request_focus() }
        let out = egui::Popup::menu(&m).align(egui::RectAlign::RIGHT_END).width(230.0).show(|ui| {
            for (t, f, c, h) in [(&self.user.0, bold(TEXT), l.text, 28.0), (&self.user.1, sans(SMALL), l.muted, 22.0)] { if !t.is_empty() { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()); text(ui, r.left_center() + vec2(8.0, 0.0), t, f, c, r.width() - 16.0); resp.on_hover_text(t); } }
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
            look::rule(ui, r, l);
            // the studio listens to one connection: under a debugger the user stays
            let debug = std::env::var_os("REGISTR_DEBUG").is_some();
            let go = ui.add_enabled_ui(!debug, |ui| line(ui, l, Line { icon: icons::LOG_OUT, label: t!("Сменить пользователя"), ..Default::default() }).on_disabled_hover_text(t!("Под отладкой запустите программу заново")).clicked()).inner;
            // the keyboard does not close a menu by itself
            if go { ui.close() }
            go
        });
        if out.is_some_and(|x| x.inner) { self.try_go(Leave::Out) }
    }
    /// The section stays while it has the thing, else the first one that has it.
    /// Shows the section of what is open; a form that a module has opened lies over an empty page.
    fn place(&mut self) { let m = Some(self.here()).filter(|m| *m != usize::MAX).or_else(|| self.over.first().and_then(|w| inside(&w.f).def.meta)).unwrap_or(usize::MAX); if !self.parts.get(self.section).is_some_and(|s| s.has(m)) { if let Some(n) = self.parts.iter().position(|s| s.has(m)) { self.section = n } } }
    fn rail(&mut self, l: &Look, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut to = None;
        let journal = self.i.may_see_events();
        let low = 36.0 * (2 + !self.user.0.is_empty() as u8 + journal as u8 + self.aids() as u8) as f32;
        let alone = matches!(self.page, Page::Home(_) | Page::Log(_) | Page::Contact(_) | Page::Devices(_)) && self.over.is_empty();
        if self.homed && tabs::rail_button(ui, l, icons::HOUSE, t!("Начальная страница"), "", self.at == 0, self.taste.names).clicked() { self.to_home() }
        let h = ui.available_height() - low;
        ScrollArea::vertical().id_salt("rail").auto_shrink(false).max_height(h).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| for (n, s) in self.parts.iter().enumerate() {
            let on = n == self.section && (!alone || self.peek);
            let own = if self.taste.signs { None } else { section_picture(&self.i, &mut self.signs, &s.picture) };
            // the place of the sign is kept, the picture is drawn over it
            let r = tabs::rail_button(ui, l, if own.is_some() { " " } else { section_icon(&self.i, s) }, &s.title, "", on, self.taste.names);
            if let Some(t) = own.and_then(|p| crate::sheets::texture(ui.painter(), &p)) { tabs::picture(ui, &t, r.rect) }
            if r.clicked() { to = Some(n) }
        });
        self.low(l, ui);
        let Some(n) = to else { return };
        // a section of one thing opens it, others open their list
        if let ([(_, g)], []) = (&self.parts[n].groups[..], &self.parts[n].actions[..]) { if let [m] = g[..] { let new = ui.input(|i| i.modifiers.command); self.visit(m, new); self.count(home::Often::Open(m)); if self.parts[n].has(self.here()) { self.section = n } return } }
        if alone { self.peek = !self.peek || self.section != n; self.side |= self.peek } else { self.side = !self.side || self.section != n }
        self.section = n
    }
    fn sections(&mut self, l: &Look, ui: &mut Ui) {
        if let (Page::Access(a), true) = (&mut self.page, self.section == self.parts.len()) { if let Some(t) = a.side(l, ui) { self.try_go(Leave::Access(t)) } return }
        let Some(s) = self.parts.get(self.section) else { return };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        text(ui, pos2(r.left() + 8.0, r.center().y), &s.title, bold(TEXT), l.text, r.width() - 16.0);
        let here = self.here();
        let folded = |t: &str| self.folded.contains(&format!("{}\t{t}", s.title));
        let often = self.often_in(s);
        let mut rows: Vec<Row> = vec![];
        if !often.is_empty() {
            rows.push(Row::Title(t!("Часто открываю")));
            if !folded(t!("Часто открываю")) { rows.extend(often.iter().map(|x| Row::Thing(*x))) }
        }
        let own = rows.len();
        // commands go under the same title as the things: reports, for one
        let alone = s.groups.len() == 1 && s.groups[0].0 == s.title;
        let rest = s.actions.iter().filter(|a| s.groups.iter().all(|g| g.0 != a.0)).map(|a| a.0.as_str());
        // «Важное» stands above everything else, as in 1C
        let (first, rest): (Vec<&str>, Vec<&str>) = rest.partition(|title| *title == t!("Важное"));
        for t in first.into_iter().chain(s.groups.iter().map(|g| g.0.as_str())).chain(rest) {
            if !alone { rows.push(Row::Title(t)) }
            if !alone && folded(t) { continue }
            rows.extend(s.groups.iter().filter(|g| g.0 == t).flat_map(|g| &g.1).map(|m| Row::Thing(home::Often::Open(*m))));
            rows.extend(s.actions.iter().filter(|a| a.0 == t).flat_map(|a| &a.1).map(|k| Row::Thing(home::Often::Act(*k))));
        }
        let (mut go, mut fold) = (None, None);
        ScrollArea::vertical().id_salt(("sections", self.section)).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, seen| for (n, r) in seen.clone().zip(&rows[seen]) {
            match r {
                Row::Title(t) => {
                    let r = tabs::group(ui, l, t, !folded(t));
                    if n == own && n > 0 { ui.painter().hline(r.rect.x_range(), r.rect.top(), egui::Stroke::new(1.0, l.line)); }
                    if r.clicked() { fold = Some(format!("{}\t{t}", s.title)) }
                }
                Row::Thing(home::Often::Act(k)) => {
                    let a = &self.i.cfg.actions[*k];
                    let r = line(ui, l, Line { icon: forms::own_sign(&self.i, *k, icons::PLAY), label: &a.title, ..Default::default() });
                    let r = if a.tip.is_empty() { r } else { r.on_hover_text(&a.tip) };
                    if r.clicked() { go = Some((home::Often::Act(*k), false)) }
                }
                Row::Thing(home::Often::Open(m) | home::Often::New(m)) => {
                    let name = title(&self.i, *m);
                    // the thing that is open is marked in its own group only
                    let on = *m == here && n >= own;
                    let r = line(ui, l, Line { icon: project::icon(self.i.cfg.objects[*m].kind), label: &name, on, ..Default::default() });
                    let hot = r.hovered() || r.has_focus() || ui.rect_contains_pointer(r.rect);
                    if hot && self.makes(*m) && tabs::plus(ui, l, r.rect, &t!("Создать: {name}", name = name)).clicked() { go = Some((home::Often::New(*m), true)); continue }
                    if r.clicked() || r.middle_clicked() { go = Some((home::Often::Open(*m), r.middle_clicked() || ui.input(|i| i.modifiers.command))) }
                }
            }
        });
        if let Some(k) = fold { self.fold(k) }
        if let Some((x, new)) = go { self.to_often(x, new) }
    }
    fn table(&mut self, l: &Look, ui: &mut Ui) {
        let mut way = self.trail();
        let base = self.cook.base().to_string();
        if let Page::List(x) = &mut self.page {
            let a = x.draw(ui, l, &self.i, &mut way, &mut self.find, (&base, &self.name));
            if way.to.is_some() { return self.walk(way) }
            self.list_asks(a);
            return self.seek(ui.ctx())
        }
        let Page::Balance(m, t) = &self.page else { return };
        let (m, mut again) = (*m, false);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&t.title).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { again = icon_button(ui, l, icons::REFRESH_CW, t!("Обновить F5"), false).clicked(); look::search(ui, l, &mut self.find) });
        });
        ui.add_space(8.0);
        let cols = t.head.len();
        let f = self.find.trim().to_lowercase();
        let shown: Vec<usize> = (0..t.rows.len()).filter(|k| f.is_empty() || t.rows[*k].iter().any(|x| x.to_lowercase().contains(&f))).collect();
        let w = ui.available_width();
        // a column is as wide as its texts ask, but neither a short nor a long one takes too little or too much
        let need: Vec<f32> = (0..cols).map(|n| t.rows.iter().take(50).map(|r| r[n].chars().count()).chain([t.head[n].0.chars().count()]).max().unwrap_or(0).clamp(9, 36) as f32 + 3.0).collect();
        let share: Vec<f32> = need.iter().map(|x| x / need.iter().sum::<f32>()).collect();
        let cell = |ui: &Ui, r: egui::Rect, n: usize, s: &str, f, c| {
            let one = w * share[n];
            let x = r.left() + w * share[..n].iter().sum::<f32>();
            if t.head[n].1 { let g = ui.painter().layout_no_wrap(s.into(), f, c); ui.painter().galley(pos2(x + one - 10.0 - g.size().x, r.center().y - g.size().y / 2.0), g, c); } else { text(ui, pos2(x + 10.0, r.center().y), s, f, c, one - 20.0); }
        };
        let (r, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
        for n in 0..cols { cell(ui, r, n, &t.head[n].0, sans(SMALL), l.muted) }
        if shown.is_empty() {
            let (a, b) = if f.is_empty() { (t!("Пока ничего нет"), t!("Проведите документ, и остатки появятся здесь")) } else { (t!("Ничего не найдено"), t!("Измените текст поиска или нажмите Esc")) };
            ui.add_space(16.0);
            ui.label(RichText::new(a).font(bold(TEXT)));
            ui.label(RichText::new(b).color(l.muted));
        }
        ScrollArea::vertical().id_salt(("table", m)).auto_shrink(false).show_rows(ui, 36.0, shown.len(), |ui, rows| for k in &shown[rows] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            if resp.hovered() { ui.painter().rect_filled(r, 0.0, l.hover); }
            look::rule(ui, r, l);
            for n in 0..cols { cell(ui, r, n, &t.rows[*k][n], sans(TEXT), l.text) }
        });
        if again { self.go(m) }
    }
    fn form(&mut self, l: &Look, ui: &mut Ui) {
        let mut way = self.trail();
        let Page::Form(f) = &mut self.page else { return };
        let m = f.meta;
        let kind = self.i.cfg.objects[m].kind;
        let doc = kind == Kind::Document;
        let (mut back, mut write, mut all, mut uses, mut far, mut todo, mut copy, mut post) = (false, None, self.all, false, None, None, false, false);
        // the file of the object is read once
        let known = Id::unique(("posts", &self.base, m));
        let posts = doc && match ui.data(|d| d.get_temp(known)) { Some(y) => y, None => { let y = self.i.posts(m); ui.data_mut(|d| d.insert_temp(known, y)); y } };
        let (made, mut make) = (if f.saved && kind.stored() { self.i.makes(m) } else { vec![] }, None);
        let (map, mut chart) = (if f.saved { if let Ok(Value::Ref(_, id)) = self.i.get(f.object(), "ссылка") { crate::running::way(ui, &self.i, (m, id)) } else { None } } else { None }, None);
        let (own, mut act) = (if f.saved && kind.stored() { self.i.actions(m) } else { Default::default() }, None);
        let is_phone = self.view.is_phone(ui);
        if is_phone { crate::phone::foot(ui, "form", |ui| if crate::phone::wide_button(ui, l, icons::CHECK, if posts { t!("Провести и закрыть") } else { t!("Записать и закрыть") }).clicked() { write = Some(kind != Kind::Constant) }) }
        ui.horizontal(|ui| {
            if kind != Kind::Constant { back = icon_button(ui, l, icons::ARROW_LEFT, t!("К списку Esc"), false).clicked() }
            // the arrow leads to the only step of the way as well
            if way.names.len() > 1 || ui.available_width() > 1000.0 { look::trail(ui, l, &mut way) }
            let (last, second) = (if posts { t!("Провести и закрыть") } else { t!("Записать и закрыть") }, if f.posted { t!("Отменить проведение") } else { t!("Провести") });
            // the second button and the words of the state give way in a narrow window
            let tools = if is_phone { 88.0 } else if kind == Kind::Constant { 130.0 } else { look::button_width(ui, last) + 80.0 + if f.saved { 40.0 } else { 0.0 } + if f.changed { 64.0 } else { 0.0 } };
            let name = tabs::form_name(&self.i, f);
            let need = ui.painter().layout_no_wrap(name.clone(), bold(20.0), l.text).size().x.min(320.0) + 8.0;
            let more = if posts { look::button_width(ui, second) + 8.0 } else { 0.0 } + if map.is_some() { look::button_width(ui, t!("Карта")) + 30.0 } else { 0.0 };
            let state = if posts && f.saved { look::button_width(ui, if f.posted { t!("Проведён") } else { t!("Не проведён") }) + 20.0 } else { 0.0 };
            let (wide, room) = (ui.available_width() > tools + more + state + need, ui.available_width());
            look::title_of(ui, &name, &title(&self.i, m), (tools + if wide { more + state } else if state > 0.0 { 40.0 } else { 0.0 }).min(room - 80.0));
            if state > 0.0 { look::posted(ui, l, f.posted, wide) }
            if f.changed { caption(ui, l, t!("изменён")) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if is_phone && kind == Kind::Constant { return }
                if kind == Kind::Constant { if main_button(ui, l, icons::CHECK, t!("Записать"), "Ctrl+S").clicked() { write = Some(false) } return }
                if !is_phone && main_button(ui, l, icons::CHECK, last, "Ctrl+Enter").clicked() { write = Some(true) }
                if posts && wide { post = plain_button(ui, l, "", second, "").clicked() }
                if icon_button(ui, l, icons::SAVE, t!("Записать Ctrl+S"), false).clicked() { write = Some(false) }
                if !f.saved { return }
                if let Some(x) = map { if if wide { plain_button(ui, l, icons::WORKFLOW, t!("Карта"), "") } else { icon_button(ui, l, icons::WORKFLOW, t!("Карта"), false) }.clicked() { chart = Some(x) } }
                let mut seldom = vec![("uses", t!("Где используется")), ("link", t!("Скопировать ссылку"))];
                if posts && !wide { seldom.insert(0, (if f.posted { "UndoPosting" } else { "Post" }, second)) }
                match forms::noted(&self.i, Place::Card(f.meta), forms::others(ui, l, &self.i, &made, &own, &seldom)) { Some(forms::Other::Make(x)) => make = Some(x), Some(forms::Other::Own(k)) => act = Some(k), Some(forms::Other::Command(c)) => match c { "uses" => uses = true, "link" => copy = true, _ => post = true }, None => {} }
            });
        });
        ui.add_space(12.0);
        ScrollArea::vertical().id_salt("form").auto_shrink(false).show(ui, |ui| {
            if let Some((t, m)) = &f.error {
                Frame::NONE.stroke(Stroke::new(1.0, l.err)).corner_radius(6.0).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(t).font(bold(TEXT)).color(l.err)); ui.label(m.join("\n")); });
                ui.add_space(12.0);
            }
            let long = f.fields.len() > FEW;
            // a comment is a line at the end
            let last = if kind == Kind::Constant { None } else { f.fields.iter().position(|x| x.low == "комментарий" && x.ty.str.is_some()) };
            let (first, rest): (Vec<usize>, Vec<usize>) = (0..f.fields.len()).filter(|k| Some(*k) != last).partition(|k| !long || main_field(kind, &f.fields[*k]));
            let mut grid = |ui: &mut Ui, f: &mut Form, rows: &mut rows::Rows, v: &[usize]| {
                // flags are together under the fields
                let (flags, v): (Vec<usize>, Vec<usize>) = v.iter().partition(|k| matches!(f.cells[**k].edit, Edit::Flag(_)));
                let alone = is_phone || v.len() == 1 && Some(v[0]) == last;
                let abreast = if is_phone { 1 } else { 3 };
                for three in v.chunks(abreast).chain(flags.chunks(abreast)) {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.columns(if alone { 1 } else { 3 }, |c| for (ui, k) in c.iter_mut().zip(three) {
                    let x = f.fields[*k].clone();
                    let flag = matches!(f.cells[*k].edit, Edit::Flag(_));
                    if !flag { caption(ui, l, &format!("{}{}", x.label(), if x.required { " *" } else { "" })); ui.add_space(2.0) }
                    let words = x.label();
                    let hint = if flag { &words } else if !f.saved && matches!(x.low.as_str(), "номер" | "код") { t!("Присвоится при записи") } else { "" };
                    let did = plain_field(ui, l, &self.i, f, None, *k, &x, hint);
                    rows.is_here(ui, None, *k);
                    if let Some(e) = ui.ctx().read_response(plain_id(None, *k)) { if let Some(x) = rows.context(ui, l, &self.i, f, &e, None, Some(*k)) { todo = Some(x) } }
                    if !matches!(did, Did::No | Did::Changed) { far = Some((None, *k, did)) }
                });
                ui.add_space(12.0);
            } };
            grid(ui, f, &mut self.rows, &first);
            if !rest.is_empty() {
                if link(ui, l, if all { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, &t!("Ещё {n} {n|поле|поля|полей}", n = rest.len())).clicked() { all = !all }
                if all { grid(ui, f, &mut self.rows, &rest) }
            }
            let (mut off, mut row) = (None, None);
            for n in 0..f.tabs.len() {
                ui.add_space(8.0);
                let name = label(&self.i.cfg.objects[m].tabs[f.tabs[n].index].name);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                let pic = crate::signs::named(&name).unwrap_or(icons::LIST);
                icon(ui, pos2(r.left() + 9.0, r.center().y), pic, 18.0, l.acc);
                text(ui, pos2(r.left() + 26.0, r.center().y), &name, bold(TEXT), l.text, r.width() - 30.0);
                let fields = f.tabs[n].fields.clone();
                let w = (ui.available_width() - rows::LEFT - 32.0) / fields.len().max(1) as f32;
                // cards say it in each row
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if is_phone { 0.0 } else { ROW }), Sense::hover());
                for (k, x) in fields.iter().enumerate().filter(|_| !is_phone) {
                    let at = r.left() + rows::LEFT + w * k as f32;
                    let wide = ui.painter().layout_no_wrap(x.label(), sans(SMALL), l.muted).size().x;
                    let sign = if wide + 36.0 < w { 20.0 } else { 0.0 };
                    let at = if x.ty.num.is_some() { (at + w - 18.0 - wide).max(at + 10.0) } else { at + 10.0 + sign };
                    if sign > 0.0 { icon(ui, pos2(at - 12.0, r.center().y), crate::signs::of(&self.i, &x.name, &x.title, &x.ty), 14.0, l.muted) }
                    text(ui, pos2(at, r.center().y), &x.label(), sans(SMALL), l.muted, w - 16.0);
                }
                if let Some(x) = self.rows.draw(ui, l, &self.i, f, n, pic, &mut off) { row = Some(x) }
                if link(ui, l, icons::PLUS, t!("Строка")).on_hover_text("Ins").clicked() { self.rows.begin(n, f.tabs[n].rows.len()); row = Some(rows::Do::Row("add")) }
                self.rows.totals(ui, l, &self.i, f, n);
            }
            if let Some(k) = last { ui.add_space(12.0); grid(ui, f, &mut self.rows, &[k]) }
            far = far.take().or(off);
            todo = todo.take().or(row);
        });
        self.all = all;
        if let Some(x) = todo { return self.do_rows(&ui.ctx().clone(), x) }
        if let Some(x) = chart { return self.to_map(x) }
        if copy { if let Ok(Value::Ref(m, id)) = self.i.get(f.object(), "ссылка") { let t = self.i.link_to(m, &id, ""); return self.copy_link(&ui.ctx().clone(), &t) } }
        if uses { if let Ok(Value::Ref(m, id)) = self.i.get(f.object(), "ссылка") { return self.find_uses((m, id)) } }
        if let Some(k) = act { if f.changed { self.note = t!("Сначала запишите изменения: команда видит то, что записано").into() } else if let Ok(v @ Value::Ref(..)) = self.i.get(f.object(), "ссылка") { return self.order(k, &[v]) } }
        if let Some(to) = make { if f.changed { self.note = t!("Сначала запишите изменения: новое заполняется тем, что записано").into() } else if let Ok(Value::Ref(m, id)) = self.i.get(f.object(), "ссылка") { return self.make(to, (m, id)) } }
        if let Some((at, k, did)) = far { return self.away(Target::Plain(at, k), did) }
        if way.to.is_some() { return self.walk(way) }
        if post { let undo = matches!(&self.page, Page::Form(f) if f.posted); self.write_as(false, Some(if undo { "ОтменаПроведения" } else { "Проведение" })); return }
        if back { self.try_go(Leave::Back) } else if let Some(c) = write { self.write(c) }
    }
    fn question(&mut self, l: &Look, ctx: &Context) {
        let (mut write, mut drop, mut stay) = (false, false, false);
        let m = egui::Modal::new(Id::unique("leave")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(t!("Записать изменения?")).size(15.0));
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let y = main_button(ui, l, icons::SAVE, t!("Записать"), "Enter");
                if ui.memory(|m| m.focused().is_none()) { y.request_focus() }
                write = y.clicked();
                drop = plain_button(ui, l, "", t!("Не записывать"), "").clicked();
                stay = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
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
        if let (Page::Home(h), true) = (&mut self.page, write || drop) { if let Some(b) = &mut h.board { self.leave = None; if drop { b.forget() } else { b.save(&self.i); if let Some(t) = b.note.take() { self.note = t } } if !b.unsaved() { self.left(to) } return } }
        if write { self.leave = None; self.write(false); if matches!(&self.page, Page::Form(f) if !f.changed) { self.left(to) } } else if drop { self.left(to) } else if stay || m.should_close() { (self.leave, self.goal, self.rest) = (None, None, None) }
    }
}
fn plain_id(at: registr::ui::At, k: usize) -> Id { match at { None => Id::unique(("field", k)), Some((n, row)) => Id::unique(("cell", n, row, k)) } }
/// A field of the form made from the metadata.
#[allow(clippy::too_many_arguments)]
fn plain_field(ui: &mut Ui, l: &Look, i: &Interp, f: &mut Form, at: registr::ui::At, k: usize, x: &Field, hint: &str) -> Did {
    let Some(mut c) = f.cell_mut(at, k).cloned() else { return Did::No };
    let around = Around { hint, note: f.notes.get(&(at, k)).map(String::as_str), wish: &|| f.wish(i, at, x), first: &|w| f.first(i, w), far: true, stand: if at.is_some() { fields::Stand::Cell } else { fields::Stand::Card }, icon: if at.is_some() { "" } else { crate::signs::of(i, &x.name, &x.title, &x.ty) }, looks: "" };
    let did = fields::editor(ui, l, i, plain_id(at, k), x, &mut c, &around);
    if let Some(y) = f.cell_mut(at, k) { *y = c }
    if did == Did::Changed { f.changed = true; f.relink(i, at, k) }
    did
}
/// A text is looked for when typing has stopped for a moment.
pub const PAUSE: std::time::Duration = std::time::Duration::from_millis(250);
#[cfg(test)]
#[path = "../../tests/shared/contracts.rs"]
mod contracts;
#[cfg(test)]
#[path = "asks.rs"]
mod asks;
#[cfg(test)]
#[path = "kept.rs"]
mod kept;
#[cfg(test)]
#[path = "helps.rs"]
mod helps;
#[cfg(test)]
#[path = "goings.rs"]
mod goings;
#[cfg(test)]
#[path = "hands.rs"]
mod hands;
#[cfg(test)]
#[path = "homes.rs"]
mod homes;
#[cfg(test)]
#[path = "aparts.rs"]
mod aparts;
#[cfg(test)]
#[path = "pages.rs"]
mod pages;
#[cfg(test)]
#[path = "scans.rs"]
mod scans;
#[cfg(test)]
#[path = "groups.rs"]
mod groups;
#[cfg(test)]
#[path = "setups.rs"]
mod setups;
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event as In, RawInput, Rect};
    /// The example whose goods have no form of their own.
    struct Plain(std::path::PathBuf);
    impl Drop for Plain { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn plain_shop(name: &str) -> Plain {
        fn copy(from: &Path, into: &Path) {
            std::fs::create_dir_all(into).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                let (path, target) = (entry.path(), into.join(entry.file_name()));
                if path.is_dir() { copy(&path, &target) } else { std::fs::copy(&path, &target).unwrap(); }
            }
        }
        let shop = Plain(std::env::temp_dir().join(format!("registr-plain-{name}-{}", std::process::id())));
        copy(Path::new("../examples/savdo"), &shop.0);
        let goods = shop.0.join("Catalogs/Товары.xml");
        let text = std::fs::read_to_string(&goods).unwrap();
        std::fs::write(&goods, text.replace("<DefaultObjectForm>Catalog.Товары.Form.ФормаЭлемента</DefaultObjectForm>", "")).unwrap();
        shop
    }
    fn frame(w: &mut Work, ctx: &Context, events: Vec<In>) { ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() }, |ui| w.draw(ui)).textures_delta.clear() }
    fn key(w: &mut Work, ctx: &Context, modifiers: Modifiers, key: Key) { frame(w, ctx, vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); for _ in 0..3 { frame(w, ctx, vec![In::ModifiersChanged(Modifiers::NONE)]) } }
    /// Our company with its first data and the module that tests it.
    fn company(name: &str) -> (Plain, Work) {
        fn copy(from: &Path, into: &Path) {
            std::fs::create_dir_all(into).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                let (path, target) = (entry.path(), into.join(entry.file_name()));
                if path.is_dir() { copy(&path, &target) } else { std::fs::copy(&path, &target).unwrap(); }
            }
        }
        let company = Plain(std::env::temp_dir().join(format!("registr-{name}-{}", std::process::id())));
        copy(Path::new("../examples/biznes"), &company.0);
        copy(Path::new("../tests/biznes"), &company.0.join("CommonModules/Проверка/Ext"));
        let module = std::fs::read_to_string(company.0.join("CommonModules/Запасы.xml")).unwrap();
        std::fs::write(company.0.join("CommonModules/Проверка.xml"), module.replace("<Name>Запасы<", "<Name>Проверка<")).unwrap();
        let w = Work::open(&company.0, ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("ПервыйЗапуск.ЗаполнитьПустуюБазу", vec![]).unwrap();
        (company, w)
    }
    fn press(w: &mut Work, ctx: &Context, at: egui::Pos2) {
        frame(w, ctx, vec![In::PointerMoved(at), In::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        frame(w, ctx, vec![In::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    }
    #[test]
    fn a_discount_is_switched_off_in_its_list() {
        let (_company, mut w) = company("switch");
        w.i.call_export("Проверка.ДваПравила", vec![]).unwrap();
        w.open_form("Справочник.Скидки.ФормаСписка");
        let ctx = Context::default();
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        let in_use = |w: &mut Work| w.i.call_export("Проверка.ВключенныеПравила", vec![]).unwrap();
        assert!(matches!(in_use(&mut w), Value::Str(names) if &*names == "Вторая, Первая"), "both work at first");
        for down in 0..12 {
            press(&mut w, &ctx, pos2(1232.0, 90.0 + 15.0 * down as f32));
            let Value::Str(left) = in_use(&mut w) else { panic!("{}", w.note) };
            if &*left != "Вторая, Первая" { return assert!(matches!(&*left, "Вторая" | "Первая"), "only the pressed one is off: {left}") }
        }
        panic!("no switch was found: {}", w.note);
    }
    #[test]
    fn a_card_of_a_board_is_chosen_by_a_press() {
        let (_company, mut w) = company("board");
        // it leaves one deal on the board, in the column of orders
        w.i.call_export("Проверка.ОтЗвонкаДоЗаказа", vec![]).unwrap();
        w.open_form("ОбщаяФорма.ДоскаСделок");
        let ctx = Context::default();
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        let stands = |w: &Work| { let Some(page) = w.over.last().or(w.page.own()) else { panic!("{}", w.note) }; w.i.stands_on(&page.f).map(|item| registr::form::form(&page.f).items.borrow()[item].name.to_string()) };
        assert_eq!(stands(&w).as_deref(), Some("Сотрудник"), "nothing is chosen yet");
        // the last of four columns
        for down in 0..12 {
            let at = pos2(1180.0, 150.0 + 20.0 * down as f32);
            press(&mut w, &ctx, at);
            if stands(&w).as_deref() != Some("Стадия4") { continue }
            // a form that is opened by its name shows the section of its object
            w.new_tab();
            w.open_form("Документ.ПоступлениеДенег.ФормаОбъекта");
            assert_eq!((w.over.len(), w.parts[w.section].name.as_str()), (1, "Деньги"), "{}", w.note);
            return;
        }
        panic!("the card was not chosen: {:?}", stands(&w));
    }
    #[test]
    fn a_sale_is_written_by_the_keyboard() {
        let mut w = Work::open(Path::new("../tests/cfg"), ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Тест.Начать", vec![]).unwrap();
        let ctx = Context::default();
        let find = |w: &Work, n: &str| w.i.cfg.objects.iter().position(|o| o.name == n).unwrap();
        // every list and an empty form of every object are drawn, in both themes
        for (_, s) in kinds(&w.i) { for m in s { w.dark = !w.dark; w.go(m); for _ in 0..3 { frame(&mut w, &ctx, vec![]) } assert!(w.note.is_empty(), "{}", w.note); if !w.i.cfg.objects[m].kind.register() { w.open_object(m, None); w.all = true; for _ in 0..3 { frame(&mut w, &ctx, vec![]) } } } }
        let goods = find(&w, "Товары");
        w.visit(goods, false);
        let Page::List(t) = &w.page else { panic!() };
        let before = t.feed.count;
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        frame(&mut w, &ctx, vec![In::Text("Брошь".into())]);
        assert!(matches!(&w.page, Page::Form(f) if f.changed));
        // the question about what was typed
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_some() && !w.may_close());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_none() && matches!(w.page, Page::Form(_)));
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        let Page::List(t) = &w.page else { panic!("не записано: {}", w.note) };
        assert_eq!(t.feed.count, before + 1);
        // the new thing is the current row
        assert_eq!(w.i.text(&Value::Ref(goods, t.current(&w.i).unwrap())).unwrap(), "Брошь");
        w.find = "брош".into();
        w.step(0, false);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert!(matches!(&w.page, Page::Form(f) if f.saved));
        assert!(w.may_close());
    }
    #[test]
    fn the_configuration_hears_the_start_and_the_end() {
        fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for f in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(f.file_name()); if f.path().is_dir() { copy(&f.path(), &to) } else { std::fs::copy(f.path(), to).unwrap(); } } }
        let dir = std::env::temp_dir().join(format!("registr-start-{}", std::process::id()));
        copy(Path::new("../tests/cfg"), &dir);
        let open = |t: &str| { std::fs::create_dir_all(dir.join("Ext")).unwrap(); std::fs::write(dir.join("Ext/ManagedApplicationModule.bsl"), t).unwrap(); Work::open(&dir, ":memory:", "Проба", false, Login::Env) };
        let ctx = Context::default();
        let mut w = open("Процедура ПриНачалеРаботыСистемы() ПодключитьОбработчикОжидания(\"Позже\", 0.1, Истина); КонецПроцедуры\nПроцедура Позже() Экспорт ПоказатьПредупреждение(, \"Пора\"); КонецПроцедуры\nПроцедура ПередЗавершениемРаботыСистемы(Отказ, Т) Отказ = Истина; Т = \"Рано\"; КонецПроцедуры").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        assert_eq!(w.asked.iter().map(|a| a.1.as_str()).collect::<Vec<_>>(), ["Пора"], "{}", w.note);
        w.asked.clear();
        // it may refuse, but a person is not locked in
        assert!(!w.may_close() && w.note == "Рано");
        assert!(w.may_close());
        drop(w);
        let mut w = open("Процедура ПриНачалеРаботыСистемы() ЗавершитьРаботуСистемы(Ложь); КонецПроцедуры").unwrap();
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        assert!(w.quit);
        drop(w);
        assert_eq!(open("Процедура ПередНачаломРаботыСистемы(Отказ) Отказ = Истина; ПоказатьПредупреждение(, \"Нельзя\"); КонецПроцедуры").err().as_deref(), Some("Нельзя"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_list_has_folders_filters_and_many_rows() {
        let shop = plain_shop("list");
        let mut w = Work::open(&shop.0, ":memory:", "Проба", false, Login::Env).unwrap();
        let ctx = Context::default();
        let goods = w.i.cfg.objects.iter().position(|o| o.name == "Товары" && o.kind == Kind::Catalog).unwrap();
        w.visit(goods, false);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        let list = |w: &Work| { let Page::List(x) = &w.page else { panic!("{}", w.note) }; (x.feed.count, x.at, x.pick.len(x.feed.count)) };
        key(&mut w, &ctx, Modifiers::COMMAND, Key::F9);
        frame(&mut w, &ctx, vec![In::Text("Чай".into())]);
        assert!(matches!(&w.page, Page::Form(f) if f.folder && f.fields.len() == 2));
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        // a folder opens by Enter; new things are put into it
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!(list(&w), (0, 0, 0));
        for k in 0..120 {
            key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
            let Page::Form(f) = &mut w.page else { panic!("{}", w.note) };
            let n = f.fields.iter().position(|x| x.name == "Наименование").unwrap();
            f.cells[n].edit = Edit::Text(format!("Чай {k:03}"));
            w.write(true);
        }
        assert_eq!(list(&w), (120, 119, 1), "{}", w.note);
        let Page::List(x) = &w.page else { panic!() };
        assert!(x.folder().is_some());
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        // rows between, all of them, the first ones again
        key(&mut w, &ctx, Modifiers::NONE, Key::Home);
        key(&mut w, &ctx, Modifiers::SHIFT, Key::PageDown);
        assert_eq!(list(&w), (120, 15, 16));
        key(&mut w, &ctx, Modifiers::COMMAND, Key::A);
        assert_eq!(list(&w).2, 120);
        key(&mut w, &ctx, Modifiers::NONE, Key::End);
        assert_eq!(list(&w), (120, 119, 1));
        for _ in 0..2 { key(&mut w, &ctx, Modifiers::SHIFT, Key::ArrowUp) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Delete);
        assert_eq!((list(&w), w.note.as_str()), ((120, 117, 3), "Помечено: 3"));
        // what is typed is looked for in all folders, and leaving it brings the folder back
        w.find = "чай 11".into();
        w.step(0, false);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert_eq!(list(&w).0, 10);
        w.find.clear();
        w.step(0, false);
        if let Page::List(x) = &mut w.page { let n = x.feed.fields.iter().position(|f| f.name == "Наименование").unwrap(); x.only(&w.i, 7, n) }
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert_eq!(list(&w).0, 1);
        // the list waits as it was left
        let other = w.i.cfg.objects.iter().position(|o| o.name == "Склады").unwrap();
        w.visit(other, false);
        w.visit(goods, false);
        assert_eq!(list(&w).0, 1);
        if let Page::List(x) = &mut w.page { x.feed.ask.only.clear(); x.again(&w.i, None) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Backspace);
        assert_eq!(list(&w), (1, 0, 1));
        w.dark = true;
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.may_close());
    }
    #[test]
    fn an_administrator_keeps_users_and_sessions() {
        let base = std::env::temp_dir().join(format!("registr-access-{}.db", std::process::id()));
        for e in ["", ".events"] { let _ = std::fs::remove_file(format!("{}{e}", base.display())); }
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
        for e in ["", ".events"] { let _ = std::fs::remove_file(format!("{}{e}", base.display())); }
    }
    #[test]
    fn two_people_and_the_marked_ones() {
        let base = std::env::temp_dir().join(format!("registr-order-{}.db", std::process::id()));
        for e in ["", ".events"] { let _ = std::fs::remove_file(format!("{}{e}", base.display())); }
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
        let marked = |w: &Work| if let Page::List(t) = &w.page { (0..t.feed.count).filter(|k| { let (p, n) = t.feed.line(&w.i, *k).unwrap().unwrap(); p[n].marked }).count() } else { 0 };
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
        for e in ["", ".events"] { let _ = std::fs::remove_file(format!("{}{e}", base.display())); }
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
        // Esc leaves the cell first, then the form
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_none());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_some() && w.over.len() == 1);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_none() && w.over.len() == 1);
    }
    #[test]
    fn a_form_that_holds_the_window_lets_nothing_else_be_opened() {
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap();
        w.go(m);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        w.i.set(&Value::Obj(w.over[0].f.clone()), "режимоткрытияокна", Value::Sys("РежимОткрытияОкнаФормы".into(), "БлокироватьВесьИнтерфейс".into())).unwrap();
        let n = w.tabs.len();
        for _ in 0..3 { key(&mut w, &ctx, Modifiers::COMMAND, Key::T) }
        assert_eq!((w.tabs.len(), w.over.len()), (n, 1));
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.over.is_empty());
        for _ in 0..3 { key(&mut w, &ctx, Modifiers::COMMAND, Key::T) }
        assert!(w.tabs.len() > n);
    }
    #[test]
    fn enter_goes_from_field_to_field() {
        let shop = plain_shop("enter");
        let mut w = Work::open(&shop.0, ":memory:", "Проба", false, Login::Env).unwrap();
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
        let seen: Vec<String> = f.fields.iter().zip(&f.cells).filter(|(x, _)| main_field(Kind::Catalog, x)).map(|(_, c)| match &c.edit { Edit::Text(s) | Edit::Lost(s) => s.clone(), Edit::Pick(p) => p.as_ref().map(|p| p.text.clone()).unwrap_or_default(), Edit::Flag(_) => String::new() }).collect();
        assert_eq!(seen, ["Сахар", "", "", "кг", "12,00"]);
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
        let Page::List(t) = &w.page else { panic!() };
        let (p, _) = t.feed.line(&w.i, 0).unwrap().unwrap();
        assert!(p.len() == 1 && p[0].cells.iter().any(|c| c == "70,00"), "{:?}", p[0].cells);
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
    /// The payment with contracts, clients are there. The place of an element of its form.
    fn contracts(name: &str) -> (contracts::Folder, Work, usize) {
        let d = contracts::made(Path::new("../examples/savdo"), name);
        let w = Work::open(&d.0, ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Торговля.ДляВыбора", vec![]).unwrap();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "Оплата").unwrap();
        (d, w, m)
    }
    #[test]
    fn a_thing_is_found_chosen_and_made_from_a_field() {
        let (_d, mut w, m) = contracts("own");
        let ctx = Context::default();
        w.go(m);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        let f = w.over[0].f.clone();
        let item = |n: &str| inside(&f).items.borrow().iter().position(|x| x.name == n).unwrap();
        let focus = |w: &mut Work, n: &str| { ctx.memory_mut(|m| m.request_focus(w.over[0].place(item(n), None))); for _ in 0..2 { frame(w, &ctx, vec![]) } };
        let write = |w: &mut Work, t: &str| { frame(w, &ctx, vec![In::Text(t.into())]); std::thread::sleep(std::time::Duration::from_millis(170)); for _ in 0..2 { frame(w, &ctx, vec![]) } };
        let text = |w: &Work, n: &str| w.i.show_text(&f, item(n), None);
        // nothing is offered before the client is known
        focus(&mut w, "Договор");
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        assert!(fields::busy(&ctx));
        // Esc closes what hangs under the field, not the form
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(!fields::busy(&ctx) && w.over.len() == 1);
        // the second of what was found; Enter goes on to the contract
        focus(&mut w, "Контрагент");
        write(&mut w, "сад");
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!(text(&w, "Контрагент"), "ООО Сад");
        assert!(ctx.memory(|m| m.has_focus(w.over[0].place(item("Договор"), None))));
        // the whole list has only contracts of this client that suit
        key(&mut w, &ctx, Modifiers::NONE, Key::F4);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        // the third is marked for deletion: the list shows it with its sign
        if let Page::List(x) = &w.page { assert_eq!((x.feed.count, x.choosing.is_some()), (3, true)) } else { panic!("{}", w.note) }
        key(&mut w, &ctx, Modifiers::NONE, Key::ArrowDown);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert!(w.under.is_empty() && w.over.len() == 1 && matches!(&w.page, Page::List(x) if x.feed.meta == m), "{} {} {:?} {}", w.under.len(), w.over.len(), w.over.last().map(|x| x.error.clone()), w.note);
        assert_eq!(text(&w, "Договор"), "ООО Сад, договор 2");
        // another client: the contract goes, and it is said which one was there
        focus(&mut w, "Контрагент");
        key(&mut w, &ctx, Modifiers::COMMAND, Key::A);
        write(&mut w, "восток");
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!((text(&w, "Контрагент").as_str(), text(&w, "Договор").as_str()), ("ООО Восток", ""));
        // one that is not there yet is made on the way, with its name and its owner
        let k = item("Договор");
        let contract = w.i.cfg.objects.iter().position(|o| o.name == "Договоры").unwrap();
        w.away(Target::Own(k, None), Did::New(contract, "Новый".into()));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(matches!(&w.page, Page::Form(f) if f.changed && !f.saved), "{}", w.note);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.leave.is_some() && w.under.len() == 1);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        assert!(w.under.is_empty(), "{}", w.note);
        assert_eq!(text(&w, "Договор"), "Новый");
        // a new one from the list is its current row
        w.away(Target::Own(k, None), Did::All(contract));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        assert_eq!(w.under.len(), 2);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(w.under.len() == 1 && matches!(&w.page, Page::List(x) if x.feed.count == 3));
        // leaving the program asks about the document that waits
        w.try_go(Leave::Quit);
        assert!(w.under.is_empty() && w.over.len() == 1 && w.leave.is_some());
        frame(&mut w, &ctx, vec![]);
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        // what is not found is not taken, and it is said where
        focus(&mut w, "Договор");
        key(&mut w, &ctx, Modifiers::COMMAND, Key::A);
        write(&mut w, "нет такого");
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Enter);
        assert!(w.over[0].error.as_ref().is_some_and(|e| e.1[0].contains("«нет такого» не найдено")), "{:?}", w.over[0].error);
        w.dark = true;
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
    }
    #[test]
    fn tabs_keep_what_is_open_and_the_way_leads_back() {
        let (_d, mut w, m) = contracts("tabs");
        let ctx = Context::default();
        let contract = w.i.cfg.objects.iter().position(|o| o.name == "Договоры").unwrap();
        w.visit(m, false);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert_eq!((w.tabs.len(), w.names().len()), (1, 1));
        // a document with changes stays in its tab when another section is opened
        key(&mut w, &ctx, Modifiers::NONE, Key::Insert);
        let f = w.over[0].f.clone();
        let k = inside(&f).items.borrow().iter().position(|x| x.name == "Договор").unwrap();
        w.away(Target::Own(k, None), Did::New(contract, "Новый".into()));
        assert_eq!(w.names().len(), 3, "{:?}", w.names());
        w.visit(contract, false);
        frame(&mut w, &ctx, vec![]);
        assert!(w.tabs.len() == 2 && w.at == 1 && w.under.is_empty() && w.over.is_empty() && matches!(&w.page, Page::List(x) if x.feed.meta == contract));
        // the same section is found in its tab, not opened again
        w.visit(m, false);
        assert_eq!((w.at, w.tabs.len(), w.names().len()), (0, 2, 3));
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Tab);
        assert_eq!(w.at, 1);
        key(&mut w, &ctx, Modifiers::COMMAND, Key::Num1);
        assert_eq!(w.at, 0);
        // the first name of the way: the new contract asks, «Отмена» leaves everything as it was
        w.walk(look::Trail { names: vec![], to: Some(0) });
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.leave.is_some());
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.leave.is_none() && w.goal.is_none() && w.names().len() == 3);
        // without the changes it goes on by itself
        if let Page::Form(f) = &mut w.page { f.changed = false }
        w.walk(look::Trail { names: vec![], to: Some(0) });
        for _ in 0..4 { frame(&mut w, &ctx, vec![]) }
        if w.leave.is_some() { let to = w.leave.unwrap(); w.left(to); for _ in 0..3 { frame(&mut w, &ctx, vec![]) } }
        assert_eq!(w.names().len(), 1, "{:?}", w.names());
        // a tab of its own for a thing; Ctrl+W closes it, the neighbour is seen
        let id = registr::ui::choices(&w.i, contract).unwrap()[0].id;
        w.aside((contract, id));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.tabs.len() == 3 && w.at == 1 && w.names().len() == 2 && w.recent.first().is_some_and(|r| r.0 == (contract, id)), "{:?}", w.names());
        key(&mut w, &ctx, Modifiers::COMMAND, Key::W);
        assert_eq!((w.tabs.len(), w.at), (2, 1));
        // an empty tab finds a section by its name
        key(&mut w, &ctx, Modifiers::COMMAND, Key::T);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        frame(&mut w, &ctx, vec![In::Text("догов".into())]);
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert!(w.at < 2 && matches!(&w.page, Page::List(x) if x.feed.meta == contract), "{}", w.at);
        // the last tab becomes empty, there is always one
        for _ in 0..4 { key(&mut w, &ctx, Modifiers::COMMAND, Key::W) }
        assert!(w.tabs.len() == 1 && matches!(w.page, Page::Start));
        for x in [Key::F1, Key::Escape] { key(&mut w, &ctx, Modifiers::NONE, x) }
        assert!(!w.help);
    }
    #[test]
    fn leaving_asks_in_every_tab() {
        let (_d, mut w, m) = contracts("leave");
        let ctx = Context::default();
        let contract = w.i.cfg.objects.iter().position(|o| o.name == "Договоры").unwrap();
        let change = |w: &mut Work| { w.plain(contract, None); if let Page::Form(f) = &mut w.page { f.changed = true } };
        change(&mut w);
        w.visit(m, false);
        w.new_tab();
        change(&mut w);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(w.tabs.len() == 3 && !w.may_close() && w.at == 2 && w.leave.is_some());
        // not written: the next tab with changes is seen, and a person may still stay
        w.left(Leave::Quit);
        assert!(!w.quit && w.at == 0 && w.leave.is_some());
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(!w.quit && w.leave.is_none() && matches!(&w.page, Page::Form(f) if f.changed));
        assert!(!w.may_close());
        w.left(Leave::Quit);
        assert!(w.quit);
        // the others are closed, the chosen one stays
        w.quit = false;
        w.visit(m, false);
        let n = w.at;
        w.rest = Some(n);
        w.close_tab((n + 1) % 3);
        for _ in 0..3 { frame(&mut w, &ctx, vec![]) }
        assert!(w.tabs.len() == 1 && w.rest.is_none() && matches!(&w.page, Page::List(x) if x.feed.meta == m), "{}", w.tabs.len());
    }
    #[test]
    fn a_plain_form_has_the_same_fields() {
        let (_d, mut w, m) = contracts("plain");
        let ctx = Context::default();
        w.plain(m, None);
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        let form = |w: &Work| -> (Vec<String>, Vec<String>) { let Page::Form(f) = &w.page else { panic!("{}", w.note) }; (f.fields.iter().map(|f| f.name.clone()).collect(), f.cells.iter().map(|c| match &c.edit { Edit::Text(s) | Edit::Lost(s) => s.clone(), Edit::Pick(p) => p.as_ref().map(|p| p.text.clone()).unwrap_or_default(), Edit::Flag(b) => b.to_string() }).collect()) };
        let at = |w: &Work, n: &str| form(w).0.iter().position(|x| x == n).unwrap();
        let text = |w: &Work, n: &str| form(w).1[at(w, n)].clone();
        let write = |w: &mut Work, n: &str, t: &str| {
            let k = at(w, n);
            ctx.memory_mut(|m| m.request_focus(plain_id(None, k)));
            for _ in 0..2 { frame(w, &ctx, vec![]) }
            key(w, &ctx, Modifiers::COMMAND, Key::A);
            frame(w, &ctx, vec![In::Text(t.into())]);
            key(w, &ctx, Modifiers::NONE, Key::Enter);
        };
        write(&mut w, "Скидка", "3*4");
        assert_eq!(text(&w, "Скидка"), "12,00");
        write(&mut w, "Скидка", "200");
        assert!(matches!(&w.page, Page::Form(f) if f.first_bad() == Some((None, at(&w, "Скидка")))));
        write(&mut w, "Скидка", "10");
        assert!(matches!(&w.page, Page::Form(f) if f.first_bad().is_none()));
        write(&mut w, "Срок", "сегодня");
        assert_eq!(text(&w, "Срок"), registr::value::date_text(registr::value::now(), "dd.MM.yyyy"));
        // the calendar opens, Esc closes only it
        ctx.memory_mut(|m| m.request_focus(plain_id(None, at(&w, "Срок"))));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::F4);
        assert!(fields::busy(&ctx));
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(!fields::busy(&ctx) && w.leave.is_none());
        write(&mut w, "Контрагент", "ООО Сад");
        assert_eq!(text(&w, "Контрагент"), "ООО Сад");
        let (k, contract) = (at(&w, "Договор"), w.i.cfg.objects.iter().position(|o| o.name == "Договоры").unwrap());
        w.away(Target::Plain(None, k), Did::All(contract));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        key(&mut w, &ctx, Modifiers::NONE, Key::Enter);
        assert_eq!(text(&w, "Договор"), "ООО Сад, договор 1");
        // looked at and left: nothing has changed
        let Page::Form(f) = &mut w.page else { panic!() };
        f.changed = false;
        let Edit::Pick(Some(c)) = f.cells[k].edit.clone() else { panic!() };
        w.away(Target::Plain(None, k), Did::Open(c.meta, c.id));
        for _ in 0..2 { frame(&mut w, &ctx, vec![]) }
        assert!(matches!(&w.page, Page::Form(f) if f.meta == contract && f.saved));
        key(&mut w, &ctx, Modifiers::NONE, Key::Escape);
        assert!(matches!(&w.page, Page::Form(f) if f.meta == m && !f.changed));
        write(&mut w, "Контрагент", "Садовод");
        assert_eq!(text(&w, "Договор"), "");
        assert!(matches!(&w.page, Page::Form(f) if f.notes[&(None, k)].contains("договор 1")));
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
    fn a_form_that_fails_says_so_in_a_window() {
        let mut w = Work::open(Path::new("../tests/forms"), ":memory:", "Проба", false, Login::Env).unwrap();
        let m = w.i.cfg.objects.iter().position(|o| o.name == "Продажи").unwrap();
        w.plain(m, None);
        w.fault(m, "Форма: товар не выбран".into());
        assert!(matches!(&w.asked[..], [(_, text, buttons, ..)] if text.contains("товар не выбран") && buttons.len() == 1));
        for _ in 0..2 { frame(&mut w, &Context::default(), vec![]) }
        assert_eq!(w.asked.len(), 1, "it stays until the person has read it");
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
        assert!(matches!(&w.page, Page::List(t) if t.feed.count == 1), "{}", w.note);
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
        let _ = std::fs::remove_dir_all(dir);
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
        let _ = std::fs::remove_dir_all(dir);
    }
}
