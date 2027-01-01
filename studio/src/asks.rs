//! Tests of the window: a module asks for a value, something is made on the basis of what is open.
use super::*;
use eframe::egui::{Event as In, PointerButton, Pos2, RawInput, Rect};
#[path = "../../tests/shared/orders.rs"]
mod orders;

const MIDDLE: Pos2 = pos2(640.0, 380.0);
pub(super) struct Person { pub(super) w: Work, ctx: Context, seen: Vec<(String, Rect)>, on: String }
impl Person {
    fn at(name: &str) -> (orders::Folder, Person) { Person::with(name, |_| ()) }
    pub(super) fn with(name: &str, change: impl FnOnce(&Path)) -> (orders::Folder, Person) {
        let d = orders::made(Path::new("../tests/forms"), name);
        change(&d.0);
        let w = Work::open(&d.0, ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![], on: String::new() };
        p.wait();
        (d, p)
    }
    fn frame(&mut self, events: Vec<In>) {
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0)));
        let w = &mut self.w;
        let mut out = self.ctx.run_ui(RawInput { screen_rect, events, focused: true, ..Default::default() }, |ui| w.draw(ui));
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update { self.on = u.nodes.iter().find(|n| n.0 == u.focus).and_then(|n| Some(n.1.label().or(n.1.value())?.to_string())).unwrap_or_default(); self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    /// Files that come from another window.
    fn drop_files(&mut self, files: &[&Path]) {
        #[derive(Debug)]
        struct File(std::path::PathBuf);
        impl egui::DroppedFile for File { fn path(&self) -> &Path { &self.0 } fn bytes(&self) -> Result<Vec<u8>, String> { std::fs::read(&self.0).map_err(|e| e.to_string()) } }
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0)));
        let w = &mut self.w;
        self.ctx.run_ui(RawInput { screen_rect, focused: true, dropped_files: files.iter().map(|f| std::sync::Arc::new(File(f.to_path_buf())) as egui::DroppedFileHandle).collect(), ..Default::default() }, |ui| w.draw(ui)).textures_delta.clear();
        self.wait();
    }
    fn wait(&mut self) { for _ in 0..3 { self.frame(vec![]) } }
    fn key(&mut self, modifiers: Modifiers, key: Key) { self.frame(vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.wait() }
    pub(super) fn press(&mut self, k: Key) { self.key(Modifiers::NONE, k) }
    fn write(&mut self, t: &str) { self.frame(vec![In::Text(t.into())]); std::thread::sleep(std::time::Duration::from_millis(170)); self.wait() }
    /// The words of what has the focus.
    pub(super) fn focus(&self) -> &str { &self.on }
    /// Where a label is: dialogs and menus stand nearer to the middle than the same words of the form; the list of objects on the left is passed over.
    pub(super) fn place(&self, label: &str) -> Option<Pos2> {
        let find = |f: &dyn Fn(&str) -> bool| self.seen.iter().filter(|x| x.1.left() > 270.0 && f(&x.0)).map(|x| x.1.center()).min_by(|a, b| (a.distance(MIDDLE)).total_cmp(&b.distance(MIDDLE)));
        find(&|t| t == label).or_else(|| find(&|t| t.starts_with(&format!("{label} "))))
    }
    pub(super) fn point(&mut self, pos: Pos2, button: PointerButton) { self.frame(vec![In::PointerMoved(pos)]); for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }]) } self.wait() }
    #[track_caller]
    pub(super) fn click(&mut self, label: &str) { let p = self.sure(label); self.point(p, PointerButton::Primary) }
    #[track_caller]
    pub(super) fn sure(&self, label: &str) -> Pos2 { self.place(label).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen)) }
    fn meta(&self, n: &str) -> usize { self.w.i.cfg.objects.iter().position(|o| o.name == n).unwrap() }
    /// The first order of the list is open.
    pub(super) fn order(&mut self) { let m = self.meta("Заказ"); self.w.go(m); self.wait(); self.press(Key::ArrowDown); self.press(Key::Enter); assert_eq!(self.w.over.len(), 1, "{}", self.w.note) }
    fn said(&self) -> String { let f = &self.w.over[0].f; let k = inside(f).items.borrow().iter().position(|x| x.name == "Комментарий").unwrap(); self.w.i.show_text(f, k, None) }
}

/// `Ждать` puts the module aside: the window works, and the module goes on with the answer.
#[test]
fn a_module_waits_for_an_answer() {
    let (_d, mut p) = Person::with("wait", |d| {
        let m = d.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl");
        let t = std::fs::read_to_string(&m).unwrap();
        let (a, b) = t.split_once("Процедура Спросить(Команда)").unwrap();
        std::fs::write(&m, format!("{a}Асинх Процедура Спросить(Команда)\nОбъект.Комментарий = \"ждём\";\nТ = Ждать ВвестиСтрокуАсинх(\"Привет\", \"Что передать?\", 10);\nЕсли Т = Неопределено Тогда Объект.Комментарий = \"нет\"; Возврат КонецЕсли;\nЕсли Ждать ВопросАсинх(\"Точно?\", РежимДиалогаВопрос.ДаНет) = КодВозвратаДиалога.Да Тогда Объект.Комментарий = Т КонецЕсли;\nКонецПроцедуры\n&НаКлиенте\nПроцедура Старое(Команда){b}")).unwrap();
    });
    p.order();
    p.click("Строку");
    assert!(p.place("Что передать?").is_some() && p.said() == "ждём");
    p.write("Салом");
    p.press(Key::Enter);
    assert!(p.place("Точно?").is_some() && p.said() == "ждём", "{:?}", p.w.note);
    p.click("Да");
    assert!(p.w.asked.is_empty());
    assert_eq!(p.said(), "Салом");
    p.click("Строку");
    p.press(Key::Escape);
    assert_eq!(p.said(), "нет");
}
/// A formatted document is shown with its looks; a plain one is typed over.
#[test]
fn a_formatted_document_is_seen() {
    let (_d, mut p) = Person::with("rich", |d| {
        let m = d.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
        let t = std::fs::read_to_string(&m).unwrap();
        let t = t.replacen("<Attributes>", "<Attributes><Attribute name=\"Письмо\" id=\"90\"><Type><v8:Type xmlns:fd=\"http://v8.1c.ru/8.2/data/formatted-document\">fd:FormattedDocument</v8:Type></Type></Attribute>", 1);
        std::fs::write(&m, t.replacen("<ChildItems>", "<ChildItems><FormattedDocumentField name=\"Письмо\" id=\"390\"><DataPath>Письмо</DataPath></FormattedDocumentField>", 1)).unwrap();
    });
    p.order();
    let v = p.w.i.path_value(&p.w.over[0].f, "письмо").unwrap();
    let text = |p: &Person| p.w.i.call_method(&v, "ПолучитьТекст", vec![]).unwrap().text();
    p.w.i.call_method(&v, "УстановитьHTML", vec![Value::str("<p>Привет, <b>Салом</b></p><ul><li>раз</li></ul>"), Value::Undefined]).unwrap();
    p.wait();
    assert!(p.place("Салом").is_some() && p.place("раз").is_some());
    p.w.i.call_method(&v, "УстановитьТекст", vec![Value::str("просто")]).unwrap();
    p.wait();
    p.click("просто");
    p.key(Modifiers::COMMAND, Key::A);
    p.write("иначе");
    p.click("Письмо");
    p.press(Key::Tab);
    p.wait();
    assert_eq!(text(&p), "иначе");
}
#[test]
fn a_person_answers_with_a_value() {
    let (_d, mut p) = Person::at("dialog");
    p.order();
    // the old text is taken whole, Enter is the answer
    p.click("Строку");
    assert!(p.place("Что передать?").is_some() && p.w.asked.len() == 1);
    p.write("Салом");
    p.press(Key::Enter);
    assert!(p.w.asked.is_empty());
    assert_eq!(p.said(), "Строку: Строка Салом");
    // Esc: no answer, and the form under it stays
    p.click("Строку");
    p.press(Key::Escape);
    assert_eq!((p.said().as_str(), p.w.over.len()), ("Строку: нет ", 1));
    // what is too great is not taken, and it is typed again
    p.click("Число");
    assert_eq!(p.w.asked.len(), 1);
    p.write("5000");
    p.press(Key::Enter);
    assert_eq!(p.w.asked.len(), 1, "{}", p.said());
    p.write("2,5*4");
    p.press(Key::Enter);
    assert_eq!(p.said(), "Число: Число 10");
    // the calendar is over the dialog, Esc closes it alone
    p.click("Дату");
    p.press(Key::F4);
    assert!(fields::busy(&p.ctx));
    p.press(Key::Escape);
    assert!(!fields::busy(&p.ctx) && p.w.asked.len() == 1);
    p.press(Key::F4);
    p.click("Следующий месяц");
    assert_eq!(p.w.asked.len(), 1);
    p.press(Key::Escape);
    p.write("26.12.2026");
    p.click("ОК");
    assert_eq!(p.said(), "Дату: Дата 26.12.2026 0:00:00");
    // lines: Enter begins one, Ctrl+Enter is the answer
    p.click("Строки");
    p.write("раз");
    p.press(Key::Enter);
    p.write("два");
    p.key(Modifiers::COMMAND, Key::Enter);
    assert_eq!(p.said(), "Строки: Строка раз\nдва");
    // a thing is found as in any field; it is seen before it is the answer
    p.click("Клиента");
    p.write("кар");
    p.press(Key::Enter);
    assert_eq!(p.w.asked.len(), 1);
    p.press(Key::Enter);
    assert_eq!(p.said(), "Клиента: Клиенты ИП Каримов № 2");
    // a period is chosen as over a list
    p.click("Срок");
    p.press(Key::Escape);
    assert!(p.w.asked.is_empty() && p.said().starts_with("Срок: нет"), "{}", p.said());
    p.click("Срок");
    p.click("Год");
    assert!(p.w.asked.is_empty() && p.said().contains("01.01.2025 - 31.12.2025"), "{}", p.said());
    // a schedule: the days are pressed, the sentence says them, Enter in a field is the answer
    p.click("График");
    p.click("Дни недели");
    p.click("суббота");
    assert!(p.place("С понедельника по субботу, в 09:00").is_some());
    p.click("Готово");
    assert!(p.w.asked.is_empty() && p.said().starts_with("График: Расписание"), "{}", p.said());
    p.click("График");
    p.press(Key::Escape);
    assert!(p.w.asked.is_empty() && p.said().starts_with("График: нет"), "{}", p.said());
    // a font: the one that was given is there even when the computer has none
    p.click("Буквы");
    for _ in 0..200 { if p.place("Arial").is_some() { break } std::thread::sleep(std::time::Duration::from_millis(20)); p.wait() }
    p.click("Полужирный");
    p.write("ari");
    p.click("Выбрать");
    assert!(p.w.asked.is_empty() && p.said().starts_with("Буквы: Шрифт"), "{}", p.said());
    p.click("Буквы");
    for _ in 0..200 { if p.place("Arial").is_some() { break } std::thread::sleep(std::time::Duration::from_millis(20)); p.wait() }
    p.click("Как в стиле");
    assert!(p.w.asked.is_empty(), "{}", p.said());
    // another type
    p.click("Любое");
    p.click("Число");
    p.click("Строка");
    p.write("семь");
    p.press(Key::Enter);
    assert_eq!(p.said(), "Любое: Строка семь");
}
#[test]
fn a_return_is_made_from_an_order() {
    let (_d, mut p) = Person::at("make");
    p.order();
    // the menu of the form; the return has no form of its own and is shown over the order, which waits
    p.click("Ещё");
    assert!(p.place("Скопировать").is_some());
    p.click("Возврат от клиента");
    let returns = p.meta("Возврат");
    assert!(matches!(&p.w.page, Page::Form(f) if f.meta == returns && f.tabs[0].rows.len() == 1), "{}", p.w.note);
    p.key(Modifiers::COMMAND, Key::S);
    assert!(matches!(&p.w.page, Page::Form(f) if f.saved), "{}", p.w.note);
    p.press(Key::Escape);
    assert_eq!(p.w.over.len(), 1);
    // the button of the form does the same
    p.click("Создать на основании");
    p.click("Возврат от клиента");
    assert!(matches!(&p.w.page, Page::Form(f) if f.meta == returns));
    p.press(Key::Escape);
    p.press(Key::Escape);
    // from a row of a list and from a form made from the metadata
    let clients = p.meta("Клиенты");
    p.w.go(clients);
    p.wait();
    let row = p.w.i.query("ВЫБРАТЬ ПЕРВЫЕ 1 Т.Ссылка ИЗ Справочник.Клиенты КАК Т УПОРЯДОЧИТЬ ПО Т.Наименование", &Rc::new(registr::objects::Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    p.point(pos2(500.0, 190.0), PointerButton::Secondary);
    assert!(p.place("Изменить").is_some(), "{:?}", p.seen);
    p.click("Заказ");
    let who = |p: &Person| { let f = &p.w.over[0].f; let v = p.w.i.main_value(f).unwrap(); p.w.i.get(&v, "клиент").unwrap() };
    assert!(matches!(who(&p), Value::Ref(m, id) if m == clients && id != [0; 16]), "{}", p.w.note);
    p.press(Key::Escape);
    let Value::Ref(_, id) = row else { panic!() };
    p.w.plain(clients, Some(id));
    p.wait();
    p.click("Ещё");
    p.click("Заказ");
    assert!(who(&p).eq(&Value::Ref(clients, id)), "{}", p.w.note);
}
/// An external processor dropped onto the window: a question, then its form; the second time there is no question.
#[test]
fn an_external_processor_is_dropped_onto_the_window() {
    let (d, mut p) = Person::at("outer");
    let put = |f: &str, t: &str| { let f = d.0.join("out").join(f); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(&f, t).unwrap(); f };
    let f = put("Проба.xml", "<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><ExternalDataProcessor uuid=\"f6155061-6b7c-4de8-a8fa-e22f0b592f16\"><Properties><Name>Проба</Name><DefaultForm>ExternalDataProcessor.Проба.Form.Форма</DefaultForm></Properties><ChildObjects><Form>Форма</Form></ChildObjects></ExternalDataProcessor></MetaDataObject>");
    put("Проба/Forms/Форма/Ext/Form.xml", "<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\"><ChildItems><LabelDecoration name=\"Привет\" id=\"1\"><Title><v8:item><v8:lang>ru</v8:lang><v8:content>Форма из файла</v8:content></v8:item></Title></LabelDecoration></ChildItems></Form>");
    p.drop_files(&[&f]);
    assert!(p.w.over.is_empty() && p.place("Чужой код").is_some(), "{}", p.w.note);
    p.press(Key::Escape);
    assert!(p.w.over.is_empty() && p.w.asked.is_empty());
    p.drop_files(&[&f]);
    p.click("Открыть");
    assert!(p.w.over.len() == 1 && p.place("Форма из файла").is_some(), "{}", p.w.note);
    p.press(Key::Escape);
    p.drop_files(&[&f]);
    assert!(p.w.over.len() == 1 && p.w.asked.is_empty(), "{}", p.w.note);
}
/// Files fall onto the table that is under the pointer; the system tells the place after the files.
#[test]
fn files_fall_onto_a_table() {
    let (d, mut p) = Person::with("fall", |d| {
        let at = d.join("CommonForms/Файлы/Ext");
        std::fs::create_dir_all(at.join("Form")).unwrap();
        let table = |n: &str, id: u8| format!("<Table name=\"{n}\" id=\"{id}\"><DataPath>{n}</DataPath><EnableDrag>true</EnableDrag><FileDragMode>AsFile</FileDragMode><Events><Event name=\"Drag\">Принять</Event></Events><ChildItems><InputField name=\"{n}Имя\" id=\"{id}1\"><DataPath>{n}.Имя</DataPath></InputField></ChildItems></Table>");
        let data = |n: &str, id: u8| format!("<Attribute name=\"{n}\" id=\"{id}\"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns><Column name=\"Имя\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute>");
        std::fs::write(at.join("Form.xml"), format!("<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><ChildItems>{}{}</ChildItems><Attributes>{}{}</Attributes></Form>", table("Первая", 1), table("Вторая", 2), data("Первая", 1), data("Вторая", 2))).unwrap();
        std::fs::write(at.join("Form/Module.bsl"), "&НаКлиенте\nПроцедура Принять(Элемент, ПараметрыПеретаскивания, СтандартнаяОбработка, Строка, Поле)\nФ = ПараметрыПеретаскивания.Значение; Если ТипЗнч(Ф) = Тип(\"Массив\") Тогда Ф = Ф[0] КонецЕсли;\nСтрока2 = ЭтотОбъект[Элемент.Имя].Добавить(); Строка2.Имя = Ф.Имя;\nКонецПроцедуры").unwrap();
    });
    p.w.i.open_named("ОбщаяФорма.Файлы", &Value::Undefined).unwrap().map(|f| p.w.i.show_form(&f)).unwrap().unwrap();
    p.w.asks();
    p.wait();
    let f = d.0.join("а.txt");
    std::fs::write(&f, "1").unwrap();
    let rows = |p: &Person| ["Первая", "Вторая"].map(|n| { let f = &p.w.over[0].f; let k = inside(f).items.borrow().iter().position(|x| x.name == n).unwrap(); p.w.i.count_rows(f, k).unwrap() });
    let place = |p: &Person, n: &str| { let f = &p.w.over[0].f; let k = inside(f).items.borrow().iter().position(|x| x.name == n).unwrap(); p.w.over[0].spots.iter().find(|s| s.item == k).unwrap().at + vec2(30.0, 12.0) };
    p.drop_files(&[&f]);
    assert_eq!(rows(&p), [0, 0]);
    let at = place(&p, "Вторая");
    p.frame(vec![In::PointerMoved(at)]);
    assert_eq!(rows(&p), [0, 1], "{}", p.w.note);
    p.drop_files(&[&f]);
    let at = place(&p, "Первая");
    p.frame(vec![In::PointerMoved(at)]);
    assert_eq!(rows(&p), [1, 1]);
    // two tables and no place: it is said
    p.drop_files(&[&f]);
    std::thread::sleep(std::time::Duration::from_millis(650));
    p.wait();
    assert!(rows(&p) == [1, 1] && !p.w.note.is_empty());
}
/// The card of a user asks for the language where the configuration has more than one.
#[test]
fn a_user_gets_a_language() {
    let two = |d: &Path| { std::fs::create_dir_all(d.join("Languages")).unwrap(); for (n, c) in [("Русский", "ru"), ("Английский", "en")] { std::fs::write(d.join(format!("Languages/{n}.xml")), format!("<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><Language uuid=\"5b1d0c52-3a77-4c1e-9d6b-0000000000a1\"><Properties><Name>{n}</Name><LanguageCode>{c}</LanguageCode></Properties></Language></MetaDataObject>")).unwrap() }
        for f in ["Администратор.xml", "Администратор/Ext/Rights.xml"] { let to = d.join("Roles").join(f); std::fs::create_dir_all(to.parent().unwrap()).unwrap(); std::fs::copy(Path::new("../tests/rights/Roles").join(f), to).unwrap(); }
    };
    let (_d, mut p) = Person::with("lang", two);
    p.w.try_go(Leave::Access(Tab::Users));
    p.wait();
    p.press(Key::Insert);
    p.write("Анвар");
    // the field is under its caption
    let at = p.place("Язык").unwrap();
    let at = p.seen.iter().filter(|x| x.0 == "Язык").map(|x| x.1).max_by(|a, b| a.width().total_cmp(&b.width())).map_or(at, |r| r.center());
    p.point(at, PointerButton::Primary);
    p.click("Английский");
    p.key(Modifiers::COMMAND, Key::S);
    assert_eq!(p.w.i.users().unwrap().iter().map(|u| (u.name.as_str(), u.lang.as_str())).collect::<Vec<_>>(), [("Анвар", "en")], "{:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>());
}
