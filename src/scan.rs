//! Scanners of bar codes. In the keyboard mode a scanner types: a quick run of keys that ends with Enter is told from a person here, no driver is needed. One on a port is read beside the window. A form learns of both by `ВнешнееСобытие(Источник, Событие, Данные)`.
use crate::form::form;
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::value::Value;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// Seconds between two keys of a scanner. A person needs more even when two keys go down almost together.
pub const GAP: f64 = 0.030;
/// Signs a scan has at least.
const LEAST: usize = 4;
/// What a form is told by a scanner that has no names of its own.
pub const SOURCE: &str = "СканерШтрихкода";
pub const EVENT: &str = "Штрихкод";

/// What an event of a window is for the reader. A sign comes as a key, with the letter it has on an American keyboard, and then as a text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Key(Option<char>), Sign(char), Enter, /** Nothing by itself: a key goes up. */ Quiet, /** The run is over. */ Other }
/// Tells a scanner from a person. Events wait in it while it is not clear who types; none of them is lost.
pub struct Reader<E> { held: Vec<E>, text: String, keys: Vec<Option<char>>, first: f64, last: f64 }
impl<E> Default for Reader<E> { fn default() -> Self { Reader { held: vec![], text: String::new(), keys: vec![], first: 0.0, last: 0.0 } } }
impl<E> Reader<E> {
    pub fn waits(&self) -> bool { !self.held.is_empty() }
    /// Gives everything back: a person has typed it.
    pub fn free(&mut self, out: &mut Vec<E>) { out.append(&mut self.held); self.text.clear(); self.keys.clear() }
    /// The same when the pause is too long for a scanner. `slack`: how exact the times are.
    pub fn pause(&mut self, now: f64, slack: f64, out: &mut Vec<E>) { if now - self.last > GAP + slack { self.free(out) } }
    /// A code without an end: its last sign was long ago.
    pub fn run(&mut self, now: f64, slack: f64) -> Option<String> {
        let count = self.text.chars().count();
        let is_scan = count >= LEAST && self.last - self.first <= count as f64 * GAP && now - self.last > GAP + slack;
        is_scan.then(|| { let code = self.said(); self.held.clear(); self.free(&mut vec![]); code })
    }
    /// An event at its time. What is of a person goes to `out`; the answer is a scan.
    pub fn feed(&mut self, now: f64, slack: f64, what: What, e: E, out: &mut Vec<E>) -> Option<String> {
        self.pause(now, slack, out);
        match what {
            What::Key(_) | What::Sign(_) => {
                if !self.waits() { self.first = now }
                self.last = now;
                match what { What::Key(k) => self.keys.push(k), What::Sign(c) => { self.text.push(c); if c.is_control() { self.keys.push(Some(c)) } } _ => {} }
                self.held.push(e);
            }
            What::Quiet if self.waits() => self.held.push(e),
            What::Quiet => out.push(e),
            What::Enter => {
                let n = self.text.chars().count();
                if n >= LEAST && now - self.first <= n as f64 * GAP {
                    let t = self.said();
                    self.held.clear();
                    self.free(&mut vec![]);
                    return Some(t)
                }
                self.free(out);
                out.push(e);
            }
            What::Other => { self.free(out); out.push(e) }
        }
        None
    }
    /// A scanner thinks that the keyboard is American. When letters of another alphabet come, its keys are read and not the letters.
    fn said(&self) -> String {
        if !self.text.is_ascii() && self.keys.len() == self.text.chars().count() { if let Some(t) = self.keys.iter().copied().collect::<Option<String>>() { return t } }
        self.text.clone()
    }
}
/// Times of `n` signs that a frame of a window has found at `now`: they came one after another since the last one looked at `before`. A window that worked for long has many of them, and nobody types eight signs as fast as that.
pub fn times(before: f64, now: f64, n: usize) -> impl Fn(usize) -> f64 {
    let step = (now - before).max(0.0) / n.max(1) as f64;
    let step = if n >= 8 && step <= 2.0 * GAP { step.min(GAP) } else { step };
    move |k| now - step * (n.max(1) - 1 - k.min(n.max(1) - 1)) as f64
}

/// What a device has said.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard { pub source: String, pub event: String, pub data: String }
type Wake = Box<dyn Fn() + Send>;
/// What the ports of a session have heard. Threads that read them put it here.
#[derive(Clone, Default)]
pub struct Ears(Arc<Mutex<(Vec<Heard>, Option<Wake>)>>);
impl Ears {
    pub(crate) fn tell(&self, h: Heard) {
        let Ok(mut e) = self.0.lock() else { return };
        // nobody listens: the old ones go
        if e.0.len() >= 1000 { e.0.remove(0); }
        e.0.push(h);
        if let Some(w) = &e.1 { w() }
    }
}
impl Interp {
    /// Gives codes of a scanner that this computer has set up to the active form. It may work in another thread.
    pub fn scanned(&self) -> impl Fn(String) + Send + 'static {
        let ears = self.ears.clone();
        move |data| ears.tell(Heard { source: SOURCE.into(), event: EVENT.into(), data })
    }
    /// Calls `f` from another thread when a port has said something.
    pub fn on_heard(&self, f: impl Fn() + Send + 'static) { if let Ok(mut e) = self.ears.0.lock() { e.1 = Some(Box::new(f)) } }
    pub fn heard(&self) -> Vec<Heard> { self.ears.0.lock().map(|mut e| std::mem::take(&mut e.0)).unwrap_or_default() }
    /// Whether a form has `ВнешнееСобытие`.
    pub fn listens(&self, o: &Rc<Obj>) -> bool { let f = form(o); f.items.borrow()[0].event("externalevent").is_some_and(|h| f.def.module.as_ref().is_some_and(|m| m.method(h).is_some())) }
    /// `ВнешнееСобытие` of a form.
    pub fn external(&self, o: &Rc<Obj>, h: &Heard) -> Res<()> { self.fire(o, 0, "externalevent", vec![Value::str(&h.source), Value::str(&h.event), Value::str(&h.data)]).map(|_| ()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types a text: `at` is the time of each sign, Enter goes after them. The answer: the scan and how many events a person has.
    fn run(t: &str, at: &[f64], enter: f64) -> (Option<String>, usize) {
        let (mut r, mut out) = (Reader::default(), vec![]);
        for (n, (c, at)) in t.chars().zip(at).enumerate() { for w in [What::Key(Some(c)), What::Sign(c), What::Quiet] { assert_eq!(r.feed(*at, 0.0, w, n, &mut out), None); } }
        let s = r.feed(enter, 0.0, What::Enter, 99, &mut out);
        assert!(!r.waits());
        (s, out.len())
    }
    fn even(n: usize, step: f64) -> Vec<f64> { (0..n).map(|k| 5.0 + k as f64 * step).collect() }

    #[test]
    fn a_scanner_is_quick() {
        for step in [0.001, 0.010, 0.025, 0.029] { assert_eq!(run("4601234567893", &even(13, step), 5.0 + 13.0 * step), (Some("4601234567893".into()), 0), "{step}") }
    }
    #[test]
    fn a_quick_person_is_not_a_scanner() {
        // 120 words a minute, the best typists, two keys together now and then
        for step in [0.100, 0.060, 0.035] { assert_eq!(run("4601234567893", &even(13, step), 5.0 + 13.0 * step), (None, 13 * 3 + 1), "{step}") }
        assert_eq!(run("привет", &[5.0, 5.008, 5.09, 5.1, 5.18, 5.19], 5.3), (None, 19));
        // three keys at once and Enter
        assert_eq!(run("абв", &even(3, 0.005), 5.02), (None, 10));
        // the last pause is of a person, too
        assert_eq!(run("12345", &even(5, 0.005), 5.1), (None, 16));
    }
    #[test]
    fn what_a_person_typed_before_a_scan_is_his() {
        let (mut r, mut out) = (Reader::default(), vec![]);
        r.feed(1.0, 0.0, What::Sign('x'), 'x', &mut out);
        for (k, c) in "12345".chars().enumerate() { r.feed(1.2 + k as f64 * 0.01, 0.0, What::Sign(c), c, &mut out); }
        assert_eq!((r.feed(1.25, 0.0, What::Enter, '\n', &mut out), &out[..]), (Some("12345".into()), &['x'][..]));
        // a click and a pause let it go
        r.feed(2.0, 0.0, What::Sign('a'), 'a', &mut out);
        r.feed(2.01, 0.0, What::Other, '!', &mut out);
        r.feed(2.02, 0.0, What::Sign('b'), 'b', &mut out);
        r.pause(2.04, 0.0, &mut out);
        assert!(r.waits());
        r.pause(2.06, 0.0, &mut out);
        assert!(!r.waits() && out == ['x', 'a', '!', 'b']);
    }
    #[test]
    fn letters_of_another_keyboard_are_read_by_keys() {
        let (mut r, mut out) = (Reader::default(), vec![]);
        for (k, (key, c)) in [('0', '0'), ('1', '1'), ('Q', 'Й'), ('/', '.'), ('\u{1D}', '\u{1D}'), ('w', 'ц')].into_iter().enumerate() { let t = k as f64 * 0.002; if key != '\u{1D}' { r.feed(t, 0.0, What::Key(Some(key)), 0, &mut out); } r.feed(t, 0.0, What::Sign(c), 0, &mut out); }
        assert_eq!(r.feed(0.012, 0.0, What::Enter, 0, &mut out).as_deref(), Some("01Q/\u{1D}w"));
    }
    #[test]
    fn signs_of_one_frame_came_one_after_another() {
        let t = times(1.0, 1.1, 4);
        assert!((t(3) - 1.1).abs() < 1e-9 && (t(0) - 1.025).abs() < 1e-9);
        // a window worked for 600 ms: 14 signs are a scanner, 6 are a person
        assert!(times(0.0, 0.6, 14)(1) - times(0.0, 0.6, 14)(0) <= GAP + 1e-9 && times(0.0, 0.6, 6)(1) - times(0.0, 0.6, 6)(0) > 0.09);
        assert_eq!(times(1.0, 1.0, 0)(0), 1.0);
    }
}
