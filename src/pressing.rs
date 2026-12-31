//! `registr forms --press <конфигурация> <база>`: presses every button a person can reach on each form that opens, each on a new form, and tells what went wrong. For the author of a configuration and for ours: nobody answers questions here, and what the buttons write stays in the base.
use crate::form::{form, Item, What};
use crate::interp::{Exc, Interp};
use crate::objects::Obj;
use crate::value::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What came of the buttons: those pressed, faults with their places, and standard commands that are not known here and so not shown, with numbers.
#[derive(Default)]
pub struct Pressed { pub all: usize, pub refused: usize, pub faults: Vec<(String, String)>, pub unknown: BTreeMap<String, usize> }

/// Standard commands of a table that a window does itself: without one there is nobody to do them.
const OF_WINDOW: [&str; 6] = ["find", "cancelsearch", "findbycurrentvalue", "copytoclipboard", "listsettings", "choose"];

impl Interp {
    /// Presses all buttons of the form `name`.
    pub fn press_form(&self, name: &str, out: &mut Pressed) {
        // a dialog of files is closed without a choice
        self.picks.set(Some(|_| vec![]));
        let Some(f) = self.fresh(name) else { return };
        let all = form(&f).items.borrow().clone();
        self.away_with(&f);

        for (k, x) in all.iter().enumerate().filter(|x| x.1.what == What::Button && !x.1.gone) {
            if !self.works(&f, &x.command) { if let Some(c) = x.command.to_lowercase().split_once("standardcommand.") { *out.unknown.entry(c.1.into()).or_default() += 1 } continue }
            if !reached(&all, k) || x.command.to_lowercase().rsplit_once("standardcommand.").is_some_and(|c| OF_WINDOW.contains(&c.1)) { continue }
            let Some(f) = self.fresh(name) else { continue };
            // a form may be made anew with other elements
            if form(&f).items.borrow().get(k).is_none_or(|y| y.name != x.name) { self.away_with(&f); continue }
            out.all += 1;
            let _ = self.stand_first(&f, true);
            // a new object that nobody wrote yet: 1C shows such buttons grey
            let new = self.main_value(&f).is_ok_and(|v| matches!(&v, Value::Obj(o) if matches!(&**o, Obj::Data(d) if d.is_new.get())));
            match self.press(&f, k).and_then(|_| self.ended_all()) {
                Err(e) if e.raised() => out.refused += 1,
                Err(e) if new && ["запишите объект", "не записан"].iter().any(|t| e.to_string().contains(t)) => out.refused += 1,
                Err(e) => out.faults.push((format!("{name}: {}", x.name), told(&e))),
                Ok(()) => {}
            }
            self.away_with(&f);
        }
    }
    fn fresh(&self, name: &str) -> Option<Rc<Obj>> {
        let f = self.create_form(name, &Value::Undefined).ok().flatten()?;
        let shown = matches!(self.show_form(&f), Ok(true));
        if !shown { self.away_with(&f) }
        shown.then_some(f)
    }
    /// Closes everything that is open, `f` too, and forgets what was asked.
    fn away_with(&self, f: &Rc<Obj>) {
        let _ = self.close_form(f, Value::Undefined, true);
        let rest = self.opened.borrow().clone();
        rest.iter().for_each(|f| { let _ = self.close_form(f, Value::Undefined, true); });
        self.opened.borrow_mut().clear();
        self.asks.borrow_mut().clear();
        self.messages.borrow_mut().clear();
    }
}
/// Whether a person sees the element and may use it. Another page or a folded group is a click away.
fn reached(all: &[Item], k: usize) -> bool { std::iter::successors(Some(k), |k| Some(all[*k].parent).filter(|p| *p != 0)).all(|k| all[k].visible && all[k].enabled && !all[k].gone) }
fn told(x: &Exc) -> String { x.to_string().split_whitespace().collect::<Vec<_>>().join(" ") }
