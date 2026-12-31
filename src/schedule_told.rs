//! A schedule in words and the times it comes to: the dialog of `ДиалогРасписанияРегламентногоЗадания` shows both.
use crate::schedule::Schedule;
use crate::tr::lang;
use crate::value::{self, date_text, DAY};

/// The simple view: which days a schedule is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Days { Every, Week, Month, Once }

/// `09:00`, with seconds only when there are some.
pub fn clock(t: i64) -> String { date_text(t, if t % 60 == 0 { "HH:mm" } else { "HH:mm:ss" }) }
/// How often: `раз в 30 минут`.
fn every(n: i64) -> String {
    match n {
        n if n % 3600 == 0 => { let n = n / 3600; t!("раз в {n} {n|час|часа|часов}", n) }
        n if n % 60 == 0 => { let n = n / 60; t!("раз в {n} {n|минуту|минуты|минут}", n) }
        n => t!("раз в {n} {n|секунду|секунды|секунд}", n),
    }
}
/// Numbers of days of the week as they are read: a few in a row are a range.
fn week(days: &[i64]) -> String {
    let mut d = days.to_vec();
    d.sort_unstable();
    d.dedup();
    // Russian names change after these words
    const RU: [[&str; 2]; 7] = [["с понедельника", "понедельник"], ["со вторника", "вторник"], ["со среды", "среду"], ["с четверга", "четверг"], ["с пятницы", "пятницу"], ["с субботы", "субботу"], ["с воскресенья", "воскресенье"]];
    let at = |n: i64| (n - 1).clamp(0, 6) as usize;
    let name = |n: i64| lang().days[at(n)];
    let end = |n: i64, side: usize| if lang().code == "ru" { RU[at(n)][side] } else { name(n) };

    match d[..] {
        [a, .., b] if d.len() > 2 && b - a + 1 == d.len() as i64 => t!("{a} по {b}", a = end(a, 0), b = end(b, 1)),
        _ => d.iter().map(|n| name(*n)).collect::<Vec<_>>().join(", "),
    }
}
fn whole(days: &[i64]) -> bool { days.is_empty() || (1..=7).all(|n| days.contains(&n)) }
fn month_day(n: i64) -> String {
    match n {
        -1 => t!("последний день месяца").into(),
        n if n < 0 => t!("{n}-й день с конца месяца", n = -n),
        n => t!("{n}-й день месяца", n),
    }
}
/// The first letter is a great one.
fn begin(t: &str) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |x| x.to_uppercase().chain(c).collect()) }

impl Schedule {
    /// How far the next runs are looked for: a leap day comes in eight years at the latest.
    const FAR: i64 = 366 * 8 + 1;

    pub fn days_kind(&self) -> Days {
        match () {
            _ if self.days == 0 => Days::Once,
            _ if self.day_in_month != 0 => Days::Month,
            _ if self.week_days.is_empty() => Days::Every,
            _ => Days::Week,
        }
    }
    /// The times within a day; of a schedule with parts, of each.
    pub fn hours(&self) -> String {
        if !self.daily.is_empty() { return self.daily.iter().map(|p| Schedule { daily: vec![], ..p.clone() }.hours()).collect::<Vec<_>>().join("; ") }
        let (from, to, often) = (clock(self.from), clock(self.to), self.every);
        match (often > 0, self.from, self.to) {
            (false, ..) => t!("в {from}", from),
            (_, 0, 0) => every(often),
            (_, _, 0) => format!("{}, {}", t!("с {from}", from), every(often)),
            _ => format!("{}, {}", t!("с {from} до {to}", from, to), every(often)),
        }
    }
    /// What the simple view has no place for, each condition in words.
    pub fn rest(&self) -> Vec<String> {
        let (kind, mut out) = (self.days_kind(), vec![]);
        let mut say = |yes: bool, t: &dyn Fn() -> String| if yes { out.push(t()) };

        say(self.days > 1 , &|| t!("раз в {n} {n|день|дня|дней}", n = self.days));
        say(kind != Days::Week && !whole(&self.week_days), &|| week(&self.week_days));
        say(kind == Days::Once && self.day_in_month != 0, &|| month_day(self.day_in_month));
        say(!self.months.is_empty() && !(1..=12).all(|n| self.months.contains(&n)), &|| self.months.iter().map(|m| lang().months[(m - 1).clamp(0, 11) as usize]).collect::<Vec<_>>().join(", "));
        say(self.week_in_month != 0, &|| match self.week_in_month { -1 => t!("последняя неделя месяца").into(), n if n < 0 => t!("{n}-я неделя с конца месяца", n = -n), n => t!("{n}-я неделя месяца", n) });
        say(self.daily.is_empty() && self.every == 0 && self.to != 0, &|| t!("не позже {time}", time = clock(self.to)));
        say(self.finish != 0, &|| t!("остановка в {time}", time = clock(self.finish)));
        say(self.pause > 0, &|| t!("пауза после окончания: {time}", time = clock(self.pause)));
        say(self.days_kind() == Days::Once && self.end != 0 && self.end != self.begin, &|| t!("по {date}", date = date_text(self.end, "dd.MM.yyyy")));
        out
    }
    /// The same without what `rest` tells.
    pub fn plain(&self) -> Schedule {
        let (kind, mut s) = (self.days_kind(), self.clone());
        (s.days, s.week_in_month, s.finish, s.pause) = (s.days.min(1), 0, 0, 0);
        s.months.clear();
        if kind != Days::Week { s.week_days.clear() }
        if kind == Days::Once { (s.day_in_month, s.end) = (0, 0) }
        if s.every == 0 { s.to = 0 }
        s
    }
    /// One sentence for a person: `С понедельника по пятницу, с 09:00 до 18:00, раз в 30 минут`.
    pub fn told(&self) -> String {
        let (kind, rest) = (self.days_kind(), self.rest().len());
        let date = |t| date_text(t, "dd.MM.yyyy");
        let days = match kind {
            Days::Once if self.begin == 0 => t!("один раз").to_string(),
            Days::Once => t!("один раз {date}", date = date(self.begin)),
            Days::Every if self.days > 1 => t!("раз в {n} {n|день|дня|дней}", n = self.days),
            Days::Every => t!("каждый день").into(),
            Days::Week if whole(&self.week_days) => t!("каждый день").into(),
            Days::Week => week(&self.week_days),
            Days::Month => month_day(self.day_in_month),
        };
        let mut all = vec![days, self.hours()];

        if self.weeks > 1 { all.push(t!("раз в {n} {n|неделю|недели|недель}", n = self.weeks)) }
        if kind != Days::Once {
            match (self.begin, self.end) {
                (0, 0) => {}
                (a, 0) => all.push(t!("начиная с {date}", date = date(a))),
                (0, b) => all.push(t!("по {date}", date = date(b))),
                (a, b) => all.push(t!("с {a} по {b}", a = date(a), b = date(b))),
            }
        }
        // the first word of the days says one of them already
        if rest > (kind == Days::Every && self.days > 1) as usize || self.limit > 0 { all.push(t!("есть и другие условия").into()) }
        begin(&all.join(", "))
    }
    /// The next `n` runs after `now` by the rules of the scheduler, if it starts each in time and none of them takes long.
    pub fn next_runs(&self, now: i64, n: usize) -> Vec<i64> {
        let parts = if self.daily.is_empty() { std::slice::from_ref(self) } else { &self.daily[..] };
        let night = parts.iter().any(|p| p.to != 0 && p.to < p.from);
        // what runs once and has not run yet runs at once
        let once = self.days == 0 && parts.iter().all(|p| p.every == 0);
        let today = now - now.rem_euclid(DAY);
        let mut steps: Vec<i64> = parts.iter().filter(|p| p.every > 0).map(|p| p.every.max(p.pause)).collect();
        steps.sort_unstable();
        steps.dedup();
        let (mut out, mut last, mut at) = (vec![], None, if once { now - 1 } else { today - DAY * night as i64 - 1 });

        let first = at + 1 - (at + 1).rem_euclid(DAY);
        // nothing comes before the first day; a night belongs to the day before
        let first = first.max(self.begin);
        for day in (0..Self::FAR).map(|k| first + k * DAY).take_while(|d| self.end == 0 || *d <= self.end + DAY) {
            if !self.day_suits(day, last) && !(night && self.day_suits(day - DAY, last)) { continue }
            let mut fixed = vec![day];
            parts.iter().for_each(|p| fixed.extend([day + p.from, day + p.to + 1]));
            if once { fixed.push(now) }
            // `due` can only become true at these moments
            loop {
                let again = steps.iter().filter_map(|s| last.map(|l: i64| l + s));
                let Some(t) = fixed.iter().copied().chain(again).filter(|t| *t > at && *t < day + DAY).min() else { break };
                at = t;
                if !self.due(t, last, last) { continue }
                last = Some(t);
                if t > now || once { out.push(t) }
                if out.len() >= n { return out }
            }
        }
        out
    }
}
/// `пн, 28.12 13:00`; the year only when it is another one.
pub fn run_text(t: i64, now: i64) -> String {
    let l = lang();
    let k = t.div_euclid(DAY).rem_euclid(7) as usize;
    let day = if l.code == "ru" { l.short_days[k].to_lowercase() } else { l.days[k].chars().take(3).collect() };
    let same = value::split_date(t).0 == value::split_date(now).0;
    format!("{day}, {} {}", date_text(t, if same { "dd.MM" } else { "dd.MM.yyyy" }), clock(t.rem_euclid(DAY)))
}
