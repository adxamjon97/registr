//! Ready configurations and their versions: a signed list of a site or a folder, the package of a version, a base made of it and its update.
//! The list is one file, `katalog.json`; the same keys that sign versions of the program sign it. What was taken once works without the net.
//! `versions/<id>/<version>/` keeps a taken version as it came, every base has a copy of its own that may be changed.
use crate::mcp::{J, obj};
use crate::release;
use crate::upgrade::{Settings, is_web, part_of};
use ring::signature::{ED25519, UnparsedPublicKey};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// Stands before the list when it is signed: a signature of anything else does not fit it.
const MARK: &str = "registr-catalogue-1\n";
const FILE: &str = "katalog.json";
/// Ready configurations of Registr, by their names in metadata: only these may be named in the count for the makers.
pub const OURS: [&str; 4] = ["РегистрБизнес", "РегистрТорговля", "РегистрКлиенты", "РегистрБухгалтерия"];
/// A package of a configuration, bytes and files.
const PACKAGE: u64 = 256 << 20;
const FILES: usize = 60_000;

/// One version of a configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Version {
    pub version: String,
    /// `2027-01-20`
    pub date: String,
    /// The oldest platform it works on.
    pub platform: String,
    /// What is new in it, in the language of the program.
    pub changes: Vec<String>,
    pub size: u64,
    sha256: String,
}
/// A configuration with its versions, the newest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Configuration {
    /// A name for files: `registr-biznes`.
    pub id: String,
    /// The property «Имя» of the configuration.
    pub name: String,
    pub icon: String,
    pub title: String,
    pub about: String,
    pub versions: Vec<Version>,
}
impl Configuration {
    fn file(&self, version: &str) -> String { format!("{}-{version}.zip", self.id) }
}
/// The list. `is_kept`: the net gave none, this is the one that came the last time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalogue { pub configurations: Vec<Configuration>, pub is_kept: bool }

/// A name of a folder and of a file: nothing in it may lead elsewhere.
fn is_id(text: &str) -> bool { (1..=60).contains(&text.len()) && text.bytes().all(|sign| sign.is_ascii_lowercase() || sign.is_ascii_digit() || sign == b'-') && !text.starts_with('-') }
/// A text in the language of the program, else in the first one there is.
fn said(all: Option<&J>) -> String {
    let Some(all) = all else { return String::new() };
    all.text_of(crate::tr::lang().code).or_else(|| all.text_of("en")).or_else(|| all.str()).unwrap_or("").to_string()
}
fn list<'a>(from: &'a J, name: &str) -> &'a [J] { if let Some(J::Arr(all)) = from.get(name) { all } else { &[] } }

/// Believes the list only when one of `keys` has signed it.
pub fn read(line: &str, key: &str) -> R<Catalogue> {
    let signed = J::read(line.trim())?;
    let (text, signature) = (signed.text_of("catalogue").unwrap_or(""), signed.text_of("signature").unwrap_or(""));
    let is_good = crate::picture::unbase64(key.trim()).ok().zip(crate::picture::unbase64(signature).ok())
        .is_some_and(|(key, signature)| UnparsedPublicKey::new(&ED25519, key).verify(&[MARK.as_bytes(), text.as_bytes()].concat(), &signature).is_ok());
    if !is_good { return Err(t!("Подпись каталога неверна: ему не верим").into()) }
    parsed(&J::read(text)?)
}
fn parsed(all: &J) -> R<Catalogue> {
    let wrong = |what: &str| format!("Каталог заполнен неверно: {what}");
    if !matches!(all.get("format"), Some(J::Num(format)) if *format == 1.into()) { return Err(t!("Каталог другого формата: нужна более новая версия Registr").into()) }
    let configurations = list(all, "configurations").iter().map(|one| {
        let word = |name: &str| one.text_of(name).unwrap_or("").to_string();
        let id = word("id");
        if !is_id(&id) { return Err(wrong(&id)) }
        let mut versions = list(one, "versions").iter().map(|own| {
            let word = |name: &str| own.text_of(name).unwrap_or("").to_string();
            let size = match own.get("size") { Some(J::Num(size)) => u64::try_from(*size).unwrap_or(0), _ => 0 };
            let version = Version { version: word("version"), date: word("date"), platform: word("platform"), changes: list(own, "changes").iter().map(|change| said(Some(change))).collect(), size, sha256: word("sha256") };
            let is_good = release::good_version(&version.version) && release::good_version(&version.platform) && version.sha256.len() == 64 && (1..=PACKAGE).contains(&size);
            if is_good { Ok(version) } else { Err(wrong(&format!("{id} {}", version.version))) }
        }).collect::<R<Vec<_>>>()?;
        versions.sort_by(|left, right| release::order(&right.version, &left.version));
        Ok(Configuration { name: word("name"), icon: word("icon"), title: said(one.get("title")), about: said(one.get("about")), id, versions })
    }).collect::<R<Vec<_>>>()?;
    Ok(Catalogue { configurations, is_kept: false })
}

/// The list as the source of updates gives it now, else the one kept from the last time.
pub fn load(settings: &Settings, all: &Path) -> R<Catalogue> {
    if !settings.has_source() { return Err(t!("Откуда брать обновления, не указано").into()) }
    let kept = all.join(FILE);
    let come = taken(&settings.address).and_then(|line| {
        let read = read(&line, &settings.key)?;
        // without a place to keep it the list still works today
        let _ = std::fs::create_dir_all(all).and_then(|()| std::fs::write(&kept, &line));
        Ok(read)
    });
    come.or_else(|why| match std::fs::read_to_string(&kept).ok().and_then(|line| read(&line, &settings.key).ok()) {
        Some(old) => Ok(Catalogue { is_kept: true, ..old }),
        None => Err(why),
    })
}
fn taken(address: &str) -> R<String> {
    if is_web(address.trim())? {
        match crate::http_client::fetch("GET", &part_of(address, FILE), vec![], vec![])? {
            (200, body) => Ok(String::from_utf8_lossy(&body).into_owned()),
            (code, _) => Err(t!("Сайт обновлений ответил кодом {code}", code)),
        }
    } else { let file = Path::new(address.trim()).join(FILE); std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display())) }
}

/// Where a taken version lies, when it is there.
#[must_use]
pub fn here(all: &Path, configuration: &Configuration, version: &str) -> Option<PathBuf> {
    let folder = all.join(&configuration.id).join(version);
    folder.join("Configuration.xml").is_file().then_some(folder)
}
/// The file that grows while a version comes: its length shows how far it is.
#[must_use]
pub fn part(all: &Path, configuration: &Configuration, version: &str) -> PathBuf { all.join(&configuration.id).join(format!("{version}.part")) }
/// Takes the package of a version, checks it against the signed list and unpacks it. Gives its folder.
pub fn take(settings: &Settings, all: &Path, configuration: &Configuration, version: &Version) -> R<PathBuf> {
    if let Some(folder) = here(all, configuration, &version.version) { return Ok(folder) }
    if release::order(&version.platform, env!("CARGO_PKG_VERSION")).is_gt() { return Err(t!("Нужен Registr {version} или новее: обновите программу", version = version.platform)) }
    let place = all.join(&configuration.id);
    let at = |error: std::io::Error| format!("{}: {error}", place.display());
    std::fs::create_dir_all(&place).map_err(at)?;
    let (package, name) = (part(all, configuration, &version.version), configuration.file(&version.version));
    let come = if is_web(settings.address.trim())? {
        match crate::http_client::fetch_file(&part_of(&settings.address, &name), vec![], &package, version.size)? { 200 => Ok(()), code => Err(t!("Сайт обновлений ответил кодом {code}", code)) }
    } else { std::fs::copy(Path::new(settings.address.trim()).join(&name), &package).map(|_| ()).map_err(|error| format!("{name}: {error}")) };
    let (new, folder) = (place.join(format!("{}.new", version.version)), place.join(&version.version));
    let ready = come.and_then(|()| {
        let size = std::fs::metadata(&package).map_err(at)?.len();
        if size != version.size || !release::sum(&package)?.eq_ignore_ascii_case(&version.sha256) { return Err(t!("Файл повреждён или подменён: его сумма не сходится с каталогом").to_string()) }
        for old in [&new, &folder] { if old.exists() { std::fs::remove_dir_all(old).map_err(at)? } }
        crate::zip::unpack(&package, &new, PACKAGE, FILES)?;
        match release::about(&new) {
            Some((name, _, own)) if name == configuration.name && own == version.version => std::fs::rename(&new, &folder).map_err(at),
            _ => Err(t!("В пакете другая конфигурация").to_string()),
        }
    });
    let _ = std::fs::remove_file(&package);
    if ready.is_err() { let _ = std::fs::remove_dir_all(&new); }
    ready.map(|()| folder)
}

// ---- bases

/// Files under a folder with their lengths and places, by their names from it.
fn files(folder: &Path) -> R<BTreeMap<PathBuf, PathBuf>> {
    let mut found = BTreeMap::new();
    let mut left = vec![folder.to_path_buf()];
    while let Some(next) = left.pop() {
        for entry in std::fs::read_dir(&next).map_err(|error| format!("{}: {error}", next.display()))?.flatten() {
            let path = entry.path();
            if path.is_dir() { left.push(path) } else if let Ok(name) = path.strip_prefix(folder) { found.insert(name.to_path_buf(), path.clone()); }
        }
    }
    Ok(found)
}
fn copy(from: &Path, to: &Path) -> R<()> {
    for (name, path) in files(from)? {
        let new = to.join(name);
        let at = |error: std::io::Error| format!("{}: {error}", new.display());
        if let Some(up) = new.parent() { std::fs::create_dir_all(up).map_err(at)? }
        std::fs::copy(&path, &new).map_err(at)?;
    }
    Ok(())
}
/// Makes a folder for a new base and puts a copy of the configuration there. The folder must be empty or not be there yet.
pub fn make(version: &Path, folder: &Path) -> R<()> {
    let is_free = std::fs::read_dir(folder).map_or(true, |mut inside| inside.next().is_none());
    if !is_free { return Err(t!("Папка {folder} не пуста", folder = folder.display())) }
    copy(version, folder)
}
/// Files of a base that differ from the version it was made of: what the owner has changed. Data of the base is not counted.
pub fn changed(base: &Path, version: &Path) -> R<Vec<PathBuf>> {
    let (own, came) = (files(base)?, files(version)?);
    let is_same = |left: &Path, right: &Path| std::fs::read(left).ok().zip(std::fs::read(right).ok()).is_some_and(|(left, right)| left == right);
    let edited = came.iter().filter(|(name, path)| !own.get(*name).is_some_and(|own| is_same(own, path))).map(|(name, _)| name.clone());
    let added = own.keys().filter(|name| !came.contains_key(*name) && name.extension().is_some_and(|kind| kind == "xml" || kind == "bsl")).cloned();
    Ok(edited.chain(added).collect())
}
/// Puts a newer version in place of the one the base has. A base in a file, `data`, is copied first. The files before lie in a folder beside,
/// its name ends with their version, and they come back when something fails. Gives that folder.
pub fn renew(base: &Path, data: &str, old: &Path, new: &Path) -> R<PathBuf> {
    let changed = changed(base, old)?;
    if !changed.is_empty() { return Err(t!("Конфигурация изменена, файлов: {count}. Обновите её через сравнение", count = changed.len())) }
    let (_, _, version) = release::about(base).ok_or("В папке нет конфигурации")?;
    if Path::new(data).is_file() { crate::keep::save_data(data, &crate::origin::name_of_copy(data, "копия"))?; }
    let stem = base.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let kept = (0..).map(|number| base.with_file_name(if number == 0 { format!("{stem}-{version}") } else { format!("{stem}-{version}-{number}") })).find(|folder| !folder.exists()).unwrap_or_default();
    copy(old, &kept)?;
    let done = copy(new, base).and_then(|()| {
        let (was, now) = (files(old)?, files(new)?);
        was.keys().filter(|name| !now.contains_key(*name)).try_for_each(|name| std::fs::remove_file(base.join(name)).map_err(|error| format!("{}: {error}", name.display())))
    });
    if let Err(why) = done {
        copy(&kept, base)?;
        let was = files(old)?;
        files(new)?.keys().filter(|name| !was.contains_key(*name)).for_each(|name| { let _ = std::fs::remove_file(base.join(name)); });
        return Err(why)
    }
    Ok(kept)
}

// ---- making the list

/// Packs the newest version of every configuration of `source` from its folder beside the file, and writes the signed list into `site`.
/// Older versions must lie in `site` already: what was given out does not change.
pub fn publish(key: &Path, source: &Path, site: &Path) -> R<PathBuf> {
    let text = std::fs::read_to_string(source).map_err(|error| format!("{}: {error}", source.display()))?;
    let mut all = J::read(&text)?;
    std::fs::create_dir_all(site).map_err(|error| format!("{}: {error}", site.display()))?;
    let J::Obj(parts) = &mut all else { return Err("Каталог заполнен неверно".into()) };
    let Some(J::Arr(configurations)) = parts.iter_mut().find(|part| part.0 == "configurations").map(|part| &mut part.1) else { return Err("В каталоге нет configurations".into()) };
    for one in configurations {
        let (id, name, folder) = (one.text_of("id").unwrap_or("").to_string(), one.text_of("name").unwrap_or("").to_string(), one.text_of("folder").unwrap_or("").to_string());
        if !is_id(&id) { return Err(format!("Каталог: имя файла «{id}»: строчные латинские буквы, цифры и «-»")) }
        let J::Obj(own) = one else { return Err("Каталог заполнен неверно".into()) };
        own.retain(|part| part.0 != "folder");
        let Some(J::Arr(versions)) = own.iter_mut().find(|part| part.0 == "versions").map(|part| &mut part.1) else { return Err(format!("{id}: нет versions")) };
        let newest = versions.iter().filter_map(|own| own.text_of("version")).max_by(|left, right| release::order(left, right)).unwrap_or("").to_string();
        for own in versions {
            let version = own.text_of("version").unwrap_or("").to_string();
            let package = site.join(format!("{id}-{version}.zip"));
            if !package.exists() {
                let from = source.parent().unwrap_or(Path::new("")).join(&folder);
                if version != newest { return Err(format!("{}: этой версии нет, а она уже выходила", package.display())) }
                release::agrees(&from, &name, &version)?;
                crate::zip::pack(&from, &package)?;
            }
            let size = std::fs::metadata(&package).map_err(|error| error.to_string())?.len();
            let J::Obj(own) = own else { return Err("Каталог заполнен неверно".into()) };
            own.retain(|part| part.0 != "size" && part.0 != "sha256");
            own.push(("size".into(), (size as i64).into()));
            own.push(("sha256".into(), release::sum(&package)?.into()));
        }
    }
    parsed(&all)?;
    let text = all.write();
    let signature = release::signed(key, &[MARK.as_bytes(), text.as_bytes()].concat())?;
    let to = site.join(FILE);
    let part = to.with_extension("new");
    std::fs::write(&part, format!("{}\n", obj([("catalogue", text.into()), ("signature", signature.into())]).write())).and_then(|()| std::fs::rename(&part, &to)).map_err(|error| format!("{}: {error}", to.display()))?;
    Ok(to)
}
