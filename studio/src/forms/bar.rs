//! Filters above the list of a form of the configuration and its totals: the same as over the lists the window makes itself.
use super::*;
use crate::list::setup::{Folds, Out, crowd};
use crate::list::bar::{FLAGS, Go, Head, Maker, Number, Offers, REFS, TOTAL, chip, heading, more, period, quiet, segment};
use registr::feed::{Bar, Bars, CALC, Calc, Counter, Tally};
use registr::report::{Span, Unit};

/// Filters of a bar by names in lower case.
fn set(b: &Bar) -> Vec<(String, Value)> { b.only.iter().map(|x| (x.0.to_lowercase(), x.1.clone())).collect() }
/// What the window keeps for one list.
#[derive(Default)]
pub(super) struct Over { hint: crate::list::hint::Hint, may: Bars, known: bool, /** The rows these were asked for. */ turn: u64, offers: Offers, maker: Maker, /** Columns taken from the menu. */ added: Vec<String>, dates: [String; 2], tally: Option<Tally>, /** What it was counted for. */ of: Option<(u64, Vec<String>, Option<Calc>)>, counter: Option<Counter>, sums: Vec<Option<(String, registr::meta::Ty)>>, wrong: bool }

impl Managed {
    fn columns_seen(&self, i: &Interp, cols: &[usize]) -> Vec<(String, String)> { cols.iter().map(|c| (self.items[*c].path.rsplit('.').next().unwrap_or("").to_lowercase(), i.title_of(&self.f, *c))).collect() }
    /// Draws the filters; the rows are read again by the list itself.
    pub(super) fn filters(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, cols: &[usize]) {
        let seen = self.columns_seen(i, cols);
        let turn = i.list_turn(&self.f, k);
        if self.over.get(&k).is_none_or(|o| o.turn != turn) {
            let names: Vec<String> = seen.iter().map(|x| x.0.clone()).collect();
            let Some(may) = i.list_bars(&self.f, k, &names) else { return self.bare_filters(ui, l, i, k, cols) };
            let o = self.over.entry(k).or_default();
            let fresh = !o.known;
            if fresh { i.recall_list_bar(&self.f, k, &may); o.dates = crate::roll::dates_of(i.list_bar(&self.f, k).span); if let Some(p) = i.bar_place(&self.f) { o.hint.look(i, &p, &|n| may.type_of(n), &set(&i.list_bar(&self.f, k))) } }
            (o.may, o.known, o.turn) = (may, true, turn);
            if fresh { self.resort(i, k, cols) }
        }
        let title = |n: &str| seen.iter().find(|x| x.0 == n.to_lowercase()).map(|x| x.1.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| ui::label(n));
        let Some(o) = self.over.get_mut(&k).filter(|o| o.known) else { return };
        o.sums = i.list_sums(&self.f, k, &seen, &o.may);
        if ui.available_width() < 420.0 { return }
        let was = i.list_bar(&self.f, k);
        if !o.may.dated && !o.may.posts && o.may.flags.is_empty() && o.may.refs.is_empty() && !was.on() { return }
        let (mut b, mut new) = (was.clone(), false);
        // a filter that works is always seen
        let here = |n: &str, at: usize, most: usize| at < most || o.added.iter().any(|x| x == n) || was.only.iter().any(|x| x.0 == n);
        let (flags, rest): (Vec<_>, Vec<_>) = o.may.flags.iter().map(|n| (n.clone(), registr::meta::Ty { boolean: true, ..Default::default() })).enumerate().partition(|(at, f)| here(&f.0, *at, FLAGS));
        let (refs, far): (Vec<_>, Vec<_>) = o.may.refs.iter().cloned().enumerate().partition(|(at, f)| here(&f.0, *at, REFS));
        let rest: Vec<_> = rest.into_iter().chain(far).map(|x| x.1).collect();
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
                for (m, (f, _)) in &flags {
                    let on = b.only.iter().find(|x| x.0 == *f).map_or(0, |x| if matches!(x.1, Value::Bool(true)) { 1 } else { 2 });
                    if let Some(n) = segment(ui, l, id("flag", *m), &title(f), &[("", t!("Все")), ("", t!("Да")), ("", t!("Нет"))], on, on > 0) { b.only.retain(|x| x.0 != *f); if n > 0 { b.only.push((f.clone(), Value::Bool(n == 1), if n == 1 { t!("Да") } else { t!("Нет") }.into())) } new = true }
                }
                for (m, (f, ty)) in &refs {
                    let t = title(f);
                    let hit = o.offers.pick(ui, l, i, *m, (signs::of(i, f, &t, ty), &t), &ty.refs, was.only.iter().find(|x| x.0 == *f).map(|x| x.2.as_str()));
                    if let Some(v) = hit { b.only.retain(|x| x.0 != *f); if let Some((v, t)) = v { b.only.push((f.clone(), v, t)) } new = true }
                }
                if !rest.is_empty() { if let Some(n) = more(ui, l, rest.iter().map(|(n, ty)| { let t = title(n); (signs::of(i, n, &t, ty), t) })) { o.added.push(rest[n].0.clone()) } }
                // the form has got a field for it since, but the filter still works
                for x in was.only.iter().filter(|x| !o.may.flags.contains(&x.0) && !o.may.refs.iter().any(|r| r.0 == x.0)) { if chip(ui, l, &title(&x.0), &x.2) { b.only.retain(|y| y.0 != x.0); new = true } }
                for (n, t, v) in i.list_others(&self.f, k) { if chip(ui, l, &t, &v) { b.more[n].on = false; new = true } }
                if was.on() && quiet(ui, l, t!("Сбросить")) { b.reset(); o.added.clear(); new = true }
                let v = numbers(&o.may, &title);
                o.maker.button(ui, l, &v, was.calc.as_ref());
            });
        });
        ui.add_space(8.0);
        if new { for x in b.only.iter().filter(|x| !was.only.iter().any(|y| y.0 == x.0 && y.2 == x.2)) { i.used_form_filter(&self.f, &x.0, &x.1); if let Some(p) = i.bar_place(&self.f) { i.notice_filter(&p, &x.0, &x.1) } } if let Some(p) = i.bar_place(&self.f) { let may = &o.may; o.hint.look(i, &p, &|n| may.type_of(n), &set(&b)) } o.dates = crate::roll::dates_of(b.span); self.put_bar(i, k, b); return }
        use crate::list::hint::Turn;
        let mut b = was;
        match o.hint.draw(ui, l, i, &title, &|h| set(&b).iter().any(|x| x.0 == h.field && x.1.eq(&h.value))) {
            Ok(None) => return,
            Ok(Some(Turn::On(h))) => b.narrow(&h, &o.may),
            Ok(Some(Turn::Off(h))) => b.only.retain(|x| x.0.to_lowercase() != h.field),
            Err(x) => { self.error = Some((t!("Ошибка").into(), vec![x])); return }
        }
        self.put_bar(i, k, b)
    }
    /// The first list of the form goes on paper with its filters and totals; gives what went wrong.
    pub(super) fn print_list(&self, i: &Interp) -> Option<String> {
        let k = (0..self.items.len()).find(|k| self.items[*k].visible && i.is_list(&self.f, *k))?;
        i.command(&self.f, &format!("Form.Item.{}.StandardCommand.OutputList", self.items[k].name)).err().map(|x| x.to_string())
    }
    /// A list that has no strip: only the conditions from its settings stand above it.
    fn bare_filters(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, cols: &[usize]) {
        if i.recall_list(&self.f, k) { self.resort(i, k, cols) }
        let all = i.list_others(&self.f, k);
        if all.is_empty() { return }
        let (mut b, mut new) = (i.list_bar(&self.f, k), false);
        ui.horizontal_wrapped(|ui| {
            for (n, t, v) in all { if chip(ui, l, &t, &v) { b.more[n].on = false; new = true } }
            if quiet(ui, l, t!("Сбросить")) { b.reset(); new = true }
        });
        ui.add_space(8.0);
        if new { self.put_bar(i, k, b) }
    }
    /// The arrow of a heading stands where the settings of the list have the order.
    fn resort(&mut self, i: &Interp, k: usize, cols: &[usize]) {
        let by = i.list_sorted(&self.f, k);
        self.hands.sorted = by.and_then(|(n, down)| Some((k, *cols.iter().find(|c| self.items[**c].path.rsplit('.').next().is_some_and(|x| x.to_lowercase() == n))?, down)));
    }
    /// The groups of a list as they are now.
    pub(super) fn folded(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) -> Folds {
        let mut folds = self.hands.folds.remove(&k).unwrap_or_default();
        match i.list_heads(&self.f, k) {
            Ok(h) => { if h.is_none() && i.list_grouped(&self.f, k) && i.count_rows(&self.f, k).is_ok_and(|n| n > 0) { crowd(ui, l) } folds.set(h) }
            Err(x) => { folds.set(None); self.error = Some((t!("Ошибка").into(), vec![x])) }
        }
        folds
    }
    /// «Настроить список…».
    pub(super) fn settings(&mut self, ctx: &egui::Context, l: &Look, i: &Interp, k: usize, cols: &[usize]) {
        let Some((t, mut d)) = self.hands.setup.take() else { return };
        if t != k { self.hands.setup = Some((t, d)); return }
        match d.draw(ctx, l, i) {
            Out::Stay => self.hands.setup = Some((t, d)),
            Out::Close => {}
            Out::Take(s) => match i.settle_list(&self.f, k, s, &self.over.get(&k).map(|o| o.may.clone()).unwrap_or_default()) {
                Ok(()) => { if let Some(o) = self.over.get_mut(&k) { o.dates = crate::roll::dates_of(i.list_bar(&self.f, k).span) } self.resort(i, k, cols) }
                Err(x) => { d.wrong = Some(x); self.hands.setup = Some((t, d)) }
            },
        }
    }
    fn put_bar(&mut self, i: &Interp, k: usize, b: Bar) { if let Err(x) = i.set_list_bar(&self.f, k, b) { self.error = Some((t!("Ошибка").into(), vec![x])) } }
    /// The name of the column of the person, when the list has one.
    pub(super) fn made_column(&self, i: &Interp, k: usize) -> Option<String> { self.over.get(&k).filter(|o| o.known)?; i.list_bar(&self.f, k).calc.map(|c| c.name) }
    /// The menu of a heading: `at` is its place among `cols`, the column of the person stands after them.
    pub(super) fn heading_menu(&mut self, i: &Interp, l: &Look, k: usize, cols: &[usize], at: usize, e: &egui::Response) {
        let seen = self.columns_seen(i, cols);
        let bar = i.list_bar(&self.f, k);
        let own = at == cols.len();
        let sort = if own { bar.by_calc } else { self.hands.sorted.filter(|s| (s.0, s.1) == (k, cols[at])).map(|s| s.2) };
        let may = self.over.get(&k).filter(|o| o.known).map(|o| o.may.clone()).unwrap_or_default();
        let number = seen.get(at).and_then(|s| may.numbers.iter().find(|n| n.0.to_lowercase() == s.0).map(|n| (n.0.clone(), s.1.clone())));
        let adds = if own { Some(bar.adds(CALC, "")) } else { number.as_ref().map(|n| bar.adds(&n.0, &n.1)) };
        let mut hit = None;
        egui::Popup::context_menu(e).show(|ui| hit = heading(ui, l, sort, adds, own, adds.is_some() && bar.calc.is_none()));
        match hit {
            Some(Head::Sort(down)) => self.sort_by(i, k, cols, at, down),
            Some(Head::Sum(on)) => { let mut b = bar; b.said.insert(if own { CALC.into() } else { number.map(|n| n.0.to_lowercase()).unwrap_or_default() }, on); self.put_bar(i, k, b) }
            Some(Head::Make(p)) => { let title = |n: &str| seen.iter().find(|x| x.0 == n.to_lowercase()).map(|x| x.1.clone()).unwrap_or_default(); let v = numbers(&may, &title); if let Some(o) = self.over.get_mut(&k) { o.maker.open(p, &v, bar.calc.as_ref()) } }
            Some(Head::Drop) => { let mut b = bar; (b.calc, b.by_calc) = (None, None); self.put_bar(i, k, b) }
            None => {}
        }
    }
    pub(super) fn sort_by(&mut self, i: &Interp, k: usize, cols: &[usize], at: usize, down: bool) {
        let mut b = i.list_bar(&self.f, k);
        if at == cols.len() { b.by_calc = Some(down); self.hands.sorted = None; self.put_bar(i, k, b) } else {
            if b.by_calc.take().is_some() { self.put_bar(i, k, b) }
            i.used(Place::Form(&self.f), Part::Item(cols[at]), Event::Sort);
            self.acts.push(Act::Sort(k, cols[at], down))
        }
    }
    /// The dialog of the calculated column.
    pub(super) fn calc_dialog(&mut self, ctx: &egui::Context, l: &Look, i: &Interp, k: usize, cols: &[usize]) {
        let seen = self.columns_seen(i, cols);
        let title = |n: &str| seen.iter().find(|x| x.0 == n.to_lowercase()).map(|x| x.1.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| ui::label(n));
        let mut b = i.list_bar(&self.f, k);
        let Some(o) = self.over.get_mut(&k) else { return };
        let v = numbers(&o.may, &title);
        let sample = |c: &Calc| i.list_sample(&self.f, k, &c.a, &c.b);
        if let Some(c) = o.maker.dialog(ctx, l, i, &v, b.calc.is_some(), &sample) {
            b.calc = c.map(|c| Calc { name: if c.name.trim().is_empty() { t!("Расчёт").into() } else { c.name.trim().into() }, ..c });
            if b.calc.is_none() { b.by_calc = None }
            self.put_bar(i, k, b)
        }
    }
    /// How high the line of totals is; nothing when all the rows are seen.
    pub(super) fn total_high(&self, i: &Interp, k: usize) -> f32 { if self.over.get(&k).is_some_and(|o| o.known && !o.wrong) && (i.list_bar(&self.f, k).on() || !self.sought.0.is_empty()) { TOTAL } else { 0.0 } }
    pub(super) fn total(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, count: usize, edge: &[f32], full: f32) {
        let turn = i.list_turn(&self.f, k);
        let Some(o) = self.over.get_mut(&k) else { return };
        let calc = i.list_bar(&self.f, k).calc;
        let cols: Vec<String> = o.sums.iter().flatten().map(|s| s.0.clone()).collect();
        if let Some(r) = o.counter.as_mut().and_then(Counter::take) { match r { Ok(t) => o.tally = Some(t), Err(_) => o.wrong = true } }
        if o.of.as_ref().is_none_or(|x| x.0 != turn || x.1 != cols || x.2 != calc) {
            o.of = Some((turn, cols.clone(), calc));
            o.wrong = false;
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
fn numbers(may: &Bars, title: &dyn Fn(&str) -> String) -> Vec<Number> { may.numbers.iter().map(|(n, ty)| Number { low: n.to_lowercase(), label: title(n), digits: ty.num.unwrap_or(0) }).collect() }
