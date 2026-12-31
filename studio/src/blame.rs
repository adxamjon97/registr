//! Who changed the lines of a module and when: `git blame`, `git log -L` and `git show`, read only. Nothing here knows of the window; all of it is slow and goes in a thread.
use crate::project::Text;
pub use registr::lines::{Part, changes};
use registr::value::{DAY, date_text, days};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// `at`: seconds of 1970; `file`: the name of the module then, from the top of the repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Commit { pub hash: String, pub author: String, pub at: i64, pub title: String, pub file: String }
/// Where a line comes from; `line` from 1 is its number in that commit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin { Commit { n: usize, line: usize }, /** In the file, but not in a commit. */ Disk, /** Only on the screen. */ Typed }
/// `head`: the commit it was read at.
#[derive(Clone, Debug, PartialEq)]
pub struct Blame { pub top: PathBuf, pub head: String, pub file: String, pub commits: Vec<Commit>, pub lines: Vec<Origin> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign { Same, Gone, Come }
/// A version of one line; without a commit it is what is not committed yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Version { pub commit: Option<Commit>, pub diff: Vec<(Sign, String)> }
/// A line of two texts side by side: its numbers from 1 in the old and in the new one. `hidden`: so many equal lines are left out here.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub sign: Sign, pub old: usize, pub new: usize, pub text: String, pub hidden: usize }

/// How many versions of a line are shown.
const MOST: &str = "-n50";
const NOBODY: &str = "0000000000000000000000000000000000000000";

/// Runs git for reading only: no locks, no network, no programs that a repository may name in its settings.
fn git(dir: &Path, args: &[&str], input: Option<&str>) -> Option<String> {
    let mut c = Command::new("git");
    c.arg("--no-pager").arg("-C").arg(dir);
    for x in ["core.quotepath=off", "core.fsmonitor=false", "protocol.allow=never", "i18n.logOutputEncoding=UTF-8"] { c.args(["-c", x]); }
    c.args(args).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0");
    for x in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] { c.env_remove(x); }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = c.spawn().ok()?;
    // git reads all of it before it says anything; when it refuses, the answer below tells
    if let (Some(t), Some(mut pipe)) = (input, child.stdin.take()) { let _ = pipe.write_all(t.as_bytes()); }
    let out = child.wait_with_output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The commit the folder stands at.
pub fn head(dir: &Path) -> Option<String> { Some(git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"], None)?.trim().into()) }

/// A name as git writes it: one with strange letters stands in quotes.
fn name(t: &str) -> String {
    let t = t.trim_end_matches(['\t', '\r']);
    let Some(quoted) = t.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else { return t.into() };
    let (mut out, mut b) = (vec![], quoted.bytes().peekable());
    while let Some(x) = b.next() {
        if x != b'\\' { out.push(x); continue }
        match b.next() {
            Some(d @ b'0'..=b'7') => { let mut n = (d - b'0') as u32; for _ in 0..2 { if let Some(d) = b.next_if(|d| (b'0'..=b'7').contains(d)) { n = n * 8 + (d - b'0') as u32 } } out.push(n as u8) }
            Some(b't') => out.push(b'\t'),
            Some(b'n') => out.push(b'\n'),
            Some(x) => out.push(x),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads the authors of all lines of `text`, which may differ from the file `path`. None: no git, no repository or the file is not in it.
pub fn blame(path: &Path, text: &Text, disk: &str) -> Option<Blame> {
    let (dir, file) = (path.parent()?, path.file_name()?.to_str()?);
    let top = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"], None)?.trim_end_matches(['\n', '\r']));
    let head = head(dir)?;
    let said = git(dir, &["blame", "--porcelain", "--contents", "-", "--", file], Some(&text.bytes()))?;

    let mut b = Blame { top, head, ..porcelain(&said) };
    // of lines without a commit those that are not in the file, too, are only typed
    if disk != text.text && b.lines.contains(&Origin::Disk) {
        let (old, new): (Vec<&str>, Vec<&str>) = (disk.split('\n').collect(), text.text.split('\n').collect());
        for part in changes(&old, &new) { for x in part.new { if let Some(o @ Origin::Disk) = b.lines.get_mut(x) { *o = Origin::Typed } } }
    }
    Some(b)
}
fn porcelain(t: &str) -> Blame {
    let mut b = Blame { top: PathBuf::new(), head: String::new(), file: String::new(), commits: vec![], lines: vec![] };
    let mut known: HashMap<&str, usize> = HashMap::new();
    let (mut now, mut line) = (0, 0);
    for l in t.split('\n') {
        // the text of the line itself ends what is said of it
        if l.starts_with('\t') { b.lines.push(if b.commits.get(now).is_some_and(|c| c.hash != NOBODY) { Origin::Commit { n: now, line } } else { Origin::Disk }); continue }
        let Some((key, rest)) = l.split_once(' ') else { continue };
        if key.len() >= 40 && key.bytes().all(|x| x.is_ascii_hexdigit()) {
            now = *known.entry(key).or_insert_with(|| { b.commits.push(Commit { hash: key.into(), author: String::new(), at: 0, title: String::new(), file: String::new() }); b.commits.len() - 1 });
            line = rest.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            continue
        }
        let Some(c) = b.commits.get_mut(now) else { continue };
        match key {
            "author" => c.author = rest.into(),
            "author-time" => c.at = rest.parse().unwrap_or(0),
            "summary" => c.title = rest.into(),
            "filename" => { c.file = name(rest); if c.hash == NOBODY || b.file.is_empty() { b.file = c.file.clone() } }
            _ => {}
        }
    }
    b
}

/// Versions of a line, the last one first. `line` from 0 and `text` say what is on the screen, they are asked only for a line without a commit.
pub fn history(b: &Blame, line: usize, text: &str) -> Vec<Version> {
    match b.lines.get(line) {
        Some(Origin::Commit { n, line }) => { let c = &b.commits[*n]; versions(b, &c.hash, &c.file, *line) }
        Some(_) => {
            let old = shown(b, &b.head, &b.file).unwrap_or_default();
            let (a, z): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), text.split('\n').collect());
            let Some(part) = changes(&a, &z).into_iter().find(|p| p.new.contains(&line)) else { return vec![] };
            // the line that stood in this place goes on with its own history
            let was = part.old.clone().nth((line - part.new.start).min(part.old.len().saturating_sub(1)));
            let diff = was.iter().map(|k| (Sign::Gone, a[*k].to_string())).chain([(Sign::Come, z[line].to_string())]).collect();
            let mut all = vec![Version { commit: None, diff }];
            if let Some(k) = was { all.extend(versions(b, &b.head, &b.file, k + 1)) }
            all
        }
        None => vec![],
    }
}
fn versions(b: &Blame, hash: &str, file: &str, line: usize) -> Vec<Version> {
    let range = format!("-L{line},{line}:{file}");
    let args = ["log", &range, MOST, "--no-color", "--no-ext-diff", "--no-textconv", "--no-show-signature", "--src-prefix=a/", "--dst-prefix=b/", "--format=%x01%H%x00%an%x00%at%x00%s", hash, "--"];
    git(&b.top, &args, None).map_or(vec![], |t| log(&t, file))
}
fn log(t: &str, file: &str) -> Vec<Version> {
    let mut out: Vec<Version> = vec![];
    let (mut inside, mut file) = (false, file.to_string());
    for l in t.split('\n') {
        if let Some(h) = l.strip_prefix('\u{1}') {
            let mut p = h.splitn(4, '\0').map(String::from);
            let mut next = || p.next().unwrap_or_default();
            let (hash, author, at, title) = (next(), next(), next(), next());
            out.push(Version { commit: Some(Commit { hash, author, at: at.parse().unwrap_or(0), title, file: file.clone() }), diff: vec![] });
            inside = false;
            continue
        }
        let Some(v) = out.last_mut() else { continue };
        if l.starts_with("diff ") { inside = false; continue }
        if l.starts_with("@@") { inside = true; continue }
        if !inside {
            // the file may have had another name before this commit
            if let Some(n) = l.strip_prefix("+++ ").map(name) { if let (Some(n), Some(c)) = (n.strip_prefix("b/"), &mut v.commit) { c.file = n.into(); file = n.into() } }
            continue
        }
        let sign = match l.chars().next() { Some('+') => Sign::Come, Some('-') => Sign::Gone, Some(' ') => Sign::Same, _ => continue };
        v.diff.push((sign, l[1..].trim_end_matches('\r').trim_start_matches('\u{feff}').to_string()));
    }
    out
}

/// The text of the module in a commit.
fn shown(b: &Blame, hash: &str, file: &str) -> Option<String> { Some(Text::of(&git(&b.top, &["show", "--no-textconv", &format!("{hash}:{file}"), "--"], None)?).text) }
/// What differs between a commit and the text on the screen, with a few equal lines around. None: git does not give that version.
pub fn compare(b: &Blame, hash: &str, file: &str, text: &str) -> Option<Vec<Row>> {
    let old = shown(b, hash, file)?;
    let (a, z): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), text.split('\n').collect());
    Some(rows(&a, &z))
}
fn rows(a: &[&str], z: &[&str]) -> Vec<Row> {
    const AROUND: usize = 3;
    let (mut out, parts) = (vec![], changes(a, z));
    let (mut i, mut k) = (0, 0);
    let last = parts.len();
    // the end of both texts closes the last run of equal lines
    let ends = parts.into_iter().chain([Part { old: a.len()..a.len(), new: z.len()..z.len() }]);
    for (n, p) in ends.enumerate() {
        let same = p.old.start - i;
        let (top, low) = (if n == 0 { 0 } else { AROUND }, if n == last { 0 } else { AROUND });
        for x in 0..same {
            if same > top + low + 1 && x >= top && x < same - low {
                if x == top { out.push(Row { sign: Sign::Same, old: i + x + 1, new: k + x + 1, text: String::new(), hidden: same - top - low }) }
                continue
            }
            out.push(Row { sign: Sign::Same, old: i + x + 1, new: k + x + 1, text: z[k + x].into(), hidden: 0 });
        }
        out.extend(p.old.clone().map(|x| Row { sign: Sign::Gone, old: x + 1, new: p.new.start + 1, text: a[x].into(), hidden: 0 }));
        out.extend(p.new.clone().map(|x| Row { sign: Sign::Come, old: p.old.end, new: x + 1, text: z[x].into(), hidden: 0 }));
        (i, k) = (p.old.end, p.new.end);
    }
    out
}

/// The day and the time of a commit on this computer.
pub fn moment(at: i64) -> String {
    use registr::zones;
    let universal = days(1970, 1, 1) * DAY + at;
    let here = zones::named("").and_then(|z| zones::local(&z, universal)).unwrap_or(universal);
    format!("{} {}", crate::look::day(here), date_text(here, "HH:mm"))
}
/// Seconds of 1970 now.
pub fn now() -> i64 { registr::zones::now_universal() - days(1970, 1, 1) * DAY }
/// How long ago it was.
pub fn ago(at: i64, now: i64) -> String {
    let s = (now - at).max(0);
    match s {
        0..=59 => t!("только что").into(),
        60..=3599 => t!("{m} {m|минуту|минуты|минут} назад", m = s / 60),
        3600..86_400 => t!("{n} {n|час|часа|часов} назад", n = s / 3600),
        86_400..2_629_800 => t!("{n} {n|день|дня|дней} назад", n = s / DAY),
        2_629_800..31_557_600 => t!("{n} {n|месяц|месяца|месяцев} назад", n = s / 2_629_800),
        _ => t!("{n} {n|год|года|лет} назад", n = s / 31_557_600),
    }
}

#[cfg(test)]
pub(crate) use tests::Repo;
#[cfg(test)]
mod tests {
    use super::*;

    /// A repository in a folder of its own, with a commit for each text; authors are invented.
    pub struct Repo { pub dir: PathBuf }
    impl Drop for Repo { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
    impl Repo {
        pub fn new(dir: PathBuf) -> Self {
            std::fs::create_dir_all(&dir).unwrap();
            let r = Self { dir };
            for a in [&["init", "-q", "-b", "main"][..], &["config", "commit.gpgsign", "false"], &["config", "user.name", "Т"], &["config", "user.email", "t@example.ru"], &["config", "core.autocrlf", "false"], &["config", "gc.auto", "0"], &["config", "maintenance.auto", "false"]] { r.run(a) }
            r
        }
        pub fn run(&self, a: &[&str]) { assert!(Command::new("git").arg("-C").arg(&self.dir).args(a).env("GIT_CONFIG_GLOBAL", "/dev/null").status().unwrap().success(), "{a:?}") }
        /// Everything in the folder goes to a commit of `who`, made at `at`.
        pub fn commit(&self, who: &str, at: i64, title: &str) {
            self.run(&["add", "-A"]);
            self.run(&["commit", "-q", "-m", title, &format!("--author={who} <a@example.ru>"), &format!("--date={at} +0500")]);
        }
    }
    fn repo(name: &str) -> Repo { Repo::new(std::env::temp_dir().join(format!("registr-blame-{name}-{}", std::process::id()))) }
    fn text(t: &str) -> Text { Text { text: t.into(), bom: true, crlf: true } }
    fn split(t: &str) -> Vec<&str> { t.split('\n').collect() }
    /// A module with a Cyrillic name and blanks in its way, and two commits.
    fn module(r: &Repo) -> PathBuf {
        let f = r.dir.join("Общий модуль/Мой «модуль».bsl");
        text("А;\n\tОстаток = 0;\nБ;\n").write(&f).unwrap();
        r.commit("Дилноза", 1_700_000_000, "Документ");
        text("А;\n\tОстаток = 1;\nБ;\n").write(&f).unwrap();
        r.commit("Азиз", 1_710_000_000, "Запрет: продажа сверх остатка");
        f
    }
    fn who(b: &Blame, line: usize) -> &str { match b.lines[line] { Origin::Commit { n, .. } => &b.commits[n].author, Origin::Disk => "disk", Origin::Typed => "typed" } }

    #[test]
    fn lines_have_their_authors() {
        let r = repo("authors");
        let f = module(&r);
        let now = text("А;\n\tОстаток = 1;\nБ;\n");
        let b = blame(&f, &now, &now.text).unwrap();
        assert_eq!((0..3).map(|l| who(&b, l)).collect::<Vec<_>>(), ["Дилноза", "Азиз", "Дилноза"]);
        assert!(b.lines.len() == 3 && b.commits.iter().any(|c| c.at == 1_710_000_000 && c.title == "Запрет: продажа сверх остатка"));
        assert_eq!(b.file, "Общий модуль/Мой «модуль».bsl");
    }
    #[test]
    fn typed_and_saved_lines_are_told_apart() {
        let r = repo("typed");
        let f = module(&r);
        let disk = text("А;\n// в файле\n\tОстаток = 1;\nБ;\n");
        disk.write(&f).unwrap();
        let b = blame(&f, &text("А;\n// в файле\n\tОстаток = 1;\nБ;\n// на экране\n"), &disk.text).unwrap();
        assert_eq!((0..5).map(|l| who(&b, l)).collect::<Vec<_>>(), ["Дилноза", "disk", "Азиз", "Дилноза", "typed"]);
    }
    #[test]
    fn a_line_has_its_versions() {
        let r = repo("versions");
        let f = module(&r);
        r.run(&["mv", "Общий модуль/Мой «модуль».bsl", "Другой модуль.bsl"]);
        r.commit("Азиз", 1_710_000_100, "Переезд");
        let f = f.parent().unwrap().parent().unwrap().join("Другой модуль.bsl");
        // two lines above: the number of the line is another one now
        let now = text("//\n//\nА;\n\tОстаток = 1;\nБ;\n");
        let b = blame(&f, &now, &now.text).unwrap();
        let v = history(&b, 3, &now.text);
        let titles: Vec<_> = v.iter().map(|v| v.commit.as_ref().unwrap().title.as_str()).collect();
        assert_eq!(titles, ["Запрет: продажа сверх остатка", "Документ"]);
        assert_eq!(v[0].diff, [(Sign::Gone, "\tОстаток = 0;".into()), (Sign::Come, "\tОстаток = 1;".into())]);
        assert_eq!(v[1].diff, [(Sign::Come, "\tОстаток = 0;".into())]);
        // that version had the old name of the file
        let c = v[1].commit.as_ref().unwrap();
        let rows = compare(&b, &c.hash, &c.file, &now.text).unwrap();
        assert_eq!(rows.iter().filter(|r| r.sign != Sign::Same).map(|r| (r.sign, r.old, r.new)).collect::<Vec<_>>(), [(Sign::Come, 0, 1), (Sign::Come, 0, 2), (Sign::Gone, 2, 4), (Sign::Come, 2, 4)]);
    }
    #[test]
    fn a_changed_line_keeps_its_past() {
        let r = repo("changed");
        let f = module(&r);
        let disk = "А;\n\tОстаток = 1;\nБ;\n";
        let now = text("А;\n\tОстаток = 2;\nБ;\nВ;\n");
        let b = blame(&f, &now, disk).unwrap();
        let v = history(&b, 1, &now.text);
        assert_eq!((v.len(), &v[0].commit), (3, &None));
        assert_eq!(v[0].diff, [(Sign::Gone, "\tОстаток = 1;".into()), (Sign::Come, "\tОстаток = 2;".into())]);
        // a new line has no past
        assert_eq!(history(&b, 3, &now.text), [Version { commit: None, diff: vec![(Sign::Come, "В;".into())] }]);
    }
    #[test]
    fn without_git_nothing_is_said() {
        let d = std::env::temp_dir().join(format!("registr-blame-none-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (f, t) = (d.join("М.bsl"), text("А;\n"));
        t.write(&f).unwrap();
        assert_eq!(blame(&f, &t, &t.text), None);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(blame(&f, &t, &t.text), None);

        // in a repository without commits, and beside those that are in it
        let r = repo("none");
        let f = r.dir.join("М.bsl");
        t.write(&f).unwrap();
        assert_eq!(blame(&f, &t, &t.text), None);
        let known = module(&r);
        let f = known.with_file_name("Новый.bsl");
        t.write(&f).unwrap();
        assert_eq!(blame(&f, &t, &t.text), None);
    }
    #[test]
    fn the_repository_is_not_written_to() {
        let r = repo("quiet");
        let f = module(&r);
        let index = || std::fs::metadata(r.dir.join(".git/index")).unwrap().modified().unwrap();
        let (was, objects) = (index(), std::fs::read_dir(r.dir.join(".git/objects")).unwrap().count());
        std::thread::sleep(std::time::Duration::from_millis(20));
        text("А;\n\tОстаток = 1;\nБ;\n").write(&f).unwrap();
        let now = text("А;\nБ;\n");
        let b = blame(&f, &now, "").unwrap();
        history(&b, 1, &now.text);
        assert_eq!((index(), std::fs::read_dir(r.dir.join(".git/objects")).unwrap().count()), (was, objects));
    }
    #[test]
    fn the_shortest_way_is_found() {
        for (a, z, parts) in [("а\nб\nв", "а\nб\nв", vec![]), ("а\nб\nв", "а\nх\nв", vec![(1..2, 1..2)]), ("а\nб\nв\nг\nд", "б\nв\nх\nг\nд\nе", vec![(0..1, 0..0), (3..3, 2..3), (5..5, 5..6)]), ("", "а", vec![(0..1, 0..1)]), ("а\nб", "б\nа\nб", vec![(0..0, 0..1)])] {
            let found: Vec<_> = changes(&split(a), &split(z)).into_iter().map(|p| (p.old, p.new)).collect();
            assert_eq!(found, parts, "{a:?} {z:?}");
        }
    }
    /// Whatever the way is, the new text comes out of the old one by it.
    #[test]
    fn the_way_leads_to_the_other_text() {
        let mut seed = 7u32;
        let mut next = |n: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) % n };
        for _ in 0..300 {
            let mut some = || (0..next(14)).map(|_| ["а", "б", "в", "г"][next(4) as usize]).collect::<Vec<_>>();
            let (a, z) = (some(), some());
            let (mut out, mut i): (Vec<&str>, _) = (vec![], 0);
            for p in changes(&a, &z) { out.extend(&a[i..p.old.start]); out.extend(&z[p.new.clone()]); i = p.old.end }
            out.extend(&a[i..]);
            assert_eq!(out, z, "{a:?}");
        }
    }
    #[test]
    fn equal_lines_are_left_out() {
        let old: Vec<String> = (1..=40).map(|n| n.to_string()).collect();
        let mut new = old.clone();
        new[19] = "х".into();
        let (a, z): (Vec<&str>, Vec<&str>) = (old.iter().map(|x| x.as_str()).collect(), new.iter().map(|x| x.as_str()).collect());
        let r = rows(&a, &z);
        assert_eq!(r.iter().map(|r| (r.new, r.hidden)).collect::<Vec<_>>(), [(1, 16), (17, 0), (18, 0), (19, 0), (20, 0), (20, 0), (21, 0), (22, 0), (23, 0), (24, 17)]);
        assert_eq!(rows(&a, &a).len(), 1);
    }
    #[test]
    fn names_in_quotes_are_read() {
        assert_eq!([name("Мой модуль.bsl\t"), name(r#""a\"\\b\tc""#), name(r#""\320\220.bsl""#)], ["Мой модуль.bsl", "a\"\\b\tc", "А.bsl"]);
    }
    #[test]
    fn age_is_said_in_words() {
        let at = |s: i64| ago(1000, 1000 + s);
        assert_eq!([at(-5), at(120), at(2 * 3600), at(3 * DAY), at(152 * DAY), at(800 * DAY)], ["только что", "2 минуты назад", "2 часа назад", "3 дня назад", "4 месяца назад", "2 года назад"]);
        assert_eq!(registr::tr::within("uz", || at(3 * DAY)), "3 kun oldin");
    }
    /// `cargo test --release -- --ignored --nocapture twenty_thousand`: what a long module costs.
    #[test]
    #[ignore]
    fn twenty_thousand_lines() {
        let r = repo("long");
        let f = r.dir.join("Длинный модуль.bsl");
        let mut lines: Vec<String> = (0..20_000).map(|n| format!("\tСтрока{n} = {n};")).collect();
        for k in 0..40 { for n in (k..20_000).step_by(97) { lines[n] = format!("\tСтрока{n} = {n} + {k};") } text(&lines.join("\n")).write(&f).unwrap(); r.commit(["Азиз", "Дилноза"][k % 2], 1_700_000_000 + k as i64 * DAY, "Правка") }
        let disk = lines.join("\n");
        lines.insert(10_000, "// новое".into());
        let now = text(&lines.join("\n"));
        let at = std::time::Instant::now();
        let b = blame(&f, &now, &disk).unwrap();
        println!("blame: {} ms", at.elapsed().as_millis());
        assert_eq!((b.lines.len(), b.lines[10_000]), (20_001, Origin::Typed));
        let at = std::time::Instant::now();
        println!("history: {} versions, {} ms", history(&b, 97 * 50 + 1, &now.text).len(), at.elapsed().as_millis());
    }
}
