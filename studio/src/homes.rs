//! Tests of the window: the first page and the event journal.
use super::*;
use eframe::egui::{Event as In, PointerButton, Pos2, RawInput, Rect};
use registr::db::{Db, Sql};
#[path = "../../tests/shared/orders.rs"]
mod orders;

struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)> }
impl Person {
    fn at(dir: &Path, base: &str, who: Login) -> Person {
        let w = Work::begin(dir, base, "Проба", false, who).unwrap();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![] };
        p.wait();
        p
    }
    fn frame(&mut self, events: Vec<In>) {
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0)));
        let w = &mut self.w;
        let mut out = self.ctx.run_ui(RawInput { screen_rect, events, focused: true, ..Default::default() }, |ui| w.draw(ui));
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update { self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    fn wait(&mut self) { for _ in 0..4 { self.frame(vec![]) } }
    fn key(&mut self, modifiers: Modifiers, key: Key) { self.frame(vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.wait() }
    fn point(&mut self, pos: Pos2) { self.frame(vec![In::PointerMoved(pos)]); for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) } self.wait() }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0 == label) }
    #[track_caller]
    fn click(&mut self, label: &str) { let p = self.seen.iter().rev().find(|x| x.0 == label).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center(); self.point(p) }
    /// A line of the menu of the page: the same words are elsewhere too.
    #[track_caller]
    fn turn_piece(&mut self, label: &str) {
        let was = self.seen.clone();
        self.click("Настроить страницу");
        let at = self.seen.iter().find(|x| x.0 == label && !was.contains(x)).unwrap_or_else(|| panic!("{:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center();
        self.point(at)
    }
    fn meta(&self, n: &str) -> usize { self.w.i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
    fn log(&mut self) -> &mut Log { match &mut self.w.page { Page::Log(x) => x, _ => panic!("no journal: {}", self.w.note) } }
}
/// Orders, and lists of them on the first page.
fn made(name: &str, page: &str) -> (orders::Folder, String) {
    let d = orders::made(Path::new("../tests/forms"), name);
    let base = d.0.join("base.db").to_string_lossy().into_owned();
    if !page.is_empty() {
        for (n, title, table, column) in [("Заказы", "Заказы к отгрузке", "Документ.Заказ", "Номер"), ("Клиенты", "Наши клиенты", "Справочник.Клиенты", "Наименование")] {
            let f = d.0.join(format!("CommonForms/{n}/Ext"));
            std::fs::create_dir_all(&f).unwrap();
            std::fs::write(f.join("Form.xml"), format!(r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><Title><v8:item><v8:lang>ru</v8:lang><v8:content>{title}</v8:content></v8:item></Title><AutoTitle>false</AutoTitle><ChildItems><Table name="Список" id="1"><DataPath>Список</DataPath><ChildItems><LabelField name="Колонка" id="2"><DataPath>Список.{column}</DataPath></LabelField></ChildItems></Table></ChildItems><Attributes><Attribute name="Список" id="1"><Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute><Settings xsi:type="DynamicList"><ManualQuery>true</ManualQuery><QueryText>ВЫБРАТЬ Т.Ссылка, Т.{column} ИЗ {table} КАК Т</QueryText><MainTable>{}</MainTable></Settings></Attribute></Attributes></Form>"#, table.replace("Документ", "Document").replace("Справочник", "Catalog"))).unwrap();
        }
        std::fs::create_dir_all(d.0.join("Ext")).unwrap();
        std::fs::write(d.0.join("Ext/HomePageWorkArea.xml"), format!("<HomePageWorkArea xmlns:xr=\"x\"><WorkingAreaTemplate>TwoColumnsVariableWidth</WorkingAreaTemplate>{page}</HomePageWorkArea>")).unwrap();
    }
    registr::interp::Interp::open(&d.0, &base).unwrap().call_export("Начало.Заполнить", vec![]).unwrap();
    (d, base)
}
const PAGE: &str = "<LeftColumn><Item><Form>CommonForm.Заказы</Form><Height>6</Height></Item></LeftColumn><RightColumn><Item><Form>CommonForm.Клиенты</Form><Height>0</Height></Item><Item><Form>CommonForm.НетТакой</Form><Height>3</Height></Item></RightColumn>";

#[test]
fn the_first_page_without_settings() {
    let (d, base) = made("home_plain", "");
    let mut p = Person::at(&d.0, &base, Login::Env);
    assert!(p.w.homed && matches!(p.w.page, Page::Home(_)) && p.w.tabs.len() == 1 && p.w.over.is_empty());
    assert!(p.has("Начальная страница") && !p.has("Настроить страницу") && !p.has("Закрыть «Начальная страница»"));
    // there is something to press from the beginning, and it opens beside the page
    assert_eq!(p.w.often().len(), 4);
    let m = p.meta("Клиенты");
    p.w.visit(m, false);
    p.wait();
    assert_eq!((p.w.tabs.len(), p.w.at), (2, 1));
    p.w.open_selected();
    p.wait();
    // the page cannot be closed, by the keys either
    p.w.turn(0);
    p.wait();
    p.key(Modifiers::COMMAND, Key::W);
    assert!(matches!(p.w.page, Page::Home(_)) && p.w.tabs.len() == 2);
    // what was opened is there with its time
    let name = p.w.recent[0].1.clone();
    assert!(p.w.recent[0].2 > 0);
    p.click(&name);
    assert!(p.w.at == 1 && p.w.tabs.len() == 3 && !matches!(p.w.page, Page::Home(_)));
    // the others go, the page stays
    p.w.others(1);
    p.wait();
    assert_eq!((p.w.tabs.len(), p.w.at, p.w.rest), (2, 1, None));
    p.key(Modifiers::COMMAND, Key::W);
    assert!(p.w.tabs.len() == 1 && matches!(p.w.page, Page::Home(_)));
    // what is used comes to the front
    let last = p.meta("Заказ");
    for _ in 0..3 { p.w.count(home::Often::Open(last)) }
    assert_eq!(p.w.often()[0], home::Often::Open(last));
    // every way that opens something leaves the page alone
    p.w.go(m);
    assert_eq!((p.w.tabs.len(), p.w.at), (2, 1));
}
#[test]
fn a_section_begins_with_what_is_opened_most() {
    let (d, base) = made("home_section", "");
    let mut p = Person::at(&d.0, &base, Login::Env);
    let (clients, orders) = (p.meta("Клиенты"), p.meta("Заказ"));
    // this configuration has no subsystems: a section of two groups is made here
    p.w.parts[0].title = "Продажи".into();
    p.w.parts[0].groups = vec![("Покупатели".into(), vec![clients]), ("Документы".into(), vec![orders])];
    let all = 0;
    (p.w.section, p.w.side, p.w.peek) = (all, true, true);
    p.wait();
    // one time says nothing yet
    p.w.count(home::Often::Open(clients));
    p.wait();
    assert!(!p.has("Часто открываю"));
    p.w.count(home::Often::Open(clients));
    p.wait();
    assert!(p.has("Часто открываю"));
    assert_eq!(p.w.often_in(&p.w.parts[all]), [home::Often::Open(clients)]);

    // a folded group hides its lines and opens again
    let group = p.w.parts[all].groups[0].0.clone();
    let lines = p.seen.len();
    p.click(&group);
    assert!(p.w.folded.len() == 1 && p.seen.len() < lines);
    p.click(&group);
    assert!(p.w.folded.is_empty() && p.seen.len() == lines);

    // a thing is made without opening its list
    let name = title(&p.w.i, clients);
    let line = p.seen.iter().find(|x| x.0 == name && x.1.left() < 270.0).unwrap().1.center();
    p.frame(vec![In::PointerMoved(line)]);
    p.wait();
    p.click(&format!("Создать: {name}"));
    assert!(matches!(&p.w.page, Page::Form(f) if f.meta == clients) || matches!(p.w.page, Page::Own(..)), "{}", p.w.note);
}
#[test]
fn forms_of_the_configuration_are_on_the_first_page() {
    let (d, base) = made("home_forms", PAGE);
    let mut p = Person::at(&d.0, &base, Login::Env);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    p.w.i.refresh_lists();
    p.wait();
    let own = |p: &mut Person| if let Page::Home(h) = &mut p.w.page { h.all().map(|w| w.f.clone()).collect::<Vec<_>>() } else { panic!("{}", p.w.note) };
    assert_eq!(own(&mut p).iter().map(|f| p.w.i.form_title(f)).collect::<Vec<_>>(), ["Заказы к отгрузке", "Наши клиенты"]);
    assert_eq!(p.seen.iter().filter(|x| x.0 == "Открыть отдельно").count(), 2);
    // the forms work in their places: a row opens in a tab of its own
    let clients = own(&mut p)[1].clone();
    let k = inside(&clients).items.borrow().iter().position(|x| x.name == "Список").unwrap();
    assert!(p.w.i.count_rows(&clients, k).unwrap() > 0);
    p.w.i.stand(&clients, k, Some(0)).unwrap();
    p.w.i.choose_row(&clients, k, None).unwrap();
    p.w.asks();
    p.wait();
    assert!(p.w.tabs.len() == 2 && p.w.at == 1 && !matches!(p.w.page, Page::Home(_)), "{}", p.w.note);
    p.w.turn(0);
    p.wait();
    // «Открыть отдельно»: another one, the page keeps its own
    p.click("Открыть отдельно");
    assert!(p.w.tabs.len() == 3 && p.w.over.len() == 1, "{} {}", p.w.tabs.len(), p.w.note);
    p.w.turn(0);
    p.wait();
    assert_eq!(own(&mut p).len(), 2);
    // a form that is put away stays away the next time
    p.turn_piece("Наши клиенты");
    assert_eq!(own(&mut p).len(), 1, "{}", p.w.note);
    drop(p);
    let mut p = Person::at(&d.0, &base, Login::Env);
    assert_eq!(own(&mut p).len(), 1);
    p.turn_piece("Наши клиенты");
    assert_eq!(own(&mut p).len(), 2);
}
#[test]
fn the_journal_tells_what_was_done() {
    let (d, base) = made("journal", "");
    let mut p = Person::at(&d.0, &base, Login::Env);
    p.click("Журнал");
    assert_eq!((p.w.tabs.len(), p.w.at), (2, 1));
    let all = p.log().sentences();
    assert!(all.len() > 3 && all.iter().any(|s| s.starts_with("Создан ")) && all.iter().all(|s| !s.contains("ранзакц")), "{all:?}");
    // an error of a module, seen by its button; it comes by itself
    p.w.i.call_export("Начало.НетТакого", vec![]).unwrap_err();
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let was = p.log().sentences().len();
    p.log().again();
    p.wait();
    assert!(p.log().sentences().len() > was);
    // one event, its object, the whole history of the object
    let k = p.log().sentences().iter().position(|s| s.starts_with("Создан ")).unwrap();
    p.log().pick(k);
    p.wait();
    assert!(p.has("Вся история этого объекта"), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
    p.click("Вся история этого объекта");
    let own = p.log().sentences();
    assert!(!own.is_empty() && own.len() < 5, "{own:?}");
    p.log().pick(0);
    p.wait();
    p.click("Открыть объект");
    assert!(p.w.tabs.len() == 3 && !matches!(p.w.page, Page::Log(_)), "{}", p.w.note);
    // the journal is found in its tab
    p.click("Журнал");
    assert_eq!(p.w.at, 1);
    // nothing: why, and one button that brings everything back
    p.key(Modifiers::COMMAND, Key::F);
    p.frame(vec![In::Text("накладная 77".into())]);
    p.wait();
    std::thread::sleep(PAUSE + std::time::Duration::from_millis(50));
    p.wait();
    assert!(p.log().sentences().is_empty());
    p.click("Сбросить отбор");
    assert!(p.log().sentences().len() > was);
    // a file is written by parts
    let to = d.0.join("ж.csv");
    let Page::Log(x) = &mut p.w.page else { panic!() };
    x.save(&p.w.i, to.clone());
    for _ in 0..200 { if p.w.note.contains("сохран") { break } p.frame(vec![]) }
    assert!(std::fs::read_to_string(&to).unwrap().contains("Данные. Добавление"), "{}", p.w.note);
}
#[test]
fn only_who_has_the_right_sees_the_journal() {
    fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
    let (d, _) = made("journal_rights", "");
    let (cfg, base) = (d.0.join("rights"), d.0.join("rights.db").to_string_lossy().into_owned());
    copy(Path::new("../tests/rights"), &cfg);
    registr::interp::Interp::open(&cfg, &base).unwrap().call_export("Тест.Начать", vec![]).unwrap();
    for (name, password, sees) in [("Администратор", "Пароль1", true), ("Менеджер", "", false)] {
        let p = Person::at(&cfg, &base, Login::Name { name: name.into(), password: password.into() });
        assert!(p.has("Недавнее") || p.has("Начальная страница"));
        assert_eq!(p.has("Журнал"), sees, "{name}");
    }
}
/// `cargo test --release a_million_events_in_the_window -- --ignored --nocapture`
#[test]
#[ignore]
fn a_million_events_in_the_window() {
    let (d, base) = made("journal_long", "");
    { let i = registr::interp::Interp::open(&d.0, &base).unwrap(); i.events(&Default::default(), None, 1).unwrap(); }
    let c = Db::open(&registr::journal::file(&base)).unwrap();
    c.run("WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 1000000) INSERT INTO \"_Журнал\"(\"Дата\", \"Уровень\", \"Событие\", \"Пользователь\", \"ИмяПользователя\", \"Компьютер\", \"Приложение\", \"Сеанс\", \"Метаданные\", \"Данные\", \"ПредставлениеДанных\", \"Комментарий\", \"Транзакция\", \"Номер\", \"Статус\")
        SELECT ?1 - 1000000 + k, 2, '_$Data$_.Update', zeroblob(16), 'Сотрудник ' || (k % 40), 'sklad', '1CV8C', k / 500, 'Справочник.Клиенты', randomblob(32), 'Клиент номер ' || k, '', '', 0, 1 FROM n", &[Sql::Int(registr::value::now())]).unwrap();
    drop(c);
    let mut p = Person::at(&d.0, &base, Login::Env);
    let most = |what: &str, p: &mut Person, n: usize, ev: &mut dyn FnMut(usize) -> Vec<In>| { let (mut m, all) = (0.0f64, Instant::now()); for k in 0..n { let t = Instant::now(); p.frame(ev(k)); m = m.max(t.elapsed().as_secs_f64() * 1000.0) } println!("{what}: самый долгий кадр {m:.1} мс, всего {:.0} мс", all.elapsed().as_secs_f64() * 1000.0) };
    let t = Instant::now();
    p.w.to_journal();
    println!("открытие журнала: {:.1} мс", t.elapsed().as_secs_f64() * 1000.0);
    most("первые кадры", &mut p, 10, &mut |_| vec![]);
    let wheel = |y: f32| vec![In::PointerMoved(pos2(500.0, 400.0)), In::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, y), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }];
    most("прокрутка вниз", &mut p, 1000, &mut |_| wheel(-600.0));
    println!("прочитано строк: {}", p.log().sentences().len());
    p.key(Modifiers::COMMAND, Key::F);
    p.frame(vec![In::Text("номер 77 нет".into())]);
    p.wait();
    std::thread::sleep(PAUSE * 2);
    let t = Instant::now();
    let mut n = 0;
    let mut m = 0.0f64;
    loop { let one = Instant::now(); p.frame(vec![]); m = m.max(one.elapsed().as_secs_f64() * 1000.0); n += 1; if p.has("Сбросить отбор") { break } assert!(n < 5000) }
    println!("слова нет за 7 дней (600 000 событий): кадров {n}, самый долгий {m:.1} мс, всего {:.0} мс", t.elapsed().as_secs_f64() * 1000.0);
}
