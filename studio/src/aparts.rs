//! Tests of the program in several windows.
use super::*;
use eframe::egui::{Event as In, RawInput, Rect};

struct Desk { work: Work, ctx: Context, _folder: super::pages::Folder }
impl Desk {
    fn new(name: &str) -> Self {
        let folder = super::pages::shop(name);
        let module = folder.0.join("CommonModules/Торговля/Ext/Module.bsl");
        let more = "\nФункция НоваяЕдиница(Имя) Экспорт\n\tНовый_ = Справочники.Единицы.СоздатьЭлемент();\n\tНовый_.Наименование = Имя;\n\tНовый_.Записать();\n\tВозврат Новый_.Ссылка;\nКонецФункции\n";
        std::fs::write(&module, std::fs::read_to_string(&module).unwrap() + more).unwrap();
        let work = Work::open(&folder.0, &folder.0.join("base.db").to_string_lossy(), "Проба", false, Login::Env).unwrap();
        let mut desk = Self { work, ctx: Context::default(), _folder: folder };
        desk.turn();
        desk
    }
    fn frame(&mut self, events: Vec<In>) {
        let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0)));
        let work = &mut self.work;
        self.ctx.run_ui(RawInput { screen_rect, events, focused: true, ..Default::default() }, |ui| work.draw(ui)).textures_delta.clear();
    }
    fn turn(&mut self) { for _ in 0..3 { self.frame(vec![]) } }
    fn meta(&self, name: &str) -> usize { self.work.i.cfg.objects.iter().position(|object| object.name == name).unwrap() }
    /// A new unit of measure, which has no form of its own in the example.
    fn unit(&mut self, name: &str) -> (usize, [u8; 16]) {
        let meta = self.meta("Единицы");
        let Value::Ref(_, id) = self.work.i.call_export("Торговля.НоваяЕдиница", vec![Value::str(name)]).unwrap() else { panic!("no reference") };
        (meta, id)
    }
    fn titles(&mut self) -> Vec<String> { self.work.apart_titles() }
}

#[test]
fn a_thing_opens_beside_its_list() {
    let mut desk = Desk::new("apart-thing");
    let (meta, id) = desk.unit("Коробка");
    desk.work.go(meta);
    desk.turn();
    let tabs = desk.work.tabs.len();
    desk.work.taste.apart = true;
    desk.work.show_object(meta, id);
    desk.turn();
    assert!(matches!(&desk.work.page, Page::List(list) if list.feed.meta == meta), "the list stays where it is: {}", desk.work.note);
    assert_eq!((desk.work.tabs.len(), desk.titles()), (tabs, vec!["Коробка".to_string()]));

    // Ctrl+W in the main window closes nothing there with changes, the window is left by its own way
    desk.work.in_apart(0, |work| work.try_go(Leave::Back));
    desk.turn();
    assert!(desk.work.apart.is_empty(), "the window goes with its page");
}
#[test]
fn what_is_not_written_is_asked_about_in_its_window() {
    let mut desk = Desk::new("apart-asks");
    let (meta, id) = desk.unit("Ящик");
    desk.work.go(meta);
    desk.work.taste.apart = true;
    desk.work.show_object(meta, id);
    desk.turn();
    desk.work.in_apart(0, |work| { let Page::Form(form) = &mut work.page else { panic!("no form") }; form.changed = true; work.try_go(Leave::Shut) });
    desk.turn();
    assert!(!desk.work.apart.is_empty() && desk.work.leave.is_none(), "the main window is free");
    assert!(!desk.work.may_start_anew());
    desk.work.in_apart(0, |work| { assert!(work.leave.is_some()); work.leave = None });

    // the end of the program asks about it, too
    assert!(!desk.work.may_close(), "there is something to lose");
    assert!(desk.work.apart.is_empty() && desk.work.leave.is_some(), "the window is a tab again and is seen");
    assert!(matches!(&desk.work.page, Page::Form(form) if form.changed));
}
#[test]
fn a_tab_goes_into_a_window_and_comes_back() {
    let mut desk = Desk::new("apart-tab");
    let units = desk.meta("Единицы");
    let goods = desk.meta("Товары");
    desk.work.go(units);
    desk.work.visit(goods, true);
    desk.turn();
    assert_eq!(desk.work.tabs.len(), 2);
    desk.work.part(1);
    desk.turn();
    assert!(desk.work.tabs.len() == 1 && desk.work.apart.len() == 1 && desk.work.here() == units);
    desk.work.gather();
    assert_eq!((desk.work.tabs.len(), desk.work.apart.len()), (2, 0));
    desk.work.turn(1);
    assert_eq!(desk.work.here(), goods);

    // the only tab leaves an empty one behind
    desk.work.close_tab(0);
    desk.work.part(0);
    desk.turn();
    assert!(desk.work.bare() && desk.work.apart.len() == 1);
}
#[test]
fn what_opens_in_a_window_beside_goes_to_the_main_one() {
    let mut desk = Desk::new("apart-beside");
    let (meta, id) = desk.unit("Штука");
    desk.work.go(meta);
    desk.work.visit(desk.meta("Товары"), true);
    desk.turn();
    desk.work.part(1);
    desk.work.in_apart(0, |work| work.aside((meta, id)));
    desk.turn();
    assert_eq!((desk.work.apart.len(), desk.work.tabs.len()), (1, 2));
    assert!(matches!(desk.work.page, Page::Form(_)), "{}", desk.work.note);
}
