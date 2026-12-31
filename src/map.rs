//! The map of the world: countries, their regions, the districts of Uzbekistan, cities, from `map/world.bin` that `packaging/map/make.py` makes. It knows nothing of the window nor of forms.
//! The file is unpacked once, areas are only found in it then; the points of one are read when it is drawn. Places are parts of the world in Web Mercator: 0..1 from the west to the east and from the north to the south.
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// Who made the borders; districts have a source of their own.
pub const BY: &str = "Natural Earth";
pub const BY_DISTRICTS: &str = "Natural Earth; geoBoundaries, UN OCHA, CC BY 3.0 IGO";
pub const COUNTRY: u8 = 1;
pub const REGION: u8 = 2;
pub const DISTRICT: u8 = 3;
pub type Point = [f32; 2];
/// From the left, from the top, to the right, to the bottom.
pub type Bounds = [f64; 4];

pub fn place(lon: f64, lat: f64) -> (f64, f64) { let a = lat.clamp(-85.05, 85.05).to_radians(); (lon / 360.0 + 0.5, 0.5 - (PI / 4.0 + a / 2.0).tan().ln() / (2.0 * PI)) }
/// The longitude and the latitude of a place.
pub fn degrees(x: f64, y: f64) -> (f64, f64) { ((x.rem_euclid(1.0) - 0.5) * 360.0, (((0.5 - y) * 2.0 * PI).exp().atan() * 2.0 - PI / 2.0).to_degrees()) }

pub struct Area {
    pub kind: u8, /** ISO 3166: `UZ`, `UZ-SA`; districts: `UZ-SA-urgut`. */ pub code: Box<str>, pub parent: Option<u32>, names: [Box<str>; 3],
    at: usize, bounds: Bounds, /** Its main part with what lies near; it may go over 1 behind the line of dates. */ pub main: Bounds, label: OnceLock<(Point, f32)>,
}
pub struct City { pub at: Point, pub rank: u8, names: [Box<str>; 3] }
/// A polygon ready to be drawn: its outline, holes after it, and triangles that fill the outline. A hole is not cut out: what stands in it is smaller and is drawn later.
pub struct Part { pub bounds: [f32; 4], pub rings: Vec<Vec<Point>>, pub fill: Vec<[u32; 3]> }
pub struct World { raw: Vec<u8>, pub areas: Vec<Area>, pub cities: Vec<City>, codes: HashMap<Box<str>, u32>, kids: HashMap<u32, Vec<u32>>, /** Countries, greater ones first. */ tops: Vec<u32>, drawn: Mutex<HashMap<(u32, u8), Arc<Vec<Part>>>> }

struct In<'a>(&'a [u8], usize);
impl<'a> In<'a> {
    fn num(&mut self) -> u32 { let (mut v, mut s) = (0, 0); loop { let b = self.0[self.1]; self.1 += 1; v |= ((b & 127) as u32) << s; if b < 128 { return v } s += 7 } }
    fn step(&mut self) -> i32 { let v = self.num(); (v >> 1) as i32 ^ -((v & 1) as i32) }
    fn text(&mut self) -> Box<str> { let n = self.0[self.1..].iter().position(|b| *b == 0).unwrap_or(0); let t = std::str::from_utf8(&self.0[self.1..self.1 + n]).unwrap_or(""); self.1 += n + 1; t.into() }
}
fn named<'a>(n: &'a [Box<str>; 3], lang: &str) -> &'a str { let order = match lang { "uz" => [2, 1, 0], "ru" => [1, 0, 2], _ => [0, 1, 2] }; order.iter().map(|k| &*n[*k]).find(|t| !t.is_empty()).unwrap_or("") }
impl City { pub fn name(&self, lang: &str) -> &str { named(&self.names, lang) } }

/// Read at the first question.
pub fn world() -> &'static World { static W: LazyLock<World> = LazyLock::new(|| World::read(include_bytes!("map/world.bin"))); &W }
impl World {
    fn read(file: &[u8]) -> World {
        let raw = file.strip_prefix(b"RMAP1").and_then(|z| crate::zlib::inflate(z).ok()).unwrap_or_default();
        let (mut areas, mut cities, mut codes, mut kids, mut parents) = (vec![], vec![], HashMap::new(), HashMap::<u32, Vec<u32>>::new(), vec![]);
        let mut r = In(&raw, 0);
        while r.1 < raw.len() {
            let kind = r.0[r.1]; r.1 += 1;
            let (code, parent, names) = (r.text(), r.text(), [r.text(), r.text(), r.text()]);
            if kind == 4 { let (x, y) = (r.step(), r.step()); let p = place(x as f64 / 1000.0, y as f64 / 1000.0); cities.push(City { at: [p.0 as f32, p.1 as f32], rank: r.num() as u8, names }); continue }
            let at = r.1;
            let mut parts: Vec<Bounds> = vec![];
            for _ in 0..r.num() {
                let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
                for _ in 0..r.num() { let (mut x, mut y) = (0, 0); for _ in 0..r.num() { x += r.step(); y += r.step(); b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]; } }
                let ((x0, y1), (x1, y0)) = (place(b[0] as f64 / 1000.0, b[1] as f64 / 1000.0), place(b[2] as f64 / 1000.0, b[3] as f64 / 1000.0));
                parts.push([x0, y0, x1, y1]);
            }
            if parts.is_empty() { continue }
            let bounds = parts.iter().skip(1).fold(parts[0], |a, b| joined(a, *b));
            if !code.is_empty() { codes.entry(code.clone()).or_insert(areas.len() as u32); }
            parents.push(parent);
            areas.push(Area { kind, code, parent: None, names, at, bounds, main: main_part(&parts), label: OnceLock::new() });
        }
        let by_size = |v: &mut Vec<u32>, a: &[Area]| { let size = |k: &u32| { let m = a[*k as usize].main; (m[2] - m[0]) * (m[3] - m[1]) }; v.sort_by(|x, y| size(y).total_cmp(&size(x))) };
        for (k, p) in parents.iter().enumerate() { if let Some(p) = codes.get(p).filter(|p| areas[**p as usize].kind < areas[k].kind) { areas[k].parent = Some(*p); kids.entry(*p).or_default().push(k as u32) } }
        for v in kids.values_mut() { by_size(v, &areas) }
        let mut tops: Vec<u32> = (0..areas.len() as u32).filter(|k| areas[*k as usize].kind == COUNTRY).collect();
        by_size(&mut tops, &areas);
        cities.sort_by_key(|c| c.rank);
        World { raw, areas, cities, codes, kids, tops, drawn: Default::default() }
    }
    /// How many bytes it takes without what was drawn.
    pub fn bytes(&self) -> usize { self.raw.len() + self.areas.len() * (size_of::<Area>() + 40) + self.cities.len() * (size_of::<City>() + 12) }
    pub fn by_code(&self, code: &str) -> Option<u32> { self.codes.get(code.trim()).copied().or_else(|| self.codes.iter().find(|c| c.0.eq_ignore_ascii_case(code.trim())).map(|c| *c.1)) }
    pub fn area(&self, k: u32) -> &Area { &self.areas[k as usize] }
    pub fn kids(&self, k: u32) -> &[u32] { self.kids.get(&k).map_or(&[], |v| v) }
    /// In the language of the window, else in another one, else its code.
    pub fn name(&self, k: u32, lang: &str) -> &str { let a = self.area(k); match named(&a.names, lang) { "" => &a.code, t => t } }
    /// Whether `k` is `of` or lies in it.
    pub fn within(&self, k: u32, of: u32) -> bool { std::iter::successors(Some(k), |k| self.area(*k).parent).any(|x| x == of) }
    fn points(&self, k: u32) -> Vec<Vec<Vec<Point>>> {
        let mut r = In(&self.raw, self.area(k).at);
        (0..r.num()).map(|_| (0..r.num()).map(|_| { let (mut x, mut y) = (0, 0); (0..r.num()).map(|_| { x += r.step(); y += r.step(); let p = place(x as f64 / 1000.0, y as f64 / 1000.0); [p.0 as f32, p.1 as f32] }).collect() }).collect()).collect()
    }
    /// The area for a map whose world is up to 256·2^zoom points wide; what nobody would see there is left out. Neighbours stay close: their common border is thinned in the same way.
    pub fn drawn(&self, k: u32, zoom: u8) -> Arc<Vec<Part>> {
        let zoom = zoom.min(FULL);
        if let Some(p) = self.drawn.lock().ok().and_then(|d| d.get(&(k, zoom)).cloned()) { return p }
        let mut parts: Vec<Part> = self.points(k).into_iter().filter_map(|rings| {
            let rings: Vec<Vec<Point>> = if zoom == FULL { rings } else { rings.iter().map(|r| thin(r, zoom)).collect() };
            let first = rings.first().filter(|r| r.len() > 2)?;
            let bounds = first.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            Some(Part { bounds, fill: triangles(first), rings: rings.into_iter().filter(|r| r.len() > 2).collect() })
        }).collect();
        parts.shrink_to_fit();
        let p = Arc::new(parts);
        if let Ok(mut d) = self.drawn.lock() { if d.len() > 12_000 { d.clear() } d.insert((k, zoom), p.clone()); }
        p
    }
    pub fn holds(&self, k: u32, x: f64, y: f64) -> bool {
        let b = self.area(k).bounds;
        if x < b[0] || x > b[2] || y < b[1] || y > b[3] { return false }
        self.drawn(k, FULL).iter().any(|p| inside(&p.rings, x as f32, y as f32))
    }
    /// The smallest area of this kind at a place.
    pub fn at(&self, kind: u8, x: f64, y: f64) -> Option<u32> { let size = |k: &u32| { let b = self.area(*k).main; (b[2] - b[0]) * (b[3] - b[1]) }; (0..self.areas.len() as u32).filter(|k| self.area(*k).kind == kind && self.holds(*k, x.rem_euclid(1.0), y)).min_by(|a, b| size(a).total_cmp(&size(b))) }
    /// Where a name stands: inside the greatest part, far from its border, and how wide the area is there.
    pub fn label(&self, k: u32) -> (Point, f32) {
        *self.area(k).label.get_or_init(|| {
            let all = self.drawn(k, FULL);
            let Some(p) = all.iter().max_by(|a, b| { let s = |p: &Part| (p.bounds[2] - p.bounds[0]) * (p.bounds[3] - p.bounds[1]); s(a).total_cmp(&s(b)) }) else { return ([0.5; 2], 0.0) };
            let (b, mut best) = (p.bounds, ([(p.bounds[0] + p.bounds[2]) / 2.0, (p.bounds[1] + p.bounds[3]) / 2.0], 0.0, -1.0));
            for n in 1..16 {
                let y = b[1] + (b[3] - b[1]) * n as f32 / 16.0;
                let mut cuts: Vec<f32> = p.rings.iter().flat_map(|r| edges(r)).filter(|(a, c)| (a[1] > y) != (c[1] > y)).map(|(a, c)| a[0] + (y - a[1]) / (c[1] - a[1]) * (c[0] - a[0])).collect();
                cuts.sort_by(f32::total_cmp);
                for c in cuts.chunks_exact(2) {
                    let x = (c[0] + c[1]) / 2.0;
                    let far = p.rings.iter().flat_map(|r| edges(r)).map(|(a, c)| off(a, c, [x, y])).fold(f32::MAX, f32::min);
                    // a name is wider than high
                    let good = far.min((c[1] - c[0]) / 4.0);
                    if good > best.2 { best = ([x, y], c[1] - c[0], good) }
                }
            }
            (best.0, best.1)
        })
    }
    /// What a map shows: the areas, lower ones first, and over them the borders of those that are shown by their parts.
    pub fn seen(&self, v: &View, s: &Show) -> (Vec<Seen>, Vec<Seen>) {
        let (mut out, mut frames) = (vec![], vec![]);
        for shift in v.shifts() { for k in &self.tops { self.see(*k, shift, v, s, &mut out, &mut frames) } }
        (out, frames)
    }
    fn see(&self, k: u32, shift: f64, v: &View, s: &Show, out: &mut Vec<Seen>, frames: &mut Vec<Seen>) {
        let a = self.area(k);
        if !v.meets(a.bounds, shift) { return }
        let size = (a.main[2] - a.main[0]).max(a.main[3] - a.main[1]) * v.scale;
        if size < 1.0 { return }
        let (inner, outer) = s.area.map_or((true, false), |x| (self.within(k, x), k != x && self.within(x, k)));
        let split = !self.kids(k).is_empty() && (outer || inner && (s.area == Some(k) || match s.level { Level::Countries => false, Level::Regions => a.kind < REGION, Level::Districts => a.kind < DISTRICT, Level::Auto => a.kind < s.deepest && size > 380.0f64.min(0.7 * v.w.max(v.h) as f64) }));
        if !split { return out.push(Seen { id: k, shift, muted: !inner }) }
        for x in self.kids(k) { self.see(*x, shift, v, s, out, frames) }
        frames.push(Seen { id: k, shift, muted: outer });
    }
    /// The area of those shown that is at a point of the window.
    pub fn hit(&self, seen: &[Seen], v: &View, px: f32, py: f32) -> Option<u32> { let (x, y) = v.back(px, py); seen.iter().rev().find(|s| self.holds(s.id, x - s.shift, y)).filter(|s| !s.muted).map(|s| s.id) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seen { pub id: u32, /** 1 or -1: the same world once more, beyond the line of dates. */ pub shift: f64, /** It only stands around what is shown. */ pub muted: bool }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Level { Countries, Regions, Districts, #[default] Auto }
/// `deepest`: the kind below which nothing is to be told, so that numbers of regions do not go when a person comes nearer.
#[derive(Clone, Copy, Debug)]
pub struct Show { pub level: Level, pub area: Option<u32>, pub deepest: u8 }

/// The window on the world: its centre, how many points wide the whole world is, the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View { pub x: f64, pub y: f64, pub scale: f64, pub w: f32, pub h: f32 }
impl View {
    /// All lands without the ends of the Earth.
    pub fn whole(w: f32, h: f32) -> View { View::fit([0.0, place(0.0, 83.7).1, 1.0, place(0.0, -57.0).1], w, h) }
    pub fn fit(b: Bounds, w: f32, h: f32) -> View {
        let room = |n: f32| (n as f64 * 0.94).max(1.0);
        View { x: (b[0] + b[2]) / 2.0, y: (b[1] + b[3]) / 2.0, scale: (room(w) / (b[2] - b[0]).max(1e-9)).min(room(h) / (b[3] - b[1]).max(1e-9)), w, h }.kept()
    }
    /// Never smaller than the world, never so near that nothing is left to see, never beyond its ends.
    pub fn kept(mut self) -> View {
        let least = (self.w as f64 * 0.94).min(self.h as f64 / 0.64).max(64.0);
        self.scale = if self.scale.is_finite() { self.scale.clamp(least, 256.0 * 65536.0) } else { least };
        self.x = if self.scale <= self.w as f64 { 0.5 } else { self.x.rem_euclid(1.0) };
        let half = (self.h as f64 / 2.0 / self.scale).min(0.5);
        self.y = self.y.clamp(half, 1.0 - half);
        self
    }
    pub fn zoom(&self) -> f64 { (self.scale / 256.0).log2() }
    fn level(&self) -> u8 { self.zoom().ceil().clamp(0.0, FULL as f64) as u8 }
    /// Which drawing of an area suits.
    pub fn detail(&self) -> u8 { self.level() }
    pub fn point(&self, x: f64, y: f64) -> (f32, f32) { (((x - self.x) * self.scale) as f32 + self.w / 2.0, ((y - self.y) * self.scale) as f32 + self.h / 2.0) }
    /// The place under a point of the window.
    pub fn back(&self, px: f32, py: f32) -> (f64, f64) { (self.x + (px - self.w / 2.0) as f64 / self.scale, self.y + (py - self.h / 2.0) as f64 / self.scale) }
    pub fn pan(&self, dx: f32, dy: f32) -> View { View { x: self.x - dx as f64 / self.scale, y: self.y - dy as f64 / self.scale, ..*self }.kept() }
    /// The place under the point stays there.
    pub fn zoomed(&self, by: f64, px: f32, py: f32) -> View {
        let (x, y) = self.back(px, py);
        let s = View { scale: self.scale * by, ..*self }.kept().scale;
        View { x: x - (px - self.w / 2.0) as f64 / s, y: y - (py - self.h / 2.0) as f64 / s, scale: s, ..*self }.kept()
    }
    pub fn shifts(&self) -> Vec<f64> { if self.scale <= self.w as f64 { return vec![0.0] } let half = self.w as f64 / 2.0 / self.scale; [-1.0, 0.0, 1.0].into_iter().filter(|s| self.x + half > *s && self.x - half < 1.0 + s).collect() }
    pub fn meets(&self, b: Bounds, shift: f64) -> bool { let (a, z) = (self.back(0.0, 0.0), self.back(self.w, self.h)); b[0] + shift < z.0 && b[2] + shift > a.0 && b[1] < z.1 && b[3] > a.1 }
    /// The least rank of a city that is not shown yet.
    pub fn rank(&self) -> u8 { ((self.zoom() - 1.6) * 1.7).clamp(0.0, 20.0) as u8 }
}

/// From this drawing on nothing is thinned.
const FULL: u8 = 11;
fn joined(a: Bounds, b: Bounds) -> Bounds { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }
/// The greatest part and those that are near it or not much smaller: France without Guiana, Russia with Chukotka beyond the line of dates.
fn main_part(parts: &[Bounds]) -> Bounds {
    let size = |b: &Bounds| (b[2] - b[0]) * (b[3] - b[1]);
    let Some(big) = parts.iter().max_by(|a, b| size(a).total_cmp(&size(b))).copied() else { return [0.0, 0.0, 1.0, 1.0] };
    let wide = (big[2] - big[0]).max(big[3] - big[1]);
    parts.iter().fold(big, |a, b| {
        let mid = (b[0] + b[2]) / 2.0 - (big[0] + big[2]) / 2.0;
        let s = if mid > 0.5 { -1.0 } else if mid < -0.5 { 1.0 } else { 0.0 };
        let b = [b[0] + s, b[1], b[2] + s, b[3]];
        let gap = (b[0] - big[2]).max(big[0] - b[2]).max(b[1] - big[3]).max(big[1] - b[3]);
        if gap > wide * 0.7 && size(&b) < size(&big) * 0.5 { a } else { joined(a, b) }
    })
}
fn edges(r: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ { (0..r.len()).map(|k| (r[k], r[(k + 1) % r.len()])) }
fn inside(rings: &[Vec<Point>], x: f32, y: f32) -> bool { rings.iter().flat_map(|r| edges(r)).filter(|(a, b)| (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])).count() % 2 == 1 }
/// How far a point is from a piece of a line.
fn off(a: Point, b: Point, p: Point) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = if dx == 0.0 && dy == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0) };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
fn cross(a: Point, b: Point, c: Point) -> f64 { (b[0] as f64 - a[0] as f64) * (c[1] as f64 - a[1] as f64) - (b[1] as f64 - a[1] as f64) * (c[0] as f64 - a[0] as f64) }
/// Points go to the nearest knot of a net that is a bit finer than a point of the window: a border thinned from both of its sides stays one line.
pub fn thin(r: &[Point], zoom: u8) -> Vec<Point> {
    if zoom >= FULL { return r.to_vec() }
    let net = 256.0 * (1u32 << zoom) as f32 * 1.4;
    // in whole knots nothing is lost to rounding: a flat piece has no turn at all
    let flat = |a: [i64; 2], b: [i64; 2], c: [i64; 2]| (b[0] - a[0]) * (c[1] - a[1]) == (b[1] - a[1]) * (c[0] - a[0]);
    let mut out: Vec<[i64; 2]> = vec![];
    for p in r {
        let p = [(p[0] * net).round() as i64, (p[1] * net).round() as i64];
        // there and back again is nothing, a point on a straight line neither
        while out.len() > 1 && flat(out[out.len() - 2], out[out.len() - 1], p) { out.pop(); }
        if out.last() != Some(&p) { out.push(p) }
    }
    // the same where the end meets the beginning
    while out.len() > 2 { let n = out.len(); if out[0] == out[n - 1] || flat(out[n - 2], out[n - 1], out[0]) { out.pop(); } else if flat(out[n - 1], out[0], out[1]) { out.remove(0); } else { break } }
    out.into_iter().map(|p| [p[0] as f32 / net, p[1] as f32 / net]).collect()
}
/// Fills an outline by cutting its ears off. A line that crosses itself is still filled, only not exactly.
pub fn triangles(p: &[Point]) -> Vec<[u32; 3]> {
    let n = p.len();
    if n < 3 { return vec![] }
    let turn = if edges(p).map(|(a, b)| a[0] as f64 * b[1] as f64 - b[0] as f64 * a[1] as f64).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
    let side = |a: usize, b: usize, c: usize| cross(p[a], p[b], p[c]) * turn;
    let (mut before, mut after): (Vec<usize>, Vec<usize>) = ((0..n).map(|k| (k + n - 1) % n).collect(), (0..n).map(|k| (k + 1) % n).collect());
    // only a corner that looks inwards can stand in an ear
    let mut inward: Vec<usize> = (0..n).filter(|k| side(before[*k], *k, after[*k]) <= 0.0).collect();
    let mut looks = vec![false; n];
    for k in &inward { looks[*k] = true }
    let (mut out, mut left, mut at, mut missed, mut stale) = (Vec::with_capacity(n - 2), n, 0, 0, 0);
    while left > 2 {
        // the line crosses itself somewhere: the smallest corner goes, it does the least harm
        let forced = missed > left;
        if forced { let (mut k, mut best) = (at, (f64::MAX, at)); for _ in 0..left { let s = side(before[k], k, after[k]); if s > 0.0 && s < best.0 { best = (s, k) } k = after[k]; } at = best.1; }
        let (a, c) = (before[at], after[at]);
        let s = side(a, at, c);
        let (lo, hi) = ([p[a][0].min(p[at][0]).min(p[c][0]), p[a][1].min(p[at][1]).min(p[c][1])], [p[a][0].max(p[at][0]).max(p[c][0]), p[a][1].max(p[at][1]).max(p[c][1])]);
        let free = || !inward.iter().any(|k| looks[*k] && { let q = p[*k]; q[0] >= lo[0] && q[0] <= hi[0] && q[1] >= lo[1] && q[1] <= hi[1] && q != p[a] && q != p[at] && q != p[c] && side(a, at, *k) >= 0.0 && side(at, c, *k) >= 0.0 && side(c, a, *k) >= 0.0 });
        if s == 0.0 || forced || s > 0.0 && free() {
            if s > 0.0 { out.push([a as u32, at as u32, c as u32]) }
            (after[a], before[c]) = (c, a);
            if looks[at] { looks[at] = false; stale += 1 }
            left -= 1;
            for k in [a, c] { if looks[k] && side(before[k], k, after[k]) > 0.0 { looks[k] = false; stale += 1 } }
            if stale * 2 > inward.len() { inward.retain(|k| looks[*k]); stale = 0 }
            missed = 0;
            at = after[c];
        } else { missed += 1; at = c }
    }
    out
}

/// Five steps of a colour: the bounds between them, round numbers. Fewer when there is little to tell apart.
pub fn steps(v: &[f64]) -> Vec<f64> {
    let (lo, hi) = v.iter().filter(|x| x.is_finite()).fold((f64::MAX, f64::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
    if hi <= lo { return vec![] }
    // the round numbers next to those that part the values into equal groups: one great value does not make all the others alike
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = vec![];
    for k in 1..5 {
        let x = s[(s.len() * k / 5).min(s.len() - 1)];
        let ten = 10f64.powf(((hi - lo) / 5.0).log10().floor()) / 2.0;
        let r = [ten * 10.0, ten * 2.0, ten, ten / 5.0].into_iter().map(|t| (x / t).round() * t).find(|r| *r > lo && (r - x).abs() <= x.abs().max((hi - lo) / 20.0) * 0.12).unwrap_or(x);
        if r > lo && r <= hi && out.last().is_none_or(|l| r > *l) { out.push(r) }
    }
    out
}
pub fn step(bounds: &[f64], v: f64) -> usize { bounds.iter().filter(|b| v >= **b).count() }
