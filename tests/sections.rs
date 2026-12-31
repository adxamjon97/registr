//! Sections of the window: subsystems, their order, what is hidden, and what a role shows.
use registr::interp::Interp;
use registr::sections::interface;
use std::fs::{create_dir_all, write};
use std::path::Path;

fn shown(i: &Interp) -> Vec<String> {
    interface(i).iter().map(|s| format!("{}: {}", s.title, s.groups.iter().map(|(t, g)| format!("{t} [{}]", g.iter().map(|m| i.cfg.objects[*m].name.as_str()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>().join(", "))).collect()
}
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}

#[test]
fn sections_are_the_subsystems() {
    let savdo = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let i = Interp::open(&savdo, ":memory:").unwrap();
    let v = shown(&i);
    assert_eq!(v[0], "Продажи: Документы [Реализация Оплата], Справочники [Контрагенты], Отчёты [АнализПродаж РасчетыСКонтрагентами]");
    assert_eq!(v.iter().map(|s| s.split(':').next().unwrap()).collect::<Vec<_>>(), ["Продажи", "Склад", "Настройки", "Все объекты"]);

    // a part inside, a hidden command, an order of commands and of sections
    let dir = std::env::temp_dir().join(format!("registr-sections-{}", std::process::id()));
    copy(&savdo, &dir);
    let s = dir.join("Subsystems");
    let file = |name: &str, title: &str, show: bool, content: &str, parts: &str| format!(r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable"><Subsystem uuid="88fac705-8947-527e-b8be-17f4d27d14be"><Properties><Name>{name}</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>{title}</v8:content></v8:item></Synonym><IncludeInCommandInterface>{show}</IncludeInCommandInterface><Content>{}</Content></Properties><ChildObjects>{parts}</ChildObjects></Subsystem></MetaDataObject>"#, content.split(' ').map(|c| format!("<xr:Item>{c}</xr:Item>")).collect::<String>());
    write(s.join("Склад.xml"), file("Склад", "Склад", true, "Document.Поступление Catalog.Товары Catalog.Склады Catalog.Единицы", "<Subsystem>Анализ</Subsystem><Subsystem>Тайное</Subsystem>")).unwrap();
    create_dir_all(s.join("Склад/Subsystems")).unwrap();
    create_dir_all(s.join("Склад/Ext")).unwrap();
    write(s.join("Склад/Subsystems/Анализ.xml"), file("Анализ", "Анализ запасов", true, "Report.ОстаткиТоваров Catalog.Товары Catalog.НетТакого", "")).unwrap();
    write(s.join("Склад/Subsystems/Тайное.xml"), file("Тайное", "Тайное", false, "Report.АнализПродаж", "")).unwrap();
    write(s.join("Склад/Ext/CommandInterface.xml"), r#"<CommandInterface xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable"><CommandsVisibility><Command name="Catalog.Единицы.StandardCommand.OpenList"><Visibility><xr:Common>false</xr:Common></Visibility></Command><Command name="Catalog.Товары.StandardCommand.Create"><Visibility><xr:Common>false</xr:Common></Visibility></Command></CommandsVisibility><CommandsOrder><Command name="Catalog.Товары.StandardCommand.OpenList"><CommandGroup>NavigationPanelOrdinary</CommandGroup></Command></CommandsOrder></CommandInterface>"#).unwrap();
    create_dir_all(dir.join("Ext")).unwrap();
    write(dir.join("Ext/CommandInterface.xml"), r#"<CommandInterface xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable"><SubsystemsVisibility><Subsystem name="Subsystem.Настройки"><Visibility><xr:Common>false</xr:Common></Visibility></Subsystem></SubsystemsVisibility><SubsystemsOrder><Subsystem>Subsystem.Склад</Subsystem><Subsystem>Subsystem.Продажи</Subsystem></SubsystemsOrder></CommandInterface>"#).unwrap();
    let i = Interp::open(&dir, ":memory:").unwrap();
    let v = shown(&i);
    assert_eq!(v[0], "Склад: Документы [Поступление], Справочники [Товары Склады], Анализ запасов [ОстаткиТоваров]");
    assert_eq!(v.iter().map(|s| s.split(':').next().unwrap()).collect::<Vec<_>>(), ["Склад", "Продажи", "Все объекты"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_section_keeps_its_picture() {
    let savdo = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let dir = std::env::temp_dir().join(format!("registr-section-picture-{}", std::process::id()));
    copy(&savdo, &dir);
    let file = dir.join("Subsystems/Продажи.xml");
    let text = std::fs::read_to_string(&file).unwrap();
    let with = "<Picture><xr:Ref xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\">CommonPicture.Продажи</xr:Ref></Picture></Properties>";
    write(&file, text.replacen("</Properties>", with, 1)).unwrap();
    let pictures = dir.join("CommonPictures/Продажи/Ext/Picture");
    create_dir_all(&pictures).unwrap();
    write(pictures.join("Picture.png"), registr::picture::to_png(2, 1, &[255, 0, 0, 0, 0, 255])).unwrap();

    let i = Interp::open(&dir, ":memory:").unwrap();
    let v = interface(&i);
    let of = |title: &str| v.iter().find(|s| s.title == title).unwrap().picture.as_str();
    assert_eq!((of("Продажи"), of("Склад"), of("Все объекты")), ("CommonPicture.Продажи", "", ""));
    let p = registr::sheet::common_picture(&i, "продажи", &[".png"]).unwrap();
    assert_eq!((p.width, p.height), (2, 1));
    assert!(registr::sheet::common_picture(&i, "НетТакой", &[".png"]).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
