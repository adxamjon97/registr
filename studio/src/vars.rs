//! Variables of a program that stands, as a tree: a value opens when somebody asks, by portions, and a new one is typed in its own line.
use crate::look::{self, line, Line, Look, ROW};
use eframe::egui::{self, vec2, Id, Key, Margin, Modifiers, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder};
use registr::debug::Var;
use std::collections::HashMap;

/// A line of the tree. `of`: the number of the value it is a part of, 0 for a variable; `at`: which one of the parts. `rest`: it is no value, but so many parts are still to be shown.
#[derive(Debug)]
struct Row { depth: usize, path: String, of: u64, at: usize, var: Var, open: bool, rest: usize }
/// A new value that is being typed. `asked`: the number of the question, while there is no answer.
#[derive(Debug)]
struct Edit { path: String, text: String, fresh: bool, asked: Option<u64>, bad: String }

/// What the program has to be asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask { Parts { inside: u64, from: usize }, Set { inside: u64, at: usize, text: String } }

#[derive(Debug, Default)]
pub struct Vars {
    rows: Vec<Row>,
    /// Paths of what is open and how many parts of it were seen: they open again after a step.
    open: HashMap<String, usize>,
    edit: Option<Edit>,
    asks: Vec<Ask>,
    #[cfg(test)]
    places: HashMap<String, Rect>,
}

impl Vars {
    #[cfg(test)]
    pub fn iter(&self) -> impl Iterator<Item = &Var> { self.rows.iter().filter(|r| r.rest == 0).map(|r| &r.var) }
    #[cfg(test)]
    pub fn is_empty(&self) -> bool { self.rows.is_empty() }

    /// The program goes on: values are gone, what was open is remembered.
    pub fn clear(&mut self) { self.rows.clear(); self.edit = None; self.asks.clear() }

    #[cfg(test)]
    pub fn place(&self, path: &str) -> Option<Rect> { self.places.get(path).copied() }

    /// What to ask for since the last time.
    pub fn asks(&mut self) -> Vec<Ask> { std::mem::take(&mut self.asks) }

    fn rows_of(&mut self, depth: usize, up: &str, of: u64, from: usize, list: Vec<Var>) -> Vec<Row> {
        list.into_iter().enumerate().map(|(k, var)| {
            let path = format!("{up}\n{}", var.name);
            let open = var.inside > 0 && self.open.contains_key(&path);
            if open { self.asks.push(Ask::Parts { inside: var.inside, from: 0 }) }
            Row { depth, path, of, at: from + k, var, open, rest: 0 }
        }).collect()
    }

    pub fn put(&mut self, list: Vec<Var>) {
        self.asks.clear();
        self.rows = self.rows_of(0, "", 0, 0, list);
    }

    /// The line after everything that lies under the line `k`.
    fn end(&self, k: usize) -> usize { self.rows[k + 1..].iter().position(|r| r.depth <= self.rows[k].depth).map_or(self.rows.len(), |n| k + 1 + n) }

    /// The answer to `Ask::Parts`.
    pub fn parts(&mut self, of: u64, from: usize, total: usize, list: Vec<Var>) {
        let Some(k) = self.rows.iter().position(|r| r.var.inside == of && r.open) else { return };
        let (depth, path, mut end) = (self.rows[k].depth + 1, self.rows[k].path.clone(), self.end(k));
        match self.rows[end - 1].rest { 0 if from > 0 => return, 0 => {} _ => { end -= 1; self.rows.remove(end); } }
        if from == 0 { self.rows.drain(k + 1..end); end = k + 1 }

        let seen = from + list.len();
        let mut new = self.rows_of(depth, &path, of, from, list);
        if seen < total && !new.is_empty() {
            new.push(Row { depth, path: format!("{path}\n"), of, at: seen, var: Var { name: String::new(), ty: String::new(), text: String::new(), inside: 0 }, open: false, rest: total - seen });
            if self.open.get(&path).is_some_and(|n| *n > seen) { self.asks.push(Ask::Parts { inside: of, from: seen }) }
        }
        self.rows.splice(end..end, new);
        let n = self.open.entry(path).or_default();
        *n = seen.max(*n);
    }

    /// Opens or closes a value, or shows more of it.
    fn turn(&mut self, k: usize) {
        let r = &self.rows[k];
        if r.rest > 0 { return self.asks.push(Ask::Parts { inside: r.of, from: r.at }) }
        if r.var.inside == 0 { return }
        if r.open {
            let end = self.end(k);
            self.rows.drain(k + 1..end);
            self.open.remove(&self.rows[k].path);
        } else {
            self.asks.push(Ask::Parts { inside: r.var.inside, from: 0 });
            self.open.insert(r.path.clone(), 0);
        }
        self.rows[k].open = !self.rows[k].open;
    }

    /// Begins to change a value: simple ones stand in the field as an expression that gives them.
    fn change(&mut self, k: usize) {
        let r = &self.rows[k];
        if r.rest > 0 { return }
        let shown = &r.var.text;
        let text = match &*r.var.ty {
            // people see `1 000,5`, the language reads `1000.5`
            "Число" => shown.replace(['\u{a0}', ' '], "").replace(',', "."),
            "Строка" | "Булево" if !shown.ends_with('…') => shown.clone(),
            _ => String::new(),
        };
        self.edit = Some(Edit { path: r.path.clone(), text, fresh: true, asked: None, bad: String::new() });
    }

    /// The question about the new value has this number.
    pub fn asked(&mut self, n: u64) { if let Some(e) = &mut self.edit { e.asked = Some(n) } }

    /// The answer to `Ask::Set`; false: it is about something else. When it is taken, the variables have to be read again.
    pub fn answered(&mut self, n: u64, r: &Result<String, String>) -> bool {
        let Some(e) = self.edit.as_mut().filter(|e| e.asked == Some(n)) else { return false };
        match r { Ok(_) => self.edit = None, Err(x) => { (e.asked, e.fresh) = (None, true); e.bad = x.clone() } }
        true
    }

    pub fn draw(&mut self, ui: &mut Ui, l: &Look) {
        let (mut turn, mut change) = (None, None);
        #[cfg(test)]
        self.places.clear();
        ScrollArea::vertical().id_salt("vars").auto_shrink(false).show_rows(ui, ROW, self.rows.len(), |ui, rows| for k in rows {
            let r = &self.rows[k];
            if self.edit.as_ref().is_some_and(|e| e.path == r.path) { self.field(ui, l, k); continue }
            let more = if r.rest > 0 { t!("Показать ещё, осталось {n}", n = r.rest) } else { String::new() };
            let (label, note) = if r.rest > 0 { (&more, String::new()) } else { (&r.var.name, r.var.text.replace('\n', " ")) };
            // names stand under each other, with a mark before them or without it
            let fold = (r.var.inside > 0).then_some(r.open);
            let mut e = ui.push_id(&r.path, |ui| line(ui, l, Line { depth: r.depth, fold, leaf: fold.is_none(), label, note: &note, ..Default::default() })).inner;
            #[cfg(test)]
            self.places.insert(r.path.clone(), e.rect);
            if r.rest == 0 { e = e.on_hover_text(format!("{}: {}\n{}", r.var.ty, r.var.text, t!("Изменить: двойной щелчок или F2"))) }
            if e.clicked() { e.request_focus(); turn = Some(k) }
            if e.double_clicked() && fold.is_none() || e.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2)) { change = Some(k) }
        });
        if let Some(k) = turn { self.turn(k) }
        if let Some(k) = change { self.change(k) }
    }

    /// The line of the value that is being changed.
    fn field(&mut self, ui: &mut Ui, l: &Look, k: usize) {
        let (r, Some(e)) = (&self.rows[k], &mut self.edit) else { return };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let left = rect.left() + 28.0 + r.depth as f32 * 16.0;
        let wide = (rect.width() * 0.6).min(rect.right() - left);
        look::text(ui, egui::pos2(left, rect.center().y), &r.var.name, look::sans(look::TEXT), l.text, rect.right() - wide - left - 8.0);

        let place = Rect::from_min_max(egui::pos2(rect.right() - wide, rect.top()), rect.max);
        let id = Id::unique("var-value");
        let edit = egui::TextEdit::singleline(&mut e.text).id(id).hint_text(egui::RichText::new(t!("Выражение, Enter")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 4));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(place));
        inner.spacing_mut().interact_size.y = ROW;
        let mut f = inner.add_enabled(e.asked.is_none(), edit);
        if !e.bad.is_empty() { ui.painter().rect_stroke(place, 6.0, Stroke::new(2.0, l.err), egui::StrokeKind::Inside); f = f.on_hover_text(&e.bad) }
        if std::mem::take(&mut e.fresh) { f.request_focus(); return }
        if e.asked.is_some() || !f.lost_focus() { return }

        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        // Esc or a click beside leaves the value as it was
        if enter && !e.text.trim().is_empty() { self.asks.push(Ask::Set { inside: r.of, at: r.at, text: e.text.trim().into() }) } else { self.edit = None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn var(name: &str, inside: u64) -> Var { Var { name: name.into(), ty: "Число".into(), text: "1".into(), inside } }
    #[test]
    fn a_simple_value_is_typed_over_as_the_language_writes_it() {
        let text = |ty: &str, text: &str| { let mut v = Vars::default(); v.put(vec![Var { ty: ty.into(), text: text.into(), ..var("А", 0) }]); v.change(0); v.edit.unwrap().text };
        assert_eq!([text("Число", "1\u{a0}000,5"), text("Строка", "\"а\"\"б\""), text("Дата", "01.01.2026")], ["1000.5", "\"а\"\"б\"", ""]);
    }
    fn some(from: usize, n: usize) -> Vec<Var> { (from..from + n).map(|k| var(&format!("[{k}]"), 0)).collect() }
    fn names(v: &Vars) -> usize { v.iter().count() }

    #[test]
    fn a_large_value_opens_by_portions_and_opens_again_after_a_step() {
        let mut v = Vars::default();
        v.put(vec![var("А", 0), var("Т", 5), var("Я", 0)]);
        v.turn(1);
        assert_eq!(v.asks(), [Ask::Parts { inside: 5, from: 0 }]);
        v.parts(5, 0, 250, some(0, 100));
        // two variables more, a hundred parts and the line that shows more
        assert_eq!((names(&v), v.rows.len(), v.rows[102].rest), (103, 104, 150));
        v.turn(102);
        assert_eq!(v.asks(), [Ask::Parts { inside: 5, from: 100 }]);
        v.parts(5, 100, 250, some(100, 100));
        assert_eq!((names(&v), v.rows[202].rest, &*v.rows[203].var.name), (203, 50, "Я"));

        v.clear();
        v.put(vec![var("Т", 9)]);
        assert_eq!(v.asks(), [Ask::Parts { inside: 9, from: 0 }]);
        v.parts(9, 0, 250, some(0, 100));
        assert_eq!(v.asks(), [Ask::Parts { inside: 9, from: 100 }]);
        v.parts(9, 100, 250, some(100, 100));
        assert!(v.asks().is_empty() && names(&v) == 201);
        v.turn(0);
        assert_eq!(names(&v), 1);
        // an answer that comes late puts nothing
        v.parts(9, 0, 250, some(0, 100));
        assert_eq!(names(&v), 1);
    }
}
