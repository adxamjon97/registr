//! `registr meta <конфигурация> --unread`: properties and kinds of objects that the platform passes over in silence, with their numbers. What is read is not written down here: the readers are watched while they work.
use crate::meta::N;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// What the readers have asked for: `Catalog.CodeLength`, and folders of the dump.
#[derive(Default)]
struct Asked { tags: HashSet<String>, folders: HashSet<String> }
static ON: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

/// Folders that are read later, by the module that needs them, not with the configuration.
const LATER: [&str; 16] = [
    "Roles", "CommonForms", "CommonTemplates", "CommonPictures", "HTTPServices", "XDTOPackages", "StyleItems", "IntegrationServices", "SettingsStorages", "WebServices",
    "CommonCommands", "CommandGroups", "Subsystems", "FunctionalOptionsParameters", "FilterCriteria", "Languages",
];
/// Properties that are searched for in the text of the file, not in its tree. `Name` is the name of the file.
const IN_TEXT: [&str; 9] = [
    "CommonModule.Name", "CommonModule.Global", "CommonModule.Server", "CommonModule.ClientManagedApplication", "CommonModule.Privileged", "CommonModule.ReturnValuesReuse",
    "FunctionalOption.PrivilegedGetMode", "Document.PostInPrivilegedMode", "Document.UnpostInPrivilegedMode",
];
/// Values that change nothing when nobody reads them.
const NOTHING: [&str; 7] = ["", "false", "0", "Auto", "DontUse", "DontCheck", "00000000-0000-0000-0000-000000000000"];

/// Somebody looks for the tag `t` inside of `n`.
#[inline]
pub(crate) fn asked(n: N, t: &str) { if ON.load(Relaxed) && n.tag_name().name() == "Properties" { note(|a| { a.tags.insert(key(n, t)); }) } }
/// Somebody reads all objects of a folder.
pub(crate) fn folder(dir: &Path) { if ON.load(Relaxed) { note(|a| { a.folders.insert(name(dir)); }) } }
fn note(f: impl FnOnce(&mut Asked)) { if let Some(a) = ASKED.lock().unwrap_or_else(|x| x.into_inner()).as_mut() { f(a) } }
fn key(properties: N, t: &str) -> String { format!("{}.{t}", properties.parent().map_or("", |p| p.tag_name().name())) }
fn name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into() }

/// What was passed over: folders with numbers of their objects, properties with numbers of things that have them filled.
#[derive(Debug, Default, PartialEq)]
pub struct Unread { pub folders: BTreeMap<String, usize>, pub tags: BTreeMap<String, usize> }
impl Unread {
    /// Reads the configuration and finds what its readers have not asked for.
    pub fn of(root: &Path) -> Result<Self, String> {
        // one at a time: the notes are common
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|x| x.into_inner());
        *ASKED.lock().unwrap_or_else(|x| x.into_inner()) = Some(Asked::default());
        ON.store(true, Relaxed);
        let read = crate::meta::load(root);
        ON.store(false, Relaxed);
        let asked = ASKED.lock().unwrap_or_else(|x| x.into_inner()).take().unwrap_or_default();
        read?;

        let mut found = Self::default();
        let mut dirs: Vec<_> = std::fs::read_dir(root).map_err(|x| format!("{}: {x}", root.display()))?.flatten().map(|e| e.path()).filter(|p| p.is_dir() && name(p) != "Ext").collect();
        dirs.sort();
        for dir in dirs {
            let files: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
            if files.is_empty() || LATER.contains(&&*name(&dir)) { continue }
            if !asked.folders.contains(&name(&dir)) { found.folders.insert(name(&dir), files.len()); continue }
            for p in files {
                let text = crate::meta::read(&p)?;
                crate::meta::parse(&p, &text)?.descendants().filter(|n| n.tag_name().name() == "Properties").for_each(|n| found.properties(n, &asked));
            }
        }
        Ok(found)
    }
    fn properties(&mut self, n: N, asked: &Asked) {
        for x in n.children().filter(N::is_element) {
            let filled = x.children().any(|c| c.is_element()) || !NOTHING.contains(&x.text().unwrap_or("").trim());
            let key = key(n, x.tag_name().name());
            if filled && !asked.tags.contains(&key) && !IN_TEXT.contains(&&*key) { *self.tags.entry(key).or_default() += 1 }
        }
    }
}
/// The report: the most frequent first.
pub fn list(root: &Path) -> Result<String, String> {
    let found = Unread::of(root)?;
    let mut out = String::new();
    let mut part = |title: &str, all: &BTreeMap<String, usize>| {
        let mut all: Vec<_> = all.iter().collect();
        all.sort_by_key(|(n, c)| (std::cmp::Reverse(**c), n.to_string()));
        let _ = writeln!(out, "{title}: {}", all.len());
        for (n, c) in all { let _ = writeln!(out, "{c:>7}  {n}"); }
    };
    part("Виды объектов, которые не читаются", &found.folders);
    part("Заполненные свойства, которые не читаются", &found.tags);
    Ok(out)
}
