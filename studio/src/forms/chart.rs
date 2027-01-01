//! `ПолеДиаграммы`, and the card: a small group with a frame and one large number in it.
use super::*;
use crate::chart::{Did as On, Pane, Show, Sight};
use registr::board;
use registr::chart::{Chart, View};
use registr::shown;

/// A chart of the form: for which state of it the pane was made.
pub(super) struct Seen { at: u64, data: Chart, pane: Pane }
/// A font from this size on is large.
const LARGE: f32 = 12.0;

impl Managed {
    pub(super) fn chart(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let Some(b) = i.chart_in(&self.f, k) else { return };
        let x = &self.items[k];
        let high = if x.height > 0.0 { x.height * 18.0 } else { (bottom - ui.cursor().top() - 8.0).clamp(280.0, 420.0) }.max(140.0);
        let wide = if x.width > 0.0 && x.stretch != Some(true) { (x.width * 9.0).min(ui.available_width()) } else { ui.available_width() };
        let own = if x.title_at == TitleAt::None { String::new() } else { i.title_of(&self.f, k) };
        let now = board::revision();
        let old = self.charts.remove(&k).filter(|s| s.at == now);
        let mut s = old.unwrap_or_else(|| Seen { at: 0, data: Chart::new("", String::new(), vec![], vec![]), pane: Pane::new(String::new(), Chart::new("", String::new(), vec![], vec![]), Sight { show: Show::Chart, view: View::default() }) });
        if s.at != now {
            let data = i.plotted(&b);
            // the module decides how it looks; a person may turn it over until the kind is another one
            let mut view = View { form: Some(data.form), stacked: data.stacked, share: data.share, ..Default::default() };
            let asked = Some(view.clone());
            if let Some(v) = self.kept_view(k, &data.kind) { view = v }
            s = Seen { at: now, pane: Pane::new(String::new(), data.clone(), Sight { show: Show::Chart, view }), data };
            s.pane.asked = asked;
            s.pane.told = Some(Box::new({ let b = b.clone(); move |key| board::place(key).map(|(p, s)| b.tip(p, s)).unwrap_or_default() }));
        }
        let title = if s.data.title.is_empty() { own } else { s.data.title.clone() };
        let id = Id::unique((&form(&self.f).id, k, "chart"));
        ui.allocate_ui_with_layout(vec2(wide, high), Layout::top_down(Align::Min), |ui| {
            ui.set_width(wide);
            if b.is_empty() {
                let (r, resp) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
                text(ui, pos2(r.left(), r.top() + 16.0), &title, bold(TEXT), l.text, wide);
                icon(ui, r.center() - vec2(0.0, 14.0), icons::CHART_COLUMN, 28.0, l.muted.gamma_multiply(0.6));
                let g = ui.painter().layout_no_wrap(t!("Нет данных").into(), sans(TEXT), l.muted);
                ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.center().y + 8.0), g, l.muted);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{title}: {}", t!("Нет данных"))));
                return
            }
            for d in s.pane.small(ui, l, id, high, &title, b.legend()) { match d {
                // a part of a pile of small ones is no single number
                On::Open(keys, _) => if let [key] = &keys[..] { if let Some((p, q)) = board::place(key) { self.acts.push(Act::Part(k, p, q)) } }
                On::Say(t) => self.note = Some(t),
                On::View => { self.views.insert(k, (s.data.kind.clone(), s.pane.choice.view.clone())); }
                On::Pick(..) | On::Clear => {}
            } }
        });
        self.charts.insert(k, s);
    }
    fn kept_view(&self, k: usize, kind: &str) -> Option<View> { self.views.get(&k).filter(|v| v.0 == kind).map(|v| v.1.clone()) }

    // ---- cards
    /// It is written in a large font.
    pub(super) fn large(&self, k: usize) -> bool { let x = &self.items[k]; matches!(x.what, What::Label | What::Text) && self.look.get(&k).and_then(|d| d.font.as_ref()).is_some_and(|f| f.size >= LARGE) }
    /// A group that is set off (`СлабоеВыделение`, `ОбычноеВыделение`, `СильноеВыделение`) and has a large number or text in it.
    pub(super) fn is_card(&self, k: usize) -> bool {
        let x = &self.items[k];
        shown::set_off(x) && x.kids.iter().any(|k| self.large(*k))
    }
    pub(super) fn card(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        let back = self.group_back(l, k).unwrap_or(egui::Color32::TRANSPARENT);
        Frame::NONE.fill(back).stroke(Stroke::new(1.0, l.line)).corner_radius(8.0).inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            if !self.items[k].title.is_empty() && self.items[k].show_title { let r = ui.label(self.styled_title(l, i, k, &i.title_of(&self.f, k), l.muted)); let tip = self.tip(k); if !tip.is_empty() { r.on_hover_text(tip); } ui.add_space(2.0) }
            for (n, x) in self.kids(k).into_iter().enumerate() { if n > 0 { ui.add_space(2.0) } self.element(ui, l, i, x, 0.0) }
        });
    }
    /// The text of a label field on one line: the number of a card, or the small words under it.
    pub(super) fn number(&mut self, ui: &mut Ui, l: &Look, k: usize, t: &str, link: bool) {
        let large = self.large(k);
        let ink = if link { l.acc } else if large { l.text } else { l.muted };
        let words = self.styled_text(l, k, if t.is_empty() && large { "—" } else { t }, ink);
        let words = if large || self.look.get(&k).is_some_and(|d| d.font.is_some()) { words } else { words.size(SMALL) };
        let r = ui.add(egui::Label::new(words).truncate().sense(if link { Sense::click() } else { Sense::hover() }));
        if link && r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.acts.push(Act::Press(k)) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Event, PointerButton, RawInput};
    use registr::chart::Form;
    use registr::form::Ask;
    /// The desk of `examples/savdo` in both themes: cards, an empty chart and a full one, two clicks on a bar.
    /// A budget that is overspent is written as it is, the bar has an end.
    #[test]
    fn a_budget_shows_how_much_is_done_as_a_bar() {
        let i = Interp::open(std::path::Path::new("../examples/biznes"), ":memory:").unwrap();
        i.call_export("ПервыйЗапуск.ЗаполнитьПустуюБазу", vec![]).unwrap();
        let mut m = Managed::new(i.create_form("Документ.Бюджет.Форма.ФормаДокумента", &Value::Undefined).unwrap().unwrap());
        let ctx = Context::default();
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 760.0));
        for dark in [false, true, true] {
            ctx.run_ui(RawInput { screen_rect: Some(screen), focused: true, ..Default::default() }, |ui| if look::ready(ui.ctx(), dark) { m.draw(ui, look::of(dark), &i, true, &mut Default::default()); }).textures_delta.clear();
            m.run(&i);
        }
        let bar = m.items.iter().position(|item| item.name == "СтатьиИсполнение").unwrap();
        assert!(m.is_meter(bar), "the column is a bar");
        assert_eq!(m.measured(&i, bar, Some(0)), (0.0, "0 %".into()), "nothing is sold yet");
    }
    #[test]
    fn a_form_has_cards_and_charts() {
        let i = Interp::open(std::path::Path::new("../examples/savdo"), ":memory:").unwrap();
        let mut m = Managed::new(i.create_form("ОбщаяФорма.РабочийСтолРуководителя", &Value::Undefined).unwrap().unwrap());
        let ctx = Context::default();
        let frame = |m: &mut Managed, dark: bool, wide: f32, events: Vec<Event>| { let mut ends = 0.0; ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, 760.0))), events, focused: true, ..Default::default() }, |ui| if look::ready(ui.ctx(), dark) { m.draw(ui, look::of(dark), &i, true, &mut Default::default()); ends = ui.min_rect().right(); }).textures_delta.clear(); m.run(&i); ends };
        for (dark, wide) in [(false, 1200.0), (true, 1200.0), (false, 500.0)] { for _ in 0..3 { assert!(frame(&mut m, dark, wide, vec![]) <= wide) } }
        let at = |m: &Managed, n: &str| m.items.iter().position(|x| x.name == n).unwrap();
        assert!(["КарточкаПродажи", "КарточкаДолги"].iter().all(|n| m.is_card(at(&m, n))) && !m.is_card(at(&m, "Карточки")));
        // seven days with nothing sold are a chart, no goods at all are an empty place
        let (days, goods) = (at(&m, "ПродажиЗаНеделю"), at(&m, "ЛучшиеТовары"));
        assert_eq!((m.charts[&days].pane.choice.view.form, m.charts[&goods].data.points.len()), (Some(Form::Column), 0));
        // the module changes the chart, the window sees it; a reference under a bar opens
        let v = i.path_value(&m.f, "лучшиетовары").unwrap();
        let good = i.cfg.objects.iter().position(|o| o.name == "Единицы").unwrap();
        let one = |t: &str, x| i.call_method(&v, t, vec![x]).unwrap();
        let (p, s) = (one("УстановитьТочку", Value::str("Чай")), one("УстановитьСерию", Value::str("Сумма")));
        i.call_method(&v, "УстановитьЗначение", vec![p, s, Value::int(5), Value::Ref(good, [7; 16])]).unwrap();
        for _ in 0..3 { frame(&mut m, false, 1200.0, vec![]); }
        assert_eq!(m.charts[&goods].data.points, ["Чай"]);
        i.asks.borrow_mut().clear();
        let spot = m.spots.iter().find(|s| s.item == goods).map(|s| s.at).unwrap();
        // somewhere in the bar: it is the only one and takes most of the field
        for down in [32.0, 60.0, 90.0, 120.0, 150.0, 180.0] {
            let pos = spot + vec2(200.0, down + 20.0);
            frame(&mut m, false, 1200.0, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false, true, false] { frame(&mut m, false, 1200.0, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]); }
            if !i.asks.borrow().is_empty() || m.error.is_some() { break }
        }
        assert!(matches!(i.asks.borrow().first(), Some(Ask::Object(k, Some(_))) if *k == good), "{:?}", m.error);
    }
}
