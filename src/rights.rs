//! Roles of the configuration and what they let the user do: rights of objects, templates and conditions of restrictions.
//! The rows a restriction leaves are chosen in `access.rs`; here a restriction is only its text.
use crate::interp::{truth, Exc, Interp, Res};
use crate::meta::{child, txt, Kind, MetaObj};
use crate::objects::Obj;
use crate::query::Q;
use crate::users::User;
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How a refusal begins, in the words of the platform.
pub const DENIED: &str = "Нарушение прав доступа!";
/// Rights as the modules and as the files of roles name them.
pub(crate) const RIGHTS: &[(&str, &str)] = &[
    ("Чтение", "Read"), ("Добавление", "Insert"), ("Изменение", "Update"), ("Удаление", "Delete"), ("Проведение", "Posting"), ("ОтменаПроведения", "UndoPosting"),
    ("Просмотр", "View"), ("Редактирование", "Edit"), ("ВводПоСтроке", "InputByString"), ("Использование", "Use"), ("Получение", "Get"), ("Установка", "Set"), ("УправлениеИтогами", "TotalsControl"), ("Выполнение", "Execute"), ("Старт", "Start"),
    ("ИнтерактивноеДобавление", "InteractiveInsert"), ("ИнтерактивнаяПометкаУдаления", "InteractiveSetDeletionMark"), ("ИнтерактивноеСнятиеПометкиУдаления", "InteractiveClearDeletionMark"), ("ИнтерактивноеУдаление", "InteractiveDelete"), ("ИнтерактивноеУдалениеПомеченных", "InteractiveDeleteMarked"),
    ("ИнтерактивноеПроведение", "InteractivePosting"), ("ИнтерактивноеПроведениеНеоперативное", "InteractivePostingRegular"), ("ИнтерактивнаяОтменаПроведения", "InteractiveUndoPosting"), ("ИнтерактивноеИзменениеПроведенных", "InteractiveChangeOfPosted"), ("ИнтерактивнаяАктивация", "InteractiveActivate"), ("ИнтерактивноеВыполнение", "InteractiveExecute"), ("ИнтерактивныйСтарт", "InteractiveStart"),
    ("ИнтерактивноеУдалениеПредопределенных", "InteractiveDeletePredefinedData"), ("ИнтерактивнаяПометкаУдаленияПредопределенных", "InteractiveSetDeletionMarkPredefinedData"), ("ИнтерактивноеСнятиеПометкиУдаленияПредопределенных", "InteractiveClearDeletionMarkPredefinedData"), ("ИнтерактивноеУдалениеПомеченныхПредопределенных", "InteractiveDeleteMarkedPredefinedData"),
    ("Администрирование", "Administration"), ("АдминистрированиеДанных", "DataAdministration"), ("ОбновлениеКонфигурацииБазыДанных", "UpdateDataBaseConfiguration"), ("МонопольныйРежим", "ExclusiveMode"), ("АктивныеПользователи", "ActiveUsers"), ("ЖурналРегистрации", "EventLog"), ("ТонкийКлиент", "ThinClient"), ("ВебКлиент", "WebClient"), ("ТолстыйКлиент", "ThickClient"), ("ВнешнееСоединение", "ExternalConnection"),
    ("Вывод", "Output"), ("АдминистрированиеРасширенийКонфигурации", "ConfigurationExtensionsAdministration"), ("РегистрацияИнформационнойБазыСистемыВзаимодействия", "CollaborationSystemInfoBaseRegistration"), ("СохранениеДанныхПользователя", "SaveUserData"), ("РежимВсеФункции", "AllFunctionsMode"), ("ИнтерактивноеОткрытиеВнешнихОбработок", "InteractiveOpenExtDataProcessors"), ("ИнтерактивноеОткрытиеВнешнихОтчетов", "InteractiveOpenExtReports"),
    ("МобильныйКлиент", "MobileClient"), ("Automation", "Automation"), ("КлиентСистемыАналитики", "AnalyticsSystemClient"), ("РежимТехническогоСпециалиста", "TechnicalSpecialistMode"),
    ("РежимОсновногоОкнаОбычный", "MainWindowModeNormal"), ("РежимОсновногоОкнаРабочееМесто", "MainWindowModeWorkplace"), ("РежимОсновногоОкнаВстроенноеРабочееМесто", "MainWindowModeEmbeddedWorkplace"), ("РежимОсновногоОкнаПолноэкранноеРабочееМесто", "MainWindowModeFullscreenWorkplace"), ("РежимОсновногоОкнаКиоск", "MainWindowModeKiosk"),
    ("ЧтениеИсторииДанных", "ReadDataHistory"), ("ЧтениеИсторииДанныхОтсутствующихДанных", "ReadDataHistoryOfMissingData"), ("ИзменениеИсторииДанных", "UpdateDataHistory"), ("ИзменениеИсторииДанныхОтсутствующихДанных", "UpdateDataHistoryOfMissingData"), ("ИзменениеНастроекИсторииДанных", "UpdateDataHistorySettings"),
    ("ИзменениеКомментарияВерсииИсторииДанных", "UpdateDataHistoryVersionComment"), ("ПросмотрИсторииДанных", "ViewDataHistory"), ("РедактированиеКомментарияВерсииИсторииДанных", "EditDataHistoryVersionComment"), ("ПереходНаВерсиюИсторииДанных", "SwitchToDataHistoryVersion"),
];
/// A right by either of its names, as it is kept: in English, in lower case.
pub(crate) fn right(name: &str) -> Res<String> {
    static ALL: crate::fast::Names<&str> = crate::fast::Names::new();
    crate::fast::by_name(&ALL, RIGHTS.iter().flat_map(|r| [(r.0, r.1), (r.1, r.1)]), &crate::fast::low(name.trim())).map(crate::fast::low).ok_or_else(|| format!("Неизвестное право доступа «{name}»").into())
}
fn right_ru(low: &str) -> &str { RIGHTS.iter().find(|r| crate::fast::is(r.1, low)).map_or(low, |r| r.0) }

/// `restrictionByCondition`. Without `fields` it is for all fields that no other restriction names.
#[derive(Debug, Clone)]
pub(crate) struct Rule { pub fields: Vec<String>, pub text: String }
#[derive(Default, Debug)]
struct Allow { value: bool, rules: Vec<Rule> }
struct Template { params: Vec<String>, text: String }
/// One role, from `Roles/X/Ext/Rights.xml`. Names of objects are in English and in lower case, as in the file.
#[derive(Default)]
pub(crate) struct Role { /** `setForNewObjects`, `setForAttributesByDefault`, `independentRightsOfChildObjects` */ new: bool, attrs: bool, apart: bool, objects: HashMap<String, HashMap<String, Allow>>, templates: HashMap<String, Template> }
impl Role {
    fn load(root: &std::path::Path, name: &str) -> Result<Role, String> {
        let p = root.join("Roles").join(name).join("Ext/Rights.xml");
        // a role nobody has given rights to yet has no such file
        if !p.exists() && root.join("Roles").join(format!("{name}.xml")).is_file() { return Ok(Role::default()) }
        Role::read(&p, &crate::meta::read(&p).map_err(|x| format!("Роль «{name}»: {x}"))?)
    }
    /// The same from a text that may not be on the disk yet.
    pub(crate) fn read(p: &std::path::Path, t: &str) -> Result<Role, String> {
        let d = crate::meta::parse(p, t)?;
        let r = d.root_element();
        let on = |t: &str| txt(r, t) == "true";
        let mut o = Role { new: on("setForNewObjects"), attrs: on("setForAttributesByDefault"), apart: on("independentRightsOfChildObjects"), ..Default::default() };
        let all = |n: crate::meta::N<'_, '_>, t: &str| -> String { child(n, t).map(|c| c.descendants().filter(|x| x.is_text()).filter_map(|x| x.text()).collect()).unwrap_or_default() };
        for x in r.children().filter(|x| x.is_element()) {
            match x.tag_name().name() {
                "object" => {
                    let rights = o.objects.entry(crate::fast::low(&txt(x, "name"))).or_default();
                    for y in x.children().filter(|y| y.tag_name().name() == "right") {
                        let rules = y.children().filter(|c| c.tag_name().name() == "restrictionByCondition").map(|c| Rule {
                            fields: c.children().filter(|f| f.tag_name().name() == "field").filter_map(|f| f.text()).map(|f| f.trim().to_lowercase()).filter(|f| !f.is_empty()).map(|f| crate::meta::std_ru(&f).map_or(f, Into::into)).collect(), text: all(c, "condition"),
                        }).filter(|r| !r.text.trim().is_empty()).collect();
                        rights.insert(crate::fast::low(&txt(y, "name")), Allow { value: txt(y, "value") == "true", rules });
                    }
                }
                "restrictionTemplate" => {
                    let n = txt(x, "name");
                    let (n, params) = n.split_once('(').map_or((n.as_str(), ""), |(n, p)| (n, p.trim_end().trim_end_matches(')')));
                    o.templates.insert(n.trim().to_lowercase(), Template { params: params.split(',').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect(), text: all(x, "condition") });
                }
                _ => {}
            }
        }
        Ok(o)
    }
    /// What the role says about a right: `None` is a refusal, else its restrictions.
    fn allows(&self, right: &str, object: &str) -> Option<&[Rule]> {
        if let Some(a) = self.objects.get(object).and_then(|o| o.get(right)) { return a.value.then_some(&a.rules[..]); }
        // a subsystem inside another one is not a part of it: it has rights of its own. So have a method of an HTTP service and a channel of an integration service: what nobody spoke of is shut
        if object.starts_with("subsystem.") || object.starts_with("httpservice.") || object.starts_with("integrationservice.") { return self.new.then_some(&[]) }
        let mut p = object.splitn(3, '.');
        let (Some(k), Some(n), Some(_)) = (p.next(), p.next(), p.next()) else {
            // the name of the configuration itself may differ in the file
            if object == "configuration." { if let Some(a) = self.objects.iter().find(|o| o.0.starts_with("configuration.")).and_then(|o| o.1.get(right)) { return a.value.then_some(&[]); } }
            return self.new.then_some(&[]);
        };
        // a part of an object nobody spoke of
        (self.attrs && (self.apart || !matches!(right, "view" | "edit") || self.allows(right, &format!("{k}.{n}")).is_some())).then_some(&[])
    }
    /// What stands for a name in restrictions, by the name in lower case.
    pub(crate) fn template(&self, low: &str) -> Option<&str> { self.templates.get(low).map(|t| t.text.as_str()) }
    pub(crate) fn administers(&self) -> bool { self.allows("administration", "configuration.").is_some() }
}
/// What all the roles of a user give together. `Rows`: for each role that allows, the restrictions that hold at once.
pub(crate) enum Grant { No, All, Rows(Vec<(Rc<Role>, Vec<Rule>)>) }
/// What the name of a table in the database is.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Part { Main, Tab(String), Totals, Actual, Bounds }

/// Who works and what he may do. Without roles everything is allowed: a base without users, or the program itself.
#[derive(Default)]
pub struct Access {
    pub(crate) user: RefCell<Option<Rc<User>>>,
    roles: RefCell<Option<Vec<Rc<Role>>>>,
    /// The privileged mode: how many times it was turned on.
    pub(crate) free: Cell<u32>,
    /// Queries of lists and reports drop what is forbidden, as with `РАЗРЕШЕННЫЕ`.
    pub(crate) lenient: Cell<bool>,
    /// Queries may name only what a window would show: a field without the right to see it is refused. `most`: rows of one query, 0 for all.
    pub(crate) eyes: Cell<bool>,
    pub(crate) most: Cell<usize>,
    /// How deep queries run inside queries: each has temporary tables of its own.
    pub(crate) nest: Cell<usize>,
    grants: RefCell<HashMap<String, Rc<Grant>>>,
    known: RefCell<HashMap<String, Rc<Role>>>,
    /// Names of all roles by those in lower case.
    names: RefCell<HashMap<String, String>>,
    tables: RefCell<Option<Rc<HashMap<String, (usize, Part)>>>>,
    flags: RefCell<HashMap<String, bool>>,
    /// Commands for things of a kind, see `commands.rs`.
    pub(crate) fits: RefCell<HashMap<usize, Rc<Vec<usize>>>>,
}
impl Access {
    /// The user has gone: only what the configuration says stays.
    pub(crate) fn leave(&mut self) { *self = Access { known: std::mem::take(&mut self.known), tables: std::mem::take(&mut self.tables), ..Default::default() } }
}

impl Interp {
    /// Whether rights are looked at now.
    pub(crate) fn limited(&self) -> bool { self.access.free.get() == 0 && self.access.roles.borrow().is_some() }
    pub(crate) fn role(&self, name: &str) -> Result<Rc<Role>, String> {
        let low = crate::fast::low(name);
        if let Some(r) = self.access.known.borrow().get(&low) { return Ok(r.clone()); }
        // who asks for one role after another wants them all: they are read together
        let n = self.access.known.borrow().len();
        if n == 8 {
            let all: Vec<String> = self.role_files().into_iter().filter(|n| !self.access.known.borrow().contains_key(&crate::fast::low(n))).collect();
            let cfg = &self.cfg;
            // a role that cannot be read says so when it is asked for
            for (n, r) in all.iter().zip(crate::fast::together(&all, |n| Role::load(&cfg.root, n).ok())) { if let Some(r) = r { self.access.known.borrow_mut().insert(crate::fast::low(n), Rc::new(r)); } }
            if let Some(r) = self.access.known.borrow().get(&low) { return Ok(r.clone()); }
        }
        let r = Rc::new(Role::load(&self.cfg.root, name)?);
        self.access.known.borrow_mut().insert(low, r.clone());
        Ok(r)
    }
    /// A role of the configuration by its name in any case.
    pub(crate) fn role_name(&self, name: &str) -> Option<String> {
        let low = crate::fast::low(name.trim());
        let known = |n: &String| self.cfg.root.join("Roles").join(format!("{n}.xml")).is_file();
        if let Some(n) = self.access.names.borrow().get(&low).filter(|n| known(n)) { return Some(n.clone()) }
        *self.access.names.borrow_mut() = self.role_files().into_iter().map(|n| (crate::fast::low(&n), n)).collect();
        self.access.names.borrow().get(&low).cloned()
    }
    fn role_files(&self) -> Vec<String> { std::fs::read_dir(self.cfg.root.join("Roles")).into_iter().flatten().flatten().filter_map(|e| { let p = e.path(); (p.extension()? == "xml").then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()))? }).collect() }
    /// Roles of the configuration as people know them: name, title, comment.
    pub fn roles(&self) -> Vec<(String, String, String)> {
        let mut v: Vec<_> = std::fs::read_dir(self.cfg.root.join("Roles")).into_iter().flatten().flatten().filter_map(|e| {
            let p = e.path();
            if p.extension()? != "xml" { return None }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            let d = crate::change::Draft::open(&p).ok();
            let title = d.as_ref().and_then(|d| d.title(&[], &self.cfg.lang).ok()).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::ui::label(&name));
            let note = d.and_then(|d| d.get(&[], "Comment").ok()).unwrap_or_default();
            Some((name, title, note))
        }).collect();
        v.sort_by_key(|r| r.1.to_lowercase());
        v
    }
    /// How many rows of an object somebody would see whose only role restricts reading it by this text, with the templates of `role`. Nothing else is asked of the rights.
    pub(crate) fn rows_with(&self, mut role: Role, meta: usize, text: &str) -> Result<u64, String> {
        let rule = Rule { fields: vec![], text: text.into() };
        role.objects = HashMap::from([(object_name(self.meta(meta)), HashMap::from([("read".to_string(), Allow { value: true, rules: vec![rule] })]))]);
        let (old, free) = (self.access.roles.replace(Some(vec![Rc::new(role)])), self.access.free.replace(0));
        let kept = std::mem::take(&mut *self.access.grants.borrow_mut());
        let r = crate::query::access::read(self, &format!("SELECT COUNT(*) FROM \"{}\"", self.meta(meta).table()), &[], true);
        *self.access.roles.borrow_mut() = old;
        *self.access.grants.borrow_mut() = kept;
        self.access.free.set(free);
        r.map(|v| match v.first().and_then(|r| r.first()) { Some(crate::db::Sql::Int(n)) => *n as u64, _ => 0 })
    }
    /// Sections that somebody with these roles would see.
    pub fn would_see(&self, roles: &[String]) -> Result<Vec<String>, String> {
        let new = roles.iter().filter_map(|r| self.role_name(r)).map(|r| self.role(&r)).collect::<Result<Vec<_>, _>>()?;
        let old = self.access.roles.replace(Some(new));
        let kept = std::mem::take(&mut *self.access.grants.borrow_mut());
        let v = crate::sections::interface(self);
        *self.access.roles.borrow_mut() = old;
        *self.access.grants.borrow_mut() = kept;
        // «Все объекты» repeats the others
        let own = v.iter().any(|s| s.own);
        Ok(v.into_iter().filter(|s| s.own || !own).map(|s| s.title).collect())
    }
    /// From now on the program works for this user.
    pub(crate) fn work_as(&self, u: Rc<User>) -> Result<(), String> {
        // a role that the configuration has no more gives nothing
        let roles = u.roles.iter().filter_map(|r| self.role_name(r)).map(|r| self.role(&r)).collect::<Result<Vec<_>, _>>()?;
        *self.access.roles.borrow_mut() = Some(roles);
        *self.access.user.borrow_mut() = Some(u);
        self.access.grants.borrow_mut().clear();
        self.access.fits.borrow_mut().clear();
        self.access.free.set(0);
        Ok(())
    }
    /// The program does something of its own: no rights are looked at.
    pub(crate) fn freely<T>(&self, f: impl FnOnce() -> T) -> T { self.freely_if(true, f) }
    pub(crate) fn freely_if<T>(&self, on: bool, f: impl FnOnce() -> T) -> T {
        let old = self.access.free.get();
        if on { self.access.free.set(old + 1); }
        let r = f();
        self.access.free.set(old);
        r
    }
    /// Queries inside give only the rows that the user may see, without an error.
    pub(crate) fn leniently<T>(&self, f: impl FnOnce() -> T) -> T {
        let old = self.access.lenient.replace(true);
        let r = f();
        self.access.lenient.set(old);
        r
    }
    /// A yes-or-no property in the file of an object of the configuration.
    pub(crate) fn flag(&self, folder: &str, name: &str, tag: &str) -> bool {
        let key = format!("{folder}/{name}/{tag}");
        if let Some(y) = self.access.flags.borrow().get(&key) { return *y; }
        let y = crate::meta::read(&self.cfg.root.join(folder).join(format!("{name}.xml"))).is_ok_and(|t| t.contains(&format!("<{tag}>true</{tag}>")));
        self.access.flags.borrow_mut().insert(key, y);
        y
    }
    pub(crate) fn object_flag(&self, m: &MetaObj, tag: &str) -> bool { self.limited() && self.flag(m.kind.folder(), &m.name, tag) }

    fn grant_of(&self, roles: &[Rc<Role>], right: &str, object: &str) -> Grant {
        let mut rows = vec![];
        for r in roles {
            match r.allows(right, object) { None => {} Some([]) => return Grant::All, Some(x) => rows.push((r.clone(), x.to_vec())) }
        }
        if rows.is_empty() { Grant::No } else { Grant::Rows(rows) }
    }
    pub(crate) fn grant_named(&self, right: &str, object: &str) -> Rc<Grant> {
        if !self.limited() { return Rc::new(Grant::All); }
        let key = format!("{right} {object}");
        if let Some(g) = self.access.grants.borrow().get(&key) { return g.clone(); }
        let g = Rc::new(self.grant_of(self.access.roles.borrow().as_deref().unwrap_or(&[]), right, object));
        self.access.grants.borrow_mut().insert(key, g.clone());
        g
    }
    pub(crate) fn grant(&self, right: &str, meta: usize) -> Rc<Grant> { if self.meta(meta).outer.is_some() || self.meta(meta).kind == Kind::Points { return Rc::new(Grant::All) } self.grant_named(right, &object_name(self.meta(meta))) }
    pub(crate) fn can(&self, right: &str, meta: usize) -> bool { !matches!(*self.grant(right, meta), Grant::No) }
    pub(crate) fn can_named(&self, right: &str, object: &str) -> bool { !matches!(*self.grant_named(right, object), Grant::No) }
    /// The refusal in the words of the platform, with what it is about.
    pub(crate) fn refusal(&self, right: &str, meta: usize) -> String { let m = self.meta(meta); format!("{DENIED} {}: {}.{}", right_ru(right), m.kind.ru(), m.name) }
    /// The right to the object as a whole; rows are looked at by `check_rows`.
    pub(crate) fn need(&self, right: &str, meta: usize) -> Res<()> { if self.can(right, meta) { Ok(()) } else { self.journal_denied(right_ru(right), meta); Err(self.refusal(right, meta).into()) } }
    /// Whether a window may show an attribute, `edit`: let it be changed. `tab`: the tabular section it is in.
    pub(crate) fn may(&self, edit: bool, meta: usize, tab: Option<&str>, f: Option<&crate::meta::Field>) -> bool {
        use crate::meta::Role as R;
        if !self.limited() { return true; }
        let right = if edit { "edit" } else { "view" };
        let mut at = object_name(self.meta(meta));
        if !self.can(right, meta) { return false; }
        if let Some(t) = tab { at += &format!(".tabularsection.{}", t.to_lowercase()); if matches!(*self.grant_named(right, &at), Grant::No) { return false; } }
        let Some(f) = f else { return true };
        let word = match f.role { R::Dim => "dimension", R::Res => "resource", R::Std => "standardattribute", _ => "attribute" };
        let n = if f.role == R::Std { crate::meta::std_en(&f.low).unwrap_or(&f.low) } else { &f.low };
        !matches!(*self.grant_named(right, &format!("{at}.{word}.{n}")), Grant::No)
    }
    /// Whether a person never sees the field: there is no right to it, or it is a password.
    pub(crate) fn veiled(&self, meta: usize, tab: Option<&str>, f: &crate::meta::Field) -> bool {
        if f.rule.as_ref().is_some_and(|r| r.secret == Some(true)) { return true }
        if !self.limited() { return false }
        let m = self.meta(meta);
        // a reference is shown by these even where the thing itself may not be opened
        if tab.is_none() && f.role == crate::meta::Role::Std && (!crate::ui::visible(f) || m.kind.stored() && !self.can("view", meta)) { return false }
        // the value of a constant has no right of its own; the text of a restriction shows nothing
        if m.kind == Kind::Constant { return !self.can("view", meta) }
        if tab.is_some() && f.role == crate::meta::Role::Std && !crate::ui::visible(f) { return false }
        !matches!(m.kind, Kind::Sequence | Kind::Recalc) && !self.may(false, meta, tab, Some(f))
    }
    pub(crate) fn administers(&self) -> bool { !matches!(*self.grant_named("administration", "configuration."), Grant::No) }

    /// Tables of the database by their names.
    pub(crate) fn tables(&self) -> Rc<HashMap<String, (usize, Part)>> {
        if let Some(t) = &*self.access.tables.borrow() { return t.clone(); }
        let mut all = HashMap::new();
        for (i, m) in self.cfg.objects.iter().enumerate() {
            let t = m.table();
            for x in &m.tabs { all.insert(format!("{t}_{}", x.name), (i, Part::Tab(x.low.clone()))); }
            if m.kind.register() { for (n, _) in crate::totals::tables(m) { all.insert(n, (i, Part::Totals)); } }
            if m.kind == Kind::Calc { all.insert(format!("{t}_ФПД"), (i, Part::Actual)); }
            if m.kind == Kind::Sequence { all.insert(format!("{t}_Границы"), (i, Part::Bounds)); }
        }
        for (i, m) in self.cfg.objects.iter().enumerate() { all.insert(m.table(), (i, Part::Main)); }
        let all = Rc::new(all);
        *self.access.tables.borrow_mut() = Some(all.clone());
        all
    }

    /// The value of `&Имя` in a restriction: a session parameter or a functional option.
    pub(crate) fn rule_param(&self, low: &str) -> Result<Value, String> {
        if self.cfg.session.iter().any(|p| p.1 == low) { return self.freely(|| self.session_get(low)).map_err(|x| x.to_string()); }
        if let Some(Some(c)) = self.cfg.options.get(low) { return self.constant(*c).map_err(|x| x.to_string()); }
        Err(format!("нет параметра сеанса или функциональной опции «{low}»"))
    }
    /// The text of a restriction with its templates in place. An error forbids.
    pub(crate) fn rule_text(&self, role: &Role, text: &str, right: &str, meta: usize) -> Result<String, String> {
        let m = self.meta(meta);
        let x = Expand { who: self, role, table: format!("{}.{}", m.kind.ru(), m.name), right: right_ru(right) };
        let t = x.text(text, None, 0)?;
        // templates turned off by a session parameter leave nothing: no restriction then
        if t.trim().is_empty() { return Ok("ГДЕ ИСТИНА".into()); }
        Ok(t)
    }

    // ---- functions of the language
    /// Functions about rights and users. `None`: not one of these.
    pub(crate) fn rights_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        const ALL: [&str; 16] = ["установитьпривилегированныйрежим", "setprivilegedmode", "привилегированныйрежим", "privilegedmode", "имяпользователя", "username", "полноеимяпользователя", "userfullname", "рольдоступна", "isinrole",
            "праводоступа", "accessright", "выполнитьпроверкуправдоступа", "verifyaccessrights", "параметрыдоступа", "accessparameters"];
        if !ALL.contains(&low) { return None; }
        let given = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| given(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Some((|| Ok(match low {
            "установитьпривилегированныйрежим" | "setprivilegedmode" => {
                let n = self.access.free.get();
                if self.safe() && !self.privileged_too() { truth(need(0)?)?; return Ok(Value::Undefined) }
                self.access.free.set(if truth(need(0)?)? { n + 1 } else { n.saturating_sub(1) });
                Value::Undefined
            }
            "привилегированныйрежим" | "privilegedmode" => Value::Bool(self.access.free.get() > 0),
            "имяпользователя" | "username" => Value::str(self.access.user.borrow().as_ref().map_or("", |u| &u.name)),
            "полноеимяпользователя" | "userfullname" => Value::str(self.access.user.borrow().as_ref().map_or("", |u| &u.full)),
            "рольдоступна" | "isinrole" => {
                let n = match need(0)? { Value::Sys(k, p) if &**k == crate::metadata::META => p.strip_prefix("Роль.").ok_or("РольДоступна: нужна роль")?.to_string(), v => self.text(v)? };
                let n = self.role_name(&n).ok_or_else(|| format!("Роль «{n}» не найдена"))?;
                // the privileged mode opens the data, it does not give a role
                Value::Bool(self.access.roles.borrow().is_none() || self.access.user.borrow().as_ref().is_some_and(|u| u.roles.iter().any(|r| r.to_lowercase() == n.to_lowercase())))
            }
            "праводоступа" | "accessright" => Value::Bool(!matches!(self.asked(need(0)?, need(1)?, given(2))?, Grant::No)),
            "выполнитьпроверкуправдоступа" | "verifyaccessrights" => {
                if matches!(self.asked(need(0)?, need(1)?, given(2))?, Grant::No) { return Err(format!("{DENIED} {}: {}", self.text(need(0)?)?, need(1)?.text()).into()); }
                Value::Undefined
            }
            "параметрыдоступа" | "accessparameters" => {
                let g = self.asked(need(0)?, need(1)?, given(3))?;
                let s = RefCell::new(vec![]);
                crate::interp::struct_put(&s, "Доступность", Value::Bool(!matches!(g, Grant::No)))?;
                let fields: Option<Vec<String>> = match given(2) {
                    None | Some(Value::Undefined) => None,
                    Some(Value::Obj(o)) => { let Obj::Array(l) = &**o else { return Err("ПараметрыДоступа: поля задаются строкой или массивом".into()) }; Some(l.borrow().iter().map(|v| Ok(self.text(v)?.trim().to_lowercase())).collect::<Res<_>>()?) }
                    Some(v) => Some(self.text(v)?.split(',').map(|f| f.trim().to_lowercase()).filter(|f| !f.is_empty()).collect()),
                };
                let used = fields.filter(|f| !f.is_empty()).map(|f| f.into_iter().collect::<HashSet<_>>());
                crate::interp::struct_put(&s, "ОграничениеУсловием", Value::Bool(matches!(&g, Grant::Rows(r) if r.iter().all(|r| !applied(&r.1, used.as_ref()).is_empty()))))?;
                Value::obj(Obj::Struct(s))
            }
            _ => return Err("Процедура или функция не определена".into()),
        }))())
    }
    /// The grant that `ПравоДоступа` asks about: of the user who works, or of a given role or user.
    fn asked(&self, r: &Value, object: &Value, whose: Option<&Value>) -> Res<Grant> {
        let r = right(&self.text(r)?)?;
        let path = match object { Value::Sys(k, p) if &**k == crate::metadata::META => crate::metadata::english(p).ok_or_else(|| format!("Для объекта «{p}» прав нет"))?, _ => return Err("Нужен объект метаданных".into()) };
        let roles = match whose {
            None | Some(Value::Undefined) => { if !self.limited() { return Ok(Grant::All); } self.access.roles.borrow().clone().unwrap_or_default() }
            Some(Value::Sys(k, p)) if &**k == crate::metadata::META && p.starts_with("Роль.") => vec![self.role(&p["Роль.".len()..])?],
            Some(Value::Obj(o)) => match &**o { Obj::User(u) => u.rec.borrow().roles.iter().filter_map(|n| self.role_name(n)).map(|n| self.role(&n)).collect::<Result<_, _>>()?, _ => return Err("Нужна роль или пользователь".into()) },
            _ => return Err("Нужна роль или пользователь".into()),
        };
        Ok(self.grant_of(&roles, &r, &path))
    }
}
/// `catalog.товары`
fn object_name(m: &MetaObj) -> String {
    if let (Kind::Recalc, Some((r, n))) = (m.kind, m.low.split_once('.')) { return format!("calculationregister.{r}.recalculation.{n}"); }
    format!("{}.{}", m.kind.tag().to_lowercase(), m.low)
}
/// Restrictions of a role that hold for a query that reads these fields; `None`: all of them.
pub(crate) fn applied<'a>(rules: &'a [Rule], used: Option<&HashSet<String>>) -> Vec<&'a Rule> {
    let Some(used) = used.filter(|u| !u.is_empty()) else { return rules.iter().collect() };
    let listed: HashSet<&String> = rules.iter().flat_map(|r| &r.fields).collect();
    rules.iter().filter(|r| if r.fields.is_empty() { used.iter().any(|u| !listed.contains(u)) } else { r.fields.iter().any(|f| used.contains(f)) }).collect()
}

/// The preprocessor of restrictions: `#Шаблон("а", "б")`, `#Параметр(1)`, `#Если … #Тогда … #КонецЕсли`.
struct Expand<'a> { who: &'a Interp, role: &'a Role, table: String, right: &'a str }
type Call<'a> = Option<(&'a Template, &'a [String])>;
impl Expand<'_> {
    fn text(&self, t: &str, call: Call, depth: usize) -> Result<String, String> {
        if depth > 32 { return Err("шаблоны вызывают друг друга без конца".into()); }
        let c: Vec<char> = t.chars().collect();
        let (mut out, mut i, mut quoted) = (String::new(), 0, false);
        while i < c.len() {
            if !quoted && c[i] == '/' && c.get(i + 1) == Some(&'/') { while i < c.len() && c[i] != '\n' { i += 1 } continue; }
            if c[i] != '#' { quoted ^= c[i] == '"'; out.push(c[i]); i += 1; continue; }
            let (name, next) = word(&c, i + 1);
            if name.is_empty() { return Err("после # нет имени".into()); }
            i = next;
            match name.as_str() {
                "параметр" | "parameter" => {
                    let (a, next) = arguments(&c, i)?;
                    let n: usize = a.first().and_then(|a| a.trim().parse().ok()).ok_or("#Параметр: нужен номер")?;
                    let (t, given) = call.ok_or("#Параметр вне шаблона")?;
                    out += match given.get(n.wrapping_sub(1)) { Some(x) => x, None if (1..=t.params.len()).contains(&n) => "", None => return Err(format!("у шаблона нет параметра {n}")) };
                    i = next;
                }
                "имятекущейтаблицы" | "currenttablename" | "текущаятаблица" | "currenttable" => {
                    let before = out.split_whitespace().last().unwrap_or("").to_lowercase();
                    if quoted || !name.contains("им") && !name.contains("name") || matches!(before.as_str(), "из" | "from" | "соединение" | "join" | ",") { out += &self.table } else { out += &format!("\"{}\"", self.table) }
                }
                "имятекущегоправадоступа" | "currentaccessrightname" => if quoted { out += self.right } else { out += &format!("\"{}\"", self.right) },
                "если" | "if" if !quoted => {
                    let (arms, next) = branches(&c, i)?;
                    for (cond, body) in arms {
                        if match cond { Some(q) => self.holds(&self.text(&q, call, depth + 1)?)?, None => true } { out += &self.text(&body, call, depth + 1)?; break; }
                    }
                    i = next;
                }
                n => {
                    if let Some((t, given)) = call { if let Some(k) = t.params.iter().position(|p| p == n) { out += given.get(k).map_or("", |s| s); continue; } }
                    let t = self.role.templates.get(n).ok_or_else(|| format!("неизвестный шаблон или инструкция «#{n}»"))?;
                    let mut given = vec![];
                    let mut k = i;
                    while c.get(k).is_some_and(|x| x.is_whitespace()) { k += 1 }
                    if c.get(k) == Some(&'(') { let (a, next) = arguments(&c, i)?; for a in a { given.push(self.text(&a, call, depth + 1)?) } i = next; }
                    if given.len() > t.params.len() && !t.params.is_empty() { return Err(format!("шаблону «{n}» дано слишком много параметров")); }
                    out += &self.text(&t.text, Some((t, &given)), depth + 1)?;
                }
            }
        }
        if quoted { return Err("нет закрывающей кавычки".into()); }
        Ok(out)
    }
    fn holds(&self, t: &str) -> Result<bool, String> {
        match self.value(&crate::query::expression(t)?)? { Value::Bool(b) => Ok(b), _ => Err(format!("#Если: «{}» не да и не нет", t.trim())) }
    }
    fn value(&self, q: &Q) -> Result<Value, String> {
        let no = || Err("#Если: такое выражение не поддерживается".to_string());
        let on = |q: &Q| match self.value(q)? { Value::Bool(b) => Ok(b), _ => Err("#Если: нужно да или нет".to_string()) };
        Ok(match q {
            Q::Const(v) => v.clone(),
            Q::Param(p) => self.who.rule_param(&p.low)?,
            Q::Not(a) => Value::Bool(!on(a)?),
            Q::Bin("AND", a, b) => Value::Bool(on(a)? && on(b)?),
            Q::Bin("OR", a, b) => Value::Bool(on(a)? || on(b)?),
            Q::Bin(op, a, b) => {
                let (a, b) = (self.value(a)?, self.value(b)?);
                // names of tables and rights are compared as names
                let same = match (&a, &b) { (Value::Str(a), Value::Str(b)) => a.to_lowercase() == b.to_lowercase(), _ => a.eq(&b) };
                let alike = std::mem::discriminant(&a) == std::mem::discriminant(&b);
                match (*op, &a, &b) {
                    ("=", ..) => Value::Bool(same), ("<>", ..) => Value::Bool(!same),
                    ("+", Value::Str(a), Value::Str(b)) => Value::str(&format!("{a}{b}")),
                    ("<" | ">" | "<=" | ">=", Value::Num(_) | Value::Date(_) | Value::Str(_), _) if alike => { let o = a.order(&b); Value::Bool(match *op { "<" => o.is_lt(), ">" => o.is_gt(), "<=" => o.is_le(), _ => o.is_ge() }) }
                    _ => return no(),
                }
            }
            Q::Func(n, a, _) if matches!(n.as_str(), "стрсодержит" | "strcontains") && a.len() == 2 => match (self.value(&a[0])?, self.value(&a[1])?) { (Value::Str(a), Value::Str(b)) => Value::Bool(a.to_lowercase().contains(&b.to_lowercase())), _ => return no() },
            _ => return no(),
        })
    }
}
fn word(c: &[char], mut i: usize) -> (String, usize) {
    let from = i;
    while c.get(i).is_some_and(|x| x.is_alphanumeric() || *x == '_') { i += 1 }
    (c[from..i].iter().collect::<String>().to_lowercase(), i)
}
/// `("текст", число, …)`: a string without its quotes, anything else as it stands.
fn arguments(c: &[char], mut i: usize) -> Result<(Vec<String>, usize), String> {
    while c.get(i).is_some_and(|x| x.is_whitespace()) { i += 1 }
    if c.get(i) != Some(&'(') { return Err("после имени шаблона ожидается (".into()); }
    i += 1;
    let (mut out, mut one, mut depth) = (vec![], String::new(), 0);
    loop {
        match c.get(i) {
            None => return Err("нет закрывающей скобки шаблона".into()),
            Some('"') => {
                let mut s = String::new();
                loop {
                    i += 1;
                    match c.get(i) { None => return Err("нет закрывающей кавычки".into()), Some('"') if c.get(i + 1) == Some(&'"') => { s.push('"'); i += 1 } Some('"') => break, Some(x) => s.push(*x) }
                }
                if one.trim().is_empty() && depth == 0 { one = s } else { one += &format!("\"{}\"", s.replace('"', "\"\"")) }
            }
            Some(')') if depth == 0 => { if !out.is_empty() || !one.trim().is_empty() { out.push(one); } return Ok((out, i + 1)); }
            Some(',') if depth == 0 => out.push(std::mem::take(&mut one)),
            Some(x) => { depth += (*x == '(') as i32 - (*x == ')') as i32; if !x.is_whitespace() || !one.is_empty() { one.push(*x) } }
        }
        i += 1;
    }
}
/// The arms of an `#Если` that begins before `i`: conditions and texts, `None` for `#Иначе`.
type Arms = Vec<(Option<String>, String)>;
fn branches(c: &[char], mut i: usize) -> Result<(Arms, usize), String> {
    let (mut arms, mut depth, mut quoted): (Arms, _, _) = (vec![], 0, false);
    // what is read now: a condition, or a text after its condition
    let (mut cond, mut one) = (None::<Option<String>>, String::new());
    while i < c.len() {
        if !quoted && c[i] == '/' && c.get(i + 1) == Some(&'/') { while i < c.len() && c[i] != '\n' { i += 1 } continue; }
        if c[i] == '#' && !quoted {
            let (w, next) = word(c, i + 1);
            match w.as_str() {
                "если" | "if" => depth += 1,
                "конецесли" | "endif" if depth > 0 => depth -= 1,
                "тогда" | "then" if depth == 0 && cond.is_none() => { cond = Some(Some(std::mem::take(&mut one))); i = next; continue; }
                w2 @ ("иначеесли" | "elsif" | "elseif" | "иначе" | "else" | "конецесли" | "endif") if depth == 0 => {
                    let q = cond.take().ok_or("#Если без #Тогда")?;
                    if q.is_none() && !w2.starts_with("конец") && w2 != "endif" { return Err("после #Иначе ожидается #КонецЕсли".into()); }
                    arms.push((q, std::mem::take(&mut one)));
                    if matches!(w2, "конецесли" | "endif") { return Ok((arms, next)); }
                    if matches!(w2, "иначе" | "else") { cond = Some(None) }
                    i = next;
                    continue;
                }
                _ => {}
            }
        }
        quoted ^= c[i] == '"';
        one.push(c[i]);
        i += 1;
    }
    Err("#Если без #КонецЕсли".into())
}
