//! Where a configuration comes from: an XML dump, a project of EDT or a file .cf.
//! The core reads XML. Others are turned into it by the program `edtconv`, once: later only changed modules are copied.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form { Xml, Edt, Cf }
impl Form { pub fn ru(self) -> &'static str { match self { Form::Xml => t!("папка XML"), Form::Edt => t!("проект EDT"), Form::Cf => t!("файл .cf") } } }

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub form: Form,
    pub path: PathBuf,
    /// The dump that the core reads. For EDT it is a copy in the cache, for .cf a folder beside the file: a person edits it.
    pub xml: PathBuf,
    /// What the source was like when the dump was made.
    stamp: PathBuf,
}
/// The source at the moment of the dump: time, modules, other files (for .cf its size and time).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stamp { time: u128, modules: u64, others: u64 }

/// What has to be done before the dump can be read.
#[derive(Debug, PartialEq)]
enum Need { Nothing, Modules(Vec<PathBuf>), All }

fn nanos(t: SystemTime) -> u128 { t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()) }
fn walk(d: &Path, f: &mut dyn FnMut(PathBuf, &std::fs::Metadata)) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", d.display());
    for e in std::fs::read_dir(d).map_err(err)? {
        let e = e.map_err(err)?;
        let m = e.metadata().map_err(err)?;
        if m.is_dir() { walk(&e.path(), f)? } else { f(e.path(), &m) }
    }
    Ok(())
}
pub(crate) fn cache() -> PathBuf {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("REGISTR_CACHE").or_else(|| Some(if cfg!(windows) { var("LOCALAPPDATA")? } else { var("XDG_CACHE_HOME").or_else(|| Some(var("HOME")?.join(".cache")))? }.join("registr"))).unwrap_or_else(|| std::env::temp_dir().join("registr"))
}
/// The converter: named by `REGISTR_EDTCONV`, beside this program, in PATH or in `~/.local/bin`.
pub fn edtconv() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("REGISTR_EDTCONV") { return Ok(p.into()) }
    let name = if cfg!(windows) { "edtconv.exe" } else { "edtconv" };
    let mut dirs: Vec<PathBuf> = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())).into_iter().collect();
    if let Some(p) = std::env::var_os("PATH") { dirs.extend(std::env::split_paths(&p)) }
    if let Some(h) = std::env::var_os("HOME") { dirs.push(Path::new(&h).join(".local/bin")) }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file()).ok_or(t!("Нет программы edtconv: положите её рядом с Registr или укажите в REGISTR_EDTCONV").into())
}
fn command() -> Result<Command, String> {
    #[allow(unused_mut)]
    let mut c = Command::new(edtconv()?);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.stdin(Stdio::null());
    Ok(c)
}

/// Windows answers `\\?\C:\…`; a person and other programs know `C:\…`.
pub(crate) fn plain(p: PathBuf) -> PathBuf {
    if !cfg!(windows) { return p }
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) { Some(s) if s.as_bytes().get(1) == Some(&b':') => s.into(), _ => p }
}
impl Source {
    pub fn find(path: &Path) -> Result<Source, String> {
        // a folder of the agent holds several versions and says which one works
        let path = crate::release::follow(path);
        let path = path.canonicalize().map(plain).map_err(|e| format!("{}: {e}", path.display()))?;
        let is_cf = path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cf"));
        // a folder of a project, its `src` or what is in it
        let edt = [path.clone(), path.join("..")].into_iter().find(|p| p.join("src/Configuration/Configuration.mdo").is_file());
        let (form, path) = if is_cf { (Form::Cf, path) } else if let Some(p) = edt { (Form::Edt, p.canonicalize().map(plain).map_err(|e| e.to_string())?) } else if path.is_dir() { (Form::Xml, path) } else { return Err(t!("{path}: нужна папка XML, проект EDT или файл .cf", path = path.display())) };
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // FNV: the same number in every version of the program
        let key = path.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let own = cache().join(format!("{name}-{key:016x}"));
        let xml = match form { Form::Xml => path.clone(), Form::Edt => own.join("xml"), Form::Cf => path.with_file_name(format!("{name}-xml")) };
        Ok(Source { form, path, xml, stamp: own.join("stamp") })
    }
    /// The place of a module of the dump in the source, where a person and git see it.
    pub fn module(&self, xml: &Path) -> PathBuf {
        let Some(r) = xml.strip_prefix(&self.xml).ok().filter(|_| self.form == Form::Edt) else { return xml.into() };
        let src = self.path.join("src");
        if r.starts_with("Ext") { return src.join("Configuration").join(r.strip_prefix("Ext").unwrap_or(r)) }
        let form = r.parent().is_some_and(|p| p.ends_with("Ext/Form"));
        let dir = r.ancestors().nth(if form { 3 } else { 2 }).unwrap_or(r);
        src.join(dir).join(r.file_name().unwrap_or_default())
    }
    /// The other way: a module of EDT in the dump.
    fn in_dump(&self, edt: &Path) -> Option<PathBuf> {
        let r = edt.strip_prefix(self.path.join("src")).ok()?;
        let (dir, name) = (r.parent()?, r.file_name()?);
        if dir == Path::new("Configuration") { return Some(self.xml.join("Ext").join(name)) }
        let form = name == "Module.bsl" && dir.parent().is_some_and(|p| p.ends_with("Forms") || p.ends_with("CommonForms"));
        Some(self.xml.join(dir).join(if form { "Ext/Form" } else { "Ext" }).join(name))
    }
    fn now(&self, newer: u128) -> Result<(Stamp, Vec<PathBuf>, bool), String> {
        if self.form == Form::Cf {
            let m = self.path.metadata().map_err(|e| format!("{}: {e}", self.path.display()))?;
            return Ok((Stamp { time: 0, modules: m.len(), others: m.modified().map_or(0, nanos) as u64 }, vec![], false));
        }
        let (mut s, mut changed, mut meta) = (Stamp { time: nanos(SystemTime::now()), modules: 0, others: 0 }, vec![], false);
        walk(&self.path.join("src"), &mut |p, m| {
            let new = m.modified().map_or(0, nanos) >= newer;
            if p.extension().is_some_and(|e| e == "bsl") { s.modules += 1; if new { changed.push(p) } } else { s.others += 1; meta |= new }
        })?;
        Ok((s, changed, meta))
    }
    fn read_stamp(&self) -> Option<Stamp> {
        let t = std::fs::read_to_string(&self.stamp).ok()?;
        let mut n = t.split(' ');
        Some(Stamp { time: n.next()?.parse().ok()?, modules: n.next()?.parse().ok()?, others: n.next()?.trim().parse().ok()? })
    }
    fn write_stamp(&self, s: Stamp) -> Result<(), String> {
        let err = |e: std::io::Error| format!("{}: {e}", self.stamp.display());
        std::fs::create_dir_all(self.stamp.parent().unwrap_or(Path::new("."))).map_err(err)?;
        std::fs::write(&self.stamp, format!("{} {} {}", s.time, s.modules, s.others)).map_err(err)
    }
    fn need(&self) -> Result<(Need, Stamp), String> {
        let old = self.read_stamp();
        let (now, changed, meta) = self.now(old.map_or(0, |o| o.time))?;
        let Some(old) = old.filter(|_| self.xml.is_dir()) else { return Ok((Need::All, now)) };
        Ok((if self.form == Form::Cf { if old == now { Need::Nothing } else { Need::All } }
            // a module or an object has gone, or an object has changed
            else if meta || now.others != old.others || now.modules < old.modules { Need::All }
            else if changed.is_empty() { Need::Nothing } else { Need::Modules(changed) }, now))
    }
    /// How long `prepare` may take, or None when it only looks at the files.
    pub fn estimate(&self) -> Result<Option<Duration>, String> {
        if self.form == Form::Xml || self.need()?.0 != Need::All { return Ok(None) }
        let o = command()?.args(["estimate", self.op(), "--json"]).arg(&self.path).output().map_err(|e| format!("edtconv: {e}"))?;
        let t = String::from_utf8_lossy(&o.stdout);
        let ms = t.split_once("\"ms\":").and_then(|x| x.1.split([',', '}']).next()?.trim().parse::<f64>().ok()).unwrap_or(0.0);
        Ok(Some(Duration::from_millis(ms as u64)))
    }
    fn op(&self) -> &'static str { if self.form == Form::Cf { "cf2xml" } else { "edt2xml" } }
    /// Makes the dump ready. Returns what the converter could not carry over, if there was something.
    pub fn prepare(&self, cancel: &AtomicBool) -> Result<Option<String>, String> {
        if self.form == Form::Xml { return Ok(None) }
        let (need, stamp) = self.need()?;
        match need {
            Need::Nothing => Ok(None),
            Need::Modules(m) => {
                for p in m {
                    let Some(to) = self.in_dump(&p) else { continue };
                    let err = |e: std::io::Error| format!("{}: {e}", to.display());
                    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(err)? }
                    std::fs::copy(&p, &to).map_err(err)?;
                }
                self.write_stamp(stamp).map(|_| None)
            }
            Need::All => {
                // the folder beside .cf may hold the work of a person
                if self.form == Form::Cf && self.xml.exists() {
                    return Err(t!("{xml}: {cf}. Уберите или переименуйте эту папку, если нужна конфигурация из файла", xml = self.xml.display(), cf = if self.read_stamp().is_some() { t!("файл .cf изменился, а в папке могут быть ваши правки") } else { t!("папка уже есть") }));
                }
                let new = self.xml.with_file_name(format!("{}.new-{}", self.xml.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
                let _ = std::fs::remove_dir_all(&new);
                let r = run(&[self.op()], &self.path, &new, cancel).and_then(|note| {
                    if self.xml.exists() { std::fs::remove_dir_all(&self.xml).map_err(|e| format!("{}: {e}", self.xml.display()))? }
                    std::fs::rename(&new, &self.xml).map_err(|e| format!("{}: {e}", self.xml.display()))?;
                    self.write_stamp(stamp).map(|_| note)
                });
                if r.is_err() { let _ = std::fs::remove_dir_all(&new); }
                r
            }
        }
    }
    /// Writes the configuration into a new file .cf.
    pub fn save_cf(&self, to: &Path, cancel: &AtomicBool) -> Result<Option<String>, String> {
        if to.exists() { return Err(t!("{to}: такой файл уже есть", to = to.display())) }
        let (op, from) = if self.form == Form::Edt { ("edt2cf", &self.path) } else { ("xml2cf", &self.xml) };
        run(&[op, "--require-complete"], from, to, cancel)
    }
}
/// Runs the converter to its end. What it says goes to a file: a full pipe would stop it.
fn run(op: &[&str], from: &Path, to: &Path, cancel: &AtomicBool) -> Result<Option<String>, String> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))? }
    let log = std::env::temp_dir().join(format!("registr-edtconv-{}-{}.log", std::process::id(), nanos(SystemTime::now())));
    let err = |e: std::io::Error| format!("edtconv: {e}");
    let f = std::fs::File::create(&log).map_err(err)?;
    let r = (|| {
        let mut c = command()?.args(op).arg(from).arg(to).stdout(f.try_clone().map_err(err)?).stderr(f).spawn().map_err(err)?;
        let end = loop {
            if let Some(s) = c.try_wait().map_err(err)? { break s }
            if cancel.load(Ordering::Relaxed) { let _ = c.kill(); let _ = c.wait(); return Err(t!("Отменено").into()) }
            std::thread::sleep(Duration::from_millis(30));
        };
        let said = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        // 3: done, but something was left out
        match end.code() { Some(0) => Ok(None), Some(3) if to.exists() => Ok(Some(last)), _ => Err(format!("edtconv: {}", last.trim_start_matches("ошибка: "))) }
    })();
    let _ = std::fs::remove_file(&log);
    r
}
/// The dump of an external report or processor: made once for the same file, wherever it lies.
pub(crate) fn outer(file: &Path, report: bool) -> Result<PathBuf, String> { outer_of(&std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?, Some(file), if report { "erf" } else { "epf" }) }
pub(crate) fn outer_bytes(b: &[u8], report: bool) -> Result<PathBuf, String> { outer_of(b, None, if report { "erf" } else { "epf" }) }
/// The dump of an extension, a file .cfe.
pub(crate) fn extension(b: &[u8]) -> Result<PathBuf, String> { outer_of(b, None, "cfe") }
fn outer_of(b: &[u8], file: Option<&Path>, kind: &str) -> Result<PathBuf, String> {
    use sha2::Digest;
    let own = cache().join("external").join(crate::value::hex(&sha2::Sha256::digest(b)[..16]));
    if own.is_dir() { return Ok(own) }
    let new = own.with_extension(format!("new-{}-{}", std::process::id(), nanos(SystemTime::now())));
    std::fs::create_dir_all(&new).map_err(|e| format!("{}: {e}", new.display()))?;
    let r = (|| {
        let (from, to) = (new.join(format!("file.{kind}")), new.join("xml"));
        let from = match file { Some(f) => f, None => { std::fs::write(&from, b).map_err(|e| format!("{}: {e}", from.display()))?; &from } };
        run(&[&format!("{kind}2xml")], from, &to, &AtomicBool::new(false))?;
        // another program may have done it by now
        std::fs::rename(&to, &own).or_else(|e| if own.is_dir() { Ok(()) } else { Err(e) }).map_err(|e| format!("{}: {e}", own.display()))
    })();
    let _ = std::fs::remove_dir_all(&new);
    r.map(|_| own)
}
/// The dump of a configuration, whatever it is given as. For programs without a window.
pub fn xml(path: &Path) -> Result<PathBuf, String> {
    let s = Source::find(path)?;
    if let Some(d) = s.estimate()? { eprintln!("{} → XML, около {} с", s.form.ru(), d.as_secs().max(1)); }
    if let Some(n) = s.prepare(&AtomicBool::new(false))? { eprintln!("edtconv: {n}"); }
    Ok(s.xml)
}
