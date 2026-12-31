//! Groups of a form that fold and that pop up: `Поведение`, `ЗаголовокСвернутогоОтображения`, `ОтображениеУправления`, `Скрыть`, `Показать`, `Скрыта`. What a person has folded is remembered for this form.
use crate::form::{form, Item};
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::settings::Store;
use crate::shown::{fold, folded, word};
use crate::value::Value;
use std::rc::Rc;

/// The group comes up over the form instead of moving what is under it.
pub fn pops(i: &Item) -> bool { word(i, "поведение") == "Всплывающая" }
/// The heading alone looks like a link: there is no mark of a group beside the usual text.
pub fn by_link(i: &Item) -> bool { word(i, "отображениеуправления") == "ГиперссылкаЗаголовка" }

impl Interp {
    fn folds_of(&self, o: &Rc<Obj>) -> String { format!("{}/Группы", form(o).def.name) }
    /// The heading of a group as it stands now: folded, it may have a title of its own.
    pub fn group_title(&self, o: &Rc<Obj>, k: usize) -> String {
        let own = { let i = &form(o).items.borrow()[k]; if folded(i) == Some(true) { i.look.iter().rev().find(|x| x.0 == "заголовоксвернутогоотображения").map(|x| x.1.clone()) } else { None } };
        match own.map(|v| self.text(&v)) { Some(Ok(t)) if !t.is_empty() => t, _ => self.title_of(o, k) }
    }
    /// The person folds a group or opens it. A base that is busy only means that it is not remembered.
    pub fn turn_group(&self, o: &Rc<Obj>, k: usize, shut: bool) {
        fold(o, k, shut);
        let (name, up) = { let i = &form(o).items.borrow()[k]; (i.name.clone(), pops(i)) };
        if up || !self.can_named("saveuserdata", "configuration.") { return }
        let _ = self.keep_settings(&[(Store::System, &self.folds_of(o), &name, Some(Value::Bool(shut)))]);
    }
    /// Before `ПриСозданииНаСервере`: what the module says there comes after what the person did the last time.
    pub(crate) fn begin_folds(&self, o: &Rc<Obj>) -> Res<()> {
        if !form(o).items.borrow().iter().any(|i| folded(i).is_some() && !pops(i)) { return Ok(()) }
        for (name, v) in self.settings(Store::System, &self.folds_of(o))? {
            let k = form(o).items.borrow().iter().position(|i| i.name == name && folded(i).is_some() && !pops(i));
            if let (Some(k), Value::Bool(shut)) = (k, v) { fold(o, k, shut) }
        }
        Ok(())
    }
}
