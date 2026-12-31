//! A branch of git with a configuration, an extension and other files is joined into ours as a person would do it.
use andoza::bsl_text;
use registr::change::{self, Draft};
use registr::merge::{Links, Rule, Stop};
use registr::merge_branch::{join, Halt, Joined, Part};
use registr::meta::Kind;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MODULE: &str = "cf/CommonModules/Торговля/Ext/Module.bsl";
const HOOK: &str = "cfe/Скидки/CommonModules/Торговля/Ext/Module.bsl";

struct Repo { dir: PathBuf }
impl Drop for Repo { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
fn copy(a: &Path, b: &Path) {
    fs::create_dir_all(b).unwrap();
    for e in fs::read_dir(a).unwrap().flatten() {
        let (from, to) = (e.path(), b.join(e.file_name()));
        if from.is_dir() { copy(&from, &to) } else { fs::copy(&from, &to).unwrap(); }
    }
}
impl Repo {
    /// `examples/savdo` in `cf`, an extension of its module in `cfe/Скидки`, and a file that is no dump.
    fn new(name: &str) -> Self {
        static CACHE: std::sync::Once = std::sync::Once::new();
        CACHE.call_once(|| std::env::set_var("REGISTR_CACHE", std::env::temp_dir().join(format!("registr-branch-cache-{}", std::process::id()))));
        let dir = std::env::temp_dir().join(format!("registr-branch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let r = Self { dir };
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &r.dir.join("cf"));
        let head = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" version="2.18">"#;
        r.write("cfe/Скидки/Configuration.xml", &format!("{head}<Configuration uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c33\"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Скидки</Name><ConfigurationExtensionPurpose>AddOn</ConfigurationExtensionPurpose></Properties><ChildObjects>\n\t\t<CommonModule>Торговля</CommonModule>\n\t</ChildObjects></Configuration></MetaDataObject>"));
        r.write("cfe/Скидки/CommonModules/Торговля.xml", &format!("{head}<CommonModule uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c34\"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Торговля</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"));
        r.write(HOOK, bsl_text! {
            |Процедура Первая()
            |  а = 1;
            |КонецПроцедуры
            |
        });
        r.write("README.md", "Проба\n\nодин\nдва\nтри\nчетыре\n");
        r.git(&["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "Т"), ("user.email", "t@example.ru"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] { r.git(&["config", k, v]); }
        r.commit("Начало");
        r.git(&["branch", "feature"]);
        r
    }
    #[track_caller]
    fn git(&self, a: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(&self.dir).args(a).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(o.status.success(), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    fn commit(&self, m: &str) { self.git(&["add", "-A"]); self.git(&["commit", "-q", "-m", m]); }
    fn go(&self, branch: &str) { self.git(&["checkout", "-q", branch]); }
    fn write(&self, file: &str, t: &str) { let p = self.dir.join(file); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap() }
    fn read(&self, file: &str) -> String { fs::read_to_string(self.dir.join(file)).unwrap() }
    fn add(&self, file: &str, t: &str) { let was = self.read(file); self.write(file, &(was + t)) }
    fn join(&self) -> Result<Joined, Halt> { join(&self.dir, "feature", Rule::Join, Links::Checked, &|_| {}) }
    /// The version is the same, nothing has changed and no merge has begun.
    #[track_caller]
    fn untouched(&self) {
        assert_eq!(self.git(&["status", "--porcelain"]), "");
        assert!(!self.dir.join(".git/MERGE_HEAD").exists());
    }
}

const OUR: &str = bsl_text! {
    |
    |Процедура Наша() Экспорт
    |  а = 1;
    |КонецПроцедуры
    |
};
const THEIR: &str = bsl_text! {
    |
    |Процедура Ветки() Экспорт
    |  б = 2;
    |КонецПроцедуры
    |
};

/// Lines at one place are a conflict for git, but not for one who knows what a method and an object are.
#[test]
fn what_git_cannot_join_is_joined_by_its_meaning() {
    let r = Repo::new("both");
    let cf = r.dir.join("cf");
    r.go("feature");
    change::create(&cf, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    r.add(MODULE, THEIR);
    r.add(HOOK, &THEIR.replace("Ветки", "Ск_Ветки"));
    r.write("README.md", "Проба\n\nодин\nдва\nтри\nпять\n");
    r.write("cf/.gitattributes", "*.bin binary\n");
    r.commit("Ветка");
    r.go("main");
    change::create(&cf, Kind::Catalog, "Ячейки", "Ячейки", "ru").unwrap();
    r.add(MODULE, OUR);
    r.add(HOOK, &OUR.replace("Наша", "Ск_Наша"));
    r.write("README.md", "Проба!\n\nодин\nдва\nтри\nчетыре\n");
    r.commit("Главная");
    // git alone does not manage
    assert!(!Command::new("git").arg("-C").arg(&r.dir).args(["merge", "-q", "feature"]).output().unwrap().status.success());
    r.git(&["merge", "--abort"]);

    let j = r.join().unwrap();
    let order: Vec<_> = j.dumps.iter().map(|(d, n)| (d.part, d.dir.as_str(), *n > 0)).collect();
    assert_eq!(order, [(Part::Configuration, "cf", true), (Part::Extension, "cfe/Скидки", true)]);
    assert_eq!(j.rest, 2, "README.md and .gitattributes");
    for f in [MODULE, HOOK] { let t = r.read(f); assert!(t.contains("Наша()") && t.contains("Ветки()") && !t.contains("<<<<"), "{t}") }
    let all = r.read("cf/Configuration.xml");
    assert!(all.contains("<Catalog>Полки</Catalog>") && all.contains("<Catalog>Ячейки</Catalog>"));
    assert_eq!(r.read("README.md"), "Проба!\n\nодин\nдва\nтри\nпять\n");
    assert!(r.dir.join("cf/.gitattributes").is_file());

    // a person commits it, and git knows both parents
    assert_eq!(r.git(&["diff", "--name-only"]), "");
    r.git(&["commit", "-q", "-m", "Вместе"]);
    assert_eq!(r.git(&["log", "-1", "--format=%P"]).split_whitespace().count(), 2);
    assert_eq!(r.join(), Err(Halt::Same));
}
#[test]
fn a_joined_branch_may_be_refused() {
    let r = Repo::new("refuse");
    r.go("feature");
    r.add(MODULE, THEIR);
    r.write("cf/CommonModules/Торговля/Ext/Заметка.txt", "новая");
    r.commit("Ветка");
    r.go("main");
    r.add(MODULE, OUR);
    r.commit("Главная");
    r.join().unwrap();
    r.git(&["merge", "--abort"]);
    r.untouched();
    assert!(!r.read(MODULE).contains("Ветки()") && !r.dir.join("cf/CommonModules/Торговля/Ext/Заметка.txt").exists());
}
#[test]
fn a_dispute_changes_nothing() {
    let r = Repo::new("dispute");
    let title = |t: &str| { let mut d = Draft::open(&change::file(&r.dir.join("cf"), Kind::Catalog, "Товары")).unwrap(); d.set_title(&[], "ru", t).unwrap(); d.save().unwrap() };
    r.go("feature");
    title("Ветка");
    r.commit("Ветка");
    r.go("main");
    title("Главная");
    r.commit("Главная");
    let Err(Halt::Dump { dir, stop: Stop::Disputes { all } }) = r.join() else { panic!() };
    assert_eq!((dir.as_str(), all.len(), all[0].title.as_str()), ("cf", 1, "Справочник.Товары, Синоним"));
    r.untouched();
    // with a rule for all it goes
    join(&r.dir, "feature", Rule::Take, Links::Checked, &|_| {}).unwrap();
    assert!(r.read("cf/Catalogs/Товары.xml").contains("Ветка"));
}
#[test]
fn files_of_no_dump_are_left_to_a_person() {
    let r = Repo::new("files");
    r.go("feature");
    r.write("README.md", "Ветка\n");
    r.add(MODULE, THEIR);
    r.commit("Ветка");
    r.go("main");
    r.write("README.md", "Главная\n");
    r.commit("Главная");
    assert_eq!(r.join(), Err(Halt::Files { all: vec!["README.md".into()] }));
    r.untouched();
}
/// Each side is right by itself, together the extension has nothing to extend.
#[test]
fn an_extension_must_fit_what_came_out() {
    let r = Repo::new("fit");
    let cf = r.dir.join("cf");
    change::create(&cf, Kind::Catalog, "Полки", "Полки", "ru").unwrap();
    r.commit("Полки");
    r.git(&["branch", "-f", "feature"]);
    r.go("feature");
    r.git(&["checkout", "-q", "HEAD~1", "--", "cf/Configuration.xml"]);
    r.git(&["rm", "-rq", "cf/Catalogs/Полки.xml"]);
    r.commit("Без полок");
    r.go("main");
    r.write("cfe/Скидки/Catalogs/Полки.xml", r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" version="2.18"><Catalog uuid="5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c35"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Полки</Name></Properties></Catalog></MetaDataObject>"#);
    let list = r.read("cfe/Скидки/Configuration.xml").replace("<CommonModule>", "<Catalog>Полки</Catalog>\n\t\t<CommonModule>");
    r.write("cfe/Скидки/Configuration.xml", &list);
    r.commit("Расширение полок");

    let all = match r.join() { Err(Halt::Unfit { all }) => all, x => panic!("{x:?}") };
    assert!(all.len() == 1 && all[0].starts_with("Скидки: Catalogs/Полки"), "{all:?}");
    r.untouched();
    assert!(r.dir.join("cf/Catalogs/Полки.xml").is_file());
    join(&r.dir, "feature", Rule::Join, Links::Allowed, &|_| {}).unwrap();
}
#[test]
fn work_that_is_not_committed_stops_it() {
    let r = Repo::new("dirty");
    r.go("feature");
    r.add(MODULE, THEIR);
    r.commit("Ветка");
    r.go("main");
    r.write("новый.txt", "моё");
    assert!(matches!(r.join(), Err(Halt::Failed { why }) if why.contains("незафиксированные")));
    assert_eq!(r.read("новый.txt"), "моё");
}
