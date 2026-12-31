//! All modules of a configuration in another language: those written in Uzbek are given to 1C in Russian or in English.
use crate::fast::{letter, low};
use crate::lexer::{Tok, lex};
use crate::tongue::{self, Own, Tongue};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A place that a person has to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doubt { pub file: PathBuf, pub line: usize, pub text: String }

/// What has been done with a configuration.
#[derive(Clone, Debug, Default)]
pub struct Done { /** Files that were written anew. */ pub changed: usize, /** Modules that were looked at. */ pub modules: usize, pub doubts: Vec<Doubt> }

/// How many modules of a folder are in Uzbek, and how many there are.
pub fn count(folder: &Path) -> io::Result<(usize, usize)> {
    let modules: Vec<PathBuf> = files(folder)?.into_iter().filter(|path| is_module(path)).collect();
    let is_uzbek = |path: &&PathBuf| fs::read_to_string(path).is_ok_and(|text| tongue::uzbek(&text).is_some());
    Ok((modules.iter().filter(is_uzbek).count(), modules.len()))
}

/// Whether a copy may go to this folder: it is new or empty and does not lie inside the configuration.
fn is_free(folder: &Path, copy: &Path) -> io::Result<()> {
    if copy.exists() && fs::read_dir(copy)?.next().is_some() { return Err(io::Error::new(io::ErrorKind::AlreadyExists, t!("Папка не пуста: {copy}", copy = copy.display()))) }
    let (inside, whole) = (std::path::absolute(copy)?, std::path::absolute(folder)?);
    if inside.starts_with(whole) { return Err(io::Error::new(io::ErrorKind::InvalidInput, t!("Папка для копии лежит внутри конфигурации"))) }
    Ok(())
}

/// Copies a configuration as it is to a new or an empty folder.
pub fn copy(folder: &Path, copy: &Path) -> io::Result<Done> {
    is_free(folder, copy)?;
    let all = files(folder)?;
    for path in &all {
        let target = copy.join(path.strip_prefix(folder).unwrap_or(path));
        fs::create_dir_all(target.parent().unwrap_or(copy))?;
        fs::copy(path, &target)?;
    }
    Ok(Done { modules: all.iter().filter(|path| is_module(path)).count(), ..Done::default() })
}

/// Translates the modules and the queries of forms and reports. `copy`: a new or an empty folder for the result, else the files themselves change.
pub fn translate(folder: &Path, to: Tongue, copy: Option<&Path>) -> io::Result<Done> {
    if let Some(copy) = copy { is_free(folder, copy)? }
    let all = files(folder)?;
    let own = Own { modules: common_modules(folder), ..Own::default() };
    let mut done = Done::default();

    for path in &all {
        let short = path.strip_prefix(folder).unwrap_or(path);
        let new = match path.extension().and_then(|kind| kind.to_str()) {
            Some("bsl") => { done.modules += 1; module(&fs::read_to_string(path)?, to, &own, short, &mut done.doubts) }
            Some("xml") if to != Tongue::Uzbek => queries_of_xml(&fs::read_to_string(path).unwrap_or_default(), to),
            _ => None,
        };
        done.changed += usize::from(new.is_some());
        let target = copy.map_or_else(|| path.clone(), |copy| copy.join(short));
        if copy.is_some() { fs::create_dir_all(target.parent().unwrap_or(folder))? }
        match new {
            Some(text) => write(&target, &text)?,
            None if copy.is_some() => { fs::copy(path, &target)?; }
            None => {}
        }
    }
    Ok(done)
}

/// A module in another language; `None`: nothing has to change.
fn module(text: &str, to: Tongue, own: &Own, file: &Path, doubts: &mut Vec<Doubt>) -> Option<String> {
    let uzbek = tongue::uzbek(text);
    // 1C reads Russian and English alike: there is no need to touch such a module
    let from = match (&uzbek, to) { (Some(_), _) => Tongue::Uzbek, (None, Tongue::Uzbek) => Tongue::of(text), _ => return None };
    let own = Own { methods: uzbek.map(|own| own.methods).unwrap_or_default(), modules: own.modules.clone() };
    let new = tongue::translate(text, from, to, &own);
    if from == Tongue::Uzbek && to != Tongue::Uzbek { doubts.extend(left(&new).into_iter().map(|(line, text)| Doubt { file: file.into(), line, text })) }
    (new != text).then_some(new)
}

/// Places that 1C may not read: pieces of queries in strings of their own and names with letters it may not know.
fn left(text: &str) -> Vec<(usize, String)> {
    let Ok(tokens) = lex(text, false) else { return vec![] };
    let loud = |piece: &str| piece.split(|sign: char| !letter(sign)).find(|word| word.chars().count() > 2 && !word.chars().any(char::is_lowercase) && tongue::is_query_word(&low(word))).map(str::to_string);
    let mut named = false;
    tokens.iter().filter_map(|token| match &token.tok {
        Tok::Str(piece) => loud(piece).map(|word| (token.line as usize, t!("Часть запроса в отдельной строке: {word}. Переведите её сами", word = word))),
        Tok::Ident(name) if !named && name.low.contains(['ş', 'ç', 'ö', 'ğ']) => { named = true; Some((token.line as usize, t!("Имя {name}: 1С может не принять буквы Ş, Ç, Ö, Ğ", name = &*name.name))) }
        _ => None,
    }).collect()
}

/// Queries of dynamic lists and of report schemes: they stand in XML.
fn queries_of_xml(text: &str, to: Tongue) -> Option<String> {
    let mut out = String::new();
    let mut done = 0;
    for tag in ["QueryText>", "query>"] {
        if !text.contains(tag) { continue }
        let mut at = done;
        while let Some(from) = text[at..].find(&format!("<{tag}")).map(|index| at + index + tag.len() + 1) {
            let Some(end) = text[from..].find(&format!("</{tag}")).map(|index| from + index) else { break };
            let query = text[from..end].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
            if let Some(new) = tongue::translate_query(&query, to) {
                out.push_str(&text[done..from]);
                out.push_str(&new.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
                done = end;
            }
            at = end;
        }
    }
    out.push_str(&text[done..]);
    (done > 0).then_some(out)
}

/// Written beside and put in place at once: a file is never left half written.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let part = path.with_extension("registr-part");
    fs::write(&part, text)?;
    fs::rename(&part, path)
}

fn is_module(path: &Path) -> bool { path.extension().is_some_and(|kind| kind == "bsl") }

fn common_modules(folder: &Path) -> std::collections::HashSet<String> {
    fs::read_dir(folder.join("CommonModules")).into_iter().flatten().flatten().map(|entry| low(&entry.path().file_stem().unwrap_or_default().to_string_lossy())).collect()
}

/// All files, but for those of git.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name() == ".git" { continue }
        if entry.file_type()?.is_dir() { out.extend(files(&entry.path())?) } else { out.push(entry.path()) }
    }
    out.sort();
    Ok(out)
}
