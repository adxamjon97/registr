//! Tests of the page «Устройства».
use super::*;
use eframe::egui::{Context, Pos2, RawInput, Rect};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder { let path = std::env::temp_dir().join(format!("registr-page-devices-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&path); Folder(path) }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn draw(panel: &mut Panel, ctx: &Context, size: egui::Vec2) {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..RawInput::default() };
    let _ = ctx.run_ui(input, |ui| panel.draw(ui, look::of(true)));
}

#[test]
fn devices_are_added_and_removed() {
    let folder = Folder::new("add");
    let mut panel = Panel::open(folder.0.clone());
    assert!(panel.is_adding, "a computer without devices begins with adding");
    panel.add(Which::Receipt, Some(Place { link: Link::Net, address: "192.0.2.10".into(), speed: 9600 }));
    panel.add(Which::Scanner, None);
    assert!(panel.changed().is_some() && panel.changed().is_none(), "a change is told once");
    let mut again = Panel::open(folder.0.clone());
    assert_eq!(again.own(), [Which::Receipt, Which::Scanner], "both are in the file");
    assert_eq!(again.about(Which::Receipt), "192.0.2.10:9100", "the port is added");
    assert!(again.is_ready(Which::Scanner), "a keyboard scanner needs no address");
    again.remove(Which::Receipt);
    assert_eq!(again.chosen, Some(Which::Scanner), "the next one is chosen");
    again.remove(Which::Scanner);
    assert!(again.is_adding && Panel::open(folder.0.clone()).own().is_empty(), "nothing is left");
}

#[test]
fn each_page_is_drawn() {
    let folder = Folder::new("draw");
    let mut panel = Panel::open(folder.0.clone());
    let ctx = Context::default();
    look::ready(&ctx, true);
    // no search on the computer of the test
    panel.connected = Some(vec![Found { link: Link::Usb, address: "printer:XP-80".into(), about: "Касса".into() }, Found { link: Link::Com, address: "COM3".into(), about: String::new() }]);
    for size in [vec2(1100.0, 700.0), vec2(420.0, 600.0)] {
        panel.is_adding = true;
        draw(&mut panel, &ctx, size);
        for which in Which::ALL {
            panel.add(which, None);
            for result in [None, Some(Ok("1,245 кг".into())), Some(Err("нет ответа".into()))] {
                if let Some(result) = result { panel.tell(which, result) }
                draw(&mut panel, &ctx, size);
            }
        }
    }
    assert!(panel.fault.is_empty(), "drawing breaks nothing: {}", panel.fault);
}

#[test]
fn try_says_why_a_printer_is_silent() {
    let folder = Folder::new("try");
    let mut panel = Panel::open(folder.0.clone());
    let ctx = Context::default();
    look::ready(&ctx, true);
    // a port nobody listens on
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    panel.connected = Some(vec![]);
    panel.add(Which::Label, Some(Place { link: Link::Net, address: format!("127.0.0.1:{port}"), speed: 9600 }));
    let _ = ctx.run_ui(RawInput::default(), |ui| panel.try_out(ui, Which::Label));
    for _ in 0..300 { if panel.busy.is_none() { break } std::thread::sleep(std::time::Duration::from_millis(20)); panel.hear() }
    assert!(panel.last(Which::Label).is_some_and(|said| said.as_ref().is_err_and(|error| error.contains("127.0.0.1"))), "{:?}", panel.said);
}

#[test]
fn code_is_shown_with_its_separators() {
    let folder = Folder::new("code");
    let mut panel = Panel::open(folder.0.clone());
    panel.add(Which::Scanner, None);
    panel.heard("010478001234567\u{1D}21ab");
    assert_eq!(panel.last(Which::Scanner), Some(&Ok("010478001234567·21ab".into())), "a separator is seen");
    panel.listens(Err("нет порта".into()));
    assert!(panel.last(Which::Scanner).is_some_and(Result::is_err), "the cable is out");
    panel.listens(Ok(true));
    assert_eq!(panel.last(Which::Scanner), None, "it is in again and waits for a code");
}

#[test]
fn choices_of_one_page_do_not_touch_each_other() {
    let folder = Folder::new("choices");
    let mut panel = Panel::open(folder.0.clone());
    let ctx = Context::default();
    look::ready(&ctx, true);
    ctx.enable_accesskit();
    panel.connected = Some(vec![]);
    panel.add(Which::Receipt, None);
    let step = |panel: &mut Panel, events: Vec<egui::Event>| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 700.0))), events, ..RawInput::default() };
        let seen = ctx.run_ui(input, |ui| panel.draw(ui, look::of(true))).platform_output.accesskit_update.unwrap();
        let bounds = seen.nodes.iter().find(|(_, node)| node.label() == Some("Сеть")).and_then(|(_, node)| node.bounds()).unwrap();
        pos2(((bounds.x0 + bounds.x1) / 2.0) as f32, ((bounds.y0 + bounds.y1) / 2.0) as f32)
    };
    (0..2).for_each(|_| { step(&mut panel, vec![]); });
    let pos = step(&mut panel, vec![]);
    step(&mut panel, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] { step(&mut panel, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]); }
    let one = panel.set.receipt.unwrap();
    assert_eq!((one.place.link, one.paper, one.letters), (Link::Net, 80, Letters::Drawn), "only the connection has changed");
}
