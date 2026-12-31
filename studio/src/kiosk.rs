//! A kiosk: one form over the whole screen that a customer cannot leave. A worker holds the right upper corner and types the code.
use crate::icons;
use crate::look::{Look, bold, icon, sans, text};
use crate::manner::CODE_LENGTH;
use eframe::egui::{Align2, Context, Event, Frame, Key, Modal, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::time::{Duration, Instant};

/// The part of the screen that is held to leave.
const CORNER: f32 = 72.0;
const HOLD: Duration = Duration::from_secs(3);
/// After so many wrong codes the next try has to wait.
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_secs(60);
/// The question goes away by itself when nobody answers.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish { /** A worker leaves the kiosk. */ Leave, /** The customer has gone: everything begins anew. */ Again }

struct Pad { typed: String, is_wrong: bool }

pub struct Kiosk {
    /// Sealed; empty: the kiosk is left without a question.
    code: String,
    idle: Option<Duration>,
    held_since: Option<Instant>,
    pad: Option<Pad>,
    wrong: u32,
    shut_until: Option<Instant>,
    last_touch: Instant,
    /// Something was touched since the last beginning.
    is_used: bool,
}

impl Kiosk {
    #[must_use]
    pub fn new(code: String, idle: Option<Duration>) -> Kiosk {
        Kiosk { code, idle, held_since: None, pad: None, wrong: 0, shut_until: None, last_touch: Instant::now(), is_used: false }
    }

    /// Whether the window may not be closed by anybody.
    #[must_use]
    pub fn is_locked(&self) -> bool { !self.code.is_empty() }

    #[must_use]
    pub fn is_asking(&self) -> bool { self.pad.is_some() }

    /// Asks for the code.
    pub fn ask(&mut self) {
        self.last_touch = Instant::now();
        self.pad.get_or_insert_with(|| Pad { typed: String::new(), is_wrong: false });
    }

    /// Called in every frame: watches the corner and the time, draws the question.
    pub fn watch(&mut self, ctx: &Context, look: &Look) -> Option<Wish> {
        let now = Instant::now();
        if ctx.input(|input| !input.events.is_empty()) { (self.last_touch, self.is_used) = (now, true) }
        if self.is_corner_held(ctx, now) {
            if !self.is_locked() { return Some(Wish::Leave) }
            self.ask();
        }
        if self.pad.is_some() {
            if now - self.last_touch > PATIENCE { self.pad = None }
            ctx.request_repaint_after(Duration::from_secs(1));
            return self.question(ctx, look, now).then_some(Wish::Leave);
        }
        let idle = self.idle.filter(|_| self.is_used)?;
        let passed = now - self.last_touch;
        if passed < idle { ctx.request_repaint_after(idle - passed); return None }
        self.is_used = false;
        Some(Wish::Again)
    }

    fn is_corner_held(&mut self, ctx: &Context, now: Instant) -> bool {
        let screen = ctx.content_rect();
        let corner = Rect::from_min_max(pos2(screen.right() - CORNER, screen.top()), pos2(screen.right(), screen.top() + CORNER));
        let is_here = |place: Option<Pos2>| place.is_some_and(|place| corner.contains(place));
        let is_down = ctx.input(|input| input.pointer.primary_down() && is_here(input.pointer.press_origin()) && is_here(input.pointer.latest_pos()));
        if !is_down || self.pad.is_some() { self.held_since = None; return false }
        let since = *self.held_since.get_or_insert(now);
        ctx.request_repaint_after(HOLD.saturating_sub(now - since));
        if now - since < HOLD { return false }
        self.held_since = None;
        true
    }

    /// True: the code is right.
    fn question(&mut self, ctx: &Context, look: &Look, now: Instant) -> bool {
        self.shut_until = self.shut_until.filter(|until| *until > now);
        let wait = self.shut_until.map(|until| (until - now).as_secs() + 1);
        let Some(pad) = &mut self.pad else { return false };
        let mut strokes = typed_keys(ctx);
        Modal::new(eframe::egui::Id::unique("kiosk-code")).frame(Frame::popup(&ctx.global_style()).inner_margin(24.0)).show(ctx, |ui| strokes.extend(draw_pad(ui, look, pad, wait)));
        for stroke in strokes {
            match stroke {
                Tap::Close => { self.pad = None; return false }
                _ if wait.is_some() => {}
                Tap::Digit(digit) => { pad.is_wrong = false; pad.typed.push(digit) }
                Tap::Back => { pad.typed.pop(); }
            }
        }
        if pad.typed.len() < CODE_LENGTH { return false }
        let is_right = registr::users::is_sealed_code(&std::mem::take(&mut pad.typed), &self.code);
        pad.is_wrong = !is_right;
        self.wrong = if is_right { 0 } else { self.wrong + 1 };
        if self.wrong >= TRIES { (self.wrong, self.shut_until) = (0, Some(now + PAUSE)) }
        ctx.request_repaint();
        is_right
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tap { Digit(char), Back, Close }

/// Digits of a real keyboard work, too.
fn typed_keys(ctx: &Context) -> Vec<Tap> {
    ctx.input(|input| input.events.iter().flat_map(|event| match event {
        Event::Text(text) => text.chars().filter(char::is_ascii_digit).map(Tap::Digit).collect(),
        Event::Key { key: Key::Backspace, pressed: true, .. } => vec![Tap::Back],
        Event::Key { key: Key::Escape, pressed: true, .. } => vec![Tap::Close],
        _ => vec![],
    }).collect())
}

fn draw_pad(ui: &mut Ui, look: &Look, pad: &Pad, wait: Option<u64>) -> Vec<Tap> {
    const KEY: f32 = 56.0;
    const GAP: f32 = 8.0;
    let mut strokes = vec![];
    let size = vec2(3.0 * KEY + 2.0 * GAP, 84.0 + 4.0 * (KEY + GAP));
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    text(ui, pos2(area.left(), area.top() + 10.0), t!("Выход из киоска"), bold(16.0), look.text, area.width());
    let (words, ink) = match wait {
        Some(seconds) => (t!("Подождите {seconds} с", seconds), look.err),
        None if pad.is_wrong => (t!("Неверный код").to_string(), look.err),
        None => (t!("Введите код сотрудника").to_string(), look.muted),
    };
    text(ui, pos2(area.left(), area.top() + 34.0), &words, sans(14.0), ink, area.width());
    for number in 0..CODE_LENGTH {
        let center = pos2(area.center().x + (number as f32 - (CODE_LENGTH - 1) as f32 / 2.0) * 22.0, area.top() + 62.0);
        if number < pad.typed.len() { ui.painter().circle_filled(center, 6.0, look.acc); } else { ui.painter().circle_stroke(center, 6.0, Stroke::new(1.5, look.ctl)); }
    }
    for (number, sign) in "123456789x0<".chars().enumerate() {
        let corner = pos2(area.left() + (number % 3) as f32 * (KEY + GAP), area.top() + 84.0 + GAP + (number / 3) as f32 * (KEY + GAP));
        let rect = Rect::from_min_size(corner, vec2(KEY, KEY));
        let pressed = ui.interact(rect, ui.scope_id().with(("kiosk-key", number)), Sense::click());
        ui.painter().rect(rect, 8.0, if pressed.is_pointer_button_down_on() { look.sel } else { look.bg }, Stroke::new(1.0, look.ctl), StrokeKind::Inside);
        let stroke = match sign {
            'x' => { icon(ui, rect.center(), icons::X, 20.0, look.text); Tap::Close }
            '<' => { icon(ui, rect.center(), icons::DELETE, 20.0, look.text); Tap::Back }
            digit => { ui.painter().text(rect.center(), Align2::CENTER_CENTER, digit, sans(20.0), look.text); Tap::Digit(digit) }
        };
        if pressed.clicked() { strokes.push(stroke) }
    }
    strokes
}

/// Keys that would lead a customer out of the form. A scanner types letters, digits and Enter: they stay.
#[must_use]
pub fn is_forbidden(event: &Event) -> bool {
    const FUNCTIONS: std::ops::RangeInclusive<Key> = Key::F1..=Key::F12;
    matches!(event, Event::Key { key, modifiers, .. } if modifiers.command || modifiers.ctrl || modifiers.alt || FUNCTIONS.contains(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, PointerButton, RawInput};

    fn frame(kiosk: &mut Kiosk, ctx: &Context, events: Vec<Event>) -> Option<Wish> {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))), events, focused: true, ..RawInput::default() };
        let mut wish = None;
        let _ = ctx.run_ui(input, |ui| wish = kiosk.watch(&ui.ctx().clone(), crate::look::of(false)));
        wish
    }
    fn sealed() -> String { registr::users::sealed_code("2580").unwrap() }

    #[test]
    fn right_code_opens_the_kiosk() {
        let (mut kiosk, ctx) = (Kiosk::new(sealed(), None), Context::default());
        kiosk.ask();
        assert_eq!(frame(&mut kiosk, &ctx, vec![Event::Text("0000".into())]), None, "a wrong code");
        assert!(kiosk.pad.as_ref().is_some_and(|pad| pad.is_wrong), "the person is told");
        assert_eq!(frame(&mut kiosk, &ctx, vec![Event::Text("2580".into())]), Some(Wish::Leave), "the right code");
    }

    #[test]
    fn many_wrong_codes_make_it_wait() {
        let (mut kiosk, ctx) = (Kiosk::new(sealed(), None), Context::default());
        kiosk.ask();
        (0..TRIES).for_each(|_| { frame(&mut kiosk, &ctx, vec![Event::Text("0000".into())]); });
        assert_eq!(frame(&mut kiosk, &ctx, vec![Event::Text("2580".into())]), None, "even the right code waits now");
    }

    #[test]
    fn corner_held_for_long_asks_for_the_code() {
        let (mut kiosk, ctx) = (Kiosk::new(sealed(), None), Context::default());
        let place = pos2(990.0, 10.0);
        frame(&mut kiosk, &ctx, vec![Event::PointerMoved(place), Event::PointerButton { pos: place, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        assert!(!kiosk.is_asking(), "a short press does nothing");
        kiosk.held_since = Instant::now().checked_sub(HOLD);
        frame(&mut kiosk, &ctx, vec![]);
        assert!(kiosk.is_asking(), "after three seconds");
    }

    #[test]
    fn kiosk_begins_anew_once_when_nobody_is_there() {
        let (mut kiosk, ctx) = (Kiosk::new(sealed(), Some(Duration::from_millis(20))), Context::default());
        frame(&mut kiosk, &ctx, vec![Event::Text("a".into())]);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(frame(&mut kiosk, &ctx, vec![]), Some(Wish::Again), "the customer has gone");
        assert_eq!(frame(&mut kiosk, &ctx, vec![]), None, "there is nothing to begin anew");
    }

    #[test]
    fn scanner_types_and_shortcuts_do_not_work() {
        let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        assert!(!is_forbidden(&key(Key::Enter, Modifiers::NONE)), "a scanner ends with Enter");
        assert!(is_forbidden(&key(Key::T, Modifiers::COMMAND)), "a new tab");
        assert!(is_forbidden(&key(Key::F1, Modifiers::NONE)), "the help");
    }
}
