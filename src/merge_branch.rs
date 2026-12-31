//! A branch of git put into ours in two passes: the configurations first, then the extensions, for they are checked against the configuration that has come out.
//! Files that belong to no dump are joined by git itself. Nothing is committed: one person looks at the result and says `git commit`, or `git merge --abort`.
use crate::compare::Comparison;
use crate::compare_side::{git, hash, said, Other, Progress};
use crate::merge::{Links, Plan, Rule, Stop};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

/// What a dump is, in the order in which they are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part { Configuration, Extension }
/// A dump of the repository; `dir`: its folder from the top, with `/`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dump { pub part: Part, pub dir: String }
/// What was joined: each dump with the number of its changed files.
#[derive(Clone, Debug, PartialEq)]
pub struct Joined { pub dumps: Vec<(Dump, usize)>, /** Files of no dump that git has joined. */ pub rest: usize }
/// Why the folder is as it was. `dump`: where it has stopped.
#[derive(Clone, Debug, PartialEq)]
pub enum Halt {
    /// The branch has nothing new.
    Same,
    Dump { dir: String, stop: Stop },
    /// Both sides have changed files that are no dump of 1C.
    Files { all: Vec<String> },
    /// The extensions do not fit the joined configuration any more.
    Unfit { all: Vec<String> },
    Failed { why: String },
}
impl From<String> for Halt { fn from(why: String) -> Self { Self::Failed { why } } }

/// A merge that git has begun; while it is not kept, all goes back.
struct Begun<'a> { top: &'a Path, kept: bool }
impl Drop for Begun<'_> {
    fn drop(&mut self) {
        if self.kept { return }
        // what is not in the index would stay behind
        let _ = git(self.top, &["add", "-A", "--", "."], None, None);
        let _ = git(self.top, &["merge", "--abort"], None, None);
    }
}

fn lines(top: &Path, args: &[&str]) -> R<Vec<String>> {
    let out = git(top, args, None, None)?;
    Ok(out.split(|byte| *byte == 0).filter(|line| !line.is_empty()).map(|line| String::from_utf8_lossy(line).into_owned()).collect())
}
/// The dumps that this version has.
fn dumps(top: &Path, version: &str) -> R<BTreeSet<Dump>> {
    let all = lines(top, &["ls-tree", "-r", "-z", "--name-only", "--full-tree", version])?;
    all.iter().filter(|file| *file == "Configuration.xml" || file.ends_with("/Configuration.xml")).map(|file| {
        let text = git(top, &["cat-file", "blob", &format!("{version}:{file}")], None, None)?;
        let part = if String::from_utf8_lossy(&text).contains("<ConfigurationExtensionPurpose>") { Part::Extension } else { Part::Configuration };
        Ok(Dump { part, dir: file.trim_end_matches("Configuration.xml").trim_end_matches('/').into() })
    }).collect()
}
fn inside(dir: &str, file: &str) -> bool { dir.is_empty() || file.strip_prefix(dir).is_some_and(|r| r.starts_with('/')) }
/// Whether the comparison looks at the file: hidden ones are left to git.
fn seen(file: &str) -> bool { !file.split('/').any(|part| part.starts_with('.')) }

/// What does not fit of each extension, by its folder.
fn unfit(top: &Path, all: &[Dump]) -> R<BTreeSet<String>> {
    let of = |part: Part| all.iter().filter(move |dump| dump.part == part).map(|dump| top.join(&dump.dir)).filter(|dump| dump.join("Configuration.xml").is_file());
    let mut own = of(Part::Configuration);
    // with several configurations nobody has said whose the extensions are
    let (Some(root), None) = (own.next(), own.next()) else { return Ok(BTreeSet::new()) };
    let notes = of(Part::Extension).map(|dir| crate::ext::fits(&root, &dir)).collect::<R<Vec<_>>>()?;
    Ok(notes.into_iter().flatten().collect())
}

/// Joins `branch` into the version the folder stands at.
pub fn join(folder: &Path, branch: &str, rule: Rule, links: Links, tell: &dyn Fn(&str)) -> Result<Joined, Halt> {
    let top = said(folder, &["rev-parse", "--show-toplevel"]).map(PathBuf::from).ok_or_else(|| t!("{path}: эта папка не под git", path = folder.display()))?;
    let theirs = hash(&top, branch).ok_or_else(|| t!("В git нет ветки или фиксации «{name}»", name = branch))?;
    let ours = hash(&top, "HEAD").ok_or_else(|| t!("В этой ветке ещё нет ни одной фиксации").to_string())?;
    if !lines(&top, &["status", "--porcelain", "-z"])?.is_empty() { return Err(t!("В папке есть незафиксированные изменения. Зафиксируйте их или уберите: git status").to_string().into()) }
    if said(&top, &["merge-base", &ours, &theirs]).as_deref() == Some(theirs.as_str()) { return Err(Halt::Same) }

    let (own, other) = (dumps(&top, &ours)?, dumps(&top, &theirs)?);
    // the sets are in order: configurations, then extensions
    let both: Vec<Dump> = own.intersection(&other).cloned().collect();
    if let Some((one, two)) = both.iter().flat_map(|one| both.iter().map(move |two| (one, two))).find(|(one, two)| one != two && inside(&one.dir, &format!("{}/", two.dir))) {
        return Err(t!("Выгрузка «{inner}» лежит внутри «{outer}»: разложите их по разным папкам", inner = two.dir, outer = one.dir).into())
    }
    let all: Vec<Dump> = own.union(&other).cloned().collect();
    let before = unfit(&top, &all)?;

    // everything is compared before the first file changes
    let compared = |dump: &Dump| Comparison::run(&top.join(&dump.dir), &Other::Git { name: theirs.clone() }, &Progress::default());
    let found = both.iter().map(|dump| {
        tell(&t!("Сравниваю: {dir}", dir = place(dump)));
        compared(dump).map(|diff| (dump, diff))
    }).collect::<R<Vec<_>>>()?;
    for (dump, diff) in &found {
        let all = diff.questions(&Plan::of(diff, Some(rule)))?;
        if !all.is_empty() { return Err(Halt::Dump { dir: place(dump), stop: Stop::Disputes { all } }) }
    }

    // git says no as well when files of dumps are in dispute; those are ours to join
    let answer = git(&top, &["merge", "--no-commit", "--no-ff", "--no-rerere-autoupdate", &theirs], None, None);
    let mut begun = Begun { top: &top, kept: false };
    if hash(&top, "MERGE_HEAD").is_none() { return Err(answer.err().unwrap_or_else(|| "git merge".into()).into()) }
    let ours_to_join = |file: &str| seen(file) && both.iter().any(|dump| inside(&dump.dir, file));
    let open: Vec<String> = lines(&top, &["diff", "--name-only", "-z", "--diff-filter=U"])?.into_iter().filter(|file| !ours_to_join(file)).collect();
    if !open.is_empty() { return Err(Halt::Files { all: open }) }

    let mut done = vec![];
    for (dump, mut diff) in found {
        tell(&t!("Объединяю: {dir}", dir = place(dump)));
        back(&top, dump)?;
        if !diff.renewed()? { diff = compared(dump)? }
        let count = if diff.nodes.is_empty() { 0 } else { diff.merge(&Plan::of(&diff, Some(rule)), links, &Progress::default()).map_err(|stop| Halt::Dump { dir: place(dump), stop })?.files };
        done.push((dump.clone(), count));
    }
    git(&top, &["add", "-A", "--", "."], None, None)?;
    if links == Links::Checked {
        let bad: Vec<String> = unfit(&top, &all)?.difference(&before).cloned().collect();
        if !bad.is_empty() { return Err(Halt::Unfit { all: bad }) }
    }

    let rest = lines(&top, &["diff", "--cached", "--name-only", "-z", "HEAD"])?.iter().filter(|file| !ours_to_join(file)).count();
    begun.kept = true;
    Ok(Joined { dumps: done, rest })
}
/// The dump as we had it: git has mixed the lines of its files.
fn back(top: &Path, dump: &Dump) -> R<()> {
    let at = |mask: &str| if dump.dir.is_empty() { mask.to_string() } else { format!("{}/{mask}", dump.dir) };
    let all = if dump.dir.is_empty() { ":/".to_string() } else { format!(":(top,literal){}", dump.dir) };
    let hidden = [format!(":(top,exclude,glob){}", at("**/.*")), format!(":(top,exclude,glob){}", at("**/.*/**"))];
    git(top, &["restore", "--source=HEAD", "--staged", "--worktree", "--", &all, &hidden[0], &hidden[1]], None, None).map(|_| ())
}
fn place(dump: &Dump) -> String { if dump.dir.is_empty() { t!("вся папка").into() } else { dump.dir.clone() } }

/// `<folder> --branch <name> [--take|--keep|--join] [--links]` for a terminal: 0 is done, 3 is for a person, 4 is a link to nothing.
pub fn terminal(folder: &str, branch: &str, rule: Rule, links: Links) -> R<i32> {
    match join(Path::new(folder), branch, rule, links, &|text| println!("{text}")) {
        Ok(joined) => {
            joined.dumps.iter().for_each(|(dump, count)| println!("  {}: {count}", place(dump)));
            if joined.rest > 0 { println!("  {}: {}", t!("прочие файлы"), joined.rest) }
            println!("{}", t!("Готово, но не зафиксировано. Проверьте и выполните git commit. Отказаться: git merge --abort"));
            Ok(0)
        }
        Err(Halt::Same) => { println!("{}", t!("В «{name}» нет ничего нового", name = branch)); Ok(0) }
        Err(Halt::Failed { why }) => Err(why),
        Err(Halt::Dump { dir, stop }) => { eprint!("{dir}: {stop}"); eprintln!("{}", t!("Ничего не изменено")); Ok(if matches!(stop, Stop::Missing { .. }) { 4 } else { 3 }) }
        Err(Halt::Files { all }) => { eprintln!("{}\n  {}\n{}", t!("Эти файлы изменили обе стороны, это не выгрузка 1С. Объедините их сами:"), all.join("\n  "), t!("Ничего не изменено")); Ok(3) }
        Err(Halt::Unfit { all }) => { eprintln!("{}\n  {}\n{}", t!("Расширения не подходят к объединённой конфигурации:"), all.join("\n  "), t!("Ничего не изменено")); Ok(4) }
    }
}
