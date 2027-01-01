//! The graph of a configuration: what is linked with what, and where the nodes stand.
use registr::graph::{Field, Graph, Source, Thing};
use registr::meta::{Kind, load};
use std::path::Path;

fn savdo() -> (registr::meta::Config, Graph) {
    let config = load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/savdo"))).unwrap();
    let report = config.find(Kind::Report, "остаткинаскладах").or_else(|| config.objects.iter().position(|object| object.kind == Kind::Report)).unwrap();
    let text = "// Справочники.Контрагенты\nЗапрос = \"ВЫБРАТЬ | РегистрНакопления.Продажи.Обороты\";\nА = Данные.Справочники.Склады;\n";
    let graph = Graph::of(&config, &[Source { owner: Thing::Object(report), text: text.into() }]);
    (config, graph)
}
fn index(graph: &Graph, name: &str) -> usize { graph.nodes.iter().position(|node| node.name == name).unwrap() }

#[test]
fn fields_records_and_queries_are_links() {
    let (_, graph) = savdo();
    let names = |name: &str| graph.near[index(&graph, name)].iter().map(|node| graph.nodes[*node].name.as_str()).collect::<Vec<_>>();
    let sale = names("Реализация");
    assert!(["Товары", "Контрагенты", "Продажи"].iter().all(|name| sale.contains(name)), "types of its fields and its records: {sale:?}");
    let report = graph.nodes.iter().position(|node| node.sort == registr::graph::Sort::Report && !graph.near[index(&graph, &node.name)].is_empty()).unwrap();
    let report = names(&graph.nodes[report].name);
    assert!(report.contains(&"Продажи") && !report.contains(&"Контрагенты") && !report.contains(&"Склады"), "a query, but not a remark or a field: {report:?}");
}

#[test]
fn a_tree_shows_each_thing_once() {
    let (_, graph) = savdo();
    let from = index(&graph, "Реализация");
    let levels = graph.levels(from, 4, |_| true);
    let mut all: Vec<usize> = levels.concat();
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count, "nothing twice");
    assert_eq!(levels[0], [from], "the chosen one is the beginning");
    assert!(levels[1].iter().all(|node| graph.near[from].contains(node)), "then its neighbours");
}

#[test]
fn nodes_find_their_places_and_stand_still() {
    let (_, graph) = savdo();
    let mut field = Field::new(graph.nodes.len());
    let mut steps = 0;
    while !field.is_still() { field.step(&graph, |_| true, None); steps += 1; assert!(steps < 1000, "it has to cool down") }

    let far = |a: usize, b: usize| (field.at[a][0] - field.at[b][0]).hypot(field.at[a][1] - field.at[b][1]);
    let count = graph.nodes.len();
    let nearest = (0..count).flat_map(|a| (0..a).map(move |b| (a, b))).map(|(a, b)| far(a, b)).fold(f32::MAX, f32::min);
    assert!(nearest > 12.0, "nodes do not lie on each other: {nearest}");
    let linked = graph.links.iter().map(|(a, b)| far(*a, *b)).sum::<f32>() / graph.links.len() as f32;
    let all = (0..count).flat_map(|a| (0..a).map(move |b| (a, b))).map(|(a, b)| far(a, b)).sum::<f32>() / (count * (count - 1) / 2) as f32;
    assert!(linked < all, "linked things stand nearer: {linked} and {all}");
}

#[test]
fn a_large_graph_is_fast() {
    let count = 6000;
    let mut graph = Graph { near: vec![vec![]; count], ..Graph::default() };
    for node in 1..count { let other = node * 7 % node.max(1).min(400); graph.links.push((other, node)); graph.near[node].push(other); graph.near[other].push(node) }
    let mut field = Field::new(count);
    let start = std::time::Instant::now();
    for _ in 0..5 { field.step(&graph, |_| true, None) }
    assert!(start.elapsed().as_secs() < 5, "{:?} for five steps", start.elapsed());
    assert!(field.at.iter().flatten().all(|value| value.is_finite()), "places are numbers");
}
