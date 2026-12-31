//! Tests of the window of a running process: ways to it, what it tells, a task executed there, the block and its line.
use super::*;
use eframe::egui::{Event as In, PointerButton, RawInput, Rect};
use registr::route_story::State;

struct Person { w: Work, ctx: Context, seen: Vec<(String, Rect)> }
impl Person {
    fn new() -> Person {
        let w = Work::open(Path::new("../tests/route"), ":memory:", "Проба", false, Login::Env).unwrap();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut p = Person { w, ctx, seen: vec![] };
        p.wait();
        p
    }
    fn frame(&mut self, events: Vec<In>) {
        let w = &mut self.w;
        let mut out = self.ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() }, |ui| w.draw(ui));
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update { self.seen = u.nodes.iter().filter_map(|(_, n)| { let b = n.bounds()?; Some((n.label().or(n.value())?.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))) }).collect() }
    }
    fn wait(&mut self) { for _ in 0..4 { self.frame(vec![]) } }
    fn key(&mut self, modifiers: Modifiers, key: Key) { for pressed in [true, false] { self.frame(vec![In::ModifiersChanged(modifiers), In::Key { key, physical_key: None, pressed, repeat: false, modifiers }]) } self.frame(vec![In::ModifiersChanged(Modifiers::NONE)]); self.wait() }
    fn has(&self, label: &str) -> bool { self.seen.iter().any(|x| x.0.starts_with(label)) }
    #[track_caller]
    fn click(&mut self, label: &str, times: usize) {
        let pos = self.seen.iter().find(|x| x.0.starts_with(label)).unwrap_or_else(|| panic!("no «{label}» among {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center();
        self.frame(vec![In::PointerMoved(pos)]);
        for _ in 0..times { for pressed in [true, false] { self.frame(vec![In::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) } }
        self.wait()
    }
    fn here(&mut self) -> &mut crate::running::Running { match &mut self.w.page { Page::Running(x) => x, _ => panic!("no map: {}", self.w.note) } }
}
#[test]
fn a_process_is_followed_on_its_map() {
    let mut p = Person::new();
    let Value::Ref(m, id) = p.w.i.call_export("Путь.Начать", vec![Value::int(5000), Value::Bool(false)]).unwrap() else { panic!() };
    // from the list
    p.w.visit(m, false);
    p.wait();
    p.click("Карта", 1);
    assert!(p.here().process() == (m, id) && p.w.tabs.len() == 2);
    for t in ["Сейчас, Проверить цену, Алиев", "Сумма большая?, в очереди", "Задача: Проверить цену", "Сейчас: Проверить цену, Алиев"] { assert!(p.has(t), "{t}: {:?}", p.seen.iter().map(|x| &x.0).collect::<Vec<_>>()) }
    // a block chooses its line, a line its block
    p.click("Условие: Сумма большая?", 1);
    assert_eq!(p.here().chosen(), (Some(2), Some(1)));
    p.click("Сейчас, Проверить цену", 1);
    assert_eq!(p.here().chosen(), (Some(1), Some(0)));
    // the task is done with one press, and the way goes on
    p.click("Моя задача выполнена", 1);
    assert_eq!(p.w.note, "Задача выполнена");
    assert!(p.has("Готово, Проверить цену, Алиев") && p.has("Готово, Сумма большая? Да"));
    // the point refuses: it is said, nothing moves
    p.key(Modifiers::COMMAND, Key::Enter);
    assert!(p.w.note.contains("Не удалось выполнить"), "{}", p.w.note);
    // what is done in another place is seen when it is read again
    p.w.i.call_export("Путь.Выполнить_", vec![Value::str("Согласие директора"), Value::str("да")]).unwrap();
    p.key(Modifiers::NONE, Key::F5);
    assert_eq!(p.here().states().iter().filter(|s| **s == State::Now).count(), 3);
    // of several tasks one is chosen
    p.key(Modifiers::COMMAND, Key::Enter);
    p.click("Собрать 2", 1);
    assert_eq!(p.here().states().iter().filter(|s| **s == State::Now).count(), 2);
    // the card of the task, and from it back to the same tab
    // clicks that come too soon after the last one are counted with it
    for _ in 0..10 { p.wait() }
    p.click("Сейчас, Выписать счёт", 2);
    assert!(matches!(&p.w.page, Page::Form(f) if p.w.i.cfg.objects[f.meta].kind == Kind::Task) && p.w.tabs.len() == 3, "{}", p.w.note);
    p.click("Карта", 1);
    assert!(p.here().process() == (m, id) && p.w.tabs.len() == 3);
    p.w.dark = true;
    p.wait();
    p.w.close_tab(p.w.at);
    assert_eq!(p.w.tabs.len(), 2);
}
