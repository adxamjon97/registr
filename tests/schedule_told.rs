//! What a schedule is in words, and that the next runs are those of the scheduler.
use registr::schedule::Schedule;
use registr::schedule_told::{run_text, Days};
use registr::tr::within;
use registr::value::make_date;

const HOUR: i64 = 3600;
fn at(d: i64, h: i64, m: i64) -> i64 { make_date(2026, 12, d, h, m, 0) }
/// The schedule of the mock-up.
fn work_days() -> Schedule { Schedule { from: 9 * HOUR, to: 18 * HOUR, every: 1800, days: 1, week_days: vec![1, 2, 3, 4, 5], ..Default::default() } }
fn said(s: &Schedule) -> [String; 3] { ["ru", "uz", "en"].map(|l| within(l, || s.told())) }

#[test]
fn a_sentence_in_each_language() {
    assert_eq!(said(&work_days()), ["С понедельника по пятницу, с 09:00 до 18:00, раз в 30 минут", "Duşanbadan jumagaça, 09:00 dan 18:00 gaça, har 30 daqiqada", "Monday to Friday, from 09:00 to 18:00, every 30 minutes"]);
    let day = Schedule { from: 9 * HOUR, days: 1, ..Default::default() };
    assert_eq!(said(&day), ["Каждый день, в 09:00", "Har kuni, soat 09:00 da", "Every day, at 09:00"]);
    let last = Schedule { day_in_month: -1, from: 23 * HOUR + 90, ..day.clone() };
    assert_eq!(said(&last), ["Последний день месяца, в 23:01:30", "Oyning oxirgi kuni, soat 23:01:30 da", "The last day of the month, at 23:01:30"]);
    let once = Schedule { begin: at(29, 0, 0), days: 0, ..day.clone() };
    assert_eq!(said(&once), ["Один раз 29.12.2026, в 09:00", "29.12.2026 da bir marta, soat 09:00 da", "Once on 29.12.2026, at 09:00"]);
    assert_eq!(said(&Schedule { weeks: 2, week_days: vec![3, 1], ..day })[0], "Понедельник, среда, в 09:00, раз в 2 недели");
}
#[test]
fn the_sentence_says_that_there_is_more() {
    let s = Schedule { months: vec![1, 7], week_in_month: -1, pause: 300, ..work_days() };
    assert!(s.told().ends_with(", есть и другие условия"));
    assert_eq!(s.rest(), ["январь, июль", "последняя неделя месяца", "пауза после окончания: 00:05"]);
    assert_eq!(s.plain(), work_days());
    assert!(work_days().rest().is_empty());
    let parts = Schedule { daily: vec![Schedule { from: 9 * HOUR, ..Default::default() }, Schedule { from: 14 * HOUR, to: 16 * HOUR, every: HOUR, ..Default::default() }], days: 1, ..Default::default() };
    assert_eq!(parts.told(), "Каждый день, в 09:00; с 14:00 до 16:00, раз в 1 час");
}
#[test]
fn the_kind_of_days() {
    let of = |s: Schedule| s.days_kind();
    assert_eq!([of(work_days()), of(Schedule::default()), of(Schedule { days: 3, ..Default::default() }), of(Schedule { day_in_month: 5, ..work_days() })], [Days::Week, Days::Once, Days::Every, Days::Month]);
}
#[test]
fn next_runs_of_the_mock_up() {
    let now = at(28, 12, 40);
    let v = work_days().next_runs(now, 6);
    assert_eq!(v, [at(28, 13, 0), at(28, 13, 30), at(28, 14, 0), at(28, 14, 30), at(28, 15, 0), at(28, 15, 30)]);
    assert_eq!(within("uz", || run_text(v[0], now)), "duş, 28.12 13:00");
    assert_eq!(run_text(at(28, 13, 0) + 20 * 86_400, now), "вс, 17.01.2027 13:00");
}
#[test]
fn a_run_that_was_missed_and_one_that_never_comes() {
    let once = Schedule { begin: at(28, 0, 0), from: 9 * HOUR, ..Default::default() };
    assert_eq!(once.next_runs(at(28, 12, 40), 6), [at(28, 12, 40)]);
    assert_eq!(once.next_runs(at(27, 12, 40), 6), [at(28, 9, 0)]);
    assert!(Schedule { day_in_month: 31, months: vec![2], days: 1, ..Default::default() }.next_runs(at(28, 0, 0), 6).is_empty());
    assert_eq!(Schedule { day_in_month: 29, months: vec![2], days: 1, ..Default::default() }.next_runs(at(28, 0, 0), 1), [make_date(2028, 2, 29, 0, 0, 0)]);
}
/// The scheduler looks every minute; the list has to say the same.
#[test]
fn next_runs_are_those_of_the_scheduler() {
    let night = Schedule { from: 22 * HOUR, to: 6 * HOUR, every: 2 * HOUR, days: 1, ..Default::default() };
    let parts = Schedule { daily: vec![Schedule { from: 9 * HOUR, to: 12 * HOUR, every: HOUR, ..Default::default() }, Schedule { from: 15 * HOUR, to: 16 * HOUR, every: 1200, pause: 1500, ..Default::default() }], days: 1, ..Default::default() };
    let all = [
        work_days(), night.clone(), Schedule { week_days: vec![2, 5], ..night }, parts,
        Schedule { from: 8 * HOUR, days: 3, ..Default::default() }, Schedule { every: 5 * HOUR, finish: 11 * HOUR, days: 1, ..Default::default() },
        Schedule { weeks: 2, begin: at(7, 0, 0), end: make_date(2027, 1, 20, 0, 0, 0), ..work_days() }, Schedule { week_in_month: 2, months: vec![1, 3], ..work_days() },
        Schedule { every: 7 * HOUR, days: 0, ..Default::default() }, Schedule { day_in_month: -1, from: 60, days: 1, ..Default::default() },
    ];
    let now = at(28, 12, 40);
    for s in all {
        let night = s.to != 0 && s.to < s.from;
        let (mut last, mut want, mut t) = (None, vec![], at(28 - night as i64, 0, 0));
        while want.len() < 12 && t < now + 100 * 86_400 { if s.due(t, last, last) { last = Some(t); if t > now { want.push(t) } } t += 60 }
        assert!(!want.is_empty());
        assert_eq!(s.next_runs(now, want.len()), want, "{}", s.told());
    }
}
#[test]
fn a_run_each_second_is_no_long_work() {
    let begun = std::time::Instant::now();
    assert_eq!(Schedule { every: 1, days: 1, ..Default::default() }.next_runs(at(28, 23, 0), 6).len(), 6);
    println!("{:?}", begun.elapsed());
}
