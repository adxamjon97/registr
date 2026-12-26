//! What runs millions of times: letters in lower case, names of modules kept once, a quick hash.
use crate::text::Text;
use crate::lexer::Sym;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

/// A letter in lower case for Latin and Cyrillic; `None`: ask the big tables.
#[inline]
fn small(c: char) -> Option<char> {
    Some(match c as u32 {
        0x41..=0x5A | 0x410..=0x42F => char::from_u32(c as u32 + 0x20)?,
        // signs that have no other case, too: a hard space, «», –, №
        0..=0x7F | 0x80..=0xBF | 0x430..=0x45F | 0x2000..=0x20FF | 0x2116 => c,
        0x400..=0x40F => char::from_u32(c as u32 + 0x50)?,
        _ => return None,
    })
}
/// `str::to_lowercase`, the same answer sooner.
pub fn low(s: &str) -> String {
    if s.is_ascii() { return s.to_ascii_lowercase() }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() { match small(c) { Some(c) => out.push(c), None => return s.to_lowercase() } }
    out
}
/// Whether `s` in lower case is `low`, without making a text.
pub fn is(s: &str, low: &str) -> bool {
    let mut b = low.chars();
    for c in s.chars() { match small(c) { Some(c) => if b.next() != Some(c) { return false }, None => return s.to_lowercase() == low } }
    b.next().is_none()
}
/// The order of two texts in lower case.
pub fn order(a: &str, b: &str) -> Ordering {
    // what is the same at the beginning needs no look at the letters
    let mut k = a.as_bytes().iter().zip(b.as_bytes()).take_while(|(x, y)| x == y).count();
    while !a.is_char_boundary(k) || !b.is_char_boundary(k) { k -= 1 }
    if a[..k].chars().next_back().is_some_and(|c| small(c).is_none()) { k = 0 }
    let (mut x, mut y) = (a[k..].chars(), b[k..].chars());
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal, (None, _) => return Ordering::Less, (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) => match (small(p), small(q)) {
                (Some(p), Some(q)) => if p != q { return p.cmp(&q) },
                _ => return a.to_lowercase().cmp(&b.to_lowercase()),
            },
        }
    }
}
/// `c.is_alphabetic() || c == '_'`, and `is_alphanumeric`.
#[inline]
pub fn letter(c: char) -> bool { match c as u32 { 0x41..=0x5A | 0x61..=0x7A | 0x5F | 0x400..=0x45F => true, 0..=0x7F => false, _ => c.is_alphabetic() } }
#[inline]
pub fn letter_or_digit(c: char) -> bool { letter(c) || c.is_ascii_digit() || (!c.is_ascii() && c.is_alphanumeric()) }

/// A hash for names and keys: quick, another one in every run of the program.
#[derive(Clone, Copy)]
pub struct Seed(u64);
impl Default for Seed {
    fn default() -> Seed {
        static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        Seed(*SEED.get_or_init(|| std::collections::hash_map::RandomState::new().hash_one(1u8)))
    }
}
impl BuildHasher for Seed { type Hasher = Quick; fn build_hasher(&self) -> Quick { Quick(self.0) } }
pub struct Quick(u64);
impl Quick {
    #[inline]
    fn mix(&mut self, x: u64) { let m = ((self.0 ^ x) as u128) * 0x9E37_79B9_7F4A_7C15; self.0 = (m as u64) ^ ((m >> 64) as u64) ^ x.rotate_left(23); }
}
impl Hasher for Quick {
    #[inline]
    fn write(&mut self, b: &[u8]) {
        let mut p = b.chunks_exact(8);
        for c in &mut p { self.mix(u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])) }
        let r = p.remainder();
        if !r.is_empty() { let mut x = r.len() as u64; for y in r { x = x << 8 | *y as u64 } self.mix(x) }
    }
    #[inline]
    fn write_u8(&mut self, n: u8) { self.mix(n as u64 + 1) }
    #[inline]
    fn write_u32(&mut self, n: u32) { self.mix(n as u64) }
    #[inline]
    fn write_u64(&mut self, n: u64) { self.mix(n) }
    #[inline]
    fn write_usize(&mut self, n: usize) { self.mix(n as u64) }
    #[inline]
    fn finish(&self) -> u64 { self.0 }
}
pub type Map<K, V> = HashMap<K, V, Seed>;
/// Tables of names written in the program, by either name in lower case.
pub type Names<T> = std::sync::OnceLock<HashMap<String, T, Seed>>;
pub fn by_name<T: Copy>(all: &'static Names<T>, list: impl Iterator<Item = (&'static str, T)>, low: &str) -> Option<T> {
    // the first of two alike is found, as a search from the beginning would
    all.get_or_init(|| { let mut m = HashMap::default(); for (n, v) in list { for n in n.split('|') { m.entry(self::low(n)).or_insert(v); } } m }).get(low).copied()
}

/// So many names are kept; one more, and the table begins anew.
const MOST: usize = 200_000;
/// A name with its form in lower case; a name that was met before is not made again.
pub fn sym(s: &str) -> Sym {
    thread_local!(static ALL: RefCell<Map<Text, Text>> = RefCell::default());
    ALL.with(|all| {
        let mut all = all.borrow_mut();
        if let Some((name, low)) = all.get_key_value(s) { return Sym { name: name.clone(), low: low.clone() } }
        if all.len() >= MOST { all.clear() }
        let l = low(s);
        let name: Text = s.into();
        // the form in lower case is a name, too
        let low = if l == s { name.clone() } else { match all.get_key_value(&*l) { Some((n, _)) => n.clone(), None => { let n: Text = l.into(); all.insert(n.clone(), n.clone()); n } } };
        all.insert(name.clone(), low.clone());
        Sym { name, low }
    })
}
/// Gives the memory of texts that were read and let go back to the system: threads of `together` would keep what they had.
pub fn tidy() {
    // SAFETY: a call of the C library without arguments that matter
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe { libc::malloc_trim(0); }
}
/// `f` of each, in the same order, on as many processors as there are (up to four); a short list is not worth it.
pub fn together<'a, T: Sync, R: Send>(v: &'a [T], f: impl Fn(&'a T) -> R + Sync) -> Vec<R> {
    let n = if v.len() < 32 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(4)) };
    if n == 1 { return v.iter().map(f).collect() }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || { let mut out = vec![]; loop { let k = next.fetch_add(8, std::sync::atomic::Ordering::Relaxed); if k >= v.len() { return out } for (i, x) in v.iter().enumerate().skip(k).take(8) { out.push((i, f(x))) } } };
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| { let t: Vec<_> = (1..n).map(|_| s.spawn(work)).collect(); let mut all = work(); for t in t { match t.join() { Ok(x) => all.extend(x), Err(x) => std::panic::resume_unwind(x) } } all });
    all.sort_unstable_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [&str; 14] = ["", "abc", "ABC", "Товар", "ТОВАР", "ЁЖ", "Їжак", "Ş Ç Ğ İ", "ΣΑΣ", "ẞ", "Товар ΣΑΣ", "я", "Ѐ-Џ", "Жук1_"];
    #[test]
    fn the_same_as_the_library() {
        for a in ALL {
            assert_eq!(low(a), a.to_lowercase());
            for b in ALL { assert_eq!(is(a, &b.to_lowercase()), a.to_lowercase() == b.to_lowercase()); assert_eq!(order(a, b), a.to_lowercase().cmp(&b.to_lowercase()), "{a} {b}"); }
            assert_eq!((&*sym(a).name, &*sym(a).low), (a, &*a.to_lowercase()));
        }
        for c in (0..0x3000u32).filter_map(char::from_u32) {
            assert_eq!(letter(c), c.is_alphabetic() || c == '_', "{c:?}");
            assert_eq!(letter_or_digit(c), c.is_alphanumeric() || c == '_', "{c:?}");
            assert_eq!(low(&c.to_string()), c.to_string().to_lowercase());
        }
    }
}
