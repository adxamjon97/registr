//! Filters above the list of a form of the configuration and its totals: the same as over the lists the window makes itself.
use super::*;
use crate::list::bar::{Go, TOTAL, period, quiet, segment};
use registr::feed::{Bar, Bars, Counter, Tally};
use registr::report::{Span, Unit};

/// What the window keeps for one list.
#[derive(Default)]
pub(super) struct Over { may: Bars, known: bool, dates: [String; 2], tally: Option<Tally>, /** What it was counted for. */ of: Option<(u64, Vec<String>)>, counter: Option<Counter>, sums: Vec<Option<(String, registr::meta::Ty)>>, wrong: bool }

impl Managed {
    fn columns_seen(&self, i: &Interp, cols: &[usize]) -> Vec<(String, String)> { cols.iter().map(|c| (self.items[*c].path.rsplit('.').next().unwrap_or("").to_lowercase(), i.title_of(&self.f, *c))).collect() }
    /// Draws the filters; the rows are read again by the list itself.
    pub(super) fn filters(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, cols: &[usize]) {
        if ui.available_width() < 420.0 { return }
        if !self.over.contains_key(&k) {
            let seen = self.columns_seen(i, cols);
            let names: Vec<String> = seen.iter().map(|x| x.0.clone()).collect();
            let Some(may) = i.list_bars(&self.f, k, &names) else { return };
            i.recall_list_bar(&self.f, k, &may);
            self.over.insert(k, Over { sums: i.list_sums(&self.f, k, &seen), dates: crate::roll::dates_of(i.list_bar(&self.f, k).span), may, known: true, ..Default::default() });
        }
        let Some(o) = self.over.get_mut(&k).filter(|o| o.known) else { return };
        if !o.may.dated && !o.may.posts && o.may.flags.is_empty() { return }
        let was = i.list_bar(&self.f, k);
        let (mut b, mut new) = (was.clone(), false);
        let id = |n: &str, m: usize| Id::unique(("form filter", &form(&self.f).id, k, n, m));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
            ui.horizontal_wrapped(|ui| {
                if o.may.dated { match period(ui, l, id("period", 0), b.span, &mut o.dates) {
                    Some(Go::To(s)) => { b.span = s; new = true }
                    Some(Go::By(n)) => { b.span = Some(b.span.map_or_else(|| Span::of(Unit::Month, registr::value::now()), |s| s.step(n))); new = true }
                    None => {}
                } }
                if o.may.posts {
                    let on = match b.posted { None => 0, Some(true) => 1, Some(false) => 2 };
                    if let Some(n) = segment(ui, l, id("posted", 0), "", &[("", t!("Все")), (icons::CIRCLE_CHECK, t!("Проведён")), (icons::CIRCLE_DASHED, t!("Не проведён"))], on, on > 0) { b.posted = [None, Some(true), Some(false)][n]; new = true }
                }
                for (m, f) in o.may.flags.iter().take(4).enumerate() {
                    let on = b.only.iter().find(|x| x.0 == *f).map_or(0, |x| if x.1 { 1 } else { 2 });
                    let title = cols.iter().find(|c| self.items[**c].path.rsplit('.').next().is_some_and(|p| p.to_lowercase() == f.to_lowercase())).map(|c| i.title_of(&self.f, *c)).filter(|t| !t.is_empty()).unwrap_or_else(|| ui::label(f));
                    if let Some(n) = segment(ui, l, id("flag", m), &title, &[("", t!("Все")), ("", t!("Да")), ("", t!("Нет"))], on, on > 0) { b.only.retain(|x| x.0 != *f); if n > 0 { b.only.push((f.clone(), n == 1)) } new = true }
                }
                if was.on() && quiet(ui, l, t!("Сбросить")) { b = Bar::default(); new = true }
            });
        });
        ui.add_space(8.0);
        if new { o.dates = crate::roll::dates_of(b.span); if let Err(x) = i.set_list_bar(&self.f, k, b) { self.error = Some((t!("Ошибка").into(), vec![x])) } }
    }
    /// How high the line of totals is; nothing when all the rows are seen.
    pub(super) fn total_high(&self, i: &Interp, k: usize) -> f32 { if self.over.get(&k).is_some_and(|o| o.known && !o.wrong) && (i.list_bar(&self.f, k).on() || !self.sought.0.is_empty()) { TOTAL } else { 0.0 } }
    pub(super) fn total(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, count: usize, edge: &[f32], full: f32) {
        let turn = i.list_turn(&self.f, k);
        let Some(o) = self.over.get_mut(&k) else { return };
        let cols: Vec<String> = o.sums.iter().flatten().map(|s| s.0.clone()).collect();
        if let Some(r) = o.counter.as_mut().and_then(Counter::take) { match r { Ok(t) => o.tally = Some(t), Err(_) => o.wrong = true } }
        if o.of.as_ref().is_none_or(|x| x.0 != turn || x.1 != cols) {
            o.of = Some((turn, cols.clone()));
            let base = ui.data(|d| d.get_temp::<String>(Id::unique("base path"))).unwrap_or_default();
            match if base.is_empty() || base == ":memory:" { None } else { i.list_job(&self.f, k, &cols) } {
                Some(job) => { let ctx = ui.ctx().clone(); o.counter.get_or_insert_with(|| Counter::start(&base, move || ctx.request_repaint())).order(job) }
                // a query that cannot be asked so has no totals, and the list is as it was
                None => match i.list_tally(&self.f, k, &cols) { Ok(t) => o.tally = Some(t), Err(_) => o.wrong = true },
            }
        }
        let waits = o.counter.as_ref().is_some_and(Counter::busy);
        let (r, e) = ui.allocate_exact_size(vec2(full, TOTAL), Sense::hover());
        ui.painter().rect_filled(r, 0.0, l.side);
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, l.ctl));
        icon(ui, pos2(r.left() + 17.0, r.center().y), icons::SIGMA, 17.0, l.acc);
        let c = if waits { l.muted } else { l.text };
        let mut free = r.right();
        let sums = o.tally.as_ref().map(|t| t.sums.clone()).unwrap_or_default();
        for (n, (at, s)) in o.sums.iter().enumerate().filter_map(|(at, s)| s.as_ref().map(|s| (at, s))).enumerate().collect::<Vec<_>>().into_iter().rev() {
            let (Some(v), true) = (sums.get(n), at + 1 < edge.len()) else { continue };
            let g = ui.painter().layout_no_wrap(i.list_sum_text(&s.1, v.1), bold(TEXT), c);
            let x = r.left() + edge[at + 1] - 10.0 - g.size().x;
            if x < r.left() + 150.0 { continue }
            free = x;
            ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, c);
        }
        let n = crate::list::many(count);
        let t = t!("Итого: {n}", n);
        text(ui, pos2(r.left() + 34.0, r.center().y), &t, bold(TEXT), l.text, free - r.left() - 46.0);
        e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &t));
        let marked = o.tally.as_ref().map_or(0, |t| t.marked);
        if marked > 0 && !waits { e.on_hover_text(t!("Помеченные на удаление не входят в итоги: {n}", n = crate::list::many(marked))); }
    }
}
