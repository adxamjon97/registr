//! Fonts of the computer: where they lie, their names and styles. Only the few tables with the names are read here.
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One file, or a font of a collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Face { pub path: PathBuf, pub index: u32, pub weight: u16, pub italic: bool, /** 5 is the usual one. */ width: u16 }
/// The styles of one name.
#[derive(Clone, Debug)]
pub struct Family { pub name: String, pub faces: Vec<Face> }
impl Family {
    /// The face that is nearest to what is wanted.
    pub fn face(&self, bold: bool, italic: bool) -> Option<&Face> { let want = if bold { 700 } else { 400 }; self.faces.iter().min_by_key(|f| (f.italic != italic, f.weight.abs_diff(want), f.width.abs_diff(5))) }
}
impl Face { pub fn key(&self) -> String { format!("{}#{}", self.path.display(), self.index) } }

/// A table of names or of a style is never longer.
const MOST: usize = 1 << 20;
/// Without these a font cannot be drawn.
const NEEDED: [&[u8; 4]; 5] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"];
struct Found { family: String, weight: u16, width: u16, italic: bool }

fn u16_at(d: &[u8], at: usize) -> Option<u16> { Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?)) }
fn u32_at(d: &[u8], at: usize) -> Option<u32> { Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?)) }
fn part(f: &mut File, at: u64, n: usize) -> Option<Vec<u8>> { let mut d = vec![0; n]; f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut d).ok()?; Some(d) }

/// The name of the family: the common one of all weights before that of four styles, the English one before others.
fn name(d: &[u8]) -> Option<String> {
    let text = u16_at(d, 4)? as usize;
    let of = |k: usize| -> Option<(u8, String)> {
        let at = 6 + 12 * k;
        let n = |i: usize| u16_at(d, at + 2 * i);
        let (platform, language, id) = (n(0)?, n(2)?, n(3)?);
        if !matches!(id, 1 | 16) { return None }
        let t = d.get(text + n(5)? as usize..)?.get(..n(4)? as usize)?;
        let t = if platform == 1 { t.iter().map(|b| *b as char).collect() } else { char::decode_utf16(t.chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]]))).map(|c| c.unwrap_or('\u{fffd}')).collect::<String>() };
        let rank = 4 * (id == 1) as u8 + match (platform, language) { (3, 0x409) => 0, (0, _) => 1, (1, 0) => 2, _ => 3 };
        Some((rank, t.trim_matches(|c: char| c.is_control() || c.is_whitespace()).to_string())).filter(|x| !x.1.is_empty())
    };
    (0..u16_at(d, 2)? as usize).filter_map(of).min_by_key(|x| x.0).map(|x| x.1)
}
fn face(f: &mut File, long: u64, at: u64) -> Option<Found> {
    let head = part(f, at, 12)?;
    if !matches!(&head[..4], [0, 1, 0, 0] | b"OTTO" | b"true") { return None }
    let n = u16_at(&head, 4)? as usize;
    let list = part(f, at + 12, 16 * n)?;
    let mut tables: BTreeMap<[u8; 4], (u64, usize)> = BTreeMap::new();
    for t in list.chunks_exact(16) {
        let (from, size) = (u32_at(t, 8)? as u64, u32_at(t, 12)? as usize);
        // a file that is cut
        if from + size as u64 > long { return None }
        tables.insert(t[..4].try_into().ok()?, (from, size));
    }
    if !NEEDED.iter().all(|t| tables.contains_key(*t)) || ![b"glyf", b"CFF ", b"CFF2"].iter().any(|t| tables.contains_key(*t)) { return None }

    let mut read = |t: &[u8; 4]| { let (from, size) = *tables.get(t)?; part(f, from, size.min(MOST)) };
    let family = name(&read(b"name")?)?;
    let mac = u16_at(&read(b"head")?, 44)?;
    let (weight, width, slant) = read(b"OS/2").and_then(|d| Some((u16_at(&d, 4)?, u16_at(&d, 6)?, u16_at(&d, 62)? & 0x201 != 0))).unwrap_or((if mac & 1 != 0 { 700 } else { 400 }, 5, false));
    Some(Found { family, weight, width, italic: slant || mac & 2 != 0 })
}
/// Every font of a file.
fn faces(path: &Path) -> Vec<(String, Face)> {
    let all = || -> Option<Vec<(String, Face)>> {
        let mut f = File::open(path).ok()?;
        let long = f.metadata().ok()?.len();
        let head = part(&mut f, 0, 12)?;
        let places = if &head[..4] == b"ttcf" { let n = u32_at(&head, 8)?.min(256) as usize; let d = part(&mut f, 12, 4 * n)?; (0..n).filter_map(|k| u32_at(&d, 4 * k).map(u64::from)).collect() } else { vec![0] };
        Some((0..).zip(places).filter_map(|(index, at)| face(&mut f, long, at).map(|x| (x.family, Face { path: path.into(), index, weight: x.weight, italic: x.italic, width: x.width }))).collect())
    };
    all().unwrap_or_default()
}
fn folders() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    if cfg!(windows) { return [var("WINDIR").or_else(|| Some("C:\\Windows".into())).map(|d| d.join("Fonts")), var("LOCALAPPDATA").map(|d| d.join("Microsoft/Windows/Fonts"))].into_iter().flatten().collect() }
    let home = var("HOME").unwrap_or_default();
    if cfg!(target_os = "macos") { return vec!["/System/Library/Fonts".into(), "/Library/Fonts".into(), home.join("Library/Fonts")] }
    vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into(), var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join("fonts"), home.join(".fonts")]
}
fn walk(d: &Path, deep: u8, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { if deep < 8 { walk(&p, deep + 1, out) } } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["ttf", "otf", "ttc", "otc"].iter().any(|y| x.eq_ignore_ascii_case(y))) { out.push(p) }
    }
}
fn families(files: &[PathBuf]) -> Vec<Family> {
    let mut all: BTreeMap<String, Family> = BTreeMap::new();
    // names with these signs are for the system itself
    for (name, face) in files.iter().flat_map(|p| faces(p)).filter(|x| !x.0.starts_with(['.', '@'])) { all.entry(name.to_lowercase()).or_insert_with(|| Family { name, faces: vec![] }).faces.push(face) }
    all.into_values().collect()
}
/// All fonts of this computer by their names; it reads files, so it is not for the loop that draws.
pub fn all() -> Vec<Family> {
    let mut files = vec![];
    folders().iter().for_each(|d| walk(d, 0, &mut files));
    files.sort();
    files.dedup();
    families(&files)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn own(n: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts").join(n) }
    #[test]
    fn styles_of_one_name_are_together() {
        let v = families(&[own("Inter-Regular.ttf"), own("Inter-SemiBold.ttf"), own("JetBrainsMono-Regular.ttf")]);
        assert_eq!(v.iter().map(|f| (f.name.as_str(), f.faces.len())).collect::<Vec<_>>(), [("Inter", 2), ("JetBrains Mono", 1)]);
        assert_eq!([v[0].face(false, false), v[0].face(true, true)].map(|f| f.unwrap().weight), [400, 600]);
    }
    #[test]
    fn a_file_that_is_cut_is_passed_over() {
        let d = std::env::temp_dir().join(format!("registr_faces_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let whole = std::fs::read(own("Inter-Regular.ttf")).unwrap();
        let files: Vec<PathBuf> = [0, 3, 12, 200, whole.len() / 2, whole.len() - 9].iter().map(|n| { let p = d.join(format!("{n}.ttf")); std::fs::write(&p, &whole[..*n]).unwrap(); p }).collect();
        assert!(families(&files).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }
}
