//! What is chosen in a field of a form: `ВыделенныйТекст`, `ПолучитьГраницыВыделения`, `УстановитьГраницыВыделения`.
//! The window tells where a person stands; places are counted in letters from the beginning of the text.
use crate::form::form;
use crate::interp::{secs, Interp, Res};
use crate::objects::Obj;
use crate::value::Value;
use std::rc::Rc;

const KEY: &str = "\0caret";
/// The place as a line and a letter of it, both from one.
fn place(t: &str, at: usize) -> (i64, i64) { t.chars().take(at).fold((1, 1), |(l, c), x| if x == '\n' { (l + 1, 1) } else { (l, c + 1) }) }
fn at(t: &str, line: i64, col: i64) -> usize {
    let start: usize = t.split('\n').take((line - 1).max(0) as usize).map(|l| l.chars().count() + 1).sum();
    let long = t.split('\n').nth((line - 1).max(0) as usize).map_or(0, |l| l.chars().count());
    (start + (col - 1).clamp(0, long as i64) as usize).min(t.chars().count())
}

impl Interp {
    /// A person has chosen these letters of a field, or stands between two of them.
    pub fn stands(&self, o: &Rc<Obj>, item: usize, from: usize, to: usize) {
        let look = &mut form(o).items.borrow_mut()[item].look;
        look.retain(|x| x.0 != KEY);
        look.push((KEY.into(), Value::str(&format!("{} {}", from.min(to), from.max(to)))));
    }
    fn stood(&self, o: &Rc<Obj>, item: usize) -> (usize, usize) {
        let i = form(o).items.borrow();
        i[item].look.iter().find(|x| x.0 == KEY).and_then(|x| { let t = x.1.text(); let (a, b) = t.split_once(' ')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((0, 0))
    }
    fn typed_in(&self, o: &Rc<Obj>, item: usize) -> Res<String> {
        let p = form(o).items.borrow()[item].path.clone();
        match self.path_value(o, &p)? { Value::Obj(t) if matches!(&*t, Obj::Text(_)) => Ok(if let Obj::Text(t) = &*t { t.borrow().clone() } else { String::new() }), v => self.text(&v) }
    }
    pub(crate) fn chosen_text(&self, o: &Rc<Obj>, item: usize) -> Res { let (a, b) = self.stood(o, item); Ok(Value::str(&self.typed_in(o, item)?.chars().skip(a).take(b - a).collect::<String>())) }
    /// The letters that are chosen become these; nothing is chosen: they stand where the person stands.
    pub(crate) fn set_chosen_text(&self, o: &Rc<Obj>, item: usize, new: &str) -> Res<()> {
        let was: Vec<char> = self.typed_in(o, item)?.chars().collect();
        let (a, b) = self.stood(o, item);
        let (a, b) = (a.min(was.len()), b.min(was.len()));
        let t: String = was[..a].iter().copied().chain(new.chars()).chain(was[b..].iter().copied()).collect();
        let p = form(o).items.borrow()[item].path.clone();
        match self.path_value(o, &p)? { Value::Obj(d) if matches!(&*d, Obj::Text(_)) => if let Obj::Text(d) = &*d { *d.borrow_mut() = t; self.touched(o, &p) }, _ => self.put(o, item, None, Value::str(&t))? }
        self.stands(o, item, a, a + new.chars().count());
        Ok(())
    }
    /// With two parameters letters from one, with four: a line and a letter of the beginning and of the end.
    pub(crate) fn caret_call(&self, o: &Rc<Obj>, item: usize, low: &str, a: &mut [Value]) -> Option<Res> {
        let set = match low { "получитьграницывыделения" | "gettextselectionbounds" => false, "установитьграницывыделения" | "settextselectionbounds" => true, _ => return None };
        Some((|| {
            // bounds of a formatted document are bookmarks: they stay as they are
            let p = form(o).items.borrow()[item].path.clone();
            if crate::rich::is(&self.path_value(o, &p)?) { return Ok(Value::Undefined) }
            let t = self.typed_in(o, item)?;
            if set {
                let n = a.iter().map(secs).collect::<Res<Vec<i64>>>()?;
                let (from, to) = match n[..] { [a, b, c, d, ..] => (at(&t, a, b), at(&t, c, d)), [a, b, ..] => ((a - 1).max(0) as usize, (b - 1).max(0) as usize), _ => return Err("Недостаточно фактических параметров".into()) };
                self.stands(o, item, from, to);
                return Ok(Value::Undefined);
            }
            let (from, to) = self.stood(o, item);
            if a.len() >= 4 {
                let ((l, c), (m, d)) = (place(&t, from), place(&t, to));
                for (x, v) in a.iter_mut().zip([l, c, m, d]) { *x = Value::int(v) }
            } else { for (x, v) in a.iter_mut().zip([from, to]) { *x = Value::int(v as i64 + 1) } }
            Ok(Value::Undefined)
        })())
    }
}
