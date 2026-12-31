//! Tests of the helper in the window of a user: a question, a table, a document, what leaves and what does not.
use super::*;
use crate::helper::{Got, Panel};
use eframe::egui::{Event as In, PointerButton, RawInput, Rect};
use registr::ai::{Answer, Place, Setup, State};
#[path = "../../tests/shared/orders.rs"]
mod orders;

struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)>, _d: orders::Folder }
impl Person {
    fn new(name: &str, setup: Setup, answer: fn(&str) -> State) -> Person {
        let d = orders::made(Path::new("../tests/forms"), name);
        let base = d.0.join("base.db").to_string_lossy().into_owned();
        let mut w = Work::open(&d.0, &base, "Проба", false, Login::Env).unwrap();
        w.helper.test = Some(Box::new(move |t| answer(&t.last().unwrap().text)));
        w.helper.setup = setup;
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![], _d: d };
        p.wait();
        p
    }
    fn frame(&mut self, events: Vec<In>) {
        let w = &mut self.w;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() };
        let mut out = self.ctx.run_ui(input, |ui| w.draw(ui));
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update { self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    fn wait(&mut self) { for _ in 0..4 { self.frame(vec![]) } }
    fn key(&mut self, modifiers: Modifiers, key: Key) { for pressed in [true, false] { self.frame(vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed, repeat: false, modifiers }]) } self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.wait() }
    fn write(&mut self, t: &str) { self.frame(vec![In::Text(t.into())]); self.wait() }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0 == label) }
    #[track_caller]
    fn click(&mut self, label: &str) {
        let pos = self.seen.iter().find(|x| x.0 == label).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center();
        self.frame(vec![In::PointerMoved(pos)]);
        for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) }
        self.wait()
    }
    fn talk(&self) -> &Panel { &self.w.helper }
}
fn here() -> Setup { Setup { on: true, explain: true, ..Default::default() } }
fn goods(ask: &str) -> State {
    if ask.starts_with("Объяснить") { return State::Words("Меньше всего продано риса".into()) }
    if ask.contains("сломай") { return State::Fault("Сервер не отвечает".into()) }
    if ask.contains("долго") { return State::Busy("Пишет запрос") }
    State::Data(Box::new(Answer { text: "Пять товаров:".into(), query: "ВЫБРАТЬ Т.Товар ИЗ Т\nГДЕ Т.Дата > &С".into(), period: Some(("01.12.2026".into(), "26.12.2026".into())), columns: vec!["Товар".into(), "Сумма".into()], right: vec![false, true], rows: vec![vec!["Рис".into(), "1\u{a0}168,5".into()], vec!["Масло".into(), "630".into()]], more: false }))
}

#[test]
fn a_question_gets_a_table_a_chart_and_a_document() {
    let mut p = Person::new("helps", here(), goods);
    assert!(p.has("Помощник"));
    p.key(Modifiers::COMMAND, Key::I);
    assert!(p.talk().open && p.talk().inside && p.has("Напишите вопрос"));
    // Shift+Enter is a new line, Enter sends
    p.write("Что плохо");
    p.key(Modifiers::SHIFT, Key::Enter);
    p.write("продаётся?");
    assert_eq!(p.talk().text, "Что плохо\nпродаётся?");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(matches!(p.talk().talk[0].got, Got::Data(_)) && p.talk().text.is_empty());
    assert!(p.has("Рис, 1\u{a0}168,5") && p.w.over.is_empty(), "the list under it has not opened a row");
    p.click("Запрос, с 01.12.2026 по 26.12.2026");
    assert!(p.has("Скопировать"));
    p.click("Диаграмма");
    assert!(p.has("Убрать диаграмму"));
    let tabs = p.w.tabs.len();
    p.click("Сохранить отчётом");
    assert_eq!((p.w.tabs.len(), p.w.names()), (tabs + 1, vec!["Что плохо".to_string()]));
    let doc = p.w.paper.as_ref().unwrap().0.clone();
    let d = registr::sheet::sheet(&doc).unwrap().data.borrow();
    assert!(d.rows.iter().any(|r| r.cells.get(&1).is_some_and(|c| matches!(c.value, Some(Value::Num(n)) if n.to_string() == "1168.5"))));
    drop(d);
    // the document goes with its tab, the talk stays
    p.click("Назад Esc");
    assert!(p.w.tabs.len() == tabs && p.w.paper.is_none() && p.has("Рис, 1\u{a0}168,5"));
    // rows are sent only after a yes, and what was said of them does not go again
    p.click("Объяснить");
    assert!(p.has("Отправить строки таблицы?") && p.talk().talk.len() == 1);
    p.key(Modifiers::NONE, Key::Escape);
    assert!(p.talk().talk.len() == 1 && !p.talk().asking());
    p.click("Объяснить");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(matches!(&p.talk().talk[1].got, Got::Words(t) if t.contains("риса")));
    p.write("А теперь сломай");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(p.has("Попробовать ещё раз"));
    let t = p.talk().turns();
    assert!(t.len() == 3 && t[1].query.starts_with("ВЫБРАТЬ") && !t.iter().any(|t| t.text.contains("риса")), "{t:?}");
    p.write("долго");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(p.has("Пишет запрос") && p.talk().busy());
    p.click("Остановить");
    assert!(!p.talk().busy() && p.has("Остановлено"));
    p.key(Modifiers::NONE, Key::Escape);
    assert!(!p.talk().open);
}
#[test]
fn a_person_agrees_before_words_leave() {
    let mut p = Person::new("agrees", Setup { on: true, place: Place::Other, url: "https://ai.example.ru/v1".into(), ..Default::default() }, goods);
    p.key(Modifiers::COMMAND, Key::I);
    assert!(p.has("На ai.example.ru уходят только вопрос и имена объектов"));
    p.write("Продажи");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(p.has("Помощник работает не на этом компьютере") && p.talk().talk.is_empty());
    p.key(Modifiers::NONE, Key::Escape);
    assert!(p.talk().talk.is_empty() && p.talk().text == "Продажи" && p.talk().open);
    p.key(Modifiers::NONE, Key::Enter);
    p.click("Согласиться");
    assert_eq!(p.talk().talk.len(), 1);
    assert!(!p.has("Объяснить"), "it is not allowed");
    // the second time nobody asks; another place asks again
    p.write("Ещё");
    p.key(Modifiers::NONE, Key::Enter);
    assert_eq!(p.talk().talk.len(), 2);
    p.w.helper.setup.url = "https://other.example.ru".into();
    p.write("И ещё");
    p.key(Modifiers::NONE, Key::Enter);
    assert!(p.talk().asking() && p.talk().talk.len() == 2);
}
#[test]
fn the_button_is_there_for_whom_it_is() {
    let mut p = Person::new("button", Setup::default(), goods);
    p.w.helper.settings = false;
    p.wait();
    assert!(!p.has("Помощник"));
    p.key(Modifiers::COMMAND, Key::I);
    assert!(!p.talk().open);
    // an administrator is led to the settings
    p.w.helper.settings = true;
    p.wait();
    p.click("Помощник");
    assert!(matches!(&p.w.page, Page::Access(a) if a.tab == Tab::Helper) && !p.talk().open);
    assert!(p.has("Включить помощника") && !p.has("Сохранить"));
    p.click("Claude");
    assert!(p.has("Ключ") && !p.has("Адрес"));
    // what is not saved asks before it is left
    p.click("Пользователи");
    assert!(p.w.leave.is_some());
    p.click("Не записывать");
    assert!(matches!(&p.w.page, Page::Access(a) if a.tab == Tab::Users && !a.dirty()));
}
