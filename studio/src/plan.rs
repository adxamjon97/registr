//! The dialog of `ДиалогРасписанияРегламентногоЗадания`: when a job runs, said in one sentence, with the next runs beside it. What the fields do not show stays as it was.
use crate::card::{card, choice, mark, row, short, toggle, word};
use crate::icons;
use crate::look::{self, Look, bold, caption, icon_button, main_button, plain_button, sans};
use eframe::egui::{Align, ComboBox, Context, Frame, Key, Label, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use registr::schedule::{Schedule, schedule_value};
use registr::schedule_told::{Days, clock, run_text};
use registr::tr::tr;
use registr::value::{self, DAY, Value, date_text};

const KINDS: [Days; 4] = [Days::Every, Days::Week, Days::Month, Days::Once];
const WEEK: [&str; 7] = words!(["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]);
const UNITS: [(i64, &str); 3] = words!([(1, "секунд"), (60, "минут"), (3600, "часов")]);
/// How many runs are listed.
const RUNS: usize = 6;

/// What is typed in the fields, over the schedule that was given.
pub struct Plan {
    base: Schedule, kind: Days, days: [bool; 7], month_day: i64, date: String,
    from: String, to: String, repeat: bool, every: String, unit: usize,
    more: bool, begin: String, end: String, limit: String, weeks: String,
    seen: Option<Seen>,
}
/// The words for a schedule at a minute: they are made anew only when one of the two is another.
struct Seen { of: Schedule, minute: i64, told: String, runs: Vec<String>, rest: String }

fn date(t: &str) -> Option<i64> { if t.trim().is_empty() { Some(0) } else { crate::roll::date(t) } }
/// `9:00` or `09:00:30`; nothing is the end of the day.
fn time(t: &str) -> Option<i64> {
    if t.trim().is_empty() { return Some(0) }
    let p: Vec<i64> = t.trim().split(':').map(|x| if x.len() < 3 && x.chars().all(|c| c.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<_>>()?;
    match p[..] { [h, m] if h < 24 && m < 60 => Some(h * 3600 + m * 60), [h, m, s] if h < 24 && m < 60 && s < 60 => Some(h * 3600 + m * 60 + s), _ => None }
}
/// A number of units as whole seconds.
fn count(t: &str, unit: i64) -> Option<i64> { let n: f64 = t.trim().replace(',', ".").parse().ok()?; Some((n * unit as f64).round()).filter(|n| (1.0..1e9).contains(n)).map(|n| n as i64) }
fn day_text(t: i64) -> String { if t == 0 { String::new() } else { date_text(t, "dd.MM.yyyy") } }
fn minutes(n: i64) -> String { match n { 0 => String::new(), n if n % 60 == 0 => (n / 60).to_string(), n => format!("{:.2}", n as f64 / 60.0).replace('.', ",") } }

impl Plan {
    pub fn new(s: Schedule) -> Plan {
        let (kind, now) = (s.days_kind(), value::now());
        let once = kind == Days::Once;
        let unit = UNITS.iter().rposition(|u| s.every > 0 && s.every % u.0 == 0).unwrap_or(1);
        let work = s.week_days.is_empty();
        let mut p = Plan {
            kind, days: std::array::from_fn(|k| if work { k < 5 } else { s.week_days.contains(&(k as i64 + 1)) }), month_day: if s.day_in_month == 0 { 1 } else { s.day_in_month },
            date: if once { day_text(s.begin) } else { day_text(now - now.rem_euclid(DAY) + DAY) },
            from: clock(s.from), to: if s.to == 0 { String::new() } else { clock(s.to) }, repeat: s.every > 0, every: if s.every > 0 { (s.every / UNITS[unit].0).to_string() } else { "30".into() }, unit,
            more: false, begin: if once { String::new() } else { day_text(s.begin) }, end: if once { String::new() } else { day_text(s.end) }, limit: minutes(s.limit), weeks: s.weeks.max(1).to_string(),
            seen: None, base: s,
        };
        p.more = !p.begin.is_empty() || !p.end.is_empty() || !p.limit.is_empty() || p.weeks != "1" || !p.base.rest().is_empty();
        p
    }
    /// The schedule of what is typed, or why there is none.
    fn read(&self) -> Result<Schedule, &'static str> {
        const TIME: &str = words!("Напишите время так: 09:00");
        const DATE: &str = words!("Напишите дату так: 29.12.2026");
        const NUMBER: &str = words!("Напишите число больше нуля");
        let (mut s, was) = (self.base.clone(), self.base.days_kind());

        if self.kind != was { (s.week_days, s.day_in_month, s.days) = (vec![], 0, 1) }
        match self.kind {
            Days::Every => {}
            Days::Week => {
                s.week_days = (1..=7).filter(|n| self.days[*n as usize - 1]).collect();
                if s.week_days.is_empty() { return Err(words!("Выберите хотя бы один день")) }
            }
            Days::Month => s.day_in_month = self.month_day,
            Days::Once => { s.days = 0; s.begin = date(&self.date).ok_or(DATE)?; if was != Days::Once { s.end = 0 } }
        }
        if self.kind != Days::Once { (s.begin, s.end) = (date(&self.begin).ok_or(DATE)?, date(&self.end).ok_or(DATE)?) }

        if s.daily.is_empty() {
            s.from = time(&self.from).ok_or(TIME)?;
            // a window without a repetition has no field: it is told among the other conditions
            if self.repeat { (s.to, s.every) = (time(&self.to).ok_or(TIME)?, count(&self.every, UNITS[self.unit].0).ok_or(NUMBER)?) } else if s.every > 0 { (s.to, s.every) = (0, 0) }
        }
        if self.limit != minutes(self.base.limit) { s.limit = if self.limit.trim().is_empty() { 0 } else { count(&self.limit, 60).ok_or(NUMBER)? } }
        if self.weeks != self.base.weeks.max(1).to_string() { s.weeks = count(&self.weeks, 1).ok_or(NUMBER)? }
        Ok(s)
    }
    fn see(&mut self, s: &Schedule) -> &Seen {
        let now = value::now();
        if self.seen.as_ref().is_none_or(|x| x.of != *s || x.minute != now / 60) {
            self.seen = Some(Seen { minute: now / 60, told: s.told(), runs: s.next_runs(now, RUNS).iter().map(|t| run_text(*t, now)).collect(), rest: s.rest().join("; "), of: s.clone() });
        }
        self.seen.as_ref().expect("it is made above")
    }
    /// `Some(value)`: the answer; `Неопределено` when the person does not want to give one.
    pub fn draw(&mut self, ctx: &Context, l: &Look) -> Option<Value> {
        let (mut ok, mut no, read) = (ctx.input_mut(|k| k.consume_key(Modifiers::COMMAND, Key::Enter)), false, self.read());
        let (told, runs, rest) = match &read { Ok(s) => { let x = self.see(s); (x.told.clone(), x.runs.clone(), x.rest.clone()) } Err(x) => (tr(x).to_string(), vec![], String::new()) };

        let mut enter = false;
        let shut = card(ctx, l, "schedule", t!("Расписание выполнения"), 760.0, |ui| {
            Frame::NONE.fill(l.sel).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(&told).font(bold(look::TEXT)).color(if read.is_ok() { l.text } else { l.err })) });
            ui.add_space(8.0);
            let (all, top) = (ui.available_rect_before_wrap(), ui.cursor().top());
            let two = all.width() > 640.0;
            let left = Rect::from_min_max(all.min, pos2(all.right() - if two { 214.0 } else { 0.0 }, all.bottom()));
            let mut low = ui.scope_builder(UiBuilder::new().max_rect(left).layout(Layout::top_down(Align::Min)), |ui| { ui.set_width(left.width()); enter = self.fields(ui, l, &rest) }).response.rect.bottom();
            if !two { return }
            let right = Rect::from_min_max(pos2(all.right() - 170.0, top), all.max);
            low = low.max(ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::top_down(Align::Min)), |ui| {
                ui.set_width(right.width());
                ui.add_space(8.0);
                caption(ui, l, t!("Следующие запуски"));
                ui.add_space(4.0);
                for t in &runs { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover()); look::text(ui, pos2(r.left(), r.center().y), t, sans(look::TEXT), l.text, r.width()); }
                if runs.is_empty() { word(ui, l, t!("нет")) }
            }).response.rect.bottom());
            ui.painter().vline(all.right() - 190.0, top..=low, Stroke::new(1.0, l.line));
        }, |ui| {
            ui.add_enabled_ui(read.is_ok(), |ui| {
                let y = main_button(ui, l, "", t!("Готово"), "Enter");
                if ui.memory(|m| m.focused().is_none()) { y.request_focus() }
                ok |= y.clicked()
            });
            no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
        });
        match read { Ok(s) if ok || enter => Some(schedule_value(s)), _ => (no || shut).then_some(Value::Undefined) }
    }
    /// The rows on the left; true: Enter was pressed in one of them.
    fn fields(&mut self, ui: &mut Ui, l: &Look, rest: &str) -> bool {
        let mut enter = false;
        row(ui, l, t!("Когда"), |ui| {
            let names = [t!("Каждый день"), t!("Дни недели"), t!("День месяца"), t!("Один раз")];
            if let Some(n) = choice(ui, l, &names, KINDS.iter().position(|k| *k == self.kind).unwrap_or(0)) { self.kind = KINDS[n] }
        });
        match self.kind {
            Days::Every => {}
            Days::Week => row(ui, l, t!("Дни"), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (k, on) in self.days.iter_mut().enumerate() { let t = RichText::new(tr(WEEK[k])); mark(ui, l, if *on { t.font(bold(look::TEXT)) } else { t }, registr::tr::lang().days[k], on); }
            }),
            Days::Month => row(ui, l, t!("Число месяца"), |ui| {
                let name = |n: i64| match n { -1 => t!("последний день").to_string(), n if n < 0 => t!("{n}-й день с конца месяца", n = -n), n => n.to_string() };
                phrase(ui, l, tr("{n} каждый месяц"), |ui, _| { ComboBox::from_id_salt("month day").width(130.0).selected_text(name(self.month_day)).show_ui(ui, |ui| for n in (1..=31).chain([-1]) { ui.selectable_value(&mut self.month_day, n, name(n)); }); });
            }),
            Days::Once => row(ui, l, t!("День"), |ui| enter |= short(ui, l, "plan day", t!("День"), t!("дд.мм.гггг"), 120.0, date(&self.date).is_some(), &mut self.date)),
        }

        if self.base.daily.is_empty() {
            row(ui, l, t!("Время дня"), |ui| phrase(ui, l, if self.repeat { tr("с {from} до {to}") } else { "{from}" }, |ui, part| match part {
                "from" => enter |= short(ui, l, "plan from", t!("Начало"), "00:00", 72.0, time(&self.from).is_some(), &mut self.from),
                _ => enter |= short(ui, l, "plan to", t!("Конец"), "24:00", 72.0, time(&self.to).is_some(), &mut self.to),
            }));
            row(ui, l, t!("Повторять"), |ui| {
                toggle(ui, l, t!("Повторять в течение дня"), &mut self.repeat);
                if !self.repeat { return }
                phrase(ui, l, tr("раз в {n} {unit}"), |ui, part| match part {
                    "n" => enter |= short(ui, l, "plan every", t!("Повторять"), "", 56.0, count(&self.every, UNITS[self.unit].0).is_some(), &mut self.every),
                    _ => { ComboBox::from_id_salt("plan unit").width(90.0).selected_text(tr(UNITS[self.unit].1)).show_ui(ui, |ui| for (n, u) in UNITS.iter().enumerate() { ui.selectable_value(&mut self.unit, n, tr(u.1)); }); }
                });
            });
        } else if keep(ui, l, t!("Время по частям"), &self.base.hours()) { self.base.daily.clear() }

        if look::link(ui, l, if self.more { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, t!("Дополнительно")).clicked() { self.more = !self.more }
        if !self.more { return enter }
        if self.kind != Days::Once {
            row(ui, l, t!("Срок действия"), |ui| phrase(ui, l, tr("с {a} по {b}"), |ui, part| match part {
                "a" => enter |= short(ui, l, "plan begin", t!("Начало"), t!("начало"), 120.0, date(&self.begin).is_some(), &mut self.begin),
                _ => enter |= short(ui, l, "plan end", t!("Конец"), t!("без конца"), 120.0, date(&self.end).is_some(), &mut self.end),
            }));
        }
        row(ui, l, t!("Остановка"), |ui| phrase(ui, l, tr("если дольше {n} минут"), |ui, _| enter |= short(ui, l, "plan limit", t!("Остановка"), "60", 64.0, self.limit.trim().is_empty() || count(&self.limit, 60).is_some(), &mut self.limit)));
        if self.kind != Days::Once {
            row(ui, l, t!("Через недели"), |ui| phrase(ui, l, tr("раз в {n} нед."), |ui, _| enter |= short(ui, l, "plan weeks", t!("Через недели"), "1", 56.0, count(&self.weeks, 1).is_some(), &mut self.weeks)));
        }
        if !rest.is_empty() && keep(ui, l, t!("Ещё условия"), rest) { self.base = self.base.plain(); if !self.repeat { self.to.clear() } }
        enter
    }
}
/// Words with fields among them, `с {from} до {to}`: each language has its own order.
fn phrase(ui: &mut Ui, l: &Look, t: &str, mut field: impl FnMut(&mut Ui, &str)) {
    for p in t.split_inclusive('}') {
        let (words, name) = p.split_once('{').map_or((p, None), |(w, n)| (w, n.strip_suffix('}')));
        if !words.trim().is_empty() { word(ui, l, words.trim()) }
        if let Some(n) = name { field(ui, n) }
    }
}
/// Conditions that are kept and only told; true: they are not wanted.
fn keep(ui: &mut Ui, l: &Look, name: &str, t: &str) -> bool {
    row(ui, l, name, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let drop = icon_button(ui, l, icons::X, t!("Убрать эти условия"), false).clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(t).truncate()).on_hover_text(t));
        drop
    }).inner)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn given() -> Schedule { Schedule { from: 32_400, to: 64_800, every: 1800, days: 1, week_days: vec![1, 3], months: vec![1], pause: 90, limit: 100, ..Default::default() } }
    #[test]
    fn nothing_is_lost_when_nothing_is_changed() {
        let night = Schedule { days: 0, begin: DAY * 740_000, end: DAY * 740_009, to: 3600, ..Default::default() };
        let parts = Schedule { daily: vec![given()], weeks: 3, day_in_month: -2, days: 4, every: 77, ..Default::default() };
        for s in [given(), night, parts, Schedule::default(), Schedule { every: 4000, to: 7, days: 2, ..Default::default() }] { assert_eq!(Plan::new(s.clone()).read(), Ok(s)) }
    }
    #[test]
    fn another_kind_and_back() {
        let mut p = Plan::new(given());
        p.kind = Days::Month;
        let s = p.read().unwrap();
        assert_eq!((s.day_in_month, s.week_days.len(), s.months.len()), (1, 0, 1));
        p.kind = Days::Week;
        assert_eq!(p.read(), Ok(given()));
        p.kind = Days::Once;
        p.date = "29.12.2026".into();
        assert_eq!(p.read().unwrap().days, 0);
    }
    #[test]
    fn what_is_not_understood_is_told() {
        let mut p = Plan::new(given());
        p.from = "25:00".into();
        assert_eq!(p.read(), Err("Напишите время так: 09:00"));
        (p.from, p.days) = ("9:05".into(), [false; 7]);
        assert_eq!(p.read(), Err("Выберите хотя бы один день"));
        p.days[6] = true;
        p.repeat = false;
        let s = p.read().unwrap();
        assert_eq!((s.from, s.to, s.every, s.week_days), (32_700, 0, 0, vec![7]));
    }
}
