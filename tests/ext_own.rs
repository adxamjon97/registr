//! An extension written beside its configuration: made, given an object and a method, joined with the configuration.
use registr::ext::Parcel;
use registr::ext_code::Hook;
use registr::ext_own::{Beside, about, asked, beside, create, is_adopted, settle, take};
use registr::interp::Interp;
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap().flatten() {
        let place = to.join(file.file_name());
        if file.path().is_dir() { copy(&file.path(), &place) } else { std::fs::copy(file.path(), place).unwrap(); }
    }
}
/// The shop and an empty extension beside it.
fn shop(name: &str) -> (Folder, PathBuf, Beside) {
    let folder = Folder(std::env::temp_dir().join(format!("registr-own-{name}-{}", std::process::id())));
    let root = folder.0.join("savdo");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &root);
    create(&folder.0.join("Soliq"), &root, "Soliq").unwrap();
    let extension = about(&folder.0.join("Soliq")).unwrap();
    (folder, root, extension)
}
const MODULE: &str = "CommonModules/Торговля/Ext/Module.bsl";

#[test]
fn a_new_extension_is_found_beside_the_configuration() {
    let (_folder, root, extension) = shop("found");
    let found = beside(&root);
    assert_eq!(found.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Soliq"], "the configuration itself is not an extension");
    assert_eq!(extension.prefix, "Soliq_", "names of its own methods");
}

#[test]
fn a_method_taken_into_an_extension_works_in_the_base() {
    let (folder, root, extension) = shop("works");
    let module = Path::new(MODULE);
    let text = std::fs::read_to_string(root.join(module)).unwrap();
    let taken = take(&extension, &root, module, (&text, ""), "ОсновнойСклад", Hook::Around).unwrap();
    assert_eq!(taken.text, "&Вместо(\"ОсновнойСклад\")\nФункция Soliq_ОсновнойСклад()\n\tВозврат ПродолжитьВызов();\nКонецФункции\n", "the text to begin with");
    assert_eq!(taken.line, 1, "the heading");
    assert!(is_adopted(&extension.root, module), "the object came with its method");

    let own = taken.text.replace("Возврат ПродолжитьВызов();", "Возврат \"склад расширения\";");
    let file = extension.root.join(module);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, &own).unwrap();
    let again = take(&extension, &root, module, (&text, &own), "ОсновнойСклад", Hook::Around).unwrap();
    assert!(!again.is_new && again.text == own, "a method is taken once");

    let base = folder.0.join("base.db").to_string_lossy().into_owned();
    let i = Interp::open(&root, &base).unwrap();
    i.add_extension(&Parcel::read(&extension.root).unwrap(), &extension.root.to_string_lossy()).unwrap();
    drop(i);
    let i = Interp::open_as(&root, &base, Login::Env).unwrap();
    assert_eq!(i.call_export("Торговля.ОсновнойСклад", vec![]).unwrap().text(), Value::str("склад расширения").text(), "the base runs the extension from its folder");
}

#[test]
fn a_procedure_may_be_waited_for_and_a_function_may_not() {
    let (_folder, root, extension) = shop("hooks");
    let module = Path::new("Documents/Реализация/Ext/ObjectModule.bsl");
    let text = std::fs::read_to_string(root.join(module)).unwrap();
    let after = take(&extension, &root, module, (&text, ""), "ОбработкаПроведения", Hook::After).unwrap();
    assert!(after.text.starts_with("&После(\"ОбработкаПроведения\")\nПроцедура Soliq_ОбработкаПроведения(Отказ, РежимПроведения)\n"), "{}", after.text);
    let change = take(&extension, &root, module, (&text, &after.text), "ПередЗаписью", Hook::Change).unwrap();
    assert!(change.text.contains("&ИзменениеИКонтроль(\"ПередЗаписью\")") && change.text.contains("СуммаДокумента = Товары.Итог"), "the body is there to be changed: {}", change.text);
    let trade = std::fs::read_to_string(root.join(MODULE)).unwrap();
    assert!(take(&extension, &root, Path::new(MODULE), (&trade, ""), "ОсновнойСклад", Hook::After).unwrap_err().contains("Вместо"), "functions give a value");
}

#[test]
fn the_configurator_switches_extensions_of_a_base() {
    let (folder, root, extension) = shop("asked");
    let (module, base) = (Path::new(MODULE), folder.0.join("base.db").to_string_lossy().into_owned());
    let text = std::fs::read_to_string(root.join(module)).unwrap();
    let own = take(&extension, &root, module, (&text, ""), "ОсновнойСклад", Hook::Around).unwrap().text.replace("ПродолжитьВызов()", "\"свой\"");
    let file = extension.root.join(module);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, own).unwrap();

    let store = || Interp::open_as(&root, &base, Login::Env).unwrap().call_export("Торговля.ОсновнойСклад", vec![]).unwrap().text();
    let switch = |is_on| settle(&root, &base, Login::Env, &asked([(extension.root.clone(), is_on)])).unwrap();
    switch(true);
    assert_eq!(store(), "свой", "a base that was not there is made with the extension");
    switch(false);
    assert_ne!(store(), "свой", "switched off");
    switch(true);
    assert_eq!(store(), "свой", "and on again");
}

#[test]
fn a_point_in_a_module_of_an_extension_stops() {
    use registr::debug::{Event, Studio, VAR};
    let (folder, root, extension) = shop("point");
    let (module, base) = (Path::new(MODULE), folder.0.join("base.db").to_string_lossy().into_owned());
    let text = std::fs::read_to_string(root.join(module)).unwrap();
    let file = extension.root.join(module);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, take(&extension, &root, module, (&text, ""), "ОсновнойСклад", Hook::Around).unwrap().text).unwrap();
    settle(&root, &base, Login::Env, &asked([(extension.root.clone(), true)])).unwrap();

    let name = "Soliq/ОбщийМодуль.Торговля";
    let studio = Studio::listen(vec![(name.to_string(), 3)], || {}).unwrap();
    let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).arg("call").arg(&root).arg(&base).arg("Торговля.ОсновнойСклад").env(VAR, studio.address()).spawn().unwrap();
    let levels = loop {
        match studio.events.recv_timeout(std::time::Duration::from_secs(20)).expect("the program is silent") { Event::Stopped(levels) => break levels, Event::Closed => panic!("it did not stop"), _ => {} }
    };
    let _ = program.kill();
    let _ = program.wait();
    assert_eq!((levels[0].module.as_str(), levels[0].line), (name, 3), "the line of the extension, not of the joined module");
}
