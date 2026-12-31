//! Groups of a list. The base counts the rows of each group in one question; the rows stand in the order of their groups, so a page
//! is read as before by its place, whatever group it is in. What is seen on the screen, headings among rows, is a [`View`].
use super::*;
use crate::meta::Ty;
use std::hash::{Hash, Hasher};

/// More groups than this are nobody's reading: the rows are shown without headings.
pub const MOST: usize = 10_000;
/// A heading. `label`: the field, `text`: its value, `from`: the first row of the group among all rows, `key`: what tells it from the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Head { pub level: usize, pub label: String, pub text: String, pub count: usize, pub from: usize, pub key: u64 }
/// Headings from the top down, a group before those inside of it. `deep`: how many fields there are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heads { pub deep: usize, pub all: Vec<Head> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row { Head(usize), Data(usize) }

/// A field of groups for a query. `label`: how people call it, `terms`: what its rows go by, the last one is the value.
#[derive(Clone)]
pub(crate) struct Level { pub label: String, pub ty: Ty, pub terms: Vec<String>, pub down: bool }
impl Level {
    pub fn order(&self) -> impl Iterator<Item = (String, bool)> + '_ { self.terms.iter().map(|t| (t.clone(), self.down)) }
}
/// The question about the groups: what is chosen, and what stands after the condition.
pub(crate) fn question(all: &[Level]) -> (String, String) {
    let t: Vec<(String, bool)> = all.iter().flat_map(Level::order).collect();
    let join = |f: &dyn Fn(usize, &(String, bool)) -> String| t.iter().enumerate().map(|(k, x)| f(k, x)).collect::<Vec<_>>().join(", ");
    (format!("{}, КОЛИЧЕСТВО(*) КАК К", join(&|k, x| format!("{} КАК Г{k}", x.0))), format!(" СГРУППИРОВАТЬ ПО {} УПОРЯДОЧИТЬ ПО {}", join(&|_, x| x.0.clone()), join(&|_, x| format!("{}{}", x.0, if x.1 { " УБЫВ" } else { "" }))))
}
/// Rows of the answer in the order that [`Feed::sorted`] gives.
pub(super) fn by_hand(all: &[Level], rows: &mut [Vec<Value>]) {
    let down: Vec<bool> = all.iter().flat_map(Level::order).map(|x| x.1).collect();
    rows.sort_by(|a, b| a.iter().zip(b).zip(&down).map(|((a, b), d)| if *d { compare(b, a) } else { compare(a, b) }).find(|o| o.is_ne()).unwrap_or(Ordering::Equal))
}
/// Headings from the answer: values by the terms of the levels, then the number of rows.
pub(crate) fn heads(i: &Interp, all: &[Level], rows: &[Vec<Value>]) -> Result<Heads, String> {
    let texts = i.texts_of(rows.iter().flatten()).map_err(|x| x.to_string())?;
    let mut ends = vec![];
    for l in all { ends.push(ends.last().unwrap_or(&0) + l.terms.len()) }
    let (mut out, mut at) = (Heads { deep: all.len(), all: vec![] }, 0);
    let mut open: Vec<usize> = vec![];
    for (n, r) in rows.iter().enumerate() {
        let count = match r.last() { Some(Value::Num(n)) => usize::try_from(*n).unwrap_or(0), _ => 0 };
        let same = n.checked_sub(1).map_or(0, |p| ends.iter().take_while(|e| r[..**e].iter().zip(&rows[p]).all(|(a, b)| a.eq(b))).count());
        open.truncate(same);
        for (k, l) in all.iter().enumerate().skip(open.len()) {
            let v = &r[ends[k] - 1];
            let text = if matches!(v, Value::Bool(_)) { show(i, v) } else { show_among(i, v, &l.ty, &texts) };
            let text = text.strip_suffix(" 00:00").map(Into::into).unwrap_or(text);
            let mut h = std::hash::DefaultHasher::new();
            (open.last().map(|p| out.all[*p].key), k, &text, id_of(v)).hash(&mut h);
            open.push(out.all.len());
            out.all.push(Head { level: k, label: l.label.clone(), text: if text.trim().is_empty() { t!("пусто").into() } else { text }, count: 0, from: at, key: h.finish() });
        }
        for h in &open { out.all[*h].count += count }
        at += count;
    }
    Ok(out)
}

/// What is seen of a list with groups, some of them folded. Rows of the screen are found by halves, so their number does not matter.
#[derive(Default)]
pub struct View { parts: Vec<Part>, len: usize, rows: usize }
/// Where it begins on the screen, how many rows of data are seen before it, the heading or the first row of the piece and its length.
struct Part { at: usize, before: usize, what: Row, count: usize }
impl View {
    /// `shut`: keys of the folded groups.
    pub fn new(h: &Heads, shut: &HashSet<u64>) -> View {
        let (mut v, mut under) = (View::default(), None);
        for (k, x) in h.all.iter().enumerate() {
            if under.is_some_and(|u| x.level > u) { continue }
            under = shut.contains(&x.key).then_some(x.level);
            v.push(Row::Head(k), 1);
            if x.level + 1 == h.deep && under.is_none() && x.count > 0 { v.push(Row::Data(x.from), x.count) }
        }
        v
    }
    fn push(&mut self, what: Row, count: usize) { self.parts.push(Part { at: self.len, before: self.rows, what, count }); self.len += count; if let Row::Data(_) = what { self.rows += count } }
    /// Lines on the screen: headings and rows that are not folded away.
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn at(&self, n: usize) -> Option<Row> {
        let p = &self.parts[self.parts.partition_point(|p| p.at <= n).checked_sub(1)?];
        Some(match p.what { Row::Data(from) if n - p.at < p.count => Row::Data(from + n - p.at), Row::Head(h) if n == p.at => Row::Head(h), _ => return None })
    }
    fn data(&self) -> impl DoubleEndedIterator<Item = (&Part, usize)> { self.parts.iter().filter_map(|p| if let Row::Data(f) = p.what { Some((p, f)) } else { None }) }
    /// The line of a row of the list; `None`: it is folded away.
    pub fn place(&self, row: usize) -> Option<usize> { self.data().find(|(p, f)| (*f..f + p.count).contains(&row)).map(|(p, f)| p.at + row - f) }
    /// The row that is `by` rows further among those that are seen.
    pub fn step(&self, row: usize, by: isize) -> usize {
        if self.rows == 0 { return row }
        // a folded row stands where its group is
        let now = self.data().find(|(p, f)| row < f + p.count).map_or(self.rows as isize - 1, |(p, f)| if row < f { p.before as isize - (by > 0) as isize } else { (p.before + row - f) as isize });
        let n = now.saturating_add(by).clamp(0, self.rows as isize - 1) as usize;
        self.data().rfind(|(p, _)| p.before <= n).map_or(row, |(p, f)| f + n - p.before)
    }
}
/// Groups that hold a row: opened, they show it.
impl Heads { pub fn over(&self, row: usize) -> impl Iterator<Item = &Head> { self.all.iter().filter(move |h| (h.from..h.from + h.count).contains(&row)) } }

impl Feed {
    fn levels(&self, i: &Interp) -> Vec<Level> {
        if self.ask.groups.is_empty() { return vec![] }
        let fields = self.avail(i);
        self.ask.groups.iter().filter_map(|g| {
            let a = i.field_at(&fields, g)?;
            let low = g.to_lowercase();
            let sorted = self.fields.get(self.ask.sort.0).filter(|f| self.ask.order.is_empty() && f.low == low).map(|_| self.ask.sort.1).or_else(|| self.ask.order.iter().find(|s| s.path.to_lowercase() == low).map(|s| s.down));
            Some(Level { label: a.title, terms: self.terms_of(i, g, true), ty: day(a.ty), down: sorted.unwrap_or(false) })
        }).collect()
    }
    /// What the rows go by before anything else.
    pub(super) fn grouped(&self, i: &Interp) -> impl Iterator<Item = (String, bool)> { self.levels(i).into_iter().flat_map(|l| l.order().collect::<Vec<_>>()) }
    /// The groups of the rows. `None`: there are none, or too many to show.
    pub fn heads(&self, i: &Interp) -> Result<Option<Rc<Heads>>, String> {
        if self.ask.groups.is_empty() || self.count == 0 { return Ok(None) }
        let hand = self.whole.borrow().is_some();
        if let Some((h, by)) = &*self.heads.borrow() { if *by == hand { return Ok(h.clone()) } }
        let all = self.levels(i);
        let (c, p) = self.cond(i);
        let (what, rest) = question(&all);
        let mut r = asked(i, &format!("ВЫБРАТЬ ПЕРВЫЕ {} {what} ИЗ {} КАК Т{c}{rest}", MOST + 1, self.table(i)), p)?.rows;
        if hand { by_hand(&all, &mut r) }
        let h = if r.len() > MOST { None } else { Some(Rc::new(heads(i, &all, &r)?)) };
        *self.heads.borrow_mut() = Some((h.clone(), hand));
        Ok(h)
    }
}
/// A group by a date is a day.
pub(crate) fn day(mut ty: Ty) -> Ty { if ty.date { ty.fine = Default::default() } ty }

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Heads {
        let h = |level, count, from, key| Head { level, label: "П".into(), text: "т".into(), count, from, key };
        // two groups: three rows in two parts, then four rows
        Heads { deep: 2, all: vec![h(0, 3, 0, 1), h(1, 2, 0, 2), h(1, 1, 2, 3), h(0, 4, 3, 4), h(1, 4, 3, 5)] }
    }
    #[test]
    fn headings_stand_among_rows() {
        let v = View::new(&sample(), &HashSet::new());
        let all: Vec<Row> = (0..v.len()).filter_map(|n| v.at(n)).collect();
        use Row::*;
        assert_eq!(all, [Head(0), Head(1), Data(0), Data(1), Head(2), Data(2), Head(3), Head(4), Data(3), Data(4), Data(5), Data(6)]);
        assert_eq!((v.at(12), v.place(2), v.place(6), v.place(7)), (None, Some(5), Some(11), None));
    }
    #[test]
    fn a_folded_group_hides_what_is_in_it() {
        let v = View::new(&sample(), &HashSet::from([1]));
        assert_eq!((v.len(), v.at(0), v.at(1), v.place(1)), (7, Some(Row::Head(0)), Some(Row::Head(3)), None));
    }
    #[test]
    fn arrows_go_over_headings_and_folded_groups() {
        let v = View::new(&sample(), &HashSet::from([3]));
        assert_eq!([v.step(1, 1), v.step(3, -1), v.step(0, -5), v.step(0, 99), v.step(2, 1), v.step(2, -1)], [3, 1, 0, 6, 3, 1]);
    }
    #[test]
    fn nothing_moves_when_all_is_folded() { let v = View::new(&sample(), &HashSet::from([1, 4])); assert_eq!((v.step(5, 1), v.len()), (5, 2)); }
}
