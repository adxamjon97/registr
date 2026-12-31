//! What the agent knows about this computer, and how a text loses everything that belongs to the customer.
//! Nothing here goes anywhere: `agent.rs` shows it and sends it.
use crate::mcp::{obj, J};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Kinds of devices the centre knows.
pub const KINDS: [&str; 6] = ["computer", "monoblock", "laptop", "tablet", "phone", "server"];
/// Codes of regions with their names, as ISO 3166-2 has them; `XX`: another place.
pub const REGIONS: [(&str, &str); 15] = [("UZ-TK", "Toşkent şahri"), ("UZ-TO", "Toşkent viloyati"), ("UZ-AN", "Andijon"), ("UZ-BU", "Buxoro"), ("UZ-FA", "Farğona"), ("UZ-JI", "Jizzax"), ("UZ-XO", "Xorazm"), ("UZ-NG", "Namangan"), ("UZ-NW", "Navoiy"), ("UZ-QA", "Qaşqadaryo"), ("UZ-QR", "Qoraqalpoğiston"), ("UZ-SA", "Samarqand"), ("UZ-SI", "Sirdaryo"), ("UZ-SU", "Surxondaryo"), ("XX", "…")];

fn first_line(p: &str) -> Option<String> { std::fs::read_to_string(p).ok().map(|t| t.lines().next().unwrap_or("").trim().to_string()) }
#[cfg(any(windows, target_os = "macos"))]
fn said_by(program: &str, args: &[&str]) -> Option<String> { let o = std::process::Command::new(program).args(args).output().ok()?; let t = String::from_utf8_lossy(&o.stdout).trim().to_string(); (!t.is_empty()).then_some(t) }
/// The system with its version, never the name of the computer.
pub fn os() -> String {
    #[cfg(target_os = "linux")]
    let t = std::fs::read_to_string("/etc/os-release").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())));
    #[cfg(windows)]
    let t = said_by("cmd", &["/C", "ver"]).filter(|t| t.is_ascii());
    #[cfg(target_os = "macos")]
    let t = said_by("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}"));
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    let t: Option<String> = None;
    t.unwrap_or_else(|| std::env::consts::OS.into()).chars().take(100).collect()
}
/// A guess at the kind; the person may say it himself. The case has a number for its shape in SMBIOS (table 17), a battery means a laptop.
pub fn kind() -> &'static str {
    let shape = first_line("/sys/class/dmi/id/chassis_type").and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    match shape { 3..=7 | 15 | 16 | 24 | 35 | 36 => return "computer", 13 => return "monoblock", 8..=10 | 14 | 31 => return "laptop", 30 | 32 => return "tablet", 11 => return "phone", 17 | 23 | 25 | 28 | 29 => return "server", _ => {} }
    if battery() { "laptop" } else if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() { "server" } else { "computer" }
}
#[cfg(not(windows))]
fn battery() -> bool { std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("BAT")) }
#[cfg(windows)]
fn battery() -> bool {
    #[link(name = "kernel32")]
    extern "system" { fn GetSystemPowerStatus(to: *mut [u8; 12]) -> i32; }
    let mut b = [0u8; 12];
    // SAFETY: the structure is twelve bytes; the second one has 128 when there is no battery and 255 when it is not known
    unsafe { GetSystemPowerStatus(&mut b) != 0 && b[1] & 128 == 0 }
}
/// All and free megabytes of the disk where `p` lies.
#[cfg(unix)]
pub fn disk(p: &Path) -> (u64, u64) {
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else { return (0, 0) };
    // SAFETY: the system fills the structure, and it is read only when it has said so
    unsafe { let mut s: libc::statvfs = std::mem::zeroed(); if libc::statvfs(c.as_ptr(), &mut s) != 0 { return (0, 0) } let b = s.f_frsize as u64; ((s.f_blocks as u64).saturating_mul(b) >> 20, (s.f_bavail as u64).saturating_mul(b) >> 20) }
}
#[cfg(windows)]
pub fn disk(p: &Path) -> (u64, u64) {
    #[link(name = "kernel32")]
    extern "system" { fn GetDiskFreeSpaceExW(p: *const u16, mine: *mut u64, all: *mut u64, free: *mut u64) -> i32; }
    let w: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(p.as_os_str()).chain([0]).collect();
    let (mut mine, mut all, mut free) = (0, 0, 0);
    // SAFETY: the name ends with zero, the three numbers live until the call is over
    if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut mine, &mut all, &mut free) } == 0 { (0, 0) } else { (all >> 20, mine >> 20) }
}
/// All and used megabytes of memory; zeros when the system does not tell.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn memory() -> (u64, u64) {
    let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let n = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) >> 10;
    (n("MemTotal:"), n("MemTotal:").saturating_sub(n("MemAvailable:")))
}
#[cfg(target_os = "macos")]
pub fn memory() -> (u64, u64) {
    let number = |name: &std::ffi::CStr| {
        let (mut value, mut size) = (0_u64, size_of::<u64>());
        // SAFETY: the name ends with zero, the system writes no more than `size` bytes to the number
        if unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut value).cast(), &raw mut size, std::ptr::null_mut(), 0) } == 0 { value } else { 0 }
    };
    let (all, free) = (number(c"hw.memsize"), number(c"vm.page_free_count") * number(c"hw.pagesize"));
    (all >> 20, all.saturating_sub(free) >> 20)
}
#[cfg(windows)]
pub fn memory() -> (u64, u64) {
    #[repr(C)]
    struct Status { len: u32, load: u32, n: [u64; 7] }
    #[link(name = "kernel32")]
    extern "system" { fn GlobalMemoryStatusEx(to: *mut Status) -> i32; }
    let mut s = Status { len: 64, load: 0, n: [0; 7] };
    // SAFETY: the structure says its own size
    if unsafe { GlobalMemoryStatusEx(&mut s) } == 0 { (0, 0) } else { (s.n[0] >> 20, s.n[0].saturating_sub(s.n[1]) >> 20) }
}

/// A base of the studio's list: where its configuration is and where its data is.
#[derive(Clone, Debug, PartialEq)]
pub struct Base { pub path: PathBuf, pub data: String }
pub fn bases(home: &Path) -> Vec<Base> {
    std::fs::read_to_string(home.join("bases.txt")).unwrap_or_default().lines().filter_map(|l| { let mut c = l.split('\t'); c.next()?; Some(Base { path: c.next()?.into(), data: c.next()?.into() }) }).filter(|b| !b.path.as_os_str().is_empty()).collect()
}
/// The folder of XML of a base, when there is one; nothing is converted for it.
pub fn dump(b: &Base) -> Option<PathBuf> { crate::source::Source::find(&b.path).ok().map(|s| s.xml).filter(|d| d.join("Configuration.xml").is_file()) }
/// Name, title and version of every configuration in the list.
pub fn configurations(list: &[Base]) -> Vec<(String, String, String)> {
    let mut v: Vec<(String, String, String)> = list.iter().filter_map(|b| crate::release::about(&dump(b)?)).collect();
    v.sort();
    // two bases of one configuration: the older version is what has to be seen
    v.dedup_by(|b, a| a.0 == b.0 && { if crate::release::order(&b.2, &a.2).is_lt() { a.2 = b.2.clone() } true });
    v.truncate(50);
    v
}
pub fn size(list: &[Base]) -> u64 { let mut f: Vec<&str> = list.iter().map(|b| &*b.data).filter(|d| !d.contains("://")).collect(); f.sort(); f.dedup(); f.iter().flat_map(|d| [d.to_string(), format!("{d}-wal"), crate::journal::file(d)]).filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum::<u64>() >> 20 }

// ---- texts

static KNOWN: LazyLock<HashSet<String>> = LazyLock::new(|| [crate::tr::TABLE, include_str!("agent_words.txt")].iter().flat_map(|t| t.split(|c: char| !c.is_alphabetic())).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect());
/// The text of an error with nothing of the customer in it. What is in quotes goes, and of the rest stay only words the platform itself uses:
/// a name, a number, a path, an address or a word of a document becomes «…». A capital letter is let through only where a sentence begins.
pub fn clean(t: &str) -> String {
    let (mut bare, mut end, mut last) = (String::new(), None, ' ');
    for c in t.chars() {
        match end {
            Some(e) => if c == e { end = None; bare.push_str(" … ") },
            None => match c {
                '"' | '`' => end = Some(c), '«' => end = Some('»'), '“' | '„' => end = Some('”'), '‘' => end = Some('’'),
                '\'' if !last.is_alphabetic() => end = Some('\''),
                c => bare.push(c),
            },
        }
        last = c;
    }
    // a quote nobody has closed: all after it is suspicious
    if end.is_some() { bare.push_str(" … ") }
    let (mut out, mut first): (Vec<String>, bool) = (vec![], true);
    for w in bare.split_whitespace() {
        let word = w.trim_matches(|c: char| matches!(c, '.' | ',' | ':' | ';' | '!' | '?' | '(' | ')' | '[' | ']' | '-' | '—'));
        let mut c = word.chars();
        let small = c.next().is_some_and(|f| f.is_lowercase() || first) && c.all(|c| c.is_lowercase() || c == '-');
        let known = !word.is_empty() && small && word.split('-').all(|p| KNOWN.contains(&p.to_lowercase()));
        first = w.ends_with(['.', '!', '?']);
        if known { out.push(w.into()) } else if out.last().is_none_or(|l| l != "…") { out.push("…".into()) }
    }
    let t = out.join(" ");
    if t.chars().count() > 500 { t.chars().take(499).chain(['…']).collect() } else { t }
}
/// A record of an event journal: the time in seconds of the core, the kind of the event, its text.
pub struct Fault { pub at: i64, pub event: String, pub text: String }
/// Errors in the journals of these bases after `since`, new ones first, already clean. Bases on a server are not asked: the agent has no password of theirs.
pub fn faults(list: &[Base], since: i64, most: usize) -> Vec<Fault> {
    let mut v = vec![];
    for f in list.iter().filter(|b| !b.data.contains("://")).map(|b| crate::journal::file(&b.data)).filter(|f| Path::new(f).is_file()).collect::<HashSet<_>>() {
        let Ok(rows) = crate::db::Db::look(&f).and_then(|d| d.rows(&format!("SELECT \"Дата\",\"Событие\",\"Комментарий\" FROM \"_Журнал\" WHERE \"Уровень\"=0 AND \"Дата\">{since} ORDER BY \"Дата\" DESC, \"Ид\" DESC LIMIT {most}"), &[])) else { continue };
        for r in rows { use crate::db::Sql::*; if let [Int(at), Text(e), Text(t)] = &r[..] {
            // an event the configuration has thought of may have any text in its name
            let own = e.strip_prefix("_$").and_then(|e| e.strip_suffix("$_")).filter(|e| e.bytes().all(|b| b.is_ascii_alphabetic() || matches!(b, b'$' | b'.' | b'_')));
            v.push(Fault { at: *at, event: own.map_or_else(|| clean(e), Into::into), text: clean(t) })
        } }
    }
    v.sort_by_key(|f| -f.at);
    v.truncate(most);
    v
}
/// The state as the centre of one's own company gets it.
pub fn state(home: &Path, build: &str, version: &str, kind: &str, region: &str, backup: &str) -> J {
    let list = bases(home);
    // the disk with the data matters, not the one with the settings
    let place = list.iter().filter(|b| !b.data.contains("://")).filter_map(|b| Path::new(&b.data).parent().filter(|p| p.is_dir()).map(Path::to_path_buf)).next().unwrap_or_else(|| home.ancestors().find(|p| p.is_dir()).unwrap_or(Path::new(".")).into());
    let ((all, free), (memory_all, memory_used)) = (disk(&place), memory());
    let n = |x: u64| J::from(x as i64);
    obj([("platform", version.into()), ("os", os().into()), ("build", build.into()), ("kind", kind.into()), ("region", region.into()), ("disk_total", n(all)), ("disk_free", n(free)), ("memory_total", n(memory_all)), ("memory_used", n(memory_used)),
        ("bases_size", n(size(&list))), ("backup", if backup.is_empty() { J::Null } else { backup.into() }),
        ("configurations", J::Arr(configurations(&list).into_iter().map(|(n, t, v)| obj([("name", n.into()), ("title", t.into()), ("version", v.into())])).collect()))])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_loses_what_is_the_customers() {
        for (from, to) in [
            ("Недостаточно товара «Олма» на складе «Асосий»: нужно 15, есть 3", "Недостаточно товара … на складе … нужно … есть …"),
            ("База занята: /home/ali/savdo.db", "База занята: …"),
            ("database is locked", "database is locked"),
            ("Пользователь Каримов Азиз не найден", "Пользователь … не найден"),
            ("Ошибка \"ООО \"\"Ромашка\"\" плюс\" записи", "Ошибка … записи"),
            ("Ошибка записи 'unclosed Карим", "Ошибка записи …"),
            ("", ""),
        ] { assert_eq!(clean(from), to, "{from}") }
    }
}
