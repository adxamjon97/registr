//! How fast the code runs: what was measured in a program that goes under the studio. The mockup is `docs/tezlik.html`.
use crate::icons;
use crate::look::{self, bold, icon, icon_button, line, mono, sans, Line, Look, SMALL, TEXT};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Id, Layout, Margin, Rect, Response, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::tr::{lang, tr};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

mod board;
pub use board::{Board, Place, Side};
use board::{Both, Item};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum State { #[default] Off, /** It begins with the program. */ Asked, On, /** The program was asked for it. */ Waits }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tab { #[default] Methods, Lines, Queries, Flame }
/// What a measurement is brought for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why { Measured, Opened, Against }
/// What another thread brings.
pub enum Got { Board(Box<Board>, Why), Said(String) }
/// What a person wants.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { Go(Place), Save, Open(Why) }

/// Two measurements by their numbers, the first is before.
struct Versus { pair: (usize, usize), rows: Vec<Both> }
/// Measurements of this window and what is seen of them.
pub struct Tempo {
    pub state: State, /** The program is stopped when it has answered. */ pub kill: bool, pub news: (Sender<Got>, Receiver<Got>),
    /** Numbers stand beside lines of code. */ pub beside: bool,
    boards: Vec<Arc<Board>>, now: usize, versus: Option<Versus>,
    pub tab: Tab, pub find: String, /** Rows that the search lets through, and what they were found for. */ rows: Vec<usize>, found: Option<(Tab, String, usize)>,
    /** The chosen row. */ at: usize, reach: bool, /** How far down the table was. */ scroll: f32, /** The bar that has the whole width. */ zoom: usize, /** The repeated query that is told of. */ tip: usize,
}
impl Default for Tempo {
    fn default() -> Self { Self { state: State::Off, kill: false, news: channel(), beside: false, boards: vec![], now: 0, versus: None, tab: Tab::Methods, find: String::new(), rows: vec![], found: None, at: 0, reach: false, scroll: 0.0, zoom: 0, tip: 0 } }
}

/// A number with its thousands apart.
fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() { if k > 0 && (digits.len() - k) % 3 == 0 { out.push_str(lang().group) } out.push(c) }
    out
}
/// Milliseconds: whole ones, for short times a digit or two after the point.
fn ms(ns: u64) -> String {
    let v = ns as f64 / 1e6;
    if v >= 9.95 { return count(v.round() as u64) }
    if ns == 0 { return "0".into() }
    if v < 0.005 { return format!("<0{}01", lang().point) }
    let t = if v < 0.095 { format!("{v:.2}") } else { format!("{v:.1}") };
    t.trim_end_matches('0').trim_end_matches('.').replace('.', lang().point)
}
pub fn time(ns: u64) -> String { t!("{n} мс", n = ms(ns)) }
fn percent(part: u64, all: u64) -> u64 { if all == 0 { 0 } else { (part as f64 * 100.0 / all as f64).round() as u64 } }

/// A button without an edge: an icon in colour and a word.
fn flat(ui: &mut Ui, l: &Look, pic: &str, ink: Color32, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 32.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    icon(ui, pos2(r.left() + 19.0, r.center().y), pic, 18.0, ink);
    ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, l.text);
    look::focus(ui, &e, l);
    look::named(e, egui::Role::Button, label)
}
/// The line with the title: what stands after it, and buttons from the right side.
fn head(ui: &mut Ui, l: &Look, title: &str, about: &str, right: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
        ui.label(RichText::new(title).font(bold(18.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(about).color(l.muted)).truncate()));
        });
    });
}
/// Great numbers with a word under each.
fn sums(ui: &mut Ui, l: &Look, v: &[(String, String, Color32)]) {
    ui.add_space(12.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    let mut x = r.left();
    for (sum, word, ink) in v {
        let a = ui.painter().layout_no_wrap(sum.clone(), bold(20.0), *ink);
        let b = ui.painter().layout_no_wrap(word.clone(), sans(13.0), l.muted);
        let w = a.size().x.max(b.size().x);
        ui.painter().galley(pos2(x, r.top() + 14.0 - a.size().y / 2.0), a, *ink);
        ui.painter().galley(pos2(x, r.top() + 39.0 - b.size().y / 2.0), b, l.muted);
        x += w + 32.0;
    }
    ui.add_space(17.0);
}

const HEAD: f32 = 32.0;
const HIGH: f32 = 36.0;
/// Columns of a table: a title and how far the right side of its numbers is from the right side of the table.
type Columns<'a> = &'a [(&'a str, f32)];
/// How much narrower the columns are in a narrow window.
fn tight(width: f32) -> f32 { (width / 1000.0).clamp(0.6, 1.0) }
fn header(ui: &mut Ui, l: &Look, first: &str, columns: Columns) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
    look::text(ui, pos2(r.left(), r.center().y), first, bold(SMALL), l.muted, 200.0);
    for (t, at) in columns { number(ui, l.muted, r, at * tight(r.width()), t, bold(SMALL)) }
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, l.line));
}
fn number(ui: &Ui, ink: Color32, r: Rect, at: f32, t: &str, font: egui::FontId) { ui.painter().text(pos2(r.right() - at, r.center().y), egui::Align2::RIGHT_CENTER, t, font, ink); }
/// A row with its line below.
fn row(ui: &mut Ui, l: &Look, on: bool) -> (Rect, Response) {
    let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
    if on || e.hovered() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); }
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, l.line));
    (r, e)
}

impl Tempo {
    /// Columns: calls, own time with its bar after it, the last one.
    const COLUMNS: [f32; 3] = [513.0, 376.0, 12.0];
    const BAR: f32 = 150.0;
    const BOTH: [f32; 5] = [528.0, 444.0, 298.0, 176.0, 12.0];

    pub fn board(&self) -> Option<&Arc<Board>> { self.boards.get(self.now) }
    pub fn compares(&self) -> bool { self.versus.is_some() }
    /// What was brought: seen at once, alone or beside the one that is seen.
    pub fn put(&mut self, b: Board, why: Why) {
        self.boards.push(Arc::new(b));
        let last = self.boards.len() - 1;
        if why == Why::Against { return self.compare(last) }
        (self.now, self.versus, self.at, self.zoom, self.tip) = (last, None, 0, 0, 0);
        (self.tab, self.beside) = (Tab::Methods, true);
        self.find.clear();
    }
    /// The one that was made earlier stands first.
    fn compare(&mut self, other: usize) {
        let made = |k: usize| &self.boards[k].data.made;
        let pair = if made(other) <= made(self.now) { (other, self.now) } else { (self.now, other) };
        self.set_pair(pair)
    }
    fn set_pair(&mut self, pair: (usize, usize)) { self.versus = Some(Versus { pair, rows: self.boards[pair.0].against(&self.boards[pair.1]) }) }

    fn items(&self) -> &[Item] {
        let Some(b) = self.board() else { return &[] };
        match self.tab { Tab::Methods | Tab::Flame => &b.methods, Tab::Lines => &b.lines, Tab::Queries => &b.queries }
    }
    /// Looks for rows again when something is different.
    fn seek(&mut self) {
        let key = (self.tab, self.find.trim().to_lowercase(), self.now);
        if self.found.as_ref() == Some(&key) { return }
        self.rows = self.items().iter().enumerate().filter(|(_, x)| key.1.is_empty() || [tr(&x.name), &x.more].iter().any(|t| t.to_lowercase().contains(&key.1))).map(|(k, _)| k).collect();
        (self.found, self.at) = (Some(key), 0);
    }
    pub fn step(&mut self, by: isize) { (self.at, self.reach) = (self.at.saturating_add_signed(by).min(self.rows.len().saturating_sub(1)), true) }
    /// Where the chosen row leads.
    pub fn chosen(&self) -> Option<Place> { self.items().get(*self.rows.get(self.at)?)?.place.clone() }
    /// One step back; false: there is nowhere to go.
    pub fn back(&mut self) -> bool {
        if self.versus.take().is_some() { return true }
        if self.tab == Tab::Flame && self.zoom != 0 { self.zoom = 0; return true }
        !std::mem::take(&mut self.find).is_empty()
    }
    /// What the status says of the one that is seen.
    pub fn told(&self) -> String {
        self.board().map(|b| t!("Замер закончен: {time}, {n} {n|метод|метода|методов}, {m} {m|команда|команды|команд} базы", time = time(b.total.all), n = b.methods.iter().filter(|x| !x.base).count(), m = count(b.commands))).unwrap_or_default()
    }

    pub fn draw(&mut self, ui: &mut Ui, l: &Look) -> Option<Act> {
        let mut act = None;
        Frame::NONE.inner_margin(Margin { left: 24, right: 24, top: 12, bottom: 12 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            if self.versus.is_some() { self.both(ui, l) } else { act = self.one(ui, l) }
        });
        act
    }
    fn one(&mut self, ui: &mut Ui, l: &Look) -> Option<Act> {
        let b = self.board()?.clone();
        let mut act = None;
        let (day, hour) = b.made();
        let about = [&*b.name, &format!("{day} {hour}")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        head(ui, l, t!("Замер производительности"), &about, |ui| {
            if flat(ui, l, icons::DOWNLOAD, l.acc, t!("В файл")).on_hover_text(t!("Сохранить: файл замера, текст или покрытие LCOV")).clicked() { act = Some(Act::Save) }
            let c = flat(ui, l, icons::GIT_COMPARE, l.acc, t!("Сравнить")).on_hover_text(t!("Сравнить с другим замером"));
            let mut other = None;
            egui::Popup::menu(&c).width(360.0).show(|ui| {
                for (k, x) in self.boards.iter().enumerate().rev().filter(|x| x.0 != self.now) {
                    let (day, hour) = x.made();
                    if line(ui, l, Line { icon: icons::GAUGE, label: &format!("{day} {hour}, {}", x.name), note: &time(x.total.all), ..Default::default() }).clicked() { other = Some(k) }
                }
                if line(ui, l, Line { icon: icons::FOLDER_OPEN, label: t!("Открыть замер из файла…"), ..Default::default() }).clicked() { act = Some(Act::Open(Why::Against)) }
            });
            if let Some(k) = other { self.compare(k) }
        });
        let ink = l.text;
        sums(ui, l, &[(time(b.total.all), t!("всего").into(), ink), (time(b.total.db), t!("из них база, {p}%", p = percent(b.total.db, b.total.all)), ink), (count(b.commands), t!("{n|команда|команды|команд} базы", n = b.commands), ink), (format!("{}%", b.share.percent().round()), t!("строк кода выполнено").into(), ink)]);
        act = act.or(self.advice(ui, l, &b));

        ui.allocate_ui_with_layout(vec2(ui.available_width(), HEAD), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, name) in [(Tab::Methods, t!("Все методы")), (Tab::Lines, t!("Строки")), (Tab::Queries, t!("Запросы")), (Tab::Flame, t!("Пламя"))] { if tab(ui, l, name, self.tab == t).clicked() { self.tab = t } }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.field(ui, l));
        });
        ui.add_space(4.0);
        self.seek();
        if self.tab == Tab::Flame { self.flame(ui, l, &b).or(act) } else { self.table(ui, l, &b).or(act) }
    }
    fn field(&mut self, ui: &mut Ui, l: &Look) {
        let wide = ui.available_width().min(240.0);
        if wide < 80.0 { return }
        let edit = egui::TextEdit::singleline(&mut self.find).id(Id::unique("tempo-find")).hint_text(RichText::new(t!("По имени")).color(l.muted)).desired_width(wide).margin(Margin { left: 36, right: 10, top: 7, bottom: 7 });
        let e = ui.scope(|ui| { ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, l.ctl); ui.add_sized([wide, 32.0], edit) }).inner;
        icon(ui, pos2(e.rect.left() + 20.0, e.rect.center().y), icons::SEARCH, 17.0, l.muted);
    }
    /// The same query again and again: where, and how much one query instead would save.
    fn advice(&mut self, ui: &mut Ui, l: &Look, b: &Board) -> Option<Act> {
        let all = &b.data.repeats;
        let r = all.get(self.tip)?;
        let mut act = None;
        let method = b.parts.iter().find(|x| x.full == r.method).map_or(&r.method, |x| &x.name);
        let first = if r.text.is_empty() { t!("Похожих запросов подряд: {n}.", n = count(r.most)) } else { t!("Один и тот же запрос выполнен {n} {n|раз|раза|раз}:", n = count(r.most)) };
        let rest = t!(" {method}, строка {line}. Он выполняется в цикле. Если собрать всё одним запросом, сэкономится примерно {time}.", method, line = r.line, time = time(Board::saved(r)));

        let (go, next) = (t!("К коду"), all.len() > 1);
        let right = ui.painter().layout_no_wrap(go.into(), sans(TEXT), l.text).size().x + 46.0 + if next { 40.0 } else { 0.0 };
        let mut j = egui::text::LayoutJob::default();
        for (t, font) in [(&first, bold(TEXT)), (&rest, sans(TEXT))] { j.append(t, 0.0, egui::TextFormat { font_id: font, color: l.text, ..Default::default() }) }
        j.wrap.max_width = (ui.available_width() - 45.0 - right - 24.0).max(120.0);
        let g = ui.painter().layout_job(j);

        let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 22.0).max(54.0)), Sense::hover());
        let r = egui::emath::GuiRounding::round_ui(r);
        look::named(e, egui::Role::Label, &(first + &rest));
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
        // the thick left side bends with the corners
        ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(r.left() + 6.0, r.bottom())).intersect(ui.clip_rect())).rect_filled(r, 6.0, l.warn);
        ui.painter().rect_filled(Rect::from_min_max(r.min + vec2(3.0, 1.0), pos2(r.left() + 12.0, r.bottom() - 1.0)), CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, l.bg);
        icon(ui, pos2(r.left() + 26.0, r.center().y), icons::TRIANGLE_ALERT, 18.0, l.warn);
        ui.painter().galley(pos2(r.left() + 45.0, r.center().y - g.size().y / 2.0), g, l.text);
        let place = Rect::from_min_max(pos2(r.right() - right - 15.0, r.center().y - 16.0), pos2(r.right() - 15.0, r.center().y + 16.0));
        {
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)));
            let x = &all[self.tip];
            if next && icon_button(ui, l, icons::CHEVRON_RIGHT, &t!("Следующее такое место, всего {n}", n = all.len()), false).clicked() { self.tip = (self.tip + 1) % all.len() }
            if flat(ui, l, icons::CORNER_DOWN_LEFT, l.warn, go).clicked() { act = Some(Act::Go(Place { module: x.module.clone(), method: x.method.rsplit('.').next().unwrap_or("").into(), line: x.line })) }
        }
        ui.add_space(16.0);
        act
    }
    fn table(&mut self, ui: &mut Ui, l: &Look, b: &Board) -> Option<Act> {
        let mut act = None;
        let (first, last) = match self.tab { Tab::Lines => (t!("Строка"), t!("С вложенными")), Tab::Queries => (t!("Запрос"), t!("Из них база")), _ => (t!("Метод"), t!("С вложенными")) };
        header(ui, l, first, &[(t!("Вызовов"), Self::COLUMNS[0]), (if self.tab == Tab::Queries { t!("Время") } else { t!("Своё время") }, Self::COLUMNS[1]), (last, Self::COLUMNS[2])]);
        if self.rows.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new(if self.find.trim().is_empty() { t!("За это время код не выполнялся") } else { t!("Ничего не найдено") }).color(l.muted));
            return None
        }
        let items = match self.tab { Tab::Lines => &b.lines, Tab::Queries => &b.queries, _ => &b.methods };
        let most = items.first().map_or(1, |x| x.own.max(1));
        let (mut at, reach) = (self.at, std::mem::take(&mut self.reach));

        let high = ui.available_height() - 26.0;
        let mut area = ScrollArea::vertical().id_salt(("tempo", self.tab as u8)).auto_shrink([false, true]).max_height(high);
        if reach { area = area.vertical_scroll_offset(self.scroll.min(at as f32 * HIGH).max((at as f32 + 1.0) * HIGH - high)) }
        self.scroll = area.show_rows(ui, HIGH, self.rows.len(), |ui, seen| for k in seen {
            let x = &items[self.rows[k]];
            let (r, e) = row(ui, l, k == at);
            let near = tight(r.width());
            let [calls, own, all] = Self::COLUMNS.map(|c| c * near);
            let room = r.width() - calls - 80.0;
            let name = look::text(ui, r.left_center(), tr(&x.name), if self.tab == Tab::Queries { mono(13.0) } else { sans(TEXT) }, l.text, room);
            if !x.more.is_empty() { look::text(ui, pos2(r.left() + name + 16.0, r.center().y), &x.more, mono(13.0), l.muted, room - name - 16.0); }
            for (t, at) in [(count(x.times), calls), (time(x.own), own), (time(x.all), all)] { number(ui, l.text, r, at, &t, sans(TEXT)) }
            let wide = (x.own as f32 / most as f32 * Self::BAR * near).max(2.0);
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.right() - own + 12.0, r.center().y - 4.0), vec2(wide, 8.0)), 2.0, if x.db * 2 > x.own { l.warn } else { l.acc });
            look::focus(ui, &e, l);
            let e = look::named(e, egui::Role::Row, tr(&x.name));
            if e.clicked() { at = k }
            if e.double_clicked() { act = x.place.clone().map(Act::Go) }
            e.on_hover_ui(|ui| {
                ui.set_max_width(560.0);
                ui.label(tr(&x.full).chars().take(1500).collect::<String>());
                ui.label(RichText::new(t!("Из них база: {time}", time = time(x.db))).color(l.muted));
                if x.place.is_some() { ui.label(RichText::new(t!("Двойной щелчок или Enter: к коду")).color(l.muted)); }
            });
        }).state.clamped_offset().y;
        self.at = at;

        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
        let mut x = r.left();
        for (ink, t) in [(l.acc, t!("модуль")), (l.warn, t!("база"))] {
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, r.center().y - 3.0), vec2(14.0, 8.0)), 2.0, ink);
            x += 18.0 + look::text(ui, pos2(x + 18.0, r.center().y), t, sans(SMALL), l.muted, 200.0) + 16.0;
        }
        act
    }
    /// Bars one under another: what called what; the width is the time.
    fn flame(&mut self, ui: &mut Ui, l: &Look, b: &Board) -> Option<Act> {
        const STEP: f32 = 30.0;
        struct Seen { bar: usize, x: f32, wide: f32, deep: usize }
        let mut way: Vec<usize> = std::iter::successors(Some(self.zoom.min(b.bars.len() - 1)), |k| (*k > 0).then(|| b.bars[*k].up)).collect();
        way.reverse();
        let (full, find) = (ui.available_width(), self.find.trim().to_lowercase());
        let mut seen: Vec<Seen> = way.iter().enumerate().map(|(deep, bar)| Seen { bar: *bar, x: 0.0, wide: full, deep }).collect();
        // from the zoomed one down, while there is something to see
        let mut k = seen.len() - 1;
        while k < seen.len() {
            let (bar, mut x, wide, deep) = (&b.bars[seen[k].bar], seen[k].x, seen[k].wide, seen[k].deep + 1);
            for kid in &bar.kids {
                let w = wide * (b.bars[*kid].all as f64 / bar.all.max(1) as f64) as f32;
                if w >= 1.0 { seen.push(Seen { bar: *kid, x, wide: w, deep }) }
                x += w;
            }
            k += 1;
        }
        let deep = seen.iter().map(|s| s.deep).max().unwrap_or(0) + 1;

        ui.add_space(4.0);
        let (mut act, mut zoom) = (None, None);
        ScrollArea::vertical().id_salt("flame").auto_shrink([false, true]).max_height(ui.available_height() - 34.0).show(ui, |ui| {
            let (area, e) = ui.allocate_exact_size(vec2(full, deep as f32 * STEP), Sense::click());
            let clip = ui.clip_rect();
            let place = |s: &Seen| Rect::from_min_size(area.min + vec2(s.x, s.deep as f32 * STEP), vec2(s.wide, 26.0));
            let under = e.hover_pos().and_then(|p| seen.iter().find(|s| place(s).contains(p)));
            for s in &seen {
                let (r, bar) = (place(s), &b.bars[s.bar]);
                if !r.intersects(clip) { continue }
                let item = b.parts.get(bar.item);
                let base = item.is_some_and(|x| x.db * 2 > x.own);
                let name = item.map_or(t!("Всё время"), |x| tr(&x.name));
                let dim = !find.is_empty() && !name.to_lowercase().contains(&find);
                let ink = if base { l.bg.lerp_to_gamma(l.warn, 0.28) } else { l.sel };
                let r = Rect::from_min_max(r.min + vec2(1.0, 1.0), pos2((r.right() - 1.0).max(r.left() + 1.5), r.bottom() - 1.0));
                ui.painter().rect_filled(r, 3.0, if dim { l.bg.lerp_to_gamma(ink, 0.4) } else { ink });
                if under.is_some_and(|u| u.bar == s.bar) { ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, l.ctl), egui::StrokeKind::Inside); }
                if s.wide < 30.0 { continue }
                let times = if bar.times > 1 { format!(" × {}", count(bar.times)) } else { String::new() };
                look::text(ui, pos2(r.left() + 7.0, r.center().y), &format!("{name}{times}"), sans(SMALL), if dim { l.muted } else { l.text }, r.width() - 12.0);
            }
            if e.clicked() { zoom = under.map(|u| u.bar) }
            if e.double_clicked() { act = under.and_then(|u| b.parts.get(b.bars[u.bar].item)?.place.clone()).map(Act::Go) }
            let Some(u) = under else { return };
            let bar = &b.bars[u.bar];
            let name = b.parts.get(bar.item).map_or(t!("Всё время"), |x| tr(&x.full));
            e.on_hover_text_at_pointer(format!("{name}\n{}", t!("{time}, {p}% всего; своё: {own}; вызовов: {n}", time = time(bar.all), p = percent(bar.all, b.bars[0].all), own = time(bar.own), n = count(bar.times))));
        });
        if let Some(k) = zoom { self.zoom = k }
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(t!("Ширина: время. Нажмите на часть, чтобы увеличить её; Esc: обратно. Жёлтое: ожидание базы.")).size(13.0).color(l.muted)).truncate());
        act
    }
    /// Two measurements side by side.
    fn both(&mut self, ui: &mut Ui, l: &Look) {
        let Some(v) = &self.versus else { return };
        let (pair, a, b) = (v.pair, self.boards[v.pair.0].clone(), self.boards[v.pair.1].clone());
        let (mut back, mut turn) = (false, false);
        let ((day, hour), (other, last)) = (a.made(), b.made());
        let when = if day == other { t!("{a} и {b}", a = hour, b = last) } else { t!("{a} и {b}", a = format!("{day} {hour}"), b = format!("{other} {last}")) };
        let about = if b.name.is_empty() { when } else { format!("{when}, {}", b.name) };
        head(ui, l, t!("Два замера"), &about, |ui| {
            turn = flat(ui, l, icons::ARROW_LEFT_RIGHT, l.acc, t!("Поменять местами")).clicked();
            back = flat(ui, l, icons::ARROW_LEFT, l.acc, t!("Назад")).on_hover_text("Esc").clicked();
        });
        let (was, now) = (a.total.all, b.total.all);
        let part = if was == 0 { 0 } else { ((now as f64 / was as f64 - 1.0) * 100.0).round() as i64 };
        // two runs of the same code are never equal: a twentieth is noise
        let ink = match part { -4..=4 => l.muted, 1.. => l.err, _ => l.acc };
        let ratio = |a: u64, b: u64| format!("{:.1}", a as f64 / b.max(1) as f64).trim_end_matches(".0").replace('.', lang().point);
        let word = match part { -4..=4 => t!("почти столько же").into(), 1.. => t!("медленнее в {n} раза", n = ratio(now, was)), _ => t!("быстрее в {n} раза", n = ratio(was, now)) };
        sums(ui, l, &[(time(was), t!("было").into(), l.text), (time(now), t!("стало").into(), l.text), (format!("{}{}%", sign(part), part.unsigned_abs()), word, ink)]);

        let c = Self::BOTH;
        header(ui, l, t!("Метод"), &[(t!("Вызовов было"), c[0]), (t!("стало"), c[1]), (t!("Время было"), c[2]), (t!("стало"), c[3]), (t!("Разница"), c[4])]);
        ScrollArea::vertical().id_salt("two").auto_shrink(false).show_rows(ui, HIGH, v.rows.len(), |ui, seen| for x in &v.rows[seen] {
            let (r, e) = row(ui, l, false);
            let near = tight(r.width());
            look::text(ui, r.left_center(), tr(&x.name), sans(TEXT), l.text, r.width() - c[0] * near - 90.0);
            for (t, at) in [count(x.times.0), count(x.times.1), time(x.own.0), time(x.own.1)].iter().zip(c) { number(ui, l.text, r, at * near, t, sans(TEXT)) }
            let more = x.own.1 as i64 - x.own.0 as i64;
            let (far, noise) = (more.unsigned_abs(), x.own.0 / 20);
            // less than a hundredth of a millisecond is nothing
            let t = if far < 10_000 { "0".into() } else { format!("{}{}", sign(more), time(far)) };
            let ink = if far < 10_000 || far < noise { l.muted } else if more > 0 { l.err } else { l.acc };
            number(ui, ink, r, c[4] * near, &t, sans(TEXT));
            look::named(e, egui::Role::Row, tr(&x.name)).on_hover_text(tr(&x.full));
        });
        if turn { self.set_pair((pair.1, pair.0)) }
        if back { self.versus = None }
    }
}
fn sign(n: i64) -> &'static str { match n { 0 => "", 1.. => "+", _ => "−" } }
fn tab(ui: &mut Ui, l: &Look, name: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(name.into(), sans(TEXT), if on { l.text } else { l.muted });
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 30.0), Sense::click());
    if on || e.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
    look::focus(ui, &e, l);
    look::named(e, egui::Role::Tab, name)
}

/// The place of numbers beside code.
pub const BESIDE: f32 = 150.0;
impl Side {
    /// `312×   1 240 мс`; one pass is not told of.
    pub fn told(&self) -> String {
        if self.run.is_none() || self.times == 0 && self.run == Some(true) { return String::new() }
        let times = if self.times == 1 { String::new() } else { format!("{}×", count(self.times)) };
        if self.times == 0 { times } else { format!("{times}   {}", time(self.all)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_are_short() {
        registr::tr::within("ru", || {
            assert_eq!([0, 3_000, 40_000, 400_000, 2_000_000, 2_440_000, 12_600_000, 1_240_000_000].map(ms), ["0", "<0,01", "0,04", "0,4", "2", "2,4", "13", "1\u{a0}240"]);
            assert_eq!(count(1_234_567), "1\u{a0}234\u{a0}567");
        });
    }
    #[test]
    fn beside_a_line_one_pass_is_not_told_of() {
        registr::tr::within("ru", || {
            let side = |times, all, run| Side { run, times, all, hot: false }.told();
            assert_eq!([side(1, 2_000_000, Some(true)), side(312, 3_000_000, Some(true)), side(0, 0, Some(false)), side(0, 0, Some(true)), side(0, 0, None)], ["   2 мс", "312×   3 мс", "0×", "", ""]);
        });
    }
}
