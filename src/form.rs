//! Managed forms: what `Form.xml` describes, and a form that is open. A window draws `Item`s and calls the methods here; nothing below knows a toolkit.
use crate::text::Text;
use crate::db;
use crate::interp::{struct_put, truth, Exc, Interp, Res};
use crate::meta::{child, place, std_en, std_ru, txt, Config, Field, Kind, Role, Ty, N};
use crate::objects::*;
use crate::parser::Module;
use crate::list_text::Asked;
use crate::query::Window;
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How many rows a dynamic list reads.
pub(crate) const PAGE: usize = 200;
/// How many rows are chosen at once.
pub const MANY: usize = 20_000;
/// A list no longer than this is read whole when its pages come slowly.
const SLOW: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { Form, Group, Pages, Page, Columns, Bar, Popup, Buttons, Table, Button, Input, Label, Check, Radio, Text, Picture, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TitleAt { Auto, None, Left, Right, Top, Bottom }
/// An element of a form. `path`: `объект.товары.цена`. `kids`: numbers of elements inside.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String, pub low: String, pub what: What, pub tag: String, pub title: String, pub tip: String,
    pub path: String, pub command: String, pub parent: usize, pub kids: Vec<usize>, pub events: Vec<(String, String)>,
    pub down: bool, pub visible: bool, pub enabled: bool, pub read_only: bool, pub show_title: bool, pub title_at: TitleAt, pub main: bool,
    pub width: f32, pub height: f32, pub stretch: Option<bool>, pub multiline: bool, pub password: bool, pub link: bool,
    pub choices: Vec<(Value, String)>, pub format: String,
    /// What the form says about choosing and limits, instead of what the attribute says.
    pub rule: Option<std::sync::Arc<crate::choice::Rule>>,
    /// Tables and forms: the bar of commands, and whether the standard ones are on it.
    pub bar: Option<usize>, pub autofill: bool,
    /// Tables: the row a person stands on; `Pages`: the page.
    pub row: Option<usize>, pub gone: bool,
    /// Tables: the rows that are chosen when they are more than one.
    pub picks: Vec<usize>,
    /// Tables with a tree: branches that are not as they were at first, by the marks of their rows.
    pub turned: HashSet<usize>,
    /// `ContextMenu`: what the right button shows. `keys`: `Shortcut`. `bans`: standard commands that are not here, in lower case.
    pub menu: Option<usize>, /** `ExtendedTooltip` */ pub hint: Option<usize>, pub keys: String, pub bans: Vec<String>,
    /// Properties that a module sets and that are not drawn: colours, fonts.
    pub look: Vec<(String, Value)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Holds { Value, Object(usize), Record(usize), Set(usize), Constants, List, Table, /** `ДеревоЗначений` */ Tree, Choice, /** `ТабличныйДокумент`, `ТекстовыйДокумент` */ Sheet, Text, Unknown }
#[derive(Clone, Debug)]
pub struct Attr { pub name: String, pub low: String, pub title: String, pub ty: Ty, pub holds: Holds, pub main: bool, pub cols: Vec<Field>, /** Columns that only the form has in tables inside: the path of the table, the column. */ pub sub: Vec<(String, Field)>, pub list: Option<ListDef>, /** `FillCheck` */ pub required: bool, /** What it is when this version does not know it. */ pub tag: String }
#[derive(Clone, Debug, Default)]
pub struct ListDef { pub table: Option<usize>, pub text: String, /** `НастройкиКомпоновкиДанных` */ pub settings: Option<Value> }
#[derive(Clone, Debug)]
pub struct Command { pub name: String, pub low: String, pub title: String, pub tip: String, pub action: String, /** `Shortcut`: `Ctrl+Shift+F7` */ pub keys: String, /** What a module has said of its picture and look. */ pub look: Vec<(String, Value)> }
/// A form as the configuration keeps it.
#[derive(Clone, Debug)]
pub struct Def { /** Reports: `ReportResult`, the attribute that shows the report; `ReportFormType`. */ pub result: String, pub kind: String, /** The synonym of the form. */ pub title: String, /** See `aspects.rs`. */ pub more: Vec<(String, Value)>, pub name: String, pub meta: Option<usize>, pub items: Vec<Item>, pub attrs: Vec<Attr>, pub commands: Vec<Command>, pub params: Vec<(String, Ty)>, pub module: Option<Rc<Module>>, /** Attributes the form keeps by itself between visits, in lower case. */ pub saved: Vec<String>, /** Commands of the configuration the form does not show. */ pub hidden: HashSet<String> }
/// A form that was created. The first of `items` is the form itself.
pub struct Form {
    pub def: Rc<Def>, pub items: RefCell<Vec<Item>>, pub attrs: RefCell<Vec<Attr>>, pub values: RefCell<Vec<Value>>, pub commands: RefCell<Vec<Command>>,
    pub params: Rc<Obj>, pub vars: RefCell<HashMap<Text, Value>>, pub dirty: Cell<bool>, pub open: Cell<bool>, pub current: Cell<Option<usize>>,
    pub id: String, pub owner: RefCell<Value>, pub notify: RefCell<Value>, pub choosing: Cell<bool>,
    /// `ПодключитьОбработчикОжидания`
    pub waits: RefCell<Vec<Wait>>,
    /// `ПередЗакрытием` runs now.
    pub closing: Cell<bool>, pub answer: RefCell<Option<Value>>,
    /// What the window does not show, see `aspects.rs`.
    pub more: RefCell<Vec<(String, Value)>>,
}
const TYPED: &str = "текстредактирования";
/// A procedure that runs when nobody touches the form: once, or again and again.
pub struct Wait { pub method: String, pub every: Duration, pub once: bool, pub next: Instant }
/// `ДинамическийСписок`.
pub struct List { pub table: Cell<Option<usize>>, pub text: RefCell<String>, pub params: Value, /** `КомпоновщикНастроек`: the filter, the order, the appearance; those of `ФиксированныеНастройки` work, too. */ pub composer: Value, pub rows: RefCell<Rc<Rows>>, /** The query the rows came from. */ pub asked: RefCell<(String, Vec<Named>)>, pub stale: Cell<bool>, /** The usual order does not suit the query. */ pub unordered: Cell<u8>, /** How many rows there are; `rows` are the first of them. */ pub count: Cell<usize>, /** Other pages that were seen. */ /** `УсловноеОформление`, `Порядок` */ pub parts: RefCell<Vec<(String, Value)>>, pub more: RefCell<HashMap<usize, Rc<Rows>>>, pub slow: Cell<bool>, /** What the person looks for. */ pub find: RefCell<String>, /** What the person has chosen above the rows, and how many times they were read. */ pub bar: RefCell<crate::feed::Bar>, pub turn: Cell<u64>, /** Texts of the references that were shown. */ pub texts: RefCell<crate::called::Texts>, /** What the module has said of the rows. */ pub given: crate::list_rows::Given, /** «Настроить список…». */ pub set: crate::feed::Set }
pub(crate) fn made_list(l: ListDef, composer: Value) -> Value { Value::obj(Obj::List(Box::new(List { table: Cell::new(l.table), text: RefCell::new(l.text), params: crate::dcs::Part::new("ЗначенияПараметровДанныхКомпоновкиДанных"), parts: Default::default(), composer, rows: Default::default(), asked: Default::default(), unordered: Cell::new(0), stale: Cell::new(true), count: Cell::new(0), more: Default::default(), slow: Cell::new(false), find: Default::default(), bar: Default::default(), turn: Cell::new(0), texts: Default::default(), given: Default::default(), set: Default::default() }))) }
pub(crate) fn made_form(def: &Rc<Def>, values: Vec<Value>, params: Rc<Obj>, choosing: bool) -> Rc<Obj> { Rc::new(Obj::Form(Box::new(Form { more: Default::default(), closing: Cell::new(false), answer: Default::default(), items: RefCell::new(def.items.clone()), attrs: RefCell::new(def.attrs.clone()), commands: RefCell::new(def.commands.clone()), values: RefCell::new(values), params, vars: Default::default(), dirty: Cell::new(false), open: Cell::new(false), current: Cell::new(None), id: crate::value::uuid(&db::new_id()).text(), owner: RefCell::new(Value::Undefined), notify: RefCell::new(Value::Undefined), choosing: Cell::new(choosing), waits: Default::default(), def: def.clone() }))) }
/// What a module asks the window for.
pub enum Ask {
    Open(Rc<Obj>), Close(Rc<Obj>),
    /// An object or a list that has no form of its own.
    Object(usize, Option<[u8; 16]>), Section(usize),
    /// A new object without a form of its own, filled as the parameters say: `Основание`, `ЗначениеКопирования`, `ЗначенияЗаполнения`, `ЭтоГруппа`.
    New(usize, Value),
    Question { text: String, title: String, buttons: Vec<(Value, String)>, notify: Value },
    Warning { text: String, title: String, notify: Value },
    /// `ПоказатьВводЗначения` and the like: the answer is the value, `Неопределено` when the person has changed his mind.
    Input(crate::input::Input, Value),
    Link(String),
    /// `ИсторияРаботыПользователя.Добавить`: the thing goes to what was opened of late.
    Seen(String),
    /// The dialog of files; the answer is an array of paths, `Неопределено` when nothing is chosen.
    Files(crate::later::Files, Value),
    /// Something has ended that a handler waits for: `Interp::ended` runs it. The module that began it goes on first.
    Done(crate::later::Done),
    /// `Показать`, `Напечатать` of a spreadsheet document.
    Sheet { sheet: Rc<Obj>, title: String, print: bool },
    /// The same of `ДокументPDF`; `file`: the name to save it by.
    Paper { paper: std::sync::Arc<crate::pdf_doc::Paper>, title: String, file: String, print: bool },
    /// Pages are still on their way to a printer: its name or what went wrong comes later.
    Printing(std::sync::mpsc::Receiver<Result<String, String>>),
}
pub fn form(o: &Rc<Obj>) -> &Form { match &**o { Obj::Form(f) => f, _ => unreachable!("a form") } }

// ---- reading

fn yes(n: N, t: &str, d: bool) -> bool { child(n, t).map_or(d, |c| match c.text().map(str::trim) { Some("true") => true, Some("false") => false, _ => txt(c, "Common") != "false" }) }
fn text_of(n: N, t: &str, cfg: &Config) -> String { child(n, t).map(|c| cfg.say(c)).unwrap_or_default() }
fn events(n: N) -> Vec<(String, String)> { child(n, "Events").iter().flat_map(|e| e.children()).filter(|e| e.is_element()).filter_map(|e| Some((e.attribute("name")?.to_lowercase(), e.text()?.trim().to_lowercase()))).collect() }
fn what(tag: &str) -> Option<What> {
    Some(match tag {
        "UsualGroup" => What::Group, "Pages" => What::Pages, "Page" => What::Page, "ColumnGroup" => What::Columns, "CommandBar" | "AutoCommandBar" => What::Bar, "Popup" => What::Popup, "ButtonGroup" => What::Buttons, "Table" => What::Table, "Button" => What::Button,
        "InputField" => What::Input, "LabelField" => What::Label, "CheckBoxField" => What::Check, "RadioButtonField" => What::Radio, "LabelDecoration" => What::Text, "PictureDecoration" => What::Picture,
        "ContextMenu" | "ExtendedTooltip" => return None,
        _ => What::Other,
    })
}
impl Item {
    pub fn new(name: &str, what: What, parent: usize) -> Item {
        Item { name: name.into(), low: name.to_lowercase(), what, tag: String::new(), title: String::new(), tip: String::new(), path: String::new(), command: String::new(), parent, kids: vec![], events: vec![], down: matches!(what, What::Form | What::Page), visible: true, enabled: true, read_only: false, show_title: true, title_at: TitleAt::Auto, main: false, width: 0.0, height: 0.0, stretch: None, multiline: false, password: false, link: false, choices: vec![], format: String::new(), bar: None, autofill: true, row: None, gone: false, picks: vec![], turned: HashSet::new(), menu: None, hint: None, keys: String::new(), bans: vec![], look: vec![], rule: None }
    }
    pub fn event(&self, low: &str) -> Option<&str> { self.events.iter().find(|e| e.0 == low).map(|e| e.1.as_str()) }
    fn rule_mut(&mut self) -> &mut crate::choice::Rule { std::sync::Arc::make_mut(self.rule.get_or_insert_with(Default::default)) }
    pub fn field(&self) -> bool { matches!(self.what, What::Input | What::Label | What::Check | What::Radio | What::Other) }
}
/// Commands that go with `ИзменятьСоставСтрок` and `ИзменятьПорядокСтрок`.
const ROW_SET: [&str; 3] = ["add", "copy", "delete"];
const ROW_ORDER: [&str; 4] = ["moveup", "movedown", "sortlistasc", "sortlistdesc"];
fn read_item(cfg: &Config, n: N, w: What, parent: usize, out: &mut Vec<Item>) -> usize {
    let l = cfg;
    let me = out.len();
    let mut i = Item::new(n.attribute("name").unwrap_or(""), w, parent);
    i.tag = n.tag_name().name().into();
    (i.title, i.tip) = (text_of(n, "Title", l), text_of(n, "ToolTip", l));
    i.path = txt(n, "DataPath").trim_start_matches('~').to_lowercase();
    (i.command, i.events, i.format) = (txt(n, "CommandName"), events(n), text_of(n, "Format", l));
    match txt(n, "Group").as_str() { "" => {} g => i.down = g == "Vertical" }
    (i.visible, i.enabled, i.read_only, i.show_title) = (yes(n, "Visible", true) && yes(n, "UserVisible", true), yes(n, "Enabled", true), yes(n, "ReadOnly", false), yes(n, "ShowTitle", true));
    i.title_at = match txt(n, "TitleLocation").as_str() { "None" => TitleAt::None, "Left" => TitleAt::Left, "Right" => TitleAt::Right, "Top" => TitleAt::Top, "Bottom" => TitleAt::Bottom, _ => TitleAt::Auto };
    (i.main, i.multiline, i.password) = (yes(n, "DefaultButton", false), yes(n, "MultiLine", false), yes(n, "PasswordMode", false));
    i.link = yes(n, "Hyperlink", false) || yes(n, "Hiperlink", false) || matches!(txt(n, "Type").as_str(), "Hyperlink" | "CommandBarHyperlink");
    (i.width, i.height) = (txt(n, "Width").parse().unwrap_or(0.0), txt(n, "Height").parse().unwrap_or(0.0));
    if txt(n, "PagesRepresentation") == "None" { i.show_title = false }
    i.stretch = child(n, "HorizontalStretch").map(|_| yes(n, "HorizontalStretch", true));
    i.autofill = yes(n, "Autofill", true) && txt(n, "CommandBarLocation") != "None" && yes(n, "ShowCommandBar", true);
    for c in child(n, "ChoiceList").iter().flat_map(|c| c.children()).filter(|c| c.is_element()) {
        let Some(v) = c.descendants().filter(|d| d.tag_name().name() == "Value").last() else { continue };
        let v = design_value(cfg, v);
        let t = c.descendants().filter(|d| d.tag_name().name() == "Presentation").map(|p| l.say(p)).find(|t| !t.is_empty());
        i.choices.push((v.clone(), t.unwrap_or_else(|| v.text())));
    }
    i.keys = txt(n, "Shortcut");
    i.bans = child(n, "CommandSet").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "ExcludedCommand").filter_map(|c| c.text()).map(|t| t.trim().to_lowercase()).collect();
    for (t, v) in [("ChangeRowSet", &ROW_SET[..]), ("ChangeRowOrder", &ROW_ORDER[..])] { if !yes(n, t, true) { i.bans.extend(v.iter().map(|x| x.to_string())) } }
    if i.what == What::Input { i.rule = crate::choice::Rule::read(n, l, true) }
    i.look = crate::aspects::read_item(n, |c| l.say(c));
    crate::shown::read(cfg, n, &mut i.look);
    let said = text_of(n, "InputHint", l);
    if !said.is_empty() { i.look.push(("подсказкаввода".into(), Value::str(&said))) }
    out.push(i);
    for c in n.children().filter(|c| c.is_element()) {
        if c.tag_name().name() == "AutoCommandBar" { let b = read_item(cfg, c, What::Bar, me, out); let fill = out[me].autofill && out[b].autofill; out[me].bar = Some(b); out[b].autofill = fill; }
        if c.tag_name().name() == "ContextMenu" { let b = read_item(cfg, c, What::Bar, me, out); out[me].menu = Some(b); }
        // most of them are empty
        if c.tag_name().name() == "ExtendedTooltip" && c.children().any(|x| x.is_element()) { let b = read_item(cfg, c, What::Text, me, out); out[b].gone = true; out[me].hint = Some(b); }
        if c.tag_name().name() == "ChildItems" { for x in c.children().filter(|x| x.is_element()) { if let Some(w) = what(x.tag_name().name()) { let k = read_item(cfg, x, w, me, out); out[me].kids.push(k); } } }
    }
    me
}
/// A constant value in the text of a form.
pub(crate) fn design_value(cfg: &Config, n: N) -> Value { literal(cfg, n.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type")).unwrap_or("").rsplit(':').next().unwrap_or(""), n.text().unwrap_or("").trim()) }
pub(crate) fn literal(cfg: &Config, ty: &str, t: &str) -> Value {
    match ty {
        "decimal" => t.parse().map_or(Value::Undefined, Value::Num),
        "boolean" => Value::Bool(t == "true"),
        "dateTime" => crate::value::parse_date(&t.chars().filter(char::is_ascii_digit).collect::<String>()).map_or(Value::Undefined, Value::Date),
        "DesignTimeRef" => named_value(cfg, t).unwrap_or(Value::Undefined),
        _ => Value::str(t),
    }
}
/// `Enum.X.EnumValue.Y`, `Справочник.X.Y`, `Catalog.X.EmptyRef`.
pub(crate) fn named_value(cfg: &Config, t: &str) -> Option<Value> {
    let p: Vec<String> = t.split('.').map(|s| s.trim().to_lowercase()).collect();
    let m = if p.len() == 4 && matches!(p[2].as_str(), "routepoint" | "точкамаршрута") { cfg.find(Kind::Points, &p[1])? } else { cfg.find(kind(p.first()?)?, p.get(1)?)? };
    let v = p.last()?;
    if matches!(v.as_str(), "emptyref" | "пустаяссылка") { return Some(Value::Ref(m, [0; 16])); }
    cfg.objects[m].values.iter().find(|x| x.0.to_lowercase() == *v).map(|x| Value::Ref(m, x.2))
}
/// A kind by the Russian word or the tag, in lower case.
pub(crate) fn kind(low: &str) -> Option<Kind> { Kind::by_word(low).or_else(|| Kind::ALL.into_iter().find(|k| k.tag().to_lowercase() == low)) }

fn read_attr(cfg: &Config, a: N) -> Attr {
    let name = a.attribute("name").unwrap_or("").to_string();
    let t = child(a, "Type");
    let types: Vec<&str> = t.iter().flat_map(|t| t.children()).filter(|x| matches!(x.tag_name().name(), "Type" | "TypeSet")).filter_map(|x| x.text()).map(|x| x.trim().rsplit(':').next().unwrap_or("")).collect();
    let mut holds = Holds::Value;
    if let [one] = types[..] {
        let (k, n) = one.split_once('.').unwrap_or((one, ""));
        let find = |s: &str| k.strip_suffix(s).and_then(Kind::by_tag).and_then(|k| cfg.find(k, &n.to_lowercase()));
        holds = match k {
            "DynamicList" => Holds::List, "ValueTable" => Holds::Table, "ValueTree" => Holds::Tree, "ValueListType" => Holds::Choice, "ConstantsSet" => Holds::Constants, "SpreadsheetDocument" => Holds::Sheet, "TextDocument" => Holds::Text,
            _ => find("RecordManager").map(Holds::Record).or_else(|| find("RecordSet").map(Holds::Set)).or_else(|| find("Object").map(Holds::Object)).unwrap_or(Holds::Value),
        };
    }
    let ty = t.map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default();
    if holds == Holds::Value && (ty.any || !types.is_empty() && ty.count() == 0) && !types.iter().any(|t| t.ends_with("Ref")) { holds = Holds::Unknown }
    let s = child(a, "Settings");
    let list = (holds == Holds::List).then(|| ListDef {
        table: s.and_then(|s| crate::meta::named(cfg, &txt(s, "MainTable"))),
        text: s.filter(|s| txt(*s, "ManualQuery") == "true").map(|s| txt(s, "QueryText")).unwrap_or_default(),
        settings: s.and_then(|s| child(s, "ListSettings")).map(|s| crate::dcs::settings(cfg, s)),
    });
    let read = |c: N| {
        let n = c.attribute("name").unwrap_or("").to_string();
        Field { title: text_of(c, "Title", cfg), low: n.to_lowercase(), name: n, ty: child(c, "Type").map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default(), role: Role::Attr, required: txt(c, "FillCheck") == "ShowError", side: "", flag: String::new(), index: false, rule: None }
    };
    let cols = child(a, "Columns").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Column").map(read).collect();
    Attr { sub: crate::branches::read_more(a, &read), low: name.to_lowercase(), title: text_of(a, "Title", cfg), name, ty, holds, main: txt(a, "MainAttribute") == "true", required: txt(a, "FillCheck") == "ShowError", cols, list, tag: types.first().unwrap_or(&"").to_string() }
}
/// Names that are properties and methods of a form, not variables of its module.
const PROPS: [&str; 34] = ["элементы", "items", "параметры", "parameters", "команды", "commands", "заголовок", "title", "автозаголовок", "autotitle", "модифицированность", "modified", "толькопросмотр", "readonly", "имяформы", "formname", "владелецформы", "formowner", "закрыватьпривыборе", "closeonchoice", "текущийэлемент", "currentitem", "уникальныйидентификатор", "uuid", "этаформа", "thisform", "этотобъект", "thisobject", "описаниеоповещенияозакрытии", "onclosenotifydescription", "доступность", "enabled", "режимвыбора", "choicemode"];
const METHODS: [&str; 60] = ["заблокироватьданныеформыдляредактирования", "lockformdataforedit", "разблокироватьданныеформыдляредактирования", "unlockformdataforedit", "создатьэлементыформыпользовательскихнастроек", "createusersettingsformitems", "установитьтекущиепользовательскиенастройки", "setcurrentusersettings", "отключитьотметкунезаполненного", "disablemarkincomplete", "скомпоноватьрезультат", "composeresult", "установитьтекущийвариант", "setcurrentvariant", "получитьфункциональнуюопциюформы", "getformfunctionaloption", "закрыть", "close", "открыть", "open", "открыта", "isopen", "записать", "write", "прочитать", "read", "проверитьзаполнение", "checkfilling", "реквизитформывзначение", "formattributetovalue", "значениевреквизитформы", "valuetoformattribute", "данныеформывзначение", "formdatatovalue", "значениевданныеформы", "valuetoformdata", "оповеститьовыборе", "notifychoice", "обновитьотображениеданных", "refreshdatarepresentation", "активизировать", "activate", "получитьреквизиты", "getattributes", "изменитьреквизиты", "changeattributes", "установитьдействие", "setaction", "получитьдействие", "getaction", "копироватьданныеформы", "copyformdata", "подключитьобработчикожидания", "attachidlehandler", "отключитьобработчикожидания", "detachidlehandler", "этоновый", "isnew", "показатьзначение", "showvalue"];
pub(crate) fn form_method(low: &str) -> bool { METHODS[..58].contains(&low) }
/// Names of events in Russian and as the dump gives them.
const EVENTS: [(&str, &str); 32] = [("обработкавыбораобласти", "areaselection"), ("проверкаперетаскивания", "dragcheck"), ("перетаскивание", "drag"), ("началоперетаскивания", "dragstart"), ("окончаниеперетаскивания", "dragend"), ("очистка", "clearing"), ("обработканавигационнойссылки", "urlprocessing"), ("присозданиинасервере", "oncreateatserver"), ("причтениинасервере", "onreadatserver"), ("приоткрытии", "onopen"), ("передзакрытием", "beforeclose"), ("призакрытии", "onclose"), ("передзаписью", "beforewrite"), ("передзаписьюнасервере", "beforewriteatserver"), ("призаписинасервере", "onwriteatserver"),
    ("послезаписинасервере", "afterwriteatserver"), ("послезаписи", "afterwrite"), ("обработкапроверкизаполнениянасервере", "fillcheckprocessingatserver"), ("обработкаоповещения", "notificationprocessing"), ("обработкавыбора", "choiceprocessing"), ("внешнеесобытие", "externalevent"), ("приизменении", "onchange"), ("началовыбора", "startchoice"),
    ("нажатие", "click"), ("выбор", "selection"), ("передначаломдобавления", "beforeaddrow"), ("приначалередактирования", "onstartedit"), ("приокончанииредактирования", "onendedit"), ("передудалением", "beforedeleterow"), ("послеудаления", "afterdeleterow"), ("приактивизациистроки", "onactivaterow"), ("присменестраницы", "oncurrentpagechange")];

/// Where a name of a form leads: a folder with `Ext/Form.xml`, or an object whose form is made from its metadata.
pub enum Found { Form(std::path::PathBuf, Option<usize>, String), Plain(usize, usize) }

/// The name of a form as the configuration writes it, however it was asked for: the debugger knows modules by it.
fn folder(d: &std::path::Path) -> std::borrow::Cow<'_, str> { d.file_name().unwrap_or_default().to_string_lossy() }
impl Interp {
    /// `Справочник.Товары.Форма.ФормаЭлемента`, `Document.Sale.ObjectForm`, `ОбщаяФорма.Настройки`.
    pub fn find_form(&self, name: &str) -> Res<Found> {
        let miss = || Exc::from(format!("Форма «{name}» не найдена"));
        let p: Vec<String> = name.split('.').map(|s| s.trim().to_lowercase()).collect();
        let at = |dir: std::path::PathBuf, n: &str| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == n) && p.join("Ext/Form.xml").exists());
        if matches!(p[0].as_str(), "общаяформа" | "commonform") { let d = at(self.cfg.root.join("CommonForms"), p.get(1).ok_or_else(miss)?).ok_or_else(miss)?; let n = format!("ОбщаяФорма.{}", folder(&d)); return Ok(Found::Form(d, None, n)); }
        if let ("хранилищенастроек" | "settingsstorage", [_, s, _, f]) = (p[0].as_str(), &p[..]) {
            let dir = std::fs::read_dir(self.cfg.root.join("SettingsStorages")).into_iter().flatten().flatten().map(|e| e.path()).find(|x| x.is_dir() && folder(x).to_lowercase() == *s).ok_or_else(miss)?;
            let (d, n) = (at(dir.join("Forms"), f).ok_or_else(miss)?, folder(&dir).into_owned());
            let n = format!("ХранилищеНастроек.{n}.Форма.{}", folder(&d));
            return Ok(Found::Form(d, None, n))
        }
        let m = p.get(1).and_then(|n| self.object_by(&p[0], n)).ok_or_else(miss)?;
        let o = self.meta(m);
        // a report may have a common form, see `variant.rs`
        if let (Kind::Report, true, Some(w)) = (o.kind, p.len() < 4, crate::variant::which(p.get(2).map(String::as_str))) {
            let Some(n) = crate::variant::name_of(&self.cfg, m, w) else { return Ok(Found::Plain(m, 0)) };
            let c: Vec<&str> = n.split('.').collect();
            return Ok(match c[..] { ["CommonForm", f] => Found::Form(at(self.cfg.root.join("CommonForms"), &f.to_lowercase()).ok_or_else(miss)?, Some(m), format!("ОбщаяФорма.{f}")), [_, _, _, f] => match at(o.dir.join("Forms"), &f.to_lowercase()) { Some(d) => Found::Form(d, Some(m), format!("{}.{}.Форма.{f}", o.word(), o.name)), None => Found::Plain(m, 0) }, _ => Found::Plain(m, 0) });
        }
        let which = match p.get(2).map(String::as_str) {
            Some("форма" | "form") if p.len() > 3 => { let d = at(o.dir.join("Forms"), &p[3]).ok_or_else(miss)?; let n = format!("{}.{}.Форма.{}", o.word(), o.name, folder(&d)); return Ok(Found::Form(d, Some(m), n)) }
            Some("форма" | "form" | "формаобъекта" | "objectform" | "формазаписи" | "recordform") | None => 0,
            Some("формасписка" | "listform") => 1, Some("формавыбора" | "choiceform") => 2, Some("формагруппы" | "folderform") => 3, _ => return Err(miss()),
        };
        // a choice without a form of its own takes the list
        for w in if which == 2 { vec![2, 1] } else { vec![which] } { if !o.forms[w].is_empty() { if let Some(d) = at(o.dir.join("Forms"), &o.forms[w].to_lowercase()) { return Ok(Found::Form(d, Some(m), format!("{}.{}.Форма.{}", o.word(), o.name, o.forms[w]))); } } }
        Ok(Found::Plain(m, which))
    }
    fn form_def(&self, dir: &std::path::Path, meta: Option<usize>, name: &str) -> Res<Rc<Def>> {
        // a common form is another one for each report
        if let (Some(m), true) = (meta, name.starts_with("ОбщаяФорма.")) {
            let key = dir.join(format!("{m}"));
            if let Some(d) = self.forms.borrow().get(&key) { return Ok(d.clone()) }
            let d = self.form_def(dir, None, name)?;
            let d = crate::variant::fitted(&d, m).map_or(d, Rc::new);
            self.forms.borrow_mut().insert(key, d.clone());
            return Ok(d)
        }
        if let Some(d) = self.forms.borrow().get(dir) { return Ok(d.clone()); }
        let t = match self.made_text(dir, meta) { Some(t) => t, None => crate::meta::read(&dir.join("Ext/Form.xml"))? };
        let d = self.def_of(dir, meta, name, &t)?;
        self.forms.borrow_mut().insert(dir.into(), d.clone());
        Ok(d)
    }
    /// The description of a form out of its text. A picture of a form has no module.
    pub(crate) fn def_of(&self, dir: &std::path::Path, meta: Option<usize>, name: &str, t: &str) -> Res<Rc<Def>> {
        let cfg = &self.cfg;
        let d = crate::meta::parse(&dir.join("Ext/Form.xml"), t)?;
        let r = d.root_element();
        let mut items = vec![];
        read_item(cfg, r, What::Form, 0, &mut items);
        let each = |g: &'static str, t: &'static str| child(r, g).into_iter().flat_map(|c| c.children()).filter(move |c| c.tag_name().name() == t);
        let attrs: Vec<Attr> = each("Attributes", "Attribute").map(|a| read_attr(cfg, a)).map(|mut a| { if let (Some(m), "ExternalDataProcessorObject" | "ExternalReportObject") = (meta, a.tag.split('.').next().unwrap_or("")) { if a.tag.split('.').nth(1) == Some(&*self.meta(m).name) { a.holds = Holds::Object(m) } } a }).collect();
        crate::standard::sources(r, &mut items, &attrs);
        let saved = if txt(r, "AutoSaveDataInSettings") == "Use" { each("Attributes", "Attribute").flat_map(|a| child(a, "Save")).flat_map(|s| s.children()).filter_map(|x| Some(x.text()?.trim().to_lowercase())).filter(|x| attrs.iter().any(|a| a.low == *x)).collect() } else { vec![] };
        let hidden = child(r, "CommandInterface").into_iter().flat_map(|c| c.descendants()).filter(|x| x.tag_name().name() == "Item" && !yes(*x, "Visible", yes(*x, "DefaultVisible", true))).map(|x| txt(x, "Command").to_lowercase()).collect();
        let commands = each("Commands", "Command").map(|c| { let n = c.attribute("name").unwrap_or(""); Command { name: n.into(), low: n.to_lowercase(), title: text_of(c, "Title", cfg), tip: text_of(c, "ToolTip", cfg), action: txt(c, "Action").to_lowercase(), keys: txt(c, "Shortcut"), look: { let mut l = vec![]; crate::shown::read(cfg, c, &mut l); l } } }).collect();
        let params = each("Parameters", "Parameter").map(|c| (c.attribute("name").unwrap_or("").to_string(), child(c, "Type").map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default())).collect();
        let ctx: HashSet<Text> = PROPS.into_iter().map(Text::from).chain(crate::aspects::names()).chain(self.app_names().iter().cloned()).chain(attrs.iter().map(|a| Text::from(&*a.low))).collect();
        let m = if self.drawn.get() { Default::default() } else { crate::outline::module(name, &dir.join("Ext/Form/Module.bsl"), &ctx).map_err(|x| format!("{name}: {x}"))? };
        let module = (!m.methods.is_empty() || !m.vars.is_empty() || !m.body.is_empty()).then(|| Rc::new(m));
        let title = dir.parent().zip(dir.file_name()).map(|(p, n)| p.join(format!("{}.xml", n.to_string_lossy()))).and_then(|p| { let t = crate::meta::read(&p).ok()?; let d = crate::meta::parse(&p, &t).ok()?; let r = d.root_element().children().find(|c| c.is_element())?; Some(text_of(child(r, "Properties")?, "Synonym", cfg)) }).unwrap_or_default();
        Ok(Rc::new(Def { result: txt(r, "ReportResult"), kind: Some(txt(r, "ReportFormType")).filter(|t| !t.is_empty()).unwrap_or("Main".into()), title, name: name.into(), meta, items, attrs, commands, params, module, saved, hidden, more: crate::aspects::read_form(cfg, r) }))
    }

    // ---- life
    /// Creates a form; `None`: its module refused. `params`: a structure or nothing.
    pub fn create_form(&self, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        let (found, params) = self.which_form(name, params)?;
        match self.form_from(found, name, &params)? { Some(f) => Ok(f), None => Err(format!("Форма «{name}» не найдена").into()) }
    }
    /// The form that was found, `None`: the configuration has none.
    pub(crate) fn form_from(&self, found: Found, name: &str, params: &Value) -> Res<Option<Option<Rc<Obj>>>> { if let Found::Form(dir, meta, full) = found { self.form_in(&dir, meta, &full, name, params).map(Some) } else { Ok(None) } }
    pub(crate) fn form_in(&self, dir: &std::path::Path, meta: Option<usize>, full: &str, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        // a form of an object opens with the right to see the object, a common one has a right of its own
        if let Some(common) = full.strip_prefix("ОбщаяФорма.") {
            if !self.can_named("view", &format!("commonform.{}", common.to_lowercase())) { return Err(format!("{} Просмотр: {full}", crate::rights::DENIED).into()) }
        } else if let Some(m) = meta { self.need("view", m)? }
        let def = self.form_def(dir, meta, full)?;
        let p = RefCell::new(vec![]);
        for n in ["Ключ", "Key", "ЗначениеКопирования", "CopyingValue", "Основание", "Basis", "ЗначенияЗаполнения", "FillingValues", "ТекстЗаполнения", "FillingText", "Отбор", "Filter", "РежимВыбора", "ChoiceMode", "МножественныйВыбор", "MultipleChoice", "ЗакрыватьПриВыборе", "CloseOnChoice", "ТекущаяСтрока", "CurrentRow", "ТолькоПросмотр", "ReadOnly", "КлючНазначенияИспользования", "PurposeUseKey", "СформироватьПриОткрытии", "GenerateOnOpen", "КлючВарианта", "VariantKey", "ПользовательскиеНастройки", "UserSettings", "ФиксированныеНастройки", "FixedSettings", "Вариант", "Variant", "Расшифровка", "Details", "КлючПользовательскихНастроек", "UserSettingsKey"] {
            // those of a report
            if matches!(n, "СформироватьПриОткрытии" | "GenerateOnOpen" | "КлючВарианта" | "VariantKey" | "ПользовательскиеНастройки" | "UserSettings" | "ФиксированныеНастройки" | "FixedSettings" | "Вариант" | "Variant" | "Расшифровка" | "Details" | "КлючПользовательскихНастроек" | "UserSettingsKey") && !matches!(def.attrs.iter().find(|a| a.main).map(|a| a.holds), Some(Holds::Object(m)) if self.meta(m).kind == Kind::Report) { continue }
            struct_put(&p, n, match n { "СформироватьПриОткрытии" | "GenerateOnOpen" => Value::Bool(false), "ЗначенияЗаполнения" | "FillingValues" | "Отбор" | "Filter" => Value::obj(Obj::Struct(Default::default())), "РежимВыбора" | "ChoiceMode" | "ТолькоПросмотр" | "ReadOnly" => Value::Bool(false), "ЗакрыватьПриВыборе" | "CloseOnChoice" => Value::Bool(true), _ => Value::Undefined })?;
        }
        if let Some(Holds::Object(m)) = def.attrs.iter().find(|a| a.main).map(|a| a.holds) { if self.meta(m).kind.stored() { for n in ["Ключ", "Key", "ЗначениеКопирования", "CopyingValue"] { struct_put(&p, n, Value::Ref(m, [0; 16]))?; } for n in ["ПараметрыВыбора", "ChoiceParameters"] { struct_put(&p, n, Value::obj(Obj::Struct(Default::default())))?; } } }
        if let Some(Holds::Record(m)) = def.attrs.iter().find(|a| a.main).map(|a| a.holds) { let k = self.record_key(m, &Value::Undefined)?; for n in ["Ключ", "Key"] { struct_put(&p, n, k.clone())?; } }
        for (n, t) in &def.params { struct_put(&p, n, if t.any { self.first_value(t)? } else { db::default(t) })?; }
        let given = self.get(params, crate::outer::GIVEN).ok();
        if let Value::Obj(o) = params { if let Obj::Struct(s) = &**o { for n in s.borrow().iter().filter(|n| &*n.low != crate::outer::GIVEN) {
            struct_put(&p, &n.name, n.value.clone())?;
            // both languages name the same standard parameter
            const SAME: [(&str, &str); 9] = [("текстзаполнения", "fillingtext"), ("ключ", "key"), ("значениекопирования", "copyingvalue"), ("основание", "basis"), ("значениязаполнения", "fillingvalues"), ("отбор", "filter"), ("режимвыбора", "choicemode"), ("закрыватьпривыборе", "closeonchoice"), ("текущаястрока", "currentrow")];
            if let Some(x) = SAME.iter().find_map(|(a, b)| if *a == &*n.low { Some(b) } else if *b == &*n.low { Some(a) } else { None }) { struct_put(&p, x, n.value.clone())?; }
        } } }
        let params = Rc::new(Obj::Struct(p));
        let par = |n: &str| self.get(&Value::Obj(params.clone()), n).unwrap_or(Value::Undefined);
        let mut existing = None;
        let mut values = vec![];
        for a in &def.attrs {
            values.push(match a.holds {
                Holds::Object(m) if a.main => {
                    let v = match par("ключ") {
                        _ if given.is_some() => given.clone().unwrap_or(Value::Undefined),
                        Value::Ref(m, id) if id != [0; 16] => { let o = Value::Obj(self.new_data(m, Some(id))?); self.remember(&o); existing = Some(o.clone()); o }
                        _ => self.begun(m, &Value::Obj(params.clone()))?,
                    };
                    if self.meta(m).kind == Kind::Document && existing.is_none() && matches!(self.get(&v, "дата")?, Value::Date(0)) { self.set(&v, "дата", Value::Date(crate::value::now()))? }
                    v
                }
                Holds::Object(m) => Value::Obj(self.new_data(m, None)?),
                Holds::Record(m) => { let r = self.new_record(m, None); if let (Value::Obj(k), true) = (crate::own::key_of(par("ключ")), a.main) { if let Obj::Struct(k) = &*k { for n in k.borrow().iter() { let _ = self.row_set(&r, &n.low, n.value.clone()); } let _ = self.read_record(&r); } } if a.main && self.find_record(&r)?.is_none() { self.first_record(&r, m, &par("значениязаполнения")) } Value::obj(Obj::RecordManager(r)) }
                Holds::Set(m) => { let s = self.new_set(m, None); self.born(&s, m)?; Value::Obj(s) }
                Holds::Constants => { let s = RefCell::new(vec![]); for (i, o) in self.cfg.objects.iter().enumerate().filter(|o| o.1.kind == Kind::Constant) { struct_put(&s, &o.name, self.constant_shown(i)?)?; } Value::obj(Obj::Struct(s)) }
                Holds::List => {
                    let l = a.list.clone().unwrap_or_default();
                    let composer = crate::aspects::list_composer(l.settings.as_ref());
                    if let (Value::Obj(f), true) = (par("отбор"), a.main) { if let Obj::Struct(f) = &*f { for n in f.borrow().iter() { crate::aspects::list_filter(&composer, &n.name, n.value.clone()) } } }
                    made_list(l, composer)
                }
                Holds::Table => { let t = Table::default(); t.cols.borrow_mut().extend(a.cols.iter().map(col)); Value::obj(Obj::Table(t)) }
                Holds::Tree => crate::aspects::made(self, "ValueTree", &a.cols)?,
                Holds::Choice => Value::obj(Obj::Choice(choice_table())),
                Holds::Value => db::default(&a.ty),
                Holds::Sheet => Value::obj(Obj::Sheet(Default::default())),
                Holds::Text => Value::obj(Obj::Text(Default::default())),
                Holds::Unknown => crate::aspects::made(self, &a.tag, &a.cols)?,
            });
        }
        let choosing = truth(&par("режимвыбора")).unwrap_or(false) || which_choice(name);
        let o = made_form(&def, values, params, choosing);
        for (a, v) in def.attrs.iter().zip(form(&o).values.borrow().iter()).filter(|x| !x.0.sub.is_empty()) { self.dressed(a, v)? }
        if let Some(m) = &def.module { self.run_body(m, Some(&o))?; }
        if let Some(x) = existing { self.fire(&o, 0, "onreadatserver", vec![x])?; }
        self.begins_report(&o)?;
        self.begin_folds(&o)?;
        self.begin_maps(&o)?;
        if refused(&self.fire(&o, 0, "oncreateatserver", vec![Value::Bool(false), Value::Bool(true)])?) { return Ok(None); }
        self.load_form(&o)?;
        self.load_report(&o)?;
        Ok(Some(o))
    }
    /// Shows a form that was created.
    pub fn show_form(&self, o: &Rc<Obj>) -> Res<bool> {
        let f = form(o);
        if !f.open.get() {
            f.open.set(true);
            match self.fire(o, 0, "onopen", vec![Value::Bool(false)]) { Ok(a) if !refused(&a) => {} r => { f.open.set(false); r?; return Ok(false) } }
            // the module may have closed it already
            if !f.open.get() { return Ok(false); }
            self.opened.borrow_mut().push(o.clone());
            self.opens_report(o)?;
        }
        self.asks.borrow_mut().push(Ask::Open(o.clone()));
        // the form is open whatever the handlers of rows say
        if let Err(x) = self.stand_first(o, false) { self.messages.borrow_mut().push(x.to_string()) }
        Ok(true)
    }
    /// A table a person sees stands on its first row until another one is chosen; `hidden`: those of other pages, too.
    pub(crate) fn stand_first(&self, o: &Rc<Obj>, hidden: bool) -> Res<()> {
        let n = form(o).items.borrow().len();
        for k in 0..n {
            let there = {
                let all = form(o).items.borrow();
                let up = || std::iter::successors(Some(k), |k| Some(all[*k].parent).filter(|p| *p != 0));
                let shown = |k: usize| all[k].what != What::Page || all[all[k].parent].row.or(all[all[k].parent].kids.first().copied()) == Some(k);
                all[k].what == What::Table && all[k].row.is_none() && !all[k].path.is_empty() && up().all(|k| all[k].visible && !all[k].gone && (hidden || shown(k)))
            };
            if there && self.count_rows(o, k)? > 0 { self.stand(o, k, Some(0))? }
            if !form(o).open.get() { break }
        }
        Ok(())
    }
    /// A new object as the parameters of a form want it: a copy, or filled from something.
    pub(crate) fn begun(&self, m: usize, params: &Value) -> Res {
        let par = |ru: &str, en: &str| self.get(params, ru).or_else(|_| self.get(params, en)).unwrap_or(Value::Undefined);
        if let c @ Value::Ref(_, id) = par("значениекопирования", "copyingvalue") { if id != [0; 16] { let c = self.call_method(&c, "ПолучитьОбъект", vec![])?; return self.call_method(&c, "Скопировать", vec![]) } }
        let o = self.new_data(m, None)?;
        let folder = self.meta(m).field("этогруппа").is_some() && truth(&par("этогруппа", "isfolder")).unwrap_or(false);
        if folder { self.set(&Value::Obj(o.clone()), "этогруппа", Value::Bool(true))? }
        if self.meta(m).kind.stored() { self.first_values(&o, m, match par("основание", "basis") { Value::Undefined => par("значениязаполнения", "fillingvalues"), b => b }, par("текстзаполнения", "fillingtext"))? }
        Ok(Value::Obj(o))
    }
    /// The form of an object, when the configuration has one. `None`: there is none.
    pub fn object_form(&self, meta: usize, id: Option<[u8; 16]>) -> Res<bool> {
        let m = self.meta(meta);
        let name = format!("{}.{}.ФормаОбъекта", m.word(), m.name);
        let p = RefCell::new(vec![]);
        if let Some(id) = id { struct_put(&p, "Ключ", Value::Ref(meta, id))?; }
        self.shown(&name, Value::obj(Obj::Struct(p)))
    }
    /// Creates a form and shows it; false: the configuration has none.
    fn shown(&self, name: &str, params: Value) -> Res<bool> {
        let (found, params) = self.which_form(name, &params)?;
        let Some(f) = self.form_from(found, name, &params)? else { return Ok(false) };
        if let Some(f) = f { self.show_form(&f)?; }
        Ok(true)
    }
    /// Closes a form; false: its module refused, or the person has to say what to do with changes.
    pub fn close_form(&self, o: &Rc<Obj>, result: Value, force: bool) -> Res<bool> {
        let f = form(o);
        if !f.open.get() { return Ok(true); }
        // `Закрыть` inside of `ПередЗакрытием`: the form is closing already
        if !force && f.closing.get() { *f.answer.borrow_mut() = Some(result); return Ok(true) }
        if !force {
            f.closing.set(true);
            let a = self.fire(o, 0, "beforeclose", vec![Value::Bool(false), Value::Bool(false), Value::str(""), Value::Bool(true)]);
            f.closing.set(false);
            if refused(&a?) { f.answer.take(); return Ok(false); }
        }
        let result = f.answer.take().unwrap_or(result);
        f.open.set(false);
        self.opened.borrow_mut().retain(|x| !Rc::ptr_eq(x, o));
        self.asks.borrow_mut().push(Ask::Close(o.clone()));
        f.waits.borrow_mut().clear();
        self.drop_stored(&f.id);
        self.free_all(&f.id)?;
        if let Err(x) = self.keep_report(o) { self.say(format!("Настройки отчёта не сохранены: {x}"), None) }
        if let Err(x) = self.save_form(o) { self.say(format!("Настройки формы не сохранены: {x}"), None) }
        self.fire(o, 0, "onclose", vec![Value::Bool(false)])?;
        let n = f.notify.replace(Value::Undefined);
        self.notify(&n, result)?;
        Ok(true)
    }
    /// Runs `ОписаниеОповещения`.
    pub fn notify(&self, n: &Value, result: Value) -> Res<()> { self.notify_all(n, vec![result]) }
    /// The same, when the handler gets several values before `ДополнительныеПараметры`, or none.
    pub(crate) fn notify_all(&self, n: &Value, mut a: Vec<Value>) -> Res<()> {
        if let Some(p) = crate::extra::of::<crate::wait::Promise>(n) { return p.settle(self, Ok(a.into_iter().next().unwrap_or(Value::Undefined))) }
        let Value::Obj(n) = n else { return Ok(()) };
        let Obj::Notify { method, target, extra, .. } = &**n else { return Ok(()) };
        if method.is_empty() { return Ok(()); }
        a.push(extra.clone());
        self.notify_call(target, method, a).map(|_| ())
    }
    /// Gives the parameters back.
    pub(crate) fn notify_call(&self, target: &Value, method: &str, mut a: Vec<Value>) -> Res<Vec<Value>> {
        match target {
            Value::Obj(t) if matches!(&**t, Obj::Form(_)) => self.fire_method(t, method, a),
            t => { self.method(t, &crate::lexer::Sym::new(method), &mut a)?; Ok(a) }
        }
    }
    /// Runs the handler of an event of an element, if there is one, and gives back the parameters.
    pub fn fire(&self, o: &Rc<Obj>, item: usize, event: &str, args: Vec<Value>) -> Res<Vec<Value>> {
        // a handler that the module lacks is no handler, as on the platform
        let h = form(o).items.borrow()[item].event(event).filter(|h| form(o).def.module.as_ref().is_some_and(|m| m.method(h).is_some())).map(str::to_string);
        match h { Some(h) => self.fire_method(o, &h, args), None => Ok(args) }
    }
    fn fire_method(&self, o: &Rc<Obj>, low: &str, mut args: Vec<Value>) -> Res<Vec<Value>> {
        let f = form(o);
        let m = f.def.module.clone().filter(|m| m.method(low).is_some()).ok_or_else(|| format!("{}: нет процедуры «{low}»", f.def.name))?;
        let n = m.method(low).map_or(0, |x| x.params.len());
        let mut a = args.clone();
        a.resize(n, Value::Undefined);
        self.call_module(m, low, &mut a, Some(o.clone()))?;
        for (x, y) in args.iter_mut().zip(a) { *x = y }
        Ok(args)
    }
    /// When the first handler of an open form is due. A window wakes up then and calls `idle`.
    pub fn idle_at(&self) -> Option<Instant> { self.opened.borrow().iter().filter_map(|f| form(f).waits.borrow().iter().map(|w| w.next).min()).min().into_iter().chain(self.app_idle_at()).min() }
    /// Runs the handlers that are due and gives the forms with what came of them. Handlers do not run while the person answers a question: then the window does not call this.
    pub fn idle(&self, now: Instant) -> Vec<(Rc<Obj>, Res<()>)> {
        let mut due: Vec<(Instant, Rc<Obj>, String)> = self.opened.borrow().iter().flat_map(|f| form(f).waits.borrow().iter().filter(|w| w.next <= now).map(|w| (w.next, f.clone(), w.method.clone())).collect::<Vec<_>>()).collect();
        due.sort_by_key(|d| d.0);
        let mut out = vec![];
        for (at, f, m) in due {
            // one before it may have taken this one off or closed the form
            {
                let mut w = form(&f).waits.borrow_mut();
                let Some(k) = w.iter().position(|w| w.method == m && w.next == at) else { continue };
                // time that has been missed is not made up for
                if w[k].once { w.remove(k); } else { w[k].next = now + w[k].every }
            }
            let r = self.fire_method(&f, &m, vec![]).map(|_| ());
            out.push((f, r));
        }
        out
    }
    fn has_event(&self, o: &Rc<Obj>, item: usize, event: &str) -> bool { form(o).items.borrow()[item].event(event).is_some() }
    pub(crate) fn item_value(o: &Rc<Obj>, i: usize) -> Value { Value::obj(Obj::Item(o.clone(), i)) }

    // ---- data
    /// The value a data path leads to.
    pub fn path_value(&self, o: &Rc<Obj>, path: &str) -> Res { self.go(Value::Obj(o.clone()), path) }
    fn go(&self, mut v: Value, path: &str) -> Res {
        for p in path.split('.').filter(|p| !p.is_empty()) { if matches!(v, Value::Undefined | Value::Null) { return Ok(Value::Undefined); }
            // `Объект.Товары[0].Цена`: the field of a row by its number; a table without such a row shows nothing
            let (p, n) = numbered(p);
            v = self.get(&v, p)?;
            if let Some(n) = n { v = self.nth(&v, n)?.unwrap_or(Value::Undefined) }
        }
        Ok(v)
    }
    /// The field a path leads to and whether it can be written. `None`: this version does not know the data.
    pub fn path_field(&self, o: &Rc<Obj>, path: &str) -> Option<(Field, bool)> {
        // `Элементы.Товары.ТекущиеДанные.Цена` is a field of the table
        let p: Vec<&str> = path.split('.').map(|p| numbered(p).0).collect();
        if let ["items" | "элементы", t, "currentdata" | "текущиеданные", rest @ ..] = &p[..] { let i = form(o).items.borrow().iter().find(|i| i.low == *t && !i.gone)?.path.clone(); return if i.starts_with("items.") { None } else { self.path_field(o, &format!("{i}.{}", rest.join("."))) }; }
        let f = form(o);
        let attrs = f.attrs.borrow();
        let a = attrs.iter().find(|a| a.low == p[0])?;
        let own = |ty: &Ty| Field { title: a.title.clone(), name: a.name.clone(), low: a.low.clone(), ty: ty.clone(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None };
        let (mut at, mut fields, mut edit): (Field, &[Field], bool) = match a.holds {
            // a standard period, a composer of settings: shown as it reads
            Holds::Unknown => return self.user_setting_field(o, path).or_else(|| self.path_value(o, path).ok().map(|_| (own(&Ty { any: true, ..Default::default() }), false))),
            Holds::Object(_) if p.len() > 2 && matches!(p[1], "компоновщикнастроек" | "settingscomposer") => { drop(attrs); return self.user_setting_field(o, path).or_else(|| self.setting_field(o, path)) }
            Holds::Object(m) | Holds::Record(m) | Holds::Set(m) => {
                let o = self.meta(m);
                if let Some(t) = p.get(1).and_then(|n| o.tabs.iter().find(|t| t.low == *n)) { if p.len() == 2 { return Some((Field { title: t.title.clone(), name: t.name.clone(), ..own(&Ty::default()) }, true)); } if let Some(x) = a.sub.iter().find(|x| x.1.low == p[2] && x.0.split('.').skip(1).eq([p[1]])) { return if p.len() == 3 { Some((x.1.clone(), true)) } else { self.deep(std::slice::from_ref(&x.1), &p[2..], true) }; } return self.deep(&t.fields, &p[2..], true); }
                // a table or a tree of values in an attribute of the object: its columns are only here
                if p.len() > 2 { if let Some(x) = a.sub.iter().find(|x| x.1.low == p[2] && x.0.split('.').skip(1).eq([p[1]])) { return if p.len() == 3 { Some((x.1.clone(), true)) } else { self.deep(std::slice::from_ref(&x.1), &p[2..], true) } } }
                (own(&a.ty), &o.fields, true)
            }
            Holds::Constants => { let m = self.cfg.find(Kind::Constant, p.get(1)?)?; let o = self.meta(m); return Some((Field { title: o.synonym.clone(), name: o.name.clone(), ..own(&o.fields[0].ty) }, true)); }
            Holds::List => {
                let l = f.values.borrow().iter().zip(attrs.iter()).find(|x| x.1.low == a.low).map(|x| x.0.clone());
                let Some(Value::Obj(l)) = l else { return None };
                let Obj::List(l) = &*l else { return None };
                if p.len() == 1 { return Some((own(&Ty::default()), false)); }
                if let Some(m) = l.table.get() { if let Some(x) = self.deep(&self.meta(m).fields, &p[1..], false) { return Some(x); } }
                // a column of the query of the list
                let r = l.rows.borrow();
                if matches!(p[1], "defaultpicture" | "стандартнаякартинка") { return Some((Field { title: String::new(), name: "СтандартнаяКартинка".into(), ..own(&Ty { any: true, ..Default::default() }) }, false)) }
                let c = &r.cols[list_col(&r, p[1])?];
                return Some((Field { title: String::new(), name: c.0.clone(), ..own(&c.1) }, false));
            }
            Holds::Table | Holds::Tree => (own(&a.ty), &a.cols, true),
            Holds::Choice => return Some((Field { title: String::new(), name: match p.get(1) { Some(&"check" | &"пометка") => "Пометка", _ => "Значение" }.into(), ..own(&match p.get(1) { Some(&"check" | &"пометка") => Ty::boolean(), Some(&"presentation" | &"представление") => Ty::text(0), _ => Ty { any: true, ..Default::default() } }) }, true)),
            Holds::Value | Holds::Sheet | Holds::Text => (own(&a.ty), &[], true),
        };
        if p.len() > 1 { if fields.is_empty() { let [m] = a.ty.refs[..] else { return None }; (fields, edit) = (&self.meta(m).fields, false) } (at, edit) = self.deep(fields, &p[1..], edit)?; }
        Some((at, edit))
    }
    fn deep(&self, f: &[Field], p: &[&str], edit: bool) -> Option<(Field, bool)> {
        let x = &f[place(f, p[0])?];
        if p.len() == 1 { return Some((x.clone(), edit && x.low != "ссылка" && x.low != "номерстроки")); }
        x.ty.refs.iter().find_map(|m| self.deep(&self.meta(*m).fields, &p[1..], false))
    }
    /// The number of the table an element is a column of.
    pub fn table_of(&self, o: &Rc<Obj>, item: usize) -> Option<usize> {
        let i = form(o).items.borrow();
        let mut k = item;
        while k != 0 { k = i[k].parent; if i[k].what == What::Table { return Some(k) } }
        None
    }
    /// What an element shows; `row`: of its table.
    pub fn show_value(&self, o: &Rc<Obj>, item: usize, row: Option<usize>) -> Res {
        let (path, table) = (form(o).items.borrow()[item].path.clone(), row.and_then(|_| self.table_of(o, item)));
        self.value_at(o, &path, table, row)
    }
    /// The same by a path of data; `table`: of the row.
    pub(crate) fn value_at(&self, o: &Rc<Obj>, path: &str, table: Option<usize>, row: Option<usize>) -> Res {
        let (Some(t), Some(row)) = (table, row) else { return self.path_value(o, path) };
        let tp = form(o).items.borrow()[t].path.clone();
        let Some(rest) = path.strip_prefix(&tp).and_then(|r| r.strip_prefix('.')) else { return self.path_value(o, path) };
        let v = self.path_value(o, &tp)?;
        if let Value::Obj(l) = &v { if let Obj::List(l) = &**l {
            self.give(o, t, l, row)?;
            let r = l.rows.borrow().clone();
            let (first, rest) = rest.split_once('.').unwrap_or((rest, ""));
            let Some(c) = list_col(&r, first) else { return Ok(Value::Undefined) };
            return self.go(self.list_row(l, row)?.map_or(Value::Undefined, |r| r[c].clone()), rest);
        } }
        if let Some(x) = self.user_setting(&v, row, rest) { return x }
        let r = self.seen_row(o, t, &v, row)?.unwrap_or(Value::Undefined);
        self.go(r, rest)
    }
    /// Reads a dynamic list again if it is stale; how many rows a table has.
    pub fn count_rows(&self, o: &Rc<Obj>, table: usize) -> Res<usize> {
        let p = form(o).items.borrow()[table].path.clone();
        let Value::Obj(v) = self.path_value(o, &p)? else { return Ok(0) };
        Ok(match &*v {
            Obj::List(l) => { self.read_list(l)?; self.give(o, table, l, 0)?; l.count.get() }
            Obj::RecordSet(s) => s.rows.borrow().len(),
            Obj::Table(t) | Obj::Choice(t) => t.rows.borrow().len(),
            Obj::Tree(_) => self.twigs(o, table).map_or(0, |t| t.len()),
            Obj::Part(p) if p.kind == "ПользовательскиеНастройкиКомпоновкиДанных" => p.list().len(),
            _ => 0,
        })
    }
    /// The dynamic list of a table.
    pub(crate) fn list_of(&self, o: &Rc<Obj>, table: usize) -> Res<Option<Rc<Obj>>> { let p = form(o).items.borrow()[table].path.clone(); Ok(match self.path_value(o, &p)? { Value::Obj(v) if matches!(&*v, Obj::List(_)) => Some(v), _ => None }) }
    pub fn is_list(&self, o: &Rc<Obj>, table: usize) -> bool { matches!(self.list_of(o, table), Ok(Some(_))) }
    pub fn list_cut(&self, o: &Rc<Obj>, table: usize) -> bool { matches!(self.list_of(o, table), Ok(Some(l)) if matches!(&*l, Obj::List(l) if l.count.get() > l.rows.borrow().rows.len())) }
    /// The element a message is about and its row: `Товары[2].Количество` with `Объект`, or the whole path in the field.
    pub fn marked(&self, o: &Rc<Obj>, m: &crate::objects::Mark) -> Option<(usize, Option<usize>)> {
        let mut row = None;
        let mut at = if m.path.is_empty() { vec![] } else { vec![m.path.to_lowercase()] };
        for part in m.field.to_lowercase().split('.').filter(|x| !x.is_empty()) {
            let (name, n) = part.split_once('[').map_or((part, None), |(a, n)| (a, n.trim_end_matches(']').trim().parse().ok()));
            row = n.or(row);
            at.push(name.trim().to_string());
        }
        let path = at.join(".");
        let tail = format!(".{path}");
        let items = &form(o).items;
        let items = items.borrow();
        let fits = |whole: bool| items.iter().position(|i| if whole { i.path == path } else { !path.is_empty() && i.path.ends_with(&tail) && i.path.matches('.').count() == path.matches('.').count() + 1 });
        Some((fits(true).or_else(|| fits(false))?, row))
    }
    /// Leaves in a list the rows with a text; it is looked for in the whole list, not in the rows already read.
    pub fn find_in(&self, o: &Rc<Obj>, table: usize, find: &str) { if let Ok(Some(l)) = self.list_of(o, table) { if let Obj::List(l) = &*l { *l.find.borrow_mut() = find.trim().into() } } }
    /// A value the person entered: it is set, then `ПриИзменении` runs.
    pub fn enter(&self, o: &Rc<Obj>, item: usize, row: Option<usize>, v: Value) -> Res<()> {
        let f = form(o);
        let (path, table) = (f.items.borrow()[item].path.clone(), row.and_then(|_| self.table_of(o, item)));
        let last = path.rsplit('.').next().unwrap_or("");
        let to = self.whose(o, item, row)?;
        if to.eq(&Value::Obj(o.clone())) && self.show_value(o, item, row)?.eq(&v) { return Ok(()); }
        self.set(&to, last, v)?;
        if let Some(t) = table { f.items.borrow_mut()[t].row = row; }
        f.items.borrow_mut()[item].look.retain(|x| x.0 != TYPED);
        f.current.set(Some(item));
        self.touched(o, &path);
        self.fire(o, item, "onchange", vec![Self::item_value(o, item)])?;
        if let Some(t) = table { self.fire(o, t, "onchange", vec![Self::item_value(o, t)])?; }
        Ok(())
    }
    /// The person types and has not finished: `ТекстРедактирования` knows it, `ИзменениеТекстаРедактирования` runs.
    pub fn typing(&self, o: &Rc<Obj>, item: usize, text: &str) -> Res<()> {
        { let f = form(o); let look = &mut f.items.borrow_mut()[item].look; look.retain(|x| x.0 != TYPED); look.push((TYPED.into(), Value::str(text))); f.current.set(Some(item)); }
        self.fire(o, item, "edittextchange", vec![Self::item_value(o, item), Value::str(text), Value::Bool(true)]).map(|_| ())
    }
    /// Whose field an element shows: a row of its table, an object, the form.
    fn whose(&self, o: &Rc<Obj>, item: usize, row: Option<usize>) -> Res {
        let path = form(o).items.borrow()[item].path.clone();
        match (row.and_then(|_| self.table_of(o, item)), row) {
            (Some(t), Some(r)) => { let tp = form(o).items.borrow()[t].path.clone(); let c = self.path_value(o, &tp)?; Ok(self.seen_row(o, t, &c, r)?.ok_or(t!("Строки уже нет"))?) }
            _ => self.path_value(o, path.rsplit_once('.').map_or("", |p| p.0)),
        }
    }
    /// Sets the value of an element; no event is raised.
    pub(crate) fn put(&self, o: &Rc<Obj>, item: usize, row: Option<usize>, v: Value) -> Res<()> {
        let path = form(o).items.borrow()[item].path.clone();
        self.set(&self.whose(o, item, row)?, path.rsplit('.').next().unwrap_or(""), v)?;
        self.touched(o, &path);
        Ok(())
    }
    /// Only the main attribute makes a form changed.
    pub(crate) fn touched(&self, o: &Rc<Obj>, path: &str) { let f = form(o); if f.attrs.borrow().iter().any(|a| a.main && !matches!(a.holds, Holds::List) && path.split('.').next() == Some(&a.low)) { f.dirty.set(true) } }
    /// The person moved to another row.
    pub fn stand(&self, o: &Rc<Obj>, table: usize, row: Option<usize>) -> Res<()> {
        let old = { let i = &mut form(o).items.borrow_mut()[table]; i.picks.clear(); std::mem::replace(&mut i.row, row) };
        if old != row { self.fire(o, table, "onactivaterow", vec![Self::item_value(o, table)])?; }
        Ok(())
    }
    pub fn turn_page(&self, o: &Rc<Obj>, pages: usize, page: usize) -> Res<()> {
        form(o).items.borrow_mut()[pages].row = Some(page);
        self.fire(o, pages, "oncurrentpagechange", vec![Self::item_value(o, pages), Self::item_value(o, page)])?;
        Ok(())
    }
    /// A button, a link or a picture was pressed.
    /// A double click on a cell of a spreadsheet document: its details, both from 0.
    pub fn open_detail(&self, o: &Rc<Obj>, item: usize, row: usize, col: usize) -> Res<()> {
        let path = form(o).items.borrow()[item].path.clone();
        let Value::Obj(s) = self.path_value(o, &path)? else { return Ok(()) };
        let Some(sheet) = crate::sheet::sheet(&s) else { return Ok(()) };
        let (row, col) = sheet.data.borrow().owner(row, col);
        *sheet.chosen.borrow_mut() = vec![[row, col, row, col]];
        let place = crate::sheet::Area { rows: Some((row, row)), cols: Some((col, col)) };
        let area = Value::obj(Obj::Area(s.clone(), place));
        if !matches!(self.fire(o, item, "selection", vec![Self::item_value(o, item), area, Value::Bool(true)])?[2], Value::Bool(true)) { return Ok(()); }
        let Some(d) = sheet.data.borrow().rows.get(row).and_then(|r| r.cells.get(&col)).and_then(|c| c.details.clone()) else { return Ok(()) };
        let a = self.fire(o, item, "detailprocessing", vec![Self::item_value(o, item), d.clone(), Value::Bool(true), Value::Undefined])?;
        if matches!(a[2], Value::Bool(true)) && matches!(&d, Value::Ref(_, id) if *id != [0; 16]) { self.show_ref(&d)? }
        Ok(())
    }
    pub fn press(&self, o: &Rc<Obj>, item: usize) -> Res<()> {
        let f = form(o);
        let (w, c) = { let i = &f.items.borrow()[item]; (i.what, i.command.clone()) };
        self.stand_on(o, item);
        if w == What::Button { return self.command(o, &c); }
        let me = Self::item_value(o, item);
        let a = if self.has_event(o, item, "click") { self.fire(o, item, "click", vec![me, Value::Bool(true)])? } else { vec![me, Value::Bool(true)] };
        // a label with a link opens what it shows
        if w == What::Label && matches!(a[1], Value::Bool(true)) { let v = self.show_value(o, item, None)?; self.show_ref(&v)?; }
        Ok(())
    }
    pub fn show_ref(&self, v: &Value) -> Res<()> {
        if let Value::Ref(m, id) = v { if *id != [0; 16] && !self.object_form(*m, Some(*id))? { self.asks.borrow_mut().push(Ask::Object(*m, Some(*id))) } }
        Ok(())
    }
    /// The person opens the row of a table: `Выбор`, then the usual thing.
    pub fn choose_row(&self, o: &Rc<Obj>, table: usize, column: Option<usize>) -> Res<()> {
        let f = form(o);
        let row = self.current_ref(o, table)?;
        let a = vec![Self::item_value(o, table), row.clone(), column.map_or(Value::Undefined, |c| Self::item_value(o, c)), Value::Bool(true)];
        let a = self.fire(o, table, "selection", a)?;
        if !matches!(a[3], Value::Bool(true)) { return Ok(()); }
        if f.choosing.get() && self.is_list(o, table) { return self.chosen(o, row); }
        if self.is_list(o, table) { self.show_ref(&row)?; }
        Ok(())
    }
    /// `ОповеститьОВыборе`: the choice goes to who opened the form.
    fn chosen(&self, o: &Rc<Obj>, v: Value) -> Res<()> {
        let f = form(o);
        let owner = f.owner.borrow().clone();
        let waits = matches!(&*f.notify.borrow(), Value::Obj(_));
        let close = self.get(&Value::Obj(f.params.clone()), "закрыватьпривыборе").and_then(|v| truth(&v)).unwrap_or(true);
        if close || waits { self.close_form(o, v.clone(), false)?; }
        if let Value::Obj(w) = &owner { match &**w {
            Obj::Form(_) => { self.fire(w, 0, "choiceprocessing", vec![v, Value::Obj(o.clone()), Value::Bool(true)])?; }
            Obj::Item(w, i) => { let a = self.fire(w, *i, "choiceprocessing", vec![owner.clone(), v, Value::Bool(true)])?; if matches!(a[2], Value::Bool(true)) && form(w).items.borrow()[*i].field() { let row = self.table_of(w, *i).and_then(|t| form(w).items.borrow()[t].row); self.enter(w, *i, row, a[1].clone())?; } }
            _ => {}
        } }
        Ok(())
    }
    /// `ТекущаяСтрока`: the reference of a list's row, else the number of the row.
    pub fn current_ref(&self, o: &Rc<Obj>, table: usize) -> Res {
        self.row_id(o, table, form(o).items.borrow()[table].row)
    }
    /// What names a row to a module: the reference of a list, else its number.
    pub(crate) fn row_id(&self, o: &Rc<Obj>, table: usize, row: Option<usize>) -> Res {
        let Some(r) = row else { return Ok(Value::Undefined) };
        if let Some(l) = self.list_of(o, table)? { if let Obj::List(l) = &*l {
            if let Some(m) = l.table.get().filter(|m| self.meta(*m).kind.register()) { return match self.current_data(o, table, Some(r))? { Value::Undefined => Ok(Value::Undefined), v => self.record_key(m, &v) } }
            let c = list_col(&l.rows.borrow(), "ссылка"); return Ok(self.list_row(l, r)?.and_then(|x| Some(x[c?].clone())).unwrap_or(Value::Undefined)); } }
        if self.tree_of(o, table).is_some() { return Ok(match self.current_data(o, table, Some(r))? { Value::Obj(x) => Value::int(crate::interp::row_id(&x) as i64), _ => Value::Undefined }) }
        Ok(Value::int(r as i64))
    }
    fn current_data(&self, o: &Rc<Obj>, table: usize, row: Option<usize>) -> Res {
        let Some(r) = row else { return Ok(Value::Undefined) };
        if self.count_rows(o, table)? <= r { return Ok(Value::Undefined); }
        if let Some(l) = self.list_of(o, table)? { if let Obj::List(l) = &*l {
            self.give(o, table, l, r)?;
            let Some(row) = self.list_row(l, r)? else { return Ok(Value::Undefined) };
            let (x, s) = (l.rows.borrow(), RefCell::new(vec![]));
            for (c, v) in x.cols.iter().zip(&row) { struct_put(&s, &c.0, v.clone())?; if let Some(e) = std_en(&c.0.to_lowercase()) { struct_put(&s, e, v.clone())?; } }
            return Ok(Value::obj(Obj::Struct(s)));
        } }
        let p = form(o).items.borrow()[table].path.clone();
        Ok(self.seen_row(o, table, &self.path_value(o, &p)?, r)?.unwrap_or(Value::Undefined))
    }
    /// Adds a row as the person does; false: refused.
    pub fn add_row(&self, o: &Rc<Obj>, table: usize, copy: bool) -> Res<bool> {
        let f = form(o);
        let me = Self::item_value(o, table);
        // the parent of a new thing of a list with a hierarchy: the root is an empty reference
        let up = match self.list_of(o, table)? { Some(l) => match &*l { Obj::List(l) => l.table.get().filter(|m| self.meta(*m).field("родитель").is_some()).map(|m| Value::Ref(m, [0; 16])), _ => None }, None => None }.unwrap_or(Value::Undefined);
        if refused(&self.fire(o, table, "beforeaddrow", vec![me.clone(), Value::Bool(false), Value::Bool(copy), up, Value::Bool(false)])?.split_off(1)) { return Ok(false); }
        if let Some(l) = self.list_of(o, table)? {
            let Obj::List(l) = &*l else { return Ok(false) };
            let Some(m) = l.table.get() else { return Err("У списка нет основной таблицы".into()) };
            let p = RefCell::new(vec![]);
            if copy { struct_put(&p, "ЗначениеКопирования", self.current_ref(o, table)?)?; } else {
                // a list that shows only what has a value makes new things with this value
                let known = self.list_known(l, m);
                if !known.is_empty() { struct_put(&p, "ЗначенияЗаполнения", Value::obj(Obj::Struct(RefCell::new(known))))? }
            }
            return self.new_object(m, Value::obj(Obj::Struct(p))).map(|_| true);
        }
        let p = f.items.borrow()[table].path.clone();
        let c = self.path_value(o, &p)?;
        let from = if copy { self.current_data(o, table, f.items.borrow()[table].row)? } else { Value::Undefined };
        let tree = if let Value::Obj(x) = &c { if let Obj::Tree(t) = &**x { Some(self.add_twig(o, table, t)?) } else { None } } else { None };
        let at = tree.as_ref().map(|x| x.1);
        let r = match tree { Some(x) => x.0, None => self.call_method(&c, "Добавить", vec![])? };
        if copy && !matches!(from, Value::Undefined) { self.fill(&r, &from, None, Some("НомерСтроки".into()))?; }
        // the first values of a row, as those of an object
        if let (Value::Obj(s), false) = (&c, copy) { if let Obj::RecordSet(s) = &**s { if let Some(t) = s.tab { for f in &self.meta(s.meta).tabs[t].fields { if let Some(x) = f.rule.as_ref().and_then(|r| r.fill.as_ref()) { self.set(&r, &f.low, x.value(&self.cfg))? } } } } }
        self.touched(o, &p);
        let n = self.count_rows(o, table)?;
        self.stand(o, table, Some(at.unwrap_or(n - 1)))?;
        self.fire(o, table, "onstartedit", vec![me, Value::Bool(true), Value::Bool(copy)])?;
        Ok(true)
    }
    /// The person finished with a row.
    pub fn end_row(&self, o: &Rc<Obj>, table: usize) -> Res<()> { self.fire(o, table, "onendedit", vec![Self::item_value(o, table), Value::Bool(false), Value::Bool(false)]).map(|_| ()) }
    pub fn drop_row(&self, o: &Rc<Obj>, table: usize) -> Res<()> {
        let f = form(o);
        let Some(r) = f.items.borrow()[table].row else { return Ok(()) };
        let me = Self::item_value(o, table);
        if refused(&self.fire(o, table, "beforedeleterow", vec![me.clone(), Value::Bool(false)])?.split_off(1)) { return Ok(()); }
        let picks = std::mem::take(&mut f.items.borrow_mut()[table].picks);
        if self.is_list(o, table) { return if picks.len() < 2 { self.mark(&self.current_ref(o, table)?) } else { self.mark_rows(o, table, &picks) }; }
        let p = f.items.borrow()[table].path.clone();
        if self.tree_of(o, table).is_some() { self.cut_twigs(o, table, if picks.len() < 2 { std::slice::from_ref(&r) } else { &picks })? } else if picks.len() < 2 { self.call_method(&self.path_value(o, &p)?, "Удалить", vec![Value::int(r as i64)])?; } else { self.cut_rows(&self.path_value(o, &p)?, &picks)? }
        self.touched(o, &p);
        let n = self.count_rows(o, table)?;
        f.items.borrow_mut()[table].row = n.checked_sub(1).map(|l| r.min(l));
        self.fire(o, table, "afterdeleterow", vec![me.clone()])?;
        self.fire(o, table, "onchange", vec![me])?;
        Ok(())
    }
    /// Sets or takes off the mark of deletion.
    pub(crate) fn mark(&self, v: &Value) -> Res<()> {
        let d = self.call_method(v, "ПолучитьОбъект", vec![])?;
        let on = truth(&self.get(&d, "пометкаудаления")?)?;
        self.call_method(&d, "УстановитьПометкуУдаления", vec![Value::Bool(!on)])?;
        self.refresh_lists();
        Ok(())
    }
    /// The form of a new object of the configuration, in a folder; false: there is none of its own.
    pub fn new_in(&self, m: usize, folder: Option<[u8; 16]>) -> Res<bool> { self.new_with(m, &folder.map(|id| ("Родитель", Value::Ref(m, id))).into_iter().collect::<Vec<_>>(), "") }
    /// The form of the configuration for a new object whose fields have these values at first, `text`: what the person has typed; false: it has none.
    pub fn new_with(&self, m: usize, first: &[(&str, Value)], text: &str) -> Res<bool> {
        let (p, v) = (RefCell::new(vec![]), RefCell::new(vec![]));
        for (n, x) in first { struct_put(&v, n, x.clone())? }
        if !first.is_empty() { struct_put(&p, "ЗначенияЗаполнения", Value::obj(Obj::Struct(v)))? }
        if !text.is_empty() { struct_put(&p, "ТекстЗаполнения", Value::str(text))? }
        self.new_shown(m, Value::obj(Obj::Struct(p)))
    }
    fn new_shown(&self, m: usize, params: Value) -> Res<bool> { let o = self.meta(m); self.shown(&format!("{}.{}.ФормаОбъекта", o.word(), o.name), params) }
    pub(crate) fn new_object(&self, m: usize, params: Value) -> Res<()> { if !self.new_shown(m, params.clone())? { self.asks.borrow_mut().push(self.plain(m, params)) } Ok(()) }
    /// A form without a description of its own is made by the window.
    fn plain(&self, m: usize, params: Value) -> Ask {
        let some = |n: &str| self.get(&params, n).is_ok_and(|v| !crate::dcs_run::empty(&v) && !matches!(&v, Value::Obj(o) if matches!(&**o, Obj::Struct(s) if s.borrow().is_empty())));
        if ["основание", "basis", "значениекопирования", "copyingvalue", "значениязаполнения", "fillingvalues", "текстзаполнения", "fillingtext", "этогруппа", "isfolder"].into_iter().any(some) { Ask::New(m, params) } else { Ask::Object(m, None) }
    }

    // ---- on the basis of something
    /// What the user may make from things of this kind.
    pub fn makes(&self, m: usize) -> Vec<usize> { self.meta(m).makes.iter().copied().filter(|x| self.can("insert", *x) && self.can("view", *x)).collect() }
    /// A person may begin a thing of this kind: the rights allow it, and its own list offers it.
    pub fn begins(&self, m: usize) -> bool {
        let list = || match self.find_form(&format!("{}.{}.ФормаСписка", self.meta(m).word(), self.meta(m).name)) { Ok(Found::Form(dir, ..)) => crate::meta::read(&dir.join("Ext/Form.xml")).unwrap_or_default(), _ => String::new() };
        self.can("insert", m) && self.can("interactiveinsert", m) && !list().contains("<ExcludedCommand>Create</ExcludedCommand>")
    }
    /// A new thing filled from this one is opened: `ОбработкаЗаполнения` gets its reference.
    pub fn make(&self, to: usize, from: &Value) -> Res<()> {
        self.need("insert", to)?;
        let p = RefCell::new(vec![]);
        struct_put(&p, "Основание", from.clone())?;
        self.new_object(to, Value::obj(Obj::Struct(p)))
    }
    /// The same from the form: it is written first.
    pub fn make_in(&self, o: &Rc<Obj>, to: usize) -> Res<()> {
        let from = self.basis(o).ok_or(t!("Сначала запишите объект"))?;
        if form(o).dirty.get() && self.main_value(o).is_ok() { return Err(t!("Сначала запишите изменения: новое заполняется тем, что записано").into()) }
        self.make(to, &from)
    }
    /// What a form is about, when it is in the base: its object, or the row of its list.
    pub fn basis(&self, o: &Rc<Obj>) -> Option<Value> {
        if let Ok(Value::Obj(v)) = self.main_value(o) { return if let Obj::Data(d) = &*v { (self.meta(d.meta).kind.stored() && !d.is_new.get()).then(|| Value::Ref(d.meta, d.id.get())) } else { None } }
        let t = self.main_list(o)?;
        self.current_ref(o, t).ok().filter(|v| matches!(v, Value::Ref(_, id) if *id != [0; 16]))
    }
    /// The table of the main attribute, else the first one, when it shows a dynamic list.
    pub(crate) fn main_list(&self, o: &Rc<Obj>) -> Option<usize> {
        let f = form(o);
        let main = f.attrs.borrow().iter().find(|a| a.main).map(|a| a.low.clone());
        let items = f.items.borrow();
        let table = |i: &Item| i.what == What::Table && !i.gone;
        let t = items.iter().position(|i| table(i) && main.as_ref().is_some_and(|m| i.path.to_lowercase() == **m)).or_else(|| items.iter().position(table));
        drop(items);
        t.filter(|t| self.is_list(o, *t))
    }
    /// Lists of open forms will read their rows again.
    pub fn refresh_lists(&self) { for o in self.opened.borrow().iter() { for v in form(o).values.borrow().iter() { if let Value::Obj(v) = v { if let Obj::List(l) = &**v { l.stale.set(true) } } } } }

    // ---- commands
    /// `Form.Command.X`, `Form.StandardCommand.Write`, `Form.Item.Товары.StandardCommand.Add`, `Catalog.X.Command.Y`.
    pub fn command(&self, o: &Rc<Obj>, name: &str) -> Res<()> {
        let f = form(o);
        let p: Vec<String> = name.split('.').map(str::to_lowercase).collect();
        let p: Vec<&str> = p.iter().map(String::as_str).collect();
        let no = || Err(format!("Команда «{name}» пока не поддерживается").into());
        match p[..] {
            ["form", "command", n] => {
                let c = f.commands.borrow().iter().find(|c| c.low == n).cloned().ok_or_else(|| format!("Команда «{name}» не найдена"))?;
                // a command without a handler does nothing: modules keep such ones for submenus that are empty yet
                if c.action.is_empty() { return Ok(()) }
                let s = RefCell::new(vec![]);
                for (n, v) in [("Имя", &c.name), ("Name", &c.name), ("Заголовок", &c.title), ("Title", &c.title)] { struct_put(&s, n, Value::str(v))?; }
                self.fire_method(o, &c.action, vec![Value::obj(Obj::Struct(s))]).map(|_| ())
            }
            ["form", "standardcommand", n] => {
                let list = self.main_list(o);
                match n {
                    "write" => self.write_form(o, None).map(|_| ()),
                    "post" => self.write_form(o, Some("Проведение")).map(|_| ()),
                    "undoposting" => self.write_form(o, Some("ОтменаПроведения")).map(|_| ()),
                    "writeandclose" | "postandclose" => { if self.write_form(o, (n == "postandclose").then_some("Проведение"))? { self.close_form(o, Value::Undefined, false)?; } Ok(()) }
                    "close" | "cancel" => { if !f.dirty.get() { self.close_form(o, Value::Undefined, false)?; } else { self.asks.borrow_mut().push(Ask::Close(o.clone())) } Ok(()) }
                    "ok" | "yes" | "no" | "abort" | "retry" | "ignore" => { let v = crate::builtins::enum_value("КодВозвратаДиалога", n).map_or(Value::Undefined, |v| Value::Sys("КодВозвратаДиалога".into(), v.into())); self.close_form(o, v, false).map(|_| ()) }
                    "reread" => { let v = self.main_value(o)?; self.call_method(&v, "Прочитать", vec![])?; f.dirty.set(false); self.fire(o, 0, "onreadatserver", vec![v]).map(|_| ()) }
                    "generate" if self.composes(o) => self.compose_in(o),
                    "createbasedon" | "generate" => {
                        let Some(Value::Ref(m, _)) = self.basis(o) else { return Err(if list.is_some() { t!("Сначала выберите строку") } else { t!("Сначала запишите объект") }.into()) };
                        match self.makes(m)[..] { [x] => self.make_in(o, x), [] => Err(t!("На основании «{name}» нечего создать", name = crate::ui::title(self, m)).into()), _ => Err(t!("Выберите, что создать").into()) }
                    }
                    "setdeletionmark" if list.is_none() => { let v = self.main_value(o)?; if self.basis(o).is_none() { return Err(t!("Сначала запишите объект").into()) } let on = truth(&self.get(&v, "пометкаудаления")?)?; self.call_method(&v, "УстановитьПометкуУдаления", vec![Value::Bool(!on)])?; f.dirty.set(false); self.refresh_lists(); Ok(()) }
                    "delete" if list.is_none() => { let v = self.main_value(o)?; self.call_method(&v, "Удалить", vec![])?; self.refresh_lists(); self.close_form(o, Value::Undefined, true).map(|_| ()) }
                    "copy" if list.is_none() => { let v = self.main_value(o)?; let r = self.get(&v, "ссылка")?; let Value::Ref(m, id) = r else { return no() }; if id == [0; 16] { return Err(t!("Сначала запишите объект").into()); } let s = RefCell::new(vec![]); struct_put(&s, "ЗначениеКопирования", r)?; self.new_object(m, Value::obj(Obj::Struct(s))) }
                    "showinlist" => { let Some(Value::Ref(m, _)) = self.basis(o) else { return Err(t!("Сначала запишите объект").into()) }; self.asks.borrow_mut().push(Ask::Link(self.link_to_list(m))); Ok(()) }
                    _ => match list { Some(t) => self.table_command(o, t, n, name), None => no() },
                }
            }
            ["form", "item", t, "standardcommand", n] => { let i = f.items.borrow().iter().position(|i| i.low == t && !i.gone); match i { Some(i) if f.items.borrow()[i].what == What::Table => self.table_command(o, i, n, name), Some(i) => self.field_command(o, i, n, name), _ => no() } }
            ["commonform", _, "standardcommand", "open"] => self.open_named(name.rsplitn(3, '.').last().unwrap_or(name), &Value::Undefined).and_then(|f| f.map_or(Ok(()), |f| self.show_form(&f).map(|_| ()))),
            [k, m, "standardcommand", n] => {
                let m = kind(k).and_then(|k| self.cfg.find(k, m)).ok_or_else(|| format!("Команда «{name}» не найдена"))?;
                match n { "createbasedon" | "generate" => self.make_in(o, m), "create" => self.new_object(m, Value::Undefined), "open" | "openlist" => self.open_named(&format!("{}.{}.{}", self.meta(m).kind.ru(), self.meta(m).name, if n == "open" { "Форма" } else { "ФормаСписка" }), &Value::Undefined).map(|_| ()), _ => no() }
            }
            [_, _, "command", _] | ["commoncommand", _] => self.act_named(o, name),
            // a button whose command is gone
            ["0"] => Ok(()),
            _ => no(),
        }
    }
    fn table_command(&self, o: &Rc<Obj>, t: usize, n: &str, name: &str) -> Res<()> {
        let f = form(o);
        let path = f.items.borrow()[t].path.clone();
        let row = f.items.borrow()[t].row;
        match n {
            "add" | "create" => self.add_row(o, t, false).map(|_| ()),
            "copy" => if row.is_some() { self.add_row(o, t, true).map(|_| ()) } else { Ok(()) },
            "delete" | "setdeletionmark" => self.drop_row(o, t),
            "createfolder" => {
                let Some(l) = self.list_of(o, t)? else { return Err(t!("Папка создаётся в списке").into()) };
                let Obj::List(l) = &*l else { return Ok(()) };
                let m = l.table.get().filter(|m| self.meta(*m).field("этогруппа").is_some()).ok_or("В этом списке нет папок")?;
                if refused(&self.fire(o, t, "beforeaddrow", vec![Self::item_value(o, t), Value::Bool(false), Value::Bool(false), Value::Ref(m, [0; 16]), Value::Bool(true)])?.split_off(1)) { return Ok(()) }
                let p = RefCell::new(vec![]);
                struct_put(&p, "ЭтоГруппа", Value::Bool(true))?;
                let (o, p) = (self.meta(m), Value::obj(Obj::Struct(p)));
                if !self.shown(&format!("{}.{}.ФормаГруппы", o.kind.ru(), o.name), p.clone())? { self.asks.borrow_mut().push(self.plain(m, p)) }
                Ok(())
            }
            "change" => { let r = self.current_ref(o, t)?; self.show_ref(&r) }
            "choose" => { let r = self.current_ref(o, t)?; self.chosen(o, r) }
            "refresh" => { if let Some(l) = self.list_of(o, t)? { if let Obj::List(l) = &*l { l.stale.set(true) } } Ok(()) }
            "dynamicliststandardsettings" => { let Some(s) = self.list_settings(o, t) else { return Ok(()) }; self.settle_list(o, t, s.start, &Default::default()).map_err(Into::into) }
            "post" | "undoposting" => self.post_rows(o, t, if n == "post" { "Проведение" } else { "ОтменаПроведения" }),
            "moveup" | "movedown" => {
                let (Some(r), c) = (row, self.count_rows(o, t)?) else { return Ok(()) };
                let to = if n == "moveup" { r.checked_sub(1) } else { Some(r + 1).filter(|x| *x < c) };
                if let Some(to) = to { self.call_method(&self.path_value(o, &path)?, "Сдвинуть", vec![Value::int(r as i64), Value::int(to as i64 - r as i64)])?; f.items.borrow_mut()[t].row = Some(to); self.touched(o, &path); }
                Ok(())
            }
            "sortlistasc" | "sortlistdesc" => self.sort_rows(o, t, n == "sortlistdesc"),
            "selectall" => { let n = self.count_rows(o, t)?.min(MANY); f.items.borrow_mut()[t].picks = (0..n).collect(); Ok(()) }
            "checkall" | "uncheckall" => self.check_all(o, t, n == "checkall"),
            "outputlist" => { let (sheet, title) = self.rows_sheet(o, t)?; self.asks.borrow_mut().push(Ask::Sheet { sheet, title, print: false }); Ok(()) }
            // what is typed is taken before any command
            "endedit" => self.end_row(o, t),
            _ => Err(format!("Команда «{name}» пока не поддерживается").into()),
        }
    }
    /// The standard commands an automatic bar has: name, heading. The first one is the main button.
    pub fn standard(&self, o: &Rc<Obj>) -> Vec<(&'static str, &'static str)> {
        let f = form(o);
        let r = match f.attrs.borrow().iter().find(|a| a.main).map(|a| a.holds) {
            Some(Holds::Object(m)) => match self.meta(m).kind { Kind::Report if self.composes(o) => vec![("Generate", t!("Сформировать"))], Kind::Document if self.posts(m) => vec![("PostAndClose", t!("Провести и закрыть")), ("Write", t!("Записать")), ("Post", t!("Провести"))], k if k.stored() => vec![("WriteAndClose", t!("Записать и закрыть")), ("Write", t!("Записать"))], _ => vec![] },
            Some(Holds::Record(_) | Holds::Set(_) | Holds::Constants) => vec![("WriteAndClose", t!("Записать и закрыть")), ("Write", t!("Записать"))],
            Some(Holds::List) if f.choosing.get() => vec![("Choose", t!("Выбрать")), ("Create", t!("Создать"))],
            Some(Holds::List) => vec![("Create", t!("Создать"))],
            _ => vec![],
        };
        let bans = &f.items.borrow()[0].bans;
        r.into_iter().filter(|c| !bans.contains(&c.0.to_lowercase()) && !self.on_form(o, c.0)).collect()
    }
    /// Commands that are not on the bar: they wait under «Ещё». None of them needs a thing that is not there, or a right that is not given.
    pub fn more(&self, o: &Rc<Obj>) -> Vec<(&'static str, &'static str)> {
        let set = self.main_list(o).filter(|t| self.allows(o, *t, "listsettings") && !self.on_form(o, "ListSettings")).map(|_| ("ListSettings", t!("Настроить список…")));
        let Some(Value::Ref(m, _)) = self.basis(o).filter(|_| !form(o).choosing.get()) else { return set.into_iter().collect() };
        let (own, doc) = (self.main_value(o).ok(), self.posts(m));
        // a row of a list is not read for the sake of a word
        let on = |n: &str| own.as_ref().map(|v| matches!(self.get(v, n), Ok(Value::Bool(true))));
        let mut all = vec![];
        if self.can("insert", m) { all.push(("Copy", t!("Скопировать"))) }
        if own.is_some() { all.push(("Reread", t!("Перечитать"))) } else { all.push(("Refresh", t!("Обновить"))) }
        if self.can("update", m) {
            if doc && own.is_none() && self.can("posting", m) { all.push(("Post", t!("Провести"))) }
            if doc && on("проведен") != Some(false) && self.can("undoposting", m) { all.push(("UndoPosting", t!("Отменить проведение"))) }
            all.push(("SetDeletionMark", match on("пометкаудаления") { Some(true) => t!("Снять пометку удаления"), Some(false) => t!("Пометить на удаление"), None => t!("Пометка удаления") }));
        }
        let bans = &form(o).items.borrow()[0].bans;
        all.retain(|c| !bans.contains(&c.0.to_lowercase()) && !self.on_form(o, c.0));
        all.extend(set);
        all
    }
    pub fn main_value(&self, o: &Rc<Obj>) -> Res { let f = form(o); let i = f.attrs.borrow().iter().position(|a| a.main && a.holds != Holds::List); i.map(|i| f.values.borrow()[i].clone()).ok_or_else(|| "У формы нет основного реквизита".into()) }
    /// Writes the main attribute with all the events; false: refused, messages say why.
    pub fn write_form(&self, o: &Rc<Obj>, mode: Option<&str>) -> Res<bool> { self.write_with(o, mode, None) }
    /// `given`: the structure a module gave to `Записать`; the handlers get the same one with all that is in it.
    fn write_with(&self, o: &Rc<Obj>, mode: Option<&str>, given: Option<Rc<Obj>>) -> Res<bool> {
        let f = form(o);
        let v = self.main_value(o)?;
        let Value::Obj(x) = &v else { return Err("Нечего записывать".into()) };
        let doc = matches!(&**x, Obj::Data(d) if self.meta(d.meta).kind == Kind::Document);
        let mode = if doc { Some(mode.unwrap_or("Запись")) } else { None };
        let how = mode.map(|m| Value::Sys("РежимЗаписиДокумента".into(), m.into()));
        let p = given.unwrap_or_else(|| Rc::new(Obj::Struct(Default::default())));
        let all = p.clone();
        let Obj::Struct(p) = &*p else { return Err("Нужна структура с параметрами записи".into()) };
        if let Some(m) = &how { struct_put(&p, "РежимЗаписи", m.clone())?; struct_put(&p, "WriteMode", m.clone())?; }
        // the handlers know how the document will be posted; its moment comes when it is written
        let post = (mode == Some("Проведение")).then(crate::live::by_date);
        if let (Some(_), Obj::Data(d)) = (&post, &**x) { let m = self.meta(d.meta); if let Value::Date(t) = self.get(&v, "дата")? { let how = self.mode_by_date(m, t)?; struct_put(&p, "РежимПроведения", how.clone())?; struct_put(&p, "PostingMode", how)?; } }
        let p = Value::Obj(all);
        if refused(&self.fire(o, 0, "beforewrite", vec![Value::Bool(false), p.clone()])?) { return Ok(false); }
        // a document that is only saved may be unfinished
        if (!doc || mode == Some("Проведение")) && !self.check_form(o)? { return Ok(false); }
        let new = if let Obj::Data(d) = &**x { d.is_new.get() } else { false };
        let mut no = false;
        let r = self.atomic(|| {
            if refused(&self.fire(o, 0, "beforewriteatserver", vec![Value::Bool(false), v.clone(), p.clone()])?) { no = true; return Err("".into()); }
            match &**x {
                Obj::Data(_) => self.write_data(x, how.clone(), post.clone())?,
                Obj::RecordManager(r) => self.write_record(r, true)?,
                Obj::RecordSet(_) => self.write_set(x, true)?,
                Obj::Struct(s) => for n in s.borrow().iter() { if let Some(c) = self.cfg.find(Kind::Constant, &n.low) { if !self.constant_shown(c)?.eq(&n.value) { let d = self.new_data(c, None)?; self.set(&Value::Obj(d.clone()), "значение", n.value.clone())?; self.write_data(&d, None, None)?; } } },
                _ => return Err("Этот реквизит формы нельзя записать".into()),
            }
            if refused(&self.fire(o, 0, "onwriteatserver", vec![Value::Bool(false), v.clone(), p.clone()])?) { no = true; return Err("".into()); }
            Ok(())
        });
        if r.is_err() { if let (Obj::Data(d), true) = (&**x, new) { d.is_new.set(true); } }
        if no { return Ok(false); }
        r?;
        f.dirty.set(false);
        self.refresh_lists();
        self.fire(o, 0, "afterwriteatserver", vec![v.clone(), p.clone()])?;
        self.fire(o, 0, "afterwrite", vec![p])?;
        Ok(true)
    }
    /// `ОткрытьФорму`: a form that is created and shown; an object without a form goes to the window.
    pub fn open_named(&self, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        let (found, params) = self.which_form(name, params)?;
        let params = &params;
        if let Found::Plain(m, which) = found {
            // what the window has no list of its own for, and any register with a filter
            let (kind, filtered) = (self.meta(m).kind, ["отбор", "filter"].iter().any(|name| self.get(params, name).is_ok_and(|v| !matches!(v, Value::Undefined))));
            if matches!(which, 1 | 2) && (kind.listed_by_form() || kind.register() && filtered) { return self.made_form(m, which, name, params) }
            let key = if let Value::Obj(p) = params { self.get(&Value::Obj(p.clone()), "ключ").or_else(|_| self.get(params, "key")).ok() } else { None };
            self.asks.borrow_mut().push(match (which, key) { (0 | 3, Some(Value::Ref(m, id))) => Ask::Object(m, Some(id).filter(|i| *i != [0; 16])), (0 | 3, _) if self.meta(m).kind.stored() => self.plain(m, params.clone()), _ => Ask::Section(m) });
            return Ok(None);
        }
        Ok(self.form_from(found, name, params)?.flatten())
    }

    // ---- for drawing
    pub fn show_text(&self, o: &Rc<Obj>, item: usize, row: Option<usize>) -> String {
        let (mut f, what) = { let i = &form(o).items.borrow()[item]; (i.format.clone(), i.what) };
        let v = match self.show_value(o, item, row) { Ok(v) => v, Err(_) => return String::new() };
        // a field with a list of values is read as the list says it
        if matches!(what, What::Input | What::Radio) { if let Some(t) = self.choice_list(o, item).into_iter().find(|c| c.0.eq(&v)).map(|c| c.1).filter(|t| !t.is_empty()) { return t } }
        if let Some(r) = self.item_field(o, item).and_then(|f| f.0.rule) {
            if r.secret == Some(true) { return "•".repeat(v.text().chars().count().min(12)) }
            if f.is_empty() && what != What::Table { f = r.format.clone() }
        }
        if f.is_empty() {
            if let (Value::Ref(m, id), Some(r)) = (&v, row) { if let Some(t) = self.list_text(o, item, r, (*m, *id)) { return t } }
            // the type of its field says how many digits a number has
            let ty = if matches!(v, Value::Num(_) | Value::Date(_)) { let p = form(o).items.borrow()[item].path.clone(); self.path_field(o, &p).map(|f| f.0.ty) } else { None };
            crate::ui::show_field(self, &v, &ty.unwrap_or_default())
        } else { self.format(&v, &f).map(|v| v.text()).unwrap_or_default() }
    }
    /// The text of a reference in a list: those of the whole page are asked for at once. `None`: it is not in a list.
    fn list_text(&self, o: &Rc<Obj>, item: usize, row: usize, key: (usize, [u8; 16])) -> Option<String> {
        // values of an enumeration have no table: their texts are in the configuration
        if key.1 == [0; 16] || self.meta(key.0).kind.listed() && !self.has_own_text(key.0) { return None }
        let t = self.table_of(o, item)?;
        let l = self.list_of(o, t).ok()??;
        let Obj::List(l) = &*l else { return None };
        if let Some(t) = l.texts.borrow().get(&key) { return Some(t.clone()) }
        let from = row / PAGE * PAGE;
        let page: Vec<Value> = (from..(from + PAGE).min(l.count.get())).filter_map(|r| self.show_value(o, item, Some(r)).ok()).collect();
        // a text that is not given is not asked for again at every turn of the wheel
        let new = self.texts_of(page.iter()).unwrap_or_default();
        let mut all = l.texts.borrow_mut();
        if all.len() > SLOW { all.clear() }
        all.extend(new);
        Some(all.entry(key).or_default().clone())
    }
    /// The heading of an element: its own, else of its data or its command.
    pub fn title_of(&self, o: &Rc<Obj>, item: usize) -> String {
        let f = form(o);
        let i = f.items.borrow()[item].clone();
        if !i.title.is_empty() { return i.title; }
        if i.what == What::Button {
            let low = i.command.to_lowercase();
            let last = low.rsplit('.').next().unwrap_or("");
            if low.starts_with("form.command.") { return f.commands.borrow().iter().find(|c| c.low == last).map(|c| if c.title.is_empty() { crate::ui::label(&c.name) } else { c.title.clone() }).unwrap_or(i.name); }
            const T: [(&str, &str); 40] = words!([("listsettings", "Настроить список…"), ("dynamicliststandardsettings", "Стандартные настройки"), ("selectall", "Выделить всё"), ("copytoclipboard", "Копировать в буфер"), ("outputlist", "Вывести список"), ("cancelsearch", "Отменить поиск"), ("findbycurrentvalue", "Найти по текущему значению"), ("checkall", "Установить флажки"), ("uncheckall", "Снять флажки"), ("showinlist", "Показать в списке"), ("open", "Открыть"), ("clear", "Очистить"), ("createbasedon", "Создать на основании"), ("generate", "Создать на основании"), ("createfolder", "Создать папку"), ("write", "Записать"), ("writeandclose", "Записать и закрыть"), ("post", "Провести"), ("postandclose", "Провести и закрыть"), ("undoposting", "Отменить проведение"), ("close", "Закрыть"), ("cancel", "Отмена"), ("reread", "Перечитать"), ("setdeletionmark", "Пометить на удаление"), ("delete", "Удалить"), ("copy", "Скопировать"), ("create", "Создать"), ("change", "Изменить"), ("choose", "Выбрать"), ("refresh", "Обновить"), ("add", "Добавить"), ("moveup", "Вверх"), ("movedown", "Вниз"), ("ok", "ОК"), ("yes", "Да"), ("no", "Нет"), ("print", "Печать"), ("find", "Найти"), ("sortlistasc", "По возрастанию"), ("sortlistdesc", "По убыванию")]);
            if low.contains("standardcommand") { if let Some(t) = T.iter().find(|t| t.0 == last).filter(|_| !matches!(last, "create" | "open") || low.starts_with("form")) { return crate::tr::tr(t.1).into(); } }
            // a command of the configuration has a title of its own
            if let Some(a) = self.cfg.actions.iter().find(|a| a.path == low) { if !a.title.is_empty() { return a.title.clone() } }
            let mut p = low.split('.');
            if let Some(m) = p.next().and_then(kind).and_then(|k| self.cfg.find(k, p.next()?)) { return if low.contains(".standardcommand.") { crate::ui::title(self, m) } else { crate::ui::label(i.command.rsplit('.').next().unwrap_or("")) }; }
            return crate::ui::label(&i.name);
        }
        if !i.path.is_empty() { if let Some((x, _)) = self.path_field(o, &i.path) { return x.label(); } }
        if i.field() || i.what == What::Table { crate::ui::label(&i.name) } else { String::new() }
    }
    /// `ПредставлениеОбъекта`: how one of them is called.
    fn one_title(&self, m: usize) -> String { self.get(&self.meta_value(m), "представлениеобъекта").and_then(|v| self.text(&v)).ok().filter(|t| !t.is_empty()).unwrap_or_else(|| crate::ui::title(self, m)) }
    /// The heading of a document or an item without the words that are the same for all of its kind: they give way to its number when
    /// there is no place for both.
    pub fn form_title_short(&self, o: &Rc<Obj>) -> String {
        let full = self.form_title(o);
        let own = form(o).items.borrow()[0].title.clone();
        let Ok(Value::Obj(main)) = self.main_value(o) else { return full };
        let Obj::Data(data) = &*main else { return full };
        if data.is_new.get() { return full }
        let kind = crate::ui::title(self, data.meta);
        let without = |text: &str, words: &str| if words.is_empty() { None } else { text.strip_prefix(words).map(|rest| rest.trim_start_matches(':').trim_start().to_string()).filter(|rest| !rest.is_empty()) };
        let named = without(&full, &own).unwrap_or_else(|| full.clone());
        without(&named, &kind).unwrap_or(named)
    }
    /// The heading of the window of a form.
    pub fn form_title(&self, o: &Rc<Obj>) -> String {
        let f = form(o);
        let own = f.items.borrow()[0].title.clone();
        // without `АвтоЗаголовок` the form is called just as it says
        if !own.is_empty() && matches!(self.form_more(f, "автозаголовок"), Some(Value::Bool(false))) { return own }
        if let Ok(Value::Obj(x)) = self.main_value(o) { if let Obj::Data(d) = &*x { if self.meta(d.meta).kind.stored() {
            if self.drawn.get() { return if own.is_empty() { self.one_title(d.meta) } else { own } }
            if d.is_new.get() { return format!("{} {}", if own.is_empty() { self.one_title(d.meta) } else { own }, t!("(создание)")); }
            let t = self.text(&Value::Ref(d.meta, d.id.get())).unwrap_or_default();
            return if own.is_empty() { t } else { format!("{own}: {t}") };
        } } }
        if !own.is_empty() { return own; }
        // a form beside the main ones of its object says what it is by itself
        let main = f.def.meta.is_none_or(|m| self.meta(m).forms.iter().any(|x| f.def.name.rsplit('.').next().is_some_and(|n| n.eq_ignore_ascii_case(x))));
        let list = f.attrs.borrow().iter().any(|a| a.main && a.holds == Holds::List);
        if !f.def.title.is_empty() && !list && (!main || f.def.meta.is_none()) { return f.def.title.clone() }
        f.def.meta.map_or_else(|| crate::ui::label(f.def.name.rsplit('.').next().unwrap_or("")), |m| crate::ui::title(self, m))
    }
    /// Whether a person can change what an element shows.
    pub fn editable(&self, o: &Rc<Obj>, item: usize) -> bool {
        let i = form(o).items.borrow();
        let mut k = item;
        loop { if i[k].read_only || !i[k].enabled { return false; } if k == 0 { break } k = i[k].parent }
        let path = i[item].path.clone();
        drop(i);
        // a value that has no field of its own is taken from the list that the module gives
        self.path_field(o, &path).is_some_and(|f| f.1) || !self.choice_list(o, item).is_empty()
    }
    /// The button beside a field: the module chooses, else the form of choice of the type.
    /// False: there is no form for it, a person chooses in the list.
    pub fn start_choice(&self, o: &Rc<Obj>, item: usize) -> Res<bool> {
        let me = Self::item_value(o, item);
        let a = self.fire(o, item, "startchoice", vec![me.clone(), Value::Undefined, Value::Bool(true)])?;
        if !matches!(a[2], Value::Bool(true)) { return Ok(true); }
        let path = form(o).items.borrow()[item].path.clone();
        let Some((x, _)) = self.path_field(o, &path) else { return Ok(true) };
        let [m] = x.ty.refs[..] else { return Ok(true) };
        let m = self.meta(m);
        let p = RefCell::new(vec![]);
        struct_put(&p, "РежимВыбора", Value::Bool(true))?;
        // what the field asks for is the filter of the form
        let row = self.table_of(o, item).and_then(|t| form(o).items.borrow()[t].row);
        let x = self.item_field(o, item).map_or(x, |x| x.0);
        let only = RefCell::new(vec![]);
        for (n, v) in self.item_wish(o, item, row, &x).filter { if let (Some(f), [v]) = (m.fields.iter().find(|f| f.low == n), &v[..]) { struct_put(&only, &f.name, v.clone())? } }
        if !only.borrow().is_empty() { struct_put(&p, "Отбор", Value::obj(Obj::Struct(only)))? }
        if let Some(f) = self.open_named(&format!("{}.{}.ФормаВыбора", m.kind.ru(), m.name), &Value::obj(Obj::Struct(p)))? { *form(&f).owner.borrow_mut() = me; self.show_form(&f)?; return Ok(true) }
        Ok(false)
    }

    // ---- lists
    /// Reads the list when it is stale or its filter, text or parameters are not what was read.
    fn read_list(&self, l: &List) -> Res<()> {
        if self.drawn.get() { return Ok(()) }
        let (query, params) = self.list_query(l)?;
        let same = { let (q, p) = &*l.asked.borrow(); *q == query && p.len() == params.len() && p.iter().zip(&params).all(|(a, b)| a.low == b.low && a.value.eq(&b.value)) };
        if same && !l.stale.get() { return Ok(()) }
        // a list that failed is not remembered: the error is seen until its cause is gone
        l.stale.set(true);
        let p = Rc::new(Obj::Struct(RefCell::new(params.clone())));
        let (r, part) = match self.leniently(|| self.piece(&query, &p, Window::Rows(0, PAGE as u64))) {
            Ok(r) => r,
            // the query of the list may not select the field of the usual order
            Err(_) if l.unordered.get() < 2 => { l.unordered.set(l.unordered.get() + 1); return self.read_list(l); }
            Err(x) => return Err(x),
        };
        // the first rows come at once; how many there are is asked only when these are not all
        let count = if part && r.rows.len() == PAGE { let (n, y) = self.leniently(|| self.piece(&query, &p, Window::Count))?; match n.rows.first().map(|r| &r[0]) { Some(Value::Num(k)) if y => usize::try_from(*k).unwrap_or(0), _ => n.rows.len() } } else { r.rows.len() };
        l.count.set(count);
        l.more.borrow_mut().clear();
        l.texts.borrow_mut().clear();
        l.slow.set(false);
        *l.rows.borrow_mut() = Rc::new(r);
        *l.asked.borrow_mut() = (query, params);
        l.stale.set(false);
        l.turn.set(l.turn.get() + 1);
        Ok(())
    }
    /// A row of a list by its number: its page is read when it is not here yet.
    pub(crate) fn list_row(&self, l: &List, k: usize) -> Res<Option<Vec<Value>>> {
        if let Some(r) = l.rows.borrow().rows.get(k) { return Ok(Some(r.clone())) }
        if k >= l.count.get() { return Ok(None) }
        let (n, at) = (k / PAGE, k % PAGE);
        if let Some(p) = l.more.borrow().get(&n) { return Ok(p.rows.get(at).cloned()) }
        let (query, params) = l.asked.borrow().clone();
        let p = Rc::new(Obj::Struct(RefCell::new(params)));
        // no index helps this order: one long reading is better than a slow one at every turn of the wheel
        if l.slow.get() && l.count.get() <= SLOW {
            let r = self.leniently(|| self.query(&query, &p))?.into_iter().next_back().unwrap_or_default();
            l.count.set(r.rows.len());
            *l.rows.borrow_mut() = Rc::new(r);
            l.more.borrow_mut().clear();
            return Ok(l.rows.borrow().rows.get(k).cloned());
        }
        let t = Instant::now();
        let r = self.leniently(|| self.piece(&query, &p, Window::Rows((n * PAGE) as u64, PAGE as u64)))?.0;
        if t.elapsed() > Duration::from_millis(100) { l.slow.set(true) }
        let row = r.rows.get(at).cloned();
        let mut more = l.more.borrow_mut();
        // those far from here are not needed soon
        if more.len() >= 40 { let far = more.keys().copied().max_by_key(|x| x.abs_diff(n)); if let Some(x) = far { more.remove(&x); } }
        more.insert(n, Rc::new(r));
        Ok(row)
    }
    /// The number of a row that is already read, by its reference.
    fn list_at(&self, l: &List, v: &Value) -> Option<usize> {
        let first = l.rows.borrow();
        let c = list_col(&first, "ссылка")?;
        let find = |r: &Rows| r.rows.iter().position(|r| r[c].eq(v));
        find(&first).or_else(|| l.more.borrow().iter().find_map(|(n, r)| find(r).map(|k| n * PAGE + k)))
    }
    fn list_query(&self, l: &List) -> Res<(String, Vec<Named>)> { self.list_asks(l, None, true) }
    /// A question about all the rows: `what` is chosen from them. `narrow`: only from those the person has left.
    pub(crate) fn list_whole(&self, l: &List, what: &str, narrow: bool) -> Res<(String, Vec<Named>)> { self.list_asks(l, Some(what), narrow) }
    fn list_asks(&self, l: &List, whole: Option<&str>, narrow: bool) -> Res<(String, Vec<Named>)> {
        let mut params: Vec<Named> = vec![];
        let put = |p: &mut Vec<Named>, n: &str, v: Value| p.push(Named { name: n.into(), low: n.to_lowercase().into(), value: v });
        for x in crate::dcs::part_of(&l.params).map(|p| p.list()).unwrap_or_default() { if let Some(x) = crate::dcs::part_of(&x).filter(|x| x.used()) { put(&mut params, &x.str("параметр"), x.at("значение")) } }
        let Asked { text, mut cond } = self.list_asked(l, if narrow { self.set_parts(l) } else { vec![] }, &mut params)?;
        // a parameter nobody has set is empty
        for n in text.split('&').skip(1).map(|t| t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>()) { if !params.iter().any(|p| *p.low == n.to_lowercase()) { put(&mut params, &n, Value::Undefined) } }
        let find = l.find.borrow();
        if narrow { cond.extend(self.bar_conditions(l, &mut params)); }
        if narrow && !find.is_empty() {
            let rows = l.rows.borrow();
            let (c, p) = crate::ui::sought(&self.cfg, rows.cols.iter().map(|c| (format!("Т.{}", c.0), &c.1)), &find);
            cond.push(c);
            params.extend(p);
        }
        let filter = if cond.is_empty() { String::new() } else { format!(" ГДЕ {}", cond.join(" И ")) };
        let order = |d: Vec<String>| if d.is_empty() { String::new() } else { format!(" УПОРЯДОЧИТЬ ПО {}", d.join(", ")) };
        let at = self.order_of_list(l);
        // a field that the query does not have orders nothing
        let mut by: Vec<String> = Interp::list_order(l).iter().filter_map(|(f, d)| Some(format!("{}{}", at.path(f)?, if *d { " УБЫВ" } else { "" }))).collect();
        if let Some(down) = l.bar.borrow().by_calc.filter(|_| l.bar.borrow().calc.is_some()) { by = vec![format!("{}{}", Interp::list_by(l, crate::feed::CALC), if down { " УБЫВ" } else { "" })] }
        if whole.is_some() { by.clear() }
        let groups: Vec<String> = if whole.is_some() || l.unordered.get() > 1 { vec![] } else { self.list_levels(l).iter().flat_map(|g| g.order().collect::<Vec<_>>()).map(|(t, d)| format!("{t}{}", if d { " УБЫВ" } else { "" })).collect() };
        // nobody has said how: the newest first, because only the first rows are read, and names by the alphabet or by the code they are shown by
        if whole.is_none() && by.is_empty() && l.unordered.get() < 2 && (order_at(&text).is_none() || !groups.is_empty()) { if let Some(m) = l.table.get().map(|t| self.meta(t)) { let named = if m.by_code { ("код", "Код", "") } else { ("наименование", "Наименование", "") }; by.extend([("дата", "Дата", " УБЫВ"), ("период", "Период", " УБЫВ"), named].iter().find(|x| m.field(x.0).is_some()).and_then(|x| Some(at.column(x.1)? + x.2))) } }
        if !groups.is_empty() { let mut seen = std::collections::HashSet::new(); by = groups.into_iter().chain(by).filter(|b| seen.insert(b.trim_end_matches(" УБЫВ").to_string())).collect() }
        // rows that are equal in this keep one order, or a row could be on two pages
        if l.unordered.get() == 0 { if let (Some(m), Some(last)) = (l.table.get().map(|t| self.meta(t)), by.last().cloned()) { for n in ["ссылка", "регистратор", "номерстроки"] { if let Some(x) = m.fields.iter().find(|x| x.low == n) { let Some(x) = at.column(&x.name) else { continue }; if !by.iter().any(|b| b.trim_end_matches(" УБЫВ") == x) { by.push(format!("{x}{}", if last.ends_with(" УБЫВ") { " УБЫВ" } else { "" })) } } } } }
        let query = if text.trim().is_empty() {
            let m = self.meta(l.table.get().ok_or("У динамического списка нет основной таблицы")?);
            let f = whole.map_or_else(|| m.fields.iter().filter(|f| f.role != Role::Sub).map(|f| format!("Т.{0} КАК {0}", f.name)).collect::<Vec<_>>().join(", "), Into::into);
            format!("ВЫБРАТЬ {f} ИЗ {}.{} КАК Т{filter}{}", m.kind.ru(), m.name, order(by))
        } else {
            let (before, last) = text.trim().trim_end_matches(';').rsplit_once(';').map_or(("", text.trim().trim_end_matches(';')), |x| x);
            let at = order_at(last);
            if whole.is_none() && filter.is_empty() && by.is_empty() { text.clone() } else { format!("{before}{}ВЫБРАТЬ {} ИЗ ({}) КАК Т{filter}{}", if before.is_empty() { "" } else { ";" }, whole.unwrap_or("*"), &last[..at.unwrap_or(last.len())], order(by)) }
        };
        Ok((query, params))
    }

    // ---- the language
    pub(crate) fn form_prop(&self, o: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let f = form(o);
        if let Some(i) = f.attrs.borrow().iter().position(|a| a.low == low) { return Ok(Some(f.values.borrow()[i].clone())); }
        let root = |g: &dyn Fn(&Item) -> Value| g(&f.items.borrow()[0]);
        Ok(Some(match low {
            "элементы" | "items" => Value::obj(Obj::Items(o.clone())),
            "параметры" | "parameters" => Value::Obj(f.params.clone()),
            "команды" | "commands" => Value::obj(Obj::Commands(o.clone())),
            "этаформа" | "thisform" | "этотобъект" | "thisobject" => Value::Obj(o.clone()),
            "заголовок" | "title" => root(&|i| Value::str(&i.title)),
            "модифицированность" | "modified" => Value::Bool(f.dirty.get()),
            "толькопросмотр" | "readonly" => root(&|i| Value::Bool(i.read_only)),
            "доступность" | "enabled" => root(&|i| Value::Bool(i.enabled)),
            "режимвыбора" | "choicemode" => Value::Bool(f.choosing.get()),
            "имяформы" | "formname" => Value::str(&f.def.name),
            "владелецформы" | "formowner" => f.owner.borrow().clone(),
            "закрыватьпривыборе" | "closeonchoice" => self.get(&Value::Obj(f.params.clone()), "закрыватьпривыборе")?,
            "текущийэлемент" | "currentitem" => self.stands_on(o).map_or(Value::Undefined, |i| Self::item_value(o, i)),
            "уникальныйидентификатор" | "uuid" => crate::meta::uuid(&f.id).map_or_else(|| Value::str(&f.id), |u| crate::value::uuid(&u)),
            "навигационнаяссылка" | "url" => Value::str(&self.form_link(o).unwrap_or_default()),
            "описаниеоповещенияозакрытии" | "onclosenotifydescription" => f.notify.borrow().clone(),
            "команднаяпанель" | "commandbar" => return self.item_more(o, 0, "команднаяпанель"),
            _ => return Ok(self.form_more(f, low)),
        }))
    }
    pub(crate) fn form_set(&self, o: &Rc<Obj>, low: &str, v: Value) -> Res<()> {
        let f = form(o);
        let i = f.attrs.borrow().iter().position(|a| a.low == low).map(|i| (i, f.attrs.borrow()[i].ty.clone(), f.attrs.borrow()[i].holds));
        if let Some((i, ty, h)) = i { let v = if h == Holds::Value { db::fit(&ty, &v) } else { v }; let v = self.never_empty(&f.attrs.borrow()[i], v)?; f.values.borrow_mut()[i] = v.clone(); let a = f.attrs.borrow()[i].clone(); return if a.sub.is_empty() { Ok(()) } else { self.dressed(&a, &v) }; }
        match low {
            "заголовок" | "title" => { let t = self.text(&v)?; f.items.borrow_mut()[0].title = t }
            "модифицированность" | "modified" => f.dirty.set(truth(&v)?),
            "толькопросмотр" | "readonly" => f.items.borrow_mut()[0].read_only = truth(&v)?,
            "доступность" | "enabled" => f.items.borrow_mut()[0].enabled = truth(&v)?,
            "режимвыбора" | "choicemode" => f.choosing.set(truth(&v)?),
            "закрыватьпривыборе" | "closeonchoice" => self.set(&Value::Obj(f.params.clone()), "закрыватьпривыборе", v)?,
            "текущийэлемент" | "currentitem" => if let Value::Obj(x) = &v { if let Obj::Item(_, i) = &**x { f.current.set(Some(*i)) } },
            "описаниеоповещенияозакрытии" | "onclosenotifydescription" => *f.notify.borrow_mut() = v,
            "владелецформы" | "formowner" => *f.owner.borrow_mut() = v,
            _ if self.form_more_set(f, low, &v) => {}
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        Ok(())
    }
    pub(crate) fn form_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let f = form(o);
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).cloned().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Ok(Some(match low {
            "показатьвыборизменю" | "showchoosefrommenu" | "показатьвыборизсписка" | "showchoosefromlist" => self.pieces(low, a)?,
            "закрыть" | "close" => { self.close_form(o, arg(0).cloned().unwrap_or(Value::Undefined), false)?; Value::Undefined }
            "открыть" | "open" => { self.show_form(o)?; Value::Undefined }
            "заблокироватьданныеформыдляредактирования" | "lockformdataforedit" | "разблокироватьданныеформыдляредактирования" | "unlockformdataforedit" => { self.hold_form(o, low.starts_with(['з', 'l']))?; Value::Undefined }
            "получитьфункциональнуюопциюформы" | "getformfunctionaloption" => self.builtin("получитьфункциональнуюопцию", &mut a.to_vec()).unwrap_or(Ok(Value::Undefined))?,
            "установитьтекущийвариант" | "setcurrentvariant" => { self.turn_variant(o, &self.text(&need(0)?)?)?; Value::Undefined }
            "создатьэлементыформыпользовательскихнастроек" | "createusersettingsformitems" => { let g = arg(0).and_then(|v| if let Value::Obj(x) = v { if let Obj::Item(_, k) = &**x { Some(*k) } else { None } } else { None }); let mode = match arg(1) { Some(Value::Sys(_, m)) => m.to_string(), _ => "Все".into() }; self.make_setting_items(o, g, &mode)?; Value::Undefined }
            "установитьтекущиепользовательскиенастройки" | "setcurrentusersettings" => { self.turn_user_settings(o, &self.text(&need(0)?)?)?; Value::Undefined }
            "открыта" | "isopen" => Value::Bool(f.open.get()),
            "записать" | "write" => {
                let mode = match arg(0) { Some(Value::Obj(s)) if matches!(&**s, Obj::Struct(_)) => match self.get(&Value::Obj(s.clone()), "режимзаписи").or_else(|_| self.get(&Value::Obj(s.clone()), "writemode")) { Ok(Value::Sys(_, m)) => Some(m.to_string()), _ => None }, _ => None };
                Value::Bool(self.write_with(o, mode.as_deref(), arg(0).and_then(|v| if let Value::Obj(s) = v { matches!(&**s, Obj::Struct(_)).then(|| s.clone()) } else { None }))?)
            }
            "прочитать" | "read" => { let v = self.main_value(o)?; self.call_method(&v, "Прочитать", vec![])?; f.dirty.set(false); self.fire(o, 0, "onreadatserver", vec![v])?; Value::Undefined }
            "проверитьзаполнение" | "checkfilling" => Value::Bool(self.check_form(o)?),
            "реквизитформывзначение" | "formattributetovalue" => { let v = self.path_value(o, &self.text(&need(0)?)?.to_lowercase())?; self.apart(v)? }
            "данныеформывзначение" | "formdatatovalue" => { let v = need(0)?; self.apart(v)? }
            "значениевреквизитформы" | "valuetoformattribute" => {
                let (v, path) = (need(0)?, self.text(&need(1)?)?.to_lowercase());
                self.put_data(o, &path, v)?;
                Value::Undefined
            }
            "отключитьотметкунезаполненного" | "disablemarkincomplete" => Value::Undefined,
            // the report of the form goes into its document
            "скомпоноватьрезультат" | "composeresult" => { self.compose_in(o)?; Value::Undefined }
            "значениевданныеформы" | "valuetoformdata" | "копироватьданныеформы" | "copyformdata" => { self.copy_data(&need(0)?, &need(1)?)?; Value::Undefined }
            "оповеститьовыборе" | "notifychoice" => { self.chosen(o, need(0)?)?; Value::Undefined }
            "обновитьотображениеданных" | "refreshdatarepresentation" | "активизировать" | "activate" => Value::Undefined,
            "установитьдействие" | "setaction" => { self.set_action(o, 0, &need(0)?, arg(1))?; Value::Undefined }
            "получитьдействие" | "getaction" => { let e = event_name(&self.text(&need(0)?)?); Value::str(f.items.borrow()[0].event(&e).unwrap_or("")) }
            "изменитьреквизиты" | "changeattributes" => { self.change_attrs(o, arg(0), arg(1))?; Value::Undefined }
            "подключитьобработчикожидания" | "attachidlehandler" => {
                let (n, s) = (self.text(&need(0)?)?, crate::interp::num(&need(1)?)?);
                let once = arg(2).map_or(Ok(false), truth)?;
                if !f.def.module.as_ref().is_some_and(|m| m.method(&n.to_lowercase()).is_some()) { return Err(format!("ПодключитьОбработчикОжидания: в модуле формы нет процедуры «{n}»").into()); }
                if s <= Decimal::ZERO { return Err("ПодключитьОбработчикОжидания: интервал должен быть больше нуля".into()); }
                // as on the platform: a tenth of a second for one time, a second for a handler that repeats
                let every = Duration::from_secs_f64(rust_decimal::prelude::ToPrimitive::to_f64(&s).unwrap_or(1.0).clamp(if once { 0.1 } else { 1.0 }, 1e9));
                let mut w = f.waits.borrow_mut();
                w.retain(|w| w.method != n.to_lowercase());
                w.push(Wait { method: n.to_lowercase(), every, once, next: Instant::now() + every });
                Value::Undefined
            }
            "отключитьобработчикожидания" | "detachidlehandler" => { let n = self.text(&need(0)?)?.to_lowercase(); f.waits.borrow_mut().retain(|w| w.method != n); Value::Undefined }
            "получитьреквизиты" | "getattributes" => { let p = arg(0).map_or(Ok(String::new()), |v| self.text(v))?; self.form_attrs(o, &p)? }
            "установитьпараметрыфункциональныхопцийформы" | "setformfunctionaloptionparameters" => { need(0)?; Value::Undefined },
            _ => match f.def.module.clone().filter(|m| m.method(low).is_some_and(|x| x.export)) { Some(m) => return self.call_module(m, low, &mut a.to_vec(), Some(o.clone())).map(Some), None => return Ok(None) },
        }))
    }
    fn put_data(&self, o: &Rc<Obj>, path: &str, v: Value) -> Res<()> {
        let old = self.path_value(o, path)?;
        if matches!((&old, &v), (Value::Obj(a), Value::Obj(b)) if !Rc::ptr_eq(a, b) && matches!((&**a, &**b), (Obj::Table(_) | Obj::RecordSet(_), _) | (Obj::Tree(_), Obj::Tree(_)))) { return self.copy_data(&v, &old); }
        if !path.contains('.') { return self.form_set(o, path, v); }
        Ok(())
    }
    /// Rows go into the columns that are there.
    /// What a common module does with data of a form; a form has the same as its methods.
    pub(crate) fn form_data(&self, low: &str, a: &[Value]) -> Option<Res> {
        let need = |i: usize| a.get(i).ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Some(match low {
            "значениевданныеформы" | "valuetoformdata" | "копироватьданныеформы" | "copyformdata" => need(0).and_then(|x| Ok((x, need(1)?))).and_then(|(x, y)| self.copy_data(x, y)).map(|_| Value::Undefined),
            "данныеформывзначение" | "formdatatovalue" => need(0).and_then(|v| self.apart(v.clone())),
            _ => return None,
        })
    }
    /// A value of its own: rows a module changes in it are not those of the form.
    fn apart(&self, v: Value) -> Res { match &v { Value::Obj(x) if matches!(&**x, Obj::Table(_) | Obj::Tree(_)) => self.call_method(&v, "Скопировать", vec![]), _ => Ok(v) } }
    fn copy_data(&self, from: &Value, to: &Value) -> Res<()> {
        let (Value::Obj(a), Value::Obj(b)) = (from, to) else { return Err("Нужны данные формы".into()) };
        if Rc::ptr_eq(a, b) { return Ok(()); }
        match (&**a, &**b) {
            (Obj::Data(_), Obj::Data(_)) => { let (Obj::Data(x), Obj::Data(y)) = (&**a, &**b) else { return Ok(()) }; self.fill(to, from, None, None)?; for (s, t) in x.tabs.iter().zip(&y.tabs) { self.copy_data(&Value::Obj(s.clone()), &Value::Obj(t.clone()))? } Ok(()) }
            (_, Obj::Table(_) | Obj::RecordSet(_)) => {
                let mut rows = vec![];
                for i in 0.. { match self.nth(from, i)? { Some(r) => rows.push(r), None => break } }
                self.call_method(to, "Очистить", vec![])?;
                for r in rows { let n = self.call_method(to, "Добавить", vec![])?; self.fill(&n, &r, None, Some("НомерСтроки".into()))?; }
                Ok(())
            }
            (Obj::Tree(_), Obj::Tree(_)) => { let of = |v: &Value| self.get(v, "строки"); self.copy_twigs(&of(from)?, &of(to)?) }
            _ => self.fill(to, from, None, None),
        }
    }
    fn copy_twigs(&self, from: &Value, to: &Value) -> Res<()> {
        self.call_method(to, "Очистить", vec![])?;
        for i in 0.. { let Some(r) = self.nth(from, i)? else { break }; let n = self.call_method(to, "Добавить", vec![])?; self.fill(&n, &r, None, None)?; self.copy_twigs(&self.get(&r, "строки")?, &self.get(&n, "строки")?)? }
        Ok(())
    }
    fn set_action(&self, o: &Rc<Obj>, item: usize, event: &Value, handler: Option<&Value>) -> Res<()> {
        let e = event_name(&self.text(event)?);
        let h = handler.map(|h| self.text(h)).transpose()?.unwrap_or_default().to_lowercase();
        let mut i = form(o).items.borrow_mut();
        i[item].events.retain(|x| x.0 != e);
        if !h.is_empty() { i[item].events.push((e, h)); }
        Ok(())
    }
    /// `ИзменитьРеквизиты`: attributes and columns of value tables made by the module.
    fn change_attrs(&self, o: &Rc<Obj>, add: Option<&Value>, drop: Option<&Value>) -> Res<()> {
        let f = form(o);
        let each = |v: Option<&Value>| -> Res<Vec<Value>> { let mut r = vec![]; if let Some(v) = v { for i in 0.. { match self.nth(v, i)? { Some(x) => r.push(x), None => break } } } Ok(r) };
        for d in each(drop)? {
            let p = self.text(&d)?.to_lowercase();
            if let Some((t, c)) = p.rsplit_once('.') { self.shrink(&self.path_value(o, t)?, c)?; for a in f.attrs.borrow_mut().iter_mut().filter(|a| t.split('.').next() == Some(&a.low)) { if a.low == t { a.cols.retain(|x| x.low != c) } else { a.sub.retain(|x| x.0 != t || x.1.low != c) } } }
            else if let Some(i) = f.attrs.borrow().iter().position(|a| a.low == p) { f.values.borrow_mut().remove(i); f.attrs.borrow_mut().remove(i); }
        }
        for x in each(add)? {
            let Value::Obj(x) = &x else { return Err("Нужен РеквизитФормы".into()) };
            let Obj::NewAttr { name, ty, path, title } = &**x else { return Err("Нужен РеквизитФормы".into()) };
            let field = Field { title: title.clone(), name: name.clone(), low: name.to_lowercase(), ty: (**ty).clone(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None };
            if path.is_empty() {
                let holds = match ty.fine.others() { [] if ty.any => Holds::Table, [k] if ty.count() == 0 => match k.as_str() { "таблицазначений" => Holds::Table, "деревозначений" => Holds::Tree, "списокзначений" => Holds::Choice, "табличныйдокумент" => Holds::Sheet, "текстовыйдокумент" => Holds::Text, _ => Holds::Value }, _ => Holds::Value };
                let v = match holds { Holds::Table => Value::obj(Obj::Table(Table::default())), Holds::Tree => Value::obj(crate::tree::new_tree(vec![])), Holds::Choice => Value::obj(Obj::Choice(choice_table())), Holds::Sheet => Value::obj(Obj::Sheet(Default::default())), Holds::Text => Value::obj(Obj::Text(Default::default())), _ => db::default(ty) };
                f.attrs.borrow_mut().push(Attr { name: name.clone(), low: field.low, title: title.clone(), ty: (**ty).clone(), holds, main: false, required: false, cols: vec![], sub: vec![], list: None, tag: String::new() });
                f.values.borrow_mut().push(v);
            } else {
                let p = path.to_lowercase();
                // `Кэш.Поля`, where `Поля` is a column of the table `Кэш`: each row has a table of its own
                if let Some((Value::Obj(t), c)) = p.rsplit_once('.').map(|(t, c)| Ok::<_, Exc>((self.path_value(o, t)?, c))).transpose()? { if let Obj::Table(x) = &*t { if x.col(c).is_some() {
                    for i in 0.. { match self.nth(&Value::Obj(t.clone()), i)? { Some(r) => { self.grow(&self.get(&r, c)?, &field)?; } None => break } }
                    x.inner.borrow_mut().push((c.into(), crate::branches::col(&field)));
                    if let Some(a) = f.attrs.borrow_mut().iter_mut().find(|a| p.split('.').next() == Some(&a.low)) { a.sub.push((p, field)) }
                    continue
                } } }
                if !self.grow(&self.path_value(o, &p)?, &field)? { return Err(format!("Колонку в «{path}» добавить нельзя: это не таблица, не дерево и не табличная часть").into()) }
                if let Some(a) = f.attrs.borrow_mut().iter_mut().find(|a| p.split('.').next() == Some(&a.low)) { if a.low == p { a.cols.push(field) } else { a.sub.push((p, field)) } }
            }
        }
        Ok(())
    }

    pub(crate) fn items_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> {
        let at = |low: &str| form(o).items.borrow().iter().skip(1).position(|i| i.low == low && !i.gone).map(|i| i + 1);
        if let Some(i) = at(low) { return Some(Self::item_value(o, i)) }
        // commands the platform puts into a menu by itself: `ТоварыКонтекстноеМенюСнятьФлажки`; the form may hide one
        if let Some((t, c)) = low.split_once("контекстноеменю").or_else(|| low.split_once("contextmenu")).filter(|x| !x.0.is_empty() && !x.1.is_empty()) {
            let t = at(t)?;
            let menu = self.item_more(o, t, "контекстноеменю").ok().flatten()?;
            let Value::Obj(m) = &menu else { return None };
            let Obj::Item(_, m) = &**m else { return None };
            let c = MENU.iter().find(|x| x.0 == c || x.1.eq_ignore_ascii_case(c))?;
            let mut i = form(o).items.borrow_mut();
            let mut n = Item::new(low, What::Button, *m);
            (n.command, n.gone) = (format!("Form.Item.{}.StandardCommand.{}", i[t].name, c.1), false);
            // it is one more line only when the form puts something there itself
            n.visible = false;
            i.push(n);
            let k = i.len() - 1;
            i[*m].kids.push(k);
            return Some(Self::item_value(o, k));
        }
        // `ЦенаРасширеннаяПодсказка`: the name such a part has unless someone gave it another
        let (of, part) = ["расширеннаяподсказка", "контекстноеменю", "команднаяпанель", "extendedtooltip", "contextmenu", "commandbar"].iter().find_map(|p| low.strip_suffix(p).filter(|n| !n.is_empty()).map(|n| (n, *p)))?;
        self.item_more(o, at(of)?, part).ok().flatten()
    }
    pub(crate) fn nth_item(&self, o: &Rc<Obj>, n: usize) -> Option<Value> { let i = form(o).items.borrow(); (1..i.len()).filter(|k| !i[*k].gone).nth(n).map(|k| Self::item_value(o, k)) }
    pub(crate) fn items_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let f = form(o);
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let at = |v: Option<&Value>| match v { Some(Value::Obj(x)) => match &**x { Obj::Item(_, i) => *i, _ => 0 }, _ => 0 };
        Ok(Some(match low {
            "найти" | "find" => { let n = self.text(arg(0).ok_or("Недостаточно фактических параметров")?)?.to_lowercase(); self.items_get(o, &n).unwrap_or(Value::Undefined) }
            "количество" | "count" => Value::int(f.items.borrow().iter().skip(1).filter(|i| !i.gone).count() as i64),
            "добавить" | "add" | "вставить" | "insert" => {
                let n = self.text(arg(0).ok_or("Недостаточно фактических параметров")?)?;
                let w = match arg(1) { Some(Value::Type(t)) => match &**t { "полеформы" | "formfield" => What::Input, "группаформы" | "formgroup" => What::Group, "таблицаформы" | "formtable" => What::Table, "кнопкаформы" | "formbutton" => What::Button, "декорацияформы" | "formdecoration" => What::Text, t => return Err(format!("Элемент формы типа «{t}» добавить нельзя").into()) }, _ => return Err("Нужен тип элемента".into()) };
                if f.items.borrow().iter().skip(1).any(|i| !i.gone && i.low == n.to_lowercase()) { return Err(format!("Элемент «{n}» уже есть").into()); }
                let (p, mut i) = (at(arg(2)), f.items.borrow_mut());
                let k = i.len();
                let before = at(arg(3));
                let pos = i[p].kids.iter().position(|x| *x == before).filter(|_| before != 0).unwrap_or(i[p].kids.len());
                i.push(Item::new(&n, w, p));
                i[p].kids.insert(pos, k);
                Self::item_value(o, k)
            }
            "удалить" | "delete" => { let k = at(arg(0)); if k == 0 { return Err("Нужен элемент формы".into()); } let mut i = f.items.borrow_mut(); let p = i[k].parent; i[p].kids.retain(|x| *x != k); let mut all = vec![k]; while let Some(k) = all.pop() { i[k].gone = true; all.extend(i[k].kids.clone()) } Value::Undefined }
            "переместить" | "move" => {
                let (k, p, before) = (at(arg(0)), at(arg(1)), at(arg(2)));
                let mut i = f.items.borrow_mut();
                let mut up = p;
                while up != 0 { if up == k { return Err("Элемент нельзя переместить в самого себя".into()); } up = i[up].parent }
                let old = i[k].parent;
                i[old].kids.retain(|x| *x != k);
                let pos = i[p].kids.iter().position(|x| *x == before).filter(|_| before != 0).unwrap_or(i[p].kids.len());
                i[p].kids.insert(pos, k);
                i[k].parent = p;
                Value::Undefined
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn item_get(&self, o: &Rc<Obj>, k: usize, low: &str) -> Res {
        let f = form(o);
        let i = f.items.borrow()[k].clone();
        Ok(match low {
            "имя" | "name" => Value::str(&i.name), "заголовок" | "title" => Value::str(&i.title), "подсказка" | "tooltip" => Value::str(&i.tip),
            "видимость" | "visible" => Value::Bool(i.visible), "доступность" | "enabled" => Value::Bool(i.enabled), "толькопросмотр" | "readonly" => Value::Bool(i.read_only),
            "отображатьзаголовок" | "showtitle" => Value::Bool(i.show_title), "путькданным" | "datapath" => Value::str(&i.path), "имякоманды" | "commandname" => Value::str(i.command.strip_prefix("Form.Command.").unwrap_or(&i.command)),
            "изменятьсоставстрок" | "changerowset" => Value::Bool(!i.bans.iter().any(|x| ROW_SET.contains(&x.as_str()))), "изменятьпорядокстрок" | "changeroworder" => Value::Bool(!i.bans.iter().any(|x| ROW_ORDER.contains(&x.as_str()))),
            // what a person has chosen in a document of the form
            "текущаяобласть" | "currentarea" if !i.path.is_empty() => { let v = self.path_value(o, &i.path)?; self.get(&v, "текущаяобласть")? }
            "растягиватьпогоризонтали" | "horizontalstretch" => i.stretch.map_or(Value::Undefined, Value::Bool),
            "ширина" | "width" => Value::int(i.width as i64), "высота" | "height" => Value::int(i.height as i64), "формат" | "format" => Value::str(&i.format),
            "родитель" | "parent" => Self::item_value(o, i.parent),
            "многострочныйрежим" | "multiline" => Value::Bool(i.multiline), "режимпароля" | "passwordmode" => Value::Bool(i.password),
            "маска" | "mask" => Value::str(i.rule.as_ref().map_or("", |r| &r.mask)), "форматредактирования" | "editformat" => Value::str(i.rule.as_ref().map_or("", |r| &r.edit)),
            "минимальноезначение" | "minvalue" => i.rule.as_ref().and_then(|r| r.min).map_or(Value::Undefined, Value::Num), "максимальноезначение" | "maxvalue" => i.rule.as_ref().and_then(|r| r.max).map_or(Value::Undefined, Value::Num),
            "подчиненныеэлементы" | "childitems" => Value::obj(Obj::Own(crate::own::Own::Kids(crate::own::Same(o.clone()), k))),
            "положениезаголовка" | "titlelocation" => Value::Sys("ПоложениеЗаголовкаЭлементаФормы".into(), match i.title_at { TitleAt::Auto => "Авто", TitleAt::None => "Нет", TitleAt::Left => "Лево", TitleAt::Right => "Право", TitleAt::Top => "Верх", TitleAt::Bottom => "Низ" }.into()),
            "картинка" | "picture" if matches!(i.what, What::Picture | What::Button | What::Popup) && !i.look.iter().any(|x| x.0 == low || x.0 == "картинка") => Value::Sys("Картинка".into(), "".into()),
            "выделенныедаты" | "selecteddates" if self.is_calendar(o, k) => self.chosen_dates(o, k),
            "выделенныйтекст" | "selectedtext" => self.chosen_text(o, k)?,
            "текущийродитель" | "currentparent" if i.what == What::Table => self.parent_data(o, k)?,
            "текущаястрока" | "currentrow" if i.what == What::Table => self.current_ref(o, k)?,
            "текущиеданные" | "currentdata" if i.what == What::Table => self.current_data(o, k, i.row)?,
            // the column a person stands on; the window says it through the element of the form
            "текущийэлемент" | "currentitem" if i.what == What::Table => { let all = self.columns_of(o, k); f.current.get().filter(|c| all.contains(c)).or(all.first().copied()).map_or(Value::Undefined, |c| Self::item_value(o, c)) }
            "текущийэлемент" | "currentitem" if self.is_scheme(o, k) => self.scheme_current(o, k),
            "гиперссылка" | "hyperlink" => Value::Bool(i.link),
            "выделенныестроки" | "selectedrows" if i.what == What::Table && i.picks.len() > 1 => Value::obj(Obj::Array(RefCell::new(self.chosen_rows(o, k, &i.picks)?))),
            "выделенныестроки" | "selectedrows" if i.what == What::Table => { let r = self.current_ref(o, k)?; Value::obj(Obj::Array(RefCell::new(if matches!(r, Value::Undefined) { vec![] } else { vec![r] }))) }
            TYPED | "edittext" if i.what == What::Input => match i.look.iter().find(|x| x.0 == TYPED) { Some(x) => x.1.clone(), None => Value::str(&self.show_text(o, k, None)) },
            "вид" | "type" => crate::aspects::kind_of(&i),
            "текущаястраница" | "currentpage" if i.what == What::Pages => i.row.or(i.kids.first().copied()).map_or(Value::Undefined, |p| Self::item_value(o, p)),
            "списоквыбора" | "choicelist" => match i.look.iter().find(|x| x.0 == "списоквыбора") { Some(x) => x.1.clone(), None => {
                let t = choice_table();
                for (v, p) in &i.choices { t.push(vec![v.clone(), Value::str(p), Value::Bool(false), Value::Undefined]); }
                let v = Value::obj(Obj::Choice(t));
                f.items.borrow_mut()[k].look.push(("списоквыбора".into(), v.clone()));
                v
            } },
            _ => match i.look.iter().find(|x| x.0 == low) { Some(x) => x.1.clone(), None if LOOKS.contains(&low) => Value::Undefined, None => match self.item_more(o, k, low)? { Some(v) => v, None => return Err("Поле объекта не обнаружено".into()) } },
        })
    }
    pub(crate) fn item_set(&self, o: &Rc<Obj>, k: usize, low: &str, v: Value) -> Res<()> {
        let f = form(o);
        if matches!(low, "выделенныйтекст" | "selectedtext") { return self.set_chosen_text(o, k, &self.text(&v)?) }
        if matches!(low, "текущийэлемент" | "currentitem") && f.items.borrow()[k].what == What::Table { if let Value::Obj(x) = &v { if let Obj::Item(_, c) = &**x { f.current.set(Some(*c)) } } return Ok(()) }
        if matches!(low, "текущаястрока" | "currentrow") {
            let row = match &v {
                Value::Num(n) if n.is_sign_negative() => None,
                Value::Num(_) => self.row_by_mark(o, k, crate::interp::idx(&v)?)?,
                Value::Ref(..) => { let n = self.count_rows(o, k)?; let mut r = None; for x in 0..n { form(o).items.borrow_mut()[k].row = Some(x); if self.current_ref(o, k)?.eq(&v) { r = Some(x); break } } r }
                _ => None,
            };
            f.items.borrow_mut()[k].row = row;
            return Ok(());
        }
        let s = || self.text(&v);
        let name = |v: &Value| if let Value::Sys(_, n) = v { n.to_string() } else { String::new() };
        let page = if let Value::Obj(x) = &v { if let Obj::Item(_, i) = &**x { Some(*i) } else { None } } else { None };
        let mut items = f.items.borrow_mut();
        let i = &mut items[k];
        match low {
            "заголовок" | "title" => i.title = s()?, "подсказка" | "tooltip" => i.tip = s()?,
            "видимость" | "visible" => i.visible = truth(&v)?, "доступность" | "enabled" => i.enabled = truth(&v)?, "толькопросмотр" | "readonly" => i.read_only = truth(&v)?,
            "отображатьзаголовок" | "showtitle" => i.show_title = truth(&v)?, "путькданным" | "datapath" => i.path = s()?.to_lowercase(), "формат" | "format" => i.format = s()?,
            "имякоманды" | "commandname" => { let c = s()?; let known = f.commands.borrow().iter().any(|x| x.low == c.to_lowercase()); i.command = if known && !c.contains('.') { format!("Form.Command.{c}") } else { c } }
            "ширина" | "width" => i.width = s()?.parse().unwrap_or(0.0), "высота" | "height" => i.height = s()?.parse().unwrap_or(0.0),
            "многострочныйрежим" | "multiline" => { i.multiline = truth(&v)?; i.rule_mut().multi = Some(i.multiline) } "режимпароля" | "passwordmode" => { i.password = truth(&v)?; i.rule_mut().secret = Some(i.password) }
            "изменятьсоставстрок" | "changerowset" | "изменятьпорядокстрок" | "changeroworder" => { let v = if truth(&v)? { None } else { Some(()) }; let w = if low.contains("состав") || low.ends_with("set") { &ROW_SET[..] } else { &ROW_ORDER[..] }; i.bans.retain(|x| !w.contains(&x.as_str())); if v.is_some() { i.bans.extend(w.iter().map(|x| x.to_string())) } }
            "маска" | "mask" => i.rule_mut().mask = s()?, "форматредактирования" | "editformat" => i.rule_mut().edit = s()?,
            "минимальноезначение" | "minvalue" | "максимальноезначение" | "maxvalue" => { let n = if let Value::Num(n) = v { Some(n) } else { None }; let r = i.rule_mut(); if low.starts_with("ми") || low.starts_with("mi") { r.min = n } else { r.max = n } }
            "гиперссылка" | "hyperlink" => i.link = truth(&v)?,
            "растягиватьпогоризонтали" | "horizontalstretch" => i.stretch = truth(&v).ok(),
            "группировка" | "group" => i.down = name(&v) == "Вертикальная",
            "положениезаголовка" | "titlelocation" => i.title_at = match name(&v).as_str() { "Нет" => TitleAt::None, "Лево" => TitleAt::Left, "Право" => TitleAt::Right, "Верх" => TitleAt::Top, "Низ" => TitleAt::Bottom, _ => TitleAt::Auto },
            "текущаястраница" | "currentpage" => i.row = page,
            "вид" | "type" => match name(&v).as_str() {
                "ПолеВвода" => i.what = What::Input, "ПолеНадписи" => i.what = What::Label, "ПолеФлажка" => i.what = What::Check, "ПолеПереключателя" => i.what = What::Radio,
                "Страницы" => i.what = What::Pages, "Страница" => { i.what = What::Page; i.down = true } "ОбычнаяГруппа" => i.what = What::Group, "ГруппаКолонок" => i.what = What::Columns, "КоманднаяПанель" => i.what = What::Bar, "Подменю" => i.what = What::Popup, "ГруппаКнопок" => i.what = What::Buttons,
                "Надпись" => i.what = What::Text, "Картинка" => i.what = What::Picture, "Гиперссылка" | "ГиперссылкаКоманднойПанели" => i.link = true, "ОбычнаяКнопка" | "КнопкаКоманднойПанели" => i.link = false,
                n => { i.what = What::Other; i.tag = n.into() }
            },
            _ if LOOKS.contains(&low) => { i.look.retain(|x| x.0 != low); i.look.push((low.into(), v.clone())) }
            _ if Interp::item_more_name(low).is_some() => { let n = Interp::item_more_name(low).unwrap_or_default(); i.look.retain(|x| x.0 != n); i.look.push((n, v.clone())) }
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        Ok(())
    }
    pub(crate) fn item_call(&self, o: &Rc<Obj>, k: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let what = form(o).items.borrow()[k].what;
        Ok(Some(match low {
            "получитьвыделенныеобласти" | "getselectedareas" => { let p = form(o).items.borrow()[k].path.clone(); match self.path_value(o, &p)? { Value::Obj(s) => self.selected(&s), _ => Value::obj(Obj::Array(Default::default())) } }
            "обновитьтекстредактирования" | "updateedittext" => Value::Undefined,
            "развернуть" | "expand" | "свернуть" | "collapse" | "развернут" | "expanded" => self.branch_state(o, k, low, a)?,
            "скрыть" | "hide" | "показать" | "show" => { let mut i = form(o).items.borrow_mut(); i[k].look.retain(|x| x.0 != "\0hidden"); i[k].look.push(("\0hidden".into(), Value::Bool(matches!(low, "скрыть" | "hide")))); Value::Undefined }
            "скрыта" | "hidden" => { let i = &form(o).items.borrow()[k]; Value::Bool(crate::shown::folded(i).unwrap_or_else(|| i.look.iter().any(|x| x.0 == "\0hidden" && matches!(x.1, Value::Bool(true))))) }
            "получитьисполняемуюсхемукомпоновкиданных" | "getperformingdatacompositionscheme" | "получитьисполняемыенастройкикомпоновкиданных" | "getperformingdatacompositionsettings" if what == What::Table => {
                let Some(l) = self.list_of(o, k)? else { return Ok(None) };
                let Obj::List(l) = &*l else { return Ok(None) };
                if low.contains("схему") || low.ends_with("scheme") { self.list_running_schema(l) } else {
                    let own = form(o).items.borrow()[k].path.clone() + ".";
                    let columns: Vec<String> = self.columns_of(o, k).into_iter().filter_map(|c| form(o).items.borrow()[c].path.strip_prefix(&own).map(Into::into)).collect();
                    self.list_running_settings(l, &columns)?
                }
            }
            "обновить" | "refresh" if self.is_calendar(o, k) => { self.days_again(o, k); Value::Undefined }
            "обновить" | "refresh" if what == What::Table => { self.table_command(o, k, "refresh", "")?; Value::Undefined }
            "данныестроки" | "rowdata" if what == What::Table => {
                let v = a.first().ok_or("Недостаточно фактических параметров")?;
                let r = match v { Value::Num(_) => self.row_by_mark(o, k, crate::interp::idx(v)?)?, Value::Ref(..) => { let Some(l) = self.list_of(o, k)? else { return Ok(Some(Value::Undefined)) }; self.count_rows(o, k)?; let Obj::List(l) = &*l else { return Ok(None) }; self.list_at(l, v) } _ => None };
                self.current_data(o, k, r)?
            }
            "скопироватьстроку" | "copyrow" if what == What::Table => { self.table_command(o, k, "copy", "")?; Value::Undefined }
            "изменитьстроку" | "changerow" if what == What::Table => { if self.list_of(o, k)?.is_some() { self.table_command(o, k, "change", "")?; } Value::Undefined }
            "удалитьстроку" | "deleterow" if what == What::Table => { self.table_command(o, k, "delete", "")?; Value::Undefined }
            "проверитьстроку" | "checkrow" if what == What::Table => { let v = a.first().ok_or("Недостаточно фактических параметров")?; Value::Bool(match v { Value::Num(_) => self.row_by_mark(o, k, crate::interp::idx(v)?)?.is_some(), _ => true }) }
            // what is typed in a cell is taken at once here
            "закончитьредактированиестроки" | "endeditrow" if what == What::Table => Value::Undefined,
            "активизироватьпоумолчанию" | "activatebydefault" => { form(o).current.set(Some(k)); Value::Undefined }
            "установитьвыделенныеобласти" | "setselectedareas" => Value::Undefined,
            "добавитьстроку" | "addrow" if what == What::Table => { self.add_row(o, k, false)?; Value::Undefined }
            "установитьдействие" | "setaction" => { self.set_action(o, k, a.first().ok_or("Недостаточно фактических параметров")?, a.get(1))?; Value::Undefined }
            "получитьдействие" | "getaction" => { let e = event_name(&self.text(a.first().ok_or("Недостаточно фактических параметров")?)?); Value::str(form(o).items.borrow()[k].event(&e).unwrap_or("")) }
            _ => return Ok(None),
        }))
    }
    /// The values a person chooses from: those a module set, else those of the form.
    pub fn choice_list(&self, o: &Rc<Obj>, item: usize) -> Vec<(Value, String)> {
        let i = form(o).items.borrow()[item].clone();
        let Some(Value::Obj(l)) = i.look.iter().find(|x| x.0 == "списоквыбора").map(|x| x.1.clone()) else { return i.choices };
        let Obj::Choice(t) = &*l else { return i.choices };
        let r = t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, v) = &**r { let v = v.borrow(); let p = v[1].text(); Some((v[0].clone(), if p.is_empty() { self.text(&v[0]).unwrap_or_default() } else { p })) } else { None }).collect();
        r
    }
    pub(crate) fn commands_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> { form(o).commands.borrow().iter().position(|c| c.low == low).map(|i| Value::obj(Obj::Command(o.clone(), i))) }
    pub(crate) fn nth_command(&self, o: &Rc<Obj>, n: usize) -> Option<Value> { (n < form(o).commands.borrow().len()).then(|| Value::obj(Obj::Command(o.clone(), n))) }
    pub(crate) fn commands_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let n = self.text(a.first().unwrap_or(&Value::Undefined))?;
        Ok(Some(match low {
            "добавить" | "add" => { let mut c = form(o).commands.borrow_mut(); c.push(Command { low: n.to_lowercase(), title: String::new(), tip: String::new(), action: String::new(), keys: String::new(), look: vec![], name: n }); Value::obj(Obj::Command(o.clone(), c.len() - 1)) }
            "найти" | "find" => self.commands_get(o, &n.to_lowercase()).unwrap_or(Value::Undefined),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn command_get(&self, o: &Rc<Obj>, k: usize, low: &str) -> Option<Value> {
        let c = &form(o).commands.borrow()[k];
        Some(match low { "имя" | "name" => Value::str(&c.name), "заголовок" | "title" => Value::str(&c.title), "действие" | "action" => Value::str(&c.action), "подсказка" | "tooltip" => Value::str(&c.tip), _ => { let (n, v) = crate::aspects::of_command(low)?; c.look.iter().find(|x| x.0 == n).map_or(v, |x| x.1.clone()) } })
    }
    pub(crate) fn command_set(&self, o: &Rc<Obj>, k: usize, low: &str, v: Value) -> Res<()> {
        let t = self.text(&v)?;
        let key = if matches!(low, "сочетаниеклавиш" | "shortcut") { Some(self.shortcut_text(&v)?) } else { None };
        let c = &mut form(o).commands.borrow_mut()[k];
        match low {
            "действие" | "action" => c.action = t.to_lowercase(), "заголовок" | "title" => c.title = t, "подсказка" | "tooltip" => c.tip = t,
            _ => { let (n, _) = crate::aspects::of_command(low).ok_or("Поле объекта не обнаружено")?; if let Some(k) = key { c.keys = k } c.look.retain(|x| x.0 != n); c.look.push((n, v)) }
        }
        Ok(())
    }
    pub(crate) fn list_get(&self, l: &List, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "параметры" | "parameters" => self.list_params(l),
            "отбор" | "filter" | "условноеоформление" | "conditionalappearance" | "порядок" | "order" => { let c = self.list_composer_of(l); let s = self.get(&c, "настройки")?; self.get(&s, low)? }
            "компоновщикнастроек" | "settingscomposer" => self.list_composer_of(l),
            "группировка" | "group" => return Ok(Interp::list_part(l, low)),
            "текстзапроса" | "querytext" => Value::str(&l.text.borrow()),
            "основнаятаблица" | "maintable" => l.table.get().map_or(Value::str(""), |m| { let m = self.meta(m); Value::str(&format!("{}.{}", m.kind.ru(), m.name)) }),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn list_set(&self, l: &List, low: &str, v: &Value) -> Res<()> {
        match low {
            "текстзапроса" | "querytext" => *l.text.borrow_mut() = self.text(v)?,
            "основнаятаблица" | "maintable" => { let t = self.text(v)?.to_lowercase(); l.table.set(t.split_once('.').and_then(|(k, n)| self.cfg.find(kind(k)?, n))) }
            "произвольныйзапрос" | "customquery" | "динамическоесчитываниеданных" | "dynamicdataread" => {}
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        l.stale.set(true);
        Ok(())
    }
    /// `СписокЗначений`.
    pub(crate) fn choice_call(&self, t: &Table, low: &str, a: &[Value]) -> Res {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let ty = t.cols.borrow()[0].ty.clone();
        let down = matches!(arg(0), Some(Value::Sys(k, v)) if &**k == "НаправлениеСортировки" && &**v == "Убыв");
        let row = |i: usize| vec![crate::db::fit(&ty, arg(i).unwrap_or(&Value::Undefined)), arg(i + 1).cloned().unwrap_or_else(|| Value::str("")), Value::Bool(arg(i + 2).is_some_and(|v| matches!(v, Value::Bool(true)))), arg(i + 3).cloned().unwrap_or(Value::Undefined)];
        Ok(match low {
            "добавить" | "add" => Value::Obj(t.push(row(0))),
            "вставить" | "insert" => { let r = self.table_method(t, "вставить", &a[..a.len().min(1)])?; if let Value::Obj(r) = &r { if let Obj::Row(h, v) = &**r { *v.change(h) = row(1) } } r }
            // `ПоказатьВыборЭлемента(Оповещение, Заголовок, Элемент)`
            "показатьвыборэлемента" | "showchooseitem" => { self.ask_choice(t, arg(1).map_or(Ok(String::new()), |v| self.text(v))?, arg(0).ok_or("Недостаточно фактических параметров")?)?; Value::Undefined }
            "найтипозначению" | "findbyvalue" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; self.table_method(t, "найти", &[v.clone(), Value::str("Значение")])? }
            "загрузитьзначения" | "loadvalues" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; t.rows.borrow_mut().clear(); for i in 0.. { match self.nth(v, i)? { Some(x) => { t.push(vec![x, Value::str(""), Value::Bool(false), Value::Undefined]); } None => break } } Value::Undefined }
            "выгрузитьзначения" | "unloadvalues" => self.table_method(t, "выгрузитьколонку", &[Value::int(0)])?,
            "заполнитьпометки" | "fillchecks" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; self.table_method(t, "заполнитьзначения", &[v.clone(), Value::str("Пометка")])? }
            "сортироватьпозначению" | "sortbyvalue" => self.table_method(t, "сортировать", &[Value::str(if down { "Значение Убыв" } else { "Значение" })])?,
            "сортироватьпопредставлению" | "sortbypresentation" => self.table_method(t, "сортировать", &[Value::str(if down { "Представление Убыв" } else { "Представление" })])?,
            "скопировать" | "copy" => match self.table_method(t, "скопировать", &[])? { Value::Obj(x) => match &*x { Obj::Table(t) => Value::obj(Obj::Choice(t.clone())), _ => Value::Undefined }, v => v },
            "количество" | "count" | "очистить" | "clear" | "удалить" | "delete" | "получить" | "get" | "индекс" | "indexof" | "сдвинуть" | "move" => self.table_method(t, low, a)?,
            "найтипоидентификатору" | "findbyid" => self.call_method(&Value::obj(Obj::Table(t.clone())), "НайтиПоИдентификатору", a.to_vec())?,
            _ => return Err("Метод объекта не обнаружен".into()),
        })
    }
    /// Functions of a client: forms, questions, notifications.
    pub(crate) fn client(&self, low: &str, a: &mut [Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).cloned().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let s = |i: usize| arg(i).map_or(Ok(String::new()), |v| self.text(v));
        let ask = |x: Ask| { self.asks.borrow_mut().push(x); Ok(Value::Undefined) };
        if let Some(x) = self.input(low, a) { return Some(x.and_then(|x| ask(Ask::Input(x, arg(0).cloned().unwrap_or(Value::Undefined))))) }
        Some(match low {
            "открытьформу" | "openform" | "получитьформу" | "getform" => (|| {
                let params = arg(1).unwrap_or(&Value::Undefined);
                let f = if matches!(low, "открытьформу" | "openform") { self.open_named(&s(0)?, params)? } else { self.got_form(&s(0)?, params)? };
                let Some(f) = f else { return Ok(Value::Undefined) };
                { let x = form(&f); *x.owner.borrow_mut() = arg(2).cloned().unwrap_or(Value::Undefined); *x.notify.borrow_mut() = arg(6).cloned().unwrap_or(Value::Undefined); }
                if let (Some(m), true) = (arg(7), low.starts_with('о') || low == "openform") { self.form_more_set(form(&f), "режимоткрытияокна", m); }
                if matches!(low, "открытьформу" | "openform") && !self.show_form(&f)? { return Ok(Value::Undefined); }
                Ok(Value::Obj(f))
            })(),
            "показатьзначение" | "showvalue" => (|| { self.show_ref(&need(1)?)?; Ok(Value::Undefined) })(),
            "показатьвопрос" | "showquerybox" | "showquestion" => (|| {
                let list = |n: &str| match n { "ДаНетОтмена" => &["Да", "Нет", "Отмена"][..], "ОК" => &["ОК"], "ОКОтмена" => &["ОК", "Отмена"], "ПовторитьОтмена" => &["Повторить", "Отмена"], "ПрерватьПовторитьПропустить" => &["Прервать", "Повторить", "Пропустить"], _ => &["Да", "Нет"] };
                let mut buttons: Vec<(Value, String)> = vec![];
                match arg(2) {
                    Some(Value::Obj(l)) => { let Obj::Choice(t) = &**l else { return Err("Нужен список значений".into()) }; for r in t.rows.borrow().iter() { if let Obj::Row(_, v) = &**r { let v = v.borrow(); let p = self.text(&v[1])?; buttons.push((v[0].clone(), if p.is_empty() { self.text(&v[0])? } else { p })) } } }
                    m => for n in list(if let Some(Value::Sys(_, m)) = m { m } else { "" }) { buttons.push((Value::Sys("КодВозвратаДиалога".into(), (*n).into()), (*n).into())) },
                }
                ask(Ask::Question { text: s(1)?, title: s(5)?, buttons, notify: arg(0).cloned().unwrap_or(Value::Undefined) })
            })(),
            "показатьпредупреждение" | "showmessagebox" => (|| ask(Ask::Warning { text: s(1)?, title: s(3)?, notify: arg(0).cloned().unwrap_or(Value::Undefined) }))(),
            "предупреждение" | "domessagebox" => (|| ask(Ask::Warning { text: s(0)?, title: s(2)?, notify: Value::Undefined }))(),
            "показатьоповещениепользователя" | "showusernotification" => (|| { let t = [s(0)?, s(2)?].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ").replacen(":: ", ": ", 1); self.notices.borrow_mut().push(t); Ok(Value::Undefined) })(),
            "перейтипонавигационнойссылке" | "gotourl" => (|| { let t = s(0)?; if !t.contains("e1c") { crate::allow::link(&t)? } ask(Ask::Link(t)) })(),
            "выполнитьобработкуоповещения" | "executenotifyprocessing" | "runcallback" => (|| { self.notify(&need(0)?, arg(1).cloned().unwrap_or(Value::Undefined))?; Ok(Value::Undefined) })(),
            "оповестить" | "notify" => (|| { let o = self.opened.borrow().clone(); for f in o { self.fire(&f, 0, "notificationprocessing", vec![need(0)?, arg(1).cloned().unwrap_or(Value::Undefined), arg(2).cloned().unwrap_or(Value::Undefined)])?; } Ok(Value::Undefined) })(),
            "оповеститьобизменении" | "notifychanged" | "оповеститьозаписинового" | "notifywritingnew" | "отобразитьизменениеданных" | "displaydatachange" => { self.refresh_lists(); Ok(Value::Undefined) }
            // outer resources are open to a client here, so there is nothing to ask the person about
            "начатьзапросразрешенияпользователя" | "beginrequestinguserpermission" => (|| { self.notify(&need(0)?, Value::Bool(true))?; Ok(Value::Undefined) })(),
            "запроситьразрешениепользователя" | "requestuserpermission" => Ok(Value::Bool(true)),
            "вводдоступен" | "inputavailable" => Ok(Value::Bool(self.asks.borrow().is_empty())),
            "установитьпараметрыфункциональныхопцийинтерфейса" | "setinterfacefunctionaloptionparameters" => Ok(Value::Undefined),
            "очиститьсообщения" | "clearmessages" => { self.messages.borrow_mut().clear(); Ok(Value::Undefined) }
            "предопределенноезначение" | "predefinedvalue" => (|| { let n = s(0)?; named_value(&self.cfg, &n).ok_or_else(|| Exc::from(format!("Предопределённое значение «{n}» не найдено"))) })(),
            "нстр" | "nstr" => (|| { let (t, l) = (s(0)?, s(1)?); Ok(Value::str(&nstr(&t, &if l.is_empty() { self.lang() } else { l }, &self.cfg.lang))) })(),
            _ => return self.seen_call(low, a).or_else(|| self.program_call(low, a)),
        })
    }
}
/// A part of a path of data: its name and the number of a row, `товары[0]`.
fn numbered(p: &str) -> (&str, Option<usize>) { p.strip_suffix(']').and_then(|x| x.split_once('[')).and_then(|(n, k)| Some((n, Some(k.trim().parse().ok()?)))).unwrap_or((p, None)) }
/// Visual properties a module may set; they are kept but not drawn yet.
/// Commands of a menu by both names.
const MENU: [(&str, &str); 14] = [("установитьфлажки", "CheckAll"), ("снятьфлажки", "UncheckAll"), ("добавить", "Add"), ("создать", "Create"), ("скопировать", "Copy"), ("изменить", "Change"), ("удалить", "Delete"), ("переместитьвверх", "MoveUp"), ("переместитьвниз", "MoveDown"), ("сортироватьповозрастанию", "SortListAsc"), ("сортироватьпоубыванию", "SortListDesc"), ("выделитьвсе", "SelectAll"), ("обновить", "Refresh"), ("найти", "Find")];
const LOOKS: [&str; 52] = ["режимвыборанезаполненного", "incompletechoicemode", "автовыборнезаполненного", "autochoiceincomplete", "режимредактирования", "editmode", "текстклавишивводаэкраннойклавиатуры", "onscreenkeyboardreturnkeytext", "цветтекста", "textcolor", "цветфона", "backcolor", "цветрамки", "bordercolor", "шрифт", "font", "шрифтзаголовка", "titlefont", "цветтекстазаголовка", "titletextcolor", "картинка", "picture", "отображение", "representation", "автоотметканезаполненного", "automarkincomplete", "кнопкавыбора", "choicebutton", "кнопкаочистки", "clearbutton",
    "кнопкаоткрытия", "openbutton", "кнопкавыпадающегосписка", "droplistbutton", "подсказкаввода", "inputhint", "режимвыбораизсписка", "listchoicemode", "растягиватьповертикали", "verticalstretch", "автомаксимальнаяширина", "automaxwidth", "горизонтальноеположение", "horizontalalign", "отборстрок", "rowfilter", "параметрывыбора", "choiceparameters", "ограничениетипа", "typerestriction", "фиксациявтаблице", "fixinginTable"];
fn event_name(e: &str) -> String { let e = e.to_lowercase(); EVENTS.iter().find(|x| x.0 == e).map_or(e, |x| x.1.into()) }
fn which_choice(name: &str) -> bool { let n = name.to_lowercase(); n.ends_with(".формавыбора") || n.ends_with(".choiceform") }
pub(crate) fn refused(a: &[Value]) -> bool { matches!(a.first(), Some(Value::Bool(true))) }
fn col(f: &Field) -> Col { Col { name: Text::from(&*f.name), low: Text::from(&*f.low), ty: f.ty.clone() } }
/// `ТипЗначения` of a list of values: what it holds becomes of this type, too.
pub(crate) fn choice_type(t: &Table, v: &Value) -> Res<()> {
    let ty = match v { Value::Undefined => Ty { any: true, ..Default::default() }, Value::Obj(o) => match &**o { Obj::Types(ty) => ty.clone(), _ => return Err("Нужно ОписаниеТипов".into()) }, _ => return Err("Нужно ОписаниеТипов".into()) };
    for r in t.rows.borrow().iter() { if let Obj::Row(h, c) = &**r { let x = crate::db::fit(&ty, &c.borrow()[0]); c.change(h)[0] = x } }
    t.cols.borrow_mut()[0].ty = ty;
    Ok(())
}
pub(crate) fn choice_table() -> Table {
    let t = Table::default();
    let any = || Ty { any: true, ..Default::default() };
    t.cols.borrow_mut().extend([("Значение", any()), ("Представление", Ty::text(0)), ("Пометка", Ty::boolean()), ("Картинка", any())].map(|(n, ty)| Col { name: n.into(), low: n.to_lowercase().into(), ty }));
    t
}
pub(crate) fn list_col(r: &Rows, low: &str) -> Option<usize> { let at = |n: &str| r.cols.iter().position(|c| c.0.to_lowercase() == n); at(low).or_else(|| at(std_ru(low)?)).or_else(|| at(std_en(low)?)).or_else(|| if low == "type" { at("тип") } else { None }) }
/// The text of a list's query without the parts in braces, which are for settings.
pub(crate) fn plain_query(t: &str) -> String {
    let (mut o, mut depth, mut quoted) = (String::new(), 0, false);
    for c in t.chars() { match c { '"' => { quoted = !quoted; if depth == 0 { o.push(c) } } '{' if !quoted => depth += 1, '}' if !quoted => depth -= 1, c if depth == 0 => o.push(c), _ => {} } }
    o
}
/// Where the order of a query begins.
fn order_at(t: &str) -> Option<usize> { let u = t.to_uppercase(); if u.len() != t.len() { return None; } ["УПОРЯДОЧИТЬ", "ORDER"].iter().filter_map(|w| u.rfind(w)).max().filter(|p| !t[*p..].contains(')')) }
/// `НСтр("ru = 'Да'; en = 'Yes'")`: in this language, else in the main one of the configuration, else what there is.
pub(crate) fn nstr(t: &str, lang: &str, main: &str) -> String {
    let (mut rest, mut first, mut own) = (t, None, None);
    while let Some((l, r)) = rest.split_once('=') {
        let r = r.trim_start();
        let Some(q) = r.chars().next().filter(|c| matches!(c, '\'' | '"')) else { break };
        let (mut v, mut end, mut c) = (String::new(), r.len(), r.char_indices().skip(1).peekable());
        while let Some((i, x)) = c.next() { if x == q { if c.peek().is_some_and(|n| n.1 == q) { c.next(); } else { end = i + 1; break } } v.push(x) }
        let l = l.trim_matches([' ', ';', '\n', '\r', '\t']);
        if l.eq_ignore_ascii_case(lang) { return v; }
        if l.eq_ignore_ascii_case(main) { own.get_or_insert(v); } else { first.get_or_insert(v); }
        rest = &r[end..];
    }
    own.or(first).unwrap_or_else(|| t.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_in_languages() {
        assert_eq!([nstr("ru = 'Да'; en = 'It''s'", "en", "ru"), nstr("ru = 'Да'; en = 'Yes'", "uz", "ru"), nstr("просто", "ru", "ru")], ["It's", "Да", "просто"]);
        assert_eq!([nstr("en = 'Yes'; ru = 'Да'", "uz", "ru"), nstr("en='Yes';\n\tuz=\"Ha\"", "UZ", "ru"), nstr("en='Yes'", "uz", "ru"), nstr("", "uz", "ru"), nstr("en='';ru='Да'", "en", "ru")], ["Да", "Ha", "Yes", "", ""]);
    }
    #[test]
    fn a_query_without_settings() { assert_eq!(plain_query("ВЫБРАТЬ А ИЗ Б {ГДЕ В.* КАК В} ГДЕ Г = \"{\""), "ВЫБРАТЬ А ИЗ Б  ГДЕ Г = \"{\""); }
}
