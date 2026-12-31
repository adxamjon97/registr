//! Speed of a base on reproducible made-up data. `perf seed` fills a new base in the folder `SEED_DIR` (`SEED` - the start of the
//! random generator, `SEED_ROWS` - how many things); `perf run` asks it everyday questions and writes
//! `[{ "name", "rows", "ms" }]` into the file `PERF_OUT`. The same as `registr fill` and `registr measure`, for a machine to read.
use registr::fill::Order;
use registr::interp::Interp;
use registr::value::make_date;
use std::path::{Path, PathBuf};

type Outcome<Value> = Result<Value, Box<dyn std::error::Error>>;

fn variable(name: &str) -> Outcome<String> { std::env::var(name).map_err(|error| format!("{name}: {error}").into()) }

fn main() -> Outcome<()> {
    let configuration = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let base = PathBuf::from(variable("SEED_DIR")?).join("base.db");
    let action = std::env::args().nth(1);
    // a wrong folder must not make a new empty base
    if action.as_deref() == Some("run") && !base.is_file() { return Err(format!("{}: no base", base.display()).into()) }
    let host = Interp::open(&configuration, &base.to_string_lossy())?;

    match action.as_deref() {
        Some("seed") => {
            let until = Some(make_date(2026, 12, 31, 0, 0, 0));
            let order = Order { rows: variable("SEED_ROWS")?.parse()?, seed: variable("SEED")?.parse()?, until, add: false };
            println!("{}", host.fill_base(&order, &|_, _| {})?.text());
        }
        Some("run") => {
            let measured = host.measure(registr::measure::LIMIT)?;
            let line = |answer: &registr::measure::Answer| {
                format!(r#"{{"name":{:?},"rows":{},"ms":{}}}"#, format!("{}: {}", answer.name, answer.what), answer.rows.max(1), answer.milliseconds)
            };
            let lines: Vec<String> = measured.answers.iter().map(line).collect();
            std::fs::write(variable("PERF_OUT")?, format!("[{}]", lines.join(",\n")))?;
            if measured.is_slow() { return Err(format!("slower than the promised second:\n{}", measured.text()).into()) }
        }
        _ => return Err("usage: perf seed | perf run".into()),
    }
    Ok(())
}
