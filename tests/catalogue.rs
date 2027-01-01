//! The signed list of ready configurations: it is made, read, taken from and a base is renewed by it.
use registr::catalogue::{self, Catalogue, changed, here, load, make, publish, read, renew, take};
use registr::release;
use registr::upgrade::Settings;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("registr-catalogue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("source/savdo")).unwrap();
        Folder(folder)
    }
    fn at(&self, name: &str) -> PathBuf { self.0.join(name) }
    fn write(&self, name: &str, text: &str) { std::fs::create_dir_all(self.at(name).parent().unwrap()).unwrap(); std::fs::write(self.at(name), text).unwrap(); }
    fn text(&self, name: &str) -> String { std::fs::read_to_string(self.at(name)).unwrap() }
    /// Puts a version out: the sources get its number and its list.
    fn put_out(&self, versions: &[(&str, &str)]) -> Result<PathBuf, String> {
        self.write("source/savdo/Configuration.xml", &format!("<MetaDataObject><Configuration><Properties><Name>Торговля</Name><Synonym/><Version>{}</Version></Properties></Configuration></MetaDataObject>", versions[0].0));
        let all: Vec<String> = versions.iter().map(|(version, platform)| format!(r#"{{"version":"{version}","date":"2027-01-20","platform":"{platform}","changes":[{{"ru":"Новое {version}","uz":"Yangi {version}"}}]}}"#)).collect();
        self.write("source/katalog.json", &format!(r#"{{"format":1,"configurations":[{{"id":"registr-savdo","name":"Торговля","folder":"savdo","icon":"store","title":{{"ru":"Registr Savdo"}},"about":{{"ru":"Магазин"}},"versions":[{}]}}]}}"#, all.join(",")));
        publish(&self.at("key"), &self.at("source/katalog.json"), &self.at("site"))
    }
    fn settings(&self) -> Settings {
        let mut settings = Settings::read(&self.at("none"));
        (settings.address, settings.key) = (self.at("site").to_string_lossy().into_owned(), release::public_key(&self.at("key")).unwrap());
        settings
    }
    fn load(&self) -> Result<Catalogue, String> { load(&self.settings(), &self.at("kept")) }
}
fn begun(name: &str) -> Folder {
    let folder = Folder::new(name);
    release::new_key(&folder.at("key")).unwrap();
    folder.write("source/savdo/CommonModules/Начало.bsl", "// 1");
    folder.write("source/savdo/Roles/Старая.xml", "<old/>");
    folder.put_out(&[("1.0.0", "0.1.0")]).unwrap();
    folder
}

#[test]
fn a_list_is_read_only_with_its_signature() {
    let folder = begun("signature");
    let key = folder.settings().key;
    let line = folder.text("site/katalog.json");
    let all = read(&line, &key).unwrap();
    let first = &all.configurations[0];
    assert_eq!((first.id.as_str(), first.title.as_str(), first.icon.as_str()), ("registr-savdo", "Registr Savdo", "store"), "what the list says");
    assert_eq!(first.versions[0].changes, ["Новое 1.0.0"], "changes are in the language of the program");
    assert!(read(&line.replace("Магазин", "Магазиn"), &key).is_err(), "a changed text is not believed");
    release::new_key(&folder.at("other")).unwrap();
    assert!(read(&line, &release::public_key(&folder.at("other")).unwrap()).is_err(), "another key");
    assert!(read("{}", &key).is_err() && read("", &key).is_err(), "no list at all");
}

#[test]
fn the_list_and_what_was_taken_work_without_the_net() {
    let folder = begun("offline");
    let all = folder.load().unwrap();
    let (first, kept) = (&all.configurations[0], folder.at("kept"));
    assert!(!all.is_kept && here(&kept, first, "1.0.0").is_none(), "it is there but not taken yet");
    take(&folder.settings(), &kept, first, &first.versions[0]).unwrap();
    std::fs::rename(folder.at("site"), folder.at("away")).unwrap();
    let again = folder.load().unwrap();
    assert!(again.is_kept && again.configurations == all.configurations, "the list of the last time");
    let version = take(&folder.settings(), &kept, first, &first.versions[0]).unwrap();
    make(&version, &folder.at("base/configuration")).unwrap();
    assert_eq!(folder.text("base/configuration/CommonModules/Начало.bsl"), "// 1", "a base has its own copy");
    assert!(make(&version, &folder.at("base/configuration")).is_err(), "a folder with files is not touched");
}

#[test]
fn a_damaged_package_and_a_newer_platform_are_refused() {
    let folder = begun("damaged");
    let all = folder.load().unwrap();
    let (first, kept) = (&all.configurations[0], folder.at("kept"));
    let package = folder.at("site/registr-savdo-1.0.0.zip");
    let mut bytes = std::fs::read(&package).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&package, bytes).unwrap();
    assert!(take(&folder.settings(), &kept, first, &first.versions[0]).unwrap_err().contains("сумма"), "one bit is enough");
    assert!(here(&kept, first, "1.0.0").is_none() && !catalogue::part(&kept, first, "1.0.0").exists(), "nothing is left of it");
    folder.put_out(&[("1.1.0", "99.0.0"), ("1.0.0", "0.1.0")]).unwrap();
    let all = folder.load().unwrap();
    let first = &all.configurations[0];
    assert_eq!(first.versions[0].version, "1.1.0", "the newest is the first");
    assert!(take(&folder.settings(), &kept, first, &first.versions[0]).unwrap_err().contains("99.0.0"), "the platform is too old");
}

#[test]
fn what_was_given_out_does_not_change() {
    let folder = begun("given");
    let before = std::fs::read(folder.at("site/registr-savdo-1.0.0.zip")).unwrap();
    folder.write("source/savdo/CommonModules/Начало.bsl", "// 2");
    folder.put_out(&[("1.1.0", "0.1.0"), ("1.0.0", "0.1.0")]).unwrap();
    assert_eq!(std::fs::read(folder.at("site/registr-savdo-1.0.0.zip")).unwrap(), before, "the package of the version before");
    std::fs::remove_file(folder.at("site/registr-savdo-1.0.0.zip")).unwrap();
    assert!(folder.put_out(&[("1.1.0", "0.1.0"), ("1.0.0", "0.1.0")]).is_err(), "an old version cannot be packed from new sources");
}

#[test]
fn a_base_is_renewed_when_nobody_has_changed_it() {
    let folder = begun("renewed");
    let (settings, kept, base) = (folder.settings(), folder.at("kept"), folder.at("base/configuration"));
    let all = folder.load().unwrap();
    let old = take(&settings, &kept, &all.configurations[0], &all.configurations[0].versions[0]).unwrap();
    make(&old, &base).unwrap();
    folder.write("source/savdo/CommonModules/Начало.bsl", "// 2");
    folder.write("source/savdo/Roles/Новая.xml", "<new/>");
    std::fs::remove_file(folder.at("source/savdo/Roles/Старая.xml")).unwrap();
    folder.put_out(&[("1.1.0", "0.1.0"), ("1.0.0", "0.1.0")]).unwrap();
    let all = folder.load().unwrap();
    let new = take(&settings, &kept, &all.configurations[0], &all.configurations[0].versions[0]).unwrap();

    folder.write("base/configuration/CommonModules/Начало.bsl", "// mine");
    folder.write("base/configuration/Roles/Моя.xml", "<mine/>");
    assert_eq!(changed(&base, &old).unwrap().len(), 2, "one file is edited and one is added");
    assert!(renew(&base, "", &old, &new).unwrap_err().contains('2'), "changes of the owner are not lost");
    folder.write("base/configuration/CommonModules/Начало.bsl", "// 1");
    std::fs::remove_file(folder.at("base/configuration/Roles/Моя.xml")).unwrap();

    let before = renew(&base, "", &old, &new).unwrap();
    assert!(changed(&base, &new).unwrap().is_empty(), "the base is as the new version");
    assert!(!folder.at("base/configuration/Roles/Старая.xml").exists(), "what the new version has no more is gone");
    assert!(before.ends_with("configuration-1.0.0") && changed(&before, &old).unwrap().is_empty(), "the version before lies beside");
}

#[test]
fn the_folder_of_a_list_stays_inside() {
    let folder = begun("inside");
    let list = folder.text("source/katalog.json").replace("registr-savdo", "../savdo");
    folder.write("source/katalog.json", &list);
    assert!(publish(&folder.at("key"), &folder.at("source/katalog.json"), &folder.at("site")).is_err(), "a name that leads elsewhere");
    assert!(Path::new(&folder.at("site/katalog.json")).is_file(), "the list before is still there");
}
