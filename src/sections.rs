//! Subsystems with their command interface, and the sections of a window made of them.
use crate::interp::Interp;
use crate::meta::{Config, N, child, named, parse, read, txt, words};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// `Подсистема`
#[derive(Debug)]
pub struct Subsystem {
    pub name: String, pub title: String,
    /// The name in a role: `subsystem.продажи.subsystem.заказы`.
    pub path: String,
    /// «Включать в командный интерфейс», and not hidden by the command interface for everybody.
    pub shown: bool,
    /// Objects of the content in the order of its commands, those whose command to open is hidden for everybody are in `hidden`.
    pub items: Vec<usize>, pub hidden: Vec<usize>,
    pub parts: Vec<Subsystem>,
}

/// What a command interface says: names in lower case.
#[derive(Default)]
struct Commands { hidden: HashSet<String>, order: Vec<String> }
fn commands(p: &Path) -> Result<Commands, String> {
    let mut o = Commands::default();
    if !p.exists() { return Ok(o) }
    let t = read(p)?;
    let d = parse(p, &t)?;
    let r = d.root_element();
    let of = |list: &str| child(r, list).into_iter().flat_map(|l| l.children()).filter(|x| x.is_element()).collect::<Vec<N>>();
    let name = |x: &N| x.attribute("name").unwrap_or("").to_lowercase();
    for x in of("CommandsVisibility").iter().chain(&of("SubsystemsVisibility")) { if child(*x, "Visibility").is_some_and(|v| txt(v, "Common") == "false") { o.hidden.insert(name(x)); } }
    o.order = of("CommandsOrder").iter().map(name).chain(of("SubsystemsOrder").iter().map(|x| x.text().unwrap_or("").trim().to_lowercase())).collect();
    Ok(o)
}
/// `names`: in the order of the metadata. `dir`: the folder that has `Subsystems` and `Ext`.
fn read_parts(cfg: &Config, dir: &Path, names: &[String], above: &str) -> Result<Vec<Subsystem>, String> {
    let mut v = vec![];
    for n in names {
        let p = dir.join("Subsystems").join(format!("{n}.xml"));
        if !p.exists() { continue }
        let t = read(&p)?;
        let d = parse(&p, &t)?;
        let Some(o) = d.root_element().children().find(|c| c.is_element()) else { continue };
        let Some(pr) = child(o, "Properties") else { continue };
        let (own, path) = (p.with_extension(""), format!("{above}subsystem.{}", n.to_lowercase()));
        let c = commands(&own.join("Ext/CommandInterface.xml"))?;
        let mut items = vec![];
        for m in child(pr, "Content").into_iter().flat_map(|c| c.children()).filter_map(|x| named(cfg, x.text()?)) { if !items.contains(&m) { items.push(m) } }
        // `Document.Заказ.StandardCommand.OpenList`, of a report it is `Open`
        let is_open = |s: &str, m: usize| { let o = &cfg.objects[m]; s.strip_prefix(&format!("{}.{}.standardcommand.open", o.kind.tag().to_lowercase(), o.low)).is_some_and(|x| matches!(x, "" | "list")) };
        let (hidden, mut items): (Vec<_>, Vec<_>) = items.into_iter().partition(|m| c.hidden.iter().any(|s| is_open(s, *m)));
        items.sort_by_key(|m| c.order.iter().position(|s| is_open(s, *m)).unwrap_or(usize::MAX));
        let title = child(pr, "Synonym").map(|s| words(s, &cfg.lang)).filter(|s| !s.is_empty()).unwrap_or_else(|| n.clone());
        v.push(Subsystem { name: n.clone(), title, shown: txt(pr, "IncludeInCommandInterface") != "false", items, hidden, parts: read_parts(cfg, &own, &children(o), &format!("{path}."))?, path });
    }
    let c = commands(&dir.join("Ext/CommandInterface.xml"))?;
    for s in &mut v { s.shown &= !c.hidden.contains(&s.path) }
    v.sort_by_key(|s| c.order.iter().position(|x| *x == s.path).unwrap_or(usize::MAX));
    Ok(v)
}
fn children(o: N) -> Vec<String> { child(o, "ChildObjects").into_iter().flat_map(|c| c.children()).filter(|x| x.tag_name().name() == "Subsystem").filter_map(|x| Some(x.text()?.trim().to_string())).collect() }
pub(crate) fn load(cfg: &Config) -> Result<Vec<Subsystem>, String> {
    let p = cfg.root.join("Configuration.xml");
    if !p.exists() { return Ok(vec![]) }
    let t = read(&p)?;
    let d = parse(&p, &t)?;
    let names = d.root_element().children().find(|c| c.is_element()).map(children).unwrap_or_default();
    read_parts(cfg, &cfg.root, &names, "")
}

/// A section of the window: what its user may open, in groups.
#[derive(Debug, Clone)]
pub struct Section { pub title: String, /** Of a subsystem, not of all objects of a kind. */ pub own: bool, pub groups: Vec<(String, Vec<usize>)> }
impl Section { pub fn has(&self, m: usize) -> bool { self.groups.iter().any(|g| g.1.contains(&m)) } }

/// Sections as the configuration has them, the last one is «Все объекты». Without subsystems: a section for each kind.
pub fn interface(i: &Interp) -> Vec<Section> {
    let kinds = crate::ui::sections(i);
    let open: HashMap<usize, usize> = kinds.iter().enumerate().flat_map(|(n, k)| k.1.iter().map(move |m| (*m, n))).collect();
    let mut v: Vec<Section> = vec![];
    for s in &i.cfg.subsystems {
        let mut c = Section { title: s.title.clone(), own: true, groups: vec![] };
        collect(i, s, &open, &kinds, &mut c, true);
        if !c.groups.is_empty() { v.push(c) }
    }
    let all = |title: &str, k: &(&'static str, Vec<usize>)| Section { title: title.into(), own: false, groups: vec![(k.0.to_string(), k.1.clone())] };
    if v.is_empty() { return kinds.iter().map(|k| all(k.0, k)).collect() }
    if !kinds.is_empty() { v.push(Section { title: "Все объекты".into(), own: false, groups: kinds.iter().map(|k| (k.0.to_string(), k.1.clone())).collect() }) }
    v
}
/// The things of the subsystem itself go by kinds, those of each part under its title.
fn collect(i: &Interp, s: &Subsystem, open: &HashMap<usize, usize>, kinds: &[(&'static str, Vec<usize>)], c: &mut Section, top: bool) {
    if !s.shown || !i.can_named("view", &s.path) { return }
    let items: Vec<usize> = s.items.iter().copied().filter(|m| open.contains_key(m) && !c.has(*m)).collect();
    if top { for (n, k) in kinds.iter().enumerate() { let g: Vec<usize> = items.iter().copied().filter(|m| open[m] == n).collect(); if !g.is_empty() { c.groups.push((k.0.to_string(), g)) } } } else if !items.is_empty() { c.groups.push((s.title.clone(), items)) }
    for p in &s.parts { collect(i, p, open, kinds, c, false) }
}
