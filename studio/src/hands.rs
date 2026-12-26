//! Tests of the window: rows by the keyboard, cells of a spreadsheet, menus of the right button, links.
use super::*;
use eframe::egui::{Event as In, OutputCommand, PointerButton, Pos2, RawInput, Rect};
#[path = "../../tests/shared/orders.rs"]
mod orders;

const CTRL: Modifiers = Modifiers::COMMAND;
const NO: Modifiers = Modifiers::NONE;
struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)>, clip: String }
impl Person {
    fn at(name: &str) -> (orders::Folder, Person) {
        let d = orders::made(Path::new("../tests/forms"), name);
        // a menu and keys of its own
        let f = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
        let t = std::fs::read_to_string(&f).unwrap();
        let t = t.replacen(r#"<DataPath>Объект.Товары</DataPath>"#, r#"<DataPath>Объект.Товары</DataPath><ContextMenu name="ТоварыМеню" id="70"><ChildItems><Button name="МенюСкидка" id="71"><Type>CommandBarButton</Type><CommandName>Form.Command.Скидка</CommandName></Button></ChildItems></ContextMenu>"#, 1);
        let t = t.replacen("<Action>Скидка</Action>", "<Action>Скидка</Action><Shortcut>Ctrl+Shift+D</Shortcut>", 1);
        let t = t.replacen(r#"<InputField name="Клиент" id="3">"#, r#"<Button name="Справка" id="72"><Type>UsualButton</Type><CommandName>Form.StandardCommand.Help</CommandName></Button><LabelDecoration name="Подсказка" id="73"><Title formatted="true"><v8:item><v8:lang>ru</v8:lang><v8:content>См. &lt;link e1cib/list/Справочник.Клиенты&gt;клиентов&lt;/&gt;</v8:content></v8:item></Title></LabelDecoration><InputField name="Клиент" id="3"><Shortcut>Alt+K</Shortcut>"#, 1);
        std::fs::write(&f, t).unwrap();
        let w = Work::open(&d.0, ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![], clip: String::new() };
        p.wait();
        (d, p)
    }
    fn frame(&mut self, events: Vec<In>) {
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0)));
        let w = &mut self.w;
        let mut out = self.ctx.run_ui(RawInput { screen_rect, events, focused: true, ..Default::default() }, |ui| w.draw(ui));
        out.textures_delta.clear();
        for c in &out.platform_output.commands { if let OutputCommand::CopyText(t) = c { self.clip = t.clone() } }
        if let Some(u) = out.platform_output.accesskit_update { self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    fn wait(&mut self) { for _ in 0..4 { self.frame(vec![]) } }
    fn key(&mut self, modifiers: Modifiers, key: Key) { self.frame(vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); self.frame(vec![In::ModifiersChanged(NO)]); self.wait() }
    fn press(&mut self, k: Key) { self.key(NO, k) }
    fn write(&mut self, t: &str) { self.frame(vec![In::Text(t.into())]); std::thread::sleep(std::time::Duration::from_millis(170)); self.wait() }
    /// Gives how many frames it took and how long the longest was, in milliseconds.
    fn paste(&mut self, t: &str) -> (usize, u128) {
        let (mut n, mut most, mut ev) = (0, 0, vec![In::Paste(t.into())]);
        loop {
            let since = Instant::now();
            self.frame(std::mem::take(&mut ev));
            (n, most) = (n + 1, most.max(since.elapsed().as_millis()));
            if !self.w.over.last().is_some_and(Managed::pasting) { break }
        }
        self.wait();
        (n, most)
    }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0 == label && x.1.left() > 50.0) }
    fn place(&self, label: &str) -> Pos2 { self.seen.iter().find(|x| x.0 == label && x.1.left() > 50.0).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center() }
    fn point(&mut self, pos: Pos2, button: PointerButton) { self.frame(vec![In::PointerMoved(pos)]); for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button, pressed, modifiers: NO }]) } self.wait() }
    #[track_caller]
    fn click(&mut self, label: &str) { let p = self.place(label); self.point(p, PointerButton::Primary) }
    fn meta(&self, n: &str) -> usize { self.w.i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
    /// A new order in its own form.
    fn order(&mut self) { let m = self.meta("Заказ"); self.w.go(m); self.wait(); self.press(Key::Insert); assert_eq!(self.w.over.len(), 1, "{}", self.w.note) }
    fn cell(&self, name: &str, row: usize) -> String { let f = &self.w.over[0].f; let k = inside(f).items.borrow().iter().position(|x| x.name == name).unwrap(); self.w.i.show_text(f, k, Some(row)).replace('\u{a0}', "") }
    fn rows(&self) -> usize { let f = &self.w.over[0].f; let k = inside(f).items.borrow().iter().position(|x| x.name == "Товары").unwrap(); self.w.i.count_rows(f, k).unwrap() }
    fn names(&self) -> String { (0..self.rows()).map(|r| self.cell("ТоварыТовар", r)).collect::<Vec<_>>().join(" ") }
}

#[test]
fn cells_of_a_spreadsheet_come_into_the_form() {
    let (_d, mut p) = Person::at("cells");
    p.order();
    p.press(Key::Insert);
    assert_eq!(p.rows(), 1);
    p.paste("Кольцо\t2\r\nцепь\t1,5\r\nКоробка\tдва\r\nСерьги\t1\r\n");
    assert_eq!((p.rows(), p.cell("ТоварыСумма", 1).as_str()), (4, "3600,75"));
    let e = p.w.over[0].error.clone().unwrap();
    assert!(e.0 == "Вставлено не всё" && e.1.iter().any(|t| t.contains("Строка 3, «Товар»: «Коробка» не найдено") && t.contains("«два» не число")), "{e:?}");
    // the cells that were not taken wait with their texts, and the form is not written while they do
    p.key(CTRL, Key::S);
    assert!(p.w.over[0].error.as_ref().is_some_and(|e| e.0 == "Проверьте поля"), "{:?}", p.w.over[0].error);
    // rows are taken out, moved and copied with nothing typed
    p.press(Key::Home);
    p.press(Key::Delete);
    assert_eq!(p.names(), "Цепь  Серьги");
    p.key(Modifiers::CTRL | CTRL | Modifiers::SHIFT, Key::ArrowDown);
    assert_eq!(p.names(), " Цепь Серьги");
    // the text goes with its row
    p.key(CTRL, Key::A);
    p.frame(vec![In::Copy]);
    p.wait();
    assert_eq!(p.clip, "\t0,00\t0,00\t0,00\nЦепь\t1,50\t2 400,50\t3 600,75\nСерьги\t1,00\t990,00\t990,00".replace("0,00\t0,00\t0,00", &format!("{}\t{}\t{}", p.cell("ТоварыКоличество", 0), p.cell("ТоварыЦена", 0), p.cell("ТоварыСумма", 0))).replace("2 400", "2\u{a0}400").replace("3 600", "3\u{a0}600"));
    // a paste of what was copied here passes over the column nobody types in
    p.press(Key::End);
    let t = "Цепь\t4\nСерьги\t5".to_string();
    p.paste(&t);
    assert_eq!((p.rows(), p.cell("ТоварыКоличество", 2).as_str(), p.cell("ТоварыКоличество", 3).as_str()), (4, "4,00", "5,00"));
    p.key(CTRL, Key::Z);
    assert_eq!((p.rows(), p.names().as_str()), (3, " Цепь Серьги"));
    assert_eq!(p.w.note, "Вставка отменена");
}
#[test]
fn five_thousand_rows_do_not_stop_the_window() {
    let (_d, mut p) = Person::at("many");
    p.order();
    p.press(Key::Insert);
    let t: String = (0..5000).map(|n| format!("{}\t{}\t{},50\n", ["Кольцо", "Цепь", "серьги"][n % 3], n % 9 + 1, n)).collect();
    let since = Instant::now();
    let (n, most) = p.paste(&t);
    println!("5000 rows with events: {} ms in {n} frames, the longest {most} ms", since.elapsed().as_millis());
    assert_eq!((p.rows(), p.cell("ТоварыТовар", 4999).as_str(), p.cell("ТоварыЦена", 4999).as_str()), (5000, "Цепь", "4999,50"));
    assert!(p.w.over[0].error.is_none(), "{:?}", p.w.over[0].error);
    // the same into the form made from the metadata
    p.w.over.clear();
    let m = p.meta("Заказ");
    p.w.plain(m, None);
    p.wait();
    p.press(Key::Insert);
    let since = Instant::now();
    p.paste(&t);
    println!("5000 rows into a plain form: {} ms", since.elapsed().as_millis());
    let since = Instant::now();
    p.wait();
    println!("a frame of it: {} ms", since.elapsed().as_millis() / 4);
    let Page::Form(f) = &p.w.page else { panic!() };
    assert!(f.tabs[0].rows.len() == 5001 && f.first_bad().is_none(), "{}", p.w.note);
    p.key(CTRL, Key::Z);
    let Page::Form(f) = &p.w.page else { panic!() };
    assert_eq!(f.tabs[0].rows.len(), 2);
}
#[test]
fn keys_and_menus_of_a_form() {
    let (_d, mut p) = Person::at("keys");
    p.order();
    // a button that can do nothing is not there
    assert!(!p.has("Справка") && p.has("Скидка 10%"));
    // the key of the field, then emptying it
    p.key(Modifiers::ALT, Key::K);
    p.write("ка");
    p.press(Key::Enter);
    let client = |p: &Person| { let f = &p.w.over[0].f; let v = p.w.i.main_value(f).unwrap(); p.w.i.text(&p.w.i.get(&v, "клиент").unwrap()).unwrap() };
    assert_eq!(client(&p), "ИП Каримов № 2");
    p.key(Modifiers::ALT, Key::K);
    p.key(Modifiers::SHIFT, Key::F4);
    assert_eq!(client(&p), "");
    // the key of the command: there are no goods yet
    p.key(Modifiers::CTRL | CTRL | Modifiers::SHIFT, Key::D);
    assert_eq!(p.w.asked.len(), 1);
    p.press(Key::Enter);
    p.press(Key::Insert);
    p.paste("Кольцо\t2\nЦепь\t1");
    p.press(Key::F9);
    assert_eq!(p.names(), "Кольцо Цепь Цепь");
    // the menu of a row: what the form has itself, then what every table has
    p.press(Key::Escape);
    let at = p.place("Кольцо");
    p.point(at, PointerButton::Secondary);
    assert!(p.has("Удалить") && p.has("По возрастанию") && p.has("Очистить"), "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
    p.click("Удалить");
    assert_eq!(p.names(), "Цепь Цепь");
    let at = p.place("Цепь");
    p.point(at, PointerButton::Secondary);
    p.click("По убыванию");
    assert_eq!(p.names(), "Цепь Цепь");
}
#[test]
fn a_link_opens_what_it_says() {
    let (_d, mut p) = Person::at("links");
    let m = p.meta("Заказ");
    p.w.go(m);
    p.wait();
    p.press(Key::ArrowDown);
    p.press(Key::Enter);
    p.click("Ещё");
    p.click("Скопировать ссылку");
    let link = p.clip.clone();
    assert!(link.starts_with("e1cib/data/Документ.Заказ?ref="), "{link}");
    // a title leads to a list
    p.click("клиентов");
    assert!(p.w.tabs.len() == 2 && p.w.here() == p.meta("Клиенты"), "{}", p.w.note);
    p.key(Modifiers::SHIFT, Key::F11);
    assert!(p.w.jump.is_some());
    p.write("e1cib/data/Документ.Заказ?ref=1");
    p.press(Key::Enter);
    assert!(p.w.jump.is_none() && p.w.note.contains("нет номера"), "{}", p.w.note);
    // a link of the clipboard is there at once
    p.key(Modifiers::SHIFT, Key::F11);
    p.frame(vec![In::Paste(link)]);
    p.wait();
    p.press(Key::Enter);
    assert!(p.w.tabs.len() == 3 && p.w.over.len() == 1 && p.w.here() == m, "{} {}", p.w.note, p.w.tabs.len());
    p.w.follow("https://example.org/");
    assert_eq!(p.w.note, "Браузер: https://example.org/");
}
