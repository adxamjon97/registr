//! The page of an object: its names, fields, tables and properties. Every change goes to the text of its file; the disk gets it on saving. The mockup is `docs/obyekt.html`.
use registr::tr::tr;
use crate::icons;
use crate::look::{self, Line, Look, SMALL, TEXT, bold, icon_button, line, sans, text};
use crate::project::{self, Project, What};
use eframe::egui::{self, Align2, Color32, Frame, Id, Key, Margin, Popup, PopupCloseBehavior, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::change::{self, Draft, Item, Part, title_of};
use registr::meta::Kind;
use registr::shape::{Change, What as Turn};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

type Step = Box<dyn FnOnce(&mut Draft) -> Result<(), String>>;
/// What a person has done on the page.
pub enum Out {
    /// The place it was done at, what was typed there, the change.
    Edit(String, String, Step),
    /// Another name for the object itself: its file and all that name it change with it.
    Rename(String),
    Go(What),
    Undo, Redo, Save,
}
/// A way to a part, with its own names.
type Way = Vec<(String, String)>;
fn short(w: &Way) -> Vec<(&str, &str)> { w.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect() }
fn under(w: &Way, tag: &str, name: &str) -> Way { let mut w = w.clone(); w.push((tag.into(), name.into())); w }
fn key(w: &Way) -> String { w.iter().map(|x| format!("/{}.{}", x.0, x.1)).collect() }
struct Table { way: Way, title: String, items: Vec<Item> }

pub struct Sheet {
    pub draft: Draft, pub kind: Kind, lang: String,
    name: String, title: String, types: Vec<Part>,
    /// The object itself, then its tables.
    parts: Vec<Table>,
    props: RefCell<HashMap<String, String>>, lists: RefCell<HashMap<String, Vec<String>>>,
    undo: Vec<String>, redo: Vec<String>,
    /// The row with all its properties on the screen.
    open: Option<String>, all: bool,
    /// Where something was refused, why, and what was typed.
    pub bad: Option<(String, String, String)>,
    /// A new object waits for its first field.
    pub start: Cell<bool>,
}
impl Sheet {
    /// None: this kind has no file of its own, or the source is not a folder of XML.
    pub fn open(p: &Project, o: usize) -> Option<Sheet> {
        if p.source.form != registr::source::Form::Xml { return None }
        let m = &p.cfg.objects[o];
        let draft = Draft::open(&change::file(&p.source.xml, m.kind, &m.name)).ok()?;
        let mut s = Sheet { draft, kind: m.kind, lang: p.cfg.lang.clone(), name: String::new(), title: String::new(), types: vec![], parts: vec![], props: Default::default(), lists: Default::default(), undo: vec![], redo: vec![], open: None, all: false, bad: None, start: Cell::new(false) };
        s.read().ok()?;
        Some(s)
    }
    /// The page read anew, open at the same places.
    pub fn after(self, mut new: Sheet) -> Sheet { (new.open, new.all) = (self.open, self.all); if self.draft.text() == new.draft.text() { (new.undo, new.redo, new.bad) = (self.undo, self.redo, self.bad) } new }
    pub fn dirty(&self) -> bool { self.draft.changed() }
    fn read(&mut self) -> Result<(), String> {
        let (d, lang) = (&self.draft, self.lang.as_str());
        let mut parts = vec![Table { way: vec![], title: String::new(), items: d.items(&[], lang)? }];
        let tabs: Vec<Item> = parts[0].items.iter().filter(|i| i.tag == "TabularSection").cloned().collect();
        for t in tabs { parts.push(Table { items: d.items(&[("TabularSection", &t.name)], lang)?, way: vec![(t.tag, t.name)], title: t.title }) }
        (self.name, self.title, self.types) = (d.get(&[], "Name")?, d.title(&[], lang)?, d.types(&[])?);
        self.parts = parts;
        self.props.borrow_mut().clear();
        self.lists.borrow_mut().clear();
        Ok(())
    }
    /// A refused change leaves the text as it was.
    pub fn edit(&mut self, at: String, typed: String, f: Step) -> bool {
        let old = self.draft.text().to_string();
        self.bad = None;
        let r = f(&mut self.draft).and_then(|_| self.read());
        if let Err(x) = r { self.draft.put_back(old); let _ = self.read(); self.bad = Some((at, x, typed)); return false }
        if self.draft.text() != old { self.undo.push(old); self.redo.clear(); if self.undo.len() > 200 { self.undo.remove(0); } }
        true
    }
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(t) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let now = self.draft.text().to_string();
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        self.draft.put_back(t);
        self.bad = None;
        let _ = self.read();
        true
    }
    fn get(&self, w: &Way, prop: &str) -> String {
        self.props.borrow_mut().entry(format!("{} {prop}", key(w))).or_insert_with(|| if matches!(prop, "ToolTip" | "Format" | "EditFormat") || prop.ends_with("Presentation") || prop == "Explanation" { self.draft.words(&short(w), prop, &self.lang) } else { self.draft.get(&short(w), prop) }.unwrap_or_default()).clone()
    }
    fn list(&self, prop: &str) -> Vec<String> { self.lists.borrow_mut().entry(prop.into()).or_insert_with(|| self.draft.list(&[], prop).unwrap_or_default()).clone() }
    fn id(&self, at: &str) -> Id { Id::unique((&self.draft.path, at)) }
}

/// How a property is shown.
#[derive(Clone, Copy)]
enum Shape {
    /// Values for off and on, and what it is when the file says nothing.
    Flag(&'static str, &'static str, bool),
    Size, Text, Words,
    /// Values and how a person reads them; the first one when the file says nothing.
    Pick(&'static [(&'static str, &'static str)]),
}
use Shape::*;
type Prop = (&'static str, &'static str, Shape);
const YES: Shape = Flag("false", "true", false);
const AUTO: Shape = words!(Pick(&[("Auto", "Как решит программа"), ("Use", "Да"), ("DontUse", "Нет")]));
const SEARCH: Prop = words!(("FullTextSearch", "Полнотекстовый поиск", Flag("DontUse", "Use", true)));
const NOTE: Prop = words!(("Comment", "Комментарий разработчика", Text));
const LOCKS: Prop = words!(("DataLockControlMode", "Блокировки", Pick(&[("Automatic", "Автоматические"), ("Managed", "Управляемые"), ("AutomaticAndManaged", "Те и другие")])));
const MENU: Prop = words!(("UseStandardCommands", "Показывать в меню сам", Flag("false", "true", true)));
/// Properties seen as soon as the row is open.
const NEAR: &[Prop] = words!(&[("Indexing", "Быстрый поиск (индекс)", Flag("DontIndex", "Index", false)), SEARCH, ("MultiLine", "Несколько строк", YES), ("ToolTip", "Подсказка", Words), ("Format", "Формат", Words), NOTE]);
const FAR: &[Prop] = words!(&[
    ("PasswordMode", "Скрывать, как пароль", YES), ("MarkNegatives", "Отрицательные красным", YES), ("FillFromFillingValue", "Заполнять при вводе на основании", YES),
    ("EditFormat", "Формат при вводе", Words), ("Mask", "Маска ввода", Text), ("QuickChoice", "Выбор из короткого списка", AUTO), ("CreateOnInput", "Создавать новое при вводе", AUTO),
    ("ChoiceHistoryOnInput", "Помнить, что выбирали", Pick(&[("Auto", "Да"), ("DontUse", "Нет")])), ("ChoiceFoldersAndItems", "Что можно выбрать", Pick(&[("Items", "Элементы"), ("Folders", "Группы"), ("FoldersAndItems", "Элементы и группы")])),
]);
const FAR_CATALOG: &[Prop] = words!(&[("Use", "Есть у", Pick(&[("ForItem", "Элементов"), ("ForFolder", "Групп"), ("ForFolderAndItem", "Элементов и групп")]))]);
const FAR_DIM: &[Prop] = words!(&[("DenyIncompleteValues", "Не записывать пустое", YES)]);
const FAR_INFO: &[Prop] = words!(&[("Master", "Ведущее: запись живёт вместе с ним", YES), ("MainFilter", "Основной отбор", YES)]);

const CATALOG: &[Prop] = words!(&[("CodeLength", "Длина кода", Size), ("DescriptionLength", "Длина наименования", Size), ("Autonumbering", "Код ставится сам", Flag("false", "true", true)), ("Hierarchical", "Группы (иерархия)", YES)]);
const CATALOG_MORE: &[Prop] = words!(&[
    ("HierarchyType", "Вид иерархии", Pick(&[("HierarchyFoldersAndItems", "Группы и элементы"), ("HierarchyItems", "Только элементы")])), ("LimitLevelCount", "Ограничить число уровней", YES), ("LevelCount", "Число уровней", Size),
    ("FoldersOnTop", "Группы сверху", Flag("false", "true", true)), ("CodeType", "Код", Pick(&[("String", "Строка"), ("Number", "Число")])), ("CheckUnique", "Код не повторяется", Flag("false", "true", true)),
    ("QuickChoice", "Выбор из короткого списка", YES), ("ObjectPresentation", "Один элемент называется", Words), ("ListPresentation", "Список называется", Words), MENU, SEARCH, LOCKS, NOTE,
]);
const DOCUMENT: &[Prop] = words!(&[("NumberLength", "Длина номера", Size), ("NumberPeriodicity", "Номера повторяются каждый", Pick(&[("Nonperiodical", "Никогда"), ("Day", "День"), ("Month", "Месяц"), ("Quarter", "Квартал"), ("Year", "Год")])), ("Autonumbering", "Номер ставится сам", Flag("false", "true", true))]);
const DOCUMENT_MORE: &[Prop] = words!(&[
    ("NumberType", "Номер", Pick(&[("String", "Строка"), ("Number", "Число")])), ("CheckUnique", "Номер не повторяется", Flag("false", "true", true)), ("RealTimePosting", "Оперативное проведение", Flag("Deny", "Allow", true)),
    ("RegisterRecordsDeletion", "Старые движения удаляются", Pick(&[("AutoDelete", "При перепроведении и отмене"), ("AutoDeleteOnUnpost", "Только при отмене"), ("AutoDeleteOff", "Никогда")])),
    ("ObjectPresentation", "Один документ называется", Words), ("ListPresentation", "Список называется", Words), MENU, SEARCH, LOCKS, NOTE,
]);
const ACCUM: &[Prop] = words!(&[("RegisterType", "Хранить остатки", Flag("Turnovers", "Balance", true))]);
const INFO: &[Prop] = words!(&[
    ("InformationRegisterPeriodicity", "История по датам", Pick(&[("Nonperiodical", "Не нужна"), ("Second", "До секунды"), ("Day", "По дням"), ("Month", "По месяцам"), ("Quarter", "По кварталам"), ("Year", "По годам"), ("RecorderPosition", "По документам")])),
    ("WriteMode", "Записи делают документы", Flag("Independent", "RecorderSubordinate", false)),
]);
const INFO_MORE: &[Prop] = words!(&[("MainFilterOnPeriod", "Отбор по периоду", YES), ("RecordPresentation", "Одна запись называется", Words), ("ListPresentation", "Список называется", Words), MENU, SEARCH, LOCKS, NOTE]);
const REGISTER_MORE: &[Prop] = words!(&[("EnableTotalsSplitting", "Делить итоги для одновременной записи", Flag("false", "true", true)), ("ListPresentation", "Список называется", Words), MENU, SEARCH, LOCKS, NOTE]);
const VALUE: &[Prop] = words!(&[("ToolTip", "Подсказка", Words), ("Format", "Формат", Words), ("MultiLine", "Несколько строк", YES), MENU, LOCKS, NOTE]);
const OTHER: &[Prop] = &[MENU, NOTE];
/// The main properties under their heading, and the rest.
fn of_kind(k: Kind) -> (&'static str, &'static [Prop], &'static [Prop]) {
    words!(match k {
        Kind::Catalog => ("Код и наименование", CATALOG, CATALOG_MORE), Kind::Document => ("Нумерация", DOCUMENT, DOCUMENT_MORE), Kind::Accum => ("Вид", ACCUM, REGISTER_MORE),
        Kind::Info => ("Вид", INFO, INFO_MORE), Kind::Constant => ("", &[], VALUE), _ => ("", &[], OTHER),
    })
}
/// Kinds whose objects a field may refer to.
pub const REFS: [Kind; 9] = [Kind::Catalog, Kind::Document, Kind::Enum, Kind::Chart, Kind::Accounts, Kind::CalcTypes, Kind::Exchange, Kind::Process, Kind::Task];

/// `Строка, 25`; `Товары`.
pub fn part_name(x: &Part) -> String {
    match x {
        Part::Text { len: 0, .. } => t!("Строка без ограничения").into(), Part::Text { len, .. } => t!("Строка, {len}", len),
        Part::Num { digits, frac: 0, .. } => t!("Число, {digits}", digits), Part::Num { digits, frac, .. } => t!("Число, {digits}.{frac}", digits, frac),
        Part::Date(d) => match d.as_str() { "Date" => t!("Дата"), "Time" => t!("Время"), _ => t!("Дата и время") }.into(), Part::Bool => t!("Да или нет").into(), Part::Ref(_, n) => n.clone(),
        Part::Other(n, _) => { let n = n.rsplit(':').next().unwrap_or(n); match n { "ValueStorage" => t!("Хранилище значения").into(), "UUID" => t!("Уникальный идентификатор").into(), _ => match n.split_once('.') { Some((_, x)) => x.into(), None => match n.strip_suffix("Ref").and_then(Kind::by_tag) { Some(k) => t!("{kind}: любой", kind = tr(k.title())), None => n.into() } } } }
    }
}
pub fn part_icon(v: &[Part]) -> &'static str {
    match v { [] => icons::SHAPES, [Part::Text { .. }] => icons::TYPE, [Part::Num { .. }] => icons::HASH, [Part::Date(_)] => icons::CALENDAR, [Part::Bool] => icons::TOGGLE_LEFT, _ if v.iter().all(|p| matches!(p, Part::Ref(..))) => icons::LINK, _ => icons::SHAPES }
}
pub fn type_name(v: &[Part]) -> String { let mut t: Vec<String> = v.iter().take(3).map(part_name).collect(); if v.len() > 3 { t.push(t!("ещё {n}", n = v.len() - 3)) } t.join("; ") }

/// The likely type of a field by its name: `ЦенаПродажи` is a number, `Склад` refers to the catalog `Склады`.
pub fn guess(name: &str, p: &Project) -> Part {
    let low = name.to_lowercase();
    let has = |v: &[&str]| v.iter().any(|w| low.contains(w));
    // an object of nearly the same name: endings of the words are not compared
    let stem = |s: &str| { let n = s.chars().count(); s.chars().take(if n > 4 { n - 1 } else { n }).collect::<String>() };
    let near = |o: &&registr::meta::MetaObj| REFS.contains(&o.kind) && (o.low == low || low.chars().count() > 3 && o.low.starts_with(&stem(&low)) && o.low.chars().count() <= low.chars().count() + 2);
    if let Some(o) = p.cfg.objects.iter().filter(near).min_by_key(|o| (o.low != low, o.low.chars().count())) { return Part::Ref(o.kind.tag().into(), o.name.clone()) }
    if has(&["колич", "вес", "объем", "объём", "остаток"]) { return Part::Num { digits: 15, frac: 3, plus: false } }
    if has(&["цена", "сумма", "скидка", "стоимость", "процент", "курс", "ставка"]) { return Part::Num { digits: 15, frac: 2, plus: false } }
    if low.starts_with("дата") || low.starts_with("срок") || low.ends_with("дата") { return Part::Date("Date".into()) }
    if ["это", "есть", "нужн", "можно", "использовать", "разреш"].iter().any(|w| low.starts_with(w)) { return Part::Bool }
    Part::Text { len: if has(&["комментарий", "описание", "адрес"]) { 200 } else { 50 }, fixed: false }
}

// ---- small parts ----

/// A field with what is kept in the file; what was typed, when it is left. `bad`: it was refused, and stays on the screen.
#[allow(clippy::too_many_arguments)]
pub fn cell(ui: &mut Ui, l: &Look, r: Rect, id: Id, value: &str, hint: &str, bad: Option<&str>, framed: bool) -> (Option<String>, bool) {
    let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| bad.unwrap_or(value).to_string());
    let on = ui.memory(|m| m.has_focus(id));
    let area = ui.interact(r, id.with("frame"), Sense::CLICK);
    if area.clicked() { ui.memory_mut(|m| m.request_focus(id)) }
    if framed || on || bad.is_some() || area.contains_pointer() { ui.painter().rect(r, 6.0, if framed || on { l.bg } else { Color32::TRANSPARENT }, Stroke::new(if on { 2.0 } else { 1.0 }, if bad.is_some() { l.err } else if on { l.acc } else if framed { l.ctl } else { l.line }), StrokeKind::Inside); }
    let e = ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(vec2(8.0, 2.0)).translate(vec2(0.0, -1.5))), |ui| ui.add(egui::TextEdit::singleline(&mut t).id(id).frame(Frame::NONE).margin(Margin::ZERO).align(Align2::LEFT_CENTER).desired_width(f32::INFINITY).min_size(vec2(0.0, r.height() - 4.0)).hint_text(egui::RichText::new(hint).color(l.muted)))).inner;
    if e.gained_focus() && bad.is_none() { if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) { s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(t.chars().count())))); s.store(ui.ctx(), id) } }
    if e.has_focus() { ui.data_mut(|d| d.insert_temp(id, t)); return (None, false) }
    if !e.lost_focus() { return (None, false) }
    ui.data_mut(|d| d.remove_temp::<String>(id));
    let (esc, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
    let t = t.trim().to_string();
    (if esc || t == bad.unwrap_or(value) && !enter || t == value && bad.is_none() { None } else { Some(t) }, enter)
}
/// A square with a mark, and words at its right.
pub fn tick(ui: &mut Ui, l: &Look, r: Rect, id: Id, on: bool, label: &str, name: &str) -> bool {
    let w = if label.is_empty() { 32.0 } else { ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text).size().x + 36.0 };
    let r = Rect::from_min_size(r.min, vec2(w.min(r.width()), r.height()));
    let e = ui.interact(r, id, Sense::click());
    let b = Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), vec2(18.0, 18.0));
    look::flag(ui, l, b.center(), on, e.hovered(), true);
    if e.has_focus() { ui.painter().rect_stroke(b.expand(3.0), 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    text(ui, pos2(b.right() + 8.0, r.center().y), label, sans(TEXT), l.text, r.width() - 26.0);
    let n = name.to_string();
    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &n));
    e.clicked()
}
/// A field that opens a list.
pub fn drop(ui: &mut Ui, l: &Look, r: Rect, id: Id, icon: &str, t: &str, name: &str, framed: bool) -> Response {
    let e = ui.interact(r, id, Sense::click());
    let on = e.has_focus() || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&e));
    if framed || on || e.hovered() { ui.painter().rect(r, 6.0, if framed { l.bg } else { Color32::TRANSPARENT }, Stroke::new(if on { 2.0 } else { 1.0 }, if on { l.acc } else if framed { l.ctl } else { l.line }), StrokeKind::Inside); }
    let mut x = r.left() + 10.0;
    if !icon.is_empty() { look::icon(ui, pos2(x + 7.0, r.center().y), icon, 15.0, l.muted); x += 22.0 }
    text(ui, pos2(x, r.center().y), t, sans(TEXT), l.text, r.right() - x - 26.0);
    if framed || on || e.hovered() { look::icon(ui, pos2(r.right() - 14.0, r.center().y), icons::CHEVRON_DOWN, 13.0, l.muted) }
    let n = format!("{name}: {t}");
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n));
    e
}
pub fn error(ui: &mut Ui, l: &Look, t: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(20.0, 24.0), Sense::hover());
        look::icon(ui, pos2(r.left() + 14.0, r.center().y), icons::TRIANGLE_ALERT, 14.0, l.err);
        ui.add(egui::Label::new(egui::RichText::new(t).color(l.err).size(13.0)).wrap());
    });
}
pub fn area(ui: &mut Ui, h: f32) -> Rect { ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()).0 }
/// A search and what it finds, for a list that opens from a button.
pub fn sought(ui: &mut Ui, l: &Look, id: Id, hint: &str) -> String {
    let id = id.with("sought");
    let mut q = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let new = !ui.data(|d| d.get_temp::<bool>(id.with("on"))).unwrap_or(false);
    let e = ui.add(egui::TextEdit::singleline(&mut q).id(id).hint_text(egui::RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
    if new { e.request_focus(); ui.data_mut(|d| d.insert_temp(id.with("on"), true)); }
    ui.add_space(4.0);
    let low = q.to_lowercase();
    ui.data_mut(|d| d.insert_temp(id, q));
    low
}
pub fn forget(ui: &Ui, id: Id) { let id = id.with("sought"); ui.data_mut(|d| { d.remove_temp::<String>(id); d.remove_temp::<bool>(id.with("on")) }); }

/// The choice of a type under its button.
pub fn types(ui: &mut Ui, l: &Look, p: &Project, b: &Response, now: &[Part]) -> Option<Vec<Part>> {
    let (id, many_id) = (b.id, b.id.with("many"));
    let mut out = None;
    let shown = Popup::menu(b).width(320.0).gap(4.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let q = sought(ui, l, id, t!("Найти тип"));
        let mut many = now.len() > 1 || ui.data(|d| d.get_temp::<bool>(many_id)).unwrap_or(false);
        let same = |a: &Part, b: &Part| match (a, b) { (Part::Ref(..) | Part::Other(..), _) => a == b, _ => std::mem::discriminant(a) == std::mem::discriminant(b) };
        let mut take = |ui: &mut Ui, x: Part| {
            let had = now.iter().position(|y| same(y, &x));
            let v = match (many, had) { (true, Some(i)) if now.len() > 1 => { let mut v = now.to_vec(); v.remove(i); v } (true, None) => { let mut v = now.to_vec(); v.push(x); v } (_, Some(i)) => vec![now[i].clone()], (false, None) => vec![x] };
            if v != now { out = Some(v) }
            // a length is set in the same place
            if !many && now.iter().all(|y| !matches!(y, Part::Text { .. } | Part::Num { .. } | Part::Date(_))) && had.is_some() { ui.close() }
        };
        ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for (x, t) in [(Part::Text { len: 50, fixed: false }, t!("Строка")), (Part::Num { digits: 15, frac: 2, plus: false }, t!("Число")), (Part::Date("Date".into()), t!("Дата")), (Part::Bool, t!("Да или нет")), (Part::Other("v8:ValueStorage".into(), false), t!("Хранилище значения"))] {
                if !t.to_lowercase().contains(&q) { continue }
                let on = now.iter().any(|y| same(y, &x));
                if line(ui, l, Line { icon: part_icon(std::slice::from_ref(&x)), label: t, on, ..Default::default() }).clicked() { take(ui, x) }
            }
            ui.add_space(6.0);
            look::heading(ui, l, t!("Ссылка на объект"));
            let mut n = 0;
            for o in p.cfg.objects.iter().filter(|o| REFS.contains(&o.kind) && (o.low.contains(&q) || o.synonym.to_lowercase().contains(&q))).take(200) {
                let x = Part::Ref(o.kind.tag().into(), o.name.clone());
                let on = now.contains(&x);
                if line(ui, l, Line { icon: project::icon(o.kind), label: &o.name, note: tr(o.kind.ru()), on, ..Default::default() }).clicked() { take(ui, x) }
                n += 1;
            }
            if n == 0 { ui.label(egui::RichText::new(t!("Ничего не найдено")).color(l.muted)); }
        });
        ui.add_space(8.0);
        let size = |ui: &mut Ui, r: Rect, at: &str, name: &str, v: u32| -> Option<u32> {
            text(ui, pos2(r.left(), r.top() + 8.0), name, sans(SMALL), l.muted, r.width());
            cell(ui, l, Rect::from_min_max(pos2(r.left(), r.top() + 18.0), r.max), id.with(at), &v.to_string(), "", None, true).0?.parse().ok()
        };
        for (i, x) in now.iter().enumerate() {
            let put = |y: Part| { let mut v = now.to_vec(); v[i] = y; v };
            match x {
                Part::Text { len, fixed } => {
                    let r = area(ui, 50.0);
                    if let Some(n) = size(ui, half(r, 0), "len", t!("Длина, 0 без предела"), *len) { out = Some(put(Part::Text { len: n, fixed: *fixed })) }
                }
                Part::Num { digits, frac, plus } => {
                    let r = area(ui, 50.0);
                    if let Some(n) = size(ui, half(r, 0), "digits", t!("Всего цифр"), *digits) { out = Some(put(Part::Num { digits: n, frac: (*frac).min(n), plus: *plus })) }
                    if let Some(n) = size(ui, half(r, 1), "frac", t!("После запятой"), *frac) { out = Some(put(Part::Num { digits: *digits, frac: n, plus: *plus })) }
                    let r = area(ui, 36.0);
                    if tick(ui, l, r, id.with("plus"), *plus, t!("Только от нуля"), t!("Только от нуля")) { out = Some(put(Part::Num { digits: *digits, frac: *frac, plus: !plus })) }
                }
                Part::Date(d) => { ui.horizontal(|ui| for (k, t) in [("Date", t!("Дата")), ("Time", t!("Время")), ("DateTime", t!("Дата и время"))] { if ui.selectable_label(d == k, t).clicked() { out = Some(put(Part::Date(k.into()))) } }); }
                _ => {}
            }
        }
        let r = area(ui, 32.0);
        if tick(ui, l, r, many_id.with("tick"), many, t!("Несколько типов сразу"), t!("Несколько типов сразу")) && now.len() < 2 { many = !many; ui.data_mut(|d| d.insert_temp(many_id, many)); }
    });
    if shown.is_none() { forget(ui, id) }
    out
}
fn half(r: Rect, i: usize) -> Rect { let w = (r.width() - 8.0) / 2.0; Rect::from_min_size(pos2(r.left() + i as f32 * (w + 8.0), r.top()), vec2(w, r.height())) }

// ---- the page ----

struct Pen<'a> { l: &'a Look, s: &'a Sheet, p: &'a Project, out: Vec<Out> }
impl Pen<'_> {
    fn edit(&mut self, at: &str, typed: &str, f: impl FnOnce(&mut Draft) -> Result<(), String> + 'static) { self.out.push(Out::Edit(at.into(), typed.into(), Box::new(f))) }
    fn bad(&self, at: &str) -> Option<&str> { self.s.bad.as_ref().filter(|b| b.0 == at).map(|b| b.2.as_str()) }
    fn why(&self, ui: &mut Ui, at: &str) { if let Some(b) = self.s.bad.as_ref().filter(|b| b.0 == at) { error(ui, self.l, &b.1) } }
    /// A field with its name above.
    fn typed(&mut self, ui: &mut Ui, r: Rect, at: &str, name: &str, value: &str, hint: &str) -> Option<String> {
        text(ui, pos2(r.left(), r.top() + 8.0), name, sans(SMALL), self.l.muted, r.width());
        cell(ui, self.l, Rect::from_min_size(pos2(r.left(), r.top() + 18.0), vec2(r.width(), 32.0)), self.s.id(at), value, hint, self.bad(at), true).0
    }
    fn props(&mut self, ui: &mut Ui, w: &Way, v: &[Prop]) {
        let wide = ui.available_width() > 620.0;
        let n = if wide { 3 } else { 2 };
        // squares with words stand together, then fields
        let mut v = v.to_vec();
        v.sort_by_key(|p| matches!(p.2, Flag(..)));
        for row in v.chunk_by(|a, b| matches!(a.2, Flag(..)) == matches!(b.2, Flag(..))).flat_map(|g| g.chunks(n)) {
            let flags = matches!(row[0].2, Flag(..));
            let r = area(ui, if flags { 36.0 } else { 58.0 });
            let one = (r.width() - 16.0 * (n - 1) as f32) / n as f32;
            for (i, (prop, name, shape)) in row.iter().enumerate() {
                let r = Rect::from_min_size(pos2(r.left() + i as f32 * (one + 16.0), r.top()), vec2(one, r.height()));
                self.prop(ui, r, w, prop, name, *shape);
            }
            for (prop, ..) in row { self.why(ui, &format!("{} {prop}", key(w))) }
        }
    }
    fn prop(&mut self, ui: &mut Ui, r: Rect, w: &Way, prop: &'static str, name: &'static str, shape: Shape) {
        let name = tr(name);
        let (at, now, way, lang) = (format!("{} {prop}", key(w)), self.s.get(w, prop), w.clone(), self.s.lang.clone());
        match shape {
            Flag(no, yes, def) => {
                let on = if now.is_empty() { def } else { now != no };
                if tick(ui, self.l, r, self.s.id(&at), on, name, name) { self.edit(&at, "", move |d| d.set(&short(&way), prop, if on { no } else { yes })) }
            }
            Pick(v) => {
                text(ui, pos2(r.left(), r.top() + 8.0), name, sans(SMALL), self.l.muted, r.width());
                let is = v.iter().find(|x| x.0 == now).map_or(if now.is_empty() { v[0].1 } else { now.as_str() }, |x| x.1);
                let b = drop(ui, self.l, Rect::from_min_size(pos2(r.left(), r.top() + 18.0), vec2(r.width(), 32.0)), self.s.id(&at), "", tr(is), name, true);
                Popup::menu(&b).width(r.width().max(200.0)).gap(4.0).show(|ui| for (x, t) in v { if line(ui, self.l, Line { label: tr(t), on: *t == is, ..Default::default() }).clicked() { let way = way.clone(); self.edit(&at, "", move |d| d.set(&short(&way), prop, x)) } });
            }
            Size => if let Some(t) = self.typed(ui, r, &at, name, if now.is_empty() { "0" } else { &now }, "") { self.edit(&at, &t.clone(), move |d| { t.parse::<u32>().ok().filter(|n| *n <= 1024).ok_or(t!("Нужно целое число от 0 до 1024"))?; d.set(&short(&way), prop, &t) }) },
            Text => if let Some(t) = self.typed(ui, r, &at, name, &now, "") { self.edit(&at, &t.clone(), move |d| d.set(&short(&way), prop, &t)) },
            Words => if let Some(t) = self.typed(ui, r, &at, name, &now, if prop.ends_with("Format") { t!("Например: ЧДЦ=2") } else { "" }) { self.edit(&at, &t.clone(), move |d| d.set_words(&short(&way), prop, &lang, &t)) },
        }
    }
    /// Rows of one kind and an empty one for the next.
    fn table(&mut self, ui: &mut Ui, w: &Way, tag: &'static str) {
        let (l, s) = (self.l, self.s);
        let Some(part) = s.parts.iter().find(|p| p.way == *w) else { return };
        let typed = tag != "EnumValue";
        let full = ui.available_width();
        // name, heading, type, mark, buttons
        let (name, head, marks, acts) = (full * 0.3, full * 0.3, 104.0, 68.0);
        let col = |r: Rect, i: usize| { let x = [0.0, name, name + head, full - marks - acts, full - acts, full]; let x: [f32; 6] = if typed { x } else { [0.0, full * 0.45, full - acts, full - acts, full - acts, full] }; Rect::from_min_max(pos2(r.left() + x[i], r.top() + 2.0), pos2(r.left() + x[i + 1] - 4.0, r.bottom() - 2.0)) };
        let r = area(ui, 28.0);
        for (i, t) in [t!("Имя"), t!("Как видит пользователь"), t!("Тип"), t!("Обязательно")].iter().enumerate().take(if typed { 4 } else { 2 }) { let c = col(r, i); text(ui, pos2(c.left() + 8.0, c.center().y), t, sans(SMALL), l.muted, c.width()); }
        for i in part.items.iter().filter(|i| i.tag == tag) {
            let way = under(w, tag, &i.name);
            let at = key(&way);
            let open = s.open.as_ref() == Some(&at);
            let r = area(ui, 36.0);
            look::rule(ui, r, l);
            if open { ui.painter().rect_filled(r, 0.0, l.sel); }
            let seen = open || ui.rect_contains_pointer(r);
            if let Some(t) = cell(ui, l, col(r, 0), s.id(&format!("{at} Name")), &i.name, "", self.bad(&format!("{at} Name")), false).0 { let way = way.clone(); self.edit(&format!("{at} Name"), &t.clone(), move |d| d.set(&short(&way), "Name", &t)) }
            if let Some(t) = cell(ui, l, col(r, 1), s.id(&format!("{at} Synonym")), &i.title, "", None, false).0 { let (way, lang) = (way.clone(), s.lang.clone()); self.edit(&at, "", move |d| d.set_title(&short(&way), &lang, &t)) }
            if typed {
                let b = drop(ui, l, col(r, 2), s.id(&format!("{at} Type")), part_icon(&i.types), &type_name(&i.types), &t!("Тип поля {name}", name = i.name), false);
                if let Some(t) = types(ui, l, self.p, &b, &i.types) { let way = way.clone(); self.edit(&at, "", move |d| d.set_types(&short(&way), &t)) }
                let c = col(r, 3);
                let on = i.required;
                if tick(ui, l, Rect::from_min_max(pos2(c.left() + 8.0, c.top()), c.max), s.id(&format!("{at} must")), on, "", &t!("Обязательно: {name}", name = i.name)) { let way = way.clone(); self.edit(&at, "", move |d| d.set(&short(&way), "FillChecking", if on { "DontCheck" } else { "ShowError" })) }
            }
            if seen {
                let mut kid = ui.new_child(UiBuilder::new().id_salt(&at).max_rect(col(r, 4)).layout(egui::Layout::left_to_right(egui::Align::Center)));
                kid.spacing_mut().item_spacing.x = 0.0;
                if icon_button(&mut kid, l, icons::SLIDERS_HORIZONTAL, t!("Все свойства"), open).clicked() { self.out.push(Out::Edit("open".into(), at.clone(), Box::new(|_| Ok(())))) }
                if icon_button(&mut kid, l, icons::TRASH_2, t!("Удалить"), false).clicked() { let way = way.clone(); self.edit("said", &t!("Удалено «{name}». Вернуть: Ctrl+Z", name = i.name), move |d| d.remove(&short(&way))) }
            }
            self.why(ui, &format!("{at} Name"));
            self.why(ui, &at);
            if open { self.more(ui, &way, tag) }
        }
        let r = area(ui, 36.0);
        look::rule(ui, r, l);
        let at = format!("{} new {tag}", key(w));
        if s.start.take() || ui.interact(r, s.id(&at).with("row"), Sense::CLICK).clicked() { ui.memory_mut(|m| m.request_focus(s.id(&at))) }
        let (t, enter) = cell(ui, l, col(r, 0), s.id(&at), "", t!("Новое имя, затем Enter"), self.bad(&at), false);
        if let Some(t) = t.filter(|t| !t.is_empty()) {
            let (way, lang, ty) = (w.clone(), s.lang.clone(), if typed { vec![guess(&t, self.p)] } else { vec![] });
            self.edit(&at, &t.clone(), move |d| d.add(&short(&way), tag, &t, &lang, &ty));
            // the next name goes to the same place
            if enter { ui.memory_mut(|m| m.request_focus(s.id(&at))) }
        }
        self.why(ui, &at);
    }
    fn more(&mut self, ui: &mut Ui, w: &Way, tag: &'static str) {
        let l = self.l;
        Frame::NONE.fill(l.sel).inner_margin(Margin { left: 8, right: 8, top: 4, bottom: 8 }).show(ui, |ui| {
            if tag == "EnumValue" { self.props(ui, w, &[NOTE]) } else {
                self.props(ui, w, NEAR);
                let id = self.s.id(&format!("{} far", key(w)));
                let far = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                if look::link(ui, l, if far { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, t!("Ещё свойства")).clicked() { ui.data_mut(|d| d.insert_temp(id, !far)); }
                if far {
                    let mut v = FAR.to_vec();
                    if self.s.kind == Kind::Catalog && w.len() == 1 && self.s.get(&vec![], "Hierarchical") == "true" { v.extend(FAR_CATALOG) }
                    if tag == "Dimension" { v.extend(FAR_DIM); if self.s.kind == Kind::Info { v.extend(FAR_INFO) } }
                    self.props(ui, w, &v)
                }
            }
            ui.horizontal(|ui| for (down, i, t) in [(false, icons::ARROW_UP, t!("Выше")), (true, icons::ARROW_DOWN, t!("Ниже"))] { if look::link(ui, l, i, t).clicked() { let w = w.clone(); self.edit("", "", move |d| d.shift(&short(&w), down).map(|_| ())) } });
        });
    }
    /// Objects in a list of the object: registers of a document, owners of a catalog.
    fn refs(&mut self, ui: &mut Ui, prop: &'static str, note: &str, kinds: &[Kind], add: &str) {
        let (l, p) = (self.l, self.p);
        let now = self.s.list(prop);
        let all: Vec<(String, &registr::meta::MetaObj)> = p.cfg.objects.iter().filter(|o| kinds.contains(&o.kind)).map(|o| (format!("{}.{}", o.kind.tag(), o.name), o)).collect();
        if !note.is_empty() { look::caption(ui, l, note); ui.add_space(4.0) }
        if all.is_empty() { ui.label(egui::RichText::new(t!("Пока выбрать не из чего")).color(l.muted)); return }
        let put = |v: Vec<String>| move |d: &mut Draft| d.set_list(&[], prop, &v);
        let flip = |x: &String| { let mut v = now.clone(); match v.iter().position(|y| y == x) { Some(i) => { v.remove(i); } None => v.push(x.clone()) } v };
        // a few of them stand as they are, many are found by name
        let few = all.len() <= 12;
        let shown: Vec<_> = all.iter().filter(|(x, _)| few || now.contains(x)).collect();
        for row in shown.chunks(3) {
            let r = area(ui, 34.0);
            for (i, (x, o)) in row.iter().enumerate() {
                let w = r.width() / 3.0;
                let r = Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w - 8.0, r.height()));
                let label = if o.synonym.is_empty() { &o.name } else { &o.synonym };
                if tick(ui, l, r, self.s.id(&format!("{prop} {x}")), now.contains(x), label, &o.name) { let v = flip(x); self.edit("", "", put(v)) }
            }
        }
        if few { return }
        let b = look::link(ui, l, icons::PLUS, add);
        let shown = Popup::menu(&b).width(320.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let q = sought(ui, l, b.id, t!("Найти"));
            ScrollArea::vertical().max_height(300.0).show(ui, |ui| for (x, o) in all.iter().filter(|(_, o)| o.low.contains(&q) || o.synonym.to_lowercase().contains(&q)).take(200) {
                if line(ui, l, Line { icon: project::icon(o.kind), label: &o.name, note: tr(o.kind.ru()), on: now.contains(x), ..Default::default() }).clicked() { let v = flip(x); self.edit("", "", put(v)) }
            });
        });
        if shown.is_none() { forget(ui, b.id) }
    }
}
fn section(ui: &mut Ui, t: &str) { ui.add_space(24.0); ui.label(egui::RichText::new(t).font(bold(TEXT))); ui.add_space(6.0) }

/// Draws the page; what was done comes back.
pub fn show(ui: &mut Ui, l: &Look, s: &Sheet, p: &Project, o: usize) -> Vec<Out> {
    let mut a = Pen { l, s, p, out: vec![] };
    ScrollArea::vertical().id_salt(("object", &s.draft.path)).auto_shrink(false).show(ui, |ui| {
        let side = ((ui.available_width() - 872.0) / 2.0).max(24.0);
        Frame::NONE.inner_margin(Margin { left: side as i8, right: 24, top: 12, bottom: 32 }).show(ui, |ui| {
            ui.set_max_width(872.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover());
                look::icon(ui, r.center(), project::icon(s.kind), 22.0, l.acc);
                ui.label(egui::RichText::new(&s.name).font(bold(20.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if ui.add_enabled_ui(s.dirty(), |ui| icon_button(ui, l, icons::SAVE, t!("Сохранить Ctrl+S"), false)).inner.clicked() { a.out.push(Out::Save) }
                    if ui.add_enabled_ui(!s.redo.is_empty(), |ui| icon_button(ui, l, icons::REDO_2, t!("Повторить Ctrl+Y"), false)).inner.clicked() { a.out.push(Out::Redo) }
                    if ui.add_enabled_ui(!s.undo.is_empty(), |ui| icon_button(ui, l, icons::UNDO_2, t!("Отменить Ctrl+Z"), false)).inner.clicked() { a.out.push(Out::Undo) }
                });
            });
            ui.add_space(8.0);
            let r = area(ui, 52.0);
            if let Some(t) = a.typed(ui, half(r, 0), "Name", t!("Имя в коде"), &s.name, "") { a.out.push(Out::Rename(t)) }
            if let Some(t) = a.typed(ui, half(r, 1), "Synonym", t!("Как видит пользователь"), &s.title, "") { let lang = s.lang.clone(); a.edit("Synonym", "", move |d| d.set_title(&[], &lang, &t)) }
            a.why(ui, "Name");
            let root: Way = vec![];
            match s.kind {
                Kind::Enum => { section(ui, t!("Значения")); a.table(ui, &root, "EnumValue") }
                Kind::Constant => {
                    section(ui, t!("Тип значения"));
                    let r = area(ui, 32.0);
                    let b = drop(ui, l, Rect::from_min_size(r.min, vec2(320.0, 32.0)), s.id("Type"), part_icon(&s.types), &type_name(&s.types), t!("Тип значения"), true);
                    if let Some(t) = types(ui, l, p, &b, &s.types) { a.edit("Type", "", move |d| d.set_types(&[], &t)) }
                    a.why(ui, "Type");
                }
                k if k.register() => for (tag, t) in [("Dimension", t!("Измерения: по чему считаем")), ("Resource", t!("Ресурсы: что считаем")), ("Attribute", t!("Реквизиты"))] { section(ui, t); a.table(ui, &root, tag) },
                Kind::Journal | Kind::Sequence => {}
                _ => {
                    section(ui, t!("Реквизиты"));
                    a.table(ui, &root, "Attribute");
                    for t in &s.parts[1..] {
                        ui.add_space(24.0);
                        let at = key(&t.way);
                        let open = s.open.as_ref() == Some(&at);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(t!("Таблица «{name}»", name = t.way[0].1)).font(bold(TEXT)));
                            if icon_button(ui, l, icons::SLIDERS_HORIZONTAL, t!("Имя и свойства таблицы"), open).clicked() { a.out.push(Out::Edit("open".into(), at.clone(), Box::new(|_| Ok(())))) }
                            if icon_button(ui, l, icons::TRASH_2, t!("Удалить таблицу"), false).clicked() { let w = t.way.clone(); a.edit("said", &t!("Удалена таблица «{name}». Вернуть: Ctrl+Z", name = w[0].1), move |d| d.remove(&short(&w))) }
                        });
                        if open {
                            Frame::NONE.fill(l.sel).inner_margin(8).show(ui, |ui| {
                                let r = area(ui, 52.0);
                                if let Some(x) = a.typed(ui, half(r, 0), &format!("{at} Name"), t!("Имя в коде"), &t.way[0].1, "") { let w = t.way.clone(); a.edit(&format!("{at} Name"), &x.clone(), move |d| d.set(&short(&w), "Name", &x)) }
                                if let Some(x) = a.typed(ui, half(r, 1), &format!("{at} Synonym"), t!("Как видит пользователь"), &t.title, "") { let (w, lang) = (t.way.clone(), s.lang.clone()); a.edit("", "", move |d| d.set_title(&short(&w), &lang, &x)) }
                                a.why(ui, &format!("{at} Name"));
                                a.props(ui, &t.way, &[("FillChecking", t!("Нужна хотя бы одна строка"), Flag("DontCheck", "ShowError", false)), ("ToolTip", t!("Подсказка"), Words), NOTE]);
                            });
                        }
                        a.table(ui, &t.way, "Attribute");
                    }
                    ui.add_space(8.0);
                    if look::link(ui, l, icons::TABLE_2, t!("Добавить таблицу")).clicked() {
                        let name = (1..).map(|n| format!("Таблица{n}")).find(|n| !s.parts[0].items.iter().any(|i| i.name.to_lowercase() == n.to_lowercase())).unwrap_or_default();
                        let (lang, at) = (s.lang.clone(), key(&vec![("TabularSection".into(), name.clone())]));
                        a.edit("table", &at, move |d| d.add(&[], "TabularSection", &name, &lang, &[]));
                    }
                }
            }
            let (title, main, more) = of_kind(s.kind);
            if s.kind == Kind::Document {
                section(ui, t!("Проведение"));
                a.props(ui, &root, words!(&[("Posting", "Документ проводится", Flag("Deny", "Allow", true))]));
                if s.get(&root, "Posting") != "Deny" { a.refs(ui, "RegisterRecords", t!("В какие регистры документ пишет движения"), &[Kind::Accum, Kind::Info, Kind::Ledger, Kind::Calc], t!("Добавить регистр")) }
            }
            if !main.is_empty() { section(ui, tr(title)); a.props(ui, &root, main) }
            ui.add_space(16.0);
            if look::link(ui, l, if s.all { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, t!("Все свойства объекта")).clicked() { a.out.push(Out::Edit("all".into(), String::new(), Box::new(|_| Ok(())))) }
            if s.all {
                a.props(ui, &root, more);
                if s.kind == Kind::Catalog { section(ui, t!("Владельцы")); a.refs(ui, "Owners", t!("Элементы этого справочника принадлежат элементам этих"), &[Kind::Catalog, Kind::Chart, Kind::Accounts, Kind::Exchange], t!("Добавить владельца")) }
                if s.kind == Kind::Document { section(ui, t!("Ввод на основании")); a.refs(ui, "BasedOn", t!("Документ можно заполнить из этих"), &[Kind::Catalog, Kind::Document, Kind::Task, Kind::Process], t!("Добавить основание")) }
            }
            section(ui, t!("Модули"));
            if s.kind == Kind::Process && line(ui, l, Line { icon: icons::WORKFLOW, label: t!("Карта маршрута"), ..Default::default() }).clicked() { a.out.push(Out::Go(What::Scheme(o))) }
            for f in p.modules(o) { if line(ui, l, Line { icon: icons::BRACES, label: p.files[f].part(), note: if p.files[f].path.exists() { "" } else { t!("создать") }, ..Default::default() }).clicked() { a.out.push(Out::Go(What::Module(f))) } }
            let users: Vec<usize> = p.cfg.objects[o].documents.clone();
            if !users.is_empty() { section(ui, t!("Пишут документы")); for i in users { let x = &p.cfg.objects[i]; if line(ui, l, Line { icon: project::icon(x.kind), label: &x.name, note: tr(x.kind.ru()), ..Default::default() }).clicked() { a.out.push(Out::Go(What::Object(i))) } } }
        });
    });
    a.out
}
impl Sheet {
    /// Does what [`show`] has brought about the page itself. A message for the status line comes back.
    pub fn take(&mut self, x: Out) -> Option<String> {
        match x {
            Out::Edit(at, to, _) if at == "open" => { self.open = if self.open.as_ref() == Some(&to) { None } else { Some(to) }; None }
            Out::Edit(at, ..) if at == "all" => { self.all = !self.all; None }
            Out::Edit(at, to, f) => {
                let old = self.open.clone();
                let ok = self.edit(at.clone(), to.clone(), f);
                match at.as_str() {
                    "said" if ok => return Some(to),
                    "table" if ok => self.open = Some(to),
                    // the open row keeps its place under its new name
                    _ => if let (true, Some(row)) = (ok, at.strip_suffix(" Name")) { if old.as_deref() == Some(row) { if let Some(i) = row.rfind('.') { self.open = Some(format!("{}{to}", &row[..=i])) } } }
                }
                // a refusal without a place of its own is said below
                self.bad.as_ref().filter(|b| b.0.is_empty() || b.0 == "table" || b.0 == "said").map(|b| b.1.clone())
            }
            Out::Undo | Out::Redo => { let f = matches!(x, Out::Redo); (!self.back(f)).then(|| t!("Больше нечего").into()) }
            _ => None,
        }
    }
}

// ---- questions about a whole object ----

/// A place that names an object.
#[derive(Clone, Debug, PartialEq)]
pub struct Use { pub icon: &'static str, pub label: String, pub note: String, pub what: Option<What> }
/// A place with the old name of a field, and whether to change it.
pub struct Spot { pub place: registr::names::Place, pub on: bool, pub icon: &'static str, pub label: String }
pub enum Form {
    /// `from`: a copy of this one.
    New { kind: Kind, from: Option<String>, name: String, title: String, own: bool },
    Rename { kind: Kind, old: String, new: String },
    /// Where it is used, and whether to delete it.
    Uses { kind: Kind, name: String, delete: bool },
    /// What the program will do with its base when it starts; the size of its file.
    Base { changes: Vec<Change>, size: Option<u64> },
    /// Fields that have other names now, and places that say the old ones.
    Names { moved: Vec<registr::names::Moved>, places: Vec<Spot> },
}
/// A form on the screen, what it waits for, what went wrong.
pub struct Ask { pub form: Form, pub uses: Option<Vec<Use>>, pub busy: bool, pub bad: String, pub fresh: bool }
pub enum Answer { Cancel, Do, Go(What) }
fn new_title(k: Kind) -> &'static str { match k { Kind::Catalog => t!("Новый справочник"), Kind::Document => t!("Новый документ"), Kind::Enum => t!("Новое перечисление"), Kind::Accum => t!("Новый регистр накопления"), Kind::Info => t!("Новый регистр сведений"), Kind::Constant => t!("Новая константа"), _ => t!("Новый объект") } }
pub fn new_label(k: Kind) -> &'static str { new_title(k) }

/// A line about one change of the base.
fn change(ui: &mut Ui, l: &Look, c: &Change) {
    let r = area(ui, 36.0);
    look::rule(ui, r, l);
    let rows = |n: u64| t!("{n} {n|значение|значения|значений}", n);
    let name = if c.field.is_empty() { c.object.clone() } else { format!("{}: «{}»", c.object, c.field) };
    let (icon, tint, label, note, bad) = match &c.what {
        Turn::New => (icons::PLUS, l.acc, name, t!("новое, пустое").to_string(), false),
        Turn::Renamed { from } => (icons::ARROW_LEFT_RIGHT, l.muted, t!("{name}, раньше «{from}»", name, from), t!("данные сохранятся").into(), false),
        Turn::Retyped { from, to, lost: 0 } => (icons::ARROW_LEFT_RIGHT, l.muted, t!("{name}: {from} станет {to}", name, from, to), t!("данные сохранятся").into(), false),
        Turn::Retyped { from, to, lost } => (icons::TRIANGLE_ALERT, l.err, t!("{name}: {from} станет {to}", name, from, to), t!("не подойдёт: {n}", n = rows(*lost)), true),
        Turn::Gone { rows: 0 } => (icons::TRASH_2, l.muted, name, t!("было пустым").into(), false),
        Turn::Gone { rows: n } => (icons::TRASH_2, l.warn, name, t!("скроется: {n}", n = rows(*n)), false),
    };
    look::icon(ui, pos2(r.left() + 10.0, r.center().y), icon, 16.0, tint);
    let g = ui.painter().layout_no_wrap(note.clone(), sans(SMALL), if bad { l.err } else { l.muted });
    let w = g.size().x;
    ui.painter().galley(pos2(r.right() - w - 8.0, r.center().y - g.size().y / 2.0), g, l.muted);
    text(ui, pos2(r.left() + 28.0, r.center().y), &label, sans(TEXT), l.text, r.width() - w - 48.0);
    let _ = ui.interact(r, ui.scope_id().with((&label, "change")), Sense::hover()).on_hover_text(label);
}
const SPOT: f32 = 32.0;
/// Places by lines: first those that are surely ours, then those that only look so.
fn spots(ui: &mut Ui, l: &Look, places: &mut [Spot]) {
    let sure = places.iter().filter(|s| s.place.sure).count();
    let (a, b) = places.split_at_mut(sure);
    for (title, v) in [(t!("Точно это поле"), a), (t!("Имя такое же, поле может быть другим"), b)] {
        if v.is_empty() { continue }
        let on = v.iter().filter(|s| s.on).count();
        let r = area(ui, SPOT);
        if tick(ui, l, r, Id::unique(("spots", title)), on == v.len(), &format!("{title}: {}", v.len()), title) { let to = on < v.len(); for s in v.iter_mut() { s.on = to } }
        ScrollArea::vertical().id_salt(title).max_height(230.0).auto_shrink([false, true]).show_rows(ui, SPOT, v.len(), |ui, rows| for i in rows {
            let r = area(ui, SPOT);
            look::rule(ui, r, l);
            let s = &mut v[i];
            // the whole line is the button
            let e = ui.interact(r, Id::unique(("spot-line", title, i)), Sense::click());
            if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
            if tick(ui, l, r, Id::unique(("spot", title, i)), s.on, "", &s.place.text) || e.clicked() { s.on = !s.on }
            let w = 200.0;
            text(ui, pos2(r.left() + 30.0, r.center().y), &s.place.text, look::mono(12.5), l.text, r.width() - w - 46.0);
            look::icon(ui, pos2(r.right() - w - 2.0, r.center().y), s.icon, 14.0, l.muted);
            text(ui, pos2(r.right() - w + 12.0, r.center().y), &s.label, sans(SMALL), l.muted, w - 18.0);
            e.on_hover_text(format!("{}\n{}", s.label, s.place.text));
        });
        ui.add_space(12.0);
    }
}
pub fn ask(ctx: &egui::Context, l: &Look, a: &mut Ask) -> Option<Answer> {
    let mut out = None;
    let m = egui::Modal::new(Id::unique("object-ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
        ui.set_width(match a.form { Form::Base { .. } => 560.0, Form::Names { .. } => 720.0, _ => 440.0 });
        let head = |ui: &mut Ui, t: &str| { ui.label(egui::RichText::new(t).font(bold(18.0))); ui.add_space(8.0) };
        let (mut yes, mut red) = (Some(t!("Создать")), false);
        match &mut a.form {
            Form::New { kind, from, name, title, own } => {
                head(ui, &match from { Some(f) => t!("Копия «{f}»", f), None => new_title(*kind).into() });
                let put = |ui: &mut Ui, id: &str, label: &str, hint: &str, t: &mut String| { look::caption(ui, l, label); ui.add_space(4.0); let e = look::field(ui, l, id, hint, t); ui.add_space(12.0); e };
                let e = put(ui, "new-name", t!("Имя в коде"), t!("Например: ЗаказыПокупателей"), name);
                if a.fresh { e.request_focus(); a.fresh = false }
                if e.changed() { a.bad.clear(); if !*own { *title = title_of(name) } }
                if from.is_none() && put(ui, "new-title", t!("Как видит пользователь"), "", title).changed() { *own = true }
            }
            Form::Rename { old, new, .. } => {
                head(ui, t!("Переименовать объект"));
                ui.add(egui::Label::new(t!("«{old}» станет «{new}». Имя поменяется само: в полях, формах, ролях, модулях и запросах.", old, new)).wrap());
                ui.add_space(12.0);
                yes = Some(t!("Переименовать"));
            }
            Form::Base { changes, size } => {
                head(ui, t!("База будет изменена"));
                let moves = changes.iter().any(|c| matches!(c.what, Turn::Renamed { .. } | Turn::Retyped { .. }));
                let note = match (moves, size) { (false, _) => t!("Данные, которых больше нет в конфигурации, останутся в базе и вернутся вместе с ней").into(), (true, Some(n)) => t!("Перед обновлением сделается копия базы, {n} МБ", n = n.div_ceil(1 << 20)), (true, None) => t!("База на сервере: сделайте её копию сами, например через pg_dump").into() };
                ui.add(egui::Label::new(egui::RichText::new(note).color(l.muted)).wrap());
                ui.add_space(8.0);
                ScrollArea::vertical().max_height(300.0).show_rows(ui, 36.0, changes.len(), |ui, rows| for c in &changes[rows] { change(ui, l, c) });
                ui.add_space(12.0);
                yes = Some(t!("Обновить и запустить"));
            }
            Form::Names { moved, places } => {
                head(ui, t!("Заменить старое имя?"));
                let names: Vec<String> = moved.iter().map(|m| t!("{object}: «{old}» теперь «{new}»", object = m.object.clone() + & m.table.as_ref().map(|t| format!(", {t}")).unwrap_or_default(), old = m.old, new = m.new)).collect();
                ui.add(egui::Label::new(egui::RichText::new(names.join("\n")).color(l.muted)).wrap());
                ui.add_space(8.0);
                spots(ui, l, places);
                yes = places.iter().any(|s| s.on).then_some(t!("Заменить отмеченные"));
            }
            Form::Uses { name, delete, .. } => {
                let used = a.uses.as_ref().is_some_and(|u| !u.is_empty());
                head(ui, &if !*delete { t!("Где используется «{name}»", name) } else if used { t!("Сначала уберите ссылки").into() } else { t!("Удалить «{name}»?", name) });
                yes = if *delete && a.uses.as_ref().is_some_and(|u| u.is_empty()) { red = true; Some(t!("Удалить объект")) } else { None };
                if red { ui.add(egui::Label::new(egui::RichText::new(t!("Объект уйдёт из конфигурации вместе с формами и модулями, из ролей и подсистем. Данные в базе останутся.")).color(l.muted)).wrap()); ui.add_space(12.0) }
                else if *delete && used { ui.label(egui::RichText::new(t!("«{name}» используется здесь:", name)).color(l.muted)); ui.add_space(8.0) }
            }
        }
        if !matches!(a.form, Form::New { .. } | Form::Base { .. } | Form::Names { .. }) { match &a.uses {
            None => { ui.horizontal(|ui| { ui.spinner(); ui.label(t!("Ищу, где он используется…")); }); ui.add_space(12.0); }
            Some(u) => {
                if let (Form::Rename { .. }, false) = (&a.form, u.is_empty()) { ui.add(egui::Label::new(egui::RichText::new(t!("Изменятся модули:")).color(l.muted)).wrap()); ui.add_space(8.0) }
                if let (Form::Uses { delete: false, .. }, true) = (&a.form, u.is_empty()) { ui.label(egui::RichText::new(t!("Нигде")).color(l.muted)); }
                ScrollArea::vertical().max_height(280.0).show_rows(ui, look::ROW, u.len(), |ui, rows| for x in &u[rows] { if line(ui, l, Line { icon: x.icon, label: &x.label, note: &x.note, ..Default::default() }).clicked() { if let Some(w) = x.what { out = Some(Answer::Go(w)) } } });
                ui.add_space(12.0);
            }
        } }
        if !a.bad.is_empty() { error(ui, l, &a.bad); ui.add_space(8.0) }
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if a.busy { ui.spinner(); return }
            let can = matches!(a.form, Form::New { .. } | Form::Base { .. } | Form::Names { .. }) || a.uses.is_some();
            if let Some(y) = yes {
                let mut look = *l;
                if red { look.main = if l.dark { Color32::from_rgb(0xb0, 0x3a, 0x2c) } else { l.err } }
                if ui.add_enabled_ui(can, |ui| look::main_button(ui, &look, if red { icons::TRASH_2 } else { icons::CHECK }, y, "")).inner.clicked() { out = Some(Answer::Do) }
            }
            if ui.button(if matches!(a.form, Form::Names { .. }) { t!("Оставить как есть") } else if yes.is_some() { t!("Отмена") } else { t!("Понятно") }).clicked() { out = Some(Answer::Cancel) }
        });
        // Enter creates; a deletion waits for its button
        if out.is_none() && !a.busy && (matches!(a.form, Form::New { .. } | Form::Base { .. } | Form::Names { .. }) && !std::mem::take(&mut a.fresh) || matches!(a.form, Form::Rename { .. }) && a.uses.is_some()) && ui.input(|i| i.key_pressed(Key::Enter)) { out = Some(Answer::Do) }
    });
    if out.is_none() && !a.busy && m.should_close() { out = Some(Answer::Cancel) }
    out
}
