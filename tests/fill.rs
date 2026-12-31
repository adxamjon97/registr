//! `registr fill` and `registr measure`: made-up data is whole, comes again with the same seed, and everyday questions to it are quick.
//! `cargo test --release --test fill -- --ignored --nocapture` measures 10 000 and 100 000 rows; `REGISTR_PG` adds PostgreSQL.
use andoza::text;
use registr::fill::{Filled, Order};
use registr::interp::Interp;
use registr::meta::Kind;
use registr::value::make_date;
use std::path::{Path, PathBuf};

fn configuration() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo") }
fn order(rows: usize, seed: u64) -> Order { Order { rows, seed, until: Some(make_date(2026, 12, 31, 0, 0, 0)), add: false } }
fn filled(rows: usize, seed: u64) -> (Interp, Filled) {
    let host = Interp::open(&configuration(), ":memory:").unwrap();
    let done = host.fill_base(&order(rows, seed), &|_, _| {}).unwrap();
    (host, done)
}
fn shown(host: &Interp, query: &str) -> Vec<String> {
    let found = registr::ui::query(host, query).unwrap();
    found.rows.iter().map(|row| row.iter().map(|value| host.text(value).unwrap().to_string()).collect::<Vec<_>>().join("|")).collect()
}
const GOODS: &str = text! {
    |ВЫБРАТЬ
    |	Строки.Ссылка.Дата КАК Дата,
    |	Строки.Ссылка.Номер КАК Номер,
    |	Строки.Товар.Наименование КАК Товар,
    |	Строки.Количество КАК Количество,
    |	Строки.Сумма КАК Сумма
    |ИЗ
    |	Документ.Реализация.Товары КАК Строки
    |УПОРЯДОЧИТЬ ПО
    |	Дата,
    |	Номер,
    |	Строки.НомерСтроки
};

#[test]
fn every_kind_of_objects_gets_data_and_documents_are_posted() {
    let (host, done) = filled(600, 1);
    let objects = host.cfg.objects.iter().filter(|object| matches!(object.kind, Kind::Catalog | Kind::Document)).count();
    assert_eq!(done.lines.len(), objects, "one line for each object");
    for line in &done.lines { assert!(line.written > 0, "nothing in {}", line.name) }
    for line in done.lines.iter().filter(|line| line.name.starts_with("Документ.")) {
        assert_eq!(line.posted, line.written, "drafts of {}: {:?}", line.name, line.refusal);
    }
    assert_eq!(done.lines.iter().map(|line| line.written).sum::<usize>(), 600, "as many as were asked for");
}

#[test]
fn balances_are_what_came_in_less_what_went_out() {
    let (host, _) = filled(600, 2);
    let came = shown(&host, "ВЫБРАТЬ СУММА(Строки.Количество) КАК Всего ИЗ Документ.Поступление.Товары КАК Строки");
    let went = shown(&host, "ВЫБРАТЬ СУММА(Строки.Количество) КАК Всего ИЗ Документ.Реализация.Товары КАК Строки");
    let left = shown(&host, "ВЫБРАТЬ СУММА(Остатки.КоличествоОстаток) КАК Всего ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК Остатки");
    let below = shown(&host, "ВЫБРАТЬ Остатки.Товар ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК Остатки ГДЕ Остатки.КоличествоОстаток < 0");
    let number = |list: &[String]| list[0].replace(['\u{a0}', ' '], "").replace(',', ".").parse::<f64>().unwrap();
    assert!((number(&came) - number(&went) - number(&left)).abs() < 0.01, "{came:?} - {went:?} = {left:?}");
    assert_eq!(below, Vec::<String>::new(), "nothing is sold that was not there");
}

#[test]
fn the_same_seed_gives_the_same_data() {
    let rows = |seed| shown(&filled(300, seed).0, GOODS);
    let first = rows(7);
    assert!(!first.is_empty(), "some goods are sold");
    assert_eq!(first, rows(7), "seed 7 twice");
    assert_ne!(first, rows(8), "another seed, other data");
}

#[test]
fn documents_lie_within_the_year_before_the_day() {
    let (host, _) = filled(300, 1);
    let query = "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Поступление КАК Поступления ГДЕ Поступления.Дата МЕЖДУ ДАТАВРЕМЯ(2025, 12, 31) И ДАТАВРЕМЯ(2026, 12, 31)";
    let whole = shown(&host, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Поступление КАК Поступления");
    assert_eq!(shown(&host, query), whole, "all of them lie between the days");
    assert_ne!(whole, ["0"], "there are some");
}

#[test]
fn a_base_with_data_is_left_alone_until_it_is_allowed() {
    let (host, _) = filled(100, 1);
    let refusal = host.fill_base(&order(100, 2), &|_, _| {}).unwrap_err();
    assert!(refusal.contains("--add"), "it says what to do: {refusal}");
    let done = host.fill_base(&Order { add: true, ..order(100, 2) }, &|_, _| {}).unwrap();
    assert!(done.lines.iter().map(|line| line.written).sum::<usize>() >= 90, "allowed: {done:?}");
}

#[test]
fn words_of_the_command_are_read() {
    let read = Order::by_words(&["--rows", "100_000", "--seed", "5", "--until", "31.12.2026", "--add"]).unwrap();
    assert_eq!((read.rows, read.seed, read.until, read.add), (100_000, 5, Some(make_date(2026, 12, 31, 0, 0, 0)), true), "all of them");
    for wrong in [&["--rows"][..], &["--rows", "0"], &["--rows", "ten"], &["--until", "2026"], &["--many", "1"]] {
        assert!(Order::by_words(wrong).is_err(), "{wrong:?} is refused");
    }
}

#[test]
fn questions_are_measured_against_a_limit() {
    let (host, _) = filled(300, 1);
    let found = host.measure(1000.0).unwrap();
    assert!(!found.is_slow(), "a small base is quick:\n{}", found.text());
    assert!(found.answers.iter().any(|answer| answer.what == "остатки сейчас" && answer.rows > 0), "balances are asked for");
    assert!(host.measure(0.000_001).unwrap().is_slow(), "nothing fits into no time");
    assert_eq!(registr::measure::limit_of(&["--limit", "250"]), Ok(250.0), "the limit of the command");
    assert!(registr::measure::limit_of(&["--limit", "-1"]).is_err(), "a limit below zero");
}

#[test]
fn a_base_grows_to_its_border() {
    let host = Interp::open(&configuration(), ":memory:").unwrap();
    let growth = registr::fill::Growth { limit: 0.001, ..Default::default() };
    let border = host.grow_base(&growth, &|| 1, &|_| {}).unwrap();
    assert_eq!((border.steps.len(), border.rows()), (1, Some(0)), "the first step is over the limit already");
    let step = |rows, milliseconds| registr::fill::Step { rows, bytes: 1, speed: 1, answers: vec![registr::measure::Answer { name: String::new(), what: "", rows: 0, milliseconds }] };
    let border = registr::fill::Border { steps: vec![step(100, 500.0), step(200, 1500.0)], limit: 1000.0 };
    assert_eq!(border.rows(), Some(150), "between the last two steps");
    assert_eq!(registr::fill::Border { steps: vec![step(100, 500.0)], limit: 1000.0 }.rows(), None, "not reached");
}

/// The promise of the platform: one second for everyday questions to a base in a file.
#[test]
#[ignore = "takes minutes"]
fn speed_with_10_000_and_100_000_rows() {
    let folder = std::env::temp_dir().join(format!("registr-fill-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    #[allow(unused_mut)]
    let mut bases: Vec<(String, usize)> = [10_000, 100_000].map(|rows| (folder.join(format!("{rows}.db")).display().to_string(), rows)).to_vec();
    #[cfg(feature = "postgres")]
    if let Ok(address) = std::env::var("REGISTR_PG") {
        // `measure` needs a base of its own: it comes from outside, empty
        bases = vec![(address, 100_000)];
    }
    for (base, rows) in bases {
        let host = Interp::open(&configuration(), &base).unwrap();
        println!("{}", host.fill_base(&order(rows, 1), &|_, _| {}).unwrap().text());
        let found = host.measure(1000.0).unwrap();
        println!("{}\n", found.text());
        assert!(!found.is_slow(), "slower than a second with {rows} rows");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
