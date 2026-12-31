//! The map of a business process on a canvas: blocks, lines, what is passed and what waits. It is drawn alike in the configurator and in the window of a process. The mockup is `docs/sxema.html`.
use crate::icons;
use crate::look::{Look, bold, icons as signs, sans};
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Key, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use registr::route::{Point, Route, Stand, Step};
use registr::t;

/// What is shown besides the map itself.
pub struct Marks<'a> {
    pub on: Option<usize>, /** The line that is chosen. */ pub line: Option<usize>, pub bad: &'a [usize],
    /// Where the process stands: only in the window of a process.
    pub stand: Option<&'a Stand>,
    /// The second line of a block: who does it, what is asked.
    pub sub: &'a dyn Fn(usize) -> String,
    /// Blocks may be moved, lines may be drawn from the ports of the chosen block.
    pub edit: bool,
}
#[derive(PartialEq, Debug)]
pub enum Did {
    /// A press on a block, on a line, on an empty place.
    Point(usize), Line(usize), Free,
    /// A block is pulled by so much, in units of the map; it is let go.
    Pull(usize, [f32; 2]), Drop(usize),
    /// A line from a port of a block to another block.
    Join(usize, i32, usize),
    /// Keys on the chosen block.
    Delete,
}
enum Hand { Block(usize), Port(usize, i32, Pos2), Paper }
/// How the map lies in its window. No zoom of its own: the whole map is seen.
#[derive(Default)]
pub struct Canvas { pub zoom: Option<f32>, off: Vec2, hand: Option<Hand>, now: f32, /** All of the map as it was when a block was taken: the paper does not move under the hand. */ held: Option<Rect> }

pub fn sign(s: Step) -> &'static str {
    match s { Step::Start => icons::PLAY, Step::Task => icons::USER, Step::Condition => icons::GIT_BRANCH, Step::Switch => icons::LIST_TREE, Step::Split => icons::SPLIT, Step::Join => icons::MERGE, Step::Action => icons::COG, Step::Nested => icons::WORKFLOW, Step::End => icons::CIRCLE_STOP }
}
pub fn word(s: Step) -> &'static str {
    match s { Step::Start => t!("Начало"), Step::Task => t!("Задача"), Step::Condition => t!("Условие"), Step::Switch => t!("Выбор варианта"), Step::Split => t!("Параллельные пути"), Step::Join => t!("Слияние"), Step::Action => t!("Автоматическое действие"), Step::Nested => t!("Вложенный процесс"), Step::End => t!("Завершение") }
}
/// What stands at a line that leaves a condition or a choice.
pub fn answer(p: &Point, port: i32) -> Option<String> {
    let k = p.ports.iter().position(|x| x.1 == port)?;
    Some(match p.step { Step::Condition => (if k == 0 { t!("Да") } else { t!("Нет") }).into(), _ => p.ports[k].0.clone() })
}
/// The id of a block on a canvas, to give it the keyboard.
pub fn block_id(canvas: Id, p: &Point) -> Id { canvas.with(("block", p.id)) }
fn bar(p: &Point) -> bool { p.bar() }
fn rect(p: &Point) -> Rect { boxed(p.at) }
fn boxed(at: [i32; 4]) -> Rect { let [a, b, c, d] = at.map(|v| v as f32); Rect::from_min_max(pos2(a, b), pos2(c.max(a + 10.0), d.max(b + 10.0))) }
/// All that is drawn, with a margin.
fn whole(r: &Route) -> Rect {
    let mut all = Rect::NOTHING;
    for p in &r.points { all = all.union(rect(p)) }
    for l in 0..r.lines.len() { for q in r.way(l) { all.extend_with(pos2(q[0] as f32, q[1] as f32)) } }
    if all.is_positive() { all.expand(24.0) } else { Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)) }
}
/// How far a point is from a broken line.
fn far(p: Pos2, way: &[Pos2]) -> f32 {
    way.windows(2).map(|w| { let (d, a) = (w[1] - w[0], p - w[0]); (a - d * (a.dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0)).length() }).fold(f32::INFINITY, f32::min)
}

impl Canvas {
    /// How big the map is seen now.
    pub fn scale(&self) -> f32 { self.now }
    pub fn nearer(&mut self, k: f32) { self.zoom = Some((self.now * k).clamp(0.25, 2.5)) }
    pub fn fit(&mut self) { (self.zoom, self.off) = (None, Vec2::ZERO) }
    /// The canvas takes all the place that is left.
    pub fn show(&mut self, ui: &mut Ui, l: &Look, id: Id, r: &Route, m: &Marks) -> Vec<Did> {
        let mut did = vec![];
        let (win, _) = ui.allocate_exact_size(ui.available_size().max(vec2(80.0, 80.0)), Sense::hover());
        let paper = ui.interact(win, id, Sense::click_and_drag());
        let all = if matches!(self.hand, Some(Hand::Block(_))) { *self.held.get_or_insert_with(|| whole(r)) } else { self.held = None; whole(r) };
        // ---- the wheel moves the paper, with Ctrl it brings it nearer to the pointer
        if ui.rect_contains_pointer(win) {
            let (z, by) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
            if z != 1.0 {
                let was = self.now.max(0.01);
                self.zoom = Some((was * z).clamp(0.25, 2.5));
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()) { let c = p - win.center() - self.off; self.off -= c * (self.zoom.unwrap_or(was) / was - 1.0); }
            } else { self.off += by }
        }
        let fit = (win.width() / all.width()).min(win.height() / all.height()).min(1.0);
        let z = self.zoom.unwrap_or(fit);
        if self.zoom.is_none() { self.off = Vec2::ZERO }
        self.now = z;
        // some of the map is always seen
        let room = (all.size() * z + win.size()) / 2.0 - vec2(60.0, 60.0);
        self.off = self.off.clamp(-room.max(Vec2::ZERO), room.max(Vec2::ZERO));
        let origin = win.center() + self.off - all.center().to_vec2() * z;
        let to = |p: Pos2| origin + p.to_vec2() * z;
        let p = ui.painter().with_clip_rect(win.intersect(ui.clip_rect()));
        p.rect_filled(win, 0.0, l.bg);
        if z > 0.4 {
            let step = 20.0 * z;
            let (mut y, x0) = (win.top() + (origin.y - win.top()).rem_euclid(step), win.left() + (origin.x - win.left()).rem_euclid(step));
            while y < win.bottom() { let mut x = x0; while x < win.right() { p.circle_filled(pos2(x, y), 1.0, l.line); x += step } y += step }
        }
        // ---- lines
        let done = |k: usize| m.stand.is_some_and(|s| s.lines.contains(&k));
        let mut near: Option<(f32, usize)> = None;
        let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| win.contains(*q) && ui.rect_contains_pointer(win));
        for pass in [false, true] {
            for (k, x) in r.lines.iter().enumerate().filter(|x| done(x.0) == pass) {
                let way: Vec<Pos2> = r.way(k).into_iter().map(|q| to(pos2(q[0] as f32, q[1] as f32))).collect();
                let [.., b, e] = way[..] else { continue };
                if let Some(q) = ptr { let d = far(q, &way); if d < 6.0 && near.is_none_or(|n| d < n.0) { near = Some((d, k)) } }
                let (ink, wide) = if m.line == Some(k) { (l.acc, 2.5) } else if pass { (l.acc, 2.0) } else { (l.ctl, 1.5) };
                let d = (e - b).normalized();
                let size = (9.0 * z).clamp(5.0, 12.0);
                let mut line = way.clone();
                if let Some(q) = line.last_mut() { *q = e - d * size * 0.7 }
                p.add(Shape::line(line, Stroke::new(wide, ink)));
                p.add(Shape::convex_polygon(vec![e, e - d * size + d.rot90() * size * 0.5, e - d * size - d.rot90() * size * 0.5], ink, Stroke::NONE));
                let said = Some(x.title.clone()).filter(|t| !t.is_empty()).or_else(|| answer(&r.points[x.from], x.port));
                if let Some(t) = said.filter(|_| z > 0.35) {
                    let g = p.layout_no_wrap(t, sans(12.0 * z.max(0.75)), l.text);
                    // beside the beginning of the line, where it leaves the block
                    let (a, b) = (way[0], way[1]);
                    let side = (b - a).normalized();
                    let c = a + side * ((b - a).length() / 2.0).min(if side.x == 0.0 { 14.0 } else { g.size().x / 2.0 + 14.0 } * z.max(0.75));
                    let box_ = Rect::from_center_size(c, g.size() + vec2(6.0, 2.0));
                    p.rect_filled(box_, 4.0, l.bg);
                    p.galley(box_.min + vec2(3.0, 1.0), g, l.text);
                }
            }
        }
        // ---- blocks
        let mut over = None;
        for (k, x) in r.points.iter().enumerate() {
            let at = Rect::from_min_max(to(rect(x).min), to(rect(x).max));
            let e = ui.interact(at.intersect(win), block_id(id, x), if m.edit { Sense::click_and_drag() } else { Sense::click() });
            let name = format!("{}: {}", word(x.step), x.shown());
            e.widget_info(move || egui::WidgetInfo::labeled(Role::Button, true, &name));
            if e.gained_focus() || e.clicked() || e.drag_started() { did.push(Did::Point(k)); e.request_focus(); }
            // arrows move the block, not the keyboard
            if e.has_focus() && m.edit { ui.memory_mut(|m| m.set_focus_lock_filter(e.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })) }
            if e.has_focus() && m.edit && ui.input(|i| i.key_pressed(Key::Delete)) { did.push(Did::Delete) }
            if e.drag_started() { self.hand = Some(Hand::Block(k)) }
            if e.hovered() { over = Some(k) }
            self.block(ui, l, x, k, at, m, e.hovered(), z);
        }
        // ---- ports of the chosen block: a line is pulled out of them
        if let Some((k, x)) = m.on.filter(|_| m.edit).and_then(|k| Some((k, r.points.get(k)?))).filter(|x| x.1.step != Step::End) {
            let sides: &[i32] = match x.step { Step::Condition => &[], Step::Switch => &[], _ => &[4] };
            let ports: Vec<i32> = if sides.is_empty() { x.ports.iter().map(|p| p.1).collect() } else { sides.to_vec() };
            for port in ports {
                let own = boxed(x.part(port));
                let c = port_at(Rect::from_min_max(to(own.min), to(own.max)), port);
                let e = ui.interact(Rect::from_center_size(c, vec2(24.0, 24.0)), id.with(("port", port)), Sense::drag()).on_hover_cursor(CursorIcon::Crosshair).on_hover_text(t!("Потяните линию к другому блоку"));
                let big = e.hovered() || e.dragged();
                p.circle(c, if big { 7.0 } else { 5.0 }, l.acc, Stroke::new(2.0, l.bg));
                if e.drag_started() { self.hand = Some(Hand::Port(k, port, c)) }
            }
        }
        // ---- the hand
        let (down, mv) = ui.input(|i| (i.pointer.primary_down(), i.pointer.delta()));
        if paper.drag_started() { self.hand = Some(Hand::Paper) }
        let tip = ui.input(|i| i.pointer.latest_pos());
        match &self.hand {
            Some(Hand::Block(k)) => if down { if mv != Vec2::ZERO { did.push(Did::Pull(*k, [mv.x / z, mv.y / z])) } } else { did.push(Did::Drop(*k)) },
            Some(Hand::Paper) => if down && mv != Vec2::ZERO { if self.zoom.is_none() { self.zoom = Some(z) } self.off += mv; ui.ctx().request_repaint() },
            Some(Hand::Port(k, port, from)) => if let Some(q) = tip {
                let onto = r.points.iter().position(|x| Rect::from_min_max(to(rect(x).min), to(rect(x).max)).expand(4.0).contains(q)).filter(|n| n != k && r.points[*n].step != Step::Start);
                p.line_segment([*from, q], Stroke::new(2.0, l.acc));
                if let Some(n) = onto { p.rect_stroke(Rect::from_min_max(to(rect(&r.points[n]).min), to(rect(&r.points[n]).max)).expand(3.0), 8.0, Stroke::new(2.0, l.acc), StrokeKind::Outside); }
                if !down { if let Some(n) = onto { did.push(Did::Join(*k, *port, n)) } }
            },
            None => {}
        }
        if !down { self.hand = None }
        if let Some((_, k)) = near.filter(|_| over.is_none() && m.edit) { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); if paper.clicked() { did.push(Did::Line(k)) } }
        else if paper.clicked() { did.push(Did::Free) }
        did
    }
    fn block(&self, ui: &Ui, l: &Look, x: &Point, k: usize, at: Rect, m: &Marks, hot: bool, z: f32) {
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let (passed, now, wait) = match m.stand { Some(s) => { let o = s.open.contains(&k); let w = s.waits.contains(&k); (!o && !w && s.passed.iter().any(|p| p.0 == k), o, false) } None => (false, false, false) };
        let wait = wait || (m.stand.is_some() && !passed && !now);
        let bad = m.bad.contains(&k);
        let fade = |c: Color32| if wait { c.gamma_multiply(0.65) } else { c };
        let edge = if now { Stroke::new(2.5, l.warn) } else if bad { Stroke::new(1.5, l.err) } else if m.on == Some(k) { Stroke::new(2.5, l.acc) } else if passed || hot { Stroke::new(1.25, l.acc) } else { Stroke::new(1.25, fade(l.ctl)) };
        let fill = if passed || bar(x) { l.sel } else { l.bg };
        let round = match x.step { Step::Start | Step::End => at.height().min(at.width()) / 2.0, Step::Split | Step::Join => 4.0 * z, _ => 8.0 * z };
        if x.step == Step::Condition || x.step == Step::Switch {
            let (c, s) = (at.center().y, (at.width() * 0.12).min(24.0 * z));
            p.add(Shape::convex_polygon(vec![pos2(at.left() + s, at.top()), pos2(at.right() - s, at.top()), pos2(at.right(), c), pos2(at.right() - s, at.bottom()), pos2(at.left() + s, at.bottom()), pos2(at.left(), c)], fill, edge));
        } else { p.rect(at, round, fill, edge, StrokeKind::Middle); }
        // the colour of a block that waits stays, so the chosen one has a frame around
        if now && m.on == Some(k) { p.rect_stroke(at.expand(4.0), round + 4.0, Stroke::new(2.0, l.acc), StrokeKind::Middle); }
        if bar(x) && at.height() < 30.0 * z { return }
        let pic = if passed && x.step != Step::Condition && x.step != Step::Switch { icons::CIRCLE_CHECK } else if now { icons::CLOCK } else { sign(x.step) };
        let ink = if now { l.warn } else if bad { l.err } else { fade(l.acc) };
        let size = 18.0 * z;
        let sign_at = |c: Pos2| { p.text(c + vec2(0.0, size * 0.07), Align2::CENTER_CENTER, pic, signs(size), ink); };
        if at.width() < 80.0 * z { return sign_at(at.center()) }
        let edge_in = if matches!(x.step, Step::Condition | Step::Switch) { (at.width() * 0.12).min(24.0 * z) } else { 10.0 * z };
        sign_at(pos2(at.left() + edge_in + size / 2.0, at.center().y));
        if z < 0.35 { return }
        let left = at.left() + edge_in + size + 6.0 * z;
        let wide = (at.right() - left - edge_in * 0.6).max(10.0);
        let sub = (m.sub)(k);
        let lay = |t: &str, font: egui::FontId, c: Color32, rows: usize| { let mut j = egui::text::LayoutJob::simple(t.into(), font, c, wide); j.wrap.max_rows = rows; p.layout_job(j) };
        let title = if x.title.is_empty() { split_words(&x.name) } else { x.title.clone() };
        let high = at.height() / z;
        let a = lay(&title, bold((if at.width() < 160.0 * z { 12.0 } else { 14.0 }) * z), fade(l.text), if high < 50.0 { 1 } else if sub.is_empty() { 3 } else { 2 });
        let b = (!sub.is_empty() && a.size().y / z + 16.0 < high).then(|| lay(&sub, sans(12.0 * z), fade(l.muted), 1));
        let tall = a.size().y + b.as_ref().map_or(0.0, |b| b.size().y);
        let top = pos2(left, at.center().y - tall / 2.0);
        let under = a.size().y;
        p.galley(top, a, l.text);
        if let Some(b) = b { p.galley(top + vec2(0.0, under), b, l.muted); }
    }
}
/// `НужнаПроверка` is shown as «Нужна проверка».
fn split_words(n: &str) -> String { registr::change::title_of(n) }
fn port_at(r: Rect, port: i32) -> Pos2 { match port { 1 => r.left_center(), 2 => r.center_top(), 3 => r.right_center(), _ => r.center_bottom() } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_press_is_near_a_line_or_not() {
        let way = [pos2(0.0, 0.0), pos2(0.0, 100.0), pos2(50.0, 100.0)];
        assert_eq!((far(pos2(4.0, 50.0), &way), far(pos2(60.0, 100.0), &way)), (4.0, 10.0));
    }
}
