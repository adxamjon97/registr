use super::*;
use eframe::egui::{Context, Pos2, RawInput};

fn panel(folder: &Path) -> Panel {
    let mut panel = Panel::at(folder.join("android"), Arc::new(|| {}));
    panel.take(Path::new("/example/savdo"), Path::new("/example/savdo"), "Savdo");
    panel
}
fn folder(name: &str) -> PathBuf { std::env::temp_dir().join(format!("registr-pocket-{name}-{}", std::process::id())) }

#[test]
fn both_kinds_are_drawn() {
    let mut panel = panel(&folder("drawn"));
    let ctx = Context::default();
    crate::look::ready(&ctx, true);
    for kind in [Kind::Common, Kind::Own] {
        for wide in [1000.0, 560.0] {
            (panel.kind, panel.made) = (kind, Some("savdo.apk".into()));
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(wide, 640.0))), ..RawInput::default() };
            let _ = ctx.run_ui(input, |ui| panel.draw(ui, crate::look::of(true), "savdo.db"));
        }
    }
}
#[test]
fn what_was_written_comes_back() {
    let folder = folder("kept");
    let mut first = panel(&folder);
    (first.app.name, first.app.package, first.app.server) = ("Anvar Savdo".into(), "uz.example.savdo".into(), "https://app.example.ru".into());
    first.keep();
    let second = panel(&folder);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(second.app, first.app, "the same program for the same configuration");
}
#[test]
fn a_server_behind_https_is_seen_only_here() {
    assert_eq!(listens("https://app.example.ru"), "127.0.0.1:8088", "a web server stands before it");
    assert_eq!(listens("http://192.168.1.5:9000"), "0.0.0.0:9000", "the port of the address");
    assert_eq!(listens("http://server"), "0.0.0.0:80", "the usual port");
}
#[test]
fn a_wrong_package_is_said_at_once() {
    let mut panel = panel(&folder("wrong"));
    panel.app.package = "savdo".into();
    panel.build();
    assert!(!panel.is_busy, "no dialog is opened");
    assert!(matches!(panel.note, Some(Note::Bad(_))), "{:?}", panel.note);
}
