//! The second side of a comparison: a folder with a dump, a file .cf or a version of the same folder in git, which is read into a temporary folder.
use crate::source::{Form, Source};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

/// How far a long work has come, and whether nobody wants it any more.
#[derive(Default)]
pub struct Progress { pub cancel: AtomicBool, pub done: AtomicUsize, pub all: AtomicUsize, step: Mutex<String> }
impl Progress {
    /// A new step of `all` parts; 0: nobody knows how many.
    pub fn begin(&self, step: &str, all: usize) -> Result<(), String> {
        self.done.store(0, Relaxed);
        self.all.store(all, Relaxed);
        *self.step.lock().unwrap_or_else(|x| x.into_inner()) = step.into();
        self.go_on()
    }
    pub fn step(&self) -> String { self.step.lock().unwrap_or_else(|x| x.into_inner()).clone() }
    pub fn go_on(&self) -> Result<(), String> { if self.cancel.load(Relaxed) { Err(t!("Отменено").into()) } else { Ok(()) } }
}

/// What a person compares with.
#[derive(Clone, Debug, PartialEq)]
pub enum Other { Folder { path: PathBuf }, File { path: PathBuf }, Git { name: String } }
impl Other {
    /// A path that is there, or a branch, a tag or a commit of the folder `own`; `git:имя` is always the latter.
    pub fn of(own: &Path, said: &str) -> Result<Self, String> {
        if let Some(name) = said.strip_prefix("git:") { return Ok(Self::Git { name: name.into() }) }
        let path = PathBuf::from(said);
        if path.is_dir() { return Ok(Self::Folder { path }) }
        if path.is_file() { return Ok(Self::File { path }) }
        if hash(own, said).is_some() { return Ok(Self::Git { name: said.into() }) }
        Err(t!("{said}: нет ни такой папки или файла .cf, ни ветки или фиксации git", said))
    }
    /// As the window calls it.
    pub fn title(&self) -> String {
        let name = |p: &Path| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
        match self { Self::Folder { path } => t!("{name}, папка", name = name(path)), Self::File { path } => name(path), Self::Git { name } => t!("{name}, ветка", name) }
    }
}
/// A folder that is there while it is needed.
pub(crate) struct Temp(pub PathBuf);
impl Drop for Temp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
/// The other side on the disk. `base`: the common ancestor of both, when git knows it.
pub struct Opened { pub root: PathBuf, pub base: Option<PathBuf>, #[allow(dead_code)] keep: Vec<Temp> }

/// Reads the other side. `own`: the folder of our configuration.
pub fn open(own: &Path, other: &Other, p: &Progress) -> Result<Opened, String> {
    let root = match other {
        Other::Git { name } => return versions(own, name, p),
        Other::Folder { path } | Other::File { path } => {
            p.begin(t!("Читаю вторую конфигурацию"), 0)?;
            let s = Source::find(path)?;
            if s.form != Form::Xml { p.begin(t!("edtconv переводит в XML"), 0)?; s.prepare(&p.cancel)?; }
            s.xml
        }
    };
    if !root.join("Configuration.xml").is_file() { return Err(t!("{path}: здесь нет конфигурации, файла Configuration.xml", path = root.display())) }
    if root.canonicalize().ok() == own.canonicalize().ok() { return Err(t!("Это та же самая папка").into()) }
    Ok(Opened { root, base: None, keep: vec![] })
}

/// Git for reading only: no locks, no network, no programs that a repository may name in its settings.
pub(crate) fn git(dir: &Path, args: &[&str], index: Option<&Path>, input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut c = Command::new("git");
    c.arg("--no-pager").arg("-C").arg(dir);
    for x in ["core.quotepath=off", "core.fsmonitor=false", "protocol.allow=never", "core.symlinks=false", "core.hooksPath=/dev/null"] { c.args(["-c", x]); }
    c.args(args).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0");
    for x in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] { c.env_remove(x); }
    if let Some(i) = index { c.env("GIT_INDEX_FILE", i); }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("git: {e}"))?;
    if let (Some(t), Some(mut pipe)) = (input, child.stdin.take()) { let _ = pipe.write_all(t); }
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() { Ok(out.stdout) } else { Err(format!("git: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}
pub(crate) fn said(dir: &Path, args: &[&str]) -> Option<String> { Some(String::from_utf8_lossy(&git(dir, args, None, None).ok()?).trim_end_matches(['\n', '\r']).to_string()).filter(|t| !t.is_empty()) }
/// The commit that has this name.
pub(crate) fn hash(dir: &Path, name: &str) -> Option<String> { said(dir, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{name}^{{commit}}")]) }
/// Branches of the repository a folder is in, the last changed first; the one it stands at is not among them.
pub fn branches(dir: &Path) -> Vec<String> {
    let now = said(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    said(dir, &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads", "refs/remotes"]).map_or(vec![], |t| t.lines().filter(|b| Some(*b) != now.as_deref() && !b.ends_with("/HEAD") && *b != "origin").map(Into::into).collect())
}
fn versions(own: &Path, name: &str, p: &Progress) -> Result<Opened, String> {
    p.begin(t!("Читаю версию из git"), 0)?;
    let theirs = hash(own, name).ok_or_else(|| t!("В git нет ветки или фиксации «{name}»", name))?;
    let inside = said(own, &["rev-parse", "--show-prefix"]).unwrap_or_default();
    static LAST: AtomicUsize = AtomicUsize::new(0);
    let make = |hash: &str| -> Result<Temp, String> {
        let t = Temp(std::env::temp_dir().join(format!("registr-compare-{}-{}", std::process::id(), LAST.fetch_add(1, Relaxed))));
        let _ = std::fs::remove_dir_all(&t.0);
        std::fs::create_dir_all(t.0.join("files")).map_err(|e| format!("{}: {e}", t.0.display()))?;
        // an index of its own: that of the repository stays as it is
        let index = t.0.join("index");
        git(own, &["read-tree", hash], Some(&index), None)?;
        let files = git(own, &["ls-files", "-z", "--", "."], Some(&index), None)?;
        p.go_on()?;
        git(own, &["checkout-index", "-q", "-z", "--stdin", &format!("--prefix={}/", t.0.join("files").display())], Some(&index), Some(&files))?;
        p.go_on().map(|_| t)
    };
    let base = said(own, &["merge-base", "HEAD", &theirs]);
    let (new, old) = std::thread::scope(|s| {
        let old = base.as_ref().map(|b| s.spawn(|| make(b)));
        (make(&theirs), old.map(|o| o.join().unwrap_or_else(|_| Err("git".into()))))
    });
    let (new, old) = (new?, old.transpose()?);
    let at = |t: &Temp| t.0.join("files").join(&inside);
    let (root, base) = (at(&new), old.as_ref().map(at).filter(|b| b.join("Configuration.xml").is_file()));
    if !root.join("Configuration.xml").is_file() { return Err(t!("В «{name}» нет этой конфигурации", name)) }
    Ok(Opened { root, base, keep: [Some(new), old].into_iter().flatten().collect() })
}
