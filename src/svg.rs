//! SVG pictures, which newer configurations have for icons: shapes, paths, colours, gradients, lines, clipping. What an icon does not need (texts, filters, masks) is passed over.
//! The picture becomes pixels, so everything that takes a PNG takes it. No library is needed.

use roxmltree::{Document, Node};
use std::collections::HashMap;

type P = (f32, f32);
type Line = Vec<P>;
/// `matrix(a, b, c, d, e, f)`
#[derive(Clone, Copy)]
struct Turn([f32; 6]);
impl Turn {
    const NO: Turn = Turn([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn at(&self, (x, y): P) -> P { let m = self.0; (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]) }
    /// First `o`, then this one.
    fn after(&self, o: Turn) -> Turn { let (a, b) = (self.0, o.0); Turn([a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]]) }
    fn back(&self) -> Turn { let m = self.0; let d = m[0] * m[3] - m[1] * m[2]; let d = if d.abs() < 1e-9 { 1.0 } else { d }; Turn([m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, (m[2] * m[5] - m[3] * m[4]) / d, (m[1] * m[4] - m[0] * m[5]) / d]) }
    fn read(t: &str) -> Turn {
        t.split(')').filter_map(|x| x.split_once('(')).fold(Turn::NO, |all, (name, args)| {
            let a = numbers(args);
            let g = |k: usize, d: f32| a.get(k).copied().unwrap_or(d);
            all.after(match name.trim_matches(|c: char| c == ',' || c.is_whitespace()) {
                "matrix" if a.len() == 6 => Turn([a[0], a[1], a[2], a[3], a[4], a[5]]),
                "translate" => Turn([1.0, 0.0, 0.0, 1.0, g(0, 0.0), g(1, 0.0)]),
                "scale" => Turn([g(0, 1.0), 0.0, 0.0, g(1, g(0, 1.0)), 0.0, 0.0]),
                "rotate" => { let (s, c) = g(0, 0.0).to_radians().sin_cos(); let (x, y) = (g(1, 0.0), g(2, 0.0)); Turn([c, s, -s, c, x - c * x + s * y, y - s * x - c * y]) }
                "skewX" => Turn([1.0, 0.0, g(0, 0.0).to_radians().tan(), 1.0, 0.0, 0.0]),
                "skewY" => Turn([1.0, g(0, 0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
                _ => Turn::NO,
            })
        })
    }
}
/// Numbers one after another: `1.5.5-2e-1` is three of them.
fn numbers(t: &str) -> Vec<f32> { let (mut b, mut out) = (t.as_bytes(), vec![]); while let Some((n, rest)) = number(b) { out.push(n); b = rest } out }
fn number(mut b: &[u8]) -> Option<(f32, &[u8])> {
    while matches!(b.first(), Some(b' ' | b',' | b'\t' | b'\n' | b'\r')) { b = &b[1..] }
    let (mut k, mut dot, mut e) = (0, false, false);
    while let Some(c) = b.get(k) {
        match c {
            b'0'..=b'9' => {}
            b'+' | b'-' if k == 0 || matches!(b[k - 1], b'e' | b'E') => {}
            b'.' if !dot && !e => dot = true,
            b'e' | b'E' if !e && k > 0 && matches!(b.get(k + 1), Some(b'0'..=b'9' | b'-' | b'+')) => e = true,
            _ => break,
        }
        k += 1;
    }
    Some((std::str::from_utf8(&b[..k]).ok()?.parse().ok()?, &b[k..]))
}
#[derive(Clone)]
enum Paint { None, Flat([u8; 3]), Slope(std::rc::Rc<Slope>) }
/// A gradient: from `a` to `b`, or around `a` with the radius `r`.
struct Slope { a: P, b: P, r: Option<f32>, back: Turn, boxed: bool, stops: Vec<(f32, [f32; 4])> }
impl Slope {
    fn at(&self, p: P) -> [f32; 4] {
        let p = self.back.at(p);
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let t = match self.r { Some(r) => ((p.0 - self.a.0).hypot(p.1 - self.a.1)) / r.max(1e-6), None => ((p.0 - self.a.0) * dx + (p.1 - self.a.1) * dy) / (dx * dx + dy * dy).max(1e-9) };
        let k = self.stops.iter().position(|s| s.0 >= t).unwrap_or(self.stops.len());
        if k == 0 { return self.stops[0].1 }
        if k == self.stops.len() { return self.stops[k - 1].1 }
        let ((x, a), (y, b)) = (self.stops[k - 1], self.stops[k]);
        let f = (t - x) / (y - x).max(1e-6);
        std::array::from_fn(|n| a[n] + (b[n] - a[n]) * f)
    }
}
/// What goes from a group to what is inside.
#[derive(Clone)]
struct Style { fill: Paint, stroke: Paint, width: f32, fill_part: f32, stroke_part: f32, part: f32, even: bool, clip: Option<std::rc::Rc<Vec<f32>>>, turn: Turn }

/// The words of `style="a: b; c: d"` win over the attributes.
fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> { n.attribute("style").and_then(|s| s.split(';').filter_map(|x| x.split_once(':')).find(|x| x.0.trim() == name).map(|x| x.1.trim())).or_else(|| n.attribute(name)) }
fn num(n: Node, name: &str) -> Option<f32> { attr(n, name).and_then(|v| { let k = number(v.as_bytes())?; Some(if k.1.first() == Some(&b'%') { k.0 / 100.0 } else { k.0 }) }) }
fn colour(t: &str) -> Option<[u8; 3]> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix('#') {
        let h: String = if h.len() == 3 || h.len() == 4 { h.chars().take(3).flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
        let v = u32::from_str_radix(&h, 16).ok().filter(|_| h.len() == 6)?;
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }
    if let Some(a) = t.strip_prefix("rgb") { let a = a.trim_start_matches('a').trim_start_matches('('); let v = numbers(a); return (v.len() >= 3).then(|| [v[0] as u8, v[1] as u8, v[2] as u8]) }
    Some(match t.to_ascii_lowercase().as_str() { "black" | "currentcolor" => [0; 3], "white" => [255; 3], "red" => [255, 0, 0], "green" => [0, 128, 0], "lime" => [0, 255, 0], "blue" => [0, 0, 255], "yellow" => [255, 255, 0], "orange" => [255, 165, 0], "gray" | "grey" => [128; 3], "silver" => [192; 3], "navy" => [0, 0, 128], "purple" => [128, 0, 128], "maroon" => [128, 0, 0], "teal" => [0, 128, 128], "aqua" | "cyan" => [0, 255, 255], "magenta" | "fuchsia" => [255, 0, 255], _ => return None })
}

struct Board<'a, 'd> { w: usize, h: usize, /** Premultiplied. */ rgba: Vec<[f32; 4]>, ids: HashMap<&'a str, Node<'a, 'd>> }

/// The size and the pixels, four bytes each, not premultiplied.
pub fn render(text: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let d = Document::parse(text).map_err(|e| format!("SVG: {e}"))?;
    let r = d.root_element();
    if r.tag_name().name() != "svg" { return Err("SVG: нет картинки".into()) }
    let view = r.attribute("viewBox").map(numbers).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    // `width="100%"` says nothing of the size
    let size = |n: &str| r.attribute(n).filter(|v| !v.ends_with('%')).and_then(|v| number(v.as_bytes())).map(|v| v.0).filter(|v| *v > 0.0);
    let (w, h) = match (size("width"), size("height"), &view) { (Some(w), Some(h), _) => (w, h), (w, h, Some(v)) => { let k = w.map(|w| w / v[2]).or(h.map(|h| h / v[3])).unwrap_or(1.0); (v[2] * k, v[3] * k) } (w, h, None) => (w.unwrap_or(100.0), h.unwrap_or(100.0)) };
    if w > 8192.0 || h > 8192.0 { return Err("SVG: слишком большая картинка".into()) }
    let turn = view.map_or(Turn::NO, |v| { let k = (w / v[2]).min(h / v[3]); Turn([k, 0.0, 0.0, k, (w - v[2] * k) / 2.0 - v[0] * k, (h - v[3] * k) / 2.0 - v[1] * k]) });
    let (w, h) = ((w.round() as usize).max(1), (h.round() as usize).max(1));
    let mut b = Board { w, h, rgba: vec![[0.0; 4]; w * h], ids: d.descendants().filter_map(|n| Some((n.attribute("id")?, n))).collect() };
    b.node(r, &Style { fill: Paint::Flat([0; 3]), stroke: Paint::None, width: 1.0, fill_part: 1.0, stroke_part: 1.0, part: 1.0, even: false, clip: None, turn }, 0);
    let out = b.rgba.iter().flat_map(|p| { let a = p[3].min(1.0); let c = |v: f32| if a > 0.0 { (v / a).round().clamp(0.0, 255.0) as u8 } else { 0 }; [c(p[0]), c(p[1]), c(p[2]), (a * 255.0).round() as u8] }).collect();
    Ok((w, h, out))
}
impl<'a, 'd> Board<'a, 'd> {
    fn paint(&self, t: &str) -> Option<Paint> {
        if t == "none" || t == "transparent" { return Some(Paint::None) }
        let Some(id) = link(t) else { return colour(t).map(Paint::Flat) };
        let g = *self.ids.get(id)?;
        // what a gradient lacks is in the one it names
        let more = g.attributes().find(|a| a.name() == "href").and_then(|a| self.ids.get(a.value().trim_start_matches('#')).copied());
        let get = |n: &str| num(g, n).or_else(|| num(more?, n));
        let stops = |g: Node| -> Vec<(f32, [f32; 4])> { g.children().filter(|s| s.has_tag_name((g.tag_name().namespace().unwrap_or(""), "stop"))).map(|s| { let c = attr(s, "stop-color").and_then(colour).unwrap_or([0; 3]); (num(s, "offset").unwrap_or(0.0), [c[0] as f32, c[1] as f32, c[2] as f32, num(s, "stop-opacity").unwrap_or(1.0)]) }).collect() };
        let mut s = stops(g);
        if s.is_empty() { s = more.map(stops).unwrap_or_default() }
        if s.is_empty() { return Some(Paint::None) }
        let round = g.tag_name().name() == "radialGradient";
        let turn = g.attribute("gradientTransform").map_or(Turn::NO, Turn::read);
        let boxed = g.attribute("gradientUnits").or_else(|| more?.attribute("gradientUnits")) != Some("userSpaceOnUse");
        let (a, b, r) = if round { ((get("cx").unwrap_or(0.5), get("cy").unwrap_or(0.5)), (0.0, 0.0), Some(get("r").unwrap_or(0.5))) } else { ((get("x1").unwrap_or(0.0), get("y1").unwrap_or(0.0)), (get("x2").unwrap_or(1.0), get("y2").unwrap_or(0.0)), None) };
        Some(Paint::Slope(std::rc::Rc::new(Slope { a, b, r, back: turn, boxed, stops: s })))
    }
    fn node(&mut self, n: Node<'a, 'd>, up: &Style, deep: usize) {
        if !n.is_element() || deep > 30 || attr(n, "display") == Some("none") { return }
        let mut s = up.clone();
        if let Some(t) = n.attribute("transform") { s.turn = s.turn.after(Turn::read(t)) }
        if let Some(p) = attr(n, "fill").and_then(|t| self.paint(t)) { s.fill = p }
        if let Some(p) = attr(n, "stroke").and_then(|t| self.paint(t)) { s.stroke = p }
        if let Some(v) = num(n, "stroke-width") { s.width = v }
        if let Some(v) = num(n, "fill-opacity") { s.fill_part = v }
        if let Some(v) = num(n, "stroke-opacity") { s.stroke_part = v }
        if let Some(v) = num(n, "opacity") { s.part *= v }
        if let Some(v) = attr(n, "fill-rule") { s.even = v == "evenodd" }
        if let Some(c) = attr(n, "clip-path").and_then(link).and_then(|id| self.ids.get(id).copied()) {
            let mut all = vec![0f32; self.w * self.h];
            for k in c.children().filter(|k| k.is_element()) {
                let t = k.attribute("transform").map_or(s.turn, |t| s.turn.after(Turn::read(t)));
                for (a, x) in all.iter_mut().zip(self.cover(&turned(&shape(k), t), attr(k, "clip-rule") == Some("evenodd"))) { *a = a.max(x) }
            }
            if let Some(old) = &s.clip { for (a, x) in all.iter_mut().zip(old.iter()) { *a *= x } }
            s.clip = Some(std::rc::Rc::new(all));
        }
        match n.tag_name().name() {
            "svg" | "g" | "a" | "switch" => for k in n.children() { self.node(k, &s, deep + 1) },
            "use" => { let to = n.attributes().find(|a| a.name() == "href").and_then(|a| self.ids.get(a.value().trim_start_matches('#')).copied()); if let Some(k) = to { s.turn = s.turn.after(Turn([1.0, 0.0, 0.0, 1.0, num(n, "x").unwrap_or(0.0), num(n, "y").unwrap_or(0.0)])); self.node(k, &s, deep + 1) } }
            "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" => {
                let own = shape(n);
                if !matches!(s.fill, Paint::None) { let c = self.cover(&turned(&own, s.turn), s.even); self.put(&c, &s.fill, s.fill_part, &own, &s) }
                if !matches!(s.stroke, Paint::None) && s.width > 0.0 { let c = self.cover(&turned(&border(&own, s.width / 2.0, attr(n, "stroke-linecap") == Some("round"), attr(n, "stroke-linejoin") == Some("round")), s.turn), false); self.put(&c, &s.stroke, s.stroke_part, &own, &s) }
            }
            _ => {}
        }
    }
    /// How much of every pixel is inside: the lines are cut four times in a row of pixels.
    fn cover(&self, lines: &[(Line, bool)], even: bool) -> Vec<f32> {
        const CUTS: usize = 4;
        let mut out = vec![0f32; self.w * self.h];
        let edges: Vec<(P, P)> = lines.iter().flat_map(|(l, _)| (0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()]))).filter(|(a, b)| a.1 != b.1).collect();
        let mut hits: Vec<(f32, i32)> = vec![];
        for cut in 0..self.h * CUTS {
            let y = (cut as f32 + 0.5) / CUTS as f32;
            hits.clear();
            hits.extend(edges.iter().filter(|(a, b)| (a.1 <= y) != (b.1 <= y)).map(|(a, b)| (a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0), if a.1 < b.1 { 1 } else { -1 })));
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let row = &mut out[cut / CUTS * self.w..][..self.w];
            let mut turns = 0;
            for h in hits.windows(2) {
                turns += h[0].1;
                if if even { turns % 2 == 0 } else { turns == 0 } { continue }
                let (x0, x1) = (h[0].0.max(0.0), h[1].0.min(self.w as f32));
                if x1 <= x0 { continue }
                for x in x0 as usize..(x1.ceil() as usize).min(self.w) { row[x] += (x1.min(x as f32 + 1.0) - x0.max(x as f32)) / CUTS as f32 }
            }
        }
        out
    }
    fn put(&mut self, cover: &[f32], p: &Paint, part: f32, own: &[(Line, bool)], s: &Style) {
        // a gradient of a shape is measured in the shape or in the drawing
        let slope = if let Paint::Slope(g) = p {
            let (x0, y0, x1, y1) = own.iter().flat_map(|l| &l.0).fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
            let of = if g.boxed { s.turn.after(Turn([x1 - x0, 0.0, 0.0, y1 - y0, x0, y0])) } else { s.turn };
            Some(Slope { a: g.a, b: g.b, r: g.r, back: of.after(g.back).back(), boxed: false, stops: g.stops.clone() })
        } else { None };
        for (k, c) in cover.iter().enumerate().filter(|c| *c.1 > 0.0) {
            let rgba = match (p, &slope) { (Paint::Flat(c), _) => [c[0] as f32, c[1] as f32, c[2] as f32, 1.0], (_, Some(g)) => g.at(((k % self.w) as f32 + 0.5, (k / self.w) as f32 + 0.5)), _ => continue };
            let a = c.min(1.0) * rgba[3] * part * s.part * s.clip.as_ref().map_or(1.0, |c| c[k].min(1.0));
            let to = &mut self.rgba[k];
            for n in 0..3 { to[n] = rgba[n] * a + to[n] * (1.0 - a) }
            to[3] = a + to[3] * (1.0 - a);
        }
    }
}
fn link(t: &str) -> Option<&str> { Some(t.trim().strip_prefix("url(")?.trim_start_matches(['"', '\'', '#']).split([')', '"', '\'']).next().unwrap_or("")) }
fn turned(all: &[(Line, bool)], t: Turn) -> Vec<(Line, bool)> { all.iter().map(|(l, c)| (l.iter().map(|p| t.at(*p)).collect(), *c)).collect() }
/// The outline of an element: lines and whether each is closed.
fn shape(n: Node) -> Vec<(Line, bool)> {
    let g = |a: &str| num(n, a).unwrap_or(0.0);
    match n.tag_name().name() {
        "path" => path(n.attribute("d").unwrap_or("")),
        "rect" => {
            let (x, y, w, h) = (g("x"), g("y"), g("width"), g("height"));
            if w <= 0.0 || h <= 0.0 { return vec![] }
            let (rx, ry) = (num(n, "rx").or(num(n, "ry")).unwrap_or(0.0).min(w / 2.0), num(n, "ry").or(num(n, "rx")).unwrap_or(0.0).min(h / 2.0));
            if rx <= 0.0 || ry <= 0.0 { return vec![(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)] }
            let l = [(x + w - rx, y + ry, 270.0), (x + w - rx, y + h - ry, 0.0), (x + rx, y + h - ry, 90.0), (x + rx, y + ry, 180.0f32)].iter().flat_map(|c| (0..=8).map(move |k| { let (s, o) = (c.2 + k as f32 * 11.25).to_radians().sin_cos(); (c.0 + rx * o, c.1 + ry * s) })).collect();
            vec![(l, true)]
        }
        "circle" | "ellipse" => {
            let (rx, ry) = if n.tag_name().name() == "circle" { (g("r"), g("r")) } else { (g("rx"), g("ry")) };
            vec![((0..48).map(|k| { let (s, c) = (k as f32 * 7.5).to_radians().sin_cos(); (g("cx") + rx * c, g("cy") + ry * s) }).collect(), true)]
        }
        "line" => vec![(vec![(g("x1"), g("y1")), (g("x2"), g("y2"))], false)],
        "polyline" | "polygon" => vec![(numbers(n.attribute("points").unwrap_or("")).chunks_exact(2).map(|p| (p[0], p[1])).collect(), n.tag_name().name() == "polygon")],
        _ => vec![],
    }
}
/// The commands of `d`: small letters go from the last point.
fn path(d: &str) -> Vec<(Line, bool)> {
    let (mut out, mut line, mut b): (Vec<(Line, bool)>, Line, &[u8]) = (vec![], vec![], d.as_bytes());
    let (mut at, mut start, mut hand, mut last, mut cmd) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0), b' ', b' ');
    loop {
        while matches!(b.first(), Some(b' ' | b',' | b'\t' | b'\n' | b'\r')) { b = &b[1..] }
        let Some(c) = b.first() else { break };
        if c.is_ascii_alphabetic() { cmd = *c; b = &b[1..] } else if cmd == b'M' { cmd = b'L' } else if cmd == b'm' { cmd = b'l' } else if matches!(cmd, b'z' | b'Z' | b' ') { break }
        let big = cmd.to_ascii_uppercase();
        if big == b'Z' { if !line.is_empty() { out.push((std::mem::take(&mut line), true)) } at = start; last = big; continue }
        let need = match big { b'M' | b'L' | b'T' => 2, b'H' | b'V' => 1, b'C' => 6, b'S' | b'Q' => 4, b'A' => 7, _ => break };
        let mut a = [0f32; 7];
        let mut whole = true;
        for (k, x) in a.iter_mut().enumerate().take(need) {
            // the two marks of an arc may stand without a space
            if big == b'A' && (k == 3 || k == 4) {
                while matches!(b.first(), Some(b' ' | b',' | b'\n' | b'\r' | b'\t')) { b = &b[1..] }
                let Some(c @ (b'0' | b'1')) = b.first() else { whole = false; break };
                *x = (c - b'0') as f32; b = &b[1..]; continue;
            }
            match number(b) { Some((n, rest)) => { *x = n; b = rest } None => { whole = false; break } }
        }
        if !whole { break }
        let (ox, oy) = if cmd.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let p = |k: usize| (a[k] + ox, a[k + 1] + oy);
        if big == b'M' { if line.len() > 1 { out.push((std::mem::take(&mut line), false)) } line.clear(); at = p(0); start = at; last = big; continue }
        if line.is_empty() { line.push(at) }
        let mirror = |yes: bool| if yes { (2.0 * at.0 - hand.0, 2.0 * at.1 - hand.1) } else { at };
        match big {
            b'L' => { at = p(0); line.push(at) }
            b'H' => { at.0 = a[0] + ox; line.push(at) }
            b'V' => { at.1 = a[0] + oy; line.push(at) }
            b'C' | b'S' => { let (c1, c2, to) = if big == b'C' { (p(0), p(2), p(4)) } else { (mirror(matches!(last, b'C' | b'S')), p(0), p(2)) }; bend(&mut line, at, c1, c2, to); hand = c2; at = to }
            b'Q' | b'T' => {
                let (c, to) = if big == b'Q' { (p(0), p(2)) } else { (mirror(matches!(last, b'Q' | b'T')), p(0)) };
                let third = |e: P| (e.0 + (c.0 - e.0) * 2.0 / 3.0, e.1 + (c.1 - e.1) * 2.0 / 3.0);
                bend(&mut line, at, third(at), third(to), to); hand = c; at = to;
            }
            _ => { let to = p(5); arc(&mut line, at, (a[0].abs(), a[1].abs()), a[2].to_radians(), a[3] != 0.0, a[4] != 0.0, to); at = to }
        }
        last = big;
    }
    if line.len() > 1 { out.push((line, false)) }
    out
}
fn bend(l: &mut Line, a: P, b: P, c: P, d: P) { for k in 1..=12 { let t = k as f32 / 12.0; let u = 1.0 - t; let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d; l.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))) } }
/// An arc by its ends, as the standard finds the centre.
fn arc(l: &mut Line, a: P, (mut rx, mut ry): P, turn: f32, large: bool, sweep: bool, b: P) {
    if rx == 0.0 || ry == 0.0 || a == b { l.push(b); return }
    let (s, c) = turn.sin_cos();
    let (dx, dy) = ((a.0 - b.0) / 2.0, (a.1 - b.1) / 2.0);
    let (x, y) = (c * dx + s * dy, c * dy - s * dx);
    let big = (x / rx).powi(2) + (y / ry).powi(2);
    if big > 1.0 { rx *= big.sqrt(); ry *= big.sqrt() }
    let under = (rx * ry).powi(2) - (rx * y).powi(2) - (ry * x).powi(2);
    let k = (under.max(0.0) / ((rx * y).powi(2) + (ry * x).powi(2)).max(1e-12)).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let (mx, my) = (c * cx - s * cy + (a.0 + b.0) / 2.0, s * cx + c * cy + (a.1 + b.1) / 2.0);
    let from = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut by = ((-y - cy) / ry).atan2((-x - cx) / rx) - from;
    if sweep && by < 0.0 { by += std::f32::consts::TAU } else if !sweep && by > 0.0 { by -= std::f32::consts::TAU }
    let n = (by.abs() / 0.2).ceil().max(1.0) as usize;
    for k in 1..n { let (t, u) = (from + by * k as f32 / n as f32).sin_cos(); l.push((mx + c * rx * u - s * ry * t, my + s * rx * u + c * ry * t)) }
    l.push(b);
}
/// The area of a line `r` wide to each side: a box for every piece and something at every joint, all going the same way round.
fn border(all: &[(Line, bool)], r: f32, round_end: bool, round_joint: bool) -> Vec<(Line, bool)> {
    let mut out = vec![];
    let mut add = |mut l: Line| { let area: f32 = (0..l.len()).map(|k| { let (a, b) = (l[k], l[(k + 1) % l.len()]); a.0 * b.1 - b.0 * a.1 }).sum(); if area < 0.0 { l.reverse() } out.push((l, true)) };
    let ball = |p: P| -> Line { (0..16).map(|k| { let (s, c) = (k as f32 * 22.5).to_radians().sin_cos(); (p.0 + r * c, p.1 + r * s) }).collect() };
    for (l, closed) in all {
        let mut l = l.clone();
        l.dedup();
        if *closed && l.len() > 1 && l.first() == l.last() { l.pop(); }
        let n = l.len();
        if n < 2 { continue }
        let side = |a: P, b: P| { let d = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6); (-(b.1 - a.1) / d * r, (b.0 - a.0) / d * r) };
        let pieces = if *closed { n } else { n - 1 };
        for k in 0..pieces { let (a, b) = (l[k], l[(k + 1) % n]); let s = side(a, b); add(vec![(a.0 + s.0, a.1 + s.1), (b.0 + s.0, b.1 + s.1), (b.0 - s.0, b.1 - s.1), (a.0 - s.0, a.1 - s.1)]) }
        for k in if *closed { 0..n } else { 1..n - 1 } {
            let (a, p, b) = (l[(k + n - 1) % n], l[k], l[(k + 1) % n]);
            if round_joint { add(ball(p)); continue }
            // the outer corner: a point as far as four halves of the width, else cut off
            let (s, t) = (side(a, p), side(p, b));
            let (s, t) = if s.0 * t.1 - s.1 * t.0 > 0.0 { ((-s.0, -s.1), (-t.0, -t.1)) } else { (s, t) };
            let m = (s.0 + t.0, s.1 + t.1);
            let long = (m.0 * m.0 + m.1 * m.1) / (2.0 * r * r);
            let mut c = vec![p, (p.0 + s.0, p.1 + s.1)];
            if long > 0.125 { c.push((p.0 + m.0 / long, p.1 + m.1 / long)) }
            c.push((p.0 + t.0, p.1 + t.1));
            add(c);
        }
        if round_end && !*closed { add(ball(l[0])); add(ball(l[n - 1])) }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(t: &str, x: usize, y: usize) -> [u8; 4] { let (w, _, p) = render(&format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 32 32\">{t}</svg>")).unwrap(); p[(y * w + x) * 4..][..4].try_into().unwrap() }
    #[test]
    fn shapes_paths_and_colours_become_pixels() {
        let red = [255, 0, 0, 255];
        assert_eq!((at("<rect x='4' y='4' width='8' height='8' fill='#F00'/>", 3, 3), at("<rect x='4' y='4' width='8' height='8' fill='red'/>", 7, 7)), (red, [0; 4]));
        // the arc and the small letters; a hole by the rule of odd turns
        assert_eq!(at("<path fill='#ff0000' d='M16 0a16 16 0 100 32 16 16 0 000-32z'/>", 8, 8), red);
        let ring = "<path style='fill:#ff0000;fill-rule:evenodd' d='M0 0H32V32H0ZM8,8h16v16h-16z'/>";
        assert_eq!((at(ring, 1, 1), at(ring, 8, 8)), (red, [0; 4]));
        assert_eq!(at("<g transform='translate(16 0) scale(2)' opacity='.5'><path d='M0 0h4v4H0z' fill='red'/></g>", 9, 1), [255, 0, 0, 128]);
        assert_eq!((at("<path d='M0 16H32' stroke='red' stroke-width='4'/>", 5, 8), at("<path d='M0 16H32' stroke='red' stroke-width='4'/>", 5, 10)), (red, [0; 4]));
        // a corner of a line is sharp
        assert_eq!(at("<path d='M4 28V4H28' stroke='red' stroke-width='4' fill='none'/>", 1, 1), red);
    }
    #[test]
    fn a_gradient_and_a_clip() {
        let t = "<defs><linearGradient id='g' x1='0' y1='0' x2='32' y2='0' gradientUnits='userSpaceOnUse'><stop stop-color='#000000'/><stop offset='1' stop-color='white'/></linearGradient><clipPath id='c'><rect width='16' height='32'/></clipPath></defs><g clip-path='url(#c)'><rect width='32' height='32' fill='url(#g)'/></g>";
        assert_eq!((at(t, 0, 0), at(t, 7, 3), at(t, 9, 3)), ([8, 8, 8, 255], [120, 120, 120, 255], [0; 4]));
        assert!(render("<svg xmlns='http://www.w3.org/2000/svg'><rect width='5'/>").is_err());
    }
}
