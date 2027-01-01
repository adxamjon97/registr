//! Fields a person types in: a text, a number that reckons, a date with a calendar, a thing that is looked for in the base.
use crate::icons;
use crate::look::{bold, caption, icon, sans, Look, SMALL, TEXT};
use crate::project;
use eframe::egui::{self, pos2, vec2, Align2, Area, Color32, FontId, Id, Key, Margin, Modifiers, Order, Rect, Response, RichText, Sense, Stroke, Ui};
use registr::choice::{Wish, OFFER};
use registr::interp::Interp;
use registr::meta::{Field, Kind};
use registr::ui::{self, Cell, Choice, Edit};
use registr::value::{make_date, split_date, Value, DAY};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Ref = [u8; 16];
/// Things are looked for when typing has stopped for a moment.
const PAUSE: Duration = Duration::from_millis(150);
/// How many things chosen lately stand above the others.
const RECENT: usize = 5;

/// What the person did in a field.
#[derive(Clone, PartialEq, Debug)]
pub enum Did { No, Changed, /** To see the thing that is chosen. */ Open(usize, Ref), /** To choose in the whole list. */ All(usize), /** There is no such thing yet. */ New(usize, String) }
/// What a field may ask about its surroundings.
pub struct Around<'a> {
    pub hint: &'a str,
    /// Said under the field.
    pub note: Option<&'a str>,
    pub wish: &'a dyn Fn() -> Wish,
    /// The name of the field that must be filled first.
    pub first: &'a dyn Fn(&Wish) -> Option<String>,
    /// Another page may be opened from here.
    pub far: bool,
    pub stand: Stand,
    /// What it is about; a narrow field has no place for it.
    pub icon: &'static str,
    /// How the value is written while nobody types in the field; empty: as it is typed.
    pub looks: &'a str,
}
/// Where a field stands.
#[derive(Clone, Copy, PartialEq)]
pub enum Stand { /** In the card of an object, which is made here. */ Card, /** In a form of the configuration. */ Form, /** In a table: nothing is drawn under it, and it has no frame until it is wanted. */ Cell, /** In a line of settings: the same with a frame. */ Line }
impl Around<'_> {
    fn cell(&self) -> bool { matches!(self.stand, Stand::Cell | Stand::Line) }
    fn high(&self) -> f32 { if self.stand == Stand::Card { 36.0 } else { 32.0 } }
    fn round(&self) -> f32 { if self.cell() { 6.0 } else { 8.0 } }
    fn sign(&self, ui: &Ui) -> &'static str { if self.cell() || ui.available_width() < NARROW { "" } else { self.icon } }
    /// Room around the text of the field.
    fn margin(&self, ui: &Ui, buttons: usize) -> Margin { let y = if self.stand == Stand::Card { 9 } else { 7 }; Margin { left: if self.sign(ui).is_empty() { 10 } else { LEFT }, right: 10 + 26 * buttons as i8, top: y, bottom: y } }
}
/// The room of the icon, and the field that is too narrow for it.
pub const LEFT: i8 = 34;
pub const NARROW: f32 = 140.0;
pub fn leading(ui: &Ui, l: &Look, r: Rect, high: f32, pic: &str, hot: bool) { if !pic.is_empty() { icon(ui, pos2(r.left() + 19.0, r.top() + high / 2.0), pic, 17.0, if hot { l.acc } else { l.muted }) } }

// ---- things chosen lately
#[derive(Default)]
struct Lately { file: PathBuf, of: HashMap<Ref, Vec<Ref>> }
type Shared = Arc<Mutex<Lately>>;
fn hex(b: &Ref) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(t: &str) -> Option<Ref> { let mut r = [0; 16]; if t.len() != 32 || !t.is_ascii() { return None } for (k, x) in r.iter_mut().enumerate() { *x = u8::from_str_radix(&t[2 * k..2 * k + 2], 16).ok()? } Some(r) }
/// Things chosen by this user in this base are read from the file and kept there.
pub fn remember_in(ctx: &egui::Context, file: PathBuf) {
    let of = std::fs::read_to_string(&file).unwrap_or_default().lines().filter_map(|l| { let mut p = l.split(' ').map(unhex); Some((p.next()??, p.flatten().take(RECENT).collect())) }).collect();
    ctx.data_mut(|d| d.insert_temp::<Shared>(Id::unique("lately"), Arc::new(Mutex::new(Lately { file, of }))));
}
fn lately(ui: &Ui) -> Shared { ui.data_mut(|d| d.get_temp_mut_or_default::<Shared>(Id::unique("lately")).clone()) }
fn chosen(ui: &Ui, i: &Interp, c: &Choice) {
    let o = &i.cfg.objects[c.meta];
    if o.kind == Kind::Enum { return }
    let all = lately(ui);
    let Ok(mut all) = all.lock() else { return };
    let v = all.of.entry(o.uuid).or_default();
    if v.first() == Some(&c.id) { return }
    v.retain(|x| *x != c.id);
    v.insert(0, c.id);
    v.truncate(RECENT);
    if all.file.as_os_str().is_empty() { return }
    let t: String = all.of.iter().map(|(m, v)| format!("{} {}\n", hex(m), v.iter().map(hex).collect::<Vec<_>>().join(" "))).collect();
    // it is only a convenience: the work goes on without it
    if let Some(d) = all.file.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(&all.file, t);
}

// ---- the focus
/// Enter leads to the next field: the one drawn after this in the same pass takes the focus.
pub fn pass_focus(ui: &Ui) { let n = ui.ctx().cumulative_pass_nr(); ui.data_mut(|d| d.insert_temp(Id::unique("next field"), n)); }
fn focus_next(ui: &Ui, r: &Response) -> bool {
    let (at, n) = (Id::unique("next field"), ui.ctx().cumulative_pass_nr());
    let next = ui.data(|d| d.get_temp::<u64>(at)) == Some(n);
    if next { ui.data_mut(|d| d.remove_temp::<u64>(at)); r.request_focus() }
    next
}
/// Something hangs under a field: plain keys are for it.
pub fn busy(ctx: &egui::Context) -> bool { let n = ctx.cumulative_pass_nr(); ctx.data(|d| d.get_temp::<u64>(Id::unique("under a field"))).is_some_and(|x| n.saturating_sub(x) <= 2) }
/// Another form is seen: what was open or typed under a field was of the one before.
pub fn forget(ctx: &egui::Context) { egui::Popup::close_all(ctx); ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); ctx.data_mut(|d| { d.remove_by_type::<Seek>(); d.remove_by_type::<Month>() }) }
pub fn occupy(ctx: &egui::Context) { let n = ctx.cumulative_pass_nr(); ctx.data_mut(|d| d.insert_temp(Id::unique("under a field"), n)); }
/// Who comes by a key types over what is there, as in any table.
fn whole(ui: &Ui, r: &Response, id: Id, s: &str) {
    let came = focus_next(ui, r) || r.gained_focus() && ui.input(|k| k.key_pressed(Key::Tab));
    // the module may put its value there a moment later: it is taken whole, too
    let (at, was) = (id.with("whole"), ui.data(|d| d.get_temp::<String>(id.with("whole"))));
    if r.changed() || !came && !r.has_focus() { ui.data_mut(|d| d.remove_temp::<String>(at)); }
    else if came || was.is_some_and(|t| t != s) {
        ui.data_mut(|d| d.insert_temp(at, s.to_string()));
        if let Some(mut t) = egui::TextEdit::load_state(ui.ctx(), id) { t.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(s.chars().count())))); t.store(ui.ctx(), id) }
    }
}

// ---- what a field is drawn with
/// The line to type in, with room for buttons on the right.
#[allow(clippy::too_many_arguments)]
fn input(ui: &mut Ui, l: &Look, id: Id, s: &mut String, hint: &str, right: bool, buttons: usize, a: &Around) -> Response {
    let m = a.margin(ui, buttons);
    let field = ui.add(egui::TextEdit::singleline(s).id(id).hint_text(RichText::new(hint).color(l.muted)).desired_width(f32::INFINITY).margin(m).align(if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }));
    crate::keyboard::show_field(ui, &field);
    field
}
/// A small button inside the field; `n`: its place from the right.
fn small(ui: &Ui, l: &Look, r: Rect, id: Id, n: usize, pic: &str, tip: &str) -> bool {
    let c = Rect::from_center_size(pos2(r.right() - 16.0 - 26.0 * n as f32, r.center().y), vec2(24.0, 24.0));
    // it is reached by a key of its own, not by Tab
    let e = ui.interact(c, id.with(("button", pic)), Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
    if e.hovered() { ui.painter().rect_filled(c, 5.0, l.hover); }
    icon(ui, c.center(), pic, 16.0, if e.hovered() { l.text } else { l.muted });
    e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    e.on_hover_text(tip).clicked()
}
/// Something under the field, over the page. Gives its place.
fn under<T>(ui: &Ui, l: &Look, r: Rect, id: Id, width: f32, add: impl FnOnce(&mut Ui) -> T) -> (T, Rect) {
    let a = Area::new(id.with("under")).order(Order::Foreground).fixed_pos(r.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).fill(l.bg).inner_margin(4).show(ui, |ui| { ui.set_width(width); ui.spacing_mut().item_spacing.y = 0.0; add(ui) }).inner
    });
    (a.inner, a.response.rect)
}
/// The field is hovered or typed in: only then its buttons are seen.
fn awake(ui: &Ui, id: Id) -> bool { ui.memory(|m| m.has_focus(id)) || ui.ctx().read_response(id).is_some_and(|r| ui.rect_contains_pointer(r.rect)) }

/// The control for a value.
pub fn editor(ui: &mut Ui, l: &Look, i: &Interp, id: Id, x: &Field, c: &mut Cell, a: &Around) -> Did {
    let top = ui.cursor().min;
    let width = ui.available_width();
    let (sign, usual) = (a.sign(ui), ui.style().clone());
    {
        let v = ui.visuals_mut();
        if a.stand == Stand::Cell { v.widgets.inactive.bg_stroke = Stroke::NONE; v.text_edit_bg_color = Some(Color32::TRANSPARENT) }
        if !a.cell() { v.selection.stroke.width = 2.0; for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] { w.corner_radius = egui::CornerRadius::same(a.round() as u8) } }
    }
    let did = match &c.edit {
        Edit::Pick(_) | Edit::Lost(_) => pick(ui, l, i, id, x, c, a),
        Edit::Flag(_) => flag(ui, l, c, a),
        Edit::Text(_) if x.ty.date => date(ui, l, i, id, x, c, a),
        Edit::Text(_) => typed(ui, l, i, id, x, c, a),
    };
    ui.set_style(usual);
    if did == Did::Changed && !matches!(c.edit, Edit::Lost(_)) { c.bad = false }
    let r = Rect::from_min_size(top, vec2(width, a.high()));
    if !matches!(c.edit, Edit::Flag(_)) { leading(ui, l, r, a.high(), sign, ui.memory(|m| m.has_focus(id))) }
    let why = if c.bad { a.note.map(String::from).or_else(|| ui::trouble(&c.edit, x)) } else { a.note.map(String::from) };
    if c.bad { ui.painter().rect_stroke(r, a.round(), Stroke::new(2.0, l.err), egui::StrokeKind::Inside); }
    if let Some(t) = why {
        let mut t = t.chars();
        let t: String = t.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default() + t.as_str();
        if a.cell() { if ui.rect_contains_pointer(r) || c.bad && ui.memory(|m| m.has_focus(id)) && !busy(ui.ctx()) { tip(ui, l, r, id, &t, if c.bad { l.err } else { l.muted }) } }
        else { ui.add_space(2.0); ui.add(egui::Label::new(RichText::new(t).size(SMALL).color(if c.bad { l.err } else { l.muted })).truncate()); }
    }
    did
}
fn tip(ui: &Ui, l: &Look, r: Rect, id: Id, t: &str, c: Color32) {
    Area::new(id.with("tip")).order(Order::Tooltip).interactable(false).fixed_pos(r.left_bottom() + vec2(0.0, 2.0)).show(ui.ctx(), |ui| egui::Frame::popup(ui.style()).fill(l.bg).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| ui.label(RichText::new(t).size(SMALL).color(c))));
}
fn flag(ui: &mut Ui, l: &Look, c: &mut Cell, a: &Around) -> Did {
    let Edit::Flag(b) = &mut c.edit else { return Did::No };
    // with words of its own it stands under its column, without them in the middle of a cell
    if if a.stand == Stand::Card { crate::look::switch(ui, l, b, a.icon, a.hint) } else { crate::look::check(ui, l, b, a.hint, l.text) }.changed() { Did::Changed } else { Did::No }
}
/// What was typed is shown as the field shows it, or it is said what is wrong.
fn neat(i: &Interp, x: &Field, c: &mut Cell) {
    c.bad = ui::trouble(&c.edit, x).is_some();
    if c.bad || !(x.ty.num.is_some() || x.ty.date) { return }
    if let Some(v) = ui::value(&c.edit, x) { c.edit = ui::cell(i, &v, x).edit }
}
fn typed(ui: &mut Ui, l: &Look, i: &Interp, id: Id, x: &Field, c: &mut Cell, a: &Around) -> Did {
    let Edit::Text(s) = &mut c.edit else { return Did::No };
    let mask = x.rule.as_ref().map_or("", |r| &r.mask);
    let is = |f: fn(&registr::choice::Rule) -> Option<bool>| x.rule.as_ref().and_then(|r| f(r)) == Some(true);
    if is(|r| r.multi) && !a.cell() && x.ty.str.is_some() {
        let r = ui.add(egui::TextEdit::multiline(s).id(id).desired_rows(3).desired_width(f32::INFINITY).margin(a.margin(ui, 0)));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, x.label()));
        return if r.changed() { Did::Changed } else { Did::No }
    }
    let r = if is(|r| r.secret) { ui.add(egui::TextEdit::singleline(s).id(id).password(true).desired_width(f32::INFINITY).margin(a.margin(ui, 0))) } else { input(ui, l, id, s, if a.hint.is_empty() { mask } else { a.hint }, x.ty.num.is_some(), 0, a) };
    crate::keyboard::show_field(ui, &r);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, x.label()));
    if r.changed() && !mask.is_empty() {
        let t = ui::masked(mask, s);
        if t != *s {
            let was = std::mem::replace(s, t);
            // the cursor stays after the same sign
            if let Some(mut t) = egui::TextEdit::load_state(ui.ctx(), id) { let at = t.cursor.char_range().map_or(usize::MAX, |c| c.primary.index.into()); let n = ui::masked(mask, &was.chars().take(at).collect::<String>()).chars().count(); t.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(n)))); t.store(ui.ctx(), id) }
        }
    }
    whole(ui, &r, id, s);
    if r.has_focus() { if let Some(t) = ui::reckoned(s, x) { tip(ui, l, r.rect, id, &format!("= {t}"), l.muted) } }
    if r.lost_focus() {
        if ui.input(|k| k.key_pressed(Key::Enter) && k.modifiers.is_none()) { pass_focus(ui) }
        neat(i, x, c);
    }
    if r.changed() { Did::Changed } else { Did::No }
}

// ---- a date
#[derive(Clone, Default)]
struct Month { open: bool, at: i64, area: Option<Rect> }
fn moved(d: i64, by: i64) -> i64 { let (y, m, ..) = split_date(d); let n = y as i64 * 12 + m as i64 - 1 + by; make_date(n.div_euclid(12) as _, (n.rem_euclid(12) + 1) as _, 1, 0, 0, 0) }
fn date(ui: &mut Ui, l: &Look, i: &Interp, id: Id, x: &Field, c: &mut Cell, a: &Around) -> Did {
    let at = id.with("month");
    let mut s: Month = ui.data(|d| d.get_temp(at)).unwrap_or_default();
    let has = ui.memory(|m| m.has_focus(id));
    let hit = |k| has && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    let part = ui::part(x);
    let days = part != "Time";
    let mut turn = days && hit(Key::F4);
    let shut = s.open && hit(Key::Escape);
    if shut { s.open = false }
    let seen = days && (awake(ui, id) || s.open);
    let quiet = days && !a.sign(ui).is_empty();
    let down = if quiet { icons::CHEVRON_DOWN } else { icons::CALENDAR };
    let value = ui::value(&c.edit, x).and_then(|v| if let Value::Date(d) = v { Some(d) } else { None }).unwrap_or(0);
    let Edit::Text(t) = &mut c.edit else { return Did::No };
    let mut idle = a.looks.to_string();
    let t = if has || s.open || idle.is_empty() || value == 0 { t } else { &mut idle };
    let r = input(ui, l, id, t, if a.hint.is_empty() { if days { t!("дд.мм.гггг") } else { t!("чч:мм") } } else { a.hint }, false, (seen || quiet) as usize, a);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, x.label()));
    whole(ui, &r, id, t);
    // Esc is for the calendar only: the typing goes on
    if shut { r.request_focus() }
    if seen { turn |= small(ui, l, r.rect, id, 0, down, t!("Календарь F4")) } else if quiet { icon(ui, pos2(r.rect.right() - 16.0, r.rect.center().y), down, 16.0, l.muted) }
    let now = registr::value::now();
    if turn { s.open = !s.open; s.at = moved(if value == 0 { now } else { value }, 0); r.request_focus() }
    let mut did = if r.changed() { Did::Changed } else { Did::No };
    // what the words mean is seen before it is taken
    if r.has_focus() && !s.open && value != 0 && !t.trim().is_empty() { let as_is = ui::cell(i, &Value::Date(value), x); if let Edit::Text(y) = as_is.edit { if y != *t && !y.starts_with(t.trim()) { tip(ui, l, r.rect, id, &format!("= {y}"), l.muted) } } }
    let mut day = None;
    if s.open {
        occupy(ui.ctx());
        let (_, place) = under(ui, l, r.rect, id, 244.0, |ui| {
            let (y, m, ..) = split_date(s.at);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(registr::report::month(y as _, m as _)).font(bold(TEXT)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::look::icon_button(ui, l, icons::CHEVRON_RIGHT, t!("Следующий месяц"), false).clicked() { s.at = moved(s.at, 1) }
                    if crate::look::icon_button(ui, l, icons::CHEVRON_LEFT, t!("Предыдущий месяц"), false).clicked() { s.at = moved(s.at, -1) }
                });
            });
            // the week begins on Monday; 01.01.0001 was one
            let first = s.at - s.at.div_euclid(DAY).rem_euclid(7) * DAY;
            let (g, _) = ui.allocate_exact_size(vec2(244.0, 7.0 * 30.0), Sense::hover());
            let cell = |col: usize, row: usize| Rect::from_min_size(g.min + vec2(10.0 + 32.0 * col as f32, 30.0 * row as f32), vec2(32.0, 28.0));
            let write = |ui: &Ui, r: Rect, t: &str, f: FontId, c: Color32| { ui.painter().text(r.center(), Align2::CENTER_CENTER, t, f, c); };
            for (n, w) in registr::tr::lang().short_days.iter().enumerate() { write(ui, cell(n, 0), w, sans(SMALL), l.muted) }
            for n in 0..42usize {
                let d = first + n as i64 * DAY;
                let (_, dm, dd, ..) = split_date(d);
                let r = cell(n % 7, 1 + n / 7);
                let e = ui.interact(r, id.with(("day", n)), Sense::CLICK);
                let on = value != 0 && value.div_euclid(DAY) == d.div_euclid(DAY);
                if on { ui.painter().rect_filled(r, 6.0, l.main); } else if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                if now.div_euclid(DAY) == d.div_euclid(DAY) && !on { ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, l.acc), egui::StrokeKind::Inside); }
                write(ui, r, &dd.to_string(), if on { bold(TEXT) } else { sans(TEXT) }, if on { Color32::WHITE } else if dm == m { l.text } else { l.muted });
                if e.clicked() { day = Some(d) }
            }
            ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, t!("Можно набрать: «сегодня», «25», «+3»")) });
            ui.add_space(6.0);
        });
        s.area = Some(place);
    }
    // the time stays when another day is taken
    if let Some(d) = day { let v = Value::Date(d + value.rem_euclid(DAY)); c.edit = ui::cell(i, &v, x).edit; s.open = false; did = Did::Changed; r.request_focus() }
    else if r.lost_focus() {
        if s.open && s.area.is_some_and(|a| ui.input(|i| i.pointer.interact_pos().is_some_and(|p| a.contains(p)))) { r.request_focus() } else {
            if ui.input(|k| k.key_pressed(Key::Enter) && k.modifiers.is_none()) { pass_focus(ui) }
            s.open = false;
            neat(i, x, c);
        }
    }
    ui.data_mut(|d| d.insert_temp(at, s));
    did
}

// ---- a thing
#[derive(Clone, Default)]
struct Seek { open: bool, was: Option<Choice>, since: Option<Instant>, /** What `found` is for. */ find: Option<String>, found: Arc<Vec<Choice>>, /** So many of them were chosen lately. */ recent: usize, at: usize, area: Option<Rect>, first: Option<String>, closed: bool }
fn look_for(ui: &Ui, i: &Interp, a: &Around, s: &mut Seek, find: &str) {
    let w = (a.wish)();
    (s.find, s.since, s.at, s.recent, s.closed) = (Some(find.into()), None, 0, 0, w.closed);
    s.first = w.first.is_some().then(|| (a.first)(&w)).flatten();
    if s.first.is_some() { s.found = Arc::default(); return }
    let mut v: Vec<Choice> = vec![];
    if find.is_empty() {
        let all = lately(ui);
        if let Ok(all) = all.lock() {
            for m in &w.metas { for id in all.of.get(&i.cfg.objects[*m].uuid).into_iter().flatten() {
                let r = Value::Ref(*m, *id);
                // one that is deleted has no name
                if let (true, Ok(text)) = (i.suits(&w, &r), i.text(&r)) { if !text.is_empty() && !text.starts_with('<') { v.push(Choice { meta: *m, id: *id, text }) } }
            } }
        }
        v.truncate(RECENT);
        s.recent = v.len();
    }
    let more = i.offer(&w, find, OFFER).unwrap_or_default();
    v.extend(more.into_iter().filter(|c| !v[..s.recent].contains(c)).collect::<Vec<_>>());
    s.found = Arc::new(v);
}
/// The text with the part that was looked for in colour.
fn marked(l: &Look, t: &str, find: &str) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    let plain = egui::TextFormat { font_id: sans(TEXT), color: l.text, ..Default::default() };
    let (low, f) = (t.to_lowercase(), find.trim().to_lowercase());
    // letters whose small form is of another length are rare: the text is then of one colour
    match low.find(&f).filter(|_| !f.is_empty() && low.len() == t.len() && t.is_char_boundary(low.find(&f).unwrap_or(0) + f.len())) {
        Some(k) => { j.append(&t[..k], 0.0, plain.clone()); j.append(&t[k..k + f.len()], 0.0, egui::TextFormat { font_id: bold(TEXT), color: l.acc, ..Default::default() }); j.append(&t[k + f.len()..], 0.0, plain) }
        None => j.append(t, 0.0, plain),
    }
    j.wrap = egui::text::TextWrapping::truncate_at_width(f32::INFINITY);
    j
}
fn pick(ui: &mut Ui, l: &Look, i: &Interp, id: Id, x: &Field, c: &mut Cell, a: &Around) -> Did {
    let at = id.with("seek");
    let mut s: Seek = ui.data(|d| d.get_temp(at)).unwrap_or_default();
    let has = ui.memory(|m| m.has_focus(id));
    let hit = |k| has && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    let plural = |m: &usize| i.cfg.objects[*m].kind != Kind::Enum;
    let far: Vec<usize> = if a.far { x.ty.refs.iter().copied().filter(|m| plural(m) && i.lets("view", *m)).take(4).collect() } else { vec![] };
    let (mut enter, mut close, mut did) = (false, false, Did::No);
    if s.open {
        let n = s.found.len().max(1);
        if hit(Key::ArrowDown) { s.at = (s.at + 1) % n }
        if hit(Key::ArrowUp) { s.at = (s.at + n - 1) % n }
        (enter, close) = (hit(Key::Enter), hit(Key::Escape));
    } else if hit(Key::ArrowDown) { s.open = true; s.find = None }
    if let ([m], true) = (&far[..], has && !far.is_empty()) { if hit(Key::F4) { did = Did::All(*m) } }
    let mut t = match &c.edit { Edit::Pick(Some(c)) => c.text.clone(), Edit::Lost(t) => t.clone(), _ => String::new() };
    let (full, wide) = (!t.is_empty(), ui.available_width() > 150.0);
    let seen = awake(ui, id) || s.open;
    let quiet = !a.sign(ui).is_empty();
    let eye = wide && a.far && matches!(&c.edit, Edit::Pick(Some(c)) if plural(&c.meta));
    let r = input(ui, l, id, &mut t, if a.hint.is_empty() { t!("Выберите") } else { a.hint }, false, if seen { 1 + (full && wide) as usize + eye as usize } else { quiet as usize }, a);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, x.label()));
    whole(ui, &r, id, &t);
    if r.changed() {
        if let Edit::Pick(p) = &c.edit { s.was = p.clone() }
        c.edit = if t.trim().is_empty() { Edit::Pick(None) } else { Edit::Lost(t.clone()) };
        c.bad = false;
        (s.open, s.since) = (true, Some(Instant::now()));
        did = Did::Changed;
    }
    if r.clicked() && !s.open { s.open = true; s.find = None }
    if !seen && quiet { icon(ui, pos2(r.rect.right() - 16.0, r.rect.center().y), icons::CHEVRON_DOWN, 16.0, l.muted) }
    if seen {
        if small(ui, l, r.rect, id, 0, icons::CHEVRON_DOWN, t!("Выбрать ↓")) { s.open = !s.open; s.find = None; r.request_focus() }
        if full && wide && small(ui, l, r.rect, id, 1, icons::X, t!("Очистить")) { c.edit = Edit::Pick(None); s = Seek::default(); did = Did::Changed; r.request_focus() }
        if eye && small(ui, l, r.rect, id, 2, icons::LINK, t!("Открыть")) { if let Edit::Pick(Some(c)) = &c.edit { did = Did::Open(c.meta, c.id) } }
    }
    let find = if let Edit::Lost(t) = &c.edit { t.trim().to_string() } else { String::new() };
    let mut taken = None;
    if s.open {
        occupy(ui.ctx());
        if s.find.as_deref() != Some(&find) {
            if find.is_empty() || enter || s.since.is_none_or(|x| x.elapsed() >= PAUSE) { look_for(ui, i, a, &mut s, &find) } else { ui.ctx().request_repaint_after(PAUSE) }
        }
        if enter { taken = s.found.get(s.at).cloned(); if taken.is_none() && find.is_empty() { s.open = false; pass_focus(ui) } }
        if close { r.request_focus(); s.open = false; if matches!(c.edit, Edit::Lost(_)) { c.edit = Edit::Pick(s.was.take()); c.bad = false; did = Did::Changed } }
    }
    if s.open && taken.is_none() {
        let looking = s.find.as_deref() != Some(&find);
        let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
        let ((), place) = under(ui, l, r.rect, id, r.rect.width().clamp(270.0, 480.0) - 8.0, |ui| {
            if let Some(f) = &s.first { ui.add_space(6.0); ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(t!("Сначала выберите «{f}»", f)).color(l.muted)) }); ui.add_space(6.0) }
            else if s.found.is_empty() { ui.add_space(6.0); ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(if looking { t!("Поиск…") } else if find.is_empty() { t!("Список пуст") } else { t!("Ничего не найдено") }).color(l.muted)) }); ui.add_space(6.0) }
            let found = s.found.clone();
            egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| for (n, o) in found.iter().enumerate() {
                if n == 0 && s.recent > 0 { ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, t!("Недавние")) }); }
                if n == s.recent && n > 0 { ui.separator(); }
                let (q, e) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::CLICK);
                if e.hovered() && moved { s.at = n }
                if n == s.at { ui.painter().rect_filled(q, 6.0, l.sel); if enter || has && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp)) { ui.scroll_to_rect(q, None) } }
                let mut left = q.left() + 8.0;
                if plural(&o.meta) { icon(ui, pos2(left + 8.0, q.center().y), project::icon(i.cfg.objects[o.meta].kind), 16.0, l.muted); left += 26.0 }
                let mut j = marked(l, &o.text, &find);
                j.wrap = egui::text::TextWrapping::truncate_at_width(q.right() - left - 8.0);
                let g = ui.painter().layout_job(j);
                ui.painter().galley(pos2(left, q.center().y - g.size().y / 2.0), g, l.text);
                e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &o.text));
                if e.clicked() { taken = Some(o.clone()) }
            });
            if far.is_empty() { return }
            ui.separator();
            for m in &far {
                let name = if far.len() > 1 { format!(": {}", ui::title(i, *m)) } else { String::new() };
                if !s.closed && s.first.is_none() && i.lets("insert", *m) && crate::look::line(ui, l, crate::look::Line { icon: icons::PLUS, label: &if find.is_empty() { t!("Создать{name}", name) } else { t!("Создать «{find}»{name}", find, name) }, ..Default::default() }).clicked() { did = Did::New(*m, find.clone()) }
                if crate::look::line(ui, l, crate::look::Line { icon: icons::LIST, label: &t!("Показать все{name}", name), note: if far.len() == 1 { "F4" } else { "" }, ..Default::default() }).clicked() { did = Did::All(*m) }
            }
        });
        s.area = Some(place);
    }
    if let Some(o) = taken {
        chosen(ui, i, &o);
        c.edit = Edit::Pick(Some(o));
        c.bad = false;
        s = Seek::default();
        did = Did::Changed;
        if enter { r.surrender_focus(); pass_focus(ui) } else { r.request_focus() }
    } else if matches!(did, Did::All(_) | Did::New(..) | Did::Open(..)) {
        if matches!(c.edit, Edit::Lost(_)) { c.edit = Edit::Pick(s.was.take()) }
        s = Seek::default();
    } else if r.lost_focus() {
        if s.open && s.area.is_some_and(|a| ui.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| a.contains(p)))) { r.request_focus() } else {
            if ui.input(|k| k.key_pressed(Key::Enter) && k.modifiers.is_none()) { pass_focus(ui) }
            if !find.is_empty() { match i.meant(&(a.wish)(), &find) { Some(o) => { chosen(ui, i, &o); c.edit = Edit::Pick(Some(o)); c.bad = false; did = Did::Changed } None => c.bad = true } }
            s = Seek::default();
        }
    }
    ui.data_mut(|d| d.insert_temp(at, s));
    did
}
