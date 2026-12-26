//! Tests of the window: a scanner types into a form that waits for it and into one that does not.
use super::*;
use eframe::egui::{Event as In, RawInput, Rect};
#[path = "../../tests/shared/orders.rs"]
mod orders;

const HANDLER: &str = "\n&НаКлиенте\nПроцедура ВнешнееСобытие(Источник, Событие, Данные)\n\tОбъект.Комментарий = Источник + \"/\" + Событие + \"/\" + Данные;\nКонецПроцедуры\n";
struct Till { w: Work, ctx: Context, time: f64 }
impl Till {
    fn at(name: &str, listens: bool) -> (orders::Folder, Till) {
        let d = orders::made(Path::new("../tests/forms"), name);
        if listens {
            let f = d.0.join("CommonModules/Начало/Ext/Module.bsl");
            std::fs::write(&f, std::fs::read_to_string(&f).unwrap() + "\nФункция Порт(Имя) Экспорт\n\tП = Новый ПоследовательныйПорт(Имя); П.ПодключитьСобытия(); Возврат П;\nКонецФункции\n").unwrap();
            let f = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form.xml");
            let t = std::fs::read_to_string(&f).unwrap();
            std::fs::write(&f, t.replacen("<Events>", "<Events><Event name=\"ExternalEvent\">ВнешнееСобытие</Event>", 1)).unwrap();
            let f = d.0.join("Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl");
            std::fs::write(&f, std::fs::read_to_string(&f).unwrap() + HANDLER).unwrap();
        }
        let w = Work::open(&d.0, ":memory:", "Проба", false, Login::Env).unwrap();
        w.i.call_export("Начало.Заполнить", vec![]).unwrap();
        let mut t = Till { w, ctx: Context::default(), time: 1.0 };
        for _ in 0..3 { t.frame(0.016, vec![]) }
        let m = t.w.i.cfg.objects.iter().position(|o| o.name == "Заказ").unwrap();
        t.w.go(m);
        for _ in 0..3 { t.frame(0.2, vec![]) }
        for k in [Key::ArrowDown, Key::Enter] { t.frame(0.2, vec![press(k)]); for _ in 0..3 { t.frame(0.2, vec![]) } }
        assert_eq!(t.w.over.len(), 1, "{}", t.w.note);
        (d, t)
    }
    /// A frame this much later.
    fn frame(&mut self, after: f64, events: Vec<In>) {
        self.time += after;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), time: Some(self.time), events, focused: true, ..Default::default() };
        self.ctx.run_ui(input, |ui| self.w.draw(ui)).textures_delta.clear()
    }
    fn item(&self, name: &str) -> usize { inside(&self.w.over[0].f).items.borrow().iter().position(|x| x.name == name).unwrap() }
    fn seen(&self, name: &str) -> String { self.w.i.show_text(&self.w.over[0].f, self.item(name), None) }
    /// The cursor stands in the comment and all of it is chosen.
    fn stand(&mut self) {
        self.w.i.turn_page(&self.w.over[0].f, self.item("Страницы"), self.item("СтраницаДополнительно")).unwrap();
        self.frame(0.2, vec![]);
        let id = Id::unique((&inside(&self.w.over[0].f).id, self.item("Комментарий"), None::<usize>));
        self.ctx.memory_mut(|m| m.request_focus(id));
        for _ in 0..3 { self.frame(0.2, vec![]) }
        self.frame(0.2, vec![In::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
    }
    /// The focus goes away and what is typed is taken. The field has many lines: Enter is one of its signs.
    fn left(&mut self) -> String { let f = self.ctx.memory(|m| m.focused()); if let Some(f) = f { self.ctx.memory_mut(|m| m.surrender_focus(f)) } for _ in 0..3 { self.frame(0.1, vec![]) } self.seen("Комментарий") }
}
fn press(key: Key) -> In { In::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE } }
fn typed(t: &str) -> Vec<In> { t.chars().flat_map(|c| { let key = Key::from_name(&c.to_string()).unwrap(); [press(key), In::Text(c.into()), In::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }] }).collect() }

#[test]
fn a_scan_goes_to_the_form_wherever_the_cursor_is() {
    let (_d, mut t) = Till::at("scan", true);
    t.stand();
    let was = t.seen("Комментарий");
    // some keys in each frame, then Enter
    for p in ["460", "123", "4567", "893"] { t.frame(0.016, typed(p)) }
    t.frame(0.016, vec![press(Key::Enter)]);
    for _ in 0..3 { t.frame(0.1, vec![]) }
    assert_eq!(t.seen("Комментарий"), "СканерШтрихкода/Штрихкод/4601234567893", "{was}");
    // a person types slowly: it is his text
    t.stand();
    for p in ["7", "8", "9", "0", "1"] { t.frame(0.09, typed(p)); t.frame(0.05, vec![]) }
    t.frame(0.09, vec![press(Key::Enter)]);
    assert_eq!(t.left(), "78901\n");
    // a scanner on a port
    use std::io::Write;
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = t.w.i.call_export("Начало.Порт", vec![Value::str(&l.local_addr().unwrap().to_string())]);
    let Ok(_port) = port else { panic!("{}", port.err().unwrap()) };
    let mut far = l.accept().unwrap().0;
    far.write_all(b"ABC-1\r\n").unwrap();
    for _ in 0..100 { std::thread::sleep(std::time::Duration::from_millis(20)); t.frame(0.1, vec![]); if t.seen("Комментарий").ends_with("ABC-1") { break } }
    assert_eq!(t.seen("Комментарий"), "СканерШтрихкода/Штрихкод/ABC-1");
}
#[test]
fn a_form_without_the_event_gets_a_scan_as_typing() {
    let (_d, mut t) = Till::at("noscan", false);
    t.stand();
    for p in ["460", "123"] { t.frame(0.016, typed(p)) }
    t.frame(0.016, vec![press(Key::Enter)]);
    assert_eq!(t.left(), "460123\n");
}
