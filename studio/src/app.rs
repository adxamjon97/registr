//! State of the studio: open pages, search, checks, a program under the debugger. Nothing here draws.
use registr::tr::tr;
use crate::crash::{self, Draft, Drafts};
use crate::bsl::{self, Exports, Method, Problem};
use crate::git;
use crate::icons;
use crate::object::{self, Form as Asked, Out, Sheet, Use};
use crate::project::{self, Hit, LIMIT, Node, Project, Text as Disk, What};
use crate::text::{Do, Text};
use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};
use registr::{change, names};
use registr::meta::Kind;
use registr::source::{Form, Source};
use registr::debug::{Event, Go, Level, Studio as Debugger, VAR, Var};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub struct Doc { pub text: Text, disk: Disk, pub dirty: bool, lines: usize, /** The edit that was checked last. */ checked: u64, pub touched: Instant }
pub enum Page { Module(usize, Box<Doc>), /** `None`: it can only be looked at. */ Object(usize, Option<Box<Sheet>>) }

enum News {
    /// The dump of the configuration is ready, with a note about what was left out.
    Ready(Source, Result<Option<String>, String>),
    /// The configuration was read anew after a change; the object to show then.
    Read { of: usize, project: Result<Project, String>, show: Option<(Kind, String)> },
    Uses(Result<Vec<Use>, String>),
    /// A change of the whole configuration is on the disk.
    Done(Result<Done, String>),
    /// Places that say the old names of fields.
    Names(Vec<names::Moved>, Result<Vec<object::Spot>, String>),
    /// What the start of the program changes in its base, and the size of the file.
    Base(Vec<registr::shape::Change>, Option<u64>),
    /// Methods and errors of all modules, and how long it took.
    Index { of: usize, methods: Vec<Vec<Method>>, problems: Vec<Vec<Problem>>, ms: u128 },
    Found { of: usize, hits: Vec<Hit>, usages: bool },
    Git(Option<git::State>, Option<String>),
    Line(String),
    /// The program with this number has closed its output.
    Ended(u32),
}
/// After such a change: what to say, what to show, whose name is another one now, modules to look at.
struct Done { say: String, show: Option<(Kind, String)>, moved: Option<(Kind, String, String)> }
pub struct Session { link: Debugger, child: Child, pub levels: Vec<Level>, pub level: usize, asked: HashSet<u64> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Tree, Find, Git }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bottom { Problems, Output, Debug, Usages }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask { No, Close(usize), Quit, Overwrite(usize), /** Texts of a program that fell. */ Left }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Save, SaveAll, CloseTab, Reload, Undo, Redo, Comment, FindHere, FindAll, Line, Definition, Usages, Palette, Commands, Complete,
    Tree, Panel, Outline, Theme, Run, Over, Into, Out, Pause, Stop, Point, Quit,
}
type Row = (Cmd, &'static str, &'static str, Option<(Modifiers, Key)>);
const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };
/// Commands: the same table serves keys, the menu and the palette. A command with Shift stands before the one without.
pub const COMMANDS: &[Row] = words!(&[
    (Cmd::SaveAll, icons::SAVE, "Сохранить всё", Some((CTRL_SHIFT, Key::S))), (Cmd::Save, icons::SAVE, "Сохранить", Some((CTRL, Key::S))),
    (Cmd::CloseTab, icons::X, "Закрыть вкладку", Some((CTRL, Key::W))), (Cmd::Reload, icons::REFRESH_CW, "Перечитать конфигурацию", None),
    (Cmd::Undo, icons::UNDO_2, "Отменить", None), (Cmd::Redo, icons::REDO_2, "Повторить", None), (Cmd::Comment, icons::MESSAGE_SQUARE_CODE, "Закомментировать строки", None),
    (Cmd::FindAll, icons::TEXT_SEARCH, "Найти в конфигурации", Some((CTRL_SHIFT, Key::F))), (Cmd::FindHere, icons::SEARCH, "Найти в модуле", Some((CTRL, Key::F))), (Cmd::Line, icons::ARROW_RIGHT_TO_LINE, "Перейти к строке", Some((CTRL, Key::G))),
    (Cmd::Usages, icons::TEXT_SEARCH, "Где используется", Some((Modifiers::SHIFT, Key::F12))), (Cmd::Definition, icons::CROSSHAIR, "Перейти к определению", Some((Modifiers::NONE, Key::F12))),
    (Cmd::Commands, icons::TERMINAL, "Все команды", Some((CTRL_SHIFT, Key::P))), (Cmd::Palette, icons::SEARCH, "Найти объект, метод или команду", Some((CTRL, Key::P))), (Cmd::Complete, icons::TEXT_SEARCH, "Подсказать имя", Some((CTRL, Key::Space))),
    (Cmd::Outline, icons::LIST_TREE, "Методы модуля", Some((CTRL_SHIFT, Key::O))), (Cmd::Tree, icons::FILES, "Конфигурация", Some((CTRL, Key::B))), (Cmd::Panel, icons::TRIANGLE_ALERT, "Нижняя панель", Some((CTRL, Key::J))), (Cmd::Theme, icons::SUN_MOON, "Светлая или тёмная тема", None),
    (Cmd::Stop, icons::SQUARE, "Остановить", Some((Modifiers::SHIFT, Key::F5))), (Cmd::Run, icons::PLAY, "Запустить или продолжить", Some((Modifiers::NONE, Key::F5))), (Cmd::Point, icons::CROSSHAIR, "Точка останова", Some((Modifiers::NONE, Key::F9))),
    (Cmd::Over, icons::REDO_DOT, "Шаг через", Some((Modifiers::NONE, Key::F10))), (Cmd::Out, icons::ARROW_UP_FROM_DOT, "Выйти из метода", Some((Modifiers::SHIFT, Key::F11))), (Cmd::Into, icons::ARROW_DOWN_TO_DOT, "Шаг внутрь", Some((Modifiers::NONE, Key::F11))), (Cmd::Pause, icons::PAUSE, "Пауза", None),
    (Cmd::Quit, icons::LOG_OUT, "Выход", None),
]);
pub fn row(c: Cmd) -> &'static Row { COMMANDS.iter().find(|x| x.0 == c).unwrap_or(&COMMANDS[0]) }
pub fn keys(r: &Row) -> String { r.3.map_or(String::new(), |(m, k)| KeyboardShortcut::new(m, k).format(&eframe::egui::ModifierNames::NAMES, cfg!(target_os = "macos"))) }

/// What a row of the palette does.
#[derive(Clone, Copy, Debug)]
pub enum Pick { Go(usize, usize), Object(usize), Do(Cmd) }
pub struct Choice { pub icon: &'static str, pub label: String, pub note: String, pub pick: Pick }
#[derive(Default)]
pub struct Palette { pub open: bool, pub text: String, pub at: usize, pub rows: Vec<Choice> }
#[derive(Default)]
pub struct Complete { pub rows: Vec<(String, String)>, pub at: usize, back: usize }

pub struct App {
    pub ctx: Context,
    pub dark: bool, /** The language that was chosen for the window. */ pub lang: &'static str,
    run: Option<PathBuf>,
    pub cfg_path: String, pub base: String, pub failure: String,
    pub project: Option<Arc<Project>>,
    pub tree: Vec<Node>, unfolded: HashSet<String>,
    pub pages: Vec<Page>, pub cur: usize,
    pub methods: Vec<Vec<Method>>, pub problems: Vec<Vec<Problem>>, exports: Exports,
    pub points: BTreeMap<String, BTreeSet<usize>>,
    pub query: String, pub found: Vec<Hit>, pub usages: Vec<Hit>, pub usages_of: String,
    /// Number of the last question to a thread: older answers are thrown away.
    asked: usize, indexed: usize,
    pub side: Option<Side>, pub bottom: Option<Bottom>,
    pub palette: Palette, pub complete: Complete, pub ask: Ask,
    pub git: Option<git::State>, pub message: String,
    pub session: Option<Session>, pub vars: Vec<Var>, pub output: Vec<String>, pub eval: String,
    pub status: String,
    news: (Sender<News>, Receiver<News>),
    /// The element to put the keyboard on.
    pub focus: Option<&'static str>,
    pub reveal: bool,
    pub leave: bool,
    /// A question about a whole object.
    pub object: Option<object::Ask>,
    /// A command that waits until the field under the keyboard gives its text.
    pub later: Option<Cmd>,
    reads: usize, reading: bool, checking: bool,
    /// What to say when the configuration is checked again.
    said: String,
    moved: Option<(Kind, String, String)>,
    /// Fields that got other names, with the configuration as it was: their old names are looked for. `starts`: the program waits for the answer.
    renamed: Option<(Arc<Project>, Vec<names::Moved>)>,
    starts: bool,
    drafts: Drafts,
    /// Unsaved texts of this configuration from a program that fell, with their files.
    left: Vec<(PathBuf, Draft)>,
}
impl Drop for App { fn drop(&mut self) { if std::thread::panicking() { self.put_aside(); } self.end() } }

/// `Продажа: Модуль объекта` → `Продажа`.
pub fn short(t: &str) -> &str { t.split(':').next().unwrap_or(t) }
/// The address of the base for a started program.
pub const BASE: &str = "REGISTR_BASE";
/// A file beside the configuration.
pub fn default_base(s: &Source) -> String { s.path.with_file_name(format!("{}.db", s.path.file_stem().unwrap_or_default().to_string_lossy())).to_string_lossy().into_owned() }
/// An address of PostgreSQL without its password.
pub fn hide_password(a: &str) -> String {
    match a.split_once("://").and_then(|(s, r)| Some((s, r.rsplit_once('@')?))) { Some((s, (who, at))) => format!("{s}://{}@{at}", who.split(':').next().unwrap_or("")), None => a.into() }
}

impl Page { pub fn dirty(&self) -> bool { match self { Page::Module(_, d) => d.dirty, Page::Object(_, s) => s.as_ref().is_some_and(|s| s.dirty()) } } }
impl App {
    pub fn new(ctx: Context, run: Option<PathBuf>) -> App {
        App {
            ctx, dark: true, lang: "", run, cfg_path: String::new(), base: String::new(), failure: String::new(), project: None, tree: vec![], unfolded: HashSet::from(["Документы".to_string()]), pages: vec![], cur: 0,
            methods: vec![], problems: vec![], exports: Exports::new(), points: BTreeMap::new(), query: String::new(), found: vec![], usages: vec![], usages_of: String::new(), asked: 0, indexed: 0, side: Some(Side::Tree), bottom: None,
            palette: Palette::default(), complete: Complete::default(), ask: Ask::No, git: None, message: String::new(), session: None, vars: vec![], output: vec![], eval: String::new(), status: String::new(), news: channel(), focus: None, reveal: false, leave: false, object: None, later: None, reads: 0, reading: false, checking: false, said: String::new(), moved: None, renamed: None, starts: false, drafts: Drafts::new(crate::bases::drafts()), left: vec![],
        }
    }
    pub fn open(&mut self, cfg: &str, base: &str) { (self.cfg_path, self.base) = (cfg.into(), base.into()); self.load() }
    pub fn load(&mut self) {
        self.failure.clear();
        let s = match Source::find(Path::new(self.cfg_path.trim())) { Ok(s) => s, Err(x) => return self.fail(x) };
        if s.form == Form::Xml { return self.loaded(s) }
        // what others have changed in the project comes through the converter
        self.status = t!("Чтение конфигурации…").into();
        let (tx, wake) = (self.news.0.clone(), self.wake());
        std::thread::spawn(move || { let r = s.prepare(&AtomicBool::new(false)); let _ = tx.send(News::Ready(s, r)); wake() });
    }
    /// What the status says when the configuration is read.
    pub fn tell(&mut self, t: String) { self.said = t }
    fn fail(&mut self, x: String) { self.failure = x.clone(); self.status = x }
    fn loaded(&mut self, s: Source) {
        self.reads += 1;
        self.reading = false;
        match Project::load(s) { Ok(p) => self.placed(p), Err(x) => self.fail(x) }
    }
    /// Reads the configuration again in another thread, after a change of ours.
    fn reread(&mut self, show: Option<(Kind, String)>) {
        let Some(s) = self.project.as_ref().map(|p| p.source.clone()) else { return };
        self.reads += 1;
        self.reading = true;
        let (of, tx, wake) = (self.reads, self.news.0.clone(), self.wake());
        std::thread::spawn(move || { let _ = tx.send(News::Read { of, project: Project::load(s), show }); wake() });
    }
    fn placed(&mut self, p: Project) {
        let (old, first) = (self.project.clone(), self.project.is_none());
        let base = default_base(&p.source);
        let p = Arc::new(p);
        if self.base.trim().is_empty() { self.base = base }
        self.methods = vec![vec![]; p.files.len()];
        self.problems = vec![vec![]; p.files.len()];
        self.exports.clear();
        // pages that are still there keep their places and what was typed
        if let Some(old) = old {
            let pages = std::mem::take(&mut self.pages);
            let moved = self.moved.take();
            let name = |k: Kind, n: &str| match &moved { Some((m, a, b)) if *m == k && a == n => b.to_lowercase(), _ => n.to_lowercase() };
            // names of modules and nodes start with that of their object
            let module = |n: &str| match &moved { Some((k, a, b)) => match n.strip_prefix(&format!("{}.{a}", k.ru())) { Some(r) if r.is_empty() || r.starts_with('.') => format!("{}.{b}{r}", k.ru()), _ => n.into() }, None => n.to_string() };
            self.unfolded = self.unfolded.iter().map(|n| module(n)).collect();
            self.points = std::mem::take(&mut self.points).into_iter().map(|(n, v)| (module(&n), v)).collect();
            self.pages = pages.into_iter().filter_map(|x| Some(match x {
                Page::Module(f, d) => Page::Module(p.file(&module(&old.files[f].name))?, d),
                Page::Object(o, s) => { let m = &old.cfg.objects[o]; let o = p.cfg.find(m.kind, &name(m.kind, &m.name))?; Page::Object(o, match s { Some(s) if s.dirty() => Some(s), Some(s) => Sheet::open(&p, o).map(|n| Box::new(s.after(n))), None => None }) }
            })).collect();
            self.cur = self.cur.min(self.pages.len().saturating_sub(1));
        }
        self.project = Some(p);
        if first { self.look_for_left() }
        self.show_tree();
        self.index();
        self.look_at_git(None);
    }
    fn wake(&self) -> impl Fn() + Send + Clone + 'static { let c = self.ctx.clone(); move || c.request_repaint() }
    /// Reads all modules in another thread: names of methods, then errors.
    fn index(&mut self) {
        let Some(p) = self.project.clone() else { return };
        self.asked += 1;
        self.indexed = self.asked;
        self.checking = true;
        let (of, tx, open, wake) = (self.asked, self.news.0.clone(), self.texts(), self.wake());
        self.status = t!("Проверка конфигурации…").into();
        std::thread::spawn(move || {
            let t = Instant::now();
            let text = |f: usize| open.get(&f).cloned().unwrap_or_else(|| Disk::read(&p.files[f].path).map(|t| t.text).unwrap_or_default());
            let methods: Vec<Vec<Method>> = (0..p.files.len()).map(|f| bsl::methods(&text(f))).collect();
            let exports = p.exports(&methods);
            let problems = (0..p.files.len()).map(|f| bsl::check(&text(f), &p.context(f), &exports)).collect();
            let _ = tx.send(News::Index { of, methods, problems, ms: t.elapsed().as_millis() });
            wake();
        });
    }
    /// Texts that a fall has left without saving.
    fn look_for_left(&mut self) {
        let Some(p) = &self.project else { return };
        self.left = self.drafts.left();
        self.left.retain(|(f, d)| p.files.iter().any(|x| x.path == d.path) && {
            // the very text of the module is of no use
            let same = Disk::read(&d.path).is_ok_and(|t| t.text == d.text);
            if same { let _ = std::fs::remove_file(f); }
            !same
        });
        if !self.left.is_empty() { self.ask = Ask::Left }
    }
    /// Puts them back into the editor, unsaved; `Undo` gives the text of the disk.
    fn take_left(&mut self) {
        let Some(p) = self.project.clone() else { return };
        for (file, d) in std::mem::take(&mut self.left) {
            let Some(f) = p.files.iter().position(|x| x.path == d.path) else { continue };
            self.go(f, 0, 0);
            if self.doc().is_none_or(|x| x.0 != f) { continue }
            if let Some(x) = self.doc_mut() { x.text.act(Do::All, false); x.text.insert(&d.text); x.text.go(d.caret.0, d.caret.1) }
            self.edited();
            self.complete.rows.clear();
            self.reveal = true;
            if self.put_aside() { let _ = std::fs::remove_file(file); }
        }
        self.status = t!("Текст возвращён, но ещё не сохранён").into();
    }
    /// Unsaved modules go to files of their own. False: some did not.
    fn put_aside(&mut self) -> bool {
        let Some(p) = &self.project else { return true };
        self.drafts.at = Instant::now();
        let mut ok = true;
        for x in &self.pages {
            let Page::Module(f, d) = x else { continue };
            let path = &p.files[*f].path;
            if d.dirty && self.drafts.late(path, d.text.edits) { ok &= self.drafts.keep(&Draft { path: path.clone(), was: crash::sum(&d.disk.text), caret: d.text.place(), text: d.text.text() }, d.text.edits).is_ok() }
        }
        ok
    }
    /// Called before each drawing: about every ten seconds while something is not saved.
    fn guard(&mut self) {
        let Some(p) = &self.project else { return };
        let dirty = || self.pages.iter().filter_map(|x| if let Page::Module(f, d) = x { d.dirty.then(|| (&p.files[*f].path, d.text.edits)) } else { None });
        self.drafts.only(|p| dirty().any(|x| x.0 == p));
        if !dirty().any(|x| self.drafts.late(x.0, x.1)) { return }
        let wait = crash::EVERY.saturating_sub(self.drafts.at.elapsed());
        if wait.is_zero() { self.put_aside(); } else { self.ctx.request_repaint_after(wait) }
    }
    /// Texts of open modules: they may differ from the disk.
    fn texts(&self) -> HashMap<usize, String> { self.pages.iter().filter_map(|p| if let Page::Module(f, d) = p { Some((*f, d.text.text())) } else { None }).collect() }
    /// The studio of git: its state, after a commit when there is a message.
    pub fn look_at_git(&mut self, commit: Option<String>) {
        let Some(p) = self.project.clone() else { return };
        let (tx, wake) = (self.news.0.clone(), self.wake());
        std::thread::spawn(move || {
            let done = commit.map(|m| git::commit(&p.root, &m).err().unwrap_or_default());
            let _ = tx.send(News::Git(git::state(&p.root), done));
            wake();
        });
    }
    pub fn commit(&mut self) {
        let m = self.message.trim().to_string();
        if m.is_empty() { self.focus = Some("message"); self.status = t!("Напишите, что изменено").into(); return }
        if self.save_all() { self.look_at_git(Some(m)) }
    }

    /// What other threads have brought. Called before each drawing.
    pub fn receive(&mut self) {
        self.guard();
        // a thread that fell brings nothing: what waited for it goes on
        if let Some(x) = crash::fault() {
            (self.reading, self.checking) = (false, false);
            if let Some(a) = self.object.as_mut().filter(|a| a.busy || a.uses.is_none()) { (a.busy, a.bad) = (false, t!("Внутренняя ошибка: {x}", x)) }
            self.status = t!("Внутренняя ошибка в фоновой работе: {x}", x);
            self.print(self.status.clone());
        }
        while let Ok(n) = self.news.1.try_recv() {
            match n {
                News::Ready(s, r) => match r { Ok(note) => { self.loaded(s); if let Some(n) = note { self.print(format!("edtconv: {n}")) } } Err(x) => self.fail(x) },
                News::Read { of, project, show } if of == self.reads => { self.reading = false; match project {
                    Ok(p) => { self.placed(p); if let Some((k, n)) = show { if let Some(o) = self.project.as_ref().and_then(|p| p.cfg.find(k, &n.to_lowercase())) { self.go_object(o); if let Some(s) = self.sheet() { s.start.set(true) } self.unfolded.insert(k.title().into()); self.show_tree() } } }
                    Err(x) => self.fail(x),
                } },
                News::Uses(r) => if let Some(a) = &mut self.object { match r { Ok(u) => a.uses = Some(u), Err(x) => (a.uses, a.bad) = (Some(vec![]), x) } },
                News::Done(r) => match r {
                    Err(x) => if let Some(a) = &mut self.object { (a.busy, a.bad) = (false, x) } else { self.status = x },
                    Ok(d) => {
                        self.object = None;
                        self.moved = d.moved;
                        self.said = d.say;
                        self.fresh();
                        self.reread(d.show);
                        if std::mem::take(&mut self.starts) { self.look_at_base() }
                    }
                },
                News::Names(moved, r) => {
                    self.renamed = None;
                    match r {
                        Ok(places) if !places.is_empty() => self.ask_object(Asked::Names { moved, places }),
                        r => { if let Err(x) = r { self.status = t!("Старое имя не найдено в модулях: {x}", x) } if std::mem::take(&mut self.starts) { self.look_at_base() } }
                    }
                }
                News::Base(changes, size) => { self.status.clear(); if changes.iter().any(|c| c.serious()) { self.ask_object(Asked::Base { changes, size }) } else if let Err(x) = self.launch() { self.status = x } }
                News::Index { of, methods, problems, ms } if of == self.indexed => {
                    self.checking = false;
                    let Some(p) = &self.project else { continue };
                    self.exports = p.exports(&methods);
                    (self.methods, self.problems) = (methods, problems);
                    self.status = t!("Проверено модулей: {n}, {ms} мс", n = p.files.iter().filter(|f| f.path.exists()).count(), ms);
                    // a check of what was there before the reading must not take the message
                    if !self.reading && !self.said.is_empty() { self.status = std::mem::take(&mut self.said) }
                    for i in 0..self.pages.len() { self.check(i) }
                }
                News::Found { of, hits, usages } if of == self.asked => {
                    self.status = if hits.len() == LIMIT { t!("Показаны первые {n} {n|строка|строки|строк}", n = LIMIT) } else { t!("Найдено строк: {n}", n = hits.len()) };
                    if usages { self.usages = hits; self.bottom = Some(Bottom::Usages) } else { self.found = hits }
                }
                News::Git(s, done) => {
                    self.git = s;
                    match done { Some(e) if e.is_empty() => { self.message.clear(); self.status = t!("Изменения зафиксированы").into() } Some(e) => self.status = t!("Не зафиксировано: {e}", e), None => {} }
                }
                News::Line(l) => self.print(l),
                News::Ended(id) => self.ended(id),
                _ => {}
            }
        }
        while let Some(e) = self.session.as_ref().and_then(|s| s.link.events.try_recv().ok()) { self.event(e) }
        // a check waits until the person stops typing
        if let Some(Page::Module(_, d)) = self.pages.get(self.cur) {
            if d.checked != d.text.edits {
                let left = Duration::from_millis(300).saturating_sub(d.touched.elapsed());
                if left.is_zero() { self.check(self.cur) } else { self.ctx.request_repaint_after(left) }
            }
        }
    }

    // ---- pages ----

    pub fn doc(&self) -> Option<(usize, &Doc)> { if let Page::Module(f, d) = self.pages.get(self.cur)? { Some((*f, d)) } else { None } }
    pub fn doc_mut(&mut self) -> Option<&mut Doc> { if let Page::Module(_, d) = self.pages.get_mut(self.cur)? { Some(d) } else { None } }
    /// Another language of the window, at once and the next time.
    pub fn speak(&mut self, lang: &'static str) {
        self.lang = lang;
        crate::bases::speak(lang, "");
        if cfg!(test) { return }
        let mut b = crate::bases::Bases::load();
        b.taste.lang = lang;
        if let Err(x) = b.save() { self.status = x }
    }
    fn show_tree(&mut self) { if let Some(p) = &self.project { self.tree = p.tree(&self.unfolded) } }
    pub fn unfold(&mut self, id: &str) { if !self.unfolded.remove(id) { self.unfolded.insert(id.into()); } self.show_tree() }
    pub fn click(&mut self, n: &Node) { match n.what { What::Folder => self.unfold(&n.id), What::Object(o) => self.go_object(o), What::Module(f) => self.go(f, 0, 0) } }
    pub fn select(&mut self, i: usize) { self.cur = i; self.complete.rows.clear(); if matches!(self.pages.get(i), Some(Page::Module(..))) { self.focus = Some("code") } }
    pub fn go_object(&mut self, o: usize) {
        let at = self.pages.iter().position(|p| matches!(p, Page::Object(x, _) if *x == o)).unwrap_or_else(|| { let s = self.project.as_ref().and_then(|p| Sheet::open(p, o)).map(Box::new); self.pages.push(Page::Object(o, s)); self.pages.len() - 1 });
        self.select(at);
    }
    pub fn sheet(&mut self) -> Option<&mut Sheet> { if let Page::Object(_, s) = self.pages.get_mut(self.cur)? { s.as_deref_mut() } else { None } }
    /// What was done on the page of an object.
    pub fn done(&mut self, x: Out) {
        match x {
            Out::Go(What::Object(o)) => self.go_object(o),
            Out::Go(What::Module(f)) => self.go(f, 0, 0),
            Out::Go(What::Folder) => {}
            Out::Save => { self.save(self.cur, false); }
            Out::Rename(n) => if let Some((k, old)) = self.here() { self.ask_rename(k, old, n) },
            x => if let Some(t) = self.sheet().and_then(|s| s.take(x)) { self.status = t },
        }
    }
    /// Kind and name of the object on the screen.
    fn here(&self) -> Option<(Kind, String)> { let Page::Object(o, _) = self.pages.get(self.cur)? else { return None }; let o = &self.project.as_ref()?.cfg.objects[*o]; Some((o.kind, o.name.clone())) }

    // ---- whole objects ----

    /// Whether the configuration can be changed here.
    pub fn own(&self) -> bool { self.project.as_ref().is_some_and(|p| p.source.form == Form::Xml) }
    fn ask_object(&mut self, form: Asked) { self.object = Some(object::Ask { form, uses: None, busy: false, bad: String::new(), fresh: true }) }
    pub fn ask_new(&mut self, kind: Kind, from: Option<String>) {
        let name = from.as_ref().map(|f| (2..).map(|n| format!("{f}{n}")).find(|n| self.project.as_ref().is_none_or(|p| p.cfg.find(kind, &n.to_lowercase()).is_none())).unwrap_or_default()).unwrap_or_default();
        self.ask_object(Asked::New { kind, title: change::title_of(&name), from, name, own: false });
    }
    fn ask_rename(&mut self, kind: Kind, old: String, new: String) {
        let free = change::good_name(&new).and_then(|_| if new.to_lowercase() != old.to_lowercase() && self.project.as_ref().is_some_and(|p| p.cfg.find(kind, &new.to_lowercase()).is_some()) { Err(t!("Имя «{new}» уже есть", new)) } else { Ok(()) });
        if let Err(x) = free { if let Some(s) = self.sheet() { s.bad = Some(("Name".into(), x, new)) } return }
        if let Some(s) = self.sheet() { s.bad = None }
        self.look_for_uses(kind, old.clone(), |p| p.extension().is_some_and(|e| e == "bsl"), true);
        self.ask_object(Asked::Rename { kind, old, new });
    }
    pub fn ask_uses(&mut self, kind: Kind, name: String, delete: bool) {
        self.look_for_uses(kind, name.clone(), |_| true, !delete);
        self.ask_object(Asked::Uses { kind, name, delete });
    }
    /// `all`: with lists of roles and subsystems, too.
    fn look_for_uses(&mut self, k: Kind, name: String, fits: fn(&Path) -> bool, all: bool) {
        let Some(p) = self.project.clone() else { return };
        // what is typed but not on the disk counts, too
        if !self.save_all() { return }
        let (tx, wake) = (self.news.0.clone(), self.wake());
        std::thread::spawn(move || {
            let r = if all { change::mentions(&p.source.xml, k, &name) } else { change::needs(&p.source.xml, k, &name) };
            let _ = tx.send(News::Uses(r.map(|m| p.uses(m.into_iter().filter(|(p, _)| fits(p))))));
            wake();
        });
    }
    /// Forms, modules and queries that say the old names of fields.
    fn look_for_names(&mut self) {
        // what is typed but not on the disk counts, too; other objects may add names of their own
        self.save_all();
        let Some((p, moved)) = self.renamed.clone() else { return };
        self.status = t!("Ищу старое имя в формах и модулях…").into();
        let (tx, wake) = (self.news.0.clone(), self.wake());
        std::thread::spawn(move || {
            let r = names::places(&p.source.xml, &p.cfg, &moved).map(|v| {
                let mut v: Vec<object::Spot> = v.into_iter().map(|x| { let u = p.uses(std::iter::once((x.path.clone(), 1))).remove(0); object::Spot { on: x.sure, icon: u.icon, label: format!("{} · {}", x.line, u.label), place: x } }).collect();
                v.sort_by_key(|s| !s.place.sure);
                v
            });
            let _ = tx.send(News::Names(moved, r));
            wake();
        });
    }
    /// Modules on the screen that were changed on the disk by us.
    fn fresh(&mut self) {
        let Some(p) = self.project.clone() else { return };
        for x in &mut self.pages {
            let Page::Module(f, d) = x else { continue };
            let Some(t) = Disk::read(&p.files[*f].path).ok().filter(|t| !d.dirty && p.files[*f].path.exists() && t.text != d.disk.text) else { continue };
            let at = d.text.caret;
            (d.text, d.lines, d.checked) = (Text::new(&t.text), t.text.matches('\n').count(), 0);
            d.text.go(at.0 + 1, at.1);
            d.disk = t;
        }
    }
    pub fn answer_object(&mut self, a: object::Answer) {
        if matches!((&a, &self.object), (object::Answer::Do, Some(object::Ask { form: Asked::Base { .. }, .. }))) { self.object = None; if let Err(x) = self.launch() { self.status = x } return }
        let Some(q) = &mut self.object else { return };
        match a {
            object::Answer::Cancel => {
                if let Some(object::Ask { form: Asked::Names { places, .. }, .. }) = self.object.take() { 
                    self.status = t!("Старое имя осталось, мест: {n}", n = places.len());
                    // the check that still goes after the saving says this at its end, not what it was to say
                    if std::mem::take(&mut self.starts) { self.look_at_base() } else if self.reading || self.checking { self.said = self.status.clone() }
                }
            }
            object::Answer::Go(w) => { self.object = None; self.done(Out::Go(w)) }
            object::Answer::Do => {
                let Some(root) = self.project.as_ref().map(|p| (p.source.xml.clone(), p.cfg.lang.clone())) else { return };
                type Work = Box<dyn FnOnce() -> Result<Done, String> + Send>;
                let (root, lang) = root;
                let work: Work = match &q.form {
                    Asked::New { kind, from, name, title, .. } => {
                        let (k, from, n, t) = (*kind, from.clone(), name.trim().to_string(), title.trim().to_string());
                        if let Err(x) = change::good_name(&n) { q.bad = x; return }
                        Box::new(move || {
                            match &from { Some(f) => change::copy(&root, k, f, &n)?, None => { change::create(&root, k, &n, &t, &lang)?; } }
                            Ok(Done { say: t!("Создано: {kind} «{name}»", kind = tr(k.ru()), name = n), show: Some((k, n)), moved: None })
                        })
                    }
                    Asked::Rename { kind, old, new } => {
                        let (k, a, b) = (*kind, old.clone(), new.clone());
                        Box::new(move || { change::rename(&root, k, &a, &b)?; Ok(Done { say: t!("«{a}» теперь «{b}»", a, b), show: Some((k, b.clone())), moved: Some((k, a, b)) }) })
                    }
                    Asked::Base { .. } => return,
                    Asked::Names { places, .. } => {
                        let v: Vec<names::Place> = places.iter().filter(|s| s.on).map(|s| s.place.clone()).collect();
                        Box::new(move || { names::put(&v.iter().collect::<Vec<_>>())?; Ok(Done { say: t!("Заменено мест: {n}", n = v.len()), show: None, moved: None }) })
                    }
                    Asked::Uses { kind, name, .. } => {
                        let (k, n) = (*kind, name.clone());
                        Box::new(move || { change::delete(&root, k, &n)?; Ok(Done { say: t!("Удалено: {kind} «{name}»", kind = tr(k.ru()), name = n), show: None, moved: None }) })
                    }
                };
                q.busy = true;
                q.bad.clear();
                if !self.save_all() { self.object = None; return }
                let (tx, wake) = (self.news.0.clone(), self.wake());
                std::thread::spawn(move || { let _ = tx.send(News::Done(work())); wake() });
            }
        }
    }
    /// Shows a module; `line` 0: where the caret was.
    pub fn go(&mut self, file: usize, line: usize, col: usize) {
        let Some(p) = self.project.clone() else { return };
        let at = match self.pages.iter().position(|x| matches!(x, Page::Module(f, _) if *f == file)) {
            Some(i) => i,
            None => {
                let disk = match Disk::read(&p.files[file].path) { Ok(t) => t, Err(x) => { self.status = x; return } };
                self.pages.push(Page::Module(file, Box::new(Doc { text: Text::new(&disk.text), lines: disk.text.matches('\n').count(), disk, dirty: false, checked: 0, touched: Instant::now() })));
                self.pages.len() - 1
            }
        };
        self.select(at);
        if line > 0 { if let Some(d) = self.doc_mut() { d.text.go(line, col) } self.reveal = true }
        let above = p.above(file);
        if !above.iter().all(|a| self.unfolded.contains(a)) { self.unfolded.extend(above); self.show_tree() }
    }
    pub fn title(&self, i: usize) -> (&'static str, String, bool) {
        match (&self.project, self.pages.get(i)) {
            (Some(p), Some(Page::Module(f, d))) => { let x = &p.files[*f]; (icons::BRACES, match x.object { Some(o) => format!("{}: {}", p.cfg.objects[o].name, tr(x.part()).to_lowercase()), None => x.title.clone() }, d.dirty) }
            (Some(p), Some(Page::Object(o, s))) => (project::icon(p.cfg.objects[*o].kind), p.cfg.objects[*o].name.clone(), s.as_ref().is_some_and(|s| s.dirty())),
            _ => ("", String::new(), false),
        }
    }
    pub fn close(&mut self, i: usize, sure: bool) {
        let Some(p) = self.pages.get(i) else { return };
        let dirty = p.dirty();
        if dirty && !sure { self.ask = Ask::Close(i); return }
        self.pages.remove(i);
        if i < self.cur || self.cur == self.pages.len() { self.cur = self.cur.saturating_sub(1) }
        self.select(self.cur);
        // what was not saved is not checked any more
        if dirty { self.index() }
    }
    /// The question on the screen: text, yes, no.
    pub fn question(&self) -> Option<(String, &'static str, &'static str)> {
        Some(match self.ask {
            Ask::No => return None,
            Ask::Close(i) => (t!("Сохранить изменения в «{title}»?", title = self.title(i).1), t!("Сохранить"), t!("Не сохранять")),
            Ask::Left => {
                let names: Vec<String> = self.project.iter().flat_map(|p| self.left.iter().filter_map(|(_, d)| Some(p.files.iter().find(|f| f.path == d.path)?.shown()))).take(3).collect();
                let other = self.left.iter().filter(|(_, d)| Disk::read(&d.path).is_ok_and(|t| crash::sum(&t.text) != d.was)).count();
                (t!("В прошлый раз программа закрылась, не сохранив текст модулей: {names}{more}. Вернуть его в редактор?{changed}", names = names.join(", "), more = if self.left.len() > names.len() { t!(" и ещё {n}", n = self.left.len() - names.len()) } else { String::new() }, changed = if other > 0 { t!(" После этого на диске изменено модулей: {n}, их новый текст будет заменён только при сохранении.", n = other) } else { String::new() }), t!("Вернуть"), t!("Удалить его"))
            }
            Ask::Quit => (t!("Не сохранено страниц: {n}. Сохранить их перед выходом?", n = self.dirty()), t!("Сохранить и выйти"), t!("Выйти без сохранения")),
            Ask::Overwrite(i) => (t!("Модуль «{title}» изменён на диске другой программой. Записать ваш текст поверх?", title = self.title(i).1), t!("Записать мой"), t!("Взять с диска")),
        })
    }
    /// None: cancel.
    pub fn answer(&mut self, yes: Option<bool>) {
        self.focus = Some("code");
        match (std::mem::replace(&mut self.ask, Ask::No), yes) {
            (Ask::Close(i), Some(true)) => if self.save(i, false) { self.close(i, true) },
            (Ask::Close(i), Some(false)) => self.close(i, true),
            (Ask::Overwrite(i), Some(true)) => { self.save(i, true); }
            (Ask::Overwrite(i), Some(false)) => {
                let (Some(p), Some(Page::Module(f, d))) = (self.project.clone(), self.pages.get_mut(i)) else { return };
                match Disk::read(&p.files[*f].path) { Ok(t) => { (d.text, d.lines, d.disk, d.dirty) = (Text::new(&t.text), t.text.matches('\n').count(), t, false); self.check(i) } Err(x) => self.status = x }
            }
            (Ask::Left, Some(true)) => self.take_left(),
            (Ask::Left, Some(false)) => for (f, _) in self.left.drain(..) { let _ = std::fs::remove_file(f); },
            (Ask::Quit, Some(true)) => self.leave = self.save_all() && self.renamed.is_none(),
            (Ask::Quit, Some(false)) => self.leave = true,
            _ => {}
        }
    }
    fn dirty(&self) -> usize { self.pages.iter().filter(|p| p.dirty()).count() }
    /// True: nothing to ask about, the window may close.
    pub fn quit(&mut self) -> bool { if self.leave || self.dirty() == 0 { return true } self.ask = Ask::Quit; false }
    pub fn end(&mut self) { if let Some(mut s) = self.session.take() { let _ = s.child.kill(); let _ = s.child.wait(); } }
    fn save(&mut self, i: usize, sure: bool) -> bool {
        let Some(p) = self.project.clone() else { return false };
        if let Some(Page::Object(o, Some(s))) = self.pages.get_mut(i) {
            if !s.dirty() { return true }
            let was = s.draft.was().to_string();
            if let Err(x) = s.draft.save() { self.status = t!("Не сохранено: {x}", x); return false }
            let moved = names::moved(s.kind, &p.cfg.objects[*o].name, &was, s.draft.text()).unwrap_or_default();
            self.said = t!("Сохранено: {name}", name = p.cfg.objects[*o].name);
            if !moved.is_empty() {
                let first = self.renamed.is_none();
                self.renamed.get_or_insert_with(|| (p, vec![])).1.extend(moved);
                if first { self.look_for_names() }
            }
            self.reread(None);
            self.look_at_git(None);
            return true;
        }
        let Some(Page::Module(f, d)) = self.pages.get_mut(i) else { return true };
        if !d.dirty { return true }
        let f = &p.files[*f];
        if !sure && Disk::read(&f.path).is_ok_and(|n| n.text != d.disk.text) { self.ask = Ask::Overwrite(i); return false }
        let new = !f.path.exists();
        let t = Disk { text: d.text.text(), ..d.disk.clone() };
        if let Err(x) = t.write(&f.path).and_then(|_| f.dump.as_ref().map_or(Ok(()), |d| t.write(d))) { self.status = t!("Не сохранено: {x}", x); return false }
        (d.disk, d.dirty) = (t, false);
        self.check(i);
        self.status = t!("Сохранено: {title}", title = f.shown());
        // other modules call the methods of a common one
        if f.object.is_none() { self.index() }
        if new { self.show_tree() }
        self.look_at_git(None);
        true
    }
    pub fn save_all(&mut self) -> bool { (0..self.pages.len()).all(|i| self.save(i, false)) }

    /// After an edit in the current module.
    pub fn edited(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        let (lines, at) = (d.text.lines().len() - 1, d.text.caret.0 + 1);
        let old = std::mem::replace(&mut d.lines, lines);
        d.dirty = !d.text.is(&d.disk.text);
        d.touched = Instant::now();
        if old != lines { self.move_points(at, old, lines) }
        self.offer(false);
    }
    /// Breakpoints stay on their statements when lines come and go above them.
    fn move_points(&mut self, caret: usize, old: usize, new: usize) {
        let Some(p) = self.name().and_then(|n| self.points.get_mut(&n)) else { return };
        let grown = new as isize - old as isize;
        // after an insertion the caret is at its end, after a deletion at its start
        let from = if grown > 0 { (caret as isize - grown).max(1) as usize } else { caret };
        *p = p.iter().filter_map(|&l| if l <= from { Some(l) } else if grown < 0 && l <= from + (-grown) as usize { None } else { Some((l as isize + grown) as usize) }).collect();
        self.send_points();
    }
    pub fn name(&self) -> Option<String> { Some(self.project.as_ref()?.files[self.doc()?.0].name.clone()) }

    // ---- checks ----

    fn check(&mut self, i: usize) {
        let (Some(p), Some(Page::Module(f, d))) = (self.project.clone(), self.pages.get_mut(i)) else { return };
        d.checked = d.text.edits;
        let (f, t) = (*f, d.text.text());
        self.methods[f] = bsl::methods(&t);
        if p.files[f].object.is_none() { self.exports.insert(p.files[f].title.to_lowercase(), self.methods[f].iter().filter(|m| m.export).map(|m| m.name.to_lowercase()).collect()); }
        self.problems[f] = bsl::check(&t, &p.context(f), &self.exports);
    }
    /// All remarks: the module on the screen goes first.
    pub fn all_problems(&self) -> impl Iterator<Item = (usize, &Problem)> {
        let cur = self.doc().map(|d| d.0);
        cur.into_iter().chain((0..self.problems.len()).filter(move |f| Some(*f) != cur)).flat_map(|f| self.problems[f].iter().map(move |p| (f, p)))
    }

    // ---- commands ----

    pub fn can(&self, c: Cmd) -> bool {
        match c {
            Cmd::Undo | Cmd::Redo => self.doc().is_some() || matches!(self.pages.get(self.cur), Some(Page::Object(_, Some(_)))),
            Cmd::Comment | Cmd::FindHere | Cmd::Line | Cmd::Definition | Cmd::Usages | Cmd::Complete | Cmd::Point | Cmd::Outline => self.doc().is_some(),
            Cmd::Save | Cmd::CloseTab => !self.pages.is_empty(),
            Cmd::Over | Cmd::Into | Cmd::Out => self.stopped(),
            Cmd::Pause => self.session.is_some() && !self.stopped(),
            Cmd::Stop => self.session.is_some(),
            _ => self.project.is_some(),
        }
    }
    pub fn stopped(&self) -> bool { self.session.as_ref().is_some_and(|s| !s.levels.is_empty()) }
    pub fn command(&mut self, c: Cmd) {
        if !self.can(c) { return }
        if let (Cmd::Undo | Cmd::Redo, true) = (c, self.sheet().is_some()) { return self.done(if c == Cmd::Undo { Out::Undo } else { Out::Redo }) }
        let mut act = |d| if let Some(x) = self.doc_mut() { if x.text.act(d, false) { self.edited(); self.complete.rows.clear() } self.reveal = true; self.focus = Some("code") };
        match c {
            Cmd::Undo => act(Do::Undo),
            Cmd::Redo => act(Do::Redo),
            Cmd::Comment => act(Do::Comment),
            Cmd::Save => { self.save(self.cur, false); }
            Cmd::SaveAll => { self.save_all(); }
            Cmd::CloseTab => self.close(self.cur, false),
            Cmd::Reload => self.load(),
            Cmd::Quit => self.leave = self.quit(),
            Cmd::FindHere => { let s = self.selected(); self.show_palette(format!("/{s}")) }
            Cmd::FindAll => { self.side = Some(Side::Find); self.focus = Some("search"); let s = self.selected(); if !s.is_empty() { self.query = s; self.search() } }
            Cmd::Line => self.show_palette(":".into()),
            Cmd::Outline => self.show_palette("@".into()),
            Cmd::Palette => self.show_palette(String::new()),
            Cmd::Commands => self.show_palette(">".into()),
            Cmd::Definition => self.definition(),
            Cmd::Usages => self.find_usages(),
            Cmd::Complete => self.offer(true),
            Cmd::Tree => self.side = if self.side.is_some() { None } else { Some(Side::Tree) },
            Cmd::Panel => self.bottom = if self.bottom.is_some() { None } else { Some(if self.session.is_some() { Bottom::Debug } else { Bottom::Problems }) },
            Cmd::Theme => self.dark = !self.dark,
            Cmd::Run => self.run_or_go(),
            Cmd::Point => if let Some((_, d)) = self.doc() { self.point(d.text.place().0) },
            Cmd::Over => self.step(Go::Over),
            Cmd::Into => self.step(Go::Into),
            Cmd::Out => self.step(Go::Out),
            Cmd::Pause => if let Some(s) = &self.session { s.link.pause() },
            Cmd::Stop => if let Some(s) = &mut self.session { let _ = s.child.kill(); },
        }
    }
    /// The selection when it is in one line.
    fn selected(&self) -> String { self.doc().map(|d| d.1.text.selected()).filter(|s| !s.contains('\n')).unwrap_or_default() }

    // ---- palette, search ----

    pub fn show_palette(&mut self, text: String) { self.palette = Palette { open: true, text, ..Default::default() }; self.fill_palette(); self.focus = Some("palette") }
    pub fn fill_palette(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let t = self.palette.text.clone();
        let cur = self.doc().map(|d| d.0);
        let mut rows: Vec<Choice> = vec![];
        let mut add = |icon, label: &str, note: &str, pick| rows.push(Choice { icon, label: label.into(), note: note.into(), pick });
        let q: Vec<String> = t.trim_start_matches(['>', '@']).to_lowercase().split_whitespace().map(String::from).collect();
        let fits = |s: &str| { let s = s.to_lowercase(); q.iter().all(|w| s.contains(w)) };
        let commands = |add: &mut dyn FnMut(&'static str, &str, &str, Pick)| for c in COMMANDS.iter().filter(|c| fits(tr(c.2)) && self.can(c.0)) { add(c.1, tr(c.2), &keys(c), Pick::Do(c.0)) };
        if t.starts_with('>') { commands(&mut add) }
        else if let (Some(q), Some(f)) = (t.strip_prefix(':'), cur) { if let Ok(n) = q.trim().parse::<usize>() { add(icons::ARROW_RIGHT_TO_LINE, &t!("Перейти к строке {n}", n), "", Pick::Go(f, n.max(1))) } }
        else if let (true, Some(f)) = (t.starts_with('@'), cur) { for m in self.methods[f].iter().filter(|m| fits(&m.name)) { add(icons::BRACES, &m.name, &format!("{}{}", if m.export { t!("экспорт, ") } else { "" }, m.line), Pick::Go(f, m.line)) } }
        else if let (Some(q), Some((f, d))) = (t.strip_prefix('/'), self.doc()) {
            let q = q.to_lowercase();
            if !q.is_empty() { for (n, l) in d.text.lines().iter().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)).take(300) { add("", l.trim(), &(n + 1).to_string(), Pick::Go(f, n + 1)) } }
        } else {
            let starts = |s: &str| q.first().is_none_or(|w| s.to_lowercase().starts_with(w));
            for (i, o) in p.cfg.objects.iter().enumerate().filter(|(_, o)| fits(&format!("{} {} {}", o.kind.ru(), tr(o.kind.ru()), o.name))) { add(project::icon(o.kind), &o.name, tr(o.kind.ru()), Pick::Object(i)) }
            for (i, f) in p.files.iter().enumerate().filter(|(_, f)| fits(&f.found_by())) {
                if f.object.is_none() || !q.is_empty() && f.path.exists() { add(icons::BRACES, &f.shown(), if f.object.is_none() { t!("общий модуль") } else { t!("модуль") }, Pick::Go(i, 0)) }
            }
            if !q.is_empty() {
                for (i, m) in self.methods.iter().enumerate() { for m in m.iter().filter(|m| fits(&format!("{} {}", p.files[i].title, m.name))).take(50) { add(icons::BRACES, &m.name, short(&p.files[i].title), Pick::Go(i, m.line)) } }
                commands(&mut add);
            }
            rows.sort_by_cached_key(|r| (!starts(&r.label), r.label.chars().count()));
        }
        rows.truncate(if t.starts_with(['/', '@', '>']) { 300 } else { 60 });
        self.palette.at = self.palette.at.min(rows.len().saturating_sub(1));
        self.palette.rows = rows;
    }
    pub fn choose(&mut self, i: usize) {
        self.palette.open = false;
        self.focus = Some("code");
        match self.palette.rows.get(i).map(|c| c.pick) { Some(Pick::Go(f, l)) => self.go(f, l, 1), Some(Pick::Object(o)) => self.go_object(o), Some(Pick::Do(c)) => self.command(c), None => {} }
    }
    pub fn search(&mut self) { let q = self.query.clone(); self.look_for(q, None) }
    /// `usages`: places of a name, maybe of a method of a common module.
    fn look_for(&mut self, what: String, usages: Option<Option<usize>>) {
        let Some(p) = self.project.clone() else { return };
        self.asked += 1;
        let (of, tx, open, wake) = (self.asked, self.news.0.clone(), self.texts(), self.wake());
        std::thread::spawn(move || {
            let text = |f: usize| open.get(&f).cloned().unwrap_or_else(|| Disk::read(&p.files[f].path).map(|t| t.text).unwrap_or_default());
            let _ = tx.send(News::Found { of, hits: match usages { Some(m) => p.usages(&what, m, &text), None => p.search(&what, &text) }, usages: usages.is_some() });
            wake();
        });
    }
    /// The word under the caret and what stands before its dot.
    fn word(&self) -> (String, Option<String>) { self.doc().map_or_else(Default::default, |(_, d)| { let (l, c) = d.text.place(); bsl::word_at(&d.text.lines()[l - 1], c) }) }
    fn common(&self, name: &str) -> Option<usize> { let p = self.project.as_ref()?; let low = name.to_lowercase(); p.files.iter().position(|f| f.object.is_none() && f.title.to_lowercase() == low) }
    fn definition(&mut self) {
        let (w, owner) = self.word();
        let f = match &owner { Some(o) => self.common(o), None => self.doc().map(|d| d.0) };
        let low = w.to_lowercase();
        if let Some((f, l)) = f.and_then(|f| Some((f, self.methods[f].iter().find(|m| m.name.to_lowercase() == low)?.line))) { return self.go(f, l, 1) }
        // `Справочники.Товары`: the page of the object
        if let (Some(o), Some(p)) = (&owner, &self.project) {
            let o = o.to_lowercase();
            if let Some(i) = registr::meta::Kind::ALL.iter().find(|k| k.plural() == o || k.ru().to_lowercase() == o).and_then(|k| p.cfg.find(*k, &low)) { return self.go_object(i) }
        }
        if let Some(f) = owner.is_none().then(|| self.common(&w)).flatten() { return self.go(f, 0, 0) }
        self.status = if w.is_empty() { t!("Поставьте курсор на имя метода").into() } else { t!("Определение «{w}» не найдено", w) };
    }
    fn find_usages(&mut self) {
        let (w, owner) = self.word();
        if w.is_empty() { self.status = t!("Поставьте курсор на имя").into(); return }
        let here = self.doc().map(|d| d.0).filter(|_| owner.is_none());
        // an exported method of a common module is called through its name
        let own = here.filter(|f| self.project.as_ref().is_some_and(|p| p.files[*f].object.is_none()) && self.methods[*f].iter().any(|m| m.name.to_lowercase() == w.to_lowercase()));
        let module = owner.and_then(|o| self.common(&o)).or(own);
        self.usages_of = w.clone();
        self.look_for(w, Some(module));
    }

    // ---- completion ----

    /// `asked`: by the key, not while typing.
    fn offer(&mut self, asked: bool) {
        self.complete.rows.clear();
        let Some((_, d)) = self.doc() else { return };
        let (l, b) = d.text.caret;
        let left = &d.text.lines()[l][..b];
        let mut spans = vec![];
        bsl::highlight(left, 0, &mut spans);
        let quiet = spans.last().is_some_and(|s| s.1 == left.len() && matches!(s.2, bsl::COM | bsl::STR | bsl::NUM));
        let prefix = &left[left.trim_end_matches(bsl::is_word).len()..];
        let before = left[..left.len() - prefix.len()].trim_end();
        if quiet || !(asked || before.ends_with('.') || prefix.chars().count() >= 2) { return }
        let low = prefix.to_lowercase();
        let mut seen = HashSet::new();
        let rows = self.candidates(before).into_iter().filter(|(name, _)| { let n = name.to_lowercase(); n.starts_with(&low) && n != low && seen.insert(n) }).take(50).collect();
        self.complete = Complete { rows, at: 0, back: prefix.chars().count() };
    }
    /// Names that fit after `before`, the likely ones first.
    fn candidates(&self, before: &str) -> Vec<(String, String)> {
        let (Some(p), Some((file, d))) = (&self.project, self.doc()) else { return vec![] };
        let own = |s: &[&str], n: &str| s.iter().map(|x| (x.to_string(), n.to_string())).collect::<Vec<_>>();
        let object = p.files[file].object.map(|o| &p.cfg.objects[o]);
        let long = |w: &&str| w.chars().count() > 2 && !w.starts_with(|c: char| c.is_ascii_digit());
        use registr::meta::Kind;
        if let Some(b) = before.strip_suffix('.') {
            let (owner, up) = bsl::word_at(b, b.chars().count() + 1);
            if let Some(f) = up.is_none().then(|| self.common(&owner)).flatten() { return self.methods[f].iter().filter(|m| m.export).map(|m| (m.name.clone(), if m.func { t!("функция") } else { t!("процедура") }.into())).collect() }
            let kind = |w: &str| { let w = w.to_lowercase(); Kind::ALL.into_iter().find(|k| k.plural() == w || k.ru().to_lowercase() == w) };
            if let Some(k) = kind(&owner) { return p.cfg.objects.iter().filter(|o| o.kind == k).map(|o| (o.name.clone(), k.ru().into())).collect() }
            if let Some(o) = up.and_then(|u| kind(&u)).and_then(|k| p.cfg.find(k, &owner.to_lowercase())).map(|i| &p.cfg.objects[i]) {
                let mut v: Vec<(String, String)> = o.values.iter().map(|v| (v.0.clone(), if o.kind == Kind::Enum { t!("значение") } else { t!("предопределённый") }.into())).collect();
                v.extend(own(manager_methods(o), t!("метод")));
                return v;
            }
            if let (Some(o), "движения") = (object, owner.to_lowercase().as_str()) { return o.registers.iter().map(|r| (p.cfg.objects[*r].name.clone(), t!("регистр").into())).collect() }
            // what this module already uses after a dot, by the alphabet
            let after: BTreeSet<&str> = d.text.lines().iter().flat_map(|l| l.split('.').skip(1)).map(|s| &s[..s.find(|c| !bsl::is_word(c)).unwrap_or(s.len())]).filter(long).collect();
            return after.into_iter().map(|s| (s.to_string(), String::new())).collect();
        }
        if before.to_lowercase().ends_with("новый") { return own(bsl::TYPES, t!("тип")) }
        let mut v: Vec<(String, String)> = self.methods[file].iter().map(|m| (m.name.clone(), t!("метод модуля").into())).collect();
        if let Some(o) = object.filter(|o| !o.kind.register()) { v.extend(o.fields.iter().map(|f| (f.name.clone(), t!("реквизит").into())).chain(o.tabs.iter().map(|t| (t.name.clone(), t!("табличная часть").into())))) }
        v.extend(own(bsl::KEYWORDS, ""));
        v.extend(own(bsl::FUNCTIONS, t!("функция")));
        v.extend(p.files.iter().filter(|f| f.object.is_none()).map(|f| (f.title.clone(), t!("общий модуль").into())));
        v.extend(own(&["Справочники", "Документы", "Перечисления", "РегистрыНакопления", "РегистрыСведений", "Константы", "ПланыВидовХарактеристик", "ПланыОбмена", "БизнесПроцессы", "Задачи", "Отчеты", "Обработки", "ЖурналыДокументов", "ПараметрыСеанса"], t!("коллекция")));
        let words: BTreeSet<&str> = d.text.lines().iter().flat_map(|l| l.split(|c| !bsl::is_word(c))).filter(long).collect();
        v.extend(words.into_iter().map(|w| (w.to_string(), String::new())));
        v
    }
    pub fn complete_key(&mut self, k: Key) {
        let n = self.complete.rows.len().max(1);
        match k {
            Key::ArrowUp => self.complete.at = (self.complete.at + n - 1) % n,
            Key::ArrowDown => self.complete.at = (self.complete.at + 1) % n,
            Key::Escape => self.complete.rows.clear(),
            _ => self.take_completion(self.complete.at),
        }
    }
    pub fn take_completion(&mut self, i: usize) {
        let back = self.complete.back;
        let Some((t, _)) = self.complete.rows.get(i).cloned() else { return };
        if let Some(d) = self.doc_mut() { d.text.complete(back, &t) }
        self.edited();
        self.complete.rows.clear();
        self.focus = Some("code");
    }

    // ---- run and debug ----

    pub fn point(&mut self, l: usize) {
        let (Some(name), Some(p), Some((f, d))) = (self.name(), self.project.clone(), self.doc()) else { return };
        let set = self.points.get(&name).is_some_and(|s| s.contains(&l));
        let near = if set { None } else {
            match registr::parser::parse_module("", &d.text.text(), &p.context(f)) { Ok(m) => registr::parser::stop_lines(&m).range(l as u32..).next().map(|x| *x as usize), Err(_) => Some(l) }
        };
        let points = self.points.entry(name).or_default();
        match near { _ if set => { points.remove(&l); } Some(l) => { points.insert(l); } None => self.status = t!("Ниже этой строки нет операторов").into() }
        self.send_points();
    }
    fn places(&self) -> Vec<(String, u32)> { self.points.iter().flat_map(|(m, l)| l.iter().map(|l| (m.clone(), *l as u32))).collect() }
    fn send_points(&self) { if let Some(s) = &self.session { s.link.points(self.places()) } }
    fn run_or_go(&mut self) {
        if self.stopped() { self.step(Go::Run) } else if self.session.is_none() { self.look_at_base() }
    }
    /// The program for F5: this one in the other mode, unless another is given.
    fn program(&self) -> Result<Command, String> {
        Ok(match &self.run { Some(r) => Command::new(r), None => { let mut c = Command::new(std::env::current_exe().map_err(|x| x.to_string())?); c.arg("--enterprise"); c } })
    }
    /// Before the start: what a changed configuration does to the data.
    fn look_at_base(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !self.save_all() { self.status = t!("Не запущено. {status}", status = self.status); return }
        // the question about old names goes first
        if self.renamed.is_some() || self.object.is_some() { self.starts = true; return }
        self.status = t!("Сверяю базу с конфигурацией…").into();
        let (base, xml, tx, wake) = (self.base.trim().to_string(), p.source.xml.clone(), self.news.0.clone(), self.wake());
        std::thread::spawn(move || {
            let far = base.contains("://");
            let look = || -> Result<Vec<registr::shape::Change>, String> {
                if !far && !Path::new(&base).exists() { return Ok(vec![]) }
                let cfg = registr::meta::load(&xml)?;
                let c = if far { registr::db::Db::open(&base)? } else { registr::db::Db::look(&base)? };
                let p = registr::shape::plan(&c, &cfg)?;
                registr::shape::changes(&c, &cfg, &p)
            };
            // what is wrong with the base the program itself will say
            let _ = tx.send(News::Base(look().unwrap_or_default(), if far { None } else { std::fs::metadata(&base).ok().map(|m| m.len()) }));
            wake();
        });
    }
    fn launch(&mut self) -> Result<(), String> {
        let Some(p) = self.project.clone() else { return Ok(()) };
        if !self.save_all() { return Err(t!("Не запущено. {status}", status = self.status)) }
        let mut c = self.program()?;
        let link = Debugger::listen(self.places(), self.wake())?;
        let exe = c.get_program().to_string_lossy().into_owned();
        c.arg(&p.source.xml);
        // the password of an address must not be seen in the list of processes
        if self.base.contains("://") { c.env(BASE, &self.base); } else { c.arg(&self.base); }
        let mut child = c.env(VAR, link.address()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|x| format!("{exe}: {x}"))?;
        let id = child.id();
        let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [child.stdout.take().map(|x| Box::new(x) as _), child.stderr.take().map(|x| Box::new(x) as _)];
        for r in pipes.into_iter().flatten() {
            let (tx, wake) = (self.news.0.clone(), self.wake());
            std::thread::spawn(move || { for l in std::io::BufReader::new(r).lines().map_while(Result::ok) { if tx.send(News::Line(l)).is_err() { break } wake() } let _ = tx.send(News::Ended(id)); wake(); });
        }
        self.output.clear();
        self.print(t!("Запущено: {exe} {file}", exe, file = p.source.xml.display()));
        self.session = Some(Session { link, child, levels: vec![], level: 0, asked: HashSet::new() });
        self.status = t!("Программа работает").into();
        Ok(())
    }
    /// A program that fails before it connects says nothing on the link: its end is seen by its output.
    fn ended(&mut self, id: u32) {
        let Some(s) = self.session.as_mut().filter(|s| s.child.id() == id) else { return };
        if matches!(s.child.try_wait(), Ok(None)) {
            let (tx, wake) = (self.news.0.clone(), self.wake());
            std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(200)); let _ = tx.send(News::Ended(id)); wake() });
            return;
        }
        while let Some(e) = self.session.as_ref().and_then(|s| s.link.events.try_recv().ok()) { self.event(e) }
        self.event(Event::Closed);
    }
    fn step(&mut self, g: Go) {
        let Some(s) = self.session.as_mut().filter(|s| !s.levels.is_empty()) else { return };
        s.link.go(g);
        s.levels.clear();
        self.vars.clear();
        self.status = t!("Программа работает").into();
    }
    fn event(&mut self, e: Event) {
        let Some(s) = &mut self.session else { return };
        match e {
            Event::Stopped(l) => { s.levels = l; self.bottom = Some(Bottom::Debug); self.level(0); }
            Event::Vars(l, v) if l == s.level => self.vars = v,
            Event::Vars(..) => {}
            Event::Value(n, r) => { s.asked.remove(&n); self.print(r.unwrap_or_else(|x| t!("Ошибка: {x}", x))) }
            Event::Message(t) => self.print(t),
            Event::Closed => {
                let code = s.child.wait().ok().and_then(|c| c.code());
                self.session = None;
                self.vars.clear();
                // a program that failed says why in its output
                self.bottom = match (self.bottom, code) { (_, Some(c)) if c != 0 => Some(Bottom::Output), (Some(Bottom::Debug), _) => None, (b, _) => b };
                self.status = match code { Some(0) => t!("Программа завершена").into(), Some(c) => t!("Программа завершена с кодом {c}", c), None => t!("Программа остановлена").into() };
            }
        }
    }
    /// Shows a level of the call stack.
    pub fn level(&mut self, i: usize) {
        let Some(s) = &mut self.session else { return };
        let Some(l) = s.levels.get(i).cloned() else { return };
        s.level = i;
        s.link.vars(i);
        self.status = t!("Остановлено: {method}, строка {line}", method = l.method, line = l.line);
        if let Some(f) = self.project.as_ref().and_then(|p| p.file(&l.module)) { self.go(f, l.line as usize, 1) }
    }
    /// The line of the current module where the program stands, or 0.
    pub fn stop_line(&self) -> usize {
        let here = self.name();
        self.session.as_ref().and_then(|s| s.levels.get(s.level)).filter(|l| Some(&l.module) == here.as_ref()).map_or(0, |l| l.line as usize)
    }
    pub fn evaluate(&mut self) {
        let t = std::mem::take(&mut self.eval).trim().to_string();
        if t.is_empty() { return }
        self.focus = Some("eval");
        self.print(format!("› {t}"));
        match &mut self.session { Some(s) if !s.levels.is_empty() => { let n = s.link.eval(s.level, &t); s.asked.insert(n); } _ => self.print(t!("Выражение считается, когда программа стоит на точке останова").into()) }
    }
    fn print(&mut self, l: String) {
        self.output.extend(l.split('\n').map(String::from));
        if self.output.len() > 5000 { self.output.drain(..1000); }
    }
}
fn manager_methods(o: &registr::meta::MetaObj) -> &'static [&'static str] {
    use registr::meta::Kind::*;
    match o.kind {
        Catalog | Chart => &["СоздатьЭлемент", "СоздатьГруппу", "НайтиПоКоду", "НайтиПоНаименованию", "НайтиПоРеквизиту", "ПустаяСсылка", "Выбрать"],
        Document => &["СоздатьДокумент", "НайтиПоНомеру", "НайтиПоРеквизиту", "ПустаяСсылка", "Выбрать"],
        Enum => &["ПустаяСсылка"],
        Accum | Ledger | Recalc => &["СоздатьНаборЗаписей"],
        Calc => &["СоздатьНаборЗаписей", "ПолучитьБазу", "ПолучитьДанныеГрафика"],
        Accounts => &["СоздатьСчет", "НайтиПоКоду", "НайтиПоНаименованию", "ПустаяСсылка", "Выбрать"],
        CalcTypes => &["СоздатьВидРасчета", "НайтиПоКоду", "НайтиПоНаименованию", "ПустаяСсылка", "Выбрать"],
        Sequence => &["ПолучитьГраницу", "УстановитьГраницу", "Проверить", "Восстановить"],
        Info => &["СоздатьМенеджерЗаписи", "СоздатьНаборЗаписей", "Получить", "ПолучитьПоследнее", "СрезПоследних", "СрезПервых"],
        Constant => &["Получить", "Установить", "СоздатьМенеджерЗначения"],
        Exchange => &["СоздатьУзел", "ЭтотУзел", "НайтиПоКоду", "ПустаяСсылка", "Выбрать"],
        Process => &["СоздатьБизнесПроцесс", "НайтиПоНомеру", "ПустаяСсылка", "Выбрать"],
        Task => &["СоздатьЗадачу", "НайтиПоНомеру", "ПустаяСсылка", "Выбрать"],
        Report | Processor => &["Создать"],
        Journal => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Event as In, RawInput, Rect, pos2, vec2};

    pub struct Stand { pub app: App, ctx: Context, pub dir: PathBuf }
    impl Drop for Stand { fn drop(&mut self) { self.app.end(); let _ = std::fs::remove_dir_all(&self.dir); } }
    fn copy(a: &Path, b: &Path) {
        std::fs::create_dir_all(b).unwrap();
        for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
    }
    fn stand(name: &str) -> Stand { stand_of(name, "../tests/cfg") }
    fn stand_of(name: &str, cfg: &str) -> Stand {
        let dir = std::env::temp_dir().join(format!("registr-studio-{name}-{}", std::process::id()));
        copy(Path::new(cfg), &dir.join("cfg"));
        let ctx = Context::default();
        let mut app = App::new(ctx.clone(), None);
        app.drafts = Drafts::new(dir.join("drafts"));
        app.open(dir.join("cfg").to_str().unwrap(), "");
        let mut s = Stand { app, ctx, dir };
        s.until(|a| a.status.starts_with("Проверено"));
        s
    }
    impl Stand {
        fn frame(&mut self, events: Vec<In>) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() };
            let app = &mut self.app;
            self.ctx.run_ui(input, |ui| crate::view::draw(app, ui)).textures_delta.clear();
        }
        /// The second frame gives the focus that the first one has asked for.
        fn turn(&mut self) { self.frame(vec![]); self.frame(vec![]) }
        #[track_caller]
        fn until(&mut self, f: impl Fn(&App) -> bool) {
            let t = Instant::now();
            loop {
                self.frame(vec![]);
                if f(&self.app) { return }
                assert!(t.elapsed() < Duration::from_secs(20), "не дождались; состояние: {} {:?}", self.app.status, self.app.object.as_ref().map(|o| (&o.bad, o.busy)));
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        fn key(&mut self, m: Modifiers, key: Key) { self.frame(vec![In::ModifiersChanged(m), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }]); self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.turn() }
        fn press(&mut self, k: Key) { self.key(Modifiers::NONE, k) }
        fn write(&mut self, t: &str) { self.frame(vec![In::Text(t.into())]); self.turn() }
        /// Opens by the palette, as a person does.
        fn open(&mut self, what: &str) { self.key(CTRL, Key::P); assert!(self.app.palette.open); self.write(what); self.press(Key::Enter) }
        fn code(&self) -> String { self.app.doc().unwrap().1.text.text() }
        fn line(&self) -> usize { self.app.doc().unwrap().1.text.place().0 }
        fn points(&self) -> Vec<usize> { self.app.points.values().flatten().copied().collect() }
    }

    #[test]
    fn typed_text_comes_back_after_a_fall() {
        let mut s = stand("draft");
        let f = s.app.project.as_ref().unwrap().files.iter().position(|f| f.object.is_none() && f.path.exists()).unwrap();
        s.app.go(f, 1, 1);
        s.app.doc_mut().unwrap().text.insert("// новое\n");
        s.app.edited();
        // before the time comes nothing is written, then it is
        s.turn();
        assert!(!s.dir.join("drafts").exists());
        s.app.drafts.at = Instant::now() - crash::EVERY;
        s.turn();
        assert!(s.dir.join("drafts").exists());
        // the program falls: another one is opened
        let again = |s: &mut Stand| {
            let mut b = App::new(s.ctx.clone(), None);
            b.drafts = Drafts::new(s.dir.join("drafts"));
            b.open(s.dir.join("cfg").to_str().unwrap(), "");
            std::mem::swap(&mut s.app, &mut b);
            b
        };
        let first = again(&mut s);
        assert_eq!(s.app.ask, Ask::No, "the first one still works");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || { let _a = first; panic!("a fall for the test") }));
        assert!(r.is_err());
        drop(again(&mut s));
        assert_eq!(s.app.ask, Ask::Left);
        assert!(s.app.question().unwrap().0.contains("не сохранив текст"));
        s.turn();
        s.press(Key::Enter);
        let d = s.app.doc().unwrap();
        assert!(d.0 == f && d.1.dirty && d.1.text.lines()[0] == "// новое" && d.1.text.place() == (2, 1), "{:?}", d.1.text.place());
        // saved: nothing is left to offer
        assert!(s.app.save_all());
        s.turn();
        assert!(s.app.drafts.left().is_empty());
        assert_eq!(walk(&s.dir.join("drafts")), 0);
    }
    fn walk(d: &Path) -> usize { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { walk(&e.path()) } else { (e.path().extension().is_some_and(|x| x == "txt")) as usize }).sum() }
    #[test]
    fn opens_edits_checks_and_saves() {
        let mut s = stand("edit");
        s.open("продажа объект");
        assert!(s.code().contains("Процедура ОбработкаПроведения"), "{}", s.app.status);
        s.key(CTRL, Key::Home);
        s.write("Ес");
        assert_eq!(s.app.complete.rows[0].0, "Если");
        s.press(Key::Enter);
        assert!(s.code().starts_with("Если"), "{}", &s.code()[..40]);
        s.until(|a| a.problems.iter().flatten().any(|p| !p.warn));
        s.key(CTRL, Key::W);
        assert!(s.app.question().unwrap().0.contains("Сохранить изменения"));
        s.press(Key::Escape);
        assert!(s.app.question().is_none() && s.app.pages.len() == 1);
        s.key(CTRL, Key::Z);
        s.key(CTRL, Key::Z);
        assert!(!s.app.doc().unwrap().1.dirty, "the text is as on the disk again: {}", &s.code()[..40]);
        // another program has changed the file
        s.key(CTRL, Key::Home);
        s.write("//1");
        let f = s.dir.join("cfg/Documents/Продажа/Ext/ObjectModule.bsl");
        std::fs::write(&f, "// чужое").unwrap();
        s.key(CTRL, Key::S);
        assert!(s.app.question().unwrap().0.contains("изменён на диске"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "// чужое");
        s.press(Key::Enter);
        assert!(std::fs::read_to_string(&f).unwrap().trim_start_matches('\u{feff}').starts_with("//1"));
    }

    /// The program under the debugger: a sale through the command line, given the way F5 gives it.
    #[cfg(unix)]
    fn program(s: &Stand, method: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let cli = std::env::var("REGISTR_CLI").unwrap_or("../target/release/registr".into());
        let cli = Path::new(&cli).canonicalize().expect("сначала соберите registr: cargo build --release");
        assert!(Command::new(&cli).arg("call").arg(s.dir.join("cfg")).arg(s.dir.join("cfg.db")).arg("Тест.Начать").status().unwrap().success());
        let p = s.dir.join("run.sh");
        std::fs::write(&p, format!("#!/bin/sh\nexec '{}' call \"$1\" \"$2\" {method}\n", cli.display())).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }
    #[test]
    #[cfg(unix)]
    fn runs_stops_shows_and_ends() {
        let mut s = stand("debug");
        s.app.run = Some(program(&s, "Тест.ПродатьДваВТранзакции"));
        s.open("продажа объект");
        // the empty line 9 has no statement: the point goes to the next one
        s.app.point(18);
        s.app.point(9);
        assert_eq!(s.points(), [11, 18]);
        s.app.point(11);
        s.press(Key::F5);
        s.until(|a| a.stopped() && !a.vars.is_empty());
        assert_eq!(s.app.stop_line(), 18);
        let calls: Vec<_> = s.app.session.as_ref().unwrap().levels.iter().map(|l| (l.method.clone(), l.line)).collect();
        assert_eq!(calls, [("ОбработкаПроведения".into(), 18), ("Продать".into(), 37), ("ПродатьДваВТранзакции".into(), 43)]);
        assert!(s.app.vars.iter().any(|v| v.name == "Отказ" && v.text == "Ложь"));
        s.app.eval = "Строка.Количество * 2 + 1".into();
        s.app.evaluate();
        s.until(|a| a.output.last().is_some_and(|l| l == "3"));
        s.press(Key::F10);
        s.until(|a| a.stop_line() == 20);
        // the caller, in another module
        s.app.level(1);
        assert_eq!(s.app.stop_line(), 37);
        assert!(s.code().contains("Процедура Продать("));
        s.press(Key::F5);
        s.until(|a| a.stopped());
        s.press(Key::F5);
        s.until(|a| a.session.is_none());
        assert!(s.app.output.iter().any(|l| l.starts_with("Не хватает: Кольцо")), "{:?}", s.app.output);
        assert!(s.app.status.contains("с кодом 1"), "{}", s.app.status);
        assert_eq!((s.app.bottom, s.app.stop_line()), (Some(Bottom::Output), 0));
    }
    #[test]
    #[cfg(unix)]
    fn a_program_that_does_not_connect_ends_too() {
        let mut s = stand("fail");
        s.app.run = Some("false".into());
        s.press(Key::F5);
        // the start is not at once: the base is looked at first, and there is no session yet
        s.until(|a| a.status.contains("с кодом 1"));
        assert!(s.app.session.is_none());
        s.app.run = Some("/нет/такой".into());
        s.press(Key::F5);
        s.until(|a| a.status.contains("/нет/такой"));
    }
    #[test]
    fn finds_definitions_and_usages_and_moves_points() {
        let mut s = stand("find");
        s.open("Тест Продать");
        let at = s.line();
        assert!(at > 20, "{at}");
        s.app.point(at + 1);
        s.key(CTRL, Key::Home);
        s.press(Key::Enter);
        assert_eq!(s.points(), [at + 2]);
        s.key(CTRL, Key::Z);
        assert_eq!(s.points(), [at + 1]);
        // from a call to the method
        s.key(CTRL, Key::F);
        s.write("Продать(\"Кольцо\", 1000");
        s.press(Key::Enter);
        let (line, text) = (s.line(), s.code());
        let l = text.split('\n').nth(line - 1).unwrap();
        let col = l[..l.find("Продать").unwrap()].chars().count() + 3;
        s.app.doc_mut().unwrap().text.go(line, col);
        s.key(Modifiers::SHIFT, Key::F12);
        s.until(|a| !a.usages.is_empty());
        s.press(Key::F12);
        assert_eq!(s.line(), at);
        s.app.side = Some(Side::Find);
        s.app.query = "Движения".into();
        s.app.search();
        s.until(|a| a.found.len() > 3);
    }
    #[test]
    fn an_object_is_made_changed_renamed_and_deleted() {
        let mut s = stand_of("object", "../examples/savdo");
        let cfg = s.dir.join("cfg");
        s.app.ask_new(Kind::Catalog, None);
        s.turn();
        for c in "ЗаказыЛюдей".chars() { s.write(&c.to_string()) }
        s.press(Key::Enter);
        s.until(|a| a.object.is_none() && a.here() == Some((Kind::Catalog, "ЗаказыЛюдей".into())) && a.status.starts_with("Создано"));
        // the keyboard waits in the row of a new field, one field after another
        s.turn();
        for n in ["Цена", "Товар", "Код"] { s.write(n); s.press(Key::Enter); s.turn() }
        let state = format!("{}, reading: {}, focus: {:?}, changed: {}", s.app.status, s.app.reading, s.ctx.memory(|m| m.focused()), s.app.pages[s.app.cur].dirty());
        assert!(s.app.sheet().unwrap().bad.as_ref().is_some_and(|b| b.1.contains("стандартный")), "{:?}; {state}", s.app.sheet().unwrap().bad);
        s.press(Key::Escape);
        let file = change::file(&cfg, Kind::Catalog, "ЗаказыЛюдей");
        let fields = || change::Draft::open(&file).unwrap().items(&[], "ru").unwrap().into_iter().map(|i| object::part_name(&i.types[0])).collect::<Vec<_>>();
        assert!(fields().is_empty() && s.app.pages[s.app.cur].dirty());
        // what is still in a field goes to the file with Ctrl+S
        s.turn();
        s.app.sheet().unwrap().start.set(true);
        s.turn();
        s.key(CTRL, Key::A);
        s.write("ДатаОтгрузки");
        s.key(CTRL, Key::S);
        s.until(|a| a.status.starts_with("Сохранено"));
        assert_eq!(fields(), ["Число, 15.2", "Товары", "Дата"]);
        s.key(CTRL, Key::Z);
        assert!(s.app.pages[s.app.cur].dirty());
        s.key(CTRL, Key::Y);
        assert!(!s.app.pages[s.app.cur].dirty());
        // a name that is taken stays on the page with the reason
        s.app.done(Out::Rename("Товары".into()));
        assert!(s.app.object.is_none() && s.app.sheet().unwrap().bad.as_ref().unwrap().1.contains("уже есть"));
        s.app.done(Out::Rename("Заявки".into()));
        s.until(|a| a.object.as_ref().is_some_and(|o| o.uses.is_some()));
        s.press(Key::Enter);
        s.until(|a| a.object.is_none() && a.here() == Some((Kind::Catalog, "Заявки".into())) && a.status.contains("теперь"));
        assert!(!file.exists() && s.app.pages.len() == 1);
        // what documents need cannot go
        s.app.ask_uses(Kind::Catalog, "Товары".into(), true);
        s.until(|a| a.object.as_ref().is_some_and(|o| o.uses.as_ref().is_some_and(|u| !u.is_empty())));
        assert!(s.app.object.as_ref().unwrap().uses.as_ref().unwrap().iter().any(|u| matches!(u.what, Some(What::Object(_)))));
        s.press(Key::Escape);
        assert!(s.app.object.is_none());
        s.app.ask_uses(Kind::Catalog, "Заявки".into(), true);
        s.until(|a| a.object.as_ref().is_some_and(|o| o.uses.is_some()));
        s.app.answer_object(object::Answer::Do);
        s.until(|a| a.object.is_none() && a.status.starts_with("Удалено"));
        assert!(s.app.pages.is_empty() && !change::file(&cfg, Kind::Catalog, "Заявки").exists());
        assert_eq!(std::fs::read_to_string(cfg.join("Configuration.xml")).unwrap(), std::fs::read_to_string("../examples/savdo/Configuration.xml").unwrap());
    }
    #[test]
    fn an_old_check_does_not_take_the_message() {
        let mut s = stand_of("message", "../examples/savdo");
        let a = &mut s.app;
        a.said = "Сохранено: Товары".into();
        a.reread(None);
        let (methods, problems) = (a.methods.clone(), a.problems.clone());
        a.news.0.send(News::Index { of: a.indexed, methods, problems, ms: 0 }).unwrap();
        a.receive();
        assert!(!a.status.starts_with("Сохранено"), "{}", a.status);
        s.until(|a| a.status.starts_with("Сохранено"));
    }
    #[test]
    fn the_old_name_of_a_field_is_replaced_where_it_is_used() {
        let mut s = stand_of("names", "../examples/savdo");
        let cfg = s.dir.join("cfg");
        let p = s.app.project.clone().unwrap();
        // a module on the screen follows the disk
        let m = p.file("Документ.Реализация.ObjectModule").unwrap();
        s.app.go(m, 3, 0);
        s.app.go_object(p.cfg.find(Kind::Document, "реализация").unwrap());
        let rename = |s: &mut Stand, a: &'static str, b: &'static str| { s.app.sheet().unwrap().edit("x".into(), b.into(), Box::new(move |d| d.set(&[("TabularSection", "Товары"), ("Attribute", a)], "Name", b))); s.turn(); s.key(CTRL, Key::S) };
        rename(&mut s, "Количество", "Штук");
        s.until(|a| a.object.is_some());
        let Some(object::Ask { form: Asked::Names { places, .. }, .. }) = &s.app.object else { panic!() };
        assert!(places.iter().any(|x| x.on && x.label.contains(" · Реализация: форма ФормаДокумента")) && places.iter().any(|x| !x.on) && places.iter().all(|x| x.on == x.place.sure));
        s.turn();
        s.press(Key::Enter);
        s.until(|a| a.object.is_none() && a.status.starts_with("Заменено мест"));
        assert!(std::fs::read_to_string(cfg.join("Documents/Реализация/Forms/ФормаДокумента/Ext/Form.xml")).unwrap().contains("Объект.Товары.Штук<"));
        let Some(Page::Module(_, d)) = s.app.pages.first() else { panic!() };
        assert!(d.text.text().contains("СУММА(Т.Штук) КАК Количество") && !d.dirty);
        assert!(!s.app.problems.iter().flatten().any(|x| x.text.contains("Штук")), "{:?}", s.app.problems);
        // left as it is
        rename(&mut s, "Штук", "Сколько");
        s.until(|a| a.object.is_some());
        s.turn();
        s.press(Key::Escape);
        s.until(|a| a.object.is_none() && !a.reading && !a.checking && a.status.starts_with("Старое имя осталось"));
        // nobody uses it: nothing to ask
        s.app.go_object(s.app.project.as_ref().unwrap().cfg.find(Kind::Catalog, "контрагенты").unwrap());
        s.app.sheet().unwrap().edit("x".into(), "Дом".into(), Box::new(|d| d.set(&[("Attribute", "Адрес")], "Name", "Дом")));
        s.key(CTRL, Key::S);
        s.until(|a| a.renamed.is_none() && a.status.starts_with("Сохранено"));
        assert!(s.app.object.is_none());
    }
    /// Every place of the window is drawn in both themes; `SHOTS` is for looking, see `tests/shots.sh`.
    #[test]
    fn draws_everything() {
        let mut s = stand("draw");
        let n = s.app.project.as_ref().unwrap().cfg.objects.len();
        for dark in [true, false] {
            s.app.dark = dark;
            for o in 0..n { s.app.go_object(o); s.turn() }
            for side in [None, Some(Side::Tree), Some(Side::Find), Some(Side::Git)] { for b in [None, Some(Bottom::Problems), Some(Bottom::Output), Some(Bottom::Debug), Some(Bottom::Usages)] { (s.app.side, s.app.bottom) = (side, b); s.turn() } }
            for t in ["", ">", ":5", "@", "/если", "нет такого"] { s.app.show_palette(t.into()); s.turn(); s.press(Key::Escape); assert!(!s.app.palette.open) }
        }
        let _ = egui::Id::NULL;
    }
}
