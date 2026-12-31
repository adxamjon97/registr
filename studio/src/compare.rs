//! The page «Сравнение»: this configuration beside another one, what of it is wanted, and the merge. The mockup is the third scene of `docs/muharrir-2.html`.
//! The work is done by `registr::compare` and `registr::merge` in threads; here is what the window knows of it. `compare_view.rs` draws it.
use crate::bsl;
use registr::compare::{Comparison, Mark, What};
use registr::compare_side::{Other, Progress, branches};
use registr::join::Pick;
use registr::lines::changes;
use registr::merge::{Done, Links, Missing, Plan, Question, Rule, Stop, undo, undoable};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};

pub type Spans = Vec<(usize, usize, u8)>;
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What threads bring.
pub enum Got {
    /// The dialog of the system is closed.
    Picked { other: Option<Other> },
    Branches { names: Vec<String> },
    Compared { result: Result<Box<Board>, String> },
    Shown { view: Box<View> },
    Merged { result: Result<Done, Stop> },
    Undone { result: Result<usize, String> },
    Saved { result: Result<String, String> },
}
/// What the application does after a turn of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { Close, /** The files of the configuration are other ones now. */ Reread, /** The merge is wanted: open pages may hold unsaved work. */ Merge { links: Links } }
#[derive(Clone, Debug, PartialEq)]
pub enum Note { Good { text: String }, Bad { text: String } }

/// A line of the tree. `node`: what its flag, its rule and its texts are of; an object whose only change is a module is one line with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub node: usize, pub depth: usize, pub label: String, pub fold: Option<bool> }

/// One line of a text and the colours of its words.
pub struct Half { pub text: String, pub spans: Spans }
/// Lines that stand beside each other. `part`: the number of the place that differs.
pub struct Pair { pub own: Option<Half>, pub other: Option<Half>, pub part: Option<usize> }
/// Both texts of a node. `places`: rows where the places begin; `bare`: whether a place has lines only of ours.
pub struct View { pub node: usize, pub pairs: Vec<Pair>, pub places: Vec<usize>, pub bare: Vec<bool>, /** All disputes of the node and the rows where they are. */ pub disputes: Vec<(Question, usize)>, pub wide: usize, pub fault: Option<String> }

/// A comparison with what a person has decided.
pub struct Board {
    pub c: Arc<Comparison>, pub plan: Plan,
    /// Which objects are seen: changed, added, removed.
    pub seen: [bool; 3],
    pub open: HashSet<usize>, pub rows: Vec<Row>, /** The chosen node. */ pub at: Option<usize>,
    /// How many lines are marked.
    pub marked: usize,
    pub view: Option<View>, asked: Option<usize>, /** The place the eye is brought to. */ pub place: usize, pub go: bool,
}

pub struct Panel {
    pub root: PathBuf, pub branches: Vec<String>, pub other: Option<Other>, pub board: Option<Board>,
    /// What is done now, with a way to stop it.
    pub work: Option<Arc<Progress>>,
    pub note: Option<Note>, pub missing: Vec<Missing>, /** The last merge can be put back. */ pub back: bool, pub busy: bool,
    news: (Sender<Got>, Receiver<Got>), wake: Wake,
}

fn spans(lines: &[&str], code: bool) -> Vec<Spans> {
    let mut state = 0;
    lines.iter().map(|l| { let mut s = vec![]; if code { state = bsl::paint(l, state, &mut s) } s }).collect()
}
impl View {
    pub fn of(c: &Comparison, plan: &Plan, node: usize) -> Self {
        let (texts, fault) = match c.texts(node) { Ok(t) => (t, None), Err(x) => (Default::default(), Some(x)) };
        let code = c.nodes[node].what == What::Module || c.nodes[node].tag == "CommonModule";
        let lines = |t: &'_ str| -> Vec<String> { if t.is_empty() { vec![] } else { t.trim_end_matches('\n').split('\n').map(Into::into).collect() } };
        let (a, b) = (lines(&texts[0]), lines(&texts[1]));
        let (a, b): (Vec<&str>, Vec<&str>) = (a.iter().map(String::as_str).collect(), b.iter().map(String::as_str).collect());
        let (sa, sb) = (spans(&a, code), spans(&b, code));
        let half = |v: &[&str], s: &[Spans], n: usize| Some(Half { text: v[n].into(), spans: s[n].clone() });

        let (mut pairs, mut places, mut bare) = (vec![], vec![], vec![]);
        // rows of our lines and of the other ones, to find disputes by
        let (mut rows_a, mut rows_b) = (vec![0; a.len()], vec![0; b.len()]);
        let (mut i, mut k) = (0, 0);
        let parts = changes(&a, &b);
        let ends = parts.len();
        for (n, p) in parts.into_iter().chain([registr::lines::Part { old: a.len()..a.len(), new: b.len()..b.len() }]).enumerate() {
            while i < p.old.start { (rows_a[i], rows_b[k]) = (pairs.len(), pairs.len()); pairs.push(Pair { own: half(&a, &sa, i), other: half(&b, &sb, k), part: None }); (i, k) = (i + 1, k + 1) }
            if n == ends { break }
            places.push(pairs.len());
            bare.push(p.new.is_empty());
            for x in 0..p.old.len().max(p.new.len()) {
                let (o, w) = (Some(p.old.start + x).filter(|x| *x < p.old.end), Some(p.new.start + x).filter(|x| *x < p.new.end));
                if let Some(o) = o { rows_a[o] = pairs.len() }
                if let Some(w) = w { rows_b[w] = pairs.len() }
                pairs.push(Pair { own: o.and_then(|o| half(&a, &sa, o)), other: w.and_then(|w| half(&b, &sb, w)), part: Some(n) });
            }
            (i, k) = (p.old.end, p.new.end);
        }

        let find = |t: &str, v: &[&str], rows: &[usize]| { let w: Vec<&str> = t.split('\n').collect(); if t.is_empty() { return None } v.windows(w.len()).position(|x| x == w).map(|n| rows[n]) };
        // settled ones, too: a person may change his mind
        let open = Plan { settled: Default::default(), ..plan.clone() };
        let disputes = c.asked(&open, node).unwrap_or_default().into_iter().map(|q| { let at = find(&q.own, &a, &rows_a).or_else(|| find(&q.other, &b, &rows_b)).unwrap_or(0); (q, at) }).collect();
        let wide = a.iter().chain(&b).map(|l| crate::text::column(l, l.len())).max().unwrap_or(0);
        Self { node, pairs, places, bare, disputes, wide, fault }
    }
}

impl Board {
    /// A tree of so many nodes is open from the start.
    const SMALL: usize = 40;

    pub fn new(c: Comparison) -> Self {
        let plan = Plan::of(&c, None);
        let open = if c.nodes.len() <= Self::SMALL { (0..c.nodes.len()).collect() } else { HashSet::new() };
        let mut b = Self { c: Arc::new(c), plan, seen: [true; 3], open, rows: vec![], at: None, marked: 0, view: None, asked: None, place: 0, go: false };
        b.lay();
        b.at = b.rows.first().map(|r| r.node);
        b.count();
        b
    }
    /// The only change of an object that is a module or a whole file: it is shown in the line of the object.
    fn alone(c: &Comparison, n: usize) -> Option<usize> {
        let mut kids = c.under(n);
        let (first, second) = (kids.next()?, kids.next());
        (second.is_none() && c.nodes[n].up.is_none() && c.nodes[first].what == What::Module).then_some(first)
    }
    /// Lines of the tree by what is open and what is seen.
    pub fn lay(&mut self) {
        let c = self.c.clone();
        let mut rows = vec![];
        let mut n = 0;
        let mut hidden: Option<usize> = None;
        while n < c.nodes.len() {
            let x = &c.nodes[n];
            if hidden.is_some_and(|d| x.depth > d) { n += 1; continue }
            hidden = None;
            if x.depth == 0 && !self.seen[match x.mark { Mark::Changed => 0, Mark::Added => 1, Mark::Removed => 2 }] { hidden = Some(0); n += 1; continue }
            if let Some(k) = Self::alone(&c, n) { rows.push(Row { node: k, depth: 0, label: x.title.clone(), fold: None }); hidden = Some(x.depth); n += 1; continue }
            let open = self.open.contains(&n);
            rows.push(Row { node: n, depth: x.depth, label: x.title.clone(), fold: x.group.then_some(open) });
            if x.group && !open { hidden = Some(x.depth) }
            n += 1;
        }
        self.rows = rows;
    }
    /// Marked lines of the whole tree, open or not.
    fn count(&mut self) {
        let c = &self.c;
        let single = |n: usize| c.nodes[n].up.is_some_and(|u| Self::alone(c, u).is_some());
        self.marked = (0..c.nodes.len()).filter(|n| !single(*n) && self.plan.rule(c, *n) != Rule::Keep).count();
    }
    pub fn rule(&self, n: usize) -> Rule { self.plan.rule(&self.c, n) }
    pub fn set(&mut self, n: usize, rule: Rule) { let c = self.c.clone(); self.plan.set(&c, n, rule); self.decided() }
    pub fn flag(&mut self, n: usize, on: bool) { let c = self.c.clone(); if on { self.plan.on(&c, n) } else { self.plan.set(&c, n, Rule::Keep) } self.decided() }
    pub fn settle(&mut self, node: usize, place: usize, pick: Pick) { self.plan.settled.insert((node, place), pick); }
    fn decided(&mut self) { self.count(); (self.view, self.asked) = (None, None) }
    pub fn fold(&mut self, n: usize, open: bool) { if open { self.open.insert(n); } else { self.open.remove(&n); } self.lay() }
    pub fn choose(&mut self, n: usize) { if self.at != Some(n) { (self.at, self.view, self.asked, self.place) = (Some(n), None, None, 0) } }
    /// Goes to a node wherever it is: what hides it opens.
    pub fn show(&mut self, n: usize) {
        let mut up = self.c.nodes[n].up;
        while let Some(u) = up { self.open.insert(u); up = self.c.nodes[u].up }
        self.seen = [true; 3];
        self.lay();
        self.choose(n);
    }
    pub fn step(&mut self, by: isize) {
        let now = self.rows.iter().position(|r| Some(r.node) == self.at).unwrap_or(0);
        if let Some(r) = self.rows.get(now.saturating_add_signed(by)) { let n = r.node; self.choose(n) }
    }
    /// The next place that differs or the one before.
    pub fn walk(&mut self, by: isize) {
        let Some(v) = self.view.as_ref().filter(|v| !v.places.is_empty()) else { return };
        self.place = (self.place as isize + by).rem_euclid(v.places.len() as isize) as usize;
        self.go = true;
    }
}

impl Panel {
    pub fn new(root: PathBuf, wake: Wake) -> Self {
        let mut p = Self { back: undoable(&root), root, branches: vec![], other: None, board: None, work: None, note: None, missing: vec![], busy: false, news: channel(), wake };
        p.look();
        p
    }
    /// Branches may have come since.
    pub fn look(&mut self) { let root = self.root.clone(); self.thread(move || Got::Branches { names: branches(&root) }); }
    fn thread(&self, work: impl FnOnce() -> Got + Send + 'static) {
        let (tx, wake) = (self.news.0.clone(), self.wake.clone());
        std::thread::spawn(move || { let _ = tx.send(work()); wake() });
    }
    /// Asks for a folder or a file by the dialog of the system.
    pub fn pick(&mut self, folder: bool) {
        self.busy = true;
        self.thread(move || {
            let d = rfd::FileDialog::new();
            let path = if folder { d.pick_folder() } else { d.add_filter(t!("Конфигурация .cf"), &["cf"]).pick_file() };
            Got::Picked { other: path.map(|path| if folder { Other::Folder { path } } else { Other::File { path } }) }
        });
    }
    pub fn start(&mut self, other: Other) {
        if self.work.is_some() { return }
        let p = Arc::new(Progress::default());
        (self.work, self.board, self.other) = (Some(p.clone()), None, Some(other.clone()));
        let root = self.root.clone();
        self.thread(move || Got::Compared { result: Comparison::run(&root, &other, &p).map(|c| Box::new(Board::new(c))) });
    }
    pub fn stop(&mut self) { if let Some(p) = &self.work { p.cancel.store(true, Relaxed) } }
    pub fn merge(&mut self, links: Links) {
        let Some(b) = self.board.as_ref().filter(|_| self.work.is_none()) else { return };
        let p = Arc::new(Progress::default());
        (self.work, self.note) = (Some(p.clone()), None);
        let (c, plan) = (b.c.clone(), b.plan.clone());
        self.thread(move || Got::Merged { result: c.merge(&plan, links, &p) });
    }
    pub fn undo(&mut self) {
        if self.work.is_some() { return }
        (self.work, self.note) = (Some(Default::default()), None);
        let root = self.root.clone();
        self.thread(move || Got::Undone { result: undo(&root) });
    }
    pub fn report(&mut self) {
        let Some(c) = self.board.as_ref().map(|b| b.c.clone()) else { return };
        self.busy = true;
        self.thread(move || {
            let Some(to) = crate::saving::dialog().set_file_name(format!("{}.html", t!("Сравнение"))).add_filter("HTML", &["html"]).save_file() else { return Got::Picked { other: None } };
            Got::Saved { result: c.html().and_then(|h| std::fs::write(&to, h).map_err(|x| x.to_string())).map(|_| to.display().to_string()) }
        });
    }
    /// Takes what threads have brought and asks for the texts of the chosen node.
    pub fn hear(&mut self) -> Option<Act> {
        let mut act = None;
        while let Ok(x) = self.news.1.try_recv() {
            match x {
                Got::Branches { names } => self.branches = names,
                Got::Picked { other } => { self.busy = false; if let Some(o) = other { self.note = None; self.start(o) } }
                Got::Saved { result } => { self.busy = false; self.note = Some(match result { Ok(f) => Note::Good { text: t!("Отчёт сохранён: {file}", file = f) }, Err(x) => Note::Bad { text: x } }) }
                Got::Compared { result } => { self.work = None; match result { Ok(b) => self.board = Some(*b), Err(x) => { self.other = None; self.note = Some(Note::Bad { text: x }) } } }
                Got::Shown { view } => if let Some(b) = self.board.as_mut().filter(|b| b.asked == Some(view.node)) { b.view = Some(*view) },
                Got::Merged { result } => {
                    self.work = None;
                    match result {
                        Ok(d) => { self.note = Some(Note::Good { text: t!("Готово, изменено файлов: {n}", n = d.files) }); self.again(); act = Some(Act::Reread) }
                        Err(Stop::Disputes { all }) => {
                            self.note = Some(Note::Bad { text: t!("{n} {n|спор|спора|споров}: обе стороны изменили одно и то же, выберите сами", n = all.len()) });
                            if let (Some(b), Some(q)) = (&mut self.board, all.first()) { b.show(q.node) }
                        }
                        Err(Stop::Missing { all }) => self.missing = all,
                        Err(Stop::Failed { why }) => self.note = Some(Note::Bad { text: why }),
                    }
                }
                Got::Undone { result } => {
                    self.work = None;
                    match result { Ok(n) => { self.note = Some(Note::Good { text: t!("Возвращено файлов: {n}", n) }); self.again(); act = Some(Act::Reread) } Err(x) => self.note = Some(Note::Bad { text: x }) }
                }
            }
        }
        if let Some((c, plan, n)) = self.board.as_mut().and_then(|b| { let n = b.at.filter(|n| b.asked != Some(*n))?; b.asked = Some(n); Some((b.c.clone(), b.plan.clone(), n)) }) { self.thread(move || Got::Shown { view: Box::new(View::of(&c, &plan, n)) }) }
        act
    }
    /// Our files have changed: what is left is compared anew.
    fn again(&mut self) { self.back = undoable(&self.root); if let Some(o) = self.other.clone() { self.start(o) } }
    /// Takes those objects, too, that the chosen ones name.
    pub fn take_missing(&mut self) {
        let all = std::mem::take(&mut self.missing);
        let Some(b) = &mut self.board else { return };
        // what was to go stays, what has not come is taken
        for n in all.iter().filter_map(|m| m.node) { let rule = if b.c.nodes[n].mark == Mark::Removed { Rule::Keep } else { Rule::Take }; b.set(n, rule) }
        self.merge(Links::Checked);
    }
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
