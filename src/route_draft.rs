//! Drawing the map of a business process: `BusinessProcesses/X/Ext/Flowchart.xml` is changed as a text. Decorations, fonts, printing and all that is not known here stay to the last byte.
use crate::change::{esc, fresh, good_name, read_raw};
use crate::meta::{N, child, parse, txt, words};
use crate::route::{Literal, Point, Route, Step};
use roxmltree::Document;
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// The step of the paper: everything stands on it.
pub const GRID: i32 = 20;
/// Namespaces a block needs; a map that lacks one gets it.
const SPACES: [(&str, &str); 7] = [("sch", "http://v8.1c.ru/8.2/data/graphscheme"), ("style", "http://v8.1c.ru/8.1/data/ui/style"), ("v8", "http://v8.1c.ru/8.1/data/core"), ("v8ui", "http://v8.1c.ru/8.1/data/ui"), ("xr", "http://v8.1c.ru/8.3/xcf/readable"), ("xs", "http://www.w3.org/2001/XMLSchema"), ("xsi", "http://www.w3.org/2001/XMLSchema-instance")];
/// The order of properties in a dump of the platform.
const ORDER: &str = "Name Title ToolTip TabOrder BackColor TextColor LineColor GroupNumber ZOrder Hyperlink Transparent Font HorizontalAlign VerticalAlign PictureLocation Location PivotPoints ManualyMovedSegments Connect Border Picture PictureSize Line DecorativeLine TextLocation BeginArrow EndArrow TaskDescription Explanation Group AddressingAttributes TruePortIndex FalsePortIndex Cases BusinessProcess";
fn rank(t: &str) -> usize { ORDER.split(' ').position(|x| x == t).unwrap_or(usize::MAX) }

/// The tag of a block, the beginning of its name, its size and events.
/// The dump of a real configuration at hand has `Start`, `Activity`, `Condition`, `Completion`; other tags are taken as `route.rs` reads them.
fn kind(s: Step) -> (&'static str, &'static str, [i32; 2], &'static [&'static str]) {
    match s {
        Step::Start => ("Start", "Старт", [120, 40], &["BeforeStart"]),
        Step::Task => ("Activity", "Действие", [200, 60], &["InteractiveActivationProcessing", "BeforeCreateTasks", "OnCreateTask", "OnExecute", "CheckExecutionProcessing", "BeforeExecute", "BeforeExecuteInteractively"]),
        Step::Condition => ("Condition", "Условие", [200, 80], &["ConditionCheck"]),
        Step::Switch => ("Switch", "ВыборВарианта", [240, 80], &["SwitchProcessing"]),
        Step::Split => ("Split", "Разделение", [240, 20], &[]),
        Step::Join => ("Join", "Слияние", [240, 20], &[]),
        Step::Action => ("Processing", "Обработка", [200, 60], &["Processing"]),
        Step::Nested => ("SubBusinessProcess", "ВложенныйБизнесПроцесс", [200, 60], &["BeforeCreateSubBusinessProcesses", "OnCreateSubBusinessProcesses"]),
        Step::End => ("Completion", "Завершение", [120, 40], &["OnComplete"]),
    }
}
/// The event a block of this kind cannot do without.
pub fn main_event(s: Step) -> Option<&'static str> { matches!(s, Step::Condition | Step::Switch | Step::Action).then(|| kind(s).3[0]) }

/// The file of a map, read to be changed. It is written by [`Draft::save`] only.
#[derive(Clone)]
pub struct Draft { pub path: PathBuf, lang: String, text: String, /** What the disk has. */ was: Option<String>, /** The text it was opened with: the disk may have none. */ first: String }

fn items<'a, 'b>(d: &'a Document<'b>) -> impl Iterator<Item = N<'a, 'b>> { child(d.root_element(), "Items").into_iter().flat_map(|c| c.children()).filter(|c| c.is_element()) }
fn props<'a, 'b>(d: &'a Document<'b>, name: &str) -> Option<(N<'a, 'b>, N<'a, 'b>)> { items(d).filter(|x| x.tag_name().name() != "ConnectionLine").filter_map(|x| Some((x, child(x, "Properties")?))).find(|x| txt(x.1, "Name") == name) }
fn end(p: N, t: &str) -> Option<(String, i32)> { let e = child(child(p, "Connect")?, t)?; Some((txt(e, "Item"), txt(e, "PortIndex").parse().unwrap_or(0))) }
fn missing(name: &str) -> String { t!("В схеме нет блока «{name}»", name) }
fn num(n: N, a: &str) -> i32 { n.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) as i32 }
fn pivots(w: &[[i32; 2]], t: &str) -> String { format!("<PivotPoints>\n{}{t}</PivotPoints>", w.iter().map(|p| format!("{t}\t<Point x=\"{}\" y=\"{}\"/>\n", p[0], p[1])).collect::<String>()) }
fn location(a: [i32; 4]) -> String { format!("<Location top=\"{}\" left=\"{}\" bottom=\"{}\" right=\"{}\"/>", a[1], a[0], a[3], a[2]) }
fn item(lang: &str, v: &str, t: &str) -> String { format!("{t}\t<v8:item>\n{t}\t\t<v8:lang>{lang}</v8:lang>\n{t}\t\t<v8:content>{}</v8:content>\n{t}\t</v8:item>\n", esc(v)) }
fn title(lang: &str, v: &str, t: &str) -> String { if v.is_empty() { "<Title/>".into() } else { format!("<Title>\n{}{t}</Title>", item(lang, v, t)) } }
/// What every element of a map has, up to its place.
fn common(name: &str, title: &str, n: usize, back: &str) -> String {
    format!("\t\t\t\t<Name>{name}</Name>\n\t\t\t\t{title}\n\t\t\t\t<ToolTip/>\n\t\t\t\t<TabOrder>{n}</TabOrder>\n\t\t\t\t<BackColor>{back}</BackColor>\n\t\t\t\t<TextColor>style:FormTextColor</TextColor>\n\t\t\t\t<LineColor>style:BorderColor</LineColor>\n\t\t\t\t<GroupNumber>0</GroupNumber>\n\t\t\t\t<ZOrder>{n}</ZOrder>\n\t\t\t\t<Hyperlink>false</Hyperlink>\n\t\t\t\t<Transparent>false</Transparent>\n\t\t\t\t<Font xmlns:sys=\"http://v8.1c.ru/8.1/data/ui/fonts/system\" ref=\"sys:DefaultGUIFont\" kind=\"WindowsFont\"/>\n\t\t\t\t<HorizontalAlign>Center</HorizontalAlign>\n\t\t\t\t<VerticalAlign>Center</VerticalAlign>\n\t\t\t\t<PictureLocation>Left</PictureLocation>\n")
}
fn cases(v: &[(String, i32)], t: &str) -> String { format!("<Cases>\n{}{t}</Cases>", v.iter().map(|c| format!("{t}\t<Case>\n{t}\t\t<Name>{}</Name>\n{t}\t\t<PortIndex>{}</PortIndex>\n{t}\t</Case>\n", esc(&c.0), c.1)).collect::<String>()) }
fn element(step: Step, name: &str, heading: &str, id: usize, order: usize, at: [i32; 4]) -> R<String> {
    let (tag, _, _, events) = kind(step);
    let more = match step {
        Step::Task => "\t\t\t\t<TaskDescription/>\n\t\t\t\t<Explanation/>\n\t\t\t\t<Group>false</Group>\n\t\t\t\t<AddressingAttributes/>\n".into(),
        Step::Condition => "\t\t\t\t<TruePortIndex>3</TruePortIndex>\n\t\t\t\t<FalsePortIndex>4</FalsePortIndex>\n".into(),
        Step::Switch => format!("\t\t\t\t{}\n", cases(&[("Вариант1".into(), 5), ("Вариант2".into(), 6)], "\t\t\t\t")),
        Step::Nested => "\t\t\t\t<BusinessProcess/>\n".into(),
        _ => String::new(),
    };
    let events = if events.is_empty() { "<Events/>".into() } else { format!("<Events>\n{}\t\t\t</Events>", events.iter().map(|e| format!("\t\t\t\t<Event name=\"{e}\"/>\n")).collect::<String>()) };
    Ok(format!("<{tag} id=\"{id}\" uuid=\"{}\">\n\t\t\t<Properties>\n{}\t\t\t\t{}\n\t\t\t\t<Border width=\"1\" gap=\"false\">\n\t\t\t\t\t<v8ui:style xsi:type=\"sch:ConnectorLineType\">Solid</v8ui:style>\n\t\t\t\t</Border>\n\t\t\t\t<Picture/>\n\t\t\t\t<PictureSize>AutoSize</PictureSize>\n{more}\t\t\t</Properties>\n\t\t\t{events}\n\t\t</{tag}>", fresh()?, common(name, heading, order, "auto"), location(at)))
}
/// The side of `b` a line comes to: from aside into its side, else from above.
fn side(a: [i32; 4], port: i32, b: &Point) -> i32 {
    let (x, y, q) = ((a[0] + a[2]) / 2, (a[1] + a[3]) / 2, b.at);
    match port {
        3 if q[0] >= a[2] + GRID && (q[1]..=q[3]).contains(&y) => 1,
        1 if q[2] <= a[0] - GRID && (q[1]..=q[3]).contains(&y) => 3,
        1 | 3 => 2,
        _ if b.bar() && q[1] >= a[3] && x > q[2] => 3,
        _ if b.bar() && q[1] >= a[3] && x < q[0] => 1,
        _ => 2,
    }
}

impl Draft {
    /// A process without a map gets an empty one: a start that leads to the end.
    pub fn open(path: &Path, lang: &str) -> R<Draft> {
        let was = if path.exists() { Some(read_raw(path)?) } else { None };
        let text = match &was { Some(t) => t.clone(), None => Draft::blank(path, lang)? };
        let d = Draft { path: path.into(), lang: lang.into(), first: text.clone(), text, was };
        d.see(|d| child(d.root_element(), "Items").is_some())?.then_some(()).ok_or_else(|| t!("{path}: это не карта маршрута", path = path.display()))?;
        Ok(d)
    }
    fn blank(path: &Path, lang: &str) -> R<String> {
        let spaces: String = SPACES.iter().map(|s| format!(" xmlns:{}=\"{}\"", s.0, s.1)).collect();
        let text = format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<GraphicalSchema xmlns=\"http://v8.1c.ru/8.3/xcf/scheme\"{spaces} version=\"2.18\">\r\n\t<BackColor>style:FieldBackColor</BackColor>\r\n\t<GridEnabled>true</GridEnabled>\r\n\t<DrawGridMode>Lines</DrawGridMode>\r\n\t<GridHorizontalStep>{GRID}</GridHorizontalStep>\r\n\t<GridVerticalStep>{GRID}</GridVerticalStep>\r\n\t<PrintParameters>\r\n\t\t<TopMargin>10</TopMargin>\r\n\t\t<LeftMargin>10</LeftMargin>\r\n\t\t<BottomMargin>10</BottomMargin>\r\n\t\t<RightMargin>10</RightMargin>\r\n\t\t<BlackAndWhite>false</BlackAndWhite>\r\n\t\t<FitPageMode>Auto</FitPageMode>\r\n\t</PrintParameters>\r\n\t<Items>\r\n\t</Items>\r\n</GraphicalSchema>");
        let mut d = Draft { path: path.into(), lang: lang.into(), first: String::new(), text, was: None };
        let (a, b) = (d.add(Step::Start, [340, 20])?, d.add(Step::End, [340, 120])?);
        d.join(&a, 4, &b)?;
        Ok(d.text)
    }
    pub fn text(&self) -> &str { &self.text }
    /// An older text of the same file, to undo.
    pub fn put_back(&mut self, text: String) { self.text = text }
    pub fn changed(&self) -> bool { self.text != *self.was.as_ref().unwrap_or(&self.first) }
    fn see<T>(&self, f: impl FnOnce(&Document) -> T) -> R<T> { Ok(f(&parse(&self.path, self.text.trim_start_matches('\u{feff}'))?)) }
    /// Places of a tree are in the text without its mark; a change that breaks the file is not made. New lines end as others do.
    fn put(&mut self, mut v: Vec<(Range<usize>, String)>) -> R<()> {
        let shift = self.text.len() - self.text.trim_start_matches('\u{feff}').len();
        let crlf = self.text.contains("\r\n");
        let mut t = self.text.clone();
        v.sort_by_key(|x| std::cmp::Reverse(x.0.start));
        for (at, new) in v { t.replace_range(at.start + shift..at.end + shift, &if crlf { new.replace("\r\n", "\n").replace('\n', "\r\n") } else { new }) }
        parse(&self.path, t.trim_start_matches('\u{feff}'))?;
        self.text = t;
        Ok(())
    }
    /// The map as the engine sees it.
    pub fn route(&self) -> R<Route> { self.see(|d| Route::read_in(&|n| words(n, &self.lang), d.root_element())) }
    /// An element goes with its line.
    fn whole(&self, r: Range<usize>) -> Range<usize> {
        let body = self.text.trim_start_matches('\u{feff}');
        let from = body[..r.start].trim_end_matches(['\t', ' ']).len();
        (if body[..from].ends_with("\r\n") { from - 2 } else if body[..from].ends_with('\n') { from - 1 } else { r.start })..r.end
    }
    fn tabs(&self, at: usize) -> String { self.text.trim_start_matches('\u{feff}')[..at].rsplit('\n').next().unwrap_or("").chars().take_while(|c| *c == '\t').collect() }
    /// A property of a block, whole with its tag.
    fn set(&mut self, name: &str, prop: &str, new: &dyn Fn(&str) -> String) -> R<()> {
        let v = self.see(|d| {
            let p = props(d, name)?.1;
            if let Some(c) = child(p, prop) { return Some((c.range(), new(&self.tabs(c.range().start)))) }
            let before = p.children().filter(|x| x.is_element() && rank(x.tag_name().name()) <= rank(prop)).last()?.range();
            let t = self.tabs(before.start);
            Some((before.end..before.end, format!("\n{t}{}", new(&t))))
        })?.ok_or_else(|| missing(name))?;
        self.put(vec![v])
    }
    /// The next number, the next place in the order.
    fn next(&self) -> R<(usize, usize)> { self.see(|d| (items(d).filter_map(|x| x.attribute("id")?.parse::<usize>().ok()).max().unwrap_or(0) + 1, items(d).filter_map(|x| txt(child(x, "Properties")?, "TabOrder").parse::<usize>().ok()).max().unwrap_or(0) + 1)) }
    fn names(&self) -> R<HashSet<String>> { self.see(|d| items(d).filter_map(|x| Some(txt(child(x, "Properties")?, "Name").to_lowercase())).collect()) }
    fn append(&mut self, new: String) -> R<()> {
        // the root gets what the new element speaks of
        let (at, root) = self.see(|d| (child(d.root_element(), "Items").map(|c| c.range()), d.root_element().range()))?;
        let at = at.ok_or("Items")?;
        let body = self.text.trim_start_matches('\u{feff}');
        let head = body[root.clone()].find('>').map_or(root.end, |n| root.start + n);
        let lost: String = SPACES.iter().filter(|s| new.contains(&format!("{}:", s.0)) && !body[root.start..head].contains(&format!("xmlns:{}=", s.0))).map(|s| format!(" xmlns:{}=\"{}\"", s.0, s.1)).collect();
        let t = self.tabs(at.start);
        let mut v = match body[at.clone()].rfind("</") {
            Some(n) => { let close = body[..at.start + n].trim_end().len(); vec![(close..at.start + n, format!("\n{t}\t{new}\n{t}"))] }
            None => vec![(at, format!("<Items>\n{t}\t{new}\n{t}</Items>"))],
        };
        if !lost.is_empty() { let word = body[root.start..].find([' ', '>']).unwrap_or(1) + root.start; v.push((word..word, lost)) }
        self.put(v)
    }

    // ---- blocks ----

    /// A new block with its left upper corner at a place; its name comes back.
    pub fn add(&mut self, step: Step, at: [i32; 2]) -> R<String> {
        let (_, word, [w, h], _) = kind(step);
        let names = self.names()?;
        let free = |n: &str| !names.contains(&n.to_lowercase());
        let name = Some(word.to_string()).filter(|n| matches!(step, Step::Start | Step::End) && free(n)).or_else(|| (1..).map(|n| format!("{word}{n}")).find(|n| free(n))).unwrap_or_default();
        let (id, order) = self.next()?;
        let heading = if matches!(step, Step::Start | Step::End | Step::Split | Step::Join) { "" } else { &name };
        let [x, y] = at.map(|v| (v as f32 / GRID as f32).round() as i32 * GRID);
        self.append(element(step, &name, &title(&self.lang, heading, "\t\t\t\t"), id, order, [x, y, x + w, y + h])?)?;
        Ok(name)
    }
    /// A block goes with all the lines at it.
    pub fn remove(&mut self, name: &str) -> R<()> {
        let v = self.see(|d| {
            let b = props(d, name)?.0.range();
            let lines = items(d).filter(|x| x.tag_name().name() == "ConnectionLine" && child(*x, "Properties").is_some_and(|p| ["From", "To"].iter().any(|t| end(p, t).is_some_and(|e| e.0 == name)))).map(|x| x.range());
            Some(std::iter::once(b).chain(lines).collect::<Vec<_>>())
        })?.ok_or_else(|| missing(name))?;
        self.put(v.into_iter().map(|r| (self.whole(r), String::new())).collect())
    }
    /// Blocks move together by so much; lines at them are drawn anew.
    pub fn shift(&mut self, names: &[&str], by: [i32; 2]) -> R<()> {
        if by == [0, 0] || names.is_empty() { return Ok(()) }
        let v = self.see(|d| {
            let mut v = vec![];
            for n in names {
                let l = props(d, n).and_then(|x| child(x.1, "Location")).ok_or_else(|| missing(n))?;
                v.push((l.range(), location([num(l, "left") + by[0], num(l, "top") + by[1], num(l, "right") + by[0], num(l, "bottom") + by[1]])));
            }
            // the end of a decorative line goes with its block, and the point next to it, so that the line stays straight
            for p in items(d).filter(|x| x.tag_name().name() == "ConnectionLine").filter_map(|x| child(x, "Properties")).filter(|p| txt(*p, "DecorativeLine") == "true") {
                let Some(c) = child(p, "PivotPoints") else { continue };
                let mut w: Vec<[i32; 2]> = c.children().filter(|x| x.is_element()).map(|x| [num(x, "x"), num(x, "y")]).collect();
                let old = w.clone();
                for (t, back) in [("From", false), ("To", true)] {
                    if !end(p, t).is_some_and(|e| names.contains(&e.0.as_str())) { continue }
                    if back { w.reverse() }
                    if let [a, b, _, ..] = &mut w[..] { let k = usize::from(a[1] == b[1]); b[k] += by[k] }
                    if let Some(a) = w.first_mut() { *a = [a[0] + by[0], a[1] + by[1]] }
                    if back { w.reverse() }
                }
                if w != old { v.push((c.range(), pivots(&w, &self.tabs(c.range().start)))) }
            }
            Ok::<_, String>(v)
        })??;
        self.put(v)?;
        self.bend(|l| names.contains(&l.0) || names.contains(&l.1))
    }
    /// Draws lines anew, from block to block by themselves.
    fn bend(&mut self, which: impl Fn((&str, &str)) -> bool) -> R<()> {
        let mut r = self.route()?;
        let v = self.see(|d| {
            let known: HashSet<&str> = r.points.iter().map(|p| p.name.as_str()).collect();
            let nodes: Vec<N> = items(d).filter(|x| x.tag_name().name() == "ConnectionLine").filter_map(|x| child(x, "Properties")).filter(|p| ["From", "To"].iter().all(|t| end(*p, t).is_some_and(|e| known.contains(e.0.as_str())))).collect();
            let hit: Vec<usize> = (0..r.lines.len().min(nodes.len())).filter(|k| { let l = &r.lines[*k]; which((&r.points[l.from].name, &r.points[l.to].name)) }).collect();
            let mut v = vec![];
            for k in hit {
                let (a, port, b) = (r.lines[k].from, r.lines[k].port, r.lines[k].to);
                let into = side(r.points[a].at, port, &r.points[b]);
                r.lines[k].into = into;
                let (p, way) = (nodes[k], r.own_way(k));
                if let Some(c) = child(p, "Connect").and_then(|c| child(child(c, "To")?, "PortIndex")) { if txt(c.parent().unwrap_or(c), "PortIndex") != into.to_string() { v.push((c.range(), format!("<PortIndex>{into}</PortIndex>"))) } }
                match child(p, "PivotPoints") {
                    Some(c) => v.push((c.range(), pivots(&way, &self.tabs(c.range().start)))),
                    None => if let Some(c) = child(p, "Connect") { let t = self.tabs(c.range().start); v.push((c.range().start..c.range().start, format!("{}\n{t}", pivots(&way, &t)))) },
                }
                // what a hand has moved is not there any more
                if let Some(c) = child(p, "ManualyMovedSegments") { v.push((self.whole(c.range()), String::new())) }
            }
            v
        })?;
        self.put(v)
    }

    // ---- lines ----

    /// A line from a port of a block to another block. A port has one line, only parallel ways have many: the old one goes.
    pub fn join(&mut self, from: &str, port: i32, to: &str) -> R<()> {
        let r = self.route()?;
        let at = |n: &str| r.points.iter().position(|p| p.name == n).ok_or_else(|| missing(n));
        let (a, b) = (at(from)?, at(to)?);
        let (p, q) = (&r.points[a], &r.points[b]);
        if a == b || p.step == Step::End || q.step == Step::Start { return Err(t!("Такую линию провести нельзя").into()) }
        if r.lines.iter().any(|l| (l.from, l.port, l.to) == (a, port, b)) { return Ok(()) }
        // the words of the answers are kept in the language of the configuration, as the platform does
        let heading = if p.step == Step::Condition { crate::tr::within(&self.lang, || if p.ports.first().is_some_and(|x| x.1 == port) { t!("Да") } else { t!("Нет") }).to_string() } else { String::new() };
        if p.step != Step::Split { for l in r.lines.iter().filter(|l| l.from == a && l.port == port) { self.unjoin(from, port, &r.points[l.to].name)? } }
        let names = self.names()?;
        let name = (1..).map(|n| format!("Линия{n}")).find(|n| !names.contains(&n.to_lowercase())).unwrap_or_default();
        let (id, order) = self.next()?;
        let into = side(p.at, port, q);
        self.append(format!("<ConnectionLine id=\"{id}\">\n\t\t\t<Properties>\n{}\t\t\t\t<PivotPoints/>\n\t\t\t\t<Connect>\n\t\t\t\t\t<From>\n\t\t\t\t\t\t<Item>{from}</Item>\n\t\t\t\t\t\t<PortIndex>{port}</PortIndex>\n\t\t\t\t\t</From>\n\t\t\t\t\t<To>\n\t\t\t\t\t\t<Item>{to}</Item>\n\t\t\t\t\t\t<PortIndex>{into}</PortIndex>\n\t\t\t\t\t</To>\n\t\t\t\t</Connect>\n\t\t\t\t<Line width=\"1\" gap=\"false\">\n\t\t\t\t\t<v8ui:style xsi:type=\"sch:ConnectorLineType\">Solid</v8ui:style>\n\t\t\t\t</Line>\n\t\t\t\t<DecorativeLine>false</DecorativeLine>\n\t\t\t\t<TextLocation>FirstSegment</TextLocation>\n\t\t\t\t<BeginArrow>None</BeginArrow>\n\t\t\t\t<EndArrow>Filled</EndArrow>\n\t\t\t</Properties>\n\t\t</ConnectionLine>", common(&name, &title(&self.lang, &heading, "\t\t\t\t"), order, "#000000")))?;
        self.bend(|l| l == (from, to))
    }
    pub fn unjoin(&mut self, from: &str, port: i32, to: &str) -> R<()> {
        let at = self.see(|d| items(d).filter(|x| x.tag_name().name() == "ConnectionLine").find(|x| child(*x, "Properties").is_some_and(|p| end(p, "From").is_some_and(|e| e.0 == from && e.1 == port) && end(p, "To").is_some_and(|e| e.0 == to))).map(|x| x.range()))?;
        let r = self.whole(at.ok_or_else(|| t!("Такой линии нет").to_string())?);
        self.put(vec![(r, String::new())])
    }

    // ---- what a block is ----

    pub fn rename(&mut self, name: &str, new: &str) -> R<()> {
        good_name(new)?;
        if new == name { return Ok(()) }
        if new.to_lowercase() != name.to_lowercase() && self.names()?.contains(&new.to_lowercase()) { return Err(t!("Имя «{name}» уже есть", name = new)) }
        let v = self.see(|d| {
            let own = child(props(d, name)?.1, "Name")?.range();
            let ends = items(d).filter_map(|x| child(child(x, "Properties")?, "Connect")).flat_map(|c| c.children()).filter_map(|e| child(e, "Item")).filter(|i| i.text().unwrap_or("").trim() == name);
            Some(std::iter::once((own, format!("<Name>{new}</Name>"))).chain(ends.map(|i| (i.range(), format!("<Item>{new}</Item>")))).collect::<Vec<_>>())
        })?.ok_or_else(|| missing(name))?;
        self.put(v)
    }
    /// The heading in the language of the configuration, others stay. The words of a task that said the same follow it.
    pub fn set_title(&mut self, name: &str, value: &str) -> R<()> {
        let lang = self.lang.clone();
        let (at, said) = self.see(|d| {
            let p = props(d, name)?.1;
            let said = !txt(p, "TaskDescription").is_empty() && child(p, "Title").is_some_and(|t| words(t, &lang) == txt(p, "TaskDescription"));
            let Some(t) = child(p, "Title") else { return Some((None, said)) };
            let own = t.children().find(|i| i.tag_name().name() == "item" && txt(*i, "lang").eq_ignore_ascii_case(&lang));
            Some((match own {
                Some(i) if value.is_empty() && t.children().filter(|x| x.is_element()).count() == 1 => { let _ = i; None }
                Some(i) if value.is_empty() => Some((self.whole(i.range()), String::new())),
                Some(i) => child(i, "content").map(|c| (c.range(), format!("<v8:content>{}</v8:content>", esc(value)))),
                None => t.children().rfind(|x| x.is_element()).map(|l| (l.range().end..l.range().end, format!("\n{}", item(&lang, value, &self.tabs(t.range().start)).trim_end()))),
            }, said))
        })?.ok_or_else(|| missing(name))?;
        match at { Some(v) => self.put(vec![v])?, None => self.set(name, "Title", &|t| title(&lang, value, t))? }
        if said { self.set(name, "TaskDescription", &|_| format!("<TaskDescription>{}</TaskDescription>", esc(value)))? }
        Ok(())
    }
    /// What the tasks of a point get: `task` and `field` name an attribute of addressing, `None` is nothing.
    pub fn set_address(&mut self, name: &str, task: &str, field: &str, value: Option<&Literal>) -> R<()> {
        let to = format!("Task.{task}.AddressingAttribute.{field}");
        let v = match value {
            None => "<Value xsi:nil=\"true\"/>".to_string(),
            Some((ty, v)) if ty == "DesignTimeRef" => format!("<Value xmlns:xr=\"{}\" xsi:type=\"xr:DesignTimeRef\">{}</Value>", SPACES[4].1, esc(v)),
            Some((ty, v)) => format!("<Value xsi:type=\"xs:{ty}\">{}</Value>", esc(v)),
        };
        let at = self.see(|d| {
            let list = child(props(d, name)?.1, "AddressingAttributes");
            let old = list.and_then(|l| l.children().find(|a| a.attribute("ref").is_some_and(|r| r.rsplit('.').next().is_some_and(|x| x.to_lowercase() == field.to_lowercase()))));
            Some((old.and_then(|a| child(a, "Value")).map(|v| v.range()), list.and_then(|l| l.children().rfind(|x| x.is_element())).map(|x| x.range())))
        })?.ok_or_else(|| missing(name))?;
        let one = |t: &str| format!("<AddressingAttribute ref=\"{}\">\n{t}\t{v}\n{t}</AddressingAttribute>", esc(&to));
        match at {
            (Some(r), _) => self.put(vec![(r, v)]),
            (None, _) if value.is_none() => Ok(()),
            (None, Some(last)) => { let t = self.tabs(last.start); self.put(vec![(last.end..last.end, format!("\n{t}{}", one(&t)))]) }
            (None, None) => self.set(name, "AddressingAttributes", &|t| format!("<AddressingAttributes>\n{t}\t{}\n{t}</AddressingAttributes>", one(&format!("{t}\t")))),
        }
    }
    /// The process that a point starts; an empty name is none.
    pub fn set_nested(&mut self, name: &str, process: &str) -> R<()> {
        // the property is known by its value: its tag was not seen in a real dump
        let tag = self.see(|d| props(d, name).and_then(|x| x.1.children().find(|c| c.text().is_some_and(|t| t.trim().starts_with("BusinessProcess.")))).map(|c| c.tag_name().name().to_string()))?.unwrap_or("BusinessProcess".into());
        self.set(name, &tag, &|_| if process.is_empty() { format!("<{tag}/>") } else { format!("<{tag}>BusinessProcess.{process}</{tag}>") })
    }
    /// The ways of a choice. A way that is not in the list goes with its line.
    pub fn set_ways(&mut self, name: &str, ways: &[(String, i32)]) -> R<()> {
        for (k, w) in ways.iter().enumerate() { good_name(&w.0)?; if ways[..k].iter().any(|x| x.0.to_lowercase() == w.0.to_lowercase()) { return Err(t!("Имя «{name}» уже есть", name = w.0)) } }
        let r = self.route()?;
        let k = r.points.iter().position(|p| p.name == name).ok_or_else(|| missing(name))?;
        for l in r.lines.iter().filter(|l| l.from == k && !ways.iter().any(|w| w.1 == l.port)) { self.unjoin(name, l.port, &r.points[l.to].name)? }
        self.set(name, "Cases", &|t| cases(ways, t))?;
        self.bend(|l| l.0 == name)
    }
    /// The procedure of the module that answers an event of a block; an empty name is none.
    pub fn set_event(&mut self, name: &str, event: &str, method: &str) -> R<()> {
        let new = if method.is_empty() { format!("<Event name=\"{event}\"/>") } else { format!("<Event name=\"{event}\">{}</Event>", esc(method)) };
        let v = self.see(|d| {
            let (x, p) = props(d, name)?;
            let Some(e) = child(x, "Events") else { let t = self.tabs(p.range().start); return Some((p.range().end..p.range().end, format!("\n{t}<Events>\n{t}\t{new}\n{t}</Events>"))) };
            if let Some(o) = e.children().find(|o| o.attribute("name") == Some(event)) { return Some((o.range(), new)) }
            let t = self.tabs(e.range().start);
            Some(match e.children().rfind(|x| x.is_element()) { Some(l) => (l.range().end..l.range().end, format!("\n{t}\t{new}")), None => (e.range(), format!("<Events>\n{t}\t{new}\n{t}</Events>")) })
        })?.ok_or_else(|| missing(name))?;
        self.put(vec![v])
    }

    // ---- a new block where it is needed ----

    /// A new block after another one, on the line that leaves it: what stands below makes room. Without a block, or after the end, it comes before the end. Its name comes back.
    pub fn add_after(&mut self, from: Option<&str>, step: Step) -> R<String> {
        let r = self.route()?;
        let [w, h] = kind(step).2;
        let is = |k: usize, s: Step| r.points[k].step == s;
        let chosen = from.and_then(|n| r.points.iter().position(|p| p.name == n));
        let from = match chosen { Some(k) if !is(k, Step::End) => Some(k), _ => {
            let last = chosen.or_else(|| (0..r.points.len()).find(|k| is(*k, Step::End)));
            last.and_then(|e| r.lines.iter().find(|l| l.to == e)).map(|l| l.from).or_else(|| (0..r.points.len()).rfind(|k| !is(*k, Step::End)))
        } };
        let others: Vec<[i32; 4]> = r.points.iter().map(|p| p.at).collect();
        let Some(k) = from else { let at = free([340, others.iter().map(|a| a[3] + 40).max().unwrap_or(20)], [w, h], &others); return self.add(step, at) };
        // parallel ways: the line that goes past them all is the first to take a block
        let past = |s: usize| r.lines.iter().find(|l| l.from == s && (is(l.to, Step::End) || is(l.to, Step::Join))).map(|l| l.to);
        let mut k = k;
        if step == Step::Join && is(k, Step::Split) && past(k).is_none() {
            // it stands after the ways, not beside them
            for _ in 0..r.points.len() { let Some(l) = r.lines.iter().find(|l| l.from == k && !is(l.to, Step::End) && !is(l.to, Step::Join)) else { break }; k = l.to }
        }
        let ways = if step == Step::Join { ways(&r, k) } else { None };
        let p = &r.points[k];
        let line = |port: i32| r.lines.iter().find(|l| l.from == k && l.port == port);
        let port = match p.step { Step::Condition | Step::Switch => p.ports.iter().find(|x| line(x.1).is_none()).or(p.ports.last()).map_or(4, |x| x.1), _ => 4 };
        let old = if p.step == Step::Split { past(k).filter(|_| step != Step::End) } else { line(port).map(|l| l.to) };
        let (a, x) = (p.part(port), (p.part(port)[0] + p.part(port)[2]) / 2 - w / 2);
        // the join where the other ways of a split meet
        let meet = if p.step == Step::Split && step != Step::End && old.is_none() { r.lines.iter().filter(|l| l.from == k).find_map(|l| self.first_join(&r, l.to)) } else { None };
        let mut at = match (port, p.step) {
            _ if ways.is_some() => { let (s, all) = ways.as_ref().unwrap_or(&(k, vec![])).clone(); let c = r.points[s].at; [(c[0] + c[2]) / 2 - w / 2, all.iter().map(|n| r.points[*n].at[3]).max().unwrap_or(c[3]) + 40] }
            (3, _) if old.is_none() => [a[2] + 80, (a[1] + a[3]) / 2 - h / 2],
            (1, _) if old.is_none() => [a[0] - 80 - w, (a[1] + a[3]) / 2 - h / 2],
            (_, Step::Split) => {
                let y = a[3] + 60;
                let x = [-120, 120, 360, -360, 600, -600].iter().map(|d| x + d).find(|x| !hits([*x, y, x + w, y + h], &others)).unwrap_or(x);
                [x, y]
            }
            _ => [x, a[3] + 40],
        }.map(|v| (v as f32 / GRID as f32).round() as i32 * GRID);
        // what stands below makes room
        let next = old.or(meet).map(|n| r.points[n].at[1]).filter(|y| *y >= a[3]);
        if let Some(y) = next.filter(|_| old.is_none() || step != Step::End) {
            let need = at[1] + h + 40 - y;
            if need > 0 { let from = if old.is_some() && ways.is_none() { a[3] } else { y }; self.shift(&r.points.iter().enumerate().filter(|(n, q)| *n != k && q.at[1] >= from).map(|(_, q)| q.name.as_str()).collect::<Vec<_>>(), [0, (need + GRID - 1) / GRID * GRID])? }
        }
        let now: Vec<[i32; 4]> = self.route()?.points.iter().map(|p| p.at).collect();
        at = free(at, [w, h], &now);
        let name = self.add(step, at)?;
        // a second end does not take the line of the way that goes on
        if step == Step::End && old.is_some() { return Ok(name) }
        if step == Step::Start { return Ok(name) }
        if let Some(n) = old.filter(|_| p.step == Step::Split) { self.unjoin(&p.name, port, &r.points[n].name)? }
        self.join(&p.name, port, &name)?;
        if let Some(n) = old.or(meet) {
            let port = match step { Step::Switch => 5, _ => 4 };
            self.join(&name, port, &r.points[n].name)?;
        }
        // other ways of the same split come here, too: those that lead nowhere yet and those that went where this one did
        for n in ways.map(|w| w.1).unwrap_or_default().into_iter().filter(|n| *n != k) {
            let q = &r.points[n];
            if !matches!(q.step, Step::Condition | Step::Switch) && !r.lines.iter().any(|l| l.from == n) { self.join(&q.name, 4, &name)? }
            for l in r.lines.iter().filter(|l| l.from == n && Some(l.to) == old) { self.unjoin(&q.name, l.port, &r.points[l.to].name)?; self.join(&q.name, l.port, &name)? }
        }
        Ok(name)
    }
    fn first_join(&self, r: &Route, from: usize) -> Option<usize> {
        let (mut seen, mut next) = (vec![from], 0);
        while next < seen.len() {
            let k = seen[next];
            if r.points[k].step == Step::Join { return Some(k) }
            for l in r.lines.iter().filter(|l| l.from == k) { if !seen.contains(&l.to) { seen.push(l.to) } }
            next += 1;
        }
        None
    }

    /// To the disk, whole or not at all. A file that somebody else has changed meanwhile is not written over.
    pub fn save(&mut self) -> R<()> {
        if !self.changed() && self.was.is_some() { return Ok(()) }
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        let now = match std::fs::read_to_string(&self.path) { Ok(t) => Some(t), Err(e) if e.kind() == std::io::ErrorKind::NotFound => None, Err(e) => return Err(fail(e)) };
        if now != self.was { return Err(t!("{path}: файл изменён другой программой. Откройте объект заново", path = self.path.display())) }
        if let Some(d) = self.path.parent() { std::fs::create_dir_all(d).map_err(fail)? }
        let t = self.path.with_extension("xml.new");
        std::fs::write(&t, &self.text).and_then(|_| std::fs::rename(&t, &self.path)).map_err(fail)?;
        self.was = Some(self.text.clone());
        Ok(())
    }
}
/// The split a block stands after, with all that stands on its ways.
fn ways(r: &Route, from: usize) -> Option<(usize, Vec<usize>)> {
    let bar = |k: usize| matches!(r.points[k].step, Step::Join | Step::End);
    let (mut back, mut n) = (vec![from], 0);
    let split = loop {
        let k = *back.get(n)?;
        if r.points[k].step == Step::Split { break k }
        for l in r.lines.iter().filter(|l| l.to == k && !bar(l.from)) { if !back.contains(&l.from) { back.push(l.from) } }
        n += 1;
    };
    let (mut all, mut n) = (vec![split], 0);
    while n < all.len() { let k = all[n]; for l in r.lines.iter().filter(|l| l.from == k && !bar(l.to)) { if !all.contains(&l.to) { all.push(l.to) } } n += 1 }
    all.remove(0);
    Some((split, all))
}
fn hits(a: [i32; 4], others: &[[i32; 4]]) -> bool { others.iter().any(|b| a[0] < b[2] + GRID && b[0] < a[2] + GRID && a[1] < b[3] + GRID / 2 && b[1] < a[3] + GRID / 2) }
/// The place, or the nearest one at its right or left where nothing stands.
fn free(at: [i32; 2], [w, h]: [i32; 2], others: &[[i32; 4]]) -> [i32; 2] {
    (0..400).map(|n| at[0] + if n % 2 == 0 { n / 2 } else { -(n + 1) / 2 } * GRID).map(|x| [x, at[1]]).find(|p| !hits([p[0], p[1], p[0] + w, p[1] + h], others)).unwrap_or(at)
}

/// What is not finished in a map: the faults the engine would stop at, and those that only a person who draws can see. `code`: the module of the process.
pub fn troubles(r: &Route, code: &str) -> Vec<(Option<usize>, String)> {
    let mut v = r.faults();
    let had: HashSet<usize> = v.iter().filter_map(|f| f.0).collect();
    // back from the ends: what cannot come to one of them goes round for ever
    let mut good: Vec<usize> = (0..r.points.len()).filter(|k| r.points[*k].step == Step::End).collect();
    let mut n = 0;
    while n < good.len() { let to = good[n]; for l in r.lines.iter().filter(|l| l.to == to) { if !good.contains(&l.from) { good.push(l.from) } } n += 1 }
    let ends = !good.is_empty();
    for (k, p) in r.points.iter().enumerate() {
        if p.step == Step::Nested && p.nested.is_empty() { v.push((Some(k), t!("Точка «{name}»: не указан вложенный процесс", name = p.shown()))) }
        for e in &p.events { if crate::route_code::find(code, &e.1).is_none() { v.push((Some(k), t!("Точка «{name}»: в модуле процесса нет процедуры «{method}»", name = p.shown(), method = e.1))) } }
        if ends && !had.contains(&k) && !good.contains(&k) { v.push((Some(k), t!("Из точки «{name}» нельзя дойти до завершения", name = p.shown()))) }
    }
    v
}
