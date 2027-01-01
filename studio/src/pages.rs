//! Tests of the window: pages of blocks among the first pages, their widths, the constructor with its undo, files and questions.
use super::*;
use eframe::egui::{Event as In, PointerButton, Pos2, RawInput, Rect};
use registr::pageboard::{Block, From, Press, What};

const TRADE: &str = include_str!("../../tests/shared/trade.bsl");
pub(super) struct Folder(pub PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)>, wide: f32 }
impl Person {
    fn at(d: &Folder, who: Login, wide: f32) -> Person {
        let w = Work::made(&d.0, &d.0.join("base.db").to_string_lossy(), "Проба", false, who, true).unwrap();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![], wide };
        p.rest();
        p
    }
    fn frame(&mut self, events: Vec<In>) {
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(self.wide, 760.0)));
        let w = &mut self.w;
        let mut out = self.ctx.run_ui(RawInput { screen_rect, events, focused: true, ..Default::default() }, |ui| w.draw(ui));
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update { self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    /// Until all blocks have their data: they come from another thread.
    fn rest(&mut self) {
        let began = Instant::now();
        loop { for _ in 0..3 { self.frame(vec![]) } if !matches!(&self.w.page, Page::Home(h) if h.board.as_ref().is_some_and(|b| b.busy())) { return } assert!(began.elapsed().as_secs() < 30); std::thread::sleep(std::time::Duration::from_millis(5)) }
    }
    fn press(&mut self, pos: Pos2, pressed: bool) { self.frame(vec![In::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0.starts_with(label)) }
    #[track_caller]
    fn place(&self, label: &str) -> Rect { self.seen.iter().find(|x| x.0 == label).or_else(|| self.seen.iter().find(|x| x.0.starts_with(label))).unwrap_or_else(|| panic!("no «{label}» among {:?}, {}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>(), self.w.note)).1 }
    #[track_caller]
    fn click(&mut self, label: &str) { let p = self.place(label).center(); self.frame(vec![In::PointerMoved(p)]); self.press(p, true); self.press(p, false); self.rest() }
    fn drag(&mut self, from: Pos2, to: Pos2) { self.frame(vec![In::PointerMoved(from)]); self.press(from, true); for k in 1..=4 { self.frame(vec![In::PointerMoved(from + (to - from) * (k as f32 / 4.0))]) } self.press(to, false); self.rest() }
    fn board(&mut self) -> &mut crate::page::Board { match &mut self.w.page { Page::Home(h) => h.board.as_mut().expect("no page of blocks"), _ => panic!("not the first page: {}", self.w.note) } }
    fn kinds(&mut self) -> Vec<What> { self.board().page.blocks.iter().map(|b| b.what).collect() }
    fn meta(&self, n: &str) -> usize { self.w.i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
}
/// The example with a week of sales, in a folder that goes away.
pub(super) fn shop(name: &str) -> Folder {
    fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } } }
    let d = Folder(std::env::temp_dir().join(format!("registr-{name}-{}", std::process::id())));
    copy(Path::new("../examples/savdo"), &d.0);
    let f = d.0.join("CommonModules/Торговля/Ext/Module.bsl");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap() + TRADE).unwrap();
    let i = Interp::open_as(&d.0, &d.0.join("base.db").to_string_lossy(), Login::Env).unwrap();
    let now = registr::value::now();
    i.call_export("Торговля.ЗаполнитьПример", vec![Value::Date(now - now.rem_euclid(registr::value::DAY) + 36_000)]).unwrap();
    d
}

#[test]
fn a_page_stands_in_the_first_tab() {
    let d = shop("page-seen");
    let mut p = Person::at(&d, Login::Env, 1280.0);
    assert!(p.has("Страница: Рабочее место руководителя") && p.has("Продажи: 300. на 50\u{a0}% больше, чем днём раньше"), "{:?}", p.seen);
    // four numbers in a row, two of them on a tablet, one on a phone
    let row = |p: &Person| ["Продажи: ", "Чеков: ", "Деньги в кассе: ", "Нам должны: "].map(|t| p.place(t)).iter().map(|r| r.top() as i32).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!(row(&p), 1);
    p.wide = 800.0;
    p.rest();
    assert_eq!(row(&p), 2);
    p.wide = 420.0;
    p.rest();
    assert_eq!(row(&p), 4);
    assert!(p.seen.iter().all(|x| x.1.right() <= 421.0), "{:?}", p.seen.iter().filter(|x| x.1.right() > 421.0).collect::<Vec<_>>());
    p.wide = 1280.0;
    p.rest();
    // a number leads to its list, a line of the ranking to its object, a button to a new document; the page stays in its tab
    p.click("Чеков: 2");
    let m = p.meta("Реализация");
    assert!(matches!(&p.w.page, Page::List(l) if l.feed.meta == m), "{}", p.w.note);
    p.w.to_home();
    p.rest();
    p.click("Чай 3");
    assert!(p.w.over.len() == 1 || matches!(&p.w.page, Page::Own(..)), "{}", p.w.note);
    p.w.over.clear();
    p.w.to_home();
    p.rest();
    p.click("Продажи: 300");
    assert!(matches!(&p.w.page, Page::Report(_)), "{}", p.w.note);
    p.w.to_home();
    p.rest();
    // the usual first page is kept as a choice
    p.click("Страница: Рабочее место руководителя");
    assert!(p.has("Создать страницу"));
}
#[test]
fn what_a_person_chose_is_there_next_time() {
    let d = shop("page-choice");
    let mut p = Person::at(&d, Login::Env, 1280.0);
    p.w.go_page(crate::page::Go::Turn(None), false);
    p.rest();
    assert!(p.has("Страница: Начальная страница"));
    drop(p);
    let mut p = Person::at(&d, Login::Env, 1280.0);
    assert!(p.has("Страница: Начальная страница"));
    p.w.go_page(crate::page::Go::Turn(Some(0)), false);
    p.rest();
    assert!(p.has("Продажи: 300"));
}
#[test]
fn the_constructor_changes_a_page() {
    let d = shop("page-made");
    let mut p = Person::at(&d, Login::Env, 1280.0);
    p.click("Настроить страницу");
    let was = p.kinds();
    // a press adds to the end, a drag to its place, both are taken back
    p.click("Текст");
    assert_eq!(p.kinds().last(), Some(&What::Text));
    let (from, to) = (p.place("Число").center(), p.place("Блок: Чеков").left_center() + vec2(8.0, 0.0));
    p.drag(from, to);
    assert_eq!(p.kinds()[..4], [What::Buttons, What::Number, What::Number, What::Number]);
    assert_eq!((p.kinds().len(), p.board().page.blocks[2].title.as_str()), (was.len() + 2, ""));
    // a block goes by a drag and by its buttons
    let (from, to) = (p.place("Блок: Деньги в кассе").center(), p.place("Блок: Продажи").left_center() + vec2(8.0, 0.0));
    p.drag(from, to);
    assert!(p.board().page.blocks[1].title.contains("Деньги в кассе"));
    p.click("Ниже");
    assert!(p.board().page.blocks[2].title.contains("Деньги в кассе"));
    p.click("12");
    assert_eq!(p.board().page.blocks[2].width, 12);
    p.click("Удалить блок");
    assert!(!p.has("Блок: Деньги в кассе"));
    assert!(p.w.page_changed());
    for _ in 0..6 { p.click("Отменить последнее действие") }
    assert!(p.kinds() == was && !p.w.page_changed() && !p.has("Отменить последнее действие"));
    // widths of other devices
    p.click("Телефон");
    assert!(p.place("Блок: Продажи").width() < 330.0);
    // unsaved work is asked about, then it is in the base and may be given back
    p.click("Блок: Чеков");
    p.click("Удалить блок");
    p.click("Закрыть конструктор");
    assert!(p.has("Не сохранять"));
    p.click("Отмена");
    assert!(!p.w.may_close());
    p.rest();
    assert!(p.has("Не записывать"));
    p.click("Отмена");
    p.click("Сохранить");
    assert!(p.has("Продажи: 300") && !p.has("Чеков"), "{}", p.w.note);
    assert_eq!(p.w.i.boards().unwrap()[0].origin, registr::pageboard::Origin::Changed);
    p.click("Настроить страницу");
    p.click("Вернуть страницу конфигурации");
    p.click("Вернуть");
    p.rest();
    if p.has("Не сохранять") { panic!() }
}
#[test]
fn a_page_goes_through_a_file_and_faults_have_words() {
    let d = shop("page-file");
    let mut p = Person::at(&d, Login::Env, 1280.0);
    let f = d.0.join("page.json");
    p.board().export(&f);
    let page = p.board().page.clone();
    p.w.go_page(crate::page::Go::Fresh, false);
    p.rest();
    assert!(p.board().page.blocks.is_empty());
    std::fs::write(d.0.join("foreign.json"), "{\"a\":1}").unwrap();
    p.board().import(&d.0.join("foreign.json"));
    assert_eq!(p.board().note.take().as_deref(), Some("Это не страница Registr"));
    p.board().import(&f);
    assert_eq!(p.board().page, page);
    p.rest();
    // one block has a fault, others live
    let mut own = page.clone();
    own.name = "Своя".into();
    own.blocks[1].from = From::Query("ВЫБРАТЬ Т.Нет ИЗ Справочник.Товары КАК Т".into());
    own.blocks.push(Block { title: "Куда".into(), press: Press::List("Справочник.Нет".into()), from: From::Query("ВЫБРАТЬ 7 КАК А".into()), compare: false, ..Block::new(What::Number) });
    let key = p.w.i.keep_board("", &own).unwrap();
    p.w.go_page(crate::page::Go::Again(key), false);
    p.rest();
    assert!(p.has("Чеков: 2") && p.has("Продажи: ") && !p.has("Продажи: 300"), "{:?}", p.seen);
}
#[test]
fn a_seller_sees_only_what_is_his() {
    let d = shop("page-roles");
    let i = Interp::open_as(&d.0, &d.0.join("base.db").to_string_lossy(), Login::Env).unwrap();
    i.add_user("Главный", "", &["Администратор"]).unwrap();
    i.add_user("Продавец", "", &["Продавец"]).unwrap();
    drop(i);
    let as_ = |n: &str| Login::Name { name: n.into(), password: String::new() };
    let p = Person::at(&d, as_("Продавец"), 1280.0);
    assert!(!p.has("Страница: ") && !p.has("Продажи: 300") && !p.has("Настроить страницу"), "{:?}", p.seen);
    let p = Person::at(&d, as_("Главный"), 1280.0);
    assert!(p.has("Продажи: 300"), "{:?}", p.seen);
}

#[test]
fn numbers_are_new_when_a_person_comes_back() {
    let folder = shop("page-back");
    let mut person = Person::at(&folder, Login::Env, 1280.0);
    person.click("Чеков: 2");
    assert!(!matches!(person.w.page, Page::Home(_)), "the list is open");
    let now = registr::value::now();
    person.w.i.call_export("Торговля.ЗаполнитьПример", vec![Value::Date(now - now.rem_euclid(registr::value::DAY) + 36_000)]).unwrap();
    person.w.to_home();
    person.rest();
    assert!(person.has("Чеков: 4"), "{:?}", person.seen);
}
