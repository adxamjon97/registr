//! A text read piece by piece, from a string or a file in any of our encodings, and one written so: XML and JSON of any size take little memory.
use crate::files::{encode, head, Code};
use std::io::{Read, Write};

type R<T> = Result<T, String>;
const PIECE: usize = 256 << 10;

/// What is read already and not taken yet lies in `text[at..]`.
#[derive(Default)]
pub struct Src { text: String, at: usize, from: Option<(std::fs::File, String)>, code: Code, /** Bytes of a character that is not whole yet. */ tail: Vec<u8>, /** Lines before `text`. */ lines: usize }
/// How many bytes at the end begin a character that goes on in the next piece.
fn cut(b: &[u8], code: Code) -> usize {
    match code {
        Code::Utf8 | Code::Utf8Bare => (1..=b.len().min(3)).find(|k| b[b.len() - k] & 0xC0 != 0x80).filter(|k| { let c = b[b.len() - k]; *k < if c >= 0xF0 { 4 } else if c >= 0xE0 { 3 } else if c >= 0xC0 { 2 } else { 1 } }).unwrap_or(0),
        Code::Utf16 => { let odd = b.len() % 2; let n = b.len() - odd; if n >= 2 && b[n - 1] & 0xFC == 0xD8 { odd + 2 } else { odd } }
        _ => 0,
    }
}
impl Src {
    pub fn text(t: &str) -> Src { Src { text: t.trim_start_matches('\u{feff}').into(), ..Default::default() } }
    /// `code`: by the first bytes of the file, when the marks of UTF do not say it.
    pub fn file(path: &str, code: impl Fn(&[u8]) -> R<Code>) -> R<Src> {
        let bad = |e| format!("Не удалось прочитать файл «{path}»: {e}");
        crate::allow::read(path)?;
        let mut f = std::fs::File::open(path).map_err(bad)?;
        let mut b = vec![];
        Read::by_ref(&mut f).take(4096).read_to_end(&mut b).map_err(bad)?;
        let (code, skip) = if b.starts_with(b"\xEF\xBB\xBF") { (Code::Utf8, 3) } else if b.starts_with(b"\xFF\xFE") { (Code::Utf16, 2) } else if b.starts_with(b"\xFE\xFF") { return Err(format!("Файл «{path}»: кодировка UTF-16 с обратным порядком байтов не поддерживается")) } else { (code(&b)?, 0) };
        b.drain(..skip);
        Ok(Src { from: Some((f, path.into())), code, tail: b, ..Default::default() })
    }
    /// Reads one more piece. `false`: there is nothing more.
    fn fill(&mut self) -> R<bool> {
        let Some((f, name)) = &mut self.from else { return Ok(false) };
        let mut b = std::mem::take(&mut self.tail);
        let had = b.len();
        f.take(PIECE as u64).read_to_end(&mut b).map_err(|e| format!("Не удалось прочитать файл «{name}»: {e}"))?;
        // the first bytes of a file were read before its first piece
        let end = b.len() == had;
        if end { self.from = None } else { self.tail = b.split_off(b.len() - cut(&b, self.code)) }
        self.lines += self.text[..self.at].matches('\n').count();
        self.text.drain(..self.at);
        self.at = 0;
        // one letter of a mark inside is a letter
        match std::str::from_utf8(&b) { Ok(t) if matches!(self.code, Code::Utf8 | Code::Utf8Bare) => self.text.push_str(t), _ => self.text.push_str(&crate::files::decode(&b, self.code)) }
        Ok(true)
    }
    pub fn rest(&self) -> &str { &self.text[self.at..] }
    /// The next byte; a letter that is not of ASCII gives its first one.
    #[inline]
    pub fn peek(&mut self) -> R<Option<u8>> { loop { if let Some(b) = self.text.as_bytes().get(self.at) { return Ok(Some(*b)) } if !self.fill()? { return Ok(None) } } }
    /// Whether the text goes on with these signs.
    pub fn starts(&mut self, s: &str) -> R<bool> { Ok(self.have(s.len())? && self.rest().starts_with(s)) }
    /// Whether so many bytes are there.
    pub fn have(&mut self, n: usize) -> R<bool> { while self.rest().len() < n { if !self.fill()? { return Ok(false) } } Ok(true) }
    /// How many bytes there are before the first one of `stop`; all the rest when there is none, and then `false`.
    pub fn until(&mut self, stop: impl Fn(u8) -> bool) -> R<(usize, bool)> {
        let mut seen = 0;
        loop {
            if let Some(n) = self.text.as_bytes()[self.at + seen..].iter().position(|b| stop(*b)) { return Ok((seen + n, true)) }
            seen = self.rest().len();
            if !self.fill()? { return Ok((seen, false)) }
        }
    }
    /// Where a mark begins.
    pub fn find(&mut self, mark: &str) -> R<Option<usize>> {
        let mut seen = 0;
        loop {
            let r = self.rest();
            if let Some(n) = r[seen..].find(mark) { return Ok(Some(seen + n)) }
            // the mark may lie on the border
            seen = r.len().saturating_sub(mark.len());
            while !r.is_char_boundary(seen) { seen -= 1 }
            if !self.fill()? { return Ok(None) }
        }
    }
    pub fn take(&mut self, n: usize) -> &str { let a = self.at; self.at += n; &self.text[a..self.at] }
    pub fn skip(&mut self, n: usize) { self.at += n }
    pub fn space(&mut self) -> R<()> { let (n, _) = self.until(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))?; self.skip(n); Ok(()) }
    /// The number of the line, for errors.
    pub fn line(&self) -> usize { self.lines + self.text[..self.at].matches('\n').count() + 1 }
}

struct Into(std::rc::Rc<crate::raw::Stream>);
impl Write for Into {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.write(b).map(|_| b.len()).map_err(std::io::Error::other) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
/// A text that is written: whole in memory, or into a file piece by piece.
#[derive(Default)]
pub struct Out { pub text: String, to: Option<(Box<dyn Write>, String)>, code: Code }
impl Out {
    /// `mark`: the bytes that tell the encoding go first.
    pub fn file(path: &str, code: Code, mark: bool) -> R<Out> {
        let bad = |e| format!("Не удалось записать файл «{path}»: {}", crate::files::why(std::path::Path::new(path), e));
        crate::allow::write(path)?;
        let mut f = std::fs::File::create(path).map_err(bad)?;
        if mark || code == Code::Utf16 { f.write_all(head(if code == Code::Utf8Bare { Code::Utf8 } else { code })).map_err(bad)? }
        Ok(Out { text: String::new(), to: Some((Box::new(f), path.into())), code })
    }
    /// Into a stream of a module, which stays open.
    pub fn stream(s: std::rc::Rc<crate::raw::Stream>, code: Code, mark: bool) -> R<Out> {
        if mark || code == Code::Utf16 { s.write(head(if code == Code::Utf8Bare { Code::Utf8 } else { code }))? }
        Ok(Out { text: String::new(), to: Some((Box::new(Into(s)), "поток".into())), code })
    }
    pub fn flush(&mut self, all: bool) -> R<()> {
        let Some((f, name)) = &mut self.to else { return Ok(()) };
        if !all && self.text.len() < PIECE { return Ok(()) }
        f.write_all(&encode(&self.text, self.code)).map_err(|e| format!("Не удалось записать файл «{name}»: {e}"))?;
        self.text.clear();
        Ok(())
    }
    /// `None`: it is in the file.
    pub fn close(mut self) -> R<Option<String>> { self.flush(true)?; Ok(if self.to.is_some() { None } else { Some(self.text) }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_on_a_border_stay_whole() {
        let p = std::env::temp_dir().join(format!("registr-stream-{}", std::process::id()));
        let name = p.to_string_lossy();
        for code in [Code::Utf8, Code::Utf16, Code::Ansi] {
            for shift in 0..4 {
                let t = format!("{}{}<конец>", "x".repeat(shift), if code == Code::Ansi { "Ж€" } else { "Ж€𝄞" }.repeat(70_000));
                std::fs::write(&p, encode(&t, code)).unwrap();
                let mut s = Src::file(&name, |_| Ok(code)).unwrap();
                let n = s.find("<конец>").unwrap().unwrap();
                assert!(s.take(n) == &t[..n] && s.starts("<конец>").unwrap() && !s.starts("<конец>.").unwrap(), "{code:?} {shift}");
            }
        }
        std::fs::write(&p, "а\n\nб\n").unwrap();
        let mut s = Src::file(&name, |_| Ok(Code::Utf8)).unwrap();
        let n = s.find("б").unwrap().unwrap();
        s.skip(n);
        assert_eq!((s.line(), s.peek().unwrap()), (3, Some(0xD0)));
        std::fs::remove_file(&p).unwrap();
    }
}
