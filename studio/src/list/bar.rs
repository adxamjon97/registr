//! What stands around the rows of a list: filters above them, totals under them, the column of the person and the menu of a heading.
//! The mockup is `docs/royxat-2.html`.
use super::*;
use look::{Line, line};
use registr::choice::{OFFER, Wish};
use registr::feed::{Calc, Counter, OPS, Tally};
use registr::ui::Choice;
use std::time::Instant;

/// Filters by a flag and by a reference that stand in the bar at once; the others are under «Отбор».
pub const FLAGS: usize = 4;
pub const REFS: usize = 3;
pub const TOTAL: f32 = 40.0;

/// What is known of all the rows, and what the person is doing above them.
#[derive(Default)]
pub(super) struct Bar {
    pub tally: Option<Tally>, /** The rows have changed since it was counted. */ pub owed: bool, /** The last column has just come and must be seen. */ pub end: bool, counter: Option<Counter>,
    /** Filters taken from the menu. */ added: Vec<usize>,
    offers: Offers, maker: Maker,
}
impl Bar { pub fn fresh() -> Bar { Bar { owed: true, ..Default::default() } } }

/// Values offered for a column of references: which column, for what text, since when it is typed.
#[derive(Default)]
pub struct Offers { offer: Option<(usize, String, Vec<Choice>)>, typed: (String, Option<Instant>) }
/// The column that is being made of two others and where its dialog hangs.
#[derive(Default)]
pub struct Maker { making: Option<(Calc, egui::Pos2, bool)> }
/// A column that may be counted with.
pub struct Number { pub low: String, pub label: String, pub digits: u32 }
/// What was chosen in the menu of a heading. `Make`: the dialog of the column hangs there.
pub enum Head { Sort(bool), Sum(bool), Make(egui::Pos2), Drop }

/// One of a few in a frame with its name before them; what was pressed. `acts`: it leaves some rows out.
pub fn segment(ui: &mut Ui, l: &Look, id: Id, name: &str, all: &[(&str, &str)], on: usize, acts: bool) -> Option<usize> {
    let lay = |t: &str, f, c| ui.painter().layout_no_wrap(t.into(), f, c);
    let head = lay(name, sans(13.0), l.muted);
    let left = if name.is_empty() { 3.0 } else { head.size().x + 16.0 };
    let wide: Vec<f32> = all.iter().map(|(pic, t)| lay(t, bold(13.0), l.text).size().x + 18.0 + if pic.is_empty() { 0.0 } else { 21.0 }).collect();
    let (r, _) = ui.allocate_exact_size(vec2(left + wide.iter().sum::<f32>() + 2.0 * (all.len() - 1) as f32 + 3.0, 32.0), Sense::hover());
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, if acts { l.acc } else { l.line }), egui::StrokeKind::Inside);
    if !name.is_empty() { ui.painter().galley(pos2(r.left() + 10.0, r.center().y - head.size().y / 2.0), head, l.muted); }
    let (mut x, mut hit) = (r.left() + left, None);
    for (n, ((pic, t), w)) in all.iter().zip(&wide).enumerate() {
        let b = egui::Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(*w, 26.0));
        x += w + 2.0;
        let e = ui.interact(b, id.with(n), Sense::click());
        if n == on || e.hovered() { ui.painter().rect_filled(b, 5.0, if n == on { l.sel } else { l.hover }); }
        let c = if n == on || e.hovered() { l.text } else { l.muted };
        let mut at = b.left() + 9.0;
        if !pic.is_empty() { icon(ui, pos2(at + 7.5, b.center().y), pic, 15.0, c); at += 21.0 }
        text(ui, pos2(at, b.center().y), t, if n == on { bold(13.0) } else { sans(13.0) }, c, *w);
        if e.has_focus() { ui.painter().rect_stroke(b, 5.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
        let said = if name.is_empty() { t.to_string() } else { format!("{name}: {t}") };
        e.widget_info(move || egui::WidgetInfo::selected(egui::Role::RadioButton, true, n == on, &said));
        if e.clicked() && n != on { hit = Some(n) }
    }
    hit
}
/// A button that opens values to choose from.
pub fn opener(ui: &mut Ui, l: &Look, pic: &str, t: &str, acts: bool, name: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t.into(), if acts { bold(13.0) } else { sans(13.0) }, l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x.min(220.0) + 62.0, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if e.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, if acts || e.has_focus() { l.acc } else { l.line }), egui::StrokeKind::Inside);
    icon(ui, pos2(r.left() + 18.0, r.center().y), pic, 16.0, l.muted);
    text(ui, pos2(r.left() + 32.0, r.center().y), t, if acts { bold(13.0) } else { sans(13.0) }, l.text, 220.0);
    icon(ui, pos2(r.right() - 15.0, r.center().y), icons::CHEVRON_DOWN, 15.0, l.muted);
    let n = name.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n));
    e
}
pub fn quiet(ui: &mut Ui, l: &Look, t: &str) -> bool {
    let g = ui.painter().layout_no_wrap(t.into(), sans(13.0), l.muted);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 32.0), Sense::click());
    if e.hovered() || e.has_focus() { ui.painter().rect_filled(r.shrink2(vec2(0.0, 2.0)), 6.0, l.hover); }
    ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, l.muted);
    let n = t.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    e.clicked()
}

/// The search of a heading is an icon until something is typed.
pub(super) fn search(ui: &mut Ui, l: &Look, find: &mut String) {
    let id = Id::unique("find");
    if !find.is_empty() || ui.memory(|m| m.has_focus(id)) { return look::search(ui, l, find) }
    if icon_button(ui, l, icons::SEARCH, t!("Найти, Ctrl+F"), false).clicked() { ui.memory_mut(|m| m.request_focus(id)) }
}

/// Another period: this one, or so many steps from the one that is seen.
pub enum Go { To(Option<Span>), By(i64) }
pub fn period(ui: &mut Ui, l: &Look, id: Id, span: Option<Span>, dates: &mut [String; 2]) -> Option<Go> {
    let t = span.map_or(t!("Всё время").into(), |s| s.text());
    let g = ui.painter().layout_no_wrap(t, sans(TEXT), l.text);
    let wide = g.size().x;
    let (r, _) = ui.allocate_exact_size(vec2(wide + 74.0, 32.0), Sense::hover());
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, if span.is_some() { l.acc } else { l.line }), egui::StrokeKind::Inside);
    let part = |ui: &Ui, x: f32, w: f32, n: &str| { let c = egui::Rect::from_min_size(pos2(r.left() + x, r.top() + 2.0), vec2(w, 28.0)); let e = ui.interact(c, id.with(n), Sense::click()); if e.hovered() || e.has_focus() { ui.painter().rect_filled(c, 5.0, l.hover); } let t = n.to_string(); e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &t)); (c, e) };
    let (a, back) = part(ui, 2.0, 28.0, t!("Предыдущий период Alt+←"));
    icon(ui, a.center(), icons::CHEVRON_LEFT, 17.0, l.muted);
    let (m, b) = part(ui, 31.0, wide + 12.0, t!("Период"));
    ui.painter().galley(pos2(m.left() + 6.0, m.center().y - g.size().y / 2.0), g, l.text);
    let (z, next) = part(ui, wide + 44.0, 28.0, t!("Следующий период Alt+→"));
    icon(ui, z.center(), icons::CHEVRON_RIGHT, 17.0, l.muted);
    let mut new = None;
    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { new = roll::periods(ui, l, span, dates, true); if new.is_some() { ui.close() } });
    let mut go = new.map(Go::To);
    if back.on_hover_text(t!("Предыдущий период Alt+←")).clicked() { go = Some(Go::By(-1)) }
    if next.on_hover_text(t!("Следующий период Alt+→")).clicked() { go = Some(Go::By(1)) }
    go
}

/// A filter without a control of its own; `true`: it is taken away.
pub fn chip(ui: &mut Ui, l: &Look, label: &str, t: &str) -> bool {
    let (a, t) = (format!("{label}: "), if t.trim().is_empty() { t!("пусто").to_string() } else { t.chars().take(40).collect() });
    let (a, t) = (ui.painter().layout_no_wrap(a, sans(13.0), l.text), ui.painter().layout_no_wrap(t, bold(13.0), l.text));
    let (r, e) = ui.allocate_exact_size(vec2(a.size().x + t.size().x + 38.0, 32.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, l.sel);
    let (x, y, w) = (r.left() + 10.0, r.center().y - a.size().y / 2.0, a.size().x);
    ui.painter().galley(pos2(x, y), a, l.text);
    ui.painter().galley(pos2(x + w, y), t, l.text);
    icon(ui, pos2(r.right() - 14.0, r.center().y), icons::X, 14.0, if e.hovered() { l.text } else { l.muted });
    e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Убрать отбор")));
    e.on_hover_text(t!("Убрать отбор")).clicked()
}
/// A button «Отбор» with the columns that have no control in the bar; the number of the one that was pressed.
pub fn more<'a>(ui: &mut Ui, l: &Look, all: impl Iterator<Item = (&'static str, String)>) -> Option<usize> {
    let b = opener(ui, l, icons::PLUS, t!("Отбор"), false, t!("Отбор"));
    let (mut hit, all) = (None, all.collect::<Vec<_>>());
    egui::Popup::menu(&b).width(260.0).show(|ui| egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| for (n, (pic, t)) in all.iter().enumerate() { if line(ui, l, Line { icon: pic, label: t, ..Default::default() }).clicked() { hit = Some(n); ui.close() } }));
    hit
}
impl Offers {
    /// A column of references: its button and the values under it. `now`: what is chosen. `Some(None)`: any value again.
    #[allow(clippy::type_complexity)]
    pub fn pick(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, (pic, label): (&'static str, &str), refs: &[usize], now: Option<&str>) -> Option<Option<(Value, String)>> {
        const PAUSE: std::time::Duration = std::time::Duration::from_millis(150);
        let now = now.map(|t| if t.trim().is_empty() { t!("пусто").to_string() } else { t.to_string() });
        let b = opener(ui, l, pic, now.as_deref().unwrap_or(label), now.is_some(), label);
        let b = if now.is_some() { b.on_hover_text(label) } else { b };
        let mut hit = None;
        if b.clicked() { *self = Offers::default() }
        egui::Popup::menu(&b).width(300.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let fresh = self.offer.as_ref().is_none_or(|o| o.0 != k);
            let e = look::field(ui, l, "filter-find", t!("Найти"), &mut self.typed.0);
            if fresh { e.request_focus() }
            if e.changed() { self.typed.1 = Some(Instant::now()) }
            let q = self.typed.0.trim().to_string();
            if fresh || self.offer.as_ref().is_some_and(|o| o.1 != q) {
                if fresh || self.typed.1.is_none_or(|t| t.elapsed() >= PAUSE) { let v = i.offer(&Wish { metas: refs.to_vec(), folders: Folders::Both, ..Wish::default() }, &q, OFFER).unwrap_or_default(); self.offer = Some((k, q, v)) } else { ui.ctx().request_repaint_after(PAUSE) }
            }
            ui.add_space(4.0);
            if now.is_some() && line(ui, l, Line { icon: icons::X, label: t!("Любое значение"), ..Default::default() }).clicked() { hit = Some(None); ui.close() }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                let found = self.offer.iter().flat_map(|o| &o.2);
                for c in found.clone() { if line(ui, l, Line { icon: pic, label: &c.text, on: now.as_ref() == Some(&c.text), ..Default::default() }).clicked() { hit = Some(Some((Value::Ref(c.meta, c.id), c.text.clone()))); ui.close() } }
                if found.count() == 0 { ui.add_space(6.0); ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(t!("Ничего не найдено")).color(l.muted)) }); ui.add_space(6.0) }
            });
        });
        hit
    }
}
/// The menu of a heading. `sort`: how the rows go by this column now. `adds`: whether it has a total; `None`: it cannot have one. `own`: it is the column of the person. `make`: such a column may be made here.
pub fn heading(ui: &mut Ui, l: &Look, sort: Option<bool>, adds: Option<bool>, own: bool, make: bool) -> Option<Head> {
    ui.set_width(260.0);
    let mut hit = None;
    for (down, pic, t) in [(false, icons::ARROW_UP_NARROW_WIDE, t!("По возрастанию")), (true, icons::ARROW_DOWN_WIDE_NARROW, t!("По убыванию"))] {
        if line(ui, l, Line { icon: pic, label: t, on: sort == Some(down), ..Default::default() }).clicked() { hit = Some(Head::Sort(down)); ui.close() }
    }
    if adds.is_some() || own || make { ui.separator(); }
    if let Some(on) = adds { if line(ui, l, Line { icon: icons::SIGMA, label: if on { t!("Не считать итог") } else { t!("Считать итог") }, ..Default::default() }).clicked() { hit = Some(Head::Sum(!on)); ui.close() } }
    let at = ui.min_rect().left_top();
    if (own || make) && line(ui, l, Line { icon: icons::CALCULATOR, label: if own { t!("Изменить расчёт") } else { t!("Колонка с расчётом") }, ..Default::default() }).clicked() { hit = Some(Head::Make(at)); ui.close() }
    if own && line(ui, l, Line { icon: icons::TRASH_2, label: t!("Убрать колонку"), ..Default::default() }).clicked() { hit = Some(Head::Drop); ui.close() }
    hit
}
impl Maker {
    /// The calculator of a list; it opens the dialog.
    pub fn button(&mut self, ui: &mut Ui, l: &Look, v: &[Number], now: Option<&Calc>) {
        if v.is_empty() { return }
        let b = icon_button(ui, l, icons::CALCULATOR, t!("Колонка с расчётом"), self.making.is_some());
        if b.clicked() { if self.making.take().is_none() { self.open(b.rect.left_bottom(), v, now) } }
    }
    pub fn open(&mut self, at: egui::Pos2, v: &[Number], now: Option<&Calc>) {
        let low = |n: usize| v.get(n.min(v.len().saturating_sub(1))).map(|f| f.low.clone()).unwrap_or_default();
        self.making = Some((now.cloned().unwrap_or_else(|| Calc { name: String::new(), a: low(0), op: '×', b: low(1) }), at, true))
    }
    /// The dialog of the column. `there`: it is in the list already. `sample`: two numbers of one row. `Some(None)`: it is taken away.
    pub fn dialog(&mut self, ctx: &egui::Context, l: &Look, i: &Interp, v: &[Number], there: bool, sample: &dyn Fn(&Calc) -> Option<(registr::Decimal, registr::Decimal)>) -> Option<Option<Calc>> {
        let (mut c, at, fresh) = self.making.take()?;
        crate::fields::occupy(ctx);
        let name = |low: &str| v.iter().find(|f| f.low == low).map(|f| f.label.clone()).unwrap_or_default();
        let digits = |low: &str| v.iter().find(|f| f.low == low).map_or(0, |f| f.digits);
        let (mut done, mut away) = (false, false);
        const WIDE: f32 = 360.0;
        let x = at.x.min(ctx.content_rect().right() - WIDE - 40.0);
        let a = egui::Area::new(Id::unique("calc")).order(egui::Order::Foreground).fixed_pos(pos2(x, at.y + 4.0)).constrain(true).show(ctx, |ui| egui::Frame::popup(ui.style()).fill(l.bg).inner_margin(14).show(ui, |ui| {
            ui.set_width(WIDE);
            ui.label(RichText::new(t!("Колонка с расчётом")).font(bold(15.0)));
            ui.add_space(8.0);
            caption(ui, l, t!("Название"));
            ui.add_space(2.0);
            let e = look::field(ui, l, "calc-name", t!("Расчёт"), &mut c.name);
            if fresh { e.request_focus() }
            done = e.lost_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            caption(ui, l, t!("Формула"));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let side = (WIDE - 56.0 - 16.0) / 2.0;
                let combo = |ui: &mut Ui, n: usize, to: &mut String| { let r = egui::ComboBox::from_id_salt(("calc", n)).width(side).truncate().selected_text(name(to)).show_ui(ui, |ui| for f in v { if ui.selectable_label(f.low == *to, &f.label).clicked() { *to = f.low.clone() } }); r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, if n == 0 { t!("Первая колонка") } else { t!("Вторая колонка") })) };
                combo(ui, 0, &mut c.a);
                let r = egui::ComboBox::from_id_salt("calc-op").width(56.0).selected_text(c.op.to_string()).show_ui(ui, |ui| for o in OPS { if ui.selectable_label(o == c.op, o.to_string()).clicked() { c.op = o } });
                r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t!("Действие")));
                combo(ui, 1, &mut c.b);
            });
            ui.add_space(12.0);
            // the first row that has both numbers shows what comes out
            let row = sample(&c);
            let (r, _) = ui.allocate_exact_size(vec2(WIDE, 36.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, l.hover);
            if let Some((a, b)) = row {
                let d = if matches!(c.op, '×' | '÷') { 2 } else { digits(&c.a).max(digits(&c.b)) };
                let show = |n| registr::ui::show(i, &Value::Num(n));
                let g = ui.painter().layout_no_wrap(format!("= {}", c.of(a, b, d).map(|n| show(n.normalize())).unwrap_or_default()), bold(13.0), l.text);
                text(ui, pos2(r.left() + 12.0, r.center().y), &format!("{} {} {}", show(a.normalize()), c.op, show(b.normalize())), sans(13.0), l.muted, r.width() - g.size().x - 36.0);
                ui.painter().galley(pos2(r.right() - 12.0 - g.size().x, r.center().y - g.size().y / 2.0), g, l.text);
            } else { text(ui, pos2(r.left() + 12.0, r.center().y), t!("Примера нет: в этих строках пусто"), sans(13.0), l.muted, r.width() - 24.0); }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                done |= main_button(ui, l, icons::CHECK, t!("Показать колонку"), "Enter").clicked();
                if there { away = plain_button(ui, l, "", t!("Убрать"), "").clicked() }
            });
        }));
        let outside = !fresh && !egui::Popup::is_any_open(ctx) && ctx.input(|k| k.pointer.any_pressed() && k.pointer.interact_pos().is_some_and(|p| !a.response.rect.contains(p)));
        let esc = ctx.input_mut(|k| k.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if done || away { return Some(done.then_some(c)) }
        if !outside && !esc { self.making = Some((c, at, false)) }
        None
    }
}

impl List {
    /// The filters are remembered for this user; where a thing is chosen for a field they are of the moment.
    pub(super) fn keep(&mut self, i: &Interp) { if self.choosing.is_none() { if let Err(x) = self.feed.keep(i, self.span) { self.note = Some(x) } } }
    /// Only rows with this value, or any.
    fn put(&mut self, i: &Interp, n: usize, v: Option<(Value, String)>) {
        self.feed.ask.only.retain(|o| o.field != n);
        if let Some(v) = v.as_ref().filter(|_| self.choosing.is_none()) { i.used_filter(Place::List(self.feed.meta), Part::Field(&self.feed.fields[n].name), &v.0); i.notice_filter(&self.feed.place_name(i), &self.feed.fields[n].low, &v.0) }
        if let Some((value, text)) = v { self.feed.ask.only.push(Only { field: n, value, text }) }
        self.ask(i);
        self.keep(i);
        self.look(i)
    }
    /// What may be said about the filters of this list.
    pub(super) fn look(&mut self, i: &Interp) {
        if self.choosing.is_some() || !self.feed.ask.find.is_empty() { return }
        let now: Vec<_> = self.feed.ask.only.iter().map(|o| (self.feed.fields[o.field].low.clone(), o.value.clone())).collect();
        self.hint.look(i, &self.feed.place_name(i), &|n| self.feed.type_of(n), &now)
    }
    pub(super) fn hint(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let feed = &self.feed;
        let r = self.hint.draw(ui, l, i, &|n| feed.fields.iter().find(|f| f.low == n).map(|f| f.label()).unwrap_or_default(), &|h| feed.ask.only.iter().any(|o| feed.fields[o.field].low == h.field && o.value.eq(&h.value)));
        match r {
            Ok(None) => return,
            Ok(Some(hint::Turn::On(h))) => self.feed.narrow(&h),
            Ok(Some(hint::Turn::Off(h))) => self.feed.ask.only.retain(|o| self.feed.fields[o.field].low != h.field),
            Err(x) => { self.note = Some(x); return }
        }
        self.ask(i);
        self.keep(i)
    }
    pub(super) fn reset(&mut self, i: &Interp) {
        self.feed.ask.only.clear();
        (self.feed.ask.posted, self.span) = (None, None);
        self.feed.ask.more.iter_mut().for_each(|c| c.on = false);
        self.bar.added.clear();
        self.period(i);
        self.look(i)
    }
    fn kinds(&self) -> (Vec<usize>, Vec<usize>) {
        let f = &self.feed.fields;
        let one = |k: &usize| f[*k].ty.count() == 1;
        ((0..f.len()).filter(one).filter(|k| f[*k].ty.boolean).collect(), (0..f.len()).filter(|k| !f[*k].ty.refs.is_empty() && !f[*k].ty.any).collect())
    }
    /// Filters above the rows.
    pub(super) fn filters(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let doc = self.doc(i);
        let (flags, refs) = self.kinds();
        // a filter that works is always seen
        let here = |s: &List, v: &[usize], most: usize| -> (Vec<usize>, Vec<usize>) { let n = |k: &usize| v.iter().position(|x| x == k).unwrap_or(0) < most || s.bar.added.contains(k) || s.feed.ask.only.iter().any(|o| o.field == *k); v.iter().copied().partition(n) };
        let ((flags, more), (refs, rest)) = (here(self, &flags, FLAGS), here(self, &refs, REFS));
        // values that have no control of their own came from the menu of a row
        let chips: Vec<usize> = (0..self.feed.ask.only.len()).filter(|k| { let o = &self.feed.ask.only[*k]; !(refs.contains(&o.field) || flags.contains(&o.field) && matches!(o.value, Value::Bool(_))) }).collect();
        let others = self.feed.others(i);
        let narrowed = self.span.is_some() || self.feed.ask.posted.is_some() || !self.feed.ask.only.is_empty() || !others.is_empty();
        if !doc && others.is_empty() && flags.is_empty() && refs.is_empty() && chips.is_empty() { return }
        let meta = self.feed.meta;
        let id = |n: &str, k: usize| Id::unique(("filter", meta, n, k));
        let (mut put, mut clear, mut posted, mut add, mut off) = (None, false, None, None, None);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
            ui.horizontal_wrapped(|ui| {
                if doc { self.period_box(ui, l, i) }
                if self.feed.posts {
                    // on a phone the words take the whole line
                    let sign = |picture: &'static str| if crate::phone::is_phone(ui.ctx()) { "" } else { picture };
                    let on = match self.feed.ask.posted { None => 0, Some(true) => 1, Some(false) => 2 };
                    if let Some(n) = segment(ui, l, id("posted", 0), "", &[("", t!("Все")), (sign(icons::CIRCLE_CHECK), t!("Проведён")), (sign(icons::CIRCLE_DASHED), t!("Не проведён"))], on, on > 0) { posted = Some([None, Some(true), Some(false)][n]) }
                }
                for k in &flags {
                    let on = self.feed.ask.only.iter().find(|o| o.field == *k).map_or(0, |o| if matches!(o.value, Value::Bool(true)) { 1 } else { 2 });
                    if let Some(n) = segment(ui, l, id("flag", *k), &self.feed.fields[*k].label(), &[("", t!("Все")), ("", t!("Да")), ("", t!("Нет"))], on, on > 0) { put = Some((*k, [None, Some((Value::Bool(true), t!("Да").to_string())), Some((Value::Bool(false), t!("Нет").to_string()))][n].clone())) }
                }
                for k in &refs {
                    let (f, now) = (&self.feed.fields[*k], self.feed.ask.only.iter().find(|o| o.field == *k).map(|o| o.text.as_str()));
                    if let Some(v) = self.bar.offers.pick(ui, l, i, *k, (signs::of(i, &f.name, &f.title, &f.ty), &f.label()), &f.ty.refs, now) { put = Some((*k, v)) }
                }
                if !more.is_empty() || !rest.is_empty() {
                    let all: Vec<usize> = more.iter().chain(&rest).copied().collect();
                    add = self::more(ui, l, all.iter().map(|k| { let f = &self.feed.fields[*k]; (signs::of(i, &f.name, &f.title, &f.ty), f.label()) })).map(|n| all[n]);
                }
                for k in chips { let o = &self.feed.ask.only[k]; if chip(ui, l, &self.feed.fields[o.field].label(), &o.text) { put = Some((self.feed.ask.only[k].field, None)) } }
                for (k, n, t) in &others { if chip(ui, l, n, t) { off = Some(*k) } }
                if narrowed { clear = quiet(ui, l, t!("Сбросить")) }
            });
        });
        ui.add_space(8.0);
        if let Some(k) = add { self.bar.added.push(k) }
        if let Some((k, v)) = put { self.put(i, k, v) }
        if let Some(p) = posted { self.feed.ask.posted = p; self.ask(i); self.keep(i) }
        // the condition waits in the settings of the list
        if let Some(k) = off { self.feed.ask.more[k].on = false; self.ask(i); self.keep(i) }
        if clear { self.reset(i) }
    }

    // ---- «Настроить список…»
    pub fn set_up(&mut self, i: &Interp) { self.setup = Some(setup::Dialog::new(self.feed.settings(i, self.span))) }
    pub(super) fn settings(&mut self, ctx: &egui::Context, l: &Look, i: &Interp) {
        let Some(mut d) = self.setup.take() else { return };
        match d.draw(ctx, l, i) {
            setup::Out::Stay => self.setup = Some(d),
            setup::Out::Close => {}
            setup::Out::Take(s) => {
                let was = self.current(i);
                match self.feed.settle(i, s) {
                    Ok(span) => {
                        (self.span, self.dates) = (span, crate::roll::dates_of(span));
                        self.bar.owed = true;
                        let k = was.filter(|_| !self.feed.slow()).and_then(|id| self.feed.place(i, id).ok().flatten());
                        self.stand(i, k.unwrap_or(0));
                        self.keep(i);
                        self.look(i)
                    }
                    Err(x) => { d.wrong = Some(x); self.setup = Some(d) }
                }
            }
        }
    }
    pub(super) fn period_box(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        match period(ui, l, Id::unique(("period", self.feed.meta)), self.span, &mut self.dates) { Some(Go::To(s)) => { self.span = s; self.period(i) } Some(Go::By(n)) => self.step_period(i, n), None => {} }
    }

    // ---- totals
    /// Asks for the totals when the rows are others; a base in memory answers at once, any other in a thread.
    pub(super) fn count_all(&mut self, ui: &Ui, i: &Interp, base: &str) {
        let bar = &mut self.bar;
        if let Some(r) = bar.counter.as_mut().and_then(Counter::take) { match r { Ok(t) => bar.tally = Some(t), Err(x) => { bar.tally = None; self.note = Some(x) } } }
        if !bar.owed { return }
        bar.owed = false;
        if !self.feed.narrowed() { bar.tally = None; if let Some(c) = &mut bar.counter { c.cancel() } return }
        if let Some(job) = Some(base).filter(|b| *b != ":memory:").and_then(|_| self.feed.job(i)) {
            let ctx = ui.ctx().clone();
            bar.counter.get_or_insert_with(|| Counter::start(base, move || ctx.request_repaint())).order(job);
            return
        }
        let r = self.feed.tally(i);
        self.bar.tally = self.said(r);
    }
    pub(super) fn counting(&self) -> bool { self.bar.owed || self.bar.counter.as_ref().is_some_and(Counter::busy) }
    /// The line under the rows. `edge`: where columns begin.
    pub(super) fn total(&self, ui: &mut Ui, l: &Look, i: &Interp, edge: &[f32]) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), TOTAL), Sense::hover());
        ui.painter().rect_filled(r, 0.0, l.side);
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.ctl));
        // the words stay in sight when the columns are moved aside
        let left = r.left().max(ui.clip_rect().left());
        icon(ui, pos2(left + 20.0, r.center().y), icons::SIGMA, 17.0, l.acc);
        // the old numbers are pale until the new ones come
        let c = if self.counting() { l.muted } else { l.text };
        let t = self.bar.tally.as_ref();
        let mut free = r.right();
        for (k, v) in t.iter().flat_map(|t| &t.sums).rev() {
            if *k + 1 >= edge.len() { continue }
            let g = ui.painter().layout_no_wrap(self.feed.sum_text(i, *k, *v), bold(TEXT), c);
            let x = r.left() + edge[*k + 1] - 10.0 - g.size().x;
            if x < left + 180.0 { continue }
            free = x;
            ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, c);
        }
        let n = many(self.feed.count);
        let x = left + 50.0;
        let t = t!("Итого: {n}", n);
        text(ui, pos2(x, r.center().y), &t, bold(TEXT), l.text, free - x - 12.0);
        ui.interact(r, Id::unique(("total", self.feed.meta)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &t));
    }
    /// What the totals are of, for the line at the bottom.
    pub(super) fn about(&self) -> String {
        if !self.feed.narrowed() { return t!("Итоги появятся, когда включён отбор").into() }
        if self.counting() { return t!("Считаю итоги…").into() }
        let t = t!("Итоги считаются по всем отобранным строкам");
        match self.bar.tally.as_ref().map_or(0, |t| t.marked) { 0 => t.into(), n => format!("{t}. {}", t!("Помеченные на удаление не входят в итоги: {n}", n = many(n))) }
    }
    /// The number of rows, out of how many.
    pub(super) fn out_of(&self) -> Option<String> { let t = self.bar.tally.as_ref().filter(|_| self.feed.narrowed() && !self.counting())?; Some(t!("{n} из {all}", n = many(self.feed.count), all = many(t.all.max(self.feed.count)))) }

    // ---- the column of the person
    fn numbers(&self) -> Vec<Number> { self.feed.numbers().into_iter().map(|k| { let f = &self.feed.fields[k]; Number { low: f.low.clone(), label: f.label(), digits: f.ty.num.unwrap_or(0) } }).collect() }
    /// The calculator in the heading.
    pub(super) fn calculator(&mut self, ui: &mut Ui, l: &Look) { let v = self.numbers(); self.bar.maker.button(ui, l, &v, self.feed.calc.as_ref()) }
    pub(super) fn dialog(&mut self, ctx: &egui::Context, l: &Look, i: &Interp) {
        if self.bar.maker.making.is_none() { return }
        let (v, feed) = (self.numbers(), &self.feed);
        // the first row that has both numbers shows what comes out
        let sample = |c: &Calc| {
            let value = |r: &registr::feed::Line, low: &str| feed.fields.iter().position(|f| f.low == low).and_then(|k| if let Value::Num(n) = r.values[k] { Some(n) } else { None });
            let page = feed.line(i, 0).ok().flatten().map(|p| p.0);
            page.iter().flat_map(|p| p.iter()).filter_map(|r| Some((value(r, &c.a)?, value(r, &c.b)?))).find(|x| !x.0.is_zero() && !x.1.is_zero())
        };
        if let Some(c) = self.bar.maker.dialog(ctx, l, i, &v, feed.calc.is_some(), &sample) { self.set_column(i, c) }
    }
    /// Puts the column of the person into the list, or takes it away.
    pub fn set_column(&mut self, i: &Interp, c: Option<Calc>) { self.bar.end = c.is_some(); self.feed.count_by(c); self.ask(i); self.keep(i) }

    // ---- the menu of a heading
    pub(super) fn heading(&mut self, ui: &mut Ui, l: &Look, i: &Interp, n: usize) {
        let own = self.feed.calc.is_some() && n + 1 == self.feed.fields.len();
        let adds = (own || self.feed.numbers().contains(&n)).then(|| self.feed.adds(n));
        match heading(ui, l, (self.feed.ask.sort.0 == n).then_some(self.feed.ask.sort.1), adds, own, adds.is_some() && self.feed.calc.is_none()) {
            Some(Head::Sort(down)) => if self.feed.ask.sort != (n, down) || !self.feed.ask.order.is_empty() { self.feed.ask.sort = (n, !down); self.sort(i, n) },
            Some(Head::Sum(on)) => { let low = self.feed.fields[n].low.clone(); self.feed.said.insert(low, on); self.bar.owed = true; self.count(i); self.keep(i) }
            Some(Head::Make(at)) => { let v = self.numbers(); self.bar.maker.open(at, &v, self.feed.calc.as_ref()) }
            Some(Head::Drop) => self.set_column(i, None),
            None => {}
        }
    }
}
