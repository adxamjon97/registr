//! The first page of a window as `Ext/HomePageWorkArea.xml` has it: columns, heights, who sees which form.
use registr::home::{Home, Piece};
use registr::interp::Interp;
use registr::users::Login;
use std::path::{Path, PathBuf};

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
fn made(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("registr-home-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &d);
    Dir(d)
}
fn item(form: &str, height: u32, common: bool, roles: &[(&str, bool)]) -> String {
    format!("<Item><Form>{form}</Form><Height>{height}</Height><Visibility><xr:Common>{common}</xr:Common>{}</Visibility></Item>", roles.iter().map(|r| format!("<xr:Value name=\"Role.{}\">{}</xr:Value>", r.0, r.1)).collect::<String>())
}
fn page(d: &Dir, template: &str, columns: &[(&str, &[String])]) {
    let c: String = columns.iter().map(|(n, v)| format!("<{n}>{}</{n}>", v.concat())).collect();
    std::fs::write(d.0.join("Ext/HomePageWorkArea.xml"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<HomePageWorkArea xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" version=\"2.18\"><WorkingAreaTemplate>{template}</WorkingAreaTemplate>{c}</HomePageWorkArea>")).unwrap();
}
fn forms(h: &Home) -> Vec<Vec<&str>> { h.columns.iter().map(|c| c.iter().map(|p| p.form.as_str()).collect()).collect() }

#[test]
fn columns_and_heights() {
    let d = made("columns");
    let home = || Interp::open(&d.0, ":memory:").unwrap().home();
    assert_eq!(home().unwrap(), None);
    let list = "CommonForm.СписокТоваров";
    page(&d, "OneColumn", &[("Column", &[item(list, 10, true, &[])])]);
    assert_eq!(home().unwrap(), Some(Home { columns: vec![vec![Piece { form: list.into(), height: 10 }]], wide: false }));
    page(&d, "TwoColumnsVariableWidth", &[("LeftColumn", &[item(list, 0, true, &[]), item(list, 5, false, &[])]), ("RightColumn", &[])]);
    let h = home().unwrap().unwrap();
    assert!(h.wide && !h.is_empty());
    assert_eq!(forms(&h), [vec![list], vec![]]);
    page(&d, "TwoColumnsEqualWidth", &[("LeftColumn", &[]), ("RightColumn", &[item(list, 0, false, &[])])]);
    let h = home().unwrap().unwrap();
    assert!(!h.wide && h.is_empty() && h.columns.len() == 2);
    // a page that is not whole says where
    std::fs::write(d.0.join("Ext/HomePageWorkArea.xml"), "<HomePageWorkArea>").unwrap();
    assert!(home().unwrap_err().to_string().contains("HomePageWorkArea.xml"));
}
#[test]
fn who_sees_which_form() {
    let d = made("roles");
    let base = d.0.join("b.db").to_string_lossy().into_owned();
    Interp::open(&d.0, &base).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    let list = "CommonForm.СписокТоваров";
    // the common value, a role that is named, and an object that only some may see
    page(&d, "TwoColumnsEqualWidth", &[("LeftColumn", &[item(list, 1, true, &[("Менеджер", false)]), item(list, 2, false, &[("Администратор", true)])]), ("RightColumn", &[item("Catalog.Товары.ListForm", 3, true, &[]), item("Catalog.НетТакого.ListForm", 4, true, &[])])]);
    let rights = |role: &str| d.0.join(format!("Roles/{role}/Ext/Rights.xml"));
    let view = format!("<object><name>{list}</name><right><name>View</name><value>true</value></right></object>");
    let (given, keeper) = (std::fs::read_to_string(rights("Кладовщик")).unwrap(), rights("Кладовщик"));
    assert!(given.contains(&view), "the role of the storekeeper lets the common form be seen");
    std::fs::write(&keeper, given.replace(&view, "")).unwrap();
    let see = |name: &str, password: &str| {
        let i = Interp::open_as(&d.0, &base, Login::Name { name: name.into(), password: password.into() }).unwrap();
        i.home().unwrap().unwrap().columns.iter().map(|c| c.iter().map(|p| p.height).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    // a form that is not there is a mistake of the configuration: everybody sees it
    assert_eq!(see("Администратор", "Пароль1"), [vec![1, 2], vec![3, 4]]);
    // «Просмотр» of the common form is not given to him, that of the catalog neither
    assert_eq!(see("Кладовщик", ""), [vec![], vec![4]]);
    std::fs::write(&keeper, given).unwrap();
    assert_eq!(see("Кладовщик", ""), [vec![1], vec![4]]);
    // the page hides it from this role, whatever the right says
    assert!(std::fs::read_to_string(rights("Менеджер")).unwrap().contains(&view), "the manager has the right as well");
    assert_eq!(see("Менеджер", "")[0], [0; 0]);
}
