//! Where a person stands on a form, as its module sees it (`ТекущийЭлемент`).
use crate::form::{form, What};
use crate::interp::Interp;
use crate::objects::Obj;
use std::rc::Rc;

impl Interp {
    /// A click on a button. Buttons of a bar do not take the place of the person; those of a context menu are of the thing it belongs to.
    pub(crate) fn stand_on(&self, o: &Rc<Obj>, item: usize) {
        let f = form(o);
        let at = {
            let all = f.items.borrow();
            let bar = std::iter::successors(Some(item), |k| Some(all[*k].parent).filter(|p| *p != 0)).find(|k| all[*k].what == What::Bar);
            match bar {
                None => Some(item),
                Some(b) if all[all[b].parent].menu == Some(b) => Some(all[b].parent),
                Some(_) => return,
            }
        };
        f.current.set(at)
    }
    /// The element a person is on: a table and not its column, and the first one he may type in when he has touched nothing yet.
    pub(crate) fn stands_on(&self, o: &Rc<Obj>) -> Option<usize> {
        let f = form(o);
        if let Some(k) = f.current.get() { return Some(self.table_of(o, k).unwrap_or(k)) }
        let all = f.items.borrow();
        let near = |k: usize| std::iter::successors(Some(k), |k| Some(all[*k].parent).filter(|p| *p != 0));
        (1..all.len()).find(|k| matches!(all[*k].what, What::Table | What::Input | What::Check | What::Radio) && near(*k).all(|x| all[x].visible && all[x].enabled && !all[x].gone && all[x].what != What::Bar))
    }
}
