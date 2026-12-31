//! The chart over the table of a report: its forms, the legend, the number under the pointer. The mockup is `docs/diagramma.html`.
//! What is drawn comes from `registr::chart`; here is what a person does with it. The window of the report links it with the table.
use crate::icons;
use crate::look::{self, Look, SMALL, bold, icon, link, sans};
use crate::plot;
use eframe::egui::{self, Color32, CursorIcon, Id, Key, Modifiers, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::chart::{Chart, Drawing, Form, NIGHT, PRINT, Paint, Shown, View, exact, percent};
use registr::report::Key as Of;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Show { Both, Chart, Table }
impl Show { const ALL: [Show; 3] = [Show::Both, Show::Chart, Show::Table]; fn name(self) -> &'static str { [t!("Диаграмма и таблица"), t!("Только диаграмма"), t!("Только таблица")][self as usize] } }
/// What a person has chosen for the chart of one variant of a report.
#[derive(Clone, PartialEq, Debug)]
pub struct Sight { pub show: Show, pub view: View }
impl Sight {
    /// One line of the file of a report, without its name.
    pub fn write(&self) -> String {
        let v = &self.view;
        let clean = |s: &String| s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "");
        let mut o = format!("{}\t{}\t{}\t{}\t{}", self.show as u8, v.form.map_or("-".into(), |f| (f as u8).to_string()), v.stacked as u8, v.share as u8, v.sum);
        for h in &v.hidden { o.push('\t'); o += &clean(h) }
        o
    }
    pub fn read(t: &str) -> Option<Sight> {
        let p: Vec<&str> = t.split('\t').collect();
        let [show, form, stacked, share, sum, hidden @ ..] = &p[..] else { return None };
        let back = |s: &&str| { let mut o = String::new(); let mut c = s.chars(); while let Some(x) = c.next() { o.push(if x == '\\' { match c.next() { Some('t') => '\t', Some('n') => '\n', Some(x) => x, None => break } } else { x }) } o };
        Some(Sight { show: *Show::ALL.get(show.parse::<usize>().ok()?)?, view: View { form: form.parse::<usize>().ok().and_then(|k| Form::ALL.get(k).copied()), stacked: *stacked == "1", share: *share == "1", sum: sum.parse().ok()?, hidden: hidden.iter().map(back).collect(), tints: vec![] } })
    }
}
/// What was done with the chart in this frame.
#[derive(Debug, PartialEq)]
pub enum Did { /** Another view: it is to be kept. */ View, /** A part of the chart was chosen; true: together with what was. */ Pick(Vec<Of>, bool), /** The documents behind a part, and its name. */ Open(Vec<Of>, String), /** Nothing is chosen any more. */ Clear, Say(String) }

pub struct Pane { /** The variant of the report it is of. */ pub of: String, pub chart: Chart, pub choice: Sight, shown: Shown, drawn: Option<((f32, f32, bool), Drawing)>, on: Vec<bool>, /** Where the keyboard is. */ at: usize, /** The focus came from the keyboard: it is seen. */ keys: bool, /** What a module says of a number instead of the usual words. */ pub told: Option<Box<dyn Fn(&Of) -> String>>, /** The look a module has asked for: a person comes back to it, not to what suits the data. */ pub asked: Option<View>, /** An icon before the title of a small one. */ pub sign: &'static str }

fn icon_of(f: Form) -> &'static str { [icons::CHART_COLUMN, icons::CHART_BAR, icons::CHART_LINE, icons::CHART_AREA, icons::CHART_PIE][f as usize] }
/// A button of one icon that may be out of use: then it says why.
fn tool(ui: &mut Ui, l: &Look, i: &str, name: &str, on: bool, why: Option<&str>) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    if on || resp.hovered() && why.is_none() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    icon(ui, r.center(), i, 18.0, if why.is_some() { l.muted.gamma_multiply(0.38) } else if on { l.acc } else if resp.hovered() { l.text } else { l.muted });
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let (t, free) = (why.unwrap_or(name).to_string(), why.is_none());
    resp.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, free, on, &t));
    resp.on_hover_text(why.unwrap_or(name))
}
fn rule(ui: &mut Ui, l: &Look) { let (r, _) = ui.allocate_exact_size(vec2(9.0, 32.0), Sense::hover()); ui.painter().vline(r.center().x, r.center().y - 10.0..=r.center().y + 10.0, Stroke::new(1.0, l.line)); }
/// The three ways to see a report, at its head; from the right to the left.
pub fn switch(ui: &mut Ui, l: &Look, now: Show) -> Option<Show> {
    let mut out = None;
    ui.spacing_mut().item_spacing.x = 2.0;
    for s in Show::ALL.into_iter().rev() {
        let r = tool(ui, l, match s { Show::Both => "", Show::Chart => icons::CHART_NO_AXES_COLUMN, Show::Table => icons::TABLE_2 }, s.name(), s == now, None);
        if s == Show::Both {
            // columns over the lines of a table: there is no such icon in the font
            let ink = Stroke::new(1.35, if s == now { l.acc } else if r.hovered() { l.text } else { l.muted });
            let at = |x: f32, y: f32| r.rect.center() + vec2(x - 12.0, y - 12.0) * 0.75;
            for (a, b) in [((5.0, 11.0), (5.0, 8.0)), ((12.0, 11.0), (12.0, 3.0)), ((19.0, 11.0), (19.0, 6.0)), ((3.0, 16.0), (21.0, 16.0)), ((3.0, 21.0), (21.0, 21.0))] { ui.painter().line_segment([at(a.0, a.1), at(b.0, b.1)], ink); }
        }
        if r.clicked() && s != now { out = Some(s) }
    }
    out
}

/// Whether a chosen part is, or has in it, what this key is of.
pub fn covers(sel: &HashSet<Of>, key: &Of) -> bool { (1..=key.len()).any(|n| sel.contains(&key[..n])) }
impl Pane {
    pub fn new(of: String, chart: Chart, choice: Sight) -> Pane {
        let shown = chart.show(None);
        let mut p = Pane { of, chart, choice, shown, drawn: None, on: vec![], at: 0, keys: false, told: None, asked: None, sign: "" };
        p.renew();
        p
    }
    fn renew(&mut self) { self.chart.tint(&mut self.choice.view); self.shown = self.chart.show(Some(&self.choice.view)); self.drawn = None; self.at = 0 }
    /// Which marks are chosen; the others are pale.
    pub fn choose(&mut self, sel: &HashSet<Of>) {
        self.drawn = None;
        self.on.clear();
        if sel.is_empty() { return }
        // a mark is chosen when all it is of is; a row of the table deeper than the chart marks what it is a part of
        let deep: HashSet<Of> = sel.iter().flat_map(|k| (1..k.len()).map(|n| k[..n].to_vec())).collect();
        self.on = self.marks().map(|m| { let k = self.keys_of(m); !k.is_empty() && k.iter().all(|k| covers(sel, k) || deep.contains(k)) }).collect();
    }
    /// Entry and point of every mark, as a drawing has them.
    fn marks(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let s = &self.shown;
        let (pie, by_entry) = (s.form == Form::Pie, matches!(s.form, Form::Pie | Form::Line | Form::Area));
        let seen: Vec<usize> = (0..s.entries.len()).filter(|e| !s.entries[*e].off).collect();
        let n = if pie { 1 } else { s.points.len() };
        let v: Vec<(usize, usize)> = if by_entry { seen.iter().flat_map(|e| (0..n).map(|p| (*e, p))).collect() } else { (0..n).flat_map(|p| seen.iter().map(move |e| (*e, p))).collect() };
        v.into_iter().filter(move |(e, p)| s.entries[*e].values[*p].is_some_and(|v| !pie || v > registr::Decimal::ZERO))
    }
    fn keys_of(&self, (e, p): (usize, usize)) -> &[Of] { self.shown.entries[e].keys.get(p).map_or(&[], |k| &k[..]) }
    /// The name of a mark: `Кольцо, май 2026`; `when`: the period of the report, for what has none.
    fn title(&self, (e, p): (usize, usize), when: &str) -> String {
        let s = &self.shown;
        let name = if s.many || s.form == Form::Pie { s.entries[e].name.as_str() } else { "" };
        let point = if s.form == Form::Pie { String::new() } else if s.time && !name.is_empty() { s.points[p].full.to_lowercase() } else { s.points[p].full.clone() };
        let when = if s.time && s.form != Form::Pie { "" } else { when };
        [name, &point, when].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ")
    }
    pub fn sum(&self) -> String { self.chart.sums.get(self.choice.view.sum).or(self.chart.sums.first()).cloned().unwrap_or_default() }
    /// Whose key it is, as the chart names it.
    pub fn name_of(&self, key: &Of, when: &str) -> Option<String> { self.marks().find(|m| matches!(self.keys_of(*m), [k] if k == key)).map(|m| self.title(m, when)) }
    /// How much each sum has in what is chosen.
    pub fn totals(&self, sel: &HashSet<Of>) -> Vec<(String, registr::Decimal)> {
        let mut out: Vec<(String, registr::Decimal)> = self.chart.sums.iter().map(|s| (s.clone(), registr::Decimal::ZERO)).collect();
        for s in &self.chart.series { for (p, v) in s.values.iter().enumerate() { if let (Some(v), Some(k), Some(o)) = (v, self.chart.keys.get(p), out.get_mut(s.sum)) { if covers(sel, &[k.as_slice(), &s.key].concat()) { o.1 += v } } } }
        out
    }

    // ---- drawing

    fn paint(dark: bool) -> &'static Paint { if dark { &NIGHT } else { &PRINT } }
    /// The buttons for forms, from the right to the left.
    fn forms(&mut self, ui: &mut Ui, l: &Look, out: &mut Vec<Did>) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let s = &self.shown;
        let (now, stack, share) = ((s.form, s.stacked, s.share), s.no_stack(), s.no_share());
        let mut new = None;
        let mut press = |r: Response, why: Option<&str>, to: (Form, bool, bool)| if r.clicked() { match why { Some(t) => out.push(Did::Say(t.into())), None => new = Some(to) } };
        if s.stacked { press(tool(ui, l, icons::PERCENT, t!("В долях, 100 %"), s.share, share), share, (now.0, true, !now.2)) }
        press(tool(ui, l, icons::CHART_COLUMN_STACKED, t!("С накоплением"), s.stacked, stack), stack, (now.0, !now.1, false));
        rule(ui, l);
        for f in Form::ALL.into_iter().rev() { let why = s.no_form(f); press(tool(ui, l, icon_of(f), f.name(), s.form == f, why), why, (f, now.1, now.2)) }
        let mut back = false;
        let way = |v: &View| (v.form, v.stacked, v.share);
        let turned = self.asked.as_ref().map_or(self.choice.view.form.is_some(), |a| way(a) != way(&self.choice.view));
        if turned { rule(ui, l); back = tool(ui, l, icons::UNDO_2, if self.asked.is_some() { t!("Вернуть вид") } else { t!("Выбрать вид по данным") }, false, None).clicked() }
        if let Some((f, a, b)) = new { let v = &mut self.choice.view; (v.form, v.stacked, v.share) = (Some(f), a, b) }
        if back { let (f, a, b) = self.asked.as_ref().map_or((None, self.choice.view.stacked, self.choice.view.share), way); let v = &mut self.choice.view; (v.form, v.stacked, v.share) = (f, a, b) }
        if new.is_some() || back { out.push(Did::View) }
    }
    /// The title of the document, what it is about, and the forms.
    fn cap(&mut self, ui: &mut Ui, l: &Look, ink: &Paint, title: &str, note: &str, out: &mut Vec<Did>) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        // a place of its own: the lines under it stay where they are
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(r.min, pos2(r.right(), r.top() + 32.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.forms(&mut side, l, out);
        let tools = side.min_rect();
        let room = tools.left() - r.left() - 12.0;
        look::text(ui, pos2(r.left(), r.top() + 13.0), title, bold(19.0), crate::sheets::paint(ink.ink), room);
        look::text(ui, pos2(r.left(), r.top() + 36.0), note, sans(SMALL), crate::sheets::paint(ink.ink), room);
        if !note.is_empty() { ui.interact(Rect::from_min_size(pos2(r.left(), r.top() + 26.0), vec2(room.max(0.0), 20.0)), ui.scope_id().with("note"), Sense::hover()).on_hover_text(note); }
    }
    fn legend(&mut self, ui: &mut Ui, l: &Look, ink: &Paint, out: &mut Vec<Did>) {
        let mut new = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            let soft = crate::sheets::paint(ink.soft);
            let sum = self.sum();
            if self.chart.sums.len() > 1 {
                let g = ui.painter().layout_no_wrap(sum.clone(), sans(13.0), soft);
                let (r, b) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 28.0), Sense::click());
                if b.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                ui.painter().galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, soft);
                icon(ui, pos2(r.right() - 13.0, r.center().y), icons::CHEVRON_DOWN, 14.0, soft);
                if b.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
                let t = sum.clone();
                b.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Показатель диаграммы: {t}", t)));
                let b = b.on_hover_text(t!("Показатель диаграммы"));
                egui::Popup::menu(&b).show(|ui| { ui.set_min_width(200.0); for (k, t) in self.chart.sums.iter().enumerate() { if ui.selectable_label(*t == sum, t).clicked() { self.choice.view.sum = k; out.push(Did::View) } } });
            } else if !sum.is_empty() { let g = ui.painter().layout_no_wrap(sum.clone(), sans(13.0), soft); let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 28.0), Sense::hover()); ui.painter().galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, soft) }
            if !self.shown.many && self.shown.form != Form::Pie { return }
            for e in &self.shown.entries {
                let color = if e.off { soft } else { crate::sheets::paint(ink.ink) };
                let mut job = egui::text::LayoutJob::single_section(e.name.clone(), egui::TextFormat { font_id: sans(13.0), color, strikethrough: if e.off { Stroke::new(1.0, soft) } else { Stroke::NONE }, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width(220.0);
                let g = ui.painter().layout_job(job);
                let (r, b) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 28.0), Sense::click());
                if b.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
                let (at, own) = (pos2(r.left() + 13.0, r.center().y), crate::sheets::paint(ink.series[e.color.min(7)]));
                if self.shown.form == Form::Line { ui.painter().hline(at.x - 6.0..=at.x + 6.0, at.y, Stroke::new(3.0, if e.off { own.gamma_multiply(0.5) } else { own })); }
                else { let q = Rect::from_center_size(at, vec2(10.0, 10.0)); if e.off { ui.painter().rect_stroke(q, 3.0, Stroke::new(2.0, own.gamma_multiply(0.75)), StrokeKind::Inside); } else { ui.painter().rect_filled(q, 3.0, own); } }
                ui.painter().galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, color);
                if b.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
                let (t, on) = (e.name.clone(), !e.off);
                b.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, true, on, &t));
                if b.on_hover_text(format!("{} «{}»", if e.off { t!("Показать") } else { t!("Скрыть") }, e.name)).on_hover_cursor(CursorIcon::PointingHand).clicked() { new = Some(e.name.clone()) }
            }
        });
        if let Some(n) = new { let h = &mut self.choice.view.hidden; if !h.remove(&n) { h.insert(n); } out.push(Did::View) }
    }
    /// Everything over the table. `bottom`: where the window ends, `when`: the period in words.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, id: Id, bottom: f32, (title, note): (&str, &str), when: &str, sel: &HashSet<Of>) -> Vec<Did> {
        let mut out = vec![];
        let dark = l.dark;
        let ink = Self::paint(dark);
        let all = Rect::from_min_max(ui.cursor().min, pos2(ui.max_rect().right(), bottom));
        egui::Frame::NONE.inner_margin(egui::Margin { left: 28, right: 16, top: 12, bottom: 0 }).show(ui, |ui| {
            self.cap(ui, l, ink, title, note, &mut out);
            self.legend(ui, l, ink, &mut out);
        });
        let alone = self.choice.show == Show::Chart;
        let free = bottom - ui.cursor().top() - 12.0;
        let most = if alone { free } else { (all.height() * 0.6 - 84.0).clamp(170.0, 340.0).min(free - 110.0) }.max(90.0);
        egui::Frame::NONE.inner_margin(egui::Margin { left: 28, right: 16, top: 0, bottom: 8 }).show(ui, |ui| {
            self.body(ui, l, ink, id, most, if alone { 56.0 } else { 40.0 }, all.x_range(), when, sel, &mut out);
        });
        if out.contains(&Did::View) { self.renew(); self.choose(sel); ui.ctx().request_repaint() }
        out
    }
    /// The drawing `most` high: lying bars, each up to `row`, go behind its edge when they are many. `lines`: how wide the line under them is.
    #[allow(clippy::too_many_arguments)]
    fn body(&mut self, ui: &mut Ui, l: &Look, ink: &Paint, id: Id, most: f32, row: f32, lines: egui::Rangef, when: &str, sel: &HashSet<Of>, out: &mut Vec<Did>) {
        let w = ui.available_width();
        if self.shown.hidden() {
            let place = ui.allocate_space(vec2(w, most)).1;
            ui.new_child(egui::UiBuilder::new().max_rect(place)).vertical_centered(|ui| {
                ui.add_space(most / 2.0 - 28.0);
                ui.label(RichText::new(t!("Все ряды скрыты")).color(crate::sheets::paint(ink.soft)));
                if link(ui, l, icons::EYE, t!("Показать все")).clicked() { for e in &self.shown.entries { self.choice.view.hidden.remove(&e.name); } out.push(Did::View) }
            });
            return
        }
        let h = if self.shown.form == Form::Bar { self.shown.tall(false, most, row) } else { most };
        let long = h > most + 8.0;
        ScrollArea::vertical().id_salt(id.with("scroll")).max_height(most).min_scrolled_height(most).auto_shrink([false, !long]).show(ui, |ui| self.field(ui, l, ink, id, vec2(ui.available_width(), h.floor()), when, sel, out));
        if long { let r = ui.min_rect(); ui.painter().hline(lines, r.bottom() + 4.0, Stroke::new(1.0, l.line)); }
    }
    /// The chart of a form: its title, the forms a person may choose, the legend, the drawing; `high` with all of it.
    pub fn small(&mut self, ui: &mut Ui, l: &Look, id: Id, high: f32, title: &str, legend: bool) -> Vec<Did> {
        let (mut out, ink, top) = (vec![], Self::paint(l.dark), ui.cursor().top());
        // one series needs no colour of its own: it takes that of the window
        let own = [[l.main.r(), l.main.g(), l.main.b()]; 8];
        let ink = &Paint { series: if self.shown.many || self.shown.form == Form::Pie { ink.series } else { own }, ..*ink };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        // a narrow field has no place for the buttons
        let mut room = r.width();
        if room >= 420.0 {
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
            // the buttons are seen while the pointer is over the chart or one of them has the focus
            let held = ui.memory(|m| m.focused()).and_then(|f| ui.ctx().read_response(f)).is_some_and(|f| r.contains_rect(f.rect));
            let seen = held || ui.rect_contains_pointer(Rect::from_min_size(r.min, vec2(r.width(), high)));
            if !seen { side.set_opacity(0.0) }
            self.forms(&mut side, l, &mut out);
            if seen { room = side.min_rect().left() - r.left() - 12.0 }
        }
        let left = if self.sign.is_empty() { 0.0 } else { icon(ui, pos2(r.left() + 8.0, r.center().y), self.sign, 16.0, l.muted); 24.0 };
        look::text(ui, r.left_center() + vec2(left, 0.0), title, bold(look::TEXT), l.text, room - left);
        if legend { self.legend(ui, l, ink, &mut out) }
        let most = (high - (ui.cursor().top() - top)).max(90.0);
        let none = HashSet::new();
        self.body(ui, l, ink, id, most, 40.0, r.x_range(), "", &none, &mut out);
        if out.contains(&Did::View) { self.renew(); ui.ctx().request_repaint() }
        out
    }
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, ui: &mut Ui, l: &Look, ink: &Paint, id: Id, size: egui::Vec2, when: &str, sel: &HashSet<Of>, out: &mut Vec<Did>) {
        // the keys are taken before the field itself would see a click in them
        let focused = ui.memory(|m| m.has_focus(id));
        let hit = |ui: &Ui, k: Key| focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (space, add, enter) = (hit(ui, Key::Space), focused && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space)), hit(ui, Key::Enter));
        let (x, y) = (hit(ui, Key::ArrowRight) as i64 - hit(ui, Key::ArrowLeft) as i64, hit(ui, Key::ArrowUp) as i64 - hit(ui, Key::ArrowDown) as i64);
        let far = if hit(ui, Key::End) { 1 << 30 } else if hit(ui, Key::Home) { -(1 << 30) } else { 0 };
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        let resp = ui.interact(r, id, Sense::click());
        let how = (size.x, size.y, l.dark);
        if self.drawn.as_ref().is_none_or(|d| d.0 != how) {
            let mut d = self.shown.draw(size.x, size.y, ink, false);
            if !sel.is_empty() { let on = self.on.clone(); d.dim(ink.paper, |m| on.get(m).copied().unwrap_or(false)) }
            self.drawn = Some((how, d));
        }
        let Some((_, d)) = &self.drawn else { return };
        if d.marks.is_empty() { return }
        if self.at >= d.marks.len() { self.at = 0 }
        let pressed = ui.input(|i| i.pointer.any_pressed());
        if resp.gained_focus() { self.keys = !pressed }
        if focused {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
            let (by, over) = match self.shown.form { Form::Pie => (x - y, 0), Form::Bar => (-y, x), _ => (x, y) };
            if x != 0 || y != 0 || far != 0 || space || add || enter { self.keys = true }
            if by != 0 || over != 0 || far != 0 { if let Some(k) = d.next(self.at, if d.marks[self.at].pie.is_some() { by } else { by + far }, over) { self.at = k } }
        }
        let over = resp.hover_pos().and_then(|p| d.hit(&self.shown, p.x - r.left(), p.y - r.top()));
        // a pointer that only rests does not take the place of the keys
        if over.is_some() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) { self.keys = false }
        let mut done = None;
        if resp.clicked() || resp.double_clicked() {
            self.keys = false;
            resp.request_focus();
            match over { Some(k) => { self.at = k; done = Some((k, resp.double_clicked(), ui.input(|i| i.modifiers.command))) } None => out.push(Did::Clear) }
        }
        if space || add || enter { done = Some((self.at, enter, add)) }
        if let Some((k, open, add)) = done {
            let m = (d.marks[k].entry, d.marks[k].point);
            let keys = self.keys_of(m).to_vec();
            if !keys.is_empty() { out.push(if open { Did::Open(keys, self.title(m, when)) } else { Did::Pick(keys, add) }) }
        }
        let paper = crate::sheets::paint(ink.paper);
        let p = ui.painter();
        plot::on(p, &d.shapes, r.min, 1.0, paper);
        let color = |e: usize| crate::sheets::paint(ink.series[self.shown.entries[e].color.min(7)]);
        let dot = |k: usize| { let m = &d.marks[k]; p.circle(r.min + vec2(m.x, m.y), 5.0, color(m.entry), Stroke::new(2.0, paper)); };
        let seen = self.keys && focused;
        let hot = if seen { Some(self.at) } else { over };
        let lines = matches!(self.shown.form, Form::Line | Form::Area);
        let edge = crate::sheets::paint(ink.ink);
        if lines {
            if let Some(m) = hot.map(|k| &d.marks[k]) {
                p.vline(r.left() + m.x, r.top() + d.field[1]..=r.top() + d.field[1] + d.field[3], Stroke::new(1.0, crate::sheets::paint(ink.soft)));
                for k in (0..d.marks.len()).filter(|k| d.marks[*k].point == m.point) { dot(k) }
                if seen { p.circle_stroke(r.min + vec2(m.x, m.y), 9.0, Stroke::new(2.0, l.acc)); }
            }
            if !sel.is_empty() { for k in (0..d.marks.len()).filter(|k| self.on.get(*k).copied().unwrap_or(false)) { dot(k); p.circle_stroke(r.min + vec2(d.marks[k].x, d.marks[k].y), 9.0, Stroke::new(1.5, edge)); } }
        } else if let Some(m) = hot.map(|k| &d.marks[k]) {
            let line = Stroke::new(if seen { 2.5 } else { 1.5 }, if seen { l.acc } else { edge });
            match m.pie {
                Some([cx, cy, q, a, b]) => {
                    let n = ((b - a) * 90.0).ceil().max(2.0) as usize;
                    let mut v: Vec<egui::Pos2> = (0..=n).map(|k| { let t = (a + (b - a) * k as f32 / n as f32) * std::f32::consts::TAU; r.min + vec2(cx + t.sin() * q, cy - t.cos() * q) }).collect();
                    if b - a < 0.9999 { v.push(r.min + vec2(cx, cy)) }
                    p.add(egui::Shape::closed_line(v, line));
                }
                None => {
                    let q = Rect::from_min_size(r.min + vec2(m.x, m.y), vec2(m.w, m.h));
                    if seen { p.rect_stroke(q.expand(3.0), 6.0, line, StrokeKind::Middle); } else { p.rect(q, 3.0, Color32::from_white_alpha(36), line, StrokeKind::Outside); }
                }
            }
        }
        if over.is_some() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand) }
        let name = hot.map_or(String::new(), |k| { let m = &d.marks[k]; format!("{}: {}", self.title((m.entry, m.point), ""), exact(m.value)) });
        let sum = self.sum();
        resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Диаграмма: {sum}. {name}", sum, name)));
        if let Some(k) = hot {
            let m = &d.marks[k];
            let at = match over { Some(_) if !seen => resp.hover_pos().map(|p| Rect::from_center_size(p, vec2(24.0, 24.0))), _ => None }.unwrap_or(Rect::from_min_size(r.min + vec2(m.x, m.y), vec2(m.w, m.h)).expand(8.0));
            let mut tip = egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("tip"), at);
            // beside the pointer, not over what stands on the number
            tip.popup = tip.popup.align(egui::RectAlign::RIGHT_START).align_alternatives(&[egui::RectAlign::LEFT_START, egui::RectAlign::RIGHT_END, egui::RectAlign::LEFT_END]);
            tip.show(|ui| { ui.set_max_width(320.0); ui.spacing_mut().interact_size.y = 16.0; self.tip(ui, l, ink, d, k) });
        }
    }
    /// What a number is of; on lines and piles all numbers of the point are together.
    fn tip(&self, ui: &mut Ui, l: &Look, ink: &Paint, d: &Drawing, k: usize) {
        let (s, m) = (&self.shown, &d.marks[k]);
        ui.spacing_mut().item_spacing.y = 2.0;
        if let (Some(f), [k]) = (&self.told, self.keys_of((m.entry, m.point))) { let t = f(k); if !t.is_empty() { ui.label(t); return } }
        let mut mates: Vec<usize> = (0..d.marks.len()).filter(|x| d.marks[*x].point == m.point).collect();
        if s.many && s.form != Form::Pie && mates.len() > 1 && (s.stacked || matches!(s.form, Form::Line | Form::Area)) {
            // as they stand
            if s.stacked && s.form != Form::Bar { mates.reverse() }
            ui.label(RichText::new(&s.points[m.point].full).size(SMALL).color(l.muted));
            let mut lines: Vec<(Option<usize>, &str, String, bool)> = mates.iter().map(|x| { let n = &d.marks[*x]; (Some(n.entry), s.entries[n.entry].name.as_str(), if s.share { format!("{} · {}", exact(n.value), percent(n.part)) } else { exact(n.value) }, *x == k) }).collect();
            if s.stacked { lines.push((None, t!("Итого"), exact(mates.iter().map(|x| d.marks[*x].value).sum()), false)) }
            let lay = |t: &str, on: bool, ink| ui.painter().layout_no_wrap(t.into(), if on { bold(SMALL) } else { sans(SMALL) }, ink);
            let rows: Vec<_> = lines.iter().map(|(e, name, n, on)| (*e, lay(name, false, if *on { l.text } else { l.muted }), lay(n, *on, l.text))).collect();
            let wide = |f: &dyn Fn(&(Option<usize>, std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>)) -> f32| rows.iter().map(f).fold(0.0, f32::max);
            let w = 34.0 + wide(&|r| r.1.size().x) + wide(&|r| r.2.size().x);
            for (e, name, n) in &rows {
                let (r, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
                if let Some(e) = e { ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.center().y - 1.5), vec2(12.0, 3.0)), 1.5, crate::sheets::paint(ink.series[s.entries[*e].color.min(7)])); }
                ui.painter().galley(pos2(r.left() + 18.0, r.center().y - name.size().y / 2.0), name.clone(), l.muted);
                ui.painter().galley(pos2(r.right() - n.size().x, r.center().y - n.size().y / 2.0), n.clone(), l.text);
            }
            return
        }
        ui.label(RichText::new(exact(m.value)).font(bold(14.0)));
        ui.label(RichText::new(self.title((m.entry, m.point), "")).size(SMALL).color(l.muted));
        if m.pie.is_some() { ui.label(RichText::new(format!("{} {}", percent(m.part), if s.entries.iter().any(|e| e.off) { t!("от показанного") } else { t!("от итога") })).size(SMALL).color(l.muted)); }
        else if m.part > 0.0 && !s.many { ui.label(RichText::new(t!("{part} от итога", part = percent(m.part))).size(SMALL).color(l.muted)); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use registr::chart::Series;
    use registr::report::Plain;
    fn pane() -> Pane {
        let key = |f: &str, k: usize| vec![(f.to_string(), Plain::Num(k.into()))];
        let one = |k: usize, sum: usize| Series { name: format!("Товар {k}"), values: [5, 7, 9].map(|x: usize| (k + x != 6).then(|| (x + k).into())).into(), sum, own: format!("Товар {k}"), key: key("товар", k) };
        let mut c = Chart::new("", "Продажи".into(), ["А", "Б", "В"].map(String::from).into(), vec![one(0, 0), one(0, 1), one(1, 0), one(1, 1)]);
        (c.sums, c.keys) = (vec!["Сумма".into(), "Количество".into()], (0..3).map(|k| key("клиент", k)).collect());
        Pane::new(String::new(), c, Sight { show: Show::Both, view: View::default() })
    }
    #[test]
    fn a_view_is_kept_in_a_line() {
        let s = Sight { show: Show::Chart, view: View { form: Some(Form::Area), stacked: true, share: true, hidden: ["а\tб\\".to_string(), "в".into()].into(), sum: 1, tints: vec![] } };
        assert_eq!(Sight::read(&s.write()), Some(s));
        assert_eq!(Sight::read("9\t-\t0\t0\t0"), None);
    }
    #[test]
    fn marks_are_numbered_as_they_are_drawn() {
        let mut p = pane();
        for form in [None, Some(Form::Column), Some(Form::Line), Some(Form::Area), Some(Form::Pie)] { for stacked in [false, true] {
            (p.choice.view.form, p.choice.view.stacked) = (form, stacked);
            p.renew();
            let d = p.shown.draw(600.0, 300.0, &PRINT, false);
            assert_eq!(p.marks().collect::<Vec<_>>(), d.marks.iter().map(|m| (m.entry, m.point)).collect::<Vec<_>>(), "{form:?} {stacked}");
        } }
    }
    #[test]
    fn a_row_chooses_its_marks() {
        let mut p = pane();
        let all: Vec<_> = p.marks().collect();
        // a client: all goods of it; one with a product: that part, and a row inside of it the same one
        let client = vec![("клиент".to_string(), Plain::Num(1.into()))];
        p.choose(&[client.clone()].into());
        assert_eq!(p.on.iter().filter(|x| **x).count(), 2);
        assert_eq!(p.totals(&[client.clone()].into()).iter().map(|t| t.1).collect::<Vec<_>>(), [15.into(), 15.into()]);
        let part = p.keys_of(all[0]).to_vec();
        let deep = [&part[0][..], &[("склад".to_string(), Plain::None)]].concat();
        for k in [part[0].clone(), deep] { p.choose(&[k].into()); assert_eq!(p.on.iter().position(|x| *x), Some(0)); assert_eq!(p.on.iter().filter(|x| **x).count(), 1) }
        assert_eq!(p.name_of(&part[0], "май").unwrap(), "Товар 0, В, май");
    }
}
