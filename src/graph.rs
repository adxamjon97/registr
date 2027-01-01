//! How things of a configuration hold together: a graph of objects and common modules. A link comes from a type of a field, from records of a document, from a journal, a subscription, and from what modules and queries name.
use crate::meta::{Config, Kind};
use std::collections::{BTreeSet, HashMap};

/// Colours of the graph: things of one sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sort { Catalog, Document, Register, Report, Module, Other }
impl Sort {
    pub const ALL: [Self; 6] = [Self::Catalog, Self::Document, Self::Register, Self::Report, Self::Module, Self::Other];
    #[must_use]
    pub fn of(kind: Kind) -> Self {
        match kind {
            Kind::Catalog | Kind::Chart | Kind::Accounts | Kind::CalcTypes | Kind::Enum => Self::Catalog,
            Kind::Document | Kind::Journal | Kind::Process | Kind::Task => Self::Document,
            Kind::Accum | Kind::Info | Kind::Ledger | Kind::Calc | Kind::Recalc | Kind::Sequence => Self::Register,
            Kind::Report | Kind::Processor => Self::Report,
            Kind::Constant | Kind::Exchange | Kind::Points => Self::Other,
        }
    }
}

/// What a node stands for: a number among the objects or the common modules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing { Object(usize), Module(usize) }
#[derive(Clone, Debug)]
pub struct Node { pub thing: Thing, pub name: String, pub sort: Sort }
#[derive(Clone, Debug, Default)]
pub struct Graph { pub nodes: Vec<Node>, /** Pairs of nodes, the smaller number first, each once. */ pub links: Vec<(usize, usize)>, /** Neighbours of each node. */ pub near: Vec<Vec<usize>> }

/// A module and whose it is.
pub struct Source { pub owner: Thing, pub text: String }

impl Graph {
    #[must_use]
    pub fn of(config: &Config, modules: &[Source]) -> Self {
        let is_shown = |object: usize| !matches!(config.objects[object].kind, Kind::Points | Kind::Recalc);
        let mut nodes: Vec<Node> = (0..config.objects.len()).filter(|object| is_shown(*object)).map(|object| { let own = &config.objects[object]; Node { thing: Thing::Object(object), name: own.name.clone(), sort: Sort::of(own.kind) } }).collect();
        nodes.extend(config.modules.iter().enumerate().map(|(index, module)| Node { thing: Thing::Module(index), name: module.0.clone(), sort: Sort::Module }));

        let place: HashMap<Thing, usize> = nodes.iter().enumerate().map(|(index, node)| (node.thing, index)).collect();
        let mut links = BTreeSet::new();
        let mut link = |from: Thing, to: Thing| if let (Some(from), Some(to)) = (place.get(&from), place.get(&to)) { if from != to { links.insert((*from.min(to), *from.max(to))); } };
        for (index, object) in config.objects.iter().enumerate() {
            let fields = object.fields.iter().chain(object.tabs.iter().flat_map(|table| &table.fields));
            // a field of any reference says nothing of the thing
            let types = fields.map(|field| &field.ty).chain([&object.value_type]).filter(|ty| ty.refs.len() <= MANY).flat_map(|ty| ty.refs.iter().copied());
            types.chain(object.registers.iter().copied()).chain(object.documents.iter().copied()).chain(object.chart).for_each(|other| link(Thing::Object(index), Thing::Object(other)));
        }
        let by_name: HashMap<String, usize> = config.modules.iter().enumerate().map(|(index, module)| (module.0.to_lowercase(), index)).collect();
        for subscription in config.subscriptions.iter().filter(|subscription| subscription.sources.len() <= MANY) {
            let module = subscription.handler.split('.').rev().nth(1).and_then(|name| by_name.get(&name.to_lowercase()));
            if let Some(module) = module { subscription.sources.iter().for_each(|source| link(Thing::Object(*source), Thing::Module(*module))) }
        }
        for source in modules { named(config, &by_name, &source.text, |other| link(source.owner, other)) }

        let mut near = vec![vec![]; nodes.len()];
        for (from, to) in &links { near[*from].push(*to); near[*to].push(*from) }
        Self { nodes, links: links.into_iter().collect(), near }
    }

    /// Levels of the tree that begins with a node: each thing once, on the level nearest to the beginning.
    #[must_use]
    pub fn levels(&self, from: usize, depth: usize, is_seen: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
        let mut passed = vec![false; self.nodes.len()];
        let mut levels = vec![vec![from]];
        passed[from] = true;
        while levels.len() < depth {
            let mut next = vec![];
            for node in levels.last().into_iter().flatten() {
                for other in self.near[*node].iter().copied().filter(|other| is_seen(*other)) { if !std::mem::replace(&mut passed[other], true) { next.push(other) } }
            }
            if next.is_empty() { break }
            levels.push(next);
        }
        levels
    }
}
/// A type or a subscription with more objects than this is of everything.
const MANY: usize = 12;

/// Things a module names: `Справочники.Товары`, `РегистрНакопления.Продажи` in a query, `ОбщийМодуль.Метод(`. Remarks are not read.
fn named(config: &Config, modules: &HashMap<String, usize>, text: &str, mut found: impl FnMut(Thing)) {
    let is_letter = |letter: char| letter.is_alphanumeric() || letter == '_';
    for line in text.lines().filter(|line| line.contains('.')) {
        let line = line.trim_start();
        if line.starts_with("//") { continue }
        let mut from = 0;
        while let Some(dot) = line[from..].find('.').map(|at| from + at) {
            from = dot + 1;
            let begin = line[..dot].char_indices().rev().take_while(|(_, letter)| is_letter(*letter)).last().map_or(dot, |(at, _)| at);
            if begin == dot || line[..begin].ends_with('.') { continue }
            let word = line[begin..dot].to_lowercase();
            let rest = &line[from..];
            let next = &rest[..rest.find(|letter| !is_letter(letter)).unwrap_or(rest.len())];
            if let Some(module) = modules.get(&word) { found(Thing::Module(*module)); continue }
            let kind = Kind::ALL.into_iter().find(|kind| kind.plural() == word).or_else(|| Kind::by_word(&word));
            if let Some(object) = kind.and_then(|kind| config.find(kind, &next.to_lowercase())) { found(Thing::Object(object)) }
        }
    }
}

/// Where the nodes stand. Nodes push each other away, a link pulls its two together, the middle pulls all; it cools down and then stands still.
#[derive(Clone, Debug, Default)]
pub struct Field { pub at: Vec<[f32; 2]>, speed: Vec<[f32; 2]>, heat: f32 }
/// How long a link wants to be.
const LINK: f32 = 90.0;
const PUSH: f32 = 2600.0;
/// Colder than this nothing is seen to move.
const COLD: f32 = 0.004;

impl Field {
    /// Places of a sunflower: no two in one.
    #[must_use]
    pub fn new(count: usize) -> Self {
        let place = |index: usize| { let (turn, far) = (index as f32 * 2.399_963, 14.0 * (index as f32 + 0.5).sqrt()); [turn.cos() * far, turn.sin() * far] };
        Self { at: (0..count).map(place).collect(), speed: vec![[0.0; 2]; count], heat: 1.0 }
    }
    #[must_use]
    pub fn is_still(&self) -> bool { self.heat < COLD }
    /// Something has changed: it moves again.
    pub fn warm(&mut self, heat: f32) { self.heat = self.heat.max(heat) }

    /// One step. `held`: the node a person drags; `is_seen`: nodes whose sort is shown.
    pub fn step(&mut self, graph: &Graph, is_seen: impl Fn(usize) -> bool, held: Option<usize>) {
        let nodes: Vec<usize> = (0..self.at.len()).filter(|node| is_seen(*node)).collect();
        let tree = Quad::of(&self.at, &nodes);
        let mut force = vec![[0.0_f32; 2]; self.at.len()];
        for node in &nodes {
            let place = self.at[*node];
            let push = tree.push(place);
            force[*node] = [push[0] * PUSH - place[0] * 0.06, push[1] * PUSH - place[1] * 0.06];
        }
        for (from, to) in graph.links.iter().filter(|(from, to)| is_seen(*from) && is_seen(*to)) {
            let (a, b) = (self.at[*from], self.at[*to]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let far = dx.hypot(dy).max(1.0);
            // what has many links is not torn by each of them
            let (many_a, many_b) = (graph.near[*from].len() as f32, graph.near[*to].len() as f32);
            let pull = (far - LINK) / far * 0.5 / many_a.min(many_b).max(1.0);
            let share = many_a / (many_a + many_b);
            for (axis, delta) in [dx, dy].into_iter().enumerate() { force[*from][axis] += delta * pull * (1.0 - share) * 2.0; force[*to][axis] -= delta * pull * share * 2.0 }
        }
        for node in nodes.into_iter().filter(|node| held != Some(*node)) {
            for axis in 0..2 {
                self.speed[node][axis] = ((self.speed[node][axis] + force[node][axis] * self.heat) * 0.6).clamp(-60.0, 60.0);
                self.at[node][axis] += self.speed[node][axis];
            }
        }
        self.heat *= 0.977;
    }
}

/// Squares of the plane with their weight: far nodes push together as one (Barnes and Hut, 1986).
struct Quad { cells: Vec<Cell> }
#[derive(Clone, Copy, Default)]
struct Cell { side: f32, weight: f32, middle: [f32; 2], /** The first of its four parts; 0: it has none. */ parts: usize }
const PARTS: usize = 4;
/// Deeper than this nodes stand in one place.
const DEEPEST: usize = 24;

impl Quad {
    fn of(at: &[[f32; 2]], nodes: &[usize]) -> Self {
        let reach = nodes.iter().flat_map(|node| at[*node]).fold(1.0_f32, |most, value| most.max(value.abs()));
        let mut quad = Self { cells: vec![Cell { side: reach * 2.0, ..Cell::default() }] };
        for node in nodes { quad.add(at[*node], reach) }
        for cell in &mut quad.cells { if cell.weight > 0.0 { cell.middle = cell.middle.map(|sum| sum / cell.weight) } }
        quad
    }
    fn add(&mut self, place: [f32; 2], reach: f32) {
        let (mut now, mut centre, mut half) = (0, [0.0_f32; 2], reach);
        for _ in 0..DEEPEST {
            let was = self.cells[now];
            let cell = &mut self.cells[now];
            cell.weight += 1.0;
            for axis in 0..2 { cell.middle[axis] += place[axis] }
            if was.weight == 0.0 { return }
            if was.parts == 0 {
                let first = self.cells.len();
                self.cells.extend([Cell { side: half, ..Cell::default() }; PARTS]);
                self.cells[now].parts = first;
                // the one that stood here alone goes into its part
                let old = &mut self.cells[first + Self::part(was.middle, centre)];
                (old.weight, old.middle) = (was.weight, was.middle);
            }
            let part = Self::part(place, centre);
            half /= 2.0;
            for (axis, value) in centre.iter_mut().enumerate() { *value += if part >> axis & 1 == 1 { half } else { -half } }
            now = self.cells[now].parts + part;
        }
        self.cells[now].weight += 1.0;
        for axis in 0..2 { self.cells[now].middle[axis] += place[axis] }
    }
    fn part(place: [f32; 2], centre: [f32; 2]) -> usize { usize::from(place[0] >= centre[0]) + 2 * usize::from(place[1] >= centre[1]) }
    /// How all others push what stands here.
    fn push(&self, place: [f32; 2]) -> [f32; 2] {
        let (mut push, mut open) = ([0.0_f32; 2], vec![0]);
        while let Some(index) = open.pop() {
            let cell = self.cells[index];
            if cell.weight == 0.0 { continue }
            let (dx, dy) = (place[0] - cell.middle[0], place[1] - cell.middle[1]);
            let far = dx * dx + dy * dy;
            if cell.parts != 0 && cell.side * cell.side > far * 0.8 { open.extend(cell.parts..cell.parts + PARTS); continue }
            let strength = cell.weight / (far + 60.0);
            let length = far.sqrt().max(1.0);
            push = [push[0] + dx / length * strength.min(1.0), push[1] + dy / length * strength.min(1.0)];
        }
        push
    }
}
