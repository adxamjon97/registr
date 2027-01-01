//! The list of bases a person works with: one text file, a line for a base.
use crate::app::default_base;
use crate::manner::Manner;
use registr::{source::Source, tr};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Base { pub name: String, /** A folder of XML, a project of EDT or .cf. */ pub path: String, /** A file or an address of PostgreSQL. */ pub data: String, /** When it was opened last, by the core's count of seconds; 0: never. */ pub used: i64, /** How it opens on this computer. */ pub manner: Manner }
impl Base {
    /// A base for a configuration, with its name and a file of data beside it.
    pub fn of(s: &Source) -> Base { Base { name: s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: s.path.to_string_lossy().into_owned(), data: default_base(s), used: 0, manner: Manner::default() } }
    pub fn server(&self) -> bool { self.data.contains("://") }
}
#[derive(Default)]
pub struct Bases { file: PathBuf, pub list: Vec<Base>, pub light: bool, /** What the window of a user looks like. */ pub taste: crate::work::Taste, /** Configurations whose person was asked about the language of code. */ pub asked: Vec<String>, /** Extensions that were chosen for configurations: whose, the folder, whether it runs. */ sides: Vec<(String, String, bool)>, /** Arrangements of windows: whose configuration and the line. */ layouts: Vec<(String, String)> }

/// The language of the browser that shows this window: it stands for that of the system.
pub static ASKED_TONGUE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
/// The language of the whole window: what the person chose, else that of the user of the base, else that of the system. Tests stay with Russian.
pub fn speak(chosen: &str, user: &str) {
    static SYSTEM: std::sync::LazyLock<String> = std::sync::LazyLock::new(tr::system);
    if !cfg!(test) { tr::set(tr::choose(&[chosen, user, ASKED_TONGUE.get().map_or("", String::as_str), &SYSTEM])) }
}
/// Lines of a menu with the languages, each in its own name; what was chosen.
pub fn languages(ui: &mut eframe::egui::Ui, l: &crate::look::Look, now: &str) -> Option<&'static str> {
    use crate::look::{Line, line};
    ui.separator();
    ui.horizontal(|ui| { ui.add_space(8.0); crate::look::caption(ui, l, t!("Язык окна")) });
    let mut hit = None;
    for (c, t) in std::iter::once(("", t!("Как в системе"))).chain(tr::LANGS) { if line(ui, l, Line { icon: if c == now { crate::icons::CHECK } else { " " }, label: t, on: c == now, ..Default::default() }).clicked() { hit = Some(c) } }
    hit
}
/// The mode that was asked for in the command line: it is stronger than that of the list.
pub static ASKED_MODE: std::sync::OnceLock<registr::window_mode::WindowMode> = std::sync::OnceLock::new();
/// How a base with this place of data opens on this computer.
pub fn manner(data: &str) -> Manner {
    if cfg!(test) { return Manner::default() }
    let mut manner = Bases::load().list.into_iter().find(|base| base.data == data).map(|base| base.manner).unwrap_or_default();
    manner.window = ASKED_MODE.get().copied().or(manner.window);
    manner
}
/// Where earlier versions of the window kept what a person chose in reports: it goes to the base when the report is opened. Lists of what was opened are beside it.
pub fn reports() -> PathBuf { place().with_file_name("reports") }
/// The report of the last fall, and texts that were not saved.
pub fn crash() -> PathBuf { place().with_file_name("crash.txt") }
pub fn drafts() -> PathBuf { place().with_file_name("drafts") }
/// When and from where new versions come.
pub fn update() -> PathBuf { place().with_file_name("update.txt") }
/// Ready configurations: the signed list and the versions that were taken.
pub fn catalogue() -> PathBuf { place().with_file_name("catalogue") }
/// Plugins of the editor and what they are let do.
pub fn plugins() -> PathBuf { place().with_file_name("plugins") }
/// Codes that templates are tried with in their editor: one file for a template.
pub fn trials() -> PathBuf { place().with_file_name("trials") }
/// How wide the helper is, and to which places a person has agreed to send words.
pub fn helper() -> PathBuf { place().with_file_name("helper.txt") }
/// Who entered which base the last time: only names.
pub fn users() -> PathBuf { place().with_file_name("users.txt") }
/// `base`: an address without its password. Empty: nobody has entered it from here.
pub fn last_user(file: &Path, base: &str) -> String { std::fs::read_to_string(file).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).find(|x| x.0 == bare(base)).map(|x| x.1.into()).unwrap_or_default() }
pub fn keep_user(file: &Path, base: &str, name: &str) -> std::io::Result<()> {
    if last_user(file, base) == name { return Ok(()) }
    let base = bare(base);
    let old = std::fs::read_to_string(file).unwrap_or_default();
    let t = old.lines().filter(|l| l.split_once('\t').is_some_and(|x| x.0 != base)).take(200).fold(format!("{base}\t{}\n", name.replace(['\t', '\n', '\r'], " ")), |t, l| t + l + "\n");
    keep(file, &t)
}
/// Which printer took a document of this kind the last time.
pub fn printers() -> PathBuf { place().with_file_name("printers.txt") }
pub fn last_printer(file: &Path, key: &str) -> String { std::fs::read_to_string(file).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).find(|x| x.0 == key).map(|x| x.1.into()).unwrap_or_default() }
pub fn keep_printer(file: &Path, key: &str, name: &str) -> std::io::Result<()> {
    if last_printer(file, key) == name { return Ok(()) }
    let old = std::fs::read_to_string(file).unwrap_or_default();
    let t = old.lines().filter(|l| l.split_once('\t').is_some_and(|x| x.0 != key)).take(500).fold(format!("{key}\t{}\n", name.replace(['\t', '\n', '\r'], " ")), |t, l| t + l + "\n");
    keep(file, &t)
}
/// What is after «?» in an address may be a password, too.
fn bare(base: &str) -> String { let b = if base.contains("://") { base.split('?').next().unwrap_or("").to_string() } else { std::fs::canonicalize(base).map_or(base.into(), |p| p.to_string_lossy().into_owned()) }; b.replace(['\t', '\n', '\r'], " ") }
/// `REGISTR_SETTINGS`: a folder for a window whose person sits at another computer.
fn place() -> PathBuf {
    if let Some(folder) = std::env::var_os("REGISTR_SETTINGS").filter(|folder| !folder.is_empty()) { return PathBuf::from(folder).join("bases.txt") }
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) { var("APPDATA") } else if cfg!(target_os = "macos") { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config"))) };
    dir.unwrap_or_else(|| ".".into()).join("registr/bases.txt")
}
impl Bases {
    pub fn load() -> Bases { Bases::read(&place()) }
    pub fn read(file: &Path) -> Bases {
        let t = std::fs::read_to_string(file).unwrap_or_default();
        let list = t.lines().filter_map(|l| { let mut c = l.split('\t'); Some(Base { name: c.next()?.into(), path: c.next()?.into(), data: c.next()?.into(), used: c.next()?.parse().ok()?, manner: Manner::from_text(c.next().unwrap_or_default()) }) }).collect();
        let has = |w: &str| t.lines().any(|l| l == w);
        let taste = crate::work::Taste { auto: has("auto"), names: has("names"), signs: has("signs"), unstyled: has("unstyled"), stale: has("stale"), apart: has("apart"), sight: crate::sight::Sight::read(&t), lang: t.lines().find_map(|l| l.strip_prefix("lang ")).and_then(|c| tr::LANGS.iter().find(|x| x.0 == c)).map_or("", |x| x.0), zoom: t.lines().find_map(|l| l.strip_prefix("zoom ")?.parse().ok()).filter(|z| (0.5..=3.0).contains(z)).unwrap_or(1.0) };
        let asked = t.lines().filter_map(|line| line.strip_prefix("tongue-asked ")).map(String::from).collect();
        let sides = t.lines().filter_map(|line| line.strip_prefix("side ")).filter_map(|line| { let mut parts = line.split('\t'); let is_on = parts.next()? == "on"; Some((parts.next()?.into(), parts.next()?.into(), is_on)) }).collect();
        let layouts = t.lines().filter_map(|line| line.strip_prefix("layout ")?.split_once('\t')).map(|(root, line)| (root.into(), line.into())).collect();
        Bases { file: file.into(), list, light: has("light"), taste, asked, sides, layouts }
    }
    /// Extensions that were chosen for a configuration, and whether they run.
    pub fn sides_of(&self, root: &Path) -> Vec<(PathBuf, bool)> { let root = whole(root); self.sides.iter().filter(|side| side.0 == root).map(|side| (side.1.clone().into(), side.2)).collect() }
    pub fn layouts_of(&self, root: &Path) -> Vec<crate::app::windows::Layout> { let root = whole(root); self.layouts.iter().filter(|layout| layout.0 == root).filter_map(|layout| crate::app::windows::Layout::from_text(&layout.1)).collect() }
    pub fn keep_layouts(&mut self, root: &Path, layouts: &[crate::app::windows::Layout]) {
        let root = whole(root);
        self.layouts.retain(|layout| layout.0 != root);
        self.layouts.extend(layouts.iter().map(|layout| (root.clone(), layout.to_text())));
    }
    pub fn keep_side(&mut self, root: &Path, folder: &Path, is_on: bool) {
        let (root, folder) = (whole(root), folder.to_string_lossy().into_owned());
        self.sides.retain(|side| side.0 != root || side.1 != folder);
        self.sides.push((root, folder, is_on));
    }
    /// Dark or light, as the person or the system says.
    pub fn dark(&self, ctx: &eframe::egui::Context) -> bool { match ctx.system_theme() { Some(t) if self.taste.auto => t == eframe::egui::Theme::Dark, _ => !self.light } }
    /// An address may hold a password: only the person can read the file.
    pub fn save(&self) -> Result<(), String> {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut t: String = self.list.iter().map(|b| format!("{}\t{}\t{}\t{}\t{}\n", clean(&b.name), clean(&b.path), clean(&b.data), b.used, b.manner.to_text())).collect();
        if self.light { t.push_str("light\n") }
        if self.taste.auto { t.push_str("auto\n") }
        if self.taste.names { t.push_str("names\n") }
        if self.taste.signs { t.push_str("signs\n") }
        if self.taste.unstyled { t.push_str("unstyled\n") }
        if self.taste.stale { t.push_str("stale\n") }
        if self.taste.apart { t.push_str("apart\n") }
        self.taste.sight.write(&mut t);
        for path in &self.asked { t.push_str(&format!("tongue-asked {}\n", clean(path))) }
        for (root, line) in &self.layouts { t.push_str(&format!("layout {}\t{line}\n", clean(root))) }
        for (root, folder, is_on) in &self.sides { t.push_str(&format!("side {}\t{}\t{}\n", if *is_on { "on" } else { "off" }, clean(root), clean(folder))) }
        if !self.taste.lang.is_empty() { t.push_str(&format!("lang {}\n", self.taste.lang)) }
        if self.taste.zoom != 1.0 { t.push_str(&format!("zoom {}\n", self.taste.zoom)) }
        keep(&self.file, &t).map_err(|e| t!("Список баз не сохранён: {e}", e))
    }
}
/// The same folder is the same text, however it was given.
fn whole(path: &Path) -> String { path.canonicalize().unwrap_or_else(|_| path.into()).to_string_lossy().into_owned() }
/// Writes a file only this person can read; the old one stays when something goes wrong.
pub fn keep(file: &Path, t: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
    let new = file.with_extension("new");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    std::io::Write::write_all(&mut o.open(&new)?, t.as_bytes())?;
    std::fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_user_of_a_base_is_kept() {
        let d = std::env::temp_dir().join(format!("registr-users-{}", std::process::id()));
        let f = d.join("users.txt");
        assert_eq!(last_user(&f, "/б/а.db"), "");
        for (b, n) in [("/б/а.db", "Анна"), ("postgres://u@h/b?password=тайна", "Кассир\t1"), ("/б/а.db", "Азиз")] { keep_user(&f, b, n).unwrap() }
        assert_eq!((last_user(&f, "/б/а.db"), last_user(&f, "postgres://u@h/b")), ("Азиз".into(), "Кассир 1".into()));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "/б/а.db\tАзиз\npostgres://u@h/b\tКассир 1\n");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_list_is_kept() {
        let d = std::env::temp_dir().join(format!("registr-bases-{}", std::process::id()));
        let mut b = Bases::read(&d.join("a/bases.txt"));
        assert!(b.list.is_empty() && !b.light);
        b.list = vec![Base { name: "Склад\tи касса".into(), path: "/т/у".into(), data: "postgres://u:p@h/b".into(), used: 5, manner: Manner { idle_seconds: 30, ..Manner::default() } }, Base::default()];
        (b.light, b.taste.lang, b.taste.signs) = (true, "uz", true);
        b.asked = vec!["/т/у моя".into()];
        for is_on in [true, false] { b.keep_side(Path::new("/т/у"), Path::new("/т/Налоги"), is_on) }
        b.save().unwrap();
        let r = Bases::read(&d.join("a/bases.txt"));
        assert_eq!((r.list[0].name.as_str(), r.list[0].used, r.list[0].server(), r.list.len(), r.light), ("Склад и касса", 5, true, 2, true));
        assert_eq!((r.taste.lang, r.taste.signs), ("uz", true));
        assert_eq!(r.sides_of(Path::new("/т/у")), [(PathBuf::from("/т/Налоги"), false)], "the last word about an extension");
        assert_eq!(r.asked, ["/т/у моя"], "the question does not come again");
        // a language this version does not have is none
        std::fs::write(d.join("b.txt"), "lang xx\n").unwrap();
        assert_eq!(Bases::read(&d.join("b.txt")).taste.lang, "");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(d.join("a/bases.txt")).unwrap().permissions()) & 0o777, 0o600);
        std::fs::remove_dir_all(d).unwrap();
    }
}
