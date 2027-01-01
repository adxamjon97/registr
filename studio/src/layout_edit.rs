//! The editor of a template: the paper with its cells in the middle, names of sections at the left, the chosen cell at the right. The mockup is `docs/yangi-oynalar.html`.
//! The template is changed as a text, see `sheet_draft.rs` of the core.
use crate::icons;
use crate::layout_live::{self as live, Live};
use crate::layout_side as side;
use crate::layouts::{Layout as About, sample};
use crate::look::{self, Look, SMALL, bold, icon_button, plain_button, sans, text};
use crate::paper_view::{Asked, PaperView};
use crate::project::Project;
use crate::sheets::{Draw, paint};
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Event, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Popup, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use registr::form_design::Design;
use registr::pages::{Lay, Paged};
use registr::sheet::{Area, Cell, Data, Fill, Sheet, read_text};
use registr::sheet_draft::{Axis, Change, Draft, typed};
use std::collections::BTreeSet;
use std::sync::Arc;

/// How much bigger than on paper.
const ZOOM: f32 = 1.3;
/// The strip with numbers of columns, that with numbers of rows and that with names of sections.
const HEAD: f32 = 24.0;
const NUMBERS: f32 = 34.0;
const NAMES: f32 = 116.0;
/// Empty rows and columns after the last one, to go on there.
const SPARE: (usize, usize) = (6, 2);

/// What the page asks of the studio.
pub enum Out { Undo, Redo, Save, Say(String), /** Where a module takes this area, or the template itself. */ Code(Option<String>), Picture }
/// What the pointer has taken.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Held { Cells, Lines(Axis), /** The border of a row or a column: its number and where the pointer went down. */ Border(Axis, usize, f32) }

pub struct LayoutPage {
    pub draft: Draft, pub name: String, pub title: String, pub object: Option<usize>,
    pub data: Data, /** What is drawn: parameters by their names or with values of a sample. */ pub drawn: Data, lay: Arc<Lay>,
    design: Design,
    /// Rows and columns that are in the file.
    pub size: (usize, usize),
    /// The chosen cells `[top, left, bottom, right]` and the one where the choice began.
    pub on: [usize; 4], from: (usize, usize),
    /// Whole rows or columns are chosen.
    pub whole: Option<Axis>,
    held: Option<Held>, reveal: bool, /** Where the paper was in the window. */ place: Pos2,
    /// What is typed in the cell now.
    pub typing: Option<String>,
    pub is_sample: bool, /** The code and the document it makes, beside the template. */ pub live: Option<Box<Live>>, /** The page of a printer over the cells: its width and the rows it ends after. */ pub border: (f32, Vec<usize>), preview: Option<PaperView>,
    /// A field whose text was refused: its name, why, what was typed.
    pub bad: Option<(String, String, String)>,
    pub version: usize,
}

impl LayoutPage {
    pub fn open(project: &Project, about: &About) -> Result<Self, String> {
        let draft = Draft::open(&about.path, &project.cfg.lang)?;
        let mut page = Self {
            draft, name: about.name.clone(), title: about.titled(&project.cfg), object: about.object, data: Data::default(), drawn: Data::default(), lay: Arc::new(Lay::of(&Data::default(), &BTreeSet::new())), design: Design::new(project.cfg.clone())?,
            size: (0, 0), on: [0; 4], from: (0, 0), whole: None, held: None, reveal: false, place: Pos2::ZERO, typing: None, is_sample: false, live: None, border: Default::default(), preview: None, bad: None, version: 0,
        };
        page.read()?;
        Ok(page)
    }
    /// The page read anew: the same cells, what can be undone.
    pub fn after(mut self, mut new: Self) -> Self {
        new.draft.keep_steps(&self.draft);
        (new.on, new.from, new.whole, new.is_sample, new.version) = (self.on, self.from, self.whole, self.is_sample, self.version + 1);
        new.live = self.live.take();
        let _ = new.read();
        new
    }
    pub fn dirty(&self) -> bool { self.draft.changed() }
    pub fn read(&mut self) -> Result<(), String> {
        self.data = read_text(&self.design.interp.cfg, self.draft.path(), self.draft.text())?;
        self.size = (self.data.rows.len(), self.data.rows.iter().map(|row| row.cols.len()).max().unwrap_or(0));
        self.border = border_of(&self.data);
        self.redraw();
        self.version += 1;
        Ok(())
    }
    /// The picture of the paper.
    pub fn redraw(&mut self) {
        let mut data = self.filled(self.is_sample);
        let (rows, columns) = (self.size.0 + SPARE.0, self.size.1 + SPARE.1);
        let wide = |own: &Vec<f32>| { let mut own = own.clone(); own.resize(columns, data.width); std::rc::Rc::new(own) };
        let main = wide(&self.data.rows.iter().map(|row| &row.cols).max_by_key(|own| own.len()).map(|own| own.to_vec()).unwrap_or_default());
        for row in &mut data.rows { row.cols = if row.cols.len() == self.size.1 || row.cols.is_empty() { main.clone() } else { wide(&row.cols) } }
        data.rows.resize(rows, registr::sheet::Row { cols: main, ..Default::default() });
        // cells under a joined one are known to the picture
        let joined: Vec<(usize, usize, (usize, usize))> = data.rows.iter().enumerate().flat_map(|(row, own)| own.cells.iter().filter(|(_, cell)| cell.span != (0, 0)).map(move |(column, cell)| (row, *column, cell.span))).collect();
        for (top, left, (right, down)) in joined {
            for (row, column) in (top..=(top + down).min(rows - 1)).flat_map(|row| (left..=left + right).map(move |column| (row, column))) { if data.rows[row].cells.get(&column).is_none() { data.rows[row].cells.insert(column, Cell::default()); } }
        }
        self.lay = Arc::new(Lay::of(&data, &BTreeSet::new()));
        self.drawn = data;
    }
    /// The document with names of parameters, or with values as a module would put them.
    fn filled(&self, with_values: bool) -> Data {
        let interp = &self.design.interp;
        let value = |name: &str, format: &str| {
            let value = sample(&interp.cfg, self.object, name);
            let shown = if format.is_empty() { interp.text(&value) } else { interp.format(&value, format).and_then(|value| interp.text(&value)) };
            shown.unwrap_or_default()
        };
        let mut data = self.data.clone();
        for row in &mut data.rows {
            for (_, cell) in row.cells.iter_mut() {
                match (cell.fill, with_values) {
                    (Fill::Param, _) if cell.param.is_empty() => {}
                    (Fill::Param, true) => cell.text = value(&cell.param, &cell.style.format),
                    (Fill::Param, false) => cell.text = format!("<{}>", cell.param),
                    (Fill::Template, true) => cell.text = {
                        let mut parts = cell.text.split('[');
                        let mut told = parts.next().unwrap_or("").to_string();
                        for part in parts { match part.split_once(']') { Some((name, rest)) => { told.push_str(&value(name, "")); told.push_str(rest) } None => { told.push('['); told.push_str(part) } } }
                        told
                    },
                    _ => {}
                }
            }
        }
        data
    }
    /// Columns go out of the paper.
    pub fn is_wider(&self) -> bool { self.lay.lefts.iter().filter_map(|edges| edges.get(self.size.1)).fold(0.0_f32, |most, edge| most.max(*edge)) > self.border.0 + 1.0 }
    /// The cell at the corner of what is chosen.
    pub fn cell(&self) -> Option<&Cell> { self.data.rows.get(self.on[0])?.cells.get(&self.on[1]) }
    pub fn style(&self, row: usize, column: usize) -> registr::sheet::Style { self.data.rows.get(row).and_then(|own| own.cells.get(&column)).map(|cell| (*cell.style).clone()).unwrap_or_default() }
    /// What a person would type into the cell: a parameter stands in angle brackets.
    pub fn told(&self) -> String { self.cell().map(|cell| if cell.param.is_empty() { cell.text.clone() } else { format!("<{}>", cell.param) }).unwrap_or_default() }
    /// Whether one cell is chosen, be it a joined one.
    pub fn is_one(&self) -> bool { let [top, left, bottom, right] = self.on; (top, left) == (bottom, right) || self.cell().is_some_and(|cell| cell.span == (right - left, bottom - top)) }
    /// Names of areas that the first chosen row belongs to.
    pub fn areas(&self) -> Vec<(String, Area)> { self.data.names.iter().filter(|(_, area)| area.rows.is_some_and(|rows| (rows.0..=rows.1).contains(&self.on[0])) && area.cols.is_none_or(|columns| (columns.0..=columns.1).contains(&self.on[1]))).cloned().collect() }
    pub fn pick(&mut self, row: usize, column: usize) {
        let (row, column) = self.data.owner(row, column);
        let span = self.data.rows.get(row).and_then(|own| own.cells.get(&column)).map_or((0, 0), |cell| cell.span);
        (self.from, self.on, self.whole, self.bad) = ((row, column), [row, column, row + span.1, column + span.0], None, None);
    }
    /// From the first chosen cell to this one.
    fn reach(&mut self, row: usize, column: usize) {
        let (from, whole) = (self.from, self.whole);
        self.on = match whole {
            Some(Axis::Rows) => [from.0.min(row), 0, from.0.max(row), self.size.1.saturating_sub(1)],
            Some(Axis::Columns) => [0, from.1.min(column), self.size.0.saturating_sub(1), from.1.max(column)],
            None => [from.0.min(row), from.1.min(column), from.0.max(row), from.1.max(column)],
        };
    }
    pub fn pick_whole(&mut self, axis: Axis, from: usize, till: usize) {
        (self.whole, self.from, self.bad) = (Some(axis), (from, from), None);
        self.reach(till, till);
    }
    /// A change of the template. `false`: it was refused, `at` says by which field.
    pub fn edit(&mut self, at: &str, words: &str, act: impl FnOnce(&mut Draft) -> Result<(), String>) -> bool {
        let was = self.draft.text().len();
        let old = self.draft.text().to_string();
        match act(&mut self.draft).and_then(|()| if was == self.draft.text().len() && old == self.draft.text() { Ok(()) } else { self.read() }) {
            Ok(()) => { self.bad = None; true }
            Err(why) => { self.bad = Some((at.into(), why, words.into())); false }
        }
    }
    pub fn back(&mut self, forward: bool) -> bool {
        let is_done = self.draft.back(forward);
        if is_done { self.bad = None; if let Err(why) = self.read() { self.bad = Some((String::new(), why, String::new())) } }
        is_done
    }
    /// What was typed goes into the cell.
    pub fn say(&mut self, at: &str, words: &str) -> bool {
        let [row, column, ..] = self.on;
        match typed(words) { (Fill::Param, name) => self.edit(at, words, |draft| draft.ask(row, column, name)), (_, words) => self.edit(at, words, |draft| draft.say(row, column, words)) }
    }
    pub fn paint(&mut self, change: impl Fn(&registr::sheet::Style) -> Change) {
        let looks: Vec<Vec<Change>> = (self.on[0]..=self.on[2]).map(|row| (self.on[1]..=self.on[3]).map(|column| change(&self.style(row, column))).collect()).collect();
        let on = self.on;
        self.edit("", "", |draft| draft.paint(on, |row, column| looks[row - on[0]][column - on[1]].clone()));
    }
    /// Lines around what is chosen, inside of it, or none at all.
    pub fn frame(&mut self, is_all: bool, is_on: bool) {
        let on = self.on;
        let side = |is_edge: bool| (is_all || is_edge || !is_on).then_some(is_on);
        self.edit("", "", |draft| draft.paint(on, |row, column| Change::Lines([side(column == on[1]), side(row == on[0]), side(column == on[3]), side(row == on[2])])));
    }
    /// Joins what is chosen, or takes it apart.
    pub fn join(&mut self) {
        let on = self.on;
        let is_joined = self.is_joined();
        if self.edit("", "", |draft| if is_joined { draft.split(on) } else { draft.merge(on) }) && !is_joined { self.pick(on[0], on[1]) }
    }
    pub fn is_joined(&self) -> bool { self.is_one() && self.on[..2] != self.on[2..] }
    pub fn insert(&mut self, axis: Axis, is_after: bool) {
        let (from, till) = if axis == Axis::Rows { (self.on[0], self.on[2]) } else { (self.on[1], self.on[3]) };
        let at = if is_after { till + 1 } else { from };
        if self.edit("", "", |draft| draft.insert(axis, at, till + 1 - from)) { self.pick_whole(axis, at, at + till - from) }
    }
    pub fn remove(&mut self, axis: Axis) {
        let (from, till, size) = if axis == Axis::Rows { (self.on[0], self.on[2], self.size.0) } else { (self.on[1], self.on[3], self.size.1) };
        if from >= size { return }
        if self.edit("", "", |draft| draft.remove(axis, from, till.min(size - 1))) { let at = from.min(if axis == Axis::Rows { self.size.0 } else { self.size.1 }.saturating_sub(1)); self.pick_whole(axis, at, at) }
    }
    pub fn clear(&mut self) { let on = [self.on[0], self.on[1], self.on[2].min(self.size.0.max(1) - 1), self.on[3].min(self.size.1.max(1) - 1)]; if on[0] <= on[2] && on[1] <= on[3] { self.edit("", "", |draft| draft.clear(on)); } }
    /// A name for the chosen rows, columns or cells.
    pub fn name_area(&mut self, name: &str) -> bool {
        let [top, left, bottom, right] = self.on;
        let area = match self.whole { Some(Axis::Columns) => Area { rows: None, cols: Some((left, right)) }, Some(Axis::Rows) => Area { rows: Some((top, bottom)), cols: None }, None => Area { rows: Some((top, bottom)), cols: None } };
        self.edit("area", name, |draft| draft.name_area(name, area))
    }
    pub fn put_picture(&mut self, bytes: &[u8]) { let on = self.on; self.edit("", "", |draft| draft.put_picture(on, bytes).map(|_| ())); }
    /// As it goes to a printer.
    fn look_at_paper(&mut self) {
        let sheet = Sheet::new(self.filled(true));
        let bytes = registr::pdf::write(&Paged::of(&sheet, false), &self.title);
        match registr::pdf_doc::Paper::open(bytes, "") { Ok(paper) => self.preview = Some(PaperView::of(Arc::new(paper), &self.title, "")), Err(why) => self.bad = Some((String::new(), format!("{why:?}"), String::new())) }
    }
    pub fn id(&self, at: &str) -> Id { Id::unique((self.draft.path(), "layout", self.version, self.on, at)) }
    /// Where a cell is on the paper, in points of the window from its corner.
    fn rect(&self, row: usize, column: usize, span: (usize, usize)) -> Rect { let [left, top, right, bottom] = self.lay.place(row, column, span); Rect::from_min_max(pos2(left, top) * ZOOM, pos2(right, bottom) * ZOOM) }
    fn size_of(&self) -> egui::Vec2 { vec2(self.lay.lefts.iter().filter_map(|edges| edges.last().copied()).fold(self.lay.wide, f32::max), self.lay.tops.last().copied().unwrap_or(0.0)) * ZOOM }
    #[cfg(test)]
    pub fn spot(&self, row: usize, column: usize) -> Pos2 { self.place + self.rect(row, column, (0, 0)).center().to_vec2() }
}

/// How wide the page between its margins is, and rows that are the last ones on their pages.
fn border_of(data: &Data) -> (f32, Vec<usize>) {
    let sheet = Sheet::new(data.clone());
    let paged = Paged::of(&sheet, registr::pages::turned(&sheet));
    let wide = paged.paper.room().0 / paged.scale.max(0.1);
    // pages that stand side by side have the same rows
    let ends = paged.pages.iter().step_by(paged.across.max(1)).scan(0, |last, (own, _)| { *last += own.rows.len(); Some(*last - 1) }).collect::<Vec<_>>();
    (wide, ends)
}

pub fn show(ui: &mut Ui, look: &Look, page: &mut LayoutPage, project: &Project, base: &str) -> Vec<Out> {
    let mut out = vec![];
    if let Some(view) = &mut page.preview {
        let is_left = view.keys(ui.ctx());
        if view.draw(ui, look) == Asked::Back || is_left { page.preview = None }
        return out
    }
    Panel::top("layout-bar").exact_size(52.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 10))).show(ui, |ui| bar(ui, look, page, project, &mut out));
    look::rule(ui, ui.available_rect_before_wrap(), look);
    let mut live = page.live.take();
    if let Some(live) = &mut live { live::panes(ui, look, live, page, project, base) } else if ui.available_width() > 640.0 {
        Panel::right("layout-side").exact_size(290.0).resizable(false).show_separator_line(false).frame(Frame::NONE.fill(look.bg).inner_margin(Margin { left: 14, right: 0, top: 12, bottom: 0 })).show(ui, |ui| ScrollArea::vertical().id_salt("layout-side").auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            side::show(ui, look, page, project, &mut out);
        }));
    }
    egui::CentralPanel::default().frame(Frame::NONE.fill(look.side)).show(ui, |ui| {
        if live.is_none() { Panel::bottom("layout-hint").exact_size(46.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(12, 6))).show(ui, |ui| look::caption(ui, look, t!("Имена слева это области в коде: ПолучитьОбласть(\"Строка\"). Параметр пишется в угловых скобках: <Товар>."))); }
        paper(ui, look, page);
    });
    page.live = live.or(page.live.take());
    keys(ui, page);
    if let Some(bad) = page.bad.take_if(|bad| bad.0.is_empty()) { out.push(Out::Say(bad.1)) }
    out
}
fn bar(ui: &mut Ui, look: &Look, page: &mut LayoutPage, project: &Project, out: &mut Vec<Out>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if plain_button(ui, look, icons::PRINTER, t!("Просмотр"), "").clicked() { page.look_at_paper() }
        ui.add_enabled_ui(page.dirty(), |ui| if icon_button(ui, look, icons::SAVE, t!("Сохранить Ctrl+S"), false).clicked() { out.push(Out::Save) });
        ui.add_enabled_ui(page.draft.can_back(true), |ui| if icon_button(ui, look, icons::REDO_2, t!("Повторить Ctrl+Y"), false).clicked() { out.push(Out::Redo) });
        ui.add_enabled_ui(page.draft.can_back(false), |ui| if icon_button(ui, look, icons::UNDO_2, t!("Отменить Ctrl+Z"), false).clicked() { out.push(Out::Undo) });
        ui.add_space(8.0);
        if icon_button(ui, look, icons::IMAGE, t!("Картинка"), false).clicked() { out.push(Out::Picture) }
        let lines = icon_button(ui, look, icons::SQUARE, t!("Рамка"), false);
        Popup::menu(&lines).width(200.0).gap(4.0).show(|ui| {
            for (icon, label, is_all, is_on) in [(icons::GRID_2X2, t!("Все линии"), true, true), (icons::SQUARE, t!("Вокруг"), false, true), (icons::X, t!("Без рамки"), true, false)] {
                if look::line(ui, look, look::Line { icon, label, ..Default::default() }).clicked() { page.frame(is_all, is_on) }
            }
        });
        let is_joined = page.is_joined();
        if icon_button(ui, look, if is_joined { icons::TABLE_CELLS_SPLIT } else { icons::TABLE_CELLS_MERGE }, if is_joined { t!("Разделить ячейку") } else { t!("Объединить ячейки") }, is_joined).clicked() { page.join() }
        ui.add_space(8.0);
        let mut is_live = page.live.is_some();
        if look::switch(ui, look, &mut is_live, "", t!("Код и результат")).changed() { page.live = None; if is_live { page.live = Some(Box::new(Live::open(page, project))) } }
        ui.add_space(8.0);
        let mut is_sample = page.is_sample;
        if look::switch(ui, look, &mut is_sample, "", t!("С примером")).changed() || is_sample != page.is_sample { page.is_sample = is_sample; page.redraw() }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (place, _) = ui.allocate_exact_size(vec2(20.0, 32.0), Sense::hover());
            look::icon(ui, place.center(), icons::LAYOUT_TEMPLATE, 17.0, look.text);
            ui.add(egui::Label::new(egui::RichText::new(&page.title).font(bold(18.0))).truncate());
        });
    });
}

fn paper(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    let outer = ui.available_rect_before_wrap();
    let size = page.size_of();
    let corner = vec2(NAMES + NUMBERS, HEAD);
    // the strips stay, the paper goes under them
    let inner = Rect::from_min_max(outer.min + corner, outer.max);
    let mut lower = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt("layout-paper"));
    let mut scroll = ScrollArea::both().id_salt(page.draft.path()).auto_shrink(false).show(&mut lower, |ui| {
        let (place, touch) = ui.allocate_exact_size(size + vec2(12.0, 12.0), Sense::click_and_drag());
        let at = place.min;
        ui.painter().rect_filled(Rect::from_min_size(at, size), 0.0, if look.dark { paint([30, 32, 36]) } else { Color32::WHITE });
        let clip = ui.clip_rect();
        let from = page.lay.tops.partition_point(|top| at.y + top * ZOOM < clip.top()).saturating_sub(40);
        let till = page.lay.tops.partition_point(|top| at.y + top * ZOOM < clip.bottom()).min(page.lay.rows());
        grid(ui, look, page, at, from..till);
        page.lay.draw(ui.painter(), &page.drawn, from, till, at, ZOOM, look.dark);
        tint(ui, look, page, at, from..till);
        border(ui, look, page, at);
        chosen(ui, look, page, at);
        cells(ui, page, at, &touch);
        touch.context_menu(|ui| menu(ui, look, page));
        write(ui, look, page, at);
        if std::mem::take(&mut page.reveal) { ui.scroll_to_rect(page.rect(page.on[0], page.on[1], (page.on[3] - page.on[1], page.on[2] - page.on[0])).translate(at.to_vec2()).expand(12.0), None) }
        at
    });
    let at = std::mem::take(&mut scroll.inner);
    page.place = at;
    strips(ui, look, page, outer, at);
}
/// Where the paper of a printer ends: to the right, and under the last row of each page.
fn border(ui: &Ui, look: &Look, page: &LayoutPage, at: Pos2) {
    let (wide, ends) = &page.border;
    let size = page.size_of();
    let stroke = Stroke::new(1.5, look.acc.gamma_multiply(0.7));
    let bottom = page.lay.tops.get(page.size.0).copied().unwrap_or(0.0) * ZOOM;
    let right = (wide * ZOOM).min(size.x);
    let dashed = |from: Pos2, till: Pos2| { ui.painter().extend(egui::Shape::dashed_line(&[from, till], stroke, 6.0, 4.0)); };
    if wide * ZOOM < size.x { dashed(pos2(at.x + right, at.y), pos2(at.x + right, at.y + size.y)) }
    // the end of the last page is where the template ends, not where the paper does
    for row in ends.iter().take(ends.len().saturating_sub(1)) { if let Some(top) = page.lay.tops.get(row + 1).filter(|top| **top * ZOOM < bottom) { dashed(pos2(at.x, at.y + top * ZOOM), pos2(at.x + right, at.y + top * ZOOM)) } }
}
/// Thin lines between cells that have no frame of their own.
fn grid(ui: &Ui, look: &Look, page: &LayoutPage, at: Pos2, rows: std::ops::Range<usize>) {
    let pen = Stroke::new(1.0, look.line.gamma_multiply(0.7));
    for row in rows {
        let columns = page.lay.lefts[row].len().saturating_sub(1);
        for column in (0..columns).filter(|column| !page.lay.covered(row, *column)) {
            let span = page.drawn.rows[row].cells.get(&column).map_or((0, 0), |cell| cell.span);
            let place = page.rect(row, column, span).translate(at.to_vec2());
            ui.painter().line_segment([place.right_top(), place.right_bottom()], pen);
            ui.painter().line_segment([place.left_bottom(), place.right_bottom()], pen);
        }
    }
}
/// Parameters are seen among plain texts.
fn tint(ui: &Ui, look: &Look, page: &LayoutPage, at: Pos2, rows: std::ops::Range<usize>) {
    if page.is_sample { return }
    for row in rows { for (column, cell) in page.drawn.rows[row].cells.iter().filter(|(_, cell)| !cell.param.is_empty()) { ui.painter().rect_filled(page.rect(row, *column, cell.span).translate(at.to_vec2()).shrink(1.0), 2.0, look.acc.gamma_multiply(0.12)); } }
}
fn chosen(ui: &Ui, look: &Look, page: &LayoutPage, at: Pos2) {
    let [top, left, bottom, right] = page.on;
    if bottom >= page.lay.rows() { return }
    let place = page.rect(top, left, (right - left, bottom - top)).translate(at.to_vec2());
    if !page.is_one() { ui.painter().rect_filled(place, 0.0, look.acc.gamma_multiply(0.14)); }
    ui.painter().rect_stroke(place, 0.0, Stroke::new(2.0, look.acc), StrokeKind::Middle);
}
/// The cell under a point of the paper.
fn under(page: &LayoutPage, point: egui::Vec2) -> (usize, usize) {
    let row = page.lay.tops.partition_point(|top| *top * ZOOM <= point.y).saturating_sub(1).min(page.lay.rows().max(1) - 1);
    let lefts = &page.lay.lefts[row];
    (row, lefts.partition_point(|left| *left * ZOOM <= point.x).saturating_sub(1).min(lefts.len().max(2) - 2))
}
fn cells(ui: &Ui, page: &mut LayoutPage, at: Pos2, touch: &egui::Response) {
    let Some(point) = touch.interact_pointer_pos() else { if page.held == Some(Held::Cells) { page.held = None } return };
    let (row, column) = under(page, point - at);
    let is_more = ui.input(|input| input.modifiers.shift);
    if touch.double_clicked() { page.pick(row, column); page.typing = Some(page.told()); return }
    if touch.secondary_clicked() { let [top, left, bottom, right] = page.on; if !(top..=bottom).contains(&row) || !(left..=right).contains(&column) { page.pick(row, column) } return }
    if touch.drag_started() {
        let begin = ui.input(|input| input.pointer.press_origin()).unwrap_or(point);
        let (row, column) = under(page, begin - at);
        page.pick(row, column);
        page.held = Some(Held::Cells);
    }
    if touch.clicked() { if is_more { page.whole = None; page.reach(row, column) } else { page.pick(row, column) } }
    if page.held == Some(Held::Cells) { let (from, on) = (page.from, page.on); if (row, column) != from || !page.is_one() { page.reach(row, column) } else { page.on = on } }
    if touch.drag_stopped() { page.held = None }
}
/// The field over the cell while it is typed.
fn write(ui: &mut Ui, look: &Look, page: &mut LayoutPage, at: Pos2) {
    let Some(mut words) = page.typing.take() else { return };
    let span = page.cell().map_or((0, 0), |cell| cell.span);
    let place = page.rect(page.on[0], page.on[1], span).translate(at.to_vec2());
    let place = Rect::from_min_size(place.min, vec2(place.width().max(180.0), place.height().max(26.0)));
    let id = page.id("typing");
    let is_new = ui.data(|data| data.get_temp::<bool>(id)).is_none();
    ui.painter().rect(place, 2.0, look.bg, Stroke::new(2.0, look.acc), StrokeKind::Outside);
    let field = ui.scope_builder(egui::UiBuilder::new().max_rect(place.shrink2(vec2(5.0, 3.0))), |ui| ui.add(egui::TextEdit::singleline(&mut words).id(id).frame(Frame::NONE).margin(Margin::ZERO).desired_width(f32::INFINITY).font(sans(14.0)))).inner;
    if is_new { field.request_focus(); ui.data_mut(|data| data.insert_temp(id, true)); page.typing = Some(words); return }
    if !field.lost_focus() { page.typing = Some(words); return }
    ui.data_mut(|data| data.remove_temp::<bool>(id));
    let (is_dropped, is_down, is_right) = ui.input(|input| (input.key_pressed(Key::Escape), input.key_pressed(Key::Enter), input.key_pressed(Key::Tab)));
    if is_dropped { return }
    if words != page.told() && !page.say("", &words) { return }
    if is_down { page.step(1, 0) } else if is_right { page.step(0, 1) }
}
impl LayoutPage {
    /// The next cell: a joined one is passed as a whole.
    fn step(&mut self, down: isize, right: isize) {
        let [top, left, bottom, side] = self.on;
        let row = if down > 0 { bottom + 1 } else { top.saturating_sub((down < 0) as usize) };
        let column = if right > 0 { side + 1 } else { left.saturating_sub((right < 0) as usize) };
        self.pick(row.min(self.lay.rows().max(1) - 1), column.min(self.size.1 + SPARE.1 - 1));
        self.reveal = true;
    }
}
fn menu(ui: &mut Ui, look: &Look, page: &mut LayoutPage) {
    ui.set_min_width(230.0);
    let mut line = |icon, label: &str, tint| look::line(ui, look, look::Line { icon, label, tint, ..Default::default() }).clicked();
    let axis = page.whole;
    if axis != Some(Axis::Columns) {
        if line(icons::PLUS, t!("Строка выше"), None) { page.insert(Axis::Rows, false) }
        if line(icons::PLUS, t!("Строка ниже"), None) { page.insert(Axis::Rows, true) }
        if line(icons::TRASH_2, t!("Удалить строки"), Some(look.err)) { page.remove(Axis::Rows) }
    }
    if axis != Some(Axis::Rows) {
        if line(icons::PLUS, t!("Колонка слева"), None) { page.insert(Axis::Columns, false) }
        if line(icons::PLUS, t!("Колонка справа"), None) { page.insert(Axis::Columns, true) }
        if line(icons::TRASH_2, t!("Удалить колонки"), Some(look.err)) { page.remove(Axis::Columns) }
    }
    if line(icons::ERASER, t!("Очистить"), None) { page.clear() }
}
/// Numbers of columns above, numbers of rows and names of sections at the left.
fn strips(ui: &mut Ui, look: &Look, page: &mut LayoutPage, outer: Rect, at: Pos2) {
    let top = Rect::from_min_max(pos2(outer.left() + NAMES + NUMBERS, outer.top()), pos2(outer.right(), outer.top() + HEAD));
    let left = Rect::from_min_max(pos2(outer.left(), outer.top() + HEAD), pos2(outer.left() + NAMES + NUMBERS, outer.bottom()));
    let ink = ui.painter().clone();
    ink.rect_filled(Rect::from_min_max(outer.min, top.right_bottom()), 0.0, look.side);
    ink.rect_filled(left, 0.0, look.side);
    let [first, begin, last, end] = page.on;
    // columns as most rows have them
    let edges = page.lay.main();
    let over = ink.with_clip_rect(top.intersect(ink.clip_rect()));
    for column in 0..edges.len().saturating_sub(1) {
        let place = Rect::from_min_max(pos2(at.x + edges[column] * ZOOM, top.top()), pos2(at.x + edges[column + 1] * ZOOM, top.bottom()));
        if (begin..=end).contains(&column) { over.rect_filled(place, 0.0, look.sel); }
        over.vline(place.right(), place.y_range(), Stroke::new(1.0, look.line));
        over.text(place.center(), Align2::CENTER_CENTER, column + 1, sans(SMALL), if column < page.size.1 { look.muted } else { look.ctl });
    }
    let beside = ink.with_clip_rect(left.intersect(ink.clip_rect()));
    for row in 0..page.lay.rows() {
        let place = Rect::from_min_max(pos2(left.right() - NUMBERS, at.y + page.lay.tops[row] * ZOOM), pos2(left.right(), at.y + page.lay.tops[row + 1] * ZOOM));
        if place.bottom() < left.top() || place.top() > left.bottom() { continue }
        if (first..=last).contains(&row) { beside.rect_filled(place, 0.0, look.sel); }
        beside.hline(place.x_range(), place.bottom(), Stroke::new(1.0, look.line));
        beside.text(place.center(), Align2::CENTER_CENTER, row + 1, sans(SMALL), if row < page.size.0 { look.muted } else { look.ctl });
    }
    sections(ui, look, page, left, at);
    // the strips are pressed and dragged
    for (axis, strip) in [(Axis::Columns, top), (Axis::Rows, Rect::from_min_max(pos2(left.right() - NUMBERS, left.top()), left.max))] { strip_of(ui, look, page, axis, strip, at, &edges) }
}
fn sections(ui: &mut Ui, look: &Look, page: &mut LayoutPage, left: Rect, at: Pos2) {
    let mut names: Vec<(String, (usize, usize))> = page.data.names.iter().filter_map(|(name, area)| area.rows.filter(|_| area.cols.is_none()).map(|rows| (name.clone(), rows))).collect();
    names.sort_by_key(|(_, rows)| (rows.0, std::cmp::Reverse(rows.1)));
    let mut ends: Vec<usize> = vec![];
    for (name, (from, till)) in names {
        // sections inside of others stand deeper
        ends.retain(|end| *end >= from);
        let deep = ends.len() as f32;
        ends.push(till);
        if from >= page.lay.rows() { continue }
        let place = Rect::from_min_max(pos2(left.left() + 6.0 + deep * 10.0, at.y + page.lay.tops[from] * ZOOM + 1.0), pos2(left.right() - NUMBERS - 4.0, at.y + page.lay.tops[(till + 1).min(page.lay.rows())] * ZOOM - 1.0));
        let seen = place.intersect(left);
        if seen.height() < 6.0 { continue }
        let touch = look::named(ui.interact(seen, Id::unique((page.draft.path(), "section", &name)), Sense::click()), egui::Role::Button, &name);
        let is_on = page.whole == Some(Axis::Rows) && page.on[0] == from && page.on[2] == till;
        let ink = ui.painter().with_clip_rect(seen);
        ink.rect_filled(place, 4.0, if is_on { look.sel } else if touch.hovered() { look.hover } else { look.bg });
        ink.rect_filled(Rect::from_min_size(place.min, vec2(3.0, place.height())), 1.0, look.acc);
        let line = (seen.top() + 11.0).min(place.center().y.max(seen.top() + 11.0));
        ink.with_clip_rect(seen).text(pos2(place.left() + 8.0, if place.height() < 24.0 { place.center().y } else { line }), Align2::LEFT_CENTER, &name, sans(SMALL), look.text);
        if touch.on_hover_text(&name).clicked() { page.pick_whole(Axis::Rows, from, till) }
    }
}
fn strip_of(ui: &mut Ui, look: &Look, page: &mut LayoutPage, axis: Axis, strip: Rect, at: Pos2, edges: &[f32]) {
    let touch = ui.interact(strip, Id::unique((page.draft.path(), "strip", axis == Axis::Rows)), Sense::click_and_drag());
    let along = |point: Pos2| if axis == Axis::Rows { point.y - at.y } else { point.x - at.x };
    let marks: Vec<f32> = if axis == Axis::Rows { page.lay.tops.clone() } else { edges.to_vec() };
    let number = |place: f32| marks.partition_point(|mark| *mark * ZOOM <= place).saturating_sub(1).min(marks.len().max(2) - 2);
    let border = |place: f32| marks.iter().enumerate().skip(1).find(|(_, mark)| (**mark * ZOOM - place).abs() < 4.0).map(|(at, _)| at - 1);
    let shape = if axis == Axis::Rows { CursorIcon::ResizeRow } else { CursorIcon::ResizeColumn };
    if touch.hover_pos().is_some_and(|point| border(along(point)).is_some()) || matches!(page.held, Some(Held::Border(own, ..)) if own == axis) { ui.ctx().set_cursor_icon(shape) }
    touch.context_menu(|ui| menu(ui, look, page));
    let Some(point) = touch.interact_pointer_pos() else { return };
    if touch.secondary_clicked() { let own = number(along(point)); let is_in = page.whole == Some(axis) && if axis == Axis::Rows { (page.on[0]..=page.on[2]).contains(&own) } else { (page.on[1]..=page.on[3]).contains(&own) }; if !is_in { page.pick_whole(axis, own, own) } return }
    if touch.drag_started() {
        let begin = along(ui.input(|input| input.pointer.press_origin()).unwrap_or(point));
        page.held = Some(match border(begin) { Some(own) => Held::Border(axis, own, begin), None => { let own = number(begin); page.pick_whole(axis, own, own); Held::Lines(axis) } });
    }
    if touch.clicked() {
        let own = number(along(point));
        if ui.input(|input| input.modifiers.shift) && page.whole == Some(axis) { page.reach(own, own) } else { page.pick_whole(axis, own, own) }
    }
    match page.held {
        Some(Held::Lines(own)) if own == axis => { let own = number(along(point)); page.reach(own, own) }
        Some(Held::Border(own, line, begin)) if own == axis => {
            let now = (marks[line + 1] * ZOOM + along(point) - begin).max(marks[line] * ZOOM + 4.0);
            let ink = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("layout-border")));
            if axis == Axis::Rows { ink.hline(strip.left()..=strip.right() + 600.0, at.y + now, Stroke::new(1.0, look.acc)); } else { ink.vline(at.x + now, strip.top()..=strip.bottom() + 600.0, Stroke::new(1.0, look.acc)); }
            if touch.drag_stopped() { page.stretch(axis, line, now / ZOOM - marks[line], marks[line + 1] - marks[line]) }
        }
        _ => {}
    }
    if touch.drag_stopped() { page.held = None }
}
impl LayoutPage {
    /// A line gets another size on the paper; chosen lines get it together.
    fn stretch(&mut self, axis: Axis, line: usize, now: f32, was: f32) {
        let (from, till) = match (self.whole, axis) { (Some(own), Axis::Columns) if own == axis && (self.on[1]..=self.on[3]).contains(&line) => (self.on[1], self.on[3]), (Some(own), Axis::Rows) if own == axis && (self.on[0]..=self.on[2]).contains(&line) => (self.on[0], self.on[2]), _ => (line, line) };
        match axis {
            Axis::Columns => {
                let old = self.drawn.rows.last().and_then(|row| row.cols.get(line)).copied().unwrap_or(self.drawn.width);
                let width = (old * now / was.max(1.0)).round().max(1.0) as u32;
                self.edit("", "", |draft| draft.set_width(from, till, Some(width)));
            }
            Axis::Rows => { let height = registr::pages::high_in_file(now).round().max(1.0) as u32; self.edit("", "", |draft| draft.set_height(from, till, Some(height))); }
        }
    }
}
fn keys(ui: &Ui, page: &mut LayoutPage) {
    if page.typing.is_some() || ui.ctx().text_edit_focused() || Popup::is_any_open(ui.ctx()) || ui.memory(|memory| memory.top_modal_layer().is_some()) { return }
    let hit = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
    for (key, down, right) in [(Key::ArrowUp, -1, 0), (Key::ArrowDown, 1, 0), (Key::ArrowLeft, 0, -1), (Key::ArrowRight, 0, 1), (Key::Tab, 0, 1)] {
        if key != Key::Tab && hit(Modifiers::SHIFT, key) {
            // the far corner goes, the first cell stays
            let [top, left, bottom, side] = page.on;
            let (row, column) = (if page.from.0 == top { bottom } else { top }, if page.from.1 == left { side } else { left });
            page.reach(row.saturating_add_signed(down).min(page.lay.rows().max(1) - 1), column.saturating_add_signed(right).min(page.size.1 + SPARE.1 - 1));
        }
        if hit(Modifiers::NONE, key) { page.step(down, right) }
    }
    if hit(Modifiers::NONE, Key::Delete) { page.clear() }
    if hit(Modifiers::NONE, Key::F2) || hit(Modifiers::NONE, Key::Enter) { page.typing = Some(page.told()); return }
    // a letter begins a new text
    let typed: String = ui.input(|input| input.events.iter().filter_map(|event| if let Event::Text(words) = event { Some(words.as_str()) } else { None }).collect());
    if !typed.is_empty() && !typed.chars().all(char::is_control) { page.typing = Some(typed) }
}
pub fn head(ui: &mut Ui, look: &Look, words: &str) { ui.add_space(8.0); let place = crate::object::area(ui, 20.0); text(ui, pos2(place.left(), place.top() + 8.0), words, sans(SMALL), look.muted, place.width()); }
