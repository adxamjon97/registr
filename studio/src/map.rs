//! The map in a window: moved with the pointer, brought nearer with the wheel, areas in five steps of one colour with their numbers, one or several of them chosen.
use crate::icons;
use crate::look::{Look, SMALL, bold, icon_button, sans};
use eframe::egui::{self, Align2, Color32, Id, Key, Rect, Sense, Shape, Stroke, Ui, Vec2, epaint::Mesh, epaint::Vertex, pos2, vec2};
use registr::map::{self, BY, BY_DISTRICTS, DISTRICT, Seen, View, step, steps, world};
use registr::map_field::{Shown, detail};
use registr::t;

/// What a person sees of one map: the place, nothing until the first frame; the area under the pointer.
#[derive(Default)]
pub struct Map { pub view: Option<View>, hover: Option<u32>, /** He moves by keys: the area in the middle is the one Enter takes. */ keys: bool, /** The area the module has asked for. */ area: Option<u32>, moved: Option<f64> }
pub enum Did { /** An area; whether the others stay. */ Press(u32, bool), /** The place to remember; `None`: the usual one. */ Moved(Option<(f64, f64, f64)>) }

fn mix(a: Color32, b: Color32, part: f32) -> Color32 { let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * part).round() as u8; Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b())) }
/// The five steps of the mockup.
const STEPS: [f32; 5] = [0.12, 0.28, 0.48, 0.72, 1.0];
fn number(v: f64) -> String { registr::Decimal::from_f64_retain(v).map_or(String::new(), registr::chart::exact) }
fn short(v: f64) -> String { if v.abs() < 1e5 { number(v) } else { registr::chart::short(v) } }

impl Map {
    /// `seen`: the place that was remembered.
    pub fn show(&mut self, ui: &mut Ui, l: &Look, id: Id, name: &str, size: Vec2, s: &Shown, seen: Option<(f64, f64, f64)>) -> Vec<Did> {
        let (w, lang) = (world(), registr::tr::code());
        let mut did = vec![];
        let (all, resp) = ui.allocate_exact_size(size, Sense::hover());
        let r = Rect::from_min_size(all.min, vec2(all.width(), all.height() - 26.0));
        drop(resp);
        let e = ui.interact(r, id, Sense::click_and_drag());
        let home = s.home(r.width(), r.height());
        if self.area != s.area && self.view.is_some() { self.view = None; }
        let first = self.area == s.area;
        self.area = s.area;
        let mut v = match self.view { Some(v) => View { w: r.width(), h: r.height(), ..v }.kept(), None => match seen.filter(|_| first || seen.is_some()) { Some((x, y, z)) => View { x, y, scale: z * r.width() as f64, w: r.width(), h: r.height() }.kept(), None => home } };
        // a window of another width shows the same land
        if let Some(o) = self.view { if o.w != v.w { v = View { scale: o.scale * (v.w / o.w) as f64, ..v }.kept() } }
        let was = v;
        let mut reset = false;
        // ---- the buttons stand over the map
        let at = |n: f32| Rect::from_min_size(pos2(r.right() - 40.0, r.top() + 8.0 + n * 36.0), vec2(32.0, 32.0));
        let middle = (r.width() / 2.0, r.height() / 2.0);
        // ---- moves
        if e.dragged() { let d = e.drag_delta(); v = v.pan(d.x, d.y); self.keys = false; }
        let here = ui.input(|i| i.pointer.hover_pos()).filter(|p| r.contains(*p) && e.contains_pointer() && !(0..3).any(|n| at(n as f32).contains(*p)));
        if let Some(p) = here {
            let (wheel, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            if wheel != 0.0 || pinch != 1.0 {
                v = v.zoomed((wheel as f64 / 240.0).exp2() * if wheel == 0.0 { pinch as f64 } else { 1.0 }, p.x - r.left(), p.y - r.top());
                // the form under the pointer stays where it is
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
            if ui.input(|i| i.pointer.delta() != Vec2::ZERO) { self.keys = false }
        }
        if e.clicked() || e.drag_started() { e.request_focus() }
        if e.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
            let (dx, dy, near, take, back, many) = ui.input(|i| { let k = |k| i.key_pressed(k) as i32 as f32; (k(Key::ArrowLeft) - k(Key::ArrowRight), k(Key::ArrowUp) - k(Key::ArrowDown), k(Key::Plus) + k(Key::Equals) - k(Key::Minus), i.key_pressed(Key::Enter) || i.key_pressed(Key::Space), i.key_pressed(Key::Home) || i.key_pressed(Key::Num0), i.modifiers.command) });
            if dx != 0.0 || dy != 0.0 { v = v.pan(dx * 48.0, dy * 48.0); self.keys = true }
            if near != 0.0 { v = v.zoomed(1.5f64.powf(near as f64), middle.0, middle.1); self.keys = true }
            if back { reset = true }
            if take { if self.keys { if let Some(k) = self.hover { did.push(Did::Press(k, many)) } } self.keys = true }
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        // ---- what is seen
        let (list, frames) = w.seen(&v, &s.show());
        self.hover = if self.keys { w.hit(&list, &v, middle.0, middle.1) } else { here.filter(|_| !e.dragged()).and_then(|p| w.hit(&list, &v, p.x - r.left(), p.y - r.top())) };
        if let Some(k) = self.hover.filter(|_| e.clicked() && !self.keys) { did.push(Did::Press(k, ui.input(|i| i.modifiers.command))) }
        self.paint(&child, l, r, &v, s, &list, &frames, lang);
        if self.keys && e.has_focus() { let c = r.center(); for d in [vec2(7.0, 0.0), vec2(0.0, 7.0)] { child.painter().line_segment([c - d, c + d], Stroke::new(1.5, l.text)); } }
        if e.has_focus() { child.painter().rect_stroke(r, 6.0, Stroke::new(1.5, l.acc), egui::StrokeKind::Inside); }
        for (n, (sign, tip)) in [(icons::PLUS, t!("Приблизить")), (icons::MINUS, t!("Отдалить")), (icons::GLOBE, if s.area.is_some() { t!("Показать выбранное целиком") } else { t!("Весь мир") })].into_iter().enumerate() {
            let q = at(n as f32);
            child.painter().rect_filled(q, 6.0, l.bg);
            let mut b = child.new_child(egui::UiBuilder::new().max_rect(q));
            if icon_button(&mut b, l, sign, tip, false).clicked() { match n { 0 => v = v.zoomed(1.6, middle.0, middle.1), 1 => v = v.zoomed(1.0 / 1.6, middle.0, middle.1), _ => reset = true } }
            child.painter().rect_stroke(q, 6.0, Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
        }
        self.legend(ui, l, Rect::from_min_max(pos2(all.left(), r.bottom()), all.max), s, &list);
        // ---- words of the area for the pointer and for a reader of the screen
        let told = self.hover.map(|k| { let t = w.name(k, lang); match s.value(k) { Some(x) => format!("{t}: {}", number(x)), None => t.to_string() } });
        let chosen: Vec<&str> = s.chosen.iter().map(|k| w.name(*k, lang)).collect();
        let (label, on) = (format!("{name}. {}", told.clone().unwrap_or_default()), !chosen.is_empty());
        e.widget_info(|| egui::WidgetInfo::selected(egui::Role::Image, true, on, format!("{label} {}", chosen.join(", ")).trim()));
        if let Some(t) = told {
            if self.keys { let g = child.painter().layout_no_wrap(t, sans(SMALL), l.text); let p = r.center() + vec2(12.0, 12.0); child.painter().rect(Rect::from_min_size(p, g.size() + vec2(12.0, 8.0)), 6.0, l.side, Stroke::new(1.0, l.ctl), egui::StrokeKind::Inside); child.painter().galley(p + vec2(6.0, 4.0), g, l.text); }
            else { e.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text_at_pointer(t); }
        }
        if e.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing) }
        if reset { v = home; self.moved = None; did.push(Did::Moved(None)) }
        else if (v.x, v.y, v.scale) != (was.x, was.y, was.scale) { self.moved = Some(ui.input(|i| i.time)); ui.ctx().request_repaint(); }
        // it is written when the hand has stopped
        if let Some(at) = self.moved { let past = ui.input(|i| i.time) - at; if past > 0.8 && !e.dragged() { self.moved = None; did.push(Did::Moved(Some((v.x, v.y, v.scale / v.w as f64)))) } else { ui.ctx().request_repaint_after(std::time::Duration::from_millis(850)) } }
        self.view = Some(v);
        did
    }
    /// The place to remember now, with a choice.
    pub fn place(&self, s: &Shown) -> Option<(f64, f64, f64)> { self.view.filter(|v| { let h = s.home(v.w, v.h); (h.x, h.y, h.scale) != (v.x, v.y, v.scale) }).map(|v| (v.x, v.y, v.scale / v.w as f64)) }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, ui: &Ui, l: &Look, r: Rect, v: &View, s: &Shown, list: &[Seen], frames: &[Seen], lang: &str) {
        let (w, p) = (world(), ui.painter().with_clip_rect(r.intersect(ui.clip_rect())));
        p.rect_filled(r, 6.0, l.side);
        let own = compared(s, list);
        let bounds = steps(&own);
        let plain = if l.dark { mix(l.bg, l.text, 0.09) } else { mix(l.bg, l.text, 0.05) };
        // a part without a number of its own has the colour of what it belongs to
        let of = |k: u32| s.value(k).or_else(|| std::iter::successors(w.area(k).parent, |k| w.area(*k).parent).find_map(|k| s.values.get(&k).copied()));
        let tint = |x: &Seen| if x.muted { mix(l.bg, l.text, 0.03) } else { match of(x.id) { Some(n) => mix(l.bg, l.main, STEPS[(step(&bounds, n) + 4 - bounds.len()).min(4)]), None => plain } };
        let (ox, oy) = ((r.left() as f64 + r.width() as f64 / 2.0 - v.x * v.scale) as f32, (r.top() as f64 + r.height() as f64 / 2.0 - v.y * v.scale) as f32);
        // subtracted before it is made great, else the last digits are lost near the ground
        let near = v.scale > 1e5;
        let to = |q: [f32; 2], shift: f64| if near { let c = v.point(q[0] as f64 + shift, q[1] as f64); pos2(c.0 + r.left(), c.1 + r.top()) } else { pos2((q[0] + shift as f32) * v.scale as f32 + ox, q[1] * v.scale as f32 + oy) };
        let zoom = v.detail();
        let meets = |b: &[f32; 4], shift: f64| v.meets([b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64], shift);
        let border = |x: &Seen, line: Stroke, out: &mut Vec<Shape>| for part in w.drawn(x.id, zoom).iter().filter(|b| meets(&b.bounds, x.shift)) { for ring in &part.rings { out.push(Shape::closed_line(ring.iter().map(|q| to(*q, x.shift)).collect(), line)) } };
        let (mut mesh, mut lines) = (Mesh::default(), vec![]);
        for x in list {
            let color = tint(x);
            for part in w.drawn(x.id, zoom).iter().filter(|b| meets(&b.bounds, x.shift)) {
                let from = mesh.vertices.len() as u32;
                if let Some(ring) = part.rings.first() { mesh.vertices.extend(ring.iter().map(|q| Vertex { pos: to(*q, x.shift), uv: egui::epaint::WHITE_UV, color })); }
                mesh.indices.extend(part.fill.iter().flatten().map(|k| k + from));
            }
            border(x, Stroke::new(if x.muted { 0.8 } else { 1.0 }, if x.muted || of(x.id).is_none() { l.line } else { l.bg }), &mut lines);
        }
        p.add(Shape::mesh(mesh));
        p.extend(lines);
        let mut over = vec![];
        for x in frames { border(x, Stroke::new(1.2, if x.muted { l.line } else { l.ctl }), &mut over) }
        for x in list.iter().filter(|x| self.hover == Some(x.id)) { border(x, Stroke::new(2.0, l.text), &mut over) }
        for x in list.iter().chain(frames).filter(|x| s.chosen.contains(&x.id)) { border(x, Stroke::new(2.5, if l.dark { l.warn } else { l.text }), &mut over) }
        p.extend(over);
        // ---- detailed maps of areas that are near
        if v.zoom() > 6.0 {
            for (k, _) in w.areas.iter().enumerate().filter(|(_, a)| a.kind != map::COUNTRY && v.meets(a.main, 0.0)) {
                let Some(d) = detail(k as u32) else { continue };
                for (_, line) in d.lines.iter().filter(|x| meets(&x.0, 0.0) && ((x.0[2] - x.0[0]).max(x.0[3] - x.0[1]) as f64 * v.scale) > 2.0) {
                    let mut pts: Vec<egui::Pos2> = vec![];
                    for (n, q) in line.iter().enumerate() { let c = to(*q, 0.0); if n == 0 || n + 1 == line.len() || pts.last().is_some_and(|b: &egui::Pos2| (*b - c).length_sq() > 1.0) { pts.push(c) } }
                    p.add(Shape::line(pts, Stroke::new(1.0, l.ctl)));
                }
                let mut busy: Vec<Rect> = vec![];
                for (q, t) in d.names.iter().filter(|x| r.contains(to(x.0, 0.0))).take(400) { text(&p, l, to(*q, 0.0), t, sans(SMALL), l.text, &mut busy); }
            }
        }
        // ---- numbers and names; greater areas first, none over another
        let mut busy: Vec<Rect> = (0..3).map(|n| Rect::from_min_size(pos2(r.right() - 40.0, r.top() + 8.0 + n as f32 * 36.0), vec2(32.0, 32.0))).collect();
        let mut words: Vec<(f32, egui::Pos2, u32)> = list.iter().filter(|x| !x.muted).map(|x| { let (q, wide) = w.label(x.id); (wide * v.scale as f32, to(q, x.shift), x.id) }).filter(|x| (x.0 > 10.0 || s.labels && x.0 > 3.0 && s.values.contains_key(&x.2)) && r.contains(x.1)).collect();
        words.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (wide, at, k) in words {
            let n = s.value(k).filter(|_| s.labels).map(short);
            let ink = match of(k) { Some(x) if (step(&bounds, x) + 4 - bounds.len()).min(4) >= 3 => Color32::WHITE, _ => l.text };
            // a town among great regions has its number beside it, on its own colour
            if let Some(n) = n.as_ref().filter(|_| wide < 22.0) {
                let g = p.layout_no_wrap(n.clone(), bold(11.0), ink);
                let size = g.size() + vec2(8.0, 2.0);
                let spots = [vec2(0.0, -16.0), vec2(-24.0, -10.0), vec2(24.0, -10.0), vec2(0.0, 16.0)];
                if let Some(q) = spots.iter().map(|d| Rect::from_center_size(at + *d, size)).find(|q| r.contains_rect(*q) && !busy.iter().any(|b| b.intersects(*q))) {
                    p.rect(q, 4.0, tint(&Seen { id: k, shift: 0.0, muted: false }), Stroke::new(1.0, l.bg), egui::StrokeKind::Outside);
                    p.galley(q.min + vec2(4.0, 1.0), g, ink);
                    busy.push(q);
                }
                continue
            }
            let name = p.layout_no_wrap(w.name(k, lang).into(), sans(SMALL), ink);
            let fits = name.size().x < wide * 1.05;
            let up = if fits && n.is_some() { 7.0 } else { 0.0 };
            if let Some(n) = &n { if !text(&p, l, at + vec2(0.0, up), n, bold(13.0), ink, &mut busy) { continue } }
            if fits { text(&p, l, at - vec2(0.0, up), w.name(k, lang), sans(SMALL), ink, &mut busy); }
        }
        // cities by their rank; they are only a help to find one's way
        if s.values.is_empty() || v.zoom() > 7.0 {
            for c in w.cities.iter().take_while(|c| c.rank < v.rank()).take(2000) {
                let at = to(c.at, 0.0);
                if !r.contains(at) { continue }
                let g = p.layout_no_wrap(c.name(lang).into(), sans(11.0), l.muted);
                let q = Rect::from_min_size(at + vec2(5.0, -7.0), g.size());
                if busy.iter().any(|b| b.intersects(q)) || !r.contains_rect(q) { continue }
                p.circle_filled(at, 2.0, l.muted);
                p.galley(q.min, g, l.muted);
                busy.push(q);
            }
        }
        let by = if list.iter().any(|x| w.area(x.id).kind == DISTRICT) { BY_DISTRICTS } else { BY };
        let g = p.layout_no_wrap(by.into(), sans(10.0), l.muted);
        let q = Rect::from_min_size(r.right_bottom() - g.size() - vec2(8.0, 5.0), g.size());
        p.rect_filled(q.expand2(vec2(4.0, 2.0)), 3.0, l.side.gamma_multiply(0.85));
        p.galley(q.min, g, l.muted);
    }
    /// From the least number to the greatest one in five colours; what is chosen.
    fn legend(&self, ui: &Ui, l: &Look, q: Rect, s: &Shown, list: &[Seen]) {
        let (p, w, y) = (ui.painter(), world(), q.center().y + 2.0);
        let own = compared(s, list);
        let mut x = q.left();
        if let Some((lo, hi)) = own.iter().fold(None, |a: Option<(f64, f64)>, v| Some(a.map_or((*v, *v), |a| (a.0.min(*v), a.1.max(*v))))) {
            let n = steps(&own).len() + 1;
            x = p.text(pos2(x, y), Align2::LEFT_CENTER, number(lo), sans(SMALL), l.muted).right() + 8.0;
            for k in 5 - n..5 { p.rect_filled(Rect::from_min_size(pos2(x, y - 5.0), vec2(26.0, 10.0)), 2.0, mix(l.bg, l.main, STEPS[k])); x += 28.0; }
            if n > 1 { x = p.text(pos2(x + 6.0, y), Align2::LEFT_CENTER, number(hi), sans(SMALL), l.muted).right() }
            x += 18.0;
        }
        if s.chosen.is_empty() { return }
        let names = s.chosen.iter().map(|k| w.name(*k, registr::tr::code())).collect::<Vec<_>>().join(", ");
        let sum = s.chosen.iter().filter_map(|k| s.value(*k)).reduce(|a, b| a + b).map(|v| format!(" ({})", number(v))).unwrap_or_default();
        let mut job = egui::text::LayoutJob::simple_singleline(t!("Выбрано: {names}", names) + &sum, sans(SMALL), l.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width((q.right() - x).max(20.0));
        let g = p.layout_job(job);
        p.galley(pos2(x, y - g.size().y / 2.0), g, l.text);
    }
}
/// The numbers the colours tell apart: all of the kinds that are seen, in the window or beyond its edge, so that a colour stays while the map moves.
fn compared(s: &Shown, list: &[Seen]) -> Vec<f64> {
    let w = world();
    let kinds: Vec<u8> = (map::COUNTRY..=DISTRICT).filter(|k| list.iter().any(|x| !x.muted && w.area(x.id).kind == *k && s.values.contains_key(&x.id))).collect();
    if kinds.is_empty() { return list.iter().filter(|x| !x.muted).filter_map(|x| s.value(x.id)).collect() }
    s.values.iter().filter(|(k, _)| kinds.contains(&w.area(**k).kind)).map(|x| *x.1).collect()
}
/// Words in the middle of a place, unless others stand there.
fn text(p: &egui::Painter, _: &Look, at: egui::Pos2, t: &str, f: egui::FontId, ink: Color32, busy: &mut Vec<Rect>) -> bool {
    let g = p.layout_no_wrap(t.into(), f, ink);
    let q = Rect::from_center_size(at, g.size());
    if busy.iter().any(|b| b.intersects(q)) { return false }
    busy.push(q);
    p.galley(q.min, g, ink);
    true
}
