//! Subsystems with their command interface, and the sections of a window made of them.
use crate::interp::Interp;
use crate::meta::{Config, N, child, named, parse, read, txt};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// `Подсистема`
#[derive(Debug)]
pub struct Subsystem {
    pub name: String, pub title: String,
    /// The name in a role: `subsystem.продажи.subsystem.заказы`.
    pub path: String,
    /// Of the panel of sections: `CommonPicture.Продажи`, `StdPicture.Report`; empty: it has none.
    pub picture: String,
    /// «Включать в командный интерфейс», and not hidden by the command interface for everybody.
    pub shown: bool,
    /// Objects of the content in the order of its commands, those whose command to open is hidden for everybody are in `hidden`.
    pub items: Vec<usize>, pub hidden: Vec<usize>,
    /// Its commands with the groups its command interface gives them, empty: those they have themselves.
    pub actions: Vec<(usize, String)>,
    pub parts: Vec<Subsystem>,
}

/// What a command interface says: names in lower case.
#[derive(Default)]
struct Commands { hidden: HashSet<String>, order: Vec<String>, groups: HashMap<String, String> }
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
    for x in of("CommandsPlacement").iter().chain(&of("CommandsOrder")) { let g = txt(*x, "CommandGroup"); if !g.is_empty() { o.groups.insert(name(x), g); } }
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
        let content: Vec<String> = child(pr, "Content").into_iter().flat_map(|c| c.children()).filter_map(|x| Some(x.text()?.trim().to_lowercase())).collect();
        let mut actions: Vec<usize> = (0..cfg.actions.len()).filter(|k| { let a = &cfg.actions[*k]; !c.hidden.contains(&a.path) && a.meta.map_or_else(|| content.contains(&a.path), |m| items.contains(&m) || hidden.contains(&m)) }).collect();
        actions.sort_by_key(|k| c.order.iter().position(|s| *s == cfg.actions[*k].path).unwrap_or(usize::MAX));
        let actions = actions.into_iter().map(|k| (k, c.groups.get(&cfg.actions[k].path).cloned().unwrap_or_default())).collect();
        let title = child(pr, "Synonym").map(|s| cfg.say(s)).filter(|s| !s.is_empty()).unwrap_or_else(|| n.clone());
        v.push(Subsystem { name: n.clone(), title, picture: child(pr, "Picture").map(|x| txt(x, "Ref")).unwrap_or_default(), shown: txt(pr, "IncludeInCommandInterface") != "false", items, hidden, actions, parts: read_parts(cfg, &own, &children(o), &format!("{path}."))?, path });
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
pub struct Section { /** Of a subsystem in the configuration, empty: made here. */ pub name: String, pub title: String, /** As its subsystem has it. */ pub picture: String, /** Of a subsystem, not of all objects of a kind. */ pub own: bool, pub groups: Vec<(String, Vec<usize>)>, /** Commands of the configuration, in groups, too. */ pub actions: Vec<(String, Vec<usize>)> }
impl Section { pub fn has(&self, m: usize) -> bool { self.groups.iter().any(|g| g.1.contains(&m)) } }

/// Sections as the configuration has them, the last one is «Все объекты». Without subsystems: a section for each kind.
pub fn interface(i: &Interp) -> Vec<Section> {
    let kinds = crate::ui::sections(i);
    let open: HashMap<usize, usize> = kinds.iter().enumerate().flat_map(|(n, k)| k.1.iter().map(move |m| (*m, n))).collect();
    let mut v: Vec<Section> = vec![];
    for s in &i.cfg.subsystems {
        let mut c = Section { name: s.name.clone(), title: s.title.clone(), picture: s.picture.clone(), own: true, groups: vec![], actions: vec![] };
        let mut all = vec![];
        collect(i, s, &open, &kinds, &mut c, &mut all, true);
        c.actions = i.placed(&all);
        if !c.groups.is_empty() || !c.actions.is_empty() { v.push(c) }
    }
    let all = |title: &str, k: &(&'static str, Vec<usize>)| Section { name: String::new(), title: title.into(), picture: String::new(), own: false, groups: vec![(k.0.to_string(), k.1.clone())], actions: vec![] };
    if v.is_empty() {
        // commands of objects are beside them, the common ones are in the first section
        let mut v: Vec<Section> = kinds.iter().map(|k| all(k.0, k)).collect();
        for n in 0..v.len() { let mine: Vec<(usize, String)> = i.cfg.actions.iter().enumerate().filter(|a| a.1.meta.map_or(n == 0, |m| v[n].has(m))).map(|a| (a.0, String::new())).collect(); v[n].actions = i.placed(&mine) }
        return v
    }
    if !kinds.is_empty() { v.push(Section { name: String::new(), title: t!("Все объекты").into(), picture: String::new(), own: false, groups: kinds.iter().map(|k| (k.0.to_string(), k.1.clone())).collect(), actions: vec![] }) }
    v
}
/// The things of the subsystem itself go by kinds, those of each part under its title.
fn collect(i: &Interp, s: &Subsystem, open: &HashMap<usize, usize>, kinds: &[(&'static str, Vec<usize>)], c: &mut Section, all: &mut Vec<(usize, String)>, top: bool) {
    if !s.shown || !i.can_named("view", &s.path) { return }
    let items: Vec<usize> = s.items.iter().copied().filter(|m| open.contains_key(m) && !c.has(*m) && i.optional_object(*m)).collect();
    all.extend(s.actions.iter().cloned());
    if top { for (n, k) in kinds.iter().enumerate() { let g: Vec<usize> = items.iter().copied().filter(|m| open[m] == n).collect(); if !g.is_empty() { c.groups.push((k.0.to_string(), g)) } } } else if !items.is_empty() { c.groups.push((s.title.clone(), items)) }
    for p in &s.parts { collect(i, p, open, kinds, c, all, false) }
}
