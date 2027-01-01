//! Extensions of a configuration (`РасширенияКонфигурации`): a small configuration of its own whose objects, forms and modules are put over the main one.
//!
//! They are kept in the base, in `_extensions`, as dumps of XML. A start makes one dump of the configuration and its extensions in the cache and reads that, so nothing is slower
//! afterwards. Folders that no extension touches are links to those of the configuration. The dump is made anew when something it was made of changes.
use crate::db::{Db, Sql, R};
use crate::ext_code::{self, Note, Part};
use crate::ext_xml::Glue;
use crate::interp::{truth, Interp, Res};
use crate::jobs::given;
use crate::journal::{Level, Said};
use crate::objects::Obj;
use crate::source::{cache, plain};
use crate::value::{self, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

const TABLE: &str = "_extensions";
pub(crate) const KIND: &str = "РасширениеКонфигурации";
pub(crate) const ISSUE: &str = "ИнформацияОПроблемеПримененияРасширенияКонфигурации";
const EVENT: &str = "_$InfoBase$_.ConfigExtensionUpdate";
/// What lies in a merged dump beside it: where it comes from and what was not applied.
const ABOUT: &str = ".registr";
/// Another one after every change of the code that merges.
#[allow(long_running_const_eval)]
const STAMP: u64 = {
    const fn mix(mut h: u64, b: &[u8]) -> u64 { let mut i = 0; while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1 } h }
    mix(mix(mix(mix(0xcbf2_9ce4_8422_2325, include_bytes!("ext.rs")), include_bytes!("ext_code.rs")), include_bytes!("ext_xml.rs")), include_bytes!("parser.rs"))
};

/// Why an extension was made; in this order they are applied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Purpose { Patch, #[default] Customization, AddOn }
impl Purpose {
    const ALL: [(Self, &'static str, &'static str); 3] = [(Self::Patch, "Patch", "Исправление"), (Self::Customization, "Customization", "Адаптация"), (Self::AddOn, "AddOn", "Дополнение")];
    fn by_name(name: &str) -> Self { Self::ALL.iter().find(|p| p.1 == name || p.2 == name).map(|p| p.0).unwrap_or_default() }
    fn en(self) -> &'static str { Self::ALL[self as usize].1 }
    /// `Исправление`, `Адаптация`, `Дополнение`.
    pub fn ru(self) -> &'static str { Self::ALL[self as usize].2 }
}

/// An extension as the base has it, without its files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extension {
    pub id: String, pub name: String, pub synonym: String, pub version: String,
    pub purpose: Purpose, pub active: bool, pub safe: bool, pub pos: i64,
    pub hash: String, /** A folder that is read at each start instead of what the base keeps. */ pub link: String, pub note: String,
}

/// The table, for bases that were made before it, too.
pub(crate) fn table(c: &Db) -> String {
    let (text, blob) = if c.is_pg() { ("text COLLATE \"C\"", "bytea") } else { ("TEXT", "BLOB") };
    format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"id\" {text} PRIMARY KEY, \"name\" {text}, \"synonym\" {text}, \"version\" {text}, \"purpose\" {text}, \"active\" BIGINT, \"safe_mode\" BIGINT, \"pos\" BIGINT, \"hash\" {text}, \"data\" {blob}, \"link\" {text}, \"note\" {text});")
}

fn has(c: &Db, table: &str) -> R<bool> {
    let q = if c.is_pg() { format!("SELECT 1 WHERE to_regclass('\"{table}\"') IS NOT NULL") } else { format!("SELECT 1 FROM sqlite_master WHERE name = '{table}'") };
    Ok(!c.rows(&q, &[])?.is_empty())
}
/// All of them in the order in which they are applied.
pub(crate) fn list(c: &Db) -> R<Vec<Extension>> {
    if !has(c, TABLE)? { return Ok(vec![]) }

    let text = |v: &Sql| if let Sql::Text(s) = v { s.clone() } else { String::new() };
    let int = |v: &Sql| if let Sql::Int(n) = v { *n } else { 0 };
    let mut all: Vec<_> = c.rows(&format!("SELECT \"id\", \"name\", \"synonym\", \"version\", \"purpose\", \"active\", \"safe_mode\", \"pos\", \"hash\", \"link\", \"note\" FROM \"{TABLE}\""), &[])?
        .iter()
        .map(|r| Extension {
            id: text(&r[0]), name: text(&r[1]), synonym: text(&r[2]), version: text(&r[3]), purpose: Purpose::by_name(&text(&r[4])),
            active: int(&r[5]) != 0, safe: int(&r[6]) != 0, pos: int(&r[7]), hash: text(&r[8]), link: text(&r[9]), note: text(&r[10]),
        })
        .collect();
    in_order(&mut all);
    Ok(all)
}
fn in_order(all: &mut [Extension]) { all.sort_by(|a, b| (a.purpose, a.pos, &a.name).cmp(&(b.purpose, b.pos, &b.name))) }

fn data_of(c: &Db, id: &str) -> R<Vec<u8>> {
    match c.rows(&format!("SELECT \"data\" FROM \"{TABLE}\" WHERE \"id\" = ?1"), &[Sql::Text(id.into())])?.pop().and_then(|mut r| r.pop()) {
        Some(Sql::Blob(b)) => Ok(b),
        _ => Err("Расширение не найдено в базе".into()),
    }
}
/// Writes one; `data`: its new files.
fn put(c: &Db, x: &Extension, data: Option<&[u8]>) -> R<()> {
    let data = match data { Some(d) => d.to_vec(), None => data_of(c, &x.id).unwrap_or_default() };
    let text = |s: &String| Sql::Text(s.clone());
    c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"id\" = ?1"), &[text(&x.id)])?;
    c.run(
        &format!("INSERT INTO \"{TABLE}\"(\"id\", \"name\", \"synonym\", \"version\", \"purpose\", \"active\", \"safe_mode\", \"pos\", \"hash\", \"data\", \"link\", \"note\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"),
        &[text(&x.id), text(&x.name), text(&x.synonym), text(&x.version), Sql::Text(x.purpose.en().into()), Sql::Int(x.active.into()), Sql::Int(x.safe.into()), Sql::Int(x.pos), text(&x.hash), Sql::Blob(data), text(&x.link), text(&x.note)],
    ).map(|_| ())
}

fn fault(p: &Path) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{}: {e}", p.display()) }
/// Files of a folder by their paths inside of it.
pub(crate) fn files(root: &Path) -> R<BTreeSet<PathBuf>> {
    fn walk(root: &Path, d: &Path, out: &mut BTreeSet<PathBuf>) -> R<()> {
        for e in std::fs::read_dir(d).map_err(fault(d))? {
            let p = e.map_err(fault(d))?.path();
            if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { continue }
            if p.is_dir() { walk(root, &p, out)? } else { out.extend(p.strip_prefix(root).ok().map(Path::to_path_buf)) }
        }
        Ok(())
    }
    let mut out = BTreeSet::new();
    walk(root, root, &mut out)?;
    Ok(out)
}
fn slashed(p: &Path) -> String { p.to_string_lossy().replace('\\', "/") }
pub(crate) fn text_at(p: &Path) -> R<String> { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(fault(p)) }
/// The control sum of a configuration or an extension: two dumps with the same files have the same one. It is ours, 1C counts its own.
pub fn checksum(root: &Path) -> R<String> {
    // this file tells when things were dumped, not what they are
    let all = files(root)?.into_iter().filter(|f| f != Path::new("ConfigDumpInfo.xml"));
    hash_files(root, all)
}
fn hash_of(root: &Path) -> R<String> { hash_files(root, files(root)?) }
fn hash_files(root: &Path, all: impl IntoIterator<Item = PathBuf>) -> R<String> {
    let mut h = Sha256::new();
    for f in all {
        let b = std::fs::read(root.join(&f)).map_err(fault(&f))?;
        h.update(format!("{}\0{}\0", slashed(&f), b.len()));
        h.update(b);
    }
    Ok(value::hex(&h.finalize()))
}

/// What the dump of an extension says about itself.
fn about(dir: &Path) -> R<Extension> {
    let p = dir.join("Configuration.xml");
    let text = crate::meta::read(&p)?;
    let doc = crate::meta::parse(&p, &text)?;
    let props = doc.descendants().find(|n| n.has_tag_name((n.tag_name().namespace().unwrap_or(""), "Properties"))).ok_or_else(|| format!("{}: нет свойств", p.display()))?;
    let text = |n: &str| crate::meta::child(props, n).and_then(|c| c.text()).unwrap_or("").trim().to_string();
    let purpose = text("ConfigurationExtensionPurpose");
    if purpose.is_empty() { return Err(t!("{path}: это не расширение конфигурации", path = dir.display())) }

    // the name stands in woven modules and tells there whose code it is
    let name = text("Name");
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') { return Err(t!("{path}: у расширения неверное имя «{name}»", path = dir.display(), name)) }

    let synonym = crate::meta::child(props, "Synonym").map(|n| crate::meta::words(n, "ru")).unwrap_or_default();
    Ok(Extension { name, synonym, version: text("Version"), purpose: Purpose::by_name(&purpose), active: true, safe: true, ..Default::default() })
}
/// The folder with `Configuration.xml`: this one or the only one inside.
fn dump_in(dir: &Path) -> R<PathBuf> {
    if dir.join("Configuration.xml").is_file() { return Ok(dir.into()) }
    std::fs::read_dir(dir).map_err(fault(dir))?.flatten().map(|e| e.path()).find(|p| p.join("Configuration.xml").is_file()).ok_or_else(|| t!("{path}: нет Configuration.xml, это не выгрузка расширения", path = dir.display()))
}
/// Reads files of an extension: a dump in a folder or an archive ZIP of one, or a file .cfe, which `edtconv` reads.
fn dump(from: &Path) -> R<PathBuf> {
    if from.is_dir() { return dump_in(from).map(|p| p.canonicalize().map(plain).unwrap_or(p)) }
    dump_bytes(&std::fs::read(from).map_err(fault(from))?)
}
fn dump_bytes(b: &[u8]) -> R<PathBuf> {
    if b.starts_with(b"PK") { return unpacked(&value::hex(&Sha256::digest(b)), || Ok(b.to_vec())).and_then(|d| dump_in(&d)) }
    dump_in(&crate::source::extension(b)?)
}

/// An extension read from a file and packed for a base. No base is needed for it, so another thread may do it.
pub struct Parcel { pub new: Extension, data: Vec<u8> }
impl Parcel {
    fn of(dir: &Path) -> R<Self> { Ok(Self { new: Extension { hash: hash_of(dir)?, ..about(dir)? }, data: packed(dir)? }) }
    /// A file .cfe, an archive ZIP of a dump or a folder with one.
    pub fn read(from: &Path) -> R<Self> { Self::of(&dump(from)?) }
}

fn draft(p: &Path) -> PathBuf {
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    p.with_file_name(format!("{}.new-{}-{time}", p.file_name().unwrap_or_default().to_string_lossy(), std::process::id()))
}
/// A folder is ready when it has its name: many programs may make it at once.
fn settle(new: &Path, to: &Path) -> R<()> {
    let r = std::fs::rename(new, to).or_else(|e| if to.is_dir() { Ok(()) } else { Err(e) }).map_err(fault(to));
    let _ = std::fs::remove_dir_all(new);
    r
}
fn packed(dir: &Path) -> R<Vec<u8>> {
    let f = std::env::temp_dir().join(format!("registr-ext-{}.zip", crate::release::random_hex(8)?));
    let r = crate::zip::pack(dir, &f).and_then(|_| std::fs::read(&f).map_err(fault(&f)));
    let _ = std::fs::remove_file(&f);
    r
}
fn own_place(hash: &str) -> PathBuf { cache().join("ext/src").join(&hash[..hash.len().min(32)]) }
/// The files of an extension out of the base: once for the same content.
fn unpacked(hash: &str, data: impl FnOnce() -> R<Vec<u8>>) -> R<PathBuf> {
    let own = own_place(hash);
    if own.is_dir() { return Ok(own) }

    let new = draft(&own);
    std::fs::create_dir_all(&new).map_err(fault(&new))?;
    let f = std::env::temp_dir().join(format!("registr-ext-{}.zip", crate::release::random_hex(8)?));
    let r = data().and_then(|d| std::fs::write(&f, d).map_err(fault(&f))).and_then(|_| crate::zip::unpack(&f, &new, 1 << 31, 200_000));
    let _ = std::fs::remove_file(&f);
    if let Err(x) = r { let _ = std::fs::remove_dir_all(&new); return Err(x) }
    settle(&new, &own).map(|_| own)
}

/// An extension with its files.
#[derive(Clone, Debug)]
struct Layer { name: String, hash: String, dir: PathBuf }
impl Layer {
    /// `data`: its files as the base keeps them; not asked for when they are unpacked already.
    fn of(x: &Extension, data: impl FnOnce() -> R<Vec<u8>>) -> R<Self> {
        let r = if x.link.is_empty() { unpacked(&x.hash, data).map(|dir| (x.hash.clone(), dir)) } else { dump_in(Path::new(&x.link)).and_then(|dir| Ok((hash_of(&dir)?, dir))) };
        r.map(|(hash, dir)| Self { name: x.name.clone(), hash, dir }).map_err(|e| format!("Расширение «{}»: {e}", x.name))
    }
}
fn layers(c: &Db, all: &[Extension]) -> R<Vec<Layer>> {
    all.iter().filter(|x| x.active).map(|x| Layer::of(x, || data_of(c, &x.id))).collect()
}

/// Extensions that would work after a change, taken out of the base: whether the configuration loads with them. It takes seconds for a big one and needs no base, so another thread may do it.
pub struct Trial { root: PathBuf, /** The one that is added or turned on. */ name: String, all: Vec<(Extension, Vec<u8>)> }
/// What [`Trial::run`] has proved: names, hashes and folders of the extensions in their order.
#[derive(Clone, Debug, PartialEq)]
pub struct Proof(Vec<[String; 3]>);
impl Trial {
    fn mark(&self) -> Proof { Proof(self.all.iter().map(|(x, _)| [x.name.clone(), x.hash.clone(), x.link.clone()]).collect()) }
    /// Whether this is what was proved: somebody may have changed the extensions meanwhile.
    pub fn is(&self, p: &Proof) -> bool { self.mark() == *p }
    /// Does all that the next start would do with the files.
    pub fn run(self) -> R<Proof> {
        let mark = self.mark();
        let layers: R<Vec<_>> = self.all.into_iter().map(|(x, data)| Layer::of(&x, || Ok(data))).collect();
        layers
            .and_then(|l| merged(&self.root, &l))
            .and_then(|to| crate::meta::load(&to).map_err(|e| e.replace(&format!("{}{}", to.display(), std::path::MAIN_SEPARATOR), "")))
            .map_err(|x| t!("Расширение «{name}» не подключено, с ним конфигурация не загружается: {x}", name = self.name, x))?;
        Ok(mark)
    }
}

/// The folder of an extension; `data`: its files as the base keeps them.
pub(crate) fn folder(x: &Extension, data: &[u8]) -> R<PathBuf> { if x.link.is_empty() { unpacked(&x.hash, || Ok(data.to_vec())) } else { dump_in(Path::new(&x.link)) } }
/// What does not fit the configuration of those that are active.
pub(crate) fn misfits<'a>(root: &Path, all: impl Iterator<Item = (&'a Extension, &'a PathBuf)>) -> Vec<Note> {
    let on: Vec<_> = all.filter(|x| x.0.active).map(|(x, dir)| Layer { name: x.name.clone(), hash: x.hash.clone(), dir: dir.clone() }).collect();
    plan(root, &on).map(|p| p.notes).unwrap_or_else(|e| on.first().map(|l| Note { who: l.name.clone(), text: e }).into_iter().collect())
}

/// What of the extension in `dir` does not fit the configuration in `root`, in words.
pub(crate) fn fits(root: &Path, dir: &Path) -> R<Vec<String>> {
    let own = Layer { name: about(dir)?.name, hash: String::new(), dir: dir.into() };
    let all = plan(root, &[own])?.notes;
    Ok(all.into_iter().map(|n| format!("{}: {}", n.who, n.text)).collect())
}
/// Files that are not those of the configuration, and what was not applied.
#[derive(Default)]
struct Plan { files: BTreeMap<PathBuf, Vec<u8>>, notes: Vec<Note>, /** Full names of objects and parts that extensions have brought, and whose they are. */ own: Vec<(String, String)>, /** Modules that are of one extension from the first line to the last. */ code: Vec<(String, String)> }

/// The description of an object: its word, whether it is taken from the configuration.
pub(crate) fn described(text: &str) -> Option<(String, bool)> {
    let doc = roxmltree::Document::parse(text).ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "MetaDataObject" { return None }
    let object = root.children().find(|c| c.is_element())?;
    let belongs = crate::meta::child(object, "Properties").and_then(|p| crate::meta::child(p, "ObjectBelonging")).and_then(|b| b.text());
    Some((object.tag_name().name().to_string(), belongs == Some("Adopted")))
}

/// The full name of the object that a file of a dump describes: `Документ.Продажа.Форма.Список`.
pub(crate) fn full_name(rel: &Path) -> Option<String> {
    let words: Vec<_> = rel.with_extension("").iter().map(|w| w.to_string_lossy().into_owned()).collect();
    let word = |folder: &str, first: bool| -> Option<&'static str> {
        if first { return crate::meta::Kind::ALL.iter().find(|k| k.folder() == folder).map(|k| k.ru()).or_else(|| crate::metadata::OTHERS.iter().find(|o| o.0 == folder).map(|o| o.1)) }
        crate::metadata::PARTS.iter().find(|p| p.1 == folder.trim_end_matches('s')).map(|p| p.0)
    };
    words.chunks(2).enumerate().map(|(n, pair)| Some(format!("{}.{}", word(&pair[0], n == 0)?, pair.get(1)?))).collect::<Option<Vec<_>>>().map(|v| v.join("."))
}

/// Puts the files of the extensions over those of the configuration, one extension after another.
fn plan(root: &Path, all: &[Layer]) -> R<Plan> {
    struct Module { layer: usize, text: String, glue: Vec<Glue> }
    let mut out = Plan::default();
    let mut modules: BTreeMap<PathBuf, Vec<Module>> = BTreeMap::new();

    for (n, layer) in all.iter().enumerate() {
        let mut say = |rel: &Path, text: &str| {
            let place = slashed(rel);
            let place = place.split("/Ext/").next().unwrap_or("").trim_end_matches(".xml");
            out.notes.push(Note { who: layer.name.clone(), text: format!("{place}: {text}") });
        };
        let own = files(&layer.dir)?;
        // objects that cannot be joined go with all they have; `lists`: their lines in the descriptions they are named in
        let (mut skip, mut lists): (Vec<PathBuf>, HashMap<PathBuf, Vec<String>>) = Default::default();
        for rel in own.iter().filter(|r| r.extension().is_some_and(|e| e == "xml") && !r.iter().any(|p| p == "Ext") && r.as_os_str() != "Configuration.xml") {
            if skip.iter().any(|s| rel.starts_with(s)) { continue }
            let Some((tag, adopted)) = described(text_at(&layer.dir.join(rel))?.trim_start_matches('\u{feff}')) else { continue };
            let there = out.files.contains_key(rel) || root.join(rel).is_file();
            if !adopted && !there { out.own.extend(full_name(rel).map(|n| (n, layer.name.clone()))) }
            if adopted == there { continue }
            say(rel, if adopted { "в конфигурации нет такого объекта, расширение к нему не применено" } else { "такой объект уже есть, объект расширения не добавлен" });
            let name = rel.file_stem().unwrap_or_default().to_string_lossy();
            let up = rel.parent().and_then(Path::parent).filter(|p| !p.as_os_str().is_empty()).map_or("Configuration.xml".into(), |p| p.with_extension("xml"));
            lists.entry(up).or_default().push(format!("<{tag}>{name}</{tag}>"));
            skip.push(rel.with_extension(""));
        }

        for rel in &own {
            if rel.as_os_str() == "ConfigDumpInfo.xml" || skip.iter().any(|s| rel.starts_with(s) || rel.with_extension("") == *s) { continue }
            let from = layer.dir.join(rel);
            if rel.extension().is_some_and(|e| e == "bsl") {
                let list = modules.entry(rel.clone()).or_default();
                match list.iter_mut().find(|m| m.layer == n) { Some(m) => m.text = text_at(&from)?, None => list.push(Module { layer: n, text: text_at(&from)?, glue: vec![] }) }
                continue;
            }
            let base = match out.files.get(rel) { Some(b) => Some(String::from_utf8_lossy(b).into_owned()), None if rel.extension().is_some_and(|e| e == "xml") => root.join(rel).is_file().then(|| text_at(&root.join(rel))).transpose()?, None => None };
            let Some(base) = base.filter(|_| rel.extension().is_some_and(|e| e == "xml")) else {
                // a configuration without its own list of objects has no use for that of an extension
                if rel.as_os_str() != "Configuration.xml" { out.files.insert(rel.clone(), std::fs::read(&from).map_err(fault(&from))?); }
                continue;
            };
            let mut text = text_at(&from)?;
            for line in lists.get(rel).into_iter().flatten() { text = text.replace(line, "") }
            match crate::ext_xml::merge(rel, &base, &text, &layer.name) {
                Ok(m) => {
                    m.notes.iter().for_each(|t| say(rel, t));
                    out.own.extend(full_name(rel).into_iter().flat_map(|n| m.added.iter().map(move |a| (format!("{n}.{a}"), layer.name.clone()))));
                    if !m.glue.is_empty() {
                        let list = modules.entry(rel.with_extension("").join("Module.bsl")).or_default();
                        match list.iter_mut().find(|m| m.layer == n) { Some(x) => x.glue = m.glue, None => list.push(Module { layer: n, text: String::new(), glue: m.glue }) }
                    }
                    if m.text != base { out.files.insert(rel.clone(), m.text.into_bytes()); }
                }
                Err(x) => say(rel, &x),
            }
        }
    }

    for (rel, list) in modules {
        let base = Some(root.join(&rel)).filter(|p| p.is_file()).map(|p| text_at(&p)).transpose()?;
        // a module of an object of the extension itself
        if let (None, [one]) = (&base, &list[..]) { if one.glue.is_empty() && !ext_code::hooked(&one.text) { out.code.push((slashed(&rel), all[one.layer].name.clone())); out.files.insert(rel, one.text.clone().into_bytes()); continue } }
        let parts: Vec<_> = list.iter().map(|m| Part { who: &all[m.layer].name, text: &m.text, glue: &m.glue }).collect();
        let w = ext_code::weave(base.as_deref().unwrap_or(""), &parts);
        let place = slashed(&rel);
        let place = place.split("/Ext/").next().unwrap_or("");
        out.notes.extend(w.notes.into_iter().map(|n| Note { text: format!("{place}: {}", n.text), ..n }));
        out.files.insert(rel, w.text.into_bytes());
    }
    Ok(out)
}

#[cfg(unix)]
fn symlink(from: &Path, to: &Path) -> std::io::Result<()> { std::os::unix::fs::symlink(from, to) }
#[cfg(windows)]
fn symlink(from: &Path, to: &Path) -> std::io::Result<()> {
    // Windows does not follow a link with the slashes of others
    let from: PathBuf = from.components().collect();
    if from.is_dir() { std::os::windows::fs::symlink_dir(&from, to) } else { std::os::windows::fs::symlink_file(&from, to) }
}
#[cfg(not(any(unix, windows)))]
fn symlink(_: &Path, _: &Path) -> std::io::Result<()> { Err(std::io::ErrorKind::Unsupported.into()) }

/// Whether links may be made: Windows lets not everybody do it.
fn links() -> bool {
    static CAN: OnceLock<bool> = OnceLock::new();
    *CAN.get_or_init(|| {
        if cfg!(unix) { return true }
        let at = draft(&cache().join("ext/link"));
        // a system may make a link and not follow it
        let y = at.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok() && symlink(d, &at).is_ok() && std::fs::read_dir(&at).is_ok_and(|mut l| l.next().is_some()));
        let _ = std::fs::remove_dir(&at);
        y
    })
}
/// A file or a folder of the configuration at another place: a link, or each file by itself.
fn bring(from: &Path, to: &Path) -> R<()> {
    if links() && symlink(from, to).is_ok() { return Ok(()) }
    if !from.is_dir() { return std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ())).map_err(fault(to)) }
    std::fs::create_dir_all(to).map_err(fault(to))?;
    std::fs::read_dir(from).map_err(fault(from))?.flatten().try_for_each(|e| bring(&e.path(), &to.join(e.file_name())))
}
/// Folders with files of the extensions, the root (an empty path) too.
fn touched<'a>(all: impl Iterator<Item = &'a PathBuf>) -> BTreeSet<PathBuf> { all.flat_map(|f| f.ancestors().skip(1)).map(Path::to_path_buf).chain([PathBuf::new()]).collect() }
fn build(root: &Path, p: &Plan, to: &Path) -> R<()> {
    let real = touched(p.files.keys());
    for d in &real {
        let (from, at) = (root.join(d), to.join(d));
        std::fs::create_dir_all(&at).map_err(fault(&at))?;
        if !from.is_dir() { continue }
        for e in std::fs::read_dir(&from).map_err(fault(&from))?.flatten() {
            let rel = d.join(e.file_name());
            if p.files.contains_key(&rel) || real.contains(&rel) || e.file_name().to_string_lossy().starts_with('.') { continue }
            bring(&e.path(), &to.join(&rel))?;
        }
    }
    p.files.iter().try_for_each(|(rel, b)| std::fs::write(to.join(rel), b).map_err(fault(rel)))
}

/// All that the merged dump is made of, as one number.
fn key(root: &Path, all: &[Layer]) -> R<String> {
    let mut h = Sha256::new();
    h.update(STAMP.to_le_bytes());
    h.update(root.to_string_lossy().as_bytes());
    fn stamp(h: &mut Sha256, p: &Path) {
        let m = p.metadata().ok().map(|m| (m.is_dir(), if m.is_dir() { 0 } else { m.len() }, if m.is_dir() { None } else { m.modified().ok() }));
        h.update(format!("{m:?}\0"));
    }
    let mut over = BTreeSet::new();
    for l in all {
        h.update(format!("{}\0{}\0", l.name, l.hash));
        over.extend(files(&l.dir)?);
    }
    for f in &over { stamp(&mut h, &root.join(f)) }
    // what lies beside is linked by its name
    for d in touched(over.iter()) {
        let mut names: Vec<_> = std::fs::read_dir(root.join(d)).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
        names.sort();
        names.iter().for_each(|n| { h.update(n.as_encoded_bytes()); h.update([0]) });
    }
    // files that are not links do not follow the configuration by themselves
    if !links() { for f in files(root)? { h.update(f.as_os_str().as_encoded_bytes()); stamp(&mut h, &root.join(&f)) } }
    Ok(value::hex(&h.finalize()[..12]))
}

/// How a configuration that is read was put together.
#[derive(Debug)]
pub struct Applied { /** The configuration itself, without the extensions. */ pub origin: PathBuf, pub notes: Vec<Note>, /** Names of the extensions. */ pub names: Vec<String>, /** Full names of what they have brought, and the extension of each. */ pub own: HashMap<String, String>, /** Modules that are of one extension from the first line to the last: the path in lower case. */ pub(crate) code: HashMap<String, String>, /** Extensions without the safe mode; the files do not know it, the base says it. */ pub(crate) free: HashSet<String>, #[allow(dead_code)] /** While somebody holds it, the dump is not removed. */ hold: Option<std::fs::File> }

/// `None`: this is a configuration as it is.
pub(crate) fn applied(root: &Path) -> Option<Applied> {
    let about = root.join(ABOUT);
    let origin = std::fs::read_to_string(about.join("origin")).ok()?;
    let read = |n: &str| std::fs::read_to_string(about.join(n)).unwrap_or_default();
    let hold = std::fs::OpenOptions::new().write(true).open(about.join("used")).ok();
    if let Some(f) = &hold { let _ = f.set_modified(SystemTime::now()); let _ = f.lock_shared(); }
    let notes = read("notes").lines().filter_map(|l| l.split_once('\t')).map(|(who, text)| Note { who: who.into(), text: text.into() }).collect();
    let owners = |n: &str| -> HashMap<String, String> { read(n).lines().filter_map(|l| l.split_once('\t')).map(|(who, name)| (name.into(), who.into())).collect() };
    let code = owners("code").into_iter().map(|(rel, who)| (rel.to_lowercase(), who)).collect();
    Some(Applied { origin: origin.into(), notes, own: owners("own"), code, free: HashSet::new(), names: read("names").lines().map(String::from).collect(), hold })
}

/// The dump of the configuration with these extensions, made now or before.
fn merged(root: &Path, all: &[Layer]) -> R<PathBuf> {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let own = format!("{name}-{}", value::hex(&Sha256::digest(root.to_string_lossy().as_bytes())[..6]));
    let to = cache().join("ext").join(format!("{own}-{}", key(root, all)?));
    if to.is_dir() { return Ok(to) }

    let p = plan(root, all)?;
    let new = draft(&to);
    let make = || -> R<()> {
        build(root, &p, &new)?;
        let about = new.join(ABOUT);
        std::fs::create_dir_all(&about).map_err(fault(&about))?;
        let line = |t: &str| t.split(['\n', '\r', '\t']).collect::<Vec<_>>().join(" ");
        let notes: String = p.notes.iter().map(|n| format!("{}\t{}\n", line(&n.who), line(&n.text))).collect();
        let names: String = all.iter().map(|l| format!("{}\n", l.name)).collect();
        let owners = |l: &[(String, String)]| -> String { l.iter().map(|(name, who)| format!("{}\t{}\n", line(who), line(name))).collect() };
        [("origin", root.to_string_lossy().into_owned()), ("notes", notes), ("names", names), ("own", owners(&p.own)), ("code", owners(&p.code)), ("used", String::new())].into_iter().try_for_each(|(n, t)| std::fs::write(about.join(n), t).map_err(fault(&about)))
    };
    if let Err(x) = make() { let _ = std::fs::remove_dir_all(&new); return Err(x) }
    settle(&new, &to)?;
    tidy(&own, &to);
    Ok(to)
}
/// Removes older dumps of the same configuration that nobody works with; the newest stay, for other bases may need them.
fn tidy(own: &str, now: &Path) {
    const KEPT: usize = 4;
    let hour = Duration::from_secs(3600);
    let Some(dir) = now.parent() else { return };
    let age = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default();
    let mut old: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name().to_string_lossy().strip_prefix(own).is_some_and(|r| r.starts_with('-')))
        .map(|e| e.path())
        .filter(|p| p != now)
        .map(|p| (age(&p.join(ABOUT).join("used")).max(if p.join(ABOUT).is_dir() { Duration::ZERO } else { age(&p) }), p))
        .collect();
    old.sort();
    for (age, p) in old.into_iter().skip(KEPT - 1).filter(|x| x.0 > hour) {
        let free = match std::fs::File::open(p.join(ABOUT).join("used")) { Ok(f) => f.try_lock().is_ok(), Err(_) => age > 24 * hour };
        // links inside are removed, not what they lead to
        if free { let _ = std::fs::remove_dir_all(&p); }
    }
}

/// The configuration for a base: with the extensions that are active in it.
pub(crate) fn config(root: &Path, c: &Db) -> R<crate::meta::Config> {
    let origin = applied(root).map(|a| a.origin);
    let root = origin.as_deref().unwrap_or(root);
    let all = list(c)?;
    if !all.iter().any(|x| x.active) { return crate::meta::load(root) }

    let whole = root.canonicalize().map(plain).map_err(fault(root))?;
    let hint = |x: String| format!("{x}\nРасширения этой базы: registr ext <конфигурация> <база> list, выключить: … off <имя>");
    let mut cfg = layers(c, &all).and_then(|l| crate::meta::load(&merged(&whole, &l)?)).map_err(hint)?;
    if let Some(a) = cfg.extended.as_mut().and_then(Arc::get_mut) { a.free = all.into_iter().filter(|x| x.active && !x.safe).map(|x| x.name).collect() }
    Ok(cfg)
}

/// Russian names of the properties of an extension and of what is said about it.
pub(crate) fn prop_ru(low: &str) -> &str {
    match low {
        "name" => "имя", "synonym" => "синоним", "version" => "версия", "active" => "активно", "safemode" => "безопасныйрежим", "purpose" => "назначение", "uuid" => "уникальныйидентификатор", "hashsum" => "хешсумма",
        "usedindistributedinfobase" => "используетсявраспределеннойинформационнойбазе", "unsafeactionprotection" => "защитаотопасныхдействий", "scope" => "областьдействия",
        "extension" => "расширение", "severity" => "важность", "description" => "описание",
        ru => ru,
    }
}
/// A value of an extension for modules.
fn shown(x: &Extension) -> Res {
    let id = crate::meta::uuid(&x.id).map_or(Value::Undefined, |id| value::uuid(&id));
    let hash: Vec<u8> = (0..x.hash.len() / 2).filter_map(|i| u8::from_str_radix(&x.hash[2 * i..2 * i + 2], 16).ok()).collect();
    crate::builtins::props(KIND, vec![
        ("Имя", Value::str(&x.name)), ("Синоним", Value::str(&x.synonym)), ("Версия", Value::str(&x.version)), ("Активно", Value::Bool(x.active)), ("БезопасныйРежим", Value::Bool(x.safe)),
        ("Назначение", Value::Sys("НазначениеРасширенияКонфигурации".into(), x.purpose.ru().into())), ("УникальныйИдентификатор", id), ("ХешСумма", Value::obj(Obj::Bytes(Rc::new(hash)))),
        // the main roles of an extension are given to nobody by themselves
        ("ИспользоватьОсновныеРолиДляВсехПользователей", Value::Bool(false)),
        ("ИспользуетсяВРаспределеннойИнформационнойБазе", Value::Bool(false)), ("ГлавныйУзел", Value::Undefined), ("ЗащитаОтОпасныхДействий", Value::Undefined), ("ОбластьДействия", Value::Sys("ОбластьДействияРасширенияКонфигурации".into(), "ИнформационнаяБаза".into())),
    ])
}
fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }
fn new_id() -> R<String> { crate::change::fresh() }

impl Interp {
    fn may_extend(&self) -> Res<()> {
        if self.safe() { return Err(crate::allow::UNSAFE.into()) }
        if self.can_named("configurationextensionsadministration", "configuration.") { return Ok(()) }
        self.admin()
    }
    /// The extensions of the base in the order in which they are applied.
    pub fn extensions(&self) -> R<Vec<Extension>> { list(&self.db) }
    /// The extension as it is to be written, with its new files and its place, but for the number of a new one.
    fn draw_extension(&self, x: &mut Extension, from: Option<&Parcel>) -> R<()> {
        if let Some(Parcel { new, .. }) = from { (x.name, x.synonym, x.version, x.purpose, x.hash) = (new.name.clone(), new.synonym.clone(), new.version.clone(), new.purpose, new.hash.clone()) }
        let all = self.extensions()?;
        if all.iter().any(|o| o.id != x.id && o.name.to_lowercase() == x.name.to_lowercase()) { return Err(t!("Расширение «{name}» уже есть", name = x.name)) }
        if x.id.is_empty() { x.pos = all.iter().map(|o| o.pos).max().unwrap_or(0) + 1 }
        Ok(())
    }
    /// What has to be proved before a drawn one is written; `None`: nothing new comes to work.
    fn trial(&self, x: &Extension, from: Option<&Parcel>) -> R<Option<Trial>> {
        let mut all = self.extensions()?;
        let old = all.iter().position(|o| o.id == x.id);
        if !x.active || from.is_none() && old.is_some_and(|k| all[k].active) { return Ok(None) }

        match old { Some(k) => all[k] = x.clone(), None => all.push(x.clone()) }
        in_order(&mut all);
        self.trial_of(&x.name, all, |o| from.filter(|_| o.id == x.id)).map(Some)
    }
    /// `new`: the files that the base does not have yet.
    fn trial_of<'a>(&self, name: &str, all: Vec<Extension>, new: impl Fn(&Extension) -> Option<&'a Parcel>) -> R<Trial> {
        let all = all.into_iter().filter(|x| x.active).map(|x| {
            let data = match new(&x) { Some(p) => p.data.clone(), None => self.data_for(&x)? };
            Ok((x, data))
        }).collect::<R<_>>()?;
        Ok(Trial { root: self.whole()?, name: name.into(), all })
    }
    /// The configuration without its extensions.
    fn whole(&self) -> R<PathBuf> { self.cfg.origin.canonicalize().map(plain).map_err(fault(&self.cfg.origin)) }
    /// `ПолучитьКонтрольнуюСуммуКонфигурации`: of the configuration without its extensions; with a name or an extension itself, of that one.
    pub(crate) fn checksum(&self, extension: Option<&Value>) -> Res {
        let Some(v) = extension else { return Ok(Value::str(&checksum(&self.whole()?)?)) };
        let name = match v { Value::Str(s) => s.to_string(), v => { let n = self.get(v, "имя")?; self.text(&n)? } };
        let low = name.to_lowercase();
        let x = self.extensions()?.into_iter().find(|x| x.name.to_lowercase() == low).ok_or_else(|| t!("Расширения «{name}» нет в этой базе", name = name))?;

        let dir = if x.link.is_empty() { unpacked(&x.hash, || self.data_for(&x))? } else { dump_in(Path::new(&x.link))? };
        Ok(Value::str(&checksum(&dir)?))
    }
    /// What was unpacked once is not read out of the base.
    fn data_for(&self, x: &Extension) -> R<Vec<u8>> { if x.link.is_empty() && !own_place(&x.hash).is_dir() { data_of(&self.db, &x.id) } else { Ok(vec![]) } }
    /// Writes an extension: one with the same number is replaced. It works from the next start; one the configuration does not load with is refused. `proof`: this was looked at already.
    fn keep_extension(&self, x: &mut Extension, from: Option<&Parcel>, proof: Option<&Proof>) -> R<()> {
        self.draw_extension(x, from)?;
        if let Some(t) = self.trial(x, from)?.filter(|t| !proof.is_some_and(|p| t.is(p))) { t.run()?; }
        if x.id.is_empty() { x.id = new_id()? }
        self.db.atomic(|| put(&self.db, x, from.map(|p| &p.data[..])))?;
        self.journal_note(EVENT, x.name.clone(), if x.active { x.version.clone() } else { format!("{} выключено", x.version).trim().into() });
        Ok(())
    }
    /// Whether this user may add, change and remove extensions.
    pub fn extends(&self) -> bool { self.may_extend().is_ok() }
    /// Adds an extension or puts new files into the one with the same name. `link`: a folder to read at each start. Gives the version that was there.
    pub fn add_extension(&self, p: &Parcel, link: &str) -> R<Option<String>> { self.add_proved(p, link, None) }
    /// The same with what [`Interp::add_trial`] has given in another thread.
    pub fn add_proved(&self, p: &Parcel, link: &str, proof: Option<&Proof>) -> R<Option<String>> {
        let (mut x, was) = self.extension_for(p, link)?;
        self.keep_extension(&mut x, Some(p), proof).map(|_| was)
    }
    /// What has to be proved before `p` is added; `None`: nothing, for it would be turned off.
    pub fn add_trial(&self, p: &Parcel, link: &str) -> R<Option<Trial>> {
        let mut x = self.extension_for(p, link)?.0;
        self.draw_extension(&mut x, Some(p))?;
        self.trial(&x, Some(p))
    }
    /// The one that new files go into, and the version it had.
    fn extension_for(&self, p: &Parcel, link: &str) -> R<(Extension, Option<String>)> {
        self.may_extend().map_err(|x| x.to_string())?;
        let old = self.extensions()?.into_iter().find(|x| x.name.to_lowercase() == p.new.name.to_lowercase());
        let was = old.as_ref().map(|x| x.version.clone());
        Ok((Extension { link: link.into(), ..old.unwrap_or_else(|| p.new.clone()) }, was))
    }
    /// Turns an extension or its safe mode on or off, from the next start.
    pub fn switch_extension(&self, id: &str, active: bool, safe: bool) -> R<()> { self.switch_proved(id, active, safe, None) }
    /// The same with what [`Interp::on_trial`] has given in another thread.
    pub fn switch_proved(&self, id: &str, active: bool, safe: bool, proof: Option<&Proof>) -> R<()> {
        self.may_extend().map_err(|x| x.to_string())?;
        let mut x = Extension { active, safe, ..self.extension(id)? };
        self.keep_extension(&mut x, None, proof)
    }
    /// What has to be proved before an extension is turned on; `None`: it is on.
    pub fn on_trial(&self, id: &str) -> R<Option<Trial>> {
        self.may_extend().map_err(|x| x.to_string())?;
        self.trial(&Extension { active: true, ..self.extension(id)? }, None)
    }
    pub fn remove_extension(&self, id: &str) -> R<()> { self.may_extend().map_err(|x| x.to_string())?; self.drop_extension(&self.extension(id)?) }
    fn extension(&self, id: &str) -> R<Extension> { self.extensions()?.into_iter().find(|x| x.id == id).ok_or_else(|| t!("Расширения уже нет в базе").into()) }
    /// The files of an extension: a ZIP with its dump in XML, for Registr does not write .cfe. The work is left to the caller, who may do it in another thread.
    pub fn extension_file(&self, id: &str) -> R<impl FnOnce() -> R<Vec<u8>> + Send + 'static> {
        self.may_extend().map_err(|x| x.to_string())?;
        let x = self.extension(id)?;
        let data = if x.link.is_empty() { Some(data_of(&self.db, id)?) } else { None };
        Ok(move || match data { Some(d) => Ok(d), None => packed(&dump_in(Path::new(&x.link))?) })
    }
    /// All of them with their files, for [`crate::ext_says::Review::run`] in another thread.
    pub fn extensions_review(&self) -> R<crate::ext_says::Review> {
        self.may_extend().map_err(|x| x.to_string())?;
        let all = self.extensions()?.into_iter().map(|x| self.data_for(&x).map(|data| (x, data))).collect::<R<_>>()?;
        Ok(crate::ext_says::Review { root: self.whole()?, all })
    }
    fn drop_extension(&self, x: &Extension) -> R<()> {
        self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"id\" = ?1"), &[Sql::Text(x.id.clone())])?;
        self.journal_note(EVENT, x.name.clone(), "Удалено".into());
        Ok(())
    }
    /// The extension that has brought this object or part of one: `Метаданные.….РасширениеКонфигурации()`. Undefined for all that the configuration itself has.
    pub(crate) fn brought_by(&self, path: &str) -> Res {
        let Some(a) = &self.cfg.extended else { return Ok(Value::Undefined) };
        // a part of a new object is new as well
        let names = std::iter::successors(Some(path), |p| p.rsplit_once('.').and_then(|p| p.0.rsplit_once('.')).map(|p| p.0).filter(|p| p.contains('.')).map(|p| &path[..p.len()]));
        let Some(who) = names.filter_map(|n| a.own.get(n)).next() else { return Ok(Value::Undefined) };
        self.extensions()?.iter().find(|x| x.name == *who).map_or(Ok(Value::Undefined), shown)
    }
    /// What would not be applied with these extensions.
    fn check_extensions(&self, all: &[Layer]) -> R<Vec<Note>> {
        plan(&self.whole()?, all).map(|p| p.notes)
    }
    /// Tells the journal what was not applied: once in this program for a base and its configuration.
    pub(crate) fn tell_extensions(&self) {
        static TOLD: Mutex<Option<HashSet<(String, PathBuf)>>> = Mutex::new(None);
        let Some(a) = self.cfg.extended.as_ref().filter(|a| !a.notes.is_empty()) else { return };
        let what = (self.jobs.file().unwrap_or("").to_string(), self.cfg.root.clone());
        if !TOLD.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default().insert(what) { return }
        a.notes.iter().for_each(|n| self.journal_say(Level::Warning, Said { event: "_$Session$_.ConfigExtensionApplyError".into(), text: n.who.clone(), comment: n.text.clone(), ..Default::default() }, false));
    }

    fn issues(&self, notes: &[Note]) -> Res {
        let all = self.extensions()?;
        notes.iter().map(|n| {
            let who = all.iter().find(|x| x.name == n.who).map_or(Ok(Value::Undefined), shown)?;
            crate::builtins::props(ISSUE, vec![("Расширение", who), ("Важность", Value::Sys("ВажностьПроблемыПримененияРасширенияКонфигурации".into(), "Предупреждение".into())), ("Описание", Value::str(&n.text))])
        }).collect::<Res<Vec<_>>>().map(array)
    }
    /// Methods of `РасширенияКонфигурации`.
    pub(crate) fn extensions_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let here = |n: &str| self.cfg.extended.as_ref().is_some_and(|a| a.names.iter().any(|x| x == n));
        Ok(Some(match low {
            "создать" | "create" => shown(&Extension { active: true, safe: true, ..Default::default() })?,
            "получить" | "get" => {
                let source = match given(a, 1) { Some(Value::Sys(_, v)) => v.to_string(), _ => String::new() };
                let filter = |ru: &str, en: &str| given(a, 0).filter(|v| matches!(v, Value::Obj(_))).and_then(|v| self.get(v, ru).or_else(|_| self.get(v, en)).ok());
                let (name, id) = (filter("имя", "name"), filter("уникальныйидентификатор", "uuid"));
                let mut out = vec![];
                for x in self.extensions()? {
                    let fits = match &*source { "СеансАктивные" => here(&x.name), "СеансОтключенные" => !here(&x.name), _ => true };
                    let named = name.as_ref().is_none_or(|n| n.text().to_lowercase() == x.name.to_lowercase()) && id.as_ref().is_none_or(|i| i.text() == x.id);
                    if fits && named { out.push(shown(&x)?) }
                }
                array(out)
            }
            x if x.starts_with("получитьинформациюопроблемах") || x == "getsessionapplicationissuesinformation" => self.issues(self.cfg.extended.as_ref().map_or(&[], |a| &a.notes))?,
            x if x.starts_with("проверитьвозможностьприменения") || matches!(x, "checkcanapplyall" | "checkcanapply") => { let l = layers(&self.db, &self.extensions()?)?; self.issues(&self.check_extensions(&l)?)? }
            _ => return Ok(None),
        }))
    }
    /// Methods of `РасширениеКонфигурации`.
    pub(crate) fn extension_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let me = Value::Obj(o.clone());
        let id = self.get(&me, "уникальныйидентификатор")?;
        let id = if matches!(id, Value::Undefined) { String::new() } else { id.text() };
        let there = || -> Res<Extension> { self.extensions()?.into_iter().find(|x| x.id == id).ok_or_else(|| "Расширение не записано или удалено".into()) };
        let files = || given(a, 0).filter(|v| !matches!(v, Value::Undefined)).map(|v| -> Res<PathBuf> { Ok(dump_bytes(&self.bytes_of(v)?)?) }).transpose();
        Ok(Some(match low {
            "записать" | "write" => {
                self.may_extend()?;
                let dir = files()?;
                let mut x = if id.is_empty() { Extension::default() } else { there()? };
                if x.id.is_empty() && dir.is_none() { return Err("Расширение: нужны двоичные данные расширения".into()) }
                (x.active, x.safe) = (truth(&self.get(&me, "активно")?)?, truth(&self.get(&me, "безопасныйрежим")?)?);
                self.keep_extension(&mut x, dir.as_deref().map(Parcel::of).transpose()?.as_ref(), None)?;
                if let Value::Obj(new) = shown(&x)? { if let Obj::Props(_, new) = &*new { if let Obj::Struct(s) = &**new { for f in s.borrow().iter() { self.set(&me, &f.low, f.value.clone())? } } } }
                Value::Undefined
            }
            "удалить" | "delete" => { self.may_extend()?; self.drop_extension(&there()?)?; Value::Undefined }
            "получитьданные" | "getdata" => { self.may_extend()?; Value::obj(Obj::Bytes(Rc::new(data_of(&self.db, &there()?.id)?))) }
            "проверитьвозможностьприменения" | "checkcanapply" => {
                let (all, dir) = (self.extensions()?, files()?);
                let mut l = layers(&self.db, &all)?;
                if let Some(dir) = dir {
                    let new = Layer { name: about(&dir)?.name, hash: hash_of(&dir)?, dir };
                    match l.iter_mut().find(|x| x.name == new.name) { Some(x) => *x = new, None => l.push(new) }
                }
                let name = match given(a, 0) { Some(_) => l.last().map(|x| x.name.clone()).unwrap_or_default(), None => there()?.name };
                let notes: Vec<_> = self.check_extensions(&l)?.into_iter().filter(|n| n.who == name).collect();
                self.issues(&notes)?
            }
            _ => return Ok(None),
        }))
    }

    /// A base for its extensions alone: one that does not let the configuration start can still be turned off.
    pub fn open_for_extensions(root: &Path, base: &str, who: crate::users::Login) -> R<Interp> { Self::open_beside(root, base, who, None) }
    /// The same with the configuration that was read before, without its extensions.
    pub fn open_beside(root: &Path, base: &str, who: crate::users::Login, cfg: Option<Arc<crate::meta::Config>>) -> R<Interp> {
        let place = crate::keep::place(base);
        if !base.contains("://") && !Path::new(&*place).is_file() { return Interp::open_unseen(root, base, who) }
        let c = Db::open(&place)?;
        // a base that has never been started
        if !has(&c, "_Настройки")? { drop(c); return Interp::open_unseen(root, base, who) }
        c.batch(&table(&c))?;
        // the tables stay as the extensions have made them
        let cfg = match cfg { Some(c) => c, None => Arc::new(crate::meta::load(root)?) };
        let i = Interp::around(cfg, c, crate::jobs::Here::new(&place), None);
        i.patience()?;
        i.sign_in(who)?;
        i.journal_opened();
        Ok(i)
    }
    /// `registr ext`: without words what there is; `add`, `remove`, `on`, `off`, `up`, `down`, `check`, `what`.
    pub fn extensions_by_words(&self, words: &[&str]) -> R<String> {
        self.may_extend().map_err(|x| x.to_string())?;
        let mut all = self.extensions()?;
        let find = |all: &[Extension], name: &str| all.iter().position(|x| x.name.to_lowercase() == name.to_lowercase()).ok_or_else(|| format!("Расширения «{name}» нет"));
        match words {
            [] | ["list"] => {}
            ["add", from] | ["add", from, "--link"] => {
                let dir = dump(Path::new(from))?;
                let link = if words.len() < 3 { String::new() } else if Path::new(from).is_dir() { dir.to_string_lossy().into_owned() } else { return Err("--link: нужна папка с выгрузкой расширения в XML".into()) };
                self.add_extension(&Parcel::of(&dir)?, &link)?;
            }
            ["remove", name] => self.drop_extension(&all[find(&all, name)?])?,
            [how @ ("on" | "off"), name] => { let k = find(&all, name)?; all[k].active = *how == "on"; self.keep_extension(&mut all[k], None, None)? }
            [how @ ("up" | "down"), name] => {
                let k = find(&all, name)?;
                let to = if *how == "up" { k.checked_sub(1) } else { Some(k + 1) }.filter(|n| all.get(*n).is_some_and(|x| x.purpose == all[k].purpose)).ok_or("Дальше двигать некуда: сначала исправления, затем адаптации, затем дополнения")?;
                // another order may not fit where this one does
                let works = all[k].active && all[to].active;
                all.swap(k, to);
                if works { self.trial_of(&all[to].name, all.clone(), |_| None)?.run()?; }
                self.db.atomic(|| (1..).zip(&all).try_for_each(|(n, x)| self.db.run(&format!("UPDATE \"{TABLE}\" SET \"pos\" = ?1 WHERE \"id\" = ?2"), &[Sql::Int(n), Sql::Text(x.id.clone())]).map(|_| ())))?;
            }
            ["what", name] => {
                let k = find(&all, name)?;
                let x = all.swap_remove(k);
                let changes = crate::ext_says::changes(&folder(&x, &data_of(&self.db, &x.id).unwrap_or_default())?)?;
                return Ok(changes.iter().map(|c| format!("{}\t{}\t{}", c.title(), c.name, c.words())).collect::<Vec<_>>().join("\n"))
            }
            ["check"] => {
                let notes = self.check_extensions(&layers(&self.db, &all)?)?;
                if notes.is_empty() { return Ok("Все включенные расширения применяются полностью".into()) }
                return Ok(notes.iter().map(|n| format!("{}\t{}", n.who, n.text)).collect::<Vec<_>>().join("\n"))
            }
            w => return Err(format!("registr ext: не понято «{}»", w.join(" "))),
        }
        let all = self.extensions()?;
        if all.is_empty() { return Ok("Расширений нет".into()) }
        Ok(all.iter().map(|x| format!("{}\t{}\t{}\t{}{}", x.name, x.version, x.purpose.ru(), if x.active { "включено" } else { "выключено" }, if x.link.is_empty() { String::new() } else { format!("\tиз папки {}", x.link) })).collect::<Vec<_>>().join("\n"))
    }
}
