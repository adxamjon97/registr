//! zlib (RFC 1950 and 1951) without a library: `deflate` packs with the codes everybody knows beforehand, `inflate` reads any stream. PDF and PNG use them.

/// Lengths and distances of repeated bytes: the first of each code and how many more bits it has.
const LENGTHS: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
fn distance(code: usize) -> (u16, u8) { if code < 4 { (code as u16 + 1, 0) } else { let bits = code / 2 - 1; ((((2 + code % 2) << bits) + 1) as u16, bits as u8) } }
struct Bits { out: Vec<u8>, now: u32, n: u8 }
impl Bits {
    fn put(&mut self, x: u32, n: u8) { self.now |= x << self.n; self.n += n; while self.n >= 8 { self.out.push(self.now as u8); self.now >>= 8; self.n -= 8 } }
    /// Codes stand with their high bit first.
    fn code(&mut self, x: u32, n: u8) { self.put(x.reverse_bits() >> (32 - n), n) }
    /// A symbol by the fixed codes.
    fn sign(&mut self, s: u32) { match s { 0..=143 => self.code(0x30 + s, 8), 144..=255 => self.code(0x190 + s - 144, 9), 256..=279 => self.code(s - 256, 7), _ => self.code(0xC0 + s - 280, 8) } }
}
pub fn deflate(d: &[u8]) -> Vec<u8> {
    let mut out = pack(d, vec![0x78, 0x9C]);
    let (x, y) = adler(d);
    out.extend((y << 16 | x).to_be_bytes());
    out
}
/// Without the header and the sum: for zip and gzip.
pub fn deflate_raw(d: &[u8]) -> Vec<u8> { pack(d, vec![]) }
/// One block, repeated bytes are searched for in the last 32 KB. It goes after what is in `out`.
fn pack(d: &[u8], out: Vec<u8>) -> Vec<u8> {
    let mut b = Bits { out, now: 0, n: 0 };
    b.put(0b011, 3);
    // the last place of each three bytes and the one before it, for the last 32 KB
    let (mut last, mut before) = (vec![usize::MAX; 1 << 15], vec![usize::MAX; 1 << 15]);
    let hash = |at: usize| (u32::from_le_bytes([d[at], d[at + 1], d[at + 2], 0]).wrapping_mul(0x9E37_79B1) >> 17) as usize;
    let mut at = 0;
    while at < d.len() {
        let (mut best, mut far) = (2, 0);
        if at + 3 <= d.len() {
            let mut p = last[hash(at)];
            for _ in 0..32 {
                if p == usize::MAX || at - p > 32_768 { break }
                let n = d[at..].iter().zip(&d[p..]).take(258).take_while(|x| x.0 == x.1).count();
                if n > best { (best, far) = (n, at - p) }
                p = before[p & 0x7FFF];
            }
        }
        let n = if far > 0 {
            let k = LENGTHS.iter().rposition(|l| l.0 as usize <= best).unwrap_or(0);
            b.sign(257 + k as u32);
            b.put(best as u32 - LENGTHS[k].0 as u32, LENGTHS[k].1);
            let k = (0..30).rev().find(|k| distance(*k).0 as usize <= far).unwrap_or(0);
            b.code(k as u32, 5);
            b.put(far as u32 - distance(k).0 as u32, distance(k).1);
            best
        } else { b.sign(d[at] as u32); 1 };
        for k in at..(at + n).min(d.len().saturating_sub(2)) { let h = hash(k); before[k & 0x7FFF] = last[h]; last[h] = k }
        at += n;
    }
    b.sign(256);
    b.put(0, 7);
    b.out
}
fn adler(d: &[u8]) -> (u32, u32) { d.iter().fold((1u32, 0u32), |(x, y), c| { let x = (x + *c as u32) % 65_521; (x, (y + x) % 65_521) }) }

/// Codes by their lengths: the canonical Huffman tree as a table of (length, symbol) in the order of codes, and a quick table for the short ones.
struct Codes { /** How many codes have each length, 0..16. */ counts: [u16; 16], /** Symbols sorted by the length and then by their value. */ symbols: Vec<u16>, /** By the next `QUICK` bits: the symbol and in the low four bits the length of its code; 0: a longer one. */ quick: Vec<u16> }
const QUICK: u8 = 9;
impl Codes {
    fn of(lengths: &[u8]) -> Codes {
        let mut counts = [0u16; 16];
        for l in lengths { counts[*l as usize] += 1 }
        counts[0] = 0;
        let mut at = [0u16; 16];
        for l in 1..16 { at[l] = at[l - 1] + counts[l - 1] }
        let mut symbols = vec![0u16; lengths.iter().filter(|l| **l > 0).count()];
        for (s, l) in lengths.iter().enumerate() { if *l > 0 { symbols[at[*l as usize] as usize] = s as u16; at[*l as usize] += 1 } }
        let mut quick = vec![0u16; 1 << QUICK];
        let (mut code, mut index) = (0u32, 0);
        for l in 1..=QUICK {
            for _ in 0..counts[l as usize] {
                // lengths that are not a tree: the slow way says what is wrong
                if code >= 1 << l { break }
                let first = (code.reverse_bits() >> (32 - l)) as usize;
                for k in (first..1 << QUICK).step_by(1 << l) { quick[k] = symbols[index] << 4 | l as u16 }
                code += 1; index += 1;
            }
            code <<= 1;
        }
        Codes { counts, symbols, quick }
    }
}
struct In<'a> { d: &'a [u8], at: usize, now: u64, n: u8 }
impl In<'_> {
    fn fill(&mut self) { while self.n <= 56 { let Some(b) = self.d.get(self.at) else { return }; self.at += 1; self.now |= (*b as u64) << self.n; self.n += 8 } }
    fn bits(&mut self, n: u8) -> Result<u32, String> {
        if self.n < n { self.fill(); if self.n < n { return Err("zlib: данные оборваны".into()) } }
        let v = self.now & ((1u64 << n) - 1);
        self.now >>= n; self.n -= n;
        Ok(v as u32)
    }
    /// One symbol by a tree: codes come with their high bit first.
    fn symbol(&mut self, c: &Codes) -> Result<u16, String> {
        if self.n < 15 { self.fill() }
        let q = c.quick[self.now as usize & ((1 << QUICK) - 1)];
        let l = (q & 15) as u8;
        if l > 0 && l <= self.n { self.now >>= l; self.n -= l; return Ok(q >> 4) }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= self.bits(1)? as i32;
            let count = c.counts[l] as i32;
            if code - count < first { return c.symbols.get((index + (code - first)) as usize).copied().ok_or_else(|| "zlib: неверный код".into()) }
            index += count; first += count; first <<= 1; code <<= 1;
        }
        Err("zlib: неверный код".into())
    }
}
/// Unpacks a zlib stream (with its two bytes of header) or raw deflate data.
pub fn inflate(d: &[u8]) -> Result<Vec<u8>, String> { unpack(d, usize::MAX) }
/// The same, but no more than `max` bytes come out.
pub fn unpack(d: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let zlib = d.len() >= 2 && d[0] & 0x0F == 8 && (d[0] as u16 * 256 + d[1] as u16) % 31 == 0;
    unpack_raw(if zlib { &d[2..] } else { d }, max).map(|r| r.0)
}
pub const LONG: &str = "zlib: распакованных данных больше, чем разрешено";
/// Deflate data without a header; and how many bytes of `d` they take.
pub fn unpack_raw(d: &[u8], max: usize) -> Result<(Vec<u8>, usize), String> {
    let mut r = In { d, at: 0, now: 0, n: 0 };
    let mut out: Vec<u8> = vec![];
    loop {
        let last = r.bits(1)? == 1;
        match r.bits(2)? {
            0 => {
                // the rest of the byte is nothing, whole bytes go back
                r.at -= (r.n / 8) as usize;
                r.now = 0; r.n = 0;
                let n = u16::from_le_bytes([*d.get(r.at).ok_or("zlib: данные оборваны")?, *d.get(r.at + 1).ok_or("zlib: данные оборваны")?]) as usize;
                r.at += 4;
                out.extend(d.get(r.at..r.at + n).ok_or("zlib: данные оборваны")?);
                r.at += n;
                if out.len() > max { return Err(LONG.into()) }
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9); l[256..280].fill(7);
                    (Codes::of(&l), Codes::of(&[5u8; 30]))
                } else {
                    let (nl, nd, nc) = (r.bits(5)? as usize + 257, r.bits(5)? as usize + 1, r.bits(4)? as usize + 4);
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for k in &ORDER[..nc] { cl[*k] = r.bits(3)? as u8 }
                    let cc = Codes::of(&cl);
                    let mut lens = Vec::with_capacity(nl + nd);
                    while lens.len() < nl + nd {
                        match r.symbol(&cc)? {
                            s @ 0..=15 => lens.push(s as u8),
                            16 => { let p = *lens.last().ok_or("zlib: нет длины для повтора")?; for _ in 0..3 + r.bits(2)? { lens.push(p) } }
                            17 => for _ in 0..3 + r.bits(3)? { lens.push(0) },
                            _ => for _ in 0..11 + r.bits(7)? { lens.push(0) },
                        }
                    }
                    lens.truncate(nl + nd);
                    (Codes::of(&lens[..nl]), Codes::of(&lens[nl..]))
                };
                loop {
                    if out.len() > max { return Err(LONG.into()) }
                    let s = r.symbol(&lit)?;
                    match s {
                        0..=255 => out.push(s as u8),
                        256 => break,
                        _ => {
                            let (first, more) = LENGTHS.get(s as usize - 257).ok_or("zlib: неверная длина")?;
                            let n = *first as usize + r.bits(*more)? as usize;
                            let k = r.symbol(&dist)? as usize;
                            if k >= 30 { return Err("zlib: неверное расстояние".into()) }
                            let (first, more) = distance(k);
                            let far = first as usize + r.bits(more)? as usize;
                            if far > out.len() || far == 0 { return Err("zlib: расстояние больше данных".into()) }
                            let from = out.len() - far;
                            for i in 0..n { out.push(out[from + i]) }
                        }
                    }
                }
            }
            _ => return Err("zlib: неверный блок".into()),
        }
        if last { break }
    }
    if out.len() > max { return Err(LONG.into()) }
    Ok((out, r.at - (r.n / 8) as usize))
}
/// The answer of a server with `Content-Encoding: gzip` (RFC 1952). Several parts may stand one after another.
pub fn gunzip(d: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let short = || "gzip: данные оборваны".to_string();
    let (mut out, mut at) = (vec![], 0);
    while at < d.len() {
        let h = d.get(at..at + 10).ok_or_else(short)?;
        if h[..3] != [0x1F, 0x8B, 8] { if at > 0 { break } return Err("gzip: это не gzip".into()) }
        at += 10;
        if h[3] & 4 != 0 { at += 2 + u16::from_le_bytes(d.get(at..at + 2).ok_or_else(short)?.try_into().map_err(|_| short())?) as usize }
        // the name of the file and a comment end with a zero
        for bit in [8, 16] { if h[3] & bit != 0 { at += d.get(at..).and_then(|d| d.iter().position(|b| *b == 0)).ok_or_else(short)? + 1 } }
        if h[3] & 2 != 0 { at += 2 }
        let (part, n) = unpack_raw(d.get(at..).ok_or_else(short)?, max - out.len())?;
        at += n;
        let sum = d.get(at..at + 8).ok_or_else(short)?;
        if sum[..4] != crate::hash::crc32(&part, 0).to_le_bytes() { return Err("gzip: контрольная сумма не сходится".into()) }
        at += 8;
        out.extend(part);
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_packed_is_unpacked() {
        let mut x = 7u32;
        let noise: Vec<u8> = (0..70_000).map(|k| { x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345); if k % 1000 < 300 { b'a' } else { (x >> 16) as u8 } }).collect();
        for d in [vec![], b"a".to_vec(), b"abcabcabcabc".to_vec(), vec![0; 100_000], noise] { assert_eq!(inflate(&deflate(&d)).unwrap(), d) }
        assert!(deflate(&vec![0; 100_000]).len() < 1000);
    }
    #[test]
    fn no_more_comes_out_than_is_allowed() {
        let d = deflate_raw(&vec![0; 1_000_000]);
        assert_eq!(unpack_raw(&d, 1_000_000).unwrap(), (vec![0; 1_000_000], d.len()));
        assert_eq!(unpack_raw(&d, 999_999).unwrap_err(), LONG);
        // a name, two parts, and a sum that is wrong
        let part = |t: &[u8]| [&[0x1F, 0x8B, 8, 8, 0, 0, 0, 0, 0, 3][..], b"a.txt\0", &deflate_raw(t), &crate::hash::crc32(t, 0).to_le_bytes(), &(t.len() as u32).to_le_bytes()].concat();
        let two = [part(b"one "), part(b"two")].concat();
        assert_eq!(gunzip(&two, 100).unwrap(), b"one two");
        assert!(gunzip(&two, 5).is_err() && gunzip(&two[..two.len() - 9], 100).is_err() && gunzip(b"plain text", 100).is_err());
        let mut bad = part(b"one");
        let n = bad.len() - 8;
        bad[n] ^= 1;
        assert!(gunzip(&bad, 100).is_err());
    }
    #[test]
    fn streams_of_other_packers_are_read() {
        // a block with its own codes: every literal is 9 bits long, the one distance code is 1 bit. The lengths are told with repeats
        let mut b = Bits { out: vec![0x78, 0x9C], now: 0, n: 0 };
        b.put(1, 1); b.put(2, 2);
        b.put(29, 5); b.put(0, 5); b.put(14, 4);
        // code lengths of the symbols 16, 0, 9 and 1 are 2; their codes are 11, 00, 10, 01
        for k in 0..18 { b.put(if [0, 3, 6, 17].contains(&k) { 2 } else { 0 }, 3) }
        b.code(0b10, 2);
        for _ in 0..47 { b.code(0b11, 2); b.put(3, 2) }
        b.code(0b11, 2); b.put(0, 2);
        b.code(0b01, 2);
        for c in b"ab" { b.code(*c as u32, 9) }
        // three more of the byte before: the length 3 is the symbol 257, the distance 1 is the code 0
        b.code(257, 9); b.code(0, 1);
        b.code(256, 9);
        b.put(0, 7);
        let (x, y) = adler(b"abbbb");
        b.out.extend((y << 16 | x).to_be_bytes());
        assert_eq!(inflate(&b.out).unwrap(), b"abbbb");
        // a stored block
        let stored = [0x78, 0x01, 0x01, 0x05, 0x00, 0xFA, 0xFF, b'a', b'b', b'c', b'd', b'e', 0x05, 0xC8, 0x01, 0xF0];
        assert_eq!(inflate(&stored).unwrap(), b"abcde");
        assert!(inflate(&[0x78, 0x9C, 0x07]).is_err());
    }
}
