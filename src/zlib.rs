//! zlib (RFC 1950 and 1951) without a library: `deflate` packs, each block in the shortest of three ways (as it is, by the codes everybody knows, by its own), `inflate` reads any stream.
//! Files .csv.gz, Parquet, ZIP, PDF, PNG and the storage of the base use them.

/// Lengths and distances of repeated bytes: the first of each code and how many more bits it has.
const LENGTHS: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
fn distance(code: usize) -> (u16, u8) { if code < 4 { (code as u16 + 1, 0) } else { let bits = code / 2 - 1; ((((2 + code % 2) << bits) + 1) as u16, bits as u8) } }
const fn length_codes() -> [u8; 259] { let (mut t, mut n, mut k) = ([0; 259], 3, 0); while n < 259 { if k < 28 && LENGTHS[k + 1].0 as usize <= n { k += 1 } t[n] = k as u8; n += 1 } t }
/// The place in `LENGTHS` of each length.
static LENGTH_CODE: [u8; 259] = length_codes();
fn distance_code(far: usize) -> usize { let x = far as u32 - 1; if x < 2 { x as usize } else { let top = x.ilog2(); (2 * top + (x >> (top - 1) & 1)) as usize } }
struct Bits { out: Vec<u8>, now: u64, n: u8 }
impl Bits {
    /// No more than 32 bits at once.
    fn put(&mut self, x: u32, n: u8) { self.now |= (x as u64) << self.n; self.n += n; if self.n >= 32 { self.out.extend((self.now as u32).to_le_bytes()); self.now >>= 32; self.n -= 32 } }
    /// The rest of the byte is nothing.
    fn whole(&mut self) { let n = self.n.div_ceil(8) as usize; self.out.extend(&self.now.to_le_bytes()[..n]); self.now = 0; self.n = 0 }
}
pub fn deflate(d: &[u8]) -> Vec<u8> {
    let mut out = pack(d, vec![0x78, 0x9C]);
    let (x, y) = adler(d);
    out.extend((y << 16 | x).to_be_bytes());
    out
}
/// Without the header and the sum: for zip and gzip.
pub fn deflate_raw(d: &[u8]) -> Vec<u8> { pack(d, vec![]) }
/// The same for data that comes in parts: more may follow, and `END` ends it all.
pub fn deflate_part(d: &[u8]) -> Vec<u8> { block(d, vec![], false) }
/// The last block, with nothing in it.
pub const END: [u8; 2] = [3, 0];
/// One block, repeated bytes are searched for in the last 32 KB. It goes after what is in `out`.
fn pack(d: &[u8], out: Vec<u8>) -> Vec<u8> { block(d, out, true) }
fn block(d: &[u8], out: Vec<u8>, end: bool) -> Vec<u8> {
    let mut b = Bits { out, now: 0, n: 0 };
    // places are kept in 32 bits
    let n = d.len().div_ceil(1 << 30);
    for (k, d) in d.chunks(1 << 30).enumerate() { squeeze(d, &mut b, end && k + 1 == n) }
    if n == 0 && end { b.put(3, 10) }
    // a stored block without bytes brings the next one to a whole byte
    if !end { b.put(0, 3) }
    b.whole();
    if !end { b.out.extend([0, 0, 0xFF, 0xFF]) }
    b.out
}
/// How many places with the same beginning are looked at; after a repeat of `LAZY` bytes nobody looks for a better one at the next byte, and `ENOUGH` ends the search.
const TRIES: usize = 48;
const LAZY: usize = 16;
const ENOUGH: usize = 128;
/// Bytes and repeats of one block: then its codes are made anew.
const BLOCK: usize = 1 << 15;
/// The last place of each three bytes and the one before it, for the last 32 KB; places are counted from one, 0 is none.
struct Seen<'a> { d: &'a [u8], last: Vec<u32>, before: Vec<u32>, shift: u32, mask: usize }
impl<'a> Seen<'a> {
    fn new(d: &'a [u8]) -> Seen<'a> {
        // little data, little tables
        let bits = d.len().max(256).next_power_of_two().ilog2().min(15);
        Seen { d, last: vec![0; 1 << bits], before: vec![0; 1 << bits], shift: 32 - bits, mask: (1 << bits) - 1 }
    }
    fn hash(&self, at: usize) -> usize { ((self.d[at] as u32 | (self.d[at + 1] as u32) << 8 | (self.d[at + 2] as u32) << 16).wrapping_mul(0x9E37_79B1) >> self.shift) as usize }
    fn add(&mut self, at: usize) { if at + 3 <= self.d.len() { let h = self.hash(at); self.before[at & self.mask] = self.last[h]; self.last[h] = at as u32 + 1 } }
    /// The longest repeat longer than `best`: its length and how far back it is; (0, 0): there is none.
    fn find(&self, at: usize, mut best: usize, tries: usize) -> (usize, usize) {
        let here = &self.d[at..self.d.len().min(at + 258)];
        if here.len() <= best || here.len() < 3 { return (0, 0) }
        let (mut p, mut far) = (self.last[self.hash(at)] as usize, 0);
        for _ in 0..tries {
            if p == 0 || at + 1 - p > 32_768 { break }
            let there = &self.d[p - 1..];
            if there[best] == here[best] && there[best - 1] == here[best - 1] {
                let n = alike(here, there);
                if n > best { (best, far) = (n, at + 1 - p); if n >= ENOUGH || n == here.len() { break } }
            }
            let next = self.before[(p - 1) & self.mask] as usize;
            // an older place stands where a newer one was
            if next >= p { break }
            p = next;
        }
        // three bytes from afar cost more than they save
        if far == 0 || best == 3 && far > 4096 { (0, 0) } else { (best, far) }
    }
}
/// How many first bytes are the same; `b` is not shorter.
fn alike(a: &[u8], b: &[u8]) -> usize {
    let mut n = 0;
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        let x = u64::from_le_bytes(x.try_into().unwrap_or_default()) ^ u64::from_le_bytes(y.try_into().unwrap_or_default());
        if x != 0 { return n + x.trailing_zeros() as usize / 8 }
        n += 8;
    }
    while n < a.len() && a[n] == b[n] { n += 1 }
    n
}
fn squeeze(d: &[u8], b: &mut Bits, end: bool) {
    let mut seen = Seen::new(d);
    // a byte, or a length and in the high half how far back
    let mut all: Vec<u32> = Vec::with_capacity(BLOCK.min(d.len()));
    let (mut at, mut from) = (0, 0);
    let mut found = None;
    while at < d.len() {
        if all.len() >= BLOCK { write(&d[from..at], &all, b, false); all.clear(); from = at }
        let (n, far) = found.take().unwrap_or_else(|| seen.find(at, 2, TRIES));
        seen.add(at);
        if n == 0 { all.push(d[at] as u32); at += 1; continue }
        if n < LAZY {
            // a longer one may begin at the next byte
            let next = seen.find(at + 1, n, if n >= 8 { TRIES / 4 } else { TRIES });
            if next.0 > 0 { all.push(d[at] as u32); at += 1; found = Some(next); continue }
        }
        all.push((far as u32) << 16 | n as u32 | FAR);
        for k in at + 1..at + n { seen.add(k) }
        at += n;
    }
    write(&d[from..], &all, b, end)
}
/// The mark of a repeat: lengths take nine bits, and a distance of 32768 all the high ones.
const FAR: u32 = 1 << 15;
/// Codes for sending: the bits as they go and how many.
struct Book(Vec<(u16, u8)>);
impl Book {
    fn of(lengths: &[u8]) -> Book {
        let (mut counts, mut next) = ([0u32; 16], [0u32; 16]);
        for l in lengths { if *l > 0 { counts[*l as usize] += 1 } }
        for l in 1..16 { next[l] = (next[l - 1] + counts[l - 1]) << 1 }
        Book(lengths.iter().map(|l| { if *l == 0 { return (0, 0) } let c = &mut next[*l as usize]; *c += 1; (((*c - 1) as u16).reverse_bits() >> (16 - l), *l) }).collect())
    }
    fn put(&self, b: &mut Bits, s: usize) { let (c, n) = self.0[s]; b.put(c as u32, n) }
}
/// Lengths of the codes by how often each symbol is met, none longer than `most`. There are always two codes at least: some readers want a whole tree.
fn lengths(often: &[u32], most: usize) -> Vec<u8> {
    let mut s: Vec<(u32, usize)> = often.iter().enumerate().filter(|x| *x.1 > 0).map(|(k, n)| (*n, k)).collect();
    for k in 0..2 { if s.len() < 2 && often[k] == 0 { s.push((1, k)) } }
    s.sort_unstable();
    // Huffman with two queues: the leaves in their order and the pairs, that come in order by themselves
    let n = s.len();
    let (mut w, mut up): (Vec<u64>, Vec<usize>) = (s.iter().map(|x| x.0 as u64).collect(), vec![0; 2 * n - 1]);
    let (mut leaf, mut pair) = (0, n);
    for new in n..2 * n - 1 {
        let mut sum = 0;
        for _ in 0..2 { let k = if leaf < n && (pair >= new || w[leaf] <= w[pair]) { leaf += 1; leaf - 1 } else { pair += 1; pair - 1 }; sum += w[k]; up[k] = new }
        w.push(sum);
    }
    let (mut deep, mut counts) = (vec![0usize; 2 * n - 1], vec![0u32; most + 1]);
    for k in (0..2 * n - 2).rev() { deep[k] = deep[up[k]] + 1; if k < n { counts[deep[k].min(most)] += 1 } }
    // those that were cut take more room than there is: a shorter code gives its place to two longer ones
    let mut room: u64 = counts.iter().enumerate().skip(1).map(|(l, c)| (*c as u64) << (most - l)).sum();
    while room > 1 << most {
        counts[most] -= 1;
        if let Some(l) = (1..most).rev().find(|l| counts[*l] > 0) { counts[l] -= 1; counts[l + 1] += 2 }
        room -= 1;
    }
    let mut out = vec![0; often.len()];
    let mut rare = s.iter();
    for l in (1..=most).rev() { for x in rare.by_ref().take(counts[l] as usize) { out[x.1] = l as u8 } }
    out
}
/// In what order the lengths of the codes for lengths go.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
/// The codes that everybody knows.
fn known() -> (Vec<u8>, Vec<u8>) { let mut l = vec![8u8; 288]; l[144..256].fill(9); l[256..280].fill(7); (l, vec![5; 30]) }
/// One block in the shortest of three ways: as it is, by the known codes, by its own.
fn write(d: &[u8], all: &[u32], b: &mut Bits, end: bool) {
    let (mut lit, mut dist) = ([0u32; 286], [0u32; 30]);
    lit[256] = 1;
    for t in all { if t & FAR == 0 { lit[*t as usize] += 1 } else { lit[257 + LENGTH_CODE[(t & 511) as usize] as usize] += 1; dist[distance_code(far(*t))] += 1 } }
    let (l, r) = (lengths(&lit, 15), lengths(&dist, 15));
    let used = |v: &[u8], least: usize| v.iter().rposition(|x| *x > 0).map_or(least, |k| (k + 1).max(least));
    let (nl, nr) = (used(&l, 257), used(&r, 1));
    // the lengths themselves: repeats are told shorter
    let told: Vec<u8> = l[..nl].iter().chain(&r[..nr]).copied().collect();
    let (mut runs, mut k): (Vec<(u8, u8)>, usize) = (vec![], 0);
    while k < told.len() {
        let x = told[k];
        let mut n = told[k..].iter().take_while(|y| **y == x).count();
        k += n;
        if x != 0 { runs.push((x, 0)); n -= 1 }
        while n >= 3 { let m = n.min(if x != 0 { 6 } else { 138 }); runs.push(if x != 0 { (16, m as u8 - 3) } else if m < 11 { (17, m as u8 - 3) } else { (18, m as u8 - 11) }); n -= m }
        for _ in 0..n { runs.push((x, 0)) }
    }
    let mut often = [0u32; 19];
    for r in &runs { often[r.0 as usize] += 1 }
    let c = lengths(&often, 7);
    let nc = ORDER.iter().rposition(|k| c[*k] > 0).map_or(4, |k| (k + 1).max(4));
    let more = |s: u8| match s { 16 => 2u8, 17 => 3, 18 => 7, _ => 0 };
    let cost = |l: &[u8], r: &[u8]| -> u64 {
        lit.iter().zip(l).map(|(n, l)| *n as u64 * *l as u64).sum::<u64>() + dist.iter().zip(r).map(|(n, l)| *n as u64 * *l as u64).sum::<u64>()
    };
    let extra: u64 = lit[257..].iter().zip(&LENGTHS).map(|(n, l)| *n as u64 * l.1 as u64).sum::<u64>() + dist.iter().enumerate().map(|(k, n)| *n as u64 * distance(k).1 as u64).sum::<u64>();
    let own = 14 + 3 * nc as u64 + runs.iter().map(|r| (c[r.0 as usize] + more(r.0)) as u64).sum::<u64>() + cost(&l, &r) + extra;
    let (kl, kr) = known();
    let fixed = cost(&kl, &kr) + extra;
    if !d.is_empty() && (d.len() as u64 * 8 + d.len().div_ceil(65_535) as u64 * 40) < own.min(fixed) {
        let n = d.len().div_ceil(65_535);
        for (k, d) in d.chunks(65_535).enumerate() {
            b.put((end && k + 1 == n) as u32, 3);
            b.whole();
            b.out.extend((d.len() as u16).to_le_bytes());
            b.out.extend((!(d.len() as u16)).to_le_bytes());
            b.out.extend(d);
        }
        return
    }
    let (l, r) = if own < fixed {
        b.put(0b100 | end as u32, 3);
        b.put(nl as u32 - 257, 5); b.put(nr as u32 - 1, 5); b.put(nc as u32 - 4, 4);
        for k in &ORDER[..nc] { b.put(c[*k] as u32, 3) }
        let c = Book::of(&c);
        for r in &runs { c.put(b, r.0 as usize); b.put(r.1 as u32, more(r.0)) }
        (Book::of(&l), Book::of(&r))
    } else { b.put(0b010 | end as u32, 3); (Book::of(&kl), Book::of(&kr)) };
    for t in all {
        if t & FAR == 0 { l.put(b, *t as usize); continue }
        let (n, far) = (t & 511, far(*t));
        let k = LENGTH_CODE[n as usize] as usize;
        l.put(b, 257 + k); b.put(n - LENGTHS[k].0 as u32, LENGTHS[k].1);
        let k = distance_code(far);
        let (first, more) = distance(k);
        r.put(b, k); b.put((far - first as usize) as u32, more);
    }
    l.put(b, 256)
}
fn far(t: u32) -> usize { (t >> 16) as usize }
fn adler(d: &[u8]) -> (u32, u32) {
    let (mut x, mut y) = (1u32, 0u32);
    // so many bytes fit into 32 bits before the remainder is taken
    for d in d.chunks(5552) { for c in d { x += *c as u32; y += x } x %= 65_521; y %= 65_521 }
    (x, y)
}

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
                if d.get(r.at + 2..r.at + 4).is_some_and(|x| u16::from_le_bytes([x[0], x[1]]) != !(n as u16)) { return Err("zlib: неверная длина блока".into()) }
                r.at += 4;
                out.extend(d.get(r.at..r.at + n).ok_or("zlib: данные оборваны")?);
                r.at += n;
                if out.len() > max { return Err(LONG.into()) }
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let (l, r) = known();
                    (Codes::of(&l), Codes::of(&r))
                } else {
                    let (nl, nd, nc) = (r.bits(5)? as usize + 257, r.bits(5)? as usize + 1, r.bits(4)? as usize + 4);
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
    /// Bytes that repeat nothing.
    fn noise(n: usize) -> Vec<u8> { let mut x = 88_172_645_463_325_252u64; (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect() }
    fn lines(n: usize) -> Vec<u8> { noise(n * 4).chunks(4).enumerate().flat_map(|(k, x)| format!("{k:08},2026-{:02}-11,Товар {},{}.50\r\n", x[0] % 12 + 1, x[1] % 40, x[2] as u32 * x[3] as u32).into_bytes()).collect() }
    #[test]
    fn every_kind_of_block_is_read_back() {
        let kinds: [(&str, Vec<u8>, usize); 6] = [
            ("noise is stored", noise(300_000), 300_100), ("lines", lines(60_000), 700_000), ("one byte", vec![b'x'; 3_000_000], 4000),
            // a repeat from as far as it may be, and one byte farther
            ("far", [noise(32_768), noise(32_768)].concat(), 34_000), ("too far", [noise(32_769), noise(32_769)].concat(), 66_000), ("few symbols", noise(200_000).iter().map(|x| b"ab"[(*x & 1) as usize]).collect(), 34_000),
        ];
        for (name, d, most) in kinds {
            let z = deflate(&d);
            assert!(z.len() < most, "{name}: {}", z.len());
            assert!(inflate(&z).unwrap() == d, "{name}");
            let parts: Vec<u8> = d.chunks(70_001).flat_map(deflate_part).chain(END).collect();
            assert!(unpack_raw(&parts, d.len()).unwrap() == (d, parts.len()), "{name}");
        }
        for n in 0..700 { let d = lines(n / 30 + 1)[..n.min(30)].repeat(n / 30 + 1); assert_eq!(inflate(&deflate(&d)).unwrap(), d); let d = noise(n); assert_eq!(inflate(&deflate(&d)).unwrap(), d) }
    }
    #[test]
    fn codes_are_never_too_long() {
        // weights of Fibonacci make the deepest tree
        let mut f = vec![1u32, 1];
        while f.len() < 40 { f.push(f[f.len() - 1] + f[f.len() - 2]) }
        for most in [7, 15] {
            let l = lengths(&f, most);
            assert!(l.iter().all(|l| (1..=most as u8).contains(l)) && l.windows(2).all(|x| x[0] >= x[1]), "{l:?}");
            assert_eq!(l.iter().map(|l| 1u32 << (most as u8 - l)).sum::<u32>(), 1 << most);
        }
        assert_eq!((lengths(&[0, 0, 0], 7), lengths(&[0, 0, 9], 7)), (vec![1, 1, 0], vec![1, 0, 1]));
    }
    #[test]
    fn damaged_data_does_not_panic() {
        let d = lines(3000);
        let z = deflate(&d);
        for (k, x) in noise(2000).chunks(2).enumerate() { let mut b = z.clone(); let at = if k % 2 == 0 { k % 200 } else { k * 7919 % z.len() }; b[at] ^= x[0] | 1; if let Ok(o) = unpack(&b, 1 << 22) { assert!(o.len() <= 1 << 22) } }
        for n in (2..z.len() - 5).step_by(97) { assert!(unpack(&z[..n], 1 << 22).is_err(), "{n}") }
        for n in 0..500 { let _ = unpack(&noise(500)[n..], 1 << 20); }
    }
    #[test]
    fn parts_make_one_stream() {
        for t in ["", "a", "ab", "abcabcabcabc", "abcdefg"] { let all = [deflate_part(t.as_bytes()), deflate_part(b"xyz"), END.to_vec()].concat(); assert_eq!(unpack_raw(&all, 100).unwrap(), (format!("{t}xyz").into_bytes(), all.len())) }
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
    impl Bits { /** Codes stand with their high bit first. */ fn code(&mut self, x: u32, n: u8) { self.put(x.reverse_bits() >> (32 - n), n) } }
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
        b.whole();
        let (x, y) = adler(b"abbbb");
        b.out.extend((y << 16 | x).to_be_bytes());
        assert_eq!(inflate(&b.out).unwrap(), b"abbbb");
        // a stored block
        let stored = [0x78, 0x01, 0x01, 0x05, 0x00, 0xFA, 0xFF, b'a', b'b', b'c', b'd', b'e', 0x05, 0xC8, 0x01, 0xF0];
        assert_eq!(inflate(&stored).unwrap(), b"abcde");
        assert!(inflate(&[0x78, 0x9C, 0x07]).is_err());
    }
}
