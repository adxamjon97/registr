//! What git says about the folder of the configuration, by the program `git` itself.
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark { New, Changed, Gone }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State { pub branch: String, pub files: Vec<(Mark, PathBuf)> }

/// Who commits here, as git knows it.
pub fn author(root: &Path) -> Option<String> { git(root, &["config", "user.name"]).ok().map(|name| name.trim().to_string()).filter(|name| !name.is_empty()) }
fn git(root: &Path, a: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(root).args(["-c", "core.quotepath=off"]).args(a);
    // a look at the state must not take the lock that a commit of another thread needs
    c.env("GIT_OPTIONAL_LOCKS", "0");
    // a folder of temporary files may itself lie in a repository, as on a build server: the tests must not find that one
    #[cfg(test)]
    c.env("GIT_CEILING_DIRECTORIES", std::env::temp_dir());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let o = c.output().map_err(|e| format!("git: {e}"))?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { let e = String::from_utf8_lossy(if o.stderr.is_empty() { &o.stdout } else { &o.stderr }).trim().to_string(); Err(e) }
}
/// None: the folder is not under git.
pub fn state(root: &Path) -> Option<State> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"]).ok()?.trim_end());
    let t = git(root, &["status", "--porcelain", "-z", "-b", "-uall", "--no-renames", "--", "."]).ok()?;
    let mut t = t.split('\0');
    let head = t.next()?.trim_start_matches("## ").trim_start_matches("No commits yet on ");
    let files = t.filter_map(|l| { let (m, p) = (l.get(..2)?, l.get(3..)?); Some((if m.contains('?') || m.contains('A') { Mark::New } else if m.contains('D') { Mark::Gone } else { Mark::Changed }, top.join(p))) }).collect();
    Some(State { branch: head.split("...").next()?.split(' ').next()?.into(), files })
}
/// Commits what has changed in the folder of the configuration and nothing else.
pub fn commit(root: &Path, message: &str) -> Result<(), String> {
    git(root, &["add", "-A", "--", "."])?;
    git(root, &["commit", "-m", message, "--", "."]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_folder_is_committed() {
        let d = std::env::temp_dir().join(format!("registr-git-{}", std::process::id()));
        let cfg = d.join("cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        assert_eq!(state(&cfg), None);
        for a in [&["init", "-qb", "main"][..], &["config", "user.name", "Т"], &["config", "user.email", "t@example.com"], &["config", "commit.gpgsign", "false"]] { git(&d, a).unwrap(); }
        std::fs::write(cfg.join("Модуль.bsl"), "А").unwrap();
        std::fs::write(d.join("рядом.txt"), "Б").unwrap();
        let s = state(&cfg).unwrap();
        assert_eq!((s.branch.as_str(), s.files.len(), s.files[0].0), ("main", 1, Mark::New));
        assert!(s.files[0].1.ends_with("cfg/Модуль.bsl"));
        commit(&cfg, "Первый").unwrap();
        assert!(state(&cfg).unwrap().files.is_empty());
        assert!(git(&d, &["status", "--porcelain"]).unwrap().contains("рядом.txt"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
