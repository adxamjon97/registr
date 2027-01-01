//! The reference in the configurator: what F1 opens, what is put into a module, and the hint of a call that is being written.
use super::*;
use crate::call::{self, BOOK, Name};
use crate::edit;
use crate::look::{Look, ROW};
use crate::reference::{Act, Call, Own, Panel, Sign, World, find::Spot, plain, say};
use crate::text::{Pos, column};
use eframe::egui::{Rect, Ui, pos2};
use registr::docs::refs::What;

/// Both panels stand side by side only in a window as wide as this.
const BOTH: f32 = 1500.0;

/// A hint that is seen: the call it is of and its parameter.
struct Hint { sign: Sign, name: Name, open: Pos, start: Pos, arg: usize }
#[derive(Default)]
pub struct Book {
    pub panel: Panel, hint: Option<Hint>, /** The bracket of the call whose hint a person has closed. */ hushed: Option<Pos>, /** The helper was open at the last frame. */ helper: bool, /** The word a card was opened of: line and bytes. */ word: Option<(usize, usize, usize)>,
}

#[cfg(test)]
impl Book {
    /// The name and the parameter of the hint that is seen.
    pub(super) fn seen(&self) -> Option<(String, usize)> { self.hint.as_ref().map(|h| (h.sign.name.clone(), h.arg)) }
}

/// What F1 leads to.
#[derive(Debug, PartialEq)]
enum Goal { Contents, Seek { query: String }, Card { spot: Spot }, Module { file: usize } }

/// Functions of the reference for the list of completion: names of both languages, Russian ones first.
pub(super) fn functions() -> Vec<(String, String)> { names(What::Function) }
/// Objects that `Новый` makes.
pub(super) fn types() -> Vec<(String, String)> { names(What::Object).into_iter().filter(|(n, _)| !n.contains(' ')).collect() }
fn names(what: What) -> Vec<(String, String)> {
    let all = || BOOK.iter().filter(|(_, e)| e.what == what).map(|x| x.1);
    let brief = |e: &registr::docs::refs::Entry| plain(say(&e.text));
    all().map(|e| (e.ru.to_string(), brief(e))).chain(all().map(|e| (e.en.to_string(), brief(e)))).collect()
}

impl App {
    // ---- the panel
    fn with_world<T>(&self, f: impl FnOnce(&World) -> T) -> Option<T> {
        let project = self.project.as_ref()?;
        let text = |n: usize| {
            let typed = self.pages.iter().find_map(|p| if let Page::Module(f, d) = p { (*f == n).then(|| d.text.text()) } else { None });
            typed.unwrap_or_else(|| project.files.get(n).and_then(|f| Disk::read(&f.path).ok()).map(|t| t.text).unwrap_or_default())
        };
        Some(f(&World { project, methods: &self.methods, text: &text }))
    }
    fn own_method(&self, file: usize, name: &str) -> bool { let low = name.to_lowercase(); self.methods.get(file).is_some_and(|m| m.iter().any(|m| m.name.to_lowercase() == low)) }

    /// F1: the card of the word under the caret; in the panel it closes it.
    pub(super) fn to_reference(&mut self) {
        if self.book.panel.open && self.book.panel.inside { self.book.panel.close(); self.focus = Some("code"); return }
        let goal = self.goal();
        self.book.word = self.doc().and_then(|(_, d)| { let (l, b) = d.text.caret; let (from, to) = call::word(&d.text.lines()[l], b); (from < to).then_some((l, from, to)) });
        self.open_reference();

        let mut panel = std::mem::take(&mut self.book.panel);
        match goal {
            Goal::Contents => panel.contents(),
            Goal::Seek { query } => panel.seek(&query),
            Goal::Module { file } => panel.module(file),
            Goal::Card { spot } => { self.with_world(|w| panel.go(&spot, w)); }
        }
        self.book.panel = panel;
    }
    #[cfg(test)]
    pub(super) fn show_spot(&mut self, n: usize, member: Option<usize>) {
        let mut panel = std::mem::take(&mut self.book.panel);
        self.with_world(|w| panel.go(&Spot::Entry { n, member }, w));
        panel.show();
        self.book.panel = panel;
    }
    /// The button: it closes the panel wherever the keyboard is.
    pub fn press_reference(&mut self) { if self.book.panel.open { self.book.panel.close(); self.focus = Some("code") } else { self.open_reference() } }
    fn open_reference(&mut self) {
        #[cfg(not(test))]
        { self.helper.setup = registr::ai::helper_of_program(); }
        self.book.panel.show();
        // the last one that was opened is seen where both do not fit
        self.book.helper = true;
    }
    /// Where two panels do not fit, the one that was opened last stays.
    pub fn one_panel(&mut self, wide: f32) {
        if wide < BOTH && self.helper.open && self.book.panel.open { if self.book.helper { self.helper.close() } else { self.book.panel.close() } }
        self.book.helper = self.helper.open;
        self.book.panel.helped = self.helper.setup.on;
    }
    pub fn draw_reference(&mut self, ui: &mut Ui, l: &Look) {
        if !self.book.panel.open { return }
        let Some(project) = self.project.clone() else { return };
        let mut panel = std::mem::take(&mut self.book.panel);
        let acts = self.with_world(|w| panel.draw(ui, l, &project, w, || self.texts())).unwrap_or_default();
        self.book.panel = panel;

        for a in acts {
            match a {
                Act::Insert { call } => self.put_call(&call),
                Act::Example { code } => self.put_example(&code),
                Act::Code { file, name } => {
                    let low = name.to_lowercase();
                    let text = self.with_world(|w| (w.text)(file)).unwrap_or_default();
                    if let Some(m) = bsl::methods(&text).iter().find(|m| m.name.to_lowercase() == low) { self.go(file, m.line, 1) }
                }
                Act::Ask { name } => {
                    self.helper.text = t!("Объясни «{name}» и покажи пример для этого модуля", name);
                    self.helper.show();
                    self.book.helper = false;
                }
                Act::Closed => self.focus = Some("code"),
            }
        }
    }

    /// What the word under the caret is.
    fn goal(&self) -> Goal {
        let Some((file, d)) = self.doc() else { return Goal::Contents };
        let (lines, caret) = (d.text.lines(), d.text.caret);
        let Some(name) = call::target(lines, caret) else { return Goal::Contents };
        let card = |n| Goal::Card { spot: Spot::Entry { n, member: None } };
        match name {
            Name::New { name } => call::entry(&name).map_or(Goal::Seek { query: name }, card),
            Name::Of { owner, name } => {
                if let Some(file) = self.common(&owner).filter(|f| self.own_method(*f, &name)) { return Goal::Card { spot: Spot::Own { file, name } } }
                let found = call::type_of(lines, caret.0, &owner).and_then(|n| Some((n, call::member(n, &name)?)));
                match found { Some((n, m)) => Goal::Card { spot: Spot::Entry { n, member: Some(m) } }, None => Goal::Seek { query: format!(".{name}") } }
            }
            Name::Plain { name } => {
                if self.own_method(file, &name) { return Goal::Card { spot: Spot::Own { file, name } } }
                if let Some(n) = call::type_of(lines, caret.0, &name) { return card(n) }
                if let Some(n) = call::entry(&name) { return card(n) }
                if let Some(file) = self.common(&name) { return Goal::Module { file } }
                Goal::Seek { query: name }
            }
        }
    }

    // ---- into the module
    /// Puts a call where the caret is; the first parameter is selected, so that it is typed over.
    fn put_call(&mut self, x: &Call) {
        let owner = x.owner.clone();
        let Some(d) = self.doc_mut() else { self.status = t!("Откройте модуль, в который вставить").into(); return };
        let t = &mut d.text;
        let (line, at) = t.caret;
        let text = t.lines()[line].clone();
        let (from, to) = call::word(&text, at);
        let (typed, before) = (text[from..to].to_lowercase(), text[..from].trim_end());

        // the very name is there: its brackets are gone into, a part of it is typed to the end
        let same = t.selection().is_none() && !typed.is_empty() && x.name.to_lowercase().starts_with(&typed);
        if same && text[to..].starts_with('(') { t.caret = (line, to + 1); t.anchor = None; self.focus = Some("code"); return }
        if same { (t.caret, t.anchor) = ((line, to), Some((line, from))) }

        // `А.` is there already: only the name after the dot is wanted
        let dot = before.ends_with('.') && (from == to || same);
        let new = x.new && x.owner.is_empty();
        let has_new = new && ["новый", "new"].iter().any(|w| before.to_lowercase().ends_with(w));
        let head = match (dot || owner.is_empty(), new && !has_new) { (false, _) => format!("{owner}."), (true, true) => "Новый ".into(), _ => String::new() };
        // a property and an object without parameters are written without brackets
        let tail = if x.new && x.args.is_empty() { String::new() } else { format!("({})", x.args.join(", ")) };
        let new = format!("{head}{}{tail}", x.name);
        t.insert(&new);

        let (line, end) = t.caret;
        let begin = end - new.len();
        let own = self.common(&owner).is_some();
        let Some(d) = self.doc_mut() else { return };
        let t = &mut d.text;
        // of a method of an object the name of the object is what is to be typed
        if !dot && !owner.is_empty() && !own { (t.anchor, t.caret) = (Some((line, begin)), (line, begin + owner.len())) }
        else if let Some(a) = x.args.first() { let a0 = begin + head.len() + x.name.len() + 1; (t.anchor, t.caret) = (Some((line, a0)), (line, a0 + a.len())) }
        else if x.free && !tail.is_empty() { (t.anchor, t.caret) = (None, (line, end - 1)) }
        self.after_put();
    }
    /// Puts an example under the line of the caret, laid out as this module is.
    fn put_example(&mut self, code: &str) {
        let Some(d) = self.doc_mut() else { self.status = t!("Откройте модуль, в который вставить").into(); return };
        let t = &mut d.text;
        let line = t.caret.0;
        let now = &t.lines()[line];
        let indent = now[..now.len() - now.trim_start().len()].to_string();
        let spaces = !t.lines().iter().any(|l| l.starts_with('\t')) && t.lines().iter().any(|l| l.starts_with("  "));
        let new = laid(code, &indent, spaces);
        let empty = now.trim().is_empty();
        t.put_lines(if empty { line } else { line + 1 }, line + 1, &new);
        self.after_put();
    }
    fn after_put(&mut self) {
        self.edited();
        self.complete.rows.clear();
        (self.reveal, self.focus, self.book.panel.inside) = (true, Some("code"), false);
    }

    // ---- the hint of a call
    fn sign(&self, name: &Name) -> Option<Sign> {
        let (file, d) = self.doc()?;
        let own = |file: usize, name: &str| self.own_method(file, name).then(|| self.with_world(|w| Own::read(w, file, name)).flatten()).flatten().map(|x| Sign::of_own(&x));
        let sign = match name {
            Name::New { name } => Sign::of_entry(call::entry(name).filter(|n| BOOK[*n].1.what == What::Object)?),
            Name::Plain { name } => match own(file, name) { Some(s) => s, None => Sign::of_entry(call::entry(name).filter(|n| BOOK[*n].1.what == What::Function)?) },
            Name::Of { owner, name } => match self.common(owner) {
                Some(f) => own(f, name)?,
                None => { let n = call::type_of(d.text.lines(), d.text.caret.0, owner)?; Sign::of_member(n, call::member(n, name)?) }
            },
        };
        (!sign.args.is_empty()).then_some(sign)
    }
    /// After the editor has taken its keys: the hint appears at `(` and `,`, follows the caret and goes away with the call.
    pub fn hint_after(&mut self, did: &edit::Did) {
        if !(did.edited || did.moved) { if !did.focused && self.focus.is_none() && !self.complete.rows.is_empty() { self.book.hint = None } return }
        let Some((_, d)) = self.doc() else { return };
        let (l, b) = d.text.caret;
        let typed = did.edited && d.text.lines()[l][..b].ends_with(['(', ',']);
        if typed || self.book.hint.is_some() || self.book.hushed.is_some() { self.show_hint(typed) }
    }
    pub(super) fn ask_hint(&mut self) {
        self.book.hushed = None;
        self.show_hint(true);
        if self.book.hint.is_none() { self.status = t!("Курсор не внутри вызова с известными параметрами").into() }
        self.focus = Some("code");
    }
    /// `new`: another call may be shown, not only the one that is seen.
    fn show_hint(&mut self, new: bool) {
        let call = self.doc().and_then(|(_, d)| call::call(d.text.lines(), d.text.caret));
        let Some(c) = call else { (self.book.hint, self.book.hushed) = (None, None); return };
        if self.book.hushed == Some(c.open) { self.book.hint = None; return }
        self.book.hushed = None;
        if let Some(h) = self.book.hint.as_mut().filter(|h| h.open == c.open && h.name == c.name) { h.arg = c.arg; return }
        if !new && self.book.hint.is_none() { return }
        self.book.hint = self.sign(&c.name).map(|sign| Hint { sign, name: c.name, open: c.open, start: c.start, arg: c.arg });
    }
    pub fn draw_hint(&mut self, ui: &mut Ui, l: &Look, did: &edit::Did, area: Rect) {
        let Some(caret) = did.caret else { return };
        self.draw_word(ui, l, caret, area);
        if self.book.hint.is_none() { return }
        if !did.focused && self.focus != Some("code") { self.book.hint = None; return }
        // without this the editor would lose the keyboard at Esc
        let pane = self.pane();
        ui.memory_mut(|m| m.set_focus_lock_filter(pane, eframe::egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        let popup = !self.complete.rows.is_empty();
        if !popup && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) { self.book.hushed = self.book.hint.take().map(|h| h.open); return }
        let (Some(h), Some((_, d))) = (&self.book.hint, self.doc()) else { return };

        let (line, at) = d.text.caret;
        let cell = ui.fonts_mut(|f| f.glyph_width(&crate::look::mono(edit::SIZE), 'Ж'));
        let start = if h.start.0 == line { h.start } else { (line, d.text.lines()[line].len() - d.text.lines()[line].trim_start().len()) };
        let back = column(&d.text.lines()[line], at) as f32 - column(&d.text.lines()[line], start.1) as f32;
        // the list of completion takes one side of the line, the hint the other
        let high = self.complete.rows.len().min(9) as f32 * ROW + 10.0;
        let list_above = popup && caret.bottom() + high > area.bottom();
        let above = popup && !list_above || !popup && caret.bottom() + 70.0 > area.bottom();
        let x = (caret.left() - back * cell).clamp(area.left() + 8.0, (area.right() - 200.0).max(area.left() + 8.0));
        h.sign.draw(ui.ctx(), l, h.arg, pos2(x, if above { caret.top() - 3.0 } else { caret.bottom() + 3.0 }), above);
    }
    /// The word whose card is open has another ground while the caret stays in it.
    fn draw_word(&self, ui: &Ui, l: &Look, caret: Rect, area: Rect) {
        let (Some((line, from, to)), Some((_, d)), true) = (self.book.word, self.doc(), self.book.panel.open) else { return };
        let (row, at) = d.text.caret;
        if row != line || !(from..=to).contains(&at) || d.text.selection().is_some() || to > d.text.lines()[line].len() { return }
        let cell = ui.fonts_mut(|f| f.glyph_width(&crate::look::mono(edit::SIZE), 'Ж'));
        let x = |b: usize| caret.left() + (column(&d.text.lines()[line], b) as f32 - column(&d.text.lines()[line], at) as f32) * cell;
        ui.painter().with_clip_rect(area).rect_filled(Rect::from_x_y_ranges(x(from)..=x(to), caret.y_range()), 3.0, l.acc.gamma_multiply(0.15));
    }

    // ---- completion
    /// Members of an object whose type the text tells; `before` ends where the dot stood.
    pub(super) fn members_of(&self, before: &str) -> Option<Vec<(String, String)>> {
        let (_, d) = self.doc()?;
        let n = call::type_before(d.text.lines(), d.text.caret.0, before)?;
        Some(BOOK[n].1.members.iter().map(|m| (m.name.to_string(), plain(say(&m.text)))).collect())
    }
}

/// An example with the indent of a module: four spaces of the reference are a tab, unless the module is written with spaces.
fn laid(code: &str, indent: &str, spaces: bool) -> String {
    code.lines().map(|l| {
        let rest = l.trim_start_matches(' ');
        let deep = (l.len() - rest.len()) / 4;
        if rest.is_empty() { String::new() } else { format!("{indent}{}{rest}", if spaces { "    " } else { "\t" }.repeat(deep)) }
    }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_example_takes_the_indent_of_the_module() {
        assert_eq!(laid("Если А Тогда\n    Б();\n\nКонецЕсли;", "\t", false), "\tЕсли А Тогда\n\t\tБ();\n\n\tКонецЕсли;");
        assert_eq!(laid("Если А Тогда\n    Б();", "  ", true), "  Если А Тогда\n      Б();");
    }
}
