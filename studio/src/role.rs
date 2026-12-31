//! The page of the rights of a role: objects and what may be done with them in plain words, at the right the chosen object with its restriction. The mockup is `docs/muharrir-2.html`, scene 2.
//! Changes go to the text of `Rights.xml`, see `registr::role_draft`; how it looks is in `role/view.rs`.
use eframe::egui::Context;
use registr::db::Stopper;
use registr::meta::Config;
use registr::role_draft::{self, Column, KINDS, Mark, Moved, Object, RoleDraft, Rule, Template};
use registr::role_try::{self, Ask, Tried};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
pub mod view;

/// Which objects are seen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shown { Given, Limited, All }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Row { /** The number in `KINDS` and how many objects it has. */ Group(usize, usize), Object(usize) }
/// What a thread says of a restriction: whether it is right, then what was counted.
type Verdict = Result<Result<Tried, String>, String>;
/// A look at a restriction in another thread.
#[derive(Default)]
struct Trial { /** What it was asked for: the object, the text, the values. */ of: Option<(String, String, Vec<(String, String)>)>, since: Option<Instant>, wait: Option<Receiver<Verdict>>, stop: Arc<Mutex<Option<Stopper>>>, done: Option<Verdict> }
impl Trial { fn stop(&mut self) { self.wait = None; if let Ok(mut s) = self.stop.lock() { if let Some(s) = s.take() { s.stop() } } } }
impl Drop for Trial { fn drop(&mut self) { self.stop() } }

pub struct RolePage {
    pub name: String, pub draft: RoleDraft, root: PathBuf, cfg: Arc<Config>,
    objects: Vec<Object>, rows: Vec<Row>, folded: HashSet<&'static str>,
    pub shown: Shown, pub query: String, /** How many objects each of `Shown` has. */ pub counts: [usize; 3],
    /// The chosen object, and the column the keyboard is in.
    pub at: Option<usize>, col: usize, /** The keyboard was used last: its place is seen. */ keys: bool, reveal: bool,
    /// What went on or off together with the last change, or why it was refused.
    pub note: Option<Result<String, String>>,
    /// The text of a restriction that is being typed: the right, the number of the rule.
    typed: Option<(String, usize, String)>,
    /// Restrictions of the other rights are seen by themselves.
    apart: bool, /** All rights of the object are seen. */ all: bool,
    parts: Option<(String, Vec<String>)>,
    values: HashMap<String, String>, trial: Trial,
    /// The template that is being changed: its old name, the new text.
    template: Option<(Option<String>, Template)>, bad: Option<String>,
}

impl RolePage {
    pub fn open(root: &Path, cfg: Arc<Config>, name: &str) -> Result<RolePage, String> {
        let draft = RoleDraft::open(root, name)?;
        let mut p = RolePage { name: name.into(), draft, root: root.into(), cfg, objects: role_draft::objects(root)?, rows: vec![], folded: HashSet::new(), shown: Shown::Given, query: String::new(), counts: [0; 3], at: None, col: 0, keys: false, reveal: false, note: None, typed: None, apart: false, all: false, parts: None, values: HashMap::new(), trial: Trial::default(), template: None, bad: None };
        p.count();
        if p.counts[0] == 0 { p.shown = Shown::All }
        p.list();
        p.at = p.rows.iter().find_map(|r| if let Row::Object(o) = r { (p.objects[*o].tag != "Configuration").then_some(*o) } else { None });
        Ok(p)
    }
    /// The same page after the configuration was read again.
    pub fn after(mut self, root: &Path, cfg: Arc<Config>) -> Option<RolePage> {
        if !root.join("Roles").join(format!("{}.xml", self.name)).is_file() { return None }
        let path = self.chosen().map(|o| o.path.clone());
        if let Ok(v) = role_draft::objects(root) { self.objects = v }
        if !self.dirty() { if let Ok(d) = RoleDraft::open(root, &self.name) { if d.text() != self.draft.text() { self.draft = d } } }
        (self.cfg, self.parts) = (cfg, None);
        self.count();
        self.list();
        self.at = path.and_then(|p| self.objects.iter().position(|o| o.path == p));
        Some(self)
    }
    pub fn dirty(&self) -> bool { self.draft.changed() || self.typed.as_ref().is_some_and(|(r, k, t)| self.chosen().is_some_and(|o| self.draft.rules(&o.path, r).get(*k).is_none_or(|x| x.text != *t))) }
    pub fn chosen(&self) -> Option<&Object> { self.objects.get(self.at?) }
    /// The object with this path becomes the chosen one.
    #[cfg(test)]
    pub fn choose(&mut self, path: &str) { if let Some(n) = self.objects.iter().position(|o| o.path == path) { self.to(n) } }
    fn to(&mut self, n: usize) {
        if self.at == Some(n) { return }
        self.leave_text();
        (self.at, self.apart, self.note) = (Some(n), false, None);
    }
    fn count(&mut self) {
        let by_parts = self.draft.owners_of_parts();
        let given = self.objects.iter().filter(|o| self.draft.any(&o.path) || by_parts.contains(&o.path.to_lowercase())).count();
        self.counts = [given, self.objects.iter().filter(|o| self.draft.limited(&o.path)).count(), self.objects.len()];
    }
    /// Lines of the table. Called when what is sought changes, not after each change of a right: a line does not run away from under the pointer.
    pub fn list(&mut self) {
        let low = self.query.trim().to_lowercase();
        let by_parts = self.draft.owners_of_parts();
        let fits = |o: &Object| (low.is_empty() || o.name.to_lowercase().contains(&low)) && match self.shown { Shown::All => true, Shown::Limited => self.draft.limited(&o.path), Shown::Given => self.draft.any(&o.path) || by_parts.contains(&o.path.to_lowercase()) };
        let found: Vec<usize> = (0..self.objects.len()).filter(|n| fits(&self.objects[*n])).collect();
        self.rows.clear();
        for part in found.chunk_by(|a, b| self.objects[*a].tag == self.objects[*b].tag) {
            let tag = self.objects[part[0]].tag;
            self.rows.push(Row::Group(KINDS.iter().position(|k| k.0 == tag).unwrap_or(0), part.len()));
            // what was found is seen in folded groups, too
            if !self.folded.contains(tag) || !low.is_empty() { self.rows.extend(part.iter().map(|n| Row::Object(*n))) }
        }
    }
    pub fn show(&mut self, s: Shown) { self.leave_text(); self.shown = s; self.list() }
    pub fn fold(&mut self, kind: usize) { let tag = KINDS[kind].0; if !self.folded.remove(tag) { self.folded.insert(tag); } self.list() }

    // ---- changes

    fn done(&mut self, r: Result<Moved, String>) {
        self.note = match r { Ok(m) => Some(m.said()).filter(|t| !t.is_empty()).map(Ok), Err(x) => Some(Err(x)) };
        self.count();
    }
    /// A box is pressed: a half one becomes whole.
    pub fn press(&mut self, n: usize, c: Column) {
        let path = self.objects[n].path.clone();
        let m = self.draft.column(&path, c);
        if m == Mark::None { return }
        self.leave_text();
        let r = self.draft.set_column(&path, c, m != Mark::On);
        self.done(r);
    }
    pub fn put(&mut self, path: &str, right: &str, on: bool) { self.leave_text(); let r = self.draft.set(path, right, on); self.done(r) }
    pub fn back(&mut self, forward: bool) -> bool {
        (self.typed, self.note) = (None, None);
        let ok = self.draft.back(forward);
        self.count();
        ok
    }
    pub fn save(&mut self) -> Result<(), String> { self.leave_text(); self.draft.save() }
    /// The text that is being typed goes to its place.
    pub fn leave_text(&mut self) {
        let Some((right, k, text)) = self.typed.take() else { return };
        let Some(path) = self.chosen().map(|o| o.path.clone()) else { return };
        let mut rules = self.draft.rules(&path, &right);
        if rules.get(k).is_none_or(|r| r.text == text) { return }
        if text.trim().is_empty() { rules.remove(k); } else { rules[k].text = text.trim_end().to_string() }
        self.set_rules(&right, rules)
    }
    /// Rights that may have a restriction and are given, in the order of the columns.
    fn limits(&self) -> Vec<&'static str> { let Some(o) = self.chosen() else { return vec![] }; ["Read", "Insert", "Update", "Delete"].into_iter().filter(|r| role_draft::restricts(o.tag, r) && self.draft.given(&o.path, r)).collect() }
    /// All of them have one restriction.
    pub fn same(&self) -> bool { let Some(o) = self.chosen() else { return true }; let v = self.limits(); !self.apart && v.windows(2).all(|w| self.draft.rules(&o.path, w[0]) == self.draft.rules(&o.path, w[1])) }
    pub fn set_rules(&mut self, right: &str, rules: Vec<Rule>) {
        let Some(path) = self.chosen().map(|o| o.path.clone()) else { return };
        let rights = if self.same() { self.limits() } else { vec![right] };
        let r = self.draft.set_rules(&path, &rights, &rules).map(|_| Moved::default());
        self.done(r);
    }
    /// The restriction of reading holds for the other rights, or each has its own.
    pub fn set_same(&mut self, on: bool) {
        self.leave_text();
        self.apart = !on;
        let (Some(path), true) = (self.chosen().map(|o| o.path.clone()), on) else { return };
        let (rules, rights) = (self.draft.rules(&path, "Read"), self.limits());
        let r = self.draft.set_rules(&path, &rights, &rules).map(|_| Moved::default());
        self.done(r);
    }
    fn parts(&mut self) -> Vec<String> {
        let Some(path) = self.chosen().map(|o| o.path.clone()) else { return vec![] };
        if self.parts.as_ref().is_none_or(|p| p.0 != path) { let v = role_draft::parts(&self.root, &path).unwrap_or_default(); self.parts = Some((path.clone(), v)) }
        let mut v = self.parts.as_ref().map(|p| p.1.clone()).unwrap_or_default();
        // standard fields are named by the role only
        for p in self.draft.named_parts(&path) { if !path.starts_with("Subsystem.") && !v.iter().any(|x| x.to_lowercase() == p.to_lowercase()) { v.push(p.into()) } }
        v
    }

    // ---- a restriction is tried

    /// The text of the restriction on the screen, with what is being typed.
    fn text(&self) -> Option<String> {
        let o = self.chosen()?;
        if !self.limits().contains(&"Read") { return None }
        match &self.typed { Some((r, 0, t)) if r == "Read" => Some(t.clone()), _ => self.draft.rules(&o.path, "Read").into_iter().next().map(|r| r.text) }
    }
    /// Called before each drawing: asks a thread when the text stands still, takes its answer.
    fn look(&mut self, ctx: &Context, base: &str) {
        match self.trial.wait.as_ref().map(Receiver::try_recv) {
            Some(Ok(v)) => { self.trial.wait = None; self.trial.done = Some(v) }
            Some(Err(TryRecvError::Disconnected)) => { self.trial.wait = None; self.trial.done = Some(Err(t!("Внутренняя ошибка").into())) }
            _ => {}
        }
        let now = self.chosen().map(|o| o.path.clone()).zip(self.text()).map(|(p, t)| { let mut v: Vec<(String, String)> = self.values.iter().map(|(a, b)| (a.clone(), b.clone())).collect(); v.sort(); (p, t, v) });
        if now != self.trial.of {
            // another object or a typed letter: what was said is not about this
            let first = now.as_ref().map(|x| &x.0) != self.trial.of.as_ref().map(|x| &x.0);
            self.trial.stop();
            if first { self.trial.done = None; self.values.clear() }
            let of = now.map(|(p, t, v)| (p, t, if first { vec![] } else { v }));
            (self.trial.since, self.trial.of) = (of.is_some().then(Instant::now), of);
        }
        let Some(since) = self.trial.since else { return };
        let left = Duration::from_millis(400).saturating_sub(since.elapsed());
        if !left.is_zero() { return ctx.request_repaint_after(left) }
        self.trial.since = None;
        let Some((object, text, values)) = self.trial.of.clone() else { return };
        let ask = Ask { cfg: self.cfg.clone(), base: base.trim().into(), role: self.draft.text().into(), object, text, values };
        let (tx, rx) = channel();
        let stop: Arc<Mutex<Option<Stopper>>> = Default::default();
        (self.trial.wait, self.trial.stop) = (Some(rx), stop.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = role_try::check(&ask.cfg, &ask.role, &ask.object, &ask.text).map(|_| role_try::count(&ask, |s| if let Ok(mut x) = stop.lock() { *x = Some(s) }));
            if let Ok(mut x) = stop.lock() { *x = None }
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
#[path = "role/tests.rs"]
mod tests;
