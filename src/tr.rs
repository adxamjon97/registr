//! The language of the window: texts of the program are written in Russian where they are shown, `t!("Записать")`, and `tr.txt` has them in the other languages.
//! A new phrase is one more line there; `tests/tr.rs` finds those that are missing. A new language is one more column, its months and dates are in `langs.rs`.
use crate::langs::{self, Lang};
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::LazyLock;

/// Codes and names of the languages, each name in its own one. Russian is the first: it is what the code holds.
pub const LANGS: [(&str, &str); 3] = [("ru", "Русский"), ("uz", "Özbekça"), ("en", "English")];
const OTHER: usize = LANGS.len() - 1;
/// Russian, then the other languages in the order of `LANGS`, with tabs between; `\n` is a new line, `#` begins a remark.
pub const TABLE: &str = include_str!("tr.txt");
static WORDS: LazyLock<HashMap<&'static str, [&'static str; OTHER]>> = LazyLock::new(|| read(TABLE));
/// The language of the whole program. Until a window has chosen one it is Russian: programs without a window and tests do not depend on the machine.
static NOW: AtomicUsize = AtomicUsize::new(0);
static CHOSEN: AtomicBool = AtomicBool::new(false);
thread_local! { /** One thread may speak another language: a test. */ static HERE: Cell<Option<usize>> = const { Cell::new(None) }; }

fn read(t: &'static str) -> HashMap<&'static str, [&'static str; OTHER]> {
    // the few texts with a line break or a quotation mark, written as in code, live as long as the program
    let clean = |s: &'static str| -> &'static str { if s.contains('\\') { Box::leak(s.replace("\\n", "\n").replace("\\\"", "\"").into_boxed_str()) } else { s } };
    t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| { let mut c = l.split('\t').map(clean); Some((c.next()?, [c.next()?, c.next()?])) }).collect()
}
fn at() -> usize { HERE.get().unwrap_or_else(|| NOW.load(Relaxed)) }
fn number(code: &str) -> Option<usize> { let l = langs::find(code)?; LANGS.iter().position(|x| x.0 == l.code) }
/// The code of the language now: `ru`, `uz`, `en`.
pub fn code() -> &'static str { LANGS[at()].0 }
/// How it says months, days and dates.
pub fn lang() -> &'static Lang { langs::of(code()) }
/// Everything is said in this language from now on; an unknown one is Russian.
pub fn set(code: &str) { NOW.store(number(code).unwrap_or(0), Relaxed); CHOSEN.store(true, Relaxed) }
/// The code of the language a window has chosen; none in a program without a window.
pub fn chosen() -> Option<&'static str> { CHOSEN.load(Relaxed).then(code) }
/// The same for this thread only, while `f` runs.
pub fn within<T>(code: &str, f: impl FnOnce() -> T) -> T {
    struct Back(Option<usize>);
    impl Drop for Back { fn drop(&mut self) { HERE.set(self.0) } }
    let _back = Back(HERE.replace(Some(number(code).unwrap_or(0))));
    f()
}
/// The first of the codes there is a table for: what a person has chosen, what the base knows about him, what the system speaks.
pub fn choose(wishes: &[&str]) -> &'static str { wishes.iter().find_map(|w| number(w)).map_or(LANGS[0].0, |n| LANGS[n].0) }

/// A text in the language of the window; one that has no translation stays as it is.
pub fn tr(t: &str) -> &str { match at() { 0 => t, n => WORDS.get(t).map_or(t, |w| w[n - 1]) } }
/// `{name}` is a value, `{n|строка|строки|строк}` the word that goes with the number `n`: as many forms as the language has.
pub fn fill(t: &str, with: &[(&str, &dyn Display)]) -> String {
    let t = tr(t);
    let mut o = String::with_capacity(t.len() + 32);
    let mut rest = t;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}') else { break };
        o.push_str(&rest[..a]);
        let mut parts = rest[a + 1..a + b].split('|');
        let name = parts.next().unwrap_or("");
        match with.iter().find(|x| x.0 == name) {
            None => o.push_str(&rest[a..=a + b]),
            Some((_, v)) if !rest[a..a + b].contains('|') => { let _ = write!(o, "{v}"); }
            Some((_, v)) => {
                let n = v.to_string().chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
                let forms: Vec<&str> = parts.collect();
                o.push_str(forms[lang().form_of(n).min(forms.len() - 1)]);
            }
        }
        rest = &rest[a + b + 1..];
    }
    o.push_str(rest);
    o
}
/// `t!("Записать")` is a text of the window as a `&'static str`; `t!("Удалить {n}?", n)`, `t!("Сохранено: {file}", file = p.display())` a `String` with values.
#[macro_export]
macro_rules! t {
    (@ $k:ident) => { $k };
    (@ $k:ident = $v:expr) => { $v };
    ($t:literal) => { $crate::tr::tr($t) };
    ($t:literal, $($k:ident $(= $v:expr)?),+ $(,)?) => { $crate::tr::fill($t, &[$((stringify!($k), &$crate::t!(@ $k $(= $v)?) as &dyn ::std::fmt::Display)),+]) };
}
/// Texts of a constant: they are in the dictionary, `tr` says them where they are shown.
#[macro_export]
macro_rules! words { ($($t:tt)*) => { $($t)* }; }

/// What the system speaks: `ru_RU.UTF-8`; empty when it does not say.
pub fn system() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        // the low ten bits are the language, the others its country
        return match unsafe { GetUserDefaultUILanguage() } & 0x3ff { 0x19 => "ru", 0x43 => "uz", 0x09 => "en", _ => "" }.into();
    }
    #[cfg(not(windows))]
    {
        let said = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| std::env::var(n).ok()).find(|v| !v.is_empty()).unwrap_or_default();
        // a program started from the Finder has no such variables
        if said.is_empty() && cfg!(target_os = "macos") { return std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().into()).unwrap_or_default() }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts_values_and_forms() {
        assert_eq!((t!("Записать"), code()), ("Записать", "ru"));
        assert_eq!(["ru", "uz", "en"].map(|l| within(l, || t!("Записать"))), ["Записать", "Yoziş", "Save"]);
        for (n, ru, uz, en) in [(1, "1 место", "1 joy", "1 place"), (3, "3 места", "3 joy", "3 places"), (12, "12 мест", "12 joy", "12 places")] {
            assert_eq!(["ru", "uz", "en"].map(|l| within(l, || t!("{n} {n|место|места|мест}", n))), [ru, uz, en]);
        }
        assert!(within("uz", || t!("Имена слева это области в коде: ПолучитьОбласть(\"Строка\"). Параметр пишется в угловых скобках: <Товар>.")).contains("GetArea(\"Row\")"));
        // no translation, no value, a strange bracket: nothing is lost
        assert_eq!(within("uz", || fill("Нет «{x}» {y} {", &[("x", &5)])), "Нет «5» {y} {");
        assert_eq!(within("uz", || tr("Склад").to_string()), "Склад");
        // a thread of its own has the language of the program
        assert_eq!(within("en", || std::thread::spawn(code).join().unwrap()), "ru");
    }
    #[test]
    fn the_language_is_chosen() {
        assert_eq!([choose(&["", "uz", "en_US.UTF-8"]), choose(&["", "", "en_US.UTF-8"]), choose(&["", "", "C.UTF-8"]), choose(&["", "de", "uz_UZ@latin"])], ["uz", "en", "ru", "uz"]);
    }
}
