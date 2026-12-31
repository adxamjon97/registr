//! Places in code a person has left, so that he can come back: after a jump to a definition, a line of the search, an error, a stop of the program.

/// A line and a letter of a module, both from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub module: String, pub line: usize, pub col: usize }
impl Place {
    /// So near the way back is seen without help.
    const NEAR: usize = 10;
    pub fn far(&self, other: &Self) -> bool { self.module != other.module || self.line.abs_diff(other.line) > Self::NEAR }
    fn same(&self, other: &Self) -> bool { self.module == other.module && self.line == other.line }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Way { Back, Ahead }

#[derive(Default)]
pub struct Places { back: Vec<Place>, ahead: Vec<Place> }
impl Places {
    const MOST: usize = 50;

    /// A jump from here: there is nothing ahead any more.
    pub fn left(&mut self, from: Place) {
        self.ahead.clear();
        self.back.retain(|p| !p.same(&from));
        self.back.push(from);
        if self.back.len() > Self::MOST { self.back.remove(0); }
    }
    pub fn any(&self, way: Way) -> bool { !if way == Way::Back { &self.back } else { &self.ahead }.is_empty() }

    /// The next place that way; `now` is where the person is, when it is code.
    pub fn step(&mut self, way: Way, now: Option<Place>) -> Option<Place> {
        let (from, to) = if way == Way::Back { (&mut self.back, &mut self.ahead) } else { (&mut self.ahead, &mut self.back) };
        let mut place = from.pop()?;
        while now.as_ref().is_some_and(|n| n.same(&place)) { place = from.pop()? }

        to.extend(now);
        Some(place)
    }

    /// Lines have come (or gone, below zero) after line `from` of a module.
    pub fn moved(&mut self, module: &str, from: usize, grown: isize) {
        for p in self.back.iter_mut().chain(&mut self.ahead).filter(|p| p.module == module && p.line > from) { p.line = p.line.saturating_add_signed(grown).max(from) }
    }
    pub fn renamed(&mut self, name: impl Fn(&str) -> String) { self.back.iter_mut().chain(&mut self.ahead).for_each(|p| p.module = name(&p.module)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(module: &str, line: usize) -> Place { Place { module: module.into(), line, col: 1 } }
    fn back(p: &mut Places, now: &Place) -> Option<Place> { p.step(Way::Back, Some(now.clone())) }

    #[test]
    fn goes_back_and_forward_across_modules() {
        let (a, b, c) = (at("А", 5), at("Б", 40), at("А", 90));
        let mut p = Places::default();
        p.left(a.clone());
        p.left(b.clone());
        assert_eq!(back(&mut p, &c), Some(b.clone()));
        assert_eq!(back(&mut p, &b), Some(a.clone()));
        assert_eq!((back(&mut p, &a), p.any(Way::Back)), (None, false));
        assert_eq!(p.step(Way::Ahead, Some(a.clone())), Some(b.clone()));
        assert_eq!(p.step(Way::Ahead, Some(b)), Some(c));
    }
    #[test]
    fn a_new_jump_forgets_what_was_ahead() {
        let mut p = Places::default();
        p.left(at("А", 1));
        back(&mut p, &at("А", 50));
        assert!(p.any(Way::Ahead));
        p.left(at("А", 1));
        assert!(!p.any(Way::Ahead) && p.any(Way::Back));
    }
    #[test]
    fn keeps_the_last_fifty() {
        let mut p = Places::default();
        (1..=70).for_each(|n| p.left(at("А", n * 20)));
        let mut n = 0;
        let mut now = at("Б", 1);
        while let Some(x) = back(&mut p, &now) { now = x; n += 1 }
        assert_eq!((n, now.line), (50, 21 * 20));
    }
    #[test]
    fn places_go_with_their_lines() {
        let mut p = Places::default();
        [at("А", 5), at("А", 30), at("Б", 30)].into_iter().for_each(|x| p.left(x));
        p.moved("А", 10, 3);
        assert_eq!(p.back.iter().map(|x| x.line).collect::<Vec<_>>(), [5, 33, 30]);
        p.moved("А", 28, -8);
        assert_eq!(p.back[1].line, 28);
    }
}
