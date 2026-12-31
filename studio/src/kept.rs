//! Tests of the window: choices of a report are in the base, commands of the configuration are in the sections and menus.
use super::*;
use eframe::egui::{Event as In, PointerButton, Pos2, RawInput, Rect};
#[path = "../../tests/shared/actions.rs"]
mod actions;
#[path = "../../tests/shared/orders.rs"]
mod orders;

struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)> }
impl Person {
    fn at(d: &orders::Folder, base: &str) -> Person {
        let w = Work::open(&d.0, base, "Проба", false, Login::Env).unwrap();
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
    fn wait(&mut self) { for _ in 0..3 { self.frame(vec![]) } }
    fn point(&mut self, pos: Pos2, button: PointerButton) { self.frame(vec![In::PointerMoved(pos)]); for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }]) } self.wait() }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0 == label) }
    #[track_caller]
    fn click(&mut self, label: &str) { let p = self.seen.iter().find(|x| x.0 == label).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center(); self.point(p, PointerButton::Primary) }
    fn meta(&self, n: &str) -> usize { self.w.i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
    fn report(&mut self) -> &mut Window { match &mut self.w.page { Page::Report(x) => x, _ => panic!("no report: {}", self.w.note) } }
}
/// A folder that goes away, with a base of its own.
fn made(name: &str) -> (orders::Folder, String) { let d = orders::made(Path::new("../tests/forms"), name); let b = d.0.join("base.db").to_string_lossy().into_owned(); (d, b) }

#[test]
fn choices_of_a_report_move_into_the_base() {
    use registr::settings::Store;
    let (d, base) = made("kept");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    // what an earlier version has left in a file: the last choice and a variant of the person
    let m = p.meta("АнализПродаж");
    p.w.kept = d.0.join("reports");
    p.w.go(m);
    p.wait();
    let (mut s, now) = (p.report().s.clone(), registr::value::now());
    s.auto = false;
    let text = s.write(&p.w.i.cfg);
    p.w.go(0);
    p.w.i.db.batch("DELETE FROM \"_Настройки\"").unwrap();
    let file = p.w.kept.join(format!("{:016x}.txt", mark(&format!("{base}\nАнализПродаж"))));
    std::fs::create_dir_all(&p.w.kept).unwrap();
    std::fs::write(&file, format!("at\t{now}\npanel\t1\n{text}save\tМой\n{text}")).unwrap();
    p.w.go(m);
    p.wait();
    assert!(!p.report().s.auto, "{}", p.w.note);
    assert!(!file.exists() && file.with_extension("old").exists());
    let kept = |w: &Work, s| w.i.settings(s, "Отчет.АнализПродаж").unwrap().into_iter().map(|x| x.0).collect::<Vec<_>>();
    assert_eq!((kept(&p.w, Store::Reports), kept(&p.w, Store::Variants)), (vec!["Последний".to_string()], vec!["Мой".to_string()]));
    drop(p);
    // another computer: it has no files at all
    let mut p = Person::at(&d, &base);
    p.w.kept = d.0.join("nothing");
    p.w.go(m);
    p.wait();
    assert!(!p.report().s.auto, "{}", p.w.note);
    p.click("Авто");
    assert!(p.report().s.auto && !d.0.join("nothing").exists());
    p.w.go(0);
    p.w.go(m);
    assert!(p.report().s.auto);
}
#[test]
fn commands_are_in_the_section_and_in_the_menus() {
    let (d, base) = made("actions");
    actions::add(&d.0);
    // this module says something every time names of clients are shown
    let f = d.0.join("Catalogs/Клиенты/Ext/ManagerModule.bsl");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("Сообщить(\"поля\");", "")).unwrap();
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    p.w.i.messages.borrow_mut().clear();
    let order = p.meta("Заказ");
    p.w.go(order);
    p.wait();
    p.w.side = true;
    p.wait();
    assert!(!p.has("Лишняя") && !p.has("Скрытая") && p.has("Сводка дня"));
    p.click("Обменяться данными");
    assert_eq!(p.w.note, "Обмен: Неопределено Неопределено");
    // a section that has only a command shows it, and goes nowhere by itself
    p.click("Обмены");
    assert!(p.has("Обменяться данными") && !p.has("Очередь заказов"));
    // the form of an order: the words of the command stay on it
    let r = p.w.i.query("ВЫБРАТЬ ПЕРВЫЕ 1 З.Ссылка ИЗ Документ.Заказ КАК З", &Rc::new(registr::objects::Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    let Value::Ref(_, id) = r else { panic!() };
    p.w.open_object(order, Some(id));
    p.wait();
    p.click("Ещё");
    p.click("Напечатать ярлыки");
    assert!(p.w.over[0].error.as_ref().is_some_and(|e| e.1.iter().any(|t| t.starts_with("Ярлыки: 1 Заказ"))), "{:?}", p.w.over[0].error);
    // the form made from the metadata, and the row of a list
    p.w.over.clear();
    p.w.plain(order, Some(id));
    p.wait();
    p.click("Ещё");
    p.click("Повторить заказ");
    assert_eq!(p.w.note, "Повтор: Заказ");
    p.w.turn_to(Page::List(List::open(&p.w.i, order, "").unwrap().into()));
    if let Page::List(x) = &mut p.w.page { x.all(&p.w.i) }
    p.wait();
    p.point(pos2(600.0, 190.0), PointerButton::Secondary);
    p.click("Напечатать ярлыки");
    let n = if let Page::List(x) = &p.w.page { x.feed.count } else { 0 };
    assert!(n > 1);
    assert_eq!(p.w.note, format!("Ярлыки: {n} Заказ Неопределено"));
}
/// What is drawn changes at once, in what is open already, too. A text that is Russian and has a translation is one that was made too early.
#[test]
fn the_window_speaks_another_language_at_once() {
    use registr::tr::{tr, within};
    let (d, base) = made("speaks");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let (order, report) = (p.meta("Заказ"), p.meta("АнализПродаж"));
    // names of the configuration and titles of its forms are the same words now and then: they are not ours
    let own: std::collections::HashSet<String> = p.w.i.cfg.objects.iter().flat_map(|o| o.fields.iter().chain(o.tabs.iter().flat_map(|t| &t.fields)).filter(|f| f.role != registr::meta::Role::Std || !f.title.is_empty()).map(|f| f.label()).chain(o.tabs.iter().map(|t| t.label()))).chain(["Число", "Итого", "Строки"].map(Into::into)).collect();
    let mut late = vec![];
    for lang in ["uz", "en", "ru"] {
        within(lang, || {
            for at in ["list", "form", "settings", "keys", "users", "report"] {
                match at {
                    "list" => { p.w.over.clear(); p.w.go(order) }
                    "form" => for key in [egui::Key::ArrowDown, egui::Key::Enter] { for pressed in [true, false] { p.frame(vec![In::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }]) } p.wait() },
                    "settings" => p.w.menu = Some(tabs::Menu::Settings),
                    "keys" => p.w.help = true,
                    "users" => { p.w.help = false; p.w.to_access() }
                    _ => p.w.go(report),
                }
                p.w.speak();
                p.wait();
                if lang != "ru" { late.extend(p.seen.iter().filter(|x| tr(&x.0) != x.0 && !own.contains(&x.0)).map(|x| format!("{lang} {at}: {}", x.0))) }
            }
            assert!(p.has(["Sozlamalar", "Settings", "Настройки"][["uz", "en", "ru"].iter().position(|x| *x == lang).unwrap()]), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
        });
    }
    assert!(late.is_empty(), "{}", late.join("\n"));
}
#[test]
fn a_list_is_filtered_counted_and_remembered() {
    let (d, base) = made("filters");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let order = p.meta("Заказ");
    let list = |p: &mut Person| -> (usize, bool) { p.w.over.clear(); p.w.turn_to(Page::List(List::open(&p.w.i, order, "").unwrap().into())); p.wait(); if let Page::List(x) = &p.w.page { (x.feed.count, x.feed.narrowed()) } else { panic!() } };
    let count = |p: &Person| if let Page::List(x) = &p.w.page { x.feed.count } else { panic!() };
    let (all, on) = list(&mut p);
    assert!(all > 1 && !on && !p.has(&format!("Итого: {all}")) && !p.has("Сбросить"));
    // the totals come from another connection
    let settle = |p: &mut Person| for _ in 0..200 { p.wait(); if p.has(&format!("Итого: {}", count(p))) { return } std::thread::sleep(std::time::Duration::from_millis(10)) };
    p.click("Проведён");
    let posted = count(&p);
    p.click("Не проведён");
    let waits = count(&p);
    assert_eq!(posted + waits, all);
    let some = if posted > 0 { p.click("Проведён"); posted } else { waits };
    settle(&mut p);
    assert!(p.has(&format!("Итого: {some}")) && p.has("Сбросить"));
    // a column of two others
    p.click("Колонка с расчётом");
    p.click("Показать колонку");
    assert!(p.has("Упорядочить: Расчёт"), "{:?}", p.w.note);
    p.click("Печать Ctrl+P");
    assert!(p.w.preview.take().is_some(), "{}", p.w.note);
    // the same person comes back
    drop(p);
    let mut p = Person::at(&d, &base);
    assert_eq!(list(&mut p), (some, true));
    assert!(p.has("Упорядочить: Расчёт"));
    p.click("Сбросить");
    assert_eq!(count(&p), all);
    assert_eq!(list(&mut p), (all, false));
}
#[test]
fn a_card_posts_and_takes_it_back() {
    let (d, base) = made("card");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let order = p.meta("Заказ");
    let id = { let f = registr::feed::Feed::open(&p.w.i, order).unwrap(); (0..f.count).find_map(|k| { let (v, n) = f.line(&p.w.i, k).unwrap().unwrap(); (v[n].posted && !v[n].marked).then(|| v[n].id) }) };
    let first = { let f = registr::feed::Feed::open(&p.w.i, order).unwrap(); let (v, n) = f.line(&p.w.i, 0).unwrap().unwrap(); v[n].id };
    p.w.plain(order, Some(id.unwrap_or(first)));
    p.wait();
    if id.is_none() { p.click("Провести") }
    assert!(p.has("Проведён"), "{}", p.w.note);
    p.click("Отменить проведение");
    p.wait();
    assert!(p.has("Не проведён") && p.has("Провести"), "{}", p.w.note);
}
/// The list of a form of the configuration has the same filters and totals.
#[test]
fn a_list_of_a_form_is_filtered_and_counted_too() {
    let (d, base) = made("formed");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let order = p.meta("Заказ");
    let open = |p: &mut Person| { p.w.go(order); p.wait(); assert!(matches!(p.w.page, Page::Own(..)), "{}", p.w.note) };
    let total = |p: &mut Person, n: usize| { for _ in 0..100 { p.wait(); std::thread::sleep(std::time::Duration::from_millis(5)) } let t = format!("Итого: {n}"); assert!(p.has(&t), "{t}: {:?} {}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>(), p.w.note) };
    open(&mut p);
    assert!(p.has("Проведён") && p.has("Период") && !p.has("Сбросить") && !p.seen.iter().any(|x| x.0.starts_with("Итого")));
    p.click("Проведён");
    total(&mut p, 3);
    let Page::Own(_, w) = &p.w.page else { panic!() };
    let t = { let f = &w.f; let k = registr::form::form(f).items.borrow().iter().position(|x| x.what == registr::form::What::Table).unwrap(); p.w.i.list_tally(f, k, &["СуммаДокумента".into()]).unwrap() };
    assert_eq!((t.count, t.all, t.sums[0].1.normalize().to_string()), (3, 3, "9000".into()));
    p.click("Не проведён");
    p.wait();
    assert!(!p.seen.iter().any(|x| x.0.starts_with("Итого")) && p.has("Сбросить"));
    p.click("Проведён");
    // the form has a field «Только срочные» of its own, so ours is not there
    assert!(!p.has("Срочный: Да") && p.has("Клиент"));
    let table = |p: &Person| { let Page::Own(_, w) = &p.w.page else { panic!() }; (w.f.clone(), registr::form::form(&w.f).items.borrow().iter().position(|x| x.what == registr::form::What::Table).unwrap()) };
    // a column of two others with its total, and none when the person does not want it
    p.click("Колонка с расчётом");
    p.click("Показать колонку");
    total(&mut p, 3);
    assert!(p.has("Расчёт"), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
    let (f, k) = table(&p);
    let first = p.w.i.list_calc(&f, k, 0).unwrap().0;
    let by = |p: &Person| p.w.i.list_tally(&f, k, &["СуммаДокумента".into(), registr::feed::CALC.into()]).unwrap().sums[1].1;
    assert!(first > 0.into() && by(&p) >= first);
    let head = |p: &Person| p.seen.iter().find(|x| x.0 == "Расчёт").unwrap().1.center();
    let at = head(&p);
    p.point(at, PointerButton::Primary);
    let (a, b) = (p.w.i.list_calc(&f, k, 0).unwrap().0, p.w.i.list_calc(&f, k, 2).unwrap().0);
    assert!(a <= b && p.w.i.list_bar(&f, k).by_calc == Some(false));
    let at = head(&p);
    p.point(at, PointerButton::Secondary);
    p.click("Не считать итог");
    assert!(!p.w.i.list_bar(&f, k).adds(registr::feed::CALC, "Расчёт") && p.w.i.list_bar(&f, k).adds("СуммаДокумента", "Сумма"));
    // the paper has the filter in words and the totals
    for pressed in [true, false] { p.frame(vec![In::Key { key: Key::P, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND }]) }
    p.wait();
    let sheet = p.w.paper.take().unwrap_or_else(|| panic!("{}", p.w.note)).0;
    p.wait();
    let text = registr::sheet::sheet(&sheet).unwrap().data.borrow().rows.iter().map(|r| r.cells.iter().map(|c| c.1.text.clone()).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join("\n");
    assert!(text.contains("Проведён") && text.contains("Итого: 3") && text.contains("Расчёт") && text.replace('\u{a0}', " ").contains("9 000,00"), "{text:?}");
    // only the orders of one client
    p.click("Клиент");
    let one = p.w.i.offer(&registr::choice::Wish { metas: vec![p.meta("Клиенты")], ..Default::default() }, "", 1).unwrap().remove(0).text;
    p.click(&one);
    p.wait();
    let n = p.w.i.count_rows(&f, k).unwrap();
    assert!(n < 3 && p.w.i.list_bar(&f, k).only.len() == 1, "{n}");
    drop(p);
    let mut p = Person::at(&d, &base);
    open(&mut p);
    let (f, k) = table(&p);
    assert!(p.w.i.count_rows(&f, k).unwrap() == n && p.w.i.list_bar(&f, k).only[0].2 == one && p.has("Расчёт"));
    p.click("Сбросить");
    p.wait();
    assert!(!p.has("Сбросить") && p.has("Расчёт"));
}
/// What a person does in the window is counted only when the base counts, by names of the configuration.
#[test]
fn the_window_counts_what_is_used() {
    let (d, base) = made("usage");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let (order, clients, report) = (p.meta("Заказ"), p.meta("Клиенты"), p.meta("АнализПродаж"));
    let walk = |p: &mut Person| {
        for m in [order, clients, report] { p.w.go(m); p.wait() }
        p.w.go(clients);
        p.wait();
        p.click("Упорядочить: Код");
        if let Page::List(x) = &mut p.w.page { x.only_this(&p.w.i) }
        // the form of the configuration over the list, closed at once; then the one made from the metadata
        let r = p.w.i.query("ВЫБРАТЬ ПЕРВЫЕ 1 З.Ссылка ИЗ Документ.Заказ КАК З", &Rc::new(registr::objects::Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
        let Value::Ref(_, id) = r else { panic!() };
        p.w.open_object(order, Some(id));
        p.wait();
        p.w.try_go(Leave::Top);
        p.wait();
        p.w.plain(order, Some(id));
        p.wait();
        p.click("Ещё");
        p.click("Скопировать ссылку");
        p.w.go(order);
        p.wait();
        p.w.i.flush_usage().unwrap();
    };
    walk(&mut p);
    assert!(p.w.i.usage_mine().unwrap().is_empty());
    p.w.i.set_usage(true).unwrap();
    walk(&mut p);
    let t = p.w.i.usage_by_words("show").unwrap();
    for x in ["Список Документ.Заказ\t\tОткрытие\t", "Список Справочник.Клиенты\t\tОткрытие\t", "Отчет Отчет.АнализПродаж\t\tОткрытие\t1", "Список Справочник.Клиенты\tКод\tСортировка\t1", "Список Справочник.Клиенты\tКод\tОтбор\t1",
        "Форма Документ.Заказ.Форма.ФормаДокумента\t\tОткрытие\t1", "Форма Документ.Заказ.Форма.ФормаДокумента\t\tЗакрытоСразу\t1", "Форма Документ.Заказ\t\tОткрытие\t1", "Форма Документ.Заказ\t\tЗакрытоСразу\t1", "Форма Документ.Заказ\tlink\tЕще\t1"] { assert!(t.contains(x), "{x}\n{t}") }
}
/// A filter that is set again and again is offered for good, in a list the window makes and in one of a form; an undo takes it back.
#[test]
fn a_usual_filter_is_offered_to_stay() {
    let (d, base) = made("habit");
    let mut p = Person::at(&d, &base);
    p.w.i.call_export("Начало.Заполнить", vec![]).unwrap();
    let order = p.meta("Заказ");
    let one = p.w.i.offer(&registr::choice::Wish { metas: vec![p.meta("Клиенты")], ..Default::default() }, "", 1).unwrap().remove(0);
    let pick = |p: &mut Person| { p.click("Клиент"); p.click(&one.text); p.wait() };
    let ask = format!("Вы часто выбираете здесь «Клиент: {}». Всегда открывать так?", one.text);
    let plain = |p: &mut Person| { p.w.over.clear(); p.w.turn_to(Page::List(List::open(&p.w.i, order, "").unwrap().into())); p.wait() };
    let only = |p: &Person| if let Page::List(x) = &p.w.page { x.feed.ask.only.len() } else { panic!() };
    plain(&mut p);
    let walk = |p: &mut Person, n: usize| for _ in 0..n { if p.has("Сбросить") { p.click("Сбросить") } pick(p) };
    // nobody is watched until it is turned on
    walk(&mut p, 5);
    assert!(!p.has(&ask));
    p.w.i.set_usage(true).unwrap();
    walk(&mut p, 4);
    assert!(!p.has(&ask));
    walk(&mut p, 1);
    assert!(p.has(&ask), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
    p.click("Да");
    let stays = format!("Теперь список открывается с отбором «Клиент: {}».", one.text);
    assert!(p.has(&stays) && only(&p) == 1);
    // the last filters were none, the list opens with it all the same, and says so when it is taken off
    p.click("Сбросить");
    let off = format!("Этот список открывается с отбором «Клиент: {}».", one.text);
    assert!(only(&p) == 0 && p.has(&off));
    p.click("Оставить");
    assert!(!p.has(&off));
    plain(&mut p);
    assert!(only(&p) == 1 && !p.has(&off) && !p.has(&ask));
    p.click("Сбросить");
    p.click("Больше не нужно");
    plain(&mut p);
    assert!(only(&p) == 0 && !p.has(&off) && !p.has(&ask));
    // the list of a form has habits of its own; an undo leaves it as it was
    p.w.go(order);
    p.wait();
    assert!(matches!(p.w.page, Page::Own(..)));
    walk(&mut p, 5);
    // one thing a day: the other one was offered today
    assert!(!p.has(&ask));
    p.w.i.db.batch("DELETE FROM \"_Настройки\" WHERE \"Объект\" = 'предложено'").unwrap();
    walk(&mut p, 1);
    assert!(p.has(&ask), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
    p.click("Сбросить");
    assert!(p.has(&ask));
    p.click("Да");
    let on = |p: &Person| { let Page::Own(_, w) = &p.w.page else { panic!() }; let k = registr::form::form(&w.f).items.borrow().iter().position(|x| x.what == registr::form::What::Table).unwrap(); p.w.i.list_bar(&w.f, k).only.len() };
    assert!(p.has(&stays) && on(&p) == 1);
    p.click("Вернуть");
    assert!(!p.has(&stays) && !p.has(&ask) && on(&p) == 0);
    drop(p);
    let mut p = Person::at(&d, &base);
    p.w.go(order);
    p.wait();
    assert!(on(&p) == 0 && !p.has(&ask));
}
