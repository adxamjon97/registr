//! Modules that are not of an object itself: those of forms, of commands and of the application. Each stands under the name the debugger calls it by.
use crate::icons;
use crate::project::{File, Node, Project, What};
use registr::meta::MetaObj;
use registr::text::Text;
use registr::tr::tr;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const FORMS: &str = words!("Общие формы");
pub const COMMANDS: &str = words!("Общие команды");
/// HTTP services; their modules stand in the folder.
pub const SERVICES: &str = words!("HTTP-сервисы");
const COMMAND: &str = words!("Общая команда");
const MODULE: &str = words!("Модуль");
/// What the platform calls by itself: the file and the name for the debugger, then the title.
const OWN: [((&str, &str), &str); 2] = [(("ManagedApplicationModule", "МодульУправляемогоПриложения"), words!("Модуль приложения")), (("SessionModule", "МодульСеанса"), words!("Модуль сеанса"))];

/// Names of folders under `dir` that have the file `inner`, by the alphabet.
fn folders(dir: &Path, inner: &str) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().join(inner))).filter(|x| x.1.exists()).collect();
    v.sort_by_cached_key(|x| x.0.to_lowercase());
    v
}

/// Modules of forms, also those that are not written yet.
fn forms(dir: &Path) -> Vec<(String, PathBuf)> { folders(dir, "Ext").into_iter().filter(|x| x.1.join("Form.xml").is_file() || x.1.join("Form/Module.bsl").is_file()).map(|(n, p)| (n, p.join("Form/Module.bsl"))).collect() }
/// Modules of forms and commands of an object with the number `i`.
pub fn of_object(o: &MetaObj, i: usize) -> Vec<File> {
    let file = |name: String, part: String, path: PathBuf| File { name, title: format!("{}: {part}", o.name), path, dump: None, object: Some(i), crumb: format!("{} › {} › {part}", o.kind.title(), o.name), ..File::default() };
    let forms = forms(&o.dir.join("Forms")).into_iter().map(|(n, p)| file(format!("{}.{}.Форма.{n}", o.word(), o.name), format!("Форма {n}"), p));
    let commands = folders(&o.dir.join("Commands"), "Ext/CommandModule.bsl").into_iter().map(|(n, p)| file(format!("{}.{}.Command.{n}", o.kind.tag(), o.name), format!("Команда {n}"), p));
    forms.chain(commands).collect()
}

/// The name of the module of an HTTP service, as the debugger calls it.
#[must_use]
pub fn service_module(service: &str) -> String { format!("HTTPСервис.{service}.Модуль") }

/// Modules of the application, of common forms and of common commands.
pub fn of_configuration(root: &Path) -> Vec<File> {
    let file = |name: String, title: String, path: PathBuf, crumb: String| File { name, title, path, dump: None, object: None, crumb, ..File::default() };
    let own = OWN.iter().map(|((f, n), t)| file(n.to_string(), t.to_string(), root.join(format!("Ext/{f}.bsl")), t.to_string())).filter(|f| f.path.exists());
    let forms = forms(&root.join("CommonForms")).into_iter().map(|(n, p)| file(format!("ОбщаяФорма.{n}"), format!("{n}: Общая форма"), p, format!("{FORMS} › {n}")));
    let commands = folders(&root.join("CommonCommands"), "Ext/CommandModule.bsl").into_iter().map(|(n, p)| file(format!("CommonCommand.{n}"), format!("{n}: {COMMAND}"), p, format!("{COMMANDS} › {n}")));
    let services = folders(&root.join("HTTPServices"), "Ext/Module.bsl").into_iter().map(|(service, path)| file(service_module(&service), format!("{service}: {MODULE}"), path, format!("{SERVICES} › {service}")));
    own.chain(forms).chain(commands).chain(services).collect()
}

impl File {
    /// A module that others call by its name.
    pub fn common(&self) -> bool { self.object.is_none() && self.name.rsplit('/').next().is_some_and(|name| name.starts_with("ОбщийМодуль.")) }
    /// The folder of the tree for a module without an object.
    pub fn folder(&self) -> Option<&'static str> {
        [("ОбщаяФорма.", FORMS), ("CommonCommand.", COMMANDS), ("HTTPСервис.", SERVICES)].into_iter().find(|x| self.name.starts_with(x.0)).map(|x| x.1)
    }
    pub fn of_form(&self) -> bool { self.path.ends_with("Form/Module.bsl") || self.dump.as_ref().is_some_and(|p| p.ends_with("Form/Module.bsl")) }
    /// Names a form sees without a dot: its attributes. Their place in the file is known, the rest is not read.
    pub fn attributes(&self) -> Vec<Text> {
        let path = self.dump.as_ref().unwrap_or(&self.path);
        let Some(text) = path.parent().and_then(|p| std::fs::read_to_string(p.with_extension("xml")).ok()) else { return vec![] };

        text.split("<Attribute name=\"").skip(1).filter_map(|x| x.split('"').next()).map(|n| Text::from(&*n.to_lowercase())).collect()
    }
}

/// What a module is, in the language of the window: `Форма ФормаДокумента` keeps the name as it is.
pub fn said(part: &str) -> String {
    match part.split_once(' ') {
        Some(("Форма", n)) => t!("Форма {n}", n),
        Some(("Команда", n)) => t!("Команда {n}", n),
        _ => tr(part).into(),
    }
}

/// Lines of the tree for modules without an object, under the open folders.
pub fn nodes(p: &Project, open: &HashSet<String>) -> Vec<Node> {
    let files = &p.files;
    let of = |folder: Option<&'static str>| files.iter().enumerate().filter(move |(_, f)| f.object.is_none() && f.side.is_none() && !f.common() && f.folder() == folder);
    let node = |i: usize, f: &File, depth, label: &str| Node { id: f.name.clone(), depth, label: label.into(), note: String::new(), icon: if crate::form_edit::drawable(p, i) { icons::APP_WINDOW } else { icons::BRACES }, fold: None, what: if crate::form_edit::drawable(p, i) { What::Form(i) } else { What::Module(i) } };
    let mut out: Vec<Node> = of(None).map(|(i, f)| node(i, f, 0, &f.title)).collect();

    for (folder, icon) in [(FORMS, icons::TABLE_2), (COMMANDS, icons::ZAP), (SERVICES, icons::GLOBE)] {
        let n = of(Some(folder)).count();
        if n == 0 { continue }
        let on = open.contains(folder);
        out.push(Node { id: folder.into(), depth: 0, label: folder.into(), note: n.to_string(), icon, fold: Some(on), what: What::Folder });
        if on { out.extend(of(Some(folder)).map(|(i, f)| node(i, f, 1, f.title.split(": ").next().unwrap_or(&f.title)))) }
    }
    out
}
