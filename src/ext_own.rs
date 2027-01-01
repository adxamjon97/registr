//! Extensions that are written beside their configuration: folders of their own in the form of 1C. A new one, an object taken into it, a method taken into it.
use crate::change::{Draft, empty, fresh, good_name};
use crate::ext_code::{Hook, standing, stub};
use crate::meta::{child, parse, read, txt};
use std::fs;
use std::path::{Component, Path, PathBuf};

type R<T> = Result<T, String>;

/// What is known of an extension without its objects.
#[derive(Clone, Debug, PartialEq)]
pub struct Beside { pub root: PathBuf, pub name: String, pub title: String, /** Before the names of its own methods and objects. */ pub prefix: String }

/// `None`: this folder is something else.
#[must_use]
pub fn about(root: &Path) -> Option<Beside> {
    let path = root.join("Configuration.xml");
    let text = read(&path).ok()?;
    if !text.contains("<ConfigurationExtensionPurpose>") { return None }
    let tree = parse(&path, &text).ok()?;
    let properties = tree.descendants().find(|node| node.tag_name().name() == "Properties")?;
    let name = txt(properties, "Name");
    let title = child(properties, "Synonym").map(|synonym| crate::meta::words(synonym, "ru")).filter(|title| !title.is_empty()).unwrap_or_else(|| name.clone());
    let prefix = Some(txt(properties, "NamePrefix")).filter(|prefix| !prefix.is_empty()).unwrap_or_else(|| format!("{name}_"));
    Some(Beside { root: root.into(), name, title, prefix })
}

/// Extensions that stand in the folder of the configuration or beside it, one level deep: `savdo/`, `SoliqUz/`, `extensions/SoliqUz/`.
#[must_use]
pub fn beside(root: &Path) -> Vec<Beside> {
    let folders = |folder: &Path| -> Vec<PathBuf> {
        let all = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
        // a home folder may have thousands of others
        all.filter(|path| path.is_dir()).take(500).collect()
    };
    let root = root.canonicalize().unwrap_or_else(|_| root.into());
    let near = root.parent().map(folders).unwrap_or_default();
    let of_name = |path: &PathBuf| path.file_name().is_some_and(|name| matches!(name.to_string_lossy().to_lowercase().as_str(), "extensions" | "ext" | "cfe" | "exts"));
    let inner: Vec<PathBuf> = near.iter().filter(|path| of_name(path)).flat_map(|path| folders(path)).collect();
    let mut all: Vec<Beside> = near.iter().chain(&inner).filter(|path| **path != root).filter_map(|path| about(path)).collect();
    all.sort_by_key(|extension| extension.name.to_lowercase());
    all
}

/// A new extension with nothing in it, for the configuration at `root`.
pub fn create(to: &Path, root: &Path, name: &str) -> R<()> {
    good_name(name)?;
    empty(to, name)?;
    let main = read(&root.join("Configuration.xml"))?;
    let tree = parse(root, &main)?;
    let property = |tag: &str| tree.descendants().find(|node| node.tag_name().name() == "Properties").map(|node| txt(node, tag)).unwrap_or_default();
    let path = to.join("Configuration.xml");
    let text = read(&path)?;
    let mode = property("ConfigurationExtensionCompatibilityMode");
    let mut text = text
        .replacen("<Properties><Name>", "<Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>", 1)
        .replacen("</Synonym>", &format!("</Synonym><ConfigurationExtensionPurpose>Customization</ConfigurationExtensionPurpose><KeepMappingToExtendedConfigurationObjectsByIDs>true</KeepMappingToExtendedConfigurationObjectsByIDs><NamePrefix>{name}_</NamePrefix>"), 1)
        .replacen("<DataLockControlMode>Managed</DataLockControlMode>", "", 1);
    if !mode.is_empty() { text = text.replacen("Version8_3_24", &mode, 1) }
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

/// `Documents/Реализация/Ext/ObjectModule.bsl` → `Documents/Реализация.xml`.
fn owner(module: &Path) -> Option<PathBuf> {
    let mut parts = module.components().filter_map(|part| if let Component::Normal(name) = part { Some(name) } else { None });
    let (folder, name) = (parts.next()?, parts.next()?);
    if name == "Ext" { return None }
    let mut file = name.to_os_string();
    file.push(".xml");
    Some(Path::new(folder).join(file))
}

/// Whether the owner of this module was taken from the configuration. `false`: the extension has made it.
#[must_use]
pub fn is_adopted(extension: &Path, module: &Path) -> bool {
    owner(module).and_then(|file| read(&extension.join(file)).ok()).is_some_and(|text| text.contains("<ObjectBelonging>Adopted</ObjectBelonging>"))
}

/// Properties of a common module that both have to agree on.
const SAME: [&str; 8] = ["Global", "ClientManagedApplication", "Server", "ExternalConnection", "ClientOrdinaryApplication", "ServerCall", "Privileged", "ReturnValuesReuse"];

/// Takes an object of the configuration into the extension; what is there already stays as it is.
pub fn adopt(extension: &Path, root: &Path, file: &Path) -> R<()> {
    let to = extension.join(file);
    if to.exists() { return Ok(()) }
    let from = root.join(file);
    let text = read(&from)?;
    let tree = parse(&from, &text)?;
    let object = tree.root_element().children().find(|node| node.is_element()).ok_or_else(|| format!("{}: ?", from.display()))?;
    let properties = child(object, "Properties").ok_or_else(|| format!("{}: Properties", from.display()))?;
    let (tag, name, id) = (object.tag_name().name(), txt(properties, "Name"), object.attribute("uuid").unwrap_or_default());

    let mut types = String::new();
    for kind in child(object, "InternalInfo").into_iter().flat_map(|info| info.children()).filter(|node| node.tag_name().name() == "GeneratedType") {
        let of = |attribute: &str| kind.attribute(attribute).unwrap_or_default();
        types += &format!("<xr:GeneratedType name=\"{}\" category=\"{}\"><xr:TypeId>{}</xr:TypeId><xr:ValueId>{}</xr:ValueId></xr:GeneratedType>", of("name"), of("category"), fresh()?, fresh()?);
    }
    let info = if types.is_empty() { String::new() } else { format!("\t\t<InternalInfo>{types}</InternalInfo>\n") };
    let same: String = if tag == "CommonModule" { SAME.iter().map(|word| (word, txt(properties, word))).filter(|(_, value)| !value.is_empty()).map(|(word, value)| format!("<{word}>{value}</{word}>")).collect() } else { String::new() };
    let parts = if child(object, "ChildObjects").is_some() { "\t\t<ChildObjects/>\n" } else { "" };
    let head = text.find(&format!("<{tag} uuid")).map(|at| text[..at].trim_end()).unwrap_or_default();
    let body = format!("{head}\n\t<{tag} uuid=\"{}\">\n{info}\t\t<Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>{name}</Name><Comment/><ExtendedConfigurationObject>{id}</ExtendedConfigurationObject>{same}</Properties>\n{parts}\t</{tag}>\n</MetaDataObject>\n", fresh()?);

    let mut whole = Draft::open(&extension.join("Configuration.xml"))?;
    whole.insert(&[], tag, &format!("<{tag}>{name}</{tag}>"))?;
    if let Some(folder) = to.parent() { fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))? }
    fs::write(&to, body).map_err(|error| format!("{}: {error}", to.display()))?;
    // the line without its object breaks the extension, the object without its line is only not seen
    whole.save().inspect_err(|_| { let _ = fs::remove_file(&to); })
}

/// A method of an extension that stands on one of the configuration. `line`: of its heading, from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Stands { pub name: String, pub target: String, pub hook: Hook, pub line: usize }
/// All of them in a module; none of one that cannot be read.
#[must_use]
pub fn stands(text: &str) -> Vec<Stands> {
    crate::ext_code::methods(text).into_iter().flat_map(|method| {
        let (name, line) = (method.name, method.line as usize);
        method.hooks.into_iter().map(move |(hook, target)| Stands { name: name.clone(), target, hook, line })
    }).collect()
}

/// A module of an extension with a method that stands on one of the configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken { /** From the root of the extension. */ pub module: PathBuf, /** The whole text; the file is not written. */ pub text: String, /** Of the heading, from 0. */ pub line: usize, /** The method was not there before. */ pub is_new: bool }

/// Takes a method into the extension: its object comes with it. `text`: the module of the configuration as it stands now, `was`: the module of the extension.
pub fn take(extension: &Beside, root: &Path, module: &Path, (text, was): (&str, &str), method: &str, hook: Hook) -> R<Taken> {
    if module.ends_with("Form/Module.bsl") { return Err(t!("Формы пока берутся в расширение только в 1С").into()) }
    if let Some(line) = standing(was, method) { return Ok(Taken { module: module.into(), text: was.into(), line: line as usize - 1, is_new: false }) }
    let own = stub(text, method, &format!("{}{method}", extension.prefix), hook)?;
    if let Some(file) = owner(module) { adopt(&extension.root, root, &file)? }
    let before = if was.trim().is_empty() { String::new() } else { format!("{}\n\n", was.trim_end()) };
    let heading = own.lines().position(|line| !line.starts_with('&')).unwrap_or(0);
    Ok(Taken { module: module.into(), line: before.lines().count() + heading, text: format!("{before}{own}"), is_new: true })
}

/// What the configurator tells the program about extensions beside the configuration: a line for each, `+` or `-` and its folder.
pub const ASKED: &str = "REGISTR_EXTENSIONS";
#[must_use]
pub fn asked(all: impl IntoIterator<Item = (PathBuf, bool)>) -> String {
    all.into_iter().map(|(root, is_on)| format!("{}{}\n", if is_on { '+' } else { '-' }, root.display())).collect()
}

/// Makes the base run the extensions that the configurator has asked for, right from their folders. Others of the base stay as they are.
pub fn settle(root: &Path, base: &str, who: crate::users::Login, asked: &str) -> R<()> {
    let wish: Vec<(&str, bool)> = asked.lines().filter_map(|line| line.strip_prefix('+').map(|path| (path, true)).or_else(|| line.strip_prefix('-').map(|path| (path, false)))).collect();
    let place = crate::keep::place(base);
    let there = if base.contains("://") || Path::new(&*place).is_file() { crate::ext::list(&crate::db::Db::open(&place)?)? } else { vec![] };
    let differs = |(path, is_on): &(&str, bool)| *is_on != there.iter().any(|extension| extension.active && extension.link == *path);
    let wish: Vec<(&str, bool)> = wish.into_iter().filter(differs).collect();
    if wish.is_empty() { return Ok(()) }

    let i = crate::interp::Interp::open_beside(root, base, who, None)?;
    if !i.extends() { return Ok(()) }
    // those that go make place for those that come
    for (path, _) in wish.iter().filter(|(_, is_on)| !is_on) {
        for extension in i.extensions()?.iter().filter(|extension| extension.active && extension.link == *path) { i.switch_extension(&extension.id, false, extension.safe)? }
    }
    for (path, _) in wish.iter().filter(|(_, is_on)| *is_on) {
        i.add_extension(&crate::ext::Parcel::read(Path::new(path))?, path)?;
        // one that was switched off keeps this when its files are put in anew
        for extension in i.extensions()?.iter().filter(|extension| !extension.active && extension.link == *path) { i.switch_extension(&extension.id, true, extension.safe)? }
    }
    Ok(())
}
