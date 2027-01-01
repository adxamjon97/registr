//! An Android program of one's own: the common program of Registr with another name, picture and address, signed with the key of its owner.
//! Nothing is compiled, so neither Java nor the Android SDK is needed on the computer.
//! The signature is the APK Signature Scheme v2: https://source.android.com/docs/security/features/apksigning/v2
use crate::zlib;
use ring::digest::{Context, SHA256, digest};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use std::path::Path;

type Res<Item> = Result<Item, String>;

const COMMON_PACKAGE: &str = "uz.ochiqregistr.app";
const COMMON_NAME: &str = "Registr";
const MANIFEST: &str = "AndroidManifest.xml";
/// The program opens this address at its first start.
const SERVER: &str = "assets/server";
const LONGEST_NAME: usize = 50;
const LARGEST_PICTURE: usize = 1 << 20;
const LARGEST_PART: usize = 64 << 20;

/// What the program of one's own is called, and where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub package: String,
    /// A PNG picture; empty: the one of Registr.
    pub picture: Vec<u8>,
    /// `https://app.example.ru`.
    pub server: String,
}

impl App {
    /// Says what is wrong with the name, the package, the picture or the address.
    pub fn check(&self) -> Res<()> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > LONGEST_NAME || name.chars().any(char::is_control) { return Err(t!("Название приложения: от 1 до {most} знаков", most = LONGEST_NAME)) }
        if !is_package(&self.package) { return Err(t!("Имя пакета: латинские буквы, цифры и «_», хотя бы одна точка, например ru.example.sklad").into()) }
        if self.package == COMMON_PACKAGE { return Err(t!("Это имя пакета у общего приложения Registr, нужно свое").into()) }
        if !self.picture.is_empty() && !self.picture.starts_with(b"\x89PNG\r\n\x1a\n") { return Err(t!("Значок нужен в формате PNG").into()) }
        if self.picture.len() > LARGEST_PICTURE { return Err(t!("Значок больше 1 МБ").into()) }
        let host = self.server.strip_prefix("https://").or_else(|| self.server.strip_prefix("http://")).unwrap_or_default();
        if host.is_empty() || host.contains(|sign: char| sign.is_whitespace() || sign.is_control() || "/@?#".contains(sign)) { return Err(t!("Адрес сервера нужен такой: https://app.example.ru").into()) }
        Ok(())
    }
    /// The signed program, made of the common one.
    pub fn make(&self, common: &[u8], owner: &Owner) -> Res<Vec<u8>> {
        self.check()?;
        let mut parts: Vec<Part> = read(common)?.into_iter().filter(|part| !part.name.starts_with("META-INF/") && part.name != SERVER).collect();
        let manifest = parts.iter_mut().find(|part| part.name == MANIFEST).ok_or(t!("Это не программа для Android"))?;
        manifest.bytes = renamed(&manifest.bytes, &[(COMMON_PACKAGE, &self.package), (COMMON_NAME, self.name.trim())])?;
        if !self.picture.is_empty() {
            let pictures = parts.iter_mut().filter(|part| part.name.starts_with("res/mipmap") && part.name.ends_with("/icon.png"));
            if pictures.map(|part| part.bytes.clone_from(&self.picture)).count() == 0 { return Err(t!("В общем приложении нет значка").into()) }
        }
        parts.push(Part { name: SERVER.into(), bytes: self.server.as_bytes().to_vec(), is_plain: true });
        owner.sign(&write(&parts))
    }
}

fn is_package(text: &str) -> bool {
    let is_word = |word: &str| word.starts_with(|sign: char| sign.is_ascii_alphabetic()) && word.chars().all(|sign| sign.is_ascii_alphanumeric() || sign == '_');
    text.len() <= 150 && text.contains('.') && text.split('.').all(is_word)
}

// ---- The manifest ----

fn short(bytes: &[u8], at: usize) -> Res<usize> { bytes.get(at..at + 2).map(|part| usize::from(u16::from_le_bytes([part[0], part[1]]))).ok_or_else(broken) }
fn long(bytes: &[u8], at: usize) -> Res<usize> { bytes.get(at..at + 4).map(|part| u32::from_le_bytes([part[0], part[1], part[2], part[3]]) as usize).ok_or_else(broken) }
fn broken() -> String { t!("Файл приложения поврежден").into() }
fn word(number: usize) -> [u8; 4] { (number as u32).to_le_bytes() }

/// Other texts in place of the known ones. Everything in a binary manifest names its texts by their number, so only their table is made anew.
fn renamed(manifest: &[u8], names: &[(&str, &str)]) -> Res<Vec<u8>> {
    const FILE_HEAD: usize = 8;
    const TABLE_HEAD: usize = 28;
    const IS_UTF8: usize = 0x100;
    let table = manifest.get(FILE_HEAD..).ok_or_else(broken)?;
    let (kind, size, count, styles, flags, start) = (short(table, 0)?, long(table, 4)?, long(table, 8)?, long(table, 12)?, long(table, 16)?, long(table, 20)?);
    let after = table.get(size..).ok_or_else(broken)?;
    if short(manifest, 0)? != 3 || kind != 1 || short(table, 2)? != TABLE_HEAD || styles != 0 || flags & IS_UTF8 != 0 || count > size { return Err(broken()) }
    let mut texts = (0..count).map(|number| text_at(table, start + long(table, TABLE_HEAD + number * 4)?)).collect::<Res<Vec<String>>>()?;
    for (old, new) in names {
        let found = texts.iter_mut().filter(|text| text == old).map(|text| *text = (*new).into()).count();
        if found != 1 { return Err(t!("В общем приложении нет «{old}»", old)) }
    }

    let (mut offsets, mut body) = (vec![], vec![]);
    for text in &texts {
        offsets.extend(word(body.len()));
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.len() > 0x7FFF { return Err(broken()) }
        body.extend((units.len() as u16).to_le_bytes());
        body.extend(units.iter().chain(&[0]).flat_map(|unit| unit.to_le_bytes()));
    }
    body.resize(body.len().next_multiple_of(4), 0);
    let texts_at = TABLE_HEAD + offsets.len();
    let table_size = texts_at + body.len();
    let mut all = Vec::with_capacity(FILE_HEAD + table_size + after.len());
    all.extend(&manifest[..4]);
    all.extend(word(FILE_HEAD + table_size + after.len()));
    all.extend(&table[..4]);
    // neither sorted nor UTF-8, and no styles
    for number in [table_size, count, 0, 0, texts_at, 0] { all.extend(word(number)) }
    all.extend(offsets);
    all.extend(body);
    all.extend(after);
    Ok(all)
}
fn text_at(table: &[u8], at: usize) -> Res<String> {
    let count = short(table, at)?;
    if count > 0x7FFF { return Err(broken()) }
    let bytes = table.get(at + 2..at + 2 + count * 2).ok_or_else(broken)?;
    let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
    String::from_utf16(&units).map_err(|_| broken())
}

// ---- The archive ----

struct Part { name: String, bytes: Vec<u8>, is_plain: bool }

/// Where the list of the archive ends: the place, the length and the place of the list.
fn ending(archive: &[u8]) -> Res<(usize, usize, usize)> {
    const LENGTH: usize = 22;
    let last = archive.len().checked_sub(LENGTH).ok_or_else(broken)?;
    let at = (last.saturating_sub(0xFFFF)..=last).rev().find(|at| archive[*at..].starts_with(b"PK\x05\x06")).ok_or_else(broken)?;
    Ok((at, long(archive, at + 12)?, long(archive, at + 16)?))
}
fn read(archive: &[u8]) -> Res<Vec<Part>> {
    let (end, _, mut at) = ending(archive)?;
    let count = short(archive, end + 10)?;
    (0..count).map(|_| {
        if !archive.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) { return Err(broken()) }
        let (method, sum, packed, size) = (short(archive, at + 10)?, long(archive, at + 16)?, long(archive, at + 20)?, long(archive, at + 24)?);
        let (name_size, extra, note, head) = (short(archive, at + 28)?, short(archive, at + 30)?, short(archive, at + 32)?, long(archive, at + 42)?);
        let name = archive.get(at + 46..at + 46 + name_size).and_then(|name| String::from_utf8(name.to_vec()).ok()).ok_or_else(broken)?;
        let body = head + 30 + short(archive, head + 26)? + short(archive, head + 28)?;
        let body = archive.get(body..body + packed).ok_or_else(broken)?;
        at += 46 + name_size + extra + note;
        let bytes = match method {
            0 => body.to_vec(),
            8 if size <= LARGEST_PART => zlib::unpack_raw(body, size)?.0,
            _ => return Err(broken()),
        };
        if bytes.len() != size || crate::hash::crc32(&bytes, 0) as usize != sum { return Err(broken()) }
        Ok(Part { name, bytes, is_plain: method == 0 })
    }).collect()
}
/// Parts that are not packed begin at a multiple of four: Android reads them in place.
fn write(parts: &[Part]) -> Vec<u8> {
    const DAY: [u8; 4] = [0, 0, 0x21, 0];
    let (mut all, mut list) = (vec![], vec![]);
    for part in parts {
        let packed = if part.is_plain { part.bytes.clone() } else { zlib::deflate_raw(&part.bytes) };
        let at = all.len();
        let bare = at + 30 + part.name.len();
        let gap = if part.is_plain { bare.next_multiple_of(4) - bare } else { 0 };
        let mut about = vec![];
        about.extend([20, 0, 0, 8, if part.is_plain { 0 } else { 8 }, 0]);
        about.extend(DAY);
        about.extend(crate::hash::crc32(&part.bytes, 0).to_le_bytes());
        about.extend(word(packed.len()));
        about.extend(word(part.bytes.len()));
        about.extend((part.name.len() as u16).to_le_bytes());

        all.extend(b"PK\x03\x04");
        all.extend(&about);
        all.extend((gap as u16).to_le_bytes());
        all.extend(part.name.as_bytes());
        all.resize(all.len() + gap, 0);
        all.extend(packed);

        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&about);
        list.extend([0; 12]);
        list.extend(word(at));
        list.extend(part.name.as_bytes());
    }
    let count = (parts.len() as u16).to_le_bytes();
    let (size, at) = (list.len(), all.len());
    all.extend(list);
    all.extend(b"PK\x05\x06\0\0\0\0");
    all.extend([count, count].concat());
    all.extend(word(size));
    all.extend(word(at));
    all.extend([0, 0]);
    all
}

// ---- The owner and the signature ----

/// ECDSA P-256 with SHA-256, as the scheme numbers it.
const WAY: u32 = 0x0201;
const SCHEME: u32 = 0x7109_871a;
const MAGIC: &[u8] = b"APK Sig Block 42";

/// The key of who makes the program. A phone takes an update only with the same key and the same certificate.
pub struct Owner { pair: EcdsaKeyPair, key: Vec<u8>, certificate: Vec<u8> }

impl Owner {
    /// A new key with a certificate that it signs itself.
    pub fn new(name: &str) -> Res<Owner> {
        let fault = |_| String::from(t!("Не удалось создать ключ"));
        let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new()).map_err(fault)?.as_ref().to_vec();
        let mut owner = Owner { pair: pair(&key)?, key, certificate: vec![] };
        owner.certificate = owner.certify(name)?;
        Ok(owner)
    }
    /// The owner kept in this file; the first time the file is made, readable only for its person.
    pub fn of_file(file: &Path, name: &str) -> Res<Owner> {
        let fault = |error: std::io::Error| format!("{}: {error}", file.display());
        match std::fs::read_to_string(file) {
            Ok(text) => {
                let key = of_pem(&text, "PRIVATE KEY").ok_or_else(|| t!("{file}: нет ключа", file = file.display()))?;
                let certificate = of_pem(&text, "CERTIFICATE").ok_or_else(|| t!("{file}: нет сертификата", file = file.display()))?;
                Ok(Owner { pair: pair(&key)?, key, certificate })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let owner = Owner::new(name)?;
                if let Some(folder) = file.parent() { std::fs::create_dir_all(folder).map_err(fault)? }
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
                let mut made = options.open(file).map_err(fault)?;
                std::io::Write::write_all(&mut made, format!("{}{}", pem("PRIVATE KEY", &owner.key), pem("CERTIFICATE", &owner.certificate)).as_bytes()).and_then(|()| made.sync_all()).map_err(fault)?;
                Ok(owner)
            }
            Err(error) => Err(fault(error)),
        }
    }
    fn seal(&self, bytes: &[u8]) -> Res<Vec<u8>> { self.pair.sign(&SystemRandom::new(), bytes).map(|seal| seal.as_ref().to_vec()).map_err(|_| t!("Не удалось подписать приложение").into()) }
    /// The public key as certificates write it.
    fn public(&self) -> Vec<u8> {
        const EC_KEY_ON_P256: [u8; 21] = [0x30, 0x13, 6, 7, 0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1, 6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
        der(0x30, &[&EC_KEY_ON_P256, &der(3, &[&[0], self.pair.public_key().as_ref()])])
    }
    fn certify(&self, name: &str) -> Res<Vec<u8>> {
        const ECDSA_WITH_SHA256: [u8; 12] = [0x30, 10, 6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
        const COMMON_NAME: [u8; 5] = [6, 3, 0x55, 4, 3];
        let serial = digest(&SHA256, self.pair.public_key().as_ref());
        // a number without a sign and without needless zeros
        let serial = der(2, &[&[1], &serial.as_ref()[..8]]);
        let name = der(0x30, &[&der(0x31, &[&der(0x30, &[&COMMON_NAME, &der(0x0c, &[name.chars().take(64).collect::<String>().as_bytes()])])])]);
        // stores ask for a key that lives after 2033
        let years = der(0x30, &[&der(0x17, &[b"260101000000Z"]), &der(0x18, &[b"20660101000000Z"])]);
        let body = der(0x30, &[&serial, &ECDSA_WITH_SHA256, &name, &years, &name, &self.public()]);
        Ok(der(0x30, &[&body, &ECDSA_WITH_SHA256, &der(3, &[&[0], &self.seal(&body)?])]))
    }

    /// The archive with the block of the signature before its list.
    fn sign(&self, archive: &[u8]) -> Res<Vec<u8>> {
        let (end, _, list) = ending(archive)?;
        let digest = summed(&[&archive[..list], &archive[list..end], &archive[end..]]);
        let way = WAY.to_le_bytes();
        let signed = [sized(&sized(&[&way[..], &sized(&digest)].concat())), sized(&sized(&self.certificate)), sized(&[])].concat();
        let seals = sized(&sized(&[&way[..], &sized(&self.seal(&signed)?)].concat()));
        let signer = [sized(&signed), seals, sized(&self.public())].concat();
        let value = sized(&sized(&signer));
        let pair = [&(value.len() as u64 + 4).to_le_bytes()[..], &SCHEME.to_le_bytes(), &value].concat();
        let size = (pair.len() as u64 + 8 + MAGIC.len() as u64).to_le_bytes();
        let block = [&size[..], &pair, &size, MAGIC].concat();
        let mut tail = archive[end..].to_vec();
        tail[16..20].copy_from_slice(&word(list + block.len()));
        Ok([&archive[..list], &block, &archive[list..end], &tail].concat())
    }
}
fn pair(key: &[u8]) -> Res<EcdsaKeyPair> { EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, key, &SystemRandom::new()).map_err(|_| t!("Ключ подписи поврежден").into()) }
fn sized(bytes: &[u8]) -> Vec<u8> { [&word(bytes.len())[..], bytes].concat() }
/// The sum of sums over pieces of one megabyte.
fn summed(sections: &[&[u8]]) -> Vec<u8> {
    let pieces: Vec<_> = sections.iter().flat_map(|section| section.chunks(1 << 20)).map(|piece| {
        let mut sum = Context::new(&SHA256);
        [&[0xa5][..], &word(piece.len()), piece].into_iter().for_each(|part| sum.update(part));
        sum.finish()
    }).collect();
    let mut sum = Context::new(&SHA256);
    sum.update(&[0x5a]);
    sum.update(&word(pieces.len()));
    pieces.iter().for_each(|piece| sum.update(piece.as_ref()));
    sum.finish().as_ref().to_vec()
}
/// One value in the writing of certificates: the kind, the length, the body.
fn der(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut all = vec![kind];
    match body.len() {
        size @ 0..=0x7F => all.push(size as u8),
        size @ 0x80..=0xFF => all.extend([0x81, size as u8]),
        size => { all.push(0x82); all.extend((size as u16).to_be_bytes()) }
    }
    all.extend(body);
    all
}
fn pem(kind: &str, bytes: &[u8]) -> String {
    let body = crate::picture::base64(bytes);
    let lines: String = body.as_bytes().chunks(64).map(|line| format!("{}\n", String::from_utf8_lossy(line))).collect();
    format!("-----BEGIN {kind}-----\n{lines}-----END {kind}-----\n")
}
fn of_pem(text: &str, kind: &str) -> Option<Vec<u8>> {
    let body = text.split_once(&format!("-----BEGIN {kind}-----"))?.1.split_once("-----END")?.0;
    let (bytes, is_clean) = crate::letter::base64(body.as_bytes());
    is_clean.then_some(bytes)
}

#[cfg(test)]
#[path = "apk_tests.rs"]
mod tests;
