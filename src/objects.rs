//! Objects of the language.
use crate::meta::{Kind, Ty};
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

#[derive(Clone)]
pub struct Named { pub name: Rc<str>, pub low: Rc<str>, pub value: Value }
/// A row of fields: a register record, a line of a tabular section.
pub struct Record { pub meta: usize, pub tab: Option<usize>, pub fields: RefCell<Vec<Value>> }
pub struct RecordSet {
    pub meta: usize, pub tab: Option<usize>, pub rows: RefCell<Vec<Rc<Obj>>>,
    pub write: Cell<bool>,
    /// `БлокироватьДляИзменения`: kept only, a writer locks the register anyway.
    pub for_change: Cell<bool>,
    /// `Отбор`: numbers of fields and their values. A recorder is a filter, too.
    pub filter: RefCell<Vec<(usize, Value)>>,
    pub extra: Rc<Obj>, pub exchange: Rc<Obj>,
}
/// An object being edited: a catalog item, a document, a task, a constant, a report.
pub struct Data {
    /// `version`: which state of the row this object was read from, and the one before the transaction that is open: it comes back when that is rolled back. `None`: not read from the base.
    pub version: Cell<Option<[i64; 2]>>,
    /// As it was read; only forms keep it.
    pub base: RefCell<Option<crate::clash::State>>,
    /// `Заблокировать`.
    pub held: RefCell<Option<crate::holds::Held>>,
    pub meta: usize, pub id: Cell<[u8; 16]>, pub is_new: Cell<bool>, pub fields: RefCell<Vec<Value>>,
    pub tabs: Vec<Rc<Obj>>, pub sets: RefCell<Vec<Rc<Obj>>>, pub extra: Rc<Obj>, pub exchange: Rc<Obj>, pub vars: RefCell<HashMap<Rc<str>, Value>>,
}
/// Rows of a query. With ИТОГИ the rows are a tree in preorder and `tree` has an entry for each row; `plan` says what they were grouped by.
#[derive(Default)]
pub struct Rows { pub cols: Vec<(String, Ty)>, pub rows: Vec<Vec<Value>>, pub tree: Vec<Node>, pub plan: Rc<crate::query::Plan>, /** Whose rows `Менеджер.Выбрать` has taken: each of them can give its object. */ pub of: Option<usize> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RowKind { Detail, Group(usize), /** Of a parent in a hierarchy. */ Tree(usize), Overall }
/// `end`: the row after the last one under this row. `Group` holds the column number. `point`: which grouping it is of, from 1; 0 is the overall total, detail rows are after the last one.
#[derive(Clone, Copy, Debug)]
pub struct Node { pub kind: RowKind, pub level: usize, pub end: usize, pub point: usize }
impl Rows {
    /// Rows right under a row, or the top ones.
    pub fn children(&self, of: Option<usize>) -> Vec<usize> {
        if self.tree.is_empty() { return if of.is_some() { vec![] } else { (0..self.rows.len()).collect() }; }
        let (mut i, end) = match of { Some(i) => (i + 1, self.tree[i].end), None => (0, self.rows.len()) };
        let mut out = vec![];
        while i < end { out.push(i); i = self.tree[i].end; }
        out
    }
}
/// A column of a value table: name, name in lower case, type (`any` when it was not given).
#[derive(Clone)]
pub struct Col { pub name: Rc<str>, pub low: Rc<str>, pub ty: Ty }
pub type Cols = Rc<RefCell<Vec<Col>>>;
/// `ТаблицаЗначений`. Its rows and its `Колонки` share the list of columns.
#[derive(Clone, Default)]
pub struct Table { pub cols: Cols, pub rows: Rc<RefCell<Vec<Rc<Obj>>>> }
impl Table {
    pub fn col(&self, low: &str) -> Option<usize> { self.cols.borrow().iter().position(|c| *c.low == *low) }
    pub fn push(&self, cells: Vec<Value>) -> Rc<Obj> {
        let r = Rc::new(Obj::Row(self.cols.clone(), RefCell::new(cells)));
        self.rows.borrow_mut().push(r.clone());
        r
    }
}
/// The row above.
pub type Up = Weak<Obj>;
/// `ДеревоЗначений`: columns and the top rows, an `Obj::Branch`.
pub struct Tree { pub cols: Cols, pub rows: Rc<Obj> }
/// `Строки` of a tree or of its row `owner`.
pub struct Branch { pub rows: Table, pub owner: Option<Up> }
/// A row of a tree; `up` is None for a top one.
pub struct Leaf { pub cols: Cols, pub cells: RefCell<Vec<Value>>, pub up: RefCell<Option<Up>>, pub rows: Rc<Obj> }
/// Key of `Соответствие`.
#[derive(Hash, PartialEq, Eq, Clone, Debug)]
pub enum Key { None, Null, Bool(bool), Num(Decimal), Str(Rc<str>), Date(i64), Ref(usize, [u8; 16]), Name(Rc<str>, Rc<str>), Ptr(usize) }
impl Key {
    pub fn of(v: &Value) -> Key {
        match v {
            Value::Undefined => Key::None, Value::Null => Key::Null, Value::Bool(b) => Key::Bool(*b), Value::Num(n) => Key::Num(*n),
            Value::Str(s) => Key::Str(s.clone()), Value::Date(d) => Key::Date(*d), Value::Ref(m, i) => Key::Ref(*m, *i),
            Value::Sys(a, b) => Key::Name(a.clone(), b.clone()), Value::Type(t) => Key::Name("".into(), t.clone()),
            Value::Obj(o) => Key::Ptr(Rc::as_ptr(o) as *const u8 as usize),
        }
    }
}
#[derive(Default)]
pub struct MapObj { pub index: HashMap<Key, usize>, pub items: Vec<Option<(Value, Value)>> }

pub enum Obj {
    Array(RefCell<Vec<Value>>),
    Struct(RefCell<Vec<Named>>),
    Map(RefCell<MapObj>),
    KeyValue(Value, Value),
    /// `Справочники`, `Документы`...
    Managers(Kind),
    Manager(usize),
    /// `Перерасчеты` of the manager of a calculation register.
    Recalcs(usize),
    Module(usize),
    SysEnum(Rc<str>),
    Data(Data),
    Record(Record),
    /// A record of an information register written on its own.
    RecordManager(Record),
    RecordSet(RecordSet),
    /// `Отбор` of a record set, and one of its elements.
    Filter(Rc<Obj>),
    FilterItem(Rc<Obj>, usize),
    /// `СубконтоДт`, `СубконтоКт`, `Субконто` of an accounting record: the record and "Дт", "Кт" or "".
    Subs(Rc<Obj>, &'static str),
    /// `МоментВремени`: a date and a document. `Граница`: a value and whether it belongs to the range.
    Moment(i64, Value), Bound(Value, bool),
    /// `ПараметрыСеанса`
    Session,
    /// A collection of `Метаданные`: full names.
    MetaList(Vec<String>),
    /// `ТабличныйДокумент`, its `Параметры` and an area of it.
    Sheet(crate::sheet::Sheet), Params(Rc<Obj>), Area(Rc<Obj>, crate::sheet::Area),
    /// `Рисунки` of a document and one of them, by its number.
    Drawings(Rc<Obj>), Drawing(Rc<Obj>, usize),
    /// `Картинка` (`None`: an empty one) and `ДвоичныеДанные`.
    Picture(Option<Rc<crate::picture::Image>>), Bytes(Rc<Vec<u8>>),
    /// `ХранилищеЗначения`: its bytes, see `storage.rs`; none for an empty one.
    Store(Rc<Vec<u8>>),
    /// `Файл`, `ЧтениеТекста`, `ЗаписьТекста`
    File(std::path::PathBuf), TextIn(RefCell<crate::files::TextIn>), TextOut(RefCell<crate::files::TextOut>),
    /// `ПоследовательныйПорт`: ours, 1C has none
    Port(RefCell<crate::port::Port>),
    /// `ТекстовыйДокумент`
    Text(RefCell<String>),
    /// `Движения` of a document.
    Movements(Rc<Obj>),
    Query { text: RefCell<Rc<str>>, params: Rc<Obj>, /** `МенеджерВременныхТаблиц` */ temps: RefCell<Option<Rc<Obj>>> },
    /// `МенеджерВременныхТаблиц`, its `Таблицы` and one of them by its name.
    Temps(crate::query::TempSet), TempTables(Rc<Obj>), TempTable(Rc<Obj>, String),
    Result(Rc<Rows>),
    /// `list`: numbers of the rows to go through; `at`: how many `Следующий` gave.
    Selection { rows: Rc<Rows>, list: Vec<usize>, at: Cell<usize> },
    Table(Table),
    /// `ДеревоЗначений`, its `Колонки`, its `Строки` and one of them.
    Tree(Tree), TreeColumns(Rc<Obj>), Branch(Branch), Leaf(Leaf),
    /// `БлокировкаДанных`, its element, `Диапазон`.
    Locks(RefCell<Vec<Rc<Obj>>>), Lock(crate::locks::LockItem), Range(Value, Value),
    /// `СписокЗначений`: a table with four columns.
    Choice(Table),
    Form(Box<crate::form::Form>),
    /// `Элементы` of a form and one of them, `Команды` and one of them.
    Items(Rc<Obj>), Item(Rc<Obj>, usize), Commands(Rc<Obj>), Command(Rc<Obj>, usize),
    /// `ФиксированныйМассив` and others: what it holds may be read and not changed.
    Fixed(Rc<Obj>),
    /// `СообщениеПользователю`: a structure of its properties.
    Say(Rc<Obj>),
    /// `ДинамическийСписок`, its `Параметры` and the elements of its `Отбор`.
    List(crate::form::List), ListParams(Rc<Obj>), Filters(RefCell<Vec<Value>>),
    /// `РеквизитФормы`
    NewAttr { name: String, ty: Ty, path: String, title: String },
    /// `ОписаниеОповещения`
    Notify { method: String, target: Value, extra: Value },
    /// Anything of data composition.
    Part(crate::dcs::Part),
    /// `ОписаниеТипов`
    Types(Ty),
    /// `КвалификаторыЧисла`: digits after the point. `КвалификаторыСтроки`: length.
    NumQual(u32), StrQual(u32),
    Columns(Table),
    Row(Cols, RefCell<Vec<Value>>),
    Column(String),
    Random(Cell<u64>),
    Error { text: String, place: String },
    /// `РезультатПоискаПоРегулярномуВыражению`
    Match(crate::regex::Found),
    /// Background and scheduled jobs.
    Job(crate::jobs::Thing),
    /// `ПользователиИнформационнойБазы`, one of them and his `Роли`.
    Users, User(crate::users::UserObj), UserRoles(Rc<Obj>),
    /// `УдалениеОбъекта`: the reference.
    Deletion(Value),
    /// `Получатели` of `ОбменДанными`: the nodes and `АвтоЗаполнение`.
    Recipients(RefCell<Vec<Value>>, Cell<bool>),
    /// `ВыборкаИзменений`: the metadata object and the key of each change; how many `Следующий` gave.
    Changes { items: Vec<(usize, Vec<Value>)>, at: Cell<usize> },
    /// `ЗаписьXML`, `ЧтениеXML`, `ЗаписьСообщенияОбмена`, `ЧтениеСообщенияОбмена`.
    XmlWriter(RefCell<crate::xml::Writer>), XmlReader(RefCell<crate::xml::Reader>), MsgWriter(RefCell<crate::exchange::MsgWriter>), MsgReader(RefCell<crate::exchange::MsgReader>),
}
/// The field a message is about: `Товары[2].Количество`, or a whole path of a form; `of`: the object, when it was said which.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub text: String, pub field: String, pub path: String }
impl Obj {
    pub fn type_name(&self) -> &'static str {
        match self {
            Obj::Array(_) => "Массив", Obj::Struct(_) => "Структура", Obj::Map(_) => "Соответствие", Obj::KeyValue(..) => "КлючИЗначение",
            Obj::Managers(_) => "Менеджеры", Obj::Manager(_) => "Менеджер", Obj::Recalcs(_) => "РегистрРасчетаПерерасчетыМенеджер", Obj::Module(_) => "ОбщийМодуль", Obj::SysEnum(_) => "Перечисление",
            Obj::Data(_) => "Объект", Obj::Record(_) => "Строка", Obj::RecordManager(_) => "МенеджерЗаписи", Obj::RecordSet(_) => "НаборЗаписей",
            Obj::Movements(_) => "Движения", Obj::Filter(_) => "Отбор", Obj::FilterItem(..) => "ЭлементОтбора", Obj::Moment(..) => "МоментВремени", Obj::Bound(..) => "Граница", Obj::Subs(..) => "Субконто", Obj::Session => "ПараметрыСеанса", Obj::Query { .. } => "Запрос", Obj::Say(_) => "СообщениеПользователю", Obj::Fixed(o) => match &**o { Obj::Array(_) => "ФиксированныйМассив", Obj::Struct(_) => "ФиксированнаяСтруктура", _ => "ФиксированноеСоответствие" }, Obj::Temps(_) => "МенеджерВременныхТаблиц", Obj::TempTables(_) => "ВременныеТаблицыЗапроса", Obj::TempTable(..) => "ВременнаяТаблицаЗапроса", Obj::Result(_) => "РезультатЗапроса", Obj::Selection { .. } => "Выборка",
            Obj::Choice(_) => "СписокЗначений", Obj::MetaList(_) => "КоллекцияОбъектовМетаданных", Obj::Sheet(_) => "ТабличныйДокумент", Obj::Params(_) => "ПараметрыМакетаТабличногоДокумента", Obj::Area(..) => "ОбластьЯчеекТабличногоДокумента",
            Obj::Drawings(_) => "РисункиТабличногоДокумента", Obj::Drawing(..) => "РисунокТабличногоДокумента", Obj::Picture(_) => "Картинка", Obj::Bytes(_) => "ДвоичныеДанные", Obj::Store(_) => "ХранилищеЗначения", Obj::File(_) => "Файл", Obj::TextIn(_) => "ЧтениеТекста", Obj::TextOut(_) => "ЗаписьТекста", Obj::Port(_) => "ПоследовательныйПорт", Obj::Text(_) => "ТекстовыйДокумент", Obj::Form(_) => "ФормаКлиентскогоПриложения", Obj::Items(_) => "ЭлементыФормы", Obj::Commands(_) => "КомандыФормы", Obj::Command(..) => "КомандаФормы", Obj::List(_) => "ДинамическийСписок", Obj::ListParams(_) => "ЗначенияПараметровДанныхКомпоновкиДанных", Obj::Filters(_) => "КоллекцияЭлементовОтбораКомпоновкиДанных", Obj::NewAttr { .. } => "РеквизитФормы", Obj::Notify { .. } => "ОписаниеОповещения",
            Obj::Item(f, i) => { use crate::form::What::*; match crate::form::form(f).items.borrow()[*i].what { Form => "ФормаКлиентскогоПриложения", Group | Pages | Page | Columns | Bar | Popup | Buttons => "ГруппаФормы", Table => "ТаблицаФормы", Button => "КнопкаФормы", Text | Picture => "ДекорацияФормы", _ => "ПолеФормы" } }
            Obj::Job(t) => t.type_name(),
            Obj::Part(p) => p.kind,
            Obj::Users => "МенеджерПользователейИнформационнойБазы", Obj::User(_) => "ПользовательИнформационнойБазы", Obj::UserRoles(_) => "КоллекцияОписанийМетаданных",
            Obj::Deletion(_) => "УдалениеОбъекта", Obj::Recipients(..) => "ПолучателиОбменаДанными", Obj::Changes { .. } => "ВыборкаИзменений",
            Obj::XmlWriter(_) => "ЗаписьXML", Obj::XmlReader(_) => "ЧтениеXML", Obj::MsgWriter(_) => "ЗаписьСообщенияОбмена", Obj::MsgReader(_) => "ЧтениеСообщенияОбмена",
            Obj::Column(_) => "Колонка", Obj::Tree(_) => "ДеревоЗначений", Obj::TreeColumns(_) => "КоллекцияКолонокДереваЗначений", Obj::Branch(_) => "КоллекцияСтрокДереваЗначений", Obj::Leaf(_) => "СтрокаДереваЗначений",
            Obj::Locks(_) => "БлокировкаДанных", Obj::Lock(_) => "ЭлементБлокировкиДанных", Obj::Range(..) => "Диапазон", Obj::Table(_) => "ТаблицаЗначений", Obj::Types(_) => "ОписаниеТипов", Obj::NumQual(_) => "КвалификаторыЧисла", Obj::StrQual(_) => "КвалификаторыСтроки", Obj::Columns(_) => "КоллекцияКолонокТаблицыЗначений", Obj::Row(..) => "СтрокаТаблицыЗначений", Obj::Random(_) => "ГенераторСлучайныхЧисел", Obj::Error { .. } => "ИнформацияОбОшибке", Obj::Match(_) => "РезультатПоискаПоРегулярномуВыражению",
        }
    }
}
