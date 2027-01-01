//! The window of a user without a screen: `--window <configuration> [<base>]`. Another program, `serve.rs`, starts one for each person
//! who comes with a browser. Lines of its input say what the person does, its output is a row of messages: four bytes of a length, the
//! lowest first, then `0` and lines of orders for the page, or `1` and a picture. Modules, data and passwords stay on this side.
pub mod files;
mod picture;
use crate::Main;
use eframe::egui::{self, Context, CursorIcon, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, Vec2, ViewportCommand, ViewportId, pos2, vec2};
use picture::Pictures;
use registr::source::Source;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// So many pictures may be on their way: a slow line gets fewer of them, not older ones.
const ON_THE_WAY: usize = 2;
/// A window nobody has given a size for.
const SIZE: Vec2 = vec2(1280.0, 760.0);

static HERE: AtomicBool = AtomicBool::new(false);
/// The window is seen in a browser: this computer has neither its person nor his files.
pub fn here() -> bool { HERE.load(Relaxed) }

enum News { Line(String), /** The window wants to be drawn in this time. */ Paint(Duration), Over }

/// What a line of the page says, with places in points of the page.
#[derive(Clone, Debug, PartialEq)]
enum Said { Size(Vec2, f32), Dark(bool), Tongue(String), Again, /** The button of a phone that goes back. */ Back, Seen(usize), Did(Vec<Event>), Texture(usize), Nothing }

fn modifiers(word: Option<&str>) -> Modifiers {
    let bits: u8 = word.and_then(|word| word.parse().ok()).unwrap_or(0);
    let has = |bit: u8| bits & bit != 0;
    // 8: the command key of a Mac
    Modifiers { alt: has(1), ctrl: has(2), shift: has(4), mac_cmd: has(8), command: has(2) || has(8) }
}
fn phase(word: &str) -> TouchPhase { match word { "start" => TouchPhase::Start, "move" => TouchPhase::Move, "end" => TouchPhase::End, _ => TouchPhase::Cancel } }
/// Texts come as `encodeURIComponent` writes them: a line stays a line.
fn plain(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let code = (*first == b'%').then(|| after.get(..2).and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok())).flatten();
        bytes.push(code.unwrap_or(*first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
fn coded(text: &str) -> String { registr::http::percent(text, "") }

/// One line of the page. What is not understood is nothing.
fn read(line: &str) -> Said {
    let mut words = line.split(' ');
    let verb = words.next().unwrap_or_default();
    let words: Vec<&str> = words.collect();
    let number = |at: usize| words.get(at).and_then(|word| word.parse::<f32>().ok()).filter(|number| number.is_finite());
    let place = |at: usize| Some(pos2(number(at)?, number(at + 1)?));
    let text = || words.first().map(|word| plain(word)).unwrap_or_default();
    let did = |events: Option<Vec<Event>>| events.map_or(Said::Nothing, Said::Did);
    match verb {
        "size" => match (number(0), number(1), number(2)) {
            (Some(wide), Some(high), Some(scale)) => Said::Size(vec2(wide.clamp(100.0, 8000.0), high.clamp(100.0, 8000.0)), scale.clamp(0.5, 5.0)),
            _ => Said::Nothing,
        },
        "dark" => Said::Dark(words.first() == Some(&"1")),
        "tongue" => Said::Tongue(text()),
        "texture" => number(0).map_or(Said::Nothing, |side| Said::Texture(side as usize)),
        "again" => Said::Again,
        "back" => Said::Back,
        "seen" => words.first().and_then(|word| word.parse().ok()).map_or(Said::Nothing, Said::Seen),
        "move" => did(place(0).map(|at| vec![Event::PointerMoved(at)])),
        "gone" => did(Some(vec![Event::PointerGone])),
        "down" | "up" => did(place(0).map(|pos| {
            let button = match words.get(2) { Some(&"1") => PointerButton::Middle, Some(&"2") => PointerButton::Secondary, Some(&"3") => PointerButton::Extra1, Some(&"4") => PointerButton::Extra2, _ => PointerButton::Primary };
            let modifiers = modifiers(words.get(3).copied());
            vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(pos), Event::PointerButton { pos, button, pressed: verb == "down", modifiers }]
        })),
        "wheel" => did(place(0).map(|by| {
            let unit = if words.get(2) == Some(&"line") { MouseWheelUnit::Line } else { MouseWheelUnit::Point };
            let modifiers = modifiers(words.get(3).copied());
            vec![Event::ModifiersChanged(modifiers), Event::MouseWheel { unit, delta: by.to_vec2(), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers }]
        })),
        "touch" => did(finger(&words, place(2))),
        "key" => did(words.first().and_then(|name| Key::from_name(&plain(name))).or_else(|| words.get(1).and_then(|code| Key::from_name(code))).map(|key| {
            let physical_key = words.get(1).and_then(|code| Key::from_name(code));
            let modifiers = modifiers(words.get(3).copied());
            vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key, pressed: words.get(2) != Some(&"up"), repeat: words.get(2) == Some(&"repeat"), modifiers }]
        })),
        "held" => did(Some(vec![Event::ModifiersChanged(modifiers(words.first().copied()))])),
        "text" => did(Some(text()).filter(|text| !text.is_empty() && !text.chars().all(char::is_control)).map(|text| vec![Event::Text(text)])),
        "paste" => did(Some(vec![Event::Paste(text())])),
        "copy" => did(Some(vec![Event::Copy])),
        "cut" => did(Some(vec![Event::Cut])),
        // letters that are still being put together: a keyboard of a phone writes so
        "compose" => did(Some(vec![Event::Ime(egui::ImeEvent::Preedit { text: text(), active_range_chars: None })])),
        "composed" => did(Some(vec![Event::Ime(egui::ImeEvent::Commit(text()))])),
        "focus" => did(Some(vec![Event::WindowFocused(words.first() == Some(&"1"))])),
        _ => Said::Nothing,
    }
}
/// `touch <number> <phase> <x> <y> <first>`: the first finger is a pointer, too, and it leaves with the touch.
fn finger(words: &[&str], pos: Option<Pos2>) -> Option<Vec<Event>> {
    let (pos, phase) = (pos?, phase(words.get(1)?));
    let touch = Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(words.first()?.parse().ok()?), phase, pos, force: None };
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let is_first = words.get(4) == Some(&"1");
    Some(match phase {
        _ if !is_first => vec![touch],
        TouchPhase::Start => vec![Event::PointerMoved(pos), button(true), touch],
        TouchPhase::Move => vec![Event::PointerMoved(pos), touch],
        TouchPhase::End => vec![button(false), Event::PointerGone, touch],
        TouchPhase::Cancel => vec![Event::PointerGone, touch],
    })
}
/// The page counts in its points, a window that was made greater in its own.
fn scaled(event: Event, by: f32) -> Event {
    let at = |pos: Pos2| (pos.to_vec2() / by).to_pos2();
    match event {
        Event::PointerMoved(pos) => Event::PointerMoved(at(pos)),
        Event::PointerButton { pos, button, pressed, modifiers } => Event::PointerButton { pos: at(pos), button, pressed, modifiers },
        Event::Touch { device_id, id, phase, pos, force } => Event::Touch { device_id, id, phase, pos: at(pos), force },
        Event::MouseWheel { unit: MouseWheelUnit::Point, delta, phase, source, modifiers } => Event::MouseWheel { unit: MouseWheelUnit::Point, delta: delta / by, phase, source, modifiers },
        other => other,
    }
}

/// What the page was told last.
#[derive(Default)]
struct Told { cursor: &'static str, field: String, is_text: bool, title: String, is_last: Option<bool> }

struct Remote { ctx: Context, main: Main, frame: eframe::Frame, begun: Instant, size: Vec2, scale: f32, dark: bool, texture: usize, events: Vec<Event>, pictures: Pictures, sent: usize, seen: usize, told: Told, next: Option<Instant>, is_over: bool }

impl Remote {
    fn hear(&mut self, said: Said) {
        match said {
            Said::Size(size, scale) => (self.size, self.scale) = (size, scale),
            Said::Dark(dark) => self.dark = dark,
            Said::Texture(side) => self.texture = side.clamp(2048, 16384),
            Said::Seen(number) => { self.seen = self.seen.max(number); return }
            Said::Again => { self.pictures.forget(); (self.seen, self.told) = (self.sent, Told::default()) }
            Said::Back => if self.main.goes_back() { for pressed in [true, false] { self.events.push(Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }) } },
            Said::Did(events) => for event in events {
                // of a way only its end is of interest while nothing was drawn
                if let (Some(Event::PointerMoved(last)), Event::PointerMoved(now)) = (self.events.last_mut(), &event) { *last = *now } else { self.events.push(event) }
            },
            Said::Tongue(_) | Said::Nothing => return,
        }
        self.next = Some(Instant::now());
    }
    fn draw(&mut self) -> std::io::Result<()> {
        let zoom = self.ctx.zoom_factor();
        let mut input = RawInput { time: Some(self.begun.elapsed().as_secs_f64()), focused: true, max_texture_side: Some(self.texture), ..RawInput::default() };
        input.system_theme = Some(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size / zoom));
        input.events = std::mem::take(&mut self.events).into_iter().map(|event| scaled(event, zoom)).collect();
        if let Some(window) = input.viewports.get_mut(&ViewportId::ROOT) {
            (window.native_pixels_per_point, window.focused, window.maximized) = (Some(self.scale), Some(true), Some(true));
            (window.inner_rect, window.monitor_size) = (input.screen_rect, Some(self.size / zoom));
        }
        eframe::App::raw_input_hook(&mut self.main, &self.ctx, &mut input);
        self.next = None;
        let (main, frame) = (&mut self.main, &mut self.frame);
        let mut output = self.ctx.run_ui(input, |ui| {
            eframe::App::logic(main, ui.ctx(), frame);
            eframe::App::ui(main, ui, frame);
        });

        let mut orders = String::new();
        for command in output.viewport_output.remove(&ViewportId::ROOT).map(|window| { self.wait(window.repaint_delay); window.commands }).unwrap_or_default() {
            match command {
                ViewportCommand::Close => self.is_over = true,
                ViewportCommand::Title(title) if title != self.told.title => { orders += &format!("title {}\n", coded(&title)); self.told.title = title }
                ViewportCommand::RequestPaste => orders += "paste\n",
                ViewportCommand::Fullscreen(true) => orders += "whole\n",
                _ => {}
            }
        }
        // a phone leaves the window when there is nowhere to go back
        let is_last = self.main.is_first_page(&self.ctx);
        if self.told.is_last != Some(is_last) { self.told.is_last = Some(is_last); orders += &format!("last {}\n", u8::from(is_last)) }
        // the list of bases belongs to the computer of the server
        self.is_over |= self.main.has_left();
        self.tell(&mut orders, std::mem::take(&mut output.platform_output), zoom);
        if !orders.is_empty() { send(0, orders.as_bytes())? }
        flush()?;
        let (ready, has_more) = files::ready();
        for (what, name, bytes) in ready { send(2, &parcel(what, &name, &bytes))? }
        if has_more { self.wait(Duration::from_millis(300)) }

        let size = (self.size * self.scale).round();
        let ground = self.ctx.global_style().visuals.panel_fill;
        if let Some(picture) = self.pictures.next(&self.ctx, self.sent + 1, output, size, ground) { self.sent += 1; send(1, &picture)? }
        Ok(())
    }
    fn wait(&mut self, delay: Duration) {
        let Some(at) = Instant::now().checked_add(delay) else { return };
        self.next = Some(self.next.map_or(at, |next| next.min(at)));
    }
    /// The cursor, the field that takes letters, and what goes to the clipboard of the person.
    fn tell(&mut self, orders: &mut String, output: egui::PlatformOutput, zoom: f32) {
        for command in output.commands {
            match command {
                egui::OutputCommand::CopyText(text) => *orders += &format!("copy {}\n", coded(&text)),
                egui::OutputCommand::OpenUrl(link) => *orders += &format!("open {}\n", coded(&link.url)),
                _ => {}
            }
        }
        let cursor = cursor(output.cursor_icon);
        if cursor != self.told.cursor { *orders += &format!("cursor {cursor}\n"); self.told.cursor = cursor }
        if output.mutable_text_under_cursor != self.told.is_text { self.told.is_text = output.mutable_text_under_cursor; *orders += &format!("text {}\n", u8::from(self.told.is_text)) }
        let field = output.ime.map_or("field\n".into(), |ime| {
            let rect = ime.cursor_rect * zoom;
            format!("field {:.0} {:.0} {:.0} {}\n", rect.left(), rect.top(), rect.height(), u8::from(ime.purpose == egui::IMEPurpose::Password))
        });
        if field != self.told.field { *orders += &field; self.told.field = field }
    }
}

/// Orders about files do not wait for the end of a frame.
fn flush() -> std::io::Result<()> { files::orders().into_iter().try_for_each(|order| send(0, order.as_bytes())) }
/// `0`: to save, `1`: to print; the length of the name in two bytes, the name, the file.
fn parcel(what: files::Use, name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut all = vec![u8::from(what == files::Use::Print)];
    all.extend((name.len() as u16).to_le_bytes());
    all.extend(name.as_bytes());
    all.extend(bytes);
    all
}
fn send(kind: u8, body: &[u8]) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(&(body.len() as u32 + 1).to_le_bytes())?;
    out.write_all(&[kind])?;
    out.write_all(body)?;
    out.flush()
}
fn cursor(icon: CursorIcon) -> &'static str {
    use CursorIcon::*;
    match icon {
        None => "none", ContextMenu => "context-menu", Help => "help", PointingHand => "pointer", Progress => "progress", Wait => "wait", Cell => "cell", Crosshair => "crosshair",
        Text => "text", VerticalText => "vertical-text", Alias => "alias", Copy => "copy", Move => "move", NoDrop => "no-drop", NotAllowed => "not-allowed", Grab => "grab", Grabbing => "grabbing",
        AllScroll => "all-scroll", ResizeHorizontal => "ew-resize", ResizeVertical => "ns-resize", ResizeNeSw => "nesw-resize", ResizeNwSe => "nwse-resize", ResizeColumn => "col-resize", ResizeRow => "row-resize",
        ZoomIn => "zoom-in", ZoomOut => "zoom-out", _ => "default",
    }
}

/// Reads the lines of the page; when there are no more, the person is not coming back.
fn listen(to: Sender<News>) {
    std::io::stdin().lock().lines().map_while(Result::ok).filter(|line| !files::hear(line)).for_each(|line| { let _ = to.send(News::Line(line)); });
    let _ = to.send(News::Over);
}
/// A device that comes for the first time speaks and looks as its browser does; its choices are kept for it from then on.
fn greet(said: &Said) {
    if let Said::Tongue(tongue) = said { let _ = crate::bases::ASKED_TONGUE.set(tongue.chars().take(2).collect()); }
}

/// The whole life of the window. An error is text for the journal of the server.
pub fn run(configuration: &str, base: String) -> Result<(), String> {
    HERE.store(true, Relaxed);
    let (to, news) = channel();
    let lines = to.clone();
    std::thread::spawn(move || listen(lines));
    let source = Source::find(std::path::Path::new(configuration))?;
    if source.estimate().is_ok_and(|estimate| estimate.is_none()) { source.prepare(&Default::default())?; }

    // the page says first who it is; its size is the last of it
    let mut hello = vec![];
    while !matches!(hello.last(), Some(Said::Size(..))) {
        match news.recv() { Ok(News::Line(line)) => hello.push(read(&line)), Ok(News::Paint(_)) => {} Ok(News::Over) | Err(_) => return Ok(()) }
    }
    hello.iter().for_each(greet);

    let ctx = Context::default();
    ctx.set_embed_viewports(true);
    ctx.set_request_repaint_callback(move |info| { let _ = to.send(News::Paint(info.delay)); });
    let main = Main::remote(&ctx);
    let mut remote = Remote { ctx, main, frame: eframe::Frame::_new_kittest(), begun: Instant::now(), size: SIZE, scale: 1.0, dark: true, texture: 4096, events: vec![], pictures: Pictures::new(), sent: 0, seen: 0, told: Told::default(), next: None, is_over: false };
    hello.into_iter().for_each(|said| remote.hear(said));
    remote.main.enter(&remote.ctx.clone(), source, base);
    let done = remote.live(&news).map_err(|error| error.to_string());
    files::sweep();
    done
}
impl Remote {
    fn live(&mut self, news: &Receiver<News>) -> std::io::Result<()> {
        while !self.is_over {
            let is_free = self.sent - self.seen < ON_THE_WAY;
            let now = Instant::now();
            let got = match self.next.filter(|_| is_free) {
                Some(at) if at <= now => news.try_recv().map_err(|_| RecvTimeoutError::Timeout),
                Some(at) => news.recv_timeout(at - now),
                None => news.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match got {
                Ok(News::Line(line)) => self.hear(read(&line)),
                Ok(News::Paint(delay)) => self.wait(delay),
                Err(RecvTimeoutError::Timeout) => self.draw()?,
                Ok(News::Over) | Err(RecvTimeoutError::Disconnected) => return Ok(())
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_a_page_become_events() {
        assert_eq!(read("size 390 844 3"), Said::Size(vec2(390.0, 844.0), 3.0), "a phone");
        assert_eq!(read("move 10.5 20"), Said::Did(vec![Event::PointerMoved(pos2(10.5, 20.0))]), "a way");
        assert_eq!(read("text %D0%AF%20Ş"), Said::Did(vec![Event::Text("Я Ş".into())]), "letters");
        assert_eq!(read("paste a%0Ab%"), Said::Did(vec![Event::Paste("a\nb%".into())]), "two lines in one");
        assert_eq!(read("move NaN 1"), Said::Nothing, "not a place");
        assert_eq!(read("format c:"), Said::Nothing, "not an order");
    }
    #[test]
    fn a_key_of_another_layout_is_known_by_its_place() {
        let Said::Did(events) = read("key %D1%81 KeyC down 2") else { panic!("no key") };
        assert!(matches!(events[1], Event::Key { key: Key::C, pressed: true, modifiers: Modifiers { ctrl: true, command: true, .. }, .. }), "{events:?}");
    }
    #[test]
    fn the_first_finger_is_a_pointer() {
        let Said::Did(events) = read("touch 0 end 5 6 1") else { panic!("no touch") };
        assert!(matches!(events[..], [Event::PointerButton { pressed: false, .. }, Event::PointerGone, Event::Touch { phase: TouchPhase::End, .. }]), "{events:?}");
        let Said::Did(events) = read("touch 1 move 5 6 0") else { panic!("no touch") };
        assert_eq!(events.len(), 1, "the second one is only a touch");
    }
}
