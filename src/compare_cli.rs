//! `registr compare` and `registr merge` for a terminal and for CI.
use crate::compare::{Comparison, Mark};
use crate::compare_side::{Other, Progress};
use crate::merge::{undo, Links, Plan, Rule, Stop};
use crate::source::{self, Form, Source};
use std::path::{Path, PathBuf};

/// Codes of the end: nothing to do or done, a difference or a dispute, links to what is not there. 1 is an error, as everywhere.
const FINE: i32 = 0;
const DIFFERS: i32 = 3;
const LINKS: i32 = 4;

fn run(cfg: &str, other: &str) -> Result<Comparison, String> {
    let own = source::xml(Path::new(cfg))?;
    let p = Progress::default();
    Comparison::run(&own, &Other::of(&own, other)?, &p)
}
/// `<cfg> <other> [--report file.html]`
pub fn compare(words: &[&str]) -> Result<i32, String> {
    let (cfg, other, report) = match words { [a, b] => (a, b, None), [a, b, "--report", f] => (a, b, Some(PathBuf::from(f))), _ => return Err(t!("Нужно: registr compare <конфигурация> <другая> [--report файл.html]").into()) };
    let c = run(cfg, other)?;
    println!("{}", c.summary());
    for x in &c.nodes { println!("{}{} {}", "  ".repeat(x.depth), match x.mark { Mark::Added => '+', Mark::Removed => '-', Mark::Changed => '~' }, x.title) }
    if let Some(f) = report { std::fs::write(&f, c.html()?).map_err(|e| format!("{}: {e}", f.display()))?; println!("{}", f.display()) }
    Ok(if c.nodes.is_empty() { FINE } else { DIFFERS })
}
/// `<cfg> <other> [--take|--keep|--join] [--links]`, `<cfg> --undo`, `<folder> --branch <name> …`
pub fn merge(words: &[&str]) -> Result<i32, String> {
    if let [cfg, "--undo"] = words { println!("{}", t!("Возвращено файлов: {n}", n = undo(&source::xml(Path::new(cfg))?)?)); return Ok(FINE) }
    let (branch, words) = match words { [cfg, "--branch", b, rest @ ..] => (Some(*b), [&[*cfg, *b], rest].concat()), _ => (None, words.to_vec()) };
    let [cfg, other, rest @ ..] = &words[..] else { return Err(t!("Нужно: registr merge <конфигурация> <другая> [--take|--keep|--join] [--links]").into()) };
    let (mut rule, mut links) = (Rule::Join, Links::Checked);
    for w in rest { match *w { "--take" => rule = Rule::Take, "--keep" => rule = Rule::Keep, "--join" => rule = Rule::Join, "--links" => links = Links::Allowed, x => return Err(t!("Неизвестно: {x}", x)) } }
    if let Some(b) = branch { return crate::merge_branch::terminal(cfg, b, rule, links) }
    if Source::find(Path::new(cfg))?.form == Form::Edt { return Err(t!("Объединение пишет в выгрузку XML, а это проект EDT: соедините его средствами git").into()) }
    let c = run(cfg, other)?;
    println!("{}", c.summary());
    match c.merge(&Plan::of(&c, Some(rule)), links, &Progress::default()) {
        Ok(d) => { println!("{}", t!("Изменено файлов: {n}. Прежние лежат в {safe}, вернуть их: registr merge <конфигурация> --undo", n = d.files, safe = d.safe.display())); Ok(FINE) }
        Err(Stop::Failed { why }) => Err(why),
        Err(x) => { eprint!("{x}"); Ok(if matches!(x, Stop::Missing { .. }) { LINKS } else { DIFFERS }) }
    }
}
