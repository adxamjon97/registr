//! Order in the base: two changes of one object put together, where an object is used, what is marked for deletion.
use crate::access::ago;
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, main_button, plain_button, sans, text};
use crate::object::tick;
use crate::project;
use eframe::egui::{self, Align, Color32, Context, Frame, Id, Layout, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::clash::Clash;
use registr::interp::Interp;
use registr::ui::title;
use registr::uses::{Marked, Place};
use std::collections::HashSet;

pub type Obj = (usize, [u8; 16]);

/// A button for what cannot be undone.
pub fn red(l: &Look) -> Look { let mut x = *l; x.main = if l.dark { Color32::from_rgb(0xb0, 0x3a, 0x2c) } else { l.err }; x }
/// A row that the pointer and the keyboard may choose.
fn row(ui: &mut Ui, l: &Look, name: &str) -> (egui::Rect, egui::Response) {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 0.0, l.hover); }
    look::rule(ui, r, l);
    if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let n = name.to_string();
    e.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    (r, e)
}
fn head(ui: &mut Ui, l: &Look, t: &str, n: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    look::rule(ui, r, l);
    let w = text(ui, pos2(r.left() + 10.0, r.center().y), t, bold(TEXT), l.text, r.width() - 60.0);
    text(ui, pos2(r.left() + 18.0 + w, r.center().y), &n.to_string(), sans(13.0), l.muted, 60.0);
}

// ---- two changes
/// The question about a clash. `theirs`: whose value each point gets.
pub struct Merge { pub clash: Clash, pub theirs: Vec<bool>, name: String }
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Answer { Write, Back }
impl Merge {
    pub fn new(clash: Clash, name: String) -> Merge { Merge { theirs: vec![false; clash.points.len()], clash, name } }
    fn whom(&self) -> &str { if !self.clash.who.is_empty() { &self.clash.who } else if !self.clash.computer.is_empty() { &self.clash.computer } else { t!("Другой") } }
    pub fn draw(&mut self, ctx: &Context, l: &Look) -> Option<Answer> {
        let mut said = None;
        let m = egui::Modal::new(Id::unique("clash")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.set_width(720.0f32.min(screen.width() - 64.0));
            ui.add(egui::Label::new(RichText::new(t!("Пока вы работали, изменили «{name}»", name = self.name)).font(bold(18.0))).wrap());
            let c = &self.clash;
            let by: Vec<String> = [c.who.clone(), c.computer.clone(), c.when.map(|t| ago(t, registr::value::now())).unwrap_or_default()].into_iter().filter(|t| !t.is_empty()).collect();
            ui.label(RichText::new(format!("{}{}{}", by.join(", "), if by.is_empty() { "" } else { ". " }, t!("Выберите, что оставить."))).color(l.muted));
            ui.add_space(12.0);
            let (w, first) = (ui.available_width(), 150.0);
            let side = (w - first - 12.0) / 2.0;
            let cell = |r: egui::Rect, k: usize| egui::Rect::from_min_size(pos2(r.left() + first + (side + 12.0) * k as f32, r.top()), vec2(side, r.height()));
            let (r, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
            for (k, t) in [t!("У вас").to_string(), t!("{whom}, уже в базе", whom = self.whom())].iter().enumerate() { text(ui, cell(r, k).left_center(), t, sans(SMALL), l.muted, side); }
            let h = (screen.height() - 330.0).max(120.0);
            ScrollArea::vertical().id_salt("clash-points").max_height(h).auto_shrink([false, true]).show(ui, |ui| for (n, p) in self.clash.points.iter().enumerate() {
                let noted = !p.mine.1.is_empty() || !p.theirs.1.is_empty();
                let (r, _) = ui.allocate_exact_size(vec2(w, if noted { 52.0 } else { 40.0 }), Sense::hover());
                text(ui, r.left_center(), &p.label, sans(TEXT), l.text, first - 12.0);
                for (k, (t, note)) in [&p.mine, &p.theirs].into_iter().enumerate() {
                    let on = self.theirs[n] == (k == 1);
                    let c = cell(r, k);
                    let e = ui.interact(c, Id::unique(("clash", n, k)), Sense::click());
                    ui.painter().rect(c, 6.0, if on { l.sel } else if e.hovered() { l.hover } else { l.bg }, Stroke::new(1.0, if on { l.acc } else { l.line }), StrokeKind::Inside);
                    let o = pos2(c.left() + 18.0, c.center().y);
                    ui.painter().circle_stroke(o, 7.5, Stroke::new(1.0, if on { l.acc } else { l.ctl }));
                    if on { ui.painter().circle_filled(o, 4.0, l.acc); }
                    if e.has_focus() { ui.painter().rect_stroke(c.expand(2.0), 8.0, Stroke::new(2.0, l.acc), StrokeKind::Outside); }
                    let dy = if note.is_empty() { 0.0 } else { 9.0 };
                    text(ui, pos2(c.left() + 36.0, c.center().y - dy), t, sans(TEXT), l.text, side - 46.0);
                    if !note.is_empty() { text(ui, pos2(c.left() + 36.0, c.center().y + dy), note, sans(SMALL), l.muted, side - 46.0); }
                    let name = format!("{}: {}, {t} {note}", p.label, if k == 0 { t!("у вас") } else { t!("в базе") });
                    let e = if note.is_empty() { e } else { e.on_hover_text(note) };
                    e.widget_info(move || egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &name));
                    if e.clicked() { self.theirs[n] = k == 1 }
                }
                ui.add_space(4.0);
            });
            if let Some(t) = took(&self.clash, self.whom()) {
                ui.add_space(8.0);
                Frame::NONE.fill(l.hover).corner_radius(6).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(t!("Возьмём сами, это менял только один из вас. {t}", t)).size(13.0)).wrap()); });
            }
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if main_button(ui, l, icons::CHECK, t!("Записать"), "").clicked() { said = Some(Answer::Write) }
                let b = plain_button(ui, l, "", t!("Вернуться к правке"), "Esc");
                // a key pressed by habit must not choose for the person
                if ui.memory(|m| m.focused().is_none()) { b.request_focus() }
                if b.clicked() { said = Some(Answer::Back) }
            });
        });
        if said.is_none() && m.should_close() { said = Some(Answer::Back) }
        said
    }
}
/// What goes in without a question.
pub fn took(c: &Clash, whom: &str) -> Option<String> {
    let v: Vec<String> = [(t!("Ваше"), &c.mine), (whom, &c.theirs)].iter().filter(|x| !x.1.is_empty()).map(|(w, v)| format!("{w}: {}", v.join(", "))).collect();
    (!v.is_empty()).then(|| v.join(". "))
}

// ---- where it is used
pub struct Uses { name: String, groups: Vec<(usize, Vec<Place>)>, open: HashSet<usize> }
impl Uses {
    pub fn of(i: &Interp, x: Obj) -> Result<Uses, String> {
        let mut groups: Vec<(usize, Vec<Place>)> = vec![];
        for p in i.places(x).map_err(|x| x.to_string())? { match groups.iter_mut().find(|g| g.0 == p.meta) { Some(g) => g.1.push(p), None => groups.push((p.meta, vec![p])) } }
        // a few are seen at once
        let open = if groups.iter().map(|g| g.1.len()).sum::<usize>() <= 12 { (0..groups.len()).collect() } else { HashSet::from([0]) };
        Ok(Uses { name: i.text(&registr::value::Value::Ref(x.0, x.1)).map_err(|x| x.to_string())?, groups, open })
    }
    /// What the person wants: to go back, or to open an object.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp) -> (bool, Option<Obj>) {
        let (mut back, mut go, mut turn) = (false, None, None);
        ui.horizontal(|ui| {
            back = icon_button(ui, l, icons::ARROW_LEFT, t!("Назад Esc"), false).clicked();
            ui.label(RichText::new(t!("Где используется")).font(bold(20.0)));
            ui.add(egui::Label::new(RichText::new(&self.name).color(l.muted)).truncate());
        });
        ui.add_space(8.0);
        if self.groups.is_empty() { ui.label(RichText::new(t!("Нигде")).font(bold(TEXT))); ui.label(RichText::new(t!("Ни один документ, справочник или регистр на него не ссылается.")).color(l.muted)); return (back, None) }
        let opened = &self.open;
        let rows: Vec<(usize, Option<&Place>)> = self.groups.iter().enumerate().flat_map(|(n, g)| std::iter::once((n, None)).chain(g.1.iter().filter(move |_| opened.contains(&n)).map(move |p| (n, Some(p))))).collect();
        ScrollArea::vertical().id_salt("uses").auto_shrink(false).show_rows(ui, 40.0, rows.len(), |ui, seen| for (n, p) in &rows[seen] {
            let (m, all) = &self.groups[*n];
            match p {
                None => {
                    let t = title(i, *m);
                    let (r, e) = row(ui, l, &format!("{t}, {}", all.len()));
                    let c = r.center().y;
                    icon(ui, pos2(r.left() + 16.0, c), if self.open.contains(n) { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 16.0, l.muted);
                    icon(ui, pos2(r.left() + 42.0, c), project::icon(i.cfg.objects[*m].kind), 16.0, l.muted);
                    let w = text(ui, pos2(r.left() + 60.0, c), &t, bold(TEXT), l.text, r.width() - 130.0);
                    text(ui, pos2(r.left() + 68.0 + w, c), &all.len().to_string(), sans(13.0), l.muted, 60.0);
                    if e.clicked() { turn = Some(*n) }
                }
                Some(p) => if let Some(x) = place(ui, l, p, 60.0) { go = Some(x) }
            }
        });
        if let Some(n) = turn { if !self.open.remove(&n) { self.open.insert(n); } }
        (back, go)
    }
}
/// A place; the object to open when it was chosen. A row of a register that nothing has written opens nothing.
fn place(ui: &mut Ui, l: &Look, p: &Place, x: f32) -> Option<Obj> {
    let (r, e) = if p.open.is_some() { row(ui, l, &p.text) } else { let x = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover()); look::rule(ui, x.0, l); x };
    text(ui, pos2(r.left() + x, r.center().y), &p.text, sans(TEXT), l.text, r.width() - x - 10.0);
    if e.clicked() { p.open } else { None }
}

// ---- marked for deletion
pub struct Bin { all: Marked, off: HashSet<Obj>, open: HashSet<Obj>, ask: bool, gone: Option<usize>, error: String }
impl Bin {
    pub fn read(i: &Interp) -> Bin { let mut b = Bin { all: Marked::default(), off: HashSet::new(), open: HashSet::new(), ask: false, gone: None, error: String::new() }; b.again(i); b }
    pub fn again(&mut self, i: &Interp) { match i.marked_objects() { Ok(m) => { self.all = m; self.error.clear() } Err(x) => self.error = x.to_string() } }
    fn chosen(&self) -> Vec<Obj> { self.all.free.iter().map(|x| x.0).filter(|x| !self.off.contains(x)).collect() }
    /// The object that the person wants to open.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp, find: &mut String) -> Option<Obj> {
        let n = self.chosen().len();
        let mut go = None;
        if self.all.free.is_empty() && self.all.held.is_empty() && self.error.is_empty() {
            ui.horizontal(|ui| { ui.label(RichText::new(t!("Удаление помеченных")).font(bold(20.0))); ui.with_layout(Layout::right_to_left(Align::Center), |ui| if icon_button(ui, l, icons::REFRESH_CW, t!("Проверить заново F5"), false).clicked() { self.again(i) }) });
            self.done(ui, l);
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(480.0);
                ui.label(RichText::new(t!("Помеченных объектов нет")).font(bold(18.0)));
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(t!("Чтобы удалить товар или документ, сначала пометьте его в списке клавишей Del. Он появится здесь.")).color(l.muted)).wrap());
            });
            return None
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Удаление помеченных")).font(bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(n > 0, |ui| if main_button(ui, &red(l), icons::TRASH_2, &if n > 0 { t!("Удалить {n}", n) } else { t!("Удалить").into() }, "").clicked() { self.ask = true });
                if icon_button(ui, l, icons::REFRESH_CW, t!("Проверить заново F5"), false).clicked() { self.gone = None; self.again(i) }
                look::search(ui, l, find);
            });
        });
        ui.add_space(4.0);
        self.done(ui, l);
        if !self.error.is_empty() { crate::object::error(ui, l, &self.error); ui.add_space(8.0) }
        enum Line<'a> { Head(&'a str, usize), Free(&'a (Obj, String)), Held(&'a (Obj, String, Vec<Place>)), At(&'a Place) }
        let f = find.trim().to_lowercase();
        let fit = |t: &str| f.is_empty() || t.to_lowercase().contains(&f);
        let mut rows = vec![];
        if !self.all.free.is_empty() { rows.push(Line::Head(t!("Можно удалить"), self.all.free.len())); rows.extend(self.all.free.iter().filter(|x| fit(&x.1)).map(Line::Free)) }
        if !self.all.held.is_empty() { rows.push(Line::Head(t!("Останутся, они используются"), self.all.held.len())); for x in self.all.held.iter().filter(|x| fit(&x.1)) { rows.push(Line::Held(x)); if self.open.contains(&x.0) { rows.extend(x.2.iter().map(Line::At)) } } }
        let (mut flip, mut unfold) = (None, None);
        ScrollArea::vertical().id_salt("bin").auto_shrink(false).show_rows(ui, 40.0, rows.len(), |ui, seen| for x in &rows[seen] {
            let named = |ui: &Ui, r: egui::Rect, x: &Obj, t: &str| {
                let c = r.center().y;
                icon(ui, pos2(r.left() + 54.0, c), project::icon(i.cfg.objects[x.0].kind), 16.0, l.muted);
                text(ui, pos2(r.left() + 72.0, c), t, sans(TEXT), l.text, r.width() * 0.52 - 84.0);
                text(ui, pos2(r.left() + r.width() * 0.52, c), &title(i, x.0), sans(TEXT), l.muted, r.width() * 0.28 - 12.0);
            };
            match x {
                Line::Head(t, n) => head(ui, l, t, *n),
                Line::Free((x, t)) => {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    look::rule(ui, r, l);
                    let b = egui::Rect::from_min_size(pos2(r.left() + 10.0, r.top() + 4.0), vec2(32.0, 32.0));
                    if tick(ui, l, b, Id::unique(("bin", x)), !self.off.contains(x), "", t) { flip = Some(*x) }
                    named(ui, r, x, t);
                    let name = egui::Rect::from_min_max(pos2(r.left() + 46.0, r.top()), r.max);
                    if ui.interact(name, Id::unique(("bin-open", x)), Sense::click()).on_hover_text(t!("Открыть")).clicked() { go = Some(*x) }
                }
                Line::Held((x, t, p)) => {
                    let n = p.len();
                    let (r, e) = row(ui, l, &t!("{t}, используется в {n} {n|месте|местах|местах}", t, n));
                    named(ui, r, x, t);
                    let at = r.left() + r.width() * 0.8;
                    icon(ui, pos2(at + 8.0, r.center().y), if self.open.contains(x) { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0, l.acc);
                    text(ui, pos2(at + 22.0, r.center().y), &t!("в {n} {n|месте|местах|местах}", n), sans(TEXT), l.acc, r.right() - at - 24.0);
                    if e.clicked() { unfold = Some(*x) }
                }
                Line::At(p) => if let Some(x) = place(ui, l, p, 72.0) { go = Some(x) }
            }
        });
        if let Some(x) = flip { if !self.off.remove(&x) { self.off.insert(x); } }
        if let Some(x) = unfold { if !self.open.remove(&x) { self.open.insert(x); } }
        if self.ask { self.question(ui.ctx(), l, i, n) }
        go
    }
    fn done(&self, ui: &mut Ui, l: &Look) {
        let Some(n) = self.gone else { return };
        Frame::NONE.fill(l.sel).corner_radius(6).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(t!("Удалено: {n}", n)) });
        ui.add_space(8.0);
    }
    fn question(&mut self, ctx: &Context, l: &Look, i: &Interp, n: usize) {
        let (mut ok, mut no) = (false, false);
        let m = egui::Modal::new(Id::unique("bin-ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(t!("Удалить {n} {n|объект|объекта|объектов}?", n)).font(bold(18.0)));
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(t!("Вернуть их можно будет только из копии базы. Перед удалением ещё раз проверим, что их никто не использует.")).color(l.muted)).wrap());
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ok = main_button(ui, &red(l), icons::TRASH_2, t!("Удалить"), "").clicked();
                let b = plain_button(ui, l, "", t!("Отмена"), "Esc");
                if ui.memory(|m| m.focused().is_none()) { b.request_focus() }
                no = b.clicked();
            });
        });
        if no || m.should_close() { self.ask = false }
        if !ok { return }
        self.ask = false;
        let r = i.delete_marked(&self.chosen());
        self.again(i);
        match r { Ok(n) => { self.gone = Some(n); self.off.clear() } Err(x) => { self.gone = None; self.error = t!("Ничего не удалено. {x}", x) } }
        // a handler of the configuration may have said something
        i.messages.borrow_mut().clear();
        ctx.request_repaint();
    }
    pub fn asking(&self) -> bool { self.ask }
    /// A new visit does not begin with an old result.
    pub fn visit(&mut self, i: &Interp) { self.gone = None; self.again(i) }
}
