//! A form of the configuration on the screen: elements of `Form.xml` in the look of the program.
use crate::{icons, signs};
use crate::phone;
use crate::look::{self, Look, ROW, SMALL, TEXT, bold, caption, icon, icon_button, link, main_button, plain_button, sans, text};
use crate::sheets;
use crate::fields::{self, Around, Did};
use crate::list::setup::worn;
use crate::work::PAUSE;
use eframe::egui::{self, Align, Frame, Id, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::commands::BASIS;
use registr::feed::Row;
use registr::form::{Item, TitleAt, What, form};
use registr::interp::Interp;
use registr::meta::Field;
use registr::objects::Obj;
use registr::ui::{self, Cell, Edit};
use registr::usage::{Event, Part, Place};
use registr::value::Value;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;
mod chart;
mod days;
mod hands;
mod bar;
mod place;
mod tiles;

/// What the person did; it runs after the drawing, because a module may change the form.
enum Act { /** Rows have come to a table that stands on none. */ First(usize), /** A block of a graphical scheme, or an empty place; pressed twice. */ Block(usize, Option<usize>, bool), /** An area of a map is pressed; the others stay chosen. */ Area(usize, u32, bool), /** A point and a series of a chart, taken with two clicks. */ Part(usize, usize, usize), /** Days of a calendar are chosen; one is taken with two clicks. */ Days(usize, Vec<i64>), Day(usize, i64), Press(usize), /** A formatted document has got another text. */ Retype(usize, String), /** The text of a field changes. */ Typing(usize, String), Command(&'static str), /** A command by its whole name. */ Given(String), /** A standard command of a table. */ Table(usize, &'static str), /** A field becomes empty. */ Clear(usize, Option<usize>), /** What a field shows is opened. */ Show(usize, Option<usize>), /** Rows up to this one are chosen; one more is, or is not. */ Range(usize, usize), Turn(usize, usize), /** A branch of a tree opens or shuts. */ Branch(usize, usize), /** By a column of a list. */ Sort(usize, usize, bool), /** A link in a title. */ Follow(usize, String), /** Something new on the basis of this. */ Make(usize), /** A command of the configuration. */ Own(usize), Enter(usize, Option<usize>, Value), Stand(usize, usize), Open(usize, Option<usize>), Add(usize), Drop(usize), Page(usize, usize), Start(usize, Option<usize>, Option<usize>), Chosen(usize), Detail(usize, usize, usize), /** `Расшифровка` of a part of a drawing. */ Drawn(usize, Value) }
pub struct Managed {
    pub f: Rc<Obj>,
    /// What is typed and not accepted yet.
    typed: HashMap<(usize, Option<usize>), Cell>,
    /// Said under a field: what was there and does not suit any more.
    hints: HashMap<(usize, Option<usize>), String>,
    /// From which field the window has to show another page.
    pub far: Option<(usize, Option<usize>, Did)>,
    pub error: Option<(String, Vec<String>)>,
    /// A command that met the change of another, and the object whose uses are asked for: the window takes them.
    pub clash: Option<(registr::clash::Clash, &'static str)>, pub uses: Option<crate::order::Obj>, /** A process whose map is asked for. */ pub map: Option<crate::order::Obj>,
    /// Where elements and cells were in the last frame: files are dropped onto them.
    pub spots: Vec<crate::work::drops::Spot>,
    /// Only a picture for the editor of forms: where each element is, a column and the heading of a page, too.
    pub drawn: Option<Vec<(usize, Rect)>>,
    acts: Vec<Act>, items: Vec<Item>, find: String, reveal: bool,
    /// Elements some message is about, by row, and its text.
    marked: HashMap<(usize, Option<usize>), String>,
    /// The text the list was asked for, what is being typed and since when.
    sought: (String, Option<(String, Instant)>),
    hands: hands::Hands,
    /// The conditional appearance and what it makes of the elements outside of tables; pictures that were read.
    rules: Vec<registr::shown::Rule>, look: HashMap<usize, registr::shown::Dress>, pictures: std::cell::RefCell<HashMap<String, Option<Rc<registr::picture::Image>>>>,
    /// Fields of a calendar: how many months were turned, what their days look like and for which moment.
    days: HashMap<usize, days::Days>, maps: HashMap<usize, crate::map::Map>, routes: HashMap<usize, crate::flow::Canvas>,
    /// Files of PDF in fields.
    papers: HashMap<usize, crate::paper_view::PaperView>,
    /// Charts, as a person sees them now.
    charts: HashMap<usize, chart::Seen>, /** What a person has chosen for them, and for which kind of the chart. */ views: HashMap<usize, (String, registr::chart::View)>,
    /// Filters and totals of lists.
    over: HashMap<usize, bar::Over>,
    /// The field that takes the focus, and what the window says below.
    pub go: Option<Id>, pub note: Option<String>, pub link: Option<String>,
    /// It has a small place among others, `room` high; `apart`: the person wants it in a tab of its own.
    pub small: bool, pub room: f32, pub apart: bool,
}
const LINE: f32 = 36.0;
/// The widest a field gets when nobody asked for more.
const FIELD: f32 = 420.0;
/// The picture of a well-known command: by the standard one, else by what is written on the button. The rest have none.
fn sign(command: &str, title: &str) -> &'static str {
    let std = if command.contains("StandardCommand") { command.rsplit('.').next().unwrap_or("") } else { command };
    match std {
        "Post" | "PostAndClose" => icons::CIRCLE_CHECK,
        "UndoPosting" => icons::CIRCLE_DASHED,
        "SetDeletionMark" | "Delete" => icons::TRASH_2,
        "Copy" => icons::COPY,
        "Change" => icons::PENCIL,
        "Create" | "Add" => icons::PLUS,
        "CreateFolder" => icons::FOLDER_PLUS,
        "Write" | "WriteAndClose" => icons::SAVE,
        "Refresh" | "Reread" => icons::REFRESH_CW,
        "MoveUp" => icons::ARROW_UP,
        "MoveDown" => icons::ARROW_DOWN,
        "Find" => icons::SEARCH,
        "ListSettings" => icons::SLIDERS_HORIZONTAL,
        "uses" => icons::LINK,
        "link" => icons::SHARE_2,
        _ => match title.to_lowercase().split_whitespace().next().unwrap_or("").trim_end_matches(',') {
            "печать" | "напечатать" | "распечатать" | "print" | "çop" => icons::PRINTER,
            "провести" => icons::CIRCLE_CHECK,
            "обновить" => icons::REFRESH_CW,
            "удалить" => icons::TRASH_2,
            "добавить" | "создать" | "новая" | "новый" | "yangi" | "new" => icons::PLUS,
            "найти" => icons::SEARCH,
            "очистить" | "tozalaş" | "clear" => icons::ERASER,
            "оплата" | "оплатить" | "tölaş" | "tölov" | "pay" | "payment" => icons::CREDIT_CARD,
            "рассчитать" | "пересчитать" | "calculate" => icons::CALCULATOR,
            "наличные" | "naqd" | "cash" => icons::BANKNOTE,
            "карта" | "karta" | "card" => icons::CREDIT_CARD,
            "возврат" | "вернуть" | "qaytariş" | "return" => icons::UNDO_2,
            "оплачено" | "tölandi" | "paid" => icons::CHECK,
            _ => shift_sign(title),
        },
    }
}
/// What opens and closes a shift of a till: the verb is not always the first word.
fn shift_sign(title: &str) -> &'static str {
    match title.to_lowercase().as_str() {
        "открыть смену" | "новая смена" | "smenani oçiş" | "yangi smena" | "open the shift" | "new shift" => icons::LOCK_OPEN,
        "закрыть смену" | "smenani yopiş" | "close the shift" => icons::LOCK,
        words => sheet_sign(words),
    }
}

/// Tools over a printed sheet that a module changes.
fn sheet_sign(words: &str) -> &'static str {
    match words {
        "жирный" | "полужирный" | "qalin" | "bold" => icons::BOLD,
        "крупнее" | "katta" | "bigger" => icons::TYPE,
        "влево" | "çapga" | "left" => icons::TEXT_ALIGN_START,
        "по центру" | "örtaga" | "centre" => icons::TEXT_ALIGN_CENTER,
        "вправо" | "öngga" | "right" => icons::TEXT_ALIGN_END,
        "линия снизу" | "pastki çiziq" | "line below" => icons::UNDERLINE,
        "на всю ширину" | "butun eniga" | "whole width" => icons::TABLE_CELLS_MERGE,
        "добавить строку" | "qator qöşiş" | "add a row" => icons::PLUS,
        "удалить строку" | "qatorni öçiriş" | "delete the row" => icons::TRASH_2,
        "штрихкод" | "ştrix-kod" | "barcode" => icons::BARCODE,
        "qr-код" | "qr kod" | "qr code" => icons::QR_CODE,
        "логотип" | "logotip" | "logo" => icons::IMAGE,
        "отменить изменение" | "ortga qaytariş" | "undo" => icons::UNDO_2,
        "пробная печать" | "sinov bosişi" | "trial print" => icons::PRINTER,
        _ => "",
    }
}

/// So many rows of a table are looked through for the widest figure.
const MEASURED: usize = 50;
/// Widths of columns: each has its part of the room, but not less than it needs; the others give that up.
fn shares(parts: &[f32], needs: &[f32], room: f32) -> Vec<f32> {
    let mut fixed = vec![false; parts.len()];
    loop {
        let taken: f32 = needs.iter().zip(&fixed).filter(|(_, fixed)| **fixed).map(|(need, _)| need).sum();
        let free: f32 = parts.iter().zip(&fixed).filter(|(_, fixed)| !**fixed).map(|(part, _)| part).sum();
        let share = |part: f32| (room - taken).max(0.0) * part / free.max(f32::MIN_POSITIVE);
        let tight: Vec<usize> = (0..parts.len()).filter(|k| !fixed[*k] && share(parts[*k]) < needs[*k]).collect();
        if tight.is_empty() { return (0..parts.len()).map(|k| if fixed[k] { needs[k] } else { share(parts[k]) }).collect() }
        tight.into_iter().for_each(|k| fixed[k] = true);
    }
}
impl Managed {
    pub fn new(f: Rc<Obj>) -> Managed { Managed { f, typed: HashMap::new(), marked: HashMap::new(), sought: Default::default(), hints: HashMap::new(), days: HashMap::new(), maps: HashMap::new(), routes: HashMap::new(), papers: HashMap::new(), charts: HashMap::new(), views: HashMap::new(), over: HashMap::new(), far: None, error: None, acts: vec![], spots: vec![], drawn: None, clash: None, uses: None, map: None, items: vec![], find: String::new(), reveal: false, hands: Default::default(), rules: vec![], look: HashMap::new(), pictures: Default::default(), go: None, note: None, link: None, small: false, room: 0.0, apart: false } }
    pub fn dirty(&self) -> bool { form(&self.f).dirty.get() || !self.typed.is_empty() }
    /// Keeps what a call said: an error, messages, or nothing.
    pub fn say<T>(&mut self, i: &Interp, r: Result<T, registr::interp::Exc>) -> Option<T> {
        let m: Vec<String> = i.messages.borrow_mut().drain(..).collect();
        for x in i.marks.borrow_mut().drain(..) { if let Some(at) = i.marked(&self.f, &x) { self.marked.entry(at).or_insert(x.text); } }
        match r {
            Ok(v) => { if !m.is_empty() { self.error = Some((t!("Сообщения").into(), m)) } Some(v) }
            Err(x) => { self.error = Some((t!("Ошибка").into(), m.into_iter().chain([x.to_string()]).collect())); None }
        }
    }
    /// The list a person moves in with the arrows.
    fn list(&self, i: &Interp) -> Option<usize> { (1..self.items.len()).find(|k| self.items[*k].what == What::Table && !self.items[*k].gone && i.is_list(&self.f, *k)) }
    pub fn is_list(&self, i: &Interp) -> bool { self.list(i).is_some() }
    pub fn refresh(&mut self, i: &Interp) { i.refresh_lists() }
    /// Writes the form for the window; what stands in the way is on it, or in `clash`.
    pub fn write_now(&mut self, i: &Interp) -> bool {
        let r = i.write_form(&self.f.clone(), None);
        if r.is_err() && self.clashed(i, "Write") { return false }
        self.say(i, r) == Some(true)
    }
    /// Whether a refused command met the change of another.
    fn clashed(&mut self, i: &Interp, command: &'static str) -> bool {
        let Ok(v) = i.main_value(&self.f) else { return false };
        match i.clash(&v) { Ok(Some(c)) => { i.messages.borrow_mut().clear(); i.marks.borrow_mut().clear(); self.clash = Some((c, command)); true } _ => false }
    }
    /// Takes both changes and does the command again.
    pub fn merged(&mut self, i: &Interp, c: &registr::clash::Clash, theirs: &[bool], command: &'static str) {
        if let Ok(v) = i.main_value(&self.f) { i.settle(&v, c, theirs) }
        form(&self.f).dirty.set(true);
        self.acts.push(Act::Command(command));
    }
    pub fn name(&self, i: &Interp) -> String { i.main_value(&self.f).and_then(|v| i.get(&v, "ссылка")).and_then(|v| i.text(&v)).unwrap_or_default() }
    pub fn write(&mut self) { self.acts.push(Act::Command("Write")) }

    /// Runs what the person asked for.
    pub fn run(&mut self, i: &Interp) {
        // a button takes what is typed in a field with it
        let rows = |a: &Act| matches!(a, Act::Add(_) | Act::Drop(_) | Act::Table(..));
        if self.acts.iter().any(|a| rows(a) || matches!(a, Act::Press(_) | Act::Command(_) | Act::Make(_) | Act::Own(_) | Act::Given(_) | Act::Follow(..))) && !self.settled(i, self.acts.iter().all(|a| rows(a) || matches!(a, Act::Stand(..)))) { self.acts.clear(); return }
        let kept = if self.acts.is_empty() { vec![] } else { self.rows_kept(i) };
        for a in std::mem::take(&mut self.acts) {
            let f = self.f.clone();
            if !matches!(a, Act::Typing(..) | Act::Stand(..) | Act::Chosen(_) | Act::Range(..) | Act::Turn(..) | Act::Branch(..) | Act::Page(..)) { self.error = None; if !matches!(a, Act::Table(_, "copytoclipboard" | "selectall")) { self.hands.back = None } }
            // what a message said is about what was there before
            match &a { Act::Enter(k, row, _) => { self.marked.remove(&(*k, *row)); } Act::Press(_) | Act::Command(_) | Act::Given(_) => self.marked.clear(), _ => {} }
            let r = match a {
                Act::Press(k) => { let c = self.items.get(k).map(|x| x.command.clone()).unwrap_or_default(); if self.aimed(i, &c) { Ok(()) } else { i.press(&f, k) } }
                Act::Block(k, b, twice) => i.press_block(&f, k, b, twice),
                Act::Area(k, a, many) => i.press_area(&f, k, a, many).and_then(|_| { let s = i.map_shown(&f, k); i.keep_map(&f, k, self.maps.get(&k).and_then(|m| m.place(&s))) }),
                Act::Days(k, d) => i.choose_days(&f, k, &d),
                Act::Part(k, p, s) => i.open_part(&f, k, p, s),
                Act::Day(k, d) => i.take_day(&f, k, d),
                Act::Given(c) => i.command(&f, &c),
                Act::Table(t, c) if registr::standard::OF_WINDOW.contains(&c) => { self.in_window(i, t, c); Ok(()) }
                Act::Table(t, c) => {
                    let name = self.items[t].name.clone();
                    let r = i.command(&f, &format!("Form.Item.{name}.StandardCommand.{c}"));
                    self.reveal = true;
                    // the row that has moved is still the one a person works with
                    if r.is_ok() && !i.is_list(&f, t) && matches!(c, "copy" | "moveup" | "movedown") && (c == "copy" || self.typing()) { self.into_row(i, t, false) }
                    r
                }
                Act::Clear(k, row) => { self.typed.remove(&(k, row)); self.hands.why.remove(&(k, row)); self.marked.remove(&(k, row)); let r = i.clear(&f, k, row); if r.is_ok() { i.item_relink(&f, k, row); } r }
                Act::Show(k, row) => i.show_value(&f, k, row).and_then(|v| i.show_ref(&v)),
                Act::Range(t, r) => self.choose(i, t, r, true),
                Act::Branch(t, r) => i.click_branch(&f, t, r),
                Act::Turn(t, r) => self.choose(i, t, r, false),
                Act::Sort(t, k, down) => { form(&f).current.set(Some(k)); self.hands.sorted = Some((t, k, down)); i.command(&f, &format!("Form.Item.{}.StandardCommand.{}", self.items[t].name, if down { "SortListDesc" } else { "SortListAsc" })) }
                Act::Typing(k, t) => i.typing(&f, k, &t),
                Act::Follow(k, url) => i.follow(&f, k, &url),
                Act::Retype(k, t) => i.retype(&f, k, &t),
                Act::Command("ListSettings") => { self.aimed(i, "Form.StandardCommand.ListSettings"); Ok(()) }
                Act::Command(c) => { let r = i.command(&f, &format!("Form.StandardCommand.{c}")); if r.is_err() && self.clashed(i, c) { break } r }
                Act::Make(m) => i.make_in(&f, m),
                Act::Own(k) => i.act_in(&f, k),
                Act::Enter(k, row, v) => {
                    self.hints.remove(&(k, row));
                    self.hands.why.remove(&(k, row));
                    let r = i.enter(&f, k, row, v);
                    if r.is_ok() { for (at, was) in i.item_relink(&f, k, row) { self.typed.remove(&at); self.hints.insert(at, t!("Было «{was}», не подходит", was)); } }
                    r
                }
                Act::First(t) => i.stand(&f, t, Some(0)),
                Act::Stand(t, r) => { self.begin_range(r); i.stand(&f, t, Some(r)) }
                Act::Open(t, c) => i.choose_row(&f, t, c),
                Act::Add(t) => { let r = i.add_row(&f, t, false); self.reveal = true; if matches!(r, Ok(true)) && !i.is_list(&f, t) { self.hands.table = Some(t); self.into_row(i, t, true) } r.map(|_| ()) }
                Act::Drop(t) => i.drop_row(&f, t),
                Act::Page(p, k) => i.turn_page(&f, p, k),
                Act::Start(k, row, m) => i.start_choice(&f, k).map(|y| if !y { if let Some(m) = m { self.far = Some((k, row, Did::All(m))) } }),
                Act::Chosen(k) => i.fire(&f, k, "onactivate", vec![]).map(|_| ()),
                Act::Detail(k, r, c) => i.open_detail(&f, k, r, c),
                Act::Drawn(k, d) => i.open_drawn(&f, k, d),
            };
            if self.say(i, r).is_none() { break }
        }
        self.acts.clear();
        self.rows_moved(i, kept);
    }
    fn typing(&self) -> bool { self.hands.typing() }
    /// Accepts all that was typed; false: something does not read as its type.
    pub fn settle(&mut self, i: &Interp) -> bool { self.settled(i, false) }
    /// `rows`: only rows are touched, cells of a paste that were not taken may wait.
    fn settled(&mut self, i: &Interp, rows: bool) -> bool {
        const LISTED: usize = 10;
        let mut bad = vec![];
        let mut all: Vec<_> = self.typed.keys().filter(|k| !rows || !self.hands.why.contains_key(k)).cloned().collect();
        all.sort_by_key(|k| (k.1, k.0));
        for k in all { if let Some(x) = self.accept(i, k) { bad.push(x) } }
        if bad.len() > LISTED { let n = bad.len() - LISTED; bad.truncate(LISTED); bad.push(t!("и ещё {n}", n)) }
        if !bad.is_empty() { self.error = Some((t!("Проверьте поля").into(), bad)); return false }
        true
    }
    fn accept(&mut self, i: &Interp, k: (usize, Option<usize>)) -> Option<String> {
        let f = self.f.clone();
        self.items.get(k.0)?;
        let (x, _) = i.item_field(&f, k.0)?;
        let c = self.typed.get_mut(&k)?;
        // what did not suit when it was put is not guessed later
        if let Some(why) = self.hands.why.get(&k) { c.bad = true; return Some(format!("{}«{}»: {why}", k.1.map_or(String::new(), |r| t!("Строка {r}, ", r = r + 1)), i.title_of(&f, k.0))) }
        // a button was pressed before the field has found what is meant
        if let Edit::Lost(t) = &c.edit { if let Some(o) = i.meant(&i.item_wish(&f, k.0, k.1, &x), t) { c.edit = Edit::Pick(Some(o)) } }
        let (wrong, v) = (ui::trouble(&c.edit, &x), ui::value(&c.edit, &x));
        let v = match (wrong, v) { (None, Some(v)) => v, (t, _) => { c.bad = true; return Some(format!("{}«{}»: {}", k.1.map_or(String::new(), |r| t!("Строка {r}, ", r = r + 1)), i.title_of(&f, k.0), t.unwrap_or_default())) } };
        self.typed.remove(&k);
        self.marked.remove(&k);
        self.hints.remove(&k);
        let r = i.enter(&f, k.0, k.1, v);
        if self.say(i, r).is_some() { for (at, was) in i.item_relink(&f, k.0, k.1) { self.typed.remove(&at); self.hints.insert(at, t!("Было «{was}», не подходит", was)); } }
        None
    }

    fn shown(&self, k: usize) -> bool { let i = &self.items[k]; i.visible && !i.gone }
    fn kids(&self, k: usize) -> Vec<usize> { self.items[k].kids.iter().copied().filter(|k| self.shown(*k) && !self.items[*k].tag.ends_with("Addition") && !(matches!(self.items[*k].what, What::Group | What::Bar | What::Buttons | What::Popup) && !(self.drawn.is_some() && self.items[*k].what == What::Group) && self.kids(*k).is_empty())).collect() }

    /// `root`: the list of a section, there is nothing to go back to. True: the person wants to leave.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, root: bool, way: &mut look::Trail) -> bool {
        self.go_on(ui.ctx(), i);
        self.items = form(&self.f).items.borrow().clone();
        self.spots.clear();
        // a button that can do nothing here is not shown
        if let Some(d) = &mut self.drawn { d.clear(); self.acts.clear() } else { for x in &mut self.items { if x.what == What::Button && x.visible && !i.works(&self.f, &x.command) { x.visible = false } } }
        self.dress_all(i);
        let mut back = false;
        let bar = self.items[0].bar;
        let auto = bar.is_none_or(|b| self.items[b].autofill) && self.items[0].autofill;
        let std = if auto { i.standard(&self.f) } else { vec![] };
        let from = i.basis(&self.f).and_then(|v| if let Value::Ref(m, _) = v { Some(m) } else { None });
        let (made, more) = if auto { (from.map(|m| i.makes(m)).unwrap_or_default(), i.more(&self.f)) } else { (vec![], vec![]) };
        // a thing that is written shows where it leads to; the rest is under «Ещё»
        let thing = i.main_value(&self.f).is_ok();
        let (ways, own): (Vec<usize>, Vec<usize>) = i.actions_in(&self.f).into_iter().partition(|k| thing && i.leads(*k));
        let own = if auto { own } else { vec![] };
        let menu = !made.is_empty() || !more.is_empty() || !own.is_empty();
        let kept = i.main_value(&self.f).ok().and_then(|v| if let Value::Obj(o) = &v { if let Obj::Data(d) = &**o { (i.cfg.objects[d.meta].kind.stored() && !d.is_new.get()).then(|| (d.meta, d.id.get())) } else { None } } else { None });
        let doc = i.main_value(&self.f).ok().and_then(|v| if let Value::Obj(o) = &v { if let Obj::Data(d) = &**o { (i.posts(d.meta) && !d.is_new.get()).then(|| matches!(i.get(&v, "проведен"), Ok(Value::Bool(true)))) } else { None } } else { None });
        let map = kept.and_then(|x| crate::running::way(ui, i, x));
        if self.small { self.small_head(ui, l, i, &std, &made, &own, &more) } else { ui.horizontal(|ui| {
            if !root { back = icon_button(ui, l, icons::ARROW_LEFT, t!("Назад Esc"), false).clicked() }
            // a phone keeps its line for the name: the arrow goes the same way, and rare things wait for a wider window
            let is_phone = phone::is_phone(ui.ctx());
            let map = map.filter(|_| !is_phone);
            let kept = kept.filter(|_| !is_phone);
            if !is_phone { look::trail(ui, l, way) }
            // without place buttons are pictures
            let tight = ui.available_width() < 640.0;
            let is_footed = is_phone && !std.is_empty();
            let std: Vec<(&'static str, &'static str)> = if is_footed { std[1..].iter().copied().filter(|(command, _)| *command != "Post").collect() } else { std.clone() };
            let small = |c: &str, t: &str| c == "Write" || tight && !sign(c, t).is_empty();
            let link = if tight || std.is_empty() { None } else { i.form_link(&self.f) };
            let right = std.iter().enumerate().map(|(n, s)| if (n > 0 || is_footed) && small(s.0, s.1) { 40.0 } else { ui.painter().layout_no_wrap(s.1.into(), bold(TEXT), l.text).size().x + if n == 0 { 56.0 } else if sign(s.0, s.1).is_empty() { 36.0 } else { 58.0 } }).sum::<f32>();
            ui.allocate_ui_with_layout(vec2((ui.available_width() - right - if doc.is_some() { 40.0 } else { 0.0 } - if kept.is_some() { 40.0 } else { 0.0 } - if map.is_some() { 40.0 } else { 0.0 } - if link.is_some() { 40.0 } else { 0.0 } - if menu { 40.0 } else { 0.0 } - if self.dirty() && !root { 80.0 } else { 16.0 }).max(80.0), 32.0), Layout::left_to_right(Align::Center), |ui| {
                let size = if is_phone { 17.0 } else { 20.0 };
                let words = look::fitting(ui, i.form_title(&self.f), size, ui.available_width(), || i.form_title_short(&self.f));
                ui.add(egui::Label::new(RichText::new(words).font(bold(size))).truncate())
            });
            if let Some(p) = doc { let words = ui.available_width() > right + 230.0; look::posted(ui, l, p, words) }
            if self.dirty() && !root && ui.available_width() > right + 70.0 { caption(ui, l, t!("изменён")) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
              if menu { match noted(i, Place::Form(&self.f), others(ui, l, i, &made, &own, &more)) { Some(Other::Make(m)) => self.acts.push(Act::Make(m)), Some(Other::Own(k)) => self.acts.push(Act::Own(k)), Some(Other::Command(c)) => self.acts.push(Act::Command(c)), None => {} } }
              for (n, (c, t)) in std.iter().enumerate() {
                let r = if n == 0 && !is_footed { main_button(ui, l, if matches!(*c, "Create") { icons::PLUS } else { icons::CHECK }, t, if *c == "Create" { "Ins" } else { "Ctrl+Enter" }) } else if *c == "Write" { icon_button(ui, l, icons::SAVE, t!("Записать Ctrl+S"), false) } else if small(c, t) { icon_button(ui, l, sign(c, t), t, false) } else { plain_button(ui, l, sign(c, t), t, "") };
                if r.clicked() { self.acts.push(Act::Command(c)) }
                if n + 1 == std.len() { if let Some(t) = &link { if icon_button(ui, l, icons::SHARE_2, t!("Скопировать ссылку"), false).clicked() { self.link = Some(t.clone()) } } if let Some(x) = kept { if icon_button(ui, l, icons::LINK, t!("Где используется"), false).clicked() { self.uses = Some(x) } } if let Some(p) = map { if icon_button(ui, l, icons::WORKFLOW, t!("Карта"), false).clicked() { self.map = Some(p) } } }
              }
            });
        }); }
        if !ways.is_empty() { self.ways(ui, l, i, &ways) }
        if !self.small { ui.add_space(8.0) }
        self.progress(ui, l);
        if let Some((t, m)) = self.error.clone() {
            let c = if t == t!("Сообщения") { l.ctl } else { l.err };
            Frame::NONE.stroke(Stroke::new(1.0, c)).corner_radius(6.0).inner_margin(Margin { left: 12, right: 4, top: 4, bottom: 8 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| { ui.label(RichText::new(&t).font(bold(TEXT)).color(if c == l.err { l.err } else { l.text })); ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::X, t!("Закрыть сообщение"), false).clicked() { self.error = None }); });
                ScrollArea::vertical().id_salt("error").max_height(160.0).show(ui, |ui| ui.add(egui::Label::new(m.join("\n")).selectable(true)));
            });
            ui.add_space(8.0);
        }
        if let Some(b) = bar { if !self.kids(b).is_empty() { self.item(ui, l, i, b); ui.add_space(8.0) } }
        // on a phone the first command stands under the thumb
        if let Some((command, words)) = std.first().filter(|_| !self.small && self.drawn.is_none() && phone::is_phone(ui.ctx())) {
            let sign = if *command == "Create" { icons::PLUS } else { icons::CHECK };
            if phone::foot(ui, "managed", |ui| phone::wide_button(ui, l, sign, words)).clicked() { self.acts.push(Act::Command(command)) }
        }
        let area = ScrollArea::vertical().id_salt(("form", &form(&self.f).id));
        if self.small { area.auto_shrink([false, true]).max_height(self.room) } else { area.auto_shrink([false, self.drawn.is_some()]).vscroll(self.drawn.is_none()) }.show(ui, |ui| {
            let bottom = if self.drawn.is_some() { 0.0 } else if self.small { ui.cursor().top() + self.room } else { ui.clip_rect().bottom() };
            self.group(ui, l, i, 0, bottom);
            ui.add_space(8.0);
        });
        self.reveal = false;
        back && !self.pasting()
    }
    /// The heading of a form among others: its name, everything it can do is in the menu.
    #[allow(clippy::too_many_arguments)]
    fn small_head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, std: &[(&'static str, &'static str)], made: &[usize], own: &[usize], more: &[(&'static str, &'static str)]) {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 80.0).max(60.0);
            ui.allocate_ui(vec2(w, 32.0), |ui| {
                let words = look::fitting(ui, i.form_title(&self.f), TEXT, w, || i.form_title_short(&self.f));
                ui.add(egui::Label::new(RichText::new(words).font(bold(TEXT))).truncate())
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, l, icons::EXTERNAL_LINK, t!("Открыть отдельно"), false).clicked() { self.apart = true }
                let all: Vec<(&'static str, &'static str)> = std.iter().chain(more).copied().collect();
                if !(all.is_empty() && made.is_empty() && own.is_empty()) { match noted(i, Place::Form(&self.f), others(ui, l, i, made, own, &all)) { Some(Other::Make(m)) => self.acts.push(Act::Make(m)), Some(Other::Own(k)) => self.acts.push(Act::Own(k)), Some(Other::Command(c)) => self.acts.push(Act::Command(c)), None => {} } }
            });
        });
    }
    /// Has a caption above it.
    fn tall(&self, i: &Interp, k: usize) -> bool { let x = &self.items[k]; matches!(x.what, What::Input | What::Label | What::Radio) && x.title_at != TitleAt::None && !i.title_of(&self.f, k).is_empty() }
    fn element(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let (at, wide) = (ui.cursor().min, ui.available_width());
        self.with_told(ui, l, k, |m, ui| m.element_itself(ui, l, i, k, bottom));
        self.saw(k, at, wide, ui);
    }
    /// Remembers where an element was drawn.
    fn saw(&mut self, k: usize, at: egui::Pos2, wide: f32, ui: &Ui) { if let Some(d) = &mut self.drawn { d.push((k, Rect::from_min_max(at, pos2(at.x + wide, (ui.cursor().top() - ui.spacing().item_spacing.y).max(at.y + 4.0))))) } }
    fn element_itself(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        self.spots.push(crate::work::drops::Spot { at: ui.cursor().min, wide: ui.available_width(), high: f32::INFINITY, item: k, row: None });
        let x = &self.items[k];
        match x.what {
            What::Group if self.is_card(k) => self.card(ui, l, i, k),
            What::Group | What::Page | What::Columns => match self.group_back(l, k) {
                Some(c) => { Frame::NONE.fill(c).corner_radius(6.0).inner_margin(10).show(ui, |ui| { ui.set_width(ui.available_width()); if self.group_head(ui, l, i, k) { self.group(ui, l, i, k, 0.0) } }); }
                None => if self.group_head(ui, l, i, k) { self.group(ui, l, i, k, bottom) },
            },
            What::Pages => {
                let kids = self.kids(k);
                let Some(on) = x.row.filter(|r| kids.contains(r)).or(kids.first().copied()) else { return };
                if x.show_title && kids.len() > 1 || self.items[on].show_title && kids.len() > 1 && x.show_title {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for p in &kids {
                            let t = i.title_of(&self.f, *p);
                            let g = ui.painter().layout_no_wrap(if t.is_empty() { ui::label(&self.items[*p].name) } else { t }, bold(TEXT), if *p == on { l.text } else { l.muted });
                            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 32.0), Sense::click());
                            if resp.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                            if *p == on { ui.painter().hline(r.x_range().shrink(10.0), r.bottom() - 1.0, Stroke::new(2.0, l.acc)); }
                            ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, l.text);
                            if let Some(d) = &mut self.drawn { d.push((*p, r)) }
                            if resp.clicked() && *p != on { self.acts.push(Act::Page(k, *p)) }
                        }
                    });
                    ui.add_space(8.0);
                }
                self.group(ui, l, i, on, bottom)
            }
            What::Table => self.table(ui, l, i, k, bottom),
            What::Other if matches!(self.items[k].tag.as_str(), "PDFDocumentField" | "ПолеPDFДокумента") => self.pdf(ui, l, i, k, bottom),
            What::Other if self.sheet(i, k).is_some() => self.paper(ui, l, i, k, bottom),
            What::Other if i.chart_in(&self.f, k).is_some() => self.chart(ui, l, i, k, bottom),
            What::Other if self.writes(i, k) => { self.written(ui, l, i, k, bottom); }
            What::Other if self.rich(i, k).is_some() => self.formatted(ui, l, i, k, bottom),
            _ => self.item(ui, l, i, k),
        }
    }
    fn item(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        let x = self.items[k].clone();
        match x.what {
            What::Bar | What::Buttons => self.bar(ui, l, i, k),
            What::Popup => self.popup(ui, l, i, k),
            What::Button => {
                let t = i.title_of(&self.f, k);
                if let Some(made) = Self::makes(i, &self.f, &x.command) {
                    let r = ui.add_enabled_ui(x.enabled && !made.is_empty(), |ui| plain_button(ui, l, icons::FILES, &t, "")).inner;
                    if let Some(m) = egui::Popup::menu(&r).show(|ui| makes_lines(ui, l, i, &made)).and_then(|r| r.inner) { self.acts.push(Act::Make(m)) }
                    return
                }
                let tip = format!("{} {}", self.tip(k), self.key_of(k)).trim().to_string();
                let r = ui.add_enabled_ui(x.enabled, |ui| if self.is_large(k) { self.large_button(ui, l, i, k, &t, &tip) } else if let Some(r) = self.picture_button(ui, l, i, k, &t, &tip) { r } else if x.main { main_button(ui, l, if self.button_sign(k, &t) == icons::PLUS { icons::PLUS } else { icons::CHECK }, &t, &tip) } else if x.link { ui.add(egui::Label::new(self.styled_text(l, k, &t, l.acc)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand) } else { plain_button(ui, l, self.button_sign(k, &t), &t, &tip) }).inner;
                if r.clicked() { self.acts.push(Act::Press(k)) }
            }
            What::Picture if self.picture(ui, l, i, k) => {}
            // a picture that is not chosen is an empty place
            What::Picture if !x.link => {}
            What::Text | What::Picture => {
                let t = if x.title.is_empty() && x.link { ui::label(&x.name) } else { x.title.clone() };
                if t.is_empty() { return }
                if registr::links::parts(&t).iter().any(|p| p.1.is_some()) { return self.links(ui, l, k, &t, l.text, TEXT) }
                let t = registr::links::parts(&t).into_iter().map(|p| p.0).collect::<String>();
                let r = ui.add(egui::Label::new(self.styled_text(l, k, &t, if x.link { l.acc } else { l.text })).wrap().sense(if x.link { Sense::click() } else { Sense::hover() }));
                let tip = self.tip(k);
                let r = if tip.is_empty() || tip == t { r } else { r.on_hover_text(tip) };
                let r = if x.link { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r };
                if r.clicked() { self.acts.push(Act::Press(k)) }
            }
            What::Other if i.is_calendar(&self.f, k) => self.calendar(ui, l, i, k),
            What::Other if i.is_map(&self.f, k) => {
                let title = i.title_of(&self.f, k);
                if x.title_at != TitleAt::None { caption(ui, l, &title); ui.add_space(4.0); }
                let size = vec2(if x.width > 0.0 && x.stretch != Some(true) { (x.width * 9.0).max(240.0) } else { 4000.0 }.min(ui.available_width()), if x.height > 0.0 { (x.height * 18.0).max(180.0) } else { 440.0 });
                let mut m = self.maps.remove(&k).unwrap_or_default();
                for d in m.show(ui, l, Id::unique((&form(&self.f).id, "map", k)), &title, size, &i.map_shown(&self.f, k), i.map_seen(&self.f, k)) {
                    match d { crate::map::Did::Press(a, many) => if x.enabled { self.acts.push(Act::Area(k, a, many)) }, crate::map::Did::Moved(at) => { let _ = i.keep_map(&self.f, k, at); } }
                }
                self.maps.insert(k, m);
            }
            What::Other if i.is_scheme(&self.f, k) => {
                let title = i.title_of(&self.f, k);
                if x.title_at != TitleAt::None { caption(ui, l, &title); ui.add_space(4.0); }
                let size = vec2(if x.width > 0.0 && x.stretch != Some(true) { (x.width * 9.0).max(240.0) } else { 4000.0 }.min(ui.available_width()), if x.height > 0.0 { (x.height * 18.0).max(180.0) } else { 440.0 });
                let (space, _) = ui.allocate_exact_size(size, Sense::hover());
                let shown = i.scheme_shown(&self.f, k);
                if let Some((r, p)) = shown.as_ref().and_then(|p| Some((i.route(p.process?)?.0, p))) {
                    let mut c = self.routes.remove(&k).unwrap_or_default();
                    let hints = |n: usize| r.points[n].hint.clone();
                    let did = ui.scope_builder(egui::UiBuilder::new().max_rect(space), |ui| c.show(ui, l, Id::unique((&form(&self.f).id, "route", k)), r, &crate::flow::Marks { on: i.scheme_block(&self.f, k), line: None, bad: &[], stand: p.stand.as_ref(), sub: &hints, edit: false })).inner;
                    let twice = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
                    if x.enabled { for d in did { match d { crate::flow::Did::Point(b) => self.acts.push(Act::Block(k, Some(b), twice)), crate::flow::Did::Free => self.acts.push(Act::Block(k, None, false)), _ => {} } } }
                    self.routes.insert(k, c);
                }
                ui.painter().rect_stroke(space, 6.0, Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
            }
            What::Other if self.is_picture(k) => {
                let (r, resp) = ui.allocate_exact_size(vec2(if x.width > 0.0 { x.width * 9.0 } else { 120.0 }.min(ui.available_width()), if x.height > 0.0 { x.height * 18.0 } else { 90.0 }), if x.link { Sense::click() } else { Sense::hover() });
                self.value_picture(ui, l, i, k, None, r);
                if resp.clicked() { self.acts.push(Act::Press(k)) }
            }
            What::Other if self.is_meter(k) => {
                if x.title_at != TitleAt::None { let title = i.title_of(&self.f, k); ui.label(self.styled_title(l, i, k, &title, l.muted)); }
                let (place, _) = ui.allocate_exact_size(vec2(ui.available_width().min(FIELD), 32.0), Sense::hover());
                self.meter(ui, l, i, k, None, place);
            }
            What::Other => {
                let t = match x.tag.as_str() { "SpreadSheetDocumentField" | "ПолеТабличногоДокумента" => t!("Табличный документ"), "HTMLDocumentField" | "ПолеHTMLДокумента" => t!("HTML-документ"), "ChartField" => t!("Диаграмма"), "PictureField" | "ПолеКартинки" => t!("Картинка"), "TextDocumentField" | "ПолеТекстовогоДокумента" => t!("Текстовый документ"), t => t };
                Frame::NONE.stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(12).show(ui, |ui| { ui.set_width(ui.available_width()); caption(ui, l, &t!("{t}: эта версия ещё не показывает такие поля", t)) });
            }
            _ => {
                let title = if x.title_at == TitleAt::None { String::new() } else { i.title_of(&self.f, k) };
                if x.what == What::Check {
                    let (tip, all) = (self.tip(k), ui.available_width());
                    let text = self.styled_title(l, i, k, &title, l.text).size(TEXT);
                    // a switch stands at the right edge when its words are at the left
                    if self.is_switch(k) && x.title_at == TitleAt::Left {
                        place::row(ui, &[(all - place::SWITCH - 8.0).max(20.0), place::SWITCH], 8.0, |ui, n| if n == 1 { self.edit(ui, l, i, k, None) } else { ui.add_space(7.0); let words = ui.add(egui::Label::new(text.clone()).wrap()); if !tip.is_empty() { words.on_hover_text(&tip); } });
                        return
                    }
                    let mark = if self.is_switch(k) { place::SWITCH + 4.0 } else { 22.0 };
                    place::row(ui, &[mark, (all - mark - 4.0).max(20.0)], 4.0, |ui, n| if n == 0 { self.edit(ui, l, i, k, None) } else { ui.add_space(7.0); let r = ui.add(egui::Label::new(text.clone()).wrap()); if !tip.is_empty() { r.on_hover_text(&tip); } });
                    return
                }
                // only this field is narrow, what stands under it is not
                ui.vertical(|ui| {
                    if x.stretch != Some(true) && !x.multiline && ui.available_width() > FIELD { ui.set_max_width(FIELD) }
                    let is_right = x.what == What::Label && matches!(registr::shown::word(&x, "горизонтальноеположение"), "Право" | "Right");
                    if x.title_at == TitleAt::Left && (self.large(k) || is_right) && !title.is_empty() {
                        // a large figure at the right of its name, as on a receipt
                        let named = self.styled_title(l, i, k, &title, l.text);
                        ui.horizontal(|ui| { ui.label(named); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.edit(ui, l, i, k, None)) });
                        return
                    }
                    if !title.is_empty() { let need = i.path_field(&self.f, &x.path).is_some_and(|f| f.0.required); let r = ui.label(self.styled_title(l, i, k, &format!("{title}{}", if need { " *" } else { "" }), l.muted)); let tip = self.tip(k); if !tip.is_empty() { r.on_hover_text(tip); } ui.add_space(2.0) }
                    self.edit(ui, l, i, k, None)
                });
            }
        }
    }
    /// The button is «Создать на основании»: what may be made.
    fn makes(i: &Interp, f: &Rc<Obj>, command: &str) -> Option<Vec<usize>> {
        let c = command.to_lowercase();
        if !matches!(c.strip_prefix("form.standardcommand.")?, "createbasedon" | "generate") { return None }
        Some(match i.basis(f) { Some(Value::Ref(m, _)) => i.makes(m), _ => vec![] })
    }
    /// The control of a field; `row`: in a table.
    fn edit(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, row: Option<usize>) {
        let x = self.items[k].clone();
        if self.is_picture(k) { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), if x.link { Sense::click() } else { Sense::hover() }); self.value_picture(ui, l, i, k, row, r); if resp.clicked() { self.acts.push(Act::Press(k)) } return }
        if self.is_meter(k) { let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover()); return self.meter(ui, l, i, k, row, place) }
        let Some((mut f, _)) = i.item_field(&self.f, k) else { ui.add_sized([ui.available_width(), 32.0], egui::Label::new(RichText::new("—").color(l.muted))).on_hover_text(t!("Нет таких данных в этой версии")); return };
        f.title = i.title_of(&self.f, k);
        let is = |g: fn(&registr::choice::Rule) -> Option<bool>| f.rule.as_ref().and_then(|r| g(r));
        let (lines, secret) = (is(|r| r.multi).unwrap_or(x.multiline) && row.is_none(), is(|r| r.secret).unwrap_or(x.password));
        let d = self.dress(i, k, row);
        if row.is_some() && d.visible == Some(false) { return }
        // nothing can be typed in the cell and nothing chosen: it is only a text
        let still = row.is_some() && x.what == What::Input && x.look.iter().any(|v| v.0 == "редактированиетекста" && matches!(v.1, Value::Bool(false))) && x.event("startchoice").is_none() && f.ty.refs.is_empty() && x.choices.is_empty();
        let can = !still && i.editable(&self.f, k) && d.enabled != Some(false) && d.read_only != Some(true);
        if x.what == What::Radio && !can && row.is_none() {
            let v = i.show_value(&self.f, k, row).unwrap_or(Value::Undefined);
            ui.add_enabled_ui(false, |ui| ui.horizontal_wrapped(|ui| for c in i.choice_list(&self.f, k) { let _ = ui.radio(c.0.eq(&v), &c.1); }));
            return
        }
        if x.what == What::Label || !can && x.what != What::Check {
            let t = d.text.clone().unwrap_or_else(|| i.show_text(&self.f, k, row));
            if lines && x.what == What::Input && !x.link && d.text.is_none() {
                // a long text that is only read shows all its lines
                let g = ui.painter().layout(t.clone(), sans(TEXT), place::ink(l, d.fore, l.text), ui.available_width() - 20.0);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 14.0).clamp(32.0, 420.0)), Sense::CLICK);
                self.context(ui, l, i, &resp, k, row);
                ui.painter().rect_filled(r, 6.0, l.hover);
                ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).galley(r.min + vec2(10.0, 7.0), g, l.text);
                return
            }
            if row.is_none() && (self.large(k) || self.is_card(x.parent)) { return self.number(ui, l, k, &t, x.link) }
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), if x.link { Sense::click() } else if row.is_none() { Sense::CLICK } else { Sense::hover() });
            if row.is_none() || x.link { self.context(ui, l, i, &resp, k, row) }
            if x.what == What::Input && row.is_none() { ui.painter().rect_filled(r, 6.0, l.hover); }
            let c = if x.link { l.acc } else { l.text };
            if let Some(b) = Managed::back(l, &d) { ui.painter().rect_filled(r, 0.0, b); }
            let sign = if x.what == What::Input && row.is_none() && r.width() >= fields::NARROW { signs::of(i, &f.name, &f.title, &f.ty) } else { "" };
            fields::leading(ui, l, r, 32.0, sign, false);
            let pad = if x.what == What::Label && row.is_none() { 0.0 } else if sign.is_empty() { 10.0 } else { fields::LEFT as f32 };
            let r = if pad > 10.0 { Rect::from_min_max(pos2(r.left() + pad - 10.0, r.top()), r.max) } else { r };
            let pad = pad.min(10.0);
            let is_right = row.is_some() && f.ty.num.is_some() || matches!(registr::shown::word(&x, "горизонтальноеположение"), "Право" | "Right");
            if d != Default::default() { Managed::cell_text(ui, l, if pad > 0.0 { r } else { r.expand2(vec2(10.0, 0.0)) }, &t, &d, is_right, c) } else if is_right { let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), c); ui.painter().galley(pos2(r.right() - pad - g.size().x, r.center().y - g.size().y / 2.0), g, c); } else { text(ui, pos2(r.left() + pad, r.center().y), &t, sans(TEXT), c, r.width() - pad); }
            // a hint that says what is seen already only covers the next field
            let cut = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), c).size().x > r.width() - pad;
            if (if cut { resp.on_hover_text(t) } else { resp }).clicked() && x.link { self.acts.push(Act::Press(k)) }
            return
        }
        let sign = if row.is_none() { signs::of(i, &f.name, &f.title, &f.ty) } else { "" };
        let v = i.show_value(&self.f, k, row).unwrap_or(Value::Undefined);
        // a mark nobody may change is seen and not pressed
        if let (What::Check, false, Value::Bool(b)) = (x.what, can, &v) {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            if self.is_switch(k) { place::switch(ui, l, pos2(if row.is_some() { r.center().x } else { r.left() + place::SWITCH / 2.0 }, r.center().y), *b, false); return }
            place::mark(ui, l, if row.is_some() { r.center().x } else { r.left() + 8.0 }, r.center().y, *b);
            return
        }
        if let (true, Value::Bool(is_on)) = (self.is_switch(k), &v) {
            let (place, _) = ui.allocate_exact_size(vec2(ui.available_width().max(place::SWITCH), 32.0), Sense::hover());
            let middle = pos2(if row.is_some() { place.center().x } else { place.left() + place::SWITCH / 2.0 }, place.center().y);
            return self.switch(ui, l, i, k, row, middle, *is_on)
        }
        let list = i.choice_list(&self.f, k);
        if !list.is_empty() {
            let at = list.iter().position(|c| c.0.eq(&v));
            if x.what == What::Radio { ui.horizontal_wrapped(|ui| for (n, c) in list.iter().enumerate() { if ui.radio(at == Some(n), &c.1).clicked() && at != Some(n) { self.acts.push(Act::Enter(k, row, c.0.clone())) } }); return }
            let shown = at.map_or_else(|| ui::show(i, &v), |n| list[n].1.clone());
            egui::ComboBox::from_id_salt((&form(&self.f).id, k, row)).width(ui.available_width()).truncate().selected_text(shown).show_ui(ui, |ui| for (n, c) in list.iter().enumerate() { if ui.selectable_label(at == Some(n), &c.1).clicked() { self.acts.push(Act::Enter(k, row, c.0.clone())) } });
            return
        }
        let key = (k, row);
        let mut c = self.typed.get(&key).cloned().unwrap_or_else(|| ui::cell(i, &v, &f));
        let was = c.bad;
        c.bad |= self.marked.contains_key(&key);
        let id = Id::unique((&form(&self.f).id, k, row));
        let picks = x.event("startchoice").is_some();
        let did = ui.horizontal(|ui| {
            let w = ui.available_width() - if picks { 40.0 } else { 0.0 };
            let y = ui.allocate_ui(vec2(w, 32.0), |ui| ui.vertical(|ui| {
                ui.set_width(w);
                if let (true, Edit::Text(s)) = (lines || secret, &mut c.edit) {
                    let e = if secret { egui::TextEdit::singleline(s).password(true) } else { egui::TextEdit::multiline(s).desired_rows(x.height.clamp(3.0, 12.0) as usize) };
                    let sign = if w < fields::NARROW { "" } else { sign };
                    let r = ui.add(e.id(id).desired_width(f32::INFINITY).margin(Margin { left: if sign.is_empty() { 10 } else { fields::LEFT }, right: 10, top: 7, bottom: 7 }));
                    crate::keyboard::show_field(ui, &r);
                    fields::leading(ui, l, r.rect, 32.0, sign, r.has_focus());
                    if r.changed() { Did::Changed } else { Did::No }
                } else {
                    let o = &self.f;
                    let hint = x.look.iter().rev().find(|look| look.0 == "подсказкаввода").map(|look| i.text(&look.1).unwrap_or_default()).filter(|_| row.is_none()).unwrap_or_default();
                    let looks = if f.ty.date && !x.format.is_empty() { i.show_text(o, k, row) } else { String::new() };
                    let around = Around { hint: &hint, note: self.hands.why.get(&key).or_else(|| self.marked.get(&key)).or_else(|| self.hints.get(&key)).map(String::as_str), wish: &|| i.item_wish(o, k, row, &f), first: &|w| i.item_first(o, w), far: true, stand: if row.is_some() { fields::Stand::Cell } else { fields::Stand::Form }, icon: sign, looks: &looks };
                    fields::editor(ui, l, i, id, &f, &mut c, &around)
                }
            }).inner);
            if let (Some(t), true) = (self.marked.get(&key), lines || secret) {
                ui.painter().rect_stroke(y.response.rect, 6.0, Stroke::new(2.0, l.err), egui::StrokeKind::Inside);
                ui.interact(y.response.rect, id.with("marked"), Sense::hover()).on_hover_text(t);
            }
            let y = y.inner;
            if picks && icon_button(ui, l, icons::ELLIPSIS, t!("Выбрать"), false).clicked() { self.acts.push(Act::Start(k, row, f.ty.refs.first().copied().filter(|_| f.ty.refs.len() == 1))) }
            y
        }).inner;
        if did != Did::Changed && self.marked.contains_key(&key) { c.bad = was }
        let here = ui.memory(|m| m.has_focus(id));
        if here { self.is_here(i, k, row); self.caret(ui.ctx(), i, k, id) }
        if let Some(r) = ui.ctx().read_response(id) { self.context(ui, l, i, &r, k, row) }
        if did == Did::Changed { self.hands.why.remove(&key); if x.event("edittextchange").is_some() { if let Edit::Text(t) | Edit::Lost(t) = &c.edit { self.acts.push(Act::Typing(k, t.clone())) } } }
        match did {
            Did::Changed if matches!(c.edit, Edit::Text(_) | Edit::Lost(_)) => { self.typed.insert(key, c); }
            Did::Changed => { self.typed.remove(&key); if let Some(v) = ui::value(&c.edit, &f) { self.acts.push(Act::Enter(k, row, v)) } }
            Did::No => if self.typed.contains_key(&key) { self.typed.insert(key, c); }
            // the form of the configuration for choosing knows better what to show
            Did::All(m) if picks || i.own_choice(m) => { if !self.hands.why.contains_key(&key) { self.typed.remove(&key); } self.acts.push(Act::Start(k, row, Some(m))) }
            far => { if !self.hands.why.contains_key(&key) { self.typed.remove(&key); } self.far = Some((k, row, far)) }
        }
        if self.typed.get(&key).is_some_and(|c| !c.bad) && !here && self.acts.is_empty() { self.accept(i, key); }
    }
    /// The value chosen on another page.
    pub fn put(&mut self, i: &Interp, k: usize, row: Option<usize>, v: Value) {
        // it was only looked at
        if i.show_value(&self.f, k, row).is_ok_and(|x| x.eq(&v)) { return }
        self.typed.remove(&(k, row));
        self.acts.push(Act::Enter(k, row, v));
        self.run(i)
    }
    pub fn place(&self, k: usize, row: Option<usize>) -> Id { Id::unique((&form(&self.f).id, k, row)) }
    fn sheet(&self, i: &Interp, k: usize) -> Option<Rc<Obj>> { match i.path_value(&self.f, &self.items[k].path) { Ok(Value::Obj(o)) if matches!(&*o, Obj::Sheet(_)) => Some(o), _ => None } }
    fn rich(&self, i: &Interp, k: usize) -> Option<registr::value::Value> { i.path_value(&self.f, &self.items[k].path).ok().filter(|v| registr::rich::is(v)) }
    fn formatted(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let Some(v) = self.rich(i, k) else { return };
        if self.items[k].title_at != TitleAt::None { caption(ui, l, &i.title_of(&self.f, k)); ui.add_space(2.0) }
        let max = (bottom - ui.cursor().top() - 30.0).max(160.0);
        match crate::rich::draw(ui, l, Id::unique((&form(&self.f).id, k, "rich")), &v, self.items[k].enabled && !self.items[k].read_only, max) { crate::rich::Did::No => {} crate::rich::Did::Link(u) => self.acts.push(Act::Follow(k, u)), crate::rich::Did::Text(t) => self.acts.push(Act::Retype(k, t)) }
    }
    /// A field with `ДокументPDF`; it is empty until the module has read a file.
    fn pdf(&mut self, ui: &mut Ui, look: &Look, i: &Interp, item: usize, bottom: f32) {
        use crate::paper_view::{Asked, PaperView};
        let (width, height, stretch, path) = { let field = &self.items[item]; (field.width, field.height, field.stretch, field.path.clone()) };
        let title = i.title_of(&self.f, item);
        if self.items[item].title_at != TitleAt::None { caption(ui, look, &title); ui.add_space(4.0); }
        let wide = if width > 0.0 && stretch != Some(true) { (width * 9.0).max(320.0) } else { f32::MAX }.min(ui.available_width());
        let high = if height > 0.0 { (height * 18.0).max(200.0) } else { (bottom - ui.cursor().top()).max(320.0) };
        let paper = match i.path_value(&self.f, &path) { Ok(Value::Obj(value)) => registr::pdf_doc::paper_of(&value), _ => None };
        let Some(paper) = paper else {
            self.papers.remove(&item);
            let (place, _) = ui.allocate_exact_size(vec2(wide, high.min(120.0)), Sense::hover());
            ui.painter().rect_stroke(place, 8.0, Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
            ui.painter().text(place.center(), egui::Align2::CENTER_CENTER, t!("Документа нет"), crate::look::sans(TEXT), look.muted);
            return
        };
        // the module may have read another file
        if self.papers.get(&item).and_then(PaperView::paper).is_none_or(|shown| !std::sync::Arc::ptr_eq(shown, &paper)) { self.papers.insert(item, PaperView::of(paper.clone(), &title, "")); }
        let Some(view) = self.papers.get_mut(&item) else { return };
        if view.field(ui, look, Id::unique((&form(&self.f).id, "pdf", item)), vec2(wide, high)) == Asked::Wide {
            i.asks.borrow_mut().push(registr::form::Ask::Paper { paper, title, file: String::new(), print: false });
        }
    }
    fn paper(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let Some(o) = self.sheet(i, k) else { return };
        let mut done = sheets::Done::default();
        let title = if self.items[k].title_at == TitleAt::None { String::new() } else { i.title_of(&self.f, k) };
        ui.horizontal(|ui| {
            caption(ui, l, &title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| sheets::buttons(ui, l, &|| Some(o.clone()), &i.form_title(&self.f), false, &mut done));
        });
        ui.add_space(4.0);
        sheets::view(ui, l, &o, Id::unique((&form(&self.f).id, k)), bottom, false, &mut done);
        if done.print { i.asks.borrow_mut().push(registr::form::Ask::Sheet { sheet: o.clone(), title: i.form_title(&self.f), print: true }) }
        if done.chosen { self.acts.push(Act::Chosen(k)) }
        if let Some((r, c)) = done.open { self.acts.push(Act::Detail(k, r, c)) }
        if let Some(d) = done.part { self.acts.push(Act::Drawn(k, d)) }
        if let Some(t) = done.said { self.error = Some((t!("Сообщения").into(), vec![t])) }
    }
    fn columns(&self, k: usize) -> Vec<usize> { self.kids(k).into_iter().flat_map(|c| if matches!(self.items[c].what, What::Columns | What::Group) { self.columns(c) } else { vec![c] }).collect() }
    fn table(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let x = self.items[k].clone();
        let list = i.is_list(&self.f, k);
        if list && self.find.trim() != self.sought.0 && (!self.sought.0.is_empty() || i.list_cut(&self.f, k)) {
            let f = self.find.trim();
            if self.sought.1.as_ref().is_none_or(|x| x.0 != f) { self.sought.1 = Some((f.into(), Instant::now())) }
            if self.sought.1.as_ref().is_some_and(|x| x.1.elapsed() >= PAUSE) { i.find_in(&self.f, k, f); self.sought = (f.into(), None) } else { ui.ctx().request_repaint_after(PAUSE) }
        }
        let n = match i.count_rows(&self.f, k) { Ok(n) => n, Err(e) => { ui.label(RichText::new(t!("Список не прочитан: {e}", e)).color(l.err)); return } };
        let can = !list && self.drawn.is_none() && i.editable(&self.f, k);
        if !matches!(x.title_at, TitleAt::None | TitleAt::Auto) && !x.title.is_empty() { ui.label(RichText::new(&x.title).font(bold(TEXT))); ui.add_space(4.0) }
        if let Some(b) = x.bar { if !self.kids(b).is_empty() { self.item(ui, l, i, b); ui.add_space(6.0) } }
        if list && (n > 10 && !self.small || self.hands.seek || !self.find.is_empty() || !self.sought.0.is_empty()) { let t = format!("find{k}"); ui.horizontal(|ui| { ui.set_max_width(320.0); look::field(ui, l, &t, t!("Найти в списке"), &mut self.find) }); ui.add_space(6.0) }
        if let Some(tiling) = self.tiling(i, k) { return self.tiles(ui, l, i, k, tiling, n, bottom) }
        let cols = self.columns(k);
        if cols.is_empty() { if self.drawn.is_some() { self.nothing(ui, l) } return }
        if list { self.filters(ui, l, i, k, &cols) }
        let mut folds = if list { self.folded(ui, l, i, k) } else { Default::default() };
        let (paints, mut turned) = (if list { i.list_bar(&self.f, k).paints } else { vec![] }, None);
        let made = if list { self.made_column(i, k) } else { None };
        let total = if list && n > 0 { self.total_high(i, k) } else { 0.0 };
        let f: Vec<Option<Field>> = cols.iter().map(|c| i.path_field(&self.f, &self.items[*c].path).map(|f| f.0)).collect();
        // short things get a narrow column
        let part: Vec<f32> = f.iter().zip(&cols).map(|(f, c)| match f { _ if self.is_picture(*c) && self.items[*c].width == 0.0 => 0.35, _ if self.items[*c].width > 0.0 => (self.items[*c].width / 14.0).clamp(0.4, 4.0), Some(f) if f.low == "номерстроки" => 0.35, Some(f) if f.ty.boolean && f.ty.count() == 1 => if self.items[*c].title_at == TitleAt::None { 0.2 } else { 0.5 }, Some(f) if f.ty.num.is_some() || f.ty.date => 1.0, _ => 1.6 }).chain(made.iter().map(|_| 1.0)).collect();
        let banned = |c: &str| x.bans.iter().any(|b| b == c);
        let (adds, dels) = (can && x.autofill && !banned("add"), can && !banned("delete"));
        let del = if dels { 32.0 } else { 0.0 };
        // a figure that is typed in must be seen whole: a cut one looks like another figure
        let figure = |c: usize| (0..n.min(MEASURED)).map(|row| ui.painter().layout_no_wrap(i.show_text(&self.f, c, Some(row)), sans(TEXT), l.text).size().x + 32.0).fold(0.0, f32::max);
        let need: Vec<f32> = f.iter().zip(&cols).map(|(f, c)| if can && f.as_ref().is_some_and(|f| f.ty.num.is_some()) { figure(*c) } else { 0.0 }).chain(made.iter().map(|_| 0.0)).collect();
        let full = ui.available_width().max(part.iter().zip(&need).map(|(_, need)| need.max(70.0)).sum::<f32>() + del);
        let mut edge = vec![0.0];
        for wide in shares(&part, &need, full - del) { edge.push(edge.last().unwrap_or(&0.0) + wide) }
        let twigs = i.twigs(&self.f, k);
        let cards = (phone::is_phone(ui.ctx()) && self.drawn.is_none() && twigs.is_none() && cols.len() > 1).then(|| {
            let names: Vec<(&str, bool)> = f.iter().zip(&cols).map(|(f, c)| f.as_ref().map_or((self.items[*c].name.as_str(), false), |f| (f.low.as_str(), f.ty.num.is_some()))).collect();
            phone::order(&names)
        });
        let full = if cards.is_some() { ui.available_width() } else { full };
        let mut draw = |ui: &mut Ui| {
            ui.set_width(full);
            let head = cards.is_none() && !x.look.iter().any(|x| x.0 == "шапка" && matches!(x.1, Value::Bool(false)));
            let r = if head { ui.allocate_exact_size(vec2(full, ROW), Sense::hover()).0 } else { Rect::from_min_size(ui.cursor().min, vec2(full, 0.0)) };
            if head { for (c, w) in cols.iter().enumerate().map(|(n, c)| (n, *c)).zip(edge.windows(2)) {
                let t = if self.items[c.1].title_at == TitleAt::None { String::new() } else if f[c.0].as_ref().is_some_and(|f| f.low == "номерстроки") { "№".into() } else { i.title_of(&self.f, c.1) };
                let zone = Rect::from_x_y_ranges(r.left() + w[0]..=r.left() + w[1], r.y_range());
                if let Some(d) = &mut self.drawn { d.push((c.1, zone)) }
                let tip = self.tip(c.1);
                if !tip.is_empty() { ui.interact(zone, Id::unique((&form(&self.f).id, c.1, "head")), Sense::hover()).on_hover_text(tip); }
                if self.head_picture(ui, l, i, c.1, zone) { continue }
                let right = f[c.0].as_ref().is_some_and(|f| f.ty.num.is_some());
                let wide = w[1] - w[0] - 18.0;
                if list {
                    let now = self.hands.sorted.filter(|s| (s.0, s.1) == (k, c.1));
                    let e = ui.interact(Rect::from_x_y_ranges(r.left() + w[0]..=r.left() + w[1], r.y_range()), Id::unique((&form(&self.f).id, c.1, "sort")), Sense::CLICK);
                    if e.hovered() { ui.painter().rect_filled(e.rect, 4.0, l.hover); }
                    if e.clicked() { self.sort_by(i, k, &cols, c.0, now.is_some_and(|s| !s.2)) }
                    self.heading_menu(i, l, k, &cols, c.0, &e);
                    if let Some(s) = now { let g = ui.painter().layout_no_wrap(t.clone(), sans(SMALL), l.muted).size().x.min(wide - 36.0); look::icon(ui, pos2(if right { w[1] - 36.0 - g } else { w[0] + 38.0 + g } + r.left(), r.center().y), if s.2 { icons::ARROW_DOWN } else { icons::ARROW_UP }, 13.0, l.acc) }
                }
                let g = ui.painter().layout_no_wrap(t.clone(), sans(SMALL), l.muted).size().x;
                // the icon stands where it takes nothing from the words
                let sign = match &f[c.0] { Some(f) if !t.is_empty() && t != "№" && g + 38.0 < wide => { icon(ui, pos2(r.left() + if right { w[1] - 22.0 - g } else { w[0] + 17.0 }, r.center().y), signs::of(i, &f.name, &t, &f.ty), 14.0, l.muted); 20.0 } _ => 0.0 };
                text(ui, pos2(r.left() + if right && g < wide { w[1] - 10.0 - g } else { w[0] + 10.0 + sign }, r.center().y), &t, sans(SMALL), l.muted, wide);
            } }
            if let (Some(t), true) = (&made, head) {
                let zone = Rect::from_x_y_ranges(r.left() + edge[cols.len()]..=r.left() + edge[cols.len() + 1], r.y_range());
                let e = ui.interact(zone, Id::unique((&form(&self.f).id, k, "calc head")), Sense::CLICK);
                if e.hovered() { ui.painter().rect_filled(zone, 4.0, l.hover); }
                let by = i.list_bar(&self.f, k).by_calc;
                if e.clicked() { self.sort_by(i, k, &cols, cols.len(), by.is_some_and(|d| !d)) }
                self.heading_menu(i, l, k, &cols, cols.len(), &e);
                let room = zone.width() - 40.0;
                let g = ui.painter().layout_no_wrap(t.clone(), sans(SMALL), l.muted).size().x.min(room);
                icon(ui, pos2(zone.right() - 22.0 - g, r.center().y), icons::CALCULATOR, 14.0, l.muted);
                if let Some(d) = by { icon(ui, pos2(zone.right() - 38.0 - g, r.center().y), if d { icons::ARROW_DOWN } else { icons::ARROW_UP }, 13.0, l.acc) }
                text(ui, pos2(zone.right() - 10.0 - g, r.center().y), t, sans(SMALL), l.muted, room);
                e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t));
            }
            let find = if self.find.trim() == self.sought.0 { String::new() } else { self.find.trim().to_lowercase() };
            // rows of a short list are looked through here at once, a long one is asked of the base
            let some: Option<Vec<usize>> = (list && !find.is_empty() && !i.list_cut(&self.f, k)).then(|| (0..n).filter(|r| cols.iter().any(|c| i.show_text(&self.f, *c, Some(*r)).to_lowercase().contains(&find))).collect());
            let len = some.as_ref().map_or_else(|| folds.len(n), |s| s.len());
            if n > 0 && x.row.is_none() { self.acts.push(Act::First(k)) }
            if len == 0 { ui.add_space(8.0); caption(ui, l, if list && i.list_bar(&self.f, k).on() { t!("За этот период и с этим отбором ничего нет") } else if n > 0 || !self.find.trim().is_empty() { t!("Ничего не найдено") } else if list { t!("Пока ничего нет") } else { t!("Нет строк") }); ui.add_space(8.0) }
            let high = match &cards { Some(order) if can => phone::Card::high(order.len()), Some(_) => phone::ROW, None => if can { 40.0 } else { LINE } };
            let foot = if adds { 40.0 } else { 0.0 };
            let rest = bottom - ui.cursor().top() - foot - total - 8.0;
            let max = if self.small { rest.max(3.0 * high) } else if rest > 200.0 { rest } else if x.height > 0.0 { x.height * high } else { 10.0 * high };
            let mut area = ScrollArea::vertical().id_salt(("rows", &form(&self.f).id, k)).max_height(max).auto_shrink([false, !list || self.small || total > 0.0]);
            if self.reveal && (list || self.hands.table == Some(k)) { if let Some(at) = x.row.and_then(|r| some.as_ref().map_or_else(|| Some(folds.place(r)), |s| s.iter().position(|x| *x == r))) { area = area.vertical_scroll_offset((at as f32 * high - max / 2.0).max(0.0)) } }
            let typing = ui.memory(|m| m.focused().is_some());
            area.show_rows(ui, high, len, |ui, seen| for r in seen {
                let r = match some.as_ref().map_or_else(|| folds.at(r), |s| Some(Row::Data(s[r]))) {
                    Some(Row::Data(r)) => r,
                    Some(Row::Head(h)) => { let (at, _) = ui.allocate_exact_size(vec2(full, high), Sense::hover()); if let Some(x) = folds.draw(ui, l, at, h) { turned = Some(x) } continue }
                    None => continue,
                };
                let (rect, resp) = ui.allocate_exact_size(vec2(full, high), if can { Sense::CLICK } else { Sense::click() });
                let (ground, tint) = if paints.is_empty() { (None, None) } else { worn(l, &paints, &i.list_paints(&self.f, k, r)) };
                let ink = tint.unwrap_or(l.text);
                if let Some(c) = ground { ui.painter().rect_filled(rect, 0.0, c); }
                self.spots.extend(cols.iter().zip(edge.windows(2)).map(|(c, w)| crate::work::drops::Spot { at: pos2(rect.left() + w[0], rect.top()), wide: w[1] - w[0], high, item: *c, row: Some(r) }));
                let on = x.row == Some(r);
                if let Some(order) = &cards {
                    if can {
                        self.card_of(ui, l, i, (k, r), &cols, order, rect, on && !typing, dels);
                        // fields were put by hand, the next card begins under this one
                        ui.advance_cursor_after_rect(rect);
                    } else { self.card_row(ui, l, i, r, &cols, &f, rect, on || resp.hovered()) }
                    if resp.clicked() { self.picked(k, r, ui.input(|i| i.modifiers)); if !can { self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Open(k, None)) } }
                    self.context(ui, l, i, &resp, k, Some(r));
                    continue
                }
                // where rows are typed in, the current one is seen when the keys are for rows
                let lit = if x.picks.len() > 1 { x.picks.contains(&r) } else { on && (!can || self.hands.table == Some(k) && !typing) };
                if lit || resp.hovered() && !can { ui.painter().rect_filled(rect, 0.0, if lit { l.sel } else { l.hover }); }
                look::rule(ui, rect, l);
                let twig = twigs.as_ref().and_then(|t| t.get(r)).map(|t| (t.level, t.kids, t.open));
                for (c, w) in cols.iter().zip(edge.windows(2)) {
                    let cell = Rect::from_min_max(pos2(rect.left() + w[0], rect.top() + (high - 32.0) / 2.0), pos2(rect.left() + w[1] - if can { 8.0 } else { 0.0 }, rect.bottom()));
                    let cell = match twig.filter(|_| Some(c) == cols.first()) {
                        Some((level, kids, open)) => {
                            let x = cell.left() + 6.0 + level as f32 * 16.0;
                            if kids { let at = Rect::from_min_size(pos2(x - 4.0, rect.top()), vec2(22.0, high)); let e = ui.interact(at, Id::unique((&form(&self.f).id, k, r, "branch")), Sense::click()); look::icon(ui, at.center(), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0, if e.hovered() { l.acc } else { l.muted }); if e.clicked() { self.acts.push(Act::Branch(k, r)) } }
                            Rect::from_min_max(pos2((x + 14.0).min(cell.right() - 20.0), cell.top()), cell.max)
                        }
                        None => cell,
                    };
                    let cell = if Some(c) == cols.first() { self.row_picture(ui, l, i, k, r, cell) } else { cell };
                    if self.is_meter(*c) { self.meter(ui, l, i, *c, Some(r), cell); continue }
                    if list && self.is_picture(*c) { self.value_picture(ui, l, i, *c, Some(r), cell); continue }
                    if (list || self.drawn.is_some()) && self.items[*c].what == What::Check { if let Ok(Value::Bool(b)) = i.show_value(&self.f, *c, Some(r)) { place::mark(ui, l, cell.center().x, rect.center().y, b); continue } }
                    if list && !self.rules.is_empty() {
                        let mut d = self.dress(i, *c, Some(r));
                        if tint.is_some() { d.fore = None }
                        if d != Default::default() {
                            if d.visible == Some(false) { continue }
                            if let Some(b) = Managed::back(l, &d).filter(|_| !lit && ground.is_none()) { ui.painter().rect_filled(Rect::from_x_y_ranges(rect.left() + w[0]..=rect.left() + w[1], rect.y_range()), 0.0, b); }
                            let num = f[cols.iter().position(|x| x == c).unwrap_or(0)].as_ref().is_some_and(|f| f.ty.num.is_some());
                            let t = d.text.clone().unwrap_or_else(|| i.show_text(&self.f, *c, Some(r)));
                            Managed::cell_text(ui, l, Rect::from_min_max(pos2(cell.left(), rect.top()), pos2(cell.right(), rect.bottom())), &t, &d, num, ink);
                            continue
                        }
                    }
                    if list || self.drawn.is_some() { let t = i.show_text(&self.f, *c, Some(r)); let num = f[cols.iter().position(|x| x == c).unwrap_or(0)].as_ref().is_some_and(|f| f.ty.num.is_some()); let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), l.text).size().x; let wide = cell.width() - 20.0; text(ui, pos2(if num && g < wide { cell.right() - 10.0 - g } else { cell.left() + 10.0 }, rect.center().y), &t, sans(TEXT), ink, wide); continue }
                    ui.scope_builder(egui::UiBuilder::new().max_rect(cell).id_salt((k, r, *c)), |ui| self.edit(ui, l, i, *c, Some(r)));
                }
                if made.is_some() { if let Some((_, t)) = i.list_calc(&self.f, k, r) { let g = ui.painter().layout_no_wrap(t.clone(), sans(TEXT), l.text).size().x; let (a, z) = (rect.left() + edge[cols.len()], rect.left() + edge[cols.len() + 1]); text(ui, pos2((z - 10.0 - g).max(a + 4.0), rect.center().y), &t, sans(TEXT), ink, z - a - 14.0); } }
                let at = resp.interact_pointer_pos().or(resp.hover_pos()).and_then(|p| cols.iter().zip(edge.windows(2)).find(|(_, w)| p.x - rect.left() >= w[0] && p.x - rect.left() < w[1]).map(|c| *c.0));
                if resp.clicked() { let m = ui.input(|i| i.modifiers); if at.is_some() { form(&self.f).current.set(at) } if can { ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) } self.picked(k, r, m) }
                self.context(ui, l, i, &resp, at.filter(|_| resp.secondary_clicked()).unwrap_or(k), Some(r));
                if can {
                    let c = Rect::from_min_size(pos2(rect.right() - 32.0, rect.top() + 4.0), vec2(32.0, 32.0));
                    if dels { ui.scope_builder(egui::UiBuilder::new().max_rect(c).id_salt(("del", k, r)), |ui| if icon_button(ui, l, icons::X, t!("Удалить строку"), false).clicked() { self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Drop(k)) }); }
                    // the row of a field a person is in is the current one
                    if !on && cols.iter().any(|c| ui.memory(|m| m.has_focus(Id::unique((&form(&self.f).id, *c, Some(r)))))) { self.acts.push(Act::Stand(k, r)) }
                } else {
                    if resp.double_clicked() { self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Open(k, at)) }
                }
            });
            if total > 0.0 && len > 0 { self.total(ui, l, i, k, len, &edge, full) }
        };
        if full > ui.available_width() + 1.0 { ScrollArea::horizontal().id_salt(("wide", k)).show(ui, |ui| draw(ui)); } else { draw(ui) }
        if let Some(x) = turned { folds.turn(x) }
        if list { self.hands.folds.insert(k, folds); self.calc_dialog(ui.ctx(), l, i, k, &cols); self.settings(ui.ctx(), l, i, k, &cols) }
        if adds && link(ui, l, icons::PLUS, t!("Строка")).on_hover_text("Ins").clicked() { self.acts.push(Act::Add(k)) }
    }
    /// A row that is written, as a card.
    #[allow(clippy::too_many_arguments)]
    fn card_of(&mut self, ui: &mut Ui, l: &Look, i: &Interp, (k, r): (usize, usize), cols: &[usize], order: &[usize], rect: Rect, on: bool, dels: bool) {
        let card = phone::Card::new(rect, order.len());
        card.draw(ui, l, on);
        for (place, c) in order.iter().map(|at| cols[*at]).enumerate() {
            let mut field = card.field(place);
            if place > 0 { card.caption(ui, l, place, &i.title_of(&self.f, c)) }
            let is_amount = i.item_field(&self.f, c).is_some_and(|(f, _)| phone::is_amount(&f.low));
            if is_amount && self.items[c].enabled {
                let (by, rest) = phone::steps(ui, l, field, (k, r, c, "steps"));
                field = rest;
                let next = by.and_then(|by| phone::stepped(&i.show_value(&self.f, c, Some(r)).ok()?, by));
                if let Some(next) = next {
                    self.acts.push(Act::Stand(k, r));
                    self.typed.remove(&(c, Some(r)));
                    let entered = i.enter(&self.f, c, Some(r), next);
                    self.say(i, entered);
                }
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(field).id_salt((k, r, c)), |ui| self.edit(ui, l, i, c, Some(r)));
        }
        if dels { ui.scope_builder(egui::UiBuilder::new().max_rect(card.corner()).id_salt(("del", k, r)), |ui| if icon_button(ui, l, icons::X, t!("Удалить строку"), false).clicked() { self.acts.push(Act::Stand(k, r)); self.acts.push(Act::Drop(k)) }); }
    }
    /// A row that is only read, in two lines.
    #[allow(clippy::too_many_arguments)]
    fn card_row(&self, ui: &Ui, l: &Look, i: &Interp, r: usize, cols: &[usize], fields: &[Option<Field>], rect: Rect, on: bool) {
        let shown: Vec<String> = cols.iter().map(|c| i.show_text(&self.f, *c, Some(r))).collect();
        let cells: Vec<(&str, bool, bool, &str)> = fields.iter().zip(&shown).map(|(f, words)| f.as_ref().map_or(("", false, false, words.as_str()), |f| (f.low.as_str(), f.ty.num.is_some(), !f.ty.refs.is_empty(), words.as_str()))).collect();
        phone::draw_row(ui, l, rect, &cells, on, None);
    }
}
pub enum Other { Make(usize), Own(usize), Command(&'static str) }
/// The picture of a command of the configuration, `rest` for one that says nothing about itself.
pub fn own_sign(i: &Interp, k: usize, rest: &'static str) -> &'static str {
    let a = &i.cfg.actions[k];
    match a.picture.strip_prefix("StdPicture.").unwrap_or("") {
        "Print" | "PrintImmediately" => icons::PRINTER, "Report" | "GenerateReport" => icons::CHART_COLUMN, "Refresh" => icons::REFRESH_CW, "Post" => icons::CIRCLE_CHECK, "Delete" | "MarkToDelete" => icons::TRASH_2, "Find" => icons::SEARCH,
        _ => match sign("", &a.title) { "" => rest, s => s },
    }
}
/// Lines of commands of the configuration under the titles of their groups; `under`: a title that is there already.
pub fn own_lines<'a>(ui: &mut Ui, l: &Look, i: &'a Interp, own: &[usize], mut under: &'a str) -> Option<usize> {
    let mut hit = None;
    for k in own {
        let g = i.group_of(*k);
        if g != under { ui.separator(); if !g.is_empty() { ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, g) }); } under = g }
        let a = &i.cfg.actions[*k];
        let r = look::line(ui, l, look::Line { icon: own_sign(i, *k, icons::PLAY), label: &a.title, ..Default::default() });
        let r = if a.tip.is_empty() { r } else { r.on_hover_text(&a.tip) };
        if r.clicked() { hit = Some(*k); ui.close() }
    }
    hit
}
/// The lines of «Создать на основании».
pub fn makes_lines(ui: &mut Ui, l: &Look, i: &Interp, made: &[usize]) -> Option<usize> {
    ui.set_width(300.0);
    let mut hit = None;
    for m in made { if look::line(ui, l, look::Line { icon: crate::project::icon(i.cfg.objects[*m].kind), label: &ui::title(i, *m), ..Default::default() }).clicked() { hit = Some(*m); ui.close() } }
    hit
}
/// A command from «Ещё» is counted, see `registr::usage`.
pub fn noted(i: &Interp, at: Place, o: Option<Other>) -> Option<Other> { if let Some(x) = &o { i.used(at, match x { Other::Make(m) => Part::Make(*m), Other::Own(k) => Part::Act(*k), Other::Command(c) => Part::Standard(c) }, Event::More) } o }
/// The button «Ещё»: what may be made from this thing, commands of the configuration, then the commands that are needed seldom.
pub fn others(ui: &mut Ui, l: &Look, i: &Interp, made: &[usize], own: &[usize], more: &[(&'static str, &'static str)]) -> Option<Other> {
    let r = icon_button(ui, l, icons::ELLIPSIS, t!("Ещё"), false);
    egui::Popup::menu(&r).show(|ui| {
        ui.set_width(300.0);
        let mut hit = None;
        if !made.is_empty() {
            ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, t!("Создать на основании")) });
            hit = makes_lines(ui, l, i, made).map(Other::Make);
        }
        // the first group has no line over it, and what makes something new stands with the others that do
        let (basis, own): (Vec<usize>, Vec<usize>) = own.iter().copied().partition(|k| i.group_of(*k) == BASIS);
        if made.is_empty() && !basis.is_empty() { ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, BASIS) }); }
        if let Some(k) = own_lines(ui, l, i, &basis, BASIS) { hit = Some(Other::Own(k)) }
        let begun = !made.is_empty() || !basis.is_empty();
        if let Some(k) = own_lines(ui, l, i, &own, if begun { BASIS } else { "" }) { hit = Some(Other::Own(k)) }
        if !more.is_empty() && (begun || !own.is_empty()) { ui.separator(); }
        for (c, t) in more { if look::line(ui, l, look::Line { icon: sign(c, t), label: t, ..Default::default() }).clicked() { hit = Some(Other::Command(c)); ui.close() } }
        hit
    }).and_then(|r| r.inner)
}
/// A question or a warning of a module over the window. `Some(value)`: the answer.
pub fn dialog(ctx: &egui::Context, l: &Look, title: &str, message: &str, buttons: &[(Value, String)]) -> Option<Value> {
    let mut hit = None;
    let m = egui::Modal::new(Id::unique("ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
        ui.set_width(420.0);
        if !title.is_empty() { ui.label(RichText::new(title).font(bold(TEXT))); ui.add_space(8.0) }
        if !message.is_empty() { ui.label(RichText::new(message).size(15.0)); ui.add_space(20.0) }
        // many answers are a list to choose from
        if buttons.len() > 4 {
            egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.6).show(ui, |ui| for (v, t) in buttons { if plain_button(ui, l, "", t, "").clicked() { hit = Some(v.clone()) } });
            return
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| for (n, (v, t)) in buttons.iter().enumerate() {
            let r = if n == 0 { main_button(ui, l, icons::CHECK, t, "Enter") } else { plain_button(ui, l, "", t, "") };
            if n == 0 && ui.memory(|m| m.focused().is_none()) { r.request_focus() }
            if r.clicked() { hit = Some(v.clone()) }
        });
    });
    // Esc is the last answer, usually «Нет» or «Отмена»
    if hit.is_none() && m.should_close() { hit = buttons.last().map(|b| b.0.clone()) }
    hit
}

#[test]
fn a_column_gets_what_its_figures_need() {
    assert_eq!(shares(&[1.0, 1.0, 2.0], &[0.0, 0.0, 0.0], 400.0), [100.0, 100.0, 200.0], "each has its part");
    assert_eq!(shares(&[1.0, 1.0, 2.0], &[160.0, 0.0, 0.0], 400.0), [160.0, 80.0, 160.0], "the others give up what one needs");
    // the second one becomes too narrow only after the first has got its own
    assert_eq!(shares(&[1.0, 1.0, 2.0], &[190.0, 90.0, 0.0], 400.0), [190.0, 90.0, 120.0], "one after another");
}
