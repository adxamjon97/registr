//! `НайтиСтроки` and `Найти` of a value table that is searched again and again: after a few searches from end to end the table remembers where values stand.
//! What is remembered is never trusted alone: a row that is found is compared once more, and any change that may move or hide a row makes the table forget.
use crate::fast::{Map, Seed};
use crate::objects::{Col, Key, Obj};
use crate::value::Value;
use std::cell::{Cell, Ref, RefCell, RefMut};
use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;

#[derive(Default)]
enum Home { #[default] None, Lines(std::rc::Weak<Lines>), Tree(std::rc::Weak<Obj>) }
/// Columns of a table; its rows have them, too.
#[derive(Default)]
pub struct Heads { list: RefCell<Vec<Col>>, /** Where the rows with these columns stand: `Владелец()` of a row. */ home: RefCell<Home>, /** Changes when cells of rows may have changed anyhow. */ turn: Cell<u64>, /** Columns somebody searches by. */ keys: Cell<u64>, /** Rows whose cells in those columns have changed since. */ fresh: RefCell<Vec<*const Obj>> }
impl Heads {
    /// The table whose rows these are; the first one stays, copies that share the columns are others.
    pub fn settle(&self, l: &Rc<Lines>) { if matches!(&*self.home.borrow(), Home::None) { *self.home.borrow_mut() = Home::Lines(Rc::downgrade(l)) } }
    pub fn settle_tree(&self, top: &Rc<Obj>) { *self.home.borrow_mut() = Home::Tree(Rc::downgrade(top)) }
    pub fn lines(&self) -> Option<Rc<Lines>> { if let Home::Lines(l) = &*self.home.borrow() { l.upgrade() } else { None } }
    pub fn top(&self) -> Option<Rc<Obj>> { if let Home::Tree(t) = &*self.home.borrow() { t.upgrade() } else { None } }
    pub fn new(list: Vec<Col>) -> Heads { Heads { list: RefCell::new(list), ..Default::default() } }
    pub fn borrow(&self) -> Ref<'_, Vec<Col>> { self.list.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<Col>> { self.changed(); self.list.borrow_mut() }
    fn changed(&self) { self.turn.set(self.turn.get().wrapping_add(1)) }
}
fn bit(c: usize) -> u64 { 1 << c.min(63) }
/// Cells of a row.
pub struct Cells(RefCell<Vec<Value>>);
impl Cells {
    pub fn new(v: Vec<Value>) -> Cells { Cells(RefCell::new(v)) }
    pub fn borrow(&self) -> Ref<'_, Vec<Value>> { self.0.borrow() }
    /// To change them in any way; `h`: the columns of the row.
    pub fn change(&self, h: &Heads) -> RefMut<'_, Vec<Value>> { if h.keys.get() != 0 { h.changed() } self.0.borrow_mut() }
    /// A new value of a cell of the row `me`.
    pub fn put(&self, h: &Heads, me: &Obj, i: usize, v: Value) {
        if h.keys.get() & bit(i) != 0 {
            let mut f = h.fresh.borrow_mut();
            if f.len() < 4096 { if f.last() != Some(&(me as *const Obj)) { f.push(me) } } else { f.clear(); h.keys.set(0); h.changed() }
        }
        self.0.borrow_mut()[i] = v;
    }
}
/// Rows of a table.
#[derive(Default)]
pub struct Lines { list: RefCell<Vec<Rc<Obj>>>, turn: Cell<u64>, /** How many rows were looked through since the table has forgotten. */ seen: Cell<usize>, looks: RefCell<Vec<Look>> }
impl From<Vec<Rc<Obj>>> for Lines { fn from(v: Vec<Rc<Obj>>) -> Lines { Lines { list: RefCell::new(v), ..Default::default() } } }
impl Lines {
    pub fn borrow(&self) -> Ref<'_, Vec<Rc<Obj>>> { self.list.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Vec<Rc<Obj>>> { self.turn.set(self.turn.get().wrapping_add(1)); self.list.borrow_mut() }
    /// One more row at the end: those that were there stay where they are.
    pub fn push(&self, r: Rc<Obj>) { self.list.borrow_mut().push(r) }
}
/// Where rows with the same values of `cols` stand: the first and the last of them, and the next one after each row with its hash. The first `next.len()` rows of the table are here.
/// `moved`: rows that have got other values later, they may stand in the chain of the old ones, too. `whose`: numbers of the first `whose.len()` rows, asked for only when some have moved.
struct Look { cols: Vec<usize>, turns: (u64, u64), at: Map<u64, (u32, u32)>, next: Vec<(u32, u64)>, moved: Map<u64, Vec<u32>>, whose: Map<*const Obj, u32>, count: usize }
const END: u32 = u32::MAX;
/// `None`: an object may be equal to another one, and a hash does not know that.
fn hash<'a>(v: impl Iterator<Item = &'a Value>) -> Option<u64> {
    let mut h = Seed::default().build_hasher();
    for v in v { if matches!(v, Value::Obj(_)) { return None } Key::of(v).hash(&mut h) }
    Some(h.finish())
}
impl Look {
    fn grow(&mut self, rows: &[Rc<Obj>]) {
        for r in &rows[self.next.len()..] {
            let n = self.next.len() as u32;
            let c = crate::table::cells(r);
            let h = hash(self.cols.iter().map(|i| &c[*i]));
            self.next.push((END, h.unwrap_or(0)));
            let Some(h) = h else { continue };
            match self.at.entry(h) {
                std::collections::hash_map::Entry::Occupied(mut e) => { let (_, last) = e.get_mut(); self.next[*last as usize].0 = n; *last = n }
                std::collections::hash_map::Entry::Vacant(e) => { e.insert((n, n)); }
            }
        }
    }
    /// These rows have got other values. `false`: there are too many of them, better to begin anew.
    fn mend(&mut self, rows: &[Rc<Obj>], fresh: &[*const Obj]) -> bool {
        for (i, r) in rows.iter().enumerate().skip(self.whose.len()) { self.whose.insert(Rc::as_ptr(r), i as u32); }
        for f in fresh {
            let Some(n) = self.whose.get(f).copied() else { continue };
            let c = crate::table::cells(&rows[n as usize]);
            let Some(h) = hash(self.cols.iter().map(|i| &c[*i])) else { continue };
            if self.next[n as usize].1 == h && self.at.contains_key(&h) { continue }
            let m = self.moved.entry(h).or_default();
            if let Err(i) = m.binary_search(&n) { m.insert(i, n); self.count += 1 }
        }
        self.count * 4 < rows.len()
    }
}
/// Numbers of the rows that may have these values in these columns, in the order of the table, and maybe others: they have to be compared. `None`: look through all.
pub fn places(heads: &Heads, lines: &Lines, want: &[(usize, &Value)]) -> Option<Vec<usize>> {
    let rows = lines.borrow();
    if rows.len() < 32 || rows.len() >= END as usize || want.is_empty() || want.len() > 8 { return None }
    let h = hash(want.iter().map(|w| w.1))?;
    let mut looks = lines.looks.borrow_mut();
    let turns = (heads.turn.get(), lines.turn.get());
    let fresh = std::mem::take(&mut *heads.fresh.borrow_mut());
    let had = looks.len();
    looks.retain_mut(|l| {
        if l.turns != turns { return false }
        if fresh.is_empty() { return true }
        let new = rows.get(l.next.len()..).unwrap_or(&[]);
        if new.len() * fresh.len() < 1024 && fresh.iter().all(|f| new.iter().any(|r| std::ptr::eq(Rc::as_ptr(r), *f))) { return true }
        l.grow(&rows);
        l.mend(&rows, &fresh)
    });
    if looks.len() < had { lines.seen.set(0); heads.keys.set(looks.iter().flat_map(|l| &l.cols).fold(0, |k, c| k | bit(*c))) }
    let same = |l: &Look| l.cols.len() == want.len() && l.cols.iter().zip(want).all(|(a, b)| *a == b.0);
    let k = match looks.iter().position(same) {
        Some(k) => k,
        None => {
            // remembering costs about as much as a few searches
            let seen = lines.seen.get();
            if seen < rows.len() * 8 { lines.seen.set(seen + rows.len()); return None }
            if looks.len() == 4 { looks.remove(0); }
            looks.push(Look { cols: want.iter().map(|w| w.0).collect(), turns, at: Map::with_capacity_and_hasher(rows.len(), Seed::default()), next: Vec::with_capacity(rows.len()), moved: Map::default(), whose: Map::default(), count: 0 });
            heads.keys.set(looks.iter().flat_map(|l| &l.cols).fold(0, |k, c| k | bit(*c)));
            looks.len() - 1
        }
    };
    looks[k].grow(&rows);
    let l = &looks[k];
    let mut out = vec![];
    if let Some((mut i, _)) = l.at.get(&h).copied() { while i != END { out.push(i as usize); i = l.next[i as usize].0 } }
    if let Some(m) = l.moved.get(&h) { out.extend(m.iter().map(|i| *i as usize)); out.sort_unstable(); out.dedup() }
    Some(out)
}
