use super::*;
use crate::app::tests::{Stand, stand_of};

fn wait(stand: &mut Stand) { stand.until(|app| app.tongue_ask.news.is_none()) }
fn module(stand: &Stand) -> String { std::fs::read_to_string(stand.dir.join("cfg/CommonModules/Торговля/Ext/Module.bsl")).unwrap() }

#[test]
fn a_configuration_of_1c_is_worth_asking() {
    assert!(is_worth_asking((0, 5)), "modules in Russian");
    assert!(!is_worth_asking((1, 5)), "somebody has begun in Uzbek");
    assert!(!is_worth_asking((0, 0)), "nothing is written yet");
}

#[test]
fn the_answer_no_changes_nothing() {
    let mut stand = stand_of("tongue-no", "../examples/savdo");
    let was = module(&stand);
    stand.app.count_modules();
    stand.until(|app| app.tongue_ask.first.is_some());
    stand.press(Key::Enter);
    assert!(!stand.app.tongue_ask.is_open(), "Enter takes the first answer");
    assert_eq!((module(&stand), stand.app.sight.tongue), (was, None), "the file and the view stay");
}

#[test]
fn files_become_uzbek_and_go_to_1c_in_russian() {
    let mut stand = stand_of("tongue-files", "../examples/savdo");
    let was = module(&stand);
    stand.app.count_modules();
    stand.until(|app| app.tongue_ask.first.is_some());
    stand.app.answer_first(First::Files);
    wait(&mut stand);
    assert!(!stand.app.tongue_ask.is_open(), "the question is over: {}", stand.app.status);
    assert!(module(&stand).contains("FunksiyaTamom"), "the file is in Uzbek");

    stand.app.ask_export();
    wait(&mut stand);
    let target = stand.dir.join("cfg-1c");
    let export = stand.app.tongue_ask.export.as_ref().unwrap();
    assert!(export.uzbek > 0, "modules in Uzbek are counted");
    assert_eq!((export.to, PathBuf::from(&export.folder)), (Some(Tongue::Russian), target.clone()), "Russian and a folder beside are offered");
    stand.press(Key::Enter);
    wait(&mut stand);
    assert!(matches!(stand.app.tongue_ask.export.as_ref().unwrap().stage, Stage::Done(_)), "written");
    assert_eq!(std::fs::read_to_string(target.join("CommonModules/Торговля/Ext/Module.bsl")).unwrap(), was, "1C gets what it gave");
    assert!(module(&stand).contains("FunksiyaTamom"), "the own file stays");

    stand.press(Key::Escape);
    assert!(!stand.app.tongue_ask.is_open(), "Esc closes the window");
    assert_eq!(beside(&stand.dir.join("cfg")), stand.dir.join("cfg-1c-2"), "a folder that is there is not offered");
}

#[test]
fn a_folder_with_files_is_refused() {
    let mut stand = stand_of("tongue-full", "../examples/savdo");
    stand.app.ask_export();
    wait(&mut stand);
    let export = stand.app.tongue_ask.export.as_mut().unwrap();
    assert_eq!((export.uzbek, export.to), (0, None), "there is nothing to translate");
    export.folder = stand.dir.to_string_lossy().into_owned();
    stand.press(Key::Enter);
    wait(&mut stand);
    let export = stand.app.tongue_ask.export.as_ref().unwrap();
    assert!(matches!(export.stage, Stage::Asks) && !export.error.is_empty(), "the window stays and says why");
}
