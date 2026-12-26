//! `ПроверитьЗаполнение` of a form: the object it shows and the attributes with `ПроверкаЗаполнения`.
use crate::form::{form, refused, Attr};
use crate::interp::{truth, Interp, Res};
use crate::meta::Kind;
use crate::objects::{Mark, Obj};
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

pub(crate) fn blank(v: &Value) -> bool { match v { Value::Undefined | Value::Null => true, Value::Str(s) => s.trim().is_empty(), Value::Num(n) => n.is_zero(), Value::Date(d) => *d == 0, Value::Ref(_, i) => *i == [0; 16], _ => false } }
impl Interp {
    /// The handler of the form gets the names of what is checked and may take some away: without the name of the main attribute the object is not checked here.
    pub(crate) fn check_form(&self, o: &Rc<Obj>) -> Res<bool> {
        let f = form(o);
        let whole = match self.main_value(o) { Ok(Value::Obj(x)) if matches!(&*x, Obj::Data(d) if self.meta(d.meta).kind != Kind::Constant) => Some(Value::Obj(x)), _ => None };
        let attrs: Vec<Attr> = f.attrs.borrow().clone();
        let names = attrs.iter().filter(|a| a.required || a.main && whole.is_some()).map(|a| a.name.clone()).chain(attrs.iter().flat_map(|a| a.cols.iter().filter(|c| c.required).map(|c| format!("{}.{}", a.name, c.name)))).map(|n| Value::str(&n)).collect();
        let list = Rc::new(Obj::Array(RefCell::new(names)));
        if refused(&self.fire(o, 0, "fillcheckprocessingatserver", vec![Value::Bool(false), Value::Obj(list.clone())])?) { return Ok(false) }
        let Obj::Array(names) = &*list else { return Ok(true) };
        let names: Vec<String> = names.borrow().iter().map(|n| Ok(self.text(n)?.to_lowercase())).collect::<Res<_>>()?;
        let mut ok = true;
        let mut say = |text: String, path: String| { self.say(text.clone(), Some(Mark { text, field: path.clone(), path })); ok = false };
        for a in &attrs {
            let v = || self.path_value(o, &a.low);
            let called = |t: &str, n: &str| if t.is_empty() { crate::ui::label(n) } else { t.to_string() };
            if !(a.main && whole.is_some()) && names.contains(&a.low) { if self.holds_nothing(&v()?)? { say(t!("Поле «{label}» не заполнено", label = called(&a.title, &a.name)), a.name.clone()) } }
            for c in a.cols.iter().filter(|c| names.contains(&format!("{}.{}", a.low, c.low))) {
                let rows = v()?;
                let n = match &rows { Value::Obj(t) => match &**t { Obj::Table(t) => t.rows.borrow().len(), _ => 0 }, _ => 0 };
                for k in 0..n { let r = self.index(&rows, &Value::int(k as i64))?; if blank(&self.get(&r, &c.low)?) { say(t!("Не заполнена колонка «{column}» в строке {n} списка «{table}»", column = called(&c.title, &c.name), n = k + 1, table = called(&a.title, &a.name)), format!("{}[{k}].{}", a.name, c.name)) } }
            }
        }
        if let (Some(v), true) = (whole, attrs.iter().any(|a| a.main && names.contains(&a.low))) { if !truth(&self.call_method(&v, "ПроверитьЗаполнение", vec![])?)? { ok = false } }
        Ok(ok)
    }
    /// An empty value or a collection without elements.
    fn holds_nothing(&self, v: &Value) -> Res<bool> {
        let Value::Obj(o) = v else { return Ok(blank(v)) };
        Ok(match &**o { Obj::Table(t) | Obj::Choice(t) => t.rows.borrow().is_empty(), Obj::Array(a) => a.borrow().is_empty(), _ => false })
    }
    /// An attribute that always holds an object of its kind: `Неопределено` makes it a new one.
    pub(crate) fn never_empty(&self, a: &Attr, v: Value) -> Res { if matches!(v, Value::Undefined) && a.tag.ends_with("FormattedDocument") { crate::aspects::made(self, "FormattedDocument", &[]) } else { Ok(v) } }
}
