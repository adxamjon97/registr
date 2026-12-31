//! The helper in the window of a user: where its panel stands and what is done with an answer.
use super::*;
use crate::helper::{self, Act};

/// So often the window looks whether an administrator has changed the settings.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(60);
impl Work {
    /// Whether there is a button of the helper: an administrator may turn it on, others see it only when it works.
    pub(super) fn aids(&self) -> bool { self.helper.setup.on || self.helper.settings }
    /// The settings as the base has them now.
    pub(super) fn renewed(&mut self) -> registr::ai::Setup {
        self.helped = Instant::now();
        #[cfg(test)]
        if self.helper.test.is_some() { return self.helper.setup.clone() }
        self.helper.settings = self.i.is_admin();
        self.i.helper().unwrap_or_default()
    }
    /// The button or the key: `key` closes the panel only when the keyboard is in it.
    pub(super) fn to_helper(&mut self, key: bool) {
        self.helper.setup = self.renewed();
        if !self.helper.setup.on { self.helper.close(); if self.helper.settings { self.helper_settings() } return }
        if key { self.helper.toggle(); } else if self.helper.open { self.helper.close() } else { self.helper.show() }
    }
    fn helper_settings(&mut self) {
        self.to_access();
        if matches!(self.page, Page::Access(_)) { self.try_go(Leave::Access(Tab::Helper)) }
    }
    pub(super) fn aid(&mut self, l: &Look, ui: &mut Ui, held: bool) {
        if self.helped.elapsed() > AGAIN && !self.helper.busy() { let s = self.renewed(); if !s.on { self.helper.close() } if !self.helper.asking() { self.helper.setup = s } }
        let v = self.helper.draw(ui, l, held);
        self.aided(v)
    }
    pub(super) fn aided(&mut self, v: Vec<Act>) {
        for a in v {
            match a {
                Act::Ask | Act::Why => {
                    let s = self.renewed();
                    if !s.on { self.helper.sent(Err(t!("Администратор выключил помощника").into())); continue }
                    if !self.helper.renew(s) { continue }
                    let r = if a == Act::Ask { self.i.ask_data(&self.helper.turns()) } else { match self.helper.rows() { Some(x) => self.i.ask_why(x), None => continue } };
                    self.helper.sent(r)
                }
                Act::Keep(n) => {
                    let Some(helper::Entry { ask, got: helper::Got::Data(x), .. }) = self.helper.talk.get(n) else { continue };
                    let title = ask.lines().next().unwrap_or("").trim_end_matches(['?', '.', ' ']).to_string();
                    let doc = helper::paper(x, &title);
                    if !self.free() { continue }
                    if !self.bare() || self.paper.is_some() || self.preview.is_some() { self.beside_tab() }
                    self.paper = Some((doc, title));
                    self.note = t!("Таблица открыта в новой вкладке. Её можно сохранить в файл или напечатать").into()
                }
                Act::Settings => self.helper_settings(),
                Act::Take | Act::Drop | Act::Go | Act::Closed => {}
            }
        }
    }
    /// A tab that had only a document has nothing any more.
    pub(super) fn gone_paper(&mut self) { if self.bare() { self.gone() } }
}
