//! The safe mode of extensions: code of one that has it on runs as after `УстановитьБезопасныйРежим(Истина)`, see `modes.rs` and `allow.rs`.
//!
//! Whose a method is, is told by its lines: an extended module holds texts of the configuration and of several extensions. A module that is of one extension as a whole is known by its file.
//! What the code calls stays in the safe mode, also the method of the configuration under `ПродолжитьВызов`; code of the configuration that calls a hook goes on without it.
use crate::ext::Applied;
use crate::ext_code::lines_of;
use crate::interp::{Interp, Res};
use crate::parser::{Module, Stmt};
use std::ops::Range;

impl Applied {
    /// Some of the extensions have the safe mode.
    fn limits(&self) -> bool { self.names.iter().any(|n| !self.free.contains(n)) }
    fn held_lines(&self, m: &Module, root: &std::path::Path) -> Box<[Range<u32>]> {
        let rel = m.file.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/").to_lowercase()).unwrap_or_default();
        match self.code.get(&rel) {
            Some(who) if self.free.contains(who) => Box::default(),
            Some(_) => Box::new([0..u32::MAX]),
            None => lines_of(&m.text, |who| self.free.contains(who)).into(),
        }
    }
}

impl Interp {
    /// Where no extension has the safe mode, `begin_module` never asks about extensions.
    pub(crate) fn watch_extensions(&self) { if self.cfg.extended.as_ref().is_some_and(|a| a.limits()) { self.modes.watch() } }
    /// Whether these statements of a module are code of an extension in the safe mode.
    pub(crate) fn held(&self, m: &Module, body: &[Stmt]) -> bool {
        let Some(a) = &self.cfg.extended else { return false };
        let lines = m.held.get_or_init(|| a.held_lines(m, &self.cfg.root));
        // a method without statements has only values of its parameters to count
        !lines.is_empty() && body.first().is_none_or(|s| lines.iter().any(|r| r.contains(&s.line)))
    }
    /// Runs the statements of a module outside of its methods, each with the mode of the one who wrote it.
    pub(crate) fn by_owner<T>(&self, m: &Module, mut run: impl FnMut(&[Stmt]) -> Res<T>) -> Res<()> {
        m.body.chunk_by(|a, b| self.held(m, std::slice::from_ref(a)) == self.held(m, std::slice::from_ref(b))).try_for_each(|part| {
            let modes = self.begin_module(m, part);
            let r = run(part);
            self.end_module(modes);
            r.map(|_| ())
        })
    }
}
