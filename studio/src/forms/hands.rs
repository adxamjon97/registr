//! What a person does in a form by the keyboard and by the right button: rows, cells of a spreadsheet, menus.
use super::*;
use crate::menu::{self, struck, CTRL_ALT, CTRL_SHIFT};
use eframe::egui::{Context, Event, Key, Modifiers, Popup, Response, ViewportCommand};
use registr::paste::{grid, told, ungrid, Before, Job};
use registr::standard::OF_WINDOW;
use std::time::Duration;

/// An element and its row.
pub(super) type Place = (usize, Option<usize>);
/// So long the window may stand still while cells are put.
const SLICE: Duration = Duration::from_millis(25);
/// No more messages of a module are listed.
const LISTED: usize = 10;
const LINE_NUMBER: [&str; 2] = [".номерстроки", ".linenumber"];

#[derive(Default)]
pub(super) struct Hands {
    ctx: Option<Context>,
    /// The field that has the focus, as it was drawn last.
    here: Option<Place>,
    /// The table whose rows the keys are for when nothing is typed, and where a chosen range begins.
    pub table: Option<usize>, anchor: usize,
    /// The column a person was in.
    col: Option<usize>,
    job: Option<Job>,
    /// A way back while nothing else has changed.
    pub back: Option<(usize, Before)>,
    /// Cells of a paste that were not taken, and why.
    pub why: HashMap<Place, String>,
    /// The search was asked for in a short list.
    pub seek: bool,
    /// The list, its column and whether it goes down.
    pub sorted: Option<(usize, usize, bool)>,
    /// «Настроить список…» of a list, and the groups among rows of lists.
    pub setup: Option<(usize, crate::list::setup::Dialog)>, pub folds: HashMap<usize, crate::list::setup::Folds>,
    /// The menu of this place is asked for by a key.
    menu: Option<Place>,
}
/// What is on the clipboard, when this window has put it there: columns that nobody types in are not put back.
#[derive(Clone)]
struct Copied { text: String, fixed: Vec<bool> }
fn copied() -> Id { Id::unique("copied rows") }
/// A line of a menu.
enum Line { Std(&'static str), Own(usize), Field(&'static str) }

/// The first messages and how many there are besides.
fn listed(mut m: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    m.retain(|t| seen.insert(t.clone()));
    let n = m.len();
    if n > LISTED { m.truncate(LISTED); m.push(t!("и ещё {n}", n = n - LISTED)) }
    m
}

impl Hands { pub fn typing(&self) -> bool { self.here.is_some() } }
impl Managed {
    pub(super) fn table_of(&self, i: &Interp, k: usize) -> Option<usize> { i.table_of(&self.f, k) }
    /// The element can be seen: it is not hidden, and its page is the open one.
    fn seen(&self, mut k: usize) -> bool {
        loop {
            if k == 0 { return true }
            if !self.shown(k) { return false }
            let p = self.items[k].parent;
            if registr::shown::folded(&self.items[p]) == Some(true) { return false }
            if self.items[p].what == What::Pages && self.items[p].row.map_or_else(|| self.kids(p).first() != Some(&k), |r| r != k) { return false }
            k = p;
        }
    }
    fn tables(&self) -> impl Iterator<Item = usize> + '_ { (1..self.items.len()).filter(|k| self.items[*k].what == What::Table && self.seen(*k)) }
    /// The table the keys are for.
    fn now(&self, i: &Interp) -> Option<usize> { self.hands.here.and_then(|h| self.table_of(i, h.0)).or(self.hands.table.filter(|t| self.seen(*t))).or_else(|| self.list(i)) }
    pub fn insert(&mut self, i: &Interp) { let t = self.now(i).or_else(|| self.tables().next()); if let Some(t) = t { self.acts.push(Act::Add(t)) } }
    /// Columns a person types in.
    fn typed_columns(&self, i: &Interp, t: usize) -> Vec<usize> { i.columns_of(&self.f, t).into_iter().filter(|k| self.items[*k].what != What::Label && i.editable(&self.f, *k)).collect() }
    /// The cell a person comes to in a row.
    pub(super) fn into_row(&mut self, i: &Interp, t: usize, first: bool) {
        let Some(r) = form(&self.f).items.borrow()[t].row else { return };
        let all = self.typed_columns(i, t);
        let k = self.hands.col.filter(|c| !first && all.contains(c)).or(all.first().copied());
        if let Some(k) = k { self.go = Some(self.place(k, Some(r))) }
    }
    pub fn main(&mut self, i: &Interp) {
        // the button that the form calls the main one, then the usual command
        let own = (1..self.items.len()).find(|k| { let x = &self.items[*k]; x.what == What::Button && x.main && x.enabled && self.seen(*k) });
        if let Some(k) = own { self.acts.push(Act::Press(k)) } else if let Some(c) = i.standard(&self.f).first() { self.acts.push(Act::Command(c.0)) }
    }

    // ---- keys
    pub fn keys(&mut self, ctx: &Context, i: &Interp) {
        if self.items.is_empty() { return }
        if self.hands.job.is_some() {
            if struck(ctx, Modifiers::NONE, Key::Escape) { if let Some(j) = self.hands.job.take() { self.pasted(i, j, None) } }
            ctx.input_mut(|k| k.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut)));
            return
        }
        const NO: Modifiers = Modifiers::NONE;
        let hit = |m, k| struck(ctx, m, k);
        // a group that has popped up goes first
        if !crate::fields::busy(ctx) { if let Some(k) = self.popped() { if hit(NO, Key::Escape) { return registr::shown::fold(&self.f, k, true) } } }
        let focus = ctx.memory(|m| m.focused());
        let was = self.hands.here;
        let here = was.filter(|h| focus == Some(self.place(h.0, h.1)));
        self.hands.here = here;
        if let Some(a) = self.own_key(ctx, i) { self.acts.push(a); return }
        if hit(Modifiers::COMMAND, Key::Enter) { return self.main(i) }
        let t = self.now(i);
        let list = t.is_some_and(|t| i.is_list(&self.f, t));
        if !self.is_list(i) && hit(Modifiers::COMMAND, Key::S) { return self.write() }
        if hit(NO, Key::Insert) { return self.insert(i) }
        if hit(NO, Key::F5) { return self.refresh(i) }
        if hit(Modifiers::COMMAND, Key::P) { if let Some(x) = self.print_list(i) { self.error = Some((t!("Ошибка").into(), vec![x])) } return }
        // the system gives a text for Ctrl+V only
        if hit(Modifiers::SHIFT, Key::Insert) { ctx.send_viewport_cmd(ViewportCommand::RequestPaste) }
        if hit(Modifiers::COMMAND, Key::Insert) { ctx.input_mut(|k| k.events.push(Event::Copy)) }
        if hit(Modifiers::SHIFT, Key::F10) { self.hands.menu = here.or_else(|| t.map(|t| (t, self.items[t].row))) }
        if let Some((k, row)) = here {
            if hit(Modifiers::SHIFT, Key::F4) { return self.acts.push(Act::Clear(k, row)) }
            if hit(CTRL_SHIFT, Key::F4) { return self.acts.push(Act::Show(k, row)) }
            if hit(NO, Key::F8) { return self.new_for(i, k, row) }
        }
        if let Some(t) = t {
            let able = |c: &str| i.allows(&self.f, t, c);
            for (m, k, c) in [(NO, Key::F9, "copy"), (Modifiers::COMMAND, Key::F9, "createfolder"), (CTRL_SHIFT, Key::ArrowUp, "moveup"), (CTRL_SHIFT, Key::ArrowDown, "movedown"), (Modifiers::COMMAND, Key::F, "find"), (Modifiers::ALT, Key::F, "find"), (CTRL_ALT, Key::F, "findbycurrentvalue"), (Modifiers::COMMAND, Key::Q, "cancelsearch")] { if able(c) && hit(m, k) { return self.acts.push(Act::Table(t, c)) } }
        }
        self.paste_event(ctx, i, here, focus.is_some(), t);
        if focus.is_some() { return }
        if let (Some((k, Some(r))), true) = (was, ctx.input(|k| k.key_pressed(Key::Escape))) {
            // the cell is left, the row stays: the next Esc is for the form
            if let Some(t) = self.table_of(i, k) { hit(NO, Key::Escape); self.hands.table = Some(t); self.hands.anchor = r; if self.items[t].row != Some(r) { self.acts.push(Act::Stand(t, r)) } return }
        }
        if self.hands.back.is_some() && hit(Modifiers::COMMAND, Key::Z) { return self.undo(i) }
        let Some(t) = t else { return };
        const FAR: isize = isize::MAX / 2;
        for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 15), (Key::PageUp, -15), (Key::Home, -FAR), (Key::End, FAR)] { if hit(NO, k) { self.step(i, t, by, false) } if hit(Modifiers::SHIFT, k) { self.step(i, t, by, true) } }
        // arrows open and shut branches
        for (k, want) in [(Key::ArrowRight, false), (Key::ArrowLeft, true)] { if let (true, Some(r)) = (hit(NO, k), self.items[t].row) { if i.twigs(&self.f, t).is_some_and(|v| v.get(r).is_some_and(|x| x.kids && x.open == want)) { self.acts.push(Act::Branch(t, r)) } } }
        let open = hit(NO, Key::Enter);
        if hit(NO, Key::F2) || open { if !list && i.editable(&self.f, t) { self.into_row(i, t, false) } else if open { self.acts.push(Act::Open(t, None)) } else { self.acts.push(Act::Table(t, "change")) } }
        if hit(NO, Key::Delete) && i.allows(&self.f, t, if list { "setdeletionmark" } else { "delete" }) { self.acts.push(Act::Drop(t)) }
        if hit(Modifiers::COMMAND, Key::A) { self.acts.push(Act::Table(t, "selectall")) }
        if ctx.input(|k| k.events.contains(&Event::Copy)) { self.acts.push(Act::Table(t, "copytoclipboard")) }
    }
    fn step(&mut self, i: &Interp, t: usize, by: isize, more: bool) {
        let n = i.count_rows(&self.f, t).unwrap_or(0);
        if n == 0 { return }
        let at = form(&self.f).items.borrow()[t].row.map_or(0, |r| match self.hands.folds.get(&t) { Some(f) => f.step(r, by, n), None => (r as isize).saturating_add(by).clamp(0, n as isize - 1) as usize });
        self.hands.table = Some(t);
        self.reveal = true;
        self.acts.push(if more { Act::Range(t, at) } else { Act::Stand(t, at) });
    }
    /// A row was pressed with the mouse.
    pub(super) fn picked(&mut self, t: usize, r: usize, m: Modifiers) {
        self.hands.table = Some(t);
        if m.shift { self.acts.push(Act::Range(t, r)) } else if m.command { self.acts.push(Act::Turn(t, r)) } else { self.acts.push(Act::Stand(t, r)) }
    }
    pub(super) fn begin_range(&mut self, r: usize) { self.hands.anchor = r }
    /// Several rows are chosen: a range, or one more.
    pub(super) fn choose(&mut self, i: &Interp, t: usize, r: usize, range: bool) -> Result<(), registr::interp::Exc> {
        let (mut p, row) = { let x = &form(&self.f).items.borrow()[t]; (x.picks.clone(), x.row) };
        if range { let a = self.hands.anchor; p = (a.min(r)..=a.max(r)).take(registr::form::MANY).collect() } else {
            if p.is_empty() { p.extend(row) }
            if let Some(k) = p.iter().position(|x| *x == r) { p.remove(k); } else { p.push(r); p.sort_unstable() }
            self.hands.anchor = r;
        }
        i.stand(&self.f.clone(), t, Some(r))?;
        form(&self.f).items.borrow_mut()[t].picks = p;
        Ok(())
    }
    /// `Shortcut` of the form: of a command, a button, a field, a page.
    fn own_key(&mut self, ctx: &Context, i: &Interp) -> Option<Act> {
        if !ctx.input(|k| k.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. }))) { return None }
        let on = |t: &str| !t.is_empty() && menu::key(t).is_some_and(|(m, k)| struck(ctx, m, k));
        for c in form(&self.f).commands.borrow().iter() {
            // a command whose buttons are all put away is not given by its key either
            let name = format!("form.command.{}", c.low);
            let b: Vec<usize> = (1..self.items.len()).filter(|k| self.items[*k].command.to_lowercase() == name && !self.items[*k].gone).collect();
            if !c.keys.is_empty() && (b.is_empty() || b.iter().any(|k| self.able(*k))) && on(&c.keys) { return Some(Act::Given(name)) }
        }
        for k in 1..self.items.len() {
            let x = &self.items[k];
            if x.keys.is_empty() || !self.able(k) || !on(&x.keys) { continue }
            match x.what {
                What::Button | What::Text | What::Picture => return Some(Act::Press(k)),
                What::Page => return Some(Act::Page(x.parent, k)),
                What::Table => { self.hands.table = Some(k); ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); let r = x.row.unwrap_or(0); return Some(Act::Stand(k, r)) }
                _ => { let row = self.table_of(i, k).map(|t| self.items[t].row.unwrap_or(0)); self.go = Some(self.place(k, row)); return None }
            }
        }
        None
    }
    /// It is not hidden by itself or with what it lies in, and it works.
    fn able(&self, mut k: usize) -> bool { while k != 0 { let x = &self.items[k]; if !x.visible || x.gone || !x.enabled { return false } k = x.parent } true }
    fn new_for(&mut self, i: &Interp, k: usize, row: Option<usize>) {
        let Some((f, _)) = i.item_field(&self.f, k) else { return };
        let [m] = f.ty.refs[..] else { return };
        if !i.editable(&self.f, k) || !i.lets("insert", m) || i.cfg.objects[m].kind == registr::meta::Kind::Enum { return }
        let t = if let Some(Edit::Lost(t)) = self.typed.get(&(k, row)).map(|c| &c.edit) { t.trim().to_string() } else { String::new() };
        self.far = Some((k, row, Did::New(m, t)))
    }
    /// The field is drawn and has the focus.
    pub(super) fn is_here(&mut self, i: &Interp, k: usize, row: Option<usize>) { self.hands.here = Some((k, row)); if row.is_some() { self.hands.col = Some(k); self.hands.table = self.table_of(i, k) } }

    // ---- commands the window does itself
    /// A button with a standard command that is ours. True: it is done.
    pub(super) fn aimed(&mut self, i: &Interp, command: &str) -> bool {
        let low = command.to_lowercase();
        let p: Vec<&str> = low.split('.').collect();
        let (k, n) = match p[..] { ["form", "standardcommand", n] => (self.list(i), n), ["form", "item", x, "standardcommand", n] => (self.items.iter().position(|y| y.low == x && !y.gone), n), _ => return false };
        let Some(k) = k else { return false };
        if self.items[k].what == What::Table {
            let Some(c) = OF_WINDOW.iter().find(|c| **c == n).copied().or_else(|| (n == "change" && !i.is_list(&self.f, k)).then_some("change")) else { return false };
            self.in_window(i, k, c);
            return true
        }
        let row = self.table_of(i, k).and_then(|t| self.items[t].row);
        match n { "choose" => { let m = i.item_field(&self.f, k).and_then(|f| if let [m] = f.0.ty.refs[..] { Some(m) } else { None }); self.acts.push(Act::Start(k, row, m)); true } "create" => { self.new_for(i, k, row); true } _ => false }
    }
    pub(super) fn in_window(&mut self, i: &Interp, t: usize, c: &str) {
        match c {
            "change" => self.into_row(i, t, false),
            "find" => { self.hands.seek = true; self.go = Some(Id::unique(format!("find{t}").as_str())) }
            "listsettings" => self.hands.setup = i.list_settings(&self.f, t).map(|s| (t, crate::list::setup::Dialog::new(s))),
            "cancelsearch" => { self.find.clear(); self.hands.seek = false }
            "findbycurrentvalue" => if let (Some(k), Some(r)) = (i.column(&self.f, t), self.items[t].row) { self.find = i.show_text(&self.f, k, Some(r)); self.hands.seek = true },
            "copytoclipboard" => self.copy(i, t),
            _ => {}
        }
    }
    fn copy(&mut self, i: &Interp, t: usize) {
        let rows = { let x = &form(&self.f).items.borrow()[t]; if x.picks.len() > 1 { x.picks.clone() } else { x.row.into_iter().collect() } };
        if rows.is_empty() { return }
        // the number of a row is not its own
        let cols: Vec<usize> = i.columns_of(&self.f, t).into_iter().filter(|k| !LINE_NUMBER.iter().any(|n| self.items[*k].path.ends_with(n))).collect();
        let text = ungrid(&i.rows_text(&self.f, &cols, &rows));
        let own = self.typed_columns(i, t);
        if let Some(c) = &self.hands.ctx { c.copy_text(text.clone()); c.data_mut(|d| d.insert_temp(copied(), Copied { text, fixed: cols.iter().map(|k| !own.contains(k)).collect() })); }
        self.note = Some(t!("Скопировано строк: {n}", n = rows.len()));
    }

    // ---- cells of a spreadsheet
    fn paste_event(&mut self, ctx: &Context, i: &Interp, here: Option<Place>, typing: bool, t: Option<usize>) {
        let Some(s) = ctx.input(|k| k.events.iter().find_map(|e| if let Event::Paste(s) = e { Some(s.clone()) } else { None })) else { return };
        let bare = s.trim_end_matches(['\r', '\n']);
        let many = bare.contains(['\t', '\n']);
        let t = t.filter(|t| !i.is_list(&self.f, *t) && i.editable(&self.f, *t));
        let to = match (here, t) {
            (Some((k, Some(r))), Some(t)) if many => Some((t, Some(k), r)),
            // one cell of a spreadsheet ends with a line: a field does not need it
            (Some((k, _)), _) if !many && bare.len() < s.len() && !self.items[k].multiline => { let bare = bare.to_string(); ctx.input_mut(|k| for e in &mut k.events { if let Event::Paste(s) = e { *s = bare.clone() } }); None }
            (None, Some(t)) if !typing => Some((t, self.hands.col.filter(|c| self.table_of(i, *c) == Some(t)), self.items[t].row.unwrap_or(0))),
            _ => None,
        };
        let Some((t, item, row)) = to else { return };
        ctx.input_mut(|k| k.events.retain(|e| !matches!(e, Event::Paste(_))));
        let mut rows = grid(&s);
        if let Some(c) = ctx.data(|d| d.get_temp::<Copied>(copied())).filter(|c| c.text.trim_end() == bare.trim_end().replace("\r\n", "\n")) { for r in &mut rows { let mut n = 0; r.retain(|_| { n += 1; !c.fixed.get(n - 1).copied().unwrap_or(false) }) } }
        self.error = None;
        let n = rows.len();
        match i.paste(&self.f, t, item, row, rows) {
            Ok(Some(j)) => {
                ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
                (self.hands.table, self.hands.here) = (Some(t), None);
                self.forget_rows(i, t, |r| (row..row + n).contains(&r));
                self.hands.job = Some(j);
                ctx.request_repaint();
            }
            Ok(None) => self.note = Some(t!("Сюда вставить нельзя: нет колонок, которые можно менять").into()),
            Err(x) => { self.say::<()>(i, Err(x)); }
        }
    }
    /// What was typed and marked in these rows is not about them any more.
    fn forget_rows(&mut self, i: &Interp, t: usize, of: impl Fn(usize) -> bool) {
        let f = self.f.clone();
        let gone = |k: &Place| k.1.is_some_and(&of) && i.table_of(&f, k.0) == Some(t);
        self.typed.retain(|k, _| !gone(k));
        for m in [&mut self.marked, &mut self.hints, &mut self.hands.why] { m.retain(|k, _| !gone(k)) }
    }
    /// Goes on with a paste for a moment; nothing else is done meanwhile.
    pub(super) fn go_on(&mut self, ctx: &Context, i: &Interp) {
        if self.hands.ctx.is_none() { self.hands.ctx = Some(ctx.clone()) }
        self.hands.here = None;
        let Some(mut j) = self.hands.job.take() else { return };
        self.acts.clear();
        match i.paste_more(&mut j, SLICE) { Ok(false) => { self.hands.job = Some(j); ctx.request_repaint() } Ok(true) => self.pasted(i, j, None), Err(x) => self.pasted(i, j, Some(x.to_string())) }
    }
    pub(super) fn progress(&self, ui: &mut Ui, l: &Look) {
        let Some(j) = &self.hands.job else { return };
        caption(ui, l, &t!("Вставка: {n} из {all} строк. Esc остановит", n = j.at, all = j.len()));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
        ui.painter().rect_filled(r, 1.5, l.line);
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * j.at as f32 / j.len().max(1) as f32, 3.0)), 1.5, l.acc);
        ui.add_space(8.0);
    }
    pub fn pasting(&self) -> bool { self.hands.job.is_some() }
    fn pasted(&mut self, i: &Interp, mut j: Job, failed: Option<String>) {
        let bad = std::mem::take(&mut j.bad);
        let named: Vec<(String, String)> = bad.iter().map(|b| (t!("Строка {row}, «{item}»", row = b.row + 1, item = i.title_of(&self.f, b.item)), b.why.clone())).collect();
        for b in bad {
            let k = (b.item, Some(b.row));
            if let Some((f, _)) = i.item_field(&self.f, b.item) {
                let edit = match ui::cell(i, &registr::db::default(&f.ty), &f).edit { Edit::Pick(_) | Edit::Lost(_) => Some(Edit::Lost(b.text)), Edit::Text(_) => Some(Edit::Text(b.text)), Edit::Flag(_) => None };
                match edit { Some(edit) => { self.typed.insert(k, Cell { edit, bad: true }); self.hands.why.insert(k, b.why); } None => { self.marked.insert(k, b.why); } }
            }
        }
        for x in i.marks.borrow_mut().drain(..) { if let Some(at) = i.marked(&self.f, &x) { self.marked.entry(at).or_insert(x.text); } }
        let said = listed(i.messages.borrow_mut().drain(..).collect());
        let text = told(j.at, &named, j.spare, j.left);
        let stopped = j.at < j.len();
        let title = if failed.is_some() || stopped { t!("Вставка остановлена") } else if !named.is_empty() || j.left > 0 { t!("Вставлено не всё") } else { t!("Сообщения") };
        if title == t!("Сообщения") && said.is_empty() { self.note = Some(t!("{text}. Ctrl+Z вернёт как было", text)) } else { self.error = Some((title.into(), failed.into_iter().chain([text, t!("Ctrl+Z вернёт как было").into()]).chain(said).collect())) }
        self.hands.back = Some((j.table, j.into_before()));
        self.reveal = true;
    }
    fn undo(&mut self, i: &Interp) {
        let Some((t, b)) = self.hands.back.take() else { return };
        self.forget_rows(i, t, |_| true);
        self.error = None;
        let r = i.put_back(&self.f.clone(), t, b);
        if self.say(i, r).is_some() { self.note = Some(t!("Вставка отменена").into()) }
    }
    /// Which rows are kept in mind by their numbers, before something moves them.
    pub(super) fn rows_kept(&self, i: &Interp) -> Vec<(usize, Vec<usize>)> {
        let mut t: Vec<usize> = self.typed.keys().chain(self.marked.keys()).chain(self.hints.keys()).chain(self.hands.why.keys()).filter(|k| k.1.is_some()).filter_map(|k| self.table_of(i, k.0)).collect();
        t.sort_unstable();
        t.dedup();
        t.into_iter().map(|t| (t, i.row_ids(&self.f, t))).collect()
    }
    /// What was typed goes with its row.
    pub(super) fn rows_moved(&mut self, i: &Interp, was: Vec<(usize, Vec<usize>)>) {
        for (t, was) in was {
            let now = i.row_ids(&self.f, t);
            if now == was { continue }
            let at: HashMap<usize, usize> = now.iter().enumerate().map(|(n, x)| (*x, n)).collect();
            let f = self.f.clone();
            let to = |k: Place| match k.1 { Some(r) if i.table_of(&f, k.0) == Some(t) => was.get(r).and_then(|x| at.get(x)).map(|n| (k.0, Some(*n))), _ => Some(k) };
            self.typed = std::mem::take(&mut self.typed).into_iter().filter_map(|(k, v)| Some((to(k)?, v))).collect();
            for m in [&mut self.marked, &mut self.hints, &mut self.hands.why] { *m = std::mem::take(m).into_iter().filter_map(|(k, v)| Some((to(k)?, v))).collect() }
        }
    }

    // ---- menus of the right button
    /// `k`: a field, or a table when no column is under the pointer.
    pub(super) fn context(&mut self, ui: &Ui, l: &Look, i: &Interp, r: &Response, k: usize, row: Option<usize>) {
        let asked = self.hands.menu == Some((k, row));
        let table = if self.items[k].what == What::Table { Some(k) } else { row.and_then(|_| self.table_of(i, k)) };
        let by_key = r.id.with("by a key");
        if r.secondary_clicked() || asked {
            self.hands.menu = None;
            if self.items[k].what != What::Table { form(&self.f).current.set(Some(k)) }
            if let (Some(t), Some(r)) = (table, row) { self.hands.table = Some(t); if !form(&self.f).items.borrow()[t].picks.contains(&r) && self.items[t].row != Some(r) { self.acts.push(Act::Stand(t, r)) } }
            ui.data_mut(|d| d.insert_temp(by_key, asked));
        }
        if asked { Popup::open_id(ui.ctx(), Popup::default_response_id(r)) }
        let mut p = Popup::context_menu(r);
        if ui.data(|d| d.get_temp::<bool>(by_key)) == Some(true) { p = p.at_position(r.rect.left_bottom()) }
        let hit = p.show(|ui| {
            ui.set_width(300.0);
            let mut hit = None;
            let mut begun = false;
            if self.items[k].what != What::Table { if let Some(c) = self.field_lines(ui, l, i, k, row, table.is_none()) { hit = Some(Line::Field(c)) } begun = ui.min_rect().height() > 8.0; }
            for m in [Some(k).filter(|k| Some(*k) != table), table].into_iter().flatten().filter_map(|k| self.items[k].menu) { if let Some(x) = self.own_lines(ui, l, i, m, &mut begun) { hit = Some(Line::Own(x)) } }
            if let Some(t) = table.filter(|t| self.items[*t].menu.is_none_or(|m| self.items[m].autofill)) {
                let mut all = i.table_commands(&self.f, t);
                // the form has some of them in its own part
                if let Some(m) = self.items[t].menu { let own = self.std_of(m); all.retain(|c| !own.iter().any(|x| x == c)) }
                all.retain(|c| *c != "endedit" && *c != "find" && (*c != "cancelsearch" || !self.find.is_empty()));
                if !i.is_list(&self.f, t) && i.editable(&self.f, t) { all.push("paste") }
                if let Some(c) = menu::standard(ui, l, &all, begun) { hit = Some(Line::Std(c)) }
            }
            hit
        }).and_then(|r| r.inner);
        let Some(hit) = hit else { return };
        match hit {
            Line::Own(k) => self.acts.push(Act::Press(k)),
            Line::Std("paste") => { ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); if self.items[k].what != What::Table { self.hands.col = Some(k) } ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste) }
            Line::Std(c) => if let Some(t) = table { self.acts.push(match c { "add" | "create" => Act::Add(t), "delete" | "setdeletionmark" => Act::Drop(t), "choose" => Act::Open(t, None), c => Act::Table(t, c) }) },
            Line::Field(c) => match c {
                "choose" => { let m = i.item_field(&self.f, k).and_then(|f| if let [m] = f.0.ty.refs[..] { Some(m) } else { None }); self.acts.push(Act::Start(k, row, m)) }
                "open" => self.acts.push(Act::Show(k, row)),
                "create" => self.new_for(i, k, row),
                "clear" => self.acts.push(Act::Clear(k, row)),
                "copy" => ui.ctx().copy_text(i.show_text(&self.f, k, row)),
                _ => { self.go = Some(self.place(k, row)); ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste) }
            },
        }
    }
    /// What may be done with the value of a field; `alone`: it is not in a table.
    fn field_lines(&self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, row: Option<usize>, alone: bool) -> Option<&'static str> {
        let (f, _) = i.item_field(&self.f, k)?;
        let can = i.editable(&self.f, k) && self.items[k].what != What::Label;
        let thing = |m: &usize| i.cfg.objects[*m].kind != registr::meta::Kind::Enum;
        let one = if let [m] = f.ty.refs[..] { Some(m).filter(thing) } else { None };
        let v = i.show_value(&self.f, k, row).ok()?;
        let mut hit = None;
        let mut put = |ui: &mut Ui, c, pic, t, key| if menu::item(ui, l, pic, t, key) { hit = Some(c) };
        if can && one.is_some() { put(ui, "choose", icons::LIST, t!("Выбрать"), "F4") }
        if matches!(&v, Value::Ref(m, id) if thing(m) && *id != [0; 16]) { put(ui, "open", icons::LINK, t!("Открыть"), "Ctrl+Shift+F4") }
        if can && one.is_some_and(|m| i.lets("insert", m)) { put(ui, "create", icons::PLUS, t!("Создать новое"), "F8") }
        if can && !f.ty.boolean { put(ui, "clear", icons::X, t!("Очистить"), "Shift+F4") }
        if alone { put(ui, "copy", icons::COPY, t!("Копировать"), "Ctrl+C"); if can { put(ui, "paste", icons::CLIPBOARD_PASTE, t!("Вставить"), "Ctrl+V") } }
        hit
    }
    /// Lines of the menu that the form has itself.
    pub(super) fn own_lines(&self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, begun: &mut bool) -> Option<usize> {
        let mut hit = None;
        let mut line = std::mem::replace(begun, true);
        let kids = self.kids(k);
        if kids.is_empty() { *begun = line; return None }
        for x in kids {
            let y = &self.items[x];
            if matches!(y.what, What::Bar | What::Buttons | What::Popup) { let mut b = true; if y.what == What::Popup { ui.separator(); ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, &i.title_of(&self.f, x)) }); b = false } hit = self.own_lines(ui, l, i, x, &mut b).or(hit); line = true; continue }
            if y.what != What::Button { continue }
            if std::mem::take(&mut line) { ui.separator(); }
            let t = i.title_of(&self.f, x);
            if ui.add_enabled_ui(y.enabled, |ui| menu::item(ui, l, match sign(&y.command, &t) { "" => icons::PLAY, s => s }, &t, &self.key_of(x))).inner { hit = Some(x) }
        }
        hit
    }
    fn std_of(&self, k: usize) -> Vec<String> { self.kids(k).into_iter().flat_map(|x| { let c = self.items[x].command.to_lowercase(); if self.items[x].what == What::Button { c.rsplit_once("standardcommand.").map(|c| c.1.to_string()).into_iter().collect() } else { self.std_of(x) } }).collect() }
    /// The key of a button: its own or that of its command.
    pub(super) fn key_of(&self, k: usize) -> String {
        let x = &self.items[k];
        let t = if x.keys.is_empty() { let c = x.command.to_lowercase(); c.strip_prefix("form.command.").and_then(|c| form(&self.f).commands.borrow().iter().find(|x| x.low == c).map(|c| c.keys.clone())).unwrap_or_default() } else { x.keys.clone() };
        if menu::key(&t).is_some() { t } else { String::new() }
    }
}
