//! Metadata from an XML dump of a configuration (`Catalogs/*.xml`, `Documents/*.xml`...).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind { Catalog, Document, Enum, Accum, Info, Constant, Chart, Exchange, Process, Task, Report, Processor, Journal, Accounts, Ledger, CalcTypes, Calc, Sequence, /** A part of a calculation register, not in `ALL`: its name is `Регистр.Перерасчет`. */ Recalc, /** Points of the map of a business process, not in `ALL`: values of a hidden object with the name of the process. */ Points }
/// Words of a kind: folder of the dump, tag, word of the query language, collection of the language, heading.
type Words = (Kind, &'static str, &'static str, &'static str, &'static str, &'static str);
const WORDS: [Words; 20] = [
    (Kind::Catalog, "Catalogs", "Catalog", "Справочник", "справочники", "Справочники"),
    (Kind::Document, "Documents", "Document", "Документ", "документы", "Документы"),
    (Kind::Enum, "Enums", "Enum", "Перечисление", "перечисления", "Перечисления"),
    (Kind::Accum, "AccumulationRegisters", "AccumulationRegister", "РегистрНакопления", "регистрынакопления", "Регистры накопления"),
    (Kind::Info, "InformationRegisters", "InformationRegister", "РегистрСведений", "регистрысведений", "Регистры сведений"),
    (Kind::Constant, "Constants", "Constant", "Константа", "константы", "Константы"),
    (Kind::Chart, "ChartsOfCharacteristicTypes", "ChartOfCharacteristicTypes", "ПланВидовХарактеристик", "планывидовхарактеристик", "Планы видов характеристик"),
    (Kind::Exchange, "ExchangePlans", "ExchangePlan", "ПланОбмена", "планыобмена", "Планы обмена"),
    (Kind::Process, "BusinessProcesses", "BusinessProcess", "БизнесПроцесс", "бизнеспроцессы", "Бизнес-процессы"),
    (Kind::Task, "Tasks", "Task", "Задача", "задачи", "Задачи"),
    (Kind::Report, "Reports", "Report", "Отчет", "отчеты", "Отчёты"),
    (Kind::Processor, "DataProcessors", "DataProcessor", "Обработка", "обработки", "Обработки"),
    (Kind::Journal, "DocumentJournals", "DocumentJournal", "ЖурналДокументов", "журналыдокументов", "Журналы документов"),
    (Kind::Accounts, "ChartsOfAccounts", "ChartOfAccounts", "ПланСчетов", "планысчетов", "Планы счетов"),
    (Kind::Ledger, "AccountingRegisters", "AccountingRegister", "РегистрБухгалтерии", "регистрыбухгалтерии", "Регистры бухгалтерии"),
    (Kind::CalcTypes, "ChartsOfCalculationTypes", "ChartOfCalculationTypes", "ПланВидовРасчета", "планывидоврасчета", "Планы видов расчёта"),
    (Kind::Calc, "CalculationRegisters", "CalculationRegister", "РегистрРасчета", "регистрырасчета", "Регистры расчёта"),
    (Kind::Sequence, "Sequences", "Sequence", "Последовательность", "последовательности", "Последовательности"),
    (Kind::Recalc, "Recalculations", "Recalculation", "Перерасчет", "перерасчеты", "Перерасчёты"),
    (Kind::Points, "RoutePoints", "BusinessProcessRoutePoint", "ТочкаМаршрутаБизнесПроцесса", "точкимаршрутабизнеспроцессов", "Точки маршрута"),
];
impl Kind {
    pub const ALL: [Kind; 18] = [Kind::Catalog, Kind::Document, Kind::Enum, Kind::Accum, Kind::Info, Kind::Constant, Kind::Chart, Kind::Exchange, Kind::Process, Kind::Task, Kind::Report, Kind::Processor, Kind::Journal, Kind::Accounts, Kind::Ledger, Kind::CalcTypes, Kind::Calc, Kind::Sequence];
    fn words(self) -> &'static Words { &WORDS[self as usize] }
    pub fn folder(self) -> &'static str { self.words().1 }
    pub fn tag(self) -> &'static str { self.words().2 }
    /// The word of the query language and of table names.
    pub fn ru(self) -> &'static str { self.words().3 }
    /// The collection of managers, in lower case.
    pub fn plural(self) -> &'static str { self.words().4 }
    pub fn title(self) -> &'static str { self.words().5 }
    pub fn by_tag(t: &str) -> Option<Kind> { WORDS.iter().find(|w| w.2 == t).map(|w| w.0) }
    /// The word of the query language in lower case.
    pub fn by_word(low: &str) -> Option<Kind> { WORDS.iter().find(|w| crate::fast::is(w.3, low)).map(|w| w.0) }
    /// Objects with a code and a name.
    pub fn coded(self) -> bool { matches!(self, Kind::Catalog | Kind::Chart | Kind::Exchange | Kind::Accounts | Kind::CalcTypes) }
    /// Objects with a number and a date.
    pub fn numbered(self) -> bool { matches!(self, Kind::Document | Kind::Process | Kind::Task) }
    /// Objects that are written by `Записать` and have references.
    pub fn stored(self) -> bool { self.coded() || self.numbered() }
    /// Its references are values that the configuration lists.
    pub fn listed(self) -> bool { matches!(self, Kind::Enum | Kind::Points) }
    pub fn has_ref(self) -> bool { self.stored() || self.listed() }
    /// Without a form of its own it is shown by one made from the metadata.
    pub fn listed_by_form(self) -> bool { matches!(self, Kind::Info | Kind::Accounts | Kind::Chart) }
    pub fn register(self) -> bool { matches!(self, Kind::Accum | Kind::Info | Kind::Ledger | Kind::Calc | Kind::Recalc) }
}
/// The types a field may hold. `refs` are indexes of metadata objects. `any`: a type this version does not know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ty { pub num: Option<u32>, pub str: Option<u32>, pub date: bool, pub boolean: bool, pub refs: Vec<usize>, pub any: bool,
    /// A number that stands for a value of this system enumeration: `ВидДвиженияНакопления`.
    pub sys: Option<&'static str>,
    /// `ПРЕДСТАВЛЕНИЕ()` of a query: the value becomes a text when it leaves the database.
    pub shown: bool,
    /// `ХранилищеЗначения`: `any`, too, for it is kept as a marked value.
    pub store: bool,
    /// A column of a query that was `Т.Ссылка.Имя` without a name of its own: it is `СсылкаИмя`, and `Имя` finds it, too.
    pub short: bool,
    /// What is no matter for the base: digits, parts of a date, types it does not keep.
    pub fine: crate::typing::Exact }
/// Digits after the point of a number without qualifiers.
pub const ANY_FRACTION: u32 = 28;
impl Ty {
    pub fn num(f: u32) -> Ty { Ty { num: Some(f), ..Default::default() } }
    pub fn sys(e: &'static str) -> Ty { Ty { num: Some(0), sys: Some(e), ..Default::default() } }
    pub fn text(l: u32) -> Ty { Ty { str: Some(l), ..Default::default() } }
    pub fn date() -> Ty { Ty { date: true, ..Default::default() } }
    pub fn boolean() -> Ty { Ty { boolean: true, ..Default::default() } }
    pub fn refs(r: Vec<usize>) -> Ty { Ty { refs: r, ..Default::default() } }
    pub fn count(&self) -> usize {
        self.simple() + self.refs.len()
    }
    fn simple(&self) -> usize { self.num.is_some() as usize + self.str.is_some() as usize + self.date as usize + self.boolean as usize }
    /// Values of several storage types in one field: the database keeps them with a mark of the type.
    pub fn mixed(&self) -> bool { self.any || self.simple() + !self.refs.is_empty() as usize > 1 }
    pub fn merge(self, b: Ty) -> Ty {
        let fine = crate::typing::both(&self, &b);
        let sys = if b.num.is_none() { self.sys } else if self.num.is_none() || self.sys == b.sys { b.sys } else { None };
        let mut refs = self.refs;
        for r in b.refs { if !refs.contains(&r) { refs.push(r) } }
        Ty { num: self.num.max(b.num), str: match (self.str, b.str) { (Some(0), _) | (_, Some(0)) => Some(0), (a, b) => a.max(b) }, date: self.date || b.date, boolean: self.boolean || b.boolean, any: self.any || b.any, refs, sys, shown: self.shown || b.shown, store: self.store || b.store, short: false, fine }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { Std, Dim, Res, Attr, /// `СубконтоДт1`, `ВидСубконтоДт1`: only `ДвиженияССубконто` shows them.
    Sub }
#[derive(Clone, Debug)]
pub struct Field { /// The heading; empty when the configuration gives none.
    pub title: String, pub name: String, pub low: String, pub ty: Ty, pub role: Role, /// Must be filled, as `ПроверитьЗаполнение` sees it.
    pub required: bool,
    /// Accounting: "Дт" or "Кт" when each side of a record has its own value, else empty.
    pub side: &'static str,
    /// Accounting: kept only for accounts with this flag, a name in lower case.
    pub flag: String,
    /// `Индексировать`: rows are often looked for by this field.
    pub index: bool,
    /// Limits, the first value and what is offered; `None`: nothing special.
    pub rule: Option<std::sync::Arc<crate::choice::Rule>> }
impl Field {
    /// The heading, or the name as words.
    pub fn label(&self) -> String { if !self.title.is_empty() { return self.title.clone() } let t = crate::ui::label(&self.name); if self.role == Role::Std { crate::tr::tr(&t).into() } else { t } }
    /// The name without `Дт` and `Кт`.
    pub fn base(&self) -> &str { self.name.strip_suffix(self.side).unwrap_or(&self.name) }
}
#[derive(Debug)]
pub struct Tab { pub title: String, pub name: String, pub low: String, pub fields: Vec<Field>, pub required: bool }
impl Tab { /** As people see it. */ pub fn label(&self) -> String { if self.title.is_empty() { crate::ui::label(&self.name) } else { self.title.clone() } } }
/// A predefined item: its name and id are in `values` under the same number.
#[derive(Debug, Default)]
pub struct Predefined { pub code: String, pub title: String, pub folder: bool, pub parent: Option<usize>, pub ty: Option<Ty>, pub account: Option<Account>,
    /// A calculation type: `ПериодДействияБазовый`, then names of leading, displacing and base types, `chart.type` in lower case.
    pub calc: Option<(bool, [Vec<String>; 3])> }
/// The schedule of a calculation register: an information register, its resource and date, and pairs of its dimension with a field of this register.
#[derive(Debug, Clone)]
pub struct Schedule { pub register: usize, pub value: String, pub date: String, pub links: Vec<(String, String)> }
/// `Перерасчет` of a calculation register. For each dimension: the field of the register it repeats, and fields of leading registers to compare it with.
#[derive(Debug, Clone)]
pub struct Recalc { pub register: usize, pub dims: Vec<(String, Vec<(usize, String)>)> }
/// Tables of a calculation type; the element of `Predefined.xml` for each.
pub const CALC_TABS: [(&str, &str); 3] = [("ВедущиеВидыРасчета", "Leading"), ("ВытесняющиеВидыРасчета", "Displaced"), ("БазовыеВидыРасчета", "Base")];
/// A predefined account. `kind`: the number of `ВидСчета`. `flags`: names in lower case. `subs`: predefined kinds of subconto, only turnovers, flags.
#[derive(Debug, Default)]
pub struct Account { pub kind: i64, pub off: bool, pub order: String, pub flags: Vec<String>, pub subs: Vec<(String, bool, Vec<String>)> }
#[derive(Debug)]
pub struct MetaObj {
    pub kind: Kind, pub name: String, pub low: String, pub synonym: String, pub uuid: [u8; 16],
    pub fields: Vec<Field>, pub tabs: Vec<Tab>,
    /// Numbers of parts by their names in lower case: `цена`, `товары.` for a table, `товары.цена`.
    pub ids: HashMap<String, [u8; 16]>,
    /// Values of an enumeration or predefined items: name, synonym, id.
    pub values: Vec<(String, String, [u8; 16])>,
    /// Registers of a document's records.
    pub registers: Vec<usize>,
    pub predefined: Vec<Predefined>,
    /// The types of characteristics.
    pub value_type: Ty,
    /// `number_period`: numbers start again with it, empty for never. `numerator`: other documents share the numbers.
    pub code_len: usize, pub code_text: bool, pub number_period: &'static str, pub autonumber: bool, /** `ОперативноеПроведение`. */ pub live: bool, pub unique: bool, pub numerator: Option<String>,
    /// Accumulation: a balance register. Information: periodic.
    pub balance: bool, pub periodic: bool, pub subordinate: bool,
    /// The time of records of a periodic register goes down to the start of this period.
    pub period: &'static str,
    /// A document fills its sequences when it is posted; a sequence moves its boundary forward then.
    pub fills: bool, pub moves: bool,
    /// A document whose module leaves locks to the platform: `РежимУправленияБлокировкойДанных` is `Автоматический`.
    pub auto_lock: bool,
    /// Documents of a journal or a sequence, and its columns or dimensions: a name with fields of the documents.
    pub documents: Vec<usize>, pub columns: Vec<(String, Vec<(usize, String)>)>,
    /// Accounting: the chart of a register, or the kinds of subconto of a chart; how many subcontos an account may have; records have two accounts.
    pub chart: Option<usize>, pub subs: usize, pub double: bool,
    /// Calculation: `chart` is the chart of types; types depend on others by the action period, not by the registration one.
    pub by_action: bool, pub schedule: Option<Schedule>, pub recalc: Option<Recalc>,
    /// The text of a reference is its code.
    pub by_code: bool,
    /// Documents that are only written and never posted.
    pub no_posting: bool,
    /// `InputByString`: names of fields a thing is found by.
    pub by_text: Vec<String>,
    /// Names of the main forms: of an object, a list, a choice, a folder.
    pub forms: [String; 4],
    /// Reports: full names of the main form, of those of settings and of a variant, see `variant.rs`.
    pub report_forms: [String; 3],
    /// A report has a schema of data composition.
    pub schema: bool,
    /// Exchange plan: the objects of its content and whether their changes are registered by themselves.
    pub content: Vec<(usize, bool)>,
    /// Independent information register: fields of the main filter (`Основной отбор`) in lower case; changes are registered by them.
    pub main_filter: Vec<String>,
    pub dir: PathBuf,
    /// What may be made on the basis of this one: `BasedOn` of those objects.
    pub makes: Vec<usize>,
    /// What a write and a delete do besides.
    pub manners: crate::manners::Manners,
    /// An external report or processor: it is in no configuration, see `outer.rs`.
    /// It holds the mark of its files.
    pub outer: Option<String>,
    /// The module of the manager says how things are called, and which form they open.
    pub(crate) says: std::sync::OnceLock<(bool, bool)>,
}
impl MetaObj {
    /// The word of its full name: `Справочник`, `ВнешняяОбработка`.
    pub fn word(&self) -> &'static str { if self.outer.is_none() { self.kind.ru() } else if self.kind == Kind::Report { "ВнешнийОтчет" } else { "ВнешняяОбработка" } }
    pub fn table(&self) -> String { format!("{}_{}", self.kind.ru(), self.name) }
    pub fn field(&self, low: &str) -> Option<usize> { place(&self.fields, low) }
}
#[derive(Default)]
pub struct Config {
    pub objects: crate::outer::Objects,
    pub index: HashMap<(&'static str, String), usize>,
    pub by_uuid: HashMap<[u8; 16], usize>,
    /// Common modules: name, folder, global.
    pub modules: Vec<(String, PathBuf, bool)>,
    /// `ОпределяемыйТип`, by the name in lower case.
    pub defined: HashMap<String, Ty>,
    pub subscriptions: Vec<Subscription>,
    /// Session parameters: name, name in lower case, type.
    pub session: Vec<(String, String, Ty)>,
    /// Functional options: name in lower case and the constant that keeps it, if it is kept in a constant.
    pub options: HashMap<String, Option<usize>>,
    pub jobs: Vec<Job>,
    /// Those of the top level, with their parts inside.
    pub subsystems: Vec<crate::sections::Subsystem>,
    /// Commands, their groups by names in lower case, and functional options of things: `catalog.товары`.
    pub actions: Vec<crate::commands::Action>, pub places: HashMap<String, crate::commands::Place>, pub optional: HashMap<String, Vec<String>>,
    /// Maps of business processes, by the numbers of the processes.
    pub routes: HashMap<usize, crate::route::Route>,
    pub root: PathBuf,
    /// The configuration as its author keeps it: the same as `root` unless extensions are put over it. What changes the configuration writes here.
    pub origin: PathBuf,
    /// The extensions it has.
    pub extended: Option<std::sync::Arc<crate::ext::Applied>>,
    /// What a report has when it names no forms of its own: the main one, of settings, of a variant.
    pub report_forms: [String; 3],
    /// The code of the main language: `ru`.
    pub lang: String,
    /// The code of the language its texts are shown in: that of the user when it is not the main one. Empty: the main one.
    pub show: String,
}
impl Config {
    /// A text in several languages, for the person who works: in his language, else in the main one, else the first there is.
    /// The code of the language its texts are shown in.
    pub fn tongue(&self) -> &str { if self.show.is_empty() { &self.lang } else { &self.show } }
    pub(crate) fn say(&self, n: N) -> String { Some(&self.show).filter(|l| !l.is_empty()).and_then(|l| word_in(n, l)).filter(|t| !t.is_empty()).unwrap_or_else(|| words(n, &self.lang)) }
    fn synonym(&self, p: N) -> String { child(p, "Synonym").map(|s| self.say(s)).unwrap_or_default() }
}
/// `ПодпискаНаСобытие`. `event`: the name of the handler in a module, in lower case. `sources`: metadata objects.
#[derive(Debug)]
pub struct Subscription { pub name: String, pub event: String, pub sources: Vec<usize>, pub handler: String }
/// `РегламентноеЗадание`
#[derive(Debug)]
pub struct Job { pub name: String, pub id: [u8; 16], pub method: String, pub active: bool, pub title: String, pub key: String, pub predefined: bool, /** How many times a failed run is tried again, and after how many seconds. */ pub count: i64, pub interval: i64, /** `None`: there is no `Ext/Schedule.xml`. */ pub schedule: Option<crate::schedule::Schedule> }
impl Config {
    pub fn find(&self, k: Kind, low: &str) -> Option<usize> { self.index.get(&(k.ru(), low.to_string())).copied() }
}

/// Standard names in Russian and in English: a dump always has the English ones, a module may have both.
const STANDARD: &[(&str, &str)] = &[
    ("ссылка", "ref"), ("код", "code"), ("наименование", "description"), ("номер", "number"), ("дата", "date"), ("проведен", "posted"), ("пометкаудаления", "deletionmark"), ("родитель", "parent"), ("владелец", "owner"),
    ("этогруппа", "isfolder"), ("номерстроки", "linenumber"), ("период", "period"), ("регистратор", "recorder"), ("активность", "active"), ("виддвижения", "recordtype"), ("имяпредопределенныхданных", "predefineddataname"),
    ("типзначения", "valuetype"), ("порядок", "order"), ("вид", "type"), ("забалансовый", "offbalance"), ("счет", "account"), ("счетдт", "accountdr"), ("счеткт", "accountcr"), ("видрасчета", "calculationtype"), ("периодрегистрации", "registrationperiod"),
    ("периоддействия", "actionperiod"), ("периоддействияначало", "begofactionperiod"), ("периоддействияконец", "endofactionperiod"), ("базовыйпериодначало", "begofbaseperiod"), ("базовыйпериодконец", "endofbaseperiod"), ("сторно", "reversingentry"), ("объектперерасчета", "recalculationobject"),
    ("бизнеспроцесс", "businessprocess"), ("выполнена", "executed"), ("точкамаршрута", "routepoint"), ("стартован", "started"), ("завершен", "completed"), ("ведущаязадача", "headtask"),
    ("этотузел", "thisnode"), ("номеротправленного", "sentno"), ("номерпринятого", "receivedno"), ("значение", "value"), ("представление", "presentation"), ("пометка", "check"), ("картинка", "picture"),
    // of an element of a filter
    ("левоезначение", "leftvalue"), ("правоезначение", "rightvalue"), ("видсравнения", "comparisontype"), ("использование", "use"), ("загрузка", "load"), ("отправитель", "sender"), ("режимотображения", "viewmode"), ("идентификаторпользовательскойнастройки", "usersettingid"),
];
pub fn std_ru(low: &str) -> Option<&'static str> {
    // English names are asked for here, and most names are Russian
    if !low.as_bytes().first()?.is_ascii() { return None }
    STANDARD.iter().find(|x| x.1 == low).map(|x| x.0) }
pub fn std_en(low: &str) -> Option<&'static str> { STANDARD.iter().find(|x| x.0 == low).map(|x| x.1) }
/// The number of a field by its name; a standard one has an English name, too.
pub fn place(f: &[Field], low: &str) -> Option<usize> { f.iter().position(|f| f.low == low).or_else(|| { let r = std_ru(low)?; f.iter().position(|f| f.low == r) }).or_else(|| if low == "type" { f.iter().position(|f| f.low == "тип") } else { None }) }

pub(crate) type N<'a, 'b> = roxmltree::Node<'a, 'b>;
pub(crate) fn child<'a, 'b>(n: N<'a, 'b>, t: &str) -> Option<N<'a, 'b>> { crate::unread::asked(n, t); n.children().find(|c| c.tag_name().name() == t) }
pub(crate) fn txt(n: N, t: &str) -> String { child(n, t).and_then(|c| c.text()).unwrap_or("").trim().to_string() }
/// A text in several languages: in the language of the configuration, else the first one there is.
pub(crate) fn words(n: N, lang: &str) -> String {
    word_in(n, lang).or_else(|| n.children().find(|x| x.tag_name().name() == "item").and_then(|x| child(x, "content")).and_then(|c| c.text().map(Into::into))).unwrap_or_default()
}
fn word_in(n: N, lang: &str) -> Option<String> { n.children().filter(|x| x.tag_name().name() == "item").find(|x| txt(*x, "lang").eq_ignore_ascii_case(lang)).map(|x| child(x, "content").and_then(|c| c.text()).unwrap_or("").into()) }
pub fn uuid(s: &str) -> Option<[u8; 16]> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    if h.len() != 32 || !h.is_ascii() { return None; }
    let mut o = [0; 16];
    for (i, b) in o.iter_mut().enumerate() { *b = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok()?; }
    Some(o)
}
fn xml_files(dir: &Path) -> Vec<PathBuf> {
    crate::unread::folder(dir);
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "xml")).collect();
    v.sort();
    v
}
pub fn std_field(name: &str, ty: Ty) -> Field { Field { title: String::new(), name: name.into(), low: name.to_lowercase(), ty, role: Role::Std, required: false, side: "", flag: String::new(), index: false, rule: None } }

pub(crate) fn read(p: &Path) -> Result<String, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(t.trim_start_matches('\u{feff}').to_string())
}
fn read_all(root: &Path, dir: &str) -> Result<Vec<(PathBuf, String)>, String> { let p = xml_files(&root.join(dir)); let t = crate::fast::together(&p, |p| read(p)); p.into_iter().zip(t).map(|(p, t)| Ok((p, t?))).collect() }
pub(crate) fn parse<'a>(p: &Path, t: &'a str) -> Result<roxmltree::Document<'a>, String> { roxmltree::Document::parse(t).map_err(|e| format!("{}: {e}", p.display())) }
fn object<'a, 'b>(d: &'a roxmltree::Document<'b>) -> Option<(N<'a, 'b>, N<'a, 'b>)> { let o = d.root_element().children().find(|c| c.is_element())?; Some((o, child(o, "Properties")?)) }
/// `Catalog.Товары` → its number.
pub(crate) fn named(cfg: &Config, path: &str) -> Option<usize> { let mut p = path.trim().split('.'); cfg.find(Kind::by_tag(p.next()?)?, &p.next()?.to_lowercase()) }
fn number_period(s: &str) -> &'static str { match s { "Year" => "год", "Quarter" => "квартал", "Month" => "месяц", "Day" => "день", _ => "" } }

/// Types of other objects that a type may name: `DefinedType.X`, `Characteristic.X`.
struct Types<'a, 'b> { cfg: &'a Config, sets: HashMap<String, N<'a, 'b>> }
impl Types<'_, '_> {
    /// `depth`: a set may name another one, but not without end.
    fn of(&self, t: N, depth: usize) -> Ty {
        let (mut ty, mut more, mut fine) = (Ty::default(), vec![], crate::typing::Fine::default());
        let said = |a: &str, b: &str| child(t, a).map(|x| txt(x, b)).unwrap_or_default();
        let q = |a: &str, b: &str| child(t, a).map(|x| txt(x, b)).and_then(|x| x.parse().ok()).unwrap_or(0);
        for x in t.children().filter(|x| x.is_element() && matches!(x.tag_name().name(), "Type" | "TypeSet")) {
            let v = x.text().unwrap_or("").trim();
            match v.rsplit(':').next().unwrap_or("") {
                "string" => { ty.str = Some(q("StringQualifiers", "Length")); fine.fixed = said("StringQualifiers", "AllowedLength") == "Fixed" }
                "decimal" => { ty.num = Some(q("NumberQualifiers", "FractionDigits")); fine.digits = q("NumberQualifiers", "Digits"); fine.positive = said("NumberQualifiers", "AllowedSign") == "Nonnegative" }
                "dateTime" => { ty.date = true; fine.part = match said("DateQualifiers", "DateFractions").as_str() { "Date" => 1, "Time" => 2, _ => 0 } }
                w @ ("Picture" | "Type") => { ty.any = true; fine.others.push(if w == "Type" { "тип" } else { "картинка" }.into()) }
                w @ ("UUID" | "ValueListType" | "TypeDescription" | "StandardPeriod" | "ValueTable" | "ValueTree") => { ty.any = true; fine.others.push(match w { "UUID" => "уникальныйидентификатор", "ValueListType" => "списокзначений", "TypeDescription" => "описаниетипов", "ValueTable" => "таблицазначений", "ValueTree" => "деревозначений", _ => "стандартныйпериод" }.into()) }
                "boolean" => ty.boolean = true,
                "ValueStorage" => (ty.any, ty.store) = (true, true),
                "AnyRef" | "AnyIBRef" => ty = ty.merge(self.all(None)),
                r => match r.split_once('.') {
                    Some((k, n)) if k.ends_with("Ref") => match Kind::by_tag(&k[..k.len() - 3]).and_then(|k| self.cfg.find(k, &n.to_lowercase())) { Some(i) => ty.refs.push(i), None => ty.any = true },
                    // objects, sets of records, managers: a source of an event, not a value of a field
                    Some((k, _)) if ["Object", "RecordSet", "RecordKey", "RecordManager", "Manager"].iter().any(|s| k.strip_suffix(s).is_some_and(|k| Kind::by_tag(k).is_some())) => { ty.any = true; fine.others.push(crate::metadata::type_name(r)) }
                    Some((k, n)) if self.sets.is_empty() => match k { "DefinedType" => self.cfg.defined.get(&n.to_lowercase()).cloned(), "Characteristic" => self.cfg.find(Kind::Chart, &n.to_lowercase()).map(|c| self.cfg.objects[c].value_type.clone()), _ => None }.map_or_else(|| ty.any = true, |t| more.push(t)),
                    Some(_) => match self.sets.get(&r.to_lowercase()).filter(|_| depth < 8) { Some(n) => ty = ty.merge(self.of(*n, depth + 1)), None => ty.any = true },
                    None => match r.strip_suffix("Ref").and_then(Kind::by_tag) { Some(k) => ty = ty.merge(self.all(Some(k))), None => ty.any = true },
                },
            }
        }
        // no type at all: any value
        if !t.children().any(|x| x.is_element()) { ty.any = true }
        // sets that were merged have brought theirs
        ty.fine = crate::typing::both(&Ty { fine: crate::typing::Exact::of(fine), ..ty.clone() }, &Ty { fine: ty.fine.clone(), ..Default::default() });
        more.into_iter().fold(ty, Ty::merge)
    }
    fn all(&self, k: Option<Kind>) -> Ty { Ty::refs((0..self.cfg.objects.len()).filter(|i| { let o = self.cfg.objects[*i].kind; o.has_ref() && k.is_none_or(|k| k == o) }).collect()) }
    fn field(&self, p: N, role: Role) -> Field {
        let name = txt(p, "Name");
        Field { title: self.cfg.synonym(p), low: name.to_lowercase(), name, ty: child(p, "Type").map(|t| self.of(t, 0)).unwrap_or_default(), role, required: txt(p, "FillChecking") == "ShowError", side: "", flag: txt(p, "AccountingFlag").rsplit('.').next().unwrap_or("").to_lowercase(), index: txt(p, "Indexing").starts_with("Index"), rule: crate::choice::Rule::read(p, self.cfg, false) }
    }
}

/// A type in a file read after the configuration: a form.
pub(crate) fn type_of(cfg: &Config, t: N) -> Ty { Types { cfg, sets: HashMap::new() }.of(t, 0) }
/// The code of the main language.
fn language(root: &Path) -> Option<String> {
    let p = root.join("Configuration.xml");
    let t = read(&p).ok()?;
    let d = parse(&p, &t).ok()?;
    let l = root.join("Languages").join(txt(object(&d)?.1, "DefaultLanguage").strip_prefix("Language.")?.to_string() + ".xml");
    let t = read(&l).ok()?;
    let d = parse(&l, &t).ok()?;
    Some(txt(object(&d)?.1, "LanguageCode"))
}

/// `DataLockControlMode` of the configuration.
fn locks_of(root: &Path) -> Option<String> { let p = root.join("Configuration.xml"); let t = read(&p).ok()?; let d = parse(&p, &t).ok()?; Some(txt(object(&d)?.1, "DataLockControlMode")) }

type Numerators = HashMap<String, (usize, bool, &'static str, bool)>;
/// An object with what its own properties say; its fields come when every object has its number.
#[allow(clippy::too_many_arguments)]
fn fresh(cfg: &Config, kind: Kind, p: &Path, pr: N, id: [u8; 16], name: String, numerators: &Numerators, locks: &str) -> MetaObj {
    let (num_len, num_type) = if kind.numbered() { ("NumberLength", "NumberType") } else { ("CodeLength", "CodeType") };
    let numerator = txt(pr, "Numerator").split_once('.').map(|n| n.1.to_string()).filter(|n| numerators.contains_key(n));
    let (code_len, code_text, number_period, unique) = match &numerator { Some(n) => numerators[n], None => (txt(pr, num_len).parse().unwrap_or(0), txt(pr, num_type) != "Number", number_period(&txt(pr, "NumberPeriodicity")), txt(pr, "CheckUnique") == "true") };
    let period = if kind == Kind::Info { match txt(pr, "InformationRegisterPeriodicity").as_str() { "" | "Nonperiodical" => "", "RecorderPosition" | "Second" => "секунда", p => number_period_or_second(p) } } else { "" };
    MetaObj {
        kind, low: name.to_lowercase(), synonym: cfg.synonym(pr), uuid: id, fields: vec![], tabs: vec![], ids: HashMap::new(), values: vec![], predefined: vec![], value_type: Ty::default(), registers: vec![],
        code_len, code_text, number_period, unique, numerator, live: kind == Kind::Document && txt(pr, "RealTimePosting") == "Allow", autonumber: txt(pr, "Autonumbering") != "false" && !matches!(kind, Kind::Exchange | Kind::Accounts),
        balance: txt(pr, "RegisterType") == "Balance",
        periodic: !period.is_empty(), period,
        subordinate: txt(pr, "WriteMode") == "RecorderSubordinate",
        documents: vec![], columns: vec![], fills: txt(pr, "SequenceFilling") != "AutoFillOff", moves: txt(pr, "MoveBoundaryOnPosting") == "Move", auto_lock: match locks { "Automatic" => true, "Managed" => false, _ => txt(pr, "DataLockControlMode") == "Automatic" },
        chart: None, subs: txt(pr, "MaxExtDimensionCount").parse().unwrap_or(0), double: txt(pr, "Correspondence") == "true", by_action: txt(pr, "DependenceOnCalculationTypes") == "OnActionPeriod", schedule: None, recalc: None, no_posting: txt(pr, "Posting") == "Deny", by_code: txt(pr, "DefaultPresentation") == "AsCode", by_text: crate::choice::by_text(pr, kind),
        schema: !txt(pr, "MainDataCompositionSchema").is_empty(),
        content: vec![], main_filter: vec![], makes: vec![], outer: None, says: Default::default(), manners: pr.parent().map(|o| crate::manners::Manners::read(o, pr)).unwrap_or_default(),
        forms: [&["DefaultObjectForm", "DefaultRecordForm", "DefaultForm"][..], &["DefaultListForm"], &["DefaultChoiceForm"], &["DefaultFolderForm"]].map(|w| w.iter().map(|w| txt(pr, w)).find(|f| !f.is_empty()).and_then(|f| f.split('.').nth(3).map(String::from)).unwrap_or_default()),
        report_forms: crate::variant::forms_of(kind, pr),
        dir: p.with_extension(""), name,
    }
}
/// An external report or processor from its dump, `file`: types of the configuration are known to it.
pub(crate) fn outer(cfg: &Config, file: &Path) -> Result<MetaObj, String> {
    let t = read(file)?;
    let d = parse(file, &t)?;
    let bad = || format!("{}: это не внешний отчет и не внешняя обработка", file.display());
    let (o, pr) = object(&d).ok_or_else(bad)?;
    let kind = match o.tag_name().name() { "ExternalReport" => Kind::Report, "ExternalDataProcessor" => Kind::Processor, _ => return Err(bad()) };
    let mut m = fresh(cfg, kind, file, pr, o.attribute("uuid").and_then(uuid).ok_or_else(bad)?, txt(pr, "Name"), &HashMap::new(), "");
    let r = build(&Types { cfg, sets: HashMap::new() }, 0, &m, &d, &HashMap::new())?;
    (m.fields, m.tabs, m.ids) = (r.fields, r.tabs, r.ids);
    Ok(m)
}
pub fn load(root: &Path) -> Result<Config, String> { load_in(root, "") }
/// The same with its texts in the language `show` where it has them.
pub fn load_in(root: &Path, show: &str) -> Result<Config, String> {
    let extended = crate::ext::applied(root).map(std::sync::Arc::new);
    let mut cfg = Config { root: root.into(), origin: extended.as_ref().map_or(root, |a| &a.origin).into(), extended, lang: language(root).unwrap_or("ru".into()), show: show.into(), report_forms: crate::variant::usual_forms(root), ..Default::default() };
    let mut texts = vec![];
    for kind in Kind::ALL { for (p, t) in read_all(root, kind.folder())? { texts.push((kind, p, t)) } }
    let registers: Vec<PathBuf> = texts.iter().filter(|x| x.0 == Kind::Calc).map(|x| x.1.with_extension("")).collect();
    for r in registers { for (p, t) in read_all(&r, Kind::Recalc.folder())? { texts.push((Kind::Recalc, p, t)) } }
    let maps: Vec<PathBuf> = texts.iter().filter(|x| x.0 == Kind::Process).map(|x| x.1.clone()).collect();
    for p in maps { let f = p.with_extension("").join("Ext/Flowchart.xml"); if f.exists() { texts.push((Kind::Points, p, read(&f)?)) } }
    let numerators: Numerators = read_all(root, "DocumentNumerators")?.iter().filter_map(|(p, t)| {
        let d = parse(p, t).ok()?;
        let (_, pr) = object(&d)?;
        Some((txt(pr, "Name"), (txt(pr, "NumberLength").parse().unwrap_or(0), txt(pr, "NumberType") != "Number", number_period(&txt(pr, "NumberPeriodicity")), txt(pr, "CheckUnique") == "true")))
    }).collect();
    let locks = locks_of(root).unwrap_or_default();
    let mut docs = vec![];
    for ((kind, p, _), d) in texts.iter().zip(crate::fast::together(&texts, |(_, p, t)| parse(p, t))) {
        let (kind, tag) = (*kind, kind.tag());
        let d = d?;
        if kind == Kind::Points {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let Some(process) = cfg.find(Kind::Process, &name.to_lowercase()) else { return Err(format!("{}: нет бизнес-процесса этой карты", p.display())) };
            let route = crate::route::Route::read(&cfg, d.root_element());
            let (i, id) = (cfg.objects.len(), crate::route::points_id(&cfg.objects[process].uuid));
            cfg.index.insert((kind.ru(), name.to_lowercase()), i);
            cfg.by_uuid.insert(id, i);
            let mut made = fresh(&cfg, kind, p, d.root_element(), id, name, &numerators, &locks);
            made.synonym = cfg.objects[process].synonym.clone();
            cfg.objects.push(made);
            cfg.routes.insert(process, route);
            docs.push(d);
            continue;
        }
        let bad = || format!("{}: нет {tag} с uuid и именем", p.display());
        let o = d.root_element().children().find(|c| c.tag_name().name() == tag).ok_or_else(bad)?;
        let id = o.attribute("uuid").and_then(uuid).ok_or_else(bad)?;
        let pr = child(o, "Properties").ok_or_else(bad)?;
        let mut name = txt(pr, "Name");
        if kind == Kind::Recalc { if let Some(r) = p.ancestors().nth(2).and_then(|r| r.file_name()) { name = format!("{}.{name}", r.to_string_lossy()) } }
        let i = cfg.objects.len();
        cfg.index.insert((kind.ru(), name.to_lowercase()), i);
        cfg.by_uuid.insert(id, i);
        let made = fresh(&cfg, kind, p, pr, id, name, &numerators, &locks);
        cfg.objects.push(made);
        docs.push(d);
    }
    for (i, d) in docs.iter().enumerate() {
        let from: Vec<usize> = object(d).and_then(|(_, pr)| child(pr, "BasedOn")).iter().flat_map(|c| c.children()).filter_map(|x| named(&cfg, x.text()?)).collect();
        for x in from { if !cfg.objects[x].makes.contains(&i) { cfg.objects[x].makes.push(i) } }
        let k = match cfg.objects[i].kind { Kind::Accounts => "ExtDimensionTypes", Kind::Ledger => "ChartOfAccounts", Kind::Calc => "ChartOfCalculationTypes", Kind::Process => "Task", _ => continue };
        cfg.objects[i].chart = object(d).and_then(|(_, pr)| named(&cfg, &txt(pr, k)));
        if cfg.objects[i].kind == Kind::Calc { if let Some((o, pr)) = object(d) {
            let word = |s: &str, n: usize| s.split('.').nth(n).unwrap_or("").to_string();
            cfg.objects[i].period = match number_period(&txt(pr, "Periodicity")) { "" => "месяц", p => p };
            cfg.objects[i].schedule = named(&cfg, &txt(pr, "Schedule")).map(|register| Schedule { register, value: word(&txt(pr, "ScheduleValue"), 3), date: word(&txt(pr, "ScheduleDate"), 3),
                links: child(o, "ChildObjects").iter().flat_map(|c| c.children()).filter_map(|c| child(c, "Properties")).filter_map(|p| { let l = word(&txt(p, "ScheduleLink"), 3); (!l.is_empty()).then(|| (l, txt(p, "Name"))) }).collect() });
        } }
    }
    // other types that fields name
    let sets = read_all(root, "DefinedTypes")?;
    let sets: Vec<_> = sets.iter().map(|(p, t)| parse(p, t)).collect::<Result<_, _>>()?;
    let common = read_all(root, "CommonAttributes")?;
    let common: Vec<_> = common.iter().map(|(p, t)| parse(p, t)).collect::<Result<_, _>>()?;
    // second pass: fields, now that every reference type has its index
    let (mut ready, mut defined) = (vec![], HashMap::new());
    let (mut subscriptions, mut session, mut options, mut jobs) = (vec![], vec![], HashMap::new(), vec![]);
    {
        let mut types = Types { cfg: &cfg, sets: HashMap::new() };
        for d in &sets { if let Some((_, pr)) = object(d) { if let Some(t) = child(pr, "Type") { types.sets.insert(format!("definedtype.{}", txt(pr, "Name").to_lowercase()), t); } } }
        for (o, d) in cfg.objects.iter().zip(&docs) { if o.kind == Kind::Chart { if let Some(t) = object(d).and_then(|(_, pr)| child(pr, "Type")) { types.sets.insert(format!("characteristic.{}", o.low), t); } } }
        for (n, t) in &types.sets { if let Some(n) = n.strip_prefix("definedtype.") { defined.insert(n.to_string(), types.of(*t, 0)); } }
        let mut recorders: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, d) in docs.iter().enumerate() {
            let Some((_, pr)) = object(d) else { continue };
            for r in child(pr, "RegisterRecords").iter().flat_map(|r| r.children()).filter_map(|x| named(&cfg, x.text()?)) { recorders.entry(r).or_default().push(i) }
        }
        for (i, d) in docs.iter().enumerate() { ready.push(build(&types, i, &cfg.objects[i], d, &recorders)?) }
        // a common attribute is a field of every object of its content
        for d in &common {
            let Some((_, pr)) = object(d) else { continue };
            let f = types.field(pr, Role::Attr);
            let auto = txt(pr, "AutoUse") == "Use";
            let said: HashMap<usize, String> = child(pr, "Content").iter().flat_map(|c| c.children()).filter_map(|x| Some((named(&cfg, &txt(x, "Metadata"))?, txt(x, "Use")))).collect();
            for (i, r) in ready.iter_mut().enumerate() {
                let k = cfg.objects[i].kind;
                let on = match said.get(&i).map(String::as_str) { Some("Use") => true, Some("DontUse") => false, _ => auto };
                if on && k != Kind::Recalc && (k.stored() || k.register()) && r.fields.iter().all(|x| x.low != f.low) { r.fields.push(f.clone()) }
            }
        }
        for (p, t) in read_all(root, "EventSubscriptions")? {
            let d = parse(&p, &t)?;
            let Some((_, pr)) = object(&d) else { continue };
            let mut s = Subscription { name: txt(pr, "Name"), event: event_name(&txt(pr, "Event")).to_string(), sources: vec![], handler: txt(pr, "Handler").trim_start_matches("CommonModule.").to_string() };
            if let Some(src) = child(pr, "Source") { sources(&cfg, src, &sets, 0, &mut s.sources) }
            subscriptions.push(s);
        }
        for (p, t) in read_all(root, "SessionParameters")? {
            let d = parse(&p, &t)?;
            if let Some((_, pr)) = object(&d) { let f = types.field(pr, Role::Attr); session.push((f.name, f.low, f.ty)) }
        }
        for (p, t) in read_all(root, "FunctionalOptions")? {
            let d = parse(&p, &t)?;
            if let Some((_, pr)) = object(&d) { options.insert(txt(pr, "Name").to_lowercase(), named(&cfg, &txt(pr, "Location")).filter(|i| cfg.objects[*i].kind == Kind::Constant)); }
        }
        for (p, t) in read_all(root, "ScheduledJobs")? {
            let d = parse(&p, &t)?;
            let Some((o, pr)) = object(&d) else { continue };
            let f = p.with_extension("").join("Ext/Schedule.xml");
            let schedule = if f.exists() { Some(crate::schedule::Schedule::read(&read(&f)?).map_err(|x| format!("{}: {x}", f.display()))?) } else { None };
            jobs.push(Job { name: txt(pr, "Name"), id: o.attribute("uuid").and_then(uuid).ok_or_else(|| format!("{}: нет uuid", p.display()))?, method: txt(pr, "MethodName").trim_start_matches("CommonModule.").into(), active: txt(pr, "Use") == "true", title: txt(pr, "Description"), key: txt(pr, "Key"), predefined: txt(pr, "Predefined") != "false", count: txt(pr, "RestartCountOnFailure").parse().unwrap_or(0), interval: txt(pr, "RestartIntervalOnFailure").parse().unwrap_or(0), schedule })
        }
    }
    (cfg.defined, cfg.subscriptions, cfg.session, cfg.options, cfg.jobs) = (defined, subscriptions, session, options, jobs);
    for (o, r) in cfg.objects.iter_mut().zip(ready) { (o.fields, o.tabs, o.ids, o.values, o.predefined, o.value_type, o.registers, o.documents, o.columns, o.content, o.main_filter) = (r.fields, r.tabs, r.ids, r.values, r.predefined, r.value_type, r.registers, r.documents, r.columns, r.content, r.main_filter) }
    // a recalculation: the recorder and the type of a record of its register, then its dimensions
    for (i, d) in docs.iter().enumerate() {
        if cfg.objects[i].kind != Kind::Recalc { continue; }
        let (Some((o, _)), Some(register)) = (object(d), cfg.objects[i].low.split_once('.').and_then(|n| cfg.find(Kind::Calc, n.0))) else { continue };
        let r = &cfg.objects[register];
        let like = |n: &str| r.field(n).map(|k| r.fields[k].ty.clone()).unwrap_or_default();
        let mut f = vec![std_field("ОбъектПерерасчета", like("регистратор")), std_field("ВидРасчета", like("видрасчета"))];
        let mut dims = vec![];
        for p in child(o, "ChildObjects").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Dimension").filter_map(|c| child(c, "Properties")) {
            let own = txt(p, "RegisterDimension").rsplit('.').next().unwrap_or("").to_lowercase();
            let own = r.field(&own).map(|k| r.fields[k].name.clone()).ok_or_else(|| format!("Перерасчёт «{}»: у измерения «{}» не задано измерение регистра", cfg.objects[i].name, txt(p, "Name")))?;
            f.push(Field { title: cfg.synonym(p), role: Role::Dim, ..std_field(&txt(p, "Name"), like(&own.to_lowercase())) });
            dims.push((own, child(p, "LeadingRegisterData").iter().flat_map(|c| c.children()).filter_map(|x| { let t = x.text()?.trim(); let k = named(&cfg, t)?; let l = &cfg.objects[k]; Some((k, l.fields[l.field(&t.split('.').nth(3)?.to_lowercase())?].name.clone())) }).collect()));
        }
        (cfg.objects[i].fields, cfg.objects[i].recalc) = (f, Some(Recalc { register, dims }));
    }
    for i in 0..cfg.objects.len() {
        // a journal has the fields its documents share and its columns
        let j = &cfg.objects[i];
        if j.kind != Kind::Journal { continue; }
        let of = |src: &[(usize, String)]| src.iter().filter_map(|(d, n)| { let d = &cfg.objects[*d]; d.field(&n.to_lowercase()).map(|k| d.fields[k].ty.clone()) }).fold(Ty::default(), Ty::merge);
        let mut f: Vec<Field> = ["Ссылка", "Дата", "Номер", "ПометкаУдаления", "Проведен"].iter().map(|n| std_field(n, of(&j.documents.iter().map(|d| (*d, n.to_string())).collect::<Vec<_>>()))).collect();
        f.extend(j.columns.iter().map(|(n, src)| Field { role: Role::Attr, ..std_field(n, of(src)) }));
        // `Тип`: what kind of a document stands in the row
        if !f.iter().any(|f| f.low == "тип") { f.push(std_field("Тип", Ty { any: true, ..Ty::default() })) }
        cfg.objects[i].fields = f;
    }
    for (p, t) in read_all(root, "CommonModules")? {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        cfg.modules.push((name, p.with_extension("").join("Ext/Module.bsl"), t.contains("<Global>true</Global>")));
    }
    cfg.actions = docs.iter().enumerate().filter_map(|(i, d)| Some(crate::commands::of_object(&cfg, i, object(d)?.0))).flatten().collect();
    crate::commands::load(&mut cfg)?;
    cfg.subsystems = crate::sections::load(&cfg)?;
    Ok(cfg)
}
fn number_period_or_second(p: &str) -> &'static str { match number_period(p) { "" => "секунда", p => p } }
/// The handler of an event in a module.
fn event_name(e: &str) -> &str {
    match e {
        "BeforeWrite" => "передзаписью", "OnWrite" => "призаписи", "BeforeDelete" => "передудалением", "Posting" => "обработкапроведения", "UndoPosting" => "обработкаудаленияпроведения",
        "OnCopy" => "прикопировании", "Filling" => "обработказаполнения", "FillCheckProcessing" => "обработкапроверкизаполнения", "OnSetNewCode" => "приустановкеновогокода", "OnSetNewNumber" => "приустановкеновогономера", e => e,
    }
}
/// The English name of the handler of an object's event.
pub(crate) fn event_en(e: &str) -> &'static str {
    match e {
        "передзаписью" => "beforewrite", "призаписи" => "onwrite", "передудалением" => "beforedelete", "обработкапроведения" => "posting", "обработкаудаленияпроведения" => "undoposting",
        "прикопировании" => "oncopy", "обработказаполнения" => "filling", "обработкапроверкизаполнения" => "fillcheckprocessing", "приустановкеновогокода" => "onsetnewcode", "приустановкеновогономера" => "onsetnewnumber",
        "передвыполнением" => "beforeexecute", "привыполнении" => "onexecute", "прикомпоновкерезультата" => "oncomposeresult", _ => "",
    }
}
/// `cfg:CatalogObject.Товары`, `cfg:DocumentObject`, `cfg:DefinedType.X` of an event's source.
fn sources(cfg: &Config, src: N, sets: &[roxmltree::Document], depth: usize, out: &mut Vec<usize>) {
    for x in src.children().filter(|x| x.is_element()).filter_map(|x| x.text()) {
        let v = x.trim().rsplit(':').next().unwrap_or("");
        let (k, n) = v.split_once('.').map_or((v, None), |x| (x.0, Some(x.1)));
        if k == "DefinedType" {
            let d = sets.iter().filter_map(object).find(|(_, pr)| Some(txt(*pr, "Name").as_str()) == n).and_then(|(_, pr)| child(pr, "Type"));
            if let Some(d) = d.filter(|_| depth < 8) { sources(cfg, d, sets, depth + 1, out) }
            continue;
        }
        let Some(k) = ["Object", "RecordSet", "ValueManager"].iter().find_map(|s| k.strip_suffix(s)).and_then(Kind::by_tag) else { continue };
        match n { Some(n) => out.extend(cfg.find(k, &n.to_lowercase())), None => out.extend((0..cfg.objects.len()).filter(|i| cfg.objects[*i].kind == k)) }
    }
}
#[derive(Default)]
struct Built { fields: Vec<Field>, tabs: Vec<Tab>, ids: HashMap<String, [u8; 16]>, values: Vec<(String, String, [u8; 16])>, predefined: Vec<Predefined>, value_type: Ty, registers: Vec<usize>, documents: Vec<usize>, columns: Vec<(String, Vec<(usize, String)>)>, content: Vec<(usize, bool)>, main_filter: Vec<String> }
fn build(types: &Types, i: usize, m: &MetaObj, d: &roxmltree::Document, recorders: &HashMap<usize, Vec<usize>>) -> Result<Built, String> {
    let cfg = types.cfg;
    let mut b = Built::default();
    if m.kind == Kind::Points {
        b.fields.push(std_field("Ссылка", Ty::refs(vec![i])));
        if let Some(r) = cfg.find(Kind::Process, &m.low).and_then(|p| cfg.routes.get(&p)) { b.values = r.points.iter().map(|p| (p.name.clone(), p.title.clone(), p.id)).collect() }
        return Ok(b)
    }
    let Some((o, pr)) = object(d) else { return Ok(b) };
    let me = || Ty::refs(vec![i]);
    let f = &mut b.fields;
    let recorder = || { let r = Ty::refs(recorders.get(&i).cloned().unwrap_or_default()); [std_field("Регистратор", r), std_field("НомерСтроки", Ty::num(0)), std_field("Активность", Ty::boolean())] };
    if m.kind.has_ref() { f.push(std_field("Ссылка", me())) }
    if m.kind.stored() { f.push(std_field("ПометкаУдаления", Ty::boolean())) }
    let code = if m.code_text { Ty::text(m.code_len as u32) } else { Ty::num(0) };
    match m.kind {
        Kind::Catalog | Kind::Chart | Kind::Exchange => {
            if m.code_len > 0 { f.push(std_field("Код", code)) }
            f.push(std_field("Наименование", Ty::text(txt(pr, "DescriptionLength").parse().unwrap_or(150))));
            if m.kind == Kind::Exchange { f.extend([std_field("НомерОтправленного", Ty::num(0)), std_field("НомерПринятого", Ty::num(0)), std_field("ЭтотУзел", Ty::boolean())]) } else {
                if txt(pr, "Hierarchical") == "true" {
                    f.push(std_field("Родитель", me()));
                    if txt(pr, "HierarchyType") != "HierarchyOfItems" { f.push(std_field("ЭтоГруппа", Ty::boolean())) }
                }
                let own: Vec<usize> = child(pr, "Owners").iter().flat_map(|r| r.children()).filter_map(|x| named(cfg, x.text()?)).collect();
                if !own.is_empty() { f.push(std_field("Владелец", Ty::refs(own))) }
                f.push(std_field("ИмяПредопределенныхДанных", Ty::text(0)));
            }
            if m.kind == Kind::Chart {
                b.value_type = child(pr, "Type").map(|t| types.of(t, 0)).unwrap_or_default();
                f.push(std_field("ТипЗначения", Ty { any: true, ..Default::default() }));
            }
        }
        Kind::Document | Kind::Process | Kind::Task => {
            f.push(std_field("Дата", Ty::date()));
            f.push(std_field("Номер", code));
            let all = |k: Kind| Ty::refs((0..cfg.objects.len()).filter(|i| cfg.objects[*i].kind == k).collect());
            match m.kind {
                Kind::Document => f.push(std_field("Проведен", Ty::boolean())),
                Kind::Process => f.extend([std_field("ВедущаяЗадача", all(Kind::Task)), std_field("Стартован", Ty::boolean()), std_field("Завершен", Ty::boolean())]),
                _ => f.extend([std_field("Наименование", Ty::text(txt(pr, "DescriptionLength").parse().unwrap_or(150))), std_field("БизнесПроцесс", all(Kind::Process)), std_field("ТочкаМаршрута", { let t = all(Kind::Points); if t.refs.is_empty() { Ty::text(0) } else { t } }), std_field("Выполнена", Ty::boolean())]),
            }
        }
        Kind::Accum => {
            f.push(std_field("Период", Ty::date()));
            f.extend(recorder());
            // 0 = Приход, 1 = Расход, as a number in the table
            if m.balance { f.push(std_field("ВидДвижения", Ty::sys("ВидДвиженияНакопления"))) }
        }
        Kind::Info => {
            if m.periodic { f.push(std_field("Период", Ty::date())) }
            if m.subordinate { f.extend(recorder()) }
            // the names `MainFilter` and `MainFilterOnPeriod` are written from memory of a dump, not checked against one
            if m.periodic && !m.subordinate && txt(pr, "MainFilterOnPeriod") == "true" { b.main_filter.push("период".into()) }
        }
        Kind::Constant => { let mut v = types.field(pr, Role::Res); (v.name, v.low) = ("Значение".into(), "значение".into()); f.push(v) }
        Kind::Accounts => {
            f.extend([std_field("Код", Ty::text(m.code_len as u32)), std_field("Наименование", Ty::text(txt(pr, "DescriptionLength").parse().unwrap_or(150))), std_field("Родитель", me()), std_field("Порядок", Ty::text(0)),
                std_field("Вид", Ty::sys("ВидСчета")), std_field("Забалансовый", Ty::boolean()), std_field("ИмяПредопределенныхДанных", Ty::text(0))]);
            if let Some(c) = m.chart { b.tabs.push(Tab { title: String::new(), name: "ВидыСубконто".into(), low: "видысубконто".into(), required: false, fields: vec![std_field("НомерСтроки", Ty::num(0)), std_field("ВидСубконто", Ty::refs(vec![c])), std_field("Предопределенное", Ty::boolean()), std_field("ТолькоОбороты", Ty::boolean())] }) }
        }
        Kind::Ledger => {
            f.push(std_field("Период", Ty::date()));
            f.extend(recorder());
            let account = Ty::refs(m.chart.into_iter().collect());
            if m.double { f.extend(SIDES.map(|s| Field { side: s, ..std_field(&format!("Счет{s}"), account.clone()) })) } else { f.extend([std_field("ВидДвижения", Ty::sys("ВидДвиженияБухгалтерии")), std_field("Счет", account)]) }
        }
        Kind::CalcTypes => {
            f.extend([std_field("Код", code), std_field("Наименование", Ty::text(txt(pr, "DescriptionLength").parse().unwrap_or(150))), std_field("ПериодДействияБазовый", Ty::boolean()), std_field("ИмяПредопределенныхДанных", Ty::text(0))]);
            let mut other: Vec<usize> = child(pr, "BaseCalculationTypes").iter().flat_map(|r| r.children()).filter_map(|x| named(cfg, x.text()?)).collect();
            if !other.contains(&i) { other.push(i) }
            for (n, _) in CALC_TABS { b.tabs.push(Tab { title: String::new(), name: n.into(), low: n.to_lowercase(), required: false, fields: vec![std_field("НомерСтроки", Ty::num(0)), std_field("ВидРасчета", Ty::refs(if n.starts_with("Выт") { vec![i] } else { other.clone() })), std_field("Предопределенный", Ty::boolean())] }) }
        }
        Kind::Calc => {
            f.push(std_field("ПериодРегистрации", Ty::date()));
            f.extend(recorder());
            f.push(std_field("ВидРасчета", Ty::refs(m.chart.into_iter().collect())));
            if txt(pr, "ActionPeriod") == "true" { f.extend(["ПериодДействия", "ПериодДействияНачало", "ПериодДействияКонец"].map(|n| std_field(n, Ty::date()))) }
            if txt(pr, "BasePeriod") == "true" { f.extend(["БазовыйПериодНачало", "БазовыйПериодКонец"].map(|n| std_field(n, Ty::date()))) }
            f.push(std_field("Сторно", Ty::boolean()));
        }
        Kind::Sequence => {
            b.documents = child(pr, "Documents").iter().flat_map(|r| r.children()).filter_map(|x| named(cfg, x.text()?)).collect();
            f.extend([std_field("Период", Ty::date()), std_field("Регистратор", Ty::refs(b.documents.clone()))]);
        }
        Kind::Enum | Kind::Report | Kind::Processor | Kind::Recalc | Kind::Points => {}
        Kind::Journal => b.documents = child(pr, "RegisteredDocuments").iter().flat_map(|r| r.children()).filter_map(|x| named(cfg, x.text()?)).collect(),
    }
    b.registers = child(pr, "RegisterRecords").iter().flat_map(|r| r.children()).filter_map(|x| named(cfg, x.text()?)).collect();
    // the content of an exchange plan stands in a file of its own, `Ext/Content.xml`, or in the properties:
    // `<Item><Metadata>Catalog.X</Metadata><AutoRecord>Allow</AutoRecord></Item>…` (from memory of a dump)
    if m.kind == Kind::Exchange {
        let of = |c: roxmltree::Node| c.children().filter(|c| c.is_element()).filter_map(|c| Some((named(cfg, &txt(c, "Metadata"))?, txt(c, "AutoRecord") != "Deny"))).collect();
        match std::fs::read_to_string(cfg.root.join("ExchangePlans").join(&m.name).join("Ext/Content.xml")) {
            Ok(t) => b.content = of(roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).map_err(|x| format!("{}: Content.xml: {x}", m.name))?.root_element()),
            Err(_) => if let Some(c) = child(pr, "Content") { b.content = of(c) }
        }
    }
    for c in child(o, "ChildObjects").iter().flat_map(|c| c.children()) {
        let Some(p) = child(c, "Properties") else { continue };
        let role = match c.tag_name().name() { "Dimension" => Role::Dim, "Resource" => Role::Res, "Attribute" | "AddressingAttribute" | "AccountingFlag" | "ExtDimensionAccountingFlag" => Role::Attr, "TabularSection" | "EnumValue" | "Column" => Role::Std, _ => continue };
        let name = txt(p, "Name");
        if m.kind == Kind::Info && !m.subordinate && role == Role::Dim && txt(p, "MainFilter") == "true" { b.main_filter.push(name.to_lowercase()) }
        if m.kind == Kind::Sequence { b.columns.push((name.clone(), child(p, "DocumentMap").iter().flat_map(|r| r.children()).filter_map(|x| { let t = x.text()?.trim(); matches!(t.split('.').nth(2)?, "Attribute" | "StandardAttribute").then_some((named(cfg, t)?, t.split('.').nth(3)?.to_string())) }).collect())) }
        let id = |c: N| c.attribute("uuid").and_then(uuid);
        if let (Some(u), false) = (id(c), role == Role::Std && c.tag_name().name() != "TabularSection") {
            let low = name.to_lowercase();
            if role == Role::Std {
                for a in child(c, "ChildObjects").iter().flat_map(|c| c.children()) { if let (Some(u), Some(p)) = (id(a), child(a, "Properties")) { b.ids.insert(format!("{low}.{}", txt(p, "Name").to_lowercase()), u); } }
                b.ids.insert(format!("{low}."), u);
            } else { b.ids.insert(low, u); }
        }
        match c.tag_name().name() {
            "EnumValue" => b.values.push((name, cfg.synonym(p), c.attribute("uuid").and_then(uuid).unwrap_or_default())),
            "Column" => b.columns.push((name, child(p, "References").iter().flat_map(|r| r.children()).filter_map(|x| { let t = x.text()?.trim(); Some((named(cfg, t)?, t.split('.').nth(3)?.to_string())) }).collect())),
            "TabularSection" => {
                let mut tf = vec![std_field("НомерСтроки", Ty::num(0))];
                tf.extend(child(c, "ChildObjects").iter().flat_map(|c| c.children()).filter_map(|a| Some(types.field(child(a, "Properties")?, Role::Attr))));
                b.tabs.push(Tab { title: cfg.synonym(p), low: name.to_lowercase(), name, fields: tf, required: txt(p, "FillChecking") == "ShowError" });
            }
            "ExtDimensionAccountingFlag" => if let Some(t) = b.tabs.first_mut() { t.fields.push(types.field(p, role)) },
            "Dimension" | "Resource" if m.double && txt(p, "Balance") != "true" => b.fields.extend(SIDES.map(|s| { let f = types.field(p, role); Field { name: format!("{}{s}", f.name), low: format!("{}{}", f.low, s.to_lowercase()), side: s, ..f } })),
            _ => b.fields.push(types.field(p, role)),
        }
    }
    if let (Kind::Ledger, Some((n, c))) = (m.kind, m.chart.and_then(|a| Some((cfg.objects[a].subs, cfg.objects[a].chart?)))) {
        let ty = types.sets.get(&format!("characteristic.{}", cfg.objects[c].low)).map(|t| types.of(*t, 0)).unwrap_or_default();
        for s in if m.double { &SIDES[..] } else { &[""] } {
            for i in 1..=n { for (w, t) in [("ВидСубконто", Ty::refs(vec![c])), ("Субконто", ty.clone())] { b.fields.push(Field { side: s, role: Role::Sub, ..std_field(&format!("{w}{s}{i}"), t) }) } }
        }
    }
    // what the file says of the fields that the platform makes itself; a number that is given by itself is not asked for
    if m.kind.stored() { for x in child(pr, "StandardAttributes").iter().flat_map(|c| c.children()).filter(|x| txt(*x, "FillChecking") == "ShowError") {
        let ru = match x.attribute("name") { Some("Description") => "наименование", Some("Owner") => "владелец", Some("Parent") => "родитель", Some("Date") => "дата", Some("ValueType") => "типзначения", Some("Code") if txt(pr, "Autonumbering") != "true" => "код", Some("Number") if txt(pr, "Autonumbering") != "true" => "номер", _ => continue };
        if let Some(f) = b.fields.iter_mut().find(|f| f.low == ru) { f.required = true }
    } }
    let p = m.dir.join("Ext/Predefined.xml");
    if p.exists() && matches!(m.kind, Kind::Catalog | Kind::Chart | Kind::Accounts | Kind::CalcTypes) {
        let t = read(&p)?;
        predefined(types, parse(&p, &t)?.root_element(), None, &mut b);
    }
    Ok(b)
}
pub const SIDES: [&str; 2] = ["Дт", "Кт"];
/// The last word of `ChartOfAccounts.X.AccountingFlag.Y` in lower case, for each flag that is on.
fn flags(n: Option<N>) -> Vec<String> { n.iter().flat_map(|n| n.children()).filter(|x| x.text().is_some_and(|t| t.trim() == "true")).filter_map(|x| Some(x.attribute("ref")?.rsplit('.').next()?.to_lowercase())).collect() }
fn account(x: N) -> Account {
    Account {
        kind: match txt(x, "AccountType").as_str() { "Passive" => 1, "ActivePassive" => 2, _ => 0 }, off: txt(x, "OffBalance") == "true", order: txt(x, "Order"), flags: flags(child(x, "AccountingFlags")),
        subs: child(x, "ExtDimensionTypes").iter().flat_map(|c| c.children()).filter_map(|c| Some((c.attribute("name")?.rsplit('.').next()?.to_lowercase(), txt(c, "Turnover") == "true", flags(child(c, "AccountingFlags"))))).collect(),
    }
}
fn predefined(types: &Types, n: N, parent: Option<usize>, b: &mut Built) {
    for x in n.children().filter(|x| x.tag_name().name() == "Item") {
        let k = b.values.len();
        b.values.push((txt(x, "Name"), txt(x, "Description"), x.attribute("id").and_then(uuid).unwrap_or_default()));
        b.predefined.push(Predefined { code: txt(x, "Code"), title: txt(x, "Description"), folder: txt(x, "IsFolder") == "true", parent, ty: child(x, "Type").map(|t| types.of(t, 0)), account: child(x, "AccountType").map(|_| account(x)),
            calc: child(x, "ActionPeriodIsBase").map(|a| (a.text().is_some_and(|t| t.trim() == "true"), CALC_TABS.map(|(_, tag)| child(x, tag).iter().flat_map(|c| c.children()).filter_map(|c| c.text()?.trim().split_once('.').map(|n| n.1.to_lowercase())).filter(|n| !n.is_empty()).collect()))) });
        if let Some(c) = child(x, "ChildItems") { predefined(types, c, Some(k), b) }
    }
}
