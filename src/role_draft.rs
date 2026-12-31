//! The rights of a role, changed in the text of `Roles/<Имя>/Ext/Rights.xml`. What is not touched stays as it is to the last byte.
//! Rights that need each other go together: `Просмотр` brings `Чтение`, and goes away with it. How a missing right is understood is the same as in `rights.rs`.
use crate::change::{Draft, esc, read_raw};
use crate::fast::low;
use crate::meta::{N, child, parse, txt};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

// ---- which rights there are

const CODED: &str = "Read Insert Update Delete View InteractiveInsert Edit InteractiveSetDeletionMark InteractiveClearDeletionMark InteractiveDelete InteractiveDeleteMarked InputByString";
const OWN: &str = "InteractiveDeletePredefinedData InteractiveSetDeletionMarkPredefinedData InteractiveClearDeletionMarkPredefinedData InteractiveDeleteMarkedPredefinedData";
const PAST: &str = "ReadDataHistory ReadDataHistoryOfMissingData UpdateDataHistory UpdateDataHistoryOfMissingData UpdateDataHistorySettings UpdateDataHistoryVersionComment ViewDataHistory EditDataHistoryVersionComment SwitchToDataHistoryVersion";
const PAST_CONSTANT: &str = "ReadDataHistory UpdateDataHistory UpdateDataHistorySettings UpdateDataHistoryVersionComment ViewDataHistory EditDataHistoryVersionComment SwitchToDataHistoryVersion";
const POSTED: &str = "Posting UndoPosting InteractivePosting InteractivePostingRegular InteractiveUndoPosting InteractiveChangeOfPosted";
const WHOLE: &str = "Administration DataAdministration UpdateDataBaseConfiguration ExclusiveMode ActiveUsers EventLog ThinClient WebClient MobileClient ThickClient ExternalConnection Automation TechnicalSpecialistMode CollaborationSystemInfoBaseRegistration MainWindowModeNormal MainWindowModeWorkplace MainWindowModeEmbeddedWorkplace MainWindowModeFullscreenWorkplace MainWindowModeKiosk AnalyticsSystemClient SaveUserData ConfigurationExtensionsAdministration InteractiveOpenExtDataProcessors InteractiveOpenExtReports Output AllFunctionsMode";
/// The order in which the platform writes rights of one object.
const ORDER: &str = "Get Set Read Insert Update Delete Posting UndoPosting Use View InteractiveInsert Edit InteractiveDelete InteractiveSetDeletionMark InteractiveClearDeletionMark InteractiveDeleteMarked InteractivePosting InteractivePostingRegular InteractiveUndoPosting InteractiveChangeOfPosted InputByString InteractiveActivate Start InteractiveStart Execute InteractiveExecute InteractiveDeletePredefinedData InteractiveSetDeletionMarkPredefinedData InteractiveClearDeletionMarkPredefinedData InteractiveDeleteMarkedPredefinedData TotalsControl ReadDataHistory ReadDataHistoryOfMissingData UpdateDataHistory UpdateDataHistoryOfMissingData UpdateDataHistorySettings UpdateDataHistoryVersionComment ViewDataHistory EditDataHistoryVersionComment SwitchToDataHistoryVersion";
/// Kinds of the top level that have rights, in the order of the window: the tag, the heading of the group.
pub const KINDS: &[(&str, &str)] = words!(&[
    ("Configuration", "Вся программа"), ("Document", "Документы"), ("Catalog", "Справочники"), ("InformationRegister", "Регистры сведений"), ("AccumulationRegister", "Регистры накопления"), ("Report", "Отчёты"), ("DataProcessor", "Обработки"), ("Constant", "Константы"),
    ("DocumentJournal", "Журналы документов"), ("ChartOfCharacteristicTypes", "Планы видов характеристик"), ("ChartOfAccounts", "Планы счетов"), ("AccountingRegister", "Регистры бухгалтерии"), ("ChartOfCalculationTypes", "Планы видов расчёта"), ("CalculationRegister", "Регистры расчёта"),
    ("BusinessProcess", "Бизнес-процессы"), ("Task", "Задачи"), ("ExchangePlan", "Планы обмена"), ("Sequence", "Последовательности"), ("Subsystem", "Подсистемы"), ("CommonForm", "Общие формы"), ("CommonCommand", "Общие команды"), ("CommonAttribute", "Общие реквизиты"), ("FilterCriterion", "Критерии отбора"),
    ("SessionParameter", "Параметры сеанса"), ("HTTPService", "HTTP-сервисы"), ("WebService", "Веб-сервисы"), ("IntegrationService", "Сервисы интеграции"), ("ExternalDataSource", "Внешние источники данных"),
]);
/// Rights of a kind of objects or of parts, by its tag.
pub fn rights_of(tag: &str) -> Vec<&'static str> {
    let all: &[&'static str] = match tag {
        "Configuration" => &[WHOLE],
        "Catalog" | "ChartOfCharacteristicTypes" | "ChartOfAccounts" | "ChartOfCalculationTypes" => &[CODED, OWN, PAST],
        "Document" => &[CODED, POSTED, PAST],
        "ExchangePlan" => &[CODED, PAST],
        "BusinessProcess" => &[CODED, "InteractiveActivate Start InteractiveStart", PAST],
        "Task" => &[CODED, "InteractiveActivate Execute InteractiveExecute", PAST],
        "InformationRegister" => &["Read Update View Edit TotalsControl", PAST],
        "AccumulationRegister" | "AccountingRegister" => &["Read Update View Edit TotalsControl"],
        "CalculationRegister" => &["Read Update View Edit"],
        "Constant" => &["Read Update View Edit", PAST_CONSTANT],
        "Sequence" | "Recalculation" => &["Read Update"],
        "DocumentJournal" => &["Read View"],
        "Report" | "DataProcessor" => &["Use View"],
        "Subsystem" | "CommonForm" | "CommonCommand" | "FilterCriterion" | "Command" => &["View"],
        "SessionParameter" => &["Get Set"],
        "Operation" | "Method" | "IntegrationServiceChannel" => &["Use"],
        "Table" => &["Read Insert Update Delete View InteractiveInsert Edit InteractiveDelete InputByString"],
        "CommonAttribute" | "Attribute" | "StandardAttribute" | "TabularSection" | "StandardTabularSection" | "Dimension" | "Resource" | "AccountingFlag" | "ExtDimensionAccountingFlag" | "AddressingAttribute" | "Field" => &["View Edit"],
        _ => &[],
    };
    all.iter().flat_map(|x| x.split(' ')).collect()
}
/// What a right does not work without. Those that the kind does not have are passed over.
fn needs(right: &str) -> &'static [&'static str] {
    match right {
        "Insert" => &["Read", "Update"],
        "Update" | "Delete" | "ReadDataHistory" => &["Read"],
        "Posting" | "UndoPosting" | "Start" | "Execute" => &["Update"],
        "View" => &["Read", "Use"],
        "Edit" => &["View", "Update"],
        "InteractiveInsert" => &["Insert", "Edit"],
        "InteractiveSetDeletionMark" | "InteractiveClearDeletionMark" => &["View", "Update"],
        "InteractiveDelete" | "InteractiveDeleteMarked" => &["View", "Delete"],
        "InputByString" | "InteractiveActivate" => &["View"],
        "InteractivePosting" => &["View", "Posting"],
        "InteractivePostingRegular" => &["InteractivePosting"],
        "InteractiveUndoPosting" => &["View", "UndoPosting"],
        "InteractiveChangeOfPosted" => &["Edit"],
        "InteractiveStart" => &["View", "Start"],
        "InteractiveExecute" => &["View", "Execute"],
        "InteractiveDeletePredefinedData" => &["InteractiveDelete"],
        "InteractiveSetDeletionMarkPredefinedData" => &["InteractiveSetDeletionMark"],
        "InteractiveClearDeletionMarkPredefinedData" => &["InteractiveClearDeletionMark"],
        "InteractiveDeleteMarkedPredefinedData" => &["InteractiveDeleteMarked"],
        "ReadDataHistoryOfMissingData" => &["ReadDataHistory"],
        "UpdateDataHistory" | "UpdateDataHistorySettings" => &["Update"],
        "UpdateDataHistoryOfMissingData" | "UpdateDataHistoryVersionComment" => &["UpdateDataHistory"],
        "ViewDataHistory" => &["View", "ReadDataHistory"],
        "EditDataHistoryVersionComment" => &["ViewDataHistory", "UpdateDataHistoryVersionComment"],
        "SwitchToDataHistoryVersion" => &["ViewDataHistory", "Edit"],
        _ => &[],
    }
}
/// The word of the modules for a right: `Read` → `Чтение`.
pub fn right_name(right: &str) -> &str { crate::rights::RIGHTS.iter().find(|r| r.1 == right).map_or(right, |r| r.0) }
/// Whether rows may be restricted for a right of this kind.
pub fn restricts(tag: &str, right: &str) -> bool {
    matches!(right, "Read" | "Insert" | "Update" | "Delete") && !matches!(tag, "Constant" | "Configuration") && rights_of(tag).contains(&right)
}
/// The tag of what a path leads to: `Catalog.Товары.Attribute.Цена` → `Attribute`.
pub fn tag_of(path: &str) -> &str { let mut p = path.split('.'); let mut t = p.next().unwrap_or(""); while let (Some(_), Some(x)) = (p.next(), p.next()) { t = x } t }

/// The columns of the window: plain words over several rights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Column { See, Add, Change, Delete, Post }
impl Column {
    pub const ALL: [Column; 5] = [Column::See, Column::Add, Column::Change, Column::Delete, Column::Post];
    pub fn title(self) -> &'static str { match self { Column::See => t!("Видит"), Column::Add => t!("Добавляет"), Column::Change => t!("Меняет"), Column::Delete => t!("Удаляет"), Column::Post => t!("Проводит") } }
    /// The right whose restriction stands for the column.
    pub fn main(self) -> &'static str { match self { Column::See => "Read", Column::Add => "Insert", Column::Change => "Update", Column::Delete => "Delete", Column::Post => "Posting" } }
    pub fn rights(self, tag: &str) -> Vec<&'static str> {
        let all: &[&'static str] = match self {
            Column::See => &["Read", "Use", "Get", "View"],
            Column::Add => &["Insert", "InteractiveInsert"],
            Column::Change => &["Update", "Set", "Edit"],
            Column::Delete => &["Delete", "InteractiveDelete"],
            Column::Post => &["Posting", "UndoPosting", "InteractivePosting", "InteractivePostingRegular", "InteractiveUndoPosting"],
        };
        let own = rights_of(tag);
        all.iter().copied().filter(|r| own.contains(r)).collect()
    }
}
/// Rights with a word of their own that are not in the columns.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum More { Past, Mark, ByString, Posted, Marked, Totals, Start, Execute, Activate }
impl More {
    pub const ALL: [More; 9] = [More::Past, More::Mark, More::ByString, More::Posted, More::Marked, More::Totals, More::Start, More::Execute, More::Activate];
    pub fn title(self) -> &'static str {
        match self {
            More::Past => t!("История изменений"), More::Mark => t!("Пометка на удаление"), More::ByString => t!("Поиск при вводе в поле"), More::Posted => t!("Правка проведённых"), More::Marked => t!("Удаление помеченных"),
            More::Totals => t!("Управление итогами"), More::Start => t!("Запуск процесса"), More::Execute => t!("Выполнение задачи"), More::Activate => t!("Остановка и продолжение"),
        }
    }
    pub fn rights(self, tag: &str) -> Vec<&'static str> {
        let all: &[&'static str] = match self {
            More::Past => &["ReadDataHistory", "ViewDataHistory"], More::Mark => &["InteractiveSetDeletionMark", "InteractiveClearDeletionMark"], More::ByString => &["InputByString"], More::Posted => &["InteractiveChangeOfPosted"], More::Marked => &["InteractiveDeleteMarked"],
            More::Totals => &["TotalsControl"], More::Start => &["Start", "InteractiveStart"], More::Execute => &["Execute", "InteractiveExecute"], More::Activate => &["InteractiveActivate"],
        };
        let own = rights_of(tag);
        all.iter().copied().filter(|r| own.contains(r)).collect()
    }
}
/// How much of several rights is given. `None`: the object has no such rights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark { None, Off, Half, On }

// ---- what a configuration has

/// An object of the configuration that rights are given to.
#[derive(Clone, PartialEq, Debug)]
pub struct Object { pub tag: &'static str, /** `Продажи.Опт` for a subsystem inside another one. */ pub name: String, /** `Catalog.Товары` */ pub path: String }
/// All objects that rights are given to, by groups of `KINDS` and by names.
pub fn objects(root: &Path) -> R<Vec<Object>> {
    let file = root.join("Configuration.xml");
    let raw = read_raw(&file)?;
    let d = parse(&file, raw.trim_start_matches('\u{feff}'))?;
    let top = d.root_element().children().find(|c| c.is_element()).ok_or("Configuration.xml")?;
    let mut out = vec![];
    let own = child(top, "Properties").map(|p| txt(p, "Name")).unwrap_or_default();
    out.push(Object { tag: "Configuration", path: format!("Configuration.{own}"), name: own });
    for x in child(top, "ChildObjects").into_iter().flat_map(|c| c.children()).filter(|x| x.is_element()) {
        let Some((tag, _)) = KINDS.iter().find(|k| k.0 == x.tag_name().name()) else { continue };
        let name = x.text().unwrap_or("").trim().to_string();
        if *tag == "Subsystem" { nested(root, &root.join("Subsystems"), &name, "Subsystem", "", &mut out) } else { out.push(Object { tag, path: format!("{tag}.{name}"), name }) }
    }
    out.sort_by_cached_key(|o| (KINDS.iter().position(|k| k.0 == o.tag), o.name.to_lowercase()));
    Ok(out)
}
fn nested(root: &Path, dir: &Path, name: &str, above: &str, shown: &str, out: &mut Vec<Object>) {
    let (path, shown) = (format!("{above}.{name}"), if shown.is_empty() { name.to_string() } else { format!("{shown}.{name}") });
    out.push(Object { tag: "Subsystem", name: shown.clone(), path: path.clone() });
    let file = dir.join(format!("{name}.xml"));
    let Ok(raw) = read_raw(&file) else { return };
    let Ok(d) = parse(&file, raw.trim_start_matches('\u{feff}')) else { return };
    let inner = d.root_element().children().find(|c| c.is_element()).and_then(|t| child(t, "ChildObjects"));
    for x in inner.into_iter().flat_map(|c| c.children()).filter(|x| x.tag_name().name() == "Subsystem") { if let Some(n) = x.text() { nested(root, &dir.join(name).join("Subsystems"), n.trim(), &format!("{path}.Subsystem"), &shown, out) } }
}
/// Parts of an object that have rights of their own: fields, tables, commands, methods of services. Paths in the order of its file.
pub fn parts(root: &Path, path: &str) -> R<Vec<String>> {
    let (tag, name) = path.split_once('.').ok_or("")?;
    let folder = match tag {
        "BusinessProcess" => "BusinessProcesses", "FilterCriterion" => "FilterCriteria", "ChartOfCharacteristicTypes" => "ChartsOfCharacteristicTypes", "ChartOfAccounts" => "ChartsOfAccounts", "ChartOfCalculationTypes" => "ChartsOfCalculationTypes",
        "Configuration" | "Subsystem" => return Ok(vec![]),
        t => &format!("{t}s"),
    };
    let file = root.join(folder).join(format!("{name}.xml"));
    if !file.exists() { return Ok(vec![]) }
    fn walk(n: N, at: &str, out: &mut Vec<String>) {
        for x in child(n, "ChildObjects").into_iter().flat_map(|c| c.children()).filter(|x| x.is_element()) {
            let name = child(x, "Properties").map(|p| txt(p, "Name")).filter(|n| !n.is_empty()).unwrap_or_else(|| x.text().unwrap_or("").trim().to_string());
            if name.is_empty() { continue }
            let (tag, at) = (x.tag_name().name(), format!("{at}.{}.{name}", x.tag_name().name()));
            if !rights_of(tag).is_empty() { out.push(at.clone()) }
            walk(x, &at, out);
        }
    }
    let raw = read_raw(&file)?;
    let d = parse(&file, raw.trim_start_matches('\u{feff}'))?;
    let mut out = vec![];
    if let Some(top) = d.root_element().children().find(|c| c.is_element()) { walk(top, path, &mut out) }
    Ok(out)
}

// ---- the text

/// A restriction of rows. Without `fields` it is for all fields that no other restriction names.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rule { pub fields: Vec<String>, pub text: String }
/// `ПоСкладу(Поле)` and what stands for it in restrictions.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Template { pub name: String, pub text: String }
impl Template {
    /// The name without parameters.
    pub fn word(&self) -> &str { self.name.split('(').next().unwrap_or("").trim() }
    pub fn params(&self) -> Vec<&str> { self.name.split_once('(').map(|x| x.1.trim_end().trim_end_matches(')').split(',').map(str::trim).filter(|p| !p.is_empty()).collect()).unwrap_or_default() }
    /// How a restriction names it: `#ПоСкладу("")`.
    pub fn call(&self) -> String { let n = self.params().len(); if n == 0 { format!("#{}", self.word()) } else { format!("#{}({})", self.word(), vec!["\"\""; n].join(", ")) } }
}
/// `setForNewObjects`, `setForAttributesByDefault`, `independentRightsOfChildObjects`
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag { New, Parts, Apart }
impl Flag { fn tag(self) -> &'static str { match self { Flag::New => "setForNewObjects", Flag::Parts => "setForAttributesByDefault", Flag::Apart => "independentRightsOfChildObjects" } } }

/// A right in the text: places of the whole of it, of its value and of its restrictions.
struct Entry { name: String, on: bool, at: Range<usize>, value: Range<usize>, rules: Vec<(Range<usize>, Rule)> }
struct Known { path: String, at: Range<usize>, rights: Vec<Entry> }
#[derive(Default)]
struct Seen { flags: [Option<(bool, Range<usize>)>; 3], objects: Vec<Known>, index: HashMap<String, usize>, templates: Vec<(Range<usize>, Template)>, end: usize }
/// One change: the place, what stood there and what stands now.
#[derive(Clone)]
struct Step { at: usize, old: String, new: String }
/// What becomes of a right.
#[derive(Default, Clone)]
struct Turn { on: Option<bool>, rules: Option<Vec<Rule>> }
type Turns = Vec<(String, Vec<(String, Turn)>)>;
/// What went on and off together with what was pressed.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Moved { pub on: Vec<String>, pub off: Vec<String> }
impl Moved {
    /// In words; empty when nothing else was moved.
    pub fn said(&self) -> String {
        let names = |v: &[String]| v.iter().map(|r| right_name(r)).collect::<Vec<_>>().join(", ");
        match (self.on.is_empty(), self.off.is_empty()) { (true, true) => String::new(), (false, _) => t!("Без этого не работает, поэтому дано тоже: {names}", names = names(&self.on)), _ => t!("Без этого не работает, поэтому снято тоже: {names}", names = names(&self.off)) }
    }
}

const EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Rights xmlns=\"http://v8.1c.ru/8.2/roles\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"Rights\" version=\"2.18\">\r\n\t<setForNewObjects>false</setForNewObjects>\r\n\t<setForAttributesByDefault>true</setForAttributesByDefault>\r\n\t<independentRightsOfChildObjects>false</independentRightsOfChildObjects>\r\n</Rights>";

pub struct RoleDraft { pub path: PathBuf, text: String, /** What the disk has; `None`: there is no file yet. */ was: Option<String>, saved: String, seen: Seen, undo: Vec<Step>, redo: Vec<Step> }
impl RoleDraft {
    /// The rights of a role of a configuration. One that has got none yet has no file.
    pub fn open(root: &Path, role: &str) -> R<RoleDraft> {
        let path = root.join("Roles").join(role).join("Ext/Rights.xml");
        if !path.exists() && !root.join("Roles").join(format!("{role}.xml")).is_file() { return Err(t!("Нет роли «{role}»", role)) }
        let was = if path.exists() { Some(read_raw(&path)?) } else { None };
        let text = was.clone().unwrap_or_else(|| format!("\u{feff}{EMPTY}"));
        let seen = Seen::read(&path, &text)?;
        Ok(RoleDraft { path, saved: text.clone(), text, was, seen, undo: vec![], redo: vec![] })
    }
    pub fn text(&self) -> &str { &self.text }
    pub fn changed(&self) -> bool { self.text != self.saved }
    pub fn can_back(&self, forward: bool) -> bool { if forward { !self.redo.is_empty() } else { !self.undo.is_empty() } }
    /// One step back or forward. `false`: there are no more.
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(s) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let (from, to) = if forward { (&s.old, &s.new) } else { (&s.new, &s.old) };
        self.text.replace_range(s.at..s.at + from.len(), to);
        if forward { self.undo.push(s) } else { self.redo.push(s) }
        // a text that was here once is read without errors
        if let Ok(x) = Seen::read(&self.path, &self.text) { self.seen = x }
        true
    }
    /// To the disk, whole or not at all. A file that somebody else has changed meanwhile is not written over.
    pub fn save(&mut self) -> R<()> {
        if !self.changed() { return Ok(()) }
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        let now = match fs::read_to_string(&self.path) { Ok(t) => Some(t), Err(e) if e.kind() == std::io::ErrorKind::NotFound => None, Err(e) => return Err(fail(e)) };
        if now != self.was { return Err(t!("{path}: файл изменён другой программой. Откройте объект заново", path = self.path.display())) }
        if let Some(d) = self.path.parent() { fs::create_dir_all(d).map_err(fail)? }
        let new = self.path.with_extension("xml.new");
        fs::write(&new, &self.text).and_then(|_| fs::rename(&new, &self.path)).map_err(fail)?;
        self.was = Some(self.text.clone());
        self.saved = self.text.clone();
        Ok(())
    }

    // ---- what is given

    pub fn flag(&self, f: Flag) -> bool { self.seen.flags[f as usize].as_ref().is_some_and(|x| x.0) }
    fn known(&self, key: &str) -> Option<&Known> { self.seen.index.get(key).map(|n| &self.seen.objects[*n]) }
    fn entry(&self, key: &str, right: &str) -> Option<&Entry> { self.known(key)?.rights.iter().find(|r| r.name == right) }
    /// Whether the role gives a right to an object or to a part of it.
    pub fn given(&self, path: &str, right: &str) -> bool { self.gives(&low(path), right) }
    fn gives(&self, key: &str, right: &str) -> bool { self.entry(key, right).map_or_else(|| self.usual(key, right), |e| e.on) }
    /// What holds for a right that the file does not name.
    fn usual(&self, key: &str, right: &str) -> bool {
        if key.matches('.').count() < 2 || ownless(key) { return self.flag(Flag::New) }
        let whole = key.match_indices('.').nth(1).map_or(key, |x| &key[..x.0]);
        self.flag(Flag::Parts) && (self.flag(Flag::Apart) || !matches!(right, "View" | "Edit") || self.gives(whole, right))
    }
    /// Rights of an object: those of its kind and others that its file names.
    pub fn rights(&self, path: &str) -> Vec<String> {
        let mut v: Vec<String> = rights_of(tag_of(path)).into_iter().map(str::to_string).collect();
        if let Some(o) = self.known(&low(path)) { for r in &o.rights { if !v.contains(&r.name) { v.push(r.name.clone()) } } }
        v
    }
    fn mark(&self, path: &str, rights: &[&str]) -> Mark {
        let key = low(path);
        match (rights.iter().filter(|r| self.gives(&key, r)).count(), rights.len()) { (_, 0) => Mark::None, (0, _) => Mark::Off, (a, b) if a == b => Mark::On, _ => Mark::Half }
    }
    pub fn column(&self, path: &str, c: Column) -> Mark { self.mark(path, &c.rights(tag_of(path))) }
    pub fn more(&self, path: &str, m: More) -> Mark { self.mark(path, &m.rights(tag_of(path))) }
    /// Parts of an object that the file names.
    pub fn named_parts(&self, path: &str) -> Vec<&str> { let k = format!("{}.", low(path)); self.seen.objects.iter().filter(|o| low(&o.path).starts_with(&k)).map(|o| o.path.as_str()).collect() }
    /// Whether the role lets anything be done with an object or with a part of it.
    pub fn any(&self, path: &str) -> bool { let key = low(path); rights_of(tag_of(path)).iter().any(|r| self.gives(&key, r)) || self.known(&key).is_some_and(|o| o.rights.iter().any(|r| r.on)) }
    pub fn limited(&self, path: &str) -> bool { self.known(&low(path)).is_some_and(|o| o.rights.iter().any(|r| r.on && !r.rules.is_empty())) }
    /// Objects with parts that the file names and gives something to: keys in lower case.
    pub fn owners_of_parts(&self) -> HashSet<String> {
        self.seen.objects.iter().filter(|o| o.rights.iter().any(|r| r.on)).map(|o| low(&o.path)).filter(|k| !k.starts_with("subsystem.")).filter_map(|k| { let at = k.match_indices('.').nth(1)?.0; Some(k[..at].to_string()) }).collect()
    }
    pub fn rules(&self, path: &str, right: &str) -> Vec<Rule> { self.entry(&low(path), right).map(|e| e.rules.iter().map(|r| r.1.clone()).collect()).unwrap_or_default() }
    pub fn templates(&self) -> Vec<Template> { self.seen.templates.iter().map(|t| t.1.clone()).collect() }
    /// Rights in the file that this program does not know: the object and the right, each kind once.
    pub fn strange(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self.seen.objects.iter().flat_map(|o| { let tag = tag_of(&o.path).to_string(); let own = rights_of(&tag); o.rights.iter().filter(move |r| !own.contains(&&*r.name)).map(move |r| (tag.clone(), r.name.clone())) }).collect();
        v.sort();
        v.dedup();
        v
    }

    // ---- changes

    /// A right goes on with all it needs, or off with all that needs it.
    pub fn set(&mut self, path: &str, right: &str, on: bool) -> R<Moved> { self.set_all(path, &[right], on) }
    pub fn set_column(&mut self, path: &str, c: Column, on: bool) -> R<Moved> { self.set_all(path, &c.rights(tag_of(path)), on) }
    pub fn set_more(&mut self, path: &str, m: More, on: bool) -> R<Moved> { self.set_all(path, &m.rights(tag_of(path)), on) }
    pub fn set_all(&mut self, path: &str, rights: &[&str], on: bool) -> R<Moved> {
        let own = self.rights(path);
        let mut all: Vec<String> = rights.iter().map(|r| r.to_string()).collect();
        let mut k = 0;
        while k < all.len() {
            let now = all[k].clone();
            let next: Vec<&String> = own.iter().filter(|r| if on { needs(&now).contains(&r.as_str()) } else { needs(r).contains(&now.as_str()) }).collect();
            for r in next { if !all.contains(r) { all.push(r.clone()) } }
            k += 1;
        }
        let key = low(path);
        all.retain(|r| self.gives(&key, r) != on);
        let more: Vec<String> = own.iter().filter(|r| all.contains(r) && !rights.contains(&r.as_str())).cloned().collect();
        self.turn(vec![(path.into(), all.into_iter().map(|r| (r, Turn { on: Some(on), rules: None })).collect())])?;
        Ok(if on { Moved { on: more, off: vec![] } } else { Moved { on: vec![], off: more } })
    }
    /// The same restrictions for several rights; those that are not given are passed over.
    pub fn set_rules(&mut self, path: &str, rights: &[&str], rules: &[Rule]) -> R<()> {
        let key = low(path);
        let v = rights.iter().filter(|r| self.gives(&key, r)).map(|r| (r.to_string(), Turn { on: None, rules: Some(rules.to_vec()) })).collect();
        self.turn(vec![(path.into(), v)])
    }
    /// `all`: every object of the configuration. What they have now stays: with a flag only objects that come later are meant.
    pub fn set_flag(&mut self, f: Flag, on: bool, all: &[Object]) -> R<()> {
        if self.flag(f) == on { return Ok(()) }
        let mut edits: Vec<(Range<usize>, String)> = vec![];
        match &self.seen.flags[f as usize] {
            Some((_, at)) => edits.push((at.clone(), on.to_string())),
            None => return Err(t!("В файле нет «{tag}»", tag = f.tag())),
        }
        if f == Flag::New {
            let mut turns: Turns = vec![];
            // what an earlier turn of the flag has written goes when it says the same as the flag again
            let first = Seen::read(&self.path, &self.saved)?.index;
            for o in self.seen.objects.iter().filter(|o| { let key = low(&o.path); (key.matches('.').count() < 2 || ownless(&key)) && !first.contains_key(&key) && o.rights.iter().all(|r| r.on == on && r.rules.is_empty()) }) { turns.push((o.path.clone(), o.rights.iter().map(|r| (r.name.clone(), Turn { on: Some(on), rules: None })).collect())) }
            for o in all {
                let key = low(&o.path);
                let v = self.rights(&o.path).into_iter().filter(|r| self.entry(&key, r).is_none()).map(|r| (r, Turn { on: Some(!on), rules: None })).collect::<Vec<_>>();
                if !v.is_empty() { turns.push((o.path.clone(), v)) }
            }
            for p in self.seen.objects.iter().filter(|o| ownless(&low(&o.path)) && !all.iter().any(|a| a.path == o.path)) { let key = low(&p.path); turns.push((p.path.clone(), self.rights(&p.path).into_iter().filter(|r| self.entry(&key, r).is_none()).map(|r| (r, Turn { on: Some(!on), rules: None })).collect())) }
            edits.extend(self.edits(&turns, Some(on)));
        }
        self.put(edits)
    }
    /// A template: a new one when `old` is `None`, gone when `new` is.
    pub fn set_template(&mut self, old: Option<&str>, new: Option<&Template>) -> R<()> {
        let nl = self.gaps();
        let at = old.and_then(|o| self.seen.templates.iter().find(|t| t.1.word().to_lowercase() == Template { name: o.into(), text: String::new() }.word().to_lowercase()));
        if let Some(n) = new {
            crate::change::good_name(n.word())?;
            if self.seen.templates.iter().any(|t| t.1.word().to_lowercase() == n.word().to_lowercase() && at.is_none_or(|a| a.0 != t.0)) { return Err(t!("Имя «{name}» уже есть", name = n.word())) }
        }
        let xml = |t: &Template| format!("<restrictionTemplate>{r}<name>{}</name>{r}<condition>{}</condition>{o}</restrictionTemplate>", esc(&t.name), self.lines(&t.text), r = nl.right, o = nl.object);
        let edit = match (at, new) {
            (Some(a), Some(n)) => (a.0.clone(), xml(n)),
            (Some(a), None) => (self.with_gap(&a.0), String::new()),
            (None, Some(n)) => { let end = self.seen.templates.last().map(|t| t.0.end).unwrap_or(self.seen.end); (end..end, format!("{}{}", nl.object, xml(n))) }
            _ => return Ok(()),
        };
        self.put(vec![edit])
    }
    fn turn(&mut self, turns: Turns) -> R<()> { let e = self.edits(&turns, None); self.put(e) }
    /// Text with the ends of lines of the file.
    fn lines(&self, t: &str) -> String { let t = esc(&t.replace("\r\n", "\n")); if self.text.contains("\r\n") { t.replace('\n', "\r\n") } else { t } }
    /// An element with the empty place before it.
    fn with_gap(&self, r: &Range<usize>) -> Range<usize> { self.text[..r.start].trim_end().len()..r.end }
    fn gaps(&self) -> Gaps {
        let nl = if self.text.contains("\r\n") { "\r\n" } else { "\n" };
        let before = |at: usize| self.text[self.text[..at].trim_end().len()..at].to_string();
        let usual = |n: usize| format!("{nl}{}", "\t".repeat(n));
        let object = self.seen.objects.first().map(|o| before(o.at.start)).unwrap_or_else(|| self.seen.flags.iter().flatten().next().map_or(usual(1), |f| { let tag = self.text[..f.1.start].rfind('<').unwrap_or(0); before(tag) }));
        let some = self.seen.objects.iter().find_map(|o| o.rights.first());
        let right = some.map_or_else(|| usual(2), |r| before(r.at.start));
        let inner = some.and_then(|r| { let open = r.at.start + "<right>".len(); let end = open + self.text[open..].find('<')?; Some(self.text[open..end].to_string()) }).unwrap_or_else(|| usual(3));
        let deep = if inner.is_empty() { String::new() } else { format!("{inner}\t") };
        Gaps { object, right, inner, deep }
    }
    fn rules_xml(&self, rules: &[Rule], g: &Gaps) -> String {
        rules.iter().map(|r| format!("{i}<restrictionByCondition>{}{d}<condition>{}</condition>{i}</restrictionByCondition>", r.fields.iter().map(|f| format!("{}<field>{}</field>", g.deep, esc(f))).collect::<String>(), self.lines(&r.text), i = g.inner, d = g.deep)).collect()
    }
    /// Changes of the text; `new`: `setForNewObjects` becomes this at the same time.
    fn edits(&self, turns: &Turns, new: Option<bool>) -> Vec<(Range<usize>, String)> {
        let g = self.gaps();
        let end = self.seen.objects.last().map(|o| o.at.end).unwrap_or(self.seen.end);
        // new objects stand before the templates
        let end = self.seen.templates.first().map_or(end, |t| end.min(self.with_gap(&t.0).start));
        let (mut out, mut fresh) = (vec![], String::new());
        for (path, v) in turns {
            let key = low(path);
            let usual = |r: &str| match new { Some(n) if key.matches('.').count() < 2 || ownless(&key) => n, _ => self.usual(&key, r) };
            // the default of these is not written down anywhere: they are always named
            let sure = |r: &str, on: bool| usual(r) == on && !told(&key);
            let xml = |r: &str, on: bool, rules: &[Rule]| { let inner = &g.inner; format!("{}<right>{inner}<name>{r}</name>{inner}<value>{on}</value>{}{}</right>", g.right, self.rules_xml(rules, &g), closing(&g)) };
            let known = self.known(&key);
            let (mut gone, mut mine, mut added) = (0, vec![], 0);
            for (r, t) in v {
                match known.and_then(|k| k.rights.iter().find(|e| e.name == *r)) {
                    Some(e) => {
                        let on = t.on.unwrap_or(e.on);
                        let old: Vec<Rule> = e.rules.iter().map(|x| x.1.clone()).collect();
                        // a restriction of what is not given says nothing
                        let rules = if on { t.rules.clone().unwrap_or_else(|| old.clone()) } else { vec![] };
                        if rules.is_empty() && t.on.is_some() && sure(r, on) { gone += 1; mine.push((self.with_gap(&e.at), String::new())); continue }
                        if on != e.on { mine.push((e.value.clone(), on.to_string())) }
                        if rules == old { continue }
                        if rules.len() == old.len() { for (k, x) in rules.iter().enumerate().filter(|(k, x)| **x != old[*k]) { mine.push((self.with_gap(&e.rules[k].0), self.rules_xml(std::slice::from_ref(x), &g))) } continue }
                        let from = self.text[e.value.end..].find('>').map_or(e.value.end, |n| e.value.end + n + 1);
                        mine.push((from..e.rules.last().map_or(from, |r| r.0.end), self.rules_xml(&rules, &g)));
                    }
                    None => {
                        let (on, rules) = (t.on.unwrap_or_else(|| usual(r)), t.rules.clone().unwrap_or_default());
                        if rules.is_empty() && sure(r, on) { continue }
                        added += 1;
                        let at = known.map_or(0, |k| k.rights.iter().rev().find(|e| rank(&e.name) <= rank(r)).map(|e| e.at.end).or_else(|| k.rights.first().map(|e| self.with_gap(&e.at).start)).unwrap_or_else(|| self.text[..k.at.end].rfind("</").map_or(k.at.end, |n| self.text[..n].trim_end().len())));
                        mine.push((at..at, xml(r, on, &rules)));
                    }
                }
            }
            match known {
                Some(k) if added == 0 && gone > 0 && gone == k.rights.len() => out.push((self.with_gap(&k.at), String::new())),
                Some(_) => {
                    let mut v = mine;
                    v.sort_by_key(|x| (x.0.start, x.0.end));
                    // names of new rights that stand at one place go in the order of the platform
                    let word = |t: &str| t.split_once("<name>").and_then(|x| x.1.split_once('<')).map_or(usize::MAX, |x| rank(x.0));
                    let mut n = 0;
                    while n < v.len() { let m = (n..v.len()).take_while(|j| v[*j].0 == v[n].0 && v[*j].0.is_empty()).count().max(1); v[n..n + m].sort_by_key(|x| word(&x.1)); n += m }
                    out.extend(v)
                }
                None if mine.is_empty() => {}
                None => {
                    let word = |t: &str| t.split_once("<name>").and_then(|x| x.1.split_once('<')).map_or(usize::MAX, |x| rank(x.0));
                    mine.sort_by_key(|x| word(&x.1));
                    fresh += &format!("{o}<object>{r}<name>{}</name>{}{o}</object>", esc(path), mine.into_iter().map(|x| x.1).collect::<String>(), o = g.object, r = g.right)
                }
            }
        }
        if !fresh.is_empty() { out.push((end..end, fresh)) }
        out
    }
    /// All changes at once are one step; a change that breaks the file is not made.
    fn put(&mut self, mut edits: Vec<(Range<usize>, String)>) -> R<()> {
        edits.sort_by_key(|x| (x.0.start, x.0.end));
        let mut new = String::with_capacity(self.text.len() + 1024);
        let mut last = 0;
        for (r, t) in &edits { new += &self.text[last..r.start]; new += t; last = r.end }
        new += &self.text[last..];
        if new == self.text { return Ok(()) }
        let seen = Seen::read(&self.path, &new)?;
        let (from, to) = (edits.first().map_or(0, |e| e.0.start), self.text.len() - edits.iter().map(|e| e.0.end).max().unwrap_or(0));
        let step = Step { at: from, old: self.text[from..self.text.len() - to].into(), new: new[from..new.len() - to].into() };
        self.undo.push(step);
        if self.undo.len() > 500 { self.undo.remove(0); }
        self.redo.clear();
        (self.text, self.seen) = (new, seen);
        Ok(())
    }
}
struct Gaps { object: String, right: String, inner: String, deep: String }
/// Before `</right>`: as before `<right>`, when its parts stand on lines of their own.
fn closing(g: &Gaps) -> String { if g.inner.is_empty() { String::new() } else { g.right.clone() } }
fn rank(right: &str) -> usize { ORDER.split(' ').position(|x| x == right).unwrap_or(usize::MAX) }
/// Things that are written as parts and are not: the flag of parts says nothing of them.
fn ownless(key: &str) -> bool { ["subsystem.", "httpservice.", "integrationservice."].iter().any(|k| key.starts_with(k)) }
/// Commands and operations of web services: dumps name them even where parts have everything, so what holds for silence is not clear.
fn told(key: &str) -> bool { let t = tag_of(key); matches!(t, "command" | "operation") }

impl Seen {
    fn read(path: &Path, text: &str) -> R<Seen> {
        let body = text.trim_start_matches('\u{feff}');
        let shift = text.len() - body.len();
        let d = parse(path, body)?;
        let root = d.root_element();
        let at = |r: Range<usize>| r.start + shift..r.end + shift;
        // between the tags
        let inside = |n: N| { let r = n.range(); let s = &body[r.clone()]; let a = s.find('>').map_or(0, |x| x + 1); let b = s.rfind("</").unwrap_or(a); at(r.start + a..r.start + b.max(a)) };
        let all = |n: N, t: &str| -> String { child(n, t).map(|c| c.descendants().filter(|x| x.is_text()).filter_map(|x| x.text()).collect()).unwrap_or_default() };
        let mut o = Seen::default();
        for (k, f) in [Flag::New, Flag::Parts, Flag::Apart].into_iter().enumerate() { o.flags[k] = child(root, f.tag()).map(|n| (n.text().unwrap_or("").trim() == "true", inside(n))) }
        o.end = o.flags.iter().flatten().map(|f| f.1.end + text[f.1.end..].find('>').map_or(0, |n| n + 1)).max().unwrap_or_else(|| text.rfind("</").unwrap_or(text.len()));
        for x in root.children().filter(|x| x.is_element()) {
            match x.tag_name().name() {
                "object" => {
                    let rights = x.children().filter(|y| y.tag_name().name() == "right").map(|y| Entry {
                        name: txt(y, "name"), on: txt(y, "value") == "true", at: at(y.range()), value: child(y, "value").map_or_else(|| at(y.range()), inside),
                        rules: y.children().filter(|c| c.tag_name().name() == "restrictionByCondition").map(|c| (at(c.range()), Rule { fields: c.children().filter(|f| f.tag_name().name() == "field").filter_map(|f| f.text()).map(|f| f.trim().to_string()).collect(), text: all(c, "condition") })).collect(),
                    }).collect();
                    let known = Known { path: txt(x, "name"), at: at(x.range()), rights };
                    o.index.entry(low(&known.path)).or_insert(o.objects.len());
                    o.objects.push(known);
                }
                "restrictionTemplate" => o.templates.push((at(x.range()), Template { name: txt(x, "name"), text: all(x, "condition") })),
                _ => {}
            }
        }
        Ok(o)
    }
}

/// Roles of a configuration by their names.
pub fn roles(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(root.join("Roles")).into_iter().flatten().flatten().filter_map(|e| { let p = e.path(); (p.extension()? == "xml").then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()))? }).collect();
    v.sort_by_cached_key(|n| n.to_lowercase());
    v
}
/// The heading of a role.
pub fn title(root: &Path, role: &str, lang: &str) -> String { Draft::open(&root.join("Roles").join(format!("{role}.xml"))).and_then(|d| d.title(&[], lang)).unwrap_or_default() }
