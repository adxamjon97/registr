//! The helper in the configurator: a question on the open module, a change that a person accepts.
use super::*;
use crate::helper::{About, Act, Do as Asks, Fate, Page as Setting};
use registr::ai::{self, Code};

impl App {
    pub(super) fn to_helper(&mut self) {
        self.helper.setup = self.renewed();
        if !self.helper.setup.on { self.helper.close(); return self.to_setting() }
        if self.helper.toggle() { self.focus = Some("code") }
    }
    /// The module the change is of.
    pub fn change_of(&self) -> &str { &self.asked_of.0 }
    fn renewed(&self) -> ai::Setup {
        #[cfg(test)]
        if self.helper.test.is_some() { return self.helper.setup.clone() }
        ai::helper_of_program()
    }
    /// The button: it closes the panel wherever the keyboard is.
    pub fn press_helper(&mut self) { if self.helper.open { self.helper.close(); self.focus = Some("code") } else { self.to_helper() } }
    pub(super) fn to_setting(&mut self) { if self.setting.is_none() { self.setting = Some(Setting::new(About::Code, ai::helper_of_program())) } self.setting_seen = true }
    pub(super) fn save_setting(&mut self) {
        let Some(p) = &mut self.setting else { return };
        if !p.dirty() { return }
        p.saved(ai::set_helper_of_program(&p.now).map(|_| ai::helper_of_program()));
        if p.bad.is_empty() { self.helper.setup = p.now.clone(); if !p.now.on { self.helper.close() } self.status = t!("Настройки помощника сохранены").into() }
    }
    pub fn set(&mut self, a: Asks) { match a { Asks::Save => self.save_setting(), Asks::Try(s) => if let Some(p) = &mut self.setting { p.trying(ai::try_helper(&s)) } } }
    /// What the helper is told of the open module.
    fn code_of(&self) -> Option<Code> {
        let (f, d) = self.doc()?;
        let t = &d.text;
        let selected = t.selection().map(|(a, b)| (a.0, if b.1 == 0 && b.0 > a.0 { b.0 } else { b.0 + 1 }));
        let faults = self.problems.get(f).into_iter().flatten().map(|p| t!("Строка {n}: {text}", n = p.line, text = p.text)).collect();
        Some(Code { name: self.name()?, text: t.text(), line: t.caret.0, selected, faults })
    }
    pub fn aided(&mut self, v: Vec<Act>) {
        for a in v {
            match a {
                Act::Ask => {
                    let s = self.renewed();
                    if !s.on { self.helper.sent(Err(t!("Помощник выключен").into())); continue }
                    if !self.helper.renew(s) { continue }
                    let (Some(c), Some(p)) = (self.code_of(), self.project.clone()) else { self.helper.sent(Err(t!("Откройте модуль, о котором хотите спросить").into())); continue };
                    let r = ai::ask_code(&p.cfg, &self.helper.setup, &c, &self.helper.turns());
                    (self.asked_of, self.shown_change) = ((c.name, c.text), None);
                    self.helper.sent(r)
                }
                Act::Take => if let (Some((_, c)), true) = (self.helper.change(), self.name().is_some_and(|n| n == self.asked_of.0)) {
                    let c = c.clone();
                    self.helper.settle(Fate::Taken);
                    if let Some(d) = self.doc_mut() { d.text.put_lines(c.from, c.to, c.text.replace('\r', "").trim_end_matches('\n')) }
                    self.edited();
                    self.complete.rows.clear();
                    (self.reveal, self.focus) = (true, Some("code"))
                },
                Act::Drop => { self.helper.settle(Fate::Dropped); self.focus = Some("code") }
                Act::Go => if let (Some((_, c)), Some(f)) = (self.helper.change(), self.project.as_ref().and_then(|p| p.file(&self.asked_of.0))) { let l = c.from + 1; self.go(f, l, 1) },
                Act::Settings => self.to_setting(),
                Act::Closed => self.focus = Some("code"),
                Act::Why | Act::Keep(_) => {}
            }
        }
    }
    /// A change that waits is for the very text it was asked of; when that is another one the change is dropped. Called before each drawing.
    pub fn watch_change(&mut self) {
        self.helper.module = self.name().unwrap_or_default();
        let ctx = self.ctx.clone();
        self.helper.tick(&ctx);
        let Some((n, c)) = self.helper.change() else { return };
        let (from, to, here) = (c.from, c.to, self.helper.module == self.asked_of.0);
        let file = self.project.as_ref().and_then(|p| p.file(&self.asked_of.0));
        let same = self.pages.iter().any(|p| matches!(p, Page::Module(f, d) if Some(*f) == file && from <= to && to <= d.text.lines().len() && d.text.is(&self.asked_of.1)));
        if !same { return self.helper.settle(Fate::Stale) }
        if here && self.shown_change != Some(n) { self.shown_change = Some(n); if let Some(d) = self.doc_mut() { d.text.go(from + 1, 1) } self.reveal = true }
    }
}
