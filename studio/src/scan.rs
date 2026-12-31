//! A scanner of bar codes and the window: its keys are taken before fields see them, what a port has heard comes here.
use eframe::egui::{Context, Event, Key, Modifiers};
use registr::devices::End;
use registr::interp::{Exc, Interp};
use registr::objects::Obj;
use registr::scan::{EVENT, GAP, Heard, Reader, SOURCE, What, times};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longer than this between two frames the program has slept, and a key woke it at once.
const SLEPT: f64 = 0.1;
#[derive(Default)]
pub struct Scan { reader: Reader<Event>, /** When the last frame began, by its clock and by ours. */ before: Option<(f64, Instant)>, /** When it was drawn. */ drawn: Arc<Mutex<Option<Instant>>>, ready: bool, /** What the scanner presses after a code. */ pub end: End }

/// Signs of keys on an American keyboard, without Shift and with it.
fn sign(k: Key, shift: bool) -> Option<char> {
    const MARKS: [(Key, char, char); 29] = [(Key::Num0, '0', ')'), (Key::Num1, '1', '!'), (Key::Num2, '2', '@'), (Key::Num3, '3', '#'), (Key::Num4, '4', '$'), (Key::Num5, '5', '%'), (Key::Num6, '6', '^'), (Key::Num7, '7', '&'), (Key::Num8, '8', '*'), (Key::Num9, '9', '('),
        (Key::Space, ' ', ' '), (Key::Minus, '-', '_'), (Key::Equals, '=', '+'), (Key::Plus, '+', '+'), (Key::OpenBracket, '[', '{'), (Key::CloseBracket, ']', '}'), (Key::OpenCurlyBracket, '{', '{'), (Key::CloseCurlyBracket, '}', '}'), (Key::Backslash, '\\', '|'), (Key::Pipe, '|', '|'), (Key::Semicolon, ';', ':'), (Key::Colon, ':', ':'),
        (Key::Quote, '\'', '"'), (Key::Backtick, '`', '~'), (Key::Comma, ',', '<'), (Key::Period, '.', '>'), (Key::Slash, '/', '?'), (Key::Questionmark, '?', '?'), (Key::Exclamationmark, '!', '!')];
    if let Some(m) = MARKS.iter().find(|m| m.0 == k) { return Some(if shift { m.2 } else { m.1 }) }
    let c = k.name().chars().next().filter(|c| k.name().len() == 1 && c.is_ascii_uppercase())?;
    Some(if shift { c } else { c.to_ascii_lowercase() })
}
/// `None`: the event has nothing to do with typing.
fn what(e: &Event) -> Option<What> {
    Some(match e {
        Event::Key { pressed: false, .. } | Event::ModifiersChanged(_) | Event::Key { key: Key::ShiftLeft | Key::ShiftRight | Key::ControlLeft | Key::ControlRight | Key::AltLeft | Key::AltRight, .. } => What::Quiet,
        Event::Key { key: Key::Enter, modifiers, .. } if modifiers.is_none() => What::Enter,
        // the sign between the parts of a GS1 code is typed as Ctrl+]
        Event::Key { key, physical_key, modifiers, .. } if modifiers.ctrl && !modifiers.alt && sign(physical_key.unwrap_or(*key), false) == Some(']') => What::Sign('\u{1D}'),
        Event::Key { key, physical_key, modifiers, .. } if !modifiers.ctrl && !modifiers.command && !modifiers.alt => match sign(physical_key.unwrap_or(*key), modifiers.shift) { Some(c) => What::Key(Some(c)), None if key.name().chars().count() == 1 => What::Key(None), None => What::Other },
        Event::Text(t) => { let mut c = t.chars(); match (c.next(), c.next()) { (Some(c), None) if !c.is_control() => What::Sign(c), _ => What::Other } }
        Event::Key { .. } | Event::PointerButton { .. } | Event::Paste(_) | Event::Cut | Event::Copy | Event::Ime(_) | Event::WindowFocused(_) => What::Other,
        _ => return None,
    })
}
impl Scan {
    fn what(&self, event: &Event) -> Option<What> {
        let is_end = self.end == End::Tab && matches!(event, Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if modifiers.is_none());
        if is_end { Some(What::Enter) } else { what(event) }
    }
    /// Once in a frame, before anything is drawn. `form`: the active one. A form with `ВнешнееСобытие` gets what is scanned; without it a scanner types into the field with the focus, as it always did. `None`: nothing was scanned for the form.
    pub fn look(&mut self, ctx: &Context, i: &Interp, form: Option<&Rc<Obj>>, page: Option<&mut crate::devices::Panel>) -> Option<Result<(), Exc>> {
        if !std::mem::replace(&mut self.ready, true) {
            let (d, c) = (self.drawn.clone(), ctx.clone());
            ctx.on_end_pass("scan", Arc::new(move |_| if let Ok(mut d) = d.lock() { *d = Some(Instant::now()) }));
            i.on_heard(move || c.request_repaint());
        }
        let form = form.filter(|f| i.listens(f));
        let mut all = i.heard();
        let (now, clock) = (ctx.input(|i| i.time), Instant::now());
        let (before, began) = self.before.replace((now, clock)).unwrap_or((now, clock));
        let is_wanted = form.is_some() || page.is_some();
        if is_wanted || self.reader.waits() {
            let drawn = self.drawn.lock().ok().and_then(|d| *d).map_or(0.0, |d| d.saturating_duration_since(began).as_secs_f64());
            let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
            let n = events.iter().filter(|e| matches!(self.what(e), Some(What::Sign(_) | What::Enter))).count();
            let at = times(if now - before - drawn > SLEPT { now } else { before }, now, n);
            let (mut k, mut out) = (0, Vec::with_capacity(events.len()));
            // a sign may have come a frame earlier than it is seen
            let slack = (now - before).clamp(0.0, 0.017);
            // a scanner that presses nothing after a code: the pause ends it
            if self.end == End::Pause && n == 0 && is_wanted {
                if let Some(code) = self.reader.run(now, slack) { all.push(Heard { source: SOURCE.into(), event: EVENT.into(), data: code }) }
            }
            if n == 0 { self.reader.pause(now, slack, &mut out) }
            for e in events {
                match self.what(&e) {
                    None => out.push(e),
                    Some(w) => { if let (Some(t), true) = (self.reader.feed(at(k), slack, w, e, &mut out), is_wanted) { all.push(Heard { source: SOURCE.into(), event: EVENT.into(), data: t }) } if matches!(w, What::Sign(_) | What::Enter) { k += 1 } }
                }
            }
            if !is_wanted { self.reader.free(&mut out) }
            ctx.input_mut(|i| i.events = out);
            if self.reader.waits() { ctx.request_repaint_after(Duration::from_secs_f64(GAP + 0.018)) }
        }
        if let Some(page) = page { all.iter().for_each(|heard| page.heard(&heard.data)); return None }
        let Some(f) = form else {
            // a port without a listener types
            for h in all { ctx.input_mut(|i| { i.events.push(Event::Text(h.data)); for pressed in [true, false] { i.events.push(Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }) } }) }
            return None
        };
        // a mistake in one does not lose the others
        all.iter().map(|h| i.external(f, h)).reduce(|a, b| a.and(b))
    }
}
