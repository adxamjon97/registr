//! The editor of code in the configurator: what it shows, folded blocks, the way back to a place that was left.
use super::*;
use crate::places::{Place, Way};
use crate::sight::Sight;

/// What the keys Ctrl+K wait for.
const FOLD_ALL: Key = Key::Num0;
const UNFOLD_ALL: Key = Key::J;

impl App {
    /// Lines of the menu «Вид»; `None` is a line between groups.
    pub const VIEW: [Option<Cmd>; 20] = [Some(Cmd::Map), Some(Cmd::Blanks), Some(Cmd::Levels), Some(Cmd::Brackets), Some(Cmd::Ruler), Some(Cmd::Wide), Some(Cmd::Burden), Some(Cmd::Numbers), None, Some(Cmd::Author), Some(Cmd::Authors), Some(Cmd::Past), None, Some(Cmd::Fold), Some(Cmd::Unfold), Some(Cmd::FoldAll), Some(Cmd::UnfoldAll), None, Some(Cmd::Back), Some(Cmd::Ahead)];

    /// Whether a command of the view is on now; `None`: it is not a switch.
    pub fn seen_now(&self, c: Cmd) -> Option<bool> {
        Some(match c {
            Cmd::Map => self.sight.map,
            Cmd::Blanks => self.sight.blanks,
            Cmd::Levels => self.sight.levels,
            Cmd::Brackets => self.sight.brackets,
            Cmd::Ruler => self.sight.ruler,
            Cmd::Burden => self.sight.burden,
            Cmd::Author => self.sight.author,
            Cmd::Authors => self.sight.authors,
            Cmd::Numbers => self.tempo.beside && self.tempo.board().is_some(),
            _ => return None,
        })
    }

    pub(super) fn look_other(&mut self, c: Cmd) {
        let (on, name) = match c {
            Cmd::Map => (&mut self.sight.map, t!("Карта кода")),
            Cmd::Blanks => (&mut self.sight.blanks, t!("Пробелы и табуляции")),
            Cmd::Levels => (&mut self.sight.levels, t!("Цвета уровней отступа")),
            Cmd::Brackets => (&mut self.sight.brackets, t!("Цвета парных скобок")),
            Cmd::Burden => (&mut self.sight.burden, t!("Сложность методов")),
            Cmd::Author => (&mut self.sight.author, t!("Автор текущей строки")),
            Cmd::Authors => (&mut self.sight.authors, t!("Авторы всех строк")),
            _ => (&mut self.sight.ruler, t!("Граница строки")),
        };
        *on = !*on;
        self.status = if *on { t!("{name}: включено", name) } else { t!("{name}: выключено", name) };
        self.keep_sight();
    }

    pub(super) fn set_wide(&mut self, wide: usize) {
        (self.sight.wide, self.sight.ruler) = (wide, true);
        self.status = t!("Граница строки: {n} знаков", n = wide);
        self.keep_sight();
    }

    /// The remarks on long lines go with the ruler.
    pub fn keep_sight(&mut self) {
        for i in 0..self.pages.len() { self.check(i) }
        self.focus = Some("code");
        if cfg!(test) { return }
        let mut kept = crate::bases::Bases::load();
        kept.taste.sight = self.sight;
        if let Err(x) = kept.save() { self.status = x }
    }

    /// Widths of a line for the palette: tens, or the number that is typed.
    pub(super) fn widths(typed: &str) -> Vec<usize> {
        let typed = typed.trim();
        match typed.parse::<usize>() {
            Ok(n) if Sight::WIDTHS.contains(&n) => vec![n],
            _ => Sight::WIDTHS.step_by(10).filter(|n| n.to_string().starts_with(typed)).collect(),
        }
    }

    pub(super) fn fold(&mut self, c: Cmd) {
        let Some(d) = self.doc_mut() else { return };
        match c {
            Cmd::Fold => d.text.fold(),
            Cmd::Unfold => d.text.unfold(),
            Cmd::FoldAll => d.text.fold_all(),
            _ => d.text.unfold_all(),
        }
        self.complete.rows.clear();
        (self.reveal, self.focus) = (true, Some("code"));
    }

    /// Keys that are not one stroke, and the side buttons of a mouse. Called before other keys.
    pub fn code_keys(&mut self) {
        let ctx = self.ctx.clone();
        if ctx.input(|i| i.pointer.button_pressed(PointerButton::Extra1)) { self.command(Cmd::Back) }
        if ctx.input(|i| i.pointer.button_pressed(PointerButton::Extra2)) { self.command(Cmd::Ahead) }
        // with Shift these keys give another sign on some keyboards
        for (key, c) in [(Key::OpenCurlyBracket, Cmd::Fold), (Key::CloseCurlyBracket, Cmd::Unfold)] { if ctx.input_mut(|i| i.consume_key(CTRL_SHIFT, key)) { self.command(c) } }

        if self.doc().is_none() { self.chord = false; return }
        if !self.chord { self.chord = ctx.input_mut(|i| i.consume_key(CTRL, Key::K)); return }
        for (key, c) in [(FOLD_ALL, Cmd::FoldAll), (UNFOLD_ALL, Cmd::UnfoldAll)] { if ctx.input_mut(|i| i.consume_key(CTRL, key)) { self.chord = false; self.command(c) } }
        let modifier = |k: &Key| matches!(k, Key::ControlLeft | Key::ControlRight | Key::ShiftLeft | Key::ShiftRight | Key::AltLeft | Key::AltRight);
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, eframe::egui::Event::Key { key, pressed: true, .. } if !modifier(key)))) { self.chord = false }
    }

    /// Where the caret is, when a module is on the screen.
    pub fn place(&self) -> Option<Place> {
        let (line, col) = self.doc()?.1.text.place();
        Some(Place { module: self.name()?, line, col })
    }
    /// After a jump: the place it was made from is kept when it is far.
    pub fn came(&mut self, from: Option<Place>) {
        let Some(from) = from else { return };
        if self.place().is_none_or(|now| from.far(&now)) { self.places.left(from) }
    }
    pub(super) fn walk(&mut self, way: Way) {
        let now = self.place();
        // a module may be gone from the configuration
        while let Some(to) = self.places.step(way, now.clone()) {
            let Some(file) = self.project.as_ref().and_then(|p| p.file(&to.module)) else { continue };
            return self.jump(file, to.line, to.col);
        }
    }
}
