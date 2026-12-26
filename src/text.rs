//! Texts of the language: counted as `Rc<str>`, one pointer long, and one that nobody else holds grows in its place. So `Т = Т + "а"` in a loop copies the text a few times and not in every turn.
use std::alloc::{alloc, dealloc, handle_alloc_error, realloc, Layout};
use std::borrow::Borrow;
use std::cell::Cell;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::ptr::NonNull;

/// `room`: how many blocks of 16 bytes stand after the head.
#[repr(C)]
struct Head { count: Cell<u32>, room: u32, len: usize }
const HEAD: usize = std::mem::size_of::<Head>();
const BLOCK: usize = 16;

/// It cannot go to another thread: `NonNull` says so.
pub struct Text(NonNull<Head>);

fn layout(room: u32) -> Layout { match Layout::from_size_align(HEAD + room as usize * BLOCK, std::mem::align_of::<Head>()) { Ok(l) => l, Err(_) => panic!("a text is too long") } }
fn blocks(len: usize) -> u32 { match u32::try_from(len.div_ceil(BLOCK)) { Ok(n) => n, Err(_) => panic!("a text is too long") } }

impl Text {
    /// An empty one with room for `len` bytes.
    fn with_room(len: usize) -> Text {
        let room = blocks(len);
        let l = layout(room);
        // SAFETY: the size is not zero, the head fits in it and is written before anybody sees it
        unsafe {
            let p = alloc(l) as *mut Head;
            let Some(p) = NonNull::new(p) else { handle_alloc_error(l) };
            p.as_ptr().write(Head { count: Cell::new(1), room, len: 0 });
            Text(p)
        }
    }
    #[inline]
    fn head(&self) -> &Head { /* SAFETY: it lives while a `Text` points to it */ unsafe { self.0.as_ref() } }
    #[inline]
    fn bytes(&self) -> *mut u8 { /* SAFETY: the letters stand right after the head, in the same piece of memory */ unsafe { (self.0.as_ptr() as *mut u8).add(HEAD) } }
    /// SAFETY: the text is held by `self` alone and has room for `s`.
    #[inline]
    unsafe fn write(&mut self, s: &str) {
        let n = self.head().len;
        std::ptr::copy_nonoverlapping(s.as_ptr(), self.bytes().add(n), s.len());
        (*self.0.as_ptr()).len = n + s.len();
    }
    /// Two texts as one, copied once.
    pub fn joined(a: &str, b: &str) -> Text {
        let mut t = Text::with_room(a.len() + b.len());
        // SAFETY: it is new and has room for both
        unsafe { t.write(a); t.write(b) }
        t
    }
    /// Whether nobody else holds it.
    #[inline]
    pub fn alone(&self) -> bool { self.head().count.get() == 1 }
    pub fn same(&self, o: &Text) -> bool { self.0 == o.0 }
    /// Adds `s` at the end: in place when nobody else holds the text.
    pub fn push(&mut self, s: &str) {
        if !self.alone() { *self = Text::joined(self, s); return }
        let need = self.len() + s.len();
        let had = self.head().room;
        if need > had as usize * BLOCK {
            // a short one may never grow again, a long one probably will
            let room = blocks(if need > 256 { need + need / 2 } else { need });
            let l = layout(room);
            // SAFETY: the piece was given for `layout(had)`, the new size is longer; the old pointer is forgotten at once
            unsafe {
                let p = realloc(self.0.as_ptr() as *mut u8, layout(had), l.size()) as *mut Head;
                let Some(p) = NonNull::new(p) else { handle_alloc_error(l) };
                (*p.as_ptr()).room = room;
                self.0 = p;
            }
        }
        // SAFETY: alone, and there is room now
        unsafe { self.write(s) }
    }
    /// Takes away what was added after the first `len` bytes; nothing happens to a text that others hold.
    pub fn cut(&mut self, len: usize) {
        if self.alone() && self.is_char_boundary(len) {
            // SAFETY: alone, and the beginning up to a border of a letter is a text; `is_char_boundary` is false beyond the end
            unsafe { (*self.0.as_ptr()).len = len }
        }
    }
}
impl Deref for Text {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        // SAFETY: the first `len` bytes were written by `write` out of whole `str`; nobody changes them while others can see them
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.bytes(), self.head().len)) }
    }
}
impl Clone for Text {
    #[inline]
    fn clone(&self) -> Text {
        let c = &self.head().count;
        // `Rc` does the same
        if c.get() == u32::MAX { std::process::abort() }
        c.set(c.get() + 1);
        Text(self.0)
    }
}
impl Drop for Text {
    #[inline]
    fn drop(&mut self) {
        let h = self.head();
        let n = h.count.get() - 1;
        if n != 0 { h.count.set(n); return }
        let l = layout(h.room);
        // SAFETY: it was the last one, and the piece was given for this layout
        unsafe { dealloc(self.0.as_ptr() as *mut u8, l) }
    }
}
impl From<&str> for Text { fn from(s: &str) -> Text { Text::joined(s, "") } }
impl From<&String> for Text { fn from(s: &String) -> Text { Text::joined(s, "") } }
impl From<String> for Text { fn from(s: String) -> Text { Text::joined(&s, "") } }
impl From<Box<str>> for Text { fn from(s: Box<str>) -> Text { Text::joined(&s, "") } }
impl From<std::rc::Rc<str>> for Text { fn from(s: std::rc::Rc<str>) -> Text { Text::joined(&s, "") } }
impl From<std::borrow::Cow<'_, str>> for Text { fn from(s: std::borrow::Cow<'_, str>) -> Text { Text::joined(&s, "") } }
impl Default for Text { fn default() -> Text { "".into() } }
impl AsRef<str> for Text { fn as_ref(&self) -> &str { self } }
impl Borrow<str> for Text { fn borrow(&self) -> &str { self } }
impl std::fmt::Debug for Text { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { std::fmt::Debug::fmt(&**self, f) } }
impl std::fmt::Display for Text { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { std::fmt::Display::fmt(&**self, f) } }
impl PartialEq for Text { #[inline] fn eq(&self, o: &Text) -> bool { self.same(o) || **self == **o } }
impl Eq for Text {}
impl PartialOrd for Text { fn partial_cmp(&self, o: &Text) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Text { fn cmp(&self, o: &Text) -> Ordering { (**self).cmp(&**o) } }
impl Hash for Text { #[inline] fn hash<H: Hasher>(&self, h: &mut H) { (**self).hash(h) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts_grow_alone() {
        let mut t = Text::from("");
        assert!(t.is_empty() && t == Text::default());
        let mut s = String::new();
        for k in 0..5000 { let p = ["а", "", "bc", "Ω", "длинный кусок текста, 😀"][k % 5]; let held = (k % 7 == 0).then(|| t.clone()); t.push(p); if let Some(h) = held { assert_eq!(&*h, &*s); assert!(h.alone() && t.alone() && !h.same(&t)) } s.push_str(p); assert_eq!(&*t, &*s) }
        let u = t.clone();
        assert!(u.same(&t) && !t.alone() && u == t);
        t.cut(4);
        assert_eq!(t, u);
        drop(u);
        t.cut(1); // inside of a letter
        assert_eq!(&*t, &*s);
        t.cut(s.len() + 1);
        t.cut(2);
        assert_eq!(&*t, "а");
        t.push("б");
        assert_eq!((format!("{t} {t:?}"), Text::joined("а", "б") == t, "а" < &*t), ("аб \"аб\"".into(), true, true));
        assert_eq!(std::mem::size_of::<Option<Text>>(), std::mem::size_of::<usize>());
        let mut m = std::collections::HashMap::new();
        m.insert(t.clone(), 1);
        assert_eq!(m.get("аб"), Some(&1));
    }
}
