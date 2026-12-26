//! `ХешированиеДанных`: MD5, SHA1, CRC32 of our own (RFC 1321, RFC 3174, the polynomial of zip), SHA256 and SHA512 of the library that keeps passwords.
//! MD5 and SHA1 are here for old formats and for finding equal files: whoever wants can make two texts with the same sum. Not for passwords or signatures.
use crate::interp::{Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::value::Value;
use crate::wire::{bytes, thing, Thing};
use sha2::Digest;
use std::cell::RefCell;

/// Both work with blocks of 64 bytes and words of 32 bits; they differ in the order of bytes and in the step.
#[derive(Clone)]
pub struct Old { h: [u32; 5], n: u64, rest: Vec<u8>, sha: bool }
impl Old {
    fn new(sha: bool) -> Old { Old { h: [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0], n: 0, rest: vec![], sha } }
    fn add(&mut self, mut d: &[u8]) {
        self.n += d.len() as u64;
        if !self.rest.is_empty() {
            let k = (64 - self.rest.len()).min(d.len());
            self.rest.extend(&d[..k]);
            d = &d[k..];
            if self.rest.len() < 64 { return }
            let b = std::mem::take(&mut self.rest);
            self.block(&b);
        }
        let mut c = d.chunks_exact(64);
        for b in &mut c { self.block(b) }
        self.rest = c.remainder().to_vec();
    }
    fn block(&mut self, b: &[u8]) { if self.sha { self.sha1(b) } else { self.md5(b) } }
    fn md5(&mut self, d: &[u8]) {
        const TURN: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
        static SINES: std::sync::OnceLock<[u32; 64]> = std::sync::OnceLock::new();
        let sines = SINES.get_or_init(|| std::array::from_fn(|i| (((i + 1) as f64).sin().abs() * 4_294_967_296.0) as u32));
        let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes([d[4 * i], d[4 * i + 1], d[4 * i + 2], d[4 * i + 3]]));
        let [mut a, mut b, mut c, mut e, _] = self.h;
        for i in 0..64 {
            let (f, g) = match i / 16 { 0 => (b & c | !b & e, i), 1 => (e & b | !e & c, (5 * i + 1) % 16), 2 => (b ^ c ^ e, (3 * i + 5) % 16), _ => (c ^ (b | !e), 7 * i % 16) };
            let x = a.wrapping_add(f).wrapping_add(sines[i]).wrapping_add(m[g]);
            (a, e, c, b) = (e, c, b, b.wrapping_add(x.rotate_left(TURN[i / 16][i % 4])));
        }
        for (h, x) in self.h.iter_mut().zip([a, b, c, e]) { *h = h.wrapping_add(x) }
    }
    fn sha1(&mut self, d: &[u8]) {
        let mut w = [0u32; 80];
        for i in 0..16 { w[i] = u32::from_be_bytes([d[4 * i], d[4 * i + 1], d[4 * i + 2], d[4 * i + 3]]) }
        for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) }
        let [mut a, mut b, mut c, mut e, mut g] = self.h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 { 0 => (b & c | !b & e, 0x5A82_7999), 1 => (b ^ c ^ e, 0x6ED9_EBA1), 2 => (b & c | b & e | c & e, 0x8F1B_BCDC), _ => (b ^ c ^ e, 0xCA62_C1D6u32) };
            let x = a.rotate_left(5).wrapping_add(f).wrapping_add(g).wrapping_add(k).wrapping_add(*w);
            (g, e, c, b, a) = (e, c, b.rotate_left(30), a, x);
        }
        for (h, x) in self.h.iter_mut().zip([a, b, c, e, g]) { *h = h.wrapping_add(x) }
    }
    fn end(mut self) -> Vec<u8> {
        let bits = self.n.wrapping_mul(8);
        let mut tail = vec![0x80];
        tail.resize(1 + (119 - self.n % 64) as usize % 64, 0);
        tail.extend(if self.sha { bits.to_be_bytes() } else { bits.to_le_bytes() });
        self.add(&tail);
        let n = if self.sha { 5 } else { 4 };
        self.h[..n].iter().flat_map(|h| if self.sha { h.to_be_bytes() } else { h.to_le_bytes() }).collect()
    }
}
pub fn sha1(d: &[u8]) -> Vec<u8> { let mut h = Old::new(true); h.add(d); h.end() }
pub fn md5(d: &[u8]) -> Vec<u8> { let mut h = Old::new(false); h.add(d); h.end() }
/// Goes on with a sum from before; the first time 0.
pub fn crc32(d: &[u8], from: u32) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })));
    !d.iter().fold(!from, |c, b| c >> 8 ^ t[(c as u8 ^ b) as usize])
}
#[derive(Clone)]
enum State { Old(Old), Sha256(sha2::Sha256), Sha512(sha2::Sha512), Crc(u32) }
pub struct Hasher { name: &'static str, s: RefCell<State> }
impl Hasher {
    fn start(name: &str) -> Option<(&'static str, State)> { Some(match name.to_uppercase().replace('-', "").as_str() { "MD5" => ("MD5", State::Old(Old::new(false))), "SHA1" => ("SHA1", State::Old(Old::new(true))), "SHA256" => ("SHA256", State::Sha256(Default::default())), "SHA512" => ("SHA512", State::Sha512(Default::default())), "CRC32" => ("CRC32", State::Crc(0)), _ => return None }) }
    fn add(&self, d: &[u8]) { match &mut *self.s.borrow_mut() { State::Old(h) => h.add(d), State::Sha256(h) => h.update(d), State::Sha512(h) => h.update(d), State::Crc(c) => *c = crc32(d, *c) } }
    /// `ХешСумма`: more may be added after it is asked for.
    pub fn get(&self, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "хешфункция" | "hashfunction" => Value::Sys("ХешФункция".into(), self.name.into()),
            "хешсумма" | "hashsum" => match self.s.borrow().clone() { State::Old(h) => bytes(h.end()), State::Sha256(h) => bytes(h.finalize().to_vec()), State::Sha512(h) => bytes(h.finalize().to_vec()), State::Crc(c) => Value::int(c as i64) },
            _ => return Ok(None),
        }))
    }
}
impl Interp {
    pub(crate) fn hash_new(&self, low: &str, a: &[Value]) -> Res<Option<Thing>> {
        if low != "хешированиеданных" { return Ok(None) }
        let n = self.text(need(a, 0)?)?;
        let (name, s) = Hasher::start(&n).ok_or_else(|| format!("ХешированиеДанных: функция «{n}» не поддерживается. Есть MD5, SHA1, SHA256, SHA512, CRC32"))?;
        Ok(Some(Thing::Hash(Hasher { name, s: RefCell::new(s) })))
    }
    pub(crate) fn hash_call(&self, h: &Hasher, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let stream = |s: &crate::raw::Stream| -> Res<()> { let mut b = vec![0; 1 << 16]; loop { let n = s.read(&mut b)?; if n == 0 { return Ok(()) } h.add(&b[..n]) } };
        match low {
            // a text is taken in UTF-8
            "добавить" | "append" | "add" => match need(a, 0)? { v @ Value::Obj(o) => match (thing(v), &**o) { (Some(Thing::Stream(s)), _) => stream(s)?, (_, Obj::Bytes(b)) => h.add(b), _ => h.add(&self.bytes_of(v)?) }, v => h.add(self.text(v)?.as_bytes()) },
            "добавитьфайл" | "appendfile" | "addfile" => stream(&crate::raw::Stream::open(&self.text(need(a, 0)?)?)?)?,
            "очистить" | "clear" => if let Some((_, s)) = Hasher::start(h.name) { *h.s.borrow_mut() = s },
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
}
#[test]
fn sums_that_everybody_knows() {
    let sum = |name: &str, d: &[u8]| { let (name, s) = Hasher::start(name).unwrap(); let h = Hasher { name, s: RefCell::new(s) }; for c in d.chunks(7) { h.add(c) } let s = h.s.borrow().clone(); match s { State::Old(h) => crate::value::hex(&h.end()), State::Sha256(h) => crate::value::hex(&h.finalize()), State::Sha512(h) => crate::value::hex(&h.finalize()), State::Crc(c) => format!("{c:08x}") } };
    for (name, text, want) in [
        ("MD5", "", "d41d8cd98f00b204e9800998ecf8427e"), ("MD5", "message digest", "f96b697d7cb7938d525a2f31aaf161d0"), ("MD5", "12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
        ("SHA1", "", "da39a3ee5e6b4b0d3255bfef95601890afd80709"), ("SHA1", "abc", "a9993e364706816aba3e25717850c26c9cd0d89d"), ("SHA1", "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq", "84983e441c3bd26ebaae4aa1f95129e5e54670f1"),
        ("SHA256", "abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"), ("CRC32", "123456789", "cbf43926"),
        ("SHA512", "abc", "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"),
    ] { assert_eq!(sum(name, text.as_bytes()), want, "{name} {text}") }
    // every length of the last block
    for n in 50..70 { let d = vec![b'a'; n]; let mut one = Old::new(false); for b in &d { one.add(&[*b]) } assert_eq!(one.end(), md5(&d)) }
}
