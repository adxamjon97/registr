//! State of the studio: open pages, search, checks, a program under the debugger. Nothing here draws.
use registr::tr::tr;
use crate::crash::{self, Draft, Drafts};
use crate::bsl::{self, Exports, Method, Problem};
use crate::git;
use crate::icons;
use crate::object::{self, Form as Asked, Out, Sheet, Use};
use crate::scheme::{self, Scheme};
use crate::form_edit::{self, FormEdit};
use crate::project::{self, Hit, LIMIT, Node, Project, Text as Disk, What};
use crate::places::Way;
use crate::stops::{Marking, Marks};
use crate::text::{Do, Text};
use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers, PointerButton};
use registr::{change, names};
use registr::meta::Kind;
use registr::source::{Form, Source};
use registr::debug::{Event, Go, Level, Studio as Debugger, VAR};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub struct Doc { pub text: Text, /** Rows on the screen, for the map. */ pub rows: crate::code_map::Seen, disk: Disk, /** The file is shown in another language. */ pub seen: Option<Box<crate::tongues::Seen>>, pub dirty: bool, lines: usize, /** The edit that was checked last. */ checked: u64, /** How hard its methods are to follow. */ pub burdens: Vec<registr::burden::Burden>, /** The method whose reasons are shown. */ pub explained: Option<String>, pub touched: Instant }
impl Doc {
    pub fn plain(disk: Disk) -> Doc { Doc { text: Text::new(&disk.text), lines: disk.text.matches('\n').count(), disk, rows: Default::default(), seen: None, dirty: false, checked: 0, burdens: vec![], explained: None, touched: Instant::now() } }
    pub fn disk(&self) -> &Disk { &self.disk }
    /// Another text in the editor, without a history.
    pub fn show(&mut self, text: &str) { (self.text, self.lines, self.checked, self.dirty) = (Text::new(text), text.matches('\n').count(), 0, false) }
}
pub enum Page { /** What is installed into the editor. */ Plugins(Box<crate::plugins_page::PluginsPage>), /** The editor of a template. */ Layout(Box<crate::layout_edit::LayoutPage>), /** Windows and monitors. */ Windows, /** How things hold together. */ Graph, Module(usize, Box<Doc>), /** `None`: it can only be looked at. */ Object(usize, Option<Box<Sheet>>), /** The map of a business process. */ Scheme(usize, Box<Scheme>), /** The editor of a form, by its module. */ Form(usize, Box<FormEdit>), /** The rights of a role. */ Role(Box<crate::role::RolePage>), /** How fast the code runs. */ Tempo, /** Another configuration beside this one. */ Compare, /** How others reach the base. */ Publish, /** The program of a phone. */ Pocket, /** The table of HTTP services. */ Endpoints, /** The builder of a query, with the module it goes to. */ Query(usize, Box<crate::builder::Builder>) }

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
pub struct Session { link: Debugger, child: Child, pub levels: Vec<Level>, pub level: usize, /** The background job that stands, empty for the program itself. */ pub job: String, asked: HashSet<u64> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Tree, Find, Git }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bottom { Problems, Output, Debug, Usages }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask { No, Close(usize), Quit, Overwrite(usize), /** Texts of a program that fell. */ Left }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Save, SaveAll, CloseTab, Reload, Undo, Redo, Comment, Tidy, Query, Style, FindHere, FindAll, Line, Definition, Usages, Palette, Commands, Complete,
    Helper, HelperSettings, Reference, Hint, Tree, Panel, Outline, Theme, Run, Over, Into, Out, Pause, Stop, Point, When, Until, Faults, Quit,
    Regions, Map, Blanks, Levels, Brackets, Ruler, Burden, Wide, Fold, Unfold, FoldAll, UnfoldAll, Back, Ahead, Author, Authors, Past,
    Measure, OpenMeasured, Numbers,
    Windows, NewWindow, Split, NewLayout, Plugins,
    Graph, Extensions, Compare, Publish, Pocket, Endpoints, Export,
}
type Row = (Cmd, &'static str, &'static str, Option<(Modifiers, Key)>);
const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };
/// On a Mac Alt with an arrow goes by words.
const BACK: (Modifiers, Key) = if cfg!(target_os = "macos") { (CTRL, Key::OpenBracket) } else { (Modifiers::ALT, Key::ArrowLeft) };
const AHEAD: (Modifiers, Key) = if cfg!(target_os = "macos") { (CTRL, Key::CloseBracket) } else { (Modifiers::ALT, Key::ArrowRight) };
/// Commands: the same table serves keys, the menu and the palette. A command with Shift stands before the one without.
pub const COMMANDS: &[Row] = words!(&[
    (Cmd::SaveAll, icons::SAVE, "Сохранить всё", Some((CTRL_SHIFT, Key::S))), (Cmd::Save, icons::SAVE, "Сохранить", Some((CTRL, Key::S))),
    (Cmd::CloseTab, icons::X, "Закрыть вкладку", Some((CTRL, Key::W))), (Cmd::Reload, icons::REFRESH_CW, "Перечитать конфигурацию", None),
    (Cmd::Undo, icons::UNDO_2, "Отменить", None), (Cmd::Redo, icons::REDO_2, "Повторить", None), (Cmd::Comment, icons::MESSAGE_SQUARE_CODE, "Закомментировать строки", None),
    (Cmd::Query, icons::DATABASE, "Конструктор запроса", Some((CTRL_SHIFT, Key::Q))),
    (Cmd::Tidy, icons::SPARKLES, "Оформить по стилю", Some((Modifiers { alt: true, shift: true, ..Modifiers::NONE }, Key::F))), (Cmd::Style, icons::LIGHTBULB, "Замечания по стилю: включить или выключить", None),
    (Cmd::FindAll, icons::TEXT_SEARCH, "Найти в конфигурации", Some((CTRL_SHIFT, Key::F))), (Cmd::FindHere, icons::SEARCH, "Найти в модуле", Some((CTRL, Key::F))), (Cmd::Line, icons::ARROW_RIGHT_TO_LINE, "Перейти к строке", Some((CTRL, Key::G))),
    (Cmd::Usages, icons::TEXT_SEARCH, "Где используется", Some((Modifiers::SHIFT, Key::F12))), (Cmd::Definition, icons::CROSSHAIR, "Перейти к определению", Some((Modifiers::NONE, Key::F12))),
    (Cmd::Commands, icons::TERMINAL, "Все команды", Some((CTRL_SHIFT, Key::P))), (Cmd::Palette, icons::SEARCH, "Найти объект, метод или команду", Some((CTRL, Key::P))), (Cmd::Hint, icons::BRACES, "Параметры вызова", Some((CTRL_SHIFT, Key::Space))), (Cmd::Complete, icons::TEXT_SEARCH, "Подсказать имя", Some((CTRL, Key::Space))),
    (Cmd::Reference, icons::BOOK_OPEN, "Справочник языка", Some((Modifiers::NONE, Key::F1))),
    (Cmd::Outline, icons::LIST_TREE, "Методы модуля", Some((CTRL_SHIFT, Key::O))), (Cmd::Tree, icons::FILES, "Конфигурация", Some((CTRL, Key::B))), (Cmd::Panel, icons::TRIANGLE_ALERT, "Нижняя панель", Some((CTRL, Key::J))), (Cmd::Theme, icons::SUN_MOON, "Светлая или тёмная тема", None),
    (Cmd::Stop, icons::SQUARE, "Остановить", Some((Modifiers::SHIFT, Key::F5))), (Cmd::Run, icons::PLAY, "Запустить или продолжить", Some((Modifiers::NONE, Key::F5))), (Cmd::When, icons::FUNNEL, "Условие точки останова", Some((Modifiers::SHIFT, Key::F9))), (Cmd::Point, icons::CROSSHAIR, "Точка останова", Some((Modifiers::NONE, Key::F9))),
    (Cmd::Until, icons::ARROW_RIGHT_TO_LINE, "Выполнить до курсора", Some((CTRL, Key::F10))), (Cmd::Faults, icons::CIRCLE_ALERT, "Останавливаться при ошибке", Some((CTRL_SHIFT, Key::E))),
    (Cmd::Over, icons::REDO_DOT, "Шаг через", Some((Modifiers::NONE, Key::F10))), (Cmd::Out, icons::ARROW_UP_FROM_DOT, "Выйти из метода", Some((Modifiers::SHIFT, Key::F11))), (Cmd::Into, icons::ARROW_DOWN_TO_DOT, "Шаг внутрь", Some((Modifiers::NONE, Key::F11))), (Cmd::Pause, icons::PAUSE, "Пауза", None),
    (Cmd::Helper, icons::SPARKLES, "Помощник", Some((CTRL, Key::I))), (Cmd::HelperSettings, icons::SETTINGS, "Настройки помощника", None),
    (Cmd::Regions, icons::HASH, "Разложить методы по областям", None), (Cmd::Map, icons::MAP, "Карта кода", None),
    (Cmd::Blanks, icons::EYE, "Пробелы и табуляции", None), (Cmd::Levels, icons::LAYERS, "Цвета уровней отступа", None), (Cmd::Brackets, icons::BRACES, "Цвета парных скобок", None), (Cmd::Ruler, icons::RULER, "Граница строки", None), (Cmd::Burden, icons::GAUGE, "Сложность методов", None), (Cmd::Wide, icons::RULER, "Граница строки: на каком знаке…", None),
    (Cmd::Fold, icons::CHEVRON_RIGHT, "Свернуть блок", Some((CTRL_SHIFT, Key::OpenBracket))), (Cmd::Unfold, icons::CHEVRON_DOWN, "Развернуть блок", Some((CTRL_SHIFT, Key::CloseBracket))), (Cmd::FoldAll, icons::CHEVRON_RIGHT, "Свернуть все блоки", None), (Cmd::UnfoldAll, icons::CHEVRON_DOWN, "Развернуть все блоки", None),
    (Cmd::Back, icons::ARROW_LEFT, "Назад по коду", Some(BACK)), (Cmd::Ahead, icons::CHEVRON_RIGHT, "Вперёд по коду", Some(AHEAD)),
    (Cmd::Author, icons::USER, "Автор текущей строки", None), (Cmd::Authors, icons::USERS, "Авторы всех строк", Some((CTRL_SHIFT, Key::A))), (Cmd::Past, icons::GIT_COMMIT_HORIZONTAL, "История строки", Some((CTRL_SHIFT, Key::H))),
    (Cmd::Measure, icons::GAUGE, "Замер производительности: начать или закончить", None), (Cmd::OpenMeasured, icons::FOLDER_OPEN, "Открыть замер из файла…", None), (Cmd::Numbers, icons::GAUGE, "Числа замера у строк", None),
    (Cmd::Graph, icons::WAYPOINTS, "Граф", None), (Cmd::Windows, icons::MONITOR, "Окна", None), (Cmd::Plugins, icons::BLOCKS, "Плагины", None), (Cmd::NewLayout, icons::LAYOUT_TEMPLATE, "Новый общий макет", None),
    (Cmd::NewWindow, icons::APP_WINDOW, "В новое окно", Some((CTRL_SHIFT, Key::N))), (Cmd::Split, icons::COLUMNS_2, "Разделить пополам", Some((CTRL, Key::Backslash))),
    (Cmd::Extensions, icons::PUZZLE, "Расширения", None),
    (Cmd::Compare, icons::GIT_COMPARE, "Сравнение и объединение", None),
    (Cmd::Publish, icons::GLOBE, "Публикация на веб-сервере", None),
    (Cmd::Pocket, icons::SMARTPHONE, "Сборка для телефона", None),
    (Cmd::Endpoints, icons::LINK, "HTTP-сервисы", None),
    (Cmd::Export, icons::UPLOAD, "Выгрузка для 1С", None),
    (Cmd::Quit, icons::LOG_OUT, "Выход", None),
]);
pub fn row(c: Cmd) -> &'static Row { COMMANDS.iter().find(|x| x.0 == c).unwrap_or(&COMMANDS[0]) }
pub fn keys(r: &Row) -> String {
    let mac = cfg!(target_os = "macos");
    match r.0 { Cmd::FoldAll => return if mac { "⌘K ⌘0" } else { "Ctrl+K Ctrl+0" }.into(), Cmd::UnfoldAll => return if mac { "⌘K ⌘J" } else { "Ctrl+K Ctrl+J" }.into(), _ => {} }
    // a bracket is shown as its sign, not as the name of the key
    r.3.map_or(String::new(), |(m, k)| KeyboardShortcut::new(m, k).format(&eframe::egui::ModifierNames::NAMES, mac)).replace("OpenBracket", "[").replace("CloseBracket", "]")
}

/// What a row of the palette does.
#[derive(Clone, Copy, Debug)]
pub enum Pick { Go(usize, usize), Object(usize), Role(usize), Layout(usize), Do(Cmd), Wide(usize), Plugin(usize) }
pub struct Choice { pub icon: &'static str, pub label: String, pub note: String, pub pick: Pick }
#[derive(Default)]
pub struct Palette { pub open: bool, pub text: String, pub at: usize, pub rows: Vec<Choice> }
#[derive(Default)]
pub struct Complete { pub rows: Vec<(String, String)>, pub at: usize, back: usize }

pub struct App {
    pub ctx: Context, /** The window of extensions of the base. */ pub extends: exts::Exts, /** Questions about the language of code. */ pub tongue_ask: crate::tongue_ask::TongueAsk, /** The page of the comparison. */ pub compare: Option<crate::compare::Panel>, /** The page «Публикация»; its server lives as long as it. */ pub publication: Option<crate::publication::Panel>, /** The page «Сборка для телефона»; its server lives as long as it. */ pub pocket: Option<crate::pocket::Panel>, /** The table of HTTP services. */ pub endpoints: Option<crate::endpoints::Panel>,
    pub dark: bool, /** Nothing is told of the style of code. */ pub unstyled: bool, /** What the editor of code shows. */ pub sight: crate::sight::Sight, /** Ctrl+K was pressed: one more key makes a command. */ chord: bool, places: crate::places::Places, /** The language that was chosen for the window. */ pub lang: &'static str,
    run: Option<PathBuf>,
    pub cfg_path: String, pub base: String, pub failure: String,
    pub project: Option<Arc<Project>>,
    pub tree: Vec<Node>, unfolded: HashSet<String>,
    pub pages: Vec<Page>, pub cur: usize,
    pub methods: Vec<Vec<Method>>, pub problems: Vec<Vec<Problem>>, exports: Exports,
    pub points: BTreeMap<String, Marks>, /** The small window of a point. */ pub marking: Option<Marking>, /** Stop where an error arises. */ pub faults: bool, /** Only errors with this text. */ pub fault_text: String, /** Why the program stands when it is not a point. */ pub fault: Option<String>, /** A point for one time. */ until: Option<(String, usize)>,
    pub query: String, pub found: Vec<Hit>, pub usages: Vec<Hit>, pub usages_of: String,
    /// Number of the last question to a thread: older answers are thrown away.
    asked: usize, indexed: usize,
    pub side: Option<Side>, pub bottom: Option<Bottom>,
    pub palette: Palette, pub complete: Complete, pub ask: Ask,
    pub git: Option<git::State>, pub message: String,
    pub session: Option<Session>, pub vars: crate::vars::Vars, pub output: Vec<String>, pub eval: String,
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
    /** A template that is asked for. */ pub new_layout: Option<layouts::NewLayout>, pub plugins: plugins::Plugins, /** The lower list holds remarks of a plugin, not places of a name. */ pub are_remarks: bool, /** The program ends to begin anew: its user and what was open. */ anew: Option<Vec<String>>, /** The lists over the open module: whose events and which. */ pub handlers: handlers::Handlers, /** Windows of their own and two halves. */ pub windows: windows::Windows, /** The program starts anew when a module is saved. */ pub fresh: bool, /** Extensions beside the configuration. */ pub sides: sides::Sides, /** The page «Граф». */ pub graph: crate::graph_view::Panel,
    pub helper: crate::helper::Panel, /** Its settings, while they are seen. */ pub setting: Option<crate::helper::Page>, pub setting_seen: bool,
    /** The module of the last question and its text at that moment. */ asked_of: (String, String), /** The change that was brought into sight. */ shown_change: Option<usize>,
    /** The reference of the language and the hint of a call. */ pub book: book::Book, /** Who changed the lines of modules. */ pub past: past::Past,
    /** How fast the code runs. */ pub tempo: crate::tempo::Tempo, /** Whether the numbers fit the open text: the file, the edit, the measurement, then its part. */ beside: Option<((usize, u64, String), Option<usize>)>, /** When the measured program has closed its output. */ ended_at: Option<Instant>,
}
impl Drop for App { fn drop(&mut self) { if std::thread::panicking() { self.put_aside(); } self.end() } }

/// `Продажа: Модуль объекта` → `Продажа`.
pub fn short(t: &str) -> &str { t.split(':').next().unwrap_or(t) }
/// The address of the base for a started program.
pub const BASE: &str = "REGISTR_BASE";
/// A file beside the configuration; for one that came with the program, in the documents of the person.
pub fn default_base(s: &Source) -> String {
    let name = format!("{}.db", s.path.file_stem().unwrap_or_default().to_string_lossy());
    crate::saving::beside(s.path.parent().unwrap_or(Path::new(""))).join(name).to_string_lossy().into_owned()
}
/// An address of PostgreSQL without its password.
pub fn hide_password(a: &str) -> String {
    match a.split_once("://").and_then(|(s, r)| Some((s, r.rsplit_once('@')?))) { Some((s, (who, at))) => format!("{s}://{}@{at}", who.split(':').next().unwrap_or("")), None => a.into() }
}

impl Page { pub fn dirty(&self) -> bool { match self { Page::Module(_, d) => d.dirty, Page::Object(_, s) => s.as_ref().is_some_and(|s| s.dirty()), Page::Scheme(_, s) => s.dirty(), Page::Form(_, s) => s.dirty(), Page::Layout(page) => page.dirty(), Page::Plugins(page) => page.dirty(), Page::Role(r) => r.dirty(), Page::Tempo | Page::Compare | Page::Publish | Page::Pocket | Page::Endpoints | Page::Graph | Page::Windows => false, Page::Query(_, b) => b.dirty() } } }
impl App {
    pub fn new(ctx: Context, run: Option<PathBuf>) -> App {
        App {
            ctx, tongue_ask: Default::default(), dark: true, unstyled: false, sight: Default::default(), chord: false, places: Default::default(), lang: "", run, cfg_path: String::new(), base: String::new(), failure: String::new(), project: None, tree: vec![], unfolded: HashSet::from(["Документы".to_string()]), pages: vec![], cur: 0,
            methods: vec![], problems: vec![], exports: Exports::new(), points: BTreeMap::new(), marking: None, faults: false, fault_text: String::new(), fault: None, until: None, query: String::new(), found: vec![], usages: vec![], usages_of: String::new(), asked: 0, indexed: 0, side: Some(Side::Tree), bottom: None,
            palette: Palette::default(), complete: Complete::default(), ask: Ask::No, git: None, message: String::new(), session: None, vars: Default::default(), output: vec![], eval: String::new(), status: String::new(), news: channel(), focus: None, reveal: false, leave: false, object: None, later: None, reads: 0, reading: false, checking: false, said: String::new(), moved: None, renamed: None, starts: false, drafts: Drafts::new(crate::bases::drafts()), left: vec![],
            handlers: Default::default(), graph: Default::default(), sides: Default::default(), new_layout: None, plugins: Default::default(), are_remarks: false, anew: None, windows: Default::default(), fresh: true,
            helper: crate::helper::Panel::new(crate::helper::About::Code, "configurator".into()), setting: None, setting_seen: false, asked_of: Default::default(), shown_change: None, book: Default::default(), past: Default::default(), tempo: Default::default(), beside: None, ended_at: None, extends: Default::default(), compare: None, publication: None, pocket: None, endpoints: None,
        }
    }
    pub fn open(&mut self, cfg: &str, base: &str) { self.forget_checks(); (self.cfg_path, self.base) = (cfg.into(), base.into()); self.load() }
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
            self.places.renamed(module);
            self.pages = pages.into_iter().filter_map(|x| Some(match x {
                Page::Tempo => Page::Tempo,
                Page::Role(r) => Page::Role(Box::new(r.after(&p.source.xml, p.cfg.clone())?)),
                Page::Layout(page) => if page.dirty() { Page::Layout(page) } else { let about = p.layouts.iter().find(|layout| layout.name == page.name)?; Page::Layout(Box::new(page.after(crate::layout_edit::LayoutPage::open(&p, about).ok()?))) },
                Page::Compare => Page::Compare,
                Page::Publish => Page::Publish,
                Page::Pocket => Page::Pocket,
                Page::Endpoints => Page::Endpoints,
                Page::Graph => Page::Graph,
                Page::Windows => Page::Windows,
                Page::Plugins(page) => Page::Plugins(page),
                Page::Module(f, d) => Page::Module(p.file(&module(&old.files[f].name))?, d),
                Page::Query(f, mut b) => { b.renew(p.cfg.clone()); Page::Query(p.file(&module(&old.files[f].name))?, b) }
                Page::Scheme(o, s) => { let m = &old.cfg.objects[o]; let o = p.cfg.find(m.kind, &name(m.kind, &m.name))?; Page::Scheme(o, if s.dirty() { s } else { Box::new(s.after(Scheme::open(&p, o).ok()?)) }) }
                Page::Form(f, s) => { let f = p.file(&module(&old.files[f].name))?; Page::Form(f, if s.dirty() { s } else { Box::new(s.after(FormEdit::open(&p, f).ok()?)) }) }
                Page::Object(o, s) => { let m = &old.cfg.objects[o]; let o = p.cfg.find(m.kind, &name(m.kind, &m.name))?; Page::Object(o, match s { Some(s) if s.dirty() => Some(s), Some(s) => Sheet::open(&p, o).map(|n| Box::new(s.after(n))), None => None }) }
            })).collect();
            self.cur = self.cur.min(self.pages.len().saturating_sub(1));
        }
        self.project = Some(p);
        self.book.panel.renew();
        if first { self.look_for_left(); if !cfg!(test) { self.look_at_tongue() } }
        self.show_tree();
        self.index();
        self.look_at_git(None);
        self.sides_placed();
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
            let mut queries = registr::query_check::Checker::new(&p.cfg);
            let problems = (0..p.files.len()).map(|f| {
                let t = text(f);
                let mut v = bsl::check(&t, &p.context(f), &exports);
                v.extend(queries.module(&t).into_iter().map(Problem::from));
                v.sort_by_key(|p| p.line);
                v
            }).collect();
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
            if let Some(x) = self.doc_mut() { x.put_file_text(&d.text); x.text.go(d.caret.0, d.caret.1) }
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
            if d.dirty && self.drafts.late(path, d.text.edits) { ok &= self.drafts.keep(&Draft { path: path.clone(), was: crash::sum(&d.disk.text), caret: d.text.place(), text: d.file_text() }, d.text.edits).is_ok() }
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
        self.hear_plugins();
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
                    self.book.panel.stale();
                    self.status = t!("Проверено модулей: {n}, {ms} мс", n = p.files.iter().filter(|f| f.path.exists()).count(), ms);
                    // a check of what was there before the reading must not take the message
                    if !self.reading && !self.said.is_empty() { self.status = std::mem::take(&mut self.said) }
                    for i in 0..self.pages.len() { self.check(i) }
                    self.show_tree();
                    self.plugins_after_check();
                }
                News::Found { of, hits, usages } if of == self.asked => {
                    self.status = if hits.len() == LIMIT { t!("Показаны первые {n} {n|строка|строки|строк}", n = LIMIT) } else { t!("Найдено строк: {n}", n = hits.len()) };
                    if usages { self.usages = hits; self.bottom = Some(Bottom::Usages) } else { self.found = hits }
                }
                News::Git(s, done) => {
                    self.git = s;
                    self.past.doubt();
                    match done { Some(e) if e.is_empty() => { self.message.clear(); self.status = t!("Изменения зафиксированы").into() } Some(e) => self.status = t!("Не зафиксировано: {e}", e), None => {} }
                }
                News::Line(l) => self.print(l),
                News::Ended(id) => self.ended(id),
                _ => {}
            }
        }
        while let Some(e) = self.session.as_ref().and_then(|s| s.link.events.try_recv().ok()) { self.event(e) }
        self.tempo_look();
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
    fn show_tree(&mut self) {
        let Some(project) = self.project.clone() else { return };
        // a module that is closed only needs to know that there is something under it
        let spots = |file: usize, is_open: bool| self.methods.get(file).filter(|methods| !methods.is_empty()).map(|_| if is_open { self.module_code(file).map(|code| registr::regions::structure(&code)).unwrap_or_default() } else { vec![] });
        let whole = crate::sides::grow(&project.name, project.tree(&self.unfolded), &project.sides, &project.files, &self.unfolded);
        self.tree = crate::structure::grow(whole, &self.unfolded, spots);
    }
    pub fn unfold(&mut self, id: &str) { if !self.unfolded.remove(id) { self.unfolded.insert(id.into()); } self.show_tree() }
    pub fn click(&mut self, n: &Node) { match n.what { What::Head(None) => {} What::Layout(layout) => self.go_layout(layout), What::Folder | What::Head(Some(_)) => self.unfold(&n.id), What::Object(o) => self.go_object(o), What::Module(f) => self.go(f, 0, 0), What::Scheme(o) => self.go_scheme(o), What::Form(f) => self.go_form(f), What::Spot { file, line, .. } => self.go(file, line, 1), What::Role(r) => self.go_role(r) } }
    pub fn select(&mut self, i: usize) { self.cur = i; self.setting_seen = false; self.complete.rows.clear(); if matches!(self.pages.get(i), Some(Page::Module(..))) { self.focus = Some("code") } }
    pub fn go_object(&mut self, o: usize) {
        let from = self.place();
        let at = self.pages.iter().position(|p| matches!(p, Page::Object(x, _) if *x == o)).unwrap_or_else(|| { let s = self.project.as_ref().and_then(|p| Sheet::open(p, o)).map(Box::new); self.pages.push(Page::Object(o, s)); self.pages.len() - 1 });
        self.select(at);
        self.came(from);
    }
    pub fn sheet(&mut self) -> Option<&mut Sheet> { if let Page::Object(_, s) = self.pages.get_mut(self.cur)? { s.as_deref_mut() } else { None } }
    pub fn go_scheme(&mut self, o: usize) {
        let at = match self.pages.iter().position(|p| matches!(p, Page::Scheme(x, _) if *x == o)) {
            Some(i) => i,
            None => {
                let Some(p) = self.project.clone() else { return };
                match Scheme::open(&p, o) { Ok(s) => self.pages.push(Page::Scheme(o, Box::new(s))), Err(x) => { self.status = x; return } }
                self.pages.len() - 1
            }
        };
        self.select(at);
        if let Some(p) = &self.project { let m = &p.cfg.objects[o]; self.unfolded.extend([m.kind.title().to_string(), format!("{}.{}", m.kind.ru(), m.name)]) }
        self.show_tree();
        self.same_code();
    }
    pub fn role(&mut self) -> Option<&mut crate::role::RolePage> { if let Page::Role(r) = self.pages.get_mut(self.cur)? { Some(r) } else { None } }
    pub fn go_role(&mut self, n: usize) {
        let Some(p) = self.project.clone() else { return };
        let at = match self.pages.iter().position(|x| matches!(x, Page::Role(r) if r.name == p.roles[n])) {
            Some(i) => i,
            None => match crate::role::RolePage::open(&p.source.xml, p.cfg.clone(), &p.roles[n]) { Ok(r) => { self.pages.push(Page::Role(Box::new(r))); self.pages.len() - 1 } Err(x) => { self.status = x; return } }
        };
        self.select(at);
        self.unfolded.insert(project::ROLES.into());
        self.show_tree();
    }
    /// The other side of a process whose map or module is on the screen, while it has no tab.
    pub fn beside(&self) -> Option<(What, &'static str, &'static str)> {
        let p = self.project.as_ref()?;
        match self.pages.get(self.cur)? {
            Page::Scheme(_, s) if !self.pages.iter().any(|x| matches!(x, Page::Module(f, _) if *f == s.file)) => Some((What::Module(s.file), icons::CODE, t!("Модуль"))),
            Page::Module(f, _) if form_edit::drawable(p, *f) => Some((What::Form(*f), icons::APP_WINDOW, t!("Вид"))),
            Page::Module(f, _) => { let o = p.files[*f].object.filter(|o| p.cfg.objects[*o].kind == Kind::Process && p.modules(*o).next() == Some(*f))?; (!self.pages.iter().any(|x| matches!(x, Page::Scheme(y, _) if *y == o))).then_some((What::Scheme(o), icons::WORKFLOW, t!("Карта маршрута"))) }
            _ => None,
        }
    }
    pub fn scheme(&mut self) -> Option<&mut Scheme> { if let Page::Scheme(_, s) = self.pages.get_mut(self.cur)? { Some(s) } else { None } }
    /// The module of a map is one text, wherever it is seen: the page of the module has it while it is open.
    pub fn same_code(&mut self) {
        let docs: HashMap<usize, usize> = self.pages.iter().enumerate().filter_map(|(i, p)| if let Page::Module(f, _) = p { Some((*f, i)) } else { None }).collect();
        for i in 0..self.pages.len() {
            let Page::Scheme(_, s) = &mut self.pages[i] else { continue };
            let file = s.file;
            let Some(at) = docs.get(&s.file).copied() else {
                // the page is closed: what was not saved there is gone
                if s.linked.take().is_some() { if let Some(p) = &self.project { if let Ok(t) = Disk::read(&p.files[s.file].path) { (s.code, s.code_was) = (t.clone(), t); s.check() } } }
                continue
            };
            if matches!(&self.pages[at], Page::Module(_, d) if d.seen.is_some()) { self.plain_code(file) }
            let Page::Scheme(_, s) = &mut self.pages[i] else { continue };
            let (typed, linked) = (s.code.text.clone(), s.linked);
            let own = linked.is_none() && s.code_dirty();
            let Page::Module(_, d) = &mut self.pages[at] else { continue };
            // changed here since the last look, or before the page of the module was opened
            if own || linked == Some(d.text.edits) && !d.text.is(&typed) {
                let place = d.text.place();
                d.text.act(Do::All, false);
                d.text.insert(&typed);
                d.text.go(place.0, place.1);
                (d.dirty, d.lines, d.touched) = (!d.text.is(&d.disk.text), d.text.lines().len() - 1, Instant::now());
            }
            if linked == Some(d.text.edits) { continue }
            let (now, text, disk) = (d.text.edits, d.text.text(), d.disk.clone());
            if let Page::Scheme(_, s) = &mut self.pages[i] { s.linked = Some(now); s.code_was = disk; if s.code.text != text { s.code.text = text; s.check() } }
        }
    }
    /// What the page of a map asks for.
    pub fn drawn(&mut self, v: Vec<scheme::Out>) {
        self.same_code();
        for x in v { match x {
            scheme::Out::Say(t) => self.status = t,
            scheme::Out::Module(n) => if let Some(f) = self.scheme().map(|s| s.file) { self.go(f, n, 2); self.same_code() },
        } }
    }
    /// What was done on the page of an object.
    pub fn done(&mut self, x: Out) {
        match x {
            Out::Go(What::Object(o)) => self.go_object(o),
            Out::Go(What::Module(f)) => self.go(f, 0, 0),
            Out::Go(What::Scheme(o)) => self.go_scheme(o),
            Out::Go(What::Form(f)) => self.go_form(f),
            Out::Go(What::Layout(layout)) => self.go_layout(layout),
            Out::Go(What::Role(r)) => self.go_role(r),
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
        let own = self.own_names();
        for x in &mut self.pages {
            let Page::Module(f, d) = x else { continue };
            let Some(t) = Disk::read(&p.files[*f].path).ok().filter(|t| !d.dirty && p.files[*f].path.exists() && t.text != d.disk.text) else { continue };
            let at = d.text.caret;
            **d = Doc::open(t, self.sight.tongue.filter(|_| d.seen.is_some()), &own);
            d.text.go(at.0 + 1, at.1);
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
        let from = self.place();
        self.jump(file, line, col);
        self.came(from);
    }
    fn jump(&mut self, file: usize, line: usize, col: usize) {
        let Some(p) = self.project.clone() else { return };
        let at = match self.pages.iter().position(|x| matches!(x, Page::Module(f, _) if *f == file)) {
            Some(i) => i,
            None => {
                let disk = match Disk::read(&p.files[file].path) { Ok(t) => t, Err(x) => { self.status = x; return } };
                self.pages.push(Page::Module(file, Box::new(Doc::open(disk, self.sight.tongue, &self.own_names()))));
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
            (Some(p), Some(Page::Module(f, d))) => (icons::BRACES, p.files[*f].titled(&p.cfg), d.dirty),
            (Some(p), Some(Page::Object(o, s))) => (project::icon(p.cfg.objects[*o].kind), p.cfg.objects[*o].name.clone(), s.as_ref().is_some_and(|s| s.dirty())),
            (Some(p), Some(Page::Scheme(o, s))) => (icons::WORKFLOW, t!("{name}: карта маршрута", name = p.cfg.objects[*o].name), s.dirty()),
            (Some(p), Some(Page::Form(f, s))) => (icons::APP_WINDOW, form_edit::title(p, *f), s.dirty()),
            (_, Some(Page::Role(r))) => (icons::KEY, r.name.clone(), r.dirty()),
            (_, Some(Page::Layout(page))) => (icons::LAYOUT_TEMPLATE, page.title.clone(), page.dirty()),
            (_, Some(Page::Pocket)) => (icons::SMARTPHONE, t!("Сборка для телефона").into(), false),
            (_, Some(Page::Publish)) => (icons::GLOBE, t!("Публикация").into(), false),
            (_, Some(Page::Plugins(page))) => (icons::BLOCKS, t!("Плагины").into(), page.dirty()),
            (_, Some(Page::Windows)) => (icons::MONITOR, t!("Окна").into(), false),
            (_, Some(Page::Graph)) => (icons::WAYPOINTS, t!("Граф").into(), false),
            (_, Some(Page::Endpoints)) => (icons::LINK, t!("HTTP-сервисы").into(), false),
            (_, Some(Page::Compare)) => (icons::GIT_COMPARE, t!("Сравнение").into(), false),
            (_, Some(Page::Tempo)) => (icons::GAUGE, t!("Замер производительности").into(), false),
            (Some(_), Some(Page::Query(_, b))) => (icons::DATABASE, t!("Запрос").into(), b.dirty()),
            _ => ("", String::new(), false),
        }
    }
    pub fn close(&mut self, i: usize, sure: bool) {
        let Some(p) = self.pages.get(i) else { return };
        let dirty = p.dirty();
        if dirty && !sure { self.ask = Ask::Close(i); return }
        match self.pages.remove(i) { Page::Query(_, b) => self.side = self.side.or(b.side), Page::Form(_, s) => self.side = self.side.or(s.gave), _ => {} }
        self.page_closed(i);
        if i < self.cur || self.cur == self.pages.len() { self.cur = self.cur.saturating_sub(1) }
        self.select(self.cur);
        // what was not saved is not checked any more
        if dirty { self.index() }
    }
    /// The question on the screen: text, yes, no.
    pub fn question(&self) -> Option<(String, &'static str, &'static str)> {
        Some(match self.ask {
            Ask::No => return None,
            Ask::Close(i) if matches!(self.pages.get(i), Some(Page::Query(..))) => (t!("Вставить изменённый запрос в модуль?").into(), t!("Вставить в код"), t!("Не вставлять")),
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
            (Ask::Close(i), Some(true)) if matches!(self.pages.get(i), Some(Page::Query(..))) => { self.put_query(i, false); }
            (Ask::Close(i), Some(true)) => if self.save(i, false) { self.close(i, true) },
            (Ask::Close(i), Some(false)) => self.close(i, true),
            (Ask::Overwrite(i), Some(true)) => { self.save(i, true); }
            (Ask::Overwrite(i), Some(false)) => {
                let own = self.own_names();
                let (Some(p), Some(Page::Module(f, d))) = (self.project.clone(), self.pages.get_mut(i)) else { return };
                match Disk::read(&p.files[*f].path) { Ok(t) => { **d = Doc::open(t, self.sight.tongue.filter(|_| d.seen.is_some()), &own); self.check(i) } Err(x) => self.status = x }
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
        if let Some(Page::Query(f, _)) = self.pages.get(i) {
            let f = *f;
            return self.put_query(i, true) && self.pages.iter().position(|x| matches!(x, Page::Module(y, _) if *y == f)).is_none_or(|m| self.save(m, sure))
        }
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
        if let Some(Page::Scheme(o, s)) = self.pages.get_mut(i) {
            if !s.dirty() && s.linked.is_none() { return true }
            let (o, file, own, map) = (*o, s.file, s.code_dirty(), s.draft.changed());
            // the module goes first: a map without its procedures does not work
            if own {
                let path = &p.files[file].path;
                if Disk::read(path).is_ok_and(|n| n.text != s.code_was.text) { self.status = t!("Не сохранено: {x}", x = t!("{path}: файл изменён другой программой. Откройте объект заново", path = path.display())); return false }
                if let Err(x) = s.code.write(path) { self.status = t!("Не сохранено: {x}", x); return false }
                s.code_was = s.code.clone();
            }
            if let Some(m) = self.pages.iter().position(|x| matches!(x, Page::Module(f, d) if *f == file && d.dirty)) { if !self.save(m, sure) { return false } }
            if !map && !own { return true }
            if let Some(Page::Scheme(_, s)) = self.pages.get_mut(i) { if let Err(x) = s.draft.save() { self.status = t!("Не сохранено: {x}", x); return false } }
            self.said = t!("Сохранено: {name}", name = p.cfg.objects[o].name);
            self.reread(None);
            self.look_at_git(None);
            return true;
        }
        if let Some(r) = self.save_form(i, sure) { return r }
        if let Some(is_saved) = self.save_layout(i) { return is_saved }
        if let Some(is_saved) = self.save_plugin(i) { return is_saved }
        if let Some(Page::Role(r)) = self.pages.get_mut(i) {
            if !r.dirty() { return true }
            if let Err(x) = r.save() { self.status = t!("Не сохранено: {x}", x); return false }
            self.status = t!("Сохранено: {name}", name = r.name);
            self.look_at_git(None);
            return true;
        }
        let Some(Page::Module(f, d)) = self.pages.get_mut(i) else { return true };
        if !d.dirty { return true }
        let f = &p.files[*f];
        if !sure && Disk::read(&f.path).is_ok_and(|n| n.text != d.disk.text) { self.ask = Ask::Overwrite(i); return false }
        let new = !f.path.exists();
        let t = Disk { text: d.file_text(), ..d.disk.clone() };
        if let Err(x) = t.write(&f.path).and_then(|_| f.dump.as_ref().map_or(Ok(()), |d| t.write(d))) { self.status = t!("Не сохранено: {x}", x); return false }
        d.disk = t;
        d.saved();
        self.check(i);
        self.status = t!("Сохранено: {title}", title = f.shown());
        // the program lets go by itself, when nothing in it waits for a person
        if let Some(session) = self.session.as_ref().filter(|_| self.fresh) { session.link.renew() }
        // other modules call the methods of a common one
        if f.common() { self.index() }
        if new { self.show_tree() }
        self.look_at_git(None);
        true
    }
    /// The page on the screen; a module goes with its form, which names the procedures.
    fn save_shown(&mut self) {
        if !self.save(self.cur, false) { return }
        let Some((file, _)) = self.doc() else { return };
        if let Some(form) = self.pages.iter().position(|page| matches!(page, Page::Form(own, form) if *own == file && form.dirty())) { self.save(form, false); }
    }
    pub fn save_all(&mut self) -> bool { (0..self.pages.len()).all(|i| self.save(i, false)) }

    /// After an edit in the current module.
    pub fn edited(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        let (lines, at) = (d.text.lines().len() - 1, d.text.caret.0 + 1);
        let old = std::mem::replace(&mut d.lines, lines);
        d.dirty = !d.text.is(d.kept());
        d.touched = Instant::now();
        if old != lines { self.move_points(at, old, lines) }
        self.move_authors(at, old, lines);
        self.offer(false);
    }
    /// Breakpoints stay on their statements when lines come and go above them.
    fn move_points(&mut self, caret: usize, old: usize, new: usize) {
        let Some(name) = self.name() else { return };
        let grown = new as isize - old as isize;
        // after an insertion the caret is at its end, after a deletion at its start
        let from = if grown > 0 { (caret as isize - grown).max(1) as usize } else { caret };
        self.places.moved(&name, from, grown);
        let Some(p) = self.points.get_mut(&name) else { return };
        *p = std::mem::take(p).into_iter().filter_map(|(l, m)| if l <= from { Some((l, m)) } else if grown < 0 && l <= from + (-grown) as usize { None } else { Some(((l as isize + grown) as usize, m)) }).collect();
        self.send_points();
    }
    pub fn name(&self) -> Option<String> { Some(self.project.as_ref()?.files[self.doc()?.0].name.clone()) }

    // ---- checks ----

    fn check(&mut self, i: usize) {
        let (Some(p), Some(Page::Module(f, d))) = (self.project.clone(), self.pages.get_mut(i)) else { return };
        d.checked = d.text.edits;
        let (f, t) = (*f, d.text.text());
        d.burdens = registr::burden::of(&t);
        let had = std::mem::replace(&mut self.methods[f], bsl::methods(&t));
        // the tree shows the methods of an open module
        if self.methods[f] != had && (had.is_empty() != self.methods[f].is_empty() || self.unfolded.contains(&p.files[f].name)) { self.show_tree() }
        if p.files[f].common() {
            let own = self.methods[f].iter().filter(|m| m.export).map(|m| m.name.to_lowercase());
            let all = self.exports.entry(p.files[f].title.to_lowercase()).or_default();
            // a module that an extension has too keeps the methods of both
            if p.sides.is_empty() { all.clear() }
            all.extend(own);
        }
        self.problems[f] = bsl::check(&t, &p.context(f), &self.exports);
        // the style is spoken of only in modules that are open and have no errors
        if !self.unstyled && self.problems[f].is_empty() {
            let mut v: Vec<Problem> = registr::style::hints(&t).into_iter().map(|h| Problem { line: h.line, from: h.from, to: h.to, warn: true, text: h.text }).collect();
            if self.sight.ruler { v.extend(registr::style::long(&t, self.sight.wide).into_iter().map(|h| Problem { line: h.line, from: h.from, to: h.to, warn: true, text: h.text })) }
            if let Some(line) = registr::style::differs(&t) { v.push(Problem { line, from: 0, to: 0, warn: true, text: t!("Оформление отличается от стиля: {keys} приведёт весь модуль в порядок", keys = keys(row(Cmd::Tidy))) }) }
            v.extend(registr::standards::find(&t).into_iter().map(Problem::from));
            self.problems[f] = v;
        }
        self.problems[f].extend(registr::query_check::faults(&p.cfg, &t).into_iter().map(Problem::from));
        self.problems[f].sort_by_key(|p| p.line);
    }
    /// The module is laid out by the rules, as one step that may be undone.
    fn tidy(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        let was = d.text.text();
        let now = registr::style::module(&was);
        let same = now == was;
        if !same {
            // only the lines that differ are touched, the caret stays near its place
            let (a, b): (Vec<&str>, Vec<&str>) = (was.split('\n').collect(), now.split('\n').collect());
            let top = a.iter().zip(&b).take_while(|x| x.0 == x.1).count();
            let end = a[top..].iter().rev().zip(b[top..].iter().rev()).take_while(|x| x.0 == x.1).count();
            let line = d.text.place().0;
            d.text.put_lines(top, a.len() - end, &b[top..b.len() - end].join("\n"));
            d.text.go(line, 1);
        }
        if same { self.status = t!("Модуль уже оформлен по стилю").into() } else { self.edited(); self.complete.rows.clear(); self.status = t!("Модуль оформлен по стилю. Ctrl+Z вернёт как было").into() }
        self.reveal = true;
        self.focus = Some("code");
    }
    fn style(&mut self) {
        self.unstyled = !self.unstyled;
        if !cfg!(test) { let mut b = crate::bases::Bases::load(); b.taste.unstyled = self.unstyled; let _ = b.save(); }
        for i in 0..self.pages.len() { self.check(i) }
        self.status = if self.unstyled { t!("Замечания по стилю выключены") } else { t!("Замечания по стилю включены") }.into();
    }
    /// All remarks: the module on the screen goes first.
    pub fn all_problems(&self) -> impl Iterator<Item = (usize, &Problem)> {
        let cur = self.doc().map(|d| d.0);
        cur.into_iter().chain((0..self.problems.len()).filter(move |f| Some(*f) != cur)).flat_map(|f| self.problems[f].iter().map(move |p| (f, p)))
    }

    // ---- commands ----

    pub fn can(&self, c: Cmd) -> bool {
        match c {
            Cmd::Undo | Cmd::Redo => self.doc().is_some() || matches!(self.pages.get(self.cur), Some(Page::Object(_, Some(_)) | Page::Scheme(..) | Page::Form(..) | Page::Layout(_) | Page::Query(..) | Page::Role(..))),
            Cmd::Fold | Cmd::Unfold | Cmd::FoldAll | Cmd::UnfoldAll | Cmd::Comment | Cmd::Tidy | Cmd::Regions | Cmd::Query | Cmd::FindHere | Cmd::Line | Cmd::Definition | Cmd::Usages | Cmd::Complete | Cmd::Hint | Cmd::Point | Cmd::When | Cmd::Until | Cmd::Outline => self.doc().is_some(),
            Cmd::Save | Cmd::CloseTab => !self.pages.is_empty(),
            Cmd::Over | Cmd::Into | Cmd::Out => self.stopped(),
            Cmd::Back => self.places.any(Way::Back),
            Cmd::Author | Cmd::Authors | Cmd::Past => self.doc().is_some() && self.git.is_some(),
            Cmd::Ahead => self.places.any(Way::Ahead),
            Cmd::Pause => self.session.is_some() && !self.stopped(),
            Cmd::Numbers => self.doc().is_some() && self.tempo.board().is_some(),
            Cmd::Stop => self.session.is_some(),
            _ => self.project.is_some(),
        }
    }
    pub fn stopped(&self) -> bool { self.session.as_ref().is_some_and(|s| !s.levels.is_empty()) }
    pub fn command(&mut self, c: Cmd) {
        if c == Cmd::Save && self.setting_seen { return self.save_setting() }
        if !self.can(c) { return }
        if let (Cmd::Undo | Cmd::Redo, true) = (c, self.sheet().is_some()) { return self.done(if c == Cmd::Undo { Out::Undo } else { Out::Redo }) }
        if let (Cmd::Undo | Cmd::Redo, Some(s)) = (c, self.scheme()) { if !s.back(c == Cmd::Redo) { self.status = t!("Больше нечего").into() } return self.same_code() }
        if let (Cmd::Undo | Cmd::Redo, Some(s)) = (c, self.form_page()) { if !s.back(c == Cmd::Redo) { self.status = t!("Больше нечего").into() } return }
        if let (Cmd::Undo | Cmd::Redo, Some(page)) = (c, self.layout_page()) { if !page.back(c == Cmd::Redo) { self.status = t!("Больше нечего").into() } return }
        if let (Cmd::Undo | Cmd::Redo, Some(r)) = (c, self.role()) { if !r.back(c == Cmd::Redo) { self.status = t!("Больше нечего").into() } return }
        if let (Cmd::Undo | Cmd::Redo, Some((_, b))) = (c, self.builder()) { if !b.back(c == Cmd::Redo) { self.status = t!("Больше нечего").into() } return }
        let mut act = |d| if let Some(x) = self.doc_mut() { if x.text.act(d, false) { self.edited(); self.complete.rows.clear() } self.reveal = true; self.focus = Some("code") };
        match c {
            Cmd::Helper => self.to_helper(),
            Cmd::HelperSettings => self.to_setting(),
            Cmd::Reference => self.to_reference(),
            Cmd::Hint => self.ask_hint(),
            Cmd::Undo => act(Do::Undo),
            Cmd::Redo => act(Do::Redo),
            Cmd::Comment => act(Do::Comment),
            Cmd::Tidy => self.tidy(),
            Cmd::Query => self.build_query(),
            Cmd::Style => self.style(),
            Cmd::Save => self.save_shown(),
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
            Cmd::Regions => self.lay_regions(),
            Cmd::Graph => self.go_graph(),
            Cmd::Windows => self.go_windows(),
            Cmd::Plugins => self.go_plugins(),
            Cmd::NewLayout => if self.own() { self.ask_layout(None) },
            Cmd::NewWindow => self.put_out(),
            Cmd::Split => self.split(),
            Cmd::Blanks | Cmd::Map | Cmd::Levels | Cmd::Brackets | Cmd::Ruler | Cmd::Burden | Cmd::Author | Cmd::Authors => self.look_other(c),
            Cmd::Past => self.ask_past(),
            Cmd::Wide => self.show_palette("|".into()),
            Cmd::Fold | Cmd::Unfold | Cmd::FoldAll | Cmd::UnfoldAll => self.fold(c),
            Cmd::Back => self.walk(Way::Back),
            Cmd::Ahead => self.walk(Way::Ahead),
            Cmd::Theme => self.dark = !self.dark,
            Cmd::Run => self.run_or_go(),
            Cmd::Point => if let Some((_, d)) = self.doc() { self.point(d.text.place().0) },
            Cmd::When => if let Some((_, d)) = self.doc() { self.ask_point(d.text.place().0, None) },
            Cmd::Until => if let Some((_, d)) = self.doc() { self.run_to(d.text.place().0) },
            Cmd::Faults => { self.faults = !self.faults; self.status = if self.faults { t!("Программа остановится там, где возникнет ошибка") } else { t!("Остановка при ошибке выключена") }.into(); self.send_points() }
            Cmd::Over => self.step(Go::Over),
            Cmd::Into => self.step(Go::Into),
            Cmd::Out => self.step(Go::Out),
            Cmd::Pause => if let Some(s) = &self.session { s.link.pause() },
            Cmd::Extensions => self.ask_extensions(),
            Cmd::Compare => self.ask_compare_page(),
            Cmd::Publish => self.ask_publish_page(),
            Cmd::Pocket => self.ask_pocket_page(),
            Cmd::Endpoints => self.ask_endpoints_page(),
            Cmd::Export => self.ask_export(),
            Cmd::Measure => self.measure(),
            Cmd::OpenMeasured => self.open_tempo(crate::tempo::Why::Opened),
            Cmd::Numbers => self.switch_numbers(),
            Cmd::Stop if self.stop_measured() => {}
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
        let plugins = self.plugin_commands();
        let plugins = |add: &mut dyn FnMut(&'static str, &str, &str, Pick)| for own in plugins.iter().filter(|own| fits(&own.2)) { add(own.1, &own.2, &own.3, Pick::Plugin(own.0)) };
        if t.starts_with('>') { commands(&mut add); plugins(&mut add) }
        else if let (Some(q), Some(f)) = (t.strip_prefix(':'), cur) { if let Ok(n) = q.trim().parse::<usize>() { add(icons::ARROW_RIGHT_TO_LINE, &t!("Перейти к строке {n}", n), "", Pick::Go(f, n.max(1))) } }
        else if let Some(q) = t.strip_prefix('|') { for n in App::widths(q) { add(icons::RULER, &t!("Граница строки: {n} знаков", n), "", Pick::Wide(n)) } }
        else if let (true, Some(f)) = (t.starts_with('@'), cur) { for m in self.methods[f].iter().filter(|m| fits(&m.name)) { add(icons::BRACES, &m.name, &format!("{}{}", if m.export { t!("экспорт, ") } else { "" }, m.line), Pick::Go(f, m.line)) } }
        else if let (Some(q), Some((f, d))) = (t.strip_prefix('/'), self.doc()) {
            let q = q.to_lowercase();
            if !q.is_empty() { for (n, l) in d.text.lines().iter().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)).take(300) { add("", l.trim(), &(n + 1).to_string(), Pick::Go(f, n + 1)) } }
        } else {
            let starts = |s: &str| q.first().is_none_or(|w| s.to_lowercase().starts_with(w));
            for (i, o) in p.cfg.objects.iter().enumerate().filter(|(_, o)| fits(&format!("{} {} {}", o.kind.ru(), tr(o.kind.ru()), o.name))) { add(project::icon(o.kind), &o.name, tr(o.kind.ru()), Pick::Object(i)) }
            if !q.is_empty() { for (i, n) in p.roles.iter().enumerate().filter(|(_, n)| fits(&format!("{} {n}", t!("Роль")))) { add(icons::KEY, n, t!("Роль"), Pick::Role(i)) } }
            if !q.is_empty() { for (i, layout) in p.layouts.iter().enumerate() { let shown = layout.titled(&p.cfg); if fits(&format!("{} {shown}", t!("Макет"))) { add(icons::LAYOUT_TEMPLATE, &shown, t!("Макет"), Pick::Layout(i)) } } }
            for (i, f) in p.files.iter().enumerate().filter(|(_, f)| fits(&f.found_by())) {
                if f.common() || !q.is_empty() && f.path.exists() { add(icons::BRACES, &f.shown(), if f.common() { t!("общий модуль") } else { t!("модуль") }, Pick::Go(i, 0)) }
            }
            if !q.is_empty() {
                for (i, m) in self.methods.iter().enumerate() { for m in m.iter().filter(|m| fits(&format!("{} {}", p.files[i].title, m.name))).take(50) { add(icons::BRACES, &m.name, short(&p.files[i].title), Pick::Go(i, m.line)) } }
                commands(&mut add);
                plugins(&mut add);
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
        match self.palette.rows.get(i).map(|c| c.pick) { Some(Pick::Go(f, l)) => self.go(f, l, 1), Some(Pick::Object(o)) => self.go_object(o), Some(Pick::Role(r)) => self.go_role(r), Some(Pick::Layout(at)) => self.go_layout(at), Some(Pick::Do(c)) => self.command(c), Some(Pick::Wide(n)) => self.set_wide(n), Some(Pick::Plugin(n)) => self.press_plugin(n), None => {} }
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
    fn common(&self, name: &str) -> Option<usize> { let p = self.project.as_ref()?; let low = name.to_lowercase(); p.files.iter().position(|f| f.common() && f.title.to_lowercase() == low) }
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
        let own = here.filter(|f| self.project.as_ref().is_some_and(|p| p.files[*f].common()) && self.methods[*f].iter().any(|m| m.name.to_lowercase() == w.to_lowercase()));
        let module = owner.and_then(|o| self.common(&o)).or(own);
        (self.usages_of, self.are_remarks) = (w.clone(), false);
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
    /// Names that fit after `before`, the likely ones first; in a module in Uzbek those of the language are in Uzbek.
    fn candidates(&self, before: &str) -> Vec<(String, String)> {
        use registr::tongue::{Tongue::Uzbek, in_uzbek, uzbek, words};
        let mut names = self.known_names(before);
        let is_after_dot = before.ends_with('.');
        let is_uzbek = self.doc().is_some_and(|(_, doc)| uzbek(&doc.text.text()).is_some());
        if is_uzbek {
            let kinds = if is_after_dot { "m" } else { "ktfg" };
            names.iter_mut().filter(|(_, what)| *what != t!("метод модуля")).for_each(|(name, _)| if let Some(word) = in_uzbek(kinds, name) { *name = word.into() });
        } else if !is_after_dot && !before.to_lowercase().ends_with("новый") {
            // the first words of a module that is going to be in Uzbek
            names.extend(words('k', Uzbek).into_iter().map(|word| (word.to_string(), String::new())));
        }
        names
    }
    fn known_names(&self, before: &str) -> Vec<(String, String)> {
        let (Some(p), Some((file, d))) = (&self.project, self.doc()) else { return vec![] };
        let own = |s: &[&str], n: &str| s.iter().map(|x| (x.to_string(), n.to_string())).collect::<Vec<_>>();
        let object = p.files[file].object.map(|o| &p.cfg.objects[o]);
        let long = |w: &&str| w.chars().count() > 2 && !w.starts_with(|c: char| c.is_ascii_digit());
        use registr::meta::Kind;
        if let Some(b) = before.strip_suffix('.') {
            let (owner, up) = bsl::word_at(b, b.chars().count() + 1);
            if let Some(f) = up.is_none().then(|| self.common(&owner)).flatten() { return self.methods[f].iter().filter(|m| m.export).map(|m| (m.name.clone(), if m.func { t!("функция") } else { t!("процедура") }.into())).collect() }
            let kind = |w: &str| { let w = registr::tongue::russian("go", w).unwrap_or(w).to_lowercase(); Kind::ALL.into_iter().find(|k| k.plural() == w || k.ru().to_lowercase() == w) };
            if let Some(k) = kind(&owner) { return p.cfg.objects.iter().filter(|o| o.kind == k).map(|o| (o.name.clone(), k.ru().into())).collect() }
            if let Some(o) = up.and_then(|u| kind(&u)).and_then(|k| p.cfg.find(k, &owner.to_lowercase())).map(|i| &p.cfg.objects[i]) {
                let mut v: Vec<(String, String)> = o.values.iter().map(|v| (v.0.clone(), if o.kind == Kind::Enum { t!("значение") } else { t!("предопределённый") }.into())).collect();
                v.extend(own(manager_methods(o), t!("метод")));
                return v;
            }
            if let (Some(o), "движения") = (object, owner.to_lowercase().as_str()) { return o.registers.iter().map(|r| (p.cfg.objects[*r].name.clone(), t!("регистр").into())).collect() }
            if let Some(v) = self.members_of(b) { return v }
            // what this module already uses after a dot, by the alphabet
            let after: BTreeSet<&str> = d.text.lines().iter().flat_map(|l| l.split('.').skip(1)).map(|s| &s[..s.find(|c| !bsl::is_word(c)).unwrap_or(s.len())]).filter(long).collect();
            return after.into_iter().map(|s| (s.to_string(), String::new())).collect();
        }
        if before.to_lowercase().ends_with("новый") || before.to_lowercase().ends_with("yangi") { return book::types().into_iter().chain(own(bsl::TYPES, t!("тип"))).collect() }
        let mut v: Vec<(String, String)> = self.methods[file].iter().map(|m| (m.name.clone(), t!("метод модуля").into())).collect();
        if let Some(o) = object.filter(|o| !o.kind.register()) { v.extend(o.fields.iter().map(|f| (f.name.clone(), t!("реквизит").into())).chain(o.tabs.iter().map(|t| (t.name.clone(), t!("табличная часть").into())))) }
        v.extend(own(bsl::KEYWORDS, ""));
        v.extend(book::functions());
        v.extend(own(bsl::FUNCTIONS, t!("функция")));
        v.extend(p.files.iter().filter(|f| f.common()).map(|f| (f.title.clone(), t!("общий модуль").into())));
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
        if !self.save_all() { return Err(t!("Не запущено. {status}", status = self.status)) }
        self.start(&[])
    }
    /// `open`: the user and what was open, when the program begins anew.
    fn start(&mut self, open: &[String]) -> Result<(), String> {
        let Some(p) = self.project.clone() else { return Ok(()) };
        let mut c = self.program()?;
        let link = Debugger::listen(self.stops(), self.wake())?;
        let exe = c.get_program().to_string_lossy().into_owned();
        c.arg(&p.source.xml);
        // the password of an address must not be seen in the list of processes
        if self.base.contains("://") { c.env(BASE, &self.base); } else { c.arg(&self.base); }
        if let Some(asked) = self.asked_sides() { c.env(registr::ext_own::ASKED, asked); }
        if let [user, links @ ..] = open {
            if !user.is_empty() { c.env("REGISTR_USER", user); }
            c.env(crate::work::anew::RETURN, links.join("\n"));
        }
        let mut child = c.env(VAR, link.address()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|x| format!("{exe}: {x}"))?;
        let id = child.id();
        let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [child.stdout.take().map(|x| Box::new(x) as _), child.stderr.take().map(|x| Box::new(x) as _)];
        for r in pipes.into_iter().flatten() {
            let (tx, wake) = (self.news.0.clone(), self.wake());
            std::thread::spawn(move || { for l in std::io::BufReader::new(r).lines().map_while(Result::ok) { if tx.send(News::Line(l)).is_err() { break } wake() } let _ = tx.send(News::Ended(id)); wake(); });
        }
        self.output.clear();
        self.print(t!("Запущено: {exe} {file}", exe, file = p.source.xml.display()));
        self.session = Some(Session { link, child, levels: vec![], level: 0, job: String::new(), asked: HashSet::new() });
        self.status = t!("Программа работает").into();
        self.measure_first();
        Ok(())
    }
    /// A program that fails before it connects says nothing on the link: its end is seen by its output.
    fn ended(&mut self, id: u32) {
        let Some(s) = self.session.as_mut().filter(|s| s.child.id() == id) else { return };
        if matches!(s.child.try_wait(), Ok(None)) || self.late() {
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
        self.goes();
    }
    /// It stands no longer.
    fn goes(&mut self) {
        if let Some(s) = &mut self.session { s.levels.clear(); s.job.clear() }
        self.vars.clear();
        self.fault = None;
        self.status = t!("Программа работает").into();
    }
    fn event(&mut self, e: Event) {
        let Some(s) = &mut self.session else { return };
        match e {
            Event::Job(t) => s.job = t,
            Event::Went => self.goes(),
            Event::Fault(x) => { self.print(t!("Остановка: {x}", x)); self.fault = Some(x) }
            Event::Stopped(l) => { s.levels = l; self.bottom = Some(Bottom::Debug); if self.until.take().is_some() { self.send_points() } self.level(0); }
            Event::Vars(l, v) if l == s.level => { self.vars.put(v); self.ask_vars() }
            Event::Vars(..) => {}
            Event::Parts { of, from, total, list } => { self.vars.parts(of, from, total, list); self.ask_vars() }
            Event::Value(n, r) if self.vars.answered(n, &r) => match r { Ok(_) => s.link.vars(s.level), Err(x) => self.print(t!("Ошибка: {x}", x)) },
            Event::Value(n, r) => { s.asked.remove(&n); self.print(r.unwrap_or_else(|x| t!("Ошибка: {x}", x))) }
            Event::Message(t) => self.print(t),
            Event::Measured(r) => self.measured(r),
            Event::Renewed(open) => self.anew = Some(open),
            Event::Closed => {
                let code = s.child.wait().ok().and_then(|c| c.code());
                self.session = None;
                (self.fault, self.until) = (None, None);
                self.vars.clear();
                // a program that failed says why in its output
                self.bottom = match (self.bottom, code) { (_, Some(c)) if c != 0 => Some(Bottom::Output), (Some(Bottom::Debug), _) => None, (b, _) => b };
                self.status = match code { Some(0) => t!("Программа завершена").into(), Some(c) => t!("Программа завершена с кодом {c}", c), None => t!("Программа остановлена").into() };
                self.measured_none();
                if let Some(open) = self.anew.take() { if let Err(why) = self.start(&open) { self.status = why } else { self.status = t!("Программа открыта заново с новым кодом").into() } }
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
        if !s.job.is_empty() { self.status = format!("{}. {}: {}", self.status, t!("Фоновое задание"), s.job) }
        // the text of `Выполнить` is no file: the statement that runs it is shown
        let place = s.levels[i..].iter().find(|l| l.code.is_empty()).cloned();
        if let Some(x) = self.fault.as_ref().filter(|_| i == 0) { self.status = format!("{}. {}", self.status, x.lines().next().unwrap_or("")) }
        if let Some((f, l)) = place.and_then(|l| Some((self.project.as_ref()?.file(&l.module)?, l))) { self.go(f, l.line as usize, 1) }
    }
    /// The line of the current module where the program stands, or 0.
    pub fn stop_line(&self) -> usize {
        let here = self.name();
        self.session.as_ref().and_then(|s| s.levels.get(s.level..)?.iter().find(|l| l.code.is_empty())).filter(|l| Some(&l.module) == here.as_ref()).map_or(0, |l| l.line as usize)
    }
    /// Sends what the tree of variables asks for.
    pub fn ask_vars(&mut self) {
        let asks = self.vars.asks();
        let Some(s) = self.session.as_ref().filter(|s| !s.levels.is_empty()) else { return };
        for a in asks { match a { crate::vars::Ask::Parts { inside, from } => s.link.parts(inside, from), crate::vars::Ask::Set { inside, at, text } => self.vars.asked(s.link.set(s.level, inside, at, &text)) } }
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
        Enum | Points => &["ПустаяСсылка"],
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

mod aid;
mod book;
mod code;
mod compare;
mod endpoints;
mod exts;
mod forms;
pub mod layouts;
pub mod handlers;
mod graph;
mod past;
pub mod plugins;
pub mod sides;
pub mod windows;
mod pocket;
mod publish;
pub use past::said;
mod query;
mod stops;
mod tempo;
#[cfg(test)]
pub use tests::{Stand, stand_of};
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::egui::{self, Event as In, RawInput, Rect, Vec2, pos2, vec2};

    pub struct Stand { pub app: App, ctx: Context, pub dir: PathBuf }
    impl Drop for Stand { fn drop(&mut self) { self.app.end(); let _ = std::fs::remove_dir_all(&self.dir); } }
    fn copy(a: &Path, b: &Path) {
        std::fs::create_dir_all(b).unwrap();
        for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
    }
    pub fn stand(name: &str) -> Stand { stand_of(name, "../tests/cfg") }
    pub fn stand_of(name: &str, cfg: &str) -> Stand {
        let dir = std::env::temp_dir().join(format!("registr-studio-{name}-{}", std::process::id()));
        copy(Path::new(cfg), &dir.join("cfg"));
        // the folder of temporary files may have two names, and the program knows a file by the whole one
        let dir = registr::source::plain(dir.canonicalize().unwrap());
        let ctx = Context::default();
        let mut app = App::new(ctx.clone(), None);
        app.drafts = Drafts::new(dir.join("drafts"));
        app.open(dir.join("cfg").to_str().unwrap(), "");
        let mut s = Stand { app, ctx, dir };
        s.until(|a| a.status.starts_with("Проверено"));
        s
    }
    impl Stand {
        pub fn frame(&mut self, events: Vec<In>) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() };
            let app = &mut self.app;
            self.ctx.run_ui(input, |ui| crate::view::draw(app, ui)).textures_delta.clear();
        }
        /// The second frame gives the focus that the first one has asked for.
        pub fn turn(&mut self) { self.frame(vec![]); self.frame(vec![]) }
        #[track_caller]
        pub fn until(&mut self, f: impl Fn(&App) -> bool) {
            let t = Instant::now();
            loop {
                self.frame(vec![]);
                if f(&self.app) { return }
                assert!(t.elapsed() < Duration::from_secs(20), "не дождались; состояние: {} {:?}", self.app.status, self.app.object.as_ref().map(|o| (&o.bad, o.busy)));
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        pub fn key(&mut self, m: Modifiers, key: Key) { self.frame(vec![In::ModifiersChanged(m), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }]); self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.turn() }
        pub fn press(&mut self, k: Key) { self.key(Modifiers::NONE, k) }
        pub fn write(&mut self, t: &str) { self.frame(vec![In::Text(t.into())]); self.turn() }
        /// Opens by the palette, as a person does.
        pub fn open(&mut self, what: &str) { self.key(CTRL, Key::P); assert!(self.app.palette.open); self.write(what); self.press(Key::Enter) }
        pub fn code(&self) -> String { self.app.doc().unwrap().1.text.text() }
        pub fn line(&self) -> usize { self.app.doc().unwrap().1.text.place().0 }
        fn points(&self) -> Vec<usize> { self.app.points.values().flat_map(|m| m.keys()).copied().collect() }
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
    #[test]
    fn a_template_is_found_by_its_name() {
        let mut s = stand_of("palette-layout", "../examples/biznes");
        s.open("макет ШаблонЧека");
        assert_eq!(s.app.layout_page().map(|page| page.name.clone()).as_deref(), Some("ОбщийМакет.ШаблонЧека"), "the palette opens a template");
    }
    #[test]
    fn a_change_of_the_helper_waits_for_a_yes() {
        use registr::ai::{Change, Setup, State};
        use crate::helper::{Act, Fate, Got};
        let mut s = stand("helper");
        s.open("продажа объект");
        s.app.helper.setup = Setup { on: true, ..Default::default() };
        s.app.helper.test = Some(Box::new(|_| State::Code(Box::new(Change { words: "Так быстрее".into(), from: 1, to: 3, text: "// раз\n// два\n// три\n".into(), checked: vec![] }))));
        let was = s.code();
        let ask = |s: &mut Stand| { if !s.app.helper.inside { s.key(CTRL, Key::I) } s.write("Почему медленно?"); s.press(Key::Enter) };
        ask(&mut s);
        // it is only shown: the text is the same, the caret is beside it
        assert!(s.app.helper.change().is_some() && s.code() == was && s.line() == 2);
        s.app.aided(vec![Act::Take]);
        s.turn();
        assert!(s.app.doc().unwrap().1.text.lines()[1..4] == ["// раз", "// два", "// три"] && s.app.doc().unwrap().1.dirty);
        assert_eq!(s.app.doc().unwrap().1.text.lines()[4], was.split('\n').nth(3).unwrap());
        s.key(CTRL, Key::Z);
        assert!(s.code() == was && !s.app.doc().unwrap().1.dirty);
        let fate = |s: &Stand| match &s.app.helper.talk.last().unwrap().got { Got::Code(_, f) => *f, x => panic!("{x:?}") };
        assert_eq!(fate(&s), Fate::Taken);
        ask(&mut s);
        s.app.aided(vec![Act::Drop]);
        s.turn();
        assert!(fate(&s) == Fate::Dropped && s.code() == was);
        // another module is seen: the change waits; the module is edited: it is dropped
        ask(&mut s);
        s.open("Тест Продать");
        assert_eq!(fate(&s), Fate::Open);
        s.app.aided(vec![Act::Take]);
        assert_eq!(fate(&s), Fate::Open);
        s.app.aided(vec![Act::Go]);
        s.turn();
        s.write("1");
        assert!(fate(&s) == Fate::Stale && s.app.helper.change().is_none());
        // the settings stand in place of the modules
        s.app.command(Cmd::HelperSettings);
        s.turn();
        assert!(s.app.setting_seen);
        s.app.select(0);
        assert!(!s.app.setting_seen);
    }
    fn walk(d: &Path) -> usize { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { walk(&e.path()) } else { (e.path().extension().is_some_and(|x| x == "txt")) as usize }).sum() }
    #[test]
    fn a_fault_of_a_query_is_a_warning_and_leaves_the_hints() {
        let mut s = stand("query_faults");
        s.until(|a| a.indexed > 0 && !a.checking);
        assert!(!s.app.problems.iter().flatten().any(|p| p.text.starts_with("Запрос")), "{:?}", s.app.problems);
        s.open("продажа объект");
        s.key(CTRL, Key::Home);
        s.app.doc_mut().unwrap().text.insert("Функция ПолучитьТекст() Экспорт\n\tВозврат Новый Запрос(\"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.НетТакого КАК Т\");\nКонецФункции\n");
        s.app.edited();
        s.until(|a| a.problems.iter().flatten().any(|p| p.warn && p.line == 2 && p.from > 0 && p.text.contains("НетТакого")));
        assert!(s.app.problems.iter().flatten().any(|p| p.warn && p.text.contains("Получить")), "{:?}", s.app.problems);
    }
    #[test]
    fn a_module_is_laid_out_by_the_style() {
        let mut s = stand("style");
        s.open("продажа объект");
        let was = s.code();
        s.key(CTRL, Key::Home);
        s.app.doc_mut().unwrap().text.insert("Функция ПолучитьТекст() Экспорт\n\nА = 1;\nЦена = Новый Массив;\nВозврат А;\nКонецФункции\n");
        s.app.edited();
        s.until(|a| a.problems.iter().flatten().any(|p| p.warn && p.text.contains("Получить")));
        let dirty = s.code();
        s.app.command(Cmd::Tidy);
        assert!(s.code().contains("Экспорт\n") && s.code().contains("Цена = Новый Массив();") && s.code().contains("А    = 1;"), "{}", &s.code()[..200]);
        s.app.command(Cmd::Undo);
        assert_eq!(s.code(), dirty);
        s.app.command(Cmd::Style);
        assert!(s.app.problems.iter().flatten().all(|p| !p.warn) && was != dirty);
    }
    #[test]
    fn a_standard_that_is_not_kept_is_shown_at_its_line() {
        let mut s = stand("standards");
        s.open("продажа объект");
        s.key(CTRL, Key::Home);
        s.app.doc_mut().unwrap().text.insert("Процедура Проба(Товары) Экспорт\n\tДля Каждого Товар Из Товары Цикл\n\t\tЗапрос = Новый Запрос(\"ВЫБРАТЬ 1\");\n\t\tЗапрос.Выполнить();\n\tКонецЦикла;\nКонецПроцедуры\n");
        s.app.edited();
        s.until(|a| a.problems.iter().flatten().any(|p| p.warn && p.line == 4 && p.text.starts_with("S-1: ")));
        s.app.command(Cmd::Style);
        assert!(s.app.problems.iter().flatten().all(|p| !p.text.starts_with("S-1")), "the hints of style are switched off together with these: {:?}", s.app.problems);
    }
    #[test]
    fn goes_back_to_places_that_were_left() {
        let mut s = stand("places");
        s.open("продажа объект");
        let first = s.app.name();
        s.app.go(s.app.doc().unwrap().0, 18, 1);
        s.open("Тест Продать");
        let there = (s.app.name(), s.line());
        assert_ne!(there.0, first);
        s.key(BACK.0, BACK.1);
        assert_eq!((s.app.name(), s.line()), (first.clone(), 18));
        s.key(AHEAD.0, AHEAD.1);
        assert_eq!((s.app.name(), s.line()), there);
        // the side button of a mouse; lines above have come
        s.app.go(s.app.project.as_ref().unwrap().file(first.as_ref().unwrap()).unwrap(), 1, 1);
        s.write("// новое\u{20}");
        s.key(CTRL, Key::Z);
        for pressed in [true, false] { s.frame(vec![In::PointerButton { pos: pos2(600.0, 300.0), button: PointerButton::Extra1, pressed, modifiers: Modifiers::NONE }]) }
        assert_eq!((s.app.name(), s.line()), there);
    }
    #[test]
    fn folds_by_keys_and_opens_by_itself() {
        let mut s = stand("folds");
        s.open("Тест Продать");
        let hidden = |s: &mut Stand| { let t = &mut s.app.doc_mut().unwrap().text; t.lines().len() - t.rows().count() };
        let line = s.line();
        s.key(CTRL_SHIFT, Key::OpenBracket);
        assert!(hidden(&mut s) > 0 && s.line() == line);
        s.key(CTRL_SHIFT, Key::CloseCurlyBracket);
        assert_eq!(hidden(&mut s), 0);
        s.key(CTRL, Key::K);
        s.key(CTRL, Key::Num0);
        let all = hidden(&mut s);
        assert!(all > 0);
        // a jump inside opens the block
        s.app.go(s.app.doc().unwrap().0, line + 1, 1);
        s.turn();
        assert!(hidden(&mut s) < all && s.line() == line + 1);
        // the panel below has the key Ctrl+J only by itself
        let below = s.app.bottom;
        s.key(CTRL, Key::K);
        s.key(CTRL, Key::J);
        assert_eq!((hidden(&mut s), s.app.bottom), (0, below));
        s.key(CTRL, Key::J);
        assert_ne!(s.app.bottom, below);
    }
    #[test]
    fn a_number_beside_a_method_says_where_it_comes_from() {
        type Numbers = Vec<(String, Rect)>;
        let mut s = stand("burden");
        s.open("продажа объект");
        s.key(CTRL, Key::Home);
        s.app.doc_mut().unwrap().text.insert("Функция Проба(Число)\n  Если Число > 1 Тогда\n    Возврат 1;\n  КонецЕсли;\nКонецФункции\n");
        s.app.edited();
        s.until(|a| a.doc().unwrap().1.checked == a.doc().unwrap().1.text.edits);
        s.turn();
        let numbers = |s: &Stand| s.ctx.data(|data| data.get_temp::<Numbers>(crate::edit::id().with("burdens"))).unwrap_or_default();
        let place = numbers(&s).into_iter().find(|(name, _)| name == "Проба").expect("the number is drawn").1.center();
        let press = |s: &mut Stand| for pressed in [true, false] {
            s.frame(vec![In::PointerMoved(place), In::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            s.turn();
        };
        let line = s.line();
        press(&mut s);
        assert_eq!(s.app.doc().unwrap().1.explained.as_deref(), Some("Проба"));
        assert_eq!(s.line(), line, "the caret stays");
        press(&mut s);
        assert_eq!(s.app.doc().unwrap().1.explained, None, "the second press hides the reasons");
        s.app.command(Cmd::Burden);
        s.turn();
        assert_eq!(numbers(&s), []);
    }
    #[test]
    fn long_lines_are_told_of_with_the_ruler() {
        let mut s = stand("wide");
        s.open("продажа объект");
        s.key(CTRL, Key::Home);
        s.app.doc_mut().unwrap().text.insert(&format!("// {}\n", "а".repeat(107)));
        s.app.edited();
        s.until(|a| a.doc().unwrap().1.checked == a.doc().unwrap().1.text.edits);
        let told = |s: &Stand| s.app.problems.iter().flatten().filter(|p| p.warn && p.text.contains("длиннее")).map(|p| (p.line, p.from)).collect::<Vec<_>>();
        assert_eq!(told(&s), []);
        s.app.command(Cmd::Wide);
        s.turn();
        s.write("100");
        s.press(Key::Enter);
        assert_eq!((s.app.sight.wide, told(&s)), (100, vec![(1, 101), (37, 100)]));
        s.app.command(Cmd::Ruler);
        assert_eq!(told(&s), []);
    }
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
    /// A click with the other button beside a line that is on the screen.
    fn beside(s: &mut Stand, line: usize) {
        let e = s.ctx.read_response(crate::edit::id()).map(|r| r.interact_rect).unwrap();
        // the first line that is seen is found by the menu that comes
        let at = |y: f32| pos2(e.left() + 12.0, y);
        let mut y = e.top() + 8.0;
        while y < e.bottom() {
            s.app.marking = None;
            for pressed in [true, false] { s.frame(vec![In::PointerMoved(at(y)), In::PointerButton { pos: at(y), button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]) }
            if s.app.marking.as_ref().is_some_and(|m| m.line == line) { return s.turn() }
            y += 8.0;
        }
        panic!("line {line} is not on the screen");
    }
    #[test]
    fn a_point_is_changed_in_the_menu_beside_its_line() {
        let mut s = stand("menu");
        s.open("продажа объект");
        s.app.point(18);
        beside(&mut s, 18);
        assert!(s.app.marking.as_ref().unwrap().set);
        s.write("Строка.Количество > ");
        s.press(Key::Enter);
        // half an expression is not taken, the window stays and says why
        assert!(s.app.marking.is_some());
        s.write("1");
        s.press(Key::Enter);
        assert!(s.app.marking.is_none());
        let mark = |s: &Stand| s.app.points.values().next().unwrap()[&18].clone();
        assert_eq!((mark(&s).when.as_str(), mark(&s).told().as_str()), ("Строка.Количество > 1", "Условие: Строка.Количество > 1"));
        // Esc leaves it as it was
        beside(&mut s, 18);
        s.write("0");
        s.press(Key::Escape);
        assert!(s.app.marking.is_none() && mark(&s).when.ends_with("> 1"));
        // a line without a point has a menu only; Shift+F9 puts a point and asks at once
        beside(&mut s, 20);
        assert!(!s.app.marking.as_ref().unwrap().set);
        s.press(Key::Escape);
        assert_eq!(s.points(), [18]);
        s.app.go(s.app.doc().unwrap().0, 20, 1);
        s.key(Modifiers::SHIFT, Key::F9);
        assert_eq!(s.points(), [18, 20]);
        assert!(s.app.marking.as_ref().is_some_and(|m| m.set && m.line == 20));
        s.press(Key::Escape);
        // points that are off are not sent
        let all = s.app.stops().points.len();
        s.app.points.values_mut().next().unwrap().get_mut(&18).unwrap().off = true;
        assert_eq!((all, s.app.stops().points.len()), (2, 1));
    }
    #[test]
    #[cfg(unix)]
    fn conditions_errors_and_the_caret_stop_a_program() {
        let mut s = stand("when");
        s.app.run = Some(program(&s, "Код.Цикл"));
        s.open("Код Цикл");
        let at = s.code().lines().position(|l| l.contains("Сумма = Сумма + Номер;")).unwrap() + 1;
        s.app.point(at);
        s.app.points.values_mut().next().unwrap().get_mut(&at).unwrap().when = "Номер = 7".into();
        s.press(Key::F5);
        s.until(|a| a.stopped() && !a.vars.is_empty());
        assert!(s.app.vars.iter().any(|v| v.name == "Номер" && v.text == "7"), "{:?}", s.app.vars);
        // the caret two lines below: the loop goes through, its point is not passed again
        s.app.go(s.app.doc().unwrap().0, at + 2, 1);
        s.key(CTRL, Key::F10);
        s.until(|a| a.stop_line() == at + 2);
        assert_eq!(s.app.stops().points.len(), 1);
        s.press(Key::F5);
        s.until(|a| a.session.is_none());
        // an error that an attempt catches
        s.app.run = Some(program(&s, "Код.Ошибки"));
        s.app.fault_text = "деление".into();
        s.key(CTRL_SHIFT, Key::E);
        assert!(s.app.faults);
        s.press(Key::F5);
        s.until(|a| a.stopped() && !a.vars.is_empty());
        assert!(s.app.fault.as_ref().is_some_and(|x| x.contains("Деление на 0")) && s.app.status.contains("Деление на 0"), "{}", s.app.status);
        assert!(s.app.vars.iter().any(|v| v.name == "НаЧто" && v.text == "0"));
        s.press(Key::F5);
        s.until(|a| a.session.is_none());
        assert!(s.app.fault.is_none() && s.app.output.iter().any(|l| l == "поймано"));
    }
    /// The middle of a line that is named so, from the right end.
    fn line_at(s: &mut Stand, path: &str) -> egui::Pos2 { s.turn(); let r = s.app.vars.place(path).unwrap_or_else(|| panic!("{path:?}: {:?}", s.app.vars)); pos2(r.left() + 40.0, r.center().y) }
    fn click(s: &mut Stand, p: egui::Pos2) { for pressed in [true, false] { s.frame(vec![In::PointerMoved(p), In::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) } }
    #[test]
    #[cfg(unix)]
    fn a_background_job_stands_its_text_is_stepped_and_its_values_open_and_change() {
        let mut s = stand("job");
        s.app.run = Some(program(&s, "Код.ВЗадании"));
        s.open("Код Пересчитать");
        let at = s.code().lines().position(|l| l.contains("Выполнить(\"Скидка = 2;")).unwrap() + 1;
        s.app.point(at);
        s.press(Key::F5);
        s.until(|a| a.stopped() && !a.vars.is_empty());
        assert_eq!((s.app.session.as_ref().unwrap().job.as_str(), s.app.stop_line()), ("Пересчёт", at));
        assert!(s.app.status.contains("Фоновое задание: Пересчёт"), "{}", s.app.status);

        // the structure opens by a click, its array by portions
        let p = line_at(&mut s, "\nДанные");
        click(&mut s, p);
        s.until(|a| a.vars.iter().any(|v| v.name == "Цена"));
        let p = line_at(&mut s, "\nДанные\nСтроки");
        click(&mut s, p);
        s.until(|a| a.vars.iter().any(|v| v.name == "[99]"));
        assert!(!s.app.vars.iter().any(|v| v.name == "[100]"));

        // F2, a value that cannot be counted, then a good one
        let p = line_at(&mut s, "\nДанные\nЦена");
        click(&mut s, p);
        s.press(Key::F2);
        s.key(CTRL, Key::A);
        s.write("НетТакой");
        s.press(Key::Enter);
        s.until(|a| a.output.last().is_some_and(|l| l.contains("НетТакой")));
        s.turn();
        s.key(CTRL, Key::A);
        s.write("50 + 5");
        s.press(Key::Enter);
        s.until(|a| a.vars.iter().any(|v| v.name == "Цена" && v.text == "55"));

        // into the text: the editor stays at the statement, what was open opens again
        s.press(Key::F11);
        s.until(|a| a.stopped() && a.vars.iter().any(|v| v.name == "[99]"));
        let l = s.app.session.as_ref().unwrap().levels.clone();
        assert_eq!((l.len(), &*l[0].method, l[0].line, s.app.stop_line()), (2, "Выполнить", 1, at));
        assert!(s.app.status.contains("Выполнить, строка 1"), "{}", s.app.status);
        s.press(Key::F5);
        s.until(|a| a.session.is_none());
        assert!(["цена 53", "задание: Завершено"].iter().all(|t| s.app.output.iter().any(|l| l == t)), "{:?}", s.app.output);
    }
    #[cfg(unix)]
    #[test]
    fn a_program_is_measured_and_its_numbers_stand_beside_the_code() {
        use crate::tempo::{Act, Place, State, Why};
        let mut s = stand("tempo");
        s.app.run = Some(program(&s, "Код.Цикл"));
        s.app.command(Cmd::Measure);
        assert_eq!(s.app.tempo.state, State::Asked);
        s.until(|a| a.tempo.board().is_some() && a.session.is_none());
        assert!(matches!(s.app.pages[s.app.cur], Page::Tempo) && s.app.tempo.state == State::Off, "{}", s.app.status);
        let b = s.app.tempo.board().unwrap().clone();
        assert!(b.methods.iter().any(|x| x.name == "Код.Цикл" && x.times == 1), "{:?}", b.methods);
        for t in [crate::tempo::Tab::Lines, crate::tempo::Tab::Queries, crate::tempo::Tab::Flame, crate::tempo::Tab::Methods] { s.app.tempo.tab = t; s.turn(); }

        // the line of the loop, by the search and Enter
        s.key(CTRL, Key::F);
        s.write("цикл");
        s.press(Key::Enter);
        assert_eq!(s.code().lines().nth(s.line() - 1).unwrap(), "Процедура Цикл() Экспорт", "{}", s.app.status);
        let line = s.line() + 3;
        let side = |s: &mut Stand| s.app.numbers().map(|(b, k)| b.beside[k].sides[line - 1]);
        assert_eq!(side(&mut s).map(|x| (x.times, x.run)), Some((10, Some(true))));
        // typed: they are gone; taken back: they are here; Esc takes them away
        s.write(" ");
        assert_eq!(side(&mut s), None);
        s.key(CTRL, Key::Z);
        assert!(side(&mut s).is_some());
        s.press(Key::Escape);
        assert!(side(&mut s).is_none() && !s.app.tempo.beside);
        s.app.command(Cmd::Numbers);
        assert!(side(&mut s).is_some());

        // a second one is compared with the first
        s.app.command(Cmd::Measure);
        s.until(|a| a.session.is_none() && a.tempo.state == State::Off && matches!(a.pages[a.cur], Page::Tempo) && !std::sync::Arc::ptr_eq(a.tempo.board().unwrap(), &b));
        let copy = s.dir.join("a.json");
        b.data.save(&copy).unwrap();
        s.app.tempo.news.0.send(crate::tempo::Got::Board(Box::new(crate::tempo::Board::new(registr::profile::Data::load(&copy).unwrap())), Why::Against)).unwrap();
        s.until(|a| a.tempo.compares());
        s.turn();
        s.press(Key::Escape);
        assert!(!s.app.tempo.compares());
        s.app.tempo_act(Act::Go(Place { module: "ОбщийМодуль.Нет".into(), ..Place::default() }));
        assert!(s.app.status.contains("ОбщийМодуль.Нет"));
    }
    #[cfg(unix)]
    #[test]
    fn a_program_that_is_stopped_gives_its_measurement_first() {
        use crate::tempo::State;
        let mut s = stand("tempo_stop");
        s.app.run = Some(program(&s, "Код.Цикл"));
        s.open("Код");
        let line = s.code().lines().position(|l| l.contains("Сумма = Сумма + Номер;")).unwrap() + 1;
        s.app.go(s.app.project.as_ref().unwrap().file("ОбщийМодуль.Код").unwrap(), line, 1);
        s.app.point(line);
        s.app.command(Cmd::Measure);
        s.until(|a| a.stopped());
        assert_eq!(s.app.tempo.state, State::On);
        s.app.command(Cmd::Stop);
        s.until(|a| a.session.is_none() && a.tempo.board().is_some());
        assert_eq!(s.app.tempo.board().unwrap().beside[0].sides[line - 1].times, 1);
    }
    #[test]
    fn modules_of_forms_stand_under_their_names() {
        let mut s = stand_of("forms", "../examples/savdo");
        s.open("реализация форма");
        assert_eq!(s.app.name().unwrap(), "Документ.Реализация.Форма.ФормаДокумента");
        assert_eq!(s.app.title(s.app.cur).1, "Реализация: форма ФормаДокумента");
        let p = s.app.project.clone().unwrap();
        let f = p.file("ОбщаяФорма.РабочийСтолРуководителя").unwrap();
        assert_eq!((p.above(f), p.files[f].common()), (vec!["Общие формы".to_string()], false));
        s.app.go(f, 1, 1);
        assert!(s.app.tree.iter().any(|n| n.label == "РабочийСтолРуководителя" && n.depth == 1));
        assert!(p.exports(&s.app.methods).keys().all(|k| !k.contains("форм")));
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
        let ctx = s.ctx.clone();
        s.until(|_| ctx.memory(|m| m.focused()).is_some());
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
    /// Presses and pulls a block of the map with the pointer.
    fn hand(s: &mut Stand, name: &str, by: Vec2) {
        let m = s.app.scheme().unwrap();
        let (k, id) = (m.route.points.iter().position(|p| p.name == name).unwrap(), m.paper());
        let c = s.ctx.read_response(crate::flow::block_id(id, &m.route.points[k])).unwrap().rect.center();
        let button = |pos, pressed| In::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        s.frame(vec![In::PointerMoved(c)]);
        s.frame(vec![button(c, true)]);
        if by != Vec2::ZERO { for n in 1..=4 { s.frame(vec![In::PointerMoved(c + by * (n as f32 / 4.0))]) } }
        s.frame(vec![button(c + by, false)]);
        s.turn();
    }
    fn words(s: &mut Stand) -> Vec<String> { let r = &s.app.scheme().unwrap().route; let mut v: Vec<String> = r.lines.iter().map(|l| format!("{} {}", r.points[l.from].name, r.points[l.to].name)).collect(); v.sort(); v }
    #[test]
    fn a_map_is_drawn_from_nothing() {
        use registr::route::Step;
        let mut s = stand_of("scheme", "../tests/route");
        let (map, module) = (s.dir.join("cfg/BusinessProcesses/Продажа/Ext/Flowchart.xml"), s.dir.join("cfg/BusinessProcesses/Продажа/Ext/ObjectModule.bsl"));
        std::fs::remove_file(&map).unwrap();
        let o = s.app.project.as_ref().unwrap().cfg.find(Kind::Process, "продажа").unwrap();
        // the node under the process
        s.app.unfold("Бизнес-процессы");
        s.app.unfold("БизнесПроцесс.Продажа");
        let n = s.app.tree.iter().find(|n| n.what == What::Scheme(o)).unwrap().clone();
        s.app.click(&n);
        s.turn();
        assert!(!s.app.pages[0].dirty() && s.app.title(0).1 == "Продажа: карта маршрута" && s.app.scheme().unwrap().unfinished() == 0);
        s.app.scheme().unwrap().add(Step::Task);
        s.app.scheme().unwrap().add(Step::Condition);
        s.app.scheme().unwrap().add(Step::Task);
        s.turn();
        assert_eq!(words(&mut s), ["Действие1 Условие1", "Старт Действие1", "Условие1 Действие2", "Условие1 Завершение"]);
        // arrows and the pointer move by the grid, undo takes a walk of steps back at once
        let at = |s: &mut Stand, n: &str| s.app.scheme().unwrap().route.points.iter().find(|p| p.name == n).unwrap().at;
        let was = at(&mut s, "Действие2");
        for k in [Key::ArrowRight, Key::ArrowRight, Key::ArrowDown] { s.press(k) }
        assert_eq!(at(&mut s, "Действие2")[..2], [was[0] + 40, was[1] + 20]);
        s.key(CTRL, Key::Z);
        assert_eq!(at(&mut s, "Действие2"), was);
        s.key(CTRL, Key::Y);
        s.key(CTRL, Key::Z);
        hand(&mut s, "Действие2", vec2(3.0, 2.0));
        assert_eq!(at(&mut s, "Действие2"), was);
        let z = s.app.scheme().unwrap().canvas.scale();
        hand(&mut s, "Действие2", vec2(58.0, 41.0) * z);
        assert_eq!(at(&mut s, "Действие2")[..2], [was[0] + 60, was[1] + 40]);
        // a press chooses, Delete takes the block with its lines
        hand(&mut s, "Действие2", Vec2::ZERO);
        s.press(Key::Delete);
        assert_eq!(words(&mut s).len(), 3);
        s.key(CTRL, Key::Z);
        assert_eq!(words(&mut s).len(), 4);
        // what is typed into a field comes with a press on another block, and with saving
        hand(&mut s, "Действие1", Vec2::ZERO);
        let id = s.app.scheme().unwrap().id("title");
        s.ctx.memory_mut(|m| m.request_focus(id));
        s.turn();
        s.key(CTRL, Key::A);
        s.write("Проверить цену");
        hand(&mut s, "Действие2", Vec2::ZERO);
        let m = s.app.scheme().unwrap();
        assert!(m.route.points.iter().any(|p| p.name == "Действие1" && p.title == "Проверить цену") && m.chosen().is_some_and(|k| m.route.points[k].name == "Действие2"));
        let id = m.id("title");
        s.ctx.memory_mut(|m| m.request_focus(id));
        s.turn();
        s.key(CTRL, Key::A);
        s.write("Директор");
        s.key(CTRL, Key::S);
        s.until(|a| !a.reading && a.status.starts_with("Сохранено"));
        assert!(std::fs::read_to_string(&map).unwrap().contains("<v8:content>Директор</v8:content>") && !s.app.pages[0].dirty());
        let code = std::fs::read_to_string(&module).unwrap();
        // the wish to write code makes the procedure and shows it; both texts are one
        hand(&mut s, "Условие1", Vec2::ZERO);
        assert!(s.app.scheme().unwrap().unfinished() == 3, "{:?}", s.app.scheme().unwrap().faults);
        s.app.scheme().unwrap().test_condition("Результат = Сумма > 10000000;");
        s.turn();
        assert!(s.app.scheme().unwrap().code_dirty() && std::fs::read_to_string(&module).unwrap() == code);
        let Some((What::Module(f), ..)) = s.app.beside() else { panic!() };
        s.app.go(f, 0, 0);
        s.turn();
        assert!(s.code().contains("Процедура Условие1ПроверкаУсловия(ТочкаМаршрутаБизнесПроцесса, Результат)\n\tРезультат = Сумма > 10000000;\nКонецПроцедуры") && s.app.doc().unwrap().1.dirty && s.app.beside().is_none());
        // changed there, it is seen here; undone here, it goes there
        let at = s.code().split('\n').position(|l| l.contains("Сумма > 10000000")).unwrap();
        s.app.doc_mut().unwrap().text.go(at + 1, 1);
        s.write("\t");
        s.app.go_scheme(o);
        s.turn();
        assert!(s.app.scheme().unwrap().code.text.contains("\n\t\tРезультат = Сумма > 10000000;"));
        s.app.save_all();
        s.until(|a| !a.reading && a.status.starts_with("Сохранено"));
        assert!(std::fs::read_to_string(&module).unwrap().contains("Сумма > 10000000") && !s.app.pages.iter().any(|p| p.dirty()));
        // all of it is drawn for every block, in both themes and in a narrow window
        for dark in [true, false] { s.app.dark = dark; for n in ["Старт", "Действие1", "Условие1", "Завершение"] { hand(&mut s, n, Vec2::ZERO) } }
    }
    /// Every kind of block of a big map is shown with its panel; what cannot be done is said.
    #[test]
    fn panels_of_all_blocks() {
        let mut s = stand_of("panels", "../tests/route");
        let o = s.app.project.as_ref().unwrap().cfg.find(Kind::Process, "продажа").unwrap();
        s.app.go_scheme(o);
        s.turn();
        for k in 0..14 { s.app.scheme().unwrap().choose(k); s.turn() }
        let m = s.app.scheme().unwrap();
        assert!(!m.dirty() && m.faults.iter().all(|f| f.1.contains("кто выполняет")), "{:?}", m.faults);
        // the verdict is pressed: the first block that is not finished
        s.app.scheme().unwrap().on = None;
        s.turn();
        s.app.project.clone().unwrap();
        for lang in ["uz", "en"] { registr::tr::within(lang, || s.turn()) }
        // closed without saving, the map asks
        s.app.scheme().unwrap().add(registr::route::Step::Join);
        s.key(CTRL, Key::W);
        assert!(s.app.question().unwrap().0.contains("карта маршрута"));
        s.app.answer(Some(false));
        assert!(s.app.pages.is_empty());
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
        assert!(d.text.text().contains("СУММА(РеализацияТовары.Штук) КАК Количество") && !d.dirty);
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
    fn f1_opens_the_card_of_a_word_and_puts_a_call_back() {
        let mut s = stand("book");
        s.open("Тест Продать");
        let typed = |s: &mut Stand, t: &str| { let d = s.app.doc_mut().unwrap(); d.text.act(Do::All, false); d.text.insert(t); s.app.edited(); s.app.complete.rows.clear(); s.app.focus = Some("code"); s.turn() };
        typed(&mut s, "Процедура А()\n\tЧасти = СтрРазделить(\"а,б\", \",\");\n\t\nКонецПроцедуры");
        s.app.doc_mut().unwrap().text.go(2, 13);
        s.press(Key::F1);
        assert!(s.app.book.panel.open && s.app.book.panel.inside);
        // an example goes under the line, with the indent of the module
        let was = s.code();
        s.app.doc_mut().unwrap().text.go(3, 2);
        s.key(CTRL, Key::Enter);
        assert_eq!(s.app.doc().unwrap().1.text.lines()[2], "\tСтрРазделить(Строка, Разделитель)");
        assert_eq!(s.app.doc().unwrap().1.text.selected(), "Строка");
        s.key(CTRL, Key::Z);
        assert_eq!(s.code(), was);
        // the way is by the keyboard only: a word is sought, Enter opens it, Esc closes the panel
        s.press(Key::F1);
        s.write("таблицазначений.свер");
        s.press(Key::Enter);
        s.key(CTRL, Key::Enter);
        assert!(s.app.doc().unwrap().1.text.lines()[2].contains("ТаблицаЗначений.Свернуть("), "{}", s.code());
        s.press(Key::F1);
        s.press(Key::Escape);
        assert!(!s.app.book.panel.open);
        assert_eq!(s.app.focus.or(Some("code")), Some("code"));
    }
    #[test]
    fn a_hint_follows_the_call_that_is_written() {
        let mut s = stand("hint");
        s.open("Тест Продать");
        s.key(CTRL, Key::End);
        s.press(Key::Enter);
        let arg = |s: &Stand| s.app.book.seen();
        s.write("А = СтрРазделить(");
        assert_eq!(arg(&s), Some(("СтрРазделить".into(), 0)));
        s.write("Б, ");
        assert_eq!(arg(&s), Some(("СтрРазделить".into(), 1)));
        s.write("СокрЛП(");
        assert_eq!(arg(&s), Some(("СокрЛП".into(), 0)));
        s.write("В)");
        assert_eq!(arg(&s), Some(("СтрРазделить".into(), 1)));
        // Esc closes it for this call and leaves the keyboard in the code
        s.press(Key::Escape);
        assert_eq!(arg(&s), None);
        s.write(", 1");
        assert_eq!(arg(&s), None);
        s.key(CTRL_SHIFT, Key::Space);
        assert_eq!(arg(&s), Some(("СтрРазделить".into(), 2)));
        s.write(")");
        assert_eq!(arg(&s), None);
        assert!(s.code().ends_with("А = СтрРазделить(Б, СокрЛП(В), 1)"));
        // a type that the text tells: its methods are offered with descriptions
        s.write(";");
        s.press(Key::Enter);
        s.write("М = Новый Массив;");
        s.press(Key::Enter);
        s.write("М.");
        assert!(s.app.complete.rows.iter().any(|r| r.0 == "Вставить" && !r.1.is_empty()), "{:?}", s.app.complete.rows);
        s.write("Вставить(1,");
        assert_eq!(arg(&s), Some(("Вставить".into(), 1)));
    }
    #[test]
    fn draws_everything() {
        let mut s = stand("draw");
        let n = s.app.project.as_ref().unwrap().cfg.objects.len();
        for dark in [true, false] {
            s.app.dark = dark;
            for o in 0..n { s.app.go_object(o); s.turn() }
            for side in [None, Some(Side::Tree), Some(Side::Find), Some(Side::Git)] { for b in [None, Some(Bottom::Problems), Some(Bottom::Output), Some(Bottom::Debug), Some(Bottom::Usages)] { (s.app.side, s.app.bottom) = (side, b); s.turn() } }
            for (n, (_, e)) in crate::call::BOOK.iter().enumerate() { for member in std::iter::once(None).chain((0..e.members.len().min(1)).map(Some)) { s.app.show_spot(n, member); s.frame(vec![]) } }
            s.app.press_reference();
            for t in ["", ">", ":5", "@", "/если", "нет такого"] { s.app.show_palette(t.into()); s.turn(); s.press(Key::Escape); assert!(!s.app.palette.open) }
        }
        let _ = egui::Id::NULL;
    }
}
