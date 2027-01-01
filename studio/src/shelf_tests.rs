//! The way of a person through the catalogue: a list, a download, a base, and a base that is renewed.
use super::*;
use eframe::egui::{Event, Modifiers, RawInput};
use registr::release;
use std::time::Instant;

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Folder {
    fn new(name: &str) -> Folder {
        let folder = Folder(std::env::temp_dir().join(format!("registr-shelf-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&folder.0);
        std::fs::create_dir_all(folder.0.join("source/store")).unwrap();
        release::new_key(&folder.0.join("key")).unwrap();
        folder
    }
    fn put_out(&self, versions: &[&str]) {
        let source = self.0.join("source");
        std::fs::write(source.join("store/Configuration.xml"), format!("<MetaDataObject><Configuration><Properties><Name>Торговля</Name><Synonym/><Version>{}</Version></Properties></Configuration></MetaDataObject>", versions[0])).unwrap();
        let all: Vec<String> = versions.iter().map(|version| format!(r#"{{"version":"{version}","date":"2027-01-20","platform":"0.1.0","changes":[{{"ru":"Новое {version}"}}]}}"#)).collect();
        std::fs::write(source.join("katalog.json"), format!(r#"{{"format":1,"configurations":[{{"id":"registr-store","name":"Торговля","folder":"store","icon":"store","title":{{"ru":"Registr: Store"}},"about":{{"ru":"Магазин"}},"versions":[{}]}}]}}"#, all.join(","))).unwrap();
        registr::catalogue::publish(&self.0.join("key"), &source.join("katalog.json"), &self.0.join("site")).unwrap();
    }
    fn open(&self, ctx: &Context, base: Option<Base>) -> Shelf {
        let mut settings = Settings::read(&self.0.join("none"));
        (settings.address, settings.key) = (self.0.join("site").to_string_lossy().into_owned(), release::public_key(&self.0.join("key")).unwrap());
        Shelf::at(ctx, &settings, base, self.0.join("kept"), self.0.join("homes"))
    }
}
fn frame(shelf: &mut Shelf, ctx: &Context, wide: f32, events: Vec<Event>) -> Option<Answer> {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, 540.0))), events, focused: true, ..Default::default() };
    let mut answer = None;
    ctx.run_ui(input, |ui| answer = shelf.draw(ui, look::of(false)).or(answer.take())).textures_delta.clear();
    answer
}
fn press(shelf: &mut Shelf, ctx: &Context, key: Key) -> Option<Answer> {
    frame(shelf, ctx, 760.0, vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }])
}
/// Draws until the work is done.
fn rest(shelf: &mut Shelf, ctx: &Context) -> Option<Answer> {
    let start = Instant::now();
    while shelf.work.is_some() {
        if let Some(answer) = frame(shelf, ctx, 760.0, vec![]) { return Some(answer) }
        assert!(start.elapsed() < Duration::from_secs(20), "the work does not end: {:?}", shelf.said);
        std::thread::sleep(Duration::from_millis(5));
    }
    frame(shelf, ctx, 760.0, vec![])
}

#[test]
fn a_base_is_made_from_the_catalogue_by_two_presses() {
    let folder = Folder::new("new");
    folder.put_out(&["1.0.0"]);
    let ctx = Context::default();
    let mut shelf = folder.open(&ctx, None);
    rest(&mut shelf, &ctx);
    assert_eq!(shelf.catalogue.configurations.len(), 1, "the list has come: {:?}", shelf.said);
    frame(&mut shelf, &ctx, 360.0, vec![]);
    assert!(press(&mut shelf, &ctx, Key::Enter).is_none(), "the first press takes the version");
    rest(&mut shelf, &ctx);
    let made = press(&mut shelf, &ctx, Key::Enter);
    let Some(Answer::Made(base)) = made else { panic!("no base: {:?}", shelf.said) };
    assert_eq!(base.name, "Registr  Store", "signs that a folder cannot have are gone");
    assert!(Path::new(&base.path).join("Configuration.xml").is_file(), "the base has its own copy");
    let Some(Answer::Made(second)) = press(&mut shelf, &ctx, Key::Enter) else { panic!("no second base") };
    assert_eq!(second.name, "Registr  Store 2", "the first folder is not touched");
    assert!(matches!(press(&mut shelf, &ctx, Key::Escape), Some(Answer::Back)), "the way back");
}

#[test]
fn a_base_is_renewed_and_told_about_it_once() {
    let folder = Folder::new("renew");
    folder.put_out(&["1.0.0"]);
    let ctx = Context::default();
    let mut shelf = folder.open(&ctx, None);
    rest(&mut shelf, &ctx);
    press(&mut shelf, &ctx, Key::Enter);
    rest(&mut shelf, &ctx);
    let Some(Answer::Made(base)) = press(&mut shelf, &ctx, Key::Enter) else { panic!("no base: {:?}", shelf.said) };
    assert!(newer(&shelf.catalogue, &base).is_none(), "the newest version has nothing to wait for");

    folder.put_out(&["1.1.0", "1.0.0"]);
    let mut shelf = folder.open(&ctx, Some(base.clone()));
    rest(&mut shelf, &ctx);
    assert_eq!(newer(&shelf.catalogue, &base).map(|found| found.2).as_deref(), Some("1.0.0"), "a newer version waits");
    press(&mut shelf, &ctx, Key::Enter);
    assert!(matches!(rest(&mut shelf, &ctx), Some(Answer::Renewed(_))), "renewed: {:?}", shelf.said);
    assert_eq!(release::about(Path::new(&base.path)).unwrap().2, "1.1.0", "the configuration of the base");
    assert!(newer(&shelf.catalogue, &base).is_none(), "nothing is left to renew");
}

#[test]
fn without_the_net_the_window_says_why_and_lets_go_on() {
    let folder = Folder::new("none");
    let ctx = Context::default();
    let mut shelf = folder.open(&ctx, None);
    rest(&mut shelf, &ctx);
    assert!(shelf.catalogue.configurations.is_empty() && shelf.said.as_ref().is_some_and(|said| said.1), "the reason is on the screen");
    assert!(press(&mut shelf, &ctx, Key::Enter).is_none(), "Enter does nothing without a list");
}
