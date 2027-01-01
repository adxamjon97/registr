//! Rows of tabular sections in the form made from the metadata: keys, cells of a spreadsheet, the menu of the right button.
use super::*;
use crate::phone;
use crate::menu::{self, struck, CTRL_SHIFT};
use eframe::egui::{Event, Popup, ViewportCommand};
use registr::paste::{grid, told, ungrid};
use registr::ui::{cell, At};

type Cells = Vec<Vec<Cell>>;

/// `−` and `+` of a card; false: the field holds no number now.
fn step(i: &Interp, f: &mut Form, at: At, k: usize, by: i32) -> bool {
    let Some(field) = at.and_then(|(tab, _)| f.tabs.get(tab)?.fields.get(k)).cloned() else { return false };
    let Some(next) = f.cell_mut(at, k).and_then(|old| registr::ui::value(&old.edit, &field)).and_then(|now| phone::stepped(&now, by)) else { return false };
    if let Some(old) = f.cell_mut(at, k) { *old = cell(i, &next, &field) }
    f.changed = true;
    f.relink(i, at, k);
    true
}
/// Commands of rows here, in the order of the menu.
const ROWS: [&str; 8] = ["add", "copy", "delete", "moveup", "movedown", "copytoclipboard", "paste", "selectall"];
const HIGH: f32 = 40.0;
/// A way back after a paste: the table, its rows, notes at fields, whether something was changed before.
type Back = (usize, Cells, HashMap<(At, usize), String>, bool);

#[derive(Default)]
pub(super) struct Rows {
    /// The object these rows are of.
    of: usize,
    /// The field that has the focus.
    here: Option<(At, usize)>,
    /// The current row, those chosen with it, where the range begins, the column.
    at: Option<(usize, usize)>, picks: Vec<usize>, anchor: usize, col: usize,
    back: Option<Back>, reveal: bool, menu: bool,
}
/// What the menu asks for.
pub(super) enum Do { Row(&'static str), Field(At, usize, &'static str) }

fn plain(f: &Form, at: At, k: usize) -> Option<&Field> { match at { None => f.fields.get(k), Some((t, _)) => f.tabs.get(t)?.fields.get(k) } }
fn text_of(c: &Edit) -> String { match c { Edit::Text(s) | Edit::Lost(s) => s.clone(), Edit::Flag(b) => if *b { t!("Да") } else { t!("Нет") }.into(), Edit::Pick(c) => c.as_ref().map(|c| c.text.clone()).unwrap_or_default() } }
/// Puts rows in another order: `to` tells which of the old ones stands in each place. Notes go with their rows.
fn order(f: &mut Form, t: usize, to: &[usize]) {
    let was = std::mem::take(&mut f.tabs[t].rows);
    f.tabs[t].rows = to.iter().map(|r| was[*r].clone()).collect();
    let notes = std::mem::take(&mut f.notes);
    f.notes = notes.into_iter().filter_map(|((at, k), v)| match at { Some((x, r)) if x == t => to.iter().position(|o| *o == r).map(|n| ((Some((t, n)), k), v)), at => Some(((at, k), v)) }).collect();
    f.changed = true;
}
/// Puts cells of a spreadsheet; what was not taken stays marked. Gives the message.
fn put(i: &Interp, f: &mut Form, t: usize, row: usize, col: usize, mut rows: Vec<Vec<String>>) -> Result<String, String> {
    let fields = f.tabs[t].fields.clone();
    let to = &fields[col.min(fields.len())..];
    if rows.len() > 1 && rows[0].len() >= to.len() && to.iter().zip(&rows[0]).all(|(x, c)| x.label().to_lowercase() == c.trim().to_lowercase()) { rows.remove(0); }
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut cols = vec![];
    for (n, x) in to.iter().take(wide).enumerate() {
        let mut texts: Vec<&str> = rows.iter().filter_map(|r| r.get(n)).map(String::as_str).collect();
        texts.sort_unstable();
        texts.dedup();
        cols.push((i.paste_column(x, &texts)?, HashMap::<&str, Result<Cell, String>>::new(), x.rule.as_ref().is_none_or(|r| r.links.is_empty())));
    }
    let linked = fields.iter().any(|x| x.rule.as_ref().is_some_and(|r| !r.links.is_empty()));
    let mut bad = vec![];
    for (n, r) in rows.iter().enumerate() {
        let at = Some((t, row + n));
        if row + n >= f.tabs[t].rows.len() { f.add_row(t) }
        for (c, (text, (known, same, free))) in r.iter().zip(&mut cols).enumerate() {
            let (k, x) = (col + c, &to[c]);
            // one text is one value while nothing else of the row matters
            let v = match same.get(text.as_str()).filter(|_| *free) { Some(v) => v.clone(), None => { let v = i.paste_cell(known, x, text, &|| f.wish(i, at, x)).map(|v| cell(i, &v, x)); if *free { same.insert(text, v.clone()); } v } };
            f.notes.remove(&(at, k));
            let y = match v {
                Ok(y) => y,
                Err(why) => {
                    bad.push((t!("Строка {n}, «{label}»", n = row + n + 1, label = x.label()), why.clone()));
                    f.notes.insert((at, k), why);
                    let edit = match f.tabs[t].rows[row + n][k].edit { Edit::Pick(_) | Edit::Lost(_) => Edit::Lost(text.trim().into()), Edit::Text(_) => Edit::Text(text.trim().into()), Edit::Flag(b) => Edit::Flag(b) };
                    Cell { edit, bad: true }
                }
            };
            f.tabs[t].rows[row + n][k] = y;
            if linked { f.relink(i, at, k) }
        }
    }
    f.changed = true;
    Ok(told(rows.len(), &bad, wide.saturating_sub(to.len()), 0))
}

impl Work {
    /// Keys of the form made from the metadata, before the usual ones. True: it is done.
    pub(super) fn row_keys(&mut self, ctx: &Context) -> bool {
        let Page::Form(f) = &mut self.page else { return false };
        let (i, s) = (&self.i, &mut self.rows);
        let of = if let Value::Obj(o) = f.object() { Rc::as_ptr(o) as usize } else { 0 };
        if s.of != of { *s = Rows { of, ..Rows::default() } }
        if s.at.is_some_and(|(t, r)| f.tabs.get(t).is_none_or(|t| r >= t.rows.len())) { s.at = None; s.picks.clear() }
        const NO: Modifiers = Modifiers::NONE;
        let hit = |m, k| struck(ctx, m, k);
        let focus = ctx.memory(|m| m.focused());
        let was = s.here.take();
        let here = was.filter(|h| focus == Some(plain_id(h.0, h.1)));
        if let Some((Some(at), k)) = here { if s.at != Some(at) { s.picks.clear() } s.at = Some(at); s.col = k }
        if hit(Modifiers::SHIFT, Key::Insert) { ctx.send_viewport_cmd(ViewportCommand::RequestPaste) }
        if hit(Modifiers::COMMAND, Key::Insert) { ctx.input_mut(|k| k.events.push(Event::Copy)) }
        if hit(Modifiers::SHIFT, Key::F10) { s.menu = true }
        if let Some((at, k)) = here { for (m, key, c) in [(Modifiers::SHIFT, Key::F4, "clear"), (CTRL_SHIFT, Key::F4, "open"), (NO, Key::F8, "create")] { if hit(m, key) { self.do_rows(ctx, Do::Field(at, k, c)); return true } } }
        for (m, k, c) in [(NO, Key::Insert, "add"), (NO, Key::F9, "copy"), (CTRL_SHIFT, Key::ArrowUp, "moveup"), (CTRL_SHIFT, Key::ArrowDown, "movedown")] { if !f.tabs.is_empty() && hit(m, k) { self.do_rows(ctx, Do::Row(c)); return true } }
        // a paste of several cells
        if let Some(t) = ctx.input(|k| k.events.iter().find_map(|e| if let Event::Paste(t) = e { Some(t.clone()) } else { None })) {
            let bare = t.trim_end_matches(['\r', '\n']).to_string();
            let many = bare.contains(['\t', '\n']);
            let to = match here { Some((Some(at), k)) if many => Some((at, k)), None if focus.is_none() => s.at.map(|a| (a, s.col)), _ => None };
            if let Some(((t, r), k)) = to {
                let _ = i;
                ctx.input_mut(|k| k.events.retain(|e| !matches!(e, Event::Paste(_))));
                ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
                self.put_rows(t, r, k, grid(&bare));
                return true
            }
            if here.is_some() && !many && bare.len() < t.len() { ctx.input_mut(|k| for e in &mut k.events { if let Event::Paste(s) = e { *s = bare.clone() } }) }
        }
        if focus.is_some() { return false }
        if let (Some((Some(_), _)), true) = (was, ctx.input(|k| k.key_pressed(Key::Escape))) { return hit(NO, Key::Escape) }
        if s.back.is_some() && hit(Modifiers::COMMAND, Key::Z) {
            if let Some((t, rows, notes, changed)) = s.back.take() { f.tabs[t].rows = rows; f.notes = notes; f.changed = changed; s.picks.clear(); self.note = t!("Вставка отменена").into() }
            return true
        }
        let Some((t, r)) = s.at else { return false };
        let n = f.tabs[t].rows.len() as isize;
        const FAR: isize = isize::MAX / 2;
        for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 15), (Key::PageUp, -15), (Key::Home, -FAR), (Key::End, FAR)] {
            let more = hit(Modifiers::SHIFT, k);
            if !more && !hit(NO, k) { continue }
            let to = (r as isize).saturating_add(by).clamp(0, n - 1) as usize;
            s.stand(t, to, if more { Modifiers::SHIFT } else { NO });
            s.reveal = true;
            return true
        }
        if hit(NO, Key::F2) || hit(NO, Key::Enter) { self.focus = Some(plain_id(s.at, s.col)); return true }
        if hit(NO, Key::Delete) { self.do_rows(ctx, Do::Row("delete")); return true }
        if hit(Modifiers::COMMAND, Key::A) { self.do_rows(ctx, Do::Row("selectall")); return true }
        if ctx.input(|k| k.events.contains(&Event::Copy)) { self.do_rows(ctx, Do::Row("copytoclipboard")); return true }
        false
    }
    fn put_rows(&mut self, t: usize, r: usize, k: usize, rows: Vec<Vec<String>>) {
        let Page::Form(f) = &mut self.page else { return };
        if rows.is_empty() { return }
        let back = (t, f.tabs[t].rows.clone(), f.notes.clone(), f.changed);
        let n = rows.len();
        match put(&self.i, f, t, r, k, rows) { Ok(x) => { self.note = t!("{x}\nCtrl+Z вернёт как было", x); self.rows.back = Some(back); self.rows.stand(t, (r + n - 1).min(f.tabs[t].rows.len() - 1), Modifiers::NONE); self.rows.reveal = true } Err(x) => { f.tabs[t].rows = back.1; self.note = x } }
    }
    pub(super) fn do_rows(&mut self, ctx: &Context, d: Do) {
        let Page::Form(f) = &mut self.page else { return };
        let s = &mut self.rows;
        let c = match d {
            Do::Row(c) => c,
            Do::Field(at, k, c) => {
                let Some(x) = plain(f, at, k).cloned() else { return };
                let Some(y) = f.cell_mut(at, k) else { return };
                let one = if let [m] = x.ty.refs[..] { Some(m).filter(|m| self.i.cfg.objects[*m].kind != Kind::Enum) } else { None };
                let did = match (c, &y.edit, one) {
                    ("open", Edit::Pick(Some(c)), _) => Did::Open(c.meta, c.id),
                    ("choose", _, Some(m)) => Did::All(m),
                    ("create", e, Some(m)) if self.i.lets("insert", m) => Did::New(m, if let Edit::Lost(t) = e { t.clone() } else { String::new() }),
                    ("clear", ..) => { *y = cell(&self.i, &registr::db::default(&x.ty), &x); f.changed = true; f.relink(&self.i, at, k); Did::No }
                    ("copy", e, _) => { ctx.copy_text(text_of(e)); Did::No }
                    ("paste", ..) => { self.focus = Some(plain_id(at, k)); ctx.send_viewport_cmd(ViewportCommand::RequestPaste); Did::No }
                    _ => Did::No,
                };
                return self.away(Target::Plain(at, k), did)
            }
        };
        let (t, r) = s.at.unwrap_or((0, f.tabs[0].rows.len().saturating_sub(1)));
        let n = f.tabs[t].rows.len();
        let picks = if s.picks.len() > 1 { s.picks.clone() } else { vec![r] };
        let typing = ctx.memory(|m| m.focused().is_some());
        let mut all: Vec<usize> = (0..n).collect();
        if !matches!(c, "copytoclipboard" | "selectall" | "paste") { s.back = None }
        match c {
            "add" => { f.add_row(t); f.changed = true; s.stand(t, n, Modifiers::NONE); self.focus = Some(plain_id(s.at, 0)) }
            "copy" if n > 0 => { all.push(r); let k = s.col; order(f, t, &all); s.stand(t, n, Modifiers::NONE); self.focus = Some(plain_id(s.at, k)) }
            "delete" if n > 0 => { all.retain(|x| !picks.contains(x)); order(f, t, &all); s.picks.clear(); s.at = f.tabs[t].rows.len().checked_sub(1).map(|l| (t, r.min(l))); return }
            "moveup" | "movedown" => { let to = if c == "moveup" { r.checked_sub(1) } else { Some(r + 1).filter(|x| *x < n) }; let Some(to) = to else { return }; all.swap(r, to); order(f, t, &all); let k = s.col; s.stand(t, to, Modifiers::NONE); if typing { self.focus = Some(plain_id(s.at, k)) } }
            "selectall" => { s.at = Some((t, r)); s.picks = all; return }
            "copytoclipboard" if n > 0 => { let v: Vec<Vec<String>> = picks.iter().map(|r| f.tabs[t].rows[*r].iter().map(|c| text_of(&c.edit)).collect()).collect(); ctx.copy_text(ungrid(&v)); self.note = t!("Скопировано строк: {n}", n = v.len()); return }
            "paste" => { ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); ctx.send_viewport_cmd(ViewportCommand::RequestPaste); return }
            _ => return,
        }
        s.reveal = true
    }
}
/// Room for the icon of a row.
pub(super) const LEFT: f32 = 32.0;
/// Of a longer table the totals are counted from time to time, not in every frame.
const LONG: usize = 300;
type Sums = (std::time::Instant, usize, Vec<(usize, String)>);
impl Rows {
    /// The totals under a table: quantities small, the last sum large.
    pub(super) fn totals(&self, ui: &mut Ui, l: &Look, i: &Interp, f: &Form, n: usize) {
        let t = &f.tabs[n];
        if t.rows.is_empty() { return }
        let id = Id::unique(("table totals", n));
        let was = ui.data(|d| d.get_temp::<Sums>(id)).filter(|w| w.1 == t.rows.len() && t.rows.len() > LONG && w.0.elapsed().as_millis() < 400);
        let all = was.unwrap_or_else(|| {
            let of = |k: usize| t.rows.iter().filter_map(|r| if let Some(Value::Num(n)) = registr::ui::value(&r[k].edit, &t.fields[k]) { Some(n) } else { None }).sum();
            let v = t.fields.iter().enumerate().filter(|(_, x)| x.ty.num.is_some() && x.ty.count() == 1 && registr::feed::money(&x.name) && (x.title.is_empty() || registr::feed::money(&x.title))).map(|(k, x)| (k, cell(i, &Value::Num(of(k)), x))).map(|(k, c)| (k, text_of(&c.edit))).collect();
            (std::time::Instant::now(), t.rows.len(), v)
        });
        let big = all.2.iter().rposition(|x| crate::signs::named(&t.fields[x.0].name) == Some(icons::BANKNOTE));
        ui.data_mut(|d| d.insert_temp(id, all.clone()));
        if all.2.is_empty() { return }
        let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        let mut x = r.right() - 50.0;
        let mut put = |t: &str, font, c| { let g = ui.painter().layout_no_wrap(t.into(), font, c); x -= g.size().x; ui.painter().galley(pos2(x, r.bottom() - 6.0 - g.size().y), g, c); x -= 28.0 };
        let mut said = vec![];
        if let Some(b) = big { put(&all.2[b].1, look::bold(20.0), l.text); said.push(format!("{} {}", t.fields[all.2[b].0].label(), all.2[b].1)) }
        for (_, (k, v)) in all.2.iter().enumerate().rev().filter(|x| Some(x.0) != big) { let s = format!("{} {v}", t.fields[*k].label()); put(&s, look::sans(look::TEXT), l.muted); said.push(s) }
        e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, said.join(", ")));
    }
    fn stand(&mut self, t: usize, r: usize, m: Modifiers) {
        if self.at.is_none_or(|a| a.0 != t) || !m.shift && !m.command { self.picks.clear(); self.anchor = r } else if m.shift { let a = self.anchor; self.picks = (a.min(r)..=a.max(r)).collect() } else {
            if self.picks.is_empty() { self.picks.extend(self.at.map(|a| a.1)) }
            if let Some(k) = self.picks.iter().position(|x| *x == r) { self.picks.remove(k); } else { self.picks.push(r); self.picks.sort_unstable() }
            self.anchor = r;
        }
        self.at = Some((t, r))
    }
    /// The menu of a field or, with a row, of its row too.
    pub(super) fn context(&mut self, ui: &Ui, l: &Look, i: &Interp, f: &Form, r: &egui::Response, at: At, field: Option<usize>) -> Option<Do> {
        let asked = self.menu && match field { Some(k) => self.here == Some((at, k)), None => self.here.is_none() && self.at.is_some() && self.at == at };
        let by_key = r.id.with("by a key");
        if r.secondary_clicked() || asked { self.menu = false; if let Some((t, n)) = at { if !self.picks.contains(&n) { self.stand(t, n, Modifiers::NONE) } if let Some(k) = field { self.col = k } } ui.data_mut(|d| d.insert_temp(by_key, asked)); }
        if asked { Popup::open_id(ui.ctx(), Popup::default_response_id(r)) }
        let mut p = Popup::context_menu(r);
        if ui.data(|d| d.get_temp::<bool>(by_key)) == Some(true) { p = p.at_position(r.rect.left_bottom()) }
        p.show(|ui| {
            ui.set_width(300.0);
            let mut hit = None;
            if let Some((k, x)) = field.and_then(|k| Some((k, plain(f, at, k)?))) {
                let e = match at { None => f.cells.get(k), Some((t, r)) => f.tabs[t].rows.get(r).and_then(|r| r.get(k)) }.map(|c| &c.edit);
                let one = if let [m] = x.ty.refs[..] { Some(m).filter(|m| i.cfg.objects[*m].kind != Kind::Enum) } else { None };
                for (y, c, pic, t, key) in [(one.is_some(), "choose", icons::LIST, t!("Выбрать"), "F4"), (matches!(e, Some(Edit::Pick(Some(c))) if i.cfg.objects[c.meta].kind != Kind::Enum), "open", icons::LINK, t!("Открыть"), "Ctrl+Shift+F4"), (one.is_some_and(|m| i.lets("insert", m)), "create", icons::PLUS, t!("Создать новое"), "F8"), (!x.ty.boolean, "clear", icons::X, t!("Очистить"), "Shift+F4"), (at.is_none(), "copy", icons::COPY, t!("Копировать"), "Ctrl+C"), (at.is_none(), "paste", icons::CLIPBOARD_PASTE, t!("Вставить"), "Ctrl+V")] { if y && menu::item(ui, l, pic, t, key) { hit = Some(Do::Field(at, k, c)) } }
            }
            if at.is_some() { if let Some(c) = menu::standard(ui, l, &ROWS, field.is_some()) { hit = Some(Do::Row(c)) } }
            hit
        }).and_then(|r| r.inner)
    }
    pub(super) fn is_here(&mut self, ui: &Ui, at: At, k: usize) { if ui.memory(|m| m.has_focus(plain_id(at, k))) { self.here = Some((at, k)) } }
    /// The rows of a table that are seen; a field that is typed in stays drawn, else it would lose what is typed.
    pub(super) fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, f: &mut Form, n: usize, pic: &str, far: &mut Option<(At, usize, Did)>) -> Option<Do> {
        let fields = f.tabs[n].fields.clone();
        let count = f.tabs[n].rows.len();
        let mut todo = None;
        if count == 0 { return None }
        let names: Vec<(&str, bool)> = fields.iter().map(|x| (x.low.as_str(), x.ty.num.is_some())).collect();
        let cards = phone::is_phone(ui.ctx()).then(|| phone::order(&names));
        let high = cards.as_ref().map_or(HIGH, |order| phone::Card::high(order.len()));
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high * count as f32), Sense::hover());
        let w = (all.width() - LEFT - 32.0) / fields.len().max(1) as f32;
        let place = |row: usize| egui::Rect::from_min_size(pos2(all.left(), all.top() + high * row as f32), vec2(all.width(), high));
        let see = ui.clip_rect();
        let first = (((see.top() - all.top()) / high).floor().max(0.0) as usize).min(count);
        let last = (((see.bottom() - all.top()) / high).ceil().max(0.0) as usize + 1).min(count);
        if self.reveal { if let Some((_, r)) = self.at.filter(|a| a.0 == n) { ui.scroll_to_rect(place(r), None); self.reveal = false } }
        let typing = ui.memory(|m| m.focused().is_some());
        // Tab goes to the row after the last one that is seen
        let busy = self.at.filter(|a| a.0 == n && typing).map(|a| a.1);
        let near = busy.into_iter().flat_map(|r| r.saturating_sub(1)..(r + 2).min(count)).filter(|r| !(first..last).contains(r)).collect::<Vec<_>>();
        for row in near.iter().copied().filter(|r| *r < first).chain(first..last).chain(near.iter().copied().filter(|r| *r >= last)) {
            let r = place(row);
            let e = ui.interact(r, Id::unique(("row", n, row)), Sense::CLICK);
            let on = self.at == Some((n, row));
            if cards.is_none() && !typing && (on || self.picks.len() > 1 && self.at.is_some_and(|a| a.0 == n) && self.picks.contains(&row)) { ui.painter().rect_filled(r, 0.0, l.sel); }
            if cards.is_none() {
                look::rule(ui, r, l);
                look::icon(ui, pos2(r.left() + 17.0, r.center().y), pic, 16.0, l.muted);
            }
            if e.clicked() { let m = ui.input(|i| i.modifiers); ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); self.stand(n, row, m) }
            if let Some(x) = self.context(ui, l, i, f, &e, Some((n, row)), None) { todo = Some(x) }
            if let Some(order) = &cards {
                let card = phone::Card::new(r, order.len());
                card.draw(ui, l, !typing && on);
                for (place, k) in order.iter().copied().enumerate() {
                    let (x, at) = (&fields[k], Some((n, row)));
                    let mut c = card.field(place);
                    if place > 0 { card.caption(ui, l, place, &x.label()) }
                    if phone::is_amount(&x.low) {
                        let (by, rest) = phone::steps(ui, l, c, (row, k, "steps"));
                        c = rest;
                        if let Some(by) = by { if step(i, f, at, k, by) { self.stand(n, row, Modifiers::NONE) } }
                    }
                    let did = ui.scope_builder(egui::UiBuilder::new().max_rect(c).id_salt((row, k)), |ui| plain_field(ui, l, i, f, at, k, x, "")).inner;
                    if did == Did::Changed { self.back = None }
                    if !matches!(did, Did::No | Did::Changed) { *far = Some((at, k, did)) }
                    self.is_here(ui, at, k);
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(card.corner()).id_salt((row, "delete")), |ui| if icon_button(ui, l, icons::X, t!("Удалить строку"), false).clicked() { self.stand(n, row, Modifiers::NONE); todo = Some(Do::Row("delete")) });
                continue
            }
            for (k, x) in fields.iter().enumerate() {
                let at = Some((n, row));
                let c = egui::Rect::from_min_size(pos2(r.left() + LEFT + w * k as f32, r.top() + 4.0), vec2(w - 8.0, 32.0));
                let did = ui.scope_builder(egui::UiBuilder::new().max_rect(c).id_salt((row, k)), |ui| plain_field(ui, l, i, f, at, k, x, "")).inner;
                if did == Did::Changed { self.back = None }
                if !matches!(did, Did::No | Did::Changed) { *far = Some((at, k, did)) }
                self.is_here(ui, at, k);
                if let Some(e) = ui.ctx().read_response(plain_id(at, k)) { if let Some(x) = self.context(ui, l, i, f, &e, at, Some(k)) { todo = Some(x) } }
            }
            let c = egui::Rect::from_min_size(pos2(r.right() - 32.0, r.top() + 4.0), vec2(32.0, 32.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(c).id_salt((row, "delete")), |ui| if icon_button(ui, l, icons::X, t!("Удалить строку"), false).clicked() { self.stand(n, row, Modifiers::NONE); todo = Some(Do::Row("delete")) });
        }
        // fields were put by hand, what follows begins under the last row
        if cards.is_some() { ui.advance_cursor_after_rect(all); }
        todo
    }
    pub(super) fn begin(&mut self, n: usize, rows: usize) { self.stand(n, rows.saturating_sub(1), Modifiers::NONE) }
}
