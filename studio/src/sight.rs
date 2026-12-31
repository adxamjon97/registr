//! What the editor of code shows besides the text; a person turns each thing off by itself.
use registr::tongue::Tongue;
use std::fmt::Write;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight { /** A dot for a space, an arrow for a tab. */ pub blanks: bool, /** Colours of levels. */ pub levels: bool, /** Colours of brackets. */ pub brackets: bool, pub ruler: bool, /** The column of the ruler. */ pub wide: usize, /** Who changed the line of the caret. */ pub author: bool, /** Who changed each line. */ pub authors: bool, /** The language that code is shown in; `None`: that of the file. */ pub tongue: Option<Tongue> }
impl Default for Sight { fn default() -> Self { Self { blanks: true, levels: true, brackets: true, ruler: true, wide: registr::style::WIDE, author: true, authors: false, tongue: None } } }

impl Sight {
    pub const WIDTHS: RangeInclusive<usize> = 80..=200;

    /// Lines of the file of settings; what is not there or cannot be read is as at first.
    pub fn read(text: &str) -> Self {
        let on = |name: &str| !text.lines().any(|l| l == name);
        let wide = text.lines().find_map(|l| l.strip_prefix("code-wide ")?.parse().ok()).filter(|n| Self::WIDTHS.contains(n));

        Self { blanks: on("code-no-blanks"), levels: on("code-no-levels"), brackets: on("code-no-brackets"), ruler: on("code-no-ruler"), wide: wide.unwrap_or(Self::default().wide), author: on("code-no-author"), authors: !on("code-authors"), tongue: text.lines().find_map(|line| Tongue::named(line.strip_prefix("code-tongue ")?)) }
    }
    /// Only what differs is written.
    pub fn write(&self, out: &mut String) {
        for (on, name) in [(self.blanks, "code-no-blanks"), (self.levels, "code-no-levels"), (self.brackets, "code-no-brackets"), (self.ruler, "code-no-ruler"), (self.author, "code-no-author"), (!self.authors, "code-authors")] { if !on { let _ = writeln!(out, "{name}"); } }
        if self.wide != Self::default().wide { let _ = writeln!(out, "code-wide {}", self.wide); }
        if let Some(tongue) = self.tongue { let _ = writeln!(out, "code-tongue {}", tongue.code()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_is_on_at_first() {
        assert_eq!(Sight::read("light\nlang uz\n"), Sight { blanks: true, levels: true, brackets: true, ruler: true, wide: 120, author: true, authors: false, tongue: None });
    }
    #[test]
    fn what_was_turned_off_is_kept() {
        let sight = Sight { blanks: false, ruler: false, wide: 100, authors: true, ..Default::default() };
        let mut text = String::from("dark\n");
        sight.write(&mut text);
        assert_eq!(Sight::read(&text), sight);
    }
    #[test]
    fn a_strange_width_is_not_taken() {
        for t in ["code-wide 20", "code-wide много", "code-wide"] { assert_eq!(Sight::read(t).wide, 120, "{t}") }
    }
}
