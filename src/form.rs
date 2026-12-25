//! Managed forms: what `Form.xml` describes, and a form that is open. A window draws `Item`s and calls the methods here; nothing below knows a toolkit.
use crate::db;
use crate::interp::{struct_put, truth, Exc, Interp, Res};
use crate::meta::{child, place, std_en, std_ru, txt, words, Config, Field, Kind, Role, Ty, N};
use crate::objects::*;
use crate::parser::{parse_module, Module};
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How many rows a dynamic list reads.
pub const LIMIT: usize = 1000;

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
    /// Tables and forms: the bar of commands, and whether the standard ones are on it.
    pub bar: Option<usize>, pub autofill: bool,
    /// Tables: the row a person stands on; `Pages`: the page.
    pub row: Option<usize>, pub gone: bool,
    /// Properties that a module sets and that are not drawn: colours, fonts.
    pub look: Vec<(String, Value)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Holds { Value, Object(usize), Record(usize), Set(usize), Constants, List, Table, Choice, /** `ТабличныйДокумент`, `ТекстовыйДокумент` */ Sheet, Text, Unknown }
#[derive(Clone, Debug)]
pub struct Attr { pub name: String, pub low: String, pub title: String, pub ty: Ty, pub holds: Holds, pub main: bool, pub cols: Vec<Field>, pub list: Option<ListDef>, /** What it is when this version does not know it. */ pub tag: String }
#[derive(Clone, Debug, Default)]
pub struct ListDef { pub table: Option<usize>, pub text: String, /** Field, comparison, value. */ pub filter: Vec<(String, &'static str, Value)>, pub order: Vec<(String, bool)> }
#[derive(Clone, Debug)]
pub struct Command { pub name: String, pub low: String, pub title: String, pub tip: String, pub action: String }
/// A form as the configuration keeps it.
#[derive(Debug)]
pub struct Def { pub name: String, pub meta: Option<usize>, pub items: Vec<Item>, pub attrs: Vec<Attr>, pub commands: Vec<Command>, pub params: Vec<(String, Ty)>, pub module: Option<Rc<Module>> }
/// A form that was created. The first of `items` is the form itself.
pub struct Form {
    pub def: Rc<Def>, pub items: RefCell<Vec<Item>>, pub attrs: RefCell<Vec<Attr>>, pub values: RefCell<Vec<Value>>, pub commands: RefCell<Vec<Command>>,
    pub params: Rc<Obj>, pub vars: RefCell<HashMap<Rc<str>, Value>>, pub dirty: Cell<bool>, pub open: Cell<bool>, pub current: Cell<Option<usize>>,
    pub id: String, pub owner: RefCell<Value>, pub notify: RefCell<Value>, pub choosing: Cell<bool>,
    /// `ПодключитьОбработчикОжидания`
    pub waits: RefCell<Vec<Wait>>,
}
/// A procedure that runs when nobody touches the form: once, or again and again.
pub struct Wait { pub method: String, pub every: Duration, pub once: bool, pub next: Instant }
/// `ДинамическийСписок`.
pub struct List { pub table: Cell<Option<usize>>, pub text: RefCell<String>, pub params: Rc<Obj>, pub filter: Rc<Obj>, pub order: Vec<(String, bool)>, pub rows: RefCell<Rc<Rows>>, /** The query the rows came from. */ pub asked: RefCell<(String, Vec<Named>)>, pub stale: Cell<bool>, /** The usual order does not suit the query. */ pub unordered: Cell<bool>, pub cut: Cell<bool>, /** What the person looks for. */ pub find: RefCell<String> }
/// What a module asks the window for.
pub enum Ask {
    Open(Rc<Obj>), Close(Rc<Obj>),
    /// An object or a list that has no form of its own.
    Object(usize, Option<[u8; 16]>), Section(usize),
    Question { text: String, title: String, buttons: Vec<(Value, String)>, notify: Value },
    Warning { text: String, title: String, notify: Value },
    Link(String),
    /// `Показать`, `Напечатать` of a spreadsheet document.
    Sheet { sheet: Rc<Obj>, title: String, print: bool },
}
pub fn form(o: &Rc<Obj>) -> &Form { match &**o { Obj::Form(f) => f, _ => unreachable!("a form") } }

// ---- reading

fn yes(n: N, t: &str, d: bool) -> bool { child(n, t).map_or(d, |c| match c.text().map(str::trim) { Some("true") => true, Some("false") => false, _ => txt(c, "Common") != "false" }) }
fn text_of(n: N, t: &str, lang: &str) -> String { child(n, t).map(|c| words(c, lang)).unwrap_or_default() }
fn events(n: N) -> Vec<(String, String)> { child(n, "Events").iter().flat_map(|e| e.children()).filter(|e| e.is_element()).filter_map(|e| Some((e.attribute("name")?.to_lowercase(), e.text()?.trim().to_lowercase()))).collect() }
fn what(tag: &str) -> Option<What> {
    Some(match tag {
        "UsualGroup" => What::Group, "Pages" => What::Pages, "Page" => What::Page, "ColumnGroup" => What::Columns, "CommandBar" | "AutoCommandBar" => What::Bar, "Popup" => What::Popup, "ButtonGroup" => What::Buttons, "Table" => What::Table, "Button" => What::Button,
        "InputField" => What::Input, "LabelField" => What::Label, "CheckBoxField" => What::Check, "RadioButtonField" => What::Radio, "LabelDecoration" => What::Text, "PictureDecoration" => What::Picture,
        "ContextMenu" | "ExtendedTooltip" | "SearchStringAddition" | "ViewStatusAddition" | "SearchControlAddition" => return None,
        _ => What::Other,
    })
}
impl Item {
    pub fn new(name: &str, what: What, parent: usize) -> Item {
        Item { name: name.into(), low: name.to_lowercase(), what, tag: String::new(), title: String::new(), tip: String::new(), path: String::new(), command: String::new(), parent, kids: vec![], events: vec![], down: matches!(what, What::Form | What::Page), visible: true, enabled: true, read_only: false, show_title: true, title_at: TitleAt::Auto, main: false, width: 0.0, height: 0.0, stretch: None, multiline: false, password: false, link: false, choices: vec![], format: String::new(), bar: None, autofill: true, row: None, gone: false, look: vec![] }
    }
    pub fn event(&self, low: &str) -> Option<&str> { self.events.iter().find(|e| e.0 == low).map(|e| e.1.as_str()) }
    pub fn field(&self) -> bool { matches!(self.what, What::Input | What::Label | What::Check | What::Radio | What::Other) }
}
fn read_item(cfg: &Config, n: N, w: What, parent: usize, out: &mut Vec<Item>) -> usize {
    let l = &cfg.lang;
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
        let t = c.descendants().filter(|d| d.tag_name().name() == "Presentation").map(|p| words(p, l)).find(|t| !t.is_empty());
        i.choices.push((v.clone(), t.unwrap_or_else(|| v.text())));
    }
    out.push(i);
    for c in n.children().filter(|c| c.is_element()) {
        if c.tag_name().name() == "AutoCommandBar" { let b = read_item(cfg, c, What::Bar, me, out); let fill = out[me].autofill && out[b].autofill; out[me].bar = Some(b); out[b].autofill = fill; }
        if c.tag_name().name() == "ChildItems" { for x in c.children().filter(|x| x.is_element()) { if let Some(w) = what(x.tag_name().name()) { let k = read_item(cfg, x, w, me, out); out[me].kids.push(k); } } }
    }
    me
}
/// A constant value in the text of a form.
pub(crate) fn design_value(cfg: &Config, n: N) -> Value {
    let t = n.text().unwrap_or("").trim();
    match n.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type")).unwrap_or("").rsplit(':').next().unwrap_or("") {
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
    let m = cfg.find(kind(p.first()?)?, p.get(1)?)?;
    let v = p.last()?;
    if matches!(v.as_str(), "emptyref" | "пустаяссылка") { return Some(Value::Ref(m, [0; 16])); }
    cfg.objects[m].values.iter().find(|x| x.0.to_lowercase() == *v).map(|x| Value::Ref(m, x.2))
}
/// A kind by the Russian word or the tag, in lower case.
fn kind(low: &str) -> Option<Kind> { Kind::by_word(low).or_else(|| Kind::ALL.into_iter().find(|k| k.tag().to_lowercase() == low)) }

fn read_attr(cfg: &Config, a: N) -> Attr {
    let name = a.attribute("name").unwrap_or("").to_string();
    let t = child(a, "Type");
    let types: Vec<&str> = t.iter().flat_map(|t| t.children()).filter(|x| matches!(x.tag_name().name(), "Type" | "TypeSet")).filter_map(|x| x.text()).map(|x| x.trim().rsplit(':').next().unwrap_or("")).collect();
    let mut holds = Holds::Value;
    if let [one] = types[..] {
        let (k, n) = one.split_once('.').unwrap_or((one, ""));
        let find = |s: &str| k.strip_suffix(s).and_then(Kind::by_tag).and_then(|k| cfg.find(k, &n.to_lowercase()));
        holds = match k {
            "DynamicList" => Holds::List, "ValueTable" => Holds::Table, "ValueListType" => Holds::Choice, "ConstantsSet" => Holds::Constants, "SpreadsheetDocument" => Holds::Sheet, "TextDocument" => Holds::Text,
            _ => find("RecordManager").map(Holds::Record).or_else(|| find("RecordSet").map(Holds::Set)).or_else(|| find("Object").map(Holds::Object)).unwrap_or(Holds::Value),
        };
    }
    let ty = t.map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default();
    if holds == Holds::Value && (ty.any || !types.is_empty() && ty.count() == 0) && !types.iter().any(|t| t.ends_with("Ref")) { holds = Holds::Unknown }
    let s = child(a, "Settings");
    let list = (holds == Holds::List).then(|| ListDef {
        table: s.and_then(|s| crate::meta::named(cfg, &txt(s, "MainTable"))),
        text: s.filter(|s| txt(*s, "ManualQuery") == "true").map(|s| txt(s, "QueryText")).unwrap_or_default(),
        filter: s.and_then(|s| child(s, "ListSettings")).and_then(|s| child(s, "filter")).iter().flat_map(|f| f.children()).filter(|x| x.tag_name().name() == "item" && txt(*x, "use") != "false").filter_map(|x| {
            let how = txt(x, "comparisonType");
            Some((Some(txt(x, "left")).filter(|l| !l.is_empty())?, crate::builtins::enum_value("ВидСравненияКомпоновкиДанных", &if how.is_empty() { "equal".into() } else { how.to_lowercase() })?, child(x, "right").map_or(Value::Undefined, |r| design_value(cfg, r))))
        }).collect(),
        order: s.and_then(|s| child(s, "ListSettings")).iter().flat_map(|s| s.children()).filter(|x| x.tag_name().name() == "order").flat_map(|o| o.children()).filter(|x| x.tag_name().name() == "item").filter_map(|x| { let f = txt(x, "field"); (!f.is_empty()).then(|| (f, txt(x, "orderType") == "Desc")) }).collect(),
    });
    let cols = child(a, "Columns").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Column").map(|c| {
        let n = c.attribute("name").unwrap_or("").to_string();
        Field { title: text_of(c, "Title", &cfg.lang), low: n.to_lowercase(), name: n, ty: child(c, "Type").map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false }
    }).collect();
    Attr { low: name.to_lowercase(), title: text_of(a, "Title", &cfg.lang), name, ty, holds, main: txt(a, "MainAttribute") == "true", cols, list, tag: types.first().unwrap_or(&"").to_string() }
}
/// Names that are properties and methods of a form, not variables of its module.
const PROPS: [&str; 34] = ["элементы", "items", "параметры", "parameters", "команды", "commands", "заголовок", "title", "автозаголовок", "autotitle", "модифицированность", "modified", "толькопросмотр", "readonly", "имяформы", "formname", "владелецформы", "formowner", "закрыватьпривыборе", "closeonchoice", "текущийэлемент", "currentitem", "уникальныйидентификатор", "uuid", "этаформа", "thisform", "этотобъект", "thisobject", "описаниеоповещенияозакрытии", "onclosenotifydescription", "доступность", "enabled", "режимвыбора", "choicemode"];
const METHODS: [&str; 44] = ["закрыть", "close", "открыть", "open", "открыта", "isopen", "записать", "write", "прочитать", "read", "проверитьзаполнение", "checkfilling", "реквизитформывзначение", "formattributetovalue", "значениевреквизитформы", "valuetoformattribute", "данныеформывзначение", "formdatatovalue", "значениевданныеформы", "valuetoformdata", "оповеститьовыборе", "notifychoice", "обновитьотображениеданных", "refreshdatarepresentation", "активизировать", "activate", "получитьреквизиты", "getattributes", "изменитьреквизиты", "changeattributes", "установитьдействие", "setaction", "получитьдействие", "getaction", "копироватьданныеформы", "copyformdata", "подключитьобработчикожидания", "attachidlehandler", "отключитьобработчикожидания", "detachidlehandler", "этоновый", "isnew", "показатьзначение", "showvalue"];
pub(crate) fn form_method(low: &str) -> bool { METHODS[..42].contains(&low) }
/// Names of events in Russian and as the dump gives them.
const EVENTS: [(&str, &str); 24] = [("присозданиинасервере", "oncreateatserver"), ("причтениинасервере", "onreadatserver"), ("приоткрытии", "onopen"), ("передзакрытием", "beforeclose"), ("призакрытии", "onclose"), ("передзаписью", "beforewrite"), ("передзаписьюнасервере", "beforewriteatserver"), ("призаписинасервере", "onwriteatserver"),
    ("послезаписинасервере", "afterwriteatserver"), ("послезаписи", "afterwrite"), ("обработкапроверкизаполнениянасервере", "fillcheckprocessingatserver"), ("обработкаоповещения", "notificationprocessing"), ("обработкавыбора", "choiceprocessing"), ("приизменении", "onchange"), ("началовыбора", "startchoice"),
    ("нажатие", "click"), ("выбор", "selection"), ("передначаломдобавления", "beforeaddrow"), ("приначалередактирования", "onstartedit"), ("приокончанииредактирования", "onendedit"), ("передудалением", "beforedeleterow"), ("послеудаления", "afterdeleterow"), ("приактивизациистроки", "onactivaterow"), ("присменестраницы", "oncurrentpagechange")];

/// Where a name of a form leads: a folder with `Ext/Form.xml`, or an object whose form is made from its metadata.
pub enum Found { Form(std::path::PathBuf, Option<usize>, String), Plain(usize, usize) }

impl Interp {
    /// `Справочник.Товары.Форма.ФормаЭлемента`, `Document.Sale.ObjectForm`, `ОбщаяФорма.Настройки`.
    pub fn find_form(&self, name: &str) -> Res<Found> {
        let miss = || Exc::from(format!("Форма «{name}» не найдена"));
        let p: Vec<String> = name.split('.').map(|s| s.trim().to_lowercase()).collect();
        let at = |dir: std::path::PathBuf, n: &str| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == n) && p.join("Ext/Form.xml").exists());
        if matches!(p[0].as_str(), "общаяформа" | "commonform") { return Ok(Found::Form(at(self.cfg.root.join("CommonForms"), p.get(1).ok_or_else(miss)?).ok_or_else(miss)?, None, name.into())); }
        let m = kind(&p[0]).and_then(|k| self.cfg.find(k, p.get(1)?)).ok_or_else(miss)?;
        let o = self.meta(m);
        let which = match p.get(2).map(String::as_str) {
            Some("форма" | "form") if p.len() > 3 => return Ok(Found::Form(at(o.dir.join("Forms"), &p[3]).ok_or_else(miss)?, Some(m), format!("{}.{}.Форма.{}", o.kind.ru(), o.name, name.split('.').nth(3).unwrap_or("")))),
            Some("форма" | "form" | "формаобъекта" | "objectform" | "формазаписи" | "recordform") | None => 0,
            Some("формасписка" | "listform") => 1, Some("формавыбора" | "choiceform") => 2, Some("формагруппы" | "folderform") => 3, _ => return Err(miss()),
        };
        // a choice without a form of its own takes the list
        for w in if which == 2 { vec![2, 1] } else { vec![which] } { if !o.forms[w].is_empty() { if let Some(d) = at(o.dir.join("Forms"), &o.forms[w].to_lowercase()) { return Ok(Found::Form(d, Some(m), format!("{}.{}.Форма.{}", o.kind.ru(), o.name, o.forms[w]))); } } }
        Ok(Found::Plain(m, which))
    }
    fn form_def(&self, dir: &std::path::Path, meta: Option<usize>, name: &str) -> Res<Rc<Def>> {
        if let Some(d) = self.forms.borrow().get(dir) { return Ok(d.clone()); }
        let cfg = &self.cfg;
        let p = dir.join("Ext/Form.xml");
        let t = crate::meta::read(&p)?;
        let d = crate::meta::parse(&p, &t)?;
        let r = d.root_element();
        let mut items = vec![];
        read_item(cfg, r, What::Form, 0, &mut items);
        let each = |g: &'static str, t: &'static str| child(r, g).into_iter().flat_map(|c| c.children()).filter(move |c| c.tag_name().name() == t);
        let attrs: Vec<Attr> = each("Attributes", "Attribute").map(|a| read_attr(cfg, a)).collect();
        let commands = each("Commands", "Command").map(|c| { let n = c.attribute("name").unwrap_or(""); Command { name: n.into(), low: n.to_lowercase(), title: text_of(c, "Title", &cfg.lang), tip: text_of(c, "ToolTip", &cfg.lang), action: txt(c, "Action").to_lowercase() } }).collect();
        let params = each("Parameters", "Parameter").map(|c| (c.attribute("name").unwrap_or("").to_string(), child(c, "Type").map(|t| crate::meta::type_of(cfg, t)).unwrap_or_default())).collect();
        let text = std::fs::read_to_string(dir.join("Ext/Form/Module.bsl")).unwrap_or_default();
        let ctx: HashSet<Rc<str>> = PROPS.into_iter().map(Rc::from).chain(attrs.iter().map(|a| Rc::from(&*a.low))).collect();
        let m = parse_module(name, &text, &ctx).map_err(|x| format!("{name}: {x}"))?;
        let module = (!m.methods.is_empty() || !m.vars.is_empty()).then(|| Rc::new(m));
        let d = Rc::new(Def { name: name.into(), meta, items, attrs, commands, params, module });
        self.forms.borrow_mut().insert(dir.into(), d.clone());
        Ok(d)
    }

    // ---- life
    /// Creates a form; `None`: its module refused. `params`: a structure or nothing.
    pub fn create_form(&self, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        let Found::Form(dir, meta, full) = self.find_form(name)? else { return Err(format!("Форма «{name}» не найдена").into()) };
        let def = self.form_def(&dir, meta, &full)?;
        let p = RefCell::new(vec![]);
        for n in ["Ключ", "Key", "ЗначениеКопирования", "CopyingValue", "Основание", "Basis", "ЗначенияЗаполнения", "FillingValues", "Отбор", "Filter", "РежимВыбора", "ChoiceMode", "ЗакрыватьПриВыборе", "CloseOnChoice", "ТекущаяСтрока", "CurrentRow"] {
            struct_put(&p, n, match n { "ЗначенияЗаполнения" | "FillingValues" | "Отбор" | "Filter" => Value::obj(Obj::Struct(Default::default())), "РежимВыбора" | "ChoiceMode" => Value::Bool(false), "ЗакрыватьПриВыборе" | "CloseOnChoice" => Value::Bool(true), _ => Value::Undefined })?;
        }
        if let Some(Holds::Object(m)) = def.attrs.iter().find(|a| a.main).map(|a| a.holds) { if self.meta(m).kind.stored() { for n in ["Ключ", "Key"] { struct_put(&p, n, Value::Ref(m, [0; 16]))?; } } }
        for (n, t) in &def.params { struct_put(&p, n, db::default(t))?; }
        if let Value::Obj(o) = params { if let Obj::Struct(s) = &**o { for n in s.borrow().iter() {
            struct_put(&p, &n.name, n.value.clone())?;
            // both languages name the same standard parameter
            const SAME: [(&str, &str); 8] = [("ключ", "key"), ("значениекопирования", "copyingvalue"), ("основание", "basis"), ("значениязаполнения", "fillingvalues"), ("отбор", "filter"), ("режимвыбора", "choicemode"), ("закрыватьпривыборе", "closeonchoice"), ("текущаястрока", "currentrow")];
            if let Some(x) = SAME.iter().find_map(|(a, b)| if *a == &*n.low { Some(b) } else if *b == &*n.low { Some(a) } else { None }) { struct_put(&p, x, n.value.clone())?; }
        } } }
        let params = Rc::new(Obj::Struct(p));
        let par = |n: &str| self.get(&Value::Obj(params.clone()), n).unwrap_or(Value::Undefined);
        let mut existing = None;
        let mut values = vec![];
        for a in &def.attrs {
            values.push(match a.holds {
                Holds::Object(m) if a.main => {
                    let v = match (par("ключ"), par("значениекопирования")) {
                        (Value::Ref(m, id), _) if id != [0; 16] => { let o = Value::Obj(self.new_data(m, Some(id))?); self.remember(&o); existing = Some(o.clone()); o }
                        (_, c @ Value::Ref(..)) if !matches!(c, Value::Ref(_, x) if x == [0; 16]) => { let c = self.call_method(&c, "ПолучитьОбъект", vec![])?; self.call_method(&c, "Скопировать", vec![])? }
                        _ => {
                            let o = self.new_data(m, None)?;
                            if self.meta(m).kind.stored() {
                                let basis = match par("основание") { Value::Undefined => par("значениязаполнения"), b => b };
                                let mut a = vec![basis.clone(), Value::Undefined, Value::Bool(true)];
                                self.event(&o, m, "обработказаполнения", &mut a)?;
                                if let (Value::Obj(s), true) = (&basis, matches!(a[2], Value::Bool(true))) { if let Obj::Struct(s) = &**s { for n in s.borrow().iter() { let _ = self.set(&Value::Obj(o.clone()), &n.low, n.value.clone()); } } }
                            }
                            Value::Obj(o)
                        }
                    };
                    if self.meta(m).kind == Kind::Document && existing.is_none() && matches!(self.get(&v, "дата")?, Value::Date(0)) { self.set(&v, "дата", Value::Date(crate::value::now()))? }
                    v
                }
                Holds::Object(m) => Value::Obj(self.new_data(m, None)?),
                Holds::Record(m) => { let r = self.new_record(m, None); if let (Value::Obj(k), true) = (par("ключ"), a.main) { if let Obj::Struct(k) = &*k { for n in k.borrow().iter() { let _ = self.row_set(&r, &n.low, n.value.clone()); } let _ = self.read_record(&r); } } Value::obj(Obj::RecordManager(r)) }
                Holds::Set(m) => Value::Obj(self.new_set(m, None)),
                Holds::Constants => { let s = RefCell::new(vec![]); for (i, o) in self.cfg.objects.iter().enumerate().filter(|o| o.1.kind == Kind::Constant) { struct_put(&s, &o.name, self.constant_shown(i)?)?; } Value::obj(Obj::Struct(s)) }
                Holds::List => {
                    let l = a.list.clone().unwrap_or_default();
                    let filter = Rc::new(Obj::Filters(Default::default()));
                    for (n, how, v) in l.filter { let x = self.add_filter(&filter, &n, v)?; self.set(&x, "видсравнения", Value::Sys("ВидСравненияКомпоновкиДанных".into(), how.into()))?; }
                    if let (Value::Obj(f), true) = (par("отбор"), a.main) { if let Obj::Struct(f) = &*f { for n in f.borrow().iter() { self.add_filter(&filter, &n.name, n.value.clone())?; } } }
                    Value::obj(Obj::List(List { table: Cell::new(l.table), text: RefCell::new(l.text), params: Rc::new(Obj::Struct(Default::default())), filter, order: l.order, rows: Default::default(), asked: Default::default(), unordered: Cell::new(false), stale: Cell::new(true), cut: Cell::new(false), find: Default::default() }))
                }
                Holds::Table => { let t = Table::default(); t.cols.borrow_mut().extend(a.cols.iter().map(col)); Value::obj(Obj::Table(t)) }
                Holds::Choice => Value::obj(Obj::Choice(choice_table())),
                Holds::Value => db::default(&a.ty),
                Holds::Sheet => Value::obj(Obj::Sheet(Default::default())),
                Holds::Text => Value::obj(Obj::Text(Default::default())),
                Holds::Unknown => Value::Undefined,
            });
        }
        let choosing = truth(&par("режимвыбора")).unwrap_or(false) || which_choice(name);
        let o = Rc::new(Obj::Form(Box::new(Form { items: RefCell::new(def.items.clone()), attrs: RefCell::new(def.attrs.clone()), commands: RefCell::new(def.commands.clone()), values: RefCell::new(values), params, vars: Default::default(), dirty: Cell::new(false), open: Cell::new(false), current: Cell::new(None), id: crate::value::hex(&db::new_id()), owner: RefCell::new(Value::Undefined), notify: RefCell::new(Value::Undefined), choosing: Cell::new(choosing), waits: Default::default(), def: def.clone() })));
        if let Some(m) = &def.module { self.run_body(m, &o)?; }
        if let Some(x) = existing { self.fire(&o, 0, "onreadatserver", vec![x])?; }
        if refused(&self.fire(&o, 0, "oncreateatserver", vec![Value::Bool(false), Value::Bool(true)])?) { return Ok(None); }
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
        }
        self.asks.borrow_mut().push(Ask::Open(o.clone()));
        Ok(true)
    }
    /// The form of an object, when the configuration has one. `None`: there is none.
    pub fn object_form(&self, meta: usize, id: Option<[u8; 16]>) -> Res<bool> {
        let m = self.meta(meta);
        let name = format!("{}.{}.ФормаОбъекта", m.kind.ru(), m.name);
        if matches!(self.find_form(&name)?, Found::Plain(..)) { return Ok(false); }
        let p = RefCell::new(vec![]);
        if let Some(id) = id { struct_put(&p, "Ключ", Value::Ref(meta, id))?; }
        if let Some(f) = self.create_form(&name, &Value::obj(Obj::Struct(p)))? { self.show_form(&f)?; }
        Ok(true)
    }
    /// Closes a form; false: its module refused, or the person has to say what to do with changes.
    pub fn close_form(&self, o: &Rc<Obj>, result: Value, force: bool) -> Res<bool> {
        let f = form(o);
        if !f.open.get() { return Ok(true); }
        if !force && refused(&self.fire(o, 0, "beforeclose", vec![Value::Bool(false), Value::Bool(false), Value::str(""), Value::Bool(true)])?) { return Ok(false); }
        f.open.set(false);
        self.opened.borrow_mut().retain(|x| !Rc::ptr_eq(x, o));
        self.asks.borrow_mut().push(Ask::Close(o.clone()));
        f.waits.borrow_mut().clear();
        self.drop_stored(&f.id);
        self.free_all(&f.id)?;
        self.fire(o, 0, "onclose", vec![Value::Bool(false)])?;
        let n = f.notify.replace(Value::Undefined);
        self.notify(&n, result)?;
        Ok(true)
    }
    /// Runs `ОписаниеОповещения`.
    pub fn notify(&self, n: &Value, result: Value) -> Res<()> {
        let Value::Obj(n) = n else { return Ok(()) };
        let Obj::Notify { method, target, extra } = &**n else { return Ok(()) };
        if method.is_empty() { return Ok(()); }
        match target {
            Value::Obj(t) if matches!(&**t, Obj::Form(_)) => { self.fire_method(t, method, vec![result, extra.clone()])?; }
            t => { self.call_method(t, method, vec![result, extra.clone()])?; }
        }
        Ok(())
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
    pub fn idle_at(&self) -> Option<Instant> { self.opened.borrow().iter().filter_map(|f| form(f).waits.borrow().iter().map(|w| w.next).min()).min() }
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
    fn item_value(o: &Rc<Obj>, i: usize) -> Value { Value::obj(Obj::Item(o.clone(), i)) }

    // ---- data
    /// The value a data path leads to.
    pub fn path_value(&self, o: &Rc<Obj>, path: &str) -> Res { self.go(Value::Obj(o.clone()), path) }
    fn go(&self, mut v: Value, path: &str) -> Res {
        for p in path.split('.').filter(|p| !p.is_empty()) { if matches!(v, Value::Undefined | Value::Null) { return Ok(Value::Undefined); } v = self.get(&v, p)?; }
        Ok(v)
    }
    /// The field a path leads to and whether it can be written. `None`: this version does not know the data.
    pub fn path_field(&self, o: &Rc<Obj>, path: &str) -> Option<(Field, bool)> {
        // `Элементы.Товары.ТекущиеДанные.Цена` is a field of the table
        let p: Vec<&str> = path.split('.').collect();
        if let ["items" | "элементы", t, "currentdata" | "текущиеданные", rest @ ..] = &p[..] { let i = form(o).items.borrow().iter().find(|i| i.low == *t && !i.gone)?.path.clone(); return if i.starts_with("items.") { None } else { self.path_field(o, &format!("{i}.{}", rest.join("."))) }; }
        let f = form(o);
        let attrs = f.attrs.borrow();
        let a = attrs.iter().find(|a| a.low == p[0])?;
        let own = |ty: &Ty| Field { title: a.title.clone(), name: a.name.clone(), low: a.low.clone(), ty: ty.clone(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false };
        let (mut at, mut fields, mut edit): (Field, &[Field], bool) = match a.holds {
            Holds::Unknown => return None,
            Holds::Object(m) | Holds::Record(m) | Holds::Set(m) => {
                let o = self.meta(m);
                if let Some(t) = p.get(1).and_then(|n| o.tabs.iter().find(|t| t.low == *n)) { if p.len() == 2 { return Some((Field { title: t.title.clone(), name: t.name.clone(), ..own(&Ty::default()) }, true)); } return self.deep(&t.fields, &p[2..], true); }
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
                let c = r.cols.iter().find(|c| c.0.to_lowercase() == p[1])?;
                return Some((Field { title: String::new(), name: c.0.clone(), ..own(&c.1) }, false));
            }
            Holds::Table => (own(&a.ty), &a.cols, true),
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
        let (Some(t), Some(row)) = (table, row) else { return self.path_value(o, &path) };
        let tp = form(o).items.borrow()[t].path.clone();
        let Some(rest) = path.strip_prefix(&tp).and_then(|r| r.strip_prefix('.')) else { return self.path_value(o, &path) };
        let v = self.path_value(o, &tp)?;
        if let Value::Obj(l) = &v { if let Obj::List(l) = &**l {
            let r = l.rows.borrow().clone();
            let (first, rest) = rest.split_once('.').unwrap_or((rest, ""));
            let Some(c) = list_col(&r, first) else { return Ok(Value::Undefined) };
            return self.go(r.rows.get(row).map_or(Value::Undefined, |r| r[c].clone()), rest);
        } }
        let r = self.nth(&v, row)?.unwrap_or(Value::Undefined);
        self.go(r, rest)
    }
    /// Reads a dynamic list again if it is stale; how many rows a table has.
    pub fn count_rows(&self, o: &Rc<Obj>, table: usize) -> Res<usize> {
        let p = form(o).items.borrow()[table].path.clone();
        let Value::Obj(v) = self.path_value(o, &p)? else { return Ok(0) };
        Ok(match &*v {
            Obj::List(l) => { self.read_list(l)?; l.rows.borrow().rows.len() }
            Obj::RecordSet(s) => s.rows.borrow().len(),
            Obj::Table(t) | Obj::Choice(t) => t.rows.borrow().len(),
            _ => 0,
        })
    }
    /// The dynamic list of a table.
    fn list_of(&self, o: &Rc<Obj>, table: usize) -> Res<Option<Rc<Obj>>> { let p = form(o).items.borrow()[table].path.clone(); Ok(match self.path_value(o, &p)? { Value::Obj(v) if matches!(&*v, Obj::List(_)) => Some(v), _ => None }) }
    pub fn is_list(&self, o: &Rc<Obj>, table: usize) -> bool { matches!(self.list_of(o, table), Ok(Some(_))) }
    pub fn list_cut(&self, o: &Rc<Obj>, table: usize) -> bool { matches!(self.list_of(o, table), Ok(Some(l)) if matches!(&*l, Obj::List(l) if l.cut.get())) }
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
        let (head, last) = path.rsplit_once('.').unwrap_or(("", &path));
        let to = match (table, row) {
            (Some(t), Some(r)) => { let tp = f.items.borrow()[t].path.clone(); let c = self.path_value(o, &tp)?; self.nth(&c, r)?.ok_or("Строки уже нет")? }
            _ => self.path_value(o, head)?,
        };
        if to.eq(&Value::Obj(o.clone())) && self.show_value(o, item, row)?.eq(&v) { return Ok(()); }
        self.set(&to, last, v)?;
        if let Some(t) = table { f.items.borrow_mut()[t].row = row; }
        f.current.set(Some(item));
        self.touched(o, &path);
        self.fire(o, item, "onchange", vec![Self::item_value(o, item)])?;
        if let Some(t) = table { self.fire(o, t, "onchange", vec![Self::item_value(o, t)])?; }
        Ok(())
    }
    /// Only the main attribute makes a form changed.
    fn touched(&self, o: &Rc<Obj>, path: &str) { let f = form(o); if f.attrs.borrow().iter().any(|a| a.main && !matches!(a.holds, Holds::List) && path.split('.').next() == Some(&a.low)) { f.dirty.set(true) } }
    /// The person moved to another row.
    pub fn stand(&self, o: &Rc<Obj>, table: usize, row: Option<usize>) -> Res<()> {
        let old = std::mem::replace(&mut form(o).items.borrow_mut()[table].row, row);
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
        f.current.set(Some(item));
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
        let Some(r) = form(o).items.borrow()[table].row else { return Ok(Value::Undefined) };
        if let Some(l) = self.list_of(o, table)? { if let Obj::List(l) = &*l { let x = l.rows.borrow(); return Ok(list_col(&x, "ссылка").and_then(|c| Some(x.rows.get(r)?[c].clone())).unwrap_or(Value::Undefined)); } }
        Ok(Value::int(r as i64))
    }
    fn current_data(&self, o: &Rc<Obj>, table: usize, row: Option<usize>) -> Res {
        let Some(r) = row else { return Ok(Value::Undefined) };
        if self.count_rows(o, table)? <= r { return Ok(Value::Undefined); }
        if let Some(l) = self.list_of(o, table)? { if let Obj::List(l) = &*l {
            let (x, s) = (l.rows.borrow(), RefCell::new(vec![]));
            for (c, v) in x.cols.iter().zip(&x.rows[r]) { struct_put(&s, &c.0, v.clone())?; if let Some(e) = std_en(&c.0.to_lowercase()) { struct_put(&s, e, v.clone())?; } }
            return Ok(Value::obj(Obj::Struct(s)));
        } }
        let p = form(o).items.borrow()[table].path.clone();
        Ok(self.nth(&self.path_value(o, &p)?, r)?.unwrap_or(Value::Undefined))
    }
    /// Adds a row as the person does; false: refused.
    pub fn add_row(&self, o: &Rc<Obj>, table: usize, copy: bool) -> Res<bool> {
        let f = form(o);
        let me = Self::item_value(o, table);
        if refused(&self.fire(o, table, "beforeaddrow", vec![me.clone(), Value::Bool(false), Value::Bool(copy), Value::Undefined, Value::Bool(false)])?.split_off(1)) { return Ok(false); }
        if let Some(l) = self.list_of(o, table)? {
            let Obj::List(l) = &*l else { return Ok(false) };
            let Some(m) = l.table.get() else { return Err("У списка нет основной таблицы".into()) };
            let p = RefCell::new(vec![]);
            if copy { struct_put(&p, "ЗначениеКопирования", self.current_ref(o, table)?)?; }
            return self.new_object(m, Value::obj(Obj::Struct(p))).map(|_| true);
        }
        let p = f.items.borrow()[table].path.clone();
        let c = self.path_value(o, &p)?;
        let from = if copy { self.current_data(o, table, f.items.borrow()[table].row)? } else { Value::Undefined };
        let r = self.call_method(&c, "Добавить", vec![])?;
        if copy && !matches!(from, Value::Undefined) { self.fill(&r, &from, None, Some("НомерСтроки".into()))?; }
        self.touched(o, &p);
        let n = self.count_rows(o, table)?;
        self.stand(o, table, Some(n - 1))?;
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
        if self.is_list(o, table) { return self.mark(&self.current_ref(o, table)?); }
        let p = f.items.borrow()[table].path.clone();
        self.call_method(&self.path_value(o, &p)?, "Удалить", vec![Value::int(r as i64)])?;
        self.touched(o, &p);
        let n = self.count_rows(o, table)?;
        f.items.borrow_mut()[table].row = n.checked_sub(1).map(|l| r.min(l));
        self.fire(o, table, "afterdeleterow", vec![me.clone()])?;
        self.fire(o, table, "onchange", vec![me])?;
        Ok(())
    }
    /// Sets or takes off the mark of deletion.
    fn mark(&self, v: &Value) -> Res<()> {
        let d = self.call_method(v, "ПолучитьОбъект", vec![])?;
        let on = truth(&self.get(&d, "пометкаудаления")?)?;
        self.call_method(&d, "УстановитьПометкуУдаления", vec![Value::Bool(!on)])?;
        self.refresh_lists();
        Ok(())
    }
    fn new_object(&self, m: usize, params: Value) -> Res<()> {
        let o = self.meta(m);
        let name = format!("{}.{}.ФормаОбъекта", o.kind.ru(), o.name);
        if matches!(self.find_form(&name)?, Found::Plain(..)) { self.asks.borrow_mut().push(Ask::Object(m, None)); return Ok(()); }
        if let Some(f) = self.create_form(&name, &params)? { self.show_form(&f)?; }
        Ok(())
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
                if c.action.is_empty() { return Err(format!("У команды «{}» нет обработчика", c.name).into()); }
                let s = RefCell::new(vec![]);
                for (n, v) in [("Имя", &c.name), ("Name", &c.name), ("Заголовок", &c.title), ("Title", &c.title)] { struct_put(&s, n, Value::str(v))?; }
                self.fire_method(o, &c.action, vec![Value::obj(Obj::Struct(s))]).map(|_| ())
            }
            ["form", "standardcommand", n] => {
                let list = f.items.borrow().iter().position(|i| i.what == What::Table && !i.gone).filter(|t| self.is_list(o, *t));
                match n {
                    "write" => self.write_form(o, None).map(|_| ()),
                    "post" => self.write_form(o, Some("Проведение")).map(|_| ()),
                    "undoposting" => self.write_form(o, Some("ОтменаПроведения")).map(|_| ()),
                    "writeandclose" | "postandclose" => { if self.write_form(o, (n == "postandclose").then_some("Проведение"))? { self.close_form(o, Value::Undefined, false)?; } Ok(()) }
                    "close" | "cancel" => { if !f.dirty.get() { self.close_form(o, Value::Undefined, false)?; } else { self.asks.borrow_mut().push(Ask::Close(o.clone())) } Ok(()) }
                    "ok" | "yes" | "no" | "abort" | "retry" | "ignore" => { let v = crate::builtins::enum_value("КодВозвратаДиалога", n).map_or(Value::Undefined, |v| Value::Sys("КодВозвратаДиалога".into(), v.into())); self.close_form(o, v, false).map(|_| ()) }
                    "reread" => { let v = self.main_value(o)?; self.call_method(&v, "Прочитать", vec![])?; f.dirty.set(false); self.fire(o, 0, "onreadatserver", vec![v]).map(|_| ()) }
                    "setdeletionmark" if list.is_none() => { let v = self.main_value(o)?; let on = truth(&self.get(&v, "пометкаудаления")?)?; self.call_method(&v, "УстановитьПометкуУдаления", vec![Value::Bool(!on)])?; self.refresh_lists(); Ok(()) }
                    "delete" if list.is_none() => { let v = self.main_value(o)?; self.call_method(&v, "Удалить", vec![])?; self.refresh_lists(); self.close_form(o, Value::Undefined, true).map(|_| ()) }
                    "copy" if list.is_none() => { let v = self.main_value(o)?; let r = self.get(&v, "ссылка")?; let Value::Ref(m, id) = r else { return no() }; if id == [0; 16] { return Err("Сначала запишите объект".into()); } let s = RefCell::new(vec![]); struct_put(&s, "ЗначениеКопирования", r)?; self.new_object(m, Value::obj(Obj::Struct(s))) }
                    _ => match list { Some(t) => self.table_command(o, t, n, name), None => no() },
                }
            }
            ["form", "item", t, "standardcommand", n] => { let i = f.items.borrow().iter().position(|i| i.low == t && !i.gone); match i { Some(i) if f.items.borrow()[i].what == What::Table => self.table_command(o, i, n, name), _ => no() } }
            [k, m, "standardcommand", n] => {
                let m = kind(k).and_then(|k| self.cfg.find(k, m)).ok_or_else(|| format!("Команда «{name}» не найдена"))?;
                match n { "create" => self.new_object(m, Value::Undefined), "open" | "openlist" => self.open_named(&format!("{}.{}.{}", self.meta(m).kind.ru(), self.meta(m).name, if n == "open" { "Форма" } else { "ФормаСписка" }), &Value::Undefined).map(|_| ()), _ => no() }
            }
            [_, _, "command", _] | ["commoncommand", _] => {
                let n: Vec<&str> = name.split('.').collect();
                let dir = if n.len() == 2 { self.cfg.root.join("CommonCommands").join(n[1]) } else { kind(p[0]).and_then(|k| self.cfg.find(k, p[1])).map(|m| self.meta(m).dir.join("Commands").join(n[3])).ok_or_else(|| format!("Команда «{name}» не найдена"))? };
                let t = std::fs::read_to_string(dir.join("Ext/CommandModule.bsl")).map_err(|x| format!("Команда «{name}»: {x}"))?;
                let m = Rc::new(parse_module(name, &t, &HashSet::new()).map_err(|x| format!("{name}: {x}"))?);
                let h = ["обработкакоманды", "commandprocessing"].into_iter().find(|h| m.method(h).is_some()).ok_or_else(|| format!("Команда «{name}»: нет ОбработкаКоманды"))?;
                let s = RefCell::new(vec![]);
                for (n, v) in [("Источник", Value::Obj(o.clone())), ("Source", Value::Obj(o.clone())), ("Уникальность", Value::Undefined), ("Uniqueness", Value::Undefined), ("Окно", Value::Undefined), ("Window", Value::Undefined), ("НавигационнаяСсылка", Value::Undefined), ("URL", Value::Undefined)] { struct_put(&s, n, v)?; }
                let param = match self.main_value(o) { Ok(v) => self.get(&v, "ссылка").unwrap_or(Value::Undefined), Err(_) => Value::Undefined };
                self.call_module(m.clone(), h, &mut [param, Value::obj(Obj::Struct(s))][..m.method(h).map_or(0, |x| x.params.len().min(2))].to_vec(), None).map(|_| ())
            }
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
            "change" => { let r = self.current_ref(o, t)?; self.show_ref(&r) }
            "choose" => { let r = self.current_ref(o, t)?; self.chosen(o, r) }
            "refresh" => { if let Some(l) = self.list_of(o, t)? { if let Obj::List(l) = &*l { l.stale.set(true) } } Ok(()) }
            "post" | "undoposting" => { let r = self.current_ref(o, t)?; if matches!(r, Value::Undefined) { return Ok(()); } let d = self.call_method(&r, "ПолучитьОбъект", vec![])?; self.call_method(&d, "Записать", vec![Value::Sys("РежимЗаписиДокумента".into(), if n == "post" { "Проведение" } else { "ОтменаПроведения" }.into())])?; self.refresh_lists(); Ok(()) }
            "moveup" | "movedown" => {
                let (Some(r), c) = (row, self.count_rows(o, t)?) else { return Ok(()) };
                let to = if n == "moveup" { r.checked_sub(1) } else { Some(r + 1).filter(|x| *x < c) };
                if let Some(to) = to { self.call_method(&self.path_value(o, &path)?, "Сдвинуть", vec![Value::int(r as i64), Value::int(to as i64 - r as i64)])?; f.items.borrow_mut()[t].row = Some(to); self.touched(o, &path); }
                Ok(())
            }
            "sortlistasc" | "sortlistdesc" => { let i = f.current.get().filter(|i| self.table_of(o, *i) == Some(t)); if let Some(c) = i.and_then(|i| f.items.borrow()[i].path.rsplit('.').next().map(str::to_string)) { self.call_method(&self.path_value(o, &path)?, "Сортировать", vec![Value::str(&format!("{c}{}", if n == "sortlistdesc" { " УБЫВ" } else { "" }))])?; } Ok(()) }
            _ => Err(format!("Команда «{name}» пока не поддерживается").into()),
        }
    }
    /// The standard commands an automatic bar has: name, heading. The first one is the main button.
    pub fn standard(&self, o: &Rc<Obj>) -> Vec<(&'static str, &'static str)> {
        let f = form(o);
        let r = match f.attrs.borrow().iter().find(|a| a.main).map(|a| a.holds) {
            Some(Holds::Object(m)) => match self.meta(m).kind { Kind::Document => vec![("PostAndClose", "Провести и закрыть"), ("Write", "Записать"), ("Post", "Провести")], k if k.stored() => vec![("WriteAndClose", "Записать и закрыть"), ("Write", "Записать")], _ => vec![] },
            Some(Holds::Record(_) | Holds::Set(_) | Holds::Constants) => vec![("WriteAndClose", "Записать и закрыть"), ("Write", "Записать")],
            Some(Holds::List) if f.choosing.get() => vec![("Choose", "Выбрать"), ("Create", "Создать")],
            Some(Holds::List) => vec![("Create", "Создать")],
            _ => vec![],
        };
        r
    }
    pub fn main_value(&self, o: &Rc<Obj>) -> Res { let f = form(o); let i = f.attrs.borrow().iter().position(|a| a.main && a.holds != Holds::List); i.map(|i| f.values.borrow()[i].clone()).ok_or_else(|| "У формы нет основного реквизита".into()) }
    /// Writes the main attribute with all the events; false: refused, messages say why.
    pub fn write_form(&self, o: &Rc<Obj>, mode: Option<&str>) -> Res<bool> {
        let f = form(o);
        let v = self.main_value(o)?;
        let Value::Obj(x) = &v else { return Err("Нечего записывать".into()) };
        let doc = matches!(&**x, Obj::Data(d) if self.meta(d.meta).kind == Kind::Document);
        let mode = if doc { Some(mode.unwrap_or("Запись")) } else { None };
        let how = mode.map(|m| Value::Sys("РежимЗаписиДокумента".into(), m.into()));
        let p = RefCell::new(vec![]);
        if let Some(m) = &how { struct_put(&p, "РежимЗаписи", m.clone())?; struct_put(&p, "WriteMode", m.clone())?; }
        let p = Value::obj(Obj::Struct(p));
        if refused(&self.fire(o, 0, "beforewrite", vec![Value::Bool(false), p.clone()])?) { return Ok(false); }
        // a document that is only saved may be unfinished
        if (!doc || mode == Some("Проведение")) && !self.check_form(o)? { return Ok(false); }
        let new = if let Obj::Data(d) = &**x { d.is_new.get() } else { false };
        let mut no = false;
        let r = self.atomic(|| {
            if refused(&self.fire(o, 0, "beforewriteatserver", vec![Value::Bool(false), v.clone(), p.clone()])?) { no = true; return Err("".into()); }
            match &**x {
                Obj::Data(_) => self.write_data(x, how.clone(), None)?,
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
    fn check_form(&self, o: &Rc<Obj>) -> Res<bool> {
        let list = Value::obj(Obj::Array(Default::default()));
        if refused(&self.fire(o, 0, "fillcheckprocessingatserver", vec![Value::Bool(false), list])?) { return Ok(false); }
        match self.main_value(o) { Ok(Value::Obj(x)) => match &*x { Obj::Data(d) if self.meta(d.meta).kind != Kind::Constant => truth(&self.call_method(&Value::Obj(x.clone()), "ПроверитьЗаполнение", vec![])?), _ => Ok(true) }, _ => Ok(true) }
    }
    /// `ОткрытьФорму`: a form that is created and shown; an object without a form goes to the window.
    pub fn open_named(&self, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        if let Found::Plain(m, which) = self.find_form(name)? {
            let key = if let Value::Obj(p) = params { self.get(&Value::Obj(p.clone()), "ключ").or_else(|_| self.get(params, "key")).ok() } else { None };
            self.asks.borrow_mut().push(match (which, key) { (0 | 3, Some(Value::Ref(m, id))) => Ask::Object(m, Some(id).filter(|i| *i != [0; 16])), (0 | 3, _) if self.meta(m).kind.stored() => Ask::Object(m, None), _ => Ask::Section(m) });
            return Ok(None);
        }
        let Some(f) = self.create_form(name, params)? else { return Ok(None) };
        Ok(Some(f))
    }

    // ---- for drawing
    pub fn show_text(&self, o: &Rc<Obj>, item: usize, row: Option<usize>) -> String {
        let f = form(o).items.borrow()[item].format.clone();
        let v = match self.show_value(o, item, row) { Ok(v) => v, Err(_) => return String::new() };
        if f.is_empty() {
            // the type of its field says how many digits a number has
            let ty = if matches!(v, Value::Num(_)) { let p = form(o).items.borrow()[item].path.clone(); self.path_field(o, &p).map(|f| f.0.ty) } else { None };
            crate::ui::show_field(self, &v, &ty.unwrap_or_default())
        } else { self.format(&v, &f).map(|v| v.text()).unwrap_or_default() }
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
            const T: [(&str, &str); 25] = [("write", "Записать"), ("writeandclose", "Записать и закрыть"), ("post", "Провести"), ("postandclose", "Провести и закрыть"), ("undoposting", "Отменить проведение"), ("close", "Закрыть"), ("cancel", "Отмена"), ("reread", "Перечитать"), ("setdeletionmark", "Пометить на удаление"), ("delete", "Удалить"), ("copy", "Скопировать"), ("create", "Создать"), ("change", "Изменить"), ("choose", "Выбрать"), ("refresh", "Обновить"), ("add", "Добавить"), ("moveup", "Вверх"), ("movedown", "Вниз"), ("ok", "ОК"), ("yes", "Да"), ("no", "Нет"), ("print", "Печать"), ("find", "Найти"), ("sortlistasc", "По возрастанию"), ("sortlistdesc", "По убыванию")];
            if low.contains("standardcommand") { if let Some(t) = T.iter().find(|t| t.0 == last).filter(|_| !matches!(last, "create" | "open") || low.starts_with("form")) { return t.1.into(); } }
            let mut p = low.split('.');
            if let Some(m) = p.next().and_then(kind).and_then(|k| self.cfg.find(k, p.next()?)) { return if low.contains(".standardcommand.") { crate::ui::title(self, m) } else { crate::ui::label(i.command.rsplit('.').next().unwrap_or("")) }; }
            return i.name;
        }
        if !i.path.is_empty() { if let Some((x, _)) = self.path_field(o, &i.path) { return x.label(); } }
        if i.field() || i.what == What::Table { crate::ui::label(&i.name) } else { String::new() }
    }
    /// The heading of the window of a form.
    pub fn form_title(&self, o: &Rc<Obj>) -> String {
        let f = form(o);
        let own = f.items.borrow()[0].title.clone();
        if let Ok(Value::Obj(x)) = self.main_value(o) { if let Obj::Data(d) = &*x { if self.meta(d.meta).kind.stored() {
            if d.is_new.get() { return format!("{} (новый)", if own.is_empty() { crate::ui::title(self, d.meta) } else { own }); }
            let t = self.text(&Value::Ref(d.meta, d.id.get())).unwrap_or_default();
            return if own.is_empty() { t } else { format!("{own}: {t}") };
        } } }
        if !own.is_empty() { return own; }
        f.def.meta.map_or_else(|| crate::ui::label(f.def.name.rsplit('.').next().unwrap_or("")), |m| crate::ui::title(self, m))
    }
    /// Whether a person can change what an element shows.
    pub fn editable(&self, o: &Rc<Obj>, item: usize) -> bool {
        let i = form(o).items.borrow();
        let mut k = item;
        loop { if i[k].read_only || !i[k].enabled { return false; } if k == 0 { break } k = i[k].parent }
        let path = i[item].path.clone();
        drop(i);
        self.path_field(o, &path).is_some_and(|f| f.1)
    }
    /// The button beside a field: the module chooses, else the form of choice of the type.
    pub fn start_choice(&self, o: &Rc<Obj>, item: usize) -> Res<()> {
        let me = Self::item_value(o, item);
        let a = self.fire(o, item, "startchoice", vec![me.clone(), Value::Undefined, Value::Bool(true)])?;
        if !matches!(a[2], Value::Bool(true)) { return Ok(()); }
        let path = form(o).items.borrow()[item].path.clone();
        let Some((x, _)) = self.path_field(o, &path) else { return Ok(()) };
        let [m] = x.ty.refs[..] else { return Ok(()) };
        let m = self.meta(m);
        let p = RefCell::new(vec![]);
        struct_put(&p, "РежимВыбора", Value::Bool(true))?;
        if let Some(f) = self.open_named(&format!("{}.{}.ФормаВыбора", m.kind.ru(), m.name), &Value::obj(Obj::Struct(p)))? { *form(&f).owner.borrow_mut() = me; self.show_form(&f)?; }
        Ok(())
    }

    // ---- lists
    fn add_filter(&self, f: &Rc<Obj>, field: &str, v: Value) -> Res {
        let Obj::Filters(f) = &**f else { return Ok(Value::Undefined) };
        let s = RefCell::new(vec![]);
        for (n, v) in [("ЛевоеЗначение", Value::Sys("ПолеКомпоновкиДанных".into(), field.into())), ("ВидСравнения", Value::Sys("ВидСравненияКомпоновкиДанных".into(), if matches!(&v, Value::Obj(_)) { "ВСписке" } else { "Равно" }.into())), ("ПравоеЗначение", v), ("Использование", Value::Bool(true)), ("Представление", Value::str("")), ("РежимОтображения", Value::Undefined), ("ИдентификаторПользовательскойНастройки", Value::str(""))] { struct_put(&s, n, v)?; }
        let v = Value::obj(Obj::Struct(s));
        f.borrow_mut().push(v.clone());
        Ok(v)
    }
    /// Reads the list when it is stale or its filter, text or parameters are not what was read.
    fn read_list(&self, l: &List) -> Res<()> {
        let (query, params) = self.list_query(l)?;
        let same = { let (q, p) = &*l.asked.borrow(); *q == query && p.len() == params.len() && p.iter().zip(&params).all(|(a, b)| a.low == b.low && a.value.eq(&b.value)) };
        if same && !l.stale.get() { return Ok(()) }
        // a list that failed is not remembered: the error is seen until its cause is gone
        l.stale.set(true);
        let r = match self.leniently(|| self.query(&query, &Rc::new(Obj::Struct(RefCell::new(params.clone()))))) {
            Ok(r) => r,
            // the query of the list may not select the field of the usual order
            Err(_) if !l.unordered.get() => { l.unordered.set(true); return self.read_list(l); }
            Err(x) => return Err(x),
        };
        let mut r = r.into_iter().next_back().unwrap_or_default();
        l.cut.set(r.rows.len() > LIMIT);
        r.rows.truncate(LIMIT);
        *l.rows.borrow_mut() = Rc::new(r);
        *l.asked.borrow_mut() = (query, params);
        l.stale.set(false);
        Ok(())
    }
    fn list_query(&self, l: &List) -> Res<(String, Vec<Named>)> {
        let mut params: Vec<Named> = vec![];
        let put = |p: &mut Vec<Named>, n: &str, v: Value| p.push(Named { name: n.into(), low: n.to_lowercase().into(), value: v });
        if let Obj::Struct(s) = &*l.params { for n in s.borrow().iter() { put(&mut params, &n.name, n.value.clone()) } }
        let text = plain_query(&l.text.borrow());
        // a parameter nobody has set is empty
        for n in text.split('&').skip(1).map(|t| t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>()) { if !params.iter().any(|p| *p.low == n.to_lowercase()) { put(&mut params, &n, Value::Undefined) } }
        let mut cond = vec![];
        if let Obj::Filters(f) = &*l.filter { for (k, x) in f.borrow().iter().enumerate() {
            let g = |n: &str| self.get(x, n);
            if !truth(&g("использование")?)? { continue; }
            let (field, v, n) = (format!("Т.{}", self.text(&g("левоезначение")?)?), g("правоезначение")?, format!("Отбор{k}"));
            let how = match g("видсравнения")? { Value::Sys(_, h) => h.to_string(), _ => "Равно".into() };
            match how.as_str() {
                "Заполнено" => cond.push(format!("НЕ ЕСТЬNULL({field}, НЕОПРЕДЕЛЕНО) = НЕОПРЕДЕЛЕНО")), "НеЗаполнено" => cond.push(format!("ЕСТЬNULL({field}, НЕОПРЕДЕЛЕНО) = НЕОПРЕДЕЛЕНО")),
                h => { cond.push(crate::dcs_run::condition(h, &field, &n).ok_or_else(|| format!("Отбор списка «{h}» пока не поддерживается"))?); put(&mut params, &n, crate::dcs_run::operand(self, h, v)?) }
            }
        } }
        let find = l.find.borrow();
        if !find.is_empty() {
            let rows = l.rows.borrow();
            let (c, p) = crate::ui::sought(&self.cfg, rows.cols.iter().map(|c| (format!("Т.{}", c.0), &c.1)), &find);
            cond.push(c);
            params.extend(p);
        }
        let filter = if cond.is_empty() { String::new() } else { format!(" ГДЕ {}", cond.join(" И ")) };
        let top = LIMIT + 1;
        let order = |d: Vec<String>| if d.is_empty() { String::new() } else { format!(" УПОРЯДОЧИТЬ ПО {}", d.join(", ")) };
        let mut by: Vec<String> = l.order.iter().map(|(f, d)| format!("Т.{f}{}", if *d { " УБЫВ" } else { "" })).collect();
        // nobody has said how: the newest first, because only the first rows are read, and names by the alphabet
        if by.is_empty() && !l.unordered.get() && order_at(&text).is_none() { if let Some(m) = l.table.get().map(|t| self.meta(t)) { by.extend([("дата", "Т.Дата УБЫВ"), ("период", "Т.Период УБЫВ"), ("наименование", "Т.Наименование")].iter().find(|x| m.field(x.0).is_some()).map(|x| x.1.to_string())) } }
        let query = if text.trim().is_empty() {
            let m = self.meta(l.table.get().ok_or("У динамического списка нет основной таблицы")?);
            let f: Vec<String> = m.fields.iter().filter(|f| f.role != Role::Sub).map(|f| format!("Т.{0} КАК {0}", f.name)).collect();
            format!("ВЫБРАТЬ ПЕРВЫЕ {top} {} ИЗ {}.{} КАК Т{filter}{}", f.join(", "), m.kind.ru(), m.name, order(by))
        } else {
            let (before, last) = text.trim().trim_end_matches(';').rsplit_once(';').map_or(("", text.trim().trim_end_matches(';')), |x| x);
            let at = order_at(last);
            if filter.is_empty() && by.is_empty() { text.clone() } else { format!("{before}{}ВЫБРАТЬ ПЕРВЫЕ {top} * ИЗ ({}) КАК Т{filter}{}", if before.is_empty() { "" } else { ";" }, &last[..at.unwrap_or(last.len())], order(by)) }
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
            "автозаголовок" | "autotitle" => Value::Bool(true),
            "модифицированность" | "modified" => Value::Bool(f.dirty.get()),
            "толькопросмотр" | "readonly" => root(&|i| Value::Bool(i.read_only)),
            "доступность" | "enabled" => root(&|i| Value::Bool(i.enabled)),
            "режимвыбора" | "choicemode" => Value::Bool(f.choosing.get()),
            "имяформы" | "formname" => Value::str(&f.def.name),
            "владелецформы" | "formowner" => f.owner.borrow().clone(),
            "закрыватьпривыборе" | "closeonchoice" => self.get(&Value::Obj(f.params.clone()), "закрыватьпривыборе")?,
            "текущийэлемент" | "currentitem" => f.current.get().map_or(Value::Undefined, |i| Self::item_value(o, i)),
            "уникальныйидентификатор" | "uuid" => Value::str(&f.id),
            "описаниеоповещенияозакрытии" | "onclosenotifydescription" => f.notify.borrow().clone(),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn form_set(&self, o: &Rc<Obj>, low: &str, v: Value) -> Res<()> {
        let f = form(o);
        let i = f.attrs.borrow().iter().position(|a| a.low == low).map(|i| (i, f.attrs.borrow()[i].ty.clone(), f.attrs.borrow()[i].holds));
        if let Some((i, ty, h)) = i { f.values.borrow_mut()[i] = if h == Holds::Value { db::fit(&ty, &v) } else { v }; return Ok(()); }
        match low {
            "заголовок" | "title" => { let t = self.text(&v)?; f.items.borrow_mut()[0].title = t }
            "автозаголовок" | "autotitle" => {}
            "модифицированность" | "modified" => f.dirty.set(truth(&v)?),
            "толькопросмотр" | "readonly" => f.items.borrow_mut()[0].read_only = truth(&v)?,
            "доступность" | "enabled" => f.items.borrow_mut()[0].enabled = truth(&v)?,
            "режимвыбора" | "choicemode" => f.choosing.set(truth(&v)?),
            "закрыватьпривыборе" | "closeonchoice" => self.set(&Value::Obj(f.params.clone()), "закрыватьпривыборе", v)?,
            "текущийэлемент" | "currentitem" => if let Value::Obj(x) = &v { if let Obj::Item(_, i) = &**x { f.current.set(Some(*i)) } },
            "описаниеоповещенияозакрытии" | "onclosenotifydescription" => *f.notify.borrow_mut() = v,
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        Ok(())
    }
    pub(crate) fn form_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let f = form(o);
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).cloned().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        Ok(Some(match low {
            "закрыть" | "close" => { self.close_form(o, arg(0).cloned().unwrap_or(Value::Undefined), false)?; Value::Undefined }
            "открыть" | "open" => { self.show_form(o)?; Value::Undefined }
            "открыта" | "isopen" => Value::Bool(f.open.get()),
            "записать" | "write" => {
                let mode = match arg(0) { Some(Value::Obj(s)) if matches!(&**s, Obj::Struct(_)) => match self.get(&Value::Obj(s.clone()), "режимзаписи").or_else(|_| self.get(&Value::Obj(s.clone()), "writemode")) { Ok(Value::Sys(_, m)) => Some(m.to_string()), _ => None }, _ => None };
                Value::Bool(self.write_form(o, mode.as_deref())?)
            }
            "прочитать" | "read" => { let v = self.main_value(o)?; self.call_method(&v, "Прочитать", vec![])?; f.dirty.set(false); self.fire(o, 0, "onreadatserver", vec![v])?; Value::Undefined }
            "проверитьзаполнение" | "checkfilling" => Value::Bool(self.check_form(o)?),
            "реквизитформывзначение" | "formattributetovalue" => { let v = self.path_value(o, &self.text(&need(0)?)?.to_lowercase())?; match &v { Value::Obj(x) if matches!(&**x, Obj::Table(_)) => self.call_method(&v, "Скопировать", vec![])?, _ => v } }
            "данныеформывзначение" | "formdatatovalue" => { let v = need(0)?; match &v { Value::Obj(x) if matches!(&**x, Obj::Table(_)) => self.call_method(&v, "Скопировать", vec![])?, _ => v } }
            "значениевреквизитформы" | "valuetoformattribute" => {
                let (v, path) = (need(0)?, self.text(&need(1)?)?.to_lowercase());
                self.put_data(o, &path, v)?;
                Value::Undefined
            }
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
            "получитьреквизиты" | "getattributes" => return Err("Метод формы пока не поддерживается".into()),
            _ => match f.def.module.clone().filter(|m| m.method(low).is_some_and(|x| x.export)) { Some(m) => return self.call_module(m, low, &mut a.to_vec(), Some(o.clone())).map(Some), None => return Ok(None) },
        }))
    }
    fn put_data(&self, o: &Rc<Obj>, path: &str, v: Value) -> Res<()> {
        let old = self.path_value(o, path)?;
        if matches!((&old, &v), (Value::Obj(a), Value::Obj(b)) if !Rc::ptr_eq(a, b) && matches!((&**a, &**b), (Obj::Table(_) | Obj::RecordSet(_), _))) { return self.copy_data(&v, &old); }
        if !path.contains('.') { return self.form_set(o, path, v); }
        Ok(())
    }
    /// Rows go into the columns that are there.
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
            _ => self.fill(to, from, None, None),
        }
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
            if let Some((t, c)) = p.rsplit_once('.') { if let Value::Obj(x) = self.path_value(o, t)? { if let Obj::Table(x) = &*x { self.columns_method(x, "удалить", &[Value::str(c)])?; } } if let Some(a) = f.attrs.borrow_mut().iter_mut().find(|a| a.low == t) { a.cols.retain(|x| x.low != c) } }
            else if let Some(i) = f.attrs.borrow().iter().position(|a| a.low == p) { f.values.borrow_mut().remove(i); f.attrs.borrow_mut().remove(i); }
        }
        for x in each(add)? {
            let Value::Obj(x) = &x else { return Err("Нужен РеквизитФормы".into()) };
            let Obj::NewAttr { name, ty, path, title } = &**x else { return Err("Нужен РеквизитФормы".into()) };
            let field = Field { title: title.clone(), name: name.clone(), low: name.to_lowercase(), ty: ty.clone(), role: Role::Attr, required: false, side: "", flag: String::new(), index: false };
            if path.is_empty() {
                let table = ty.any;
                let v = if table { Value::obj(Obj::Table(Table::default())) } else { db::default(ty) };
                f.attrs.borrow_mut().push(Attr { name: name.clone(), low: field.low, title: title.clone(), ty: ty.clone(), holds: if table { Holds::Table } else { Holds::Value }, main: false, cols: vec![], list: None, tag: String::new() });
                f.values.borrow_mut().push(v);
            } else {
                let p = path.to_lowercase();
                let Value::Obj(t) = self.path_value(o, &p)? else { return Err(format!("Реквизит «{path}» не найден").into()) };
                let Obj::Table(t) = &*t else { return Err(format!("Колонку в «{path}» добавить нельзя: пока только в таблицу значений").into()) };
                for r in t.rows.borrow().iter() { if let Obj::Row(_, v) = &**r { v.borrow_mut().push(db::default(ty)) } }
                t.cols.borrow_mut().push(col(&field));
                if let Some(a) = f.attrs.borrow_mut().iter_mut().find(|a| a.low == p) { a.cols.push(field) }
            }
        }
        Ok(())
    }

    pub(crate) fn items_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> { form(o).items.borrow().iter().skip(1).position(|i| i.low == low && !i.gone).map(|i| Self::item_value(o, i + 1)) }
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
                if self.items_get(o, &n.to_lowercase()).is_some() { return Err(format!("Элемент «{n}» уже есть").into()); }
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
            "отображатьзаголовок" | "showtitle" => Value::Bool(i.show_title), "путькданным" | "datapath" => Value::str(&i.path), "имякоманды" | "commandname" => Value::str(&i.command),
            "ширина" | "width" => Value::int(i.width as i64), "высота" | "height" => Value::int(i.height as i64), "формат" | "format" => Value::str(&i.format),
            "родитель" | "parent" => Self::item_value(o, i.parent),
            "подчиненныеэлементы" | "childitems" => Value::obj(Obj::Array(RefCell::new(i.kids.iter().map(|k| Self::item_value(o, *k)).collect()))),
            "текущаястрока" | "currentrow" if i.what == What::Table => self.current_ref(o, k)?,
            "текущиеданные" | "currentdata" if i.what == What::Table => self.current_data(o, k, i.row)?,
            "выделенныестроки" | "selectedrows" if i.what == What::Table => { let r = self.current_ref(o, k)?; Value::obj(Obj::Array(RefCell::new(if matches!(r, Value::Undefined) { vec![] } else { vec![r] }))) }
            "текущаястраница" | "currentpage" if i.what == What::Pages => i.row.or(i.kids.first().copied()).map_or(Value::Undefined, |p| Self::item_value(o, p)),
            "списоквыбора" | "choicelist" => match i.look.iter().find(|x| x.0 == "списоквыбора") { Some(x) => x.1.clone(), None => {
                let t = choice_table();
                for (v, p) in &i.choices { t.push(vec![v.clone(), Value::str(p), Value::Bool(false), Value::Undefined]); }
                let v = Value::obj(Obj::Choice(t));
                f.items.borrow_mut()[k].look.push(("списоквыбора".into(), v.clone()));
                v
            } },
            _ => match i.look.iter().find(|x| x.0 == low) { Some(x) => x.1.clone(), None if LOOKS.contains(&low) => Value::Undefined, None => return Err("Поле объекта не обнаружено".into()) },
        })
    }
    pub(crate) fn item_set(&self, o: &Rc<Obj>, k: usize, low: &str, v: Value) -> Res<()> {
        let f = form(o);
        if matches!(low, "текущаястрока" | "currentrow") {
            let row = match &v {
                Value::Num(_) => Some(crate::interp::idx(&v)?),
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
            "многострочныйрежим" | "multiline" => i.multiline = truth(&v)?, "режимпароля" | "passwordmode" => i.password = truth(&v)?, "гиперссылка" | "hyperlink" => i.link = truth(&v)?,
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
            _ => return Err("Поле объекта не обнаружено".into()),
        }
        Ok(())
    }
    pub(crate) fn item_call(&self, o: &Rc<Obj>, k: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let what = form(o).items.borrow()[k].what;
        Ok(Some(match low {
            "получитьвыделенныеобласти" | "getselectedareas" => { let p = form(o).items.borrow()[k].path.clone(); match self.path_value(o, &p)? { Value::Obj(s) => self.selected(&s), _ => Value::obj(Obj::Array(Default::default())) } }
            "обновить" | "refresh" if what == What::Table => { self.table_command(o, k, "refresh", "")?; Value::Undefined }
            "данныестроки" | "rowdata" if what == What::Table => {
                let v = a.first().ok_or("Недостаточно фактических параметров")?;
                let r = match v { Value::Num(_) => Some(crate::interp::idx(v)?), Value::Ref(..) => { let Some(l) = self.list_of(o, k)? else { return Ok(Some(Value::Undefined)) }; self.count_rows(o, k)?; let Obj::List(l) = &*l else { return Ok(None) }; let x = l.rows.borrow(); list_col(&x, "ссылка").and_then(|c| x.rows.iter().position(|r| r[c].eq(v))) } _ => None };
                self.current_data(o, k, r)?
            }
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
    pub(crate) fn commands_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let n = self.text(a.first().unwrap_or(&Value::Undefined))?;
        Ok(Some(match low {
            "добавить" | "add" => { let mut c = form(o).commands.borrow_mut(); c.push(Command { low: n.to_lowercase(), title: String::new(), tip: String::new(), action: String::new(), name: n }); Value::obj(Obj::Command(o.clone(), c.len() - 1)) }
            "найти" | "find" => self.commands_get(o, &n.to_lowercase()).unwrap_or(Value::Undefined),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn command_set(&self, o: &Rc<Obj>, k: usize, low: &str, v: Value) -> Res<()> {
        let t = self.text(&v)?;
        let c = &mut form(o).commands.borrow_mut()[k];
        match low { "действие" | "action" => c.action = t.to_lowercase(), "заголовок" | "title" => c.title = t, "подсказка" | "tooltip" => c.tip = t, "картинка" | "picture" | "отображение" | "representation" | "изменяетсохраняемыеданные" | "modifiesstoreddata" => {} _ => return Err("Поле объекта не обнаружено".into()) }
        Ok(())
    }
    pub(crate) fn list_get(&self, o: &Rc<Obj>, l: &List, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "параметры" | "parameters" => Value::obj(Obj::ListParams(o.clone())),
            "отбор" | "filter" => { let s = RefCell::new(vec![]); for n in ["Элементы", "Items"] { struct_put(&s, n, Value::Obj(l.filter.clone()))?; } Value::obj(Obj::Struct(s)) }
            "компоновщикнастроек" | "settingscomposer" => { let f = self.list_get(o, l, "отбор")?.unwrap_or(Value::Undefined); let s = RefCell::new(vec![]); for n in ["Отбор", "Filter"] { struct_put(&s, n, f.clone())?; } for n in ["ПараметрыДанных", "DataParameters"] { struct_put(&s, n, Value::obj(Obj::ListParams(o.clone())))?; } let s = Value::obj(Obj::Struct(s)); let r = RefCell::new(vec![]); for n in ["Настройки", "Settings", "ФиксированныеНастройки", "FixedSettings"] { struct_put(&r, n, s.clone())?; } Value::obj(Obj::Struct(r)) }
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
    /// `Элементы` of the filter of a list, `Параметры` of a list. A change is seen at the next drawing.
    pub(crate) fn filters_call(&self, f: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        self.refresh_lists();
        let Obj::Filters(v) = &**f else { return Ok(None) };
        Ok(Some(match low {
            "добавить" | "add" => { if matches!(a.first(), Some(Value::Type(t)) if t.starts_with("группа") || t.contains("group")) { return Err("Группы отбора списка пока не поддерживаются".into()); } self.add_filter(f, "", Value::Undefined)? }
            "очистить" | "clear" => { v.borrow_mut().clear(); Value::Undefined }
            "количество" | "count" => Value::int(v.borrow().len() as i64),
            "удалить" | "delete" => { let x = a.first().ok_or("Недостаточно фактических параметров")?; match x { Value::Num(_) => { let k = crate::interp::idx(x)?; if k < v.borrow().len() { v.borrow_mut().remove(k); } } _ => v.borrow_mut().retain(|y| !y.eq(x)) } Value::Undefined }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn params_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Obj::List(l) = &**o else { return Ok(None) };
        let Obj::Struct(s) = &*l.params else { return Ok(None) };
        let n = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?;
        Ok(Some(match low {
            "установитьзначениепараметра" | "setparametervalue" => { struct_put(s, &n, a.get(1).cloned().unwrap_or(Value::Undefined))?; l.stale.set(true); Value::Undefined }
            "найтизначениепараметра" | "findparametervalue" => self.get(&Value::Obj(l.params.clone()), &n.to_lowercase()).map(|v| Value::obj(Obj::KeyValue(Value::str(&n), v))).unwrap_or(Value::Undefined),
            _ => return Ok(None),
        }))
    }
    /// `СписокЗначений`.
    pub(crate) fn choice_call(&self, t: &Table, low: &str, a: &[Value]) -> Res {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let row = |i: usize| vec![arg(i).cloned().unwrap_or(Value::Undefined), arg(i + 1).cloned().unwrap_or_else(|| Value::str("")), Value::Bool(arg(i + 2).is_some_and(|v| matches!(v, Value::Bool(true)))), arg(i + 3).cloned().unwrap_or(Value::Undefined)];
        Ok(match low {
            "добавить" | "add" => Value::Obj(t.push(row(0))),
            "вставить" | "insert" => { let r = self.table_method(t, "вставить", &a[..1])?; if let Value::Obj(r) = &r { if let Obj::Row(_, v) = &**r { *v.borrow_mut() = row(1) } } r }
            "найтипозначению" | "findbyvalue" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; self.table_method(t, "найти", &[v.clone(), Value::str("Значение")])? }
            "загрузитьзначения" | "loadvalues" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; t.rows.borrow_mut().clear(); for i in 0.. { match self.nth(v, i)? { Some(x) => { t.push(vec![x, Value::str(""), Value::Bool(false), Value::Undefined]); } None => break } } Value::Undefined }
            "выгрузитьзначения" | "unloadvalues" => self.table_method(t, "выгрузитьколонку", &[Value::int(0)])?,
            "заполнитьпометки" | "fillchecks" => { let v = arg(0).ok_or("Недостаточно фактических параметров")?; self.table_method(t, "заполнитьзначения", &[v.clone(), Value::str("Пометка")])? }
            "сортироватьпозначению" | "sortbyvalue" => self.table_method(t, "сортировать", &[Value::str("Значение")])?,
            "сортироватьпопредставлению" | "sortbypresentation" => self.table_method(t, "сортировать", &[Value::str("Представление")])?,
            "скопировать" | "copy" => match self.table_method(t, "скопировать", &[])? { Value::Obj(x) => match &*x { Obj::Table(t) => Value::obj(Obj::Choice(t.clone())), _ => Value::Undefined }, v => v },
            "количество" | "count" | "очистить" | "clear" | "удалить" | "delete" | "получить" | "get" | "индекс" | "indexof" => self.table_method(t, low, a)?,
            _ => return Err("Метод объекта не обнаружен".into()),
        })
    }
    /// Functions of a client: forms, questions, notifications.
    pub(crate) fn client(&self, low: &str, a: &mut [Value]) -> Option<Res> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).cloned().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let s = |i: usize| arg(i).map_or(Ok(String::new()), |v| self.text(v));
        let ask = |x: Ask| { self.asks.borrow_mut().push(x); Ok(Value::Undefined) };
        Some(match low {
            "открытьформу" | "openform" | "получитьформу" | "getform" => (|| {
                let Some(f) = self.open_named(&s(0)?, arg(1).unwrap_or(&Value::Undefined))? else { return Ok(Value::Undefined) };
                { let x = form(&f); *x.owner.borrow_mut() = arg(2).cloned().unwrap_or(Value::Undefined); *x.notify.borrow_mut() = arg(6).cloned().unwrap_or(Value::Undefined); }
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
            "показатьоповещениепользователя" | "showusernotification" => (|| { let t = [s(0)?, s(2)?].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": "); self.messages.borrow_mut().push(t); Ok(Value::Undefined) })(),
            "перейтипонавигационнойссылке" | "gotourl" | "запуститьприложение" | "runapp" | "начатьзапускприложения" => (|| ask(Ask::Link(s(0)?)))(),
            "выполнитьобработкуоповещения" | "executenotifyprocessing" | "runcallback" => (|| { self.notify(&need(0)?, arg(1).cloned().unwrap_or(Value::Undefined))?; Ok(Value::Undefined) })(),
            "оповестить" | "notify" => (|| { let o = self.opened.borrow().clone(); for f in o { self.fire(&f, 0, "notificationprocessing", vec![need(0)?, arg(1).cloned().unwrap_or(Value::Undefined), arg(2).cloned().unwrap_or(Value::Undefined)])?; } Ok(Value::Undefined) })(),
            "оповеститьобизменении" | "notifychanged" => { self.refresh_lists(); Ok(Value::Undefined) }
            "очиститьсообщения" | "clearmessages" => { self.messages.borrow_mut().clear(); Ok(Value::Undefined) }
            "состояние" | "status" | "обработкапрерыванияпользователя" | "userinterruptprocessing" => Ok(Value::Undefined),
            "предопределенноезначение" | "predefinedvalue" => (|| { let n = s(0)?; named_value(&self.cfg, &n).ok_or_else(|| Exc::from(format!("Предопределённое значение «{n}» не найдено"))) })(),
            "нстр" | "nstr" => (|| { let (t, l) = (s(0)?, s(1)?); Ok(Value::str(&nstr(&t, if l.is_empty() { &self.cfg.lang } else { &l }))) })(),
            _ => return None,
        })
    }
}
/// Visual properties a module may set; they are kept but not drawn yet.
const LOOKS: [&str; 48] = ["текстклавишивводаэкраннойклавиатуры", "onscreenkeyboardreturnkeytext", "цветтекста", "textcolor", "цветфона", "backcolor", "цветрамки", "bordercolor", "шрифт", "font", "шрифтзаголовка", "titlefont", "цветтекстазаголовка", "titletextcolor", "картинка", "picture", "отображение", "representation", "автоотметканезаполненного", "automarkincomplete", "кнопкавыбора", "choicebutton", "кнопкаочистки", "clearbutton",
    "кнопкаоткрытия", "openbutton", "кнопкавыпадающегосписка", "droplistbutton", "редактированиетекста", "textedit", "подсказкаввода", "inputhint", "режимвыбораизсписка", "listchoicemode", "растягиватьповертикали", "verticalstretch", "автомаксимальнаяширина", "automaxwidth", "горизонтальноеположение", "horizontalalign", "отборстрок", "rowfilter", "параметрывыбора", "choiceparameters", "ограничениетипа", "typerestriction", "фиксациявтаблице", "fixinginTable"];
fn event_name(e: &str) -> String { let e = e.to_lowercase(); EVENTS.iter().find(|x| x.0 == e).map_or(e, |x| x.1.into()) }
fn which_choice(name: &str) -> bool { let n = name.to_lowercase(); n.ends_with(".формавыбора") || n.ends_with(".choiceform") }
fn refused(a: &[Value]) -> bool { matches!(a.first(), Some(Value::Bool(true))) }
fn col(f: &Field) -> Col { Col { name: Rc::from(&*f.name), low: Rc::from(&*f.low), ty: f.ty.clone() } }
pub(crate) fn choice_table() -> Table {
    let t = Table::default();
    let any = || Ty { any: true, ..Default::default() };
    t.cols.borrow_mut().extend([("Значение", any()), ("Представление", Ty::text(0)), ("Пометка", Ty::boolean()), ("Картинка", any())].map(|(n, ty)| Col { name: n.into(), low: n.to_lowercase().into(), ty }));
    t
}
fn list_col(r: &Rows, low: &str) -> Option<usize> { let at = |n: &str| r.cols.iter().position(|c| c.0.to_lowercase() == n); at(low).or_else(|| at(std_ru(low)?)).or_else(|| at(std_en(low)?)) }
/// The text of a list's query without the parts in braces, which are for settings.
fn plain_query(t: &str) -> String {
    let (mut o, mut depth, mut quoted) = (String::new(), 0, false);
    for c in t.chars() { match c { '"' => { quoted = !quoted; if depth == 0 { o.push(c) } } '{' if !quoted => depth += 1, '}' if !quoted => depth -= 1, c if depth == 0 => o.push(c), _ => {} } }
    o
}
/// Where the order of a query begins.
fn order_at(t: &str) -> Option<usize> { let u = t.to_uppercase(); if u.len() != t.len() { return None; } ["УПОРЯДОЧИТЬ", "ORDER"].iter().filter_map(|w| u.rfind(w)).max().filter(|p| !t[*p..].contains(')')) }
/// `НСтр("ru = 'Да'; en = 'Yes'")`.
fn nstr(t: &str, lang: &str) -> String {
    let (mut rest, mut first) = (t, None);
    while let Some((l, r)) = rest.split_once('=') {
        let r = r.trim_start();
        let Some(q) = r.chars().next().filter(|c| matches!(c, '\'' | '"')) else { break };
        let (mut v, mut end, mut c) = (String::new(), r.len(), r.char_indices().skip(1).peekable());
        while let Some((i, x)) = c.next() { if x == q { if c.peek().is_some_and(|n| n.1 == q) { c.next(); } else { end = i + 1; break } } v.push(x) }
        if l.trim_matches([' ', ';', '\n', '\r', '\t']).eq_ignore_ascii_case(lang) { return v; }
        first.get_or_insert(v);
        rest = &r[end..];
    }
    first.unwrap_or_else(|| t.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_in_languages() { assert_eq!([nstr("ru = 'Да'; en = 'It''s'", "en"), nstr("ru = 'Да'; en = 'Yes'", "uz"), nstr("просто", "ru")], ["It's", "Да", "просто"]); }
    #[test]
    fn a_query_without_settings() { assert_eq!(plain_query("ВЫБРАТЬ А ИЗ Б {ГДЕ В.* КАК В} ГДЕ Г = \"{\""), "ВЫБРАТЬ А ИЗ Б  ГДЕ Г = \"{\""); }
}
