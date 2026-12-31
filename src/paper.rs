//! `ТабличныйДокумент` as plain values, so that `ХранилищеЗначения` keeps it by its own rules: a structure with rows, styles, areas, pictures and the page setup.
//! A diagram inside a document of a report is not kept: the document says so.
use crate::jobs::{Cargo, Lane, Paper, Spot};
use crate::sheet::{Align, Area, Fill, Font, Style};
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;

const ALIGNS: [Align; 7] = [Align::Left, Align::Center, Align::Right, Align::Justify, Align::Top, Align::Middle, Align::Bottom];
const FITS: [crate::picture::Fit; 3] = [crate::picture::Fit::Real, crate::picture::Fit::Stretch, crate::picture::Fit::Keep];

fn n(x: usize) -> Cargo { Cargo::Num(x.into()) }
fn f(x: f32) -> Cargo { Cargo::Num(Decimal::from_f32(x).unwrap_or_default()) }
fn t(x: &str) -> Cargo { Cargo::Text(x.into()) }
fn b(x: bool) -> Cargo { Cargo::Bool(x) }
fn a(x: impl IntoIterator<Item = Cargo>) -> Cargo { Cargo::Array(x.into_iter().collect()) }
fn o<T>(x: Option<T>, f: impl Fn(T) -> Cargo) -> Cargo { x.map_or(Cargo::None, f) }
fn two(x: (usize, usize)) -> Cargo { a([n(x.0), n(x.1)]) }

/// The other way: `None` for what is not as it was written.
struct Got<'a>(&'a Cargo);
impl<'a> Got<'a> {
    fn n(&self) -> Option<usize> { if let Cargo::Num(n) = self.0 { n.to_usize() } else { None } }
    fn f(&self) -> Option<f32> { if let Cargo::Num(n) = self.0 { n.to_f32() } else { None } }
    fn t(&self) -> Option<String> { if let Cargo::Text(t) = self.0 { Some(t.clone()) } else { None } }
    fn b(&self) -> Option<bool> { if let Cargo::Bool(b) = self.0 { Some(*b) } else { None } }
    fn a(&self) -> Option<&'a [Cargo]> { if let Cargo::Array(v) = self.0 { Some(v) } else { None } }
    fn at(&self, i: usize) -> Option<Got<'a>> { self.a()?.get(i).map(Got) }
    fn list<T>(&self, f: impl Fn(Got<'a>) -> Option<T>) -> Option<Vec<T>> { self.a()?.iter().map(|x| f(Got(x))).collect() }
    #[allow(clippy::option_option)]
    fn o<T>(&self, f: impl Fn(&Got<'a>) -> Option<T>) -> Option<Option<T>> { if matches!(self.0, Cargo::None) { Some(None) } else { f(self).map(Some) } }
    fn two(&self) -> Option<(usize, usize)> { Some((self.at(0)?.n()?, self.at(1)?.n()?)) }
}
fn style(s: &Style) -> Cargo {
    let al = |x: Option<Align>| o(x, |x| n(ALIGNS.iter().position(|y| *y == x).unwrap_or(0)));
    let color = |x: Option<[u8; 3]>| o(x, |x| a(x.map(|x| n(x.into()))));
    a([o(s.font.as_ref(), |x| a([t(&x.name), f(x.size), b(x.bold), b(x.italic), b(x.under), b(x.strike)])), a(s.border.map(|x| o(x, |x| n(x.into())))),
        al(s.across), al(s.down), color(s.back), color(s.fore), b(s.wrap), b(s.cut), n(s.indent.into()), b(s.turned), t(&s.format)])
}
fn style_of(g: &Got) -> Option<Style> {
    let small = |g: &Got| g.n().map(|n| n as u8);
    let al = |g: &Got| g.n().and_then(|n| ALIGNS.get(n).copied());
    let color = |g: &Got| Some([small(&g.at(0)?)?, small(&g.at(1)?)?, small(&g.at(2)?)?]);
    let edge = g.at(1)?;
    let edge = |i: usize| edge.at(i)?.o(small);
    Some(Style {
        font: g.at(0)?.o(|g| Some(Font { name: g.at(0)?.t()?, size: g.at(1)?.f()?, bold: g.at(2)?.b()?, italic: g.at(3)?.b()?, under: g.at(4)?.b()?, strike: g.at(5)?.b()? }))?,
        border: [edge(0)?, edge(1)?, edge(2)?, edge(3)?], across: g.at(2)?.o(al)?, down: g.at(3)?.o(al)?, back: g.at(4)?.o(color)?, fore: g.at(5)?.o(color)?,
        wrap: g.at(6)?.b()?, cut: g.at(7)?.b()?, indent: small(&g.at(8)?)?, turned: g.at(9)?.b()?, format: g.at(10)?.t()?,
    })
}
impl Paper {
    pub(crate) fn pack(&self) -> Result<Cargo, String> {
        if self.rows.iter().any(|r| r.chart.is_some()) || self.pictures.iter().any(|p| p.gantt.is_some()) { return Err("ХранилищеЗначения: табличный документ с диаграммой не помещается".into()) }
        let spot = |c: &Spot| a([n(c.col), t(&c.text), t(&c.param), t(&c.detail), n(match c.fill { Fill::Text => 0, Fill::Param => 1, Fill::Template => 2 }), n(c.style), two(c.span), o(c.value.clone(), |v| a([v])), o(c.details.clone(), |v| a([v]))]);
        let rows = self.rows.iter().map(|r| a([a(r.cells.iter().map(spot)), o(r.height, f), n(r.cols), b(r.page), o(r.level, |x| n(x.into()))]));
        let pictures = self.pictures.iter().map(|p| a([t(&p.name), Cargo::Picture(p.bytes.clone()), two(p.rows), two(p.cols), a(p.offset.map(f)), n(FITS.iter().position(|x| *x == p.fit).unwrap_or(1))]));
        Ok(a([a(rows), a(self.cols.iter().map(|c| a(c.iter().map(|x| f(*x))))), a(self.styles.iter().map(style)), a(self.names.iter().map(|(k, x)| a([t(k), o(x.rows, two), o(x.cols, two)]))),
            f(self.width), Cargo::Struct(self.params.clone()), Cargo::Struct(self.props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()), a(pictures), a(self.breaks.iter().map(|x| n(*x))), t(&self.from)]))
    }
    pub(crate) fn unpack(c: &Cargo) -> Option<Paper> {
        let g = Got(c);
        let named = |g: Got| if let Cargo::Struct(v) = g.0 { Some(v.clone()) } else { None };
        let any = |g: &Got| g.at(0).map(|x| x.0.clone());
        let spot = |c: Got| Some(Spot { col: c.at(0)?.n()?, text: c.at(1)?.t()?, param: c.at(2)?.t()?, detail: c.at(3)?.t()?, fill: [Fill::Text, Fill::Param, Fill::Template].get(c.at(4)?.n()?).copied()?, style: c.at(5)?.n()?, span: c.at(6)?.two()?, value: c.at(7)?.o(any)?, details: c.at(8)?.o(any)? });
        let p = Paper {
            rows: g.at(0)?.list(|r| Some(Lane { cells: r.at(0)?.list(spot)?, height: r.at(1)?.o(Got::f)?, cols: r.at(2)?.n()?, page: r.at(3)?.b()?, level: r.at(4)?.o(|g| g.n().map(|n| n as u8))?, chart: None }))?,
            cols: g.at(1)?.list(|c| c.list(|x| x.f()))?, styles: g.at(2)?.list(|s| style_of(&s))?, names: g.at(3)?.list(|x| Some((x.at(0)?.t()?, Area { rows: x.at(1)?.o(Got::two)?, cols: x.at(2)?.o(Got::two)? })))?,
            width: g.at(4)?.f()?, params: named(g.at(5)?)?, props: named(g.at(6)?)?.into_iter().filter_map(|(k, v)| crate::sheet::known(&k).map(|k| (k, v))).collect(),
            pictures: g.at(7)?.list(|p| { let q = p.at(4)?; Some(crate::picture::Pack { name: p.at(0)?.t()?, bytes: if let Cargo::Picture(b) = p.at(1)?.0 { b.clone() } else { None }, rows: p.at(2)?.two()?, cols: p.at(3)?.two()?, offset: [q.at(0)?.f()?, q.at(1)?.f()?, q.at(2)?.f()?, q.at(3)?.f()?], fit: *FITS.get(p.at(5)?.n()?)?, gantt: None }) })?,
            breaks: g.at(8)?.list(|x| x.n())?, from: g.at(9)?.t()?,
        };
        // numbers of styles and widths have to lead somewhere
        if p.rows.iter().all(|r| r.cols < p.cols.len() && r.cells.iter().all(|c| c.style < p.styles.len())) { Some(p) } else { None }
    }
}
