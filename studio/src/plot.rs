//! Shapes of a chart on the screen. The same shapes go to PDF and HTML.
use crate::look::{bold, sans};
use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape as Mark, Stroke, epaint, pos2, vec2};
use epaint::{Mesh, PathShape, PathStroke};
use registr::chart::{Anchor, Shape};
use registr::pages::wedge;

fn paint(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
/// Draws shapes on white paper: their top left corner is at `at`, `z`: how much bigger they are.
pub fn shapes(p: &Painter, shapes: &[Shape], at: Pos2, z: f32) { on(p, shapes, at, z, Color32::WHITE) }
/// The same on paper of another colour: it is seen around dots.
pub fn on(p: &Painter, shapes: &[Shape], at: Pos2, z: f32, paper: Color32) {
    let to = |x: f32, y: f32| at + vec2(x, y) * z;
    for s in shapes {
        match s {
            Shape::Rect { x, y, w, h, fill, round, .. } => { let [nw, ne, se, sw] = round.map(|r| (r * z).round() as u8); p.rect_filled(Rect::from_min_size(to(*x, *y), vec2(*w, *h) * z), CornerRadius { nw, ne, sw, se }, paint(*fill)); }
            Shape::Line { points, color, width, .. } => { p.add(PathShape::line(points.iter().map(|q| to(q.0, q.1)).collect(), PathStroke::new(width * z, paint(*color)))); }
            Shape::Area { points, fill, alpha, .. } => { p.add(area(points, at, z, paint(*fill).gamma_multiply(*alpha))); }
            Shape::Dot { x, y, r, fill, .. } if *r < 3.0 => { p.circle_filled(to(*x, *y), (r + 0.75) * z, paint(*fill)); }
            Shape::Dot { x, y, r, fill, .. } => { p.circle(to(*x, *y), r * z, paint(*fill), Stroke::new(1.5 * z, paper)); }
            Shape::Slice { x, y, r, from, to: end, fill, .. } => { p.add(slice(to(*x, *y), r * z, *from, *end, paint(*fill))); }
            Shape::Text { x, y, text, size, bold: strong, anchor, color, .. } => {
                let g = p.layout_no_wrap(text.clone(), if *strong { bold(size * z) } else { sans(size * z) }, paint(*color));
                // letters stand on the line, wherever the font begins
                let up = g.rows.first().and_then(|r| Some(r.pos.y + r.row.glyphs.first()?.pos.y)).unwrap_or(0.0);
                let left = match anchor { Anchor::Start => 0.0, Anchor::Middle => g.size().x / 2.0, Anchor::End => g.size().x };
                p.galley(to(*x, *y) - vec2(left, up), g, paint(*color));
            }
        }
    }
}
/// An outline that goes along its upper line and back along the lower one, as `x` with both of its `y`. Lines that cross get a point there.
fn band(points: &[(f32, f32)]) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = vec![];
    for (a, b) in points.iter().zip(points.iter().rev()).take(points.len().div_ceil(2)) {
        if let Some([x, up, low]) = out.last().copied() {
            let (was, now) = (up - low, a.1 - b.1);
            if was * now < 0.0 { let k = was / (was - now); let y = up + (a.1 - up) * k; out.push([x + (a.0 - x) * k, y, y]) }
        }
        out.push([a.0, a.1, b.1]);
    }
    out
}
/// A filled outline as quads between its lines: it has valleys, so it is not convex. The band of epaint is not used: it is pale where the lines meet.
fn area(points: &[(f32, f32)], at: Pos2, z: f32, fill: Color32) -> Mark {
    let mut m = Mesh::default();
    for (k, [x, a, b]) in band(points).into_iter().enumerate() {
        let (x, up, low) = (at.x + x * z, at.y + a.min(b) * z, at.y + a.max(b) * z);
        let mid = (up + low) / 2.0;
        // both edges are soft: half a point outside, half a point inside
        for (y, c) in [(up - 0.5, Color32::TRANSPARENT), ((up + 0.5).min(mid), fill), ((low - 0.5).max(mid), fill), (low + 0.5, Color32::TRANSPARENT)] { m.colored_vertex(pos2(x, y), c) }
        if k > 0 { let n = k as u32 * 4; for i in 0..3 { m.add_triangle(n + i - 4, n + i, n + i + 1); m.add_triangle(n + i - 4, n + i + 1, n + i - 3) } }
    }
    m.into()
}
/// A part of a circle as triangles with a common corner: it may be more than a half, so it is not convex.
fn slice(c: Pos2, r: f32, from: f32, to: f32, fill: Color32) -> Mark {
    if to - from > 0.9999 { return Mark::circle_filled(c, r, fill) }
    let (corner, a, b) = wedge(r, from, to);
    let n = ((b - a) * r.max(1.0).sqrt() * 1.5).ceil().clamp(2.0, 200.0) as usize;
    let mut v = vec![c + vec2(corner.0, corner.1)];
    v.extend((0..=n).map(|k| { let t = a + (b - a) * k as f32 / n as f32; pos2(c.x + t.sin() * r, c.y - t.cos() * r) }));
    // triangles go from the first point, and it sees all others
    Mark::convex_polygon(v, fill, Stroke::NONE)
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
    /// How much of the screen the triangles of shapes cover, by their colours' strength.
    fn cover(m: Mark) -> f32 {
        let c = Context::default();
        let mut out = 0.0;
        c.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for x in c.tessellate(vec![epaint::ClippedShape::new(Rect::EVERYTHING, m)], 1.0) {
            let epaint::Primitive::Mesh(m) = x.primitive else { continue };
            for t in m.triangles() { let [a, b, c] = t.map(|k| &m.vertices[k as usize]); out += (b.pos - a.pos).rot90().dot(c.pos - a.pos).abs() / 2.0 * (a.color.a() as f32 + b.color.a() as f32 + c.color.a() as f32) / 765.0 }
        }
        out
    }
    #[test]
    fn slices_cover_what_they_must() {
        for (from, to) in [(0.0, 1.0), (0.0, 0.1), (0.2, 0.7), (0.1, 0.95), (0.3, 0.31)] {
            let whole = std::f32::consts::PI * 10_000.0 * (to - from);
            let got = cover(slice(pos2(200.0, 200.0), 100.0, from, to, Color32::RED));
            // a pixel of paper along both sides
            assert!(got < whole * 1.01 && got > whole - 240.0, "{from}..{to}: {got} of {whole}");
        }
    }
    #[test]
    fn an_area_under_a_line_is_not_filled_above_it() {
        // a valley, then the line goes under zero
        assert_eq!(band(&[(0.0, 0.0), (10.0, 80.0), (20.0, 0.0), (30.0, 250.0), (30.0, 100.0), (20.0, 100.0), (10.0, 100.0), (0.0, 100.0)]), [[0.0, 0.0, 100.0], [10.0, 80.0, 100.0], [20.0, 0.0, 100.0], [24.0, 100.0, 100.0], [30.0, 250.0, 100.0]]);
        // a valley down to the lower line: a half of each part is filled at full strength
        let v = area(&[(0.0, 0.0), (100.0, 100.0), (200.0, 0.0), (200.0, 100.0), (100.0, 100.0), (0.0, 100.0)], pos2(10.0, 10.0), 1.0, Color32::RED);
        assert!((cover(v) - 10_000.0).abs() < 60.0);
    }
}
