//! Projects of EDT and files .cf through `edtconv`. Set REGISTR_EDTCONV to run these tests.
use registr::source::{Form, Source};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

fn conv(a: &[&str], from: &Path, to: &Path) { let s = Command::new(std::env::var_os("REGISTR_EDTCONV").unwrap()).args(a).arg(from).arg(to).output().unwrap(); assert!(matches!(s.status.code(), Some(0 | 3)), "{}", String::from_utf8_lossy(&s.stderr)); }
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn dir(name: &str) -> Dir { let d = std::env::temp_dir().join(format!("registr-source-{name}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); Dir(d.canonicalize().unwrap()) }

#[test]
fn a_dump_is_read_as_it_is() {
    let s = Source::find(Path::new("tests/kinds")).unwrap();
    assert_eq!((s.form, &s.xml), (Form::Xml, &s.path));
    assert_eq!(s.prepare(&AtomicBool::new(false)), Ok(None));
    assert!(Source::find(Path::new("Cargo.toml")).is_err() && Source::find(Path::new("нет")).is_err());
}

#[test]
#[ignore = "needs edtconv: REGISTR_EDTCONV=<file> cargo test -- --ignored"]
fn edt_and_cf_are_opened() {
    let d = dir("all");
    // one test: the variable belongs to the whole process
    std::env::set_var("REGISTR_CACHE", d.0.join("cache"));
    let no = AtomicBool::new(false);
    let edt = d.0.join("проект");
    conv(&["xml2edt"], Path::new("tests/kinds"), &edt);
    let s = Source::find(&edt.join("src")).unwrap();
    assert_eq!((s.form, &s.path), (Form::Edt, &edt));
    assert!(s.estimate().unwrap().is_some());
    s.prepare(&no).unwrap();
    assert_eq!(s.estimate().unwrap(), None);
    let (a, b) = (registr::meta::load(Path::new("tests/kinds")).unwrap(), registr::meta::load(&s.xml).unwrap());
    let names = |c: &registr::meta::Config| { let mut v: Vec<_> = c.objects.iter().map(|o| format!("{} {} {}", o.kind.ru(), o.name, o.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(","))).collect(); v.sort(); v };
    assert_eq!(names(&a), names(&b));
    assert_eq!(a.modules.len(), b.modules.len());
    // every module of the dump has its place in the project
    for m in ["CommonModules/Виды/Ext/Module.bsl", "Documents/Заказ/Ext/ObjectModule.bsl", "Ext/SessionModule.bsl"] { assert!(s.xml.join(m).is_file() && s.module(&s.xml.join(m)).is_file(), "{m}"); }
    assert_eq!(s.module(&s.xml.join("Catalogs/К/Forms/Ф/Ext/Form/Module.bsl")), edt.join("src/Catalogs/К/Forms/Ф/Module.bsl"));
    // a changed module comes without the converter, an object with it
    let f = edt.join("src/CommonModules/Виды/Module.bsl");
    std::fs::write(&f, "// правка").unwrap();
    assert_eq!(s.estimate().unwrap(), None);
    s.prepare(&no).unwrap();
    assert_eq!(std::fs::read_to_string(s.xml.join("CommonModules/Виды/Ext/Module.bsl")).unwrap(), "// правка");
    std::fs::remove_dir_all(edt.join("src/Constants/Валюта")).unwrap();
    s.prepare(&no).unwrap();
    assert!(!s.xml.join("Constants/Валюта.xml").exists());
    // .cf: the dump of this test has not all the properties, so the program refuses to make a file with losses
    let cf = d.0.join("из.cf");
    assert!(s.save_cf(&cf, &no).unwrap_err().contains("не весь") && !cf.exists());
    // edtconv 0.7.12 does not put sequences and characteristics of calculation types into a .cf yet, and says so: without them here
    let small = d.0.join("малая");
    copy(Path::new("tests/kinds"), &small);
    for x in ["Sequences", "ChartsOfCalculationTypes", "CalculationRegisters", "Documents/Зарплата.xml"] { let x = small.join(x); if x.is_dir() { std::fs::remove_dir_all(x).unwrap() } else { std::fs::remove_file(x).unwrap() } }
    let list = std::fs::read_to_string(small.join("Configuration.xml")).unwrap();
    std::fs::write(small.join("Configuration.xml"), list.lines().filter(|l| !["<Sequence>", "Calculation", ">Зарплата<"].iter().any(|x| l.contains(x))).collect::<Vec<_>>().join("\n")).unwrap();
    let a = registr::meta::load(&small).unwrap();
    conv(&["xml2cf"], &small, &cf);
    assert!(s.save_cf(&cf, &no).unwrap_err().contains("уже есть"));
    let c = Source::find(&cf).unwrap();
    c.prepare(&no).unwrap();
    let short = |c: &registr::meta::Config| { let mut v: Vec<_> = c.objects.iter().map(|o| (o.kind.ru(), o.name.clone())).collect(); v.sort(); v };
    assert_eq!(short(&registr::meta::load(&c.xml).unwrap()), short(&a));
    // what came from .cf goes back whole
    c.save_cf(&d.0.join("снова.cf"), &no).unwrap();
    assert_eq!(c.prepare(&no), Ok(None));
    std::fs::write(&cf, "другой").unwrap();
    assert!(c.prepare(&no).unwrap_err().contains("ваши правки"));
    assert_eq!(s.save_cf(&d.0.join("стоп.cf"), &AtomicBool::new(true)), Err("Отменено".into()));
}
fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
}
