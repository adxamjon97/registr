//! `ТокенДоступа`, `ПроверитьТокенДоступа`: tokens of access as signed JSON (JWT: RFC 7515, 7519; keys RFC 7517, 7518, 8037), by the rules of RFC 8725.
//! The algorithm belongs to the key and never comes from the token: one key, one algorithm. `none` is no value here at all. A public key is never taken for a secret.
//! `kid` only chooses from the keys that were given; addresses inside of a token (`jku`, `x5u`) are not visited. A token is signed, not hidden: whoever has it reads it.
use crate::extra::{value, Extra};
use crate::interp::{map_put, Exc, Interp, Res};
use crate::jobs::need;
use crate::json::{Reader, Tok, EPOCH};
use crate::objects::{MapObj, Obj};
use crate::stream::Src;
use crate::value::Value;
use crate::wire::{list, said};
use ring::{hmac, signature as sig};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

pub(crate) type R<T> = Result<T, String>;
/// A token that is longer is a mistake or an attack.
pub const LONG: usize = 64 << 10;
/// Seconds that two clocks may differ.
pub const SKEW: i64 = 60;
/// None of the keys is that of the token: a provider may have changed them since.
pub(crate) const NO_KEY: &str = "Токен доступа: нет подходящего ключа для проверки подписи";

// ---- JSON as a tree, for places without an interpreter
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(Decimal), Str(String), List(Vec<J>), Map(Vec<(String, J)>) }
impl J {
    /// No deeper than 32; a name that comes twice in one object is refused: two programs could read two different things.
    pub fn read(t: &str) -> R<J> { J::read_within(t, 32, usize::MAX) }
    /// The same with other limits: how deep, and how many values there may be.
    pub(crate) fn read_within(t: &str, deep: usize, most: usize) -> R<J> {
        let mut count = 0;
        let mut r = Reader::new(Src::text(t));
        let mut open: Vec<(J, Option<String>, HashSet<String>)> = vec![];
        let mut whole = None;
        while r.read()? {
            count += 1;
            if count > most { return Err("JSON: слишком много значений".into()) }
            let v = match std::mem::take(&mut r.now) {
                Tok::Open(o) => { if open.len() >= deep { return Err("JSON: слишком глубокая вложенность".into()) } open.push((if o { J::Map(vec![]) } else { J::List(vec![]) }, None, HashSet::new())); continue }
                Tok::Name(n) => { if let Some(o) = open.last_mut() { if !o.2.insert(n.to_string()) { return Err("JSON: имя свойства повторяется".into()) } o.1 = Some(n.to_string()) } continue }
                Tok::Note(_) | Tok::None => continue,
                Tok::Close(_) => match open.pop() { Some(o) => o.0, None => continue },
                Tok::Str(s) => J::Str(s.to_string()), Tok::Num(n) => J::Num(n), Tok::Bool(b) => J::Bool(b), Tok::Null => J::Null,
            };
            match open.last_mut() { Some((J::List(l), ..)) => l.push(v), Some((J::Map(m), n, _)) => m.push((n.take().unwrap_or_default(), v)), _ => whole = Some(v) }
        }
        whole.ok_or_else(|| "JSON: нет значения".into())
    }
    pub fn get(&self, n: &str) -> Option<&J> { if let J::Map(m) = self { m.iter().find(|x| x.0 == n).map(|x| &x.1) } else { None } }
    pub fn str(&self, n: &str) -> Option<&str> { if let Some(J::Str(s)) = self.get(n) { Some(s) } else { None } }
    pub fn items(&self, n: &str) -> &[J] { if let Some(J::List(l)) = self.get(n) { l } else { &[] } }
    pub fn text(&self) -> String { let mut o = String::new(); self.write(&mut o); o }
    fn write(&self, o: &mut String) {
        let quoted = |t: &str, o: &mut String| { o.push('"'); for c in t.chars() { match c { '"' | '\\' => { o.push('\\'); o.push(c) } c if c < ' ' => *o += &format!("\\u{:04x}", c as u32), c => o.push(c) } } o.push('"') };
        match self {
            J::Null => *o += "null", J::Bool(b) => *o += if *b { "true" } else { "false" }, J::Num(n) => *o += &n.normalize().to_string(), J::Str(s) => quoted(s, o),
            J::List(l) => { o.push('['); for (k, x) in l.iter().enumerate() { if k > 0 { o.push(',') } x.write(o) } o.push(']') }
            J::Map(m) => { o.push('{'); for (k, (n, x)) in m.iter().enumerate() { if k > 0 { o.push(',') } quoted(n, o); o.push(':'); x.write(o) } o.push('}') }
        }
    }
    pub(crate) fn value(&self) -> Value {
        match self {
            J::Null => Value::Undefined, J::Bool(b) => Value::Bool(*b), J::Num(n) => Value::Num(*n), J::Str(s) => Value::str(s), J::List(l) => list(l.iter().map(J::value).collect()),
            J::Map(m) => { let mut o = MapObj::default(); for (n, x) in m { map_put(&mut o, Value::str(n), x.value()) } Value::obj(Obj::Map(RefCell::new(o))) }
        }
    }
}

// ---- base64url of RFC 7515: without `=`, without anything foreign, and one text for one sequence of bytes
pub fn b64(b: &[u8]) -> String { crate::picture::base64(b).trim_end_matches('=').replace('+', "-").replace('/', "_") }
pub fn unb64(t: &str) -> Option<Vec<u8>> {
    if t.len() % 4 == 1 || !t.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) { return None }
    crate::picture::unbase64(t).ok().filter(|b| b64(b) == t)
}
/// Whether two texts are the same; the time does not tell where they differ.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0u8, |d, (a, b)| d | (a ^ b))) == 0 }

// ---- keys
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alg { HS256, RS256, ES256, EdDSA }
impl Alg {
    pub const ALL: [Alg; 4] = [Alg::HS256, Alg::RS256, Alg::ES256, Alg::EdDSA];
    /// Those with a public key: a provider of the outside may have only these.
    pub const OPEN: [Alg; 3] = [Alg::RS256, Alg::ES256, Alg::EdDSA];
    pub fn name(self) -> &'static str { match self { Alg::HS256 => "HS256", Alg::RS256 => "RS256", Alg::ES256 => "ES256", Alg::EdDSA => "EdDSA" } }
    pub fn named(n: &str) -> Option<Alg> { Alg::ALL.into_iter().find(|a| a.name() == n) }
}
#[derive(Clone, PartialEq)]
enum Data { Secret(Vec<u8>), Rsa { n: Vec<u8>, e: Vec<u8> }, Ec(Vec<u8>), Ed(Vec<u8>) }
/// A key that checks signatures.
#[derive(Clone, PartialEq)]
pub struct Key { pub kid: Option<String>, data: Data }
impl std::fmt::Debug for Key { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Key({}, {:?})", self.alg().name(), self.kid) } }
/// `30 82 …`: a tag, a length, the inside; what follows stays in `d`.
fn der<'a>(d: &mut &'a [u8], tag: u8) -> Option<&'a [u8]> {
    let (t, l) = (*d.first()?, *d.get(1)? as usize);
    let (from, n) = if l < 0x80 { (2, l) } else { let k = l & 0x7F; if k == 0 || k > 4 { return None } (2 + k, d.get(2..2 + k)?.iter().fold(0usize, |a, b| a << 8 | *b as usize)) };
    let r = d.get(from..from.checked_add(n)?)?;
    if t != tag { return None }
    *d = &d[from + n..];
    Some(r)
}
const RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 1];
const EC: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1];
const P256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7];
const ED: &[u8] = &[0x2B, 0x65, 0x70];
fn bare(n: &[u8]) -> Vec<u8> { n.iter().copied().skip_while(|b| *b == 0).collect() }
/// `SubjectPublicKeyInfo`
fn spki(d: &[u8]) -> Option<Data> {
    let mut all = d;
    let mut s = der(&mut all, 0x30)?;
    if !all.is_empty() { return None }
    let mut a = der(&mut s, 0x30)?;
    let kind = der(&mut a, 6)?;
    let (skip, k) = der(&mut s, 3)?.split_first()?;
    if *skip != 0 { return None }
    if kind == RSA { rsa(k) } else if kind == EC && der(&mut a, 6)? == P256 && k.len() == 65 && k[0] == 4 { Some(Data::Ec(k.into())) } else if kind == ED && k.len() == 32 { Some(Data::Ed(k.into())) } else { None }
}
fn rsa(k: &[u8]) -> Option<Data> { let mut k = k; let mut s = der(&mut k, 0x30)?; if !k.is_empty() { return None } let (n, e) = (der(&mut s, 2)?, der(&mut s, 2)?); if s.is_empty() { Some(Data::Rsa { n: bare(n), e: bare(e) }) } else { None } }
/// The public key of a certificate. Its term and its signature are not looked at: the administrator has chosen it himself.
fn certificate(d: &[u8]) -> Option<Data> {
    let mut d = d;
    let mut c = der(&mut d, 0x30)?;
    let mut t = der(&mut c, 0x30)?;
    let _ = der(&mut t, 0xA0);
    der(&mut t, 2)?;
    for _ in 0..4 { der(&mut t, 0x30)?; }
    let whole = t;
    der(&mut t, 0x30)?;
    spki(&whole[..whole.len() - t.len()])
}
const DASHES: &str = "-----BEGIN ";
/// The blocks of a PEM file: their kinds and bytes.
fn pem(t: &str) -> R<Vec<(String, Vec<u8>)>> {
    let bad = || "Ключ PEM повреждён".to_string();
    let mut out = vec![];
    let mut rest = t;
    while let Some(k) = rest.find(DASHES) {
        let (kind, r) = rest[k + DASHES.len()..].split_once("-----").ok_or_else(bad)?;
        let (body, r) = r.split_once(&format!("-----END {kind}-----")).ok_or_else(bad)?;
        if body.contains("ENCRYPTED") || kind.starts_with("ENCRYPTED") { return Err("Ключ PEM с паролем не поддерживается: снимите с него пароль".into()) }
        out.push((kind.to_string(), crate::picture::unbase64(body).map_err(|_| bad())?));
        rest = r;
    }
    Ok(out)
}
impl Key {
    pub fn alg(&self) -> Alg { match self.data { Data::Secret(_) => Alg::HS256, Data::Rsa { .. } => Alg::RS256, Data::Ec(_) => Alg::ES256, Data::Ed(_) => Alg::EdDSA } }
    fn new(kid: Option<String>, data: Data) -> R<Key> {
        match &data {
            Data::Secret(s) if s.len() < 32 => return Err("Ключ HS256 короче 32 байтов: такой подбирают. Возьмите 32 случайных байта".into()),
            Data::Rsa { n, .. } if n.len() < 256 => return Err("Ключ RSA короче 2048 битов не принимается".into()),
            _ => {}
        }
        Ok(Key { kid, data })
    }
    fn right(&self, text: &[u8], s: &[u8]) -> bool {
        match &self.data {
            // the library compares in constant time
            Data::Secret(k) => hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, k), text, s).is_ok(),
            Data::Rsa { n, e } => sig::RsaPublicKeyComponents { n, e }.verify(&sig::RSA_PKCS1_2048_8192_SHA256, text, s).is_ok(),
            Data::Ec(k) => sig::UnparsedPublicKey::new(&sig::ECDSA_P256_SHA256_FIXED, k).verify(text, s).is_ok(),
            Data::Ed(k) => sig::UnparsedPublicKey::new(&sig::ED25519, k).verify(text, s).is_ok(),
        }
    }
    /// One key of JWKS. `None`: it is not for signatures, or of a kind we do not have.
    fn jwk(k: &J) -> R<Option<Key>> {
        let part = |n: &str| k.str(n).and_then(unb64);
        if k.str("use").is_some_and(|u| u != "sig") || k.get("key_ops").is_some() && !k.items("key_ops").contains(&J::Str("verify".into())) && !k.items("key_ops").contains(&J::Str("sign".into())) { return Ok(None) }
        let data = match (k.str("kty"), k.str("crv")) {
            (Some("oct"), _) => part("k").map(Data::Secret), (Some("RSA"), _) => part("n").zip(part("e")).map(|(n, e)| Data::Rsa { n: bare(&n), e: bare(&e) }),
            (Some("EC"), Some("P-256")) => part("x").zip(part("y")).filter(|(x, y)| x.len() == 32 && y.len() == 32).map(|(x, y)| Data::Ec([&[4][..], &x, &y].concat())),
            (Some("OKP"), Some("Ed25519")) => part("x").filter(|x| x.len() == 32).map(Data::Ed), _ => return Ok(None),
        };
        let key = Key::new(k.str("kid").map(Into::into), data.ok_or("Набор ключей JWKS: повреждённый ключ")?)?;
        // a key that says another algorithm is for that one only
        Ok(Some(key).filter(|x| k.str("alg").is_none_or(|a| a == x.alg().name() || a == "Ed25519" && x.alg() == Alg::EdDSA)))
    }
}
fn found(kind: &str, d: &[u8]) -> Option<Data> { match kind { "PUBLIC KEY" => spki(d), "RSA PUBLIC KEY" => rsa(d), "CERTIFICATE" => certificate(d), _ => None } }
fn binary(d: &[u8]) -> Option<Data> { spki(d).or_else(|| rsa(d)).or_else(|| certificate(d)) }
/// Keys for checking: PEM (public keys and certificates), JWKS or one JWK, else a secret of HS256. What looks like a public key is one, and never a secret: that is how RS256 is passed off as HS256.
pub fn keys(d: &[u8]) -> R<Vec<Key>> {
    if let Ok(t) = std::str::from_utf8(d) {
        if t.contains(DASHES) {
            return pem(t)?.iter().map(|(kind, b)| match found(kind, b) { Some(d) => Key::new(None, d), None if kind.contains("PRIVATE") => Err("Для проверки подписи нужен открытый ключ, а не закрытый".into()), None => Err(format!("Ключ PEM «{kind}» не подходит: нужны RSA, EC P-256 или Ed25519")) }).collect()
        }
        if t.trim_start().starts_with('{') {
            let j = J::read(t)?;
            let mut out = vec![];
            if j.get("keys").is_some() {
                // one key of a set that is no good to us does not spoil the others
                for k in j.items("keys").iter().take(200) { if let Ok(Some(k)) = Key::jwk(k) { out.push(k) } }
            } else { out.extend(Key::jwk(&j)?) }
            return if out.is_empty() { Err("Набор ключей JWKS: нет ни одного подходящего ключа".into()) } else { Ok(out) }
        }
        // the body of PEM without its first line
        if t.len() > 40 { if let Some(d) = crate::picture::unbase64(t).ok().and_then(|b| binary(&b)) { return Ok(vec![Key::new(None, d)?]) } }
    }
    Ok(vec![Key::new(None, binary(d).unwrap_or_else(|| Data::Secret(d.into())))?])
}

/// A key that signs.
enum Signer { Secret(hmac::Key), Rsa(Box<sig::RsaKeyPair>), Ec(sig::EcdsaKeyPair), Ed(sig::Ed25519KeyPair) }
/// What the library says of a key could hold a part of it: it is not told.
const UNFIT: &str = "Ключ не подходит: нужен закрытый ключ PEM (RSA от 2048 битов, EC P-256 или Ed25519) без пароля";
impl Signer {
    fn alg(&self) -> Alg { match self { Signer::Secret(_) => Alg::HS256, Signer::Rsa(_) => Alg::RS256, Signer::Ec(_) => Alg::ES256, Signer::Ed(_) => Alg::EdDSA } }
    fn new(d: &[u8]) -> R<Signer> {
        let bad = |_| UNFIT.to_string();
        let r = ring::rand::SystemRandom::new();
        let t = std::str::from_utf8(d).unwrap_or("");
        if t.contains(DASHES) {
            // openssl writes the parameters of a curve before the key itself
            let all = pem(t)?;
            let (kind, k) = all.iter().find(|p| p.0.contains("PRIVATE KEY")).ok_or(UNFIT)?;
            return match &**kind {
                "RSA PRIVATE KEY" => sig::RsaKeyPair::from_der(k).map(|k| Signer::Rsa(k.into())).map_err(bad),
                "EC PRIVATE KEY" => {
                    // SEC 1: a version, the number, the curve, the public point
                    let parts = || { let mut a = &k[..]; let mut s = der(&mut a, 0x30)?; der(&mut s, 2)?; let n = der(&mut s, 4)?; let mut c = der(&mut s, 0xA0)?; if der(&mut c, 6)? != P256 { return None } let mut p = der(&mut s, 0xA1)?; Some((n, der(&mut p, 3)?.get(1..)?)) };
                    let (n, p) = parts().ok_or(UNFIT)?;
                    sig::EcdsaKeyPair::from_private_key_and_public_key(&sig::ECDSA_P256_SHA256_FIXED_SIGNING, n, p, &r).map(Signer::Ec).map_err(bad)
                }
                "PRIVATE KEY" => {
                    let kind = || { let mut a = &k[..]; let mut s = der(&mut a, 0x30)?; der(&mut s, 2)?; der(&mut der(&mut s, 0x30)?, 6) };
                    match kind() { Some(RSA) => sig::RsaKeyPair::from_pkcs8(k).map(|k| Signer::Rsa(k.into())).map_err(bad), Some(EC) => sig::EcdsaKeyPair::from_pkcs8(&sig::ECDSA_P256_SHA256_FIXED_SIGNING, k, &r).map(Signer::Ec).map_err(bad), Some(ED) => sig::Ed25519KeyPair::from_pkcs8_maybe_unchecked(k).map(Signer::Ed).map_err(bad), _ => Err(UNFIT.into()) }
                }
                _ => Err(UNFIT.into()),
            }
        }
        if t.trim_start().starts_with('{') {
            let j = J::read(t)?;
            let p = |n: &str| j.str(n).and_then(unb64).ok_or(UNFIT);
            return match (j.str("kty"), j.str("crv")) {
                (Some("oct"), _) => Signer::secret(&p("k")?),
                (Some("RSA"), _) => sig::RsaKeyPair::from_components(&ring::rsa::KeyPairComponents { public_key: sig::RsaPublicKeyComponents { n: p("n")?, e: p("e")? }, d: p("d")?, p: p("p")?, q: p("q")?, dP: p("dp")?, dQ: p("dq")?, qInv: p("qi")? }).map(|k| Signer::Rsa(k.into())).map_err(bad),
                (Some("EC"), Some("P-256")) => sig::EcdsaKeyPair::from_private_key_and_public_key(&sig::ECDSA_P256_SHA256_FIXED_SIGNING, &p("d")?, &[&[4][..], &p("x")?, &p("y")?].concat(), &r).map(Signer::Ec).map_err(bad),
                (Some("OKP"), Some("Ed25519")) => sig::Ed25519KeyPair::from_seed_and_public_key(&p("d")?, &p("x")?).map(Signer::Ed).map_err(bad),
                _ => Err(UNFIT.into()),
            }
        }
        Signer::secret(d)
    }
    fn secret(d: &[u8]) -> R<Signer> { if keys(d)?.iter().any(|k| k.alg() != Alg::HS256) { return Err(UNFIT.into()) } Ok(Signer::Secret(hmac::Key::new(hmac::HMAC_SHA256, d))) }
    fn sign(&self, t: &[u8]) -> R<Vec<u8>> {
        let r = ring::rand::SystemRandom::new();
        Ok(match self {
            Signer::Secret(k) => hmac::sign(k, t).as_ref().to_vec(), Signer::Ed(k) => k.sign(t).as_ref().to_vec(),
            Signer::Ec(k) => k.sign(&r, t).map_err(|_| UNFIT)?.as_ref().to_vec(),
            Signer::Rsa(k) => { let mut s = vec![0; k.public().modulus_len()]; k.sign(&sig::RSA_PKCS1_SHA256, &r, t, &mut s).map_err(|_| UNFIT)?; s }
        })
    }
}
/// `head` and `claims` as they are in the text of a token. `alg`: what the one who signs wants; a key of another kind is refused.
pub fn sign(head: &str, claims: &str, key: &[u8], alg: Alg) -> R<String> {
    let k = Signer::new(key)?;
    if k.alg() != alg { return Err(format!("Ключ не подходит к алгоритму {}: он для {}", alg.name(), k.alg().name())) }
    let t = format!("{}.{}", b64(head.as_bytes()), b64(claims.as_bytes()));
    let s = k.sign(t.as_bytes())?;
    Ok(format!("{t}.{}", b64(&s)))
}

/// What is demanded of a token. `now`: seconds from 1970.
pub struct Rules<'a> { pub algs: &'a [Alg], pub iss: &'a str, pub aud: &'a str, pub now: i64, pub skew: i64 }
pub fn now() -> i64 { crate::zones::now_universal() - EPOCH }
fn parts(t: &str) -> Option<(&str, &str, &str)> { if t.len() > LONG { return None } let (h, r) = t.split_once('.')?; let (c, s) = r.split_once('.')?; (!s.contains('.')).then_some((h, c, s)) }
fn tree(t: &str) -> Option<J> { J::read(std::str::from_utf8(&unb64(t)?).ok()?).ok().filter(|j| matches!(j, J::Map(_))) }
/// Who says he has made the token: only to choose the keys, nothing is proved yet.
pub(crate) fn claimed(t: &str) -> Option<String> { tree(parts(t)?.1)?.str("iss").map(Into::into) }
/// Its claims, when everything is right. The text of the error does not hold the token.
pub fn verify(t: &str, keys: &[Key], r: &Rules) -> R<J> {
    let bad = |x: &str| format!("Токен доступа: {x}");
    if r.algs.is_empty() || r.iss.is_empty() || r.aud.is_empty() { return Err(bad("для проверки нужны алгоритмы, эмитент и получатель")) }
    let (h, c, s) = parts(t).ok_or_else(|| bad("это не подписанный токен JWT"))?;
    let (head, s) = tree(h).zip(unb64(s)).ok_or_else(|| bad("повреждён"))?;
    if head.get("crit").is_some() { return Err(bad("требует расширений, которых здесь нет")) }
    // a token of another purpose, as that of a logout, is signed by the same key
    if let Some(k) = head.get("typ") { if !matches!(k, J::Str(k) if ["jwt", "at+jwt", "application/at+jwt"].contains(&&*k.to_ascii_lowercase())) { return Err(bad("другого назначения")) } }
    let alg = head.str("alg").and_then(Alg::named).filter(|a| r.algs.contains(a)).ok_or_else(|| bad("алгоритм подписи не разрешён"))?;
    let kid = match head.get("kid") { None => None, Some(J::Str(k)) => Some(k), Some(_) => return Err(bad("повреждён")) };
    let fit: Vec<&Key> = keys.iter().filter(|k| k.alg() == alg && r.algs.contains(&k.alg())).collect();
    // a key without a name is one the administrator gave alone
    let mine: Vec<&Key> = fit.iter().copied().filter(|k| kid.is_none() || k.kid.is_none() || k.kid.as_ref() == kid).collect();
    if mine.is_empty() { return Err(NO_KEY.into()) }
    let text = &t.as_bytes()[..h.len() + 1 + c.len()];
    if !mine.iter().any(|k| k.right(text, &s)) { return Err(bad("подпись неверна")) }
    let j = tree(c).ok_or_else(|| bad("повреждён"))?;
    if j.str("iss") != Some(r.iss) { return Err(bad("другой эмитент")) }
    if j.str("aud") != Some(r.aud) && !j.items("aud").iter().any(|a| matches!(a, J::Str(a) if a == r.aud)) { return Err(bad("предназначен другому получателю")) }
    let time = |n: &str| match j.get(n) { None => Ok(None), Some(J::Num(n)) => n.floor().to_i64().map(Some).ok_or_else(|| bad("неверный срок")), Some(_) => Err(bad("неверный срок")) };
    let skew = r.skew.clamp(0, SKEW);
    if time("exp")?.ok_or_else(|| bad("нет срока действия"))?.saturating_add(skew) <= r.now { return Err(bad("срок действия истёк")) }
    if time("nbf")?.is_some_and(|n| n.saturating_sub(skew) > r.now) { return Err(bad("срок действия ещё не начался")) }
    Ok(j)
}

// ---- for modules
/// `ТокенДоступа`. `text`: the token itself, when it is signed.
struct Token { v: RefCell<Vec<Value>>, text: RefCell<String> }
const PROPS: [(&str, &str); 8] = [("заголовки", "headers"), ("полезнаянагрузка", "payload"), ("получатели", "recipients"), ("эмитент", "issuer"), ("ключсопоставленияпользователя", "usermatchingkey"), ("идентификатор", "id"), ("времясоздания", "creationtime"), ("времяжизни", "lifetime")];
const ALGS: &str = "АлгоритмПодписиТокенаДоступа";
impl Extra for Token {
    fn kind(&self) -> &'static str { "ТокенДоступа" }
    fn any(&self) -> &dyn Any { self }
    fn text(&self, _: &Interp) -> Res<Option<String>> { Ok(Some(self.text.borrow().clone())) }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(PROPS.iter().position(|p| p.0 == low || p.1 == low).map(|k| self.v.borrow()[k].clone())) }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let Some(k) = PROPS.iter().position(|p| p.0 == low || p.1 == low).filter(|k| *k > 2) else { return Ok(false) };
        self.v.borrow_mut()[k] = v.clone();
        self.text.borrow_mut().clear();
        Ok(true)
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if !matches!(low, "подписать" | "sign") { return Ok(None) }
        let alg = match need(a, 0)? { Value::Sys(k, x) if &**k == ALGS => Alg::named(x), v => Alg::named(&i.text(v)?) }.ok_or("Нужен АлгоритмПодписиТокенаДоступа: HS256, RS256, ES256 или EdDSA")?;
        let key = i.key_bytes(need(a, 1)?)?;
        let v = self.v.borrow().clone();
        let J::Map(mut head) = i.claims_of(&v[0], 0)? else { return Err("ТокенДоступа.Заголовки: нужно Соответствие".into()) };
        // the algorithm is that of the key, whatever the headers say
        if head.iter().any(|h| h.0 == "alg" && h.1 != J::Str(alg.name().into())) { return Err(format!("ТокенДоступа: в заголовке другой алгоритм, а подпись {}", alg.name()).into()) }
        head.retain(|h| h.0 != "alg");
        head.insert(0, ("alg".into(), J::Str(alg.name().into())));
        if !head.iter().any(|h| h.0 == "typ") { head.push(("typ".into(), J::Str("JWT".into()))) }
        let mut c: Vec<(String, J)> = vec![];
        for (n, k) in [("iss", 3), ("sub", 4), ("jti", 5)] { let t = i.text(&v[k])?; if !t.is_empty() { c.push((n.into(), J::Str(t))) } }
        match i.claims_of(&v[2], 0)? { J::List(l) if l.is_empty() => {} J::List(mut l) if l.len() == 1 => c.push(("aud".into(), l.remove(0))), l => c.push(("aud".into(), l)) }
        let from = match &v[6] { Value::Undefined => now(), v => i.unix_of(v)? };
        let from = if from == 0 { now() } else { from };
        let life = match &v[7] { Value::Undefined => 0, v => crate::interp::secs(v)? };
        if life <= 0 { return Err("ТокенДоступа: не задано ВремяЖизни, в секундах".into()) }
        for (n, t) in [("iat", from), ("exp", from.saturating_add(life))] { c.push((n.into(), J::Num(t.into()))) }
        let J::Map(more) = i.claims_of(&v[1], 0)? else { return Err("ТокенДоступа.ПолезнаяНагрузка: нужно Соответствие".into()) };
        for (n, x) in more { if c.iter().any(|y| y.0 == n) { return Err(format!("ТокенДоступа.ПолезнаяНагрузка: «{n}» задаётся свойством токена").into()) } c.push((n, x)) }
        *self.text.borrow_mut() = sign(&J::Map(head).text(), &J::Map(c).text(), &key, alg)?;
        Ok(Some(Value::Undefined))
    }
}
pub(crate) fn new(_: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> {
    if !matches!(low, "токендоступа" | "accesstoken") { return Ok(None) }
    let map = crate::http_client::new_map;
    let (text, none) = (|| Value::str(""), || Value::int(0));
    Ok(Some(value(Token { v: RefCell::new(vec![map(), map(), list(vec![]), text(), text(), text(), none(), none()]), text: Default::default() })))
}
impl Interp {
    /// Seconds from 1970 of a number or of a date in the zone of the session.
    fn unix_of(&self, v: &Value) -> Res<i64> { match v { Value::Date(d) => Ok(crate::zones::universal(&self.session_zone()?, *d)? - EPOCH), v => crate::interp::secs(v) } }
    fn key_bytes(&self, v: &Value) -> Res<Vec<u8>> { Ok(match v { Value::Str(s) => s.as_bytes().to_vec(), v => self.bytes_of(v).map_err(|_| Exc::from("Ключ: нужны строка или ДвоичныеДанные"))?.to_vec() }) }
    fn claims_of(&self, v: &Value, deep: usize) -> Res<J> {
        if deep > 30 { return Err("ТокенДоступа: слишком глубокая вложенность".into()) }
        let named = |v: &Value| -> Res<Vec<(String, J)>> { let mut m = vec![]; for k in 0.. { let Some(x) = self.nth(v, k)? else { break }; m.push((self.text(&self.get(&x, "ключ")?)?, self.claims_of(&self.get(&x, "значение")?, deep + 1)?)) } Ok(m) };
        Ok(match v {
            Value::Undefined | Value::Null => J::Null, Value::Bool(b) => J::Bool(*b), Value::Num(n) => J::Num(*n), Value::Str(s) => J::Str(s.to_string()), Value::Date(_) => J::Num(self.unix_of(v)?.into()),
            Value::Sys(k, x) if matches!(&**k, "УникальныйИдентификатор" | ALGS) => J::Str(x.to_string()),
            Value::Obj(o) => match &**(if let Obj::Fixed(x) = &**o { x } else { o }) {
                Obj::Map(_) | Obj::Struct(_) => J::Map(named(v)?),
                Obj::Array(a) => J::List(a.borrow().iter().map(|x| self.claims_of(x, deep + 1)).collect::<Res<_>>()?),
                x => return Err(format!("ТокенДоступа: значение типа «{}» нельзя записать", x.type_name()).into()),
            },
            v => return Err(format!("ТокенДоступа: значение «{}» нельзя записать", self.text(v)?).into()),
        })
    }
    pub(crate) fn token_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        if !matches!(low, "проверитьтокендоступа" | "verifyaccesstoken") { return None }
        Some((|| {
            let mut all = vec![];
            match need(a, 1)? {
                Value::Obj(o) if matches!(&**o, Obj::Array(_)) => for k in 0.. { let Some(x) = self.nth(&a[1], k)? else { break }; all.extend(keys(&self.key_bytes(&x)?)?) },
                v => all = keys(&self.key_bytes(v)?)?,
            }
            let algs = self.text(need(a, 2)?)?;
            let algs = algs.split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| Alg::named(n).ok_or_else(|| Exc::from(format!("ПроверитьТокенДоступа: алгоритма «{n}» нет. Есть HS256, RS256, ES256, EdDSA")))).collect::<Res<Vec<_>>>()?;
            let skew = said(a, 5).map_or(Ok(SKEW), crate::interp::secs)?;
            if !(0..=SKEW).contains(&skew) { return Err(format!("ПроверитьТокенДоступа: расхождение часов от 0 до {SKEW} секунд").into()) }
            let (iss, aud) = (self.text(need(a, 3)?)?, self.text(need(a, 4)?)?);
            Ok(verify(self.text(need(a, 0)?)?.trim(), &all, &Rules { algs: &algs, iss: &iss, aud: &aud, now: now(), skew })?.value())
        })())
    }
    /// `HTTPЗапрос.ДобавитьТокенДоступа`: the field `Authorization`, the only one.
    pub(crate) fn add_token(&self, fields: &Value, t: &Value) -> Res<()> {
        let t = self.text(t)?.trim().to_string();
        if t.is_empty() { return Err("ДобавитьТокенДоступа: токен пуст или не подписан".into()) }
        // RFC 6750, 2.1
        if !t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b)) { return Err("ДобавитьТокенДоступа: в токене недопустимые знаки".into()) }
        for (n, _) in self.fields(fields)? { if n.eq_ignore_ascii_case("Authorization") { self.method(fields, &crate::lexer::Sym::new("Удалить"), &mut vec![Value::str(&n)])?; } }
        self.method(fields, &crate::lexer::Sym::new("Вставить"), &mut vec![Value::str("Authorization"), Value::str(&format!("Bearer {t}"))]).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules<'a>(algs: &'a [Alg], now: i64) -> Rules<'a> { Rules { algs, iss: "joe", aud: "мы", now, skew: 60 } }
    /// RFC 7515, appendix A.1 to A.3, and RFC 8037, appendix A.
    const HS: &str = r#"{"kty":"oct","k":"AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow"}"#;
    const RS: &str = r#"{"kty":"RSA","n":"ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ","e":"AQAB","d":"Eq5xpGnNCivDflJsRQBXHx1hdR1k6Ulwe2JZD50LpXyWPEAeP88vLNO97IjlA7_GQ5sLKMgvfTeXZx9SE-7YwVol2NXOoAJe46sui395IW_GO-pWJ1O0BkTGoVEn2bKVRUCgu-GjBVaYLU6f3l9kJfFNS3E0QbVdxzubSu3Mkqzjkn439X0M_V51gfpRLI9JYanrC4D4qAdGcopV_0ZHHzQlBjudU2QvXt4ehNYTCBr6XCLQUShb1juUO1ZdiYoFaFQT5Tw8bGUl_x_jTj3ccPDVZFD9pIuhLhBOneufuBiB4cS98l2SR_RQyGWSeWjnczT0QU91p1DhOVRuOopznQ","p":"4BzEEOtIpmVdVEZNCqS7baC4crd0pqnRH_5IB3jw3bcxGn6QLvnEtfdUdiYrqBdss1l58BQ3KhooKeQTa9AB0Hw_Py5PJdTJNPY8cQn7ouZ2KKDcmnPGBY5t7yLc1QlQ5xHdwW1VhvKn-nXqhJTBgIPgtldC-KDV5z-y2XDwGUc","q":"uQPEfgmVtjL0Uyyx88GZFF1fOunH3-7cepKmtH4pxhtCoHqpWmT8YAmZxaewHgHAjLYsp1ZSe7zFYHj7C6ul7TjeLQeZD_YwD66t62wDmpe_HlB-TnBA-njbglfIsRLtXlnDzQkv5dTltRJ11BKBBypeeF6689rjcJIDEz9RWdc","dp":"BwKfV3Akq5_MFZDFZCnW-wzl-CCo83WoZvnLQwCTeDv8uzluRSnm71I3QCLdhrqE2e9YkxvuxdBfpT_PI7Yz-FOKnu1R6HsJeDCjn12Sk3vmAktV2zb34MCdy7cpdTh_YVr7tss2u6vneTwrA86rZtu5Mbr1C1XsmvkxHQAdYo0","dq":"h_96-mK1R_7glhsum81dZxjTnYynPbZpHziZjeeHcXYsXaaMwkOlODsWa7I9xXDoRwbKgB719rrmI2oKr6N3Do9U0ajaHF-NKJnwgjMd2w9cjz3_-kyNlxAr2v4IKhGNpmM5iIgOS1VZnOZ68m6_pbLBSp3nssTdlqvd0tIiTHU","qi":"IYd7DHOhrWvxkwPQsRM2tOgrjbcrfvtQJipd-DlcxyVuuM9sQLdgjVk2oy26F0EmpScGLq2MowX7fhd_QJQ3ydy5cY7YIBi87w93IKLEdfnbJtoOPLUW0ITrJReOgo1cq9SbsxYawBgfp_gh6A5603k2-ZQwVK0JKSHuLFkuQ3U"}"#;
    const ES: &str = r#"{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0","d":"jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI"}"#;
    const ED25519: &str = r#"{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}"#;
    const CLAIMS: &str = "{\"iss\":\"joe\",\r\n \"exp\":1300819380,\r\n \"http://example.com/is_root\":true}";
    const BODY: &str = "eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ";
    #[test]
    fn vectors_of_the_standards() {
        let one = |k: &str| keys(k.as_bytes()).unwrap().remove(0);
        let t = sign("{\"typ\":\"JWT\",\r\n \"alg\":\"HS256\"}", CLAIMS, HS.as_bytes(), Alg::HS256).unwrap();
        assert_eq!(t, format!("eyJ0eXAiOiJKV1QiLA0KICJhbGciOiJIUzI1NiJ9.{BODY}.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"));
        let t = sign("{\"alg\":\"RS256\"}", CLAIMS, RS.as_bytes(), Alg::RS256).unwrap();
        assert_eq!(t, format!("eyJhbGciOiJSUzI1NiJ9.{BODY}.cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqvhJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrBp0igcN_IoypGlUPQGe77Rw"));
        // the signature of ES256 has a random number in it: the one of the standard is only checked
        let text = format!("eyJhbGciOiJFUzI1NiJ9.{BODY}");
        assert!(one(ES).right(text.as_bytes(), &unb64("DtEhU3ljbEg8L38VWAfUAqOyKAM6-Xx-F4GawxaepmXFCgfTjDxw5djxLa8ISlSApmWQxfKTUJqPP3-Kg6NU1Q").unwrap()));
        assert!(Signer::new(ES.as_bytes()).and_then(|k| k.sign(text.as_bytes())).is_ok_and(|s| s.len() == 64 && one(ES).right(text.as_bytes(), &s)));
        let t = Signer::new(ED25519.as_bytes()).and_then(|k| k.sign(b"eyJhbGciOiJFZERTQSJ9.RXhhbXBsZSBvZiBFZDI1NTE5IHNpZ25pbmc")).unwrap();
        assert_eq!(b64(&t), "hgyY0il_MGCjP0JzlnLWG1PPOt7-09PGcvMg3AIbQR6dWbhijcNR4ki4iylGjg5BhVsPt9g7sVvpAr_MuM0KAg");
        assert!(one(ED25519).right(b"eyJhbGciOiJFZERTQSJ9.RXhhbXBsZSBvZiBFZDI1NTE5IHNpZ25pbmc", &t));
    }
    fn made(alg: Alg, key: &str, now: i64) -> String { sign(&format!("{{\"alg\":\"{}\",\"kid\":\"к\"}}", alg.name()), &format!("{{\"iss\":\"joe\",\"aud\":[\"они\",\"мы\"],\"exp\":{},\"nbf\":{now}}}", now + 100), key.as_bytes(), alg).unwrap() }
    fn code(x: R<J>) -> String { x.unwrap_err() }
    #[test]
    fn attacks_are_refused() {
        let now = 1_800_000_000;
        for (alg, key) in [(Alg::HS256, HS), (Alg::RS256, RS), (Alg::ES256, ES), (Alg::EdDSA, ED25519)] {
            let (t, k) = (made(alg, key, now), keys(key.as_bytes()).unwrap());
            assert!(verify(&t, &k, &rules(&[alg], now)).is_ok(), "{alg:?}");
            // every cut and every change of one sign
            let mut n = 0;
            for at in 0..t.len() { if t.is_char_boundary(at) { n += verify(&t[..at], &k, &rules(&[alg], now)).is_ok() as u32 } }
            for at in (0..t.len()).step_by(7) { let mut b = t.clone().into_bytes(); b[at] = if b[at] == b'A' { b'B' } else { b'A' }; n += verify(std::str::from_utf8(&b).unwrap(), &k, &rules(&[alg], now)).is_ok() as u32 }
            assert_eq!(n, 0, "{alg:?}");
            // the unused bits of the last sign: another text of the same signature
            let last = t.pop_twin();
            assert!(verify(&last, &k, &rules(&[alg], now)).is_err(), "{alg:?}");
            assert!(code(verify(&t, &k, &rules(&[], now))).contains("нужны алгоритмы"));
            assert!(code(verify(&format!("{t}.x"), &k, &rules(&[alg], now))).contains("не подписанный"));
            for other in Alg::ALL { if other != alg { assert!(code(verify(&t, &k, &rules(&[other], now))).contains("не разрешён")) } }
            let r = |f: &dyn Fn(&mut Rules)| { let a = [alg]; let mut r = rules(&a, now); f(&mut r); code(verify(&t, &k, &r)) };
            assert!(r(&|r| r.now += 160).contains("истёк") && r(&|r| r.now -= 61).contains("не начался") && r(&|r| r.iss = "jo").contains("эмитент") && r(&|r| r.aud = "м").contains("получател"));
            let mut a = rules(&[], now); let al = [alg]; a.algs = &al; a.now += 159;
            assert!(verify(&t, &k, &a).is_ok());
            // the skew cannot be made longer
            a.now += 100; a.skew = 100_000;
            assert!(verify(&t, &k, &a).is_err());
        }
    }
    trait Twin { fn pop_twin(&self) -> String; }
    impl Twin for String { fn pop_twin(&self) -> String { const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"; let (h, l) = self.split_at(self.len() - 1); let k = A.iter().position(|c| *c == l.as_bytes()[0]).unwrap(); format!("{h}{}", A[k ^ 1] as char) } }
    #[test]
    fn a_public_key_is_no_secret() {
        let now = 1_800_000_000;
        let Data::Rsa { n, e } = keys(RS.as_bytes()).unwrap().remove(0).data else { panic!() };
        let wrap = |tag: u8, b: &[u8]| { let mut o = vec![tag]; if b.len() < 128 { o.push(b.len() as u8) } else { o.extend([0x82, (b.len() >> 8) as u8, b.len() as u8]) } o.extend(b); o };
        let inner = wrap(0x30, &[wrap(2, &[&[0][..], &n].concat()), wrap(2, &e)].concat());
        let der = wrap(0x30, &[wrap(0x30, &[wrap(6, RSA), vec![5, 0]].concat()), wrap(3, &[&[0][..], &inner].concat())].concat());
        let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", crate::picture::base64(&der));
        let body = |alg: &str| format!("{}.{}", b64(format!("{{\"alg\":\"{alg}\"}}").as_bytes()), b64(format!("{{\"iss\":\"joe\",\"aud\":\"мы\",\"exp\":{}}}", now + 100).as_bytes()));
        let both = [Alg::RS256, Alg::HS256];
        for known in [pem.as_bytes().to_vec(), der.clone(), inner, crate::picture::base64(&der).into_bytes(), RS.as_bytes().to_vec()] {
            let k = keys(&known).unwrap();
            assert_eq!(k.iter().map(Key::alg).collect::<Vec<_>>(), [Alg::RS256]);
            // the public key as the secret of HS256, whatever the list allows
            let t = body("HS256");
            let t = format!("{t}.{}", b64(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &known), t.as_bytes()).as_ref()));
            assert_eq!(code(verify(&t, &k, &rules(&both, now))), NO_KEY);
            assert!(sign("{}", "{}", &known, Alg::HS256).is_err());
        }
        let k = keys(pem.as_bytes()).unwrap();
        for alg in ["none", "None", "NONE", "", "HS512", "rs256"] { for s in ["", "AA"] { assert!(code(verify(&format!("{}.{s}", body(alg)), &k, &rules(&both, now))).contains("не разрешён"), "{alg}") } }
        // a private key is not for checking, a short secret is for nothing, a damaged PEM is not a secret
        assert!(keys(&[7; 31]).is_err() && keys(&[7; 32]).is_ok() && keys(b"-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----").is_err() && keys(b"-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----").is_err() && keys(b"-----BEGIN PUBLIC KEY-----\n01234567890123456789012345678901").is_err());
        assert!(sign("{}", "{}", &[7; 31], Alg::HS256).is_err() && sign("{}", "{}", &[7; 32], Alg::RS256).unwrap_err().contains("HS256"));
    }
    #[test]
    fn heads_and_claims() {
        let now = 1_800_000_000;
        let s = "секрет из более чем тридцати двух байтов";
        let k = [Key { kid: Some("к".into()), ..keys(s.as_bytes()).unwrap().remove(0) }];
        let go = |h: &str, c: &str| verify(&sign(h, c, s.as_bytes(), Alg::HS256).unwrap(), &k, &rules(&[Alg::HS256], now));
        let good = r#"{"iss":"joe","aud":"мы","exp":1800000001}"#;
        for (h, x) in [(r#"{"alg":"HS256","kid":"../../etc/passwd"}"#, "ключа"), (r#"{"alg":"HS256","kid":5}"#, "повреждён"), (r#"{"alg":"HS256","crit":["b64"],"b64":false}"#, "расширений"), (r#"{"alg":"HS256","typ":"logout+jwt"}"#, "назначения"), (r#"{"alg":"none","alg":"HS256"}"#, "повреждён"), (r#"["HS256"]"#, "повреждён")] { assert!(code(go(h, good)).contains(x), "{h}") }
        assert!(go(r#"{"alg":"HS256","typ":"at+JWT","jku":"http://127.0.0.1:1/"}"#, good).is_ok());
        for (c, x) in [(r#"{"aud":"мы","exp":1800000001}"#, "эмитент"), (r#"{"iss":["joe"],"aud":"мы","exp":1800000001}"#, "эмитент"), (r#"{"iss":"joe","exp":1800000001}"#, "получател"), (r#"{"iss":"joe","aud":["мы2"],"exp":1800000001}"#, "получател"), (r#"{"iss":"joe","aud":"мы"}"#, "нет срока"), (r#"{"iss":"joe","aud":"мы","exp":"1800000001"}"#, "срок"), (r#"{"iss":"joe","aud":"мы","exp":1800000001,"exp":1900000001}"#, "повреждён"), (r#"{"iss":"joe","aud":"мы","exp":1800000001,"nbf":"0"}"#, "срок")] { assert!(code(go(r#"{"alg":"HS256"}"#, c)).contains(x), "{c}") }
        // a key of a set for encryption, of another algorithm, of an unknown kind is left out
        let set = format!(r#"{{"keys":[{{"kty":"RSA","use":"enc","n":"AA","e":"AQAB"}},{{"kty":"EC","crv":"P-521","x":"AA","y":"AA"}},{},{}]}}"#, RS.replacen('{', r#"{"kid":"a","alg":"RS256","use":"sig","#, 1), RS.replacen('{', r#"{"kid":"b","alg":"PS256","#, 1));
        assert_eq!(keys(set.as_bytes()).unwrap().iter().map(|k| k.kid.clone().unwrap()).collect::<Vec<_>>(), ["a"]);
        assert!(keys(br#"{"keys":[]}"#).is_err());
        assert!(J::read(&"[".repeat(100_000)).is_err());
        assert_eq!(unb64("AB"), None);
    }
}
