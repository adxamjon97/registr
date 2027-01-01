//! A keyboard on the screen for people without a real one. What it types goes to the field that has the focus.
//! Presses on it are taken out of the input before anything else sees them, so the field does not lose the focus.
use crate::icons;
use crate::look::{Look, icon, sans};
use eframe::egui::{Align2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

const ROW_HEIGHT: f32 = 40.0;
const GAP: f32 = 4.0;
/// Letters stay near each other on a wide screen.
const MOST_WIDTH: f32 = 960.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press { Letter(char), Shift, Digits, Language, Space, Backspace, Enter, Hide }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Letters { #[default] Uzbek, Russian, English }

impl Letters {
    fn rows(self) -> [&'static str; 3] {
        match self {
            Letters::Uzbek => ["qwertyuiopöğ", "asdfghjklşç'", "zxcvbnm,.-"],
            Letters::Russian => ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбюё"],
            Letters::English => ["qwertyuiop", "asdfghjkl'", "zxcvbnm,.-"],
        }
    }
    fn next(self) -> Letters { match self { Letters::Uzbek => Letters::Russian, Letters::Russian => Letters::English, Letters::English => Letters::Uzbek } }
    fn sign(self) -> &'static str { match self { Letters::Uzbek => "UZ", Letters::Russian => "RU", Letters::English => "EN" } }
    fn of_window() -> Letters { match registr::tr::code() { "ru" => Letters::Russian, "en" => Letters::English, _ => Letters::Uzbek } }
}
const DIGIT_ROWS: [&str; 3] = ["1234567890", "@#$%&*()+=", "/:;\"!?_,.-"];

#[derive(Default)]
pub struct Keyboard {
    /// The keyboard may be shown; the window decides it in every frame.
    pub allowed: bool,
    /// A finger has touched the screen since the program was started.
    pub touched: bool,
    letters: Option<Letters>,
    digits: bool,
    shift: bool,
    /// Put away until the focus goes to another field.
    hidden: Option<eframe::egui::Id>,
    /// The field the keyboard has come for.
    came: Option<eframe::egui::Id>,
    /// Where the keys were in the last frame.
    keys: Vec<(Rect, Press)>,
    area: Option<Rect>,
    /// The key that is held now.
    held: Option<Press>,
    holding: bool,
    /// A finger has left the screen; the window hears of it in the next frame.
    is_lifted: bool,
}

fn uncovered() -> eframe::egui::Id { eframe::egui::Id::unique("field over the keyboard") }
/// A field that has the focus comes into sight when the keyboard has taken the lower part of the window.
pub fn show_field(ui: &Ui, field: &eframe::egui::Response) {
    if field.has_focus() && ui.data(|data| data.get_temp::<bool>(uncovered())).is_some() { field.scroll_to_me(Some(eframe::egui::Align::Center)) }
}

impl Keyboard {
    /// A lifted finger is a press that ends and a pointer that is nowhere, in one moment. What is pressed must still be under the pointer then:
    /// else a field that gets the focus loses it at once.
    fn lift(&mut self, ctx: &Context, events: &mut Vec<Event>) {
        if std::mem::take(&mut self.is_lifted) { events.insert(0, Event::PointerGone) }
        let Some(end) = events.iter().rposition(|event| matches!(event, Event::PointerButton { pressed: false, .. })) else { return };
        let Some(gone) = events.iter().skip(end).position(|event| matches!(event, Event::PointerGone)) else { return };
        events.remove(end + gone);
        self.is_lifted = true;
        ctx.request_repaint();
    }
    /// Takes presses on the keyboard out of the input and puts what they type into it.
    pub fn catch(&mut self, ctx: &Context, input: &mut RawInput) {
        self.touched |= input.events.iter().any(|event| matches!(event, Event::Touch { .. }));
        self.lift(ctx, &mut input.events);
        let Some(area) = self.area else { return };
        // a list of a field may hang over the keys: it is nearer to the person
        let is_covered = |pos: Pos2| ctx.layer_id_at(pos).is_some_and(|layer| layer.order != eframe::egui::Order::Background);
        let mut typed = vec![];
        let events = std::mem::take(&mut input.events);
        for event in events {
            match event {
                Event::PointerButton { pos, pressed: true, button: PointerButton::Primary, .. } if area.contains(pos) && !is_covered(pos) => {
                    self.holding = true;
                    self.held = self.key_at(pos);
                    if let Some(press) = self.held { self.press(press, &mut typed) }
                }
                Event::PointerButton { pressed: false, button: PointerButton::Primary, .. } if self.holding => (self.holding, self.held) = (false, None),
                Event::Touch { pos, .. } if area.contains(pos) && !is_covered(pos) => {}
                other => input.events.push(other),
            }
        }
        input.events.append(&mut typed);
    }

    fn key_at(&self, place: Pos2) -> Option<Press> { self.keys.iter().find(|(rect, _)| rect.contains(place)).map(|(_, press)| *press) }

    fn press(&mut self, press: Press, typed: &mut Vec<Event>) {
        let mut stroke = |key| typed.extend([true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }));
        match press {
            Press::Letter(letter) => {
                let text = if self.shift { letter.to_uppercase().collect() } else { letter.to_string() };
                typed.push(Event::Text(text));
                self.shift = false;
            }
            Press::Space => typed.push(Event::Text(" ".into())),
            Press::Backspace => stroke(Key::Backspace),
            Press::Enter => stroke(Key::Enter),
            Press::Shift => self.shift = !self.shift,
            Press::Digits => self.digits = !self.digits,
            Press::Language => (self.letters, self.digits) = (Some(self.language().next()), false),
            Press::Hide => self.area = None,
        }
    }

    fn language(&self) -> Letters { self.letters.unwrap_or_else(Letters::of_window) }

    /// Decides whether the keyboard is there; returns the place that is left for everything else.
    /// The place is taken without a widget: identifiers of fields must not change when the keyboard comes.
    pub fn reserve(&mut self, ctx: &Context, whole: Rect) -> Rect {
        let focus = ctx.memory(|memory| memory.focused()).filter(|_| ctx.text_edit_focused());
        // a key has put it away: it waits for another field
        if self.area.is_none() && !self.keys.is_empty() { self.hidden = focus }
        self.keys.clear();
        self.area = None;
        if focus != self.hidden { self.hidden = None }
        if !self.allowed || focus.is_none() || self.hidden.is_some() { self.came = None; ctx.data_mut(|data| data.remove::<bool>(uncovered())); return whole }
        let height = 4.0 * ROW_HEIGHT + 5.0 * GAP;
        let (rest, area) = whole.split_top_bottom_at_y(whole.bottom() - height);
        // the field must not stay under the keys
        if self.came != focus { ctx.data_mut(|data| data.insert_temp(uncovered(), true)); } else { ctx.data_mut(|data| data.remove::<bool>(uncovered())); }
        self.came = focus;
        self.keys = self.placed(area);
        self.area = Some(area);
        rest
    }

    /// Draws the keys over their place.
    pub fn draw(&self, ui: &Ui, look: &Look) {
        let Some(area) = self.area else { return };
        ui.painter().rect_filled(area, 0.0, look.side);
        for (rect, press) in &self.keys { self.draw_key(ui, look, *rect, *press) }
    }

    /// The keys with their places: three rows of letters, below them the space.
    fn placed(&self, area: Rect) -> Vec<(Rect, Press)> {
        let rows = if self.digits { DIGIT_ROWS } else { self.language().rows() };
        let width = (area.width() - 2.0 * GAP).min(MOST_WIDTH);
        let left = area.center().x - width / 2.0;
        let mut keys = vec![];
        let mut line = |number: usize, row: Vec<(Press, f32)>| {
            let whole: f32 = row.iter().map(|(_, share)| share).sum();
            let unit = (width - GAP * (row.len() - 1) as f32) / whole;
            let mut start = left;
            for (press, share) in row {
                let top = area.top() + GAP + number as f32 * (ROW_HEIGHT + GAP);
                keys.push((Rect::from_min_size(pos2(start, top), vec2(unit * share, ROW_HEIGHT)), press));
                start += unit * share + GAP;
            }
        };
        let letters = |text: &str| text.chars().map(|letter| (Press::Letter(letter), 1.0)).collect::<Vec<_>>();
        line(0, letters(rows[0]));
        line(1, letters(rows[1]));
        let mut third = letters(rows[2]);
        if !self.digits { third.insert(0, (Press::Shift, 1.5)) }
        third.push((Press::Backspace, 1.5));
        line(2, third);
        line(3, vec![(Press::Digits, 1.5), (Press::Language, 1.5), (Press::Space, 6.0), (Press::Enter, 2.0), (Press::Hide, 1.5)]);
        keys
    }

    fn draw_key(&self, ui: &Ui, look: &Look, rect: Rect, press: Press) {
        let is_on = self.held == Some(press) || press == Press::Shift && self.shift;
        let fill = if is_on { look.sel } else { look.bg };
        ui.painter().rect(rect, 6.0, fill, Stroke::new(1.0, look.line), StrokeKind::Inside);
        let words = |text: String| { ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, sans(16.0), look.text); };
        match press {
            Press::Letter(letter) if self.shift => words(letter.to_uppercase().collect()),
            Press::Letter(letter) => words(letter.into()),
            Press::Digits => words(if self.digits { "ABC" } else { "123" }.into()),
            Press::Language => words(self.language().sign().into()),
            Press::Space => {}
            Press::Shift => icon(ui, rect.center(), icons::ARROW_UP, 18.0, look.text),
            Press::Backspace => icon(ui, rect.center(), icons::DELETE, 18.0, look.text),
            Press::Enter => icon(ui, rect.center(), icons::CORNER_DOWN_LEFT, 18.0, look.text),
            Press::Hide => icon(ui, rect.center(), icons::CHEVRON_DOWN, 18.0, look.text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{TextEdit, UiBuilder};

    /// A field with the focus and the keyboard under it; every step goes through the same way as in the window.
    struct Stand { ctx: Context, keyboard: Keyboard, text: String, is_new: bool, field: Rect }
    impl Stand {
        fn new() -> Stand {
            let mut stand = Stand { ctx: Context::default(), keyboard: Keyboard { allowed: true, letters: Some(Letters::Uzbek), ..Keyboard::default() }, text: String::new(), is_new: true, field: Rect::NOTHING };
            (0..3).for_each(|_| stand.frame(vec![]));
            stand
        }
        fn frame(&mut self, events: Vec<Event>) {
            let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))), events, focused: true, ..RawInput::default() };
            self.keyboard.catch(&self.ctx.clone(), &mut input);
            let _ = self.ctx.clone().run_ui(input, |ui| {
                let rest = self.keyboard.reserve(ui.ctx(), ui.max_rect());
                let field = ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| ui.add(TextEdit::singleline(&mut self.text))).inner;
                // others ask about the field in the same frame, too
                ui.ctx().read_response(field.id);
                self.field = field.rect;
                if std::mem::take(&mut self.is_new) { field.request_focus() }
                self.keyboard.draw(ui, crate::look::of(false));
            });
        }
        fn tap(&mut self, press: Press) {
            let rect = self.keyboard.keys.iter().find(|(_, other)| *other == press).unwrap_or_else(|| panic!("no key {press:?}")).0;
            for pressed in [true, false] { self.frame(vec![Event::PointerButton { pos: rect.center(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) }
        }
    }

    #[test]
    fn a_finger_gives_the_focus() {
        let mut stand = Stand::new();
        stand.ctx.memory_mut(|memory| if let Some(field) = memory.focused() { memory.surrender_focus(field) });
        stand.frame(vec![]);
        let pos = stand.field.center();
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        stand.frame(vec![Event::PointerMoved(pos), button(true), button(false), Event::PointerGone]);
        assert!(stand.ctx.memory(|memory| memory.focused().is_some()), "the field has it while the finger is lifted");
        stand.frame(vec![]);
        assert!(stand.ctx.memory(|memory| memory.focused().is_some()), "and after that");
        assert!(stand.ctx.pointer_latest_pos().is_none(), "the finger is nowhere");
    }
    #[test]
    fn letters_go_to_the_field() {
        let mut stand = Stand::new();
        [Press::Shift, Press::Letter('ş'), Press::Letter('a'), Press::Letter('k'), Press::Backspace, Press::Space, Press::Digits, Press::Letter('7')].into_iter().for_each(|press| stand.tap(press));
        assert_eq!(stand.text, "Şa 7", "what was typed on the screen");
    }

    #[test]
    fn keyboard_goes_away_when_it_is_told() {
        let mut stand = Stand::new();
        assert!(stand.keyboard.area.is_some(), "a field has the focus");
        stand.tap(Press::Hide);
        stand.frame(vec![]);
        assert!(stand.keyboard.area.is_none(), "it is put away and stays so");
    }

    #[test]
    fn touch_is_noticed() {
        let mut keyboard = Keyboard::default();
        let touch = Event::Touch { device_id: eframe::egui::TouchDeviceId(1), id: eframe::egui::TouchId(1), phase: eframe::egui::TouchPhase::Start, pos: Pos2::ZERO, force: None };
        keyboard.catch(&Context::default(), &mut RawInput { events: vec![touch], ..RawInput::default() });
        assert!(keyboard.touched, "a finger was there");
    }
}
