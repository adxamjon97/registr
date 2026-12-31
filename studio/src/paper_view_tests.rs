use super::*;
use registr::pages::Paged;
use registr::sheet::{Cell, Data, Row, Sheet};
use std::time::Instant;

/// A file of so many pages.
fn file(pages: usize) -> Vec<u8> {
    let rows = (0..pages * 60).map(|number| Row { cells: [(0, Cell { text: format!("Строка {number}").into(), ..Default::default() })].into(), ..Default::default() }).collect();
    registr::pdf::write(&Paged::of(&Sheet::new(Data { rows, ..Default::default() }), false), "Проба")
}
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("registr-paper-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf { let path = self.0.join(name); std::fs::write(&path, bytes).unwrap(); path }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn screen() -> Context { let ctx = Context::default(); ctx.set_fonts(crate::look::fonts()); ctx }
fn frame(view: &mut PaperView, ctx: &Context, events: Vec<egui::Event>) -> Asked {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))), events, max_texture_side: Some(8192), ..Default::default() };
    let mut asked = Asked::No;
    let _ = ctx.run_ui(input, |ui| { asked = view.draw(ui, crate::look::of(false)) });
    asked
}
/// Frames go on until it is so.
fn wait(view: &mut PaperView, ctx: &Context, ready: impl Fn(&PaperView) -> bool) {
    let start = Instant::now();
    while !ready(view) {
        assert!(start.elapsed() < Duration::from_secs(60), "nothing has come");
        frame(view, ctx, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn only_the_pages_that_are_seen_are_drawn() {
    let ctx = screen();
    let paper = Arc::new(Paper::open(file(12), "").unwrap());
    let count = paper.count();
    assert!(count >= 9, "pages: {count}");
    let mut view = PaperView::of(paper, "Договор", "");
    wait(&mut view, &ctx, |view| !view.leaves.is_empty() && !view.small.is_empty());
    assert!(view.leaves.len() <= 2 + 2 * NEAR, "kept pages: {}", view.leaves.len());

    view.go(count - 1);
    wait(&mut view, &ctx, |view| view.leaves.contains_key(&(count - 1)));
    assert!(!view.leaves.contains_key(&0), "the first page is forgotten");
    assert_eq!(view.page, count - 1, "the last page is the one that is read");
    view.go(usize::MAX);
    assert_eq!(view.goal, Some(count - 1), "there is nothing after the last page");
}
#[test]
fn a_page_is_drawn_again_for_another_zoom() {
    let ctx = screen();
    let mut view = PaperView::of(Arc::new(Paper::open(file(1), "").unwrap()), "", "a.pdf");
    wait(&mut view, &ctx, |view| view.leaves.contains_key(&0));
    let was = view.leaves[&0].picture.resolution()[0];
    view.closer(STEP);
    wait(&mut view, &ctx, |view| view.leaves.get(&0).is_some_and(|leaf| leaf.picture.resolution()[0] > was));
    // turning needs no drawing
    view.turn = 1;
    frame(&mut view, &ctx, vec![]);
    assert!(view.painter.as_ref().unwrap().waiting.is_empty(), "nothing is asked for");
}
#[test]
fn a_locked_file_asks_for_its_password() {
    let (ctx, dir) = (screen(), Folder::new("lock"));
    let sealed = Paper::open(file(1), "").unwrap().sealed("тайна").unwrap();
    let mut view = PaperView::open(&ctx, &dir.put("Акт.pdf", &sealed));
    wait(&mut view, &ctx, |view| matches!(view.state, State::Locked(_, false)));
    frame(&mut view, &ctx, vec![]);

    let enter = |text: &str| vec![egui::Event::Text(text.into()), egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
    frame(&mut view, &ctx, enter("другой"));
    wait(&mut view, &ctx, |view| matches!(view.state, State::Locked(_, true)));
    frame(&mut view, &ctx, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(Id::unique("pdf password")));
    frame(&mut view, &ctx, vec![]);
    frame(&mut view, &ctx, enter("тайна"));
    wait(&mut view, &ctx, |view| view.paper().is_some());
}
#[test]
fn a_file_that_is_no_document_says_so() {
    let (ctx, dir) = (screen(), Folder::new("bad"));
    let mut view = PaperView::open(&ctx, &dir.put("x.pdf", b"nothing"));
    wait(&mut view, &ctx, |view| matches!(view.state, State::Broken(_)));
    assert!(PaperView::reads(Path::new("Прайс.XLSX")) && !PaperView::reads(Path::new("Прайс.txt")), "kinds of files");
}
#[test]
fn it_is_saved_as_it_was_read() {
    let dir = Folder::new("save");
    let bytes = file(1);
    let mut view = PaperView::of(Arc::new(Paper::open(bytes.clone(), "").unwrap()), "Акт", "");
    view.save(dir.0.join("Акт"));
    assert_eq!(std::fs::read(dir.0.join("Акт.pdf")).unwrap(), bytes, "the saved file");
    assert!(view.said.unwrap().is_ok(), "it is said");
}
