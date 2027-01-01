//! The page «Граф»: things of the configuration as points, their links as lines. They find their places by themselves or stand as a tree of the chosen one. The mockup is `docs/yangi-oynalar.html`.
use crate::icons;
use crate::list::bar::segment;
use crate::look::{self, Look, SMALL, bold, main_button, sans};
use crate::project::{self, Project};
use eframe::egui::{self, Align, Color32, CursorIcon, Key, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use registr::graph::{Field, Graph, Sort, Source, Thing};
use registr::t;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

pub enum Out { Object(usize), Module(usize) }

/// How a person looks at the plane: its point in the middle of the page and how near it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View { middle: [f32; 2], near: f32 }
impl View {
    const NEAR: std::ops::RangeInclusive<f32> = 0.03..=4.0;
    fn to_screen(self, place: [f32; 2], page: Rect) -> Pos2 { page.center() + vec2((place[0] - self.middle[0]) * self.near, (place[1] - self.middle[1]) * self.near) }
    fn to_plane(self, at: Pos2, page: Rect) -> [f32; 2] { [(at.x - page.center().x) / self.near + self.middle[0], (at.y - page.center().y) / self.near + self.middle[1]] }
    /// Nearer or farther; what is under the pointer stays there.
    fn zoomed(self, times: f32, at: Pos2, page: Rect) -> Self {
        let near = (self.near * times).clamp(*Self::NEAR.start(), *Self::NEAR.end());
        let under = self.to_plane(at, page);
        Self { near, middle: [under[0] - (at.x - page.center().x) / near, under[1] - (at.y - page.center().y) / near] }
    }
    /// The whole of these places on the page, with a room for names.
    fn whole(places: impl Iterator<Item = [f32; 2]>, page: Rect) -> Option<Self> {
        let reach = places.fold(None::<[f32; 4]>, |reach, [x, y]| Some(reach.map_or([x, y, x, y], |[left, top, right, bottom]| [left.min(x), top.min(y), right.max(x), bottom.max(y)])))?;
        let (wide, high) = (reach[2] - reach[0] + 1.0, reach[3] - reach[1] + 1.0);
        let near = ((page.width() - 140.0).max(80.0) / wide).min((page.height() - 90.0).max(80.0) / high).clamp(*Self::NEAR.start(), 2.2);
        Some(Self { middle: [(reach[0] + reach[2]) / 2.0, (reach[1] + reach[3]) / 2.0], near })
    }
}

pub struct Panel {
    of: Option<Arc<Project>>, coming: Option<Receiver<Graph>>, graph: Graph, field: Field,
    /// Places of the tree, on their way to `goal`; `None`: the node is not in the tree.
    tree: Vec<Option<[f32; 2]>>, goal: Vec<Option<[f32; 2]>>, is_tree: bool,
    view: Option<View>, /** A person has moved the plane: it is not fitted any more. */ is_moved: bool,
    hidden: Vec<Sort>, picked: Option<usize>, held: Option<usize>, sought: String,
}
impl Default for Panel {
    fn default() -> Self {
        Self { of: None, coming: None, graph: Graph::default(), field: Field::default(), tree: vec![], goal: vec![], is_tree: false, view: None, is_moved: false, hidden: vec![], picked: None, held: None, sought: String::new() }
    }
}

fn ink(sort: Sort, look: &Look) -> Color32 {
    let (dark, light) = match sort {
        Sort::Catalog => (0x4c_c3_8a, 0x0f_7a_4c),
        Sort::Document => (0x4f_9f_e8, 0x0b_63_c4),
        Sort::Register => (0xe3_9a_1f, 0x9a_64_00),
        Sort::Report => (0xc9_8b_d6, 0x8a_2a_a0),
        Sort::Module => (0x9d_a1_a5, 0x63_68_6d),
        Sort::Other => (0xe0_8a_7a, 0xa3_3f_2c),
    };
    let [_, red, green, blue] = (if look.dark { dark } else { light } as u32).to_be_bytes();
    Color32::from_rgb(red, green, blue)
}
fn name(sort: Sort) -> &'static str {
    match sort { Sort::Catalog => t!("Справочники"), Sort::Document => t!("Документы"), Sort::Register => t!("Регистры"), Sort::Report => t!("Отчёты"), Sort::Module => t!("Модули"), Sort::Other => t!("Другое") }
}
/// The card at the right.
const CARD: f32 = 250.0;
/// The tree does not grow by another level when it has more things than this.
const FULL: usize = 120;

impl Panel {
    /// Reads the configuration anew when it is another one; modules are read beside the window.
    pub fn take(&mut self, project: &Arc<Project>, ctx: &egui::Context) {
        if self.of.as_ref().is_some_and(|own| Arc::ptr_eq(own, project)) { return }
        self.of = Some(project.clone());
        let (sender, coming) = channel();
        let (project, ctx) = (project.clone(), ctx.clone());
        std::thread::spawn(move || {
            let owner = |index: usize| project.files[index].object.map(Thing::Object).or_else(|| (index < project.cfg.modules.len()).then_some(Thing::Module(index)));
            let sources: Vec<Source> = (0..project.files.len()).filter_map(|index| Some(Source { owner: owner(index)?, text: std::fs::read_to_string(&project.files[index].path).ok()? })).collect();
            let _ = sender.send(Graph::of(&project.cfg, &sources));
            ctx.request_repaint();
        });
        self.coming = Some(coming);
    }

    fn receive(&mut self) {
        let Some(graph) = self.coming.as_ref().and_then(|coming| coming.try_recv().ok()) else { return };
        self.coming = None;
        let old: std::collections::HashMap<String, [f32; 2]> = self.graph.nodes.iter().zip(&self.field.at).map(|(node, at)| (node.name.clone(), *at)).collect();
        let picked = self.picked.map(|node| self.graph.nodes[node].name.clone());
        self.field = Field::new(graph.nodes.len());
        for (node, at) in graph.nodes.iter().zip(&mut self.field.at) { if let Some(was) = old.get(&node.name) { *at = *was } }
        self.graph = graph;
        // the thing with the most links is a good beginning
        self.picked = picked.and_then(|name| self.graph.nodes.iter().position(|node| node.name == name)).or_else(|| (0..self.graph.nodes.len()).max_by_key(|node| self.graph.near[*node].len()));
        self.held = None;
        self.plant();
    }

    fn is_seen(&self, node: usize) -> bool { !self.hidden.contains(&self.graph.nodes[node].sort) }

    /// Places of the tree of the chosen thing.
    fn plant(&mut self) {
        let count = self.graph.nodes.len();
        self.goal = vec![None; count];
        let Some(picked) = self.picked.filter(|node| self.is_seen(*node)) else { self.tree = vec![None; count]; return };
        let mut levels = self.graph.levels(picked, 4, |node| self.is_seen(node));
        while levels.len() > 2 && levels.iter().map(Vec::len).sum::<usize>() > FULL { levels.pop(); }
        for (depth, level) in levels.iter().enumerate() {
            for (index, node) in level.iter().enumerate() { self.goal[*node] = Some([depth as f32 * 260.0, (index as f32 - (level.len() - 1) as f32 / 2.0) * 40.0]) }
        }
        let start = self.tree.get(picked).copied().flatten().unwrap_or([0.0; 2]);
        self.tree = (0..count).map(|node| self.goal[node].map(|_| self.tree.get(node).copied().flatten().unwrap_or(start))).collect();
        self.is_moved &= !self.is_tree;
    }

    fn pick(&mut self, node: usize) { self.picked = Some(node); self.plant() }

    /// One step of what moves; whether anything still does.
    fn step(&mut self) -> bool {
        if self.is_tree {
            let mut is_moving = false;
            for (at, goal) in self.tree.iter_mut().zip(&self.goal) {
                let (Some(at), Some(goal)) = (at, goal) else { continue };
                for axis in 0..2 { let left = goal[axis] - at[axis]; is_moving |= left.abs() > 0.5; at[axis] += if left.abs() > 0.5 { left * 0.2 } else { left } }
            }
            return is_moving;
        }
        if self.field.is_still() { return false }
        let (hidden, nodes) = (&self.hidden, &self.graph.nodes);
        self.field.step(&self.graph, |node| !hidden.contains(&nodes[node].sort), self.held);
        true
    }
    fn place(&self, node: usize) -> Option<[f32; 2]> { if !self.is_seen(node) { None } else if self.is_tree { self.tree[node] } else { Some(self.field.at[node]) } }

    pub fn draw(&mut self, ui: &mut Ui, look: &Look) -> Option<Out> {
        self.receive();
        self.head(ui, look);
        let page = ui.available_rect_before_wrap();
        if self.coming.is_some() && self.graph.nodes.is_empty() {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new(t!("Читаю модули…")).color(look.muted)));
            return None;
        }
        if self.step() { ui.ctx().request_repaint() }
        let has_card = page.width() > 640.0;
        let plane = if has_card { Rect::from_min_max(page.min, pos2(page.right() - CARD - 12.0, page.bottom())) } else { page };
        let opened = self.plane(ui, look, page, plane);
        let shown = if has_card { self.card(ui, look, page) } else { None };
        opened.or(shown)
    }

    fn head(&mut self, ui: &mut Ui, look: &Look) {
        // half of a window has no room for all of it in one line
        let is_narrow = ui.available_width() < 860.0;
        let margin = Margin { left: 16, right: 12, top: 2, bottom: 6 };
        egui::Frame::NONE.inner_margin(margin).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.set_height(32.0);
            ui.label(egui::RichText::new(t!("Граф")).font(bold(look::TEXT)));
            let (things, links) = (self.graph.nodes.len(), self.graph.links.len());
            ui.label(egui::RichText::new(t!("{things} {things|объект|объекта|объектов}, {links} {links|связь|связи|связей}", things, links)).size(SMALL).color(look.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let modes = [("", t!("Авто")), ("", t!("Дерево"))];
                if let Some(mode) = segment(ui, look, ui.scope_id().with("graph-mode"), "", &modes, usize::from(self.is_tree), false) { (self.is_tree, self.is_moved) = (mode == 1, false); self.plant() }
                if !is_narrow { self.sorts(ui, look, true) }
            });
        }));
        if is_narrow { egui::Frame::NONE.inner_margin(margin).show(ui, |ui| ui.horizontal_wrapped(|ui| self.sorts(ui, look, false))); }
    }

    /// What kinds of things are seen; a line that is filled from the right takes them from the end.
    fn sorts(&mut self, ui: &mut Ui, look: &Look, is_from_end: bool) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let mut present: Vec<Sort> = Sort::ALL.into_iter().filter(|sort| self.graph.nodes.iter().any(|node| node.sort == *sort)).collect();
        if is_from_end { present.reverse() }
        for sort in present {
            if chip(ui, look, name(sort), ink(sort, look), !self.hidden.contains(&sort)).clicked() {
                if let Some(at) = self.hidden.iter().position(|own| *own == sort) { self.hidden.remove(at); } else { self.hidden.push(sort) }
                self.field.warm(0.5);
                self.plant();
            }
        }
    }

    /// The plane itself; a double press opens a thing.
    fn plane(&mut self, ui: &mut Ui, look: &Look, page: Rect, free: Rect) -> Option<Out> {
        let response = look::named(ui.interact(page, ui.scope_id().with("graph"), Sense::click_and_drag()), egui::Role::Canvas, t!("Граф"));
        let nodes: Vec<(usize, [f32; 2])> = (0..self.graph.nodes.len()).filter_map(|node| Some((node, self.place(node)?))).collect();
        if !self.is_moved || self.view.is_none() {
            let targets: Box<dyn Iterator<Item = [f32; 2]>> = if self.is_tree { Box::new(self.goal.iter().flatten().copied()) } else { Box::new(nodes.iter().map(|(_, at)| *at)) };
            if let Some(view) = View::whole(targets, free) { self.view = Some(View { middle: [view.middle[0] + (page.center().x - free.center().x) / view.near, view.middle[1]], ..view }) }
        }
        let mut view = self.view?;
        let hover = ui.input(|input| input.pointer.hover_pos()).filter(|at| page.contains(*at) && response.contains_pointer());
        if let Some(at) = hover {
            let (wheel, pinch) = ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
            if wheel != 0.0 || pinch != 1.0 { view = view.zoomed(if pinch != 1.0 { pinch } else { (wheel / 300.0).exp2() }, at, page); self.is_moved = true }
        }

        let size = |node: usize| (4.0 + (self.graph.near[node].len() as f32).sqrt() * 1.9) * view.near.clamp(0.35, 1.3);
        let nearest = |at: Pos2| nodes.iter().map(|(node, place)| (*node, view.to_screen(*place, page).distance(at) - size(*node))).filter(|(_, far)| *far < 6.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(node, _)| node);
        let under = hover.and_then(nearest);
        if under.is_some() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand) }

        // a node goes with the pointer, the plane when there is none
        if response.drag_started() { self.held = response.interact_pointer_pos().map(|at| at - ui.input(|input| input.pointer.press_origin().map_or(Vec2::ZERO, |from| at - from))).and_then(nearest) }
        if response.dragged() {
            match self.held {
                Some(node) => if let Some(at) = response.interact_pointer_pos() {
                    let place = view.to_plane(at, page);
                    if self.is_tree { self.goal[node] = Some(place); self.tree[node] = Some(place) } else { self.field.at[node] = place; self.field.warm(0.25) }
                    self.is_moved = true;
                },
                None => { let by = response.drag_delta(); view.middle = [view.middle[0] - by.x / view.near, view.middle[1] - by.y / view.near]; self.is_moved = true }
            }
        }
        if response.drag_stopped() { self.held = None }
        self.view = Some(view);
        self.paint(ui, look, page, view, &nodes, under, &size);

        let opened = under.filter(|_| response.double_clicked()).map(|node| self.open(node));
        if let Some(node) = under.filter(|_| response.clicked()) { if self.is_tree { self.pick(node) } else { self.picked = Some(node); self.plant() } }
        opened
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, ui: &Ui, look: &Look, page: Rect, view: View, nodes: &[(usize, [f32; 2])], under: Option<usize>, size: &impl Fn(usize) -> f32) {
        let painter = ui.painter().with_clip_rect(page);
        let mut screen = vec![None; self.graph.nodes.len()];
        for (node, place) in nodes { screen[*node] = Some(view.to_screen(*place, page)) }
        let centre = under.or(self.picked).filter(|node| screen[*node].is_some());
        let is_near = |node: usize| centre.is_none_or(|centre| centre == node || self.graph.near[centre].contains(&node));

        for is_own in [false, true] {
            for (from, to) in self.graph.links.iter().filter(|(from, to)| (Some(*from) == centre || Some(*to) == centre) == is_own) {
                let (Some(start), Some(end)) = (screen[*from], screen[*to]) else { continue };
                if !page.intersects(Rect::from_two_pos(start, end)) { continue }
                let stroke = if is_own { Stroke::new(1.6, centre.map_or(look.acc, |centre| ink(self.graph.nodes[centre].sort, look))) } else { Stroke::new(1.0, look.ctl.gamma_multiply(if self.graph.links.len() > 900 { 0.16 } else { 0.32 })) };
                if self.is_tree {
                    let bend = (start.x + end.x) / 2.0;
                    painter.add(Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke([start, pos2(bend, start.y), pos2(bend, end.y), end], false, Color32::TRANSPARENT, stroke)));
                } else { painter.line_segment([start, end], stroke); }
            }
        }
        for (node, at) in screen.iter().enumerate().filter_map(|(node, at)| Some((node, (*at)?))).filter(|(_, at)| page.expand(20.0).contains(*at)) {
            let shade = ink(self.graph.nodes[node].sort, look);
            painter.circle_filled(at, size(node), if is_near(node) { shade } else { shade.gamma_multiply(0.5) });
            if self.picked == Some(node) { painter.circle_stroke(at, size(node) + 2.0, Stroke::new(2.0, look.text)); }
        }

        // names: what is chosen first, then things with many links; a name that would lie on another is left out
        let mut order: Vec<usize> = nodes.iter().map(|(node, _)| *node).filter(|node| screen[*node].is_some_and(|at| page.contains(at))).collect();
        order.sort_by_key(|node| (Some(*node) != centre, centre.is_some() && !is_near(*node), std::cmp::Reverse(self.graph.near[*node].len())));
        let mut taken: Vec<Rect> = vec![];
        for node in order {
            if taken.len() >= NAMES { break }
            let Some(at) = screen[node] else { continue };
            let is_centre = Some(node) == centre;
            let words = painter.layout_no_wrap(self.graph.nodes[node].name.clone(), if is_centre { bold(13.0) } else { sans(12.0) }, if is_near(node) { look.text } else { look.muted });
            let corner = pos2(at.x - words.size().x / 2.0, at.y + size(node) + 3.0);
            let place = Rect::from_min_size(corner, words.size()).expand2(vec2(3.0, 0.0));
            if !is_centre && taken.iter().any(|other| other.intersects(place)) { continue }
            taken.push(place);
            painter.galley(corner, words, look.text);
        }
    }

    fn open(&self, node: usize) -> Out { match self.graph.nodes[node].thing { Thing::Object(object) => Out::Object(object), Thing::Module(module) => Out::Module(module) } }

    /// What is chosen, with its neighbours: the same graph for those who work with the keyboard.
    fn card(&mut self, ui: &mut Ui, look: &Look, page: Rect) -> Option<Out> {
        let place = Rect::from_min_size(pos2(page.right() - CARD - 12.0, page.top() + 8.0), vec2(CARD, (page.height() - 24.0).max(120.0)));
        let mut opened = None;
        let mut next = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(place).id_salt("graph-card"), |ui| egui::Frame::NONE.fill(look.side).stroke(Stroke::new(1.0, look.line)).corner_radius(8).inner_margin(12).show(ui, |ui| {
            ui.set_width(CARD - 24.0);
            look::field(ui, look, "graph-find", t!("Найти"), &mut self.sought);
            ui.add_space(8.0);
            let low = self.sought.trim().to_lowercase();
            let is_search = !low.is_empty();
            let picked = self.picked;
            let shown: Vec<usize> = if is_search { (0..self.graph.nodes.len()).filter(|node| self.graph.nodes[*node].name.to_lowercase().contains(&low)).take(200).collect() } else { picked.map(|node| self.graph.near[node].clone()).unwrap_or_default() };
            if !is_search {
                let Some(node) = picked else { ui.label(egui::RichText::new(t!("Нажмите на точку")).color(look.muted)); return };
                let own = &self.graph.nodes[node];
                ui.add(egui::Label::new(egui::RichText::new(&own.name).font(bold(16.0))).wrap());
                ui.label(egui::RichText::new(format!("{}, {}", self.kind(node), t!("{links} {links|связь|связи|связей}", links = shown.len()))).size(SMALL).color(look.muted));
                ui.add_space(8.0);
            }
            let room = (ui.available_height() - if is_search { 0.0 } else { 48.0 }).max(60.0);
            ScrollArea::vertical().id_salt("graph-near").max_height(room).show_rows(ui, look::ROW, shown.len(), |ui, rows| for node in &shown[rows] {
                let own = &self.graph.nodes[*node];
                if look::line(ui, look, look::Line { icon: self.icon(*node), tint: Some(ink(own.sort, look)), label: &own.name, ..Default::default() }).clicked() { next = Some(*node) }
            });
            if is_search { if shown.is_empty() { ui.label(egui::RichText::new(t!("Ничего не найдено")).color(look.muted)); } return }
            ui.add_space(8.0);
            if let Some(node) = picked { if main_button(ui, look, icons::EXTERNAL_LINK, t!("Открыть"), t!("Двойной щелчок по точке")).clicked() { opened = Some(self.open(node)) } }
        }));
        if let Some(node) = next {
            self.sought.clear();
            if !self.is_seen(node) { let sort = self.graph.nodes[node].sort; self.hidden.retain(|own| *own != sort); self.field.warm(0.5) }
            self.pick(node);
        }
        if ui.input(|input| input.key_pressed(Key::Escape)) { self.sought.clear() }
        opened
    }
    fn icon(&self, node: usize) -> &'static str { match (self.graph.nodes[node].thing, &self.of) { (Thing::Object(object), Some(project)) => project.cfg.objects.get(object).map_or(icons::BOX, |own| project::icon(own.kind)), _ => icons::BRACES } }
    fn kind(&self, node: usize) -> &'static str { match (self.graph.nodes[node].thing, &self.of) { (Thing::Object(object), Some(project)) => project.cfg.objects.get(object).map_or("", |own| registr::tr::tr(own.kind.ru())), _ => t!("Общий модуль") } }
}
/// More names than this are not read by anybody.
const NAMES: usize = 160;

/// A sort of things: its colour, its name, whether it is shown.
fn chip(ui: &mut Ui, look: &Look, name: &str, ink: Color32, is_on: bool) -> egui::Response {
    let words = ui.painter().layout_no_wrap(name.into(), sans(13.0), if is_on { look.text } else { look.muted });
    let (place, response) = ui.allocate_exact_size(vec2(words.size().x + 34.0, 28.0), Sense::click());
    ui.painter().rect(place, 14.0, if response.hovered() { look.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, if is_on { look.ctl } else { look.line }), egui::StrokeKind::Inside);
    let dot = pos2(place.left() + 15.0, place.center().y);
    if is_on { ui.painter().circle_filled(dot, 4.5, ink); } else { ui.painter().circle_stroke(dot, 4.0, Stroke::new(1.0, look.ctl)); }
    ui.painter().galley(pos2(place.left() + 24.0, place.center().y - words.size().y / 2.0), words, look.text);
    look::focus(ui, &response, look);
    let label = name.to_string();
    response.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, is_on, &label));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 800.0, y: 600.0 } };
    #[test]
    fn what_is_under_the_pointer_stays_when_it_comes_nearer() {
        let view = View { middle: [10.0, -20.0], near: 1.0 };
        let at = pos2(200.0, 500.0);
        let place = view.to_plane(at, PAGE);
        assert!(view.zoomed(2.0, at, PAGE).to_screen(place, PAGE).distance(at) < 0.01, "the same place under the pointer");
    }
    #[test]
    fn the_whole_graph_is_on_the_page() {
        let places = [[-3000.0, 0.0], [500.0, 900.0], [0.0, -900.0]];
        let view = View::whole(places.into_iter(), PAGE).unwrap();
        assert!(places.iter().all(|place| PAGE.contains(view.to_screen(*place, PAGE))), "{view:?}");
        assert_eq!(View::whole(std::iter::empty(), PAGE), None, "nothing to show");
    }
}
