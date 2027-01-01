//! Text of a module being edited: caret, selection, history. No window here. Taken from our `CodeEditor` of Weft.
use crate::bsl::{paint, is_word};

pub const TAB: usize = 2;
/// Line and byte in it.
pub type Pos = (usize, usize);

struct Edit { at: Pos, removed: String, inserted: String, /** The caret and the other end of the selection before. */ before: (Pos, Option<Pos>) }

/// What a key does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Left, Right, WordLeft, WordRight, Home, End, DocHome, DocEnd, Up(usize), Down(usize), All,
    Undo, Redo, Back, Delete, BackWord, DeleteWord, Enter, Indent, Unindent, Comment, CopyLine, MoveUp, MoveDown,
}

impl Do {
    /// The text stays as it is.
    pub fn only_moves(self) -> bool { use Do::*; matches!(self, Left | Right | WordLeft | WordRight | Home | End | DocHome | DocEnd | Up(_) | Down(_) | All) }
}

pub struct Text {
    lines: Vec<String>,
    /// State of the highlighter at the start of each line; known up to its length.
    states: Vec<u32>,
    pub caret: Pos,
    pub anchor: Option<Pos>,
    /// The column Up and Down keep to.
    goal: Option<usize>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// The next typed letter joins the last step of the history.
    join: bool,
    /// Grows with every change.
    pub edits: u64,
    pub folds: crate::folds::Folding,
}

/// Column on the screen of byte `at`.
pub fn column(line: &str, at: usize) -> usize { line[..at.min(line.len())].chars().fold(0, next_column) }
fn next_column(c: usize, x: char) -> usize { if x == '\t' { (c / TAB + 1) * TAB } else { c + 1 } }
/// The byte closest to a column on the screen.
pub fn byte_at(line: &str, col: f32) -> usize {
    let mut c = 0;
    for (i, x) in line.char_indices() {
        let next = next_column(c, x);
        if col < (c + next) as f32 / 2.0 { return i }
        c = next;
    }
    line.len()
}
fn indent(line: &str) -> &str { &line[..line.len() - line.trim_start_matches([' ', '\t']).len()] }
fn end_of(at: Pos, text: &str) -> Pos { match text.rsplit_once('\n') { Some((head, last)) => (at.0 + head.matches('\n').count() + 1, last.len()), None => (at.0, at.1 + text.len()) } }

impl Text {
    pub fn new(text: &str) -> Text { Text { lines: text.split('\n').map(String::from).collect(), states: vec![0], caret: (0, 0), anchor: None, goal: None, undo: vec![], redo: vec![], join: false, edits: 0, folds: Default::default() } }
    pub fn lines(&self) -> &[String] { &self.lines }
    pub fn text(&self) -> String { self.lines.join("\n") }
    pub fn is(&self, text: &str) -> bool { let mut t = text.split('\n'); self.lines.iter().all(|l| t.next() == Some(l)) && t.next().is_none() }
    fn end(&self) -> Pos { let l = self.lines.len() - 1; (l, self.lines[l].len()) }
    fn clamp(&self, p: Pos) -> Pos {
        let l = p.0.min(self.lines.len() - 1);
        let mut b = p.1.min(self.lines[l].len());
        while !self.lines[l].is_char_boundary(b) { b -= 1 }
        (l, b)
    }
    pub fn selection(&self) -> Option<(Pos, Pos)> { let a = self.anchor?; (a != self.caret).then(|| (a.min(self.caret), a.max(self.caret))) }
    pub fn slice(&self, a: Pos, b: Pos) -> String {
        if a.0 == b.0 { return self.lines[a.0][a.1..b.1].to_string() }
        let mut s = self.lines[a.0][a.1..].to_string();
        for l in &self.lines[a.0 + 1..b.0] { s.push('\n'); s.push_str(l) }
        s.push('\n');
        s + &self.lines[b.0][..b.1]
    }
    pub fn selected(&self) -> String { self.selection().map(|(a, b)| self.slice(a, b)).unwrap_or_default() }
    /// The caret: line and letter from 1.
    pub fn place(&self) -> (usize, usize) { (self.caret.0 + 1, self.lines[self.caret.0][..self.caret.1].chars().count() + 1) }
    /// Puts the caret on a line and a letter, both from 1.
    pub fn go(&mut self, line: usize, col: usize) {
        let l = (line.max(1) - 1).min(self.lines.len() - 1);
        let b = self.lines[l].char_indices().nth(col.max(1) - 1).map_or(self.lines[l].len(), |x| x.0);
        (self.caret, self.anchor, self.goal, self.join) = ((l, b), None, None, false);
    }
    /// Puts `new` in place of a..b without a trace in the history; returns where it ends.
    fn splice(&mut self, a: Pos, b: Pos, new: &str) -> Pos {
        let tail = self.lines[b.0][b.1..].to_string();
        let mut add: Vec<String> = new.split('\n').map(String::from).collect();
        add[0].insert_str(0, &self.lines[a.0][..a.1]);
        let end = (a.0 + add.len() - 1, add[add.len() - 1].len());
        if let Some(l) = add.last_mut() { l.push_str(&tail) }
        self.folds.moved(a, b, end, &self.lines);
        self.lines.splice(a.0..=b.0, add);
        self.states.truncate(a.0 + 1);
        self.edits += 1;
        end
    }
    fn replace(&mut self, a: Pos, b: Pos, new: &str) {
        let removed = self.slice(a, b);
        let before = (self.caret, self.anchor);
        self.caret = self.splice(a, b, new);
        self.anchor = None;
        self.redo.clear();
        if let Some(e) = self.undo.last_mut().filter(|e| self.join && removed.is_empty() && e.removed.is_empty() && !e.inserted.contains('\n') && (e.at.0, e.at.1 + e.inserted.len()) == a) {
            e.inserted.push_str(new);
            return;
        }
        self.undo.push(Edit { at: a, removed, inserted: new.into(), before });
    }
    /// Typed or pasted text, over the selection if there is one.
    pub fn insert(&mut self, new: &str) {
        let (a, b) = self.selection().unwrap_or((self.caret, self.caret));
        self.replace(a, b, new);
        self.join = new.chars().all(is_word);
        self.goal = None;
    }
    /// Takes `back` letters before the caret away and puts `text` there: the choice of a completion list.
    pub fn complete(&mut self, back: usize, text: &str) {
        let from = (0..back).fold(self.caret, |p, _| if p.1 == 0 { p } else { self.left(p) });
        self.join = false;
        self.replace(from, self.caret, text);
    }
    /// Puts `new` between two places as one step of the history.
    pub fn put(&mut self, from: Pos, to: Pos, new: &str) {
        let (a, b) = (self.clamp(from), self.clamp(to));
        self.join = false;
        self.replace(a.min(b), a.max(b), new);
        self.goal = None;
    }
    /// Puts `new` in place of whole lines `from..to` as one step of the history; empty `new` takes them away.
    pub fn put_lines(&mut self, from: usize, to: usize, new: &str) {
        let n = self.lines.len();
        let (from, to) = (from.min(n), to.clamp(from.min(n), n));
        self.join = false;
        let end = self.end();
        match (to < n, new.is_empty()) {
            (true, _) => self.replace((from, 0), (to, 0), &if new.is_empty() { String::new() } else { format!("{new}\n") }),
            // the last line has no end of its own: the one before it gives its end
            (false, true) if from > 0 => { let a = (from - 1, self.lines[from - 1].len()); self.replace(a, end, "") }
            (false, false) if from == n => self.replace(end, end, &format!("\n{new}")),
            _ => self.replace((from, 0), end, new),
        }
        self.goal = None;
        self.go(from + 1, 1);
    }
    /// The selection, or the whole line without one; `cut` takes it away.
    pub fn copy(&mut self, cut: bool) -> String {
        let l = self.caret.0;
        let (a, b) = self.selection().unwrap_or_else(|| ((l, 0), if l + 1 < self.lines.len() { (l + 1, 0) } else { (l, self.lines[l].len()) }));
        let s = self.slice(a, b);
        if cut { self.join = false; self.replace(a, b, "") }
        s
    }
    fn left(&self, p: Pos) -> Pos {
        match self.lines[p.0][..p.1].char_indices().last() { Some((i, _)) => (p.0, i), None if p.0 > 0 => (p.0 - 1, self.lines[p.0 - 1].len()), None => p }
    }
    fn right(&self, p: Pos) -> Pos {
        match self.lines[p.0][p.1..].chars().next() { Some(c) => (p.0, p.1 + c.len_utf8()), None if p.0 + 1 < self.lines.len() => (p.0 + 1, 0), None => p }
    }
    fn word_left(&self, p: Pos) -> Pos {
        if p.1 == 0 { return self.left(p) }
        let s = self.lines[p.0][..p.1].trim_end();
        (p.0, if s.ends_with(is_word) { s.trim_end_matches(is_word) } else { s.trim_end_matches(|c: char| !is_word(c) && !c.is_whitespace()) }.len())
    }
    fn word_right(&self, p: Pos) -> Pos {
        let line = &self.lines[p.0];
        if p.1 == line.len() { return self.right(p) }
        let s = &line[p.1..];
        let rest = if s.starts_with(is_word) { s.trim_start_matches(is_word) } else { s.trim_start_matches(|c: char| !is_word(c) && !c.is_whitespace()) };
        (p.0, line.len() - rest.trim_start().len())
    }
    /// The name at the caret in lower case, or the selected one: other places of it are shown. A word of the language is none.
    pub fn word_here(&self) -> Option<String> {
        let (a, b) = self.word(self.caret);
        if self.selection().is_some_and(|s| s != (a, b)) { return None }
        let word = &self.lines[a.0][a.1..b.1];
        let name = word.chars().nth(1).is_some() && !word.starts_with(|c: char| c.is_ascii_digit()) && !crate::bsl::is_keyword(word);
        name.then(|| word.to_lowercase())
    }
    /// The word around a place.
    fn word(&self, p: Pos) -> (Pos, Pos) {
        let l = &self.lines[p.0];
        ((p.0, l[..p.1].trim_end_matches(is_word).len()), (p.0, l.len() - l[p.1..].trim_start_matches(is_word).len()))
    }
    /// A click: 1 puts the caret, 2 takes a word, 3 a line. `extend`: from the caret to here.
    pub fn click(&mut self, p: Pos, times: u32, extend: bool) {
        (self.join, self.goal) = (false, None);
        (self.anchor, self.caret) = match times {
            _ if extend => (self.anchor.or(Some(self.caret)), p),
            2 => { let (a, b) = self.word(p); (Some(a), b) }
            3 => (Some((p.0, 0)), if p.0 + 1 < self.lines.len() { (p.0 + 1, 0) } else { self.end() }),
            _ => (Some(p), p),
        };
    }
    /// Lines of the selection; the last one does not count when nothing of it is taken.
    fn block(&self) -> (usize, usize) { match self.selection() { Some((a, b)) => (a.0, if b.1 == 0 && b.0 > a.0 { b.0 - 1 } else { b.0 }), None => (self.caret.0, self.caret.0) } }
    /// Changes whole lines as one step and keeps them selected.
    fn change_lines(&mut self, f: impl Fn(&str) -> String) {
        let (a, b) = self.block();
        let (selected, caret, old) = (self.selection().is_some(), self.caret, self.lines[self.caret.0].len());
        let new: Vec<String> = self.lines[a..=b].iter().map(|l| f(l)).collect();
        self.replace((a, 0), (b, self.lines[b].len()), &new.join("\n"));
        if selected { self.anchor = Some((a, 0)) } else { self.caret = self.clamp((caret.0, (caret.1 + self.lines[caret.0].len()).saturating_sub(old))) }
    }
    /// Lines of the block change places with the one above or below.
    fn move_lines(&mut self, up: bool) {
        let (a, b) = self.block();
        if up && a == 0 || !up && b + 1 == self.lines.len() { return }
        let (from, to) = if up { (a - 1, b) } else { (a, b + 1) };
        let mut l = self.lines[from..=to].to_vec();
        if up { l.rotate_left(1) } else { l.rotate_right(1) }
        let (c, s) = (self.caret, self.anchor);
        self.replace((from, 0), (to, self.lines[to].len()), &l.join("\n"));
        let by = |p: Pos| if up { (p.0 - 1, p.1) } else { (p.0 + 1, p.1) };
        // the end of a selection may stand at the start of the line below the last one
        (self.caret, self.anchor) = (self.clamp(by(c)), s.map(|s| self.clamp(by(s))));
    }
    /// `select`: with Shift. True: the text has changed.
    pub fn act(&mut self, d: Do, select: bool) -> bool {
        let (old, sel, before) = (self.caret, self.selection(), self.edits);
        let mut goal = None;
        let to = match d {
            Do::Left => sel.filter(|_| !select).map_or_else(|| self.left(old), |s| s.0),
            Do::Right => sel.filter(|_| !select).map_or_else(|| self.right(old), |s| s.1),
            Do::WordLeft => self.word_left(old),
            Do::WordRight => self.word_right(old),
            Do::Home => { let i = indent(&self.lines[old.0]).len(); (old.0, if old.1 == i { 0 } else { i }) }
            Do::End => (old.0, self.lines[old.0].len()),
            Do::DocHome => (0, 0),
            Do::DocEnd => self.end(),
            Do::Up(n) | Do::Down(n) => {
                let g = *self.goal.get_or_insert(column(&self.lines[old.0], old.1));
                goal = Some(g);
                let l = if matches!(d, Do::Up(_)) { old.0.saturating_sub(n) } else { (old.0 + n).min(self.lines.len() - 1) };
                (l, byte_at(&self.lines[l], g as f32))
            }
            Do::All => { (self.anchor, self.caret) = (Some((0, 0)), self.end()); return false }
            d => { self.join = false; self.goal = None; self.change(d, sel); return self.edits != before }
        };
        if select { self.anchor.get_or_insert(old); } else { self.anchor = None }
        (self.caret, self.goal, self.join) = (to, goal, false);
        false
    }
    fn change(&mut self, d: Do, sel: Option<(Pos, Pos)>) {
        let old = self.caret;
        // a step is two spaces; a module of 1C keeps its tabs, but the text of a query never has them
        let step = if self.lines.iter().any(|line| line.starts_with('\t')) && !self.lines[old.0].trim_start().starts_with('|') { "\t" } else { "  " };
        match d {
            Do::Undo => if let Some(e) = self.undo.pop() { self.splice(e.at, end_of(e.at, &e.inserted), &e.removed); (self.caret, self.anchor) = e.before; self.redo.push(e) },
            Do::Redo => if let Some(e) = self.redo.pop() { self.caret = self.splice(e.at, end_of(e.at, &e.removed), &e.inserted); self.anchor = None; self.undo.push(e) },
            Do::Back | Do::Delete | Do::BackWord | Do::DeleteWord => {
                let (a, b) = sel.unwrap_or_else(|| match d { Do::Back => (self.left(old), old), Do::BackWord => (self.word_left(old), old), Do::Delete => (old, self.right(old)), _ => (old, self.word_right(old)) });
                if a != b { self.replace(a, b, "") }
            }
            Do::Enter => {
                let from = sel.map_or(old, |s| s.0);
                let new = self.in_string(from).unwrap_or_else(|| { let i = indent(&self.lines[from.0]); format!("\n{}", &i[..i.len().min(from.1)]) });
                self.insert(&new);
                self.join = false;
            }
            Do::Indent if sel.is_some_and(|(a, b)| a.0 != b.0) => self.change_lines(|l| if l.is_empty() { String::new() } else { format!("{step}{l}") }),
            Do::Indent => { self.insert(step); self.join = false }
            Do::Unindent => self.change_lines(|l| l.strip_prefix('\t').unwrap_or_else(|| &l[TAB.min(l.len() - l.trim_start_matches(' ').len())..]).to_string()),
            Do::Comment => {
                let (a, b) = self.block();
                let all = self.lines[a..=b].iter().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with("//"));
                self.change_lines(|l| {
                    let (i, t) = l.split_at(indent(l).len());
                    if t.is_empty() { l.into() } else if all { let t = &t[2..]; format!("{i}{}", t.strip_prefix(' ').unwrap_or(t)) } else { format!("{i}// {t}") }
                });
            }
            Do::CopyLine => {
                let (a, b) = self.block();
                let t = self.lines[a..=b].join("\n");
                let end = (b, self.lines[b].len());
                self.replace(end, end, &format!("\n{t}"));
                self.caret = self.clamp((old.0 + b + 1 - a, old.1));
            }
            Do::MoveUp => self.move_lines(true),
            Do::MoveDown => self.move_lines(false),
            _ => {}
        }
    }
    /// What a new line begins with when `at` is inside a string: `|`, two spaces deeper than the statement, and the step of the line before.
    fn in_string(&mut self, at: Pos) -> Option<String> {
        self.colours(at.0);
        let (line, state) = (&self.lines[at.0], self.states[at.0]);
        let left = &line[..at.1];
        if paint(left, state, &mut vec![]) == 0 || left.trim_start().starts_with("//") { return None }
        let margin = indent(line);
        if let Some(text) = left.trim_start().strip_prefix('|').filter(|_| state != 0) { return Some(format!("\n{margin}|{}", indent(text))) }
        if state != 0 { return None }
        Some(format!("\n{margin}  |"))
    }
    /// Colours of a line: first byte, end, number of the colour.
    pub fn colours(&mut self, line: usize) -> Vec<(usize, usize, u8)> {
        let mut spans = vec![];
        while self.states.len() <= line {
            let l = self.states.len() - 1;
            spans.clear();
            let s = paint(&self.lines[l], self.states[l], &mut spans);
            self.states.push(s);
        }
        spans.clear();
        paint(&self.lines[line], self.states[line], &mut spans);
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_change_as_one_step() {
        for (from, to, new, is) in [(1, 2, "x\ny", "a\nx\ny\nc"), (1, 1, "x", "a\nx\nb\nc"), (0, 2, "", "c"), (2, 3, "z", "a\nb\nz"), (1, 3, "", "a"), (3, 3, "d", "a\nb\nc\nd"), (0, 3, "", "")] {
            let mut t = Text::new("a\nb\nc");
            t.put_lines(from, to, new);
            assert_eq!((t.text().as_str(), t.caret.0), (is, from.min(t.lines().len() - 1)), "{from}..{to}");
            t.act(Do::Undo, false);
            assert!(t.is("a\nb\nc") && !t.act(Do::Undo, false));
            t.act(Do::Redo, false);
            assert!(t.is(is));
        }
    }
    #[test]
    fn typing_undo_and_lines() {
        let mut t = Text::new("\tА = 1;\nБ = 2;");
        t.go(1, 100);
        assert!(t.act(Do::Enter, false));
        for c in ["В", "г"] { t.insert(c) }
        assert_eq!(t.text(), "\tА = 1;\n\tВг\nБ = 2;");
        t.act(Do::Undo, false);
        assert_eq!(t.text(), "\tА = 1;\n\t\nБ = 2;", "letters typed together go together");
        t.act(Do::Redo, false);
        t.act(Do::All, false);
        t.act(Do::Comment, false);
        assert_eq!(t.text(), "\t// А = 1;\n\t// Вг\n// Б = 2;");
        t.act(Do::Comment, false);
        t.act(Do::Unindent, false);
        assert_eq!(t.text(), "А = 1;\nВг\nБ = 2;");
        t.go(3, 1);
        t.act(Do::MoveUp, false);
        assert_eq!((t.text().as_str(), t.place()), ("А = 1;\nБ = 2;\nВг", (2, 1)));
        t.act(Do::CopyLine, false);
        assert_eq!((t.text().as_str(), t.place()), ("А = 1;\nБ = 2;\nБ = 2;\nВг", (3, 1)));
        while t.act(Do::Undo, false) {}
        assert!(t.is("\tА = 1;\nБ = 2;"));
    }
    #[test]
    fn moving_and_selecting() {
        let mut t = Text::new("Тест.Продать(1);\n\tЕсли");
        t.act(Do::WordRight, true);
        assert_eq!(t.selected(), "Тест");
        t.click((0, "Тест.Пр".len()), 2, false);
        assert_eq!(t.selected(), "Продать");
        assert_eq!(t.copy(true), "Продать");
        t.act(Do::Undo, false);
        t.go(1, 7);
        t.act(Do::Down(1), false);
        // letter 7 stands at column 6, a tab takes two
        assert_eq!(t.place(), (2, 6));
        t.act(Do::Up(1), false);
        assert_eq!(t.place(), (1, 7), "the column is kept");
        assert_eq!(t.copy(false), "Тест.Продать(1);\n");
        t.act(Do::DocEnd, false);
        t.complete(2, "ли Тогда");
        assert_eq!(t.lines()[1], "\tЕсли Тогда");
    }
    #[test]
    fn a_step_is_two_spaces() {
        let mut t = Text::new("А = 1;");
        t.act(Do::Indent, false);
        assert_eq!(t.text(), "  А = 1;");
        t.act(Do::Unindent, false);
        assert_eq!(t.text(), "А = 1;");
        let mut t = Text::new("\tЗапрос = Новый Запрос(\"\n");
        t.go(1, 25);
        t.act(Do::End, false);
        t.act(Do::Enter, false);
        assert_eq!(t.lines()[1], "\t  |", "a query stands two spaces deeper, in a module with tabs, too");
        t.act(Do::Indent, false);
        assert_eq!(t.lines()[1], "\t  |  ", "and has no tabs");
    }
}
