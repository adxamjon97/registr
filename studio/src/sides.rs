//! Extensions beside the configuration, in the same tree: their modules stand among the files of the project behind those of the configuration.
use crate::icons;
use crate::modules::{COMMANDS, FORMS, SERVICES};
use crate::project::{File, MODULES, Node, ROLES, What};
use registr::ext_own::{self, Beside};
use registr::meta::Kind;
use registr::t;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The line of the tree where the configuration itself begins.
pub const MAIN: &str = "/";
/// Folders of a dump that are not of the kinds with data: the title in the tree, the word of the debugger, the icon.
const FOLDERS: [(&str, &str, &str, &str); 5] = [
    ("CommonModules", MODULES, "ОбщийМодуль", icons::BRACES), ("CommonForms", FORMS, "ОбщаяФорма", icons::TABLE_2), ("CommonCommands", COMMANDS, "CommonCommand", icons::ZAP), ("HTTPServices", SERVICES, "HTTPСервис", icons::GLOBE),
    ("Roles", ROLES, "Роль", icons::KEY),
];
const OTHERS: &str = words!("Другие объекты");

/// An object of an extension.
#[derive(Clone, Debug)]
pub struct Part { /** The folder of the tree. */ pub folder: &'static str, pub icon: &'static str, pub name: String, /** Taken from the configuration; otherwise the extension has made it. */ pub is_taken: bool, /** How the tree of the configuration calls the same object. */ pub main: String, pub files: Vec<usize> }
/// An extension of the project.
#[derive(Clone, Debug)]
pub struct Side { pub about: Beside, pub parts: Vec<Part> }
impl Side {
    /// `Реализация` of the extension `Soliq`.
    fn id(&self, inner: &str) -> String { format!("{}/{inner}", self.about.name) }
    /// What has to be open so that a module is seen in the tree. Heads and folders of extensions are open by themselves.
    pub fn above(&self, file: usize) -> Vec<String> {
        self.parts.iter().filter(|part| part.files.len() > 1 && part.files.contains(&file)).map(|part| self.id(&format!("{}.{}", part.folder, part.name))).collect()
    }
}

/// `.bsl` files under a folder, by the alphabet.
fn modules(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    all.sort();
    all.into_iter().flat_map(|path| if path.is_dir() { modules(&path) } else if path.extension().is_some_and(|end| end == "bsl") { vec![path] } else { vec![] }).collect()
}

/// What a module is called when the configuration has none like it: `Документ.Чек.ObjectModule`, `Форма ФормаСписка`.
fn named(word: &str, object: &str, inner: &Path) -> (String, String) {
    let parts: Vec<String> = inner.iter().map(|part| part.to_string_lossy().into_owned()).collect();
    match parts.as_slice() {
        [folder, form, ..] if folder == "Forms" => (format!("{word}.{object}.Форма.{form}"), format!("Форма {form}")),
        [folder, command, ..] if folder == "Commands" => (format!("{word}.{object}.Command.{command}"), format!("Команда {command}")),
        _ => {
            let stem = inner.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let title = Kind::ALL.iter().flat_map(|kind| crate::project::module_names(*kind)).find(|(file, _)| *file == stem).map_or("Модуль", |(_, title)| title);
            (format!("{word}.{object}.{stem}"), title.into())
        }
    }
}

/// Reads the extensions beside `root`; `chosen`: those that stand elsewhere; `files` are the modules of the configuration, those of the extensions are added to them.
pub fn read(root: &Path, chosen: Vec<PathBuf>, files: &mut Vec<File>) -> Vec<Side> {
    let mut all = ext_own::beside(root);
    for folder in chosen { if all.iter().all(|side| side.root != folder) { all.extend(ext_own::about(&folder)) } }
    if all.is_empty() { return vec![] }
    let twins: HashMap<PathBuf, usize> = files.iter().enumerate().filter_map(|(index, file)| Some((file.path.strip_prefix(root).ok()?.to_path_buf(), index))).collect();
    all.into_iter().map(|about| of(about, &twins, files)).collect()
}

fn of(about: Beside, twins: &HashMap<PathBuf, usize>, files: &mut Vec<File>) -> Side {
    let mut parts = vec![];
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&about.root).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    folders.sort();
    for folder in folders {
        let base = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if matches!(base.as_str(), "Ext" | "Languages") || base.starts_with('.') { continue }
        let of_kind = Kind::ALL.into_iter().find(|kind| kind.folder() == base).map(|kind| (kind.title(), kind.ru(), crate::project::icon(kind)));
        let (title, word, icon) = of_kind.or_else(|| FOLDERS.iter().find(|row| row.0 == base).map(|row| (row.1, row.2, row.3))).unwrap_or((OTHERS, "", icons::SHAPES));

        let mut objects: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "xml")).collect();
        objects.sort_by_key(|path| path.to_string_lossy().to_lowercase());
        for object in objects {
            let name = object.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let own = object.with_extension("");
            let mut found = modules(&own);
            // a common module without a text is still a place to write in
            let empty = own.join("Ext/Module.bsl");
            if base == "CommonModules" && found.is_empty() { found.push(empty) }
            let list = found.into_iter().map(|path| {
                files.push(module(&about, twins, files, (title, word, &name, &own), path));
                files.len() - 1
            }).collect();
            let main = if of_kind.is_some() || base == "CommonModules" { format!("{word}.{name}") } else { String::new() };
            parts.push(Part { folder: title, icon, is_taken: ext_own::is_adopted(&about.root, &Path::new(&base).join(&name).join("Ext")), name, main, files: list });
        }
    }
    Side { about, parts }
}

/// A module of an extension under the name of its twin in the configuration, with that of the extension before it.
fn module(about: &Beside, twins: &HashMap<PathBuf, usize>, files: &[File], (folder, word, object, own): (&str, &str, &str, &Path), path: PathBuf) -> File {
    let twin = path.strip_prefix(&about.root).ok().and_then(|inner| twins.get(inner)).copied();
    let (name, title) = match twin {
        Some(index) => (files[index].name.clone(), files[index].title.clone()),
        None if word == "ОбщийМодуль" => (format!("{word}.{object}"), object.into()),
        None => { let (name, title) = named(word, object, path.strip_prefix(own).unwrap_or(&path)); (name, format!("{object}: {title}")) }
    };
    let part = title.split_once(": ").map_or(String::new(), |(_, part)| format!(" › {part}"));
    File { name: format!("{}/{name}", about.name), crumb: format!("{} › {folder} › {object}{part}", about.name), title, path, side: Some(about.name.clone()), twin, ..File::default() }
}

/// Whether this file is of an extension, and of which.
pub fn of_file<'a>(sides: &'a [Side], file: &File) -> Option<&'a Side> { sides.iter().find(|side| file.side.as_ref() == Some(&side.about.name)) }

/// Lines of the tree: the head of the configuration, `main`, then each extension with what it has.
pub fn grow(name: &str, main: Vec<Node>, sides: &[Side], files: &[File], open: &HashSet<String>) -> Vec<Node> {
    if sides.is_empty() { return main }
    let head = |id: &str, label: &str, note: String, icon, what| Node { id: id.into(), depth: 0, label: label.into(), note, icon, fold: None, what };
    let mut out = vec![head(MAIN, name, t!("основная").into(), icons::BOXES, What::Head(None))];
    out.extend(main);
    for (index, side) in sides.iter().enumerate() {
        let id = side.id("");
        // an extension is open until it is closed
        let is_open = !open.contains(&id);
        out.push(Node { fold: Some(is_open), ..head(&id, &side.about.title, String::new(), icons::PUZZLE, What::Head(Some(index))) });
        if is_open { out.extend(lines(side, files, open)) }
    }
    out
}

fn lines(side: &Side, files: &[File], open: &HashSet<String>) -> Vec<Node> {
    let mut out = vec![];
    let mut done: Vec<&str> = vec![];
    for first in &side.parts {
        if done.contains(&first.folder) { continue }
        done.push(first.folder);
        let own: Vec<&Part> = side.parts.iter().filter(|part| part.folder == first.folder).collect();
        let id = side.id(first.folder);
        // there is little in an extension: its folders are open at first
        let is_open = !open.contains(&id);
        out.push(Node { id, depth: 0, label: first.folder.into(), note: own.len().to_string(), icon: first.icon, fold: Some(is_open), what: What::Folder });
        if is_open { for part in own { out.extend(object(side, part, files, open)) } }
    }
    out
}

fn object(side: &Side, part: &Part, files: &[File], open: &HashSet<String>) -> Vec<Node> {
    let note = if part.is_taken { t!("взят") } else { t!("свой") }.to_string();
    let node = |id: String, depth, label: &str, note, icon, fold, what| Node { id, depth, label: label.into(), note, icon, fold, what };
    if let [file] = part.files[..] { return vec![node(files[file].name.clone(), 1, &part.name, note, part.icon, None, What::Module(file))] }

    let id = side.id(&format!("{}.{}", part.folder, part.name));
    let is_open = open.contains(&id);
    let mut out = vec![node(id, 1, &part.name, note, part.icon, (!part.files.is_empty()).then_some(is_open), What::Folder)];
    if is_open { out.extend(part.files.iter().map(|file| node(files[*file].name.clone(), 2, files[*file].part(), String::new(), icons::BRACES, None, What::Module(*file)))) }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn side() -> (Vec<Side>, Vec<File>) {
        let file = |name: &str, title: &str| File { name: name.into(), title: title.into(), side: Some("Soliq".into()), ..File::default() };
        let part = |folder, name: &str, is_taken, files| Part { folder, icon: icons::BRACES, name: name.into(), is_taken, main: String::new(), files };
        let about = Beside { root: "/x/Soliq".into(), name: "Soliq".into(), title: "Налоги".into(), prefix: "Soliq_".into() };
        let parts = vec![part("Документы", "Реализация", true, vec![0, 1]), part(MODULES, "Soliq_QRKod", false, vec![2])];
        (vec![Side { about, parts }], vec![file("Soliq/Документ.Реализация.ObjectModule", "Реализация: Модуль объекта"), file("Soliq/Документ.Реализация.ManagerModule", "Реализация: Модуль менеджера"), file("Soliq/ОбщийМодуль.Soliq_QRKod", "Soliq_QRKod")])
    }
    #[test]
    fn a_configuration_alone_has_no_heads() {
        assert!(grow("Магазин", vec![], &[], &[], &HashSet::new()).is_empty(), "nothing is added");
    }
    #[test]
    fn an_extension_stands_under_the_configuration() {
        let (sides, files) = side();
        let shown = |open: &[&str]| grow("Магазин", vec![], &sides, &files, &open.iter().map(ToString::to_string).collect()).into_iter().map(|node| format!("{}{} {}", "  ".repeat(node.depth), node.label, node.note).trim_end().to_string()).collect::<Vec<_>>();
        assert_eq!(shown(&[]), ["Магазин основная", "Налоги", "Документы 1", "  Реализация взят", "Общие модули 1", "  Soliq_QRKod свой"], "folders are open at first");
        assert_eq!(shown(&["Soliq/Документы.Реализация"])[4..6], ["    Модуль объекта", "    Модуль менеджера"], "modules of an object");
        assert_eq!(shown(&["Soliq/"]), ["Магазин основная", "Налоги"], "a closed one");
    }
    #[test]
    fn a_module_without_a_twin_gets_a_name_of_the_same_form() {
        let (name, title) = named("Документ", "Чек", Path::new("Ext/ObjectModule.bsl"));
        assert_eq!((name.as_str(), title.as_str()), ("Документ.Чек.ObjectModule", "Модуль объекта"), "a module of an object");
        assert_eq!(named("Документ", "Чек", Path::new("Forms/ФормаСписка/Ext/Form/Module.bsl")).0, "Документ.Чек.Форма.ФормаСписка", "that of a form");
    }
}
