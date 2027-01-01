//! Runs modules: calls, statements, properties and methods of objects, writing and posting.
use crate::text::Text;
use crate::db::{self, Db, Sql, R};
use crate::lexer::Sym;
use crate::meta::{Config, Field, Kind, MetaObj, Role, Ty};
use crate::objects::*;
use crate::query::access;
use crate::outline;
use crate::parser::{parse_code, parse_expr, Args, Spot, Expr, Method, Module, Op, St, Stmt};
use crate::value::{self, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// An exception of the language.
#[derive(Debug, Clone)]
pub struct Exc(Box<Fault>);
/// What an exception holds: it is not often there, and a result with it should not be long.
#[derive(Debug, Clone)]
pub struct Fault { pub text: String, pub place: String, pub(crate) more: Option<Box<crate::errors::More>> }
impl std::ops::Deref for Exc { type Target = Fault; fn deref(&self) -> &Fault { &self.0 } }
impl std::ops::DerefMut for Exc { fn deref_mut(&mut self) -> &mut Fault { &mut self.0 } }
impl Exc {
    /// Another way of a function to say that it has nothing to say.
    pub(crate) fn nothing() -> Exc { Exc(Box::new(Fault { text: String::new(), place: "\0".into(), more: None })) }
}
impl From<String> for Exc { #[cold] fn from(text: String) -> Exc { Exc(Box::new(Fault { text, place: String::new(), more: None })) } }
impl From<&str> for Exc { fn from(t: &str) -> Exc { t.to_string().into() } }
impl std::fmt::Display for Exc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.place.is_empty() { write!(f, "{}", self.text)? } else { write!(f, "{{{}}}: {}", self.place, self.text)? }
        if let Some(c) = self.cause() { write!(f, "\nпо причине:\n{c}")? }
        Ok(())
    }
}
pub type Res<T = Value> = Result<T, Exc>;
/// `Return`: the value is in `Frame::ret`.
#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Flow { Next, Break, Continue, Return }

/// `locals` are variables of the method and then `more`, those of the text that `Выполнить` runs; `code` is the line of that `Выполнить`.
pub(crate) struct Frame { pub module: Rc<Module>, pub method: Option<Rc<Method>>, pub locals: Vec<Value>, pub more: Vec<Sym>, pub code: Option<u32>, pub this: Option<Rc<Obj>>, pub error: Option<Exc>, /** What `Возврат` gives. */ pub ret: Value, /** Parameters that stand for a property of an object: the slot, the object, the property. */ pub links: Vec<Link> }
/// A parameter that a caller gave as `Объект.Свойство`: the two are one place.
pub(crate) type Link = (usize, Value, Sym);
impl Frame {
    pub fn new(module: Rc<Module>, method: Option<Rc<Method>>, locals: Vec<Value>, this: Option<Rc<Obj>>) -> Frame { Frame { module, method, locals, more: vec![], code: None, this, error: None, ret: Value::Undefined, links: vec![] } }
    pub(crate) fn names(&self) -> Vec<Sym> { self.method.iter().flat_map(|m| m.locals.iter()).chain(&self.more).cloned().collect() }
}

/// An expression that may be counted twice: it calls nothing.
fn plain(x: &Expr) -> bool { match x { Expr::Local(_) | Expr::Name(_) | Expr::Const(_) => true, Expr::Prop(o, _) => plain(o), Expr::Index(o, i) => plain(o) && plain(i), _ => false } }

#[derive(Default)]
pub(crate) struct Temps { pub next: Cell<usize>, pub gone: crate::query::Gone }

pub struct Interp {
    /// Sessions of one program share it.
    pub cfg: std::sync::Arc<Config>,
    pub db: Db,
    /// Forms are only drawn here, see `form_design.rs`: no module runs and references have texts of a sample.
    pub(crate) drawn: Cell<bool>,
    /// What the next query gives of its rows; taken away by a query that can do it.
    pub(crate) window: Cell<Option<crate::query::Window>>,
    /// Business processes that go along their maps just now, and points whose last task was executed meanwhile.
    pub(crate) leading: RefCell<Vec<([u8; 16], Vec<usize>)>>,
    /// Where the next query gives its rows in parts.
    pub(crate) sink: RefCell<Option<crate::query::Sink>>,
    /// Whether that query could.
    pub(crate) parted: Cell<bool>,
    modules: RefCell<Vec<Option<Rc<Module>>>>,
    objects: RefCell<crate::fast::Map<usize, Option<Rc<Module>>>>,
    managers: RefCell<crate::fast::Map<usize, Option<Rc<Module>>>>,
    module_index: crate::fast::Map<Text, usize>,
    pub(crate) known: crate::quick::Known,
    spare: crate::quick::Spare,
    #[allow(dead_code)] // writes when it goes
    profile: crate::profile::Session,
    #[allow(dead_code)] // the same
    outlines: outline::Session,
    pub messages: RefCell<Vec<String>>,
    /// `ПоказатьОповещениеПользователя`: what goes away by itself and stops nobody.
    pub notices: RefCell<Vec<String>>,
    /// Fields that messages are about; a window takes them.
    pub marks: RefCell<Vec<Mark>>,
    /// Descriptions of forms that were read, forms on the screen, and what modules want from the window.
    pub(crate) forms: RefCell<HashMap<std::path::PathBuf, Rc<crate::form::Def>>>,
    pub opened: RefCell<Vec<Rc<Obj>>>,
    pub asks: RefCell<Vec<crate::form::Ask>>,
    /// `ИсторияРаботыПользователя` of this visit: links with dates, the last first.
    pub(crate) seen: RefCell<Vec<(String, i64)>>,
    /// `ЗаписьИсторииДанных` of objects that were asked for it.
    told: RefCell<Vec<(std::rc::Weak<Obj>, Value)>>,
    /// The dialog of the system for `ДиалогВыбораФайла.Выбрать()`, which waits for its answer. The window gives it.
    pub picks: Cell<Option<fn(crate::later::Files) -> Vec<String>>>,
    /// Where `Напечатать` sends pages.
    pub spool: RefCell<crate::printer::Spool>,
    /// Templates that were read.
    pub(crate) sheets: RefCell<HashMap<std::path::PathBuf, Rc<crate::sheet::Data>>>,
    /// Open `НачатьТранзакцию`, and whether a nested one was cancelled.
    pub trans: Cell<(u32, bool)>,
    links: RefCell<Vec<Link>>,
    pub(crate) depth: Cell<u32>,
    pub(crate) modes: crate::modes::Modes,
    /// Session parameters that are set, by the name in lower case.
    pub(crate) session: RefCell<HashMap<String, Value>>,
    session_module: RefCell<Option<Option<Rc<Module>>>>,
    /// The studio on the other end of `REGISTR_DEBUG`.
    pub(crate) debug: Option<crate::debug::Runtime>,
    /// Background jobs of the base, and the temporary storage of this session.
    pub(crate) jobs: crate::jobs::Here,
    /// `Журнал регистрации`, and who speaks in it.
    pub(crate) journal: crate::journal::Here,
    /// What people use, see `usage.rs`.
    pub(crate) usage: crate::usage::Here,
    /// Files of the configuration that modules have asked about.
    /// The language of the window this session works in, when the configuration has it.
    pub(crate) tongue: RefCell<String>,
    pub(crate) described: crate::meta_xml::Cache,
    /// What modules want to be written above the main window.
    pub(crate) caption: crate::system::Caption,
    /// Temporary tables of managers: the number of the next one, those to be dropped.
    pub(crate) temps: Temps,
    /// Temporary files of the session.
    pub(crate) drafts: crate::files::Drafts,
    /// What a window wants of the next report.
    pub(crate) extra: RefCell<crate::dcs_run::Extra>,
    /// The user and his rights.
    pub(crate) access: crate::rights::Access,
    /// `УстановитьЧасовойПоясСеанса`; empty: the zone of this computer.
    pub(crate) zone: RefCell<String>,
    /// How others see this session, and what it keeps from them.
    pub(crate) seat: RefCell<Option<crate::sessions::Seat>>,
    pub(crate) holds: Rc<crate::holds::Holds>,
    /// What devices have said and a form has not heard yet.
    pub(crate) ears: crate::scan::Ears,
    /// What the second screen shows to the customer.
    pub(crate) customer: RefCell<Option<crate::customer::Bill>>,
    /// Kinds of things whose texts their modules are giving now.
    pub(crate) telling: RefCell<Vec<usize>>,
    /// `ФабрикаXDTO`: packages are read when somebody asks for them.
    pub(crate) xdto: RefCell<Option<Rc<crate::schema::Factory>>>,
}
const EVENTS_DEPTH: u32 = 400;

/// Types whose names people read as several words.
const TYPES: [(&str, &str); 23] = [
    ("хранилищезначения", "Хранилище значения"), ("последовательныйпорт", "Последовательный порт"), ("принтерчеков", "Принтер чеков"), ("принтерэтикеток", "Принтер этикеток"), ("чтениетекста", "Чтение текста"), ("записьтекста", "Запись текста"),
    ("фиксированныймассив", "Фиксированный массив"), ("фиксированнаяструктура", "Фиксированная структура"), ("фиксированноесоответствие", "Фиксированное соответствие"),
    ("таблицазначений", "Таблица значений"), ("деревозначений", "Дерево значений"), ("списокзначений", "Список значений"), ("строкатаблицызначений", "Строка таблицы значений"),
    ("табличныйдокумент", "Табличный документ"), ("текстовыйдокумент", "Текстовый документ"), ("уникальныйидентификатор", "Уникальный идентификатор"), ("двоичныеданные", "Двоичные данные"),
    ("результатзапроса", "Результат запроса"), ("моментвремени", "Момент времени"), ("описаниетипов", "Описание типов"), ("хранилищезначения", "Хранилище значения"), ("стандартныйпериод", "Стандартный период"), ("сообщениепользователю", "Сообщение пользователю"),
];
impl Interp {
    /// In a base with users: for the one that `REGISTR_USER` and `REGISTR_PASSWORD` name.
    pub fn open(root: &std::path::Path, db_path: &str) -> R<Interp> { Self::open_as(root, db_path, crate::users::Login::Env) }
    pub fn open_as(root: &std::path::Path, db_path: &str, who: crate::users::Login) -> R<Interp> { Self::entered(Self::prepare(root, db_path)?, who) }
    /// For work on the base before the program itself opens it. The studio waits for one program only: this one does not go to it.
    pub(crate) fn open_unseen(root: &std::path::Path, db_path: &str, who: crate::users::Login) -> R<Interp> { Self::entered(Self::prepare_for(root, db_path, None)?, who) }
    fn entered(i: Interp, who: crate::users::Login) -> R<Interp> {
        i.sign_in(who)?;
        i.journal_opened();
        i.speak()
    }
    /// The texts of the configuration in the language of this session.
    pub(crate) fn speak(mut self) -> R<Interp> {
        self.tell_extensions();
        self.speak_again()?;
        Ok(self)
    }
    /// The same after the window has chosen another language. Forms that are open keep the texts they have.
    pub fn speak_again(&mut self) -> R<()> {
        let of_window = crate::tr::chosen().filter(|code| crate::metadata::language(&self.cfg.root, code).is_some()).unwrap_or_default();
        self.tongue.replace(of_window.into());
        let wanted = self.lang();
        if wanted.eq_ignore_ascii_case(self.cfg.tongue()) || crate::metadata::language(&self.cfg.root, &wanted).is_none() { return Ok(()) }
        let cfg = crate::meta::load_in(&self.cfg.root, &wanted)?;
        // forms and descriptions that were read on the way in have the texts of the main language
        // which extensions work without the safe mode is known from the base, not from the files
        let cfg = Config { extended: self.cfg.extended.clone(), ..cfg };
        (self.cfg, self.described, self.forms, self.sheets) = (std::sync::Arc::new(cfg), Default::default(), Default::default(), Default::default());
        Ok(())
    }
    /// A base with its tables, open for nobody yet: `sign_in` says for whom. The window of entry keeps it while a person types.
    pub(crate) fn prepare(root: &std::path::Path, db_path: &str) -> R<Interp> { Self::prepare_for(root, db_path, Some(crate::debug::Runtime::from_env)) }
    fn prepare_for(root: &std::path::Path, db_path: &str, studio: Option<fn() -> R<Option<crate::debug::Runtime>>>) -> R<Interp> {
        let db_path = &*crate::keep::place(db_path);
        // a configuration that does not read leaves no empty base behind
        let first = if db_path.contains("://") || std::path::Path::new(db_path).is_file() { None } else { Some(crate::ext::applied(root).map_or(root.into(), |a| a.origin)) };
        let first = first.map(|r: std::path::PathBuf| crate::meta::load(&r)).transpose()?;
        let c = Db::open(db_path)?;
        let cfg = match first { Some(x) => x, None => crate::ext::config(root, &c)? };
        crate::fast::tidy();
        let new = !c.is_pg() && matches!(c.rows("SELECT count(*) FROM sqlite_master WHERE type = 'table'", &[])?.first().map(|r| &r[..]), Some([db::Sql::Int(0)]));
        let plan = crate::shape::plan(&c, &cfg)?;
        let moves = plan.moves();
        let origin = crate::origin::Origin::of(&c)?;
        origin.admit()?;
        let is_older = !new && (origin.is_older() || origin.is_unsorted());
        // data that are rewritten must have a copy; for a new release that only adds, a full disk does not keep people from their work
        let copied = if moves { crate::shape::backup(&c, db_path).map(|_| ()) } else if is_older { crate::origin::copy_before_update(&c, db_path) } else { Ok(()) };
        if moves { copied.clone()? }
        if !new && origin.is_unsorted() { crate::resort::texts(&c)? }
        c.atomic(|| { c.lock("migrate")?; db::migrate_by(&c, &cfg, crate::shape::plan_again(&c, &cfg, plan)?)?; if new || is_older { crate::origin::note(&c)? } crate::journal::number(&c, db_path, new) })?;
        let i = Interp::around(std::sync::Arc::new(cfg), c, crate::jobs::Here::new(db_path), studio.map_or(Ok(None), |ask| ask())?);
        i.atomic(|| i.first_rows(false)).map_err(|x| x.to_string())?;
        i.patience()?;
        if moves { i.journal_note("_$InfoBase$_.DBConfigUpdate", String::new(), String::new()) }
        if let Err(reason) = copied { i.journal_note("_$InfoBase$_.DBConfigUpdate", format!("Копия базы перед обновлением не сделана: {reason}"), String::new()) }
        Ok(i)
    }
    /// A session of a base that has its tables.
    pub(crate) fn around(cfg: std::sync::Arc<Config>, db: Db, jobs: crate::jobs::Here, debug: Option<crate::debug::Runtime>) -> Interp {
        let module_index = cfg.modules.iter().enumerate().map(|(i, m)| (m.0.to_lowercase().into(), i)).collect();
        let zone = RefCell::new(crate::words::zone_of(&db));
        let i = Interp { cfg, db, drawn: Cell::new(false), leading: Default::default(), picks: Cell::new(None), seen: Default::default(), told: Default::default(), journal: crate::journal::Here::new(jobs.file()), usage: crate::usage::Here::new(jobs.file()), caption: Default::default(), described: Default::default(), tongue: Default::default(), spool: Default::default(), window: Cell::new(None), sink: Default::default(), parted: Cell::new(false), jobs, debug, links: Default::default(), temps: Default::default(), drafts: Default::default(), extra: Default::default(), access: Default::default(), zone, seat: Default::default(), holds: Default::default(), ears: Default::default(), customer: Default::default(), telling: Default::default(), xdto: Default::default(), forms: Default::default(), opened: Default::default(), asks: Default::default(), sheets: Default::default(), session: Default::default(), session_module: Default::default(), known: Default::default(), spare: Default::default(), profile: Default::default(), outlines: Default::default(), modules: Default::default(), objects: Default::default(), managers: Default::default(), module_index, messages: Default::default(), notices: Default::default(), marks: Default::default(), trans: Cell::new((0, false)), depth: Cell::new(0), modes: Default::default() };
        i.watch_extensions();
        i
    }
    /// Twenty seconds, as in 1C; other programs may be busy with the tables longer only while a base opens.
    pub(crate) fn patience(&self) -> R<()> {
        self.db.wait(std::env::var("REGISTR_LOCK_WAIT").ok().and_then(|s| s.parse::<u32>().ok()).map_or(20_000, |s| s.saturating_mul(1000)))
    }
    /// `УстановкаПараметровСеанса` of the session module.
    pub(crate) fn set_session(&self, name: &str) -> Res<()> {
        if self.session_module.borrow().is_none() {
            let m = outline::module("МодульСеанса", &self.cfg.root.join("Ext/SessionModule.bsl"), &HashSet::new()).map_err(|x| format!("МодульСеанса: {x}"))?;
            *self.session_module.borrow_mut() = Some((!m.methods.is_empty()).then(|| Rc::new(m)));
        }
        let m = self.session_module.borrow().clone().flatten();
        let Some(m) = m.filter(|m| m.method("установкапараметровсеанса").is_some()) else { return Ok(()) };
        let names = Value::obj(Obj::Array(RefCell::new(vec![Value::str(name)])));
        // a query that is only checked may be the first to ask for a parameter: the module needs real rows
        let dry = self.db.dry.replace(false);
        let r = self.freely(|| self.call_module(m, "установкапараметровсеанса", &mut vec![names], None)).map(|_| ());
        self.db.dry.set(dry);
        r
    }
    pub(crate) fn module(&self, i: usize) -> Res<Rc<Module>> {
        if let Some(Some(m)) = self.modules.borrow().get(i) { return Ok(m.clone()); }
        let (name, path, _) = &self.cfg.modules[i];
        let seen = self.app_names();
        let ctx: HashSet<Text> = if !seen.is_empty() && self.flag("CommonModules", name, "ClientManagedApplication") { seen.iter().cloned().collect() } else { HashSet::new() };
        let m = Rc::new(outline::module(&format!("ОбщийМодуль.{name}"), path, &ctx).map_err(|x| format!("ОбщийМодуль.{name}: {x}"))?);
        { let mut all = self.modules.borrow_mut(); if all.len() <= i { all.resize(self.cfg.modules.len(), None) } all[i] = Some(m.clone()); }
        Ok(m)
    }
    pub(crate) fn meta_module(&self, i: usize, manager: bool) -> Res<Option<Rc<Module>>> {
        if self.drawn.get() { return Ok(None) }
        let cache = if manager { &self.managers } else { &self.objects };
        if let Some(m) = cache.borrow().get(&i) { return Ok(m.clone()); }
        let o = &self.cfg.objects[i];
        let file = if manager { "ManagerModule" } else if o.kind.register() { "RecordSetModule" } else if o.kind == Kind::Constant { "ValueManagerModule" } else { "ObjectModule" };
        let mut ctx: HashSet<Text> = ["этотобъект", "движения", "дополнительныесвойства", "обменданными", "thisobject"].map(Text::from).into();
        // reports and processors keep nothing, so these are plain variables of theirs
        if matches!(o.kind, Kind::Report | Kind::Processor) { for n in ["движения", "дополнительныесвойства", "обменданными"] { ctx.remove(n); } }
        if o.kind == Kind::Report { ctx.extend(["схемакомпоновкиданных", "datacompositionschema"].map(Text::from)) }
        // a manager has none of what an object has
        if manager { ctx = ["этотобъект", "thisobject"].map(Text::from).into() } else if o.kind.register() { ctx.insert("отбор".into()); } else { ctx.extend(o.fields.iter().map(|f| Text::from(&*f.low)).chain(o.tabs.iter().map(|t| Text::from(&*t.low)))); if o.field("имяпредопределенныхданных").is_some() || matches!(o.kind, Kind::Catalog | Kind::Chart | Kind::Accounts | Kind::CalcTypes) { ctx.extend(["предопределенный", "predefined"].map(Text::from)) } }
        let name = format!("{}.{}.{file}", o.word(), o.name);
        let m = outline::module(&name, &o.dir.join(format!("Ext/{file}.bsl")), &ctx).map_err(|x| format!("{name}: {x}"))?;
        let m = if m.methods.is_empty() && m.body.is_empty() && m.vars.is_empty() { None } else { Some(Rc::new(m)) };
        cache.borrow_mut().insert(i, m.clone());
        Ok(m)
    }

    /// `Модуль.Метод` from outside.
    pub fn call_export(&self, path: &str, mut args: Vec<Value>) -> Res { self.call_handler(path, &mut args) }
    /// The same, and the caller gets back the parameters that go by reference.
    pub(crate) fn call_handler(&self, path: &str, args: &mut Vec<Value>) -> Res {
        let (m, f) = path.split_once('.').ok_or("нужно Модуль.Метод")?;
        let i = *self.module_index.get(&*crate::fast::low(m)).ok_or(format!("Модуль «{m}» не найден"))?;
        self.call_module(self.module(i)?, &crate::fast::low(f), args, None)
    }
    /// How many parameters `Модуль.Метод` takes.
    pub(crate) fn params_of(&self, path: &str) -> Res<usize> {
        let (m, f) = path.split_once('.').ok_or("нужно Модуль.Метод")?;
        let i = *self.module_index.get(&*crate::fast::low(m)).ok_or(format!("Модуль «{m}» не найден"))?;
        Ok(self.module(i)?.method(&crate::fast::low(f)).ok_or_else(|| format!("Метод «{path}» не найден"))?.params.len())
    }
    /// How many of them have to be given.
    pub(crate) fn must_of(&self, path: &str) -> Res<usize> {
        let (m, f) = path.split_once('.').ok_or("нужно Модуль.Метод")?;
        let i = *self.module_index.get(&*crate::fast::low(m)).ok_or(format!("Модуль «{m}» не найден"))?;
        Ok(self.module(i)?.method(&crate::fast::low(f)).map_or(0, |f| f.params.iter().rposition(|p| p.default.is_none()).map_or(0, |i| i + 1)))
    }
    pub(crate) fn call_module(&self, m: Rc<Module>, low: &str, args: &mut Vec<Value>, this: Option<Rc<Obj>>) -> Res {
        let f = m.method(low).ok_or_else(|| format!("Метод «{low}» не найден в {}", m.name))?;
        self.run_method(m, f, args, this)
    }
    /// Runs a method of a module.
    fn run_method(&self, m: Rc<Module>, f: Rc<Method>, args: &mut [Value], this: Option<Rc<Obj>>) -> Res {
        if args.len() > f.params.len() { return Err(format!("Слишком много параметров: {}", f.name.name).into()); }
        if self.depth.get() >= EVENTS_DEPTH { return Err("Слишком глубокая рекурсия".into()); }
        let mut given = self.spare.take();
        // what goes by reference comes back at the end
        for (v, p) in args.iter_mut().zip(&f.params) { given.push(if p.by_val || matches!(v, Value::Sys(..)) { v.clone() } else { std::mem::replace(v, Value::Undefined) }) }
        let mut fr = Frame::new(m, Some(f.clone()), given, this);
        let r = self.run_frame(&mut fr, &f);
        // parameters go by reference: the caller gets the values back
        for (i, p) in f.params.iter().enumerate().take(args.len()) { if !p.by_val { args[i] = std::mem::replace(&mut fr.locals[i], Value::Undefined); } }
        self.spare.give(fr.locals);
        r.map(|_| fr.ret)
    }
    /// Runs a frame whose variables are the values of the first parameters; what the method has made of them stays there. `f`: its method. What it gives is in `ret`.
    fn run_frame(&self, fr: &mut Frame, f: &Method) -> Res<()> {
        if self.depth.get() >= EVENTS_DEPTH { return Err("Слишком глубокая рекурсия".into()) }
        let given = fr.locals.len();
        if !self.links.borrow().is_empty() { fr.links = self.links.take(); fr.links.retain(|l| f.params.get(l.0).is_some_and(|p| !p.by_val)); }
        for (i, p) in f.params.iter().enumerate() {
            let there = i < given && !matches!(&fr.locals[i], Value::Sys(a, _) if &**a == "\0omitted");
            if there { continue }
            let v = match &p.default { Some(Expr::Const(v)) => v.clone(), Some(d) => { let modes = self.begin_module(&fr.module, &f.body); let v = self.eval(fr, d); self.end_module(modes); v? } None => return Err(format!("Недостаточно параметров: {}.{}", f.name.name, p.name.name).into()) };
            if i < given { fr.locals[i] = v } else { fr.locals.push(v) }
        }
        if fr.locals.len() < f.locals.len() { fr.locals.resize(f.locals.len(), Value::Undefined) }
        // the caller goes on with its values as they were given
        if f.later {
            fr.links.clear();
            let back = Frame::new(fr.module.clone(), fr.method.clone(), fr.locals.clone(), None);
            let own = std::mem::replace(fr, back);
            fr.ret = self.begin(own)?;
            return Ok(())
        }
        self.depth.set(self.depth.get() + 1);
        if let Some(d) = &self.debug { if let Some(m) = &fr.method { d.enter(fr, m) } }
        let modes = self.begin_module(&fr.module, &f.body);
        let watch = crate::profile::method(&fr.module, &f.name.name, true);
        let side = self.modes.client.replace(self.side_of(&fr.module, f));
        let r = self.block(fr, &f.body);
        self.modes.client.set(side);
        drop(watch);
        self.end_module(modes);
        if let Some(d) = &self.debug { d.leave(); }
        self.depth.set(self.depth.get() - 1);
        if self.depth.get() == 0 { self.modes.reuse.clear(false); self.modes.app.broken.set(false) }
        match r { Ok(_) => Ok(()), Err(mut x) => { x.leaves(); if self.depth.get() == 0 { self.journal_fault(&x) } Err(x) } }
    }
    /// The same for a method that is run from outside the modules, so it must be exported.
    pub(crate) fn exported(&self, path: &str) -> Res<usize> {
        let n = self.params_of(path)?;
        let (m, f) = path.split_once('.').unwrap_or((path, ""));
        if self.module_index.get(&*m.to_lowercase()).map(|i| self.module(*i)).transpose()?.and_then(|m| m.method(&f.to_lowercase()).map(|f| f.export)) != Some(true) { return Err(format!("Метод «{path}» не экспортный").into()) }
        Ok(n)
    }
    /// Statements of a module outside its methods.
    pub(crate) fn run_body(&self, m: &Rc<Module>, this: Option<&Rc<Obj>>) -> Res<()> { let mut f = Frame::new(m.clone(), None, vec![], this.cloned()); if let Some(d) = &self.debug { d.enter(&f, &m.start()) } let watch = crate::profile::method(m, "(модуль)", true); let r = self.by_owner(m, |part| self.block(&mut f, part)); drop(watch); if let Some(d) = &self.debug { d.leave() } r }
    /// What is done before each statement.
    pub(crate) fn step_on(&self, f: &mut Frame, line: u32) -> Res<()> { if let Some(j) = &self.jobs.me { j.alive()? } if let Some(d) = &self.debug { d.step(self, f, line)? } Ok(()) }
    #[inline]
    pub(crate) fn block(&self, f: &mut Frame, b: &[Stmt]) -> Res<Flow> { if crate::profile::on() { self.block_measured(f, b) } else { self.block_plain(f, b) } }
    /// Each statement tells `profile.rs` when it begins and ends. The usual way has nothing to ask between its statements.
    #[cold]
    fn block_measured(&self, f: &mut Frame, b: &[Stmt]) -> Res<Flow> {
        // the lines of a text that `Выполнить` runs are not lines of the module
        if b.is_empty() || f.code.is_some() { return self.block_plain(f, b) }
        let mut past = 0;
        for s in b {
            let mark = crate::profile::line(s.line, std::mem::replace(&mut past, s.line));
            let r = self.block_plain(f, std::slice::from_ref(s));
            if let Some(m) = mark { crate::profile::line_end(m) }
            match r { Ok(Flow::Next) => {} r => return r }
        }
        Ok(Flow::Next)
    }
    fn block_plain(&self, f: &mut Frame, b: &[Stmt]) -> Res<Flow> {
        // a loop may have nothing inside
        if let (Some(j), true) = (&self.jobs.me, b.is_empty()) { j.alive()? }
        for s in b {
            if let Some(j) = &self.jobs.me { j.alive()? }
            if let Some(d) = &self.debug { d.step(self, f, s.line)?; }
            match self.stmt(f, s) {
                Ok(Flow::Next) => {}
                Ok(x) => return Ok(x),
                Err(mut x) => { if let Some(d) = &self.debug { if x.place.is_empty() { d.fault(self, f, &x.text)? } } x.at(|| match f.code { Some(l) => format!("{}({l}), Выполнить({})", f.module.name, s.line), None => format!("{}({})", f.module.name, s.line) }, &f.module.text, f.code.unwrap_or(s.line)); return Err(x); }
            }
        }
        Ok(Flow::Next)
    }
    fn stmt(&self, f: &mut Frame, s: &Stmt) -> Res<Flow> {
        match &s.kind {
            St::Assign(t, x) => {
                if let (Expr::Local(i), Expr::Sum(y)) = (t, x) { if let (Some(n), true) = (crate::quick::sum(&f.locals, y).decimal(), f.links.is_empty()) { if let Value::Num(old) = &mut f.locals[*i] { *old = n } else { f.locals[*i] = Value::Num(n) } return Ok(Flow::Next) } }
                if let (Expr::Local(i), Expr::Bin(Op::Add, a, b)) = (t, if let Expr::Sum(y) = x { &**y } else { x }) { if matches!(f.locals[*i], Value::Str(_)) && self.grows(f, *i, a, b)? { if !f.links.is_empty() { self.link_set(f, t)? } return Ok(Flow::Next) } }
                let v = self.eval(f, x)?;
                if let Expr::Local(i) = t { f.locals[*i] = v } else { self.assign(f, t, v)? }
                if !f.links.is_empty() { self.link_set(f, t)? }
            }
            St::Expr(x) => { self.eval(f, x)?; }
            St::If(arms, other) => {
                for (c, b) in arms { if self.cond(f, c)? { return self.block(f, b); } }
                return self.block(f, other);
            }
            St::While(c, b) => while self.cond(f, c)? { match self.block(f, b)? { Flow::Break => break, Flow::Return => return Ok(Flow::Return), _ => {} } },
            St::For(v, a, z, b) => {
                let (mut i, z) = (num(&self.eval(f, a)?)?, num(&self.eval(f, z)?)?);
                loop {
                    if let Expr::Local(k) = v { if let Value::Num(old) = &mut f.locals[*k] { *old = i } else { f.locals[*k] = Value::Num(i) } } else { self.assign(f, v, Value::Num(i))? }
                    if crate::quick::compare(&i, &z).is_gt() { break; }
                    match self.block(f, b)? { Flow::Break => break, Flow::Return => return Ok(Flow::Return), _ => {} }
                    // the body may change the counter
                    i = match v { Expr::Local(k) => num(&f.locals[*k])?, v => num(&self.eval(f, v)?)? };
                    i = crate::quick::numbers(Op::Add, &i, &rust_decimal::Decimal::ONE).unwrap_or_else(|| i + rust_decimal::Decimal::ONE);
                }
            }
            St::Each(v, x, b) => {
                let c = self.eval(f, x)?;
                for i in 0.. {
                    let x = match &c {
                        Value::Obj(o) => match &**o { Obj::Table(t) => t.rows.borrow().get(i).cloned().map(Value::Obj), Obj::Array(a) => a.borrow().get(i).cloned(), _ => self.nth(&c, i)? },
                        _ => self.nth(&c, i)?,
                    };
                    let Some(x) = x else { break };
                    if let Expr::Local(k) = v { f.locals[*k] = x } else { self.assign(f, v, x)? }
                    match self.block(f, b)? { Flow::Break => break, Flow::Return => return Ok(Flow::Return), _ => {} }
                }
            }
            St::Try(a, b) => match self.block(f, a) {
                Err(x) if self.broken() => return Err(x),
                Err(x) => { let old = f.error.replace(x); let r = self.block(f, b); f.error = old; return r; }
                r => return r,
            },
            St::Raise(a) => match a.first() {
                None => return Err(f.error.clone().unwrap_or_else(|| "ВызватьИсключение вне обработчика".into())),
                Some(_) => { let v = self.values(f, a)?; return Err(self.raise(&v)); }
            },
            St::Return(x) => { if let Some(x) = x { f.ret = self.eval(f, x)? } return Ok(Flow::Return) }
            St::Break => return Ok(Flow::Break),
            St::Continue => return Ok(Flow::Continue),
            St::Execute(x) => { let v = self.eval(f, x)?; let t = self.text(&v)?; self.execute(f, &t, s.line)?; }
            St::Unsupported(w) => return Err(format!("{w} пока не поддерживается").into()),
            St::Nop => {}
        }
        Ok(Flow::Next)
    }
    /// `Выполнить`: the text sees the variables of the method; those it makes itself end with it.
    pub(crate) fn execute(&self, f: &mut Frame, text: &str, line: u32) -> Res<()> {
        let (body, mut names) = parse_code(text, f.names(), &f.module).map_err(|x| format!("Выполнить: {x}"))?;
        let (had, more, code) = (f.locals.len(), f.more.len(), f.code);
        f.locals.resize(names.len(), Value::Undefined);
        f.more.extend(names.drain(had..));
        f.code = code.or(Some(line));
        if let Some(d) = &self.debug { d.enter_code(f, "Выполнить", text) }
        let r = self.given_text(|| self.deeper(|| self.block(f, &body)));
        if let Some(d) = &self.debug { d.leave() }
        f.code = code;
        f.more.truncate(more);
        f.locals.truncate(had);
        r.map(|_| ())
    }
    fn deeper<T>(&self, g: impl FnOnce() -> Res<T>) -> Res<T> {
        if self.depth.get() >= EVENTS_DEPTH { return Err("Слишком глубокая рекурсия".into()); }
        self.depth.set(self.depth.get() + 1);
        let r = g();
        self.depth.set(self.depth.get() - 1);
        r
    }
    pub(crate) fn cond(&self, f: &mut Frame, x: &Expr) -> Res<bool> {
        match x {
            Expr::Not(a) => Ok(!self.cond(f, a)?),
            Expr::Bin(Op::And, a, b) => Ok(self.cond(f, a)? && self.cond(f, b)?),
            Expr::Bin(Op::Or, a, b) => Ok(self.cond(f, a)? || self.cond(f, b)?),
            Expr::Bin(op @ (Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge), a, b) => {
                if let Some(y) = crate::quick::sums(&f.locals, *op, a, b) { return Ok(y) }
                if let (Some(a), Some(b)) = (crate::quick::at(&f.locals, a), crate::quick::at(&f.locals, b)) { if let Some(y) = crate::quick::holds(*op, a, b) { return Ok(y) } }
                let (a, b) = (self.eval(f, a)?, self.eval(f, b)?);
                match crate::quick::holds(*op, &a, &b) { Some(y) => Ok(y), None => truth(&self.binary(*op, &a, &b)?) }
            }
            x => truth(&self.eval(f, x)?),
        }
    }

    /// The value of an expression. Each kind that is long has a function of its own, so that the short ones do not pay for its place on the stack.
    pub(crate) fn eval(&self, f: &mut Frame, x: &Expr) -> Res {
        match x {
            Expr::Const(v) => Ok(v.clone()),
            Expr::Local(i) => Ok(f.locals[*i].clone()),
            Expr::Sum(x) => match crate::quick::sum(&f.locals, x).decimal() { Some(n) => Ok(Value::Num(n)), None => self.eval(f, x) },
            Expr::Prop(o, n) => self.eval_part(f, o, n),
            Expr::Bin(op, a, b) => self.eval_two(f, *op, a, b),
            Expr::Call(n, a) => self.eval_call(f, n, a),
            Expr::Method(o, n, a) => self.eval_method(f, o, n, a),
            Expr::Tern(t) => if self.cond(f, &t.0)? { self.eval(f, &t.1) } else { self.eval(f, &t.2) },
            x => self.eval_other(f, x),
        }
    }
    #[inline(never)]
    fn eval_other(&self, f: &mut Frame, x: &Expr) -> Res {
        Ok(match x {
            Expr::Name(s) => self.name(f, s)?,
            Expr::Index(o, i) => { let (o, i) = (self.eval(f, o)?, self.eval(f, i)?); self.index(&o, &i)? }
            Expr::Not(a) => Value::Bool(!self.cond(f, a)?),
            Expr::Neg(a) => Value::Num(-num(&self.eval(f, a)?)?),
            Expr::New(n, a) => { let a = self.values(f, a)?; self.create(&n.low, &a).map_err(|x| named(x, &n.name))? }
            Expr::NewDyn(a) => {
                let a = self.values(f, a)?;
                let Some(Value::Type(t) | Value::Str(t)) = a.first() else { return Err("Новый(): нужен тип".into()) };
                if a.len() == 1 { if let Some(m) = self.reference(&t.to_lowercase())? { return Ok(Value::Ref(m, [0; 16])) } }
                self.create(&t.to_lowercase(), &a[1..])?
            }
            x => return self.eval(f, x),
        })
    }
    #[inline(never)]
    fn eval_part(&self, f: &mut Frame, o: &Expr, n: &Spot) -> Res {
        let o = match o {
            Expr::Name(s) => match self.scoped(f, s)? {
                Some(o) => o,
                None => match self.part_of_known(s, n).map_err(|x| named(x, &n.name))? { Some(v) => return Ok(v), None => return Err(format!("Переменная не определена ({})", s.name).into()) },
            },
            // a row in a variable: it is not even held
            Expr::Local(i) => {
                if let Some(v) = crate::quick::part(&f.locals[*i], n) { return Ok(v) }
                f.locals[*i].clone()
            }
            o => { let o = self.eval(f, o)?; if let Some(v) = crate::quick::part(&o, n) { return Ok(v) } o }
        };
        self.get(&o, &n.low).map_err(|x| named(x, &n.name))
    }
    #[inline(never)]
    fn eval_two(&self, f: &mut Frame, op: Op, a: &Expr, b: &Expr) -> Res {
        Ok(match op {
            Op::And => Value::Bool(self.cond(f, a)? && self.cond(f, b)?),
            Op::Or => Value::Bool(self.cond(f, a)? || self.cond(f, b)?),
            _ => {
                if let (Some(a), Some(b)) = (crate::quick::at(&f.locals, a), crate::quick::at(&f.locals, b)) { return self.binary(op, a, b) }
                let a = self.eval(f, a)?;
                if let (Op::Add, Value::Str(_)) = (op, &a) { let b = self.eval(f, b)?; return self.longer(a, &b) }
                match crate::quick::at(&f.locals, b) { Some(b) => self.binary(op, &a, b)?, None => { let b = self.eval(f, b)?; self.binary(op, &a, &b)? } }
            }
        })
    }
    #[inline(never)]
    fn eval_call(&self, f: &mut Frame, n: &Spot, a: &Args) -> Res {
        if n.at.get() == Spot::NEW { n.at.set((f.module.index.get(&n.low).map_or(u32::MAX, |k| *k as u32), 0)) }
        let k = n.at.get().0;
        if k != u32::MAX && !n.parts {
            let g = f.module.at(k as usize);
            if a.len() <= g.params.len() { let (m, g, this) = (f.module.clone(), g.clone(), f.this.clone()); let v = self.values(f, a)?; return self.call_known(f, m, g, v, a, this) }
        }
        let mut v = self.values(f, a)?;
        // a simple function of the language changes nothing of what it is given
        if k == u32::MAX && !f.this.as_ref().is_some_and(|t| self.has_method(t, &n.low)) { if let Some(r) = crate::quick::function(&n.low, &v) { self.spare.give(v); return Ok(r) } }
        let was = Self::given_by(a, &v);
        if !was.is_empty() && f.module.index.contains_key(&n.low) { self.link(f, a)? }
        let r = self.call(f, n, &mut v)?;
        self.back(f, a, v, was)?;
        Ok(r)
    }
    #[inline(never)]
    fn eval_method(&self, f: &mut Frame, o: &Expr, n: &Spot, a: &Args) -> Res {
        let o = match o {
            Expr::Name(s) => {
                let at = n.at.get();
                let own = if at.0 != u32::MAX && f.this.is_none() { None } else { self.scoped(f, s)? };
                match own {
                    Some(o) => o,
                    None => match if at.0 != u32::MAX { Some(at) } else if at == Spot::NEW { self.place_of(s, n, a) } else { None } {
                        Some((i, k)) => {
                            let m = self.module(i as usize)?;
                            let g = m.at(k as usize).clone();
                            let v = self.values(f, a)?;
                            return self.call_known(f, m, g, v, a, None).map_err(|x| named(x, &n.name))
                        }
                        None => self.everywhere(s).ok_or_else(|| unknown(s))?,
                    },
                }
            }
            o => self.eval(f, o)?,
        };
        let mut v = self.values(f, a)?;
        if let Value::Obj(o) = &o { if let Some(r) = crate::quick::method(o, &n.low, &v) { self.spare.give(v); return Ok(r) } }
        let was = Self::given_by(a, &v);
        let own = !was.is_empty() && matches!(&o, Value::Obj(m) if matches!(**m, Obj::Module(_)));
        if own { self.link(f, a)? }
        let r = self.method(&o, n, &mut v);
        // a value that was kept from the last call takes none of them
        if own { self.links.borrow_mut().clear() }
        let r = r?;
        self.back(f, a, v, was)?;
        Ok(r)
    }
    fn values(&self, f: &mut Frame, a: &Args) -> Res<Vec<Value>> {
        if a.is_empty() { return Ok(vec![]) }
        let mut v = self.spare.take();
        for x in a {
            v.push(match x {
                Some(Expr::Local(i)) => f.locals[*i].clone(), Some(Expr::Const(c)) => c.clone(),
                Some(x) => self.eval(f, x)?, None => crate::quick::omitted(),
            })
        }
        Ok(v)
    }
    /// A method whose parameters are no properties: their values go straight to its variables.
    fn call_known(&self, f: &mut Frame, m: Rc<Module>, g: Rc<Method>, given: Vec<Value>, a: &Args, this: Option<Rc<Obj>>) -> Res {
        let mut fr = Frame::new(m, Some(g.clone()), given, this);
        self.run_frame(&mut fr, &g)?;
        for (i, x) in a.iter().enumerate() {
            let Some(x) = x else { continue };
            if g.params[i].by_val { continue }
            match x {
                Expr::Local(k) => std::mem::swap(&mut f.locals[*k], &mut fr.locals[i]),
                Expr::Name(s) if f.module.vars.iter().any(|m| m.low == s.low) => self.assign(f, x, std::mem::replace(&mut fr.locals[i], Value::Undefined))?,
                _ => {}
            }
        }
        self.spare.give(fr.locals);
        Ok(fr.ret)
    }
    /// The method that is called next learns which of its parameters are properties of objects.
    fn link(&self, f: &mut Frame, a: &Args) -> Res<()> {
        for (i, x) in a.iter().enumerate() { if let Some(Expr::Prop(o, n)) = x { if plain(o) { let o = self.eval(f, o)?; if matches!(&o, Value::Obj(o) if !matches!(**o, Obj::Module(_) | Obj::Manager(_) | Obj::Managers(_) | Obj::SysEnum(_))) { self.links.borrow_mut().push((i, o, n.sym.clone())) } } } }
        Ok(())
    }
    /// A variable was changed from outside the code.
    pub(crate) fn var_changed(&self, f: &mut Frame, slot: usize) -> Res<()> { self.link_set(f, &Expr::Local(slot)) }
    /// After an assignment: the parameter goes to its property, a changed property comes to its parameter. What can only be read stays as it is.
    fn link_set(&self, f: &mut Frame, t: &Expr) -> Res<()> {
        for k in 0..f.links.len() {
            let (slot, o, n) = &f.links[k];
            match t {
                Expr::Local(i) if i == slot => { let _ = self.set(o, &n.low, f.locals[*slot].clone()); }
                Expr::Prop(_, p) if p.low == n.low => if let Ok(v) = self.get(o, &n.low) { f.locals[*slot] = v }
                _ => {}
            }
        }
        Ok(())
    }
    /// What was given, when some of it came from properties or elements: they get back only what the method has changed.
    fn given_by(a: &Args, v: &[Value]) -> Vec<Value> { if a.iter().flatten().any(|x| matches!(x, Expr::Prop(..) | Expr::Index(..))) { v.to_vec() } else { vec![] } }
    /// Values of by-reference parameters return to the variables they came from.
    fn back(&self, f: &mut Frame, a: &Args, mut v: Vec<Value>, was: Vec<Value>) -> Res<()> {
        for (n, (x, v)) in a.iter().zip(v.drain(..)).enumerate() {
            match x {
                Some(Expr::Local(i)) => f.locals[*i] = v,
                Some(x @ Expr::Name(s)) if f.module.vars.iter().any(|m| m.low == s.low) => self.assign(f, x, v)?,
                // what can only be read stays as it is
                Some(x @ (Expr::Prop(..) | Expr::Index(..))) if was.get(n).is_some_and(|w| !w.eq(&v)) && plain(x) => { let _ = self.assign(f, x, v); }
                _ => {}
            }
        }
        self.spare.give(v);
        Ok(())
    }
    fn call(&self, f: &mut Frame, n: &Sym, a: &mut Vec<Value>) -> Res {
        if let Some(k) = f.module.index.get(&n.low) { return self.run_method(f.module.clone(), f.module.at(*k).clone(), a, f.this.clone()); }
        if let Some(t) = &f.this { if self.has_method(t, &n.low) { return self.method(&Value::Obj(t.clone()), n, a); } }
        if let Some(r) = crate::quick::function(&n.low, a) { return Ok(r) }
        match &*n.low {
            "вычислить" | "eval" => {
                let Some(Value::Str(t)) = a.first() else { return Err("Вычислить: нужна строка с выражением".into()) };
                let x = parse_expr(t, &f.names()).map_err(|x| format!("Вычислить: {x}"))?;
                let run = |f: &mut Frame| self.given_text(|| self.deeper(|| self.eval(f, &x)));
                let Some(d) = &self.debug else { return run(f) };
                d.enter_code(f, "Вычислить", t);
                let r = d.step(self, f, 1).and_then(|_| match run(f) { Err(x) if x.place.is_empty() => { d.fault_code(self, f, &x.text)?; Err(x) } r => r });
                d.leave();
                return r
            }
            "описаниеошибки" | "errordescription" => return Ok(Value::str(&f.error.as_ref().map(|x| x.to_string()).unwrap_or_default())),
            "информацияобошибке" | "errorinfo" => return Ok(match &f.error { Some(x) => Value::obj(Obj::Error(x.clone())), None => Value::Undefined }),
            crate::wait::WAIT => return crate::wait::now(a.first().unwrap_or(&Value::Undefined)),
            _ => {}
        }
        if let Some(r) = self.client(&n.low, a) { return r.map_err(|x| named(x, &n.name)); }
        if let Some(r) = self.rights_call(&n.low, a) { return r.map_err(|x| named(x, &n.name)); }
        if let Some(r) = self.builtin(&n.low, a) { return r.map_err(|x| named(x, &n.name)); }
        if let Some(r) = self.file_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)); }
        if let Some(r) = self.wire_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        if let Some(r) = self.port_function(&n.low) { return r }
        if let Some(r) = self.device_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        if let Some(r) = self.signing_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        if let Some(r) = self.barcode_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        for (i, _) in self.cfg.modules.iter().enumerate().filter(|m| m.1.2) {
            let m = self.module(i)?;
            if let Some(func) = m.method(&n.low).filter(|x| x.export).map(|x| x.func) { return self.reused(i, &n.low, func, a, |a| self.call_module(m, &n.low, a, None)); }
        }
        if let Some(r) = self.app_call(&n.low, a) { return r }
        if let Some(r) = self.form_data(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        if let Some(r) = self.later_function(&n.low, a) { return r.map_err(|x| named(x, &n.name)) }
        Err(format!("Процедура или функция «{}» не определена", n.name).into())
    }
    fn name(&self, f: &Frame, s: &Sym) -> Res { if let Some(v) = self.scoped(f, s)? { return Ok(v) } self.everywhere(s).ok_or_else(|| unknown(s)) }
    /// The common module and its method that `s.n(a)` calls, when nothing but the method has to run; it stays so as long as the session, and so does the answer that it is not one. The name `s` means nothing in the module itself.
    fn place_of(&self, s: &Sym, n: &Spot, a: &Args) -> Option<(u32, u32)> {
        let Some(Value::Obj(o)) = self.everywhere(s) else { return None };
        n.at.set((u32::MAX, 0));
        let Obj::Module(i) = &*o else { return None };
        let m = self.module(*i).ok()?;
        let k = m.place(&n.low)?;
        let g = m.at(k);
        if n.parts || !g.export || a.len() > g.params.len() || g.func && !self.never_reused(*i) { return None }
        n.at.set((*i as u32, k as u32));
        Some(n.at.get())
    }
    /// A common module, or what the platform gives: it stays the same as long as the session.
    pub(crate) fn everywhere(&self, s: &Sym) -> Option<Value> {
        if let Some(v) = self.known.roots.borrow().get(&s.low) { return Some(v.clone()) }
        let v = match self.module_index.get(&s.low) { Some(i) => Value::obj(Obj::Module(*i)), None => self.root(&s.low)? };
        let lasting = match &v { Value::Obj(o) => match &**o { Obj::Module(i) => self.module_index.get(&s.low) == Some(i), Obj::Managers(_) => Kind::ALL.iter().any(|k| k.plural() == &*s.low), Obj::SysEnum(_) => crate::builtins::enum_known(&s.low), _ => false }, _ => false };
        if lasting { self.known.roots.borrow_mut().insert(s.low.clone(), v.clone()); }
        Some(v)
    }
    /// What the name means in this module alone.
    fn scoped(&self, f: &Frame, s: &Sym) -> Res<Option<Value>> {
        if let Some(t) = &f.this {
            if let Obj::Data(d) = &**t { if let Some(v) = d.vars.borrow().get(&s.low) { return Ok(Some(v.clone())); } }
            if let Obj::RecordSet(d) = &**t { if let Some(v) = d.vars.borrow().get(&s.low) { return Ok(Some(v.clone())); } }
            if let Obj::Form(d) = &**t { if let Some(v) = d.vars.borrow().get(&s.low) { return Ok(Some(v.clone())); } }
            if matches!(&*s.low, "этотобъект" | "thisobject") { return Ok(Some(Value::Obj(t.clone()))); }
            if let Some(v) = self.prop(t, &s.low)? { return Ok(Some(v)); }
            if matches!(&*s.low, "предопределенный" | "predefined") { return self.get(&Value::Obj(t.clone()), &s.low).map(Some) }
        }
        // a common module as an object: for `ОписаниеОповещения`
        if matches!(&*s.low, "этотобъект" | "thisobject") { if let Some(i) = f.module.name.strip_prefix("ОбщийМодуль.").and_then(|n| self.module_index.get(&*n.to_lowercase())) { return Ok(Some(Value::obj(Obj::Module(*i)))) } }
        if f.module.vars.iter().any(|v| v.low == s.low) { return Ok(Some(self.app_own(&f.module, &s.low).unwrap_or(Value::Undefined))); }
        Ok(None)
    }
    /// What is known everywhere: `Справочники`, `ПараметрыСеанса`, `Символы`, enumerations of the system.
    pub(crate) fn root(&self, low: &str) -> Option<Value> {
        if let Some(k) = Kind::ALL.iter().find(|k| k.plural() == low || k.folder().eq_ignore_ascii_case(low)) { return Some(Value::obj(Obj::Managers(*k))); }
        if matches!(low, "пользователиинформационнойбазы" | "infobaseusers") { return Some(Value::obj(Obj::Users)); }
        if let Some(s) = crate::settings::Store::by_name(low) { return Some(Value::obj(Obj::Settings(s))); }
        if matches!(low, "параметрысеанса" | "sessionparameters") { return Some(Value::obj(Obj::Session)); }
        if matches!(low, "фабрикаxdto" | "xdtofactory") { return Some(self.xdto_root()) }
        crate::builtins::global(low).or_else(|| crate::own::root(low)).or_else(|| if matches!(low, "параметрзапуска" | "launchparameter") { Some(Value::str(&self.start_text())) } else { self.app_get(low) }).or_else(|| crate::bsl_assert::root(low))
    }
    pub(crate) fn assign(&self, f: &mut Frame, t: &Expr, v: Value) -> Res<()> {
        match t {
            Expr::Local(i) => f.locals[*i] = v,
            Expr::Name(s) => {
                if f.this.is_none() && self.app_put(&f.module, &s.low, v.clone()) { return Ok(()) }
                if let Some(t) = f.this.clone() {
                    if let Obj::Form(d) = &*t { if f.module.vars.iter().any(|m| m.low == s.low) { d.vars.borrow_mut().insert(s.low.clone(), v); return Ok(()); } }
                    if let Obj::RecordSet(d) = &*t { if f.module.vars.iter().any(|m| m.low == s.low) { d.vars.borrow_mut().insert(s.low.clone(), v); return Ok(()); } }
                    if let Obj::Data(d) = &*t { if f.module.vars.iter().any(|m| m.low == s.low) { d.vars.borrow_mut().insert(s.low.clone(), v); return Ok(()); } }
                    if self.app_get(&s.low).is_some() && self.prop(&t, &s.low)?.is_none() { self.app_put(&f.module, &s.low, v); return Ok(()) }
                    return self.set(&Value::Obj(t), &s.low, v).map_err(|x| named(x, &s.name));
                }
                return Err(format!("Переменная не определена ({})", s.name).into());
            }
            Expr::Prop(o, n) => {
                let v = if let Expr::Local(i) = &**o { match crate::quick::put(&f.locals[*i], n, v) { Some(v) => v, None => return Ok(()) } } else { v };
                let o = self.eval(f, o)?;
                self.set(&o, &n.low, v).map_err(|x| named(x, &n.name))?;
            }
            Expr::Index(o, i) => {
                let (o, i) = (self.eval(f, o)?, self.eval(f, i)?);
                match (&o, &i) {
                    (Value::Obj(x), _) if matches!(**x, Obj::Array(_)) => { let Obj::Array(a) = &**x else { return Ok(()) }; let k = idx(&i)?; *a.borrow_mut().get_mut(k).ok_or("Индекс за границами массива")? = v; }
                    (Value::Obj(x), _) if matches!(**x, Obj::Map(_)) => { let Obj::Map(m) = &**x else { return Ok(()) }; map_put(&mut m.borrow_mut(), i, v); }
                    (Value::Obj(x), Value::Num(_)) if matches!(**x, Obj::Row(..)) => { let Obj::Row(c, r) = &**x else { return Ok(()) }; let k = idx(&i)?; let v = db::fit(&c.borrow().get(k).ok_or("Индекс за границами")?.ty, &v); r.put(c, x, k, v); }
                    (Value::Obj(x), Value::Num(_)) if matches!(**x, Obj::Leaf(_)) => { if let Obj::Leaf(l) = &**x { self.leaf_set(l, idx(&i)?, &v)? } }
                    (Value::Obj(x), Value::Num(_)) if matches!(**x, Obj::Wire(_)) => { if let Obj::Wire(t) = &**x { self.wire_put(t, idx(&i)?, &v)? } }
                    (_, Value::Str(s)) => self.set(&o, &s.to_lowercase(), v)?,
                    _ => return Err("Индекс здесь не поддерживается".into()),
                }
            }
            _ => return Err("Нельзя присвоить".into()),
        }
        Ok(())
    }
    fn binary(&self, op: Op, a: &Value, b: &Value) -> Res {
        use Value::*;
        Ok(match (op, a, b) {
            (_, Num(x), Num(y)) if !matches!(op, Op::And | Op::Or) => {
                if let Some(r) = crate::quick::holds(op, a, b) { return Ok(Bool(r)) }
                match crate::quick::numbers(op, x, y) { Some(r) => Num(r), None => Num(self.long_numbers(op, *x, *y)?) }
            }
            (Op::Eq, ..) => Bool(a.eq(b)),
            (Op::Ne, ..) => Bool(!a.eq(b)),
            (Op::Add, Str(x), Str(y)) => Str(Text::joined(x, y)),
            (Op::Add, Str(x), _) => Str(Text::joined(x, &self.text(b)?)),
            (Op::Add, Date(d), _) => Date(d + secs(b)?),
            (Op::Sub, Date(x), Date(y)) => Value::int(x - y),
            (Op::Sub, Date(d), _) => Date(d - secs(b)?),
            (Op::Lt | Op::Le | Op::Gt | Op::Ge, ..) => {
                let o = match (a, b) {
                    (Num(x), Num(y)) => x.cmp(y), (Date(x), Date(y)) => x.cmp(y), (Bool(x), Bool(y)) => x.cmp(y),
                    (Str(x), Str(y)) => crate::collate::in_code(x, y),
                    _ => return Err("Операции сравнения на больше-меньше допустимы только для значений совпадающих примитивных типов".into()),
                };
                Bool(match op { Op::Lt => o.is_lt(), Op::Le => o.is_le(), Op::Gt => o.is_gt(), _ => o.is_ge() })
            }
            _ => {
                let (x, y) = (num(a)?, num(b)?);
                Num(self.long_numbers(op, x, y)?)
            }
        })
    }
    fn long_numbers(&self, op: Op, x: rust_decimal::Decimal, y: rust_decimal::Decimal) -> Res<rust_decimal::Decimal> {
        let r = match op {
            Op::Add => x.checked_add(y), Op::Sub => x.checked_sub(y), Op::Mul => x.checked_mul(y),
            _ if y.is_zero() => return Err("Деление на 0".into()),
            Op::Div => crate::value::quotient(x, y), _ => x.checked_rem(y),
        };
        Ok(r.ok_or("Переполнение числа")?)
    }

    /// The text of a value as `Строка()` gives it.
    /// A type as people see it: `Строка`, or the heading of an object.
    fn type_text(&self, t: &str) -> String {
        let o = t.split_once('.').and_then(|(k, n)| match ["внешнийотчет", "внешняяобработка"].iter().position(|w| k.starts_with(w)) { Some(p) => self.outer_by(p == 0, n).map(|m| &self.cfg.objects[m]), None => self.cfg.objects.iter().find(|o| o.low == n && k.starts_with(&o.kind.ru().to_lowercase())) });
        match o {
            Some(o) if o.synonym.is_empty() => o.name.clone(),
            Some(o) => o.synonym.clone(),
            None if TYPES.iter().any(|n| n.0 == t) => TYPES.iter().find(|n| n.0 == t).map_or(String::new(), |n| n.1.into()),
            None => if let Some(n) = crate::extra::type_shown(t) { n.into() } else { let mut c = t.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
        }
    }
    pub fn text(&self, v: &Value) -> Res<String> {
        if let Value::Type(t) = v { return Ok(self.type_text(t)); }
        if let Value::Obj(o) = v { if let Obj::Types(t) = &**o { return Ok(self.type_names(t).iter().map(|n| self.type_text(n)).collect::<Vec<_>>().join(", ")) } }
        if let Some(t) = crate::dcs::period_text(v) { return Ok(t) }
        let Value::Ref(m, id) = v else { return crate::extra::text_of(self, v) };
        let o = &self.cfg.objects[*m];
        if *id == [0; 16] { return Ok(String::new()); }
        if self.drawn.get() && !o.kind.listed() { return Ok(crate::form_design::sample_text(o, id)) }
        if self.has_own_text(*m) { return Ok(self.own_texts(*m, &[*id])?.pop().map_or_else(|| Self::lost(id), |t| t.1)); }
        if o.kind.listed() { return Ok(o.values.iter().find(|x| x.2 == *id).map(|x| if x.1.is_empty() { x.0.clone() } else { x.1.clone() }).unwrap_or_default()); }
        // to one who may not see it, it is not there
        let f = Self::named_by(o);
        let Some(v) = self.leniently(|| self.fetch(*m, id, &f))? else { return Ok(Self::lost(id)) };
        Ok(self.name_of(o, &v))
    }
    pub(crate) fn lost(id: &[u8; 16]) -> String { format!("<Объект не найден> ({})", value::hex(id)) }
    /// The fields the text of a reference is made of.
    pub(crate) fn named_by(o: &MetaObj) -> Vec<Field> {
        let of: &[&str] = if matches!(o.kind, Kind::Document | Kind::Process) { &["номер", "дата"] } else if o.by_code { &["код"] } else { &["наименование"] };
        let f: Vec<Field> = of.iter().filter_map(|n| o.fields.iter().find(|f| f.low == *n).cloned()).collect();
        if f.is_empty() { o.fields.iter().take(1).cloned().collect() } else { f }
    }
    pub(crate) fn name_of(&self, o: &MetaObj, v: &[Value]) -> String {
        let f = Self::named_by(o);
        let g = |n: &str| f.iter().position(|f| f.low == n).map(|i| v[i].text()).unwrap_or_default();
        if matches!(o.kind, Kind::Document | Kind::Process) { crate::langs::document(self.cfg.tongue(), if o.synonym.is_empty() { &o.name } else { &o.synonym }, &g("номер"), &g("дата")) } else if o.by_code { g("код") } else { g("наименование") }
    }
    /// The texts of many references of one kind; those that are not there are left out.
    pub(crate) fn texts(&self, m: usize, ids: &[[u8; 16]]) -> Res<Vec<([u8; 16], String)>> {
        if self.drawn.get() && !self.meta(m).kind.listed() { return Ok(ids.iter().map(|id| (*id, crate::form_design::sample_text(self.meta(m), id))).collect()) }
        if self.has_own_text(m) { return self.own_texts(m, ids) }
        let o = &self.cfg.objects[m];
        Ok(self.rows_of(m, ids, Self::named_by(o))?.into_iter().map(|(id, r)| (id, self.name_of(o, &r))).collect())
    }
    /// These fields of many things of one kind, a query for a portion of them.
    pub(crate) fn rows_of(&self, m: usize, ids: &[[u8; 16]], mut own: Vec<Field>) -> Res<Vec<([u8; 16], Vec<Value>)>> {
        let o = &self.cfg.objects[m];
        let Some(first) = own.first().cloned() else { return Ok(vec![]) };
        own.push(Field { name: "Ссылка".into(), low: "ссылка".into(), ty: crate::meta::Ty { refs: vec![m], ..Default::default() }, ..first });
        let mut out = vec![];
        for part in ids.chunks(400) {
            let p: Vec<Sql> = part.iter().map(|id| Sql::Blob(db::ref_blob(&self.cfg, m, id))).collect();
            let q: Vec<String> = (1..=p.len()).map(|i| format!("?{i}")).collect();
            let rows = self.leniently(|| self.look(&format!("\"{}\" WHERE \"Ссылка\" IN ({})", o.table(), q.join(", ")), &own, &p))?;
            for mut r in rows { if let Some(Value::Ref(_, id)) = r.pop() { out.push((id, r)) } }
        }
        Ok(out)
    }
    /// The fields of a saved object.
    pub fn read(&self, m: usize, id: &[u8; 16]) -> Res<Option<Vec<Value>>> {
        let o = &self.cfg.objects[m];
        Ok(self.select(&format!("\"{}\" WHERE \"Ссылка\" = ?1", o.table()), &o.fields, &[Sql::Blob(db::ref_blob(&self.cfg, m, id))])?.pop())
    }
    /// The same with the rights of the user, and only the fields that are wanted.
    pub(crate) fn fetch(&self, m: usize, id: &[u8; 16], f: &[Field]) -> Res<Option<Vec<Value>>> { Ok(self.look(&format!("\"{}\" WHERE \"Ссылка\" = ?1", self.cfg.objects[m].table()), f, &[Sql::Blob(db::ref_blob(&self.cfg, m, id))])?.pop()) }
    /// `select` for modules: with the rights of the user.
    pub(crate) fn look(&self, tail: &str, f: &[Field], p: &[Sql]) -> Res<Vec<Vec<Value>>> { self.select_by(tail, f, |sql| access::read(self, sql, p, self.access.lenient.get())) }
    pub(crate) fn select(&self, tail: &str, f: &[Field], p: &[Sql]) -> Res<Vec<Vec<Value>>> { self.select_by(tail, f, |sql| self.db.rows(sql, p)) }
    fn select_by(&self, tail: &str, f: &[Field], rows: impl FnOnce(&str) -> R<Vec<Vec<Sql>>>) -> Res<Vec<Vec<Value>>> {
        let cols: Vec<String> = f.iter().map(|f| format!("\"{}\"", f.name)).collect();
        let rows = rows(&format!("SELECT {} FROM {tail}", cols.join(", ")))?;
        Ok(rows.iter().map(|r| r.iter().zip(f).map(|(v, f)| db::from_sql(&self.cfg, v, &f.ty)).collect::<R<Vec<_>>>()).collect::<R<_>>()?)
    }
    /// `key`: a row with the same key is replaced.
    pub(crate) fn insert(&self, table: &str, key: Option<&str>, f: &[Field], v: &[Value], owner: Option<&Value>) -> Res<()> {
        let mut names: Vec<String> = f.iter().map(|f| format!("\"{}\"", f.name)).collect();
        let mut vals = vec![];
        for (f, v) in f.iter().zip(v) { vals.push(db::store(&self.cfg, &f.ty, v)?); }
        if let Some(o) = owner { names.push("\"Ссылка\"".into()); vals.push(db::to_sql(&self.cfg, o)?); }
        let q: Vec<String> = (1..=vals.len()).map(|i| format!("?{i}")).collect();
        let again = key.map_or(String::new(), |k| format!(" ON CONFLICT(\"{k}\") DO UPDATE SET {}", names.iter().map(|n| format!("{n} = excluded.{n}")).collect::<Vec<_>>().join(",")));
        self.db.run(&format!("INSERT INTO \"{table}\"({}) VALUES({}){again}", names.join(","), q.join(",")), &vals)?;
        Ok(())
    }

    // ---- objects
    pub(crate) fn meta(&self, i: usize) -> &MetaObj { &self.cfg.objects[i] }
    pub(crate) fn new_set(&self, meta: usize, tab: Option<usize>) -> Rc<Obj> { Rc::new(Obj::RecordSet(Box::new(RecordSet { more: Default::default(), vars: Default::default(), meta, tab, rows: Default::default(), write: Cell::new(false), for_change: Cell::new(false), filter: Default::default(), extra: Rc::new(Obj::Struct(Default::default())), exchange: exchange() }))) }
    pub(crate) fn new_record(&self, meta: usize, tab: Option<usize>) -> Record {
        let m = self.meta(meta);
        let f = match tab { Some(t) => &m.tabs[t].fields, None => &m.fields };
        let mut v: Vec<Value> = f.iter().map(|f| db::default(&f.ty)).collect();
        if tab.is_none() { if let Some(i) = m.field("активность") { v[i] = Value::Bool(true); } for (v, _) in v.iter_mut().zip(f).filter(|x| x.1.role == Role::Sub) { *v = Value::Null } }
        Record { meta, tab, fields: RefCell::new(v), more: Default::default() }
    }
    /// Which state a row is in: another number after every change.
    pub(crate) fn version(&self, meta: usize, id: &[u8; 16]) -> Res<Option<i64>> {
        let r = self.db.rows(&format!("SELECT \"{}\" FROM \"{}\" WHERE \"Ссылка\" = ?1", db::VERSION, self.meta(meta).table()), &[Sql::Blob(db::ref_blob(&self.cfg, meta, id))])?;
        Ok(r.first().map(|r| if let Sql::Int(v) = r[0] { v } else { 0 }))
    }
    /// An object as a module gets it: what stands in its module outside the methods has run.
    pub(crate) fn new_data(&self, meta: usize, id: Option<[u8; 16]>) -> Res<Rc<Obj>> { let o = self.bare_data(meta, id)?; self.born(&o, meta)?; Ok(o) }
    /// Runs the body of the module of an object or a set, once.
    pub(crate) fn born(&self, o: &Rc<Obj>, meta: usize) -> Res<()> {
        let Some(m) = self.meta_module(meta, false)?.filter(|m| !m.body.is_empty()) else { return Ok(()) };
        let vars = match &**o { Obj::Data(d) => &d.vars, Obj::RecordSet(s) if s.tab.is_none() => &s.vars, _ => return Ok(()) };
        if vars.borrow_mut().insert("\0born".into(), Value::Undefined).is_some() { return Ok(()) }
        self.run_body(&m, Some(o))
    }
    pub(crate) fn bare_data(&self, meta: usize, id: Option<[u8; 16]>) -> Res<Rc<Obj>> {
        let m = self.meta(meta);
        let tabs: Vec<Rc<Obj>> = (0..m.tabs.len()).map(|t| self.new_set(meta, Some(t))).collect();
        if matches!(m.kind, Kind::Report | Kind::Processor) { self.need("use", meta)?; }
        // first of all: what changes while the rest is read is noticed when it is written
        let version = match &id { Some(i) if m.kind.stored() => self.version(meta, i)?.map(|v| [v, v]), _ => None };
        let fields = match &id { Some(i) => self.fetch(meta, i, &m.fields)?.ok_or("Объект не найден")?, None if m.kind == Kind::Constant => vec![if self.can("read", meta) { self.constant_seen(meta)? } else { db::default(&m.fields[0].ty) }], None => m.fields.iter().map(|f| if m.kind == Kind::Chart && f.low == "типзначения" { Value::obj(Obj::Types(Default::default())) } else { db::default(&f.ty) }).collect() };
        if let Some(i) = &id {
            for (t, s) in m.tabs.iter().zip(&tabs) {
                let Obj::RecordSet(s) = &**s else { continue };
                for r in self.look(&format!("\"{}_{}\" WHERE \"Ссылка\" = ?1 ORDER BY \"НомерСтроки\"", m.table(), t.name), &t.fields, &[Sql::Blob(db::ref_blob(&self.cfg, meta, i))])? {
                    s.rows.borrow_mut().push(Rc::new(Obj::Record(Record { meta, tab: s.tab, fields: RefCell::new(r), more: Default::default() })));
                }
            }
        }
        Ok(Rc::new(Obj::Data(Box::new(Data { version: Cell::new(version), held: Default::default(), base: Default::default(), meta, is_new: Cell::new(id.is_none()), id: Cell::new(id.unwrap_or([0; 16])), fields: RefCell::new(fields), tabs, sets: Default::default(), extra: Rc::new(Obj::Struct(Default::default())), exchange: exchange(), vars: Default::default() }))))
    }
    pub(crate) fn record_set(&self, d: &Data, reg: usize) -> Rc<Obj> {
        if let Some(s) = d.sets.borrow().iter().find(|s| matches!(&***s, Obj::RecordSet(r) if r.meta == reg)) { return s.clone(); }
        let s = self.new_set(reg, None);
        if let (Obj::RecordSet(r), Some(i)) = (&*s, self.meta(reg).field("регистратор")) { r.filter.borrow_mut().push((i, Value::Ref(d.meta, d.id.get()))); }
        d.sets.borrow_mut().push(s.clone());
        s
    }
    pub(crate) fn fields_of(&self, r: &Record) -> &[Field] { let m = self.meta(r.meta); match r.tab { Some(t) => &m.tabs[t].fields, None => &m.fields } }
    fn moment(&self, d: &Value, r: &Value) -> Res { match d { Value::Date(d) => Ok(Value::obj(Obj::Moment(*d, r.clone()))), _ => Err("У документа нет даты".into()) } }
    /// `СубконтоДт`, `СубконтоКт` or `Субконто` of an accounting record: which side it is.
    fn sub_side(&self, meta: usize, low: &str) -> Option<&'static str> {
        let double = self.meta(meta).double;
        match low { "субконтодт" | "extdimensionsdr" if double => Some("Дт"), "субконтокт" | "extdimensionscr" if double => Some("Кт"), "субконто" | "extdimensions" if !double => Some(""), _ => None }
    }
    /// Places of a side in the fields of a record: the kind of subconto; its value is the next one.
    pub(crate) fn sub_slots(&self, meta: usize, side: &str) -> Vec<usize> { self.meta(meta).fields.iter().enumerate().filter(|(_, f)| f.role == Role::Sub && f.side == side && f.name.starts_with("Вид")).map(|x| x.0).collect() }
    fn sub_list(&self, r: &Obj, side: &str) -> Vec<(Value, Value)> {
        let Obj::Record(r) = r else { return vec![] };
        let f = r.fields.borrow();
        self.sub_slots(r.meta, side).into_iter().filter(|i| matches!(f[*i], Value::Ref(..))).map(|i| (f[i].clone(), f[i + 1].clone())).collect()
    }
    fn sub_get(&self, r: &Obj, side: &str, kind: &Value) -> Option<Value> { self.sub_list(r, side).into_iter().find(|x| x.0.eq(kind)).map(|x| x.1) }
    /// `None` takes the subconto off.
    fn sub_set(&self, r: &Obj, side: &str, kind: Value, v: Option<Value>) -> Res<()> {
        let Obj::Record(r) = r else { return Ok(()) };
        let (slots, m) = (self.sub_slots(r.meta, side), self.meta(r.meta));
        if !slots.first().is_some_and(|i| matches!(&kind, Value::Ref(m, id) if self.meta(r.meta).fields[*i].ty.refs.contains(m) && *id != [0; 16])) { return Err("Нужен вид субконто этого плана счетов".into()); }
        let mut f = r.fields.borrow_mut();
        let Some(i) = slots.iter().find(|i| f[**i].eq(&kind)).or_else(|| slots.iter().find(|i| v.is_some() && !matches!(f[**i], Value::Ref(..)))).copied() else { return if v.is_some() { Err("Больше субконто, чем допускает план счетов".into()) } else { Ok(()) } };
        match v { Some(v) => { f[i] = kind; f[i + 1] = db::fit(&m.fields[i + 1].ty, &v) } None => { f[i] = Value::Null; f[i + 1] = Value::Null } }
        Ok(())
    }
    /// A predefined kind of subconto by its name.
    fn sub_kind(&self, r: &Obj, low: &str) -> Res {
        let Obj::Record(r) = r else { return Ok(Value::Undefined) };
        let c = self.meta(r.meta).chart.and_then(|a| self.meta(a).chart).ok_or("У плана счетов нет видов субконто")?;
        self.meta(c).values.iter().find(|v| v.0.to_lowercase() == low).map(|v| Value::Ref(c, v.2)).ok_or_else(|| "Вид субконто не обнаружен".into())
    }
    pub(crate) fn row_get(&self, r: &Record, low: &str) -> Option<Value> {
        let Some(i) = crate::meta::place(self.fields_of(r), low) else { return r.more_get(low) };
        Some(r.fields.borrow()[i].clone())
    }
    pub(crate) fn row_set(&self, r: &Record, low: &str, v: Value) -> Res<()> {
        let f = self.fields_of(r);
        let Some(i) = crate::meta::place(f, low) else { return if r.more_set(low, &v) { Ok(()) } else { Err("Поле объекта не обнаружено".into()) } };
        r.fields.borrow_mut()[i] = db::fit(&f[i].ty, &v);
        Ok(())
    }
    /// Whether the module of the object has the variable `low` with `Экспорт`.
    fn shares(&self, o: &Rc<Obj>, low: &str) -> Res<bool> {
        let (meta, tab) = match &**o { Obj::Data(d) => (d.meta, false), Obj::RecordSet(s) => (s.meta, s.tab.is_some()), _ => return Ok(false) };
        Ok(!tab && self.meta_module(meta, false)?.is_some_and(|m| m.shown.iter().any(|v| **v == *low)))
    }
    fn shared(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        if !self.shares(o, low)? { return Ok(None) }
        Ok(match &**o { Obj::Data(d) => d.vars.borrow().get(low).cloned(), Obj::RecordSet(s) => s.vars.borrow().get(low).cloned(), _ => None }.or(Some(Value::Undefined)))
    }
    fn shared_set(&self, o: &Rc<Obj>, low: &str, x: &Value) -> Res<bool> {
        let own = match &**o { Obj::Data(d) => { let m = self.meta(d.meta); m.field(low).is_some() || m.tabs.iter().any(|t| t.low == low) } _ => false };
        if own || !self.shares(o, low)? { return Ok(false) }
        let vars = match &**o { Obj::Data(d) => &d.vars, Obj::RecordSet(s) => &s.vars, _ => return Ok(false) };
        vars.borrow_mut().insert(low.into(), x.clone());
        Ok(true)
    }
    /// A property of an object, or None when there is no such one.
    pub(crate) fn prop(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(match &**o {
            Obj::Data(d) => {
                let m = self.meta(d.meta);
                match low {
                    "движения" | "registerrecords" if m.kind == Kind::Document => Some(Value::obj(Obj::Movements(o.clone()))),
                    "дополнительныесвойства" | "additionalproperties" => Some(Value::Obj(d.extra.clone())),
                    "записьисторииданных" | "datahistorywrite" if m.kind.stored() => Some(self.history_word(o)?),
                    "обменданными" | "dataexchange" => Some(Value::Obj(d.exchange.clone())),
                    "ссылка" | "ref" if m.kind.stored() => Some(Value::Ref(d.meta, if d.is_new.get() { [0; 16] } else { d.id.get() })),
                    _ if m.kind == Kind::Report && matches!(low, "схемакомпоновкиданных" | "datacompositionschema" | "компоновщикнастроек" | "settingscomposer") => self.report_prop(d, low)?,
                    _ => match m.field(low) { Some(i) => Some(d.fields.borrow()[i].clone()), None => match m.tabs.iter().position(|t| t.low == low) { Some(t) => Some(Value::Obj(d.tabs[t].clone())), None => self.shared(o, low)? } },
                }
            }
            Obj::Record(r) if r.tab.is_none() && self.meta(r.meta).kind == Kind::Ledger && self.sub_side(r.meta, low).is_some() => self.sub_side(r.meta, low).map(|s| Value::obj(Obj::Subs(o.clone(), s))),
            Obj::Record(r) | Obj::RecordManager(r) => self.row_get(r, low),
            Obj::Form(_) => self.form_prop(o, low)?,
            Obj::List(l) => self.list_get(l, low)?,
            Obj::RecordSet(s) => match low {
                "записывать" | "write" => Some(Value::Bool(s.write.get())),
                "блокироватьдляизменения" | "lockforupdate" if s.tab.is_none() => Some(Value::Bool(s.for_change.get())),
                "отбор" | "filter" if s.tab.is_none() => Some(Value::obj(Obj::Filter(o.clone()))),
                "дополнительныесвойства" | "additionalproperties" => Some(Value::Obj(s.extra.clone())),
                "записьисторииданных" | "datahistorywrite" if s.tab.is_none() => Some(self.history_word(o)?),
                "обменданными" | "dataexchange" => Some(Value::Obj(s.exchange.clone())),
                _ => self.shared(o, low)?,
            },
            _ => None,
        })
    }
    pub fn get(&self, v: &Value, low: &str) -> Res {
        let miss = || Exc::from("Поле объекта не обнаружено");
        let o = match v {
            Value::Ref(m, id) => {
                let o = self.meta(*m);
                if matches!(low, "ссылка" | "ref") { return Ok(v.clone()); }
                if let Some(i) = o.field(low) { return Ok(if *id == [0; 16] { db::default(&o.fields[i].ty) } else { self.fetch(*m, id, &o.fields[i..i + 1])?.map(|mut f| f.remove(0)).unwrap_or(Value::Undefined) }); }
                if matches!(low, "этогруппа" | "isfolder") && matches!(o.kind, Kind::Catalog | Kind::Chart) { return Ok(Value::Bool(false)) }
                if matches!(low, "версияданных" | "dataversion" | "предопределенный" | "predefined") && o.kind.stored() { return if *id == [0; 16] { Ok(if low.starts_with('в') || low.starts_with("da") { Value::str("") } else { Value::Bool(false) }) } else { self.get(&Value::Obj(self.new_data(*m, Some(*id))?), low) }; }
                if o.kind == Kind::Points { return self.point_get(*m, id, low).ok_or_else(miss) }
                if o.tabs.iter().any(|t| t.low == low) { return self.prop(&self.bare_data(*m, Some(*id))?, low)?.ok_or_else(miss); }
                return Err(miss());
            }
            Value::Sys(k, n) if &**k == "Картинка" && matches!(low, "вид" | "type") => return Ok(Value::Sys("ВидКартинки".into(), if n.is_empty() { "Пустая" } else { "ИзБиблиотеки" }.into())),
            Value::Sys(k, t) if &**k == crate::metadata::META => return self.meta_get(t, low)?.ok_or_else(miss),
            Value::Sys(k, t) if &**k == "РасширенноеИмяXML" => return crate::xdto::name_part(t, low).ok_or_else(miss),
            Value::Sys(k, t) if &**k == "ТипДанныхXML" => return crate::pieces::type_part(k, t, low).ok_or_else(miss),
            Value::Sys(k, t) if crate::sheet::look_get(k, t, low).is_some() => return crate::sheet::look_get(k, t, low).ok_or_else(miss),
            Value::Obj(o) => o,
            _ => return Err("Значение не является значением объектного типа".into()),
        };
        if let Some(v) = self.prop(o, low)? { return Ok(v); }
        match &**o {
            Obj::Data(d) if matches!(low, "версияданных" | "dataversion") && self.meta(d.meta).kind.stored() => Ok(Value::str(&d.version.get().map_or(String::new(), |v| format!("{:016x}", v[0])))),
            // a catalog without folders answers, too
            Obj::Data(d) if matches!(low, "этогруппа" | "isfolder") && matches!(self.meta(d.meta).kind, Kind::Catalog | Kind::Chart) => Ok(Value::Bool(false)),
            Obj::Data(_) if matches!(low, "предопределенный" | "predefined") => Ok(Value::Bool(self.get(v, "имяпредопределенныхданных").is_ok_and(|n| !matches!(n, Value::Str(s) if s.is_empty())))),
            Obj::RecordManager(r) if matches!(low, "исходныйключзаписи" | "sourcerecordkey") => { let old = matches!(self.get(v, "период"), Ok(Value::Date(d)) if d != 0) || self.meta(r.meta).fields.iter().filter(|f| f.role == crate::meta::Role::Dim).any(|f| self.get(v, &f.low).is_ok_and(|x| !x.eq(&crate::db::default(&f.ty)))); if old { self.record_key(r.meta, v) } else { self.record_key(r.meta, &Value::Undefined) } }
            Obj::Struct(s) => { let s = s.borrow(); key_at(&s, low).map(|i| s[i].value.clone()).ok_or_else(miss) },
            Obj::KeyValue(k, v) => match low { "ключ" | "key" => Ok(k.clone()), "значение" | "value" => Ok(v.clone()), _ => Err(miss()) },
            Obj::Items(f) => self.items_get(f, low).ok_or_else(miss),
            Obj::Choice(t) if matches!(low, "типзначения" | "valuetype") => Ok(Value::obj(Obj::Types(t.cols.borrow()[0].ty.clone()))),
            Obj::Item(f, 0) => self.form_prop(f, low)?.or_else(|| self.item_get(f, 0, low).ok()).ok_or_else(miss),
            Obj::Item(f, i) => self.item_get(f, *i, low),
            Obj::Commands(f) => self.commands_get(f, low).ok_or_else(miss),
            Obj::Command(f, i) => self.command_get(f, *i, low).ok_or_else(miss),
            Obj::Notify { method, target, extra, .. } => match low { "имяпроцедуры" | "procedurename" => Ok(Value::str(method)), "модуль" | "module" => Ok(target.clone()), "дополнительныепараметры" | "additionalparameters" => Ok(extra.clone()), _ => Err(miss()) },
            Obj::Managers(k) => self.cfg.find(*k, low).map(|i| Value::obj(Obj::Manager(i))).ok_or_else(miss),
            Obj::Manager(i) if self.meta(*i).kind == Kind::Calc && matches!(low, "перерасчеты" | "recalculations") => Ok(Value::obj(Obj::Recalcs(*i))),
            Obj::Manager(i) if self.meta(*i).kind == Kind::Process && matches!(low, "точкимаршрута" | "routepoints") => self.route(*i).map(|r| Value::obj(Obj::Manager(r.1))).ok_or_else(miss),
            Obj::Recalcs(i) => self.cfg.find(Kind::Recalc, &format!("{}.{low}", self.meta(*i).low)).map(|i| Value::obj(Obj::Manager(i))).ok_or_else(miss),
            Obj::Manager(i) => { let m = self.meta(*i); m.values.iter().find(|v| crate::fast::is(&v.0, low)).map(|v| Value::Ref(*i, v.2)).ok_or_else(miss) }
            Obj::Movements(d) => { let Obj::Data(d) = &**d else { return Err(miss()) }; let r = self.meta(d.meta).registers.iter().find(|r| self.meta(**r).low == low).ok_or_else(miss)?; Ok(Value::Obj(self.record_set(d, *r))) }
            Obj::User(_) => self.user_get(o, low).ok_or_else(miss),
            Obj::Filter(s) => { let Obj::RecordSet(r) = &**s else { return Err(miss()) }; self.meta(r.meta).field(low).filter(|i| self.in_filter(r.meta, *i)).map(|i| Value::obj(Obj::FilterItem(s.clone(), i))).ok_or_else(miss) }
            Obj::FilterItem(s, i) => { let Obj::RecordSet(r) = &**s else { return Err(miss()) }; let v = r.filter.borrow().iter().find(|f| f.0 == *i).map(|f| f.1.clone()); match low { "значение" | "value" => Ok(v.unwrap_or_else(|| db::default(&self.meta(r.meta).fields[*i].ty))), "использование" | "use" => Ok(Value::Bool(v.is_some())), "имя" | "name" | "путькданным" | "datapath" => Ok(Value::str(&self.meta(r.meta).fields[*i].name)), _ => Err(miss()) } }
            Obj::Session => { self.session_right(low, "get")?; self.session_get(low) }
            Obj::Moment(d, r) => match low { "дата" | "date" => Ok(Value::Date(*d)), "ссылка" | "ref" => Ok(r.clone()), _ => Err(miss()) },
            Obj::Bound(v, y) => match low { "значение" | "value" => Ok(v.clone()), "видграницы" | "boundarytype" => Ok(Value::Sys("ВидГраницы".into(), if *y { "Включая" } else { "Исключая" }.into())), _ => Err(miss()) },
            Obj::Subs(r, side) => Ok(self.sub_get(r, side, &self.sub_kind(r, low)?).unwrap_or(Value::Undefined)),
            Obj::MetaList(l) => crate::metadata::in_list(l, low).ok_or_else(miss),
            Obj::Sheet(_) => self.sheet_get(o, low)?.ok_or_else(miss),
            Obj::Part(_) => self.part_get(o, low).ok_or_else(miss),
            Obj::Params(p) => self.get(&Value::Obj(p.clone()), low),
            Obj::Band(p) => self.get(&Value::Obj(p.clone()), crate::sheet::band_ru(low).ok_or_else(miss)?),
            Obj::Area(s, a) => self.area_get(s, *a, low)?.ok_or_else(miss),
            Obj::Areas(s) => crate::sheet::areas(s).into_iter().find(|one| one.0.to_lowercase() == low).map(|one| one.1).ok_or_else(miss),
            Obj::Drawings(s) => self.drawings_get(s, low).ok_or_else(miss),
            Obj::Drawing(s, k) => self.drawing_get(s, *k, low)?.ok_or_else(miss),
            Obj::SysEnum(t) if crate::builtins::enum_free(t) => crate::sheet::look_value(&self.cfg, t, low).ok_or_else(miss),
            Obj::SysEnum(t) => Ok(Value::Sys(t.clone(), crate::builtins::enum_value(t, low).ok_or_else(miss)?.into())),
            Obj::Query { text, params, temps } => match low { "менеджервременныхтаблиц" | "temptablesmanager" => Ok(temps.borrow().clone().map_or(Value::Undefined, Value::Obj)), "текст" | "text" => Ok(Value::Str(text.borrow().clone())), "параметры" | "parameters" => Ok(Value::Obj(params.clone())), _ => Err(miss()) },
            Obj::Fixed(x) => self.get(&Value::Obj(x.clone()), low),
            Obj::Described(x) => self.get(&Value::Obj(x.clone()), &crate::settings::part_ru(low)),
            Obj::Say(x) => self.get(&Value::Obj(x.clone()), crate::builtins::say_ru(low)),
            Obj::Props(crate::ext::KIND | crate::ext::ISSUE, x) => self.get(&Value::Obj(x.clone()), crate::ext::prop_ru(low)),
            Obj::Props(k, x) => match crate::modes::prop_ru(k, low) { p if p == low && crate::plain::known(k).is_some() => self.get(&Value::Obj(x.clone()), &crate::plain::prop_ru(k, low).unwrap_or_else(|| low.into())), p => self.get(&Value::Obj(x.clone()), p) },
            Obj::JsonReader(r) => self.json_get(r, low)?.ok_or_else(miss),
            Obj::JsonWriter(w) if matches!(low, "проверятьструктуру" | "validatestructure") => Ok(Value::Bool(self.json_checks(w, None))),
            Obj::XmlWriter(_) => self.xml_get(o, low)?.ok_or_else(miss),
            Obj::Temps(_) if matches!(low, "таблицы" | "tables") => Ok(Value::obj(Obj::TempTables(o.clone()))),
            Obj::TempTable(_, n) => match low { "полноеимя" | "fullname" => Ok(Value::str(n)), "колонки" | "columns" => { let r = self.call_method(v, "ПолучитьДанные", vec![])?; self.get(&r, "колонки") } _ => Err(miss()) },
            Obj::Result(r) if matches!(low, "колонки" | "columns") => Ok(Value::obj(Obj::Array(RefCell::new(r.cols.iter().map(|c| Value::obj(Obj::Column(Box::new(crate::table::Column::free(&c.0, &c.1))))).collect())))),
            Obj::Column(c) => c.get(low).ok_or_else(miss),
            Obj::Picture(p) if matches!(low, "вид" | "type") => Ok(Value::Sys("ВидКартинки".into(), if p.is_some() { "Абсолютная" } else { "Пустая" }.into())),
            Obj::Selection { rows, list, at } => { let i = rows.cols.iter().position(|c| crate::fast::is(&c.0, low)).or_else(|| rows.cols.iter().position(|c| c.1.short && crate::query::shortly(&c.0.to_lowercase(), &c.1, low))).ok_or_else(miss)?; Ok(list.get(at.get().wrapping_sub(1)).map_or(Value::Undefined, |k| rows.rows[*k][i].clone())) }
            Obj::Row(c, v) => { let i = col_at(&c.borrow(), low).ok_or_else(miss)?; Ok(v.borrow()[i].clone()) }
            Obj::Table(t) if matches!(low, "индексы" | "indexes") => Ok(Value::obj(Obj::Own(crate::own::Own::Indexes(t.indexes.clone())))),
            Obj::Table(t) if matches!(low, "колонки" | "columns") => Ok(Value::obj(Obj::Columns(t.clone()))),
            Obj::Tree(t) => match low { "колонки" | "columns" => Ok(Value::obj(Obj::TreeColumns(o.clone()))), "строки" | "rows" => Ok(Value::Obj(t.rows.clone())), _ => Err(miss()) },
            Obj::Leaf(l) => self.leaf_get(l, low)?.ok_or_else(miss),
            Obj::TreeColumns(t) => self.get(&Value::obj(Obj::Columns(tree_cols(t))), low),
            Obj::Lock(l) => self.lock_get(l, low).ok_or_else(miss),
            Obj::Wire(t) => self.wire_get(o, t, low)?.ok_or_else(miss),
            Obj::Types(t) => self.types_get(t, low)?.ok_or_else(miss),
            Obj::NewAttr { name, ty, path, title } => Ok(match low { "имя" | "name" => Value::str(name), "типзначения" | "valuetype" => Value::obj(Obj::Types((**ty).clone())), "путь" | "path" => Value::str(path), "заголовок" | "title" => Value::str(title), "сохраняемыеданные" | "storeddata" => Value::Bool(false), _ => return Err(miss()) }),
            Obj::Columns(t) => { let c = t.cols.borrow(); c.iter().find(|c| *c.low == *low).map(|c| Value::obj(Obj::Column(Box::new(crate::table::Column::of(t, c))))).ok_or_else(miss) }
            Obj::Job(t) => self.job_get(t, low)?.ok_or_else(miss),
            Obj::Own(x) => self.own_get(x, low).ok_or_else(miss),
            Obj::File(p) => self.file_get(p, low).ok_or_else(miss),
            Obj::Match(f) => crate::regex::get(f, low).ok_or_else(miss),
            Obj::Error(x) => self.error_get(x, low).ok_or_else(miss),
            Obj::Deletion(_) | Obj::Recipients(..) | Obj::MsgWriter(_) | Obj::MsgReader(_) | Obj::XmlReader(_) => self.exchange_get(o, low)?.ok_or_else(miss),
            _ => Err(miss()),
        }
    }
    pub fn set(&self, v: &Value, low: &str, x: Value) -> Res<()> {
        let Value::Obj(o) = v else { return Err("Поле объекта недоступно для записи".into()) };
        match &**o {
            Obj::Data(_) | Obj::RecordSet(_) if self.shared_set(o, low, &x)? => {}
            // a module of a report puts another schema: the report is made by it
            Obj::Data(d) if self.meta(d.meta).kind == Kind::Report && matches!(low, "схемакомпоновкиданных" | "datacompositionschema") => { self.report_prop(d, low)?; d.vars.borrow_mut().insert("схемакомпоновкиданных".into(), x); }
            Obj::Data(d) => {
                let m = self.meta(d.meta);
                let i = m.field(low).filter(|_| low != "ссылка").ok_or("Поле объекта не обнаружено")?;
                d.fields.borrow_mut()[i] = db::fit(&m.fields[i].ty, &x);
            }
            Obj::Session => { self.session_right(low, "set")?; self.session_set(low, x)? }
            Obj::User(u) => self.user_set(u, low, &x)?,
            Obj::Sheet(s) => self.sheet_set(s, low, x)?,
            Obj::Part(p) => self.part_set(p, low, x)?,
            Obj::Job(t) => self.job_set(t, low, x)?,
            Obj::Params(p) => return self.set(&Value::Obj(p.clone()), low, x),
            Obj::Band(p) => return self.set(&Value::Obj(p.clone()), crate::sheet::band_ru(low).ok_or("Поле объекта не обнаружено")?, x),
            Obj::Area(s, a) => self.area_set(s, *a, low, x)?,
            Obj::Drawing(s, k) => self.drawing_set(s, *k, low, x)?,
            Obj::Form(_) => self.form_set(o, low, x)?,
            Obj::Item(f, 0) => self.form_set(f, low, x)?,
            Obj::Item(f, i) => self.item_set(f, *i, low, x)?,
            Obj::Command(f, i) => self.command_set(f, *i, low, x)?,
            Obj::List(l) => self.list_set(l, low, &x)?,
            Obj::Subs(r, side) => self.sub_set(r, side, self.sub_kind(r, low)?, Some(x))?,
            Obj::FilterItem(s, i) => match low { "значение" | "value" => self.filter(s, *i, Some(x))?, "использование" | "use" => if !truth(&x)? { self.filter(s, *i, None)? }, _ => return Err("Поле объекта не обнаружено".into()) },
            Obj::Record(r) | Obj::RecordManager(r) => self.row_set(r, low, x)?,
            Obj::RecordSet(s) if matches!(low, "записывать" | "write") => s.write.set(truth(&x)?),
            Obj::RecordSet(s) if s.tab.is_none() && matches!(low, "блокироватьдляизменения" | "lockforupdate") => s.for_change.set(truth(&x)?),
            Obj::Leaf(l) => { let i = col_at(&l.cols.borrow(), low).ok_or("Поле объекта не обнаружено")?; self.leaf_set(l, i, &x)? }
            Obj::Lock(l) => self.lock_set(l, low, x)?,
            Obj::Wire(t) => self.wire_set(o, t, low, x)?,
            Obj::Struct(s) => { let mut s = s.borrow_mut(); let i = key_at(&s, low).ok_or("Поле объекта не обнаружено")?; s[i].value = x }
            Obj::Row(c, v) => { let (i, x) = { let c = c.borrow(); let i = col_at(&c, low).ok_or("Поле объекта не обнаружено")?; (i, db::fit(&c[i].ty, &x)) }; v.put(c, o, i, x); }
            Obj::Query { text, .. } if matches!(low, "текст" | "text") => *text.borrow_mut() = self.text(&x)?.into(),
            Obj::Described(d) => self.set(&Value::Obj(d.clone()), &crate::settings::part_ru(low), x)?,
            Obj::Props(crate::ext::KIND, m) => self.set(&Value::Obj(m.clone()), crate::ext::prop_ru(low), x)?,
            Obj::Props(k, m) => match crate::modes::prop_ru(k, low) { p if p == low && crate::plain::known(k).is_some() => self.set(&Value::Obj(m.clone()), &crate::plain::prop_ru(k, low).unwrap_or_else(|| low.into()), x)?, p => self.set(&Value::Obj(m.clone()), p, x)? },
            Obj::JsonWriter(w) if matches!(low, "проверятьструктуру" | "validatestructure") => { self.json_checks(w, Some(truth(&x)?)); }
            Obj::XmlWriter(w) if matches!(low, "отступ" | "indent") => w.borrow_mut().pretty = truth(&x)?,
            Obj::Say(m) => self.set(&Value::Obj(m.clone()), crate::builtins::say_ru(low), x)?,
            Obj::Query { temps, .. } if matches!(low, "менеджервременныхтаблиц" | "temptablesmanager") => *temps.borrow_mut() = match x { Value::Undefined => None, Value::Obj(m) if matches!(&*m, Obj::Temps(_)) => Some(m), _ => return Err("Нужен МенеджерВременныхТаблиц".into()) },
            Obj::Recipients(..) if self.exchange_set(o, low, x.clone())? => {}
            Obj::Own(crate::own::Own::Plot(p)) => self.board_set(p, low, x)?,
            Obj::Column(c) => c.set(low, &x)?,
            Obj::Choice(t) if matches!(low, "типзначения" | "valuetype") => crate::form::choice_type(t, &x)?,
            _ => return Err("Поле объекта недоступно для записи".into()),
        }
        Ok(())
    }
    pub(crate) fn index(&self, o: &Value, i: &Value) -> Res {
        if let Value::Obj(x) = o {
            if let Obj::Fixed(x) = &**x { return self.index(&Value::Obj(x.clone()), i); }
            if let Obj::Map(m) = &**x { let m = m.borrow(); return Ok(m.index.get(&Key::of(i)).and_then(|k| m.items[*k].as_ref()).map_or(Value::Undefined, |x| x.1.clone())); }
            if let (Obj::Subs(r, side), Value::Ref(..)) = (&**x, i) { return Ok(self.sub_get(r, side, i).unwrap_or(Value::Undefined)); }
            if let (Obj::Selection { rows, list, at }, Value::Num(_)) = (&**x, i) { return Ok(list.get(at.get().wrapping_sub(1)).and_then(|k| rows.rows[*k].get(idx(i).ok()?)).cloned().ok_or("Индекс за границами")?); }
            if let (Obj::Row(_, v) | Obj::Leaf(Leaf { cells: v, .. }), Value::Num(_)) = (&**x, i) { return Ok(v.borrow().get(idx(i)?).cloned().ok_or("Индекс за границами")?); }
        }
        if let Value::Str(s) = i { return self.get(o, &crate::fast::low(s)).map_err(|x| named(x, s)); }
        self.nth(o, idx(i)?)?.ok_or_else(|| "Индекс находится за границами массива".into())
    }
    /// The element of a collection, for `Для Каждого` and `[i]`.
    pub(crate) fn nth(&self, c: &Value, i: usize) -> Res<Option<Value>> {
        let Value::Obj(o) = c else { return Err("Итератор для значения не определен".into()) };
        Ok(match &**o {
            Obj::Array(a) => a.borrow().get(i).cloned(),
            Obj::Fixed(x) => return self.nth(&Value::Obj(x.clone()), i),
            Obj::Filter(s) => { let Obj::RecordSet(r) = &**s else { return Ok(None) }; (0..self.meta(r.meta).fields.len()).filter(|k| self.in_filter(r.meta, *k)).nth(i).map(|k| Value::obj(Obj::FilterItem(s.clone(), k))) }
            Obj::Struct(s) => s.borrow().get(i).map(|n| Value::obj(Obj::KeyValue(Value::Str(n.name.clone()), n.value.clone()))),
            Obj::Map(m) => { let mut m = m.borrow_mut(); if m.items.len() != m.index.len() { m.close_up() } m.items.get(i).and_then(Option::as_ref).map(|(k, v)| Value::obj(Obj::KeyValue(k.clone(), v.clone()))) }
            Obj::RecordSet(s) => { let r = s.rows.borrow().get(i).cloned(); if let Some(r) = &r { s.dress_row(r) } r.map(Value::Obj) }
            Obj::Table(t) | Obj::Choice(t) => t.rows.borrow().get(i).cloned().map(Value::Obj),
            Obj::TempTables(t) => { let Obj::Temps(m) = &**t else { return Ok(None) }; m.names().into_iter().nth(i).map(|n| Value::obj(Obj::TempTable(t.clone(), n))) }
            Obj::MetaList(l) => l.get(i).map(|p| crate::metadata::value(p)),
            Obj::Own(x) => self.own_nth(x, i),
            Obj::UserRoles(u) => self.nth_role(u, i),
            Obj::Part(p) => p.items.borrow().get(i).cloned().map(|v| crate::dcs::from(o, v)),
            Obj::Items(f) => self.nth_item(f, i),
            Obj::Commands(f) => self.nth_command(f, i),
            // the values of an enumeration in their order
            Obj::Manager(m) if self.meta(*m).kind.listed() => self.meta(*m).values.get(i).map(|v| Value::Ref(*m, v.2)),
            Obj::SysEnum(t) if crate::builtins::enum_nth(t, 0).is_some() => crate::builtins::enum_nth(t, i).map(|v| Value::Sys(t.clone(), v.into())),
            // the sets of records of a document, a set for each of its registers
            Obj::Movements(d) => { let Obj::Data(d) = &**d else { return Ok(None) }; self.meta(d.meta).registers.get(i).map(|r| Value::Obj(self.record_set(d, *r))) }
            Obj::Areas(s) => crate::sheet::areas(s).into_iter().nth(i).map(|one| one.1),
            Obj::Drawings(s) => self.drawings_nth(s, i),
            Obj::Wire(t) => return self.wire_nth(t, i),
            Obj::Branch(b) => b.rows.rows.borrow().get(i).cloned().map(Value::Obj),
            Obj::TreeColumns(t) => return self.nth(&Value::obj(Obj::Columns(tree_cols(t))), i),
            Obj::Locks(l) => l.borrow().get(i).cloned().map(Value::Obj),
            Obj::Recipients(n, _) => n.borrow().get(i).cloned(),
            Obj::Columns(t) => t.cols.borrow().get(i).map(|c| Value::obj(Obj::Column(Box::new(crate::table::Column::of(t, c))))),
            Obj::Row(_, v) | Obj::Leaf(Leaf { cells: v, .. }) => v.borrow().get(i).cloned(),
            Obj::Subs(r, side) => self.sub_list(r, side).into_iter().nth(i).map(|(k, v)| Value::obj(Obj::KeyValue(k, v))),
            _ => return Err("Итератор для значения не определен".into()),
        })
    }
    /// Whether the filter of a set of records has an element for this field.
    fn in_filter(&self, meta: usize, i: usize) -> bool { let m = self.meta(meta); if m.kind == Kind::Recalc { i == 0 } else { m.fields[i].role == Role::Dim || matches!(m.fields[i].low.as_str(), "регистратор" | "период") } }
    fn has_method(&self, o: &Obj, low: &str) -> bool {
match o {
            Obj::Data(d) if matches!(low, "моментвремени" | "pointintime") => self.meta(d.meta).kind == Kind::Document,
            Obj::Data(_) => matches!(low, "свойство" | "property" | "модифицированность" | "modified" | "скомпоноватьрезультат" | "composeresult" | "получитьмакет" | "gettemplate" | "записать" | "write" | "этоновый" | "isnew" | "заблокировать" | "lock" | "разблокировать" | "unlock" | "заблокирован" | "islocked" | "удалить" | "delete" | "прочитать" | "read" | "метаданные" | "metadata" | "проверитьзаполнение" | "checkfilling" | "заполнить" | "fill" | "установитьпометкуудаления" | "setdeletionmark" | "скопировать" | "copy" | "установитьновыйномер" | "setnewnumber" | "установитьновыйкод" | "setnewcode" | "установитьссылкунового" | "setnewobjectref" | "получитьссылкунового" | "getnewobjectref" | "выполнитьзадачу" | "executetask"),
            Obj::RecordSet(s) => matches!(low, "модифицированность" | "modified" | "записать" | "write" | "добавить" | "add" | "добавитьприход" | "addreceipt" | "добавитьрасход" | "addexpense" | "добавитьдебет" | "adddebit" | "добавитькредит" | "addcredit" | "количество" | "count" | "очистить" | "clear" | "выгрузить" | "unload" | "загрузить" | "load" | "метаданные" | "metadata") || s.tab.is_none() && matches!(low, "прочитать" | "read"),
            Obj::Form(_) => crate::form::form_method(low),
            Obj::Manager(_) => crate::plain::of_manager(low),
            _ => false,
        }
    }

    /// For a program around the runtime, such as a window: calls a method of a value by its name.
    pub fn call_method(&self, v: &Value, name: &str, mut args: Vec<Value>) -> Res { self.method(v, &Sym::new(name), &mut args) }
    /// A new object of a catalog or a document, not saved yet.
    pub fn create_object(&self, meta: usize) -> Res { Ok(Value::Obj(self.new_data(meta, None)?)) }
    pub(crate) fn method(&self, v: &Value, n: &Sym, a: &mut Vec<Value>) -> Res {
        self.method_in(v, n, a).or_else(|x| if x.text == "Метод объекта не обнаружен" { self.later_method(v, &n.low, a).unwrap_or(Err(x)) } else { Err(x) }).map_err(|x| named(x, &n.name))
    }
    fn method_in(&self, v: &Value, n: &Sym, a: &mut Vec<Value>) -> Res {
        let miss = || Exc::from("Метод объекта не обнаружен");
        if let Value::Obj(o) = v {
            if let Obj::Module(i) = &**o {
                let m = self.module(*i)?;
                let Some(f) = m.method(&n.low).filter(|f| f.export) else { return Err(miss()) };
                return self.reused(*i, &n.low, f.func, a, |a| self.run_method(m, f, a, None));
            }
        }
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let o = match v {
            Value::Ref(m, id) => return match &*n.low {
                "пустая" | "isempty" => Ok(Value::Bool(*id == [0; 16])),
                "получитьобъект" | "getobject" => if self.fetch(*m, id, &self.meta(*m).fields[..1])?.is_some() { Ok(Value::Obj(self.new_data(*m, Some(*id))?)) } else { Ok(Value::Undefined) },
                "метаданные" | "metadata" => Ok(self.meta_value(*m)),
                "моментвремени" | "pointintime" if self.meta(*m).kind == Kind::Document => self.moment(&self.get(v, "дата")?, v),
                "уникальныйидентификатор" | "uuid" => Ok(value::uuid(id)),
                low => self.above_call(v, *m, low, a)?.ok_or_else(miss),
            },
            Value::Sys(k, t) if &**k == crate::metadata::META => return self.meta_call(t, &n.low, a)?.ok_or_else(miss),
            Value::Sys(k, _) if matches!(&**k, "Цвет" | "Шрифт") && matches!(&*n.low, "получитьабсолютный" | "getabsolute") => return Ok(v.clone()),
            Value::Obj(o) => o,
            _ => return Err("Значение не является значением объектного типа".into()),
        };
        Ok(match (&**o, &*n.low) {
            (Obj::Users | Obj::User(_) | Obj::UserRoles(_), low) => return self.users_call(o, low, a)?.ok_or_else(miss),
            (Obj::Settings(s), low) => return self.settings_call(*s, low, a)?.ok_or_else(miss),
            (Obj::Managers(Kind::Exchange), low) if !matches!(low, "типвсессылки" | "allrefstype") => return self.exchange_call(None, low, a)?.ok_or_else(miss),
            (Obj::Changes { .. } | Obj::Recipients(..) | Obj::MsgWriter(_) | Obj::MsgReader(_) | Obj::XmlWriter(_) | Obj::XmlReader(_), low) => return self.exchange_method(o, low, a)?.ok_or_else(miss),
            (Obj::MetaList(l), low) => return self.meta_list_call(l, low, a)?.ok_or_else(miss),
            (Obj::Part(_), low) => return self.part_call(o, low, a)?.ok_or_else(miss),
            (Obj::Session, "очистить" | "clear") => { let l = crate::jobs::need(a, 0)?; for i in 0.. { let Some(n) = self.nth(l, i)? else { break }; let n = self.text(&n)?.to_lowercase(); self.session_right(&n, "set")?; self.session.borrow_mut().remove(&*n); } Value::Undefined }
            (Obj::Managers(k), "типвсессылки" | "allrefstype") => Value::obj(Obj::Types(Ty { refs: self.cfg.objects.iter().enumerate().filter(|o| o.1.kind == *k).map(|o| o.0).collect(), ..Default::default() })),
            (Obj::Managers(Kind::Process), "типвсессылкиточекмаршрутабизнеспроцессов" | "allroutepointsrefstype") => Value::obj(Obj::Types(Ty::refs((0..self.cfg.objects.len()).filter(|i| self.meta(*i).kind == Kind::Points).collect()))),
            (Obj::Manager(i), "получитькартумаршрута" | "getroutemap") => self.route_map(*i, None)?,
            (Obj::Manager(i), "пустойключ" | "emptykey") if self.meta(*i).kind.register() => self.record_key(*i, &Value::Undefined)?,
            (Obj::Manager(i), "создатьключзаписи" | "createrecordkey") if self.meta(*i).kind.register() => self.record_key(*i, crate::jobs::need(a, 0)?)?,
            (Obj::Manager(i), "получитьименапредопределенных" | "getpredefinednames") => Value::obj(Obj::Array(RefCell::new(self.meta(*i).values.iter().map(|v| Value::str(&v.0)).collect()))),
            (Obj::Own(x), low) => return self.own_call(x, low, a)?.ok_or_else(miss),
            (Obj::Props("СеансИнформационнойБазы", _), "получитьфоновоезадание" | "getbackgroundjob") => self.get(&Value::Obj(o.clone()), "фоновоезадание")?,
            (Obj::Props(crate::ext::KIND, _), low) => return self.extension_call(o, low, a)?.ok_or_else(miss),
            (Obj::Props(k, _), low) if crate::plain::known(k).is_some() => return self.plain_call(k, o, low, a)?.ok_or_else(miss),
            (Obj::Props("ОкноКлиентскогоПриложения", _), low) => return self.window_call(o, low)?.ok_or_else(miss),
            (Obj::Job(t), low) => return self.job_call(o, t, low, a)?.ok_or_else(miss),
            (Obj::Data(d), "скомпоноватьрезультат" | "composeresult") if self.meta(d.meta).kind == Kind::Report => { let s = need(0)?.clone(); self.compose_report(o, &s)?; Value::Undefined }
            (Obj::Sheet(_), low) => return self.sheet_call(o, low, a)?.ok_or_else(miss),
            (Obj::Params(p), low) => return self.params_method(p, low, a)?.ok_or_else(miss),
            (Obj::Area(s, r), low) => return self.area_call(s, *r, low, a)?.ok_or_else(miss),
            (Obj::Areas(s), low) => return self.areas_call(s, low, a)?.ok_or_else(miss),
            (Obj::Drawings(s), low) => return self.drawings_call(s, low, a)?.ok_or_else(miss),
            (Obj::Drawing(s, k), low) => return self.drawing_call(s, *k, low, a)?.ok_or_else(miss),
            (Obj::Picture(p), low) => return self.picture_call(p, low, a)?.ok_or_else(miss),
            (Obj::Store(b), "получить" | "get") => self.store_value(b)?,
            (Obj::Error(x), low) => return self.error_call(x, low, a)?.ok_or_else(miss),
            (Obj::JsonReader(r), low) => return self.json_read_call(r, low, a)?.ok_or_else(miss),
            (Obj::JsonWriter(w), low) => return self.json_write_call(w, low, a)?.ok_or_else(miss),
            (Obj::SysEnum(t), low) if &**t == "СериализаторXDTO" => return self.xdto_call(low, a)?.ok_or_else(miss),
            (Obj::SysEnum(t), low) if &**t == "ОбработкаОшибок" => return self.error_text(low, a).ok_or_else(miss)?,
            (Obj::Match(f), low) => return crate::regex::groups(f, low).ok_or_else(miss),
            (Obj::File(p), low) => return self.file_call(p, low, a)?.ok_or_else(miss),
            (Obj::TextIn(r), low) => return self.reader_call(r, low, a)?.ok_or_else(miss),
            (Obj::Port(p), low) => return self.port_call(p, low, a)?.ok_or_else(miss),
            (Obj::Receipt(r), low) => return self.receipt_call(r, low, a)?.ok_or_else(miss),
            (Obj::Label(r), low) => return self.label_call(r, low, a)?.ok_or_else(miss),
            (Obj::TextOut(w), low) => return self.writer_call(w, low, a)?.ok_or_else(miss),
            (Obj::Wire(t), low) => return self.wire_call(o, t, low, a)?.ok_or_else(miss),
            (Obj::Bytes(b), low) => return self.bytes_call(b, low, a)?.ok_or_else(miss),
            (Obj::Text(t), "показать" | "show") => { let title = arg(0).map_or(Ok(String::new()), |v| self.text(v))?; self.show_words(&t.borrow(), &title)?; Value::Undefined }
            (Obj::Text(t), low) => return self.text_call(t, low, a)?.ok_or_else(miss),
            (Obj::Manager(i), "получитьформу" | "getform") => return self.form_of_manager(*i, a),
            (Obj::Manager(i), "получитьмакет" | "gettemplate") => return self.template(Some(*i), &self.text(need(0)?)?),
            // the data of a form that hold an object know the names of its fields
            (Obj::Data(_) | Obj::Record(_) | Obj::Row(..), "свойство" | "property") => { let x = self.get(v, &self.text(need(0)?)?.to_lowercase()); let there = Value::Bool(x.is_ok()); if let (Ok(x), Some(to)) = (x, a.get_mut(1)) { *to = x } there }
            (Obj::Data(d), "получитьмакет" | "gettemplate") => return self.template(Some(d.meta), &self.text(need(0)?)?),
            (Obj::Form(_), low) => return self.form_call(o, low, a)?.ok_or_else(miss),
            (Obj::Items(f), low) => return self.items_call(f, low, a)?.ok_or_else(miss),
            (Obj::Item(f, i), low) if low.contains("границывыделения") || low.contains("selectionbounds") => return self.caret_call(f, *i, low, a).unwrap_or_else(|| Err(miss())),
            (Obj::Item(f, i), low) => return self.item_call(f, *i, low, a)?.ok_or_else(miss),
            (Obj::Commands(f), low) => return self.commands_call(f, low, a)?.ok_or_else(miss),
            (Obj::List(l), low) if low.contains("ограниченияиспользования") || low.contains("userestrictions") => return crate::aspects::list_limits(l, low, a).unwrap_or_else(|| Err(miss())),
            (Obj::List(l), "обновить" | "refresh") => { l.stale.set(true); Value::Undefined }
            (Obj::Choice(t), low) => return self.choice_call(t, low, a),
            (Obj::Manager(i), low) => {
                if let Some(v) = self.manager(*i, low, a)? { return Ok(v); }
                let md = self.meta_module(*i, true)?.filter(|m| m.method(low).is_some_and(|f| f.export)).ok_or_else(miss)?;
                return self.call_module(md, low, a, Some(o.clone()));
            }
            (Obj::FilterItem(s, i), "установить" | "set") => { self.filter(s, *i, if arg(1).map_or(Ok(true), truth)? { Some(need(0)?.clone()) } else { None })?; Value::Undefined }
            (Obj::Filter(s), "количество" | "count") => { let Obj::RecordSet(r) = &**s else { return Err(miss()) }; Value::int((0..self.meta(r.meta).fields.len()).filter(|k| self.in_filter(r.meta, *k)).count() as i64) }
            (Obj::Filter(_), "найти" | "find") => { let n = self.text(need(0)?)?.to_lowercase(); self.get(v, &n).unwrap_or(Value::Undefined) }
            (Obj::Filter(s), "сбросить" | "reset") => { if let Obj::RecordSet(s) = &**s { s.filter.borrow_mut().clear() } Value::Undefined }
            (Obj::Record(r), "получитьбазу" | "getbase" | "получитьданныеграфика" | "getscheduledata") if r.tab.is_none() && self.meta(r.meta).kind == Kind::Calc => self.of_record(r, &n.low, a)?,
            (Obj::RecordManager(r), "записать" | "write") => { self.write_record(r, arg(0).map_or(Ok(true), truth)?)?; Value::Undefined }
            (Obj::RecordManager(r), "прочитать" | "read") => { self.read_record(r)?; Value::Undefined }
            (Obj::RecordManager(r), "удалить" | "delete") => { let s = self.key_set(r)?; self.write_set(&s, true)?; Value::Undefined }
            (Obj::RecordManager(r), "выбран" | "selected") => Value::Bool(self.find_record(r)?.is_some()),
            (Obj::Data(d), "моментвремени" | "pointintime") if self.meta(d.meta).kind == Kind::Document => self.moment(&self.get(v, "дата")?, &self.get(v, "ссылка")?)?,
            (Obj::Data(d), "получитьформу" | "getform") => self.form_of(v, d.meta, arg(0))?,
            (Obj::Data(d), low) => {
                if let Some(v) = self.object_method(o, d, low, a)? { return Ok(v); }
                let m = self.meta_module(d.meta, false)?.filter(|m| m.method(low).is_some_and(|f| f.export)).ok_or_else(miss)?;
                return self.call_module(m, low, a, Some(o.clone()));
            }
            (Obj::Movements(d), "записать" | "write") => {
                let Obj::Data(d) = &**d else { return Err(miss()) };
                self.atomic(|| self.write_sets(d))?;
                Value::Undefined
            }
            (Obj::Movements(d), "количество" | "count") => { let Obj::Data(d) = &**d else { return Err(miss()) }; Value::int(self.meta(d.meta).registers.len() as i64) }
            (Obj::Movements(_), "найти" | "find") => { let name = self.text(need(0)?)?.to_lowercase(); self.get(v, &name).unwrap_or(Value::Undefined) }
            (Obj::Moment(..), "сравнить" | "compare") => {
                let key = |v: &Value| match v { Value::Obj(o) => match &**o { Obj::Moment(d, r) => Ok((*d, db::to_sql(&self.cfg, r)?)), _ => Err(Exc::from("Нужен момент времени")) }, _ => Err(Exc::from("Нужен момент времени")) };
                let (a, b) = (key(v)?, key(need(0)?)?);
                let bytes = |s: Sql| if let Sql::Blob(b) = s { b } else { vec![] };
                Value::int((a.0, bytes(a.1)).cmp(&(b.0, bytes(b.1))) as i64)
            }
            (Obj::Subs(r, side), low) => match low {
                "вставить" | "insert" => { self.sub_set(r, side, need(0)?.clone(), Some(arg(1).cloned().unwrap_or(Value::Undefined)))?; Value::Undefined }
                "удалить" | "delete" => { self.sub_set(r, side, need(0)?.clone(), None)?; Value::Undefined }
                "очистить" | "clear" => { for (k, _) in self.sub_list(r, side) { self.sub_set(r, side, k, None)? } Value::Undefined }
                "получить" | "get" => self.sub_get(r, side, need(0)?).unwrap_or(Value::Undefined),
                "количество" | "count" => Value::int(self.sub_list(r, side).len() as i64),
                _ => return Err(miss()),
            },
            (Obj::RecordSet(s), "добавитьприход" | "addreceipt" | "добавитьрасход" | "addexpense" | "добавитьдебет" | "adddebit" | "добавитькредит" | "addcredit") if self.meta(s.meta).field("виддвижения").is_some() => {
                let r = self.method(v, &Sym::new("Добавить"), &mut vec![])?;
                self.set(&r, "виддвижения", Value::int(matches!(&*n.low, "добавитьрасход" | "addexpense" | "добавитькредит" | "addcredit") as i64))?;
                r
            }
            (Obj::RecordSet(s), low) => match low {
                "добавить" | "add" => {
                    let r = self.new_record(s.meta, s.tab);
                    self.row_set(&r, "номерстроки", Value::int(s.rows.borrow().len() as i64 + 1)).or_else(|x| if s.tab.is_some() { Err(x) } else { Ok(()) })?;
                    let r = Rc::new(Obj::Record(r));
                    s.dress_row(&r);
                    s.rows.borrow_mut().push(r.clone());
                    Value::Obj(r)
                }
                "количество" | "count" => Value::int(s.rows.borrow().len() as i64),
                "получить" | "get" => { let k = idx(need(0)?)?; self.nth(&Value::Obj(o.clone()), k)?.ok_or("Индекс за границами")? }
                "очистить" | "clear" => { s.rows.borrow_mut().clear(); Value::Undefined }
                // some of the rows, or some of the columns: as a table of values does it
                "выгрузить" | "unload" if arg(0).is_some_and(|v| !matches!(v, Value::Undefined)) || arg(1).is_some() => {
                    let all = self.call_method(&Value::Obj(o.clone()), "Выгрузить", vec![])?;
                    let some = match arg(0) { Some(Value::Obj(x)) => match &**x { Obj::Array(x) => { let s = s.rows.borrow().clone(); let at: Vec<Value> = x.borrow().iter().filter_map(|v| if let Value::Obj(r) = v { s.iter().position(|x| Rc::ptr_eq(x, r)).map(|n| Value::int(n as i64)) } else { None }).collect(); let mut v = vec![]; for n in at { v.push(self.call_method(&all, "Получить", vec![n])?) } Value::obj(Obj::Array(RefCell::new(v))) } _ => Value::Obj(x.clone()) }, _ => Value::Undefined };
                    self.call_method(&all, "Скопировать", vec![some, arg(1).cloned().unwrap_or(Value::Undefined)])?
                }
                "выгрузить" | "unload" => {
                    let f = match s.tab { Some(t) => &self.meta(s.meta).tabs[t].fields, None => &self.meta(s.meta).fields };
                    let t = Table::default();
                    t.cols.borrow_mut().extend(f.iter().map(|f| Col { name: Text::from(&*f.name), low: Text::from(&*f.low), ty: f.ty.clone() }).chain(s.more.borrow().iter().cloned()));
                    s.dress();
                    for r in s.rows.borrow().iter() { t.push(f.iter().map(|f| &*f.low).chain(s.more.borrow().iter().map(|c| &*c.low)).map(|n| self.get(&Value::Obj(r.clone()), n)).collect::<Res<_>>()?); }
                    Value::obj(Obj::Table(t))
                }
                "загрузить" | "load" => {
                    let Value::Obj(x) = need(0)? else { return Err("Нужна таблица значений".into()) };
                    let Obj::Table(t) = &**x else { return Err("Нужна таблица значений".into()) };
                    let mut rows = vec![];
                    for (i, r) in t.rows.borrow().iter().enumerate() {
                        let n = self.new_record(s.meta, s.tab);
                        for f in self.fields_of(&n) {
                            if let Some(c) = t.col(&f.low) { if let Obj::Row(_, v) = &**r { let v = v.borrow()[c].clone(); self.row_set(&n, &f.low, v)?; } }
                        }
                        if s.tab.is_some() { self.row_set(&n, "номерстроки", Value::int(i as i64 + 1))?; }
                        let n = Rc::new(Obj::Record(n));
                        s.dress_row(&n);
                        if let (Obj::Record(n), Obj::Row(_, v)) = (&*n, &**r) { for x in s.more.borrow().iter() { if let Some(c) = t.col(&x.low) { n.more_set(&x.low, &v.borrow()[c]); } } }
                        rows.push(n);
                    }
                    *s.rows.borrow_mut() = rows;
                    Value::Undefined
                }
                "свернуть" | "groupby" => { let t = self.call_method(&Value::Obj(o.clone()), "Выгрузить", vec![])?; self.call_method(&t, "Свернуть", std::mem::take(a))?; self.call_method(&Value::Obj(o.clone()), "Загрузить", vec![t])? }
                "записать" | "write" if s.tab.is_none() && self.meta(s.meta).kind == Kind::Calc => {
                    let on = |i: usize, z: bool| arg(i).map_or(Ok(z), truth);
                    self.write_set_as(o, on(0, true)?, [on(1, false)?, on(2, true)?, on(3, true)?])?;
                    Value::Undefined
                }
                "получитьдополнение" | "getaddition" if s.tab.is_none() && self.meta(s.meta).kind == Kind::Calc => self.addition(s)?,
                "записать" | "write" if s.tab.is_none() => { self.write_set_by(o, arg(0))?; Value::Undefined }
                "модифицированность" | "modified" if s.tab.is_none() => {
                    let rows = |v: &[Rc<Obj>]| -> Vec<Vec<Value>> { v.iter().filter_map(|r| if let Obj::Record(r) = &**r { Some(r.fields.borrow().clone()) } else { None }).collect() };
                    let (x, y, f) = (rows(&s.rows.borrow()), rows(&self.stored_rows(s)?), &self.meta(s.meta).fields);
                    Value::Bool(x.len() != y.len() || x.iter().zip(&y).any(|(x, y)| f.iter().zip(x).zip(y).any(|((f, x), y)| !self.alike(&f.ty, x, y))))
                }
                "прочитать" | "read" if s.tab.is_none() => { let r = self.stored_rows(s)?; *s.rows.borrow_mut() = r; Value::Undefined }
                "метаданные" | "metadata" if s.tab.is_none() => self.meta_value(s.meta),
                "удалить" | "delete" => {
                    let k = match need(0)? { Value::Obj(x) => s.rows.borrow().iter().position(|r| Rc::ptr_eq(r, x)).ok_or("Строка не из этой коллекции")?, v => idx(v)? };
                    if k >= s.rows.borrow().len() { return Err("Индекс за границами".into()); }
                    s.rows.borrow_mut().remove(k);
                    if s.tab.is_some() { for (i, r) in s.rows.borrow().iter().enumerate() { if let Obj::Record(r) = &**r { self.row_set(r, "номерстроки", Value::int(i as i64 + 1))?; } } }
                    Value::Undefined
                }
                "индекс" | "indexof" => Value::int(match need(0)? { Value::Obj(x) => s.rows.borrow().iter().position(|r| Rc::ptr_eq(r, x)).map_or(-1, |i| i as i64), _ => -1 }),
                "найтистроки" | "findrows" => {
                    let Value::Obj(w) = need(0)? else { return Err("Нужна структура".into()) };
                    let Obj::Struct(w) = &**w else { return Err("Нужна структура".into()) };
                    let mut out = vec![];
                    s.dress();
                    for r in s.rows.borrow().iter() { let v = Value::Obj(r.clone()); let mut ok = true; for n in w.borrow().iter() { ok &= self.get(&v, &n.low)?.eq(&n.value) } if ok { out.push(v) } }
                    Value::obj(Obj::Array(RefCell::new(out)))
                }
                "найти" | "find" if s.tab.is_some() => {
                    let names: Vec<String> = match arg(1) { Some(n) => self.text(n)?.split(',').map(|n| n.trim().to_lowercase()).collect(), None => self.meta(s.meta).tabs[s.tab.unwrap_or(0)].fields.iter().map(|f| f.low.clone()).collect() };
                    let mut hit = Value::Undefined;
                    s.dress();
                    'rows: for r in s.rows.borrow().iter() { let v = Value::Obj(r.clone()); for n in &names { if self.get(&v, n)?.eq(need(0)?) { hit = v; break 'rows } } }
                    hit
                }
                "вставить" | "insert" | "сдвинуть" | "move" if s.tab.is_some() => {
                    let from = match need(0)? { Value::Obj(x) => s.rows.borrow().iter().position(|r| Rc::ptr_eq(r, x)).ok_or("Строка не из этой коллекции")?, v => idx(v)? };
                    let len = s.rows.borrow().len();
                    let r = if matches!(low, "вставить" | "insert") {
                        if from > len { return Err("Индекс за границами".into()); }
                        let r = Rc::new(Obj::Record(self.new_record(s.meta, s.tab)));
                        s.rows.borrow_mut().insert(from, r.clone());
                        Value::Obj(r)
                    } else {
                        let to = secs(need(1)?)? + from as i64;
                        if from >= len || to < 0 || to >= len as i64 { return Err("Индекс за границами".into()); }
                        let r = s.rows.borrow_mut().remove(from);
                        s.rows.borrow_mut().insert(to as usize, r);
                        Value::Undefined
                    };
                    for (i, r) in s.rows.borrow().iter().enumerate() { if let Obj::Record(r) = &**r { self.row_set(r, "номерстроки", Value::int(i as i64 + 1))?; } }
                    r
                }
                "выгрузитьколонку" | "unloadcolumn" => {
                    let f = self.text(need(0)?)?.to_lowercase();
                    Value::obj(Obj::Array(RefCell::new(s.rows.borrow().iter().map(|r| self.get(&Value::Obj(r.clone()), &f)).collect::<Res<_>>()?)))
                }
                "сортировать" | "sort" => {
                    let by: Vec<(String, bool)> = self.text(need(0)?)?.split(',').map(|x| { let mut w = x.split_whitespace(); (w.next().unwrap_or("").to_lowercase(), matches!(w.next().map(str::to_lowercase).as_deref(), Some("убыв" | "desc"))) }).filter(|x| !x.0.is_empty()).collect();
                    let mut all = vec![];
                    for r in s.rows.borrow().iter() { all.push((by.iter().map(|b| match self.get(&Value::Obj(r.clone()), &b.0)? { v @ Value::Ref(..) => Ok(Value::str(&self.text(&v)?.to_lowercase())), v => Ok(v) }).collect::<Res<Vec<_>>>()?, r.clone())) }
                    all.sort_by(|a, b| by.iter().enumerate().map(|(i, k)| { let o = a.0[i].order(&b.0[i]); if k.1 { o.reverse() } else { o } }).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
                    *s.rows.borrow_mut() = all.into_iter().map(|x| x.1).collect();
                    if s.tab.is_some() { for (i, r) in s.rows.borrow().iter().enumerate() { if let Obj::Record(r) = &**r { self.row_set(r, "номерстроки", Value::int(i as i64 + 1))?; } } }
                    Value::Undefined
                }
                "найтипоидентификатору" | "findbyid" if matches!(arg(0), Some(Value::Undefined)) => Value::Undefined,
                "найтипоидентификатору" | "findbyid" => { let k = idx(need(0)?)?; s.dress(); let r = { let s = s.rows.borrow(); s.iter().find(|r| row_id(r) == k).or(s.get(k)).cloned() }; r.map_or(Value::Undefined, Value::Obj) }
                "итог" | "total" => {
                    let f = self.text(need(0)?)?.to_lowercase();
                    let mut t = rust_decimal::Decimal::ZERO;
                    for r in s.rows.borrow().iter() { t += num(&self.get(&Value::Obj(r.clone()), &f)?)?; }
                    Value::Num(t)
                }
                _ => {
                    let m = if s.tab.is_none() { self.meta_module(s.meta, false)? } else { None };
                    let m = m.filter(|m| m.method(low).is_some_and(|f| f.export)).ok_or_else(miss)?;
                    return self.call_module(m, low, a, Some(o.clone()));
                }
            },
            // a table that is gone: its columns are left
            (Obj::Row(c, _), "владелец" | "owner") => Value::obj(Obj::Table(crate::objects::Table { cols: c.clone(), rows: c.lines().unwrap_or_default(), ..Default::default() })),
            (Obj::Leaf(l), "владелец" | "owner") => Value::obj(Obj::Tree(Tree { cols: l.cols.clone(), rows: l.cols.top().unwrap_or_else(|| Rc::new(Obj::Branch(Branch { rows: crate::objects::Table { cols: l.cols.clone(), ..Default::default() }, owner: None }))) })),
            (Obj::Record(_) | Obj::Row(..) | Obj::Leaf(_), "получитьидентификатор" | "getid") => Value::int(row_id(o) as i64),
            (Obj::Table(_), "найтипоидентификатору" | "findbyid") if matches!(arg(0), Some(Value::Undefined)) => Value::Undefined,
            (Obj::Table(t), "найтипоидентификатору" | "findbyid") => { let k = idx(need(0)?)?; let r = { let t = t.rows.borrow(); t.iter().find(|r| row_id(r) == k).or(t.get(k)).cloned() }; r.map_or(Value::Undefined, Value::Obj) }
            (Obj::Table(t), low) => return self.table_method(t, low, a),
            (Obj::Tree(t), low) => return self.tree_call(t, low, a)?.ok_or_else(miss),
            (Obj::TreeColumns(t), low) => return self.columns_method(&tree_cols(t), low, a),
            (Obj::Branch(b), low) => return self.branch_call(b, low, a)?.ok_or_else(miss),
            (Obj::Leaf(l), low) => return self.leaf_call(l, low, a)?.ok_or_else(miss),
            (Obj::Locks(l), low) => return self.locks_call(l, low, a)?.ok_or_else(miss),
            (Obj::Lock(l), low) => return self.lock_call(l, low, a)?.ok_or_else(miss),
            (Obj::Columns(t), low) => return self.columns_method(t, low, a),
            (Obj::Types(t), "содержиттип" | "containstype") => { let Value::Type(x) = need(0)? else { return Err("СодержитТип: нужен тип".into()) }; Value::Bool(self.type_names(t).iter().any(|n| **n == **x)) }
            (Obj::Types(t), "типы" | "types") => Value::obj(Obj::Array(RefCell::new(self.type_names(t).into_iter().map(|n| Value::Type(n.into())).collect()))),
            (Obj::Types(t), "привестизначение" | "adjustvalue") => self.adjust(t, arg(0))?,
            (Obj::Array(x), low) => match low {
                "добавить" | "add" => { let v = arg(0).cloned().unwrap_or(Value::Undefined); x.borrow_mut().push(v); Value::Undefined }
                "количество" | "count" => Value::int(x.borrow().len() as i64),
                "вграница" | "ubound" => Value::int(x.borrow().len() as i64 - 1),
                "получить" | "get" => self.index(v, need(0)?)?,
                "установить" | "set" => { let (i, v) = (idx(need(0)?)?, need(1)?.clone()); *x.borrow_mut().get_mut(i).ok_or("Индекс за границами массива")? = v; Value::Undefined }
                "вставить" | "insert" => { let (i, v) = (idx(need(0)?)?, arg(1).cloned().unwrap_or(Value::Undefined)); let mut x = x.borrow_mut(); if i > x.len() { return Err("Индекс за границами массива".into()); } x.insert(i, v); Value::Undefined }
                "удалить" | "delete" => { let i = idx(need(0)?)?; let mut x = x.borrow_mut(); if i >= x.len() { return Err("Индекс за границами массива".into()); } x.remove(i); Value::Undefined }
                "найти" | "find" => { let v = need(0)?; x.borrow().iter().position(|y| y.eq(v)).map_or(Value::Undefined, |i| Value::int(i as i64)) }
                "очистить" | "clear" => { x.borrow_mut().clear(); Value::Undefined }
                _ => return Err(miss()),
            },
            (Obj::Struct(s), low) => match low {
                "вставить" | "insert" => { struct_put(s, &self.text(need(0)?)?, arg(1).cloned().unwrap_or(Value::Undefined))?; Value::Undefined }
                "свойство" | "property" => {
                    let k = crate::fast::low(&self.text(need(0)?)?);
                    let v = s.borrow().iter().find(|n| *n.low == *k).map(|n| n.value.clone());
                    let y = v.is_some();
                    if a.len() > 1 { a[1] = v.unwrap_or(Value::Undefined); }
                    Value::Bool(y)
                }
                "количество" | "count" => Value::int(s.borrow().len() as i64),
                "удалить" | "delete" => { let k = self.text(need(0)?)?.to_lowercase(); s.borrow_mut().retain(|n| *n.low != *k); Value::Undefined }
                "очистить" | "clear" => { s.borrow_mut().clear(); Value::Undefined }
                _ => return Err(miss()),
            },
            (Obj::Map(m), low) => match low {
                "вставить" | "insert" => { map_put(&mut m.borrow_mut(), need(0)?.clone(), arg(1).cloned().unwrap_or(Value::Undefined)); Value::Undefined }
                "получить" | "get" => self.index(v, need(0)?)?,
                "количество" | "count" => Value::int(m.borrow().index.len() as i64),
                // the rows of a dynamic list have it
                "получитьключи" | "getkeys" => Value::obj(Obj::Array(RefCell::new(m.borrow().items.iter().flatten().map(|x| x.0.clone()).collect()))),
                "удалить" | "delete" => { let mut m = m.borrow_mut(); if let Some(i) = m.index.remove(&Key::of(need(0)?)) { m.items[i] = None; } Value::Undefined }
                "очистить" | "clear" => { *m.borrow_mut() = MapObj::default(); Value::Undefined }
                _ => return Err(miss()),
            },
            (Obj::Query { params, .. }, "установитьпараметр" | "setparameter") => { if let Obj::Struct(s) = &**params { struct_put(s, &self.text(need(0)?)?, need(1)?.clone())?; } Value::Undefined }
            (Obj::Query { text, .. }, "найтипараметры" | "findparameters") => { let t = text.borrow().clone(); crate::avail::params_of(&t)? }
            (Obj::Query { text, params, temps }, low @ ("выполнить" | "execute" | "выполнитьпакет" | "executebatch" | "выполнитьпакетспромежуточнымиданными" | "executebatchwithintermediatedata")) => {
                let keeper = temps.borrow().clone();
                let keeper = keeper.as_ref().and_then(|t| if let Obj::Temps(t) = &**t { Some(t) } else { None });
                let mut r: Vec<Value> = self.query_all(&text.borrow().clone(), params, matches!(low, "выполнитьпакетспромежуточнымиданными" | "executebatchwithintermediatedata"), keeper)?.into_iter().map(|r| Value::obj(Obj::Result(Rc::new(r)))).collect();
                if matches!(low, "выполнить" | "execute") { r.pop().unwrap_or(Value::Undefined) } else { Value::obj(Obj::Array(RefCell::new(r))) }
            }
            (Obj::Fixed(x), "получить" | "get" | "количество" | "count" | "вграница" | "ubound" | "найти" | "find" | "свойство" | "property") => return self.method_in(&Value::Obj(x.clone()), n, a),
            (Obj::Say(m), "сообщить" | "message") => {
                let of = |n: &str| self.get(&Value::Obj(m.clone()), n).and_then(|v| self.text(&v));
                let (text, field, path) = (of("текст")?, of("поле")?, of("путькданным")?);
                let mark = (!field.is_empty() || !path.is_empty()).then(|| Mark { text: text.clone(), field, path });
                self.say(text, mark);
                Value::Undefined
            }
            // the data a message is about: the form that shows it finds the field by its name
            (Obj::Say(m), "установитьданные" | "setdata") => {
                let v = need(0)?;
                let key = match v { Value::Ref(..) => v.clone(), Value::Obj(o) if matches!(&**o, Obj::Data(_) | Obj::RecordSet(_)) => self.get(v, "ссылка").unwrap_or(Value::Undefined), _ => return Err("УстановитьДанные: нужен объект или ссылка".into()) };
                self.set(&Value::Obj(m.clone()), "ключданных", key)?;
                Value::Undefined
            }
            (Obj::Temps(t), "закрыть" | "close") => { t.close(); Value::Undefined }
            (Obj::TempTables(t), low @ ("найти" | "find" | "количество" | "count")) => {
                let Obj::Temps(m) = &**t else { return Err(miss()) };
                let n = m.names();
                if matches!(low, "количество" | "count") { return Ok(Value::int(n.len() as i64)); }
                let w = self.text(need(0)?)?.to_lowercase();
                n.into_iter().find(|n| n.to_lowercase() == w).map_or(Value::Undefined, |n| Value::obj(Obj::TempTable(t.clone(), n)))
            }
            (Obj::TempTable(t, n), "получитьданные" | "getdata") => { let Obj::Temps(m) = &**t else { return Err(miss()) }; Value::obj(Obj::Result(Rc::new(m.rows(self, &n.to_lowercase())?))) }
            (Obj::Result(r), "выбрать" | "select") => { self.walk(r, None, &a)? }
            (Obj::Result(r), "выгрузить" | "unload") => {
                // the groups of a tree are those that `Выбрать(ПоГруппировкам)` goes by
                let tree = match arg(0) { None => false, Some(Value::Sys(t, k)) if &**t == "ОбходРезультатаЗапроса" => &**k != "Прямой", _ => return Err("Неверный тип обхода".into()) };
                self.unload(r, tree)?
            }
            (Obj::Selection { rows, list, at }, "выбрать" | "select") => { let k = *list.get(at.get().wrapping_sub(1)).ok_or("Выборка не стоит на записи")?; self.walk(rows, Some(k), &a)? }
            (Obj::Selection { rows, list, at }, low @ ("типзаписи" | "recordtype" | "группировка" | "group" | "уровень" | "level")) => {
                let k = *list.get(at.get().wrapping_sub(1)).ok_or("Выборка не стоит на записи")?;
                let n = rows.tree.get(k).copied().unwrap_or(Node { kind: RowKind::Detail, level: 0, end: k + 1, point: 0 });
                match low {
                    "уровень" | "level" => Value::int(n.level as i64),
                    "группировка" | "group" => Value::str(match n.kind { RowKind::Group(_) | RowKind::Tree(_) => rows.plan.name(n.point), _ => "" }),
                    _ => Value::Sys("ТипЗаписиЗапроса".into(), match n.kind { RowKind::Detail => "ДетальнаяЗапись", RowKind::Group(_) => "ИтогПоГруппировке", RowKind::Tree(_) => "ИтогПоИерархии", RowKind::Overall => "ОбщийИтог" }.into()),
                }
            }
            (Obj::Result(r), "пустой" | "isempty") => Value::Bool(r.rows.is_empty()),
            (Obj::Selection { rows, list, at }, "следующий" | "next") => Value::Bool(at.go(&rows.rows, list, None)),
            (Obj::Selection { rows, list, at }, "следующийпозначениюполя" | "nextbyfieldvalue") => { let f = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?.trim().to_lowercase(); let c = rows.cols.iter().position(|c| crate::fast::is(&c.0, &f) || crate::query::shortly(&c.0.to_lowercase(), &c.1, &f)).ok_or_else(|| format!("Поле выборки не найдено ({f})"))?; Value::Bool(at.go(&rows.rows, list, Some(c))) }
            (Obj::Selection { rows, list, at }, "получитьобъект" | "getobject" | "моментвремени" | "pointintime" | "метаданные" | "metadata" | "получитьменеджерзаписи" | "getrecordmanager") if rows.of.is_some() => {
                let (Some(m), Some(k)) = (rows.of, list.get(at.get().wrapping_sub(1))) else { return Err("Выборка не стоит на записи".into()) };
                if self.meta(m).kind.stored() { return self.method_in(&rows.rows[*k][0].clone(), n, a) }
                match &*n.low {
                    "метаданные" | "metadata" => self.meta_value(m),
                    "получитьменеджерзаписи" | "getrecordmanager" if self.meta(m).kind == Kind::Info => { let r = self.new_record(m, None); *r.fields.borrow_mut() = rows.rows[*k].clone(); self.read_record(&r)?; Value::obj(Obj::RecordManager(r)) }
                    _ => return Err(miss()),
                }
            }
            (Obj::Selection { rows, list, at }, "найтиследующий" | "findnext") => Value::Bool(self.find_next(rows, list, at, need(0)?.clone(), arg(1).cloned())?),
            (Obj::Selection { list, .. }, "количество" | "count") => Value::int(list.len() as i64),
            (Obj::Selection { at, .. }, "сбросить" | "reset") => { at.set(0); Value::Undefined }
            (Obj::Random(s), "случайноечисло" | "randomnumber") => {
                let (lo, hi) = (arg(0).map_or(Ok(0), idx)? as u64, arg(1).map_or(Ok(u32::MAX as usize), idx)? as u64);
                if lo > hi { return Err("Неверный диапазон".into()); }
                // splitmix64: the same seed gives the same row, but not the row of 1C
                s.set(s.get().wrapping_add(0x9e3779b97f4a7c15));
                let mut z = s.get();
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                Value::int((lo + (z ^ (z >> 31)) % (hi - lo + 1)) as i64)
            }
            _ => return Err(miss()),
        })
    }
    /// `Выбрать([обход], [группировка], [группировки для значений])` of a result or of the current row.
    fn walk(&self, r: &Rc<Rows>, of: Option<usize>, a: &[Value]) -> Res {
        if a.len() > 3 { return Err("Слишком много параметров".into()); }
        let word = |i: usize| match a.get(i) { None | Some(Value::Undefined) => Ok(String::new()), Some(Value::Str(s)) => Ok(s.trim().to_lowercase()), _ => Err(Exc::from("Имя группировки должно быть строкой")) };
        let (name, all) = (word(1)?, word(2)?);
        let list = match a.first() {
            Some(Value::Sys(t, k)) if &**t == "ОбходРезультатаЗапроса" && &**k != "Прямой" => {
                let (rows, list) = crate::query::pick(r, of, &**k == "ПоГруппировкамСИерархией", &name, &all)?;
                return Ok(Value::obj(Obj::Selection { rows, list, at: Default::default() }));
            }
            _ if !name.is_empty() || !all.is_empty() => return Err("Имя группировки нужно только при обходе по группировкам".into()),
            Some(Value::Sys(t, _)) if &**t != "ОбходРезультатаЗапроса" => return Err("Неверный тип обхода".into()),
            _ => match of { None => (0..r.rows.len()).collect(), Some(i) => (i + 1..r.tree.get(i).map_or(i + 1, |n| n.end)).collect() },
        };
        Ok(Value::obj(Obj::Selection { rows: r.clone(), list, at: Default::default() }))
    }
    /// `ЗаписьИсторииДанных`: what a module tells of the change for the history of data. No history is kept here, but modules of one write tell each other by it.
    fn history_word(&self, o: &Rc<Obj>) -> Res {
        let mut all = self.told.borrow_mut();
        all.retain(|x| x.0.strong_count() > 0);
        if let Some(x) = all.iter().find(|x| std::ptr::eq(x.0.as_ptr(), Rc::as_ptr(o))) { return Ok(x.1.clone()) }
        let map = || Value::obj(Obj::Map(Default::default()));
        let v = crate::builtins::props("ЗаписьИсторииДанных", vec![("ДополнительныеДанные", Value::Undefined), ("ПредставленияПолейДополнительныхДанных", map()), ("Комментарий", Value::str(""))])?;
        all.push((Rc::downgrade(o), v.clone()));
        Ok(v)
    }
    pub(crate) fn new_report(&self, meta: usize) -> Res<Rc<Obj>> { self.new_data(meta, None) }
    /// A part of the rows of a query. `false`: it cannot be read in parts, all its rows are here.
    pub(crate) fn piece(&self, text: &str, params: &Rc<Obj>, w: crate::query::Window) -> Res<(Rows, bool)> {
        self.parted.set(false);
        self.window.set(Some(w));
        let r = self.query(text, params);
        self.window.set(None);
        Ok((r?.into_iter().next_back().unwrap_or_default(), self.parted.get()))
    }
    pub fn query(&self, text: &str, params: &Rc<Obj>) -> Res<Vec<Rows>> { self.query_all(text, params, false, None) }
    /// `middle`: rows of temporary tables are given, too.
    fn query_all(&self, text: &str, params: &Rc<Obj>, middle: bool, keeper: Option<&crate::query::TempSet>) -> Res<Vec<Rows>> {
        let _watch = crate::profile::query(text);
        let (mut p, mut l) = (HashMap::new(), HashMap::new());
        if let Obj::Struct(s) = &**params {
            for n in s.borrow().iter() {
                match &n.value {
                    Value::Obj(o) => match match &**o { Obj::Fixed(x) => &**x, x => x } { Obj::Array(a) => { l.insert(n.low.to_string(), a.borrow().clone()); } Obj::Moment(..) | Obj::Bound(..) => { p.insert(n.low.to_string(), n.value.clone()); }
                        Obj::Choice(t) => { l.insert(n.low.to_string(), t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, v) = &**r { v.borrow().first().cloned() } else { None }).collect()); }
                        // a source of the query: `ИЗ &Т КАК Т`
                        Obj::Table(_) => { p.insert(n.low.to_string(), n.value.clone()); }
                        Obj::RecordSet(_) | Obj::Result(_) => { p.insert(n.low.to_string(), self.call_method(&n.value, "Выгрузить", vec![])?); }
                        // one that the text does not ask for may be anything
                        _ if !text.to_lowercase().match_indices(&format!("&{}", n.low)).any(|(at, w)| !text.to_lowercase()[at + w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')) => {}
                        x => return Err(format!("Параметр «{}»: значение типа «{}» нельзя передать в запрос", n.name, x.type_name()).into()),
                    },
                    v => { p.insert(n.low.to_string(), v.clone()); }
                }
            }
        }
        let mut out = crate::query::run(self, text, &p, &l, middle, keeper)?;
        for r in &mut out { self.shown_texts(r)? }
        Ok(out)
    }
    /// `ПРЕДСТАВЛЕНИЕ()` in rows that have left the database.
    pub(crate) fn shown_texts(&self, r: &mut Rows) -> Res<()> {
        for c in 0..r.cols.len() {
            if !r.cols[c].1.shown { continue; }
            r.cols[c].1 = Ty::text(0);
            let mut known: HashMap<Key, Value> = self.texts_of(r.rows.iter().map(|r| &r[c]))?.into_iter().map(|((m, id), t)| (Key::of(&Value::Ref(m, id)), Value::str(&t))).collect();
            for row in &mut r.rows { let k = Key::of(&row[c]); row[c] = match known.get(&k) { Some(v) => v.clone(), None => { let v = Value::str(&self.text(&row[c])?); known.insert(k, v.clone()); v } } }
        }
        Ok(())
    }
}

/// A key of a structure; one that stands for an object of the platform has an English name, too.
fn key_at(s: &[Named], low: &str) -> Option<usize> { s.iter().position(|n| *n.low == *low).or_else(|| { let r = crate::meta::std_ru(low)?; s.iter().position(|n| *n.low == *r) }) }
/// `ПолучитьИдентификатор`: the same for a row while it lives.
pub(crate) fn row_id(r: &Rc<Obj>) -> usize { (Rc::as_ptr(r) as *const u8 as usize) >> 4 }
pub(crate) fn col_at(c: &[Col], low: &str) -> Option<usize> { c.iter().position(|c| *c.low == *low).or_else(|| { let r = crate::meta::std_ru(low)?; c.iter().position(|c| *c.low == *r) }) }
fn tree_cols(t: &Obj) -> Table { if let Obj::Tree(t) = t { t.flat() } else { Table::default() } }
use crate::exchange::exchange;
#[cold]
fn unknown(s: &Sym) -> Exc { format!("Переменная не определена ({})", s.name).into() }
#[cold]
fn named(mut x: Exc, n: &str) -> Exc {
    if x.place.is_empty() && !x.text.contains('(') && !x.is_unmet() { x.text = format!("{} ({n})", x.text); }
    x
}
pub fn truth(v: &Value) -> Res<bool> {
    match v { Value::Bool(b) => Ok(*b), Value::Num(n) => Ok(!n.is_zero()), v => Err(format!("Преобразование значения к типу Булево не может быть выполнено: «{}»", v.text()).into()) }
}
pub fn num(v: &Value) -> Res<rust_decimal::Decimal> {
    match v {
        Value::Num(n) => Ok(*n),
        Value::Bool(b) => Ok((*b as i64).into()),
        Value::Str(s) => s.replace(['\u{a0}', ' '], "").replace(',', ".").parse().map_err(|_| Exc::from("Преобразование значения к типу Число не может быть выполнено")),
        _ => Err("Преобразование значения к типу Число не может быть выполнено".into()),
    }
}
pub fn secs(v: &Value) -> Res<i64> { rust_decimal::prelude::ToPrimitive::to_i64(&num(v)?).ok_or_else(|| "Слишком большое число".into()) }
pub fn idx(v: &Value) -> Res<usize> { usize::try_from(secs(v)?).map_err(|_| "Индекс меньше нуля".into()) }
pub fn struct_put(s: &RefCell<Vec<Named>>, name: &str, value: Value) -> Res<()> {
    // blanks around a name are not a part of it
    let name = name.trim();
    if !crate::quick::good(name) { return Err(format!("Неправильное имя свойства структуры: «{name}»").into()); }
    let k = if name.len() < 128 { crate::fast::sym(name) } else { Sym::new(name) };
    let mut s = s.borrow_mut();
    match s.iter_mut().find(|n| n.low == k.low) { Some(n) => n.value = value, None => s.push(Named { name: k.name, low: k.low, value }) }
    Ok(())
}
pub(crate) fn map_put(m: &mut MapObj, k: Value, v: Value) {
    let key = Key::of(&k);
    match m.index.get(&key) { Some(i) => m.items[*i] = Some((k, v)), None => { m.index.insert(key, m.items.len()); m.items.push(Some((k, v))); } }
}
