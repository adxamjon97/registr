//! The mode of the main window: the configuration, the base on this computer, a module; which of them wins.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::window_mode::WindowMode;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// A copy of the small configuration with a property of the mode and a module of the application.
fn opened(name: &str, property: &str, module: &str) -> (Folder, Interp) {
    let folder = Folder(std::env::temp_dir().join(format!("registr-window-mode-{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&folder.0);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &folder.0);
    let file = folder.0.join("Configuration.xml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("<DefaultRunMode>", &format!("<MainClientApplicationWindowMode>{property}</MainClientApplicationWindowMode><DefaultRunMode>"))).unwrap();
    std::fs::create_dir_all(folder.0.join("Ext")).unwrap();
    std::fs::write(folder.0.join("Ext/ManagedApplicationModule.bsl"), module).unwrap();
    let interp = Interp::open(&folder.0, ":memory:").unwrap();
    (folder, interp)
}
fn copy(from: &Path, into: &Path) {
    std::fs::create_dir_all(into).unwrap();
    std::fs::read_dir(from).unwrap().flatten().for_each(|entry| {
        let target = into.join(entry.file_name());
        if entry.path().is_dir() { copy(&entry.path(), &target) } else { std::fs::copy(entry.path(), target).map(|_| ()).unwrap() }
    });
}

#[test]
fn configuration_names_the_mode() {
    let (_folder, interp) = opened("property", "Workplace", "");
    assert_eq!(interp.window_mode(), WindowMode::Workplace, "the property of the configuration");
}

#[test]
fn choice_on_this_computer_is_stronger_than_the_configuration() {
    let (_folder, interp) = opened("local", "Workplace", "");
    interp.set_local_window_mode(Some(WindowMode::Kiosk));
    assert_eq!(interp.window_mode(), WindowMode::Kiosk, "the setting of the base");
}

#[test]
fn module_has_the_last_word_before_the_start() {
    let (_folder, interp) = opened("module", "Normal", bsl_text! {
        |Процедура ПередНачаломРаботыСистемы(Отказ)
        |  КлиентскоеПриложение.УстановитьРежимОсновногоОкна(РежимОсновногоОкнаКлиентскогоПриложения.Киоск);
        |КонецПроцедуры
        |Процедура ПриНачалеРаботыСистемы()
        |  Сообщить(КлиентскоеПриложение.ПолучитьРежимОсновногоОкна() = РежимОсновногоОкнаКлиентскогоПриложения.Киоск);
        |КонецПроцедуры
        |
    });
    interp.set_local_window_mode(Some(WindowMode::Workplace));
    assert!(interp.begin_work().unwrap(), "the work begins");
    assert_eq!(interp.window_mode(), WindowMode::Kiosk, "the mode of the module");
    assert_eq!(*interp.messages.borrow(), ["Да"], "the module reads the mode");
}

#[test]
fn mode_stays_after_the_start() {
    let (_folder, interp) = opened("late", "Normal", bsl_text! {
        |Процедура ПриНачалеРаботыСистемы()
        |  КлиентскоеПриложение.УстановитьРежимОсновногоОкна(РежимОсновногоОкнаКлиентскогоПриложения.Киоск);
        |КонецПроцедуры
        |
    });
    let error = interp.begin_work().unwrap_err().to_string();
    assert!(error.contains("ПередНачаломРаботыСистемы"), "the error names the right event: {error}");
    assert_eq!(interp.window_mode(), WindowMode::Normal, "nothing has changed");
}

#[test]
fn metadata_tells_the_mode() {
    let (_folder, interp) = opened("metadata", "Kiosk", "Сообщить(Метаданные.РежимОсновногоОкнаКлиентскогоПриложения);\n");
    interp.begin_work().unwrap();
    assert_eq!(*interp.messages.borrow(), ["Киоск"], "the property in the metadata");
}

#[test]
fn sealed_code_is_known_only_by_the_code() {
    let sealed = registr::users::sealed_code("2580").unwrap();
    assert!(!sealed.contains("2580"), "the code is not in the text");
    assert!(registr::users::is_sealed_code("2580", &sealed), "the right code");
    assert!(!registr::users::is_sealed_code("0852", &sealed), "a wrong code");
}
