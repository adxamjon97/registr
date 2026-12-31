//! A chart that is a drawing of a spreadsheet document: `ДиаграммаГанта` of `gantt.rs` or an ordinary `Диаграмма` of `board.rs`. The window, paper, files and modules ask it here and need not know which one it is.
use crate::board::{self, Board, End, Parts};
use crate::chart::{Shape, PRINT};
use crate::gantt::{self, Gantt, Hit};
use crate::jobs::Cargo;
use crate::meta::{child, txt, Config, N};
use crate::sheet::{color, color_value};
use crate::value::Value;
use std::rc::Rc;

pub enum Placed { Gantt(Gantt), Chart(Rc<Board>) }
/// A copy of a document has charts of its own.
impl Clone for Placed { fn clone(&self) -> Placed { match self { Placed::Gantt(g) => Placed::Gantt(g.clone()), Placed::Chart(b) => Placed::Chart(Rc::new(b.parts().into())) } } }
impl std::fmt::Debug for Placed { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { match self { Placed::Gantt(g) => g.fmt(f), Placed::Chart(b) => b.chart().fmt(f) } } }
/// The same for another thread.
#[derive(Clone, Debug)]
pub enum Packed { Gantt(gantt::Packed), Chart(Parts<Cargo>) }
impl Packed { pub fn placed(&self) -> Placed { match self { Packed::Gantt(g) => Placed::Gantt(g.gantt()), Packed::Chart(p) => Placed::Chart(Rc::new(p.map(Cargo::value).into())) } } }

impl Placed {
    /// Between the edge of the place and an ordinary chart, in pixels.
    const EDGE: f32 = 6.0;
    /// An empty one for `Рисунки.Добавить`, by a value of `ТипРисункаТабличногоДокумента`.
    pub fn new(kind: &str) -> Option<Placed> { match kind { "Диаграмма" | "Chart" => Some(Placed::Chart(Default::default())), "ДиаграммаГанта" | "GanttChart" => Some(Placed::Gantt(Default::default())), _ => None } }
    pub fn kind(&self) -> &'static str { match self { Placed::Gantt(_) => "ДиаграммаГанта", Placed::Chart(_) => "Диаграмма" } }
    /// `Рисунок.Объект`: the chart itself, not a copy.
    pub(crate) fn value(&self) -> Value { match self { Placed::Gantt(g) => g.value(), Placed::Chart(b) => board::chart_value(b) } }
    pub fn pack(&self) -> Packed { match self { Placed::Gantt(g) => Packed::Gantt(g.pack()), Placed::Chart(b) => Packed::Chart(b.parts().map(|v| Cargo::of(v).unwrap_or(Cargo::None))) } }
    /// The title for those who do not see the drawing.
    pub fn title(&self) -> String { match self { Placed::Gantt(g) => g.title(), Placed::Chart(b) => b.chart().title } }
    /// Shapes in a place of this size.
    pub fn draw(&self, w: f32, h: f32) -> Vec<Shape> {
        let b = match self { Placed::Gantt(g) => return g.draw(w, h), Placed::Chart(b) => b };
        let e = Self::EDGE;
        let back = Shape::Rect { x: 0.0, y: 0.0, w, h, fill: b.back().unwrap_or(PRINT.paper), round: [0.0; 4], tip: String::new() };

        std::iter::once(back).chain(b.chart().draw(w - 2.0 * e, h - 2.0 * e).into_iter().map(|s| s.moved(e, e))).collect()
    }
    /// Shows what a folded point hides, or hides it.
    pub fn fold(&self, id: u32) { if let Placed::Gantt(g) = self { g.fold(id) } }
    /// What is at this place of a drawing of this size.
    pub fn at(&self, w: f32, h: f32, x: f32, y: f32) -> Hit {
        let b = match self { Placed::Gantt(g) => return g.at(w, h, x, y), Placed::Chart(b) => b };
        let e = Self::EDGE;
        let Some((key, usual)) = b.chart().at(w - 2.0 * e, h - 2.0 * e, x - e, y - e) else { return Hit::default() };
        let Some((point, series)) = board::place(&key) else { return Hit::default() };
        let own = b.tip(point, series);

        Hit { tip: if own.is_empty() { usual } else { own }, details: b.details(point, series), fold: None }
    }
}

/// The element `object` of a drawing of this kind.
pub(crate) fn read(cfg: &Config, kind: &str, n: N) -> Option<Placed> { match kind { "GanttChart" => Some(Placed::Gantt(gantt::read(cfg, n))), "Chart" => Some(Placed::Chart(Rc::new(chart(cfg, n).into()))), _ => None } }
/// The properties are those of the chart inside of a Gantt chart of a real template. How series, points and values themselves are written is not in public documentation: they are looked for by the parts of their names.
fn chart(cfg: &Config, n: N) -> Parts<Value> {
    let n = child(n, "chart").unwrap_or(n);
    let low = |c: N| c.tag_name().name().to_lowercase();
    let kinds = || (0..).map_while(|k| crate::builtins::enum_nth("ТипДиаграммы", k));
    let kind = kinds().find(|k| crate::builtins::enum_english("ТипДиаграммы", k).is_some_and(|e| e.1 == txt(n, "chartType"))).unwrap_or("Гистограмма");
    // `realExSeriesData` is the series of all others together, not one of the data
    let ends = |what: &str| -> Vec<(String, End<Value>)> {
        n.children().filter(|c| low(*c).starts_with(what) && child(*c, "text").is_some()).map(|c| {
            let text = child(c, "text").map(|t| cfg.say(t)).unwrap_or_default();
            let tint = color(cfg, &txt(c, "color"));
            (txt(c, "id"), End { value: Value::str(&text), said: text, text: None, tint, details: Value::Undefined, more: tint.map(|t| ("цвет", color_value(t))).into_iter().collect() })
        }).collect()
    };
    let (points, series) = (ends("realpoint"), ends("realseries"));
    let meets = n.children().filter_map(|c| {
        let part = |what: &str| c.children().find(|x| x.is_element() && low(*x).contains(what)).map(|x| x.text().unwrap_or("").trim().to_string());
        // a number in the list when no one has such an id
        let find = |l: &[(String, End<Value>)], id: String| l.iter().position(|e| e.0 == id).or_else(|| id.parse().ok().filter(|k| *k < l.len()));
        Some((find(&points, part("point")?)?, find(&series, part("series")?)?, Some(txt(c, "value").parse().ok()?), Value::Undefined, String::new()))
    }).collect();

    let back = color(cfg, &txt(n, "bkgColor"));
    let mut more = vec![(("", "отображатьзаголовок"), Value::Bool(txt(n, "isShowTitle") != "false")), (("", "отображатьлегенду"), Value::Bool(txt(n, "isShowLegend") != "false")), (("", "прозрачныйфон"), Value::Bool(txt(n, "transparent") == "true"))];
    for (area, name, tag) in [("", "цветфона", "bkgColor"), ("областьпостроения", "цветфона", "chColor"), ("областьлегенды", "цветтекста", "legTxtColor"), ("областьзаголовка", "цветтекста", "ttlTxtColor")] { if let Some(c) = color(cfg, &txt(n, tag)) { more.push(((area, name), color_value(c))) } }
    let only = |l: Vec<(String, End<Value>)>| l.into_iter().map(|e| e.1).collect();
    Parts { kind: Value::Sys("ТипДиаграммы".into(), kind.into()), title: child(n, "title").map(|t| cfg.say(t)).unwrap_or_default(), back, points: only(points), series: only(series), meets, more }
}
